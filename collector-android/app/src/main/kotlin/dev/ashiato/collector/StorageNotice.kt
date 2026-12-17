// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.SharedPreferences

/** 空きのレベル（`GET /media/storage` の `level`。重い順に並ぶ。CH30 / design D9（仮））。 */
enum class StorageLevel(val wire: String) {
    OK("ok"),
    SOON("soon"),
    BACKUP_STOPPED("backup_stopped"),
    REFUSING("refusing"),
    ;

    companion object {
        fun parse(wire: String?): StorageLevel? = entries.firstOrNull { it.wire == wire }
    }
}

/** 通知の文面に要る値。**記録の値は持たない**（空きのバイト数と残り日数だけ）。 */
data class StorageReading(val level: StorageLevel, val freeBytes: Long?, val daysLeft: Long?)

/** 空きの読み出しの結果。届かない・読めないは [Unreachable]（通知を変えない）。 */
sealed interface StorageResult {
    data object Unreachable : StorageResult

    data class Ready(val reading: StorageReading) : StorageResult
}

/** 最後に音を鳴らしたレベルと、通知が出ているか。 */
data class StorageNoticeState(val sounded: StorageLevel = StorageLevel.OK, val shown: Boolean = false)

sealed interface StorageNoticeAction {
    data object Nothing : StorageNoticeAction

    /** 黙って消す */
    data object Dismiss : StorageNoticeAction

    /** `sound` が false なら音なしの差し替え */
    data class Show(val reading: StorageReading, val sound: Boolean) : StorageNoticeAction
}

data class StorageNoticeDecision(val action: StorageNoticeAction, val next: StorageNoticeState)

/**
 * 空きの通知の決め方（CH30 / design D9（仮）。途切れの [OutageNotice] と同じ形の純粋な関数）。
 *
 * 重くなったときだけ鳴らす（同じか軽いなら音なしの差し替え）。`ok` に戻ったら黙って消し、
 * 鳴らしたレベルを `ok` に戻す。鳴らした覚え（`SharedPreferences`）は収集アプリを起動し直しても残る。
 */
class StorageNotice(private val prefs: SharedPreferences) {
    fun load(): StorageNoticeState = StorageNoticeState(
        sounded = StorageLevel.parse(prefs.getString(SOUNDED, null)) ?: StorageLevel.OK,
        shown = prefs.getBoolean(SHOWN, false),
    )

    fun save(state: StorageNoticeState) {
        prefs.edit().putString(SOUNDED, state.sounded.wire).putBoolean(SHOWN, state.shown).apply()
    }

    fun saveLastReadLevel(level: StorageLevel) {
        prefs.edit().putString(LAST_READ_LEVEL, level.wire).apply()
    }

    fun lastReadLevel(): StorageLevel? = StorageLevel.parse(prefs.getString(LAST_READ_LEVEL, null))

    companion object {
        const val PREFS = "storage_notice"
        private const val SOUNDED = "sounded"
        private const val SHOWN = "shown"
        const val LAST_READ_LEVEL = "last_read_level"

        fun decide(state: StorageNoticeState, result: StorageResult): StorageNoticeDecision = when (result) {
            StorageResult.Unreachable -> StorageNoticeDecision(StorageNoticeAction.Nothing, state)
            is StorageResult.Ready -> decideReady(state, result.reading)
        }

        private fun decideReady(state: StorageNoticeState, reading: StorageReading): StorageNoticeDecision {
            if (reading.level == StorageLevel.OK) {
                val action = if (state.shown) StorageNoticeAction.Dismiss else StorageNoticeAction.Nothing
                return StorageNoticeDecision(action, StorageNoticeState())
            }
            val sound = reading.level > state.sounded
            val sounded = if (sound) reading.level else state.sounded
            return StorageNoticeDecision(StorageNoticeAction.Show(reading, sound), StorageNoticeState(sounded, true))
        }
    }
}
