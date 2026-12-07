// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows
import java.time.Instant
import java.time.ZoneId

/**
 * CH34: 携帯の送れない記録（本人の決定 Q1）を、**本番の `LocationService` の配線**で見る（review/code.md R1）。
 *
 * `Ch34RetentionTest` は台帳と `Retention` を試験の中で組むので、`LocationService` が台帳を送り手・`Retention`・
 * 常駐の通知のどれかに渡し忘れても通った。ここは送り手が 413 で印を付けるところから、起動し直した後の見回りまでを
 * サービスごと通す。差し替えるのは外との境目（送り先・時計・刻み）だけ。
 */
@RunWith(RobolectricTestRunner::class)
class Ch34LocationServiceTest {
    private val app: Application get() = ApplicationProvider.getApplicationContext()

    private fun start(): TestableLocationService =
        Robolectric.buildService(TestableLocationService::class.java, Intent())
            .create().startCommand(0, 1).get()

    private fun fix(id: String, raw: String? = null): IngestRequest =
        testFix(35.68, 139.76, 10f, Instant.parse("2026-09-08T02:00:00Z"))
            .toIngestRequest(id, "u", "d", ZoneId.of("Asia/Tokyo"))
            .let { if (raw == null) it else it.copy(raw = raw) }

    private fun ongoing(): String? {
        val nm = app.getSystemService(NotificationManager::class.java)
        return Shadows.shadowOf(nm).getNotification(LocationService.NOTIFICATION_ID)
            ?.extras?.getCharSequence(Notification.EXTRA_TEXT)?.toString()
    }

    private fun ids(service: TestableLocationService) = service.outboxForTest.snapshot().map { it.id }

    @Before
    fun setUp() {
        Config.overrideForTest(baseUrl = "http://127.0.0.1:1", apiToken = "t", userId = "u")
    }

    @After
    fun tearDown() {
        Config.clearOverrideForTest()
        RetentionPolicy.clearOverrideForTest()
    }

    /** 送り先は `big` を載せた要求にだけ 413 を返し、ほかは受け付ける。`big` は 1 件だけの束で断られ、送れない記録になる */
    private fun holdBig(): TestableLocationService {
        val service = start()
        service.reply = { path, n ->
            if (path == "/ingest" && service.posted.last().second.contains("\"big\"")) {
                Outcome.Responded(413, "")
            } else {
                Outcome.Responded(200, (1..n).joinToString(",", "[", "]") { """{"accepted":true}""" })
            }
        }
        service.outboxForTest.add(fix("big", "x".repeat(1_500_000)))
        // 1 件だけの束の 413 が続けて 3 回で印が付く（design D15）。最初の契機は送らない回があるので 1 回多く迎える
        repeat(4) { service.scheduler.fire() }
        val sentBig = service.posted.any { it.first == "/ingest" && it.second.contains("\"big\"") }
        assertTrue("big を 1 件だけの束で送っていない", sentBig)
        service.maintainForTest()
        assertTrue("送れない記録の件数が常駐の通知に出ない: ${ongoing()}", ongoing()!!.contains("送れない大きな記録 1 件"))
        return service
    }

    // Scenario: 携帯で起動し直しても、送れない記録は積んでからの日数で捨てられない
    // Scenario: 携帯で起動し直しても、常駐の通知に送れない記録の件数が出る
    @Test
    fun `本番の配線で413の1件は台帳に載り 起動し直して120日経っても未送信に残り 常駐の通知に件数が出る`() {
        holdBig()

        // 起動し直し（送り手の印はメモリだけなので消える。台帳は残る）
        val reborn = start()
        reborn.outboxForTest.add(fix("plain")) // 対照: 台帳に載っていない記録は 90 日で捨てられる
        reborn.clock.advance(120 * AgeClock.DAY_MS)
        reborn.maintainForTest()

        assertFalse("90 日の見回りが走っていない", ids(reborn).contains("plain"))
        assertTrue("送れない記録を 90 日で捨てた: ${ids(reborn)}", ids(reborn).contains("big"))
        assertTrue("起動し直した後の常駐の通知に件数が出ない: ${ongoing()}", ongoing()!!.contains("送れない大きな記録 1 件"))
    }

