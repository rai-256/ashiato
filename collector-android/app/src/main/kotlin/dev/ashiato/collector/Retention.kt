// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import java.time.Instant
import java.time.format.DateTimeParseException

/**
 * 端末の保持の値（ST04 / FR-8 / FR-9 / NFR-7 / CH33 D12）。**値はここにだけ置く。**
 *
 * 試験だけが差し替える（`Config.overrideForTest` と同じ形）。**期限（日数）と未送信の総量の上限は持たない** ——
 * 未送信は、端末の空きが足りないときだけ要る分を古い順に捨てる（CH33 の本人の決定）。
 */
data class RetentionPolicy(
    /** 空きの下限 = 端末の全容量 × この比率（D2（仮）） */
    val lowSpaceRatio: Double = 0.02,
    /** 「空きが近づいた」の線 = 下限 × この倍率（D9（仮）） */
    val nearFactor: Int = 2,
    /** 「届いていない」と判定する、最後に届いてからの経過（D5（仮）） */
    val unreachableMs: Long = AgeClock.DAY_MS,
    /** 届いていない知らせを出してよい時間帯の始まり（時。端末の現地時刻） */
    val activeFromHour: Int = 8,
    /** 同じ時間帯の終わり（時。この時刻の前まで） */
    val activeUntilHour: Int = 21,
) {
    /** 全容量に比例した空きの下限（バイト） */
    fun lowSpaceFloorBytes(totalBytes: Long): Long = Math.round(totalBytes * lowSpaceRatio)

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
 * 捨てる前に OS に空けさせる書く余地（証拠の下書きと `.acked` の追記の分。CH33 / D3（仮）。review/code.md R15）。
 * 空きを 2 つの読み方の大きい方で読むので、消せるキャッシュを数えた空きはあっても、キャッシュを数えない空きは 0 に近いことがある。
 */
const val DROP_RESERVE_BYTES: Long = 1L shl 20

/**
 * 保持の処理（ST04 / CH33 D1・D3（仮）・D4（仮））。
 *
 * - **期限では捨てない。** 端末の空き（2 つの読み方の大きい方）が下限を切り、未送信の記録のバイトが不足分以上あるときだけ、
 *   「未送信のバイト − 不足分」まで積んだ順の古いものから行単位で捨てる。捨てる途中で空きを読み直さない
 * - 空きが読めない回は 1 件も捨てず、ログに種別だけを残す（続く間は 1 回）
 * - **記録の置き場だけにかける** —— 生存信号・破棄の報告・原本の置き場は触らない
 * - 捨てた記録はその場で破棄の報告に数える（`DropLedger`。理由は `bytes`）
 */
class Retention<T : Retainable>(
    private val records: Outbox<T>,
    private val ledger: DropLedger,
    private val space: StorageSpace,
    private val policy: () -> RetentionPolicy = { RetentionPolicy.current },
    private val log: (String) -> Unit = {},
    /** 捨てた記録の宛先（ST09 / 原本の送り待ちが欠けになる。design D8）。**置き場から消えた後**に呼ぶ */
    private val onDropped: (List<T>) -> Unit = {},
    /** 捨てた件数の宛先（CH33 / D9（仮）の「捨てた知らせ」）。**置き場から消えた後**に呼ぶ */
    private val onDroppedCount: (Int) -> Unit = {},
) {
    private var unreadableLogged = false

    /** 保持の処理を 1 回かける。捨てた件数を返す。 */
    @Synchronized
    fun enforce(): Int {
        val p = policy()
        val reading = runCatching { space.read() }.getOrDefault(SpaceReading(null, null, null))
        val free = reading.freeBytes
        val total = reading.totalBytes
        if (free == null || total == null) {
            if (!unreadableLogged) {
                log(Telemetry.line("retention_space_unreadable", source = null))
                unreadableLogged = true
            }
            return 0
        }
        unreadableLogged = false
        // 取り除いたが区切りごと消えるまで空きに戻らないバイトは、戻るものとして数える（前の契機で捨てた分を、
        // 空きが戻っていないからと捨て直さない。review/code.md R9）
        val shortfall = p.lowSpaceFloorBytes(total) - free - records.pendingFreeBytes()
        val live = records.bytes()
        // 足りている・未送信を全部捨てても下限に戻らないなら、1 件も捨てない
        if (shortfall <= 0 || live < shortfall) return 0
        // 捨てるには証拠と `.acked` を書く。消せるキャッシュがあるなら先に書く余地を空けさせる（review/code.md R15）
        runCatching { space.reserve(DROP_RESERVE_BYTES) }
        return dropBy(DropReason.BYTES) { commit, rollback ->
            records.dropUntilBytes(live - shortfall, commit, rollback)
        }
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
            runCatching { onDroppedCount(n) }.onFailure {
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
}

/**
 * 常駐の通知の本文に、未送信の日数を出す（ST04 / 深掘り Q5）。
 *
 * - 数えるのは**保持の上限の対象になる記録だけ**（生存信号と破棄の報告は数えない。spec R9）
 * - 最も古い未送信が積んでから 1 日以上なら、常駐の通知の本文に日数を出す
 * - 音の鳴る知らせはここでは出さない（[UndeliveredNotifier]・[SpaceNotifier]。CH33 D6（仮））
 */
class RetentionNotifier(
    private val records: Outbox<*>,
    private val age: () -> Long,
    private val alerts: RetentionAlerts,
    /**
     * 常駐の通知の本文（tasks 5.4 / 独立レビュー R10）。**既定を置かない** ——
     * 置くと「位置を記録しています」の決め打ちが名乗り忘れの形で戻る。組み立ては [ongoingBaseText]。
     */
    private val baseText: String,
    /** 送れない記録の台帳の識別子。**最も古い未送信の数えから外す**（CH34 / D10 の K3。docs/handoff/CH33.md の 2.） */
    private val held: () -> Set<String> = { emptySet() },
) {
    private var lastText: String? = null

    @Synchronized
    fun update() {
        val heldIds = held()
        // 台帳に載った記録は送らないと決めた記録なので、日数に数えない（CH34 / D10。空きが足りないときはほかと同じに捨てる）
        val oldest = if (heldIds.isEmpty()) records.oldest() else records.headStored(1, skip = heldIds).firstOrNull()
        // 0 から数え直す前に積んだ記録は、数え直した時に積んだものとして数える（review/code.md R31）
        val elapsed = oldest?.let { AgeClock.sinceEnqueued(age(), it.enqAgeMs) }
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
 * **1 件も取り除けなかったら止める** —— 断られ続ける記録だけが溜まっていると、いつまでも止まらない（spec R5）。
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
    /** 記録の送信が 1 件以上を受理され、未送信から取り除いたときに呼ぶ（「最後に届いた時」を書く。CH33 D5（仮）） */
    private val onDelivered: () -> Unit = {},
    /** 記録より先に、止める操作を送って止める時間を聞く（issue #612）。S-01 が答えた契機だけ呼ぶ */
    private val beforeRecords: () -> Unit = {},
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
        // 届かないと分かった契機では、もう一度待たない
        if (answer !is ContractAnswer.Transient && answer !is ContractAnswer.ChannelMismatch) {
            runCatching { beforeRecords() }.onFailure {
                log(Telemetry.line("pause_sync_crashed", source = null, error = it.javaClass.simpleName))
            }
        }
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
            if (flushed != null && flushed.accepted > 0 && flushed.removed > 0) {
                runCatching { onDelivered() }.onFailure {
                    log(Telemetry.line("delivered_mark_crashed", source = null, error = it.javaClass.simpleName))
                }
            }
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
