// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.app.Activity
import android.app.AlertDialog
import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Typeface
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.widget.Button
import android.widget.CheckBox
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.ScrollView
import android.widget.TextView
import java.io.IOException
import java.time.Instant
import java.time.LocalDateTime
import java.time.ZoneId

/**
 * 収集を止める・延ばす・再開する・予定を取り消す画面（issue #612）。
 * 押したらまず端末に書く —— **つながらなくても、その場で効く**。送るのは [LocationService]。
 */
@Suppress("TooManyFunctions") // 画面 1 枚の組み立てと操作
open class PauseActivity : Activity() {
    private val store: PauseStore by lazy { pauseStore() }

    /** 試験だけが差し替える */
    protected open fun pauseStore(): PauseStore = PauseStore.of(this)

    protected open fun nowMs(): Long = System.currentTimeMillis()

    private lateinit var scroll: ScrollView
    private lateinit var list: LinearLayout
    private lateinit var rangeRows: LinearLayout
    private lateinit var lengthRows: RadioGroup
    private lateinit var startButton: Button
    private lateinit var endButton: Button
    private lateinit var stopButton: Button
    private lateinit var reason: TextView
    private lateinit var notice: TextView
    private lateinit var pending: TextView
    private val boxes = LinkedHashMap<PauseKind, CheckBox>()

    private var night = false
    private var range = false
    private var hours = LENGTHS.first()
    private var fromMs: Long? = null
    private var toMs: Long? = null
    private var dialog: AlertDialog? = null

    private val handler = Handler(Looper.getMainLooper())
    private val refresh = object : Runnable {
        override fun run() {
            render()
            handler.postDelayed(this, REFRESH_MS)
        }
    }
    private val listener: () -> Unit = { handler.post { if (!isDestroyed) render() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        // 端末の明暗に合わせる（アプリの他の画面は明るいまま）
        val mode = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
        night = mode == Configuration.UI_MODE_NIGHT_YES
        setTheme(if (night) android.R.style.Theme_Material else android.R.style.Theme_Material_Light)
        super.onCreate(savedInstanceState)
        Config.initialize(this)
        actionBar?.hide()
        savedInstanceState?.let {
            range = it.getBoolean("range")
            hours = it.getInt("hours", hours)
            fromMs = it.getLong("from").takeIf { ms -> ms != 0L }
            toMs = it.getLong("to").takeIf { ms -> ms != 0L }
        }
        setContentView(build(savedInstanceState?.getStringArrayList("kinds").orEmpty()))
        render()
    }

    /** 明るい地では、時計や電池の印を暗い色で出す（画面が出てからでないと効かない）。 */
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        val dark = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
        if (hasFocus && !night) window.insetsController?.setSystemBarsAppearance(dark, dark)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean("range", range)
        outState.putInt("hours", hours)
        outState.putLong("from", fromMs ?: 0)
        outState.putLong("to", toMs ?: 0)
        outState.putStringArrayList("kinds", ArrayList(chosen().map { it.wire }))
    }

    override fun onResume() {
        super.onResume()
        store.addListener(listener)
        handler.post(refresh)
        // 画面で止めた分・ほかの端末の分を、開いた時に聞き直す
        tellService()
    }

    override fun onPause() {
        handler.removeCallbacks(refresh)
        store.removeListener(listener)
        super.onPause()
    }

    override fun onDestroy() {
        dialog?.dismiss()
        super.onDestroy()
    }

    protected open fun tellService() {
        runCatching {
            val service = Intent(this, LocationService::class.java)
            startForegroundService(service.setAction(LocationService.ACTION_PAUSE_CHANGED))
        }
    }

    // ---------------------------------------------------------------- 組み立て

