#!/usr/bin/env bash
# ST45 / design D19（仮）: 衛星が読んだ記録の台帳（core.satellite_read_request / satellite_read_record）の年の量を見積もる。
#
#   tools/st45-ledger-volume.sh [--db 名前 | --url URL] [--days 30] [--kinds "location window browser-history app-usage"]
#                               [--read-days 7] [--queries-per-day 20] [--page-size 1000]
#   tools/st45-ledger-volume.sh --self-test
#
# 数えるもの: 論理ソースごとの直近 --days 日の 1 日あたりの記録の件数（削除していない行）。
# 想定: 1 問で --kinds の種類の --read-days 日ぶんを読み、1 日 --queries-per-day 問
#       （既定は「1 週間の location・window・browser-history・app-usage を 1 日 20 問」）。
# 出すもの: 台帳の 1 年の行数とバイト（行の大きさは PostgreSQL の pg_column_size で測った見積もり。索引は主キーだけ）。
# 繋ぎ先: 既定は docker compose の db の中の database `ashiato`（--db で別の名前）。--url（または環境の DATABASE_URL）なら
#         手元の psql で繋ぐ。URL は画面に出さない。
# 読むだけ。DB に何も書かない（--self-test だけは使い捨ての database を作って消す）。
set -euo pipefail
cd "$(dirname "$0")/.."

DAYS=30; KINDS="location window browser-history app-usage"; READ_DAYS=7; QPD=20; PAGE=1000
DB=ashiato; URL="${DATABASE_URL:-}"; SELF=0
while [ $# -gt 0 ]; do
  case "$1" in
    --self-test) SELF=1 ;;
    --db) DB="$2"; URL=""; shift ;;
    --url) URL="$2"; shift ;;
    --days) DAYS="$2"; shift ;;
    --kinds) KINDS="$2"; shift ;;
    --read-days) READ_DAYS="$2"; shift ;;
    --queries-per-day) QPD="$2"; shift ;;
    --page-size) PAGE="$2"; shift ;;
    *) echo "使い方: $0 [--db 名前|--url URL] [--days N] [--kinds \"…\"] [--read-days N] [--queries-per-day N] [--page-size N] | --self-test" >&2; exit 2 ;;
  esac
  shift
done
for n in "$DAYS" "$READ_DAYS" "$QPD" "$PAGE"; do
  [[ "$n" =~ ^[1-9][0-9]*$ ]] || { echo "error: 数は 1 以上の整数: $n" >&2; exit 2; }
done
[[ "$KINDS" =~ ^[a-z0-9\ -]+$ ]] || { echo "error: --kinds は種類の名前（英小文字・数字・ハイフン）を空白で区切る" >&2; exit 2; }

# SQL を標準入力で受ける psql（-A -t -F'|'）。DB の URL は出さない。
run_sql() {
  local db="$1"; shift
  if [ -n "$URL" ] && [ "$db" = "$DB" ]; then
    psql "$URL" -v ON_ERROR_STOP=1 -q -A -t -F'|' "$@"
  else
    docker compose exec -T db psql -U ashiato -d "$db" -v ON_ERROR_STOP=1 -q -A -t -F'|' "$@"
  fi
}

# 台帳の 1 行の大きさの式（1 行ぶんの材料を台帳の表の行の型に当てる）。self-test は同じ材料を表に実際に入れて測り、これと突き合わせる。
ROW_HEAD=$((24 + 4)); ROW_INDEX=40
row_values() {
  case "$1" in
    record) echo "1::bigint, '00000000-0000-0000-0000-000000000000'::uuid, 1, gen_random_uuid(), repeat('a', 64), repeat('a', 64), '[]'::jsonb" ;;
    request) echo "1::bigint, '00000000-0000-0000-0000-000000000000'::uuid, now(), gen_random_uuid(), gen_random_uuid(), 1::smallint, now(), now(), now(), gen_random_uuid(), 'ok', 1000, '0.1.0'" ;;
  esac
}
row_bytes() { echo "$ROW_HEAD + pg_column_size(ROW($(row_values "$1"))::core.satellite_read_$1) + $ROW_INDEX"; }

