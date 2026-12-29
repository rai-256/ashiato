// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.EncodeDefault
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.security.MessageDigest
import java.time.Duration
import java.time.Instant
import java.util.UUID

/** 原本の送り待ちの台帳の名前（`media/` の下。design D8）。 */
const val ORIGINALS_FILE: String = "originals.jsonl"

/** 収集がその項目を見つけた時刻より、保存の時刻がこれ以上前なら過去ぶん（design D8（仮）/ Q9）。 */
val BACKLOG_AGE: Duration = Duration.ofHours(BACKLOG_HOURS)

private const val BACKLOG_HOURS = 24L

/** 記録の送り待ちの印: 記録がまだ受理されていない */
const val ORIGINAL_AWAITING_RECORD: String = "awaiting_record"

/** 記録が受理された（重複を含む）。原本を送ってよい */
const val ORIGINAL_READY: String = "ready"

/**
 * 原本の送り待ちの 1 行（design D8）。1 行は数百バイトで、**未送信の置き場に入らず、空きが足りないときに捨てる対象にもならない**（Q4）。
 *
 * D8 の列に [recordId]（送った記録の識別子）・[dateAdded]・[missingSince] を足してある。
 * 記録が破棄された・断られたときに「どの行か」を引くのと、過去ぶんを保存の新しい順に並べるのと、
 * 最初の 409 から 7 日を数えるのに要る。
 */
@Serializable
data class OriginalEntry(
    val sha256: String,
    val volume: String,
    @SerialName("media_id") val mediaId: Long,
    val source: String,
    val size: Long,
    val backlog: Boolean,
    /** `DATE_ADDED`（秒）。過去ぶんどうしの並び */
    @SerialName("date_added") val dateAdded: Long,
    /** 積んだ時刻（エポックミリ秒）。新しいものの並び */
    @SerialName("queued_at") val queuedAt: Long,
    val state: String,
    @SerialName("record_id") val recordId: String,
    /** 最初に `409 record_missing` と返された時刻（エポックミリ秒）。返されていなければ null */
    @SerialName("missing_since") val missingSince: Long? = null,
    /**
     * 結びついた記録を積んだ時の契約の版（ST50 / D1）。**既定は 1**（版を持たない前の形の行）。
     * [OriginalLedger.queue] が記録を積む時の版を写し、S-01 が受け付ける版より新しい行は送らない
     */
    @SerialName("contract_version") val contractVersion: Int = 1,
    /** 前の記録はもう受理されていて、同じ中身の新しい記録を待っている（[OriginalLedger.queue] の `renew`。issue #612） */
    @SerialName("record_accepted") val recordAccepted: Boolean = false,
)

/**
 * 原本の送り待ちの台帳（`media/originals.jsonl`。design D8）。
 *
 * - 画像・動画の記録を未送信に積む前に `awaiting_record`、送信の結果で受理（重複を含む）と分かったら `ready`
 * - **`Retention` の対象にしない** —— 記録の置き場とは別のファイルで、保持の上限をかけるコードがここを見ない
 * - **足す（[queue]）は 1 行の追記**、それ以外（`ready`・消す・409 の時刻）は全体を書いてから差し替える
 *   （途中で落ちても前の版が残る）。書けなければメモリの変更を戻す。読み込みは後の行が勝つので、
 *   追記で重なった古い版は次の全体の書き直しで消える。足すたびに全体を書き直すと、初回の 1 万枚で
 *   書き込みが件数の 2 乗で増える（R6）
 * - 読めない行は捨てて続ける（失うのは 1 行の送り待ちで、写真そのものは端末にある）。追記の途中で落ちて
 *   切れた最後の行もここで捨てる —— 読み手は記録を積む前に行を足すので、切れた行の記録は積まれておらず、
 *   印も進んでいない（次の契機で足し直す）
 *
 * 1 つの内容ハッシュに 1 行（同じ中身の別名は記録が 1 件のままなので、行も 1 つ）。
 */
