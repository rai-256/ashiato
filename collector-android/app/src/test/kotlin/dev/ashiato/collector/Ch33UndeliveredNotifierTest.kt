// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import androidx.test.core.app.ApplicationProvider
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.io.File
import java.time.Duration
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneId

/**
 * サーバに届いていないことを、1 日を過ぎたら毎日知らせる（CH33 / D5（仮）・D7（仮）・D8（仮））。
 * **Robolectric の本物の NotificationManager** を通して、通知の中身と回数を数える。
 * 端末の時計（壁時計・単調時計・起動回数）と地方時は試験が差し替える。
 */
@RunWith(RobolectricTestRunner::class)
class Ch33UndeliveredNotifierTest {
    @get:Rule val tmp = TemporaryFolder()

    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private val manager: NotificationManager get() = app.getSystemService(NotificationManager::class.java)
    private val hour = 60 * 60 * 1000L
    private val minute = 60 * 1000L
    private val day = AgeClock.DAY_MS

    @Before
    fun setUp() {
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        manager.cancelAll()
    }

    @After
    fun tearDown() {
        manager.cancelAll()
    }

    private fun req(id: String) =
        testFix(35.68, 139.76, 10f, Instant.parse("2026-06-01T00:00:00Z"))
            .toIngestRequest(id, "user-1", "device-1", ZoneId.of("Asia/Tokyo"))

    private fun ok(n: Int) = Outcome.Responded(200, (1..n).joinToString(",", "[", "]") { """{"accepted":true}""" })

    private fun rejectedAll(n: Int) =
        Outcome.Responded(200, (1..n).joinToString(",", "[", "]") { """{"accepted":false,"error":"unknown_source"}""" })

    /** 端末 1 台ぶん（置き場・時計・地方時・知らせの部品）。 */
    private inner class Device(
        startLocal: LocalDateTime = LocalDateTime.of(2026, 12, 10, 10, 30),
        causes: NamedCauses = NamedCauses(),
    ) {
        val st = TestStores(tmp.newFolder())
        var local: LocalDateTime = startLocal
        val mark = DeliveryMark(File(st.dir, "last-delivered"))
        private var nextId = 0
        var ingest: (Int) -> Outcome = { ok(it) }

        /** 送り手を作る（作り直すとメモリだけの印は消える。プロセスの立て直しの代わり） */
        fun newSender() = Sender(
            st.records,
            { body -> ingest(body.split("\"id\":").size - 1) },
            IngestRequest.serializer(),
            dropPermanentlyRejected = true,
        )
        var sender = newSender()
        var held: Set<String> = emptySet()
        val notifier = UndeliveredNotifier(
            app,
            UndeliveredSources(
                st.records,
                st.age::now,
                mark,
                rejected = { sender.rejectedCount(st.age.now(), it) },
                held = { held },
            ),
            File(st.dir, "undelivered-on"),
            causes = causes,
            clock = NoticeClock(localNow = { local }),
            log = st.log,
        )

        /** 眠らずに `ms` 経った（壁時計も単調時計も地方時も進む）。 */
        fun advance(ms: Long) {
            st.clock.advance(ms)
            local = local.plus(Duration.ofMillis(ms))
        }

        fun advanceTo(target: LocalDateTime) = advance(Duration.between(local, target).toMillis())

        fun add(n: Int = 1) = repeat(n) { st.records.add(req("r${nextId++}")) }

        fun drainer(maxRounds: Int = 10) = Drainer(
            records = sender,
            recordsOutbox = st.records,
            beats = Sender(st.beats, { ok(1) }, HeartbeatRequest.serializer()),
            drops = Sender(st.drops, { ok(1) }, DropReport.serializer()),
            ledger = st.ledger,
            maxRounds = maxRounds,
            onDelivered = { mark.record(st.age.now()) },
        )

        /** 出した回数（出せたときだけログに 1 行残る） */
        fun posts(): Int = st.lines.count { Regex("^kind=undelivered_notice\\b(?!_)").containsMatchIn(it) }
    }

    private fun shown(): Notification? = shadowOf(manager).getNotification(UndeliveredNotifier.NOTIFICATION_ID)

    private fun textOf(n: Notification?): String? = n?.extras?.getCharSequence(Notification.EXTRA_TEXT)?.toString()

