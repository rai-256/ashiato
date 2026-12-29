// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File
import java.time.Instant

/** さかのぼって読む種類（写真と動画・アプリ利用・集計）が、止めた時間に従う（issue #612 の取り決め 4〜7・10）。 */
@RunWith(RobolectricTestRunner::class)
class PauseReadersTest {
    @get:Rule
    val tmp = TemporaryFolder()

    private val hour = 3_600_000L

    // ---------------------------------------------------------------- 写真と動画

    private class Media(dir: File) {
        val h = OriginalHarness(dir)
        val clock = object : DeviceClock {
            override fun wallMs() = h.env.wall.toEpochMilli()
            override fun monoMs() = h.env.wall.toEpochMilli()
            override fun bootCount() = 1
        }
        val pauses = PauseStore(File(dir, "pauses.json"), clock).also {
            h.env.pauses = it
            h.env.scanner = h.env.newScanner()
        }

        fun photo(id: Long, body: String) = h.photo(id, body, hoursAgo = 0)
        fun hours(n: Long) = h.env.advanceHours(n)
        fun shas() = h.env.photos().mapNotNull { it.payloadText("sha256") }
        fun answer(vararg spans: PauseSpan) = pauses.answer(clock, *spans)
        fun stop(n: Long) = pauses.start(listOf(PauseKind.MEDIA), null, clock.wallMs() + n * 3_600_000)

        /** 記録を送る。[stopped] の内容の記録は、S-01 が「受理、ただし入れない」（`id` が null）と答える */
        fun send(stopped: Set<String> = emptySet()) = h.recordSender { body ->
            val records = ingestJson.parseToJsonElement(body) as kotlinx.serialization.json.JsonArray
            val results = records.map { r -> if (stopped.any { it in r.toString() }) "null" else "\"x\"" }
            Outcome.Responded(200, results.joinToString(",", "[", "]") { """{"accepted":true,"id":$it}""" })
        }.also { it.listener = PausedRecordLink(h.link, pauses) }.flush()
    }

    // Scenario: 止めた時間に撮った写真は、再開した後にも送られない
    @Test
    fun `止めている間は一覧もファイルも開かず 再開した後も止めた時間の写真を入れない`() {
        val m = Media(tmp.newFolder())
        m.photo(1, "before")
        m.h.scan()
        m.hours(1)
        m.stop(2)
        m.photo(2, "at the start of the pause")
        m.hours(1)
        m.photo(3, "in the pause")
        val attempts = m.h.env.files.attempts
        assertTrue(m.h.scan() is MediaScanResult.Unavailable)
        assertEquals(attempts, m.h.env.files.attempts)
        assertEquals(1, m.shas().size)
        m.hours(1)
        m.photo(4, "at the end of the pause")
        m.h.scan()
        // 翌日の全部の突き合わせでも、作り直しても拾わない
        m.hours(25)
        m.h.env.scanner = m.h.env.newScanner()
        m.h.scan()
        assertEquals(listOf(1L, 4L).map(m.h::shaOf), m.shas())
        assertEquals(2, m.h.env.originals.all().size)
        // 止めた時間の写真を消しても「消えた」と報告しない（在る事を知らせてしまう）
        m.h.env.listing.remove(PRIMARY, 3)
        m.hours(25)
        m.h.scan()
        assertEquals(0, m.h.env.vanished().size)
    }

    // Scenario: 早めに再開したのを後で知ったら、その間の写真とアプリ利用を拾う
    @Test
    fun `止めていない事になった時間の写真は さかのぼって拾う`() {
        val m = Media(tmp.newFolder())
        val start = m.clock.wallMs()
        m.answer(PauseSpan.of(start, start + 6 * hour))
        m.hours(1)
        m.photo(1, "paused, then resumed on the web")
        m.hours(2)
        m.photo(2, "after the early resume")
        m.hours(4)
        m.h.scan()
        assertEquals(0, m.shas().size)
        // 本当は 2 時間で再開していた
        m.answer(PauseSpan.of(start, start + 2 * hour))
        assertNotNull(m.pauses.rereadFrom(PauseReread.MEDIA))
        m.h.scan()
        assertEquals(listOf(m.h.shaOf(2)), m.shas())
        assertNull("読み直しは 1 度", m.pauses.rereadFrom(PauseReread.MEDIA))
    }

