// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
package dev.ashiato.collector

import com.google.android.gms.location.LocationCallback
import com.google.android.gms.location.LocationResult
import java.time.Instant
import java.time.ZoneId

/**
 * 位置取得の契機を受けて、契機ごとに 1 件を未送信へ積む（FR-1 / design D11）。
 *
 * **`LocationService` が実際に登録するのはこの型**。無名オブジェクトのままだと
 * 本番経路を試験から呼べず、「契機ごとに 1 件生成される」の担保が取れない（tasks 9.8）。
 *
 * 識別子の採番と時計と地域を外から渡すのは、試験のためではなく
 * **この型が端末の状態に依存しないようにする**ため。
 */
class FixCollector(
    private val outbox: Outbox<IngestRequest>,
    private val deviceId: String,
    private val userId: String,
    private val zone: ZoneId,
    private val newId: () -> String,
    /** 受け取ったときの端末の時計（ST05 / design D6）。試験だけが差し替える */
    private val clock: DeviceClock,
    private val log: (String) -> Unit = {},
    /**
     * 取得できた契機を数える口（第 5 回 Q17）。**既定は何もしない** ——
     * 数えは生存信号のためだけのもので、記録の生成はこれに依存しない。
     */
    private val onFix: () -> Unit = {},
    /** 本人が止めた時間の記録か（issue #612）。止める直前・直後に配られた分は、端末にも溜めない */
    private val stopped: (IngestRequest) -> Boolean = { false },
) : LocationCallback() {
    override fun onLocationResult(result: LocationResult) {
        var persisted = 0
        var skipped = 0
        for (location in result.locations) {
            // **水平精度でふるい落とさない**（design D11）。捨てた記録は復元できない
            // 時計は受け取った瞬間に 1 度だけ読む（同じ記録の 3 項目が同じ瞬間を指すように）
            val receivedWallMs = clock.wallMs()
            val receivedMonoMs = clock.monoMs()
            val fix = LocationFix(
                latitude = location.latitude,
                longitude = location.longitude,
                accuracyMeters = location.accuracy,
                at = Instant.ofEpochMilli(location.time),
                receivedDeviceTime = Instant.ofEpochMilli(receivedWallMs),
                fixElapsedNs = location.elapsedRealtimeNanos,
                receivedElapsedMs = receivedMonoMs,
                bootCount = clock.bootCount(),
            )
            val record = fix.toIngestRequest(newId(), userId, deviceId, zone)
            if (stopped(record)) {
                skipped++
                continue
            }
            // **取得できた契機を数える。** 送れたかでも残せたかでもなく「取れたか」——
            // 生存信号の取得率は、Doze で眠っていた区間を見分けるためのもの（ST01 の R46）
            onFix()
            if (outbox.add(record)) persisted++
        }
        // 出すのは件数だけ。位置の値はログに出さない（製造準備 A-2）
        val taken = result.locations.size - skipped
        log(Telemetry.line("fix", source = LOGICAL_SOURCE, count = taken))
        // **「取れた件数」と「置き場に残せた件数」は別**（review MEDIUM-17）。
        // 揃っているときだけ黙る —— 揃っていないなら、送れないのではなく**残せていない**
        if (persisted != taken) {
            log(Telemetry.line("fix_not_persisted", source = LOGICAL_SOURCE, count = taken - persisted))
        }
    }
}
