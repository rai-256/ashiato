#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
die() { echo "NG: $*" >&2; exit 1; }
usage() { echo "使い方: $0 <Windows 配布物の置き場>|--self-test" >&2; exit 2; }

self_test() {
  local work key1 key2 private1 private2 sig
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-embed-self-test.XXXXXX")"
  trap 'rm -rf "${work:-}"' EXIT
  mkdir -p "$work/server" "$work/collector"
  printf 'setup\n' >"$work/server/ashiato-setup.exe"
  printf 'server\n' >"$work/server/ashiato-server.exe"
  printf 'updater\n' >"$work/server/ashiato-updater.exe"
  printf 'collector\n' >"$work/collector/ashiato-collector-windows.exe"
  (cd "$work/server" && zip -q "$work/server.zip" *.exe)
  (cd "$work/collector" && zip -q "$work/collector.zip" *.exe)
  private1="$("$root/tools/release/label-key.sh" test "$work/key1")"
  private2="$("$root/tools/release/label-key.sh" test "$work/key2")"
  key1="$work/key1/label-test-key.pub"; key2="$work/key2/label-test-key.pub"
  sig="$(cd "$work" && "$root/tools/release/label-key.sh" sign "$private1" 0.0.1 "$(printf '%040d' 0)" "$work/server.zip" "$work/collector.zip")"
  echo "== Scenario: 配る組み立ては、リポジトリに置いた公開鍵の署名ファイルを通し、ほかの鍵の署名ファイルを通さない"
  "$root/tools/release/label-key.sh" verify "$sig" "$key1" "$work/server.zip" "$work/collector.zip" >/dev/null
  if "$root/tools/release/label-key.sh" verify "$sig" "$key2" "$work/server.zip" "$work/collector.zip" >/dev/null 2>&1; then
    die '別の鍵の署名ファイルを通した'
  fi
}

check_embedded() {
  local dir="$1" version server collector work private public raw binary tree sig other_private other_public
  [[ -d "$dir" ]] || die "配布物の置き場が無い: $dir"
  server="$(find "$dir" -maxdepth 1 -name 'ashiato-server-*-windows-x86_64.zip' -print -quit)"
  collector="$(find "$dir" -maxdepth 1 -name 'ashiato-collector-windows-*-x86_64.zip' -print -quit)"
  [[ -f "$server" && -f "$collector" ]] || die 'Windows の 2 つの zip が無い'
  version="$(basename "$server" | sed -E 's/^ashiato-server-(.*)-windows-x86_64\.zip$/\1/; s/-build$//')"
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-embed-check.XXXXXX")"
  trap 'rm -rf "${work:-}"' EXIT
  private="$("$root/tools/release/label-key.sh" test "$work/key")"
  public="$work/key/label-test-key.pub"
  other_private="$("$root/tools/release/label-key.sh" test "$work/other")"
  other_public="$work/other/label-test-key.pub"
  git -C "$root" worktree add --detach "$work/tree" HEAD >/dev/null
  trap 'git -C "$root" worktree remove --force "${work:-}/tree" >/dev/null 2>&1 || true; rm -rf "${work:-}"' EXIT
  mkdir -p "$work/tree/tools/release/label-keys"
  cp "$public" "$work/tree/tools/release/label-keys/temporary.pub"
  ASHIATO_RELEASE=1 ASHIATO_BUILD_VERSION="$version" CARGO_TARGET_DIR="$work/target" \
    cargo build --release -p ashiato-collector-windows --manifest-path "$work/tree/Cargo.toml" >/dev/null
  raw="$(awk 'BEGIN {p=0} /BEGIN PUBLIC KEY/ {p=1; next} /END PUBLIC KEY/ {p=0} p {printf "%s", $0}' "$public" | base64 -d | tail -c 32 | od -An -tx1 | tr -d ' \n')"
  binary="$work/collector.exe"
  binary="$work/target/release/ashiato-collector-windows.exe"
  strings "$binary" | grep -Fq "$raw" || die 'PC の収集アプリに公開鍵が組み込まれていない'
  sig="$(cd "$work" && "$root/tools/release/label-key.sh" sign "$private" "$version" "$(git -C "$root" rev-parse HEAD)" "$server" "$collector")"
  "$root/tools/release/label-key.sh" verify "$sig" "$public" "$server" "$collector" >/dev/null
  if "$root/tools/release/label-key.sh" verify "$sig" "$other_public" "$server" "$collector" >/dev/null 2>&1; then
    die '別の鍵の署名ファイルを通した'
  fi
  echo "OK: 配る組み立ての鍵を確かめた（$version）"
}

[[ "${1:-}" == --self-test ]] && self_test && exit 0
[[ $# == 1 ]] || usage
check_embedded "$1"
