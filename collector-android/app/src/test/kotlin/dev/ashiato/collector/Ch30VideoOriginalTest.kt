// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.time.Duration

/**
 * CH30: 動画の原本を写真と同じ通信の規則で、写真の後に送る（design D1・D2・D13（仮））。
 * 端末は [FakeMediaListing]、受け口は [FakeOriginalTransport]、時計は差し込んだ `env.wall`。
 */
class Ch30VideoOriginalTest {
    @get:Rule val tmp = TemporaryFolder()

    private fun OriginalHarness.video(id: Long, body: String, hoursAgo: Long = 0) {
        env.listing.dateAddedSec = env.wall.minusSeconds(hoursAgo * 3600).epochSecond
        env.listing.putVideo(PRIMARY, id, "DCIM/Camera/", "VID_$id.mp4", body)
    }

    // 番号が振り直されただけの大きい動画は、行を付け替えるだけで新しく積まないので、手元の数えの契機にしない（code.md R25）
    @Test
    fun a_renumbered_large_video_does_not_trigger_the_local_count_again() {
        val h = OriginalHarness(tmp.newFolder())
        h.env.listing.dateAddedSec = h.env.wall.epochSecond
        h.env.listing.putVideo(PRIMARY, 1, "DCIM/Camera/", "VID_1.mp4", "large clip", size = 2L shl 30)
        h.scan()
        assertEquals("積んだ走査の後に 1 回", 1, h.env.largeVideoCalls)
        val sha = h.env.originals.all().single().sha256
        h.acceptRecords()

        h.env.listing.rebuild(PRIMARY, shift = 500)
        h.advanceMs(3_600_000)
        h.scan()

        assertEquals("行は新しい番号に付け替わった", 501L, h.env.originals.get(sha)?.mediaId)
        assertEquals("付け替えだけの走査では呼ばない", 1, h.env.largeVideoCalls)
    }