    /** 開けない写真が 1 枚あっても、全部読みを契機ごとに繰り返さない。開けるようになれば、毎日の突き合わせで拾う。 */
    @Test
    fun `開けない写真が残っても 読み直しは 1 度で終わり 後で拾う`() {
        val m = Media(tmp.newFolder())
        val start = m.clock.wallMs()
        m.answer(PauseSpan.of(start, start + 3 * hour))
        m.photo(1, "in the pause, readable")
        m.photo(2, "in the pause, stuck")
        m.hours(4)
        m.h.scan()
        m.answer(PauseSpan.of(start - 2 * hour, start - hour))
        m.h.env.files.unreadableIds += 2L
        m.h.scan()
        assertEquals(listOf(m.h.shaOf(1)), m.shas())
        assertNull("全部読みを繰り返す", m.pauses.rereadFrom(PauseReread.MEDIA))
        m.h.env.files.unreadableIds.clear()
        m.hours(25)
        m.h.scan()
        assertEquals(listOf(1L, 2L).map(m.h::shaOf), m.shas())
    }

    // Scenario: 止めた時間の画像と同じ中身を保存し直したら、原本も届く
    @Test
    fun `止めた時間の画像を保存し直したら 新しい記録と原本が送られる`() {
        for (known in listOf(true, false)) {
            val m = Media(tmp.newFolder())
            // known: 携帯も停止を知っている。そうでなければ、S-01 だけが知っていて id が null で返る
            if (known) m.stop(1)
            m.photo(1, "same bytes")
            val sha = m.h.shaOf(1)
            if (!known) {
                m.h.scan()
                m.send(stopped = setOf(sha))
                assertEquals("止めた時間の原本は待たない", 0, m.h.env.originals.all().size)
                m.answer(PauseSpan.of(m.clock.wallMs() - 1000, m.clock.wallMs() + hour))
            }
            m.hours(2)
            m.photo(2, "same bytes")
            m.h.scan()
            m.send()
            m.h.uploader.run()
            assertEquals("$known", setOf(sha), m.h.transport.stored.keys)
        }
    }

    /** 前の記録の原本がまだ送り待ちの時に、同じ中身の記録がもう 1 つ積まれ、そちらだけが止めた時間の物だった。 */
    @Test
    fun `新しい記録が入らなくても 前に受理された記録の原本は送る`() {
        val m = Media(tmp.newFolder())
        m.photo(1, "same bytes")
        val taken = m.clock.wallMs()
        m.h.scan()
        m.send()
        val sha = m.h.shaOf(1)
        assertEquals(ORIGINAL_READY, m.h.env.originals.get(sha)?.state)
        m.hours(1)
        // 前の記録は、後から届いた停止で S-01 が隠した。同じ中身を保存し直すと新しい記録になり、原本はその受理を待つ
        m.answer(PauseSpan.of(taken - 1000, taken + 1000))
        m.photo(2, "same bytes")
        m.h.scan()
        assertEquals(listOf(sha), m.shas())
        assertEquals(ORIGINAL_AWAITING_RECORD, m.h.env.originals.get(sha)?.state)
        m.send(stopped = setOf(sha))
        assertEquals(ORIGINAL_READY, m.h.env.originals.get(sha)?.state)
        assertEquals(0, m.h.missingReports().size)
    }

