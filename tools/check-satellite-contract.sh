#!/usr/bin/env bash
# 衛星向けの API の契約の検査（ST42 / design D10）。次を見て、当たったものを全部示してから落ちる:
#   1. bin（satellite_api）で作り直した契約とページが、コミットされた docs/satellite-api/ と同じ。
#      ページは口・資格情報の渡し方・断りの種別・版・許諾を示し、相対リンクの先が木にある
#   2. docs/satellite-api/LICENSE が Apache-2.0 の全文で、README.md と CONTRIBUTING.md のライセンスの節が 2 つのライセンスを分けて書く
#   3. 版の一覧の大きい版ごとに契約の写しがあり、info.version が一覧の版と同じ。bin を走らせるときは、版番号を渡して組み直しても契約が変わらない
#   4. 比べる相手の commit の写しと作り直した契約を大きい版ごとに比べ、壊す変更（design D9 の表）が無く、足す変更があれば小さい版が上がっている。
#      比べる相手にその版の写しが無ければ、その版は比べない
# 使い方: check-satellite-contract.sh [--base <commit>] [--generated <フォルダ>] | --self-test
#   --base       比べる相手の commit。渡さなければ HEAD と origin/main の分かれ目
#   --generated  bin を走らせず、このフォルダ（docs/satellite-api/ と同じ並び）の契約とページを作り直したものとして使う
set -euo pipefail

usage() { echo "使い方: $0 [--base <commit>] [--generated <フォルダ>] | --self-test" >&2; exit 2; }

