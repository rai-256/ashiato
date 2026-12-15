#!/usr/bin/env bash
# tasks.md 1.1 の検証（code.md R1 の訂正）。元の鎖と同じものを見る。例外の表の行の数だけは、
# design D4 の最初の 10 行（使わない言語の拡張）を pgxs の試験の道具の行（Q6）と分けて数える
# （Q6 の 9 行を足した後も、1.1 が作った 10 行が欠けていないことを見る）。
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$root"
d="$(mktemp -d "${TMPDIR:-/tmp}/fakepe.XXXXXX")"
trap "rm -rf $(printf '%q' "$d")" EXIT
python3 tools/release/fake-pe.py "$d/a.dll" dll VCRUNTIME140.dll VCRUNTIME140_1.dll KERNEL32.dll
test "$(objdump -p "$d/a.dll" | grep -c "DLL Name:")" = 3
python3 tools/release/fake-pe.py "$d/b.dll" dll
objdump -p "$d/b.dll" >/dev/null
! grep -iqE "^(vcruntime|msvcp|concrt)" tools/release/windows-system-dlls.txt
rows="$(grep -v '^#' tools/release/dll-import-exceptions.txt | grep -v '^$')"
lang="$(grep -vc '^pgsql/lib/pgxs/src/test/' <<<"$rows" || true)"
test "$lang" = 10 || { echo "使わない言語の拡張の行が 10 でない: $lang" >&2; exit 1; }
echo "OK: 1.1"