    /** 撮影時刻に時差が無い写真は、記録と同じに端末の地域で読む。ずれて控えると、後の別の停止の物に見えて拾わない。 */
    @Test
    fun `撮影時刻に時差が無い写真も さかのぼって拾う`() {
        for (offset in listOf("+09:00", null)) {
            val m = Media(tmp.newFolder())
            val start = m.clock.wallMs()
            val taken = m.h.env.wall.plusSeconds(3600).atZone(java.time.ZoneId.of("Asia/Tokyo"))
            val raw = java.time.format.DateTimeFormatter.ofPattern("yyyy:MM:dd HH:mm:ss").format(taken)
            m.h.env.files.metaOf = { MediaFileMeta(kind = it.kind, takenAtRaw = raw, offsetRaw = offset) }
            m.answer(PauseSpan.of(start, start + 6 * hour))
            m.hours(1)
            m.photo(1, "a")
            m.hours(6)
            m.h.scan()
            // 毎日の突き合わせで、止めた時間の写真を開き直さない
            val opened = m.h.env.files.opened
            m.hours(1)
            m.h.scan()
            assertEquals("$offset", opened, m.h.env.files.opened)
            assertEquals(0, m.shas().size)
            m.hours(2)
            val later = PauseSpan.of(start + 9 * hour, start + 12 * hour)
            m.answer(PauseSpan.of(start, start + hour / 2), later)
            m.hours(3)
            m.h.scan()
            assertEquals("$offset", 1, m.shas().size)
        }
    }

    /** S-01 だけが知っていた停止で入らなかった写真も、止めていない事になったら積み直す。食い違ったままなら送り続けない。 */
    @Test
    fun `入らなかった写真は 止めていない事になったら積み直す`() {
        for (learned in listOf(true, false)) {
            val m = Media(tmp.newFolder())
            val t0 = m.clock.wallMs()
            m.photo(1, "a")
            val sha = m.h.shaOf(1)
            m.h.scan()
            m.send(stopped = setOf(sha))
            assertEquals(0, m.shas().size)
            // learned: 停止を 1 度は知る。そうでなければ、知る前に再開されていて、答えに 1 度も出ない
            if (learned) {
                m.answer(PauseSpan.of(t0 - hour, t0 + hour))
                m.hours(2)
                m.h.scan()
                assertEquals(0, m.shas().size)
            }
            m.answer(PauseSpan.of(t0 - hour, t0 - 1))
            m.h.scan()
            assertEquals("$learned", 1, m.shas().size)
            m.send()
            assertEquals(ORIGINAL_READY, m.h.env.originals.get(sha)?.state)
            m.hours(30)
            m.h.scan()
            assertEquals("積み直しは 1 度", 0, m.shas().size)
        }
        val m = Media(tmp.newFolder())
        m.photo(1, "a")
        var sent = 0
        repeat(20) {
            m.h.scan()
            sent += m.shas().size
            m.send(stopped = setOf(m.h.shaOf(1)))
            m.hours(1)
        }
        assertTrue("$sent", sent in 2..10)
    }

    // ---------------------------------------------------------------- アプリ利用

    /** 読み直しで窓を戻しても、もう取れていた期間を「取れなかった」と書かない。 */
    @Test
    fun `読み直しは 取れていた期間を欠けにしない`() {
        val t0 = Instant.parse("2026-05-20T09:00:00Z").toEpochMilli()
        val events = (0..60).map { usageEvent(at(t0 + 72 * hour + it * 6 * hour)) }
        val env = UsageTestEnv(tmp.newFolder(), FakeUsageSource(events))
        env.collect()
        env.pauses.answer(env.clock, PauseSpan.of(t0 + hour, t0 + 4 * hour))
        repeat(13 * 4) {
            env.advance(6 * hour)
            env.collect()
        }
        fun gaps() = env.records().count { it.payloadText("kind") == "gap" }
        val before = gaps()
        env.pauses.answer(env.clock, PauseSpan.of(t0 + hour, t0 + 2 * hour))
        env.collect()
        assertEquals(before, gaps())
        assertNull(env.pauses.rereadFrom(PauseReread.USAGE_EVENTS))
    }

    private fun at(ms: Long) = Instant.ofEpochMilli(ms).toString()

    /** イベントを約 10 日で消す取得元。 */
    private class Forgetting(private val clock: () -> Instant, private val events: List<UsageEventSnapshot>) :
        UsageSource by FakeUsageSource() {
        val ends = mutableListOf<Instant>()
        override fun events(window: CollectionWindow): EventsResult {
            ends += window.end
            val floor = clock().minusSeconds(10L * 24 * 3600)
            return EventsResult.Events(
                events.filter { it.at >= maxOf(floor, window.begin) && it.at < minOf(window.end, clock()) },
            )
        }
    }

