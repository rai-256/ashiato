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

/**
 * CH34 Task 11: 1 件だけの束の 413 は同じ 1 件で続けて 3 回で送らない印にし、印の記録は 24 時間ごとに 1 件だけで送り直す
 * （design D14・D15・D16（仮）・D17（仮））。偽の送り先と偽の時計で確かめる。
 */
class Ch34Single413Test {
    @get:Rule val tmp = TemporaryFolder()

    private var now = 1_000_000L
    private val day = 24L * 60 * 60 * 1000

    private fun base(id: String, raw: String? = null): IngestRequest =
        testFix(35.681236, 139.767125, 10f, Instant.parse("2026-09-08T02:00:00Z"))
            .toIngestRequest(id, "user-1", "device-1", ZoneId.of("Asia/Tokyo"))
            .let { if (raw == null) it else it.copy(raw = raw) }

    /** 直列化した 1 件が `target` バイトになるよう `raw` を ASCII で埋めた行 */
    private fun row(id: String, target: Int): IngestRequest {
        val empty = ingestJson.encodeToString(IngestRequest.serializer(), base(id, "")).encodeToByteArray().size
        return base(id, "x".repeat(target - empty))
    }

    /** 台本どおりに答え、尽きたら全部受理する。 */
    private class Script(vararg steps: Outcome) : Transport {
        val bodies = mutableListOf<String>()
        private val queue = ArrayDeque(steps.toList())
        override fun post(bodyJson: String): Outcome {
            bodies += bodyJson
            return queue.removeFirstOrNull() ?: accepted(bodyJson)
        }

        fun ids() = bodies.map { ids(it) }
    }

    private companion object {
        fun ids(body: String) = (Json.parseToJsonElement(body) as JsonArray)
            .map { it.jsonObject["id"]!!.jsonPrimitive.content }

        fun accepted(body: String) = Outcome.Responded(
            200,
            (1..ids(body).size).joinToString(",", "[", "]") { """{"accepted":true}""" }
        )

        val refused = Outcome.Responded(413, "")
        val server500 = Outcome.Responded(500, "")
        val down = Outcome.Unreachable("timeout")
        val rejected = Outcome.Responded(200, """[{"accepted":false,"error":"unknown_source"}]""")
    }

    private fun refusals(n: Int) = Array(n) { refused }

    private fun newLedger() = TooLargeLedger(File(tmp.root, "too-large-held.json"))

    private fun sender(
        outbox: Outbox<IngestRequest>,
        t: Transport,
        ledger: TooLargeLedger,
        presentOf: ((Set<String>) -> Set<String>?)? = null,
        log: (String) -> Unit = {},
    ) = Sender(
        outbox,
        t,
        IngestRequest.serializer(),
        dropPermanentlyRejected = true,
        heldLedger = ledger,
        clock = { now },
        presentOf = presentOf ?: outbox::presentOf,
        log = log,
    )

    private fun Sender<IngestRequest>.flushTimes(n: Int) = repeat(n) { flush() }

