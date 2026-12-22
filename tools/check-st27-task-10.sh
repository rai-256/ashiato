#!/usr/bin/env bash
set -euo pipefail

ci=.github/workflows/ci.yml

grep -q 'cargo test -p ashiato-winsvc --lib st27_cred_' "$ci"
grep -q 'cargo test -p ashiato-ai-satellite' "$ci"
grep -Eq 'ashiato-ai-satellite.*x86_64-pc-windows-gnu|x86_64-pc-windows-gnu.*ashiato-ai-satellite' "$ci"
grep -q 'crates/ai-satellite' "$ci"
