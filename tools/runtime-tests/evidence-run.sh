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
  local branch sha run_id status conclusion url failed_stage failed_ids job scenes
  branch="$(branch_for "$1")" || { echo '枝の名前が不正' >&2; return 2; }
  [[ "$branch" != */ && "$branch" != */.* ]] || { echo '枝の名前が不正' >&2; return 2; }
  sha="$($git_command rev-parse HEAD)"

  # 同じ名前の枝が先にあれば push しない。先にある枝の子孫の commit なら push は早送りで通り、終わりにその枝を
  # 消してしまう（並走するセッションの枝を消す。review/code.md R35）。ls-remote は無ければ 2、あれば 0 を返す
  local remote_rc=0
  "$git_command" ls-remote --exit-code origin "refs/heads/$branch" >/dev/null 2>&1 || remote_rc=$?
  if [[ "$remote_rc" != 2 ]]; then
    if [[ "$remote_rc" == 0 ]]; then
      echo "同じ名前の枝が先にある（$branch。別の名前で）" >&2
    else
      echo "枝があるかを確かめられない（$branch。git ls-remote rc=$remote_rc）" >&2
    fi
    return 2
  fi
  # 消す印は push が通った後に置く（同じ名前の枝が先にあって push が断られたとき、その枝を消さない。review/code.md R30）
  "$git_command" push origin "HEAD:$branch" >/dev/null || {
    echo "枝を push できない（$branch。同じ名前の枝が先にあれば別の名前で）" >&2
    return 2
  }
  evidence_branch="$branch"
  trap cleanup_branch EXIT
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
  read -r url conclusion failed_stage failed_ids < <(
    "$gh_command" run view "$run_id" --json url,conclusion,jobs \
      --jq '[.url, .conclusion, ([.jobs[] | select(.conclusion == "failure") | .name] | join(",")), ([.jobs[] | select(.conclusion == "failure") | .databaseId] | join(","))] | @tsv'
  )
  printf 'url=%s conclusion=%s' "$url" "$conclusion"
  [[ -n "$failed_stage" ]] && printf ' failed-stage=%s' "$failed_stage"
  printf '\n'
  # 落ちた場面は job のログから抜く（試験の step は continue-on-error なので --log-failed には出ない）
  for job in ${failed_ids//,/ }; do
    scenes="$("$gh_command" run view "$run_id" --job "$job" --log | grep -oE '(落ちた場面: |落ちた（|走らなかった（).*' | awk '!seen[$0]++')" || scenes=''
    if [[ -z "$scenes" ]]; then
      echo "failed-scene: （job $job のログから場面の行を取れない）"
    else
      sed 's/^/failed-scene: /' <<<"$scenes"
    fi
  done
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
[[ "$1" == ls-remote && "${4:-}" == refs/heads/runtime-check/existing ]] && exit 0
[[ "$1" == ls-remote ]] && exit 2
[[ "$1 ${3:-}" == "push HEAD:runtime-check/taken" ]] && exit 1
exit 0
FAKE
  cat >"$work/gh" <<'FAKE'
#!/usr/bin/env bash
echo "gh $*" >>"$FAKE_LOG"
case "$*" in
  *--workflow*) echo 'HTTP 404: workflow not found on the default branch' >&2; exit 1 ;;
  'run list'*) echo 42 ;;
  'run watch'*) exit 1 ;;
  'run view 42 --job 7 --log') printf 'crash-restart\ttest\t2026-12-22T00:00:00Z == 場面: 場面A\ncrash-restart\ttest\t2026-12-22T00:00:01Z 落ちた場面: 場面B（欠けか重複）\n' ;;
  'run view'*) printf 'https://example.invalid/runs/42\tfailure\tcrash-restart\t7\n' ;;
esac
FAKE
  chmod +x "$work/git" "$work/gh"
  set +e
  out="$(FAKE_LOG="$work/log" RUNTIME_TESTS_GIT="$work/git" RUNTIME_TESTS_GH="$work/gh" "$0" smoke 2>&1)"
  rc=$?
  set -e
  [[ "$rc" == 1 ]] || { echo "NG: 落ちた run の rc が $rc（1 のはず）: $out" >&2; return 1; }
  grep -q 'conclusion=failure failed-stage=crash-restart' <<<"$out" || { echo "NG: 結論の行が無い: $out" >&2; return 1; }
  grep -qx 'failed-scene: 落ちた場面: 場面B（欠けか重複）' <<<"$out" || { echo "NG: 落ちた場面が出ない: $out" >&2; return 1; }
  grep -q 'push origin --delete runtime-check/smoke' "$work/log" || { echo 'NG: 一時枝を消していない' >&2; return 1; }
  ! grep -q -- '--workflow' "$work/log" || { echo 'NG: --workflow で引いている' >&2; return 1; }
  echo '同じ名前の枝が先にあって push が断られたら、走らなかったにしてその枝を消さない'
  : >"$work/log"
  set +e
  out="$(FAKE_LOG="$work/log" RUNTIME_TESTS_GIT="$work/git" RUNTIME_TESTS_GH="$work/gh" "$0" taken 2>&1)"
  rc=$?
  set -e
  [[ "$rc" == 2 ]] || { echo "NG: push が断られたときの rc が $rc（2 のはず）: $out" >&2; return 1; }
  ! grep -q -- '--delete' "$work/log" || { echo 'NG: 先にあった枝を消した' >&2; return 1; }
  echo '同じ名前の枝が先にあれば、push が早送りで通る場合でも push せず、その枝を消さない'
  : >"$work/log"
  set +e
  out="$(FAKE_LOG="$work/log" RUNTIME_TESTS_GIT="$work/git" RUNTIME_TESTS_GH="$work/gh" "$0" existing 2>&1)"
  rc=$?
  set -e
  [[ "$rc" == 2 ]] || { echo "NG: 先に枝があるときの rc が $rc（2 のはず）: $out" >&2; return 1; }
  ! grep -q 'git push' "$work/log" || { echo 'NG: 先に枝があるのに push した' >&2; return 1; }
  echo 'OK: evidence-run self-test'
}

if [[ "${1:-}" == --self-test && $# == 1 ]]; then
  self_test
elif [[ $# == 1 ]]; then
  run_evidence "$1"
else
  usage
fi
