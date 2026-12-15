// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.time.Instant
import java.time.ZoneId

/**
 * 保持の処理（ST04 / CH33 D1・D2（仮）・D3（仮）・D4（仮）・D12）。
 *
 * 空き容量の口は偽物（`FakeSpace`）。**仕様の「GB」は、いま積んだ未送信のバイト数 L の比で置き換える**
 * （例: 未送信 3 GB・下限 2 GB・空き 1.5 GB は、L = 3G とした下限 2L/3・空き L/2）。
 */
class RetentionTest {
    @get:Rule val tmp = TemporaryFolder()

    private val st by lazy { TestStores(tmp.newFolder(), segmentBytes = 5_000) }
    private val day = AgeClock.DAY_MS

    private fun req(id: String, at: String = "2026-06-01T01:00:00Z") =
        testFix(35.68, 139.76, 10f, Instant.parse(at))
            .toIngestRequest(id, "user-1", "device-1", ZoneId.of("Asia/Tokyo"))

    private fun usageReq(id: String, at: String) =
        req(id, at).copy(logicalSource = APP_USAGE_LOGICAL_SOURCE)

    private fun beat(id: String) =
        HeartbeatRequest(id, "user-1", LOGICAL_SOURCE, "device-1", "2026-05-01T00:00:00Z", true, emptyList(), 1, 1, "{}")

    private fun retention(space: StorageSpace, log: (String) -> Unit = {}) =
        Retention(st.records, st.ledger, space, log = log)

    /** [n] 件を積み、1 件ごとのバイト数（積んだ順）を返す。出来事の時刻は 1 件ごとに [stepSec] 秒ずつ進める。 */
    private fun load(
        n: Int,
        prefix: String = "r",
        at: String = "2026-06-01T01:00:00Z",
        stepSec: Long = 60
    ): List<Long> =
        (0 until n).map {
            val before = st.records.bytes()
            st.records.add(req("$prefix$it", Instant.parse(at).plusSeconds(stepSec * it).toString()))
            st.records.bytes() - before
        }

    private fun ids() = st.records.snapshot().map { it.id }

    /** 古い順に捨てて残りが [keep] 以下で、最後に捨てた 1 件を戻すと [keep] を超える。捨てた件数を返す。 */
    private fun assertDroppedJustEnough(sizes: List<Long>, keep: Long, dropped: Int) {
        assertTrue("1 件も捨てていない", dropped > 0)
        assertTrue("残りが keep を超えている: ${st.records.bytes()} > $keep", st.records.bytes() <= keep)
        assertTrue("捨てすぎている", st.records.bytes() + sizes[dropped - 1] > keep)
    }

    @Test
    fun `本番の値は下限 2 % ・近づいた線 2 倍・届いていない 24 時間・時間帯 8 時から 21 時`() {
        val p = RetentionPolicy.DEFAULT
        assertEquals(p, RetentionPolicy.current)
        assertEquals(0.02, p.lowSpaceRatio, 0.0)
        assertEquals(2, p.nearFactor)
        assertEquals(24 * 60 * 60 * 1000L, p.unreachableMs)
        assertEquals(8, p.activeFromHour)
        assertEquals(21, p.activeUntilHour)
    }

    // Scenario: 端末に積んでから 90 日を超えた記録も捨てられない
    @Test
    fun `端末に積んでから 90 日を超えた記録も捨てられない`() {
        st.records.add(req("old"))
        st.clock.advance(120 * day)
        st.records.add(req("new"))

        assertEquals(0, retention(FakeSpace.withFloor(floor = 10_000, free = 20_000)).enforce())
        assertEquals(listOf("old", "new"), ids())
        assertTrue(st.ledger.drafts().isEmpty())
    }

