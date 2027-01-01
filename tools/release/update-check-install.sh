#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# 観測を出す部品（die・die_seen・ng_report と、命令の記録の包み）。NG の行は部品の口だけが出す（CH16）
. "$root/tools/release/check-ng-observations.sh"
. "$root/tools/release/test-label-env.sh"
PROGRAM='C:/Program Files/ashiato'
UPDATER="$PROGRAM/ashiato-updater.exe"
UPDATER_DIR='C:/ProgramData/ashiato-updater'
RULE='ashiato-update-check-ci-outbound'
URL='http://127.0.0.1:18701'
STATE='C:/ProgramData/ashiato'
# 画面の合言葉（インストールと repair に渡す）。観測で伏せる値にも同じ変数を使う（写しを持たない）
TEST_PASSWORD='update-check-test-password-0123'
RELEASE_PASSWORD='update-check-release-password-0123'
WORK=''
PORT_PID=''

usage() { echo "使い方: $0 --block-outbound | --self-test | --list | <配布 zip>" >&2; exit 2; }

scenario_names=(
  '更新係はサービス専用のアカウントで自動で起きる'
  '更新係のアカウントは状態の置き場を読めない'
  '更新係の置き場は、サーバが読めて書けない'
  '切ると更新係のサービスが止まり、問い合わせが無くなる'
  '入れ直すと更新係が起きて確かめる'
  'インストールの最後に更新の確認が有効なことと切り方を示し、その後に更新係が起きる'
  '配布元に届かなくてもインストールは終わる'
  '更新係の無いインストールを走らせ直すと、更新係が足される'
  '切った更新の確認は、走らせ直しでも切ったまま'
  'repair は更新係に触れない'
)

list_scenarios() { printf '%s\n' "${scenario_names[@]}"; }

windows_dir() { cygpath -u "${WINDIR:-${SystemRoot:-C:\\Windows}}"; }
windows_netsh() { MSYS2_ARG_CONV_EXCL='*' ng_observed_exec netsh.exe "$(windows_dir)/System32/netsh.exe" "$@"; }
windows_sc() { MSYS2_ARG_CONV_EXCL='*' ng_observed_exec sc.exe "$(windows_dir)/System32/sc.exe" "$@" 2>/dev/null | tr -d '\r'; }
windows_icacls() { MSYS2_ARG_CONV_EXCL='*' ng_observed_exec icacls.exe "$(windows_dir)/System32/icacls.exe" "$@" 2>/dev/null | tr -d '\r'; }

# 観測で伏せる値を 1 行ずつ出す（部品が呼ぶ。design D4）。2 つの画面の合言葉は、設定を読めなくても出す。
# 設定のファイルが無ければ rc=0、あるのに読めない・形が読めないときだけ rc≠0（部品は記録とファイルの末尾を出さない）
ng_secret_values() {
  printf '%s\n' "$TEST_PASSWORD" "$RELEASE_PASSWORD"
  ng_settings_secrets "$STATE/settings/server.json" "$STATE/settings/owner.json"
}
# 判定が落ちたときの観測の入力（design D3。偽の配布元の URL は渡さない）。$1 は命令の記録の置き場
ng_inputs() {
  NG_STATE_DIR="$STATE" NG_HEALTHZ_URL='http://127.0.0.1:18700/healthz' NG_OBSERVED_DIR="$1"
  NG_SETTINGS_FILES="$STATE/settings/server.json"$'\n'"$STATE/settings/owner.json"
}

# 127.0.0.0/8 と ::1 は残す。インストールされた updater だけを対象にするため、
# PostgreSQL・サーバ・インストーラの loopback 通信は壊さない。
block_outbound() {
  windows_netsh advfirewall firewall add rule "name=$RULE" dir=out action=block \
    "program=$(win "$UPDATER")" "remoteip=0.0.0.0-126.255.255.255,128.0.0.0-255.255.255.255,::2-ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff" enable=yes
}

win() { printf '%s' "${1//\//\\}"; }
state_code() { windows_sc query "$1" | awk -F ':' '_done { next } toupper($1) ~ /STATE/ { split($2,a," "); print a[1]; _done = 1; next }'; }
wait_state() {
  # limit は別の local で先に決める。同じ local の中で参照すると、展開が代入より先に起きて set -u で落ちる
  local service="$1" expected="$2" limit="${3:-90}"
  local deadline=$((SECONDS + limit))
  while [[ "$(state_code "$service")" != "$expected" ]]; do
    [[ $SECONDS -lt $deadline ]] || die "$service が状態 $expected にならない"
    sleep 1
  done
}
assert_service() {
  local service="$1" qc
  qc="$(windows_sc qc "$service")"
  grep -Eq 'START_TYPE[[:space:]]*:[[:space:]]*2' <<<"$qc" || die_seen "$service が自動で起きない" "$qc"
  grep -Eiq "SERVICE_START_NAME[[:space:]]*:[[:space:]]*NT SERVICE\\\\$service[[:space:]]*$" <<<"$qc" ||
    die_seen "$service が専用アカウントで動かない" "$qc"
}
wait_updater_request() {
  local count_file="$1" expected="$2" deadline=$((SECONDS + 60)) count
  while :; do
    # $(<file) は単独で書いたときだけ読む。2>/dev/null や || を付けると常に空になる
    count="$(cat "$count_file" 2>/dev/null || true)"; count="${count:-0}"
    [[ "$count" -ge "$expected" ]] && return 0
    [[ $SECONDS -lt $deadline ]] || die '更新係の問い合わせが無い'
    sleep 1
  done
}

