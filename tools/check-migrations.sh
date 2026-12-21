#!/usr/bin/env bash
# マイグレーションの安全性（製造準備 C）。
# **本体を配布すると、自分が見たことのない他人のデータに当たる。**
# 破壊的変更が 1 つの版に単独で入ると、当てた瞬間に他人の記録が戻らなくなる。
set -euo pipefail
self="$(cd "$(dirname "$0")" && pwd)/$(basename "$0")"
cd "$(dirname "$0")/.."
# 自己検査（--self-test）は使い捨ての migrations/ にこの検査を向けるため、--dir を内部で受ける
dir=migrations
case "${1:-}" in
  --dir) dir="$2";;
  --self-test) mode=self-test;;
esac

# これから足す版の規則（ST48 / design D10）。名前の時刻（頭の 12 桁）がこの境以上の版にだけ課す。
# 走っている ST23・ST41・ST29 の版（どれも境より前）に、後から規則を課さないため。
NEW_RULES_FROM=202610250000

# 前進側が文として持つ取引の文を、1 行に 1 つ出す。コメント・文字列・`$$` / `$tag$` の本体の中は数えない
# （`DO $$ BEGIN … END $$;` の BEGIN / END は関数の本体で、取引ではない）。
txn_statements() {
  awk '
    { src = src $0 "\n" }
    END {
      n = length(src); out = ""; i = 1
      while (i <= n) {
        c = substr(src, i, 1); two = substr(src, i, 2)
        if (two == "--") { while (i <= n && substr(src, i, 1) != "\n") i++; continue }
        if (two == "/*") { j = index(substr(src, i + 2), "*/"); i = (j == 0) ? n + 1 : i + 2 + j + 1; continue }
        if (c == "\047") { i++; while (i <= n) { if (substr(src, i, 1) == "\047") { if (substr(src, i + 1, 1) == "\047") { i += 2; continue }; break }; i++ }; i++; out = out " "; continue }
        if (c == "$") {
          rest = substr(src, i)
          if (match(rest, /^\$[A-Za-z_]*\$/)) {
            tag = substr(rest, 1, RLENGTH); j = index(substr(rest, RLENGTH + 1), tag)
            i = (j == 0) ? n + 1 : i + RLENGTH + j - 1 + length(tag); out = out " "; continue
          }
        }
        out = out c; i++
      }
      m = split(out, stmts, ";")
      for (k = 1; k <= m; k++) {
        t = toupper(stmts[k]); gsub(/^[ \t\r\n]+/, "", t)
        if (t ~ /^(BEGIN|COMMIT|ROLLBACK|END|START[ \t\r\n]+TRANSACTION)([ \t\r\n]|$)/) { gsub(/[ \t\r\n]+/, " ", t); print t }
      }
    }' "$1"
}

# 1 つの版に、これから足す版の規則を当てる。落ちれば 1 を返す
check_new_rules() {
  local f="$1" d="$2" name stamp txn
  name="$(basename "$f" .sql)"
  stamp="${name%%_*}"
  case "$stamp" in *[!0-9]*|"") return 0;; esac
  [ "$stamp" -ge "$NEW_RULES_FROM" ] || return 0
  local rc=0
  txn="$(txn_statements "$f" | awk -v n=1 'NR<=n')"
  if [ -n "$txn" ]; then
    echo "  NG $f: 前進側が自分で取引の文（${txn}）を持つ。取引は適用する側（migrate）が持つ"
    rc=1
  fi
  if [ -f "$d" ] && ! grep -Eiq "DELETE[[:space:]]+FROM[[:space:]]+migration_ledger\.applied[[:space:]]+WHERE[[:space:]]+name[[:space:]]*=[[:space:]]*'${name}'" "$d"; then
    echo "  NG $d: 戻し手順が版の記録の行を消さない（DELETE FROM migration_ledger.applied WHERE name = '${name}'）"
    rc=1
  fi
  return "$rc"
}

