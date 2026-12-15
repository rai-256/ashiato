// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.Application
import android.app.Notification
import android.app.NotificationManager
import androidx.test.core.app.ApplicationProvider
import org.junit.After
import org.junit.Assert.assertEquals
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
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneId

/**
 * 端末の空きの知らせと、空きが足りずに捨てた件数の知らせ（CH33 / D9（仮））。
 * **Robolectric の本物の NotificationManager** を通して、通知の中身と回数と音を数える。
 * 空き容量・地方時は試験が差し替える。
 */
@RunWith(RobolectricTestRunner::class)
class Ch33StorageNoticeTest {
    @get:Rule val tmp = TemporaryFolder()

    private val app: Application get() = ApplicationProvider.getApplicationContext()
    private val manager: NotificationManager get() = app.getSystemService(NotificationManager::class.java)
    private val gb = 1_000_000_000L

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

    private inner class Device(start: LocalDateTime = LocalDateTime.of(2026, 12, 10, 10, 5)) {
        val st = TestStores(tmp.newFolder())
        var local: LocalDateTime = start
        val space = FakeSpace.withFloor(floor = 2 * gb, free = 10 * gb)
        val notifier = SpaceNotifier(
            app,
            st.records,
            space,
            SpaceNoticeFiles(File(st.dir, "space-notified"), File(st.dir, "dropped-notice")),
            clock = NoticeClock(localNow = { local }),
            log = st.log,
        )
        private var nextId = 0

        fun add(n: Int = 1) = repeat(n) { st.records.add(req("r${nextId++}")) }

        fun free(bytes: Long) {
            space.allocatable = bytes
            space.available = bytes
        }

        /** 空きが足りずに、いまの未送信を全部捨てる（`Retention` が件数を知らせへ渡す）。 */
        fun dropAll(): Int =
            Retention(st.records, st.ledger, spaceToDropAll(st.records.bytes()), onDroppedCount = notifier::dropped)
                .enforce()

        fun near(): Notification? = shadowOf(manager).getNotification(SpaceNotifier.NEAR_NOTIFICATION_ID)
        fun droppedNote(): Notification? = shadowOf(manager).getNotification(SpaceNotifier.DROPPED_NOTIFICATION_ID)

        /** 出した回数（出せたときだけログに 1 行残る） */
        fun nearPosts(): Int = st.lines.count { Regex("^kind=space_notice\\b(?!_)").containsMatchIn(it) }
    }

    private fun textOf(n: Notification?): String? = n?.extras?.getCharSequence(Notification.EXTRA_TEXT)?.toString()

    // Scenario: 空きが下限の 2 倍を下回ると 1 回知らせる
    @Test
    fun `空きが下限の 2 倍を下回ると 1 回知らせる`() {
        val d = Device()
        d.add()
        d.free(4_100_000_000L)
        d.notifier.update()
        assertNull(d.near())

        d.free(3_900_000_000L)
        d.notifier.update()
        val n = d.near()
        assertNotNull("3.9 GB で出ていない", n)
        assertEquals("端末の空きが少なくなっています。空きが足りなくなると、サーバに届いていない記録を古いものから捨てます", textOf(n))
        assertEquals(UndeliveredNotifier.CHANNEL, n!!.channelId)
        assertEquals(
            NotificationManager.IMPORTANCE_DEFAULT,
            manager.getNotificationChannel(UndeliveredNotifier.CHANNEL).importance,
        )

        d.free(3_800_000_000L)
        d.notifier.update()
        assertEquals("3.8 GB で鳴り直した", 1, d.nearPosts())
    }

    // Scenario: 空きが戻った後にまた近づくと再び知らせる
    @Test
    fun `空きが戻った後にまた近づくと再び知らせる`() {
        val d = Device()
        d.add()
        d.free(3_900_000_000L)
        d.notifier.update()
        assertEquals(1, d.nearPosts())

        d.free(4_000_000_000L)
        d.notifier.update()
        d.free(3_900_000_000L)
        d.notifier.update()
        assertEquals(2, d.nearPosts())
    }

    // Scenario: 未送信の記録が無ければ空きが近づいても知らせない
    @Test
    fun `未送信の記録が無ければ空きが近づいても知らせない`() {
        val d = Device()
        d.free(1 * gb)
        d.notifier.update()
        assertNull(d.near())
        assertEquals(0, d.nearPosts())
    }

    // Scenario: 空きが足りずに捨てると件数を知らせる
    @Test
    fun `空きが足りずに捨てると件数を知らせる`() {
        val d = Device()
        d.add(500)
        assertEquals(500, d.dropAll())
        assertEquals("空きが足りないため、サーバに届いていない記録を 500 件捨てました", textOf(d.droppedNote()))
        assertEquals(UndeliveredNotifier.CHANNEL, d.droppedNote()!!.channelId)
    }

