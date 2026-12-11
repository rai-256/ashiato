// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.shadows.ShadowLog
import java.time.Instant

/** 携帯の空きの通知（CH30 / design D9（仮））。Robolectric の本物の NotificationManager を通す。 */
@RunWith(RobolectricTestRunner::class)
class Ch30StorageNoticeTest {
    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private val manager: NotificationManager get() = app.getSystemService(NotificationManager::class.java)
    private val logs = mutableListOf<String>()
    private val prefsName = "ch30_storage_${System.nanoTime()}"

    private fun grant() = shadowOf(app).grantPermissions(android.Manifest.permission.POST_NOTIFICATIONS)

    private fun posted(): Notification? = shadowOf(manager).getNotification(StorageNotifier.STORAGE_NOTIFICATION_ID)

    private fun text(n: Notification, key: String) = n.extras.getCharSequence(key)?.toString()

    private fun silent(n: Notification) = n.groupAlertBehavior == Notification.GROUP_ALERT_SUMMARY

    /** 既定の空きは 12.3 × 1024³ バイト（画面と同じ GiB で 12.3 GB。code.md R23） */
    private fun body(level: String, free: Long = 13_207_024_435, days: Long? = 20): Outcome.Responded {
        val daysJson = days?.toString() ?: "null"
        return Outcome.Responded(
            200,
            """{"level":"$level","drives":[{"name":"C:","roles":["original"],"free_bytes":$free,""" +
                """"lines":[{"kind":"original","bytes":1,"days_left":$daysJson}]}],""" +
                """"too_large_videos":{"count":0,"items":[]}}""",
        )
    }

    /** 手元で組んだ問い合わせ。答えは [replies] の先頭から順に返す（最後の答えは繰り返す）。 */
    private fun poller(
        replies: MutableList<Outcome>,
        prefs: String = prefsName,
        fetched: MutableList<Int> = mutableListOf(),
    ): StoragePoller {
        return StoragePoller(
            query = StorageQuery {
                fetched += 1
                if (replies.size > 1) replies.removeAt(0) else replies.first()
            },
            storageNotice = StorageNotice(app.getSharedPreferences("n_$prefs", Context.MODE_PRIVATE)),
            unsavedNotice = UnsavedVideoNotice(app.getSharedPreferences("u_$prefs", Context.MODE_PRIVATE)),
            notifier = StorageNotifier(app) { logs += it },
            log = { logs += it },
            executor = DirectExecutorService(),
        )
    }

    @Test
    fun `レベルが soon になると音つきの通知が 1 通出る`() {
        // Scenario: レベルが soon になると音つきの通知が 1 通出る
        grant()
        poller(mutableListOf(body("soon"))).poll()

        assertEquals(1, shadowOf(manager).allNotifications.count { it.channelId == StorageNotifier.CHANNEL })
        val n = posted()!!
        assertFalse("音つき", silent(n))
        assertEquals("自宅の保存の空きが減っています", text(n, Notification.EXTRA_TITLE))
        val text = text(n, Notification.EXTRA_TEXT)!!
        assertTrue("空きが載る: $text", "12.3 GB" in text)
        assertTrue("残り日数が載る: $text", "残り 20 日" in text)
    }

    @Test
    fun `同じレベルが続く間は音を鳴らさずに通知が残る`() {
        // Scenario: 同じレベルが続く間は音を鳴らさずに通知が残る
        grant()
        val p = poller(mutableListOf(body("soon")))
        p.poll()
        p.poll()

        assertNotNull(posted())
        assertTrue("2 度目は音なし", silent(posted()!!))
        assertEquals(1, shadowOf(manager).allNotifications.count { it.channelId == StorageNotifier.CHANNEL })
    }

    @Test
    fun `レベルが重くなるとまた音が鳴る`() {
        // Scenario: レベルが重くなるとまた音が鳴る
        grant()
        val p = poller(mutableListOf(body("soon"), body("refusing")))
        p.poll()
        assertFalse(silent(posted()!!))
        p.poll()

        val n = posted()!!
        assertFalse("音が鳴る", silent(n))
        assertTrue(text(n, Notification.EXTRA_TITLE)!!.contains("原本を受け取れていません"))
    }

    @Test
    fun `レベルが軽くなると音を鳴らさずに差し替わる`() {
        // Scenario: レベルが軽くなると音を鳴らさずに差し替わる
        grant()
        val p = poller(mutableListOf(body("refusing"), body("soon")))
        p.poll()
        p.poll()

        val n = posted()!!
        assertTrue("音なし", silent(n))
        assertEquals("自宅の保存の空きが減っています", text(n, Notification.EXTRA_TITLE))
    }

    @Test
    fun `レベルが ok に戻ると通知が黙って消える`() {
        // Scenario: レベルが ok に戻ると通知が黙って消える
        grant()
        val p = poller(mutableListOf(body("soon"), body("ok"), body("soon")))
        p.poll()
        p.poll()
        assertNull("1 度目で消える", posted())
        p.poll()

        assertFalse("2 度目で音つき", silent(posted()!!))
    }

