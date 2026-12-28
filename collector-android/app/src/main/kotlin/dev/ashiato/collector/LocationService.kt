// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.SystemClock
import android.util.Log
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.KSerializer
import java.io.File
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeParseException
import java.util.UUID
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.TimeUnit

internal fun foregroundServiceTypeFor(
    replacedStart: Boolean,
    promoted: Boolean,
    fine: Boolean,
    background: Boolean,
): Int {
    // 更新の後の受け手からの起動（replacedStart）は、裏の位置の権限が無ければ位置の種別で起こせない（ST58 D10）
    val locationAllowedNow = !replacedStart || background
    return if (promoted || (fine && locationAllowedNow)) {
        ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
    } else {
        ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
    }
}

/** 更新の後に specialUse で起きている間、位置だけを権限不足として扱う（ST58 D10）。入力は判定表の 6 つの列そのもの。 */
@Suppress("LongParameterList")
internal fun replacementLocationCapability(
    replacedStart: Boolean,
    isLocation: Boolean,
    type: Int,
    fine: Boolean,
    background: Boolean,
    actual: Capability,
): Capability {
    val startedWithoutLocation = replacedStart && type == ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
    val waitingForBackground = fine && !background
    return if (isLocation && startedWithoutLocation && waitingForBackground) {
        Capability(capturable = false, blockers = listOf(Capability.PERMISSION))
    } else {
        actual
    }
}

/**
 * `source_unavailable` の重複抑止。
 *
 * 比較・ログ・状態更新と、取得可能へ戻ったときの解除を同じ錠で守る。可視性だけでは、
 * collectorThread と取得の ticker が同時に同じ理由を読み、同じ行を 2 回出せてしまう。
 */
internal class UnavailableLogGate {
    private var lastReason: String? = null

    @Synchronized
    fun unavailable(reason: String, log: () -> Unit) {
        if (lastReason == reason) return
        log()
        lastReason = reason
    }

    @Synchronized
    fun available() {
        lastReason = null
    }
}

/**
 * 60 秒ごとに位置を取り、5 分ごとにまとめて送る（FR-1 / design D7 / design D9）。
 *
 * **前景サービスにする理由**: Android は継続的な位置取得を前景サービスなしに許さない。
 * 常時通知が出るのは本人が受け入れ済み（design D7）。
 * 本人の操作を必要とする収集は途切れる —— 成功条件 1 は「1 年間途切れない」こと。
 */
open class LocationService : Service() {
    private lateinit var outbox: Outbox<IngestRequest>
    private lateinit var heartbeatOutbox: Outbox<HeartbeatRequest>
    private lateinit var dropsOutbox: Outbox<DropReport>

    /** 画像の原本の送り待ちと欠けの報告（上限の対象にしない。design D8 / D11） */
    private lateinit var mediaStore: MediaLedgerStore
    private lateinit var originalPipeline: OriginalPipeline

    /** 原本の送り手の糸。**記録の送信の糸とは別**（数 GB を送る間、生存信号と破棄の報告を止めない）。使われるまで作らない */
    private val originalThread: ExecutorService by lazy { newOriginalExecutor() }
    private lateinit var ageClock: AgeClock
    private lateinit var ledger: DropLedger
    private var replacedStart = false
    private var foregroundPromoted = false

    /**
     * 置き場に書けなかった記録の数え。**ソースごとに別ファイル**（tasks 5.1 / 独立レビュー R10）——
     * 1 本にまとめると、アプリ利用の書き込みが失敗した件数が**位置の破棄として報告される**。
     */
    private lateinit var writeFailed: Map<String, WriteFailedLedger>
    private lateinit var retention: Retention<IngestRequest>

    /** 送れない記録の台帳（CH34 / D10）。起動し直しても読み、日数と知らせの数えが飛ばす（空きが足りないときはほかと同じに古い順に捨てる。CH33） */
    private lateinit var tooLargeLedger: TooLargeLedger

    /** 記録の送り手。送らない印を外すために見回りが触る（CH34 / D9） */
    @Volatile
    private var recordsSender: Sender<IngestRequest>? = null
    private lateinit var notifier: RetentionNotifier
    private lateinit var spaceNotifier: SpaceNotifier
    private lateinit var undeliveredNotifier: UndeliveredNotifier
    private val deliveryMark by lazy { DeliveryMark(store("last-delivered")) { Log.i(TAG, it) } }

    /** 記録の送り手が受理せずに持っている行の数を引く口（送り手を立てるまでは 0） */
    @Volatile
    private var rejectedCountOf: (Long) -> Int = { 0 }
    private fun rejectedCount(olderThanMs: Long): Int = rejectedCountOf(olderThanMs)

    /** 「S-01 の更新を待っている」状態（ST50 / D9）。画面の行と通知が同じ値を読む */
    private val contractStore by lazy { ContractWaitStore(getSharedPreferences(ContractWaitStore.PREFS, MODE_PRIVATE)) }
    private val contractGate by lazy { ContractGate(contractStore, { Log.i(TAG, it) }) }
    private val contractNotifier by lazy { ContractNotifier(this, contractStore) { Log.i(TAG, it) } }
    private val setupNotifier by lazy {
        SetupNotifier(this, getSharedPreferences(Config.SETUP_PREFS, MODE_PRIVATE)) { Log.i(TAG, it) }
    }
    private val destinationGate by lazy {
        DestinationGate(getSharedPreferences(Config.SETUP_PREFS, MODE_PRIVATE))
    }
    private val channelNotifier by lazy { ChannelMismatchNotifier(this, contractStore) }
    private val updateChecker by lazy { newUpdateChecker() }

    /** 見回りを 1 本の糸ずつにする錠（位置の糸と送信の糸が同時に入らない。review R14）。 */
    private val maintenanceLock = Any()
    private var lastMaintenanceMs = Long.MIN_VALUE

    /** 受け口の応答の `Date`（ST05）。記録の送り手が置き、測定が取り出す。 */
    private val responseDates = ResponseDateCache()
    private var clockScheduler: ClockSkewScheduler? = null
    private var timeReceiver: BroadcastReceiver? = null

    /**
     * 走らせているソース。**親はこの口だけを見る**（design D5 / tasks 1.1 / 5.1）——
     * 窓も取り込み済みの粒度も積んだ原文の指紋も、**全部ソースの中**にある。
     */
    private lateinit var sources: List<Running>

    /** 写真・スクリーンショット・画像・動画の読み手（4 つのソースで 1 本。design D1 / D22） */
    private lateinit var mediaCapture: MediaCapture
    private lateinit var deviceId: String

    /** 途切れの問い合わせ（ST14）。**位置の生存信号の契機だけ**が呼ぶ。最初に使うまで作らない */
    private val outageExecutor: ExecutorService by lazy { newOutageExecutor() }
    private val outagePoller: OutagePoller by lazy {
        OutagePoller(
            query = newOutageQuery(),
            notice = OutageNotice(getSharedPreferences(OutageNotice.PREFS, MODE_PRIVATE)),
            notifier = OutageNotifier(this) { Log.w(TAG, it) },
            deviceId = { deviceId },
            log = { Log.w(TAG, it) },
            executor = outageExecutor,
            canQuery = { destinationGate.maySend },
            onOutcome = setupNotifier::observe,
        )
    }

    /**
     * 自宅への保存の問い合わせ（CH30 / design D9（仮）・D16）。途切れの問い合わせと**同じ契機・同じ単一スレッドの executor**。
     * もう 1 つの契機は、`too_large` の `c01-video` の欠けの報告が受け取られた送信の回の直後（[TooLargeVideoReportListener]）。
     */
    private val storagePoller: StoragePoller by lazy {
        StoragePoller(
            query = newStorageQuery(),
            storageNotice = StorageNotice(getSharedPreferences(StorageNotice.PREFS, MODE_PRIVATE)),
            unsavedNotice = UnsavedVideoNotice(getSharedPreferences(UnsavedVideoNotice.PREFS, MODE_PRIVATE)),
            notifier = StorageNotifier(this) { Log.w(TAG, it) },
            log = { Log.w(TAG, it) },
            executor = outageExecutor,
            canQuery = { destinationGate.maySend },
            onOutcome = setupNotifier::observe,
            localCount = localUnsavedVideos::count,
        )
    }

    /** サーバのバックアップ異常の問い合わせ。空きの問い合わせと同じ単一スレッドに積む（CH39 D6）。 */
    private val serverAlertPoller: ServerAlertPoller by lazy {
        ServerAlertPoller(
            query = newServerAlertQuery(),
            notice = ServerAlertNotice(getSharedPreferences(ServerAlertNotice.PREFS, MODE_PRIVATE)),
            notifier = ServerAlertNotifier(this) { Log.w(TAG, it) },
            deviceId = { deviceId },
            storageLevel = { StorageNotice(getSharedPreferences(StorageNotice.PREFS, MODE_PRIVATE)).lastReadLevel() },
            log = { Log.w(TAG, it) },
            executor = outageExecutor,
            canQuery = { destinationGate.maySend },
            onOutcome = setupNotifier::observe,
        )
    }

    /** 手元で数える、サーバの件数にまだ入っていない送れない大きい動画（D16・D19（仮））。原本の置き場を開いた後に使う */
    private val localUnsavedVideos: LocalUnsavedVideos by lazy {
        LocalUnsavedVideos(mediaStore.originals, originalPipeline.missingOutbox)
    }
    private var flusher: FlushScheduler? = null

    private lateinit var callback: FixCollector

    /**
     * 走らせている 1 本のソース（design D5）。
     *
     * **数え・生存信号・取得の刻みをソースごとに持つ。** どれかを共有すると、
     * 1 本が欠けたときに他が道連れになる（本人の決定 Q7 が禁じている当のこと）。
     */
    private class Running(
        val cadence: SourceCadence,
        val source: CollectionSource,
        /**
         * 前回の生存信号からの取得の試行と成功（第 5 回 Q17）。
         *
         * **端末の保存領域に置く**（review/code.md の R16）。インスタンスの中だけに持つと、
         * `START_STICKY` の立て直しで `since` ごと新品になり、**死んでいた区間が観測から落ちる**
         * —— 6 時間のうち 5 時間 50 分死んで 10 分前に立て直されると、次の信号は
         * `10 / 10` で「取得率 100 %」になる。それは見分けたかった当の区間。
         */
        val counters: AttemptCounters,
        /** メディアのソースだけが持つ、生存信号の 1 区間ぶんの失敗の段（design D22）。無ければ接続の欄も載せない（D7） */
        val stages: MediaStageLog? = null,
    ) {
        /**
         * 取得元が契機を**自分で配っている**（位置。[CollectionResult.Streaming]）。
         * 立った後の刻みでは何もしない —— 張り直すのは `onStartCommand` の役目（復旧の経路）。
         */
        @Volatile
        var selfDriven: Boolean = false

        /** 直前に見た時に、本人が収集を止めていたか（issue #612）。止めた時間の終わりに 1 度だけ取り直すために覚える */
        @Volatile
        var stopped: Boolean = false

        /** 取得の刻み。**取得条件が欠けていても張る** —— 後から許可されたら次の契機で戻るため */
        var ticker: FlushScheduler? = null

        /** 生存信号の刻み。**取得できなくても出し続ける**（本人の決定 Q7） */
        var beater: FlushScheduler? = null

        /**
         * 直前の契機で「取れなかった」理由。**同じ理由を毎回ログに出さない**ため。
         *
         * 位置の契機は 60 秒ごとなので、権限を拒んだままの端末では 1 日 1440 行になる ——
         * `logcat` は環状の置き場なので、それだけで**他の行が押し出される**
         * （計測テストも `logcat -t 400` で読んでいる）。
         * 取れない状態そのものは生存信号（`blockers`）が区間ごとに持っている。
         */
        val unavailableLog = UnavailableLogGate()
    }

    /** 未送信の置き場を試験から覗く口。**本番の経路は変えない**（review R1）。 */
    internal val outboxForTest: Outbox<IngestRequest> get() = outbox

    /** 生存信号の未送信を試験から覗く口。同上。 */
    internal val heartbeatOutboxForTest: Outbox<HeartbeatRequest> get() = heartbeatOutbox

    /** 起動時の生存信号の糸を試験から覗く口（畳んだかを見る。review/code.md R9）。同上。 */
    internal val startupBeatExecutorForTest: ExecutorService get() = startupBeatThread

