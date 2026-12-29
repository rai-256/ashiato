// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import java.util.concurrent.ConcurrentHashMap

/** 取り込み口を叩いた結果。網の失敗と、サーバが返した応答を区別する。 */
sealed interface Outcome {
    /** 到達できなかった。**種別だけを持つ** —— 例外の文言は本文を含むことがある */
    data class Unreachable(val kind: String) : Outcome

    /**
     * 受け口が答えた。`date` から後ろは**時計のずれの測定が使う**（ST05 / design D2）。
     * 既定値は「測っていない」—— 偽の口と既存の呼び出し元はそのまま書ける。
     *
     * - `date`: `Date` 見出しの文字列そのまま（無ければ null）。読み解くのは測る側
     * - `monoBeforeMs` / `monoAfterMs`: 接続を開く直前と応答を読み終えた直後の `elapsedRealtime`
     * - `wallAfterMs`: 応答を読み終えた直後の壁時計（差に使う壁時計は基準を読む前後の間で読む）
     */
    data class Responded(
        val status: Int,
        val body: String,
        val date: String? = null,
        val monoBeforeMs: Long = 0,
        val monoAfterMs: Long = 0,
        val wallAfterMs: Long = 0,
        /** 叩いた宛先の `host:port`（`s01-date` の参照が持つ。測ったときにしか取れない） */
        val host: String? = null,
        /** 契約の系統を読む応答見出し。設定の確認でも使い、キー比較は大文字小文字を無視する。 */
        val headers: Map<String, String> = emptyMap(),
    ) : Outcome
}

/** 取り込み口への 1 回の POST。試験では偽物に差し替える。 */
fun interface Transport {
    fun post(bodyJson: String): Outcome

    /**
     * 要求の見出し `Ashiato-Contract-Version` に載せた行の版の最大 [contractVersion] を付けて送る（ST50 / D4・D9）。
     * 見出しを付けられない偽物は [post] に落ちる。
     */
    fun post(bodyJson: String, contractVersion: Int): Outcome = post(bodyJson)
}

/**
 * 未送信をまとめて送る（design D9）。
 *
 * **成功した分だけを未送信から取り除く。** 全部やり直すと、1 件の恒久的な失敗が
 * 後続を永久に止める。取り込み口は冪等なので、成功したものを再送しても行は増えない（FR-22）。
 */
