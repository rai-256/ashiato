// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.content.Context
import android.content.Intent
import android.os.SystemClock
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.rule.GrantPermissionRule
import java.io.File
import java.time.Instant
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** CH46 の携帯向け本物の量の未送信試験。 */
@RunWith(AndroidJUnit4::class)
class Ch46VolumeInstrumentedTest {
    @get:Rule
    val permissions: GrantPermissionRule = GrantPermissionRule.grant(
        Manifest.permission.ACCESS_FINE_LOCATION,
        Manifest.permission.ACCESS_COARSE_LOCATION,
        Manifest.permission.ACCESS_BACKGROUND_LOCATION,
        Manifest.permission.POST_NOTIFICATIONS,
        *mediaPermissionsToAsk(android.os.Build.VERSION.SDK_INT).toTypedArray(),
    )

    private val context: Context get() = ApplicationProvider.getApplicationContext()
    private val outboxDir get() = File(context.filesDir, LocationService.OUTBOX_DIR)
    private var server: FakeIngestServer? = null

    @Before
    fun clean() {
        context.stopService(Intent(context, LocationService::class.java))
        outboxDir.deleteRecursively()
        File(context.filesDir, "outbox.jsonl").delete()
        File(context.filesDir, "heartbeat.jsonl").delete()
    }

    @After
    fun tearDown() {
        context.stopService(Intent(context, LocationService::class.java))
        Config.clearOverrideForTest()
        server?.close()
        disableMockLocations(context)
        outboxDir.deleteRecursively()
    }

    // Scenario: 90 日より古い控えの未送信を本物の量で積んでも、携帯は捨てずに送る
    @Test
    fun ninetyOneDayOldBacklogOfConfiguredVolumeIsDeliveredWithoutDrops() {
        val rows = InstrumentationRegistry.getArguments().getString("ashiatoVolumeRows")?.toIntOrNull()
            ?: throw AssertionError("ashiatoVolumeRows が必要")
        assertTrue("ashiatoVolumeRows は正の整数である必要がある", rows > 0)

        placeSpreadBacklog(outboxDir, rows, 91)
        val oldAge = 91 * AgeClock.DAY_MS
        File(outboxDir, "age-clock.txt").apply {
            parentFile?.mkdirs()
            writeText("$oldAge ${SystemClock.elapsedRealtime()} ${System.currentTimeMillis()} - 0")
        }
        val fake = FakeIngestServer(keepIds = false).also { server = it }
        Config.overrideForTest(
            "http://127.0.0.1:${fake.port}",
            "test-token-0123456789abcdef",
            "00000000-0000-0000-0000-000000000000",
        )

        skipHealthPermissionStep(context)
        launchMainSkippingSetup().use { }

        val delivered = waitUntilTrue(deliveryWaitMs(rows)) {
            fake.deliveredCount.get() >= rows || fake.dropCount.get() > 0
        }
        assertTrue("未送信が送り切られていない（${fake.deliveredCount.get()} / $rows）", delivered)
        assertEquals("受け付けた件数が置いた件数と違う", rows, fake.deliveredCount.get())
        assertEquals("捨てた件数が 0 でない", 0, fake.dropCount.get())
    }
}

/**
 * 送り切るまでの待ち（design D20（仮）・review/code.md R2）。CI の 20,000 件は 340〜377 秒（1 件 約 19 ミリ秒）だった。
 * その速さに余裕を見て 1 件 30 ミリ秒、少ない件数でも 10 分は待つ。290,000 件なら 145 分（固定の 40 分では
 * 判定まで届かなかった）。
 */
internal fun deliveryWaitMs(rows: Int): Long = maxOf(10 * 60_000L, rows * 30L)

/**
 * 未送信を `days` 日前から今までに均等に置く（区切りの形は `placeBacklogRecords` と同じ）。1 分おきに置くと、
 * 290,000 件では半分以上が今より先の時刻になる（review/code.md R13）。
 * 1 件の本文は位置の記録の形のまま（大きさを混ぜない）。量の統計（`volumes.env`）に携帯の本文の大きさは無く、
 * 携帯の CH33 の型は件数と控えの年齢で起き、本文の大きさに依らない（design D21）。
 */
internal fun placeSpreadBacklog(outboxDir: File, n: Int, days: Long) {
    val dir = File(outboxDir, "records").apply { mkdirs() }
    val now = Instant.now()
    val spanMs = days * 24 * 3600 * 1000
    val stepMs = spanMs / n
    val start = now.minusMillis(spanMs)
    var seq = 0
    var written = 0L
    var out = File(dir, "%012d.jsonl".format(seq)).bufferedWriter()
    for (i in 0 until n) {
        val line = "{\"enq\":0,\"item\":${ingestJson.encodeToString(
            IngestRequest.serializer(),
            testIngestFix("backlog-$i", start.plusMillis(stepMs * i))
        )}}\n"
        if (written + line.length > SegmentStore.SEGMENT_BYTES) {
            out.close()
            seq++
            written = 0
            out = File(dir, "%012d.jsonl".format(seq)).bufferedWriter()
        }
        out.write(line)
        written += line.length
    }
    out.close()
}
