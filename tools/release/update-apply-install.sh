#!/usr/bin/env bash
set -Eeuo pipefail
shopt -s extglob
# die を通らずに set -e で止まったときも、どの行の何で止まったかを出す（2026-11-17 の CI は Scenario 13 の後に何も出さずに止まった）
# set +e で落ちてよい所（落ちる更新を確かめる段）は出さない
trap 'rc_err=$?; [[ $- != *e* ]] || echo "NG: 予期しない失敗（行 $LINENO・rc=$rc_err）: $BASH_COMMAND" >&2' ERR

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
. "$root/tools/release/test-label-env.sh"
. "$root/tools/release/least-privilege-check.sh"
# 走っている Scenario の置き場（落ちたときに出力と観測の末尾を出す。$work は終わりに消える）
current_scenario_work=''
die() {
  local file
  echo "NG: $*" >&2
  if [[ -n "$current_scenario_work" ]]; then
    # ディスクが尽きて落ちた回（os error 112）に、どこが埋まっていたかを次の CI で見る
    echo "== 空き（$current_scenario_work と C:）:" >&2
    df -h "$current_scenario_work" /c 2>&1 | tr -d '\r' >&2 || true
    for file in install.out prior.out retry.out trace; do
      [[ -s "$current_scenario_work/$file" ]] || continue
      echo "== $file の末尾（$current_scenario_work）:" >&2
      tail -n 40 "$current_scenario_work/$file" | tr -d '\r' >&2
    done
  fi
  exit 1
}
usage() { echo "使い方: $0 <正式旧> <正式新> [<開発旧> <開発新> [<互換旧> <互換新>]] | --self-test | --list" >&2; exit 2; }

# Scenario: 新しい版のインストーラで走らせると、移行を当てて新しい版のサーバが起きる
# Scenario: 更新の移行の間、サーバは待ち受けない
# Scenario: 更新しても、秘密と設定と画面の合言葉は変わらない
# Scenario: 同じ版で走らせ直すと、更新の手順に入らない
# Scenario: サーバのアカウントは、更新の途中の印を書けない
# Scenario: 開発版のインストーラは、正式版のインストールを更新しない
# Scenario: 更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる
# Scenario: 戻した後、更新の間に溜まった未送信が入る
# Scenario: 戻した後の「アプリと機能」の版とプログラムの置き場は前の版
# Scenario: 戻しは DB の管理者の役割を使わない
# Scenario: 戻した後、切っていない更新係は動いている
# Scenario: 書きかけの退避は戻さない
# Scenario: 正式版のインストーラは、開発版のインストールを更新しない
# Scenario: 待ち受けを開いた後に止まった更新は、走らせ直しても DB を戻さない
# Scenario: 待ち受けを開かずに戻すと、更新の履歴に当てた版の名前を持つ戻したの 1 行が足される
# Scenario: DB に新しい版の知らない版があると、戻さずに前の版のまま起きる
# Scenario: 系統が違う DB には、戻さずに前の版のまま起きる
# Scenario: 退避の前に落ちた回は、前の回の退避を戻さない
# Scenario: 新しい版のサーバが待ち受けを開かなければ、戻して前の版で起きる
# Scenario: 待ち受けを開いた後に新しい版が落ちても、DB は戻さない
# Scenario: 更新の途中で止まると、サービスは自分で起きない
# Scenario: 移行の後に止まった更新は、走らせ直すと戻してからやり直し、新しい版で起きる
# Scenario: 移行の後に止まった更新は、前の版のインストーラで走らせ直すと前の版で起きる
# Scenario: 戻しが落ちると、サーバを止めたまま、退避の場所とやり直しの口を示す
# Scenario: 戻しをやり直す口で、前の版で起きる
# Scenario: 印が無ければ、戻しの口は何も替えない
# Scenario: 移行が落ちて戻すと、窓に戻したことと版と理由が出る
# Scenario: 移行の前に止まると、窓に入らなかったことと種別が出る
# Scenario: 更新が通ると、更新の記録に通った行が足される
# Scenario: 更新が通ると、移行の前の退避は直前の 1 つだけになる
# Scenario: 戻した回は退避を消さない
# Scenario: 更新が通ると、前の回に残した落ちた DB を消す
# Scenario: 大きい版の違う PostgreSQL を持つ配布物では、何も替えずに止まる
# Scenario: サーバの切った更新の確認は、更新でも戻しでも切ったまま
# Scenario: 前の版が付けた更新係の読みは、版を上げる更新で消える
# Scenario: 前の版が付けた更新係の読みは、同じ版の走らせ直しで消える
scenario_names=(
  '新しい版のインストーラで走らせると、移行を当てて新しい版のサーバが起きる'
  '更新の移行の間、サーバは待ち受けない'
  '更新しても、秘密と設定と画面の合言葉は変わらない'
  '同じ版で走らせ直すと、更新の手順に入らない'
  'サーバのアカウントは、更新の途中の印を書けない'
  '開発版のインストーラは、正式版のインストールを更新しない'
  '更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる'
  '戻した後、更新の間に溜まった未送信が入る'
  '戻した後の「アプリと機能」の版とプログラムの置き場は前の版'
  '戻しは DB の管理者の役割を使わない'
  '戻した後、切っていない更新係は動いている'
  '書きかけの退避は戻さない'
  '正式版のインストーラは、開発版のインストールを更新しない'
  '待ち受けを開いた後に止まった更新は、走らせ直しても DB を戻さない'
  '待ち受けを開かずに戻すと、更新の履歴に当てた版の名前を持つ戻したの 1 行が足される'
  'DB に新しい版の知らない版があると、戻さずに前の版のまま起きる'
  '系統が違う DB には、戻さずに前の版のまま起きる'
  '退避の前に落ちた回は、前の回の退避を戻さない'
  '新しい版のサーバが待ち受けを開かなければ、戻して前の版で起きる'
  '待ち受けを開いた後に新しい版が落ちても、DB は戻さない'
  '更新の途中で止まると、サービスは自分で起きない'
  '移行の後に止まった更新は、走らせ直すと戻してからやり直し、新しい版で起きる'
  '移行の後に止まった更新は、前の版のインストーラで走らせ直すと前の版で起きる'
  '戻しが落ちると、サーバを止めたまま、退避の場所とやり直しの口を示す'
  '戻しをやり直す口で、前の版で起きる'
  '印が無ければ、戻しの口は何も替えない'
  '移行が落ちて戻すと、窓に戻したことと版と理由が出る'
  '移行の前に止まると、窓に入らなかったことと種別が出る'
  '更新が通ると、更新の記録に通った行が足される'
  '更新が通ると、移行の前の退避は直前の 1 つだけになる'
  '戻した回は退避を消さない'
  '更新が通ると、前の回に残した落ちた DB を消す'
  '大きい版の違う PostgreSQL を持つ配布物では、何も替えずに止まる'
  'サーバの切った更新の確認は、更新でも戻しでも切ったまま'
  '前の版が付けた更新係の読みは、版を上げる更新で消える'
  '前の版が付けた更新係の読みは、同じ版の走らせ直しで消える'
)

list_scenarios() { printf '%s\n' "${scenario_names[@]}"; }

assert_count() {
  local before="$1" after="$2" what="$3"
  [[ "$before" =~ ^[0-9]+$ && "$after" =~ ^[0-9]+$ ]] || die "$what の件数が数値でない"
  [[ "$before" == "$after" ]] || die "$what の件数が変わった: $before -> $after"
}

settings_fingerprint() {
  local settings='C:/ProgramData/ashiato/settings'
  [[ -d "$settings" ]] || { printf '%s\n' absent; return; }
  find "$settings" -maxdepth 1 -type f -print0 | sort -z | xargs -0 sha256sum | sha256sum | awk '{print $1}'
}

completed_backup_count() {
  local backups='C:/ProgramData/ashiato/backups/pre-migrate'
  [[ -d "$backups" ]] || { printf '0\n'; return; }
  # 更新は回ごとの置き場（pre-migrate\<回>\）に書く。根に直に置かれたものも数える
  find "$backups" -maxdepth 2 -type f -name '*.dump' | wc -l | tr -d ' '
}

# 書き込みに当たる権利（icacls の単純な権利と細かい権利）。括弧の中のどの位置にあっても拾う
# （`(RX,DE)` も。review/code.md R63・Task 6 F12）
write_rights='[(,](F|M|W|D|WD|AD|DE|DC|WDAC|WO|WA|WEA|GA|GW)[,)]'

