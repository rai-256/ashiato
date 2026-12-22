#!/usr/bin/env bash
set -Eeuo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
test_name=volume-pc
xfail="$root/tools/runtime-tests/xfail.sh"
work=
stack_pid=
stack_pgid=

stop_stack() {
  local pid=$stack_pid
  local pgid=$stack_pgid
  stack_pid=
  stack_pgid=
  [[ -n "$pid" ]] || return 0
  # 自分の組には決して送らない（送ると step のシェルと runner まで止まる。2026-12-22 の CI で 3 回）
  local own
  own=$(ps -o pgid= -p $$ | tr -d ' ')
  [[ -n "$pgid" && "$pgid" != "$own" ]] || pgid=
  if [[ -n "$pgid" ]] && kill -0 "$pid" 2>/dev/null; then
    kill -TERM -- "-$pgid" 2>/dev/null || true
    sleep 1
    kill -KILL -- "-$pgid" 2>/dev/null || true
  fi
}

cleanup() {
  stop_stack
  [[ -z "$work" ]] || rm -rf "$work"
}
trap cleanup EXIT

observation_ok() {
  local expected=$1 rows=$2 duplicates=$3 left=$4 refused=$5
  [[ "$rows" == "$expected" && "$duplicates" == 0 && "$left" == 0 && "$refused" == 0 ]]
}

# 作った本文の合計（DB の octet_length(raw::text) の和。統計と同じ物差し）が、統計の 1 日の本文の最大 × 22 日の
# 0.8〜1.25 倍にあるか（design D8・D19、review/code.md R26）。PC_DAY_BYTES の無い量のファイル（10.2 の CH34 の証跡）は見ない
body_total_ok() {
  local total=$1 day_bytes=$2 want
  [[ -n "$day_bytes" ]] || return 0
  want=$((day_bytes * 22))
  (( total * 100 >= want * 80 && total * 100 <= want * 125 ))
}

# 観測と本文の合計から判定の行を出し、rc を返す（0 通った / 1 落ちた / 2 走らなかった）。
# 観測が外れた回は「落ちた（送信の観測）」を段の行に出し、本文の合計の外れは「外れ:」の行に留める
# （「走らなかった（」を出すと report.sh stage が「落ちた」の issue の段に本文の量の話を選ぶ。review/code.md R31）
verdict() {
  local expected=$1 rows=$2 duplicates=$3 left=$4 refused=$5 body=$6 day_bytes=$7
  if ! observation_ok "$expected" "$rows" "$duplicates" "$left" "$refused"; then
    echo '落ちた（送信の観測）'
    [[ "$rows" == "$expected" ]] || echo "外れ: DB の行数（期待 $expected、実際 $rows）"
    [[ "$duplicates" == 0 ]] || echo "外れ: 識別子の重複（$duplicates）"
    [[ "$left" == 0 ]] || echo "外れ: 置き場の残り（$left）"
    [[ "$refused" == 0 ]] || echo "外れ: 413（$refused）"
    body_total_ok "$body" "$day_bytes" || echo "外れ: 作った本文の合計 $body が、統計の 1 日の最大 ${day_bytes} × 22 日と合わない"
    return 1
  fi
  if ! body_total_ok "$body" "$day_bytes"; then
    echo "走らなかった（作った本文の合計 $body が、統計の 1 日の最大 ${day_bytes} × 22 日と合わない）"
    return 2
  fi
  return 0
}

self_test() {
  local port=$((20000 + ($$ % 10000))) server_pid= work_self line sent refused left
  work_self=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-volume-pc-self.XXXXXX")
  trap 'kill "$server_pid" 2>/dev/null || true; wait "$server_pid" 2>/dev/null || true; rm -rf "$work_self"' RETURN
  python3 - "$port" <<'PY' >"$work_self/server.log" 2>&1 &
import json
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

class Handler(BaseHTTPRequestHandler):
    post_count = 0

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(b'{"contract_version":1}')

    def do_POST(self):
        type(self).post_count += 1
        if type(self).post_count == 1:
            self.send_response(413)
            self.end_headers()
            return
        length = int(self.headers.get("Content-Length", "0"))
        rows = json.loads(self.rfile.read(length))
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps([{"accepted": True} for _ in rows]).encode())

    def log_message(self, *_args):
        pass

