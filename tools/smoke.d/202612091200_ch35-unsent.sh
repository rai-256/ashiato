# smoke.sh の change の節（tools/smoke.d/ の決まりは README.md）。CH35 の縦串。
# ================================================================ 届かない記録を生存信号で隠さない（CH35 / tasks 12.1）
# 判定の待ちを 0 にして起こし直したサーバ（OUTAGE_WARMUP_SEC=0）に、PC の形のウィンドウの生存信号を送る。
# 生きている（直近の生存信号がある）のに、最も古い未送信を 4 日前に積んだまま = 送れていない。

echo "== CH35: 生存信号の原文の最も古い未送信から、一覧に理由 not_sending で出る（design D2・D4）"
# 前の節がサーバを待ち時間つきで起こし直していることがあるので、ST14 の節と同じく待ちを 0 にして起こし直す
kill "$SRV"; wait "$SRV" 2>/dev/null || true
OUTAGE_WARMUP_SEC=0 env -u POSTGRES_PASSWORD -u OWNER_DB_PASSWORD -u DATABASE_OWNER_URL ./target/debug/ashiato-server & SRV=$!
# timing-ok: 60 回 × 1 秒で、混雑時に長くなる側へだけ外れる起動待ち
for _ in $(seq 1 60); do curl -sf "http://$BIND/healthz" >/dev/null && break; sleep 1; done
ch35_beat() {
  # $1 = 通し番号（id を変える）・$2 = 原文（JSON の文字列）
  local now; now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
  jq -nc --arg now "$now" --arg n "$1" --arg raw "$2" '[{
    id: ("c3500000-0000-4000-8000-00000000000" + $n),
    user_id: "00000000-0000-0000-0000-000000000000",
    logical_source: "c02-window", device_id: "ch35-pc",
    emitted_at: $now, capturable: true, blockers: [],
    attempts: 1, successes: 1, raw: $raw }]'
}
ch35_old=$(date -u -d '4 days ago' +%Y-%m-%dT%H:%M:%SZ)
ch35_body=$(ch35_beat 1 "$(jq -nc --arg t "$ch35_old" '{alive:true, unsent_records:3, unsent_oldest_enqueued_at:$t}')")
[ "$(hbpost "$ch35_body")" = "200" ] || { echo "未送信つきの生存信号が通らない"; exit 1; }
out=$(curl -fsS "${AUTH[@]}" "http://$BIND/outages?device_id=c01-smoke")
printf '%s' "$out" | jq -e '.status == "ready"
    and ([.outages[] | select(.reason == "not_sending" and .logical_source == "c02-window")] | length) >= 1' >/dev/null \
  || { echo "送れていないウィンドウが not_sending で返らない: $out"; exit 1; }
echo "OK not_sending で返った"

echo "== CH35: 未送信 0 件の生存信号で、一覧から消える"
ch35_body=$(ch35_beat 2 '{"alive":true,"unsent_records":0}')
[ "$(hbpost "$ch35_body")" = "200" ] || { echo "未送信 0 件の生存信号が通らない"; exit 1; }
out=$(curl -fsS "${AUTH[@]}" "http://$BIND/outages?device_id=c01-smoke")
printf '%s' "$out" | jq -e '[.outages[] | select(.reason == "not_sending" and .logical_source == "c02-window")] | length == 0' >/dev/null \
  || { echo "未送信 0 件でも not_sending が残る: $out"; exit 1; }
echo "OK 一覧から消えた"
