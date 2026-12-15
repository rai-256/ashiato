#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
. "$root/tools/release/test-label-env.sh"
die() { echo "NG: $*" >&2; exit 1; }

scenario_names=(
  '0.1.0 のサーバと PC の収集アプリから移しても、記録と原本と未送信を失わない'
  '移した後の PC には、署名ファイルの無い組み立てが入らない'
)

usage() {
  echo "使い方: $0 --self-test | --list | <旧server.zip> <旧collector.zip> <新server.zip> <新collector.zip>" >&2
  return 2
}

list_scenarios() { printf '%s\n' "${scenario_names[@]}"; }

unpack() {
  local archive="$1" destination="$2"
  [[ -f "$archive" ]] || die "配布 zip が無い: $archive"
  rm -rf "$destination"
  mkdir -p "$destination"
  unzip -q "$archive" -d "$destination"
}

check_signed_archive() {
  local unpacked="$1"
  compgen -G "$unpacked/ashiato-label-*-build.sig" >/dev/null ||
    die '新しい組み立てに署名ファイルが無い'
}

run_setup() {
  local exe="$1" log="$2" signed="${3:-0}" profile="${ASHIATO_MIGRATION_PROFILE:-${USERPROFILE:-}}"
  local downloads="${ASHIATO_MIGRATION_DOWNLOADS:-${profile:+$profile/Downloads}}"
  [[ -n "$profile" && -n "$downloads" ]] || die '移行の profile/downloads が無い'
  printf 'install --profile %s --downloads %s\n' "$profile" "$downloads" >>"$log"
  printf '%s' "${ASHIATO_MIGRATION_INSTALL_INPUT:-$'migration-password-0123\nmigration-password-0123\n'}" |
    ASHIATO_EXPECT_SIGNED="$signed" ASHIATO_SETUP_TEST_TRACE=1 ASHIATO_SETUP_TEST_LABEL_PUBKEY="${ASHIATO_SETUP_TEST_LABEL_PUBKEY:-}" \
      "$exe" install --profile "$profile" --downloads "$downloads" >>"$log" 2>&1
}

run_collector_autostart() {
  local exe="$1" log="$2" signed="${3:-0}"
  printf '%s\n' '--install-autostart' >>"$log"
  ASHIATO_EXPECT_SIGNED="$signed" ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY="${ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY:-}" \
    "$exe" --install-autostart >>"$log" 2>&1
}

run_collector() {
  local exe="$1" log="$2"
  printf '%s\n' '--collect' >>"$log"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    REHEARSAL_PHASE=new "$exe" --collect >>"$log" 2>&1
  else
    timeout 45s "$exe" --collect >>"$log" 2>&1
  fi
}

run_old_collector_blocked() {
  local exe="$1" log="$2"
  printf '%s\n' '--collect (receiver stopped)' >>"$log"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    REHEARSAL_PHASE=old "$exe" --collect >>"$log" 2>&1
  else
    ASHIATO_BASE_URL='http://127.0.0.1:1' timeout 20s "$exe" --collect >>"$log" 2>&1 || true
  fi
}

seed_server() {
  local work="$1" log="$2"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    printf '2\n' >"$work/server.records"
    printf '2\n' >"$work/server.media"
    return
  fi
  local base="${ASHIATO_MIGRATION_BASE_URL:-http://127.0.0.1:18700}"
  local settings='C:/ProgramData/ashiato/settings/server.json'
  local token="${ASHIATO_MIGRATION_API_TOKEN:-$(jq -r .API_TOKEN "$settings")}"
  local user="${ASHIATO_MIGRATION_USER_ID:-00000000-0000-0000-0000-000000000000}"
  [[ -n "$token" && "$token" != null ]] || die 'サーバの API_TOKEN が無い'
  local auth=(-H "Authorization: Bearer $token" -H 'Content-Type: application/json')
  local records="$work/records.json" original_a="$work/original-a.bin" original_b="$work/original-b.bin"
  cat >"$records" <<EOF
[{"id":"10000000-0000-4000-8000-000000000001","user_id":"$user","logical_source":"c02-window","external_id":"migration-1","device_id":"owner-pc","origin":"collected","event_time":"2026-12-15T00:00:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,"raw":"migration-1","payload":{}},{"id":"10000000-0000-4000-8000-000000000002","user_id":"$user","logical_source":"c02-window","external_id":"migration-2","device_id":"owner-pc","origin":"collected","event_time":"2026-12-15T00:01:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,"raw":"migration-2","payload":{}}]
EOF
  printf 'migration-original-a\n' >"$original_a"; printf 'migration-original-b\n' >"$original_b"
  curl -fsS "${auth[@]}" -X POST "$base/ingest" --data-binary @"$records" >>"$log"
  for original in "$original_a" "$original_b"; do
    sha="$(sha256sum "$original" | awk '{print $1}')"
    curl -fsS "${auth[@]}" -X PUT "$base/media/originals/$sha?user_id=$user" --data-binary @"$original" >>"$log"
  done
}