    /** 破棄の報告の未送信を試験から覗く口。同上。 */
    internal val dropsOutboxForTest: Outbox<DropReport> get() = dropsOutbox

    /** 破棄の報告の下書きを試験から覗く口。同上。 */
    internal val ledgerForTest: DropLedger get() = ledger

    /** 原本の欠けの未送信を試験から覗く口。同上。 */
    internal val mediaMissingOutboxForTest: Outbox<MediaMissingReport> get() = originalPipeline.missingOutbox

    /** 上限の見回りを試験から呼ぶ口（間引かない）。 */
    internal fun maintainForTest() = maintain(force = true)

    /** 原本の送り手に渡した環境（CH33 / D10（仮）の配線を試験が見る。review/code.md R1）。送信を組む前は null */
    internal var originalEnvironmentForTest: OriginalEnvironment? = null
        private set

    /** 端末の空き容量の読み取り。**試験だけが差し替える**（CH33 D1）。 */
    protected open fun newStorageSpace(): StorageSpace = AndroidStorageSpace(this)

    /** 取得元。**試験だけが差し替える**（review R1）。本番は Play Services（design D7）。 */
    protected open fun newFixSource(): FixSource = FusedFixSource(this)

    /**
     * アプリ利用の取得元。**試験だけが差し替える**（tasks 5.1）——
     * `UsageStatsManager` に溜まった統計は単体では作れないので、単体はこの口の偽物に当たる。
     */
    protected open fun newUsageSource(): UsageSource = UsageStatsSource(this)

    /**
     * 端末の写真と動画の一覧・ファイルを開く口・読み手の刻み・権限の読み取り。**試験だけが差し替える**
     * （実物の一覧は Robolectric では作れない。実物は計測テストが見る）。
     */
    protected open fun newMediaListing(): MediaListing = ContentResolverMediaListing(this)

    protected open fun newMediaFiles(): MediaFileReader = ContentResolverMediaFileReader(this)

    /** 位置の収集とは別の糸（位置の 60 秒の取得を止めない。design D1） */
    protected open fun newMediaTimer(): MediaScanTimer =
        ExecutorMediaScanTimer(Executors.newSingleThreadScheduledExecutor())

    protected open fun readMediaPermissions(): MediaPermissionState = mediaPermissionState(this)

    /** 取得時点のアプリの表示名。同上（端末に触らずに記録の組み立てを試験するため）。 */
    protected open fun newAppLabels(): AppLabels = PackageManagerAppLabels(this)

    /** 更新確認の送り先だけは、Robolectric の loopback 受け手へ差し替える。 */
    internal open fun newUpdateChecker(): UpdateChecker = UpdateChecker(this)

    /**
     * 取得の刻み。**ソースごとに 1 本**（tasks 5.1）—— 1 本にまとめると、
     * 間隔の違うソース（位置 60 秒 / アプリ利用 30 分 / 集計 6 時間）が同じ契機で動く。
     */
    protected open fun newSourceScheduler(logicalSource: String): FlushScheduler = ExecutorFlushScheduler()

    /**
     * 起動の契機の取得を回す（tasks 5.1）。**試験だけが差し替える**（その場で回して順番を決めるため）。
     *
     * **主糸で回さない。** `onStartCommand` は主糸で呼ばれ、初回の集計の取り込みは
     * 4 粒度ぶんの問い合わせと数千件の追記になる —— 主糸を塞ぐと前景サービスが
     * 「応答なし」に見える。刻みの側（[newSourceScheduler]）は既に自分の糸で回っている。
     */
    protected open fun runCollection(task: () -> Unit) {
        collectorThread.execute(task)
    }

    /**
     * 起動時の生存信号の 1 発を回す。**主糸で回さない**（未送信の要約が記録の置き場を全部読むため）。
     * [runCollection] の糸は初回の取り込みで塞がるので、生存信号は別の糸に置く。**試験だけが差し替える**（その場で回す）。
     */
    protected open fun runStartupBeat(task: () -> Unit) {
        runCatching { startupBeatThread.execute(task) }
    }

    private val startupBeatThread: ExecutorService = Executors.newSingleThreadExecutor()

    /** 止める時間の控え（issue #612）。画面と同じ物を使う。**試験だけが差し替える** */
    protected open fun pauseStore(): PauseStore = PauseStore.of(this)

    private val pauses: PauseStore by lazy { pauseStore() }

    /** 止める時間を聞く口（`GET /pauses`）。**試験だけが差し替える** */
    protected open fun newPausesGet(): (String) -> Outcome =
        HttpTransport({ Config.baseUrl }, ::sendingToken, "/pauses")::get

    /** 止める・再開するを収集に当てる糸。**通信しない**（押した事と時刻の境目を、届かない S-01 で待たせない）。試験だけが差し替える */
    protected open fun runPauseChange(task: () -> Unit) {
        runCatching { pauseThread.execute(task) }
    }

    /** 止める操作を送り、止める時間を聞く糸。試験だけが差し替える */
    protected open fun runPauseSync(task: () -> Unit) {
        runCatching { pauseSyncThread.execute(task) }
    }

    private val pauseThread: ExecutorService = Executors.newSingleThreadExecutor()
    private val pauseSyncThread: ExecutorService = Executors.newSingleThreadExecutor()

    private val pauseSync: PauseSync by lazy {
        PauseSync(
            store = pauses,
            post = newTransport("/pauses")::post,
            get = newPausesGet(),
            userId = { Config.userId },
            deviceId = deviceId,
            clock = newDeviceClock(),
            notices = PauseNotifier(this) { Log.w(TAG, it) },
            // 送り先の確かめを待つ間と、系統の違う相手には、送りも聞きもしない
            allowed = { Config.isComplete && destinationGate.maySend && sameChannel() },
            log = { Log.i(TAG, it) },
        )
    }

    /** 系統が合っていると確かめた送り先 */
    private var channelCheckedFor: String? = null

    /** 送り先の系統（開発版・正式版）がこのアプリと合っているか。違うサーバの停止には従わない。届かなければ偽（聞いても待つだけ）。 */
    private fun sameChannel(): Boolean {
        val url = Config.baseUrl
        if (channelCheckedFor == url && !(contractGate.known && contractStore.channelMismatch)) return true
        val answer = ContractGuard(newContractGet(), contractGate).ask()
        val same = answer !is ContractAnswer.Transient && answer !is ContractAnswer.ChannelMismatch
        channelCheckedFor = url.takeIf { same }
        return same
    }

    private val onPausesChanged: () -> Unit = { runPauseChange(::applyPauses) }
    private val pauseEdge by lazy { PauseEdge(this) }

    /**
     * 止める時間を収集に当てる（issue #612）。控えが変わった時・境目の時刻・時計が変わった時に呼ぶ。
     * 呼び損ねても、位置は取得の刻み（60 秒）が、ほかの種類は次の契機が、同じ控えを見て止まり・再開する。
     */
    private fun applyPauses() {
        // メディアの 4 本は読み手が 1 本なので、読み直しは 1 回
        if (sources.map(::applyPause).any { it }) mediaCapture.scanNow()
        pauseEdge.schedule(pauses.nextEdgeMs())
        // 種類が変わった時だけでなく、終わりが延びた時も出し直す
        if (pauseLine() != shownPauses) {
            synchronized(ongoingNotificationLock) {
                getSystemService(NotificationManager::class.java)
                    .notify(NOTIFICATION_ID, notification(shownText ?: ongoingText()))
            }
        }
    }

    /** ソース 1 つに当てる。写真と動画を読み直す時なら真 */
    private fun applyPause(running: Running): Boolean {
        val kind = PauseKind.ofSource(running.cadence.logicalSource) ?: return false
        val stopped = pauses.isPaused(kind)
        val ended = running.stopped && !stopped
        val began = stopped && !running.stopped
        running.stopped = stopped
        val again = ended || (!stopped && rereadPending(running.cadence))
        if (kind == PauseKind.LOCATION && (stopped || ended)) collect(running)
        if (kind == PauseKind.APP_USAGE && (again || began)) runCollection { collect(running) }
        return kind == PauseKind.MEDIA && again
    }

    private fun rereadPending(cadence: SourceCadence): Boolean {
        val reader = when (cadence) {
            SourceCadence.LOCATION -> return false
            SourceCadence.APP_USAGE -> PauseReread.USAGE_EVENTS
            SourceCadence.APP_USAGE_ROLLUP -> PauseReread.USAGE_ROLLUPS
            SourceCadence.PHOTO, SourceCadence.SCREENSHOT, SourceCadence.IMAGE, SourceCadence.VIDEO -> PauseReread.MEDIA
        }
        return pauses.rereadFrom(reader) != null
    }

    /** 控えの変化と境目を受ける。プロセスが落ちていた間の境目は、起動した時の [applyPauses] が拾う。 */
    private fun watchPauses() {
        pauses.addListener(onPausesChanged)
        pauseEdge.watch(::runPauseChange, ::applyPauses)
    }

    /** 起動の契機の取得を回す糸（1 本）。**使われるまで糸は作られない。** */
    private val collectorThread: ExecutorService = Executors.newSingleThreadExecutor()

    /** 原本の受け口（`HEAD` / `PUT`）と端末のファイル・通信の種類。**試験だけが差し替える** */
    protected open fun newOriginalTransport(): OriginalTransport =
        HttpOriginalTransport({ Config.baseUrl }, ::sendingToken) { Config.userId }

    protected open fun newOriginalSource(): OriginalSource = ContentResolverOriginalSource(this)

    protected open fun readUnmetered(): Boolean = isUnmetered(this)

    /** 受け口への POST。**試験だけが差し替える**（到達できない 1 時間・偽のサーバ。design D15）。 */
    protected open fun newTransport(path: String): Transport = HttpTransport({ Config.baseUrl }, ::sendingToken, path)

    /**
     * 送る要求の資格情報。**送り先を読んだ後・要求を出す前に**門を見る（送り先 → 資格情報 → 門の順。
     * 保存は送り先・資格情報・保留を 1 つの編集で書くので、新しい送り先を読んだ要求は必ず保留を見る）。
     * 保留なら要求を出さずに「届かない」で終える（review/code.md R31 の最後の守り。門は Drainer と原本の 1 件ごとにもある）
     */
    private fun sendingToken(): String {
        val token = Config.apiToken
        if (destinationGate.blocked) throw java.io.IOException("destination_held")
        return token
    }

    /**
     * 途切れの問い合わせ（`GET /outages?device_id=&user_id=`。ST14 / design D12・D29（仮））。
     * **差し替えない** —— 設定の利用者を付ける組み立てを試験が通るように、差し替えるのは [newOutageGet] だけ（review/code.md R17）。
     */
    private fun newOutageQuery(): OutageQuery {
        val get = newOutageGet()
        return OutageQuery { id -> get(outageQueryString(id, Config.userId)) }
    }

    /** 自宅への保存の問い合わせ（`GET /media/storage?user_id=`）。差し替えるのは [newStorageGet] だけ。 */
    private fun newStorageQuery(): StorageQuery {
        val get = newStorageGet()
        return StorageQuery { get(storageQueryString(Config.userId)) }
    }

    private fun newServerAlertQuery(): ServerAlertQuery {
        val get = newServerAlertGet()
        return ServerAlertQuery { id -> get(serverAlertQueryString(id, Config.userId)) }
    }

    /** `GET /media/storage` に問い合わせの文字列を付けて打つ口。**試験だけが差し替える**。 */
    protected open fun newStorageGet(): (String) -> Outcome =
        HttpTransport({ Config.baseUrl }, { Config.apiToken }, "/media/storage")::get

    /**
     * S-01 が動画の原本を受け取るかの軽い問い合わせ（D13（仮）。code.md R20）。動画を受け取る S-01 だけが `GET /media/storage` を持つので、
     * 2xx なら受け取る、404 なら受け取らない（この change より前の S-01）、それ以外は分からない
     */
    private fun newVideoProbe(): () -> Boolean? {
        val get = newVideoProbeGet()
        return {
            when (val outcome = get(storageQueryString(Config.userId))) {
                is Outcome.Responded -> when (outcome.status) {
                    in java.net.HttpURLConnection.HTTP_OK until java.net.HttpURLConnection.HTTP_MULT_CHOICE -> true
                    java.net.HttpURLConnection.HTTP_NOT_FOUND -> false
                    else -> null
                }
                else -> null
            }
        }
    }