assert_update_acl() {
  local acl="$1" line principal permissions admins=0 system=0 server_read=0 db_read=0
  while IFS= read -r line; do
    line="${line%$'\r'}"
    # 主体と権限は「:(」で分ける。icacls の 1 行目は「<場所> <主体>:(…)」で、場所の「C:」で切ると主体を取りこぼす（CH44 review R11）
    [[ "$line" == *:\(* ]] || continue
    principal="${line%%:(*}"; permissions="${line#"$principal":}"
    principal="${principal##+([[:space:]])}"; principal="${principal%%+([[:space:]])}"
    # 1 行目の頭の場所（ドライブから始まる空白の無い字面。バックスラッシュ 1 つでも 2 つでも）を外す
    if [[ "$principal" =~ ^[A-Za-z]:[\\/][^[:space:]]*[[:space:]]+(.+)$ ]]; then principal="${BASH_REMATCH[1]}"; fi
    if [[ "$principal" =~ (^|\\)Administrators$ ]]; then
      grep -Eq "$write_rights" <<<"$permissions" || die 'Administrators に書き権限が無い'
      admins=1
    elif [[ "$principal" =~ (^|\\)(SYSTEM|NT[[:space:]]+AUTHORITY\\SYSTEM)$ ]]; then
      grep -Eq "$write_rights" <<<"$permissions" || die 'SYSTEM に書き権限が無い'
      system=1
    elif [[ "$principal" =~ NT[[:space:]]+SERVICE\\ashiato-server ]]; then
      ! grep -Eq "$write_rights" <<<"$permissions" || die 'サーバのサービスに更新の印の書き権限がある'
      grep -Eq '\(R(X)?([,)]|$)' <<<"$permissions" || die 'サーバのサービスに更新の印の読み権限が無い'
      server_read=1
    elif [[ "$principal" =~ NT[[:space:]]+SERVICE\\ashiato-db ]]; then
      ! grep -Eq "$write_rights" <<<"$permissions" || die 'DB のサービスに更新の印の書き権限がある'
      grep -Eq '\(R(X)?([,)]|$)' <<<"$permissions" || die 'DB のサービスに更新の印の読み権限が無い'
      db_read=1
    elif grep -Eq "$write_rights" <<<"$permissions"; then
      die "Administrators と SYSTEM 以外に更新の印の書き権限がある: $principal"
    fi
  done <<<"$acl"
  # 足りない主体と、icacls が返した ACL そのものを添える（NG の 1 行だけでは何が欠けたか分からない。2026-11-17 の CI）
  (( admins && system && server_read && db_read )) || die "更新の印の ACL が必要な主体を満たさない（Administrators=$admins SYSTEM=$system server-read=$server_read db-read=$db_read）"$'\n'"== icacls の出力:"$'\n'"${acl:-（空）}"
}

assert_output_contains() {
  local output="$1" phrase="$2"
  grep -Fq -- "$phrase" <<<"$output" || die "出力に必要な文が無い: $phrase"
}

# インストーラが落ちたときに、終了コードと出力の末尾を添えて止まる（CI のログに理由を残す）。
die_install() {
  local rc="$1" output="$2" what="$3"
  {
    echo "== インストーラの終了コード: $rc"
    if [[ -s "$output" ]]; then
      echo "== インストーラの出力の末尾（$output）:"
      tail -n 60 "$output" | tr -d '\r'
    else
      echo "== インストーラの出力が無い（$output）"
    fi
    # 退避の置き場の ACL（書けずに落ちたときに、誰が何を持っていたかを次の CI で見る）
    local backups='C:/ProgramData/ashiato/backups/pre-migrate'
    if [[ -d "$backups" ]]; then
      echo "== 退避の置き場の ACL（$backups）:"
      MSYS2_ARG_CONV_EXCL='*' icacls.exe 'C:\ProgramData\ashiato\backups\pre-migrate' /T 2>&1 | tr -d '\r' | awk -v n=40 'NR<=n' || true
    fi
  } >&2
  die "$what"
}

append_install_output() {
  local output="$1" trace="$2"
  cat "$output" >>"$trace"
}

windows_sc() { MSYS2_ARG_CONV_EXCL='*' sc.exe "$@" 2>/dev/null | tr -d '\r'; }
windows_icacls() { MSYS2_ARG_CONV_EXCL='*' icacls.exe "$@" 2>/dev/null | tr -d '\r'; }
service_state_code() { windows_sc query "$1" | awk -F ':' '_done { next } toupper($1) ~ /STATE/ { split($2,a," "); print a[1]; _done = 1; next }'; }

# 各 Scenario の「前の版の初回インストール」の前に、PC を何も入っていない形へ戻す。
# 同じ job の前の段（install-check・update-check-install）と前の Scenario が新しい版（0.0.3）を残すと、
# 前の版（0.0.2）の初回インストールが「0.0.3 から 0.0.2 への更新」になって落ちる（2026-11-16 の CI で、
# 新しい版が残ったまま前の版を入れ、前の版への更新として落ちた）。正式版と開発版の両方を消す。
reset_wait_seconds=120
reset_machine() {
  local service until
  for service in ashiato-updater ashiato-server ashiato-db ashiato-updater-dev ashiato-server-dev ashiato-db-dev; do
    if windows_sc query "$service" >/dev/null 2>&1; then
      windows_sc stop "$service" >/dev/null 2>&1 || true
      until=$((SECONDS + reset_wait_seconds))
      while [[ "$(service_state_code "$service")" != 1 && "$SECONDS" -lt "$until" ]]; do sleep 1; done
      windows_sc delete "$service" >/dev/null 2>&1 || true
    fi
  done
  MSYS2_ARG_CONV_EXCL='*' taskkill.exe /F /IM ashiato-updater.exe >/dev/null 2>&1 || true
  MSYS2_ARG_CONV_EXCL='*' taskkill.exe /F /IM ashiato-server.exe >/dev/null 2>&1 || true
  MSYS2_ARG_CONV_EXCL='*' taskkill.exe /F /IM postgres.exe >/dev/null 2>&1 || true
  MSYS2_ARG_CONV_EXCL='*' reg.exe delete 'HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\ashiato' /f >/dev/null 2>&1 || true
  rm -rf 'C:/Program Files/ashiato' 'C:/Program Files/ashiato-dev' 'C:/ProgramData/ashiato-updater' 'C:/ProgramData/ashiato-updater-dev'
  local state
  for state in 'C:/ProgramData/ashiato' 'C:/ProgramData/ashiato-dev'; do
    [[ -e "$state" ]] || continue
    windows_icacls "${state//\//\\}" /setowner '*S-1-5-32-544' /T /C /L >/dev/null 2>&1 || true
    windows_icacls "${state//\//\\}" /grant '*S-1-5-32-544:(OI)(CI)F' /T /C /L >/dev/null 2>&1 || true
    rm -rf "$state"
  done
  [[ ! -e 'C:/Program Files/ashiato/ashiato-server.exe' && ! -e 'C:/ProgramData/ashiato/settings' ]] ||
    die '前の版の初回インストールの前に、前の段の入れたものを消せない'
}

# 「前の回」の残りを前提にする Scenario は、Scenario の中で 1 回、移行が落ちて戻す更新を先に通す
# （PC を毎回空にするので、前の Scenario の残りに頼らない）。
scenario_prior_failed_update() {
  case "$1" in
    '更新が通ると、移行の前の退避は直前の 1 つだけになる') return 0 ;;
    *) return 1 ;;
  esac
}

# 前の回に残った落ちた DB を、Scenario の中で表の所有者で作る。戻した回は前の版が待ち受けを開いたら
# 落ちた DB を消すので（Q10）、残るのは戻しが前の版の待ち受けの前に止まった回だけ。その形を直接置く。
scenario_leftover_failed_db() {
  case "$1" in
    '更新が通ると、前の回に残した落ちた DB を消す') printf '%s\n' 'CREATE DATABASE ashiato_failed_19700101000000' ;;
    *) : ;;
  esac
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

install_zip() {
  local archive="$1" destination="$2" output="$3" action="${4:-install}"; shift 4
  use_test_label_key_for "$archive" || die '試験の公開鍵を試験の zip に渡せない'
  extract_zip "$archive" "$destination"
  [[ -x "$destination/ashiato-setup.exe" || -f "$destination/ashiato-setup.exe" ]] || die 'zip にインストーラが無い'
  # 2 回目からは「入っている」PC へ入れるので、試験の zip の署名ファイルをインストーラの横に置く（review/code.md R19）
  place_test_label_signature "$archive" "$destination" || die '試験の署名ファイルをインストーラの横に置けない'
  printf '%s\n%s\n' 'st58-test-password-012345' 'st58-test-password-012345' |
    env "$@" "$destination/ashiato-setup.exe" "$action" >"$output" 2>&1
}

# インストーラの環境に置く差し込み（1 行に 1 つ）。`STOP_AT` は誤りを返して自動の戻しを通る。
# 「途中で止まった印が残る」形は `CRASH_AT`（戻さずにその場で終わる）、「段で待つ間を外から見る」形は `PAUSE_AT`
# で作る（review/code.md R36・R58）。移行の失敗 `MIGRATE_FAIL` はインストーラが起こす `migrate` に届く。
scenario_hook() {
  case "$1" in
    '更新の移行の間、サーバは待ち受けない') printf '%s\n' 'ASHIATO_SETUP_TEST_PAUSE_AT=migrating' ;;
    '更新の途中で止まると、サービスは自分で起きない') printf '%s\n' 'ASHIATO_SETUP_TEST_CRASH_AT=after-migrate' ;;
    '更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる'|\
    '戻した後、更新の間に溜まった未送信が入る'|\
    '戻した後の「アプリと機能」の版とプログラムの置き場は前の版'|\
    '戻した後、切っていない更新係は動いている'|\
    '移行が落ちて戻すと、窓に戻したことと版と理由が出る'|\
    '戻しは DB の管理者の役割を使わない'|\
    '戻した回は退避を消さない') printf '%s\n' 'ASHIATO_SERVER_TEST_MIGRATE_FAIL=sqlstate:40001' ;;
    '書きかけの退避は戻さない') printf '%s\n' 'ASHIATO_SERVER_TEST_MIGRATE_FAIL=during-backup' ;;
    '退避の前に落ちた回は、前の回の退避を戻さない') printf '%s\n' 'ASHIATO_SERVER_TEST_MIGRATE_FAIL=before-backup' ;;
    '戻しが落ちると、サーバを止めたまま、退避の場所とやり直しの口を示す')
      printf '%s\n' 'ASHIATO_SETUP_TEST_STOP_AT=restoring' 'ASHIATO_SERVER_TEST_MIGRATE_FAIL=sqlstate:40001' ;;
    '大きい版の違う PostgreSQL を持つ配布物では、何も替えずに止まる') printf '%s\n' 'ASHIATO_SETUP_TEST_PG_MAJOR=999' ;;
    *) : ;;
  esac
}

# サーバのサービスの環境に置く差し込み。サーバは SCM が起こすので、インストーラの環境は届かない。
# 値は版番号で、その版のサーバだけが従う（戻した前の版は従わない。review/code.md R58 (d)）。
scenario_service_env() {
  local name="$1" new_version="$2"
  case "$name" in
    '新しい版のサーバが待ち受けを開かなければ、戻して前の版で起きる'|\
    '待ち受けを開かずに戻すと、更新の履歴に当てた版の名前を持つ戻したの 1 行が足される')
      printf '%s\n' "ASHIATO_SERVER_TEST_NO_LISTEN=$new_version" ;;
    '待ち受けを開いた後に新しい版が落ちても、DB は戻さない') printf '%s\n' "ASHIATO_SERVER_TEST_EXIT_AFTER_LISTEN=$new_version" ;;
    *) : ;;
  esac
}

service_environment_key='HKLM\SYSTEM\CurrentControlSet\Services\ashiato-server'
set_service_env() {
  MSYS2_ARG_CONV_EXCL='*' reg.exe add "$service_environment_key" /v Environment /t REG_MULTI_SZ /d "$1" /f >/dev/null ||
    die "サーバのサービスの環境に差し込みを置けない: $1"
}
clear_service_env() {
  MSYS2_ARG_CONV_EXCL='*' reg.exe delete "$service_environment_key" /v Environment /f >/dev/null 2>&1 || true
}

# 前の版を入れた後・新しい版を走らせる前に、表の所有者の接続で DB の版の記録を細工する（F13）。
# 知らない版: この組み立ての知らない移行の行を足す。系統違い: 最初の行の版を開発版の系統にする（系統は最初の行の版で決まる）。
scenario_db_prep() {
  case "$1" in
    'DB に新しい版の知らない版があると、戻さずに前の版のまま起きる'|'移行の前に止まると、窓に入らなかったことと種別が出る')
      printf '%s\n' "INSERT INTO migration_ledger.applied (name, sha256, build_version, build_commit) VALUES ('999912312359_st58_from_the_future', 'abc', '9.9.9', 'st58')" ;;
    '系統が違う DB には、戻さずに前の版のまま起きる')
      printf '%s\n' "UPDATE migration_ledger.applied SET build_version = build_version || '-dev.20261115' WHERE build_version NOT LIKE '%-dev.%'" ;;
    *) : ;;
  esac
}

# 細工を戻す。DB は Scenario をまたいで同じものを使うので、残すと後の Scenario が全部 db_ahead になる。
scenario_db_cleanup() {
  case "$1" in
    'DB に新しい版の知らない版があると、戻さずに前の版のまま起きる'|'移行の前に止まると、窓に入らなかったことと種別が出る')
      printf '%s\n' "DELETE FROM migration_ledger.applied WHERE name = '999912312359_st58_from_the_future'" ;;
    '系統が違う DB には、戻さずに前の版のまま起きる')
      printf '%s\n' "UPDATE migration_ledger.applied SET build_version = replace(build_version, '-dev.20261115', '')" ;;
    *) : ;;
  esac
}