# 書き出し用の読み出し（core.source_export。ST38 / design D24）は core.source の列を名指しする。ORDER でこの版より後にあって、
# core.source の列を足す・消す・型を変える・名前を変える版は、同じ版で読み出しも作り直す（`source_export` を名指しする）。
# 作り直さないと、列を足した版では書き出しから列が抜け、消す・型を変える版は読み出しの依存で ALTER が落ちる
# （ST38 では、それを共有の台本と既存の試験に手書きの DROP VIEW で回り込んだ。review/code.md R18）
SOURCE_EXPORT_FROM=202612031300_source_export_view
# 前進側の文のうち、core.source の列を変える ALTER TABLE を出す（コメントを外し、文を 1 行にする）。
# PostgreSQL では COLUMN の語は省ける（`ADD note text` / `DROP note` / `ALTER note TYPE …`）。列名は数字や `$` を含んでも、
# 引用符で囲んでもよい。制約・既定値・NOT NULL などの付け外しは列の形を変えないので拾わない（review/code.md R26）
SC_IDENT='("[^"]+"|[a-z_][a-z0-9_$]*)'
source_column_alters() {
  sed -e 's/--.*$//' "$1" | tr '\n' ' ' | tr ';' '\n' |
    grep -Ei 'ALTER[[:space:]]+TABLE[[:space:]]+(IF[[:space:]]+EXISTS[[:space:]]+)?(ONLY[[:space:]]+)?core\.source([[:space:]]|$)' |
    sed -E 's/^.*ALTER[[:space:]]+TABLE[[:space:]]+(IF[[:space:]]+EXISTS[[:space:]]+)?(ONLY[[:space:]]+)?core\.source[[:space:]]+//I' |
    tr ',' '\n' |
    grep -Eiv '^[[:space:]]*(ADD[[:space:]]+(CONSTRAINT|PRIMARY|UNIQUE|CHECK|FOREIGN|EXCLUDE)|DROP[[:space:]]+CONSTRAINT)([[:space:]]|\(|$)' |
    grep -Ei "^[[:space:]]*(ADD[[:space:]]+(COLUMN[[:space:]]+)?(IF[[:space:]]+NOT[[:space:]]+EXISTS[[:space:]]+)?${SC_IDENT}[[:space:]]+[a-z\"]|DROP[[:space:]]+(COLUMN[[:space:]]+)?(IF[[:space:]]+EXISTS[[:space:]]+)?${SC_IDENT}|ALTER[[:space:]]+(COLUMN[[:space:]]+)?${SC_IDENT}[[:space:]]+(SET[[:space:]]+DATA[[:space:]]+)?TYPE|RENAME([[:space:]]|$))" || true
}

check_source_export() {
  local d="$1" bad=0 line after=0 f
  [ -f "$d/ORDER" ] || return 0
  while IFS= read -r line || [ -n "$line" ]; do
    line="${line%%#*}"
    line="${line#${line%%[![:space:]]*}}"
    line="${line%${line##*[![:space:]]}}"
    [ -n "$line" ] || continue
    if [ "$line" = "$SOURCE_EXPORT_FROM" ]; then after=1; continue; fi
    [ "$after" -eq 1 ] || continue
    # 戻し側も同じ順にする（ADR 202612040000。review/code.md R28）。前進側で足した列を戻しで消すとき、
    # 読み出しを外さないと戻しが依存で落ちる
    for f in "$d/$line.sql" "$d/$line.down.sql"; do
      [ -f "$f" ] || continue
      if [ -n "$(source_column_alters "$f")" ] && ! grep -q 'source_export' "$f"; then
        echo "  NG $f: core.source の列を変えるのに、書き出し用の読み出し（core.source_export）を作り直さない（design D24 / ADR 202612040000）"
        bad=1
      fi
    done
  done < "$d/ORDER"
  return "$bad"
}