    // Scenario: 10 日を超えて止めても、止める直前のアプリ利用が残る
    @Test
    fun `10 日を超えて止めても 止め始めまでのアプリ利用が残り 止めた時間は読まない`() {
        val t0 = Instant.parse("2026-05-20T09:00:00Z").toEpochMilli()
        val min = 60_000L
        // 前の読み取り 0 分・止め始め 20 分・気づくのが遅れた分 [late]・再開は [days] 日後
        for ((late, days) in listOf(0L to 12, 5 * min to 12, 3 * hour to 12, 3 * hour to 2)) {
            val start = t0 + 20 * min
            val end = start + days * 24 * hour
            val used = listOf(t0 + 10 * min, start - 1, start, start + 2 * min, end - 1, end)
            val events = used.map { usageEvent(at(it)) }
            lateinit var env: UsageTestEnv
            val source = Forgetting({ env.now }, events)
            env = UsageTestEnv(tmp.newFolder(), source)
            env.collect()
            env.pauses.start(listOf(PauseKind.APP_USAGE), start, end)
            env.advance(20 * min + late)
            repeat(3) {
                env.adapter().finishBefore(checkNotNull(env.pauses.pausedSince(PauseKind.APP_USAGE)), env.now)
                env.restart()
            }
            assertEquals("止めた時間を読んだ・繰り返した", listOf(t0, start).map(Instant::ofEpochMilli), source.ends)
            env.advance(end + min - (start + late))
            assertNull(env.pauses.pausedSince(PauseKind.APP_USAGE))
            env.collect()
            assertEquals(
                "late=$late days=$days",
                listOf(t0 + 10 * min, start - 1, end).map(::at),
                // 重ね幅の分は 2 度積まれ、S-01 が 1 件に畳む
                env.records().map { it.eventTime }.distinct(),
            )
        }
    }

    /** 携帯の時計が遅れていて、サーバの書いた止め始めが今より先に見えても、読み切りは落ちない。 */
    @Test
    fun `止め始めが今より先に見えても 今までの分を読む`() {
        val t0 = Instant.parse("2026-05-20T09:00:00Z").toEpochMilli()
        val env = UsageTestEnv(tmp.newFolder(), FakeUsageSource(listOf(usageEvent(at(t0 + hour)))))
        env.collect()
        env.advance(2 * hour)
        env.adapter().finishBefore(env.now.plusSeconds(1200), env.now)
        assertEquals(1, env.records().count { it.eventTime == at(t0 + hour) })
        assertEquals(env.now, env.savedEnd())
    }

    private fun rollupAdapter(
        dir: File,
        source: UsageSource,
        outbox: Outbox<IngestRequest>,
        pauses: PauseStore,
    ): AppUsageRollupSourceAdapter {
        val name = APP_USAGE_ROLLUP_LOGICAL_SOURCE
        var ids = 0
        return AppUsageRollupSourceAdapter(
            source = source,
            outbox = outbox,
            progressStore = UsageRollupProgressStore(usageRollupProgressFile(dir, name), name) {},
            seenStore = UsageRollupSeenStore(usageRollupSeenFile(dir, name), name) {},
            labels = { "例" },
            userId = { "user-1" },
            deviceId = "device-1",
            zone = { java.time.ZoneId.of("Asia/Tokyo") },
            newId = { "r${ids++}" },
            capabilityOf = { Capability.of(permission = true, sensor = true, network = true) },
            pauses = pauses,
        )
    }

