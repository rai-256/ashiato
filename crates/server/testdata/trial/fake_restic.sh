#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
# 偽の restic（戻せるかの試しの試験）。呼ばれた名前（試験ごとの symlink）の隣のファイルで振る舞いを変える:
#   restic_key   保管庫を開ける鍵。違えば本物と同じ文で断る
#   restic_mode  ok（既定）/ unreachable / unauthorized / hang（取り出しの途中で止まる）/ no-space / corrupt
#   repository_id  保管庫の id（既定は trial-repository）
#   snapshot     取り出すと出てくる組のフォルダの場所
#   snapshots    写しの一覧（JSON）
dir=$(dirname "$0")
echo "restic $*" >> "$dir/calls"
mode=$(cat "$dir/restic_mode" 2>/dev/null)
case "$mode" in
  unreachable) echo 'Fatal: unable to open config file: Head "http://127.0.0.1/config": dial tcp: connect: connection refused' >&2; exit 1 ;;
  unauthorized) echo 'Fatal: unable to open config file: unexpected HTTP response (401): 401 Unauthorized' >&2; exit 1 ;;
esac
if [ "$RESTIC_PASSWORD" != "$(cat "$dir/restic_key")" ]; then
  echo 'Fatal: wrong password or no key found' >&2
  exit 12
fi
command='' target='' previous=''
for arg in "$@"; do
  case "$arg" in cat|snapshots|stats|restore) [ -n "$command" ] || command=$arg ;; esac
  [ "$previous" != --target ] || target=$arg
  previous=$arg
done
case "$command" in
  cat) echo "{\"version\":2,\"id\":\"$(cat "$dir/repository_id" 2>/dev/null || echo trial-repository)\"}" ;;
  snapshots) cat "$dir/snapshots" ;;
  stats) echo '{"total_size":1000000,"total_file_count":3,"snapshots_count":1}' ;;
  restore)
    mkdir -p "$target" || exit 1
    case "$mode" in
      no-space) echo 'Fatal: write: no space left on device' >&2; exit 1 ;;
      corrupt) echo 'Fatal: ciphertext verification failed' >&2; exit 1 ;;
      hang) echo half > "$target/half"; exec sleep 300 ;;
    esac
    cp -a "$(cat "$dir/snapshot")/." "$target/" ;;
  *) echo "知らない呼び方: $*" >&2; exit 9 ;;
esac
