#!/usr/bin/env bash
# 最短の縦串。ダミーを 1 件入れて → 保存され → 取り出せる、を機能ゼロで通す。
# 部品が個別に動くことしか見ていない他の項目と違い、
# **A で決めたもの同士が噛み合うかを見るのはこの 1 本だけ**（製造準備 B）。
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -f .env ]; then set -a; . ./.env; set +a; fi   # tools/stack.sh と同じ。CI は環境で渡す
. tools/ports.sh     # worktree ごとのポート（Story を並行して走らせても取り合わない。ST05）
# 合言葉は .env の URL から（ST28 / design D19）。port だけをこの worktree のものに差し替える
export DATABASE_URL="$(ashiato_db_url "${DATABASE_URL:?.env を読み込む（set -a; . ./.env; set +a）か DATABASE_URL を渡す}")"
export DATABASE_OWNER_URL="$(ashiato_db_url "${DATABASE_OWNER_URL:?.env を読み込むか DATABASE_OWNER_URL を渡す（移行は所有者の接続で当てる）}")"
export BIND="127.0.0.1:${ASHIATO_HTTP_PORT}"   # port は worktree ごと（.env の BIND の port より優先。ST05）
export API_TOKEN="${API_TOKEN:-smoke-token-0123456789abcdef}"
export WEB_PASSWORD="${WEB_PASSWORD:?.env を読み込む（set -a; . ./.env; set +a）か WEB_PASSWORD を渡す}"
export WEB_SESSION_KEY="${WEB_SESSION_KEY:-smoke-session-key-0123456789abcdef}"
ARCHIVE_USER="00000000-0000-0000-0000-000000000000"
ARCHIVE_ROOT=$(mktemp -d)
export ASHIATO_ARCHIVE_USER_ID="$ARCHIVE_USER"
export ASHIATO_INBOX_DIR="$ARCHIVE_ROOT/inbox"
export ASHIATO_DOWNLOADS_DIR="$ARCHIVE_ROOT/downloads"
export ASHIATO_ARCHIVE_COPY_DIR="$ARCHIVE_ROOT/copies"
mkdir -p "$ASHIATO_INBOX_DIR" "$ASHIATO_DOWNLOADS_DIR" "$ASHIATO_ARCHIVE_COPY_DIR"
# 写真の原本の置き場（D-02。ST09）。設定された置き場は作られないので、サーバを起動する前に作る
export ASHIATO_MEDIA_DIR="$ARCHIVE_ROOT/media"
mkdir -p "$ASHIATO_MEDIA_DIR"
# 状態の置き場（空きの記録 storage/free-history*.json など。CH30）も一時の場所に向ける。
# 向けないと、開発者の本物の置き場（~/.local/share/ashiato など）に書き、同じ機械の開発版のサーバと記録を共有する（code.md R31）
export ASHIATO_STATE_DIR="$ARCHIVE_ROOT/state"
AUTH=(-H "authorization: Bearer $API_TOKEN")

# `archive-shape.sh` は差し替えずに呼ぶ —— 手元に `psql` が無ければ道具自身が開発用コンテナの
# `psql` へ回す（code-verify R68。前は smoke だけが差し替えて緑になり、本人の機械では止まっていた）。

# SRV が無いときに kill "${SRV:-0}" とすると kill 0 = プロセスグループ全体（呼び出し元の verify-run ごと）を止める
cleanup() { if [ -n "${SRV:-}" ]; then kill "$SRV" 2>/dev/null || true; fi; docker compose down -v >/dev/null 2>&1 || true; rm -rf "$ARCHIVE_ROOT"; }
trap cleanup EXIT

echo "== 1. DB を起動（**まっさらにしてから**）"
# **前提を書かないと再現しない**（ST02 の review/code.md の R14）。
# `cargo test` は本物の DB を使うので、その直後に走らせると手順 6 の件数が合わない。
# 末尾の trap と対にして、先頭でも落とす。
docker compose down -v >/dev/null 2>&1 || true
docker compose up -d --wait db >/dev/null
./tools/db-roles.sh

echo "== 2. 移行を当ててからサーバを起動（サーバは移行を当てない。所有者・管理者の秘密は環境から外す）"
# **ビルドを起動待ちの外に出す。** cargo run のままだと待ち時間の中でコンパイルが走り、
# CI の cold build（2〜4 分）が 60 秒の待ちを超えて「起動しない」と誤判定する
# （実測: GitHub Actions で curl exit 7 / run 34209473342）。
# 生成物を直接起動するので、trap の kill が確実にサーバへ届く利点もある。
cargo build -q -p ashiato-server --bin ashiato-server
MIGRATE_BACKUP=off ./target/debug/ashiato-server migrate   # 縦串の DB は毎回作り直す使い捨て（退避しない）
export ASHIATO_BACKUP=off   # 同じ理由で、サーバの毎日のバックアップ（ST30）も起こさない
env -u POSTGRES_PASSWORD -u OWNER_DB_PASSWORD -u DATABASE_OWNER_URL ./target/debug/ashiato-server & SRV=$!
# timing-ok: 60 回 × 1 秒で、混雑時に長くなる側へだけ外れる起動待ち
for _ in $(seq 1 60); do curl -sf "http://$BIND/healthz" >/dev/null && break; sleep 1; done
curl -sf "http://$BIND/healthz" >/dev/null
# 画面の合言葉でログインした印で読む（ST44 D13）。失敗は理由を出して止まる（/code-review R22）
login_header="$(tools/web-login.sh "http://$BIND")" && [ -n "$login_header" ] \
  || { echo "error: 画面にログインできない（$BIND の WEB_PASSWORD がこの環境の値と同じか確かめる）" >&2; exit 1; }
READ=(-H "$login_header")
# 書庫の取り込み器の見回りの間隔を 1 秒にする（登録簿の値。環境変数では設定できない。ST13 / design D4）。
# 取り込み器は 1 秒ごとに登録簿を読むので、この後の待ちは長くて 1 秒
docker compose exec -T db psql -q -U ashiato -d ashiato -c \
  "UPDATE core.source SET fetch_interval_sec = 1 WHERE logical_source = 's01-archive-inbox';"

echo "== 2b. Scenario: サーバの実行時の環境に所有者と管理者の合言葉が無い"
env_dump="$(tr '\0' '\n' < "/proc/$SRV/environ")"
for name in POSTGRES_PASSWORD OWNER_DB_PASSWORD DATABASE_OWNER_URL; do
  if printf '%s\n' "$env_dump" | grep  "^$name=" >/dev/null ; then echo "  NG $name がサーバの環境にある"; exit 1; fi
done
# 値そのもの（別の名前で渡っていても見つかる）。値は出さない
for name in POSTGRES_PASSWORD OWNER_DB_PASSWORD; do
  value="${!name:-}"
  [ -n "$value" ] || { echo "  NG $name が手元に無く、環境に無いことを値で確かめられない"; exit 1; }
  if printf '%s\n' "$env_dump" | grep -F -- "$value" >/dev/null ; then echo "  NG $name の値がサーバの環境にある"; exit 1; fi
done
echo "  OK サーバの環境に管理者・所有者の合言葉も所有者の接続先も無い"

echo "== 3. ソースを登録簿へ 1 行（FR-61: API を変えずにソースを増やす）"
docker compose exec -T db psql -q -U ashiato -d ashiato -c \
  "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
   VALUES ('smoke','縦串の確認用',21600,'none') ON CONFLICT DO NOTHING;"

# **登録簿の行を、これから送る記録より前の日付にする**（深掘り 第 8 回 Q29）。
# 収集開始日は「登録簿に行ができた日**以降**」の記録・生存信号からしか引かない ——
# 端末の時計が狂った 1 件で開始日が 1999 年に落ち、二度と戻らないのを防ぐため。
# この縦串は日境界を決め打ちで見るために 2026-03 の日付を送るが、
# 登録簿の行は `now()`（当日）で作られるので、**そのままだと全部が「登録より前」になる**。
# 本番では登録簿の行が先にあって収集が後から始まる（FK がそれを強制している）ので、
# ここで揃えるのが本番と同じ形。
# **`WHERE` を付ける**（review/code-r2.md の H-6 / I6）。付けずに全行を書き換えていたので、
# `DATABASE_URL` の向き先を間違えると**登録簿にしか無い事実を黙って消す**形になっていた
# （`registered_at` は第 8 回 Q29 以降、収集開始日の算出根拠になった列）。
docker compose exec -T db psql -q -U ashiato -d ashiato -c \
  "UPDATE core.source SET registered_at = '2026-01-01T00:00:00+09:00'
    WHERE logical_source IN ('smoke','c01-location','c01-app-usage','c01-app-usage-rollup','c01-photo',
                             'c02-window','c02-browser-history');"

# Scenario: 1 件だけの裸の要求も受け取る
#   （配列に包まずに 1 件だけ送る）
echo "== 4. ダミーを 1 件送る"
BODY='{"id":"11111111-1111-4111-8111-111111111111","user_id":"00000000-0000-0000-0000-000000000000",
"logical_source":"smoke","external_id":null,"device_id":"smoke-dev","origin":"collected",
"event_time":"2026-09-08T02:00:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,
"raw":"{\"hello\":\"world\"}","payload":{"hello":"world"}}'
R1=$(curl -sf "${AUTH[@]}" -X POST "http://$BIND/ingest" -H 'content-type: application/json' -d "$BODY")
echo "   → $R1"
# **応答の形まで見る**（design D12: 裸のオブジェクトでは返さない）。
# grep だけだと、互換のために 1 件を裸で返す実装が素通りする
[ "$(printf '%s' "$R1" | jq -r 'type')" = "array" ] || { echo "応答が配列でない"; exit 1; }
[ "$(printf '%s' "$R1" | jq 'length')" = "1" ] || { echo "長さ 1 の配列でない"; exit 1; }
[ "$(printf '%s' "$R1" | jq -r '.[0].duplicate')" = "false" ] || { echo "重複と判定された"; exit 1; }

# Scenario: 再送しても重複しない
echo "== 5. もう一度同じものを送る（FR-22: 再送しても行が増えない）"
R2=$(curl -sf "${AUTH[@]}" -X POST "http://$BIND/ingest" -H 'content-type: application/json' -d "$BODY")
echo "   → $R2"
echo "$R2" | grep  '"duplicate":true' >/dev/null

echo "== 6. 取り出す（論理削除を効かせたビュー越し）"
N=$(curl -sf "${READ[@]}" "http://$BIND/events" | grep -o '"id"' | wc -l)
echo "   → $N 件"
[ "$N" -eq 1 ] || { echo "1 件のはずが $N 件"; exit 1; }

# Scenario: 未登録のソースは拒否される
echo "== 7. 未登録のソースは受け付けない（登録簿が関門になっている）"
BAD=${BODY/smoke/unknown-source}
code=$(curl -s "${AUTH[@]}" -o /dev/null -w '%{http_code}' -X POST "http://$BIND/ingest" \
  -H 'content-type: application/json' -d "$BAD")
[ "$code" = "400" ] || { echo "400 のはずが $code"; exit 1; }

echo "== 8. バックアップを取り、別の場所へ戻して同じ 1 件が読める（A-3）"
docker compose exec -T db pg_dump -U ashiato -d ashiato > /tmp/ashiato-smoke.sql
docker compose exec -T db psql -q -U ashiato -d postgres -c "CREATE DATABASE restored;"
docker compose exec -T db psql -q -U ashiato -d restored < /tmp/ashiato-smoke.sql >/dev/null
M=$(docker compose exec -T db psql -tA -U ashiato -d restored -c \
  "SELECT count(*) FROM core.event_live;")
echo "   → 復元先に $M 件"
[ "$M" = "1" ] || { echo "復元先が 1 件でない"; exit 1; }

# Scenario: 資格情報が無いと拒否される
# Scenario: 同じ PC の別プロセスからでも拒否される
#   （curl は同じ PC の**別プロセス**。網の外を止めても、これは PERM-7 では止まらない）
echo "== 9. 合言葉が無い要求は 401（PERM-8: 同じ PC の別プロセスにも素通しさせない）"
# **読み出し口と取り込み口の両方**を見る（tasks 9.9）。片方だけだと、
# 書き込み側が素通しになっても気付かない —— 資格情報が要るのは「すべての API 要求」（PERM-10）
code=$(curl -s -o /dev/null -w '%{http_code}' "http://$BIND/events")
[ "$code" = "401" ] || { echo "/events が 401 のはずが $code"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://$BIND/ingest" \
  -H 'content-type: application/json' -d "$BODY")
