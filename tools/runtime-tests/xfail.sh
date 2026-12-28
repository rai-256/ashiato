#!/usr/bin/env bash
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
xfail_file="${RUNTIME_TESTS_XFAIL_FILE:-$root/tools/runtime-tests/xfail.txt}"

usage() {
  echo "使い方: $0 apply <試験の名前> <rc> [<落ちた段>] | list | --check | --self-test" >&2
  exit 2
}

# 4 つ目の欄（受ける落ち方）があれば、印はその語を含む段で落ちたときだけ受ける。ほかの段で落ちたら
# 印があっても落とす（印の付いた不具合の陰で、別の不具合を見逃さない。design D20（仮）・review/code.md R2）
entry_for() {
  local test_name=$1 name issue kind accepts
  while IFS=$'\t' read -r name issue kind accepts || [[ -n "$name" ]]; do
    [[ "$name" == "$test_name" ]] || continue
    [[ "$issue" =~ ^#[0-9]+$ ]] || continue
    [[ -z "$kind" || "$kind" == flaky ]] || continue
    printf '%s\t%s\t%s\n' "${issue#\#}" "${kind:--}" "$accepts"
    return 0
  done <"$xfail_file"
  return 1
}

apply_xfail() {
  local test_name=$1 rc=$2 stage=${3:-} entry issue kind accepts
  entry="$(entry_for "$test_name" || true)"
  if [[ -z "$entry" ]]; then
    return "$rc"
  fi
  IFS=$'\t' read -r issue kind accepts <<<"$entry"
  [[ "$kind" != - ]] || kind=''
  case "$rc" in
    1)
      if [[ -n "$accepts" && "$stage" != *"$accepts"* ]]; then
        echo "印の受けない落ち方: $test_name（#$issue が受けるのは「$accepts」だけ。落ちた段: ${stage:-不明}）" >&2
        return 1
      fi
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
  echo '| 試験の名前 | issue | 種類 | 受ける落ち方 |'
  echo '| --- | --- | --- | --- |'
  local name issue kind type accepts
  while IFS=$'\t' read -r name issue kind accepts || [[ -n "$name" ]]; do
    [[ -n "$name" ]] || continue
    [[ "$issue" =~ ^#[0-9]+$ ]] || continue
    if [[ "$kind" == flaky ]]; then
      type='揺れる'
    else
      type='ふつう'
    fi
    # 受ける落ち方の無い印は、どの段の落ちも受ける（review/code.md R29）。欄の `|` は表を崩すので逃がす（R36）
    accepts=${accepts:-（どの段でも）}
    printf '| %s | %s | %s | %s |\n' "${name//|/\\|}" "$issue" "$type" "${accepts//|/\\|}"
  done <"$xfail_file"
}

check_xfails() {
  local line name issue kind accepts extra bad=0
  while IFS= read -r line || [[ -n "$line" ]]; do
    [[ -n "$line" ]] || continue
    name=''; issue=''; kind=''; accepts=''; extra=''
    IFS=$'\t' read -r name issue kind accepts extra <<<"$line"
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
  grep -Fq '| 落ちる試験 | #123 | ふつう | （どの段でも） |' "$output"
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

  echo '== Scenario: 落ち方を限った印は、ほかの段で落ちた試験を通さない'
  # 受ける落ち方のある印は、その段で落ちたときだけ受け、ほかの段の落ちは印があっても落とす（review/code.md R2）
  printf '段の決まった試験\t#321\tflaky\tInput dispatching timed out\n' >"$work/accepts.txt"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/accepts.txt" "$0" --check >/dev/null || rc=$?
  [[ "$rc" == 0 ]]
  RUNTIME_TESTS_XFAIL_FILE="$work/accepts.txt" "$0" list >"$work/accepts-list"
  grep -Fq '| 段の決まった試験 | #321 | 揺れる | Input dispatching timed out |' "$work/accepts-list"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/accepts.txt" "$0" apply '段の決まった試験' 1 \
    'MainActivity が Input dispatching timed out で応答しない' >"$work/accepts-ok" || rc=$?
  [[ "$rc" == 0 ]]
  grep -Fq '既知の失敗 #321: 段の決まった試験' "$work/accepts-ok"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/accepts.txt" "$0" apply '段の決まった試験' 1 \
    '携帯の未送信の件数または捨てた件数が期待と違う' >"$work/accepts-ng" 2>&1 || rc=$?
  [[ "$rc" == 1 ]]
  grep -Fq '印の受けない落ち方: 段の決まった試験' "$work/accepts-ng"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/accepts.txt" "$0" apply '段の決まった試験' 1 >/dev/null 2>&1 || rc=$?
  [[ "$rc" == 1 ]]
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$work/accepts.txt" "$0" apply '段の決まった試験' 0 >/dev/null || rc=$?
  [[ "$rc" == 0 ]]
  # 欄に `|` があっても表の列は 4 つのまま（review/code.md R36）
  printf '縦棒の試験\t#322\tflaky\ta|b\n' >"$work/pipe.txt"
  RUNTIME_TESTS_XFAIL_FILE="$work/pipe.txt" "$0" list >"$work/pipe-list"
  grep -Fxq '| 縦棒の試験 | #322 | 揺れる | a\|b |' "$work/pipe-list"
  echo 'OK: xfail self-test'
}

case "${1:-}" in
  apply) [[ $# == 3 || $# == 4 ]] || usage; apply_xfail "$2" "$3" "${4:-}" ;;
  list) [[ $# == 1 ]] || usage; list_xfails ;;
  --check) [[ $# == 1 ]] || usage; check_xfails ;;
  --self-test) [[ $# == 1 ]] || usage; xfail_self_test ;;
  *) usage ;;
esac
