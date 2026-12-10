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
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.io.File
import java.time.Instant

/**
 * CH35: 携帯の途切れの通知に理由を出す（D5・D11・D12・D18）。
 * サーバの応答の材料（`crates/server/tests/fixtures/outages/ch35-*.json`）は写さず repo から読む。
 */
@RunWith(RobolectricTestRunner::class)
class Ch35OutageReasonTest {
    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private val manager: NotificationManager get() = app.getSystemService(NotificationManager::class.java)
    private val at = Instant.parse("2026-12-04T03:00:00Z")

    private fun fixture(name: String): String {
        val cwd = File(System.getProperty("user.dir"))
        return generateSequence(cwd) { it.parentFile }
            .map { File(it, "crates/server/tests/fixtures/outages/$name") }
            .firstOrNull(File::isFile)?.readText()
            ?: error("材料が見つからない: $name user.dir=$cwd")
    }

    private fun start(): TestableLocationService {
        shadowOf(app).grantPermissions(android.Manifest.permission.POST_NOTIFICATIONS)
        return Robolectric.buildService(TestableLocationService::class.java, Intent())
            .create().startCommand(0, 1).get()
    }

    private fun shown(): Notification? = shadowOf(manager).getNotification(OutageNotifier.OUTAGE_NOTIFICATION_ID)

    private fun bodyOf(n: Notification) = n.extras.getCharSequence(Notification.EXTRA_TEXT).toString()

    private fun silent(n: Notification) = n.groupAlertBehavior == Notification.GROUP_ALERT_SUMMARY

    private fun outage(reason: OutageReason, id: Long = 1) = Outage(id, "c01-location", "位置", at, reason)

    private fun ready(vararg o: Outage) = OutageResult.Ready(o.toList())

    private class Run(var state: NoticeState = NoticeState()) {
        /** 1 回の問い合わせ。音が鳴るか（Show の sound）を返す */
        fun ask(result: OutageResult): Boolean? {
            val d = OutageNotice.decide(state, result)
            state = d.next
            return (d.action as? NoticeAction.Show)?.sound
        }
    }

    @Test
    fun `送れていない途切れは送れていませんの文言で出る`() {
        // Scenario: 送れていない途切れは「送れていません」の文言で出る
        val service = start()
        service.outageReply = Outcome.Responded(200, fixture("ch35-pc-not-sending.json"))
        service.beatScheduler.fire()

        assertNotNull(shown())
        val n = shown()!!
        assertTrue(bodyOf(n), bodyOf(n).contains("PC のウィンドウ") && bodyOf(n).contains("送れていません"))
        assertFalse(silent(n))
    }

    @Test
    fun `携帯は自分のソースの送れていない途切れも通知に出す`() {
        // Scenario: 携帯は自分のソースの送れていない途切れも通知に出す
        val service = start()
        service.outageReply = Outcome.Responded(200, fixture("ch35-phone-not-sending.json"))
        service.beatScheduler.fire()

        val n = shown()!!
        assertTrue(bodyOf(n), bodyOf(n).contains("携帯端末の位置") && bodyOf(n).contains("送れていません"))
    }

    @Test
    fun `止まった PC の途切れを携帯が知らせる`() {
        // Scenario: 止まった PC の途切れを携帯が知らせる
        val service = start()
        service.outageReply = Outcome.Responded(200, fixture("ch35-pc-stopped.json"))
        service.beatScheduler.fire()

        val n = shown()!!
        assertTrue(bodyOf(n), bodyOf(n).contains("PC のウィンドウ") && bodyOf(n).contains("途切れています"))
    }

    @Test
    fun `理由の欄が無い応答は止まっているとして読む`() {
        val service = start()
        service.outageReply = Outcome.Responded(200, OutageFixtures.READY_LOCATION)
        service.beatScheduler.fire()

        assertTrue(bodyOf(shown()!!).contains("途切れています"))
    }