[ "$code" = "401" ] || { echo "/ingest が 401 のはずが $code"; exit 1; }
# 合言葉が違うときも 401（無いときだけ見て済ませない）
code=$(curl -s -H "authorization: Bearer wrong-token-0123456789abcdef" \
  -o /dev/null -w '%{http_code}' "http://$BIND/events")
[ "$code" = "401" ] || { echo "違う合言葉で $code"; exit 1; }
[ "$(curl -sf "${READ[@]}" "http://$BIND/events" | grep -o '"id"' | wc -l)" -eq 1 ] \
  || { echo "断ったはずの要求で行が増えている"; exit 1; }

# ------------------------------------------------------------------ ST12（書庫の実経路）

# Scenario: 最終日はいちばん新しい出来事の日
# Scenario: 印を置くと確認待ちの書庫が格納される
# Scenario: 同じ書庫をもう一度置いても行が増えない
echo "== 9b. 合成の Takeout を形の確認後に読み、別名の再配置では増やさない（ST12）"
ARCHIVE_FIXTURE="$ARCHIVE_ROOT/fixture"
mkdir -p "$ARCHIVE_FIXTURE/Takeout/YouTube"
printf '%s' '[{"time":"2026-09-12T03:00:00Z","title":"smoke を視聴しました","titleUrl":"https://www.youtube.com/watch?v=smoke","products":["YouTube"]}]' \
  > "$ARCHIVE_FIXTURE/Takeout/YouTube/watch-history.json"
# 題名は日本語の決まり文句（視聴しました）、`products` は YouTube。言語の当たらない形には印を置けない（ST47 / D6・D10）。
# **同じ形のファイルを 2 つ**（分割書庫の別の場所にある視聴履歴）。印が形ごとに 1 行であることを見る（R49）
mkdir -p "$ARCHIVE_FIXTURE/Takeout/YouTube 2"
printf '%s' '[{"time":"2026-09-11T03:00:00Z","title":"smoke2 を視聴しました","titleUrl":"https://www.youtube.com/watch?v=smoke2","products":["YouTube"]}]' \
  > "$ARCHIVE_FIXTURE/Takeout/YouTube 2/watch-history.json"
(cd "$ARCHIVE_FIXTURE" && zip -q -r "$ASHIATO_INBOX_DIR/takeout-smoke.zip" Takeout)
shape_started=$SECONDS
shape_deadline=$((shape_started + 30))
while (( SECONDS < shape_deadline )); do
  SHAPE=$(docker compose exec -T db psql -qtA -U ashiato -d ashiato \
    -c "SELECT shape_hash FROM core.archive_pending_shape WHERE user_id = '$ARCHIVE_USER'::uuid LIMIT 1")
  [ -n "$SHAPE" ] && break
  sleep 1
done
[ -n "${SHAPE:-}" ] || { echo "書庫の形が確認待ちにならない（待った $((SECONDS - shape_started)) 秒、最後に見た値: ${SHAPE:-空}）"; exit 1; }
# Scenario: 形の確認の出力に見分けた中身と製品の名前と件数が出る
# 引数なしの一覧（本人が最初に叩く形）。`-c` で渡していたときは必ず構文エラーで落ちた（R49）
listing=$(tools/archive-shape.sh) || { echo "形の一覧が落ちる"; exit 1; }
printf '%s' "$listing" | grep  "$SHAPE"  >/dev/null || { echo "形の一覧に確認待ちの形が出ない: $listing"; exit 1; }
printf '%s' "$listing" | grep -E '"kind": ?"YouTube"'  >/dev/null || { echo "形の一覧に見分けた中身が出ない: $listing"; exit 1; }
tools/archive-shape.sh --confirm "$SHAPE"
marks=$(docker compose exec -T db psql -qtA -U ashiato -d ashiato \
  -c "SELECT count(*) FROM core.archive_shape_confirmation WHERE user_id = '$ARCHIVE_USER'::uuid AND shape_hash = '$SHAPE'")
[ "$marks" = "1" ] || { echo "同じ形の印が $marks 行ある（確認待ちのファイルの数だけ積まれている）"; exit 1; }
# 画面と同じく `user_id` を付けずに読む（R47。必須にしていたときは 400 だった）
curl -sf "${READ[@]}" "http://$BIND/archives/status" >/dev/null \
  || { echo "/archives/status が user_id 無しで読めない（画面の箱が必ず失敗になる）"; exit 1; }
status_started=$SECONDS
status_deadline=$((status_started + 30))
while (( SECONDS < status_deadline )); do
  status=$(curl -sf "${READ[@]}" "http://$BIND/archives/status?user_id=$ARCHIVE_USER")
  if printf '%s' "$status" | jq -e '.sources[] | select(.logical_source == "c03-youtube-watch") | .last_event_on == "2026-09-12"' >/dev/null; then break; fi
  sleep 1
done
printf '%s' "$status" | jq -e '.sources[] | select(.logical_source == "c03-youtube-watch") | .last_event_on == "2026-09-12"' >/dev/null \
  || { echo "書庫の最終日が /archives/status に出ない（待った $((SECONDS - status_started)) 秒、最後に見た値: $status）"; exit 1; }
before=$(curl -sf "${READ[@]}" "http://$BIND/coverage?from=2026-09-12&to=2026-09-12&user_id=$ARCHIVE_USER" | jq '[.[] | .days[] | .event_count] | add')
cp "$ASHIATO_INBOX_DIR/取り込み済み/takeout-smoke.zip" "$ASHIATO_INBOX_DIR/takeout-smoke-again.zip"
# timing-ok: D12。別名の同じ書庫で件数が増えない短い窓を見る
sleep 3
after=$(curl -sf "${READ[@]}" "http://$BIND/coverage?from=2026-09-12&to=2026-09-12&user_id=$ARCHIVE_USER" | jq '[.[] | .days[] | .event_count] | add')
[ "$before" = "$after" ] || { echo "別名の同じ書庫で稼働状況の件数が増えた: $before -> $after"; exit 1; }
echo "   → 最終日 2026-09-12 / 件数 $after（別名でも不変）"

# Scenario: 決まり文句の当たらない YouTube の形には印を置けない
echo "== Scenario: 決まり文句の当たらない YouTube の形には印を置けない"
NOPHRASE_FIXTURE="$ARCHIVE_ROOT/fixture-nophrase"
mkdir -p "$NOPHRASE_FIXTURE/Takeout/YouTube"
printf '%s' '[{"time":"2026-09-10T03:00:00Z","title":"Look at this","titleUrl":"https://www.youtube.com/watch?v=nophrase"}]' \
  > "$NOPHRASE_FIXTURE/Takeout/YouTube/watch-history.json"
(cd "$NOPHRASE_FIXTURE" && zip -q -r "$ASHIATO_INBOX_DIR/takeout-nophrase.zip" Takeout)
nophrase_started=$SECONDS
nophrase_deadline=$((nophrase_started + 30))
while (( SECONDS < nophrase_deadline )); do
  NOPHRASE=$(docker compose exec -T db psql -qtA -U ashiato -d ashiato \
    -c "SELECT shape_hash FROM core.archive_pending_shape WHERE user_id = '$ARCHIVE_USER'::uuid AND shape->'languages' = '[]'::jsonb LIMIT 1")
  [ -n "$NOPHRASE" ] && break
  sleep 1
done
[ -n "${NOPHRASE:-}" ] || { echo "言語の当たらない YouTube の形が確認待ちにならない（待った $((SECONDS - nophrase_started)) 秒、最後に見た値: ${NOPHRASE:-空}）"; exit 1; }
marks_before=$(docker compose exec -T db psql -qtA -U ashiato -d ashiato -c "SELECT count(*) FROM core.archive_shape_confirmation")
# 理由の控えは worktree ごとに別の場所へ（固定の /tmp だと並走する worktree の smoke と取り合う）。
# $ARCHIVE_ROOT は mktemp -d で、cleanup が消す。
NOPHRASE_ERR="$ARCHIVE_ROOT/nophrase.err"
if tools/archive-shape.sh --confirm "$NOPHRASE" 2>"$NOPHRASE_ERR"; then
  echo "言語の当たらない YouTube の形に印が置けてしまう"; exit 1
fi
grep -q '決まり文句' "$NOPHRASE_ERR" || { echo "断る理由が出ない: $(cat "$NOPHRASE_ERR")"; exit 1; }
marks_after=$(docker compose exec -T db psql -qtA -U ashiato -d ashiato -c "SELECT count(*) FROM core.archive_shape_confirmation")
[ "$marks_before" = "$marks_after" ] || { echo "断ったのに印の表の行が増えた: $marks_before -> $marks_after"; exit 1; }
tools/archive-shape.sh | grep  "$NOPHRASE"  >/dev/null || { echo "断った形が確認待ちから消えた"; exit 1; }
echo "   → 印を置かずに断り、確認待ちのまま"



# ここから下は ST01 で足した実データ経路（tasks 8.1）。
# **上の 1〜9 は骨格の縦串**（ダミー 1 件）。下は位置の記録そのものを通す。

psql() { docker compose exec -T db psql -qtA -v ON_ERROR_STOP=1 -U ashiato -d ashiato "$@"; }
post()  { curl -s "${AUTH[@]}" -H 'content-type: application/json' -o /tmp/smoke.body \
            -w '%{http_code}' -X POST "http://$BIND/ingest" -d "$1"; }

echo "== 9b. アプリ利用のイベントと集計を取り込み、同じ 2 件の再送では増やさない（ST06）"
usage='[{"id":"06000001-0000-4000-8000-000000000000",
  "user_id":"00000000-0000-0000-0000-000000000000","logical_source":"c01-app-usage",
  "external_id":null,"device_id":"c01-smoke","origin":"collected",
  "event_time":"2026-09-08T02:30:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,
  "raw":"{\"package\":\"dev.ashiato.example\",\"event_type\":1,\"event_time\":\"2026-09-08T02:30:00Z\"}",
  "payload":{"package":"dev.ashiato.example","event_type":1,"event_time":"2026-09-08T02:30:00Z"}},
 {"id":"06000002-0000-4000-8000-000000000000",
  "user_id":"00000000-0000-0000-0000-000000000000","logical_source":"c01-app-usage-rollup",
  "external_id":null,"device_id":"c01-smoke","origin":"collected",
  "event_time":"2026-09-08T03:00:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,
  "raw":"{\"granularity\":\"daily\",\"package\":\"dev.ashiato.example\",\"begin\":\"2026-09-07T15:00:00Z\",\"end\":\"2026-09-08T03:00:00Z\",\"last_used\":\"2026-09-08T02:30:00Z\",\"last_visible\":\"2026-09-08T02:30:00Z\",\"last_foreground_service_used\":\"1970-01-01T00:00:00Z\",\"total_foreground_ms\":60000,\"total_visible_ms\":60000,\"total_foreground_service_ms\":0}",
  "payload":{"granularity":"daily","package":"dev.ashiato.example","begin":"2026-09-07T15:00:00Z","end":"2026-09-08T03:00:00Z","last_used":"2026-09-08T02:30:00Z","last_visible":"2026-09-08T02:30:00Z","last_foreground_service_used":"1970-01-01T00:00:00Z","total_foreground_ms":60000,"total_visible_ms":60000,"total_foreground_service_ms":0}}]'
code=$(post "$usage")
[ "$code" = "200" ] || { echo "アプリ利用の 2 件が $code"; exit 1; }
[ "$(jq -c '[.[].duplicate]' /tmp/smoke.body)" = "[false,false]" ] \
  || { echo "初回が新規 2 件でない"; exit 1; }
[ "$(post "$usage")" = "200" ] || { echo "アプリ利用の再送が通らない"; exit 1; }
[ "$(jq -c '[.[].duplicate]' /tmp/smoke.body)" = "[true,true]" ] \
  || { echo "再送が重複 2 件でない"; exit 1; }