self_test=0
generated=
base=
base_given=0
while [ $# -gt 0 ]; do
  case "$1" in
    --self-test) self_test=1; shift ;;
    --base)
      [ $# -ge 2 ] || usage
      # 空でも「渡された」と数える（比べる相手を引けなかった呼び出し元を、別の相手との比べで通さない）
      base="$2" base_given=1
      shift 2 ;;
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

# 比べる相手の契約（$old）と作り直した契約（$new）の差のうち、落とすものを 1 行ずつ出す（規則は design D9 の表）
COMPARE_JQ='
def old: $old[0];
def new: $new[0];
def METHODS: ["get", "put", "post", "delete", "patch", "head", "options", "trace"];

# 文書の中の $ref を展開する。展開中の参照に戻ったら（自分を指す型）、そこで止める
def expand($doc; $seen):
  if type == "object" and (."$ref" | type) == "string" then
    ."$ref" as $ref
    | if ($seen | index([$ref])) then .
      else
        (if ($ref | startswith("#/")) then $ref[2:] | split("/") | map(gsub("~1"; "/") | gsub("~0"; "~"))
         else error("文書の外の参照: \($ref)") end) as $path
        | ($doc | getpath($path) // error("参照の先が無い: \($ref)")) as $target
        | ($target | expand($doc; $seen + [$ref])) + (del(."$ref") | expand($doc; $seen))
      end
  elif type == "object" then map_values(expand($doc; $seen))
  elif type == "array" then map(expand($doc; $seen))
  else . end;

# 型の中の場所を 1 つずつ。allOf は同じ場所に重ね、oneOf と anyOf は並びの番号で分ける
def walkschema($at):
  if type != "object" then empty
  else
    {at: $at, type: ([.type // empty] | flatten), format: [.format // empty],
     enum: (if has("enum") then .enum elif has("const") then [.const] else null end)},
    ((.required // [])[] as $name | {at: ($at + [".\($name)"]), required: true}),
    ((.properties // {}) | to_entries[] | .key as $name | .value | walkschema($at + [".\($name)"])),
    (.items // empty | walkschema($at + ["[]"])),
    (.additionalProperties | objects | walkschema($at + [".*"])),
    ((.allOf // [])[] | walkschema($at)),
    (("oneOf", "anyOf") as $kind | (.[$kind] // []) | to_entries[] | .key as $i | .value | walkschema($at + ["|\($kind)\($i)"]))
  end;

# 場所ごとの型・形式・選べる値（fields）と、必須の場所（required）
def places:
  reduce walkschema([]) as $e ({fields: {}, required: {}};
    ($e.at | tojson) as $key
    | if $e.required then .required[$key] = $e.at
      else .fields[$key] |= {
        at: $e.at,
        type: ((.type // []) + $e.type | unique),
        format: ((.format // []) + $e.format | unique),
        enum: (if $e.enum == null then .enum elif .enum == null then $e.enum else .enum - (.enum - $e.enum) end)}
      end);

def breaking($rule; $where): {rule: $rule, where: $where, breaking: true};
def adding($rule; $where): {rule: $rule, where: $where, breaking: false};

def shown: if length == 0 then "なし" else map(tostring) | join(",") end;

# 同じ場所の型を比べる。$dir は "request"（衛星が送る側）か "response"
def compare_schema($old; $new; $dir; $where):
  ($old | places) as $a
  | ($new | places) as $b
  | def named($at): ($at | join("") | ltrimstr(".")) as $name | if $name == "" then $where else "\($where) \($name)" end;
    ( ($a.fields | to_entries[]) as {key: $key, value: $was}
      | $b.fields[$key] as $now
      | if $now == null then
          if $dir == "response" then breaking("応答の欄を消す"; named($was.at)) else empty end
        else
          (if $was.type != $now.type then breaking("型を変える"; "\(named($was.at))（\($was.type | shown) → \($now.type | shown)）") else empty end),
          (if $was.format != $now.format then breaking("形式を変える"; "\(named($was.at))（\($was.format | shown) → \($now.format | shown)）") else empty end),
          (if $dir == "request" and $now.enum != null and ($was.enum == null or ($was.enum - $now.enum | length) > 0)
           then breaking("送る側の選べる値を減らす"; "\(named($was.at))（\(if $was.enum == null then "どれでも" else $was.enum | shown end) → \($now.enum | shown)）")
           else empty end)
        end ),
    ( if $dir == "response" then
        ( ($b.fields | to_entries[]) as {key: $key, value: $now}
          | if $a.fields | has($key) then empty else adding("応答の欄を足す"; named($now.at)) end ),
        ( ($a.required | to_entries[]) as {key: $key, value: $at}
          # 欄ごと消えたものは「応答の欄を消す」で出る
          | if ($b.required | has($key)) or (($a.fields | has($key)) and ($b.fields | has($key) | not)) then empty
            else breaking("応答の欄を必須でなくする"; named($at)) end )
      else
        # 足した任意の欄の中の必須は、その欄を送らなければ要らないので、親が前からある場所だけを見る
        ( ($b.required | to_entries[]) as {key: $key, value: $at}
          | if ($a.required | has($key) | not) and ($a.fields | has($at[:-1] | tojson))
            then breaking("送る側に必須を足す"; named($at)) else empty end ),
        ( ($b.fields | to_entries[]) as {key: $key, value: $now}
          | if ($a.fields | has($key)) or ($b.required | has($key)) then empty else adding("任意の送る欄を足す"; named($now.at)) end )
      end );

# 本文（content）を形式ごとに比べる
def compare_content($old; $new; $dir; $where):
  ($old // {}) as $a
  | ($new // {}) as $b
  | ( ($a | keys[]) as $media
      | if $b | has($media) then compare_schema($a[$media].schema; $b[$media].schema; $dir; $where)
        else breaking((if $dir == "response" then "応答の欄を消す" else "形式を変える" end); "\($where) \($media)") end ),
    ( ($b | keys[]) as $media
      | if $a | has($media) then empty
        else adding((if $dir == "response" then "応答の欄を足す" else "任意の送る欄を足す" end); "\($where) \($media)") end );

# 道に置いた引数に、口の引数を重ねる
def parameters($item; $op):
  reduce (($item.parameters // [])[], ($op.parameters // [])[]) as $p ({}; .["\($p.in) \($p.name)"] = $p);
def parameter_schema: .schema // ([(.content // {})[]][0].schema);

def compare_parameters($old; $new; $where):
  ($new | to_entries[]) as {key: $key, value: $now}
  | $old[$key] as $was
  | "\($where) 引数 \($now.name)" as $at
  | if $was == null then
      if $now.required then breaking("送る側に必須を足す"; $at) else adding("任意の送る欄を足す"; $at) end
    else
      (if $now.required and ($was.required | not) then breaking("送る側に必須を足す"; $at) else empty end),
      compare_schema($was | parameter_schema; $now | parameter_schema; "request"; $at)
    end;

def compare_request($old; $new; $where):
  if $new == null then empty
  elif $old == null then
    if $new.required then breaking("送る側に必須を足す"; $where) else adding("任意の送る欄を足す"; $where) end
  else
    (if $new.required and ($old.required | not) then breaking("送る側に必須を足す"; $where) else empty end),
    compare_content($old.content; $new.content; "request"; $where)
  end;

def operations($doc):
  reduce (($doc.paths // {} | expand($doc; [])) | to_entries[]) as {key: $path, value: $item} ({};
    reduce ($item | keys[] | select(IN(METHODS[]))) as $method (.;
      .["\($method | ascii_upcase) \($path)"] = {item: $item, op: $item[$method]}));

# 口の求める資格情報（口に無ければ全体の指定）。並びの違いは数えない
def required_credentials($doc; $op): ($op.security // $doc.security // []) | map(map_values(sort)) | unique;

def compare_responses($old; $new; $name):
  ($old // {}) as $a
  | ($new // {}) as $b
  | ( ($a | keys[]) as $status
      | if $b | has($status) then compare_content($a[$status].content; $b[$status].content; "response"; "\($name) \($status)")
        else breaking("応答の状態の番号を消す"; "\($name) \($status)") end ),
    ( ($b | keys[]) as $status
      | if $a | has($status) then empty else adding("応答の状態の番号を足す"; "\($name) \($status)") end );

def compare_operation($was; $now; $name):
  (if required_credentials(old; $was.op) != required_credentials(new; $now.op)
   then breaking("口の求める資格情報を変える"; $name) else empty end),
  compare_parameters(parameters($was.item; $was.op); parameters($now.item; $now.op); $name),
  compare_request($was.op.requestBody; $now.op.requestBody; "\($name) 本文"),
  compare_responses($was.op.responses; $now.op.responses; $name);

def differences:
  operations(old) as $a
  | operations(new) as $b
  | ( ($a | keys[]) as $name
      | if $b | has($name) then compare_operation($a[$name]; $b[$name]; $name) else breaking("口を消す"; $name) end ),
    ( ($b | keys[]) as $name | if $a | has($name) then empty else adding("口を足す"; $name) end ),
    ( (old.components.securitySchemes // {}) as $was
      | (new.components.securitySchemes // {}) as $now
      | ($was | keys[]) as $name
      | if $now | has($name) | not then breaking("資格情報の方式を消す"; $name)
        elif ($was[$name] | del(.description)) != ($now[$name] | del(.description)) then breaking("資格情報の方式を変える"; $name)
        else empty end ),
    (if old.info.license != new.info.license then breaking("許諾の欄を変える"; "info.license") else empty end);

# "<大きい版>.<小さい版>" を数の並びに
def numbered: .info.version | split(".") | map(tonumber) | if length == 2 then . else error("版の形が違う") end;

[differences]
| (map(select(.breaking) | "壊す変更（\(.rule)）: \(.where)") | unique[]),
  ( map(select(.breaking | not) | "\(.rule) \(.where)") | unique
    | if length > 0 and (new | numbered) <= (old | numbered)
      then "小さい版の上げ忘れ: 足す変更があるのに info.version が比べる相手の \(old.info.version) から上がっていない（今 \(new.info.version)）: \(join("、"))"
      else empty end )
'

# (4) 比べる相手の写しと、作り直した契約の差。コミットされた写しは比べないので、写しの書き換えでは抜けられない
check_compatibility() {
  local commit major copy listed old found line
  if [ "$base_given" -eq 0 ] && ! base="$(git merge-base HEAD origin/main)"; then
    ng "比べる相手を読めない（HEAD と origin/main の分かれ目が無い。--base で渡す）"
    return
  fi
  if ! commit="$(git rev-parse --verify --quiet --end-of-options "$base^{commit}")"; then
    ng "比べる相手を読めない: 「$base」の commit が無い"
    return
  fi
  while read -r major _; do
    copy="$DIR/v$major/openapi.json"
    old="$work/base-v$major.json"
    if ! listed="$(git ls-tree --name-only "$commit" -- "$copy")"; then
      ng "比べる相手を読めない: $commit の木を引けない"
    elif [ -z "$listed" ]; then
      echo "版 $major は比べる相手に写し（$copy）が無いので比べない"
    elif ! git cat-file blob "$commit:$copy" >"$old"; then
      ng "比べる相手を読めない: $commit の $copy を引けない"
    elif ! found="$(jq -rn --slurpfile old "$old" --slurpfile new "$gen/v$major/openapi.json" "$COMPARE_JQ")"; then
      ng "版 $major の契約を比べる相手と比べられない"
    elif [ -n "$found" ]; then
      while IFS= read -r line; do ng "版 $major の$line"; done <<<"$found"
    fi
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
  check_compatibility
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
  "paths": {
    "/satellite/v1/me": {"get": {"summary": "確かめる口", "responses": {
      "200": {"description": "衛星自身", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Me"}}}},
      "403": {"description": "衛星でない", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Refusal"}}}}
    }}},
    "/satellite/v1/probe": {"post": {"summary": "試しの口",
      "parameters": [{"name": "limit", "in": "query", "required": false, "schema": {"type": "integer"}}],
      "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Probe"}}}},
      "responses": {"204": {"description": "受けた"}}
    }}
  },
  "components": {
    "schemas": {
      "Me": {"type": "object", "required": ["satellite", "api_versions"], "properties": {
        "satellite": {"$ref": "#/components/schemas/Identity", "description": "衛星自身"},
        "api_versions": {"type": "array", "items": {"$ref": "#/components/schemas/Served"}}
      }},
      "Identity": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}},
      "Served": {"type": "object", "required": ["sunset"], "properties": {"sunset": {"type": ["string", "null"], "format": "date"}}},
      "Refusal": {"type": "object", "required": ["error"], "properties": {"error": {"type": "string"}}},
      "Probe": {"type": "object", "properties": {"note": {"type": "string"}, "mode": {"type": "string", "enum": ["a", "b"]}}}
    },
    "securitySchemes": {"satellite_credential": {"type": "http", "scheme": "bearer"}}
  },
  "security": [{"satellite_credential": []}]
}
JSON
  cat >"$G/v1/README.md" <<'MD'
# 衛星向け API 版 1.0

許諾: Apache-2.0（[LICENSE](../LICENSE)）。契約: [openapi.json](openapi.json)。[入口](../README.md)

見出し `Authorization: Bearer ashsat_<識別子>_<乱数>` を付ける。

## 口

### `GET /satellite/v1/me`

### `POST /satellite/v1/probe`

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
  echo '{"openapi": "3.1.0", "paths": {"/stays": {"get": {}}, "/drops": {"post": {}}}}' >"$T/docs/openapi.json"
  local file
  for file in README.md CONTRIBUTING.md; do
    printf '# 試し\n\n## ライセンス\n\n本体は AGPL-3.0-only。\n衛星向けの API の契約（`docs/satellite-api/`）は Apache-2.0。\n\n## 次\n\nAGPL-3.0 Apache-2.0 docs/satellite-api/\n' >"$T/$file"
  done
  git -C "$T" init -q
  git -C "$T" config user.email t@example.com
  git -C "$T" config user.name t
  git -C "$T" config commit.gpgsign false
  commit_all base
  BASE="$(git -C "$T" rev-parse HEAD)"
}
commit_all() { git -C "$T" add -A && git -C "$T" commit -q -m "$1"; }
# 比べる相手は $BASE（木の最初の commit。場合ごとに差し替える）
run_tree() { (cd "$T" && bash tools/check-satellite-contract.sh --generated "$G" --base "$BASE" 2>&1); }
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
# 出力に $1 があること
expect_out() {
  local out
  out="$(run_tree)" || true
  grep -qF -- "$1" <<<"$out" || { echo "  FAIL: 「$1」が出ない"; printf '%s\n' "$out" | sed 's/^/    /'; fail=1; }
}
# 作り直した契約を jq の式 $1 で書き換え、コミットされた写しも合わせる（落ちるのは比べる相手との差だけになる）
change_contract() {
  jq "$1" "$G/v1/openapi.json" >"$work/changed.json"
  cp "$work/changed.json" "$G/v1/openapi.json"
  cp "$work/changed.json" "$T/$DIR/v1/openapi.json"
  commit_all contract-change
}
# 版の一覧・契約・ページの版を 1.1 に上げる
bump_minor() {
  sed -i 's/"version": "1\.0"/"version": "1.1"/' "$T/$LIST"
  sed -i 's/衛星向け API 版 1\.0/衛星向け API 版 1.1/' "$T/$DIR/v1/README.md" "$G/v1/README.md"
  sed -i 's/| 1\.0 |/| 1.1 |/' "$T/$DIR/README.md" "$G/README.md"
  change_contract '.info.version = "1.1"'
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

# ---- 比べる相手との壊す変更・小さい版（D9） ----
ME='.paths["/satellite/v1/me"].get'
PROBE='.paths["/satellite/v1/probe"].post'
S='.components.schemas'

new_tree
change_contract 'del(.paths["/satellite/v1/me"])'
echo "== Scenario: 同じ版の中で口を消すと検査が落ちる"
expect_msg "壊す変更（口を消す）: GET /satellite/v1/me"

new_tree
change_contract "del($ME.responses[\"403\"])"
echo "== Scenario: 同じ版の中で口の応答の状態の番号を消すと検査が落ちる"
expect_msg "壊す変更（応答の状態の番号を消す）: GET /satellite/v1/me 403"

new_tree
change_contract "del($S.Me.properties.api_versions) | $S.Me.required -= [\"api_versions\"]"
echo "== Scenario: 同じ版の中で応答の欄を消すと検査が落ちる"
expect_msg "壊す変更（応答の欄を消す）: GET /satellite/v1/me 200 api_versions"

new_tree
change_contract "$S.Me.required -= [\"satellite\"]"
echo "== Scenario: 同じ版の中で応答の欄を必須でなくすると検査が落ちる"
expect_msg "壊す変更（応答の欄を必須でなくする）: GET /satellite/v1/me 200 satellite"

new_tree
change_contract "$S.Identity.properties.id.type = \"integer\""
echo "== Scenario: 同じ版の中で欄の型を変えると検査が落ちる"
expect_msg "壊す変更（型を変える）: GET /satellite/v1/me 200 satellite.id"

new_tree
change_contract "$S.Served.properties.sunset.format = \"date-time\""
echo "== Scenario: 同じ版の中で欄の形式を変えると検査が落ちる"
expect_msg "壊す変更（形式を変える）: GET /satellite/v1/me 200 api_versions[].sunset"

new_tree
change_contract "$S.Probe.required = [\"note\"]"
echo "== Scenario: 同じ版の中で送る側の任意の欄を必須にすると検査が落ちる"
expect_msg "壊す変更（送る側に必須を足す）: POST /satellite/v1/probe 本文 note"

new_tree
change_contract "$S.Probe.properties.kind = {\"type\": \"string\"} | $S.Probe.required = [\"kind\"]"
echo "== Scenario: 同じ版の中で送る側に新しい必須の欄か引数を足すと検査が落ちる"
expect_msg "壊す変更（送る側に必須を足す）: POST /satellite/v1/probe 本文 kind"
new_tree
change_contract "$PROBE.parameters += [{\"name\": \"since\", \"in\": \"query\", \"required\": true, \"schema\": {\"type\": \"string\"}}]"
expect_msg "壊す変更（送る側に必須を足す）: POST /satellite/v1/probe 引数 since"

new_tree
change_contract "$S.Probe.properties.mode.enum = [\"a\"]"
echo "== Scenario: 同じ版の中で送る側の選べる値を減らすと検査が落ちる"
expect_msg "壊す変更（送る側の選べる値を減らす）: POST /satellite/v1/probe 本文 mode"

new_tree
change_contract 'del(.components.securitySchemes.satellite_credential)'
echo "== Scenario: 同じ版の中で資格情報の方式を消すと検査が落ちる"
expect_msg "壊す変更（資格情報の方式を消す）: satellite_credential"

new_tree
change_contract "$ME.security = []"
echo "== Scenario: 同じ版の中で口の求める資格情報を変えると検査が落ちる"
expect_msg "壊す変更（口の求める資格情報を変える）: GET /satellite/v1/me"

new_tree
change_contract '.info.license.identifier = "AGPL-3.0-only"'
echo "== Scenario: 同じ版の中で許諾の欄を変えると検査が落ちる"
expect_msg "壊す変更（許諾の欄を変える）: info.license"

new_tree
change_contract '.paths["/satellite/v1/extra"] = {"get": {"responses": {"204": {"description": "足した口"}}}}'
printf '\n### `GET /satellite/v1/extra`\n' | tee -a "$G/v1/README.md" >>"$T/$DIR/v1/README.md"; commit_all page-add
echo "== Scenario: 口を足したのに小さい版を上げていないと検査が落ち、上げれば通る"
expect_msg "小さい版の上げ忘れ"
expect_msg "口を足す GET /satellite/v1/extra"
bump_minor
expect_ok

new_tree
change_contract "$ME.responses[\"429\"] = {\"description\": \"多すぎる\"}"
echo "== Scenario: 応答の状態の番号を足したのに小さい版を上げていないと検査が落ちる"
expect_msg "小さい版の上げ忘れ"
expect_msg "応答の状態の番号を足す GET /satellite/v1/me 429"

new_tree
change_contract "$S.Probe.properties.tag = {\"type\": \"string\"}"
echo "== Scenario: 任意の送る欄を足したのに小さい版を上げていないと検査が落ちる"
expect_msg "小さい版の上げ忘れ"
expect_msg "任意の送る欄を足す POST /satellite/v1/probe 本文 tag"

new_tree
change_contract "$S.Me.properties.note = {\"type\": \"string\"}"
bump_minor
echo "== Scenario: 応答の欄を足すのは壊す変更に数えない"
expect_ok

new_tree
jq 'del(.paths["/drops"])' "$T/docs/openapi.json" >"$work/changed.json"
cp "$work/changed.json" "$T/docs/openapi.json"; commit_all internal-edit
echo "== Scenario: 内部の口の変更では衛星向けの契約の検査は落ちない"
expect_ok

new_tree
change_contract 'del(.paths["/satellite/v1/me"])'
echo "== Scenario: 写しを書き換えても、比べる相手は行き先の写しなので通らない"
# 作り直したものと写しは同じ。落ちるのは比べる相手との差
expect_msg "壊す変更（口を消す）: GET /satellite/v1/me"

new_tree
echo "== Scenario: 比べる相手を読めないと検査は落ち、その版の写しが無ければ比べずに通る"
BASE=0123456789012345678901234567890123456789
expect_msg "比べる相手を読めない"
BASE=
expect_msg "比べる相手を読めない"
BASE="$(git -C "$T" commit-tree -m empty "$(git -C "$T" mktree </dev/null)")"
expect_ok
expect_out "版 1 は比べる相手に写し（docs/satellite-api/v1/openapi.json）が無いので比べない"

new_tree
change_contract 'del(.paths["/satellite/v1/me"])'
git -C "$T" update-ref refs/remotes/origin/main "$BASE"
echo "== --base を渡さなければ HEAD と origin/main の分かれ目と比べる"
rc=0; out="$(cd "$T" && bash tools/check-satellite-contract.sh --generated "$G" 2>&1)" || rc=$?
{ [ "$rc" -eq 1 ] && grep -qF "壊す変更（口を消す）" <<<"$out"; } || { echo "  FAIL: rc=$rc"; printf '%s\n' "$out" | sed 's/^/    /'; fail=1; }
new_tree
echo "== --base を渡さず origin/main も無いと落ちる"
rc=0; out="$(cd "$T" && bash tools/check-satellite-contract.sh --generated "$G" 2>&1)" || rc=$?
{ [ "$rc" -eq 1 ] && grep -qF "比べる相手を読めない" <<<"$out"; } || { echo "  FAIL: rc=$rc"; printf '%s\n' "$out" | sed 's/^/    /'; fail=1; }

new_tree
change_contract "$PROBE.parameters[0].required = true"
echo "== 任意の引数を必須にすると落ちる"; expect_msg "壊す変更（送る側に必須を足す）: POST /satellite/v1/probe 引数 limit"
new_tree
change_contract "$PROBE.parameters[0].schema.type = \"string\""
echo "== 引数の型を変えると落ちる"; expect_msg "壊す変更（型を変える）: POST /satellite/v1/probe 引数 limit"
new_tree
change_contract ".paths[\"/satellite/v1/probe\"].parameters = [{\"name\": \"since\", \"in\": \"query\", \"required\": true, \"schema\": {\"type\": \"string\"}}]"
echo "== 道に置いた必須の引数も見る"; expect_msg "壊す変更（送る側に必須を足す）: POST /satellite/v1/probe 引数 since"
new_tree
change_contract "$S.Probe.properties.note.enum = [\"x\"]"
echo "== 自由な欄に選べる値を付けると落ちる"; expect_msg "壊す変更（送る側の選べる値を減らす）: POST /satellite/v1/probe 本文 note"
new_tree
change_contract "$ME.responses[\"204\"] = {\"description\": \"足した\"} | $PROBE.requestBody.content = {\"text/plain\": {\"schema\": {\"type\": \"string\"}}}"
echo "== 送る本文の形式を差し替えると落ちる"; expect_msg "壊す変更（形式を変える）: POST /satellite/v1/probe 本文 application/json"
new_tree
change_contract "del($ME.responses[\"200\"].content)"
echo "== 応答の本文を消すと落ちる"; expect_msg "壊す変更（応答の欄を消す）: GET /satellite/v1/me 200 application/json"
new_tree
change_contract ".components.securitySchemes.satellite_credential.scheme = \"basic\""
echo "== 資格情報の方式を変えると落ちる"; expect_msg "壊す変更（資格情報の方式を変える）: satellite_credential"
new_tree
change_contract ".security = []"
echo "== 全体の資格情報の指定を外すと、口ごとに落ちる"; expect_msg "壊す変更（口の求める資格情報を変える）: POST /satellite/v1/probe"
new_tree
change_contract ".components.securitySchemes.satellite_credential.description = \"説明を直した\" | $S.Identity.description = \"説明を直した\""
echo "== 説明だけの直しは通る"; expect_ok
new_tree
change_contract "$S.Probe.properties.more = {\"type\": \"object\", \"required\": [\"x\"], \"properties\": {\"x\": {\"type\": \"string\"}}}"
bump_minor
echo "== 任意の欄の中の必須は、送る側の壊す変更に数えない"; expect_ok
new_tree
# 入れ子の oneOf と、自分を指す型。展開が終わり、中の欄の差も見える
change_contract "$S.Identity.properties.parent = {\"oneOf\": [{\"type\": \"null\"}, {\"\$ref\": \"#/components/schemas/Identity\"}]} | $S.Me.properties.other = {\"oneOf\": [{\"type\": \"null\"}, {\"\$ref\": \"#/components/schemas/Refusal\"}]}"
bump_minor
BASE="$(git -C "$T" rev-parse HEAD)"
echo "== 自分を指す型があっても検査は終わる"; expect_ok
change_contract "del($S.Refusal.properties.error)"
echo "== oneOf の中の欄を消すと落ちる"; expect_msg "壊す変更（応答の欄を消す）: GET /satellite/v1/me 200 other|oneOf1.error"
new_tree
change_contract "$S.Me.properties.satellite = {\"\$ref\": \"#/components/schemas/Missing\"}"
echo "== 参照の先が無いと落ちる"; expect_msg "NG 版 1 の契約を比べる相手と比べられない"

[ "$fail" -eq 0 ] && echo "check-satellite-contract self-test OK" || { echo "check-satellite-contract self-test NG"; exit 1; }
