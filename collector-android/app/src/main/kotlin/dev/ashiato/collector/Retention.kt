// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import java.io.File
import java.io.IOException
import java.time.Instant
import java.time.format.DateTimeParseException

/**
 * 端末の保持の上限（ST04 / FR-8 / FR-9 / NFR-7 / design D15）。**値はここにだけ置く。**
 *
 * 試験だけが差し替える（`Config.overrideForTest` と同じ形）。**本番では常に 90 日 / 2 GB / 83 日。**
 */
data class RetentionPolicy(
    /** 積んでから、この経過を**超えた**記録を捨てる（深掘り Q4） */
    val maxAgeMs: Long = 90 * AgeClock.DAY_MS,
    /** 記録の未送信のバイトがこれを超えたら、積んだ順の古いものから捨てる（C4） */
    val maxBytes: Long = 2L * 1024 * 1024 * 1024,
    /** 最も古い未送信がこの経過に達したら 1 回鳴らす（上限の 7 日前。深掘り Q5） */
    val alertAgeMs: Long = 83 * AgeClock.DAY_MS,
) {
    companion object {
        val DEFAULT = RetentionPolicy()

        @Volatile
        private var override: RetentionPolicy? = null

        val current: RetentionPolicy get() = override ?: DEFAULT

        internal fun overrideForTest(policy: RetentionPolicy) {
            override = policy
        }

        internal fun clearOverrideForTest() {
            override = null
        }
    }
}

/**
 * 保持の上限をかける（ST04 / 深掘り Q1 / Q4 / C1 / C4 / C10 / design D2 / D3 / D13）。
 *
 * - **送れない理由を見ない**（本人の決定 Q1）—— 到達できない・断られ続ける・設定が揃っていない、のどれでも同じ
 * - 90 日は**積んでから**、時計の飛びに影響されない経過で数える（`AgeClock`）
 * - 2 GB は記録の置き場のバイトで数え、積んだ順の古いものから行単位で捨てる
 * - **記録の置き場だけにかける** —— 生存信号と破棄の報告は別の置き場で、ここは触らない（C1 / C2）
 * - 捨てた記録はその場で破棄の報告に数える（`DropLedger`）
 */
class Retention<T : Retainable>(
    private val records: Outbox<T>,
    private val ledger: DropLedger,
    private val age: () -> Long,
    private val policy: () -> RetentionPolicy = { RetentionPolicy.current },
    private val log: (String) -> Unit = {},
    /** 捨てた記録の宛先（ST09 / 原本の送り待ちが欠けになる。design D8）。**置き場から消えた後**に呼ぶ */
    private val onDropped: (List<T>) -> Unit = {},
    /** 90 日の側が飛ばす識別子（送れない記録の台帳。CH34 / D10）。2 GB の側は見ない */
    private val held: () -> Set<String> = { emptySet() },
) {
    /** 上限をかける。捨てた件数を返す。 */
    @Synchronized
    fun enforce(): Int {
        val p = policy()
        val now = age()
        // 90 日を先に見る（理由が違う破棄は別の報告になる。spec）
        val byAge = dropBy(DropReason.AGE) { commit, rollback ->
            records.dropHead({ now - it.enqAgeMs > p.maxAgeMs }, commit, rollback, held())
        }
        val byBytes = dropBy(DropReason.BYTES) { commit, rollback ->
            records.dropUntilBytes(p.maxBytes, commit, rollback)
        }
        return byAge + byBytes
    }

    private fun dropBy(
        reason: DropReason,
        run: (commit: (List<Stored<T>>) -> Boolean, rollback: (List<Stored<T>>) -> Unit) -> Int,
    ): Int {
        val touched = LinkedHashSet<String>()
        var before: List<DropDraft>? = null
        // 実際に置き場から消えた記録。区切りごとに commit が呼ばれるので、次の commit が来た（= 前の区切りの ack が通った）ときに確定する
        val confirmed = ArrayList<Stored<T>>()
        var pending: List<Stored<T>> = emptyList()
        val n = run(
            { gone ->
                confirmed += pending
                pending = emptyList()
                // **証拠を先に書く**（review R26）。下書きに足して保存できたときだけ、置き場から消させる
                before = ledger.record(reason, gone.map { it.item.logicalSource to instantOf(it.item.eventTime) })
                if (before != null) {
                    // 消すと約束した分だけ。断られた区切りの記録は残るので、宛先に渡さない
                    pending = gone
                    gone.forEach { touched += it.item.logicalSource }
                }
                before != null
            },
            { _ ->
                pending = emptyList()
                before?.let(ledger::restore)
            },
        )
        confirmed += pending
        if (n > 0) {
            runCatching { onDropped(confirmed.map { it.item }) }.onFailure {
                log(Telemetry.line("retention_hook_crashed", source = null, error = it.javaClass.simpleName))
            }
            for (source in touched) {
                val remaining = records.oldest(source)?.item?.eventTime?.let(::instantOf)
                ledger.endBatch(source, reason, remaining)
            }
            // **件数と理由の種別だけ**（製造準備 A-2）。捨てた記録の位置・時刻の値は出さない
            log(Telemetry.line("retention_dropped", source = null, count = n, error = reason.wire))
        }
        return n
    }

    private fun instantOf(s: String): Instant? = try {
        Instant.parse(s)
    } catch (e: DateTimeParseException) {
        null
    }
}