assert_disabled_service() {
  local service="$1" qc
  qc="$(windows_sc qc "$service")"
  grep -Eq 'START_TYPE[[:space:]]*:[[:space:]]*4' <<<"$qc" || die_seen "$service が無効でない" "$qc"
}

assert_disabled_setting() {
  local path="$1"
  grep -Eq '"enabled"[[:space:]]*:[[:space:]]*false' "$path" || die '無効状態が保持されない'
}

assert_updater_acl_text() {
  local acl="$1" check_acl
  ! grep -Eq '^.*\(I\)' <<<"$acl" || die '更新係の ACL が親から継承されている'
  grep -Fq 'NT SERVICE\ashiato-updater:(OI)(CI)(M)' <<<"$acl" || die '更新係の書き ACL が無い'
  grep -Fq 'NT SERVICE\ashiato-server:(OI)(CI)(RX)' <<<"$acl" || die 'サーバの読み取り ACL が無い'
  ! grep -Eqi 'Users|Authenticated Users|Everyone' <<<"$acl" || die '更新係の置き場に広い ACL がある'
  check_acl="$(windows_icacls "$(win "$UPDATER_DIR")\settings\check.json")"
  ! grep -Eqi 'NT SERVICE\\(ashiato-updater|ashiato-server).*\((F|M)\)' <<<"$check_acl" || die 'check.json にサービスの書き ACL がある'
  grep -Eqi 'NT SERVICE\\(ashiato-updater|ashiato-server).*\(R\)' <<<"$check_acl" || die 'check.json のサービス読み取り ACL が無い'
  grep -Eqi 'BUILTIN\\Administrators.*F|NT AUTHORITY\\SYSTEM.*F' <<<"$check_acl" || die 'check.json の管理者または SYSTEM の ACL が無い'
}

# 状態の置き場の ACL を読む。/T の途中で DB などのファイルが消えると /C 付きでも rc≠0 になるので 3 回まで読み直し、
# それでも rc≠0 なら何も出さない（下の判定が落とす。update-apply-install.sh の observe_state_acl_after と同じ理由）
read_state_acl() {
  local acl attempt
  for attempt in 1 2 3; do
    if acl="$(windows_icacls 'C:\ProgramData\ashiato' /T /C)"; then printf '%s\n' "$acl"; return 0; fi
    (( attempt < 3 )) && sleep "${STATE_ACL_RETRY_SLEEP:-2}"
  done
  return 0
}

# 状態の置き場の ACL に更新係がいないこと。調べられなかった（空・途中で落ちた）ときは、いないと読まずに落とす
assert_state_acl_text() {
  local acl="$1"
  grep -Fqi 'NT SERVICE\ashiato-server' <<<"$acl" || die '状態の置き場の ACL を読めていない（サーバの行が無い）'
  ! grep -Fqi 'NT SERVICE\ashiato-updater' <<<"$acl" || die '状態の ACL に更新係がある'
}

assert_trace_start_after_notice() {
  local trace="$1" notice start
  notice="$(grep -n '更新の確認: 有効' "$trace" | tail -n1 | cut -d: -f1)"
  start="$(grep -n 'result=ok sc.exe start ashiato-updater' "$trace" | tail -n1 | cut -d: -f1)"
  [[ -n "$start" && -n "$notice" && "$start" -gt "$notice" ]] || die '案内より後に更新係を開始していない'
}

# 更新係に見せる時刻は、本物の今から $1 日後。日付を直に書くと、本物の日付が追いついた日から落ちる
# （インストール直後の確かめは本物の時計で記録され、24 時間たつまで次を確かめないため。2027-01-01 に実際に落ちた）
test_clock_after_days() { date -u -d "+$1 day" +%Y-%m-%dT%H:%M:%SZ; }

write_test_clock() {
  local value; value="$(test_clock_after_days "$1")" || die 'にせの時計の時刻を作れない'
  [[ "$archive" == *package-windows-test* ]] || return 0
  local hooks="$UPDATER_DIR/settings/test-hooks.json"
  python - "$hooks" "$value" <<'PY'
import json, pathlib, sys
path = pathlib.Path(sys.argv[1])
try: value = json.loads(path.read_text())
except (FileNotFoundError, json.JSONDecodeError): value = {}
value['now'] = sys.argv[2]
path.write_text(json.dumps(value, separators=(',', ':')) + '\n')
PY
}

