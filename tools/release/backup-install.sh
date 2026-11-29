#!/usr/bin/env bash
# Windows の本物で、インストール・更新が毎日のバックアップに要る設定と役割を整え、サービスのサーバが
# 組を取れることを見る（ST30 / design D25・D29・D30（仮）。CI の job install-windows）。
#
#   tools/release/backup-install.sh <配る zip> <試験の旧 zip> <試験の新 zip>
#   tools/release/backup-install.sh --self-test   偽の道具で確かめの論理だけを試す（Linux）
#   tools/release/backup-install.sh --list        Scenario の名前
#
# 試験の組み立て（差し込みを読む zip）は、役割を作った直後に止める回・「前の版」の回・予定を待たずに
# 組を取らせる回に使う。ほかは配る zip。終わりに PC を何も入っていない形へ戻す。
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# 観測を出す部品（die・die_seen・ng_report と、命令の記録の包み）。NG の行は部品の口だけが出す（CH16）
. "$root/tools/release/check-ng-observations.sh"
trap 'rc_err=$?; [[ $- != *e* ]] || ng_report "予期しない失敗（行 $LINENO・rc=$rc_err）: $BASH_COMMAND"' ERR
usage() { echo "使い方: $0 <配る zip> <試験の旧 zip> <試験の新 zip> | --self-test | --list" >&2; exit 2; }

scenario_names=(
  '初めてのインストールで、変更の要約が有効になる'
  '写しを取る役割は複製だけを持ち、表の権限を持たない'
  '写しを取る役割の合言葉は設定にあり、それで複製の接続が通る'
  '実行時の役割は複製の権限を持たない'
  '走らせ直しても、写しの役割の合言葉と設定の塊は増えも変わりもしない'
  '写しの役割の合言葉は出力とログに出ない'
  '役割はあるのに合言葉が無いと、新しい合言葉で揃え直す'
  'repair の後に、写しを取る役割の合言葉が設定にあり、それで繋げる'
  'ST30 より前のインストールを更新すると、設定と役割が足される'
  'ST30 より前のインストールを更新しても、記録は変わらない'
  '更新と走らせ直しの後に、合言葉なしの入口と一時の番号が残らない'
  '組の置き場はサーバのサービスだけが書け、本人が読める'
)
list_scenarios() { printf '%s\n' "${scenario_names[@]}"; }

PROGRAM='C:/Program Files/ashiato'
STATE='C:/ProgramData/ashiato'
SETTINGS="$STATE/settings/server.json"
OWNER_SETTINGS="$STATE/settings/owner.json"
SETS="$STATE/backups/sets"
URL='http://127.0.0.1:18700'
DB_PORT=55400
BACKUP_KEY='ASHIATO_BACKUP_ROLE_PASSWORD'
CONF_MARKER='# ashiato backup settings'
SERVICE_ENVIRONMENT_KEY='HKLM\SYSTEM\CurrentControlSet\Services\ashiato-server'
SCREEN_PASSWORD='backup-install-screen-password-0123'
RECORD_SOURCE='backup-install'
WORK=''
SETUP=''
# これまでに見た写しの役割の合言葉（出力とログに無いことを見る・観測で伏せる）
SEEN_PASSWORDS=()

# 観測で伏せる値を 1 行ずつ出す（部品が呼ぶ）。設定が無ければ rc=0、あるのに読めないときだけ rc≠0
ng_secret_values() {
  printf '%s\n' "$SCREEN_PASSWORD" "${SEEN_PASSWORDS[@]}"
  ng_settings_secrets "$SETTINGS" "$OWNER_SETTINGS" || return 1
  [[ ! -e "$SETTINGS" ]] || ng_read_secrets_py "$SETTINGS" "$BACKUP_KEY"
}
ng_inputs() {
  NG_STATE_DIR="$STATE" NG_HEALTHZ_URL="$URL/healthz" NG_OBSERVED_DIR="$WORK/observed"
  NG_SETTINGS_FILES="$SETTINGS"$'\n'"$OWNER_SETTINGS"
  mkdir -p "$NG_OBSERVED_DIR"
}

# ---------------------------------------------------------------------------
# 判定（見た値を受け取るだけ。--self-test が壊れた値で落ちることを見る）
# ---------------------------------------------------------------------------
assert_equal() {
  local actual="$1" expected="$2" what="$3"
  [[ "$actual" == "$expected" ]] || die_seen "$what が違う（期待: $expected）" "$actual"
}

# 値は「LOGIN|REPLICATION|管理者|役割を作れる|継ぐ役割の数|権限のある記録の表の数|記録の表の数」
assert_backup_role() {
  local row="$1" login replication super createrole memberships granted tables
  IFS='|' read -r login replication super createrole memberships granted tables <<<"$row"
  [[ "$login|$replication|$super|$createrole|$memberships|$granted" == 't|t|f|f|0|0' ]] ||
    die_seen '写しを取る役割の属性か権限が違う' "$row"
  [[ "$tables" =~ ^[1-9][0-9]*$ ]] || die_seen '記録の表が無いのに権限を数えた' "$row"
}

# IDENTIFY_SYSTEM の答え（systemid|timeline|xlogpos|dbname）
assert_identify_system() {
  local output="$1"
  [[ "$output" =~ ^[0-9]+\|[0-9]+\|[0-9A-F]+/[0-9A-F]+\| ]] || die_seen '複製の接続が IDENTIFY_SYSTEM に答えない' "$output"
}

