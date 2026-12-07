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
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.shadows.ShadowLog
import java.time.Instant

/** 携帯の送れない大きい動画の通知（CH30 / design D4・D16）。Robolectric の本物の NotificationManager を通す。 */
@RunWith(RobolectricTestRunner::class)
class Ch30UnsavedVideoNoticeTest {
    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private val manager: NotificationManager get() = app.getSystemService(NotificationManager::class.java)
    private val logs = mutableListOf<String>()
    private val prefsName = "ch30_unsaved_${System.nanoTime()}"

    @get:Rule val tmp = TemporaryFolder()

    private fun grant() = shadowOf(app).grantPermissions(android.Manifest.permission.POST_NOTIFICATIONS)

    private fun unsaved(): Notification? =
        shadowOf(manager).getNotification(StorageNotifier.UNSAVED_VIDEO_NOTIFICATION_ID)

    private fun storage(): Notification? = shadowOf(manager).getNotification(StorageNotifier.STORAGE_NOTIFICATION_ID)

    private fun text(n: Notification, key: String) = n.extras.getCharSequence(key)?.toString()

    private fun silent(n: Notification) = n.groupAlertBehavior == Notification.GROUP_ALERT_SUMMARY

    private fun reply(count: Int, level: String = "ok", items: String = ""): Outcome.Responded = Outcome.Responded(
        200,
        """{"level":"$level","drives":[{"name":"C:","roles":["original"],"free_bytes":12300000000,""" +
            """"lines":[{"kind":"original","bytes":1,"days_left":20}]}],""" +
            """"too_large_videos":{"count":$count,"items":[$items]}}""",
    )

    private fun poller(replies: MutableList<Outcome>, prefs: String = prefsName) = StoragePoller(
        query = StorageQuery { if (replies.size > 1) replies.removeAt(0) else replies.first() },
        storageNotice = StorageNotice(app.getSharedPreferences("n_$prefs", Context.MODE_PRIVATE)),
        unsavedNotice = UnsavedVideoNotice(app.getSharedPreferences("u_$prefs", Context.MODE_PRIVATE)),
        notifier = StorageNotifier(app) { logs += it },
        log = { logs += it },
        executor = DirectExecutorService(),
    )

    private fun missing(id: String, source: String = "c01-video", reason: String = "too_large") = MediaMissingReport(
        id = id,
        userId = "user-1",
        deviceId = "device-1",
        logicalSource = source,
        sha256 = id.padEnd(64, '0'),
        reason = reason,
        noticedAt = "2026-12-06T02:00:00Z",
    )

    private fun start(): TestableLocationService =
        Robolectric.buildService(TestableLocationService::class.java, Intent()).create().startCommand(0, 1).get()

    /** 送信の本番配線（`Drainer` の 5 分ごとの契機）を立てるために要る、試験用の接続設定。 */
    private fun configured(block: () -> Unit) {
        Config.overrideForTest(baseUrl = "http://127.0.0.1:1", apiToken = "t", userId = "u")
        try {
            block()
        } finally {
            Config.clearOverrideForTest()
        }
    }

    @Test
    fun `送れない大きい動画が増えると音つきの通知が 1 通出る`() {
        // Scenario: 送れない大きい動画が増えると音つきの通知が 1 通出る
        grant()
        poller(mutableListOf(reply(1))).poll()

        assertEquals(1, shadowOf(manager).allNotifications.count { it.channelId == StorageNotifier.CHANNEL })
        val n = unsaved()!!
        assertFalse("音つき", silent(n))
        assertEquals("自宅に保存されていない動画が 1 本あります", text(n, Notification.EXTRA_TITLE))
    }