HTTPServer(("127.0.0.1", int(sys.argv[1])), Handler).serve_forever()
PY
  server_pid=$!
  for _ in $(seq 1 30); do curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$port/contract" | grep -qx 200 && break; sleep 0.1; done
  status=$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$port/contract")
  if [[ "$status" != 200 ]]; then
    echo "self-test: 偽の受け口の /contract が 200 を返さない（$status）" >&2
    return 1
  fi
  # scripts/quiet-run はハーネスの道具で、CI の checkout には無い。cargo を直に呼び、出力はファイルへ
  if ! (cd "$root" && cargo build -q -p ashiato-collector-windows --example volume_backlog) >"$work_self/build.out" 2>&1; then
    echo 'self-test: volume_backlog の build に失敗' >&2
    sed -n '1,60p' "$work_self/build.out" >&2
    return 1
  fi
  # 本文の混ぜ方（design D8 の「1 日に 1 件を最大」）は example の単体試験で見る
  if ! (cd "$root" && cargo test -q -p ashiato-collector-windows --example volume_backlog) >"$work_self/test.out" 2>&1 ||
    ! grep -q '^test result: ok\. [1-9]' "$work_self/test.out"; then
    echo 'self-test: volume_backlog の単体試験が通らない' >&2
    sed -n '1,60p' "$work_self/test.out" >&2
    return 1
  fi
  echo '== Scenario: 最大の溜まりの 2 倍の PC の未送信が、本物のサーバに欠けも重複も無く届く'
  if ! observation_ok 4 4 0 0 0; then
    echo 'self-test: 正常な観測を通せない' >&2
    return 1
  fi
  if observation_ok 4 3 0 0 0; then return 1; fi
  if observation_ok 4 4 1 0 0; then return 1; fi
  if observation_ok 4 4 0 1 0; then return 1; fi
  if observation_ok 4 4 0 0 1; then return 1; fi
  if ! body_total_ok 81400000 3700000 || ! body_total_ok 123 ''; then
    echo 'self-test: 統計に合う本文の合計を通せない' >&2
    return 1
  fi
  if body_total_ok 40000000 3700000 || body_total_ok 110000000 3700000; then
    echo 'self-test: 統計の半分（または 1.35 倍）の本文の合計を通した' >&2
    return 1
  fi
  # 判定の行: 観測が外れた回は本文の合計も外れていても「落ちた（送信の観測）」が段になる（review/code.md R31）
  local v vrc
  vrc=0; v=$(verdict 4 3 0 0 0 40000000 3700000) || vrc=$?
  if [[ "$vrc" != 1 ]] || grep -q '走らなかった（' <<<"$v" ||
    [[ "$(printf '%s\n' "$v" | "$root/tools/runtime-tests/report.sh" stage /dev/stdin)" != '送信の観測' ]]; then
    echo "self-test: 観測の外れと本文の外れが重なった回の判定が違う（rc=$vrc: $v）" >&2
    return 1
  fi
  vrc=0; v=$(verdict 4 4 0 0 0 40000000 3700000) || vrc=$?
  if [[ "$vrc" != 2 ]] || [[ "$(printf '%s\n' "$v" | "$root/tools/runtime-tests/report.sh" stage /dev/stdin)" != 作った本文の合計* ]]; then
    echo "self-test: 本文の合計だけが外れた回の判定が違う（rc=$vrc: $v）" >&2
    return 1
  fi
  vrc=0; v=$(verdict 4 4 0 0 0 81400000 3700000) || vrc=$?
  if [[ "$vrc" != 0 || -n "$v" ]]; then
    echo "self-test: 正常な観測の判定が違う（rc=$vrc: $v）" >&2
    return 1
  fi
  if [[ ! -x "$root/target/debug/examples/volume_backlog" ]]; then
    echo 'self-test: volume_backlog の build が無い' >&2
    return 1
  fi
  if ! PC_BACKLOG_ROWS=4 PC_BODY_P50_BYTES=20 PC_BODY_P95_BYTES=20 PC_BODY_MAX_BYTES=20 \
    "$root/target/debug/examples/volume_backlog" "http://127.0.0.1:$port" self-test >"$work_self/example.out" 2>"$work_self/example.err"; then
    echo 'self-test: 偽の受け口への example 実行に失敗' >&2
    sed -n '1,40p' "$work_self/example.err" >&2
    return 1
  fi
  line=$(command tail -n 1 "$work_self/example.out")
  if [[ ! "$line" =~ ^device=([^[:space:]]+)[[:space:]]+sent=([0-9]+)[[:space:]]+413=([0-9]+)[[:space:]]+left=([0-9]+)$ ]]; then
    echo "self-test: example の 1 行出力を読めない（$line）" >&2
    return 1
  fi
  sent=${BASH_REMATCH[2]}; refused=${BASH_REMATCH[3]}; left=${BASH_REMATCH[4]}
  # 1 回目の POST に 413 を返す受け口: example は最初の 413 で止め、残りを left に出す（流しきるまで待たない）
  if [[ "$refused" == 0 || "$left" == 0 ]]; then
    echo "self-test: 偽の 413 で example が早く止まらない（$line）" >&2
    return 1
  fi
  if observation_ok 4 "$sent" 0 "$left" "$refused"; then
    echo 'self-test: 413 を含む偽の観測を正常と判定した' >&2
    return 1
  fi
  # 2 回目からは 200 を返す: 全部送り、413 も残りも 0
  if ! PC_BACKLOG_ROWS=4 PC_BODY_P50_BYTES=20 PC_BODY_P95_BYTES=20 PC_BODY_MAX_BYTES=20 \
    "$root/target/debug/examples/volume_backlog" "http://127.0.0.1:$port" self-test >"$work_self/example2.out" 2>"$work_self/example2.err"; then
    echo 'self-test: 偽の受け口への 2 回目の example 実行に失敗' >&2
    sed -n '1,40p' "$work_self/example2.err" >&2
    return 1
  fi
  line=$(command tail -n 1 "$work_self/example2.out")
  if [[ ! "$line" =~ ^device=([^[:space:]]+)[[:space:]]+sent=4[[:space:]]+413=0[[:space:]]+left=0$ ]]; then
    echo "self-test: 413 の無い受け口で全部を送れない（$line）" >&2
    return 1
  fi
  echo 'OK: volume-pc self-test (413 と DB の各判定を確認)'
}