    // Scenario: 断られ続ける未送信も期限では捨てられない
    @Test
    fun `断られ続ける未送信も期限では捨てられない`() {
        st.records.add(req("rejected"))
        var posts = 0
        val transport = Transport {
            posts++
            Outcome.Responded(200, """[{"accepted":false,"error":"unknown_source"}]""")
        }
        val sender = Sender(st.records, transport, IngestRequest.serializer(), dropPermanentlyRejected = true)
        repeat(5) {
            sender.flush()
            st.clock.advance(30 * day + 1)
        }
        assertEquals("送信の結果で捨てている（前提が崩れている）", 1, st.records.size())
        assertEquals(0, retention(FakeSpace.withFloor(floor = 10_000, free = 20_000)).enforce())
        assertEquals(1, st.records.size())
        val before = posts
        sender.flush()
        assertEquals("次の契機で再び送られていない", before + 1, posts)
        assertTrue(st.ledger.drafts().isEmpty())
    }

    // Scenario: 空きが下限を切り未送信が不足分以上あると、不足分だけ捨てられる
    @Test
    fun `空きが下限を切り未送信が不足分以上あると、不足分だけ捨てられる`() {
        val sizes = load(60)
        val live = st.records.bytes()
        // 下限 2G・空き 1.5G・未送信 3G（G = live / 3）→ 不足分 0.5G、残りは 2.5G 以下
        val g = live / 3
        val dropped = retention(FakeSpace.withFloor(floor = 2 * g, free = g * 3 / 2)).enforce()

        assertDroppedJustEnough(sizes, keep = live - (2 * g - g * 3 / 2), dropped = dropped)
    }

    // Scenario: 空きが足りずに捨てるときは、出来事の時刻でなく積んだ順の古いものから捨てられる
    @Test
    fun `空きが足りずに捨てるときは、出来事の時刻でなく積んだ順の古いものから捨てられる`() {
        // 先に積んだ 10 件は出来事が昨日、後から積んだ 10 件は出来事が 3 年前
        load(10, "new-", at = "2026-06-01T01:00:00Z")
        load(10, "photo-", at = "2023-06-01T01:00:00Z")
        val live = st.records.bytes()

        val dropped = retention(spaceToDropDownTo(live, live * 3 / 4)).enforce()

        assertTrue(dropped in 1..10)
        val kept = ids()
        assertTrue("先に積んだ記録から取り除かれていない", kept.take(10 - dropped) == (dropped until 10).map { "new-$it" })
        assertTrue("出来事が 3 年前の記録が取り除かれた", (0 until 10).all { "photo-$it" in kept })
    }

    // Scenario: 写真が空きの大半を占めていても、未送信を捨てれば下限に戻るなら不足分だけ捨てる
    @Test
    fun `写真が空きの大半を占めていても、未送信を捨てれば下限に戻るなら不足分だけ捨てる`() {
        val sizes = load(40)
        val live = st.records.bytes()
        // 下限 2G・空き 1.5G・未送信 1G（G = live）。全容量は下限の 50 倍（写真などが 100G）
        val space = FakeSpace.withFloor(floor = 2 * live, free = live * 3 / 2)
        assertEquals(100 * live, space.total!!)

        val dropped = retention(space).enforce()

        assertDroppedJustEnough(sizes, keep = live / 2, dropped = dropped)
    }

    // Scenario: 未送信を全部捨てても空きが下限に戻らないときは 1 件も捨てない
    @Test
    fun `未送信を全部捨てても空きが下限に戻らないときは 1 件も捨てない`() {
        load(20)
        val live = st.records.bytes()
        // 下限 2G・空き 0.5G・未送信 1G
        assertEquals(0, retention(FakeSpace.withFloor(floor = 2 * live, free = live / 2)).enforce())
        assertEquals(20, st.records.size())
        assertTrue(st.ledger.drafts().isEmpty())
    }

    // Scenario: 空きが下限以上なら未送信が多くても捨てない
    @Test
    fun `空きが下限以上なら未送信が多くても捨てない`() {
        load(40)
        val live = st.records.bytes()
        // 下限 2G・空き 2.1G・未送信 10G（G = live / 10）
        val g = live / 10
        assertEquals(0, retention(FakeSpace.withFloor(floor = 2 * g, free = g * 21 / 10)).enforce())
        assertEquals(40, st.records.size())
    }

