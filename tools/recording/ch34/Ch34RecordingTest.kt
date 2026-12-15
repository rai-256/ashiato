// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.Intent
import android.widget.Toast
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.rule.GrantPermissionRule
import androidx.test.uiautomator.By
import androidx.test.uiautomator.Direction
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import java.io.File
import java.io.FileInputStream
import java.time.Instant
import java.time.ZoneId
import java.util.UUID
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * 録画専用（人間が後から動画で見る）。CH34「送信を本文のバイト数で切る」の、携帯に出る変化を 1 本の流れで撮る:
 * 同じ 1 件だけの束が続けて 3 回 413 で断られた記録に送らない印が付き、送れない記録の台帳（[TooLargeLedger]）に載る →
 * 常駐の通知の本文に「送れない大きな記録 1 件」が出る → その記録が受け付けられて未送信から無くなる → 台帳から外れ、文言から消える。
 *
 * **413 を返すサーバは撮らない。** 録画用のサーバの取り込み口は 2 MiB まで受けるので、ここで答えを作る ——
 * 未送信（アプリと同じ置き場 `files/outbox/records`）に 100,000 バイトの原文を持つ記録を 1 件積み、アプリと同じ [Sender] に
 * 「413」と答える送り口を渡して 3 回送る（同じ 1 件だけの束が続けて 3 回 413 で断られるので、大きさに依らず印が付き、台帳のファイルに書かれる）。
 * 後半は送り手を作り直し（起動し直したのと同じ。印はメモリだけ）、「受け付けた」と答える送り口で 1 回送る → 未送信から取り除かれ、
 * 台帳から外れる。常駐の通知の本文はアプリ（[LocationService] → [RetentionNotifier]）が台帳のファイルを読んで組むものをそのまま見る。
 * 置き場と台帳を触る間はアプリを止めておき（同じファイルを 2 か所から書かない）、記録の置き場は空にしてから始める。束を半分にする・1 件で 2 MiB を超える行を送らない、
 * の判定は Robolectric（`Ch34SenderTest` / `Ch34RetentionTest`）が持つ。
 *
 * 位置・通知・写真と動画の権限は先に許可し、健康データの権限の段と利用状況へのアクセスへ送る 1 度だけの印も先に済ませる
 * （導線は ST06・ST09・ST11 の録画が撮る）。使っていないアプリの一時停止からは外しておく（その 1 行は ST13 の録画が撮る）。
 * 開いた画面が常駐を起こすが、その送る契機は 5 分後なので動画の間には来ない。**録画のときだけ走る**（`-e recording 1`）。
 */
@RunWith(AndroidJUnit4::class)
class Ch34RecordingTest {
    @get:Rule
    val permissions: GrantPermissionRule = GrantPermissionRule.grant(
        Manifest.permission.ACCESS_FINE_LOCATION,
        Manifest.permission.ACCESS_COARSE_LOCATION,
        Manifest.permission.ACCESS_BACKGROUND_LOCATION,
        Manifest.permission.POST_NOTIFICATIONS,
        *mediaPermissionsToAsk(android.os.Build.VERSION.SDK_INT).toTypedArray(),
    )

    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private val context: Context get() = ApplicationProvider.getApplicationContext()
    private val device: UiDevice get() = UiDevice.getInstance(instrumentation)
    private val manager: NotificationManager get() = context.getSystemService(NotificationManager::class.java)
    private val outboxDir get() = File(context.filesDir, LocationService.OUTBOX_DIR)
    private val ledgerFile get() = File(outboxDir, "too-large-held.json")

