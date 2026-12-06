// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.time.Instant
import java.time.ZoneId

/** CH34: 携帯の束をバイト数でも切り、413 を割って次の契機で送る（design D2・D3・D5・D9）。 */
class Ch34SenderTest {
    @get:Rule val tmp = TemporaryFolder()

    private val limit = 1_048_576

    private fun base(id: String, raw: String? = null): IngestRequest =
        testFix(35.681236, 139.767125, 10f, Instant.parse("2026-09-08T02:00:00Z"))
            .toIngestRequest(id, "user-1", "device-1", ZoneId.of("Asia/Tokyo"))
            .let { if (raw == null) it else it.copy(raw = raw) }

    /** 直列化した 1 件が `target` バイトになるよう `raw` を ASCII で埋めた行 */
    private fun row(id: String, target: Int): IngestRequest {
        val empty = ingestJson.encodeToString(IngestRequest.serializer(), base(id, "")).encodeToByteArray().size
        return base(id, "x".repeat(target - empty))
    }

    private class Fake(val reply: (Int, String) -> Outcome) : Transport {
        val bodies = mutableListOf<String>()
        override fun post(bodyJson: String): Outcome {
            bodies += bodyJson
            return reply(bodies.size, bodyJson)
        }

        fun sizes() = bodies.map { count(it) }
        fun ids() = bodies.map { ids(it) }
    }

    private companion object {
        fun count(body: String) = (Json.parseToJsonElement(body) as JsonArray).size
        fun ids(body: String) = (
            Json.parseToJsonElement(
                body
            ) as JsonArray
            ).map { it.jsonObject["id"]!!.jsonPrimitive.content }
        fun bytes(body: String) = body.encodeToByteArray().size
        fun accepted(body: String) = Outcome.Responded(
            200,
            (1..count(body)).joinToString(",", "[", "]") { """{"accepted":true}""" }
        )
        val tooLarge = Outcome.Responded(413, "")
    }

    private fun sender(outbox: Outbox<IngestRequest>, t: Transport, log: (String) -> Unit = {}) =
        Sender(outbox, t, IngestRequest.serializer(), dropPermanentlyRejected = true, log = log)

    // Scenario: 携帯で大きな記録が並んでも、1 回に送る本文は束の上限以下である
    @Test
    fun `400KBの行5件と小さな行で どの本文も束の上限以下で受理されたぶん取り除かれる`() {
        val outbox = testOutbox(tmp.newFolder())
        repeat(5) { outbox.add(row("big-$it", 400_000)) }
        repeat(5) { outbox.add(base("small-$it")) }
        val t = Fake { _, b -> accepted(b) }
        val s = sender(outbox, t)
        var guard = 0
        while (outbox.size() > 0 && guard++ < 20) s.flush()

        assertEquals(0, outbox.size())
        assertTrue("束が複数に割れていない: ${t.sizes()}", t.bodies.size >= 3)
        t.bodies.forEach { assertTrue("本文 ${bytes(it)} バイトが束の上限を超える", bytes(it) <= limit) }
        assertEquals(10, t.ids().flatten().toSet().size)
    }

    // Scenario: 携帯で多バイトの文字を含む記録は、UTF-8 のバイト数で測る
    @Test
    fun `日本語の文字の行で UTF-8 のバイト数が上限以下`() {
        val outbox = testOutbox(tmp.newFolder())
        // 1 行 = 約 300,000 バイト（100,000 文字）。文字数で数えると 1 本に 10 件載って 3 MB になる
        repeat(8) { outbox.add(base("jp-$it", "あ".repeat(100_000))) }
        val t = Fake { _, b -> accepted(b) }
        val s = sender(outbox, t)
        var guard = 0
        while (outbox.size() > 0 && guard++ < 20) s.flush()

        assertEquals(0, outbox.size())
        t.bodies.forEach {
            assertTrue("UTF-8 で ${bytes(it)} バイト", bytes(it) <= limit)
            assertTrue("文字数がバイト数より少ない（多バイトを含む）", it.length < bytes(it))
        }
        assertTrue(t.bodies.size >= 3)
    }

