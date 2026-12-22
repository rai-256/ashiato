#!/usr/bin/env bash
# CH46 D6: 確認バッチに入る PR の配布物を、PR ごとに Windows Sandbox で確かめる。
set -Eeuo pipefail

root=${RUNTIME_TESTS_ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}
changes=${RUNTIME_TESTS_CHANGES:-$root/tools/release/changes.sh}
installer=${RUNTIME_TESTS_SANDBOX_INSTALL:-$root/tools/runtime-tests/sandbox-install.sh}
report=${RUNTIME_TESTS_REPORT:-$root/tools/runtime-tests/report.sh}
tmp_root=$(printenv TMPDIR || true); [ -n "$tmp_root" ] || tmp_root=/tmp

usage() {
  echo "使い方: $0 <tag> <PR 番号…> | --self-test" >&2
  exit 2
}

gh_bin() {
  local value
  value=$(printenv RUNTIME_TESTS_GH || true)
  [ -n "$value" ] || value=gh
  printf '%s' "$value"
}

result_line() {
  local output=$1 name=$2 line
  line=$(grep -E "^${name}: (通った|落ちた（[^)]*）|走らなかった（[^)]*）)$" <<<"$output" | tail -n 1 || true)
  [ -n "$line" ] && printf '%s' "$line" || printf '%s: 走らなかった（結果を回収できない）' "$name"
}

no_run_line() {
  printf 'fresh: 走らなかった（%s） / upgrade: 走らなかった（%s）' "$1" "$1"
}

# sandbox-install.sh まで進まずに走らなかったときも、受け皿に置く（spec。review/code.md R5）。
# 段の名前は「#<PR> <理由>」、ログはこの PC の状態の置き場に書いた 1 行のファイル
report_not_run() {
  local label=$1 reason=$2 logs
  logs="${XDG_STATE_HOME:-$HOME/.local/state}/ashiato2/runtime-tests/logs"
  mkdir -p "$logs" 2>/dev/null || true
  logs="$logs/sandbox-prs-$(date +%Y%m%d-%H%M%S)-$$.log"
  printf '%s: %s\n' "$label" "$reason" >"$logs" 2>/dev/null || logs='（ログを書けなかった）'
  "$report" sandbox-install not-run "$label $reason" "$logs" >/dev/null 2>&1 || true
}

# その PR の head の ci の workflow の run から、配る zip と、更新の経路に使う試験の組み立てを取る
# （ほかの workflow の run は配る zip を持たない。review/code.md R8・R17。試験の組み立ては R1）
download_zips() {
  local g=$1 commit=$2 dest=$3 upgrade_dest=$4 run
  run=$("$g" run list --commit "$commit" --workflow ci.yml --json databaseId,conclusion \
    --jq '.[] | select(.conclusion == "success") | .databaseId' | head -n 1) || return 1
  [ -n "$run" ] || return 1
  mkdir -p "$dest" "$upgrade_dest"
  "$g" run download "$run" --name package-windows-release --dir "$dest" >/dev/null || return 1
  "$g" run download "$run" --name package-windows-test-new --dir "$upgrade_dest" >/dev/null || true
  "$g" run download "$run" --name package-windows-test-label-keys --dir "$upgrade_dest" >/dev/null || true
  compgen -G "$dest/ashiato-server-*-windows-x86_64.zip" >/dev/null || return 1
  compgen -G "$dest/ashiato-collector-windows-*.zip" >/dev/null
}

# sandbox-install.sh まで進まずに走らなかった PR の行を出し、受け皿に置く
not_run_pr() {
  printf '#%s: %s\n' "$1" "$(no_run_line "$2")"
  report_not_run "#$1" "$2"
}