    /** 動画を受け取るかの問い合わせを打つ口（`GET /media/storage`。空きの通知の問い合わせとは別に数える）。**試験だけが差し替える**。 */
    protected open fun newVideoProbeGet(): (String) -> Outcome =
        HttpTransport({ Config.baseUrl }, { Config.apiToken }, "/media/storage")::get

    /** `GET /outages` に問い合わせの文字列を付けて打つ口。**試験だけが差し替える**。 */
    protected open fun newOutageGet(): (String) -> Outcome =
        HttpTransport({ Config.baseUrl }, { Config.apiToken }, "/outages")::get

    protected open fun newServerAlertGet(): (String) -> Outcome =
        HttpTransport({ Config.baseUrl }, { Config.apiToken }, "/server-alerts")::get

    /** 送る契機の頭の確かめ（`GET /contract`。ST50 / D18（仮））。**試験だけが差し替える** */
    protected open fun newContractGet(): () -> Outcome =
        HttpTransport({ Config.baseUrl }, { Config.apiToken }, "/contract")::get

    /** 原本の送り手を回す糸（送る契機の糸とは別）。試験はその場で回す */
    protected open fun newOriginalExecutor(): ExecutorService = Executors.newSingleThreadExecutor()

    /** 問い合わせ → 決め方 → 通知 → 覚えを直列にする糸（1 本）。**試験だけが差し替える**。 */
    protected open fun newOutageExecutor(): ExecutorService = Executors.newSingleThreadExecutor()

    /** 送信の刻み。同上。1 本の糸で回す —— 送信が重なると同じ記録を 2 回送る。 */
    protected open fun newScheduler(): FlushScheduler = ExecutorFlushScheduler()

    /** 未送信の置き場の根。**端末の保存領域**（深掘り 第 2 回 / ST04 design D1）。 */
    protected open fun outboxDir(): File = File(filesDir, OUTBOX_DIR)

    /** 端末の時計。**試験だけが差し替える**（届いていない時間・常駐の通知の日数の数え。design D2）。 */
    protected open fun newDeviceClock(): DeviceClock = AndroidDeviceClock(this)

    /** 知らせの出し先。**試験では Robolectric の本物の NotificationManager** を通す。 */
    protected open fun newRetentionAlerts(): RetentionAlerts =
        AndroidRetentionAlerts(this, ongoingNotificationLock) { notification(it) }

    /** 端末の時計の測定の刻み（1 時間と測り直し）。**試験だけが差し替える**（ST05 / design D3 / D4）。 */
    protected open fun newClockScheduler(): ClockTicks = ClockTicks(ExecutorFlushScheduler(), ExecutorFlushScheduler())

    /** OS の時計の読み取り。同上。 */
    protected open fun newSystemTimeSources(): SystemTimeSources = AndroidSystemTimeSources()

    private fun store(name: String) = File(outboxDir(), name)

    /**
     * 常駐の通知の本文（tasks 5.4 / R10）。**位置の決め打ちをやめ、走らせているソースの数に合わせる。**
     *
     * **1 か所にする**（独立レビュー M5）—— 前景に上がるときの初期の本文と、
     * 見回りが差し替える本文が別の式だと、片方だけ変えたときに 2 つの文がずれる。
     */
    private fun ongoingText(): String = ongoingBaseText(SourceCadence.entries.size)

    /**
     * 記録の未送信。**区切りファイル**（ST04 / C7 / design D1）。書けなかった記録は固定長の数えに残し（D5）、
     * 積むたびに保持の上限を見回る（新しい契機を起こさない）。
     */
    private fun newOutbox(): Outbox<IngestRequest> = Outbox(
        SegmentStore(
            store("records"),
            IngestRequest.serializer(),
            store(UNREADABLE),
            { Log.w(TAG, it) },
        ),
        age = ageClock::now,
        writeFailures = object : WriteFailures<IngestRequest> {
            override fun failed(item: IngestRequest) {
                // **その記録のソースの数えに入れる**（tasks 5.1）—— 1 本にまとめると、
                // アプリ利用の書き込みの失敗が位置の破棄として報告される
                val counter = writeFailedFor(item.logicalSource) ?: return
                eventInstant(item)?.let(counter::failed)
            }

            override fun recovered(item: IngestRequest) {
                val counter = writeFailedFor(item.logicalSource) ?: return
                eventInstant(item)?.let(counter::recovered)
            }

            override fun lost(item: IngestRequest) {
                // メモリにも持ちきれず手放した —— その場で「書けなかった」破棄として報告する。
                // **下書きを保存できたときだけ固定長の数えから引く**（review R1）。保存できなければ数えに残し、
                // 次の起動の「書けなかった」報告に任せる（固定長の数えは空きが尽きても上書きが通る側の置き場）
                val t = eventInstant(item)
                if (ledger.record(DropReason.WRITE_FAILED, listOf(item.logicalSource to t)) != null) {
                    ledger.endBatch(item.logicalSource, DropReason.WRITE_FAILED, null)
                    val counter = writeFailedFor(item.logicalSource)
                    if (counter != null) t?.let(counter::recovered)
                }
            }
        },
        afterAdd = { maintain(force = false) },
        stampVersion = BuildConfig.COMPONENT_VERSION,
    )

    /**
     * 区切りファイルの未送信の置き場。`stamp` を渡した置き場だけが、積むときに収集アプリの版を書く（ST49 / design D13）。
     * 生存信号の置き場は `stamp` を渡さないが、生存信号は `HeartbeatEmitter` が積むときに版を欄と原文へ入れる（ST51 / design D12）。
     * 生存信号の置き場は**記録とは別**で上限の対象にしない（捨てない。C1 / design D13）。破棄の報告の置き場も上限の外
     * （C2）で、版は下書きが先に持つ（D15）。仕組み（追記・読めない行の退避）は記録とまったく同じものを使う。
     */
    private fun <T : Outboxable> segmentOutbox(
        dir: String,
        serializer: KSerializer<T>,
        stamp: String? = null,
    ): Outbox<T> =
        Outbox(
            SegmentStore(store(dir), serializer, store(UNREADABLE), { Log.w(TAG, it) }),
            age = ageClock::now,
            stampVersion = stamp,
        )

    /** 生存信号の刻み。試験だけが差し替える。**ソースごとに 1 本**（tasks 5.1）。 */
    protected open fun newHeartbeatScheduler(logicalSource: String): FlushScheduler = ExecutorFlushScheduler()

    /**
     * 数えの置き場。**端末の保存領域**（review/code.md の R16）。**ソースごとに別ファイル**
     * （tasks 1.3 / 独立レビュー R10）—— 2 本目が同じ名前を開くと互いの数えを潰し合う。
     * ST06 より前の 1 本は位置の名前へ移る。試験だけが差し替える。
     */
    protected open fun newCounterStore(logicalSource: String): CounterStore =
        FileCounterStore(migrateLegacyCounters(filesDir, logicalSource), logicalSource) { Log.w(TAG, it) }

    /** 休止の除外の状態（生存信号の原文に載せる）。試験が差し替える。 */
    protected open fun readUnusedAppRestrictions() = SystemUnusedAppRestrictionsReader.read(this)

    /**
     * いま取得できる状態か（深掘り Q5）。**試験だけが差し替える。**
     *
     * 権限が剥がれると**プロセスは生きたまま位置が 0 件**になる ——
     * Android は長期間使っていないアプリの権限を自動で剥がす。
     * 稼働だけを送っていると、壊れているのに「動いていた」と残る。
     */
    protected open fun readCapability(source: CollectionSource): Capability = replacementLocationCapability(
        replacedStart,
        source.logicalSource == SourceCadence.LOCATION.logicalSource,
        foregroundServiceType(),
        checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED,
        checkSelfPermission(Manifest.permission.ACCESS_BACKGROUND_LOCATION) == PackageManager.PERMISSION_GRANTED,
        source.capability(this),
    )

    override fun onCreate() {
        super.onCreate()
        Config.initialize(this)
        val marker = File(noBackupFilesDir, "update/replaced-start")
        replacedStart = marker.isFile
        if (replacedStart) marker.delete()
        deviceId = resolveDeviceId(AndroidIdStore(this)) { UUID.randomUUID().toString() }
        // **前景に上がってから置き場を開く**（review R29）。取り込みが長いと、前景に上がる期限（10 秒）を越えて落ちる
        val type = foregroundServiceType()
        startForeground(NOTIFICATION_ID, notification(ongoingText()), type)
        if (replacedStart && type == ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE &&
            checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
        ) {
            val manager = getSystemService(NotificationManager::class.java)
            manager.createNotificationChannel(
                NotificationChannel(UpdateCheck.CHANNEL, "更新", NotificationManager.IMPORTANCE_DEFAULT),
            )
            if (UpdateCheck.canPost(this, manager, UpdateCheck.CHANNEL)) {
                val notification = Notification.Builder(this, UpdateCheck.CHANNEL)
                    .setContentTitle("あしあと。")
                    .setContentText("更新の後、位置の収集が止まっています。開いてください")
                    .setSmallIcon(android.R.drawable.ic_menu_mylocation)
                    .setContentIntent(updateWaitingPendingIntent())
                    .setAutoCancel(true)
                    .build()
                manager.notify(UPDATE_WAITING_NOTIFICATION_ID, notification)
            }
        }
        // **どちらの種別で前景に上がれたかを残す**（tasks 1.4）。立てられなかったときは
        // `startForeground` が投げて `onCreate` ごと落ちるので、**この 1 行が出たこと自体が
        // 「前景サービスが立った」の証拠**になる（計測テストがこれを見る）
        Log.i(TAG, Telemetry.line(foregroundServiceTypeKind(type), source = null))
        openStores()
        callback = FixCollector(
            outbox = outbox,
            deviceId = deviceId,
            userId = Config.userId,
            zone = ZoneId.systemDefault(),
            newId = { UUID.randomUUID().toString() },
            clock = newDeviceClock(),
            log = { Log.i(TAG, it) },
            onFix = { locationCounters?.recordSuccess() },
            stopped = pauses::hits,
        )
        sources = buildSources()
        watchPauses()
        reconcileDestination()
        reconcileHeldLedger()
        // 起動の時点で 1 度見回る（設定が揃っていなくても上限はかかる。深掘り Q1）
        maintain(force = true)
        watchTimeChange()
    }

    /**
     * 保存された設定と、4 種類の未送信および原本の送り待ちを一度だけ突き合わせる。
     *
     * **数えるのは主糸の外**（review/code.md R15）—— 未送信が多いと置き場を全部読むので、
     * `onCreate`・`onStartCommand`（主糸）で回すと応答なしになる。数え終えるまでの間は、保存の
     * commit で立てた保留（[DestinationGate.holdOnSave]）が送信を止めている。
     */
    private fun reconcileDestination() {
        runCollection {
            runCatching {
                // 承認と突き合わせを同じ糸で続けて回す（承認で保留が外れてから立て直すまでの隙間を作らない）
                // -P（組み立て）の送り先は承認済み（D13）。保存した設定が無い間は、-P の値を替えて組み直した APK も
                // 今どおり送る（前の -P の承認が残って保留に倒れない。review/code.md R47）。保存済み URL はここで
                // 承認しない —— 保存した設定があれば、それと未送信を通常の門で突き合わせる。
                if (Config.hasBuildSetup && (destinationGate.approved == null || !Config.hasSavedSetup)) {
                    destinationGate.approve(Config.buildBaseUrl)
                }
                destinationGate.reconcile(Config.baseUrl, countBacklog())
                if (destinationGate.blocked) showDestinationNotice()
            }.onFailure {
                Log.w(
                    TAG,
                    Telemetry.line("destination_reconcile_crashed", source = null, error = it.javaClass.simpleName)
                )
            }
        }
    }

