#!/usr/bin/env bash
# CI の collector-windows-runtime が確かめる「走った本数の下限」が、`runtime_windows.rs` の試験の本数と同じか
# （CH37 review/code.md R4）。下限が実体より少ないと、その差の本数までは試験が消えても緑のままになる。
# 下限は手で数えず、`#[test]`（`#[ignore]` を除く。CI は --ignored を付けずに走らせる）を数えた値と突き合わせる。
# `--self-test` は、下限を 1 つ減らした ci.yml と、試験を 1 本足した runtime_windows.rs の両方を落とすことを確かめる。
set -euo pipefail
cd "$(dirname "$0")/.."

check() { # <ci.yml> <runtime_windows.rs>
  python3 - "$1" "$2" <<'PY'
import re, sys, yaml
ci, src = sys.argv[1], sys.argv[2]
steps = yaml.safe_load(open(ci, encoding="utf-8"))["jobs"]["collector-windows-runtime"]["steps"]
runs = [s.get("run", "") for s in steps if "--test runtime_windows" in s.get("run", "")]
floors = [int(m) for r in runs for m in re.findall(r"-lt (\d+)\)", r)]
text = open(src, encoding="utf-8").read()
tests = len(re.findall(r"^\s*#\[test\]", text, re.M))
ignored = len(re.findall(r"^\s*#\[ignore", text, re.M))
want = tests - ignored
if len(floors) != 1:
    print(f"DIE: collector-windows-runtime の runtime_windows の下限が 1 つでない: {floors}")
    sys.exit(1)
if floors[0] != want:
    print(f"DIE: 下限 {floors[0]} が runtime_windows.rs の試験の本数 {want} と違う")
    sys.exit(1)
print(f"ok: 下限 {floors[0]} = 試験 {want} 本")
PY
}

CI=.github/workflows/ci.yml
SRC=crates/collector-windows/tests/runtime_windows.rs
if [ "${1:-}" = "--self-test" ]; then
  tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
  check "$CI" "$SRC" >/dev/null
  n="$(grep -oE -- '-lt [0-9]+\) \{ Write-Error "実行時テスト' "$CI" | grep -oE '[0-9]+')"
  sed "s/-lt $n) { Write-Error \"実行時テスト/-lt $((n - 1))) { Write-Error \"実行時テスト/" "$CI" > "$tmp/ci.yml"
  if check "$tmp/ci.yml" "$SRC" >/dev/null; then echo "DIE: 下限を減らした ci.yml を落とさない"; exit 1; fi
  { cat "$SRC"; printf '\n#[test]\nfn planted() {}\n'; } > "$tmp/rt.rs"
  if check "$CI" "$tmp/rt.rs" >/dev/null; then echo "DIE: 試験を足した runtime_windows.rs を落とさない"; exit 1; fi
  echo "self-test: ok"
  exit 0
fi
check "$CI" "$SRC"