    // Scenario: 空き容量の 2 つの読み方が食い違うときは、大きい方で判定する
    @Test
    fun `空き容量の 2 つの読み方が食い違うときは、大きい方で判定する`() {
        load(30)
        val g = st.records.bytes() / 3
        // 下限 2G・未送信 3G・キャッシュを数える方 1.5G・数えない方 2.1G
        val space = FakeSpace(allocatable = g * 3 / 2, available = g * 21 / 10, total = FakeSpace.totalForFloor(2 * g))
        assertEquals(0, retention(space).enforce())
        assertEquals(30, st.records.size())
        assertTrue(st.ledger.drafts().isEmpty())
        // 逆に出ても大きい方
        space.allocatable = g * 21 / 10
        space.available = g * 3 / 2
        assertEquals(0, retention(space).enforce())
    }

    // Scenario: 空き容量の片方の読み方だけ読めないときは、読めた方で判定する
    @Test
    fun `空き容量の片方の読み方だけ読めないときは、読めた方で判定する`() {
        val sizes = load(60)
        val live = st.records.bytes()
        val g = live / 3
        // 下限 2G・未送信 3G・キャッシュを数える方は読めず、数えない方 1.5G
        val space = FakeSpace(allocatable = null, available = g * 3 / 2, total = FakeSpace.totalForFloor(2 * g))

        val dropped = retention(space).enforce()

        assertDroppedJustEnough(sizes, keep = live - (2 * g - g * 3 / 2), dropped = dropped)
    }

    /** 逆向き: キャッシュを数える方だけ読めて、数えない方が読めないときも読めた方で判定する（Task 2 F5。R34） */
    @Test
    fun `キャッシュを数える方だけ読めるときも、読めた方で判定する`() {
        val sizes = load(60)
        val live = st.records.bytes()
        val g = live / 3
        val space = FakeSpace(allocatable = g * 3 / 2, available = null, total = FakeSpace.totalForFloor(2 * g))

        val dropped = retention(space).enforce()

        assertDroppedJustEnough(sizes, keep = live - (2 * g - g * 3 / 2), dropped = dropped)
    }

    // Scenario: 空き容量を読めない回は 1 件も捨てない
    @Test
    fun `空き容量を読めない回は 1 件も捨てず、種別だけを 1 回ログに残す`() {
        load(30)
        val lines = mutableListOf<String>()
        val space = FakeSpace(allocatable = null, available = null, total = FakeSpace.totalForFloor(1_000))
        val r = retention(space) { lines += it }

        assertEquals(0, r.enforce())
        assertEquals(0, r.enforce())

        assertEquals(30, st.records.size())
        assertTrue(st.ledger.drafts().isEmpty())
        assertEquals("ログは 1 回だけ", 1, lines.count { it.contains("kind=retention_space_unreadable") })
        assertFalse("空き容量の値が出ている", lines.any { Regex("\\d{4,}").containsMatchIn(it) })
    }

    @Test
    fun `空き容量の読み取りが例外で落ちても捨てない`() {
        load(10)
        val r = Retention(st.records, st.ledger, { throw SecurityException("denied") })
        assertEquals(0, r.enforce())
        assertEquals(10, st.records.size())
    }

    // Scenario: 空きの下限は端末の全容量に比例する
    @Test
    fun `空きの下限は端末の全容量に比例する`() {
        val gib = 1024L * 1024 * 1024
        val p = RetentionPolicy.DEFAULT
        // 比率を掛けて丸めるので、バイト単位の端数（1 バイト）は許す
        assertEquals(2.0 * p.lowSpaceFloorBytes(64 * gib), p.lowSpaceFloorBytes(128 * gib).toDouble(), 1.0)
        assertTrue(p.lowSpaceFloorBytes(128 * gib) > p.lowSpaceFloorBytes(64 * gib))
    }

