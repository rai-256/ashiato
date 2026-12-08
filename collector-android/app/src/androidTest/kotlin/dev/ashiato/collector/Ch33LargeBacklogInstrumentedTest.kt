// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.content.Context
import android.content.Intent
import android.location.Location
import android.os.SystemClock
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.rule.GrantPermissionRule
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
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * CH33 の D11（仮）の実測。上限が外れると溜まりは 90 日ぶんを超えうる。180 日ぶん（259,200 件）を未送信に置き、
 * 送り始めた直後に生まれた記録が届くまでの時間を測って、1 時間未満を確かめる（印なし。測るだけ）。
 * 超えたら試験が落ちる。それは D11（仮）の反転条件で、spec を破るので下流では直さず人間に返す。
 * 足場は `RetentionInstrumentedTest` と同じ形（相手は端末の中の 127.0.0.1 のサーバ）。
 */
@RunWith(AndroidJUnit4::class)
class Ch33LargeBacklogInstrumentedTest {
    @get:Rule
    val permissions: GrantPermissionRule = GrantPermissionRule.grant(
        Manifest.permission.ACCESS_FINE_LOCATION,
        Manifest.permission.ACCESS_COARSE_LOCATION,
        Manifest.permission.ACCESS_BACKGROUND_LOCATION,
        Manifest.permission.POST_NOTIFICATIONS,
        *mediaPermissionsToAsk(android.os.Build.VERSION.SDK_INT).toTypedArray(),
    )

    private val context: Context get() = ApplicationProvider.getApplicationContext()
    private val outboxDir get() = File(context.filesDir, LocationService.OUTBOX_DIR)
    private var server: FakeServer? = null

    @Before
    fun clean() {
        context.stopService(Intent(context, LocationService::class.java))
        outboxDir.deleteRecursively()
        File(context.filesDir, "outbox.jsonl").delete()
        File(context.filesDir, "heartbeat.jsonl").delete()
    }

    @After
    fun tearDown() {
        context.stopService(Intent(context, LocationService::class.java))
        Config.clearOverrideForTest()
        server?.close()
        runCatching {
            Tasks.await(
                LocationServices.getFusedLocationProviderClient(context).setMockMode(false),
                30,
                TimeUnit.SECONDS,
            )
        }
        shell("appops set ${context.packageName} android:mock_location deny")
        outboxDir.deleteRecursively()
    }

    @Test
    fun aNewRecordArrivesWithinAnHourBehindAHundredEightyDayBacklog() {
        placeRecords(259_200, 180)
        val fake = FakeServer().also { server = it }
        Config.overrideForTest("http://127.0.0.1:${fake.port}", "test-token-0123456789abcdef", "00000000-0000-0000-0000-000000000000")

        skipHealthPermissionStep(context)
        launchMainSkippingSetup().close()
        val client = mockLocations()

        // 送り始めの前から取得を続け、最初に積まれた記録の生まれた時刻から、届くまでを測る
        val injectedAt = System.currentTimeMillis()
        val arrived = waitUntil(61 * 60_000L) {
            client.inject(35.2, 139.2)
            fake.firstNewArrivalMs(injectedAt) >= 0
        }
        val lag = fake.firstNewArrivalMs(injectedAt) - injectedAt
        println("CH33-D11 lag_ms=$lag backlog_delivered=${fake.ingestIds.size}")
        assertTrue("新しい記録が 1 時間以内に届かなかった（届いた溜まり ${fake.ingestIds.size} 件）", arrived)
        assertTrue("新しい記録が届くまで $lag ms かかった", lag in 0 until 60 * 60_000L)
    }

    // ------------------------------------------------------------------ 足場

    private fun fix(id: String, at: Instant) =
        testFix(35.681236, 139.767125, 10f, at).toIngestRequest(id, "00000000-0000-0000-0000-000000000000", "device-1", ZoneId.of("Asia/Tokyo"))

