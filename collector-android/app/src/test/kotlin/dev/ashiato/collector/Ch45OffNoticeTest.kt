// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant

class Ch45OffNoticeTest {
    @Test
    fun `7日までは切断通知を出さない`() { // Scenario: 切ってから 7 日までは、携帯に通知を出さない
        val decision = ServerAlertNotice.decide(
            ServerAlertNoticeState(),
            ready(alert(1, "backup_off")),
            null,
        )
        assertEquals(ServerAlertNoticeAction.Nothing, decision.action)
        assertTrue(decision.next.sounded.isEmpty())
    }

    @Test
    fun `7日を超えると切断通知を音つきで出す`() { // Scenario: 切ってから 7 日を超えると、携帯に音つきの通知が 1 通出る
        val before = ServerAlertNotice.decide(
            ServerAlertNoticeState(),
            ready(alert(1, "backup_off")),
            null,
        )
        val decision = ServerAlertNotice.decide(
            before.next,
            ready(alert(1, "backup_off_long")),
            null,
        )
        val show = decision.action as ServerAlertNoticeAction.Show
        assertTrue(show.sound)
        assertTrue(ServerAlertNotifier.title(show.alerts.single()).contains("拠点内のバックアップを切っています"))
    }

    @Test
    fun `拠点外を7日超え切ると領域offsiteの通知を出す`() {
        val decision = ServerAlertNotice.decide(
            ServerAlertNoticeState(),
            ready(alert(1, "offsite_off_long", "offsite")),
            null,
        )
        assertTrue((decision.action as ServerAlertNoticeAction.Show).sound)
    }

    @Test
    fun `拠点外へ送る写しが無い異常は通知しない`() { // Scenario: 拠点外へ送る写しが無いことは、通知に出さない
        val decision = ServerAlertNotice.decide(
            ServerAlertNoticeState(),
            ready(alert(1, "offsite_no_source")),
            null,
        )
        assertEquals(ServerAlertNoticeAction.Nothing, decision.action)
        assertTrue(decision.next.sounded.isEmpty())
    }

    private fun ready(vararg alerts: ServerAlert) = ServerAlertResult.Ready(alerts.toList())

    private fun alert(id: Long, kind: String, domain: String = "backup") = ServerAlert(
        id,
        domain,
        kind,
        Instant.parse("2026-12-08T17:00:00Z"),
        null,
    )
}
