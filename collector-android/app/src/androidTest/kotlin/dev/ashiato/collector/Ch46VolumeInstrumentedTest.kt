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

        placeBacklogRecords(outboxDir, rows, 91)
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
        // MainActivity 経路は大量控えで input dispatch timeout になったため、UI の揺らぎを除いて送信量を測る。
        context.startForegroundService(
            Intent(context, LocationService::class.java)
                .putExtra(MainActivity.EXTRA_STARTED_FROM_FOREGROUND, true),
        )

        val delivered = waitUntilTrue(40 * 60_000L) {
            fake.deliveredCount.get() >= rows || fake.dropCount.get() > 0
        }
        assertTrue("未送信が送り切られていない（${fake.deliveredCount.get()} / $rows）", delivered)
        assertEquals("受け付けた件数が置いた件数と違う", rows, fake.deliveredCount.get())
        assertEquals("捨てた件数が 0 でない", 0, fake.dropCount.get())
    }
}
