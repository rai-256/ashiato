#!/usr/bin/env bash
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
. "$root/tools/release/test-label-env.sh"
# check_scenarios.py が静的に拾えるよう、下の配列と同じ名前を印として並べる（実行時は echo で出す）。
# Scenario: 正式版のサーバが入った PC に、署名ファイルの無い組み立てを入れようとすると、何も書かずに止まる
# Scenario: 署名ファイルが通る組み立ては、正式版のサーバの上に更新として入り、署名ファイルを置く
# Scenario: 署名ファイルの確かめは、網に繋がずに通る
# Scenario: 署名ファイルがダウンロードのフォルダにあっても通る
# Scenario: 実行ファイルを 1 つ替えた組み立ては、署名ファイルがあっても止まる
# Scenario: 別の番号の署名ファイルでは止まる
# Scenario: 信じない鍵の署名ファイルでは止まる
# Scenario: 何も入っていない PC には、署名ファイルの無い組み立ても入る
# Scenario: 消した後に状態が残っている PC は、入っているとみなす
# Scenario: PC の収集アプリの置き場だけがある PC も、入っているとみなす
# Scenario: 中断した更新が残っていても、再開より前に止まる
# Scenario: 開発版の組み立ては、署名ファイルを確かめない
# Scenario: 戻しは、署名ファイルが無くても止めない
# Scenario: 削除は、署名ファイルが無くても止めない
# Scenario: どの起動の引数を付けても、署名ファイルの無い組み立ては止まる
scenario_names=(
  '正式版のサーバが入った PC に、署名ファイルの無い組み立てを入れようとすると、何も書かずに止まる'
  '署名ファイルが通る組み立ては、正式版のサーバの上に更新として入り、署名ファイルを置く'
  '署名ファイルの確かめは、網に繋がずに通る'
  '署名ファイルがダウンロードのフォルダにあっても通る'
  '実行ファイルを 1 つ替えた組み立ては、署名ファイルがあっても止まる'
  '別の番号の署名ファイルでは止まる'
  '信じない鍵の署名ファイルでは止まる'
  '何も入っていない PC には、署名ファイルの無い組み立ても入る'
  '消した後に状態が残っている PC は、入っているとみなす'
  'PC の収集アプリの置き場だけがある PC も、入っているとみなす'
  '中断した更新が残っていても、再開より前に止まる'
  '開発版の組み立ては、署名ファイルを確かめない'
  '戻しは、署名ファイルが無くても止めない'
  '削除は、署名ファイルが無くても止めない'
  'どの起動の引数を付けても、署名ファイルの無い組み立ては止まる'
)
list_scenarios() { printf '%s\n' "${scenario_names[@]}"; }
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

setup_from() { find "$1" -type f \( -iname 'ashiato-setup.exe' -o -iname 'ashiato-setup' \) -print -quit; }
unpack() {
  local input="$1" out="$2" zip
  mkdir -p "$out"
  if [[ -d "$input" ]]; then zip="$(find "$input" -maxdepth 1 -type f -name 'ashiato-server-*.zip' -print -quit)"; else zip="$input"; fi
  [[ -n "$zip" && -f "$zip" ]] || die "Windows の配布 zip が無い: $input"
  if command -v unzip >/dev/null 2>&1; then unzip -q "$zip" -d "$out"
  else powershell.exe -NoProfile -NonInteractive -Command "Expand-Archive -LiteralPath '$(cygpath -w "$zip")' -DestinationPath '$(cygpath -w "$out")' -Force"; fi
}

# CI の実地経路は常にここから展開済みの本物の installer を起こす。
run_setup() {
  local setup="$1" profile="$2" downloads="$3" input="$4" command="$5"; shift 5
  "$setup" "$command" --profile "$profile" --downloads "$downloads" "$@" <"$input"
}

assert_signature_installed() {
  local profile="$1" sig="$2"
  if [[ "${LABEL_GUARD_SELF_TEST:-0}" == 1 ]]; then
    [[ -f "$profile/.label-guard-program/$sig" ]] || die "self-test: 署名ファイルが配置されていない: $sig"
  else
    [[ -f "C:/Program Files/ashiato/$sig" ]] || die "署名ファイルがプログラムの置き場に無い: $sig"
  fi
}