    // Scenario: 届いていない時間が 24 時間を超えると「サーバに届いていません」が音つきで出る
    @Test
    fun `届いていない時間が 24 時間を超えると「サーバに届いていません」が音つきで出る`() {
        val d = Device()
        d.add()
        d.advance(24 * hour - minute)
        d.notifier.update()
        assertNull("23 時間 59 分で出ている", shown())

        d.advance(2 * minute)
        d.notifier.update()
        val n = shown()
        assertNotNull("24 時間 1 分で出ていない", n)
        assertEquals("サーバに届いていません（1 日・未送信 1 件）", textOf(n))
        assertEquals(UndeliveredNotifier.CHANNEL, n!!.channelId)
        assertEquals(
            NotificationManager.IMPORTANCE_DEFAULT,
            manager.getNotificationChannel(UndeliveredNotifier.CHANNEL).importance,
        )
        assertEquals(1, shadowOf(manager).allNotifications.size)
    }

    // Scenario: 長く届いていなくても、積んでから 24 時間までの記録だけなら鳴らない
    @Test
    fun `長く届いていなくても、積んでから 24 時間までの記録だけなら鳴らない`() {
        val d = Device()
        d.mark.record(d.st.age.now())
        d.advance(3 * day)
        d.add()
        d.advance(hour)
        d.notifier.update()
        assertNull(shown())
    }

    // Scenario: 一度も届いていない端末は最も古い未送信を積んだ時から数える
    @Test
    fun `一度も届いていない端末は最も古い未送信を積んだ時から数える`() {
        val d = Device()
        assertNull("最後に届いた時のファイルがある", d.mark.read())
        d.add()
        d.advance(25 * hour)
        d.notifier.update()
        assertNotNull(shown())
    }

    // Scenario: 届かないあいだは 1 日に 1 回だけ出る
    @Test
    fun `届かないあいだは 1 日に 1 回だけ出る`() {
        val d = Device()
        d.add()
        val days = ArrayList<java.time.LocalDate>()
        var seen = 0
        // 49 時間、5 分ごと。1 回目は 1 日目の 10:30、2 回目は 2 日目の朝 8 時（日付が変わって最初の契機）
        repeat((49 * 60 / 5)) {
            d.advance(5 * minute)
            d.notifier.update()
            if (d.posts() > seen) {
                seen = d.posts()
                days += d.local.toLocalDate()
            }
        }
        assertEquals("1 日に 1 回ではない: $days", 2, d.posts())
        assertEquals(2, days.distinct().size)
    }

    // Scenario: 毎日出し直しても通知の欄には 1 通だけが残る
    @Test
    fun `毎日出し直しても通知の欄には 1 通だけが残る`() {
        val d = Device()
        d.add()
        repeat((49 * 60 / 5)) {
            d.advance(5 * minute)
            d.notifier.update()
        }
        assertTrue("出し直していない", d.posts() >= 2)
        assertEquals(1, shadowOf(manager).allNotifications.count { it.channelId == UndeliveredNotifier.CHANNEL })
    }

    // Scenario: 閉じても次の日にまた出る
    @Test
    fun `閉じても次の日にまた出る`() {
        val d = Device()
        d.add()
        d.advance(25 * hour)
        d.notifier.update()
        assertNotNull(shown())
        // 本人が閉じる。同じ日の次の契機では出し直さない
        manager.cancel(UndeliveredNotifier.NOTIFICATION_ID)
        d.advance(5 * minute)
        d.notifier.update()
        assertNull("同じ日に出し直した", shown())

        d.advanceTo(LocalDateTime.of(2026, 12, 12, 8, 5))
        d.notifier.update()
        assertNotNull("次の日に出ていない", shown())
        assertEquals(2, d.posts())
    }

    // Scenario: 夜に 24 時間を超えたら次の朝 8 時に出る
    @Test
    fun `夜に 24 時間を超えたら次の朝 8 時に出る`() {
        val d = Device(startLocal = LocalDateTime.of(2026, 12, 10, 21, 59))
        d.add()
        d.advanceTo(LocalDateTime.of(2026, 12, 11, 22, 1)) // 24 時間を超えたのは 22 時
        for (at in listOf(
            LocalDateTime.of(2026, 12, 11, 23, 0),
            LocalDateTime.of(2026, 12, 12, 3, 0),
            LocalDateTime.of(2026, 12, 12, 7, 59),
        )) {
            d.advanceTo(at)
            d.notifier.update()
            assertNull("$at に出ている", shown())
        }
        d.advanceTo(LocalDateTime.of(2026, 12, 12, 8, 1))
        d.notifier.update()
        assertNotNull("8 時 1 分に出ていない", shown())
        assertEquals(1, d.posts())
    }

