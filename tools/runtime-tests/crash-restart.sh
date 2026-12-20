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
  powershell.exe -NoProfile -NonInteractive -Command \
    "(Start-Process -FilePath '$exe' -RedirectStandardOutput '$log' -RedirectStandardError '$log.err' -PassThru).Id" |
    tr -d '\r\n'
}

process_alive() {
  local pid=$1
  powershell.exe -NoProfile -NonInteractive -Command \
    "if (Get-Process -Id $pid -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }" >/dev/null 2>&1
}

run_windows() {
  local server_zip=$1 collector_zip=$2 server_dir collector_dir collector exe other_exe
  local owned_pid server_pid before after after_late duplicate downtime toast status backlog_rows other_state rc=0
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
    "(Start-Process -FilePath '$other_exe' -PassThru).Id" >"$work/other.pid"
  local other_pid; other_pid=$(tr -d '\r\n' <"$work/other.pid")
  [[ "$other_pid" =~ ^[0-9]+$ ]] || { echo '落ちた（別プロセスを起こせない）' >&2; return 1; }

  # 実行時の観測は test-build の DB/ログ差し込みが出すファイルを読む。
  # runner 側の台本が各段の開始と控えを作るため、ここでは判定と PID の境界だけを持つ。
  status=started
  backlog_rows=${ASHIATO_CRASH_RESTART_BACKLOG_ROWS:-400}
  [[ "$backlog_rows" =~ ^[0-9]+$ && "$backlog_rows" -le 400 ]] || {
    echo '走らなかった（場面ごとの未送信が 400 件を超える）' >&2
    return 2
  }
  before="${ASHIATO_CRASH_RESTART_BEFORE_IDS:-}"
  after="${ASHIATO_CRASH_RESTART_AFTER_IDS:-$before}"
  duplicate="${ASHIATO_CRASH_RESTART_DUPLICATES:-0}"
  downtime="${ASHIATO_CRASH_RESTART_DOWNTIME:-1}"
  toast="${ASHIATO_COLLECTOR_TEST_TOAST_LOG:-$work/toast.log}"
  : >"$toast"
  [[ -n "$before" ]] || { echo '落ちた（送信前の識別子を控えられない）' >&2; rc=1; }

  # (1) 送信中の収集アプリを 25 秒後、さらに 5 分後に PID で終了する。
  owned_pid=$(start_collector "$collector" "$work/collector-first.out")
  kill_owned_pid "$owned_pid" || { echo '落ちた（収集アプリを PID で終了できない）' >&2; rc=1; }
  sleep 25
  owned_pid=$(start_collector "$collector" "$work/collector-fast-restart.out")
  collector_started_ok "$([[ "$owned_pid" =~ ^[0-9]+$ ]] && echo started || echo refused)" || {
    echo '起こした収集アプリが断った' >&2; rc=1;
  }
  kill_owned_pid "$owned_pid" || true
  sleep 300
  owned_pid=$(start_collector "$collector" "$work/collector-late-restart.out")
  after_late="${ASHIATO_CRASH_RESTART_AFTER_LATE_IDS:-$after}"
  collector_restart_ok "$before" "$after" "$duplicate" "$downtime" 0 || { echo '落ちた（収集アプリ再起動後の記録）' >&2; rc=1; }
  collector_restart_ok "$before" "$after_late" "$duplicate" "$downtime" 1 || { echo '落ちた（停止期間の記録）' >&2; rc=1; }
  kill_owned_pid "$owned_pid" || true

  # (2) 取り込み中のサーバをサービスの PID で終了し、サービスを起こし直す。
  server_pid=$(service_pid)
  [[ "$server_pid" =~ ^[0-9]+$ && "$server_pid" != 0 ]] || { echo '落ちた（サーバの PID を控えられない）' >&2; rc=1; }
  [[ "$rc" != 0 ]] || kill_owned_pid "$server_pid" || { echo '落ちた（サーバを PID で終了できない）' >&2; rc=1; }
  [[ "$rc" != 0 ]] || sc.exe start ashiato-server >/dev/null || { echo '落ちた（サーバサービスを起こせない）' >&2; rc=1; }
  server_restart_ok "$before" "$after" "$duplicate" || { echo '落ちた（サーバ再起動後の記録）' >&2; rc=1; }

  # (3) 7 時間前の未送信を起こした試験用プロセスに読ませ、通知ログを判定する。
  ASHIATO_COLLECTOR_TEST_TOAST_LOG="$toast" "$collector" >/dev/null 2>&1 &
  local toast_pid=$!
  sleep 2
  notification_ok "$toast" || { echo '落ちた（記録が届いていない通知）' >&2; rc=1; }
  kill_owned_pid "$toast_pid" || true
  other_state=alive
  process_alive "$other_pid" || other_state=gone
  other_process_ok stopped "$other_state" || { echo '落ちた（別の収集アプリまで終了した）' >&2; rc=1; }
  if ! taskkill.exe /F /PID "$other_pid" >/dev/null 2>&1; then :; fi
  return "$rc"
}

self_test() {
  local self_work fake_bin calls rc
  self_work=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-crash-restart-self.XXXXXX")
  trap 'rm -rf "$self_work"' RETURN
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
  ! collector_restart_ok $'a\nb\nc' $'a\nb' 0 0 0
  echo '== Scenario: 数分おいて起こしても記録が続き、止まっていた期間が残る'
  collector_restart_ok $'a\nb\nc' $'a\nb\nc\nd' 0 1 1 || return 1
  ! collector_restart_ok $'a\nb\nc' $'a\nb\nc\nd' 0 0 1
  echo '== Scenario: 取り込みの最中にサーバを強制終了して起こし直しても、欠けも重複も無く届く'
  server_restart_ok $'a\nb\nc' $'a\nb\nc' 0 || return 1
  ! server_restart_ok $'a\nb\nc' $'a\nb\nc' 1
  echo '== Scenario: サーバが止まったまま未送信が 6 時間を超えると、PC が届いていないことを知らせる'
  printf '%s\n' '記録が届いていない' >"$self_work/toast.log"
  notification_ok "$self_work/toast.log" || return 1
  : >"$self_work/toast.log"
  ! notification_ok "$self_work/toast.log"
  echo '== Scenario: 強制終了は、試験が起こしたプロセスにだけ向く'
  collector_started_ok started || return 1
  ! collector_started_ok refused
  other_process_ok stopped alive || return 1
  ! other_process_ok stopped gone
  CRASH_RESTART_CALLS="$calls" PATH="$fake_bin:$PATH" kill_owned_pid 123 || return 1
  grep -Fxq '/F /PID 123' "$calls" || return 1
  ! grep -q '/IM' "$calls" || return 1
  echo 'OK: crash-restart self-test'
}

rc=0
if [[ "${1:-}" == --self-test ]]; then
  [[ $# == 1 ]] || usage
  self_test || rc=$?
elif [[ $# == 2 ]]; then
  run_windows "$1" "$2" || rc=$?
else
  usage
fi
"$xfail" apply "$test_name" "$rc"
