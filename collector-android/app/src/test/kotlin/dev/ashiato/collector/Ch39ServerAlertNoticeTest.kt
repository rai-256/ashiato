// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.Application
import android.app.NotificationManager
import android.content.Context
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.io.File
import java.time.Instant

@RunWith(RobolectricTestRunner::class)
class Ch39ServerAlertNoticeTest {
    private val prefs = ApplicationProvider.getApplicationContext<Context>()
        .getSharedPreferences("ch39-red", Context.MODE_PRIVATE)

    @Test
    fun `新しい異常は音つきで出す`() {
        // Scenario: 新しいサーバの異常で音つきの通知が 1 通出る
        val result = ServerAlertResult.Ready(listOf(alert(1, "backup_stale")))
        val decision = ServerAlertNotice.decide(ServerAlertNoticeState(), result, null)
        assertTrue((decision.action as ServerAlertNoticeAction.Show).sound)
    }

    @Test fun `続く異常は音なし`() { // Scenario: 続くサーバの異常では音を鳴らさずに通知が残る
        val state = ServerAlertNoticeState(mapOf(1L to ServerAlertKind.STALE), true)
        assertFalse(
            (
                ServerAlertNotice.decide(
                    state,
                    ready(alert(1, "backup_stale")),
                    null
                ).action as ServerAlertNoticeAction.Show
                ).sound
        )
    }

    @Test fun `重い種類で再通知`() { // Scenario: 種類が重くなるとサーバの異常の通知がもう 1 回鳴る
        val state = ServerAlertNoticeState(mapOf(1L to ServerAlertKind.CHOSEN_UNAVAILABLE), true)
        assertTrue(
            (
                ServerAlertNotice.decide(
                    state,
                    ready(alert(1, "backup_stale")),
                    null
                ).action as ServerAlertNoticeAction.Show
                ).sound
        )
    }

    @Test fun `軽い種類は音なしで差し替え`() { // Scenario: 種類が軽くなるとサーバの異常の通知は音を鳴らさずに差し替わる
        val state = ServerAlertNoticeState(mapOf(1L to ServerAlertKind.STALE), true)
        assertFalse(
            (
                ServerAlertNotice.decide(
                    state,
                    ready(alert(1, "backup_chosen_unavailable")),
                    null
                ).action as ServerAlertNoticeAction.Show
                ).sound
        )
    }

    @Test fun `軽く戻っても再通知しない`() { // Scenario: 軽くなった後にまた重くなっても、鳴らした種類より重くなければ鳴らない
        val state = ServerAlertNoticeState(mapOf(1L to ServerAlertKind.STALE), true)
        val lighter = ServerAlertNotice.decide(state, ready(alert(1, "backup_chosen_unavailable")), null).next
        assertFalse(
            (
                ServerAlertNotice.decide(
                    lighter,
                    ready(alert(1, "backup_stale")),
                    null
                ).action as ServerAlertNoticeAction.Show
                ).sound
        )
    }

    @Test fun `空一覧で黙って消す`() { // Scenario: サーバの異常が直ると通知が黙って消える
        assertEquals(
            ServerAlertNoticeAction.Dismiss,
            ServerAlertNotice.decide(ServerAlertNoticeState(shown = true), ready(), null).action
        )
    }

    @Test fun `到達不能は保持`() { // Scenario: サーバに届かない間はサーバの異常の通知が変わらない
        val state = ServerAlertNoticeState(mapOf(1L to ServerAlertKind.STALE), true)
        assertEquals(
            ServerAlertNoticeAction.Nothing,
            ServerAlertNotice.decide(state, ServerAlertResult.Unreachable, null).action
        )
    }

    @Test fun `pendingは保持`() { // Scenario: 判定を待っている間はサーバの異常の通知が変わらない
        val state = ServerAlertNoticeState(mapOf(1L to ServerAlertKind.STALE), true)
        assertEquals(
            ServerAlertNoticeAction.Nothing,
            ServerAlertNotice.decide(state, ServerAlertResult.Pending, null).action
        )
    }

    @Test fun `未知項目を飛ばす`() { // Scenario: 知らない種類の 1 件は飛ばす
        assertEquals(
            ServerAlertNoticeAction.Nothing,
            ServerAlertNotice.decide(ServerAlertNoticeState(), ready(alert(1, "future_kind")), null).action
        )
    }

    @Test fun `再起動後は鳴らさない`() { // Scenario: 起動し直しても同じサーバの異常では鳴らない
        val notice = ServerAlertNotice(prefs)
        val d = ServerAlertNotice.decide(ServerAlertNoticeState(), ready(alert(1, "backup_stale")), null)
        notice.save(d.next)
        assertFalse(
            (
                ServerAlertNotice.decide(
                    notice.load(),
                    ready(alert(1, "backup_stale")),
                    null
                ).action as ServerAlertNoticeAction.Show
                ).sound
        )
    }

