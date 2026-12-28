// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import android.content.Context
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

/** 試す時期の通知の文を、応答の訳に合わせる所（#610）。応答の読み取りから OS の通知まで通す。 */
@RunWith(RobolectricTestRunner::class)
class RestoreTrialNoticeUpdateTest {
    private val app = ApplicationProvider.getApplicationContext<Application>()
    private val manager = app.getSystemService(NotificationManager::class.java)
    private var standing = "never"
    private val poller = ServerAlertPoller(
        query = ServerAlertQuery { Outcome.Responded(200, reply()) },
        notice = ServerAlertNotice(app.getSharedPreferences("restore-trial-update", Context.MODE_PRIVATE)),
        notifier = ServerAlertNotifier(app),
        deviceId = { "device" },
        storageLevel = { null },
        executor = DirectExecutorService(),
    )

    @Test
    fun `出ている通知の文は合わせ払った通知は戻さない`() { // Scenario: 本人が払った試す時期の通知は、文が変わっても戻さない
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        poller.poll()
        assertEquals("まだ一度も試していません。設定のバックアップから試せます", shownText())
        standing = "failed"
        poller.poll()
        assertEquals("まだ戻せていません。設定のバックアップから試せます", shownText())

        manager.cancel(ServerAlertNotifier.NOTIFICATION_ID)
        standing = "never"
        poller.poll()
        assertNull(shownText())
    }

    private fun shownText(): String? = shadowOf(manager)
        .getNotification(ServerAlertNotifier.NOTIFICATION_ID)
        ?.extras?.getCharSequence(Notification.EXTRA_TEXT)?.toString()

    private fun reply() = """
        {"status":"ready","alerts":[
          {"alert_id":7,"domain":"restore_trial","kind":"restore_trial_due",
           "since":"2026-12-08T17:00:00Z","last_success_at":null,"trial_standing":"$standing"}
        ]}
    """.trimIndent()
}