got=$(psql -c "SELECT string_agg(logical_source||'='||n, ',' ORDER BY logical_source)
               FROM (SELECT logical_source,count(*) n FROM core.event
                     WHERE logical_source IN ('c01-app-usage','c01-app-usage-rollup')
                     GROUP BY logical_source) s;")
[ "$got" = "c01-app-usage=1,c01-app-usage-rollup=1" ] \
  || { echo "アプリ利用の行数が合わない: $got"; exit 1; }
echo "   → 初回 1 行ずつ / 再送後も 1 行ずつ"
# 原文は **text** で送る（0003 / design D16）。JSON の値ではなく「文字列」なので、
# 送りたい原文をそのまま JSON 文字列にくるむ。
rawstr() { printf '%s' "$1" | jq -Rs .; }

# Scenario: 登録するだけで受け付けられる
#   （10 で登録簿に 1 行足し、11 が API を変えずに通る）
echo "== 10. 登録簿に c01-location を 1 行（API を変えずにソースを増やす）"
# **`external_id_kind` を明示する**（ST03 / 深掘り Q16）。既定は `'record'`（＝断る側）なので、
# 書き忘れると端末からの記録が全件 400 になる。端末は外部サービス上の識別子を持たない。
psql -c "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
         VALUES ('c01-location','携帯端末の位置',300,'none') ON CONFLICT DO NOTHING;" >/dev/null

# Scenario: 複数件を 1 回で受け取る
echo "== 11. 位置を 3 件まとめて送る（design D9: まとめ送り）"
NOW=$(date -u +%Y-%m-%dT%H:%M:%SZ)
batch='['
for i in 1 2 3; do
  [ "$i" -gt 1 ] && batch="$batch,"
  batch="$batch{\"id\":\"$(printf 'aaaaaaa%d-0000-4000-8000-000000000000' "$i")\",
    \"user_id\":\"00000000-0000-0000-0000-000000000000\",
    \"logical_source\":\"c01-location\",\"external_id\":null,\"device_id\":\"c01-smoke\",
    \"origin\":\"collected\",\"event_time\":\"$NOW\",
    \"tz_offset_min\":540,\"tz_id\":\"Asia/Tokyo\",\"schema_version\":1,
    \"unit_system\":\"si\",\"crs\":\"EPSG:4326\",
    \"raw\":$(rawstr "{\"lat\":35.68,\"lon\":139.76,\"acc_m\":$(( 5 + i * 40 )),\"seq\":$i}"),
    \"payload\":{\"lat\":35.68,\"lon\":139.76,\"acc_m\":$(( 5 + i * 40 )),\"seq\":$i}}"
done
batch="$batch]"
code=$(post "$batch"); n=$(jq 'length' /tmp/smoke.body)
echo "   → $code / 結果 $n 件"
[ "$code" = "200" ] || { echo "200 のはずが $code"; exit 1; }
[ "$n" = "3" ] || { echo "3 件の結果のはずが $n 件"; exit 1; }   # tasks 5.2
[ "$(jq '[.[]|select(.accepted)]|length' /tmp/smoke.body)" = "3" ] || { echo "3 件とも受け付けられていない"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event_live WHERE logical_source='c01-location';")" = "3" ] \
  || { echo "3 件入っていない"; exit 1; }

echo "== 12. 水平精度が悪い記録も残る（design D11: 捨てたものは復元できない）"
[ "$(psql -c "SELECT count(*) FROM core.event_live
              WHERE logical_source='c01-location' AND (payload->>'acc_m')::numeric > 100;")" = "1" ] \
  || { echo "精度の悪い 1 件がふるい落とされている"; exit 1; }

echo "== 13. まとめて再送しても行は増えない（FR-22 / tasks 7.5）"
code=$(post "$batch")
echo "   → $code / 重複 $(jq '[.[]|select(.duplicate)]|length' /tmp/smoke.body) 件"
[ "$(jq '[.[]|select(.duplicate)]|length' /tmp/smoke.body)" = "3" ] || { echo "重複と判定されていない"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event_live WHERE logical_source='c01-location';")" = "3" ] \
  || { echo "再送で行が増えた"; exit 1; }

# Scenario: 原文がそのまま残る
# Scenario: 原文は受け取ったまま保存される
# Scenario: 解析済みの文字列は合成済みで保存される
echo "== 14. 原文は素通し・解析済みは NFC（design D2 / FR-18 / FR-27）"
# "が" を NFD（か U+304B + 濁点 U+3099）で送る。原文は NFD のまま、payload は NFC になるべき。
# **原文は text なので丸ごと比べる**（0003 / design D16）—— 中を引くと DB の解釈が挟まる。
nfd_raw=$'{"note":"\u304b\u3099"}'
nfc_body="[{\"id\":\"bbbbbbb1-0000-4000-8000-000000000000\",
  \"user_id\":\"00000000-0000-0000-0000-000000000000\",
  \"logical_source\":\"c01-location\",\"external_id\":null,\"device_id\":\"c01-smoke\",
  \"origin\":\"collected\",\"event_time\":\"2026-09-08T04:00:00Z\",
  \"tz_offset_min\":540,\"tz_id\":\"Asia/Tokyo\",\"schema_version\":1,
  \"raw\":$(rawstr "$nfd_raw"),\"payload\":{\"note\":\"\\u304b\\u3099\"}}]"
code=$(post "$nfc_body"); [ "$code" = "200" ] || { echo "200 のはずが $code"; exit 1; }
got_raw=$(psql -c "SELECT encode(convert_to(raw,'UTF8'),'hex') FROM core.event
                   WHERE id='bbbbbbb1-0000-4000-8000-000000000000';")
got_pay=$(psql -c "SELECT encode(convert_to(payload->>'note','UTF8'),'hex') FROM core.event
                   WHERE id='bbbbbbb1-0000-4000-8000-000000000000';")
want_raw=$(printf '%s' "$nfd_raw" | od -An -tx1 | tr -d ' \n')
echo "   → 原文 $got_raw / 解析済み $got_pay"
# 送ったバイト列とそのまま一致する（tasks 2.2b。**中を引かずに丸ごと**）
[ "$got_raw" = "$want_raw" ] || { echo "原文が変換されている（FR-18 違反）: $want_raw を送った"; exit 1; }
# e3818b e38299（か + 濁点）が原文に残っている＝ NFC 化されていない
case "$got_raw" in *e3818be38299*) : ;; *) echo "原文の濁点が合成されている（FR-18 違反）"; exit 1 ;; esac
# e3818c = NFC（が）
[ "$got_pay" = "e3818c" ] || { echo "解析済みが NFC になっていない（FR-27 違反）"; exit 1; }

# Scenario: 収集側が座標系を指定できる
echo "== 15. 単位系と座標系（FR-28 / design D4）"
[ "$(psql -c "SELECT crs FROM core.event WHERE id='aaaaaaa1-0000-4000-8000-000000000000';")" = "EPSG:4326" ] \
  || { echo "指定した座標系が入っていない"; exit 1; }
# 単位系を省き、座標系だけ別のものを指定した要求（既定が入ること / 指定が通ること）
alt='[{"id":"ccccccc1-0000-4000-8000-000000000000",
  "user_id":"00000000-0000-0000-0000-000000000000",
  "logical_source":"c01-location","external_id":null,"device_id":"c01-smoke",
  "origin":"collected","event_time":"2026-09-08T05:00:00Z",
  "tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,
  "crs":"EPSG:6668",
  "raw":"{\"note\":\"plain\"}","payload":{"note":"plain"}}]'
code=$(post "$alt"); [ "$code" = "200" ] || { echo "200 のはずが $code"; exit 1; }
row=$(psql -c "SELECT unit_system||' '||crs FROM core.event WHERE id='ccccccc1-0000-4000-8000-000000000000';")
echo "   → $row"
[ "$row" = "si EPSG:6668" ] || { echo "既定の単位系か指定した座標系が入っていない"; exit 1; }

# Scenario: 一部が不正でも正しい分は格納される
echo "== 16. 一部が不正でも正しい分は格納される（design D9 / tasks 5.3）"
mixed='[{"id":"ddddddd1-0000-4000-8000-000000000000",
  "user_id":"00000000-0000-0000-0000-000000000000","logical_source":"c01-location",
  "external_id":null,"device_id":"c01-smoke","origin":"collected",
  "event_time":"2026-09-08T06:00:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo",
  "schema_version":1,"raw":"{\"seq\":\"ok1\"}","payload":{"seq":"ok1"}},
 {"id":"ddddddd2-0000-4000-8000-000000000000",
  "user_id":"00000000-0000-0000-0000-000000000000","logical_source":"c01-location",
  "external_id":null,"device_id":"c01-smoke","origin":"guessed",
  "event_time":"2026-09-08T06:01:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo",
  "schema_version":1,"raw":"{\"seq\":\"bad\"}","payload":{"seq":"bad"}},
 {"id":"ddddddd3-0000-4000-8000-000000000000",
  "user_id":"00000000-0000-0000-0000-000000000000","logical_source":"c01-location",
  "external_id":null,"device_id":"c01-smoke","origin":"collected",
  "event_time":"2026-09-08T06:02:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo",
  "schema_version":1,"raw":"{\"seq\":\"ok2\"}","payload":{"seq":"ok2"}}]'
code=$(post "$mixed")
echo "   → $code / $(jq -c '[.[].accepted]' /tmp/smoke.body)"
[ "$code" = "200" ] || { echo "一部成功は 200 のはず（$code）"; exit 1; }
[ "$(jq -c '[.[].accepted]' /tmp/smoke.body)" = "[true,false,true]" ] || { echo "受理の並びが違う"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event WHERE payload->>'seq' IN ('ok1','ok2');")" = "2" ] \
  || { echo "正しい分が格納されていない"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event WHERE payload->>'seq'='bad';")" = "0" ] \
  || { echo "不正な分が格納されている"; exit 1; }

# Scenario: 分類にない値は拒否される
# Scenario: 時刻の欄が欠けた要求は拒否される
# Scenario: 1 件も受け付けなかったときだけ 400
#   （16 の一部不正は 200。ここは全部不正なので 400）
echo "== 17. 断る要求（design D5 / FR-25 / FR-20）"
# 由来が列挙にない → 400。**受け取った値を応答に載せない**
bad_origin=$(printf '%s' "$mixed" | jq -c '[.[1]]')
code=$(post "$bad_origin"); body=$(cat /tmp/smoke.body)
echo "   → 由来: $code $body"
[ "$code" = "400" ] || { echo "400 のはずが $code"; exit 1; }
case "$body" in *guessed*) echo "受け取った値が応答に反射している（design D5 違反）"; exit 1 ;; esac
[ "$(jq -r '.[0].error' /tmp/smoke.body)" = "unknown_origin" ] || { echo "理由の種別が違う"; exit 1; }
# 時刻の欄を欠く → 400（tasks 2.6）
for miss in event_time tz_offset_min tz_id; do
  code=$(post "$(printf '%s' "$mixed" | jq -c "[.[0]|del(.$miss)]")")
  [ "$code" = "400" ] || { echo "$miss を欠いたのに $code"; exit 1; }
done
echo "   → 時刻・地域の欄を欠いた 3 通りとも 400"
[ "$(psql -c "SELECT count(*) FROM core.event WHERE id='ddddddd1-0000-4000-8000-000000000000';")" = "1" ] \
  || { echo "断った要求で行が増減している"; exit 1; }

