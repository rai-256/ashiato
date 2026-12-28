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
for b in bad:
    print("NG: " + b, file=sys.stderr)
sys.exit(bool(bad))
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
  for f in job if none; do
    cmp -s "$src" "$tmp/$f.yml" && { echo "NG: 崩し方 $f が効いていない" >&2; return 1; }
    if check "$tmp/$f.yml" 2>/dev/null; then echo "NG: $f を崩しても通った" >&2; return 1; fi
  done
  echo "ok: check-ci-required の自己試験"
}

case "${1:-}" in
  --self-test) self_test;;
  "") check .github/workflows/ci.yml && echo "ok: required が全 job を待つ";;
  *) echo "使い方: $0 [--self-test]" >&2; exit 2;;
esac