    /**
     * 送れない記録の台帳から、もう未送信に無い識別子を外す（CH34 review/code.md R14）。台帳が空なら何も読まない。
     * **主糸の外**（未送信を全部読む。[reconcileDestination] と同じ糸）。
     * 外したら常駐の通知を 1 度更新する —— 起動の見回り（`maintain(force = true)`）はこの糸を待たずに走るので、
     * 見直しの前の件数で通知が出ていることがある（review/code.md R20）。
     */
    private fun reconcileHeldLedger() {
        runCollection {
            runCatching {
                if (tooLargeLedger.releaseMissing(outbox::presentOf) > 0) refreshOngoingNotice()
            }.onFailure {
                Log.w(
                    TAG,
                    Telemetry.line(
                        "too_large_ledger_reconcile_crashed",
                        source = null,
                        error = it.javaClass.simpleName,
                    ),
                )
            }
        }
    }

    /** 常駐の通知だけを今の数えで出し直す（見回りと同じ錠の中で。保持の上限の見回りは走らせない）。 */
    private fun refreshOngoingNotice() {
        if (!::notifier.isInitialized) return
        synchronized(maintenanceLock) {
            runCatching { notifier.update() }.onFailure {
                Log.w(TAG, Telemetry.line("notifier_crashed", source = null, error = it.javaClass.simpleName))
            }
        }
    }

    /** 4 種類の未送信と原本の送り待ちの件数と期間。置き場は 1 件ずつ読み、全部をメモリに載せない（review/code.md R46）。 */
    private fun countBacklog(): DestinationBacklog {
        fun parse(text: String): Instant? = runCatching { Instant.parse(text) }.getOrNull()
        val originals = originalPipeline.originals.all()
        val parts = listOf(
            outbox.span { parse(it.eventTime) },
            heartbeatOutbox.span { parse(it.emittedAt) },
            dropsOutbox.span { parse(it.createdAt) },
            originalPipeline.missingOutbox.span { parse(it.noticedAt) },
            DestinationBacklog(
                originals.size,
                originals.minOfOrNull { Instant.ofEpochMilli(it.queuedAt) },
                originals.maxOfOrNull { Instant.ofEpochMilli(it.queuedAt) },
            ),
        )
        val count = parts.sumOf { it.count }
        return if (count == 0) {
            DestinationBacklog.EMPTY
        } else {
            DestinationBacklog(
                count,
                parts.mapNotNull { it.oldest }.minOrNull(),
                parts.mapNotNull { it.newest }.maxOrNull(),
            )
        }
    }

