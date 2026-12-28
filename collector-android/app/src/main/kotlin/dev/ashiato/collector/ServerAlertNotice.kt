// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import android.content.SharedPreferences
import java.time.Instant

data class ServerAlert(
    val alertId: Long,
    val domain: String,
    val kind: String,
    val since: Instant,
    val lastSuccessAt: Instant?,
    /** 試す時期の知らせで、まだ戻せていない訳（`never` / `failed` / `replaced`）。前の版のサーバは返さない。 */
    val trialStanding: String? = null,
)

sealed interface ServerAlertResult {
    data object Unreachable : ServerAlertResult
    data object Pending : ServerAlertResult
    data class Ready(val alerts: List<ServerAlert>) : ServerAlertResult
}

/** 切ったままの知らせの重さ。取れていない・読めないより重い。 */
private const val OFF_LONG_WEIGHT = 3

enum class ServerAlertKind(val wire: String, val weight: Int) {
    /** 原本の確かめ（#611）。食い違いと「確かめられない」は別の領域で、別の異常として届く。 */
    ORIGINALS_MISMATCH("originals_mismatch", 2),
    ORIGINALS_UNREADABLE("originals_unreadable", 2),
    ORIGINALS_CHECK_STALE("originals_check_stale", 1),
    CHOSEN_UNAVAILABLE("backup_chosen_unavailable", 1),
    STALE("backup_stale", 2),
    UNREADABLE("backup_unreadable", 2),
    BACKUP_OFF_LONG("backup_off_long", OFF_LONG_WEIGHT),
    OFFSITE_OFF_LONG("offsite_off_long", OFF_LONG_WEIGHT),

    /** 戻せるかを試す時期（#610）。異常ではないので一番軽い。 */
    RESTORE_TRIAL_DUE("restore_trial_due", 0),
    ;

    companion object { fun parse(wire: String) = entries.firstOrNull { it.wire == wire } }
}

/** 原本の確かめの知っている種類で、その種類の領域のものか。 */
private fun isOriginals(alert: ServerAlert) = when (ServerAlertKind.parse(alert.kind)) {
    ServerAlertKind.ORIGINALS_MISMATCH -> alert.domain == "originals"
    ServerAlertKind.ORIGINALS_UNREADABLE, ServerAlertKind.ORIGINALS_CHECK_STALE ->
        alert.domain == "originals_check"
    else -> false
}

data class ServerAlertNoticeState(
    val sounded: Map<Long, ServerAlertKind> = emptyMap(),
    val shown: Boolean = false,
    /** 最後に出した試す時期の知らせの訳。変わったら、出ている通知の文を合わせる。 */
    val trialStanding: String? = null,
)

sealed interface ServerAlertNoticeAction {
    data object Nothing : ServerAlertNoticeAction
    data object Dismiss : ServerAlertNoticeAction
    data class Show(val alerts: List<ServerAlert>, val sound: Boolean) : ServerAlertNoticeAction

    /** まだ出ている通知の文だけを、音なしで差し替える。本人が払っていれば何も出さない。 */
    data class Update(val alerts: List<ServerAlert>) : ServerAlertNoticeAction
}

data class ServerAlertNoticeDecision(
    val action: ServerAlertNoticeAction,
    val next: ServerAlertNoticeState,
)

class ServerAlertNotice(private val prefs: SharedPreferences) {
    fun load(): ServerAlertNoticeState = ServerAlertNoticeState(
        sounded = prefs.getStringSet(SOUNDED, emptySet()).orEmpty().mapNotNull { value ->
            val parts = value.split(":", limit = 2)
            val kind = parts.getOrNull(1)?.let(ServerAlertKind::parse)
            parts.getOrNull(0)?.toLongOrNull()?.let { id -> kind?.let { id to it } }
        }.toMap(),
        shown = prefs.getBoolean(SHOWN, false),
        trialStanding = prefs.getString(TRIAL_STANDING, null),
    )

    fun save(state: ServerAlertNoticeState) {
        prefs.edit()
            .putStringSet(SOUNDED, state.sounded.map { (id, kind) -> "$id:${kind.wire}" }.toSet())
            .putBoolean(SHOWN, state.shown)
            .putString(TRIAL_STANDING, state.trialStanding)
            .apply()
    }

    companion object {
        const val PREFS = "server_alert_notice"
        private const val SOUNDED = "sounded"
        private const val SHOWN = "shown"
        private const val TRIAL_STANDING = "trial_standing"

        /** 知っている種類で、その種類の領域のものか。 */
        private fun isKnown(alert: ServerAlert): Boolean = when (ServerAlertKind.parse(alert.kind)) {
            null -> false
            ServerAlertKind.OFFSITE_OFF_LONG -> alert.domain == "offsite"
            ServerAlertKind.RESTORE_TRIAL_DUE -> alert.domain == "restore_trial"
            else -> alert.domain == "backup"
        }

        /** 試す時期の知らせだけが前から続いているか。続いていれば出し直さない（本人が払ったら戻さない）。 */
        private fun isOnlyOldTrial(known: List<ServerAlert>, state: ServerAlertNoticeState): Boolean =
            known.all { it.kind == ServerAlertKind.RESTORE_TRIAL_DUE.wire } &&
                known.map { it.alertId }.toSet() == state.sounded.keys

        @Suppress("ReturnCount")
        fun decide(
            state: ServerAlertNoticeState,
            result: ServerAlertResult,
            storageLevel: StorageLevel?,
        ): ServerAlertNoticeDecision {
            if (result !is ServerAlertResult.Ready) {
                return ServerAlertNoticeDecision(ServerAlertNoticeAction.Nothing, state)
            }
            val all = result.alerts
            val ids = all.map { it.alertId }.toSet()
            val known = all
                .filter(::isKnown)
                .filterNot {
                    storageLevel == StorageLevel.BACKUP_STOPPED &&
                        it.kind == ServerAlertKind.STALE.wire
                }
                // 原本の種類は、上の「ほかは backup」では見ない。領域の合う物だけを足す
                .filterNot { it.kind.startsWith("originals_") }
                .plus(all.filter(::isOriginals))
            if (known.isEmpty()) {
                return ServerAlertNoticeDecision(
                    if (state.shown) ServerAlertNoticeAction.Dismiss else ServerAlertNoticeAction.Nothing,
                    ServerAlertNoticeState(state.sounded.filterKeys(ids::contains), false),
                )
            }
            val sound = known.any { alert ->
                val now = ServerAlertKind.parse(alert.kind)!!
                val old = state.sounded[alert.alertId]
                old == null || now.weight > old.weight
            }
            val standing = known.firstOrNull { it.kind == ServerAlertKind.RESTORE_TRIAL_DUE.wire }?.trialStanding
            if (isOnlyOldTrial(known, state)) {
                return ServerAlertNoticeDecision(
                    if (standing == state.trialStanding) {
                        ServerAlertNoticeAction.Nothing
                    } else {
                        ServerAlertNoticeAction.Update(known)
                    },
                    state.copy(trialStanding = standing),
                )
            }
            val nextSound = state.sounded.toMutableMap()
            if (sound) {
                known.forEach { alert ->
                    val now = ServerAlertKind.parse(alert.kind)!!
                    val old = nextSound[alert.alertId]
                    if (old == null || now.weight > old.weight) nextSound[alert.alertId] = now
                }
            }
            return ServerAlertNoticeDecision(
                ServerAlertNoticeAction.Show(known, sound),
                ServerAlertNoticeState(nextSound.filterKeys(ids::contains), true, standing),
            )
        }
    }
}
