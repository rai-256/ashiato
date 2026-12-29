// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.app.Application
import android.app.Service
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import com.google.android.gms.location.LocationCallback
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.io.File
import java.time.Instant
import java.time.ZoneId

/** 取得元の偽物。渡された間隔を覚える。 */
class FakeFixSource(private val fail: Boolean) : FixSource {
    var startedWith: Long? = null

    /** 登録の回数。**起動のたびに張り直す**ことを見るために数える（ST06 の独立レビュー Important 1）。 */
    var starts = 0
    var stopped = false

    /** 登録された受け口。OS の代わりに契機を渡すために持つ（ST06 / tasks 5.1）。 */
    private var callback: LocationCallback? = null

    override fun start(intervalMs: Long, callback: LocationCallback) {
        if (fail) throw SecurityException("権限が無い")
        starts++
        startedWith = intervalMs
        this.callback = callback
    }
    override fun stop(callback: LocationCallback) {
        stopped = true
    }

    /** OS が位置の契機を 1 回配った（本番と同じ経路で `FixCollector` に入る）。 */
    fun deliver(at: Instant = Instant.now()) {
        val location = android.location.Location("fused").apply {
            latitude = 35.68
            longitude = 139.76
            accuracy = 10f
            time = at.toEpochMilli()
        }
        val target = callback ?: error("取得元に登録されていない")
        target.onLocationResult(com.google.android.gms.location.LocationResult.create(listOf(location)))
    }
}

/** 刻みの偽物。周期を覚える。 */
class FakeScheduler : FlushScheduler {
    var periodMs: Long? = null
    var cancelled = false

    /**
     * **task を捨てない**（ST02 の review/code.md の R40 / F5）。
     * 捨てていたときは `scheduler.every(HEARTBEAT_INTERVAL_MS) { emitter.emit() }` の
     * **中身を空のラムダに書き換えても全部緑**だった —— 周期側の emit を誰も確かめていない。
     */
    private var task: (() -> Unit)? = null

    override fun every(periodMs: Long, task: () -> Unit) {
        this.periodMs = periodMs
        this.task = task
    }

    /** 刻みが 1 回来たことにする。 */
    fun fire() = task?.invoke() ?: error("刻みに task が渡っていない")

    override fun cancel() {
        cancelled = true
    }
}

/**
 * 本番の `LocationService`。**差し替えるのは外との境目だけ**（取得元と刻み）。
 * 置き場・間隔・START_STICKY・権限拒否の扱いは本番のコードがそのまま動く。
 */
open class TestableLocationService(permissionDenied: Boolean = false) : LocationService() {
    val source = FakeFixSource(permissionDenied)
    val scheduler = FakeScheduler()

    /**
     * ソースごとの刻み（ST06 / tasks 5.1）。**1 本にまとめない** ——
     * まとめると、間隔の違うソースが同じ契機で動いていても試験が気付けない。
     */
    val beatSchedulers = mutableMapOf<String, FakeScheduler>()
    val sourceSchedulers = mutableMapOf<String, FakeScheduler>()

    /** アプリ利用の取得元。**`create()` の前に差し替える**（`UsageStatsManager` は単体では作れない）。 */
    var usage: UsageSource = FakeUsageSource()

    /** ソースごとの取得可否。**入っていなければ「取れる」**（既存の試験の前提を変えない）。 */
    val capabilities = mutableMapOf<String, Capability>()

    /** 端末を読まずに固定する（位置）。**本番は `androidCapability` を呼ぶ**（そこは実機の確認）。 */
    var capability: Capability
        get() = capabilities[SourceCadence.LOCATION.logicalSource] ?: allowed
        set(value) {
            capabilities[SourceCadence.LOCATION.logicalSource] = value
        }

    /** 位置の生存信号の刻み（ST06 より前の言い方をそのまま使えるようにしておく）。 */
    val beatScheduler: FakeScheduler get() = beatSchedulers.getValue(SourceCadence.LOCATION.logicalSource)

    /**
     * 起動の契機の取得を**その場で回す**（本番は別の糸）。試験が順番を決められるようにするため。
     * 本番が主糸で回していないことは `CollectionThreadTest` が見る。
     */
    override fun runCollection(task: () -> Unit) = task()
    override fun runStartupBeat(task: () -> Unit) = task()

    /** 真なら「空きが足りない端末」: 保持の処理がそのときの未送信を全部捨てる。偽なら空きは十分（CH33 D1） */
    var shortOfSpace = false