class OriginalLedger(
    private val file: File,
    private val log: (String) -> Unit = {},
    /** いまの送信契約の版（記録を積む `Outbox` と同じ値。試験だけが差し替える） */
    private val contractVersion: () -> Int = { CONTRACT_VERSION },
) {
    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
    }
    private val rows = LinkedHashMap<String, OriginalEntry>()

    init {
        load()
    }

    private fun load() {
        if (!file.exists()) return
        try {
            file.forEachLine { line ->
                if (line.isBlank()) return@forEachLine
                try {
                    val entry = json.decodeFromString(OriginalEntry.serializer(), line)
                    rows[entry.sha256] = entry
                } catch (_: IllegalArgumentException) {
                    log(Telemetry.line("original_ledger_line_unreadable", source = null))
                }
            }
        } catch (e: IOException) {
            log(Telemetry.line("original_ledger_unreadable", source = null, error = e.javaClass.simpleName))
        }
    }

    /** 全部の行（試験と診断のため）。 */
    @Synchronized
    fun all(): List<OriginalEntry> = rows.values.toList()

    @Synchronized
    fun get(sha256: String): OriginalEntry? = rows[sha256]

    /** 送ってよい行（記録が受理された）。順は呼び手（送り手）が決める。 */
    @Synchronized
    fun ready(): List<OriginalEntry> = rows.values.filter { it.state == ORIGINAL_READY }

    /**
     * 画像の記録を未送信に積む前に、原本の送り待ちを足す（1 行の追記）。保存できたか。
     * 同じ内容ハッシュの行がすでにあれば、新しい記録に付け替えるだけ（記録だけを送り直す更新。原本は 1 つ）。
     * 付け替えでは読む場所（`volume` / `media_id`）も新しい項目に移す —— 動かした・番号が振り直された後に古い番号を
     * 開くと読めずに `vanished` になり、端末にある原本が二度と送られない（review/code.md R20）。
     *
     * [renew] が真（中身が同じでも別の新しい記録）なら、送ってよい行も新しい記録が受理されるまで待たせる（issue #612 の取り決め 10）。
     * 前の記録が止めた時間の物だと、先に `HEAD` で聞いた S-01 が「受け取り済み」と答え、新しい記録の原本が送られない。
     */
    @Synchronized
    fun queue(entry: OriginalEntry, renew: Boolean = false): Boolean {
        val existing = rows[entry.sha256]
        val next = when (existing) {
            null -> entry.copy(contractVersion = contractVersion())
            else -> {
                val renewed = renew && existing.state == ORIGINAL_READY
                val relinked = existing.state == ORIGINAL_AWAITING_RECORD || renewed
                existing.copy(
                    state = if (renewed) ORIGINAL_AWAITING_RECORD else existing.state,
                    recordAccepted = existing.recordAccepted || renewed,
                    volume = entry.volume,
                    mediaId = entry.mediaId,
                    recordId = if (relinked) entry.recordId else existing.recordId,
                    // 新しい記録に付け替わるとき、版もその記録を積む時の版にする（付け替えない行は積んだ時のまま）
                    contractVersion = if (relinked && entry.recordId != existing.recordId) {
                        contractVersion()
                    } else {
                        existing.contractVersion
                    },
                ).takeIf { it != existing }
            }
        }
        val saved = next == null || write(added = next)
        if (saved && next != null) rows[entry.sha256] = next
        return saved
    }

    /** 受理された記録の原本を、送ってよい状態にする。保存できたか。 */
    @Synchronized
    fun markReady(shas: Collection<String>): Boolean = change {
        for (sha in shas) {
            val row = rows[sha]
            if (row?.state == ORIGINAL_AWAITING_RECORD) {
                rows[sha] = row.copy(state = ORIGINAL_READY, recordAccepted = false)
            }
        }
    }

    /** 最初の 409 の時刻を残す（すでにあれば変えない）。 */
    @Synchronized
    fun markMissingSince(sha256: String, atMs: Long): Boolean = change {
        rows[sha256]?.takeIf { it.missingSince == null }?.let { rows[sha256] = it.copy(missingSince = atMs) }
    }

    /** 最初の 409 の時刻を消す（記録が未送信に残っていて、数え直すとき。D10（仮））。 */
    @Synchronized
    fun clearMissingSince(sha256: String): Boolean = change {
        rows[sha256]?.takeIf { it.missingSince != null }?.let { rows[sha256] = it.copy(missingSince = null) }
    }

    /** 行を消す。消せたか（行が無ければ真）。 */
    @Synchronized
    fun removeAll(shas: Collection<String>): Boolean = change { shas.forEach { rows.remove(it) } }

    /**
     * 変更を適用して保存する。保存できなければ変更を戻す（メモリと台帳を食い違わせない）。
     * 送り手はこの戻りで「次に何をするか」を決める。
     */
    private fun change(apply: () -> Unit): Boolean {
        val before = LinkedHashMap(rows)
        apply()
        val saved = before == rows || write()
        if (!saved) {
            rows.clear()
            rows.putAll(before)
        }
        return saved
    }

    /**
     * [added] があれば 1 行の追記、無ければ全体を書いてから差し替える。追記は、前の追記が途中で切れていたら
     * （最後に改行が無い）改行から始め、新しい行を切れた行に繋げない。
     */
    private fun write(added: OriginalEntry? = null): Boolean = try {
        file.parentFile?.mkdirs()
        if (added == null) {
            val tmp = File(file.parentFile, "${file.name}.tmp")
            tmp.writeText(rows.values.joinToString("") { json.encodeToString(OriginalEntry.serializer(), it) + "\n" })
            if (!tmp.renameTo(file)) throw IOException("rename")
        } else {
            val line = json.encodeToString(OriginalEntry.serializer(), added) + "\n"
            val torn = file.isFile && file.length() > 0 && RandomAccessFile(file, "r").use { raf ->
                raf.seek(raf.length() - 1)
                raf.read() != '\n'.code
            }
            FileOutputStream(file, true).use { it.write((if (torn) "\n$line" else line).toByteArray(Charsets.UTF_8)) }
        }
        true
    } catch (e: IOException) {
        log(Telemetry.line("original_ledger_write_failed", source = null, error = e.javaClass.simpleName))
        false
    }
}

