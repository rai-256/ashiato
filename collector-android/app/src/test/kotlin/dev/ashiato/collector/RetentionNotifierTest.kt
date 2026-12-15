// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.app.Application
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.io.File
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneId

/**
 * 上限が近づくと端末で知らせる（ST04 / tasks 9.1 / 深掘り Q5 / spec R9 / design D11）。
 * **Robolectric の本物の NotificationManager** を通して、通知の中身と回数を数える。
 */
@RunWith(RobolectricTestRunner::class)
class RetentionNotifierTest {
    @get:Rule val tmp = TemporaryFolder()

    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private val manager: NotificationManager get() = app.getSystemService(NotificationManager::class.java)
    private val st by lazy { TestStores(tmp.newFolder()) }
    private val day = AgeClock.DAY_MS

    /** 常駐の通知の本文。**本番と同じ組み立て**（`LocationService` が同じ式で渡す）。 */
    private val base = ongoingBaseText(SourceCadence.entries.size)

    private lateinit var service: Service

    private fun req(id: String) =
        testFix(35.68, 139.76, 10f, Instant.parse("2026-06-01T00:00:00Z"))
            .toIngestRequest(id, "user-1", "device-1", ZoneId.of("Asia/Tokyo"))

    private fun notifier(): RetentionNotifier = notifierWith(st.age::now)

    private fun notifierWith(age: () -> Long): RetentionNotifier {
        service = Robolectric.buildService(TestableLocationService::class.java, Intent()).create().get()
        shadowOf(app).grantPermissions(android.Manifest.permission.POST_NOTIFICATIONS)
        val alerts = AndroidRetentionAlerts(service) { text ->
            android.app.Notification.Builder(service, LocationService.CHANNEL)
                .setContentText(text).setSmallIcon(android.R.drawable.ic_menu_mylocation).build()
        }
        return RetentionNotifier(st.records, age, alerts, base)
    }

    private fun ongoingText(): String? =
        shadowOf(manager).getNotification(LocationService.NOTIFICATION_ID)
            ?.extras?.getCharSequence(android.app.Notification.EXTRA_TEXT)?.toString()

    /** 音の鳴るチャネルに出た通知の数（`notify` が呼ばれた回数）。 */
    private var alertsPosted = 0

    private fun countAlert() {
        if (shadowOf(manager).getNotification(UndeliveredNotifier.NOTIFICATION_ID) != null) {
            alertsPosted++
            manager.cancel(UndeliveredNotifier.NOTIFICATION_ID)
        }
    }

    @After
    fun tearDown() {
        manager.cancelAll()
    }

    /**
     * **常駐の通知の文言はソースの数に従う**（tasks 5.4 / 独立レビュー R10）。
     *
     * ST06 より前は「位置を記録しています」の決め打ちで、2 本目を足しても文言だけが位置のまま残った
     * （本人の端末には「位置を記録しています」と出たままアプリ利用が集められる）。
     */
    @Test
    fun `常駐の通知の本文はソースの数に従い、位置の決め打ちを持たない`() {
        assertEquals("1 種類の記録を集めています", ongoingBaseText(1))
        assertEquals("3 種類の記録を集めています", ongoingBaseText(3))
        assertFalse("位置の決め打ちが残っている: $base", base.contains("位置"))
        assertTrue("走らせているソースの数を出していない", base.startsWith("${SourceCadence.entries.size} "))
    }

    /** ST04 の「未送信の日数」は**そのまま**（tasks 5.4）。文言を変えて壊さない。 */
    @Test
    fun `未送信の日数は本文の後ろに付く`() {
        val n = notifier()
        st.records.add(req("a"))
        st.clock.advance(5 * day)
        n.update()
        assertEquals("$base · 未送信 5 日", ongoingText())
    }

    // Scenario: 常駐の通知に未送信の日数が出る
    @Test
    fun `積んでから 12 日の記録が最も古いと常駐の通知に 12 日と出る`() {
        val n = notifier()
        st.records.add(req("a"))
        st.clock.advance(12 * day + 5_000)
        n.update()
        assertEquals("$base · 未送信 12 日", ongoingText())
    }

    // Scenario: 1 日に満たない未送信では日数が出ない
    @Test
    fun `積んでから 3 時間なら日数は出ない`() {
        val n = notifier()
        st.records.add(req("a"))
        st.clock.advance(3 * 60 * 60 * 1000L)
        n.update()
        assertEquals(base, ongoingText())
    }

    // Scenario: 生存信号だけが古くても鳴らない
    @Test
    fun `未送信の記録が無く生存信号だけが 30 日を超えていても鳴らず日数も出ない`() {
        val n = notifier()
        val undelivered = UndeliveredNotifier(
            app,
            UndeliveredSources(st.records, st.age::now, DeliveryMark(File(st.dir, "last-delivered")), rejected = { 0 }),
            File(st.dir, "undelivered-on"),
            clock = NoticeClock(localNow = { LocalDateTime.of(2026, 12, 10, 10, 30) }),
        )
        st.beats.add(
            HeartbeatRequest("h1", "user-1", LOGICAL_SOURCE, "device-1", "2026-06-01T00:00:00Z", true, emptyList(), 1, 1, "{}")
        )
        st.ledger.dropped(LOGICAL_SOURCE, DropReason.AGE, Instant.parse("2026-03-01T00:00:00Z"))
        st.ledger.freeze()
        st.clock.advance(100 * day)
        n.update();
        countAlert()
        undelivered.update()
        assertEquals(0, alertsPosted)
        assertNull("「サーバに届いていません」が出ている", shadowOf(manager).getNotification(UndeliveredNotifier.NOTIFICATION_ID))
        assertEquals(base, ongoingText())
    }