# repair が受け付ける「DB はあるがサーバの秘密が無い」状態を作る。更新係の設定は
# repair の対象外なので、この fixture で退けない。
prepare_repair_fixture() {
  local server_settings="$1" backup="$2"
  [[ -f "$server_settings" ]] || die 'repair 用のサーバ設定が無い'
  mv "$server_settings" "$backup"
}

reset_machine() {
  local service until
  for service in ashiato-updater ashiato-server ashiato-db; do
    if windows_sc query "$service" >/dev/null 2>&1; then
      windows_sc stop "$service" >/dev/null 2>&1 || true
      until=$((SECONDS + 120))
      while [[ "$(state_code "$service")" != 1 && "$SECONDS" -lt "$until" ]]; do sleep 1; done
      windows_sc delete "$service" >/dev/null 2>&1 || true
    fi
  done
  taskkill.exe /F /IM ashiato-updater.exe >/dev/null 2>&1 || true
  taskkill.exe /F /IM ashiato-server.exe >/dev/null 2>&1 || true
  taskkill.exe /F /IM postgres.exe >/dev/null 2>&1 || true
  reg.exe delete 'HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\ashiato' /f >/dev/null 2>&1 || true
  rm -rf "$PROGRAM" "$UPDATER_DIR"
  if [[ -e 'C:/ProgramData/ashiato' ]]; then
    windows_icacls 'C:\ProgramData\ashiato' /setowner '*S-1-5-32-544' /T /C /L >/dev/null 2>&1 || true
    windows_icacls 'C:\ProgramData\ashiato' /grant '*S-1-5-32-544:(OI)(CI)F' /T /C /L >/dev/null 2>&1 || true
    rm -rf 'C:/ProgramData/ashiato'
  fi
}

start_receiver() {
  local count_file="$1" port=18701
  # MSYS_NO_PATHCONV=1 の下では /tmp/... が変換されず、Windows の python は C:\tmp\... を探す。Windows の形で渡す
  python - "$port" "$(cygpath -w "$count_file")" <<'PY' &
import http.server, pathlib, sys
class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        p = pathlib.Path(sys.argv[2])
        n = int(p.read_text() or '0') if p.exists() else 0
        p.write_text(str(n + 1))
        data = b'[]'
        self.send_response(200); self.send_header('Content-Length', str(len(data))); self.end_headers(); self.wfile.write(data)
    def log_message(self, *_): pass
http.server.HTTPServer(('127.0.0.1', int(sys.argv[1])), Handler).serve_forever()
PY
  PORT_PID=$!
}

stop_receiver() { [[ -z "$PORT_PID" ]] || { kill "$PORT_PID" 2>/dev/null || true; wait "$PORT_PID" 2>/dev/null || true; PORT_PID=''; }; }
cleanup() { local rc=$?; stop_receiver; [[ -z "$WORK" ]] || rm -rf "$WORK"; exit "$rc"; } # ng-observations: 受けた終了コードの素通し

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

install_zip() {
  local archive="$1" output="$2" test_url=''
  use_test_label_key_for "$archive" || die '試験の公開鍵を試験の zip に渡せない'
  extract_zip "$archive" "$WORK/unpacked"
  [[ -f "$WORK/unpacked/ashiato-setup.exe" ]] || die 'zip にインストーラが無い'
  place_test_label_signature "$archive" "$WORK/unpacked" || die '試験の署名ファイルをインストーラの横に置けない'
  if [[ "$archive" == *package-windows-test* ]]; then test_url="$URL"; fi
  if [[ -n "$test_url" ]]; then
    printf '%s\n%s\n' "$TEST_PASSWORD" "$TEST_PASSWORD" |
      env ASHIATO_SETUP_TEST_UPDATER_URL="$test_url" ASHIATO_SETUP_TEST_TRACE=1 \
      "$WORK/unpacked/ashiato-setup.exe" install >"$output" 2>&1
  else
    printf '%s\n%s\n' "$RELEASE_PASSWORD" "$RELEASE_PASSWORD" |
      "$WORK/unpacked/ashiato-setup.exe" install >"$output" 2>&1
  fi
}

# repair は server.json を作り直すので、画面の合言葉をもう一度受け取る。最初の install と同じ
# 試験用の値を渡し、CI の標準入力が閉じていても対話待ちで失敗しないようにする。
repair_password() {
  local archive="$1"
  if [[ "$archive" == *package-windows-test* ]]; then
    printf '%s\n%s\n' "$TEST_PASSWORD" "$TEST_PASSWORD"
  else
    printf '%s\n%s\n' "$RELEASE_PASSWORD" "$RELEASE_PASSWORD"
  fi
}

# 試験の zip（開発版でないもの）を入れた後、プログラムの置き場にその番号の署名ファイルがあるか（review/code.md R40）。
# 配る形の zip と開発版の zip は署名ファイルを持たないので見ない
assert_program_label_signature() {
  local archive="$1" version
  [[ "$archive" == *package-windows-test* ]] || return 0
  [[ "$(basename "$archive")" != *-dev.* ]] || return 0
  version="$(test_label_archive_version "$archive")"
  [[ -f "$PROGRAM/ashiato-label-${version}-build.sig" ]] ||
    die "初めてのインストールの後、プログラムの置き場に署名ファイルが無い: ashiato-label-${version}-build.sig"
}