/** 原本の欠けの理由（`crates/server` の `POST /media/missing` と同じ語。design D11）。 */
enum class OriginalMissingReason(val wire: String) {
    VANISHED("vanished"),
    CHANGED("changed"),
    UNREADABLE("unreadable"),
    TOO_LARGE("too_large"),
    RECORD_DROPPED("record_dropped"),
    RECORD_REJECTED("record_rejected"),
    RECORD_MISSING("record_missing"),
}

/**
 * 原本の欠けの報告 1 件（design D11）。**`DropReport` と同じく未送信の置き場に乗せて送る**が、
 * 空きが足りないときに捨てる対象になる記録の置き場とは別の置き場に置く（R6。生存信号・破棄の報告と同じ扱い）。
 * 位置・ファイル名・原文を持たない（内容ハッシュと理由だけ）。
 */
@Serializable
data class MediaMissingReport(
    override val id: String,
    @SerialName("user_id") val userId: String,
    @SerialName("device_id") val deviceId: String,
    @SerialName("logical_source") override val logicalSource: String,
    val sha256: String,
    val reason: String,
    @SerialName("noticed_at") val noticedAt: String,
    /** 欠けを報告した収集アプリの版（ST49 / design D13）。`Outbox.add` が積むときに書く。無ければ欄ごと送らない */
    @OptIn(ExperimentalSerializationApi::class)
    @EncodeDefault(EncodeDefault.Mode.NEVER)
    @SerialName("client_version") val clientVersion: String? = null,
    /** 積んだ時の契約の版（ST50 / D1）。**既定は 1** —— 版を持たない行は版 1。積む時に `Outbox.add` が焼き込む */
    @SerialName("contract_version") override val contractVersion: Int = 1,
) : Outboxable {
    override fun withContractVersion(version: Int): MediaMissingReport = copy(contractVersion = version)
}

