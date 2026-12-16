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
  local archive="$1" key encoded
  [[ "$archive" == *package-windows-test* ]] || return 0
  # 開発版の試験の zip は署名せず（package.sh）、守りも確かめないので鍵を渡さない（review/code.md R15）
  [[ "$(basename "$archive")" != *-dev.* ]] || return 0
  key="$(test_label_key_file "$archive")" || return 1
  command -v openssl >/dev/null || { echo 'openssl が無い' >&2; return 1; }
  encoded="$(openssl pkey -pubin -in "$key" -outform DER 2>/dev/null | tail -c 32 | base64 -w0)" || return 1
  [[ -n "$encoded" ]] || { echo "試験の公開鍵を読めない: $key" >&2; return 1; }
  export ASHIATO_SETUP_TEST_LABEL_PUBKEY="$encoded"
  export ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY="$encoded"
}
