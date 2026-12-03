#!/usr/bin/env bash
# 12.1: 処置まで本物で通す（design D18）。処置の入口が無ければ rc=127 で落ちる（飛ばさない）。
set -euo pipefail
cd "$(dirname "$0")/../.."
echo "== Scenario: harness2 の処置が無ければ、実地の確かめは落ちる"
if [ ! -e .harness2/scripts/verify_tsukau.py ]; then
  echo "確認バッチの処置（harness2）が無い"
  exit 127
fi
# 処置の入口の引数と結果の形は harness2 側で確定してから書く（未実装）。
echo "real-run.sh: 処置の入口はあるが、本物の道の組み立てが未実装" >&2
exit 1
