#!/usr/bin/env bash
# 配った移行の凍結の検査（ST48 / design D9）。
# 配った印（タグ v*）の版にある移行は、名前も前進側の中身も変えない・消さない。
# 配った版を持つ他人の DB は、その移行を当て済みで、後から変えても当て直されない。
# 直したければ直さずに新しい版を足す。戻し手順（.down.sql）は見ない。
# 印が 0 個なら通す。浅い木では印を数えずに落とす。
# 本人の機器の commit の移行の例外（ST64 D9）: migrations/LINEAGE の `rewritten <名前> <直しの移行> # sha256=<64 桁>` は、
#   中身が本人の機器の commit と同じか、記録した sha256 と同じ（今回認めた中身）ときだけ通す。それ以外の書き換えは落ちる。
#   本人の機器の commit にある移行の rewritten の行に sha256 が無い・形が違う・2 つあるときも落ちる（fail-closed）。
# 使い方: check-released-migrations.sh [--self-test | --candidate <commit>]
#   --candidate <commit>  その commit をラベルを付ける番号（印 build-<番号> を持つ）とみなし、記録のタグ（v[0-9]*）のある
#     全番号と HEAD のそれぞれと、移行の名前と中身（.down.sql は見ない）を比べる（ST62 D2）。候補より前の番号の
#     記録のタグにある移行が候補に無ければ落とす。取り出せない commit・浅い木は落とす
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
REQUIRED_OWNER_COMMIT=de49710d1389d8eb50fc94b97bf246b50e2616b4

# ORDER の版の名前（# 行と空行は読まない）
order_names() { grep -Ev '^[[:space:]]*(#|$)'; }

# 内容の sha256（64 桁の16進数）を標準出力へ。道具が無ければ失敗
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum | cut -d' ' -f1
  elif command -v shasum >/dev/null 2>&1; then shasum -a 256 | cut -d' ' -f1
  else return 1; fi
}

# HEAD の migrations/LINEAGE の rewritten の行から、例外として認めた中身の sha256 を読む（ST64 D9）。
# 結果は連想配列 owner_exc に入れる: 値は 64 桁の sha256、形が違えば BAD:<行>
declare -A owner_exc=()
read_owner_exceptions() {
  local text line body comment kind name fix extra hashes count
  owner_exc=()
  text="$(git show HEAD:migrations/LINEAGE 2>/dev/null)" || return 0
  while IFS= read -r line || [ -n "$line" ]; do
    body="${line%%#*}"
    comment=""
    [ "$body" = "$line" ] || comment="${line#*#}"
    read -r kind name fix extra <<< "$body"
    [ "${kind:-}" = rewritten ] || continue
    [ -n "${name:-}" ] || continue
    hashes="$(grep -oE '(^|[[:space:]])sha256=[^[:space:]]*' <<< "$comment" | sed -E 's/^[[:space:]]*sha256=//')" || true
    count="$(grep -c . <<< "$hashes")" || true
    if [ -z "${fix:-}" ] || [ -n "${extra:-}" ] || [ "$count" -ne 1 ] || ! [[ "$hashes" =~ ^[0-9a-f]{64}$ ]] \
      || [ -n "${owner_exc[$name]+x}" ]; then
      owner_exc["$name"]="BAD:$line"
    else
      owner_exc["$name"]="$hashes"
    fi
  done <<< "$text"
}