    /** 空きの読み取りを試験が決める（null なら [shortOfSpace] に従う。CH33 の配線の試験） */
    var spaceReading: (() -> SpaceReading)? = null
    override fun newStorageSpace(): StorageSpace = StorageSpace {
        // 取り除いて区切りの消え待ちのバイトも足りない側に入れる（保持の処理はそれを戻り待ちとして引く。CH33 R9）
        spaceReading?.invoke() ?: if (shortOfSpace) {
            spaceToDropAll(outboxForTest.bytes() + outboxForTest.pendingFreeBytes()).read()
        } else {
            FakeSpace.withFloor(floor = 1_000, free = 1L shl 40).read()
        }
    }

    override fun newFixSource(): FixSource = source
    override fun newUsageSource(): UsageSource = usage
    override fun newAppLabels(): AppLabels = AppLabels { "例のアプリ" }
    override fun newScheduler(): FlushScheduler = scheduler
    override fun newHeartbeatScheduler(logicalSource: String): FlushScheduler =
        beatSchedulers.getOrPut(logicalSource) { FakeScheduler() }
    override fun newSourceScheduler(logicalSource: String): FlushScheduler =
        sourceSchedulers.getOrPut(logicalSource) { FakeScheduler() }
    override fun readCapability(source: CollectionSource): Capability =
        capabilities[source.logicalSource]
            ?: if (realMediaCapability && source is MediaSourceAdapter) source.capability(this) else allowed

    /**
     * 写真と動画の一覧・ファイル・刻み・権限（ST09）。**既定は権限がそろった端末で、刻みは進めない**
     * （既存の試験が写真の読み手に触れない）。`create()` の前に差し替える。
     */
    val mediaListing = FakeMediaListing()
    val mediaFiles = FakeMediaFiles(mediaListing)
    val mediaTimer = VirtualTimer()
    var mediaPermissions = MediaPermissionState(MediaAccess.FULL, location = true)

    /** メディアの取得可否を本番の読み方（権限 + 区間の失敗の段）で決める。既定は「取れる」で固定 */
    var realMediaCapability = false

    override fun newMediaListing(): MediaListing = mediaListing
    override fun newMediaFiles(): MediaFileReader = mediaFiles
    override fun newMediaTimer(): MediaScanTimer = mediaTimer
    override fun readMediaPermissions(): MediaPermissionState = mediaPermissions

    /** 休止の除外の状態（ST13）。既定は外れている（既存の試験の前提を変えない）。 */
    var unusedAppRestrictions: UnusedAppRestrictionsState = UnusedAppRestrictionsState.EXEMPT
    override fun readUnusedAppRestrictions(): UnusedAppRestrictionsState = unusedAppRestrictions

    /** 受け口ごとに送った本文を覚える偽物（ST04）。既定はすべて受け付ける。 */
    val posted = mutableListOf<Pair<String, String>>()

    /** 受け口ごとの答え（既定は全部受け付ける）。`(道, 件数) -> 答え` */
    var reply: (String, Int) -> Outcome = { _, n ->
        Outcome.Responded(200, (1..n).joinToString(",", "[", "]") { """{"accepted":true}""" })
    }
    override fun newTransport(path: String): Transport = Transport { body ->
        posted += path to body
        reply(path, body.split("\"id\":").size - 1)
    }

    /** 送る契機の頭の確かめ（ST50）。既定は S-01 が今の版を答える（既存の試験の前提を変えない） */
    var contractReply: Outcome = Outcome.Responded(200, """{"contract_version":$CONTRACT_VERSION}""")
    override fun newContractGet(): () -> Outcome = { contractReply }

    /** 止める時間（issue #612）。押した事はその場で当て、聞く・送るもその場で回す。既定は届かない */
    val pauseQueries = mutableListOf<String>()
    var pausesReply: () -> Outcome = { Outcome.Unreachable("test") }
    override fun newPausesGet(): (String) -> Outcome = { query ->
        pauseQueries += query
        pausesReply()
    }
    override fun runPauseChange(task: () -> Unit) = task()
    override fun runPauseSync(task: () -> Unit) = task()

    /** 途切れの問い合わせ（ST14）。**打った問い合わせの文字列を覚え**、答えは試験が決める（既定は届かない）。 */
    val outageQueries = mutableListOf<String>()
    var outageReply: Outcome = Outcome.Unreachable("test")
    override fun newOutageGet(): (String) -> Outcome = { query ->
        outageQueries += query
        outageReply
    }

