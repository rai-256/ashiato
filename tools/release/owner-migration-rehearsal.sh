#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
. "$root/tools/release/test-label-env.sh"
die() { echo "NG: $*" >&2; exit 1; }

# 置き場 <dir> の中のファイルを zip <archive> に平らに入れる。Windows の Git Bash には zip が無いので
# PowerShell の Compress-Archive に寄せる（label-embed-check.sh の make_zip・build.sh と同じ順。CI の install-windows /
# owner-migration-windows が rc=127 の zip: command not found で落ちた）。<files> を省くと <dir> の全ファイル
zip_files() {
  local archive="$1" dir="$2" f ps_archive ps_list=""
  shift 2
  local files=("$@")
  ((${#files[@]})) || { files=(); while IFS= read -r -d '' f; do files+=("${f##*/}"); done < <(find "$dir" -maxdepth 1 -type f -print0); }
  ((${#files[@]})) || die "zip に入れるファイルが無い: $dir"
  if command -v zip >/dev/null 2>&1; then
    (cd "$dir" && zip -q "$archive" "${files[@]}")
  elif command -v powershell.exe >/dev/null 2>&1; then
    ps_archive="$archive"
    if command -v cygpath >/dev/null 2>&1; then ps_archive="$(cygpath -w "$archive")"; fi
    for f in "${files[@]}"; do
      if command -v cygpath >/dev/null 2>&1; then f="$(cygpath -w "$dir/$f")"; else f="$dir/$f"; fi
      ps_list+="${ps_list:+,}'$f'"
    done
    powershell.exe -NoProfile -NonInteractive -Command \
      "\$ErrorActionPreference = 'Stop'; Compress-Archive -LiteralPath @($ps_list) -DestinationPath '$ps_archive' -Force" ||
      die "PowerShell で zip を組めない: $archive"
  else
    die 'zip を作る道具が無い（zip / PowerShell）'
  fi
}

# check_scenarios.py が静的に拾えるよう、下の配列と同じ名前を印として並べる（実行時は echo で出す）。
# Scenario: 0.1.0 のサーバと PC の収集アプリから移しても、記録と原本と未送信を失わない
# Scenario: 移した後の PC には、署名ファイルの無い組み立てが入らない
scenario_names=(
  '0.1.0 のサーバと PC の収集アプリから移しても、記録と原本と未送信を失わない'
  '移した後の PC には、署名ファイルの無い組み立てが入らない'
)

usage() {
  echo "使い方: $0 --self-test | --list | <旧server.zip> <旧collector.zip> <新server.zip> <新collector.zip>" >&2
  return 2
}

list_scenarios() { printf '%s\n' "${scenario_names[@]}"; }

native_path() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else printf '%s\n' "$1"; fi
}

unpack() {
  local archive="$1" destination="$2"
  [[ -f "$archive" ]] || die "配布 zip が無い: $archive"
  rm -rf "$destination"
  mkdir -p "$destination"
  unzip -q "$archive" -d "$destination"
  # package.sh writes the signature beside the zip, not inside it.
  local signature
  signature="$(dirname "$archive")"/ashiato-label-*-build.sig
  compgen -G "$signature" >/dev/null && cp -f $signature "$destination/" || true
}

check_signed_archive() {
  local archive="$1"
  compgen -G "$(dirname "$archive")/ashiato-label-*-build.sig" >/dev/null ||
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

# 手順書（docs/owner-migration.md §2-4）どおり、サーバを移した後に新しいインストーラで last-received を走らせる
# （0.1.x のサーバには無いので、移す前には走らせない。review/code.md R3）
run_last_received() {
  local exe="$1" log="$2" out
  printf 'last-received\n' >>"$log"
  out="$(ASHIATO_SETUP_TEST_LABEL_PUBKEY="${ASHIATO_SETUP_TEST_LABEL_PUBKEY:-}" "$exe" last-received 2>>"$log")" ||
    die 'サーバを移した後の last-received が失敗した'
  printf '%s\n' "$out" >>"$log"
  grep -F '"kind":"status"' <<<"$out" | grep -Fq "\"device_id\":\"$ASHIATO_DEVICE_ID\"" ||
    die "last-received に端末 $ASHIATO_DEVICE_ID の判定の行が無い"
}

run_collector_autostart() {
  local exe="$1" log="$2" signed="${3:-0}"
  printf '%s\n' '--config-from-env --install-autostart' >>"$log"
  ASHIATO_EXPECT_SIGNED="$signed" ASHIATO_CONFIG_FROM_ENV=1 ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY="${ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY:-}" \
    "$exe" --config-from-env --install-autostart >>"$log" 2>&1
}

run_collector() {
  local exe="$1" log="$2" state_dir="${3:-${ASHIATO_STATE_DIR:-}}"
  printf '%s\n' '--config-from-env --collect' >>"$log"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    REHEARSAL_PHASE=new "$exe" --collect >>"$log" 2>&1
    [[ "$(<"$REHEARSAL_WORK/pending")" == 0 ]] || {
      echo 'NG: 収集アプリが未送信を送り切らずに終了した' >&2
      return 1
    }
  else
    [[ -n "$state_dir" ]] || {
      echo 'NG: 収集アプリの状態置き場が無い' >&2
      return 1
    }
    # 旧版を timeout で止めた直後は、新しい収集アプリが「ロックを持たない前の版が動いているかもしれない」
    # （CH37 の launch.rs D9。生存印 120 秒・止まっていた期間の印 150 秒）として already_running で断って終わる。
    # 本物の守りはそのままにして、断られた間は印が古くなるまで起こし直す（CI run 50255701931 で、
    # 断られた 1 回目のまま outbox を確かめて落ちた）
    local rc before after deadline=$((SECONDS + 240))
    while :; do
      before="$(already_running_count "$state_dir")"
      set +e
      ASHIATO_CONFIG_FROM_ENV=1 timeout 45s "$exe" --config-from-env --collect >>"$log" 2>&1
      rc=$?
      set -e
      after="$(already_running_count "$state_dir")"
      if (( after > before )) && [[ "$SECONDS" -lt "$deadline" ]]; then
        printf '%s\n' 'collector refused as already_running; retrying after the previous-version marks go stale' >>"$log"
        sleep 10
        continue
      fi
      break
    done
    [[ "$rc" == 0 || "$rc" == 124 ]] || return "$rc"
  fi
}

# 収集アプリの記録の already_running の行の数（記録が無ければ 0）
already_running_count() {
  local f="$1/collector.log"
  [[ -f "$f" ]] || { echo 0; return 0; }
  { grep -c 'kind=already_running' "$f" || true; } | tr -d '\r'
}

run_old_collector_blocked() {
  local exe="$1" log="$2"
  printf '%s\n' '--config-from-env --collect (receiver stopped)' >>"$log"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    REHEARSAL_PHASE=old "$exe" --collect >>"$log" 2>&1
  else
    set +e
    ASHIATO_CONFIG_FROM_ENV=1 ASHIATO_BASE_URL='http://127.0.0.1:1' timeout 20s \
      "$exe" --config-from-env --collect >>"$log" 2>&1
    local rc=$?
    set -e
    [[ "$rc" == 124 ]] || return "$rc"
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
  local records="$work/records.json" original_a="$work/original-a.bin" original_b="$work/original-b.bin" sha_a sha_b
  printf 'migration-original-a\n' >"$original_a"; printf 'migration-original-b\n' >"$original_b"
  sha_a="$(sha256sum "$original_a" | awk '{print $1}')"
  sha_b="$(sha256sum "$original_b" | awk '{print $1}')"
  cat >"$records" <<EOF
[{"id":"10000000-0000-4000-8000-000000000001","user_id":"$user","logical_source":"c01-photo","external_id":"$sha_a","device_id":"owner-pc","origin":"collected","event_time":"2026-12-15T00:00:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,"raw":"migration-original-a","payload":{"sha256":"$sha_a","display_name":"migration-a"}},{"id":"10000000-0000-4000-8000-000000000002","user_id":"$user","logical_source":"c01-photo","external_id":"$sha_b","device_id":"owner-pc","origin":"collected","event_time":"2026-12-15T00:01:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,"raw":"migration-original-b","payload":{"sha256":"$sha_b","display_name":"migration-b"}}]
EOF
  # 入れた直後のサーバは待ち受けを開くまで少しかかる。healthz が 200 になるまで待ってから入れる
  local deadline=$((SECONDS + 180))
  until [[ "$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 "$base/healthz" || true)" == 200 ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] || die '0.1.0 のサーバが 180 秒で答えない'
    sleep 1
  done
  seed_request "$work" "$log" '記録の取り込み' "${auth[@]}" -X POST "$base/ingest" --data-binary @"$records"
  prepare_old_media_dir "$work"
  for original in "$original_a" "$original_b"; do
    sha="$(sha256sum "$original" | awk '{print $1}')"
    seed_request "$work" "$log" '原本の受け取り' "${auth[@]}" -X PUT "$base/media/originals/$sha?user_id=$user&logical_source=c01-photo" --data-binary @"$original"
  done
}

# 0.1.0（de49710d1）のサーバは原本の置き場（状態の置き場の下の media）そのものを作らず、0.1.0 のインストーラも
# 作らない。置き場が無いと原本の受け取りは 503 storage_unavailable になる（CI run 50074181082。review/code.md R32）。
# 原本を持つ本人の PC と同じ形にするため、積む前に置き場を作る。状態の置き場は継承を切ってサーバの書き（M）と
# 本人の読み（RX）だけを持つので、作る間だけ管理者にその置き場自身への書きを足し、作った後に足す前の ACL へ戻す（media は
# 継承でサーバの書きと本人の読みだけを持つ。0.1.0 のサーバが自分で作った場合と同じ ACL）。
# 管理者の許可を名指しで外す（`/remove:g`）と、0.1.0 のインストーラが管理者に付けた許可があればそれまで外れるので、
# 足す前の ACL を `/save` で控えて `/restore` で戻す（review/code.md R46 の (1)）。
# 控えは予行の作業の置き場（EXIT の trap が消す）に置くので、途中で die しても残らない（review/code.md R49 の (3)）
prepare_old_media_dir() {
  local work="$1" state='C:/ProgramData/ashiato' media='C:/ProgramData/ashiato/media' acl
  [[ -d "$media" ]] && return 0
  mkdir -p "$work/old-state-acl"
  acl="$work/old-state-acl/acl"
  MSYS2_ARG_CONV_EXCL='*' icacls.exe 'C:\ProgramData\ashiato' /save "$(native_path "$acl")" >/dev/null ||
    die '状態の置き場の ACL を控えられない'
  MSYS2_ARG_CONV_EXCL='*' icacls.exe 'C:\ProgramData\ashiato' /grant '*S-1-5-32-544:(F)' >/dev/null ||
    die '原本の置き場を作るために、状態の置き場へ管理者の書きを足せない'
  local made=0
  mkdir "$media" && made=1
  MSYS2_ARG_CONV_EXCL='*' icacls.exe 'C:\ProgramData' /restore "$(native_path "$acl")" >/dev/null ||
    die '状態の置き場の ACL を、管理者の書きを足す前へ戻せない'
  rm -rf "$work/old-state-acl"
  [[ "$made" == 1 && -d "$state/media" ]] || die '0.1.0 のサーバの原本の置き場を作れない'
}

# 種の要求を 1 つ送る。503 は 60 秒まで送り直し、それでも 2xx でなければ、どの要求が何を返したかを出して止まる
# （curl -f は本文を捨て、どの要求の 503 かも分からなかった。ST64 の CI run 50054938881）
seed_request() {
  local work="$1" log="$2" what="$3"; shift 3
  local body="$work/seed-response" code deadline=$((SECONDS + 60))
  while :; do
    code="$(curl -sS -o "$body" -w '%{http_code}' "$@" || true)"
    [[ "$code" == 2?? ]] && { cat "$body" >>"$log"; return 0; }
    [[ "$code" == 503 && "$SECONDS" -lt "$deadline" ]] || break
    sleep 2
  done
  die "$what が HTTP $code を返した: $(head -c 300 "$body" 2>/dev/null || true)"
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

capture_pending_ids() {
  local work="$1" state_dir="$2"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    [[ "$REHEARSAL_WORK/pending.ids" == "$work/pending.ids" ]] ||
      cp "$REHEARSAL_WORK/pending.ids" "$work/pending.ids"
  else
    jq -er 'select(.id != null) | .id' "$state_dir/outbox.jsonl" 2>/dev/null | tr -d '\r' >"$work/pending.ids" ||
      die '移行前の未送信 ID を控えられない'
  fi
  [[ -s "$work/pending.ids" ]] || die '移行前の未送信 ID が無い'
}

check_pending_ids_delivered() {
  local work="$1" state_dir="$2"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    if comm -23 <(sort -u "$work/pending.ids") <(sort -u "$work/server.received.ids") | grep -q .; then
      die '控えた未送信 ID が送り先へ届かない'
    fi
    return
  fi
  local outbox="$state_dir/outbox.jsonl"
  while IFS= read -r id; do
    if jq -e --arg id "$id" 'select(.id == $id)' "$outbox" >/dev/null 2>&1; then
      report_delivery_failure "$work" "$state_dir"
      die "移行前の未送信 ID が outbox に残っている: $id"
    fi
  done <"$work/pending.ids"

  local settings='C:/ProgramData/ashiato/settings/owner.json'
  local psql='C:/Program Files/ashiato/pgsql/bin/psql.exe'
  local url
  url="$(jq -r .DATABASE_OWNER_URL "$settings")"
  while IFS= read -r id; do
    [[ "$("$psql" "$url" -Atc "SELECT count(*) FROM core.event WHERE id = '$id'")" == 1 ]] || {
      report_delivery_failure "$work" "$state_dir"
      die "控えた未送信 ID がサーバに届かない: $id"
    }
  done <"$work/pending.ids"
}

# 未送信が届かなかったとき、なぜかを stderr に出す。収集アプリの出力（予行の記録）と collector.log は作業の置き場・
# 状態の置き場にあり、作業の置き場は EXIT の trap が消すので、出さないと CI には NG の 1 行しか残らない
# （ST64 の CI run 50227241224。理由が無いまま推測で直さない）。秘密は出さない（設定の値・トークンは記録に書かれない）
report_delivery_failure() {
  local work="$1" state_dir="$2" log="$1/rehearsal.log" from
  {
    echo '---- 診断: 未送信が届かない ----'
    echo "-- 状態の置き場: $state_dir"
    ls -la "$state_dir" 2>&1 || true
    echo '-- 控えた未送信 ID'
    cat "$work/pending.ids" 2>&1 || true
    echo '-- outbox に残る行（id・logical_source・試行の欄だけ）'
    jq -c '{id, logical_source, attempts, last_error, contract_version}' "$state_dir/outbox.jsonl" 2>&1 | head -n 40 || true
    echo "-- outbox の行数: $(wc -l <"$state_dir/outbox.jsonl" 2>/dev/null || echo '?')"
    for f in drops.jsonl outbox.enq.jsonl unsent-notice.json; do
      [[ -f "$state_dir/$f" ]] || continue
      echo "-- $f（末尾）"
      tail -n 20 "$state_dir/$f" 2>&1 || true
    done
    echo '-- collector.log（末尾 120 行）'
    tail -n 120 "$state_dir/collector.log" 2>&1 || true
    echo '-- 予行の記録（新しい収集アプリを走らせた所から。末尾 120 行）'
    from="$(grep -n '^receiver=started$' "$log" 2>/dev/null | tail -n 1 | cut -d: -f1)"
    # 印より前はインストーラの出力（試験の合言葉を含みうる）なので出さない
    if [[ -n "$from" ]]; then tail -n +"$from" "$log" | tail -n 120; else echo '（receiver=started の印が無い）'; fi
    echo "-- サーバの healthz: $(curl -s -o /dev/null -w '%{http_code}' --max-time 5 "${ASHIATO_BASE_URL:-http://127.0.0.1:18700}/healthz" 2>/dev/null || echo 失敗)"
    echo '---- 診断ここまで ----'
  } >&2
}

check_autostart() {
  local collector_dir="$1"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    grep -Fq "$collector_dir/ashiato-collector-windows.exe" "$collector_dir/autostart.cmd" ||
      die '自動起動が新しい収集アプリを指さない'
  else
    local startup="${APPDATA:?APPDATA が無い}/Microsoft/Windows/Start Menu/Programs/Startup/ashiato-collector.cmd"
    local expected
    expected="$(native_path "$collector_dir/ashiato-collector-windows.exe")"
    grep -Fq "$expected" "$startup" ||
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
  check_signed_archive "$new_server"; check_signed_archive "$new_collector"

  echo "== Scenario: ${scenario_names[0]}"
  use_test_label_key_for "$new_server" || die '試験の公開鍵を渡せない'
  run_setup "$old_server_dir/ashiato-setup.exe" "$log"
  seed_server "$work" "$log"
  export ASHIATO_CONFIG_FROM_ENV=1
  export ASHIATO_BASE_URL="${ASHIATO_MIGRATION_BASE_URL:-http://127.0.0.1:18700}"
  export ASHIATO_API_TOKEN="${ASHIATO_MIGRATION_API_TOKEN:-${ASHIATO_API_TOKEN:-}}"
  if [[ -z "$ASHIATO_API_TOKEN" && "${REHEARSAL_FAKE:-}" != 1 ]]; then
    export ASHIATO_API_TOKEN="$(jq -r .API_TOKEN C:/ProgramData/ashiato/settings/server.json)"
  fi
  export ASHIATO_USER_ID="${ASHIATO_MIGRATION_USER_ID:-00000000-0000-0000-0000-000000000000}"
  export ASHIATO_DEVICE_ID="${ASHIATO_MIGRATION_DEVICE_ID:-owner-pc}"
  local local_app_data="${ASHIATO_MIGRATION_LOCALAPPDATA:-${LOCALAPPDATA:-}}"
  if [[ "${REHEARSAL_FAKE:-}" != 1 ]]; then
    [[ -n "$local_app_data" ]] || die 'LOCALAPPDATA が無い'
    export ASHIATO_STATE_DIR="$(native_path "$local_app_data/ashiato/collector")"
  else
    export ASHIATO_STATE_DIR="$(native_path "${ASHIATO_MIGRATION_STATE_DIR:-$work/collector-state}")"
  fi
  mkdir -p "$ASHIATO_STATE_DIR"
  printf 'receiver=stopped\n' >>"$log"
  run_old_collector_blocked "$old_collector_dir/ashiato-collector-windows.exe" "$log"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    [[ "$(<"$work/pending")" == 2 ]] || die '旧版 collector が未送信を積まない'
  fi
  capture_pending_ids "$work" "$ASHIATO_STATE_DIR"
  local before pending
  before="$(server_counts "$work")"
  if [[ "${REHEARSAL_FAKE:-}" == 1 ]]; then
    pending="$(wc -l <"$work/pending.ids")"
  else
    pending="$(wc -l <"$work/pending.ids")"
  fi
  [[ "$pending" -gt 0 ]] || die '送り先を止めても未送信が積まれない'
  run_setup "$new_server_dir/ashiato-setup.exe" "$log" 1
  run_collector_autostart "$new_collector_dir/ashiato-collector-windows.exe" "$log" 1
  printf 'receiver=started\n' >>"$log"
  run_collector "$new_collector_dir/ashiato-collector-windows.exe" "$log" "$ASHIATO_STATE_DIR"
  check_pending_ids_delivered "$work" "$ASHIATO_STATE_DIR"
  run_last_received "$new_server_dir/ashiato-setup.exe" "$log"

  local after before_records before_media after_records after_media expected_records
  after="$(server_counts "$work")"
  before_records="${before%%|*}"; before_media="${before##*|}"
  after_records="${after%%|*}"; after_media="${after##*|}"
  expected_records=$((before_records + pending))
  [[ "$after_records" -ge "$expected_records" && "$after_media" == "$before_media" ]] ||
    die "記録または原本の件数が変わった: before=$before pending=$pending after=$after"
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
  grep -Fq '署名ファイルが無い' "$log" || die 'server が署名ファイル無しを理由に拒否していない'
  if run_collector_autostart "$unsigned_collector_dir/ashiato-collector-windows.exe" "$log" 1; then
    die '署名ファイルの無い collector の組み立てを受け入れた'
  fi
  grep -Fq 'ラベルを一度も付けていない組み立て' "$log" || die 'collector が署名ファイル無しを理由に拒否していない'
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
if [[ "$1" == last-received ]]; then
  [[ "$0" == */new-server/* ]] || { echo '不明な引数: last-received' >&2; exit 2; }
  printf '{"kind":"status","user_id":"00000000-0000-0000-0000-000000000000","device_id":"%s","status":"判定できない"}\n' "${ASHIATO_DEVICE_ID:?}"
  echo "setup:$*" >> "${REHEARSAL_CALLS:?}"
  exit 0
fi
[[ "$1" == install && "$*" == *'--profile '* && "$*" == *'--downloads '* ]] || exit 21
if [[ "${ASHIATO_EXPECT_SIGNED:-0}" == 1 ]] && ! compgen -G "$(dirname "$0")/ashiato-label-*-build.sig" >/dev/null; then echo '署名ファイルが無い' >&2; exit 23; fi
echo "setup:$*" >> "${REHEARSAL_CALLS:?}"
EOF
    else
      cat >"$work/$kind/ashiato-collector-windows.exe" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if [[ "${ASHIATO_EXPECT_SIGNED:-0}" == 1 ]] && ! compgen -G "$(dirname "$0")/ashiato-label-*-build.sig" >/dev/null; then echo 'ラベルを一度も付けていない組み立て' >&2; exit 24; fi
[[ "${1:-}" == --config-from-env ]] && shift
case "$1" in
  --install-autostart) printf '%s\n' "$0" > "$(dirname "$0")/autostart.cmd" ;;
  --collect)
    if [[ "${REHEARSAL_PHASE:-}" == old ]]; then
      printf '2\n' > "${REHEARSAL_WORK:?}/pending"
      printf 'old-pending-1\nold-pending-2\n' > "${REHEARSAL_WORK}/pending.ids"
    else
      [[ "${REHEARSAL_REFUSE_COLLECT:-0}" == 1 ]] && exit 0
      [[ "$(<"${REHEARSAL_WORK:?}/pending")" == 2 ]] || exit 25
      printf '0\n' > "${REHEARSAL_WORK}/pending"
      cp "${REHEARSAL_WORK}/pending.ids" "${REHEARSAL_WORK}/server.received.ids"
      printf '5\n' > "${REHEARSAL_WORK}/server.records"
    fi
    printf 'collector:%s\n' "$REHEARSAL_PHASE" >> "${REHEARSAL_WORK}/collector.log" ;;
  *) exit 22 ;;
esac
EOF
    fi
    chmod +x "$work/$kind"/*.exe
  done
  zip_files "$old_server" "$work/old-server"; zip_files "$old_collector" "$work/old-collector"
  zip_files "$new_server" "$work/new-server"; zip_files "$new_collector" "$work/new-collector"
  printf 'ashiato-label 1\n' >"$work/ashiato-label-0.1.1-build.sig"
  mkdir -p "$work/unsigned"; cp "$work/new-collector/ashiato-collector-windows.exe" "$work/unsigned/"
  zip_files "$unsigned" "$work/unsigned"

  :
  REHEARSAL_FAKE=1 REHEARSAL_WORK="$work/run" REHEARSAL_CALLS="$work/calls" \
    ASHIATO_MIGRATION_PROFILE="$work/profile" ASHIATO_MIGRATION_DOWNLOADS="$work/downloads" \
    PATH="$fakebin:$PATH" rehearse "$old_server" "$old_collector" "$new_server" "$new_collector" "$work/run"
  grep -q '^setup:install ' "$work/calls" || die '旧版・新版 server の install が無い'
  grep -q '^setup:last-received$' "$work/calls" || die 'サーバを移した後の last-received が無い'
  grep -q '^--config-from-env --install-autostart$' "$work/run/rehearsal.log" || die '新版 collector の自動起動が無い'
  test -s "$work/run/pending.ids" && test -s "$work/run/server.received.ids" || die '未送信 ID の受け渡しを検証していない'

  mkdir -p "$work/crlf-state" "$work/crlf-capture"
  printf '{"id":"crlf-pending-id"}\n' >"$work/crlf-state/outbox.jsonl"
  cat >"$fakebin/jq" <<'EOF'
#!/usr/bin/env bash
printf 'crlf-pending-id\r\n'
EOF
  chmod +x "$fakebin/jq"
  REHEARSAL_FAKE=0 PATH="$fakebin:$PATH" capture_pending_ids "$work/crlf-capture" "$work/crlf-state"
  [[ "$(<"$work/crlf-capture/pending.ids")" == 'crlf-pending-id' ]] ||
    die 'Windows jq の CRLF を未送信 ID から除去していない'

  mkdir -p "$work/refused"
  printf '2\n' >"$work/refused/pending"
  if REHEARSAL_FAKE=1 REHEARSAL_WORK="$work/refused" REHEARSAL_REFUSE_COLLECT=1 \
      run_collector "$work/new-collector/ashiato-collector-windows.exe" "$work/refused.log" \
      2>"$work/refused.stderr"; then
    die '起動を断った収集アプリを送信成功として扱った'
  fi
  grep -Fq '未送信を送り切らずに終了した' "$work/refused.stderr" ||
    die '無送信終了を拒否した理由が self-test に無い'

  # 未送信が outbox に残ったとき、NG の 1 行だけでなく収集アプリの記録を理由として出す
  mkdir -p "$work/stuck/state"
  printf 'stuck-pending-id\n' >"$work/stuck/pending.ids"
  printf '{"id":"stuck-pending-id","logical_source":"c02-window"}\n' >"$work/stuck/state/outbox.jsonl"
  printf 'WARN send failed: stuck-reason-marker\n' >"$work/stuck/state/collector.log"
  printf 'install secret-before-marker\nreceiver=started\ncollector stuck-run-marker\n' >"$work/stuck/rehearsal.log"
  rm -f "$fakebin/jq"
  if (REHEARSAL_FAKE=0 check_pending_ids_delivered "$work/stuck" "$work/stuck/state") 2>"$work/stuck.stderr"; then
    die 'outbox に残った未送信を届いたとして扱った'
  fi
  grep -Fq 'stuck-reason-marker' "$work/stuck.stderr" && grep -Fq 'stuck-run-marker' "$work/stuck.stderr" ||
    die '未送信が届かない理由（collector.log・予行の記録）を出していない'
  if grep -Fq 'secret-before-marker' "$work/stuck.stderr"; then
    die '新しい収集アプリを走らせる前の記録まで出している'
  fi

}

case "${1:-}" in
  --self-test) self_test ;;
  --list) list_scenarios ;;
  --*) usage ;;
  *) [[ $# == 4 ]] || usage; work="$(mktemp -d "${TMPDIR:-/tmp}/owner-migration.XXXXXX")"; trap 'rm -rf "$work"' EXIT; rehearse "$1" "$2" "$3" "$4" "$work" ;;
esac