# 1 つの DB を数えて表を出す。出力: 「種類|1 日あたりの件数」の行と、最後に「年の量」の要約。
report() {
  local db="$1" quoted
  quoted="$(printf '%s' "$KINDS" | awk '{for(i=1;i<=NF;i++){printf "%s'"'"'%s'"'"'", (i>1?",":""), $i}}')"
  run_sql "$db" -f - <<SQL
WITH per_kind AS (
  SELECT k.name AS kind, count(e.id)::numeric / $DAYS AS per_day
    FROM core.data_kind k
    LEFT JOIN core.source s ON s.kind_id = k.id
    LEFT JOIN core.event_live e ON e.logical_source = s.logical_source
                               AND e.event_time >= now() - interval '$DAYS days'
   WHERE k.name IN ($quoted)
   GROUP BY k.name
), sizes AS (
  -- 台帳の 1 行の大きさ: 行の頭 24 + 行の位置 4 + 値 + 主キーの索引の 1 項目（約 40）。
  -- 値は台帳の表の行の型に当てて測る（列の型を替えれば式も追随する。列を足し引きすると当てられずに落ちる）
  SELECT $(row_bytes record) AS record_bytes, $(row_bytes request) AS request_bytes
), tot AS (
  SELECT coalesce(sum(per_day), 0) AS per_day,
         coalesce(sum(greatest(1, ceil(per_day * $READ_DAYS / $PAGE))), 0) AS pages_per_query,
         count(*) AS kinds
    FROM per_kind
)
SELECT 'kind|' || kind || '|' || round(per_day, 1) FROM per_kind
UNION ALL
SELECT 'row|' || record_bytes || '|' || request_bytes FROM sizes
UNION ALL
SELECT 'summary|' || kinds || '|' || round(per_day, 1) || '|'
       || round(per_day * $READ_DAYS * $QPD * 365) || '|'
       || round(pages_per_query * $QPD * 365) || '|'
       || round(per_day * $READ_DAYS * $QPD * 365 * record_bytes
                + pages_per_query * $QPD * 365 * request_bytes)
  FROM tot, sizes
SQL
}

human() { awk -v b="$1" 'BEGIN{ s="B KB MB GB"; split(s,u," "); i=1; while (b>=1024 && i<4) { b/=1024; i++ } printf "%.1f %s", b, u[i] }'; }

if [ "$SELF" = 1 ]; then
  scratch="st45_vol_$(od -An -N6 -tx1 /dev/urandom | tr -d ' \n')"
  trap 'run_sql postgres -c "DROP DATABASE IF EXISTS $scratch" >/dev/null 2>&1 || true' EXIT
  URL=""
  run_sql postgres -c "CREATE DATABASE $scratch"
  for v in $(grep -v '^#' migrations/ORDER | grep .); do
    { echo "SET client_min_messages = warning;"; cat "migrations/$v.sql"; } | run_sql "$scratch" -f - >/dev/null
  done
  # 材料: 直近 $DAYS 日に、location 100 件/日・window 50 件/日・browser-history 10 件/日・app-usage 0 件/日
  run_sql "$scratch" -f - >/dev/null <<SQL
INSERT INTO core.event (id, user_id, logical_source, origin, event_time, tz_offset_min, tz_id,
                        schema_version, content_hash, raw, payload)
SELECT gen_random_uuid(), '00000000-0000-0000-0000-000000000001', v.src, 'collected',
       now() - (g * interval '1 second'), 540, 'Asia/Tokyo', 1, md5(v.src || g), '{}', '{}'
  FROM (VALUES ('c01-location', 100), ('c02-window', 50), ('c02-browser-history', 10)) v(src, per_day),
       generate_series(1, v.per_day * $DAYS) g;