    /** 動画を受け取るかの問い合わせ（CH30 D13（仮））。既定は届かない（分からないので今までどおり本文を送る）。 */
    val videoProbes = mutableListOf<String>()
    var videoProbeReply: Outcome = Outcome.Unreachable("test")
    override fun newVideoProbeGet(): (String) -> Outcome = { query ->
        videoProbes += query
        videoProbeReply
    }

    /** 自宅への保存の問い合わせ（CH30）。打った問い合わせの文字列を覚え、答えは試験が決める（既定は届かない）。 */
    val storageQueries = mutableListOf<String>()
    var storageReply: Outcome = Outcome.Unreachable("test")
    override fun newStorageGet(): (String) -> Outcome = { query ->
        storageQueries += query
        storageReply
    }

    /** 問い合わせを呼んだ糸でそのまま回す（本番は専用の 1 本）。直列であることは `OutagePollerTest` が見る */
    override fun newOutageExecutor(): java.util.concurrent.ExecutorService = DirectExecutorService()

    /** 原本の送り手をその場で回す（本番は専用の 1 本）。送りの回の中で原本の欠けの報告まで決まる */
    override fun newOriginalExecutor(): java.util.concurrent.ExecutorService = DirectExecutorService()

    /** 時計を試験から進める（ST04）。 */
    val clock = FakeDeviceClock()
    override fun newDeviceClock(): DeviceClock = clock

    private companion object {
        val allowed: Capability = Capability.of(permission = true, sensor = true, network = true)
    }
}

/** 権限を断られる端末。 */
class DeniedLocationService : TestableLocationService(permissionDenied = true)

/**
 * **本人が決めた値が、本番の配線に届いていること**（review R1）。
 *
 * 独立検証で、取得を 60 秒 → 1 秒・送信を 5 分 → 10 秒・永続 Outbox → メモリだけ、の
 * 3 つを同時に書き換えても**単体 52 件が全部緑のまま通った**。
 * `IntervalTest` は定数の値を固定しているだけで、その定数が使われているかは誰も見ていなかった。
 * 深掘り 第 2 回で本人へ戻した欠陥（未送信が無言で消える）も、部品の層でしか塞がれていなかった。
 *
 * ここは `LocationService` そのものをライフサイクルごと起こし、**外へ出ていく値**を観測する。
 */
@RunWith(RobolectricTestRunner::class)
class LocationServiceTest {
    private val app: Application get() = ApplicationProvider.getApplicationContext()

    private fun start(): TestableLocationService =
        Robolectric.buildService(TestableLocationService::class.java, Intent())
            .create().startCommand(0, 1).get()

    @Test
    fun `取得の間隔は FIX_INTERVAL_MS がそのまま渡る`() {
        // **リテラルに書き換えられていないこと。** FR-1 が定めた 60 秒（design D7）
        val service = start()

        assertEquals(FIX_INTERVAL_MS, service.source.startedWith)
        assertEquals(60_000L, service.source.startedWith)
    }

    @Test
    fun `送信の周期は SEND_INTERVAL_MS がそのまま渡る`() {
        // 本人が深掘りで決めた 5 分（design D9）。
        // **設定が揃っていないと刻みは始まらない**ので、揃えてから見る
        Config.overrideForTest(baseUrl = "http://127.0.0.1:1", apiToken = "t", userId = "u")
        try {
            assertEquals(SEND_INTERVAL_MS, start().scheduler.periodMs)
            assertEquals(300_000L, SEND_INTERVAL_MS)
        } finally {
            Config.clearOverrideForTest()
        }
    }

    @Test
    fun `未送信の置き場は端末の保存領域で、立て直しをまたいで残る`() {
        // **深掘り 第 2 回で本人へ戻した欠陥。** メモリだけの置き場に戻せばここが落ちる
        val service = start()
        service.outboxForTest.add(fix("survivor"))

        // 「プロセスが立て直された」＝ 同じ filesDir から新しいサービスを起こす
        val reborn = start()

        // 測定記録（c01-clock）も同じ置き場に積まれる（ST05）ので、位置の記録だけを見る
        assertEquals(
            listOf("survivor"),
            reborn.outboxForTest.snapshot().filter { it.logicalSource == LOGICAL_SOURCE }.map { it.id }
        )
    }

