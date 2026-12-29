// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.security.MessageDigest
import java.time.Instant
import java.time.ZoneId

const val MEDIA_PHOTO_SOURCE: String = "c01-photo"
const val MEDIA_SCREENSHOT_SOURCE: String = "c01-screenshot"
const val MEDIA_IMAGE_SOURCE: String = "c01-image"
const val MEDIA_VIDEO_SOURCE: String = "c01-video"

private val SCREENSHOT_DIRS = listOf("DCIM/Screenshots/", "Pictures/Screenshots/")

/** 論理ソースを保存先のフォルダで決める（design D3（仮）の表）。最初に決めたもので固定する呼び手の責任。 */
fun mediaLogicalSource(kind: MediaKind, relativePath: String?): String {
    val path = relativePath.orEmpty()
    return when {
        kind == MediaKind.VIDEO -> MEDIA_VIDEO_SOURCE
        SCREENSHOT_DIRS.any { path.startsWith(it) } -> MEDIA_SCREENSHOT_SOURCE
        path.startsWith("DCIM/") -> MEDIA_PHOTO_SOURCE
        else -> MEDIA_IMAGE_SOURCE
    }
}

/**
 * 原文の指紋に入れない列。番号の振り直しや世代の数の上がりだけでは「原文が変わった」と数えない
 * （一覧が作り直されても記録を送り直さない。Scenario「一覧が作り直されても記録は増えない」）。
 */
private val VOLATILE_COLUMNS = setOf("_id", "generation_added", "generation_modified")

sealed interface MediaScanResult {
    /** 読めた。[enqueued] は未送信への登録を試みた記録の数（消えた事実を含む） */
    data class Scanned(val enqueued: Int, val fullReconcile: Boolean) : MediaScanResult

    /** 読めない状態。何もしていない（台帳も印も動かさない） */
    data class Unavailable(val reason: String) : MediaScanResult

    /** 途中で積めなかった・開けなかったものがある。印を進めていないので次の契機に取り直す */
    data class Held(val enqueued: Int) : MediaScanResult
}

/**
 * 1 回の契機の結果を、4 つのソースへ配る形（design D22）。
 * [unavailable] があれば何も読んでいない（権限が無い）。[failedStages] は、そのソースの項目のどれかが失敗した最後の段。
 * 失敗の無いソース（0 件のソースを含む）が成功。
 */
class MediaScanOutcome(val unavailable: String?, val failedStages: Map<String, MediaStage>)

/** 読み手が端末と利用者について聞く口（時計・地域・利用者・端末・記録の識別子・アクセスの状態）。 */
class MediaScanEnvironment(
    /** 写真の位置の権限が無ければ [MediaAccess.NO_LOCATION]（Q15）。それ以外の状態より先に答える */
    val access: () -> MediaAccess,
    val now: () -> Instant,
    val zone: () -> ZoneId,
    val userId: () -> String,
    val deviceId: String,
    val newId: () -> String,
)

/**
 * 端末の写真・画像・動画の一覧を読んで、記録を未送信に積む（tasks 3.1 / design D1・D2・D3・D5）。
 * 1 回の呼びで: 置き場ごとに世代の数を聞き、変わっていれば変わった行を 200 件ずつ読む。全部の突き合わせが
 * 要るとき（前回から 24 時間・時計が戻った・一覧の版が変わった・初回）は一覧の全部を読み、消えた事実も判定する。
 *
 * - **ハッシュを計算し直すのは、新しい項目か、大きさ・`DATE_MODIFIED`・`GENERATION_MODIFIED` が台帳と違う項目だけ**
 * - 同じハッシュの記録をすでに送っていれば新しい記録にしない（C17）。原文だけ違えば同じ外部識別子で送り直す（D4）
 * - 中身が変わったら `previous_sha256` を持つ新しい記録（Q7）
 * - **ファイルを開く前に位置の権限を見る**（Q15）。無ければ何も読まない
 */