json_value() {
  local file="$1" key="$2" python_bin
  if command -v python >/dev/null 2>&1; then python_bin=python; else python_bin=python3; fi
  "$python_bin" -c 'import json,sys; print(json.load(open(sys.argv[1], encoding="utf-8")).get(sys.argv[2], ""))' "$file" "$key"
}

# owner.json の形（有無と鍵の名前）。値は出さない
owner_settings_shape() {
  local file='C:/ProgramData/ashiato/settings/owner.json' python_bin
  [[ -e "$file" ]] || { printf 'absent'; return 0; }
  if command -v python >/dev/null 2>&1; then python_bin=python; else python_bin=python3; fi
  "$python_bin" -c 'import json,sys; d=json.load(open(sys.argv[1], encoding="utf-8")); print("keys=" + ",".join(sorted(d)) if isinstance(d, dict) else "not-an-object", end="")' "$file" 2>&1 || true
}

owner_sql() {
  local url
  url="$(json_value 'C:/ProgramData/ashiato/settings/owner.json' DATABASE_OWNER_URL | tr -d '\r')"
  # 接続の値は秘密を含むので出さない。ファイルの有無と鍵の名前だけを添える
  [[ "$url" == postgres://* ]] || die "所有者の設定に表の所有者の接続が無い（owner.json: $(owner_settings_shape)）"
  PGPASSFILE=NUL MSYS2_ARG_CONV_EXCL='*' 'C:/Program Files/ashiato/pgsql/bin/psql.exe' -X -A -t -q -w -v ON_ERROR_STOP=1 -d "$url" -c "$1" | tr -d '\r'
}

# 前の版が付けた更新係の読み（更新の置き場への項目）を、前準備で付けてから走らせる場面（CH44 D3）
scenario_stale_updater_grant() {
  case "$1" in
    '前の版が付けた更新係の読みは、版を上げる更新で消える'|'前の版が付けた更新係の読みは、同じ版の走らせ直しで消える') return 0 ;;
    *) return 1 ;;
  esac
}
scenario_action() {
  case "$1" in
    '印が無ければ、戻しの口は何も替えない') printf '%s\n' rollback ;;
    *) printf '%s\n' install ;;
  esac
}

# 落ちた DB（`ashiato_failed_*`）の増え方。前の Scenario の戻しが残した分を数えないように、走らせる前との差で見る。
failed_db_delta() {
  local trace="$1" before after
  before="$(sed -n 's/^failed-databases-before=//p' "$trace" | tail -n 1)"
  after="$(sed -n 's/^failed-databases=//p' "$trace" | tail -n 1)"
  [[ "$before" =~ ^[0-9]+$ && "$after" =~ ^[0-9]+$ ]] || die '落ちた DB の件数を読めない'
  printf '%s\n' "$(( after - before ))"
}

assert_scenario_result() {
  local name="$1" output="$2" trace="$3" rc="$4" old_version="$5" new_version="$6"
  case "$name" in
    '新しい版のインストーラで走らせると、移行を当てて新しい版のサーバが起きる')
      (( rc == 0 )) || die '通常更新が失敗した'
      grep -Eq "healthz=200|/healthz.*200" "$trace" || die '更新後の healthz 200 が無い'
      grep -Fq "version=$new_version" "$trace" || die '更新後の版が新しい版でない'
      ! grep -Eq 'update/state\.json|stage=(started|migrating|listening)' "$trace" || die '更新の印が残っている'
      ;;
    '更新の移行の間、サーバは待ち受けない')
      # 見るのは移行の段で待っている間の状態（pause- の行）。待ちが解けた後は更新が通る。
      # pause- の行は trace の先の方にあり、die の末尾 40 行には入らない。落ちたら観測そのものを添える
      local observed
      observed="$(paused_observation "$trace")"
      grep -Fq 'pause-stage=migrating' "$trace" || die $'移行の段で待っている間に見ていない\n'"$observed"
      ! grep -Eq '^pause-healthz=200$' "$trace" || die $'移行の段で待っている間に healthz が答えた\n'"$observed"
      sed -n '/^pause-server-state:$/,/^pause-server-config:$/p' "$trace" | grep -E 'STATE[[:space:]]*:[[:space:]]*1[[:space:]]' >/dev/null || die $'移行の段で待っている間にサーバが実行中でないと確認できない\n'"$observed"
      grep -A8 '^pause-server-config:$' "$trace" | grep -E 'START_TYPE[[:space:]]*:[[:space:]]*4' >/dev/null || die $'移行の段で待っている間に開始の種類が無効でない\n'"$observed"
      ;;
    '更新しても、秘密と設定と画面の合言葉は変わらない')
      (( rc == 0 )) || die '秘密保持の更新が失敗した'
      local before after
      before="$(sed -n 's/^settings-before=//p' "$trace" | tail -n 1)"; after="$(sed -n 's/^settings-after=//p' "$trace" | tail -n 1)"
      [[ "$before" != absent && -n "$before" && "$before" == "$after" ]] || die '設定の指紋が更新前後で一致しない'
      ;;
    '同じ版で走らせ直すと、更新の手順に入らない')
      (( rc == 0 )) || die '同じ版の再実行が失敗した'
      # 移行は「ashiato-server.exe migrate」の行で見る。素の migrate は、同じ版でも毎回直す退避の置き場（backups\pre-migrate）の権限の行に当たる。
      # 前の版の退け先は観測の「previous=present」の行で見る。素の previous は、同じ権限を直す PowerShell の C#（IntPtr previous）に当たる
      # 当たった行は trace の先の方にあることが多く、die の末尾 40 行には入らない。落ちたら当たった行そのものを添える
      local entered
      entered="$(grep -nE 'ashiato-server\.exe"? migrate( |$)|service_stop.*ashiato-server|^previous=present$' "$trace" | awk -v n=5 'NR<=n' || true)"
      [[ -z "$entered" ]] || die $'同じ版なのに更新手順へ入った\n'"$entered"
      ;;
    'サーバのアカウントは、更新の途中の印を書けない')
      local update_acl
      # icacls の標準エラーも残す（windows_icacls は捨てる。空の出力で落ちたときに理由が見えない）
      update_acl="$(MSYS2_ARG_CONV_EXCL='*' icacls.exe 'C:\\ProgramData\\ashiato\\update' 2>&1 | tr -d '\r'; echo "icacls-rc=${PIPESTATUS[0]}")"
      assert_update_acl "$update_acl"
      ;;
    '前の版が付けた更新係の読みは、版を上げる更新で消える'|'前の版が付けた更新係の読みは、同じ版の走らせ直しで消える')
      (( rc == 0 )) || die '更新係の項目を消す走らせ方が失敗した'
      grep -Fq 'state-acl-before:' "$trace" || die '前準備で付けた項目の観測が無い'
      local stale_after
      stale_after="$(sed -n '/^state-acl-after:$/,/^state-acl-after-end$/p' "$trace")"
      [[ -n "$stale_after" ]] || die '走らせた後の権限の観測が無い'
      grep -Fxq 'state-acl-after-rc=0' "$trace" || die "走らせた後の権限を読めない（icacls が失敗した。$(grep -F 'state-acl-after-rc=' "$trace" || echo 'rc の記録が無い')）"
      grep -Fxq 'state-acl-after-update=present' "$trace" || die '走らせた後の権限の観測に更新の置き場が入っていない'
      ! grep -Fi 'NT SERVICE\ashiato-updater' <<<"$stale_after" >/dev/null || die $'状態の置き場に更新係の項目が残っている\n'"$stale_after"
      # 標準エラーと rc も残す（落ちたときに理由が見えるように。CH44 review R9）
      local update_acl_after
      update_acl_after="$(MSYS2_ARG_CONV_EXCL='*' icacls.exe 'C:\ProgramData\ashiato\update' 2>&1 | tr -d '\r'; echo "icacls-rc=${PIPESTATUS[0]}")"
      assert_update_acl "$update_acl_after"
      ;;
    '開発版のインストーラは、正式版のインストールを更新しない')
      (( rc == 0 )) || die '別チャンネルのインストーラが失敗した'
      grep -Fq "installed-version=$old_version" "$trace" || die '開発版のインストーラが正式版の版を替えた'
      ;;
    '正式版のインストーラは、開発版のインストールを更新しない')
      (( rc == 0 )) || die '別チャンネルのインストーラが失敗した'
      grep -Fq "installed-version-dev=$old_version" "$trace" || die '正式版のインストーラが開発版の版を替えた'
      ;;
    '更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる'|'新しい版のサーバが待ち受けを開かなければ、戻して前の版で起きる')
      (( rc != 0 )) || die '戻しを伴う失敗が成功扱いになった'
      grep -Fq "installed-version=$old_version" "$trace" || die '戻し後の版が旧版でない'
      grep -Fq 'update-stage=absent' "$trace" || die '戻し後に更新の印が残っている'
      grep -Eq '^healthz=200$' "$trace" || die '戻した前の版が答えない'
      # Q10（FR-119）: 前の版が待ち受けを開いたら、落ちた DB を直ちに消す
      [[ "$(failed_db_delta "$trace")" == 0 ]] || die '前の版が待ち受けを開いた後も落ちた DB が残っている'
      ;;
    '戻した後、更新の間に溜まった未送信が入る')
      grep -Fq 'update-stage=absent' "$trace" || die '戻しの完了を確認できない'
      grep -Eq '^history-after=[1-9][0-9]*$' "$trace" || die '戻し後の履歴を読めない' ;;
    '戻した後の「アプリと機能」の版とプログラムの置き場は前の版')
      (( rc != 0 )) || die '移行の失敗が成功扱いになった'
      grep -Fq "installed-version=$old_version" "$trace" || die '戻し後のプログラム版を確認できない' ;;
    '戻しは DB の管理者の役割を使わない')
      grep -Eq '^role=ashiato_owner result=(ok|pending) .*update-history record-rollback' "$trace" || die '戻しの record-rollback が表の所有者の接続を使っていない'
      ;;
    '戻した後、切っていない更新係は動いている')
      (( rc != 0 )) || die '移行の失敗が成功扱いになった'
      grep -A4 '^updater-service:$' "$trace" | grep -E 'STATE[[:space:]]*:[[:space:]]*4' >/dev/null || die '戻し後の更新係が実行中でない'
      grep -A8 '^updater-config:$' "$trace" | grep -E 'START_TYPE[[:space:]]*:[[:space:]]*2' >/dev/null || die '戻し後の更新係の開始の種類が自動でない' ;;
    '書きかけの退避は戻さない') (( rc != 0 )) && [[ "$(failed_db_delta "$trace")" == 0 ]] || die '書きかけ退避を戻した' ;;
    '戻した回は退避を消さない')
      (( rc != 0 )) || die '戻した回が成功扱いになった'
      grep -Fq 'update-stage=absent' "$trace" || die '戻しの完了を確認できない'
      grep -Eq '^backups-after=[1-9][0-9]*$' "$trace" || die '戻した回の退避を残した確認が無い'
      ;;
    '更新が通ると、移行の前の退避は直前の 1 つだけになる')
      (( rc == 0 )) || die '更新が成功しなかった'
      grep -Fq 'prior-failed-update=ok' "$trace" || die '前の回の退避を残す落ちた更新を先に通していない'
      grep -Eq '^backups-before=[1-9][0-9]*$' "$trace" || die '更新の前に前の回の退避が無い（「1 つだけになる」を確かめられない）'
      grep -Fq 'backups-after=1' "$trace" || die '直前の退避 1 つの確認が無い'
      ;;
    '更新が通ると、前の回に残した落ちた DB を消す')
      (( rc == 0 )) || die '更新が成功しなかった'
      grep -Fq 'leftover-failed-db=ok' "$trace" || die '前の回の落ちた DB を先に置いていない'
      grep -Eq '^failed-databases-before=[1-9][0-9]*$' "$trace" || die '更新の前に前の回の落ちた DB が無い（掃除を確かめられない）'
      grep -Fq 'failed-databases=0' "$trace" || die '前回の落ちた DB の掃除を確認できない'
      ;;
    '更新の途中で止まると、サービスは自分で起きない')
      (( rc != 0 )) || die '途中停止が成功扱いになった'
      grep -Fq 'update-stage=present' "$trace" || die '途中で止まった印が残っていない'
      grep -Fq 'sc-start-refused=1' "$trace" || die '止まった後の sc start が断られていない'
      grep -A8 '^server-config:$' "$trace" | grep -E 'START_TYPE[[:space:]]*:[[:space:]]*4' >/dev/null || die '途中停止後の開始の種類が無効でない'
      ;;
    '移行の後に止まった更新は、走らせ直すと戻してからやり直し、新しい版で起きる'|'移行の後に止まった更新は、前の版のインストーラで走らせ直すと前の版で起きる')
      (( rc == 0 )) || die '移行後停止の再実行が成功しなかった'
      grep -Fq 'after-migrate' "$trace" || die '移行後停止の差し込みを確認できない'
      if [[ "$name" == '移行の後に止まった更新は、走らせ直すと戻してからやり直し、新しい版で起きる' ]]; then
        grep -Fq "version=$new_version" "$trace" || die '再実行後の版が新しい版でない'
      else
        grep -Fq "version=$old_version" "$trace" || die '前の版での再実行後の版が旧版でない'
      fi
      ;;
    '待ち受けを開いた後に新しい版が落ちても、DB は戻さない')
      (( rc == 0 )) || die '待ち受けの後に落ちた回が失敗になった'
      grep -Fq "installed-version=$new_version" "$trace" || die '待ち受け後に新しい版を保っていない'
      [[ "$(failed_db_delta "$trace")" == 0 ]] || die '待ち受けの後に DB を戻した'
      ;;
    '待ち受けを開いた後に止まった更新は、走らせ直しても DB を戻さない')
      (( rc == 0 )) || die '待ち受けの後に止まった更新の走らせ直しが失敗した'
      grep -Fq 'after-listen' "$trace" || die '待ち受けの後に止める差し込みを確認できない'
      grep -Fq "installed-version=$new_version" "$trace" || die '走らせ直した後の版が新しい版でない'
      grep -Fq 'update-stage=absent' "$trace" || die '走らせ直した後に更新の印が残っている'
      grep -Fq 'failed-databases=0' "$trace" || die '待ち受けの後に止まった更新で DB を戻した'
      ;;
    '戻しが落ちると、サーバを止めたまま、退避の場所とやり直しの口を示す')
      (( rc != 0 )) || die '戻し失敗が成功扱いになった'
      grep -Fq 'ashiato-setup.exe rollback' "$output" || die '戻しのやり直しの口が出ていない'
      grep -Fq 'この回の退避:' "$output" || die 'この回の退避の場所が出ていない'
      ! grep -A3 '^server-state:$' "$trace" | grep -E 'STATE[[:space:]]*:[[:space:]]*4' >/dev/null || die '戻しが落ちた後にサーバが実行中'
      grep -A8 '^server-config:$' "$trace" | grep -E 'START_TYPE[[:space:]]*:[[:space:]]*4' >/dev/null || die '戻しが落ちた後の開始の種類が無効でない'
      ;;
    '戻しをやり直す口で、前の版で起きる')
      (( rc == 0 )) || die '戻しのやり直しが失敗した'
      grep -Fq "installed-version=$old_version" "$trace" || die 'やり直し後の版が旧版でない'
      grep -Fq 'update-stage=absent' "$trace" || die 'やり直し後に更新の印が残っている'
      ;;
    '印が無ければ、戻しの口は何も替えない')
      (( rc != 0 )) || die '印無しの戻しが成功扱いになった'
      grep -Fq '戻すものはありません' "$output" || die '印無しの戻し確認が無い'
      ;;
    '移行が落ちて戻すと、窓に戻したことと版と理由が出る') grep -Fq '戻しました' "$output" || die '戻しの理由の表示が無い' ;;
    '移行の前に止まると、窓に入らなかったことと種別が出る')
      grep -Fq '入りませんでした' "$output" || die '入らなかった理由の表示が無い'
      grep -Fq 'DB に新しい版の知らない版がある' "$output" || die 'db_ahead の短い説明が出ていない'
      grep -Eq '^outcome-last=.*"result":"not_applied".*"kind":"db_ahead"|^outcome-last=.*"kind":"db_ahead".*"result":"not_applied"' "$trace" ||
        die '更新の記録の最後の行が not_applied・db_ahead でない'
      ;;
    '待ち受けを開かずに戻すと、更新の履歴に当てた版の名前を持つ戻したの 1 行が足される')
      grep -Eq '^history-after=[1-9][0-9]*$' "$trace" || die '戻した履歴を読めない'
      ;;
    'DB に新しい版の知らない版があると、戻さずに前の版のまま起きる'|'系統が違う DB には、戻さずに前の版のまま起きる')
      grep -Fq 'db-prep=ok' "$trace" || die 'DB の版の記録の下準備をしていない'
      (( rc != 0 )) || die '未知の DB 版を成功扱いにした'
      [[ "$(failed_db_delta "$trace")" == 0 ]] || die '未知の DB 版を戻した'
      grep -Fq "installed-version=$old_version" "$trace" || die '未知の DB 版で旧版を起こした確認が無い'
      ;;
    '退避の前に落ちた回は、前の回の退避を戻さない') (( rc != 0 )) && [[ "$(failed_db_delta "$trace")" == 0 ]] || die '退避前の失敗で戻しを実行した' ;;
    '更新が通ると、更新の記録に通った行が足される') (( rc == 0 )) && grep -Eq '^history-after=[1-9][0-9]*$' "$trace" || die '更新の記録を読めない' ;;
    '大きい版の違う PostgreSQL を持つ配布物では、何も替えずに止まる') (( rc != 0 )) && grep -Eq 'PG_MAJOR|PostgreSQL|not_applied' "$trace" || die 'PostgreSQL 大版違いの停止を確認できない' ;;
    'サーバの切った更新の確認は、更新でも戻しでも切ったまま')
      grep -Fq 'update-check-enabled=false' "$trace" || die '更新確認の無効状態を確認できない'
      grep -A8 '^updater-config:$' "$trace" | grep -E 'START_TYPE[[:space:]]*:[[:space:]]*4' >/dev/null || die '切った更新係の開始の種類が無効でない' ;;
    *) die "Scenario の判定が未定義: $name" ;;
  esac
}