    @Test
    fun `置き場はアプリの保存領域に実在する`() {
        start().outboxForTest.add(fix("a"))

        val segs = File(app.filesDir, "outbox/records").listFiles { f -> f.name.endsWith(".jsonl") }.orEmpty()
        assertTrue("置き場がファイルとして残っていない", segs.isNotEmpty())
        assertTrue("中身が空", segs.any { it.readText().isNotBlank() })
    }

    /**
     * **起動のたびに取得元へ登録し直す**（ST06 より前からの振る舞い。独立レビュー Important 1）。
     *
     * 消すと「アプリを開き直すたびに要求を張り直す」という**復旧の経路**が無くなり、
     * 取得が止まった端末がそこから戻れなくなる。
     * `requestLocationUpdates` は同じ callback への要求を置き換えるので、重ねても増えない。
     */
    @Test
    fun `onStartCommand のたびに取得元へ登録し直す`() {
        val controller = Robolectric.buildService(TestableLocationService::class.java, Intent()).create()
        val service = controller.get()

        service.onStartCommand(Intent(), 0, 1)
        service.onStartCommand(Intent(), 0, 2)

        assertEquals("2 度目の起動で取得元へ登録し直していない", 2, service.source.starts)
    }

    @Test
    fun `落とされても OS に立て直させる`() {
        // **START_STICKY でなければ、未送信の永続化そのものが要らなくなる。**
        // ここが変わると「立て直しで消える」という前提が崩れ、D17 / D22 の根拠が無くなる
        val controller = Robolectric.buildService(TestableLocationService::class.java, Intent()).create()
        assertEquals(Service.START_STICKY, controller.get().onStartCommand(Intent(), 0, 1))
    }

    /**
     * **ST06 で期待が反転した**（tasks 5.1 / 本人の決定 Q7 / design D5）。
     *
     * ST06 より前は、位置の取得元が `SecurityException` を投げたら `stopSelf()` して
     * `START_NOT_STICKY` を返していた。**止まっている間は生存信号も出ない**ので、
     * 受け手の画面には③「動いていたが取れない状態」ではなく⑥「途絶」が出て、
     * アプリ利用はその間 1 件も取れなかった。
     * いまは**落とさず、止まらず、他のソースを取り続ける**。
     */
    @Test
    fun `位置の取得元が権限で投げても、落とさず止まらず立て直しも求める`() {
        val controller = Robolectric.buildService(DeniedLocationService::class.java, Intent()).create()

        val result = controller.get().onStartCommand(Intent(), 0, 1)

        assertEquals("位置が投げただけで収集が止まっている", Service.START_STICKY, result)
        val sources = controller.get().heartbeatOutboxForTest.snapshot().map { it.logicalSource }.toSet()
        assertEquals("生存信号が出ていないソースがある", SourceCadence.entries.map { it.logicalSource }.toSet(), sources)
    }

    @Test
    fun `設定が無いときは送らないが、取得は続ける`() {
        // 「捨てない」の根幹。設定してから送れるように、記録は未送信に積まれ続ける
        assertFalse("この試験は設定が空であることを前提にしている", Config.isComplete)

        val service = start()

        assertEquals("取得は始まっていなければならない", FIX_INTERVAL_MS, service.source.startedWith)
        assertTrue("設定が無いのに送信を始めている", service.scheduler.periodMs == null)
    }

    @Test
    fun `止めるときは取得も刻みも畳む`() {
        val controller = Robolectric.buildService(TestableLocationService::class.java, Intent())
            .create().startCommand(0, 1)
        val service = controller.get()

        controller.destroy()

        assertTrue("取得が止まっていない", service.source.stopped)
    }

    /**
     * ST01 / ST02 の 1 本の JSONL は、起動の時点で区切りの置き場へ取り込まれる（ST04 / tasks 5.2 の本番の配線）。
     */
    @Test
    fun `起動すると既存の outbox jsonl を取り込んで元を消す`() {
        File(
            app.filesDir,
            "outbox.jsonl"
        ).writeText(ingestJson.encodeToString(IngestRequest.serializer(), fix("legacy")) + "\n")
        val service = start()
        assertEquals(
            listOf("legacy"),
            service.outboxForTest.snapshot().filter { it.logicalSource == LOGICAL_SOURCE }.map { it.id }
        )
        assertFalse(File(app.filesDir, "outbox.jsonl").exists())
    }

