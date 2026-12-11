#!/usr/bin/env bash
# CH37 review/code.md R4: CI の collector-windows-runtime の本数の下限が runtime_windows.rs の試験の本数と同じかを、
# tests/ch37_runtime_floor.rs で確かめる（tasks 8.1 の検証の入口。plan_fix）。走った本数も見る（0 本でも rc=0 になるため）。
set -euo pipefail
cd "$(dirname "$0")/../../.."
out="$(cargo test -p ashiato-collector-windows --test ch37_runtime_floor 2>&1)" || { printf '%s\n' "$out"; exit 1; }
printf '%s\n' "$out" | grep -E '^test |^test result'
printf '%s\n' "$out" | grep -qE '^test result: ok\. 2 passed' || { echo "DIE: ch37_runtime_floor の試験が 2 本走っていない"; exit 1; }
