#!/usr/bin/env bash
set -euo pipefail

ci=.github/workflows/ci.yml

run_lines=$(grep -E '^[[:space:]]+run:' "$ci")
printf '%s\n' "$run_lines" | grep -q 'cargo test -p ashiato-winsvc --lib st27_cred_'
printf '%s\n' "$run_lines" | grep -q 'cargo test -p ashiato-ai-satellite'
printf '%s\n' "$run_lines" | grep -Eq 'ashiato-ai-satellite.*x86_64-pc-windows-gnu|x86_64-pc-windows-gnu.*ashiato-ai-satellite'
pattern=$(sed -n '/windows:/,/^[^[:space:]]/p' "$ci" | grep -E '^[[:space:]]+filters:' | head -1 | sed 's/.*filters: *//')
test -n "$pattern"
printf '%s\n' 'crates/ai-satellite/src/lib.rs' 'crates/winsvc/src/credential.rs' | grep -E "$pattern" | wc -l | grep -qx 2
