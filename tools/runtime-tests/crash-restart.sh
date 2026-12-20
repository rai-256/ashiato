#!/usr/bin/env bash
# CH46 D10: 収集アプリとサーバを、起こしたプロセスだけ異常終了させて再開する試験。
set -Eeuo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
test_name=crash-restart
xfail="$root/tools/runtime-tests/xfail.sh"
work=

cleanup() {
  [[ -z "$work" ]] || rm -rf "$work"
}
trap cleanup EXIT

usage() {
  echo "使い方: $0 <サーバの zip> <収集アプリの zip> | --self-test" >&2
  exit 2
}

# taskkill の対象は必ず PID にする。プロセス名での終了は、試験外の収集アプリを巻き込む。
kill_owned_pid() {
  local pid=$1
  [[ "$pid" =~ ^[0-9]+$ && "$pid" != 0 ]] || return 1
  taskkill.exe /F /PID "$pid" >/dev/null 2>&1
}

# 観測は、DB の行そのものではなく控えた識別子の集合で判定する。
collector_restart_ok() {
  local before=$1 after=$2 duplicates=$3 downtime=$4 require_downtime=$5 id
  [[ "$duplicates" == 0 ]] || return 1
  while IFS= read -r id; do
    [[ -z "$id" ]] || grep -Fxq "$id" <<<"$after" || return 1
  done <<<"$before"
  [[ "$require_downtime" != 1 || "$downtime" == 1 ]]
}

server_restart_ok() {
  local before=$1 after=$2 duplicates=$3 id
  [[ "$duplicates" == 0 ]] || return 1
  while IFS= read -r id; do
    [[ -z "$id" ]] || grep -Fxq "$id" <<<"$after" || return 1
  done <<<"$before"
}

notification_ok() {
  local log=$1
  [[ "$(grep -Fc '記録が届いていない' "$log" 2>/dev/null || true)" == 1 ]]
}

collector_started_ok() {
  [[ "${1:-}" == started ]]
}

other_process_ok() {
  [[ "${1:-}" == stopped && "${2:-}" == alive ]]
}

extract_zip() {
  local archive=$1 destination=$2 native_archive=$1 native_destination=$2
  if command -v unzip >/dev/null 2>&1; then
    unzip -q "$archive" -d "$destination"
  elif command -v powershell.exe >/dev/null 2>&1; then
    command -v cygpath >/dev/null 2>&1 && {
      native_archive=$(cygpath -w "$archive")
      native_destination=$(cygpath -w "$destination")
    }
    powershell.exe -NoProfile -NonInteractive -Command \
      "\$ErrorActionPreference = 'Stop'; Expand-Archive -LiteralPath '$native_archive' -DestinationPath '$native_destination' -Force"
  elif command -v pwsh >/dev/null 2>&1; then
    pwsh -NoProfile -NonInteractive -Command \
      "\$ErrorActionPreference = 'Stop'; Expand-Archive -LiteralPath '$archive' -DestinationPath '$destination' -Force"
  else
    return 1
  fi
}

native_path() {
  local path=$1
  if command -v cygpath >/dev/null 2>&1; then
    cygpath -w "$path"
  else
    printf '%s\n' "$path"
  fi
}

ps_quote() {
  printf "%s" "$1" | sed "s/'/''/g"
}

find_exe() {
  local name=$1 dir=$2
  find "$dir" -type f -iname "$name" -print -quit
}

service_pid() {
  sc.exe queryex ashiato-server | tr -d '\r' | awk -F ':' '
    toupper($1) ~ /PID/ { gsub(/ /, "", $2); print $2; exit }'
}

start_collector() {
  local exe=$1 log=$2
  local native_exe native_log native_err
  native_exe=$(native_path "$exe")
  native_log=$(native_path "$log")
  native_err=$(native_path "$log.err")
  powershell.exe -NoProfile -NonInteractive -Command \
    "(Start-Process -FilePath '$(ps_quote "$native_exe")' -RedirectStandardOutput '$(ps_quote "$native_log")' -RedirectStandardError '$(ps_quote "$native_err")' -PassThru).Id" |
    tr -d '\r\n'
}