/** 端末の通知の出し先。**試験では Robolectric の本物の NotificationManager を使う。** */
interface RetentionAlerts {
    /** 常駐の通知の本文を差し替える */
    fun ongoing(text: String)

    /**
     * 音の鳴る通知を 1 回出す。出せなかったら（権限が無い）false。
     * [contractHeadline] は S-01 の更新を待っているときの案内（ST50 / D6・D24（仮））。本文へ添える
     */
    fun alert(days: Int, contractHeadline: String? = null): Boolean
}

/**
 * 上限が近づいたことを端末で知らせる（ST04 / 深掘り Q5 / design D11（仮））。
 *
 * - 数えるのは**保持の上限の対象になる記録だけ**（生存信号と破棄の報告は数えない。spec R9）
 * - 最も古い未送信が積んでから 1 日以上なら、常駐の通知の本文に日数を出す
 * - 83 日に達したら音の鳴る通知を 1 回。**鳴らした印を小さなファイルに書き**、83 日を下回ったら印を消す
 */
class RetentionNotifier(
    private val records: Outbox<*>,
    private val age: () -> Long,
    private val alerts: RetentionAlerts,
    private val mark: File,
    /**
     * 常駐の通知の本文（tasks 5.4 / 独立レビュー R10）。**既定を置かない** ——
     * 置くと「位置を記録しています」の決め打ちが名乗り忘れの形で戻る。組み立ては [ongoingBaseText]。
     */
    private val baseText: String,
    private val policy: () -> RetentionPolicy = { RetentionPolicy.current },
    private val log: (String) -> Unit = {},
    /** S-01 の更新を待っている間の案内（待っていなければ null。ST50 / D6・D24（仮）） */
    private val contractHeadline: () -> String? = { null },
    /** 送れない記録の台帳の識別子。**最も古い未送信の数えから外す**（CH34 / D10 の K3） */
    private val held: () -> Set<String> = { emptySet() },
) {
    private var lastText: String? = null
    private var blockedLogged = false

    @Synchronized
    fun update() {
        val p = policy()
        val heldIds = held()
        // 台帳に載った記録は捨てないので、日数にも 83 日の知らせにも数えない（CH34 / D10）
        val oldest = if (heldIds.isEmpty()) records.oldest() else records.headStored(1, skip = heldIds).firstOrNull()
        val elapsed = oldest?.let { age() - it.enqAgeMs }
        val days = elapsed?.let { (it / AgeClock.DAY_MS).toInt() } ?: 0
        val text = buildString {
            append(baseText)
            if (elapsed != null && elapsed >= AgeClock.DAY_MS) append(" · 未送信 ").append(days).append(" 日")
            if (heldIds.isNotEmpty()) append(" · 送れない大きな記録 ").append(heldIds.size).append(" 件")
        }
        if (text != lastText) {
            alerts.ongoing(text)
            lastText = text
        }
        if (elapsed != null && elapsed >= p.alertAgeMs) {
            if (!mark.exists()) {
                if (alerts.alert(days, contractHeadline())) {
                    try {
                        mark.parentFile?.mkdirs()
                        mark.writeText(days.toString())
                    } catch (e: IOException) {
                        log(Telemetry.line("retention_mark_failed", source = null, error = e.javaClass.simpleName))
                    }
                } else if (!blockedLogged) {
                    // **出せなかったら印を付けない**（review R39）。付けると、権限を戻しても 83 日を下回るまで鳴らない。
                    // ログは 1 度だけ（5 分ごとに積み上げない）
                    log(Telemetry.line("retention_alert_blocked", source = null, count = days))
                    blockedLogged = true
                }
            }
        } else if (mark.exists()) {
            // 送れて古い分が無くなった。次の長い圏外ではまた鳴る
            if (!mark.delete()) log(Telemetry.line("retention_mark_delete_failed", source = null))
            blockedLogged = false
        }
    }
}