server_version_at() {
  local raw
  raw="$(MSYS2_ARG_CONV_EXCL='*' "$1" --version 2>/dev/null || true)"
  grep -oE '[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9.]+)?' <<<"$raw" | awk -v n=1 'NR<=n' || true
}

# 移行の段で待っている間に取った観測（pause-stage= から pause-server-config: の後の sc qc の出力まで）。
# 観測が無ければ、無いことを 1 行で示す。
paused_observation() {
  local block
  block="$(sed -n '/^pause-stage=/,/^pause-server-config:$/p' "$1" | tr -d '\r')"
  if [[ -z "$block" ]]; then
    echo '== 移行の段で待っている間の観測: trace に pause- の行が無い'
    return 0
  fi
  echo '== 移行の段で待っている間の観測:'
  printf '%s\n' "$block"
  grep -A12 '^pause-server-config:$' "$1" | tail -n +2 | tr -d '\r'
}

# 移行の段で待っているインストーラの外から、待ち受けとサービスの状態を見る（PAUSE_AT）。
observe_paused_update() {
  local trace="$1" i
  for (( i = 0; i < 240; i++ )); do
    [[ -e 'C:/ProgramData/ashiato/update/paused' ]] && break
    sleep 1
  done
  [[ -e 'C:/ProgramData/ashiato/update/paused' ]] || die '移行の段で待つ差し込みに届かない'
  {
    printf 'pause-stage=%s\n' "$(tr -d '\r\n' <'C:/ProgramData/ashiato/update/paused')"
    printf 'pause-healthz=%s\n' "$(curl.exe --silent --max-time 5 -o NUL -w '%{http_code}' http://127.0.0.1:18700/healthz 2>/dev/null || true)"
    printf 'pause-server-state:\n%s\n' "$(windows_sc query ashiato-server || true)"
    printf 'pause-server-config:\n%s\n' "$(windows_sc qc ashiato-server || true)"
  } >>"$trace"
  : >'C:/ProgramData/ashiato/update/resume'
}

# 走らせた後の状態の置き場の権限を観測し、trace の行を出す。
# 絞る前の出力を取り、icacls の rc と「読んだ範囲に更新の置き場が入っているか」を別に残す。
# 空の出力・icacls の失敗を「項目が無い」緑と区別する（CH44 review R2・R5）。/C は途中のファイルの失敗で止めない。
# /T の歩きの途中で DB などのファイルが消えると /C 付きでも rc≠0 になるので、rc≠0 のときだけ読み直す（CH44 review R6）。
# 読み直しても rc≠0 なら、その rc を残して判定（state-acl-after-rc=0）で落とす（偽の緑にはしない）
observe_state_acl_after() {
  local acl_after acl_after_rc attempt
  for attempt in 1 2 3; do
    acl_after_rc=0
    # 場所はバックスラッシュ 1 つで渡す。icacls は渡された字面を行の頭に出すので、下の判定の字面とそろえる（CH44 review R7）
    acl_after="$(windows_icacls 'C:\ProgramData\ashiato' /T /C)" || acl_after_rc=$?
    (( acl_after_rc == 0 )) && break
    (( attempt < 3 )) && sleep "${STATE_ACL_RETRY_SLEEP:-2}"
  done
  printf 'state-acl-after-attempts=%s\n' "$attempt"
  printf 'state-acl-after-rc=%s\n' "$acl_after_rc"
  if grep -Fqi 'C:\ProgramData\ashiato\update' <<<"$acl_after"; then
    echo 'state-acl-after-update=present'
  else
    echo 'state-acl-after-update=absent'
  fi
  printf 'state-acl-after:\n%s\nstate-acl-after-end\n' "$(grep -Fi 'NT SERVICE\ashiato-updater' <<<"$acl_after" || true)"
}

# 前の版の開いた形から始め、終わりに設定のフォルダが絞られているのを見る場面（更新が通る・落ちて戻す・
# 書く段の途中で、片付けを走らせずに止まる・止まった後に走らせ直す）
scenario_from_open_settings() {
  case "$1" in
    '更新しても、秘密と設定と画面の合言葉は変わらない' | \
      '更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる' | \
      '更新の途中で止まると、サービスは自分で起きない' | \
      '移行の後に止まった更新は、走らせ直すと戻してからやり直し、新しい版で起きる') return 0 ;;
    *) return 1 ;;
  esac
}