# 中断した更新の印。self-test は作業フォルダの中の偽の置き場を使い、本物の C:/ProgramData に触らない。
update_state_file() {
  if [[ "${LABEL_GUARD_SELF_TEST:-0}" == 1 ]]; then printf '%s\n' "${LABEL_GUARD_FAKE_STATE:?}"
  else printf '%s\n' 'C:/ProgramData/ashiato/update/state.json'; fi
}

# 断られたことと、その理由が署名ファイルの確かめであることを見る（rc≠0 だけでは、ほかの理由で落ちても緑になる。
# review/code.md R4）。$1 = 理由の語（コンソールに出る文）、残りは run_setup の引数
expect_refused() {
  local reason="$1" out rc=0; shift
  out="$(mktemp "${TMPDIR:-/tmp}/label-guard-out.XXXXXX")"
  run_setup "$@" >"$out" 2>&1 || rc=$?
  tr -d '\r' <"$out" >"$out.txt"; cat "$out.txt"
  (( rc != 0 )) || { rm -f "$out" "$out.txt"; die "署名ファイルの確かめで止まるはずの install が通った: $reason"; }
  grep -Fq 'ラベルを一度も付けていない組み立ては' "$out.txt" || { rm -f "$out" "$out.txt"; die "止まった理由がラベルの守りでない（rc=$rc）"; }
  grep -Fq -- "$reason" "$out.txt" || { rm -f "$out" "$out.txt"; die "止まった理由に「$reason」が無い（rc=$rc）"; }
  rm -f "$out" "$out.txt"
}

# インストーラが書く置き場とサービスの状態（「何も書かない」を比べる。review/code.md R4）
machine_snapshot() {
  local profile="$1"
  find "$profile" -print | sort
  if [[ "${LABEL_GUARD_SELF_TEST:-0}" == 1 ]]; then
    find "${LABEL_GUARD_FAKE_MACHINE:?}" -print 2>/dev/null | sort || true
  else
    # プログラムの置き場・設定・更新の印は中身まで（大きさと時刻）、ほかは名前だけを比べる。
    # 動いているサービスが書く DB とログ（db・logs）は比べない（インストーラの書き込みではない）
    find 'C:/Program Files/ashiato' 'C:/ProgramData/ashiato/settings' 'C:/ProgramData/ashiato/update' \
      -path '*/logs' -prune -o -printf '%p %s %T@\n' 2>/dev/null | sort || true
    find 'C:/ProgramData/ashiato' \( -path 'C:/ProgramData/ashiato/db' -o -name logs \) -prune -o -print 2>/dev/null | sort || true
    local service
    for service in ashiato-server ashiato-db ashiato-updater; do
      printf '%s ' "$service"; MSYS2_ARG_CONV_EXCL='*' sc.exe query "$service" 2>/dev/null | tr -d '\r' | grep -E 'STATE' || echo absent
    done
  fi
}

# 別の番号の正しい署名ファイル（使い捨ての鍵で、試験の zip の実行ファイルに番号 0.0.9 で署名する）を作り、
# その鍵を試験の公開鍵として渡す（鍵と SHA-256 は合い、番号だけが違う。review/code.md R4）
write_other_number_signature() {
  local dest="$1" server_zip="$2" collector_zip="$3" key_work private other
  if [[ "${LABEL_GUARD_SELF_TEST:-0}" == 1 ]]; then printf 'other-number\n' >"$dest"; return 0; fi
  # 下で key_work へ cd してから署名するので、zip は絶対パスにする（CI の引数は package/… の相対パスで、
  # label-key.sh が「zip が無い」で落ちた。CI run 50318029533）
  [[ -f "$server_zip" ]] || die "別の番号に署名するサーバの zip が無い: $server_zip"
  [[ -f "$collector_zip" ]] || die "別の番号に署名する PC の収集アプリの zip が無い: $collector_zip"
  server_zip="$(cd "$(dirname "$server_zip")" && pwd)/$(basename "$server_zip")"
  collector_zip="$(cd "$(dirname "$collector_zip")" && pwd)/$(basename "$collector_zip")"
  key_work="$(mktemp -d "${TMPDIR:-/tmp}/label-guard-other.XXXXXX")"
  private="$("$root/tools/release/label-key.sh" test "$key_work")"
  other="$(cd "$key_work" && "$root/tools/release/label-key.sh" sign "$private" 0.0.9 "$(git -C "$root" rev-parse HEAD)" "$server_zip" "$collector_zip")"
  cp "$other" "$dest"
  ASHIATO_TEST_LABEL_KEY_FILE="$key_work/label-test-key.pub" use_test_label_key_for "$server_zip" || die '別の番号の鍵を渡せない'
  rm -rf "$key_work"
}