start_unredirected_collector() {
  local exe=$1
  local native_exe
  native_exe=$(native_path "$exe")
  powershell.exe -NoProfile -NonInteractive -Command \
    "(Start-Process -FilePath '$(ps_quote "$native_exe")' -PassThru).Id" |
    tr -d '\r\n'
}

process_alive() {
  local pid=$1
  powershell.exe -NoProfile -NonInteractive -Command \
    "if (Get-Process -Id $pid -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }" >/dev/null 2>&1
}

db_query() {
  local sql=$1 psql=${ASHIATO_CRASH_RESTART_PSQL:-psql.exe}
  local url=${ASHIATO_CRASH_RESTART_DATABASE_URL:-}
  [[ -n "$url" ]] || return 2
  command -v "$psql" >/dev/null 2>&1 || return 2
  "$psql" "$url" -X -q -t -A -v ON_ERROR_STOP=1 -c "$sql"
}

db_ids() {
  local device=${ASHIATO_CRASH_RESTART_DEVICE_ID:-}
  [[ -n "$device" ]] || return 2
  db_query "SELECT id::text FROM core.event WHERE logical_source = 'c02-window' AND device_id = '$device' ORDER BY event_time, id"
}

db_duplicates() {
  local device=${ASHIATO_CRASH_RESTART_DEVICE_ID:-}
  [[ -n "$device" ]] || return 2
  db_query "SELECT count(*) - count(DISTINCT content_hash) FROM core.event WHERE logical_source = 'c02-window' AND device_id = '$device'"
}

db_downtime() {
  local device=${ASHIATO_CRASH_RESTART_DEVICE_ID:-}
  [[ -n "$device" ]] || return 2
  db_query "SELECT count(*) FROM core.coverage_span c JOIN core.source s ON s.logical_source = c.logical_source WHERE s.device_id = '$device' AND c.kind = 'stopped' AND c.started_at >= now() - interval '10 minutes'"
}

db_row_count() {
  local device=${ASHIATO_CRASH_RESTART_DEVICE_ID:-}
  [[ -n "$device" ]] || return 2
  db_query "SELECT count(*) FROM core.event WHERE logical_source = 'c02-window' AND device_id = '$device'"
}

wait_for_rows_to_grow() {
  local before=$1 count
  for _ in $(seq 1 60); do
    count=$(db_row_count) || return 2
    [[ "$count" =~ ^[0-9]+$ ]] || return 2
    (( count > before )) && return 0
    sleep 1
  done
  return 1
}

seed_backlog() {
  local state_dir=$1 rows=$2 template=${ASHIATO_CRASH_RESTART_BACKLOG_TEMPLATE:-}
  [[ -n "$state_dir" && -n "$template" && -r "$template" ]] || return 2
  mkdir -p "$state_dir"
  cp "$template" "$state_dir/outbox.jsonl"
  local count
  count=$(wc -l <"$state_dir/outbox.jsonl")
  [[ "$count" =~ ^[0-9]+$ && "$count" -gt 0 && "$count" -le "$rows" ]] || return 1
  : >"$state_dir/outbox.enq.jsonl"
  if command -v python3 >/dev/null 2>&1; then
    python3 - "$state_dir/outbox.jsonl" "$state_dir/outbox.enq.jsonl" <<'PY'
import json, sys
from datetime import datetime, timezone
now = datetime.now(timezone.utc).isoformat().replace('+00:00', 'Z')
with open(sys.argv[1], encoding='utf-8') as src, open(sys.argv[2], 'w', encoding='utf-8') as dst:
    for line in src:
        if line.strip():
            dst.write(json.dumps({'id': json.loads(line)['id'], 'at': now}) + '\n')
PY
  else
    return 2
  fi
}

