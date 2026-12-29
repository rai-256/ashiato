#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
# main の必須の検査（ci.yml の required）が、ほかの全 job を待っていることを確かめる。
# 新しい job を needs に足し忘れると、その job が赤でも main に入るため。
# 使い方: check-ci-required.sh [--self-test]
set -euo pipefail
cd "$(dirname "$0")/.."

check() { # $1 = ci.yml のパス。欠けた理由を標準エラーに出して rc=1
  python3 - "$1" <<'PY'
import sys, yaml
jobs = yaml.safe_load(open(sys.argv[1], encoding="utf-8"))["jobs"]
r = jobs.get("required")
bad = []
if r is None:
    bad.append("required の job が無い")
else:
    missing = sorted(set(jobs) - {"required"} - set(r.get("needs") or []))
    if missing:
        bad.append("required の needs に無い job: " + ", ".join(missing))
    if str(r.get("if", "")).strip() != "always()":
        bad.append("required の if が always() でない（前の job が落ちると飛ばされ、通ったと数えられる）")
    if r.get("continue-on-error") or any(s.get("continue-on-error") for s in r.get("steps", [])):
        bad.append("required に continue-on-error がある")
# 携帯の試験の突き合わせは、試験の job が飛ばされても走らないといけない（一緒に飛ばされると、required が「飛ばした＝通った」と数える）
ran = jobs.get("android-tests-ran") or {}
if ran.get("if") != "${{ !cancelled() && needs.changes.outputs.android == 'true' }}" or "android-instrumented" not in (ran.get("needs") or []):
    bad.append("android-tests-ran が無いか、if か android-instrumented の needs が変わっている")
if not any(s.get("run") == 'tools/android-tests-ran.py check "$RUNNER_TEMP/android-tests" | tee -a "$GITHUB_STEP_SUMMARY"' and s.get("shell") == "bash" and "if" not in s for s in ran.get("steps", [])):
    bad.append("android-tests-ran が突き合わせ（android-tests-ran.py check）を走らせていない")
for name in ("android-instrumented", "android-tests-ran"):
    j = jobs.get(name) or {}
    if j.get("continue-on-error") or any(s.get("continue-on-error") for s in j.get("steps", [])):
        bad.append(name + " に continue-on-error がある")
for b in bad:
    print("NG: " + b, file=sys.stderr)
sys.exit(bool(bad))
PY
}

# required の台本そのものを、組み立てた needs の結果で走らせる。$1 = 結果を変える job（空なら全部 success）, $2 = その結果
verdict() {
  python3 - "$1" "$2" <<'PY'
import json, os, subprocess, sys, yaml
r = yaml.safe_load(open(".github/workflows/ci.yml", encoding="utf-8"))["jobs"]["required"]
needs = {n: {"result": "success"} for n in r["needs"]}
if sys.argv[1]:
    needs[sys.argv[1]]["result"] = sys.argv[2]
run = subprocess.run(["bash", "-e", "-c", r["steps"][0]["run"]], env={**os.environ, "NEEDS": json.dumps(needs)}, capture_output=True)
sys.exit(run.returncode)
PY
}

self_test() {
  local tmp; tmp="$(mktemp -d)"; trap "rm -rf '$tmp'" EXIT
  local src=.github/workflows/ci.yml
  check "$src" || { echo "NG: 今の ci.yml が通らない" >&2; return 1; }
  sed 's/^  chain:$/  extra: { runs-on: x, steps: [] }\n  chain:/' "$src" >"$tmp/job.yml"
  sed 's/^    if: always()$/    if: success()/' "$src" >"$tmp/if.yml"
  sed 's/^  required:$/  other:/' "$src" >"$tmp/none.yml"
  local f
  sed 's/^    if: \${{ !cancelled() && /    if: ${{ /' "$src" >"$tmp/ran-if.yml"
  sed 's/^  android-tests-ran:$/&\n    continue-on-error: true/' "$src" >"$tmp/ran-coe.yml"
  sed "s/!cancelled() && needs.changes.outputs.android == 'true'/!cancelled() \&\& false/" "$src" >"$tmp/ran-never.yml"
  sed 's/run: tools\/android-tests-ran.py check .*/run: true/' "$src" >"$tmp/ran-nocheck.yml"
  sed '/run: tools\/android-tests-ran.py check /s/$/ || true/' "$src" >"$tmp/ran-true.yml"
  for f in job if none ran-if ran-coe ran-never ran-nocheck ran-true; do
    cmp -s "$src" "$tmp/$f.yml" && { echo "NG: 崩し方 $f が効いていない" >&2; return 1; }
    if check "$tmp/$f.yml" 2>/dev/null; then echo "NG: $f を崩しても通った" >&2; return 1; fi
  done
  verdict "" "" || { echo "NG: 全部通っても required が落ちる" >&2; return 1; }
  local result
  for f in android-instrumented android-tests-ran; do
    for result in failure cancelled; do
      if verdict "$f" "$result"; then echo "NG: $f が $result でも required が通った" >&2; return 1; fi
    done
  done
  echo "ok: check-ci-required の自己試験"
}

case "${1:-}" in
  --self-test) self_test;;
  "") check .github/workflows/ci.yml && echo "ok: required が全 job を待つ";;
  *) echo "使い方: $0 [--self-test]" >&2; exit 2;;
esac