    @Test
    fun `送れない大きい動画の欠けの報告が受け取られると、途切れの問い合わせを待たずに通知が出る`() = configured {
        // Scenario: 送れない大きい動画の欠けの報告が受け取られると、途切れの問い合わせを待たずに通知が出る
        grant()
        val service = start()
        val storageBefore = service.storageQueries.size
        val outageBefore = service.outageQueries.size
        // 偽の応答はレベル soon も返す。直後の読みでは空きのレベルを決めない（design D16）
        service.storageReply = reply(1, level = "soon")
        service.mediaMissingOutboxForTest.add(missing("v1"))

        service.scheduler.fire()

        assertEquals("GET /media/storage が 1 回", storageBefore + 1, service.storageQueries.size)
        assertEquals("途切れの問い合わせの契機は起きていない", outageBefore, service.outageQueries.size)
        assertTrue("報告は POST /media/missing で送られた", service.posted.any { it.first == "/media/missing" })
        val n = unsaved()!!
        assertFalse("音つき", silent(n))
        assertEquals("自宅に保存されていない動画が 1 本あります", text(n, Notification.EXTRA_TITLE))
        assertNull("空きの通知は出ない", storage())
    }

    @Test
    fun `送れない大きい動画の欠けの報告が届かない間は読み直さない`() = configured {
        // Scenario: 送れない大きい動画の欠けの報告が届かない間は読み直さない
        grant()
        val service = start()
        val storageBefore = service.storageQueries.size
        service.storageReply = reply(1)
        service.reply = { _, _ -> Outcome.Unreachable("test") }
        service.mediaMissingOutboxForTest.add(missing("v1"))

        service.scheduler.fire()

        assertEquals("GET /media/storage は送られない", storageBefore, service.storageQueries.size)
        assertNull("通知は変わらない", unsaved())
    }

    @Test
    fun `同じ送信の回で送れない大きい動画の欠けの報告が 2 本受け取られても、読み直しは 1 回`() = configured {
        // Scenario: 同じ送信の回で送れない大きい動画の欠けの報告が 2 本受け取られても、読み直しは 1 回
        grant()
        val service = start()
        val storageBefore = service.storageQueries.size
        service.storageReply = reply(2)
        service.mediaMissingOutboxForTest.add(missing("v1"))
        service.mediaMissingOutboxForTest.add(missing("v2"))

        service.scheduler.fire()

        assertEquals("その回の直後に 1 回だけ", storageBefore + 1, service.storageQueries.size)
        assertEquals("自宅に保存されていない動画が 2 本あります", text(unsaved()!!, Notification.EXTRA_TITLE))
    }

    @Test
    fun `送れない大きい動画の件数が変わらない間は音を鳴らさずに通知が残る`() {
        // Scenario: 送れない大きい動画の件数が変わらない間は音を鳴らさずに通知が残る
        grant()
        val p = poller(mutableListOf(reply(1)))
        p.poll()
        assertFalse(silent(unsaved()!!))
        p.poll()

        assertNotNull(unsaved())
        assertTrue("2 度目は音なし", silent(unsaved()!!))
    }

    @Test
    fun `送れない大きい動画がさらに増えるとまた音が鳴る`() {
        // Scenario: 送れない大きい動画がさらに増えるとまた音が鳴る
        grant()
        val p = poller(mutableListOf(reply(1), reply(2)))
        p.poll()
        p.poll()

        val n = unsaved()!!
        assertEquals("自宅に保存されていない動画が 2 本あります", text(n, Notification.EXTRA_TITLE))
        assertFalse("音が鳴る", silent(n))
    }

    @Test
    fun `送れない大きい動画が 0 本になると通知が黙って消える`() {
        // Scenario: 送れない大きい動画が 0 本になると通知が黙って消える
        grant()
        val p = poller(mutableListOf(reply(1), reply(0), reply(1)))
        p.poll()
        p.poll()
        assertNull("1 度目で通知は消える", unsaved())
        assertEquals("音を鳴らす通知も出ていない", 0, shadowOf(manager).allNotifications.size)
        p.poll()

        assertFalse("2 度目で音つきの通知が出る", silent(unsaved()!!))
    }