# Scenario: 到達できる間は 1 時間以内に届く
echo "== 18. 生成から格納まで 1 時間以内（NFR-1 / tasks 8.5）"
lag=$(psql -c "SELECT max(abs(extract(epoch from (ingest_time - event_time))))::int
               FROM core.event WHERE id::text LIKE 'aaaaaaa%';")
echo "   → 最大 ${lag} 秒"
[ "$lag" -lt 3600 ] || { echo "1 時間を超えている"; exit 1; }

# Scenario: 並び・重複・表記が保たれる
echo "== 19. 並び・重複・表記が保たれる（tasks 9.3 / spec「原文を構造として解釈し直さない」）"
# **jsonb だと落ちる検査。** 実測でこの型は
#   キー順を辞書順に並べ替え / 重複キーを 1 つに畳み / 1e2 を 100 に展開する。
# text で持っている限り、送ったものがそのまま返る（0003 / design D16）。
weird_raw='{"b":1,"a":2,"a":3,"n":1.100,"m":1e2,"z":"  spaced  "}'
weird="[{\"id\":\"eeeeeee1-0000-4000-8000-000000000000\",
  \"user_id\":\"00000000-0000-0000-0000-000000000000\",
  \"logical_source\":\"c01-location\",\"external_id\":null,\"device_id\":\"c01-smoke\",
  \"origin\":\"collected\",\"event_time\":\"2026-09-08T07:00:00Z\",
  \"tz_offset_min\":540,\"tz_id\":\"Asia/Tokyo\",\"schema_version\":1,
  \"raw\":$(rawstr "$weird_raw"),\"payload\":{\"seq\":\"weird\"}}]"
code=$(post "$weird"); [ "$code" = "200" ] || { echo "200 のはずが $code"; exit 1; }
got=$(psql -c "SELECT raw FROM core.event WHERE id='eeeeeee1-0000-4000-8000-000000000000';")
echo "   → $got"
[ "$got" = "$weird_raw" ] || {
  echo "原文が構造として解釈し直されている（FR-18 / spec 違反）"
  echo "  送った: $weird_raw"; echo "  戻った: $got"; exit 1; }
# **この検査が jsonb では落ちることを、同じ DB で確かめる** ——
# 検査そのものが空振りしていないことの担保（製造準備 C の作法）
canon=$(psql -c "SELECT ('$weird_raw')::jsonb::text;")
[ "$canon" != "$weird_raw" ] || { echo "jsonb でも同じ値になる（検査が空振りしている）"; exit 1; }
echo "   → jsonb に通すと \"$canon\" に変わる（だからこの型では持てない）"

# Scenario: 出自の欄がすべて埋まる
# Scenario: 2 つの時刻が両方埋まる
# Scenario: 版と単位が埋まる
echo "== 20. 出自・2 つの時刻・版と単位が「送ったとおりに」残る（tasks 9.7 / spec の 3 Scenario）"
# **NULL を数えても意味が無い**（review R3 / R1）—— 0001 で 12 列が NOT NULL なので、
# 行が在る限り「NULL でない」は必ず真になり、DDL の言い換えにしかならない。
# 見るべきは「**送った値が記録として残っているか**」。
want="00000000-0000-0000-0000-000000000000|c01-location|c01-smoke|collected|1|si|EPSG:4326|Asia/Tokyo|540"
n=$(psql -c "SELECT count(*) FROM core.event
             WHERE logical_source='c01-location'
               AND user_id::text||'|'||logical_source||'|'||device_id||'|'||origin||'|'||
                   schema_version||'|'||unit_system||'|'||crs||'|'||tz_id||'|'||tz_offset_min
                   = '$want';")
total=$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='c01-location';")
echo "   → $n / $total 件が送ったとおり"
# 座標系を変えた 1 件（手順 15）だけが外れる。それ以外は全部一致していなければならない
[ "$n" = "$(( total - 1 ))" ] || { echo "送った値と違うものが保存されている"; exit 1; }
[ "$(psql -c "SELECT crs FROM core.event WHERE id='ccccccc1-0000-4000-8000-000000000000';")" = "EPSG:6668" ] \
  || { echo "指定した座標系が残っていない"; exit 1; }

# 2 つの時刻が**別々の意味**を持っている（同じ値を 2 か所に書いているだけ、を潰す）
[ "$(psql -c "SELECT count(*) FROM core.event
              WHERE logical_source='c01-location' AND ingest_time = event_time;")" = "0" ] \
  || { echo "格納の時刻が出来事の時刻の写しになっている（FR-19 の意味が消えている）"; exit 1; }
# 固定の日付で送った分は、格納の時刻が確かに「あとから」入っている
[ "$(psql -c "SELECT count(*) FROM core.event
              WHERE id='bbbbbbb1-0000-4000-8000-000000000000' AND ingest_time > event_time;")" = "1" ] \
  || { echo "格納の時刻が出来事の時刻より後になっていない"; exit 1; }

echo "== 20b. 「収集した」記録に端末識別子が無ければ断る（spec「どの端末が生成したか」/ review R3）"
# **この検査が無いと手順 20 の印は空振りする** —— device_id は 0001 で nullable なので、
# 省いた要求が 200 で通り NULL で保存されていた（独立検証で実測）
no_dev=$(printf '%s' "$mixed" | jq -c '[.[0]|del(.device_id)|.id="f0000001-0000-4000-8000-000000000000"]')
code=$(post "$no_dev")
echo "   → $code / $(jq -r '.[0].error' /tmp/smoke.body)"
[ "$code" = "400" ] || { echo "400 のはずが $code"; exit 1; }
[ "$(jq -r '.[0].error' /tmp/smoke.body)" = "missing_device_id" ] || { echo "理由の種別が違う"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event WHERE id='f0000001-0000-4000-8000-000000000000';")" = "0" ] \
  || { echo "端末識別子の無い記録が格納されている"; exit 1; }
# 「本人が書いた」記録には端末を求めない（禁止の範囲が広がっていないこと）。
# **原文を変える** —— 同じにすると冪等キーが一致して重複になり、
# 「格納された」ことを確かめられない（＝この検査が空振りする）
authored=$(printf '%s' "$no_dev" | jq -c '[.[0]
  | .origin="authored" | .id="f0000002-0000-4000-8000-000000000000"
  | .raw="{\"seq\":\"authored\"}" | .payload={"seq":"authored"}]')
[ "$(post "$authored")" = "200" ] || { echo "本人が書いた記録にまで端末を求めている"; exit 1; }
[ "$(jq -r '.[0].duplicate' /tmp/smoke.body)" = "false" ] || { echo "重複になっている（検査が空振り）"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event
              WHERE id='f0000002-0000-4000-8000-000000000000' AND device_id IS NULL;")" = "1" ] \
  || { echo "端末識別子の無い authored が格納されていない"; exit 1; }

echo "== 20c. DB に格納できない原文を、格納の前に断る（review R11 / R18）"
# **1 件の恒久的な失敗が後続を永久に止めるのを防ぐ。** PostgreSQL の text は U+0000 を
# 格納できず、届くとまとめ送り全体が 500 になって収集側は 1 件も取り除けない
for bad_raw in '""' '"{\u0000}"'; do
  body=$(printf '%s' "$mixed" | jq -c "[.[0]|.raw=$bad_raw|.id=\"f0000003-0000-4000-8000-000000000000\"]")
  code=$(post "$body")
  [ "$code" = "400" ] || { echo "原文 $bad_raw が $code で通った"; exit 1; }
  [ "$(jq -r '.[0].error' /tmp/smoke.body)" = "invalid_raw" ] || { echo "理由の種別が違う"; exit 1; }
done
echo "   → 空の原文と NUL を含む原文の 2 通りとも 400（invalid_raw）"
# **正しい分は道連れにならない。** 不正 1 件を挟んでも他が格納される
mixed_bad=$(printf '%s' "$mixed" | jq -c '[.[0]|.raw=""|.id="f0000004-0000-4000-8000-000000000000"]
  + [.[0]|.id="f0000005-0000-4000-8000-000000000000"|.payload={"seq":"after-poison"}|.raw="{\"seq\":\"after-poison\"}"]')
code=$(post "$mixed_bad")
[ "$code" = "200" ] || { echo "不正 1 件でまとめ送り全体が落ちた（$code）"; exit 1; }
[ "$(jq -c '[.[].accepted]' /tmp/smoke.body)" = "[false,true]" ] || { echo "受理の並びが違う"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event WHERE payload->>'seq'='after-poison';")" = "1" ] \
  || { echo "不正な 1 件の後ろが格納されていない"; exit 1; }
echo "   → 不正を挟んでも後続は格納される"

echo "== 20d. 契約から外れた本文でも、応答の形は結果の配列（review R15）"
# 平文を返すと収集側がパースに失敗し、状態符号の意味を失う
for body in '[]' '5'; do
  code=$(post "$body")
  [ "$code" = "400" ] || { echo "本文 $body が $code"; exit 1; }
  [ "$(jq -r 'type' /tmp/smoke.body)" = "array" ] || { echo "本文 $body の応答が配列でない"; exit 1; }
done
echo "   → 空配列と非配列の 2 通りとも 400 で、本文は配列"

# Scenario: 重複は件数に加えない
#   （13 で 3 件を再送しても、ここの件数は増えていない）
echo "== 21. 稼働記録が取り込みと同じ関門で立つ（FR-33）"
# **日をまたいで合計する。** 稼働記録は日ごとに 1 行なので、送った記録が 2 つの日に
# またがると行が 2 本になる。テスト 11 は NFR-1（生成から格納まで 1 時間以内）を測るために
# event_time に「いま」を使い、テスト 14〜16 は固定の 2026-09-08 を使うので、
# **実行する日によって行数が変わる**。行を 1 本と決め打つと、書いた当日しか通らない。
# **ST02 で `state` 列が消えた**（design D2）—— 7 状態は行に焼かず導出する。
# 稼働記録が持つのは「その日に何件入ったか」だけになった。
cov=$(psql -c "SELECT sum(event_count) FROM core.coverage WHERE logical_source='c01-location';")
echo "   → $cov"
# 3 + NFC 1 + 既定 1 + 混在の 2 + 表記 1 + 端末検査 1 + 原文検査 1 = 10。
# **再送分は数えない**（design D13）
[ "$cov" = "10" ] || { echo "稼働記録の件数が合わない（再送を数えていないか）"; exit 1; }

echo "== 21b. 重複だけが届いた日も、稼働していたことは記録される（spec の Scenario 後半）"
# **別の日を 1 つ作る。** 手順 13 の再送は手順 11 と同じ日なので、
# 重複時に稼働記録を立てないようにしても手順 21 は緑のまま通る（review R17）
lone='[{"id":"f0000006-0000-4000-8000-000000000000",
  "user_id":"00000000-0000-0000-0000-000000000000","logical_source":"c01-location",
  "external_id":null,"device_id":"c01-smoke","origin":"collected",
  "event_time":"2026-01-15T03:00:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo",
  "schema_version":1,"raw":"{\"seq\":\"lone\"}","payload":{"seq":"lone"}}]'
[ "$(post "$lone")" = "200" ] || { echo "1 件目が入らない"; exit 1; }
day=$(psql -c "SELECT event_count FROM core.coverage
               WHERE logical_source='c01-location' AND day='2026-01-15';")
[ "$day" = "1" ] || { echo "その日の稼働記録が 1 件でない: $day"; exit 1; }
# 同じ日に**重複だけ**が届く
[ "$(post "$lone")" = "200" ] || { echo "再送が通らない"; exit 1; }
[ "$(jq -r '.[0].duplicate' /tmp/smoke.body)" = "true" ] || { echo "重複と判定されていない"; exit 1; }
day=$(psql -c "SELECT event_count FROM core.coverage
               WHERE logical_source='c01-location' AND day='2026-01-15';")
echo "   → $day"
# 件数は増えない。**行は残る**（「欠損」と「重複だけ届いた」が区別できなくなる）
[ "$day" = "1" ] || { echo "重複で件数が増えたか、行が消えた: $day"; exit 1; }

echo "== 22. 実データ経路が読み出し口から見える（完了の判定 1 行目）"
[ "$(curl -sf "${READ[@]}" "http://$BIND/events" | jq '[.[]|select(.logical_source=="c01-location")]|length')" = "11" ] \
  || { echo "読み出し口に 11 件見えない"; exit 1; }

# **読み出し口越しでも原文がそのまま返る**（review R11）。
# DB を直に引く手順 19 とは別の経路 —— JSON へ載せ直すときに二重にエスケープされうる
got=$(curl -sf "${READ[@]}" "http://$BIND/events" \
  | jq -r '.[]|select(.id=="eeeeeee1-0000-4000-8000-000000000000")|.raw')
[ "$got" = "$weird_raw" ] || {
  echo "読み出し口で原文が変わっている"
  echo "  送った: $weird_raw"; echo "  戻った: $got"; exit 1; }
echo "   → 読み出し口越しでも原文はそのまま"

# ================================================================ ST02 の縦串
#
# **記録を 1 件も入れずに生存信号だけを送り、稼働状況がその日を②で返す**（tasks 10.1）。
# これが FR-78 の目的そのもの —— 記録経由でしか確かめないと、
# 「記録が 0 件の日の意味が残る」という当の振る舞いに穴が残る。

hbpost() { curl -s "${AUTH[@]}" -H 'content-type: application/json' -o /tmp/smoke.body \
             -w '%{http_code}' -X POST "http://$BIND/heartbeat" -d "$1"; }

echo "== 23. 日境界が Asia/Tokyo（深掘り Q2 / 既存の欠陥 1）"
# 日本時間の 0 時をまたぐ 2 件。**UTC で切ると両方 03-01 に入る**
jst='[{"id":"d0000001-0000-4000-8000-000000000000",
  "user_id":"00000000-0000-0000-0000-000000000000","logical_source":"c01-location",
  "external_id":null,"device_id":"c01-smoke","origin":"collected",
  "event_time":"2026-03-01T14:59:59Z","tz_offset_min":540,"tz_id":"Asia/Tokyo",
  "schema_version":1,"raw":"{\"seq\":\"jst-a\"}","payload":{"seq":"jst-a"}},
 {"id":"d0000002-0000-4000-8000-000000000000",
  "user_id":"00000000-0000-0000-0000-000000000000","logical_source":"c01-location",
  "external_id":null,"device_id":"c01-smoke","origin":"collected",
  "event_time":"2026-03-01T15:00:01Z","tz_offset_min":540,"tz_id":"Asia/Tokyo",
  "schema_version":1,"raw":"{\"seq\":\"jst-b\"}","payload":{"seq":"jst-b"}}]'
[ "$(post "$jst")" = "200" ] || { echo "日境界の 2 件が入らない"; exit 1; }
got=$(psql -c "SELECT string_agg(day::text, ',' ORDER BY day) FROM core.coverage
               WHERE logical_source='c01-location' AND day IN ('2026-03-01','2026-03-02');")
echo "   → $got"
[ "$got" = "2026-03-01,2026-03-02" ] || { echo "日が Asia/Tokyo で切れていない: $got"; exit 1; }

# Scenario: 記録が 0 件でも生存信号があれば稼働が残る
echo "== 24. 記録を 1 件も入れずに生存信号だけを送る（FR-78 / tasks 10.1）"
# c01-photo は 0005 が登録簿に置いた Must ソース。**記録は 1 件も送らない**
[ "$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='c01-photo';")" = "0" ] \
  || { echo "写真に記録が入っている（この検査が空振りする）"; exit 1; }
beat='[{"id":"e1000001-0000-4000-8000-000000000000",
  "user_id":"00000000-0000-0000-0000-000000000000","logical_source":"c01-photo",
  "device_id":"c01-smoke","emitted_at":"2026-03-01T03:00:00Z",
  "capturable":true,"blockers":[],"attempts":4,"successes":4,
  "raw":"{\"alive\":true}"}]'
code=$(hbpost "$beat"); echo "   → $code / $(jq -c '[.[].accepted]' /tmp/smoke.body)"
[ "$code" = "200" ] || { echo "生存信号が 200 で通らない ($code)"; exit 1; }
[ "$(jq -r '.[0].accepted' /tmp/smoke.body)" = "true" ] || { echo "受け付けられていない"; exit 1; }

# Scenario: 同じ生存信号を 2 回送っても 1 行
echo "== 25. 同じ生存信号を再送しても行は 1 つ（第 4 回 Q13）"
[ "$(hbpost "$beat")" = "200" ] || { echo "再送が通らない"; exit 1; }
[ "$(jq -r '.[0].duplicate' /tmp/smoke.body)" = "true" ] || { echo "重複と判定されていない"; exit 1; }
n=$(psql -c "SELECT count(*) FROM core.heartbeat WHERE logical_source='c01-photo';")
[ "$n" = "1" ] || { echo "生存信号が $n 行ある"; exit 1; }

echo "== 26. 稼働状況がその日を「動いていた・記録なし」で返す（FR-54 / design D6）"
cov=$(curl -sf "${READ[@]}" "http://$BIND/coverage?from=2026-03-01&to=2026-03-01")
state=$(printf '%s' "$cov" | jq -r '.[]|select(.logical_source=="c01-photo")|.days[0].state')
echo "   → c01-photo 2026-03-01 = $state"
[ "$state" = "alive_no_record" ] || { echo "②のはずが $state"; exit 1; }
# **記録の件数は 0**（稼働が残っているのは生存信号のおかげ）
[ "$(printf '%s' "$cov" | jq -r '.[]|select(.logical_source=="c01-photo")|.days[0].event_count')" = "0" ] \
  || { echo "記録が 0 件でない"; exit 1; }
# 位置は同じ日に記録があるので①
[ "$(printf '%s' "$cov" | jq -r '.[]|select(.logical_source=="c01-location")|.days[0].state')" = "recorded" ] \
  || { echo "位置が①でない"; exit 1; }
# **Must の 5 ソースすべてが返る**（書庫のソースが追加されてもこの約束は変わらない）
[ "$(printf '%s' "$cov" | jq '[.[] | select(.logical_source == "c01-location" or .logical_source == "c01-app-usage" or .logical_source == "c01-photo" or .logical_source == "c02-window" or .logical_source == "c02-browser-history")] | length')" = "5" ] \
  || { echo "Must の 5 ソースが返っていない"; exit 1; }

echo "== 27. 達成日数と分母、確定か暫定かが返る（NFR-13 / 第 7 回 Q27）"
ach=$(curl -sf "${READ[@]}" "http://$BIND/coverage/achievement")
echo "   → $(printf '%s' "$ach" | jq -c '{verdict, confirmed, not_started: (.not_started|length)}')"
[ "$(printf '%s' "$ach" | jq '.sources|length')" = "5" ] || { echo "5 本ぶん返っていない"; exit 1; }
# 達成日数と分母の両方が返る
printf '%s' "$ach" | jq -e '.sources|all(has("achieved_days") and has("denominator"))' >/dev/null \
  || { echo "達成日数か分母が返っていない"; exit 1; }
# **まだ始まっていないソースがあるので確定日は返らない**（第 7 回 Q27）
[ "$(printf '%s' "$ach" | jq -r '.confirmed')" = "false" ] || { echo "確定になっている"; exit 1; }
[ "$(printf '%s' "$ach" | jq -r '.confirms_on')" = "null" ] || { echo "確定日が返っている"; exit 1; }
printf '%s' "$ach" | jq -e '.not_started|length > 0' >/dev/null \
  || { echo "まだ開始していないソースが示されていない"; exit 1; }

echo "== 28. 生存信号も合言葉を要求する（PERM-10: すべての API 要求）"
for path in "/heartbeat" "/coverage?from=2026-03-01&to=2026-03-01" "/coverage/achievement"; do
  case "$path" in
    /heartbeat) code=$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://$BIND$path" \
                  -H 'content-type: application/json' -d "$beat") ;;
    *)          code=$(curl -s -o /dev/null -w '%{http_code}' "http://$BIND$path") ;;
  esac
  [ "$code" = "401" ] || { echo "$path が 401 のはずが $code"; exit 1; }
