// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.time.Instant
import kotlin.math.abs

/**
 * 止める時間の S-01 の写し（`crates/server/src/pause.rs` の `check` / `settle` / `replay` / `merge`）。
 * 端末の側の計算（[replayPause]）とは**別に**書いてある —— 同じ関数で比べると、写し違いに気付けない。
 */
class PauseModelServer(private val now: () -> Long) {
    @Suppress("LongParameterList") // 表の 1 行
    private class Op(
        val pause: String,
        val action: String,
        val kinds: List<PauseKind>,
        val startUs: Long,
        val endUs: Long,
        val atUs: Long,
        val orderUs: Long,
        val web: Boolean,
        val seq: Int,
    )

    private val ops = mutableListOf<Op>()
    private val bodies = HashMap<String, JsonObject>()
    val refusals = mutableListOf<String>()

    fun web(
        action: String,
        pause: String,
        kinds: List<PauseKind> = emptyList(),
        startMs: Long? = null,
        endMs: Long? = null,
    ) {
        val at = now() * US_PER_MS
        fun placed(o: Op) =
            if (!o.web && abs(o.orderUs - o.atUs) <= TRANSIT_US) maxOf(o.atUs, o.orderUs) else o.orderUs
        val order = maxOf(at, ops.filter { it.pause == pause }.maxOfOrNull(::placed) ?: at)
        add(pause, action, kinds, startMs?.times(US_PER_MS) ?: at, (endMs ?: 0) * US_PER_MS, at, order, web = true)
    }

    @Suppress("LongParameterList")
    private fun add(p: String, a: String, k: List<PauseKind>, s: Long, e: Long, at: Long, order: Long, web: Boolean) {
        ops += Op(p, a, k, s, e, at, order, web, ops.size)
    }

    fun post(body: String): Outcome {
        val results = Json.parseToJsonElement(body).jsonArray.map { one(it.jsonObject) }
        val text = results.joinToString(",", "[", "]") { (id, error) ->
            """{"id":"$id","duplicate":false,"accepted":${error == null},"error":${error?.let { "\"$it\"" }}}"""
        }
        return Outcome.Responded(if (results.any { it.second == null }) 200 else 400, text)
    }

    private fun one(o: JsonObject): Pair<String, String?> {
        fun s(key: String) = o[key]?.jsonPrimitive?.content
        fun us(key: String) = s(key)?.let { Instant.parse(it).toMicros() }
        val id = checkNotNull(s("id"))
        val fixed = JsonObject(o - "sent_at")
        val error = when (bodies[id]) {
            null -> fresh(o, ::s, ::us)
            fixed -> null
            else -> "id_reused"
        }
        if (error == null) bodies[id] = fixed else refusals += error
        return id to error
    }

    @Suppress("CyclomaticComplexMethod", "ReturnCount") // `check` の並びのまま
    private fun fresh(o: JsonObject, s: (String) -> String?, us: (String) -> Long?): String? {
        val received = now() * US_PER_MS
        val (at, sent, pause) = Triple(checkNotNull(us("at")), checkNotNull(us("sent_at")), checkNotNull(s("pause_id")))
        if (abs(sent - received) > 3_600_000_000L || at > sent + MINUTE_US) return "clock_skew"
        val start = maxOf(us("start_at") ?: at, at)
        val action = checkNotNull(s("action"))
        val known = ops.any { it.pause == pause }
        val end = us("end_at") ?: 0
        val bad = when {
            action == "start" && at - (us("start_at") ?: at) > MINUTE_US -> "past_start"
            action == "start" && end <= start -> "invalid_range"
            action == "start" && known -> "id_reused"
            action != "start" && !known -> "unknown_pause"
            else -> null
        }
        if (bad != null) return bad
        val kinds = o["kinds"]?.jsonArray?.map { checkNotNull(PauseKind.ofWire(it.jsonPrimitive.content)) }.orEmpty()
        add(pause, action, kinds, start, end, at, at + (received - sent), web = false)
        return null
    }

    private fun settle(all: List<Op>): List<Op> {
        fun skew(o: Op) = o.orderUs - o.atUs
        fun pressed(o: Op) = if (!o.web && abs(skew(o)) <= TRANSIT_US) o.atUs else o.orderUs
        fun order(o: Op) = all.filter { !o.web && !it.web && it.atUs > o.atUs && abs(skew(it) - skew(o)) <= TRANSIT_US }
            .minOfOrNull(::pressed)?.let { minOf(it, pressed(o)) } ?: pressed(o)
        return all.sortedWith(
            compareBy({ it.action != "start" }, ::order, { it.web }, { if (it.web) 0 else it.atUs }, { it.seq }),
        )
    }

    private fun spansOf(pause: String): List<PauseSpan> {
        val out = ArrayList<PauseSpan>()
        var first: Long? = null
        for (op in settle(ops.filter { it.pause == pause })) {
            val last = out.lastOrNull()
            if (op.action == "start") {
                first = op.startUs
                out.add(PauseSpan(op.startUs, op.endUs))
            } else if (op.action == "extend" && first != null) {
                val from = maxOf(op.atUs, first)
                if (last != null && op.atUs < last.endUs) {
                    out[out.size - 1] = PauseSpan(last.startUs, maxOf(last.endUs, op.endUs))
                } else if (from < op.endUs) {
                    out.add(PauseSpan(from, op.endUs))
                }
            } else if (op.action == "resume" && last != null) {
                if (op.atUs <= last.startUs) {
                    out.removeAt(out.size - 1)
                } else if (op.atUs < last.endUs) {
                    out[out.size - 1] = PauseSpan(last.startUs, op.atUs)
                }
            }
        }
        return out
    }

    private fun kindsOf(pause: String) = ops.filter { it.pause == pause }.flatMap { it.kinds }.distinct().sorted()

    fun spans(kind: PauseKind): List<PauseSpan> {
        val all = ops.map { it.pause }.distinct().filter { kind in kindsOf(it) }.flatMap(::spansOf)
            .sortedBy { it.startUs }
        val out = ArrayList<PauseSpan>()
        for (s in all) {
            val last = out.lastOrNull()
            if (last != null && s.startUs <= last.endUs) {
                out[out.size - 1] = PauseSpan(last.startUs, maxOf(last.endUs, s.endUs))
            } else {
                out.add(s)
            }
        }
        return out
    }

    fun open(): List<OpenPause> = ops.map { it.pause }.distinct().mapNotNull { p ->
        spansOf(p).lastOrNull()?.takeIf { it.endUs > now() * US_PER_MS }?.let { OpenPause(p, kindsOf(p), it) }
    }

    fun get(): Outcome {
        fun iso(us: Long) = microsToInstant(us).toString()
        fun span(s: PauseSpan) = """"start_at":"${iso(s.startUs)}","end_at":"${iso(s.endUs)}""""
        val kinds = PauseKind.entries.joinToString(",") { k ->
            """{"kind":"${k.wire}","spans":[${spans(k).joinToString(",") { "{${span(it)}}" }}]}"""
        }
        val open = open().joinToString(",") { o ->
            val names = o.kinds.joinToString(",") { "\"${it.wire}\"" }
            """{"pause_id":"${o.pauseId}","kinds":[$names],"state":"active",${span(o.span)}}"""
        }
        return Outcome.Responded(200, """{"now":"${iso(now() * US_PER_MS)}","kinds":[$kinds],"open":[$open]}""")
    }

    private companion object {
        const val MINUTE_US = 60_000_000L
        const val TRANSIT_US = 30_000_000L
    }
}
