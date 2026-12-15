// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.net.URLEncoder
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/** `GET /media/storage` の 1 回の問い合わせ。試験では偽物に差し替える。 */
fun interface StorageQuery {
    fun fetch(): Outcome
}

/** `GET /media/storage` に付ける問い合わせの文字列（自分の利用者で読む）。 */
internal fun storageQueryString(userId: String): String = "?user_id=" + URLEncoder.encode(userId, "UTF-8")

@Serializable
private data class LineDto(@SerialName("days_left") val daysLeft: Long? = null)

@Serializable
private data class DriveDto(
    @SerialName("free_bytes") val freeBytes: Long? = null,
    val lines: List<LineDto> = emptyList(),
)

@Serializable
private data class TooLargeDto(val count: Int? = null)

@Serializable
private data class StorageDto(
    val level: String? = null,
    val drives: List<DriveDto> = emptyList(),
    @SerialName("too_large_videos") val tooLargeVideos: TooLargeDto? = null,
)

/**
 * 自宅への保存の問い合わせ（CH30 / design D9（仮）・D16）。
 *
 * 1 回の `GET /media/storage` から、空きのレベル（[poll] だけが決める）と送れない大きい動画の件数（どちらも決める）を読み、
 * 決め方 → 通知 → 覚えの書き込みを**途切れの問い合わせと同じ単一スレッドの executor で直列にする**。
 * 契機は 2 つ: 途切れの問い合わせの契機（[poll]）と、`too_large` の `c01-video` の欠けの報告が受け取られた送信の回の直後
 * （[pollUnsaved]。空きのレベルは決めない）。
 */