    @Test
    fun `サーバに届かない間は送れない大きい動画の通知が変わらない`() {
        // Scenario: サーバに届かない間は送れない大きい動画の通知が変わらない
        grant()
        val p = poller(
            mutableListOf(
                reply(1),
                Outcome.Unreachable("test"),
                Outcome.Responded(500, ""),
                Outcome.Responded(200, "not json"),
            ),
        )
        p.poll()
        val before = unsaved()!!
        p.poll()
        p.poll()
        p.poll()

        assertTrue("通知は差し替えられず出たまま", before === unsaved())
        // 覚えも変わっていない: 次に同じ件数が来ても鳴らない
        val after = poller(mutableListOf(reply(1)))
        after.poll()
        assertTrue(silent(unsaved()!!))
    }

    @Test
    fun `送れない大きい動画の通知に記録の値が載らない`() {
        // Scenario: 送れない大きい動画の通知に記録の値が載らない
        grant()
        val item = """{"captured_at":"2026-11-03T18:20:00+09:00","size_bytes":1503238553,"duration_ms":600000}"""
        poller(mutableListOf(reply(1, items = item))).poll()

        val n = unsaved()!!
        assertEquals("自宅に保存されていない動画が 1 本あります", text(n, Notification.EXTRA_TITLE))
        assertEquals(StorageNotifier.UNSAVED_BODY, text(n, Notification.EXTRA_TEXT))
        val all = text(n, Notification.EXTRA_TITLE) + text(n, Notification.EXTRA_TEXT)
        assertFalse("撮影日時が載らない", "2026" in all || "11-03" in all)
        assertFalse("大きさが載らない", "1503238553" in all || "1.4" in all)
    }

    @Test
    fun `収集アプリを起動し直しても同じ件数では鳴らない`() {
        // Scenario: 収集アプリを起動し直しても同じ件数では鳴らない
        grant()
        poller(mutableListOf(reply(1))).poll()
        // 起動し直し = 同じ SharedPreferences で作り直した問い合わせ
        poller(mutableListOf(reply(1))).poll()

        assertTrue("音を鳴らさずに出ている", silent(unsaved()!!))
    }

    @Test
    fun `送れない大きい動画の通知を出せなくても収集は止まらない`() {
        // Scenario: 送れない大きい動画の通知を出せなくても収集は止まらない
        shadowOf(app).denyPermissions(android.Manifest.permission.POST_NOTIFICATIONS)
        val running = start()
        running.storageReply = reply(1)
        running.outboxForTest.add(
            testFix(35.68, 139.76, 10f, Instant.parse("2026-09-08T02:00:00Z"))
                .toIngestRequest("kept", "u", "d", java.time.ZoneId.of("Asia/Tokyo")),
        )
        val before = running.heartbeatOutboxForTest.snapshot().size
        running.beatScheduler.fire()

        assertNull("通知は出ない", unsaved())
        val expected = Telemetry.line("unsaved_video_notice_skipped", source = null)
        assertEquals("通知を諦めたことがログに 1 行", 1, ShadowLog.getLogs().count { it.msg == expected })
        assertTrue("生存信号は積まれ続ける", running.heartbeatOutboxForTest.snapshot().size > before)
        assertEquals(1, running.outboxForTest.snapshot().count { it.id == "kept" })
    }

    @Test
    fun `送れない大きい動画の通知と空きの通知は別々に出る`() {
        // Scenario: 送れない大きい動画の通知と空きの通知は別々に出る
        grant()
        val p = poller(mutableListOf(reply(1, level = "soon"), reply(1, level = "ok")))
        p.poll()
        assertNotNull("1 度目で空きの通知が出る", storage())
        assertNotNull("1 度目で送れない大きい動画の通知が出る", unsaved())
        assertEquals(StorageNotifier.CHANNEL, storage()!!.channelId)
        assertEquals(StorageNotifier.CHANNEL, unsaved()!!.channelId)
        p.poll()

        assertNull("2 度目で空きの通知だけが消える", storage())
        assertNotNull("送れない大きい動画の通知は残る", unsaved())
    }

