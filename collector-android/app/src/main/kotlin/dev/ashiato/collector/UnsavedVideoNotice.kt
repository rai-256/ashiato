// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.SharedPreferences

/** 最後に音を鳴らした件数と、通知が出ているか。 */
data class UnsavedVideoState(val sounded: Int = 0, val shown: Boolean = false)

sealed interface UnsavedVideoAction {
    data object Nothing : UnsavedVideoAction

    /** 黙って消す */
    data object Dismiss : UnsavedVideoAction

    /** `sound` が false なら音なしの差し替え */
    data class Show(val count: Int, val sound: Boolean) : UnsavedVideoAction
}

data class UnsavedVideoDecision(val action: UnsavedVideoAction, val next: UnsavedVideoState)

/**
 * 送れない大きい動画の通知の決め方（CH30 / design D16。[StorageNotice] と同じ形の純粋な関数）。
 *
 * 件数が最後に音を鳴らした件数より多ければ音つき、0 より多くそれ以下なら音なしの差し替え、0 なら黙って消して 0 に戻す。
 * どちらの契機（送れないと分かった直後・6 時間ごと）で読んでも同じ決め方を通るので、直後に鳴らした件数をもう一度鳴らさない。
 */
class UnsavedVideoNotice(private val prefs: SharedPreferences) {
    fun load(): UnsavedVideoState =
        UnsavedVideoState(prefs.getInt(SOUNDED, 0), prefs.getBoolean(SHOWN, false))

    fun save(state: UnsavedVideoState) {
        prefs.edit().putInt(SOUNDED, state.sounded).putBoolean(SHOWN, state.shown).apply()
    }

    /** サーバが最後に返した件数（読めたときだけ書き換わる） */
    fun serverCount(): Int = prefs.getInt(SERVER, 0)

    /** サーバに受け取られたが、その後まだサーバの件数を読めていない `too_large` の `c01-video` の報告の本数 */
    fun unread(): Int = prefs.getInt(UNREAD, 0)

    /** 欠けの報告が [n] 本受け取られた（D19（仮）） */
    @Synchronized
    fun addUnread(n: Int) {
        prefs.edit().putInt(UNREAD, unread() + n).apply()
    }

    /**
     * サーバの件数を読めた。[count] を保存し、その問い合わせを送る時点で控えた [unreadBefore] 本だけを引く
     * （送った後に受け取られた分は応答の件数に入っていないかもしれないので残す。review/spec.md R26）。
     */
    @Synchronized
    fun settleServer(count: Int, unreadBefore: Int) {
        prefs.edit().putInt(SERVER, count).putInt(UNREAD, (unread() - unreadBefore).coerceAtLeast(0)).apply()
    }

    companion object {
        const val PREFS = "unsaved_video_notice"
        private const val SOUNDED = "sounded"
        private const val SHOWN = "shown"
        private const val SERVER = "server_count"
        private const val UNREAD = "unread_accepted"

        /** `count` が null なら届かない・読めない（変えない） */
        fun decide(state: UnsavedVideoState, count: Int?): UnsavedVideoDecision = when {
            count == null || count < 0 -> UnsavedVideoDecision(UnsavedVideoAction.Nothing, state)
            count == 0 -> {
                val action = if (state.shown) UnsavedVideoAction.Dismiss else UnsavedVideoAction.Nothing
                UnsavedVideoDecision(action, UnsavedVideoState())
            }
            else -> {
                val sound = count > state.sounded
                UnsavedVideoDecision(
                    UnsavedVideoAction.Show(count, sound),
                    UnsavedVideoState(if (sound) count else state.sounded, true),
                )
            }
        }
    }
}

/**
 * 手元で数える、サーバの件数にまだ入っていない送れない大きい動画の本数（CH30 D16・D19（仮））。
 * 原本の送り待ちの台帳にある一覧の大きさが上限を超える `c01-video` の行と、未送信の欠けの置き場にある
 * `too_large` の `c01-video` の報告。受け取られた報告は [UnsavedVideoNotice.unread] に移るので、置き場から消えるまでの間は
 * ここで数えない（[markCounted]。二重に数えない）。台帳と置き場の両方にある動画は内容ハッシュで 1 本に数える。
 */
class LocalUnsavedVideos(
    private val originals: OriginalLedger,
    private val missing: Outbox<MediaMissingReport>,
    private val limit: Long = ORIGINAL_BODY_LIMIT,
) {
    private val counted = HashSet<String>()

    /** 受け取られて [UnsavedVideoNotice.unread] に足した報告の識別子（置き場から消えるまで数えない） */
    @Synchronized
    fun markCounted(ids: Collection<String>) {
        counted += ids
    }

    @Synchronized
    fun count(): Int {
        val reports = missing.snapshot()
        counted.retainAll(reports.map { it.id }.toSet())
        val (read, unread) = reports.filter { it.isTooLargeVideo() }.partition { it.id in counted }
        // 同じ動画を内容ハッシュで 1 本に数える。送り手は欠けの報告を足してから台帳の行を外すので、その間は両方にある
        // （code.md R19）。受け取られて unread に移った報告の動画は、台帳に残っていてもここでは数えない
        val shas = originals.all()
            .filter { it.source == MEDIA_VIDEO_SOURCE && it.size > limit }
            .mapTo(HashSet()) { it.sha256 }
        shas += unread.map { it.sha256 }
        shas -= read.map { it.sha256 }.toSet()
        return shas.size
    }
}

internal fun MediaMissingReport.isTooLargeVideo(): Boolean =
    logicalSource == MEDIA_VIDEO_SOURCE && reason == OriginalMissingReason.TOO_LARGE.wire