    /**
     * 端末の時計の変更を受ける（ST05 / design D3）。受けたら、変更より前の応答の日付を捨ててから測る。
     * タイムゾーンの変更では測らない（壁時計のエポックからのミリ秒は変わらない）。
     */
    private fun watchTimeChange() {
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                responseDates.clockChanged()
                runPauseChange(::applyPauses)
                clockScheduler?.timeChanged()
            }
        }
        val filter = IntentFilter(Intent.ACTION_TIME_CHANGED)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            registerReceiver(receiver, filter)
        }
        timeReceiver = receiver
    }

    /** 1 回測り、1 時間と測り直しの刻みを立てる（ST05 / design D3 / D4）。測定記録は記録の未送信に積む。 */
    private fun startClockSkew() {
        if (clockScheduler != null) return
        val measurer = ClockSkewMeasurer(
            references = ClockReferences(newSystemTimeSources(), responseDates),
            clock = newDeviceClock(),
            deviceId = deviceId,
            userId = Config.userId,
            zone = ZoneId.systemDefault(),
            newId = { UUID.randomUUID().toString() },
        )
        clockScheduler = ClockSkewScheduler(
            measure = measurer::measure,
            emit = { outbox.add(it) },
            ticks = newClockScheduler(),
            log = { Log.i(TAG, it) },
            onCrash = {
                // 測定のログは測定記録の論理ソースで出す（review R7）
                Log.w(TAG, Telemetry.line("clock_skew_crashed", source = CLOCK_LOGICAL_SOURCE, error = it.javaClass.simpleName))
            },
        ).also { it.start() }
    }

    /**
     * 位置の数え。**契機を配るのは取得元（Play Services）**なので、成功を数えるのは
     * その callback の側になる（`onFix`）。`sources` が組み上がる前に呼ばれても落とさない。
     */
    private val locationCounters: AttemptCounters?
        get() = if (::sources.isInitialized) {
            sources.firstOrNull { it.cadence == SourceCadence.LOCATION }?.counters
        } else {
            null
        }

    /**
     * 収集する 3 本を組み立てる（design D5 / 本人の決定 C11）。
     *
     * **記録の置き場は 3 本とも同じ**（C11）—— 保持の上限は全ソースを通して古い順にかかる。
     * 窓・取り込み済みの粒度・積んだ原文の指紋の置き場は**ソースごとに別ファイル**で、
     * どれもソースの中にある（親はその中身を知らない）。
     */
    private fun buildSources(): List<Running> {
        val logI: (String) -> Unit = { Log.i(TAG, it) }
        val logW: (String) -> Unit = { Log.w(TAG, it) }
        // 地域は**契機ごとに読む**（design D7（仮））—— 引っ越しても次の記録から追う
        val zone = { ZoneId.systemDefault() }
        val newId = { UUID.randomUUID().toString() }
        val user = { Config.userId }
        // 表示名は 2 本のアプリ利用で**同じものを使い回す**（端末への問い合わせを重ねない）
        val labels = newAppLabels()
        val usage = newUsageSource()
        val built = listOf(
            // 起動した時にもう止めていても、境目での知らせと取り直しは [applyPauses] がする
            LocationSourceAdapter(newFixSource(), callback),
            AppUsageSourceAdapter(
                source = usage,
                outbox = outbox,
                windowStore = UsageWindowStore(
                    usageWindowFile(filesDir, APP_USAGE_LOGICAL_SOURCE),
                    APP_USAGE_LOGICAL_SOURCE,
                    logW,
                ),
                labels = labels,
                userId = user,
                deviceId = deviceId,
                zone = zone,
                age = ageClock::now,
                discardedMs = ageClock::discardedMs,
                newId = newId,
                capabilityOf = ::usageAccessCapability,
                log = logI,
                pauses = pauses,
            ),
            AppUsageRollupSourceAdapter(
                source = usage,
                outbox = outbox,
                progressStore = UsageRollupProgressStore(
                    usageRollupProgressFile(filesDir, APP_USAGE_ROLLUP_LOGICAL_SOURCE),
                    APP_USAGE_ROLLUP_LOGICAL_SOURCE,
                    logW,
                ),
                seenStore = UsageRollupSeenStore(
                    usageRollupSeenFile(filesDir, APP_USAGE_ROLLUP_LOGICAL_SOURCE),
                    APP_USAGE_ROLLUP_LOGICAL_SOURCE,
                    logW,
                ),
                labels = labels,
                userId = user,
                deviceId = deviceId,
                zone = zone,
                newId = newId,
                capabilityOf = ::usageAccessCapability,
                log = logI,
                pauses = pauses,
            ),
        )
        val running = built.map { source ->
            // **刻みはソースが名乗る名前から引く**（親がリテラルで持たない）。
            // `SourceCadence` の `init` が「生存信号の区間 ≥ 取得契機の間隔」を守っている
            val cadence = SourceCadence.entries.first { it.logicalSource == source.logicalSource }
            Running(cadence = cadence, source = source, counters = newCounters(cadence))
        }
        return running + buildMediaSources(zone, newId, user, logW)
    }

    /**
     * 数え。**満点の刻みはそのソースの取得間隔**（design D5 / 独立レビュー R10）。
     * **置き場もソースごと**（2 本目が同じ名前を開くと互いに潰し合う）。
     */
    private fun newCounters(cadence: SourceCadence) = AttemptCounters(
        now = { Instant.now() },
        intervalMs = cadence.intervalMs,
        store = newCounterStore(cadence.logicalSource),
        stoppedMs = { from, to -> stoppedMs(cadence.logicalSource, from, to) },
    )

    /** [from]〜[to] のうち、本人がそのソースを止めていた長さ（ミリ秒） */
    private fun stoppedMs(logicalSource: String, from: Instant, to: Instant): Long {
        val kind = PauseKind.ofSource(logicalSource) ?: return 0
        val (begin, end) = from.toMicros() to to.toMicros()
        return pauses.spans(kind).sumOf { maxOf(0L, minOf(it.endUs, end) - maxOf(it.startUs, begin)) } / US_PER_MS
    }

    /**
     * メディアの 4 本（design D1 / D22）。読み手は 1 本で、1 回の契機を 4 つのソースのそれぞれに 1 試行と数える。
     * 取得の契機は読み手が自分で配る（親の `collect()` は何も積まない）。
     */
    private fun buildMediaSources(
        zone: () -> ZoneId,
        newId: () -> String,
        user: () -> String,
        logW: (String) -> Unit,
    ): List<Running> {
        val channels = MEDIA_CADENCES.map { MediaChannel(it, newCounters(it)) }
        val listing = newMediaListing()
        val notifier = MediaNotifier(this, logW)
        mediaCapture = MediaCapture(
            channels = channels,
            permissions = ::readMediaPermissions,
            notice = notifier::update,
            listing = listing,
            driver = { onOutcome ->
                val scanner = MediaScanner(
                    listing = listing,
                    files = newMediaFiles(),
                    outbox = outbox,
                    store = mediaStore,
                    env = MediaScanEnvironment(
                        access = { readMediaPermissions().forScanner() },
                        now = { Instant.now() },
                        zone = zone,
                        userId = user,
                        deviceId = deviceId,
                        newId = newId,
                    ),
                    log = { Log.i(TAG, it) },
                    missing = originalPipeline.reporter,
                    // 上限を超える動画を送り待ちに積んだら、通信せずに手元の件数で通知を決める（D16）
                    onLargeVideoQueued = storagePoller::pollLocal,
                    pauses = pauses,
                    askPauses = { pauseSync.refresh() },
                )
                MediaScanDriver(scanner, newMediaTimer(), onOutcome = onOutcome)
            },
            log = logW,
        )
        return channels.map { channel ->
            Running(
                cadence = channel.cadence,
                source = MediaSourceAdapter(channel.cadence, mediaCapture::capability),
                counters = channel.counters,
                stages = channel.stages,
            )
        }
    }

    /** 写真・動画の台帳と原本の送り手の足場（未送信の置き場とは別。design D8）。 */
    private fun openMediaStores(logW: (String) -> Unit, logI: (String) -> Unit) {
        mediaStore = MediaLedgerStore(File(filesDir, MEDIA_LEDGER_DIR), logW)
        originalPipeline = OriginalPipeline(
            mediaStore.originals,
            segmentOutbox("media-missing", MediaMissingReport.serializer(), BuildConfig.COMPONENT_VERSION),
            { Config.userId },
            deviceId,
            logI,
        )
    }

    /**
     * 置き場を開く（ST04）。**上限・報告・知らせは記録の置き場の上に載る。**
     * ST01 / ST02 の 1 本の JSONL が残っていれば、ここで区切りへ取り込む（design D1 / D6）。
     */
    private fun openStores() {
        val logW: (String) -> Unit = { Log.w(TAG, it) }
        val logI: (String) -> Unit = { Log.i(TAG, it) }
        outboxDir().mkdirs()
        ageClock = AgeClock(newDeviceClock(), store("age-clock.txt"), logW)
        dropsOutbox = segmentOutbox("drops", DropReport.serializer())
        ledger = DropLedger(
            store("drops-open.json"), dropsOutbox, { Config.userId }, deviceId,
            now = { Instant.now() }, newId = { UUID.randomUUID().toString() }, log = logI,
            // 下書きのファイルごと読めなくなったときだけ使う名前（**焼き込まない**。tasks 5.1）
            unattributedSource = UNATTRIBUTED_SOURCE,
            version = BuildConfig.COMPONENT_VERSION,
        )
        // **前のプロセスで書けないまま失われた記録**（固定長の数えが 0 でない。design D5）。
        // **ソースごとに 1 本**（tasks 5.1）—— ST06 より前の 1 本は位置の名前へ移る
        writeFailed = SourceCadence.entries.associate { cadence ->
            cadence.logicalSource to WriteFailedLedger(
                migrateLegacyWriteFailed(outboxDir(), cadence.logicalSource), logW,
            )
        }
        for ((source, counter) in writeFailed) {
            val (slots, overflow) = counter.peek()
            // **報告を保存できてから数えを 0 に戻す**（review R15）。先に戻すと、空きが尽きたまま立て直したときに痕跡が消える
            if ((slots.isNotEmpty() || overflow > 0) && ledger.writeFailed(source, slots, overflow)) {
                counter.clear()
            }
        }

        outbox = newOutbox()
        heartbeatOutbox = segmentOutbox("heartbeats", HeartbeatRequest.serializer())
        // 読めない行は退避先に書かれ、見回りが退避先の行数から報告に数える。ST01 が脇へ退けたファイルだけはここで数える。
        // **ここだけは位置と名乗ってよい**（tasks 5.1 / R10）—— 取り込む `outbox.jsonl` /
        // `heartbeat.jsonl` は ST01 / ST02 の版が書いたもので、**位置しか無かった時代のファイル**。
        // 2 本目が積まれるのは区切りの置き場（`outbox/records`）のほうで、そちらは `reportUnreadable` が
        // 行ごとに名前を読む
        val recordSalvaged: (Int) -> Boolean = { ledger.unreadable(SourceCadence.LOCATION.logicalSource, it) }
        migrateLegacyOutbox(
            File(filesDir, "outbox.jsonl"),
            outbox,
            IngestRequest.serializer(),
            store(UNREADABLE),
            store("salvaged"),
            recordSalvaged,
            ageClock.now(),
            logW,
        )
        migrateLegacyOutbox(
            File(filesDir, "heartbeat.jsonl"),
            heartbeatOutbox,
            HeartbeatRequest.serializer(),
            store(UNREADABLE),
            store("salvaged"),
            recordSalvaged,
            ageClock.now(),
            logW,
        )

        openMediaStores(logW, logI)
        val storage = newStorageSpace()
        // 送れない記録の台帳（CH34 / D10）。空きの見回りより先に開く（常駐の通知と届いていない知らせが数える）
        tooLargeLedger = TooLargeLedger(store("too-large-held.json")) { Log.w(TAG, it) }
        spaceNotifier = SpaceNotifier(
            this,
            outbox,
            storage,
            SpaceNoticeFiles(store("space-near-notified"), store("space-dropped-state")),
            log = logI,
        )
        undeliveredNotifier = UndeliveredNotifier(
            this,
            UndeliveredSources(
                outbox,
                ageClock::now,
                deliveryMark,
                rejected = { rejectedCount(it) },
                // 送れない記録は届かない理由にしない（review/code.md R11）
                held = tooLargeLedger::ids,
            ),
            store("undelivered-on"),
            causes = NamedCauses(
                // 再起動の後は理由がメモリに無い（decided が偽）。確かめるまでは画面の行と同じ写しに頼る
                contractWaiting = { if (contractGate.decided) contractGate.reasons.waiting else contractStore.notice != null },
                refused = setupNotifier::authRefused,
                neverResponded = setupNotifier::neverResponded,
                // 系統の違いは確かめの答えから写しに残る（再起動をまたぐ）。review/code.md R23。
                // 系統の違いの知らせは起動してから読める答えを得た後（decided）にしか出ないので、抑えるのもその間だけ。
                // 写しだけで抑えると、送り先に届かないまま立て直されたとき両方とも黙る（review/code.md R30）
                channelMismatch = { contractGate.decided && contractStore.channelMismatch },
            ),
            log = logI,
        )
        retention = Retention(
            outbox, ledger, storage, log = logI, onDropped = ::onRecordsDropped, onDroppedCount = spaceNotifier::dropped,
        )
        notifier = RetentionNotifier(
            outbox, ageClock::now, newRetentionAlerts(), baseText = ongoingText(), held = tooLargeLedger::ids,
        )
        migrateFromRetentionNotice(logI)
    }

    /**
     * 前の版の「上限が近い」知らせを片付け、新しい通知チャネルを作る（CH33 D6（仮）・D13）。
     * 83 日の知らせを出したことを記録したファイルと、前の `retention` の通知チャネルを消す。
     */
    private fun migrateFromRetentionNotice(log: (String) -> Unit) {
        runCatching {
            store("retention-alerted").delete()
            val manager = getSystemService(NotificationManager::class.java)
            manager.deleteNotificationChannel(PREVIOUS_VERSION_CHANNEL)
            manager.createNotificationChannel(
                NotificationChannel(
                    UndeliveredNotifier.CHANNEL,
                    UndeliveredNotifier.CHANNEL_NAME,
                    NotificationManager.IMPORTANCE_DEFAULT,
                ),
            )
        }.onFailure { log(
            Telemetry.line("retention_migration_failed", source = null, error = it.javaClass.simpleName)
        ) }
    }

    /** 空きが足りずに捨てた記録の宛先（ST09 の原本の送り待ち）。 */
    private fun onRecordsDropped(dropped: List<IngestRequest>) {
        // 送らない印の付いた行が空きの不足で捨てられたら印と台帳から外す（CH34 / D9・D10）。
        // 送り手がまだ無い起動の見回りでも台帳は外す
        val ids = dropped.map { it.id }
        tooLargeLedger.release(ids)
        // 「受け取らない記録」の件数からも外す（もう端末に無い。review/code.md R10）
        recordsSender?.forgetDropped(ids)
        originalPipeline.link.dropped(dropped)
        // 健康データの権限の記録を捨てたら最後の状態を忘れ、次に観たとき作り直す（review/code.md R19 / design D15（仮））
        if (dropped.any { it.logicalSource == HEALTH_LOGICAL_SOURCE }) healthStore.forget()
    }

    /** 原本の送りを走らせる。糸の中の例外はプロセスを落とすので、種別だけ残して次の契機へ回す（design D26） */
    private fun runUploader(uploader: OriginalUploader, answer: ContractAnswer?) {
        runCatching { uploader.run(answer) }.onFailure {
            Log.i(TAG, Telemetry.line("original_upload_crashed", source = null, error = it.javaClass.simpleName))
        }
    }

    /**
     * 保持の上限の見回りと、知らせの更新（ST04 / design D2 / D3 / D11）。
     * **積む契機（60 秒）と送信の契機に相乗りする**。積む契機からは 1 分に 1 度まで。
     */
    private fun maintain(force: Boolean) {
        if (!::notifier.isInitialized) return
        synchronized(maintenanceLock) {
            val now = SystemClock.elapsedRealtime()
            val last = lastMaintenanceMs
            if (!force && last != Long.MIN_VALUE && now - last < MAINTENANCE_MIN_GAP_MS) return
            lastMaintenanceMs = now
            runCatching { reportUnreadable() }.onFailure {
                Log.w(TAG, Telemetry.line("unreadable_report_crashed", source = null, error = it.javaClass.simpleName))
            }
            runCatching { retention.enforce() }.onFailure {
                Log.w(TAG, Telemetry.line("retention_crashed", source = null, error = it.javaClass.simpleName))
            }
            runCatching { notifier.update() }.onFailure {
                Log.w(TAG, Telemetry.line("notifier_crashed", source = null, error = it.javaClass.simpleName))
            }
            runCatching { spaceNotifier.update() }.onFailure {
                Log.w(TAG, Telemetry.line("space_notifier_crashed", source = null, error = it.javaClass.simpleName))
            }
            runCatching { undeliveredNotifier.update() }.onFailure {
                Log.w(
                    TAG,
                    Telemetry.line("undelivered_notifier_crashed", source = null, error = it.javaClass.simpleName)
                )
            }
            // 未設定の知らせは 24 時間ごと。積む契機（60 秒）に相乗りして見る（review/code.md R7）
            runCatching { refreshSetupNotice() }.onFailure {
                Log.w(TAG, Telemetry.line("setup_notice_crashed", source = null, error = it.javaClass.simpleName))
            }
        }
    }

    /**
     * 読めない行の件数を報告に足す（design D6）。**数えは退避先の行数から取る**（review R21）——
     * 件数をメモリにだけ持つと、見回りの前に立て直されたとき、行は退避先にあるのに報告が作られない。
     * 報告に足せた行数を小さなファイルに書き、次はその先だけを数える。
     */
    private fun reportUnreadable() {
        val aside = store(UNREADABLE)
        if (!aside.exists()) return
        val mark = store("unreadable-reported.txt")
        val reported = runCatching { mark.readText().trim().toLong() }.getOrDefault(0L)
        // **行ごとにソースの名前を読む**（tasks 5.1 / R10）—— 2 本目を同じ置き場に載せた後は、
        // 全部を位置の破棄として報告すると扉 #14 の証拠がソースごとに誤る。
        // **数えるのは改行で閉じた行だけ**（書きかけの最後の 1 行を数えると、続きが書かれたとき二重になる）
        val fresh = HashMap<String, Int>()
        var total = 0L
        var unattributed = 0
        aside.inputStream().buffered().reader(Charsets.UTF_8).use { input ->
            val head = StringBuilder()
            var c = input.read()
            while (c != -1) {
                if (c == '\n'.code) {
                    total++
                    if (total > reported) {
                        val read = sourceOfUnreadableLine(head.toString())
                        if (read == null) unattributed++
                        val source = read ?: UNATTRIBUTED_SOURCE
                        fresh[source] = (fresh[source] ?: 0) + 1
                    }
                    head.setLength(0)
                } else if (head.length < UNREADABLE_SNIFF) {
                    // 名前は行の頭のほうにある（`logical_source` は 3 番目の欄）。
                    // **壊れた行を丸ごとメモリに載せない**
                    head.append(c.toChar())
                }
                c = input.read()
            }
        }
        if (fresh.isEmpty()) return
        if (unattributed > 0) {
            // **名前を読めなかった行の数**（[UNATTRIBUTED_SOURCE] を名乗らせた分）。件数だけを出す
            Log.w(TAG, Telemetry.line("unreadable_source_unknown", source = null, count = unattributed))
        }
        // **1 度の保存で全部入れる。** ソースごとに分けて呼ぶと、途中で保存に失敗したとき
        // 済んだ分が印に残らず、次の見回りで**二重に数えられる**
        if (ledger.unreadable(fresh)) {
            runCatching { mark.writeText(total.toString()) }.onFailure {
                Log.w(TAG, Telemetry.line("unreadable_mark_failed", source = null, error = it.javaClass.simpleName))
            }
        }
    }

    /**
     * そのソースの「書けなかった記録」の数え。知らない名前なら null（**黙って他のソースに混ぜない**）。
     *
     * 失うのは固定長の数えの 1 件だけで、**その記録そのものの破棄は `lost` の側が
     * `item.logicalSource` で報告する**（`newOutbox`）。
     */
    private fun writeFailedFor(logicalSource: String): WriteFailedLedger? {
        val counter = writeFailed[logicalSource]
        if (counter == null) {
            Log.w(TAG, Telemetry.line("write_failed_unknown_source", source = logicalSource))
        }
        return counter
    }

    private fun eventInstant(item: IngestRequest): Instant? = try {
        Instant.parse(item.eventTime)
    } catch (e: DateTimeParseException) {
        null
    }

    /**
     * 前景サービスの種別（design D5 のリスク / tasks 1.4）。
     *
     * **`location` は位置の権限がある間だけ要求する。** targetSdk 34 以降、権限を持たないまま
     * その種別で `startForeground` を呼ぶと `SecurityException` で立てられず、
     * **2 本目のソース（アプリ利用）まで道連れに止まる** —— 本人の決定 Q7
     * 「欠けたソースだけを止め、他は取り続ける」が壊れる。
     *
     * **権限があるときは `location` 1 本のまま**にする（振る舞いを変えない）。
     *
     * 位置が無い間の種別は **`specialUse`**（tasks 5.1 / design D5 のリスクの落とし所）。
     * `dataSync` は Android 15 以降**24 時間のうち 6 時間で打ち切られる**ので、
     * 位置を拒んだままの端末（＝アプリ利用だけを取る端末）では**毎日 18 時間
     * 収集が止まる**ことになり、本人の決定 Q7「欠けたソースだけ止め、他は取り続ける」を
     * 半分しか守れない。`specialUse` にその上限は無い。
     * 打ち切られた場合の備えは [onTimeout]（畳んで落ちない）。
     */
    private fun foregroundServiceType(): Int = foregroundServiceTypeFor(
        replacedStart,
        foregroundPromoted,
        checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED,
        checkSelfPermission(Manifest.permission.ACCESS_BACKGROUND_LOCATION) == PackageManager.PERMISSION_GRANTED,
    )

    /** ログに出す種別の名前。**値そのものは出さない**（数でも私的でもないが、読めない）。 */
    private fun foregroundServiceTypeKind(type: Int): String = when (type) {
        ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION -> FOREGROUND_LOCATION
        ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE -> FOREGROUND_SPECIAL_USE
        else -> FOREGROUND_OTHER
    }

    /**
     * 収集を始める。**取得条件を見ずに始める**（design D5 / 本人の決定 Q7 / spec
     * 「収集の開始を、ソースの取得条件が満たされているかに依らず行う」）。
     *
     * ST06 より前はここで位置の権限を見て `stopSelf()` していた —— **止まっている間は
     * 生存信号も出ない**ので、受け手の画面には③「動いていたが取れない状態」ではなく
     * ⑥「途絶」が出て、アプリ利用はその間 1 件も取れなかった（10 日を越えれば二度と取れない）。
     */
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val openedFromForeground = intent?.getBooleanExtra(MainActivity.EXTRA_STARTED_FROM_FOREGROUND, false) == true
        val startedWithoutLocation =
            replacedStart && foregroundServiceType() == ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
        val fineGranted =
            checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
        if (openedFromForeground && startedWithoutLocation && fineGranted) {
            foregroundPromoted = true
            startForeground(NOTIFICATION_ID, notification(ongoingText()), ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION)
            Log.i(TAG, Telemetry.line(FOREGROUND_LOCATION, source = null))
            getSystemService(NotificationManager::class.java).cancel(UPDATE_WAITING_NOTIFICATION_ID)
        }
        if (intent?.action == ACTION_SETUP_CHANGED) {
            flusher?.cancel()
            flusher = null
            // 設定画面がサービスを再起動せずに保存した場合も、保存後の URL と
            // その時点の未送信を同じ門で直ちに突き合わせる。
            reconcileDestination()
        }
        // **主糸では回さない**（[runCollection]）—— `onStartCommand` は主糸で呼ばれる。
        // 画面が預けた健康データの権限の記録（ディスクへの追記）も、初回の集計の取り込み
        // （4 粒度ぶんの問い合わせと数千件の追記）も同じ糸に載せる。預けた分は取得より先に積む（review/code.md R6）
        // 積むところが投げても糸の外へ抜かず、種別だけ残す（review/code.md R23）
        runCollection {
            HealthRecordHandoff.drainInto(outbox, ::logHealthCrashed)
            runCatching { updateChecker.check() }.onFailure {
                Log.w(TAG, Telemetry.line("update_check_failed", source = null, error = it.javaClass.simpleName))
            }
        }
        // **1 本ずつ独立に。** 取得条件が欠けたソースは `collect()` を呼ばず、生存信号だけを出す。
        for (running in sources) runCollection { collect(running) }
        runPauseChange(::applyPauses)
        // 起動した時と、押した時にすぐ聞く・送る（以後は送る契機ごと）
        runPauseSync(pauseSync::sync)
        startFlushing()
        refreshSetupNotice()
        startBeating()
        startTicking()
        startClockSkew()
        startMediaCapture()
        runCollection { refreshHealthAvailability() }
        FeelingReminderWiring.ensureScheduled(applicationContext)
        // 落とされても OS に立て直させる。1 年間途切れないことが成功条件 1
        return START_STICKY
    }

    /**
     * そのソースの取得契機を 1 回回す。**取得条件が欠けていれば `collect()` を呼ばない**
     * （design D5）。呼ばなくても生存信号は出続けるので、区間は③として残る。
     *
     * **1 本が投げても他を止めない**（本人の決定 Q7）。落ちると次の起動まで収集が止まり、
     * `START_STICKY` と合わさってクラッシュループになる。
     */
    private fun collect(running: Running) {
        // さかのぼって読む種類は、読む前に止める時間を聞く（位置はその場の 1 点だけなので、残してある答えで足りる）
        if (PauseKind.ofSource(running.cadence.logicalSource) == PauseKind.APP_USAGE) pauseSync.refresh()
        // 止める（登録を外す）のと始めるのを、別の糸で入れ違えない
        synchronized(running) {
            val since = PauseKind.ofSource(running.cadence.logicalSource)?.let(pauses::pausedSince)
            if (since != null) rest(running, since) else read(running)
        }
    }

    private fun isStopped(running: Running): Boolean =
        PauseKind.ofSource(running.cadence.logicalSource)?.let(pauses::isPaused) == true

    /** 本人が止めている。**読み取りを休み、試行にも数えない**（issue #612）。生存信号は別の刻みで出続ける。 */
    private fun rest(running: Running, since: Instant) {
        running.source.stop()
        running.selfDriven = false
        // 止め始めより前の取り残しだけは読み切る（再開してからでは、取得元が消していることがある）
        if (!capabilityOf(running).capturable) return
        runCatching { running.source.finishBefore(since, Instant.now()) }.onFailure {
            val error = it.javaClass.simpleName
            Log.w(TAG, Telemetry.line("collect_crashed", source = running.source.logicalSource, error = error))
        }
    }

    private fun read(running: Running) {
        val source = running.source
        val capability = capabilityOf(running)
        if (!capability.capturable) {
            // **何が満たされていないかはログにも残す**（出すのは種別だけ。製造準備 A-2）。
            // **同じ理由が続くあいだは 1 度だけ**（[UnavailableLogGate]）。
            // collectorThread と ticker が重なっても比較から状態更新までを原子的に扱う。
            val reason = capability.blockers.joinToString("+")
            running.unavailableLog.unavailable(reason) {
                Log.i(TAG, Telemetry.line("source_unavailable", source = source.logicalSource, error = reason))
            }
            return
        }
        // 取れる状態に戻った。次に取れなくなったらまた 1 行出す
        running.unavailableLog.available()
        val now = Instant.now()
        // **窓の長さはそのソースの取得間隔**（位置は FR-1 の 60 秒）。ソースが自分で名乗る
        val window = CollectionWindow(now.minusMillis(source.intervalMs), now)
        val result = runCatching { source.collect(window) }.getOrElse { e ->
            // 権限が無い（`SecurityException`）か、取得元が投げた。**落とさずに何もしない**（tasks 6.2）
            val kind = if (e is SecurityException) "no_permission" else "collect_crashed"
            Log.w(TAG, Telemetry.line(kind, source = source.logicalSource, error = e.javaClass.simpleName))
            return
        }
        when (result) {
            // **取得できた回数を数える。0 件でも成功**（本人の決定 C7）——
            // 「置き場に書けた件数」ではない。書けなかった分は破棄の報告が持つ
            is CollectionResult.Collected -> running.counters.recordSuccess()
            // **読めなかったは成功に数えない**（0 件と取り違えると、その期間は取り直されない）
            is CollectionResult.Unavailable ->
                Log.w(TAG, Telemetry.line("collect_unavailable", source = source.logicalSource, error = result.reason))
            // 契機は取得元が配る（位置）。数えはその callback（`onFix`）が進める
            CollectionResult.Streaming -> running.selfDriven = true
        }
    }

    /**
     * いま取得できる状態か。**読めなければ「取れない」に倒す**（`androidCapability` の R31 と同じ規律）——
     * 貫通させると起動時の生存信号がプロセスごと落とし、`START_STICKY` でクラッシュループになる。
     */
    private fun capabilityOf(running: Running): Capability =
        runCatching { readCapability(running.source) }.getOrElse { e ->
            Log.w(
                TAG,
                Telemetry.line(
                    "capability_unreadable",
                    source = running.source.logicalSource,
                    error = e.javaClass.simpleName,
                ),
            )
            // 理由の無い「取れない」は組み立てられない（`Capability` の `require`）。
            // 読めなかったのは端末の口なので、権限の側に寄せる（アプリ利用に `sensor` は無い。C9）
            Capability(capturable = false, blockers = listOf(Capability.PERMISSION))
        }

    /**
     * ソースごとの取得の刻みを張る（design D5）。
     *
     * **取得条件を見ずに張る** —— 張らないと、後から許可した本人の端末が
     * 次の取得契機で戻ってこられない（spec「後から許可すると次の契機から集まる」）。
     */
    private fun startTicking() {
        for (running in sources) {
            if (running.ticker != null) continue
            running.ticker = newSourceScheduler(running.cadence.logicalSource).also { scheduler ->
                scheduler.every(running.cadence.intervalMs) {
                    // **契機を自分で配るソース（位置）には何もしない** ——
                    // 登録を張り直すのは `onStartCommand` の役目（ST06 より前からの復旧の経路）
                    // 止める時刻が来ていれば、位置の登録もここで外す（知らせが届かなかった時の備え）
                    if (!running.selfDriven || isStopped(running)) collect(running)
                }
            }
        }
    }

    /**
     * 写真と動画の読み手を始める。**取得条件を見ずに始める** —— 読む前に権限を見るのは読み手の門（Q15）で、
     * 後から許可されたら次の契機で戻る。**落ちても他を止めない**（本人の決定 Q7）。
     */
    private fun startMediaCapture() {
        if (!::mediaCapture.isInitialized) return
        runCatching { mediaCapture.start() }.onFailure {
            Log.w(TAG, Telemetry.line("media_start_crashed", source = null, error = it.javaClass.simpleName))
        }
    }

    /** 5 分ごとにその時点の未送信をまとめて送る（design D9）。 */
    private fun startFlushing() {
        if (flusher != null) return
        if (!Config.isComplete) {
            // 設定が無いなら送らない。**取得は続ける** —— 記録は未送信に積まれ、後から送れる
            Log.w(TAG, Telemetry.line("not_configured", source = null))
            return
        }
        // **記録は恒久的に断られたら捨てる**（ST03 / FR-10 の改訂。深掘り Q4 / Q5）——
        // 残すと 5 分ごとに送られ続け、200 件たまると新しい記録が送られなくなる。
        val sender = Sender(
            outbox,
            newTransport("/ingest"),
            IngestRequest.serializer(),
            dropPermanentlyRejected = true,
            responseDates = responseDates,
            heldLedger = tooLargeLedger,
            heldSources = pauses::heldSources,
            onOutcome = setupNotifier::observe,
        ) { Log.i(TAG, it) }.also {
            // 受理された画像の原本は送ってよくなり、断られた記録の原本は欠けになる（design D8）
            it.listener = PausedRecordLink(originalPipeline.link, pauses)
        }.also { recordsSender = it }
        rejectedCountOf = { olderThanMs -> sender.rejectedCount(ageClock.now(), olderThanMs) }
        // **生存信号も同じ契機で送る**（specs「記録と同じ未送信の仕組みに乗せて再送する」）。
        // 別の刻みを立てると、送信の契機が 2 つになって電池と網の使い方が読めなくなる。
        val beatSender = Sender(
            heartbeatOutbox,
            newTransport("/heartbeat"),
            HeartbeatRequest.serializer(),
            // 応答の `Date` は `/ingest` `/heartbeat` `/drops` のどれでも同じ置き場へ（design D2。review R2）
            responseDates = responseDates,
            onOutcome = setupNotifier::observe,
        ) { Log.i(TAG, it) }
        // **破棄の報告は断られても取り除かない**（ST04 / C2 / design D13）—— 扉 #14 の唯一の証拠
        val dropSender = Sender(
            dropsOutbox,
            newTransport("/drops"),
            DropReport.serializer(),
            dropPermanentlyRejected = false,
            responseDates = responseDates,
            onOutcome = setupNotifier::observe,
        ) { Log.i(TAG, it) }
        val missingSender = originalPipeline.missingSender(
            newTransport("/media/missing"),
            responseDates,
            { Log.i(TAG, it) },
            setupNotifier::observe,
        )
        // 送れない大きい動画の欠けの報告が受け取られた回の直後に、件数を 1 回読む（design D16）
        missingSender.listener = TooLargeVideoReportListener { reports ->
            storagePoller.reportAccepted(reports.size) { localUnsavedVideos.markCounted(reports.map { it.id }) }
        }
        val originalEnv = OriginalEnvironment(
            access = { readMediaPermissions().forScanner() },
            unmetered = ::readUnmetered,
            now = { Instant.now() },
            videosAccepted = newVideoProbe(),
            unsentMediaHashes = { unsentMediaHashes(outbox) },
        ).also { originalEnvironmentForTest = it }
        val uploader = originalPipeline.uploader(
            newOriginalSource(),
            newOriginalTransport(),
            originalEnv,
            log = { Log.i(TAG, it) },
            canSend = { destinationGate.maySend },
            onOutcome = setupNotifier::observe,
        )
        val contractGet = newContractGet()
        val drainer = Drainer(
            records = sender,
            recordsOutbox = outbox,
            beats = beatSender,
            drops = dropSender,
            ledger = ledger,
            missing = missingSender,
            contract = ContractGuard({
                contractGet().also {
                    setupNotifier.observe(it)
                    setupNotifier.update()
                }
            }, contractGate),
            onContract = {
                    reasons ->
                // 台帳の記録は日数に数えない（CH34 R7）。渡し忘れは `Ch34LocationServiceTest` が落とす（R11）
                contractNotifier.update(reasons, oldestUnsentDays(outbox, ageClock::now, tooLargeLedger.ids()))
                setupNotifier.update()
            },
            onChannelMismatch = { mismatch -> channelNotifier.update(mismatch) },
            originalsAhead = uploader::hasVersionAbove,
            afterRecords = { answer ->
                if (!uploader.busy) {
                    originalThread.execute {
                        runUploader(uploader, answer)
                        if (uploader.lastContract.refused) contractGate.noteOriginalsRefused()
                    }
                }
            },
            maintenance = { maintain(force = true) },
            onDelivered = { deliveryMark.record(ageClock.now()) },
            beforeRecords = pauseSync::sync,
            log = { Log.i(TAG, it) },
            destination = destinationGate,
            onDestination = { showDestinationNotice(it) },
        )
        // **design D9 が決めた 5 分。** 本人が決めた値なので、ここをリテラルに書き換えない。
        // 溜まっている間だけ、1 回の契機の中で続けて送る（ST04 / 深掘り Q6 / design D12）。
        // 例外の握りつぶしは `Drainer` と `ExecutorFlushScheduler` が構造で持つ（design D26）
        flusher = newScheduler().also { scheduler ->
            scheduler.every(SEND_INTERVAL_MS) { drainer.tick() }
        }
    }

    /**
     * 想定間隔ごとに生存信号を積む（FR-78 / specs/device-collection）。
     *
     * **記録の生成に相乗りさせない**（tasks 7.4）—— 記録が 1 件も生成されない期間に
     * 稼働を残すことが FR-78 の目的そのもの。取得の契機から呼ぶと意味が消える。
     *
     * **起動のたびに 1 件積む。** 6 時間の刻みだけに任せると、OS が 5 時間ごとに
     * 立て直す端末では**生存信号が 1 件も出ない**まま「途絶」に見える。
     */
    private fun startBeating() {
        // **ソースごとに 1 本**（design D5 / tasks 5.1）。取得できないソースも出し続ける ——
        // 出さないと、受け手には③「取れない状態」ではなく⑥「途絶」が出る
        for (running in sources) {
            if (running.beater != null) continue
            val emitter = HeartbeatEmitter(
                outbox = heartbeatOutbox,
                counters = running.counters,
                userId = Config.userId,
                deviceId = deviceId,
                logicalSource = running.cadence.logicalSource,
                capability = { capabilityOf(running) },
                now = { Instant.now() },
                newId = { UUID.randomUUID().toString() },
                log = { Log.i(TAG, it) },
                // 位置だけ。稼働状況の知らせのために S-01 が原文を読む（判定には使わない。design D12）
                extraFields = unusedAppRestrictionsFields(running.cadence) {
                    readUnusedAppRestrictions()
                },
                // 接続の有無はメディアだけ別の欄に載せる（D7）。取得可否には含めない
                network = running.stages?.let { { hasNetwork(this) } },
                onStored = { running.stages?.reset() },
                version = BuildConfig.COMPONENT_VERSION,
                unsent = UnsentSource(outbox, tooLargeLedger::ids, ageClock::now),
            )
            // **起動時の 1 発も守る**（review/code.md の R36 / I7）。
            // `readCapability()`（端末を読む）も `outbox.add()`（filesDir への追記）も投げうる。
            // ここが裸だと `onStartCommand` を貫通してプロセスごと落ち、
            // START_STICKY と合わさってクラッシュループになる ——
            // このファイル自身が権限拒否のところで立てた規律（**落とさずに何もしない**）と食い違う。
            // 途切れの問い合わせは**位置のスケジューラにだけ**足す（ソースごとに呼ぶと 1 契機で複数回出る。ST14 / D12）
            val isLocation = running.cadence == SourceCadence.LOCATION
            // 未送信の要約は記録の置き場を全部読み、その間置き場の錠を持つ。**主糸で回さない**（review R: ANR）
            runStartupBeat {
                runCatching { emitter.emit() }.onFailure {
                    Log.w(TAG, Telemetry.line("heartbeat_crashed", source = null, error = it.javaClass.simpleName))
                }
            }
            if (isLocation) {
                outagePoller.poll()
                storagePoller.poll()
                serverAlertPoller.poll()
            }
            // **登録簿の想定間隔に合わせる**（tasks 7.1 / 本人の決定 C8）。ずらすと正常な運用が途絶に見える
            running.beater = newHeartbeatScheduler(running.cadence.logicalSource).also { scheduler ->
                scheduler.every(running.cadence.heartbeatIntervalMs) {
                    emitter.emit()
                    if (isLocation) runCatching { updateChecker.check() }
                    if (isLocation) {
                        outagePoller.poll()
                        storagePoller.poll()
                        serverAlertPoller.poll()
                        // 健康データの権限の 6 時間ごとの見直し（ST11 / design D9）。生存信号は送らない。
                        // **生存信号の糸では回さない**（review/code.md R3）—— Health Connect の問い合わせが返らないと、
                        // 位置の生存信号と途切れの問い合わせが同じ糸で止まり、稼働状況に途絶として出る。
                        // 預けるところも包む —— 止める途中（`onDestroy` の `shutdownNow` の後）の刻みは預け先に断られる。
                        // 生存信号はこの前に出ていて、既定の刻み（[ExecutorFlushScheduler]）も投げたものを受けるが、
                        // それだと `tick_crashed` になる。健康データの見直しの失敗として種別を残すためにここで受ける（review/code.md R29）
                        runCatching { runCollection { observeHealthPeriodically() } }.onFailure { logHealthCrashed(it) }
                    }
                }
            }
        }
    }

    /** 健康データの権限の最後の状態の置き場（画面と共有。design D2）。 */
    private val healthStore: HealthStateStore by lazy {
        HealthStateStore(getSharedPreferences(HEALTH_PREFS, MODE_PRIVATE))
    }

    /** 健康データの権限の観測。通知の操作が使う「使えるか」もここで読む。 */
    private val healthRecorder: HealthPermissionRecorder by lazy {
        HealthPermissionRecorder(
            read = {
                val reading = healthPermissions().read(this)
                setHealthAvailable(reading.availability == HealthAvailability.AVAILABLE)
                reading
            },
            autoRequested = {
                getSharedPreferences(HEALTH_PREFS, MODE_PRIVATE).getBoolean(ASKED_HEALTH_PERMISSIONS, false)
            },
            store = healthStore,
            clock = newDeviceClock(),
            deviceId = deviceId,
            userId = Config.userId,
            zone = ZoneId.systemDefault(),
            newId = { UUID.randomUUID().toString() },
            emit = { outbox.add(it) },
            log = { Log.i(TAG, it) },
        )
    }

    /** Health Connect が使えるとわかっているか。通知の操作を出すかを決める（読むまでは出さない）。 */
    @Volatile
    private var healthAvailable = false

    /** 使えるかが変わったら、常駐の通知を組み直す（操作の出し入れ。design D8）。 */
    private fun setHealthAvailable(available: Boolean) {
        // 組み立てと notify を 1 つの錠の中で（保持の知らせの本文の差し替えと同じ錠。review/code.md R27）——
        // 別の糸が古い healthAvailable で組み立てた通知が後から届いて、操作の出し入れが逆戻りしない
        synchronized(ongoingNotificationLock) {
            if (healthAvailable == available) return
            healthAvailable = available
            val manager = getSystemService(NotificationManager::class.java)
            manager.notify(NOTIFICATION_ID, notification(shownText ?: ongoingText()))
        }
    }

    /** 常駐の通知を組み立てて出すところの錠（[setHealthAvailable] と [AndroidRetentionAlerts.ongoing]）。 */
    private val ongoingNotificationLock = Any()

    /** 常駐の通知に最後に出した本文（日数つきの本文を、操作の出し入れで基本の文に戻さない）。 */
    @Volatile
    private var shownText: String? = null

    /** 常駐の通知に出している、止めている種類と終わり */
    @Volatile
    private var shownPauses: String = ""

    /** 健康データの権限の読み口。**試験が差し替える**。 */
    protected open fun healthPermissions(): HealthPermissions = ClientHealthPermissions()

    /** Health Connect の読みを待つ上限。**試験だけが縮める**。 */
    protected open fun healthReadTimeoutMs(): Long = HEALTH_READ_TIMEOUT_MS

    /**
     * 収集を始めるときに、使えるかだけを読む（記録は作らない。記録は画面の契機と 6 時間ごとの見直し）。
     * 失敗しても位置の収集を止めない。
     */
    private fun refreshHealthAvailability() {
        runCatching {
            runBlocking { withTimeout(healthReadTimeoutMs()) { healthPermissions().read(this@LocationService) } }
        }
            .onSuccess { setHealthAvailable(it.availability == HealthAvailability.AVAILABLE) }
            .onFailure { logHealthCrashed(it) }
    }

    /**
     * 6 時間ごとの見直し。**失敗しても位置の収集を止めない**（時計の測定と同じく包み、種別だけ残す）。
     * 読みが返らないときは [healthReadTimeoutMs] で諦める（取得の糸を塞ぎ続けない。review/code.md R3）。
     */
    private fun observeHealthPeriodically() {
        runCatching {
            runBlocking {
                withTimeout(healthReadTimeoutMs()) { healthRecorder.observeHealthPermissions(HealthTrigger.PERIODIC) }
            }
        }
            .onFailure { logHealthCrashed(it) }
    }

    private fun logHealthCrashed(e: Throwable) {
        Log.w(
            TAG,
            Telemetry.line("health_permission_crashed", source = HEALTH_LOGICAL_SOURCE, error = e.javaClass.simpleName)
        )
    }

    override fun onDestroy() {
        outagePoller.shutdown()
        storagePoller.shutdown()
        serverAlertPoller.shutdown()
        if (::mediaCapture.isInitialized) mediaCapture.close()
        if (::sources.isInitialized) {
            for (running in sources) {
                running.source.stop()
                running.ticker?.cancel()
                running.ticker = null
                running.beater?.cancel()
                running.beater = null
            }
        }
        flusher?.cancel()
        flusher = null
        // 生存信号の打ち手はソースごと（上のループ。ST06）。時計の測定と時刻の変更の受け手は ST05
        clockScheduler?.stop()
        clockScheduler = null
        pauses.removeListener(onPausesChanged)
        pauseEdge.close()
        pauseThread.shutdownNow()
        pauseSyncThread.shutdownNow()
        timeReceiver?.let { runCatching { unregisterReceiver(it) } }
        timeReceiver = null
        collectorThread.shutdownNow()
        originalThread.shutdownNow()
        // 起動時の生存信号の糸も畳む（review/code.md R9）。残すと立て直しのたびに糸が 1 本ずつ残り、
        // 待っていた 1 発が畳んだ後の置き場へ積みにいく
        startupBeatThread.shutdownNow()
        super.onDestroy()
    }

    /**
     * 前景サービスが OS に打ち切られた（Android 15 以降。design D5 のリスク / tasks 5.1）。
     *
     * **`dataSync` の前景サービスは 24 時間のうち 6 時間で打ち切られる。** 打ち切りの通知を
     * 受けて数秒のうちに畳まないと、OS が `ForegroundServiceDidNotStopInTimeException` で
     * プロセスを落とし、`START_STICKY` と合わさって**クラッシュループ**になる ——
     * 位置を拒んだままの端末では 6 時間ごとにそれが起きる。
     *
     * 上限のある種別を**そもそも使わない**（位置が無い間は `specialUse`）ようにしてあるので、
     * ここは**保険**。畳むと収集は止まるが、
     *
     * - アプリ利用は**遡って取れる**（保存した窓の終わりから取り直す。取得元の保持は見込み 10 日）ので、
     *   次にアプリを開いた時点で取りこぼした期間が積まれる
     * - 落ちる側を選ぶと、通知も生存信号も出ないまま 6 時間ごとに立ち上がり続ける
     *
     * どちらの引数でも同じことをする —— Android 15 は種別を伴わない口を、16 は種別つきの口を呼ぶ。
     */
    override fun onTimeout(startId: Int) = foldAfterTimeout(null)

    override fun onTimeout(startId: Int, fgsType: Int) = foldAfterTimeout(fgsType)

    private fun foldAfterTimeout(fgsType: Int?) {
        // 出すのは種別の名前だけ（製造準備 A-2）
        Log.w(
            TAG,
            Telemetry.line(
                "foreground_timeout",
                source = null,
                error = fgsType?.let { foregroundServiceTypeKind(it) } ?: "unknown",
            ),
        )
        stopSelf()
    }

    override fun onBind(intent: Intent?): IBinder? = null

    /** 携帯の種類のうち、いま止めている物とその終わり。無ければ空 */
    private fun pauseLine(): String {
        val views = pauses.views().map { v -> v.copy(kinds = v.kinds.filterNot { it.onPc }) }
        return PauseText.stopped(views, System.currentTimeMillis()).joinToString(" / ")
    }

    /** 常駐の通知。**本文だけを差し替える**（未送信の日数。ST04 / 深掘り Q5）。常時出ている通知は増やさない */
    private fun notification(text: String): Notification {
        shownText = text
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            // **ソースの名前を持たせない**（tasks 5.4 / R10）。チャネルの識別子は変えない ——
            // 変えると本人が設定した音や表示の扱いが捨てられ、新しいチャネルとして出直す
            NotificationChannel(CHANNEL, "記録の収集", NotificationManager.IMPORTANCE_LOW),
        )
        val builder = Notification.Builder(this, CHANNEL)
            .setContentTitle("あしあと。")
            .setContentText(text)
            .setSmallIcon(android.R.drawable.ic_menu_mylocation)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            // **常駐の通知から「利用状況へのアクセス」の設定画面へたどれるようにする**
            // （design D6（仮））—— 自動で送るのは初回の 1 度だけなので、
            // 後から許す気になった本人がたどり着ける道がここにしか無い
            .setContentIntent(usageAccessPendingIntent())
        // 止めている種類と終わりを添える（「集めています」だけだと、止まったかが分からない）
        val line = pauseLine()
        shownPauses = line
        if (line.isNotEmpty()) builder.setSubText(line)
        // Health Connect が使えるときだけ、権限の画面への操作を足す（design D8（仮））。許されているかには依らない
        if (healthAvailable) {
            builder.addAction(
                Notification.Action.Builder(
                    null,
                    HEALTH_PERMISSION_ACTION_LABEL,
                    healthPermissionPendingIntent()
                ).build(),
            )
        }
        return builder.build()
    }

    /**
     * 未設定の知らせを、未設定が続く間は 24 時間ごとに出し直し、設定したら消す（spec。review/code.md R7）。
     * 最後に出した時刻は設定の置き場に持つ（再起動のたびに出し直さない）。
     */
    internal fun refreshSetupNotice(nowMs: Long = System.currentTimeMillis()) {
        val prefs = getSharedPreferences(Config.SETUP_PREFS, MODE_PRIVATE)
        if (Config.isComplete) {
            if (prefs.contains(SetupNotifier.UNSET_NOTIFIED_AT_KEY)) {
                getSystemService(NotificationManager::class.java).cancel(SETUP_NOTIFICATION_ID)
                prefs.edit().remove(SetupNotifier.UNSET_NOTIFIED_AT_KEY).apply()
            }
            return
        }
        val last = prefs.getLong(SetupNotifier.UNSET_NOTIFIED_AT_KEY, Long.MIN_VALUE)
        if (last != Long.MIN_VALUE && nowMs - last < SETUP_NOTICE_INTERVAL_MS) return
        showSetupNotice()
        prefs.edit().putLong(SetupNotifier.UNSET_NOTIFIED_AT_KEY, nowMs).apply()
    }

    /** 設定を後回しにした端末へ、通知から設定画面へ戻る道を残す。 */
    internal fun showSetupNotice() {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(SETUP_CHANNEL, "送り先の設定", NotificationManager.IMPORTANCE_DEFAULT),
        )
        manager.notify(
            SETUP_NOTIFICATION_ID,
            Notification.Builder(this, SETUP_CHANNEL)
                .setContentTitle("あしあと。")
                .setContentText("送り先が設定されていません")
                .setSmallIcon(android.R.drawable.ic_menu_manage)
                .setContentIntent(
                    PendingIntent.getActivity(
                        this,
                        SETUP_NOTIFICATION_ID,
                        Intent(this, SetupActivity::class.java),
                        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                    ),
                )
                .setAutoCancel(true)
                .build(),
        )
    }

    internal fun showDestinationNotice(summary: DestinationBacklog = destinationGate.summary) {
        // 保存の直後で、まだ数えていない保留（0 件）は知らせない。数え終えたら出す
        if (summary.count <= 0 || !destinationGate.notificationDue()) return
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(SETUP_CHANNEL, "送り先の設定", NotificationManager.IMPORTANCE_DEFAULT),
        )
        val dates = listOfNotNull(summary.oldest, summary.newest)
            .distinct()
            .joinToString(" ～ ") { it.atZone(ZoneId.systemDefault()).toLocalDateTime().toString().replace('T', ' ') }
        manager.notify(
            DESTINATION_NOTIFICATION_ID,
            Notification.Builder(this, SETUP_CHANNEL)
                .setContentTitle("あしあと。")
                .setContentText("送り先の確認を待っています（未送信 ${summary.count} 件${if (dates.isEmpty()) "" else ", $dates"}）")
                .setSmallIcon(android.R.drawable.ic_menu_manage)
                .setContentIntent(
                    PendingIntent.getActivity(
                        this,
                        DESTINATION_NOTIFICATION_ID,
                        Intent(this, SetupActivity::class.java),
                        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
                    ),
                )
                .setAutoCancel(true)
                .build(),
        )
        destinationGate.markNotified()
    }

    /** 権限の画面が無いことをログに出した（[healthPermissionPendingIntent]）。 */
    @Volatile
    private var healthSettingsMissingLogged = false

    private fun healthPermissionPendingIntent(): PendingIntent {
        val intent = healthPermissionSettingsIntent(this)
        // 押しても開く画面が無い端末は、種別だけ残す（利用状況へのアクセスと同じ）
        // 通知は本文の差し替えのたびに組み直すので、ログはサービスの寿命で 1 度だけ（review/code.md R7）
        if (!healthSettingsMissingLogged && packageManager.resolveActivity(intent, 0) == null) {
            healthSettingsMissingLogged = true
            Log.w(TAG, Telemetry.line("health_permission_settings_missing", source = HEALTH_LOGICAL_SOURCE))
        }
        return PendingIntent.getActivity(
            this,
            1,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
    }

    /** 常駐の通知を押したときに開く設定画面（design D6（仮））。 */
    private fun usageAccessPendingIntent(): PendingIntent = PendingIntent.getActivity(
        this,
        0,
        usageAccessSettingsIntent(),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    private fun updateWaitingPendingIntent(): PendingIntent = PendingIntent.getActivity(
        this,
        UPDATE_WAITING_NOTIFICATION_ID,
        Intent(this, MainActivity::class.java),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    internal companion object {
        const val ACTION_SETUP_CHANGED = "dev.ashiato.collector.ACTION_SETUP_CHANGED"

        /** 止める・延ばす・再開するを押した（すぐ送る） */
        const val ACTION_PAUSE_CHANGED = "dev.ashiato.collector.ACTION_PAUSE_CHANGED"
        const val TAG = "ashiato"
        const val CHANNEL = "location"
        const val SETUP_CHANNEL = "setup"
        const val SETUP_NOTIFICATION_ID = 6
        const val UPDATE_WAITING_NOTIFICATION_ID = 12

        // Keep this distinct from the ST57 update-notice IDs (9 through 11).
        const val DESTINATION_NOTIFICATION_ID = 13
        const val SETUP_NOTICE_INTERVAL_MS = 24L * 60L * 60L * 1000L
        const val NOTIFICATION_ID = 1

        /** Health Connect の読みを待つ上限（review/code.md R3）。IPC 1 回ぶんには十分に長い。 */
        const val HEALTH_READ_TIMEOUT_MS = 30_000L

        /** 前の版の「上限が近い」知らせの通知チャネル。起動時に消す（CH33 D6（仮）・D13） */
        const val PREVIOUS_VERSION_CHANNEL = "retention"

        /** 未送信の置き場の根（`filesDir` の下） */
        const val OUTBOX_DIR = "outbox"
        const val UNREADABLE = "unreadable.jsonl"

        /** 積む契機からの見回りの間引き */
        const val MAINTENANCE_MIN_GAP_MS: Long = 60_000

        /** 前景サービスを `location` の種別で立てた（位置の権限がある） */
        const val FOREGROUND_LOCATION = "foreground_location"

        /** 前景サービスを `specialUse` の種別で立てた（位置の権限が無い。design D5 のリスク） */
        const val FOREGROUND_SPECIAL_USE = "foreground_special_use"

        /** 上の 2 つ以外（OS が別の種別で打ち切りを知らせてきたときだけ出る） */
        const val FOREGROUND_OTHER = "foreground_other"

        /**
         * ソースの名前が読めない破棄に名乗らせる名前。
         *
         * 退避先の行が**壊れていて `logical_source` を読めない**ときに使う。
         * 報告を落とす側には倒せない（扉 #14 の証拠は捨てたら戻らない）が、
         * 契約は**登録簿にある名前しか受け付けない**（`unknown_source` で断られる）ので、
         * どれか 1 つを名乗るしかない。位置を選ぶのは、**この置き場のどの版にも在った
         * 唯一のソース**だから（古い行ほど位置である確率が高い）。
         * どれだけ当たったかは `unreadable_source_unknown` の件数で見える。
         */
        val UNATTRIBUTED_SOURCE: String = SourceCadence.LOCATION.logicalSource

        /** 壊れた行からソースの名前を探す幅（`logical_source` は 3 番目の欄）。 */
        const val UNREADABLE_SNIFF = 512
    }
}

/**
 * 知らせを端末の通知に出す（ST04 / 深掘り Q5 / design D11（仮））。
 *
 * 常駐の通知は本文を差し替えるだけ。音の鳴る知らせは [UndeliveredNotifier]・[SpaceNotifier] が出す。
 */
class AndroidRetentionAlerts(
    private val service: Service,
    /** 常駐の通知を組み立てて出すところの錠（他の糸の組み直しと前後しない。review/code.md R27）。 */
    private val ongoingLock: Any = Any(),
    private val ongoingNotification: (String) -> Notification,
) : RetentionAlerts {
    private val manager: NotificationManager get() = service.getSystemService(NotificationManager::class.java)

    override fun ongoing(text: String) {
        synchronized(ongoingLock) { manager.notify(LocationService.NOTIFICATION_ID, ongoingNotification(text)) }
    }
}

/** 本番の刻み。1 本の糸で回す —— 送信が重なると同じ記録を 2 回送る。 */
class ExecutorFlushScheduler : FlushScheduler {
    private var pool: ScheduledExecutorService? = null

    /**
     * **例外をここで受け止める**（review/code.md の R30 / M-7）。
     *
     * `scheduleWithFixedDelay` は task が投げると**以後の実行を静かに打ち切る**
     * （ログも例外も出ない）。呼び出し側が毎回 `runCatching` を書くことに安全性を
     * 委ねると、1 度忘れた日に**収集は前景通知を出したまま送信も生存信号も永久に止まり、
     * logcat に 1 行も残らない**。性質は構造で持たせる。
     */
    override fun every(periodMs: Long, task: () -> Unit) {
        pool = Executors.newSingleThreadScheduledExecutor().also {
            it.scheduleWithFixedDelay(
                {
                    runCatching { task() }.onFailure { e ->
                        Log.w("ashiato", Telemetry.line("tick_crashed", source = null, error = e.javaClass.simpleName))
                    }
                },
                periodMs,
                periodMs,
                TimeUnit.MILLISECONDS,
            )
        }
    }

    override fun cancel() {
        pool?.shutdownNow()
        pool = null
    }
}