run_volume() {
  local expected device total sent refused left db_rows db_duplicates db_body rc=0 line
  work=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-volume-pc.XXXXXX")
  if [[ -f "$root/.env" ]]; then set -a; . "$root/.env"; set +a; fi
  # shellcheck source=/dev/null
  . "$root/tools/ports.sh"
  export DATABASE_URL="$(ashiato_db_url "${DATABASE_URL:?DATABASE_URL が無い}")"
  export BIND="127.0.0.1:$ASHIATO_HTTP_PORT"
  [[ -n "${API_TOKEN:-}" ]] || { echo '走らなかった（API_TOKEN が無い）' >&2; return 2; }
  export API_TOKEN
  export STACK_RESET=1 HARNESS_VERIFY=1
  setsid "$root/tools/stack.sh" up >"$work/stack.log" 2>&1 &
  stack_pid=$!
  # setsid は自分の PID を組の番号にする。起こした直後に ps で読むと、子が setsid() を呼ぶ前の親の組
  # （step の組）を拾うことがあり、片付けでそれを止めていた。組の番号は PID に決め、組が替わるのを待つ
  stack_pgid=$stack_pid
  for _ in $(seq 1 50); do
    [[ "$(ps -o pgid= -p "$stack_pid" 2>/dev/null | tr -d ' ')" == "$stack_pid" ]] && break
    kill -0 "$stack_pid" 2>/dev/null || break
    sleep 0.1
  done
  for _ in $(seq 1 600); do
    curl -sf "http://$BIND/healthz" >/dev/null && break
    kill -0 "$stack_pid" 2>/dev/null || break
    sleep 1
  done
  curl -sf "http://$BIND/healthz" >/dev/null || {
    echo '走らなかった（本物の DB/サーバを起動できない）' >&2
    sed -n '1,40p' "$work/stack.log" >&2
    return 2
  }
  # 前の環境に残った値を量のファイルの値と取り違えない
  unset PC_DAY_BYTES
  # 量は volumes.env。10.2 の CH34 の証跡だけが、同じ形の別の量のファイルを RUNTIME_TESTS_VOLUMES で渡す（design D2）
  # shellcheck source=/dev/null
  . "${RUNTIME_TESTS_VOLUMES:-$root/tools/runtime-tests/volumes.env}"
  expected=${PC_BACKLOG_ROWS:?PC_BACKLOG_ROWS が無い}
  export PC_BACKLOG_ROWS PC_BODY_P50_BYTES PC_BODY_P95_BYTES PC_BODY_MAX_BYTES
  # release で組む。debug では本物の量の直列化と置き場の書き直しが夜間の job の時間に収まらない
  # 組み立ての失敗は試験の前提が崩れたもので、送信の不具合ではない（走らなかった。review/code.md R30）
  if ! cargo build -q --release -p ashiato-collector-windows --example volume_backlog >"$work/build.log" 2>&1; then
    echo '走らなかった（volume_backlog の build）' >&2
    sed -n '1,60p' "$work/build.log" >&2
    return 2
  fi
  if ! "$root/target/release/examples/volume_backlog" "http://$BIND" "$API_TOKEN" >"$work/example.out" 2>"$work/example.err"; then
    echo '落ちた（PC の送信部品）' >&2
    sed -n '1,80p' "$work/example.err" >&2
    return 1
  fi
  line=$(tail -n 1 "$work/example.out")
  [[ "$line" =~ ^device=([^[:space:]]+)[[:space:]]+sent=([0-9]+)[[:space:]]+413=([0-9]+)[[:space:]]+left=([0-9]+)$ ]] || {
    echo "落ちた（example の 1 行出力: $line）" >&2
    return 1
  }
  device=${BASH_REMATCH[1]}; sent=${BASH_REMATCH[2]}; refused=${BASH_REMATCH[3]}; left=${BASH_REMATCH[4]}
  db_rows=$(cd "$root" && docker compose exec -T db psql -X -Atqc "SELECT count(*) FROM core.event WHERE logical_source = 'c02-window' AND device_id = '$device'" -U ashiato -d ashiato)
  # 重複の数。content_hash は logical_source・event_time・raw から作り（ingest.rs）、題名は raw の中にあるので、
  # 再送された同じ記録は一意の索引 event_dedup_hash が畳み、題名で数えても索引がある限り構造上 0 にしかならない
  # （索引が外れたときの見張り。crash-restart と同じ）。欠けと二重の判定は行数（db_rows と expected）が担う（review/code.md R30・R33）
  db_duplicates=$(cd "$root" && docker compose exec -T db psql -X -Atqc "SELECT count(*) - count(DISTINCT payload->>'title') FROM core.event WHERE logical_source = 'c02-window' AND device_id = '$device'" -U ashiato -d ashiato)
  db_body=$(cd "$root" && docker compose exec -T db psql -X -Atqc "SELECT coalesce(sum(octet_length(raw::text)), 0) FROM core.event WHERE logical_source = 'c02-window' AND device_id = '$device'" -U ashiato -d ashiato)
  printf 'sent=%s db_rows=%s duplicate=%s 413=%s left=%s body=%s\n' "$sent" "$db_rows" "$db_duplicates" "$refused" "$left" "$db_body"
  verdict "$expected" "$db_rows" "$db_duplicates" "$left" "$refused" "$db_body" "${PC_DAY_BYTES:-}" || rc=$?
  stop_stack
  return "$rc"
}

rc=0
if [[ "${1:-}" == --self-test ]]; then
  [[ $# == 1 ]] || { echo '使い方: volume-pc.sh [--self-test]' >&2; rc=2; }
  [[ "$rc" != 0 ]] || self_test || rc=$?
else
  [[ $# == 0 ]] || { echo '使い方: volume-pc.sh [--self-test]' >&2; rc=2; }
  [[ "$rc" != 0 ]] || run_volume || rc=$?
fi
[[ "${1:-}" == --self-test ]] && exit "$rc"
echo "試験の rc=$rc"
"$xfail" apply "$test_name" "$rc"