    @Test
    fun tooLargeHeldCountForRecording() {
        assumeTrue("録画のときだけ走る（-e recording 1）", InstrumentationRegistry.getArguments().getString("recording") == "1")
        shell("appops set ${context.packageName} AUTO_REVOKE_PERMISSIONS_IF_UNUSED ignore")
        context.getSharedPreferences(MainActivity.PREFS, Context.MODE_PRIVATE).edit()
            .putBoolean(MainActivity.SENT_TO_USAGE_ACCESS, true).commit()
        skipHealthPermissionStep(context)
        device.pressHome()

        step("1. 大きな記録（原文 100,000 バイト）を 1 件積む。送り先は同じ 1 件だけの束を続けて 3 回 413 で断る")
        stopCollector()
        // 前の録画が残した未送信と台帳を空にして始める（残っていると束が 2 件以上になり、413 で半分にする側へ行く）
        File(outboxDir, "records").deleteRecursively()
        ledgerFile.delete()
        val id = UUID.randomUUID().toString()
        val (outbox, ledger) = openStores()
        assertTrue("大きな記録を積めない", outbox.add(bigRecord(id)))
        val held = sender(outbox, ledger) { Outcome.Responded(413, "") }
        repeat(2) { held.flush() }
        assertEquals("2 回の 413 で送らない印が付いた", 0, held.tooLargeCount)
        held.flush()
        assertEquals("続けて 3 回の 413 で送らない印が付かない", 1, held.tooLargeCount)
        assertEquals("台帳に載らない", setOf(id), TooLargeLedger(ledgerFile).ids())
        assertTrue("送らない記録が未送信から消えた（捨てない・切り詰めない）", outbox.snapshot().any { it.id == id })

        step("2. 収集アプリを起こす: 常駐の通知の本文に「送れない大きな記録 1 件」")
        launch()
        assertTrue(
            "常駐の通知に件数が出ない（${ongoingText()}）",
            waitUntil { ongoingText()?.contains(HELD_1) == true },
        )
        val withHeld = ongoingText().orEmpty()
        device.pressHome()
        showOngoing(HELD_1)

        step("3. その記録が受け付けられた（起動し直した送り手が送り、未送信から無くなる）→ 台帳から外れる")
        stopCollector()
        val (outbox2, ledger2) = openStores()
        val accepted = sender(outbox2, ledger2) { body -> Outcome.Responded(200, acceptAll(body)) }
        accepted.flush()
        assertFalse("受け付けられたのに未送信に残っている", outbox2.snapshot().any { it.id == id })
        assertTrue("受け付けられたのに台帳に残っている", TooLargeLedger(ledgerFile).ids().isEmpty())

        step("4. 収集アプリを起こし直す: 常駐の通知の本文から「送れない大きな記録」が消える")
        launch()
        assertTrue(
            "台帳から外れたのに件数が残っている（${ongoingText()}）",
            waitUntil { ongoingText()?.let { !it.contains(HELD_WORD) } == true },
        )
        val withoutHeld = ongoingText().orEmpty()
        device.pressHome()
        device.openNotification()
        assertNotNull("常駐の通知が無い", device.wait(Until.findObject(By.text(withoutHeld)), TIMEOUT_MS))
        assertFalse("台帳から外れたのに通知の一覧に件数が出ている", device.hasObject(By.textContains(HELD_WORD)))
        hold(5_000)
        device.pressBack()

        showCard(
            "【録画の結果】常駐の通知の本文",
            listOf(
                "台帳に載っている間: $withHeld",
                "受け付けられた後: $withoutHeld",
            ),
        )
    }

    /** アプリと同じ置き場（未送信の区切りと、送れない記録の台帳）を開く。アプリを止めている間だけ使う */
    private fun openStores(): Pair<Outbox<IngestRequest>, TooLargeLedger> {
        val age = AgeClock(AndroidDeviceClock(context), File(outboxDir, "age-clock.txt"), {})
        val outbox = Outbox(
            SegmentStore(File(outboxDir, "records"), IngestRequest.serializer(), File(outboxDir, LocationService.UNREADABLE), {}),
            age::now,
        )
        return outbox to TooLargeLedger(ledgerFile)
    }

    private fun sender(outbox: Outbox<IngestRequest>, ledger: TooLargeLedger, reply: (String) -> Outcome) =
        Sender(outbox, { body -> reply(body) }, IngestRequest.serializer(), dropPermanentlyRejected = true, heldLedger = ledger)

    private fun bigRecord(id: String) =
        testFix(35.6812, 139.7671, 12f, Instant.now())
            .toIngestRequest(id, "00000000-0000-0000-0000-000000000000", "rec-phone-ch34", ZoneId.of("Asia/Tokyo"))
            .let { it.copy(raw = "x".repeat(BIG_RAW_BYTES)) }

    private fun acceptAll(body: String): String {
        val n = (Json.parseToJsonElement(body) as JsonArray).size
        return (1..n).joinToString(",", "[", "]") { """{"accepted":true}""" }
    }