server_counts() {
  local work="$1"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    printf '%s|%s\n' "$(<"$work/server.records")" "$(<"$work/server.media")"
    return
  fi
  local settings='C:/ProgramData/ashiato/settings/owner.json'
  local psql='C:/Program Files/ashiato/pgsql/bin/psql.exe'
  [[ -f "$settings" && -x "$psql" ]] || die '移行後の DB の設定または psql が無い'
  local url
  url="$(jq -r .DATABASE_OWNER_URL "$settings")"
  [[ -n "$url" && "$url" != null ]] || die 'DATABASE_OWNER_URL が無い'
  "$psql" "$url" -Atc "SELECT (SELECT count(*) FROM core.event WHERE logical_source <> 'c02-heartbeat') || '|' || (SELECT count(*) FROM core.media_original)"
}

check_autostart() {
  local collector_dir="$1"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    grep -Fq "$collector_dir/ashiato-collector-windows.exe" "$collector_dir/autostart.cmd" ||
      die '自動起動が新しい収集アプリを指さない'
  else
    local startup="${APPDATA:?APPDATA が無い}/Microsoft/Windows/Start Menu/Programs/Startup/ashiato-collector.cmd"
    grep -Fq "$collector_dir/ashiato-collector-windows.exe" "$startup" ||
      die '自動起動が新しい収集アプリを指さない'
  fi
}

rehearse() {
  local old_server="$1" old_collector="$2" new_server="$3" new_collector="$4" work="$5"
  local old_server_dir="$work/old-server" old_collector_dir="$work/old-collector"
  local new_server_dir="$work/new-server" new_collector_dir="$work/new-collector"
  local log="$work/rehearsal.log"
  mkdir -p "$work"; : >"$log"
  unpack "$old_server" "$old_server_dir"; unpack "$old_collector" "$old_collector_dir"
  unpack "$new_server" "$new_server_dir"; unpack "$new_collector" "$new_collector_dir"
  check_signed_archive "$new_server_dir"; check_signed_archive "$new_collector_dir"

  echo "== Scenario: ${scenario_names[0]}"
  use_test_label_key_for "$new_server" || die '試験の公開鍵を渡せない'
  run_setup "$old_server_dir/ashiato-setup.exe" "$log"
  seed_server "$work" "$log"
  if [[ "${REHEARSAL_FAKE:-}" != 1 ]]; then
    export ASHIATO_BASE_URL="${ASHIATO_MIGRATION_BASE_URL:-http://127.0.0.1:18700}"
    export ASHIATO_API_TOKEN="${ASHIATO_MIGRATION_API_TOKEN:-$(jq -r .API_TOKEN C:/ProgramData/ashiato/settings/server.json)}"
    export ASHIATO_USER_ID="${ASHIATO_MIGRATION_USER_ID:-00000000-0000-0000-0000-000000000000}"
    export ASHIATO_DEVICE_ID="${ASHIATO_MIGRATION_DEVICE_ID:-owner-pc}"
    export ASHIATO_STATE_DIR="${ASHIATO_MIGRATION_STATE_DIR:-$work/collector-state}"
    mkdir -p "$ASHIATO_STATE_DIR"
  fi
  printf 'receiver=stopped\n' >>"$log"
  run_old_collector_blocked "$old_collector_dir/ashiato-collector-windows.exe" "$log"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    [[ "$(<"$work/pending")" == 2 ]] || die '旧版 collector が未送信を積まない'
  fi
  run_setup "$new_server_dir/ashiato-setup.exe" "$log" 1
  run_collector_autostart "$new_collector_dir/ashiato-collector-windows.exe" "$log" 1
  printf 'receiver=started\n' >>"$log"
  run_collector "$new_collector_dir/ashiato-collector-windows.exe" "$log"

  local after
  after="$(server_counts "$work")"
  [[ "$after" == '2|2' ]] || die "記録または原本の件数が変わった: $after"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    [[ "$(<"$work/pending")" == 0 ]] || die '未送信が送り先へ届かない'
  fi
  check_autostart "$new_collector_dir"
  grep -Fq 'receiver=started' "$log" || die '送り先を戻していない'
  echo 'OK: 記録・原本・未送信を保持した'; echo 'OK: 自動起動は新しい収集アプリを指した'

  # Keep the real guard in the rehearsal: remove only the signature files from
  # copies of the installed artifacts and require both Windows executables to
  # reject them before they can modify the installation.
  local unsigned_server_dir="$work/unsigned-server" unsigned_collector_dir="$work/unsigned-collector"
  cp -a "$new_server_dir" "$unsigned_server_dir"; cp -a "$new_collector_dir" "$unsigned_collector_dir"
  rm -f "$unsigned_server_dir"/ashiato-label-*-build.sig "$unsigned_collector_dir"/ashiato-label-*-build.sig
  echo "== Scenario: ${scenario_names[1]}"
  if run_setup "$unsigned_server_dir/ashiato-setup.exe" "$log" 1; then
    die '署名ファイルの無い server の組み立てを受け入れた'
  fi
  if run_collector_autostart "$unsigned_collector_dir/ashiato-collector-windows.exe" "$log" 1; then
    die '署名ファイルの無い collector の組み立てを受け入れた'
  fi
  echo 'OK: 署名ファイルの無い組み立てを拒否した'
}

