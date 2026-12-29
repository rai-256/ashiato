// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.time.Instant

/** 操作のやり取りの答えごとの扱い（取り決めの表）と、記録を送らずに待つ事。 */
class PauseSyncTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private class Phone(dir: File) : PauseNotices {
        val file = File(dir, "pauses.json")
        val clock = FakeDeviceClock(wall = Instant.parse("2026-12-28T00:00:00Z").toEpochMilli())
        var serverSkew = 0L
        val server = PauseModelServer { clock.wall + serverSkew }
        var post: (String) -> Outcome = server::post
        var get: () -> Outcome = server::get
        val posts = mutableListOf<String>()
        val store = PauseStore(file, clock)
        val refused = mutableListOf<PauseOp>()
        var held = 0
        var old: Boolean? = null
        private val send = { body: String ->
            posts += body
            post(body)
        }
        val sync = PauseSync(store, send, { get() }, { "user" }, "phone", clock, this)

        override fun refused(ops: List<PauseOp>) {
            refused += ops
        }
        override fun clockHeld() {
            held++
        }
        override fun clockOff(skewMs: Long?) = Unit
        override fun lost() = Unit
        override fun serverOld(old: Boolean) {
            this.old = old
        }
        fun stop(hours: Long = 1) = store.start(listOf(PauseKind.LOCATION), null, clock.wall + hours * 3_600_000)
        fun result(error: String) = { body: String ->
            val id = checkNotNull(Regex("\"id\":\"([^\"]+)\"").find(body)).groupValues[1]
            Outcome.Responded(400, """[{"id":"$id","duplicate":false,"accepted":false,"error":"$error"}]""")
        }
    }

    @Test
    fun `操作が不正と断られたら取り除いて知らせ 収集に戻る`() {
        val errors = "malformed invalid_kinds invalid_range past_start missing_device id_reused unknown_pause"
        for (error in errors.split(" ")) {
            val p = Phone(tmp.newFolder())
            p.stop()
            p.post = p.result(error)
            p.sync.sync()
            assertEquals(error, 1, p.refused.size)
            assertFalse(error, p.store.isPaused(PauseKind.LOCATION))
            assertTrue(p.store.heldSources().isEmpty())
        }
    }

    @Test
    fun `一時的な失敗と前のサーバと知らない答えでは 操作を残して止まり続ける`() {
        val answers = listOf<(String) -> Outcome>(
            { Outcome.Unreachable("timeout") },
            { Outcome.Responded(404, "") },
            { Outcome.Responded(500, "") },
            { Outcome.Responded(401, "") },
            { Outcome.Responded(200, "<html>") },
            Phone(tmp.newFolder()).result("something_new"),
        )
        for ((i, answer) in answers.withIndex()) {
            val p = Phone(tmp.newFolder())
            p.stop()
            p.post = answer
            p.get = { answer("[{\"id\":\"x\"}]") }
            repeat(2) { p.sync.sync() }
            assertTrue("$i", p.store.isPaused(PauseKind.LOCATION) && p.refused.isEmpty())
            assertEquals("$i", setOf(LOGICAL_SOURCE), p.store.heldSources())
            assertEquals("$i", if (i == 1) true else p.old, p.old)
            // 相手が直ったら、同じ操作がそのまま届く
            p.post = p.server::post
            p.get = p.server::get
            p.sync.sync()
            assertTrue("$i", p.store.unsentOps().isEmpty() && p.old == false)
            assertEquals(p.server.spans(PauseKind.LOCATION), p.store.spans(PauseKind.LOCATION))
            assertEquals("操作は 1 つの識別子で送り直す", 1, p.posts.map { it.substringBefore(",\"user_id") }.distinct().size)
        }
    }

    @Test
    fun `答えに置き換わるまで 受理された操作を端末から消さない`() {
        val p = Phone(tmp.newFolder())
        p.stop()
        p.get = { Outcome.Unreachable("timeout") }
        p.sync.sync()
        assertTrue(p.store.unsentOps().isEmpty())
        assertTrue("受理の後・答えの前", PauseStore(p.file, p.clock).isPaused(PauseKind.LOCATION))
    }

    @Test
    fun `時計が大きくずれた端末の停止は 端末の中で効き続け 直ったら届く`() {
        val p = Phone(tmp.newFolder())
        p.serverSkew = 3 * 3_600_000L
        p.stop(hours = 6)
        repeat(3) { p.sync.sync() }
        assertTrue(p.store.isPaused(PauseKind.LOCATION) && p.held == 1 && p.refused.isEmpty())
        assertEquals(setOf(LOGICAL_SOURCE), p.store.heldSources())
        p.clock.wall += p.serverSkew
        p.serverSkew = 0
        p.sync.sync()
        assertTrue(p.store.unsentOps().isEmpty())
        // 押した時刻は本当の時刻に直っている（3 時間前からの停止にならない）
        assertEquals(p.server.spans(PauseKind.LOCATION), p.store.spans(PauseKind.LOCATION))
        assertTrue(p.clock.wall * US_PER_MS - p.server.spans(PauseKind.LOCATION).single().startUs in 0..60_000_000L)
    }

    @Test
    fun `書けなければ止めた事にしない`() {
        val dir = tmp.newFolder()
        val blocked = File(dir, "file").apply { writeText("x") }
        val store = PauseStore(File(blocked, "pauses.json"), FakeDeviceClock())
        assertThrows(java.io.IOException::class.java) {
            store.start(listOf(PauseKind.LOCATION), null, FakeDeviceClock().wall + 1)
        }
        assertFalse(store.isPaused(PauseKind.LOCATION))
    }

    @Test
    fun `種類が欠けた答えと読めない答えは 残してある答えのまま`() {
        val p = Phone(tmp.newFolder())
        p.server.web("start", "w", PauseKind.entries, null, p.clock.wall + 3_600_000)
        p.sync.sync()
        for (body in listOf("", "{}", """{"now":"2026-12-28T00:00:00Z","kinds":[],"open":[]}""")) {
            p.get = { Outcome.Responded(200, body) }
            p.sync.sync()
            assertTrue(p.store.isPaused(PauseKind.MEDIA))
        }
    }

    /** 送る前に待つ記録が先頭に 1 束分を超えて溜まっていても、ほかの種類の記録は送られる。 */
    // Scenario: 届いていない停止の操作は、その種類の記録だけを待たせる
    @Test
    fun `届いていない操作の種類だけを送らずに待ち ほかの記録は送る`() {
        val outbox = testOutbox(tmp.newFolder())
        fun add(source: String, n: Int) = repeat(n) { i ->
            val fix = testFix(35.0, 139.0, 1f, Instant.parse("2026-12-28T00:00:00Z").plusSeconds(i.toLong()))
            val zone = java.time.ZoneId.of("Asia/Tokyo")
            outbox.add(fix.toIngestRequest("$source-$i", "u", "d", zone).copy(logicalSource = source))
        }
        add(LOGICAL_SOURCE, 700)
        add(APP_USAGE_LOGICAL_SOURCE, 700)
        var held = setOf(LOGICAL_SOURCE)
        val sent = mutableListOf<String>()
        val sender = Sender(outbox, { body ->
            val ids = Regex("\"id\":\"([^\"]+)\"").findAll(body).map { it.groupValues[1] }.toList()
            sent += ids
            Outcome.Responded(200, ids.joinToString(",", "[", "]") { """{"accepted":true}""" })
        }, IngestRequest.serializer(), dropPermanentlyRejected = true, heldSources = { held })
        repeat(5) { sender.flush() }
        assertEquals(700, sent.size)
        assertTrue(sent.all { it.startsWith(APP_USAGE_LOGICAL_SOURCE) })
        assertEquals(700, outbox.size())
        held = emptySet()
        repeat(5) { sender.flush() }
        assertEquals(0, outbox.size())
    }

    /** 1 件だけで送り直す記録（413 の後）も、止める操作を待つ種類なら待つ。 */
    @Test
    fun `1 件だけの送り直しも 届いていない操作を待つ`() {
        val outbox = testOutbox(tmp.newFolder())
        val fix = testFix(35.0, 139.0, 1f, Instant.parse("2026-12-28T00:00:00Z"))
        outbox.add(fix.toIngestRequest("a", "u", "d", java.time.ZoneId.of("Asia/Tokyo")))
        var held = emptySet<String>()
        var posts = 0
        val sender = Sender(outbox, {
            posts++
            Outcome.Responded(413, "")
        }, IngestRequest.serializer(), dropPermanentlyRejected = true, heldSources = { held })
        sender.flush()
        assertEquals(1, posts)
        held = setOf(LOGICAL_SOURCE)
        sender.flush()
        assertEquals(1, posts)
        held = emptySet()
        sender.flush()
        assertEquals(2, posts)
    }

    /** 聞いている間に受理された操作は、その答えに入っているとは限らない。次の答えまで残す。 */
    @Test
    fun `聞いている間に受理された操作を 古い答えで消さない`() {
        val clock = FakeDeviceClock()
        val server = PauseModelServer { clock.wall }
        val store = PauseStore(File(tmp.newFolder(), "pauses.json"), clock)
        val old = checkNotNull(parsePauses((server.get() as Outcome.Responded).body, clock))
        val before = store.acceptedIds()
        store.start(listOf(PauseKind.LOCATION), null, clock.wall + 3_600_000)
        store.markAccepted(checkNotNull(store.nextToSend()).id)
        store.answered(old, before)
        assertTrue(store.isPaused(PauseKind.LOCATION))
        store.answered(old, store.acceptedIds())
        assertTrue(!store.isPaused(PauseKind.LOCATION))
    }
}