/** 原本の欠けを報告の置き場に積む。 */
class OriginalMissingReporter(
    private val outbox: Outbox<MediaMissingReport>,
    private val userId: () -> String,
    private val deviceId: String,
    private val now: () -> Instant,
    private val log: (String) -> Unit = {},
) {
    /**
     * 積む。積めなくても `Outbox.add` はメモリに持つので、呼び手は台帳の行を消してよい
     * （積めなかったことはログに種別だけ残す）。
     *
     * 識別子は利用者・ソース・内容ハッシュ・理由から決まる（[mediaMissingId]）。報告してから行を消せなかった回は
     * 次の回に同じ報告を積み直すが、識別子が同じなので S-01 は重複として畳み、欠けを二重に数えない（R11）。
     */
    fun report(entry: OriginalEntry, reason: OriginalMissingReason) {
        val user = userId()
        val report = MediaMissingReport(
            id = mediaMissingId(user, entry.source, entry.sha256, reason),
            userId = user,
            deviceId = deviceId,
            logicalSource = entry.source,
            sha256 = entry.sha256,
            reason = reason.wire,
            noticedAt = now().toString(),
        )
        if (!outbox.add(report)) log(Telemetry.line("original_missing_not_persisted", source = entry.source, count = 1))
    }
}

/** 原本の欠けの報告の識別子の名前空間（UUID v5。値は変えない —— 変えると送り直しが重複として畳まれない）。 */
val MEDIA_MISSING_ID_NAMESPACE: UUID = UUID.fromString("6f0d5c1e-3b8a-5d2f-9c41-7a2e8b9d0f13")

private const val UUID_VERSION_5 = 0x50
private const val UUID_VERSION_MASK = 0x0f
private const val UUID_VARIANT_RFC4122 = 0x80
private const val UUID_VARIANT_MASK = 0x3f
private const val UUID_VERSION_BYTE = 6
private const val UUID_VARIANT_BYTE = 8
private const val UUID_BYTES = 16

/**
 * 原本の欠けの報告の識別子（UUID v5）。利用者・ソース・内容ハッシュ・理由が同じなら同じ値（S-01 の重複の判定と同じ欄）。
 * 時刻と端末は入れない —— 入れると報告し直すたびに別の欠けとして数えられる。
 */
fun mediaMissingId(userId: String, logicalSource: String, sha256: String, reason: OriginalMissingReason): String {
    val namespace = ByteBuffer.allocate(UUID_BYTES)
        .putLong(MEDIA_MISSING_ID_NAMESPACE.mostSignificantBits)
        .putLong(MEDIA_MISSING_ID_NAMESPACE.leastSignificantBits)
        .array()
    val digest = MessageDigest.getInstance("SHA-1")
    digest.update(namespace)
    digest.update("$userId\n$logicalSource\n$sha256\n${reason.wire}".toByteArray(Charsets.UTF_8))
    val h = digest.digest()
    h[UUID_VERSION_BYTE] = (h[UUID_VERSION_BYTE].toInt() and UUID_VERSION_MASK or UUID_VERSION_5).toByte()
    h[UUID_VARIANT_BYTE] = (h[UUID_VARIANT_BYTE].toInt() and UUID_VARIANT_MASK or UUID_VARIANT_RFC4122).toByte()
    val words = ByteBuffer.wrap(h, 0, UUID_BYTES)
    return UUID(words.long, words.long).toString()
}