# 今いる git の木を検査する。0: 通る / 1: 落ちる
check_tree() {
  local tags all_tags tag name bad=0 shallow owner_file owner_commits owner_commit
  # 問い合わせが失敗したら浅くないとはみなさない（ST52 final review R17）
  if ! shallow="$(git rev-parse --is-shallow-repository)"; then
    echo "履歴が浅いかを確かめられない"
    return 1
  fi
  if [ "$shallow" = true ]; then
    echo "履歴が浅いので配った印を数えられない"
    return 1
  fi
  all_tags="$(git tag --list 'v[0-9]*')"
  for tag in $all_tags; do
    if ! git rev-parse --verify "$tag^{commit}" >/dev/null 2>&1; then
      echo "  NG 印 $tag の commit を読み取れない（タグの取り寄せが足りない可能性）"
      return 1
    fi
  done
  tags="$(git tag --merged HEAD --list 'v[0-9]*')"
  owner_file="tools/release/owner-installed.txt"
  if [ ! -f "$owner_file" ] && [ -n "$REQUIRED_OWNER_COMMIT" ]; then
    echo "  NG 本人の機器に入った版の一覧 $owner_file が無い"
    bad=1
  fi
  owner_commits=""
  if [ -f "$owner_file" ]; then
    while IFS= read -r owner_commit || [ -n "$owner_commit" ]; do
      owner_commit="${owner_commit%%#*}"
      owner_commit="${owner_commit#${owner_commit%%[![:space:]]*}}"
      owner_commit="${owner_commit%${owner_commit##*[![:space:]]}}"
      [ -n "$owner_commit" ] || continue
      if ! [[ "$owner_commit" =~ ^[0-9a-fA-F]{40}$ ]]; then
        echo "  NG 本人の機器の commit が 40 桁の16進数でない: $owner_commit"
        bad=1
        continue
      fi
      if ! git rev-parse --verify "$owner_commit^{commit}" >/dev/null 2>&1; then
        echo "  NG 本人の機器の commit $owner_commit を読み取れない（一覧の取り寄せが足りない可能性）"
        bad=1
        continue
      fi
      owner_commits+="$owner_commit\n"
    done < "$owner_file"
    if [ -z "$owner_commits" ]; then
      echo "  NG 本人の機器に入った版の一覧が空"
      bad=1
    fi
  fi
  if [ -n "$REQUIRED_OWNER_COMMIT" ] && ! grep -Eq "^[[:space:]]*$REQUIRED_OWNER_COMMIT[[:space:]]*(#.*)?$" "$owner_file" 2>/dev/null; then
    echo "  NG 本人の機器の commit $REQUIRED_OWNER_COMMIT が一覧に無い"
    bad=1
  fi
  if [ -z "$tags" ] && [ -z "$owner_commits" ]; then
    [ "$bad" -eq 0 ] && echo "配った印が 0 個（タグ v* が無い）: 検査する対象が無い" || echo "配った移行の凍結 NG"
    return "$bad"
  fi
  local cur_order
  cur_order="$(order_names < migrations/ORDER)"
  for tag in $tags; do
    local old_order
    if ! old_order="$(git show "$tag:migrations/ORDER" 2>/dev/null)"; then
      echo "  NG 印 $tag の migrations/ORDER を取り出せない（タグの取り寄せが足りない可能性）"
      bad=1
      continue
    fi
    while IFS= read -r name; do
      [ -n "$name" ] || continue
      if ! printf '%s\n' "$cur_order" | grep -xF -- "$name" >/dev/null; then
        echo "  NG 移行 $name は印 $tag の版にあるが、今の ORDER に無い（消した・名前を変えた）"
        bad=1
      elif ! git diff --quiet "$tag" HEAD -- "migrations/$name.sql"; then
        echo "  NG 移行 $name の中身が印 $tag の版から変わっている（直さずに新しい版を足す）"
        bad=1
      fi
    done < <(printf '%s\n' "$old_order" | order_names)
  done
  read_owner_exceptions
  while IFS= read -r owner_commit; do
    [ -n "$owner_commit" ] || continue
    local old_order
    if ! old_order="$(git show "$owner_commit:migrations/ORDER" 2>/dev/null)"; then
      echo "  NG 本人の機器の commit $owner_commit の migrations/ORDER を取り出せない"
      bad=1
      continue
    fi
    while IFS= read -r name; do
      [ -n "$name" ] || continue
      local exc="${owner_exc[$name]:-}" actual
      if [ "${exc#BAD:}" != "$exc" ]; then
        echo "  NG migrations/LINEAGE の例外の行の形が違う（rewritten <名前> <直しの移行> # sha256=<64 桁> を 1 つ）: ${exc#BAD:}"
        bad=1
      fi
      if ! printf '%s\n' "$cur_order" | grep -qxF -- "$name"; then
        echo "  NG 移行 $name は本人の機器の commit $owner_commit にあるが、今の ORDER に無い（消した・名前を変えた）"
        bad=1
      elif ! git diff --quiet "$owner_commit" HEAD -- "migrations/$name.sql"; then
        if [ -z "$exc" ]; then
          echo "  NG 移行 $name の中身が本人の機器の commit $owner_commit から変わっている（直さずに新しい版を足す）"
          bad=1
        elif [ "${exc#BAD:}" = "$exc" ]; then
          if ! actual="$(git show "HEAD:migrations/$name.sql" | sha256_of)" || [ -z "$actual" ]; then
            echo "  NG 移行 $name の sha256 を計算できない"
            bad=1
          elif [ "$actual" != "$exc" ]; then
            echo "  NG 移行 $name の中身が、本人の機器の commit $owner_commit とも、migrations/LINEAGE の例外で認めた中身（sha256=$exc）とも違う（直さずに新しい版を足す）"
            bad=1
          else
            echo "  例外 移行 $name は migrations/LINEAGE で認めた中身（sha256=$exc）"
          fi
        fi
      fi
    done < <(printf '%s\n' "$old_order" | order_names)
  done <<< "$(printf '%b' "$owner_commits")"
  [ "$bad" -eq 0 ] && echo "配った移行の凍結 OK" || echo "配った移行の凍結 NG"
  return "$bad"
}

