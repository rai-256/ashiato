#!/usr/bin/env bash
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
runtime_dir="$root/tools/runtime-tests"

self_test_all() {
  local script rc=0
  echo '== Scenario: 自己試験は、作り出した型で判定が落ちることを毎回確かめる'
  for script in "$runtime_dir"/*.sh; do
    # stats.sh は Docker が要るので、下の分岐だけで走らせる
    case "$(basename "$script")" in self-test-all.sh|stats.sh) continue ;; esac
    [[ -x "$script" ]] || { echo "実行できない: $script" >&2; rc=1; continue; }
    echo "== $script --self-test"
    if ! "$script" --self-test; then
      echo "失敗: $script --self-test" >&2
      rc=1
    fi
  done
  if command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; then
    echo '== tools/runtime-tests/stats.sh --self-test'
    "$runtime_dir/stats.sh" --self-test || rc=1
  elif [[ "${RUNTIME_TESTS_CI_CHAIN:-}" == 1 ]]; then
    echo 'stats.sh の自己試験に Docker が必要だが利用できない' >&2
    rc=1
  else
    echo 'stats.sh は Docker が無いため飛ばした'
  fi
  return "$rc"
}

if [[ $# == 0 || ("${1:-}" == --self-test && $# == 1) ]]; then
  self_test_all
else
  echo "使い方: $0 --self-test" >&2
  exit 2
fi
