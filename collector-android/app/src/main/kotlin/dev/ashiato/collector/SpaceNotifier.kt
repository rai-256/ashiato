// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import androidx.core.app.NotificationCompat
import java.io.File
import java.io.IOException
import java.time.LocalDate

/** 空きの知らせと捨てた知らせの状態を持つファイル（CH33 / D9（仮））。 */
class SpaceNoticeFiles(
    /** 空きの知らせを出したことを持つファイル */
    val nearMark: File,
    /** 捨てた知らせの状態（日付・合計・出したか・音を鳴らしたか）を持つファイル */
    val dropState: File,
)

/**
 * 端末の空きの知らせと、空きが足りずに捨てた件数の知らせ（CH33 / D9（仮）。時間帯は D7（仮））。
 *
 * - **空きの知らせ**: 空きが下限の [RetentionPolicy.nearFactor] 倍を下回り、未送信の記録があるとき 1 回出す。
 *   出したことを [SpaceNoticeFiles.nearMark] に残し、空きが戻ったら消す（また近づけば再び出る）。空きは [StorageSpace] の
 *   2 つの読み方の大きい方（`Retention` と同じ）
 * - **捨てた知らせ**: [dropped] で渡された件数を、地方時の 1 日ごとに合計して同じ通知を置き換える。
 *   音はその日の最初の 1 回だけ。2 回目からは音を出さない形（`setSilent`）で出す —— `setOnlyAlertOnce` だけでは、本人が閉じた後の
 *   出し直しが新しい通知として鳴る（review/code.md R5）。出すのは時間帯の中だけで、時間外に捨てた分は
 *   [SpaceNoticeFiles.dropState] に残して次の契機（朝）に出す。日が替わっても出せていない分は新しい日へ繰り越す
 * - 状態のファイルを書けなかったときはメモリにも持つ（空きが少ないときは書き込みが落ちやすい。契機ごとに鳴らない。review/code.md R16）
 * - どちらも通知の許可が無い・チャネルが切られているときは出したことにしない（許可が戻れば出る）
 * - ログに空き容量の値を出さない（種別だけ）
 */
class SpaceNotifier(
    private val context: Context,
    private val records: Outbox<*>,
    private val space: StorageSpace,
    private val files: SpaceNoticeFiles,
    private val clock: NoticeClock = NoticeClock(),
    private val log: (String) -> Unit = {},
) {
    private val manager: NotificationManager get() = context.getSystemService(NotificationManager::class.java)
    private var skipping = false

    /** このプロセスで空きの知らせを出したか（印のファイルを書けなかったときの控え。R16） */
    private var nearPosted = false

    /** このプロセスで書いた捨てた知らせの状態（ファイルを書けなかったときの控え。R16） */
    private var dropMemo: Dropped? = null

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
        val today = clock.localNow().toLocalDate()
        val old = currentDropped()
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

    private fun checkNear() {
        val p = clock.policy()
        val reading = runCatching { space.read() }.getOrDefault(SpaceReading(null, null, null))
        val free = reading.freeBytes ?: return
        val total = reading.totalBytes ?: return
        val near = free < p.lowSpaceFloorBytes(total) * p.nearFactor
        if (!near) {
            nearPosted = false
            if (files.nearMark.exists()) files.nearMark.delete()
        } else if (shouldPostNear(p) && post(NEAR_NOTIFICATION_ID, NEAR_TEXT, quiet = false)) {
            nearPosted = true
            writeText(files.nearMark, clock.localNow().toLocalDate().toString(), "space_notice_mark_failed")
            log(Telemetry.line("space_notice", source = null))
        }
    }

    /** 空きの知らせをまだ出しておらず、未送信の記録があり、時間帯の中か */
    private fun shouldPostNear(p: RetentionPolicy): Boolean {
        val posted = nearPosted || files.nearMark.exists()
        return !posted && records.oldest() != null && clock.inWindow(clock.localNow(), p)
    }

    private fun postDropped() {
        val state = currentDropped() ?: return
        if (state.posted || !clock.inWindow(clock.localNow())) return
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
                // 閉じた後の出し直しは新しい通知になるので、旗だけでは鳴る。その日 2 回目からは音を出さない（R5）
                .setSilent(quiet)
                .build(),
        )
        return true
    }

    /** このプロセスで書いた状態があればそれを、無ければファイルを読む（立て直しの後はファイル）。 */
    private fun currentDropped(): Dropped? = dropMemo ?: readDropped()

    private fun readDropped(): Dropped? = runCatching {
        if (!files.dropState.exists()) return@runCatching null
        val fields = files.dropState.readText().trim().split(",")
        require(fields.size == DROP_STATE_FIELDS)
        val (day, total, posted) = fields
        Dropped(LocalDate.parse(day), total.toInt(), posted == "1", fields.last() == "1")
    }.getOrNull()

    private fun writeDropped(d: Dropped) {
        dropMemo = d
        writeText(
            files.dropState,
            "${d.day},${d.total},${if (d.posted) 1 else 0},${if (d.alerted) 1 else 0}",
            "dropped_notice_state_failed",
        )
    }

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

        /** 捨てた知らせの状態の欄の数（日付・合計・出したか・音を鳴らしたか） */
        private const val DROP_STATE_FIELDS = 4

        fun droppedText(count: Int): String = "空きが足りないため、サーバに届いていない記録を $count 件捨てました"
    }
}
