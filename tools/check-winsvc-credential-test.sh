#!/usr/bin/env bash
set -euo pipefail

if rustc -vV | grep -q 'host: .*windows'; then
    cargo test -p ashiato-winsvc --lib st27_cred_
else
    cargo test -p ashiato-winsvc --target x86_64-pc-windows-gnu --lib st27_cred_ --no-run
fi

test "$(grep -c 'fn st27_cred_' crates/winsvc/src/credential.rs)" -ge 1
