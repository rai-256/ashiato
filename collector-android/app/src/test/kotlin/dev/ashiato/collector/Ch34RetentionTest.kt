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
 * CH34: 携帯の送れない記録を台帳に載せ、積んでからの日数では捨てず、件数を常駐の通知とログに出す
 * （Q1。design D9・D10・D13（仮））。起動し直しは、台帳と `Retention`・`Sender` を同じファイルから作り直して表す。
 */
class Ch34RetentionTest {
    @get:Rule val tmp = TemporaryFolder()

    private val st by lazy { TestStores(tmp.newFolder(), segmentBytes = 5_000) }
    private val day = AgeClock.DAY_MS
    private val ledgerFile by lazy { File(st.dir, "too-large-held.json") }

    private fun req(id: String, source: String = LOGICAL_SOURCE, raw: String? = null) =
        testFix(35.68, 139.76, 10f, Instant.parse("2026-06-01T01:00:00Z"))
            .toIngestRequest(id, "user-1", "device-1", ZoneId.of("Asia/Tokyo"))
            .copy(logicalSource = source)
            .let { if (raw == null) it else it.copy(raw = raw) }

    /** 起動し直すたびに作り直す台帳（同じファイルを読む） */
    private fun openLedger(log: (String) -> Unit = {}) = TooLargeLedger(ledgerFile, log)

    /** 本番の配線と同じ: 捨てた記録は台帳から外す（`LocationService.onRecordsDropped`） */
    private fun retention(ledger: TooLargeLedger, policy: RetentionPolicy = RetentionPolicy.DEFAULT) = Retention(
        st.records,
        st.ledger,
        st.age::now,
        policy = { policy },
        onDropped = { dropped -> ledger.release(dropped.map { it.id }) },
        held = ledger::ids,
    )

    private class Alerts : RetentionAlerts {
        val ongoing = mutableListOf<String>()
        var alertCount = 0

        override fun ongoing(text: String) {
            ongoing += text
        }

        override fun alert(days: Int, contractHeadline: String?): Boolean {
            alertCount++
            return true
        }

        val text: String? get() = ongoing.lastOrNull()
    }

    private val base = ongoingBaseText(SourceCadence.entries.size)

    private fun notifier(ledger: TooLargeLedger, alerts: Alerts) = RetentionNotifier(
        st.records,
        st.age::now,
        alerts,
        File(st.dir, "retention-alerted"),
        base,
        held = ledger::ids,
    )

    private fun sender(ledger: TooLargeLedger, reply: (String) -> Outcome, log: (String) -> Unit = {}) =
        Sender(
            st.records,
            { body: String -> reply(body) },
            IngestRequest.serializer(),
            dropPermanentlyRejected = true,
            heldLedger = ledger,
            log = log
        )

    private val tooLarge = Outcome.Responded(413, "")
    private fun accepted(body: String): Outcome =
        Outcome.Responded(200, (1..countOf(body)).joinToString(",", "[", "]") { """{"accepted":true}""" })

    private fun countOf(body: String) =
        (kotlinx.serialization.json.Json.parseToJsonElement(body) as kotlinx.serialization.json.JsonArray).size

    private fun ids() = st.records.snapshot().map { it.id }

    /** 1 件の束の 413 で送らない印が付く大きさの原文（束の下限 65,536 バイトを超える。下限以下には印を付けない。design D15） */
    private val bigRaw = "x".repeat(100_000)

    /** 送らない印を付けた記録 1 件を、1 件の束の 413 が続けて 3 回で台帳に載せる（design D15） */
    private fun holdBy413(ledger: TooLargeLedger, id: String) {
        val s = sender(ledger, { tooLarge })
        repeat(3) { s.flush() }
        assertEquals(setOf(id), ledger.ids())
    }

    // Scenario: 携帯で送れない記録は、積んでから 90 日を超えても未送信に残る
    @Test
    fun `送らない印の記録は120日経っても見回りの後に残り、90日の破棄に数えられない`() {
        val ledger = openLedger()
        st.records.add(req("held", raw = bigRaw))
        holdBy413(ledger, "held")
        st.clock.advance(120 * day)

        assertEquals(0, retention(ledger).enforce())

        assertEquals(listOf("held"), ids())
        assertTrue(st.ledger.drafts().none { it.reason == "age" })
    }

