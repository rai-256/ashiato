#!/usr/bin/env bash

# 試験の zip と別成果物で渡された公開鍵を、試験組み立ての実行時だけ渡す。
# 配る組み立てではこの関数を呼ばないので、試験用の鍵を持ち込まない。
test_label_key_file() {
  local archive="$1" dir name candidate
  dir="$(dirname "$archive")"
  name="$(basename "$dir").label-test-key.pub"
  candidate="${ASHIATO_TEST_LABEL_KEY_FILE:-}"
  if [[ -z "$candidate" && -f "$dir/$name" ]]; then candidate="$dir/$name"; fi
  if [[ -z "$candidate" ]]; then
    candidate="$(find "$(dirname "$dir")" -maxdepth 3 -type f -name "$name" -print -quit 2>/dev/null || true)"
  fi
  [[ -n "$candidate" && -f "$candidate" ]] || { echo "試験の公開鍵が無い: $name" >&2; return 1; }
  printf '%s\n' "$candidate"
}

use_test_label_key_for() {
  local archive="$1" key native_key encoded
  [[ "$archive" == *package-windows-test* ]] || return 0
  # 開発版の試験の zip は署名せず（package.sh）、守りも確かめないので鍵を渡さない（review/code.md R15）
  [[ "$(basename "$archive")" != *-dev.* ]] || return 0
  key="$(test_label_key_file "$archive")" || return 1
  command -v openssl >/dev/null || { echo 'openssl が無い' >&2; return 1; }
  # MSYS2_ARG_CONV_EXCL='*' の台本では POSIX の道が openssl.exe に自動変換されない。
  # Windows では明示して渡し、Linux ではそのままにする。
  native_key="$key"
  if command -v cygpath >/dev/null 2>&1; then native_key="$(cygpath -w "$key")"; fi
  # 16 進で渡す。base64 は `+/8p…` のような鍵で、Git Bash が道とみなして書き換えてから Windows の実行ファイルへ
  # 渡すので、鍵によって届かない（CI の install-windows が「鍵を信じられない」で落ちた。review/code.md R31）
  encoded="$(openssl pkey -pubin -in "$native_key" -outform DER 2>/dev/null | tail -c 32 | od -An -v -tx1 | tr -d ' \n')" || return 1
  [[ "$encoded" =~ ^[0-9a-f]{64}$ ]] || { echo "試験の公開鍵を読めない: $key" >&2; return 1; }
  export ASHIATO_SETUP_TEST_LABEL_PUBKEY="$encoded"
  export ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY="$encoded"
}

# 試験の zip の版番号（`ashiato-server-<v>-windows-x86_64.zip` / `ashiato-collector-windows-<v>-x86_64.zip`）。
test_label_archive_version() {
  basename "$1" | sed -E -n 's/^ashiato-server-(.*)-windows-x86_64\.zip$/\1/p; s/^ashiato-collector-windows-(.*)-x86_64\.zip$/\1/p'
}

# 試験の zip を展開した置き場へ、zip の隣の署名ファイル（package.sh --test-build が zip の外に書く）を写す。
# インストーラは自分の横、PC の収集アプリは実行ファイルの横で探す（install_guard.rs の signature_candidates・
# label_keys.rs の verify_current_executable。review/code.md R19・D8）。配る形の zip と開発版の zip には何もしない
place_test_label_signature() {
  local archive="$1" destination="$2" version signature
  [[ "$archive" == *package-windows-test* ]] || return 0
  [[ "$(basename "$archive")" != *-dev.* ]] || return 0
  version="$(test_label_archive_version "$archive")"
  [[ -n "$version" ]] || { echo "試験の zip の版番号を読めない: $archive" >&2; return 1; }
  signature="$(dirname "$archive")/ashiato-label-${version}-build.sig"
  [[ -f "$signature" ]] || { echo "試験の署名ファイルが無い: $signature" >&2; return 1; }
  mkdir -p "$destination" && cp -f "$signature" "$destination/"
}