/**
 * 常駐の通知の本文（tasks 5.4 / 独立レビュー R10）。
 *
 * **ソースの数に合わせる。** ST06 より前は「位置を記録しています」で決め打ちだった ——
 * 2 本目を足した日に文言だけが位置のまま残り、本人の端末には
 * 「位置を記録しています」と出たままアプリ利用が集められる。
 *
 * 数えるのは**登録簿に載る名前の数**（`SourceCadence`）。アプリ利用がイベントと集計の
 * 2 本に分かれているのは受け手の都合だが、**端末が名乗る名前もその 2 本**なので、
 * ここで畳んで「2 種類」と見せると、画面に出るソースの数と食い違う。
 */
fun ongoingBaseText(sources: Int): String = "$sources 種類の記録を集めています"

/**
 * 送信の契機 1 回ぶん（ST04 / 深掘り Q6 / design D12（仮））。
 *
 * **溜まっている間は間隔を待たずに続けて送る。** ST01 の D9（5 分ごと・1 回 200 件）だと 90 日ぶんに約 55 時間かかり、
 * 古い順に並んでいるので**その間に生まれる新しい記録が NFR-1 の 1 時間を超える**。
 *
 * 続けるのは、記録の送信が 200 か 400 で答えられ、1 件以上を取り除けて、まだ 1 回に載る件数より多く残っているときだけ。
 * **1 件も取り除けなかったら止める** —— 断られ続ける記録だけが溜まっていると、90 日まで止まらない（spec R5）。
 * 続けて送る 1 回ごとに、生存信号と破棄の報告も送る（記録の溜まりが待たせない）。
 */