    // Scenario: 同じ日に続けて捨てると件数が合計される
    @Test
    fun `同じ日に続けて捨てると件数が合計される`() {
        val d = Device(LocalDateTime.of(2026, 12, 10, 10, 0))
        d.add(500)
        d.dropAll()
        d.local = LocalDateTime.of(2026, 12, 10, 14, 0)
        d.add(300)
        d.dropAll()
        val all = shadowOf(manager).allNotifications.filter { it.channelId == UndeliveredNotifier.CHANNEL }
        assertEquals("欄に残る捨てた知らせは 1 通", 1, all.size)
        assertEquals("空きが足りないため、サーバに届いていない記録を 800 件捨てました", textOf(all.single()))
    }

    // Scenario: 同じ日に続けて捨てても音は最初の 1 回だけ鳴る
    @Test
    fun `同じ日に続けて捨てても音は最初の 1 回だけ鳴る`() {
        val d = Device(LocalDateTime.of(2026, 12, 10, 10, 0))
        d.add(500)
        d.dropAll()
        assertEquals(
            "10 時の知らせは音が鳴る",
            0,
            d.droppedNote()!!.flags and Notification.FLAG_ONLY_ALERT_ONCE,
        )
        d.local = LocalDateTime.of(2026, 12, 10, 14, 0)
        d.add(300)
        d.dropAll()
        assertTrue(
            "14 時の知らせは音を鳴らさない",
            d.droppedNote()!!.flags and Notification.FLAG_ONLY_ALERT_ONCE != 0,
        )
    }

    // Scenario: 夜に捨てた件数は次の朝に知らせる
    @Test
    fun `夜に捨てた件数は次の朝に知らせる`() {
        val d = Device(LocalDateTime.of(2026, 12, 10, 23, 0))
        d.add(200)
        d.dropAll()
        d.local = LocalDateTime.of(2026, 12, 11, 7, 59)
        d.notifier.update()
        assertNull("7 時 59 分に出ている", d.droppedNote())

        d.local = LocalDateTime.of(2026, 12, 11, 8, 1)
        d.notifier.update()
        assertEquals("空きが足りないため、サーバに届いていない記録を 200 件捨てました", textOf(d.droppedNote()))
    }

    // Scenario: 通知の許可が無い間は空きの知らせを出したことにしない
    @Test
    fun `通知の許可が無い間は空きの知らせを出したことにしない`() {
        val d = Device(LocalDateTime.of(2026, 12, 10, 10, 0))
        shadowOf(app).denyPermissions(Manifest.permission.POST_NOTIFICATIONS)
        d.add()
        d.free(3_900_000_000L)
        d.notifier.update()
        assertNull("許可が無いのに出ている", d.near())

        d.local = LocalDateTime.of(2026, 12, 10, 11, 0)
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        d.notifier.update()
        assertEquals("端末の空きが少なくなっています。空きが足りなくなると、サーバに届いていない記録を古いものから捨てます", textOf(d.near()))
        assertEquals(1, d.nearPosts())
    }

    /**
     * その日 2 回目からの捨てた知らせは、本人が 1 回目を閉じた後でも音を鳴らさない（review/code.md R5）。
     * `setOnlyAlertOnce` は出ている通知を置き換えるときだけ効くので、閉じた後は音を出さない形（`setSilent`）で出す。
     */
    @Test
    fun `閉じた後の同じ日の捨てた知らせは音を出さない形で出る`() {
        val d = Device(LocalDateTime.of(2026, 12, 10, 10, 0))
        d.add(500)
        d.dropAll()
        assertEquals(
            "10 時の知らせは音を出さない形になっている",
            Notification.GROUP_ALERT_ALL,
            d.droppedNote()!!.groupAlertBehavior,
        )
        manager.cancel(SpaceNotifier.DROPPED_NOTIFICATION_ID) // 本人が閉じた

        d.local = LocalDateTime.of(2026, 12, 10, 14, 0)
        d.add(300)
        d.dropAll()
        assertEquals(
            "閉じた後の 14 時の知らせが音を出す形",
            Notification.GROUP_ALERT_SUMMARY,
            d.droppedNote()!!.groupAlertBehavior,
        )
    }

