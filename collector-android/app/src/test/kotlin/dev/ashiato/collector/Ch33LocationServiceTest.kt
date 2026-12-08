// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.io.File
import java.time.Instant
import java.time.ZoneId

/**
 * CH33: 保持の処理と知らせを、**本番の `LocationService` の配線**で見る（review/code.md R1）。
 *
 * 部品の試験（`RetentionTest`・`Ch33UndeliveredNotifierTest`・`Ch33StorageNoticeTest`・`OriginalUploaderTest`）は口を
 * 差し替えて渡すので、`LocationService` が口を渡し忘れても通った。ここはサービスごと起こし、差し替えるのは
 * 外との境目（送り先・時計・刻み・空きの読み取り）だけ。
 */
@RunWith(RobolectricTestRunner::class)
class Ch33LocationServiceTest {
    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private val manager: NotificationManager get() = app.getSystemService(NotificationManager::class.java)
    private val hour = 60 * 60 * 1000L

    private fun start(): TestableLocationService =
        Robolectric.buildService(TestableLocationService::class.java, Intent())
            .create().startCommand(0, 1).get()

    private fun fix(id: String): IngestRequest =
        testFix(35.68, 139.76, 10f, Instant.parse("2026-09-08T02:00:00Z"))
            .toIngestRequest(id, "u", "d", ZoneId.of("Asia/Tokyo"))

    private fun textOf(id: Int): String? =
        shadowOf(manager).getNotification(id)?.extras?.getCharSequence(Notification.EXTRA_TEXT)?.toString()

    private val idPattern = Regex("\"id\":\"([^\"]+)\"")

    /** `/ingest` で [refused] の識別子だけを 1 件ごとの結果で受理しない送り先 */
    private fun TestableLocationService.refuse(vararg refused: String) {
        reply = { path, n ->
            val body = posted.last().second
            if (path == "/ingest") {
                Outcome.Responded(
                    200,
                    idPattern.findAll(body).joinToString(",", "[", "]") { m ->
                        if (m.groupValues[1] in refused) {
                            """{"accepted":false,"error":"unknown_source"}"""
                        } else {
                            """{"accepted":true}"""
                        }
                    },
                )
            } else {
                Outcome.Responded(200, (1..n).joinToString(",", "[", "]") { """{"accepted":true}""" })
            }
        }
    }

    /** 知らせの時間帯を 1 日中にする（地方時に依らない） */
    private fun openWindow() =
        RetentionPolicy.overrideForTest(RetentionPolicy(activeFromHour = 0, activeUntilHour = 24))

    /**
     * 知らせの時間帯を閉じる。送る契機の頭にも見回りが走るので、条件を組み立てている途中で「届いていません」が出ると、
     * 同じ日の 2 回目（見たい知らせ）が出ない（1 日 1 回。仕様のとおり）
     */
    private fun closeWindow() =
        RetentionPolicy.overrideForTest(RetentionPolicy(activeFromHour = 0, activeUntilHour = 0))

    @Before
    fun setUp() {
        Config.overrideForTest(baseUrl = "http://127.0.0.1:1", apiToken = "t", userId = "u")
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        openWindow()
        manager.cancelAll()
    }

    @After
    fun tearDown() {
        Config.clearOverrideForTest()
        RetentionPolicy.clearOverrideForTest()
        manager.cancelAll()
    }

    /** 本番の配線で、原本の送り手は未送信の写真の記録の内容ハッシュを読める（D10（仮）。外すと 7 日で打ち切る） */
    @Test
    fun `本番の配線で原本の送り手は未送信に残る写真の記録の内容ハッシュを読む`() {
        val service = start()
        val sha = "a".repeat(64)
        service.outboxForTest.add(
            fix("photo").copy(
                payload = buildJsonObject {
                    put("kind", "media")
                    put("sha256", sha)
                },
            ),
        )
        val env = service.originalEnvironmentForTest
        assertNotNull("原本の送り手を組んでいない", env)
        assertEquals(setOf(sha), env!!.unsentMediaHashes())
    }

    /** 本番の配線で、記録が受理されると「最後に届いた時」が書かれる（D5（仮）・Q6） */
    @Test
    fun `本番の配線で記録が受理されると最後に届いた時が書かれる`() {
        val service = start()
        val mark = File(app.filesDir, "${LocationService.OUTBOX_DIR}/last-delivered")
        assertFalse(mark.exists())
        service.outboxForTest.add(fix("a"))
        repeat(2) { service.scheduler.fire() }
        assertTrue("受理されていない", service.outboxForTest.snapshot().none { it.id == "a" })
        assertNotNull("最後に届いた時が書かれていない", DeliveryMark(mark).read())
    }

