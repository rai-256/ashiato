#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
# 偽の pg_basebackup（ST30 の試験）。呼ばれた名前（試験ごとの symlink）の隣のファイルで振る舞いを変える:
#   mode     ok（既定）/ copy-fail / hang（終わらない）/ no-summaries（増分だけ断る）/
#            no-manifest（成功で終わるが backup_manifest を書かない）
#   end_lsn  backup_manifest に書く終わりの位置（既定 0/0）
#   during   DB を写している間に置かれるファイルの場所
#   stderr   copy-fail のときに標準エラーと標準出力へ出す本文
#   db_shape nested（本物の形のように、入れ子のフォルダに何個もファイルを書く。ST31 review R89）
dir=$(dirname "$0")
echo "pg_basebackup $*" >> "$dir/calls"
if [ -n "${PGPASSWORD+set}" ]; then printf '%s' "$PGPASSWORD" > "$dir/pgpassword"; fi
mode=$(cat "$dir/mode" 2>/dev/null)
out=""
incremental=""
while [ $# -gt 0 ]; do
  case "$1" in
    -D) out=$2; shift ;;
    --incremental=*) incremental=${1#--incremental=} ;;
  esac
  shift
done
if [ "$mode" = hang ]; then exec sleep 300; fi
if [ "$mode" = copy-fail ]; then
  echo "pg_basebackup: error: connection to server failed" >&2
  if [ -f "$dir/stderr" ]; then cat "$dir/stderr" >&2; cat "$dir/stderr"; fi
  exit 1
fi
if [ -n "$incremental" ]; then
  [ -f "$incremental" ] || exit 1
  if [ "$mode" = no-summaries ]; then
    echo "pg_basebackup: error: could not initiate base backup: ERROR:  WAL summaries are required on timeline 1 from 0/2000028 to 0/9000028, but no summaries for that timeline and LSN range exist" >&2
    exit 1
  fi
fi
mkdir "$out" || exit 1
if [ "$mode" = no-manifest ]; then exit 0; fi
end=$(cat "$dir/end_lsn" 2>/dev/null || echo 0/0)
printf '{"PostgreSQL-Backup-Manifest-Version":2,"Files":[],"WAL-Ranges":[{"Timeline":1,"Start-LSN":"0/0","End-LSN":"%s"}],"Call":"%s"}\n' \
  "$end" "$(grep -c . "$dir/calls")" > "$out/backup_manifest"
if [ "$(cat "$dir/db_shape" 2>/dev/null)" = nested ]; then
  mkdir -p "$out/global" "$out/base/1" || exit 1
  printf '17\n' > "$out/PG_VERSION"
  printf 'control' > "$out/global/pg_control"
  printf 'relation 1259' > "$out/base/1/1259"
  printf 'relation 1260' > "$out/base/1/1260"
fi
if [ -f "$dir/during" ]; then
  printf 'placed while the database was copied' > "$(cat "$dir/during")"
fi