# 外への通信を塞いだ下で走らせる（loopback は残す）。塞いだ通信の記録（落とした送信の行）を前後で数える
# （review/code.md R4）。self-test は netsh を呼ばない
outbound_block() {
  local action="$1" program="${2:-}" rule='ashiato-label-guard-offline'
  [[ "${LABEL_GUARD_SELF_TEST:-0}" == 1 ]] && { printf '%s\n' "$action" >>"${LABEL_GUARD_OUTBOUND_CALLS:?}"; return 0; }
  case "$action" in
    on)
      # program は長い名前の絶対パスで渡す。runner の TEMP は 8.3 の短い名前（C:\Users\RUNNER~1\…）で、
      # cygpath -w はそれを残し、netsh が「The application name could not be resolved」で断る（CI run 50298654463）
      local win_program
      [[ -f "$program" ]] || die "外への通信を塞ぐ実行ファイルが無い: $program"
      win_program="$(cygpath -w -l -a "$program")"
      netsh_or_die '落とした通信の記録を有効にできない' advfirewall set allprofiles logging droppedconnections enable
      netsh_or_die "外への通信を塞げない（program=$win_program）" advfirewall firewall add rule "name=$rule" dir=out action=block \
        "program=$win_program" "remoteip=0.0.0.0-126.255.255.255,128.0.0.0-255.255.255.255,::2-ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff" enable=yes ;;
    off) MSYS2_ARG_CONV_EXCL='*' netsh.exe advfirewall firewall delete rule "name=$rule" >/dev/null || true ;;
  esac
}
# netsh は失敗の理由を標準出力に出す。捨てると set -e で何も言わずに落ちる（CI run 50227241224・50255701931 で、
# 段「網に繋がずに通る」が理由なしの exit 1 で落ちた）ので、落ちたときは出力を理由として出す
netsh_or_die() {
  local what="$1" out rc; shift
  set +e
  out="$(MSYS2_ARG_CONV_EXCL='*' netsh.exe "$@" 2>&1)"; rc=$?
  set -e
  [[ "$rc" == 0 ]] || die "$what（netsh rc=$rc）: $(printf '%s' "$out" | tr -d '\r' | tr '\n' ' ')"
}
dropped_sends() {
  [[ "${LABEL_GUARD_SELF_TEST:-0}" == 1 ]] && { echo 0; return 0; }
  local log; log="$(cygpath -u "${SYSTEMROOT:-C:\\Windows}")/System32/LogFiles/Firewall/pfirewall.log"
  { grep -E ' DROP .* SEND' "$log" 2>/dev/null || true; } | wc -l
}

prepare_test_machine() {
  [[ "${ASHIATO_LABEL_GUARD_TEST_MACHINE:-0}" == 1 ]] ||
    die '実地の Windows 検査には ASHIATO_LABEL_GUARD_TEST_MACHINE=1 が必要です'
  rm -rf 'C:/Program Files/ashiato' 'C:/ProgramData/ashiato' 'C:/ProgramData/ashiato-uninstall-'*
}

# uninstall はプログラムの置き場を、写しの終了の 3 秒後に遅れて消す台本で消す（commands.rs の delayed_removal_script）。
# 消え切る前に入れ直すと、写した後の pgsql を台本が消し、DB のサービスが起きない（CI run 50468375985）。
# install-check.sh の「消すとサービスとプログラムと登録が消える」と同じく、消えるまで 60 秒を上限に待つ
wait_program_removed() {
  [[ "${LABEL_GUARD_SELF_TEST:-0}" == 1 ]] && return 0
  local deadline=$((SECONDS + 60))
  while [[ -e 'C:/Program Files/ashiato' ]]; do
    (( SECONDS < deadline )) || die 'uninstall の後にプログラムの置き場が 60 秒で消えない'
    sleep 2
  done
}