class Drainer(
    private val records: Sender<IngestRequest>,
    private val recordsOutbox: Outbox<IngestRequest>,
    private val beats: Sender<HeartbeatRequest>,
    private val drops: Sender<DropReport>,
    private val ledger: DropLedger,
    /** 原本の欠けの報告の送り手（ST09。D11）。**記録の上限の外の置き場**。無ければ送らない */
    private val missing: Sender<MediaMissingReport>? = null,
    /** 記録を送った後に呼ぶ（原本の送り手を起こす。ST09 / D9）。長くかかるので呼び先は自分の糸で走らせる */
    private val afterRecords: (ContractAnswer?) -> Unit = {},
    /**
     * 契機の頭の `GET /contract` の確かめと、「S-01 の更新を待っている」状態（ST50 / D9・D18（仮））。
     * 無ければ確かめず、全部を送る（版の取り決めの前から使う試験）。
     */
    private val contract: ContractGuard? = null,
    /** 原本の送り待ちに版 > A の行があるか（D9 の（a））。台帳はメモリにあるので安い */
    private val originalsAhead: (Int) -> Boolean = { false },
    /** 契機の終わりに、いまの理由を渡す（画面と通知。ST50 / D6）。確かめを 1 度でも終えてから */
    private val onContract: (ContractReasons) -> Unit = {},
    private val onChannelMismatch: (Boolean) -> Unit = {},
    /** 上限の見回りと知らせ。**送る前に**呼ぶ（送れない理由を問わず上限をかける） */
    private val maintenance: () -> Unit = {},
    private val log: (String) -> Unit = {},
    /** 送り先変更の保留。すべての送信経路はこの門を通る。 */
    private val destination: DestinationGate? = null,
    private val onDestination: (DestinationBacklog) -> Unit = {},
    /** 続けて送る回数の上限（止まらない不具合から端末を守るだけ。90 日ぶんは 648 回） */
    private val maxRounds: Int = 100_000,
) {
    /** 1 回の契機。記録を送った回数を返す。 */
    fun tick(): Int {
        var rounds = 0
        // **上限は保留の間も当てる**（spec「保持の上限（FR-8）は今どおり当たる」。review/code.md R4）
        runMaintenance()
        // **保留の間は確かめも送らない** —— 新しい送り先が受けてよいのは保存の時の `GET /contract` だけ（R4）
        if (destination?.blocked == true) {
            runCatching { onDestination(destination?.summary ?: DestinationBacklog.EMPTY) }
            return 0
        }
        // **確かめは 1 つの契機で 1 回**。続けて送る間も同じ答えを使い、覚えない（D18（仮））
        val answer = contract?.let { runCatching { it.ask() }.getOrDefault(ContractAnswer.Transient) }
        val outcomes = ArrayList<ContractOutcome>()
        // 続けて送っている間に別の送り先が保存されたら（保存と同じ編集で保留が立つ）、次の 1 本から送らない。
        // 送り先は要求ごとに読むので、頭の 1 回の確かめだけでは残りが新しい送り先へ届く（review/code.md R31）
        val held = { destination?.blocked == true }
        while (true) {
            // 頭の 1 回は上で回した。続けて送る 2 回目からここで回す
            if (rounds > 0) runMaintenance()
            if (held()) break
            // **記録の送信が落ちても生存信号と破棄の報告は送る**（ST02 と同じ規律）
            val flushed = runCatching { records.flush(answer) }.onFailure {
                log(Telemetry.line("flush_crashed", source = null, error = it.javaClass.simpleName))
            }.getOrNull()
            if (held()) break
            runCatching { beats.flush(answer) }.onFailure {
                log(Telemetry.line("heartbeat_flush_crashed", source = null, error = it.javaClass.simpleName))
            }
            // **送信に載せる前に凍結する**（spec「送ろうとした報告は書き換えられない」）
            if (held()) break
            runCatching {
                ledger.freeze()
                drops.flush(answer)
            }.onFailure {
                log(Telemetry.line("drops_flush_crashed", source = null, error = it.javaClass.simpleName))
            }
            if (held()) break
            runCatching { missing?.flush(answer) }.onFailure {
                log(Telemetry.line("missing_flush_crashed", source = null, error = it.javaClass.simpleName))
            }
            outcomes += listOfNotNull(records, beats, drops, missing).map { it.lastContract }
            rounds++
            val keepGoing = flushed != null && flushed.responded && flushed.removed > 0 &&
                rounds < maxRounds && recordsOutbox.hasMoreThan(MAX_BATCH)
            if (!keepGoing) break
        }
        if (rounds > 1) log(Telemetry.line("drained", source = null, count = rounds))
        val guard = contract
        if (guard != null && answer != null) {
            settleContract(guard, answer, outcomes)
            // 再起動の直後は理由がメモリに無い。読める答えを 1 度得るまでは、通知を消すことも画面を消すこともしない
            // （待っている理由が立てば出す。404 が続く S-01 で再起動の後に知らせが止まらないように。final review R3）
            if (guard.gate.decided) {
                runCatching { onContract(guard.gate.reasons) }.onFailure {
                    log(Telemetry.line("contract_notice_crashed", source = null, error = it.javaClass.simpleName))
                }
                runCatching { onChannelMismatch(guard.gate.channelMismatch) }.onFailure {
                    log(Telemetry.line("channel_notice_crashed", source = null, error = it.javaClass.simpleName))
                }
            }
        }
        runCatching { afterRecords(answer) }.onFailure {
            log(Telemetry.line("originals_kick_crashed", source = null, error = it.javaClass.simpleName))
        }
        return rounds
    }

    private fun runMaintenance() {
        runCatching { maintenance() }.onFailure {
            log(Telemetry.line("maintenance_crashed", source = null, error = it.javaClass.simpleName))
        }
    }

    /** 契機の結果を状態へ取り込む。**待っている状態を抜けたら、断られて飛ばす印を捨てる**（D14）。 */
    private fun settleContract(guard: ContractGuard, answer: ContractAnswer, outcomes: List<ContractOutcome>) {
        val withOriginals = if (answer is ContractAnswer.Version) {
            outcomes + ContractOutcome(ahead = originalsAhead(answer.version))
        } else {
            outcomes
        }
        val left = runCatching { guard.settle(answer, withOriginals) }.onFailure {
            log(Telemetry.line("contract_settle_crashed", source = null, error = it.javaClass.simpleName))
        }.getOrDefault(false)
        if (left) {
            records.clearSkipped()
            beats.clearSkipped()
            drops.clearSkipped()
            missing?.clearSkipped()
        }
    }
}
