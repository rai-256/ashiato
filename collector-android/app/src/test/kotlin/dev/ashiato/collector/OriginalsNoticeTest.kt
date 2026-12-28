// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant
import java.time.ZoneId

/** 原本の確かめ（#611）の知らせ。 */
class OriginalsNoticeTest {
    private val lost = alert(7, "originals_mismatch", "originals")

    @Test
    fun `食い違いは異常ごとに1回だけ鳴り増えた分はもう1回鳴る`() { // Scenario: 原本の食い違いを、携帯と PC の通知で 1 回鳴らして知らせる
        val first = decide(ServerAlertNoticeState(), lost)
        assertTrue((first.action as ServerAlertNoticeAction.Show).sound)
        val again = decide(first.next, lost)
        assertTrue(!(again.action as ServerAlertNoticeAction.Show).sound)
        val more = decide(again.next, lost.copy(alertId = 8))
        assertTrue((more.action as ServerAlertNoticeAction.Show).sound)
        assertEquals(ServerAlertNoticeAction.Dismiss, decide(more.next).action)
    }

    @Test
    fun `領域の違う件は飛ばし確かめられない知らせは出す`() {
        val wrong = lost.copy(domain = "backup")
        assertEquals(ServerAlertNoticeAction.Nothing, decide(ServerAlertNoticeState(), wrong).action)
        listOf("originals_unreadable", "originals_check_stale").forEach { kind ->
            val shown = decide(ServerAlertNoticeState(), alert(9, kind, "originals_check"))
            assertTrue((shown.action as ServerAlertNoticeAction.Show).sound)
        }
    }

    @Test
    fun `文面は一覧の場所と最後に確かめ終えた時刻を言う`() {
        assertTrue(ServerAlertNotifier.body(lost).contains("「原本の確かめ」に一覧があります"))
        val stale = alert(9, "originals_check_stale", "originals_check")
        assertEquals("写真と動画の原本を、まだ一度も確かめ終えていません", ServerAlertNotifier.body(stale))
        assertEquals(
            "写真と動画の原本を最後に確かめ終えたのは 12/13 03:00 です",
            ServerAlertNotifier.body(
                stale.copy(lastSuccessAt = Instant.parse("2026-12-12T18:00:00Z")),
                ZoneId.of("Asia/Tokyo"),
            ),
        )
    }

    private fun decide(state: ServerAlertNoticeState, vararg alerts: ServerAlert) =
        ServerAlertNotice.decide(state, ServerAlertResult.Ready(alerts.toList()), null)

    private fun alert(id: Long, kind: String, domain: String) =
        ServerAlert(id, domain, kind, Instant.parse("2026-12-12T18:00:00Z"), null)
}