// 一覧・ファイル・未送信・台帳・環境は差し替え口（試験）。CH30 で原本の欠けの報告口と大きい動画の契機が足された
@Suppress("LongParameterList")
class MediaScanner(
    private val listing: MediaListing,
    private val files: MediaFileReader,
    private val outbox: Outbox<IngestRequest>,
    private val store: MediaLedgerStore,
    private val env: MediaScanEnvironment,
    private val log: (String) -> Unit = {},
    /** 流し込みで端末から消えていた動画の原本の欠け `vanished` を報告する口（CH30 D3）。無ければ報告しない */
    private val missing: OriginalMissingReporter? = null,
    /**
     * 一覧の大きさが [ORIGINAL_BODY_LIMIT] を超える動画の行を原本の送り待ちに積んだ走査の後に、1 回呼ぶ
     * （何本積んでも 1 回。通信をしない手元の数えの契機。CH30 D16）。
     */
    private val onLargeVideoQueued: () -> Unit = {},
    /** 止める時間の控え（issue #612） */
    private val pauses: PauseStore? = null,
    /** 読む前に、止める時間を S-01 に聞く（通信する。読み手の糸で呼ぶ） */
    private val askPauses: () -> Unit = {},
) {
    private val paused: Boolean get() = pauses?.isPaused(PauseKind.MEDIA) == true

    /** 止めた時間の物か（出来事の時刻が分からない前の版の行は、止める前に積んだ物） */
    private fun stoppedAt(entry: LedgerEntry): Boolean =
        entry.eventUs?.let { us -> pauses?.spans(PauseKind.MEDIA).orEmpty().any { us in it } } == true

    /**
     * 読み進めた印の保存や台帳の更新が重ならないよう 1 本ずつ。
     * [onOutcome] は 1 回の契機ごとの結果の宛先（生存信号の数えと取得可否。D22）。
     */
    @Synchronized
    fun scan(onOutcome: (MediaScanOutcome) -> Unit = {}): MediaScanResult {
        runCatching(askPauses)
        // **止めている間は一覧も開かない。** 試行にも数えない（生存信号は 0 / 0 で出る）
        return if (paused) MediaScanResult.Unavailable(REASON_PAUSED) else scanUnpaused(onOutcome)
    }

    private fun scanUnpaused(onOutcome: (MediaScanOutcome) -> Unit): MediaScanResult {
        val level = env.access()
        val blocked = when (level) {
            MediaAccess.NONE -> REASON_NO_ACCESS
            MediaAccess.NO_LOCATION -> REASON_NO_LOCATION
            else -> null
        }
        if (blocked != null) {
            onOutcome(MediaScanOutcome(blocked, emptyMap()))
            return MediaScanResult.Unavailable(blocked)
        }
        return scanAllowed(level, onOutcome)
    }

    /** 権限の状態が許したあとの 1 回分。この前に一覧も印も開かない（Q15）。 */
    private fun scanAllowed(level: MediaAccess, onOutcome: (MediaScanOutcome) -> Unit): MediaScanResult {
        val pass = openPass(level)
        if (pass == null || !runPass(pass)) {
            // 作業場を組めない（一覧の置き場・版を読めない）なら、4 つのソースとも読む段で失敗
            val stages = pass?.failedStages ?: ALL_SOURCES.associateWith { MediaStage.READ }
            onOutcome(MediaScanOutcome(REASON_SCAN_FAILED, stages))
            return MediaScanResult.Unavailable(REASON_SCAN_FAILED)
        }
        log(Telemetry.line("media_scan", source = null, count = pass.enqueued))
        onOutcome(MediaScanOutcome(null, pass.failedStages))
        if (pass.largeVideos > 0) runCatching { onLargeVideoQueued() }
        val complete = !pass.held && pass.unreadable.isEmpty()
        if (!pass.held) pauses?.stored(pass.again)
        // 開けない写真があっても、読み直しは終わりにする（終わりにしないと、契機ごとに全部の行を読み続ける）。
        // 開けなかった分は台帳に「飛ばした」まま残り、毎日の全部の突き合わせで試し直す
        if (!pass.held && pass.full && pass.reread != null) pauses?.rereadDone(PauseReread.MEDIA, pass.reread)
        return if (!complete) {
            MediaScanResult.Held(pass.enqueued)
        } else {
            MediaScanResult.Scanned(pass.enqueued, pass.full)
        }
    }

    /**
     * 作業場を組む。組むときにも一覧（置き場・版）と印を読むので、ここで落ちても失敗の試行に数える
     * （try の外で落ちると [onOutcome] が届かず、生存信号が成功のままになる。C19）。落ちたら null。
     */
    @Suppress("TooGenericExceptionCaught")
    private fun openPass(level: MediaAccess): Pass? =
        try {
            Pass(level, env.now(), store.loadCursor(), listing.volumes())
        } catch (e: Exception) {
            log(Telemetry.line("media_scan_crashed", source = null, error = e.javaClass.simpleName))
            null
        }

    /** 作業場を 1 回走らせる。落ちたら false（例外で outcome が届かないと生存信号が成功のままになる。C19）。 */
    @Suppress("TooGenericExceptionCaught")
    private fun runPass(pass: Pass): Boolean =
        try {
            pass.run()
            true
        } catch (e: Exception) {
            log(Telemetry.line("media_scan_crashed", source = null, error = e.javaClass.simpleName))
            false
        }

    /** 1 回の呼びの作業場。 */
    // 1 回の走査の状態（読んだ項目・台帳・止めた段）を共有する段を 1 か所に置く。分けると状態を受け渡す口が増える
    @Suppress("TooManyFunctions")
    private inner class Pass(
        val level: MediaAccess,
        val at: Instant,
        val cursor: MediaCursor,
        val volumes: Set<String>,
    ) {
        var enqueued = 0

        /** 止めていない事になった時間がある。全部の行を見直して、飛ばした物を拾う */
        val reread: Long? = pauses?.rereadFrom(PauseReread.MEDIA)

        /** 送ったが S-01 が入れなかった中身（ハッシュ → 記録の識別子）と、この走査で積み直した分 */
        private val unstored = pauses?.unstored().orEmpty()
        val again = HashMap<String, String>()

        /** この走査で送り待ちに積んだ（積み直した）、大きさが上限を超える動画の行の数 */
        var largeVideos = 0

        /** 積めなかった・書けなかった。消えた事実の判定も全部の突き合わせの印も止める */
        var held = false

        /** 開けなかった項目がある置き場。その置き場の世代の印だけ進めず、次の契機に取り直す（台帳と版は進める） */
        val unreadable = HashSet<String>()

        /** 失敗した段（ソースごとに最後のもの。C19）と、この契機で一覧に見えたソース */
        val failedStages = LinkedHashMap<String, MediaStage>()
        private val listedSources = LinkedHashSet<String>()
        val full: Boolean = fullReconcileDue(
            cursor,
            at,
            // 流し込みが済んでいないうちは、版を上げた後の最初の走査で全部を読む（CH30 D3）。
            // 全部を読めない権限では流し込めないので、毎回の全部読みにはしない
            versionChanged = reread != null || volumes.any { listing.version(it) != cursor.volumes[it]?.version } ||
                (!cursor.videoOriginalsBackfilled && level == MediaAccess.FULL),
        )
        private val ledgers = HashMap<String, MutableMap<Long, LedgerEntry>>()
        private val heldVolumes = HashSet<String>()
        private val versions = HashMap<String, String?>()
        private val generations = HashMap<String, Long>()
        private val untrusted = HashSet<String>()
        private val index = HashIndex()
        private val seen = HashSet<Pair<String, Long>>()
        private val stale = ArrayList<Slot>()

        /** この契機で一覧に見えた項目（流し込みが台帳の行から送り待ちの行を作る材料。CH30 D3） */
        private val listed = HashMap<Pair<String, Long>, MediaListed>()

        /** 一度きりの流し込みをこの契機でやり切った（カーソルに済んだ印を書いてよい） */
        private var backfilled = false

        fun run() {
            for (volume in volumes) {
                versions[volume] = listing.version(volume)
                generations[volume] = listing.generation(volume)
                openLedger(volume)
            }
            for (volume in volumes) scanVolume(volume)
            if (full && level == MediaAccess.FULL && !held) {
                if (!cursor.videoOriginalsBackfilled) backfillVideos()
                judgeVanished()
                backfilled = !cursor.videoOriginalsBackfilled && !held
            }
            advanceCursor()
        }

        private fun openLedger(volume: String) {
            val trust = versions[volume] == cursor.volumes[volume]?.version
            val loaded = store.loadLedger(volume)
            if (trust) {
                ledgers[volume] = loaded
                loaded.values.forEach { index.add(Slot(volume, it, stale = false, fresh = false)) }
            } else {
                // 一覧が作り直された: 番号は信じず、台帳の行は「同じハッシュを探す材料」にだけ使う
                untrusted += volume
                ledgers[volume] = LinkedHashMap()
                for (entry in loaded.values) {
                    val slot = Slot(volume, entry, stale = true, fresh = false)
                    index.add(slot)
                    stale.add(slot)
                }
            }
        }

        private fun scanVolume(volume: String) {
            val previous = cursor.volumes[volume]
            val since = if (full) null else previous?.generation
            val untouched = !full && previous != null && generations[volume] == previous.generation
            var afterId = 0L
            var page: List<MediaListed> = emptyList()
            var pages = 0
            val unsaved = ArrayList<MediaListed>()
            while (!untouched) {
                page = listing.page(volume, afterId, since, SCAN_BATCH)
                page.forEach { handle(volume, it) }
                if (page.isNotEmpty()) {
                    // 途中の保存（落ちた後にハッシュを計算し直さない）は 1・2・4・8… 頁目と最後の頁だけ。毎頁だと台帳の
                    // 全体の書き直しが件数の 2 乗で増える（1 万枚の初回で約 25 万行）。こうすると書く量は件数に比例し、
                    // 落ちても計算し直すのは読んだ分の半分まで（review/code.md R26）
                    pages++
                    unsaved += page
                    afterId = page.last().row.mediaId
                }
                val last = page.size < SCAN_BATCH || cutByPause(volume)
                if (unsaved.isNotEmpty() && (last || pages and (pages - 1) == 0)) {
                    val failed = unsaved.map { sourceOf(it, null) }
                    saveLedger(volume) { failed }
                    unsaved.clear()
                }
                if (last) break
            }
        }

        /**
         * 台帳を書く。保存するのは、この契機で結んだ行 + 作り直しで番号を信じていない古い行（結び直しの完了までディスクに残す）。
         * 書けなければ印を進めず、[failedSources] が挙げるソースの失敗（LEDGER）にする。
         */
        private fun saveLedger(volume: String, failedSources: (List<LedgerEntry>) -> Collection<String>) {
            val current = ledgers.getValue(volume)
            val old = stale.filter { it.volume == volume && it.entry.mediaId !in current }
            val entries = current.values + old.map { it.entry }
            if (store.saveLedger(volume, entries)) return
            markHeld(volume)
            failedSources(entries).forEach { failedStages[it] = MediaStage.LEDGER }
        }

        /** 読んでいる間に止められたら、そこで手を離す。印は進めないので、再開した後に続きから見直す */
        private fun cutByPause(volume: String): Boolean = paused.also { if (it) markHeld(volume) }

        private fun markHeld(volume: String) {
            held = true
            heldVolumes += volume
        }

        private fun handle(volume: String, item: MediaListed) {
            val id = item.row.mediaId
            seen += volume to id
            listed[volume to id] = item
            val entry = if (volume in untrusted) null else ledgers.getValue(volume)[id]
            // 止めた時間の物として飛ばした行は、止めていない事になったら読み直す
            val freed = entry != null && absent(entry) && !stoppedAt(entry)
            if (entry != null && unchanged(entry, item) && !freed) return
            listedSources += sourceOf(item, entry)
            when (val attempt = files.attempt(item)) {
                is MediaFileAttempt.Failed -> {
                    unreadable += volume
                    failedStages[sourceOf(item, entry)] = attempt.stage
                }
                is MediaFileAttempt.Opened -> record(volume, item, entry, attempt.content)
            }
        }

        private fun isStopped(request: IngestRequest): Boolean = pauses?.hits(request) == true

        /** S-01 が入れなかった中身を積み直した。 */
        private fun resent(request: IngestRequest?) {
            val sha = request?.let(::mediaSha) ?: return
            unstored[sha]?.let { again[sha] = it }
        }

        private fun countLargeVideo(source: String, item: MediaListed) {
            if (isLargeVideo(source, item)) largeVideos++
        }

        /** 記録の出来事の時刻（[requestFor] が書く値と同じ。時差の無い撮影時刻は、端末の地域で読む）。 */
        private fun eventMicros(item: MediaListed, content: MediaFileContent): Long? =
            parseMicros(buildMediaRecord(item.row, content.meta, content.sha256, env.zone()).eventTime.toString())

        /** この中身の記録が S-01 に無い（積んでいないか、入れなかった） */
        private fun absent(entry: LedgerEntry) = entry.withheld || entry.sha256 in unstored.keys - again.keys

        /** 読めた項目 1 件を、記録にして積み、台帳を直す。積めなければ台帳は変えず、印も進めない。 */
        private fun record(volume: String, item: MediaListed, entry: LedgerEntry?, content: MediaFileContent) {
            val digest = rawDigestOf(item, content)
            val decision = decide(volume, item, entry?.takeIf(::visible), content.sha256, digest)
            // **止めた時間の物は、記録も原本も積まない。** 台帳にだけ残し、止めていない事になったら積む
            val request = if (decision.send) requestFor(decision, item, content, env).takeUnless(::isStopped) else null
            val stopped = decision.send && request == null
            if (request != null) enqueued++
            // 画像と動画の記録は、**原本の送り待ちを先に足してから**積む（D8・CH30 D1）。
            // 積んだ直後に送り手が受理すると、後から足した行は `ready` にならず `awaiting_record` のまま固まる（R1）。
            // 記録を積めなかったときも行は残す —— `Outbox.add` は書けなくてもメモリに持ち、後で送って受理されうる。
            // 印を進めないので、次の契機は同じ行を新しい記録の識別子に付け替えて積み直す
            val queued = queueOriginal(store.originals, Placed(volume, item, content, at), decision, request)
            // 数えるのは新しく行を足したときだけ（付け替え・何も変わらない項目は前に数えた行。code.md R25）
            if (queued && request != null) countLargeVideo(decision.source, item)
            val added = queued && (request == null || outbox.add(request))
            if (!queued) {
                // 原本の送り待ちを書けなかった。記録も積まず、印を進めず、次の契機に取り直す
                markHeld(volume)
                failedStages[decision.source] = MediaStage.LEDGER
            } else if (!added) {
                markHeld(volume)
                failedStages[decision.source] = MediaStage.ENQUEUE
            } else {
                decision.consumed?.let { slot ->
                    index.remove(slot.volume, slot.entry)
                    ledgers[slot.volume]?.remove(slot.entry.mediaId)
                    stale.remove(slot)
                }
                entry?.let { index.remove(volume, it) }
                val next = LedgerEntry(
                    mediaId = item.row.mediaId,
                    sha256 = content.sha256,
                    size = item.row.sizeBytes ?: 0L,
                    dateModified = item.dateModifiedSec,
                    generationModified = item.generationModified,
                    source = decision.source,
                    trashed = item.trashed,
                    rawDigest = digest,
                    eventUs = eventMicros(item, content),
                    // 積んである記録の更新だけを見送ったのなら、中身はもう届いている
                    withheld = stopped && decision.renew,
                )
                ledgers.getValue(volume)[next.mediaId] = next
                index.add(Slot(volume, next, stale = false, fresh = true))
                resent(request)
            }
        }

        private fun decide(
            volume: String,
            item: MediaListed,
            entry: LedgerEntry?,
            sha: String,
            digest: String,
        ): Decision {
            val twin = index.twinOf(sha, volume, item.row.mediaId, ::visible)
            // 作り直しの途中で落ちた後: 前の契機が結んだ行（同じ番号・同じ中身）は同じ記録の続き
            val own = if (volume in untrusted) {
                stale.firstOrNull {
                    it.volume == volume && it.entry.mediaId == item.row.mediaId && it.entry.sha256 == sha &&
                        visible(it.entry)
                }
            } else {
                null
            }
            return when {
                entry == null && own != null -> Decision(own.entry.source, digest != own.entry.rawDigest, null, own)
                entry != null && entry.sha256 == sha -> Decision(entry.source, digest != entry.rawDigest, null, null)
                // 中身が変わった（Q7）。変わった後の中身がすでに別の項目として記録済みなら増やさない
                entry != null -> Decision(entry.source, twin == null, entry.sha256, null, renew = true)
                twin == null ->
                    Decision(mediaLogicalSource(item.kind, item.row.relativePath), true, null, null, renew = true)
                // 同じ中身が別の名前でも端末にある: 記録は 1 件のまま
                isLive(twin) -> Decision(twin.entry.source, false, null, null)
                // 動かした・番号が振り直された: 同じ記録の更新（原文が違えば送り直す）
                else -> Decision(twin.entry.source, digest != twin.entry.rawDigest, null, twin)
            }
        }

        /**
         * その行の記録が S-01 に見えているか。積んでいない・止めた時間の物なので S-01 が隠した記録は、
         * 「同じ中身がもうある」の相手にしない（再開した後に保存し直した物が消える）
         */
        private fun visible(entry: LedgerEntry): Boolean = !absent(entry) && !stoppedAt(entry)

        private val isLive: (Slot) -> Boolean = { slot ->
            when {
                slot.stale -> false
                slot.fresh -> true
                slot.volume !in volumes -> false
                else -> listing.contains(slot.volume, slot.entry.mediaId)
            }
        }

        /**
         * 一度きりの流し込み（CH30 D3）。記録だけ送って原本の送り待ちに無い動画を、一覧の項目から行を作って足す。
         * 一覧に無い動画は足さず、原本の欠け `vanished` を報告する（消えた事実の記録は [judgeVanished] が出す）。
         * 全部の突き合わせで、消えた事実の判定の前に走る（判定が台帳の行を外す前に読む）。
         */
        private fun backfillVideos() {
            val originals = store.originals
            val liveHashes = index.hashesWhere { !it.stale && (it.fresh || (it.volume to it.entry.mediaId) in seen) }
            for (volume in volumes) {
                ledgers.getValue(volume).values.toList()
                    .filter { it.source == MEDIA_VIDEO_SOURCE && !absent(it) && originals.get(it.sha256) == null }
                    .forEach { backfillVideo(volume, it, originals, liveHashes) }
            }
        }

        /** 流し込みの 1 本。一覧に無ければ欠けを報告し、変わっていなければ原本の送り待ちに積む。 */
        private fun backfillVideo(
            volume: String,
            entry: LedgerEntry,
            originals: OriginalLedger,
            liveHashes: Set<String>,
        ) {
            val item = listed[volume to entry.mediaId]
            when {
                item == null -> if (entry.sha256 !in liveHashes) reportVanishedOriginal(entry)
                item.trashed || !unchanged(entry, item) -> Unit
                !originals.queue(backfillRow(item, entry)) -> {
                    markHeld(volume)
                    failedStages[entry.source] = MediaStage.LEDGER
                }
                (item.row.sizeBytes ?: 0L) > ORIGINAL_BODY_LIMIT -> largeVideos++
            }
        }

        private fun reportVanishedOriginal(entry: LedgerEntry) {
            val row = OriginalEntry(
                sha256 = entry.sha256,
                volume = "",
                mediaId = entry.mediaId,
                source = entry.source,
                size = entry.size,
                backlog = true,
                dateAdded = 0L,
                queuedAt = at.toEpochMilli(),
                state = ORIGINAL_READY,
                recordId = "",
            )
            missing?.report(row, OriginalMissingReason.VANISHED)
        }

        /**
         * 一度きりの流し込みの行（design D3（仮））。記録は前の版が送り済みとみなして `ready`・`recordId` 空で作り、
         * 記録の受理を待つ段（[ORIGINAL_AWAITING_RECORD]）を通さない。記録がまだ送り待ちなら `PUT` は
         * `409 record_missing` になり、最初の 409 から 7 日続けば欠け `record_missing` で閉じる（その前に記録が届けば送れる。
         * 試験 `Ch30VideoBackfillTest`。code.md R36）。
         */
        private fun backfillRow(item: MediaListed, entry: LedgerEntry) = OriginalEntry(
            sha256 = entry.sha256,
            volume = item.row.volume,
            mediaId = item.row.mediaId,
            source = entry.source,
            size = item.row.sizeBytes ?: 0L,
            backlog = true,
            dateAdded = item.row.dateAddedSec,
            queuedAt = at.toEpochMilli(),
            state = ORIGINAL_READY,
            recordId = "",
        )

        /** 全部の突き合わせでだけ、台帳にあって一覧に無い項目を消えた事実にする（D5）。 */
        private fun judgeVanished() {
            val unseen = volumes.flatMap { v ->
                ledgers.getValue(v).values
                    .filter { (v to it.mediaId) !in seen }
                    .map { Slot(v, it, stale = false, fresh = false) }
            }
            val liveHashes = index.hashesWhere { !it.stale && (it.fresh || (it.volume to it.entry.mediaId) in seen) }
            // 開けなかった項目があると、古い行が「その開けない項目と同じ中身」かを決められないので古い行は判定しない
            val staleSlots = if (unreadable.isEmpty()) stale.toList() else emptyList()
            for (slot in staleSlots + unseen) {
                // 積んでいない物が消えても、消えた事実の相手になる記録が無い
                val stored = absent(slot.entry) || slot.entry.sha256 in liveHashes || vanishedStored(slot)
                if (stored) {
                    if (!slot.stale) ledgers[slot.volume]?.remove(slot.entry.mediaId)
                    stale.remove(slot)
                }
            }
            for (volume in volumes) saveLedger(volume) { entries -> entries.map { it.source } }
        }

        private val vanishedStored: (Slot) -> Boolean = { slot ->
            enqueued++
            val stored = outbox.add(vanishedRequest(slot.entry, slot.volume, at, env))
            if (!stored) {
                markHeld(slot.volume)
                failedStages[slot.entry.source] = MediaStage.ENQUEUE
            }
            stored
        }

        /**
         * 置き場ごとに、積めなかったものが無い置き場だけ印を進める。置き場の版は開けない項目と切り離して書く
         * （書かないと次も「作り直された」と見て全部を開き直す）。開けない項目がある置き場は世代の数だけ据え置く。
         * 古い行の判定が済んでいない置き場は版も据え置く。
         */
        private fun advanceCursor() {
            val next = HashMap(cursor.volumes)
            for (volume in volumes) {
                if (volume in heldVolumes || stale.any { it.volume == volume }) continue
                val generation = if (volume in unreadable) {
                    cursor.volumes[volume]?.generation ?: GENERATION_BEFORE_ALL
                } else {
                    generations.getValue(volume)
                }
                next[volume] = VolumeCursor(generation, versions[volume])
            }
            val lastFull = if (full && !held) at.toString() else cursor.lastFullReconcile
            if (!store.saveCursor(MediaCursor(next, lastFull, cursor.videoOriginalsBackfilled || backfilled))) {
                held = true
                listedSources.forEach { failedStages[it] = MediaStage.LEDGER }
            }
        }
    }

    private companion object {
        /** 世代の数の印がまだ無い置き場で、開けない項目があったとき。次は全行（`> -1`）を見直す */
        const val GENERATION_BEFORE_ALL = -1L
        const val REASON_NO_ACCESS = "no_media_access"
        const val REASON_NO_LOCATION = "no_location_permission"
        const val REASON_SCAN_FAILED = "scan_failed"
        const val REASON_PAUSED = "paused"
        val ALL_SOURCES = listOf(MEDIA_PHOTO_SOURCE, MEDIA_SCREENSHOT_SOURCE, MEDIA_IMAGE_SOURCE, MEDIA_VIDEO_SOURCE)
    }
}