    // Scenario: 時計が先へ飛んでも常駐の通知の日数は増えない
    @Test
    fun `時計が先へ飛んでも常駐の通知の日数は増えない`() {
        val n = notifier()
        st.records.add(req("a"))
        // 単調な経過は 1 時間。壁時計だけが 3 日先へ飛ぶ
        st.clock.mono += 60 * 60 * 1000L
        st.clock.wall += 3 * day
        n.update()
        assertEquals(base, ongoingText())
    }

    // Scenario: 再起動をまたぐ 30 日を超える空白は常駐の通知の日数に数えない
    @Test
    fun `再起動をまたぐ 30 日を超える空白は常駐の通知の日数に数えない`() {
        st.records.add(req("a"))
        st.clock.advance(2 * day)
        st.age.now()
        // 止まって、端末の時計で 40 日後に起き直す
        st.clock.reboot(wallGapMs = 40 * day)
        val restarted = AgeClock(st.clock, File(st.dir, "age-clock.txt"), st.log)
        notifierWith(restarted::now).update()
        assertEquals("$base · 未送信 2 日", ongoingText())
    }

    // Scenario: 再起動をまたぐ 30 日以内の空白は常駐の通知の日数に数える
    @Test
    fun `再起動をまたぐ 30 日以内の空白は常駐の通知の日数に数える`() {
        st.records.add(req("a"))
        st.clock.advance(2 * day)
        st.age.now()
        st.clock.reboot(wallGapMs = 10 * day)
        val restarted = AgeClock(st.clock, File(st.dir, "age-clock.txt"), st.log)
        notifierWith(restarted::now).update()
        assertEquals("$base · 未送信 12 日", ongoingText())
    }

    // Scenario: 再起動をまたいで時計が戻っても常駐の通知の日数は減らない
    @Test
    fun `再起動をまたいで時計が戻っても常駐の通知の日数は減らない`() {
        st.records.add(req("a"))
        st.clock.advance(5 * day)
        st.age.now()
        st.clock.reboot(wallGapMs = -3 * day)
        val restarted = AgeClock(st.clock, File(st.dir, "age-clock.txt"), st.log)
        notifierWith(restarted::now).update()
        assertEquals("$base · 未送信 5 日", ongoingText())
    }

    /**
     * 経過のファイルを失って 0 から数え直しても、その前に積んだ記録の日数は消えない。数え直した時に積んだものとして数える
     * （review/code.md R31。届いていない知らせの R24 と同じ式）
     */
    @Test
    fun `経過を 0 から数え直す前に積んだ記録が残っていても常駐の通知の日数は消えない`() {
        st.clock.advance(200 * day)
        st.records.add(req("a")) // 経過 200 日で積んだ
        val reset = st.age.now() // ここで経過のファイルを失い、0 から数え直す
        val n = notifierWith { st.age.now() - reset }
        st.clock.advance(3 * day)
        n.update()
        assertEquals("$base · 未送信 3 日", ongoingText())
    }

    /** 常駐の通知の日数は未送信に従う —— 送り切って未送信が無くなれば日数は消える。 */
    @Test
    fun `未送信が無くなると常駐の通知の日数は消える`() {
        val n = notifierWith(st.age::now)
        st.records.add(req("a"))
        st.clock.advance(5 * day)
        n.update()
        assertEquals("$base · 未送信 5 日", ongoingText())
        st.records.remove(listOf("a"))
        n.update()
        assertEquals(base, ongoingText())
    }

    /** 「サーバに届いていません」は別の通知。常駐の通知の本文（日数）を書き換えない。 */
    @Test
    fun `サーバに届いていませんの知らせは常駐の通知の本文を変えない`() {
        val n = notifierWith(st.age::now)
        val undelivered = UndeliveredNotifier(
            app,
            UndeliveredSources(st.records, st.age::now, DeliveryMark(File(st.dir, "last-delivered")), rejected = { 0 }),
            File(st.dir, "undelivered-on"),
            clock = NoticeClock(localNow = { LocalDateTime.of(2026, 12, 10, 10, 30) }),
        )
        st.records.add(req("a"))
        st.clock.advance(2 * day)
        n.update()
        undelivered.update()
        assertEquals(
            "サーバに届いていません（2 日・未送信 1 件）",
            shadowOf(manager).getNotification(UndeliveredNotifier.NOTIFICATION_ID)
                .extras.getCharSequence(android.app.Notification.EXTRA_TEXT)?.toString()
        )
        assertEquals("$base · 未送信 2 日", ongoingText())
    }
}
