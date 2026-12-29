// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Build

/**
 * 止める時間の境目（止まる・再開する時刻）に起こす（issue #612）。眠っている端末でも起きる。
 * 正確な時刻の権限は使わない —— 遅れても、60 秒の取得の刻みが同じ控えを見て止まり・再開する。
 */
class PauseEdge(private val context: Context) {
    private var receiver: BroadcastReceiver? = null

    fun schedule(atMs: Long?) {
        val alarms = context.getSystemService(AlarmManager::class.java)
        if (atMs == null) {
            alarms.cancel(intent())
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, atMs, intent())
        }
    }

    /** 境目が来たら、[run] の糸で [task] を回す。回し終えるまで端末を眠らせない。 */
    fun watch(run: (() -> Unit) -> Unit, task: () -> Unit) {
        val made = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                val pending = goAsync()
                run {
                    try {
                        task()
                    } finally {
                        pending?.finish()
                    }
                }
            }
        }
        val filter = IntentFilter(ACTION)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.registerReceiver(made, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            context.registerReceiver(made, filter)
        }
        receiver = made
    }

    fun close() {
        receiver?.let { runCatching { context.unregisterReceiver(it) } }
        receiver = null
    }

    private fun intent(): PendingIntent = PendingIntent.getBroadcast(
        context,
        0,
        Intent(ACTION).setPackage(context.packageName),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    companion object {
        const val ACTION = "dev.ashiato.collector.ACTION_PAUSE_EDGE"
    }
}
