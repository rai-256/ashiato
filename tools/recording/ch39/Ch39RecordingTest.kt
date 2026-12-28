// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.NotificationManager
import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.time.Instant

/** 録画専用。CH39 のサーバの異常が携帯の「バックアップ」通知として出て、直ると消える様子を撮る。 */
@RunWith(AndroidJUnit4::class)
class Ch39RecordingTest {
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private val context: Context get() = ApplicationProvider.getApplicationContext()
    private val device get() = UiDevice.getInstance(instrumentation)

    @Test
    fun serverAlertNoticeForRecording() {
        assumeTrue("録画のときだけ走る（-e recording 1）", InstrumentationRegistry.getArguments().getString("recording") == "1")
        instrumentation.uiAutomation.grantRuntimePermission(context.packageName, Manifest.permission.POST_NOTIFICATIONS)
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.cancel(ServerAlertNotifier.NOTIFICATION_ID)
        val notifier = ServerAlertNotifier(context)
        try {
            device.openNotification()
            hold()
            notifier.show(listOf(alert("backup_stale", null)), sound = true)
            expect("バックアップが取れていません")
            expect("まだ一度も取れていません")

            notifier.show(listOf(alert("backup_chosen_unavailable", Instant.parse("2026-12-08T17:00:00Z"))), sound = false)
            expect("選んだ置き場にバックアップが届いていません")
            expect("いまは既定の置き場にだけ取っています")

            notifier.dismiss()
            assertTrue("直った後もサーバの異常の通知が消えない", device.wait(Until.gone(By.textContains("選んだ置き場にバックアップ")), TIMEOUT_MS))
            hold(LONG_HOLD_MS)
        } finally {
            manager.cancel(ServerAlertNotifier.NOTIFICATION_ID)
            device.pressBack()
        }
    }

    private fun alert(kind: String, lastSuccessAt: Instant?) = ServerAlert(39, "backup", kind, Instant.parse("2026-12-09T17:00:00Z"), lastSuccessAt)
    private fun expect(text: String) {
        assertNotNull("通知に「$text」が出ない", device.wait(Until.findObject(By.textContains(text)), TIMEOUT_MS))
        hold()
    }
    private fun hold(ms: Long = HOLD_MS) = Thread.sleep(ms)

    private companion object {
        const val TIMEOUT_MS = 20_000L
        const val HOLD_MS = 2_500L
        const val LONG_HOLD_MS = 5_000L
    }
}