run_scenario() {
  local name="$1" old_zip="$2" new_zip="$3" root_work="$4" old_version="$5" new_version="$6" work output trace rc hook action final_zip final_destination retry_output retry_rc settings_before backups_before history_before failed_before service_env
  work="$root_work/${#name}-$RANDOM"; mkdir -p "$work/old" "$work/new"
  current_scenario_work="$work"
  output="$work/install.out"
  reset_machine
  clear_service_env
  rc=0; install_zip "$old_zip" "$work/old" "$output" install || rc=$?
  (( rc == 0 )) || die_install "$rc" "$output" "前の版の初回インストールに失敗: $name"
  trace="$work/trace"
  # issue #620: 本物の前の版の形（本人が設定を読める）から始める
  if scenario_from_open_settings "$name"; then lp_make_old_state; fi
  if scenario_prior_failed_update "$name"; then
    local prior_output="$work/prior.out" prior_rc=0
    mkdir -p "$work/prior"
    install_zip "$new_zip" "$work/prior" "$prior_output" install ASHIATO_SETUP_TEST_TRACE=1 ASHIATO_SERVER_TEST_MIGRATE_FAIL=sqlstate:40001 || prior_rc=$?
    (( prior_rc != 0 )) || die_install "$prior_rc" "$prior_output" "前の回の落ちる更新が成功した: $name"
    [[ ! -e 'C:/ProgramData/ashiato/update/state.json' ]] || die_install "$prior_rc" "$prior_output" "前の回の落ちる更新が戻しきれていない: $name"
    echo 'prior-failed-update=ok' >>"$trace"
  fi
  local leftover_sql
  leftover_sql="$(scenario_leftover_failed_db "$name")"
  if [[ -n "$leftover_sql" ]]; then
    owner_sql "$leftover_sql" || die "前の回の落ちた DB を置けない: $name"
    echo 'leftover-failed-db=ok' >>"$trace"
  fi
  if scenario_stale_updater_grant "$name"; then
    # 前の版が付けた項目を、試験の側で作る。付かなければ空振りの緑にせず落とす
    windows_icacls 'C:\ProgramData\ashiato\update' /grant 'NT SERVICE\ashiato-updater:(OI)(CI)(RX)' /L >/dev/null || true
    local stale_before
    stale_before="$(windows_icacls 'C:\ProgramData\ashiato' /T | grep -Fi 'NT SERVICE\ashiato-updater' || true)"
    [[ -n "$stale_before" ]] || die "前準備で項目を付けられない: $name"
    printf 'state-acl-before:\n%s\nstate-acl-before-end\n' "$stale_before" >>"$trace"
  fi
  settings_before="$(settings_fingerprint)"
  backups_before="$(completed_backup_count)"
  # owner_sql の die は $(...) の中で exit するので || printf unavailable に届かない。その理由（die の 1 行と出力の末尾）を捨てないよう stderr は塞がない
  # 開発版だけが入った機械には正式版の owner.json が無い（開発版の状態は C:/ProgramData/ashiato-dev）。この場面は版が替わらないことだけを見る
  if [[ "$name" == '正式版のインストーラは、開発版のインストールを更新しない' ]]; then
    history_before=dev-channel; failed_before=dev-channel
  else
    history_before="$(owner_sql 'SELECT count(*) FROM core.update_history' || printf unavailable)"
    failed_before="$(owner_sql "SELECT count(*) FROM pg_database WHERE datname LIKE 'ashiato_failed_%'" || printf unavailable)"
  fi
  printf 'failed-databases-before=%s\n' "$failed_before" >>"$trace"
  retry_output=''
  final_zip="$new_zip"
  final_destination="$work/new"
  hook=(); while IFS= read -r pair; do [[ -z "$pair" ]] || hook+=("$pair"); done < <(scenario_hook "$name")
  local prep_sql cleanup_sql
  prep_sql="$(scenario_db_prep "$name")"
  cleanup_sql="$(scenario_db_cleanup "$name")"
  if [[ -n "$prep_sql" ]]; then
    owner_sql "$prep_sql" || die "DB の版の記録の下準備に失敗: $name"
    echo 'db-prep=ok' >>"$trace"
  fi
  if [[ "$name" == 'サーバの切った更新の確認は、更新でも戻しでも切ったまま' ]]; then
    "$work/old/ashiato-setup.exe" update-check off >"$work/update-check-off.out" 2>&1 || die '更新確認を切れない'
  fi
  service_env="$(scenario_service_env "$name" "$new_version")"
  [[ -z "$service_env" ]] || set_service_env "$service_env"
  action="$(scenario_action "$name")"
  # 途中で止まる（戻さずに終わる）更新は、同じ PC の残った印を使って走らせ直す。
  local crash_stage=''
  case "$name" in
    '移行の後に止まった更新は、走らせ直すと戻してからやり直し、新しい版で起きる'|\
    '移行の後に止まった更新は、前の版のインストーラで走らせ直すと前の版で起きる') crash_stage=after-migrate ;;
    '待ち受けを開いた後に止まった更新は、走らせ直しても DB を戻さない') crash_stage=after-listen ;;
  esac
  if [[ -n "$crash_stage" ]]; then
    retry_output="$work/retry.out"
    set +e
    install_zip "$new_zip" "$work/new" "$retry_output" install ASHIATO_SETUP_TEST_TRACE=1 "ASHIATO_SETUP_TEST_CRASH_AT=$crash_stage"
    retry_rc=$?
    set -e
    (( retry_rc != 0 )) || die "途中で止まる初回の実行が成功した: $name"
    [[ -e 'C:/ProgramData/ashiato/update/state.json' ]] || die "途中で止まった印が残っていない: $name"
    # 電源断と同じく片付けが走らない止まり方でも、設定のフォルダに利用者の項目を残さない
    lp_assert_closed_when_stopped "途中で止まった直後: $name"
    [[ "$name" == '移行の後に止まった更新は、前の版のインストーラで走らせ直すと前の版で起きる' ]] && final_zip="$old_zip"
    final_destination="$work/retry"
    mkdir -p "$final_destination"
    hook=()
  elif [[ "$name" == '戻しをやり直す口で、前の版で起きる' ]]; then
    set +e
    install_zip "$new_zip" "$work/new" "$output" install ASHIATO_SETUP_TEST_TRACE=1 ASHIATO_SETUP_TEST_STOP_AT=restoring ASHIATO_SERVER_TEST_MIGRATE_FAIL=sqlstate:40001
    set -e
    [[ -e 'C:/ProgramData/ashiato/update/state.json' ]] || die '戻しが落ちた印が残っていない'
    final_destination="$work/new"
    action=rollback
    hook=()
  fi
  set +e
  if [[ "$name" == '更新の移行の間、サーバは待ち受けない' ]]; then
    install_zip "$final_zip" "$final_destination" "$output" "$action" ASHIATO_SETUP_TEST_TRACE=1 "${hook[@]}" &
    local installer_pid=$!
    observe_paused_update "$trace"
    wait "$installer_pid"
    rc=$?
  elif [[ "$action" == rollback && -x "$final_destination/ashiato-setup.exe" ]]; then
    # 口 `rollback` は展開済みのインストーラで走らせる（zip を同じ場所へ展開し直さない）
    env ASHIATO_SETUP_TEST_TRACE=1 "$final_destination/ashiato-setup.exe" rollback >"$output" 2>&1
    rc=$?
  else
    install_zip "$final_zip" "$final_destination" "$output" "$action" ASHIATO_SETUP_TEST_TRACE=1 "${hook[@]}"
    rc=$?
  fi
  set -e
  clear_service_env
  if [[ "$name" == '更新の途中で止まると、サービスは自分で起きない' ]]; then
    if MSYS2_ARG_CONV_EXCL='*' sc.exe start ashiato-server >/dev/null 2>&1; then
      echo 'sc-start-refused=0' >>"$trace"
    else
      echo 'sc-start-refused=1' >>"$trace"
    fi
  fi
  # 判定用の値は installer の exit code や固定文ではなく、更新後の Windows の実状態から採る。
  {
    local health version settings_after history_after failed_databases update_check_enabled
    health="$(curl.exe --silent --show-error --max-time 5 -o NUL -w '%{http_code}' http://127.0.0.1:18700/healthz 2>/dev/null || true)"
    printf 'healthz=%s\n' "$health"
    version="$(server_version_at 'C:/Program Files/ashiato/ashiato-server.exe')"
    [[ -n "$version" ]] || die 'ashiato-server --version の形式が不正'
    printf 'installed-version=%s\n' "$version"
    [[ ! -e 'C:/Program Files/ashiato-dev/ashiato-server.exe' ]] ||
      printf 'installed-version-dev=%s\n' "$(server_version_at 'C:/Program Files/ashiato-dev/ashiato-server.exe')"
    printf 'settings-before=%s\nsettings-after=%s\n' "$settings_before" "$(settings_fingerprint)"
    printf 'backups-before=%s\nbackups-after=%s\n' "$backups_before" "$(completed_backup_count)"
    if [[ "$history_before" == dev-channel ]]; then
      history_after=dev-channel; failed_databases=dev-channel
    else
      history_after="$(owner_sql 'SELECT count(*) FROM core.update_history' || printf unavailable)"
      failed_databases="$(owner_sql "SELECT count(*) FROM pg_database WHERE datname LIKE 'ashiato_failed_%'" || printf unavailable)"
    fi
    printf 'history-before=%s\nhistory-after=%s\n' "$history_before" "$history_after"
    printf 'failed-databases=%s\n' "$failed_databases"
    update_check_enabled="$(json_value 'C:/ProgramData/ashiato-updater/settings/check.json' enabled 2>/dev/null || printf unavailable)"
    printf 'update-check-enabled=%s\n' "${update_check_enabled,,}"
    [[ ! -e 'C:/ProgramData/ashiato/update/outcomes.jsonl' ]] ||
      printf 'outcome-last=%s\n' "$(tail -n 1 'C:/ProgramData/ashiato/update/outcomes.jsonl' | tr -d '\r')"
    printf 'server-state:\n%s\n' "$(windows_sc query ashiato-server || true)"
    printf 'server-config:\n%s\n' "$(windows_sc qc ashiato-server || true)"
    printf 'updater-service:\n%s\n' "$(windows_sc query ashiato-updater || true)"
    printf 'updater-config:\n%s\n' "$(windows_sc qc ashiato-updater || true)"
    windows_icacls 'C:\ProgramData\ashiato\update' || true
    if scenario_stale_updater_grant "$name"; then
      observe_state_acl_after
    fi
    if [[ -e 'C:/ProgramData/ashiato/update/state.json' ]]; then echo 'update-stage=present'; else echo 'update-stage=absent'; fi
    [[ -d 'C:/Program Files/ashiato/previous' ]] && echo 'previous=present'
  } >>"$trace"
  if [[ -n "$cleanup_sql" ]]; then
    owner_sql "$cleanup_sql" || die "DB の版の記録の細工を戻せない: $name"
  fi
  [[ -z "$retry_output" ]] || append_install_output "$retry_output" "$trace"
  append_install_output "$output" "$trace"
  assert_scenario_result "$name" "$output" "$trace" "$rc" "$old_version" "$new_version"
  # issue #620: 更新が通った後も、落ちて前の版へ戻した後も、設定のフォルダは絞られている
  case "$name" in
    '正式版のインストーラは、開発版のインストールを更新しない') ;;
    '更新の途中で止まると、サービスは自分で起きない') lp_assert_closed_when_stopped "$name" ;; # 走らせ直さずに終わる場面
    *) lp_assert_content_closed "$name" ;;
  esac
  if scenario_from_open_settings "$name"; then lp_assert_settings_closed "$name"; fi
  echo "== Scenario: $name"
  drop_scenario_extracts "$work"
}