/** 記録の送信の結果を受ける口（`Sender`）。 */
interface SendListener<T> {
    /** 受理された（重複を含む）項目。未送信から取り除く前に呼ぶ。処理できなかったら false（`Sender` は取り除かず、次の契機で再び呼ぶ） */
    fun accepted(items: List<T>): Boolean

    /** 恒久的に断られて未送信から取り除く項目。処理できなかったら false（取り除かない） */
    fun rejectedForGood(items: List<T>): Boolean

    /** 受理されたが、止めた時間の記録なので入らなかった項目（issue #612）。処理できなかったら false */
    fun stopped(items: List<T>): Boolean = accepted(items)
}

/** [link] に加えて、S-01 が止めた時間の物として入れなかった記録を控えに覚える。書けなければ未送信から取り除かせない。 */
class PausedRecordLink(
    private val link: SendListener<IngestRequest>,
    private val pauses: PauseStore,
) : SendListener<IngestRequest> by link {
    override fun stopped(items: List<IngestRequest>): Boolean =
        items.isEmpty() || (runCatching { pauses.notStored(items) }.isSuccess && link.stopped(items))
}

/**
 * 画像の記録と原本の送り待ちの結びつき（design D8）。
 *
 * - 記録が受理された → `ready`
 * - 記録が未送信の上限で破棄された（`Retention`）→ 行を消して `record_dropped`
 * - 記録が恒久的に断られた（`Sender`）→ 行を消して `record_rejected`
 *
 * 画像でも記録の種類が違うもの（消えた事実）は行を持たないので何もしない。
 * 破棄・拒否は**行がその記録に付いているとき**だけ（記録だけを送り直した新しい版が生きていれば、行はそちらに付け替わっている）。
 */
class OriginalRecordLink(
    private val ledger: OriginalLedger,
    private val reporter: OriginalMissingReporter,
) : SendListener<IngestRequest> {
    /**
     * 破棄を報告したが台帳に書けず消せなかった行（内容ハッシュ → その記録の識別子）。`Retention` は記録を捨て済みで
     * 知らせ直さないので、次に何かを知らされたときに消し直す（review/code.md R25）。報告は id が同じなので出し直さない
     */
    private val unremoved = LinkedHashMap<String, String>()

    @Synchronized
    override fun accepted(items: List<IngestRequest>): Boolean {
        retryUnremoved()
        val shas = items.mapNotNull(::imageSha)
        return shas.isEmpty() || ledger.markReady(shas)
    }

    @Synchronized
    override fun rejectedForGood(items: List<IngestRequest>): Boolean {
        retryUnremoved()
        return gone(items, OriginalMissingReason.RECORD_REJECTED)
    }

    /** 止めた時間の写真。**原本も送らない**（欠けではないので報告もしない）。前に受理された記録の原本は残す */
    @Synchronized
    override fun stopped(items: List<IngestRequest>): Boolean {
        retryUnremoved()
        return letGo(awaiting(items))
    }

    /** 記録が入らなかった行を外す。前に受理された記録の原本を待たせていた行なら、送ってよい状態に戻す */
    private fun letGo(rows: List<OriginalEntry>): Boolean {
        val (back, gone) = rows.partition { it.recordAccepted }
        return ledger.markReady(back.map { it.sha256 }) && ledger.removeAll(gone.map { it.sha256 })
    }

    /** `Retention` が破棄した記録。消せなかった行は覚えておき、次の知らせで消し直す */
    @Synchronized
    fun dropped(items: List<IngestRequest>): Boolean {
        retryUnremoved()
        val rows = awaiting(items)
        val removed = gone(items, OriginalMissingReason.RECORD_DROPPED)
        if (!removed) rows.filterNot { it.recordAccepted }.forEach { unremoved[it.sha256] = it.recordId }
        return removed
    }

    private fun retryUnremoved() {
        if (unremoved.isEmpty()) return
        // その後に別の記録へ付け替わった行（同じ中身を送り直した）は消さない
        val still = unremoved.filter { (sha, recordId) ->
            ledger.get(sha)?.let { it.state == ORIGINAL_AWAITING_RECORD && it.recordId == recordId } == true
        }
        if (ledger.removeAll(still.keys)) unremoved.clear()
    }

    private fun awaiting(items: List<IngestRequest>): List<OriginalEntry> = items.mapNotNull { item ->
        imageSha(item)?.let(ledger::get)?.takeIf { it.state == ORIGINAL_AWAITING_RECORD && it.recordId == item.id }
    }

    private fun gone(items: List<IngestRequest>, reason: OriginalMissingReason): Boolean {
        val rows = awaiting(items)
        rows.filterNot { it.recordAccepted }.forEach { reporter.report(it, reason) }
        return letGo(rows)
    }

    private fun imageSha(item: IngestRequest): String? = mediaSha(item)
}