# 候補の commit $1 を、ラベルを付ける番号とみなして検査する。0: 通る / 1: 落ちる
check_candidate() {
  local cand="$1" shallow cand_commit cand_order cand_num="" name bad=0 tag ref label older
  if ! shallow="$(git rev-parse --is-shallow-repository)"; then
    echo "履歴が浅いかを確かめられない"
    return 1
  fi
  if [ "$shallow" = true ]; then
    echo "履歴が浅いので配った印を数えられない"
    return 1
  fi
  if ! cand_commit="$(git rev-parse --verify -q "$cand^{commit}")"; then
    echo "  NG 候補の commit $cand を取り出せない"
    return 1
  fi
  if ! cand_order="$(git show "$cand_commit:migrations/ORDER" 2>/dev/null | order_names)" || [ -z "$cand_order" ]; then
    echo "  NG 候補 $cand の migrations/ORDER を取り出せない"
    return 1
  fi
  # 候補の番号: その commit に付いた印 build-<番号> のうち、番号の順で最後のもの
  local names
  names="$(git tag --points-at "$cand_commit" --list 'build-[0-9]*' | grep -E '^build-[0-9]+\.[0-9]+\.[0-9]+$' | sed 's/^build-/v/')" || true
  if [ -n "$names" ]; then
    cand_num="$(printf '%s\n' "$names" | "$ROOT/tools/release/version.sh" order | tail -n1)" || cand_num=""
    cand_num="${cand_num#v}"
  fi
  if [ -z "$cand_num" ]; then
    echo "  NG 候補 $cand に番号の印 build-<番号> が無い（番号を決められない）"
    return 1
  fi
  local tags
  tags="$(git tag --list 'v[0-9]*')"
  for tag in $tags; do
    if ! git rev-parse --verify "$tag^{commit}" >/dev/null 2>&1; then
      echo "  NG 印 $tag の commit を読み取れない（タグの取り寄せが足りない可能性）"
      return 1
    fi
  done
  # 比べる相手: 記録のタグのある全番号と HEAD。older=yes は候補より前の番号
  for ref in $tags HEAD; do
    label="$ref"; older=no
    if [ "$ref" != HEAD ]; then
      older="$(printf '%s\n' "$ref" "v$cand_num" | "$ROOT/tools/release/version.sh" order | awk -v n=1 'NR<=n')" || {
        echo "  NG 印 $ref と候補の番号 $cand_num の順を決められない"; bad=1; continue; }
      if [ "$older" = "$ref" ] && [ "$ref" != "v$cand_num" ]; then older=yes; else older=no; fi
    fi
    local other_order
    if ! other_order="$(git show "$ref:migrations/ORDER" 2>/dev/null | order_names)"; then
      echo "  NG $label の migrations/ORDER を取り出せない（タグの取り寄せが足りない可能性）"
      bad=1
      continue
    fi
    while IFS= read -r name; do
      [ -n "$name" ] || continue
      if printf '%s\n' "$other_order" | grep -xF -- "$name" >/dev/null; then
        if [ "$(git rev-parse -q --verify "$cand_commit:migrations/$name.sql" 2>/dev/null)" != "$(git rev-parse -q --verify "$ref:migrations/$name.sql" 2>/dev/null)" ]; then
          echo "  NG 移行 $name の中身が候補（番号 $cand_num）と $label で違う"
          bad=1
        fi
      elif [ "$older" = no ]; then
        echo "  NG 移行 $name は候補（番号 $cand_num）にあるが、新しい側の $label に無い（消した・名前を変えた）"
        bad=1
      fi
    done <<<"$cand_order"
    if [ "$older" = yes ]; then
      while IFS= read -r name; do
        [ -n "$name" ] || continue
        if ! printf '%s\n' "$cand_order" | grep -xF -- "$name" >/dev/null; then
          echo "  NG 移行 $name は前の番号の $label にあるが、候補（番号 $cand_num）に無い"
          bad=1
        fi
      done <<<"$other_order"
    fi
  done
  [ "$bad" -eq 0 ] && echo "候補 $cand_num の移行 OK" || echo "候補 $cand_num の移行 NG"
  return "$bad"
}