    // Scenario: 写真の原本は未送信のバイトに数えない
    @Test
    fun `写真の原本は未送信のバイトに数えない`() {
        val h = OriginalHarness(tmp.newFolder())
        repeat(5) { h.photo(it + 1L, "p".repeat(100_000) + it) }
        h.scan()
        val live = h.st.records.bytes()
        assertEquals(5, h.env.originals.all().size)
        // 下限 2G・空き 1.5G・未送信 0.3G・原本 2G（G = live / 0.3）。不足分 0.5G は未送信より多い
        val g = live * 10 / 3
        val r = Retention(h.st.records, h.st.ledger, FakeSpace.withFloor(floor = 2 * g, free = g * 3 / 2))

        assertEquals(0, r.enforce())
        assertEquals(5, h.st.records.size())
        assertEquals(5, h.env.originals.all().size)
    }

    // Scenario: 空きが足りずに捨てた記録は理由「容量の上限で捨てた」で報告される
    @Test
    fun `空きが足りずに捨てた記録は理由 bytes で報告され、age の報告は作られない`() {
        load(60)
        val live = st.records.bytes()
        val g = live / 3

        val dropped = retention(FakeSpace.withFloor(floor = 2 * g, free = g * 3 / 2)).enforce()

        assertTrue(dropped > 0)
        st.ledger.freeze()
        val reports = st.drops.snapshot()
        assertTrue(reports.all { it.reason == "bytes" })
        assertEquals(dropped, reports.sumOf { it.count })
        assertTrue(reports.none { it.reason == "age" })
    }

    // Scenario: 生存信号は上限を超えても捨てられない
    @Test
    fun `生存信号は空きが足りずに捨てる端末でも、120 日を超えても捨てない`() {
        st.beats.add(beat("h1"))
        load(40)
        st.clock.advance(120 * day)
        assertTrue(retention(spaceToDropAll(st.records.bytes())).enforce() > 0)
        assertEquals(listOf("h1"), st.beats.snapshot().map { it.id })
    }

    // Scenario: 破棄の報告は上限を超えても捨てられない
    @Test
    fun `破棄の報告は空きが足りずに捨てる端末でも、120 日を超えても捨てない`() {
        st.records.add(req("r0"))
        retention(spaceToDropAll(st.records.bytes())).enforce()
        st.ledger.freeze()
        val report = st.drops.snapshot().single()
        load(40, "n")
        st.clock.advance(120 * day)
        assertTrue(retention(spaceToDropAll(st.records.bytes())).enforce() > 0)
        assertTrue(st.drops.snapshot().any { it.id == report.id })
    }

    // Scenario: 破棄の範囲は別のソースの記録で閉じない
    @Test
    fun `位置の破棄の範囲は先に残ったアプリ利用ではなく残った位置で閉じる`() {
        val before = st.records.bytes()
        st.records.add(req("old-location", "2026-06-01T10:00:00Z"))
        val first = st.records.bytes() - before
        st.clock.advance(2)
        st.records.add(usageReq("usage", "2026-06-01T10:10:00Z"))
        st.records.add(req("next-location", "2026-06-01T10:20:00Z"))
        val live = st.records.bytes()

        // 先頭の位置の記録 1 件だけを捨てる空き
        assertEquals(1, retention(spaceToDropDownTo(live, live - first)).enforce())
        assertEquals(
            listOf(APP_USAGE_LOGICAL_SOURCE, LOGICAL_SOURCE),
            st.records.snapshot().map { it.logicalSource },
        )
        st.ledger.freeze()
        val report = st.drops.snapshot().single()
        assertEquals(LOGICAL_SOURCE, report.logicalSource)
        assertEquals("2026-06-01T10:20:00Z", report.rangeEnd)
    }

    @Test
    fun `上限の見回りは積む契機に相乗りする`() {
        // 本番は `Outbox` の `afterAdd` から呼ぶ（新しい契機を起こさない）
        var ran = 0
        val outbox = Outbox(
            SegmentStore(File(st.dir, "hook"), IngestRequest.serializer(), st.unreadable, st.log),
            st.age::now,
            afterAdd = { ran++ },
        )
        outbox.add(req("a"))
        assertEquals(1, ran)
    }

