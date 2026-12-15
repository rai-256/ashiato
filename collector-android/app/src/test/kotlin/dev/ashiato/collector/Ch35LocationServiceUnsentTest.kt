// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.Intent
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import java.time.Instant
import java.time.ZoneId

/**
 * CH35: 携帯の生存信号に未送信を載せる配線を、**本番の `LocationService`** で見る（review/code.md R1）。
 *
 * `Ch35HeartbeatUnsentTest` は `HeartbeatEmitter` を試験の中で組むので、`LocationService` が
 * `unsent = UnsentSource(...)` を渡し忘れても通った。ここはサービスごと起こし、積んだ生存信号の原文を読む。
 */
@RunWith(RobolectricTestRunner::class)
class Ch35LocationServiceUnsentTest {
    private fun start(): TestableLocationService =
        Robolectric.buildService(TestableLocationService::class.java, Intent())
            .create().startCommand(0, 1).get()

    private fun fix(id: String): IngestRequest =
        testFix(35.68, 139.76, 10f, Instant.parse("2026-09-08T02:00:00Z"))
            .toIngestRequest(id, "u", "d", ZoneId.of("Asia/Tokyo"))

    @Before
    fun setUp() {
        Config.overrideForTest(baseUrl = "http://127.0.0.1:1", apiToken = "t", userId = "u")
    }

    @After
    fun tearDown() {
        Config.clearOverrideForTest()
    }

    // Scenario: 携帯の生存信号の原文に未送信が載る
    @Test
    fun `本番のサービスが積む位置の生存信号の原文に未送信が載る`() {
        val service = start()
        service.outboxForTest.add(fix("r1"))
        service.outboxForTest.add(fix("r2"))

        service.beatScheduler.fire()

        val beat = service.heartbeatOutboxForTest.snapshot().last { it.logicalSource == LOGICAL_SOURCE }
        val raw = Json.parseToJsonElement(beat.raw).jsonObject
        assertEquals("未送信の件数が原文に無い: ${beat.raw}", 2, raw["unsent_records"]?.jsonPrimitive?.int)
        assertTrue("最も古い未送信の時刻が原文に無い: ${beat.raw}", raw.containsKey("unsent_oldest_enqueued_at"))
    }

    /** 起動時の生存信号の糸は、サービスを畳むと一緒に畳まれる（review/code.md R9。立て直しのたびに糸が残らない）。 */
    @Test
    fun `サービスを畳むと起動時の生存信号の糸も畳まれる`() {
        val controller = Robolectric.buildService(TestableLocationService::class.java, Intent())
        val service = controller.create().startCommand(0, 1).get()

        controller.destroy()

        assertTrue("起動時の生存信号の糸が残っている", service.startupBeatExecutorForTest.isShutdown)
    }
}
