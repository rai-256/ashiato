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
class StoragePoller(
    private val query: StorageQuery,
    private val storageNotice: StorageNotice,
    private val unsavedNotice: UnsavedVideoNotice,
    private val notifier: StorageNotifier,
    private val log: (String) -> Unit = {},
    private val executor: ExecutorService = Executors.newSingleThreadExecutor(),
    private val canQuery: () -> Boolean = { true },
    private val onOutcome: (Outcome) -> Unit = {},
) {
    /** 途切れの問い合わせの契機ごとに 1 回。空きも送れない大きい動画も決める。 */
    fun poll() = enqueue(decideStorage = true)

    /** 送れない大きい動画の欠けの報告が受け取られた直後に 1 回。件数だけを決め、空きのレベルは決めない。 */
    fun pollUnsaved() = enqueue(decideStorage = false)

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
        val outcome = query.fetch()
        onOutcome(outcome)
        val dto = parse(outcome)
        if (decideStorage) settleStorage(dto)
        settleUnsaved(dto?.tooLargeVideos?.count)
    }

    private fun settleStorage(dto: StorageDto?) {
        val level = StorageLevel.parse(dto?.level)
        val result = if (dto == null || level == null) {
            StorageResult.Unreachable
        } else {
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
 * （1 回の送りで何本でも 1 回。届かない間は呼ばれない）。
 */
class TooLargeVideoReportListener(private val onAccepted: () -> Unit) : SendListener<MediaMissingReport> {
    override fun accepted(items: List<MediaMissingReport>): Boolean {
        if (items.any { it.logicalSource == VIDEO_SOURCE && it.reason == OriginalMissingReason.TOO_LARGE.wire }) onAccepted()
        return true
    }

    override fun rejectedForGood(items: List<MediaMissingReport>): Boolean = true

    private companion object {
        const val VIDEO_SOURCE = "c01-video"
    }
}