check_zip() {
  local archive="$1" out
  [[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]] || die '実地の確かめは Windows（Git Bash）でだけ走る'
  export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' PYTHONUTF8=1 PYTHONIOENCODING=utf-8
  [[ -f "$archive" ]] || die "配布 zip が無い: $archive"
  WORK="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-update-check.XXXXXX")"
  trap cleanup EXIT
  out="$WORK/install.out"
  ng_inputs "$WORK"
  reset_machine

  start_receiver "$WORK/requests"
  echo '=== 更新係（配る zip | 試験の zip）'
  install_zip "$archive" "$out" || { cat "$out" >&2; die '更新係を含むインストールが失敗'; }
  # 何も入っていない PC へのインストールでも、横の署名ファイルが通ればインストーラがプログラムの置き場へ並べる。
  # 走らせ直し・repair はプログラムの置き場のインストーラで走るので、ここで手で写さず、置かれたことを確かめる
  # （手で写すと、初めてのインストールが置かない不具合を隠す。review/code.md R40）
  assert_program_label_signature "$archive"

  echo '== Scenario: 更新係はサービス専用のアカウントで自動で起きる'
  assert_service ashiato-updater
  [[ "$(state_code ashiato-updater)" == 4 ]] || die '更新係が実行中でない'

  echo '== Scenario: 更新係のアカウントは状態の置き場を読めない'
  assert_state_acl_text "$(read_state_acl)"

  echo '== Scenario: 更新係の置き場は、サーバが読めて書けない'
  local updater_acl="$(windows_icacls "$(win "$UPDATER_DIR")")"
  assert_updater_acl_text "$updater_acl"

  echo '== Scenario: 切ると更新係のサービスが止まり、問い合わせが無くなる'
  local before=0; [[ -f "$WORK/requests" ]] && before="$(<"$WORK/requests")"
  write_test_clock 0
  "$PROGRAM/ashiato-setup.exe" update-check off >/dev/null 2>&1 || die 'update-check off が失敗'
  wait_state ashiato-updater 1
  if [[ "$archive" == *package-windows-test* ]]; then
    "$UPDATER" once >/dev/null 2>&1 || die '無効化後の 1 回目の確かめが失敗'
    write_test_clock 1
    "$UPDATER" once >/dev/null 2>&1 || die '無効化後の 2 回目の確かめが失敗'
  fi
  sleep 3
  local after=0; [[ -f "$WORK/requests" ]] && after="$(<"$WORK/requests")"
  [[ "$after" == "$before" ]] || die '無効化後に問い合わせが増えた'

  echo '== Scenario: 入れ直すと更新係が起きて確かめる'
  "$PROGRAM/ashiato-setup.exe" update-check on >/dev/null 2>&1 || die 'update-check on が失敗'
  wait_state ashiato-updater 4
  if [[ "$archive" == *package-windows-test* ]]; then
    write_test_clock 2
    wait_updater_request "$WORK/requests" "$((before + 1))"
    [[ "$(<"$WORK/requests")" == "$((before + 1))" ]] || die '有効化後の問い合わせが 1 件でない'
  fi

  echo '== Scenario: インストールの最後に更新の確認が有効なことと切り方を示し、その後に更新係が起きる'
  grep -Fq '更新の確認: 有効' "$out" || die '有効の案内が無い'
  grep -Fq 'ashiato-setup.exe update-check off' "$out" || die '切り方の案内が無い'
  [[ "$archive" == *package-windows-test* ]] && assert_trace_start_after_notice "$out"

  echo '== Scenario: 配布元に届かなくてもインストールは終わる'
  [[ "$(state_code ashiato-db)" == 4 && "$(state_code ashiato-server)" == 4 ]] || die '本体のサービスが動いていない'
  [[ -f "$UPDATER_DIR/checks.jsonl" ]] || die '更新係の記録が無い'
  if [[ "$archive" != *package-windows-test* ]]; then
    grep -Eq 'unreachable|timeout' "$UPDATER_DIR/checks.jsonl" || die '配布元に届かない記録が無い'
  fi

  # 配る形の zip は何も入っていない段でだけ入れる（ST64 D8）。入っている PC での走らせ直し・repair は、試験の鍵を
  # 読まない配る形ではラベルの守りで止まるので、その Scenario は試験の zip で見る。配る形では止まることを見る
  if [[ "$archive" != *package-windows-test* ]]; then
    local release_settings_sum release_rerun_out="$WORK/release-rerun.out"
    release_settings_sum="$(sha256sum 'C:/ProgramData/ashiato/settings/server.json' | cut -d' ' -f1)"
    if repair_password "$archive" | "$PROGRAM/ashiato-setup.exe" install >"$release_rerun_out" 2>&1; then
      die '入っている PC で配る形の走らせ直しが進んだ（ラベルの守りを通った）'
    fi
    grep -Fq 'は入りませんでした' "$release_rerun_out" || { cat "$release_rerun_out" >&2; die '配る形の走らせ直しがラベルの守りでない理由で止まった'; }
    [[ "$(sha256sum 'C:/ProgramData/ashiato/settings/server.json' | cut -d' ' -f1)" == "$release_settings_sum" ]] ||
      die '守りで止まった走らせ直しが設定を書き換えた'
  else
    check_installed_rerun "$archive"
  fi
  echo 'OK: 更新係の Windows CI の実地の確かめ'
}