/** 項目のソース。台帳に結んだものがあればそれ（最初に決めたもので固定。D3）、無ければ保存先から決める */
private fun sourceOf(item: MediaListed, entry: LedgerEntry?): String =
    entry?.source ?: mediaLogicalSource(item.kind, item.row.relativePath)

/** 送るか・どのソースか・何を台帳から外すかの判断。 */
private class Decision(
    val source: String,
    val send: Boolean,
    /** 中身が変わったときの、変わる前のハッシュ */
    val previousSha: String?,
    /** 台帳から外す行（動かした・番号が振り直された元の行） */
    val consumed: Slot?,
    /** 記録がまだ無い中身（新しい記録になる） */
    val renew: Boolean = false,
)

private fun fullReconcileDue(cursor: MediaCursor, at: Instant, versionChanged: Boolean): Boolean {
    val last = cursor.lastFullReconcile?.let(Instant::parse)
    // 前回の時刻が今より先なら（時計が戻った）すぐ行う
    return versionChanged || last == null || last.isAfter(at) || !at.isBefore(last.plus(FULL_RECONCILE_EVERY))
}

private fun requestFor(
    decision: Decision,
    item: MediaListed,
    content: MediaFileContent,
    env: MediaScanEnvironment,
): IngestRequest {
    var record = buildMediaRecord(item.row, content.meta, content.sha256, env.zone())
    if (decision.previousSha != null) {
        record = record.copy(
            payload = JsonObject(record.payload + ("previous_sha256" to JsonPrimitive(decision.previousSha))),
        )
    }
    return record.toIngestRequest(env.newId(), env.userId(), env.deviceId, decision.source)
}

