// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.NotificationManager
import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.LocalTime
import java.time.ZoneId

/**
 * 録画専用。CH33 の携帯の知らせ（サーバに届いていない・サーバが受け取らない記録・端末の空き・空きが足りずに捨てた件数）を、
 * 端末の通知欄で撮る。
 *
 * 1 日待てないので、届いていない時間の元（`AgeClock` の経過）と知らせの地方時（8〜21 時の中の 10:30）だけを差し替え、
 * 未送信の置き場（[Outbox] / [SegmentStore]）・決め方と通知（[UndeliveredNotifier] / [SpaceNotifier]）は本物を通す。
 * 端末の空きは [StorageSpace] を差し替える（本物の端末の空きを下限の 2 倍未満にはできない）。
 * 置き場は録画専用の一時フォルダに作り、アプリの未送信には触らない。
 * 流れ: 2 日届いていない → 届いたが受け取らない記録が 4 件（音なしで置き換え）→ 受け取らない記録が無くなると消える
 * → 空きが少ない → 空きが足りずに 5 件捨てた。
 * 決め方の細部（1 日 1 回・時間帯・名指す原因の間は出さない・捨てる量）は Ch33UndeliveredNotifierTest・Ch33StorageNoticeTest・RetentionTest が見る。
 */
@RunWith(AndroidJUnit4::class)
class Ch33RecordingTest {
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private val context: Context get() = ApplicationProvider.getApplicationContext()
    private val device: UiDevice get() = UiDevice.getInstance(instrumentation)

    @Volatile
    private var nowAge = 0L

    @Volatile
    private var rejected = 0

    @Test
    fun ch33NoticesForRecording() {
        assumeTrue("録画のときだけ走る（-e recording 1）", InstrumentationRegistry.getArguments().getString("recording") == "1")
        instrumentation.uiAutomation.grantRuntimePermission(context.packageName, Manifest.permission.POST_NOTIFICATIONS)
        val manager = context.getSystemService(NotificationManager::class.java)
        listOf(
            UndeliveredNotifier.NOTIFICATION_ID,
            SpaceNotifier.NEAR_NOTIFICATION_ID,
            SpaceNotifier.DROPPED_NOTIFICATION_ID,
        ).forEach(manager::cancel)

        val dir = File(context.cacheDir, "ch33-recording").apply { deleteRecursively(); mkdirs() }
        val records = Outbox(
            SegmentStore(File(dir, "records"), IngestRequest.serializer(), File(dir, "unreadable"), {}),
            { nowAge },
        )
        repeat(RECORDS) { records.add(record("ch33-rec-$it")) }
        val mark = DeliveryMark(File(dir, "last-delivered"))
        val clock = NoticeClock(localNow = { LocalDateTime.of(LocalDate.now(), LocalTime.of(10, 30)) })
        val undelivered = UndeliveredNotifier(
            context,
            UndeliveredSources(records, { nowAge }, mark, rejected = { rejected }),
            File(dir, "undelivered-on"),
            clock = clock,
        )
        val space = SpaceNotifier(
            context,
            records,
            { SpaceReading(LOW_FREE_BYTES, LOW_FREE_BYTES, TOTAL_BYTES) },
            SpaceNoticeFiles(File(dir, "space-near"), File(dir, "dropped")),
            clock = clock,
        )
        try {
            device.openNotification()
            hold()

            // 積んでから 2 日、一度も届いていない
            nowAge = 2 * AgeClock.DAY_MS
            undelivered.update()
            expect(UndeliveredNotifier.undeliveredText(2, RECORDS))

            // 届いたが、サーバが 1 件ごとに受け取らない記録が 4 件残っている（同じ番号を音なしで置き換える）
            mark.record(nowAge)
            rejected = 4
            undelivered.update()
            expect(UndeliveredNotifier.rejectedText(4))

            // 受け取らない記録が無くなると消える
            rejected = 0
            undelivered.update()
            assertTrue(
                "知らせる理由が無くなっても消えない",
                device.wait(Until.gone(By.textContains("サーバが受け取らない記録")), TIMEOUT_MS),
            )
            hold()

            // 端末の空きが下限の 2 倍を下回った
            space.update()
            expect("端末の空きが少なくなっています")

            // 空きが足りず、未送信を古い順に 5 件捨てた
            space.dropped(5)
            expect(SpaceNotifier.droppedText(5))
            hold(LONG_HOLD_MS)
        } finally {
            device.pressBack()
            listOf(
                UndeliveredNotifier.NOTIFICATION_ID,
                SpaceNotifier.NEAR_NOTIFICATION_ID,
                SpaceNotifier.DROPPED_NOTIFICATION_ID,
            ).forEach(manager::cancel)
            dir.deleteRecursively()
        }
    }

    private fun expect(text: String) {
        assertNotNull("通知に「$text」が出ない", device.wait(Until.findObject(By.textContains(text)), TIMEOUT_MS))
        hold()
    }

    private fun record(id: String) =
        testFix(35.6812, 139.7671, 12f, Instant.now())
            .toIngestRequest(id, "00000000-0000-0000-0000-000000000000", "rec-phone-ch33", ZoneId.of("Asia/Tokyo"))

    private fun hold(ms: Long = HOLD_MS) = Thread.sleep(ms)

    private companion object {
        const val TIMEOUT_MS = 20_000L
        const val HOLD_MS = 2_500L
        const val LONG_HOLD_MS = 5_000L
        const val RECORDS = 3

        /** 全容量 64 GB・空き 1 GB（下限 = 全容量の 2 % ≒ 1.28 GB の 2 倍を下回る） */
        const val TOTAL_BYTES = 64_000_000_000L
        const val LOW_FREE_BYTES = 1_000_000_000L
    }
}
