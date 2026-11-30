#!/usr/bin/env bash
# 定期取得の枠が壁時計を読まないことを見る（ST13 / design D5）。
# 試験の中で壁時計を動かしても、枠が読まない限り回数は変わらない（spec-review R11）。
# だから「壁時計が戻っても / 進んでも回数は変わらない」は、試験ではなくこの台本が担保する。
# 枠は `tokio::time`（戻らない時計）だけで測る。DB は要らない。
#
# **呼び出しの名前でなく入口で止める**（code_verify R18）。`Utc::now` だけを数えていたときは、
# `UNIX_EPOCH.elapsed()`・別名にした `Utc`・`time` の crate・SQL の `now()` を通した。
# 壁時計を持つ crate（chrono / time）と std の壁時計（SystemTime / UNIX_EPOCH）はファイルに名前が出ること自体を断り、
# SQL の壁時計の関数も数える。
set -euo pipefail
cd "$(dirname "$0")/.."

FILE=${SCHEDULED_FILE:-crates/server/src/scheduled.rs}
[ -f "$FILE" ] || { echo "  NG $FILE が無い"; exit 1; }

# 壁時計の入口。コメントの行は数えない
pattern='\bchrono\b|\btime::(OffsetDateTime|UtcDateTime|PrimitiveDateTime)|\bOffsetDateTime\b|now_utc|now_local|SystemTime|UNIX_EPOCH|\bLocal::now|\bUtc\b'
sql='\b(now|clock_timestamp|statement_timestamp|transaction_timestamp|timeofday)[[:space:]]*\(|current_(timestamp|date|time)\b|\blocaltime(stamp)?\b'
hits=$(grep -nE "$pattern" "$FILE" | grep -vE '^[0-9]+:[[:space:]]*//' || true)
sql_hits=$(grep -niE "$sql" "$FILE" | grep -vE '^[0-9]+:[[:space:]]*//' || true)

all=$(printf '%s\n%s\n' "$hits" "$sql_hits" | sed '/^$/d' | sort -u)
if [ -n "$all" ]; then
  echo "$all" | sed 's/^/  NG /'
  echo "定期取得の枠が壁時計を読んでいる（か、読む入口を持っている）: $FILE"
  exit 1
fi

# バックアップの予定（ST30 / tasks.md Global Constraints「予定は壁時計を直に読まない」。code.md R3）。
# 時刻の型（chrono の DateTime）は差し込んだ時計の値を持つので使ってよい。断るのは壁時計を読む入口:
# `::now`（`Utc::now` の別名も含む）・std の壁時計・`time` の crate の今・SQL の壁時計の関数。
# 試験の組み立てだけの口のように壁時計を差し込む側の行は、同じ行の `// wall-clock-ok: <理由>` で外す。
BACKUP_DIR=${BACKUP_SCHEDULE_DIR:-crates/server/src/backup}
[ -d "$BACKUP_DIR" ] || { echo "  NG $BACKUP_DIR が無い"; exit 1; }
wall='::now\b|SystemTime|UNIX_EPOCH|now_utc|now_local'
mapfile -d '' -t backup_files < <(find "$BACKUP_DIR" -name '*.rs' -type f -print0 | sort -z)
# 1 つも見ていないのに「OK」と言わない（code.md R20）
(( ${#backup_files[@]} > 0 )) || { echo "  NG $BACKUP_DIR に *.rs が無い（何も見ていない）"; exit 1; }
scan() { # grep の引数（無いのは 1。読めないなど 2 は落とす）
  local rc=0
  grep -nH "$@" "${backup_files[@]}" || rc=$?
  (( rc <= 1 )) || { echo "  NG $BACKUP_DIR を読めない（grep rc=$rc）" >&2; return 1; }
}
wall_hits=$(scan -E "$wall")
sql_backup_hits=$(scan -iE "$sql")
backup_hits=$(printf '%s\n%s\n' "$wall_hits" "$sql_backup_hits" |
  grep -vE '^([^:]+:[0-9]+:[[:space:]]*//|$)' | grep -v 'wall-clock-ok:' | sort -u || true)
if [ -n "$backup_hits" ]; then
  echo "$backup_hits" | sed 's/^/  NG /'
  echo "バックアップの予定が壁時計を読んでいる（差し込んだ時計を使う）: $BACKUP_DIR"
  exit 1
fi
echo "バックアップの予定は壁時計を直に読まない OK"

# 判定を通った後にだけ Scenario の行を出す（落ちるときに担保したと読めないように）
# Scenario: 壁時計が戻っても取りに行く回数は変わらない
echo "壁時計が戻っても取りに行く回数は変わらない: 枠は壁時計を読まない（読む入口が 0 件）"
# Scenario: 壁時計が進んでも取りに行く回数は変わらない
echo "壁時計が進んでも取りに行く回数は変わらない: 枠は壁時計を読まない（読む入口が 0 件）"
echo "定期取得の枠は壁時計を読まない OK"