self_test() {
  local work fakebin old_server old_collector new_server new_collector unsigned
  work="$(mktemp -d "${TMPDIR:-/tmp}/owner-migration-rehearsal.XXXXXX")"; trap "rm -rf '$work'" EXIT
  fakebin="$work/bin"; mkdir -p "$fakebin"
  old_server="$work/old-server.zip"; old_collector="$work/old-collector.zip"
  new_server="$work/new-server.zip"; new_collector="$work/new-collector.zip"; unsigned="$work/unsigned.zip"
  for kind in old-server old-collector new-server new-collector; do
    mkdir -p "$work/$kind"
    if [[ "$kind" == *server* ]]; then
      cat >"$work/$kind/ashiato-setup.exe" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
[[ "$1" == install && "$*" == *'--profile '* && "$*" == *'--downloads '* ]] || exit 21
if [[ "${ASHIATO_EXPECT_SIGNED:-0}" == 1 ]] && ! compgen -G "$(dirname "$0")/ashiato-label-*-build.sig" >/dev/null; then exit 23; fi
echo "setup:$*" >> "${REHEARSAL_CALLS:?}"
EOF
    else
      cat >"$work/$kind/ashiato-collector-windows.exe" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if [[ "${ASHIATO_EXPECT_SIGNED:-0}" == 1 ]] && ! compgen -G "$(dirname "$0")/ashiato-label-*-build.sig" >/dev/null; then exit 24; fi
case "$1" in
  --install-autostart) printf '%s\n' "$0" > "$(dirname "$0")/autostart.cmd" ;;
  --collect)
    if [[ "${REHEARSAL_PHASE:-}" == old ]]; then
      printf '2\n' > "${REHEARSAL_WORK:?}/pending"
    else
      [[ "$(<"${REHEARSAL_WORK:?}/pending")" == 2 ]] || exit 25
      printf '0\n' > "${REHEARSAL_WORK}/pending"
    fi
    printf 'collector:%s\n' "$REHEARSAL_PHASE" >> "${REHEARSAL_WORK}/collector.log" ;;
  *) exit 22 ;;
esac
EOF
    fi
    chmod +x "$work/$kind"/*.exe
    [[ "$kind" == new-* ]] && printf 'ashiato-label 1\n' >"$work/$kind/ashiato-label-0.1.1-build.sig"
  done
  (cd "$work/old-server" && zip -q "$old_server" ./*); (cd "$work/old-collector" && zip -q "$old_collector" ./*)
  (cd "$work/new-server" && zip -q "$new_server" ./*); (cd "$work/new-collector" && zip -q "$new_collector" ./*)
  mkdir -p "$work/unsigned"; cp "$work/new-collector/ashiato-collector-windows.exe" "$work/unsigned/"
  (cd "$work/unsigned" && zip -q "$unsigned" ./*)

  :
  REHEARSAL_FAKE=1 REHEARSAL_WORK="$work/run" REHEARSAL_CALLS="$work/calls" \
    ASHIATO_MIGRATION_PROFILE="$work/profile" ASHIATO_MIGRATION_DOWNLOADS="$work/downloads" \
    PATH="$fakebin:$PATH" rehearse "$old_server" "$old_collector" "$new_server" "$new_collector" "$work/run"
  grep -q '^setup:install ' "$work/calls" || die '旧版・新版 server の install が無い'
  grep -q '^--install-autostart$' "$work/run/rehearsal.log" || die '新版 collector の自動起動が無い'

}

case "${1:-}" in
  --self-test) self_test ;;
  --list) list_scenarios ;;
  --*) usage ;;
  *) [[ $# == 4 ]] || usage; work="$(mktemp -d "${TMPDIR:-/tmp}/owner-migration.XXXXXX")"; trap 'rm -rf "$work"' EXIT; rehearse "$1" "$2" "$3" "$4" "$work" ;;
esac
