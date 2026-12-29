// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.time.Instant
import java.util.UUID
import kotlin.math.abs
import kotlin.random.Random

/**
 * 止める時間を、時刻の境目・圏外・応答の取りこぼし・立て直し・再起動・画面と携帯の操作の入れ替わりを乱数で混ぜて回す（issue #612）。
 */
class PauseTimelineTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val base = Instant.parse("2026-12-28T00:00:00Z").toEpochMilli()

    private class Notices : PauseNotices {
        val refused = mutableListOf<PauseOp>()
        override fun refused(ops: List<PauseOp>) {
            refused += ops
        }
        override fun clockHeld() = Unit
        override fun clockOff(skewMs: Long?) = Unit
        override fun lost() = error("lost")
        override fun serverOld(old: Boolean) = Unit
    }

    /** 携帯 1 台と S-01。`trueMs` が本当の時刻、携帯の壁時計は `offset` だけずれる。 */
    private inner class World(val rnd: Random, val file: File) {
        val clock = FakeDeviceClock(wall = base, mono = 1_000)
        var trueMs = base
        val server = PauseModelServer { trueMs }
        val notices = Notices()
        var online = true
        var loseAnswer = false
        var store = PauseStore(file, clock)
        var sync = newSync()
        val webPauses = mutableListOf<String>()
        val used = ArrayList<Instant>()
        var windowEnd = base
        val queue = ArrayList<Instant>()
        val arrived = HashSet<Instant>()
        var heldBack = 0

        fun newSync(): PauseSync {
            val get = { _: String -> if (online) server.get() else gone }
            return PauseSync(store, ::post, get, { "user" }, "phone", clock, notices)
        }

        private val gone = Outcome.Unreachable("test")

        private fun post(body: String): Outcome {
            if (!online) return gone
            val res = server.post(body)
            return if (loseAnswer && rnd.nextInt(3) == 0) gone else res
        }

        fun advance(ms: Long) {
            clock.advance(ms)
            trueMs += ms
        }

        fun restart(reboot: Boolean) {
            if (reboot) {
                val gap = rnd.nextLong(20_000)
                clock.reboot(gap)
                trueMs += gap
            }
            store = PauseStore(file, clock)
            sync = newSync()
        }

        /** アプリ利用の読み手と同じ形: 読むのは止めていない時だけ。窓の分を、止めた時間を除いて積む */
        fun read() {
            if (store.isPaused(KIND)) return
            val from = store.rereadFrom(PauseReread.USAGE_EVENTS)
            val begin = minOf(windowEnd, from?.let { it / US_PER_MS } ?: windowEnd)
            queue += used.filter { it.toEpochMilli() in begin until clock.wall && !hits(it) }
                .filter { it !in queue && it !in arrived }
            windowEnd = clock.wall
            if (from != null) store.rereadDone(PauseReread.USAGE_EVENTS, from)
        }

        fun crossEdge() {
            val edge = store.nextEdgeMs()?.takeIf { it - clock.wall < 600_000 } ?: return
            advance(edge - clock.wall - 1)
            used += Instant.ofEpochMilli(edge - 1)
            advance(1)
            used += Instant.ofEpochMilli(edge)
        }

        fun hits(at: Instant) = store.hits(APP_USAGE_LOGICAL_SOURCE, at, JsonObject(emptyMap()))

        /** 送る契機: 操作 → 記録。S-01 は、いま止めている時間の記録を受理と答えて捨てる */
        fun send() {
            sync.sync()
            if (!online) return
            if (APP_USAGE_LOGICAL_SOURCE in store.heldSources()) {
                heldBack += queue.size
                return
            }
            for (at in queue) if (server.spans(KIND).none { at.toMicros() in it }) arrived += at
            queue.clear()
        }

        fun press() {
            val end = clock.wall + minutes(1, 90)
            val view = store.views().randomOrNull(rnd)
            when {
                view == null || rnd.nextInt(3) == 0 -> {
                    val later = rnd.nextInt(3) == 0
                    val start = if (later) clock.wall + minutes(1, 30) else null
                    val kinds = listOf(KIND) + PauseKind.entries.filter { rnd.nextInt(4) == 0 }
                    store.start(kinds, start, (start ?: clock.wall) + end - clock.wall)
                }
                rnd.nextBoolean() -> store.resume(view)
                else -> store.extend(view, view.span.endUs / US_PER_MS + minutes(1, 40))
            }
        }

        fun web() {
            val open = server.open().randomOrNull(rnd)
            when {
                open == null || rnd.nextInt(3) == 0 -> {
                    val start = if (rnd.nextInt(3) == 0) trueMs + minutes(1, 30) else null
                    val id = UUID(rnd.nextLong(), rnd.nextLong()).toString()
                    server.web("start", id, listOf(KIND), start, (start ?: trueMs) + minutes(1, 90))
                }
                rnd.nextBoolean() -> server.web("resume", open.pauseId)
                else -> server.web("extend", open.pauseId, endMs = open.span.endUs / US_PER_MS + minutes(1, 40))
            }
        }

        fun minutes(from: Int, to: Int) =
            rnd.nextInt(from, to) * 60_000L + if (rnd.nextInt(4) == 0) 0 else rnd.nextLong(60_000)
    }

    private fun sameAsServer(seed: Int, w: World) {
        for (kind in PauseKind.entries) {
            assertEquals("seed $seed ${kind.wire}", w.server.spans(kind), w.store.spans(kind))
        }
        val open = w.server.open().map { it.pauseId to it.span }.toSet()
        assertEquals("seed $seed", open, w.store.views().map { it.pauseId to it.span }.toSet())
    }

    /** 時計が合っていれば、最後に残る記録は「止めていない時間の全部」とちょうど同じ。 */
    @Test
    fun `止めていない時間の記録を1件も失わず 止めた時間の記録を1件も入れない`() {
        var pausedReads = 0
        var held = 0
        var dropped = 0
        for (seed in 1..SEEDS) {
            val rnd = Random(seed)
            val w = World(rnd, File(tmp.root, "$seed.json"))
            w.loseAnswer = seed % 2 == 0
            repeat(120) {
                w.advance(w.minutes(0, 12) / if (rnd.nextInt(3) == 0) 60 else 1 + rnd.nextInt(3))
                w.used += Instant.ofEpochMilli(w.clock.wall)
                when (rnd.nextInt(12)) {
                    0, 1 -> w.press()
                    2, 3 -> w.web()
                    4, 5 -> w.online = !w.online
                    6 -> w.restart(reboot = false)
                    7 -> w.restart(reboot = true)
                }
                // 境目ちょうどの出来事
                w.crossEdge()
                if (w.store.isPaused(KIND)) pausedReads++
                if (rnd.nextBoolean()) w.read()
                if (rnd.nextBoolean()) w.send()
            }
            w.online = true
            w.loseAnswer = false
            w.send()
            sameAsServer(seed, w)
            // 残りの停止が全部終わるまで進めて、取り残しを読む
            repeat(3) {
                w.advance(12 * 3_600_000L)
                w.send()
                w.read()
                w.send()
            }
            assertTrue("seed $seed: ${w.server.refusals}", w.notices.refused.isEmpty() && w.store.unsentOps().isEmpty())
            val stopped = w.server.spans(KIND)
            val want = w.used.filter { at -> stopped.none { at.toMicros() in it } }.toSet()
            // 後から届いた停止が隠す分は、S-01 の側で見えなくなる
            assertEquals("seed $seed", want, w.arrived.filter { at -> stopped.none { at.toMicros() in it } }.toSet())
            held += w.heldBack
            dropped += w.used.size - want.size
        }
        // 乱数が、見たい場面を踏んでいる
        assertTrue("$pausedReads $held $dropped", pausedReads > SEEDS * 10 && held > SEEDS && dropped > SEEDS * 5)
    }

    /** 携帯だけで押している間は、つながらなくても、後で全部届いた S-01 と同じ時間を止めている。 */
    @Test
    fun `圏外で押した操作だけで 届いた後のサーバと同じ時間を止める`() {
        for (seed in 1..SEEDS) {
            val rnd = Random(seed)
            val w = World(rnd, File(tmp.root, "off$seed.json"))
            w.online = false
            repeat(30) {
                w.advance(w.minutes(0, 25))
                if (rnd.nextInt(3) == 0) w.press()
                if (rnd.nextInt(6) == 0) w.restart(reboot = rnd.nextBoolean())
                w.sync.sync()
            }
            val before = PauseKind.entries.associateWith(w.store::spans)
            w.online = true
            w.sync.sync()
            assertEquals("seed $seed", before, PauseKind.entries.associateWith(w.server::spans))
            sameAsServer(seed, w)
        }
    }

    /** 時計が飛んでも、止めた長さの間は（同じ起動の中で）止まり続け、操作は必ず届くか本人に知らせる。 */
    @Test
    fun `時計が飛んでも止まり続け 操作が端末に取り残されない`() {
        val minute = 60_000L
        val jumps = listOf(0, 5_000, -20_000, 15 * minute, -15 * minute, 120 * minute, -120 * minute, 4_320 * minute)
        var total = 0
        for (seed in 1..SEEDS) {
            val rnd = Random(seed)
            val w = World(rnd, File(tmp.root, "clock$seed.json"))
            w.sync.sync()
            w.clock.wall = w.trueMs + jumps.random(rnd)
            w.online = rnd.nextBoolean()
            if (rnd.nextBoolean()) w.sync.sync()
            val length = w.minutes(20, 120)
            val end = w.trueMs + length
            var watched = 0
            w.store.start(listOf(KIND), null, w.clock.wall + length)
            var left = length
            while (left > 60_000) {
                val step = minOf(left - 60_000, w.minutes(1, 9))
                w.advance(step)
                left -= step
                if (rnd.nextInt(3) == 0) w.clock.wall = w.trueMs + jumps.random(rnd)
                if (rnd.nextInt(4) == 0) w.online = !w.online
                if (rnd.nextInt(4) == 0) w.restart(reboot = false)
                if (rnd.nextBoolean()) w.sync.sync()
                // ずれた時計のまま届いた停止は、端がずれの分だけ動く（取り決めの「直すのは並べる順だけ」）
                // 届かなくても、送ろうとした時に端は決まる（以後は変えられない）
                val unsent = w.store.unsentOps().filter { it.sent }.mapNotNull { it.endMs }
                val ends = w.server.spans(KIND).map { it.endUs / US_PER_MS } + unsent
                val moved = ends.any { abs(it - end) > PauseStore.CLOCK_OK_MS }
                if (!moved) assertTrue("seed $seed 残り $left", w.store.isPaused(KIND)).also { watched++ }
            }
            total += watched
            w.clock.wall = w.trueMs
            w.online = true
            repeat(3) { w.sync.sync() }
            assertTrue("seed $seed ${w.store.unsentOps()} ${w.server.refusals}", w.store.unsentOps().isEmpty())
            sameAsServer(seed, w)
            w.advance(4 * 86_400_000L)
            w.sync.sync()
            assertTrue("seed $seed 再開しない", !w.store.isPaused(KIND))
        }
        assertTrue("$total", total > SEEDS * 5)
    }

    /**
     * 時計がずれたままの携帯では、携帯で押した停止は携帯の時計だけで決まる。押した通りに止まり・再開し、
     * 終わった停止がまた始まらない（控えの止めた時間でもないのに休むと、その間の位置は二度と取れない）。
     */
    @Test
    fun `時計がずれたままでも 押した通りに止まり 再開する`() {
        var resumed = 0
        for (seed in 1..SEEDS) {
            val rnd = Random(seed)
            val w = World(rnd, File(tmp.root, "skew$seed.json"))
            w.clock.wall = w.trueMs + listOf(-180, -40, -10, 10, 40, 180).random(rnd) * 60_000L
            repeat(80) {
                w.advance(w.minutes(0, 20))
                if (rnd.nextInt(4) == 0) w.online = !w.online
                if (rnd.nextInt(8) == 0) w.restart(reboot = false)
                if (rnd.nextInt(3) == 0) w.press()
                if (rnd.nextInt(3) == 0) w.sync.sync()
                // 同じミリ秒に続けて押した操作は、1 ミリ秒ずつ後に置かれる
                w.advance(10)
                val stopped = w.store.spans(KIND).any { w.clock.wall * US_PER_MS in it }
                assertEquals("seed $seed", stopped, w.store.isPaused(KIND))
                if (rnd.nextInt(6) == 0 && stopped) {
                    w.store.views().filter { it.active && KIND in it.kinds }.forEach(w.store::resume)
                    assertTrue("seed $seed 再開しない", !w.store.isPaused(KIND))
                    resumed++
                }
            }
        }
        assertTrue("$resumed", resumed > SEEDS)
    }

    /**
     * 時計がずれたままの携帯と画面が同じ停止を動かしても、休んでいる間はその停止が必ず一覧に出て、携帯で再開できる。
     * 携帯が触っていない画面の停止は、本当の時刻のとおりに休み、境目で必ず起きる。
     */
    @Suppress("CyclomaticComplexMethod") // 乱数で混ぜる物を 1 つずつ並べる
    @Test
    fun `時計がずれたまま画面と混ぜても 休んでいる間は再開できる`() {
        var resumed = 0
        var webOnly = 0
        for (seed in 1..SEEDS) {
            val rnd = Random(seed)
            val w = World(rnd, File(tmp.root, "mix$seed.json"))
            w.clock.wall = w.trueMs + listOf(-180, -40, -10, 10, 40, 180).random(rnd) * 60_000L
            val touched = HashSet<String>()
            repeat(80) {
                w.advance(w.minutes(0, 20))
                if (rnd.nextInt(4) == 0) w.online = !w.online
                if (rnd.nextInt(8) == 0) w.restart(reboot = rnd.nextBoolean())
                if (rnd.nextInt(3) == 0) w.web()
                if (rnd.nextInt(4) == 0) w.press()
                touched += w.store.unsentOps().map { it.pauseId }
                w.sync.sync()
                w.advance(10)
                val open = w.store.views().filter { it.active && KIND in it.kinds }
                assertEquals("seed $seed", open.isNotEmpty(), w.store.isPaused(KIND))
                if (w.online && touched.isEmpty()) {
                    val now = w.server.spans(KIND).any { w.trueMs * US_PER_MS in it }
                    assertEquals("seed $seed", now, w.store.isPaused(KIND))
                    val edge = w.server.open().map { it.span }.flatMap { listOf(it.startUs, it.endUs) }
                        .filter { it > w.trueMs * US_PER_MS }.minOrNull()
                    val left = w.store.nextEdgeMs()?.minus(w.clock.wall)
                    assertEquals("seed $seed", edge?.let { it / US_PER_MS - w.trueMs }, left)
                    webOnly++
                }
                if (rnd.nextInt(6) == 0 && open.isNotEmpty()) {
                    open.forEach(w.store::resume)
                    touched += open.map { it.pauseId }
                    assertTrue("seed $seed 再開しない", !w.store.isPaused(KIND))
                    w.sync.sync()
                    // 圏外なら、画面で別に止めた・延ばした分をまだ知らない
                    if (w.online) assertTrue("seed $seed 届いたら戻った", !w.store.isPaused(KIND))
                    resumed++
                }
            }
        }
        assertTrue("$resumed $webOnly", resumed > SEEDS && webOnly > SEEDS)
    }

    /** 画面で始めた停止を、時計のずれた携帯で延ばしても、止まり続ける。終わった停止はまた始まらない。 */
    @Test
    fun `時計がずれた携帯で画面の停止を延ばしても 止まり続ける`() {
        val minute = 60_000L
        for (skew in listOf(-180, -40, -10, 10, 40, 180)) {
            for (extend in listOf(true, false)) {
                val w = World(Random(1), File(tmp.root, "extend$skew$extend.json"))
                w.clock.wall = w.trueMs + skew * minute
                w.server.web("start", UUID(1, 1).toString(), listOf(KIND), null, w.trueMs + 240 * minute)
                w.sync.sync()
                w.advance(5 * minute)
                // 延ばした端は、携帯の時計で書く
                val left = if (extend) 400 * minute else 235 * minute
                if (extend) w.store.extend(w.store.views().single(), w.clock.wall + left)
                repeat(120) {
                    val at = it * 5 * minute
                    // 延ばした端が前の終わりより早く見える携帯（遅れた時計）は、S-01 が長い方を取る
                    if (at < 235 * minute) assertTrue("$skew $extend $at", w.store.isPaused(KIND))
                    if (at >= left + 180 * minute || (!extend && at >= left)) {
                        assertTrue("$skew $extend $at 再開しない", !w.store.isPaused(KIND))
                    }
                    w.sync.sync()
                    w.advance(5 * minute)
                }
            }
        }
    }

    /** 画面で決めた停止は、時計のずれた携帯でも本当の時刻で止まり、携帯で再開できる。 */
    @Test
    fun `時計がずれた携帯も 画面の停止の間は止まる`() {
        val hour = 3_600_000L
        for (skew in listOf(-3 * hour, 40 * 60_000L, 3 * hour)) {
            val w = World(Random(1), File(tmp.root, "web$skew.json"))
            w.clock.wall = w.trueMs + skew
            w.server.web("start", UUID(1, skew).toString(), listOf(KIND), null, w.trueMs + 2 * hour)
            w.sync.sync()
            assertTrue(w.store.isPaused(KIND))
            w.advance(hour)
            assertTrue("$skew", w.store.isPaused(KIND))
            w.store.resume(w.store.views().single())
            assertTrue("$skew", !w.store.isPaused(KIND))
            w.sync.sync()
            assertTrue("$skew 届いた後", !w.store.isPaused(KIND))
        }
    }

    /** 電池が切れて時計が過去へ戻っても、止めたまま。時計が直って終わりを過ぎれば再開する。 */
    @Test
    fun `再起動で時計が過去へ戻っても 止まり続ける`() {
        val hour = 3_600_000L
        for (web in listOf(true, false)) {
            val w = World(Random(1), File(tmp.root, "past$web.json"))
            val end = w.trueMs + 8 * hour
            if (web) {
                w.server.web("start", UUID(1, 1).toString(), listOf(KIND), null, end)
            } else {
                w.store.start(listOf(KIND), null, end)
            }
            w.sync.sync()
            w.advance(hour)
            w.online = false
            w.restart(reboot = true)
            w.clock.wall = Instant.parse("2026-01-01T00:00:00Z").toEpochMilli()
            assertTrue("$web", w.store.isPaused(KIND))
            w.clock.wall = w.trueMs
            assertTrue("$web", w.store.isPaused(KIND))
            w.clock.wall = end
            assertTrue("$web", !w.store.isPaused(KIND))
        }
    }

    /** 進んでいた時計が、圏外の再起動で直っても、画面の停止の終わりに再開する。 */
    @Test
    fun `進んだ時計が再起動で直っても 終わりに再開する`() {
        val minute = 60_000L
        val w = World(Random(1), File(tmp.root, "fixed.json"))
        w.clock.wall = w.trueMs + 40 * minute
        w.server.web("start", UUID(1, 1).toString(), listOf(KIND), null, w.trueMs + 120 * minute)
        w.sync.sync()
        w.online = false
        w.advance(5 * minute)
        w.restart(reboot = true)
        w.clock.wall = w.trueMs
        // 起動し直した収集アプリは、すぐ見る
        assertTrue(w.store.isPaused(KIND))
        w.advance(114 * minute)
        assertTrue(w.store.isPaused(KIND))
        w.advance(minute)
        assertTrue(!w.store.isPaused(KIND))
    }

    /** 続けて押す間に時計が少し戻っても、送った後の答えが変わらない。 */
    @Test
    fun `続けて押した操作の順は 時刻合わせで入れ替わらない`() {
        for (sent in listOf(true, false)) {
            val w = World(Random(1), File(tmp.root, "order$sent.json"))
            w.store.start(listOf(KIND), null, w.clock.wall + 3_600_000)
            w.sync.sync()
            w.advance(1_800_000)
            w.store.extend(w.store.views().single(), w.clock.wall + 3 * 3_600_000)
            if (sent) w.sync.sync()
            w.advance(5_000)
            w.clock.wall -= 10_000
            w.store.resume(w.store.views().single())
            w.advance(20_000)
            assertTrue("$sent", !w.store.isPaused(KIND))
            w.sync.sync()
            assertTrue("$sent 送った後", !w.store.isPaused(KIND))
            sameAsServer(1, w)
        }
    }

    private companion object {
        const val SEEDS = 300
        val KIND = PauseKind.APP_USAGE
    }
}
