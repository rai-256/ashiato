#!/usr/bin/env bash
# 本番の写しを使い捨ての PostgreSQL 17 に戻し、量だけを統計する。
set -Eeuo pipefail

cd "$(dirname "$0")/../.."

image=postgres:17
script_path="$PWD/tools/runtime-tests/stats.sh"
work=''
container=''
volume=''
db_password=''
stderr_file=''
stdout_file=''

prefix=ashiato-runtime-stats-

# 消せたかを確かめる。残れば名前を出し、終了コードを 0 以外にする（review/code.md R15）
cleanup() {
  local rc=$? left=''
  if [ -n "$container" ]; then
    docker rm -f "$container" >/dev/null 2>&1 || true
    if docker ps -a --format '{{.Names}}' 2>/dev/null | grep -Fxq "$container"; then left="$left コンテナ $container"; fi
  fi
  if [ -n "$volume" ]; then
    docker volume rm "$volume" >/dev/null 2>&1 || true
    if docker volume ls --format '{{.Name}}' 2>/dev/null | grep -Fxq "$volume"; then left="$left volume $volume"; fi
  fi
  [ -z "$stderr_file" ] || rm -f "$stderr_file"
  [ -z "$stdout_file" ] || rm -f "$stdout_file"
  [ -z "$work" ] || rm -rf "$work"
  if [ -n "$left" ]; then
    echo "後始末: 消せなかった:$left（本番の写しが残っている。docker rm -f / docker volume rm で消す）" >&2
    [ "$rc" -ne 0 ] || rc=1
  fi
  exit "$rc"
}
trap cleanup EXIT
# 強制終了（KILL）は trap が走らない。次の実行の最初に、持ち主のプロセスが居ない残りを消して知らせる（review/code.md R15）
sweep_leftovers() {
  local name pid left=0
  while IFS= read -r name; do
    [ -n "$name" ] || continue
    pid=${name#"$prefix"}
    [[ "$pid" =~ ^[0-9]+$ ]] || continue
    [ "$pid" != "$$" ] || continue
    ! kill -0 "$pid" 2>/dev/null || continue
    echo "前の実行の残りを消す: $name" >&2
    docker rm -f "$name" >/dev/null 2>&1 || true
    docker volume rm "$name" >/dev/null 2>&1 || true
    if docker ps -a --format '{{.Names}}' | grep -Fxq "$name" \
      || docker volume ls --format '{{.Name}}' | grep -Fxq "$name"; then
      echo "前の実行の残りを消せない: $name" >&2; left=1
    fi
  done < <({ docker ps -a --format '{{.Names}}'; docker volume ls --format '{{.Name}}'; } 2>/dev/null \
    | grep "^$prefix" | sort -u)
  [ "$left" -eq 0 ] || exit 1
}

die_usage() {
  echo "使い方: $script_path <写しの置き場> | --self-test | --check-volumes <ファイル>" >&2
  exit 2
}

# psql の VERBOSITY=sqlstate は `ERROR:  42883`（標準入力なら `psql:<stdin>:N: ERROR:  42883`）の形で書く。
# 裸の 5 文字の行は古い形の保険（review/code.md R18）
sqlstate() {
  local file=$1
  { grep -oE '(ERROR|FATAL|PANIC): +[0-9A-Z]{5}( |$)' "$file" | sed -E 's/^[A-Z]+: +([0-9A-Z]{5}).*$/\1/' | head -n 1
    grep -E '^[0-9A-Z]{5}$' "$file"; } 2>/dev/null | head -n 1 || true
}

fail_stage() {
  local rc=$? # 呼び出し元の `|| fail_stage` が落ちた命令の終了コード。最初に取る
  local stage=$1 file=$2 state
  state="$(sqlstate "$file")"
  if [ -z "$state" ]; then
    # 戻しの道具は SQLSTATE を出さないことがあるので、その終了コードを出す（design D7）
    if [ "$stage" = "戻し" ]; then state="rc=$rc"; else state=XX000; fi
  fi
  echo "$stage: $state" >&2
  exit 1
}

wait_for_db() {
  local i
  for i in $(seq 1 120); do
    # TCP で待つ。postgres の image は初期化の一時サーバを unix socket だけで起こして止めるので、
    # socket で待つと一時サーバに「準備ができた」と答えられ、止まる間に問い合わせが落ちる（review/code.md R3）
    if docker exec "$container" pg_isready -q -h 127.0.0.1 -U postgres -d postgres; then
      return 0
    fi
    [ "$i" -lt 120 ] || return 1
    sleep 0.5
  done
}

run_psql() {
  local sql=$1
  : >"$stdout_file"
  : >"$stderr_file"
  docker exec -i "$container" psql -X -q -t -A -v VERBOSITY=sqlstate \
    -v ON_ERROR_STOP=1 -U postgres -d postgres \
    >"$stdout_file" 2>"$stderr_file" <<SQL
$sql
SQL
}

start_database() {
  # 合言葉は推測できない値にし、コンテナは網に載せない（docker exec と docker cp だけで使う。review/code.md R14）
  db_password="$(od -An -v -tx1 -N24 /dev/urandom | tr -d ' \n')"
  container="$prefix$$"
  volume="$prefix$$"
  docker volume create "$volume" >/dev/null
  docker run -d --network none --name "$container" -e POSTGRES_PASSWORD="$db_password" \
    -v "$volume:/var/lib/postgresql/data" "$image" >/dev/null
  wait_for_db || { : >"$stderr_file"; echo "DB が応えない" >&2; exit 1; }
}

restore_dump() {
  local copy=$1
  if [ -d "$copy/db" ]; then
    local input_root="$copy" chain name dirs=()
    if [ -f "$copy/manifest.json" ]; then
      chain="$(tools/backup-restore-files.sh --chain "$copy")" \
        || fail_stage "戻し" "$stderr_file"
      while read -r name; do
        dirs+=("/sets/$name/db")
      done <<<"$chain"
      input_root="$(dirname "$copy")"
    else
      dirs=(/sets/$(basename "$copy")/db)
      input_root="$(dirname "$copy")"
    fi
    # 写しも組み直した DB も、ホストのフォルダでなく docker の volume に置く。ホストのフォルダへ別の uid の
    # コンテナが書くと、作業箱（dind。uid の対応がずれる）の中で読めず消せない（2026-12-22 の verify-run 10.3）。
    # 写しは docker cp で入れる（読むのは docker の CLI。持ち主はコンテナの root になる）。
    docker rm -f "$container" >/dev/null 2>&1 || true
    docker volume rm "$volume" >/dev/null 2>&1 || true
    docker volume create "$volume" >/dev/null
    container="$prefix$$"
    docker run -d --network none --name "$container" -v "$volume:/var/lib/postgresql/data" \
      --entrypoint sleep "$image" infinity >/dev/null 2>"$stderr_file" || fail_stage "戻し" "$stderr_file"
    local dir
    for dir in "${dirs[@]}"; do
      name=${dir#/sets/}; name=${name%/db}
      docker exec "$container" mkdir -p "/sets/$name" 2>"$stderr_file" || fail_stage "戻し" "$stderr_file"
      docker cp "$input_root/$name/db" "$container:/sets/$name/db" >/dev/null 2>"$stderr_file" \
        || fail_stage "戻し" "$stderr_file"
    done
    docker exec "$container" pg_combinebackup "${dirs[@]}" -o /var/lib/postgresql/data \
      >"$stdout_file" 2>"$stderr_file" || fail_stage "戻し" "$stderr_file"
    docker exec "$container" sh -c 'chown -R postgres:postgres /var/lib/postgresql/data && chmod 700 /var/lib/postgresql/data' \
      >"$stdout_file" 2>"$stderr_file" || fail_stage "戻し" "$stderr_file"
    docker rm -f "$container" >/dev/null 2>&1 || true
    docker run -d --network none --name "$container" -v "$volume:/var/lib/postgresql/data" "$image" >/dev/null \
      2>"$stderr_file" || fail_stage "戻し" "$stderr_file"
    wait_for_db || fail_stage "戻し" "$stderr_file"
    return 0
  fi
  if [ -f "$copy" ] && head -c 5 "$copy" | grep -q '^PGDMP$'; then
    docker cp "$copy" "$container:/tmp/stats.dump" 2>"$stderr_file" || fail_stage "戻し" "$stderr_file"
    docker exec "$container" pg_restore --no-owner --no-acl --exit-on-error -U postgres -d postgres \
      /tmp/stats.dump >"$stdout_file" 2>"$stderr_file" || fail_stage "戻し" "$stderr_file"
  elif [ -f "$copy" ]; then
    docker exec -i "$container" psql -X -q -v VERBOSITY=sqlstate -v ON_ERROR_STOP=1 \
      -U postgres -d postgres <"$copy" >"$stdout_file" 2>"$stderr_file" || fail_stage "戻し" "$stderr_file"
  else
    local dump
    dump="$(find "$copy" -maxdepth 2 -type f \( -name '*.dump' -o -name '*.backup' -o -name '*.sql' \) -print -quit 2>/dev/null || true)"
    [ -n "$dump" ] || { echo "戻し: 42P01" >&2; exit 1; }
    restore_dump "$dump"
  fi
}

calculate() {
  local sql
  sql='
WITH source_rows AS (
  SELECT logical_source,
         count(*)::bigint AS event_rows,
         percentile_cont(0.50) WITHIN GROUP (ORDER BY octet_length(raw::text))::bigint AS body_p50_bytes,
         percentile_cont(0.95) WITHIN GROUP (ORDER BY octet_length(raw::text))::bigint AS body_p95_bytes,
         max(octet_length(raw::text))::bigint AS body_max_bytes
    FROM core.event
   GROUP BY logical_source
), daily AS (
  SELECT logical_source,
         (event_time AT TIME ZONE $$Asia/Tokyo$$)::date AS day,
         count(*)::bigint AS event_day_rows,
         sum(octet_length(raw::text))::bigint AS body_bytes
    FROM core.event
   GROUP BY logical_source, (event_time::timestamptz AT TIME ZONE $$Asia/Tokyo$$)::date
), by_source AS (
  SELECT s.logical_source, s.event_rows, s.body_p50_bytes, s.body_p95_bytes, s.body_max_bytes,
         coalesce(max(d.event_day_rows), 0)::bigint AS day_rows_max,
         coalesce(max(d.body_bytes), 0)::bigint AS day_bytes_max
    FROM source_rows s
    LEFT JOIN daily d USING (logical_source)
   GROUP BY s.logical_source, s.event_rows, s.body_p50_bytes, s.body_p95_bytes, s.body_max_bytes
)
SELECT jsonb_build_object(
  $$stats_date$$, current_date,
  $$sources$$, coalesce((SELECT jsonb_object_agg(logical_source, jsonb_build_object(
    $$rows$$, event_rows,
    $$body_p50_bytes$$, body_p50_bytes,
    $$body_p95_bytes$$, body_p95_bytes,
    $$body_max_bytes$$, body_max_bytes,
    $$day_rows_max$$, day_rows_max,
    $$day_bytes_max$$, day_bytes_max
  )) FROM by_source), jsonb_build_object())
)::text;'
  run_psql "$sql" || fail_stage "集計" "$stderr_file"
  tr -d '\r' <"$stdout_file" | sed '/^$/d' | tail -n 1
}

run_stats() {
  local copy=$1 json state_dir state_file
  [ -e "$copy" ] || { echo "戻し: 写しが無い" >&2; exit 2; }
  sweep_leftovers
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-stats.XXXXXX")"
  stderr_file="$work/stderr"
  stdout_file="$work/stdout"
  start_database
  restore_dump "$copy"
  json="$(calculate)"
  state_dir="${XDG_STATE_HOME:-$HOME/.local/state}/ashiato2/runtime-tests"
  mkdir -p "$state_dir"
  state_file="$state_dir/stats-$(python3 -c 'import json,sys; print(json.load(sys.stdin)["stats_date"])' <<<"$json").json"
  printf '%s\n' "$json" >"$state_file"
  printf '%s\n' "$json"
}

# 量の 6 つの名前と統計の日付（design D8・D19）。どれも 1 回ずつ要り、ほかの名前は置かない（review/code.md R10）
volume_keys='PC_BACKLOG_ROWS PC_BODY_P50_BYTES PC_BODY_P95_BYTES PC_BODY_MAX_BYTES PC_DAY_BYTES PHONE_UNSENT_ROWS STATS_DATE'

check_volumes() {
  local file=$1 line key value seen=' ' want
  [ -f "$file" ] || { echo "volumes.env が無い: $file" >&2; exit 1; }
  while IFS= read -r line || [ -n "$line" ]; do
    key=${line%%=*}
    if [[ " $volume_keys " != *" $key "* ]]; then echo "volumes.env に知らない名前: $key" >&2; exit 1; fi
    if [[ "$seen" == *" $key "* ]]; then echo "volumes.env に同じ名前が 2 回: $key" >&2; exit 1; fi
    seen="$seen$key "
    [ -n "$line" ] || { echo "volumes.env の空行" >&2; exit 1; }
    if [[ "$line" == STATS_DATE=* ]]; then
      value=${line#STATS_DATE=}
      [[ "$value" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]] || { echo "STATS_DATE が不正" >&2; exit 1; }
    elif [[ "$line" =~ ^([A-Z][A-Z0-9_]*)=(0|[1-9][0-9]?0*)$ ]]; then
      key=${BASH_REMATCH[1]}
      value=${BASH_REMATCH[2]}
      : "$key" "$value"
    else
      echo "volumes.env の行が不正" >&2
      exit 1
    fi
  done <"$file"
  for want in $volume_keys; do
    [[ "$seen" == *" $want "* ]] || { echo "volumes.env に $want が無い" >&2; exit 1; }
  done
}

assert_numbers_only() {
  python3 - "$1" <<'PY'
import json, re, sys
data = json.load(open(sys.argv[1], encoding="utf-8"))
assert set(data) == {"stats_date", "sources"}
assert re.fullmatch(r"\d{4}-\d{2}-\d{2}", data["stats_date"])
assert data["sources"]
for fields in data["sources"].values():
    assert all(isinstance(value, int) and not isinstance(value, bool) for value in fields.values())
PY
}

self_test() {
  local self_work dump acl_dump damaged broken chain_root full_dir incr_dir out err secret valid_vol invalid_vol
  self_work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-stats-self.XXXXXX")"
  work="$self_work"
  stderr_file="$work/self-stderr"
  stdout_file="$work/self-stdout"
  start_database
  [ "$(docker inspect -f '{{.HostConfig.NetworkMode}}' "$container")" = none ] \
    || { echo "自己試験: 使い捨ての DB が網に載っている" >&2; exit 1; }
  run_psql "CREATE SCHEMA core;
CREATE TABLE core.event (logical_source text NOT NULL, event_time timestamptz NOT NULL, raw jsonb NOT NULL);
INSERT INTO core.event VALUES
 ('source-a', '2026-12-17T00:00:00Z', '{\"body\":\"record-secret\",\"lat\":35.6812,\"lon\":139.7671}'),
 ('source-a', '2026-12-17T12:00:00Z', '{\"body\":\"second-secret\",\"lat\":35.6813,\"lon\":139.7672}'),
 ('source-b', '2026-12-18T00:00:00Z', '{\"body\":\"third-secret\",\"lat\":35.6814,\"lon\":139.7673}');" \
    || fail_stage "偽データ" "$stderr_file"
  dump="$work/fake.sql"
  docker exec "$container" pg_dump -Fp -U postgres -d postgres >"$dump" 2>"$stderr_file" || fail_stage "偽データ" "$stderr_file"
  chain_root="$work/sets"
  full_dir="$chain_root/20261217T000000Z-full"
  incr_dir="$chain_root/20261217T120000Z-incr"
  mkdir -p "$full_dir" "$incr_dir"
  docker exec -i "$container" psql -X -q -v ON_ERROR_STOP=1 -U postgres -d postgres \
    -c "ALTER SYSTEM SET summarize_wal = on" -c "SELECT pg_reload_conf()" \
    >/dev/null 2>"$stderr_file" || fail_stage "偽データ" "$stderr_file"
  docker exec "$container" pg_basebackup -U postgres -D /tmp/stats-full -Fp -X stream >/dev/null 2>"$stderr_file" \
    || fail_stage "偽データ" "$stderr_file"
  docker cp "$container:/tmp/stats-full/." "$full_dir/db" >/dev/null 2>"$stderr_file" \
    || fail_stage "偽データ" "$stderr_file"
  docker exec -i "$container" psql -X -q -v ON_ERROR_STOP=1 -U postgres -d postgres \
    -c "INSERT INTO core.event VALUES ('source-a', '2026-12-18T00:00:00Z', '{\"body\":\"fourth-secret\"}');" \
    >/dev/null 2>"$stderr_file" || fail_stage "偽データ" "$stderr_file"
  docker exec "$container" pg_basebackup -U postgres -D /tmp/stats-incr -Fp -X stream \
    --incremental=/tmp/stats-full/backup_manifest >/dev/null 2>"$stderr_file" \
    || fail_stage "偽データ" "$stderr_file"
  docker cp "$container:/tmp/stats-incr/." "$incr_dir/db" >/dev/null 2>"$stderr_file" \
    || fail_stage "偽データ" "$stderr_file"
  python3 - "$incr_dir/manifest.json" "$full_dir" "$incr_dir" <<'PY'
import json, pathlib, sys
full, incr = pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])
for folder, parent in ((full, None), (incr, full.name)):
    manifest = {"depends_on": parent, "media": {"files": [], "added": [], "removed": []},
                "archive_copy": {"files": [], "added": [], "removed": []}}
    (folder / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
PY
  # 戻す側に無いロールへの GRANT を含むカスタム形式の写し。平文の SQL と基底の写しを取った後に作る。
  run_psql "CREATE ROLE ch46_absent_reader; GRANT SELECT ON core.event TO ch46_absent_reader;" \
    || fail_stage "偽データ" "$stderr_file"
  acl_dump="$work/fake-acl.dump"
  docker exec "$container" pg_dump -Fc -U postgres -d postgres >"$acl_dump" 2>"$stderr_file" \
    || fail_stage "偽データ" "$stderr_file"
  docker exec -i "$container" pg_restore -f - <"$acl_dump" 2>"$stderr_file" \
    | grep 'TO ch46_absent_reader' >/dev/null || { echo "自己試験: 写しに権限の設定が無い" >&2; exit 1; }
  docker rm -f "$container" >/dev/null
  docker volume rm "$volume" >/dev/null
  container=''; volume=''

  secret='record-secret|second-secret|third-secret|35\.6812|139\.7671|2026-12-17T00:00:00Z'
  out="$work/good.out"; err="$work/good.err"
  (HOME="$self_work/home" XDG_STATE_HOME='' "$script_path" "$dump" >"$out" 2>"$err") || { cat "$err" >&2; exit 1; }
  grep -q '"stats_date"' "$out" || { echo "自己試験: 日付が無い" >&2; exit 1; }
  ! grep -Eq "$secret" "$out" "$err" "$self_work/home/.local/state/ashiato2/runtime-tests/stats-"*.json \
    || { echo "自己試験: 偽の値が漏れた" >&2; exit 1; }
  assert_numbers_only "$self_work/home/.local/state/ashiato2/runtime-tests/"*.json

  out="$work/acl.out"; err="$work/acl.err"
  (HOME="$self_work/home-acl" XDG_STATE_HOME='' "$script_path" "$acl_dump" >"$out" 2>"$err") \
    || { cat "$err" >&2; exit 1; }
  ! grep -Eq "$secret" "$out" "$err" || { echo "自己試験: 偽の値が漏れた" >&2; exit 1; }
  assert_numbers_only "$out"

  damaged="$work/damaged.dump"
  printf 'PGDMPbroken-archive-body' >"$damaged"
  out="$work/damaged.out"; err="$work/damaged.err"
  if HOME="$self_work/home" XDG_STATE_HOME='' "$script_path" "$damaged" >"$out" 2>"$err"; then
    echo "自己試験: 壊れた写しが通った" >&2; exit 1
  fi
  grep -Eq '^戻し: rc=[0-9]+$' "$err" || { echo "自己試験: 戻しの終了コードが無い" >&2; cat "$err" >&2; exit 1; }
  ! grep -q 'XX000' "$out" "$err" || { echo "自己試験: 代わりの値が出た" >&2; exit 1; }

  broken="$work/broken.sql"
  sed -e 's/timestamp with time zone/text/g' -e "s/'2026-12-17 [^']*'/'not-a-number-row-value'/" \
    "$dump" >"$broken"
  out="$work/broken.out"; err="$work/broken.err"
  if HOME="$self_work/home" XDG_STATE_HOME='' "$script_path" "$broken" >"$out" 2>"$err"; then
    echo "自己試験: 壊れた集計が通った" >&2; exit 1
  fi
  grep -Eq '^集計: [0-9A-Z]{5}$' "$err" || { echo "自己試験: SQLSTATE が無い" >&2; cat "$err" >&2; exit 1; }
  # 代わりの XX000 ではなく、本当のエラーの種類（text に AT TIME ZONE は 42883）を出す（review/code.md R18）
  grep -qx '集計: 42883' "$err" || { echo "自己試験: 本当の SQLSTATE を出さない" >&2; cat "$err" >&2; exit 1; }
  ! grep -Eq "$secret|not-a-number-row-value" "$out" "$err" || { echo "自己試験: エラーの値が漏れた" >&2; exit 1; }

  out="$work/chain.out"; err="$work/chain.err"
  (HOME="$self_work/home" XDG_STATE_HOME='' "$script_path" "$incr_dir" >"$out" 2>"$err") \
    || { cat "$err" >&2; exit 1; }
  grep -q '"stats_date"' "$out" || { echo "自己試験: 鎖の復元結果に日付が無い" >&2; exit 1; }

  # 強制終了（KILL）で残った写しを、次の実行が消して知らせる。動いている間、DB は網に載らない（design D23・D24（仮）。review/code.md R14・R15）
  local killed_pid killed_name i
  HOME="$self_work/home-kill" XDG_STATE_HOME='' "$script_path" "$dump" >"$work/kill.out" 2>"$work/kill.err" &
  killed_pid=$!
  killed_name="$prefix$killed_pid"
  for i in $(seq 1 120); do
    [ "$(docker inspect -f '{{.State.Running}}' "$killed_name" 2>/dev/null)" != true ] || break
    sleep 0.5
  done
  [ "$(docker inspect -f '{{.HostConfig.NetworkMode}}' "$killed_name" 2>/dev/null)" = none ] \
    || { echo "自己試験: 統計の DB が網に載っている（$killed_name）" >&2; kill -KILL "$killed_pid" 2>/dev/null; exit 1; }
  kill -KILL "$killed_pid"; wait "$killed_pid" 2>/dev/null || true
  docker ps -a --format '{{.Names}}' | grep -Fxq "$killed_name" \
    || { echo "自己試験: 強制終了で残る形を作れない" >&2; exit 1; }
  out="$work/sweep.out"; err="$work/sweep.err"
  (HOME="$self_work/home" XDG_STATE_HOME='' "$script_path" "$dump" >"$out" 2>"$err") || { cat "$err" >&2; exit 1; }
  grep -Fxq "前の実行の残りを消す: $killed_name" "$err" \
    || { echo "自己試験: 前の実行の残りを知らせない" >&2; cat "$err" >&2; exit 1; }
  if docker ps -a --format '{{.Names}}' | grep -Fxq "$killed_name" \
    || docker volume ls --format '{{.Name}}' | grep -Fxq "$killed_name"; then
    echo "自己試験: 前の実行の残りを消さない" >&2; exit 1
  fi

  valid_vol="$work/volumes.valid"
  cp tools/runtime-tests/volumes.env "$valid_vol"
  check_volumes "$valid_vol"
  for invalid_vol in \
    "$work/volumes-too-many-digits" "$work/volumes-bad-date" "$work/volumes-source-row" \
    "$work/volumes-empty" "$work/volumes-no-date" "$work/volumes-only-rows" "$work/volumes-twice"; do
    case "$invalid_vol" in
      *too-many*) sed 's/^PC_BACKLOG_ROWS=.*/PC_BACKLOG_ROWS=14500/' "$valid_vol" >"$invalid_vol" ;;
      *bad-date*) sed 's/^STATS_DATE=.*/STATS_DATE=2026-2-5/' "$valid_vol" >"$invalid_vol" ;;
      *source-row*) { cat "$valid_vol"; printf 'source-a=12\n'; } >"$invalid_vol" ;;
      *empty) : >"$invalid_vol" ;;
      *no-date) grep -v '^STATS_DATE=' "$valid_vol" >"$invalid_vol" ;;
      *only-rows) printf 'PC_BACKLOG_ROWS=10\n' >"$invalid_vol" ;;
      *twice) { cat "$valid_vol"; grep '^PHONE_UNSENT_ROWS=' "$valid_vol"; } >"$invalid_vol" ;;
    esac
    if (check_volumes "$invalid_vol" >/dev/null 2>&1); then
      echo "自己試験: 不正な volumes.env を通した: $invalid_vol" >&2
      exit 1
    fi
  done
  if docker ps -a --format '{{.Names}}' | grep -q '^ashiato-runtime-stats-'; then
    echo "自己試験: コンテナが残った" >&2; exit 1
  fi
  if docker volume ls --format '{{.Name}}' | grep -q '^ashiato-runtime-stats-'; then
    echo "自己試験: volume が残った" >&2; exit 1
  fi
  echo '== Scenario: 統計のスクリプトは、数と日付だけを出す'
  echo '== Scenario: 集計が落ちると、段の名前とエラーの種類だけを出す'
  echo '== Scenario: 使い捨ての DB は、通っても落ちても消える'
  echo '== Scenario: repo に書く量は、丸めた値と統計の日付だけ'
  echo '== Scenario: 使い捨ての DB に無いロールへの権限の設定を含む写しでも、統計を取る'
}

case "${1:-}" in
  --self-test) [ $# -eq 1 ] || die_usage; self_test ;;
  --check-volumes) [ $# -eq 2 ] || die_usage; check_volumes "$2" ;;
  -*) die_usage ;;
  *) [ $# -eq 1 ] || die_usage; run_stats "$1" ;;
esac