SQL
  DB="$scratch"
  out="$(report "$scratch")"
  kind_line() { printf '%s\n' "$out" | grep "^kind|$1|" | cut -d'|' -f3; }
  fail=0
  check() { [ "$2" = "$3" ] || { echo "FAIL: $1: 期待 $3 / 実際 $2" >&2; fail=1; }; }
  check "location の 1 日あたり" "$(kind_line location)" "100.0"
  check "window の 1 日あたり" "$(kind_line window)" "50.0"
  check "browser-history の 1 日あたり" "$(kind_line browser-history)" "10.0"
  check "app-usage の 1 日あたり" "$(kind_line app-usage)" "0.0"
  # 160 件/日 × 7 日 × 20 問 × 365 日 = 8,176,000 行。ページは 1 種類 1 ページ × 4 種類 × 20 問 × 365 = 29,200 行
  sum="$(printf '%s\n' "$out" | grep '^summary|')"
  check "種類の数" "$(printf '%s' "$sum" | cut -d'|' -f2)" "4"
  check "記録の行の年の行数" "$(printf '%s' "$sum" | cut -d'|' -f4)" "8176000"
  check "リクエストの行の年の行数" "$(printf '%s' "$sum" | cut -d'|' -f5)" "29200"
  bytes="$(printf '%s' "$sum" | cut -d'|' -f6)"
  # 1 行の大きさ: 同じ材料の行を台帳の表に実際に入れ、表の行の大きさ（行の頭・行の位置・主キーの索引の 1 項目を足す）と突き合わせる
  # （式の型・足す数がずれれば落ちる。review/code.md R6）
  measured="$(run_sql "$scratch" -f - <<SQL
INSERT INTO core.satellite_read_request (seq, user_id, at, satellite_id, credential_id, kind_id, period_from, period_to,
                                         after_time, after_id, result, returned, server_version)
VALUES ($(row_values request));
INSERT INTO core.satellite_read_record (request_seq, user_id, ord, event_id, content_hash, repr_sha256, removed)
VALUES ($(row_values record));
SELECT (SELECT 24 + 4 + pg_column_size(t.*) + 40 FROM core.satellite_read_record t) || '|'
    || (SELECT 24 + 4 + pg_column_size(t.*) + 40 FROM core.satellite_read_request t);
SQL
)"
  rows="$(printf '%s\n' "$out" | grep '^row|' | cut -d'|' -f2-)"
  check "1 行の大きさ（記録の行|リクエストの行。表に入れて測った値）" "$rows" "$measured"
  # 年のバイトは、年の行数 × 1 行の大きさ（8,176,000 × 記録の行 + 29,200 × リクエストの行）
  rec_b="${measured%%|*}"; req_b="${measured##*|}"
  check "年のバイト" "$bytes" "$((8176000 * rec_b + 29200 * req_b))"
  # 1 行の大きさは今の表の形で 200〜400 B に収まる（表の形を替えたら、この幅も見直す）
  { [ "${rec_b:-0}" -ge 200 ] && [ "${rec_b:-0}" -le 400 ]; } || { echo "FAIL: 記録の行の大きさが幅の外: $rec_b" >&2; fail=1; }
  [ "$fail" = 0 ] || exit 1
  echo "ok: st45-ledger-volume --self-test（材料の DB で件数 4 種類・年の行数・1 行の大きさ（表に入れて測った値）・年のバイトを確かめた）"
  exit 0
fi

out="$(report "$DB")"
echo "直近 $DAYS 日の 1 日あたりの記録の件数（削除していない行）:"
printf '%s\n' "$out" | grep '^kind|' | awk -F'|' '{ printf "  %-18s %s 件/日\n", $2, $3 }'
sum="$(printf '%s\n' "$out" | grep '^summary|')"
per_day="$(printf '%s' "$sum" | cut -d'|' -f3)"
rec_rows="$(printf '%s' "$sum" | cut -d'|' -f4)"
req_rows="$(printf '%s' "$sum" | cut -d'|' -f5)"
bytes="$(printf '%s' "$sum" | cut -d'|' -f6)"
echo "想定: 1 問で [$KINDS] の $READ_DAYS 日ぶんを読み、1 日 $QPD 問（ページ $PAGE 件）"
echo "年の量: 記録の行 ${rec_rows} 行・リクエストの行 ${req_rows} 行・計 $(human "$bytes")（1 日の記録 ${per_day} 件の見積もり）"
