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
 * 「最後に届いた時」を `AgeClock` の経過で持つ小さなファイル（CH33 / D5（仮））。再起動をまたぐ。
 * 書くのは記録の送信が 1 件以上を受理され、未送信から取り除いたときだけ（生存信号・破棄の報告・原本は数えない）。
 * 書けなくても落とさない —— 古い値のままなら「届いていない」側に倒れるだけで、記録は失われない。
 */
class DeliveryMark(private val file: File, private val log: (String) -> Unit = {}) {
    fun record(ageMs: Long) {
        try {
            file.parentFile?.mkdirs()
            val tmp = File(file.parentFile, "${file.name}.tmp")
            tmp.writeText(ageMs.toString())
            if (!tmp.renameTo(file)) throw IOException("rename")
        } catch (e: IOException) {
            log(Telemetry.line("delivery_mark_save_failed", source = null, error = e.javaClass.simpleName))
        }
    }

    /** 一度も届いていない（ファイルが無い・読めない）ときは null */
    fun read(): Long? = runCatching { if (file.exists()) file.readText().trim().toLong() else null }.getOrNull()
}

/**
 * 原因を名指す知らせが出ている状態を読む口（CH33 / D8（仮））。どれかが続いている間は
 * 「サーバに届いていません」「サーバが受け取らない記録」を出さない（出ていれば消す）。
 * 送り先の変更の保留は名指す知らせが無いので入れない。
 */
data class NamedCauses(
    /** ST50: S-01 の更新を待っている */
    val contractWaiting: () -> Boolean = { false },
    /** ST56: 401 が 1 時間続き「サーバに断られています」を出す状態 */
    val refused: () -> Boolean = { false },
    /** ST56: 設定から 24 時間、一度も答えが無い（「送り先に届きません」） */
    val neverResponded: () -> Boolean = { false },
) {
    fun any(): Boolean = contractWaiting() || refused() || neverResponded()
}

/**
 * サーバに届いていないことを、1 日を過ぎたら毎日知らせる（CH33 / D5（仮）・D7（仮）・D8（仮）。FR-9 (3) の置き換え）。
 *
 * - 届いていない時間 = いまの経過 −（最後に届いた時と、最も古い未送信を積んだ時の遅い方）。**どちらも `AgeClock` の経過**なので、
 *   壁時計が飛んでも鳴らない・黙らない。24 時間（`RetentionPolicy.unreachableMs`）以上で「サーバに届いていません（N 日・未送信 M 件）」
 * - そうでなくても、S-01 が 1 件ごとの結果で受理しないまま 24 時間以上たった記録があれば「サーバが受け取らない記録が N 件あります」
 *   （数えるのは [rejected] ＝ `Sender.rejectedCount`。まだ一度も送っていない記録は数えない）
 * - 出してよいのは**地方時**の 8 時以上 21 時未満。1 日 1 回（前に出した地方時の日付と違う契機で出す）。出した日付はファイルに持つ
 * - [causes] のどれかが続いている間は出さず、出ていれば消す。届けば（または未送信が無くなれば）消す
 * - 通知の許可が無い・チャネルが切られているときは出したことにしない（日付を書かない）
 *
 * 常駐の通知の「未送信 N 日」は [RetentionNotifier] のまま。
 */
