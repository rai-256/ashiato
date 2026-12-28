// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.Context
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.UUID
import kotlin.math.abs

/** 操作の種類（`POST /pauses` の `action`）。 */
enum class PauseAction(val wire: String) { START("start"), EXTEND("extend"), RESUME("resume") }

/** `GET /pauses` の `open` の 1 つ（続いている・これからの停止）。 */
@Serializable
data class OpenPause(val pauseId: String, val kinds: List<PauseKind>, val span: PauseSpan)

/** `GET /pauses` の最後の答え。 */
@Serializable
data class PauseAnswer(
    /** サーバの時計 */
    val nowUs: Long,
    val spans: Map<PauseKind, List<PauseSpan>>,
    val open: List<OpenPause>,
    /** 受け取った時の単調時計と起動の番号（同じ起動の間、本当の時刻を推し量る） */
    val monoMs: Long,
    val boot: Int?,
    /** 受け取った時の端末の時計 */
    val wallMs: Long? = null,
)

/** 端末で押した操作 1 つ。 */
@Serializable
data class PauseOp(
    val id: String,
    val pauseId: String,
    val action: PauseAction,
    val kinds: List<PauseKind>,
    val atMs: Long,
    /** `start` だけ。「今から」なら null（`at` と同じ） */
    val startMs: Long? = null,
    /** `start` と `extend` */
    val endMs: Long? = null,
    val monoMs: Long,
    val boot: Int?,
    /** 押した時に見えていた、その停止の時間（`extend` と `resume`） */
    val base: PauseSpan? = null,
    /** 1 度でも送った。**これより後は時刻を変えない**（変えると受理済みの操作が `id_reused` で断られる） */
    val sent: Boolean = false,
    val accepted: Boolean = false,
    /** `clock_skew` で断られた。時計が直るまで送らない */
    val clockSkew: Boolean = false,
    /** 時計が合っていると分かった後に、計算し直して送った。これでも断られたら、届ける道が無い */
    val reissued: Boolean = false,
    /** 押した時に分かっていた、サーバの時計との差。再起動を挟んで経った時間が分からない時に使う */
    val skewMs: Long? = null,
)

@Serializable
private data class PauseFile(
    val answer: PauseAnswer? = null,
    val ops: List<PauseOp> = emptyList(),
    /** さかのぼって読み直す始まり（種類ごと。マイクロ秒）。止めていたつもりの時間が、止めていない事になった分 */
    val reread: Map<PauseReread, Long> = emptyMap(),
    /** この携帯で操作した停止と、この携帯が書いた端。答えに置き換わった後も、終わるまで覚えておく */
    val own: Map<String, OwnEdges> = emptyMap(),
    /**
     * この携帯で操作した停止のうち、S-01 ではもう終わったが、遅れているこの携帯の時計ではまだ続いている物。
     * 答えの `open` には無い
     */
    val lagging: List<OpenPause> = emptyList(),
    /** 最後に押した時刻。続けて押した操作の順が、時刻合わせで入れ替わらないようにする */
    val last: Pressed? = null,
    /** 送ったが S-01 が入れなかった物（内容の指紋 → 記録の識別子）。止めていない事になったら積み直す */
    val unstored: Map<String, String> = emptyMap(),
)

/**
 * 1 つの停止の端のうち、**この携帯の時計で書いた物**（マイクロ秒）。ほかの端は S-01 の時計で書いてある
 * （画面で始めた停止を携帯で延ばすと、始まりは S-01、終わりは携帯の時計になる）。
 */
@Serializable
private data class OwnEdges(
    /** 最後に押した時の、サーバの時計 − 端末の時計（ミリ秒）。分からなければ null */
    val skewMs: Long?,
    val edges: Set<Long>,
    /**
     * この携帯で最後に押したのが再開なら、その時刻。時計が進んだ携帯では、画面の停止の終わりより後の時刻になり、
     * S-01 では何も変わらない（この携帯の記録も終わりより後の時刻なので入る）。答えに残っていても、もう休まない
     */
    val resumedAtUs: Long? = null,
)

@Serializable
private data class Pressed(val atMs: Long, val monoMs: Long, val boot: Int?)