    @Test fun `端末ごとに鳴らす`() { // Scenario: 同じサーバの異常でも端末ごとに 1 回鳴る
        val app = ApplicationProvider.getApplicationContext<Application>()
        val first = ServerAlertNotice(app.getSharedPreferences("ch39-device-a", Context.MODE_PRIVATE))
        val second = ServerAlertNotice(app.getSharedPreferences("ch39-device-b", Context.MODE_PRIVATE))
        val result = ready(alert(1, "backup_stale"))
        val firstDecision = ServerAlertNotice.decide(first.load(), result, null)
        assertTrue((firstDecision.action as ServerAlertNoticeAction.Show).sound)
        first.save(firstDecision.next)
        // 1 台目が鳴らして覚えた後でも、2 台目はまだ鳴らしていないので鳴る。
        val secondDecision = ServerAlertNotice.decide(second.load(), result, null)
        assertTrue((secondDecision.action as ServerAlertNoticeAction.Show).sound)
        second.save(secondDecision.next)
        assertFalse((ServerAlertNotice.decide(first.load(), result, null).action as ServerAlertNoticeAction.Show).sound)
        assertFalse(
            (ServerAlertNotice.decide(second.load(), result, null).action as ServerAlertNoticeAction.Show).sound
        )
    }

    @Test fun `一度も取れていない文面`() { // Scenario: 一度も取れていなければ文面にそう出る
        assertTrue(ServerAlertNotifier.body(alert(1, "backup_stale")).contains("まだ一度も取れていません"))
    }

    @Test fun `私的な値を文面に出さない`() { // Scenario: サーバの異常の通知に記録の値と置き場の場所が載らない
        val text = ServerAlertNotifier.body(alert(1, "backup_chosen_unavailable"))
        assertFalse(text.contains("C:\\"))
        assertFalse(text.contains("record"))
    }

    @Test fun `選んだ置き場の文面`() { // Scenario: 選んだ置き場に届かない通知は選んだ置き場の時刻と既定の置き場のことを出す
        // 日時は端末の時刻帯の `M/D HH:mm`。時刻帯は試験の中で固定する（review/code.md R4）
        val a = alert(1, "backup_chosen_unavailable").copy(lastSuccessAt = Instant.parse("2026-12-08T17:00:00Z"))
        assertEquals(
            "選んだ置き場に最後に取れたのは 12/9 02:00 です。いまは既定の置き場にだけ取っています",
            ServerAlertNotifier.body(a, java.time.ZoneId.of("Asia/Tokyo")),
        )
        assertEquals(
            "選んだ置き場に最後に取れたのは 12/8 17:00 です。いまは既定の置き場にだけ取っています",
            ServerAlertNotifier.body(a, java.time.ZoneOffset.UTC),
        )
    }

    @Test fun `時刻を読めない1件だけを飛ばす`() { // review/code.md R13: 1 件の時刻が読めなくても、ほかの異常は通知に出る
        val app = ApplicationProvider.getApplicationContext<Application>()
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        val notice = ServerAlertNotice(app.getSharedPreferences("ch39-bad-time", Context.MODE_PRIVATE))
        app.getSystemService(NotificationManager::class.java).cancel(ServerAlertNotifier.NOTIFICATION_ID)
        val body = """
            {"status":"ready","alerts":[
              {"alert_id":102,"domain":"backup","kind":"backup_stale","since":"2026-12-08T17:00:00Z","last_success_at":null},
              {"alert_id":103,"domain":"backup","kind":"backup_unreadable","since":"not-a-time","last_success_at":null}
            ]}
        """.trimIndent()
        ServerAlertPoller(
            query = ServerAlertQuery { Outcome.Responded(200, body) },
            notice = notice,
            notifier = ServerAlertNotifier(app),
            deviceId = { "device" },
            storageLevel = { null },
            executor = DirectExecutorService(),
        ).poll()
        assertEquals(mapOf(102L to ServerAlertKind.STALE), notice.load().sounded)
        assertTrue(
            shadowOf(app.getSystemService(NotificationManager::class.java))
                .getNotification(ServerAlertNotifier.NOTIFICATION_ID) != null
        )
    }

    @Test fun `読めない文面は時刻なし`() { // Scenario: 状態を読めない通知は時刻を出さない
        assertEquals("サーバのバックアップの設定か状態の記録を確かめてください", ServerAlertNotifier.body(alert(1, "backup_unreadable")))
    }

    @Test fun `staleからunreadableは音なし`() { // Scenario: 取れていないから状態を読めないに変わっても鳴らない
        val state = ServerAlertNoticeState(mapOf(1L to ServerAlertKind.STALE), true)
        assertFalse(
            (
                ServerAlertNotice.decide(
                    state,
                    ready(alert(1, "backup_unreadable")),
                    null
                ).action as ServerAlertNoticeAction.Show
                ).sound
        )
    }

    @Test fun `chosenからunreadableは再通知`() { // Scenario: 選んだ置き場に届かないから状態を読めないに変わるともう 1 回鳴る
        val state = ServerAlertNoticeState(mapOf(1L to ServerAlertKind.CHOSEN_UNAVAILABLE), true)
        assertTrue(
            (
                ServerAlertNotice.decide(
                    state,
                    ready(alert(1, "backup_unreadable")),
                    null
                ).action as ServerAlertNoticeAction.Show
                ).sound
        )
    }

