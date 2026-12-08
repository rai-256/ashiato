// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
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
 * CH35: 携帯の生存信号の原文に、そのソースの未送信の件数と最も古い未送信を積んだ時刻を載せる（D14・D16）。
 * 積んだ時刻は `emitted_at - max(0, いまの経過 - 積んだときの経過)`。
 */
class Ch35HeartbeatUnsentTest {
    @get:Rule val tmp = TemporaryFolder()

    private val hour = 60 * 60 * 1000L
    private val day = AgeClock.DAY_MS
    private val st by lazy { TestStores(tmp.newFolder()) }
    private val emittedAt = Instant.parse("2026-12-05T12:00:00Z")

    private fun record(id: String, source: String = LOGICAL_SOURCE) =
        testFix(35.68, 139.76, 10f, Instant.parse("2026-06-01T01:00:00Z"))
            .toIngestRequest(id, "user-1", "device-1", ZoneId.of("Asia/Tokyo"))
            .copy(logicalSource = source)

    private fun beat(
        source: String = LOGICAL_SOURCE,
        held: Set<String> = emptySet(),
        withUnsent: Boolean = true,
    ): HeartbeatRequest {
        val beats = testHeartbeatOutbox(tmp.newFolder())
        val counters = AttemptCounters(now = { emittedAt }, intervalMs = FIX_INTERVAL_MS)
        HeartbeatEmitter(
            outbox = beats,
            counters = counters,
            userId = "user-1",
            deviceId = "device-1",
            logicalSource = source,
            capability = { Capability.of(permission = true, sensor = true, network = true) },
            now = { emittedAt },
            newId = { "hb-1" },
            unsent = if (withUnsent) UnsentSource(st.records, { held }, st.age::now) else null,
        ).emit()
        return beats.snapshot().single()
    }

    private fun raw(r: HeartbeatRequest): JsonObject = Json.parseToJsonElement(r.raw).jsonObject

    @Test
    fun `携帯の生存信号の原文に未送信が載る`() {
        // Scenario: 携帯の生存信号の原文に未送信が載る
        (1..4).forEach { st.records.add(record("r$it")) }
        st.clock.advance(20 * hour)

        val raw = raw(beat())

        assertEquals(4, raw.getValue("unsent_records").jsonPrimitive.int)
        assertEquals("2026-12-04T16:00:00Z", raw.getValue("unsent_oldest_enqueued_at").jsonPrimitive.content)
    }

    @Test
    fun `携帯の未送信が 0 件なら件数だけを載せる`() {
        // Scenario: 携帯の未送信が 0 件なら件数だけを載せる
        val raw = raw(beat())

        assertEquals(0, raw.getValue("unsent_records").jsonPrimitive.int)
        assertFalse(raw.containsKey("unsent_oldest_enqueued_at"))
    }

    @Test
    fun `送らずに残している原本は未送信の件数に入らない`() {
        // Scenario: 送らずに残している原本は未送信の件数に入らない
        // 原本は記録の置き場に積まれず、別の置き場（原本の台帳）に残る。写真の記録は 0 件、ほかのソースの記録だけがある
        (1..30).forEach { st.records.add(record("o$it", source = SourceCadence.LOCATION.logicalSource)) }

        val raw = raw(beat(source = "c01-photo"))

        assertEquals(0, raw.getValue("unsent_records").jsonPrimitive.int)
        assertFalse(raw.containsKey("unsent_oldest_enqueued_at"))
    }

    @Test
    fun `携帯の生存信号の最上位の欄は変わらない`() {
        // Scenario: 携帯の生存信号の最上位の欄は変わらない
        (1..2).forEach { st.records.add(record("r$it")) }
        st.clock.advance(hour)

        val before = beat(withUnsent = false)
        val after = beat()

        val json = Json { encodeDefaults = true }
        fun keys(r: HeartbeatRequest) =
            Json.parseToJsonElement(json.encodeToString(HeartbeatRequest.serializer(), r)).jsonObject.keys.toList()
        assertEquals(keys(before), keys(after))
        assertEquals(1, after.contractVersion)
        assertEquals(1, CONTRACT_VERSION)
    }