    // Scenario: 21 時を過ぎて 24 時間を超えたら次の朝に回る
    @Test
    fun `21 時を過ぎて 24 時間を超えたら次の朝に回る`() {
        // 20 時 58 分に 24 時間を超える端末: 20 時 59 分の契機で出る
        val a = Device(startLocal = LocalDateTime.of(2026, 12, 10, 20, 58))
        a.add()
        a.advanceTo(LocalDateTime.of(2026, 12, 11, 20, 59))
        a.notifier.update()
        assertNotNull("20 時 59 分の契機で出ていない", shown())
        manager.cancelAll()

        // 21 時 0 分に 24 時間を超える端末: 21 時 1 分の契機では出ない
        val b = Device(startLocal = LocalDateTime.of(2026, 12, 10, 21, 0))
        b.add()
        b.advanceTo(LocalDateTime.of(2026, 12, 11, 21, 1))
        b.notifier.update()
        assertNull("21 時 1 分の契機で出ている", shown())
        assertEquals(0, b.posts())
    }

    // Scenario: 届けば知らせが消える
    @Test
    fun `届けば知らせが消える`() {
        val d = Device()
        d.add(MAX_BATCH + 50)
        d.advance(25 * hour)
        d.notifier.update()
        assertNotNull(shown())

        d.drainer(maxRounds = 1).tick()
        assertTrue("まだ未送信が残っていない", d.st.records.size() > 0)
        d.notifier.update()
        assertNull("届いたのに知らせが残っている", shown())
    }

    // Scenario: 最後に届いた時は再起動をまたいで持つ
    @Test
    fun `最後に届いた時は再起動をまたいで持つ`() {
        val d = Device()
        d.add() // 断られ続ける記録
        d.advance(3 * day)
        d.mark.record(d.st.age.now()) // 最後に届いた
        d.advance(hour)
        d.add() // 最後に届いた 1 時間後に積んだ記録
        d.advance(19 * hour)

        // 20 時間後に収集アプリが止まって起き直す（時計も部品も作り直す）
        d.st.clock.reboot(wallGapMs = minute)
        d.local = d.local.plusMinutes(1)
        val age = AgeClock(d.st.clock, File(d.st.dir, "age-clock.txt"), d.st.log)
        val restarted = UndeliveredNotifier(
            app,
            UndeliveredSources(
                d.st.records,
                age::now,
                DeliveryMark(File(d.st.dir, "last-delivered")),
                rejected = { 0 },
            ),
            File(d.st.dir, "undelivered-on"),
            clock = NoticeClock(localNow = { d.local }),
            log = d.st.log,
        )
        d.st.clock.advance(3 * hour - minute) // 最後に届いてから 23 時間
        d.local = d.local.plus(Duration.ofMillis(3 * hour - minute))
        restarted.update()
        assertNull("最後に届いた時が持たれていない", shown())
    }

    // Scenario: 時計が先へ飛んでも「サーバに届いていません」は出ない
    @Test
    fun `時計が先へ飛んでも「サーバに届いていません」は出ない`() {
        val d = Device()
        d.add()
        d.advance(hour)
        // 壁時計だけが 3 日先へ飛ぶ（地方時も同じだけ進む）。単調な経過は 1 時間のまま
        d.st.clock.wall += 3 * day
        d.local = d.local.plusDays(3)
        d.notifier.update()
        assertNull(shown())
        assertEquals(0, d.posts())
    }

    // Scenario: 断られ続ける記録は別の文言で件数を出す
    @Test
    fun `断られ続ける記録は別の文言で件数を出す`() {
        val d = Device()
        d.add(3)
        d.advance(30 * hour)
        d.mark.record(d.st.age.now() - hour) // 1 時間前に記録が届いた
        d.ingest = { rejectedAll(it) }
        d.sender.flush()
        assertEquals("断られた記録が取り除かれた", 3, d.st.records.size())

        d.notifier.update()
        assertEquals("サーバが受け取らない記録が 3 件あります", textOf(shown()))
        assertFalse(textOf(shown())!!.contains("届いていません"))
    }

