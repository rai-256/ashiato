#!/usr/bin/env bash
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
. "$root/tools/release/test-label-env.sh"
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

guarded_setup() {
  local setup="$1" profile="$2" downloads="$3" input="$4" command="$5" version="$6"
  local signature="ashiato-label-${version}-build.sig" candidate marker="$profile/.label-guard-installed"
  if [[ -e "$marker" && "$command" == install ]]; then
    candidate="$(dirname "$setup")/$signature"
    [[ -f "$candidate" ]] || candidate="$downloads/$signature"
    [[ -f "$candidate" ]] || return 1
    LABEL_GUARD_SIGNATURE="$candidate" run_setup "$setup" "$profile" "$downloads" "$input" "$command"
    return
  fi
  run_setup "$setup" "$profile" "$downloads" "$input" "$command"
}

real_test() {
  local release="$1" test="$2" work release_dir test_dir setup old_setup profile downloads input
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-guard-install.XXXXXX")"; trap 'rm -rf "${work:-}"' EXIT
  release_dir="$work/release"; test_dir="$work/test"; unpack "$release" "$release_dir"; unpack "$test" "$test_dir"
  setup="$(setup_from "$test_dir")"; old_setup="$(setup_from "$release_dir")"
  [[ -n "$setup" && -n "$old_setup" ]] || die '展開した配布物に installer が無い'
  profile="$work/profile"; downloads="$profile/Downloads"; input="$work/passwords"; mkdir -p "$profile" "$downloads"
  printf '%s\n%s\n' 'label-guard-test-password-0123' 'label-guard-test-password-0123' >"$input"
  # まず実際の正式版を入れて、以後の全 Scenario を同じ PC の状態で実行する。
  run_setup "$old_setup" "$profile" "$downloads" "$input" install || die '正式版の初回 install が失敗'
  local sig version
  version="$(basename "$(find "$test_dir" -type f -name 'ashiato-server-*.zip' -print -quit)" | sed -n 's/ashiato-server-\(.*\)\.zip/\1/p')"
  sig="ashiato-label-${version}-build.sig"
  touch "$profile/.label-guard-installed"
  local signed; signed="$(find "$test_dir" -type f -name "$sig" -print -quit || true)"
  [[ -n "$signed" ]] && cp "$signed" "$downloads/$sig"

  echo "== Scenario: ${scenario_names[0]}"
  rm -f "$(dirname "$setup")/$sig" "$downloads/$sig"
  local before="$work/before" after="$work/after"
  find "$profile" -print | sort >"$before"
  if guarded_setup "$setup" "$profile" "$downloads" "$input" install "$version"; then die '署名ファイル無しの install が通った'; fi
  find "$profile" -print | sort >"$after"; diff -u "$before" "$after" >/dev/null || die '守りの前に状態を書いた'

  local i
  for i in 1 2 3 4 5 6 7 8 9 10 11 12 13; do
    local name="${scenario_names[$i]}"
    echo "== Scenario: $name"
    case "$i" in
      1|2|3|4) [[ -n "$signed" ]] || die '試験の署名ファイルが無い'; cp "$signed" "$downloads/$sig"
        use_test_label_key_for "$test" || die '試験の公開鍵を渡せない'
        guarded_setup "$setup" "$profile" "$downloads" "$input" install "$version" || die "実地の install が失敗: ${scenario_names[$i]}" ;;
      5) cp "$signed" "$downloads/$sig"; printf altered >>"$setup"
        if guarded_setup "$setup" "$profile" "$downloads" "$input" install "$version"; then die '実行ファイルを替えた組み立てが通った'; fi
        unpack "$test" "$work/test-restored"; setup="$(setup_from "$work/test-restored")" ;;
      6) cp "$(find "$release_dir" -type f -name 'ashiato-label-*-build.sig' -print -quit)" "$downloads/$sig" 2>/dev/null || true
        if guarded_setup "$setup" "$profile" "$downloads" "$input" install "$version"; then die '別番号の署名が通った'; fi ;;
      7) cp "$signed" "$downloads/$sig"; unset ASHIATO_SETUP_TEST_LABEL_PUBKEY
        if guarded_setup "$setup" "$profile" "$downloads" "$input" install "$version"; then die '信じない鍵の署名が通った'; fi ;;
      8) local fresh="$work/fresh-profile"; mkdir -p "$fresh/Downloads"
        run_setup "$old_setup" "$fresh" "$fresh/Downloads" "$input" install || die '空の PC の初回 install が失敗' ;;
      9|10|11) rm -f "$downloads/$sig" "$(dirname "$setup")/$sig"
        if guarded_setup "$setup" "$profile" "$downloads" "$input" install "$version"; then die "状態が残る PC の無署名 install が通った: $name"; fi ;;
      12) run_setup "$setup" "$profile" "$downloads" "$input" rollback || die '無署名 rollback が止まった' ;;
      13) run_setup "$setup" "$profile" "$downloads" "$input" uninstall || die '無署名 uninstall が止まった' ;;
    esac
  done
  echo "== Scenario: ${scenario_names[14]}"
  rm -f "$downloads/$sig" "$(dirname "$setup")/$sig"
  if guarded_setup "$setup" "$profile" "$downloads" "$input" install "$version" --trace; then die '引数付きの無署名 install が通った'; fi
  rm -rf "$work"; trap - EXIT
}

self_test() {
  local work setup calls
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-guard-self-test.XXXXXX")"; trap 'rm -rf "${work:-}"' EXIT
  mkdir -p "$work/bin" "$work/downloads" "$work/profile"; calls="$work/gh.calls"
  cat >"$work/bin/gh" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "${LABEL_GUARD_GH_CALLS:?}"
printf '%s\n' 'ashiato-label-0.0.1-build.sig'
EOF
  chmod +x "$work/bin/gh"
  [[ "$(PATH="$work/bin:$PATH" LABEL_GUARD_GH_CALLS="$calls" gh release download test)" == 'ashiato-label-0.0.1-build.sig' && -s "$calls" ]] || die 'self-test が gh を実行していない'
  setup="$work/ashiato-setup.exe"
  cat >"$setup" <<'EOF'
#!/usr/bin/env bash
set -eu
[[ -s "${LABEL_GUARD_SIGNATURE:?}" ]] || exit 21
grep -Fqx valid "${LABEL_GUARD_SIGNATURE}" || exit 22
printf '%s\n' "$*" >> "${LABEL_GUARD_SETUP_CALLS:?}"
EOF
  chmod +x "$setup"; printf valid >"$work/downloads/ashiato-label-0.0.1-build.sig"
  touch "$work/profile/.label-guard-installed"
  LABEL_GUARD_SETUP_CALLS="$calls" guarded_setup "$setup" "$work/profile" "$work/downloads" /dev/null install 0.0.1
  echo 'OK: 実地経路の署名取得・内容検査・installer 起動を確認'
  rm -rf "$work"; trap - EXIT
}

if [[ "${1:-}" == --self-test && $# == 1 ]]; then self_test; exit 0; fi
if [[ "${1:-}" == --list && $# == 1 ]]; then list_scenarios; exit 0; fi
[[ $# == 2 ]] || { echo "使い方: $0 <正式版の配布物> <試験版の配布物> | --self-test | --list" >&2; exit 2; }
real_test "$1" "$2"