test_label_env_self_test() {
  local here work script raw native_bin cygpath_log
  here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
  work="$(mktemp -d "${TMPDIR:-/tmp}/test-label-env.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  echo "== 試験の zip の署名ファイルを、展開した置き場へ写す（review/code.md R19）"
  mkdir -p "$work/package-windows-test-new" "$work/package-windows-test-dev-new" "$work/package-windows-release"
  : >"$work/package-windows-test-new/ashiato-server-0.0.3-windows-x86_64.zip"
  : >"$work/package-windows-test-new/ashiato-collector-windows-0.0.3-x86_64.zip"
  printf 'sig\n' >"$work/package-windows-test-new/ashiato-label-0.0.3-build.sig"
  place_test_label_signature "$work/package-windows-test-new/ashiato-server-0.0.3-windows-x86_64.zip" "$work/server" ||
    { echo 'NG: サーバの試験の zip に署名ファイルを写せない' >&2; return 1; }
  [[ -f "$work/server/ashiato-label-0.0.3-build.sig" ]] || { echo 'NG: インストーラの横に署名ファイルが無い' >&2; return 1; }
  place_test_label_signature "$work/package-windows-test-new/ashiato-collector-windows-0.0.3-x86_64.zip" "$work/collector" ||
    { echo 'NG: PC の収集アプリの試験の zip に署名ファイルを写せない' >&2; return 1; }
  [[ -f "$work/collector/ashiato-label-0.0.3-build.sig" ]] || { echo 'NG: PC の収集アプリの横に署名ファイルが無い' >&2; return 1; }
  # 署名ファイルの無い（正式版の系統の）試験の zip は止める
  : >"$work/package-windows-test-new/ashiato-server-0.0.4-windows-x86_64.zip"
  if place_test_label_signature "$work/package-windows-test-new/ashiato-server-0.0.4-windows-x86_64.zip" "$work/none" 2>/dev/null; then
    echo 'NG: 署名ファイルの無い試験の zip を通した' >&2; return 1
  fi
  # 開発版の試験の zip と配る形の zip には何もしない
  : >"$work/package-windows-test-dev-new/ashiato-server-0.0.3-dev.20261116-windows-x86_64.zip"
  : >"$work/package-windows-release/ashiato-server-0.0.1-windows-x86_64.zip"
  place_test_label_signature "$work/package-windows-test-dev-new/ashiato-server-0.0.3-dev.20261116-windows-x86_64.zip" "$work/dev" ||
    { echo 'NG: 開発版の試験の zip で落ちた' >&2; return 1; }
  place_test_label_signature "$work/package-windows-release/ashiato-server-0.0.1-windows-x86_64.zip" "$work/release" ||
    { echo 'NG: 配る形の zip で落ちた' >&2; return 1; }
  [[ ! -e "$work/dev" && ! -e "$work/release" ]] || { echo 'NG: 開発版か配る形の zip に署名ファイルを置いた' >&2; return 1; }
  echo "== 試験の公開鍵を渡す台本は、展開した置き場へ署名ファイルも写す"
  for script in install-check.sh update-check-install.sh update-apply-install.sh soak-install.sh backup-install.sh; do # restore-install.sh は backup-install.sh の口を使う
    grep -q 'place_test_label_signature ' "$here/$script" ||
      { echo "NG: $script が試験の zip の署名ファイルを写さない" >&2; return 1; }
  done
  echo "== 試験の公開鍵は 16 進で渡す（Git Bash が道として書き換える base64 を渡さない。review/code.md R31）"
  "$here/label-key.sh" test "$work/key" >/dev/null || { echo 'NG: 試験の鍵を作れない' >&2; return 1; }
  cp "$work/key/label-test-key.pub" "$work/package-windows-test-new.label-test-key.pub"
  # soak-install は MSYS2_ARG_CONV_EXCL='*' を設定する。その下でも Windows の openssl.exe には
  # ネイティブの鍵の道を渡す。
  native_bin="$work/native-bin"; cygpath_log="$work/cygpath.log"
  mkdir -p "$native_bin"
  cat >"$native_bin/cygpath" <<'EOF'
#!/usr/bin/env bash
[[ "$1" == -w && $# == 2 ]] || exit 2
printf '%s\n' "$2" >>"${TEST_LABEL_CYGPATH_LOG:?}"
printf '%s\n' "$2"
EOF
  chmod +x "$native_bin/cygpath"
  ( unset ASHIATO_SETUP_TEST_LABEL_PUBKEY ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY
    export PATH="$native_bin:$PATH" TEST_LABEL_CYGPATH_LOG="$cygpath_log" MSYS2_ARG_CONV_EXCL='*'
    use_test_label_key_for "$work/package-windows-test-new/ashiato-server-0.0.3-windows-x86_64.zip" || exit 1
    raw="$(openssl pkey -pubin -in "$work/key/label-test-key.pub" -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')"
    [[ "$ASHIATO_SETUP_TEST_LABEL_PUBKEY" =~ ^[0-9a-f]{64}$ && "$ASHIATO_SETUP_TEST_LABEL_PUBKEY" == "$raw" &&
      "$ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY" == "$raw" ]] ) ||
    { echo 'NG: 試験の公開鍵を 16 進の生の 32 バイトで渡していない' >&2; return 1; }
  grep -Fxq "$work/package-windows-test-new.label-test-key.pub" "$cygpath_log" ||
    { echo 'NG: MSYS の path conversion を止めたときに公開鍵を Windows の道へ直していない' >&2; return 1; }
  echo 'OK: 試験の zip の署名ファイル'
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  set -euo pipefail
  [[ "${1:-}" == --self-test ]] || { echo "使い方: $0 --self-test（ほかの台本から source して使う）" >&2; exit 2; }
  test_label_env_self_test
fi
