#!/usr/bin/env bash
# 本物の PostgreSQL 17 でバックアップの組を取り、手で戻す手順（docs/backup-restore.md）で組み直して比べる
# （ST30 / design D29（仮））。手元と Linux の CI に pg_basebackup は無いので、使い捨ての postgres:17 のコンテナを
# Scenario ごとに空いた番号で起こし、道具はコンテナの中のものを呼ぶ（tools/pg_backup-docker.sh）。
#
#   tools/backup-roundtrip.sh                 全部の Scenario
#   tools/backup-roundtrip.sh --only <名前>   1 つだけ
#   tools/backup-roundtrip.sh --list          Scenario の名前
#
# サーバは試験の組み立て（ASHIATO_RELEASE を付けない cargo build は cfg(ashiato_test_build) になる。
# crates/server/build.rs）。予定を待たずに取る口 `backup run` と、組を書く途中で止める差し込み
# ASHIATO_SERVER_TEST_BACKUP_PAUSE はこの組み立てにしか無い。
# 共有の DB（docker compose の db）には触らない。コンテナ・一時の置き場・サーバは終わりに消す。
# 要るもの: docker・cargo・curl・jq・python3・zip。
set -Eeuo pipefail
cd "$(dirname "$0")/.."
root="$PWD"

scenario_names=(
  '増分を順に組み直すと、取った時点の DB になる'
  '写しから DB を戻した後の最初の回は完全'
  'バックアップの間も記録と原本を受け取る'
  '組み直した DB が指す原本は、同じ組の原本の写しに揃っている'
  '組み直した原本と書庫の写しは、取った時点の中身と合う'
  '消えたファイルとして載った写しは戻らない'
  '依る組が欠けていると組み直さない'
  '組み直した後、写しの無い確認待ちの数が状態に出る'
  '選んだ置き場に戻った回は、その置き場の 1 つ前の組に対する増分を取る'
)
usage() { echo "使い方: $0 [--list | --only <Scenario の名前>]" >&2; exit 2; }

only=''
case "${1:-}" in
  '') [ $# -eq 0 ] || usage ;;
  --list) [ $# -eq 1 ] || usage; printf '%s\n' "${scenario_names[@]}"; exit 0 ;;
  --only)
    [ $# -ge 2 ] || usage
    # 名前は空白を含む。引用せずに渡しても（tasks.md の絞った検証の形）、続く引数を 1 つの名前に繋ぐ
    shift; only="$*"
    printf '%s\n' "${scenario_names[@]}" | grep -xF -- "$only"  >/dev/null || { echo "知らない Scenario: $only" >&2; usage; }
    ;;
  *) usage ;;
esac

image=postgres:17
user_id="00000000-0000-0000-0000-000000000000"
photo_fixture="$root/collector-android/app/src/test/resources/media/camera-gps.jpg"

work="$(mktemp -d "${TMPDIR:-/tmp}/backup-roundtrip.XXXXXX")"
containers=()
server_pid=''
backup_pid=''
S=''