done
echo "   → 3 経路とも 401"


# ================================================================ ST03 の縦串
#
# **3 クラスの再送を通しで見る**（tasks 12.1）——
# 端末（外部識別子なし）/ 記録ごとの外部識別子 / 対象ごとの外部識別子。
# 端末のクラスは手順 13 が既に見ているので、ここは外部サービスの 2 クラス。
#
# 併せて `docs/stories/ST03.md` の**完了の判定 4 項目**を通しで確かめる（tasks 12.2）。

echo "== 29. 外部サービスの 2 クラスを登録簿へ（記録ごと / 対象ごと）"
psql -c "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind,
                                  registered_at)
         VALUES ('smoke-ext','外部サービス（記録ごと）',21600,'record','2026-01-01T00:00:00+09:00'),
                ('smoke-subj','外部サービス（対象ごと）',21600,'subject','2026-01-01T00:00:00+09:00')
         ON CONFLICT DO NOTHING;" >/dev/null

extbody() {  # $1=収集側 id / $2=外部識別子 / $3=原文 / $4=更新時刻（空なら省く）
  local upd=""
  [ -n "${4:-}" ] && upd="\"source_updated_at\":\"$4\","
  printf '[{"id":"%s","user_id":"00000000-0000-0000-0000-000000000000",
    "logical_source":"smoke-ext","external_id":"%s","device_id":"smoke-dev",
    "origin":"collected","event_time":"2026-09-08T08:00:00Z",
    "tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,%s
    "raw":%s,"payload":{"seq":"ext"}}]' "$1" "$2" "$upd" "$(rawstr "$3")"
}

# **完了の判定 1**（記録ごとのクラス）: 3 回送っても行が増えない
echo "== 30. 記録ごとの外部識別子を 3 回送る（完了の判定 1）"
for i in 1 2 3; do
  code=$(post "$(extbody "$(printf '10000%03d-0000-4000-8000-000000000000' "$i")" "ext-1" '{"v":1}')")
  [ "$code" = "200" ] || { echo "$i 回目が $code"; exit 1; }
done
n=$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='smoke-ext';")
echo "   → $n 行"
[ "$n" = "1" ] || { echo "3 回送って $n 行（記録ごとの再送で増えた）"; exit 1; }
# **収集側の識別子は毎回新しいのに畳まれている**＝判定に使われていない（深掘り Q14 / Q5）
stored=$(jq -r '.[0].id' /tmp/smoke.body)
[ "$stored" = "10000001-0000-4000-8000-000000000000" ] \
  || { echo "返った識別子が格納されている行のものでない: $stored"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event WHERE id='$stored';")" = "1" ] \
  || { echo "返った識別子で記録を読み出せない"; exit 1; }

# **完了の判定 2**: 更新すると行が増えず、既存行が更新され、前の版が履歴に残る
echo "== 31. 外部サービス側の更新（完了の判定 2）"
code=$(post "$(extbody "10000004-0000-4000-8000-000000000000" "ext-1" '{"v":2}')")
[ "$code" = "200" ] || { echo "更新が $code"; exit 1; }
row=$(psql -c "SELECT count(*)||' '||max(raw) FROM core.event WHERE logical_source='smoke-ext';")
echo "   → $row"
[ "$row" = '1 {"v":2}' ] || { echo "行が増えたか内容が新しくなっていない: $row"; exit 1; }
ver=$(psql -c "SELECT count(*)||' '||max(raw) FROM core.event_version
               WHERE event_id='$stored';")
echo "   → 履歴 $ver"
[ "$ver" = '1 {"v":1}' ] || { echo "前の版が履歴に残っていない: $ver"; exit 1; }
# **古い版はあとから届いても書き換えない**（深掘り Q20）
post "$(extbody "10000005-0000-4000-8000-000000000000" "ext-1" '{"v":3}' "2026-01-01T00:00:00Z")" >/dev/null
post "$(extbody "10000006-0000-4000-8000-000000000000" "ext-1" '{"v":4}' "2025-01-01T00:00:00Z")" >/dev/null
got=$(psql -c "SELECT raw FROM core.event WHERE id='$stored';")
[ "$got" = '{"v":3}' ] || { echo "古い到着で内容が巻き戻った: $got"; exit 1; }

# **完了の判定 2 の除外**（深掘り Q25）: 対象ごとのクラスでは更新が行を増やす
echo "== 32. 対象ごとの外部識別子（完了の判定 1 の 3 クラス目 / Q25 の除外）"
subjbody() {  # $1=id / $2=原文
  printf '[{"id":"%s","user_id":"00000000-0000-0000-0000-000000000000",
    "logical_source":"smoke-subj","external_id":null,"external_ref":"video-42",
    "device_id":"smoke-dev","origin":"collected","event_time":"2026-09-08T09:00:00Z",
    "tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,
    "raw":%s,"payload":{"seq":"subj"}}]' "$1" "$(rawstr "$2")"
}
for i in 1 2 3; do
  code=$(post "$(subjbody "$(printf '20000%03d-0000-4000-8000-000000000000' "$i")" '{"watch":1}')")
  [ "$code" = "200" ] || { echo "$i 回目が $code"; exit 1; }