    /**
     * 送信の契機 1 回で、記録・生存信号・破棄の報告がそれぞれの受け口へ送られる（ST04 / design D12 の本番の配線）。
     * 破棄の報告は `/drops`、上限の見回りは送る前に走る。
     */
    @Test
    fun `送信の契機で空きが足りなければ記録を捨て、破棄の報告を drops へ送る`() {
        Config.overrideForTest(baseUrl = "http://127.0.0.1:1", apiToken = "t", userId = "u")
        try {
            val service = start()
            service.outboxForTest.add(fix("old"))
            service.shortOfSpace = true
            service.scheduler.fire()

            assertEquals(0, service.outboxForTest.size())
            val drops = service.posted.filter { it.first == "/drops" }
            assertEquals("破棄の報告が /drops へ送られていない", 1, drops.size)
            assertTrue(drops.single().second.contains("\"reason\":\"bytes\""))
            assertFalse("捨てた記録を送っている", service.posted.any { it.first == "/ingest" && it.second.contains("\"old\"") })
            assertTrue(service.posted.any { it.first == "/heartbeat" })
            assertEquals(0, service.dropsOutboxForTest.size())
        } finally {
            Config.clearOverrideForTest()
        }
    }

    @Test
    fun `設定が揃っていなくても積む契機で空きが足りなければ捨てる`() {
        // 送れない理由を問わず保持の処理はかかる（本人の決定 Q1）
        assertFalse(Config.isComplete)
        val service = start()
        service.outboxForTest.add(fix("old"))
        service.shortOfSpace = true
        service.maintainForTest()
        assertEquals(0, service.outboxForTest.size())
        assertEquals(1, service.ledgerForTest.drafts().single { it.source == LOGICAL_SOURCE }.count)
    }

    private fun fix(id: String) =
        testFix(35.68, 139.76, 10f, Instant.parse("2026-09-08T02:00:00Z"))
            .toIngestRequest(id, "u", "d", ZoneId.of("Asia/Tokyo"))

    /**
     * **生存信号の刻みが登録簿の想定間隔と同じであること**（tasks 7.1）。
     *
     * ここがずれると、受け手が「想定間隔を超えて何も来ない」と判定する窓とずれ、
     * **正常な運用が⑥「途絶」に見える**（FR-80）。定数を固定するだけでは、
     * その定数が本番の配線に届いているかを誰も見ていない（このクラスの存在理由）。
     */
    @Test
    fun `生存信号の刻みは HEARTBEAT_INTERVAL_MS がそのまま渡る`() {
        val service = start()
        assertEquals(HEARTBEAT_INTERVAL_MS, service.beatScheduler.periodMs)
    }

    /**
     * **起動のたびに 1 件積む。** 6 時間の刻みだけに任せると、OS が 5 時間ごとに
     * 立て直す端末では生存信号が 1 件も出ないまま「途絶」に見える。
     */
    @Test
    fun `起動した時点で生存信号がソースごとに 1 件ずつ積まれる`() {
        val service = start()
        val beats = service.heartbeatOutboxForTest.snapshot()
        // **ソースごとに 1 件**（ST06 / design D5）。1 本にまとめると、欠けたソースの区間が見えない
        assertEquals(
            SourceCadence.entries.associate { it.logicalSource to 1 },
            beats.groupingBy { it.logicalSource }.eachCount(),
        )
        assertTrue(beats.all { it.capturable })
    }

    /**
     * 権限が剥がれた端末では、**生きたまま「取れない」と報告する**（深掘り Q5）。
     * 稼働だけを送っていると、壊れているのに「動いていた」と残る。
     */
    @Test
    fun `権限が剥がれていると取れない状態が理由つきで積まれる`() {
        val service = Robolectric.buildService(TestableLocationService::class.java, Intent()).create().get()
        service.capability = Capability.of(permission = false, sensor = true, network = true)
        service.onStartCommand(Intent(), 0, 1)
        val beat = service.heartbeatOutboxForTest.snapshot().single { it.logicalSource == LOGICAL_SOURCE }
        assertFalse(beat.capturable)
        assertEquals(listOf(Capability.PERMISSION), beat.blockers)
    }

    /** 生存信号の未送信は**記録とは別のファイル**（読み戻しで取り違えないため）。 */
    @Test
    fun `生存信号は記録とは別のファイルに積まれる`() {
        start()
        val beats = File(app.filesDir, "outbox/heartbeats").listFiles { f -> f.name.endsWith(".jsonl") }.orEmpty()
        assertTrue("生存信号の置き場が無い", beats.isNotEmpty())
        assertTrue("記録と同じ置き場に積まれている", File(app.filesDir, "outbox/records") != beats.first().parentFile)
    }

