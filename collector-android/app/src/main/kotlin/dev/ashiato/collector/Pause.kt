// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import java.time.Instant
import java.time.OffsetDateTime
import java.time.temporal.ChronoUnit

/**
 * 本人が選んで止める種類（issue #612。取り決めは `docs/collector-contract.md`「止める時間」）。
 * [sources] は、この収集アプリが送る記録のうち止まる物。PC の 2 つは携帯では集めないが、携帯の画面から止められる。
 */
enum class PauseKind(val wire: String, val label: String, val sources: Set<String> = emptySet()) {
    LOCATION("location", "位置", setOf(LOGICAL_SOURCE)),
    MEDIA(
        "media",
        "写真・動画・スクリーンショット",
        setOf(MEDIA_PHOTO_SOURCE, MEDIA_SCREENSHOT_SOURCE, MEDIA_IMAGE_SOURCE, MEDIA_VIDEO_SOURCE),
    ),
    APP_USAGE("app_usage", "携帯のアプリ利用", setOf(APP_USAGE_LOGICAL_SOURCE, APP_USAGE_ROLLUP_LOGICAL_SOURCE)),
    PC_WINDOW("pc_window", "PC のウィンドウ"),
    PC_BROWSER("pc_browser", "PC のブラウザ履歴"),
    ;

    val onPc: Boolean get() = this == PC_WINDOW || this == PC_BROWSER

    companion object {
        fun ofWire(wire: String): PauseKind? = entries.firstOrNull { it.wire == wire }

        fun ofSource(source: String): PauseKind? = entries.firstOrNull { source in it.sources }
    }
}

/**
 * 止めている時間 1 つ。**始まりを含み、終わりを含まない。** 単位はマイクロ秒 ——
 * S-01 の答えの細かさのまま比べないと、境目の記録だけ S-01 と判断が割れる。
 */
@Serializable
data class PauseSpan(val startUs: Long, val endUs: Long) {
    operator fun contains(us: Long): Boolean = us in startUs until endUs

    companion object {
        fun of(startMs: Long, endMs: Long) = PauseSpan(startMs * US_PER_MS, endMs * US_PER_MS)
    }
}

const val US_PER_MS: Long = 1000L

fun Instant.toMicros(): Long = ChronoUnit.MICROS.between(Instant.EPOCH, this)

fun microsToInstant(us: Long): Instant = Instant.EPOCH.plus(us, ChronoUnit.MICROS)

/** 重なる・端が接する時間をつなぐ（S-01 の `merge` と同じ）。 */
fun mergeSpans(spans: Collection<PauseSpan>): List<PauseSpan> {
    val out = mutableListOf<PauseSpan>()
    for (s in spans.filter { it.startUs < it.endUs }.sortedBy { it.startUs }) {
        val last = out.lastOrNull()
        if (last != null && s.startUs <= last.endUs) {
            out[out.lastIndex] = PauseSpan(last.startUs, maxOf(last.endUs, s.endUs))
        } else {
            out += s
        }
    }
    return out
}

/** [spans] から [holes] を除いた残り。 */
fun subtractSpans(spans: Collection<PauseSpan>, holes: Collection<PauseSpan>): List<PauseSpan> =
    mergeSpans(holes).fold(mergeSpans(spans)) { rest, h ->
        rest.flatMap { s ->
            listOf(
                PauseSpan(s.startUs, minOf(s.endUs, h.startUs)),
                PauseSpan(maxOf(s.startUs, h.endUs), s.endUs),
            ).filter { it.startUs < it.endUs }.distinct()
        }
    }

/** 1 つの停止への操作（時刻は当てる時の値）。 */
sealed interface PauseAct {
    val atUs: Long

    data class Start(override val atUs: Long, val span: PauseSpan) : PauseAct

    data class Extend(override val atUs: Long, val endUs: Long) : PauseAct

    data class Resume(override val atUs: Long) : PauseAct
}

/**
 * 1 つの停止の操作を、押した順に当てて止めている時間を出す（S-01 の `replay` と同じ規則）。
 * 同じ端末の操作だけを当てるので、並べ直しは要らない（押した順のまま渡す）。
 */
fun replayPause(acts: List<PauseAct>): List<PauseSpan> {
    var first: Long? = null
    val out = mutableListOf<PauseSpan>()
    for (act in acts) {
        val last = out.lastOrNull()
        when (act) {
            is PauseAct.Start -> {
                first = act.span.startUs
                out += act.span
            }
            is PauseAct.Extend -> {
                val from = maxOf(act.atUs, first ?: continue)
                if (last != null && act.atUs < last.endUs) {
                    out[out.lastIndex] = last.copy(endUs = maxOf(last.endUs, act.endUs))
                } else if (from < act.endUs) {
                    out += PauseSpan(from, act.endUs)
                }
            }
            is PauseAct.Resume -> when {
                last == null -> Unit
                act.atUs <= last.startUs -> out.removeAt(out.lastIndex)
                act.atUs < last.endUs -> out[out.lastIndex] = last.copy(endUs = act.atUs)
            }
        }
    }
    return out
}

/**
 * この 1 件が、止めた時間 [spans] の物か。**S-01 の `core.pause_hits` と同じ答えを返す**
 * （食い違うと、端末が残した物を S-01 が捨てるか、止めた時間の物が入る）。
 */
@Suppress("ReturnCount") // S-01 の関数の並びのまま
fun pauseHits(spans: List<PauseSpan>, source: String, eventTime: Instant, payload: JsonObject): Boolean {
    if (spans.isEmpty()) return false
    val at = eventTime.toMicros()
    fun text(key: String) = (payload[key] as? JsonPrimitive)?.contentOrNull
    return when (source) {
        // 収集の具合の記録（読めなかった区間）は、止めていても入れる
        APP_USAGE_LOGICAL_SOURCE -> text("kind") != "gap" && spans.any { at in it }
        APP_USAGE_ROLLUP_LOGICAL_SOURCE -> {
            val begin = text("begin")?.let(::parseMicros) ?: return spans.any { at in it }
            val boxed = spans.filter { begin < it.endUs && at > it.startUs }
            if (text("granularity") in LONG_BOXES) {
                val used = LAST_USED_FIELDS.mapNotNull { text(it)?.let(::parseMicros) }
                boxed.any { s -> used.any { it in s } }
            } else {
                boxed.isNotEmpty()
            }
        }
        else -> spans.any { at in it }
    }
}

internal fun parseMicros(text: String): Long? =
    runCatching { OffsetDateTime.parse(text).toInstant().toMicros() }.getOrNull()

private val LONG_BOXES = setOf("weekly", "monthly", "yearly")
private val LAST_USED_FIELDS = listOf("last_used", "last_visible", "last_foreground_service_used")