done
n=$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='smoke-subj';")
[ "$n" = "1" ] || { echo "対象ごとの再送で $n 行（増えている）"; exit 1; }
# 内容が変わると**行が増える**（そのクラスでは更新を追わない。Q25）
post "$(subjbody "20000004-0000-4000-8000-000000000000" '{"watch":2}')" >/dev/null
n=$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='smoke-subj';")
echo "   → 再送 3 回で 1 行 / 内容が変わると $n 行"
[ "$n" = "2" ] || { echo "対象ごとのソースで更新が畳まれている（Q25 の除外が消えた）: $n"; exit 1; }
# **対象の識別子は保持され、判定には使われていない**
[ "$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='smoke-subj' AND external_ref='video-42';")" = "2" ] \
  || { echo "対象の識別子が保持されていない"; exit 1; }

echo "== 33. 「記録ごと」と宣言したソースで識別子を欠けば断られる（深掘り Q4 / Q18）"
noext=$(printf '%s' "$(extbody "30000001-0000-4000-8000-000000000000" "x" '{"v":9}')" \
        | jq -c '[.[0]|.external_id=null]')
code=$(post "$noext")
echo "   → $code / $(jq -r '.[0].error' /tmp/smoke.body)"
[ "$code" = "400" ] || { echo "400 のはずが $code"; exit 1; }
[ "$(jq -r '.[0].error' /tmp/smoke.body)" = "missing_external_id" ] || { echo "理由の種別が違う"; exit 1; }
# 空文字も断る（ST01 が device_id で踏んだのと同型）
empty=$(printf '%s' "$noext" | jq -c '[.[0]|.external_id=""]')
code=$(post "$empty")
[ "$code" = "400" ] || { echo "空文字が $code で通った"; exit 1; }
[ "$(jq -r '.[0].error' /tmp/smoke.body)" = "empty_external_id" ] || { echo "理由の種別が違う"; exit 1; }
echo "   → 識別子なしと空文字の 2 通りとも 400"

# **完了の判定 3**: 本人が消した記録は、同じ内容が別の外部識別子で届いても入らない
echo "== 34. 消した記録は別の識別子でも戻らない（完了の判定 3 / 深掘り Q19）"
psql -c "UPDATE core.event SET deleted_at = now(), deleted_by = 'smoke'
          WHERE logical_source='smoke-ext';" >/dev/null
code=$(post "$(extbody "40000001-0000-4000-8000-000000000000" "ext-99" '{"v":3}')")
echo "   → $code / accepted=$(jq -r '.[0].accepted' /tmp/smoke.body)"
[ "$code" = "200" ] || { echo "受理として返らない（同じ 1 件が永久に送られ続ける）: $code"; exit 1; }
[ "$(jq -r '.[0].accepted' /tmp/smoke.body)" = "true" ] || { echo "受理として返っていない"; exit 1; }
n=$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='smoke-ext';")
[ "$n" = "1" ] || { echo "消した本文が別の識別子で戻った（$n 行）"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event_live WHERE logical_source='smoke-ext';")" = "0" ] \
  || { echo "削除済みの記録が復活している"; exit 1; }

# **完了の判定 4**: 履歴を残さない書き換えと、台帳を残さない消去を DB が拒む
echo "== 35. 履歴の無い書き換えと台帳の無い消去を DB が拒む（完了の判定 4 / Q10 / Q23）"
# **取り込み口を通さず psql から直に撃つ** —— アプリ層の実装では素通りする経路
if psql -c "UPDATE core.event SET raw='{\"tampered\":1}' WHERE logical_source='smoke-ext';" \
     >/dev/null 2>&1; then
  echo "履歴を書かない書き換えが通った（深掘り Q10 の門が効いていない）"; exit 1
fi
if psql -c "UPDATE core.event SET raw='', payload='{}' WHERE logical_source='smoke-ext';" \
     >/dev/null 2>&1; then
  echo "台帳を書かない消去が通った（深掘り Q23 の門が効いていない）"; exit 1
fi
got=$(psql -c "SELECT raw FROM core.event WHERE logical_source='smoke-ext';")
[ "$got" = '{"v":3}' ] || { echo "拒まれたのに原文が変わっている: $got"; exit 1; }
echo "   → 2 通りとも拒まれ、原文は変わらない（細かい台本は tools/check-immutable.sh）"

echo "== 36. 畳んで読む置き場が引ける（深掘り Q8。適用は後続 Story）"
# **畳み込みそのものを見る。** `smoke-subj` の 2 行は内容が違うので 2 グループになるだけで、
# それを数えても「ビューが引ける」ことしか確かめられない（2026-09-12 に直した）。
# 同じ本文を違う外部識別子で 2 件入れて、**1 件に畳まれる**ことを見る。
for n in 1 2; do
  code=$(post "$(extbody "$(printf '50000%03d-0000-4000-8000-000000000000' "$n")" "fold-$n" '{"same":"body"}')")
  [ "$code" = "200" ] || { echo "畳み込みの $n 件目が $code"; exit 1; }
done
folded=$(psql -c "SELECT count(*)||' '||max(folded_rows) FROM core.event_folded
                  WHERE logical_source='smoke-ext' AND content_hash IN
                    (SELECT content_hash FROM core.event WHERE external_id LIKE 'fold-%');")
echo "   → 畳んだ形 $folded"
[ "$folded" = "1 2" ] || { echo "同じ本文の 2 行が 1 件に畳まれていない: $folded"; exit 1; }
# 対象ごとのソースは内容が違うので 2 グループのまま（畳み込みが効きすぎていない）
[ "$(psql -c "SELECT count(*) FROM core.event_folded WHERE logical_source='smoke-subj';")" = "2" ] \
  || { echo "内容の違う 2 行まで畳まれている"; exit 1; }
# 履歴は**親と束ねた形でのみ**読める（親が消えれば履歴も消える。Q21 / R49）
# 手順 31 で 2 回更新した（v1→v2 と v2→v3）。**古い到着の 1 回は積まない**（Q20）
[ "$(psql -c "SELECT count(*) FROM core.event_version WHERE logical_source='smoke-ext';")" = "2" ] \
  || { echo "履歴が 2 行でない（古い到着まで積んでいるか、この検査が空振りしている）"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event_version_live WHERE logical_source='smoke-ext';")" = "0" ] \
  || { echo "親を消しても履歴の版が読める（前の版の本文がそのまま出る）"; exit 1; }
echo "   → 畳んだ形が引け、履歴は親の削除に従う"


# ------------------------------------------------------------------ ST07（C-02）

# Scenario: 識別子を持たない記録が受け付けられる
echo "== 37. PC のウィンドウの記録が識別子なしで通る（ST07 / FR-23 / tasks 8.3）"
# **本文は収集側の crate に組ませる**（review/code.md R5）。手書きの本文を送ると、
# 収集側の組み立て（`IngestRequest::of`）が 1 度も本物の取り込み口を通らない。
# `external_id` は null・`source_updated_at` と `external_ref` は送らない、が組み立ての側にある。
cargo build -q -p ashiato-collector-windows --example sample_body
win_body=$(./target/debug/examples/sample_body ingest)
[ "$(printf '%s' "$win_body" | jq -r '.[0].external_id')" = "null" ] || { echo "external_id が null でない"; exit 1; }
code=$(post "$win_body")
echo "   → $code / accepted=$(jq -r '.[0].accepted' /tmp/smoke.body)"
[ "$code" = "200" ] || { echo "ウィンドウの記録が $code で断られた"; exit 1; }
[ "$(jq -r '.[0].accepted' /tmp/smoke.body)" = "true" ] || { echo "受け付けられていない"; exit 1; }
# **クエリもフラグメントも落ちない**（深掘り Q4。解析済みから引く側の担保）
got=$(psql -c "SELECT payload->>'url' FROM core.event WHERE logical_source='c02-window';")
[ "$got" = "https://example.com/a?q=1#f" ] || { echo "URL が切り詰められた: $got"; exit 1; }

# Scenario: 既定の感度で格納される
echo "== 38. ウィンドウの記録の感度は既定（1 = 外部 AI 可。深掘り Q3 / tasks 8b.1）"
s=$(psql -c "SELECT sensitivity FROM core.event WHERE logical_source='c02-window' LIMIT 1;")
echo "   → sensitivity=$s"
# **本人が推奨と違う側を選んだ唯一の決定。** 厳しい側に倒れていたら、
# 成功条件 2 の QS-7 / QS-10（いちばん時間を使ったアプリ・サイト）が day one で答えられない
[ "$s" = "1" ] || { echo "既定より厳しい感度で入っている（深掘り Q3 が壊れている）"; exit 1; }

# Scenario: 想定間隔ごとに生存信号が届く
echo "== 39. PC 側の生存信号が 1 件届く（FR-78 / tasks 7.1）"
# 収集側の `heartbeat::signal` が組んだ本文（取れない理由 = uiautomation を載せる。design D4）
wbeat=$(./target/debug/examples/sample_body heartbeat)
code=$(hbpost "$wbeat"); echo "   → $code / accepted=$(jq -r '.[0].accepted' /tmp/smoke.body)"
[ "$code" = "200" ] || { echo "PC 側の生存信号が $code で通らない"; exit 1; }
n=$(psql -c "SELECT count(*) FROM core.heartbeat WHERE logical_source='c02-window';")
[ "$n" = "1" ] || { echo "生存信号が $n 行"; exit 1; }
b=$(psql -c "SELECT blockers::text FROM core.heartbeat WHERE logical_source='c02-window';")
case "$b" in *uiautomation*) ;; *) echo "満たされていないものが残っていない: $b"; exit 1;; esac

echo "== 40. 基準時刻の口に date ヘッダがある（design D17 / review I8）"
# 収集側は `/healthz` の `date` で時計のずれを測る。**無くなると 1 件も測れなくなり、
# 扉 #5 の「破れたことを後から知る」が黙って消える**
curl -sfI "http://$BIND/healthz" | grep -i '^date:'  >/dev/null || { echo "/healthz に date ヘッダが無い"; exit 1; }
echo "   → 記録・感度・生存信号・基準時刻（ST07）まで通った"

# ------------------------------------------------------------------ ST05（時計のずれ）

# Scenario: 識別子を持たない測定記録が格納される
echo "== Scenario: 識別子を持たない測定記録が格納される"
echo "== 40a. 端末の測定記録（取れた / 取れなかった）と PC の新しい形の測定記録が格納される（ST05 / tasks 10.2）"
# 端末の測定は外部識別子を持たない（`c01-clock` は external_id_kind = none。design D1）。
# raw は payload と同じ JSON を直列化した文字列（契約）
clock_item() {   # $1=識別子 / $2=時刻 / $3=契機 / $4=available / $5=references / $6=unavailable
  local p
  p=$(jq -c -n --arg t "$3" --argjson a "$4" --arg dt "$2" --argjson r "$5" --argjson u "$6" \
    '{kind:"clock-skew",trigger:$t,available:$a,device_time:$dt,elapsed_ms:123456789,boot_count:42,references:$r,unavailable:$u}')
  jq -c -n --arg id "$1" --arg t "$2" --arg raw "$p" --argjson payload "$p" \
    '{id:$id,user_id:"00000000-0000-0000-0000-000000000000",logical_source:"c01-clock",external_id:null,
      device_id:"smoke-dev",origin:"collected",event_time:$t,tz_offset_min:540,tz_id:"Asia/Tokyo",
      schema_version:1,raw:$raw,payload:$payload}'
}
clock_items=$(
  { clock_item "c1000001-0000-4000-8000-000000000000" "2026-03-02T01:00:00.123Z" hourly true \
      '[{"source":"network","time":"2026-03-02T00:55:00.100Z","skew_ms":300023,"mono_before_ms":123456780,"mono_after_ms":123456781}]' \
      '[{"source":"gnss","reason":"not_available"}]'
    clock_item "c1000002-0000-4000-8000-000000000000" "2026-03-02T02:00:00.456Z" hourly false '[]' \
      '[{"source":"network","reason":"not_available"},{"source":"gnss","reason":"not_available"},{"source":"s01-date","reason":"no_response_since_last"}]'
  } | jq -s -c .)
code=$(post "$clock_items")
echo "   → $code / accepted=$(jq -c '[.[].accepted]' /tmp/smoke.body)"
[ "$code" = "200" ] || { echo "測定記録が $code で断られた: $(cat /tmp/smoke.body)"; exit 1; }
[ "$(jq -r '[.[] | select(.accepted)] | length' /tmp/smoke.body)" = "2" ] \
  || { echo "取れた記録と取れなかった記録の 2 件とも受理されていない: $(cat /tmp/smoke.body)"; exit 1; }
