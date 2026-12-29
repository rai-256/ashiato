// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.KSerializer
import java.io.File

/**
 * 置き場に書けなかった記録の行き先（ST04 / 深掘り C5 / design D5）。
 * 書けなかったものは**メモリに持って書き直しを試みる**。書き直せたら `recovered`、
 * メモリに持ちきれず手放したら `lost`（そのときに破棄として報告する）。
 */
interface WriteFailures<T> {
    fun failed(item: T)

    fun recovered(item: T)

    fun lost(item: T)
}

/**
 * まだ送れていないものの置き場（ST01 / ST02 / ST04）。
 *
 * **中身は端末の保存領域の区切りファイルに置く**（`SegmentStore`。深掘り 第 2 回 / ST04 の C7）。
 * インスタンスの中だけに積むと `START_STICKY` の立て直しで消え、1 本の文字列に全件を読むと 90 日ぶんで落ちる。
 *
 * 位置取得は前景サービスの糸から、送信は別の契機から触るので同期する。
 * **保持の上限はここでは持たない** —— それは `Retention` の担当（design D2 / D3）。
 */
class Outbox<T : Outboxable>(
    private val store: SegmentStore<T>,
    /** 積んだ時点の経過（`AgeClock.now`）。届いていない時間と常駐の通知の日数の起点（CH33 D5（仮）） */
    private val age: () -> Long,
    /** 書けなかった記録を数える口。**記録だけが持つ**（生存信号と破棄の報告は数えない） */
    private val writeFailures: WriteFailures<T>? = null,
    /** 積んだ後に呼ぶ（保持の上限の見回りを積む契機に相乗りさせる。新しい契機を起こさない） */
    private val afterAdd: () -> Unit = {},
    /**
     * 積むときに `client_version` の無い行へ書く、この収集アプリの印（ST49 / design D13）。**null なら書かない。**
     * 印を書くのは記録と原本の欠けの置き場だけ —— 生存信号は書かず、破棄の報告は下書きが先に持つ（D15）。
     * 読み戻しと `importLegacy`（古い形の取り込み）は書かない。
     */
    private val stampVersion: String? = null,
    /** いまの送信契約の版。**積む時に行へ焼き込む**（ST50 / D1）。試験だけが差し替える */
    private val contractVersion: () -> Int = { CONTRACT_VERSION },
) {
    /** 置き場に書けなかったもの。**書けるようになったら先に書く**（積んだ順を保つ） */
    private val unwritten = ArrayDeque<Stored<T>>()

    /**
     * 積む。**精度でも件数でもふるい落とさない**（ST01 design D11）。書けたかを返す。
     * 書けなくてもメモリには持つ（次に積むときに書き直す）。
     */
    fun add(unstamped: T): Boolean {
        // **積む 1 か所で版を焼き込む**。送るときは積んだ値のまま（更新の後も変えない。ST50 / D1）
        @Suppress("UNCHECKED_CAST")
        val request = unstamped.withContractVersion(contractVersion()) as T
        val ok = synchronized(this) {
            val enq = age()
            val json = stampVersion?.let { store.stamped(request, it) }
            val written = flushUnwritten() && store.append(request, enq, json)
            if (!written) {
                unwritten.addLast(Stored(request, enq, json))
                writeFailures?.failed(request)
                // **メモリに持ちきれない分は手放す**（端末の空きが尽きたまま続くと、メモリで落ちて収集が止まる）。
                // 手放すのは**失ったことを報告できる置き場だけ**（記録）。生存信号と破棄の報告は数えを持たないので、
                // 手放すと痕跡なく消える（review R32。量は 1 日数件で、メモリに持ちきれないほど溜まらない）
                val failures = writeFailures
                if (failures != null) {
                    while (unwritten.size > MAX_UNWRITTEN) failures.lost(unwritten.removeFirst().item)
                }
            }
            written
        }
        // **錠の外で呼ぶ**（review R14）。錠を持ったまま上限の見回りへ入ると、見回りの錠 → 置き場の錠の順で
        // 入ってくる送信の糸と行き違い、位置の取得も送信も止まる
        afterAdd()
        return ok
    }

    /**
     * ST01 / ST02 の JSONL から取り込む（`migrateLegacyOutbox`）。**書けなかった記録を数えない・メモリに持たない** ——
     * 元のファイルが残ることがその記録の置き場になる（数えると、取り込み直した記録を「失った」とも報告する。review R7）。
     */
    @Synchronized
    fun importLegacy(items: List<T>, enqAgeMs: Long): Boolean = flushUnwritten() && store.appendAll(items, enqAgeMs)

    private fun flushUnwritten(): Boolean {
        while (unwritten.isNotEmpty()) {
            val next = unwritten.first()
            if (!store.append(next.item, next.enqAgeMs, next.json)) return false
            unwritten.removeFirst()
            writeFailures?.recovered(next.item)
        }
        return true
    }

    /**
     * 送信に載せる分。先頭（最も古いもの）から最大 `limit` 件で、`skip` の識別子は飛ばす。
     * **全件をメモリに載せない**（spec「読み戻しでメモリに載る件数は 1 回に載る件数を超えない」）。
     */
    @Synchronized
    fun head(limit: Int, skip: Set<String> = emptySet(), maxVersion: Int = Int.MAX_VALUE): List<T> =
        headStored(limit, skip, maxVersion).map { it.item }

    /** `head` の、行の JSON つき。送り出しが使う（行の JSON をそのまま送る。ST49 / design D3（仮））。 */
    @Synchronized
    fun headStored(
        limit: Int,
        skip: Set<String> = emptySet(),
        maxVersion: Int = Int.MAX_VALUE,
        skipSources: Set<String> = emptySet(),
    ): List<Stored<T>> {
        val out = ArrayList(store.head(limit, skip, maxVersion, skipSources))
        for (u in unwritten) {
            if (out.size >= limit) break
            val wanted = u.item.id !in skip && u.item.contractVersion <= maxVersion &&
                u.item.logicalSource !in skipSources
            if (wanted) out += u
        }
        return out
    }

    /** 契約の版が `version` より新しい行が未送信にあるか（S-01 の更新を待つ理由の（a）。ST50 / D9）。 */
    @Synchronized
    fun hasVersionAbove(version: Int): Boolean =
        unwritten.any { it.item.contractVersion > version } || store.hasVersionAbove(version)

    /** 最も古い未送信（積んだときの経過つき）。上限の見回りと知らせが使う。 */
    @Synchronized
    fun oldest(): Stored<T>? = store.head(1).firstOrNull() ?: unwritten.firstOrNull()

    /** 指定したソースで最も古い未送信。破棄の報告の範囲を同じソースの記録で閉じるために使う。 */
    @Synchronized
    fun oldest(logicalSource: String): Stored<T>? =
        store.oldest(logicalSource) ?: unwritten.firstOrNull { it.item.logicalSource == logicalSource }

    /**
     * 指定したソースの未送信の件数と、[skip] を除いた最も古いものの積んだときの経過（CH35 / D14・D16）。
     * [skip]（送れない記録の台帳）の記録は件数には数え、最も古いものを探すときは飛ばす。**1 件ずつ読んで溜めない。**
     */
    @Synchronized
    fun unsentOf(logicalSource: String, skip: Set<String> = emptySet()): UnsentSummary {
        var count = 0
        var oldest: Long? = null
        val visit: (Stored<T>) -> Unit = { s ->
            if (s.item.logicalSource == logicalSource) {
                count++
                if (s.item.id !in skip && (oldest == null || s.enqAgeMs < oldest!!)) oldest = s.enqAgeMs
            }
        }
        store.forEachStored(visit)
        unwritten.forEach(visit)
        return UnsentSummary(count, oldest)
    }

    /** 未送信が `n` 件より多いか（溜まっている間は続けて送る。design D12）。 */
    @Synchronized
    fun hasMoreThan(n: Int): Boolean =
        unwritten.size > n || store.hasMoreThan(n - unwritten.size)

    /**
     * 件数と、`timeOf` の最も古い・新しい時刻（送り先の保留の件数と期間。ST56）。**1 件ずつ読んで溜めない** ——
     * [snapshot] で全部を載せると、溜まった置き場（90 日分・1.9 GB）でアプリがメモリ切れで落ちる（review/code.md R46）。
     */
    @Synchronized
    fun span(timeOf: (T) -> java.time.Instant?): DestinationBacklog {
        var count = 0
        var oldest: java.time.Instant? = null
        var newest: java.time.Instant? = null
        val visit: (T) -> Unit = { item ->
            count++
            val at = timeOf(item)
            if (at != null) {
                if (oldest == null || at < oldest) oldest = at
                if (newest == null || at > newest) newest = at
            }
        }
        store.forEachItem(visit)
        unwritten.forEach { visit(it.item) }
        return DestinationBacklog(count, oldest, newest)
    }

    /** 先頭から 1 件ずつ流し読みする（書き込み済みの区切り → メモリだけの分）。全件をメモリに載せない。 */
    @Synchronized
    fun forEachItem(visit: (T) -> Unit) {
        store.forEachItem(visit)
        unwritten.forEach { visit(it.item) }
    }

    /**
     * [forEachItem] と同じ流し読みで、**全部を読み切れたか**を返す（読めない区切りがあれば偽。CH33 review/code.md R3）。
     * 読む間は錠を持つ（[presentOf] と同じ代償）ので、呼び手は回数を絞る。
     */
    @Synchronized
    fun forEachItemComplete(visit: (T) -> Unit): Boolean {
        val complete = store.forEachItemComplete(visit)
        unwritten.forEach { visit(it.item) }
        return complete
    }

    /**
     * `ids` のうち、まだ未送信にあるもの。読み切れなかったら null（CH34 / 送れない記録の台帳の見直し。review/code.md R14）。
     * **全区切りを読む**ので送信の経路では使わない（起動の時点に 1 度だけ、主糸の外で）。
     * 読む間は錠を持つので、未送信が大きいとその間 [add] が待たされる（[span] と同じ型。review/code.md R19）。
     * 台帳が空なら呼ばれない（[TooLargeLedger.releaseMissing]）ので、待たされるのは 413 で送れない行を覚えている起動だけ。
     * 錠を外して読むと、読む間の [remove] と区切りの片付けで行を「無い」と取り違えるので、この代償を受け入れる。
     */
    @Synchronized
    fun presentOf(ids: Set<String>): Set<String>? {
        if (ids.isEmpty()) return emptySet()
        return store.presentOf(ids)?.let { found -> found + unwritten.map { it.item.id }.filter { it in ids } }
    }

    /** いま溜まっているもの全部。**試験と診断のため** —— 送信は `head` を使う。 */
    @Synchronized
    fun snapshot(): List<T> = store.readAll() + unwritten.map { it.item }

    /** 件数。**全区切りを読む**ので送信の経路では使わない。 */
    @Synchronized
    fun size(): Int = store.count() + unwritten.size

    /**
     * 送れたものだけを取り除く。**識別子で消す** —— 送信中に新しい記録が積まれても取り違えないため。
     * **残りを書き直さない**（`.acked` への追記だけ）。
     */
    @Synchronized
    fun remove(ids: Collection<String>): Boolean {
        val gone = ids.toHashSet()
        val sentFromMemory = unwritten.filter { it.item.id in gone }
        if (sentFromMemory.isNotEmpty()) {
            unwritten.removeAll { it.item.id in gone }
            // メモリにだけあったものが送れた —— 失われていないので数えを戻す
            sentFromMemory.forEach { writeFailures?.recovered(it.item) }
        }
        return store.remove(gone - sentFromMemory.mapTo(HashSet()) { it.item.id })
    }

    /** 置き場のバイトが `maxBytes` 以下になるまで先頭から取り除く（空きが足りないとき。CH33 D3（仮））。証拠を書けたときだけ消す。 */
    @Synchronized
    fun dropUntilBytes(
        maxBytes: Long,
        commit: (List<Stored<T>>) -> Boolean,
        rollback: (List<Stored<T>>) -> Unit,
    ): Int = store.dropUntilBytes(maxBytes, commit, rollback)

    /** 置き場の取り除かれていない行のバイト（空きが足りないときに捨てる量の勘定。CH33 D3（仮））。 */
    @Synchronized
    fun bytes(): Long = store.liveBytes()

    /** 取り除いたが、区切りがまだ消えていないので空きに戻っていないバイト（CH33 / D3（仮）。review/code.md R9）。 */
    @Synchronized
    fun pendingFreeBytes(): Long = store.pendingFreeBytes()

    companion object {
        /** 書けなかった記録をメモリに持つ上限（位置で約 1 週間ぶん）。超えた分は `lost` で報告する */
        const val MAX_UNWRITTEN: Int = 10_000

        /**
         * 置き場を関心にしない呼び出し（試験・移行）のための組み立て。
         * 時計は壁時計ではなく**単調時計**を使う（`JvmDeviceClock`）。
         */
        fun <T : Outboxable> inDir(
            dir: File,
            serializer: KSerializer<T>,
            stampVersion: String? = null,
            contractVersion: () -> Int = { CONTRACT_VERSION },
            log: (String) -> Unit,
        ): Outbox<T> {
            val clock = AgeClock(JvmDeviceClock, File(dir, "age-clock.txt"), log)
            return Outbox(
                SegmentStore(File(dir, "segments"), serializer, File(dir, "unreadable.jsonl"), log),
                age = clock::now,
                stampVersion = stampVersion,
                contractVersion = contractVersion,
            )
        }
    }
}

/** 1 ソースの未送信の件数と、台帳の記録を除いた最も古いものの積んだときの経過（無ければ null。CH35 / D16）。 */
data class UnsentSummary(val count: Int, val oldestEnqAgeMs: Long?)

/** JVM の時計（試験と、端末の時計を使わない組み立てのため）。起動回数は持たない。 */
object JvmDeviceClock : DeviceClock {
    override fun wallMs(): Long = System.currentTimeMillis()

    override fun monoMs(): Long = System.nanoTime() / 1_000_000

    override fun bootCount(): Int? = null
}
