// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import java.time.ZoneId
import java.time.format.DateTimeFormatter

class ServerAlertNotifier(private val context: Context, private val log: (String) -> Unit = {}) {
    private val manager get() = context.getSystemService(NotificationManager::class.java)

    fun show(alerts: List<ServerAlert>, sound: Boolean): Boolean {
        if (!canPost()) {
            log(Telemetry.line("server_alert_notice_skipped", source = null))
            return false
        }
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, "バックアップ", NotificationManager.IMPORTANCE_DEFAULT),
        )
        val intent = context.packageManager.getLaunchIntentForPackage(context.packageName)
        val pending = intent?.let {
            PendingIntent.getActivity(
                context,
                0,
                it,
                PendingIntent.FLAG_UPDATE_CURRENT or immutableFlag(),
            )
        }
        val mostSevere = alerts.maxBy { ServerAlertKind.parse(it.kind)?.weight ?: 0 }
        val body = bodyOf(alerts, mostSevere)
        val builder = NotificationCompat.Builder(context, CHANNEL)
            .setContentTitle(title(mostSevere))
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setSmallIcon(android.R.drawable.stat_notify_error)
            .setSilent(!sound)
        if (pending != null) builder.setContentIntent(pending).setAutoCancel(true)
        manager.notify(NOTIFICATION_ID, builder.build())
        return true
    }

    /** まだ出ているときだけ、音なしで差し替える。出し直すと、本人が払った通知が戻る。 */
    fun update(alerts: List<ServerAlert>): Boolean =
        manager.activeNotifications.none { it.id == NOTIFICATION_ID } || show(alerts, sound = false)

    fun dismiss() = manager.cancel(NOTIFICATION_ID)

    private fun canPost(): Boolean {
        val permitted = Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        val channelOn = manager.getNotificationChannel(CHANNEL)?.importance != NotificationManager.IMPORTANCE_NONE
        return permitted && manager.areNotificationsEnabled() && channelOn
    }

    companion object {
        const val CHANNEL = "backup"

        /** SpaceNotifier.NEAR_NOTIFICATION_ID (16) と重ならない専用の番号。 */
        const val NOTIFICATION_ID = 18
        const val TITLE_STALE = "バックアップが取れていません"
        const val TITLE_CHOSEN_UNAVAILABLE = "選んだ置き場にバックアップが届いていません"
        const val TITLE_UNREADABLE = "バックアップの状態を読めません"
        private val FORMAT = DateTimeFormatter.ofPattern("M/d HH:mm")

        /** 原本の確かめ（#611）の本文。 */
        private fun originalsBody(alert: ServerAlert, zone: ZoneId) = when (alert.kind) {
            ServerAlertKind.ORIGINALS_MISMATCH.wire ->
                "自宅の原本に食い違いがあります。画面の稼働状況の「原本の確かめ」に一覧があります"
            ServerAlertKind.ORIGINALS_UNREADABLE.wire ->
                "写真と動画の原本の置き場のドライブが、PC につながっているか確かめてください"
            else -> alert.lastSuccessAt?.let {
                "写真と動画の原本を最後に確かめ終えたのは ${FORMAT.withZone(zone).format(it)} です"
            } ?: "写真と動画の原本を、まだ一度も確かめ終えていません"
        }

        /** 試す時期の知らせの、まだ戻せていない訳。知らない訳は「まだ一度も」に倒す。 */
        private fun untriedText(alert: ServerAlert) = when (alert.trialStanding) {
            "failed" -> "まだ戻せていません"
            "replaced" -> "保管先か鍵を替えてから、まだ試していません"
            else -> "まだ一度も試していません"
        }

        fun title(alert: ServerAlert) = when (ServerAlertKind.parse(alert.kind)) {
            ServerAlertKind.ORIGINALS_MISMATCH -> "写真か動画の原本が見つからないか、変わっています"
            ServerAlertKind.ORIGINALS_UNREADABLE -> "写真と動画の原本の置き場を読めません"
            ServerAlertKind.ORIGINALS_CHECK_STALE -> "原本が残っているかを確かめられていません"
            ServerAlertKind.STALE -> TITLE_STALE
            ServerAlertKind.CHOSEN_UNAVAILABLE -> TITLE_CHOSEN_UNAVAILABLE
            ServerAlertKind.BACKUP_OFF_LONG -> "拠点内のバックアップを切っています"
            ServerAlertKind.OFFSITE_OFF_LONG -> "拠点外へのバックアップを切っています"
            ServerAlertKind.RESTORE_TRIAL_DUE -> "バックアップから戻せるか、試す時期です"
            ServerAlertKind.UNREADABLE, null -> TITLE_UNREADABLE
        }

        /** 通知の本文。試す時期の知らせは、ほかの題の下に並ぶと何の事か分からないので題を添える。 */
        fun bodyOf(alerts: List<ServerAlert>, titled: ServerAlert): String = alerts.joinToString("\n") {
            val untitled = it != titled && it.kind == ServerAlertKind.RESTORE_TRIAL_DUE.wire
            if (untitled) "${title(it)}（${body(it)}）" else body(it)
        }

        /** 日時は端末の時刻帯の `M/D HH:mm`（spec。`zone` は試験が固定する）。 */
        fun body(
            alert: ServerAlert,
            zone: ZoneId = ZoneId.systemDefault(),
        ): String = when (ServerAlertKind.parse(alert.kind)) {
            ServerAlertKind.ORIGINALS_MISMATCH,
            ServerAlertKind.ORIGINALS_UNREADABLE,
            ServerAlertKind.ORIGINALS_CHECK_STALE,
            -> originalsBody(alert, zone)
            ServerAlertKind.UNREADABLE, null -> "サーバのバックアップの設定か状態の記録を確かめてください"
            ServerAlertKind.BACKUP_OFF_LONG ->
                "${FORMAT.withZone(zone).format(alert.since)} から取っていません。設定のバックアップで入れ直せます"
            ServerAlertKind.OFFSITE_OFF_LONG ->
                "${FORMAT.withZone(zone).format(alert.since)} から送っていません。設定のバックアップで入れ直せます"
            ServerAlertKind.RESTORE_TRIAL_DUE -> alert.lastSuccessAt?.let {
                "前に戻せたのは ${FORMAT.withZone(zone).format(it)} です。設定のバックアップから試せます"
            } ?: "${untriedText(alert)}。設定のバックアップから試せます"
            ServerAlertKind.STALE -> alert.lastSuccessAt?.let {
                "最後に取れたのは ${FORMAT.withZone(zone).format(it)} です"
            }
                ?: "まだ一度も取れていません"
            ServerAlertKind.CHOSEN_UNAVAILABLE -> alert.lastSuccessAt?.let {
                "選んだ置き場に最後に取れたのは ${FORMAT.withZone(zone).format(it)} です。" +
                    "いまは既定の置き場にだけ取っています"
            } ?: "選んだ置き場にはまだ一度も取れていません。いまは既定の置き場にだけ取っています"
        }

        private fun immutableFlag() =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) PendingIntent.FLAG_IMMUTABLE else 0
    }
}