outbox_ids() {
  local state_dir=$1
  python3 - "$state_dir/outbox.jsonl" <<'PY'
import json, sys
with open(sys.argv[1], encoding='utf-8') as src:
    for line in src:
        if line.strip():
            print(json.loads(line)['id'])
PY
}

age_enqueue_ledger() {
  local state_dir=$1
  local native_dir
  native_dir=$(native_path "$state_dir")
  powershell.exe -NoProfile -NonInteractive -Command \
    "\$path = '$(ps_quote "$(native_path "$state_dir/outbox.enq.jsonl")")'; \$at = (Get-Date).ToUniversalTime().AddHours(-7).ToString('o'); \$lines = @(Get-Content -LiteralPath \$path | ForEach-Object { \$e = \$_ | ConvertFrom-Json; \$e.at = \$at; \$e | ConvertTo-Json -Compress }); [IO.File]::WriteAllLines(\$path, \$lines, (New-Object Text.UTF8Encoding(\$false)))" \
    >/dev/null
  [[ -n "$native_dir" ]]
}

run_windows() {
  local server_zip=$1 collector_zip=$2 server_dir collector_dir collector exe other_exe state_dir
  local owned_pid server_pid before after after_late duplicate downtime toast status backlog_rows other_state rc=0
  local scenario_fast='送信の最中に PC の収集アプリを強制終了し、すぐ起こしても記録が続く'
  local scenario_late='数分おいて起こしても記録が続き、止まっていた期間が残る'
  local scenario_server='取り込みの最中にサーバを強制終了して起こし直しても、欠けも重複も無く届く'
  local scenario_notice='サーバが止まったまま未送信が 6 時間を超えると、PC が届いていないことを知らせる'
  local scenario_pid='強制終了は、試験が起こしたプロセスにだけ向く'
  fail_scenario() { echo "$1" >&2; rc=1; }
  . "$root/tools/runtime-tests/guard.sh"
  runtime_guard || return $?
  work=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-crash-restart.XXXXXX")
  [[ -r "$server_zip" && -r "$collector_zip" ]] || { echo 'zip が無い、または読めない' >&2; return 2; }
  command -v sc.exe >/dev/null 2>&1 || { echo '走らなかった（Windows の sc.exe が無い）' >&2; return 2; }
  command -v taskkill.exe >/dev/null 2>&1 || { echo '走らなかった（Windows の taskkill.exe が無い）' >&2; return 2; }
  server_dir="$work/server"; collector_dir="$work/collector"
  mkdir -p "$server_dir" "$collector_dir"
  extract_zip "$server_zip" "$server_dir" || { echo 'zip を入れられない（サーバ）' >&2; return 2; }
  extract_zip "$collector_zip" "$collector_dir" || { echo 'zip を入れられない（収集アプリ）' >&2; return 2; }
  collector=$(find_exe 'ashiato-collector-windows.exe' "$collector_dir")
  [[ -n "$collector" ]] || { echo '落ちた（収集アプリの exe が無い）' >&2; return 1; }

  # 同じ名前の別プロセスを別の置き場から起こし、試験後も生きていることを控える。
  other_exe="$work/other/ashiato-collector-windows.exe"
  mkdir -p "${other_exe%/*}"; cp "$collector" "$other_exe"
  powershell.exe -NoProfile -NonInteractive -Command \
    "(Start-Process -FilePath '$(ps_quote "$(native_path "$other_exe")")' -PassThru).Id" >"$work/other.pid"
  local other_pid; other_pid=$(tr -d '\r\n' <"$work/other.pid")
  [[ "$other_pid" =~ ^[0-9]+$ ]] || { echo "$scenario_pid" >&2; return 1; }

  state_dir=${ASHIATO_CRASH_RESTART_STATE_DIR:-}
  backlog_rows=${ASHIATO_CRASH_RESTART_BACKLOG_ROWS:-400}
  [[ "$backlog_rows" =~ ^[0-9]+$ && "$backlog_rows" -le 400 ]] || {
    echo '走らなかった（場面ごとの未送信が 400 件を超える）' >&2
    return 2
  }
  seed_backlog "$state_dir" "$backlog_rows" || { echo '走らなかった（未送信を積むための試験用控えが無い）' >&2; return 2; }
  before=$(outbox_ids "$state_dir") || { echo '走らなかった（未送信の識別子を控えられない）' >&2; return 2; }
  [[ -n "$before" ]] || { echo '走らなかった（未送信の識別子を控えられない）' >&2; return 2; }

  # (1) 送信中の収集アプリを 25 秒後、さらに 5 分後に PID で終了する。
  owned_pid=$(start_collector "$collector" "$work/collector-first.out")
  wait_for_rows_to_grow "$(db_row_count)" || fail_scenario "$scenario_fast"
  kill_owned_pid "$owned_pid" || fail_scenario "$scenario_fast"
  sleep 25
  owned_pid=$(start_collector "$collector" "$work/collector-fast-restart.out")
  collector_started_ok "$([[ "$owned_pid" =~ ^[0-9]+$ ]] && echo started || echo refused)" || fail_scenario "$scenario_fast"
  after=$(db_ids) || fail_scenario "$scenario_fast"
  duplicate=$(db_duplicates) || fail_scenario "$scenario_fast"
  collector_restart_ok "$before" "$after" "$duplicate" 0 0 || fail_scenario "$scenario_fast"
  kill_owned_pid "$owned_pid" || true
  seed_backlog "$state_dir" "$backlog_rows" || fail_scenario "$scenario_late"
  before=$(outbox_ids "$state_dir") || fail_scenario "$scenario_late"
  owned_pid=$(start_collector "$collector" "$work/collector-second.out")
  wait_for_rows_to_grow "$(db_row_count)" || fail_scenario "$scenario_late"
  kill_owned_pid "$owned_pid" || fail_scenario "$scenario_late"
  sleep 300
  owned_pid=$(start_collector "$collector" "$work/collector-late-restart.out")
  after_late=$(db_ids) || fail_scenario "$scenario_late"
  duplicate=$(db_duplicates) || fail_scenario "$scenario_late"
  downtime=$(db_downtime) || fail_scenario "$scenario_late"
  collector_restart_ok "$before" "$after_late" "$duplicate" "$downtime" 1 || fail_scenario "$scenario_late"
  kill_owned_pid "$owned_pid" || true

  # (2) 取り込み中のサーバをサービスの PID で終了し、サービスを起こし直す。
  seed_backlog "$state_dir" "$backlog_rows" || fail_scenario "$scenario_server"
  before=$(outbox_ids "$state_dir") || fail_scenario "$scenario_server"
  wait_for_rows_to_grow "$(db_row_count)" || fail_scenario "$scenario_server"
  server_pid=$(service_pid)
  [[ "$server_pid" =~ ^[0-9]+$ && "$server_pid" != 0 ]] || fail_scenario "$scenario_server"
  [[ "$rc" != 0 ]] || kill_owned_pid "$server_pid" || fail_scenario "$scenario_server"
  [[ "$rc" != 0 ]] || sc.exe start ashiato-server >/dev/null || fail_scenario "$scenario_server"
  after=$(db_ids) || fail_scenario "$scenario_server"
  duplicate=$(db_duplicates) || fail_scenario "$scenario_server"
  server_restart_ok "$before" "$after" "$duplicate" || fail_scenario "$scenario_server"

  # (3) 7 時間前の未送信を起こした試験用プロセスに読ませ、通知ログを判定する。
  toast="${ASHIATO_COLLECTOR_TEST_TOAST_LOG:-$work/toast.log}"
  : >"$toast"
  sc.exe stop ashiato-server >/dev/null || fail_scenario "$scenario_notice"
  seed_backlog "$state_dir" "$backlog_rows" || fail_scenario "$scenario_notice"
  age_enqueue_ledger "$state_dir" || fail_scenario "$scenario_notice"
  local toast_pid
  toast_pid=$(ASHIATO_COLLECTOR_TEST_TOAST_LOG="$toast" start_unredirected_collector "$collector") || fail_scenario "$scenario_notice"
  sleep 2
  notification_ok "$toast" || fail_scenario "$scenario_notice"
  kill_owned_pid "$toast_pid" || true
  other_state=alive
  process_alive "$other_pid" || other_state=gone
  other_process_ok stopped "$other_state" || fail_scenario "$scenario_pid"
  if ! taskkill.exe /F /PID "$other_pid" >/dev/null 2>&1; then :; fi
  return "$rc"
}