case "${1:-}" in
  --self-test) REQUIRED_OWNER_COMMIT="" ;;
  --candidate)
    [ $# -eq 2 ] || { echo "使い方: $0 [--self-test | --candidate <commit>]"; exit 2; }
    check_candidate "$2"; exit $? ;;
  '') check_tree; exit $? ;;
  *) echo "使い方: $0 [--self-test | --candidate <commit>]"; exit 2 ;;
esac

# ---- --self-test: 使い捨ての git の木で 7 つの場合を走らせる ----
work="$(mktemp -d "${TMPDIR:-/tmp}/released-migrations.XXXXXX")"
trap 'rm -rf "$work"' EXIT
fail=0
n=0

# 木を作る: 版 a と b を持つ最初の commit。印は付けない
new_tree() {
  n=$((n + 1))
  T="$work/t$n"
  REQUIRED_OWNER_COMMIT=""
  mkdir -p "$T/migrations"
  git -C "$T" init -q
  git -C "$T" config user.email t@example.com
  git -C "$T" config user.name t
  git -C "$T" config commit.gpgsign false
  printf '# c\n202001010000_a\n\n202001010001_b\n' >"$T/migrations/ORDER"
  for v in 202001010000_a 202001010001_b; do
    echo "CREATE TABLE $v();" >"$T/migrations/$v.sql"
    echo "DROP TABLE $v;" >"$T/migrations/$v.down.sql"
  done
  git -C "$T" add -A
  git -C "$T" commit -q -m base
}
commit_all() { git -C "$T" add -A && git -C "$T" commit -q -m "$1"; }
tag_v1() { git -C "$T" tag v1.0.0; }
# 期待: $1=0 通る / 1 落ちる（印の echo は呼ぶ側に literal で置く。check_scenarios.py が literal を拾う）
expect() {
  local want="$1" needle="${2:-}" rc=0 out
  out="$(cd "$T" && check_tree 2>&1)" || rc=$?
  if [ "$rc" -ne "$want" ]; then
    echo "  FAIL: rc=$rc（期待 $want）"; printf '%s\n' "$out" | sed 's/^/    /'
    fail=1
  elif [ -n "$needle" ] && ! printf '%s\n' "$out" | grep -Fqx -- "$needle"; then
    echo "  FAIL: 出力に期待する行が無い: $needle"; printf '%s\n' "$out" | sed 's/^/    /'
    fail=1
  fi
}

new_tree; tag_v1
echo "ALTER TABLE x;" >>"$T/migrations/202001010000_a.sql"; commit_all edit
echo "Scenario: 配った版にある移行の中身を変えると、検査が落ちる"; expect 1

