// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/**
 * CH30: 記録だけ送った動画を、一度だけ原本の送り待ちに足す（design D3（仮））。
 * 「前の版が記録だけ送った」状態は、走査で台帳を作ってから送り待ちの行と済んだ印だけを消して作る。
 */
class Ch30VideoBackfillTest {
    @get:Rule val tmp = TemporaryFolder()

    private fun OriginalHarness.video(id: Long, body: String, size: Long? = null) {
        env.listing.dateAddedSec = env.wall.minusSeconds(3600).epochSecond
        env.listing.putVideo(PRIMARY, id, "DCIM/Camera/", "VID_$id.mp4", body, size = size)
    }

    /** 前の版が記録だけを送った状態にする（台帳は残し、送り待ちの行と流し込みの済んだ印を消す） */
    private fun OriginalHarness.asLeftByOldVersion() {
        env.originals.removeAll(env.originals.all().map { it.sha256 })
        env.store.saveCursor(env.store.loadCursor().copy(videoOriginalsBackfilled = false))
    }

    private fun OriginalHarness.reconcile() {
        env.advanceHours(25)
        env.scan()
    }

    // Scenario: 記録だけ送った動画は、一度だけ原本の送り待ちに足される
    @Test
    fun a_video_recorded_only_is_added_to_the_original_queue_once() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "recorded only")
        h.env.scan()
        val sha = h.env.originals.all().single().sha256
        h.asLeftByOldVersion()
        assertEquals(0, h.env.originals.all().size)

        h.reconcile()
        val row = h.env.originals.all().single()
        assertEquals(sha, row.sha256)
        assertEquals(MEDIA_VIDEO_SOURCE, row.source)
        assertTrue(row.backlog)
        assertEquals(ORIGINAL_READY, row.state)
        assertEquals("", row.recordId)
        assertEquals(1, row.contractVersion)
        assertEquals(PRIMARY, row.volume)
        assertEquals(1L, row.mediaId)
        assertTrue(h.env.store.loadCursor().videoOriginalsBackfilled)
        assertEquals("記録は送り直さない", 1, h.env.photos().size)

        // 送り終えて行が無くなった後の 2 度目の突き合わせでは、足し直さない
        h.env.originals.removeAll(listOf(sha))
        h.reconcile()
        assertEquals(0, h.env.originals.all().size)
    }

    // Scenario: 記録だけ送った動画が端末から消えていれば、送り待ちに足さず欠けにする
    @Test
    fun a_recorded_video_gone_from_the_device_is_reported_missing_not_queued() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "gone later")
        h.env.scan()
        val sha = h.env.originals.all().single().sha256
        h.asLeftByOldVersion()
        h.env.listing.remove(PRIMARY, 1)

        h.reconcile()
        assertEquals(0, h.env.originals.all().size)
        val report = h.missing.snapshot().single()
        assertEquals(sha, report.sha256)
        assertEquals("vanished", report.reason)
        assertEquals(MEDIA_VIDEO_SOURCE, report.logicalSource)

        h.reconcile()
        assertEquals("欠けは一度だけ", 1, h.missing.snapshot().size)
    }

    @Test
    fun the_first_scan_after_the_upgrade_backfills_without_waiting_for_the_daily_reconcile() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "recorded only")
        h.env.scan()
        h.asLeftByOldVersion()

        h.env.scan() // 時間を進めない
        assertEquals(1, h.env.originals.all().size)
        assertTrue(h.env.store.loadCursor().videoOriginalsBackfilled)
    }

    // 過去ぶんの流し込みで 1 GiB を超える動画を積んだ走査も、手元の数えの契機になる（design D16。code.md R15）
    @Test
    fun a_large_video_added_by_the_backfill_triggers_the_local_count() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "recorded only, too large", size = 2L shl 30)
        h.env.scan()
        h.asLeftByOldVersion()
        h.env.largeVideoCalls = 0

        h.reconcile()
        assertEquals("流し込みで行を足した", 1, h.env.originals.all().size)
        assertEquals("走査の後に 1 回", 1, h.env.largeVideoCalls)

        // 足し直さない 2 度目の突き合わせでは呼ばない
        h.reconcile()
        assertEquals(1, h.env.largeVideoCalls)
    }

    // 1 GiB 以下の動画を流し込んでも、手元の数えの契機にしない
    @Test
    fun a_small_video_added_by_the_backfill_does_not_trigger_the_local_count() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "recorded only")
        h.env.scan()
        h.asLeftByOldVersion()
        h.env.largeVideoCalls = 0

        h.reconcile()
        assertEquals(1, h.env.originals.all().size)
        assertEquals(0, h.env.largeVideoCalls)
    }

    // 流し込んだ行は記録の受理を待つ段を通らない（`recordId` が空の `ready`）。記録がまだ送り待ちなら PUT は
    // `409 record_missing` になり、最初の 409 から 7 日続けば欠け `record_missing` で閉じる（design D3（仮）・D9（仮）。code.md R36）
    @Test
    fun a_backfilled_video_refused_for_a_missing_record_becomes_missing_after_seven_days() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "recorded only, record not there yet")
        h.env.scan()
        val sha = h.env.originals.all().single().sha256
        h.asLeftByOldVersion()
        h.reconcile()
        assertEquals(ORIGINAL_READY, h.env.originals.all().single().state)

        h.transport.putStatus = 409
        h.transport.putBody = "{\"error\":\"record_missing\"}"
        h.uploader.run()
        assertEquals(listOf(sha), h.transport.puts)
        assertTrue(h.env.originals.all().single().missingSince != null)

        val minute = 60_000L
        h.advanceMs(RECORD_MISSING_GIVE_UP.toMillis() - minute)
        h.uploader.run()
        assertTrue("7 日に届かないのに欠けにした", h.missingReports().isEmpty())
        assertEquals(1, h.env.originals.all().size)

        h.advanceMs(2 * minute)
        h.uploader.run()
        val report = h.missingReports().single()
        assertEquals("record_missing", report.reason)
        assertEquals(sha, report.sha256)
        assertEquals(MEDIA_VIDEO_SOURCE, report.logicalSource)
        assertEquals(0, h.env.originals.all().size)
    }

    // 同じ経路で、7 日のうちに記録が届けば原本は送られ、欠けにしない（code.md R36）
    @Test
    fun a_backfilled_video_is_sent_once_its_record_arrives_within_seven_days() {
        val h = OriginalHarness(tmp.newFolder())
        h.video(1, "recorded only, record arrives later")
        h.env.scan()
        val sha = h.env.originals.all().single().sha256
        h.asLeftByOldVersion()
        h.reconcile()

        h.transport.putStatus = 409
        h.transport.putBody = "{\"error\":\"record_missing\"}"
        h.uploader.run()
        assertEquals(1, h.env.originals.all().size)

        h.transport.putStatus = null
        h.advanceMs(RECORD_MISSING_GIVE_UP.toMillis() - 60_000L)
        h.uploader.run()
        assertTrue(sha in h.transport.stored)
        assertEquals(0, h.env.originals.all().size)
        assertTrue(h.missingReports().isEmpty())
    }

    @Test
    fun a_photo_is_never_added_by_the_backfill() {
        val h = OriginalHarness(tmp.newFolder())
        h.photo(1, "a photo")
        h.env.scan()
        h.asLeftByOldVersion()
        h.reconcile()
        assertEquals(0, h.env.originals.all().size)
        assertEquals(0, h.missing.snapshot().size)
    }

    @Test
    fun an_unreadable_cursor_does_not_break_the_ledger_rows() {
        val dir = tmp.newFolder()
        val h = OriginalHarness(dir)
        h.video(1, "kept")
        h.env.scan()
        val before = h.env.originals.all().single()
        File(dir, "media/$MEDIA_LEDGER_DIR/cursor.json").writeText("{ not json")
        h.reconcile()
        assertEquals(listOf(before), h.env.originals.all())
        assertFalse(h.env.store.loadCursor().lastFullReconcile == null)
    }
}