run_pr() {
  local pr=$1 info base head files zips output rc fresh upgrade g
  g=$(gh_bin)
  info=$("$g" pr view "$pr" --json baseRefOid,headRefOid) || { not_run_pr "$pr" 'PR の base/head を読めない'; return 0; }
  base=$(jq -er '.baseRefOid' <<<"$info") || { not_run_pr "$pr" 'PR の base を読めない'; return 0; }
  head=$(jq -er '.headRefOid' <<<"$info") || { not_run_pr "$pr" 'PR の head を読めない'; return 0; }
  files=$(cd "$root" && git diff --name-only "$base...$head") || { not_run_pr "$pr" 'PR の差分を読めない'; return 0; }
  if ! printf '%s\n' "$files" | "$changes" code >/dev/null; then
    return 0
  fi

  zips=$(mktemp -d "$tmp_root/ashiato-sandbox-pr.XXXXXX")
  if ! download_zips "$g" "$head" "$zips/release" "$zips/test"; then
    not_run_pr "$pr" 'CI の package-windows-release を取れない'
    rm -rf "$zips"
    return 0
  fi
  output=; rc=0
  # 落ちた・走らなかったときは sandbox-install.sh が受け皿に置く（段の名前の前に PR の番号。review/code.md R5）
  output=$(RUNTIME_TESTS_REPORT_CONTEXT="#$pr " "$installer" --path both --zips "$zips/release" \
    --upgrade-zips "$zips/test" --commit "$head" 2>&1) || rc=$?
  fresh=$(result_line "$output" fresh)
  upgrade=$(result_line "$output" upgrade)
  printf '#%s: %s / %s\n' "$pr" "$fresh" "$upgrade"
  rm -rf "$zips"
  return 0
}

self_test() {
  local t fake_gh fake_git fake_install output rc calls
  t=$(mktemp -d "$tmp_root/ashiato-sandbox-prs-self.XXXXXX")
  trap "rm -rf '$t'" EXIT
  fake_gh=$t/gh; fake_git=$t/git; fake_install=$t/sandbox-install
  # 受け皿への置き方は偽の report で控え、ログは一時の置き場へ書く
  export XDG_STATE_HOME=$t/state-home RUNTIME_TESTS_REPORT=$t/report REPORT_LOG=$t/report.log
  printf '#!/usr/bin/env bash\nprintf "%%s\\n" "$*" >>"${REPORT_LOG:?}"\n' >"$t/report"; chmod +x "$t/report"; : >"$t/report.log"
  cat >"$fake_gh" <<'EOF'
#!/usr/bin/env bash
set -eu
if [ "$1" = pr ] && [ "$2" = view ]; then
  case "$3" in
    101|103) printf '{"baseRefOid":"base-%s","headRefOid":"head-%s"}\n' "$3" "$3" ;;
    102) printf '{"baseRefOid":"base-102","headRefOid":"head-102"}\n' ;;
  esac
elif [ "$1" = run ] && [ "$2" = list ]; then
  printf '%s\n' "$*" >>"${GH_RUNS:?}"
  echo run-1
elif [ "$1" = run ] && [ "$2" = download ]; then
  dir=.
  while [ "$#" -gt 0 ]; do [ "$1" = --dir ] && dir=$2; shift; done
  mkdir -p "$dir"
  touch "$dir/ashiato-server-test-windows-x86_64.zip" "$dir/ashiato-collector-windows-test.zip"
fi
EOF
  cat >"$fake_git" <<'EOF'
#!/usr/bin/env bash
set -eu
if [ "$1" = diff ]; then
  case "$3" in
    base-101...head-101|base-103...head-103) echo crates/installer/src/main.rs ;;
    base-102...head-102) echo docs/testing.md; echo openspec/changes/example/spec.md ;;
  esac
else
  exit 1
fi
EOF
  cat >"$fake_install" <<'EOF'