new_tree; tag_v1
git -C "$T" rm -q migrations/202001010001_b.sql migrations/202001010001_b.down.sql
printf '202001010000_a\n' >"$T/migrations/ORDER"; commit_all rm
echo "Scenario: 配った版にある移行を消すと、検査が落ちる"; expect 1

new_tree; tag_v1
git -C "$T" mv migrations/202001010001_b.sql migrations/202001010002_b.sql
git -C "$T" mv migrations/202001010001_b.down.sql migrations/202001010002_b.down.sql
printf '202001010000_a\n202001010002_b\n' >"$T/migrations/ORDER"; commit_all rename
echo "Scenario: 配った版にある移行の名前を変えると、検査が落ちる"; expect 1

new_tree
echo "ALTER TABLE x;" >>"$T/migrations/202001010000_a.sql"; commit_all edit
echo "Scenario: 配った印が無ければ、検査は通る"; expect 0

new_tree; tag_v1
echo "ALTER TABLE x;" >"$T/migrations/202001010002_c.sql"
echo "DROP x;" >"$T/migrations/202001010002_c.down.sql"
echo 202001010002_c >>"$T/migrations/ORDER"; commit_all add
echo "ALTER TABLE y;" >>"$T/migrations/202001010002_c.sql"; commit_all edit-new
echo "Scenario: 配った印の後に足した移行は、変えても通る"; expect 0

new_tree; tag_v1
echo "-- changed" >>"$T/migrations/202001010000_a.down.sql"; commit_all edit-down
echo "Scenario: 配った版にある移行の戻し手順は、変えても通る"; expect 0

# 印の指す commit が無い木: 元の台本どおり、印の ref だけ置いて commit の実体は持たない
new_tree
echo 0123456789abcdef0123456789abcdef01234567 >"$T/.git/refs/tags/v1.0.0"
echo "Scenario: 配った印の版を読めなければ、検査は通らない"; expect 1

# 祖先でない印は数えず、枝の祖先の印は数え、開発版の印も配った印にしない
new_tree; git -C "$T" tag v0.3.0
git -C "$T" checkout -qb side
echo 'CREATE TABLE side_only();' >"$T/migrations/202001010002_side.sql"
echo 'DROP TABLE side_only;' >"$T/migrations/202001010002_side.down.sql"
echo 202001010002_side >>"$T/migrations/ORDER"
git -C "$T" add -A; git -C "$T" commit -q -m side-migration; git -C "$T" tag v0.3.1
git -C "$T" checkout -q -
echo 'CREATE TABLE main_only();' >"$T/migrations/202001010002_side.sql"
echo 'DROP TABLE main_only;' >"$T/migrations/202001010002_side.down.sql"
echo 202001010002_side >>"$T/migrations/ORDER"
git -C "$T" add -A; git -C "$T" commit -q -m main-migration
echo "Scenario: 今の木の祖先でない印は、配った移行の検査で数えない"; expect 0

new_tree; git -C "$T" tag v0.3.0
git -C "$T" checkout -qb main-with-beta
echo 'CREATE TABLE beta_only();' >"$T/migrations/202001010002_beta.sql"
echo 'DROP TABLE beta_only;' >"$T/migrations/202001010002_beta.down.sql"
echo 202001010002_beta >>"$T/migrations/ORDER"
git -C "$T" add -A; git -C "$T" commit -q -m beta-migration; git -C "$T" tag v0.4.0-beta.1
git -C "$T" checkout -qb release/0.3 v0.3.0
echo "Scenario: 修正の枝の上では、枝の祖先の印を数える"; expect 0
# nightly の版の移行を後から変えても通る（nightly を配った印に数えれば落ちる。code_verify R28）
new_tree; git -C "$T" tag nightly
echo "ALTER TABLE x;" >>"$T/migrations/202001010000_a.sql"; commit_all edit-after-nightly
echo "Scenario: 開発版の印は、配った印に数えない"; expect 0
# 番号の印 build-<番号> も配った印に数えない（今の数え方は v[0-9]*）。数えれば、後から変えた移行で落ちる
new_tree; git -C "$T" tag build-0.2.0
echo next >"$T/next"; commit_all numbered; git -C "$T" tag build-0.2.1
echo "ALTER TABLE x;" >>"$T/migrations/202001010000_a.sql"; commit_all edit-after-numbers
echo "Scenario: 番号の印は、配った印に数えない"; expect 0

