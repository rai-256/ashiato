#!/usr/bin/env bash
# コンテナの中の pg_basebackup / pg_combinebackup / pg_verifybackup（DB と同じ版）を呼ぶ。tools/pg_dump-docker.sh と同じ形で、
# 手元と Linux の CI に写しの道具が無いので tools/backup-roundtrip.sh が使う（ST30 / design D29（仮））。
#
# 使い方:
#   tools/pg_backup-docker.sh <道具の名前> <引数…>
#   道具の名前の付いたリンク（pg_basebackup → この台本）なら <引数…> だけ。サーバの PG_BASEBACKUP などに渡す
#
# 呼ぶ先は環境変数 ASHIATO_PG_CONTAINER のコンテナ。組の置き場は、手元と同じ場所に据えて（-v <場所>:<場所>）起こしておく
# —— 引数の場所（-D・--incremental=・-o）を書き換えない。写しの持ち主が手元の利用者になるよう、その利用者で走らせる。
# サーバが渡す接続先（-h / -p）は外し、コンテナの中から繋ぐ。合言葉は PGPASSWORD を値なしで渡す
# （docker が手元の環境から引く。プロセス一覧に出さない）。
set -euo pipefail
tool="$(basename "$0")"
case "$tool" in
  pg_basebackup|pg_combinebackup|pg_verifybackup) ;;
  *) tool="${1:-}"; [ $# -eq 0 ] || shift ;;
esac
case "$tool" in
  pg_basebackup|pg_combinebackup|pg_verifybackup) ;;
  *) echo "pg_backup-docker: 道具は pg_basebackup / pg_combinebackup / pg_verifybackup のどれか" >&2; exit 2 ;;
esac
container="${ASHIATO_PG_CONTAINER:?pg_backup-docker: ASHIATO_PG_CONTAINER にコンテナの名前を指す}"
args=()
while [ $# -gt 0 ]; do
  # -h / -p を持つのは pg_basebackup だけ（ほかの 2 つでは別の意味になりうるので触らない）
  if [ "$tool" = pg_basebackup ]; then
    case "$1" in
      -h|-p|--host|--port) shift 2; continue ;;
    esac
  fi
  args+=("$1"); shift
done
[ "$tool" != pg_basebackup ] || args=(-h 127.0.0.1 -p 5432 "${args[@]}")
exec docker exec --user "$(id -u):$(id -g)" -e PGPASSWORD "$container" "$tool" "${args[@]}"
