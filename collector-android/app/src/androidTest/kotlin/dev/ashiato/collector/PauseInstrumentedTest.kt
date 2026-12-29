// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.content.Context
import android.content.Intent
import android.location.Location
import android.os.SystemClock
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.rule.GrantPermissionRule
import com.google.android.gms.location.FusedLocationProviderClient
import com.google.android.gms.location.LocationServices
import com.google.android.gms.tasks.Tasks
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.util.concurrent.TimeUnit

/**
 * 端末の上で、本物の位置の経路が止める時間に従う（issue #612）: 止めると届かなくなり、時間が来ると自分で戻る。
 * 仮の位置の入れ方は [LocationServiceInstrumentedTest] と同じ。
 */
@RunWith(AndroidJUnit4::class)
class PauseInstrumentedTest {
    @get:Rule
    val permissions: GrantPermissionRule = GrantPermissionRule.grant(
        Manifest.permission.ACCESS_FINE_LOCATION,
        Manifest.permission.ACCESS_COARSE_LOCATION,
        Manifest.permission.ACCESS_BACKGROUND_LOCATION,
        Manifest.permission.POST_NOTIFICATIONS,
        *mediaPermissionsToAsk(android.os.Build.VERSION.SDK_INT).toTypedArray(),
    )

    private val context: Context get() = ApplicationProvider.getApplicationContext()
    private val outboxDir get() = File(context.filesDir, "outbox")
    private val pauses get() = PauseStore.of(context)

    @Before
    fun setUp() {
        shell("appops set ${context.packageName} android:mock_location allow")
        context.stopService(Intent(context, LocationService::class.java))
        outboxDir.deleteRecursively()
        forget()
    }

    @After
    fun tearDown() {
        context.stopService(Intent(context, LocationService::class.java))
        forget()
        runCatching {
            val client = LocationServices.getFusedLocationProviderClient(context)
            Tasks.await(client.setMockMode(false), 30, TimeUnit.SECONDS)
        }
        shell("appops set ${context.packageName} android:mock_location deny")
    }

    /** ほかの計測テストに停止を残さない。 */
    private fun forget() = pauses.unsentOps().forEach { pauses.reject(it.id) }

    private fun shell(cmd: String) {
        val fd = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(cmd)
        android.os.ParcelFileDescriptor.AutoCloseInputStream(fd).use { it.readBytes() }
    }

    private fun stored(latitude: Double): Int =
        SegmentStore(File(outboxDir, "records"), IngestRequest.serializer(), File(outboxDir, "u.jsonl"), {}).readAll()
            .count { it.logicalSource == LOGICAL_SOURCE && it.raw.contains("$latitude") }

    /** [latitude] の仮の位置を、積まれるか [seconds] 秒経つまで入れ続ける。積まれた件数を返す。 */
    private fun move(client: FusedLocationProviderClient, latitude: Double, seconds: Int): Int {
        repeat(seconds) {
            val fix = Location("fused").apply {
                this.latitude = latitude
                longitude = 139.767125
                accuracy = 12f
                time = System.currentTimeMillis()
                elapsedRealtimeNanos = SystemClock.elapsedRealtimeNanos()
            }
            Tasks.await(client.setMockLocation(fix), 30, TimeUnit.SECONDS)
            Thread.sleep(1_000)
            if (stored(latitude) > 0) return stored(latitude)
        }
        return stored(latitude)
    }

    private fun enableMockMode(client: FusedLocationProviderClient) {
        repeat(5) {
            if (runCatching { Tasks.await(client.setMockMode(true), 30, TimeUnit.SECONDS) }.isSuccess) return
            Thread.sleep(1_000)
        }
        error("偽装位置を有効にできない")
    }

    @Test
    fun aPausedPhoneRecordsNothingAndResumesByItself() {
        val client = LocationServices.getFusedLocationProviderClient(context)
        enableMockMode(client)
        skipHealthPermissionStep(context)
        launchMainSkippingSetup().close()
        assertTrue("止める前は積まれる", move(client, 35.681236, 60) > 0)

        val end = System.currentTimeMillis() + 70_000
        pauses.start(listOf(PauseKind.LOCATION), null, end)
        assertEquals("止めている間に積まれた", 0, move(client, 35.701236, 30))

        // 押さずに待つ。境目の知らせか 60 秒の刻みが登録し直す
        while (System.currentTimeMillis() < end) Thread.sleep(500)
        assertTrue("時間が来ても戻らない", move(client, 35.721236, 120) > 0)
        assertEquals(0, stored(35.701236))
    }
}