# ---- 本人の機器に入った版の凍結 ----
new_tree
mkdir -p "$T/tools/release"
OWNER_COMMIT="$(git -C "$T" rev-parse HEAD)"
printf '%s\n' "$OWNER_COMMIT" >"$T/tools/release/owner-installed.txt"
REQUIRED_OWNER_COMMIT="$OWNER_COMMIT"
echo "ALTER TABLE x;" >>"$T/migrations/202001010000_a.sql"; commit_all owner-edit
echo "== Scenario: 本人の機器に入った版の移行を変えると、配った移行の検査が落ちる"; expect 1

new_tree
mkdir -p "$T/tools/release"
OWNER_COMMIT="$(git -C "$T" rev-parse HEAD)"
printf '%s\n' "$OWNER_COMMIT" >"$T/tools/release/owner-installed.txt"
REQUIRED_OWNER_COMMIT="$OWNER_COMMIT"
echo 'CREATE TABLE c();' >"$T/migrations/202001010002_c.sql"
echo 'DROP TABLE c;' >"$T/migrations/202001010002_c.down.sql"
echo 202001010002_c >>"$T/migrations/ORDER"; commit_all owner-add
echo "== Scenario: 本人の機器に入った版の後に移行を足すのは止めない"; expect 0

new_tree
mkdir -p "$T/tools/release"
REQUIRED_OWNER_COMMIT=""
printf '0123456789abcdef0123456789abcdef01234567\n' >"$T/tools/release/owner-installed.txt"
echo "== Scenario: 一覧の commit を読めなければ、検査は落ちる"; expect 1 "  NG 本人の機器の commit 0123456789abcdef0123456789abcdef01234567 を読み取れない（一覧の取り寄せが足りない可能性）"

new_tree
mkdir -p "$T/tools/release"
OWNER_COMMIT="$(git -C "$T" rev-parse HEAD)"
echo other >"$T/other"; commit_all other-owner
OTHER_COMMIT="$(git -C "$T" rev-parse HEAD)"
printf '%s\n' "$OTHER_COMMIT" >"$T/tools/release/owner-installed.txt"
REQUIRED_OWNER_COMMIT="$OWNER_COMMIT"
echo "== Scenario: リポジトリの一覧から本人の機器の commit を消すと、検査は落ちる"; expect 1 "  NG 本人の機器の commit $OWNER_COMMIT が一覧に無い"

# ---- 本人の機器に入った版の移行の例外（ST64 D9。LINEAGE の rewritten と sha256 で認めた中身に固定する） ----
owner_exception_tree() { # 本人の機器の commit の後に移行 a を書き換え、直しの移行 c を足した木
  new_tree
  mkdir -p "$T/tools/release"
  OWNER_COMMIT="$(git -C "$T" rev-parse HEAD)"
  REQUIRED_OWNER_COMMIT="$OWNER_COMMIT"
  printf '%s\n' "$OWNER_COMMIT" >"$T/tools/release/owner-installed.txt"
  echo "ALTER TABLE guard;" >>"$T/migrations/202001010000_a.sql"
  echo 'CREATE TABLE c();' >"$T/migrations/202001010002_c.sql"
  echo 'DROP TABLE c;' >"$T/migrations/202001010002_c.down.sql"
  echo 202001010002_c >>"$T/migrations/ORDER"
  A_SHA="$(sha256_of <"$T/migrations/202001010000_a.sql")"
}
owner_exception_tree
printf 'rewritten 202001010000_a 202001010002_c # sha256=%s 認めた書き換え\n' "$A_SHA" >"$T/migrations/LINEAGE"; commit_all owner-exception
echo "本人の機器の commit の移行でも、LINEAGE の例外で認めた中身なら通る"; expect 0
echo "ALTER TABLE again;" >>"$T/migrations/202001010000_a.sql"; commit_all owner-exception-edit-again
echo "例外で認めた移行を更に書き換えると、検査は落ちる"; expect 1