# 通った Scenario の展開した配布物（old・new・prior・retry）を、job の終わりを待たずに消す。出力と観測（*.out・trace）は残す。
# 配布物は 1 つ約 180 MB に解け、1 Scenario で 2〜3 個、全部で 36 Scenario ある。終わりまで溜めると 13 GB を越え、
# ST31 が restic（約 33 MB）を配布物に足した後の束ねた木で、runner の C: が尽きた（run 50454087504。os error 112）
drop_scenario_extracts() {
  local dir
  for dir in old new prior retry; do
    rm -rf -- "${1:?}/$dir" 2>/dev/null || echo "記録: 展開した配布物を消せない: $1/$dir" >&2
  done
}

run_windows_check() {
  local old_zip="$1" new_zip="$2" dev_old_zip="${3:-$1}" dev_new_zip="${4:-$2}"
  local compat_old_zip="${5:-$1}" compat_new_zip="${6:-$2}" work old new output
  [[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]] || die '実地の確かめは Windows（Git Bash）でだけ走る'
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-update-apply.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  local i
  for i in "${!scenario_names[@]}"; do
    local name="${scenario_names[$i]}" scenario_old="$old_zip" scenario_new="$new_zip" old_version=0.0.2 new_version=0.0.3
    if [[ "$name" == '同じ版で走らせ直すと、更新の手順に入らない' || "$name" == '前の版が付けた更新係の読みは、同じ版の走らせ直しで消える' ]]; then
      scenario_new="$old_zip"; new_version="$old_version"
    elif [[ "$name" == '開発版のインストーラは、正式版のインストールを更新しない' ]]; then
      scenario_new="$dev_new_zip"; new_version=0.0.3-dev.20261116
    elif [[ "$name" == '正式版のインストーラは、開発版のインストールを更新しない' ]]; then
      scenario_old="$dev_old_zip"; old_version=0.0.2-dev.20261115
    elif [[ "$name" == *'知らない版'* || "$name" == *'系統が違う DB'* || "$name" == '移行の前に止まると、窓に入らなかったことと種別が出る' ]]; then
      scenario_old="$compat_old_zip"; scenario_new="$compat_new_zip"; old_version=0.0.4; new_version=0.0.5
    fi
    run_scenario "$name" "$scenario_old" "$scenario_new" "$work" "$old_version" "$new_version"
  done
  local qc acl
  qc="$(windows_sc qc ashiato-server)"
  grep -Eq 'START_TYPE[[:space:]]*:[[:space:]]*2' <<<"$qc" || die '更新後のサーバが自動起動でない'
  acl="$(windows_icacls 'C:\ProgramData\ashiato\update')"
  assert_update_acl "$acl"
}