n=$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='c01-clock' AND external_id IS NULL;")
[ "$n" = "2" ] || { echo "識別子なしで格納された測定記録が $n 件（2 件のはず）"; exit 1; }
av=$(psql -c "SELECT string_agg(payload->>'available', ',' ORDER BY event_time) FROM core.event WHERE logical_source='c01-clock';")
[ "$av" = "true,false" ] || { echo "取れた / 取れなかったの区別が格納されていない: $av"; exit 1; }
# 同じ本文をもう 1 回送っても増えない（冪等）
code=$(post "$clock_items")
[ "$code" = "200" ] || { echo "測定記録の再送が $code"; exit 1; }
n=$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='c01-clock';")
[ "$n" = "2" ] || { echo "再送で測定記録が増えた: $n"; exit 1; }

echo "== 40b. PC の新しい形の測定記録（clock-skew）が格納される（ST05 / tasks 10.2）"
# 本文は収集側の crate に組ませる（手順 37 と同じ理由）
pc_clock=$(./target/debug/examples/sample_body clock)
code=$(post "$pc_clock")
[ "$code" = "200" ] || { echo "PC の測定記録が $code で断られた: $(cat /tmp/smoke.body)"; exit 1; }
[ "$(jq -r '.[0].accepted' /tmp/smoke.body)" = "true" ] || { echo "PC の測定記録が受け付けられていない: $(cat /tmp/smoke.body)"; exit 1; }
got=$(psql -c "SELECT payload->>'kind' || ',' || (payload->>'clock_trigger') || ',' || (payload->>'clock_available') || ',' || jsonb_array_length(payload->'clock_references') FROM core.event WHERE logical_source='c02-window' AND payload->>'kind'='clock-skew';")
[ "$got" = "clock-skew,hourly,true,2" ] || { echo "PC の測定記録の形が格納されていない: $got"; exit 1; }
echo "   → 端末の測定記録 2 件・PC の測定記録 1 件（ST05）まで通った"

# ------------------------------------------------------------------ ST16（滞在）

# Scenario: 位置を送るとその日の滞在が出る
echo "== 41. 位置を送るとその日の滞在が一覧に出る（ST16 / FR-76 / tasks 7.2）"
# **別の利用者で送る**（この縦串の上の段が数えている既定の利用者の記録を増やさない）。
# 20 分ぶん（21 件）同じ地点。作り直しの指示はしない —— 取り込みの後にサーバが作る（design D5）
STAY_USER="16161616-0000-4000-8000-000000000016"
stay_items=$(for i in $(seq 0 20); do
  printf '{"id":"%s","user_id":"%s","logical_source":"c01-location","external_id":null,
    "device_id":"smoke-dev","origin":"collected","event_time":"2026-08-20T%02d:%02d:00Z",
    "tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,
    "raw":"{\\"lat\\":35.6812,\\"lon\\":139.7671,\\"acc_m\\":12}",
    "payload":{"lat":35.6812,"lon":139.7671,"acc_m":12}}\n' \
    "$(printf '16000%03d-0000-4000-8000-000000000000' "$i")" "$STAY_USER" 0 "$i"
done | jq -s -c .)
code=$(post "$stay_items")
[ "$code" = "200" ] || { echo "位置の記録が $code で断られた"; exit 1; }
day=$(curl -sf "${READ[@]}" "http://$BIND/stays?date=2026-08-20&user_id=$STAY_USER")
echo "   → $(printf '%s' "$day" | jq -c '[.entries[] | .kind]')"
printf '%s' "$day" | jq -e '[.entries[] | select(.kind == "stay")] | length == 1' >/dev/null \
  || { echo "滞在が 1 件出ていない: $day"; exit 1; }
printf '%s' "$day" | jq -e '.criteria[0].radius_m == 100 and .criteria[0].min_minutes == 10' >/dev/null \
  || { echo "一覧に既定の基準が出ていない: $day"; exit 1; }
# 滞在は「派生させた」で、位置の記録（21 件）は変わっていない
[ "$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='s01-stay' AND origin='derived'
                AND user_id='$STAY_USER';")" = "1" ] || { echo "滞在の行が 1 行でない"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.event WHERE logical_source='c01-location'
                AND user_id='$STAY_USER';")" = "21" ] || { echo "位置の記録の件数が変わった"; exit 1; }
# 資格情報の無い求めは断られる（PERM-10）
code=$(curl -s -o /dev/null -w '%{http_code}' "http://$BIND/stays?date=2026-08-20")
[ "$code" = "401" ] || { echo "/stays が 401 のはずが $code"; exit 1; }

# ================================================================ ST04 の破棄の報告
#
# **端末が上限で捨てた 180 件を報告し、同じ報告をもう 1 回送っても、稼働状況のその日は 180 件のまま状態を変えない**（tasks 10.3）。
# 丸ごと覆わない破棄は状態を決めない（ST02 の判定順）ので、その日は記録ありのまま、件数と区間だけが載る。
# Scenario: 同じ報告を 2 回受けても日の件数は 1 回ぶん
echo "== 42. 破棄の報告を 2 回送っても、その日の破棄は 180 件で状態は変わらない（ST04 / tasks 10.3）"
droppost() { curl -s "${AUTH[@]}" -H 'content-type: application/json' -o /tmp/smoke.body \
               -w '%{http_code}' -X POST "http://$BIND/drops" -d "$1"; }
# その日に残った記録を 1 件（06:00 JST）。これが無いと「導入前」になり、破棄の件数を見る日にならない
keep='[{"id":"04040404-0000-4000-8000-000000000001","user_id":"00000000-0000-0000-0000-000000000000",
  "logical_source":"c01-location","external_id":null,"device_id":"c01-smoke","origin":"collected",
  "event_time":"2026-08-24T21:00:00Z","tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,
  "raw":"{\"seq\":\"st04-keep\"}","payload":{"seq":"st04-keep"}}]'
[ "$(post "$keep")" = "200" ] || { echo "その日の記録が入らない"; exit 1; }
# 10:00〜13:00 JST = 01:00〜04:00 UTC に 60 件ずつ。原文は端末と同じく欄を組んだ文字列
drop_fields='"id":"04040404-0000-4000-8000-00000000d001","user_id":"00000000-0000-0000-0000-000000000000",
  "logical_source":"c01-location","device_id":"c01-smoke","reason":"age","created_at":"2026-11-23T00:00:00Z",
  "range_start":"2026-08-25T01:00:00Z","range_end":"2026-08-25T04:00:00Z","count":180,
  "hourly":[{"hour":"2026-08-25T01:00:00Z","count":60},{"hour":"2026-08-25T02:00:00Z","count":60},
            {"hour":"2026-08-25T03:00:00Z","count":60}]'
drop_raw=$(printf '{%s}' "$drop_fields" | jq -c .)
drop=$(printf '{%s}' "$drop_fields" | jq -c --arg raw "$drop_raw" '. + {raw: $raw}')
code=$(droppost "$drop"); echo "   → $code / $(jq -c '[.[] | {accepted, duplicate}]' /tmp/smoke.body)"
[ "$code" = "200" ] || { echo "破棄の報告が 200 で通らない ($code)"; exit 1; }
[ "$(droppost "$drop")" = "200" ] || { echo "破棄の報告の再送が通らない"; exit 1; }
jq -e '.[0].duplicate == true and .[0].accepted == true' /tmp/smoke.body >/dev/null \
  || { echo "再送が重複と判定されていない: $(cat /tmp/smoke.body)"; exit 1; }
cov=$(curl -sf "${READ[@]}" "http://$BIND/coverage?from=2026-08-25&to=2026-08-25")
cell=$(printf '%s' "$cov" | jq -c '.[] | select(.logical_source=="c01-location") | .days[0]
                                   | {state, dropped_count, dropped_ranges}')
echo "   → c01-location 2026-08-25 = $cell"
printf '%s' "$cell" | jq -e '.dropped_count == 180 and .state == "recorded"
  and .dropped_ranges == [{"from":"10:00","to":"13:00","count":180}]' >/dev/null \
  || { echo "稼働状況の破棄が 180 件・記録ありになっていない: $cell"; exit 1; }
[ "$(psql -c "SELECT count(*) FROM core.drop_report WHERE logical_source='c01-location';")" = "1" ] \
  || { echo "破棄の報告が 1 行でない"; exit 1; }
# 資格情報の無い求めは断られる（PERM-10）
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://$BIND/drops" -H 'content-type: application/json' -d "$drop")
[ "$code" = "401" ] || { echo "/drops が 401 のはずが $code"; exit 1; }


# ------------------------------------------------------------------ ST19（個人属性）

# Scenario: 住所を 2 回変えると 3 つの主張が残る
echo "== 42. 住所を 2 回変えると 3 つの主張が残る（ST19 / FR-44 / tasks 5.1）"
# **別の利用者で送る**（上の段が数えている既定の利用者の記録を増やさない）
ATTR_USER="19191919-0000-4000-8000-000000000019"
# 読み出しの先頭で住所と職業が置かれる（design D7）。その識別子を引く
attrs=$(curl -sf "${READ[@]}" "http://$BIND/attributes?user_id=$ATTR_USER")
ADDRESS=$(printf '%s' "$attrs" | jq -r '.kinds[] | select(.name == "住所") | .id')
[ -n "$ADDRESS" ] && [ "$ADDRESS" != "null" ] \
  || { echo "最初の読み出しで「住所」が置かれていない: $attrs"; exit 1; }

# A → B → A と書く。**同じ値へ戻しても畳まれない**（原文に主張ごとの識別子と乱数が入る。深掘り C2）。
# 原文は画面（`web/src/attributes.ts`）と同じ形で組む
claim_item() {   # $1=識別子 / $2=値 / $3=いつから（年月）/ $4=乱数
  printf '{"id":"%s","user_id":"%s","logical_source":"s01-attribute","external_id":null,
    "device_id":null,"origin":"authored","event_time":"2026-09-15T0%s:00:00Z",
    "tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,
    "raw":"{\\"claim\\":\\"%s\\",\\"nonce\\":\\"%s\\",\\"kind\\":\\"%s\\",\\"value\\":\\"%s\\",\\"valid_from\\":{\\"precision\\":\\"month\\",\\"date\\":\\"%s\\"},\\"supersedes\\":null,\\"note\\":null}",
    "payload":{}}' "$1" "$ATTR_USER" "$5" "$1" "$4" "$ADDRESS" "$2" "$3"
}
attr_items=$(
  { claim_item "19000001-0000-4000-8000-000000000000" "東京都 目黒区" "2019-10" "Zm9vYmFyYmF6cXV4MTIzNDU2" 1
    claim_item "19000002-0000-4000-8000-000000000000" "東京都 世田谷区" "2023-03" "YmFyYmF6cXV4Zm9vNjU0MzIx" 2
    claim_item "19000003-0000-4000-8000-000000000000" "東京都 目黒区" "2026-04" "cXV4Zm9vYmFyYmF6OTg3NjU0" 3
  } | jq -s -c .)
code=$(post "$attr_items")
[ "$code" = "200" ] || { echo "主張が $code で断られた: $(cat /tmp/smoke.body)"; exit 1; }
[ "$(jq -r '[.[] | select(.accepted)] | length' /tmp/smoke.body)" = "3" ] \
  || { echo "3 件とも受理されていない: $(cat /tmp/smoke.body)"; exit 1; }

# **同じものをもう 1 回送る**（通信が切れて画面が送り直した場合）。**増えない**（冪等）
code=$(post "$attr_items")
[ "$code" = "200" ] || { echo "再送が $code で断られた"; exit 1; }
[ "$(jq -r '[.[] | select(.duplicate)] | length' /tmp/smoke.body)" = "3" ] \
  || { echo "再送が重複として返っていない: $(cat /tmp/smoke.body)"; exit 1; }

attrs=$(curl -sf "${READ[@]}" "http://$BIND/attributes?user_id=$ATTR_USER")
echo "   → $(printf '%s' "$attrs" | jq -c '[.kinds[] | {name, n: (.claims | length)}]')"
printf '%s' "$attrs" | jq -e --arg k "$ADDRESS" \
  '.kinds[] | select(.id == $k) | (.claims | length) == 3 and .current.value == "東京都 目黒区"' >/dev/null \
  || { echo "住所の主張が 3 件・いまの値が「東京都 目黒区」になっていない: $attrs"; exit 1; }