/** 読めた項目 1 件と、その置き場・契機の時刻。 */
private class Placed(val volume: String, val item: MediaListed, val content: MediaFileContent, val at: Instant)

/**
 * 原本（画像と動画）の送り待ちを足す・付け替える（`awaiting_record`。D8・CH30 D1）。保存できたか（何も変わらない項目は真）。
 * 記録を送り直さない動き（番号だけが変わった）でも、原本の行の読む場所は新しい項目に移す（review/code.md R20）
 */
private fun queueOriginal(
    originals: OriginalLedger,
    placed: Placed,
    decision: Decision,
    request: IngestRequest?,
): Boolean {
    val (item, content) = placed.item to placed.content
    return when {
        request != null ->
            originals.queue(originalEntry(item, content, decision.source, request, placed.at), decision.renew)
        decision.consumed != null -> originals.get(content.sha256)
            ?.let { originals.queue(it.copy(volume = placed.volume, mediaId = item.row.mediaId)) } ?: true
        else -> true
    }
}

private fun originalEntry(
    item: MediaListed,
    content: MediaFileContent,
    source: String,
    request: IngestRequest,
    at: Instant,
) = OriginalEntry(
    sha256 = content.sha256,
    volume = item.row.volume,
    mediaId = item.row.mediaId,
    source = source,
    size = item.row.sizeBytes ?: 0L,
    backlog = !Instant.ofEpochSecond(item.row.dateAddedSec).isAfter(at.minus(BACKLOG_AGE)),
    dateAdded = item.row.dateAddedSec,
    queuedAt = at.toEpochMilli(),
    state = ORIGINAL_AWAITING_RECORD,
    recordId = request.id,
)

