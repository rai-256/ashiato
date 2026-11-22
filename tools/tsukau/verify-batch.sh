#!/usr/bin/env bash
# 確認バッチの前に「使ってみる席」を呼ぶ台本の、範囲と相手を決める部分（CH21 design D2）。
#
#   tools/tsukau/verify-batch.sh --scopes <tag>   # cwd の確認バッチの作業ツリーから範囲を相手ごとに出す（席は呼ばない）
#   tools/tsukau/verify-batch.sh --self-test
#
# --scopes の出力: 相手を web・pc・android の順に、1 行 = <相手> TAB <ID> TAB <head> TAB <ID> <表題>: <何のためか>
#   <head> は PR のいちばん新しいコミット（merge の 2 つ目の親。D10 の突き合わせに使う）。範囲が空の相手は行が無い。
# 範囲は機械で決める。AI に要約させない。同じ木からは同じ出力になる。
set -euo pipefail

PURPOSE_MAX=120

# $1=tag。確認バッチ <tag> に入れる merge を古い順に「<merge> TAB <head の枝名>」で出す
batch_merges() {
  local tag="$1" log sha subj
  # git の失敗（origin/main が無い・木でない）は握りつぶさず、呼び出し元へ rc≠0 で返す
  log="$(git log --merges --first-parent --reverse --format='%H%x09%s' origin/main..HEAD)" || return 1
  while IFS=$'\t' read -r sha subj; do
    [[ -z "$sha" ]] && continue
    if [[ "$subj" =~ ^verify:\ \#[0-9]+\ (.+)\ を確認バッチ\ (.+)\ に入れる$ ]] && [[ "${BASH_REMATCH[2]}" == "$tag" ]]; then
      printf '%s\t%s\n' "$sha" "${BASH_REMATCH[1]}"
    fi
  done <<<"$log"
}

# $1=ファイル名 → 数えない（試験の置き場）なら 0
is_test_path() {
  case "$1" in
    web/src/__tests__/*|crates/tests/*|crates/*/tests/*|crates/*/*/tests/*|*_tests.rs) return 0 ;;
    collector-android/app/src/test/*|collector-android/app/src/androidTest/*) return 0 ;;
  esac
  return 1
}

# stdin=ファイル名 → 入れる相手（web pc android のうち該当するもの）を 1 行 1 相手で出す
targets_of() {
  local f web=0 pc=0 android=0
  while IFS= read -r f; do
    [[ -z "$f" ]] && continue
    is_test_path "$f" && continue
    case "$f" in
      web/src/*|web/index.html|web/public/*) web=1 ;;
      crates/*|migrations/*|tools/release/*) pc=1 ;;
      collector-android/*) android=1 ;;
    esac
  done
  ((web)) && echo web
  ((pc)) && echo pc
  ((android)) && echo android
  return 0
}

# $1=ID（ST12 / CH21） → 「<ID> <表題>[: <何のためか>]」。文書が無ければ ID だけ
scope_text() {
  local id="$1" doc
  case "$id" in
    ST*) doc="docs/stories/$id.md" ;;
    *) doc="docs/changes/$id.md" ;;
  esac
  python3 -I - "$id" "$doc" "$PURPOSE_MAX" <<'PY'
import re, sys
id_, doc, mx = sys.argv[1], sys.argv[2], int(sys.argv[3])
try:
    text = open(doc, encoding="utf-8").read()
except OSError:
    print(id_)
    raise SystemExit
lines = text.split("\n")
title = ""
if lines and lines[0].strip() == "---":
    for ln in lines[1:]:
        if ln.strip() == "---":
            break
        m = re.match(r"title:\s*(.*)$", ln)
        if m:
            title = m.group(1).strip().strip("\"'")
            break
purpose = ""
in_val = False
para = []
def first_para(p):
    return p[0].strip() if p and not p[0].lstrip().startswith((">", "（")) else ""
for ln in lines + [""]:
    if re.match(r"##\s+価値\s*$", ln):
        in_val, para = True, []
        continue
    if in_val and re.match(r"##\s", ln):
        break
    if not in_val:
        continue
    if ln.strip() == "":
        purpose = first_para(para)
        if purpose:
            break
        para = []
    else:
        para.append(ln)
head = id_ + (" " + title if title else "")
print(head + (": " + purpose[:mx] if purpose else ""))
PY
}

scopes() {
  local tag="$1" sha branch head id t text merges names targets
  local -A seen=()
  local rows=""
  git rev-parse --verify -q origin/main >/dev/null ||
    { echo "verify-batch.sh: origin/main が無い、または git の木ではない（範囲を決められない）" >&2; return 1; }
  merges="$(batch_merges "$tag")" || return 1
  while IFS=$'\t' read -r sha branch; do
    [[ -z "$sha" ]] && continue
    [[ "$branch" =~ (^|/)(st|ch)([0-9]+)- ]] || continue
    id="$(printf '%s%s' "${BASH_REMATCH[2]}" "${BASH_REMATCH[3]}" | tr '[:lower:]' '[:upper:]')"
    head="$(git rev-parse "$sha^2")"
    text="$(scope_text "$id")"
    names="$(git diff --name-only "$sha^1" "$sha")"
    targets="$(targets_of <<<"$names")"
    while IFS= read -r t; do
      [[ -z "$t" ]] && continue
      rows+="$t"$'\t'"$id"$'\t'"$head"$'\t'"$text"$'\n'
    done <<<"$targets"
  done <<<"$merges"
  local want
  for want in web pc android; do
    while IFS=$'\t' read -r t id head text; do
      [[ "$t" == "$want" ]] || continue
      [[ -n "${seen[$t/$id]:-}" ]] && continue
      seen[$t/$id]=1
      printf '%s\t%s\t%s\t%s\n' "$t" "$id" "$head" "$text"
    done <<<"$rows"
  done
}

# ---- 自己試験 ----
T_FAIL=0
check() { # $1=名前 $2=期待 $3=実際
  if [[ "$2" == "$3" ]]; then echo "ok: $1"; else
    echo "NG: $1"; echo "  期待: $2" | sed 's/\t/<TAB>/g'; echo "  実際: $3" | sed 's/\t/<TAB>/g'; T_FAIL=1
  fi
}

# $1=置き場 → origin/main を持つ木を作る（文書は main に置く）
mk_tree() {
  local d="$1"
  git init -q -b main "$d"
  git -C "$d" config user.email t@example.invalid
  git -C "$d" config user.name t
  git -C "$d" config commit.gpgsign false
  mkdir -p "$d/docs/stories" "$d/docs/changes"
  printf -- '---\nid: ST12\ntitle: 1 日の画面\n---\n\n# ST12\n\n## 価値\n\n本人として、1 日の動きを 1 枚で見たい。なぜなら、続かないから。\n\n## 次\n\nx\n' >"$d/docs/stories/ST12.md"
  printf -- '---\nid: CH31\ntitle: 並びを直す\n---\n\n## 価値\n\n（`hx change` の依頼の逐語。…）\n\n## 依頼\n\nx\n' >"$d/docs/changes/CH31.md"
  printf -- '---\nid: CH33\ntitle: 並び\n---\n\n## 価値\n\n> 第 1 回の答えで…\n\n本人として、並びを読みたい。\n' >"$d/docs/changes/CH33.md"
  echo base >"$d/README"
  git -C "$d" add -A
  git -C "$d" commit -q -m base
  git -C "$d" update-ref refs/remotes/origin/main HEAD
  git -C "$d" checkout -q -b batch
}

# $1=木 $2=head の枝名 $3=PR 番号 $4..=変えるファイル
mk_merge() {
  local d="$1" br="$2" pr="$3" f
  shift 3
  git -C "$d" checkout -q -b "$br" origin/main
  for f in "$@"; do
    mkdir -p "$d/$(dirname "$f")"
    echo "$br" >>"$d/$f"
  done
  git -C "$d" add -A
  git -C "$d" commit -q -m "feat: $br"
  git -C "$d" checkout -q batch
  git -C "$d" merge -q --no-ff -m "verify: #$pr $br を確認バッチ t1 に入れる" "$br"
}

# $1=相手 → --scopes のその相手の行の「ID 全文」だけ
ids_of() { printf '%s\n' "$SC" | awk -F'\t' -v t="$1" '$1==t{print $2}' | paste -sd' ' -; }
texts_of() { printf '%s\n' "$SC" | awk -F'\t' -v t="$1" '$1==t{print $4}' | paste -sd'|' -; }

self_test() {
  local t d
  t="$(mktemp -d "${TMPDIR:-/tmp}/ch21-tsukau.XXXXXX")"
  trap 'rm -rf "$t"' EXIT
  local self
  self="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"

  # Scenario: 画面のファイルだけを変えた Story は、画面の相手の範囲に入る
  d="$t/a"; mk_tree "$d"
  mk_merge "$d" feat/st12-day-view 11 web/src/DayView.tsx
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "画面の範囲" "ST12 1 日の画面: 本人として、1 日の動きを 1 枚で見たい。なぜなら、続かないから。" "$(texts_of web)"
  check "PC と携帯は空" "|" "$(texts_of pc)|$(texts_of android)"
  check "head は PR のいちばん新しいコミット" "$(git -C "$d" rev-parse feat/st12-day-view)" "$(printf '%s\n' "$SC" | awk -F'\t' '$1=="web"{print $3}')"

  # Scenario: 画面の入口と公開のファイルを変えたものも、画面の相手の範囲に入る
  d="$t/b"; mk_tree "$d"
  mk_merge "$d" feat/ch34-a 12 web/index.html
  mk_merge "$d" feat/ch35-b 13 web/public/icon.svg
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "画面は CH34・CH35" "CH34 CH35" "$(ids_of web)"
  check "PC は空" "" "$(ids_of pc)"

  # Scenario: サーバか PC のアプリか配る形の組み立てを変えたものは、PC の相手の範囲に入る
  d="$t/c"; mk_tree "$d"
  mk_merge "$d" feat/ch30-x 14 crates/updater/src/lib.rs
  mk_merge "$d" feat/st40-y 15 migrations/202611200000_x.sql
  mk_merge "$d" feat/ch32-v 16 tools/release/build.sh
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "PC は CH30・ST40・CH32" "CH30 ST40 CH32" "$(ids_of pc)"
  check "画面と携帯は空" "|" "$(ids_of web)|$(ids_of android)"

  # Scenario: 携帯の収集アプリを変えたものは、携帯の相手の範囲に入る
  d="$t/d"; mk_tree "$d"
  mk_merge "$d" feat/st41-p 17 collector-android/app/src/main/kotlin/dev/ashiato/collector/A.kt
  mk_merge "$d" feat/ch36-q 18 collector-android/app/build.gradle.kts
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "携帯は ST41・CH36" "ST41 CH36" "$(ids_of android)"
  check "画面と PC は空" "|" "$(ids_of web)|$(ids_of pc)"

  # Scenario: 両方を変えたものは、両方の範囲に入る
  d="$t/e"; mk_tree "$d"
  mk_merge "$d" feat/st20-z 19 web/src/App.tsx crates/server/src/lib.rs
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "画面と PC の両方に ST20" "ST20|ST20" "$(ids_of web)|$(ids_of pc)"

  # Scenario: 文書や道具だけ・試験だけを変えたものは、どの範囲にも入らない
  d="$t/f"; mk_tree "$d"
  mk_merge "$d" feat/ch40-a 20 docs/testing.md tools/verify-prep.sh
  mk_merge "$d" feat/ch41-b 21 web/e2e/a.spec.ts web/src/__tests__/a.test.ts
  mk_merge "$d" feat/ch42-c 22 crates/server/src/stay_tests.rs crates/collector-windows/tests/runtime_windows.rs
  mk_merge "$d" feat/ch43-d 23 collector-android/app/src/test/kotlin/A.kt collector-android/app/src/androidTest/kotlin/B.kt
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "どの範囲も空" "" "$SC"

  # Scenario: 価値の節の注記と引用は飛ばし、無ければ表題だけを範囲に書く
  d="$t/g"; mk_tree "$d"
  mk_merge "$d" feat/ch31-w 24 web/src/App.tsx
  mk_merge "$d" feat/ch33-u 25 web/src/B.tsx
  SC="$(cd "$d" && "$self" --scopes t1)"
  check "注記・引用を飛ばす" "CH31 並びを直す|CH33 並び: 本人として、並びを読みたい。" "$(texts_of web)"

  # Scenario: 同じ木から 2 度求めると、同じ範囲になる
  d="$t/e"
  check "2 度とも同じ" "$(cd "$d" && "$self" --scopes t1 | sha256sum)" "$(cd "$d" && "$self" --scopes t1 | sha256sum)"
  d="$t/g"
  check "2 度とも同じ（文書つき）" "$(cd "$d" && "$self" --scopes t1 | sha256sum)" "$(cd "$d" && "$self" --scopes t1 | sha256sum)"

  # 別の回の merge は入れない
  d="$t/h"; mk_tree "$d"
  git -C "$d" checkout -q -b feat/st12-x origin/main; echo a >"$d/web.txt"; mkdir -p "$d/web/src"; echo a >"$d/web/src/X.tsx"
  git -C "$d" add -A; git -C "$d" commit -q -m x; git -C "$d" checkout -q batch
  git -C "$d" merge -q --no-ff -m "verify: #9 feat/st12-x を確認バッチ t0 に入れる" feat/st12-x
  check "別の tag は入れない" "" "$(cd "$d" && "$self" --scopes t1)"

  # origin/main が無い木・git の木でない所では、空を出さず rc≠0 で止まる
  d="$t/i"; mkdir -p "$d"; git init -q -b main "$d"
  local rc=0
  (cd "$d" && "$self" --scopes t1 >/dev/null 2>&1) || rc=$?
  check "origin/main が無ければ rc≠0" "1" "$rc"
  rc=0
  (cd "$t" && GIT_DIR="$t/no-such-git-dir" "$self" --scopes t1 >/dev/null 2>&1) || rc=$?
  check "git の木でなければ rc≠0" "1" "$rc"

  trap - EXIT
  rm -rf "$t"
  if ((T_FAIL)); then echo "verify-batch --self-test: 失敗"; exit 1; fi
  echo "verify-batch --self-test: ok"
}

case "${1:-}" in
  --self-test) self_test ;;
  --scopes)
    [[ -n "${2:-}" ]] || { echo "使い方: verify-batch.sh --scopes <tag>" >&2; exit 2; }
    scopes "$2" ;;
  *) echo "使い方: verify-batch.sh --scopes <tag> | --self-test" >&2; exit 2 ;;
esac
