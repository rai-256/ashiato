// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.DialogInterface.BUTTON_NEGATIVE
import android.content.DialogInterface.BUTTON_POSITIVE
import android.view.View
import android.view.ViewGroup
import android.widget.CheckBox
import android.widget.TextView
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.shadows.ShadowDialog
import org.robolectric.shadows.ShadowLooper
import java.io.File
import java.time.Instant
import java.time.ZoneId

/** 携帯の「収集を止める」画面（issue #612）。 */
@RunWith(RobolectricTestRunner::class)
class PauseActivityTest {
    class Screen : PauseActivity() {
        override fun pauseStore() = shared
        override fun nowMs() = clock.wall
        override fun tellService() {
            told++
        }
    }

    private val hour = 3_600_000L

    @Before
    fun setUp() {
        clock = FakeDeviceClock(wall = Instant.parse("2026-12-28T03:00:00Z").toEpochMilli())
        shared = PauseStore(File(RuntimeEnvironment.getApplication().filesDir, "a/pauses.json"), clock)
        told = 0
    }

    private fun open() = Robolectric.buildActivity(Screen::class.java).setup().get()
    private fun all(v: View): List<View> {
        val children = (v as? ViewGroup)?.let { g -> (0 until g.childCount).map(g::getChildAt) }.orEmpty()
        return listOf(v) + children.flatMap(::all)
    }
    private fun Screen.views() = all(window.decorView).filter { it.isShown }
    private fun Screen.texts() = views().filterIsInstance<TextView>().map { it.text.toString() }
    private fun Screen.tap(text: String) {
        views().filterIsInstance<TextView>().first { it.text.toString() == text }.performClick()
        ShadowLooper.idleMainLooper()
    }
    private fun Screen.check(kind: PauseKind) =
        views().filterIsInstance<CheckBox>().first { it.text == kind.label }.performClick()

    @Test
    fun `種類を選んで今から止め 延ばし 再開する`() {
        val s = open()
        val stop = s.views().filterIsInstance<TextView>().first { it.text.toString() == "止める" }
        assertFalse("種類を選ぶまで押せない", stop.isEnabled)
        s.check(PauseKind.LOCATION)
        s.check(PauseKind.PC_WINDOW)
        s.tap("3 時間")
        s.tap("止める")
        val view = shared.views().single()
        assertEquals(listOf(PauseKind.LOCATION, PauseKind.PC_WINDOW), view.kinds)
        assertEquals(PauseSpan.of(clock.wall, clock.wall + 3 * hour), view.span)
        assertTrue(told > 0 && s.texts().any { "まだ伝わっていない操作が 1 件" in it })
        s.extendTo(view, clock.wall + 5 * hour)
        assertEquals(clock.wall + 5 * hour, shared.views().single().span.endUs / US_PER_MS)
        // 縮めるのは延ばすではない
        s.extendTo(shared.views().single(), clock.wall + 2 * hour)
        assertEquals(2, shared.unsentOps().size)
        s.tap("再開する")
        assertTrue(shared.views().isEmpty() && s.texts().any { it.startsWith("再開しました") })
    }

    @Test
    fun `これからの停止は取り消せる`() {
        shared.start(listOf(PauseKind.MEDIA), clock.wall + hour, clock.wall + 2 * hour)
        val s = open()
        assertTrue(s.texts().any { it.startsWith("Ⅱ これから止める") })
        s.tap("取り消す")
        assertTrue(shared.views().isEmpty() && shared.spans(PauseKind.MEDIA).isEmpty())
    }

    // Scenario: 携帯で 7 日を超えて止めるときは、年と日数を確かめる
    @Test
    fun `7 日を超えるなら年を見せて確かめ やめれば何もしない`() {
        val id = shared.start(listOf(PauseKind.LOCATION), null, clock.wall + hour)
        val s = open()
        val nextYear = Instant.parse("2027-12-28T03:00:00Z").toEpochMilli()
        for (yes in listOf(false, true)) {
            s.extendTo(shared.views().single(), nextYear)
            val dialog = ShadowDialog.getLatestDialog() as android.app.AlertDialog
            val asks = all(checkNotNull(dialog.window).decorView).filterIsInstance<TextView>()
            assertTrue(asks.any { "2027/12/28 " in it.text && "365 日間" in it.text })
            assertEquals("確かめの前に効いた", 1, shared.unsentOps().size)
            dialog.getButton(if (yes) BUTTON_POSITIVE else BUTTON_NEGATIVE).performClick()
            ShadowLooper.idleMainLooper()
        }
        assertEquals(nextYear, shared.views().single { it.pauseId == id }.span.endUs / US_PER_MS)
        // ちょうど 7 日なら聞かない
        assertFalse(PauseText.isLong(0, 7 * 24 * hour))
        assertTrue(PauseText.isLong(0, 7 * 24 * hour + 1))
    }

    @Test
    fun `今年でない時刻には年を付け 0 時の終わりは前の日の 24 時と書く`() {
        val zone = ZoneId.of("Asia/Tokyo")
        val now = Instant.parse("2026-12-28T03:00:00Z").toEpochMilli()
        fun m(at: String, end: Boolean = false) = PauseText.moment(Instant.parse(at).toEpochMilli(), now, end, zone)
        assertEquals("12/28 12:00", m("2026-12-28T03:00:00Z"))
        assertEquals("2027/1/1 00:00", m("2026-12-31T15:00:00Z"))
        assertEquals("12/31 24:00", m("2026-12-31T15:00:00Z", end = true))
        assertEquals("2028/2/29 09:05", m("2028-02-29T00:05:00Z", end = true))
        // 長い停止の確かめでは、今年でも年を出す
        assertEquals("2026/12/28 12:00", PauseText.moment(now, now, zone = zone, always = true))
    }

    @Test
    fun `端末に書けなければ 止めたと言わない`() {
        val file = File(RuntimeEnvironment.getApplication().filesDir, "b").apply { writeText("x") }
        shared = PauseStore(File(file, "pauses.json"), clock)
        val s = open()
        s.check(PauseKind.LOCATION)
        s.tap("止める")
        assertTrue(s.texts().any { it.startsWith("端末に書けず") })
        assertTrue(shared.views().isEmpty() && s.texts().contains("いまは何も止めていません。"))
    }

    private companion object {
        lateinit var shared: PauseStore
        lateinit var clock: FakeDeviceClock
        var told = 0
    }
}
