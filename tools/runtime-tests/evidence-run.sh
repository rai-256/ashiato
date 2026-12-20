#!/usr/bin/env bash
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
gh_command="${RUNTIME_TESTS_GH:-gh}"
git_command="${RUNTIME_TESTS_GIT:-git}"

usage() {
  echo "使い方: $0 <枝の名前> | --self-test" >&2
  exit 2
}

branch_for() {
  case "$1" in
    runtime-check/*) printf '%s\n' "$1" ;;
    ''|*[!A-Za-z0-9._/-]*) return 1 ;;
    *) printf 'runtime-check/%s\n' "$1" ;;
  esac
}

run_evidence() {
  local branch sha run_id status conclusion url failed_stage
  branch="$(branch_for "$1")" || { echo '枝の名前が不正' >&2; return 2; }
  [[ "$branch" != */ && "$branch" != */.* ]] || { echo '枝の名前が不正' >&2; return 2; }
  sha="$($git_command rev-parse HEAD)"
  cleanup() { "$git_command" push origin --delete "$branch" >/dev/null 2>&1 || true; }
  trap cleanup EXIT

  "$git_command" push origin "HEAD:$branch" >/dev/null
  run_id=''
  for _ in $(seq 1 60); do
    run_id="$($gh_command run list --workflow runtime-nightly.yml --branch "$branch" --event push --limit 20 --json databaseId,headSha --jq ".[] | select(.headSha == \"$sha\") | .databaseId" | head -n 1)"
    [[ -n "$run_id" ]] && break
    sleep 10
  done
  [[ -n "$run_id" ]] || { echo 'runtime-nightly.yml の run が現れない' >&2; return 2; }
  set +e
  "$gh_command" run watch "$run_id" --exit-status
  status=$?
  set -e
  read -r url conclusion failed_stage < <(
    "$gh_command" run view "$run_id" --json url,conclusion,jobs \
      --jq '[.url, .conclusion, ([.jobs[] | select(.conclusion == "failure") | .name] | join(","))] | @tsv'
  )
  printf 'url=%s conclusion=%s' "$url" "$conclusion"
  [[ -n "$failed_stage" ]] && printf ' failed-stage=%s' "$failed_stage"
  printf '\n'
  [[ "$status" == 0 && "$conclusion" == success ]] && return 0
  [[ "$conclusion" == failure ]] && return 1
  return 2
}

self_test() {
  echo '証跡の run 用の一時枝名は runtime-check 配下に固定される'
  [[ "$(branch_for smoke)" == runtime-check/smoke ]]
  [[ "$(branch_for runtime-check/smoke)" == runtime-check/smoke ]]
  ! branch_for 'bad name' >/dev/null
  echo 'OK: evidence-run self-test'
}

if [[ "${1:-}" == --self-test && $# == 1 ]]; then
  self_test
elif [[ $# == 1 ]]; then
  run_evidence "$1"
else
  usage
fi