self_test() (
  local self_work fake_bin calls rc
  self_work=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-crash-restart-self.XXXXXX")
  trap 'rm -rf "$self_work"' EXIT
  fake_bin="$self_work/bin"; calls="$self_work/calls"
  mkdir -p "$fake_bin"; : >"$calls"
  cat >"$fake_bin/taskkill.exe" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"${CRASH_RESTART_CALLS:?}"
exit 0
EOF
  chmod +x "$fake_bin/taskkill.exe"
  echo '== Scenario: 送信の最中に PC の収集アプリを強制終了し、すぐ起こしても記録が続く'
  collector_restart_ok $'a\nb\nc' $'a\nb\nc\nd' 0 0 0 || return 1
  if collector_restart_ok $'a\nb\nc' $'a\nb' 0 0 0; then return 1; fi
  if collector_restart_ok $'a\nb\nc' $'a\nb\nc' 1 0 0; then return 1; fi
  echo '== Scenario: 数分おいて起こしても記録が続き、止まっていた期間が残る'
  collector_restart_ok $'a\nb\nc' $'a\nb\nc\nd' 0 1 1 || return 1
  if collector_restart_ok $'a\nb\nc' $'a\nb\nc\nd' 0 0 1; then return 1; fi
  echo '== Scenario: 取り込みの最中にサーバを強制終了して起こし直しても、欠けも重複も無く届く'
  server_restart_ok $'a\nb\nc' $'a\nb\nc' 0 || return 1
  if server_restart_ok $'a\nb\nc' $'a\nb\nc' 1; then return 1; fi
  if server_restart_ok $'a\nb\nc' $'a\nb' 0; then return 1; fi
  echo '== Scenario: サーバが止まったまま未送信が 6 時間を超えると、PC が届いていないことを知らせる'
  printf '%s\n' '記録が届いていない' >"$self_work/toast.log"
  notification_ok "$self_work/toast.log" || return 1
  : >"$self_work/toast.log"
  if notification_ok "$self_work/toast.log"; then return 1; fi
  echo '== Scenario: 強制終了は、試験が起こしたプロセスにだけ向く'
  collector_started_ok started || return 1
  if collector_started_ok refused; then return 1; fi
  other_process_ok stopped alive || return 1
  if other_process_ok stopped gone; then return 1; fi
  CRASH_RESTART_CALLS="$calls" PATH="$fake_bin:$PATH" kill_owned_pid 123 || return 1
  grep -Fxq '/F /PID 123' "$calls" || return 1
  if grep -q '/IM' "$calls"; then return 1; fi
  echo 'OK: crash-restart self-test'
)

rc=0
if [[ "${1:-}" == --self-test ]]; then
  [[ $# == 1 ]] || usage
  self_test || rc=$?
elif [[ $# == 2 ]]; then
  run_windows "$1" "$2" || rc=$?
else
  usage
fi
[[ "${1:-}" == --self-test ]] && exit "$rc"
"$xfail" apply "$test_name" "$rc"
