// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import androidx.core.app.NotificationCompat
import java.io.File
import java.io.IOException
import java.time.LocalDate
import java.time.LocalDateTime

/**
 * 端末の空きの知らせと、空きが足りずに捨てた件数の知らせ（CH33 / D9（仮）。時間帯は D7（仮））。
 *
 * - **空きの知らせ**: 空きが下限の [RetentionPolicy.nearFactor] 倍を下回り、未送信の記録があるとき 1 回出す。
 *   出したことを [nearMark] に残し、空きが戻ったら消す（また近づけば再び出る）。空きは [StorageSpace] の
 *   2 つの読み方の大きい方（`Retention` と同じ）
 * - **捨てた知らせ**: [dropped] で渡された件数を、地方時の 1 日ごとに合計して同じ通知を置き換える。
 *   音はその日の最初の 1 回だけ（2 回目からは `setOnlyAlertOnce`）。出すのは時間帯の中だけで、時間外に捨てた分は
 *   [dropState] に残して次の契機（朝）に出す。日が替わっても出せていない分は新しい日へ繰り越す
 * - どちらも通知の許可が無い・チャネルが切られているときは出したことにしない（許可が戻れば出る）
 * - ログに空き容量の値を出さない（種別だけ）
 */
class SpaceNotifier(
    private val context: Context,
    private val records: Outbox<*>,
    private val space: StorageSpace,
    /** 空きの知らせを出したことを持つファイル */
    private val nearMark: File,
    /** 捨てた知らせの状態（日付・合計・出したか・音を鳴らしたか）を持つファイル */
    private val dropState: File,
    /** 端末の地方時（試験が差し替える） */
    private val localNow: () -> LocalDateTime = { LocalDateTime.now() },
    private val policy: () -> RetentionPolicy = { RetentionPolicy.current },
    private val log: (String) -> Unit = {},
) {
    private val manager: NotificationManager get() = context.getSystemService(NotificationManager::class.java)
    private var skipping = false

    /** 捨てた日の合計。`posted` は合計を出し終えたか、`alerted` はその日に音を鳴らしたか */
    private data class Dropped(val day: LocalDate, val total: Int, val posted: Boolean, val alerted: Boolean)

    /** 契機ごとに 1 回呼ぶ。空きを見て、出せていない捨てた知らせがあれば出す。 */
    @Synchronized
    fun update() {
        checkNear()
        postDropped()
    }

    /** `Retention.enforce` が [count] 件を捨てた（置き場から消えた後）。 */
    @Synchronized
    fun dropped(count: Int) {
        if (count <= 0) return
        val today = localNow().toLocalDate()
        val old = readDropped()
        val next = when {
            old == null -> Dropped(today, count, posted = false, alerted = false)
            old.day == today -> old.copy(total = old.total + count, posted = false)
            // 昨日以前の分を出せていなければ、今日の合計へ繰り越す（件数を失わない）
            !old.posted -> Dropped(today, old.total + count, posted = false, alerted = false)
            else -> Dropped(today, count, posted = false, alerted = false)
        }
        writeDropped(next)
        postDropped()
    }

    private fun inWindow(local: LocalDateTime, p: RetentionPolicy) =
        local.hour >= p.activeFromHour && local.hour < p.activeUntilHour

    private fun checkNear() {
        val p = policy()
        val reading = runCatching { space.read() }.getOrDefault(SpaceReading(null, null, null))
        val free = reading.freeBytes
        val total = reading.totalBytes
        if (free == null || total == null) return
        if (free >= p.lowSpaceFloorBytes(total) * p.nearFactor) {
            if (nearMark.exists()) nearMark.delete()
            return
        }
        if (records.oldest() == null || nearMark.exists()) return
        if (!inWindow(localNow(), p)) return
        if (post(NEAR_NOTIFICATION_ID, NEAR_TEXT, quiet = false)) {
            writeText(nearMark, localNow().toLocalDate().toString(), "space_notice_mark_failed")
            log(Telemetry.line("space_notice", source = null))
        }
    }

    private fun postDropped() {
        val state = readDropped() ?: return
        if (state.posted || !inWindow(localNow(), policy())) return
        if (post(DROPPED_NOTIFICATION_ID, droppedText(state.total), quiet = state.alerted)) {
            writeDropped(state.copy(posted = true, alerted = true))
            log(Telemetry.line("dropped_notice", source = null, count = state.total))
        }
    }

    private fun post(id: Int, text: String, quiet: Boolean): Boolean {
        if (!UpdateCheck.canPost(context, manager, UndeliveredNotifier.CHANNEL)) {
            if (!skipping) log(Telemetry.line("space_notice_skipped", source = null))
            skipping = true
            return false
        }
        skipping = false
        manager.createNotificationChannel(
            NotificationChannel(
                UndeliveredNotifier.CHANNEL,
                UndeliveredNotifier.CHANNEL_NAME,
                NotificationManager.IMPORTANCE_DEFAULT,
            ),
        )
        manager.notify(
            id,
            NotificationCompat.Builder(context, UndeliveredNotifier.CHANNEL)
                .setContentTitle(UndeliveredNotifier.TITLE)
                .setContentText(text)
                .setSmallIcon(android.R.drawable.stat_notify_error)
                .setAutoCancel(true)
                .setOnlyAlertOnce(quiet)
                .build(),
        )
        return true
    }

    private fun readDropped(): Dropped? = runCatching {
        if (!dropState.exists()) return@runCatching null
        val f = dropState.readText().trim().split(",")
        Dropped(LocalDate.parse(f[0]), f[1].toInt(), f[2] == "1", f[3] == "1")
    }.getOrNull()

    private fun writeDropped(d: Dropped) = writeText(
        dropState,
        "${d.day},${d.total},${if (d.posted) 1 else 0},${if (d.alerted) 1 else 0}",
        "dropped_notice_state_failed",
    )

    private fun writeText(file: File, text: String, failKind: String) {
        try {
            file.parentFile?.mkdirs()
            val tmp = File(file.parentFile, "${file.name}.tmp")
            tmp.writeText(text)
            if (!tmp.renameTo(file)) throw IOException("rename")
        } catch (e: IOException) {
            log(Telemetry.line(failKind, source = null, error = e.javaClass.simpleName))
        }
    }

    companion object {
        /** 空きの知らせ・捨てた知らせの通知の番号（同じ通知チャネル `undelivered`。D6（仮）） */
        const val NEAR_NOTIFICATION_ID = 16
        const val DROPPED_NOTIFICATION_ID = 17
        const val NEAR_TEXT = "端末の空きが少なくなっています"

        fun droppedText(count: Int): String = "空きが足りないため、サーバに届いていない記録を $count 件捨てました"
    }
}
