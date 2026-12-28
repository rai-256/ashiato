#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
# 偽の postgres（1 人用の形だけ）。隣の postgres_mode で振る舞いを変える:
#   ok（既定）/ fail（起きない）/ sql-error（本物と同じく、SQL の誤りでも 0 で終わる）
dir=$(dirname "$0")
echo "postgres $*" >> "$dir/calls"
[ "$1" = --single ] || exit 9
cat > "$dir/postgres_stdin"
cp "$3/postgresql.conf" "$dir/postgres_conf"
if [ -n "${PGDATA+set}${PGPASSWORD+set}" ]; then echo postgres >> "$dir/pgpassword_leak"; fi
case "$(cat "$dir/postgres_mode" 2>/dev/null)" in
  fail) exit 1 ;;
  sql-error) echo 'ERROR:  relation "core.event" does not exist' >&2; exit 0 ;;
esac
printf 'PostgreSQL stand-alone backend 17.12\nbackend> \t 1: restored_records\t(typeid = 20, len = 8, typmod = -1, byval = t)\n\t----\n\t 1: restored_records = "42"\t(typeid = 20, len = 8, typmod = -1, byval = t)\n\t----\nbackend> '
