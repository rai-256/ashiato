#!/usr/bin/env bash
# ST31 の前提 P3・P4・P8・P9・P10・P11 を、使い捨ての置き場で restic 0.18.1 に当てて確かめる。
# 使い方: bash premise-checks/restic-local.sh   （docker が要る。終わったら置き場を消す）
set -euo pipefail
IMG=restic/restic:0.18.1
W=$(mktemp -d); trap 'docker run --rm -v "$W":/w --entrypoint sh $IMG -c "rm -rf /w/*" >/dev/null 2>&1; rm -rf "$W"' EXIT
mkdir -p "$W/src" "$W/repo"
r() { docker run --rm -h st31 -e RESTIC_CACHE_DIR=/w/cache -u "$(id -u):$(id -g)" -e RESTIC_PASSWORD=pw1 -e RESTIC_REPOSITORY=/w/repo -v "$W":/w "$IMG" "$@"; }
packs() { find "$W/repo/data" -type f | wc -l; }
r init >/dev/null
echo "== P3: 中身は暗号化され、同じ中身は 2 回送らない"
head -c 4000000 /dev/urandom > "$W/src/a.bin"; echo 'ST31-PLAINTEXT-MARKER' > "$W/src/m.txt"
r backup /w/src --time '2025-01-05 02:00:00' --tag week -q
s1=$(du -sb "$W/repo/data" | cut -f1)
cp "$W/src/a.bin" "$W/src/a-copy.bin"
r backup /w/src --time '2025-01-12 02:00:00' --tag week -q
s2=$(du -sb "$W/repo/data" | cut -f1)
echo "data 1回目=$s1 2回目（同じ 4MB を別名で足した）=$s2 増分=$((s2-s1))"
if grep -rq 'ST31-PLAINTEXT-MARKER' "$W/repo"; then echo "P3 FAIL: 平文が保管庫に見える"; exit 1; else echo "P3 OK: 平文の印は保管庫に無い"; fi
echo "== P10: forget --keep-within は保管庫の最新の写しから数える"
for d in 2025-03-02 2025-06-01 2025-09-07 2025-12-07 2026-02-01; do echo "$d" > "$W/src/d.txt"; r backup /w/src --time "$d 02:00:00" --tag week -q; done
r snapshots --compact | tail -n +1
echo "-- keep-within 6m（最新 2026-02-01 から数えると 2025-08-01 以降が残る）"
r forget --keep-within 6m --dry-run 2>&1 | grep -E 'remove|keep' -A20 | head -30
echo "== P10b: 先の日付の写し（時計が進んだ回）を足すと基準がずれる"
echo future > "$W/src/d.txt"; r backup /w/src --time '2027-06-01 02:00:00' --tag week -q
r forget --keep-within 6m --dry-run 2>&1 | grep -cE '^[0-9a-f]{8} ' || true
r forget --keep-within 6m --dry-run 2>&1 | sed -n '1,40p'
echo "== P4/P9: 写しを id で外し prune すると、どこからも指されない塊のファイルが消える"
before=$(packs); big=$(r snapshots --json | python3 -c 'import json,sys;print(json.load(sys.stdin)[0]["short_id"])')
# 4MB の a.bin を含む写しを全部外すため、a.bin を消してから新しい写しを作り、古いものを全部外す
rm "$W/src/a.bin" "$W/src/a-copy.bin"; r backup /w/src --time '2027-06-02 02:00:00' --tag week -q
keep=$(r snapshots --json | python3 -c 'import json,sys;print(sorted(json.load(sys.stdin),key=lambda s:s["time"])[-1]["short_id"])')
ids=$(r snapshots --json | python3 -c "import json,sys;print(' '.join(s['short_id'] for s in json.load(sys.stdin) if s['short_id']!='$keep'))")
r forget $ids -q
mid=$(du -sb "$W/repo/data" | cut -f1)
r prune -q
after=$(du -sb "$W/repo/data" | cut -f1)
echo "data バイト: forget の後（prune 前）=$mid  prune の後=$after  （塊のファイル数 前=$before 後=$(packs)）"
[ "$after" -lt 1000000 ] && echo "P4/P9 OK: prune で 4MB の塊が消えた（保管先は自分の機器のファイルなので残らない）" || { echo "P4/P9 FAIL"; exit 1; }
echo "== P8: key passwd で包みだけが替わり、中身の鍵は替わらない"
m1=$(r cat masterkey | sha256sum | cut -c1-16)
docker run --rm -h st31 -e RESTIC_CACHE_DIR=/w/cache -u "$(id -u):$(id -g)" -e RESTIC_PASSWORD=pw1 -e RESTIC_REPOSITORY=/w/repo -e RESTIC_NEW_PASSWORD=pw2 -v "$W":/w $IMG key passwd --new-password-file /dev/null >/dev/null 2>&1 || \
  { printf pw2 > "$W/np"; docker run --rm -h st31 -e RESTIC_CACHE_DIR=/w/cache -u "$(id -u):$(id -g)" -e RESTIC_PASSWORD=pw1 -e RESTIC_REPOSITORY=/w/repo -v "$W":/w $IMG key passwd --new-password-file /w/np >/dev/null; }
m2=$(docker run --rm -h st31 -e RESTIC_CACHE_DIR=/w/cache -u "$(id -u):$(id -g)" -e RESTIC_PASSWORD=pw2 -e RESTIC_REPOSITORY=/w/repo -v "$W":/w $IMG cat masterkey | sha256sum | cut -c1-16)
echo "masterkey の指紋 前=$m1 後=$m2"; [ "$m1" = "$m2" ] && echo "P8 OK: 中身の鍵は同じ" || { echo "P8 FAIL"; exit 1; }
if r snapshots >/dev/null 2>&1; then echo "P8 FAIL: 古い合言葉がまだ通る"; exit 1; else echo "P8 OK: 古い合言葉は通らない"; fi
echo "== P11: 読めないファイルがあると、写しは作られ終了コード 3"
mkdir -p "$W/src2"; echo ok > "$W/src2/ok.txt"; echo no > "$W/src2/no.txt"; chmod 000 "$W/src2/no.txt"
set +e; docker run --rm -h st31 -e RESTIC_CACHE_DIR=/w/cache -u "$(id -u):$(id -g)" -e RESTIC_PASSWORD=pw2 -e RESTIC_REPOSITORY=/w/repo -v "$W":/w $IMG backup /w/src2 -q >/dev/null 2>&1; rc=$?; set -e
chmod 600 "$W/src2/no.txt"
n=$(docker run --rm -h st31 -e RESTIC_CACHE_DIR=/w/cache -u "$(id -u):$(id -g)" -e RESTIC_PASSWORD=pw2 -e RESTIC_REPOSITORY=/w/repo -v "$W":/w $IMG snapshots --json --path /w/src2 | python3 -c 'import json,sys;print(len(json.load(sys.stdin)))')
echo "終了コード=$rc src2 の写しの数=$n"; [ "$rc" = 3 ] && [ "$n" = 1 ] && echo "P11 OK" || { echo "P11 FAIL"; exit 1; }
echo "ALL OK"