/**
 * 原本を持つ記録（画像・動画）の内容ハッシュ。消えた事実など、原本を持たない記録は null。
 * 原本の送り待ちと [unsentMediaHashes] が同じ取り出しを使う（Task 7 F2。review/code.md R34）
 */
internal fun mediaSha(item: IngestRequest): String? {
    val isMedia = item.payload["kind"]?.jsonPrimitive?.content == "media"
    return if (isMedia) item.payload["sha256"]?.jsonPrimitive?.content else null
}

/**
 * 原本の送りに要る部品の組み立て（`LocationService` に置くと大きくなりすぎるので外に出した）。
 * 原本の欠けの報告の置き場は、記録の置き場とは別（上限の対象にしない。R6 / design D11）。
 */
class OriginalPipeline(
    val originals: OriginalLedger,
    val missingOutbox: Outbox<MediaMissingReport>,
    userId: () -> String,
    deviceId: String,
    log: (String) -> Unit,
) {
    val reporter = OriginalMissingReporter(
        missingOutbox,
        userId,
        deviceId,
        now = { Instant.now() },
        log = log,
    )

    /** 記録の送信の結果（受理・恒久的な拒否）と、記録の破棄（`Retention`）を原本の行に結ぶ */
    val link = OriginalRecordLink(originals, reporter)

    /** 原本の欠けの報告の送り手。断られても取り除かない（破棄の報告と同じ。生存信号と同じ扱い） */
    fun missingSender(
        transport: Transport,
        dates: ResponseDateCache?,
        log: (String) -> Unit,
        onOutcome: (Outcome) -> Unit = {},
    ): Sender<MediaMissingReport> =
        Sender(
            missingOutbox,
            transport,
            MediaMissingReport.serializer(),
            dropPermanentlyRejected = false,
            responseDates = dates,
            onOutcome = onOutcome,
            log = log,
        )

    fun uploader(
        source: OriginalSource,
        transport: OriginalTransport,
        env: OriginalEnvironment,
        log: (String) -> Unit,
        canSend: () -> Boolean = { true },
        onOutcome: (Outcome) -> Unit = {},
    ): OriginalUploader = OriginalUploader(
        originals,
        source,
        transport,
        reporter,
        env,
        log = log,
        canSend = canSend,
        onOutcome = onOutcome,
    )
}

/**
 * 端末の未送信に残っている、原本を持つ記録（画像・動画）の内容ハッシュの集合（CH33 D10（仮））。
 * 1 回の線形な流し読み（`Outbox.forEachItemComplete`）で、**全件をメモリに載せない**（持つのは内容ハッシュだけ）。
 * **読めない区切りがあって読み切れなかったら null**（欠けた集合を「全部」として返すと、読めない区切りの写真の記録を
 * 「未送信に無い」と取り違え、原本の送り待ちの 7 日の打ち切りが始まる。review/code.md R3）。
 */
fun unsentMediaHashes(records: Outbox<IngestRequest>): Set<String>? {
    val hashes = HashSet<String>()
    val complete = records.forEachItemComplete { item -> mediaSha(item)?.let(hashes::add) }
    return if (complete) hashes else null
}
