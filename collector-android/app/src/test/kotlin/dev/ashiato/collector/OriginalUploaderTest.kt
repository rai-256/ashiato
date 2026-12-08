// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.time.Duration

/**
 * 原本の送り手（tasks 5.2 / 5.3。design D9）。端末のファイルは [FakeMediaListing] の中身、受け口は [FakeOriginalTransport]
 * （S-01 と同じく、ハッシュが合うものだけ置く）。届いたバイトを端末のファイルと突き合わせる。
 */
class OriginalUploaderTest {
    @get:Rule val tmp = TemporaryFolder()

    private val minute = 60_000L

    // Scenario: 写真を撮るとメタが D-01 に、原本が D-02 に入る
    @Test
    fun a_new_photo_sends_its_record_and_then_its_original_byte_for_byte() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "a photo just taken", hoursAgo = 0)
        h.scan()
        assertEquals("記録が 1 件送られて受理される", 1, h.acceptRecords().accepted)
        assertEquals(1, h.uploader.run())
        val onDevice = h.env.listing.contents.getValue(PRIMARY to 1L)
        assertArrayEquals(onDevice, h.transport.stored.getValue(sha256Of(onDevice)))
        assertEquals(listOf(onDevice.size.toLong()), h.transport.lengths)
    }

    // Scenario: 動画を撮ると、原本が D-02 に入る
    @Test
    fun a_video_reaches_the_original_store_byte_for_byte() {
        val h = OriginalHarness(tmp.newFolder())
        h.env.listing.putVideo(PRIMARY, 1, "DCIM/Camera/", "VID_1.mp4", "moving pictures")
        h.scan()
        assertEquals(1, h.env.photos().size)
        assertEquals(MEDIA_VIDEO_SOURCE, h.env.originals.all().single().source)
        h.acceptRecords()
        assertEquals(1, h.uploader.run())
        val onDevice = h.env.listing.contents.getValue(PRIMARY to 1L)
        assertArrayEquals(onDevice, h.transport.stored.getValue(sha256Of(onDevice)))
        assertEquals(0, h.env.originals.all().size)
    }

    // Scenario: 原本は形式を変えずに送られる
    @Test
    fun a_heic_original_arrives_byte_for_byte() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "x", name = "IMG_1.heic")
        // 先頭の入れ物の印 `....ftypheic` のあとに、文字として読めないバイトが続く
        val heic = byteArrayOf(0, 0, 0, 24) + "ftypheic".toByteArray() + byteArrayOf(-1, 0, 127, -128)
        h.env.listing.contents[PRIMARY to 1L] = heic
        h.scan()
        h.acceptRecords()
        assertEquals(1, h.uploader.run())
        assertArrayEquals(heic, h.transport.stored.getValue(sha256Of(heic)))
        assertEquals(heic.size.toLong(), h.transport.lengths.single())
        assertEquals(0, h.env.originals.all().size)
    }

    // Scenario: 送るときに中身が変わっていたら古い版のバイトとして送らない
    @Test
    fun an_edited_photo_is_not_sent_as_the_old_version() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "before the edit")
        h.scan()
        val oldSha = h.shaOf(1)
        h.acceptRecords()
        h.env.listing.contents[PRIMARY to 1L] = "after the edit".toByteArray()
        assertEquals(0, h.uploader.run())
        assertTrue("上書き後のバイトを送った", h.transport.puts.isEmpty())
        val report = h.missingReports().single()
        assertEquals("changed", report.reason)
        assertEquals(oldSha, report.sha256)
        assertNull(h.env.originals.get(oldSha))
    }

    @Test
    fun a_photo_edited_while_it_is_being_sent_is_refused_and_found_changed_next_time() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "before the edit")
        h.scan()
        h.acceptRecords()
        h.source.afterFirstOpen = "edited during the upload".toByteArray()
        h.uploader.run()
        // S-01 はハッシュが合わないので置かない（422）。行は残り、欠けにもまだしない
        assertTrue(h.transport.stored.isEmpty())
        assertEquals(1, h.env.originals.all().size)
        assertTrue(h.missingReports().isEmpty())
        // 次の回の 1 回目で「変わった」と分かる
        h.env.listing.contents[PRIMARY to 1L] = "edited during the upload".toByteArray()
        h.advanceMs(2 * minute)
        h.uploader.run()
        assertEquals(listOf("changed"), h.missingReports().map { it.reason })
        assertEquals(0, h.env.originals.all().size)
    }

    // Scenario: 新しく撮った写真の原本はモバイル通信でも送られる
    @Test
    fun a_new_photo_is_sent_over_a_metered_connection() {
        val h = OriginalHarness(tmp.newFolder())
        h.unmetered = false
        h.photo(1, "just taken", hoursAgo = 0)
        h.scan()
        h.acceptRecords()
        assertEquals(1, h.uploader.run())
        assertEquals(1, h.transport.stored.size)
    }

    // Scenario: 過去ぶんの原本はモバイル通信では送られない
    @Test
    fun a_backlog_original_is_not_sent_over_a_metered_connection_but_its_record_is() {
        val h = OriginalHarness(tmp.newFolder())
        h.unmetered = false
        h.photo(1, "three years ago", hoursAgo = 3 * 365 * 24L)
        h.scan()
        assertEquals("記録は送られる", 1, h.acceptRecords().accepted)
        assertEquals(0, h.uploader.run())
        assertTrue(h.transport.heads.isEmpty())
        assertTrue(h.transport.stored.isEmpty())
        assertEquals(ORIGINAL_READY, h.env.originals.all().single().state)
    }

    // Scenario: 過去ぶんの原本は Wi-Fi になると送られる
    @Test
    fun a_backlog_original_is_sent_once_wifi_is_connected() {
        val h = OriginalHarness(tmp.newFolder())
        h.unmetered = false
        h.photo(1, "three years ago", hoursAgo = 3 * 365 * 24L)
        h.scan()
        h.acceptRecords()
        h.uploader.run()
        h.unmetered = true
        assertEquals(1, h.uploader.run())
        assertEquals(1, h.transport.stored.size)
    }

    // Scenario: 新しく撮った写真の原本は過去ぶんより先に送られる
    @Test
    fun a_new_photo_goes_before_the_backlog() {
        val h = OriginalHarness(tmp.newFolder())
        repeat(20) { h.photo(it + 1L, "old photo $it", hoursAgo = (2 + it) * 24L) }
        h.scan()
        h.acceptRecords()
        h.advanceMs(60 * minute)
        h.photo(100, "taken a moment ago", hoursAgo = 0)
        h.scan()
        h.acceptRecords()
        h.uploader.run()
        assertEquals(21, h.transport.puts.size)
        assertEquals(h.shaOf(100), h.transport.puts.first())
    }

    // Scenario: D-02 に書けなければ送り直せる失敗になり、端末に送り待ちが残る
    @Test
    fun a_storage_failure_keeps_the_waiting_mark_and_is_retried() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "needs a place")
        h.scan()
        h.acceptRecords()
        h.transport.putStatus = 503
        assertEquals(0, h.uploader.run())
        assertEquals(ORIGINAL_READY, h.env.originals.get(h.shaOf(1))?.state)
        assertTrue(h.missingReports().isEmpty())
        assertTrue(h.lines.any { it.contains("kind=original_send_failed") && it.contains("error=server_503") })
        h.transport.putStatus = null
        h.advanceMs(2 * minute)
        assertEquals(1, h.uploader.run())
        assertEquals(0, h.env.originals.all().size)
    }

    /** 送る前に一覧が作り直されて番号が振り直されても、原本の行は新しい番号を読む（review/code.md R20）。 */
    @Test
    fun an_original_waiting_through_a_rebuilt_listing_is_read_under_its_new_number() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "renumbered")
        h.scan()
        val sha = h.shaOf(1)
        h.acceptRecords()
        h.env.listing.rebuild(PRIMARY, shift = 500)
        h.advanceMs(3_600_000)
        h.scan()
        h.acceptRecords()
        assertEquals(501L, h.env.originals.get(sha)?.mediaId)
        assertEquals(1, h.uploader.run())
        assertTrue("欠けにした: ${h.missingReports()}", h.missingReports().isEmpty())
        assertArrayEquals(h.env.listing.contents.getValue(PRIMARY to 501L), h.transport.stored.getValue(sha))
    }

    /** 動かした写真（別のフォルダ・新しい番号）も、原本の行は動かした先を読む（review/code.md R20）。 */
    @Test
    fun an_original_waiting_through_a_move_is_read_where_it_moved() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "moved before sending")
        h.scan()
        val sha = h.shaOf(1)
        h.acceptRecords()
        h.env.listing.remove(PRIMARY, 1)
        h.env.listing.put(PRIMARY, 77, "Pictures/Trip/", "IMG_1.jpg", "moved before sending")
        h.env.advanceHours(25) // 全部の突き合わせまで
        h.scan()
        h.acceptRecords()
        assertEquals(77L, h.env.originals.get(sha)?.mediaId)
        assertEquals(1, h.uploader.run())
        assertTrue("欠けにした: ${h.missingReports()}", h.missingReports().isEmpty())
        assertTrue(sha in h.transport.stored)
    }

    /** 受理の知らせを受ける側が例外を投げたら、記録を未送信から取り除かず、次の契機で知らせ直す（review/code.md R23）。 */
    @Test
    fun a_listener_that_throws_keeps_the_record_until_it_is_handled() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "listener crashes")
        h.scan()
        val sha = h.shaOf(1)
        val sender = h.recordSender(acceptEverything)
        sender.listener = object : SendListener<IngestRequest> {
            override fun accepted(items: List<IngestRequest>): Boolean = error("crashed")
            override fun rejectedForGood(items: List<IngestRequest>): Boolean = true
        }
        sender.flush()
        assertEquals("知らせを処理できないのに取り除いた", 1, h.st.records.snapshot().size)
        assertEquals(ORIGINAL_AWAITING_RECORD, h.env.originals.get(sha)?.state)
        sender.listener = h.link
        sender.flush()
        assertEquals(0, h.st.records.snapshot().size)
        assertEquals(ORIGINAL_READY, h.env.originals.get(sha)?.state)
    }

    // Scenario: 送る前に端末から消えた写真の原本は欠けとして残る
    @Test
    fun a_photo_deleted_before_it_could_be_sent_becomes_a_missing_original() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "short lived")
        h.scan()
        val sha = h.shaOf(1)
        h.env.listing.remove(PRIMARY, 1)
        h.acceptRecords()
        h.uploader.run()
        val report = h.missingReports().single()
        assertEquals("vanished", report.reason)
        assertEquals(sha, report.sha256)
        assertEquals(MEDIA_PHOTO_SOURCE, report.logicalSource)
        assertEquals(0, h.env.originals.all().size)
        assertTrue(h.transport.puts.isEmpty())
    }

    @Test
    fun a_file_that_exists_but_cannot_be_opened_is_reported_unreadable() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "locked")
        h.scan()
        h.acceptRecords()
        h.source.unreadable = true
        h.uploader.run()
        assertEquals(listOf("unreadable"), h.missingReports().map { it.reason })
        assertEquals(0, h.env.originals.all().size)
    }

    // Scenario: 受け取り済みの原本は送り直さない
    @Test
    fun an_original_the_server_already_has_is_not_read_or_sent_again() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "already there")
        h.scan()
        h.acceptRecords()
        h.transport.stored[h.shaOf(1)] = "kept".toByteArray()
        assertEquals(0, h.uploader.run())
        assertEquals("ファイルを読んだ", 0, h.source.opens)
        assertTrue(h.transport.puts.isEmpty())
        assertEquals(0, h.env.originals.all().size)
    }

    // Scenario: 大きすぎて受け取られない原本は欠けになる
    @Test
    fun an_original_that_is_too_large_becomes_a_missing_original() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "enormous")
        h.scan()
        h.acceptRecords()
        h.transport.putStatus = 413
        h.uploader.run()
        assertEquals(listOf("too_large"), h.missingReports().map { it.reason })
        assertEquals(0, h.env.originals.all().size)
    }

    /** 本文の上限だけを小さくした送り手（1 GiB の原本は試験で作れない。S-01 の `with_body_limit` と同じ手） */
    private fun OriginalHarness.uploaderWithLimit(limit: Long) = OriginalUploader(
        env.originals,
        source,
        transport,
        reporter,
        OriginalEnvironment(access = { access }, unmetered = { unmetered }, now = { env.wall }, bodyLimit = limit),
    )

    // 本物の HTTP では 413 が届かない（S-01 は長さを見て閉じ、端末には書き込みの途中の IOException になる）。
    // 一覧の大きさが上限を超えていれば、開かず PUT せず欠け `too_large` にする（R4）
    @Test
    fun an_original_listed_over_the_body_limit_is_missing_without_being_opened_or_put() {
        assertEquals(1L shl 30, ORIGINAL_BODY_LIMIT)
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "twelve bytes")
        h.scan()
        h.acceptRecords()

        assertEquals(0, h.uploaderWithLimit(limit = 11).run())

        assertEquals(listOf("too_large"), h.missingReports().map { it.reason })
        assertEquals("ファイルを開いた", 0, h.source.opens)
        assertTrue(h.transport.puts.isEmpty())
        assertEquals(0, h.env.originals.all().size)
    }

    // 一覧の大きさより実物が大きく、1 回目の読みの長さが上限を超えたら PUT しない（R4）
    @Test
    fun an_original_read_over_the_body_limit_is_missing_without_being_put() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "small")
        h.scan()
        h.acceptRecords()
        h.env.listing.contents[PRIMARY to 1L] = "grew far beyond the listed size".toByteArray()

        assertEquals(0, h.uploaderWithLimit(limit = 16).run())

        assertEquals(listOf("too_large"), h.missingReports().map { it.reason })
        assertEquals(1, h.source.opens)
        assertTrue(h.transport.puts.isEmpty())
        assertEquals(0, h.env.originals.all().size)
    }

    // S-01 が名前を決められない（422 name_refused）: 欠けにせず行を残し、種別は name_refused（R8）
    @Test
    fun a_name_the_server_refuses_keeps_the_mark_without_a_missing_report() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "odd name")
        h.scan()
        h.acceptRecords()
        h.transport.putStatus = 422
        h.transport.putBody = """{"error":"name_refused"}"""
        assertEquals(0, h.uploader.run())
        assertTrue(h.missingReports().isEmpty())
        assertEquals(1, h.env.originals.all().size)
        assertTrue(h.lines.any { it.contains("error=name_refused") })
    }

    // 報告してから行を消せなかった回は次の回に報告し直す。識別子が同じなので S-01 は重複として畳む（R11）
    @Test
    fun a_missing_report_sent_again_after_a_failed_removal_keeps_the_same_id() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "short lived")
        h.scan()
        h.acceptRecords()
        h.env.listing.remove(PRIMARY, 1)
        // 台帳の一時ファイルの場所をふさいで、行を消す書き込みを失敗させる
        val tmp = java.io.File(java.io.File(h.env.dir, MEDIA_LEDGER_DIR), "$ORIGINALS_FILE.tmp").also { it.mkdirs() }
        h.uploader.run()
        assertEquals(1, h.env.originals.all().size)
        tmp.delete()
        h.advanceMs(2 * minute)
        h.uploader.run()

        val reports = h.missingReports()
        assertEquals(2, reports.size)
        assertEquals("報告し直すたびに識別子が変わる", 1, reports.map { it.id }.distinct().size)
        assertEquals(0, h.env.originals.all().size)
        val id = java.util.UUID.fromString(reports.first().id)
        assertEquals(5, id.version())
        val sha = reports.first().sha256
        fun idOf(
            user: String = "user-1",
            sha256: String = sha,
            reason: OriginalMissingReason = OriginalMissingReason.VANISHED,
        ) = mediaMissingId(user, MEDIA_PHOTO_SOURCE, sha256, reason)
        assertEquals(idOf(), id.toString())
        // 理由・利用者・内容ハッシュのどれかが違えば別の識別子
        assertNotEquals(id.toString(), idOf(reason = OriginalMissingReason.UNREADABLE))
        assertNotEquals(id.toString(), idOf(user = "user-2"))
        assertNotEquals(id.toString(), idOf(sha256 = "0$sha".take(64)))
    }

    // Scenario: 保存から 24 時間たっていなければ過去ぶんにしない
    @Test
    fun a_photo_found_23_hours_after_saving_is_new_and_one_found_25_hours_after_is_backlog() {
        val h = OriginalHarness(tmp.newFolder())
        h.unmetered = false
        h.photo(1, "found after 23 hours", hoursAgo = 23)
        h.photo(2, "found after 25 hours", hoursAgo = 25)
        h.scan()
        h.acceptRecords()
        h.uploader.run()
        assertEquals(listOf(h.shaOf(1)), h.transport.puts)
        assertTrue(h.env.originals.get(h.shaOf(2))?.backlog == true)
        assertTrue(h.env.originals.get(h.shaOf(1)) == null)
    }

    // Scenario: 撮影が古くても保存が新しい画像は新しいものとして送る
    @Test
    fun an_image_taken_long_ago_but_saved_today_is_sent_as_new() {
        val h = OriginalHarness(tmp.newFolder())
        h.unmetered = false
        h.env.files.metaOf = { MediaFileMeta(kind = it.kind, takenAtRaw = "2023:09:14 10:00:00", offsetRaw = "+09:00") }
        h.photo(1, "received from a friend", hoursAgo = 1)
        h.scan()
        assertEquals("taken", h.env.photos().single().payload["time_basis"]?.jsonPrimitive?.content)
        h.acceptRecords()
        assertEquals(1, h.uploader.run())
    }

    // Scenario: 過去ぶんどうしは保存の新しいものから送られる
    @Test
    fun backlog_originals_go_newest_saved_first() {
        val h = OriginalHarness(tmp.newFolder())
        val year = 365 * 24L
        h.photo(1, "saved in 2020", hoursAgo = 6 * year)
        h.photo(2, "saved in 2025", hoursAgo = 1 * year)
        h.photo(3, "saved in 2023", hoursAgo = 3 * year)
        h.scan()
        h.acceptRecords()
        h.uploader.run()
        assertEquals(listOf(2L, 3L, 1L).map(h::shaOf), h.transport.puts)
    }

    // Scenario: 原本の送信の失敗がログに出てもファイル名と位置は出ない
    @Test
    fun a_failed_upload_logs_only_the_kind_and_the_count() {
        val h = OriginalHarness(tmp.newFolder())
        h.env.files.metaOf = { MediaFileMeta(kind = it.kind, latitude = 35.681236, longitude = 139.767125) }
        h.photo(1, "with a place", name = "secret-name.jpg")
        h.scan()
        h.acceptRecords()
        h.transport.putStatus = 503
        h.uploader.run()
        val failed = h.lines.single { it.startsWith("kind=original_send_failed") }
        assertTrue(failed.contains("count=1"))
        assertTrue(failed.contains("error=server_503"))
        val all = (h.lines + h.env.lines).joinToString("\n")
        for (secret in listOf("35.68", "139.76", "secret-name", "DCIM", h.shaOf(1))) {
            assertFalse("ログに $secret が出ている", all.contains(secret))
        }
    }

    @Test
    fun an_unreachable_server_stops_the_pass_and_keeps_every_mark() {
        val h = OriginalHarness(tmp.newFolder())
        repeat(3) { h.photo(it + 1L, "photo $it") }
        h.scan()
        h.acceptRecords()
        h.transport.unreachable = true
        assertEquals(0, h.uploader.run())
        assertEquals("届かないのに全部に当たった", 1, h.transport.heads.size)
        assertEquals(3, h.env.originals.all().size)
        assertTrue(h.lines.any { it.contains("error=unreachable") })
    }

    @Test
    fun retries_wait_one_minute_then_double_up_to_one_hour() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "never lands")
        h.scan()
        h.acceptRecords()
        h.transport.unreachable = true
        // 最初の待ちは仮の値（D9）。書き換えたら気付くよう名指しで固定する（review/code.md R17）
        assertEquals(Duration.ofMinutes(1), UPLOAD_RETRY_FIRST)
        assertEquals(Duration.ofHours(1), UPLOAD_RETRY_MAX)
        var wait = UPLOAD_RETRY_FIRST.toMillis()
        repeat(10) {
            h.uploader.run()
            val attempts = h.transport.heads.size
            h.advanceMs(wait - 1)
            h.uploader.run()
            assertEquals("間隔の前に試し直した（待ち ${wait}ms）", attempts, h.transport.heads.size)
            h.advanceMs(1)
            h.uploader.run()
            assertEquals("間隔が来ても試し直さない（待ち ${wait}ms）", attempts + 1, h.transport.heads.size)
            wait = minOf(wait * 2, UPLOAD_RETRY_MAX.toMillis())
        }
        assertEquals(Duration.ofHours(1).toMillis(), wait)
    }

    @Test
    fun record_missing_is_retried_and_becomes_a_missing_original_after_seven_days() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "its record went away")
        h.scan()
        h.acceptRecords()
        h.transport.putStatus = 409
        h.uploader.run()
        assertEquals(1, h.env.originals.all().size)
        assertNotNull(h.env.originals.all().single().missingSince)
        h.advanceMs(RECORD_MISSING_GIVE_UP.toMillis() - minute)
        h.uploader.run()
        assertTrue("7 日に届かないのに欠けにした", h.missingReports().isEmpty())
        assertEquals(1, h.env.originals.all().size)
        h.advanceMs(2 * minute)
        h.uploader.run()
        assertEquals(listOf("record_missing"), h.missingReports().map { it.reason })
        assertEquals(0, h.env.originals.all().size)
    }

    /** 未送信の記録を本番と同じ流し読みで見る送り手（CH33 D10（仮）） */
    private fun OriginalHarness.uploaderSeeingUnsent() = OriginalUploader(
        env.originals,
        source,
        transport,
        reporter,
        OriginalEnvironment(
            access = { access },
            unmetered = { unmetered },
            now = { env.wall },
            unsentMediaHashes = { unsentMediaHashes(st.records) },
        ),
    )

    // Scenario: 記録が 10 日未送信に残った写真の原本は、記録が届いた後に送られる
    @Test
    fun an_original_whose_record_stays_unsent_for_ten_days_is_sent_after_the_record_arrives() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "its record cannot reach the server")
        h.scan()
        val sha = h.shaOf(1)
        // 記録は未送信に残ったまま、原本の送り待ちは送ってよい状態（409 が返り続ける）
        assertTrue(h.env.originals.markReady(listOf(sha)))
        val uploader = h.uploaderSeeingUnsent()
        h.transport.putStatus = 409
        repeat(10) {
            uploader.run()
            h.advanceMs(Duration.ofDays(1).toMillis())
        }
        assertTrue("記録が未送信にあるのに欠けにした", h.missingReports().isEmpty())
        assertNull("記録が未送信にある間は数え始めない", h.env.originals.get(sha)?.missingSince)
        // 記録が受理され、次に原本を送る
        h.transport.putStatus = null
        h.acceptRecords()
        assertEquals(1, uploader.run())
        assertTrue(h.missingReports().isEmpty())
        assertEquals(sha, h.transport.stored.keys.single())
        assertNull(h.env.originals.get(sha))
    }

    // Scenario: 記録が届いた後に 409 が続く原本は今のとおり欠けになる
    @Test
    fun an_original_still_refused_with_409_after_its_record_arrived_becomes_missing_after_seven_days() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "record arrived but the server forgot it")
        h.scan()
        h.acceptRecords()
        val uploader = h.uploaderSeeingUnsent()
        h.transport.putStatus = 409
        uploader.run()
        assertNotNull(h.env.originals.all().single().missingSince)
        h.advanceMs(RECORD_MISSING_GIVE_UP.toMillis() - minute)
        uploader.run()
        assertTrue("7 日に届かないのに欠けにした", h.missingReports().isEmpty())
        h.advanceMs(2 * minute)
        uploader.run()
        assertEquals(listOf("record_missing"), h.missingReports().map { it.reason })
        assertEquals(0, h.env.originals.all().size)
    }

    /** CH33 の Scenario「記録が届いた後に 409 が続く原本は今のとおり欠けになる」が名指す 7 日（review/code.md R4） */
    @Test
    fun the_record_missing_give_up_is_seven_days() {
        assertEquals(Duration.ofDays(7), RECORD_MISSING_GIVE_UP)
    }

    /**
     * 未送信に読めない区切りがあって読み切れない間は、`409` を数え始めず、打ち切りもしない（review/code.md R3）。
     * 欠けた集合を「全部」として扱うと、読めない区切りにある写真の記録を「未送信に無い」と取り違えて 7 日で打ち切る。
     */
    @Test
    fun a_409_is_not_counted_while_the_unsent_records_cannot_be_read_completely() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "its record sits in an unreadable segment")
        h.scan()
        val sha = h.shaOf(1)
        assertTrue(h.env.originals.markReady(listOf(sha)))
        // 写真の記録の区切りの `.acked` を読めなくして、置き場を開き直す
        val seg = h.st.recordsDir.listFiles { f -> f.name.endsWith(".jsonl") }!!.single()
        java.io.File(seg.parentFile, seg.name.removeSuffix(".jsonl") + ".acked").mkdirs()
        val reopened = Outbox(
            SegmentStore(h.st.recordsDir, IngestRequest.serializer(), h.st.unreadable, h.st.log),
            h.st.age::now,
        )
        assertNull("読み切れないのに集合を返した", unsentMediaHashes(reopened))
        val uploader = OriginalUploader(
            h.env.originals,
            h.source,
            h.transport,
            h.reporter,
            OriginalEnvironment(
                access = { h.access },
                unmetered = { h.unmetered },
                now = { h.env.wall },
                unsentMediaHashes = { unsentMediaHashes(reopened) },
            ),
        )
        h.transport.putStatus = 409
        repeat(8) {
            uploader.run()
            h.advanceMs(Duration.ofDays(1).toMillis())
        }
        assertTrue("読めない間に欠けにした", h.missingReports().isEmpty())
        assertNull("読めない間に数え始めた", h.env.originals.get(sha)?.missingSince)
        assertNotNull(h.env.originals.get(sha))
    }

    /**
     * 未送信の流し読みは錠を持つので、`409` のたびに読まず 1 時間は使い回す（review/code.md R13）。1 時間を過ぎたら読み直す。
     */
    @Test
    fun the_unsent_hashes_are_read_at_most_once_an_hour() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "its record cannot reach the server")
        h.scan()
        assertTrue(h.env.originals.markReady(listOf(h.shaOf(1))))
        var reads = 0
        val uploader = OriginalUploader(
            h.env.originals,
            h.source,
            h.transport,
            h.reporter,
            OriginalEnvironment(
                access = { h.access },
                unmetered = { h.unmetered },
                now = { h.env.wall },
                unsentMediaHashes = {
                    reads++
                    unsentMediaHashes(h.st.records)
                },
            ),
        )
        h.transport.putStatus = 409
        // 試し直しの間隔（最大 1 時間）を越えるよう 10 分ずつ進めて、409 を何度も受ける
        repeat(5) {
            uploader.run()
            h.advanceMs(10 * minute)
        }
        assertTrue("409 を 2 回以上受けていない", h.transport.heads.size >= 2)
        assertEquals("1 時間のうちに読み直した", 1, reads)
        h.advanceMs(UNSENT_MEDIA_REUSE.toMillis())
        uploader.run()
        assertEquals("1 時間を過ぎても読み直さない", 2, reads)
    }

    @Test
    fun nothing_is_opened_while_the_location_permission_is_missing() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "waiting for the permission")
        h.scan()
        h.acceptRecords()
        h.access = MediaAccess.NO_LOCATION
        assertEquals(0, h.uploader.run())
        assertEquals(0, h.source.opens)
        assertTrue(h.transport.heads.isEmpty())
        h.access = MediaAccess.FULL
        assertEquals(1, h.uploader.run())
    }

    @Test
    fun a_permission_that_is_not_there_for_now_keeps_the_mark_without_a_missing_report() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "no longer selected")
        h.scan()
        h.acceptRecords()
        h.source.denied = true
        h.uploader.run()
        assertTrue(h.missingReports().isEmpty())
        assertEquals(1, h.env.originals.all().size)
        assertTrue(h.lines.any { it.contains("error=denied") })
    }
}
