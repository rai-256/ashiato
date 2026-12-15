// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import java.util.Locale

/**
 * 自宅への保存の通知を端末に出す（CH30 / design D9（仮）・D16）。
 *
 * 空きの通知と、送れない大きい動画の通知を、同じ専用チャネル `storage` に**別の id** で出す
 * （片方を消してももう片方は残る）。音を鳴らさない差し替えは `setSilent(true)`。押しても画面を開かない。
 * **記録の値は載せない** —— 空きの本文はレベルの決まった文言・空き（GB）・残り日数だけ、
 * 動画の本文は決まった文言と件数だけ。
 */
class StorageNotifier(private val context: Context, private val log: (String) -> Unit = {}) {
    private val manager: NotificationManager get() = context.getSystemService(NotificationManager::class.java)

    /** 出せたら true。出せないとき（権限・通知・チャネルが切られている）は出さずに false（呼び側は覚えを進めない） */
    fun showStorage(reading: StorageReading, sound: Boolean): Boolean =
        post(STORAGE_NOTIFICATION_ID, title(reading.level), body(reading), sound, "storage_notice_skipped")

    fun dismissStorage() = manager.cancel(STORAGE_NOTIFICATION_ID)

    fun showUnsavedVideos(count: Int, sound: Boolean): Boolean =
        post(UNSAVED_VIDEO_NOTIFICATION_ID, unsavedTitle(count), UNSAVED_BODY, sound, "unsaved_video_notice_skipped")

    fun dismissUnsavedVideos() = manager.cancel(UNSAVED_VIDEO_NOTIFICATION_ID)

    private fun post(id: Int, title: String, text: String, sound: Boolean, skipped: String): Boolean {
        if (!canPost()) {
            log(Telemetry.line(skipped, source = null))
            return false
        }
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, "自宅への保存", NotificationManager.IMPORTANCE_DEFAULT),
        )
        val notification = NotificationCompat.Builder(context, CHANNEL)
            .setContentTitle(title)
            .setContentText(text)
            .setSmallIcon(android.R.drawable.stat_notify_error)
            .setSilent(!sound)
            .build()
        manager.notify(id, notification)
        return true
    }

    private fun canPost(): Boolean {
        val permitted = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        val channelOn = manager.getNotificationChannel(CHANNEL)?.importance != NotificationManager.IMPORTANCE_NONE
        return permitted && manager.areNotificationsEnabled() && channelOn
    }

    companion object {
        const val CHANNEL = "storage"

        /** 既存の 1〜13・1701 と重ならない */
        const val STORAGE_NOTIFICATION_ID = 14
        const val UNSAVED_VIDEO_NOTIFICATION_ID = 15

        const val UNSAVED_BODY =
            "1 GiB を超えて送れませんでした。PC へ写すまで携帯から消さないでください。一覧は稼働状況の画面にあります"

        fun unsavedTitle(count: Int) = "自宅に保存されていない動画が $count 本あります"

        fun title(level: StorageLevel): String = when (level) {
            StorageLevel.OK, StorageLevel.SOON -> "自宅の保存の空きが減っています"
            StorageLevel.BACKUP_STOPPED -> "自宅のバックアップが空き不足で止まっています"
            StorageLevel.REFUSING -> "自宅の保存の空きが無く、写真と動画の原本を受け取れていません（携帯に残っています）"
        }

        /** `空き 12.3 GB・いちばん近い下限まで残り 20 日`（読めない値は載せない） */
        fun body(reading: StorageReading): String {
            val parts = listOfNotNull(
                reading.freeBytes?.let { String.format(Locale.ROOT, "空き %.1f GB", it / BYTES_PER_GB) },
                reading.daysLeft?.let { "いちばん近い下限まで残り $it 日" },
            )
            return parts.joinToString("・")
        }

        /** 1024 の 3 乗（画面の `gbLabel` とサーバと同じ。Windows の表示と同じ「GB」。code.md R23） */
        private const val BYTES_PER_GB = 1_073_741_824.0
    }
}