class Sender<T : Outboxable>(
    private val outbox: Outbox<T>,
    private val transport: Transport,
    private val serializer: KSerializer<T>,
    /**
     * 恒久的に断られた項目を**未送信から取り除く**か（ST03 / FR-10 の改訂。深掘り Q4 / Q5）。
     *
     * **記録は取り除く（`true`）。** 断られた記録を残すと 5 分ごとに送られ続け、
     * 1 回に載る上限（200 件）までたまると**新しい記録が送られなくなる**。
     * 要求そのものが不正だとサーバが 1 件ごとの結果で告げている以上、結果は変わらない。
     *
     * **生存信号は取り除かない（既定の `false`）。** 信号は「記録が 0 件の日に
     * 動いていなかったのか壊れていたのか」を分ける**証拠**で、捨てるとその区別が
     * 遡って作れない（ST02 / 扉 #14）。先頭を塞ぐ問題は「断られた分を飛ばして次を載せる」
     * で解いてある（ST02 の review R18 / H-1）—— こちらは捨てない解き方。
     */
    private val dropPermanentlyRejected: Boolean = false,
    /**
     * 受け取った応答の `Date` を置く先（ST05 / design D2）。**状態符号によらず**、受け取った最後の 1 件を置く。
     * 時計のずれの測定が読むだけで、測るために送ることは無い。
     */
    private val responseDates: ResponseDateCache? = null,
    /** いまの送信契約の版（試験だけが差し替える。ST50 / D9） */
    private val currentVersion: () -> Int = { CONTRACT_VERSION },
    /** 送れない記録の台帳（記録の送り手だけが持つ。CH34 / D10）。送らない印を付けた行を書き、未送信から無くなったら外す */
    private val heldLedger: TooLargeLedger? = null,
    /** いまの時刻（ミリ秒）。413 の印を付けてから 24 時間を数える（試験で進める。CH34 / D17（仮）） */
    private val clock: () -> Long = System::currentTimeMillis,
    /**
     * 未送信に識別子が有るか（全区切りを読む。[Outbox.presentOf]）。試験だけが数えるために差し替える。
     * 送信の経路では、窓で決まらないときだけ呼ぶ（[forcedBatch]。review/code.md R26）
     */
    private val presentOf: (Set<String>) -> Set<String>? = outbox::presentOf,
    /** いま送らない論理ソース（止める操作がまだ届いていない種類。操作より先に送ると、S-01 が捨てる。issue #612） */
    private val heldSources: () -> Set<String> = { emptySet() },
    private val onOutcome: (Outcome) -> Unit = {},
    private val log: (String) -> Unit = {},
) {
    /**
     * 受理された項目と、恒久的に断られて取り除く項目の宛先（ST09 / 原本の送り待ち。design D8）。
     * **未送信から取り除く前に呼ぶ** —— 先に取り除いて落ちると、宛先は結果を知れない。落ちても送信は続ける。
     */
    var listener: SendListener<T>? = null

    /**
     * 送った件数と受け付けられた件数。
     * `removed` は未送信から取り除いた件数、`responded` は受け口が約束どおり 200 か 400 で答えたか
     * （溜まっている間は続けて送るかの判断に使う。ST04 / design D12）。
     */
    data class Flushed(val sent: Int, val accepted: Int, val removed: Int = 0, val responded: Boolean = false)

    /**
     * 直前の [flush] の、S-01 の更新を待つ理由に要る結果（ST50 / D9）。**[Flushed] に持たせない** ——
     * 1 回の送りの数え（`Flushed`）の同値は、版の取り決めの前から変わらない。
     */
    @Volatile
    var lastContract: ContractOutcome = ContractOutcome()
        private set

    /**
     * 1 回の送信で未送信から取り除いてよいもの。
     *
     * **受理された分と、恒久的に断られた分の両方**（ST03 / FR-10 の改訂）。
     * 断られた分を残すと **5 分ごとに送られ続け、1 回に載る上限までたまると
     * 新しい記録が送られなくなる**（実測: 上限 200 件）—— 1 件の恒久的な失敗が
     * 後続を永久に止める。サーバ側は 1 件ごとの結果を返してそれを避けているのに、
     * **収集側には抜け道が無かった**。
     */
    private data class Verdict(
        val remove: List<String>,
        /** 受理された項目の識別子。**件数ではなく中身**を持つ（ソースごとに数え直すため。R27） */
        val acceptedIds: List<String>,
        val responded: Boolean = false,
        /** 受理されたが、止めた時間の記録なので入らなかった（`id` が null。issue #612） */
        val stoppedIds: Set<String> = emptySet(),
        /** 要求が 426 で断られた（ST50 / D4） */
        val refused: Boolean = false,
        /** 1 件以上が `unknown_field` か `contract_unsupported` で断られた（ST50 / D9 の（d）） */
        val rejectedByVersion: Boolean = false,
    ) {
        val accepted: Int get() = acceptedIds.size
    }

    companion object {
        /**
         * **再び送っても結果が変わらない**断りの種別（ST03 / R107）。
         *
         * この許可リストに載っているものだけを「恒久的」として扱う。種別を見ずに
         * `accepted == false` を全部恒久としていたときは、**登録簿を直せば通る 2 つ**まで
         * 永久に捨てていた:
         *
         * - `unknown_source` —— 登録簿に 1 行 INSERT すれば通る（FR-61 が「1 行足すだけ」と決めている）
         * - `missing_external_id` —— 登録簿の `external_id_kind` を直せば通る。
         *   **既定は `'record'`（＝断る側）**なので、書き忘れた新しいソースの記録が全部これになる
         *
         * どちらも「気付くのは稼働状況の画面（想定間隔の 3 倍後）」なので、捨てる側に倒すと
         * **気付く前にその期間の記録が消える**。FR-10 の改訂が言う「要求そのものが不正で、
         * 再び送っても結果が変わらない」に当たるのはここに挙げた 6 つだけ。
         *
         * **知らない種別は恒久として扱わない。** サーバが種別を足した日に、
         * 収集側が黙って記録を捨てるようになるのを防ぐ（`error` は文字列なので、
         * 端末は知らない値を受け取りうる）。
         */
        val PERMANENT_ERRORS = setOf(
            "malformed",
            "unknown_origin",
            "invalid_raw",
            "missing_device_id",
            "empty_external_id",
            "id_reused",
        )

        /**
         * 契約の版で断られた 1 件の種別（ST50 / D17）。**[PERMANENT_ERRORS] に入れない** —— S-01 を更新すれば通るので捨てない。
         */
        val VERSION_ERRORS = setOf("unknown_field", "contract_unsupported")

        private const val HTTP_UPGRADE_REQUIRED = 426
        private const val HTTP_PAYLOAD_TOO_LARGE = 413

        /** 送らない印の理由の種別（台帳とログ。CH34 / D10） */
        private const val HELD_413 = "413"
        private const val HELD_OVER_LIMIT = "over_limit"

        /** 413 を受けても束のバイトの上限がこれより下がらない下限（64 KiB。CH34 / D5） */
        private const val MIN_BATCH_BYTES = 65_536

        /** 1 件だけの束が同じ 1 件で続けて何回 413 になったら送らない印を付けるか（CH34 / D15） */
        private const val SINGLE_413_LIMIT = 3

        /** 413 の側の印を付けてから送り直すまで（24 時間。CH34 / D17（仮）） */
        private const val RETRY_413_AFTER_MS = 24L * 60 * 60 * 1000

        /** 窓に無い送り直しの記録を、全区切りで確かめ直すまで（1 時間。review/code.md R26） */
        private const val PRESENCE_RECHECK_MS = 60L * 60 * 1000
    }

    /**
     * 恒久的に断られた項目。**捨てないときに先頭へ居座らせない**（ST02 の review R18 / H-1）。
     *
     * 生存信号のすべての拒否と、**記録のうち恒久的でない拒否**（`unknown_source` など。R107）で使う。
     * 先頭 `MAX_BATCH` 件がそれで埋まると、`take(MAX_BATCH)` は毎回その同じ 200 件を取り、
     * **新しい分には永久に順番が回らない**。
     */
    private val skipped = LinkedHashSet<String>()

    /**
     * 契約の版で断られた（`unknown_field` / `contract_unsupported`）まま未送信に残っているはずの行（ST50 / final review R2）。
     * [skipped] にも入る。**これが空でない間は（d）を立て続ける** —— その回に断られたかで立てると、断られた行を飛ばして
     * 新しい行が受け付けられた回に待ちを抜け、通知と出した時刻が消えて次の契機で出直す。
     * 止まっている間も 1 契機に 1 件だけ当たり直し、受け付けられたら全部の印を外す（PC の `Sender` と同じ形）。
     */
    private val versionRejected = LinkedHashSet<String>()

    /**
     * S-01 が 1 件ごとの結果で受理しなかった記録（今の「飛ばす」扱い）と、積んだ時の経過（CH33 / D5（仮））。
     * 「サーバが受け取らない記録」の件数の元。まだ一度も送っていない記録と、要求ごと断られた・届かなかった記録は入らない。
     * 受理された・恒久的に断られて取り除かれた・飛ばす印を捨てたときに外す。
     */
    private val rejectedEnq = java.util.concurrent.ConcurrentHashMap<String, Long>()

    /**
     * 受理されないまま、積んでから [olderThanMs] 以上たった記録の件数（[ageNow] は `AgeClock.now`）。
     * 0 から数え直す前に積んだ記録は、数え直した時に積んだものとして数える（review/code.md R31）
     */
    fun rejectedCount(ageNow: Long, olderThanMs: Long): Int =
        rejectedEnq.values.count { AgeClock.sinceEnqueued(ageNow, it) >= olderThanMs }

    /**
     * ひと組の中の**ソースごとに 1 行**書く（tasks 1.2 / 独立レビュー R10 / code-verify R27）。
     *
     * 記録の置き場は**全ソースで 1 本**（既定 C11）なので、ひと組に 2 本以上のソースが混ざる ——
     * 位置は 60 秒ごと・送信は 5 分ごとなので、**アプリ利用が載るひと組にはほぼ常に位置も載る**。
     * ひと組に 1 本だけ名を付ける形（`singleOrNull()`）だと、その混ざったひと組では
     * `source=` が丸ごと落ち、「位置は通っているのにアプリ利用だけ断られている」が読めなかった
     * （実測: 位置 1 件とアプリ利用 1 件で `kind=send_failed count=2 error=timeout`）。
     * 画面に出る経路が無いので、**ここが唯一の経路**。
     *
     * @param items 数える対象（ひと組の一部でもよい）
     * @param sources 行を出すソース。既定は [items] に載っているものだけ。
     *   **0 件でも 1 行残したいとき**にひと組の全ソースを渡す
     */
    private fun logEachSource(
        kind: String,
        items: List<T>,
        error: String? = null,
        sources: List<String> = items.map { it.logicalSource }.distinct(),
        bytes: Int? = null,
    ) {
        val counts = items.groupingBy { it.logicalSource }.eachCount()
        sources.distinct().forEach { source ->
            log(Telemetry.line(kind, source = source, count = counts[source] ?: 0, error = error, bytes = bytes))
        }
    }

    /** ひと組に載っているソースを、載った順に（ログの行の順を端末ごとに揺らがせない）。 */
    private fun sourcesOf(batch: List<T>): List<String> = batch.map { it.logicalSource }.distinct()

    private fun finish(flushed: Flushed, contract: ContractOutcome): Flushed {
        lastContract = contract.copy(rejectedByVersion = versionRejected.isNotEmpty())
        return flushed
    }

    /**
     * 送らない印（CH34 / D6・D9）。1 件の束が 413 で断られた行と、1 件で取り込み口の上限を超える行。
     * [skipped] とは別（`clearSkipped`・全部が断られたときの読み直しで消さない）。**メモリだけ** —— 起動し直すと送り直す。
     * 捨てた行の識別子は [forgetTooLarge] で外す（見回りの別の糸から呼ばれるので並行に触れる集合）。
     */
    private val tooLarge: MutableSet<String> = ConcurrentHashMap.newKeySet()

    /** 413 の後の次の 1 回だけに当てる束の件数・バイトの上限（D5。1 件の束の 413 では立てない） */
    private var nextCountCap: Int? = null
    private var nextByteCap: Int? = null

    /** 2 件以上の束の 413 で覚える束のバイトの上限。起動し直すまで（D5） */
    private var byteCeiling: Int = BATCH_BODY_LIMIT_BYTES

    /**
     * 1 件だけの束が 413 になった記録と、その通算の回数（D15・D16（仮））。印が付くか受理されるまで、次の契機も同じ 1 件だけを送る。
     * 413 以外の応答・届かない回では変えず、1 件ごとの結果で断られたら消す。メモリだけ（起動し直したら 0 から）。
     */
    private var single413: Pair<String, Int>? = null

    /** 413 の側の印を付けた（または 413 で送り直して印を残した）時刻。`over_limit` は載せない（送り直さない。D17（仮））。メモリだけ */
    private val heldAt: MutableMap<String, Long> = ConcurrentHashMap()

    /** [forcedBatch] が窓に無い記録を全区切りで確かめた識別子と時刻（同じ記録は [PRESENCE_RECHECK_MS] に 1 回まで） */
    private var presenceChecked: Pair<String, Long>? = null

    /** 送る 1 件ぶんの本文と、その UTF-8 のバイト数 */
    private class Prepared<T>(val stored: Stored<T>, val json: String, val bytes: Int)

    /** その契機の要求がその 1 件だけになる記録（[retry] は 24 時間後の送り直し） */
    private class Forced<T>(val prepared: Prepared<T>, val retry: Boolean)

    /** 断られて飛ばす印を捨てる（S-01 の更新を待つ状態を抜けた契機。ST50 / D14）。送らない印は消さない。 */
    fun clearSkipped() {
        skipped.clear()
        versionRejected.clear()
        rejectedEnq.clear()
    }

    /** 保持の上限で捨てた行の送らない印を外す（常駐の通知の件数を残さない。CH34 / D9）。 */
    fun forgetTooLarge(ids: Collection<String>) {
        tooLarge.removeAll(ids.toSet())
        heldAt.keys.removeAll(ids.toSet())
        heldLedger?.release(ids)
    }

    /**
     * 保持の処理が未送信から捨てた記録を忘れる（CH33）。送らない印と台帳に加えて、「受け取らない記録」の件数の元
     * [rejectedEnq] からも外す —— 外さないと、もう端末に無い記録を毎日の知らせが数え続ける（review/code.md R10）。
     * 飛ばす印（`skipped`）は送信の糸だけが触るので、ここでは触らない（無い行を飛ばしても害は無い）。
     */
    fun forgetDropped(ids: Collection<String>) {
        forgetTooLarge(ids)
        rejectedEnq.keys.removeAll(ids.toSet())
    }

    /** 送らない印を付ける。台帳に書き（起動し直しても守る）、件数・バイト数・種別・論理ソースだけをログに出す（D8・D10） */
    private fun hold(item: T, bytes: Int, reason: String) {
        tooLarge += item.id
        heldLedger?.hold(item.id, reason, bytes)
        log(
            Telemetry.line("send_too_large_held", source = item.logicalSource, count = 1, bytes = bytes, error = reason)
        )
    }

    /** 送らない印の付いた行の数（試験と通知が読む） */
    val tooLargeCount: Int get() = tooLarge.size

    private fun skipSet(extra: Set<String>): Set<String> = if (tooLarge.isEmpty()) extra else extra + tooLarge

    /**
     * 次に送る 1 回分（版 ≤ [upTo] の行）。
     *
     * **1 回に載せる件数を切る**（design D23）。切らないと、長い圏外のあと
     * 1 回の POST が読み取り上限を超え、1 件も取り除けないまま永久に繰り返す。
     * **先頭から 1 回ぶんだけ読む**（ST04 / C7。全件をメモリに載せない）。
     * 読んだ候補は、送る本文の UTF-8 のバイト数でも切る（CH34 / D2）。
     */
    private fun nextBatch(upTo: Int): List<Prepared<T>> {
        while (true) {
            val read = readCandidates(upTo)
            if (read.isEmpty()) return emptyList()
            val cut = cutToBytes(read)
            // 全部が 1 件で取り込み口の上限を超える行だったときは、送らない印を付けた分を除いて読み直す
            if (cut.isNotEmpty()) return cut
        }
    }

    private fun readCandidates(upTo: Int): List<Stored<T>> {
        // 版で断られて飛ばしている行を 1 件だけ飛ばさずに当たり直す（final review R2）。止まっている間は待ちを抜けないので、
        // 抜けた契機で印を捨てる（D14）だけでは S-01 を更新しても当たり直す契機が来ない。
        // **413 で割った束は当たり直しを足さない**（足すと半分にした束が半分でなくなる。CH34 / D5）
        val halving = nextCountCap != null || nextByteCap != null
        // 送らない印の付いた行は当たり直さない。その行は skipSet で読まれないので、読めないことを「もう未送信に無い」と
        // 取り違えて待つ理由から外してしまう（review/code.md R8）
        val probe = if (halving) null else versionRejected.firstOrNull { it !in tooLarge }
        val waiting = heldSources()
        val skip = skipSet(if (probe == null) skipped else skipped - probe)
        val fresh = outbox.headStored(MAX_BATCH, skip, upTo, waiting)
        // 待たせているソースがある間は、読めないことを「もう未送信に無い」と読まない
        val readAll = waiting.isEmpty() && fresh.size < MAX_BATCH
        if (probe != null && readAll && fresh.none { it.item.id == probe }) {
            // 飛ばさずに読んでも先頭の 1 回分に無く、読み切った = もう未送信に無い（上限で手放した）。待つ理由から外す
            versionRejected.remove(probe)
            skipped.remove(probe)
            rejectedEnq.remove(probe)
        }
        // 飛ばす印が無ければ同じ読み方になるので読み直さない（版 > A の行だけが残る間は、読み直すと未送信を毎契機 2 回
        // 全部復号していた。final review R9）
        if (fresh.isNotEmpty() || skipped.isEmpty()) return fresh
        // 全部が断られたものなら、もう一度だけ当たり直す（サーバ側の一時的な事情かもしれない）。**送らない印の行は載せない**
        val retry = outbox.headStored(MAX_BATCH, skipSet(emptySet()), upTo, waiting)
        if (retry.isNotEmpty()) {
            skipped.clear()
            rejectedEnq.clear()
        }
        return retry
    }

    /**
     * 候補を先頭から、本文（`[` `]` と区切りの `,` を含む）が束の上限以下になる件数で切る（D2・D5）。
     * **先頭の 1 件は上限を超えても、取り込み口の上限以下なら単独で送る。** それも超える行は送らない印を付けて除く。
     */
    private fun cutToBytes(read: List<Stored<T>>): List<Prepared<T>> {
        val countCap = minOf(MAX_BATCH, nextCountCap ?: MAX_BATCH)
        val byteLimit = minOf(byteCeiling, nextByteCap ?: Int.MAX_VALUE)
        val out = ArrayList<Prepared<T>>()
        var total = 2 // `[` と `]`
        var full = false
        val rest = read.iterator()
        while (!full && out.size < countCap && rest.hasNext()) {
            val s = rest.next()
            val prepared = prepare(s)
            val bytes = prepared.bytes
            val first = out.isEmpty()
            when {
                // 先頭の 1 件は束の上限（413 の次の半分を含む）を超えても単独で載せる（design D14）。
                // 取り込み口の上限も超える行だけは送らない印を付けて除く
                first && 2 + bytes > INGEST_BODY_LIMIT_BYTES -> hold(s.item, 2 + bytes, HELD_OVER_LIMIT)
                !first && total + 1 + bytes > byteLimit -> full = true
                else -> {
                    total += bytes + if (first) 0 else 1
                    out += prepared
                }
            }
        }
        return out
    }

    private fun prepare(s: Stored<T>): Prepared<T> {
        val json = withUnknownFields(s.json, ingestJson.encodeToJsonElement(serializer, s.item)).toString()
        return Prepared(s, json, json.encodeToByteArray().size)
    }

    /**
     * その契機の要求を 1 件だけにする記録（CH34 / D15・D16（仮）・D17（仮））。1 件だけの束が 413 になって数えている途中の記録、
     * なければ 413 の印から 24 時間経った記録。ほかの束の規則（件数・バイト・半分・当たり直し）は当てない。
     * 未送信から無くなっていれば数と印を外す。選べる記録が無い（窓に無い・版が A を超える）契機は、いつもの束を組む。
     *
     * 窓（先頭の 1 回分）は**版で絞らずに**読む（版で外れた行を「窓に無い」と取り違えて、契機ごとに全区切りを読まない）。
     * 窓に無いときだけ全区切りを読んで確かめ、それも同じ記録について [PRESENCE_RECHECK_MS] に 1 回まで
     * （`presentOf` は錠を持つので送信の経路で毎回は呼ばない。読めない区切りがあれば null で、印を外さない。review/code.md R26）。
     */
    private fun forcedBatch(upTo: Int): Forced<T>? {
        val pinned = single413?.first
        // 送り直しの候補は「窓にあって版 ≤ A」に絞ってから最小を選ぶ（PC と同じ。窓に無い・版が A を超える 1 件が
        // ほかの期限の来た印を塞がない。review/code.md R31）
        val wanted = if (pinned != null) setOf(pinned) else dueRetries()
        if (wanted.isEmpty()) return null
        val inWindow = outbox.headStored(MAX_BATCH, skipSet(skipped) - wanted, skipSources = heldSources())
            .filter { it.item.id in wanted }
        val chosen = inWindow.filter { it.item.contractVersion <= upTo }.minByOrNull { it.item.id }
        if (chosen == null) {
            (wanted - inWindow.map { it.item.id }.toSet()).minOrNull()?.let { recheckPresence(it, pinned != null) }
        }
        return chosen?.let { Forced(prepare(it), retry = pinned == null) }
    }

    /**
     * 窓に無い [id] が未送信に残っているかを全区切りで確かめ、無ければ数（[pinned]）か印を外す。
     * 同じ記録は [PRESENCE_RECHECK_MS] に 1 回まで（時計が戻っていたら確かめ直す）。読めない区切りがあれば何も外さない
     */
    private fun recheckPresence(id: String, pinned: Boolean) {
        val now = clock()
        val last = presenceChecked?.takeIf { it.first == id }?.second
        val recent = last != null && last <= now && now < last + PRESENCE_RECHECK_MS
        if (recent) return
        presenceChecked = id to now
        if (presentOf(setOf(id))?.contains(id) == false) {
            if (pinned) single413 = null else forgetTooLarge(listOf(id))
        }
    }

    /**
     * 413 の印から 24 時間経った記録。時計が印の時刻より前に戻っていたら経ったとみなす
     * （戻った幅だけ送り直しが遅れないように。1 件の要求が早まるだけで何も失わない。review/code.md R24）
     */
    private fun dueRetries(): Set<String> {
        val now = clock()
        return heldAt.entries.filter { it.key in tooLarge && (it.value + RETRY_413_AFTER_MS <= now || it.value > now) }
            .mapTo(HashSet()) { it.key }
    }

    /**
     * 1 回分を送る。
     *
     * [answer] は送る契機の頭に `GET /contract` で得た答え（ST50 / D9）。**版 A のときだけ**版 ≤ A の行から 1 回分を組み、
     * 見出しに載せた行の版の最大を入れる。それ以外の答え（404・読めない・一時的な失敗）は何も送らず、残す。
     * `null` は確かめない呼び方（版の取り決めの前から使う試験）で、全部を送る。
     */
    fun flush(answer: ContractAnswer? = null): Flushed {
        val limit = when (answer) {
            null -> null
            is ContractAnswer.Version -> answer.version
            // 系統が違えば何も送らない。ログは gate が状態の変わり目に 1 回だけ出す（/code-review R31）
            is ContractAnswer.ChannelMismatch -> return finish(Flushed(0, 0), ContractOutcome())
            else -> {
                log(Telemetry.line("send_held", source = null, error = answer.javaClass.simpleName.lowercase()))
                return finish(Flushed(0, 0), ContractOutcome())
            }
        }
        // **版 > A の行は送らない。捨てもせず、飛ばす印も付けない**（D9）。
        // 行の版は積んだ時のアプリの定数以下なので、A がいまの定数以上なら新しい行は無く、確かめなくてよい
        val ahead = limit != null && limit < currentVersion() && outbox.hasVersionAbove(limit)
        val upTo = limit ?: Int.MAX_VALUE
        val forced = forcedBatch(upTo)
        val prepared = forced?.let { listOf(it.prepared) } ?: nextBatch(upTo)
        val retrying = forced?.takeIf { it.retry }?.prepared?.stored?.item?.id
        if (prepared.isEmpty()) return finish(Flushed(0, 0), ContractOutcome(ahead = ahead))
        val batch = prepared.map { it.stored.item }

        // **型に通した欄に、行だけが持つ欄を足して送る**（ST49 / design D3（仮））。型に通しただけだと、この版が
        // 知らない欄が落ちる。行をそのまま送ると、古い版が積んだ行に今の型の既定値（`encodeDefaults`）が入らない（review/code.md R21）
        val body = prepared.joinToString(",", "[", "]") { it.json }
        val bodyBytes = body.encodeToByteArray().size
        val sentVersion = batch.maxOf { it.contractVersion }
        val verdict = when (val outcome = transport.post(body, sentVersion).also(onOutcome)) {
            is Outcome.Unreachable -> {
                // **一時的な失敗。** 未送信はそのまま残す（FR-10）—— 次の契機で再び送る
                logEachSource("send_failed", batch, error = outcome.kind)
                return finish(Flushed(batch.size, 0), ContractOutcome(ahead = ahead))
            }

            is Outcome.Responded -> {
                responseDates?.put(
                    ResponseDateCache.Received(
                        outcome.date,
                        outcome.monoBeforeMs,
                        outcome.monoAfterMs,
                        outcome.wallAfterMs,
                        outcome.host
                    ),
                )
                verdictOf(
                    batch,
                    outcome,
                    bodyBytes,
                    retrying,
                    prepared.associate { it.stored.item.id to it.stored.enqAgeMs },
                )
            }
        }
        val responded = verdict.responded

        // 結びつきを台帳に書けなかった記録は取り除かない（次の契機で再び受理・拒否され、書き直せる）
        val held = notifyListener(batch, verdict)
        val toRemove = verdict.remove.filter { it !in held }
        val removed = removeFromOutbox(batch, toRemove)
        logEachSource("send", batch)
        // **受理が 0 件のソースも 1 行残す** —— 行が無いのと 0 件なのを読み手に区別させない
        val ok = verdict.acceptedIds.toSet()
        logEachSource("accepted", batch.filter { it.id in ok }, sources = sourcesOf(batch))
        val contract = ContractOutcome(
            ahead = ahead,
            posted = true,
            refused = verdict.refused,
            rejectedByVersion = verdict.rejectedByVersion,
        )
        return finish(Flushed(batch.size, verdict.accepted, removed, responded), contract)
    }

    /**
     * 受理された（と恒久的に断られた）記録を未送信から取り除く。取り除けた件数を返す。
     * 取り除いたら、台帳・送らない印・413 の数も外す（起動し直した後の受理や 24 時間後の送り直しの受理。D10・D17（仮））。
     */
    private fun removeFromOutbox(batch: List<T>, toRemove: List<String>): Int {
        if (toRemove.isNotEmpty() && !outbox.remove(toRemove)) {
            // 受け付けられたが置き場へ書けなかった。**次の契機で再送になる**（重複は入らない）。
            // **取り除けたと数えない**（review R5）—— 数えると、溜まっている間は続けて送る判定が真のままになり、
            // 同じ 200 件を 1 回の契機の中で送り続ける
            val stuck = toRemove.toSet()
            logEachSource("outbox_shrink_failed", batch.filter { it.id in stuck })
            return 0
        }
        // 受け付けられて未送信から無くなった。台帳に載っていれば外す（起動し直した後の受理。D10）
        heldLedger?.release(toRemove)
        tooLarge.removeAll(toRemove.toSet())
        heldAt.keys.removeAll(toRemove.toSet())
        if (single413?.first in toRemove) single413 = null
        return toRemove.size
    }

    /**
     * listener に知らせる。**取り除かずに残す識別子**（listener が処理できなかった分）を返す。
     * listener が例外を投げたら、その知らせの分は処理できなかったとして残す（次の契機で再び知らせる。review/code.md R23）。
     */
    private fun notifyListener(batch: List<T>, verdict: Verdict): Set<String> {
        val target = listener ?: return emptySet()
        val ok = verdict.acceptedIds.toSet()
        val gone = verdict.remove.toSet() - ok
        val held = HashSet<String>()
        val stopped = verdict.stoppedIds
        fun tell(ids: Set<String>, handle: (List<T>) -> Boolean) {
            if (ids.isEmpty()) return
            val items = batch.filter { it.id in ids }
            val handled = runCatching { handle(items) }.getOrElse {
                log(Telemetry.line("send_listener_crashed", source = null, error = it.javaClass.simpleName))
                false
            }
            if (!handled) held += items.map { it.id }
        }
        tell(ok - stopped, target::accepted)
        tell(stopped, target::stopped)
        tell(gone, target::rejectedForGood)
        return held
    }

    /**
     * 413 の束（n 件・b バイト）。**何も取り除かない**（CH34 / D5）。2 件以上の束なら次の束を半分以下にする。
     * 1 件だけの束なら、上限は縮めず半分の規則も当てず、同じ 1 件の 413 を通算で数える。**続けて 3 回で、大きさに依らず**
     * 送らない印を付ける（D15）。3 回に届くまでは印を付けず、次の契機も同じ 1 件だけを送る（D16（仮））。
     * [retrying] の送り直しなら、印と台帳は残して時刻だけ数え直す（通知の件数も変えない。D17（仮））。
     */
    private fun tooLargeVerdict(batch: List<T>, bodyBytes: Int, retrying: String?): Verdict {
        logEachSource("send_too_large", batch, error = "413", bytes = bodyBytes)
        if (batch.size == 1) {
            // 24 時間後の送り直しは割った束とは別なので、数えず、半分の規則にも触れない（時刻は verdictOf が数え直した。
            // PC と同じ。review/code.md R30・R33）
            if (retrying == null) {
                countSingle413(batch[0], bodyBytes)
                nextCountCap = null
                nextByteCap = null
            }
        } else {
            nextCountCap = maxOf(1, batch.size / 2)
            nextByteCap = bodyBytes / 2
            byteCeiling = maxOf(MIN_BATCH_BYTES, minOf(BATCH_BODY_LIMIT_BYTES, bodyBytes / 2))
        }
        return Verdict(emptyList(), emptyList())
    }

    private fun countSingle413(item: T, bodyBytes: Int) {
        val before = single413
        val n = if (before != null && before.first == item.id) before.second + 1 else 1
        if (n >= SINGLE_413_LIMIT) {
            hold(item, bodyBytes, HELD_413)
            heldAt[item.id] = clock()
            single413 = null
        } else {
            single413 = item.id to n
        }
    }

    /**
     * 未送信から取り除いてよい識別子。**結果は送った順に並ぶ**ので位置で対応づける
     * （docs/collector-contract.md §返る形）。
     *
     * **400 でも本文を読む。** 一部だけが不正なときに成功分を取り除けないと、
     * その 1 件が後続を永久に止める。
     *
     * **一時的な失敗（到達できない・サーバ側の失敗・資格情報の不一致）では 1 件も取り除かない。**
     * 恒久的な拒否と違い、**再び送れば結果が変わる**。
     */
    private fun verdictOf(
        batch: List<T>,
        res: Outcome.Responded,
        bodyBytes: Int,
        retrying: String?,
        enqById: Map<String, Long>,
    ): Verdict {
        // 24 時間後の送り直しに応答が来た: 受理なら後で取り除かれ、そうでなければ印を残して 24 時間を数え直す（D17（仮））
        if (retrying != null) heldAt[retrying] = clock()
        if (res.status == HTTP_PAYLOAD_TOO_LARGE) return tooLargeVerdict(batch, bodyBytes, retrying)
        // 413 以外の応答が来たら、割った束の上限は役目を終える（次の束は元の大きさに戻る）。
        // 24 時間後の送り直しは割った束とは別なので、その規則に触れない
        if (retrying == null) {
            nextCountCap = null
            nextByteCap = null
        }
        if (res.status == 401) {
            // 資格情報の不一致は**一時的**（合言葉を直せば通る）。捨てると記録が失われる
            logEachSource("send_failed", batch, error = "unauthorized")
            return Verdict(emptyList(), emptyList())
        }
        if (res.status == HTTP_UPGRADE_REQUIRED) {
            // **要求の版が S-01 より新しい。1 件も取り除かない**（D17）。次の契機で確かめ直す
            logEachSource("send_failed", batch, error = "contract_unsupported")
            return Verdict(emptyList(), emptyList(), refused = true)
        }
        // **サーバが約束している状態符号は 200 と 400 だけ**（docs/collector-contract.md）。
        // それ以外（403 のトークン失効・WAF、408、413、429、5xx）は**一時的な失敗**として扱い、
        // 1 件も取り除かない（R119）。`>= 500` だけを見ていたときは、403 や 429 が
        // 本文の復号へ進み、**中身が配列に見えれば全件捨てていた**。
        if (res.status != 200 && res.status != 400) {
            logEachSource("send_failed", batch, error = "server_${res.status}")
            return Verdict(emptyList(), emptyList())
        }
        val results = runCatching {
            ingestJson.decodeFromString<List<IngestResult>>(res.body)
        }.getOrElse {
            // 応答の形が読めないときは**何も取り除かない**。取り除くと記録が消える
            logEachSource("send_failed", batch, error = "unreadable_response")
            return Verdict(emptyList(), emptyList())
        }
        if (results.size != batch.size) {
            logEachSource("send_failed", batch, error = "result_count_mismatch")
            return Verdict(emptyList(), emptyList())
        }
        val responded = true

        // **捨てるのは、許可リストに載った種別だけ**（R107）。
        // 残りは「捨てない側」と同じ扱い（未送信に残し、次の契機では先に飛ばす）。
        fun isPermanent(i: Int) =
            dropPermanentlyRejected && results[i].error in PERMANENT_ERRORS

        // **件数と理由の種別を残す**（ST03 / spec「端末のログに残す」）。
        // 理由の種別は私的データではないので出せる（製造準備 A-2）——
        // **これが唯一、断られていることに気付ける経路**（画面に出る経路が無い。
        // 自動で気付くのは ST02 の途絶通知で、位置なら想定間隔の 3 倍＝18 時間後）。
        // **捨てたのか残したのかで種別を分ける** —— 同じ語にすると、
        // ログからは「未送信が減ったのか居座っているのか」が読み取れない。
        results.indices.filter { !results[it].accepted }
            .groupBy { isPermanent(it) }
            .forEach { (permanent, idx) ->
                val kindName = if (permanent) "dropped" else "rejected"
                // **理由ごと・ソースごとに 1 行**（code-verify R27）—— ソースを畳むと
                // 「どちらのソースが断られているか」がログから消える
                idx.groupBy { results[it].error ?: "unknown" }
                    .forEach { (why, hits) ->
                        logEachSource(kindName, hits.map { batch[it] }, error = why)
                    }
                if (permanent) {
                    // **何を失ったかを後から数えられるようにする**（R118）。
                    // `id` と `event_time` は私的データではなく、捨てた記録を突き合わせる
                    // 唯一の材料 —— 種別と件数だけでは「どれが消えたか」が残らない。
                    idx.forEach {
                        log(
                            Telemetry.line("dropped_item", source = batch[it].logicalSource, error = batch[it].id)
                        )
                    }
                }
            }

        // 恒久的でない拒否は覚えて、次の契機では先に飛ばす（ST02 の R18 / H-1 と同じ解き方）——
        // **捨てずに先頭を塞がない。**
        batch.forEachIndexed { i, item ->
            if (!results[i].accepted && !isPermanent(i)) {
                skipped += item.id
                enqById[item.id]?.let { rejectedEnq[item.id] = it }
            } else {
                rejectedEnq.remove(item.id)
            }
            // 1 件ごとの結果で断られたら、413 の数は消す（D16（仮））
            if (!results[i].accepted && single413?.first == item.id) single413 = null
        }
        // 版で断られた行を覚える。そのどれかが受け付けられた = S-01 が更新された。残りの印も外して次の契機で送る（R2）
        var released = false
        batch.forEachIndexed { i, item ->
            when {
                results[i].accepted -> released = versionRejected.remove(item.id) || released
                results[i].error in VERSION_ERRORS -> versionRejected += item.id
                else -> versionRejected.remove(item.id)
            }
        }
        if (released) {
            skipped.removeAll(versionRejected)
            rejectedEnq.keys.removeAll(versionRejected)
            versionRejected.clear()
        }
        return Verdict(
            rejectedByVersion = versionRejected.isNotEmpty(),
            remove = batch.filterIndexed { i, _ -> results[i].accepted || isPermanent(i) }.map { it.id },
            acceptedIds = batch.filterIndexed { i, _ -> results[i].accepted }.map { it.id },
            stoppedIds = batch.filterIndexed { i, _ -> results[i].accepted && results[i].id == null }
                .mapTo(HashSet()) { it.id },
            responded = responded,
        )
    }
}

/** 型に通した 1 件（`typed`）に、読み戻した行（`line`）だけが持つ欄を足す。同じ名前の欄は型に通した側を取る。 */
internal fun withUnknownFields(line: JsonObject?, typed: JsonElement): JsonElement =
    if (line == null || typed !is JsonObject) typed else JsonObject(line + typed)