owner_exception_tree
printf 'rewritten 202001010000_a 202001010002_c # 認めた書き換え\n' >"$T/migrations/LINEAGE"; commit_all owner-exception-nohash
echo "例外の行に sha256 が無ければ、検査は落ちる"; expect 1 "  NG migrations/LINEAGE の例外の行の形が違う（rewritten <名前> <直しの移行> # sha256=<64 桁> を 1 つ）: rewritten 202001010000_a 202001010002_c # 認めた書き換え"

owner_exception_tree
printf 'rewritten 202001010000_a 202001010002_c # sha256=%s\n' "${A_SHA:0:40}" >"$T/migrations/LINEAGE"; commit_all owner-exception-shorthash
echo "例外の行の sha256 の形が違えば、検査は落ちる"; expect 1 "  NG migrations/LINEAGE の例外の行の形が違う（rewritten <名前> <直しの移行> # sha256=<64 桁> を 1 つ）: rewritten 202001010000_a 202001010002_c # sha256=${A_SHA:0:40}"

new_tree
mkdir -p "$T/tools/release"
printf '%s\n' "$(git -C "$T" rev-parse HEAD)" >"$T/tools/release/owner-installed.txt"
echo 'CREATE TABLE c();' >"$T/migrations/202001010002_c.sql"
echo 'DROP TABLE c;' >"$T/migrations/202001010002_c.down.sql"
echo 202001010002_c >>"$T/migrations/ORDER"
printf 'rewritten 202001010000_a 202001010002_c # 中身は変えていないが sha256 が無い\n' >"$T/migrations/LINEAGE"; commit_all owner-exception-nohash-unchanged
# 落ちた理由も照らす（rc だけでは、別の理由で落ちても通る。review/code.md R29）
echo "中身が同じでも、本人の機器の commit の移行の例外の行に sha256 が無ければ、検査は落ちる"; expect 1 "  NG migrations/LINEAGE の例外の行の形が違う（rewritten <名前> <直しの移行> # sha256=<64 桁> を 1 つ）: rewritten 202001010000_a 202001010002_c # 中身は変えていないが sha256 が無い"

# ---- ST62: 候補（ラベルを付ける番号）の検査 ----
# 期待: $1=終了コード、$2=候補の commit、残りは出力に含まれるべき文字列
expect_cand() {
  local want="$1" commit="$2" rc=0 out
  shift 2
  out="$(cd "$T" && check_candidate "$commit" 2>&1)" || rc=$?
  if [ "$rc" -ne "$want" ]; then
    echo "  FAIL: rc=$rc（期待 $want）"; printf '%s\n' "$out" | sed 's/^/    /'; fail=1
  fi
  local want_msg
  for want_msg in "$@"; do
    if ! printf '%s\n' "$out" | grep -F -- "$want_msg" >/dev/null; then
      echo "  FAIL: 出力に「$want_msg」が無い"; printf '%s\n' "$out" | sed 's/^/    /'; fail=1
    fi
  done
}
# 番号 0.2.10 の commit（印 build-0.2.10）と、その後に移行 a の中身を変えた番号 0.2.20（記録のタグ v0.2.20）の木
numbered_tree() {
  new_tree; git -C "$T" tag build-0.2.10
  CAND="$(git -C "$T" rev-parse HEAD)"
}
second_number() {
  commit_all "$1"; git -C "$T" tag build-0.2.20; git -C "$T" tag -a -m "ashiato-label: official" v0.2.20
}

numbered_tree
echo "ALTER TABLE x;" >>"$T/migrations/202001010000_a.sql"; second_number edit-a
echo "Scenario: 中身の違う移行を持つ古い番号には、ラベルを付けない"; expect_cand 1 "$CAND" 202001010000_a v0.2.20

numbered_tree
echo "ALTER TABLE x;" >>"$T/migrations/202001010000_a.sql"; commit_all edit-head
echo "Scenario: main の HEAD と移行が食い違う番号には、ラベルを付けない"; expect_cand 1 "$CAND" 202001010000_a HEAD

