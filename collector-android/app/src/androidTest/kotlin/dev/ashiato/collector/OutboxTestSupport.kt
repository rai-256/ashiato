// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.Context
import android.location.Location
import android.os.SystemClock
import androidx.test.platform.app.InstrumentationRegistry
import com.google.android.gms.location.LocationServices
import com.google.android.gms.tasks.Tasks
import java.io.BufferedReader
import java.io.File
import java.net.ServerSocket
import java.net.Socket
import java.time.Instant
import java.time.ZoneId
import java.util.Collections
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong

/** 溜まりの試験（`RetentionInstrumentedTest` / `Ch33LargeBacklogInstrumentedTest`）が共有する足場。 */

fun testIngestFix(id: String, at: Instant) =
    testFix(
        35.681236,
        139.767125,
        10f,
        at
    ).toIngestRequest(id, "00000000-0000-0000-0000-000000000000", "device-1", ZoneId.of("Asia/Tokyo"))

/**
 * 区切りを直に置く（1 本 1 MB。本番の `SegmentStore` と同じ行の形）。積んでからの経過は 0（捨てない）。
 * 記録は `days` 日前から 1 分おきに `n` 件。
 */
fun placeBacklogRecords(outboxDir: File, n: Int, days: Long) {
    val dir = File(outboxDir, "records").apply { mkdirs() }
    val start = Instant.now().minusSeconds(days * 24 * 3600)
    var seq = 0
    var written = 0L
    var out = File(dir, "%012d.jsonl".format(seq)).bufferedWriter()
    for (i in 0 until n) {
        val line = "{\"enq\":0,\"item\":${ingestJson.encodeToString(
            IngestRequest.serializer(),
            testIngestFix("backlog-$i", start.plusSeconds(60L * i))
        )}}\n"
        if (written + line.length > SegmentStore.SEGMENT_BYTES) {
            out.close()
            seq++
            written = 0
            out = File(dir, "%012d.jsonl".format(seq)).bufferedWriter()
        }
        out.write(line)
        written += line.length
    }
    out.close()
}

/** 最も新しい区切りに `needle` があるか（**全件を読まない**）。 */
fun outboxTailContains(outboxDir: File, needle: String): Boolean {
    val last = File(outboxDir, "records").listFiles { f -> f.name.endsWith(".jsonl") }?.maxByOrNull {
        it.name
    } ?: return false
    return last.readText().contains(needle)
}

/**
 * シェルの命令を投げて**終わるまで待つ**。`executeShellCommand` は非同期で、出力を閉じるだけでは待たない ——
 * `appops set … allow` の直後に偽装位置を有効にすると、前の試験の `deny` と行き違って
 * `SecurityException: Caller must be selected as the mock location app` になった（CI の実測）。
 */
fun shellAndWait(cmd: String) {
    val fd = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(cmd)
    android.os.ParcelFileDescriptor.AutoCloseInputStream(fd).use { it.readBytes() }
}

class MockLocationClient(context: Context) {
    val client = LocationServices.getFusedLocationProviderClient(context)

    fun inject(lat: Double, lon: Double) {
        val loc = Location("fused").apply {
            latitude = lat
            longitude = lon
            accuracy = 10f
            time = System.currentTimeMillis()
            elapsedRealtimeNanos = SystemClock.elapsedRealtimeNanos()
        }
        runCatching { Tasks.await(client.setMockLocation(loc), 30, TimeUnit.SECONDS) }
    }
}

fun enableMockLocations(context: Context): MockLocationClient {
    shellAndWait("appops set ${context.packageName} android:mock_location allow")
    val c = MockLocationClient(context)
    // 許可が反映されるまで少し掛かることがあるので、断られたら数回だけ当たり直す
    var lastError: Throwable? = null
    repeat(5) {
        val ok = runCatching { Tasks.await(c.client.setMockMode(true), 30, TimeUnit.SECONDS) }
            .onFailure { lastError = it }.isSuccess
        if (ok) return c
        Thread.sleep(1_000)
    }
    throw AssertionError("偽装位置を有効にできない", lastError)
}

fun disableMockLocations(context: Context) {
    runCatching {
        Tasks.await(LocationServices.getFusedLocationProviderClient(context).setMockMode(false), 30, TimeUnit.SECONDS)
    }
    shellAndWait("appops set ${context.packageName} android:mock_location deny")
}

fun waitUntilTrue(timeoutMs: Long, check: () -> Boolean): Boolean {
    val deadline = System.currentTimeMillis() + timeoutMs
    while (System.currentTimeMillis() < deadline) {
        if (check()) return true
        Thread.sleep(2_000)
    }
    return check()
}

