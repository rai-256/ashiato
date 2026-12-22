#!/usr/bin/env bash
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
gh_command="${RUNTIME_TESTS_GH:-gh}"

usage() {
  echo "使い方: $0 <試験の名前> <failed|not-run> <段の名前> <ログの URL か置き場> | stage <ログ> | --self-test" >&2
  exit 2
}

# 試験のログから、落ちた（走らなかった）段の名前を 1 行で出す（夜間の job が issue の段の名前に渡す。review/code.md R6）。
# 段の行は試験の台本が出す「落ちた（<段>）」「落ちた場面: <段>」「走らなかった（<段>）」「<経路>: 落ちた（<段>）」。
# 最後の 1 行を使い、無ければ「段の名前を回収できない」
stage_from_log() {
  local log=$1 line
  [[ -r "$log" ]] || { echo '段の名前を回収できない'; return 0; }
  line=$(tr -d '\r' <"$log" \
    | grep -E '(落ちた（.*）|落ちた場面: |走らなかった（.*）)' | tail -n 1 || true)
  if [[ -z "$line" ]]; then
    echo '段の名前を回収できない'
    return 0
  fi
  line=${line#*落ちた場面: }
  printf '%s\n' "$line" | sed -E 's/^(.*: )?(落ちた|走らなかった)（(.*)）$/\1\3/' | cut -c1-200
}

report_issue() {
  local test_name=$1 result=$2 stage=$3 log_link=$4
  local result_label title body_file labels existing issue_number

  case "$result" in
    failed) result_label='落ちた' ;;
    not-run) result_label='走らなかった' ;;
    *) usage ;;
  esac
  title="実行時試験: ${test_name} が${result_label}"
  body_file="$(mktemp "${TMPDIR:-/tmp}/ashiato-runtime-report.XXXXXX")"
  trap 'rm -f "$body_file"' RETURN
  cat >"$body_file" <<EOF
試験の名前: $test_name
段の名前: $stage
結果の種類: $result
ログへのリンク: $log_link
EOF

  labels="$($gh_command label list --search '実行時試験' --json name --jq '.[] | select(.name == "実行時試験") | .name')"
  if [[ -z "$labels" ]]; then
    "$gh_command" label create '実行時試験' --color B60205 --description '本番相当の実行時試験'
  fi

  # 同じ試験の名前の開いた issue に追記する。「落ちた」と「走らなかった」は同じ試験の issue に集める（spec。review/code.md R7）
  existing="$($gh_command issue list --state open --label '実行時試験' --json number,title | jq -r --arg name "$test_name" \
    '.[] | select(.title == ("実行時試験: " + $name + " が落ちた") or .title == ("実行時試験: " + $name + " が走らなかった")) | .number')"
  issue_number="$(printf '%s\n' "$existing" | sed -n '1p')"
  if [[ -n "$issue_number" ]]; then
    "$gh_command" issue comment "$issue_number" --body-file "$body_file"
  else
    "$gh_command" issue create --title "$title" --label '依頼' --label '寝かせ中' --label '実行時試験' --body-file "$body_file"
  fi
}

refute() { if "$@"; then echo "NG: 起きてはいけないことが起きた: $*" >&2; exit 1; fi; }