    /** 常駐の通知の本文（アプリが出しているもの）。無ければ null */
    private fun ongoingText(): String? =
        manager.activeNotifications.firstOrNull { it.id == LocationService.NOTIFICATION_ID }
            ?.notification?.extras?.getCharSequence(Notification.EXTRA_TEXT)?.toString()

    private fun stopCollector() {
        context.stopService(Intent(context, LocationService::class.java))
        assertTrue(
            "収集アプリが止まらない（常駐の通知が残っている）",
            waitUntil { manager.activeNotifications.none { it.id == LocationService.NOTIFICATION_ID } },
        )
        hold(1_000)
    }

    private fun launch() {
        context.startActivity(Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** 通知の一覧を開き、常駐の通知の本文に [part] が見えるところを見せる（1 行に収まらなければ広げる） */
    private fun showOngoing(part: String) {
        device.openNotification()
        val target = By.textContains(part)
        if (device.wait(Until.findObject(target), 5_000) == null) {
            device.findObject(By.text("あしあと。"))?.swipe(Direction.DOWN, 0.8f)
        }
        assertNotNull("通知の一覧に「$part」が出ない", device.wait(Until.findObject(target), TIMEOUT_MS))
        hold(7_000)
        device.pressBack()
    }

    private fun shell(cmd: String): String =
        instrumentation.uiAutomation.executeShellCommand(cmd)
            .let { FileInputStream(it.fileDescriptor) }
            .use { it.readBytes().toString(Charsets.UTF_8) }

    /** 結果の札を通知で出し、通知の一覧を開いて見せる（`St13RecordingTest` と同じ）。 */
    private fun showCard(title: String, lines: List<String>) {
        manager.createNotificationChannel(NotificationChannel(CARD_CHANNEL, "録画の結果", NotificationManager.IMPORTANCE_HIGH))
        manager.notify(
            CARD_ID,
            Notification.Builder(context, CARD_CHANNEL)
                .setSmallIcon(android.R.drawable.ic_dialog_info)
                .setContentTitle(title)
                .setContentText(lines.first())
                .setGroup(CARD_CHANNEL)
                .setStyle(Notification.BigTextStyle().bigText(lines.joinToString("\n")))
                .build(),
        )
        device.openNotification()
        assertNotNull("結果の札が通知の一覧に出ない", device.wait(Until.findObject(By.text(title)), TIMEOUT_MS))
        val lastLine = By.textContains(lines.last().take(12))
        if (!device.hasObject(lastLine)) {
            device.findObject(By.text(title))?.swipe(Direction.DOWN, 0.8f)
            if (!device.wait(Until.hasObject(lastLine), 3_000)) {
                var node = device.findObject(By.text(title))
                var depth = 0
                while (node != null && depth < 4) {
                    val expand = node.findObject(By.res("android:id/expand_button"))
                    if (expand != null) { expand.click(); break }
                    node = node.parent; depth++
                }
                device.wait(Until.hasObject(lastLine), 3_000)
            }
        }
        assertTrue("結果の札を広げられない（最後の行が見えない）", device.hasObject(lastLine))
        hold(8_000)
        device.pressBack()
        manager.cancel(CARD_ID)
    }

    private fun step(label: String) {
        instrumentation.runOnMainSync { Toast.makeText(context, label, Toast.LENGTH_LONG).show() }
        hold()
    }

    private fun hold(ms: Long = HOLD_MS) = Thread.sleep(ms)

    private fun waitUntil(timeoutMs: Long = TIMEOUT_MS, check: () -> Boolean): Boolean {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (System.currentTimeMillis() < deadline) {
            if (check()) return true
            Thread.sleep(250)
        }
        return false
    }

    private companion object {
        const val TIMEOUT_MS = 15_000L
        const val HOLD_MS = 2_500L
        const val HELD_WORD = "送れない大きな記録"
        const val HELD_1 = "送れない大きな記録 1 件"

        /** 取り込み口の上限（2 MiB）より小さい原文。同じ 1 件だけの束が続けて 3 回 413 で断られると印が付く */
        const val BIG_RAW_BYTES = 100_000
        const val CARD_CHANNEL = "recording-card"
        const val CARD_ID = 9_034
    }
}