check_lineage() {
  local d="$1" bad=0 line kind old new
  local lineage="$d/LINEAGE" order="$d/ORDER"
  [ -f "$lineage" ] || { echo "  NG $lineage: LINEAGE が無い"; return 1; }
  [ -f "$order" ] || { echo "  NG $order: LINEAGE の順を確かめる ORDER が無い"; return 1; }
  declare -A pos=()
  local n=0
  while IFS= read -r line || [ -n "$line" ]; do
    line="${line%%#*}"
    line="${line#${line%%[![:space:]]*}}"
    [ -n "$line" ] || continue
    pos["$line"]=$n
    n=$((n + 1))
  done < "$order"
  declare -A seen_old=()
  while IFS= read -r line || [ -n "$line" ]; do
    line="${line%%#*}"
    line="${line#${line%%[![:space:]]*}}"
    [ -n "$line" ] || continue
    read -r kind old new extra <<< "$line"
    case "$kind" in
      renamed)
        [ -n "$old" ] && [ -n "$new" ] && [ -z "$extra" ] || { echo "  NG $lineage: renamed の名前の数が違う: $line"; bad=1; continue; }
        [ -n "${pos[$new]+x}" ] || { echo "  NG $lineage: renamed の今の名前が ORDER に無い: $new"; bad=1; }
        ;;
      removed)
        [ -n "$old" ] && [ -z "$new" ] && [ -z "$extra" ] || { echo "  NG $lineage: removed の名前の数が違う: $line"; bad=1; }
        ;;
      rewritten)
        [ -n "$old" ] && [ -n "$new" ] && [ -z "$extra" ] || { echo "  NG $lineage: rewritten の名前の数が違う: $line"; bad=1; continue; }
        [ -n "${pos[$old]+x}" ] || { echo "  NG $lineage: rewritten の直す移行が ORDER に無い: $old"; bad=1; }
        [ -n "${pos[$new]+x}" ] || { echo "  NG $lineage: rewritten の直しの移行が ORDER に無い: $new"; bad=1; }
        if [ -n "${pos[$old]+x}" ] && [ -n "${pos[$new]+x}" ] && [ "${pos[$new]}" -le "${pos[$old]}" ]; then
          echo "  NG $lineage: rewritten の直しの移行が直す移行より後でない: $old $new"
          bad=1
        fi
        ;;
      *) echo "  NG $lineage: 種類が違う（renamed / removed / rewritten）: $line"; bad=1;;
    esac
    [ -z "${seen_old[$old]+x}" ] || { echo "  NG $lineage: 旧名が重複している: $old"; bad=1; }
    seen_old["$old"]=1
  done < "$lineage"
  return "$bad"
}

