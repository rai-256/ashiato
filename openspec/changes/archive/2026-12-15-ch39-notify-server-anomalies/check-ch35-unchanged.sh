#!/usr/bin/env bash
# CH39 tasks 7.3 の ch35_ の検証の入口（plan_fix）。CH35 の PC の通知の試験（ch35_）が全部通り、本数が減っていないことを見る。
# 下限は 77 本: 旧コマンドの 90 本はソースの `fn ch35_` の数（93）から数えた誤りで、Linux の `--lib` で走るのは
# main（merge-base）でも 77 本（Windows だけの試験・試験でない関数を含まない）。CH39 は ch35_ の試験を足しも消しもしない。
set -euo pipefail
cd "$(dirname "$0")/../../.."
scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_
n="$(cargo test -p ashiato-collector-windows --lib ch35_ -- --list 2>/dev/null | grep -c ': test$')"
echo "ch35_ の試験: ${n} 本（下限 77）"
test "$n" -ge 77
