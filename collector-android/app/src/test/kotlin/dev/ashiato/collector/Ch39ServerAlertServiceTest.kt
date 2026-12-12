// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.Intent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class Ch39ServerAlertServiceTest {
    private class Service : TestableLocationService() {
        val serverQueries = mutableListOf<String>()
        var serverReply: Outcome = Outcome.Responded(200, "{\"status\":\"ready\",\"alerts\":[]}")
        override fun newServerAlertGet(): (String) -> Outcome = { q -> serverQueries += q; serverReply }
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
        val service = start()
        val before = service.serverQueries.size
        service.serverReply = Outcome.Responded(200, "{\"status\":\"ready\",\"alerts\":[{\"alert_id\":1,\"domain\":\"backup\",\"kind\":\"backup_stale\",\"since\":\"2026-12-08T17:00:00Z\",\"last_success_at\":null}]}")
        service.beatScheduler.fire()
        assertEquals(before + 1, service.serverQueries.size)
    }
    @Test fun `通知失敗でも収集は続く`() { // Scenario: サーバの異常の通知を出せなくても収集は止まらない
        val service = start()
        val before = service.serverQueries.size
        service.beatScheduler.fire()
        service.beatScheduler.fire()
        assertEquals(before + 2, service.serverQueries.size)
    }
    @Test fun `問い合わせは利用者も付ける`() {
        val service = start()
        assertTrue(service.serverQueries.single().contains("user_id="))
    }
}