    // Scenario: 溜まりを送り切る途中では「サーバが受け取らない記録」を出さない
    @Test
    fun `溜まりを送り切る途中では「サーバが受け取らない記録」を出さない`() {
        val d = Device()
        d.add(2_000)
        d.advance(3 * day)
        // 最初の送信で記録が受理され、まだ一度も送っていない記録が残る
        d.drainer(maxRounds = 1).tick()
        assertEquals(2_000 - MAX_BATCH, d.st.records.size())
        d.notifier.update()
        assertNull("送り切る途中で出ている", shown())
        assertEquals(0, d.sender.rejectedCount(d.st.age.now(), 0))
    }

    // Scenario: 原因を名指す知らせが出ている間は「サーバに届いていません」を出さない
    @Test
    fun `原因を名指す知らせが出ている間は「サーバに届いていません」を出さない`() {
        val prefs = app.getSharedPreferences(Config.SETUP_PREFS, 0)
        prefs.edit().clear().commit()
        var setupNow = 0L
        val setup = SetupNotifier(app, prefs, { setupNow })
        setup.setupSaved()
        val d = Device(causes = NamedCauses(refused = setup::authRefused, neverResponded = setup::neverResponded))
        d.add()
        d.advance(30 * hour)

        // 401 で断られていない間は出る（対照）
        d.notifier.update()
        assertNotNull(shown())

        setup.observe(Outcome.Responded(401, ""))
        setupNow = hour + 1
        setup.update()
        assertNotNull("サーバに断られています が出ていない", shadowOf(manager).getNotification(SetupNotifier.AUTH_NOTIFICATION_ID))

        d.advance(5 * minute)
        d.notifier.update()
        assertNull("原因の知らせと一緒に出ている", shown())
        assertNotNull("原因の知らせが消えた", shadowOf(manager).getNotification(SetupNotifier.AUTH_NOTIFICATION_ID))
    }

    @Test
    fun `更新を待っている間も、送り先に届かない間も出ない`() {
        var waiting = false
        var silent = false
        val d = Device(causes = NamedCauses(contractWaiting = { waiting }, neverResponded = { silent }))
        d.add()
        d.advance(30 * hour)
        waiting = true
        d.notifier.update()
        assertNull(shown())
        waiting = false
        silent = true
        d.notifier.update()
        assertNull(shown())
        silent = false
        d.notifier.update()
        assertNotNull(shown())
    }

    // Scenario: 通知の許可が無い間は出したことにしない
    @Test
    fun `通知の許可が無い間は出したことにしない`() {
        val d = Device(startLocal = LocalDateTime.of(2026, 12, 10, 9, 0))
        d.add()
        d.advanceTo(LocalDateTime.of(2026, 12, 11, 10, 0)) // 25 時間
        shadowOf(app).denyPermissions(Manifest.permission.POST_NOTIFICATIONS)
        d.notifier.update()
        assertNull("許可が無いのに出ている", shown())
        assertEquals(0, d.posts())
        assertFalse("出したことにしている", File(d.st.dir, "undelivered-on").exists())

        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        d.advanceTo(LocalDateTime.of(2026, 12, 11, 11, 0))
        d.notifier.update()
        assertNotNull("許可が戻った後に出ていない", shown())
    }

    @Test
    fun `最後に届いた時を書くのは記録が受理されたときだけで、生存信号や断りでは書かない`() {
        val d = Device()
        d.st.beats.add(
            HeartbeatRequest(
                "h1", "user-1", LOGICAL_SOURCE, "device-1", "2026-06-01T00:00:00Z", true, emptyList(), 1, 1, "{}",
            )
        )
        d.add()
        d.ingest = { rejectedAll(it) }
        d.drainer().tick()
        assertNull("生存信号の受理と記録の断りで書いている", d.mark.read())

        d.advance(hour)
        d.ingest = { ok(it) }
        d.drainer().tick()
        assertEquals(d.st.age.now(), d.mark.read())
    }

    /** 断られ続ける 3 件を積み、1 時間前に別の記録が届いた端末（「受け取らない記録」の条件）。 */
    private fun Device.rejectedThree() {
        add(3)
        advance(30 * hour)
        mark.record(st.age.now() - hour)
        ingest = { rejectedAll(it) }
        sender.flush()
    }