    @Test
    fun `送れていないから止まっているに変わると音がもう 1 回鳴る`() {
        // Scenario: 送れていないから止まっているに変わると音がもう 1 回鳴る
        val run = Run()
        assertEquals(true, run.ask(ready(outage(OutageReason.NotSending))))
        assertEquals(true, run.ask(ready(outage(OutageReason.Stopped))))
    }

    @Test
    fun `止まっているから送れていないに変わっても音は鳴らない`() {
        // Scenario: 止まっているから送れていないに変わっても音は鳴らない
        val run = Run()
        assertEquals(true, run.ask(ready(outage(OutageReason.Stopped))))
        assertEquals(false, run.ask(ready(outage(OutageReason.NotSending))))
    }

    @Test
    fun `止まっているで鳴らし直した後は理由が行き来しても鳴らない`() {
        // Scenario: 止まっているで鳴らし直した後は理由が行き来しても鳴らない
        val run = Run()
        run.ask(ready(outage(OutageReason.NotSending)))
        run.ask(ready(outage(OutageReason.Stopped)))
        assertEquals(false, run.ask(ready(outage(OutageReason.NotSending))))
        assertEquals(false, run.ask(ready(outage(OutageReason.Stopped))))
    }

    @Test
    fun `止まっているで始まった途切れも送れていないを挟んで止まっているに戻ると 1 回鳴る`() {
        // Scenario: 止まっているで始まった途切れも送れていないを挟んで止まっているに戻ると 1 回鳴る
        val run = Run()
        assertEquals(true, run.ask(ready(outage(OutageReason.Stopped))))
        assertEquals(false, run.ask(ready(outage(OutageReason.NotSending))))
        assertEquals(true, run.ask(ready(outage(OutageReason.Stopped))))
    }

    @Test
    fun `起動し直した後も止まっているで鳴らした途切れでは鳴らない`() {
        // Scenario: 起動し直した後も止まっているで鳴らした途切れでは鳴らない
        val prefs = app.getSharedPreferences("ch35-restart", Context.MODE_PRIVATE)
        var d = OutageNotice.decide(OutageNotice(prefs).load(), ready(outage(OutageReason.NotSending)))
        OutageNotice(prefs).save(d.next)
        d = OutageNotice.decide(OutageNotice(prefs).load(), ready(outage(OutageReason.Stopped)))
        assertEquals(true, (d.action as NoticeAction.Show).sound)
        OutageNotice(prefs).save(d.next)

        // 作り直した OutageNotice（同じ SharedPreferences）
        d = OutageNotice.decide(OutageNotice(prefs).load(), ready(outage(OutageReason.Stopped)))
        assertEquals(false, (d.action as NoticeAction.Show).sound)
    }

    @Test
    fun `理由を覚える前の版の覚えで鳴らした途切れは更新後に鳴らない`() {
        // Scenario: 理由を覚える前の版の覚えで鳴らした途切れは更新後に鳴らない
        val prefs = app.getSharedPreferences("ch35-old-a", Context.MODE_PRIVATE)
        prefs.edit().putStringSet("sounded", setOf("1")).putBoolean("shown", true).commit()

        val d = OutageNotice.decide(OutageNotice(prefs).load(), ready(outage(OutageReason.Stopped)))
        assertEquals(false, (d.action as NoticeAction.Show).sound)
    }

    @Test
    fun `前の版で鳴らした送れていない途切れは止まっているに変わると鳴る`() {
        // Scenario: 前の版で鳴らした送れていない途切れは止まっているに変わると鳴る
        val prefs = app.getSharedPreferences("ch35-old-b", Context.MODE_PRIVATE)
        prefs.edit().putStringSet("sounded", setOf("1")).putBoolean("shown", true).commit()
        val notice = OutageNotice(prefs)

        var d = OutageNotice.decide(notice.load(), ready(outage(OutageReason.NotSending)))
        assertEquals(false, (d.action as NoticeAction.Show).sound)
        notice.save(d.next)
        d = OutageNotice.decide(notice.load(), ready(outage(OutageReason.Stopped)))
        assertEquals(true, (d.action as NoticeAction.Show).sound)
    }
}