# 入っている PC での走らせ直しと repair（試験の zip だけ。プログラムの置き場のインストーラが試験の鍵の署名ファイルで
# ラベルの守りを通る。ST64 D8・review/code.md R19）
check_installed_rerun() {
  local archive="$1"
  echo '== Scenario: 更新係の無いインストールを走らせ直すと、更新係が足される'
  local settings_sum db_sum
  settings_sum="$(sha256sum 'C:/ProgramData/ashiato/settings/server.json' | cut -d' ' -f1)"
  db_sum="$(sha256sum 'C:/ProgramData/ashiato/db/17/PG_VERSION' | cut -d' ' -f1)"
  windows_sc stop ashiato-updater >/dev/null || true
  deadline=$((SECONDS + 120)); while [[ "$(state_code ashiato-updater)" != 1 && "$SECONDS" -lt "$deadline" ]]; do sleep 1; done
  windows_sc delete ashiato-updater >/dev/null || true
  rm -rf "$UPDATER_DIR"
  "$PROGRAM/ashiato-setup.exe" install >/dev/null 2>&1 || die '走らせ直しが失敗'
  assert_service ashiato-updater
  [[ -d "$UPDATER_DIR" ]] || die '更新係の置き場ができない'
  [[ "$(sha256sum 'C:/ProgramData/ashiato/settings/server.json' | cut -d' ' -f1)" == "$settings_sum" ]] || die '走らせ直しで設定が変わった'
  [[ "$(sha256sum 'C:/ProgramData/ashiato/db/17/PG_VERSION' | cut -d' ' -f1)" == "$db_sum" ]] || die '走らせ直しで DB が変わった'

  echo '== Scenario: 切った更新の確認は、走らせ直しでも切ったまま'
  "$PROGRAM/ashiato-setup.exe" update-check off >/dev/null 2>&1 || die '再実行前の無効化が失敗'
  "$PROGRAM/ashiato-setup.exe" install >/dev/null 2>&1 || die '無効状態の走らせ直しが失敗'
  assert_disabled_setting "$UPDATER_DIR/settings/check.json"
  assert_disabled_service ashiato-updater

  echo '== Scenario: repair は更新係に触れない'
  local updater_sum="$(sha256sum "$UPDATER_DIR/checks.jsonl" | cut -d' ' -f1)" repair_out="$WORK/repair.out"
  prepare_repair_fixture 'C:/ProgramData/ashiato/settings/server.json' "$WORK/server.json.away"
  repair_password "$archive" | ASHIATO_SETUP_TEST_TRACE=1 "$PROGRAM/ashiato-setup.exe" repair >"$repair_out" 2>&1 || {
    cat "$repair_out" >&2
    die 'repair が失敗'
  }
  ! grep -Fq 'ashiato-updater' "$repair_out" || die 'repair の命令に更新係が出た'
  assert_disabled_setting "$UPDATER_DIR/settings/check.json"
  assert_disabled_service ashiato-updater
  [[ "$(sha256sum "$UPDATER_DIR/checks.jsonl" | cut -d' ' -f1)" == "$updater_sum" ]] || die 'repair が更新係の記録を変えた'
}