self_test() {
  local work fake_path output calls evidence_trace evidence_output
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-update-apply-self.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  fake_path="$work/bin"; mkdir -p "$fake_path"
  calls="$work/calls"
  cat >"$fake_path/sc.exe" <<'EOF'
#!/usr/bin/env bash
printf 'sc %s\n' "$*" >> "${ST58_CALLS:?}"
printf 'START_TYPE : 2\nSTATE : 4 RUNNING\n'
EOF
  cat >"$fake_path/icacls.exe" <<'EOF'
#!/usr/bin/env bash
printf 'icacls %s\n' "$*" >> "${ST58_CALLS:?}"
printf 'Administrators:(OI)(CI)(F)\nNT AUTHORITY\\SYSTEM:(OI)(CI)(F)\nNT SERVICE\\ashiato-server:(OI)(CI)(RX)\nNT SERVICE\\ashiato-db:(OI)(CI)(R)\n'
EOF
  cat >"$fake_path/ashiato-setup.exe" <<'EOF'
#!/usr/bin/env bash
printf 'setup %s %s\n' "${ASHIATO_SETUP_TEST_STOP_AT:-none}" "$*" >> "${ST58_CALLS:?}"
if [[ -n "${ASHIATO_SERVER_TEST_MIGRATE_FAIL:-}" ]]; then
  printf '更新 0.0.3 は移行が落ちたので、0.0.2 に戻しました（202611152200_x・制約に反した）\n'
  exit 1
fi
if [[ -n "${ST58_FAKE_DB_AHEAD:-}" ]]; then
  printf '更新 0.0.3 は入りませんでした（DB に新しい版の知らない版がある）。0.0.2 のまま動いています\n'
  exit 1
fi
printf '更新が完了しました\n'
EOF
  cat >"$fake_path/ashiato-server.exe" <<'EOF'
#!/usr/bin/env bash
printf 'server %s\n' "$*" >> "${ST58_CALLS:?}"
printf 'healthz=200 version=0.0.3\n'
EOF
  cat >"$fake_path/psql" <<'EOF'
#!/usr/bin/env bash
printf 'psql %s\n' "$*" >> "${ST58_CALLS:?}"
printf 'count=7\n'
EOF
  chmod +x "$fake_path"/*
  export ST58_CALLS="$calls"
  output=$'count=7\nstatus=ok\n更新が完了しました'
  assert_count 7 7 'self-test の記録'
  assert_output_contains "$output" '更新が完了しました'
  assert_update_acl $'Administrators:(OI)(CI)(F)\nNT AUTHORITY\\SYSTEM:(OI)(CI)(F)\nNT SERVICE\\ashiato-server:(OI)(CI)(RX)\nNT SERVICE\\ashiato-db:(OI)(CI)(R)'
  # 本物の icacls の形: 1 行目の頭に場所が付く（バックスラッシュ 1 つと 2 つ）。4 項目のどれが先頭でも通る（CH44 review R11）
  local acl_path acl_first acl_rest acl_entries=('BUILTIN\Administrators:(OI)(CI)(F)' 'NT AUTHORITY\SYSTEM:(OI)(CI)(F)' 'NT SERVICE\ashiato-server:(OI)(CI)(RX)' 'NT SERVICE\ashiato-db:(OI)(CI)(RX)')
  for acl_path in 'C:\ProgramData\ashiato\update' 'C:\\ProgramData\\ashiato\\update'; do
    for acl_first in "${acl_entries[@]}"; do
      acl_rest=''
      local acl_entry
      for acl_entry in "${acl_entries[@]}"; do
        [[ "$acl_entry" == "$acl_first" ]] || acl_rest+="                              $acl_entry"$'\n'
      done
      ( assert_update_acl "$acl_path $acl_first"$'\n'"$acl_rest"$'\nSuccessfully processed 1 files; Failed processing 0 files\nicacls-rc=0' ) >/dev/null 2>&1 ||
        die "場所の付いた 1 行目の主体を取りこぼした: $acl_path $acl_first"
    done
  done
  # 場所の直後が「\」の付かない主体でも、場所を外して読む
  ( assert_update_acl $'C:\\ProgramData\\ashiato\\update Administrators:(OI)(CI)(F)\nSYSTEM:(OI)(CI)(F)\nNT SERVICE\\ashiato-server:(OI)(CI)(RX)\nNT SERVICE\\ashiato-db:(OI)(CI)(RX)' ) >/dev/null 2>&1 ||
    die '場所の直後の主体（Administrators）を場所ごと読んだ'
  expect_fail() { if ("$@") >/dev/null 2>&1; then die "壊れた入力で通った: $*"; fi; }
  expect_fail assert_count 7 8 'self-test の記録'
  expect_fail assert_output_contains 'status=ok' '更新が完了しました'
  expect_fail assert_update_acl $'C:\\ProgramData\\ashiato\\update Administrators:(OI)(CI)(F)\nNT SERVICE\\ashiato-server:(OI)(CI)(M)'
  # 主体が足りずに落ちたときは、どれが欠けたかと icacls の出力そのものが CI のログに出る
  local acl_fail_log
  acl_fail_log="$( (assert_update_acl $'Administrators:(OI)(CI)(F)\nst58-acl-marker:(OI)(CI)(R)') 2>&1 || true)"
  grep -Fq 'SYSTEM=0' <<<"$acl_fail_log" || die 'ACL の失敗に欠けた主体が出ない'
  grep -Fxq 'st58-acl-marker:(OI)(CI)(R)' <<<"$acl_fail_log" || die 'ACL の失敗に icacls の出力が出ない'
  acl_fail_log="$( (assert_update_acl '') 2>&1 || true)"
  grep -Fq '（空）' <<<"$acl_fail_log" || die 'ACL の失敗で空の出力が分からない'
  # インストーラが落ちたときは、終了コードと出力の末尾が CI のログに出る（NG の 1 行だけで終わらない）
  printf 'line-1\r\nst58-installer-reason: port 5432 in use\r\n' >"$work/die-install.out"
  local die_install_log
  die_install_log="$( (die_install 3 "$work/die-install.out" 'self-test の初回インストール') 2>&1 || true)"
  grep -Fq '終了コード: 3' <<<"$die_install_log" || die 'インストーラの失敗に終了コードが出ない'
  grep -Fxq 'st58-installer-reason: port 5432 in use' <<<"$die_install_log" || die 'インストーラの失敗に出力の末尾が出ない'
  grep -Fq 'NG: self-test の初回インストール' <<<"$die_install_log" || die 'インストーラの失敗に NG の行が出ない'
  ( die_install 3 "$work/die-install.out" x ) >/dev/null 2>&1 && die 'die_install が止まらない'
  PATH="$fake_path:$PATH" windows_sc ashiato-server qc | grep 'START_TYPE' >/dev/null || die '偽の sc.exe 経路を通っていない'
  PATH="$fake_path:$PATH" windows_icacls 'C:\ProgramData\ashiato\update' | grep Administrators >/dev/null || die '偽の icacls.exe 経路を通っていない'
  PATH="$fake_path:$PATH" ashiato-setup.exe install | grep '更新が完了' >/dev/null || die '偽の installer 経路を通っていない'
  PATH="$fake_path:$PATH" ashiato-server.exe healthz | grep 'healthz=200' >/dev/null || die '偽の server 経路を通っていない'
  PATH="$fake_path:$PATH" psql -c count | grep 'count=7' >/dev/null || die '偽の psql 経路を通っていない'
  grep -q '^sc ' "$calls" && grep -q '^icacls ' "$calls" && grep -q '^setup ' "$calls" && grep -q '^server ' "$calls" && grep -q '^psql ' "$calls" || die '偽のコマンドの記録が不足'
  local window_output="$work/window-install.out" window_trace="$work/window-trace"
  # 移行が落ちる窓: インストーラの環境の差し込みで起こす
  [[ "$(scenario_hook '移行が落ちて戻すと、窓に戻したことと版と理由が出る')" == 'ASHIATO_SERVER_TEST_MIGRATE_FAIL=sqlstate:40001' ]] ||
    die '移行が落ちる窓の Scenario に移行の失敗の差し込みが無い'
  set +e
  env ASHIATO_SERVER_TEST_MIGRATE_FAIL=sqlstate:40001 "$fake_path/ashiato-setup.exe" install >"$window_output"
  set -e
  assert_scenario_result '移行が落ちて戻すと、窓に戻したことと版と理由が出る' "$window_output" "$work/empty-trace" 1 0.0.2 0.0.3
  # 入らなかった窓: spec の GIVEN は「DB に知らない版」。差し込みではなく DB の細工で起こし、細工は後で戻す
  [[ -z "$(scenario_hook '移行の前に止まると、窓に入らなかったことと種別が出る')" ]] ||
    die '入らなかった窓の Scenario がインストーラの差し込みで止めている（spec は db_ahead）'
  grep -Fq '999912312359_st58_from_the_future' <<<"$(scenario_db_prep '移行の前に止まると、窓に入らなかったことと種別が出る')" ||
    die '入らなかった窓の Scenario が DB に知らない版を足していない'
  grep -Fq 'DELETE' <<<"$(scenario_db_cleanup '移行の前に止まると、窓に入らなかったことと種別が出る')" ||
    die '入らなかった窓の Scenario が細工を戻していない'
  set +e
  env ST58_FAKE_DB_AHEAD=1 "$fake_path/ashiato-setup.exe" install >"$window_output"
  set -e
  printf '%s\n' 'outcome-last={"at":"t","result":"not_applied","to_version":"0.0.3","from_version":"0.0.2","reason":{"kind":"db_ahead"}}' >"$window_trace"
  assert_scenario_result '移行の前に止まると、窓に入らなかったことと種別が出る' "$window_output" "$window_trace" 1 0.0.2 0.0.3
  printf '%s\n' 'outcome-last={"at":"t","result":"rolled_back","reason":{"kind":"aborted"}}' >"$window_trace"
  expect_fail assert_scenario_result '移行の前に止まると、窓に入らなかったことと種別が出る' "$window_output" "$window_trace" 1 0.0.2 0.0.3
  local wrong_window_output="$work/wrong-window-install.out"
  printf '%s\n' '更新 0.0.3 は移行が落ちたので、0.0.2 に戻しました（中断）' >"$wrong_window_output"
  expect_fail assert_scenario_result '移行の前に止まると、窓に入らなかったことと種別が出る' "$wrong_window_output" "$work/empty-trace" 1 0.0.2 0.0.3
  # サーバへの差し込みはサービスの環境で、新しい版だけに効く版番号を値にする（R58 (d)）
  [[ "$(scenario_service_env '新しい版のサーバが待ち受けを開かなければ、戻して前の版で起きる' 0.0.3)" == 'ASHIATO_SERVER_TEST_NO_LISTEN=0.0.3' ]] ||
    die '待ち受けを開かない差し込みがサービスの環境で新しい版に絞られていない'
  [[ -z "$(scenario_hook '新しい版のサーバが待ち受けを開かなければ、戻して前の版で起きる')" ]] ||
    die 'サーバへの差し込みをインストーラの環境に置いている'
  # 途中で止まる形は戻しを通らない差し込み、戻しの失敗は移行の失敗と組にする（R58 (a)(b)）
  [[ "$(scenario_hook '更新の途中で止まると、サービスは自分で起きない')" == 'ASHIATO_SETUP_TEST_CRASH_AT=after-migrate' ]] ||
    die '途中で止まる Scenario が戻しを通る差し込みを使っている'
  grep -Fq 'ASHIATO_SERVER_TEST_MIGRATE_FAIL=' <<<"$(scenario_hook '戻しが落ちると、サーバを止めたまま、退避の場所とやり直しの口を示す')" ||
    die '戻しが落ちる Scenario が移行を落としていない（戻しに届かない）'
  # 同じ版の再実行でも退避の置き場（pre-migrate）の権限は直す。その行を移行と取り違えない（CI run 43970737732）
  local same_trace="$work/same-trace"
  printf '%s\n' 'result=ok takeown /F C:\ProgramData\ashiato\backups\pre-migrate /A /R /D Y' 'result=ok icacls C:\ProgramData\ashiato\backups\pre-migrate /reset /L' >"$same_trace"
  assert_scenario_result '同じ版で走らせ直すと、更新の手順に入らない' "$window_output" "$same_trace" 0 0.0.3 0.0.3
  # 同じ権限を直す PowerShell の C# にある previous も、前の版の退け先と取り違えない（CI run 43979482400）
  printf '%s\n' '  [DllImport("advapi32.dll", SetLastError=true)] private static extern bool AdjustTokenPrivileges(IntPtr token, bool disableAll, ref TokenPrivileges state, uint length, IntPtr previous, IntPtr returnedLength);' >>"$same_trace"
  assert_scenario_result '同じ版で走らせ直すと、更新の手順に入らない' "$window_output" "$same_trace" 0 0.0.3 0.0.3
  local same_previous_trace="$work/same-previous-trace"
  cp "$same_trace" "$same_previous_trace"; echo 'previous=present' >>"$same_previous_trace"
  expect_fail assert_scenario_result '同じ版で走らせ直すと、更新の手順に入らない' "$window_output" "$same_previous_trace" 0 0.0.3 0.0.3
  local same_log
  same_log="$( (current_scenario_work=''; assert_scenario_result '同じ版で走らせ直すと、更新の手順に入らない' "$window_output" "$same_previous_trace" 0 0.0.3 0.0.3) 2>&1 || true)"
  grep -Eq '^[0-9]+:previous=present$' <<<"$same_log" || die '同じ版の判定の失敗に当たった行が出ない'
  printf '%s\n' 'result=ok C:\Program Files\ashiato\ashiato-server.exe migrate (env DATABASE_OWNER_URL,MIGRATE_BACKUP_DIR,PG_DUMP)' >>"$same_trace"
  expect_fail assert_scenario_result '同じ版で走らせ直すと、更新の手順に入らない' "$window_output" "$same_trace" 0 0.0.3 0.0.3
  local paused_trace="$work/paused-trace"
  printf '%s\n' 'pause-stage=migrating' 'pause-healthz=000' 'pause-server-state:' '' 'SERVICE_NAME: ashiato-server ' '        TYPE               : 10  WIN32_OWN_PROCESS  ' $'        STATE              : 1  STOPPED \r' 'pause-server-config:' 'START_TYPE         : 4   DISABLED' >"$paused_trace"
  assert_scenario_result '更新の移行の間、サーバは待ち受けない' "$window_output" "$paused_trace" 0 0.0.2 0.0.3
  sed -i 's/^pause-healthz=000$/pause-healthz=200/' "$paused_trace"
  expect_fail assert_scenario_result '更新の移行の間、サーバは待ち受けない' "$window_output" "$paused_trace" 0 0.0.2 0.0.3
  # 待っている間の状態の判定が落ちたときは、観測（sc query の出力）が CI のログに出る（NG の 1 行だけで終わらない）
  sed -i -e 's/^pause-healthz=200$/pause-healthz=000/' -e 's/^.*STATE .*$/STATE              : 4  RUNNING/' "$paused_trace"
  local paused_log
  paused_log="$( (current_scenario_work=''; assert_scenario_result '更新の移行の間、サーバは待ち受けない' "$window_output" "$paused_trace" 0 0.0.2 0.0.3) 2>&1 || true)"
  grep -Fq 'NG: 移行の段で待っている間にサーバが実行中でないと確認できない' <<<"$paused_log" || die '待っている間の状態の失敗に NG の行が出ない'
  grep -Fxq 'STATE              : 4  RUNNING' <<<"$paused_log" || die '待っている間の状態の失敗に観測が出ない'
  grep -Fxq 'START_TYPE         : 4   DISABLED' <<<"$paused_log" || die '待っている間の状態の失敗に開始の種類の観測が出ない'
  expect_fail assert_update_acl $'Administrators:(F)\nNT AUTHORITY\\SYSTEM:(F)\nNT SERVICE\\ashiato-server:(WD)\nNT SERVICE\\ashiato-db:(R)'
  local right
  for right in DE WDAC WO GW '(RX,DE)'; do
    [[ "$right" == '('* ]] || right="($right)"
    expect_fail assert_update_acl $'Administrators:(F)\nNT AUTHORITY\\SYSTEM:(F)\nNT SERVICE\\ashiato-server:(RX)\nNT SERVICE\\ashiato-db:(R)\nBUILTIN\\Users:'"$right"
  done
  evidence_trace="$work/evidence-trace"
  evidence_output="$work/install.out"
  printf '%s\n' "$output" >"$evidence_output"
  # Exercise the Scenario verdict function itself with both an observed-state
  # success and a deliberately corrupted observation.  This keeps the
  # self-test from merely testing helper functions while CI owns Windows.
  cat >"$evidence_trace" <<'EOF'
installed-version=0.0.2
healthz=200
update-stage=absent
failed-databases-before=0
failed-databases=0
settings-before=abc
settings-after=abc
backups-before=1
backups-after=1
history-before=1
history-after=2
role=ashiato_owner result=ok ashiato-server.exe update-history record-rollback
update-check-enabled=false
updater-service:
STATE : 4 RUNNING
updater-config:
START_TYPE : 4 DISABLED
EOF
  assert_scenario_result '書きかけの退避は戻さない' "$evidence_output" "$evidence_trace" 1 0.0.2 0.0.3 || die '書きかけ退避の判定が通らない'
  assert_scenario_result '更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる' "$evidence_output" "$evidence_trace" 1 0.0.2 0.0.3 ||
    die '戻した後に落ちた DB が無い判定が通らない'
  sed -i 's/^failed-databases=0$/failed-databases=1/' "$evidence_trace"
  expect_fail assert_scenario_result '更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる' "$evidence_output" "$evidence_trace" 1 0.0.2 0.0.3
  sed -i 's/^failed-databases=1$/failed-databases=0/' "$evidence_trace"
  assert_scenario_result '戻しは DB の管理者の役割を使わない' "$evidence_output" "$evidence_trace" 1 0.0.2 0.0.3 || die '戻し役割の判定が通らない'
  assert_scenario_result 'サーバの切った更新の確認は、更新でも戻しでも切ったまま' "$evidence_output" "$evidence_trace" 1 0.0.2 0.0.3 || die '更新確認の判定が通らない'
  [[ "$(scenario_hook '戻した回は退避を消さない')" == 'ASHIATO_SERVER_TEST_MIGRATE_FAIL=sqlstate:40001' ]] ||
    die '戻した回の退避を残す Scenario に移行失敗の差し込みが無い'
  local prep_name
  for prep_name in 'DB に新しい版の知らない版があると、戻さずに前の版のまま起きる' '系統が違う DB には、戻さずに前の版のまま起きる'; do
    [[ -n "$(scenario_db_prep "$prep_name")" ]] || die "DB の細工が要る Scenario に下準備が無い: $prep_name"
  done
  grep -Fq 'migration_ledger.applied' <<<"$(scenario_db_prep 'DB に新しい版の知らない版があると、戻さずに前の版のまま起きる')" ||
    die '知らない版の下準備が版の記録を触っていない'
  grep -Fq -- "-dev." <<<"$(scenario_db_prep '系統が違う DB には、戻さずに前の版のまま起きる')" ||
    die '系統違いの下準備が開発版の系統にしていない'
  [[ -z "$(scenario_db_prep '新しい版のインストーラで走らせると、移行を当てて新しい版のサーバが起きる')" ]] ||
    die '通常更新の Scenario が DB を細工している'
  [[ "$(scenario_action '印が無ければ、戻しの口は何も替えない')" == rollback ]] ||
    die '印無しの戻し Scenario が rollback 操作を使っていない'
  # 前の版の初回インストールの前に、正式版と開発版のサービスを止めて消し、登録を消す（前の段の残りの上に入れない）
  cat >"$fake_path/taskkill.exe" <<'EOF'
#!/usr/bin/env bash
printf 'taskkill %s\n' "$*" >> "${ST58_CALLS:?}"
EOF
  cat >"$fake_path/reg.exe" <<'EOF'
#!/usr/bin/env bash
printf 'reg %s\n' "$*" >> "${ST58_CALLS:?}"
EOF
  chmod +x "$fake_path/taskkill.exe" "$fake_path/reg.exe"
  : >"$calls"
  ( cd "$work" && PATH="$fake_path:$PATH" reset_wait_seconds=0 reset_machine ) || die 'PC を空に戻す手順が落ちた'
  local reset_service
  for reset_service in ashiato-updater ashiato-server ashiato-db ashiato-updater-dev ashiato-server-dev ashiato-db-dev; do
    grep -Fxq "sc delete $reset_service" "$calls" || die "PC を空に戻す手順がサービスを消さない: $reset_service"
  done
  grep -Fq 'reg delete HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\ashiato' "$calls" ||
    die 'PC を空に戻す手順が「アプリと機能」の登録を消さない'
  grep -Fq 'reset_machine' <<<"$(declare -f run_scenario)" || die '各 Scenario が前の版を入れる前に PC を空に戻していない'
  # 「前の回」の残りを前提にする Scenario は、Scenario の中で先に落ちる更新を通し、その残りがあることを判定で見る
  local prior_name prior_trace="$work/prior-trace"
  prior_name='更新が通ると、移行の前の退避は直前の 1 つだけになる'
  scenario_prior_failed_update "$prior_name" || die "前の回の残りが要る Scenario で先に落ちる更新を通さない: $prior_name"
  printf '%s\n' 'prior-failed-update=ok' 'backups-before=1' 'backups-after=1' >"$prior_trace"
  assert_scenario_result "$prior_name" "$evidence_output" "$prior_trace" 0 0.0.2 0.0.3
  sed -i '/^prior-failed-update=ok$/d' "$prior_trace"
  expect_fail assert_scenario_result "$prior_name" "$evidence_output" "$prior_trace" 0 0.0.2 0.0.3
  # 前の回の落ちた DB は、落ちる更新でなく Scenario の中で直接置く（戻した回は待ち受けの後に消すので残らない。Q10）
  prior_name='更新が通ると、前の回に残した落ちた DB を消す'
  ! scenario_prior_failed_update "$prior_name" || die '落ちた DB の掃除の Scenario が、落ちた DB を残さない落ちる更新に頼っている'
  grep -Fq 'CREATE DATABASE ashiato_failed_' <<<"$(scenario_leftover_failed_db "$prior_name")" ||
    die '落ちた DB の掃除の Scenario が、前の回の落ちた DB を置いていない'
  printf '%s\n' 'leftover-failed-db=ok' 'failed-databases-before=1' 'failed-databases=0' >"$prior_trace"
  assert_scenario_result "$prior_name" "$evidence_output" "$prior_trace" 0 0.0.2 0.0.3
  sed -i '/^leftover-failed-db=ok$/d' "$prior_trace"
  expect_fail assert_scenario_result "$prior_name" "$evidence_output" "$prior_trace" 0 0.0.2 0.0.3
  printf '%s\n' 'leftover-failed-db=ok' 'failed-databases-before=0' 'failed-databases=0' >"$prior_trace"
  expect_fail assert_scenario_result "$prior_name" "$evidence_output" "$prior_trace" 0 0.0.2 0.0.3
  printf '%s\n' 'leftover-failed-db=ok' 'failed-databases-before=1' 'failed-databases=1' >"$prior_trace"
  expect_fail assert_scenario_result "$prior_name" "$evidence_output" "$prior_trace" 0 0.0.2 0.0.3
  printf '%s\n' 'prior-failed-update=ok' 'backups-before=0' 'backups-after=1' >"$prior_trace"
  expect_fail assert_scenario_result '更新が通ると、移行の前の退避は直前の 1 つだけになる' "$evidence_output" "$prior_trace" 0 0.0.2 0.0.3
  ! scenario_prior_failed_update '新しい版のインストーラで走らせると、移行を当てて新しい版のサーバが起きる' ||
    die '通常更新の Scenario に先の落ちる更新を通している'
  # 更新係の項目が走らせた後にも残っていれば、また観測が無ければ落ちる（CH44 D3）
  local stale_name='前の版が付けた更新係の読みは、版を上げる更新で消える' stale_trace="$work/stale-trace"
  scenario_stale_updater_grant "$stale_name" || die '更新係の項目の前準備の場面が前準備を要さない'
  ! scenario_stale_updater_grant '同じ版で走らせ直すと、更新の手順に入らない' || die '関係の無い場面に更新係の項目を付けている'
  printf '%s\n' 'state-acl-before:' 'C:\x NT SERVICE\ashiato-updater:(OI)(CI)(RX)' 'state-acl-before-end' 'state-acl-after-rc=0' 'state-acl-after-update=present' 'state-acl-after:' 'C:\x NT SERVICE\ashiato-updater:(OI)(CI)(RX)' 'state-acl-after-end' >"$stale_trace"
  # 落ちた理由まで見る（続く更新の置き場の権限の確かめが Linux では空で落ちるので、落ちただけでは項目の判定を試せない）
  local stale_fail_log
  stale_fail_log="$( (assert_scenario_result "$stale_name" "$evidence_output" "$stale_trace" 0 0.0.2 0.0.3) 2>&1 || true)"
  grep -Fq '状態の置き場に更新係の項目が残っている' <<<"$stale_fail_log" || die '更新係の項目が残る trace が、残りの判定で落ちていない'
  : >"$stale_trace"
  expect_fail assert_scenario_result "$stale_name" "$evidence_output" "$stale_trace" 0 0.0.2 0.0.3
  # 走らせた後の観測が空でも、icacls が失敗した・更新の置き場を読んでいないなら、項目の判定より前に落ちる（CH44 review R2・R5）
  local stale_case stale_rc stale_update stale_why
  for stale_case in 'state-acl-after-rc=5|state-acl-after-update=present|走らせた後の権限を読めない' \
                    'state-acl-after-rc=0|state-acl-after-update=absent|更新の置き場が入っていない' \
                    '|state-acl-after-update=present|rc の記録が無い'; do
    IFS='|' read -r stale_rc stale_update stale_why <<<"$stale_case"
    printf '%s\n' 'state-acl-before:' 'C:\x NT SERVICE\ashiato-updater:(OI)(CI)(RX)' 'state-acl-before-end' ${stale_rc:+"$stale_rc"} "$stale_update" 'state-acl-after:' '' 'state-acl-after-end' >"$stale_trace"
    stale_fail_log="$( (assert_scenario_result "$stale_name" "$evidence_output" "$stale_trace" 0 0.0.2 0.0.3) 2>&1 || true)"
    grep -Fq "$stale_why" <<<"$stale_fail_log" || die "走らせた後の観測が読めていない trace が、その理由で落ちていない: $stale_why"
  done
  # 走らせた後の観測は、途中でファイルが消えて icacls が 1 回落ちても読み直して rc=0 を残す。ずっと落ちるなら最後の rc を残す（CH44 review R6）
  local observe_log observe_count="$work/observe-count"
  : >"$observe_count"
  observe_log="$(
    windows_icacls() {
      echo x >>"$observe_count"
      if [[ "$(wc -l <"$observe_count")" -eq 1 ]]; then return 5; fi
      # 本物の icacls と同じく、渡された場所の字面を行の頭に付ける（呼び出しと判定の字面が食い違えば absent で落ちる。CH44 review R7）
      printf '%s\n' "$1\\update NT SERVICE\\ashiato-server:(OI)(CI)(RX)" 'Successfully processed 3 files; Failed processing 0 files'
    }
    STATE_ACL_RETRY_SLEEP=0 observe_state_acl_after
  )"
  grep -Fxq 'state-acl-after-attempts=2' <<<"$observe_log" || die "観測が 1 回の失敗の後に読み直していない: $observe_log"
  grep -Fxq 'state-acl-after-rc=0' <<<"$observe_log" || die "読み直して通った観測の rc が 0 でない: $observe_log"
  grep -Fxq 'state-acl-after-update=present' <<<"$observe_log" || die "読み直した観測に更新の置き場が入っていない: $observe_log"
  observe_log="$(
    windows_icacls() { echo x >>"$observe_count"; return 5; }
    : >"$observe_count"
    STATE_ACL_RETRY_SLEEP=0 observe_state_acl_after
  )"
  grep -Fxq 'state-acl-after-attempts=3' <<<"$observe_log" || die "ずっと落ちる観測が 3 回で止まっていない: $observe_log"
  [[ "$(wc -l <"$observe_count")" -eq 3 ]] || die 'ずっと落ちる観測の icacls の呼び出しが 3 回でない'
  grep -Fxq 'state-acl-after-rc=5' <<<"$observe_log" || die "ずっと落ちる観測が最後の rc を残していない: $observe_log"
  printf '%s\n' 'state-acl-before:' 'C:\x NT SERVICE\ashiato-updater:(OI)(CI)(RX)' 'state-acl-before-end' >"$stale_trace"
  printf '%s\n' "$observe_log" >>"$stale_trace"
  stale_fail_log="$( (assert_scenario_result "$stale_name" "$evidence_output" "$stale_trace" 0 0.0.2 0.0.3) 2>&1 || true)"
  grep -Fq '走らせた後の権限を読めない' <<<"$stale_fail_log" || die 'ずっと落ちる観測の trace が、読めない理由で落ちていない'
  # 通った Scenario の展開した配布物は消し、出力と観測は残す（run 50454087504 で C: が尽きた）
  local extracts="$work/extracts" dir
  for dir in old new prior retry; do mkdir -p "$extracts/$dir"; printf x >"$extracts/$dir/ashiato-setup.exe"; done
  printf x >"$extracts/install.out"; printf x >"$extracts/trace"
  drop_scenario_extracts "$extracts"
  for dir in old new prior retry; do [[ ! -e "$extracts/$dir" ]] || die "展開した配布物が残った: $dir"; done
  [[ -s "$extracts/install.out" && -s "$extracts/trace" ]] || die '展開した配布物と一緒に出力か観測を消した'
  awk '/^run_scenario\(\)/,/^}/' "$0" | grep -Fx '  drop_scenario_extracts "$work"' >/dev/null ||
    die 'run_scenario が通った Scenario の展開した配布物を消さない'
  echo 'OK: update-apply-install の自己試験'
}

[[ "${1:-}" == --list && $# == 1 ]] && { list_scenarios; exit 0; }
[[ "${1:-}" == --self-test && $# == 1 ]] && { self_test; exit 0; }
[[ $# == 2 || $# == 4 || $# == 6 ]] || usage
run_windows_check "$@"