    /** 止めたら生存信号の刻みも止まる（残すと立て直しのたびに刻みが増える）。 */
    @Test
    fun `破棄すると生存信号の刻みも止まる`() {
        val controller = Robolectric.buildService(TestableLocationService::class.java, Intent())
            .create().startCommand(0, 1)
        val service = controller.get()
        controller.destroy()
        assertTrue(service.beatScheduler.cancelled)
    }

    /**
     * **刻みが来るたびに生存信号が 1 件積まれる**（ST02 の review/code.md の R40 / F5）。
     *
     * 起動時の 1 発は `startBeating()` が直に呼んでいるので、そこだけを見ていると
     * **周期側の emit が空でも緑**になる。spec の「想定間隔**ごとに**送られる生存信号」の要。
     */
    @Test
    fun `刻みが来るたびに生存信号が積まれる`() {
        val service = start()
        fun locationBeats() = service.heartbeatOutboxForTest.snapshot().count { it.logicalSource == LOGICAL_SOURCE }
        assertEquals("起動時の 1 件", 1, locationBeats())
        service.beatScheduler.fire()
        service.beatScheduler.fire()
        assertEquals("周期側の emit が走っていない", 3, locationBeats())
    }

    /**
     * 生存信号の刻みが**登録簿の想定間隔（6 時間）そのもの**であること
     * （ST02 の review/code.md の R42 / F8）。
     *
     * `assertEquals(HEARTBEAT_INTERVAL_MS, periodMs)` だけだと、**定数を 1 分にしても緑**。
     * サーバ側は `expected_gap_seeded` が `21_600` を固定しているので、
     * ここにリテラルを置けば 2 か所が縫い合わされる。ずらすと正常な運用が⑥「途絶」に見える。
     */
    @Test
    fun `生存信号の刻みは登録簿の想定間隔 6 時間と同じ`() {
        assertEquals(21_600_000L, HEARTBEAT_INTERVAL_MS)
        assertEquals(HEARTBEAT_INTERVAL_MS, start().beatScheduler.periodMs)
    }

    /**
     * 数えの置き場が**端末の保存領域**に配線されている（ST02 の review/code.md の R16）。
     *
     * インスタンスの中だけに持っていたときは `START_STICKY` の立て直しで `since` ごと
     * 新品になり、**死んでいた区間が観測から落ちた**。またいで残ることそのものは
     * `HeartbeatCountersTest` が確かめる。ここは**本番の配線**だけを見る。
     *
     * **置き場はソースごとに別ファイル**（ST06 / tasks 1.3）—— 2 本目が同じ名前を開くと
     * 互いの数えを潰し合う。
     */
    @Test
    fun `数えの置き場が端末の保存領域にあり、ソースごとに分かれている`() {
        start()
        assertTrue(
            "数えがメモリだけに置かれている",
            counterStoreFile(app.filesDir, LOGICAL_SOURCE).exists(),
        )
        assertFalse(
            "ソースを問わない 1 本の置き場に戻っている",
            File(app.filesDir, LEGACY_COUNTERS_FILE).exists(),
        )
    }

    /** 満点の刻みは**そのソースの取得間隔**（ST06 / design D5）。位置は FR-1 の 60 秒。 */
    @Test
    fun `位置の満点の刻みは FR-1 の 60 秒`() {
        assertEquals(FIX_INTERVAL_MS, SourceCadence.LOCATION.intervalMs)
        assertEquals(60_000L, SourceCadence.LOCATION.intervalMs)
    }

    // ------------------------------------------------------------------ ST04 の本番の配線（review R3）

    private fun withConfig(block: () -> Unit) {
        Config.overrideForTest(baseUrl = "http://127.0.0.1:1", apiToken = "t", userId = "u")
        try {
            block()
        } finally {
            Config.clearOverrideForTest()
        }
    }

