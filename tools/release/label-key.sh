#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
format="$(tr -d '[:space:]' < "$root/tools/release/label-format" 2>/dev/null || true)"
die() { echo "NG: $*" >&2; exit 1; }
usage() { echo "使い方: $0 new|test <置き場> | pub <秘密の鍵> | sign <秘密の鍵> <番号> <commit> <サーバの zip> <PC の収集アプリの zip> | verify <署名ファイル> <公開鍵> <サーバの zip> <PC の収集アプリの zip> | --self-test" >&2; exit 2; }

require_tools() { command -v openssl >/dev/null || die "openssl が無い"; command -v sha256sum >/dev/null || die "sha256sum が無い"; command -v unzip >/dev/null || die "unzip が無い"; }
check_number() { [[ "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "番号の形が違う: $1"; }
check_commit() { [[ "$1" =~ ^[0-9a-fA-F]{40}$ ]] || die "commit の形が違う"; }
key_fingerprint() { (openssl pkey -in "$1" -pubout -outform DER 2>/dev/null || openssl pkey -pubin -in "$1" -pubout -outform DER 2>/dev/null) | tail -c 32 | sha256sum | cut -c1-16; }
public_key() { openssl pkey -in "$1" -pubout 2>/dev/null; }

make_key() {
  local kind="$1" dir="$2" private public
  mkdir -p "$dir"
  if [[ "$kind" == test ]]; then
    private="$dir/label-test-key.pem"; public="$dir/label-test-key.pub"
  else
    private="$dir/label-key.pem"; public="$dir/label-key.pub"
  fi
  [[ ! -e "$private" && ! -e "$public" ]] || die "鍵の置き場が既にある"
  umask 077
  openssl genpkey -algorithm Ed25519 -out "$private" >/dev/null 2>&1 || die "秘密の鍵を作れない"
  public_key "$private" >"$public" || die "公開鍵を作れない"
  chmod 600 "$private"; chmod 644 "$public"
  echo "$private"
}

zip_file() {
  local zip="$1" name="$2" entry
  entry="$(unzip -Z1 "$zip" | awk -v n="$name" '$0 == n || $0 ~ ("/" n "$") { print; exit }')"
  [[ -n "$entry" ]] || die "$(basename "$zip") に $name が無い"
  unzip -p "$zip" "$entry"
}
hash_zip_file() { zip_file "$1" "$2" | sha256sum | awk '{print $1}'; }

sign_label() {
  local private="$1" number="$2" commit="$3" server_zip="$4" collector_zip="$5" output unsigned signature
  [[ -f "$private" && -r "$private" ]] || die "秘密の鍵が無い"
  check_number "$number"; check_commit "$commit"; [[ -f "$server_zip" ]] || die "サーバの zip が無い: $server_zip"; [[ -f "$collector_zip" ]] || die "PC の収集アプリの zip が無い: $collector_zip"
  [[ "$format" == 1 ]] || die "署名ファイルの形の版を読めない"
  output="$(pwd)/ashiato-label-${number}-build.sig"
  unsigned="$(mktemp "${TMPDIR:-/tmp}/label-unsigned.XXXXXX")"
  signature="$(mktemp "${TMPDIR:-/tmp}/label-signature.XXXXXX")"
  trap 'rm -f "${unsigned:-}" "${signature:-}"' RETURN
  {
    printf 'ashiato-label 1\nnumber %s\ncommit %s\n' "$number" "$commit"
    printf 'sha256 %s ashiato-setup.exe\n' "$(hash_zip_file "$server_zip" ashiato-setup.exe)"
    printf 'sha256 %s ashiato-server.exe\n' "$(hash_zip_file "$server_zip" ashiato-server.exe)"
    printf 'sha256 %s ashiato-updater.exe\n' "$(hash_zip_file "$server_zip" ashiato-updater.exe)"
    printf 'sha256 %s ashiato-collector-windows.exe\n' "$(hash_zip_file "$collector_zip" ashiato-collector-windows.exe)"
    printf 'key %s\n' "$(key_fingerprint "$private")"
  } >"$unsigned"
  openssl pkeyutl -sign -rawin -inkey "$private" -in "$unsigned" -out "$signature" >/dev/null 2>&1 || die "署名を作れない"
  { cat "$unsigned"; printf 'signature '; base64 -w0 "$signature"; printf '\n'; } >"$output"
  chmod 644 "$output"
  echo "$output"
}

verify_label() {
  local sig="$1" public="$2" server_zip="$3" collector_zip="$4" line header number commit expected actual signed signature key message
  [[ -f "$sig" && -f "$public" && -f "$server_zip" && -f "$collector_zip" ]] || die "署名ファイル・公開鍵・zip のいずれかが無い"
  mapfile -t lines <"$sig"; [[ "${#lines[@]}" == 9 ]] || die "署名ファイルの行数が違う"
  [[ "${lines[0]}" == "ashiato-label $format" ]] || die "署名ファイルの形の版が違う"
  [[ "${lines[1]}" =~ ^number\ ([0-9]+\.[0-9]+\.[0-9]+)$ ]] || die "番号の行が違う"; number="${BASH_REMATCH[1]}"
  [[ "${lines[2]}" =~ ^commit\ ([0-9a-fA-F]{40})$ ]] || die "commit の行が違う"; commit="${BASH_REMATCH[1]}"
  [[ "${lines[7]}" =~ ^key\ ([0-9a-f]{16})$ ]] || die "鍵の行が違う"; key="${BASH_REMATCH[1]}"
  [[ "${lines[8]}" =~ ^signature\ ([A-Za-z0-9+/]+=*)$ ]] || die "署名の行が違う"
  [[ "$(key_fingerprint "$public")" == "$key" ]] || die "公開鍵の指紋が違う"
  for expected in ashiato-setup.exe ashiato-server.exe ashiato-updater.exe; do
    actual="$(hash_zip_file "$server_zip" "$expected")"; printf '%s\n' "${lines[@]}" | grep -Fqx "sha256 $actual $expected" || die "$expected の SHA-256 が違う"
  done
  actual="$(hash_zip_file "$collector_zip" ashiato-collector-windows.exe)"; printf '%s\n' "${lines[@]}" | grep -Fqx "sha256 $actual ashiato-collector-windows.exe" || die "ashiato-collector-windows.exe の SHA-256 が違う"
  verify_work="$(mktemp -d "${TMPDIR:-/tmp}/label-verify.XXXXXX")"; trap "rm -rf '$verify_work'" EXIT
  signature="$verify_work/signature"; message="$verify_work/message"
  printf '%s\n' "${lines[8]#signature }" | base64 -d >"$signature" || die "署名が base64 でない"
  printf '%s\n' "${lines[@]:0:8}" >"$message"
  openssl pkeyutl -verify -rawin -pubin -inkey "$public" -in "$message" -sigfile "$signature" >/dev/null 2>&1 || die "署名が合わない"
  echo "OK: $sig を確かめた（number $number, commit $commit）"
}

self_test() {
  require_tools
  local work server collector private sig public number=0.2.5 commit=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa vectors="$root/docs/contracts/label-sig-vectors.json" vector_public vector_case vector_name expected_case vector_number vector_executable vector_sha vector_sig vector_message vector_signature actual_case
  [[ -f "$vectors" ]] || die "共有の署名材料が無い: $vectors"
  command -v python3 >/dev/null || die "python3 が無い"
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-key-self-test.XXXXXX")"; trap "rm -rf '$work'" EXIT
  mkdir -p "$work/server" "$work/collector"
  for name in ashiato-setup.exe ashiato-server.exe ashiato-updater.exe; do printf '%s\n' "$name" >"$work/server/$name"; done
  printf '%s\n' ashiato-collector-windows.exe >"$work/collector/ashiato-collector-windows.exe"
  (cd "$work/server" && zip -q "$work/server.zip" *.exe); (cd "$work/collector" && zip -q "$work/collector.zip" *.exe)
  private="$(make_key test "$work")"; public="$work/label-test-key.pub"
  sig="$(cd "$work" && sign_label "$private" "$number" "$commit" "$work/server.zip" "$work/collector.zip")"
  "$0" verify "$sig" "$public" "$work/server.zip" "$work/collector.zip"

  vector_public="$work/vector-public.pem"
  python3 - "$vectors" "$work" <<'PY'
import json
import pathlib
import sys

source = pathlib.Path(sys.argv[1])
target = pathlib.Path(sys.argv[2])
data = json.loads(source.read_text())
(target / "vector-public.pem").write_text(data["public_key"])
for index, case in enumerate(data["cases"]):
    (target / f"vector-{index}.sig").write_text(case["signature_file"])
    (target / f"vector-{index}.meta").write_text("\t".join([
        case["name"], str(case["expected"]).lower(), case["number"],
        case["executable"], case["sha256"]
    ]) + "\n")
PY
  while IFS=$'\t' read -r vector_case vector_name expected_case vector_number vector_executable vector_sha; do
    vector_sig="$work/vector-${vector_case}.sig"
    vector_message="$work/vector-${vector_case}.message"
    vector_signature="$work/vector-${vector_case}.signature"
    mapfile -t vector_lines <"$vector_sig"
    [[ "${#vector_lines[@]}" == 9 ]] || die "共有材料の行数が違う: $vector_case"
    [[ "${vector_lines[0]}" == "ashiato-label 1" ]] || die "共有材料の形が違う: $vector_case"
    actual_case=true
    [[ "${vector_lines[1]}" == "number $vector_number" ]] || actual_case=false
    if [[ "$vector_executable" == ashiato-setup.exe ]] && ! grep -Fqx "sha256 $vector_sha ashiato-setup.exe" "$vector_sig"; then
      actual_case=false
    fi
    printf '%s\n' "${vector_lines[@]:0:8}" >"$vector_message"
    if printf '%s\n' "${vector_lines[8]#signature }" | base64 -d >"$vector_signature" 2>/dev/null && openssl pkeyutl -verify -rawin -pubin -inkey "$vector_public" -in "$vector_message" -sigfile "$vector_signature" >/dev/null 2>&1; then
      :
    else
      actual_case=false
    fi
    [[ "$actual_case" == "$expected_case" ]] || die "共有材料の期待値と実際の判定が違う: $vector_case"
  done < <(for meta in "$work"/vector-*.meta; do
    vector_case="${meta##*vector-}"; vector_case="${vector_case%.meta}"
    printf '%s\t' "$vector_case"
    cat "$meta"
  done)

  mapfile -t vector_lines <"$work/vector-0.sig"
  mapfile -t generated_lines <"$sig"
  [[ "${generated_lines[0]}" == "${vector_lines[0]}" ]] || die 'sign の形の版が共有材料と違う'
  for line in 3 4 5 6; do
    [[ "${generated_lines[$line]}" =~ ^sha256\ [0-9a-f]{64}\ (.+)$ ]] || die 'sign の SHA-256 行の形が違う'
    [[ "${generated_lines[$line]##* }" == "${vector_lines[$line]##* }" ]] || die 'sign の実行ファイル名の形が共有材料と違う'
  done
  [[ "${generated_lines[7]}" =~ ^key\ [0-9a-f]{16}$ ]] || die 'sign の鍵行の形が違う'
  [[ "${generated_lines[8]}" =~ ^signature\ [A-Za-z0-9+/]+=*$ ]] || die 'sign の署名行の形が違う'
  echo '== Scenario: 番号違い・SHA-256 違い・署名違いの署名ファイルを断る'
  sed "s/^number $number$/number 0.2.6/" "$sig" >"$work/wrong-number.sig"; if "$0" verify "$work/wrong-number.sig" "$public" "$work/server.zip" "$work/collector.zip" >/dev/null 2>&1; then die '番号違いを受け入れた'; fi
  sed 's/sha256 [0-9a-f]*/sha256 0000000000000000000000000000000000000000000000000000000000000000/' "$sig" >"$work/wrong-sha.sig"; if "$0" verify "$work/wrong-sha.sig" "$public" "$work/server.zip" "$work/collector.zip" >/dev/null 2>&1; then die 'SHA-256 違いを受け入れた'; fi
  vector_signature_value="${generated_lines[8]#signature }"
  if [[ "${vector_signature_value:0:1}" == A ]]; then tampered_signature_prefix=B; else tampered_signature_prefix=A; fi
  tampered_signature="${tampered_signature_prefix}${vector_signature_value:1}"
  sed "s|^signature .*|signature $tampered_signature|" "$sig" >"$work/wrong-signature.sig"
  if "$0" verify "$work/wrong-signature.sig" "$public" "$work/server.zip" "$work/collector.zip" >/dev/null 2>&1; then die '署名違いを受け入れた'; fi
  echo 'OK: Ed25519 の鍵・署名・4 つの実行ファイルの SHA-256 を検査した'
}

require_tools
case "${1:-}" in
  new|test) [[ $# == 2 ]] || usage; make_key "$1" "$2" ;;
  pub) [[ $# == 2 ]] || usage; public_key "$2" ;;
  sign) [[ $# == 6 ]] || usage; sign_label "$2" "$3" "$4" "$5" "$6" ;;
  verify) [[ $# == 5 ]] || usage; verify_label "$2" "$3" "$4" "$5" ;;
  --self-test) [[ $# == 1 ]] || usage; self_test ;;
  *) usage ;;
esac