    @Test
    fun `40 日続けて動いた携帯の未送信は 40 日前として載る`() {
        // Scenario: 40 日続けて動いた携帯の未送信は 40 日前として載る
        st.records.add(record("r1"))
        st.clock.advance(40 * day)

        assertEquals("2026-10-26T12:00:00Z", raw(beat()).getValue("unsent_oldest_enqueued_at").jsonPrimitive.content)
    }

    @Test
    fun `電源を切っていた 40 日は 30 日として数えて載る`() {
        // Scenario: 電源を切っていた 40 日は 30 日として数えて載る
        st.records.add(record("r1"))
        st.clock.reboot(wallGapMs = 40 * day)

        assertEquals("2026-11-05T12:00:00Z", raw(beat()).getValue("unsent_oldest_enqueued_at").jsonPrimitive.content)
    }

    @Test
    fun `原本の欠けの報告は未送信の件数に入らない`() {
        // Scenario: 原本の欠けの報告は未送信の件数に入らない
        val missing = Outbox(
            SegmentStore(File(st.dir, "missing"), MediaMissingReport.serializer(), st.unreadable, st.log),
            st.age::now,
        )
        missing.add(
            MediaMissingReport(
                "m1",
                "user-1",
                "device-1",
                "c01-photo",
                "a".repeat(64),
                "file_gone",
                "2026-12-02T12:00:00Z",
            ),
        )
        st.clock.advance(3 * day)

        val raw = raw(beat(source = "c01-photo"))

        assertEquals(1, missing.size())
        assertEquals(0, raw.getValue("unsent_records").jsonPrimitive.int)
    }

    @Test
    fun `積んでからの経過が負なら作った時刻で載る`() {
        // Scenario: 積んでからの経過が負なら作った時刻で載る
        st.clock.advance(hour)
        // 積んだ時の経過の時計の値を、いまより 5 分大きく焼く
        val future = st.age.now() + 5 * 60 * 1000L
        val outbox = Outbox(st.recordStore, { future })
        outbox.add(record("r1"))

        val raw = emitFor(outbox)

        assertEquals("2026-12-05T12:00:00Z", raw.getValue("unsent_oldest_enqueued_at").jsonPrimitive.content)
    }

    @Test
    fun `送れない記録の台帳の記録は携帯の生存信号の時刻に入らず件数に入る`() {
        // Scenario: 送れない記録の台帳の記録は携帯の生存信号の時刻に入らず件数に入る
        st.records.add(record("big"))
        st.clock.advance(20 * hour)
        st.records.add(record("a"))
        st.records.add(record("b"))
        st.clock.advance(20 * hour)
        // 台帳の記録は 40 時間前、残りの 2 件は 20 時間前
        val raw = raw(beat(held = setOf("big")))

        assertEquals(3, raw.getValue("unsent_records").jsonPrimitive.int)
        assertEquals("2026-12-04T16:00:00Z", raw.getValue("unsent_oldest_enqueued_at").jsonPrimitive.content)
    }

    @Test
    fun `送れない記録の台帳の記録だけなら携帯の生存信号は件数だけを載せる`() {
        // Scenario: 送れない記録の台帳の記録だけなら携帯の生存信号は件数だけを載せる
        st.records.add(record("big"))
        st.clock.advance(hour)

        val raw = raw(beat(held = setOf("big")))

        assertEquals(1, raw.getValue("unsent_records").jsonPrimitive.int)
        assertFalse(raw.containsKey("unsent_oldest_enqueued_at"))
    }

    @Test
    fun `未送信の元が無ければ原文に鍵を置かない`() {
        val raw = raw(beat(withUnsent = false))

        assertFalse(raw.containsKey("unsent_records"))
        assertTrue(raw.containsKey("alive"))
    }

    private fun emitFor(outbox: Outbox<IngestRequest>): JsonObject {
        val beats = testHeartbeatOutbox(tmp.newFolder())
        HeartbeatEmitter(
            outbox = beats,
            counters = AttemptCounters(now = { emittedAt }, intervalMs = FIX_INTERVAL_MS),
            userId = "user-1",
            deviceId = "device-1",
            logicalSource = LOGICAL_SOURCE,
            capability = { Capability.of(permission = true, sensor = true, network = true) },
            now = { emittedAt },
            newId = { "hb-1" },
            unsent = UnsentSource(outbox, { emptySet() }, st.age::now),
        ).emit()
        return raw(beats.snapshot().single())
    }
}
