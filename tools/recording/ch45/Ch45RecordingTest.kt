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

/** 録画専用。CH45 の7日を超えて切ったバックアップの通知を通知欄で見せる。 */
@RunWith(AndroidJUnit4::class)
class Ch45RecordingTest {
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private val context: Context get() = ApplicationProvider.getApplicationContext()
    private val device get() = UiDevice.getInstance(instrumentation)

    @Test
    fun backupOffLongNoticeForRecording() {
        assumeTrue("録画のときだけ走る（-e recording 1）", InstrumentationRegistry.getArguments().getString("recording") == "1")
        instrumentation.uiAutomation.grantRuntimePermission(context.packageName, Manifest.permission.POST_NOTIFICATIONS)
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.cancel(ServerAlertNotifier.NOTIFICATION_ID)
        val notifier = ServerAlertNotifier(context)
        try {
            device.openNotification()
            show(notifier, "backup", "backup_off_long", "拠点内のバックアップを切っています")
            show(notifier, "offsite", "offsite_off_long", "拠点外へのバックアップを切っています")
            notifier.dismiss()
            assertTrue("直った後もバックアップを切った通知が残る", device.wait(Until.gone(By.textContains("拠点外へのバックアップ")), TIMEOUT_MS))
        } finally {
            manager.cancel(ServerAlertNotifier.NOTIFICATION_ID)
            device.pressBack()
        }
    }

    private fun show(notifier: ServerAlertNotifier, domain: String, kind: String, text: String) {
        notifier.show(listOf(ServerAlert(45, domain, kind, Instant.parse("2026-12-01T00:00:00Z"), null)), sound = true)
        assertNotNull("通知に「$text」が出ない", device.wait(Until.findObject(By.textContains(text)), TIMEOUT_MS))
        Thread.sleep(HOLD_MS)
    }

    private companion object {
        const val TIMEOUT_MS = 20_000L
        const val HOLD_MS = 2_500L
    }
}
