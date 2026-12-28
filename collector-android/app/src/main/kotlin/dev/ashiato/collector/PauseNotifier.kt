// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import kotlin.math.abs

/** 止める操作が効かなかった・端末の時計がずれている、を通知で知らせる（issue #612）。押すと止める画面を開く。 */
class PauseNotifier(private val context: Context, private val log: (String) -> Unit = {}) : PauseNotices {
    private val manager: NotificationManager get() = context.getSystemService(NotificationManager::class.java)
    private val prefs get() = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    override fun refused(ops: List<PauseOp>) {
        if (ops.isEmpty()) return
        val lines = ops.map {
            val names = PauseText.names(it.kinds)
            when (it.action) {
                PauseAction.START -> "止まっていません: $names"
                PauseAction.EXTEND -> "延びていません: $names"
                PauseAction.RESUME -> "再開していません: $names"
            }
        }
        show(REFUSED_ID, "収集を止める操作が受け付けられませんでした", lines.distinct().joinToString("\n") + "\n今の状態を確かめて、もう一度操作してください。")
    }

    override fun clockHeld() = show(
        REFUSED_ID,
        "時計がずれていて、止める操作を伝えられません",
        "この携帯の収集は、操作のとおりに止まっています。PC の収集は止まっていません。携帯の時計を直すと伝わります。",
    )

    override fun lost() = show(
        REFUSED_ID,
        "止める時間の控えを読めませんでした",
        "止めたつもりの収集が動いているかもしれません。今の状態を確かめてください。",
    )

    /** ずれている間は 1 日に 1 回。合ったら消す */
    override fun clockOff(skewMs: Long?) {
        if (skewMs == null) {
            if (prefs.contains(CLOCK_NOTIFIED_AT)) {
                manager.cancel(CLOCK_ID)
                prefs.edit().remove(CLOCK_NOTIFIED_AT).apply()
            }
            return
        }
        val now = android.os.SystemClock.elapsedRealtime()
        val last = prefs.getLong(CLOCK_NOTIFIED_AT, Long.MIN_VALUE)
        // 壁時計がずれているので、起動からの経過で数える（再起動したら出し直す）
        if (last != Long.MIN_VALUE && now >= last && now - last < CLOCK_REPEAT_MS) return
        prefs.edit().putLong(CLOCK_NOTIFIED_AT, now).apply()
        val way = if (skewMs > 0) "遅れて" else "進んで"
        show(CLOCK_ID, "携帯の時計がずれています", "約 ${abs(skewMs) / MINUTE_MS} 分${way}います。収集を止める時間も、その分ずれます。")
    }

    override fun serverOld(old: Boolean) {
        if (prefs.getBoolean(SERVER_OLD, false) != old) prefs.edit().putBoolean(SERVER_OLD, old).apply()
    }

    private fun show(id: Int, title: String, text: String) {
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, "収集を止める", NotificationManager.IMPORTANCE_DEFAULT),
        )
        val open = PendingIntent.getActivity(
            context,
            id,
            Intent(context, PauseActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val notification = NotificationCompat.Builder(context, CHANNEL)
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(NotificationCompat.BigTextStyle().bigText(text))
            .setSmallIcon(android.R.drawable.stat_notify_error)
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
        runCatching { manager.notify(id, notification) }.onFailure {
            log(Telemetry.line("pause_notice_failed", source = null, error = it.javaClass.simpleName))
        }
    }

    companion object {
        const val CHANNEL = "pause"
        const val PREFS = "pause"

        // 14〜18 は自宅への保存・空き・サーバの異常の知らせ（同じ番号だと、片方がもう片方を消す）
        const val REFUSED_ID = 19
        const val CLOCK_ID = 20
        private const val CLOCK_NOTIFIED_AT = "clock_notified_at"
        private const val SERVER_OLD = "server_old"
        private const val MINUTE_MS = 60_000L
        private const val CLOCK_REPEAT_MS = 24 * 60 * MINUTE_MS

        /** S-01 が止める時間の口を持たず、更新を待っているか（画面の行） */
        fun serverOld(context: Context): Boolean =
            context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(SERVER_OLD, false)
    }
}
