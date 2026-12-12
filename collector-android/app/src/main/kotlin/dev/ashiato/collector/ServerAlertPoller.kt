// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.net.URLEncoder
import java.time.OffsetDateTime
import java.util.concurrent.ExecutorService

fun interface ServerAlertQuery { fun fetch(deviceId: String): Outcome }

internal fun serverAlertQueryString(deviceId: String, userId: String): String =
    "?device_id=${URLEncoder.encode(deviceId, "UTF-8")}&user_id=${URLEncoder.encode(userId, "UTF-8")}"

@Serializable private data class AlertDto(@SerialName("alert_id") val alertId: Long, val domain: String, val kind: String, val since: String, @SerialName("last_success_at") val lastSuccessAt: String? = null)
@Serializable private data class AlertsDto(val status: String, val alerts: List<AlertDto> = emptyList())

class ServerAlertPoller(
    private val query: ServerAlertQuery,
    private val notice: ServerAlertNotice,
    private val notifier: ServerAlertNotifier,
    private val deviceId: () -> String,
    private val storageLevel: () -> StorageLevel?,
    private val log: (String) -> Unit = {},
    private val executor: ExecutorService,
    private val canQuery: () -> Boolean = { true },
    private val onOutcome: (Outcome) -> Unit = {},
) {
    fun poll() { runCatching { executor.execute { runCatching { pollOnce() }.onFailure { log(Telemetry.line("server_alert_poll_crashed", source = null, error = it.javaClass.simpleName)) } } }.onFailure { log(Telemetry.line("server_alert_poll_crashed", source = null, error = it.javaClass.simpleName)) } }
    fun shutdown() { /* shared executor is owned by LocationService */ }
    private fun pollOnce() {
        if (!canQuery()) return
        val outcome = query.fetch(deviceId())
        onOutcome(outcome)
        val decision = ServerAlertNotice.decide(notice.load(), parse(outcome), storageLevel())
        val delivered = when (val action = decision.action) {
            ServerAlertNoticeAction.Nothing -> true
            ServerAlertNoticeAction.Dismiss -> true.also { notifier.dismiss() }
            is ServerAlertNoticeAction.Show -> notifier.show(action.alerts, action.sound)
        }
        if (delivered) notice.save(decision.next)
    }
    private fun parse(outcome: Outcome): ServerAlertResult {
        val dto = (outcome as? Outcome.Responded)?.takeIf { it.status in 200..299 }
            ?.let { runCatching { JSON.decodeFromString<AlertsDto>(it.body) }.getOrNull() } ?: return ServerAlertResult.Unreachable
        return when (dto.status) {
            "pending" -> ServerAlertResult.Pending
            "ready" -> ServerAlertResult.Ready(dto.alerts.map { AlertDto2 -> ServerAlert(AlertDto2.alertId, AlertDto2.domain, AlertDto2.kind, OffsetDateTime.parse(AlertDto2.since).toInstant(), AlertDto2.lastSuccessAt?.let { OffsetDateTime.parse(it).toInstant() }) })
            else -> ServerAlertResult.Unreachable
        }
    }
    private companion object { val JSON = Json { ignoreUnknownKeys = true } }
}
