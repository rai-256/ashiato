#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
die() { echo "NG: $*" >&2; exit 1; }
usage() { echo "使い方: $0 <Windows 配布物の置き場>|--self-test" >&2; exit 2; }

self_test() {
  local work key1 private1 private2 raw1 before after out
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-embed-self-test.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  private1="$("$root/tools/release/label-key.sh" test "$work/key1")"
  private2="$("$root/tools/release/label-key.sh" test "$work/key2")"
  key1="$work/key1/label-test-key.pub"
  raw1="$(awk 'BEGIN {p=0} /BEGIN PUBLIC KEY/ {p=1; next} /END PUBLIC KEY/ {p=0} p {printf "%s", $0}' "$key1" | base64 -d | tail -c 32 | od -An -tx1 | tr -d ' \n')"
  echo "== Scenario: 配る組み立ては、リポジトリに置いた公開鍵の署名ファイルを通し、ほかの鍵の署名ファイルを通さない"
  # --self-test は実物の build を行わず、check_embedded の段の順と判定だけを試す。
  mkdir -p "$work/package/server" "$work/package/collector" "$work/bin" "$work/expected"
  for name in ashiato-setup.exe ashiato-server.exe ashiato-updater.exe; do
    printf 'fake\n' >"$work/package/server/$name"
  done
  cat >"$work/package/collector/ashiato-collector-windows.exe" <<SCRIPT
#!/usr/bin/env bash
exit 0
# $raw1
SCRIPT
  chmod +x "$work/package/collector/ashiato-collector-windows.exe"
  (cd "$work/package/server" && zip -q "$work/package/ashiato-server-0.0.1-windows-x86_64.zip" *.exe)
  (cd "$work/package/collector" && zip -q "$work/package/ashiato-collector-windows-0.0.1-x86_64.zip" *.exe)
  # 偽の cargo が組む実行ファイルは、横の署名ファイルの鍵の行と、自分の SHA-256 の行の両方を照らす（実物の守りの縮図）。
  # LABEL_EMBED_FAKE_ACCEPT_ANY=1 のときは何も照らさずに起きる（鍵を確かめない組み立て）
  cat >"$work/bin/cargo" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
mkdir -p "$CARGO_TARGET_DIR/release"
raw="$(awk 'BEGIN {p=0} /BEGIN PUBLIC KEY/ {p=1; next} /END PUBLIC KEY/ {p=0} p {printf "%s", $0}' "$LABEL_EMBED_TEST_KEY" | base64 -d | tail -c 32 | od -An -tx1 | tr -d ' \n')"
if [[ "${LABEL_EMBED_FAKE_ACCEPT_ANY:-}" == 1 ]]; then
  printf '#!/usr/bin/env bash\nexit 0\n' >"$CARGO_TARGET_DIR/release/ashiato-collector-windows.exe"
else
  cat >"$CARGO_TARGET_DIR/release/ashiato-collector-windows.exe" <<'SCRIPT'
#!/usr/bin/env bash
set -euo pipefail
sig="$(dirname "$0")/ashiato-label-0.0.1-build.sig"
grep -Fqx "$LABEL_EMBED_EXPECTED_KEY" "$sig"
grep -Fqx "sha256 $(sha256sum "$0" | cut -d' ' -f1) ashiato-collector-windows.exe" "$sig"
SCRIPT
fi
chmod +x "$CARGO_TARGET_DIR/release/ashiato-collector-windows.exe"
printf '# %s\n' "$raw" >>"$CARGO_TARGET_DIR/release/ashiato-collector-windows.exe"
EOF
  chmod +x "$work/bin/cargo"
  local sig expected_key
  sig="$(cd "$work/expected" && "$root/tools/release/label-key.sh" sign "$private1" 0.0.1 "$(printf '%040d' 0)" "$work/package/ashiato-server-0.0.1-windows-x86_64.zip" "$work/package/ashiato-collector-windows-0.0.1-x86_64.zip")"
  expected_key="$(grep '^key ' "$sig")"
  before="$(cd "$work/package" && sha256sum ./*.zip; ls -A)"
  if ! out="$(LABEL_EMBED_TEST_KEY="$key1" LABEL_EMBED_PUBLIC="$key1" LABEL_EMBED_SIGN_PRIVATE="$private1" LABEL_EMBED_EXPECTED_KEY="$expected_key" PATH="$work/bin:$PATH" check_embedded "$work/package" 2>&1)"; then
    die "自己試験の肯定経路が失敗: $out"
  fi
  # 配布物の置き場の zip は前後で 1 バイトも変わらず、何も足されない（review/code.md R20）
  after="$(cd "$work/package" && sha256sum ./*.zip; ls -A)"
  [[ "$before" == "$after" ]] || die '配布物の置き場の zip を書き換えた'

  # 肯定の起動に使う署名ファイルが別の鍵なら、肯定の起動の段で止まる（理由の文を照らす）
  if out="$(LABEL_EMBED_TEST_KEY="$key1" LABEL_EMBED_PUBLIC="$key1" LABEL_EMBED_SIGN_PRIVATE="$private2" LABEL_EMBED_EXPECTED_KEY="$expected_key" PATH="$work/bin:$PATH" check_embedded "$work/package" 2>&1)"; then
    die '自己試験が別の鍵の署名で起動を通した'
  fi
  grep -Fq '正しい鍵の署名ファイルで PC の収集アプリを起こせない' <<<"$out" ||
    die "肯定の起動の段より前で止まった: $out"

  # 鍵を確かめない組み立ては、肯定の起動を通ったうえで「別の鍵を通したら止める」段で止まる（review/code.md R22）
  if out="$(LABEL_EMBED_FAKE_ACCEPT_ANY=1 LABEL_EMBED_TEST_KEY="$key1" LABEL_EMBED_PUBLIC="$key1" LABEL_EMBED_SIGN_PRIVATE="$private1" LABEL_EMBED_EXPECTED_KEY="$expected_key" PATH="$work/bin:$PATH" check_embedded "$work/package" 2>&1)"; then
    die '自己試験が鍵を確かめない組み立てを通した'
  fi
  grep -Fq '別の鍵で署名したファイルを通した' <<<"$out" ||
    die "別の鍵の段より前で止まった: $out"
  echo "OK: 配る組み立ての鍵の検査を確かめた"
}