    @Test
    fun `サーバに届かない間は空きの通知が変わらない`() {
        // Scenario: サーバに届かない間は空きの通知が変わらない
        grant()
        val p = poller(mutableListOf(body("soon"), Outcome.Unreachable("test"), Outcome.Responded(500, "")))
        p.poll()
        val before = posted()!!
        p.poll()
        p.poll()

        val after = posted()!!
        assertEquals(text(before, Notification.EXTRA_TITLE), text(after, Notification.EXTRA_TITLE))
        assertTrue("通知は差し替えられていない（同じ通知のまま）", before === after)
        assertEquals(1, shadowOf(manager).allNotifications.count { it.channelId == StorageNotifier.CHANNEL })
    }

    @Test
    fun `収集アプリを起動し直しても同じレベルでは鳴らない`() {
        // Scenario: 収集アプリを起動し直しても同じレベルでは鳴らない
        grant()
        poller(mutableListOf(body("soon"))).poll()
        // 起動し直し = 同じ SharedPreferences で作り直した問い合わせ
        poller(mutableListOf(body("soon"))).poll()

        assertTrue("音を鳴らさずに出ている", silent(posted()!!))
    }

    @Test
    fun `空きの通知に記録の値が載らない`() {
        // Scenario: 空きの通知に記録の値が載らない
        grant()
        val reply = Outcome.Responded(
            200,
            """{"level":"backup_stopped","drives":[{"name":"C:\\secret","roles":["original"],""" +
                """"free_bytes":5368709120,""" +
                """"lines":[{"kind":"backup","bytes":1,"days_left":3}]}],"too_large_videos":{"count":0,"items":[]},""" +
                """"sources":[{"name":"IMG_0001.mp4"}]}""",
        )
        poller(mutableListOf(reply)).poll()

        val n = posted()!!
        assertEquals("自宅のバックアップが空き不足で止まっています", text(n, Notification.EXTRA_TITLE))
        assertEquals("空き 5.0 GB・いちばん近い下限まで残り 3 日", text(n, Notification.EXTRA_TEXT))
        // 5 × 1024³ バイト。1e9 で割ると 5.4 GB になり、画面（`gbLabel`）の 5.0 GB と食い違う（code.md R23）
        assertNull(n.contentIntent)
    }

    @Test
    fun `空きの通知は専用のチャネルで出る`() {
        // Scenario: 空きの通知は専用のチャネルで出る
        grant()
        poller(mutableListOf(body("soon"))).poll()

        val n = posted()!!
        assertEquals("storage", n.channelId)
        assertNotEquals(LocationService.CHANNEL, n.channelId)
        assertNotEquals(OutageNotifier.CHANNEL, n.channelId)
        assertNotEquals("retention", n.channelId)
        assertNotEquals(UndeliveredNotifier.CHANNEL, n.channelId)
        assertNotEquals(MediaNotifier.MEDIA_CHANNEL, n.channelId)
        assertEquals("自宅への保存", manager.getNotificationChannel("storage").name.toString())
    }

    @Test
    fun `GET media storage は途切れの問い合わせの契機で 1 回`() {
        // Scenario: GET /media/storage は途切れの問い合わせの契機で 1 回
        grant()
        val service = Robolectric.buildService(TestableLocationService::class.java, Intent())
            .create().startCommand(0, 1).get()
        val afterStart = service.storageQueries.size
        assertEquals("起動時の 1 発の後に 1 回", 1, afterStart)

        service.beatScheduler.fire()
        assertEquals("契機ごとに 1 回", afterStart + 1, service.storageQueries.size)
        assertTrue(service.storageQueries.last().startsWith("?user_id="))

        // 位置以外のソースの契機が重なっても増えない
        val before = service.storageQueries.size
        service.beatSchedulers.filterKeys { it != SourceCadence.LOCATION.logicalSource }.values.forEach { it.fire() }
        assertEquals(before, service.storageQueries.size)
    }

    @Test
    fun `空きの通知を出せなくても収集は止まらない`() {
        // Scenario: 空きの通知を出せなくても収集は止まらない
        shadowOf(app).denyPermissions(android.Manifest.permission.POST_NOTIFICATIONS)
        val running = Robolectric.buildService(TestableLocationService::class.java, Intent())
            .create().startCommand(0, 1).get()
        running.storageReply = body("soon")
        running.outboxForTest.add(
            testFix(35.68, 139.76, 10f, Instant.parse("2026-09-08T02:00:00Z"))
                .toIngestRequest("kept", "u", "d", java.time.ZoneId.of("Asia/Tokyo")),
        )
        val before = running.heartbeatOutboxForTest.snapshot().size
        running.beatScheduler.fire()

        assertNull("通知は出ない", posted())
        val expected = Telemetry.line("storage_notice_skipped", source = null)
        assertEquals("通知を諦めたことがログに 1 行", 1, ShadowLog.getLogs().count { it.msg == expected })
        assertTrue("生存信号は積まれ続ける", running.heartbeatOutboxForTest.snapshot().size > before)
        assertEquals(1, running.outboxForTest.snapshot().count { it.id == "kept" })
    }
}
