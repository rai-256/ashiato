#!/usr/bin/env bash
# 作業場全体の Rust の書式・lint・試験を 1 回で見る。拠点外（ST31）の試験は使い捨ての rest-server が要るので、
# この台本の間だけ起こして、終わりに片付ける（CI は rust の job が別の段で起こす。verify-env.sh には置かない ——
# どの Task の検証でも起き、要らない試験まで巻き込むため）。
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

if [[ -f .env ]]; then set -a; . ./.env; set +a; fi
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings

export TMPDIR="${TMPDIR:-/tmp}"
trap 'tools/st31-offsite-env.sh down' EXIT
tools/st31-offsite-env.sh up
set -a; . "$(tools/st31-offsite-env.sh env-path)"; set +a
scripts/quiet-run all -- cargo test --workspace
