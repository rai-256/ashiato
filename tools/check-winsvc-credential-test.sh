#!/usr/bin/env bash
# 本物の Windows の資格情報マネージャで `st27_cred_` を走らせる。Windows でだけ検証になる。
# Linux では組み立てしか見られず、消す処理を壊しても気づけない（ST27 review/code.md R26）ので、成功にしない。
# Linux では OS の口の代わりの上で走らせる tools/check-winsvc-credential.sh を使う。
set -euo pipefail

if rustc -vV | grep -q 'host: .*windows'; then
    cargo test -p ashiato-winsvc --lib st27_cred_
else
    cargo test -p ashiato-winsvc --target x86_64-pc-windows-gnu --lib st27_cred_ --no-run
    echo 'error: Linux では組み立てただけで、試験は走らせていない（tools/check-winsvc-credential.sh を使う）' >&2
    exit 1
fi