    // Scenario: 携帯で起動し直しても、送れない記録は積んでからの日数で捨てられない
    @Test
    fun `1件の束で413の記録が120日の状態で起動し直しても、起動の見回りの後に残る`() {
        val first = openLedger()
        st.records.add(req("held", raw = bigRaw))
        holdBy413(first, "held")
        st.clock.advance(120 * day)

        // 起動し直す: 送り手の印（メモリ）は無く、台帳だけがファイルから戻る
        val second = openLedger()
        assertEquals(setOf("held"), second.ids())
        assertEquals(0, retention(second).enforce())

        assertEquals(listOf("held"), ids())
    }

    // Scenario: 携帯で送れない記録が前にあっても、後ろの 90 日を超えた記録は捨てられる
    @Test
    fun `先頭の送らない記録を飛ばして、後ろの91日の記録だけが90日を超えたとして捨てられる`() {
        val ledger = openLedger()
        st.records.add(req("held"))
        ledger.hold("held", "413", 100)
        st.clock.advance(1 * day)
        st.records.add(req("late"))
        st.clock.advance(91 * day)

        assertEquals(1, retention(ledger).enforce())

        assertEquals(listOf("held"), ids())
        val d = st.ledger.drafts().single()
        assertEquals("age", d.reason)
        assertEquals(1, d.count)
    }

    // Scenario: 携帯で送れない記録も、端末の空きを守る規則では古い順に捨てられる
    @Test
    fun `合計が上限を超え最も古いのが送らない記録なら、2GBの側で捨てられ台帳から外れる`() {
        val ledger = openLedger()
        st.records.add(req("held"))
        ledger.hold("held", "413", 100)
        repeat(5) { st.records.add(req("n-$it")) }
        val limit = st.records.bytes() - 10

        val dropped = retention(ledger, RetentionPolicy(maxBytes = limit)).enforce()

        assertTrue(dropped >= 1)
        assertFalse("held" in ids())
        assertEquals("bytes", st.ledger.drafts().single().reason)
        assertTrue(ledger.ids().isEmpty())
        assertTrue("再び開いても外れている", openLedger().ids().isEmpty())
    }

    // Scenario: 携帯で起動し直して再び送った送れない記録が、また 413 になっても台帳に残る
    @Test
    fun `起動し直した後の送信で再び413になっても台帳に残り、通知の件数が出て、見回りの後も残る`() {
        val first = openLedger()
        st.records.add(req("held", raw = bigRaw))
        holdBy413(first, "held")
        st.clock.advance(120 * day)

        val second = openLedger()
        val alerts = Alerts()
        val reborn = sender(second, { tooLarge })
        repeat(3) { reborn.flush() } // 起動し直した送り手は印も数も持たず、1 件の束が続けて 3 回 413 になって印が付き直す
        retention(second).enforce()
        notifier(second, alerts).update()

        assertEquals(setOf("held"), second.ids())
        assertTrue(alerts.text!!.contains("送れない大きな記録 1 件"))
        assertEquals(listOf("held"), ids())
    }

    // Scenario: 携帯で起動し直した後に受け付けられた送れない記録は、台帳から外れる
    @Test
    fun `起動し直した後に受け付けられた送らない記録は台帳から外れて未送信からも消える`() {
        val first = openLedger()
        st.records.add(req("held", raw = bigRaw))
        holdBy413(first, "held")

        val second = openLedger()
        sender(second, ::accepted).flush()

        assertTrue(second.ids().isEmpty())
        assertTrue(ids().isEmpty())
        assertTrue(openLedger().ids().isEmpty())
    }

    // Scenario: 携帯で送らない記録があると、常駐の通知に件数が出る
    @Test
    fun `送らない記録が2件のとき常駐の通知の文言に送れない大きな記録2件が出る`() {
        val ledger = openLedger()
        st.records.add(req("a"))
        st.records.add(req("b"))
        ledger.hold("a", "413", 10)
        ledger.hold("b", "over_limit", 3_000_000)
        val alerts = Alerts()

        notifier(ledger, alerts).update()

        assertEquals("$base · 送れない大きな記録 2 件", alerts.text)
    }

