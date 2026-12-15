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
import java.util.concurrent.Executors

/**
 * 録画専用。CH30 の自宅への保存の通知（空きのレベルと、1 GiB を超えて送れない動画）を、端末の通知欄で撮る。
 *
 * 録画用 APK の loopback は携帯から届かない（ST56 と同じ事情）ので、`GET /media/storage` の答えだけを
 * [StorageQuery] で差し替え、決め方（[StorageNotice] / [UnsavedVideoNotice]）・通知（[StorageNotifier]）・
 * 直列にする executor は本物を通す。流れ: 空きが減った → バックアップが止まった → 受け取りを断っている
 * → 送れない大きい動画が 2 本 → 空きが戻り動画も無くなると両方の通知が消える。
 * 決め方の細部（音を鳴らす条件・届かない間は変えない）は Ch30StorageNoticeTest・Ch30UnsavedVideoNoticeTest が見る。
 */
@RunWith(AndroidJUnit4::class)
class Ch30RecordingTest {
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private val context: Context get() = ApplicationProvider.getApplicationContext()
    private val device: UiDevice get() = UiDevice.getInstance(instrumentation)

    @Volatile
    private var answer: String = reply("ok", 0)

    @Test
    fun storageNoticesForRecording() {
        assumeTrue("録画のときだけ走る（-e recording 1）", InstrumentationRegistry.getArguments().getString("recording") == "1")
        instrumentation.uiAutomation.grantRuntimePermission(context.packageName, Manifest.permission.POST_NOTIFICATIONS)
        context.getSharedPreferences(StorageNotice.PREFS, Context.MODE_PRIVATE).edit().clear().commit()
        context.getSharedPreferences(UnsavedVideoNotice.PREFS, Context.MODE_PRIVATE).edit().clear().commit()
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.cancel(StorageNotifier.STORAGE_NOTIFICATION_ID)
        manager.cancel(StorageNotifier.UNSAVED_VIDEO_NOTIFICATION_ID)

        val executor = Executors.newSingleThreadExecutor()
        val poller = StoragePoller(
            query = StorageQuery { Outcome.Responded(200, answer) },
            storageNotice = StorageNotice(context.getSharedPreferences(StorageNotice.PREFS, Context.MODE_PRIVATE)),
            unsavedNotice = UnsavedVideoNotice(
                context.getSharedPreferences(UnsavedVideoNotice.PREFS, Context.MODE_PRIVATE),
            ),
            notifier = StorageNotifier(context),
            executor = executor,
        )
        try {
            device.openNotification()
            hold()
            show(poller, reply("soon", 0), "自宅の保存の空きが減っています")
            assertNotNull(
                "空きと残り日数が本文に出ない",
                device.wait(Until.findObject(By.textContains("いちばん近い下限まで残り 20 日")), TIMEOUT_MS),
            )
            hold()
            show(poller, reply("backup_stopped", 0), "自宅のバックアップが空き不足で止まっています")
            show(poller, reply("refusing", 0), "写真と動画の原本を受け取れていません")
            show(poller, reply("refusing", 2), "自宅に保存されていない動画が 2 本あります")
            assertNotNull(
                "送れない動画の本文が出ない",
                device.wait(Until.findObject(By.textContains("PC へ写すまで携帯から消さないでください")), TIMEOUT_MS),
            )
            hold(LONG_HOLD_MS)

            answer = reply("ok", 0)
            poller.poll()
            assertTrue(
                "空きが戻っても空きの通知が消えない",
                device.wait(Until.gone(By.textContains("原本を受け取れていません")), TIMEOUT_MS),
            )
            assertTrue(
                "送れない動画が無くなっても通知が消えない",
                device.wait(Until.gone(By.textContains("自宅に保存されていない動画")), TIMEOUT_MS),
            )
            hold(LONG_HOLD_MS)
        } finally {
            poller.shutdown()
            device.pressBack()
        }
    }

    private fun show(poller: StoragePoller, body: String, text: String) {
        answer = body
        poller.poll()
        assertNotNull("通知に「$text」が出ない", device.wait(Until.findObject(By.textContains(text)), TIMEOUT_MS))
        hold()
    }

    private fun hold(ms: Long = HOLD_MS) = Thread.sleep(ms)

    private companion object {
        const val TIMEOUT_MS = 20_000L
        const val HOLD_MS = 2_500L
        const val LONG_HOLD_MS = 5_000L

        fun reply(level: String, tooLarge: Int): String =
            """{"level":"$level","drives":[{"name":"D:","roles":["original"],"free_bytes":13207024435,""" +
                """"lines":[{"kind":"original","bytes":1,"days_left":20}]}],""" +
                """"too_large_videos":{"count":$tooLarge,"items":[]}}"""
    }
}