    /**
     * 夜に捨てた分を朝に出した日に、昼にまた捨てても音は鳴らさない（音はその日の最初の 1 回だけ。review/code.md R25）。
     * 合計の日（前の日）でなく、音を鳴らした日で数える。
     */
    @Test
    fun `夜に捨てた分を朝に知らせた日に昼にまた捨てても、音はその日の 1 回だけ`() {
        val d = Device(LocalDateTime.of(2026, 12, 10, 23, 0))
        d.add(200)
        d.dropAll()
        d.local = LocalDateTime.of(2026, 12, 11, 8, 1)
        d.notifier.update()
        assertEquals(Notification.GROUP_ALERT_ALL, d.droppedNote()!!.groupAlertBehavior)
        manager.cancel(SpaceNotifier.DROPPED_NOTIFICATION_ID) // 本人が閉じた

        d.local = LocalDateTime.of(2026, 12, 11, 10, 0)
        d.add(300)
        d.dropAll()
        assertEquals("空きが足りないため、サーバに届いていない記録を 300 件捨てました", textOf(d.droppedNote()))
        assertEquals(
            "朝に鳴らした日の 2 回目が音を出す形",
            Notification.GROUP_ALERT_SUMMARY,
            d.droppedNote()!!.groupAlertBehavior,
        )

        // 次の日の最初の 1 回は鳴る（対照）
        d.local = LocalDateTime.of(2026, 12, 12, 10, 0)
        d.add(100)
        d.dropAll()
        assertEquals(Notification.GROUP_ALERT_ALL, d.droppedNote()!!.groupAlertBehavior)
    }

    /** 空きが少ないときは書き込みが落ちやすい。印を書けなくても空きの知らせを契機ごとに鳴らさない（review/code.md R16）。 */
    @Test
    fun `空きの知らせの印を書けなくても、契機ごとに鳴らない`() {
        val d = Device()
        // 書きかけのファイルの場所を中身のあるディレクトリで塞ぐ（書き込みが落ち、印のファイルはできない）
        File(d.st.dir, "space-notified.tmp").mkdirs()
        File(d.st.dir, "space-notified.tmp/x").writeText("x")
        d.add()
        d.free(3_900_000_000L)
        repeat(5) { d.notifier.update() }
        assertEquals(1, d.nearPosts())
        assertTrue(d.st.lines.any { it.contains("space_notice_mark_failed") })
    }

    /** 捨てた知らせの状態を書けなくても、出し終えた合計を契機ごとに出し直さない（R16）。 */
    @Test
    fun `捨てた知らせの状態を書けなくても、契機ごとに出し直さない`() {
        val d = Device(LocalDateTime.of(2026, 12, 10, 10, 0))
        File(d.st.dir, "dropped-notice").mkdirs()
        File(d.st.dir, "dropped-notice/x").writeText("x")
        d.add(5)
        d.dropAll()
        repeat(5) { d.notifier.update() }
        assertEquals(1, d.st.lines.count { Regex("^kind=dropped_notice\\b(?!_)").containsMatchIn(it) })
    }

    /** 夜に捨てて朝 8 時前にまた捨てると、前の日の出せていない分を今日の合計へ繰り越す（件数を失わない。Task 5 F1。R34） */
    @Test
    fun `夜に捨て、朝 8 時前にまた捨てると、2 回の合計を朝に知らせる`() {
        val d = Device(LocalDateTime.of(2026, 12, 10, 23, 0))
        d.add(200)
        d.dropAll()
        d.local = LocalDateTime.of(2026, 12, 11, 7, 0)
        d.add(300)
        d.dropAll()
        assertNull("7 時に出ている", d.droppedNote())

        d.local = LocalDateTime.of(2026, 12, 11, 8, 1)
        d.notifier.update()
        assertEquals("空きが足りないため、サーバに届いていない記録を 500 件捨てました", textOf(d.droppedNote()))
        assertEquals(Notification.GROUP_ALERT_ALL, d.droppedNote()!!.groupAlertBehavior)
    }

    /** 通知の許可が無い間は捨てた知らせも出したことにしない。許可が戻れば合計を出す（Task 5 F2。R34） */
    @Test
    fun `通知の許可が無い間は捨てた知らせを出したことにしない`() {
        val d = Device(LocalDateTime.of(2026, 12, 10, 10, 0))
        shadowOf(app).denyPermissions(Manifest.permission.POST_NOTIFICATIONS)
        d.add(5)
        d.dropAll()
        d.notifier.update()
        assertNull("許可が無いのに出ている", d.droppedNote())

        d.local = LocalDateTime.of(2026, 12, 10, 11, 0)
        d.add(3)
        d.dropAll() // 許可が無い間の分も合計に入る
        shadowOf(app).grantPermissions(Manifest.permission.POST_NOTIFICATIONS)
        d.notifier.update()
        assertEquals("空きが足りないため、サーバに届いていない記録を 8 件捨てました", textOf(d.droppedNote()))
    }

    /** 捨てた知らせの状態のファイルが読めないときは、黙って失わずログに 1 回だけ残す（Task 5 F3。R34） */
    @Test
    fun `捨てた知らせの状態が読めなければログに 1 回だけ残す`() {
        val d = Device(LocalDateTime.of(2026, 12, 10, 10, 0))
        File(d.st.dir, "dropped-notice").writeText("壊れた中身")
        repeat(3) { d.notifier.update() }
        assertEquals(1, d.st.lines.count { it.contains("dropped_notice_state_unreadable") })
        assertNull(d.droppedNote())
    }
}
