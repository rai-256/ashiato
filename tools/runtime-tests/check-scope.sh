#!/usr/bin/env bash
# CH46: この change の差分に製品のコードが無いことを確かめる（tasks.md 11.1 の 1 つ目の検証と同じ比べ方）。
# 引数なしの実行は CH46 のブランチ専用。CI では --self-test だけを走らせる（後の変更は製品のコードを直すため）。
set -Eeuo pipefail

script=$(readlink -f "${BASH_SOURCE[0]}")
root=$(cd "$(dirname "$script")/../.." && pwd)

check_scope() {
  local repo=$1 base diff out
  base=$(git -C "$repo" merge-base origin/main HEAD) || { echo 'origin/main との共通の祖先が分からない' >&2; return 2; }
  diff=$(git -C "$repo" diff --name-only "$base" -- crates collector-android/app/src/main web/src migrations) || return 2
  out=$(grep -vE '^crates/[^/]+/(examples|tests)/|_tests\.rs$|^$' <<<"$diff" || true)
  [ -z "$out" ] || { echo "製品のコードに差分: $out"; return 1; }
  check_guard_lines "$repo" "$base"
}

# 既にある試験のスクリプト（install-check.sh・soak-install.sh）は、本番の守りを読み込む行のほかに差分が無い
# （tasks 2.1 の 3 つ目の検証と同じ比べ方。review/code.md R4）
check_guard_lines() {
  local repo=$1 base=$2 d
  d=$(git -C "$repo" diff -U0 "$base" -- tools/release/install-check.sh tools/release/soak-install.sh | grep -E '^[-+][^-+]' || true)
  if grep -qE '^-' <<<"$d"; then echo "既にある試験のスクリプトから消した行: $(grep -E '^-' <<<"$d" | head -n 3)"; return 1; fi
  if [ -n "$(grep -vE 'runtime-tests/guard\.sh|runtime_guard' <<<"$d" | sed '/^$/d')" ]; then
    echo "既にある試験のスクリプトに、守りのほかの行: $(grep -vE 'runtime-tests/guard\.sh|runtime_guard' <<<"$d" | head -n 3)"
    return 1
  fi
}

self_test() (
  t=$(mktemp -d)
  trap 'rm -rf "$t"' EXIT
  g() { git -C "$t" -c user.name=t -c user.email=t@example.invalid -c core.hooksPath=/dev/null "$@"; }
  expect() {
    local want=$1 path=$2 rc=0
    g reset -q --hard origin/main
    mkdir -p "$t/$(dirname "$path")"; echo x >"$t/$path"; g add "$path"; g commit -qm change
    check_scope "$t" >/dev/null 2>&1 || rc=$?
    [ "$rc" = "$want" ] || { echo "自己試験に失敗: $path は rc=$want のはずが rc=$rc" >&2; exit 1; }
  }
  g init -q
  g commit -q --allow-empty -m base
  g update-ref refs/remotes/origin/main HEAD

  echo '== Scenario: この change の差分に、製品のコードが無い'
  for path in crates/server/src/lib.rs collector-android/app/src/main/A.kt web/src/App.tsx migrations/ORDER; do
    expect 1 "$path"
  done
  for path in crates/server/src/a_tests.rs crates/collector-windows/examples/a.rs docs/testing.md; do
    expect 0 "$path"
  done

  echo '== Scenario: 既にある試験のスクリプトは、本番の守りを読み込む行のほかに差分が無い'
  g reset -q --hard origin/main
  mkdir -p "$t/tools/release"; printf 'set -e\necho check\n' >"$t/tools/release/install-check.sh"
  g add tools/release/install-check.sh; g commit -qm script; g update-ref refs/remotes/origin/main HEAD
  guard_case() {
    local want=$1 text=$2 rc=0
    g reset -q --hard origin/main
    printf '%b' "$text" >"$t/tools/release/install-check.sh"; g add tools/release/install-check.sh; g commit -qm change
    check_scope "$t" >/dev/null 2>&1 || rc=$?
    [ "$rc" = "$want" ] || { echo "自己試験に失敗: 守りの行の比べ方（$text）は rc=$want のはずが rc=$rc" >&2; exit 1; }
  }
  guard_case 0 'set -e\n. tools/runtime-tests/guard.sh\nruntime_guard || exit $?\necho check\n'
  guard_case 1 'set -e\n. tools/runtime-tests/guard.sh\nruntime_guard || exit $?\necho changed\n'
  guard_case 1 'set -e\n'
  guard_case 1 'set -e\necho check\necho extra\n'
  g update-ref -d refs/remotes/origin/main
  rc=0; check_scope "$t" >/dev/null 2>&1 || rc=$?
  [ "$rc" = 2 ] || { echo "自己試験に失敗: 比べる先が無いのに rc=$rc" >&2; exit 1; }
)

case "$#:${1:-}" in
  0:) check_scope "$root" ;;
  1:--self-test) self_test ;;
  *) echo "使い方: $0 [--self-test]" >&2; exit 2 ;;
esac
