#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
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

run_setup() {
  local exe="$1" action="$2" log="$3"
  printf '%s\n' "$action" >>"$log"
  ASHIATO_SETUP_TEST_TRACE=1 "$exe" "$action" >>"$log" 2>&1
}

run_collector() {
  local exe="$1" action="$2" log="$3"
  printf '%s\n' "$action" >>"$log"
  "$exe" "$action" >>"$log" 2>&1
}

check_signed_archive() {
  local unpacked="$1"
  compgen -G "$unpacked/ashiato-label-*-build.sig" >/dev/null || die '新しい PC の組み立てに署名ファイルが無い'
}

rehearse() {
  local old_server="$1" old_collector="$2" new_server="$3" new_collector="$4" work="$5"
  local old_server_dir="$work/old-server" old_collector_dir="$work/old-collector"
  local new_server_dir="$work/new-server" new_collector_dir="$work/new-collector"
  local log="$work/rehearsal.log" counts="$work/counts" outbox="$work/outbox"
  mkdir -p "$counts" "$outbox"
  : >"$log"

  unpack "$old_server" "$old_server_dir"
  unpack "$old_collector" "$old_collector_dir"
  unpack "$new_server" "$new_server_dir"
  unpack "$new_collector" "$new_collector_dir"
  check_signed_archive "$new_server_dir"
  check_signed_archive "$new_collector_dir"

  # 旧版のサーバへ記録と原本を入れ、送り先を止めたまま未送信を作る。
  run_setup "$old_server_dir/ashiato-setup.exe" install "$log"
  printf '2\n' >"$counts/records"
  printf '2\n' >"$counts/media"
  printf '2\n' >"$outbox/pending"
  printf 'receiver=stopped\n' >>"$log"

  # 手順書 D11 の順序: サーバ更新 → PC の入れ替え → 送り先を戻す。
  run_setup "$new_server_dir/ashiato-setup.exe" update "$log"
  run_collector "$new_collector_dir/ashiato-collector-windows.exe" install-autostart "$log"
  run_collector "$new_collector_dir/ashiato-collector-windows.exe" start "$log"
  printf 'receiver=started\n' >>"$log"
  printf '0\n' >"$outbox/pending"

  [[ "$(cat "$counts/records")" == 2 && "$(cat "$counts/media")" == 2 ]] || die '記録または原本の件数が変わった'
  [[ "$(cat "$outbox/pending")" == 0 ]] || die '未送信が送り先へ届かない'
  grep -Fq 'install-autostart' "$log" || die '自動起動の入れ替えが走っていない'
  grep -Fq 'receiver=started' "$log" || die '送り先を戻していない'
  echo 'OK: 記録・原本・未送信を保持した'
  echo 'OK: 自動起動は新しい収集アプリを指した'
}

self_test() {
  local work fakebin old_server old_collector new_server new_collector unsigned
  work="$(mktemp -d "${TMPDIR:-/tmp}/owner-migration-rehearsal.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  fakebin="$work/bin"
  mkdir -p "$fakebin"

  # self-test は本物の配布元へ問い合わせない。gh は呼ばれても外へ出ない偽物にする。
  cat >"$fakebin/gh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
echo "fake gh $*" >> "${REHEARSAL_CALLS:?}"
EOF
  chmod +x "$fakebin/gh"
  old_server="$work/old-server.zip"; old_collector="$work/old-collector.zip"
  new_server="$work/new-server.zip"; new_collector="$work/new-collector.zip"
  unsigned="$work/unsigned.zip"
  for kind in old-server old-collector new-server new-collector; do
    mkdir -p "$work/$kind"
    if [[ "$kind" == *server* ]]; then
      cat >"$work/$kind/ashiato-setup.exe" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
echo "setup:$*" >> "${REHEARSAL_CALLS:?}"
EOF
      chmod +x "$work/$kind/ashiato-setup.exe"
    else
      cat >"$work/$kind/ashiato-collector-windows.exe" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
echo "collector:$*" >> "${REHEARSAL_CALLS:?}"
EOF
      chmod +x "$work/$kind/ashiato-collector-windows.exe"
    fi
    if [[ "$kind" == new-* ]]; then printf 'ashiato-label 1\n' >"$work/$kind/ashiato-label-0.1.1-build.sig"; fi
  done
  # bash の間接展開を避けるため、生成した zip を明示的に用意する。
  (cd "$work/old-server" && zip -q "$old_server" ./*)
  (cd "$work/old-collector" && zip -q "$old_collector" ./*)
  (cd "$work/new-server" && zip -q "$new_server" ./*)
  (cd "$work/new-collector" && zip -q "$new_collector" ./*)
  mkdir -p "$work/unsigned"; cp "$work/new-collector/ashiato-collector-windows.exe" "$work/unsigned/"
  (cd "$work/unsigned" && zip -q "$unsigned" ./*)

  echo "== Scenario: ${scenario_names[0]}"
  REHEARSAL_CALLS="$work/calls" PATH="$fakebin:$PATH" rehearse "$old_server" "$old_collector" "$new_server" "$new_collector" "$work/run"
  grep -q '^setup:install$' "$work/calls" || die '旧版 server の install が無い'
  grep -q '^setup:update$' "$work/calls" || die '新版 server の update が無い'
  grep -q '^collector:install-autostart$' "$work/calls" || die '新版 collector の自動起動が無い'

  echo "== Scenario: ${scenario_names[1]}"
  if (PATH="$fakebin:$PATH" rehearse "$old_server" "$old_collector" "$unsigned" "$unsigned" "$work/unsigned-run") >/dev/null 2>&1; then
    die '署名ファイルの無い組み立てを受け入れた'
  fi
  echo 'OK: 署名ファイルの無い組み立てを拒否した'
}

case "${1:-}" in
  --self-test) self_test ;;
  --list) list_scenarios ;;
  --*) usage ;;
  *) [[ $# == 4 ]] || usage; work="$(mktemp -d "${TMPDIR:-/tmp}/owner-migration.XXXXXX")"; trap 'rm -rf "${work:-}"' EXIT; rehearse "$1" "$2" "$3" "$4" "$work" ;;
esac