class UndeliveredNotifier(
    private val context: Context,
    private val records: Outbox<*>,
    private val age: () -> Long,
    private val delivery: DeliveryMark,
    /** 出した地方時の日付を持つファイル */
    private val notifiedOn: File,
    /** 受理されないまま積んでから [olderThanMs] 以上たった記録の件数（`Sender.rejectedCount`） */
    private val rejected: (olderThanMs: Long) -> Int,
    private val causes: NamedCauses = NamedCauses(),
    /** 端末の地方時（試験が差し替える） */
    private val localNow: () -> LocalDateTime = { LocalDateTime.now() },
    private val policy: () -> RetentionPolicy = { RetentionPolicy.current },
    private val log: (String) -> Unit = {},
) {
    private val manager: NotificationManager get() = context.getSystemService(NotificationManager::class.java)

    /** 前の契機で出せなかったか（出せない間は契機ごとにログを出さない） */
    private var skipping = false

    /** 送信の契機ごとに 1 回呼ぶ。 */
    @Synchronized
    fun update() {
        val p = policy()
        val oldest = records.oldest()
        if (oldest == null || causes.any()) return clear()
        val nowAge = age()
        val since = maxOf(delivery.read() ?: Long.MIN_VALUE, oldest.enqAgeMs)
        val undeliveredMs = nowAge - since
        val rejectedCount = if (undeliveredMs >= p.unreachableMs) 0 else rejected(p.unreachableMs)
        if (undeliveredMs < p.unreachableMs && rejectedCount <= 0) return clear()

        val local = localNow()
        if (local.hour < p.activeFromHour || local.hour >= p.activeUntilHour) return
        val today = local.toLocalDate()
        if (readNotifiedOn() == today) return
        // 件数を数える（全区切りを読む）のは出す直前の 1 日 1 回だけ
        val text = if (undeliveredMs >= p.unreachableMs) {
            undeliveredText((undeliveredMs / AgeClock.DAY_MS).toInt(), records.size())
        } else {
            rejectedText(rejectedCount)
        }
        if (post(text)) {
            writeNotifiedOn(today)
            log(Telemetry.line("undelivered_notice", source = null))
        }
    }

    /** 知らせる理由が無くなった。出ていれば消し、出した日付も忘れる。 */
    private fun clear() {
        if (notifiedOn.exists()) {
            manager.cancel(NOTIFICATION_ID)
            notifiedOn.delete()
        }
    }

    private fun post(text: String): Boolean {
        if (!UpdateCheck.canPost(context, manager, CHANNEL)) {
            if (!skipping) log(Telemetry.line("undelivered_notice_skipped", source = null))
            skipping = true
            return false
        }
        skipping = false
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, CHANNEL_NAME, NotificationManager.IMPORTANCE_DEFAULT),
        )
        manager.notify(
            NOTIFICATION_ID,
            NotificationCompat.Builder(context, CHANNEL)
                .setContentTitle(TITLE)
                .setContentText(text)
                .setSmallIcon(android.R.drawable.stat_notify_error)
                .setAutoCancel(true)
                .build(),
        )
        return true
    }

    private fun readNotifiedOn(): LocalDate? =
        runCatching { if (notifiedOn.exists()) LocalDate.parse(notifiedOn.readText().trim()) else null }.getOrNull()

    private fun writeNotifiedOn(day: LocalDate) {
        try {
            notifiedOn.parentFile?.mkdirs()
            val tmp = File(notifiedOn.parentFile, "${notifiedOn.name}.tmp")
            tmp.writeText(day.toString())
            if (!tmp.renameTo(notifiedOn)) throw IOException("rename")
        } catch (e: IOException) {
            log(Telemetry.line("undelivered_notice_mark_failed", source = null, error = e.javaClass.simpleName))
        }
    }

    companion object {
        /** 音の鳴る通知チャネル（`IMPORTANCE_DEFAULT`）。空きの知らせ・捨てた知らせも同じチャネルに出す（D6（仮）） */
        const val CHANNEL = "undelivered"
        const val CHANNEL_NAME = "サーバに届いていない記録"

        /** 「届いていません」と「受け取らない記録」は同時に出ないので同じ番号（置き換えで欄には 1 通） */
        const val NOTIFICATION_ID = 2
        const val TITLE = "あしあと。"

        fun undeliveredText(days: Int, count: Int): String = "サーバに届いていません（$days 日・未送信 $count 件）"

        fun rejectedText(count: Int): String = "サーバが受け取らない記録が $count 件あります"
    }
}
