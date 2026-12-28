// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.util.TypedValue
import android.view.WindowInsets
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import java.time.ZoneId
import java.util.UUID
import java.util.concurrent.Executor
import java.util.concurrent.Executors

/**
 * 権限を順に求めてから収集を始める。**記録を見せる画面は持たない** —— 表示は V-01（web）の仕事。
 * 持つのは、休止の対象（使っていないアプリの制限）から外れていない・読めなかったときの 1 行と
 * 「設定を開く」のボタンと、初回に 1 度だけの説明のダイアログだけ（ST13 / design D12（仮））。
 *
 * ## なぜ結果のコードを見ないか
 *
 * **背景の位置は Android 11 以降、許可ダイアログで取れない。** `requestPermissions` を呼ぶと
 * 設定画面へ送られ、`onRequestPermissionsResult` は**拒否として返る** ——
 * その後ユーザーが設定画面で「常に許可」にしても、コールバックは拒否のままである。
 *
 * 結果コードを信じて `finish()` すると、**前景を許可した直後に必ずここで終わり、
 * サービスが一度も起動しない**（実機で発覚。design D27）。
 * なので**結果コードではなく、そのつどの実際の権限状態**を見る。
 * `onResume` からも見直すので、設定画面から戻ってきた許可も拾える。
 *
 * ## 何が必須か
 *
 * **必須は何も無い**（ST06 / tasks 5.1 / 本人の決定 Q7 / design D5）。求めるものは順に求めるが、
 * **どれを断られても収集は始める** —— 取得条件が欠けたソースだけが止まり、他は取り続ける。
 * ST06 より前は前景の位置を断られると `finish()` していた。そのときは**アプリ利用も止まり、
 * 生存信号も出なかった**ので、受け手の画面には③「動いていたが取れない状態」ではなく
 * ⑥「途絶」が出た（アプリ利用は 10 日を越えれば二度と取れない）。
 *
 * ## 写真と動画（design D6 / Q15）
 *
 * 位置の後に、写真と動画へのアクセスと写真の位置（`ACCESS_MEDIA_LOCATION`）を**まとめて 1 度だけ**求める。
 * 断られても収集は始める —— 写真と動画のソースだけが「取れない状態」を報告して待つ（位置は取れ続ける）。
 *
 * ## 健康データ（ST11 / design D4・D6・D9）
 *
 * 写真と動画の後・収集を始める前に、Health Connect の権限の画面を**自動では 1 度だけ**開く。使えない端末では求めずに収集を始める。
 * 印は結果が返ったときに立てる（答えずに終わったら次の起動でもう一度）。読む口は主スレッドを塞がない。
 * 状態の観測（`app_open` / `request_result`）はここで、記録は変わったときだけ未送信へ渡す。
 *
 * ## 利用状況へのアクセス（本人の決定 Q3 / design D6（仮））
 *
 * **その場のダイアログでは取れない。** アプリから開けるのは設定画面までなので、
 * **初回起動で 1 度だけ**そこへ送り、許されなくても収集は始める。
 * 2 度目からは自動で送らない（許さないと決めた本人の邪魔になる）——
 * 以後は常駐の通知から同じ画面へたどれる。
 */
// ライフサイクルの上書き・試験の差し替え口・権限の順と、休止の除外の 1 行とダイアログ（ST13）を同じ画面に持つ。
// 画面は 1 枚だけで、分けると `onResume` / `onDestroy` の配線が 2 か所に割れる
@Suppress("TooManyFunctions")
open class MainActivity : Activity() {
    /** 一度求めた権限。**同じものを無限に求めない**ための記録。 */
    private val asked = mutableSetOf<String>()

    /** 求めている最中。`onResume` と結果の二重呼び出しで再要求しないため。 */
    private var inFlight = false

    /**
     * 位置を断られたことを**もうログに残した**（独立レビュー N2）。
     *
     * `proceed()` は結果の返りと `onResume` で何度も通る —— 通知の権限を求めるようになってからは
     * 1 回の起動で少なくとも 2 回通る。毎回出すと `logcat` が同じ 1 行で埋まり、
     * **環状の置き場から他の行が押し出される**（`logcat -t 400` を読む計測テストの前提に直接効く）。
     * `LocationService` の `source_unavailable` で潰したのと同じ型。
     */
    private var deniedLogged = false