    /**
     * 件数の元（`Sender.rejectedEnq`）はメモリだけなので、プロセスの立て直しで一時 0 に見える。そのとき知らせは消えても、
     * 出した日付は忘れず、同じ日に音つきで出し直さない（review/code.md R2・R12）。次の日には出る。
     */
    @Test
    fun `プロセスを立て直して受け取らない記録が一時 0 件に見えても、同じ日に 2 回鳴らない`() {
        val d = Device()
        d.rejectedThree()
        d.notifier.update()
        assertEquals(1, d.posts())

        d.sender = d.newSender() // 立て直し
        d.notifier.update()
        assertNull("件数が 0 に見える間も出ている", shown())
        d.sender.flush()
        d.notifier.update()
        assertEquals("同じ日に 2 回出た", 1, d.posts())
        assertTrue("出した日付を忘れた", File(d.st.dir, "undelivered-on").exists())

        d.advanceTo(LocalDateTime.of(2026, 12, 12, 8, 5))
        d.mark.record(d.st.age.now() - hour)
        d.sender.flush()
        d.notifier.update()
        assertEquals("次の日に出ていない", 2, d.posts())
    }

    /**
     * 立て直しの直後に件数が一時 0 に見えて部品が消した知らせは、同じ日に断られ直せば音を出さない形で戻る
     * （次の日まで消えたままにしない。review/code.md R17）。本人が閉じた知らせは同じ日には戻さない。
     */
    @Test
    fun `立て直しで消えた受け取らない記録の知らせは、同じ日に音を出さない形で戻る`() {
        val d = Device()
        d.rejectedThree()
        d.notifier.update()
        assertEquals(Notification.GROUP_ALERT_ALL, shown()!!.groupAlertBehavior)

        d.sender = d.newSender() // 立て直し
        d.notifier.update()
        assertNull(shown())
        d.sender.flush() // 同じ記録がまた断られる
        d.notifier.update()
        assertEquals("サーバが受け取らない記録が 3 件あります", textOf(shown()))
        assertEquals("戻した知らせが音を出す形", Notification.GROUP_ALERT_SUMMARY, shown()!!.groupAlertBehavior)
        assertEquals("戻したのを鳴らした回に数えた", 1, d.posts())

        manager.cancel(UndeliveredNotifier.NOTIFICATION_ID) // 本人が閉じた
        d.advance(10 * minute)
        d.notifier.update()
        assertNull("本人が閉じたのに同じ日に戻った", shown())
    }

    /**
     * 本人が閉じた後に条件が一時なくなって部品が消しにいっても、閉じた知らせは同じ日に戻さない（review/code.md R18）。
     * 消す時に欄に無かった知らせは「部品が消した」に数えない。
     */
    @Test
    fun `本人が閉じた後に件数が一時 0 件に見えても、閉じた知らせは同じ日に戻らない`() {
        val d = Device()
        d.rejectedThree()
        d.notifier.update()
        assertNotNull(shown())

        manager.cancel(UndeliveredNotifier.NOTIFICATION_ID) // 本人が閉じた
        d.sender = d.newSender() // 立て直し（件数が一時 0 に見える）
        d.notifier.update()
        d.sender.flush() // 同じ記録がまた断られる
        d.notifier.update()
        assertNull("本人が閉じた知らせが同じ日に戻った", shown())
        assertEquals(1, d.posts())
        assertFalse("音なしで出し直した", d.st.lines.any { "undelivered_notice_reshown" in it })

        d.advanceTo(LocalDateTime.of(2026, 12, 12, 8, 5))
        d.sender.flush()
        d.notifier.update()
        assertNotNull("次の日に出ていない", shown())
    }

    /** 立て直した後の部品（同じ日付のファイルを読む）も、同じ日には出し直さない（R2）。 */
    @Test
    fun `作り直した知らせの部品も、同じ日に出した日付を読んで出し直さない`() {
        val d = Device()
        d.rejectedThree()
        d.notifier.update()
        assertEquals(1, d.posts())
        d.notifier.update()

        val reborn = UndeliveredNotifier(
            app,
            UndeliveredSources(d.st.records, d.st.age::now, d.mark, rejected = { 3 }),
            File(d.st.dir, "undelivered-on"),
            clock = NoticeClock(localNow = { d.local }),
            log = d.st.log,
        )
        reborn.update()
        assertEquals("作り直した部品が同じ日に出し直した", 1, d.posts())
    }