/**
 * 端末の中の偽のサーバ。**`/ingest` `/heartbeat` `/drops` を全部受け付け**、`/contract` にはいまの版で答え、届いた記録を数える。
 *
 * 試験は端末の同じプロセスで走るので、ここで溜めた量は収集アプリ自身の記憶の負荷になる。
 * 大量に届く試験は `keepIds = false` にして識別子を持たない（件数 `deliveredCount` だけ数える）。
 * 届いた時刻は、サーバを開いた後に生まれた記録（＝試験が積んだ新しい記録）の分だけ覚える。
 */
class FakeIngestServer(private val keepIds: Boolean = true) : AutoCloseable {
    private val socket = ServerSocket(0)
    private val openedAt = System.currentTimeMillis()
    val port: Int get() = socket.localPort
    val ingestIds: MutableSet<String> = Collections.synchronizedSet(HashSet())
    val deliveredCount = AtomicInteger(0)
    val dropCount = AtomicInteger(0)
    val newestEventMs = AtomicLong(0)
    private val newArrivals = Collections.synchronizedList(ArrayList<Pair<Long, Long>>())

    private val idPattern = Regex("\"id\":\"([^\"]+)\"")
    private val eventPattern = Regex("\"event_time\":\"([^\"]+)\"")

    init {
        Thread {
            while (!socket.isClosed) {
                val s = runCatching { socket.accept() }.getOrNull() ?: break
                Thread { handle(s) }.apply {
                    isDaemon = true
                    start()
                }
            }
        }.apply {
            isDaemon = true
            start()
        }
    }

    /** `after` 以降に生まれた記録が最初に届いた時刻。`after` はサーバを開いた後でなければならない。 */
    fun firstNewArrivalMs(after: Long): Long {
        require(after >= openedAt) { "after はサーバを開いた後の時刻" }
        return synchronized(newArrivals) { newArrivals.filter { it.first >= after }.minOfOrNull { it.second } } ?: -1
    }

    private fun handle(s: Socket): Unit = s.use {
        val reader = s.getInputStream().bufferedReader(Charsets.UTF_8)
        val requestLine = reader.readLine() ?: return@use
        val body = readExactly(reader, readContentLength(reader))
        val path = requestLine.split(" ").getOrElse(1) { "" }
        val idCount = idPattern.findAll(body).count()
        when (path) {
            "/ingest" -> recordIngest(body, idCount)
            "/drops" -> dropCount.addAndGet(idCount)
        }
        writeReply(s, replyFor(path, idCount).toByteArray(Charsets.UTF_8))
    }

    /** 見出しを空行まで読み、`Content-Length` を返す（無ければ 0） */
    private fun readContentLength(reader: BufferedReader): Int {
        var len = 0
        var line = reader.readLine()
        while (!line.isNullOrEmpty()) {
            val parts = line.split(":", limit = 2)
            if (parts[0].trim().equals("content-length", ignoreCase = true)) len = parts[1].trim().toInt()
            line = reader.readLine()
        }
        return len
    }

    private fun recordIngest(body: String, idCount: Int) {
        val now = System.currentTimeMillis()
        deliveredCount.addAndGet(idCount)
        if (keepIds) ingestIds += idPattern.findAll(body).map { m -> m.groupValues[1] }
        for (m in eventPattern.findAll(body)) {
            val t = Instant.parse(m.groupValues[1]).toEpochMilli()
            newestEventMs.accumulateAndGet(t) { a, b -> maxOf(a, b) }
            if (t >= openedAt) newArrivals += t to now
        }
    }

    private fun writeReply(s: Socket, reply: ByteArray) {
        val head = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n" +
            "Content-Length: ${reply.size}\r\nConnection: close\r\n\r\n"
        try {
            s.getOutputStream().apply {
                write(head.toByteArray())
                write(reply)
                flush()
            }
        } catch (_: java.net.SocketException) {
            // 大量送信中に client が timeout で閉じても、偽サーバの handler から試験プロセスを落とさない。
        }
    }

    private fun replyFor(path: String, idCount: Int): String =
        // 送る契機の頭の `GET /contract`（ST50 / D9）にはいまの版で答える。答えないと版が分からず何も送らない
        if (path.startsWith("/contract")) {
            """{"contract_version":$CONTRACT_VERSION}"""
        } else {
            (0 until idCount).joinToString(
                ",",
                "[",
                "]"
            ) { """{"id":null,"duplicate":false,"accepted":true,"error":null}""" }
        }

    private fun readExactly(reader: BufferedReader, len: Int): String {
        // 本文は ASCII（位置の記録と生存信号・破棄の報告の欄は英数字）なので、文字数とバイト数が一致する
        val buf = CharArray(len)
        var read = 0
        while (read < len) {
            val n = reader.read(buf, read, len - read)
            if (n < 0) break
            read += n
        }
        return String(buf, 0, read)
    }

    override fun close() {
        socket.close()
    }
}
