#!/usr/bin/env bash
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
xfail_file="${RUNTIME_TESTS_XFAIL_FILE:-$root/tools/runtime-tests/xfail.txt}"

usage() {
  echo "使い方: $0 apply <試験の名前> <rc> | list | --check | --self-test" >&2
  exit 2
}

entry_for() {
  local test_name=$1 name issue kind
  while IFS=$'\t' read -r name issue kind || [[ -n "$name" ]]; do
    [[ "$name" == "$test_name" ]] || continue
    [[ "$issue" =~ ^#[0-9]+$ ]] || continue
    [[ -z "$kind" || "$kind" == flaky ]] || continue
    printf '%s\t%s\n' "${issue#\#}" "$kind"
    return 0
  done <"$xfail_file"
  return 1
}

apply_xfail() {
  local test_name=$1 rc=$2 entry issue kind
  entry="$(entry_for "$test_name" || true)"
  if [[ -z "$entry" ]]; then
    return "$rc"
  fi
  IFS=$'\t' read -r issue kind <<<"$entry"
  case "$rc" in
    1)
      echo "既知の失敗 #$issue: $test_name"
      return 0
      ;;
    0)
      if [[ "$kind" == flaky ]]; then
        echo "再現しなかった（#$issue は開いたまま）: $test_name"
        return 0
      fi
      echo "印が残っている: $test_name (#$issue)" >&2
      return 1
      ;;
    *)
      return "$rc"
      ;;
  esac
}

list_xfails() {
  echo '| 試験の名前 | issue | 種類 |'
  echo '| --- | --- | --- |'
  local name issue kind type
  while IFS=$'\t' read -r name issue kind || [[ -n "$name" ]]; do
    [[ -n "$name" ]] || continue
    [[ "$issue" =~ ^#[0-9]+$ ]] || continue
    if [[ "$kind" == flaky ]]; then
      type='揺れる'
    else
      type='ふつう'
    fi
    printf '| %s | %s | %s |\n' "$name" "$issue" "$type"
  done <"$xfail_file"
}

check_xfails() {
  local line name issue kind extra bad=0
  while IFS= read -r line || [[ -n "$line" ]]; do
    [[ -n "$line" ]] || continue
    name=''; issue=''; kind=''; extra=''
    IFS=$'\t' read -r name issue kind extra <<<"$line"
    if [[ -z "$name" || ! "$issue" =~ ^#[0-9]+$ || ( -n "$kind" && "$kind" != flaky ) || -n "$extra" ]]; then
      echo "$line"
      bad=1
    fi
  done <"$xfail_file"
  return "$bad"
}

xfail_self_test() {
  local work output rc
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-runtime-xfail-self.XXXXXX")"
  trap 'rm -rf "$work"' RETURN
  printf '落ちる試験\t#123\n通る試験\t#456\n' >"$work/xfail.txt"

  echo '== Scenario: 印の付いた試験が落ちても、全体は通り、印の一覧が出る'
  output="$work/list"
  RUNTIME_TESTS_XFAIL_FILE="$work/xfail.txt" "$0" list >"$output"
  grep -Fq '| 落ちる試験 | #123 |' "$output"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/xfail.txt" "$0" apply '落ちる試験' 1 || rc=$?
  [[ "$rc" == 0 ]]

  echo '== Scenario: 印の付いた試験が通ってしまえば、落とす'
  output="$work/stale"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/xfail.txt" "$0" apply '通る試験' 0 >"$output" 2>&1 || rc=$?
  [[ "$rc" == 1 ]]
  grep -Fq '印が残っている: 通る試験' "$output"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/xfail.txt" "$0" apply '通る試験' 2 >/dev/null 2>&1 || rc=$?
  [[ "$rc" == 2 ]]
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/xfail.txt" "$0" apply '通る試験' 3 >/dev/null 2>&1 || rc=$?
  [[ "$rc" == 3 ]]

  output="$work/unmarked"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/xfail.txt" "$0" apply '印の無い試験' 0 >"$output" 2>&1 || rc=$?
  [[ "$rc" == 0 ]]
  [[ ! -s "$output" ]]
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/xfail.txt" "$0" apply '印の無い試験' 1 >"$output" 2>&1 || rc=$?
  [[ "$rc" == 1 ]]
  [[ ! -s "$output" ]]

  echo '== Scenario: issue の番号の無い印は、表の検査が落とす'
  printf '番号の無い試験\t#\n' >>"$work/xfail.txt"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/xfail.txt" "$0" --check >"$work/check" || rc=$?
  [[ "$rc" == 1 ]]
  grep -Fxq $'番号の無い試験\t#' "$work/check"

  echo '== Scenario: 揺れる印の付いた試験が通っても、全体は通り、不具合は開いたまま残る'
  printf '揺れる試験\t#789\tflaky\n' >"$work/flaky.txt"
  output="$work/flaky-list"
  RUNTIME_TESTS_XFAIL_FILE="$work/flaky.txt" "$0" list >"$output"
  grep -Fq '| 揺れる試験 | #789 | 揺れる |' "$output"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/flaky.txt" "$0" apply '揺れる試験' 1 >"$work/flaky-fail" || rc=$?
  [[ "$rc" == 0 ]]
  grep -Fq '既知の失敗 #789: 揺れる試験' "$work/flaky-fail"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/flaky.txt" "$0" apply '揺れる試験' 0 >"$work/flaky-pass" || rc=$?
  [[ "$rc" == 0 ]]
  grep -Fq '再現しなかった（#789 は開いたまま）: 揺れる試験' "$work/flaky-pass"
  printf '種類が不明な試験\t#999\tunknown\n' >>"$work/flaky.txt"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/flaky.txt" "$0" --check >"$work/flaky-check" || rc=$?
  [[ "$rc" == 1 ]]
  grep -Fxq $'種類が不明な試験\t#999\tunknown' "$work/flaky-check"
  echo 'OK: xfail self-test'
}

case "${1:-}" in
  apply) [[ $# == 3 ]] || usage; apply_xfail "$2" "$3" ;;
  list) [[ $# == 1 ]] || usage; list_xfails ;;
  --check) [[ $# == 1 ]] || usage; check_xfails ;;
  --self-test) [[ $# == 1 ]] || usage; xfail_self_test ;;
  *) usage ;;
esac