    /** 長く止めている間に、その前の停止がもっと早く再開していたと分かったら、止めている間でも集計を読み直す（待つと消える）。 */
    // Scenario: 長く止めている間に、前の停止の早めの再開が分かったら、消える前にアプリ利用を拾う
    @Test
    fun `長い停止の間に 前の停止が早く終わっていたと分かったら 集計を読み直す`() {
        val dir = tmp.newFolder()
        val clock = FakeDeviceClock(wall = Instant.parse("2026-05-05T00:30:00Z").toEpochMilli())
        val pauses = PauseStore(File(dir, "pauses.json"), clock)
        val box = usageRollup(firstAt = "2026-05-02T00:00:00Z", lastAt = "2026-05-03T00:00:00Z")
        val source = FakeUsageSource(storedRollups = mapOf(UsageGranularity.DAILY to listOf(box)))
        val outbox = testOutbox(File(dir, "outbox"))
        val adapter = rollupAdapter(dir, source, outbox, pauses)
        fun ms(text: String) = Instant.parse(text).toEpochMilli()
        val long = PauseSpan.of(ms("2026-05-05T00:00:00Z"), ms("2026-05-25T00:00:00Z"))
        pauses.start(listOf(PauseKind.APP_USAGE), long.startUs / US_PER_MS, long.endUs / US_PER_MS)
        fun finish() = adapter.finishBefore(
            checkNotNull(pauses.pausedSince(PauseKind.APP_USAGE)),
            Instant.ofEpochMilli(clock.wall),
        )
        pauses.answer(clock, PauseSpan.of(ms("2026-05-01T00:00:00Z"), ms("2026-05-04T00:00:00Z")), long)
        finish()
        assertEquals(0, outbox.size())
        pauses.answer(clock, PauseSpan.of(ms("2026-05-01T00:00:00Z"), ms("2026-05-01T12:00:00Z")), long)
        finish()
        assertEquals(1, outbox.size())
        val reads = source.rollupQueries.size
        finish()
        assertEquals("読み直しは 1 度", reads, source.rollupQueries.size)
    }

    /** 置き場に書けなかった集計は、読み切った事にしない。 */
    @Test
    fun `集計を置き場に書けなければ 止めている間も試し直す`() {
        val dir = tmp.newFolder()
        val clock = FakeDeviceClock(wall = Instant.parse("2026-05-03T00:30:00Z").toEpochMilli())
        val pauses = PauseStore(File(dir, "pauses.json"), clock)
        val source = FakeUsageSource(storedRollups = mapOf(UsageGranularity.DAILY to listOf(usageRollup())))
        val blocked = File(dir, "blocked").apply { writeText("ディレクトリではない") }
        val adapter = rollupAdapter(dir, source, testOutbox(File(blocked, "outbox")), pauses)
        pauses.start(listOf(PauseKind.APP_USAGE), null, clock.wall + 12 * 24 * hour)
        val since = checkNotNull(pauses.pausedSince(PauseKind.APP_USAGE))
        adapter.finishBefore(since, since)
        val reads = source.rollupQueries.size
        adapter.finishBefore(since, since)
        assertTrue(source.rollupQueries.size > reads)
    }

    /** 写真を読む前に止める時間を聞く。聞いて止まっていると分かれば、1 枚も開かない。 */
    @Test
    fun `写真を読む前に聞き 止まっていれば開かない`() {
        val m = Media(tmp.newFolder())
        m.photo(1, "before")
        val scanner = m.h.env.newScanner { m.stop(1) }
        assertTrue(scanner.scan() is MediaScanResult.Unavailable)
        assertEquals(0, m.h.env.files.attempts)
    }

    /** たくさん読んでいる途中で止めたら、次の頁を開かない。読み終えていない分は、再開した後に拾う。 */
    @Test
    fun `写真を読んでいる途中で止めたら 残りは再開した後に拾う`() {
        val m = Media(tmp.newFolder())
        val count = SCAN_BATCH + 1L
        for (id in 1..count) m.photo(id, "p$id")
        m.hours(1)
        val files = m.h.env.files
        files.metaOf = { item ->
            if (files.attempts == 1) m.stop(2)
            MediaFileMeta(kind = item.kind)
        }
        m.h.scan()
        assertEquals(SCAN_BATCH, files.attempts)
        m.hours(3)
        m.h.scan()
        assertEquals(count.toInt(), m.shas().distinct().size)
    }

