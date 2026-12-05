#!/usr/bin/env bash
# 未捕捉の異常がログに出ることを、**わざと落として**確かめる（製造準備 C）。
set -euo pipefail
cd "$(dirname "$0")/.."
. tools/ports.sh     # worktree ごとのポート（Story を並行して走らせても取り合わない。ST05）
# 合言葉は .env の URL から（ST28 / design D19）。port だけをこの worktree のものに差し替える
export DATABASE_URL="$(ashiato_db_url "${DATABASE_URL:?.env を読み込む（set -a; . ./.env; set +a）か DATABASE_URL を渡す}")"
export DATABASE_OWNER_URL="$(ashiato_db_url "${DATABASE_OWNER_URL:?.env を読み込むか DATABASE_OWNER_URL を渡す（移行は所有者の接続で当てる）}")"
export BIND="127.0.0.1:$((ASHIATO_HTTP_PORT + 1))"   # 本物のサーバと被らない（ST05）
export API_TOKEN="${API_TOKEN:-panic-token-0123456789abcdef}"
export WEB_PASSWORD="${WEB_PASSWORD:?.env を読み込む（set -a; . ./.env; set +a）か WEB_PASSWORD を渡す}"
export WEB_SESSION_KEY="${WEB_SESSION_KEY:-panic-session-key-0123456789abcdef}"
export ASHIATO_SELFTEST_PANIC=1
export ASHIATO_BACKUP=off   # 使い捨ての DB のサーバは毎日のバックアップ（ST30）を起こさない
LOG=$(mktemp)
# SRV が無いときに kill 0 にしない（プロセスグループ全体を止める。tools/smoke.sh と同じ）
cleanup(){ if [ -n "${SRV:-}" ]; then kill "$SRV" 2>/dev/null || true; fi; docker compose down -v >/dev/null 2>&1 || true; }
trap cleanup EXIT
docker compose up -d --wait db >/dev/null
./tools/db-roles.sh
cargo build -q -p ashiato-server --bin ashiato-server
MIGRATE_BACKUP=off ./target/debug/ashiato-server migrate > "$LOG" 2>&1   # 終わりに down -v で消す使い捨ての DB（退避しない）
env -u POSTGRES_PASSWORD -u OWNER_DB_PASSWORD -u DATABASE_OWNER_URL ./target/debug/ashiato-server >> "$LOG" 2>&1 & SRV=$!
# timing-ok: 60 回 × 1 秒で、混雑時に長くなる側へだけ外れる起動待ち
for _ in $(seq 1 60); do curl -sf "http://$BIND/healthz" >/dev/null 2>&1 && break; sleep 1; done
curl -s -o /dev/null "http://$BIND/selftest/panic" || true
log_wait_started=$SECONDS
log_wait_deadline=$((log_wait_started + 30))
last_panic_line=''
while (( SECONDS < log_wait_deadline )); do
  if last_panic_line=$(grep -m1 -E 'kind="panic"|未捕捉の異常' "$LOG"); then
    break
  fi
  sleep 1
done
if [ -n "$last_panic_line" ]; then
  echo "未捕捉の異常がログに出た（確認済み）"
else
  echo "NG: わざと落としたのにログに出なかった（待った $((SECONDS - log_wait_started)) 秒、最後に見た値: ${last_panic_line:-なし}）"; sed -n '1,20p' "$LOG"; exit 1
fi
