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
    /**
     * ST54: 系統の違うサーバが答え、送らずにいる（「送り先が…のサーバです。送り先を確かめてください」を 24 時間ごとに出す）。
     * 入れないと、同じ原因で 1 日に 2 回鳴る（review/code.md R23）
     */
    val channelMismatch: () -> Boolean = { false },
) {
    fun any(): Boolean = contractWaiting() || refused() || neverResponded() || channelMismatch()
}

/**
 * 知らせを出してよい時間帯と「1 日」を決める地方時と値（CH33 / D7（仮））。試験が差し替える。
 * 届いていない知らせと空きの知らせが共有する。
 */
class NoticeClock(
    /** 端末の地方時 */
    val localNow: () -> LocalDateTime = { LocalDateTime.now() },
    val policy: () -> RetentionPolicy = { RetentionPolicy.current },
) {
    /** 地方時の [local] が、知らせを出してよい時間帯（8 時以上 21 時未満）の中か */
    fun inWindow(local: LocalDateTime, p: RetentionPolicy = policy()): Boolean =
        local.hour >= p.activeFromHour && local.hour < p.activeUntilHour
}

/** 届いていない知らせが読む未送信の状態（CH33 / D5（仮））。 */
class UndeliveredSources(
    val records: Outbox<*>,
    /** `AgeClock.now` */
    val age: () -> Long,
    val delivery: DeliveryMark,
    /** 受理されないまま積んでから `olderThanMs` 以上たった記録の件数（`Sender.rejectedCount`） */
    val rejected: (olderThanMs: Long) -> Int,
    /**
     * 送れない記録の台帳の識別子（CH34 / D10）。送らないと決めた記録なので、最も古い未送信と件数から外す
     * （残すと、届く記録が無いのに「サーバに届いていません」が毎日鳴る。review/code.md R11）
     */
    val held: () -> Set<String> = { emptySet() },
)

/**
 * サーバに届いていないことを、1 日を過ぎたら毎日知らせる（CH33 / D5（仮）・D7（仮）・D8（仮）。FR-9 (3) の置き換え）。
 *
 * - 届いていない時間 = いまの経過 −（最後に届いた時と、最も古い未送信を積んだ時の遅い方）。**どちらも `AgeClock` の経過**なので、
 *   壁時計が飛んでも鳴らない・黙らない。24 時間（`RetentionPolicy.unreachableMs`）以上で「サーバに届いていません（N 日・未送信 M 件）」。
 *   最後に届いた時がいまの経過より後なら（経過のファイルを失って 0 から数え直した）その印は使わない（review/code.md R14）。
 *   最も古い未送信を積んだ経過がいまの経過より後なら、数え直した時（経過 0）に積んだものとして数える（同じ理由。review/code.md R24）
 * - そうでなくても、S-01 が 1 件ごとの結果で受理しないまま 24 時間以上たった記録があれば「サーバが受け取らない記録が N 件あります」
 *   （数えるのは [UndeliveredSources.rejected] ＝ `Sender.rejectedCount`。まだ一度も送っていない記録は数えない）
 * - 送れない記録の台帳の記録は、最も古い未送信にも件数にも数えない（review/code.md R11）
 * - 出してよいのは**地方時**の 8 時以上 21 時未満。1 日 1 回（前に出した地方時の日付と違う契機で出す）。出した日付はファイルに持ち、
 *   書けなかったときはメモリにも持つ（契機ごとに鳴らない。review/code.md R16）
 * - [causes] のどれかが続いている間は出さず、出ていれば消す。届けば（または未送信が無くなれば）消す。
 *   **消しても出した日付は忘れない** —— 同じ日に条件が戻っても 2 回目は鳴らさない（「受け取らない記録」の件数はメモリだけなので、
 *   プロセスの立て直しや読み直しで一時 0 に見える。review/code.md R2・R12）。その日に出した後に**この部品が消した**知らせは、
 *   同じ日に条件が戻れば音を出さない形（`setSilent`）で出し直す（立て直しの直後に消えたまま次の日まで戻らないのを防ぐ。R17）。
 *   消す時に欄に無かった（本人が閉じていた）知らせは出し直さない（R18）
 * - 2 つの知らせは同じ番号で 1 通だけ。欄に出ている知らせの種類（届いていない／受け取らない）といまの種類が違えば、
 *   時間帯に依らず、音を出さない形で同じ番号を置き換える（古い文言を翌日まで残さない。review/code.md R20）
 * - 通知の許可が無い・チャネルが切られているときは出したことにしない（日付を書かない）
 *
 * 常駐の通知の「未送信 N 日」は [RetentionNotifier] のまま。
 */