/** さかのぼって読める読み手（位置は後から取れない。PC の分は PC が読む）。読み終わる時が別なので、読み手ごとに覚える。 */
enum class PauseReread(val kind: PauseKind, val sources: Set<String> = kind.sources) {
    MEDIA(PauseKind.MEDIA),
    USAGE_EVENTS(PauseKind.APP_USAGE, setOf(APP_USAGE_LOGICAL_SOURCE)),
    USAGE_ROLLUPS(PauseKind.APP_USAGE, setOf(APP_USAGE_ROLLUP_LOGICAL_SOURCE)),
}

/** 積み直す時に「もう送った」と飛ばさないための指紋。台帳で飛ばす種類（写真・動画と、アプリ利用の集計）だけ。 */
private fun unstoredKey(req: IngestRequest): String? = when (PauseKind.ofSource(req.logicalSource)) {
    PauseKind.MEDIA -> mediaSha(req)
    PauseKind.APP_USAGE -> rollupFingerprint(req.raw).takeIf { req.logicalSource == APP_USAGE_ROLLUP_LOGICAL_SOURCE }
    else -> null
}

/** 画面に出す、終わっていない停止 1 つ。 */
data class PauseView(val pauseId: String, val kinds: List<PauseKind>, val span: PauseSpan, val active: Boolean)

/**
 * 止める時間の控え（取り決めの 1・7・9）。`GET /pauses` の最後の答えに、まだ答えに入っていない自分の操作を当てて、
 * 「いま止めているか」「この時刻は止めた時間か」に答える。**つながらなくても、起動し直しても、これだけで決まる。**
 *
 * 見方は 2 つある。
 * - [hits]: 記録の出来事の時刻が、止めた時間か。**S-01 と同じ**に、時計のずれでずらさずに比べる
 * - [isPaused]: いま読み取りを休むか。端末の時計が飛んでも・ずれていても押した通りに止まり再開するように、
 *   **その端を書いた時計**のいまで見る（[clocks]）。休んでいる間は、その相手が必ず [views] に出る（再開できる）
 */
