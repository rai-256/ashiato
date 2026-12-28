// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.app.AlarmManager
import android.content.Intent
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import java.io.File
import java.time.Instant

/** 組み立てた `LocationService` が、止める時間に従う（issue #612）。 */
@RunWith(RobolectricTestRunner::class)
class PauseServiceTest {
    private class Service : TestableLocationService() {
        val alerts = mutableListOf<String>()
        override fun newServerAlertGet(): (String) -> Outcome = { q ->
            alerts += q
            Outcome.Responded(200, "{\"status\":\"ready\",\"alerts\":[]}")
        }

        override fun pauseStore() = shared

        override fun newCounterStore(logicalSource: String): CounterStore =
            MemoryCounterStore().apply { counting?.let { save(it, 0) } }
    }

    private val clock = FakeDeviceClock(wall = System.currentTimeMillis())
    private val hour = 3_600_000L

    @Before
    fun setUp() {
        shared = PauseStore(File(RuntimeEnvironment.getApplication().filesDir, "p/pauses.json"), clock)
        Config.overrideForTest(baseUrl = "http://127.0.0.1:1", apiToken = "t", userId = "u")
    }

    @After
    fun tearDown() {
        counting = null
        Config.clearOverrideForTest()
    }

    private fun create() = Robolectric.buildService(Service::class.java, Intent()).create()
    private fun start() = create().startCommand(0, 1).get()
    private fun Service.tick() = sourceSchedulers.getValue(LOGICAL_SOURCE).fire()

    // Scenario: 携帯で押すと、圏外でもその場で位置が止まる
    @Test
    fun `押したらその場で位置の登録を外し 再開したら登録し直す`() {
        val s = start()
        assertEquals(1, s.source.starts)
        shared.start(listOf(PauseKind.LOCATION), null, clock.wall + hour)
        assertTrue(s.source.stopped)
        // 遅れて届いた 1 点も溜めない
        s.source.deliver(Instant.ofEpochMilli(clock.wall + 1000))
        assertEquals(0, s.fixes())
        shared.resume(shared.views().single())
        assertEquals(2, s.source.starts)
        clock.advance(1000)
        s.source.deliver(Instant.ofEpochMilli(clock.wall))
        assertEquals(1, s.fixes())
    }

    private fun Service.fixes() = outboxForTest.snapshot().count { it.logicalSource == LOGICAL_SOURCE }

    @Test
    fun `予定の時刻と終わりの時刻に 知らせが来なくても刻みで止まり 再開する`() {
        val s = start()
        shared.start(listOf(PauseKind.LOCATION), clock.wall + hour, clock.wall + 2 * hour)
        assertFalse(s.source.stopped)
        clock.advance(hour)
        s.tick()
        assertTrue(s.source.stopped)
        assertEquals(1, s.source.starts)
        clock.advance(hour)
        s.tick()
        assertEquals(2, s.source.starts)
    }

    @Test
    fun `境目の知らせだけでも止まり 再開する`() {
        val s = start()
        shared.start(listOf(PauseKind.LOCATION), clock.wall + hour, clock.wall + 2 * hour)
        val app = RuntimeEnvironment.getApplication()
        fun edge() {
            app.sendBroadcast(Intent(PauseEdge.ACTION).setPackage(app.packageName))
            org.robolectric.shadows.ShadowLooper.idleMainLooper()
        }
        fun alarms() = shadowOf(app.getSystemService(AlarmManager::class.java)).scheduledAlarms
            .filter { shadowOf(it.operation).savedIntent.action == PauseEdge.ACTION }
            .map { it.triggerAtTime }
        assertEquals(clock.wall + hour, alarms().single())
        clock.advance(hour)
        edge()
        assertTrue(s.source.stopped)
        assertEquals(clock.wall + hour, alarms().single())
        clock.advance(hour)
        edge()
        assertEquals(2, s.source.starts)
        assertTrue(alarms().isEmpty())
    }

    // Scenario: 止めたまま再起動しても止まっていて、時間が来れば再開する
    @Test
    fun `止めたまま起動し直しても位置を登録せず 時間が来たら始める`() {
        shared.start(listOf(PauseKind.LOCATION), null, clock.wall + hour)
        val s = start()
        assertEquals(0, s.source.starts)
        clock.advance(hour)
        s.tick()
        assertEquals(1, s.source.starts)
    }

    /** 位置を止めても、携帯がサーバの異常を聞く刻みは黙らない（本人の決定）。生存信号は試行 0 で、いまの許可のまま出る。 */
    // Scenario: 位置を止めても、サーバの異常の知らせは途切れない
    @Test
    fun `位置を止めても 生存信号と 途切れ・空き・サーバの異常の問い合わせは続く`() {
        val s = start()
        shared.start(PauseKind.entries, null, clock.wall + 100 * hour)
        repeat(3) {
            fun asked() = listOf(s.outageQueries.size, s.storageQueries.size, s.alerts.size)
            val before = asked()
            val beats = s.heartbeatOutboxForTest.size()
            s.beatScheduler.fire()
            assertEquals(before.map { it + 1 }, asked())
            assertEquals(beats + 1, s.heartbeatOutboxForTest.size())
            assertTrue(s.heartbeatOutboxForTest.snapshot().last().capturable)
        }
        assertFalse(s.beatScheduler.cancelled || s.scheduler.cancelled)
    }