    // Scenario: 携帯で送らない記録が端末の空きを守る規則で捨てられると、常駐の通知から件数が消える
    @Test
    fun `本番の配線で送れない記録が空きを守る規則で捨てられると 常駐の通知から件数が消え 起動し直しても出ない`() {
        val service = holdBig()

        RetentionPolicy.overrideForTest(RetentionPolicy(maxBytes = 0))
        service.maintainForTest()

        assertFalse(ids(service).contains("big"))
        assertFalse("捨てた後も件数が出ている: ${ongoing()}", ongoing()!!.contains("送れない大きな記録"))

        RetentionPolicy.clearOverrideForTest()
        start().maintainForTest()
        assertFalse("起動し直した後に台帳から件数が戻った: ${ongoing()}", ongoing()!!.contains("送れない大きな記録"))
    }

    /**
     * 台帳が外れる経路（受理・2 GB の側）以外で未送信から無くなった記録は、起動し直したときの見直しで台帳から外れる
     * （review/code.md R14）。`LocationService` が見直しを呼び忘れると、件数が常駐の通知に残り続ける。
     */
    @Test
    fun `本番の配線で台帳を通らずに未送信から無くなった記録は 起動し直すと台帳と常駐の通知から外れる`() {
        val service = holdBig()
        // 読めない行の退避・書く前の異常終了など、台帳を通らない経路で未送信から無くなった
        assertTrue(service.outboxForTest.remove(listOf("big")))

        val reborn = start()
        reborn.maintainForTest()

        assertFalse("未送信に無い記録の件数が残った: ${ongoing()}", ongoing()!!.contains("送れない大きな記録"))
    }

    /** 主糸の外の仕事を預かるだけで回さない入口（起動の見回りが見直しより先に走る順を作る）。 */
    class ParkingLocationService : TestableLocationService() {
        val parked = mutableListOf<() -> Unit>()

        override fun runCollection(task: () -> Unit) {
            parked += task
        }
    }

    /**
     * 起動の見回りは台帳の見直し（主糸の外）を待たずに走るので、最初の常駐の通知は見直しの前の件数で出ることがある。
     * 見直しで識別子を外したら、次の見回りを待たずに通知を出し直す（review/code.md R20）。
     */
    @Test
    fun `本番の配線で見直しが起動の見回りより後に済んでも 外した直後に常駐の通知から件数が消える`() {
        val service = holdBig()
        assertTrue(service.outboxForTest.remove(listOf("big")))

        val reborn = Robolectric.buildService(ParkingLocationService::class.java, Intent())
            .create().startCommand(0, 1).get()
        assertTrue("見直しの前の件数で通知が出ていない（順が作れていない）: ${ongoing()}", ongoing()!!.contains("送れない大きな記録 1 件"))

        reborn.parked.toList().forEach { it() }

        assertFalse("見直しの後も前の件数が残った: ${ongoing()}", ongoing()!!.contains("送れない大きな記録"))
    }

    /**
     * 契約の版の通知の日数は、台帳に載った記録を数えない（review/code.md R7・R11）。
     * `oldestUnsentDays` の関数の層の試験（`Ch34RetentionTest`）だけでは、`LocationService` が台帳を渡し忘れても通った。
     */
    @Test
    fun `本番の配線で契約の版の通知の日数は 台帳に載った送れない記録を数えない`() {
        val service = holdBig()
        service.clock.advance(30 * AgeClock.DAY_MS)
        service.outboxForTest.add(fix("plain"))
        service.clock.advance(2 * AgeClock.DAY_MS)

        service.contractReply = Outcome.Responded(404, "")
        service.scheduler.fire()

        val notice = ContractWaitStore(app.getSharedPreferences(ContractWaitStore.PREFS, Context.MODE_PRIVATE)).notice
        assertEquals("台帳の記録（32 日）を数えた: $notice", 2, notice?.days)
    }
}