    @Suppress("LongMethod") // 上から順に積むだけ
    private fun build(kinds: List<String>): View {
        val column = column()
        column.addView(text(TITLE, TITLE_SP, bold = true))
        notice = text("", bold = true).apply {
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
            visibility = View.GONE
        }
        column.addView(notice)
        column.addView(text("止めた時間の記録は残しません。再開した後にも入りません。写真と動画は携帯に残ります。時間が来ると自動で再開します。"))
        column.addView(text("ただし、止めた事が届く前にサーバに入っていた記録は、隠れるだけで、本文は残ります。"))
        pending = text("")
        column.addView(pending)
        list = column()
        column.addView(list)

        column.addView(text("止める種類", bold = true))
        for (kind in PauseKind.entries) {
            val box = CheckBox(this).apply {
                text = kind.label
                minimumHeight = dp(TARGET_DP)
                isChecked = kind.wire in kinds
                setOnCheckedChangeListener { _, _ -> renderForm() }
            }
            boxes[kind] = box
            column.addView(box)
        }
        column.addView(text("PC の分は、PC がサーバにつながった時に止まります。"))

        column.addView(text("止める時間", bold = true))
        lengthRows = RadioGroup(this).apply {
            setPadding(dp(INDENT_DP), 0, 0, 0)
            for (n in LENGTHS) addView(radio("$n 時間", n == hours) { hours = n })
        }
        column.addView(
            RadioGroup(this).apply {
                addView(radio("今から", !range) { range = false })
                addView(lengthRows)
                addView(radio("日時を選ぶ", range) { range = true })
            },
        )
        startButton = button("") {
            pick(fromMs ?: nowMs()) {
                fromMs = it
                renderForm()
            }
        }
        endButton = button("") {
            pick(toMs ?: ((fromMs ?: nowMs()) + HOUR_MS)) {
                toMs = it
                renderForm()
            }
        }
        rangeRows = column().apply {
            setPadding(dp(INDENT_DP), 0, 0, 0)
            addView(startButton)
            addView(endButton)
        }
        column.addView(rangeRows)
        reason = text("")
        column.addView(reason)
        stopButton = button("止める") { stop() }
        column.addView(stopButton)

        val pad = dp(PADDING_DP)
        scroll = ScrollView(this).apply {
            clipToPadding = false
            setPadding(pad, pad, pad, pad)
            setOnApplyWindowInsetsListener { v, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars())
                v.setPadding(pad + bars.left, pad + bars.top, pad + bars.right, pad + bars.bottom)
                insets
            }
            addView(column)
        }
        return scroll
    }

    /** 一覧と入力欄を、いまの控えで組み直す。 */
    private fun render() {
        val unsent = store.unsentOps().size
        pending.visibility = if (unsent == 0) View.GONE else View.VISIBLE
        pending.text = buildString {
            append("サーバにまだ伝わっていない操作が $unsent 件あります。携帯の収集には、もう効いています。PC の分は、伝わってから効きます。")
            if (PauseNotifier.serverOld(this@PauseActivity)) append("サーバの更新を待っています。")
        }
        list.removeAllViews()
        val views = store.views()
        if (views.isEmpty()) list.addView(text("いまは何も止めていません。"))
        for (view in views) list.addView(row(view))
        renderForm()
    }

    private fun row(view: PauseView): View = column().apply {
        val pad = dp(PADDING_DP / 2)
        setPadding(0, pad, 0, pad)
        val names = PauseText.names(view.kinds)
        addView(text((if (view.active) "Ⅱ 止めている: " else "Ⅱ これから止める: ") + names, bold = true))
        addView(text(PauseText.span(view, nowMs())))
        val done = if (view.active) "再開しました: $names" else "予定を取り消しました: $names"
        addView(
            button(if (view.active) "再開する" else "取り消す") { press(done) { store.resume(view) } }
                .apply { contentDescription = if (view.active) "${names}を再開する" else "${names}の予定を取り消す" },
        )
        addView(button("延ばす") { askExtend(view) }.apply { contentDescription = "${names}の終わりを延ばす" })
    }

    private fun renderForm() {
        lengthRows.visibility = if (range) View.GONE else View.VISIBLE
        rangeRows.visibility = if (range) View.VISIBLE else View.GONE
        startButton.text = "始まり: " + (fromMs?.let { PauseText.moment(it, nowMs()) } ?: "選ぶ")
        endButton.text = "終わり: " + (toMs?.let { PauseText.moment(it, nowMs(), end = true) } ?: "選ぶ")
        val why = problem()
        reason.text = why.orEmpty()
        reason.visibility = if (why == null) View.GONE else View.VISIBLE
        stopButton.isEnabled = why == null
    }

    private fun chosen(): List<PauseKind> = boxes.filterValues { it.isChecked }.keys.toList()

    private fun problem(): String? {
        val (from, to) = fromMs to toMs
        return when {
            chosen().isEmpty() -> "止める種類を選んでください"
            !range -> null
            from == null || to == null -> "始まりと終わりを選んでください"
            to <= from -> "終わりは、始まりより後にしてください"
            to <= nowMs() -> "終わりは、今より後にしてください"
            from < nowMs() - START_GRACE_MS -> "始まりが過ぎています。過ぎた時間はさかのぼって止められません。"
            else -> null
        }
    }

    // ---------------------------------------------------------------- 操作

    private fun stop() {
        if (problem() != null) return renderForm()
        val kinds = chosen()
        val from = fromMs.takeIf { range }
        val end = if (range) checkNotNull(toMs) else nowMs() + hours * HOUR_MS
        confirmLong(kinds, from ?: nowMs(), end, "この長さで止める") { commitStart(kinds, from, end) }
    }

    private fun commitStart(kinds: List<PauseKind>, from: Long?, end: Long) {
        val now = nowMs()
        // 確かめを読む間に始まりが過ぎたら「今から」にする（過ぎた始まりは S-01 が断る）
        val start = from?.takeIf { it > now }
        if (end <= now) return say("終わりは、今より後にしてください")
        val names = PauseText.names(kinds)
        val until = PauseText.moment(end, now, end = true)
        val done = when (start) {
            null -> "$until まで止めました: $names"
            else -> "${PauseText.moment(start, now)} 〜 $until に止めます: $names"
        }
        if (press(done) { store.start(kinds, start, end) }) {
            boxes.values.forEach { it.isChecked = false }
            fromMs = null
            toMs = null
            renderForm()
        }
    }

    private fun askExtend(view: PauseView) {
        val end = view.span.endUs / US_PER_MS
        pick(end + HOUR_MS) { to -> extendTo(view, to) }
    }

    internal fun extendTo(view: PauseView, to: Long) {
        if (to * US_PER_MS <= view.span.endUs || to <= nowMs()) return say("今の終わりより後の時刻を選んでください。")
        confirmLong(view.kinds, view.span.startUs / US_PER_MS, to, "この長さまで延ばす") {
            val until = PauseText.moment(to, nowMs(), end = true)
            press("$until まで延ばしました: ${PauseText.names(view.kinds)}") { store.extend(view, to) }
        }
    }

    private fun confirmLong(kinds: List<PauseKind>, from: Long, end: Long, go: String, action: () -> Unit) {
        if (!PauseText.isLong(from, end)) return action()
        dialog = AlertDialog.Builder(this)
            .setMessage(PauseText.longAsk(kinds, from, end, nowMs()))
            .setPositiveButton(go) { _, _ -> action() }
            .setNegativeButton("やめて直す", null)
            .show()
    }

    /** 端末に書く。**書けなければ、効いたことにしない。** */
    private fun press(done: String, action: () -> Unit): Boolean = try {
        action()
        say(done)
        render()
        tellService()
        true
    } catch (e: IOException) {
        val error = e.javaClass.simpleName
        android.util.Log.w("ashiato", Telemetry.line("pause_write_failed", source = null, error = error))
        say("端末に書けず、操作は効いていません。空き容量を確かめて、もう一度お試しください。")
        false
    }

    /** 結果を題のすぐ下に出す。押したボタンが下の方でも見えるように、上まで戻す。 */
    private fun say(text: String) {
        notice.text = text
        notice.visibility = View.VISIBLE
        scroll.smoothScrollTo(0, 0)
    }

    /** 日付、時刻の順に選ばせる。 */
    private fun pick(initialMs: Long, done: (Long) -> Unit) {
        val zone = ZoneId.systemDefault()
        val at = Instant.ofEpochMilli(initialMs).atZone(zone)
        DatePickerDialog(this, { _, y, m, d ->
            TimePickerDialog(this, { _, h, min ->
                done(LocalDateTime.of(y, m + 1, d, h, min).atZone(zone).toInstant().toEpochMilli())
            }, at.hour, at.minute, true).show()
        }, at.year, at.monthValue - 1, at.dayOfMonth).show()
    }

    // ---------------------------------------------------------------- 部品

    private fun dp(n: Int): Int = (n * resources.displayMetrics.density).toInt()

    private fun column() = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }

    private fun text(body: String, sizeSp: Float = TEXT_SP, bold: Boolean = false) = TextView(this).apply {
        text = body
        textSize = sizeSp
        if (bold) typeface = Typeface.DEFAULT_BOLD
        setPadding(0, dp(TEXT_GAP_DP), 0, dp(TEXT_GAP_DP))
    }

    private fun button(label: String, action: () -> Unit) = Button(this).apply {
        text = label
        isAllCaps = false
        minimumHeight = dp(TARGET_DP)
        setOnClickListener { action() }
    }

    private fun radio(label: String, on: Boolean, action: () -> Unit) = RadioButton(this).apply {
        id = View.generateViewId()
        text = label
        minimumHeight = dp(TARGET_DP)
        isChecked = on
        setOnClickListener {
            action()
            renderForm()
        }
    }

    internal companion object {
        const val TITLE = "収集を止める"
        val LENGTHS = listOf(1, 3, 8, 24)
        private const val HOUR_MS = 3_600_000L

        /** 選んだ始まりが過ぎていても「今から」とみなす幅（S-01 の `START_GRACE` と同じ） */
        private const val START_GRACE_MS = 60_000L
        private const val REFRESH_MS = 30_000L
        private const val PADDING_DP = 16
        private const val INDENT_DP = 24
        private const val TEXT_GAP_DP = 4
        private const val TARGET_DP = 48
        private const val TEXT_SP = 16f
        private const val TITLE_SP = 22f
    }
}
