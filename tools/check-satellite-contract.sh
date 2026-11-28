#!/usr/bin/env bash
# 衛星向けの API の契約の検査（ST42 / design D10）。次を見て、当たったものを全部示してから落ちる:
#   1. bin（satellite_api）で作り直した契約とページが、コミットされた docs/satellite-api/ と同じ。
#      ページは口・資格情報の渡し方・断りの種別・版・許諾を示し、相対リンクの先が木にある
#   2. docs/satellite-api/LICENSE が Apache-2.0 の全文で、README.md と CONTRIBUTING.md のライセンスの節が 2 つのライセンスを分けて書く
#   3. 版の一覧の大きい版ごとに契約の写しがあり、info.version が一覧の版と同じ。bin を走らせるときは、版番号を渡して組み直しても契約が変わらない
# 使い方: check-satellite-contract.sh [--generated <フォルダ>] | --self-test
#   --generated  bin を走らせず、このフォルダ（docs/satellite-api/ と同じ並び）の契約とページを作り直したものとして使う
set -euo pipefail

usage() { echo "使い方: $0 [--generated <フォルダ>] | --self-test" >&2; exit 2; }

self_test=0
generated=
while [ $# -gt 0 ]; do
  case "$1" in
    --self-test) self_test=1; shift ;;
    --generated)
      [ $# -ge 2 ] || usage
      generated="$(cd "$2" && pwd)" || exit 2
      shift 2 ;;
    *) usage ;;
  esac
done

cd "$(dirname "$0")/.."
ROOT="$PWD"

DIR=docs/satellite-api
LIST=$DIR/versions.json
LICENSE_TEXT=tools/licenses/texts/Apache-2.0.txt
# 版のページが示す断りの種別（design D5）
REFUSALS="unauthorized not_satellite unsupported_version not_found method_not_allowed internal"

work="$(mktemp -d "${TMPDIR:-/tmp}/satellite-contract.XXXXXX")"
trap 'rm -rf "$work"' EXIT

bad=0
ng() { echo "  NG $*"; bad=1; }

# 版の一覧の「大きい版 版」を 1 行ずつ。形が違うか 1 つも無ければ失敗する（何も見ずに通さない）
listed_versions() {
  jq -er '.versions | if length == 0 then error("版が無い") else .[] end
    | if (.major | type) == "number" and (.version | type) == "string" then "\(.major) \(.version)" else error("項目の形が違う") end' "$LIST"
}

# bin を組み立てて、実行ファイルの道を出す。$1 は組み立てに渡す版番号（無ければ、環境にあっても渡さない）
build_bin() {
  env -u ASHIATO_BUILD_VERSION ${1:+"ASHIATO_BUILD_VERSION=$1"} \
    cargo build -q -p ashiato-server --bin satellite_api --message-format=json-render-diagnostics |
    jq -er 'select(.reason == "compiler-artifact" and .target.name == "satellite_api") | .executable // empty'
}

# 版の一覧の版ごとの契約とページを bin（$1）で $2 に作る
generate() {
  local bin="$1" out="$2" major
  while read -r major _; do
    mkdir -p "$out/v$major"
    "$bin" contract "$major" >"$out/v$major/openapi.json" || return 1
    "$bin" page "$major" >"$out/v$major/README.md" || return 1
  done <<<"$versions"
  "$bin" index >"$out/README.md"
}

# 版番号を渡して作り直した契約が、版の一覧の版のままで、渡さないもの（$gen）と同じことを見る。
# 版は組み立て時に埋め込まれるので、版番号を渡して組み直す。build.rs は出所の版と数字の違う版番号で組み立てを止めるので、
# 組み立てには <出所の数字>-beta.2 を渡し、作り直しの実行には 0.4.0-beta.2 を渡す
check_build_version() {
  local source given bin major version file got
  echo "== Scenario: 衛星向けの契約の版は、版の一覧の版で、渡した版番号に依らない"
  if ! source="$(cargo metadata --no-deps --format-version 1 |
    jq -er '.packages[] | select(.name == "ashiato-server") | .version')"; then
    ng "出所の版を読めない"
    return
  fi
  given="${source%%-*}-beta.2"
  if ! bin="$(build_bin "$given")"; then
    ng "版番号 $given を渡すと bin（satellite_api）を組み立てられない"
    return
  fi
  while read -r major version; do
    file="$work/versioned-v$major.json"
    if ! ASHIATO_BUILD_VERSION=0.4.0-beta.2 "$bin" contract "$major" >"$file"; then
      ng "版番号を渡すと版 $major の契約を作れない"
      continue
    fi
    got="$(jq -r '.info.version' "$file")"
    [ "$got" = "$version" ] || ng "版 $major の契約の info.version が $got（版の一覧は $version）"
    diff -u "$gen/v$major/openapi.json" "$file" || ng "版 $major の契約が、渡した版番号で変わる"
  done <<<"$versions"
}