    /** 区切りを直に置く（1 本 1 MB。本番の `SegmentStore` と同じ行の形）。積んでからの経過は 0（捨てない）。 */
    private fun placeRecords(n: Int, days: Long) {
        val dir = File(outboxDir, "records").apply { mkdirs() }
        val start = Instant.now().minusSeconds(days * 24 * 3600)
        var seq = 0
        var written = 0L
        var out = File(dir, "%012d.jsonl".format(seq)).bufferedWriter()
        for (i in 0 until n) {
            val line = "{\"enq\":0,\"item\":${ingestJson.encodeToString(IngestRequest.serializer(), fix("backlog-$i", start.plusSeconds(60L * i)))}}\n"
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
    private fun tailContains(needle: String): Boolean {
        val last = File(outboxDir, "records").listFiles { f -> f.name.endsWith(".jsonl") }?.maxByOrNull { it.name } ?: return false
        return last.readText().contains(needle)
    }

    /**
     * シェルの命令を投げて**終わるまで待つ**。`executeShellCommand` は非同期で、出力を閉じるだけでは待たない ——
     * `appops set … allow` の直後に偽装位置を有効にすると、前の試験の `deny` と行き違って
     * `SecurityException: Caller must be selected as the mock location app` になった（CI の実測）。
     */
    private fun shell(cmd: String) {
        val fd = InstrumentationRegistry.getInstrumentation().uiAutomation.executeShellCommand(cmd)
        android.os.ParcelFileDescriptor.AutoCloseInputStream(fd).use { it.readBytes() }
    }

    private inner class MockClient {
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

    private fun mockLocations(): MockClient {
        shell("appops set ${context.packageName} android:mock_location allow")
        val c = MockClient()
        // 許可が反映されるまで少し掛かることがあるので、断られたら数回だけ当たり直す
        var lastError: Throwable? = null
        for (attempt in 1..5) {
            val ok = runCatching { Tasks.await(c.client.setMockMode(true), 30, TimeUnit.SECONDS) }
                .onFailure { lastError = it }.isSuccess
            if (ok) return c
            Thread.sleep(1_000)
        }
        throw AssertionError("偽装位置を有効にできない", lastError)
    }

    private fun waitUntil(timeoutMs: Long, check: () -> Boolean): Boolean {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (System.currentTimeMillis() < deadline) {
            if (check()) return true
            Thread.sleep(2_000)
        }
        return check()
    }

    /** 1 分ずつ手で進める端末の時計（同じ起動のまま）。 */
    private class StepClock : DeviceClock {
        private var wall = System.currentTimeMillis()
        private var mono = 1_000L

        fun step(ms: Long) {
            wall += ms
            mono += ms
        }

        override fun wallMs() = wall

        override fun monoMs() = mono

        override fun bootCount(): Int? = 1
    }

    /**
     * 端末の中の偽のサーバ。**`/ingest` `/heartbeat` `/drops` を全部受け付け**、`/contract` にはいまの版で答え、届いた記録の識別子と出来事の時刻を覚える。
     */
    private class FakeServer : AutoCloseable {
        private val socket = ServerSocket(0)
        val port: Int get() = socket.localPort
        val ingestIds: MutableSet<String> = Collections.synchronizedSet(HashSet())
        val dropCount = AtomicInteger(0)
        val newestEventMs = java.util.concurrent.atomic.AtomicLong(0)
        private val arrivals = Collections.synchronizedList(ArrayList<Pair<Long, Long>>())

        private val idPattern = Regex("\"id\":\"([^\"]+)\"")
        private val eventPattern = Regex("\"event_time\":\"([^\"]+)\"")

        init {
            Thread {
                while (!socket.isClosed) {
                    val s = runCatching { socket.accept() }.getOrNull() ?: break
                    Thread { handle(s) }.apply { isDaemon = true; start() }
                }
            }.apply { isDaemon = true; start() }
        }

        /** `after` 以降に生まれた記録が最初に届いた時刻。 */
        fun firstNewArrivalMs(after: Long): Long =
            synchronized(arrivals) { arrivals.filter { it.first >= after }.minOfOrNull { it.second } } ?: -1

        private fun handle(s: Socket): Unit = s.use {
            val reader = s.getInputStream().bufferedReader(Charsets.UTF_8)
            val requestLine = reader.readLine() ?: return@use
            var len = 0
            while (true) {
                val line = reader.readLine() ?: break
                if (line.isEmpty()) break
                val parts = line.split(":", limit = 2)
                if (parts[0].trim().equals("content-length", ignoreCase = true)) len = parts[1].trim().toInt()
            }
            val body = readExactly(reader, len)
            val path = requestLine.split(" ").getOrElse(1) { "" }
            val ids = idPattern.findAll(body).map { m -> m.groupValues[1] }.toList()
            when (path) {
                "/ingest" -> {
                    val now = System.currentTimeMillis()
                    ingestIds += ids
                    for (m in eventPattern.findAll(body)) {
                        val t = Instant.parse(m.groupValues[1]).toEpochMilli()
                        newestEventMs.accumulateAndGet(t) { a, b -> maxOf(a, b) }
                        arrivals += t to now
                    }
                }
                "/drops" -> dropCount.addAndGet(ids.size)
            }
            val reply = replyFor(path, ids).toByteArray(Charsets.UTF_8)
            try {
                s.getOutputStream().apply {
                    write("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: ${reply.size}\r\nConnection: close\r\n\r\n".toByteArray())
                    write(reply)
                    flush()
                }
            } catch (_: java.net.SocketException) {
                // 大量送信中に client が timeout で閉じても、偽サーバの handler から試験プロセスを落とさない。
            }
            Unit
        }

        private fun replyFor(path: String, ids: List<String>): String =
            // 送る契機の頭の `GET /contract`（ST50 / D9）にはいまの版で答える。答えないと版が分からず何も送らない
            if (path.startsWith("/contract")) {
                """{"contract_version":$CONTRACT_VERSION}"""
            } else {
                ids.joinToString(",", "[", "]") { """{"id":null,"duplicate":false,"accepted":true,"error":null}""" }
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
}
