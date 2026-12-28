// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import java.time.Instant
import java.time.ZoneId
import kotlin.math.roundToLong

/** 止める時間の画面と知らせの文（画面 V-01 の `messages.ts` の `pause` と同じ言い方）。 */
object PauseText {
    private const val DAY_MS = 86_400_000L

    /** これを超える長さの停止は、送る前に確かめる（2026-12-28 本人） */
    private const val LONG_MS = 7 * DAY_MS

    fun isLong(fromMs: Long, toMs: Long): Boolean = toMs - fromMs > LONG_MS

    fun days(fromMs: Long, toMs: Long): Long = ((toMs - fromMs).toDouble() / DAY_MS).roundToLong()

    fun names(kinds: Collection<PauseKind>): String = kinds.joinToString("、") { it.label }

    /** `12/28 18:00`。**今年でなければ年を付ける**（[always] なら今年でも）。[end] なら 0:00 を前の日の 24:00 と書く */
    fun moment(
        ms: Long,
        nowMs: Long,
        end: Boolean = false,
        zone: ZoneId = ZoneId.systemDefault(),
        always: Boolean = false,
    ): String {
        val at = Instant.ofEpochMilli(ms).atZone(zone)
        val midnight = end && at.hour == 0 && at.minute == 0
        val day = if (midnight) at.minusMinutes(1) else at
        val thisYear = !always && day.year == Instant.ofEpochMilli(nowMs).atZone(zone).year
        val year = if (thisYear) "" else "${day.year}/"
        val time = if (midnight) "24:00" else "%02d:%02d".format(at.hour, at.minute)
        return "$year${day.monthValue}/${day.dayOfMonth} $time"
    }

    fun span(view: PauseView, nowMs: Long, zone: ZoneId = ZoneId.systemDefault()): String {
        val (start, end) = view.span.startUs / US_PER_MS to view.span.endUs / US_PER_MS
        val text = "${moment(start, nowMs, zone = zone)} 〜 ${moment(end, nowMs, end = true, zone = zone)}"
        return when {
            !isLong(start, end) -> text
            !view.active -> "$text（約 ${days(start, end)} 日間）"
            end - nowMs < DAY_MS -> text
            else -> "$text（あと約 ${days(nowMs, end)} 日）"
        }
    }

    /**
     * いま止めている種類と、その終わり（常駐の通知と先頭の画面）。終わりが違えば分ける。
     * 狭い所で切れても時刻が残るように、種類の名前より先に書く
     */
    fun stopped(views: List<PauseView>, nowMs: Long, zone: ZoneId = ZoneId.systemDefault()): List<String> {
        val active = views.filter { it.active }
        // 同じ種類を重ねて止めていれば、遅いほうの終わりまで止まる
        val ends = PauseKind.entries.mapNotNull { kind ->
            active.filter { kind in it.kinds }.maxOfOrNull { it.span.endUs }
                ?.let { kind to untilUs(views.filter { v -> kind in v.kinds }, it) / US_PER_MS }
        }
        return ends.groupBy({ it.second }, { it.first }).toSortedMap().map { (end, kinds) ->
            "止めている（${moment(end, nowMs, end = true, zone = zone)} まで）: ${names(kinds)}"
        }
    }

    /** 隙間なく続く次の停止があれば、その終わりまでたどる（始まりの早い順に並んでいる）。 */
    private fun untilUs(views: List<PauseView>, endUs: Long): Long =
        views.fold(endUs) { end, v -> if (v.span.startUs <= end) maxOf(end, v.span.endUs) else end }

    /** 7 日を超える停止を積む前の確かめ。**終わりの年は、今年でも必ず出す** */
    fun longAsk(kinds: Collection<PauseKind>, startMs: Long, endMs: Long, nowMs: Long): String {
        val left = days(nowMs, endMs)
        val rest = if (left < 1) "" else "（終わりまで、あと約 $left 日）"
        val until = moment(endMs, nowMs, end = true, always = true)
        return "${names(kinds)}を、$until まで、約 ${days(startMs, endMs)} 日間止めます$rest。" +
            "その間の記録は残らず、再開した後にも戻りません。年と日付は合っていますか。"
    }
}