# zip を 1 つ組む。Windows の Git Bash には zip が無いので PowerShell に寄せる（build.sh の archive_windows と同じ順。
# review/code.md R21）
make_zip() {
  local archive="$1" file="$2" ps_archive ps_file
  if command -v zip >/dev/null 2>&1; then
    zip -q -j "$archive" "$file"
  elif command -v powershell.exe >/dev/null 2>&1; then
    ps_archive="$archive"; ps_file="$file"
    if command -v cygpath >/dev/null 2>&1; then ps_archive="$(cygpath -w "$archive")"; ps_file="$(cygpath -w "$file")"; fi
    powershell.exe -NoProfile -NonInteractive -Command \
      "Compress-Archive -LiteralPath @('$ps_file') -DestinationPath '$ps_archive' -Force"
  elif command -v pwsh >/dev/null 2>&1; then
    pwsh -NoProfile -NonInteractive -Command \
      "Compress-Archive -LiteralPath @('$file') -DestinationPath '$archive' -Force"
  else
    die 'zip を作る道具が無い（zip / PowerShell）'
  fi
}

check_embedded() {
  local dir="$1" version server collector work private public raw binary packaged_binary sig other_private other_sig sign_private
  [[ -d "$dir" ]] || die "配布物の置き場が無い: $dir"
  server="$(find "$dir" -maxdepth 1 -name 'ashiato-server-*-windows-x86_64.zip' -print -quit)"
  collector="$(find "$dir" -maxdepth 1 -name 'ashiato-collector-windows-*-x86_64.zip' -print -quit)"
  [[ -f "$server" && -f "$collector" ]] || die 'Windows の 2 つの zip が無い'
  version="$(basename "$server" | sed -E 's/^ashiato-server-(.*)-windows-x86_64\.zip$/\1/; s/-build$//')"
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-embed-check.XXXXXX")"
  trap 'rm -rf "${work:-}"' EXIT
  # 配布物の置き場の zip には触らない（CI ではこの置き場が下書きのリリースまで流れる。review/code.md R20）。
  # 読むのは写しだけで、PC の収集アプリの zip は使い捨ての鍵で組んだ実行ファイルだけを入れた別の zip を作る
  mkdir -p "$work/input"
  cp "$server" "$work/input/" || die 'サーバの zip を写せない'
  server="$work/input/$(basename "$server")"
  collector="$work/input/$(basename "$collector")"
  private="$("$root/tools/release/label-key.sh" test "$work/key")"
  public="${LABEL_EMBED_PUBLIC:-$work/key/label-test-key.pub}"
  other_private="$("$root/tools/release/label-key.sh" test "$work/other")"
  git -C "$root" worktree add --detach "$work/tree" HEAD >/dev/null
  trap "git -C '$root' worktree remove --force '$work/tree' >/dev/null 2>&1 || true; rm -rf '$work'" EXIT
  mkdir -p "$work/tree/tools/release/label-keys"
  cp "$public" "$work/tree/tools/release/label-keys/temporary.pub"
  ASHIATO_RELEASE=1 ASHIATO_BUILD_VERSION="$version" CARGO_TARGET_DIR="$work/target" \
    LABEL_EMBED_TEST_KEY="${LABEL_EMBED_TEST_KEY:-$work/tree/tools/release/label-keys/temporary.pub}" \
    cargo build --release -p ashiato-collector-windows --manifest-path "$work/tree/Cargo.toml" >/dev/null ||
    die 'PC の収集アプリを組めない'
  raw="$(awk 'BEGIN {p=0} /BEGIN PUBLIC KEY/ {p=1; next} /END PUBLIC KEY/ {p=0} p {printf "%s", $0}' "$public" | base64 -d | tail -c 32 | od -An -tx1 | tr -d ' \n')"
  binary="$work/target/release/ashiato-collector-windows.exe"
  # strings は Windows の runner で在るかが確かめられていないので、grep で生のバイト列を見る（review/code.md R21）
  grep -Faq "$raw" "$binary" || die 'PC の収集アプリに公開鍵が組み込まれていない'
  make_zip "$collector" "$binary" || die '組み立てた PC の収集アプリを zip に入れられない'
  packaged_binary="$work/packaged/ashiato-collector-windows.exe"
  mkdir -p "$(dirname "$packaged_binary")"
  unzip -p "$collector" ashiato-collector-windows.exe >"$packaged_binary" ||
    die 'zip から PC の収集アプリを取り出せない'
  chmod +x "$packaged_binary"
  cmp -s "$binary" "$packaged_binary" ||
    die 'zip の PC の収集アプリが、検査した組み立てと違う'
  binary="$packaged_binary"
  sign_private="${LABEL_EMBED_SIGN_PRIVATE:-$private}"
  sig="$(cd "$work" && "$root/tools/release/label-key.sh" sign "$sign_private" "$version" "$(git -C "$root" rev-parse HEAD)" "$server" "$collector")" ||
    die '署名ファイルを作れない'
  cp "$sig" "$(dirname "$binary")/$(basename "$sig")" || die '署名ファイルを実行ファイルの横に置けない'
  # 起動の守りを通ったかは `update-check off` で見る（守りを通れば設定を 1 つ書いて 0 で終わり、通らなければ 1）。
  # 定期起動（--scheduled）は、一度も収集していない置き場では守りより前に何もせず終わるので使わない（review/code.md R38）
  # `local -x` で、起こす子にだけ渡し、check_embedded を出たら消える（review/code.md R46 の (3)）
  local -x ASHIATO_BASE_URL=http://127.0.0.1:9 ASHIATO_API_TOKEN=label-embed-check \
    ASHIATO_USER_ID=11111111-1111-1111-1111-111111111111 ASHIATO_DEVICE_ID=pc-label-embed-check
  if [[ -n "${LABEL_EMBED_EXPECTED_KEY:-}" ]]; then
    LABEL_EMBED_EXPECTED_KEY="$LABEL_EMBED_EXPECTED_KEY" ASHIATO_CONFIG_FROM_ENV=1 \
      ASHIATO_STATE_DIR="$work/official/ashiato/collector" \
      LOCALAPPDATA="$work/official" "$binary" --config-from-env update-check off ||
      die '正しい鍵の署名ファイルで PC の収集アプリを起こせない'
  else
    ASHIATO_CONFIG_FROM_ENV=1 ASHIATO_STATE_DIR="$work/official/ashiato/collector" \
      LOCALAPPDATA="$work/official" "$binary" --config-from-env update-check off ||
      die '正しい鍵の署名ファイルで PC の収集アプリを起こせない'
  fi
  "$root/tools/release/check-artifacts.sh" label-verify "$sig" "$public" "$server" "$collector" >/dev/null ||
    die '組み込んだ鍵の署名ファイルを通せない'
  other_sig="$(mkdir -p "$work/other-sig" && cd "$work/other-sig" && "$root/tools/release/label-key.sh" sign "$other_private" "$version" "$(git -C "$root" rev-parse HEAD)" "$server" "$collector")" ||
    die '別の署名ファイルを作れない'
  cp "$other_sig" "$(dirname "$binary")/$(basename "$sig")" || die '別の署名ファイルを置けない'
  if [[ -n "${LABEL_EMBED_EXPECTED_KEY:-}" ]]; then
    label_check=(env "LABEL_EMBED_EXPECTED_KEY=$LABEL_EMBED_EXPECTED_KEY" \
      ASHIATO_CONFIG_FROM_ENV=1 ASHIATO_STATE_DIR="$work/official/ashiato/collector" \
      LOCALAPPDATA="$work/official" "$binary" --config-from-env update-check off)
  else
    label_check=(env ASHIATO_CONFIG_FROM_ENV=1 \
      "ASHIATO_STATE_DIR=$work/official/ashiato/collector" "LOCALAPPDATA=$work/official" \
      "$binary" --config-from-env update-check off)
  fi
  if "${label_check[@]}" >/dev/null 2>&1; then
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