    // Scenario: 携帯で起動し直しても、常駐の通知に送れない記録の件数が出る
    @Test
    fun `台帳に1件のまま起動し直し、送信の前に常駐の通知の文言に1件が出る`() {
        openLedger().hold("held", "413", 10)
        st.records.add(req("held"))
        val alerts = Alerts()

        notifier(openLedger(), alerts).update() // 起動の時点の見回りが呼ぶ。送信の契機はまだ来ていない

        assertTrue(alerts.text!!.contains("送れない大きな記録 1 件"))
    }

    // Scenario: 携帯で送らない記録が端末の空きを守る規則で捨てられると、常駐の通知から件数が消える
    @Test
    fun `送らない記録が2GBの側で捨てられた後の契機で、常駐の通知に件数が出ない`() {
        val ledger = openLedger()
        st.records.add(req("held"))
        ledger.hold("held", "413", 100)
        val alerts = Alerts()
        val n = notifier(ledger, alerts)
        n.update()
        assertTrue(alerts.text!!.contains("送れない大きな記録 1 件"))

        retention(ledger, RetentionPolicy(maxBytes = 0)).enforce()
        n.update()

        assertEquals(base, alerts.text)
    }

    // Scenario: 携帯で送れない記録だけが古くても、上限が近い知らせは鳴らない
    @Test
    fun `84日の送らない記録と2日の記録だけのとき、音の鳴る知らせが出ない`() {
        val ledger = openLedger()
        st.records.add(req("held"))
        ledger.hold("held", "413", 100)
        st.clock.advance(82 * day)
        st.records.add(req("fresh"))
        st.clock.advance(2 * day)
        val alerts = Alerts()

        notifier(ledger, alerts).update()

        assertEquals(0, alerts.alertCount)
    }

    // Scenario: 携帯で送れない記録だけが古くても、常駐の通知の未送信の日数に数えない
    @Test
    fun `同じ状態で常駐の未送信の日数は2日である`() {
        val ledger = openLedger()
        st.records.add(req("held"))
        ledger.hold("held", "413", 100)
        st.clock.advance(82 * day)
        st.records.add(req("fresh"))
        st.clock.advance(2 * day)
        val alerts = Alerts()

        notifier(ledger, alerts).update()

        assertEquals("$base · 未送信 2 日 · 送れない大きな記録 1 件", alerts.text)
    }

    // Scenario: 携帯で送れない記録が残っていても、ほかの記録が 83 日に達すると知らせが鳴る
    @Test
    fun `100日の送らない記録が残ったまま、ほかの記録が83日に達すると1回鳴る`() {
        val ledger = openLedger()
        st.records.add(req("held"))
        ledger.hold("held", "413", 100)
        st.clock.advance(17 * day)
        st.records.add(req("other"))
        st.clock.advance(82 * day)
        val alerts = Alerts()
        val n = notifier(ledger, alerts)
        n.update()
        assertEquals("82 日では鳴らない", 0, alerts.alertCount)

        st.clock.advance(1 * day)
        n.update()
        n.update()

        assertEquals(1, alerts.alertCount)
    }

    // Scenario: 携帯で送らない記録のログに、記録の中身が出ない
    @Test
    fun `写真の目録の記録に印が付いたログに件数とバイト数と種別と論理ソースがあり、原文と本文の値が無い`() {
        val ledger = openLedger()
        val secret = "SECRET-RAW-PAYLOAD"
        st.records.add(req("photo-1", MEDIA_PHOTO_SOURCE, secret + "x".repeat(2_200_000)))
        val lines = mutableListOf<String>()

        sender(ledger, { tooLarge }, { lines += it }).flush()

        val held = lines.single { it.startsWith("kind=send_too_large_held ") }
        assertTrue(held, held.contains("count=1"))
        assertTrue(held, Regex("bytes=\\d+").containsMatchIn(held))
        assertTrue(held, held.contains("error=over_limit"))
        assertTrue(held, held.contains("source=$MEDIA_PHOTO_SOURCE"))
        assertTrue(lines.none { it.contains(secret) || it.contains("xxxxxxxx") })
        assertFalse(ledgerFile.readText().contains(secret))
    }