    private val gib2 = 2L shl 30

    private fun unsavedPrefs() =
        UnsavedVideoNotice(app.getSharedPreferences(UnsavedVideoNotice.PREFS, Context.MODE_PRIVATE))

    /** 一覧の大きさが 1 GiB を超える動画を 1 本足し、収集アプリの走査（組み立てを通る）を 1 回走らせる。 */
    private fun TestableLocationService.scanLargeVideo(id: Long) {
        mediaListing.dateAddedSec = Instant.now().epochSecond
        mediaListing.putVideo(PRIMARY, id, "DCIM/Camera/", "VID_$id.mp4", "body $id", size = gib2)
        // 保存の知らせ（10 秒まとめる）と、起動直後の見直しの両方を進める
        mediaListing.changed()
        mediaTimer.advance(OBSERVER_DEBOUNCE_MS + 1)
    }

    /**
     * 送信の回を 2 回起こす: 1 回目で記録が受理されて原本が送れる行になり、2 回目で原本の送りが（大きい動画は）欠けの報告を積み、
     * 同じ回の中でその報告が送られて受け取られる。
     */
    private fun TestableLocationService.sendRound() {
        scheduler.fire()
        scheduler.fire()
    }

    private fun title() = text(unsaved()!!, Notification.EXTRA_TITLE)

    @Test
    fun `自宅のサーバに届かない間に 1 GiB を超える動画を撮ると、届くのを待たずに知らせる`() {
        // Scenario: 自宅のサーバに届かない間に 1 GiB を超える動画を撮ると、届くのを待たずに知らせる
        grant()
        val service = start()
        val before = service.storageQueries.size

        service.scanLargeVideo(1)

        assertEquals("GET /media/storage は引かない", before, service.storageQueries.size)
        assertEquals("自宅に保存されていない動画が 1 本あります", title())
        assertFalse("音つき", silent(unsaved()!!))
    }

    @Test
    fun `サーバにすでに送れない動画がある端末でも、届かない間に撮った分で鳴る`() {
        // Scenario: サーバにすでに送れない動画がある端末でも、届かない間に撮った分で鳴る
        grant()
        unsavedPrefs().apply {
            settleServer(2, 0)
            save(UnsavedVideoState(sounded = 2, shown = true))
        }
        val service = start()

        service.scanLargeVideo(1)

        assertEquals("自宅に保存されていない動画が 3 本あります", title())
        assertFalse("音つき", silent(unsaved()!!))
    }

    @Test
    fun `届かない間に手元で数えて鳴らした動画は、サーバの件数を読んでも二度鳴らない`() = configured {
        // Scenario: 届かない間に手元で数えて鳴らした動画は、サーバの件数を読んでも二度鳴らない
        grant()
        val service = start()
        service.scanLargeVideo(1)
        assertFalse("手元で鳴った", silent(unsaved()!!))
        val before = service.storageQueries.size
        // 届いた後の送りの回: 欠けの報告が受け取られ、サーバが 1 本を返す
        service.storageReply = reply(1)

        service.sendRound()

        assertEquals("サーバの件数を 1 回読んだ", before + 1, service.storageQueries.size)
        assertEquals("自宅に保存されていない動画が 1 本あります", title())
        assertTrue("二度鳴らない", silent(unsaved()!!))
    }