    /**
     * 送る契機の頭の答えが口の無い 404・読めない 200 なら、本番の配線は 5 つの口のどこにも送らず、行を残す（ST50 / code-verify R17）。
     * 送り手に答えを手で渡す試験（`St50SenderTest`）だけでは、`LocationService` が答えを送り手へ渡すことを見ていなかった。
     *
     * Scenario: 問い合わせの口が無い S-01 には何も送らない
     * Scenario: 読めない答えの S-01 には何も送らない
     */
    @Test
    fun `本番の配線は 404 と読めない 200 の答えでどの口にも送らず行を残す`() = withConfig {
        listOf(
            Outcome.Responded(404, ""),
            Outcome.Responded(200, "<html>入口の画面</html>"),
        ).forEachIndexed { i, answer ->
            val service = start()
            service.contractReply = answer
            service.outboxForTest.add(fix("held-$i"))
            service.scheduler.fire()
            assertTrue("$answer の答えで送った: ${service.posted.map { it.first }}", service.posted.isEmpty())
            assertTrue(
                "$answer の答えで行が残っていない",
                service.outboxForTest.snapshot().any { it.id == "held-$i" },
            )
        }
    }

    /**
     * `/drops` の送り手は**恒久的に断られても報告を取り除かない**（C2 / design D13）。
     * 本番の配線を `dropPermanentlyRejected = true` に変えると、断られた報告が端末から消える。
     *
     * Scenario: 断られた破棄の報告も未送信から取り除かれない
     */
    @Test
    fun `本番の配線で断られた破棄の報告も未送信に残る`() = withConfig {
        val service = start()
        service.reply = { path, n ->
            if (path == "/drops") {
                Outcome.Responded(400, (1..n).joinToString(",", "[", "]") { """{"accepted":false,"error":"malformed"}""" })
            } else {
                Outcome.Responded(200, (1..n).joinToString(",", "[", "]") { """{"accepted":true}""" })
            }
        }
        service.outboxForTest.add(fix("old"))
        service.shortOfSpace = true
        service.scheduler.fire()
        assertTrue("/drops に送っていない", service.posted.any { it.first == "/drops" })
        assertEquals(
            "断られた破棄の報告が取り除かれた",
            1,
            service.dropsOutboxForTest.snapshot().count { it.logicalSource == LOGICAL_SOURCE }
        )
        service.scheduler.fire()
        assertEquals(2, service.posted.count { it.first == "/drops" })
        assertEquals(1, service.dropsOutboxForTest.snapshot().count { it.logicalSource == LOGICAL_SOURCE })
    }

    /**
     * 前のプロセスで書けないまま失われた記録（固定長の数えが 0 でない）は、起動すると「書けなかった」報告になり、数えは 0 に戻る。
     *
     * Scenario: 置き場に書けなかった記録も報告される
     */
    @Test
    fun `起動すると前のプロセスで書けなかった記録が報告になる`() {
        val counter = WriteFailedLedger(File(app.filesDir, "outbox/write-failed.bin")) {}
        counter.failed(Instant.parse("2026-09-08T02:10:00Z"))
        counter.failed(Instant.parse("2026-09-08T02:20:00Z"))
        val service = start()
        val d = service.ledgerForTest.drafts().single()
        assertEquals("write_failed", d.reason)
        assertEquals(2, d.count)
        assertTrue(WriteFailedLedger(File(app.filesDir, "outbox/write-failed.bin")) {}.peek().first.isEmpty())
    }

    /**
     * 置き場の読めない行は、見回りで「読めなかった」報告に数えられる。**数えは退避先の行数から取る**ので、
     * 見回りの前に立て直しても件数は消えない（review R21）。
     *
     * Scenario: 読めない行の件数が報告される
     */
    @Test
    fun `読めない行は見回りで報告に数えられ、立て直しても二重に数えない`() {
        val first = start()
        first.outboxForTest.add(fix("a"))
        val seg = File(app.filesDir, "outbox/records").listFiles { f -> f.name.endsWith(".jsonl") }!!.single()
        seg.appendText("壊れ1\n壊れ2\n")
        first.outboxForTest.snapshot() // 読み戻しで退避される（この時点では報告に足していない）
        // 見回りの前に立て直された
        val reborn = start()
        reborn.maintainForTest()
        val d = reborn.ledgerForTest.drafts().single { it.reason == "unreadable" }
        assertEquals(2, d.count)
        reborn.maintainForTest()
        assertEquals("同じ行を二重に数えた", 2, start().ledgerForTest.drafts().single { it.reason == "unreadable" }.count)
    }

