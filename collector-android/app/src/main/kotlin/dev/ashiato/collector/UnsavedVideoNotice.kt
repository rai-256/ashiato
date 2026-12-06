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

    companion object {
        const val PREFS = "unsaved_video_notice"
        private const val SOUNDED = "sounded"
        private const val SHOWN = "shown"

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