#!/usr/bin/env bash
set -eu
printf '%s\n' "$*" >>"${INSTALL_LOG:?}"
n=$(wc -l <"$INSTALL_LOG")
echo 'fresh: 通った'
echo 'upgrade: 走らなかった（前の版を取れない）'
[ "$n" -eq 1 ] && exit 1
exit 2
EOF
  chmod +x "$fake_gh" "$fake_git" "$fake_install"

  echo '== Scenario: 配る物を変えた PR が入った確認バッチの準備では、まっさらな Windows の試験が走る'
  output=; rc=0; : >"$t/runs.log"
  PATH="$t:$PATH" RUNTIME_TESTS_GH="$fake_gh" RUNTIME_TESTS_SANDBOX_INSTALL="$fake_install" GH_RUNS="$t/runs.log" \
    INSTALL_LOG="$t/install.log" "$0" test-batch 101 102 103 >"$t/output" 2>&1 || rc=$?
  output=$(cat "$t/output")
  [ "$rc" = 0 ]
  grep -Fq '#101: fresh: 通った / upgrade: 走らなかった（前の版を取れない）' <<<"$output"
  grep -Fq '#103: fresh: 通った / upgrade: 走らなかった（前の版を取れない）' <<<"$output"
  [ "$(wc -l <"$t/install.log")" = 2 ]
  grep -Fq -- '--commit head-101' "$t/install.log"
  grep -Fq -- '--commit head-103' "$t/install.log"
  # ci の workflow の run だけから取り、更新の経路の試験の組み立ても渡す（review/code.md R1・R8・R17）
  [ "$(grep -c -- '--workflow ci.yml' "$t/runs.log")" = 2 ] || { echo 'NG: ci の workflow で絞っていない' >&2; exit 1; }
  grep -Fq -- '--upgrade-zips ' "$t/install.log" || { echo 'NG: 更新の経路の試験の組み立てを渡さない' >&2; exit 1; }
  # 落ちた・走らなかったときに受け皿へ置くのは sandbox-install.sh（--no-report を付けない。review/code.md R5）
  if grep -Fq -- '--no-report' "$t/install.log"; then echo 'NG: 確認バッチの準備が受け皿に置かない' >&2; exit 1; fi

  echo '== Scenario: 配る物を変えない確認バッチの準備では、まっさらな Windows の試験を走らせない'
  output=$(PATH="$t:$PATH" RUNTIME_TESTS_GH="$fake_gh" GH_RUNS="$t/runs.log" "$0" test-batch 102)
  grep -Fxq 'まっさらな Windows の試験: 走らせない（配る物を変える PR が無い）' <<<"$output"
  [ ! -s "$t/report.log" ] || { echo 'NG: 走らせない確認バッチで受け皿に置いた' >&2; exit 1; }
  # PR の番号が無いときは「配る物を変える PR が無い」と書かず、走らなかったとして受け皿に置く（review/code.md R9）
  output=$("$0" test-batch)
  grep -Fxq 'まっさらな Windows の試験: 走らなかった（確認バッチの PR の番号を読めない）' <<<"$output" \
    || { echo "NG: PR の番号が無いときの行: $output" >&2; exit 1; }
  grep -Fq 'sandbox-install not-run 確認バッチ test-batch 確認バッチの PR の番号を読めない ' "$t/report.log" \
    || { echo 'NG: PR の番号が無いときに受け皿に置かない' >&2; exit 1; }

  echo '== Scenario: まっさらな Windows の試験を起こせなくても、確認バッチの準備は続く'
  [ "$(wc -l <"$t/install.log")" = 2 ]
  fake_gh_fail=$t/gh-fail
  cat >"$fake_gh_fail" <<'EOF'
#!/usr/bin/env bash
exit 1
EOF
  chmod +x "$fake_gh_fail"
  output=; rc=0
  RUNTIME_TESTS_GH="$fake_gh_fail" "$0" test-batch 101 >"$t/failure-output" 2>&1 || rc=$?
  output=$(cat "$t/failure-output")
  [ "$rc" = 0 ]
  grep -Fxq '#101: fresh: 走らなかった（PR の base/head を読めない） / upgrade: 走らなかった（PR の base/head を読めない）' <<<"$output"
  # sandbox-install.sh まで進まずに走らなかったときも受け皿に置く（review/code.md R5）
  grep -Fq 'sandbox-install not-run #101 PR の base/head を読めない ' "$t/report.log" \
    || { echo 'NG: 試験まで進まなかった PR を受け皿に置かない' >&2; exit 1; }
  echo 'OK: sandbox-prs self-test'
}

if [ "$#" -eq 1 ] && [ "$1" = --self-test ]; then
  self_test
  exit 0
fi
[ "$#" -ge 1 ] || usage
tag=$1
shift
# 確認バッチの PR の番号を読めないときは「配る物を変える PR が無い」と書かない（試験が黙って飛ぶ。review/code.md R9）
if [ "$#" -eq 0 ]; then
  echo 'まっさらな Windows の試験: 走らなかった（確認バッチの PR の番号を読めない）'
  report_not_run "確認バッチ $tag" '確認バッチの PR の番号を読めない'
  exit 0
fi

truth=0
for pr in "$@"; do
  result=$(run_pr "$pr") || {
    not_run_pr "$pr" 'sandbox-prs の判定に失敗'
    continue
  }
  if [ -n "$result" ]; then
    echo "$result"
    truth=1
  fi
done
[ "$truth" -eq 1 ] || echo 'まっさらな Windows の試験: 走らせない（配る物を変える PR が無い）'
exit 0