    /**
     * 本番の配線で、常駐の通知に未送信の日数が出る（本人の決定 Q5）。
     *
     * Scenario: 常駐の通知に未送信の日数が出る
     */
    @Test
    fun `本番の配線で常駐の通知に未送信の日数が出る`() {
        val service = start()
        service.outboxForTest.add(fix("a"))
        service.clock.advance(12 * AgeClock.DAY_MS + 1_000)
        service.maintainForTest()
        val nm = app.getSystemService(android.app.NotificationManager::class.java)
        val text = org.robolectric.Shadows.shadowOf(nm).getNotification(LocationService.NOTIFICATION_ID)
            ?.extras?.getCharSequence(android.app.Notification.EXTRA_TEXT)?.toString()
        // **本文はソースの数に従う**（ST06 / tasks 5.4）。ST04 の「未送信の日数」はそのまま後ろに付く
        assertEquals("${ongoingBaseText(SourceCadence.entries.size)} · 未送信 12 日", text)
    }

    private val notifications: android.app.NotificationManager
        get() = app.getSystemService(android.app.NotificationManager::class.java)

    // Scenario: 更新すると前の版の「上限が近い」知らせの通知チャネルが無くなる
    @Test
    fun `前の版の retention の通知チャネルは起動すると消え、サーバに届いていない記録の通知チャネルが音つきで出来る`() {
        notifications.createNotificationChannel(
            android.app.NotificationChannel("retention", "未送信の保持", android.app.NotificationManager.IMPORTANCE_DEFAULT),
        )
        assertTrue(notifications.notificationChannels.any { it.id == "retention" })

        start()

        assertFalse(notifications.notificationChannels.any { it.id == "retention" })
        val channel = notifications.getNotificationChannel(UndeliveredNotifier.CHANNEL)
        assertEquals("サーバに届いていない記録", channel.name.toString())
        assertEquals(android.app.NotificationManager.IMPORTANCE_DEFAULT, channel.importance)
    }

    @Test
    fun `起動すると 83 日の知らせを出したことを記録したファイルが無くなる`() {
        val mark = File(app.filesDir, "outbox/retention-alerted")
        mark.parentFile!!.mkdirs()
        mark.writeText("83")

        start()

        assertFalse(mark.exists())
    }

    /**
     * 本番の配線: サーバの更新を待っている間は「サーバに届いていません」を出さない（ST50）。
     * 待ちの写し（再起動の後で、まだ確かめていない状態）を `LocationService` が読んで知らせの理由に渡していることを見る。
     * 待っていないとき（対照）は同じ条件で出る。
     */
    @Test
    fun `本番の配線で、更新待ちの写しがあると届いていませんは出ず、無ければ出る`() {
        shadowOf(app).grantPermissions(android.Manifest.permission.POST_NOTIFICATIONS)
        RetentionPolicy.overrideForTest(RetentionPolicy(activeFromHour = 0, activeUntilHour = 24))
        try {
            val control = start()
            control.outboxForTest.add(fix("a"))
            control.clock.advance(2 * AgeClock.DAY_MS)
            control.maintainForTest()
            assertNotNull(
                "対照: 待っていなければ出る",
                shadowOf(notifications).getNotification(UndeliveredNotifier.NOTIFICATION_ID)
            )
            notifications.cancel(UndeliveredNotifier.NOTIFICATION_ID)
            File(app.filesDir, "outbox/undelivered-on").delete()
            File(app.filesDir, "undelivered-on").delete()

            ContractWaitStore(app.getSharedPreferences(ContractWaitStore.PREFS, android.content.Context.MODE_PRIVATE)).notice =
                ContractNotice(onlyUnreadable = false, days = 2)
            val waiting = start()
            waiting.clock.advance(2 * AgeClock.DAY_MS)
            waiting.maintainForTest()
            assertNull("更新待ちの間は出ない", shadowOf(notifications).getNotification(UndeliveredNotifier.NOTIFICATION_ID))
        } finally {
            RetentionPolicy.clearOverrideForTest()
        }
    }
}

/** その場で回す executor。試験だけが使う。 */
class DirectExecutorService : java.util.concurrent.AbstractExecutorService() {
    private var down = false
    override fun execute(command: Runnable) = command.run()
    override fun shutdown() {
        down = true
    }
    override fun shutdownNow(): MutableList<Runnable> = mutableListOf<Runnable>().also { down = true }
    override fun isShutdown() = down
    override fun isTerminated() = down
    override fun awaitTermination(timeout: Long, unit: java.util.concurrent.TimeUnit) = true
}