    /** 本番の配線で、1 件ごとに断られ続ける記録が「サーバが受け取らない記録が N 件あります」になる（D5（仮）） */
    @Test
    fun `本番の配線で断られ続ける記録は受け取らない記録の知らせになる`() {
        closeWindow()
        val service = start()
        service.refuse("bad")
        service.outboxForTest.add(fix("bad"))
        service.clock.advance(30 * hour)
        service.outboxForTest.add(fix("good"))
        repeat(2) { service.scheduler.fire() }
        assertEquals(listOf("bad"), service.outboxForTest.snapshot().map { it.id })

        openWindow()
        service.maintainForTest()
        assertEquals("サーバが受け取らない記録が 1 件あります", textOf(UndeliveredNotifier.NOTIFICATION_ID))
    }

    /** 本番の配線で、空きが足りずに捨てた件数が「N 件捨てました」になる（D9（仮）） */
    @Test
    fun `本番の配線で空きが足りずに捨てた件数が知らせになる`() {
        val service = start()
        service.outboxForTest.add(fix("a"))
        val n = service.outboxForTest.size() // 起動のときに収集アプリ自身が積む記録も含む
        service.shortOfSpace = true
        service.maintainForTest()
        assertTrue(service.outboxForTest.snapshot().isEmpty())
        assertEquals(
            "空きが足りないため、サーバに届いていない記録を $n 件捨てました",
            textOf(SpaceNotifier.DROPPED_NOTIFICATION_ID),
        )
    }

    /** 本番の配線で、空きが下限の 2 倍を下回ると「端末の空きが少なくなっています」が出る（D9（仮）） */
    @Test
    fun `本番の配線で空きが下限の 2 倍を下回ると空きの知らせが出る`() {
        val service = start()
        service.outboxForTest.add(fix("a"))
        // 下限 1,000,000 バイト・空き 1,500,000 バイト（捨てないが、2 倍の線は下回る）
        service.spaceReading = { FakeSpace.withFloor(floor = 1_000_000, free = 1_500_000).read() }
        service.maintainForTest()
        assertTrue("捨てた", service.outboxForTest.snapshot().any { it.id == "a" })
        assertEquals(SpaceNotifier.NEAR_TEXT, textOf(SpaceNotifier.NEAR_NOTIFICATION_ID))
    }

    /** 本番の配線で、空きが足りずに捨てた記録は「受け取らない記録」に数えない（review/code.md R10） */
    @Test
    fun `本番の配線で空きが足りずに捨てた断られ続ける記録は受け取らない記録に数えない`() {
        closeWindow()
        val service = start()
        service.refuse("bad")
        val before = service.outboxForTest.bytes() // 起動のときに収集アプリ自身が積む記録
        service.outboxForTest.add(fix("bad"))
        val badBytes = service.outboxForTest.bytes() - before
        service.clock.advance(30 * hour)
        service.outboxForTest.add(fix("good"))
        repeat(2) { service.scheduler.fire() }
        service.outboxForTest.add(fix("pending")) // まだ送っていない記録

        // 最も古い bad 1 件だけを捨てる空き（取り除いて区切りの消え待ちの分は、保持の処理が戻るものとして数える）
        val live = service.outboxForTest.bytes()
        val keep = live - badBytes - service.outboxForTest.pendingFreeBytes()
        service.spaceReading = { spaceToDropDownTo(live, keep).read() }
        openWindow()
        service.maintainForTest()
        val left = service.outboxForTest.snapshot().map { it.id }
        assertFalse("bad を捨てていない: $left", "bad" in left)
        assertTrue("pending まで捨てた: $left", "pending" in left)
        assertNull("捨てた記録を受け取らない記録に数えた", textOf(UndeliveredNotifier.NOTIFICATION_ID))
    }