    @Test fun `backup stopped中のstaleは除外`() { // Scenario: 携帯で空きの通知がバックアップの止まる段なら取れていないを出さない
        assertEquals(
            ServerAlertNoticeAction.Nothing,
            ServerAlertNotice.decide(
                ServerAlertNoticeState(),
                ready(alert(1, "backup_stale")),
                StorageLevel.BACKUP_STOPPED
            ).action
        )
    }

    @Test fun `空きが戻るとstaleを鳴らす`() { // Scenario: 携帯で空きのレベルが下がった後は取れていないを音つきで出す
        assertTrue(
            (
                ServerAlertNotice.decide(
                    ServerAlertNoticeState(),
                    ready(alert(1, "backup_stale")),
                    StorageLevel.SOON
                ).action as ServerAlertNoticeAction.Show
                ).sound
        )
    }

    @Test fun `chosenはbackup stoppedでも出す`() { // Scenario: 携帯で空きの通知が出ていても選んだ置き場に届かないは出す
        assertTrue(
            (
                ServerAlertNotice.decide(
                    ServerAlertNoticeState(),
                    ready(alert(1, "backup_chosen_unavailable")),
                    StorageLevel.BACKUP_STOPPED
                ).action as ServerAlertNoticeAction.Show
                ).sound
        )
    }

    @Test fun `通知はbackupチャネル`() { // Scenario: 携帯のサーバの異常の通知はバックアップのチャネルで出る
        val app = ApplicationProvider.getApplicationContext<Application>()
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        ServerAlertNotifier(app).show(listOf(alert(1, "backup_stale")), true)
        assertEquals(
            "バックアップ",
            app.getSystemService(
                NotificationManager::class.java
            ).getNotificationChannel(ServerAlertNotifier.CHANNEL).name.toString()
        )
    }

    @Test fun `通知IDは空きの通知と重ならない`() {
        org.junit.Assert.assertNotEquals(SpaceNotifier.NEAR_NOTIFICATION_ID, ServerAlertNotifier.NOTIFICATION_ID)
    }

    @Test fun `前の版の404は保持`() { // Scenario: 前の版のサーバで一覧が読めなくても通知は変わらない
        val state = ServerAlertNoticeState(shown = true)
        val app = ApplicationProvider.getApplicationContext<Application>()
        // 通知を出せる状態にする。出せないと、404 の本文を読んでしまっても覚えも通知も変わらない。
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        val notice = ServerAlertNotice(app.getSharedPreferences("ch39-404", Context.MODE_PRIVATE))
        notice.save(state)
        app.getSystemService(NotificationManager::class.java).cancel(ServerAlertNotifier.NOTIFICATION_ID)
        ServerAlertPoller(
            query = ServerAlertQuery { Outcome.Responded(404, fixture("ch39-stale.json")) },
            notice = notice,
            notifier = ServerAlertNotifier(app),
            deviceId = { "device" },
            storageLevel = { null },
            executor = DirectExecutorService(),
        ).poll()
        assertEquals(state, notice.load())
        assertEquals(
            null,
            shadowOf(app.getSystemService(NotificationManager::class.java))
                .getNotification(ServerAlertNotifier.NOTIFICATION_ID)
        )
    }

    @Test fun `出せない間は覚えを進めない`() { // Scenario: 出せなかったサーバの異常の通知は次の契機で音つきで出る
        val app = ApplicationProvider.getApplicationContext<Application>()
        val notice = ServerAlertNotice(app.getSharedPreferences("ch39-failed", Context.MODE_PRIVATE))
        val poller = ServerAlertPoller(
            query = ServerAlertQuery { Outcome.Responded(200, fixture("ch39-stale-never.json")) },
            notice = notice,
            notifier = ServerAlertNotifier(app),
            deviceId = { "device" },
            storageLevel = { null },
            executor = DirectExecutorService(),
        )
        shadowOf(app).denyPermissions(Manifest.permission.POST_NOTIFICATIONS)
        poller.poll()
        assertEquals(ServerAlertNoticeState(), notice.load())
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        poller.poll()
        val posted = shadowOf(app.getSystemService(NotificationManager::class.java))
            .getNotification(ServerAlertNotifier.NOTIFICATION_ID)
        assertTrue(posted != null)
        assertFalse(posted!!.groupAlertBehavior == android.app.Notification.GROUP_ALERT_SUMMARY)
    }

    private fun fixture(name: String): String {
        val cwd = File(System.getProperty("user.dir"))
        return generateSequence(cwd) { it.parentFile }
            .map { File(it, "crates/server/tests/fixtures/server-alerts/$name") }
            .firstOrNull(File::isFile)?.readText()
            ?: error("材料が見つからない: $name user.dir=$cwd")
    }

    private fun ready(vararg alerts: ServerAlert) = ServerAlertResult.Ready(alerts.toList())

    private fun alert(id: Long, kind: String) = ServerAlert(
        id,
        "backup",
        kind,
        Instant.parse("2026-12-08T17:00:00Z"),
        null,
    )
}
