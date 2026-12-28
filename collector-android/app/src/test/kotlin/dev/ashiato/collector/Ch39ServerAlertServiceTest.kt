// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.Intent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.shadows.ShadowLog
import java.io.File
import java.util.Collections
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

@RunWith(RobolectricTestRunner::class)
class Ch39ServerAlertServiceTest {
    private class Service : TestableLocationService() {
        val serverQueries = mutableListOf<String>()
        var serverReply: Outcome = Outcome.Responded(200, "{\"status\":\"ready\",\"alerts\":[]}")
        override fun newServerAlertGet(): (String) -> Outcome = { q ->
            serverQueries += q
            serverReply
        }
        override fun newStorageGet(): (String) -> Outcome = { q ->
            storageQueries += q
            Thread.sleep(20)
            storageReply
        }
    }

    /** 本番と同じ 1 本の糸（`newOutageExecutor` を差し替えない）。空きの読み出しの途中に一覧を読んだら覚える（review/code.md R3） */
    private class SerialService : TestableLocationService() {
        val serial: ExecutorService = Executors.newSingleThreadExecutor()
        val serverQueries: MutableList<String> = Collections.synchronizedList(mutableListOf())

        @Volatile var serverReply: Outcome = Outcome.Responded(200, "{\"status\":\"ready\",\"alerts\":[]}")

        @Volatile var storageInFlight = false
        val queriedDuringStorage = AtomicBoolean(false)
        override fun newOutageExecutor(): ExecutorService = serial
        override fun newServerAlertGet(): (String) -> Outcome = { q ->
            if (storageInFlight) queriedDuringStorage.set(true)
            serverQueries += q
            serverReply
        }
        override fun newStorageGet(): (String) -> Outcome = { q ->
            storageInFlight = true
            try {
                storageQueries += q
                Thread.sleep(200)
                storageReply
            } finally {
                storageInFlight = false
            }
        }
        fun drain() { serial.submit {}.get(10, TimeUnit.SECONDS) }
    }

    private fun start(): Service = Robolectric.buildService(Service::class.java, Intent())
        .create().startCommand(0, 1).get()

    @Test fun `生存信号の契機で一度読む`() { // Scenario: 携帯はサーバの異常の一覧を途切れの問い合わせの契機で 1 回読む
        val service = start()
        val before = service.serverQueries.size
        service.beatScheduler.fire()
        assertEquals(before + 1, service.serverQueries.size)
        assertTrue(service.serverQueries.last().contains("device_id="))
    }

    @Test fun `通知失敗をログに残す`() { // Scenario: サーバの異常の通知を出せなければ諦めたことがログに残る
        val app = org.robolectric.RuntimeEnvironment.getApplication()
        shadowOf(app).denyPermissions(android.Manifest.permission.POST_NOTIFICATIONS)
        ShadowLog.clear()
        val service = start()
        service.serverReply = Outcome.Responded(200, fixture("ch39-stale-never.json"))
        service.beatScheduler.fire()
        assertTrue(ShadowLog.getLogs().any { it.msg == Telemetry.line("server_alert_notice_skipped", source = null) })
    }

    @Test fun `通知失敗でも収集は続く`() { // Scenario: サーバの異常の通知を出せなくても収集は止まらない
        val app = org.robolectric.RuntimeEnvironment.getApplication()
        shadowOf(app).denyPermissions(android.Manifest.permission.POST_NOTIFICATIONS)
        val service = start()
        service.serverReply = Outcome.Responded(200, fixture("ch39-stale-never.json"))
        val before = service.heartbeatOutboxForTest.snapshot().size
        service.beatScheduler.fire()
        val afterFirst = service.heartbeatOutboxForTest.snapshot().size
        assertTrue(afterFirst > before)
        service.beatScheduler.fire()
        assertTrue(service.heartbeatOutboxForTest.snapshot().size > afterFirst)
    }

    @Test fun `空きの読み出し後のレベルで同じ契機を判断する`() {
        val app = org.robolectric.RuntimeEnvironment.getApplication()
        shadowOf(app).grantPermissions(android.Manifest.permission.POST_NOTIFICATIONS)
        val service = start()
        service.storageReply = Outcome.Responded(200, "{\"level\":\"backup_stopped\",\"drives\":[]}")
        service.serverReply = Outcome.Responded(200, fixture("ch39-stale-never.json"))
        app.getSystemService(android.app.NotificationManager::class.java)
            .cancel(ServerAlertNotifier.NOTIFICATION_ID)
        val storageBefore = service.storageQueries.size
        val serverBefore = service.serverQueries.size
        service.beatScheduler.fire()
        assertEquals(storageBefore + 1, service.storageQueries.size)
        assertEquals(serverBefore + 1, service.serverQueries.size)
        assertEquals(
            null,
            shadowOf(app.getSystemService(android.app.NotificationManager::class.java))
                .getNotification(ServerAlertNotifier.NOTIFICATION_ID)
        )
    }

    @Test fun `空きの読み出しと同じ1本の糸で後に一覧を読む`() { // review/spec.md R4・D6（review/code.md R3）
        val app = org.robolectric.RuntimeEnvironment.getApplication()
        shadowOf(app).grantPermissions(android.Manifest.permission.POST_NOTIFICATIONS)
        val service = Robolectric.buildService(SerialService::class.java, Intent()).create().startCommand(0, 1).get()
        try {
            service.drain()
            service.storageReply = Outcome.Responded(200, "{\"level\":\"backup_stopped\",\"drives\":[]}")
            service.serverReply = Outcome.Responded(200, fixture("ch39-stale-never.json"))
            app.getSystemService(android.app.NotificationManager::class.java)
                .cancel(ServerAlertNotifier.NOTIFICATION_ID)
            val serverBefore = service.serverQueries.size
            service.beatScheduler.fire()
            service.drain()
            // 別の糸に載せると、一覧の問い合わせが空きの読み出しの 200ms の間に走るか、drain の後に遅れて来る
            Thread.sleep(300)
            assertEquals(serverBefore + 1, service.serverQueries.size)
            assertEquals(false, service.queriedDuringStorage.get())
            assertEquals(
                null,
                shadowOf(app.getSystemService(android.app.NotificationManager::class.java))
                    .getNotification(ServerAlertNotifier.NOTIFICATION_ID)
            )
        } finally {
            service.serial.shutdownNow()
        }
    }

    @Test fun `問い合わせは利用者も付ける`() {
        val service = start()
        assertTrue(service.serverQueries.single().contains("user_id="))
    }

    private fun fixture(name: String): String {
        val cwd = File(System.getProperty("user.dir"))
        return generateSequence(cwd) { it.parentFile }
            .map { File(it, "crates/server/tests/fixtures/server-alerts/$name") }
            .firstOrNull(File::isFile)?.readText()
            ?: error("材料が見つからない: $name user.dir=$cwd")
    }
}