    @Test
    fun `欠けの報告が受け取られた後にサーバの件数を読めないまま、届かない間に撮った分でも鳴る`() = configured {
        // Scenario: 欠けの報告が受け取られた後にサーバの件数を読めないまま、届かない間に撮った分でも鳴る
        grant()
        val service = start()
        service.scanLargeVideo(1)
        service.storageReply = Outcome.Unreachable("test")
        service.sendRound()
        assertTrue("報告は受け取られた: ${service.posted.map { it.first }}", service.posted.any { it.first == "/media/missing" })
        assertEquals("直後の読みは失敗し、通知は 1 本のまま", "自宅に保存されていない動画が 1 本あります", title())

        service.scanLargeVideo(2)

        assertEquals("自宅に保存されていない動画が 2 本あります", title())
        assertFalse("音つき", silent(unsaved()!!))
    }

    // 欠けの報告が置き場に残ったまま（受け取られていない）届かなくなり、次の 1 本を撮る（code.md R15。第 4 回 Q7）
    @Test
    fun `欠けの報告が送れずに残ったまま、届かない間に撮った次の 1 本でも鳴る`() = configured {
        grant()
        val service = start()
        service.reply = { path, n ->
            if (path == "/media/missing") {
                Outcome.Unreachable("test")
            } else {
                Outcome.Responded(200, (1..n).joinToString(",", "[", "]") { """{"accepted":true}""" })
            }
        }
        service.scanLargeVideo(1)
        service.sendRound()
        assertTrue("報告は送ろうとした: ${service.posted.map { it.first }}", service.posted.any { it.first == "/media/missing" })
        assertEquals("自宅に保存されていない動画が 1 本あります", title())

        service.scanLargeVideo(2)

        assertEquals("置き場に残った報告の 1 本と、次の 1 本", "自宅に保存されていない動画が 2 本あります", title())
        assertFalse("音つき", silent(unsaved()!!))
    }

    private fun ledgerIn(dir: java.io.File) = OriginalLedger(java.io.File(dir, "originals.jsonl"))

    private fun largeRow(sha: String) = OriginalEntry(
        sha256 = sha,
        volume = "external_primary",
        mediaId = 1,
        source = "c01-video",
        size = gib2,
        backlog = false,
        dateAdded = 0,
        queuedAt = 0,
        state = ORIGINAL_READY,
        recordId = "r1",
    )

    // 台帳の行と置き場の報告は足して数える（置き場に残った報告も 1 本。code.md R15）
    @Test
    fun `手元の件数は、台帳の大きい動画と置き場に残った欠けの報告を足す`() {
        val dir = tmp.newFolder()
        val ledger = ledgerIn(dir)
        val outbox = Outbox.inDir(java.io.File(dir, "missing"), MediaMissingReport.serializer()) {}
        val local = LocalUnsavedVideos(ledger, outbox)
        assertTrue(ledger.queue(largeRow("b".padEnd(64, '0'))))
        assertTrue(outbox.add(missing("a")))
        assertTrue(outbox.add(missing("p", source = "c01-photo")))

        assertEquals(2, local.count())
    }

    // 送り手は欠けの報告を足してから台帳の行を外すので、その間に数えても 1 本（code.md R19）
    @Test
    fun `同じ動画が台帳と置き場の両方にあっても 1 本に数える`() {
        val dir = tmp.newFolder()
        val ledger = ledgerIn(dir)
        val outbox = Outbox.inDir(java.io.File(dir, "missing"), MediaMissingReport.serializer()) {}
        val local = LocalUnsavedVideos(ledger, outbox)
        val report = missing("a")
        assertTrue(ledger.queue(largeRow(report.sha256)))
        assertTrue(outbox.add(report))

        assertEquals(1, local.count())

        // 受け取られて unread に移った報告の動画は、台帳に残っていても手元では数えない
        local.markCounted(listOf(report.id))
        assertEquals(0, local.count())
    }

    @Test
    fun `収集アプリを起動し直した後でも、届かない間に撮った分で鳴る`() {
        // Scenario: 収集アプリを起動し直した後でも、届かない間に撮った分で鳴る
        grant()
        unsavedPrefs().apply {
            settleServer(2, 0)
            save(UnsavedVideoState(sounded = 2, shown = true))
        }
        start()
        // 起動し直し = 保存した状態を残して、組み立てを作り直す
        val reborn = start()

        reborn.scanLargeVideo(1)

        assertEquals("自宅に保存されていない動画が 3 本あります", title())
        assertFalse("音つき", silent(unsaved()!!))
    }

