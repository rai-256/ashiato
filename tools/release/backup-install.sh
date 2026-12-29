#!/usr/bin/env bash
# Windows の本物で、インストール・更新が毎日のバックアップに要る設定と役割を整え、サービスのサーバが
# 組を取れることと、`backup-dir` で置き場を選べることを見る（ST30 / design D19・D25・D29・D30・D34〜D37（仮）。
# CI の job install-windows）。別のドライブは VHD で作る（`subst` は権限が元のドライブのものになる）。
#
#   tools/release/backup-install.sh <配る zip> <試験の旧 zip> <試験の新 zip>
#   tools/release/backup-install.sh --leave-offsite-key <試験の zip>   拠点外の鍵だけが残った PC にする
#   tools/release/backup-install.sh --self-test   偽の道具で確かめの論理だけを試す（Linux）
#   tools/release/backup-install.sh --list        Scenario の名前
#
# 試験の組み立て（差し込みを読む zip）は、役割を作った直後に止める回・「前の版」の回・予定を待たずに
# 組を取らせる回・置き場を選ぶ回（権限の読み返しとドライブの種類の差し込み）に使う。ほかは配る zip。終わりに PC を何も入っていない形へ戻す。
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# 観測を出す部品（die・die_seen・ng_report と、命令の記録の包み）。NG の行は部品の口だけが出す（CH16）
. "$root/tools/release/check-ng-observations.sh"
# 試験の zip の公開鍵と署名ファイル（ST64 D8。正式版の系統の入った PC へ入れ直す回はラベルの守りを通る）
. "$root/tools/release/test-label-env.sh"
. "$root/tools/release/least-privilege-check.sh"
trap 'rc_err=$?; [[ $- != *e* ]] || ng_report "予期しない失敗（行 $LINENO・rc=$rc_err）: $BASH_COMMAND"' ERR
usage() { echo "使い方: $0 <配る zip> <試験の旧 zip> <試験の新 zip> | --leave-offsite-key <試験の zip> | --self-test | --list" >&2; exit 2; }

