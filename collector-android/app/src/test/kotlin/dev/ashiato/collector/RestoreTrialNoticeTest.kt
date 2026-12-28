// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant
import java.time.ZoneId

/** 戻せるかを試す時期の知らせ（#610）。 */
class RestoreTrialNoticeTest {
    private val trial = alert(7, "restore_trial_due", "restore_trial")

    @Test
    fun `試す時期の通知は1回だけ出し払われても出し直さない`() { // Scenario: 試す時期になると、携帯に通知が 1 回出る
        val first = decide(ServerAlertNoticeState(), trial)
        assertTrue((first.action as ServerAlertNoticeAction.Show).sound)
        val again = decide(first.next, trial)
        assertEquals(ServerAlertNoticeAction.Nothing, again.action)
        assertEquals(first.next, again.next)
        assertEquals(ServerAlertNoticeAction.Dismiss, decide(again.next).action)
    }

    @Test
    fun `ほかの異常が直ったら試す時期の知らせだけに差し替える`() {
        val both = decide(ServerAlertNoticeState(), trial, alert(8, "backup_stale", "backup"))
        val left = decide(both.next, trial)
        val show = left.action as ServerAlertNoticeAction.Show
        assertEquals(listOf(trial), show.alerts)
        assertTrue(!show.sound)
        assertEquals(ServerAlertNoticeAction.Nothing, decide(left.next, trial).action)
    }

    @Test
    fun `訳が変わると出ている通知の文だけを1回合わせる`() { // Scenario: 試して戻せなければ、携帯と PC の通知の文も「まだ戻せていません」になる
        val never = trial.copy(trialStanding = "never")
        val failed = trial.copy(trialStanding = "failed")
        val first = decide(ServerAlertNoticeState(), never)
        val changed = decide(first.next, failed)
        assertEquals(ServerAlertNoticeAction.Update(listOf(failed)), changed.action)
        assertEquals(ServerAlertNoticeAction.Nothing, decide(changed.next, failed).action)
        // 保管先を替えた後の促しは別の知らせ（番号が違う）として届き、また 1 回鳴る
        val replaced = trial.copy(alertId = 9, trialStanding = "replaced")
        assertTrue((decide(changed.next, replaced).action as ServerAlertNoticeAction.Show).sound)
    }

    @Test
    fun `まだ戻せていない訳を言い分け知らない訳でも時期は出す`() {
        val texts = mapOf(
            null to "まだ一度も試していません",
            "never" to "まだ一度も試していません",
            "failed" to "まだ戻せていません",
            "replaced" to "保管先か鍵を替えてから、まだ試していません",
            "later" to "まだ一度も試していません",
        )
        texts.forEach { (standing, text) ->
            assertEquals(
                "$text。設定のバックアップから試せます",
                ServerAlertNotifier.body(trial.copy(trialStanding = standing)),
            )
        }
    }

    @Test
    fun `領域の違う試す時期の知らせは出さない`() {
        val wrong = alert(7, "restore_trial_due", "backup")
        assertEquals(ServerAlertNoticeAction.Nothing, decide(ServerAlertNoticeState(), wrong).action)
    }

    @Test
    fun `文面はどこで試すかを言いほかの知らせと並ぶと題を添える`() {
        assertEquals("バックアップから戻せるか、試す時期です", ServerAlertNotifier.title(trial))
        assertEquals("まだ一度も試していません。設定のバックアップから試せます", ServerAlertNotifier.body(trial))
        val before = trial.copy(lastSuccessAt = Instant.parse("2026-06-01T01:00:00Z"))
        assertEquals(
            "前に戻せたのは 6/1 10:00 です。設定のバックアップから試せます",
            ServerAlertNotifier.body(before, ZoneId.of("Asia/Tokyo")),
        )
        val stale = alert(8, "backup_stale", "backup")
        assertEquals(
            "まだ一度も取れていません\nバックアップから戻せるか、試す時期です（まだ一度も試していません。設定のバックアップから試せます）",
            ServerAlertNotifier.bodyOf(listOf(stale, trial), stale),
        )
        assertEquals(ServerAlertNotifier.body(trial), ServerAlertNotifier.bodyOf(listOf(trial), trial))
    }

    private fun decide(state: ServerAlertNoticeState, vararg alerts: ServerAlert) =
        ServerAlertNotice.decide(state, ServerAlertResult.Ready(alerts.toList()), null)

    private fun alert(id: Long, kind: String, domain: String) =
        ServerAlert(id, domain, kind, Instant.parse("2026-12-08T17:00:00Z"), null)
}