if [ "${mode:-}" = self-test ]; then
  work="$(mktemp -d "${TMPDIR:-/tmp}/check-migrations-selftest.XXXXXX")"
  trap 'rm -rf "$work"' EXIT
  new=202610250001_selftest
  mk() { # mk <ケース> <前進側> <戻し側>
    mkdir -p "$work/$1/migrations"
    printf '%s\n' "$2" > "$work/$1/migrations/${new}.sql"
    printf '%s\n' "$3" > "$work/$1/migrations/${new}.down.sql"
    printf '%s\n' "$new" > "$work/$1/migrations/ORDER"
    : > "$work/$1/migrations/LINEAGE"
  }
  ledger_del="DELETE FROM migration_ledger.applied WHERE name = '${new}';"
  mk txn $'CREATE TABLE t (id int);\nCOMMIT;' "$ledger_del"
  mk noledger 'CREATE TABLE t (id int);' 'DROP TABLE t;'
  mk dofn $'DO $$\nBEGIN\n  PERFORM 1;\nEND\n$$;' "$ledger_del"
  mk good 'CREATE TABLE t (id int);' "$ledger_del"
  fail=0
  expect() { # expect <ケース> <fail|pass> <出力に含める名前>
    local out rc=0
    out="$("$self" --dir "$work/$1/migrations" 2>&1)" || rc=$?
    if [ "$2" = fail ]; then
      if [ "$rc" -ne 0 ] && grep -q "$new" <<<"$out"; then return 0; fi
      echo "  self-test NG: $1 が落ちない、または版の名前が出ない (rc=$rc)"; echo "$out"; return 1
    fi
    [ "$rc" -eq 0 ] || { echo "  self-test NG: $1 が通らない (rc=$rc)"; echo "$out"; return 1; }
  }
  expect txn fail && echo "Scenario: 新しい版が自分で取引を持つと、検査が落ちる" || fail=1
  expect noledger fail && echo "Scenario: 新しい版の戻し手順が版の記録の行を消さないと、検査が落ちる" || fail=1
  expect dofn pass || fail=1
  expect good pass || fail=1
  lineage_case="$work/lineage"
  mkdir -p "$lineage_case/migrations"
  printf '%s\n' 202611030001_a 202611030002_b 202611030003_c 202611030004_d > "$lineage_case/migrations/ORDER"
  for name in 202611030001_a 202611030002_b 202611030003_c 202611030004_d; do
    : > "$lineage_case/migrations/$name.sql"
    printf '%s\n' "DELETE FROM migration_ledger.applied WHERE name = '$name';" > "$lineage_case/migrations/$name.down.sql"
  done
  expect_lineage() {
    local body="$1" expected="$2" out rc=0
    printf '%s\n' "$body" > "$lineage_case/migrations/LINEAGE"
    out="$self --dir '$lineage_case/migrations'"
    out="$(eval "$out" 2>&1)" || rc=$?
    if [ "$expected" = fail ] && [ "$rc" -ne 0 ] && grep -q "$3" <<< "$out"; then return 0; fi
    if [ "$expected" = pass ] && [ "$rc" -eq 0 ]; then return 0; fi
    echo "  self-test NG: LINEAGE '$body' の期待と違う (rc=$rc)"; echo "$out"; return 1
  }
  expect_lineage 'moved A B' fail 'moved A B' || fail=1
  expect_lineage 'renamed A' fail 'renamed A' || fail=1
  expect_lineage 'renamed A X' fail 'ORDER に無い' || fail=1
  expect_lineage 'rewritten 202611030003_c 202611030002_b' fail '後でない' || fail=1
  expect_lineage 'renamed 202611030001_a 202611030002_b' pass '' || fail=1
  expect_lineage 'rewritten 202611030003_c 202611030004_d' pass '' || fail=1
  [ "$fail" -eq 0 ] && echo '== Scenario: 旧名の対応の形が違えば、移行の形の検査が落ちる' || true
  # core.source の列を変える後の版が、書き出し用の読み出しを作り直さないと落ちる（ST38 / review/code.md R18）
  se_case="$work/source-export"
  se_mk() { # se_mk <後の版の前進側> [後の版の戻し側（版の記録の行を消す文の前に置く）]
    rm -rf "$se_case"; mkdir -p "$se_case/migrations"
    printf '%s\n' "$SOURCE_EXPORT_FROM" 202612050000_after > "$se_case/migrations/ORDER"
    : > "$se_case/migrations/LINEAGE"
    printf '%s\n' 'CREATE OR REPLACE VIEW core.source_export AS SELECT 1;' > "$se_case/migrations/$SOURCE_EXPORT_FROM.sql"
    printf '%s\n' "$1" > "$se_case/migrations/202612050000_after.sql"
    for n in "$SOURCE_EXPORT_FROM" 202612050000_after; do
      printf '%s\n' "DELETE FROM migration_ledger.applied WHERE name = '$n';" > "$se_case/migrations/$n.down.sql"
    done
    if [ -n "${2:-}" ]; then
      printf '%s\n%s\n' "$2" "DELETE FROM migration_ledger.applied WHERE name = '202612050000_after';" \
        > "$se_case/migrations/202612050000_after.down.sql"
    fi
  }
  expect_se() { # expect_se <fail|pass> <後の版の前進側> [後の版の戻し側]
    local out rc=0
    se_mk "$2" "${3:-}"
    out="$("$self" --dir "$se_case/migrations" 2>&1)" || rc=$?
    if [ "$1" = fail ] && [ "$rc" -ne 0 ] && grep -q "source_export" <<<"$out"; then return 0; fi
    if [ "$1" = pass ] && [ "$rc" -eq 0 ]; then return 0; fi
    echo "  self-test NG: source_export の規則が '$2' で期待（$1）と違う (rc=$rc)"; echo "$out"; return 1
  }
  expect_se fail $'ALTER TABLE core.source\n  ADD COLUMN note text;' || fail=1
  expect_se fail 'ALTER TABLE IF EXISTS core.source RENAME COLUMN retired_on TO retired_at;' || fail=1
  expect_se pass $'ALTER TABLE core.source ADD COLUMN note text;\nCREATE OR REPLACE VIEW core.source_export AS SELECT 1;' || fail=1
  # COLUMN の語を省いた形・数字や引用符の列名も拾う（review/code.md R26）
  expect_se fail 'ALTER TABLE core.source ADD note2 text;' || fail=1
  expect_se fail 'ALTER TABLE core.source ADD "Note" text;' || fail=1
  expect_se fail 'ALTER TABLE core.source DROP retired_on;' || fail=1
  expect_se fail 'ALTER TABLE core.source ALTER retired_on TYPE date;' || fail=1
  expect_se fail 'ALTER TABLE core.source ADD CONSTRAINT c CHECK (true), DROP retired_on;' || fail=1
  expect_se pass 'ALTER TABLE core.source ALTER COLUMN retired_on SET DEFAULT now(), ALTER retired_on SET NOT NULL;' || fail=1
  expect_se pass 'ALTER TABLE core.source ADD CONSTRAINT note_len CHECK (true);' || fail=1
  expect_se pass 'ALTER TABLE core.source_kind ADD COLUMN note text;' || fail=1
  # 戻し側も見る（review/code.md R28）: 前進側で足した列を戻しで消すのに、読み出しを外さないと落ちる
  se_up=$'ALTER TABLE core.source ADD COLUMN note text;\nCREATE OR REPLACE VIEW core.source_export AS SELECT 1;'
  expect_se fail "$se_up" 'ALTER TABLE core.source DROP COLUMN IF EXISTS note;' || fail=1
  expect_se pass "$se_up" $'DROP VIEW IF EXISTS core.source_export;\nALTER TABLE core.source DROP COLUMN IF EXISTS note;\nCREATE VIEW core.source_export AS SELECT 1;' || fail=1
  [ "$fail" -eq 0 ] && echo 'Scenario: core.source の列を変える後の版が書き出し用の読み出しを作り直さないと、検査が落ちる' || true
  [ "$fail" -eq 0 ] && echo "self-test OK" || { echo "self-test NG"; exit 1; }
  exit 0