numbered_tree
echo "CREATE TABLE c();" >"$T/migrations/202001010002_c.sql"
echo "DROP TABLE c;" >"$T/migrations/202001010002_c.down.sql"
echo 202001010002_c >>"$T/migrations/ORDER"; second_number add-c
echo "-- changed" >>"$T/migrations/202001010000_a.down.sql"; commit_all edit-down
echo "Scenario: 移行がそろっている古い番号には、ラベルを付けられる"; expect_cand 0 "$CAND"

# 候補より前の番号の記録のタグにある移行が、候補に無ければ落ちる
new_tree; git -C "$T" tag -a -m "ashiato-label: beta" v0.2.5; git -C "$T" tag build-0.2.5
echo "CREATE TABLE c();" >"$T/migrations/202001010002_c.sql"
echo "DROP TABLE c;" >"$T/migrations/202001010002_c.down.sql"
echo 202001010002_c >>"$T/migrations/ORDER"; commit_all add-c; git -C "$T" tag build-0.2.10
git -C "$T" rm -q migrations/202001010001_b.sql migrations/202001010001_b.down.sql
printf '202001010000_a\n202001010002_c\n' >"$T/migrations/ORDER"; commit_all rm-b; CAND="$(git -C "$T" rev-parse HEAD)"; git -C "$T" tag build-0.2.20
echo "候補より前の番号の記録のタグにある移行が、候補に無ければ落ちる"; expect_cand 1 "$CAND" 202001010001_b v0.2.5

# 候補にある移行が、新しい側の番号の記録のタグに無ければ落ちる（task-1 F3・code.md R18。elif [ "$older" = no ] の分岐）
numbered_tree
git -C "$T" rm -q migrations/202001010001_b.sql migrations/202001010001_b.down.sql
printf '202001010000_a\n' >"$T/migrations/ORDER"; second_number rm-b
echo "候補にある移行が新しい側の番号に無ければ落ちる"; expect_cand 1 "$CAND" 202001010001_b "新しい側の v0.2.20 に無い"

# 候補の commit を取り出せない・番号の印が無い
new_tree
echo "候補の commit を取り出せなければ落ちる"; expect_cand 1 0123456789abcdef0123456789abcdef01234567 取り出せない
echo "候補に番号の印が無ければ落ちる"; expect_cand 1 HEAD "build-<番号>"

# 注釈つきの記録のタグ v<番号> は、配った印として数える（引数なしの検査が落ちる）
new_tree; git -C "$T" tag -a -m "ashiato-label: official 2027-01-01T00:00:00Z" v0.2.5
echo "ALTER TABLE x;" >>"$T/migrations/202001010000_a.sql"; commit_all edit-after-record
echo "Scenario: 記録のタグは、配った移行の検査が配ったリリースとして数える"
if out=$(cd "$T" && check_tree 2>&1); then
  echo "  FAIL: 記録のタグがあるのに検査が通った"; fail=1
elif ! grep -qF 202001010000_a <<<"$out" || ! grep -qF v0.2.5 <<<"$out"; then
  echo "  FAIL: 出力に移行の名前と v0.2.5 が無い"; printf '%s\n' "$out" | sed 's/^/    /'; fail=1
fi

# タグだけを取り寄せた浅い木は、印が見えても検査を続けない
new_tree; tag_v1; echo next >"$T/next"; commit_all next
git clone -q --depth=1 "file://$T" "$work/shallow"
git -C "$work/shallow" fetch -q --depth=1 origin '+refs/tags/v*:refs/tags/v*'
mkdir -p "$work/shallow/tools"
cp "$ROOT/tools/check-released-migrations.sh" "$work/shallow/tools/check-released-migrations.sh"
echo "Scenario: 浅い木では、配った移行の検査は通らない"
if out=$(cd "$work/shallow" && tools/check-released-migrations.sh 2>&1); then
  echo "  FAIL: 浅い木で検査が通った"; fail=1
elif ! grep -q '履歴が浅い' <<<"$out"; then
  echo "  FAIL: 浅い木の出力に「履歴が浅い」が無い"; printf '%s\n' "$out"; fail=1
fi

[ "$fail" -eq 0 ] && echo "check-released-migrations self-test OK" || { echo "check-released-migrations self-test NG"; exit 1; }
