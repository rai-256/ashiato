// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.SharedPreferences
import java.time.Instant

/** 途切れの理由（CH35 / D5）。応答に無ければ `Stopped`。 */
enum class OutageReason { Stopped, NotSending }

/** 途切れているソース 1 つ。**記録の中身は持たない**（ST14 / C5）。 */
data class Outage(
    val episodeId: Long,
    val logicalSource: String,
    val displayName: String,
    val lastAliveAt: Instant,
    val reason: OutageReason = OutageReason.Stopped,
)

/** `GET /outages` の結果（design D13）。 */
sealed interface OutageResult {
    /** サーバに届かなかった・読めなかった */
    data object Unreachable : OutageResult

    /** サーバが起動直後で判定を待っている */
    data object WarmingUp : OutageResult

    data class Ready(val outages: List<Outage>) : OutageResult
}

/**
 * 通知について覚えていること。`sounded` は音を鳴らした途切れの識別子、`shown` は通知が出ているか。
 * `seenNotSending` は理由 `not_sending` を受けた途切れ、`resounded` は `not_sending` → `stopped` の変わり目で鳴らした途切れ（D18）。
 */
data class NoticeState(
    val sounded: Set<Long> = emptySet(),
    val shown: Boolean = false,
    val seenNotSending: Set<Long> = emptySet(),
    val resounded: Set<Long> = emptySet(),
)

/** 通知に対してやること。 */
sealed interface NoticeAction {
    data object Nothing : NoticeAction

    /** 黙って消す */
    data object Dismiss : NoticeAction

    /** 全部の表示名を並べて出す。`sound` が false なら音なしの差し替え */
    data class Show(val outages: List<Outage>, val sound: Boolean) : NoticeAction
}

data class NoticeDecision(val action: NoticeAction, val next: NoticeState)

/**
 * 通知の決め方（design D13 の表。Rust の `outage_notice` と同じ表）。
 *
 * 次の `sounded` を「いまの一覧の識別子」にするので、戻った途切れの識別子は消え、
 * 戻った後にまた途切れると新しい識別子になってまた鳴る。
 * 鳴らした覚え（`SharedPreferences`）は収集アプリを起動し直しても残る。
 */
class OutageNotice(private val prefs: SharedPreferences) {
    /** 新しい鍵の無い前の版の覚えは、空の集合として読む（D18） */
    fun load(): NoticeState = NoticeState(
        sounded = ids(SOUNDED),
        shown = prefs.getBoolean(SHOWN, false),
        seenNotSending = ids(SEEN_NOT_SENDING),
        resounded = ids(RESOUNDED),
    )

    private fun ids(key: String): Set<Long> =
        prefs.getStringSet(key, emptySet()).orEmpty().mapNotNull { it.toLongOrNull() }.toSet()

    fun save(state: NoticeState) {
        prefs.edit()
            .putStringSet(SOUNDED, state.sounded.map { it.toString() }.toSet())
            .putStringSet(SEEN_NOT_SENDING, state.seenNotSending.map { it.toString() }.toSet())
            .putStringSet(RESOUNDED, state.resounded.map { it.toString() }.toSet())
            .putBoolean(SHOWN, state.shown)
            .apply()
    }

    companion object {
        const val PREFS = "outage_notice"
        private const val SOUNDED = "sounded"
        private const val SHOWN = "shown"
        private const val SEEN_NOT_SENDING = "seen_not_sending"
        private const val RESOUNDED = "resounded"

        fun decide(state: NoticeState, result: OutageResult): NoticeDecision = when (result) {
            OutageResult.Unreachable, OutageResult.WarmingUp -> NoticeDecision(NoticeAction.Nothing, state)
            is OutageResult.Ready -> decideReady(state, result.outages)
        }

        /**
         * D18 の決め方（PC の `outage_notice::decide` と同じ規則。携帯は何も除かない）。
         * 覚えは「前の覚え ∩ 一覧の識別子」に今回の分を足したもの。音は、鳴らしていない途切れがあるとき、
         * または理由 `stopped` の途切れで `not_sending` を受けた後にまだ鳴らし直していないものがあるとき。
         */
        private fun decideReady(state: NoticeState, outages: List<Outage>): NoticeDecision {
            if (outages.isEmpty()) {
                val action = if (state.shown) NoticeAction.Dismiss else NoticeAction.Nothing
                return NoticeDecision(action, NoticeState())
            }
            val ids = outages.map { it.episodeId }.toSet()
            val notSending = outages.filter { it.reason == OutageReason.NotSending }.map { it.episodeId }
            val afterNotSending = outages.filter {
                it.reason == OutageReason.Stopped && it.episodeId in state.seenNotSending
            }.map { it.episodeId }
            val switched = afterNotSending.any { it !in state.resounded }
            val sound = ids.any { it !in state.sounded } || switched
            val resounded = (state.resounded intersect ids) + if (sound) afterNotSending else emptyList()
            val next = NoticeState(
                sounded = ids,
                shown = true,
                seenNotSending = (state.seenNotSending intersect ids) + notSending,
                resounded = resounded,
            )
            return NoticeDecision(NoticeAction.Show(outages, sound), next)
        }
    }
}