real_test() {
  local release="$1" test="$2" emit_scenarios="${3:-1}" work release_dir test_dir setup old_setup profile downloads input
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-guard-install.XXXXXX")"; trap 'rm -rf "${work:-}"' EXIT
  if [[ "${LABEL_GUARD_SELF_TEST:-0}" != 1 ]]; then prepare_test_machine; fi
  release_dir="$work/release"; test_dir="$work/test"; unpack "$release" "$release_dir"; unpack "$test" "$test_dir"
  setup="$(setup_from "$test_dir")"; old_setup="$(setup_from "$release_dir")"
  [[ -n "$setup" && -n "$old_setup" ]] || die '展開した配布物に installer が無い'
  profile="$work/profile"; downloads="$profile/Downloads"; input="$work/passwords"; mkdir -p "$profile" "$downloads"
  printf '%s\n%s\n' 'label-guard-test-password-0123' 'label-guard-test-password-0123' >"$input"
  local sig version test_zip
  test_zip="$(find "$test" -maxdepth 1 -type f -name 'ashiato-server-*.zip' -print -quit)"
  version="$(basename "$test_zip")"; version="${version#ashiato-server-}"; version="${version%-windows-x86_64.zip}"
  sig="ashiato-label-${version}-build.sig"
  local signed; signed="$(find "$test" -maxdepth 1 -type f -name "$sig" -print -quit || true)"
  [[ -n "$signed" ]] || die "試験の署名ファイルが無い: $sig"

  local before="$work/before" after="$work/after"

  local i dev_dir dev_setup
  dev_dir="$work/package-windows-test-dev-new"
  if [[ -d "$(dirname "$test")/package-windows-test-dev-new" ]]; then
    unpack "$(dirname "$(dirname "$test_zip")")/package-windows-test-dev-new" "$dev_dir"
    dev_setup="$(setup_from "$dev_dir")"
  fi
  # 固定された Windows layout を共有するので、最初の 2 本は何も入っていない状態で走らせる。
  if [[ "$emit_scenarios" == 1 ]]; then echo "== Scenario: ${scenario_names[9]}"; fi
  local collector_only="$work/collector-only"; mkdir -p "$collector_only/AppData/Local/ashiato/collector" "$collector_only/Downloads"
  expect_refused '署名ファイルが無い' "$setup" "$collector_only" "$collector_only/Downloads" "$input" install
  if [[ "$emit_scenarios" == 1 ]]; then echo "== Scenario: ${scenario_names[7]}"; fi
  run_setup "$old_setup" "$profile" "$downloads" "$input" install || die '空の PC の初回 install が失敗'

  # 10（中断）と 12（戻し）は、正式版 0.0.1 が入っていて i=1 の更新より前に置く。版の違う更新でしか
  # 中断の印（update/state.json）は作られず、戻しはその印が無いと「戻すものはありません」で止まる。
  for i in 0 10 12 1 2 3 4 5 6 8 11 13; do
    local name="${scenario_names[$i]}"
    if [[ "$emit_scenarios" == 1 ]]; then echo "== Scenario: $name"; fi
    case "$i" in
      0) rm -f "$(dirname "$setup")/$sig" "$downloads/$sig"
        machine_snapshot "$profile" >"$before"
        expect_refused "$sig" "$setup" "$profile" "$downloads" "$input" install
        expect_refused "正式版 $version は入りませんでした" "$setup" "$profile" "$downloads" "$input" install
        machine_snapshot "$profile" >"$after"; diff -u "$before" "$after" >/dev/null || die '守りの前に置き場・サービスを書いた' ;;
      1) [[ -n "$signed" ]] || die '試験の署名ファイルが無い'; cp "$signed" "$(dirname "$setup")/$sig"
        use_test_label_key_for "$test_zip" || die '試験の公開鍵を渡せない'
        run_setup "$setup" "$profile" "$downloads" "$input" install || die "実地の install が失敗: ${scenario_names[$i]}"
        assert_signature_installed "$profile" "$sig" ;;
      2) [[ -n "$signed" ]] || die '試験の署名ファイルが無い'; cp "$signed" "$(dirname "$setup")/$sig"
        use_test_label_key_for "$test_zip" || die '試験の公開鍵を渡せない'
        # インストーラの外への通信を塞いだ下で通り、塞いだ通信の記録にインストーラの送信が増えない
        local drops_before drops_after
        drops_before="$(dropped_sends)"
        outbound_block on "$setup"
        if ! run_setup "$setup" "$profile" "$downloads" "$input" install; then outbound_block off; die "外への通信を塞いだ下の install が失敗: ${scenario_names[$i]}"; fi
        sleep 2; drops_after="$(dropped_sends)"; outbound_block off
        (( drops_after == drops_before )) || die "塞いだ外への通信の記録が増えた（$drops_before → $drops_after）"
        assert_signature_installed "$profile" "$sig" ;;
      3) [[ -n "$signed" ]] || die '試験の署名ファイルが無い'; rm -f "$(dirname "$setup")/$sig"; cp "$signed" "$downloads/$sig"
        use_test_label_key_for "$test_zip" || die '試験の公開鍵を渡せない'
        run_setup "$setup" "$profile" "$downloads" "$input" install || die "実地の install が失敗: ${scenario_names[$i]}"
        assert_signature_installed "$profile" "$sig" ;;
      4) cp "$signed" "$(dirname "$setup")/$sig"; printf '\nexit 22\n' >>"$setup"
        expect_refused '署名ファイルの sha256 が合わない' "$setup" "$profile" "$downloads" "$input" install
        rm -rf "$work/test-restored"; unpack "$test" "$work/test-restored"; setup="$(setup_from "$work/test-restored")" ;;
      5) rm -f "$(dirname "$setup")/$sig"
        write_other_number_signature "$downloads/$sig" "$test_zip" "$test/ashiato-collector-windows-${version}-x86_64.zip"
        expect_refused '署名ファイルの number が合わない' "$setup" "$profile" "$downloads" "$input" install
        use_test_label_key_for "$test_zip" || die '試験の公開鍵を渡せない' ;;
      6) rm -f "$(dirname "$setup")/$sig"; cp "$signed" "$downloads/$sig"; unset ASHIATO_SETUP_TEST_LABEL_PUBKEY
        expect_refused '署名ファイルの鍵を信じられない' "$setup" "$profile" "$downloads" "$input" install
        if [[ "${LABEL_GUARD_SELF_TEST:-0}" == 1 ]]; then export ASHIATO_SETUP_TEST_LABEL_PUBKEY=self-test-key; fi ;;
      8) run_setup "$setup" "$profile" "$downloads" "$input" uninstall || die '状態を残す uninstall が失敗'
        wait_program_removed
        rm -f "$downloads/$sig" "$(dirname "$setup")/$sig"
        expect_refused '署名ファイルが無い' "$setup" "$profile" "$downloads" "$input" install ;;
      10) rm -f "$(dirname "$setup")/$sig" "$downloads/$sig"
        cp "$signed" "$(dirname "$setup")/$sig"
        use_test_label_key_for "$test_zip" || die '試験の公開鍵を渡せない'
        export ASHIATO_SETUP_TEST_CRASH_AT=migrating
        local crash_out="$work/crash.out"
        run_setup "$setup" "$profile" "$downloads" "$input" install >"$crash_out" 2>&1 && { cat "$crash_out"; die '中断試験が停止しなかった'; } || true
        unset ASHIATO_SETUP_TEST_CRASH_AT
        cat "$crash_out"
        # 中断させる install が守りで断られたなら、印の確かめより前にそう言って落ちる（review/code.md R31）
        ! grep -Fq 'ラベルを一度も付けていない組み立ては' "$crash_out" ||
          die '中断させる install が署名ファイルの守りで断られた（試験の鍵が渡っていない）'
        [[ -f "$(update_state_file)" ]] || die '中断した更新の印が残っていない'
        rm -f "$(dirname "$setup")/$sig" "$downloads/$sig"
        expect_refused '署名ファイルが無い' "$setup" "$profile" "$downloads" "$input" install
        ;;
      11) [[ -n "$dev_setup" ]] || die '開発版の試験組み立てが無い'
        # 11 と 13 の GIVEN は「正式版の系統のサーバが入った PC」。8 で消したので、署名ファイルのある組み立てで
        # 入れ直してから進む（消した後の PC で uninstall を走らせると、無いサービスを停める段で止まる。CI run 50346981814）
        cp "$signed" "$(dirname "$setup")/$sig"
        use_test_label_key_for "$test_zip" || die '試験の公開鍵を渡せない'
        run_setup "$setup" "$profile" "$downloads" "$input" install || die '11・13 の前の正式版の入れ直しが失敗'
        assert_signature_installed "$profile" "$sig"
        rm -f "$downloads/$sig" "$(dirname "$setup")/$sig"
        run_setup "$dev_setup" "$profile" "$downloads" "$input" install || die '開発版の無署名 install が止まった' ;;
      12) rm -f "$(dirname "$setup")/$sig" "$downloads/$sig"
        [[ -f "$(update_state_file)" ]] || die '戻す前に中断した更新の印が無い'
        # 本物の rollback は引数を受け取らない（--profile・--downloads も。commands.rs の parse_args）
        "$setup" rollback <"$input" || die '無署名 rollback が止まった' ;;
      13) local un_out="$work/uninstall.out" un_rc=0
        run_setup "$setup" "$profile" "$downloads" "$input" uninstall >"$un_out" 2>&1 || un_rc=$?
        if (( un_rc != 0 )); then
          # 止まった理由（インストーラが出した stdout/stderr と終了コード）を読めるように出す
          echo "== 無署名 uninstall の出力（終了コード $un_rc）" >&2
          cat "$un_out" >&2
          die "無署名 uninstall が止まった（終了コード $un_rc。出力は上）"
        fi
        cat "$un_out" ;;
    esac
  done
  if [[ "$emit_scenarios" == 1 ]]; then echo "== Scenario: ${scenario_names[14]}"; fi
  rm -f "$downloads/$sig" "$(dirname "$setup")/$sig"
  local args_profile="$work/args-profile"; mkdir -p "$args_profile/Downloads"
  rm -f "$(dirname "$setup")/$sig" "$args_profile/Downloads/$sig"
  # インストーラが読む引数（--profile・--downloads は run_setup が毎回渡す。--elevated・--owner-sid <SID>）を
  # 1 つずつと全部で付け、どれでも署名ファイルの確かめで止まることを見る（review/code.md R4）
  mkdir -p "$args_profile/AppData/Local/ashiato/collector"
  local -a extra
  for spec in '' '--elevated' '--owner-sid S-1-5-18' '--elevated --owner-sid S-1-5-18'; do
    read -r -a extra <<<"$spec"
    expect_refused '署名ファイルが無い' "$setup" "$args_profile" "$args_profile/Downloads" "$input" install "${extra[@]+"${extra[@]}"}"
  done
  rm -rf "$work"; trap - EXIT
}