    // Scenario: 動画を撮ると、原本が D-02 に入る
    @Test
    fun a_new_video_reaches_the_original_store_byte_for_byte() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "moving pictures")
        h.scan()
        assertEquals(MEDIA_VIDEO_SOURCE, h.env.originals.all().single().source)
        h.acceptRecords()
        assertEquals(1, h.uploader.run())
        val onDevice = h.env.listing.contents.getValue(PRIMARY to 1L)
        assertArrayEquals(onDevice, h.transport.stored.getValue(sha256Of(onDevice)))
        assertEquals(0, h.env.originals.all().size)
    }

    // Scenario: 動画の原本は形式を変えずに送られる
    @Test
    fun a_video_original_is_sent_without_changing_its_format() {
        val h = OriginalHarness(tmp.newFolder())
        val mp4 = byteArrayOf(0, 0, 0, 24) + "ftypmp42".toByteArray() + byteArrayOf(-1, 0, 127, -128)
        h.env.listing.dateAddedSec = h.env.wall.epochSecond
        h.env.listing.putVideo(PRIMARY, 1, "DCIM/Camera/", "VID_1.mp4", "x")
        h.env.listing.contents[PRIMARY to 1L] = mp4
        h.scan()
        h.acceptRecords()
        assertEquals(1, h.uploader.run())
        assertArrayEquals(mp4, h.transport.stored.getValue(sha256Of(mp4)))
        assertEquals(listOf(mp4.size.toLong()), h.transport.lengths)
    }

    // Scenario: 新しく撮った動画の原本はモバイル通信でも送られる
    @Test
    fun a_new_video_is_sent_over_a_metered_connection() {
        val h = OriginalHarness(tmp.newFolder())
        h.unmetered = false
        h.video(1, "just taken")
        h.scan()
        h.acceptRecords()
        assertEquals(1, h.uploader.run())
        assertEquals(1, h.transport.stored.size)
    }

    // Scenario: 過去ぶんの動画の原本はモバイル通信では送られない
    @Test
    fun a_backlog_video_is_not_sent_over_a_metered_connection() {
        val h = OriginalHarness(tmp.newFolder())
        h.unmetered = false
        h.video(1, "years ago", hoursAgo = 3 * 365 * 24L)
        h.scan()
        h.acceptRecords()
        assertEquals(0, h.uploader.run())
        assertTrue(h.transport.heads.isEmpty())
        h.unmetered = true
        assertEquals(1, h.uploader.run())
    }

    // Scenario: 保存から 24 時間以上たって見つけた動画の原本はモバイル通信では送られない
    @Test
    fun a_video_found_after_a_day_is_a_backlog_video() {
        val h = OriginalHarness(tmp.newFolder())
        h.unmetered = false
        h.video(1, "found late", hoursAgo = 25)
        h.scan()
        h.acceptRecords()
        assertTrue(h.env.originals.all().single().backlog)
        assertEquals(0, h.uploader.run())
        assertTrue(h.transport.puts.isEmpty())
    }

    // Scenario: 送り待ちは新しい写真・新しい動画・過去ぶんの写真・過去ぶんの動画の順に送られる
    @Test
    fun the_queue_is_sent_new_photo_new_video_old_photo_old_video() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "old video", hoursAgo = 400)
        h.photo(2, "old photo", hoursAgo = 400)
        h.video(3, "new video", hoursAgo = 0)
        h.photo(4, "new photo", hoursAgo = 0)
        h.scan()
        h.acceptRecords()
        assertEquals(4, h.uploader.run())
        val order = listOf(4L, 3L, 2L, 1L).map { h.shaOf(it) }
        assertEquals(order, h.transport.puts)
    }

    // Scenario: 送る前に端末から消えた動画の原本は欠けとして残る
    @Test
    fun a_video_that_vanished_before_sending_is_reported_missing() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "will vanish")
        h.scan()
        h.acceptRecords()
        h.env.listing.contents.remove(PRIMARY to 1L)
        assertEquals(0, h.uploader.run())
        val report = h.missingReports().single()
        assertEquals("vanished", report.reason)
        assertEquals(MEDIA_VIDEO_SOURCE, report.logicalSource)
        assertEquals(0, h.env.originals.all().size)
    }

    // Scenario: 1 GiB を超える動画の原本は送らずに欠けにする
    @Test
    fun a_video_over_the_body_limit_is_reported_too_large_without_being_read() {
        val h = OriginalHarness(tmp.newFolder())
        val limited = OriginalUploader(
            h.env.originals,
            h.source,
            h.transport,
            h.reporter,
            OriginalEnvironment(access = { h.access }, unmetered = { true }, now = { h.env.wall }, bodyLimit = 8),
        )
        h.video(1, "a video longer than eight bytes")
        h.scan()
        h.acceptRecords()
        limited.run()
        assertEquals(listOf("too_large"), h.missingReports().map { it.reason })
        assertEquals(0, h.source.opens)
        assertTrue(h.transport.puts.isEmpty())
        assertEquals(0, h.env.originals.all().size)
    }

    // Scenario: 1 GiB を超える動画は、受け取り済みかを問い合わせずに欠けにする
    @Test
    fun a_video_over_the_body_limit_is_reported_too_large_without_asking_the_server() {
        for (unreachable in listOf(false, true)) {
            val h = OriginalHarness(tmp.newFolder())
            val limited = OriginalUploader(
                h.env.originals,
                h.source,
                h.transport,
                h.reporter,
                OriginalEnvironment(access = { h.access }, unmetered = { true }, now = { h.env.wall }, bodyLimit = 8),
            )
            h.video(1, "a video longer than eight bytes")
            h.scan()
            h.acceptRecords()
            h.transport.unreachable = unreachable
            limited.run()
            assertTrue("HEAD を送らない（届かない = $unreachable）", h.transport.heads.isEmpty())
            assertTrue("PUT を送らない（届かない = $unreachable）", h.transport.puts.isEmpty())
            val report = h.missingReports().single()
            assertEquals("too_large", report.reason)
            assertEquals(MEDIA_VIDEO_SOURCE, report.logicalSource)
            assertEquals("送り待ちの行が無い", 0, h.env.originals.all().size)
        }
    }

    private fun OriginalHarness.refuseVideos() {
        transport.putStatus = 422
        transport.putBody = """{"error":"video_not_accepted"}"""
    }

    // Scenario: 動画を受け取らない前の S-01 には、24 時間送らずに待つ
    @Test
    fun an_old_server_that_refuses_videos_is_left_alone_for_a_day_while_photos_still_go() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "a video")
        h.scan()
        h.acceptRecords()
        h.refuseVideos()
        assertEquals(0, h.uploader.run())
        assertEquals(1, h.transport.puts.size)
        assertEquals("行は消えず、欠けにもならない", 1, h.env.originals.all().size)
        assertTrue(h.missingReports().isEmpty())

        // 1 時間後: 動画は読まない・送らない。写真は送る
        h.transport.putStatus = null
        h.photo(2, "a photo", hoursAgo = 0)
        h.scan()
        h.acceptRecords()
        h.advanceMs(Duration.ofHours(1).toMillis())
        val opensBefore = h.source.opens
        assertEquals(1, h.uploader.run())
        assertEquals(h.shaOf(2), h.transport.stored.keys.single())
        assertEquals("写真の 2 回の読みだけ（動画は開かない）", 2, h.source.opens - opensBefore)
        assertEquals("動画の PUT は最初の 1 回だけ", listOf(h.shaOf(1), h.shaOf(2)), h.transport.puts)

        // 23 時間 59 分後: まだ動画は送らない（24 時間の境。code.md R5）
        h.advanceMs(Duration.ofHours(23).plusMinutes(59).minusHours(1).toMillis())
        assertEquals(0, h.uploader.run())
        assertTrue("24 時間に 1 分足りない間は動画を送らない", h.shaOf(1) !in h.transport.stored)
        assertEquals("動画の PUT は最初の 1 回だけ", listOf(h.shaOf(1), h.shaOf(2)), h.transport.puts)

        // 24 時間ちょうど: 動画を送る
        h.advanceMs(Duration.ofMinutes(1).toMillis())
        assertEquals(1, h.uploader.run())
        assertTrue(h.shaOf(1) in h.transport.stored)
    }

    // Scenario: 起動し直すと、前の S-01 への待ちを忘れて 1 回試し直す
    @Test
    fun a_restart_forgets_the_wait_and_tries_the_video_once_again() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "a video")
        h.scan()
        h.acceptRecords()
        h.refuseVideos()
        h.uploader.run()
        assertEquals(1, h.transport.puts.size)
        val restarted = OriginalUploader(
            h.env.originals,
            h.source,
            h.transport,
            h.reporter,
            OriginalEnvironment(access = { h.access }, unmetered = { true }, now = { h.env.wall }),
        )
        h.advanceMs(2 * 60_000L)
        restarted.run()
        assertEquals("起動し直した後に 1 回だけ試す", 2, h.transport.puts.size)
        restarted.run()
        assertEquals("その後はまた待つ", 2, h.transport.puts.size)
    }

    // Scenario: 動画を受け取らない前の S-01 には、動画の本文を送らずに待つ
    @Test
    fun an_old_server_found_by_the_probe_gets_no_video_body_at_all() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "a video")
        h.photo(2, "a photo", hoursAgo = 0)
        h.scan()
        h.acceptRecords()
        h.videosAccepted = false

        assertEquals("写真だけ送る", 1, h.uploader.run())
        assertEquals("動画の本文は送らない（PUT も HEAD も無い）", listOf(h.shaOf(2)), h.transport.puts)
        assertTrue(h.shaOf(1) !in h.transport.heads)
        assertEquals("問い合わせは 1 回", 1, h.videoProbes)
        assertEquals("行は消えず、欠けにもならない", 1, h.env.originals.all().size)
        assertTrue(h.missingReports().isEmpty())

        // 24 時間に 1 分足りない間は、問い合わせも本文も送らない
        h.advanceMs(Duration.ofHours(24).minusMinutes(1).toMillis())
        assertEquals(0, h.uploader.run())
        assertEquals(1, h.videoProbes)

        // 24 時間後、S-01 が新しくなっていれば問い合わせの後に本文を送る
        h.advanceMs(Duration.ofMinutes(1).toMillis())
        h.videosAccepted = true
        assertEquals(1, h.uploader.run())
        assertTrue(h.shaOf(1) in h.transport.stored)
        assertEquals(2, h.videoProbes)
    }

    // 受け取ると分かった後は問い合わせ直さない（同じ起動の間）
    @Test
    fun a_server_that_accepts_videos_is_probed_once() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "first video")
        h.video(2, "second video")
        h.scan()
        h.acceptRecords()
        h.videosAccepted = true

        assertEquals(2, h.uploader.run())
        assertEquals(1, h.videoProbes)
    }

    private fun OriginalHarness.refuseForSpace() {
        transport.headStatus = 503
        transport.headBody = """{"error":"storage_low"}"""
    }

    // Scenario: 空き不足で問い合わせを断られると、端末は原本を読まずに送り待ちを残す
    @Test
    fun a_storage_low_refusal_leaves_the_row_without_reading_the_file() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "a video")
        h.scan()
        h.acceptRecords()
        h.refuseForSpace()
        assertEquals(0, h.uploader.run())
        assertEquals(0, h.source.opens)
        assertTrue(h.transport.puts.isEmpty())
        assertEquals(ORIGINAL_READY, h.env.originals.all().single().state)
        assertTrue(h.missingReports().isEmpty())
    }

    // 印なし（code.md R29。S-01 が空きから引いて断れるように、問い合わせに一覧の大きさを付ける）
    @Test
    fun the_question_carries_the_listed_size_of_the_body() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "a video")
        h.scan()
        h.acceptRecords()
        h.refuseForSpace()
        h.uploader.run()
        assertEquals(listOf(h.env.originals.all().single().size), h.transport.headSizes)
    }

    // Scenario: 空き不足で 8 日断られ続けても、送り待ちの印は消えず欠けにもならない
    @Test
    fun eight_days_of_storage_low_never_drops_the_row_or_reports_it_missing() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "a video")
        h.photo(2, "a photo", hoursAgo = 0)
        h.scan()
        h.acceptRecords()
        h.refuseForSpace()
        repeat(8 * 24) {
            h.advanceMs(Duration.ofHours(1).toMillis())
            h.uploader.run()
        }
        assertEquals(0, h.source.opens)
        assertEquals(2, h.env.originals.all().size)
        assertTrue(h.env.originals.all().all { it.state == ORIGINAL_READY })
        assertTrue(h.missingReports().isEmpty())
    }

    // Scenario: 空きが戻ると、断られた原本が送り直されて届く
    @Test
    fun once_space_returns_the_refused_original_is_sent_and_its_row_removed() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "a video")
        h.photo(2, "a photo", hoursAgo = 0)
        h.scan()
        h.acceptRecords()
        h.refuseForSpace()
        h.uploader.run()
        assertEquals(0, h.source.opens)
        assertEquals(2, h.env.originals.all().size)
        h.transport.headStatus = null
        h.advanceMs(Duration.ofHours(2).toMillis())
        assertEquals(2, h.uploader.run())
        assertEquals(setOf(h.shaOf(1), h.shaOf(2)), h.transport.stored.keys)
        assertEquals(0, h.env.originals.all().size)
    }
}
