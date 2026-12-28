// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import java.io.File
import java.time.Instant
import java.time.ZoneId

/**
 * Task 3 の試験の足場（取得の契機を 1 つずつ回す）。
 *
 * **時計は本物の [AgeClock] を通す** —— 単調な経過を偽の値で作ると、3.3 の
 * 「時計が飛んでいる間は取り直さない」が試験の中だけの算術になる。
 * [advance] は壁時計と単調時計を一緒に進め（飛んでいない）、
 * [jumpWall] は壁時計だけを飛ばす（端末の時刻が変わった）。
 */
class UsageTestEnv(
    val dir: File,
    val source: UsageSource,
    /** 取得時点の端末の地域（design D7）。契機のあいだに変えられる */
    var zone: ZoneId = ZoneId.of("Asia/Tokyo"),
    /** 取得時点に解決したアプリの表示名。契機のあいだに変えられる（アプリの更新・言語の変更） */
    var label: String? = "例のアプリ",
) {
    val lines: MutableList<String> = mutableListOf()
    private val log: (String) -> Unit = { lines += it }
    val clock: FakeDeviceClock = FakeDeviceClock(wall = Instant.parse("2026-05-20T09:00:00Z").toEpochMilli())

    /** 経過の置き場（[AgeClock] が書くファイル）。**作り直せる**ようにここに名前を持つ */
    private val ageFile: File = File(dir, "age-clock.txt")

    /** 単調な経過。**[resetAgeClock] で作り直せる**（置き場が読めなくなった端末を作るため） */
    var age: AgeClock = AgeClock(clock, ageFile, log)

    /**
     * 記録の未送信。**[restart] を挟めば差し替えられる**（置き場が書けない端末を作るため）。
     * 置き場は `dir/outbox`（[dir] の子フォルダ。[dir] を列挙する試験はこれも拾う）
     */
    var outbox: Outbox<IngestRequest> = testOutbox(File(dir, "outbox"))
    private var ids = 0
    private var current: AppUsageSourceAdapter? = null

    /** 止める時間の控え（issue #612）。[clock] を共有する */
    val pauses = PauseStore(File(dir, "pauses.json"), clock)

    /** いまの端末の壁時計。親が窓を組み立てるのに使う値そのもの */
    val now: Instant get() = Instant.ofEpochMilli(clock.wall)

    /** 保存された窓の終わり（試験が直接読む）。まだ 1 度も取れていなければ null */
    fun savedEnd(): Instant? = newStore().load()?.end

    private fun newStore() =
        UsageWindowStore(usageWindowFile(dir, APP_USAGE_LOGICAL_SOURCE), APP_USAGE_LOGICAL_SOURCE, log)

    /** いま走っているソース。[restart] を挟むまで同じもの */
    fun adapter(): AppUsageSourceAdapter = current ?: AppUsageSourceAdapter(
        source = source,
        outbox = outbox,
        windowStore = newStore(),
        labels = { label },
        userId = { "user-1" },
        deviceId = "device-1",
        zone = { zone },
        age = { age.now() },
        discardedMs = { age.discardedMs() },
        newId = { "r${ids++}" },
        capabilityOf = { Capability.of(permission = true, sensor = true, network = true) },
        log = log,
        pauses = pauses,
    ).also { current = it }

    /**
     * 置き場に 1 件も書けない未送信に差し替える（`mkdirs` が通らない道に置く。
     * `WriteFailedTest` と同じ形）。**端末の空きが尽きた状態**を作るため。
     */
    fun blockOutbox() {
        val blocked = File(dir, "blocked-${System.nanoTime()}").apply { writeText("ディレクトリではない") }
        outbox = Outbox(
            SegmentStore(File(blocked, "records"), IngestRequest.serializer(), File(dir, "unreadable.jsonl"), log),
            age = { age.now() },
        )
    }

    /**
     * 経過の置き場が読めなくなって**新品から数え直す**（`AgeClock` の `age_clock_unreadable` の経路）。
     *
     * 端末の時計は 1 秒も飛んでいない —— 飛んだのは**こちらの数え**のほうで、
     * 窓の印が持っている経過（`mark.ageMs`）だけが取り残される。
     */
    fun resetAgeClock() {
        ageFile.writeText("broken")
        age = AgeClock(clock, ageFile, log)
        restart()
    }

    /** 収集が止まって、また始まる（プロセスが作り直される）。 */
    fun restart() {
        current?.stop()
        current = null
    }

    /**
     * 取得の契機が 1 回来た。**親（`LocationService`）が渡す窓と同じ形**で呼ぶ ——
     * 位置は `CollectionWindow(now - intervalMs, now)` を渡している。
     */
    fun collect(): CollectionResult =
        adapter().collect(CollectionWindow(now.minusMillis(USAGE_INTERVAL_MS), now))

    /** 眠らずに `ms` 経った（壁時計と単調時計が一緒に進む＝時計は飛んでいない）。 */
    fun advance(ms: Long) = clock.advance(ms)

    /** 端末の時刻だけが `ms` 飛んだ（単調な経過はそのまま）。 */
    fun jumpWall(ms: Long) {
        clock.wall += ms
    }

    /** 未送信に積まれた記録。 */
    fun records(): List<IngestRequest> = outbox.snapshot()
}

/** 記録の `payload` の 1 欄を読む（無ければ null）。 */
fun IngestRequest.payloadText(key: String): String? =
    (payload[key] as? kotlinx.serialization.json.JsonPrimitive)?.content

/** 記録の `raw` を読み解いた 1 欄（無ければ null）。 */
fun IngestRequest.rawText(key: String): String? =
    ((ingestJson.parseToJsonElement(raw) as kotlinx.serialization.json.JsonObject)[key]
        as? kotlinx.serialization.json.JsonPrimitive)?.content

/** 取得元が返す 1 件（欄を全部埋めた形）。 */
fun fullUsageEvent(
    at: String,
    configuration: android.content.res.Configuration? = null,
): UsageEventSnapshot = UsageEventSnapshot(
    packageName = "dev.ashiato.example",
    className = "dev.ashiato.example.MainActivity",
    eventType = 7,
    at = Instant.parse(at),
    configuration = configuration,
    shortcutId = "shortcut-1",
    interactionAction = "android.intent.action.VIEW",
    interactionCategory = "android.intent.category.DEFAULT",
    standbyBucket = 20,
)