@Suppress("TooManyFunctions") // 控え 1 つを、1 つの錠で守る
class PauseStore(
    private val file: File,
    private val clock: DeviceClock,
    private val log: (String) -> Unit = {},
) {
    private var state: PauseFile

    /** 変わるたびに呼ぶ。**錠を持ったまま呼ぶので、受け側は別のスレッドへ渡すだけにする** */
    private val listeners = mutableListOf<() -> Unit>()

    /** 控えがあるのに読めなかった（止めたつもりが失われたかもしれない）。知らせたら下ろす。 */
    var lost: Boolean = false
        private set

    init {
        state = load()
    }

    // ---------------------------------------------------------------- 読む

    /** その種類の、止めた時間（過ぎた分・今・これから）。 */
    @Synchronized
    fun spans(kind: PauseKind): List<PauseSpan> = spansOf(state)[kind].orEmpty()

    @Synchronized
    fun hits(source: String, eventTime: java.time.Instant, payload: kotlinx.serialization.json.JsonObject): Boolean {
        val kind = PauseKind.ofSource(source) ?: return false
        return pauseHits(spans(kind), source, eventTime, payload)
    }

    fun hits(req: IngestRequest): Boolean = hits(req.logicalSource, java.time.Instant.parse(req.eventTime), req.payload)

    /** いま、その種類の読み取りを休むか。 */
    @Synchronized
    fun isPaused(kind: PauseKind): Boolean = views().any { it.active && kind in it.kinds }

    /** いま休んでいる停止の始まり（端末の壁時計）。休んでいなければ null。 */
    @Synchronized
    fun pausedSince(kind: PauseKind): java.time.Instant? {
        val starts = views().filter { it.active && kind in it.kinds }.map { it.span.startUs }
        return starts.minOrNull()?.let { start ->
            // 続けて止めていれば、その始まり
            microsToInstant(spans(kind).firstOrNull { start in it }?.startUs?.let { minOf(it, start) } ?: start)
        }
    }

    /** いまより後の、止める・再開する境目のいちばん早い時刻（端末の壁時計。ミリ秒）。無ければ null */
    @Synchronized
    fun nextEdgeMs(): Long? {
        val wall = clock.wallMs() * US_PER_MS
        return pauses(state, live = true).flatMap { p ->
            val clocks = clocks(p.id)
            p.after.flatMap { listOf(it.startUs, it.endUs) }.flatMap { edge -> clocks.map { edge - it.at(edge) } }
        }.filter { it > 0 }.minOrNull()
            // ミリ秒に切り上げる（切り捨てると、境目の直前に起きて「まだ」と読む）
            ?.let { (wall + it + US_PER_MS - 1) / US_PER_MS }
    }

    /** 終わっていない停止（延ばす・再開する・予定を取り消す相手）。始まりの早い順。 */
    @Synchronized
    fun views(): List<PauseView> {
        reanchor()
        return pauses(state, live = true).mapNotNull(::view)
            .sortedWith(compareBy({ it.span.startUs }, { it.span.endUs }, { it.pauseId }))
    }

    private fun view(p: Pause): PauseView? {
        val clocks = clocks(p.id)
        val resumed = resumedAt(state, p.id) ?: Long.MIN_VALUE
        val spans = p.after.filter { it.endUs > resumed }
        val held = spans.firstOrNull { span ->
            clocks.any { it.at(span.startUs) >= span.startUs && it.before(span.endUs) }
        }
        val span = held ?: spans.lastOrNull { span -> clocks.any { it.before(span.endUs) } }
        return span?.let { PauseView(p.id, p.kinds, it, active = held != null) }
    }

    /** まだ受理されていない操作が指す種類の、論理ソース。**この間はその記録を送らない**（取り決めの 4）。 */
    @Synchronized
    fun heldSources(): Set<String> =
        state.ops.filterNot { it.accepted }.flatMap { it.kinds }.flatMap { it.sources }.toSet()

    @Synchronized
    fun unsentOps(): List<PauseOp> = state.ops.filterNot { it.accepted }

    /** サーバの時計 − 端末の時計（ミリ秒）。同じ起動の間に取れた答えが無ければ null */
    @Synchronized
    fun skewMs(): Long? = serverNowUs()?.let { it / US_PER_MS - clock.wallMs() }

    // ---------------------------------------------------------------- 押す

    /**
     * 止める。**書けなければ投げる** —— 止めたつもりにさせない。
     * [startMs] が null なら今から。返すのは停止の識別子
     */
    fun start(kinds: Collection<PauseKind>, startMs: Long?, endMs: Long): String {
        require(kinds.isNotEmpty())
        val pauseId = UUID.randomUUID().toString()
        press(PauseAction.START, pauseId, PauseKind.entries.filter { it in kinds }, startMs, endMs, base = null)
        return pauseId
    }

    fun extend(view: PauseView, endMs: Long) =
        press(PauseAction.EXTEND, view.pauseId, view.kinds, null, endMs, view.span)

    /** 今すぐ再開する。まだ始まっていない停止なら、予定の取り消しになる。 */
    fun resume(view: PauseView) = press(PauseAction.RESUME, view.pauseId, view.kinds, null, null, view.span)

    @Suppress("LongParameterList") // 操作の中身そのもの
    private fun press(
        action: PauseAction,
        pauseId: String,
        kinds: List<PauseKind>,
        startMs: Long?,
        endMs: Long?,
        base: PauseSpan?,
    ) {
        update { s ->
            val at = pressedAt(s)
            val op = PauseOp(
                id = UUID.randomUUID().toString(), pauseId = pauseId, action = action, kinds = kinds,
                atMs = at, startMs = startMs, endMs = endMs,
                monoMs = clock.monoMs(), boot = clock.bootCount(), base = base, skewMs = skewMs(),
            )
            s.copy(ops = s.ops + op, last = Pressed(at, op.monoMs, op.boot))
        }
    }

    /** 押した時刻。S-01 は `at` の順に当てるので、時計が少し戻った直後でも、前に押した操作より後にする。 */
    private fun pressedAt(s: PauseFile): Long {
        val wall = clock.wallMs()
        val before = s.ops.filter(::sameBoot).map { timed(it).atMs } +
            listOfNotNull(s.last?.takeIf { sameBoot(it.monoMs, it.boot) }?.atMs)
        return before.filter { it >= wall && it - wall <= CLOCK_OK_MS }.maxOrNull()?.plus(1) ?: wall
    }

    // ---------------------------------------------------------------- 送る

    /**
     * 次に送る操作（押した順の先頭）。送る直前に時刻を決めて残し、以後は変えない（取り決めの 9）。
     * 端末の時計が 1 時間を超えてずれていると分かっている間は、送っても断られるので null。
     */
    @Suppress("ReturnCount", "CyclomaticComplexMethod") // 送らない理由を 1 つずつ並べる
    @Synchronized
    fun nextToSend(): PauseOp? {
        val op = state.ops.firstOrNull { !it.accepted } ?: return null
        val skew = skewMs()
        if (skew != null && abs(skew) > MAX_SKEW_MS) return null
        if (op.clockSkew && skew == null) return null
        if (op.sent && !op.clockSkew) return op
        var next = timed(op)
        if (!sameBoot(op) && next.atMs > clock.wallMs() + FUTURE_MS) {
            // 押した時の時計が進んでいた（いまの時計は合っていると、サーバの答えで分かっているときだけ直す）
            if (skew == null || abs(skew) > CLOCK_WARN_MS) return null
            next = shift(next, clock.wallMs() - next.atMs)
        }
        // 断られた操作は、計算し直した時刻を新しい識別子で送る（同じ識別子では別の中身を送れない）
        val id = if (op.clockSkew) UUID.randomUUID().toString() else op.id
        val sure = skew != null && abs(skew) <= CLOCK_WARN_MS
        val frozen = next.copy(id = id, sent = true, clockSkew = false, reissued = op.clockSkew && sure)
        update(reopen = true) { s -> s.copy(ops = s.ops.map { if (it.id == op.id) frozen else it }) }
        return frozen
    }

    /** `sent_at`。同じ起動の中なら、残した `at` に押してから経った時間を足す。今の時計は読まない。 */
    @Synchronized
    fun sentAtMs(op: PauseOp): Long =
        if (sameBoot(op)) op.atMs + (clock.monoMs() - op.monoMs) else clock.wallMs()

    @Synchronized
    fun markAccepted(id: String) = update { s ->
        s.copy(ops = s.ops.map { if (it.id == id) it.copy(accepted = true) else it })
    }

    /** `clock_skew` で断られた。端末の中では止めたまま残す。 */
    @Synchronized
    fun markClockSkew(id: String) = update { s ->
        s.copy(ops = s.ops.map { if (it.id == id) it.copy(clockSkew = true) else it })
    }

    /**
     * 操作を取り除く。始まりを取り除いたら、同じ停止への後の操作も取り除く（相手がいないので必ず断られる）。
     * 取り除いた操作を返す。
     */
    @Synchronized
    fun reject(id: String): List<PauseOp> {
        val op = state.ops.firstOrNull { it.id == id } ?: return emptyList()
        val gone = state.ops.filter {
            it.id == id || (op.action == PauseAction.START && it.pauseId == op.pauseId)
        }
        update(reopen = true) { s -> s.copy(ops = s.ops - gone.toSet()) }
        return gone
    }

    /**
     * `GET /pauses` の答えに置き換える。[acceptedBefore] は**問い合わせる前に**受理されていた操作の識別子で、
     * これだけを消す（問い合わせている間に受理された操作は、答えに入っているとは限らない）。
     */
    @Synchronized
    fun answered(answer: PauseAnswer, acceptedBefore: Set<String>) = update(reopen = true) { s ->
        val (gone, kept) = s.ops.partition { it.accepted && it.id in acceptedBefore }
        val open = answer.open.map { it.pauseId }.toSet()
        val own = s.own + s.ops.associate { op ->
            op.pauseId to
                OwnEdges(skewWhenPressed(op, answer), ownEdges(s, op.pauseId, live = false), resumedAt(s, op.pauseId))
        }
        val lagging = lagging(s, answer, own.keys - open)
        val alive = open + lagging.map { it.pauseId }
        s.copy(answer = answer, ops = kept, own = own.filterKeys { it in alive }, lagging = lagging)
    }

    private fun lagging(s: PauseFile, answer: PauseAnswer, ids: Set<String>): List<OpenPause> {
        val now = clock.wallMs() * US_PER_MS
        return pauses(s, live = false).filter { it.id in ids }.mapNotNull { p ->
            val span = p.after.lastOrNull { it.endUs > now && it.endUs <= answer.nowUs }
            // 画面で早めに再開されていれば、答えの止めた時間にも無い
            val held = span != null && p.kinds.all { kind -> answer.spans[kind].orEmpty().any { span.endUs - 1 in it } }
            span?.takeIf { held }?.let { OpenPause(p.id, p.kinds, it) }
        }
    }

    /** その停止の端のうち、この携帯で押して書いた物。 */
    private fun ownEdges(s: PauseFile, pauseId: String, live: Boolean): Set<Long> {
        val pressed = s.ops.filter { it.pauseId == pauseId }.flatMap { op ->
            when (val act = act(op, live)) {
                is PauseAct.Start -> listOf(act.span.startUs, act.span.endUs)
                is PauseAct.Extend -> listOf(act.atUs, act.endUs)
                is PauseAct.Resume -> listOf(act.atUs)
            }
        }
        return s.own[pauseId]?.edges.orEmpty() + pressed
    }

    private fun resumedAt(s: PauseFile, pauseId: String): Long? {
        val last = s.ops.lastOrNull { it.pauseId == pauseId } ?: return s.own[pauseId]?.resumedAtUs
        return (act(last, live = false) as? PauseAct.Resume)?.atUs
    }

    private fun skewWhenPressed(op: PauseOp, answer: PauseAnswer): Long? =
        if (sameBoot(op) && answer.monoMs >= op.monoMs) {
            answer.nowUs / US_PER_MS - (op.atMs + answer.monoMs - op.monoMs)
        } else {
            op.skewMs
        }

    @Synchronized
    fun acceptedIds(): Set<String> = state.ops.filter { it.accepted }.map { it.id }.toSet()

    // ---------------------------------------------------------------- 読み直し（取り決めの 7）

    /** さかのぼって読み直す始まり。無ければ null */
    @Synchronized
    fun rereadFrom(reader: PauseReread): Long? = state.reread[reader]

    /** 読み直しを終えた。読んでいる間に別の読み直しが入っていれば（[fromUs] と違えば）残す。 */
    @Synchronized
    fun rereadDone(reader: PauseReread, fromUs: Long) {
        if (state.reread[reader] == fromUs) update { it.copy(reread = it.reread - reader) }
    }

    /**
     * 送ったが、止めた時間の物として S-01 が入れなかった記録。こちらの控えでは止めていない（知る前に終わった・時計がずれている）
     * 事があるので、次に答えを聞いた後に読み直す。**ここでは知らせない** —— すぐ読み直すと、同じ答えで送り直し続ける。
     */
    @Synchronized
    fun notStored(items: List<IngestRequest>) {
        val now = clock.wallMs() * US_PER_MS
        val marks = items.mapNotNull { req -> unstoredKey(req)?.let { it to req.id } }
        val again = items.filter { !hits(it) }.flatMap { req ->
            val at = java.time.Instant.parse(req.eventTime).toMicros()
            val tries = retries.merge(req.logicalSource to at, 1, Int::plus) ?: 1
            PauseReread.entries.filter { tries <= MAX_RETRIES && req.logicalSource in it.sources }
                .map { it to minOf(at, now) }
        }.groupBy({ it.first }, { it.second }).mapValues { (_, at) -> at.min() }
        update(notify = false) { s ->
            val reread = PauseReread.entries
                .mapNotNull { r -> listOfNotNull(s.reread[r], again[r]).minOrNull()?.let { r to it } }.toMap()
            s.copy(reread = reread, unstored = s.unstored + marks)
        }
    }

    /** 同じ物を何度まで読み直すか（起動している間だけ数える）。 */
    private val retries = HashMap<Pair<String, Long>, Int>()

    /** S-01 が入れなかった物の印（内容の指紋 → 記録の識別子）。 */
    @Synchronized
    fun unstored(): Map<String, String> = state.unstored

    /** 積み直した。積み直した後にまた入らなかった分（記録の識別子が違う）は残す。 */
    @Synchronized
    fun stored(marks: Map<String, String>) {
        if (marks.isEmpty()) return
        update(notify = false) { s -> s.copy(unstored = s.unstored.filter { marks[it.key] != it.value }) }
    }

    fun lostNotified() {
        lost = false
    }

    // ---------------------------------------------------------------- 中身

    fun addListener(listener: () -> Unit) {
        synchronized(listeners) { listeners += listener }
    }

    fun removeListener(listener: () -> Unit) {
        synchronized(listeners) { listeners -= listener }
    }

    private class Pause(
        val id: String,
        val kinds: List<PauseKind>,
        /** 答えに入っている、この停止の時間 */
        val before: List<PauseSpan>,
        /** 操作を当てた後の時間 */
        val after: List<PauseSpan>,
        /** 操作があるか（無ければ答えのまま） */
        val touched: Boolean,
    )

    private fun pauses(s: PauseFile, live: Boolean): List<Pause> {
        val open = (s.lagging + s.answer?.open.orEmpty()).associateBy { it.pauseId }
        val ops = s.ops.groupBy { it.pauseId }
        val untouched = open.values.filter { it.pauseId !in ops }
            .map { Pause(it.pauseId, it.kinds, listOf(it.span), listOf(it.span), touched = false) }
        return untouched + ops.map { (id, all) ->
            val known = open[id]
            val started = all.any { it.action == PauseAction.START }
            val acts = all.map { act(it, live) }
            when {
                started -> Pause(id, all.first().kinds, listOfNotNull(known?.span), replayPause(acts), touched = true)
                known != null ->
                    Pause(id, known.kinds, listOf(known.span), replayFrom(known.span, acts), touched = true)
                else -> {
                    // もう終わった事になっている停止への操作。押した時に見えていた時間に当て、変わった所だけを直す
                    val base = all.first().base
                    val result = base?.let { replayFrom(it, acts) }.orEmpty()
                    val earliest = acts.minOf { it.atUs }
                    val before = listOfNotNull(base)
                    Pause(
                        id, all.first().kinds,
                        before = subtractSpans(before, result),
                        after = subtractSpans(result, listOf(PauseSpan(Long.MIN_VALUE, earliest))),
                        touched = true,
                    )
                }
            }
        }
    }

    private fun replayFrom(base: PauseSpan, acts: List<PauseAct>) =
        replayPause(listOf(PauseAct.Start(base.startUs, base)) + acts)

    private fun spansOf(s: PauseFile): Map<PauseKind, List<PauseSpan>> {
        val pauses = pauses(s, live = false)
        return PauseKind.entries.associateWith { kind ->
            val of = pauses.filter { kind in it.kinds }
            val fixed = s.answer?.spans?.get(kind).orEmpty()
            mergeSpans(subtractSpans(fixed, of.filter { it.touched }.flatMap { it.before }) + of.flatMap { it.after })
        }
    }

    private fun act(raw: PauseOp, live: Boolean): PauseAct {
        var op = frozen(raw)
        val wall = clock.wallMs()
        // 起動し直した後に、押した時刻が今より先に見える = どちらかの時計が狂っている。どちらかが分かるまでは
        // 「もう押した」とだけ扱う（止めた事も、再開した事も、効かせる）
        if (live && op.atMs > wall) op = op.copy(atMs = wall)
        val at = op.atMs * US_PER_MS
        return when (op.action) {
            PauseAction.START ->
                PauseAct.Start(at, PauseSpan(op.startMs?.times(US_PER_MS) ?: at, op.endMs!! * US_PER_MS))
            PauseAction.EXTEND -> PauseAct.Extend(at, op.endMs!! * US_PER_MS)
            PauseAction.RESUME -> PauseAct.Resume(at)
        }
    }

    /**
     * まだ送っていない操作の時刻を、押してから経った時間（単調時計）で計算し直す（取り決めの 9）。
     * 差が [CLOCK_OK_MS] までなら時計は合っているとみなし、押した時のまま —— S-01 も同じ幅を「合っている」とみなす。
     * 網での時刻合わせの数百ミリ秒で端を動かすと、再開した直後の記録が止めた時間に入ってしまう。
     */
    @Suppress("ReturnCount") // 直せない理由を 1 つずつ並べる
    private fun timed(op: PauseOp): PauseOp {
        if (!sameBoot(op)) {
            // 経った時間は分からない。押した時の時計が狂っていたと分かっていて、いまの時計が合っているなら、その差で直す
            val known = op.skewMs?.takeIf { abs(it) > CLOCK_WARN_MS } ?: return op
            val now = skewMs() ?: return op
            return if (abs(now) <= CLOCK_WARN_MS) shift(op, known) else op
        }
        val moved = clock.wallMs() - (clock.monoMs() - op.monoMs) - op.atMs
        return if (abs(moved) <= CLOCK_OK_MS) op else shift(op, moved)
    }

    private fun shift(op: PauseOp, ms: Long) =
        op.copy(atMs = op.atMs + ms, startMs = op.startMs?.plus(ms), endMs = op.endMs?.plus(ms), skewMs = null)

    private fun sameBoot(op: PauseOp) = sameBoot(op.monoMs, op.boot)

    private fun sameBoot(mono: Long, boot: Int?): Boolean {
        val now = clock.bootCount()
        return clock.monoMs() >= mono && (boot == null || now == null || boot == now)
    }

    /** サーバの時計の、いまの推し量り（同じ起動の間だけ）。 */
    private fun serverNowUs(): Long? = state.answer
        ?.takeIf { sameBoot(it.monoMs, it.boot) }
        ?.let { it.nowUs + (clock.monoMs() - it.monoMs) * US_PER_MS }

    /** 端ごとの「いま」（マイクロ秒）。この携帯で書いた端は [device]、ほかの端は [server] と比べる。 */
    private class Clocks(val own: Set<Long>, val device: Long, val server: Long) {
        fun at(edge: Long): Long = if (edge in own) device else server

        fun before(edge: Long): Boolean = at(edge) < edge
    }

    /**
     * その停止の端を比べる「いま」。**端を書いた時計のいま**と比べる —— 別の時計と比べると、時計のずれた携帯で、
     * 再開が効かない・終わった停止がまた始まる・延ばしたら止まらない、が起きる。
     *
     * この携帯で書いた端は、いまの壁時計と、**押した時の壁時計が飛ばずに進んでいたら**の両方で見る（どちらかで止まっていれば止める）。
     * 壁時計との差が [CLOCK_WARN_MS] までなら、どの時計も合っているとみなして壁時計を使う。
     */
    private fun clocks(pauseId: String): List<Clocks> {
        val wall = clock.wallMs()
        val answer = state.answer
        val server = answer?.let { serverGuessMs(it, wall) }
        val op = state.ops.lastOrNull { it.pauseId == pauseId }
        val carried = if (op != null) {
            op.takeIf(::sameBoot)?.let { frozen(it).atMs + clock.monoMs() - op.monoMs }
        } else {
            state.own[pauseId]?.skewMs?.let { skew -> server?.minus(skew) }
        }
        // 再起動で時計が、最後に答えを聞いた時より前へ戻った。時計が追いつくか、また聞けるまでは、聞いた時のまま
        val heard = answer?.takeIf { !sameBoot(it.monoMs, it.boot) }?.wallMs?.takeIf { it > wall }
        fun far(at: Long?) = at?.takeIf { abs(it - wall) > CLOCK_WARN_MS }
        val own = ownEdges(state, pauseId, live = true)
        return listOfNotNull(wall, far(carried), heard)
            .map { Clocks(own, it * US_PER_MS, (far(server) ?: wall) * US_PER_MS) }
    }

    /**
     * 再起動の後、壁時計が聞いた時より戻り、聞いた時のサーバの時計よりは後 = 進んでいた時計が直った。
     * 控えの「聞いた時」を直った時計に置き直す。直さないと、画面の停止がずれの分だけ長く続く。
     */
    private fun reanchor() {
        val answer = state.answer ?: return
        val wall = clock.wallMs()
        val fixed = !sameBoot(answer.monoMs, answer.boot) && wall < (answer.wallMs ?: wall)
        if (!fixed || wall * US_PER_MS < answer.nowUs) return
        val next = answer.copy(nowUs = wall * US_PER_MS, wallMs = wall)
        runCatching { update(notify = false) { it.copy(answer = next) } }
            .onFailure { log(Telemetry.line("pauses_not_saved", source = null, error = it.javaClass.simpleName)) }
    }

    /** サーバの時計の、いまの推し量り。起動が変わっていれば、壁時計の進みで見る（聞いた時より前へは戻さない）。 */
    private fun serverGuessMs(answer: PauseAnswer, wall: Long): Long {
        val same = sameBoot(answer.monoMs, answer.boot)
        val passed = if (same) clock.monoMs() - answer.monoMs else maxOf(0, wall - (answer.wallMs ?: wall))
        return answer.nowUs / US_PER_MS + passed
    }

    /** 送った後は、送った時刻のまま。 */
    private fun frozen(op: PauseOp) = if (op.sent && !op.clockSkew) op else timed(op)

    /** [reopen] が真なら、止めていたつもりの過ぎた時間が止めていない事になった分を、読み直しに積む。 */
    private fun update(reopen: Boolean = false, notify: Boolean = true, change: (PauseFile) -> PauseFile) {
        synchronized(this) {
            var next = change(state)
            if (reopen) next = next.copy(reread = rereads(state, next))
            if (next != state) {
                save(next)
                state = next
            }
        }
        if (notify) synchronized(listeners) { listeners.toList() }.forEach { it() }
    }

    private fun rereads(old: PauseFile, new: PauseFile): Map<PauseReread, Long> {
        val now = clock.wallMs() * US_PER_MS
        val before = spansOf(old)
        val after = spansOf(new)
        return PauseReread.entries.mapNotNull { reader ->
            val opened = subtractSpans(before[reader.kind].orEmpty(), after[reader.kind].orEmpty())
                .firstOrNull { it.startUs < now }?.startUs
            listOfNotNull(opened, new.reread[reader]).minOrNull()?.let { reader to it }
        }.toMap()
    }

    private fun load(): PauseFile {
        if (!file.exists()) return PauseFile()
        return try {
            JSON.decodeFromString<PauseFile>(file.readText())
        } catch (e: IOException) {
            unreadable(e)
        } catch (e: IllegalArgumentException) {
            unreadable(e)
        }
    }

    private fun unreadable(e: Exception): PauseFile {
        log(Telemetry.line("pauses_unreadable", source = null, error = e.javaClass.simpleName))
        file.renameTo(File(file.parentFile, "${file.name}.broken"))
        lost = true
        return PauseFile()
    }

    private fun save(next: PauseFile) {
        file.parentFile?.mkdirs()
        val tmp = File(file.parentFile, "${file.name}.tmp")
        FileOutputStream(tmp).use { out ->
            out.write(JSON.encodeToString(next).toByteArray(Charsets.UTF_8))
            // 押した直後に電源が切れても残るように、差し替える前に書き切る
            out.fd.sync()
        }
        if (!tmp.renameTo(file)) throw IOException("rename")
    }

    companion object {
        /** これまでの差は「時計は合っている」（S-01 の `TRANSIT` と同じ）。 */
        const val CLOCK_OK_MS: Long = 30_000L

        /** サーバとこれだけずれていたら本人に知らせる。 */
        const val CLOCK_WARN_MS: Long = 5 * 60_000L

        /** S-01 が `clock_skew` で断るずれ。 */
        const val MAX_SKEW_MS: Long = 60 * 60_000L

        /** S-01 は、`at` が `sent_at` よりこれだけ先なら断る。 */
        private const val FUTURE_MS: Long = 60_000L

        /** S-01 が入れなかった同じ物を、読み直す回数の上限（控えの食い違いが解けない時に、送り続けない） */
        private const val MAX_RETRIES = 5

        private val JSON = Json { ignoreUnknownKeys = true }

        @Volatile
        private var shared: PauseStore? = null

        /** 画面・収集・知らせは同じプロセスで同じ控えを使う（別々に開くと、片方の書き込みがもう片方を消す）。 */
        fun of(context: Context): PauseStore = synchronized(this) {
            // クラウドの写しから別の携帯に戻さない（操作はこの携帯で押した物）
            val file = File(context.applicationContext.noBackupFilesDir, "pauses.json")
            shared?.takeIf { it.file == file } ?: PauseStore(
                file,
                AndroidDeviceClock(context.applicationContext),
                log = { android.util.Log.w("ashiato", it) },
            ).also { shared = it }
        }
    }
}
