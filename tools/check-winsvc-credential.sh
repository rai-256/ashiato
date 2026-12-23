#!/usr/bin/env bash
# 資格情報の読み書き（crates/winsvc/src/credential.rs）の振る舞いを Linux で走らせて見る（ST27 tasks 1.1）。
#   1. 書く → 読む → 消す → 読むと None を、OS の口の代わりの上で走らせる
#   2. 本物の Windows の口に繋いだ同じ試験の型を見る（リンカは要らない。走らせるのは CI の Windows の job）
set -euo pipefail
cd "$(dirname "$0")/.."

out=$(cargo test -p ashiato-winsvc --test credential_stand_in st27_cred_ 2>&1) || { printf '%s\n' "$out"; exit 1; }
printf '%s\n' "$out"
for name in generic_round_trip_and_delete names_are_separate_and_offsite_key_keeps_its_name; do
    grep -Eq "^test .*st27_cred_$name \.\.\. ok$" <<<"$out" || { echo "error: st27_cred_$name が走っていない" >&2; exit 1; }
done
cargo check -p ashiato-winsvc --target x86_64-pc-windows-gnu --lib --tests
echo 'check-winsvc-credential: OK（本物の資格情報マネージャでの実行は CI の Windows の job）'