self_test() {
  local work fake log body name count fake_output acl_good bad_acl password_lines err
  expect_fail() { if ( "$@" ) >/dev/null 2>&1; then die "失敗すべき判定が通った: $*"; fi; }
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-update-self-test.XXXXXX")"
  trap 'rm -rf "${work:-}"' EXIT
  fake="$work/windows/System32"; mkdir -p "$fake" "$work/bin"
  cat >"$work/bin/cygpath" <<'EOF'
#!/usr/bin/env bash
[[ "$1" == -u ]] && printf '%s\n' "$2"
EOF
  chmod +x "$work/bin/cygpath"
  export PATH="$work/bin:$PATH"
  cat >"$fake/netsh.exe" <<'EOF'
#!/usr/bin/env bash
printf '<%s>\n' "$@"
EOF
  chmod +x "$fake/netsh.exe"
  cat >"$fake/sc.exe" <<'EOF'
#!/usr/bin/env bash
start=2; [[ "${SC_MODE:-}" == disabled ]] && start=4
account="NT SERVICE\\$2"; [[ "${SC_MODE:-}" == bad-account ]] && account='LocalSystem'
printf 'SERVICE_NAME: %s\n        START_TYPE         : %s   START\n        SERVICE_START_NAME : %s\n' "$2" "$start" "$account"
EOF
  chmod +x "$fake/sc.exe"
  cat >"$fake/icacls.exe" <<'EOF'
#!/usr/bin/env bash
if [[ "$*" == *'check.json'* ]]; then
  printf 'C:\\ProgramData\\ashiato-updater\\settings\\check.json NT SERVICE\\ashiato-updater:(R)\nC:\\ProgramData\\ashiato-updater\\settings\\check.json NT SERVICE\\ashiato-server:(R)\nC:\\ProgramData\\ashiato-updater\\settings\\check.json BUILTIN\\Administrators:(F)\nC:\\ProgramData\\ashiato-updater\\settings\\check.json NT AUTHORITY\\SYSTEM:(F)\n'
elif [[ "${ACL_MODE:-}" == inherited ]]; then
  printf 'C:\\ProgramData\\ashiato-updater NT SERVICE\\ashiato-updater:(I)(OI)(CI)(M)\n'
elif [[ "${ACL_MODE:-}" == no-updater ]]; then
  printf 'C:\\ProgramData\\ashiato-updater NT SERVICE\\ashiato-server:(OI)(CI)(RX)\n'
elif [[ "${ACL_MODE:-}" == server-write ]]; then
  printf 'C:\\ProgramData\\ashiato-updater NT SERVICE\\ashiato-updater:(OI)(CI)(M)\nC:\\ProgramData\\ashiato-updater NT SERVICE\\ashiato-server:(OI)(CI)(M)\n'
else
  printf 'C:\\ProgramData\\ashiato-updater NT SERVICE\\ashiato-updater:(OI)(CI)(M)\nC:\\ProgramData\\ashiato-updater NT SERVICE\\ashiato-server:(OI)(CI)(RX)\n'
fi
EOF
  chmod +x "$fake/icacls.exe"
  export WINDIR="$work/windows"
  log="$(cygpath() { [[ $1 == -u ]] && printf '%s\n' "$2"; }; WINDIR="$work/windows" block_outbound)"
  grep -Fq '<dir=out>' <<<"$log" && grep -Fq '<action=block>' <<<"$log" || die 'netsh の遮断引数が違う'
  grep -Fq '<remoteip=0.0.0.0-126.255.255.255,128.0.0.0-255.255.255.255,::2-ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff>' <<<"$log" || die 'loopback 以外の範囲で遮断していない'
  fake_output="$(cygpath() { [[ $1 == -u ]] && printf '%s\n' "$2"; }; WINDIR="$work/windows" windows_sc qc ashiato-updater)"
  grep -Fq 'START_TYPE         : 2' <<<"$fake_output" || die '偽の sc.exe を読めない'
  fake_output="$(cygpath() { [[ $1 == -u ]] && printf '%s\n' "$2"; }; WINDIR="$work/windows" windows_icacls 'C:\\ProgramData\\ashiato-updater' /T)"
  grep -Fqi 'ashiato-updater' <<<"$fake_output" || die '偽の icacls を読めない'
  export SC_MODE=''
  assert_service ashiato-updater
  expect_fail assert_disabled_service ashiato-updater
  export SC_MODE=disabled
  expect_fail assert_service ashiato-updater
  export SC_MODE=bad-account
  expect_fail assert_service ashiato-updater
  export SC_MODE=disabled
  assert_disabled_service ashiato-updater
  export ACL_MODE=''
  acl_good="$(cygpath() { [[ $1 == -u ]] && printf '%s\n' "$2"; }; WINDIR="$work/windows" windows_icacls 'C:\\ProgramData\\ashiato-updater' /T)"
  assert_updater_acl_text "$acl_good"
  bad_acl=$'C:\\ProgramData\\ashiato-updater NT SERVICE\\ashiato-updater:(I)(OI)(CI)(M)'
  expect_fail assert_updater_acl_text "$bad_acl"
  bad_acl=$'C:\\ProgramData\\ashiato-updater NT SERVICE\\ashiato-server:(OI)(CI)(RX)'
  expect_fail assert_updater_acl_text "$bad_acl"
  bad_acl=$'C:\\ProgramData\\ashiato-updater NT SERVICE\\ashiato-updater:(OI)(CI)(M)\nC:\\ProgramData\\ashiato-updater NT SERVICE\\ashiato-server:(OI)(CI)(M)'
  expect_fail assert_updater_acl_text "$bad_acl"
  assert_state_acl_text $'C:\\ProgramData\\ashiato NT SERVICE\\ashiato-server:(OI)(CI)(M)'
  : >"$work/acl-calls"
  windows_icacls_once() { echo x >>"$work/acl-calls"; echo 'NT SERVICE\ashiato-server:(OI)(CI)(RX)'; [[ "$(wc -l <"$work/acl-calls")" -ge 2 ]]; }
  [[ "$(windows_icacls() { windows_icacls_once; }; STATE_ACL_RETRY_SLEEP=0 read_state_acl)" == *ashiato-server* ]] || die '1 回の失敗の後に読み直していない'
  [[ -z "$(windows_icacls() { echo 'NT SERVICE\ashiato-server:(R)'; return 5; }; STATE_ACL_RETRY_SLEEP=0 read_state_acl)" ]] || die '3 回とも失敗したのに中身を出した'
  expect_fail assert_state_acl_text ''
  expect_fail assert_state_acl_text $'C:\\ProgramData\\ashiato BUILTIN\\Administrators:(F)'
  expect_fail assert_state_acl_text $'C:\\ProgramData\\ashiato NT SERVICE\\ashiato-server:(OI)(CI)(M)\nC:\\ProgramData\\ashiato NT SERVICE\\ashiato-updater:(R)'
  printf '{"enabled": false, "since": "2027-01-01T00:00:00Z"}\n' >"$work/check.json"
  assert_disabled_setting "$work/check.json"
  printf '{"enabled": true}\n' >"$work/check.json"
  expect_fail assert_disabled_setting "$work/check.json"
  printf '更新の確認: 有効\nresult=ok sc.exe start ashiato-updater\n' >"$work/trace.good"
  assert_trace_start_after_notice "$work/trace.good"
  printf 'result=ok sc.exe start ashiato-updater\n更新の確認: 有効\n' >"$work/trace.bad"
  expect_fail assert_trace_start_after_notice "$work/trace.bad"
  mkdir -p "$work/repair-fixture/settings"
  printf 'server secret\n' >"$work/repair-fixture/settings/server.json"
  printf 'owner secret\n' >"$work/repair-fixture/settings/owner.json"
  printf '{"enabled":false}\n' >"$work/repair-fixture/check.json"
  prepare_repair_fixture "$work/repair-fixture/settings/server.json" "$work/server.json.away"
  [[ ! -e "$work/repair-fixture/settings/server.json" && -f "$work/server.json.away" ]] || die 'repair のためにサーバ設定を退けられない'
  [[ -f "$work/repair-fixture/settings/owner.json" && -f "$work/repair-fixture/check.json" ]] || die 'repair fixture が所有者または更新係の設定に触れた'
  # にせの時計は、いつ走らせても、いま記録した確かめから 24 時間以上たった時刻になる
  local checked_at; checked_at="$(date +%s)"
  (( $(date -d "$(test_clock_after_days 1)" +%s) - checked_at >= 86400 )) || die 'にせの時計の 1 日後が、24 時間たっていない'
  (( $(date -d "$(test_clock_after_days 2)" +%s) - checked_at >= 172800 )) || die 'にせの時計の 2 日後が、48 時間たっていない'
  ! grep -Eq "write_test_clock +['\"]?[0-9]{4}-" "$0" || die 'にせの時計に日付を直に書いている'
  printf 2 >"$work/requests"
  ( SECONDS=0; wait_updater_request "$work/requests" 2; (( SECONDS < 5 )) ) || die "問い合わせの回数を読めない"
  password_lines="$(repair_password 'package-windows-release/ashiato-server-test.zip')"
  [[ "$(wc -l <<<"$password_lines")" == 2 ]] || die 'repair に渡す合言葉と確認入力が揃わない'
  [[ "$(sed -n '1p' <<<"$password_lines")" == "$(sed -n '2p' <<<"$password_lines")" ]] || die 'repair の合言葉と確認入力が一致しない'
  body="$(awk '/^check_zip\(\)/,/^self_test\(\)/' "$0")"
  grep -Fq 'repair_password' <<<"$body" || die 'repair に合言葉を渡す経路が無い'
  while IFS= read -r name; do count="$(grep -Fxc -- "  echo '== Scenario: $name'" <<<"$body" || true)"; [[ $count == 1 ]] || die "Scenario の印が不正: $name"; done < <(list_scenarios)
  ! awk '/^self_test\(\)/{on=1} on' "$0" | grep -v 'grep -Eq' | grep -E '^[[:space:]]*echo .== Scenario:' >/dev/null || die 'self-test に Scenario の印がある'
  # Scenario: 判定が NG になると、NG の行に続けて判定が見た命令の出力が出る
  # 偽の sc.exe（windows_sc が System32 の場所で呼ぶ）で assert_service を外す。この部分殻は観測の入力を渡さない
  # （サービスの観測は走らない）ので、NG の行より後に出る qc の出力は、判定が die_seen に渡した値
  err="$work/assert.err"; count=0
  if ( SC_MODE=disabled; assert_service ashiato-updater ) >/dev/null 2>"$err"; then count=1; fi
  [[ "$count" == 0 ]] || die '自動で起きない assert_service が通った'
  [[ "$(head -n 1 "$err")" == 'NG: ashiato-updater が自動で起きない' ]] || die "NG の行が 1 行目に無い: $(head -n 1 "$err")"
  awk 'seen { if ($0 ~ /START_TYPE +: 4/) found = 1 } /^NG: / { seen = 1 } END { exit !found }' "$err" || die 'NG の行より後に判定が見た sc qc の出力が無い'

  # 実地の確かめは観測の入力を渡してから始まり（ng_inputs）、渡す設定は 2 つ（server.json と owner.json）
  grep -Eq '^[[:space:]]+ng_inputs "\$WORK"$' <<<"$body" || die 'check_zip が観測の入力を渡さない'
  ( STATE='S T'; ng_inputs W
    [[ "$NG_STATE_DIR" == 'S T' && "$NG_HEALTHZ_URL" == http://127.0.0.1:18700/healthz && "$NG_OBSERVED_DIR" == W &&
      "$NG_SETTINGS_FILES" == $'S T/settings/server.json\nS T/settings/owner.json' ]] ) || die 'ng_inputs が観測の入力を渡さない'

  # Scenario: 観測に秘密の値が出ない
  # 実地の確かめと同じ観測の入力（ng_inputs）を自己試験の置き場へ向け、設定の秘密と 2 つの画面の合言葉を、偽の sc.exe の出力と
  # 判定が渡す値に混ぜて落とす
  local ngs="$work/ng-state" ngo="$work/ng-obs" ngbin="$work/ng-bin" v
  mkdir -p "$ngs/settings" "$ngo" "$ngbin"
  # 偽の合言葉は変数から差し込む（URL に字面で書くと tools/check-db-secret.sh が落とす）
  local uc_pw_app='uc-app-pw-1' uc_pw_owner='uc-owner-pw-1'
  printf '{"API_TOKEN":"uc-api-1","WEB_SESSION_KEY":"uc-session-1","WEB_PASSWORD_VERIFIER":"uc-verifier-1","DATABASE_URL":"%s"}\n' \
    "postgres://a:${uc_pw_app}@127.0.0.1:1/x" >"$ngs/settings/server.json"
  printf '{"DATABASE_OWNER_URL":"%s"}\n' "postgres://o:${uc_pw_owner}@127.0.0.1:1/x" >"$ngs/settings/owner.json"
  printf '#!/usr/bin/env bash\necho "out uc-api-1 uc-verifier-1 uc-app-pw-1 %s"\n' "$RELEASE_PASSWORD" >"$ngbin/sc.exe"
  printf '#!/usr/bin/env bash\necho "healthz HTTP 000"\n' >"$ngbin/curl"
  chmod +x "$ngbin/sc.exe" "$ngbin/curl"
  err="$work/secret.err"; count=0
  if ( STATE="$ngs"; ng_inputs "$ngo"; PATH="$ngbin:$PATH"
    sc.exe query "arg-$TEST_PASSWORD" >/dev/null
    die_seen '秘密を含む判定' "got $TEST_PASSWORD uc-session-1 uc-owner-pw-1" ) >/dev/null 2>"$err"; then count=1; fi
  [[ "$count" == 0 && "$(head -n 1 "$err")" == 'NG: 秘密を含む判定' ]] || die '秘密の試験が NG で終わらない'
  for v in uc-api-1 uc-session-1 uc-verifier-1 uc-app-pw-1 uc-owner-pw-1 "$TEST_PASSWORD" "$RELEASE_PASSWORD"; do
    ! grep -Fq -- "$v" "$err" "$ngo/observed.log" || die "観測に秘密の値が出る（値は出さない）"
  done
  grep -q 'API_TOKEN' "$err" && grep -q 'DATABASE_OWNER_URL' "$err" || die '観測に 2 つの設定のキーの名前が出ない'
  grep -q '^\[命令\] sc.exe query arg-\*\*\*' "$err" || die '観測に命令の記録が出ない'

  # 台本が字面で持つ合言葉（update-check-*-0123…）は全部、伏せる値にある（伏せる値の列挙の書き忘れを落とす）
  local sv
  sv="$(STATE="$work/none"; ng_secret_values)"
  while IFS= read -r v; do
    grep -Fxq -- "$v" <<<"$sv" || die "伏せる値に無い字面の合言葉がある（$(grep -nF -- "$v" "$0" | awk -v n=1 'NR<=n' | cut -d: -f1) 行目）"
  done < <(grep -oE '(install|update)-check-[a-z-]+-0123[0-9]*' "$0" | sort -u)

  # Scenario: 2 つの台本は検査を通る
  "$root/tools/release/check-ng-observations.sh" "$0" || die 'update-check-install.sh が観測の検査を通らない'
  "$root/tools/release/check-ng-observations.sh" --self-test >/dev/null || die 'check-ng-observations.sh の自己試験が通らない'
  rm -rf "$work"; trap - EXIT
  echo 'OK: update-check-install の self-test'
}

case "${1:-}" in
  --self-test) [[ $# == 1 ]] || usage; self_test ;;
  --list) [[ $# == 1 ]] || usage; list_scenarios ;;
  --block-outbound) [[ $# == 1 ]] || usage; block_outbound ;;
  '') usage ;;
  *) [[ $# == 1 ]] || usage; check_zip "$1" ;;
esac