/** 一覧の大きさが [ORIGINAL_BODY_LIMIT] を超える動画か（送れない大きい動画。CH30 D16） */
private fun isLargeVideo(source: String, item: MediaListed): Boolean =
    source == MEDIA_VIDEO_SOURCE && (item.row.sizeBytes ?: 0L) > ORIGINAL_BODY_LIMIT

private fun unchanged(entry: LedgerEntry, item: MediaListed): Boolean =
    entry.size == (item.row.sizeBytes ?: 0L) &&
        entry.dateModified == item.dateModifiedSec &&
        entry.generationModified == item.generationModified

/** 原文の指紋（番号と世代の数を除く）。送った原文と同じかを比べる。 */
private fun rawDigestOf(item: MediaListed, content: MediaFileContent): String {
    val stable = item.row.copy(columns = item.row.columns.filterKeys { it !in VOLATILE_COLUMNS })
    val raw = buildMediaRecord(stable, content.meta, content.sha256, ZoneId.of("UTC")).raw
    return MessageDigest.getInstance("SHA-256").digest(raw.toByteArray()).joinToString("") { "%02x".format(it) }
}

private const val SECONDS_PER_MINUTE_SCAN = 60

/** 消えた事実の記録（D5）。出来事の時刻は気づいた時刻、位置は持たない。外部識別子は写真の記録と重ならない。 */
private fun vanishedRequest(entry: LedgerEntry, volume: String, at: Instant, env: MediaScanEnvironment): IngestRequest {
    val noticed = at.toString()
    val payload = JsonObject(
        linkedMapOf<String, JsonElement>(
            "kind" to JsonPrimitive("vanished"),
            "media_id" to JsonPrimitive(entry.mediaId),
            "noticed_at" to JsonPrimitive(noticed),
            "sha256" to JsonPrimitive(entry.sha256),
            "volume" to JsonPrimitive(volume),
        ),
    )
    val zone = env.zone()
    return IngestRequest(
        id = env.newId(),
        userId = env.userId(),
        logicalSource = entry.source,
        externalId = "vanished:${entry.sha256}:$volume:${entry.mediaId}",
        deviceId = env.deviceId,
        origin = "collected",
        eventTime = noticed,
        tzOffsetMin = zone.rules.getOffset(at).totalSeconds / SECONDS_PER_MINUTE_SCAN,
        tzId = zone.id,
        schemaVersion = 1,
        unitSystem = null,
        crs = null,
        raw = payload.toString(),
        payload = payload,
    )
}