    // Scenario: 携帯で束の上限を超える 1 件は、その 1 件だけで送る
    @Test
    fun `先頭の1500000バイトの行を1件だけで送る`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("huge", 1_500_000))
        repeat(3) { outbox.add(base("after-$it")) }
        val t = Fake { _, b -> accepted(b) }
        val s = sender(outbox, t)
        s.flush()
        s.flush()

        assertEquals(listOf("huge"), t.ids()[0])
        assertTrue(bytes(t.bodies[0]) > limit)
        assertEquals(3, count(t.bodies[1]))
        assertEquals(0, outbox.size())
    }

    // Scenario: 携帯で本文が小さければ、今どおり 1 回に 200 件まで送る
    @Test
    fun `1KBの行500件で最初の要求は200件`() {
        val outbox = testOutbox(tmp.newFolder())
        repeat(500) { outbox.add(row("k-$it", 1_024)) }
        val t = Fake { _, b -> accepted(b) }
        sender(outbox, t).flush()

        assertEquals(200, t.sizes().first())
        assertEquals(300, outbox.size())
    }

    // Scenario: 携帯の生存信号・破棄の報告・原本の欠けの報告も、束の上限以下に切って送る
    @Test
    fun `生存信号と破棄の報告と原本の欠けの報告の送り手でも本文が上限以下`() {
        val huge = "y".repeat(400_000)
        val beatOutbox = testHeartbeatOutbox(tmp.newFolder())
        repeat(5) {
            beatOutbox.add(
                HeartbeatRequest(
                    id = "b-$it", userId = "user-1", logicalSource = "c01-location", deviceId = "device-1",
                    emittedAt = "2026-05-01T00:00:00Z", capturable = false, blockers = listOf(huge),
                    attempts = 1, successes = 0, raw = "{}",
                ),
            )
        }
        val beats = Fake { _, b -> accepted(b) }
        var guard = 0
        val beatSender = Sender(beatOutbox, beats, HeartbeatRequest.serializer())
        while (beatOutbox.size() > 0 && guard++ < 20) beatSender.flush()

        val dropOutbox = Outbox.inDir(tmp.newFolder(), DropReport.serializer()) {}
        repeat(5) {
            dropOutbox.add(
                DropReport(
                    id = "d-$it",
                    userId = "user-1",
                    logicalSource = "c01-location",
                    deviceId = "device-1",
                    reason = "age",
                    createdAt = "2026-05-01T00:00:00Z",
                    count = 1,
                    raw = huge,
                ),
            )
        }
        val drops = Fake { _, b -> accepted(b) }
        val dropSender = Sender(dropOutbox, drops, DropReport.serializer())
        guard = 0
        while (dropOutbox.size() > 0 && guard++ < 20) dropSender.flush()

        val missOutbox = Outbox.inDir(tmp.newFolder(), MediaMissingReport.serializer()) {}
        repeat(5) {
            missOutbox.add(
                MediaMissingReport(
                    id = "m-$it",
                    userId = "user-1",
                    deviceId = "device-1",
                    logicalSource = "c01-photo",
                    sha256 = "0".repeat(64),
                    reason = huge,
                    noticedAt = "2026-05-01T00:00:00Z",
                ),
            )
        }
        val miss = Fake { _, b -> accepted(b) }
        val missSender = Sender(missOutbox, miss, MediaMissingReport.serializer())
        guard = 0
        while (missOutbox.size() > 0 && guard++ < 20) missSender.flush()

        for (t in listOf(beats, drops, miss)) {
            assertTrue("束が割れていない: ${t.sizes()}", t.bodies.size >= 2)
            t.bodies.forEach { assertTrue("本文 ${bytes(it)} バイト", bytes(it) <= limit) }
            assertEquals(5, t.ids().flatten().size)
        }
    }

    // Scenario: 携帯で 413 で断られた束は、次の契機で件数とバイト数を半分以下にして送る
    @Test
    fun `200件の束の413の後の束は半分以下で前と同じでなく何も取り除かれない`() {
        val outbox = testOutbox(tmp.newFolder())
        repeat(300) { outbox.add(row("r-$it", 900)) }
        val t = Fake { n, b -> if (n == 1) tooLarge else accepted(b) }
        val s = sender(outbox, t)
        val first = s.flush()
        assertEquals(0, first.removed)
        assertEquals(300, outbox.size())
        s.flush()

        assertEquals(200, t.sizes()[0])
        assertTrue("件数 ${t.sizes()[1]}", t.sizes()[1] <= 100)
        assertTrue("バイト ${bytes(t.bodies[1])}", bytes(t.bodies[1]) <= bytes(t.bodies[0]) / 2)
        assertNotEquals(t.bodies[0], t.bodies[1])
    }

    /** 413 の次の束の件数の半分が、バイトの上限より先に効く並び（小さい行が先・大きい行が後ろ。review/code.md R2 (a)） */
    @Test
    fun `小さい行150件の後に大きい行50件の束の413の後 次の束は件数の半分以下`() {
        val outbox = testOutbox(tmp.newFolder())
        repeat(150) { outbox.add(row("s-$it", 600)) }
        repeat(50) { outbox.add(row("b-$it", 5_000)) }
        val t = Fake { _, _ -> tooLarge }
        val s = sender(outbox, t)
        s.flush()
        s.flush()

        assertEquals(200, t.sizes()[0])
        assertTrue("件数 ${t.sizes()[1]}", t.sizes()[1] <= 100)
        assertTrue("バイト ${bytes(t.bodies[1])}", bytes(t.bodies[1]) <= bytes(t.bodies[0]) / 2)
    }

    /** 413 の次の束のバイトの半分が、覚えた上限（下限 65,536）より先に効く並び（大きい行が先。review/code.md R2 (b)） */
    @Test
    fun `大きい行2件の後に小さい行10件の束の413の後 次の束はバイトの半分以下`() {
        val outbox = testOutbox(tmp.newFolder())
        repeat(2) { outbox.add(row("b-$it", 20_000)) }
        repeat(10) { outbox.add(row("s-$it", 1_000)) }
        val t = Fake { _, _ -> tooLarge }
        val s = sender(outbox, t)
        s.flush()
        s.flush()

        assertEquals(12, t.sizes()[0])
        assertTrue(bytes(t.bodies[0]) / 2 < 65_536)
        val half = bytes(t.bodies[0]) / 2
        assertTrue("バイト ${bytes(t.bodies[1])} > $half", bytes(t.bodies[1]) <= half)
        assertTrue("件数 ${t.sizes()[1]}", t.sizes()[1] <= 6)
    }

    // Scenario: 携帯で 413 の次の束で、先頭の 1 件が断られた束の半分を超えるときは、その 1 件だけを送る
    /** 413 の次の束で、先頭の 1 件だけで断られた束の半分を超えるときは、その 1 件だけを送る（design D14・R3） */
    @Test
    fun `413の次の束で先頭の1件が半分を超えるときはその1件だけを送り 断られたら後ろを送る`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("head", 900_000))
        outbox.add(row("tail", 100_000))
        val t = Fake { _, _ -> tooLarge }
        val s = sender(outbox, t)
        s.flush()
        s.flush()
        s.flush()

        assertEquals(listOf("head", "tail"), t.ids()[0])
        assertEquals(listOf("head"), t.ids()[1])
        assertEquals(900_002, bytes(t.bodies[1]))
        assertEquals(listOf("tail"), t.ids()[2])
        assertEquals(2, outbox.size())
    }

    // Scenario: 携帯で小さな記録 1 件だけの束が 413 になっても、送らない印を付けない
    /** 束の下限以下の 1 件の束の 413 には、送らない印を付けない（大きさのせいでない 413。review/code.md R6・design D15） */
    @Test
    fun `どの要求にも413を返す送り先で 1件まで落ちても小さな記録に送らない印が付かず台帳にも載らない`() {
        val outbox = testOutbox(tmp.newFolder())
        repeat(3) { outbox.add(row("r-$it", 1_000)) }
        val ledger = TooLargeLedger(File(tmp.newFolder(), "too-large-held.json"))
        val t = Fake { _, _ -> tooLarge }
        val s = Sender(outbox, t, IngestRequest.serializer(), dropPermanentlyRejected = true, heldLedger = ledger)
        repeat(6) { s.flush() }

        assertTrue("1 件の束まで落ちていない: ${t.sizes()}", t.sizes().contains(1))
        for (i in 1 until t.bodies.size) assertNotEquals("$i 回目が前と同じ束", t.bodies[i - 1], t.bodies[i])
        assertEquals(0, s.tooLargeCount)
        assertEquals(0, ledger.count())
        assertEquals(3, outbox.size())
    }

    // Scenario: 携帯で契約の版で断られた記録に送らない印が付いても、更新の待ちは続く
    /** 契約の版で断られて飛ばしている行に送らない印が付いても、待つ理由から外さない（review/code.md R8） */
    @Test
    fun `版で断られた行が当たり直しで413になって送らない印が付いても 版の待ちは続く`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("old", 1_500_000))
        val t = Fake { n, _ ->
            if (n == 1) Outcome.Responded(200, """[{"accepted":false,"error":"unknown_field"}]""") else tooLarge
        }
        val s = sender(outbox, t)
        s.flush() // 版で断られて飛ばす
        assertTrue(s.lastContract.rejectedByVersion)
        s.flush() // 当たり直しで 1 件だけの束が 413 → 送らない印
        assertEquals(listOf("old"), t.ids()[1])
        assertEquals(1, s.tooLargeCount)
        s.flush()
        s.flush()

        assertTrue("未送信に残っている行で版の待ちを抜けた", s.lastContract.rejectedByVersion)
        assertEquals(2, t.bodies.size)
        assertEquals(1, outbox.size())
    }

    // Scenario: 携帯で 413 を返す送り先に、同じ束を 2 回続けて送らない
    @Test
    fun `どの要求にも413を返す送り先で4契機続けて 続いた2回の束が同じでない`() {
        val outbox = testOutbox(tmp.newFolder())
        repeat(200) { outbox.add(row("r-$it", 1_024)) }
        val t = Fake { _, _ -> tooLarge }
        val s = sender(outbox, t)
        repeat(4) { s.flush() }

        assertEquals(4, t.bodies.size)
        for (i in 1 until 4) assertNotEquals("$i 回目が前と同じ束", t.bodies[i - 1], t.bodies[i])
        assertEquals(200, outbox.size())
    }

    // Scenario: 携帯で 413 が続いても、束の上限は 65,536 バイトより下がらない
    @Test
    fun `413を10契機続けた後の受理された次の束は50件以上65536バイト以下`() {
        val outbox = testOutbox(tmp.newFolder())
        repeat(2_000) { outbox.add(row("r-$it", 1_024)) }
        val always413 = Fake { _, _ -> tooLarge }
        val ok = Fake { _, b -> accepted(b) }
        val switch = SwitchTransport(always413)
        val s2 = sender(outbox, switch)
        repeat(10) { s2.flush() }
        switch.target = ok
        s2.flush()
        s2.flush()

        assertEquals(2, ok.bodies.size)
        val next = ok.bodies[1]
        assertTrue("件数 ${count(next)}", count(next) >= 50)
        assertTrue("バイト ${bytes(next)}", bytes(next) <= 65_536)
    }

    private class SwitchTransport(var target: Transport) : Transport {
        override fun post(bodyJson: String): Outcome = target.post(bodyJson)
    }

    // Scenario: 携帯で 1 件でも断られる記録は、後ろの記録を止めない
    @Test
    fun `先頭1件の束の413の後 次の契機でその行を載せず後ろを載せる`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("head", 1_500_000))
        repeat(3) { outbox.add(base("tail-$it")) }
        val t = Fake { n, b -> if (n == 1) tooLarge else accepted(b) }
        val s = sender(outbox, t)
        s.flush()
        s.flush()
        s.flush()

        assertEquals(listOf("head"), t.ids()[0])
        assertEquals(listOf("tail-0", "tail-1", "tail-2"), t.ids()[1])
        assertEquals("後ろが送り切られた後は要求が出ない", 2, t.bodies.size)
        assertEquals(listOf("head"), outbox.snapshot().map { it.id })
    }

    // Scenario: 携帯で取り込み口の上限を超える 1 件は、送らずに後ろを送る
    @Test
    fun `1件で2097152バイトを超える行で要求が出ず後ろが送られる`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("over", 2_200_000))
        repeat(2) { outbox.add(base("tail-$it")) }
        val t = Fake { _, b -> accepted(b) }
        val lines = mutableListOf<String>()
        sender(outbox, t) { lines += it }.flush()

        assertEquals(1, t.bodies.size)
        assertEquals(listOf("tail-0", "tail-1"), t.ids()[0])
        assertEquals(listOf("over"), outbox.snapshot().map { it.id })
        assertTrue(lines.any { it.startsWith("kind=send_too_large_held ") && it.contains("source=") })
    }

    // Scenario: 携帯で送らない記録だけが残っても、送り直さない
    @Test
    fun `送らない行だけが残ったとき要求が出ない`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("over", 2_200_000))
        val t = Fake { _, b -> accepted(b) }
        val s = sender(outbox, t)
        repeat(3) { s.flush() }
        s.clearSkipped()
        s.flush()

        assertEquals(0, t.bodies.size)
        assertEquals(1, outbox.size())
    }

    // Scenario: 携帯で断られて飛ばしている記録の読み直しにも、送らない記録を載せない
    @Test
    fun `飛ばしている行と送らない行だけが残ったとき要求が飛ばしている行だけを載せる`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("over", 2_200_000))
        outbox.add(base("held"))
        val t = Fake { n, b ->
            if (n == 1) Outcome.Responded(200, """[{"accepted":false,"error":"unknown_source"}]""") else accepted(b)
        }
        val s = sender(outbox, t)
        s.flush() // held が断られて飛ばす印が付く。over は送らない印
        s.flush() // 先頭に残るのは飛ばしている行と送らない行だけ → 読み直しで held だけが載る

        assertEquals(listOf("held"), t.ids()[0])
        assertEquals(listOf("held"), t.ids()[1])
        assertEquals(listOf("over"), outbox.snapshot().map { it.id })
    }

    // Scenario: 携帯で起動し直すと、1 件で断られた記録をもう一度送る
    @Test
    fun `新しい Sender で1件で413になった行が再び要求に載る`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("head", 1_500_000))
        val first = Fake { _, _ -> tooLarge }
        val s = sender(outbox, first)
        s.flush()
        s.flush()
        assertEquals(1, first.bodies.size)

        val second = Fake { _, _ -> tooLarge }
        sender(outbox, second).flush()
        assertEquals(listOf("head"), second.ids().single())
    }

    @Test
    fun `捨てた行の送らない印は外れる`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("head", 1_500_000))
        val t = Fake { _, _ -> tooLarge }
        val s = sender(outbox, t)
        s.flush()
        assertEquals(1, s.tooLargeCount)
        s.forgetTooLarge(listOf("head"))
        assertEquals(0, s.tooLargeCount)
    }

    @Test
    fun `413 のログは件数 バイト数 413 を載せ 本文を載せない`() {
        val outbox = testOutbox(tmp.newFolder())
        repeat(3) { outbox.add(row("r-$it", 1_024)) }
        val lines = mutableListOf<String>()
        sender(outbox, Fake { _, _ -> tooLarge }) { lines += it }.flush()
        val line = lines.single { it.startsWith("kind=send_too_large ") }
        assertTrue(
            line,
            line.contains("count=3") && line.contains("bytes=") &&
                line.contains("error=413") && line.contains("source=")
        )
        assertTrue(line, !line.contains("35.68"))
    }

    // 定数は共有の材料と同じ（印なし。design D3）
    @Test
    fun `定数が docs contracts ingest-limits json の値と同じ`() {
        val f = generateSequence(File(System.getProperty("user.dir"))) { it.parentFile }
            .map { File(it, "docs/contracts/ingest-limits.json") }
            .firstOrNull { it.isFile } ?: error("docs/contracts/ingest-limits.json が見つからない")
        val j = Json.parseToJsonElement(f.readText()).jsonObject
        assertEquals(j["ingest_body_limit_bytes"]!!.jsonPrimitive.content.toInt(), INGEST_BODY_LIMIT_BYTES)
        assertEquals(j["batch_body_limit_bytes"]!!.jsonPrimitive.content.toInt(), BATCH_BODY_LIMIT_BYTES)
    }
}