scenario_names=(
  '初めてのインストールで、変更の要約が有効になる'
  '写しを取る役割は複製だけを持ち、表の権限を持たない'
  '写しを取る役割の合言葉は設定にあり、それで複製の接続が通る'
  '実行時の役割は複製の権限を持たない'
  '走らせ直しても、写しの役割の合言葉と設定の塊は増えも変わりもしない'
  '写しの役割の合言葉は出力とログに出ない'
  '役割はあるのに合言葉が無いと、新しい合言葉で揃え直す'
  'repair の後に、写しを取る役割の合言葉が設定にあり、それで繋げる'
  '利用者名を表せない管理者で前の版から更新すると、警告を出して写しの役割を整えずに続ける'
  'ST30 より前のインストールを更新すると、設定と役割が足される'
  'ST30 より前のインストールを更新しても、記録は変わらない'
  '更新と走らせ直しの後に、合言葉なしの入口と一時の番号が残らない'
  '組の置き場は、サーバのサービスと管理者だけが開ける'
  '別のドライブのフォルダを選ぶと、組の置き場と印ができ、サーバが起き直す'
  '選んだ置き場の権限は既定の置き場と同じになる'
  '権限を付けられない置き場は選ばせない'
  'ネットワークの場所と、状態の置き場の中は選ばせない'
  '選び直すと前の置き場の場所を示し、前の組は残る'
  '既定の置き場に戻せる'
  '状態の置き場と同じドライブのフォルダを選ぶと、故障を守らないことを示す'
  '置き場を選んだ後に、書きの権限が残らない'
  '走らせ直しても、選んだ置き場の設定は変わらない'
  '既定の置き場から選ぶと、既定の置き場の組は残り、選んだ置き場は空で始まる'
  '前に使ったフォルダを選び直すと、印は新しくなり、前の組は残る'
  '前からある置き場で権限の読み返しが食い違っても、前の組は消さない'
  '更新しても、選んだ置き場の設定は変わらない'
  'repair で設定を作り直すと、置き場の選び直しを示す'
  '消すと、選んだバックアップの置き場の場所も示し、その組は残る'
  '選んだ置き場も、サーバのサービスと管理者だけが開ける'
  'NTFS のドライブを選ぶと、置き場と印ができ、次の組はそこに取る'
  '画面で作った置き場の権限は、既定の置き場と同じ項目を持つ'
  '権限を持たないファイルシステムのドライブは、一覧で選べず、保存しても断る'
  '状態の置き場と同じドライブも選べ、そう示す'
  '持ち主がほかの利用者の置き場は選ばない'
  'インストーラが作った置き場を、画面から選び直せる'
  '画面で選んだ置き場を、backup-dir で選び直せる'
  '画面で予定と送り先を変えた後に backup-encrypt を走らせても、画面の値は消えない'
  'backup-dir で選んだ後に、画面で暗号化を入れても置き場は変わらない'
  '画面で変えた値は、更新と走らせ直しで変わらない'
  '閉じる途中で止まっても、走らせ直すと中身のフォルダが全部閉じる'
  '前の版で作った置き場は、画面で選び直すと中まで閉じる'
  '別のドライブの置き場は自動では替えず、本人が打つ命令で閉じる'
  'repair の後も、予定と入切は変わらず、案内に画面が出る'
  '記録を残して消して入れ直しても、予定と入切は変わらない'
  '予定と入切のファイルは、サーバだけが書ける'
  '予定は起こし直しても repair の後も変わらない'
  '入切は起こし直しても repair の後も変わらない'
  '拠点外の写しから戻せるかを、サービスのサーバが一時の場所で試せる'
  '試しは、動いている記録と設定を変えず、待ち受けも増やさない'
  '違う鍵では戻せないと出て、前に戻せた時刻は残る'
  '試しで打った鍵は、サーバのログと状態に残らない'
  '試しの途中でサーバを落としても、次の起動で一時の場所が消える'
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
# 試験だけの鍵（Crockford の字だけ。install-check.sh と同じ形）
TEST_OFFSITE_KEY="$(printf '0123456789%s' 'ABCDEFGHJKMNPQRSTVWXYZ')"
CHOSEN_DIR_KEY='ASHIATO_BACKUP_CHOSEN_DIR'
CHOSEN_ID_KEY='ASHIATO_BACKUP_CHOSEN_ID'
SAME_DRIVE_FOLDER='C:/keep'
# 置き場を選ぶ回に使う VHD のドライブの文字（make_vhd が置く）と、外す VHD のファイル
DRIVE_E=''
DRIVE_F=''
DRIVE_X=''
VHDS=()
WORK=''
SETUP=''
# これまでに見た写しの役割の合言葉（出力とログに無いことを見る・観測で伏せる）
SEEN_PASSWORDS=()

# 観測で伏せる値を 1 行ずつ出す（部品が呼ぶ）。設定が無ければ rc=0、あるのに読めないときだけ rc≠0
ng_secret_values() {
  printf '%s\n' "$SCREEN_PASSWORD" "${SEEN_PASSWORDS[@]}"
  ng_settings_secrets "$SETTINGS" "$OWNER_SETTINGS" || return 1
  lp_secret_values || return 1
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
assert_http_status() {
  local actual="$1" expected="$2" what="$3"
  [[ "$actual" == "$expected" ]] || die_seen "$what の HTTP 状態が違う（期待: $expected）" "$actual"
}
assert_drive_view() {
  local file="$1" name="$2" selectable="$3" reason="$4"
  PY - "$file" "$name" "$selectable" "$reason" <<'PY'
import json, sys
drives = json.load(open(sys.argv[1], encoding="utf-8"))
drive = next((d for d in drives if d.get("name", "").upper() == sys.argv[2].upper()), None)
assert drive is not None, sys.argv[2]
assert str(drive.get("selectable")).lower() == sys.argv[3].lower(), drive
if sys.argv[4]:
    assert drive.get("reason") == sys.argv[4], drive
PY
}

# CH45 のドライブ一覧の判定。本物の通しと self-test が同じ判定を使う。
assert_ch45_drive_view() {
  local file="$1" ntfs="$2" exfat="$3"
  assert_drive_view "$file" "$ntfs:" true ''
  assert_drive_view "$file" "$exfat:" false no_permissions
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

# $1 = 入った版、$2 = 新しい zip の版、$3 = 旧 zip の版（どれも `--version` の答え）。zip の版の番号は書かない（CI が決める）
assert_updated_version() {
  [[ -n "$1" && -n "$2" && -n "$3" ]] || die_seen '版を読めない（入った版|新しい zip|旧 zip）' "$1|$2|$3"
  [[ "$2" != "$3" ]] || die_seen '旧 zip と新しい zip の版が同じ' "$2"
  [[ "$1" == "$2" ]] || die_seen '更新の後のサーバが新しい版でない（入った版|新しい zip）' "$1|$2"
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
# ほかは管理者と SYSTEM だけで、本人を含むほかの主体の項目が無い（issue #627）。$1・$2 は acl_lines の形
assert_sets_acl() {
  local root_lines="$1" lines="$2" server="$3" principal perms server_write=0 admins=0
  [[ -n "$root_lines" ]] || die '状態の置き場の権限を読めない'
  ! grep -Fq '(I)' <<<"$root_lines" || die_seen '状態の置き場が上のフォルダの権限を受け継いでいる' "$root_lines"
  [[ -n "$lines" ]] || die '組の置き場の権限を読めない'
  while IFS=$'\t' read -r principal perms; do
    if [[ "${principal,,}" == "${server,,}" ]]; then
      grep -Eq '\((M|F)\)' <<<"$perms" && server_write=1
    elif [[ "${principal,,}" == 'builtin\administrators' || "${principal,,}" == 'nt authority\system' ]]; then
      grep -Fq '(F)' <<<"$perms" && admins=$((admins + 1))
    else
      die_seen "組の置き場に余計な主体がある: $principal" "$lines"
    fi
  done <<<"$lines"
  (( server_write )) || die_seen 'サーバのサービスが組の置き場に書けない' "$lines"
  (( admins == 2 )) || die_seen '管理者と SYSTEM が組の置き場を開けない' "$lines"
}

# 選んだ置き場（$2）は上から受け継がず、項目が既定の置き場（$1）と同じ。どちらも acl_lines の形
assert_chosen_acl() {
  local default_lines="$1" chosen_lines="$2"
  [[ -n "$default_lines" && -n "$chosen_lines" ]] || die '置き場の権限を読めない'
  ! grep -Fq '(I)' <<<"$chosen_lines" || die_seen '選んだ置き場が上のフォルダの権限を受け継いでいる' "$chosen_lines"
  [[ "$(LC_ALL=C sort <<<"$chosen_lines")" == "$(sed 's/(I)//' <<<"$default_lines" | LC_ALL=C sort)" ]] ||
    die_seen '選んだ置き場の権限が既定の置き場と違う' "$chosen_lines"
}

# $1（acl_lines の形）で書きを持つのは、2 つのサービスのアカウントと管理者・SYSTEM だけ。$2 はどの置き場か
assert_only_services_write() {
  local lines="$1" what="$2" principal perms
  [[ -n "$lines" ]] || die "$what の権限を読めない"
  while IFS=$'\t' read -r principal perms; do
    case "${principal,,}" in
      'nt service\ashiato-server' | 'nt service\ashiato-db' | 'builtin\administrators' | 'nt authority\system') continue ;;
    esac
    ! grep -Eq '[(,](F|M|W|D|WD|AD|DE|DC|WDAC|WO|WA|WEA|GA|GW)[,)]' <<<"$perms" ||
      die_seen "$what に 2 つのサービスのほかの書きがある: $principal" "$lines"
  done <<<"$lines"
}

assert_contains() { # 文 探す字面 何の
  grep -Fq -- "$2" <<<"$1" || die_seen "$3 に「$2」が無い" "$1"
}

# 断った回: rc（$1）が 0 でなく、出力（$2）に理由（$3）がある
assert_refused() {
  [[ "$1" != 0 ]] || die_seen "選べてはいけない置き場が選べた（理由の期待: $3）" "$2"
  assert_contains "$2" "$3" '断った回の出力'
}

# 設定に選んだ置き場の 2 つの鍵が無い。設定を読めなければ落ちる
assert_no_chosen_keys() {
  local key value
  for key in "$CHOSEN_DIR_KEY" "$CHOSEN_ID_KEY"; do
    value="$(json_get "$SETTINGS" "$key")" || die "$1の設定を読めない"
    [[ -z "$value" ]] || die "$1の設定に $key がある"
  done
}

# VHD を作ってドライブの文字を付ける diskpart の台本。$1 = Windows の場所、$2 = ntfs|exfat、$3 = MB、$4 = 文字
vhd_create_script() {
  printf 'create vdisk file="%s" maximum=%s type=expandable\r\nselect vdisk file="%s"\r\nattach vdisk\r\ncreate partition primary\r\nformat fs=%s quick label=ashiato\r\nassign letter=%s\r\n' \
    "$1" "$3" "$1" "$2" "$4"
}
vhd_detach_script() { printf 'select vdisk file="%s"\r\ndetach vdisk\r\n' "$1"; }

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
json_path_get() { PY -c 'import json,sys
value=json.load(open(sys.argv[1], encoding="utf-8"))
for part in sys.argv[2].split("."): value=value[part]
print(value if not isinstance(value, (dict,list)) else json.dumps(value, ensure_ascii=False))' "$1" "$2" | tr -d '\r'; }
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

service_state_code() { sc.exe query "$1" 2>/dev/null | tr -d '\r' | awk -F ':' '_done { next } toupper($1) ~ /STATE/ { split($2,a," "); print a[1]; _done = 1; next }'; }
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
# uninstall はプログラムの置き場を遅れて消す（commands.rs の delayed_removal_script）。消え切る前に入れ直すと、
# 写した後の中身を消されて DB のサービスが起きない（label-guard-install.sh と同じ待ち）
wait_program_removed() {
  local deadline=$((SECONDS + 60))
  while [[ -e "$PROGRAM" ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] || die 'uninstall の後にプログラムの置き場が 60 秒で消えない'
    sleep 2
  done
}
wait_database() {
  local deadline=$((SECONDS + 120))
  until app_sql 'SELECT 1' >/dev/null 2>&1; do
    [[ "$SECONDS" -lt "$deadline" ]] || die 'DB が 120 秒で接続を受けない'
    sleep 1
  done
}
remove_program_dirs() { rm -rf "$PROGRAM" "$PROGRAM-dev" 'C:/ProgramData/ashiato-updater' 'C:/ProgramData/ashiato-updater-dev'; }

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
  # taskkill の後も、終わりかけの postgres が pgsql/share の中を少しの間握っていて、`rm` が Permission denied に
  # なることがある（run 47116922691）。10 回まで待って消し直し、最後の 1 回だけ失敗を出す
  local attempt=0
  until remove_program_dirs 2>/dev/null; do
    attempt=$((attempt + 1))
    [[ "$attempt" -lt 10 ]] || { remove_program_dirs; break; }
    sleep 1
  done
  local directory
  for directory in "$STATE" "$STATE-dev"; do
    [[ -e "$directory" ]] || continue
    icacls.exe "$(win "$directory")" /setowner '*S-1-5-32-544' /T /C /L >/dev/null 2>&1 || true
    icacls.exe "$(win "$directory")" /grant '*S-1-5-32-544:(OI)(CI)F' /T /C /L >/dev/null 2>&1 || true
    rm -rf "$directory"
  done
  [[ ! -e "$STATE" && ! -e "$PROGRAM" ]] || die '前の回の入れたものを消せない'
}

# GitHub Actions の Windows runner（Git Bash）には unzip が無い。PowerShell を使うと、
# Linux・Windows のどちらでも同じ配布 zip を展開できる。
extract_zip() {
  local archive="$1" destination="$2" ps_archive ps_destination
  ps_archive="$archive"
  ps_destination="$destination"
  if command -v unzip >/dev/null 2>&1; then
    unzip -q "$archive" -d "$destination"
  elif command -v powershell.exe >/dev/null 2>&1; then
    command -v cygpath >/dev/null 2>&1 && ps_archive="$(cygpath -w "$archive")" && ps_destination="$(cygpath -w "$destination")"
    powershell.exe -NoProfile -NonInteractive -Command \
      "Expand-Archive -LiteralPath '$ps_archive' -DestinationPath '$ps_destination' -Force"
  elif command -v pwsh >/dev/null 2>&1; then
    pwsh -NoProfile -NonInteractive -Command \
      "Expand-Archive -LiteralPath '$archive' -DestinationPath '$destination' -Force"
  else
    die 'zip を展開する道具が無い（unzip / PowerShell）'
  fi
}

unpack() { # zip 名前。展開先のインストーラを SETUP に置く
  local destination="$WORK/zip-$2"
  [[ -d "$destination" ]] || extract_zip "$1" "$destination"
  SETUP="$destination/ashiato-setup.exe"
  [[ -f "$SETUP" ]] || die "zip にインストーラが無い: $1"
  # 試験の zip は、その zip の公開鍵を渡し、署名ファイルをインストーラの横に置く（review/code.md R19・D8）
  use_test_label_key_for "$1" || die '試験の公開鍵を試験の zip に渡せない'
  place_test_label_signature "$1" "$destination" || die '試験の署名ファイルをインストーラの横に置けない'
}

server_version() { "$1" --version 2>/dev/null | tr -d '\r' || true; } # サーバの実行ファイル。読めなければ空

assert_updated() { # check_update などで unpack した old から new へ入れ替わった
  assert_updated_version "$(server_version "$PROGRAM/ashiato-server.exe")" \
    "$(server_version "$WORK/zip-new/ashiato-server.exe")" "$(server_version "$WORK/zip-old/ashiato-server.exe")"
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

# Git Bash 自身にも GNU の whoami.exe があり、PATH から呼ぶと /user などを引数として受け取れず、
# 引数無しでも Windows の「ドメイン\名前」でなく名前だけを返す。Windows 本体の実行ファイルを必ず使う（install-check.sh と同じ）
windows_whoami() {
  local windows_dir
  windows_dir="$(cygpath -u "${WINDIR:-${SystemRoot:-C:\\Windows}}")"
  "$windows_dir/System32/whoami.exe" "$@"
}
with_settings_write() {
  local me rc=0
  me="$(windows_whoami /user /fo csv /nh | tr -d '\r' | grep -Eo 'S-1-[0-9-]+' | awk -v n=1 'NR<=n')"
  icacls.exe "$(win "$STATE/settings")" /grant "*$me:(OI)(CI)M" /L >/dev/null
  "$@" || rc=$?
  icacls.exe "$(win "$STATE/settings")" /remove:g "*$me" /L >/dev/null
  return "$rc"
}
set_setting() { # 鍵 値
  PY -c 'import json,sys
path, key, value = sys.argv[1:4]
settings = json.load(open(path, encoding="utf-8"))
settings[key] = value
json.dump(settings, open(path, "w", encoding="utf-8"), indent=2)' "$SETTINGS" "$1" "$2"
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
  local install_out="$WORK/release-install.out" rerun_out="$WORK/release-rerun.out"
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

  # 配る形の zip は何も入っていない段でだけ入れる。入っている PC へ入れ直すと、試験の鍵を読まない配る形は
  # ラベルの守りで止まる（ST64 D8）。走らせ直し・repair の Scenario は試験の zip で見る（check_rerun_and_repair）
  local settings_before rc=0
  settings_before="$(sha256sum <"$SETTINGS")"
  run_setup "$rerun_out" install || rc=$?
  (( rc != 0 )) || die '入っている PC で配る形の zip の走らせ直しが進んだ（ラベルの守りを通った）'
  grep -Fq 'は入りませんでした' "$rerun_out" ||
    { ng_report '配る形の走らせ直しがラベルの守りでない理由で止まった' '' 2 "$rerun_out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  [[ "$(sha256sum <"$SETTINGS")" == "$settings_before" ]] || die '守りで止まった走らせ直しが設定を書き換えた'
}

# ---------------------------------------------------------------------------
# 試験の zip: 走らせ直しと repair（入っている PC へ入れ直すので、試験の鍵の署名ファイルで守りを通す。ST64 D8）
# ---------------------------------------------------------------------------
check_rerun_and_repair() {
  local install_out="$WORK/rerun-install.out" rerun_out="$WORK/rerun-rerun.out" repair_out="$WORK/rerun-repair.out"
  unpack "$1" new
  clean_machine
  must_setup '試験の zip の初めてのインストール' "$install_out" install
  wait_healthz
  assert_replication_works

  echo '== Scenario: 走らせ直しても、写しの役割の合言葉と設定の塊は増えも変わりもしない'
  local before="$BACKUP_PASSWORD"
  must_setup '試験の zip の走らせ直し' "$rerun_out" install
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
  local i
  owner_sql "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
    VALUES ('$RECORD_SOURCE', 'backup-install', 21600, 'none')" >/dev/null
  for i in 1 2 3; do send_record; done
}
send_record() {
  local id code body="$WORK/ingest.json" response="$WORK/ingest.response"
  id="$(PY -c 'import uuid; print(uuid.uuid4())' | tr -d '\r')"
  record_json "$id" >"$body"
  code="$(curl -s -o "$response" -w '%{http_code}' -H "Authorization: Bearer $(json_get "$SETTINGS" API_TOKEN)" \
    -H 'Content-Type: application/json' --data-binary "@$(cygpath -m "$body")" "$URL/ingest" || true)"
  [[ "$code" == 200 ]] && grep -Eq '"accepted"[[:space:]]*:[[:space:]]*true' "$response" ||
    die_seen "記録が受理されない（HTTP $code）" "$(cat "$response" 2>/dev/null || true)"
}

# 「前の版」の zip は同じ commit から版番号だけを替えて組むので、ST30 の整えを含む。入れた後に、ST30 より前の
# インストールの形（要約の設定・写しの役割・設定の合言葉・組の置き場が無い）へ戻す
status_role_count() { app_sql "SELECT count(*) FROM pg_roles WHERE rolname = 'ashiato_status'"; }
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
  # issue #620 より前の形: 様子だけを読む役割が無く、設定のフォルダは根（本人が読める）を受け継ぐ。
  # 集計の view は残す（この「前の版」は同じ commit の組み立てで、移行の記録が欠けるとサーバが起動を断る）
  PGPASSFILE=NUL "$(psql_bin)" -X -q -w -v ON_ERROR_STOP=1 -h 127.0.0.1 -p "$DB_PORT" -U ashiato -d ashiato \
    -c 'DROP OWNED BY ashiato_status; DROP ROLE ashiato_status' \
    -c 'GRANT TEMPORARY ON DATABASE ashiato TO PUBLIC; GRANT EXECUTE ON FUNCTION lo_creat(integer), lo_create(oid), lo_from_bytea(oid, bytea) TO PUBLIC; GRANT CONNECT ON DATABASE postgres, template1 TO PUBLIC' ||
    die '前の版の形にするための、様子を読む役割の削除に失敗'
  stop_service ashiato-db
  cat "$WORK/pg_hba.saved" >"$hba"
  for file in "$conf" "$hba"; do icacls.exe "$(win "$file")" /reset /L >/dev/null; done
  with_settings_write delete_setting "$BACKUP_KEY"
  rm -rf "$LP_STATE/status-reader"
  lp_make_old_state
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
  [[ ! -e "$LP_READER" ]] || die '前の版に、様子を読む接続のファイルがある'
  [[ "$(lp_acl_shape "$STATE/settings")" == inherits* ]] || die '前の版の設定のフォルダが根を受け継いでいない'
  assert_equal "$(status_role_count)" 0 '前の版の様子を読む役割の数'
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
  for file in temporary-db repair.pg_hba.conf repair.pg_ident.conf repair-db.log; do
    [[ ! -e "$STATE/settings/$file" ]] || die "$1: 一時のファイルが残った: $file"
  done
  commands="$(powershell.exe -NoProfile -NonInteractive -Command \
    "Get-CimInstance Win32_Process -Filter \"Name='postgres.exe'\" | Select-Object -ExpandProperty CommandLine" | tr -d '\r')"
  [[ -n "$commands" ]] || die "$1: DB のプロセスの起こし方を読めない"
  ! grep -Fiq 'hba_file' <<<"$commands" || die_seen "$1: DB が一時の接続の規則で動いている" "$commands"
  assert_scram_only "$(cat "$STATE/db/17/pg_hba.conf")"
  assert_only_listener "$(db_listeners)"
}

# 対応表（ANSI のコード頁）で表せない名前。絵文字は 65001 以外のコード頁で表せない
UNREPRESENTABLE_ACCOUNT='ashiato-test\😀'

# ANSI のコード頁が UTF-8（65001）だと絵文字も表せて枝に入らないので、理由を示して落ちる（黙って飛ばさない）
assert_ansi_code_page_not_utf8() {
  [[ "$1" =~ ^[0-9]+$ ]] || die_seen 'ANSI のコード頁を読めない' "$1"
  [[ "$1" != 65001 ]] ||
    die 'ANSI のコード頁が UTF-8（65001）で、絵文字も表せるので、利用者名を表せない枝に入らない。この確かめは UTF-8 でない Windows で走らせる'
}
ansi_code_page() {
  powershell.exe -NoProfile -NonInteractive -Command \
    "(Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Nls\CodePage').ACP" | tr -d '\r'
}

# 名前を表せずに飛ばした警告: 警告の行に、表せない名前（$2）とその理由、「この PC のバックアップは取れません」がある
# （spec の THEN の「表せない理由」。理由の形は console::repair_ident_bytes。code.md R46）
assert_unrepresentable_notice() { # 出力 名前
  local line
  line="$(grep -F -- 'この PC のバックアップは取れません' <<<"$1" || true)"
  [[ -n "$line" ]] || die_seen '更新の出力に「この PC のバックアップは取れません」の警告が無い' "$1"
  assert_contains "$line" "利用者名 $2 を Windows の文字コード " '警告の理由（表せない名前）'
  assert_contains "$line" ' で表せない）' '警告の理由（表せない）'
}

# 利用者名を表せない管理者の更新: 警告を出して準備を飛ばして続け、表せる名前で走らせ直すと整う（D56。Q15）
check_update_unrepresentable() {
  local old_out="$WORK/skip-old.out" update_out="$WORK/skip-update.out" rerun_out="$WORK/skip-rerun.out" file
  assert_ansi_code_page_not_utf8 "$(ansi_code_page)"
  clean_machine
  unpack "$1" old
  must_setup '前の版の初めてのインストール（名前を表せない回）' "$old_out" install
  wait_healthz
  make_pre_st30
  assert_pre_st30

  unpack "$2" new
  must_setup '名前を表せない管理者の更新' "$update_out" install ASHIATO_SETUP_TEST_TRACE=1 \
    "ASHIATO_SETUP_TEST_IDENT_ACCOUNT=$UNREPRESENTABLE_ACCOUNT"
  wait_healthz

  echo '== Scenario: 利用者名を表せない管理者で前の版から更新すると、警告を出して写しの役割を整えずに続ける'
  assert_unrepresentable_notice "$(tr -d '\r' <"$update_out")" "$UNREPRESENTABLE_ACCOUNT"
  assert_updated
  assert_equal "$(backup_role_count)" 0 '飛ばした更新の後の写しを取る役割の数'
  assert_equal "$(marker_count "$(db_conf)")" 0 '飛ばした更新の後の postgresql.conf の印の数'
  assert_no_setting_password '飛ばした更新の後'
  # 様子を読む役割も同じ段で飛ばす（役割もファイルも作らない）。設定のフォルダは、飛ばした回でも絞る
  assert_equal "$(status_role_count)" 0 '飛ばした更新の後の様子を読む役割の数'
  [[ ! -e "$LP_READER" ]] || die '飛ばした更新の後に、様子を読む接続のファイルがある'
  lp_assert_closed '飛ばした更新の後'
  for file in temporary-db repair.pg_hba.conf repair.pg_ident.conf repair-db.log; do
    [[ ! -e "$STATE/settings/$file" ]] || die "飛ばした更新の後に一時のファイルがある: $file"
  done
  # 表せる名前の管理者で走らせ直すと整う
  must_setup '表せる名前の管理者での走らせ直し' "$rerun_out" install ASHIATO_SETUP_TEST_TRACE=1
  wait_healthz
  assert_equal "$(marker_count "$(db_conf)")" 1 '走らせ直しの後の postgresql.conf の印の数'
  assert_backup_role "$(backup_role_row)"
  assert_replication_works
  assert_passwords_not_logged '名前を表せない更新の出力とログ' "$update_out" "$rerun_out"
  lp_assert_status_role '飛ばした更新の後の走らせ直し' "$(windows_whoami /user /fo csv /nh | tr -d '\r' | grep -Eo 'S-1-[0-9-]+' | awk -v n=1 'NR<=n')" "$update_out" "$rerun_out"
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
  # DB の置き場だけを閉じた所で電源が切れた形。サービスは前の版のまま動き、走らせ直しで残りも閉じる
  if run_setup "$WORK/update-crash.out" install ASHIATO_SETUP_TEST_TRACE=1 ASHIATO_SETUP_TEST_CRASH_AT=content-closing; then
    die '閉じる途中で止まるはずの更新が終わった'
  fi
  assert_contains "$(tr -d '\r' <"$WORK/update-crash.out")" 'content-closing で止まりました' '途中で止めた更新の出力'
  grep -Fq lp-old.jpg <<<"$(lp_content_offenders "$(lp_service_sid ashiato-server)" "$STATE/media")" ||
    die '途中で止まった形になっていない（確かめの前提が無い）'
  wait_healthz
  must_setup '更新' "$update_out" install ASHIATO_SETUP_TEST_TRACE=1
  wait_healthz

  echo '== Scenario: ST30 より前のインストールを更新すると、設定と役割が足される'
  assert_updated
  assert_equal "$(app_sql 'SHOW summarize_wal')" on '更新の後の summarize_wal'
  assert_equal "$(marker_count "$(db_conf)")" 1 '更新の後の postgresql.conf の印の数'
  assert_backup_role "$(backup_role_row)"
  assert_replication_works

  # issue #620: 前の版からの更新でも、設定のフォルダが絞られ、様子を読む役割ができる
  lp_assert_closed '前の版からの更新の後'
  echo '== Scenario: 閉じる途中で止まっても、走らせ直すと中身のフォルダが全部閉じる'
  lp_assert_status_role '前の版からの更新の後' "$(windows_whoami /user /fo csv /nh | tr -d '\r' | grep -Eo 'S-1-[0-9-]+' | awk -v n=1 'NR<=n')" "$update_out"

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
# 書いている途中の組が消えても止まらない
set_manifests() { { find "$1" -mindepth 2 -maxdepth 2 -name manifest.json ! -path '*.part/*' 2>/dev/null || true; } | LC_ALL=C sort; }
taken_set() { set_manifests "$SETS" | awk -v n=1 'NR<=n'; }

# 差し込みで、サービスのサーバに予定を待たずに組を取らせる（今の置き場に今の印の組が無いときだけ取る）。
# $1 = 組の置き場。増える前にあった目録は $2（改行区切り）。取れた目録を TAKEN に置く
TAKEN=''
wait_for_a_set() {
  local sets="$1" before="$2" deadline
  deadline=$((SECONDS + 600))
  until TAKEN="$(LC_ALL=C comm -13 <(printf '%s\n' "$before") <(set_manifests "$sets") | awk -v n=1 'NR<=n')" && [[ -n "$TAKEN" ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] ||
      die_seen 'サービスのサーバが 10 分で組を取らない' \
        "$(cat "$STATE/backups/status.json" 2>/dev/null || true; echo; df -B1 "$sets" 2>&1 || true)"
    sleep 5
  done
}
# サーバのサービスの環境（REG_MULTI_SZ。reg.exe の既定の区切り \0 で値を並べる）。
# $1 = 置き場のドライブの大きさと空きを差し込む値（<大きさ>:<空き>。空なら実際のドライブを測る）
service_test_environment() {
  printf '%s' 'ASHIATO_SERVER_TEST_BACKUP_NOW=1'
  [[ -z "${1:-}" ]] || printf '\\0ASHIATO_SERVER_TEST_BACKUP_SPACE=%s' "$1"
}
# CI の runner の C: は空きが余白（20 GiB。CH30 で一律にした）に足りないことがある。
# 既定の置き場（C:）に取らせる回だけ、200 GiB のドライブに 100 GiB 空いているとみなす。
# 空きの守りそのものは単体の試験（st30_keep_・st30_place_）が見て、VHD の置き場に取らせる回は実際に測る
ROOMY_DRIVE='214748364800:107374182400'
take_a_set() { # 組の置き場 増える前の目録 [ドライブの大きさと空き]
  reg.exe add "$SERVICE_ENVIRONMENT_KEY" /v Environment /t REG_MULTI_SZ /d "$(service_test_environment "${3:-}")" /f >/dev/null ||
    die 'サーバのサービスの環境に差し込みを置けない'
  stop_service ashiato-server
  start_service ashiato-server
  wait_healthz
  wait_for_a_set "$1" "$2"
  reg.exe delete "$SERVICE_ENVIRONMENT_KEY" /v Environment /f >/dev/null || die 'サーバのサービスの差し込みを外せない'
}

check_service_takes_a_set() {
  local manifest set_dir restored
  # 差し込みは組がまだ無いときに取る。予定の仕事が先に取っていれば、その組を見る
  manifest="$(taken_set)"
  # 差し込む前の実際の C: の大きさと空き（余白に足りないから差し込む、という見立ての記録）
  echo "記録: 既定の置き場のドライブ（差し込まない実際の値）: $(df -B1 --output=size,avail "$STATE" 2>&1 | tr -s ' \n' ' ')"
  take_a_set "$SETS" '' "$ROOMY_DRIVE"
  manifest="${manifest:-$TAKEN}"
  set_dir="${manifest%/manifest.json}"

  echo '== Scenario: 組の置き場は、サーバのサービスと管理者だけが開ける'
  assert_sets_acl "$(acl_of "$STATE")" "$(acl_of "$SETS")" 'NT SERVICE\ashiato-server'
  # 取れた組の中も同じ主体だけ
  assert_sets_acl "$(acl_of "$STATE")" "$(acl_of "$set_dir")" 'NT SERVICE\ashiato-server'

  # 目録のある組が、配った道具だけで組み直せる（premises P3・P6・D30（仮））
  [[ "$set_dir" == *-full && -f "$set_dir/db/backup_manifest" ]] || die "取れた組の形が違う: $set_dir"
  restored="$WORK/restored"
  "$PROGRAM/pgsql/bin/pg_combinebackup.exe" "$(cygpath -m "$set_dir/db")" -o "$(cygpath -m "$restored")" >"$WORK/combine.out" 2>&1 ||
    { ng_report '同梱の pg_combinebackup.exe で組み直せない' '' 2 "$WORK/combine.out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  "$PROGRAM/pgsql/bin/pg_verifybackup.exe" "$(cygpath -m "$restored")" >"$WORK/verify.out" 2>&1 ||
    { ng_report '組み直した DB の確かめが通らない' '' 2 "$WORK/verify.out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  [[ -f "$restored/PG_VERSION" && -f "$restored/global/pg_control" ]] || die '組み直した DB の置き場が揃っていない'
}

owner_of() {
  powershell.exe -NoProfile -NonInteractive -Command "(Get-Acl -LiteralPath '$(win "$1")').GetOwner([System.Security.Principal.SecurityIdentifier]).Value" | tr -d '\r'
}
acl_of() { # フォルダかファイル
  local directory="$1" name=.
  [[ ! -f "$1" ]] || { directory="$(dirname "$1")"; name="$(basename "$1")"; }
  acl_lines "$(cd "$directory" && icacls.exe "$name" 2>/dev/null)" "$name"
}

# ---------------------------------------------------------------------------
# 置き場を選ぶ（backup-dir）
# ---------------------------------------------------------------------------
disk_part() { # 台本の中身を作る関数と引数
  local script="$WORK/diskpart.txt"
  "$@" >"$script"
  diskpart.exe /s "$(win "$script")" >"$WORK/diskpart.out" 2>&1
}
# $1 = 名前、$2 = ntfs|exfat、$3 = MB。付けたドライブの文字を VHD_LETTER に置く
VHD_LETTER=''
make_vhd() {
  local file letter
  file="$(win "$WORK/$1.vhdx")"
  VHD_LETTER=''
  for letter in R S T U V W X Y; do
    [[ ! -e "$letter:/" ]] || continue
    VHDS+=("$file")
    disk_part vhd_create_script "$file" "$2" "$3" "$letter" || return 1
    [[ -d "$letter:/" ]] || return 1
    VHD_LETTER="$letter"
    return 0
  done
  return 1
}
# 状態の置き場と別の NTFS のドライブを 2 つ。バックアップは空き 20 GB を残すので、大きさは 100 GB
# （伸びる VHD なので、runner の C: は使った分だけ）
make_drives() {
  make_vhd ashiato-e ntfs 102400 || { ng_report 'NTFS の VHD のドライブを作れない' '' 2 "$WORK/diskpart.out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  DRIVE_E="$VHD_LETTER"
  make_vhd ashiato-f ntfs 102400 || { ng_report '2 つ目の VHD のドライブを作れない' '' 2 "$WORK/diskpart.out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  DRIVE_F="$VHD_LETTER"
  # exFAT は作れなければ、確かめていないことを記録して先へ進む（premises P15）
  if make_vhd ashiato-x exfat 512; then DRIVE_X="$VHD_LETTER"; else DRIVE_X=''; fi
}

# 中のサービスだけが書ける置き場を、管理者の持ち物に戻して消す
remove_restricted() {
  [[ -e "$1" ]] || return 0
  takeown.exe /F "$(win "$1")" /A /R /D Y >/dev/null 2>&1 || true
  icacls.exe "$(win "$1")" /grant '*S-1-5-32-544:(OI)(CI)F' /T /C /L >/dev/null 2>&1 || true
  rm -rf "$1"
}
# VHD を外す。diskpart で外せなければその出力を記録し、PowerShell の Dismount-DiskImage でもう一度試す
detach_vhd() {
  disk_part vhd_detach_script "$1" && return 0
  echo "記録: VHD を diskpart で外せない: $1（$({ tr -d '\r' <"$WORK/diskpart.out" | tr '\n' ' '; } 2>/dev/null || true)）"
  local out
  out="$(powershell.exe -NoProfile -NonInteractive -Command \
    "Dismount-DiskImage -ImagePath '$1' -ErrorAction Stop | Out-Null" 2>&1)" ||
    echo "記録: VHD を Dismount-DiskImage でも外せない: $1（$(printf '%s' "$out" | tr -d '\r' | tr '\n' ' ')）"
}
# 片付けは確かめの結果ではない。外せない・消せないものは記録し、終わりの rc を変えない
# （VHD が付いたままだと `rm` が「使用中」で落ち、ERR の罠が通った確かめを rc=1 にしていた）
windows_cleanup() {
  local file
  for file in "${VHDS[@]}"; do detach_vhd "$file" || true; done
  remove_restricted "$SAME_DRIVE_FOLDER" || true
  rm -rf "$WORK" 2>/dev/null || echo "記録: 一時の置き場を消しきれなかった: $WORK"
}

# $1 = 出力のファイル、$2 = backup-dir の引数、残り = インストーラの環境に置く差し込み。rc はインストーラのもの
run_backup_dir() {
  local output="$1" target="$2" rc=0
  shift 2
  timeout -k 10 600 env "$@" "$SETUP" backup-dir "$target" >"$output" 2>&1 </dev/null || rc=$?
  return "$rc"
}
# $1 = 出力のファイル、$2 = 閉じるフォルダ。本人が管理者の PowerShell で打つ命令と同じ口
run_close_folder() {
  local rc=0
  timeout -k 10 600 "$SETUP" close-folder "$2" >"$1" 2>&1 </dev/null || rc=$?
  return "$rc"
}
must_choose() { # 出力のファイル 引数
  local rc=0
  run_backup_dir "$1" "$2" ASHIATO_SETUP_TEST_TRACE=1 || rc=$?
  (( rc == 0 )) || { ng_report "backup-dir $2 が失敗（rc=$rc）" '' 2 "$1"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  wait_healthz
}
# 拠点内の暗号化の鍵を試験の差し込みで作る（打ち直しも差し込みの鍵。値は試験だけの字）
offsite_key_exists() { tr -d '\r' <"$1" | grep -q '鍵は既にあります。'; } # 出力のファイル
make_offsite_key() { # 出力のファイル
  local rc=0
  timeout -k 10 600 env "ASHIATO_SETUP_TEST_KEY=$TEST_OFFSITE_KEY" "$SETUP" offsite-key new >"$1" 2>&1 </dev/null || rc=$?
  # CI の install-windows は同じ機械で先に install-check.sh の拠点外の段を走らせ、鍵が資格情報ストアに残る。
  # ここで要るのは暗号化を入れられる鍵があることだけで、値は問わない（run 50995491110）
  if (( rc != 0 )) && offsite_key_exists "$1"; then
    echo '記録: 前の段の鍵が残っているので、それを使う'
    rc=0
  fi
  (( rc == 0 )) || { ng_report "offsite-key new が失敗（rc=$rc）" '' 2 "$1"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  wait_healthz
}
backup_encrypt() { # 出力のファイル on|off
  timeout -k 10 600 "$SETUP" backup-encrypt "$2" >"$1" 2>&1 </dev/null ||
    { ng_report "backup-encrypt $2 が失敗" '' 2 "$1"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  wait_healthz
}
# 断る回。$1 = 理由の字面、$2 = 引数、残り = 差し込み。設定は走らせる前と同じ
refuse_choose() {
  local reason="$1" target="$2" output="$WORK/refused.out" before rc=0
  shift 2
  before="$(settings_digest)"
  # 相対の場所が作られていれば見えるように、作業の置き場で走らせる
  (cd "$WORK" && run_backup_dir "$output" "$target" "$@") || rc=$?
  assert_refused "$rc" "$(tr -d '\r' <"$output")" "$reason"
  assert_equal "$(settings_digest)" "$before" "断った後（$target）の server.json"
}

# 画面のログインで CH45 の設定口を通す。cookie jar と応答は試験の作業場だけに置き、
# 本文を出力しない（画面の合言葉を観測に混ぜない）。
web_login() {
  local code
  WEB_COOKIE="$WORK/backup-web.cookies"
  code="$(curl -sS -D "$WORK/backup-web.login.headers" -o "$WORK/backup-web.login.body" \
    -c "$WEB_COOKIE" -H 'Content-Type: application/json' \
    --data "{\"password\":\"$SCREEN_PASSWORD\"}" -w '%{http_code}' "$URL/session")"
  [[ "$code" == 204 && -s "$WEB_COOKIE" ]] || die '画面のログインが通らない'
}
web_get() { # 口 出力
  local path="$1" output="$2"
  curl -sS -o "$output" -b "$WEB_COOKIE" -w '%{http_code}' "$URL$path"
}
web_post() { # 口 本文 出力
  local path="$1" body="$2" output="$3"
  curl -sS -o "$output" -b "$WEB_COOKIE" -H 'Content-Type: application/json' \
    --data "$body" -w '%{http_code}' "$URL$path"
}
web_put() { # 口 本文 出力
  local path="$1" body="$2" output="$3"
  curl -sS -o "$output" -b "$WEB_COOKIE" -X PUT -H 'Content-Type: application/json' \
    --data "$body" -w '%{http_code}' "$URL$path"
}

# 断られた応答の理由（本文の `error`）。合言葉は応答に入らない
web_error() { json_path_get "$1" error 2>/dev/null | tr -d '\r' || echo '読めない'; }

# 画面の置き場・設定の通し（Task 10）。実際の NTFS / exFAT VHD を作るのは make_drives、
# ここではそれをサーバの画面 API から選ぶ。Linux の自己試験では下の判定 helper だけを偽値で通す。
check_ch45_backup_web() {
  local archive="$1" out="$WORK/ch45-web.out" body="$WORK/ch45-web.json" status="$WORK/ch45-web-status.json"
  local code e f x before mark old_mark new_mark digest chosen_dir chosen_id foreign_acl foreign_contents
  clean_machine
  unpack "$archive" new
  must_setup 'CH45 の画面設定の初めてのインストール' "$out" install
  wait_healthz
  e="$(printf '%s:/ashiato-backups/sets' "$DRIVE_E")"
  f="$(printf '%s:/ashiato-backups/sets' "$DRIVE_F")"
  web_login

  code="$(web_get /backup/drives "$body")"
  assert_http_status "$code" 200 '画面のドライブ一覧'
  echo '== Scenario: 権限を持たないファイルシステムのドライブは、一覧で選べず、保存しても断る'
  if [[ -n "$DRIVE_X" ]]; then
    x="$(printf '%s:/ashiato-backups/sets' "$DRIVE_X")"
    assert_ch45_drive_view "$body" "$DRIVE_E" "$DRIVE_X"
    digest="$(settings_digest)"
    code="$(web_put /backup/settings/local "{\"place\":\"$DRIVE_X:\",\"password\":\"$SCREEN_PASSWORD\"}" "$body")"
    [[ "$code" == 400 ]] || die 'exFAT の置き場を画面が断らない'
    PY - "$body" <<'PY'
import json, sys
refused = json.load(open(sys.argv[1], encoding="utf-8"))
assert (refused["error"], refused.get("reason")) == ("place_unusable", "permissions"), refused
PY
    [[ ! -e "$x" ]] || die '断った exFAT の置き場が作られた'
    assert_equal "$(settings_digest)" "$digest" 'exFAT を断った後の設定'
  fi

  before="$(set_manifests "$e")"
  code="$(web_put /backup/settings/local "{\"place\":\"$DRIVE_E:\",\"password\":\"$SCREEN_PASSWORD\"}" "$body")"
  [[ "$code" == 200 ]] || die "NTFS の置き場を画面で保存できない（HTTP $code・error: $(web_error "$body")）"
  echo '== Scenario: NTFS のドライブを選ぶと、置き場と印ができ、次の組はそこに取る'
  [[ -f "$e/place.json" ]] || die '画面で選んだ NTFS の置き場に印が無い'
  chosen_dir="$(printf '%s:\\' "$DRIVE_E")"
  [[ "$(json_get "$SETTINGS" "$CHOSEN_DIR_KEY")" == "$chosen_dir" ]] ||
    die '画面で選んだ NTFS の置き場が設定に無い'
  mark="$(mark_of "$e")"
  [[ "$mark" =~ ^[0-9a-f]{32}$ ]] || die '画面で選んだ置き場の印の形が違う'
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")" "$mark" '画面で選んだ置き場の印'
  code="$(web_post /backup/take-now '{}' "$body")"
  [[ "$code" == 202 ]] || die '画面の今すぐ取るが受理されない'
  wait_for_a_set "$e" "$before"
  code="$(web_get /backup-status "$status")"
  assert_http_status "$code" 200 '画面で選んだ後のバックアップ状態'
  assert_equal "$(json_path_get "$status" last_success.place)" chosen '画面で選んだ後の最後の組の置き場'

  echo '== Scenario: 画面で作った置き場の権限は、既定の置き場と同じ項目を持つ'
  assert_chosen_acl "$(acl_of "$SETS")" "$(acl_of "$e")"
  assert_sets_acl "$(acl_of "$STATE")" "$(acl_of "$e")" 'NT SERVICE\ashiato-server'

  # 前の版の画面で作り、更新のときに繋がっていなかったドライブ
  lp_make_old_place "$e"
  code="$(web_put /backup/settings/local "{\"place\":\"$DRIVE_E:\",\"password\":\"$SCREEN_PASSWORD\"}" "$body")"
  [[ "$code" == 200 ]] || die "前の版で作った置き場を画面で選び直せない（HTTP $code・error: $(web_error "$body")）"
  lp_assert_content_closed '前の版の置き場を画面で選び直した後' "ashiato-server=$e"
  # 途中で止まって、根だけが閉じて中が開いたままの形
  MSYS2_ARG_CONV_EXCL='*' icacls.exe "$(win "$e")\\place.json" /grant "*$(lp_current_sid):R" /L >/dev/null ||
    die '根だけが閉じた置き場の形にできない'
  code="$(web_put /backup/settings/local "{\"place\":\"$DRIVE_E:\",\"password\":\"$SCREEN_PASSWORD\"}" "$body")"
  [[ "$code" == 200 ]] || die "根だけが閉じた置き場を画面で選び直せない（HTTP $code・error: $(web_error "$body")）"
  lp_assert_content_closed '根だけが閉じた置き場を画面で選び直した後' "ashiato-server=$e"
  echo '== Scenario: 前の版で作った置き場は、画面で選び直すと中まで閉じる'

  echo '== Scenario: 状態の置き場と同じドライブも選べ、そう示す'
  code="$(web_get /backup/drives "$body")"
  assert_http_status "$code" 200 '画面のドライブ一覧の読み直し'
  PY - "$body" <<'PY'
import json, sys
drives = json.load(open(sys.argv[1], encoding="utf-8"))
c = next(d for d in drives if d["name"].upper() == "C:")
assert c["selectable"] is True and c["reason"] == "same_drive"
PY

  echo '== Scenario: 持ち主がほかの利用者の置き場は選ばない'
  mkdir -p "$DRIVE_F:/ashiato-backups/sets"
  takeown.exe /F "$(win "$DRIVE_F:/ashiato-backups/sets")" /R /D Y >/dev/null || die '別利用者の置き場を作れない'
  foreign_acl="$(acl_of "$f")"
  foreign_contents="$(sets_fingerprint "$f")"
  digest="$(settings_digest)"
  code="$(web_put /backup/settings/local "{\"place\":\"$DRIVE_F:\",\"password\":\"$SCREEN_PASSWORD\"}" "$body")"
  [[ "$code" == 400 ]] || die '別利用者の置き場を画面が断らない'
  grep -Fq 'owner' "$body" || die '別利用者の置き場の断る理由が owner でない'
  assert_equal "$(settings_digest)" "$digest" '別利用者の置き場を断った後の設定'
  assert_equal "$(acl_of "$f")" "$foreign_acl" '別利用者の置き場の権限'
  assert_equal "$(sets_fingerprint "$f")" "$foreign_contents" '別利用者の置き場の中身'

  # backup-dir で作った置き場を画面から選び直し、画面で選んだ置き場を backup-dir でも選び直す。
  must_choose "$out" "$DRIVE_E:\\"
  old_mark="$(mark_of "$e")"
  must_choose "$out" default
  code="$(web_put /backup/settings/local "{\"place\":\"$DRIVE_E:\",\"password\":\"$SCREEN_PASSWORD\"}" "$body")"
  [[ "$code" == 200 ]] || die "インストーラが作った置き場を画面で選び直せない（HTTP $code・error: $(web_error "$body")）"
  new_mark="$(mark_of "$e")"
  [[ "$new_mark" != "$old_mark" ]] || die '画面で置き場を選び直しても印が新しくならない'
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_DIR_KEY")" "$chosen_dir" '画面で選び直した置き場'
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")" "$new_mark" '画面で選び直した印'
  echo '== Scenario: インストーラが作った置き場を、画面から選び直せる'

  must_choose "$out" default
  must_choose "$out" "$DRIVE_E:\\"
  echo '== Scenario: 画面で選んだ置き場を、backup-dir で選び直せる'
  new_mark="$(mark_of "$e")"
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_DIR_KEY")" "$chosen_dir" 'backup-dir の置き場'
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")" "$new_mark" 'backup-dir の印'
  assert_equal "$(mark_of "$e")" "$new_mark" 'backup-dir が書いた印'

  chosen_id="$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")"
  code="$(web_put /backup/settings/local "{\"hour\":4,\"frequency\":\"daily\",\"full_weekday\":\"sun\",\"password\":\"$SCREEN_PASSWORD\"}" "$body")"
  [[ "$code" == 200 ]] || die '画面の予定を保存できない'
  code="$(web_put /backup/settings/offsite "{\"url\":\"rest:http://127.0.0.1:8001/repo\",\"login_password\":\"$SCREEN_PASSWORD\"}" "$body")"
  [[ "$code" == 200 ]] || die '画面の送り先を保存できない'
  make_offsite_key "$out"
  backup_encrypt "$out" on
  code="$(web_get /backup/settings "$body")"
  [[ "$code" == 200 ]] || die 'backup-encrypt 後に画面設定を読めない'
  [[ "$(json_path_get "$body" local.hour)" == 4 && "$(json_path_get "$body" offsite.url)" == 'rest:http://127.0.0.1:8001/repo' ]] ||
    die 'backup-encrypt が画面の予定または送り先を消した'
  assert_equal "$(json_path_get "$body" local.encrypt)" True 'backup-encrypt 後の暗号化の印'
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")" "$chosen_id" 'backup-encrypt 後の置き場の印'
  echo '== Scenario: 画面で予定と送り先を変えた後に backup-encrypt を走らせても、画面の値は消えない'

  digest="$(json_path_get "$body" local.place)"
  # 入ったままでは画面の保存が「変えない」になるので、切ってから画面で入れる
  backup_encrypt "$out" off
  code="$(web_put /backup/settings/local "{\"encrypt\":true,\"password\":\"$SCREEN_PASSWORD\"}" "$body")"
  [[ "$code" == 200 ]] || die "backup-dir 後の画面の暗号化保存が失敗（HTTP $code・error: $(web_error "$body")）"
  code="$(web_get /backup/settings "$body")"
  [[ "$(json_path_get "$body" local.place)" == "$digest" ]] || die '画面の暗号化保存で置き場が変わった'
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_DIR_KEY")" "$chosen_dir" '暗号化後の置き場'
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")" "$chosen_id" '暗号化後の置き場の印'
  assert_equal "$(json_path_get "$body" local.encrypt)" True '暗号化の印'
  echo '== Scenario: backup-dir で選んだ後に、画面で暗号化を入れても置き場は変わらない'
  clean_machine
}

settings_digest() { sha256sum <"$SETTINGS"; }
chosen_keys() { printf '%s|%s' "$(json_get "$SETTINGS" "$CHOSEN_DIR_KEY")" "$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")"; }
mark_of() { json_get "$1/place.json" id; }
sets_of() { printf '%s:/keep/ashiato-backups/sets' "$1"; }
# 置き場の中の名前と中身（印のファイルは除く）の指紋
sets_fingerprint() {
  [[ -d "$1" ]] || die "組の置き場が無い: $1"
  (cd "$1" && find . -mindepth 1 ! -path ./place.json | LC_ALL=C sort &&
    find . -type f ! -path ./place.json -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum) | sha256sum
}
server_pid() { sc.exe queryex ashiato-server | tr -d '\r' | awk -F ':' '_done { next } toupper($1) ~ /PID/ { gsub(/ /, "", $2); print $2; _done = 1; next }'; }

# 既定の置き場の組を 2 つにする（2 つ目は取れた組の写し。権限は継いだ形に戻す）
duplicate_default_set() {
  local manifest source
  manifest="$(taken_set)"
  [[ -n "$manifest" ]] || die '既定の置き場に写す組が無い'
  source="${manifest%/manifest.json}"
  takeown.exe /F "$(win "$SETS")" /A /R /D Y >/dev/null
  icacls.exe "$(win "$SETS")" /grant '*S-1-5-32-544:(OI)(CI)F' /T /C /L >/dev/null
  cp -r "$source" "$SETS/20200101T000000Z-full"
  icacls.exe "$(win "$SETS")" /reset /T /C /L >/dev/null
  assert_equal "$(set_manifests "$SETS" | wc -l | tr -d ' ')" 2 '既定の置き場の組の数'
}

# $1 = 試験の新 zip（check_service_takes_a_set が使ったインストールの上で走らせる）
check_backup_dir() {
  local out="$WORK/backup-dir.out" e f x media before pid output old_mark new_mark directory set_dir keys default_sets
  unpack "$1" new
  e="$(sets_of "$DRIVE_E")"
  f="$(sets_of "$DRIVE_F")"
  default_sets="$(win "$SETS")"
  duplicate_default_set
  before="$(sets_fingerprint "$SETS")"
  pid="$(server_pid)"
  must_choose "$out" "$DRIVE_E:\\keep"

  echo '== Scenario: 既定の置き場から選ぶと、既定の置き場の組は残り、選んだ置き場は空で始まる'
  assert_equal "$(sets_fingerprint "$SETS")" "$before" '選んだ後の既定の置き場の組'
  assert_equal "$(ls -A "$e")" place.json '選んだ置き場の中身'

  echo '== Scenario: 別のドライブのフォルダを選ぶと、組の置き場と印ができ、サーバが起き直す'
  [[ -f "$e/place.json" ]] || die '選んだ置き場に印が無い'
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_DIR_KEY")" "$DRIVE_E:\\keep" '設定の選んだ置き場'
  new_mark="$(mark_of "$e")"
  [[ "$new_mark" =~ ^[0-9a-f]{32}$ ]] || die "置き場の印の形が違う（${#new_mark} 文字）"
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")" "$new_mark" '設定の印'
  assert_equal "$(service_state_code ashiato-server)" 4 'サーバのサービスの状態'
  [[ -n "$pid" && "$(server_pid)" != "$pid" ]] || die "サーバのサービスが起き直していない（前の番号: $pid）"
  assert_equal "$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 "$URL/healthz")" 200 'healthz'
  assert_no_password "$(cat "$out")" 'backup-dir の出力' "$new_mark"

  echo '== Scenario: 選んだ置き場の権限は既定の置き場と同じになる'
  assert_chosen_acl "$(acl_of "$SETS")" "$(acl_of "$e")"
  assert_sets_acl "$(acl_of "$STATE")" "$(acl_of "$e")" 'NT SERVICE\ashiato-server'

  echo '== Scenario: 置き場を選んだ後に、書きの権限が残らない'
  for directory in "$STATE" "$STATE/backups" "$STATE/backups/pre-migrate" "$SETS" "$e"; do
    assert_only_services_write "$(acl_of "$directory")" "$directory"
  done
  # 設定のフォルダは管理者と SYSTEM の項目を持つ。余分な項目が 1 つも無いことを形の全部で見る（issue #620）
  lp_assert_closed '置き場を選んだ後'

  take_a_set "$e" ''
  set_dir="${TAKEN%/manifest.json}"

  echo '== Scenario: 選んだ置き場も、サーバのサービスと管理者だけが開ける'
  assert_chosen_acl "$(acl_of "$SETS")" "$(acl_of "$e")"
  assert_sets_acl "$(acl_of "$STATE")" "$(acl_of "$set_dir")" 'NT SERVICE\ashiato-server'
  lp_assert_content_closed '選んだ置き場に組を取った後' "ashiato-server=$e"

  old_mark="$(mark_of "$e")"
  before="$(sets_fingerprint "$e")"
  must_choose "$out" "$DRIVE_F:\\keep"

  echo '== Scenario: 選び直すと前の置き場の場所を示し、前の組は残る'
  output="$(tr -d '\r' <"$out")"
  assert_contains "$output" "$(win "$f")" '選び直した出力'
  assert_contains "$output" "$(win "$e")" '選び直した出力'
  assert_contains "$output" '前の置き場の組は消さず' '選び直した出力'
  assert_equal "$(sets_fingerprint "$e")" "$before" '前の置き場の組'

  must_choose "$out" "$DRIVE_E:\\keep"

  echo '== Scenario: 前に使ったフォルダを選び直すと、印は新しくなり、前の組は残る'
  new_mark="$(mark_of "$e")"
  [[ -n "$new_mark" && "$new_mark" != "$old_mark" ]] || die '選び直しても置き場の印が新しくならない'
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")" "$new_mark" '選び直した後の設定の印'
  assert_equal "$(sets_fingerprint "$e")" "$before" '選び直した置き場の前の組'

  keys="$(chosen_keys)"
  # 持ち主を管理者でない本人にして、作った直後に止まった既定の置き場を作る。`icacls /setowner` は
  # SeTakeOwnershipPrivilege を有効にせず、WRITE_OWNER の無い置き場では拒まれる（run 47088790974 の rc=5）。
  # 特権を自分で有効にする `takeown`（/A なし = 今の利用者が持ち主）を使う。
  takeown.exe /F "$(win "$SETS")" >/dev/null || die '既定の置き場の持ち主を替えられない'
  [[ "$(owner_of "$SETS")" != S-1-5-32-544 ]] || die '既定の置き場の持ち主が替わっていない'
  # 前の版の形の、選んでいる置き場・画面で前に選んでいた置き場・手で移した原本。写しの置き場は、ほかの物も入ったフォルダ
  # 前に選んでいた置き場（$f。サーバの控えに載っている物）も、前の版の形にする
  local moved="$DRIVE_E:/moved-media" mixed="$DRIVE_E:/mixed" folder
  local mixed_acl before_acl='' after_acl=''
  lp_make_old_place "$e"
  lp_make_old_place "$f"
  # 控えはサーバが画面で開いたときに書く。ここまで画面を開いていないので、サーバと同じ形で置く
  [[ ! -e "$STATE/backups/controls.json" ]] || die 'サーバの控えがもうある（確かめの前提が違う）'
  PY - "$STATE/backups/controls.json" "$(win "$f")" <<'PY' || die 'サーバの控えに前の置き場を書けない'
import json, sys
with open(sys.argv[1], "w", encoding="utf-8") as out:
    json.dump({"frequency": "daily", "hour": 2, "full_weekday": "sun",
               "retained": [{"place": sys.argv[2], "repository": ""}]}, out)
PY
  mkdir -p "$moved/2026/01" "$mixed/0a" "$mixed/family"
  printf 'x' >"$moved/2026/01/20260101-120000_a.jpg"
  # 手で移したときと同じく、サービスに変更の権限を付ける（docs/storage.md §2）
  for folder in "$moved" "$mixed"; do
    MSYS2_ARG_CONV_EXCL='*' icacls.exe "$(win "$folder")" /grant "*$(lp_service_sid ashiato-server):(OI)(CI)M" >/dev/null ||
      die "移した先の権限を作れない: $folder"
  done
  # 手で復元したときに退けた、前の中身
  mkdir -p "$STATE/media.before-restore/2026"
  printf 'x' >"$STATE/media.before-restore/2026/x.jpg"
  with_settings_write set_setting ASHIATO_MEDIA_DIR "$DRIVE_E:\\moved-media"
  with_settings_write set_setting ASHIATO_ARCHIVE_COPY_DIR "$DRIVE_E:\\mixed"
  # 1 回目の走らせ直しより前に控える（途中で止めた回が替えても見えるように）
  for folder in "$e" "$f"; do
    [[ "$(owner_of "$folder")" == S-1-5-32-544 || "$(owner_of "$folder")" == "$(lp_service_sid ashiato-server)" ]] &&
      acl_of "$folder" | grep -Fi 'ashiato-server' >/dev/null &&
      ! acl_of "$folder" | grep -Fi 'BUILTIN\Administrators' >/dev/null || die "前の版の形になっていない: $folder"
  done
  for folder in "$e" "$f" "$moved" "$mixed"; do before_acl+="$(acl_of "$folder")"$'\n'; done
  # DB の設定を書く間に電源が切れた形。書く間だけ付けた権限も、走らせ直しで消える
  if run_setup "$WORK/database-crash.out" install ASHIATO_SETUP_TEST_TRACE=1 ASHIATO_SETUP_TEST_CRASH_AT=database-write; then
    die 'DB の設定を書く間に止まるはずの走らせ直しが終わった'
  fi
  assert_contains "$(tr -d '\r' <"$WORK/database-crash.out")" 'database-write で止まりました' '途中で止めた走らせ直しの出力'
  # 閉じきれなかった回も、サービスは起こしてから失敗を返す
  if run_setup "$WORK/close-fail.out" install ASHIATO_SETUP_TEST_TRACE=1 'ASHIATO_SETUP_TEST_CLOSE_FAIL=閉じきれなかった試験'; then
    die '閉じきれなかった走らせ直しが成功で終わった'
  fi
  assert_contains "$(tr -d '\r' <"$WORK/close-fail.out")" '閉じきれなかった試験' '閉じきれなかった走らせ直しの出力'
  wait_healthz
  must_setup '置き場を選んだ後の走らせ直し' "$out" install ASHIATO_SETUP_TEST_TRACE=1
  wait_healthz
  lp_assert_content_closed '置き場を選んだ後の走らせ直しの後' "ashiato-server=$STATE/media.before-restore"
  rm -rf "$STATE/media.before-restore"
  output="$(tr -d '\r' <"$out")"
  for folder in "$e" "$f" "$moved" "$mixed"; do
    after_acl+="$(acl_of "$folder")"$'\n'
    assert_contains "$output" "close-folder '$(win "$folder")'" '別のドライブの置き場を閉じる命令'
  done
  assert_equal "$after_acl" "$before_acl" '走らせ直しの後の、別のドライブの置き場の権限'
  for folder in "$e" "$f" "$moved"; do
    run_close_folder "$WORK/close-folder.out" "$(win "$folder")" ||
      { ng_report "close-folder が失敗: $folder" '' 2 "$WORK/close-folder.out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
    assert_contains "$(tr -d '\r' <"$WORK/close-folder.out")" "閉じました: $(win "$folder")" '閉じた知らせ'
  done
  lp_assert_content_closed '本人の命令の後' "ashiato-server=$e" "ashiato-server=$f" "ashiato-server=$moved"
  mixed_acl="$(acl_of "$mixed")"
  if run_close_folder "$WORK/close-folder.out" "$(win "$mixed")"; then die 'ほかの物も入ったフォルダを閉じた'; fi
  assert_contains "$(tr -d '\r' <"$WORK/close-folder.out")" 'ほかの物も入っています' '閉じなかったフォルダの知らせ'
  if ASHIATO_SETUP_TEST_DRIVE_TYPE=Network run_close_folder "$WORK/close-folder.out" "$(win "$mixed")"; then die 'ネットワークのドライブを閉じた'; fi
  assert_contains "$(tr -d '\r' <"$WORK/close-folder.out")" 'ネットワークのドライブは選べません' 'ネットワークのドライブの断り'
  assert_equal "$(acl_of "$mixed")" "$mixed_acl" 'ほかの物も入ったフォルダの権限'
  if run_close_folder "$WORK/close-folder.out" '\\nas\ashiato-backups\sets'; then die 'ネットワークの場所を閉じようとした'; fi
  assert_contains "$(tr -d '\r' <"$WORK/close-folder.out")" 'ネットワークの場所は選べません' 'ネットワークの場所の断り'
  wait_healthz
  echo '== Scenario: 別のドライブの置き場は自動では替えず、本人が打つ命令で閉じる'
  with_settings_write delete_setting ASHIATO_MEDIA_DIR
  with_settings_write delete_setting ASHIATO_ARCHIVE_COPY_DIR
  stop_service ashiato-server
  rm -f "$STATE/backups/controls.json"
  start_service ashiato-server
  wait_healthz
  # 作った直後に止まって持ち主が管理者に替わらなかった既定の置き場も、走らせ直しで替わる（code.md R29）
  assert_equal "$(owner_of "$SETS")" S-1-5-32-544 '走らせ直しの後の既定の置き場の持ち主'

  echo '== Scenario: 走らせ直しても、選んだ置き場の設定は変わらない'
  assert_equal "$(chosen_keys)" "$keys" '走らせ直しの後の選んだ置き場と印'

  echo '== Scenario: 前からある置き場で権限の読み返しが食い違っても、前の組は消さない'
  refuse_choose 'この置き場には権限を付けられない' "$DRIVE_E:\\keep" 'ASHIATO_SETUP_TEST_BACKUP_ACL=D:(A;;FA;;;WD)'
  assert_equal "$(sets_fingerprint "$e")" "$before" '断った後の前の組'
  assert_equal "$(mark_of "$e")" "$new_mark" '断った後の置き場の印'
  wait_healthz

  echo '== Scenario: 権限を付けられない置き場は選ばせない'
  mkdir -p "$DRIVE_E:/mismatch"
  refuse_choose 'この置き場には権限を付けられない' "$DRIVE_E:\\mismatch" 'ASHIATO_SETUP_TEST_BACKUP_ACL=D:(A;;FA;;;WD)'
  [[ ! -e "$DRIVE_E:/mismatch/ashiato-backups" ]] || die '断った置き場に ashiato-backups が残った'
  [[ -d "$DRIVE_E:/mismatch" ]] || die '前からあったフォルダが消えた'

  # 権限の緩い（ほかの利用者が物を置けた）前からある置き場は、2 回続けて走らせても断り、中に触らない（code.md R21）
  mkdir -p "$DRIVE_E:/loose/ashiato-backups/sets/20260101T000000Z-full.part"
  echo '{"id":"x"}' >"$DRIVE_E:/loose/ashiato-backups/sets/place.json"
  icacls.exe "$DRIVE_E:\\loose\\ashiato-backups\\sets" /setowner '*S-1-5-32-544' /L >/dev/null
  before="$(sets_fingerprint "$DRIVE_E:/loose/ashiato-backups/sets")"
  refuse_choose 'この置き場には権限を付けられない' "$DRIVE_E:\\loose"
  refuse_choose 'この置き場には権限を付けられない' "$DRIVE_E:\\loose"
  assert_equal "$(sets_fingerprint "$DRIVE_E:/loose/ashiato-backups/sets")" "$before" '断った緩い置き場の中身'
  assert_equal "$(mark_of "$DRIVE_E:/loose/ashiato-backups/sets")" x '断った緩い置き場の印'

  # 写す元の置き場と重なるフォルダは断り、何も作らない（code.md R11・R19）
  media="$(json_get "$SETTINGS" ASHIATO_MEDIA_DIR)"
  mkdir -p "$DRIVE_E:/photos"
  with_settings_write set_setting ASHIATO_MEDIA_DIR "$DRIVE_E:\\photos"
  refuse_choose '原本の置き場と重なる場所は選べません' "$DRIVE_E:\\photos\\keep"
  [[ ! -e "$DRIVE_E:/photos/keep" ]] || die '断った、写す元と重なる置き場が作られた'
  if [[ -n "$media" ]]; then with_settings_write set_setting ASHIATO_MEDIA_DIR "$media"
  else with_settings_write delete_setting ASHIATO_MEDIA_DIR; fi

  echo '== Scenario: ネットワークの場所と、状態の置き場の中は選ばせない'
  refuse_choose 'ネットワークの場所は選べません' '\\nas\keep'
  refuse_choose 'ドライブの文字で始まる絶対の場所' 'keep'
  refuse_choose '状態の置き場の中は選べません' 'C:\ProgramData\ashiato\keep'
  refuse_choose 'プログラムの置き場の中は選べません' 'C:\Program Files\ashiato\keep'
  refuse_choose 'ネットワークのドライブは選べません' 'Z:\keep' ASHIATO_SETUP_TEST_DRIVE_TYPE=Network
  for directory in "$WORK/keep" "$STATE/keep" "$PROGRAM/keep" 'Z:/keep'; do
    [[ ! -e "$directory" ]] || die "断った置き場が作られた: $directory"
  done

  if [[ -n "$DRIVE_X" ]]; then
    x="$DRIVE_X:/keep"
    refuse_choose 'この置き場には権限を付けられない' "$DRIVE_X:\\keep"
    [[ ! -e "$x/ashiato-backups" ]] || die '断った exFAT の置き場に ashiato-backups が残った'
    echo "記録: exFAT の VHD の置き場は断られた: $(grep -F 'この置き場には権限を付けられない' "$WORK/refused.out" | tr -d '\r' | awk -v n=1 'NR<=n')"
  else
    echo '記録: exFAT の VHD を作れず、確かめていない'
  fi
  wait_healthz

  must_choose "$out" "$SAME_DRIVE_FOLDER"

  echo '== Scenario: 状態の置き場と同じドライブのフォルダを選ぶと、故障を守らないことを示す'
  assert_equal "$(json_get "$SETTINGS" "$CHOSEN_DIR_KEY")" "$(win "$SAME_DRIVE_FOLDER")" '同じドライブを選んだ設定'
  assert_contains "$(tr -d '\r' <"$out")" '同じドライブです。ドライブの故障は守りません' '同じドライブを選んだ出力'

  must_choose "$out" "$DRIVE_E:\\keep"
  must_choose "$out" default

  echo '== Scenario: 既定の置き場に戻せる'
  assert_no_chosen_keys '既定に戻した後'
  output="$(tr -d '\r' <"$out")"
  assert_contains "$output" "$default_sets" '既定に戻した出力'
  assert_contains "$output" "$(win "$e")" '既定に戻した出力'
}

# 置き場を選んだまま、更新・repair・消す。$1 = 試験の旧 zip、$2 = 試験の新 zip
check_backup_dir_lifecycle() {
  local out="$WORK/lifecycle.out" e keys before manifests set_dir controls_before code body url_before offsite_before place_before id_before off_since_before offsite_off_since_before
  e="$(sets_of "$DRIVE_E")"
  clean_machine
  unpack "$1" old
  must_setup '前の版の初めてのインストール' "$out" install
  wait_healthz
  web_login
  code="$(web_put /backup/settings/local '{"enabled":false,"frequency":"every_6h","hour":1,"full_weekday":"sat","password":"'"$SCREEN_PASSWORD"'"}' "$WORK/lifecycle-settings.json")"
  [[ "$code" == 200 ]] || die '画面の予定と入切を保存できない'
  code="$(web_put /backup/settings/offsite '{"enabled":false,"login_password":"'"$SCREEN_PASSWORD"'"}' "$WORK/lifecycle-settings.json")"
  [[ "$code" == 200 ]] || die '画面の拠点外の入切を保存できない'
  code="$(web_get /backup/settings "$WORK/lifecycle-settings.json")"
  [[ "$code" == 200 ]] || die '画面の予定と入切を読み返せない'
  off_since_before="$(json_path_get "$WORK/lifecycle-settings.json" local.off_since)"
  offsite_off_since_before="$(json_path_get "$WORK/lifecycle-settings.json" offsite.off_since)"
  [[ -n "$off_since_before" && "$off_since_before" != None && -n "$offsite_off_since_before" && "$offsite_off_since_before" != None ]] ||
    die '切った時刻が画面の設定に無い'

  echo '== Scenario: 予定と入切のファイルは、サーバだけが書ける'
  assert_only_services_write "$(acl_of "$STATE/backups/controls.json")" '予定と入切のファイル'
  must_choose "$out" "$DRIVE_E:\\keep"
  keys="$(chosen_keys)"
  code="$(web_get /backup/settings "$WORK/lifecycle-settings.json")"
  [[ "$code" == 200 ]] || die '更新前に画面設定を読み返せない'
  url_before="$(json_path_get "$WORK/lifecycle-settings.json" offsite.url)"
  offsite_before="$(json_path_get "$WORK/lifecycle-settings.json" offsite.enabled)"
  place_before="$(json_path_get "$WORK/lifecycle-settings.json" local.place)"
  id_before="$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")"
  unpack "$2" new
  must_setup '置き場を選んだ後の更新' "$out" install ASHIATO_SETUP_TEST_TRACE=1
  wait_healthz
  must_setup '更新後の走らせ直し' "$out" install ASHIATO_SETUP_TEST_TRACE=1
  wait_healthz

  echo '== Scenario: 更新しても、選んだ置き場の設定は変わらない'
  assert_updated
  [[ "$keys" == "$DRIVE_E:\\keep|"?* ]] || die '更新の前に置き場を選べていない'
  assert_equal "$(chosen_keys)" "$keys" '更新の後の選んだ置き場と印'
  web_login
  code="$(web_get /backup/settings "$WORK/lifecycle-settings.json")"
  [[ "$code" == 200 && "$(json_path_get "$WORK/lifecycle-settings.json" local.frequency)" == every_6h &&
    "$(json_path_get "$WORK/lifecycle-settings.json" local.place)" == "$place_before" &&
    "$(json_get "$SETTINGS" "$CHOSEN_ID_KEY")" == "$id_before" &&
    "$(json_path_get "$WORK/lifecycle-settings.json" offsite.url)" == "$url_before" &&
    "$(json_path_get "$WORK/lifecycle-settings.json" offsite.enabled)" == "$offsite_before" ]] ||
    die '更新後に画面の予定が変わった'
  echo '== Scenario: 画面で変えた値は、更新と走らせ直しで変わらない'

  # 画面の設定を読むと、選んだ置き場の控えが書き足される。比べる元は repair の直前に取る
  controls_before="$(sha256sum "$STATE/backups/controls.json")"
  with_settings_write mv "$SETTINGS" "$WORK/server.json.chosen"
  must_setup '置き場を選んだ後の repair' "$out" repair
  wait_healthz

  echo '== Scenario: repair で設定を作り直すと、置き場の選び直しを示す'
  assert_no_chosen_keys 'repair の後'
  assert_contains "$(tr -d '\r' <"$out")" '画面の設定のバックアップの節' 'repair の出力'
  assert_equal "$(sha256sum "$STATE/backups/controls.json")" "$controls_before" 'repair 後の予定と入切'
  web_login
  code="$(web_get /backup/settings "$WORK/lifecycle-settings.json")"
  [[ "$code" == 200 && "$(json_path_get "$WORK/lifecycle-settings.json" local.enabled)" == False &&
    "$(json_path_get "$WORK/lifecycle-settings.json" local.frequency)" == every_6h &&
    "$(json_path_get "$WORK/lifecycle-settings.json" offsite.enabled)" == False ]] ||
    die 'repair 後に画面の予定と入切が変わった'
  echo '== Scenario: repair の後も、予定と入切は変わらず、案内に画面が出る'
  # 更新と走らせ直しでサーバを起こし直し、設定のファイルを退けて repair を走らせた後の画面の設定
  assert_equal "$(json_path_get "$WORK/lifecycle-settings.json" local.frequency)" every_6h 'repair 後の増分の頻度'
  assert_equal "$(json_path_get "$WORK/lifecycle-settings.json" local.hour)" 1 'repair 後の始まりの時刻'
  assert_equal "$(json_path_get "$WORK/lifecycle-settings.json" local.full_weekday)" sat 'repair 後の完全の曜日'
  echo '== Scenario: 予定は起こし直しても repair の後も変わらない'
  assert_equal "$(json_path_get "$WORK/lifecycle-settings.json" local.enabled)" False 'repair 後の拠点内の入切'
  assert_equal "$(json_path_get "$WORK/lifecycle-settings.json" offsite.enabled)" False 'repair 後の拠点外の入切'
  assert_equal "$(json_path_get "$WORK/lifecycle-settings.json" local.off_since)" "$off_since_before" 'repair 後の拠点内を切った時刻'
  assert_equal "$(json_path_get "$WORK/lifecycle-settings.json" offsite.off_since)" "$offsite_off_since_before" 'repair 後の拠点外を切った時刻'
  echo '== Scenario: 入切は起こし直しても repair の後も変わらない'

  must_choose "$out" "$DRIVE_E:\\keep"
  manifests="$(set_manifests "$e")"
  # 拠点内を切ったままでは組を取らない。組を取る間だけ入れ、切り直した時刻を控え直す
  code="$(web_put /backup/settings/local '{"enabled":true}' "$WORK/lifecycle-settings.json")"
  [[ "$code" == 200 ]] || die '組を取る前に拠点内を入れられない'
  take_a_set "$e" "$manifests"
  set_dir="${TAKEN%/manifest.json}"
  before="$(sets_fingerprint "$set_dir")"
  code="$(web_put /backup/settings/local '{"enabled":false,"password":"'"$SCREEN_PASSWORD"'"}' "$WORK/lifecycle-settings.json")"
  [[ "$code" == 200 ]] || die '組を取った後に拠点内を切り直せない'
  code="$(web_get /backup/settings "$WORK/lifecycle-settings.json")"
  [[ "$code" == 200 ]] || die '拠点内を切り直した設定を読み返せない'
  off_since_before="$(json_path_get "$WORK/lifecycle-settings.json" local.off_since)"
  must_setup '置き場を選んだ後の消す口' "$out" uninstall

  echo '== Scenario: 消すと、選んだバックアップの置き場の場所も示し、その組は残る'
  assert_contains "$(tr -d '\r' <"$out")" "$(win "$e")" '消す口の出力'
  assert_equal "$(sets_fingerprint "$set_dir")" "$before" '消した後の選んだ置き場の組'

  wait_program_removed
  must_setup '記録を残した消去の後の入れ直し' "$out" install
  wait_healthz
  web_login
  code="$(web_get /backup/settings "$WORK/lifecycle-settings.json")"
  [[ "$code" == 200 && "$(json_path_get "$WORK/lifecycle-settings.json" local.enabled)" == False &&
    "$(json_path_get "$WORK/lifecycle-settings.json" local.full_weekday)" == sat &&
    "$(json_path_get "$WORK/lifecycle-settings.json" local.off_since)" == "$off_since_before" ]] ||
    die '記録を残した消去と入れ直しで予定と入切が変わった'
  echo '== Scenario: 記録を残して消して入れ直しても、予定と入切は変わらない'
}

# 戻せるかの試し（#610）。サービスの利用者（管理者でない）が、同梱の restic と PostgreSQL で最後まで通せるかを見る。
# 送り先は ci.yml が起こす loopback の rest-server。打つ鍵は試験だけの字
trial_status() { # 欄。画面の状態の口から読む
  [[ "$(web_get /backup-status "$WORK/trial-status.json")" == 200 ]] || die 'バックアップの状態を読めない'
  json_path_get "$WORK/trial-status.json" "$1"
}
wait_trial() {
  local deadline=$((SECONDS + 600))
  while [[ "$(trial_status restore_trial.running_since)" != None ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] || die '戻せるかの試しが 10 分で終わらない'
    sleep 1
  done
}
start_trial() { # 打つ鍵
  local code
  code="$(web_post /backup/offsite/restore-trial "{\"key\":\"$1\"}" "$WORK/trial.json")"
  [[ "$code" == 202 ]] || die "戻せるかの試しが受理されない（HTTP $code・error: $(web_error "$WORK/trial.json")）"
}
trial_processes() { # 試しの子（1 人用の postgres と、試しの場所を指す restic）の数
  powershell.exe -NoProfile -NonInteractive -Command \
    "@(Get-CimInstance Win32_Process | Where-Object { (\$_.Name -eq 'postgres.exe' -and \$_.CommandLine -match '--single') -or (\$_.Name -eq 'restic.exe' -and \$_.CommandLine -match 'restore-trial') }).Count" | tr -d '\r'
}
assert_key_not_kept() { # 文 何の。鍵が、区切りと大小を変えた形でも無い
  local text
  text="$(tr -d ' \r\n-' <<<"$1" | tr '[:lower:]' '[:upper:]')"
  [[ -n "$text" ]] || die "$2が空"
  ! grep -Fq "$TEST_OFFSITE_KEY" <<<"$text" || die "$2に試しで打った鍵がある"
}
check_restore_trial() {
  local archive="$1" out="$WORK/trial.out" body="$WORK/trial-web.json" code typed sent live digest success deadline trial_dir="$STATE/offsite/restore-trial" kept
  clean_machine
  unpack "$archive" new
  must_setup '戻せるかの試しの初めてのインストール' "$out" install
  wait_healthz
  make_offsite_key "$out"
  # 前の段の別の鍵が資格情報ストアに残っていても、試しで打つ鍵で送らせる（run 52116295037 は残った鍵で送って key_mismatch）
  timeout -k 10 600 env "ASHIATO_SETUP_TEST_KEY=$TEST_OFFSITE_KEY" "$SETUP" offsite-key enter >"$out" 2>&1 </dev/null ||
    { ng_report 'offsite-key enter が失敗' '' 2 "$out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  wait_healthz
  with_settings_write set_setting ASHIATO_OFFSITE_ALLOWED_NETS 127.0.0.0/8 || die '試験の許す網を設定に置けない'
  # runner の C: は余白（20 GiB）に足りないことがあるので、空きだけを差し込む（take_a_set と同じ理由）
  reg.exe add "$SERVICE_ENVIRONMENT_KEY" /v Environment /t REG_MULTI_SZ /d "ASHIATO_SERVER_TEST_BACKUP_SPACE=$ROOMY_DRIVE" /f >/dev/null ||
    die 'サーバのサービスの環境に差し込みを置けない'
  stop_service ashiato-server
  start_service ashiato-server
  wait_healthz
  send_records
  web_login
  code="$(web_put /backup/settings/offsite "{\"enabled\":true,\"url\":\"${ASHIATO_TEST_REST_URL:?ASHIATO_TEST_REST_URL が無い}/restore-trial\",\"password\":\"${ASHIATO_TEST_REST_PASSWORD:?ASHIATO_TEST_REST_PASSWORD が無い}\",\"login_password\":\"$SCREEN_PASSWORD\"}" "$body")"
  [[ "$code" == 200 ]] || die "試しの送り先を保存できない（HTTP $code・error: $(web_error "$body")）"
  assert_equal "$(trial_status restore_trial.ready)" False '送る前の、試せるか'
  code="$(web_post /backup/offsite/send-now '{}' "$body")"
  [[ "$code" == 202 ]] || die "今すぐ送るが受理されない（HTTP $code・error: $(web_error "$body")）"
  deadline=$((SECONDS + 600))
  # 予定の回が先に取った組の送りと取り違えないよう、今すぐの求めが終わるまで待つ
  until [[ "$(trial_status offsite.last_sent)" != None && "$(trial_status local.now_pending)" == False && "$(trial_status offsite.sending)" == None ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] || die_seen '拠点外へ 10 分で送れない' "$(cat "$STATE/offsite/status.json" "$STATE/backups/status.json" 2>/dev/null || true)"
    sleep 2
  done
  assert_equal "$(trial_status restore_trial.ready)" True '送れた後の、試せるか'
  assert_equal "$(trial_status restore_trial.due)" True '一度も試していないときの、試す時期か'
  sent="$(app_sql 'SELECT count(*) FROM core.event')"
  # 送った後に動いている DB だけを増やす。試しが数えるのが写しの側なら、増える前の数になる
  send_record
  live="$(records_fingerprint)"
  [[ "$(app_sql 'SELECT count(*) FROM core.event')" != "$sent" ]] || die '送った後の記録が増えていない'
  digest="$(settings_digest)"
  typed="$(sed 's/..../&-/g; s/-$//' <<<"$TEST_OFFSITE_KEY" | tr '[:upper:]' '[:lower:]')"

  # 送りの後始末（古い写しの整理）が送り手を持っている間は busy で断られるので、空くまで待つ
  deadline=$((SECONDS + 120))
  until code="$(web_post /backup/offsite/restore-trial "{\"key\":\"$typed\"}" "$body")"; [[ "$code" == 202 ]]; do
    [[ "$code" == 409 && "$SECONDS" -lt "$deadline" ]] || die "戻せるかの試しが受理されない（HTTP $code・error: $(web_error "$body")）"
    sleep 1
  done
  wait_trial
  [[ "$(trial_status restore_trial.last_failure)" == None ]] || die_seen '写しから戻せない' "$(trial_status restore_trial)"
  assert_equal "$(trial_status restore_trial.last_success.records)" "$sent" '写しから数えた記録の件数'
  assert_equal "$(trial_status restore_trial.due)" False '戻せた後の、試す時期か'
  [[ ! -e "$trial_dir" ]] || die '試しの一時の場所が残っている'
  echo '== Scenario: 拠点外の写しから戻せるかを、サービスのサーバが一時の場所で試せる'
  success="$(trial_status restore_trial.last_success)"

  start_trial "ZZZZ${typed:4}"
  wait_trial
  assert_equal "$(trial_status restore_trial.last_failure.reason)" key_mismatch '違う鍵の理由'
  assert_equal "$(trial_status restore_trial.last_success)" "$success" '違う鍵の後の、前に戻せた試し'
  [[ ! -e "$trial_dir" ]] || die '違う鍵の後に、一時の場所が残っている'
  echo '== Scenario: 違う鍵では戻せないと出て、前に戻せた時刻は残る'

  assert_equal "$(records_fingerprint)" "$live" '試しの後の、動いている記録'
  assert_equal "$(settings_digest)" "$digest" '試しの後の設定'
  assert_only_listener "$(db_listeners)"
  echo '== Scenario: 試しは、動いている記録と設定を変えず、待ち受けも増やさない'

  start_trial "$typed"
  taskkill.exe /F /PID "$(server_pid)" >/dev/null || die 'サーバを落とせない'
  # 起こし直しを待つ前に、置き去りの子が残っていれば数を記録する（1 人用の postgres は親が落ちると自分で終わる）
  echo "記録: サーバを落とした直後の試しの子の数: $(trial_processes)"
  start_service ashiato-server
  wait_healthz
  web_login
  assert_equal "$(trial_status restore_trial.last_failure.reason)" interrupted 'サーバを落とした後の理由'
  assert_equal "$(trial_status restore_trial.last_success)" "$success" 'サーバを落とした後の、前に戻せた試し'
  deadline=$((SECONDS + 300))
  while [[ -e "$trial_dir" || "$(trial_processes)" != 0 ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] || die_seen 'サーバを落とした後、一時の場所か試しの子が残っている' "$(ls -R "$trial_dir" 2>&1 | tail -n 20)"
    sleep 2
  done
  assert_equal "$(records_fingerprint)" "$live" 'サーバを落とした後の、動いている記録'
  echo '== Scenario: 試しの途中でサーバを落としても、次の起動で一時の場所が消える'

  assert_key_not_kept "$(outputs_and_logs "$out")" 'サーバのログ'
  kept="$(find "$STATE/offsite" "$STATE/backups" -maxdepth 1 -type f -exec cat {} +)" || die '状態の記録を読み切れない'
  assert_key_not_kept "$kept" '状態の記録'
  echo '== Scenario: 試しで打った鍵は、サーバのログと状態に残らない'
  reg.exe delete "$SERVICE_ENVIRONMENT_KEY" /v Environment /f >/dev/null || die 'サーバのサービスの差し込みを外せない'
  clean_machine
}

run_windows_check() {
  local archive
  [[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]] || die '実地の確かめは Windows（Git Bash）でだけ走る'
  # Git Bash の引数を Windows の場所に読み替えさせない（`/grant` などが場所に化ける）
  export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' PYTHONUTF8=1 PYTHONIOENCODING=utf-8
  for archive in "$@"; do [[ -f "$archive" ]] || die "配布 zip が無い: $archive"; done
  [[ "$1" != *package-windows-test* && "$2" == *package-windows-test* && "$3" == *package-windows-test* ]] ||
    die '引数の順が違う（配る zip・試験の旧 zip・試験の新 zip）'
  [[ ! -e "$SAME_DRIVE_FOLDER" ]] || die "$SAME_DRIVE_FOLDER が既にある（確かめの終わりに消すので、走らせない）"
  WORK="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-backup-install.XXXXXX")"
  trap windows_cleanup EXIT
  # 8.3 の短い名前（RUNNER~1）を長い名前に直す。diskpart は短い名前の場所で付けた VHD を後から選べないことがある
  WORK="$(cygpath -m -l "$WORK")"
  ng_inputs
  powershell.exe -NoProfile -NonInteractive -Command 'Set-Culture ja-JP' || die '地域の設定を ja-JP にできない'

  check_release_zip "$1"
  check_rerun_and_repair "$3"
  check_stop_after_role "$3"
  check_update_unrepresentable "$2" "$3"
  check_update "$2" "$3"
  check_service_takes_a_set
  make_drives
  check_backup_dir "$3"
  check_ch45_backup_web "$3"
  check_restore_trial "$3"
  check_backup_dir_lifecycle "$2" "$3"
  clean_machine
  echo 'OK: バックアップの実地の確かめ'
}

# 本物のインストーラとサーバに拠点外の鍵を持たせてから消し、鍵だけが資格情報ストアに残った PC にする
# （install-check.sh の拠点外の段の後と同じ形。CI の install-windows-update-apply が更新の試験の前に走らせる）
leave_offsite_key() {
  [[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]] || die '実地の確かめは Windows（Git Bash）でだけ走る'
  export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' PYTHONUTF8=1 PYTHONIOENCODING=utf-8
  [[ -f "$1" && "$1" == *package-windows-test* ]] || die "試験の zip が無い: $1"
  WORK="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-offsite-key.XXXXXX")"
  trap 'rm -rf "$WORK"' EXIT
  ng_inputs
  clean_machine
  unpack "$1" new
  must_setup '鍵を残すためのインストール' "$WORK/install.out" install
  wait_healthz
  make_offsite_key "$WORK/key.out"
  clean_machine
  echo 'OK: 拠点外の鍵だけを残した'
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
  assert_http_status 200 200 'HTTP'
  expect_fail assert_http_status 400 200 'HTTP'
  printf '[{"name":"E:","selectable":true},{"name":"X:","selectable":false,"reason":"no_permissions"}]\n' >"$WORK/drives.json"
  # 前の段が残した鍵だけを「ある」とみなし、ほかの失敗は通さない
  printf '鍵は既にあります。替えるときは offsite-key new --replace <場所> を使ってください\r\n' >"$WORK/key.out"
  offsite_key_exists "$WORK/key.out" || die 'self-test: 残っている鍵を見分けられない'
  printf '鍵を保存できません\r\n' >"$WORK/key.out"
  if offsite_key_exists "$WORK/key.out"; then die 'self-test: 別の失敗を、鍵が残っていると読んだ'; fi
  assert_ch45_drive_view "$WORK/drives.json" E X
  expect_fail assert_ch45_drive_view "$WORK/drives.json" X E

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

  local server='NT SERVICE\ashiato-server' root_acl good
  root_acl="$(acl_lines $'. NT SERVICE\\ashiato-server:(OI)(CI)(M)\r\n  runner\\admin:(OI)(CI)(RX)\r\n\r\n1 個のファイル' .)"
  good="$(acl_lines $'. NT SERVICE\\ashiato-server:(I)(OI)(CI)(M)\n  BUILTIN\\Administrators:(I)(OI)(CI)(F)\n  NT AUTHORITY\\SYSTEM:(I)(OI)(CI)(F)' .)"
  assert_sets_acl "$root_acl" "$good" "$server"
  expect_fail assert_sets_acl "$good" "$good" "$server"
  expect_fail assert_sets_acl "$root_acl" '' "$server"
  expect_fail assert_sets_acl "$root_acl" "$good"$'\n''runner\admin'$'\t''(I)(OI)(CI)(RX)' "$server"
  expect_fail assert_sets_acl "$root_acl" "${good/(F)/(RX)}" "$server"
  expect_fail assert_sets_acl "$root_acl" "${good/(M)/(RX)}" "$server"
  expect_fail assert_sets_acl "$root_acl" "$server"$'\t''(I)(OI)(CI)(M)' "$server"

  local default_acl chosen_acl
  default_acl="$good"
  chosen_acl="$(acl_lines $'. NT AUTHORITY\\SYSTEM:(OI)(CI)(F)\n  BUILTIN\\Administrators:(OI)(CI)(F)\n  NT SERVICE\\ashiato-server:(OI)(CI)(M)' .)"
  assert_chosen_acl "$default_acl" "$chosen_acl"
  expect_fail assert_chosen_acl "$default_acl" "$default_acl"
  expect_fail assert_chosen_acl "$default_acl" ''
  expect_fail assert_chosen_acl "$default_acl" "$chosen_acl"$'\n''Everyone'$'\t''(OI)(CI)(RX)'
  expect_fail assert_chosen_acl "$default_acl" "${chosen_acl/(F)/(RX)}"

  assert_only_services_write "$root_acl"$'\n''NT SERVICE\ashiato-db'$'\t''(OI)(CI)(M)' '置き場'
  assert_only_services_write "$chosen_acl" '置き場'
  expect_fail assert_only_services_write '' '置き場'
  local perm
  for perm in '(OI)(CI)(M)' '(F)' '(W)' '(RX,WD)' '(OI)(CI)(IO)(M)'; do
    expect_fail assert_only_services_write "$chosen_acl"$'\n''runner\other'$'\t'"$perm" '置き場'
  done

  assert_contains 'a E:\keep b' 'E:\keep' '出力'
  expect_fail assert_contains 'a' 'E:\keep' '出力'
  assert_refused 1 'この置き場には権限を付けられない: x' 'この置き場には権限を付けられない'
  expect_fail assert_refused 0 'この置き場には権限を付けられない' 'この置き場には権限を付けられない'
  expect_fail assert_refused 1 '別の理由' 'この置き場には権限を付けられない'

  assert_ansi_code_page_not_utf8 932
  local warned='警告: バックアップを取る役割を整え直せません（利用者名 ashiato-test\😀 を Windows の文字コード 932 で表せない）。ほかは続けます。前に整っていなければ、この PC のバックアップは取れません'
  assert_unrepresentable_notice $'更新します\n'"$warned" 'ashiato-test\😀'
  expect_fail assert_unrepresentable_notice '警告: バックアップを取る役割を整え直せません（）。ほかは続けます。前に整っていなければ、この PC のバックアップは取れません' 'ashiato-test\😀'
  expect_fail assert_unrepresentable_notice "${warned/ashiato-test\\😀/someone}" 'ashiato-test\😀'
  expect_fail assert_unrepresentable_notice "${warned/で表せない/を読めない}" 'ashiato-test\😀'
  expect_fail assert_unrepresentable_notice $'利用者名 ashiato-test\\😀 を Windows の文字コード 932 で表せない）\nこの PC のバックアップは取れません' 'ashiato-test\😀'
  expect_fail assert_unrepresentable_notice '' 'ashiato-test\😀'
  expect_fail assert_ansi_code_page_not_utf8 65001
  expect_fail assert_ansi_code_page_not_utf8 ''

  SETTINGS="$WORK/chosen.json"
  printf '{"API_TOKEN":"t"}\n' >"$SETTINGS"
  assert_no_chosen_keys '自己試験'
  assert_equal "$(chosen_keys)" '|' '選んでいない設定'
  printf '{"%s":"R:\\\\keep","%s":"abc"}\n' "$CHOSEN_DIR_KEY" "$CHOSEN_ID_KEY" >"$SETTINGS"
  assert_equal "$(chosen_keys)" 'R:\keep|abc' '選んだ設定'
  expect_fail assert_no_chosen_keys '自己試験'
  printf '{' >"$SETTINGS"
  expect_fail assert_no_chosen_keys '自己試験'

  assert_equal "$(vhd_create_script 'C:\t\a.vhdx' ntfs 1024 R | tr -d '\r')" \
    $'create vdisk file="C:\\t\\a.vhdx" maximum=1024 type=expandable\nselect vdisk file="C:\\t\\a.vhdx"\nattach vdisk\ncreate partition primary\nformat fs=ntfs quick label=ashiato\nassign letter=R' 'VHD を作る台本'
  assert_equal "$(vhd_detach_script 'C:\t\a.vhdx' | tr -d '\r')" $'select vdisk file="C:\\t\\a.vhdx"\ndetach vdisk' 'VHD を外す台本'
  assert_equal "$(service_test_environment '')" 'ASHIATO_SERVER_TEST_BACKUP_NOW=1' '実測の回のサービスの環境'
  assert_equal "$(service_test_environment 2:1)" 'ASHIATO_SERVER_TEST_BACKUP_NOW=1\0ASHIATO_SERVER_TEST_BACKUP_SPACE=2:1' '空きを差し込む回のサービスの環境'
  # 空きを差し込むのは既定の置き場（C:）に取らせる回だけ。VHD の置き場に取らせる回は実際に測る
  assert_equal "$(grep -c '^ *take_a_set .*"\$ROOMY_DRIVE"$' "${BASH_SOURCE[0]}")" 1 '空きを差し込む回の数'
  assert_equal "$(grep -c '^ *take_a_set "\$SETS" .*"\$ROOMY_DRIVE"$' "${BASH_SOURCE[0]}")" 1 '空きを差し込むのは既定の置き場'

  # 組の指紋は、印のファイルを除いた名前と中身で決まる
  local fingerprint
  mkdir -p "$WORK/sets/one-full/db"
  echo a >"$WORK/sets/one-full/db/file"
  echo m1 >"$WORK/sets/place.json"
  fingerprint="$(sets_fingerprint "$WORK/sets")"
  echo m2 >"$WORK/sets/place.json"
  assert_equal "$(sets_fingerprint "$WORK/sets")" "$fingerprint" '印を替えた後の指紋'
  echo b >"$WORK/sets/one-full/db/file"
  [[ "$(sets_fingerprint "$WORK/sets")" != "$fingerprint" ]] || die '中身を替えても指紋が同じ'
  expect_fail sets_fingerprint "$WORK/no-sets"
  assert_equal "$(set_manifests "$WORK/sets" | wc -l | tr -d ' ')" 0 '目録の無い組の数'
  echo '{}' >"$WORK/sets/one-full/manifest.json"
  mkdir -p "$WORK/sets/two-incr.part"
  echo '{}' >"$WORK/sets/two-incr.part/manifest.json"
  wait_for_a_set "$WORK/sets" ''
  assert_equal "$TAKEN" "$WORK/sets/one-full/manifest.json" '増えた目録'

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

  assert_updated_version '0.0.3 (abc)' '0.0.3 (abc)' '0.0.2 (abc)'
  expect_fail assert_updated_version '0.0.2 (abc)' '0.0.3 (abc)' '0.0.2 (abc)'
  expect_fail assert_updated_version '0.0.31' '0.0.3' '0.0.2'
  expect_fail assert_updated_version '0.0.3' '0.0.3' '0.0.3'
  expect_fail assert_updated_version '' '' '0.0.2'
  expect_fail assert_updated_version '' '0.0.3' '0.0.2'
  expect_fail assert_updated_version '0.0.3' '0.0.3' ''
  # 実行ファイルから読む版は、番号に依らず入った版と zip の版を比べる
  PROGRAM="$WORK/installed"
  local place
  fake_version() { # 展開先 版
    mkdir -p "$1"
    printf '#!/usr/bin/env bash\n[[ "$1" == --version ]] && printf "%%s\\r\\n" "%s"\n' "$2" >"$1/ashiato-server.exe"
    chmod +x "$1/ashiato-server.exe"
  }
  fake_version "$WORK/zip-old" 0.0.2
  fake_version "$WORK/zip-new" 0.0.3
  fake_version "$PROGRAM" 0.0.3
  assert_updated
  fake_version "$PROGRAM" 0.0.2
  expect_fail assert_updated
  fake_version "$PROGRAM" 0.0.3
  for place in "$WORK/zip-old" "$WORK/zip-new" "$PROGRAM"; do
    mv "$place/ashiato-server.exe" "$place/away"
    expect_fail assert_updated
    mv "$place/away" "$place/ashiato-server.exe"
  done
  # PATH の whoami.exe は Git Bash の GNU のものになる。Windows 本体のものを windows_whoami で呼ぶ
  ! sed '/^self_test() {/,$d' "${BASH_SOURCE[0]}" | grep -nvE '^[[:space:]]*#' | grep -E '(^|[^/])whoami\.exe' >&2 || die '実地の確かめが PATH の whoami.exe を呼ぶ'
  # 実地の確かめに版の番号を書かない
  ! sed '/^self_test() {/,$d' "${BASH_SOURCE[0]}" | grep -nE "'[0-9]+\.[0-9]+\.[0-9]+'" >&2 || die '実地の確かめに版の番号がある'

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

# 読み込まれたとき（restore-install.sh）は、道具だけを渡す
[[ "${BASH_SOURCE[0]}" == "$0" ]] || return 0
[[ "${1:-}" == --list && $# == 1 ]] && { list_scenarios; exit 0; }
[[ "${1:-}" == --self-test && $# == 1 ]] && { self_test; exit 0; }
[[ "${1:-}" == --leave-offsite-key && $# == 2 ]] && { leave_offsite_key "$2"; exit 0; }
[[ $# == 3 ]] || usage
run_windows_check "$@"
