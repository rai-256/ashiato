#!/usr/bin/env bash
# CH46 D6: 確認バッチに入る PR の配布物を、PR ごとに Windows Sandbox で確かめる。
set -Eeuo pipefail

root=${RUNTIME_TESTS_ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}
changes=${RUNTIME_TESTS_CHANGES:-$root/tools/release/changes.sh}
installer=${RUNTIME_TESTS_SANDBOX_INSTALL:-$root/tools/runtime-tests/sandbox-install.sh}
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

download_zips() {
  local g=$1 commit=$2 dest=$3 run
  run=$("$g" run list --commit "$commit" --json databaseId,conclusion \
    --jq '.[] | select(.conclusion == "success") | .databaseId' | head -n 1) || return 1
  [ -n "$run" ] || return 1
  mkdir -p "$dest"
  "$g" run download "$run" --name package-windows-release --dir "$dest" >/dev/null || return 1
  compgen -G "$dest/ashiato-server-*-windows-x86_64.zip" >/dev/null || return 1
  compgen -G "$dest/ashiato-collector-windows-*.zip" >/dev/null
}

run_pr() {
  local pr=$1 info base head files zips output rc fresh upgrade g
  g=$(gh_bin)
  info=$("$g" pr view "$pr" --json baseRefOid,headRefOid) || {
    printf '#%s: %s\n' "$pr" "$(no_run_line 'PR の base/head を読めない')"
    return 0
  }
  base=$(jq -er '.baseRefOid' <<<"$info") || {
    printf '#%s: %s\n' "$pr" "$(no_run_line 'PR の base を読めない')"
    return 0
  }
  head=$(jq -er '.headRefOid' <<<"$info") || {
    printf '#%s: %s\n' "$pr" "$(no_run_line 'PR の head を読めない')"
    return 0
  }
  files=$(cd "$root" && git diff --name-only "$base...$head") || {
    printf '#%s: %s\n' "$pr" "$(no_run_line 'PR の差分を読めない')"
    return 0
  }
  if ! printf '%s\n' "$files" | "$changes" code >/dev/null; then
    return 0
  fi

  zips=$(mktemp -d "$tmp_root/ashiato-sandbox-pr.XXXXXX")
  if ! download_zips "$g" "$head" "$zips"; then
    printf '#%s: %s\n' "$pr" "$(no_run_line 'CI の package-windows-release を取れない')"
    rm -rf "$zips"
    return 0
  fi
  output=; rc=0
  output=$("$installer" --no-report --path both --zips "$zips" --commit "$head" 2>&1) || rc=$?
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
  cat >"$fake_gh" <<'EOF'
#!/usr/bin/env bash
set -eu
if [ "$1" = pr ] && [ "$2" = view ]; then
  case "$3" in
    101|103) printf '{"baseRefOid":"base-%s","headRefOid":"head-%s"}\n' "$3" "$3" ;;
    102) printf '{"baseRefOid":"base-102","headRefOid":"head-102"}\n' ;;
  esac
elif [ "$1" = run ] && [ "$2" = list ]; then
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
  output=; rc=0
  PATH="$t:$PATH" RUNTIME_TESTS_GH="$fake_gh" RUNTIME_TESTS_SANDBOX_INSTALL="$fake_install" \
    INSTALL_LOG="$t/install.log" "$0" test-batch 101 102 103 >"$t/output" 2>&1 || rc=$?
  output=$(cat "$t/output")
  [ "$rc" = 0 ]
  grep -Fq '#101: fresh: 通った / upgrade: 走らなかった（前の版を取れない）' <<<"$output"
  grep -Fq '#103: fresh: 通った / upgrade: 走らなかった（前の版を取れない）' <<<"$output"
  [ "$(wc -l <"$t/install.log")" = 2 ]
  grep -Fq -- '--commit head-101' "$t/install.log"
  grep -Fq -- '--commit head-103' "$t/install.log"

  echo '== Scenario: 配る物を変えない確認バッチの準備では、まっさらな Windows の試験を走らせない'
  output=$(PATH="$t:$PATH" RUNTIME_TESTS_GH="$fake_gh" "$0" test-batch 102)
  grep -Fxq 'まっさらな Windows の試験: 走らせない（配る物を変える PR が無い）' <<<"$output"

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
  echo 'OK: sandbox-prs self-test'
}

if [ "$#" -eq 1 ] && [ "$1" = --self-test ]; then
  self_test
  exit 0
fi
[ "$#" -ge 1 ] || usage
tag=$1
shift
[ "$#" -gt 0 ] || { echo 'まっさらな Windows の試験: 走らせない（配る物を変える PR が無い）'; exit 0; }

truth=0
for pr in "$@"; do
  result=$(run_pr "$pr") || {
    echo "#$pr: $(no_run_line 'sandbox-prs の判定に失敗')"
    continue
  }
  if [ -n "$result" ]; then
    echo "$result"
    truth=1
  fi
done
[ "$truth" -eq 1 ] || echo 'まっさらな Windows の試験: 走らせない（配る物を変える PR が無い）'
exit 0