assert_password_form() {
  [[ "${#1}" -ge 32 && "$1" != *[[:space:]]* ]] || die "写しを取る役割の合言葉が設定に無いか短い（${#1} 文字）"
}

marker_count() { tr -d '\r' <<<"$1" | grep -Fxc -- "$CONF_MARKER" || true; }

# 文の中に合言葉（$3 以降）が 1 つも無い。値は出さず、何番目かだけを示す
assert_no_password() {
  local text="$1" what="$2" value index=0
  shift 2
  [[ -n "$text" ]] || die "$what が空で、合言葉が無いことを見られない"
  (( $# > 0 )) || die "$what に探す合言葉が無い"
  for value in "$@"; do
    index=$((index + 1))
    [[ -n "$value" ]] || die "$what に探す合言葉が空（$index 番目）"
    ! grep -Fq -- "$value" <<<"$text" || die "$what に写しを取る役割の合言葉がある（$index 番目の値）"
  done
}

# pg_hba.conf の有効な行が、どれも scram-sha-256
assert_scram_only() {
  local effective other
  effective="$(tr -d '\r' <<<"$1" | grep -Ev '^[[:space:]]*(#|$)' || true)"
  [[ -n "$effective" ]] || die_seen 'pg_hba.conf に有効な行が無い' "$1"
  other="$(grep -Ev '[[:space:]]scram-sha-256[[:space:]]*$' <<<"$effective" || true)"
  [[ -z "$other" ]] || die_seen 'pg_hba.conf に scram-sha-256 でない行がある' "$other"
}

assert_only_listener() {
  [[ "$1" == "127.0.0.1:$DB_PORT" ]] || die_seen "DB の待ち受けが 127.0.0.1:$DB_PORT だけでない" "$1"
}

# icacls の出力（$1）を「主体<TAB>権限」の行にする。$2 は icacls に渡した名前（1 行目の先頭に付く）
acl_lines() {
  local name="$2"
  tr -d '\r' <<<"$1" | awk -v name="$name" '
    NR == 1 && index($0, name " ") == 1 { $0 = substr($0, length(name) + 2) }
    { sub(/^[[:space:]]+/, "") }
    /:\(/ { p = index($0, ":("); printf "%s\t%s\n", substr($0, 1, p - 1), substr($0, p + 1) }'
}

# 状態の置き場（$1）は上のフォルダから受け継がず、組の置き場（$2）はサーバのサービス（$3）が書け、
# 本人（$4）は読めて書けず、ほかの主体の項目が無い。$1・$2 は acl_lines の形
assert_sets_acl() {
  local root_lines="$1" lines="$2" server="$3" me="$4" principal perms server_write=0 me_read=0
  [[ -n "$root_lines" ]] || die '状態の置き場の権限を読めない'
  ! grep -Fq '(I)' <<<"$root_lines" || die_seen '状態の置き場が上のフォルダの権限を受け継いでいる' "$root_lines"
  [[ -n "$lines" ]] || die '組の置き場の権限を読めない'
  while IFS=$'\t' read -r principal perms; do
    if [[ "${principal,,}" == "${server,,}" ]]; then
      grep -Eq '\((M|F)\)' <<<"$perms" && server_write=1
    elif [[ "${principal,,}" == "${me,,}" ]]; then
      grep -Eq '\(RX?\)' <<<"$perms" && me_read=1
      ! grep -Eq '[(,](F|M|W|D|WD|AD|DE|DC|WDAC|WO|WA|WEA|GA|GW)[,)]' <<<"$perms" ||
        die_seen '本人が組の置き場に書ける' "$lines"
    else
      die_seen "組の置き場に余計な主体がある: $principal" "$lines"
    fi
  done <<<"$lines"
  (( server_write )) || die_seen 'サーバのサービスが組の置き場に書けない' "$lines"
  (( me_read )) || die_seen '本人が組の置き場を読めない' "$lines"
}

# postgresql.conf から、変更の要約の塊（印の行と次の設定の行）を除く
strip_backup_block() {
  awk -v marker="$CONF_MARKER" '
    { line = $0; sub(/\r$/, "", line) }
    line == marker { skip = 1; next }
    skip { skip = 0; if (line ~ /^summarize_wal[[:space:]]*=/) next }
    { print }'
}

record_json() { # id
  printf '[{"id":"%s","user_id":"00000000-0000-0000-0000-000000000000","logical_source":"%s","external_id":null,"device_id":"backup-install","origin":"collected","event_time":"2026-09-08T02:00:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,"raw":"{\\"id\\":\\"%s\\"}","payload":{"id":"%s"}}]' \
    "$1" "$RECORD_SOURCE" "$1" "$1"
}

# ---------------------------------------------------------------------------
# Windows の状態を読む・替える
# ---------------------------------------------------------------------------
win() { printf '%s' "${1//\//\\}"; }
PY() { if command -v python >/dev/null 2>&1; then python "$@"; else python3 "$@"; fi; }
json_get() { PY -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8")).get(sys.argv[2], ""))' "$1" "$2" | tr -d '\r'; }
url_password() { PY -c 'import sys, urllib.parse; print(urllib.parse.unquote(urllib.parse.urlparse(sys.argv[1]).password or ""))' "$1" | tr -d '\r'; }
psql_bin() { printf '%s' "$PROGRAM/pgsql/bin/psql.exe"; }

# $1 の役割と合言葉で ashiato の DB に SQL を流す。合言葉は引数に載せない
role_sql() {
  local user="$1" password="$2" sql="$3"
  PGPASSWORD="$password" PGPASSFILE=NUL \
    "$(psql_bin)" -X -A -t -q -w -v ON_ERROR_STOP=1 -h 127.0.0.1 -p "$DB_PORT" -U "$user" -d ashiato -c "$sql" | tr -d '\r'
}
app_sql() { role_sql ashiato_app "$(url_password "$(json_get "$SETTINGS" DATABASE_URL)")" "$1"; }
owner_sql() { role_sql ashiato_owner "$(url_password "$(json_get "$OWNER_SETTINGS" DATABASE_OWNER_URL)")" "$1"; }

# 写しを取る役割の合言葉で、複製の接続を開いて IDENTIFY_SYSTEM を聞く
identify_system() {
  PGPASSWORD="$1" PGPASSFILE=NUL "$(psql_bin)" -X -A -t -q -w -v ON_ERROR_STOP=1 \
    -d "host=127.0.0.1 port=$DB_PORT user=ashiato_backup dbname=postgres replication=true" -c IDENTIFY_SYSTEM | tr -d '\r'
}

# 設定の合言葉を読み、形を見て、それで複製の接続が通ることを見る。合言葉は BACKUP_PASSWORD に置く
BACKUP_PASSWORD=''
assert_replication_works() {
  local output
  BACKUP_PASSWORD="$(json_get "$SETTINGS" "$BACKUP_KEY")"
  assert_password_form "$BACKUP_PASSWORD"
  SEEN_PASSWORDS+=("$BACKUP_PASSWORD")
  output="$(identify_system "$BACKUP_PASSWORD" 2>&1)" || die_seen '設定の合言葉で複製の接続が通らない' "$output"
  assert_identify_system "$output"
  # 合言葉を見ない入口で通ったのではない
  ! identify_system "x$BACKUP_PASSWORD" >/dev/null 2>&1 || die '違う合言葉でも複製の接続が通る'
}

# 設定に写しを取る役割の合言葉が無い。設定を読めなければ落ちる
assert_no_setting_password() {
  local value
  value="$(json_get "$SETTINGS" "$BACKUP_KEY")" || die "$1の設定を読めない"
  [[ -z "$value" ]] || die "$1の設定に写しを取る役割の合言葉がある"
}

backup_role_row() {
  app_sql "SELECT concat_ws('|', r.rolcanlogin, r.rolreplication, r.rolsuper, r.rolcreaterole,
    (SELECT count(*) FROM pg_auth_members m WHERE m.member = r.oid),
    (SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
      WHERE n.nspname = 'core' AND c.relkind IN ('r','p','v','m','f')
        AND (has_table_privilege(r.oid, c.oid, 'SELECT,INSERT,UPDATE,DELETE,TRUNCATE,REFERENCES,TRIGGER')
          OR has_any_column_privilege(r.oid, c.oid, 'SELECT,INSERT,UPDATE,REFERENCES'))),
    (SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
      WHERE n.nspname = 'core' AND c.relkind IN ('r','p','v','m','f')))
    FROM pg_roles r WHERE r.rolname = 'ashiato_backup'"
}
backup_role_count() { app_sql "SELECT count(*) FROM pg_roles WHERE rolname = 'ashiato_backup'"; }
records_fingerprint() {
  owner_sql "SELECT count(*) || ' ' || encode(sha256(convert_to(coalesce(string_agg(t::text, E'\\n' ORDER BY t::text), ''), 'UTF8')), 'hex') FROM core.event t"
}
db_conf() { cat "$STATE/db/17/postgresql.conf"; }

# 端末の出力（$@）と状態の置き場のログの全部。読めないファイルがあれば rc≠0
outputs_and_logs() {
  local directory
  cat "$@" || return 1
  [[ -d "$STATE/logs" ]] || return 1
  for directory in "$STATE/logs" "$STATE/update"; do
    [[ ! -d "$directory" ]] || find "$directory" -type f -exec cat {} + || return 1
  done
}
# 出力（$2 以降のファイル）と状態の置き場のログに、これまでに見た写しの役割の合言葉が 1 つも無い
assert_passwords_not_logged() {
  local what="$1" text
  shift
  text="$(outputs_and_logs "$@")" || die "$what を読み切れない"
  assert_no_password "$text" "$what" "${SEEN_PASSWORDS[@]}"
}

service_state_code() { sc.exe query "$1" 2>/dev/null | tr -d '\r' | awk -F ':' 'toupper($1) ~ /STATE/ { split($2,a," "); print a[1]; exit }'; }
wait_state() {
  local service="$1" code="$2" limit="$3"
  local deadline=$((SECONDS + limit))
  while [[ "$(service_state_code "$service")" != "$code" ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] || die "$service が $limit 秒で状態 $code にならない"
    sleep 1
  done
}
stop_service() { sc.exe stop "$1" >/dev/null 2>&1 || true; wait_state "$1" 1 120; }
start_service() { sc.exe start "$1" >/dev/null 2>&1 || true; wait_state "$1" 4 120; }
wait_healthz() {
  local deadline=$((SECONDS + 180))
  while [[ "$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 "$URL/healthz" || true)" != 200 ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] || die 'サーバが 180 秒で答えない'
    sleep 1
  done
}
wait_database() {
  local deadline=$((SECONDS + 120))
  until app_sql 'SELECT 1' >/dev/null 2>&1; do
    [[ "$SECONDS" -lt "$deadline" ]] || die 'DB が 120 秒で接続を受けない'
    sleep 1
  done
}

# PC を何も入っていない形へ戻す（同じ job の前の段が残した開発版も消す。DB のプロセスと待ち受けを正式版だけにする）
reset_wait_seconds=120
clean_machine() {
  local service deadline
  for service in ashiato-updater ashiato-server ashiato-db ashiato-updater-dev ashiato-server-dev ashiato-db-dev; do
    if sc.exe query "$service" >/dev/null 2>&1; then
      sc.exe stop "$service" >/dev/null 2>&1 || true
      deadline=$((SECONDS + reset_wait_seconds))
      while [[ "$(service_state_code "$service")" != 1 && "$SECONDS" -lt "$deadline" ]]; do sleep 1; done
      sc.exe delete "$service" >/dev/null 2>&1 || true
    fi
  done
  taskkill.exe /F /IM ashiato-updater.exe >/dev/null 2>&1 || true
  taskkill.exe /F /IM ashiato-server.exe >/dev/null 2>&1 || true
  taskkill.exe /F /IM postgres.exe >/dev/null 2>&1 || true
  reg.exe delete 'HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\ashiato' /f >/dev/null 2>&1 || true
  rm -rf "$PROGRAM" "$PROGRAM-dev" 'C:/ProgramData/ashiato-updater' 'C:/ProgramData/ashiato-updater-dev'
  local directory
  for directory in "$STATE" "$STATE-dev"; do
    [[ -e "$directory" ]] || continue
    icacls.exe "$(win "$directory")" /setowner '*S-1-5-32-544' /T /C /L >/dev/null 2>&1 || true
    icacls.exe "$(win "$directory")" /grant '*S-1-5-32-544:(OI)(CI)F' /T /C /L >/dev/null 2>&1 || true
    rm -rf "$directory"
  done
  [[ ! -e "$STATE" && ! -e "$PROGRAM" ]] || die '前の回の入れたものを消せない'
}

unpack() { # zip 名前。展開先のインストーラを SETUP に置く
  local destination="$WORK/zip-$2"
  [[ -d "$destination" ]] || unzip -q "$1" -d "$destination"
  SETUP="$destination/ashiato-setup.exe"
  [[ -f "$SETUP" ]] || die "zip にインストーラが無い: $1"
}

# $1 = 出力のファイル、$2 = インストーラの口、残り = インストーラの環境に置く差し込み（名前=値）。rc はインストーラのもの
run_setup() {
  local output="$1" action="$2" rc=0
  shift 2
  printf '%s\n%s\n' "$SCREEN_PASSWORD" "$SCREEN_PASSWORD" |
    timeout -k 10 600 env "$@" "$SETUP" "$action" >"$output" 2>&1 || rc=$?
  return "$rc"
}
must_setup() { # 何を $@ = run_setup の引数
  local what="$1" rc=0
  shift
  run_setup "$@" || rc=$?
  (( rc == 0 )) || { ng_report "$what が失敗（rc=$rc）" '' 2 "$1"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
}

with_settings_write() {
  local me rc=0
  me="$(whoami.exe /user /fo csv /nh | tr -d '\r' | grep -Eo 'S-1-[0-9-]+' | head -n 1)"
  icacls.exe "$(win "$STATE/settings")" /grant "*$me:(OI)(CI)M" /L >/dev/null
  "$@" || rc=$?
  icacls.exe "$(win "$STATE/settings")" /reset /L >/dev/null
  return "$rc"
}
delete_setting() {
  PY -c 'import json,sys
path, key = sys.argv[1:3]
settings = json.load(open(path, encoding="utf-8"))
settings.pop(key, None)
json.dump(settings, open(path, "w", encoding="utf-8"), indent=2)' "$SETTINGS" "$1"
}

# ---------------------------------------------------------------------------
# 配る zip: 初めてのインストール・走らせ直し・repair
# ---------------------------------------------------------------------------
check_release_zip() {
  local install_out="$WORK/release-install.out" rerun_out="$WORK/release-rerun.out" repair_out="$WORK/release-repair.out"
  unpack "$1" release
  clean_machine
  must_setup '配る zip の初めてのインストール' "$install_out" install
  wait_healthz

  echo '== Scenario: 初めてのインストールで、変更の要約が有効になる'
  assert_equal "$(app_sql 'SHOW summarize_wal')" on 'summarize_wal'
  assert_equal "$(marker_count "$(db_conf)")" 1 'postgresql.conf の印の数'

  echo '== Scenario: 写しを取る役割は複製だけを持ち、表の権限を持たない'
  assert_backup_role "$(backup_role_row)"

  echo '== Scenario: 写しを取る役割の合言葉は設定にあり、それで複製の接続が通る'
  assert_replication_works

  echo '== Scenario: 実行時の役割は複製の権限を持たない'
  assert_equal "$(app_sql 'SELECT rolreplication FROM pg_roles WHERE rolname = current_user')" f 'ashiato_app の REPLICATION'

  echo '== Scenario: 走らせ直しても、写しの役割の合言葉と設定の塊は増えも変わりもしない'
  local before="$BACKUP_PASSWORD"
  must_setup '配る zip の走らせ直し' "$rerun_out" install
  wait_healthz
  [[ "$(json_get "$SETTINGS" "$BACKUP_KEY")" == "$before" ]] || die '走らせ直しで写しを取る役割の合言葉が変わった'
  assert_equal "$(marker_count "$(db_conf)")" 1 '走らせ直しの後の postgresql.conf の印の数'
  assert_replication_works

  echo '== Scenario: 写しの役割の合言葉は出力とログに出ない'
  assert_passwords_not_logged 'インストーラの出力とログ' "$install_out" "$rerun_out"

  echo '== Scenario: repair の後に、写しを取る役割の合言葉が設定にあり、それで繋げる'
  with_settings_write mv "$SETTINGS" "$WORK/server.json.away"
  must_setup 'repair' "$repair_out" repair
  wait_healthz
  assert_replication_works
  [[ "$BACKUP_PASSWORD" != "$before" ]] || die 'repair で写しを取る役割の合言葉が作り直されていない'
  assert_passwords_not_logged 'repair の出力とログ' "$repair_out"
}

# ---------------------------------------------------------------------------
# 試験の zip: 役割を作った直後に止めて走らせ直す
# ---------------------------------------------------------------------------
check_stop_after_role() {
  local stop_out="$WORK/stop.out" rerun_out="$WORK/stop-rerun.out" rc=0
  unpack "$1" new
  clean_machine
  run_setup "$stop_out" install ASHIATO_SETUP_TEST_TRACE=1 ASHIATO_SETUP_TEST_STOP_AT=after-backup-role || rc=$?
  (( rc != 0 )) || die '役割を作った直後に止める差し込みでインストールが進んだ'
  grep -Fq '写しを取る役割を作った直後に停止しました' "$stop_out" ||
    { ng_report '差し込みでない理由で止まった' '' 2 "$stop_out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す

  echo '== Scenario: 役割はあるのに合言葉が無いと、新しい合言葉で揃え直す'
  assert_equal "$(backup_role_count)" 1 '止まった時点の写しを取る役割の数'
  assert_no_setting_password '止まった時点'
  must_setup '役割の後で止まった回の走らせ直し' "$rerun_out" install ASHIATO_SETUP_TEST_TRACE=1
  wait_healthz
  assert_replication_works
  assert_passwords_not_logged '試験の組み立ての出力とログ' "$stop_out" "$rerun_out"
}

# ---------------------------------------------------------------------------
# 更新: ST30 より前の形のインストールから
# ---------------------------------------------------------------------------
send_records() {
  local i id code body="$WORK/ingest.json" response="$WORK/ingest.response"
  owner_sql "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
    VALUES ('$RECORD_SOURCE', 'backup-install', 21600, 'none')" >/dev/null
  for i in 1 2 3; do
    id="$(PY -c 'import uuid; print(uuid.uuid4())' | tr -d '\r')"
    record_json "$id" >"$body"
    code="$(curl -s -o "$response" -w '%{http_code}' -H "Authorization: Bearer $(json_get "$SETTINGS" API_TOKEN)" \
      -H 'Content-Type: application/json' --data-binary "@$(cygpath -m "$body")" "$URL/ingest" || true)"
    [[ "$code" == 200 ]] && grep -Eq '"accepted"[[:space:]]*:[[:space:]]*true' "$response" ||
      die_seen "記録が受理されない（HTTP $code）" "$(cat "$response" 2>/dev/null || true)"
  done
}

# 「前の版」の zip は同じ commit から版番号だけを替えて組むので、ST30 の整えを含む。入れた後に、ST30 より前の
# インストールの形（要約の設定・写しの役割・設定の合言葉・組の置き場が無い）へ戻す
make_pre_st30() {
  local conf="$STATE/db/17/postgresql.conf" hba="$STATE/db/17/pg_hba.conf" file
  stop_service ashiato-server
  stop_service ashiato-db
  for file in "$conf" "$hba"; do
    takeown.exe /F "$(win "$file")" /A >/dev/null
    icacls.exe "$(win "$file")" /grant '*S-1-5-32-544:(M)' /L >/dev/null
  done
  strip_backup_block <"$conf" >"$WORK/postgresql.conf"
  cat "$WORK/postgresql.conf" >"$conf"
  # 管理者の合言葉は保存されないので、役割を消す間だけ手元の管理者の入口を開ける
  cp "$hba" "$WORK/pg_hba.saved"
  { echo 'host all ashiato 127.0.0.1/32 trust'; cat "$WORK/pg_hba.saved"; } >"$hba"
  start_service ashiato-db
  wait_database
  PGPASSFILE=NUL "$(psql_bin)" -X -q -w -v ON_ERROR_STOP=1 -h 127.0.0.1 -p "$DB_PORT" -U ashiato -d postgres \
    -c 'DROP ROLE ashiato_backup' || die '前の版の形にするための役割の削除に失敗'
  stop_service ashiato-db
  cat "$WORK/pg_hba.saved" >"$hba"
  for file in "$conf" "$hba"; do icacls.exe "$(win "$file")" /reset /L >/dev/null; done
  with_settings_write delete_setting "$BACKUP_KEY"
  takeown.exe /F "$(win "$SETS")" /A /R /D Y >/dev/null
  icacls.exe "$(win "$SETS")" /grant '*S-1-5-32-544:(OI)(CI)F' /T /C /L >/dev/null
  rm -rf "$SETS"
  start_service ashiato-db
  start_service ashiato-server
  wait_healthz
}

assert_pre_st30() {
  local conf
  # 「無い」を見る前に、読めたことを確かめる（読めないと空になり、無いのと同じに見える）
  conf="$(db_conf)" || die '前の版の postgresql.conf を読めない'
  assert_equal "$(app_sql 'SHOW summarize_wal')" off '前の版の summarize_wal'
  assert_equal "$(marker_count "$conf")" 0 '前の版の postgresql.conf の印の数'
  assert_equal "$(backup_role_count)" 0 '前の版の写しを取る役割の数'
  assert_no_setting_password '前の版'
  [[ ! -e "$SETS" ]] || die '前の版に組の置き場がある'
  assert_scram_only "$(cat "$STATE/db/17/pg_hba.conf")"
}

db_listeners() {
  local pid
  for pid in $(tasklist.exe /FI 'IMAGENAME eq postgres.exe' /FO CSV /NH | tr -d '\r' | cut -d, -f2 | tr -d '"'); do
    netstat.exe -ano -p tcp | tr -d '\r' | awk -v pid="$pid" '$NF == pid && /LISTEN/ { print $2 }'
    netstat.exe -ano -p tcpv6 | tr -d '\r' | awk -v pid="$pid" '$NF == pid && /LISTEN/ { print $2 }'
  done | sort -u
}

assert_no_temporary_entry() { # いつの後か
  local file commands
  for file in repair.pg_hba.conf repair.pg_ident.conf repair-db.log; do
    [[ ! -e "$STATE/settings/$file" ]] || die "$1: 一時のファイルが残った: $file"
  done
  commands="$(powershell.exe -NoProfile -NonInteractive -Command \
    "Get-CimInstance Win32_Process -Filter \"Name='postgres.exe'\" | Select-Object -ExpandProperty CommandLine" | tr -d '\r')"
  [[ -n "$commands" ]] || die "$1: DB のプロセスの起こし方を読めない"
  ! grep -Fiq 'hba_file' <<<"$commands" || die_seen "$1: DB が一時の接続の規則で動いている" "$commands"
  assert_scram_only "$(cat "$STATE/db/17/pg_hba.conf")"
  assert_only_listener "$(db_listeners)"
}

check_update() {
  local old_out="$WORK/old-install.out" update_out="$WORK/update.out" rerun_out="$WORK/update-rerun.out" before
  clean_machine
  unpack "$1" old
  must_setup '前の版の初めてのインストール' "$old_out" install
  wait_healthz
  send_records
  before="$(records_fingerprint)"
  [[ "$before" =~ ^3\ [0-9a-f]{64}$ ]] || die_seen '前の版の記録の件数と指紋を控えられない' "$before"
  make_pre_st30
  assert_pre_st30

  unpack "$2" new
  must_setup '更新' "$update_out" install ASHIATO_SETUP_TEST_TRACE=1
  wait_healthz

  echo '== Scenario: ST30 より前のインストールを更新すると、設定と役割が足される'
  "$PROGRAM/ashiato-server.exe" --version | grep -Fq '0.5.0' || die '更新の後のサーバが新しい版でない'
  assert_equal "$(app_sql 'SHOW summarize_wal')" on '更新の後の summarize_wal'
  assert_equal "$(marker_count "$(db_conf)")" 1 '更新の後の postgresql.conf の印の数'
  assert_backup_role "$(backup_role_row)"
  assert_replication_works

  echo '== Scenario: ST30 より前のインストールを更新しても、記録は変わらない'
  assert_equal "$(records_fingerprint)" "$before" '更新の後の記録の件数と指紋'

  echo '== Scenario: 更新と走らせ直しの後に、合言葉なしの入口と一時の番号が残らない'
  assert_no_temporary_entry '更新の後'
  must_setup '更新の後の走らせ直し' "$rerun_out" install ASHIATO_SETUP_TEST_TRACE=1
  wait_healthz
  assert_no_temporary_entry '走らせ直しの後'
  assert_replication_works
  assert_passwords_not_logged '更新の出力とログ' "$update_out" "$rerun_out"
}

# ---------------------------------------------------------------------------
# サービスのサーバが組を取る（check_update が残した新しい版のインストール）
# ---------------------------------------------------------------------------
taken_set() { find "$SETS" -mindepth 2 -maxdepth 2 -name manifest.json ! -path '*.part/*' 2>/dev/null | head -n 1; }

check_service_takes_a_set() {
  local deadline manifest set_dir restored me
  # 差し込みは組がまだ無いときに取る。予定の仕事が先に取っていれば、その組を見る
  reg.exe add "$SERVICE_ENVIRONMENT_KEY" /v Environment /t REG_MULTI_SZ /d ASHIATO_SERVER_TEST_BACKUP_NOW=1 /f >/dev/null ||
    die 'サーバのサービスの環境に差し込みを置けない'
  stop_service ashiato-server
  start_service ashiato-server
  wait_healthz
  deadline=$((SECONDS + 600))
  until manifest="$(taken_set)" && [[ -n "$manifest" ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] ||
      die_seen 'サービスのサーバが 10 分で組を取らない' "$(cat "$STATE/backups/status.json" 2>/dev/null || true)"
    sleep 5
  done
  reg.exe delete "$SERVICE_ENVIRONMENT_KEY" /v Environment /f >/dev/null || die 'サーバのサービスの差し込みを外せない'
  set_dir="${manifest%/manifest.json}"

  echo '== Scenario: 組の置き場はサーバのサービスだけが書け、本人が読める'
  me="$(whoami.exe | tr -d '\r')"
  assert_sets_acl "$(acl_of "$STATE")" "$(acl_of "$SETS")" 'NT SERVICE\ashiato-server' "$me"
  # 取れた組の中も同じ主体だけ
  assert_sets_acl "$(acl_of "$STATE")" "$(acl_of "$set_dir")" 'NT SERVICE\ashiato-server' "$me"

  # 目録のある組が、配った道具だけで組み直せる（premises P3・P6・D30（仮））
  [[ "$set_dir" == *-full && -f "$set_dir/db/backup_manifest" ]] || die "取れた組の形が違う: $set_dir"
  restored="$WORK/restored"
  "$PROGRAM/pgsql/bin/pg_combinebackup.exe" "$(cygpath -m "$set_dir/db")" -o "$(cygpath -m "$restored")" >"$WORK/combine.out" 2>&1 ||
    { ng_report '同梱の pg_combinebackup.exe で組み直せない' '' 2 "$WORK/combine.out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  "$PROGRAM/pgsql/bin/pg_verifybackup.exe" "$(cygpath -m "$restored")" >"$WORK/verify.out" 2>&1 ||
    { ng_report '組み直した DB の確かめが通らない' '' 2 "$WORK/verify.out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  [[ -f "$restored/PG_VERSION" && -f "$restored/global/pg_control" ]] || die '組み直した DB の置き場が揃っていない'
}

acl_of() { acl_lines "$(cd "$1" && icacls.exe . 2>/dev/null)" .; }

run_windows_check() {
  local archive
  [[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]] || die '実地の確かめは Windows（Git Bash）でだけ走る'
  # Git Bash の引数を Windows の場所に読み替えさせない（`/grant` などが場所に化ける）
  export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' PYTHONUTF8=1 PYTHONIOENCODING=utf-8
  for archive in "$@"; do [[ -f "$archive" ]] || die "配布 zip が無い: $archive"; done
  [[ "$1" != *package-windows-test* && "$2" == *package-windows-test* && "$3" == *package-windows-test* ]] ||
    die '引数の順が違う（配る zip・試験の旧 zip・試験の新 zip）'
  WORK="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-backup-install.XXXXXX")"
  trap 'rm -rf "$WORK"' EXIT
  WORK="$(cygpath -m "$WORK")"
  ng_inputs
  powershell.exe -NoProfile -NonInteractive -Command 'Set-Culture ja-JP' || die '地域の設定を ja-JP にできない'

  check_release_zip "$1"
  check_stop_after_role "$3"
  check_update "$2" "$3"
  check_service_takes_a_set
  clean_machine
  echo 'OK: バックアップの実地の確かめ'
}

# ---------------------------------------------------------------------------
# 自己試験（偽の道具と値。Scenario の印は出さない）
# ---------------------------------------------------------------------------
self_test() {
  WORK="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-backup-install-self.XXXXXX")"
  trap 'rm -rf "$WORK"' EXIT
  expect_fail() { ! ("$@") >/dev/null 2>&1 || die "壊れた入力で通った: $1"; }

  assert_equal on on 'x'
  expect_fail assert_equal off on 'x'

  assert_backup_role 't|t|f|f|0|0|12'
  local row
  for row in 'f|t|f|f|0|0|12' 't|f|f|f|0|0|12' 't|t|t|f|0|0|12' 't|t|f|t|0|0|12' 't|t|f|f|1|0|12' \
    't|t|f|f|0|1|12' 't|t|f|f|0|0|0' ''; do
    expect_fail assert_backup_role "$row"
  done

  assert_identify_system '7713602646582202412|1|0/196BDA8|'
  expect_fail assert_identify_system 'psql: error: password authentication failed'
  expect_fail assert_identify_system ''

  local pw='0123456789012345678901234567890123456789012'
  assert_password_form "$pw"
  expect_fail assert_password_form ''
  expect_fail assert_password_form 'short'

  assert_equal "$(marker_count $'a\r\n# ashiato backup settings\r\nsummarize_wal = on')" 1 '印の数'
  assert_equal "$(marker_count $'# ashiato backup settings\n# ashiato backup settings')" 2 '印の数'
  assert_equal "$(marker_count 'a')" 0 '印の数'
  local stripped
  stripped="$(printf 'a = 1\r\n\n# ashiato backup settings\nsummarize_wal = on\nb = 2\n' | strip_backup_block)"
  assert_equal "$stripped" $'a = 1\r\n\nb = 2' '要約の塊を除いた設定'

  assert_no_password 'result=ok' '出力' "$pw"
  expect_fail assert_no_password "x $pw y" '出力' "$pw"
  expect_fail assert_no_password '' '出力' "$pw"
  expect_fail assert_no_password 'x' '出力' ''
  expect_fail assert_no_password 'x' '出力'
  local leak
  leak="$( (assert_no_password "x $pw" '出力' "$pw") 2>&1 || true)"
  ! grep -Fq -- "$pw" <<<"$leak" || die '合言葉を見つけた失敗の出力に値が出る'

  assert_scram_only $'# trust はコメント\r\nlocal all all scram-sha-256\r\nhost replication all 127.0.0.1/32 scram-sha-256\r'
  expect_fail assert_scram_only $'host all all 127.0.0.1/32 scram-sha-256\nhost all ashiato 127.0.0.1/32 trust'
  expect_fail assert_scram_only $'host all all 127.0.0.1/32 sspi map=x'
  expect_fail assert_scram_only '# 何も無い'

  assert_only_listener '127.0.0.1:55400'
  expect_fail assert_only_listener $'127.0.0.1:55400\n127.0.0.1:61000'
  expect_fail assert_only_listener '0.0.0.0:55400'
  expect_fail assert_only_listener ''

  local server='NT SERVICE\ashiato-server' me='runner\admin' root_acl good
  root_acl="$(acl_lines $'. NT SERVICE\\ashiato-server:(OI)(CI)(M)\r\n  runner\\admin:(OI)(CI)(RX)\r\n\r\n1 個のファイル' .)"
  good="$(acl_lines $'. NT SERVICE\\ashiato-server:(I)(OI)(CI)(M)\n  runner\\admin:(I)(OI)(CI)(RX)' .)"
  assert_sets_acl "$root_acl" "$good" "$server" "$me"
  expect_fail assert_sets_acl "$good" "$good" "$server" "$me"
  expect_fail assert_sets_acl "$root_acl" '' "$server" "$me"
  expect_fail assert_sets_acl "$root_acl" "$good"$'\n''BUILTIN\Users'$'\t''(I)(OI)(CI)(RX)' "$server" "$me"
  expect_fail assert_sets_acl "$root_acl" "${good/(RX)/(M)}" "$server" "$me"
  expect_fail assert_sets_acl "$root_acl" "${good/(M)/(RX)}" "$server" "$me"
  expect_fail assert_sets_acl "$root_acl" "$server"$'\t''(I)(OI)(CI)(M)' "$server" "$me"

  local json
  json="$(record_json 11111111-2222-3333-4444-555555555555)"
  PY -c 'import json,sys; r=json.loads(sys.argv[1])[0]; assert r["logical_source"]=="backup-install"; assert json.loads(r["raw"])==r["payload"]' "$json" ||
    die '送る記録の JSON が壊れている'

  # 「合言葉が無い」は、設定を読めたときだけ通る
  SETTINGS="$WORK/server.json"
  printf '{"API_TOKEN":"t"}\n' >"$SETTINGS"
  assert_no_setting_password '自己試験'
  printf '{"%s":"%s"}\n' "$BACKUP_KEY" "$pw" >"$SETTINGS"
  expect_fail assert_no_setting_password '自己試験'
  printf '{' >"$SETTINGS"
  expect_fail assert_no_setting_password '自己試験'
  SETTINGS="$WORK/missing.json"
  expect_fail assert_no_setting_password '自己試験'

  # 合言葉は psql の引数に載せず、環境で渡す
  PROGRAM="$WORK/program"
  mkdir -p "$PROGRAM/pgsql/bin"
  cat >"$PROGRAM/pgsql/bin/psql.exe" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >"${FAKE_ARGS:?}"
printf '%s\n' "${PGPASSWORD:-}" >"${FAKE_ENV:?}"
printf '1|1|0/ABC|\r\n'
EOF
  chmod +x "$PROGRAM/pgsql/bin/psql.exe"
  export FAKE_ARGS="$WORK/psql.args" FAKE_ENV="$WORK/psql.env"
  assert_identify_system "$(identify_system "$pw")"
  grep -Fq 'user=ashiato_backup' "$FAKE_ARGS" && grep -Fq 'replication=true' "$FAKE_ARGS" || die '複製の接続を求めていない'
  ! grep -Fq -- "$pw" "$FAKE_ARGS" || die '合言葉が psql の引数に出る'
  grep -Fxq -- "$pw" "$FAKE_ENV" || die '合言葉を環境で渡していない'
  role_sql ashiato_app "$pw" 'SELECT 1' >/dev/null
  ! grep -Fq -- "$pw" "$FAKE_ARGS" || die '合言葉が psql の引数に出る'

  # 実地の確かめは、--list の全部にちょうど 1 つずつ印を持つ
  local marked
  marked="$(sed -n "s/^  echo '== Scenario: \(.*\)'\$/\1/p" "${BASH_SOURCE[0]}")"
  [[ "$(sort <<<"$marked")" == "$(list_scenarios | sort)" ]] || die_seen '--list と実地の確かめの印が一致しない' "$marked"

  "$root/tools/release/check-ng-observations.sh" "${BASH_SOURCE[0]}" || die '観測の検査に失敗'
  echo 'OK: backup-install の自己試験'
}

[[ "${1:-}" == --list && $# == 1 ]] && { list_scenarios; exit 0; }
[[ "${1:-}" == --self-test && $# == 1 ]] && { self_test; exit 0; }
[[ $# == 3 ]] || usage
run_windows_check "$@"