    /** 止めた時間は「取れるはずだった回数」に数えない（取得率が落ちて、故障と見分けが付かなくなる）。 */
    @Test
    fun `止めた時間は取得の試行に数えない`() {
        val from = Instant.parse("2026-12-28T00:00:00Z")
        var now = from
        val counters = AttemptCounters({ now }, intervalMs = 60_000, stoppedMs = { a, b ->
            val span = PauseSpan.of(from.toEpochMilli() + 10 * 60_000, from.toEpochMilli() + hour)
            maxOf(0, minOf(span.endUs, b.toMicros()) - maxOf(span.startUs, a.toMicros())) / US_PER_MS
        })
        now = from.plusSeconds(3600)
        assertEquals(10, counters.peek().attempts)
    }

    /** 組み立てた信号が、控えの停止を引いている。2 時間のうち、後ろの 90 分を止めていた。 */
    @Test
    fun `生存信号の試行は 止めていなかった 30 分だけ`() {
        val start = clock.wall - 90 * 60_000
        val spans = listOf(PauseSpan.of(start, clock.wall + hour))
        shared.answered(
            PauseAnswer(clock.wall * US_PER_MS, PauseKind.entries.associateWith { spans }, emptyList(), clock.mono, 1),
            emptySet(),
        )
        counting = Instant.ofEpochMilli(clock.wall - 2 * hour)
        val beat = start().heartbeatOutboxForTest.snapshot().first { it.logicalSource == LOGICAL_SOURCE }
        assertTrue("${beat.attempts}", beat.attempts in 29..31)
        assertEquals(0, beat.successes)
    }

    @Test
    fun `止めた種類だけを休み 選んでいない種類は今までどおり`() {
        val usage = FakeUsageSource(listOf(usageEvent(Instant.now().minusSeconds(60).toString())))
        val c = Robolectric.buildService(Service::class.java, Intent())
        val s = c.get().apply { this.usage = usage }
        c.create()
        shared.start(listOf(PauseKind.LOCATION, PauseKind.MEDIA), null, clock.wall + hour)
        c.startCommand(0, 1)
        assertEquals(0, s.source.starts)
        assertTrue(usage.eventQueries.isNotEmpty())
        val reads = usage.eventQueries.size
        shared.start(listOf(PauseKind.APP_USAGE), null, clock.wall + hour)
        s.sourceSchedulers.getValue(APP_USAGE_LOGICAL_SOURCE).fire()
        assertEquals("止めたのに読んだ", reads, usage.eventQueries.size)
        shared.resume(shared.views().single { it.kinds == listOf(PauseKind.APP_USAGE) })
        assertTrue("再開したらすぐ読む", usage.eventQueries.size > reads)
        assertEquals("位置は止まったまま", 0, s.source.starts)
    }

    /** 系統の違うサーバ（開発用など）の停止には従わない。合っていると分かれば、次の契機から聞く。 */
    @Test
    fun `系統の違うサーバには止める時間を聞かず 直れば聞く`() {
        val c = create()
        val s = c.get()
        val same = s.contractReply as Outcome.Responded
        s.contractReply = same.copy(headers = mapOf("Ashiato-Channel" to "dev"))
        s.pauseQueries.clear()
        c.startCommand(0, 1)
        s.scheduler.fire()
        assertTrue(s.pauseQueries.isEmpty())
        s.contractReply = Outcome.Unreachable("test")
        s.scheduler.fire()
        assertTrue(s.pauseQueries.isEmpty())
        s.contractReply = same
        clock.advance(hour)
        s.scheduler.fire()
        assertTrue(s.pauseQueries.isNotEmpty())
    }

    // Scenario: 停止を知らないサーバでも、収集と送信は続く
    @Test
    fun `前のサーバでも収集と送信は今までどおり 操作は記録より先に送る`() {
        val s = start()
        s.pausesReply = { Outcome.Responded(404, "") }
        s.source.deliver(Instant.now())
        s.posted.clear()
        s.scheduler.fire()
        assertEquals(1, s.source.starts)
        assertTrue(s.posted.any { it.first == "/ingest" })
        assertTrue(s.posted.none { it.first == "/pauses" })
        s.source.deliver(Instant.now().plusSeconds(1))
        s.posted.clear()
        shared.start(listOf(PauseKind.APP_USAGE), null, clock.wall + hour)
        s.scheduler.fire()
        val paths = s.posted.map { it.first }
        assertTrue("$paths", paths.indexOf("/pauses") in 0 until paths.indexOf("/ingest"))
    }

    private companion object {
        /** 生存信号の数えの始まり（null なら今から） */
        var counting: Instant? = null
        lateinit var shared: PauseStore
    }
}