# **2 つの時刻を別々に返す**（FR-45）。「いつから」は精度のまま
printf '%s' "$attrs" | jq -e --arg k "$ADDRESS" \
  '.kinds[] | select(.id == $k) | .current | .asserted_at != .ingested_at
     and .valid_from.precision == "month" and .valid_from.date == "2026-04"' >/dev/null \
  || { echo "2 つの時刻か「いつから」の精度が失われている: $attrs"; exit 1; }
# **種類の口も縦串に通す**（review/code.md R21）。合言葉と、足して名前を変えて読み直すまで
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST -H 'content-type: application/json' \
       -d '{"name":"副業"}' "http://$BIND/attributes/kinds")
[ "$code" = "401" ] || { echo "/attributes/kinds が合言葉なしで $code"; exit 1; }
kid=$(curl -sf "${READ[@]}" -H 'content-type: application/json' -X POST \
      -d "{\"user_id\":\"$ATTR_USER\",\"name\":\"副業\"}" \
      "http://$BIND/attributes/kinds" | jq -r .id)
[ -n "$kid" ] && [ "$kid" != "null" ] || { echo "種類を足せない"; exit 1; }
code=$(curl -s -o /dev/null -w '%{http_code}' "${READ[@]}" -H 'content-type: application/json' -X POST \
       -d "{\"user_id\":\"$ATTR_USER\",\"name\":\"副収入\"}" \
       "http://$BIND/attributes/kinds/$kid/names")
[ "$code" = "204" ] || { echo "名前を変えられない（$code）"; exit 1; }
attrs=$(curl -sf "${READ[@]}" "http://$BIND/attributes?user_id=$ATTR_USER")
printf '%s' "$attrs" | jq -e --arg k "$kid" \
  '[.kinds[] | select(.id == $k) | .name] == ["副収入"]' >/dev/null \
  || { echo "名前を変えた種類が読み出しに出ていない: $attrs"; exit 1; }

# 資格情報の無い求めは断られる（PERM-10）
code=$(curl -s -o /dev/null -w '%{http_code}' "http://$BIND/attributes")
[ "$code" = "401" ] || { echo "/attributes が 401 のはずが $code"; exit 1; }

# ================================================================ ST21 の場所の登録
#
# Story の完了の判定「場所を登録して名前を変え、座標を修正しても、識別子が変わらない」（design D18）。
# 位置の記録 → 滞在 → 居た所（`/places/candidates`）→ その中心で登録 → 名前を変える → 座標を「間違いを直す」で変える。
# **別の利用者で送る**（上の段が数えている利用者の記録を増やさない）。
# 記録の本文は text で送る。乱数は 22 文字以上（design D3）
PLACE_USER="21212121-0000-4000-8000-000000000021"
place_post() { curl -s "${READ[@]}" -H 'content-type: application/json' -o /tmp/smoke.body \
                 -w '%{http_code}' -X POST "http://$BIND/places" -d "$1"; }
# 場所の記録 1 件を送る: place_rec <記録の識別子> <原文（JSON のテキスト）>
place_rec() {
  local item
  item=$(jq -nc --arg id "$1" --arg user "$PLACE_USER" --arg raw "$2" \
    '[{id:$id,user_id:$user,logical_source:"s01-place",external_id:null,device_id:null,origin:"authored",
       event_time:"2026-10-01T02:00:00Z",tz_offset_min:540,tz_id:"Asia/Tokyo",schema_version:1,raw:$raw,payload:{}}]')
  [ "$(post "$item")" = "200" ] && [ "$(jq -r '.[0].accepted' /tmp/smoke.body)" = "true" ] \
    || { echo "場所の記録 $1 が受理されなかった: $(cat /tmp/smoke.body)"; exit 1; }
}
place_raw() { # <記録> <器> <乱数> <項目ごとの欄 JSON>
  jq -nc --arg r "$1" --arg p "$2" --arg n "$3" --argjson x "$4" '{record:$r,place:$p,nonce:$n} + $x'
}

# Scenario: 名前と座標と広さを変えても識別子が変わらない
echo "== 43. 位置から滞在を作り、居た所の中心で場所を登録 → 名前・広さを変える → 座標を直す（ST21 / design D18）"
place_items=$(for i in $(seq 0 20); do
  printf '{"id":"%s","user_id":"%s","logical_source":"c01-location","external_id":null,
    "device_id":"smoke-dev","origin":"collected","event_time":"2026-08-20T%02d:%02d:00Z",
    "tz_offset_min":540,"tz_id":"Asia/Tokyo","schema_version":1,
    "raw":"{\\"lat\\":35.6812,\\"lon\\":139.7671,\\"acc_m\\":12}",
    "payload":{"lat":35.6812,"lon":139.7671,"acc_m":12}}\n' \
    "$(printf '21000%03d-0000-4000-8000-000000000000' "$i")" "$PLACE_USER" 0 "$i"
done | jq -s -c .)
[ "$(post "$place_items")" = "200" ] || { echo "位置の記録が断られた"; exit 1; }
cands=$(curl -sf "${READ[@]}" "http://$BIND/places/candidates?user_id=$PLACE_USER")
echo "   → $(printf '%s' "$cands" | jq -c '[.candidates[] | {lat, lon, n: .stays.count}]')"
printf '%s' "$cands" | jq -e '.candidates | length == 1 and (.[0].stays.count == 1)' >/dev/null \
  || { echo "居た所が 1 つ出ていない: $cands"; exit 1; }
CLAT=$(printf '%s' "$cands" | jq -r '.candidates[0].lat')
CLON=$(printf '%s' "$cands" | jq -r '.candidates[0].lon')

PLACE_ID="21210000-0000-4000-8000-000000000001"
[ "$(place_post "{\"id\":\"$PLACE_ID\",\"user_id\":\"$PLACE_USER\"}")" = "200" ] \
  || { echo "器が作れない: $(cat /tmp/smoke.body)"; exit 1; }
# 同じ識別子を別の利用者が取ろうとすると 400 place_id_taken
code=$(curl -s "${READ[@]}" -H 'content-type: application/json' -o /tmp/smoke.body -w '%{http_code}' \
       -X POST "http://$BIND/places" -d "{\"id\":\"$PLACE_ID\",\"user_id\":\"00000000-0000-0000-0000-000000000000\"}")
[ "$code" = "400" ] && [ "$(jq -r .error /tmp/smoke.body)" = "place_id_taken" ] \
  || { echo "他人の識別子が $code で断られていない: $(cat /tmp/smoke.body)"; exit 1; }
curl -s -o /dev/null -w '%{http_code}' -X POST -H 'content-type: application/json' \
  -d "{\"id\":\"$PLACE_ID\"}" "http://$BIND/places" | grep  401  >/dev/null || { echo "/places が合言葉なしで通った"; exit 1; }

COORD1="21210000-0000-4000-8000-0000000000c1"
place_rec "21210000-0000-4000-8000-0000000000a1" \
  "$(place_raw 21210000-0000-4000-8000-0000000000a1 $PLACE_ID Zm9vYmFyYmF6cXV4MTIzNDU2 '{"field":"name","name":"職場"}')"
place_rec "$COORD1" \
  "$(place_raw $COORD1 $PLACE_ID Zm9vYmFyYmF6cXV4MTIzNDU3 \
     "{\"field\":\"coord\",\"lat\":$CLAT,\"lon\":$CLON,\"change\":\"first\",\"valid_from\":null,\"supersedes\":null}")"
place_rec "21210000-0000-4000-8000-0000000000b1" \
  "$(place_raw 21210000-0000-4000-8000-0000000000b1 $PLACE_ID Zm9vYmFyYmF6cXV4MTIzNDYw '{"field":"radius","radius_m":100}')"
# 広さを変える（書いた日時が同じなので、D-01 に後で入った記録がいまの値）
place_rec "21210000-0000-4000-8000-0000000000b2" \
  "$(place_raw 21210000-0000-4000-8000-0000000000b2 $PLACE_ID Zm9vYmFyYmF6cXV4MTIzNDYx '{"field":"radius","radius_m":200}')"
# 名前を変える（前の名前は記録として残る）
place_rec "21210000-0000-4000-8000-0000000000a2" \
  "$(place_raw 21210000-0000-4000-8000-0000000000a2 $PLACE_ID Zm9vYmFyYmF6cXV4MTIzNDU4 '{"field":"name","name":"本社"}')"
# 座標を「間違いを直す」で変える（直す先は最初の座標の記録）
place_rec "21210000-0000-4000-8000-0000000000c2" \
  "$(place_raw 21210000-0000-4000-8000-0000000000c2 $PLACE_ID Zm9vYmFyYmF6cXV4MTIzNDU5 \
     "{\"field\":\"coord\",\"lat\":35.6815,\"lon\":$CLON,\"change\":\"fix\",\"valid_from\":null,\"supersedes\":\"$COORD1\"}")"

pl=$(curl -sf "${READ[@]}" "http://$BIND/places?user_id=$PLACE_USER")
echo "   → $(printf '%s' "$pl" | jq -c '[.places[] | {id, name, radius_m, change: .coord.change, prev: (.previous_names | length)}]')"
printf '%s' "$pl" | jq -e --arg id "$PLACE_ID" '
  (.places | length) == 1 and .places[0].id == $id and .places[0].name == "本社" and .places[0].radius_m == 200
  and .places[0].coord.change == "fix" and .places[0].coord.lat == 35.6815
  and (.places[0].previous_names | map(.name)) == ["職場"]
  and (.places[0].previous_coords | length) == 1 and .places[0].previous_coords[0].state == "fixed"
  and .places[0].stays.count == 1' >/dev/null \
  || { echo "名前・広さ・座標を変えたあとの場所が合わない: $pl"; exit 1; }
# 登録した場所が居た所から外れる（名前の無い居た所は残らない）
[ "$(curl -sf "${READ[@]}" "http://$BIND/places/candidates?user_id=$PLACE_USER" | jq '.candidates | length')" = "0" ] \
  || { echo "登録した場所がまだ居た所に出ている"; exit 1; }
echo "OK place id unchanged"

# ================================================================ 偽データの場所（ST21 / tasks 7.3）
# 同じサーバ（`BIND` / `API_TOKEN`）へ `tools/seed.sh normal` を当てる。
# smoke は起動と後始末を自分で持つので、待ち続ける `tools/stack.sh up` を検証に使わない（spec-review R10）。
echo "== 44. 偽データ（seed normal）を当てて、場所が 2 つ以上・名前の無い居た所が 1 つ以上"
tools/seed.sh normal
seed_places=$(curl -fsS "${READ[@]}" "http://$BIND/places")
seed_cands=$(curl -fsS "${READ[@]}" "http://$BIND/places/candidates")
[ "$(printf '%s' "$seed_places" | jq '.places | length')" -ge 2 ] || { echo "偽データの場所が 2 つ無い: $seed_places"; exit 1; }
[ "$(printf '%s' "$seed_cands" | jq '.candidates | length')" -ge 1 ] || { echo "名前の無い居た所が無い: $seed_cands"; exit 1; }
echo "OK seed places"

# ================================================================ Story ごとの節（tools/smoke.d/）
# **Story の節はこのファイルに書き足さない。** `tools/smoke.d/YYYYMMDDHHMM_st<NN>-<slug>.sh` を新しく置く
# （名前は作成時刻。名前の順に、この shell の中で `.` で読む。set -euo pipefail・変数と関数（post / psql / AUTH / BIND / SRV …）・起動中のサーバはそのまま使える）。
# このファイルの末尾を並走する Story が取り合い、どの 2 本を合わせても衝突していた（2026-10-15 実測）。
# feat/st* がこの見出しより前の最後の節の後ろに書き足すと tools/check-shared-appends.sh が落とす（途中の既存の節を直すのは通す）
for part in tools/smoke.d/*.sh; do
  [ -e "$part" ] || continue
  echo "== 縦串の節: $(basename "$part" .sh)"
  # shellcheck source=/dev/null
  . "$part"
done

echo "縦串 OK（実データ経路・稼働状況・ST03 の冪等と門・ST07 の PC 側・ST16 の滞在・ST04 の破棄の報告・ST19 の主張・ST21 の場所と、tools/smoke.d/ の節）"