# (1) 作り直したものとコミットされたものの差
check_drift() {
  local major file
  local files=(README.md)
  while read -r major _; do
    files+=("v$major/openapi.json" "v$major/README.md")
  done <<<"$versions"
  for file in "${files[@]}"; do
    if [ ! -f "$gen/$file" ]; then
      ng "$DIR/$file を作り直したものが無い"
    elif [ ! -f "$DIR/$file" ]; then
      ng "$DIR/$file が無い"
    elif ! diff -u "$DIR/$file" "$gen/$file"; then
      ng "$DIR/$file がコードの作り直しと違う（cargo run -p ashiato-server --bin satellite_api -- で作り直す）"
    fi
  done
}

# $1 のページが $2 の文字列を含む
page_has() { grep -qF -- "$2" "$1" || ng "$1 に $2 が無い"; }

# ページの相対リンクの先が、git が持つ木の中にある
check_links() {
  local page="$1" target path
  while IFS= read -r target; do
    case "$target" in '' | '#'* | http://* | https://* | mailto:*) continue ;; esac
    path="$(realpath -m --relative-to="$ROOT" "$(dirname "$page")/${target%%#*}")"
    case "$path" in
      .. | ../*) ng "$page の相対リンク $target が木の外を指す" ;;
      *) [ -e "$path" ] && [ -n "$(git ls-files -- "$path")" ] || ng "$page の相対リンク $target の先が木に無い" ;;
    esac
  done < <(grep -oE '\]\([^)]*\)' "$page" | sed 's/^](//; s/)$//')
}

# (1) の続き: ページが示すものと相対リンク
check_pages() {
  local major version page contract operation refusal index=$DIR/README.md
  echo "== Scenario: 衛星向けの契約のページは、口・資格情報の渡し方・断りの種別・版・許諾を示す"
  check_drift
  [ -f "$index" ] || return 0
  page_has "$index" 'Apache-2.0'
  page_has "$index" '## 版の一覧'
  check_links "$index"
  while read -r major version; do
    page="$DIR/v$major/README.md"
    contract="$DIR/v$major/openapi.json"
    page_has "$index" "$version"
    page_has "$index" "(v$major/README.md)"
    [ -f "$page" ] || continue
    page_has "$page" 'Authorization: Bearer ashsat_'
    page_has "$page" "$version"
    page_has "$page" 'Apache-2.0'
    for refusal in $REFUSALS; do page_has "$page" "\`$refusal\`"; done
    if [ -f "$contract" ]; then
      while IFS= read -r operation; do
        page_has "$page" "\`$operation\`"
      done < <(jq -r '.paths | to_entries[] | .key as $path | .value | keys[]
        | select(IN("get", "put", "post", "delete", "patch", "head", "options", "trace")) | "\(ascii_upcase) \($path)"' "$contract")
    fi
    check_links "$page"
  done <<<"$versions"
}

# 「## ライセンス」の節の本文
license_section() { awk '/^## / { in_sec = ($0 ~ /^## ライセンス/); next } in_sec' "$1"; }

# (2) 許諾
check_license() {
  local file word section
  echo "== Scenario: 契約の置き場の LICENSE は Apache-2.0 の全文で、README と CONTRIBUTING は 2 つのライセンスを分けて書く"
  cmp -s "$LICENSE_TEXT" "$DIR/LICENSE" || ng "$DIR/LICENSE が $LICENSE_TEXT と違う"
  for file in README.md CONTRIBUTING.md; do
    section="$(license_section "$file")"
    for word in AGPL-3.0 Apache-2.0 "$DIR/"; do
      grep -qF -- "$word" <<<"$section" || ng "$file のライセンスの節に $word が無い"
    done
  done
}

# (3) 版の一覧と契約の写し
check_versions() {
  local major version copy got
  while read -r major version; do
    copy="$DIR/v$major/openapi.json"
    if [ ! -f "$copy" ]; then
      ng "$copy が無い（版の一覧 $LIST に大きい版 $major がある）"
      continue
    fi
    got="$(jq -r '.info.version' "$copy")" || got=読めない
    [ "$got" = "$version" ] || ng "版の一覧と契約の版が違う: $copy の info.version は $got、$LIST は $version"
  done <<<"$versions"
}

# 今いる git の木を検査する。0: 通る / 1: 落ちる
check_tree() {
  if ! versions="$(listed_versions)"; then
    echo "  NG 版の一覧 $LIST を読めない・版が無い"
    return 1
  fi
  gen="$generated"
  if [ -z "$gen" ]; then
    local bin
    gen="$work/generated"
    if ! { bin="$(build_bin)" && generate "$bin" "$gen"; }; then
      echo "  NG bin（satellite_api）で契約かページを作れない"
      return 1
    fi
    check_build_version
  fi
  check_pages
  check_license
  check_versions
  [ "$bad" -eq 0 ] && echo "衛星向けの契約の検査 OK" || echo "衛星向けの契約の検査 NG"
  return "$bad"
}

if [ "$self_test" -eq 0 ]; then
  check_tree
  exit $?
fi

# ---- --self-test: 使い捨ての git の木と、作り直したものの代わりの材料（--generated）で場合を走らせる ----
fail=0
n=0

# 木を作る: 何も食い違わない最初の commit。作り直したものの材料 $G は木の外に置く
new_tree() {
  n=$((n + 1))
  T="$work/t$n"
  G="$work/g$n"
  mkdir -p "$T/$DIR/v1" "$T/tools/licenses/texts" "$G/v1"
  # CI と同じ呼び方（別の bash・errexit が効く）で確かめるため、台本の写しを木に置く
  cp "$ROOT/tools/check-satellite-contract.sh" "$T/tools/"
  cp "$ROOT/$LICENSE_TEXT" "$T/$LICENSE_TEXT"
  cp "$ROOT/$LICENSE_TEXT" "$T/$DIR/LICENSE"
  echo '{"versions": [{"major": 1, "version": "1.0", "sunset": null, "notice": null}]}' >"$T/$LIST"
  cat >"$G/v1/openapi.json" <<'JSON'
{
  "openapi": "3.1.0",
  "info": {"title": "試しの契約", "license": {"name": "Apache-2.0", "identifier": "Apache-2.0"}, "version": "1.0"},
  "paths": {"/satellite/v1/me": {"get": {"summary": "確かめる口", "responses": {"200": {"description": "衛星自身"}}}}}
}
JSON
  cat >"$G/v1/README.md" <<'MD'
# 衛星向け API 版 1.0

許諾: Apache-2.0（[LICENSE](../LICENSE)）。契約: [openapi.json](openapi.json)。[入口](../README.md)

見出し `Authorization: Bearer ashsat_<識別子>_<乱数>` を付ける。

## 口

### `GET /satellite/v1/me`

## 断りの種別

`unauthorized` `not_satellite` `unsupported_version` `not_found` `method_not_allowed` `internal`

[型](#型)
MD
  cat >"$G/README.md" <<'MD'
# 衛星向け API

許諾: Apache-2.0（[LICENSE](LICENSE)）

## 版の一覧

| 版 | ページ |
|---|---|
| 1.0 | [版 1](v1/README.md) |
MD
  cp "$G/README.md" "$T/$DIR/README.md"
  cp "$G/v1/openapi.json" "$G/v1/README.md" "$T/$DIR/v1/"
  local file
  for file in README.md CONTRIBUTING.md; do
    printf '# 試し\n\n## ライセンス\n\n本体は AGPL-3.0-only。\n衛星向けの API の契約（`docs/satellite-api/`）は Apache-2.0。\n\n## 次\n\nAGPL-3.0 Apache-2.0 docs/satellite-api/\n' >"$T/$file"
  done
  git -C "$T" init -q
  git -C "$T" config user.email t@example.com
  git -C "$T" config user.name t
  git -C "$T" config commit.gpgsign false
  commit_all base
}
commit_all() { git -C "$T" add -A && git -C "$T" commit -q -m "$1"; }
run_tree() { (cd "$T" && bash tools/check-satellite-contract.sh --generated "$G" 2>&1); }
# 通る場合（印の echo は呼ぶ側に literal で置く。check_scenarios.py が literal を拾う）
expect_ok() {
  local out rc=0
  out="$(run_tree)" || rc=$?
  if [ "$rc" -ne 0 ]; then
    echo "  FAIL: rc=$rc（期待 0）"; printf '%s\n' "$out" | sed 's/^/    /'
    fail=1
  fi
}
# 落ちる場合は出力に $1 が含まれること（どの検査で落ちたかを見る）
expect_msg() {
  local out rc=0
  out="$(run_tree)" || rc=$?
  if [ "$rc" -ne 1 ] || ! grep -qF -- "$1" <<<"$out"; then
    echo "  FAIL: rc=$rc で「$1」が出ない"; printf '%s\n' "$out" | sed 's/^/    /'
    fail=1
  fi
}
# コミットされた写しと作り直した材料の両方を同じに書き換える（作り直しとの差でなく、中身の検査に当てる）
edit_both() {
  sed -i "$2" "$T/$DIR/$1" "$G/$1"
  commit_all "edit-$1"
}

new_tree
echo "== 食い違いの無い木は通る"; expect_ok

new_tree
sed -i 's/確かめる口/確かめる穴/' "$T/$DIR/v1/openapi.json"; commit_all contract-drift
echo "== Scenario: コミットされた衛星向けの契約がコードとずれると検査が落ちる"
expect_msg "NG docs/satellite-api/v1/openapi.json が"

new_tree
sed -i '/^## 口$/d' "$T/$DIR/v1/README.md"; commit_all page-drift
echo "== Scenario: コミットされた衛星向けの契約のページがコードとずれると検査が落ちる"
expect_msg "NG docs/satellite-api/v1/README.md が"
new_tree
sed -i '/^## 版の一覧$/d' "$T/$DIR/README.md"; commit_all index-drift
expect_msg "NG docs/satellite-api/README.md が"

new_tree
sed -i '0,/Apache License/s//Apache Licence/' "$T/$DIR/LICENSE"; commit_all license-edit
echo "== Scenario: LICENSE が違うか、README か CONTRIBUTING の節が契約のライセンスを書いていないと検査が落ちる"
expect_msg "NG docs/satellite-api/LICENSE"
new_tree
# 節の外（「## 次」の下）には Apache-2.0 が残る。節の中だけを見る
sed -i '/^衛星向けの/s/Apache-2\.0/別の許諾/' "$T/CONTRIBUTING.md"; commit_all contributing-edit
expect_msg "NG CONTRIBUTING.md のライセンスの節に Apache-2.0 が無い"
new_tree
sed -i '/^本体は/s/AGPL-3\.0-only/本体の許諾/' "$T/README.md"; commit_all readme-edit
expect_msg "NG README.md のライセンスの節に AGPL-3.0 が無い"
new_tree
sed -i '/^衛星向けの/s/docs\/satellite-api\//契約の置き場/' "$T/README.md"; commit_all readme-dir-edit
expect_msg "NG README.md のライセンスの節に docs/satellite-api/ が無い"

new_tree
sed -i 's/"version": "1.0"/"version": "1.1"/' "$T/$LIST"; commit_all list-edit
echo "== Scenario: 版の一覧と契約の版が食い違うと検査が落ちる"
expect_msg "版の一覧と契約の版が違う"
new_tree
echo '{"versions": [{"major": 1, "version": "1.0", "sunset": null, "notice": null}, {"major": 2, "version": "2.0", "sunset": null, "notice": null}]}' >"$T/$LIST"; commit_all list-add
expect_msg "NG docs/satellite-api/v2/openapi.json が無い"
new_tree
echo '{"versions": []}' >"$T/$LIST"; commit_all list-empty
echo "== 版の一覧に版が 1 つも無いと落ちる"; expect_msg "版の一覧"

new_tree
edit_both v1/README.md 's/`method_not_allowed` //'
echo "== ページに断りの種別が欠けていると落ちる"; expect_msg "NG docs/satellite-api/v1/README.md に \`method_not_allowed\` が無い"
new_tree
edit_both v1/README.md 's/^### `GET .*$/### 口の名前なし/'
echo "== ページに契約の口が欠けていると落ちる"; expect_msg "に \`GET /satellite/v1/me\` が無い"
new_tree
edit_both README.md 's/(v1\/README\.md)/(v1\/openapi.json)/'
echo "== 入口に版のページへのリンクが欠けていると落ちる"; expect_msg "に (v1/README.md) が無い"

new_tree
edit_both v1/README.md 's/(openapi\.json)/(missing.json#x)/'
echo "== ページの相対リンクの先が木に無いと落ちる"; expect_msg "missing.json"
new_tree
edit_both README.md 's/(LICENSE)/(..\/..\/..\/outside)/'
: >"$work/outside"
echo "== ページの相対リンクが木の外を指すと落ちる"; expect_msg "outside"

new_tree
sed -i 's/確かめる口/確かめる穴/' "$T/$DIR/v1/openapi.json"
sed -i 's/Apache License/Apache Licence/' "$T/$DIR/LICENSE"; commit_all two-problems
echo "== 最初に落ちたところで止めず、当たったものを全部示す"
expect_msg "NG docs/satellite-api/v1/openapi.json が"
expect_msg "NG docs/satellite-api/LICENSE"

[ "$fail" -eq 0 ] && echo "check-satellite-contract self-test OK" || { echo "check-satellite-contract self-test NG"; exit 1; }