    @Test
    fun `応答を返す前に受け取られた報告は、応答がその件数を含まなくても数えから落ちない`() {
        // 印なし（design D19（仮）。review/spec.md R26・R29）
        grant()
        val notice = unsavedPrefs()
        val p = StoragePoller(
            // 問い合わせを送った後・応答を返す前に、too_large の c01-video の報告が 1 本受け取られる
            query = StorageQuery {
                notice.addUnread(1)
                reply(0)
            },
            storageNotice = StorageNotice(app.getSharedPreferences("n_$prefsName", Context.MODE_PRIVATE)),
            unsavedNotice = notice,
            notifier = StorageNotifier(app) { logs += it },
            log = { logs += it },
            executor = DirectExecutorService(),
        )

        p.poll()

        assertEquals("受け取られた後に読めていない本数が残る", 1, notice.unread())
        assertEquals(0, notice.serverCount())
        assertEquals("自宅に保存されていない動画が 1 本あります", title())

        // 次の読みが、受け取られた報告を含む件数を返すと、その本数は引かれて二重に数えない
        val next = StoragePoller(
            query = StorageQuery { reply(1) },
            storageNotice = StorageNotice(app.getSharedPreferences("n_$prefsName", Context.MODE_PRIVATE)),
            unsavedNotice = notice,
            notifier = StorageNotifier(app) { logs += it },
            log = { logs += it },
            executor = DirectExecutorService(),
        )
        next.poll()
        assertEquals(0, notice.unread())
        assertEquals(1, notice.serverCount())
        assertEquals("自宅に保存されていない動画が 1 本あります", title())
    }

    @Test
    fun `受け取られた報告を手元の数えから外すのは、unread に足すのと同じ預け先の仕事の中で続けて行う`() {
        // 印なし（code.md R27。間に数えると n 本少なく出て、通知が消えてから同じ件数で鳴り直す）
        val notice = unsavedPrefs()
        val local = mutableSetOf("v1")
        val queued = QueuedExecutorService()
        val p = StoragePoller(
            query = StorageQuery { Outcome.Unreachable("test") },
            storageNotice = StorageNotice(app.getSharedPreferences("n_$prefsName", Context.MODE_PRIVATE)),
            unsavedNotice = notice,
            notifier = StorageNotifier(app) { logs += it },
            log = { logs += it },
            executor = queued,
            localCount = { local.size },
        )
        var unreadAtMove = -1

        p.reportAccepted(1) {
            unreadAtMove = notice.unread()
            local.clear()
        }

        assertEquals("呼び手の側では手元の数えを変えない", setOf("v1"), local)
        assertEquals("呼び手の側では unread も変えない", 0, notice.unread())
        queued.drain()
        assertEquals("外すときには unread に足してある", 1, unreadAtMove)
        assertEquals(0, local.size)
        assertEquals(1, notice.unread())
    }
}

/** 預けた仕事を [drain] まで溜める預け先（単一の thread の預け先の順を保つ）。 */
private class QueuedExecutorService : java.util.concurrent.AbstractExecutorService() {
    private val tasks = ArrayDeque<Runnable>()

    fun drain() {
        while (tasks.isNotEmpty()) tasks.removeFirst().run()
    }

    override fun execute(command: Runnable) {
        tasks.addLast(command)
    }

    override fun shutdown() = Unit
    override fun shutdownNow(): MutableList<Runnable> = mutableListOf()
    override fun isShutdown() = false
    override fun isTerminated() = false
    override fun awaitTermination(timeout: Long, unit: java.util.concurrent.TimeUnit) = true
}