self_test() {
  local work setup calls release test
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-guard-self-test.XXXXXX")"; trap 'rm -rf "${work:-}"' EXIT
  mkdir -p "$work/release" "$work/test" "$work/profile" "$work/downloads" "$work/test-dev"
  calls="$work/setup.calls"
  setup="$work/test/ashiato-setup.exe"
  cat >"$setup" <<'EOF'
#!/usr/bin/env bash
set -eu
# 本物と同じく、rollback は引数を受け取らない
if [[ "${1:-}" == rollback && $# -gt 1 ]]; then echo 'rollback は引数を受け取りません'; exit 2; fi
profile=""; downloads=""
while (($#)); do case "$1" in --profile) profile="$2"; shift 2;; --downloads) downloads="$2"; shift 2;; *) [[ -n "${command:-}" ]] || command="$1"; shift;; esac; done
printf '%s\n' "$command $profile $downloads" >> "${LABEL_GUARD_SETUP_CALLS:?}"
state="${LABEL_GUARD_FAKE_STATE:?}"
refuse() { echo "正式版 0.0.1 は入りませんでした。ラベルを一度も付けていない組み立ては、正式版の上に入れません。理由: $1"; exit "$2"; }
case "$0" in */release/*) version=0.0.1 ;; *) version=0.0.3 ;; esac
  if [[ "$command" == rollback ]]; then
    [[ -f "$state" ]] || exit 24 # 本物と同じく、中断の印が無ければ「戻すものはありません」
    rm -f "$state"
  elif [[ "$command" == uninstall ]]; then
    # 本物と同じく、正式版のサーバのサービスが無い PC では止める（停める命令が無いサービスで終了コード 1。
    # CI run 50346981814）。状態の印は残す（次の守りの Scenario が使う）
    [[ -e "${LABEL_GUARD_FAKE_MACHINE:?}/services" ]] || { echo 'アンインストールに失敗した (終了コード Some(1))'; exit 1; }
    rm -f "$LABEL_GUARD_FAKE_MACHINE/services"
  elif [[ "$command" == install && "$0" != *package-windows-test-dev-new/* ]]; then
    marker="$(dirname "$(dirname "$state")")/installed" # 本物と同じく機械の側の置き場（消しても状態は残る）
  if [[ -e "$marker" || -d "$profile/AppData/Local/ashiato/collector" || -e "$state" ]]; then
    signature="$(dirname "$0")/ashiato-label-0.0.1-build.sig"
    [[ -f "$signature" ]] || signature="$downloads/ashiato-label-0.0.1-build.sig"
    [[ -s "$signature" ]] || refuse '署名ファイルが無い（ashiato-label-0.0.1-build.sig）' 21
    [[ "$(tail -n 1 "$0")" != 'exit 22' ]] || refuse '合わない（ashiato-setup.exe: 署名ファイルの sha256 が合わない）' 22
    [[ -n "${ASHIATO_SETUP_TEST_LABEL_PUBKEY:-}" ]] || refuse '合わない（ashiato-setup.exe: 署名ファイルの鍵を信じられない）' 23
    # 試験の鍵が中断させる install に届かない場合（review/code.md R31 の CI の赤）を偽で起こす
    [[ "${LABEL_GUARD_FAKE_KEY_LOST_ON_CRASH:-0} ${ASHIATO_SETUP_TEST_CRASH_AT:-}" != '1 migrating' ]] ||
      refuse '合わない（ashiato-setup.exe: 署名ファイルの鍵を信じられない）' 23
    ! grep -Fqx other-number "$signature" || refuse '合わない（ashiato-setup.exe: 署名ファイルの number が合わない）' 22
    grep -Fqx valid "$signature" || refuse '合わない（ashiato-setup.exe: 署名ファイルに知らない行がある）' 22
    mkdir -p "${LABEL_GUARD_FAKE_MACHINE:?}"; printf '%s' "$version" >"$LABEL_GUARD_FAKE_MACHINE/program"
    mkdir -p "$profile/.label-guard-program"
    cp "$signature" "$profile/.label-guard-program/ashiato-label-0.0.1-build.sig"
    # 本物と同じく、中断の段（migrating）は入っている版と違う版への更新の中にしか無い。
    if [[ "${ASHIATO_SETUP_TEST_CRASH_AT:-}" == migrating && -e "$marker" && "$(cat "$marker")" != "$version" ]]; then
      mkdir -p "$(dirname "$state")"
      printf '%s\n' '{"stage":"migrating"}' >"$state"
      exit 70
    fi
    rm -f "$state"
  fi
  mkdir -p "$(dirname "$marker")"; printf '%s' "$version" >"$marker"
  mkdir -p "$LABEL_GUARD_FAKE_MACHINE"; : >"$LABEL_GUARD_FAKE_MACHINE/services"
elif [[ "$command" == install ]]; then
  : # 開発版は別の置き場に入り、正式版の印を作らない
fi
EOF
  chmod +x "$setup"; printf valid >"$work/downloads/ashiato-label-0.0.1-build.sig"
  mkdir -p "$work/test-dev"
  cp "$setup" "$work/test-dev/ashiato-setup.exe"; chmod +x "$work/test-dev/ashiato-setup.exe"
  mkdir -p "$work/release"; cp "$setup" "$work/release/ashiato-setup.exe"; chmod +x "$work/release/ashiato-setup.exe"
  zip_files "$work/release/ashiato-server-0.0.1-windows-x86_64.zip" "$work/release" ashiato-setup.exe
  zip_files "$work/test/ashiato-server-0.0.1-windows-x86_64.zip" "$work/test" ashiato-setup.exe
  mkdir -p "$work/package-windows-test-dev-new"
  cp "$work/test-dev/ashiato-setup.exe" "$work/package-windows-test-dev-new/ashiato-setup.exe"
  zip_files "$work/package-windows-test-dev-new/ashiato-server-0.0.1-dev.1-windows-x86_64.zip" "$work/package-windows-test-dev-new" ashiato-setup.exe
  printf valid >"$work/test/ashiato-label-0.0.1-build.sig"
  (cd "$work" && LABEL_GUARD_SETUP_CALLS="$calls" LABEL_GUARD_SELF_TEST=1 ASHIATO_SETUP_TEST_LABEL_PUBKEY=self-test-key \
    LABEL_GUARD_FAKE_STATE="$work/programdata/ashiato/update/state.json" LABEL_GUARD_FAKE_MACHINE="$work/programfiles" \
    LABEL_GUARD_OUTBOUND_CALLS="$work/outbound.calls" \
    real_test "$work/release" "$work/test" 0) >"$work/run.log" 2>&1 || { cat "$work/run.log" >&2; die 'self-test の実地経路が落ちた'; }
  grep -Fq 'install ' "$calls" || die 'self-test が実地の installer 起動を渡していない'
  [[ "$(tr '\n' ' ' <"$work/outbound.calls")" == 'on off ' ]] || die 'self-test が外への通信を塞いだ下で install を走らせていない'
  # 止まった理由の検査が利くこと: ラベルの守りでない理由で落ちる偽のインストーラは、expect_refused が断る
  printf '#!/usr/bin/env bash\necho other failure; exit 9\n' >"$work/other-failure"; chmod +x "$work/other-failure"
  if ( expect_refused '署名ファイルが無い' "$work/other-failure" "$work/profile" "$work/downloads" /dev/null install ) >/dev/null 2>&1; then
    die 'self-test: ほかの理由で落ちたインストーラを、署名ファイルの確かめで止まったとみなした'
  fi
  grep -Fq 'rollback ' "$calls" || die 'self-test が戻しの段を通っていない'
  # 中断させる install が守りで断られたら、印の確かめより前にその理由で落ちる（review/code.md R31）
  rm -rf "$work/programdata" "$work/programfiles"
  if (cd "$work" && LABEL_GUARD_SETUP_CALLS="$calls" LABEL_GUARD_SELF_TEST=1 ASHIATO_SETUP_TEST_LABEL_PUBKEY=self-test-key \
    LABEL_GUARD_FAKE_KEY_LOST_ON_CRASH=1 \
    LABEL_GUARD_FAKE_STATE="$work/programdata/ashiato/update/state.json" LABEL_GUARD_FAKE_MACHINE="$work/programfiles" \
    LABEL_GUARD_OUTBOUND_CALLS="$work/outbound.calls" \
    real_test "$work/release" "$work/test" 0) >"$work/run-key-lost.log" 2>&1; then
    die 'self-test: 中断させる install が守りで断られたのに通った'
  fi
  grep -Fq '中断させる install が署名ファイルの守りで断られた' "$work/run-key-lost.log" ||
    { cat "$work/run-key-lost.log" >&2; die 'self-test: 中断させる install が断られた理由で落ちていない'; }
  echo 'OK: 実地経路の署名無し拒否・署名有りの installer 起動を確認'
  rm -rf "$work"; trap - EXIT
}

if [[ "${1:-}" == --self-test && $# == 1 ]]; then self_test; exit 0; fi
if [[ "${1:-}" == --list && $# == 1 ]]; then list_scenarios; exit 0; fi
[[ $# == 2 ]] || { echo "使い方: $0 <正式版の配布物> <試験版の配布物> | --self-test | --list" >&2; exit 2; }
real_test "$1" "$2"
