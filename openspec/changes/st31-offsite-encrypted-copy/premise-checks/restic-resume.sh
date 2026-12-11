#!/usr/bin/env bash
# ST31 の前提 P14: 途中で止めた restic backup をやり直すと、送り済みの塊を送り直すか。と、宙に浮いた塊を prune が消すか（P14b）。
# 結果（2026-12-04, restic 0.18.1）: 送り直す（再開しない）。prune は宙に浮いた塊を消す。台本は「送り直す」ことを確かめる形にしてある。
# 受け口 rest-server に 300MB を送り始め、途中で送り手を止め、やり直して増えた量を比べる。
set -euo pipefail
NET=st31p14-$$; W=$(mktemp -d); SRV=st31rs14-$$
cleanup() { docker rm -f $SRV st31c-$$ >/dev/null 2>&1 || true; docker network rm $NET >/dev/null 2>&1 || true
  docker run --rm -v "$W":/w --entrypoint sh restic/restic:0.18.1 -c 'rm -rf /w/*' >/dev/null 2>&1 || true; rm -rf "$W"; }
trap cleanup EXIT
docker network create $NET >/dev/null; mkdir -p "$W/data" "$W/src"
for i in 1 2 3; do head -c 100000000 /dev/urandom > "$W/src/f$i.bin"; done
docker run -d --name $SRV --network $NET -v "$W/data":/data -e OPTIONS="--no-auth" restic/rest-server:0.14.0 >/dev/null; sleep 2
R="rest:http://$SRV:8000/repo/"
r() { docker run --rm -h st31 --network $NET -e RESTIC_CACHE_DIR=/w/cache -e RESTIC_PASSWORD=pw -v "$W":/w "$@"; }
r --name st31i-$$ restic/restic:0.18.1 -r $R init >/dev/null
# 送り手を 4MB/s に絞り、40 秒で止める（受け口へ 100MB 前後が届いた所）
r --name st31c-$$ -d restic/restic:0.18.1 -r $R backup /w/src --limit-upload 4096 -q >/dev/null
sleep 40; docker kill st31c-$$ >/dev/null; docker rm st31c-$$ >/dev/null 2>&1 || true
got=$(docker exec $SRV du -sb /data/repo/data | cut -f1)
echo "止めた時に受け口にある量=$got"
snaps=$(r restic/restic:0.18.1 -r $R snapshots --json 2>/dev/null | python3 -c 'import json,sys;print(len(json.load(sys.stdin)))')
echo "止めた時の写しの数=$snaps（0 なら写しは未完成）"
# やり直す（絞らない）。送り直した量 = 受け口で増えた量 - 残りの量
r restic/restic:0.18.1 -r $R backup /w/src --json 2>/dev/null | python3 -c '
import json,sys
for l in sys.stdin:
  try: d=json.loads(l)
  except: continue
  if d.get("message_type")=="summary": print("やり直しの data_added=",d["data_added"], "合計=",d["total_bytes_processed"])'
fin=$(docker exec $SRV du -sb /data/repo/data | cut -f1); echo "終わった後の量=$fin（300MB + 少し なら送り直していない）"
[ "$fin" -gt $((got + 290000000)) ] && echo "P14: 止めた送りは続きから再開せず、送り直した（宙に浮いた量≈$got）" || { echo "P14: 再開した（前提が変わった）"; exit 1; }
if r restic/restic:0.18.1 -r $R prune -q >/dev/null 2>&1; then echo "prune は錠なしで通った"; else echo "P14c: 止めた送りの錠が残り、prune は断られた。unlock の後に prune する（docker では PID 1 が生きて見えるので --remove-all。Windows では止まったプロセスの錠を unlock が外す）"; r restic/restic:0.18.1 -r $R unlock --remove-all -q 2>/dev/null; r restic/restic:0.18.1 -r $R prune -q 2>&1 | tail -3; fi
pr=$(docker exec $SRV du -sb /data/repo/data | cut -f1); echo "prune の後の量=$pr"
[ "$pr" -lt 310000000 ] && echo "P14b OK: prune が宙に浮いた塊を消した" || { echo "P14b FAIL"; exit 1; }
