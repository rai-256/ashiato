#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
die() { echo "NG: $*" >&2; exit 1; }
usage() { echo "使い方: $0 <official|dev> <keystore> | verify <keystore> | --self-test" >&2; exit 2; }
keytool_en() { keytool -J-Duser.language=en -J-Duser.country=US "$@"; }

verify_key() {
  local keystore="$1" password start end start_epoch end_epoch minimum_epoch
  [[ -f "$keystore" ]] || die "鍵の置き場が無い"
  IFS= read -r password || die "合言葉を標準入力から読めない"
  [[ -n "$password" ]] || die "合言葉が空"
  local details
  details="$(keytool_en -list -v -keystore "$keystore" -storepass "$password" 2>/dev/null)" || die "鍵を読めない"
  grep -Eq 'Subject Public Key Algorithm: 4096-bit RSA key' <<<"$details" || die "鍵は RSA 4096 bit ではない"
  start="$(sed -n 's/^Valid from: \(.*\) until: .*/\1/p' <<<"$details" | awk -v n=1 'NR<=n')"
  end="$(sed -n 's/^Valid from: .* until: //p' <<<"$details" | awk -v n=1 'NR<=n')"
  [[ -n "$start" && -n "$end" ]] || die "鍵の有効期限を読めない"
  start_epoch="$(date -d "$start" +%s 2>/dev/null)" || die "鍵の有効期限を読めない"
  end_epoch="$(date -d "$end" +%s 2>/dev/null)" || die "鍵の有効期限を読めない"
  minimum_epoch="$(date -d "$(date -d "@$start_epoch" '+%Y-%m-%d') +25 years" +%s)"
  (( end_epoch >= minimum_epoch )) || die "鍵の有効期限が 25 年未満"
}

make_key() {
  local kind="$1" keystore="$2" password alias
  [[ "$kind" == official || "$kind" == dev ]] || usage
  [[ -n "$keystore" ]] || usage
  [[ ! -e "$keystore" ]] || die "鍵の置き場が既にある"
  IFS= read -r password || die "合言葉を標準入力から読めない"
  [[ -n "$password" ]] || die "合言葉が空"
  alias="ashiato-$kind"
  mkdir -p "$(dirname "$keystore")"
  keytool_en -genkeypair -noprompt -keystore "$keystore" -storetype JKS \
    -storepass "$password" -keypass "$password" -alias "$alias" \
    -keyalg RSA -keysize 4096 -validity 10000 \
    -dname "CN=ashiato $kind, OU=release, O=ashiato, C=JP" >/dev/null 2>&1
  printf '%s\n' "$password" | verify_key "$keystore"
}

self_test() {
  local work="$(mktemp -d "${TMPDIR:-/tmp}/make-key.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  local password='self-test-password'
  echo "== Scenario: 鍵を作る台本は、決めた種類・長さ・有効期限の鍵だけを作る"
  printf '%s\n' "$password" | "$0" official "$work/official.jks"
  printf '%s\n' "$password" | "$0" verify "$work/official.jks"
  local details
  details="$(keytool_en -list -v -keystore "$work/official.jks" -storepass "$password" 2>/dev/null)"
  grep -Eq 'Subject Public Key Algorithm: 4096-bit RSA key' <<<"$details"
  echo "== Scenario: 鍵を作る台本は、決めた長さに満たない鍵を確かめで落とす"
  keytool_en -genkeypair -noprompt -keystore "$work/short.jks" -storepass "$password" -keypass "$password" \
    -alias short -keyalg RSA -keysize 2048 -validity 10000 \
    -dname 'CN=short' >/dev/null 2>&1
  if printf '%s\n' "$password" | "$0" verify "$work/short.jks" >/dev/null 2>&1; then
    die "RSA 2048 bit の鍵を受け入れた"
  fi
  keytool_en -genkeypair -noprompt -keystore "$work/old.jks" -storepass "$password" -keypass "$password" \
    -alias old -keyalg RSA -keysize 4096 -validity 10000 -startdate '2024/01/01 00:00:00' \
    -dname 'CN=old' >/dev/null 2>&1
  printf '%s\n' "$password" | "$0" verify "$work/old.jks"
  # 25 年に満たない鍵は、長さが足りていても落とす（下限そのものを固定する。code_verify R27）
  keytool_en -genkeypair -noprompt -keystore "$work/brief.jks" -storepass "$password" -keypass "$password" \
    -alias brief -keyalg RSA -keysize 4096 -validity 9000 \
    -dname 'CN=brief' >/dev/null 2>&1
  local brief_out
  if brief_out="$(printf '%s\n' "$password" | "$0" verify "$work/brief.jks" 2>&1)"; then
    die "有効期限が 25 年に満たない鍵を受け入れた"
  fi
  grep -q '25 年未満' <<<"$brief_out" || die "25 年に満たない鍵の理由が違う: $brief_out"
  echo "OK: 鍵の種類・長さ・有効期限を検査した"
}

case "${1:-}" in
  --self-test) self_test ;;
  verify) [[ $# == 2 ]] || usage; verify_key "$2" ;;
  official|dev) [[ $# == 2 ]] || usage; make_key "$1" "$2" ;;
  *) usage ;;
esac
