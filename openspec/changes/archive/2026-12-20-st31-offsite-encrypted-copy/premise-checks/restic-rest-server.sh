#!/usr/bin/env bash
# ST31 の前提 P12（送り方: restic の受け口 rest-server）を、使い捨ての置き場で確かめる。
# 受け口 0.14.0 を --private-repos・合言葉つきで起こし、restic 0.18.1 で送る・外す・prune する・ほかの道に届かないことを見る。
# 使い方: bash premise-checks/restic-rest-server.sh   （docker が要る）
set -euo pipefail
NET=st31p12-$$; W=$(mktemp -d); SRV=st31rs-$$
cleanup() { docker rm -f $SRV >/dev/null 2>&1 || true; docker network rm $NET >/dev/null 2>&1 || true
  docker run --rm -v "$W":/w --entrypoint sh restic/restic:0.18.1 -c 'rm -rf /w/*' >/dev/null 2>&1 || true; rm -rf "$W"; }
trap cleanup EXIT
docker network create $NET >/dev/null
mkdir -p "$W/data" "$W/src"; head -c 2000000 /dev/urandom > "$W/src/a.bin"
# 合言葉の表（htpasswd の bcrypt）を受け口の image の外で作る
HT=$(docker run --rm httpd:2.4-alpine htpasswd -nbB ashiato s3cret 2>/dev/null || true)
[ -n "$HT" ] || { echo "htpasswd を作れない"; exit 1; }
printf '%s\n' "$HT" > "$W/data/.htpasswd"
docker run -d --name $SRV --network $NET -v "$W/data":/data -e OPTIONS="--private-repos" restic/rest-server:0.14.0 >/dev/null
sleep 2
r() { docker run --rm -h st31 --network $NET -e RESTIC_CACHE_DIR=/tmp/c -e RESTIC_PASSWORD=pw -v "$W/src":/src restic/restic:0.18.1 "$@"; }
OK=rest:http://ashiato:s3cret@$SRV:8000/ashiato/
echo "== 自分の道（/ashiato/）に保管庫を作って送れる"
r -r $OK init >/dev/null && r -r $OK backup /src -q && echo "送れた"
echo "== 合言葉が違うと入れない"
if r -r rest:http://ashiato:wrong@$SRV:8000/ashiato/ snapshots >/dev/null 2>&1; then echo "FAIL"; exit 1; else echo "OK: 断られた"; fi
echo "== ほかの道（/other/）には同じ利用者でも届かない（--private-repos）"
if r -r rest:http://ashiato:s3cret@$SRV:8000/other/ init >/dev/null 2>&1; then echo "FAIL"; exit 1; else echo "OK: 断られた"; fi
echo "== 消す権限がある（--append-only でない）: 外して prune できる"
r -r $OK backup /src -q
id=$(r -r $OK snapshots --json | python3 -c 'import json,sys;print(sorted(json.load(sys.stdin),key=lambda s:s["time"])[0]["short_id"])')
r -r $OK forget $id -q && r -r $OK prune -q && echo "OK: forget と prune が通った"
echo "== 別の保管庫（同じ受け口の別の合言葉で作った）を指すと、鍵で開けない"
HT2=$(docker run --rm httpd:2.4-alpine htpasswd -nbB other pw2); HT3=$(docker run --rm httpd:2.4-alpine htpasswd -nbB empty pw3)
printf '%s\n%s\n%s\n' "$HT" "$HT2" "$HT3" > "$W/data/.htpasswd"; docker restart $SRV >/dev/null; sleep 2
docker run --rm -h st31 --network $NET -e RESTIC_CACHE_DIR=/tmp/c -e RESTIC_PASSWORD=otherkey restic/restic:0.18.1 -r rest:http://other:pw2@$SRV:8000/other/ init >/dev/null
if r -r rest:http://other:pw2@$SRV:8000/other/ snapshots >/dev/null 2>&1; then echo "FAIL: 別の保管庫を開けた"; exit 1; else echo "OK: 自分の鍵では開けない（取り違えに気づける）"; fi
echo "== 保管庫の id は config から読め、取り違えの確かめに使える"
r -r $OK cat config | python3 -c 'import json,sys;print("id=",json.load(sys.stdin)["id"][:12])'
echo "== P15: 保管庫が無い道を開くと終了コード 10、合言葉が違うと 10 以外（Q12 の repo_missing と auth_failed を見分ける）"
set +e
r -r rest:http://empty:pw3@$SRV:8000/empty/ cat config >/dev/null 2>&1; rc_missing=$?
r -r rest:http://ashiato:wrong@$SRV:8000/ashiato/ cat config >/dev/null 2>&1; rc_auth=$?
set -e
echo "保管庫が無い: rc=$rc_missing / 合言葉が違う: rc=$rc_auth"
[ "$rc_missing" = 10 ] || { echo "FAIL: 保管庫が無いのに rc が 10 でない"; exit 1; }
[ "$rc_auth" != 10 ] || { echo "FAIL: 合言葉が違うのに rc が 10"; exit 1; }
echo ALL OK