    /** 台帳が外れる経路（受理・2 GB の側）以外で未送信から無くなった記録は、起動の時点の見直しで外れる（review/code.md R14） */
    @Test
    fun `起動の見直しで、もう未送信に無い識別子だけが台帳から外れ、通知の件数が下がる`() {
        val first = openLedger()
        st.records.add(req("gone", raw = bigRaw))
        st.records.add(req("kept", raw = bigRaw))
        // 2 件の束の 413 → 半分（1 件）の束が続けて 3 回断られて 1 件ずつ印が付き、両方に印が付く
        val s = sender(first, { tooLarge })
        var guard = 0
        while (first.count() < 2 && guard++ < 20) s.flush()
        assertEquals(setOf("gone", "kept"), first.ids())
        // 台帳を通らない経路で未送信から無くなった（読めない行の退避・異常終了で失われた行に当たる）
        assertTrue(st.records.remove(listOf("gone")))

        val second = openLedger()
        assertEquals(1, second.releaseMissing(st.records::presentOf))

        assertEquals(setOf("kept"), second.ids())
        assertEquals("ファイルにも書かれていない", setOf("kept"), openLedger().ids())
        val alerts = Alerts()
        notifier(second, alerts).update()
        assertTrue(alerts.text!!, alerts.text!!.endsWith("送れない大きな記録 1 件"))
    }

    @Test
    fun `未送信を読み切れなかったときは、起動の見直しで台帳から何も外さない`() {
        val ledger = openLedger()
        st.records.add(req("held", raw = bigRaw))
        holdBy413(ledger, "held")
        val lines = mutableListOf<String>()
        val reopened = openLedger { lines += it }

        assertEquals(0, reopened.releaseMissing { null })

        assertEquals(setOf("held"), reopened.ids())
        assertTrue(lines.any { it.startsWith("kind=too_large_ledger_reconcile_skipped") })
    }

    @Test
    fun `台帳を書けないときは種別だけをログに残し、メモリの写しで続ける`() {
        // 親が通常のファイルなので、書けない
        val blocker = File(st.dir, "blocker").apply { writeText("x") }
        val lines = mutableListOf<String>()
        val ledger = TooLargeLedger(File(blocker, "too-large-held.json")) { lines += it }

        assertTrue(ledger.hold("a", "413", 5))

        assertEquals(setOf("a"), ledger.ids())
        assertTrue(lines.any { it.startsWith("kind=too_large_ledger_write_failed ") })
        assertTrue(lines.none { it.contains("\"a\"") })
    }

    @Test
    fun `SegmentStoreのdropHeadは集合の行を残して後ろの条件に合う行を捨て、集合に無い偽の行で止まる`() {
        listOf("s", "d1", "f", "d2").forEach { st.records.add(req(it)) }
        val committed = mutableListOf<String>()

        val n = st.records.dropHead(
            shouldDrop = { it.item.id.startsWith("d") || it.item.id == "s" },
            commit = { gone ->
                committed += gone.map { it.item.id }
                true
            },
            rollback = {},
            skip = setOf("s"),
        )
        // `s` は集合にあるので残して先へ進み、`d1` を捨て、集合に無い `f`（偽）で止まる
        assertEquals(1, n)
        assertEquals(listOf("d1"), committed)
        assertEquals(listOf("s", "f", "d2"), ids())
    }

    // Scenario: 携帯で送れない記録だけが古くても、サーバの更新を促す知らせの日数に数えない
    /** 契約の版の通知の「未送信 N 日分」も、台帳に載った記録を数えない（常駐の通知・PC と同じ。review/code.md R7） */
    @Test
    fun `契約の版の通知の日数は 台帳に載った記録を数えず 次に古い記録の日数になる`() {
        val ledger = openLedger()
        st.records.add(req("held"))
        ledger.hold("held", "413", 100)
        st.clock.advance(120 * day)
        st.records.add(req("plain"))
        st.clock.advance(3 * day)

        assertEquals(3, oldestUnsentDays(st.records, st.age::now, ledger.ids()))
        assertEquals("台帳を渡さなければ今どおり最も古い記録", 123, oldestUnsentDays(st.records, st.age::now))
        st.records.remove(listOf("plain"))
        assertEquals("台帳に載った記録だけなら 0", 0, oldestUnsentDays(st.records, st.age::now, ledger.ids()))
    }
}