// 問い合わせ・通知・覚え・executor・契機の可否は差し替え口（試験）。決め方と通知を 1 本の executor で直列にする（R27）
@Suppress("LongParameterList", "TooManyFunctions")
class StoragePoller(
    private val query: StorageQuery,
    private val storageNotice: StorageNotice,
    private val unsavedNotice: UnsavedVideoNotice,
    private val notifier: StorageNotifier,
    private val log: (String) -> Unit = {},
    private val executor: ExecutorService = Executors.newSingleThreadExecutor(),
    private val canQuery: () -> Boolean = { true },
    private val onOutcome: (Outcome) -> Unit = {},
    /** 手元で数えた、サーバの件数にまだ入っていない送れない大きい動画の本数（[LocalUnsavedVideos.count]） */
    private val localCount: () -> Int = { 0 },
) {
    /** 途切れの問い合わせの契機ごとに 1 回。空きも送れない大きい動画も決める。 */
    fun poll() = enqueue(decideStorage = true)

    /** 送れない大きい動画の欠けの報告が受け取られた直後に 1 回。件数だけを決め、空きのレベルは決めない。 */
    fun pollUnsaved() = enqueue(decideStorage = false)

    /**
     * `too_large` の `c01-video` の欠けの報告が [n] 本受け取られた。サーバの件数を読めるまで手元の数えに残し、直後に 1 回読む。
     * 1 回の送信の回で何本でも呼び手が 1 回にまとめる。
     *
     * [moveFromLocal] は、その報告を手元の数え（[localCount]）から外す。unread に足すのと同じ預け先の仕事の中で
     * 続けて行うので、件数を数える仕事（[total]）はどちらか片方だけが済んだ途中を見ない（code.md R27。
     * 間に数えると n 本少なく出て、通知が消えてから同じ件数で鳴り直す）。
     */
    fun reportAccepted(n: Int, moveFromLocal: () -> Unit = {}) {
        val move = {
            unsavedNotice.addUnread(n)
            moveFromLocal()
        }
        runCatching { executor.execute(move) }.onFailure {
            // 止める途中の預け先は断る。そのときは数えの移しだけをここで続けて済ませる（数える仕事はもう走らない）
            move()
        }
        pollUnsaved()
    }

    /**
     * 収集アプリの走査が、上限を超える動画を送り待ちに積んだ後に 1 回。**通信しない**。手元の件数でだけ決める
     * （圏外の間も通知が出る。サーバの件数は最後に読めたものを使う）。
     */
    fun pollLocal() {
        runCatching {
            executor.execute {
                runCatching { settleUnsaved(total()) }.onFailure {
                    log(Telemetry.line("storage_poll_crashed", source = null, error = it.javaClass.simpleName))
                }
            }
        }.onFailure {
            log(Telemetry.line("storage_poll_crashed", source = null, error = it.javaClass.simpleName))
        }
    }

    fun shutdown() {
        executor.shutdownNow()
    }

    private fun enqueue(decideStorage: Boolean) {
        runCatching {
            executor.execute {
                runCatching { pollOnce(decideStorage) }.onFailure {
                    log(Telemetry.line("storage_poll_crashed", source = null, error = it.javaClass.simpleName))
                }
            }
        }.onFailure {
            // 止める途中の預け先は断る。収集は止めない
            log(Telemetry.line("storage_poll_crashed", source = null, error = it.javaClass.simpleName))
        }
    }

    private fun pollOnce(decideStorage: Boolean) {
        if (!canQuery()) return
        // 問い合わせを送る時点の控え。送った後に受け取られた報告は、応答の件数に入っていないかもしれないので残す
        val unreadBefore = unsavedNotice.unread()
        val outcome = query.fetch()
        onOutcome(outcome)
        val dto = parse(outcome)
        if (decideStorage) settleStorage(dto)
        val server = dto?.tooLargeVideos?.count?.takeIf { it >= 0 }
        if (server != null) unsavedNotice.settleServer(server, unreadBefore)
        // 読めなかったときは件数を決めない（保存したサーバの件数も変えない）
        settleUnsaved(server?.let { total() })
    }

    /** サーバが最後に返した件数 + まだサーバの件数で読めていない手元の本数（D19（仮）） */
    private fun total(): Int = unsavedNotice.serverCount() + unsavedNotice.unread() + localCount()

    private fun settleStorage(dto: StorageDto?) {
        val level = StorageLevel.parse(dto?.level)
        val result = if (dto == null || level == null) {
            StorageResult.Unreachable
        } else {
            storageNotice.saveLastReadLevel(level)
            val free = dto.drives.mapNotNull { it.freeBytes }.minOrNull()
            val days = dto.drives.flatMap { it.lines }.mapNotNull { it.daysLeft }.minOrNull()
            StorageResult.Ready(StorageReading(level, free, days))
        }
        val decision = StorageNotice.decide(storageNotice.load(), result)
        val delivered = when (val action = decision.action) {
            StorageNoticeAction.Nothing -> true
            StorageNoticeAction.Dismiss -> true.also { notifier.dismissStorage() }
            is StorageNoticeAction.Show -> notifier.showStorage(action.reading, action.sound)
        }
        // 出せなかったときは覚えを進めない（権限が戻ったら鳴る）
        if (delivered) storageNotice.save(decision.next)
    }

    private fun settleUnsaved(count: Int?) {
        val decision = UnsavedVideoNotice.decide(unsavedNotice.load(), count)
        val delivered = when (val action = decision.action) {
            UnsavedVideoAction.Nothing -> true
            UnsavedVideoAction.Dismiss -> true.also { notifier.dismissUnsavedVideos() }
            is UnsavedVideoAction.Show -> notifier.showUnsavedVideos(action.count, action.sound)
        }
        if (delivered) unsavedNotice.save(decision.next)
    }

    private fun parse(outcome: Outcome): StorageDto? =
        (outcome as? Outcome.Responded)?.takeIf { it.status in HTTP_OK }
            ?.let { runCatching { JSON.decodeFromString<StorageDto>(it.body) }.getOrNull() }

    private companion object {
        val JSON = Json { ignoreUnknownKeys = true }
        val HTTP_OK = 200..299
    }
}

/**
 * 原本の欠けの報告が受け取られたとき、`too_large` の `c01-video` が入っていれば 1 回だけ [onAccepted] を呼ぶ
 * （1 回の送りで何本でも 1 回。受け取られた報告を渡す。届かない間は呼ばれない）。
 */
class TooLargeVideoReportListener(private val onAccepted: (List<MediaMissingReport>) -> Unit) :
    SendListener<MediaMissingReport> {
    override fun accepted(items: List<MediaMissingReport>): Boolean {
        val large = items.filter { it.isTooLargeVideo() }
        if (large.isNotEmpty()) onAccepted(large)
        return true
    }

    override fun rejectedForGood(items: List<MediaMissingReport>): Boolean = true
}