report_self_test() {
  local work fake_bin calls state output body_lines rc log_file
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-runtime-report-self.XXXXXX")"
  trap 'rm -rf "$work"' RETURN
  fake_bin="$work/bin"
  calls="$work/calls"
  state="$work/state"
  mkdir -p "$fake_bin"
  : >"$calls"

  cat >"$fake_bin/gh" <<'EOF'
#!/usr/bin/env bash
set -Eeuo pipefail
printf '%s\n' "$*" >>"${REPORT_FAKE_CALLS:?}"
state="${REPORT_FAKE_STATE:?}"
case "$1 $2" in
  'label list')
    if [[ -e "$state/label" ]]; then
      printf '%s\n' '実行時試験'
    fi
    ;;
  'label create')
    mkdir -p "$state"
    : >"$state/label"
    ;;
  'issue list')
    if [[ -e "$state/issue" ]]; then
      printf '[{"number":42,"title":"実行時試験: 夜間の試験 が落ちた"},{"number":99,"title":"別の試験"}]\n'
    fi
    ;;
  'issue create')
    mkdir -p "$state"
    : >"$state/issue"
    while (($#)); do
      if [[ "$1" == --body-file ]]; then
        cp "$2" "$state/body-create"
        shift 2
      else
        shift
      fi
    done
    ;;
  'issue comment')
    while (($#)); do
      if [[ "$1" == --body-file ]]; then
        cp "$2" "$state/body-comment"
        shift 2
      else
        shift
      fi
    done
    ;;
esac
EOF
  chmod +x "$fake_bin/gh"
  log_file="$work/log.txt"
  printf 'record-secret\nログの本文\n' >"$log_file"

  echo '== Scenario: 夜間の試験が落ちると、受け皿に issue が開く'
  (PATH="$fake_bin:$PATH" REPORT_FAKE_CALLS="$calls" REPORT_FAKE_STATE="$state" \
    RUNTIME_TESTS_GH=gh report_issue '夜間の試験' failed 'Windows' "$log_file")
  grep -q 'label create 実行時試験' "$calls"
  grep -q 'issue create' "$calls"
  [[ "$(wc -l <"$state/body-create")" == 4 ]]
  grep -Fxq '試験の名前: 夜間の試験' "$state/body-create"
  grep -Fxq '段の名前: Windows' "$state/body-create"
  grep -Fxq '結果の種類: failed' "$state/body-create"
  grep -Fxq "ログへのリンク: $log_file" "$state/body-create"
  refute grep -q 'record-secret\|ログの本文' "$state/body-create"

  echo '== Scenario: 同じ試験がまた落ちると、開いた issue に追記する'
  (PATH="$fake_bin:$PATH" REPORT_FAKE_CALLS="$calls" REPORT_FAKE_STATE="$state" \
    RUNTIME_TESTS_GH=gh report_issue '夜間の試験' failed 'Windows' 'https://logs.example/two')
  [[ "$(grep -c '^issue create' "$calls")" == 1 ]]
  grep -Fxq 'issue list --state open --label 実行時試験 --json number,title' "$calls"
  grep -q '^issue comment 42 ' "$calls"

  echo '== Scenario: 受け皿の issue の本文に、記録の値を書かない'
  [[ "$(wc -l <"$state/body-comment")" == 4 ]]
  refute grep -q 'record-secret\|ログの本文' "$state/body-comment"

  # 「落ちた」の issue が開いている試験が「走らなかった」も、同じ issue に追記する（review/code.md R7）
  : >"$calls"
  (PATH="$fake_bin:$PATH" REPORT_FAKE_CALLS="$calls" REPORT_FAKE_STATE="$state" \
    RUNTIME_TESTS_GH=gh report_issue '夜間の試験' not-run 'Windows' 'https://logs.example/three')
  refute grep -q '^issue create' "$calls"
  grep -q '^issue comment 42 ' "$calls"
  grep -Fxq '結果の種類: not-run' "$state/body-comment"
  # 名前の違う試験（前方が同じでも）には追記しない
  : >"$calls"
  (PATH="$fake_bin:$PATH" REPORT_FAKE_CALLS="$calls" REPORT_FAKE_STATE="$state" \
    RUNTIME_TESTS_GH=gh report_issue '夜間の' failed 'Windows' 'https://logs.example/four')
  grep -q '^issue create' "$calls"
  refute grep -q '^issue comment' "$calls"
  # 試験のログから段の名前を拾う（review/code.md R6）
  printf '件数=290000\n落ちた（MainActivity が Input dispatching timed out で応答しない）\n試験の rc=1\n' >"$work/log1"
  [[ "$(stage_from_log "$work/log1")" == 'MainActivity が Input dispatching timed out で応答しない' ]]
  printf '== 場面: x\n落ちた場面: 数分おいて起こしても記録が続き（送り始めない）\n' >"$work/log2"
  [[ "$(stage_from_log "$work/log2")" == '数分おいて起こしても記録が続き（送り始めない）' ]]
  printf 'fresh: 通った\r\nupgrade: 落ちた（更新する段）\r\n' >"$work/log3"
  [[ "$(stage_from_log "$work/log3")" == 'upgrade: 更新する段' ]]
  printf 'ok\n' >"$work/log4"
  [[ "$(stage_from_log "$work/log4")" == '段の名前を回収できない' ]]
  [[ "$(stage_from_log "$work/absent")" == '段の名前を回収できない' ]]
  echo 'OK: report self-test'
}

if [[ "${1:-}" == --self-test && $# == 1 ]]; then
  report_self_test
elif [[ "${1:-}" == stage && $# == 2 ]]; then
  stage_from_log "$2"
elif [[ $# == 4 ]]; then
  report_issue "$@"
else
  usage
fi