    /** 先頭の `head`（`headBytes` バイト）と、その後ろの小さな `tail` */
    private fun headAndTail(headBytes: Int): Outbox<IngestRequest> {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("head", headBytes))
        outbox.add(base("tail"))
        return outbox
    }

    // Scenario: 携帯で 1 件だけの束の 413 が 2 回までなら、送らない印を付けずに同じ 1 件を送り直す
    @Test
    fun `65536バイトを超える先頭が2回413でも印が付かず 2回目と3回目の要求がその1件だけ`() {
        val outbox = headAndTail(100_000)
        val ledger = newLedger()
        val t = Script(*refusals(4))
        val s = sender(outbox, t, ledger)
        s.flushTimes(3)

        assertEquals(listOf("head"), t.ids()[1])
        assertEquals(listOf("head"), t.ids()[2])
        assertEquals(0, s.tooLargeCount)
        assertEquals(0, ledger.count())
        assertEquals(2, outbox.size())
        s.flush()
        assertEquals(listOf("head"), t.ids()[3])
        assertEquals(1, s.tooLargeCount)
    }

    // Scenario: 携帯で同じ 1 件だけの束が続けて 3 回 413 なら、大きさに依らず送らない印を付ける
    @Test
    fun `1KBの先頭が続けて3回413で印と台帳が付き 次の要求は後ろだけで 先頭は未送信に残る`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        val t = Script(*refusals(4))
        val s = sender(outbox, t, ledger)
        s.flushTimes(4)
        assertEquals(setOf("head"), ledger.ids())
        s.flush()

        assertEquals(listOf("tail"), t.ids().last())
        assertEquals(listOf("head"), outbox.snapshot().map { it.id })
        assertEquals(1, s.tooLargeCount)
    }

    // Scenario: 携帯で 1 件だけの束の 413 の間に別の応答が返っても、413 の数を保つ
    @Test
    fun `413の間に500が返っても数を保ち 500の後の要求もその1件だけで 続く413で印が付く`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        val t = Script(refused, refused, refused, server500, refused)
        val s = sender(outbox, t, ledger)
        s.flushTimes(4)
        assertEquals(listOf("head"), t.ids()[3])
        assertEquals(0, s.tooLargeCount)
        s.flush()

        assertEquals(listOf("head"), t.ids()[4])
        assertEquals(1, s.tooLargeCount)
        assertEquals(1, ledger.count())
    }

    // Scenario: 携帯で 1 件だけの束の要求が届かなかった回は、413 の数を変えない
    @Test
    fun `届かなかった回は数を変えず 次の要求もその1件だけで 続く413で印が付く`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        val t = Script(refused, refused, refused, down, refused)
        val s = sender(outbox, t, ledger)
        s.flushTimes(4)
        assertEquals(0, s.tooLargeCount)
        s.flush()

        assertEquals(listOf("head"), t.ids()[4])
        assertEquals(1, s.tooLargeCount)
    }

    /** 1 件ごとの結果で断られたら、413 の数は消える（今どおり飛ばす。D16（仮）） */
    @Test
    fun `1件ごとの結果で断られると 413の数が消える`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("head", 1_000))
        val ledger = newLedger()
        val s = sender(outbox, Script(refused, refused, rejected, refused), ledger)
        s.flushTimes(4)

        assertEquals("数を消さずに 3 回目になった", 0, s.tooLargeCount)
        assertEquals(1, outbox.size())
    }

    // Scenario: 携帯でどの要求にも 413 を返す送り先でも、記録は捨てずに残る
    @Test
    fun `どの要求にも413を返す送り先で3件とも印が付くまで送っても 3件とも未送信に残り 2件以上の束は続けて同じにならない`() {
        val outbox = testOutbox(tmp.newFolder())
        repeat(3) { outbox.add(row("r-$it", 1_000)) }
        val ledger = newLedger()
        val t = Script(*refusals(500))
        val s = sender(outbox, t, ledger)
        var guard = 0
        while (s.tooLargeCount < 3 && guard++ < 200) s.flush()

        assertEquals(3, s.tooLargeCount)
        assertEquals(3, outbox.size())
        assertEquals(3, ledger.count())
        for (i in 1 until t.bodies.size) {
            if (t.ids()[i - 1].size >= 2 && t.ids()[i].size >= 2) {
                assertNotEquals("$i 回目が前と同じ束", t.bodies[i - 1], t.bodies[i])
            }
        }
    }

    /** 送り先を後から差し替える（印と時刻を持ったまま、受け付ける送り先へ変える） */
    private class Switch(var target: Transport) : Transport {
        override fun post(bodyJson: String): Outcome = target.post(bodyJson)
    }

    /** 先頭が印を付けられた状態で、送り手と差し替えられる送り先を返す */
    private fun marked(
        outbox: Outbox<IngestRequest>,
        ledger: TooLargeLedger,
        presentOf: ((Set<String>) -> Set<String>?)? = null,
    ): Pair<Sender<IngestRequest>, Switch> {
        val sw = Switch(Script(*refusals(4)))
        val s = sender(outbox, sw, ledger, presentOf)
        s.flushTimes(4)
        assertEquals(1, s.tooLargeCount)
        assertEquals(1, ledger.count())
        return s to sw
    }

    // Scenario: 携帯で 413 で送らない印を付けた記録は、24 時間後にその 1 件だけで送り直す
    @Test
    fun `印を付けてから24時間後 受け付ける送り先で要求がその1件だけで 受理されて未送信と台帳から無くなる`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        val (s, sw) = marked(outbox, ledger)
        outbox.add(base("tail-2"))
        now += day
        val ok = Script()
        sw.target = ok
        s.flush()

        assertEquals(listOf("head"), ok.ids().single())
        assertTrue("head が未送信に残った", outbox.snapshot().none { it.id == "head" })
        assertEquals(0, ledger.count())
        assertEquals(0, s.tooLargeCount)
    }

    // Scenario: 携帯で 24 時間後の送り直しも 413 なら、印を残してまた 24 時間待つ
    @Test
    fun `24時間後の送り直しが413なら 印と台帳を残し 24時間に満たない契機は載せず 通知の元の件数も増えない`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        val lines = mutableListOf<String>()
        val sw = Switch(Script(*refusals(4)))
        val s = sender(outbox, sw, ledger) { lines += it }
        s.flushTimes(4)
        now += day
        val again = Script(refused)
        sw.target = again
        s.flush()
        assertEquals(listOf("head"), again.ids().single())
        now += day - 1
        s.flush()

        assertTrue("24 時間に満たないのに載せた", again.ids().drop(1).none { "head" in it })
        assertEquals(listOf("head"), outbox.snapshot().map { it.id }.filter { it == "head" })
        assertEquals(1, s.tooLargeCount)
        assertEquals(1, ledger.count())
        assertEquals("印の付け直しで知らせを出し直した", 1, lines.count { it.startsWith("kind=send_too_large_held ") })
        now += 1
        s.flush()
        assertEquals("24 時間経ったのに送り直さない", listOf("head"), again.ids().last())
    }

    // Scenario: 携帯で取り込み口の上限を超える記録は、24 時間経っても送り直さない
    @Test
    fun `上限を超える記録は24時間経っても要求に載らない`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("over", 2_200_000))
        val ledger = newLedger()
        val t = Script()
        val s = sender(outbox, t, ledger)
        s.flush()
        now += 3 * day
        s.flush()

        assertEquals(0, t.bodies.size)
        assertEquals(1, outbox.size())
        assertEquals(1, s.tooLargeCount)
    }

    // Scenario: 携帯で 24 時間後の送り直しが届かなければ、次の契機でもう一度その 1 件だけを送る
    @Test
    fun `24時間後の送り直しが届かない後 次の契機の要求もその1件だけ`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        val (s, sw) = marked(outbox, ledger)
        now += day
        val t = Script(down)
        sw.target = t
        s.flush()
        s.flush()

        assertEquals(listOf(listOf("head"), listOf("head")), t.ids())
    }

    // Scenario: 携帯で 24 時間後の送り直しに 413 と受理以外の応答が返っても、印を残す
    @Test
    fun `24時間後の送り直しに500が返ると 24時間に満たない契機は載せず 印と未送信が残る`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        val (s, sw) = marked(outbox, ledger)
        now += day
        val t = Script(server500)
        sw.target = t
        s.flush()
        s.flush()

        assertEquals(listOf("head"), t.ids()[0])
        assertTrue("24 時間に満たないのに載せた", t.ids().drop(1).none { "head" in it })
        assertEquals(1, s.tooLargeCount)
        assertEquals(1, ledger.count())
        assertTrue(outbox.snapshot().any { it.id == "head" })
    }

    // Scenario: 携帯で起動し直すと、1 件だけの束の 413 の数は 0 から数える
    @Test
    fun `2回413の後に新しい Sender で 同じ1件がまた413になっても印が付かない`() {
        val outbox = testOutbox(tmp.newFolder())
        outbox.add(row("head", 1_000))
        val ledger = newLedger()
        val first = sender(outbox, Script(*refusals(2)), ledger)
        first.flushTimes(2)
        assertEquals(0, first.tooLargeCount)
        val second = sender(outbox, Script(refused), ledger)
        second.flush()

        assertEquals(0, second.tooLargeCount)
        assertEquals(0, ledger.count())
    }

    /** 印を付けた時に時計が進んでいて後で戻っても、送り直しは「戻った幅＋24 時間」遅れない（review/code.md R24） */
    @Test
    fun `印を付けた後に時計が戻ると 次の契機でその1件だけを送り直す`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        now += 365 * day
        val (s, sw) = marked(outbox, ledger)
        now -= 362 * day
        val ok = Script()
        sw.target = ok
        s.flush()

        assertEquals("時計が戻った後に送り直さない", listOf("head"), ok.ids().single())
        assertEquals(0, s.tooLargeCount)
        assertEquals(0, ledger.count())
    }

    /** 送り直しの記録の版が A を超えるとき、契機ごとに未送信の全区切りを読まない（review/code.md R26） */
    @Test
    fun `送り直しの記録の版がAを超えても 契機ごとに全区切りを読まず 要求も出さない`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        var reads = 0
        val (s, sw) = marked(outbox, ledger, presentOf = { ids ->
            reads++
            outbox.presentOf(ids)
        })
        now += day
        val t = Script()
        sw.target = t
        repeat(3) { s.flush(ContractAnswer.Version(CONTRACT_VERSION - 1)) }

        assertEquals("送信の経路で全区切りを読んだ", 0, reads)
        assertTrue(t.bodies.isEmpty())
        assertEquals(1, s.tooLargeCount)
    }

    /** 窓に無い送り直しの記録は、全区切りでの確かめを 1 時間に 1 回までにし、無ければ印を外す（review/code.md R26） */
    @Test
    fun `窓に無い送り直しの記録は 全区切りを1時間に1回だけ読み 無ければ印を外す`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        var reads = 0
        var answer: Set<String>? = setOf("head")
        val (s, _) = marked(outbox, ledger, presentOf = {
            reads++
            answer
        })
        assertTrue(outbox.remove(listOf("head")))
        now += day
        repeat(3) { s.flush() }
        assertEquals(1, reads)
        assertEquals(1, s.tooLargeCount)
        now += 60L * 60 * 1000
        answer = emptySet()
        s.flush()
        assertEquals(2, reads)
        assertEquals(0, s.tooLargeCount)
    }

    /** 24 時間後の送り直しが 413 でも、直前の 2 件以上の束の 413 で立てた半分の規則は残る（PC と同じ。review/code.md R30） */
    @Test
    fun `2件以上の束の413の後に 24時間後の送り直しも413なら 次の束は半分のまま`() {
        val outbox = headAndTail(1_000)
        val ledger = newLedger()
        val (s, sw) = marked(outbox, ledger)
        (2..4).forEach { outbox.add(base("tail-$it")) }
        val t = Script(refused, refused)
        sw.target = t
        now += day - 1
        s.flush()
        assertEquals(4, t.ids()[0].size)
        now += 1
        s.flush()
        assertEquals(listOf("head"), t.ids()[1])
        s.flush()

        assertEquals("送り直しの 413 で半分の規則が消えた", 2, t.ids()[2].size)
    }

    /** 期限の来た印のうち最小の記録の版が A を超えても、ほかの期限の来た印を送り直す（PC と同じ。review/code.md R31） */
    @Test
    fun `期限の来た印の最小の記録の版がAを超えても ほかの期限の来た記録をその1件だけで送り直す`() {
        var version = CONTRACT_VERSION + 1
        val outbox = Outbox.inDir(tmp.newFolder(), IngestRequest.serializer(), contractVersion = { version }) {}
        outbox.add(row("a", 1_000))
        version = CONTRACT_VERSION
        outbox.add(row("b", 1_000))
        val ledger = newLedger()
        val sw = Switch(Script(*refusals(20)))
        val s = sender(outbox, sw, ledger)
        repeat(20) { if (s.tooLargeCount < 2) s.flush(ContractAnswer.Version(CONTRACT_VERSION + 1)) }
        assertEquals(2, s.tooLargeCount)
        now += day
        val ok = Script()
        sw.target = ok
        s.flush(ContractAnswer.Version(CONTRACT_VERSION))

        assertEquals(listOf(listOf("b")), ok.ids())
        assertEquals(listOf("a"), outbox.snapshot().map { it.id })
    }
}