    /** 前の日の合計が確定した後、次の契機の前に長く止めても、確定した箱が残る。止め始めより後は問い合わせない。 */
    // Scenario: 10 日を超えて止めても、止める直前のアプリ利用が残る
    @Test
    fun `集計も 止め始めまでの箱を読み切ってから休む`() {
        val dir = tmp.newFolder()
        val clock = FakeDeviceClock(wall = Instant.parse("2026-05-02T00:30:00Z").toEpochMilli())
        val pauses = PauseStore(File(dir, "pauses.json"), clock)
        val yesterday = usageRollup(firstAt = "2026-05-01T00:00:00Z", lastAt = "2026-05-02T00:00:00Z")
        val today = usageRollup(firstAt = "2026-05-02T00:00:00Z", lastAt = "2026-05-02T02:00:00Z")
        val source = FakeUsageSource(
            storedRollups = mapOf(UsageGranularity.DAILY to listOf(yesterday, today)),
            unreadable = "locked",
        )
        val outbox = testOutbox(File(dir, "outbox"))
        val adapter = rollupAdapter(dir, source, outbox, pauses)
        pauses.start(listOf(PauseKind.APP_USAGE), null, clock.wall + 12 * 24 * hour)
        val since = checkNotNull(pauses.pausedSince(PauseKind.APP_USAGE))
        clock.advance(6 * hour)
        val now = Instant.ofEpochMilli(clock.wall)
        // 読めなければ、次の契機でもう一度試す
        adapter.finishBefore(since, now)
        assertEquals(0, outbox.size())
        source.unreadable = null
        // 携帯の時計が遅れていて止め始めがまだ先に見えるうちの読みは、読み切りに数えない
        adapter.finishBefore(since, since.minusSeconds(1200))
        val early = source.rollupQueries.size
        adapter.finishBefore(since, now)
        assertTrue(source.rollupQueries.size > early)
        assertEquals("止めた時間に入る今日の箱は積まない", 1, outbox.size())
        assertTrue(source.rollupQueries.none { it.second.end.isAfter(since) })
        val reads = source.rollupQueries.size
        adapter.finishBefore(since, now)
        assertEquals("読み切ったら、もう読まない", reads, source.rollupQueries.size)
    }

    // Scenario: 早めに再開したのを後で知ったら、その間の写真とアプリ利用を拾う
    @Test
    fun `アプリ利用は止めた時間の分だけを飛ばし 早めの再開を後で知ったら拾う`() {
        val t0 = Instant.parse("2026-05-20T09:00:00Z").toEpochMilli()
        val events = listOf(-1L, 0L, hour, 3 * hour - 1, 3 * hour, 4 * hour).map { usageEvent(at(t0 + it)) }
        val env = UsageTestEnv(tmp.newFolder(), FakeUsageSource(events))
        fun seen() = env.records().filter { it.payloadText("kind") != "gap" }.map { it.eventTime }.distinct().sorted()
        env.collect()
        env.pauses.answer(env.clock, PauseSpan.of(t0, t0 + 3 * hour))
        env.advance(5 * hour)
        env.collect()
        assertEquals(listOf(-1L, 3 * hour, 4 * hour).map { at(t0 + it) }, seen())
        env.pauses.answer(env.clock, PauseSpan.of(t0, t0 + hour))
        env.advance(hour)
        env.collect()
        assertEquals(listOf(-1L, hour, 3 * hour - 1, 3 * hour, 4 * hour).map { at(t0 + it) }, seen())
        assertNull(env.pauses.rereadFrom(PauseReread.USAGE_EVENTS))
    }

    @Test
    fun `取れなかった期間の記録から 本人が止めていた時間を除く`() {
        val t0 = Instant.parse("2026-05-20T09:00:00Z").toEpochMilli()
        val env = UsageTestEnv(tmp.newFolder(), FakeUsageSource(listOf(usageEvent("2026-05-25T00:00:00Z"))))
        env.collect()
        val before = env.records().size
        env.pauses.answer(env.clock, PauseSpan.of(t0 + 24 * hour, t0 + 48 * hour))
        env.advance(13 * 24 * hour)
        env.collect()
        val gaps = env.records().drop(before).filter { it.rawText("kind") == USAGE_GAP_KIND }
        assertEquals(
            listOf(at(t0) to at(t0 + 24 * hour), at(t0 + 48 * hour) to at(t0 + 72 * hour)),
            gaps.map { it.rawText("begin") to it.rawText("end") },
        )
    }

