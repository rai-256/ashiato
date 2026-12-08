// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.content.Context
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.rule.GrantPermissionRule
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/**
 * CH33 の D11（仮）の実測。上限が外れると溜まりは 90 日ぶんを超えうる。180 日ぶん（259,200 件）を未送信に置き、
 * 送り始めた直後に生まれた記録が届くまでの時間を測って、1 時間未満を確かめる（印なし。測るだけ）。
 * 超えたら試験が落ちる。それは D11（仮）の反転条件で、spec を破るので下流では直さず人間に返す。
 * 足場は `OutboxTestSupport.kt` を `RetentionInstrumentedTest` と共有する（相手は端末の中の 127.0.0.1 のサーバ）。
 * 偽サーバは識別子を持たない（試験は収集アプリと同じプロセスで、259k 件を覚えると記憶の負荷になる）。
 */
@RunWith(AndroidJUnit4::class)
class Ch33LargeBacklogInstrumentedTest {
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

    @Test
    fun aNewRecordArrivesWithinAnHourBehindAHundredEightyDayBacklog() {
        placeBacklogRecords(outboxDir, 259_200, 180)
        val fake = FakeIngestServer(keepIds = false).also { server = it }
        Config.overrideForTest(
            "http://127.0.0.1:${fake.port}",
            "test-token-0123456789abcdef",
            "00000000-0000-0000-0000-000000000000"
        )

        skipHealthPermissionStep(context)
        launchMainSkippingSetup().close()
        val client = enableMockLocations(context)

        // 画面を開いて送り始めた後に位置を入れ始め、入れ始めた時刻（その後に生まれた最初の記録の時刻の下限）から、
        // 新しい記録が最初に届くまでを測る（Task 9 F4。review/code.md R34）
        val injectedAt = System.currentTimeMillis()
        val arrived = waitUntilTrue(61 * 60_000L) {
            client.inject(35.2, 139.2)
            fake.firstNewArrivalMs(injectedAt) >= 0
        }
        val lag = fake.firstNewArrivalMs(injectedAt) - injectedAt
        println("CH33-D11 lag_ms=$lag backlog_delivered=${fake.deliveredCount.get()}")
        assertTrue("新しい記録が 1 時間以内に届かなかった（届いた溜まり ${fake.deliveredCount.get()} 件）", arrived)
        assertTrue("新しい記録が届くまで $lag ms かかった", lag in 0 until 60 * 60_000L)
    }
}