fi

echo "Scenario: 前からある版には、この規則を求めない"
# **列の削除だけが破壊的なのではない。** 型の変換とビューの作り直しも、
# 当てた瞬間に元へ戻せなくなる（0003 は `jsonb` → `text` で、戻すと原文が失われる）。
# 実測: この検査は 0003 を素通りさせていた（review R5 / R14）。
DESTRUCTIVE='(DROP[[:space:]]+(TABLE|COLUMN|SCHEMA|VIEW)|ALTER[[:space:]]+TABLE[^;]*DROP|ALTER[[:space:]]+COLUMN[^;]*TYPE)'
# 逃げ道: down.sql に「不可逆」と明記された版は、人間が承知のうえと見なして通す。
# **前進側の .sql ではなく戻し側に書かせる** —— 戻せないことは戻し手順の性質だから。
ACKNOWLEDGED='不可逆'

bad=0
for f in "$dir"/*.sql; do
  case "$f" in *.down.sql) continue;; esac
  d="${f%.sql}.down.sql"
  # 名前は作成時刻（YYYYMMDDHHMM_<slug>.sql）。連番にしない ——
  # 並走する Story が番号を取り合う（実測 2026-09-11: ST02 が 0007 を取り、ST03 が 0008 へずらす PR を出した）。
  # 適用の順は migrations/ORDER が持つ（末尾に 1 行足す。merge=union で並走する Story の追記は衝突しない）ので、
  # 名前は衝突しないことだけが要る。ORDER に無い版・ファイルの無い版は crates/server/build.rs がビルドで落とす。
  case "$(basename "$f")" in
    [0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9]_*.sql) ;;
    *) echo "  NG $f: 名前が YYYYMMDDHHMM_<slug>.sql でない（連番は並走する Story が取り合う）"; bad=1;;
  esac
  if grep -Eiq "$DESTRUCTIVE" "$f"; then
    if [ -f "$d" ] && grep -q "$ACKNOWLEDGED" "$d"; then
      echo "  ok $f: 破壊的だが $d に「$ACKNOWLEDGED」と明記されている"
    else
      echo "  NG $f: 前進側に破壊的変更がある（列・表・ビューの削除、列の型変換）"
      echo "     戻せないなら $d に「$ACKNOWLEDGED」と、何が失われるかを書く"
      bad=1
    fi
  fi
  [ -f "$d" ] || { echo "  NG $f: 戻し手順 $d が無い"; bad=1; }
  check_new_rules "$f" "$d" || bad=1
done
check_lineage "$dir" || bad=1
check_source_export "$dir" || bad=1
[ "$bad" -eq 0 ] && echo "マイグレーション OK" || { echo "マイグレーション NG"; exit 1; }
