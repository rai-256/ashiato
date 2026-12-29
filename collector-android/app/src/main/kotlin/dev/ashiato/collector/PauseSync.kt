// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import java.net.HttpURLConnection.HTTP_BAD_REQUEST
import java.net.HttpURLConnection.HTTP_NOT_FOUND
import java.net.HttpURLConnection.HTTP_OK
import kotlin.math.abs

/** `POST /pauses` の 1 件。無い欄は送らない（S-01 は知らない欄だけを断る）。 */
@OptIn(ExperimentalSerializationApi::class)
@Serializable
internal data class PauseOpWire(
    val id: String,
    @SerialName("user_id") val userId: String,
    @SerialName("device_id") val deviceId: String,
    @SerialName("pause_id") val pauseId: String,
    val action: String,
    val at: String,
    @SerialName("sent_at") val sentAt: String,
    @EncodeDefault(EncodeDefault.Mode.NEVER) val kinds: List<String>? = null,
    @SerialName("start_at") @EncodeDefault(EncodeDefault.Mode.NEVER) val startAt: String? = null,
    @SerialName("end_at") @EncodeDefault(EncodeDefault.Mode.NEVER) val endAt: String? = null,
    @SerialName("contract_version") val contractVersion: Int = CONTRACT_VERSION,
)

@Serializable
private data class SpanWire(@SerialName("start_at") val startAt: String, @SerialName("end_at") val endAt: String) {
    fun span() = PauseSpan(requireNotNull(parseMicros(startAt)), requireNotNull(parseMicros(endAt)))
}

@Serializable
private data class KindWire(val kind: String, val spans: List<SpanWire>)

@Serializable
private data class OpenWire(
    @SerialName("pause_id") val pauseId: String,
    val kinds: List<String>,
    @SerialName("start_at") val startAt: String,
    @SerialName("end_at") val endAt: String,
)

@Serializable
private data class PausesWire(val now: String, val kinds: List<KindWire>, val open: List<OpenWire>)

/** 答えを読む。読めなければ null（残してある答えのまま続ける）。 */
internal fun parsePauses(body: String, clock: DeviceClock): PauseAnswer? = runCatching {
    val wire = ingestJson.decodeFromString(PausesWire.serializer(), body)
    val spans = wire.kinds.filter { PauseKind.ofWire(it.kind) != null }
        .associate { k -> checkNotNull(PauseKind.ofWire(k.kind)) to k.spans.map { it.span() } }
    // 種類が欠けた答えを「止めていない」と読まない
    require(spans.keys.containsAll(PauseKind.entries))
    PauseAnswer(
        nowUs = requireNotNull(parseMicros(wire.now)),
        spans = spans,
        open = wire.open.map {
            OpenPause(it.pauseId, it.kinds.mapNotNull(PauseKind::ofWire), SpanWire(it.startAt, it.endAt).span())
        },
        monoMs = clock.monoMs(),
        boot = clock.bootCount(),
        wallMs = clock.wallMs(),
    )
}.getOrNull()

/** 本人への知らせ。 */
interface PauseNotices {
    /** 操作が断られて、効いていない */
    fun refused(ops: List<PauseOp>)

    /** 端末の時計がずれていて、操作を伝えられない */
    fun clockHeld()

    /** 端末の時計がサーバと数分を超えてずれている（null なら合っている） */
    fun clockOff(skewMs: Long?)

    /** 止める時間の控えが読めなかった */
    fun lost()

    /** S-01 が止める時間の口を持たない（前の版）か。操作は残して、更新を待つ */
    fun serverOld(old: Boolean)
}

/**
 * 止める時間を S-01 とやり取りする（取り決めの 2・4・9・12）。**操作を送り終えてから聞く。**
 * どの糸から呼んでもよい（1 本ずつ走る）。通信するので主糸では呼ばない。
 */