    /**
     * **下書きを保存できなければ、記録を置き場から消さない**（review R26）。
     * 消してから保存していたときは、保存に失敗して立て直すと、捨てた記録について何も残らなかった。
     */
    @Test
    fun `破棄の報告の下書きを保存できなければ記録を捨てない`() {
        val blocked = File(st.dir, "no-space").apply { writeText("x") }
        val ledger = DropLedger(File(blocked, "drops-open.json"), st.drops, {
            "user-1"
        }, "device-1", { st.now }, { "n" }, st.log, LOGICAL_SOURCE)
        repeat(3) { st.records.add(req("r$it")) }
        assertEquals(0, Retention(st.records, ledger, spaceToDropAll(st.records.bytes())).enforce())
        assertEquals("証拠を書けないのに捨てた", 3, st.records.size())
        assertTrue(ledger.drafts().isEmpty())
    }

    /**
     * 捨てた行の区切りは全行が取り除かれるまで消えないので、次の契機でも空きは戻っていない。そのとき同じ不足分で捨て直すと、
     * 不足分を何倍も超えて捨てる（review/code.md R9）。取り除いて戻るのを待っているバイトは、戻るものとして数える。
     */
    @Test
    fun `捨てた区切りがまだ消えず空きが戻らない次の契機では、同じ不足分で捨て直さない`() {
        load(100)
        val live = st.records.bytes()
        // 不足分 1,000 バイト（区切り 5,000 バイトの途中で止まる）。偽の空きは捨てても変わらない
        val r = retention(spaceToDropDownTo(live, live - 1_000))
        val first = r.enforce()
        assertTrue("1 件も捨てていない", first > 0)
        assertTrue("区切りが消えた（この試験の前提が崩れた）", st.records.pendingFreeBytes() > 0)
        val after = ids()

        repeat(3) { assertEquals("空きが戻るのを待たずに捨て直した", 0, r.enforce()) }
        assertEquals(after, ids())
    }

    /**
     * 送信で受理された行の `.acked` は、送らない行が 1 行でも残る区切りでは消えずに残る。それを全部「空きに戻る分」に数えると、
     * 空きが下限を切っても捨てない（review/code.md R19）。数えるのは保持の処理が途中まで捨てた先頭の区切りだけ。
     */
    @Test
    fun `送らない行が残って消えない区切りの受理済みの分は、空きに戻る分に数えない`() {
        load(400)
        // 送信で 5 件に 4 件を受理した。残る 1 件（送らない行）があるので、どの区切りも消えない
        val all = ids()
        assertTrue("送信で取り除けない", st.records.remove(all.filterIndexed { i, _ -> i % 5 != 0 }))
        assertTrue("区切りが 3 本に届かない（この試験の前提が崩れた）", st.recordStore.segmentCount() >= 3)
        val live = st.records.bytes()
        val before = ids()
        // 不足分は区切り 2 本ぶん。先頭の区切りの受理済みの分を引いても、なお足りない
        val dropped = retention(spaceToDropDownTo(live, live - 10_000)).enforce()

        assertTrue("受理済みの分を戻るものと数えて、空きが下限を切っても捨てなかった", dropped > 0)
        assertEquals("古い順に捨てていない", before.drop(dropped), ids())
    }

    /** 捨てるには証拠と `.acked` を書く。捨てる前に OS に書く余地を空けさせる（review/code.md R15）。足りているときは頼まない。 */
    @Test
    fun `捨てる前に書く余地を空けるよう頼み、空きが足りているときは頼まない`() {
        load(50)
        val live = st.records.bytes()
        val reserved = mutableListOf<Pair<Long, Int>>()
        fun spaceOf(base: FakeSpace) = object : StorageSpace {
            override fun read() = base.read()
            override fun reserve(bytes: Long) {
                reserved += bytes to st.records.size()
            }
        }
        assertEquals(0, retention(spaceOf(FakeSpace.withFloor(floor = 1_000, free = 10_000))).enforce())
        assertTrue("足りているのに頼んだ", reserved.isEmpty())

        val dropped = retention(spaceOf(spaceToDropDownTo(live, live / 2))).enforce()
        assertTrue(dropped > 0)
        assertEquals("捨てる前に 1 回だけ頼んでいない", listOf(DROP_RESERVE_BYTES to 50), reserved)
    }
}
