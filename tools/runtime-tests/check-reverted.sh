#!/usr/bin/env bash
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
sections=(CH28 CH29 CH44 CH34 CH33 CH35 CH37)

usage() {
  echo "使い方: $0 <evidence/reverted.md> | --self-test" >&2
  exit 2
}

check_evidence() {
  local file=${1:?} section block missing=0
  [[ -f "$file" ]] || { echo "証跡が無い: $file" >&2; return 1; }

  for section in "${sections[@]}"; do
    block="$(awk -v wanted="## $section" '
      $0 == wanted { found=1; next }
      found && /^## / { exit }
      found { print }
    ' "$file")"
    if [[ -z "$block" ]]; then
      echo "欠けた節: ## $section" >&2
      missing=1
      continue
    fi
    if ! grep -Eq -- '^- 戻し方:.*$' <<<"$block"; then
      echo "欠けた行: $section の 戻し方" >&2; missing=1
    fi
    if ! grep -Eq -- '^- 戻した版: .+ (rc=1|failure)$' <<<"$block"; then
      echo "欠けた行: $section の 戻した版" >&2; missing=1
    fi
    if ! grep -Eq -- '^- 今の版: .+ (rc=0|success)$' <<<"$block"; then
      echo "欠けた行: $section の 今の版" >&2; missing=1
    fi
    if ! grep -Eq -- '^- 落ちた段: .+$' <<<"$block"; then
      echo "欠けた行: $section の 落ちた段" >&2; missing=1
    fi
  done
  return "$missing"
}

self_test() {
  local work valid broken rc
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-runtime-reverted-self.XXXXXX")"
  trap 'rm -rf "$work"' RETURN
  valid="$work/valid.md"
  broken="$work/broken.md"
  for section in "${sections[@]}"; do
    {
      echo "## $section"
      echo '- 戻し方: self-test'
      echo '- 戻した版: self-test reverted rc=1'
      echo '- 今の版: self-test current rc=0'
      echo '- 落ちた段: self-test assertion'
      echo
    } >>"$valid"
  done

  echo '== Scenario: 証跡のスクリプトは、7 件の戻した版と今の版の結果が揃っていることを確かめる'
  check_evidence "$valid"
  sed '/^- 落ちた段:/d' "$valid" >"$broken"
  rc=0
  check_evidence "$broken" >/dev/null 2>&1 || rc=$?
  [[ "$rc" == 1 ]] || { echo 'check-reverted self-test: 欠けた証跡を通した' >&2; return 1; }
  echo 'OK: check-reverted self-test'
}

if [[ "${1:-}" == --self-test && $# == 1 ]]; then
  self_test
elif [[ $# == 1 ]]; then
  check_evidence "$1"
else
  usage
fi