    /** 健康データの段を越えた（この画面では 1 度だけ通る。越えたら `start()` へ進む）。 */
    private var healthDone = false

    /** この起動の `app_open` の観測を済ませた（D9）。 */
    private var healthOpenObserved = false
    private var setupLaunched = false
    private var introRowShownInThisActivity = false
    private var exemptSettingsOpened = false
    private var usageAccessOpenedInThisStart = false
    private var updateStarted = false
    private val updateChecker by lazy { UpdateChecker(this) }

    private val healthRecorder: HealthPermissionRecorder by lazy {
        val marks = healthMarks()
        val store = HealthStateStore(marks)
        HealthPermissionRecorder(
            read = { healthPermissions().read(this) },
            autoRequested = { marks.getBoolean(ASKED_HEALTH_PERMISSIONS, false) },
            store = store,
            clock = AndroidDeviceClock(this),
            deviceId = resolveDeviceId(AndroidIdStore(this)) { UUID.randomUUID().toString() },
            userId = Config.userId,
            zone = ZoneId.systemDefault(),
            newId = { UUID.randomUUID().toString() },
            emit = healthRecordSink(),
            log = { Log.i(TAG, it) },
            remember = healthRemember(store),
            pending = healthPendingSlot(),
        )
    }

    private fun healthMarks() = getSharedPreferences(HEALTH_PREFS, MODE_PRIVATE)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        UpdateInstall.clean(this)
        Config.initialize(this)
        if (shouldOfferInitialSetup() && !Config.isComplete &&
            !getSharedPreferences(Config.SETUP_PREFS, MODE_PRIVATE).getBoolean(SETUP_SKIPPED, false)
        ) {
            setupLaunched = true
            startActivityForResult(Intent(this, SetupActivity::class.java), SETUP_REQUEST)
        }
    }

    /** 初回の自動導線はランチャーからの起動だけ。設定画面から戻る経路は onActivityResult が扱う。 */
    protected open fun shouldOfferInitialSetup(): Boolean = intent?.action == Intent.ACTION_MAIN

    /**
     * 失敗の行は executor のスレッドが書く（落とせなかった・指紋が合わなかった）。書かれたら、
     * いま出している行をその場で描き直す（次に開くまで待たせない。review/code.md R60）。
     */
    private var redrawStatus: (() -> Unit)? = null
    private val failureListener = android.content.SharedPreferences.OnSharedPreferenceChangeListener { _, _ ->
        runOnUiThread { if (!isFinishing) redrawStatus?.invoke() }
    }

    override fun onPause() {
        UpdateInstall.failurePreferences(this).unregisterOnSharedPreferenceChangeListener(failureListener)
        super.onPause()
    }

    override fun onResume() {
        super.onResume()
        UpdateInstall.failurePreferences(this).registerOnSharedPreferenceChangeListener(failureListener)
        // 設定画面から戻った後は、行が再び見えるので入れ替えの印を立ててよい。
        // start() ごとに戻すと、設定を開いた回の途中で start() が呼ばれた場合にも保護が外れる。
        exemptSettingsOpened = false
        if (!inFlight) proceed()
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == HEALTH_REQUEST) {
            // 求めが中断されると framework は空の配列で呼ぶ（Activity#onRequestPermissionsResult）。
            // 答えていないので印は立てない —— 次の起動でもう一度求める（design D4。review/code.md R13 / R26）
            onHealthRequestReturned(answered = permissions.isNotEmpty())
            return
        }
        inFlight = false
        // **grantResults は見ない**（上の理由）。実際の権限状態だけを見る
        proceed()
    }

    private val granted: (String) -> Boolean =
        { checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED }

    /**
     * 無くても始めるが、あったほうがよいもの。
     *
     * **前提を持つのは背景の位置だけ**（独立レビュー I1）。前景が許可された後でしか求められないので、
     * 前景が無いあいだは一覧に入れない（入れても OS が即座に拒否で返し、`asked` に入って二度と求められなくなる）。
     *
     * **通知の権限に位置の可否は関係ない。むしろ位置を拒んだ端末ほど要る** ——
     * Android 13 以降、通知の権限が無いと**前景サービスは立っても通知が表示されない**。
     * 表示されないと、design D6 の「以後は常駐の通知から同じ設定画面へたどれる」が
     * その本人にだけ効かず（自動で送るのは 1 度だけなので）**利用状況へのアクセスへ戻る道が消える**。
     * ST04 の 83 日の知らせも出せない。
     */
    private fun niceToHave(): List<String> = buildList {
        // 背景が無いと、START_STICKY で立て直されたとき位置を取れずに収集が止まる
        if (granted(Manifest.permission.ACCESS_FINE_LOCATION)) {
            add(Manifest.permission.ACCESS_BACKGROUND_LOCATION)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            add(Manifest.permission.POST_NOTIFICATIONS)
        }
    }

    /** 足りない権限を 1 段ずつ求め、求め終わったら収集を始める。 */
    private fun proceed() {
        if (setupLaunched) return
        val fine = Manifest.permission.ACCESS_FINE_LOCATION
        if (!granted(fine) && fine !in asked) {
            ask(fine)
            return
        }
        if (!granted(fine)) {
            // 一度求めて、それでも無いなら断られた。**それでも収集は始める**（ST06 / Q7）——
            // 位置だけが③「取れない状態」として生存信号に載り、アプリ利用は取れ続ける。
            // **1 回の起動で 1 行だけ**（N2）
            if (!deniedLogged) {
                Log.w(TAG, Telemetry.line("permission_denied", source = LOGICAL_SOURCE))
                deniedLogged = true
            }
        } else {
            // 設定画面で許されて戻ってきた。次に断られたらまた 1 行出す
            deniedLogged = false
        }
        // **位置の可否で枝を分けない**（独立レビュー I1）。前提を持つのは背景の位置だけで、
        // それは `niceToHave()` の中で見る —— 分けると、位置を拒んだ端末が通知の権限を 1 度も求めない
        val next = niceToHave().firstOrNull { !granted(it) && it !in asked }
        // 位置の後に、写真と動画へのアクセスと写真の位置を**まとめて 1 度だけ**求める（design D6）。
        // 14 以降の「選んだ写真だけ」は画像・動画・選んだ写真だけを同じ要求で求めないと選び方が出ない。
        // 断られても収集は始める（取得条件が欠けたソースだけが止まる。Q15 は読み手が持つ）
        val media = mediaPermissionsToAsk(Build.VERSION.SDK_INT).filter { !granted(it) && it !in asked }
        when {
            next != null -> ask(next)
            media.isNotEmpty() -> {
                asked += media
                inFlight = true
                requestPermissionGroup(media)
            }
            !healthDone -> proceedHealth()
            else -> start()
        }
    }

    /**
     * 健康データの段（D4）。観る・読む・求めるかの判断は別の糸で行い、読み終えるまで [inFlight] で先へ進まない。
     * 求めるのは、使えて・印が無く・求めるもののどれかが許されていないとき（全部許されていれば画面を出さない）。
     */
    private fun proceedHealth() {
        inFlight = true
        runHealth {
            val request = runCatching { healthRequestIntent() }
                .onFailure {
                    Log.w(
                        TAG,
                        Telemetry.line(
                            "health_permission_step_failed",
                            source = HEALTH_LOGICAL_SOURCE,
                            error = it.javaClass.simpleName
                        )
                    )
                }
                .getOrNull()
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                inFlight = false
                if (request == null) {
                    healthDone = true
                    proceed()
                } else {
                    launchHealthRequest(request)
                }
            }
        }
    }

    /**
     * 起動ごとの最初の通過で `app_open` を観てから、求める画面の intent を返す（求めないなら null）。
     * 観たときの読みを求めるかの判断にもそのまま使う（読み直すと、記録と判断が別の状態に基づく。review/code.md R28）。
     * 読みが返らないときは [healthReadTimeoutMs] で諦めて投げる —— 呼び手が求めずに先へ進む（収集を止めない。R20 / R25）。
     */
    private fun healthRequestIntent(): Intent? = runBlocking {
        val health = healthPermissions()
        val reading = withTimeout(healthReadTimeoutMs()) {
            if (!healthOpenObserved) {
                healthOpenObserved = true
                healthRecorder.observeHealthPermissions(HealthTrigger.APP_OPEN)
            } else {
                health.read(this@MainActivity)
            }
        }
        val wanted = healthPermissionsToAsk(reading.availability, reading.features)
        val asked = healthMarks().getBoolean(ASKED_HEALTH_PERMISSIONS, false)
        if (asked || wanted.all { it in reading.grantedPermissions }) {
            null
        } else {
            health.createRequestIntent(this@MainActivity, wanted.toSet())
        }
    }

    private fun launchHealthRequest(intent: Intent) {
        inFlight = true
        val opened = runCatching {
            // Android 14 以降の client は、ComponentActivity の結果の登録簿だけが受け取れる内向きの intent
            // （`ActivityResultContracts.RequestMultiplePermissions`）を返す。`Activity` のまま開くと解決できずに
            // 失敗する（計測テストの実測 2026-10-25: START の result code=-91）。design D3 の反転条件どおり、
            // そのときは中の権限を framework の口（`requestPermissions`）で求める
            val framework = intent.takeIf { it.action == ACTION_REQUEST_PERMISSIONS }
                ?.getStringArrayExtra(EXTRA_PERMISSIONS)
            if (framework != null) {
                requestHealthPermissions(framework)
            } else {
                startActivityForResult(intent, HEALTH_REQUEST)
            }
        }.isSuccess
        if (!opened) {
            // 開けなかった端末で止まらない。印は立てない（次の起動でもう一度試す）
            Log.w(
                TAG,
                Telemetry.line("health_permission_step_failed", source = HEALTH_LOGICAL_SOURCE, error = "launch")
            )
            inFlight = false
            healthDone = true
            proceed()
        }
    }

    @Deprecated("Activity のまま使う（design D3）。結果の中身は見ず、読み直す")
    @Suppress("DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == SETUP_REQUEST) {
            setupLaunched = false
            proceed()
            return
        }
        if (requestCode != HEALTH_REQUEST) return
        onHealthRequestReturned(answered = true)
    }

    /**
     * 健康データの権限の画面から戻った（13 以前は `onActivityResult`、14 以降は `onRequestPermissionsResult`）。
     * [answered] が false（求めが中断された）なら印を立てず、この起動では求め直さずに先へ進む。
     */
    private fun onHealthRequestReturned(answered: Boolean) {
        inFlight = true
        runHealth {
            // **結果が返ったときに印を立てる**（D4）。**結果の中身は見ない**。実際の状態を読み直して観る。
            // 印は観る前に書く（記録の `auto_requested` に写る）。ディスクへの同期の書き込みなので主スレッドでは書かない（R30）
            if (answered) healthMarks().edit().putBoolean(ASKED_HEALTH_PERMISSIONS, true).commit()
            runCatching {
                runBlocking {
                    withTimeout(
                        healthReadTimeoutMs()
                    ) { healthRecorder.observeHealthPermissions(HealthTrigger.REQUEST_RESULT) }
                }
            }
                .onFailure {
                    Log.w(
                        TAG,
                        Telemetry.line(
                            "health_permission_step_failed",
                            source = HEALTH_LOGICAL_SOURCE,
                            error = it.javaClass.simpleName
                        )
                    )
                }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                inFlight = false
                healthDone = true
                proceed()
            }
        }
    }

    /** 健康データの権限の読み口と求める口。**試験だけが差し替える**（Robolectric は Health Connect を持たない）。 */
    protected open fun healthPermissions(): HealthPermissions = ClientHealthPermissions()

    /** Health Connect の読みを待つ上限（サービスと同じ。review/code.md R20）。**試験だけが縮める**。 */
    protected open fun healthReadTimeoutMs(): Long = LocationService.HEALTH_READ_TIMEOUT_MS

    /** 画面の recorder の控え。本番はプロセスで 1 つ（Activity が作り直されても残る。review/code.md R24）。試験は試験ごとに作る。 */
    protected open fun healthPendingSlot(): HealthPendingSlot = HealthRecordHandoff.screenPending

    /** 健康データの読みを回す糸（主スレッドを塞がない）。試験はその場で回す。 */
    protected open fun runHealth(task: () -> Unit) {
        healthExecutor.execute(task)
    }

    /** 観た状態の記録の渡し先。本番は収集のサービスが未送信へ積む（[HealthRecordHandoff]）。積めたかを返す。 */
    protected open fun healthRecordSink(): (IngestRequest) -> Boolean = HealthRecordHandoff::offer

    /**
     * 最後の状態の書き換え。本番は**記録が未送信に書けた後**（預け口はメモリだけで、プロセスが終わると消える）。
     * 試験は渡し先を差し替えるので、その場で書く。
     */
    protected open fun healthRemember(store: HealthStateStore): (HealthState, () -> Unit) -> Unit =
        { state, settled ->
            HealthRecordHandoff.afterDrain {
                store.remember(state)
                settled()
            }
        }

    private fun ask(permission: String) {
        asked += permission
        inFlight = true
        requestPermission(permission)
    }

    /** 健康データの権限を framework の口で求める（Android 14 以降。[launchHealthRequest]）。**試験だけが差し替える**。 */
    protected open fun requestHealthPermissions(permissions: Array<String>) {
        requestPermissions(permissions, HEALTH_REQUEST)
    }

    /** OS へ権限を 1 度にまとめて求める。**試験だけが差し替える**（[requestPermission] と同じ理由）。 */
    protected open fun requestPermissionGroup(permissions: List<String>) {
        requestPermissions(permissions.toTypedArray(), REQUEST)
    }

    /**
     * OS へ権限を求める。**試験だけが差し替える**（`LocationService` の取得元と同じ形）——
     * `Activity.requestPermissions` は final で、求めた回数を外から数える口が無い。
     */
    protected open fun requestPermission(permission: String) {
        requestPermissions(arrayOf(permission), REQUEST)
    }

    private fun start() {
        usageAccessOpenedInThisStart = false
        // 足りないものは種別だけ残す。**値は出さない**（製造準備 A-2）
        if (!granted(Manifest.permission.ACCESS_BACKGROUND_LOCATION)) {
            Log.w(TAG, Telemetry.line("degraded", source = LOGICAL_SOURCE, error = "no_background_location"))
        }
        // **先に収集を始める**（本人の決定 Q3「拒んでも位置の収集は始める」）——
        // 設定画面から戻ってこない本人の端末でも、収集はもう動いている
        startForegroundService(Intent(this, LocationService::class.java).putExtra(EXTRA_STARTED_FROM_FOREGROUND, true))
        sendToUsageAccessOnce()
        val state = unusedAppRestrictionsReader().read(this)
        val restricted = state == UnusedAppRestrictionsState.NOT_EXEMPT || state == UnusedAppRestrictionsState.UNKNOWN
        // S-01 の更新を待っている間だけ、手元に残している日数つきの 1 行を出す（ST50 / D6）
        val waitStore = ContractWaitStore(getSharedPreferences(ContractWaitStore.PREFS, MODE_PRIVATE))
        val notice = screenNotice(waitStore)
        val setupNeeded = !Config.isComplete
        // ランチャーから開く通常のメイン画面では、設定済みでも変更の入口を残す。
        // 権限・設定の途中経路は従来どおり収集を始めて直ちに閉じる。
        val setupRow = shouldOfferInitialSetup()
        val updatePreferences = getSharedPreferences(UpdateCheck.PREFS, MODE_PRIVATE)
        val updateAvailable = updatePreferences.getString("latest", null)
            ?.let { UpdateCheck.isNewer(BuildConfig.VERSION_NAME, it) } == true
        if (!updateStarted && UpdateInstall.consumeUpdateStart(this, intent)) {
            updateStarted = true
            UpdateInstall.start(this)
        }
        UpdateInstall.clearResolvedUnknownSourcesFailure(
            this,
            Build.VERSION.SDK_INT < Build.VERSION_CODES.O || packageManager.canRequestPackageInstalls(),
        )
        val updateStale = updatePreferences.getBoolean("enabled", true) && updatePreferences.getString("last_reason", null) != null &&
            UpdateCheck.stale(
                java.time.Instant.now(),
                updatePreferences.getString("last_ok_at", null)
                    ?.let { runCatching { java.time.Instant.parse(it) }.getOrNull() }
                    ?: updatePreferences.getString("intro_shown_at", null)
                        ?.let { runCatching { java.time.Instant.parse(it) }.getOrNull() },
            )
        val updateIntroPending = Config.isComplete && (updateChecker.introPending() || introRowShownInThisActivity || updateAvailable)
        val updateEnabled = updatePreferences.getBoolean("enabled", true)
        val failureLine = UpdateInstall.visibleFailureLine(this, updateAvailable && updateEnabled)
        val statusRow = restricted || notice != null || setupRow
        val updateRow = updateIntroPending || updateStale || failureLine != null
        if (statusRow || updateRow) {
            // 閉じない。画面に 1 行出し続ける（設定から戻れば onResume が読み直し、外れていれば・更新を済ませていれば閉じる）
            val shownState = state.takeIf { restricted }
            redrawStatus = { showStatus(shownState, notice, setupNeeded, setupRow) }
            showStatus(shownState, notice, setupNeeded, setupRow)
            if (state == UnusedAppRestrictionsState.NOT_EXEMPT) askToExemptOnce()
            if (Config.isComplete && introRowShownInThisActivity && exemptDialog?.isShowing != true &&
                !exemptSettingsOpened && !usageAccessOpenedInThisStart
            ) {
                updateChecker.markIntroShown()
            }
        } else {
            redrawStatus = null
            finish()
        }
    }

    /**
     * 「使っていないアプリの一時停止」の除外の状態の読み口。**試験だけが差し替える**
     * （Robolectric は OS の除外の状態を持たない）。
     */
    protected open fun unusedAppRestrictionsReader(): UnusedAppRestrictionsReader = SystemUnusedAppRestrictionsReader

    /** いま出している除外の案内。`onResume` のたびに `start()` を通るので、出している間は重ねて出さない。 */
    private var exemptDialog: AlertDialog? = null

    /**
     * 対象から外れていないとき、説明のダイアログを**自動では 1 度だけ**出す（design D12（仮））。
     * 印は**本人が答えたとき**（応じた・あとで・閉じた）に立てる（/code-review R33）。出しただけで立てると、
     * 設定の画面にいる間に画面が作り直される（回転・プロセスの終了）とダイアログは消えて印だけが残り、
     * 自動の案内が一度も読まれないまま二度と出ない。
     */
    private fun askToExemptOnce() {
        val asked = UnusedAppRestrictionsAsked(getSharedPreferences(PREFS, MODE_PRIVATE))
        if (asked.asked() || exemptDialog?.isShowing == true) return
        exemptDialog = AlertDialog.Builder(this)
            .setMessage(UNUSED_APP_RESTRICTIONS_EXPLANATION)
            .setPositiveButton(OPEN_SETTINGS_LABEL) { _, _ -> openUnusedAppRestrictionsSettings() }
            .setNegativeButton(NOT_NOW_LABEL, null)
            .setOnDismissListener {
                asked.mark()
                if (Config.isComplete && !exemptSettingsOpened && updateChecker.introPending()) updateChecker.markIntroShown()
                exemptDialog = null
            }
            .show()
    }

    override fun onDestroy() {
        // 答えずに作り直されるときは印を立てない（次の起動でもう一度出す）。窓は閉じておく
        exemptDialog?.setOnDismissListener(null)
        exemptDialog?.dismiss()
        exemptDialog = null
        super.onDestroy()
    }

    private fun openUnusedAppRestrictionsSettings() {
        exemptSettingsOpened = true
        val opened = runCatching { startActivity(manageUnusedAppRestrictionsIntent(this)) }.isSuccess
        if (!opened) Log.w(TAG, Telemetry.line("unused_app_restrictions_settings_missing", source = LOGICAL_SOURCE))
    }

    /**
     * 画面の行。休止の除外（外れていない / 読めなかった。外れていないときだけ「設定を開く」を添える）と、
     * S-01 の更新を待っている間の 1 行。どちらも無ければ呼ばない。
     */
    private fun showStatus(
        state: UnusedAppRestrictionsState?,
        notice: ContractNotice?,
        setupNeeded: Boolean = false,
        setupRow: Boolean = false,
    ) {
        val density = resources.displayMetrics.density
        val pad = (PADDING_DP * density).toInt()
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, pad, pad, pad)
            // targetSdk 35 以降を Android 15 以降で開くと全面表示が強いられ、中身が状態の帯と題の帯の裏に入る
            // （録画で実測: 1 行も「設定を開く」も題の帯に隠れ、押しても設定が開かなかった）。
            // 題の帯は inset に数えられないので隠し、状態の帯・操作の帯のぶんを余白に足す
            setOnApplyWindowInsetsListener { v, insets ->
                val bars = insets.getInsets(WindowInsets.Type.systemBars())
                v.setPadding(pad + bars.left, pad + bars.top, pad + bars.right, pad + bars.bottom)
                insets
            }
        }
        actionBar?.hide()
        val updatePrefs = getSharedPreferences(UpdateCheck.PREFS, MODE_PRIVATE)
        if (Config.isComplete && (updateChecker.introPending() || introRowShownInThisActivity)) {
            column.addView(TextView(this).apply { text = "更新の確認: 有効（切るには設定の画面）" })
            introRowShownInThisActivity = true
        }
        val updateOffered = updatePrefs.getString("latest", null)
            ?.let { UpdateCheck.isNewer(BuildConfig.VERSION_NAME, it) } == true
        updatePrefs.getString("latest", null)?.let { latest ->
            if (UpdateCheck.isNewer(BuildConfig.VERSION_NAME, latest)) {
                val found = updatePrefs.getString("found_at", null)?.let { runCatching { java.time.Instant.parse(it) }.getOrNull() }
                val button = Button(this).apply {
                    text = "更新あり $latest（${UpdateCheck.date(found)} に見つけた）"
                    setOnClickListener { UpdateInstall.start(this@MainActivity) }
                }
                column.addView(button)
            }
        }
        UpdateInstall.visibleFailureLine(this, updateOffered && updatePrefs.getBoolean("enabled", true))?.let { line ->
            column.addView(TextView(this).apply { text = line })
        }
        if (updatePrefs.getBoolean("enabled", true) && updatePrefs.getString("last_reason", null) != null) {
            val lastOk = updatePrefs.getString("last_ok_at", null)?.let { runCatching { java.time.Instant.parse(it) }.getOrNull() }
            val since = lastOk ?: updatePrefs.getString("intro_shown_at", null)?.let { runCatching { java.time.Instant.parse(it) }.getOrNull() }
            if (UpdateCheck.stale(java.time.Instant.now(), since)) {
                column.addView(TextView(this).apply { text = UpdateCheck.staleText(lastOk, updatePrefs.getString("last_reason", null)) })
            }
        }
        if (notice != null) column.addView(TextView(this).apply { text = notice.line })
        if (setupRow) {
            val stopped = PauseStore.of(this).views().filter { it.active }.flatMap { it.kinds }.distinct()
            if (stopped.isNotEmpty()) {
                column.addView(TextView(this).apply { text = "Ⅱ 止めている: ${PauseText.names(stopped)}" })
            }
            column.addView(
                Button(this).apply {
                    text = PauseActivity.TITLE
                    setOnClickListener { startActivity(Intent(this@MainActivity, PauseActivity::class.java)) }
                }
            )
            if (setupNeeded) column.addView(TextView(this).apply { text = SETUP_LINE })
            column.addView(
                Button(this).apply {
                    text = SETUP_LABEL
                    setOnClickListener { startActivity(Intent(this@MainActivity, SetupActivity::class.java)) }
                }
            )
        }
        if (state != null) {
            column.addView(
                TextView(this).apply {
                    text = if (state == UnusedAppRestrictionsState.NOT_EXEMPT) NOT_EXEMPT_LINE else UNKNOWN_LINE
                },
            )
        }
        if (state == UnusedAppRestrictionsState.NOT_EXEMPT) {
            column.addView(
                Button(this).apply {
                    text = OPEN_SETTINGS_LABEL
                    // タップの的は 24 dp 以上（余裕を見て 48 dp）
                    minimumHeight = TypedValue.applyDimension(
                        TypedValue.COMPLEX_UNIT_DIP,
                        BUTTON_MIN_HEIGHT_DP,
                        resources.displayMetrics,
                    ).toInt()
                    setOnClickListener { openUnusedAppRestrictionsSettings() }
                },
            )
        }
        setContentView(column)
    }

    /**
     * 「利用状況へのアクセス」の設定画面へ**初回起動で 1 度だけ**送る（本人の決定 Q3 / design D6（仮））。
     *
     * **送ったことを端末に残す。** インスタンスにだけ持つと、アプリを開き直すたびに設定画面が開き、
     * 「許さない」と決めた本人の邪魔になる（D6 が避けた当のこと）。
     * **許可されていれば送らない**（既に許している本人を設定画面へ連れていかない）。
     */
    private fun sendToUsageAccessOnce() {
        val marks = getSharedPreferences(PREFS, MODE_PRIVATE)
        if (marks.getBoolean(SENT_TO_USAGE_ACCESS, false)) return
        if (usageAccessCapability(this).blockers.none { it == Capability.PERMISSION }) return
        // **先に印を書く。** 開けなかった端末（設定画面を持たない）で毎回試し続けないため
        marks.edit().putBoolean(SENT_TO_USAGE_ACCESS, true).apply()
        val sent = runCatching { startActivity(usageAccessSettingsIntent()) }.isSuccess
        usageAccessOpenedInThisStart = sent
        if (!sent) Log.w(TAG, Telemetry.line("usage_access_settings_missing", source = APP_USAGE_LOGICAL_SOURCE))
    }

    internal companion object {
        const val EXTRA_STARTED_FROM_FOREGROUND = "dev.ashiato.collector.STARTED_FROM_FOREGROUND"
        private const val TAG = "ashiato"
        private const val REQUEST = 1
        const val HEALTH_REQUEST = 2

        /**
         * Android 14 以降の client が返す intent の action と、求める権限の extra
         * （`ActivityResultContracts.RequestMultiplePermissions`）。
         */
        const val ACTION_REQUEST_PERMISSIONS = "androidx.activity.result.contract.action.REQUEST_PERMISSIONS"
        const val EXTRA_PERMISSIONS = "androidx.activity.result.contract.extra.PERMISSIONS"
        private val healthExecutor: Executor = Executors.newSingleThreadExecutor { r ->
            Thread(r, "health-permission").apply { isDaemon = true }
        }

        /** 「1 度だけ」を端末に残す置き場（design D6（仮））。**試験も同じ名前を読む。** */
        const val PREFS = "collector"
        const val SENT_TO_USAGE_ACCESS = "sent_to_usage_access"
        const val SETUP_SKIPPED = "setup_skipped"
        private const val SETUP_REQUEST = 3

        const val NOT_EXEMPT_LINE = "使っていないアプリの一時停止の対象になっています"
        const val UNKNOWN_LINE = "使っていないアプリの一時停止の除外の状態を読めなかった"
        const val OPEN_SETTINGS_LABEL = "設定を開く"
        const val SETUP_LABEL = "送り先の設定"
        const val SETUP_LINE = "送り先が設定されていません"
        const val NOT_NOW_LABEL = "あとで"
        private const val PADDING_DP = 16
        private const val BUTTON_MIN_HEIGHT_DP = 48f
        const val UNUSED_APP_RESTRICTIONS_EXPLANATION =
            "数か月開かないと、OS が権限を外し通知を止めます。足跡を取り続けるため、一時停止の対象から外す設定を開きますか。"
    }
}
