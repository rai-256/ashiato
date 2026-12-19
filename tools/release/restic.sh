#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
lock_file="${RESTIC_LOCK_FILE:-$root/tools/release/restic.lock}"
die() { echo "NG: $*" >&2; exit 1; }
lock_value() { awk -F= -v key="$1" '$1 == key { sub(/^[^=]*=/, ""); print; exit }' "$lock_file"; }
usage() { echo "使い方: $0 fetch <windows|linux> <置き場> | --self-test" >&2; exit 2; }

fetch() {
  local kind="$1" place="$2" version url expected archive tmp actual output
  version="$(lock_value version)"
  url="$(lock_value "url_$kind")"
  expected="$(lock_value "sha256_$kind")"
  [[ "$version" == 0.18.1 && "$url" =~ /restic_0\.18\.1_${kind}_amd64\.(zip|bz2)$ ]] || die 'lock の版または URL が不正'
  [[ "$expected" =~ ^[0-9a-f]{64}$ ]] || die 'lock の SHA-256 が不正'
  mkdir -p "$place"
  if [[ "$kind" == windows ]]; then
    archive="$place/restic_${version}_windows_amd64.zip"
  else
    archive="$place/restic_${version}_linux_amd64.bz2"
  fi
  tmp="$(mktemp "${TMPDIR:-/tmp}/restic-fetch.XXXXXX")"
  trap 'rm -f "$tmp"' RETURN
  if ! curl --fail --location --retry 2 --silent --show-error -o "$tmp" "${RESTIC_URL:-$url}"; then
    rm -f "$tmp"
    die 'restic の取得に失敗'
  fi
  actual="$(sha256sum "$tmp" | awk '{print $1}')"
  if [[ "$actual" != "$expected" ]]; then
    rm -f "$tmp"
    die "指紋が違う: $url"
  fi
  mv "$tmp" "$archive"
  trap - RETURN
  if [[ "$kind" == linux ]]; then
    output="$place/restic"
    bzip2 -dc "$archive" >"$output"
    chmod 755 "$output"
    printf '%s\n' "$output"
  else
    printf '%s\n' "$archive"
  fi
}

self_test() {
  local work fake_linux fake_windows valid bad output inner
  work="$(mktemp -d "${TMPDIR:-/tmp}/restic-self-test.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  printf '#!/bin/sh\necho fake restic\n' >"$work/restic"
  bzip2 -c "$work/restic" >"$work/linux.bz2"
  mkdir -p "$work/windows"
  # 本物の zip と同じ形（版つきの名前の 1 ファイル。review R96）。版は lock から読む（直に書くと
  # lock の版を上げたときに build.sh とずれる。review R101）
  inner="restic_$(lock_value version)_windows_amd64.exe"
  printf 'fake restic' >"$work/windows/$inner"
  (cd "$work/windows" && zip -q "$work/windows.zip" "$inner")
  fake_linux="$(sha256sum "$work/linux.bz2" | awk '{print $1}')"
  fake_windows="$(sha256sum "$work/windows.zip" | awk '{print $1}')"
  valid="$work/valid.lock"
  sed -e "s#^sha256_linux=.*#sha256_linux=$fake_linux#" -e "s#^sha256_windows=.*#sha256_windows=$fake_windows#" "$lock_file" >"$valid"
  echo '== Scenario: restic の指紋が違えば組まない'
  bad="$work/bad.lock"
  sed "s/^sha256_linux=.*/sha256_linux=0000000000000000000000000000000000000000000000000000000000000000/" "$valid" >"$bad"
  if RESTIC_LOCK_FILE="$bad" RESTIC_URL="file://$work/linux.bz2" "$0" fetch linux "$work/bad-out" >"$work/out" 2>"$work/err"; then
    die '偽の指紋を受け入れた'
  fi
  grep -q '指紋が違う' "$work/err" || die '指紋不一致の理由が無い'
  RESTIC_LOCK_FILE="$valid" RESTIC_URL="file://$work/linux.bz2" "$0" fetch linux "$work/good-out" >/dev/null
  [[ -x "$work/good-out/restic" ]] || die 'Linux restic を展開できない'
  RESTIC_LOCK_FILE="$valid" RESTIC_URL="file://$work/windows.zip" "$0" fetch windows "$work/windows-out" >/dev/null
  [[ -f "$work/windows-out/restic_$(lock_value version)_windows_amd64.zip" ]] || die 'Windows restic を保存できない'
  echo 'OK: restic の取得と指紋検査に成功'
}

case "${1:-}" in
  --self-test) self_test ;;
  fetch) [[ $# == 3 ]] || usage; fetch "$2" "$3" ;;
  *) usage ;;
esac