@Suppress("LongParameterList") // 外との口は 1 つずつ差し替える
class PauseSync(
    private val store: PauseStore,
    private val post: (String) -> Outcome,
    private val get: (String) -> Outcome,
    private val userId: () -> String,
    private val deviceId: String,
    private val clock: DeviceClock,
    private val notices: PauseNotices,
    /** 送ってよい相手か（送り先の保留・系統の違い） */
    private val allowed: () -> Boolean = { true },
    private val log: (String) -> Unit = {},
) {
    private var askedAtMono: Long? = null

    /** 操作を送って、止める時間を聞く。届かなければ、残してある物のまま続ける。 */
    @Synchronized
    fun sync() {
        runCatching {
            if (store.lost) {
                notices.lost()
                store.lostNotified()
            }
            askedAtMono = clock.monoMs()
            if (!allowed()) return
            // 時計のずれで止まっている操作は、いまの時計を聞いた後に送れるようになる
            val asked = sendAll() && ask()
            if (asked && store.nextToSend() != null && sendAll()) ask()
        }.onFailure {
            log(Telemetry.line("pause_sync_crashed", source = null, error = it.javaClass.simpleName))
        }
    }

    /** さかのぼって読む前に聞く。つい先ほど聞いた（届かなかったのも含む）なら聞かない。 */
    @Synchronized
    fun refresh() {
        val last = askedAtMono
        if (last == null || clock.monoMs() - last !in 0 until FRESH_MS) sync()
    }

    /** 送れる操作を押した順に全部送る。続けて聞いてよければ真（届かなかった・S-01 が断ったなら偽）。 */
    @Suppress("ReturnCount") // 続けない理由を 1 つずつ並べる
    private fun sendAll(): Boolean {
        while (true) {
            val op = store.nextToSend() ?: return true
            val body = ingestJson.encodeToString(ListSerializer(PauseOpWire.serializer()), listOf(wire(op)))
            val outcome = post(body)
            if (outcome is Outcome.Unreachable) {
                log(Telemetry.line("pause_send_failed", source = null, error = outcome.kind))
                return false
            }
            if (!settle(op, outcome as Outcome.Responded)) return true
        }
    }

    /** 1 件の結果を当てる。次の操作へ進んでよければ真。 */
    private fun settle(op: PauseOp, res: Outcome.Responded): Boolean {
        val result = if (res.status == HTTP_OK || res.status == HTTP_BAD_REQUEST) {
            runCatching {
                ingestJson.decodeFromString(ListSerializer(IngestResult.serializer()), res.body).single()
            }.getOrNull()
        } else {
            null
        }
        val error = result?.error ?: "server_${res.status}"
        if (result?.accepted != true) log(Telemetry.line("pause_op_refused", source = null, count = 1, error = error))
        return when {
            result?.accepted == true -> {
                store.markAccepted(op.id)
                true
            }
            // 時計が合っていると確かめて計算し直しても断られた。もう届ける道が無い
            error in REFUSED || (error == CLOCK_SKEW && op.reissued) -> {
                notices.refused(store.reject(op.id))
                true
            }
            error == CLOCK_SKEW -> {
                store.markClockSkew(op.id)
                notices.clockHeld()
                false
            }
            // S-01 が古い（404 を含む）・一時的な失敗・知らない理由。捨てずに待つ
            else -> false
        }
    }

    private fun ask(): Boolean {
        val accepted = store.acceptedIds()
        val outcome = get("?user_id=${java.net.URLEncoder.encode(userId(), "UTF-8")}")
        if (outcome is Outcome.Responded) notices.serverOld(outcome.status == HTTP_NOT_FOUND)
        val body = (outcome as? Outcome.Responded)?.takeIf { it.status == HTTP_OK }?.body
        val answer = body?.let { parsePauses(it, clock) }
        if (answer == null) {
            val why = when (outcome) {
                is Outcome.Responded -> "server_${outcome.status}"
                is Outcome.Unreachable -> outcome.kind
            }
            log(Telemetry.line("pause_ask_failed", source = null, error = why))
            return false
        }
        store.answered(answer, accepted)
        notices.clockOff(store.skewMs()?.takeIf { abs(it) > PauseStore.CLOCK_WARN_MS })
        return true
    }

    private fun wire(op: PauseOp) = PauseOpWire(
        id = op.id,
        userId = userId(),
        deviceId = deviceId,
        pauseId = op.pauseId,
        action = op.action.wire,
        at = iso(op.atMs),
        sentAt = iso(store.sentAtMs(op)),
        kinds = op.kinds.map { it.wire }.takeIf { op.action == PauseAction.START },
        startAt = op.startMs?.let(::iso),
        endAt = op.endMs?.let(::iso),
    )

    private fun iso(ms: Long) = java.time.Instant.ofEpochMilli(ms).toString()

    private companion object {
        /** 読み取りの前に聞き直す間隔 */
        const val FRESH_MS = 60_000L
        const val CLOCK_SKEW = "clock_skew"

        /** 操作そのものが不正（取り決めの表）。送り直しても変わらない */
        val REFUSED = setOf(
            "malformed",
            "invalid_kinds",
            "invalid_range",
            "past_start",
            "missing_device",
            "id_reused",
            "unknown_pause",
        )
    }
}