stop_server() {
  [ -n "$server_pid" ] || return 0
  kill "$server_pid" 2>/dev/null || true
  wait "$server_pid" 2>/dev/null || true
  server_pid=''
}
remove_containers() {
  # -v: image が持つ無名の volume も一緒に消す
  [ ${#containers[@]} -eq 0 ] || docker rm -f -v "${containers[@]}" >/dev/null 2>&1 || true
  containers=()
}
cleanup() {
  [ -z "$backup_pid" ] || kill "$backup_pid" 2>/dev/null || true
  stop_server
  remove_containers
  rm -rf "$work"
}
trap cleanup EXIT
trap 'rc=$?; echo "NG: 予期しない失敗（行 $LINENO・rc=$rc）: $BASH_COMMAND" >&2' ERR
die() {
  local file
  echo "NG: $*" >&2
  for file in "$S/server.log" "$S/backup.log"; do
    [ -s "$file" ] || continue
    echo "== $(basename "$file") の末尾:" >&2
    tail -n 30 "$file" >&2
  done
  exit 1
}

# 合言葉は回ごとの乱数（台本に値を持たない）
random_secret() { od -An -N24 -tx1 /dev/urandom | tr -d ' \n'; }
POSTGRES_PASSWORD="$(random_secret)"; OWNER_PW="$(random_secret)"; APP_PW="$(random_secret)"; BACKUP_PW="$(random_secret)"
API_TOKEN="$(random_secret)"; WEB_PASSWORD="$(random_secret)"; WEB_SESSION_KEY="$(random_secret)"
export POSTGRES_PASSWORD
AUTH=(-H "authorization: Bearer $API_TOKEN")

free_port() { python3 -I -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])'; }

# ---------------------------------------------------------------- DB のコンテナ
DB='' DB_PORT=''
# run_db <名前の末尾> <docker run の追加の引数…>: 起こして、TCP で応えるまで待ち、DB と DB_PORT を替える
run_db() {
  DB="ashiato-roundtrip-$$-${#containers[@]}-$1"; shift
  containers+=("$DB")
  docker run -d --name "$DB" -v "$work:$work" -p 127.0.0.1::5432 "$@" "$image" >/dev/null || die "DB のコンテナを起こせない"
  # timing-ok: 120 回 × 0.5 秒で、混雑時に長くなる側へだけ外れる起動待ち。TCP で問う（初期化中の仮のサーバは TCP を開けない）
  local i
  for i in $(seq 1 120); do
    docker exec "$DB" pg_isready -q -h 127.0.0.1 -U ashiato -d ashiato && break
    [ "$i" -lt 120 ] || { docker logs --tail 30 "$DB" >&2; die "DB が応えない"; }
    sleep 0.5
  done
  DB_PORT="$(docker port "$DB" 5432/tcp | awk -v n=1 'NR<=n')"; DB_PORT="${DB_PORT##*:}"
  export ASHIATO_PG_CONTAINER="$DB"
}
psql_db() { docker exec -i "$DB" psql -X -qtA -v ON_ERROR_STOP=1 -U ashiato -d ashiato "$@"; }
db_url() { echo "postgres://$1:${2}@127.0.0.1:$DB_PORT/ashiato"; }

# まっさらの DB を起こし、役割・変更の要約・写しの役割・表を用意する
new_source_db() {
  run_db source -e POSTGRES_USER=ashiato -e POSTGRES_PASSWORD -e POSTGRES_DB=ashiato
  ADMIN_PW="$POSTGRES_PASSWORD" OWNER_PW="$OWNER_PW" APP_PW="$APP_PW" \
    docker exec -i -e ADMIN_PW -e OWNER_PW -e APP_PW "$DB" \
    psql -X -q -v ON_ERROR_STOP=1 -v admin=ashiato -v dbname=ashiato -U ashiato -d ashiato \
    < tools/db-roles.sql >/dev/null
  # 変更の要約は DB の置き場の設定に書く（組み直した DB にも付いてくる）
  psql_db -c 'ALTER SYSTEM SET summarize_wal = on' -c 'SELECT pg_reload_conf()' >/dev/null
  printf '%s\n' '\getenv pw BACKUP_PW' "CREATE ROLE ashiato_backup LOGIN REPLICATION PASSWORD :'pw';" |
    BACKUP_PW="$BACKUP_PW" docker exec -i -e BACKUP_PW "$DB" psql -X -q -v ON_ERROR_STOP=1 -U ashiato -d ashiato
  DATABASE_OWNER_URL="$(db_url ashiato_owner "$OWNER_PW")" MIGRATE_BACKUP=off "$SERVER" migrate \
    > "$S/migrate.log" 2>&1 || { tail -n 30 "$S/migrate.log" >&2; die "移行が落ちた"; }
  psql_db -c "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
              VALUES ('roundtrip','組み直しの確かめ用',21600,'none')"
  # 書庫の見回りを 1 秒ごとにする（確認待ちを待たない）
  psql_db -c "UPDATE core.source SET fetch_interval_sec = 1 WHERE logical_source = 's01-archive-inbox'"
}

# 組み直した DB の置き場（combine の出力）で DB を起こす
start_restored_db() {
  run_db restored --user "$(id -u):$(id -g)" -e "PGDATA=$1"
}

# 表ごとの行の指紋: 「表の名前 行の数 主キーの順に並べた行の SHA-256」
fingerprint() {
  psql_db -F ' ' <<'SQL'
SELECT format(
         'SELECT %L, count(*), encode(sha256(convert_to(coalesce(string_agg(t::text, E''\n'' ORDER BY %s), ''''), ''UTF8'')), ''hex'') FROM core.%I t',
         c.relname,
         coalesce((SELECT string_agg(format('t.%I', a.attname), ', ' ORDER BY k.ord)
                     FROM pg_index i
                    CROSS JOIN unnest(i.indkey::smallint[]) WITH ORDINALITY AS k (attnum, ord)
                     JOIN pg_attribute a ON a.attrelid = i.indrelid AND a.attnum = k.attnum
                    WHERE i.indrelid = c.oid AND i.indisprimary), 't::text'),
         c.relname)
  FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
 WHERE n.nspname = 'core' AND c.relkind IN ('r', 'p') AND NOT c.relispartition
 ORDER BY c.relname
\gexec
SQL
}
event_count() { psql_db -c "SELECT count(*) FROM core.event WHERE logical_source = 'roundtrip'"; }

# ---------------------------------------------------------------- サーバ
BIND=''
# サーバと `backup run` が読む設定で走らせる。置き場は呼ぶ時点の S・STATE・SETS。
# ( ) の中で呼ぶ: exec するので、裏で起こしたときの $! がサーバそのもの（間のシェルを殺してサーバが残らない）
server_env() {
  exec env -u POSTGRES_PASSWORD -u ASHIATO_SERVICE_MODE \
    DATABASE_URL="$(db_url ashiato_app "$APP_PW")" API_TOKEN="$API_TOKEN" \
    WEB_PASSWORD="$WEB_PASSWORD" WEB_SESSION_KEY="$WEB_SESSION_KEY" BIND="$BIND" \
    ASHIATO_BACKUP=off ASHIATO_BACKUP_DIR="$SETS" ASHIATO_STATE_DIR="$STATE" \
    ASHIATO_BACKUP_ROLE_PASSWORD="$BACKUP_PW" \
    PG_BASEBACKUP="$work/bin/pg_basebackup" PG_VERIFYBACKUP="$work/bin/pg_verifybackup" \
    ASHIATO_MEDIA_DIR="$S/media" ASHIATO_ARCHIVE_COPY_DIR="$S/copies" \
    ASHIATO_ARCHIVE_USER_ID="$user_id" ASHIATO_INBOX_DIR="$S/inbox" ASHIATO_DOWNLOADS_DIR="$S/downloads" \
    ASHIATO_EXPORT_DIR="$S/export" \
    "$@"
}
start_server() {
  local i
  BIND="127.0.0.1:$(free_port)"
  (server_env "$SERVER") >> "$S/server.log" 2>&1 &
  server_pid=$!
  # timing-ok: 120 回 × 0.5 秒で、混雑時に長くなる側へだけ外れる起動待ち
  for i in $(seq 1 120); do
    curl -sf "http://$BIND/healthz" >/dev/null 2>&1 && return 0
    kill -0 "$server_pid" 2>/dev/null || die "サーバが起動の途中で終わった"
    sleep 0.5
  done
  die "サーバが起動しない"
}

# ---------------------------------------------------------------- 記録と原本を送る
record_json() { # source external_id payload
  jq -nc --arg id "$(cat /proc/sys/kernel/random/uuid)" --arg user "$user_id" --arg source "$1" \
    --arg external "$2" --arg raw "$3" \
    '[{id: $id, user_id: $user, logical_source: $source,
       external_id: (if $external == "" then null else $external end),
       device_id: "roundtrip", origin: "collected", event_time: "2026-09-08T02:00:00Z",
       tz_offset_min: 540, tz_id: "Asia/Tokyo", schema_version: 1, raw: $raw, payload: ($raw | fromjson)}]'
}
ingest() { # 1 件の記録。受理されなければ止まる
  local code
  code="$(curl -s "${AUTH[@]}" -H 'content-type: application/json' -o "$S/response" -w '%{http_code}' \
    -X POST "http://$BIND/ingest" -d "$1")" || die "記録を送れない"
  [ "$code" = 200 ] && [ "$(jq -r '.[0].accepted' "$S/response")" = true ] ||
    die "記録が受理されない（$code）: $(cat "$S/response")"
}
send_records() { # 件数
  local i
  for i in $(seq 1 "$1"); do
    ingest "$(record_json roundtrip '' "{\"n\":\"$(random_secret)\"}")"
  done
}
# 写真の記録を送り、原本を PUT する。SENT_SHA に中身の SHA-256 を置く
SENT_SHA=''
send_original() {
  local file code name
  file="$work/original.jpg"
  { cat "$photo_fixture"; random_secret; } > "$file"
  SENT_SHA="$(sha256sum "$file" | cut -d' ' -f1)"
  name="${SENT_SHA:0:12}.jpg"
  ingest "$(record_json c01-photo "$SENT_SHA" \
    "{\"kind\":\"media\",\"sha256\":\"$SENT_SHA\",\"media_id\":7,\"volume\":\"external_primary\",\"display_name\":\"$name\",\"relative_path\":\"DCIM/Camera/\",\"time_basis\":\"taken\",\"tz_basis\":\"exif\"}")"
  code="$(curl -s "${AUTH[@]}" -o "$S/response" -w '%{http_code}' -X PUT --data-binary "@$file" \
    -H 'content-type: application/octet-stream' "http://$BIND/media/originals/$SENT_SHA?user_id=$user_id")" ||
    die "原本を送れない"
  [ "$code" = 201 ] || die "原本が受け取られない（$code）: $(cat "$S/response")"
}
# 形の分からない書庫を専用のフォルダに置き、確認待ち（と、その写し）が指定の数になるまで待つ
make_pending() { # 数
  local fixture="$work/takeout-fixture" i got=0
  rm -rf "$fixture"
  for i in $(seq 1 "$1"); do
    mkdir -p "$fixture/Takeout/YouTube $i"
    printf '%s' "[{\"time\":\"2026-09-1${i}T03:00:00Z\",\"title\":\"roundtrip $i を視聴しました\",\"titleUrl\":\"https://www.youtube.com/watch?v=roundtrip$i\",\"products\":[\"YouTube\"]}]" \
      > "$fixture/Takeout/YouTube $i/watch-history.json"
  done
  (cd "$fixture" && zip -q -r "$S/inbox/takeout-roundtrip.zip" Takeout)
  # timing-ok: 120 回 × 0.5 秒で、混雑時に長くなる側へだけ外れる取り込み待ち
  for i in $(seq 1 120); do
    got="$(psql_db -c "SELECT count(*) FROM core.archive_pending_shape")"
    [ "$got" = "$1" ] && break
    sleep 0.5
  done
  [ "$got" = "$1" ] || die "確認待ちが $1 件にならない: $got"
  [ "$(find "$S/copies" -type f | wc -l)" = "$1" ] || die "書庫の写しが $1 件でない"
}

# ---------------------------------------------------------------- 取る・組み直す
TAKEN=''
# backup run [--full]。取れた組の名前を TAKEN に置く
take() {
  (server_env "$SERVER" backup run "$@") > "$S/backup.log" 2>&1 || die "組が取れない（backup run $*）"
  read_taken
}
read_taken() {
  TAKEN="$(tail -n 1 "$S/backup.log")"
  [[ "$TAKEN" =~ ^[0-9]{8}T[0-9]{6}Z-(full|incr)$ ]] || die "取れた組の名前が出ない: $TAKEN"
}
expect_kind() { # full|incr
  [[ "$TAKEN" == *"-$1" ]] || die "組の種類が $1 でない: $TAKEN"
}
# 裏で取り始め、DB を写し終えて原本の段の手前で止まるまで待つ
PAUSE=''
take_paused() {
  local i
  PAUSE="$S/pause"
  rm -f "$PAUSE"
  (server_env ASHIATO_SERVER_TEST_BACKUP_PAUSE="$PAUSE" "$SERVER" backup run "$@") > "$S/backup.log" 2>&1 &
  backup_pid=$!
  # timing-ok: 600 回 × 0.2 秒で、混雑時に長くなる側へだけ外れる待ち
  for i in $(seq 1 600); do
    [ -e "$PAUSE" ] && return 0
    kill -0 "$backup_pid" 2>/dev/null || die "組を書く途中で止まらずに終わった"
    sleep 0.2
  done
  die "組を書く途中で止まらない"
}
resume_backup() {
  kill -0 "$backup_pid" 2>/dev/null || die "止めていた回が先に終わった"
  rm -f "$PAUSE"
  wait "$backup_pid" || die "止めた後に組が取れない"
  backup_pid=''
  read_taken
}

# 手で戻す手順の 1 と 4: 依る組を当てる順に出し、pg_combinebackup で DB の置き場を組み直す
combine() { # 組の名前 出力
  local chain name dirs=()
  chain="$(tools/backup-restore-files.sh --chain "$SETS/$1")" || return 1
  while read -r name; do dirs+=("$SETS/$name/db"); done <<<"$chain"
  "$work/bin/pg_combinebackup" "${dirs[@]}" -o "$2"
}
# 手順の 5: 原本と書庫の写しを組み直し、戻した印を置く
restore_files() { # 組の名前 原本の出力 書庫の写しの出力
  tools/backup-restore-files.sh "${dev_flag[@]}" "$SETS/$1" "$2" "$3" "$STATE" >/dev/null
}
restored_db() { # 組の名前: 組み直した DB を確かめて起こす
  local out="$S/restored-db-$1"
  combine "$1" "$out" || die "DB を組み直せない: $1"
  "$work/bin/pg_verifybackup" "$out" >/dev/null || die "組み直した DB の確かめが通らない: $1"
  start_restored_db "$out"
}
# 置き場の下のファイルの「SHA-256  相対の場所」（書いている途中の .incoming は除く）
listing() {
  (cd "$1" && find . -type f -not -path './.incoming/*' -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum)
}

# Scenario ごとの置き場・DB・サーバ
begin() {
  S="$(mktemp -d "$work/s.XXXXXX")"
  STATE="$S/state" SETS="$S/sets"
  mkdir -p "$S/media" "$S/copies" "$S/inbox" "$S/downloads" "$STATE"
  BIND="127.0.0.1:0"
  new_source_db
  start_server
}
finish() {
  stop_server
  remove_containers
  rm -rf "$S"
  S=''
}

# 完全 → 記録を足して増分 → 足して増分。書き手（サーバ）を止めて取り、取った時点の指紋を残す
CHAIN=()
FINGERPRINTS=()
take_chain() {
  local flag
  CHAIN=() FINGERPRINTS=()
  for flag in --full '' ''; do
    [ -n "$server_pid" ] || start_server
    send_records 3
    send_original
    stop_server
    FINGERPRINTS+=("$(fingerprint)")
    take ${flag:+"$flag"}
    CHAIN+=("$TAKEN")
  done
  [[ "${CHAIN[0]}" == *-full && "${CHAIN[1]}" == *-incr && "${CHAIN[2]}" == *-incr ]] ||
    die "完全と 2 つの増分にならない: ${CHAIN[*]}"
  [ "${FINGERPRINTS[0]}" != "${FINGERPRINTS[1]}" ] && [ "${FINGERPRINTS[1]}" != "${FINGERPRINTS[2]}" ] ||
    die "回の間で DB の指紋が変わらない（確かめにならない）"
}
same_fingerprint() { # 期待
  local got
  got="$(fingerprint)"
  [ "$got" = "$1" ] || {
    diff <(printf '%s\n' "$1") <(printf '%s\n' "$got") >&2 || true
    die "組み直した DB の表ごとの行の指紋が、取った時点と違う"
  }
}

# ---------------------------------------------------------------- Scenario
scenario_chain_database() {
  echo "== Scenario: 増分を順に組み直すと、取った時点の DB になる"
  take_chain
  # 取った後に書いた分は、組み直した DB に入らない
  start_server; send_records 2; stop_server
  restored_db "${CHAIN[2]}"
  same_fingerprint "${FINGERPRINTS[2]}"
  [ "$(event_count)" = 9 ] || die "組み直した DB の記録が 9 件でない: $(event_count)"
}

scenario_full_after_restore() {
  echo "== Scenario: 写しから DB を戻した後の最初の回は完全"
  local end now i expected
  take_chain
  end="$(jq -r '.["WAL-Ranges"][-1]["End-LSN"]' "$SETS/${CHAIN[2]}/db/backup_manifest")"
  # 手で戻す手順で 1 つ目の組に入れ替える（原本と書庫の写しも。戻した印はここで置かれる）
  restored_db "${CHAIN[0]}"
  mv "$S/media" "$S/media.before-restore"; mv "$S/copies" "$S/copies.before-restore"
  restore_files "${CHAIN[0]}" "$S/media" "$S/copies"
  start_server
  send_records 2
  # 3 つ目の組の終わりの位置を越えるまで書く（位置の比べでは、戻したことが分からない形にする）
  now=f
  for i in $(seq 1 200); do
    now="$(psql_db -c "SELECT pg_current_wal_lsn() > '$end'::pg_lsn")"
    [ "$now" = t ] && break
    psql_db -c "SELECT pg_logical_emit_message(false, 'roundtrip', repeat('x', 4000000))" >/dev/null
  done
  [ "$now" = t ] || die "3 つ目の組の終わりの位置を越えない: $end"
  stop_server
  expected="$(fingerprint)"
  take
  expect_kind full
  restored_db "$TAKEN"
  same_fingerprint "$expected"
}

scenario_receive_during_backup() {
  echo "== Scenario: バックアップの間も記録と原本を受け取る"
  local during
  send_records 1; send_original
  take_paused --full
  send_records 1
  send_original
  during="$SENT_SHA"
  [ "$(event_count)" = 2 ] || die "取っている間の記録が入っていない"
  [ "$(psql_db -c "SELECT count(*) FROM core.media_original WHERE sha256 = '$during'")" = 1 ] ||
    die "取っている間の原本の受け取りが残っていない"
  resume_backup
  expect_kind full
  [ -s "$SETS/$TAKEN/manifest.json" ] || die "組の目録が無い"
}

scenario_references_are_present() {
  echo "== Scenario: 組み直した DB が指す原本は、同じ組の原本の写しに揃っている"
  local before after referenced sha
  send_original; before="$SENT_SHA"
  # DB を写した後・原本を写す前に、原本が 1 つ置かれる
  take_paused --full
  send_original; after="$SENT_SHA"
  resume_backup
  stop_server
  restored_db "$TAKEN"
  restore_files "$TAKEN" "$S/restored-media" "$S/restored-copies"
  listing "$S/restored-media" | cut -d' ' -f1 > "$S/restored-shas"
  referenced="$(psql_db -c 'SELECT sha256 FROM core.media_original ORDER BY 1')"
  [ "$referenced" = "$before" ] || die "組み直した DB の原本の参照が、DB を写す前の 1 つでない: $referenced"
  for sha in $referenced; do
    grep -qxF "$sha" "$S/restored-shas" || die "組み直した DB が指す原本が、組み直した置き場に無い"
  done
  grep -qxF "$after" "$S/restored-shas" || die "DB の後に置かれた原本が組に無い（原本を写す前に置けていない）"
}

scenario_files_match() {
  echo "== Scenario: 組み直した原本と書庫の写しは、取った時点の中身と合う"
  local media copies gone
  send_original; make_pending 2
  stop_server; take --full
  start_server; send_original
  stop_server
  gone="$(find "$S/copies" -type f | LC_ALL=C sort | awk -v n=1 'NR<=n')"
  rm "$gone"
  take; expect_kind incr
  start_server; send_original
  stop_server
  printf 'added copy' > "$S/copies/added-copy"
  take; expect_kind incr
  media="$(listing "$S/media")"; copies="$(listing "$S/copies")"
  [ "$(printf '%s\n' "$media" | wc -l)" = 3 ] && [ "$(printf '%s\n' "$copies" | wc -l)" = 2 ] ||
    die "取った時点の原本が 3 件・書庫の写しが 2 件でない"
  # 取った後に置き場を変えても、組み直した中身には入らない
  printf 'after' > "$S/copies/after-backup"
  restore_files "$TAKEN" "$S/restored-media" "$S/restored-copies"
  [ "$(listing "$S/restored-media")" = "$media" ] || die "組み直した原本の一覧が、取った時点と違う"
  [ "$(listing "$S/restored-copies")" = "$copies" ] || die "組み直した書庫の写しの一覧が、取った時点と違う"
}

scenario_removed_stays_removed() {
  echo "== Scenario: 消えたファイルとして載った写しは戻らない"
  local gone relative
  make_pending 2
  stop_server; take --full
  gone="$(find "$S/copies" -type f | LC_ALL=C sort | awk -v n=1 'NR<=n')"
  relative="${gone#"$S/copies/"}"
  rm "$gone"
  take; expect_kind incr
  jq -e --arg path "$relative" '.archive_copy.removed == [$path]' "$SETS/$TAKEN/manifest.json" >/dev/null ||
    die "増分の目録の消えたファイルに、その写しが載っていない"
  restore_files "$TAKEN" "$S/restored-media" "$S/restored-copies"
  [ ! -e "$S/restored-copies/$relative" ] || die "消えたファイルとして載った写しが戻った"
  [ "$(listing "$S/restored-copies")" = "$(listing "$S/copies")" ] || die "残りの写しが戻っていない"
}

scenario_missing_parent() {
  echo "== Scenario: 依る組が欠けていると組み直さない"
  local out message
  take_chain
  mv "$SETS/${CHAIN[1]}" "$S/set-moved-away"
  out="$S/restored-db"
  # 手順の 1: 欠けた組の名前を示して止まる
  if message="$(combine "${CHAIN[2]}" "$out" 2>&1)"; then die "依る組が欠けているのに組み直した"; fi
  [[ "$message" == *"${CHAIN[1]}"* ]] || die "欠けた組が示されない: $message"
  [ ! -e "$out" ] || die "出力の置き場ができた"
  # 手順の 1 を飛ばして道具に直に渡しても、断って何も作らない
  if "$work/bin/pg_combinebackup" "$SETS/${CHAIN[0]}/db" "$SETS/${CHAIN[2]}/db" -o "$out" > "$S/combine.log" 2>&1; then
    die "pg_combinebackup が欠けた鎖を組み直した"
  fi
  [ ! -e "$out" ] || die "pg_combinebackup が出力の置き場に DB を残した"
}

scenario_missing_copy_in_status() {
  echo "== Scenario: 組み直した後、写しの無い確認待ちの数が状態に出る"
  local gone cookie status
  make_pending 2
  # DB を写した後・書庫の写しを写す前に、確認待ちの写しが 1 つ消える
  take_paused --full
  gone="$(find "$S/copies" -type f | LC_ALL=C sort | awk -v n=1 'NR<=n')"
  rm "$gone"
  resume_backup
  stop_server
  restored_db "$TAKEN"
  # 組み直した置き場を元の場所に据える（DB の目録は元の場所を指す）
  mv "$S/media" "$S/media.before-restore"; mv "$S/copies" "$S/copies.before-restore"
  restore_files "$TAKEN" "$S/media" "$S/copies"
  [ "$(find "$S/copies" -type f | wc -l)" = 1 ] || die "組み直した書庫の写しが 1 件でない"
  start_server
  cookie="$(WEB_PASSWORD="$WEB_PASSWORD" tools/web-login.sh "http://$BIND")" || die "画面にログインできない"
  status="$(curl -sf -H "$cookie" "http://$BIND/backup-status")" || die "状態の口が読めない"
  [ "$(jq -r '.missing_archive_copies' <<<"$status")" = 1 ] || die "写しの無い確認待ちの数が 1 でない: $status"
  [ "$(psql_db -c 'SELECT count(*) FROM core.archive_pending_shape')" = 2 ] || die "確認待ちが消えた"
}

scenario_back_to_chosen_place() {
  echo "== Scenario: 選んだ置き場に戻った回は、その置き場の 1 つ前の組に対する増分を取る"
  # ここで見るのは本物の PostgreSQL の側（premises P16）: 間に別の置き場へ完全を取っても、1 つ目の置き場の
  # 組の目録に対する増分が取れて、その 2 つから組み直せる。置き場ごとに状態の置き場も分ける
  # （1 つのサーバが 2 つの置き場を見分ける判定は、偽の道具の試験 st30_place_ が見る。design D35・D38）
  local first third expected
  send_records 3
  stop_server
  SETS="$S/place-1" STATE="$S/state-1"; mkdir -p "$STATE"
  take --full; first="$TAKEN"
  start_server; send_records 3; stop_server
  SETS="$S/place-2" STATE="$S/state-2"; mkdir -p "$STATE"
  take; expect_kind full
  start_server; send_records 3; stop_server
  SETS="$S/place-1" STATE="$S/state-1"
  expected="$(fingerprint)"
  take; third="$TAKEN"; expect_kind incr
  [ "$(jq -r '.depends_on' "$SETS/$third/manifest.json")" = "$first" ] || die "依る組が、同じ置き場の 1 つ前の組でない"
  restored_db "$third"
  same_fingerprint "$expected"
  [ "$(event_count)" = 9 ] || die "組み直した DB の記録が 9 件でない: $(event_count)"
}

scenario_functions=(
  scenario_chain_database
  scenario_full_after_restore
  scenario_receive_during_backup
  scenario_references_are_present
  scenario_files_match
  scenario_removed_stays_removed
  scenario_missing_parent
  scenario_missing_copy_in_status
  scenario_back_to_chosen_place
)

echo "== サーバを組む（試験の組み立て）"
env -u ASHIATO_RELEASE cargo build -q -p ashiato-server --bin ashiato-server
SERVER="${CARGO_TARGET_DIR:-$root/target}/debug/ashiato-server"
[ -x "$SERVER" ] || die "サーバの実行ファイルが無い: $SERVER"
dev_flag=()
[[ "$("$SERVER" --version)" != *-dev* ]] || dev_flag=(--dev)
mkdir -p "$work/bin"
for tool in pg_basebackup pg_combinebackup pg_verifybackup; do
  ln -s "$root/tools/pg_backup-docker.sh" "$work/bin/$tool"
done
docker image inspect "$image" >/dev/null 2>&1 || docker pull -q "$image" >/dev/null || die "$image を取れない"

ran=0
for index in "${!scenario_names[@]}"; do
  [ -z "$only" ] || [ "$only" = "${scenario_names[$index]}" ] || continue
  begin
  "${scenario_functions[$index]}"
  finish
  echo "   OK"
  ran=$((ran + 1))
done
[ "$ran" -gt 0 ] || die "Scenario が 1 つも走らない"
echo "OK: backup-roundtrip（$ran 本）"
