#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
die() { echo "NG: $*" >&2; exit 1; }
usage() { echo "使い方: $0 <Windows 配布物の置き場>|--self-test" >&2; exit 2; }

self_test() {
  local work key1 key2 private1 private2
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-embed-self-test.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  private1="$("$root/tools/release/label-key.sh" test "$work/key1")"
  private2="$("$root/tools/release/label-key.sh" test "$work/key2")"
  key1="$work/key1/label-test-key.pub"; key2="$work/key2/label-test-key.pub"
  echo "== Scenario: 配る組み立ては、リポジトリに置いた公開鍵の署名ファイルを通し、ほかの鍵の署名ファイルを通さない"
  # --self-test は実物の build を行わず、check_embedded の段の順と判定だけを試す。
  mkdir -p "$work/package/server" "$work/package/collector" "$work/bin"
  for name in ashiato-setup.exe ashiato-server.exe ashiato-updater.exe; do
    printf 'fake\n' >"$work/package/server/$name"
  done
  printf 'fake\n' >"$work/package/collector/ashiato-collector-windows.exe"
  (cd "$work/package/server" && zip -q "$work/package/ashiato-server-0.0.1-windows-x86_64.zip" *.exe)
  (cd "$work/package/collector" && zip -q "$work/package/ashiato-collector-windows-0.0.1-x86_64.zip" *.exe)
  cat >"$work/bin/cargo" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
mkdir -p "$CARGO_TARGET_DIR/release"
raw="$(awk 'BEGIN {p=0} /BEGIN PUBLIC KEY/ {p=1; next} /END PUBLIC KEY/ {p=0} p {printf "%s", $0}' "$LABEL_EMBED_TEST_KEY" | base64 -d | tail -c 32 | od -An -tx1 | tr -d ' \n')"
printf '%s' "$raw" >"$CARGO_TARGET_DIR/release/ashiato-collector-windows.exe"
EOF
  chmod +x "$work/bin/cargo"
  if ! (PATH="$work/bin:$PATH" check_embedded "$work/package"); then
    die '自己試験の肯定経路が失敗'
  fi

  # 別の鍵で作った署名は、実行ファイルの鍵が正しくても拒否される。
  # check_embedded の否定側を単独でも通し、判定の反転を見逃さない。
  local wrong_sig
  wrong_sig="$(cd "$work" && "$root/tools/release/label-key.sh" sign "$private2" 0.0.1 "$(printf '%040d' 0)" "$work/package/ashiato-server-0.0.1-windows-x86_64.zip" "$work/package/ashiato-collector-windows-0.0.1-x86_64.zip")"
  if "$root/tools/release/label-key.sh" verify "$wrong_sig" "$key1" \
      "$work/package/ashiato-server-0.0.1-windows-x86_64.zip" \
      "$work/package/ashiato-collector-windows-0.0.1-x86_64.zip" >/dev/null 2>&1; then
    die '自己試験が別の鍵の署名を拒否しなかった'
  fi

  # 肯定側の検証が失敗しても、否定側の検証失敗と取り違えて通さない。
  if (LABEL_EMBED_TEST_KEY="$key2" PATH="$work/bin:$PATH" check_embedded "$work/package" >/dev/null 2>&1); then
    die '自己試験が組み込まれていない鍵を通した'
  fi
}

check_embedded() {
  local dir="$1" version server collector work private public raw binary tree sig other_private other_public other_sig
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
  trap "git -C '$root' worktree remove --force '$work/tree' >/dev/null 2>&1 || true; rm -rf '$work'" EXIT
  mkdir -p "$work/tree/tools/release/label-keys"
  cp "$public" "$work/tree/tools/release/label-keys/temporary.pub"
  ASHIATO_RELEASE=1 ASHIATO_BUILD_VERSION="$version" CARGO_TARGET_DIR="$work/target" \
    LABEL_EMBED_TEST_KEY="${LABEL_EMBED_TEST_KEY:-$work/tree/tools/release/label-keys/temporary.pub}" \
    cargo build --release -p ashiato-collector-windows --manifest-path "$work/tree/Cargo.toml" >/dev/null ||
    die 'PC の収集アプリを組めない'
  raw="$(awk 'BEGIN {p=0} /BEGIN PUBLIC KEY/ {p=1; next} /END PUBLIC KEY/ {p=0} p {printf "%s", $0}' "$public" | base64 -d | tail -c 32 | od -An -tx1 | tr -d ' \n')"
  binary="$work/collector.exe"
  binary="$work/target/release/ashiato-collector-windows.exe"
  strings "$binary" | grep -Fq "$raw" || die 'PC の収集アプリに公開鍵が組み込まれていない'
  sig="$(cd "$work" && "$root/tools/release/label-key.sh" sign "$private" "$version" "$(git -C "$root" rev-parse HEAD)" "$server" "$collector")"
  "$root/tools/release/check-artifacts.sh" label-verify "$sig" "$public" "$server" "$collector" >/dev/null ||
    die '組み込んだ鍵の署名ファイルを通せない'
  other_sig="$(cd "$work" && "$root/tools/release/label-key.sh" sign "$other_private" "$version" "$(git -C "$root" rev-parse HEAD)" "$server" "$collector")"
  if "$root/tools/release/check-artifacts.sh" label-verify "$other_sig" "$public" "$server" "$collector" >/dev/null 2>&1; then
    die '別の鍵で署名したファイルを通した'
  fi
  echo "OK: 配る組み立ての鍵を確かめた（$version）"
}

if [[ "${1:-}" == --self-test ]]; then
  self_test
  exit 0
fi
[[ $# == 1 ]] || usage
check_embedded "$1"
