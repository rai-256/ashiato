#!/usr/bin/env bash
set -Eeuo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)

die() {
  echo "check-workflow: $*" >&2
  exit 1
}

check_workflow() {
  local workflow=$1
  [[ -f "$workflow" ]] || die "workflow が無い: $workflow"

  grep -Fqx 'name: runtime-nightly' "$workflow" || die 'workflow 名が違う'
  grep -Fqx '    - cron: "0 16 * * *"' "$workflow" || die 'schedule の cron が違う'
  grep -Fqx '  pull_request:' "$workflow" || die 'pull_request の起動が無い'
  grep -Fqx '      - tools/runtime-tests/**' "$workflow" || die 'pull_request の tools/runtime-tests/** が無い'
  grep -Fqx '      - .github/workflows/runtime-nightly.yml' "$workflow" || die 'pull_request の workflow path が無い'
  grep -Fqx '  push:' "$workflow" || die 'push の起動が無い'
  grep -Fqx '      - runtime-check/**' "$workflow" || die 'push の branch が違う'
  grep -Fqx '  contents: read' "$workflow" || die 'contents: read が無い'

  for job in volume-pc volume-android crash-restart issues; do
    grep -Eq "^  ${job}:$" "$workflow" || die "job が無い: $job"
  done
  grep -Fq 'runs-on: ubuntu-24.04' "$workflow" || die 'ubuntu-24.04 の job が無い'
  grep -Fq 'runs-on: windows-latest' "$workflow" || die 'windows-latest の job が無い'
  grep -Fq '  crash-restart:' "$workflow" && grep -A8 -E '^  crash-restart:$' "$workflow" | grep -Fq 'timeout-minutes: 90' || die 'crash-restart の timeout が 90 分でない'
  grep -Eq 'timeout-minutes: 60' "$workflow" || die '60 分 timeout の job が無い'
  ! grep -Eq 'needs: *\[?plan|needs: plan' "$workflow" || die 'nightly の plan に依存している'

  grep -Fq 'tools/runtime-tests/volume-pc.sh' "$workflow" || die 'volume-pc.sh が無い'
  grep -Fq 'tools/runtime-tests/volume-android.sh' "$workflow" || die 'volume-android.sh が無い'
  grep -Fq 'tools/release/package.sh windows' "$workflow" || die 'Windows の test-build が無い'
  grep -Fq -- '--test-build' "$workflow" || die 'Windows の --test-build が無い'
  grep -Fq 'tools/runtime-tests/crash-restart.sh' "$workflow" || die 'crash-restart.sh が無い'
  [[ "$(grep -c 'GITHUB_STEP_SUMMARY' "$workflow")" -ge 3 ]] || die '各試験の job summary が無い'
  [[ "$(grep -c 'tools/runtime-tests/xfail.sh list' "$workflow")" -ge 3 ]] || die '各試験の xfail 表が無い'
  [[ "$(grep -c 'actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02' "$workflow")" -ge 3 ]] || die '結果 artifact の action 固定が無い'
  grep -Fq 'actions/download-artifact@d3f86a106a0bac45b974a628896c90dbdf5c8093' "$workflow" || die '結果 artifact の取得が無い'

  grep -Fq "needs: [volume-pc, volume-android, crash-restart]" "$workflow" || die 'issues の needs が違う'
  grep -Fq "if: always() && github.event_name == 'schedule'" "$workflow" || die 'issues の schedule 条件が無い'
  grep -A8 -E '^  issues:$' "$workflow" | grep -Fq 'issues: write' || die 'issues job の権限が無い'
  if awk '/^  issues:/{seen=1; next} seen && /^[^ ]/{exit} !seen && /issues: write/{exit 1}' "$workflow"; then
    :
  else
    die 'issues: write が issues job 以外にある'
  fi
  grep -Fq 'report.sh' "$workflow" || die 'report.sh が無い'
  grep -Fq "failed" "$workflow" || die 'failed の報告が無い'
  grep -Fq "not-run" "$workflow" || die 'not-run の報告が無い'
}

self_test() {
  local work fake rc
  work=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-runtime-workflow-self.XXXXXX")
  trap 'rm -rf "$work"' RETURN
  fake="$work/missing.yml"

  echo '== Scenario: 夜間の組み立てが組まない夜も、夜間の実行時試験は走る'
  check_workflow "$root/.github/workflows/runtime-nightly.yml"
  awk '/^  volume-pc:/{skip=1} /^  volume-android:/{skip=0} !skip' \
    "$root/.github/workflows/runtime-nightly.yml" >"$fake"
  rc=0
  (check_workflow "$fake") >/dev/null 2>&1 || rc=$?
  [[ "$rc" != 0 ]] || die '--self-test が欠けた workflow を通した'
  echo 'OK: runtime workflow self-test'
}

if [[ "${1:-}" == --self-test && $# == 1 ]]; then
  self_test
elif [[ $# == 1 ]]; then
  check_workflow "$1"
else
  echo "使い方: $0 <workflow> | --self-test" >&2
  exit 2
fi