class UndeliveredNotifier(
    private val context: Context,
    private val sources: UndeliveredSources,
    /** 出した地方時の日付を持つファイル */
    private val notifiedOn: File,
    private val causes: NamedCauses = NamedCauses(),
    private val clock: NoticeClock = NoticeClock(),
    private val log: (String) -> Unit = {},
) {
    private val manager: NotificationManager get() = context.getSystemService(NotificationManager::class.java)

    /** 前の契機で出せなかったか（出せない間は契機ごとにログを出さない） */
    private var skipping = false

    /** このプロセスで出した日付（ファイルに書けなかったときの控え。review/code.md R16） */
    private var postedOn: LocalDate? = null

    /** 出ているかもしれない（起動の直後は分からないので真。消した後は偽） */
    private var maybeShown = true

    /** この部品が知らせを消した（本人が閉じたのとは違う）。同じ日に条件が戻れば音なしで出し直す（review/code.md R17） */
    private var withdrawn = false

    /** 送信の契機ごとに 1 回呼ぶ。 */
    @Synchronized
    fun update() {
        val notice = if (causes.any()) null else noticeText()
        if (notice == null) {
            clear()
            return
        }
        // 本文は出すときに 1 回だけ作る（件数を数えると全区切りを読む）
        val text by lazy { notice.text() }
        val local = clock.localNow()
        val today = local.toLocalDate()
        val postedToday = postedOn == today || readNotifiedOn() == today
        val inWindow = clock.inWindow(local)
        // 欄に出ている種類が変わった（届いた・届かなくなった）。古い文言を残さず、音を出さずに置き換える（R20）。
        // この契機でその日 1 回目の音つきの知らせを出すなら、それが置き換えるので重ねない（R27）
        val alertsNow = inWindow && !postedToday
        if (!alertsNow && kindChanged(notice.kind) && post(text, quiet = true)) {
            log(Telemetry.line("undelivered_notice_replaced", source = null))
        }
        if (!inWindow) return
        if (!postedToday) {
            if (post(text, quiet = false)) {
                postedOn = today
                maybeShown = true
                withdrawn = false
                writeNotifiedOn(today)
                log(Telemetry.line("undelivered_notice", source = null))
            }
        } else if (withdrawn && post(text, quiet = true)) {
            // 同じ日に自分で消した知らせを戻す。音は出さない（1 日に 1 回の音は済んでいる。R17）
            maybeShown = true
            withdrawn = false
            log(Telemetry.line("undelivered_notice_reshown", source = null))
        }
    }

    /**
     * 出す本文を作る関数。知らせる理由が無ければ null。
     * 件数を数える（全区切りを読む）のは本文を作るとき（出す直前の 1 日 1 回）だけ。
     */
    private fun noticeText(): Notice? {
        val p = clock.policy()
        val held = sources.held()
        val records = sources.records
        val oldest = (if (held.isEmpty()) records.oldest() else records.headStored(1, skip = held).firstOrNull())
            ?: return null
        val nowAge = sources.age()
        // 経過のファイルを失って 0 から数え直すと、最後に届いた時がいまより後になる。その印は使わない（R14）
        val delivered = sources.delivery.read()?.takeIf { it <= nowAge } ?: Long.MIN_VALUE
        // 同じ理由で、0 から数え直す前に積んだ記録もいまより後に見える。数え直した時（経過 0）に積んだものとして数える（R24）
        val enqueued = nowAge - AgeClock.sinceEnqueued(nowAge, oldest.enqAgeMs)
        val undeliveredMs = nowAge - maxOf(delivered, enqueued)
        return if (undeliveredMs >= p.unreachableMs) {
            Notice(Kind.UNDELIVERED) {
                val count = (records.size() - held.size).coerceAtLeast(1)
                undeliveredText((undeliveredMs / AgeClock.DAY_MS).toInt(), count)
            }
        } else {
            sources.rejected(p.unreachableMs).takeIf { it > 0 }?.let { n -> Notice(Kind.REJECTED) { rejectedText(n) } }
        }
    }

    /** 知らせの種類。2 つは同じ番号で 1 通だけ出る */
    private enum class Kind { UNDELIVERED, REJECTED }

    /** 出す知らせ。本文は出す直前にだけ作る（件数を数えると全区切りを読む） */
    private class Notice(val kind: Kind, val text: () -> String)

    /** 欄にいま出ている知らせの種類が [kind] と違うか。欄に出ていない（本人が閉じた・まだ出していない）なら偽 */
    private fun kindChanged(kind: Kind): Boolean {
        if (!maybeShown || withdrawn) return false
        val text = manager.activeNotifications.firstOrNull { it.id == NOTIFICATION_ID }
            ?.notification?.extras?.getCharSequence(NotificationCompat.EXTRA_TEXT)?.toString()
        val shown = when {
            text == null -> null
            text.startsWith(REJECTED_PREFIX) -> Kind.REJECTED
            else -> Kind.UNDELIVERED
        }
        return shown != null && shown != kind
    }

    /**
     * 知らせる理由が無くなった。出ていれば消す。**出した日付は忘れない**（同じ日に 2 回鳴らさない。R2・R12）。
     * 出し直しの印（[withdrawn]）を立てるのは、消す時に欄に**本当に出ていた**ときだけ —— 本人が閉じた後なら
     * 欄に無いので立てず、同じ日に条件が戻っても閉じた知らせを出し直さない（review/code.md R18）。
     */
    private fun clear() {
        if (!maybeShown) return
        val showing = manager.activeNotifications.any { it.id == NOTIFICATION_ID }
        manager.cancel(NOTIFICATION_ID)
        maybeShown = false
        withdrawn = showing
    }

    private fun post(text: String, quiet: Boolean): Boolean {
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
                .setOnlyAlertOnce(quiet)
                .setSilent(quiet)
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

        private const val REJECTED_PREFIX = "サーバが受け取らない記録が"

        fun rejectedText(count: Int): String = "$REJECTED_PREFIX $count 件あります"
    }
}
