#!/usr/bin/env bash
set -euo pipefail

usage() { echo "使い方: $0 code|deps|satellite" >&2; exit 2; }

code() {
  if grep -vE '^(docs/|openspec/)|\.md$' | grep -q .; then
    exit 0
  fi
  exit 1
}

deps() {
  # 判定そのもの（この台本）を変えた PR でも vulns の job を走らせ、判定の自己試験（check-vulns.sh --self-test）を通す
  if grep -qE '^(Cargo\.lock|web/package-lock\.json|osv-scanner\.toml|tools/check-vulns(-issues)?\.(sh|py)|tools/check-pg-minor\.sh|tools/release/changes\.sh)$|^collector-android/.*\.lockfile$'; then
    exit 0
  fi
  exit 1
}

satellite() {
  # 衛星向けの契約の検査（ST42 / design D10）が見るファイルと、検査・判定そのもの。
  # 置き場や README だけの PR は code に当たらないので、この判定でもサーバの検査の job を走らせる
  if grep -qE '^docs/satellite-api/|^(README\.md|CONTRIBUTING\.md|tools/check-satellite-contract\.sh|tools/release/changes\.sh)$'; then
    exit 0
  fi
  exit 1
}

case "${1:-}" in
  code) [[ $# == 1 ]] || usage; code ;;
  deps) [[ $# == 1 ]] || usage; deps ;;
  satellite) [[ $# == 1 ]] || usage; satellite ;;
  *) usage ;;
esac