    /** 経過のファイルを失って 0 から数え直すと、最後に届いた時がいまより後になる。その印は使わない（review/code.md R14）。 */
    @Test
    fun `最後に届いた時がいまの経過より後でも、届いていない知らせは黙らない`() {
        val d = Device()
        d.mark.record(d.st.age.now() + 200 * day)
        d.add()
        d.advance(25 * hour)
        d.notifier.update()
        assertEquals("サーバに届いていません（1 日・未送信 1 件）", textOf(shown()))
    }

    /** 送れない記録の台帳の記録は届かない理由にしない（CH34 / D10。review/code.md R11）。 */
    @Test
    fun `送れない記録だけが残っていても「サーバに届いていません」は出ず、件数にも数えない`() {
        val d = Device()
        d.add()
        d.held = setOf("r0")
        d.advance(3 * day)
        d.notifier.update()
        assertNull("送れない記録だけで出た", shown())

        d.add()
        d.advance(25 * hour)
        d.notifier.update()
        assertEquals("サーバに届いていません（1 日・未送信 1 件）", textOf(shown()))
    }

    /** 空きが少ないときは書き込みが落ちやすい。出した日付を書けなくても、契機ごとに鳴らさない（review/code.md R16）。 */
    @Test
    fun `出した日付を書けなくても、同じ日の契機ごとに鳴らない`() {
        val d = Device()
        // 日付のファイルの場所を、中身のあるディレクトリで塞ぐ（書き換えが落ちる）
        File(d.st.dir, "undelivered-on").mkdirs()
        File(d.st.dir, "undelivered-on/x").writeText("x")
        d.add()
        d.advance(25 * hour)
        repeat(5) {
            d.advance(5 * minute)
            d.notifier.update()
        }
        assertEquals(1, d.posts())
        assertTrue(d.st.lines.any { it.contains("undelivered_notice_mark_failed") })
    }

    /** 空きが足りずに捨てた記録は、もう端末に無いので「受け取らない記録」に数えない（review/code.md R10）。 */
    @Test
    fun `空きが足りずに捨てた記録は「受け取らない記録」の件数から外れる`() {
        val d = Device()
        d.rejectedThree()
        assertEquals(3, d.sender.rejectedCount(d.st.age.now(), day))

        val gone = d.st.records.snapshot().take(2).map { it.id }
        d.sender.forgetDropped(gone)
        assertEquals(1, d.sender.rejectedCount(d.st.age.now(), day))
    }

    /**
     * 「届いていません」を出した日に記録が届いても、受け取らない記録がその時点であれば、欄の文言を受け取らない記録へ
     * 音を出さずに置き換える（2 つを同時には出さない・古い文言を翌日まで残さない。review/code.md R20）。
     */
    @Test
    fun `届いていない知らせを出した日に届いても受け取らない記録があれば、音を出さずに文言を置き換える`() {
        val d = Device()
        d.add(3)
        d.advance(30 * hour)
        d.notifier.update()
        assertEquals("サーバに届いていません（1 日・未送信 3 件）", textOf(shown()))

        d.ingest = { rejectedAll(it) }
        d.sender.flush()
        d.mark.record(d.st.age.now()) // 別の記録が届いた
        d.advance(10 * minute)
        d.notifier.update()
        assertEquals("届いたのに古い文言が残る", "サーバが受け取らない記録が 3 件あります", textOf(shown()))
        assertEquals("置き換えが音を出す形", Notification.GROUP_ALERT_SUMMARY, shown()!!.groupAlertBehavior)
        assertEquals("置き換えを鳴らした回に数えた", 1, d.posts())
    }

    /** 逆向き: 受け取らない記録の知らせを出した日に届かなくなったら、「届いていません」へ音を出さずに置き換える（R20）。 */
    @Test
    fun `受け取らない記録の知らせを出した日に届かなくなれば、音を出さずに文言を置き換える`() {
        val d = Device()
        d.add(3)
        d.advance(30 * hour)
        d.mark.record(d.st.age.now() - 23 * hour) // 23 時間前に記録が届いた
        d.ingest = { rejectedAll(it) }
        d.sender.flush()
        d.notifier.update()
        assertEquals("サーバが受け取らない記録が 3 件あります", textOf(shown()))

        d.advance(2 * hour) // 最後に届いてから 25 時間（同じ地方時の日）
        d.notifier.update()
        assertEquals("届かなくなったのに古い文言が残る", "サーバに届いていません（1 日・未送信 3 件）", textOf(shown()))
        assertEquals("置き換えが音を出す形", Notification.GROUP_ALERT_SUMMARY, shown()!!.groupAlertBehavior)
        assertEquals("置き換えを鳴らした回に数えた", 1, d.posts())
    }

