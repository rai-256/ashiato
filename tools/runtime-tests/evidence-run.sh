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

# 消す枝はスクリプトの終わり（EXIT）に読むので、関数の local にしない（local だと trap の時に消えていて枝が残る）
evidence_branch=''
cleanup_branch() {
  [[ -n "$evidence_branch" ]] || return 0
  "$git_command" push origin --delete "$evidence_branch" >/dev/null 2>&1 || true
}

run_evidence() {
  local branch sha run_id status conclusion url failed_stage
  branch="$(branch_for "$1")" || { echo '枝の名前が不正' >&2; return 2; }
  [[ "$branch" != */ && "$branch" != */.* ]] || { echo '枝の名前が不正' >&2; return 2; }
  sha="$($git_command rev-parse HEAD)"
  evidence_branch="$branch"
  trap cleanup_branch EXIT

  "$git_command" push origin "HEAD:$branch" >/dev/null
  run_id=''
  for _ in $(seq 1 60); do
    # --workflow は既定の枝にある workflow しか引けない（main に無い間は 404）。workflow の name で絞る
    run_id="$($gh_command run list --branch "$branch" --event push --limit 20 --json databaseId,headSha,workflowName --jq ".[] | select(.headSha == \"$sha\" and .workflowName == \"runtime-nightly\") | .databaseId" | head -n 1)"
    [[ -n "$run_id" ]] && break
    sleep 10
  done
  [[ -n "$run_id" ]] || { echo 'runtime-nightly.yml の run が現れない' >&2; return 2; }
  set +e
  # 既定の 3 秒ごとでは、証跡の run を並べて見張ると API の上限に当たる（2026-12-22 実測）
  "$gh_command" run watch "$run_id" --exit-status --interval 30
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

  echo '既定の枝に無い workflow の run を見つけ、終わったら一時枝を消す'
  local work out rc
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-runtime-evidence-self.XXXXXX")"
  trap 'rm -rf "$work"' RETURN
  cat >"$work/git" <<'FAKE'
#!/usr/bin/env bash
echo "git $*" >>"$FAKE_LOG"
[[ "$1" == rev-parse ]] && echo abc123
exit 0
FAKE
  cat >"$work/gh" <<'FAKE'
#!/usr/bin/env bash
echo "gh $*" >>"$FAKE_LOG"
case "$*" in
  *--workflow*) echo 'HTTP 404: workflow not found on the default branch' >&2; exit 1 ;;
  'run list'*) echo 42 ;;
  'run watch'*) exit 1 ;;
  'run view'*) printf 'https://example.invalid/runs/42\tfailure\tcrash-restart\n' ;;
esac
FAKE
  chmod +x "$work/git" "$work/gh"
  set +e
  out="$(FAKE_LOG="$work/log" RUNTIME_TESTS_GIT="$work/git" RUNTIME_TESTS_GH="$work/gh" "$0" smoke 2>&1)"
  rc=$?
  set -e
  [[ "$rc" == 1 ]] || { echo "NG: 落ちた run の rc が $rc（1 のはず）: $out" >&2; return 1; }
  grep -q 'conclusion=failure failed-stage=crash-restart' <<<"$out" || { echo "NG: 結論の行が無い: $out" >&2; return 1; }
  grep -q 'push origin --delete runtime-check/smoke' "$work/log" || { echo 'NG: 一時枝を消していない' >&2; return 1; }
  ! grep -q -- '--workflow' "$work/log" || { echo 'NG: --workflow で引いている' >&2; return 1; }
  echo 'OK: evidence-run self-test'
}

if [[ "${1:-}" == --self-test && $# == 1 ]]; then
  self_test
elif [[ $# == 1 ]]; then
  run_evidence "$1"
else
  usage
fi
