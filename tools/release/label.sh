#!/usr/bin/env bash
# ラベル（正式版 official・ベータ版 beta）を番号へ動かす操作のうち、読むだけの判定 plan（ST62 D4・D10・D11・D12・D16・D19）。
# plan は配布元へ何も書かない（タグ・リリース・変数・push の要求を出さない）。承認の前に走り、結果は run の要約に出る。
# 組み直さない（build.sh・cargo・gradlew を呼ばない）。配布物は番号の下書き build-<番号> から取り寄せる。
# 使い方: label.sh [--repo <owner/repo>] plan <move|retract> <official|beta> <番号> | --self-test
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
REMOTE="${ASHIATO_LABEL_REMOTE:-origin}"
# 90 日を過ぎた番号はラベルを付けない（D19）
EXPIRE_SECONDS=$((90 * 86400))

die() { echo "NG: $*" >&2; exit 1; }
usage() {
  echo "使い方: $0 [--repo <owner/repo>] plan <move|retract> <official|beta> <番号> | --self-test" >&2
  exit 2
}

check_number() {
  [[ "$1" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "番号の形が違う: $1"
}

# 今の UTC の日時。自己試験だけが ASHIATO_NOW で差し替える
now_utc() { echo "${ASHIATO_NOW:-$(date -u +%Y-%m-%dT%H:%M:%SZ)}"; }

# 配布物の名前の版は <番号>-build（number.sh の expected_names と同じ。D6）
expected_names() {
  local asset="$1-build"
  printf '%s\n' \
    "ashiato-server-${asset}-linux-x86_64.tar.gz" \
    "ashiato-server-${asset}-windows-x86_64.zip" \
    "ashiato-collector-windows-${asset}-x86_64.zip" \
    "ashiato-collector-${asset}.apk" \
    "ashiato-collector-${asset}-unsigned.apk"
}

# 配布元の参照が指す commit（無ければ空）。注釈つきの印は ^{} の行（commit）を優先する
remote_ref_commit() {
  local ref="$1" lines sha name commit=""
  lines=$(git -C "$ROOT" ls-remote "$REMOTE" "$ref" "$ref^{}") || die "配布元の印を読めない"
  while read -r sha name; do
    [[ -n "$sha" ]] || continue
    if [[ "$name" == "$ref^{}" || -z "$commit" ]]; then commit=$sha; fi
  done <<<"$lines"
  echo "$commit"
}

# 番号を 3 つの数字で比べる。左が新しければ 1・同じなら 0・古ければ -1
compare_numbers() {
  local -a a b
  local i
  IFS=. read -ra a <<<"$1"; IFS=. read -ra b <<<"$2"
  for i in 0 1 2; do
    if (( 10#${a[i]} > 10#${b[i]} )); then echo 1; return; fi
    if (( 10#${a[i]} < 10#${b[i]} )); then echo -1; return; fi
  done
  echo 0
}

# 公開リリース v<番号> の説明文の行 ashiato-labels: に、ラベルを持つ番号（無ければ空）。読むだけ
number_of_label() {
  local label="$1" list tag view body line
  list=$(gh release list --limit 1000 --json tagName,isDraft) || die "リリースの一覧を読めない"
  while IFS= read -r tag; do
    [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || continue
    view=$(gh release view "$tag" --json body) || die "公開リリース $tag を読めない"
    body=$(jq -r '.body // ""' <<<"$view")
    line=$(grep -E '^ashiato-labels: ' <<<"$body" | head -n1 || true)
    [[ -n "$line" ]] || continue
    if grep -qwF -- "$label" <<<"${line#ashiato-labels: }"; then echo "${tag#v}"; return 0; fi
  done < <(jq -r '.[] | select(.isDraft | not) | .tagName' <<<"$list")
}

# 効いている例外（期限が今日以降の行）の ID と期限。読むだけ
effective_exceptions() {
  local today="$1"
  [[ -f "$ROOT/osv-scanner.toml" ]] || return 0
  python3 - "$ROOT/osv-scanner.toml" "$today" <<'PY'
import sys, tomllib
with open(sys.argv[1], "rb") as f:
    rows = tomllib.load(f).get("IgnoredVulns", [])
for row in rows:
    until = str(row.get("ignoreUntil", ""))
    if until and until[:10] >= sys.argv[2]:
        print(f"{row.get('id', '')} 期限 {until[:10]}")
PY
}

plan() {
  local op="$1" label="$2" number="$3"
  local shallow tag_commit view body line built_at built now now_text dir tree name have record_tag
  local current beta_current exceptions summary_text target
  local -a missing=() assets=()
  case "$op" in move | retract) ;; *) die "操作は move か retract: $op" ;; esac
  case "$label" in official | beta) ;; *) die "ラベルは official か beta: $label" ;; esac
  check_number "$number"

  # D12: 変数が開いていなければ何もしない
  [[ "${ASHIATO_LABELS_OPEN:-}" == 1 ]] || die "変数 ASHIATO_LABELS_OPEN が開いていない（1 でない）。何も書かない"

  # 浅い木は祖先を決められない
  shallow=$(git -C "$ROOT" rev-parse --is-shallow-repository) || die "履歴が浅いかを確かめられない"
  [[ "$shallow" != true ]] || die "履歴が浅いので、番号が main の祖先かを決められない"

  # D16: タグ build-<番号> が main の祖先
  tag_commit=$(remote_ref_commit "refs/tags/build-$number")
  [[ -n "$tag_commit" ]] || die "番号 $number の印 build-$number が配布元に無い（番号が無い）"
  git -C "$ROOT" cat-file -e "$tag_commit^{commit}" 2>/dev/null || die "印 build-$number の commit $tag_commit が手元に無い"
  git -C "$ROOT" rev-parse --verify -q "refs/remotes/$REMOTE/main" >/dev/null || die "配布元の main を手元で読めない"
  git -C "$ROOT" merge-base --is-ancestor "$tag_commit" "refs/remotes/$REMOTE/main" \
    || die "印 build-$number の commit $tag_commit は main の祖先でない"

  # 下書きの説明文の commit とタグの commit が同じ
  view=$(gh release view "build-$number" --json body,isDraft,assets 2>/dev/null) || die "下書き build-$number を読めない"
  [[ "$(jq -r '.isDraft' <<<"$view")" == true ]] || die "build-$number は下書きでない"
  body=$(jq -r '.body // ""' <<<"$view")
  line=$(grep -E '^ashiato-build: ' <<<"$body" | head -n1 || true)
  [[ "$line" == "ashiato-build: $number $tag_commit" ]] \
    || die "下書きの説明文の commit が印の commit と違う: ${line:-<行が無い>}（印 $tag_commit）"

  # D19: 消した番号・ラベルの無い 90 日を過ぎた番号は、配布物を取り寄せる前に断る
  ! grep -q '^ashiato-pruned:' <<<"$body" || die "番号 $number は配布物を消した番号（ashiato-pruned:）。ラベルを付けない"
  record_tag=$(remote_ref_commit "refs/tags/v$number")
  if [[ -z "$record_tag" ]]; then
    built_at=$(grep -E '^ashiato-built-at: ' <<<"$body" | head -n1 | sed 's/^ashiato-built-at: //' || true)
    if [[ -n "$built_at" ]]; then
      now_text=$(now_utc)
      now=$(date -u -d "$now_text" +%s) || die "今の日時を読めない: $now_text"
      built=$(date -u -d "$built_at" +%s) || die "作った日時を読めない: $built_at"
      (( now - built <= EXPIRE_SECONDS )) || die "番号 $number は作ってから 90 日を過ぎた番号（$built_at）。ラベルを付けない"
    fi
  fi

  # 5 つの配布物
  mapfile -t assets < <(jq -r '.assets[].name' <<<"$view")
  while IFS= read -r name; do
    have=0
    for line in "${assets[@]+"${assets[@]}"}"; do [[ "$line" == "$name" ]] && have=1; done
    (( have )) || missing+=("$name")
  done < <(expected_names "$number")
  (( ${#missing[@]} == 0 )) || die "下書き build-$number に配布物が欠けている: ${missing[*]}"

  # EXIT の trap は関数の外で走るので、置き場は local にしない（die で抜けても消す）
  work=$(mktemp -d "${TMPDIR:-/tmp}/label-plan.XXXXXX")
  trap 'rm -rf "${work:-}"' EXIT
  dir="$work/assets"; tree="$work/tree"
  mkdir -p "$dir" "$tree"
  gh release download "build-$number" --dir "$dir" >/dev/null || die "下書き build-$number の配布物を取り寄せられない"
  "$ROOT/tools/release/check-artifacts.sh" "$dir" --allow-debug-key --expect-version "$number" --asset-version "$number-build" >/dev/null \
    || die "配布物の検査に落ちた"

  # その番号の commit で、凍結と契約と脆弱性を見る
  "$ROOT/tools/check-released-migrations.sh" --candidate "$tag_commit" >/dev/null || die "配った移行の凍結の検査に落ちた"
  "$ROOT/tools/check-contract-version.sh" --candidate "$tag_commit" >/dev/null || die "送信契約の版の検査に落ちた"
  git -C "$ROOT" archive "$tag_commit" | tar -x -C "$tree" || die "番号の commit の木を取り出せない"
  "$ROOT/tools/check-vulns.sh" --number "$number" --artifacts "$dir" --tree "$tree" >/dev/null || die "配る物に入る依存の脆弱性の検査に落ちた"

  # 今のラベルの行（D10・D11）
  current=$(number_of_label "$label")
  beta_current=$(number_of_label beta)
  exceptions=$(effective_exceptions "$(now_utc | cut -c1-10)")

  {
    echo "### ラベルの判定"
    echo "- 操作: $op"
    echo "- ラベル: $label"
    echo "- 今の番号: ${current:-なし}"
    echo "- 次の番号: $number"
    if [[ "$op" == move ]]; then
      if [[ -z "$current" ]]; then
        echo "- 向き: 初めて付ける"
      else
        case "$(compare_numbers "$number" "$current")" in
          -1) echo "- 前の番号へ戻す: $current → $number" ;;
          0) echo "- 向き: 同じ番号（動かない）" ;;
          *) echo "- 向き: 新しい番号へ進める" ;;
        esac
      fi
      if [[ "$label" == official && -n "$beta_current" && "$(compare_numbers "$number" "$beta_current")" == 1 ]]; then
        echo "- ベータ版のラベルも $number へ動く（今は $beta_current）"
      else
        echo "- ベータ版のラベルは動かない"
      fi
    fi
    echo "- 配布物の検査・凍結と契約の検査・依存の脆弱性の検査: 通った"
    echo "- 効いている例外:"
    if [[ -n "$exceptions" ]]; then sed 's/^/  - /' <<<"$exceptions"; else echo "  - なし"; fi
  } >"$work/summary.md"
  summary_text=$(cat "$work/summary.md")
  target="${GITHUB_STEP_SUMMARY:-}"
  if [[ -n "$target" ]]; then echo "$summary_text" >>"$target"; else echo "$summary_text"; fi
}

self_test() {
  local work out rc
  work=$(mktemp -d "${TMPDIR:-/tmp}/label-self-test.XXXXXX")
  trap 'rm -rf "${work:-}"' RETURN
  local bare="$work/origin.git" d="$work/tree" fake="$work/bin" calls="$work/gh-calls" state="$work/gh-state" pushes="$work/pushes"
  local stubs="$work/stub-calls"
  mkdir -p "$fake" "$state/rel" "$state/assets" "$work/tmp"
  : >"$calls"; : >"$pushes"; : >"$stubs"
  local outer_tmp="${TMPDIR:-}"
  export TMPDIR="$work/tmp"

  git init -q --bare -b main "$bare"
  cat >"$bare/hooks/pre-receive" <<EOF
#!/usr/bin/env bash
while read -r old new ref; do echo "\$ref" >>"$pushes"; done
EOF
  chmod +x "$bare/hooks/pre-receive"

  # 偽の gh。リリースは $state/rel/<タグ>.json、配布物は $state/assets/<タグ>/。要求は全部 $calls に残す。書く要求は 98 で断る
  cat >"$fake/gh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >>"${LABEL_FAKE_CALLS:?}"
state="${LABEL_FAKE_STATE:?}"
case "$1 $2" in
  "release view")
    [[ -f "$state/rel/$3.json" ]] || { echo "release not found" >&2; exit 1; }
    cat "$state/rel/$3.json" ;;
  "release list")
    jq -s '[.[] | {tagName: .tagName, isDraft: .isDraft}]' "$state"/rel/*.json ;;
  "release download")
    tag="$3"; shift 3; out=""
    while [[ $# -gt 0 ]]; do
      if [[ "$1" == --dir ]]; then out="$2"; shift 2; else shift; fi
    done
    cp "$state/assets/$tag"/* "$out/" ;;
  *) exit 98 ;;
esac
EOF
  chmod +x "$fake/gh"

  # 使い捨ての木。label.sh は自分の置き場の根の検査を呼ぶので、偽の検査（呼ばれた引数を控える）を置く
  mkdir -p "$d/tools/release"
  cp "$ROOT/tools/release/label.sh" "$d/tools/release/"
  local stub
  for stub in tools/check-released-migrations.sh tools/check-contract-version.sh tools/check-vulns.sh tools/release/check-artifacts.sh; do
    cat >"$d/$stub" <<EOF
#!/usr/bin/env bash
echo "$stub \$*" >>"$stubs"
[[ -z "\${LABEL_FAKE_FAIL:-}" || "\${LABEL_FAKE_FAIL}" != "$stub" ]] || { echo "NG: 偽の検査が落ちた" >&2; exit 1; }
if [[ "$stub" == tools/release/check-artifacts.sh ]]; then [[ "\$(ls "\$1" | wc -l)" == 5 ]] || exit 1; fi
EOF
    chmod +x "$d/$stub"
  done
  cat >"$d/osv-scanner.toml" <<'EOF'
[[IgnoredVulns]]
id = "GHSA-test-aaaa-bbbb"
ignoreUntil = "2027-01-15"
reason = "届かない: 試験"
EOF
  git -C "$d" init -q -b main; git -C "$d" config user.email t@example.com; git -C "$d" config user.name t
  git -C "$d" add .; git -C "$d" commit -q -m base
  git -C "$d" remote add origin "$bare"
  git -C "$d" push -q origin main
  local ls="$d/tools/release/label.sh" now_s=2026-12-04T00:00:00Z
  ago() { date -u -d "$now_s - $1" +%Y-%m-%dT%H:%M:%SZ; }

  # 番号 <n> を作る: main に commit を足し、印 build-<n> を配布元へ置く
  mknum() {
    echo "$1" >"$d/num-$1"; git -C "$d" add -A; git -C "$d" commit -q -m "num $1"
    git -C "$d" push -q origin main
    git -C "$d" tag "build-$1" HEAD; git -C "$d" push -q origin "refs/tags/build-$1"
    git -C "$d" rev-parse HEAD
  }
  # 下書き build-<n>: <n> <commit> [作った日時] [消した印 0|1] [配布物の数]
  mkdraft() {
    local n="$1" c="$2" built="${3:-$(ago '1 days')}" pruned="${4:-0}" count="${5:-5}" body names tag="build-$1"
    body="ashiato-build: $n $c"
    [[ -z "$built" ]] || body+=$'\n'"ashiato-built-at: $built"
    [[ "$pruned" != 1 ]] || body+=$'\n'"ashiato-pruned: 2026-12-01T00:00:00Z"
    names=$(expected_names "$n" | head -n "$count" | jq -R '{name: .}' | jq -s '.')
    jq -n --arg body "$body" --arg tag "$tag" --argjson assets "$names" '{tagName: $tag, isDraft: true, body: $body, assets: $assets}' >"$state/rel/$tag.json"
    mkdir -p "$state/assets/$tag"; rm -f "$state/assets/$tag"/*
    local f
    while IFS= read -r f; do printf '%s\n' "$n" >"$state/assets/$tag/$f"; done < <(expected_names "$n" | head -n "$count")
  }
  # 公開リリース v<n>（ラベルの行つき）
  mkpublic() {
    jq -n --arg tag "v$1" --arg body "ashiato-labels: $2" '{tagName: $tag, isDraft: false, body: $body, assets: []}' >"$state/rel/v$1.json"
  }
  record_tag() { git -C "$d" tag "v$1" "$2"; git -C "$d" push -q origin "refs/tags/v$1"; }
  reset_world() {
    rm -rf "$state/rel" "$state/assets"; mkdir -p "$state/rel" "$state/assets"
    for t in $(git -C "$bare" tag --list 'v[0-9]*'); do git -C "$bare" tag -d "$t" >/dev/null; git -C "$d" tag -d "$t" >/dev/null 2>&1 || true; done
    : >"$calls"; : >"$pushes"; : >"$stubs"
  }
  # 偽の gh の下で、変数を開けて判定を走らせる（$@ は label.sh への引数）
  run_plan() { env -u GITHUB_STEP_SUMMARY PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN=1 ASHIATO_NOW="$now_s" "$ls" "$@" 2>&1; }
  # 配布元へ書く要求（gh の作る・変える・消す・置く・API の書き、git の push）が無い
  no_writes() {
    ! grep -Eq '^release (create|edit|upload|delete)|^api |POST|PATCH|DELETE|^variable |^secret ' "$calls" || { cat "$calls"; return 1; }
    [[ ! -s "$pushes" ]] || { cat "$pushes"; return 1; }
  }
  expect_fail() { # <出力に含む語> -- label.sh への引数…
    local word="$1"; shift 2
    if out=$(run_plan "$@"); then echo "$out"; return 1; fi
    grep -q -- "$word" <<<"$out" || { echo "$out"; return 1; }
  }

  local c5 c3 c7
  c3=$(mknum 0.2.3); c5=$(mknum 0.2.5); c7=$(mknum 0.2.7)

  echo "== Scenario: 下書きに配布物が欠けた番号にはラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c5"
  jq '.assets |= map(select(.name | startswith("ashiato-collector-windows-") | not))' "$state/rel/build-0.2.5.json" >"$state/r.new" && mv "$state/r.new" "$state/rel/build-0.2.5.json"
  expect_fail 'ashiato-collector-windows-0.2.5-build-x86_64.zip' -- plan move official 0.2.5 || return 1
  no_writes || return 1

  echo "== Scenario: 下書きの説明文の commit とタグの commit が違う番号にはラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c3"
  expect_fail '説明文' -- plan move beta 0.2.5 || return 1
  no_writes || return 1

  echo "== Scenario: 番号の無い番号にはラベルを付けない"
  reset_world
  expect_fail '番号が無い' -- plan move official 0.2.9 || return 1
  no_writes || return 1

  echo "== Scenario: main の祖先でない commit の番号にはラベルを付けない"
  reset_world
  git -C "$d" checkout -q -b side; echo s >"$d/side"; git -C "$d" add -A; git -C "$d" commit -q -m side
  local cside; cside=$(git -C "$d" rev-parse HEAD)
  git -C "$d" tag build-0.2.6 "$cside"; git -C "$d" push -q origin refs/tags/build-0.2.6
  git -C "$d" checkout -q main
  mkdraft 0.2.6 "$cside"
  : >"$pushes"
  expect_fail 'main の祖先でない' -- plan move official 0.2.6 || return 1
  no_writes || return 1

  echo "== Scenario: 浅い木では、ラベルの判定は通らない"
  reset_world; mkdraft 0.2.5 "$c5"
  local shallow="$work/shallow"
  git clone -q --depth 1 "file://$bare" "$shallow" 2>/dev/null
  mkdir -p "$shallow/tools/release"; cp "$ls" "$shallow/tools/release/"
  [[ "$(git -C "$shallow" rev-parse --is-shallow-repository)" == true ]] || { echo "浅い木にならなかった"; return 1; }
  if out=$(env -u GITHUB_STEP_SUMMARY PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN=1 "$shallow/tools/release/label.sh" plan move official 0.2.5 2>&1); then echo "$out"; return 1; fi
  grep -q '履歴が浅い' <<<"$out" || { echo "$out"; return 1; }
  no_writes || return 1

  echo "== Scenario: 変数が開いていなければ、ラベルの操作は何も書かない"
  reset_world; mkdraft 0.2.5 "$c5"
  if out=$(PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" env -u ASHIATO_LABELS_OPEN -u GITHUB_STEP_SUMMARY "$ls" plan move beta 0.2.5 2>&1); then echo "$out"; return 1; fi
  grep -q '開いていない' <<<"$out" || { echo "$out"; return 1; }
  no_writes || return 1

  echo "== Scenario: 判定の要約は、ラベルと今の番号と次の番号と効いている例外を出す"
  reset_world; mkdraft 0.2.5 "$c5"; mkpublic 0.2.3 official
  out=$(run_plan plan move official 0.2.5) || { echo "$out"; return 1; }
  for w in official 0.2.3 0.2.5 GHSA-test-aaaa-bbbb 2027-01-15; do grep -q -- "$w" <<<"$out" || { echo "要約に $w が無い"; echo "$out"; return 1; }; done
  # 判定が見るのは、その番号の commit で呼ぶ 3 つの検査と、取り寄せた配布物の検査
  grep -q "check-released-migrations.sh --candidate $c5" "$stubs" && grep -q "check-contract-version.sh --candidate $c5" "$stubs" \
    && grep -q 'check-vulns.sh --number 0.2.5 --artifacts' "$stubs" \
    && grep -q 'check-artifacts.sh .* --allow-debug-key --expect-version 0.2.5 --asset-version 0.2.5-build' "$stubs" || { cat "$stubs"; return 1; }

  echo "== Scenario: 判定の要約は、前の番号へ戻すことと今と次の番号を示す"
  reset_world; mkdraft 0.2.3 "$c3"; mkpublic 0.2.5 official; mkpublic 0.2.3 ""
  out=$(run_plan plan move official 0.2.3) || { echo "$out"; return 1; }
  grep -q '前の番号へ戻す' <<<"$out" && grep -q 0.2.5 <<<"$out" && grep -q 0.2.3 <<<"$out" || { echo "$out"; return 1; }

  echo "== Scenario: 判定の要約は、ベータ版のラベルも動くことを示す"
  reset_world; mkdraft 0.2.7 "$c7"; mkpublic 0.2.5 beta; mkpublic 0.2.3 official
  out=$(run_plan plan move official 0.2.7) || { echo "$out"; return 1; }
  grep -q 'ベータ版のラベルも 0.2.7 へ動く' <<<"$out" || { echo "$out"; return 1; }

  echo "== Scenario: 判定の要約は、GITHUB_STEP_SUMMARY があればそのファイルへ書く"
  reset_world; mkdraft 0.2.5 "$c5"
  local gss="$work/step-summary"; : >"$gss"
  out=$(GITHUB_STEP_SUMMARY="$gss" PATH="$fake:$PATH" LABEL_FAKE_CALLS="$calls" LABEL_FAKE_STATE="$state" ASHIATO_LABELS_OPEN=1 ASHIATO_NOW="$now_s" "$ls" plan move official 0.2.5 2>&1) || { echo "$out"; return 1; }
  grep -q 'GHSA-test-aaaa-bbbb' "$gss" || { echo "要約がファイルへ行かなかった"; cat "$gss"; return 1; }
  ! grep -q 'GHSA-test-aaaa-bbbb' <<<"$out" || { echo "要約が標準出力にも出た"; return 1; }

  echo "== Scenario: 判定の手順は、配布元へ書く要求を出さない"
  reset_world; mkdraft 0.2.5 "$c5"; mkpublic 0.2.3 official
  run_plan plan move official 0.2.5 >/dev/null || return 1
  grep -q '^release download build-0.2.5' "$calls" || { echo "取り寄せの要求が無い"; cat "$calls"; return 1; }
  no_writes || return 1

  echo "== Scenario: ベータ版を経ずに正式版のラベルを付けられる"
  reset_world; mkdraft 0.2.5 "$c5"
  out=$(run_plan plan move official 0.2.5) || { echo "$out"; return 1; }
  ! grep -q 'ベータ版のラベルも' <<<"$out" || { echo "$out"; return 1; }

  echo "== Scenario: 消した番号にはラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c5" "$(ago '92 days')" 1 0
  expect_fail '消した番号' -- plan move beta 0.2.5 || return 1
  no_writes || return 1
  ! grep -q '^release download' "$calls" || { cat "$calls"; return 1; }

  echo "== Scenario: ラベルの無い 90 日を過ぎた番号にはラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c5" "$(ago '91 days')"
  expect_fail '90 日を過ぎた' -- plan move beta 0.2.5 || return 1
  no_writes || return 1
  ! grep -q '^release download' "$calls" || { cat "$calls"; return 1; }

  echo "== Scenario: 記録のタグのある番号には、90 日を過ぎても正式版のラベルを戻せる"
  reset_world; mkdraft 0.2.5 "$c5" "$(ago '120 days')"; record_tag 0.2.5 "$c5"; mkpublic 0.2.7 official
  : >"$pushes"
  out=$(run_plan plan move official 0.2.5) || { echo "$out"; return 1; }
  grep -q '前の番号へ戻す' <<<"$out" || { echo "$out"; return 1; }
  no_writes || return 1

  echo "== 検査が落ちた番号にはラベルを付けない"
  reset_world; mkdraft 0.2.5 "$c5"
  local s
  for s in tools/release/check-artifacts.sh tools/check-released-migrations.sh tools/check-contract-version.sh tools/check-vulns.sh; do
    if out=$(LABEL_FAKE_FAIL="$s" run_plan plan move official 0.2.5); then echo "$s が落ちても通った"; return 1; fi
    no_writes || return 1
  done

  echo "== 判定の台本は、止まっても一時ファイルを残さない"
  [[ -z "$(ls -A "$work/tmp")" ]] || { echo "一時ファイルが残った:"; ls -A "$work/tmp"; return 1; }
  if [[ -n "$outer_tmp" ]]; then export TMPDIR="$outer_tmp"; else unset TMPDIR; fi

  echo "OK: ラベルの判定を確認した"
}

if [[ "${1:-}" == --repo ]]; then
  [[ $# -ge 2 ]] || usage
  export GH_REPO="$2"; shift 2
fi
case "${1:-}" in
  --self-test) self_test ;;
  plan) [[ $# == 4 ]] || usage; plan "$2" "$3" "$4" ;;
  *) usage ;;
esac