    @Test
    fun `読み直しは置き場に書けるまで終わりにしない`() {
        val t0 = Instant.parse("2026-05-20T09:00:00Z").toEpochMilli()
        val env = UsageTestEnv(tmp.newFolder(), FakeUsageSource(listOf(usageEvent(at(t0 + hour)))))
        env.collect()
        env.pauses.start(listOf(PauseKind.APP_USAGE), null, t0 + 3 * hour)
        env.advance(4 * hour)
        env.collect()
        env.pauses.reject(env.pauses.unsentOps().single().id)
        env.blockOutbox()
        env.restart()
        env.collect()
        assertNotNull(env.pauses.rereadFrom(PauseReread.USAGE_EVENTS))
        env.outbox = testOutbox(File(env.dir, "outbox"))
        env.restart()
        env.collect()
        assertEquals(1, env.records().count { it.eventTime == at(t0 + hour) })
        assertNull(env.pauses.rereadFrom(PauseReread.USAGE_EVENTS))
    }

    @Test
    fun `集計は止めた時間の箱を台帳にも入れず 断られたら積む`() {
        val dir = tmp.newFolder()
        val clock = FakeDeviceClock(wall = Instant.parse("2026-05-01T00:00:00Z").toEpochMilli())
        val pauses = PauseStore(File(dir, "pauses.json"), clock)
        pauses.start(listOf(PauseKind.APP_USAGE), null, clock.wall + 10 * 24 * hour)
        clock.advance(20 * 24 * hour)
        val outbox = testOutbox(File(dir, "outbox"))
        val after = usageRollup(firstAt = "2026-05-15T00:00:00Z", lastAt = "2026-05-16T00:00:00Z")
        val source = FakeUsageSource(storedRollups = mapOf(UsageGranularity.DAILY to listOf(usageRollup(), after)))
        var ids = 0
        val name = APP_USAGE_ROLLUP_LOGICAL_SOURCE
        val adapter = AppUsageRollupSourceAdapter(
            source = source,
            outbox = outbox,
            progressStore = UsageRollupProgressStore(usageRollupProgressFile(dir, name), name) {},
            seenStore = UsageRollupSeenStore(usageRollupSeenFile(dir, name), name) {},
            labels = { "例" },
            userId = { "user-1" },
            deviceId = "device-1",
            zone = { java.time.ZoneId.of("Asia/Tokyo") },
            newId = { "r${ids++}" },
            capabilityOf = { Capability.of(permission = true, sensor = true, network = true) },
            pauses = pauses,
        )
        fun collect() {
            val now = Instant.ofEpochMilli(clock.wall)
            adapter.collect(CollectionWindow(now.minusMillis(USAGE_INTERVAL_MS), now))
        }
        collect()
        assertEquals(1, outbox.size())
        pauses.reject(pauses.unsentOps().single().id)
        collect()
        assertEquals(2, outbox.size())
        collect()
        assertEquals("読み直しは 1 度", 2, outbox.size())
        assertNull(pauses.rereadFrom(PauseReread.USAGE_ROLLUPS))
        // S-01 が入れなかった箱は、台帳にあっても 1 度だけ積み直す
        pauses.notStored(listOf(outbox.snapshot().first()))
        collect()
        assertEquals(3, outbox.size())
        collect()
        assertEquals(3, outbox.size())
    }
}

/** S-01 が、どの種類も [spans] を止めた時間だと答えた。 */
private fun PauseStore.answer(clock: DeviceClock, vararg spans: PauseSpan) = answered(
    PauseAnswer(
        nowUs = clock.wallMs() * US_PER_MS,
        spans = PauseKind.entries.associateWith { spans.toList() },
        open = emptyList(),
        monoMs = clock.monoMs(),
        boot = clock.bootCount(),
    ),
    emptySet(),
)