    /** 本番の配線で、送れない記録の台帳の記録だけが残っても「サーバに届いていません」は出ない（review/code.md R11） */
    @Test
    fun `本番の配線で送れない記録だけが残っても届いていませんは出ない`() {
        val service = start()
        service.reply = { path, n ->
            if (path == "/ingest" && service.posted.last().second.contains("\"big\"")) {
                Outcome.Responded(413, "")
            } else {
                Outcome.Responded(200, (1..n).joinToString(",", "[", "]") { """{"accepted":true}""" })
            }
        }
        service.outboxForTest.add(fix("big").copy(raw = "x".repeat(1_500_000)))
        // 1 件だけの束の 413 が続けて 3 回で台帳に載る（CH34 / D15）。最初の契機は送らない回があるので 1 回多く迎える
        repeat(4) { service.scheduler.fire() }
        assertEquals(listOf("big"), service.outboxForTest.snapshot().map { it.id })

        service.clock.advance(25 * hour)
        service.maintainForTest()
        assertNull("送れない記録だけで届いていませんが出た", textOf(UndeliveredNotifier.NOTIFICATION_ID))
    }

    // Scenario: 系統の違いで送らずにいる間は「サーバに届いていません」を出さない
    /** 本番の配線で、系統の違いは原因を名指す知らせに入る（同じ原因で 1 日に 2 回鳴らさない。review/code.md R23） */
    @Test
    fun `系統の違いで送らずにいる間は「サーバに届いていません」を出さない`() {
        val service = start()
        service.contractReply = contractAnswer(otherChannel)
        service.outboxForTest.add(fix("a"))
        service.scheduler.fire() // 系統の違う答えを得る（送らない）
        service.clock.advance(25 * hour)
        service.maintainForTest()
        assertNull("系統の違いの間に届いていませんが出た", textOf(UndeliveredNotifier.NOTIFICATION_ID))

        // 対照: 系統が合えば出る（記録は送らないまま残す）
        service.contractReply = contractAnswer(BuildConfig.CHANNEL)
        service.reply = { _, _ -> Outcome.Unreachable("test") }
        service.scheduler.fire()
        service.maintainForTest()
        assertNotNull("系統が合っても届いていませんが出ない", textOf(UndeliveredNotifier.NOTIFICATION_ID))
    }

    /**
     * 系統の違いの写しが残ったまま送り先に届かずに立て直されると、系統の違いの知らせは出ない（読める答えを得ていない）。
     * そのときは「サーバに届いていません」を抑えない（両方とも黙らない。review/code.md R30）
     */
    @Test
    fun `系統の違いの写しだけが残り送り先に届かないときは「サーバに届いていません」を出す`() {
        ContractWaitStore(app.getSharedPreferences(ContractWaitStore.PREFS, 0)).channelMismatch = true
        val service = start()
        service.contractReply = Outcome.Unreachable("test")
        service.reply = { _, _ -> Outcome.Unreachable("test") }
        service.outboxForTest.add(fix("a"))
        service.scheduler.fire()
        service.clock.advance(25 * hour)
        service.maintainForTest()
        assertNotNull("写しだけで届いていませんを抑えた", textOf(UndeliveredNotifier.NOTIFICATION_ID))
    }

    /**
     * 積む契機の見回り（`afterAdd → maintain(force = false)`）は 1 分に 1 度まで。毎回空きを読んで捨てる処理を走らせない
     * （Task 2 F6。review/code.md R34）
     */
    @Test
    fun `積む契機の見回りは 1 分に 1 度に間引く`() {
        val service = start() // 起動の見回り（force）が走った直後
        var reads = 0
        service.spaceReading = {
            reads++
            FakeSpace.withFloor(floor = 1_000, free = 1L shl 40).read()
        }
        service.outboxForTest.add(fix("a"))
        assertEquals("起動の見回りから 1 分以内に積む契機で見回った", 0, reads)

        org.robolectric.shadows.ShadowSystemClock.advanceBy(java.time.Duration.ofSeconds(61))
        service.outboxForTest.add(fix("b"))
        assertTrue("1 分を過ぎた積む契機で見回らない", reads > 0)

        val after = reads
        service.outboxForTest.add(fix("c"))
        assertEquals("続けて積んだ契機でまた見回った", after, reads)
    }

    private val otherChannel: String get() = if (BuildConfig.CHANNEL == "dev") "official" else "dev"

    /** 版の答え。[channel] が `dev` なら `Ashiato-Channel: dev` を付ける */
    private fun contractAnswer(channel: String): Outcome =
        Outcome.Responded(
            200,
            """{"contract_version":$CONTRACT_VERSION}""",
            headers = if (channel == "dev") mapOf("Ashiato-Channel" to "dev") else emptyMap(),
        )
}