    /**
     * 前日の知らせを閉じずに残したまま、翌日の時間帯の中で種類が変わったら、その日 1 回目の音つきの出し直しだけで置き換える。
     * 音なしの置き換えを先に重ねない（本文を 2 回作らない・ログを 2 行出さない。review/code.md R27）。
     */
    @Test
    fun `前日の知らせが残ったまま翌日の時間帯の中で種類が変われば、音つきの出し直し 1 回だけで置き換える`() {
        val d = Device()
        d.add(3)
        d.advance(30 * hour)
        d.notifier.update()
        assertEquals("サーバに届いていません（1 日・未送信 3 件）", textOf(shown()))

        d.ingest = { rejectedAll(it) }
        d.sender.flush()
        d.mark.record(d.st.age.now()) // 別の記録が届いた
        d.advanceTo(d.local.toLocalDate().plusDays(1).atTime(10, 0)) // 翌日の時間帯の中
        d.notifier.update()
        assertEquals("サーバが受け取らない記録が 3 件あります", textOf(shown()))
        assertEquals("その日 1 回目の音つきの出し直しが無い", 2, d.posts())
        assertEquals(
            "音なしの置き換えも重ねた",
            0,
            d.st.lines.count { it.contains("kind=undelivered_notice_replaced") },
        )
    }

    /**
     * 経過のファイルを失って 0 から数え直すと、その前に積んだ記録の積んだ経過もいまより後になる。数え直した時に積んだものとして
     * 数え、溜まりがあるまま何か月も黙らない（review/code.md R24）。
     */
    @Test
    fun `経過を 0 から数え直す前に積んだ記録が残っていても、届いていない知らせは黙らない`() {
        val d = Device()
        d.advance(200 * day)
        d.add() // 経過 200 日で積んだ
        val reset = d.st.age.now() // ここで経過のファイルを失い、0 から数え直す
        val notifier = UndeliveredNotifier(
            app,
            UndeliveredSources(d.st.records, { d.st.age.now() - reset }, d.mark, rejected = { 0 }),
            File(d.st.dir, "undelivered-reset-on"),
            clock = NoticeClock(localNow = { d.local }),
            log = d.st.log,
        )
        d.advance(23 * hour)
        notifier.update()
        assertNull("数え直してから 23 時間で出た", shown())
        d.advance(2 * hour)
        notifier.update()
        assertEquals("サーバに届いていません（1 日・未送信 1 件）", textOf(shown()))
    }

    /**
     * 経過を 0 から数え直す前に断られた記録は、数え直した時に積んだものとして数える（review/code.md R31。R24 と同じ式）。
     * 数え直してから 1 日たてば「受け取らない記録」の件数に入る（いまの経過を越えるまで黙らない）。
     */
    @Test
    fun `経過を 0 から数え直す前に断られた記録も、数え直してから 1 日で受け取らない記録に数える`() {
        val d = Device()
        d.advance(200 * day)
        d.rejectedThree() // 経過 200 日で積んで断られた
        assertEquals("数え直した直後に数えた", 0, d.sender.rejectedCount(hour, day))
        assertEquals("数え直してから 1 日で数えない", 3, d.sender.rejectedCount(day, day))
    }

    /** 系統の違いで送らずにいる間は、その知らせが原因を名指すので「サーバに届いていません」を出さない（review/code.md R23）。 */
    @Test
    fun `系統の違いで送らずにいる間は「サーバに届いていません」を出さない`() {
        var mismatch = true
        val d = Device(causes = NamedCauses(channelMismatch = { mismatch }))
        d.add()
        d.advance(30 * hour)
        d.notifier.update()
        assertNull("系統の違いの知らせと一緒に出た", shown())

        mismatch = false
        d.notifier.update()
        assertNotNull("系統が合ったのに出ない（対照）", shown())
    }
}
