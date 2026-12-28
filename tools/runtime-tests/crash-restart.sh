#!/usr/bin/env bash
# CH46 D10: 収集アプリとサーバを、起こしたプロセスだけ異常終了させて再開する試験。
set -Eeuo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
# Windows の runner の python は python.exe だけのことがある
if ! command -v python3 >/dev/null 2>&1 && command -v python >/dev/null 2>&1; then
  python3() { python "$@"; }
fi
test_name=crash-restart
# 本人の決めた値（Q12・design D10）。本体はこの名前だけを使い、自己試験が値を確かめる（review/code.md R10）
fast_restart_wait_s=25      # 場面 1: 強制終了から起こすまで
late_restart_wait_s=300     # 5 分後の場面: 強制終了から起こすまで
notice_age_hours=7          # 場面 3: 積んだ時刻を古くする時間（6 時間の知らせを超える）
xfail="$root/tools/runtime-tests/xfail.sh"
work=

other_pid=
cleanup() {
  # 途中で返ったときも、試験が起こした別プロセスを残さない（残ると置き場を消せない）
  [[ -z "$other_pid" ]] || MSYS_NO_PATHCONV=1 taskkill.exe /F /PID "$other_pid" >/dev/null 2>&1 || true
  [[ -z "$work" ]] || rm -rf "$work"
}
trap cleanup EXIT

usage() {
  echo "使い方: $0 <サーバの zip> <収集アプリの zip> | --self-test" >&2
  exit 2
}

# taskkill の対象は必ず PID にする。プロセス名での終了は、試験外の収集アプリを巻き込む。
# Git Bash は /F・/PID をパスに書き換えるので、書き換えを止めて渡す（MSYS_NO_PATHCONV）。
kill_owned_pid() {
  local pid=$1
  [[ "$pid" =~ ^[0-9]+$ && "$pid" != 0 ]] || return 1
  MSYS_NO_PATHCONV=1 taskkill.exe /F /PID "$pid" >/dev/null 2>&1
}

# 観測は、DB の行そのものではなく控えた識別子の集合で判定する。
collector_restart_ok() {
  local before=$1 after=$2 duplicates=$3 downtime=$4 require_downtime=$5 id
  [[ "$duplicates" == 0 ]] || return 1
  while IFS= read -r id; do
    [[ -z "$id" ]] || grep -Fxq "$id" <<<"$after" || return 1
  done <<<"$before"
  [[ "$require_downtime" != 1 || "$downtime" == 1 ]]
}

server_restart_ok() {
  local before=$1 after=$2 duplicates=$3 id
  [[ "$duplicates" == 0 ]] || return 1
  while IFS= read -r id; do
    [[ -z "$id" ]] || grep -Fxq "$id" <<<"$after" || return 1
  done <<<"$before"
}

# 控えのうち DB にまだ無いものがあるか。サーバを止めた時点でこれが無ければ、取り込みの最中に止めていない
ids_remaining() {
  local before=$1 after=$2
  [[ -n "$(comm -23 <(grep -v '^$' <<<"$before" | sort -u) <(sort -u <<<"$after"))" ]]
}

# 場面 3 の観測（design D10。2026-12-22 に観測先を替えた）: 試験の組み立ての通知の書き出し
# （ASHIATO_COLLECTOR_TEST_TOAST_LOG）は起動の知らせにしか繋がっておらず、送れない通知（CH35）は書かない。
# 送れない通知は、出せたときに置き場の unsent-notice.json へ出した時刻（notified_at）を覚える（出せなければ覚えない）。
# 製品のコードは変えない（tasks 11.1）ので、この覚えを通知の書き出しとして読む。
notification_ok() {
  local file=$1
  [[ -s "$file" ]] || return 1
  python3 - "$file" 2>/dev/null <<'PY'
import json, sys
data = json.load(open(sys.argv[1], encoding="utf-8"))
sys.exit(0 if isinstance(data, dict) and isinstance(data.get("notified_at"), str) and data["notified_at"] else 1)
PY
}

# 止まっていた期間の記録は、ちょうど 1 件（spec。0 件も 2 件も落とす。review/code.md R11）
downtime_ok() {
  [[ "${1:-}" == 1 ]]
}

collector_started_ok() {
  [[ "${1:-}" == started ]]
}

other_process_ok() {
  [[ "${1:-}" == stopped && "${2:-}" == alive ]]
}

extract_zip() {
  local archive=$1 destination=$2 native_archive=$1 native_destination=$2
  if command -v unzip >/dev/null 2>&1; then
    unzip -q "$archive" -d "$destination"
  elif command -v powershell.exe >/dev/null 2>&1; then
    command -v cygpath >/dev/null 2>&1 && {
      native_archive=$(cygpath -w "$archive")
      native_destination=$(cygpath -w "$destination")
    }
    powershell.exe -NoProfile -NonInteractive -Command \
      "\$ErrorActionPreference = 'Stop'; Expand-Archive -LiteralPath '$native_archive' -DestinationPath '$native_destination' -Force"
  elif command -v pwsh >/dev/null 2>&1; then
    pwsh -NoProfile -NonInteractive -Command \
      "\$ErrorActionPreference = 'Stop'; Expand-Archive -LiteralPath '$archive' -DestinationPath '$destination' -Force"
  else
    return 1
  fi
}

native_path() {
  local path=$1
  if command -v cygpath >/dev/null 2>&1; then
    cygpath -w "$path"
  else
    printf '%s\n' "$path"
  fi
}

ps_quote() {
  printf "%s" "$1" | sed "s/'/''/g"
}

find_exe() {
  local name=$1 dir=$2
  find "$dir" -type f -iname "$name" -print -quit
}

service_pid() {
  sc.exe queryex ashiato-server | tr -d '\r' | awk -F ':' '
    toupper($1) ~ /PID/ { gsub(/ /, "", $2); print $2; exit }'
}

# サービスを起こし直して RUNNING になるまで待つ。強制終了の後はサービスの回復の設定で既に起きていることがある
# （そのとき sc start は「既に動いている」で落ちる）ので、sc start の rc でなく状態で見る
service_running_after_start() {
  sc.exe start ashiato-server >/dev/null 2>&1 || true
  for _ in $(seq 1 90); do
    sc.exe query ashiato-server | tr -d '\r' | grep -q 'RUNNING' && return 0
    sleep 1
  done
  return 1
}

start_collector() {
  local exe=$1 log=$2
  local native_exe native_log native_err
  native_exe=$(native_path "$exe")
  native_log=$(native_path "$log")
  native_err=$(native_path "$log.err")
  # PID はファイルに受けて読む。リダイレクトつきの Start-Process は子に handle を継承させるので、
  # $(...) の pipe に直に書かせると、収集アプリが生きている間 pipe が閉じず止まる（2026-12-22 run 50867970620）
  powershell.exe -NoProfile -NonInteractive -Command \
    "(Start-Process -FilePath '$(ps_quote "$native_exe")' -ArgumentList '--collect' -RedirectStandardOutput '$(ps_quote "$native_log")' -RedirectStandardError '$(ps_quote "$native_err")' -PassThru).Id" \
    >"$log.pid" 2>"$log.pid.err" </dev/null
  tr -d '\r\n' <"$log.pid"
}

# 引数なしの起動は「起こす側」の窓で、見回りの子（--collect）を起こして結果を待ち、終わる。
# 番号で殺す・生きているかを見るのは見回りのプロセスなので、試験は --collect で直に起こす。
# 起動を断る版（CH37 の戻した版）は、断ってすぐ終わる —— 起こして数秒後に生きているかで見る。
collector_alive_after_start() {
  local pid=$1
  [[ "$pid" =~ ^[0-9]+$ ]] || return 1
  sleep "${ASHIATO_CRASH_RESTART_ALIVE_WAIT:-15}"
  process_alive "$pid"
}

process_alive() {
  local pid=$1
  powershell.exe -NoProfile -NonInteractive -Command \
    "if (Get-Process -Id $pid -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }" >/dev/null 2>&1
}

db_query() {
  local sql=$1 psql=${ASHIATO_CRASH_RESTART_PSQL:-psql.exe}
  local url=${ASHIATO_CRASH_RESTART_DATABASE_URL:-}
  [[ -n "$url" ]] || return 2
  command -v "$psql" >/dev/null 2>&1 || return 2
  "$psql" "$url" -X -q -t -A -v ON_ERROR_STOP=1 -c "$sql" | tr -d '\r'
}

db_ids() {
  local device=${ASHIATO_CRASH_RESTART_DEVICE_ID:-}
  [[ -n "$device" ]] || return 2
  # 置き場には前景の窓のほかの源（ブラウザの訪問など）の記録も積まれるので、源で絞らず端末で絞る
  # （2026-12-22 run 50898550060: kind=visit・profiles の 2 件を欠けに数えていた）
  db_query "SELECT id::text FROM core.event WHERE device_id = '$device' ORDER BY event_time, id"
}

# 内容の重複の数。PC の記録（external_id が無い）は一意の索引 event_dedup_hash が内容の鍵で畳むので、索引がある限り
# 構造上 0 にしかならない（索引が外れたときの見張り）。欠けと二重の判定は行数と識別子（missing_summary）が担う（review/code.md R30）
db_duplicates() {
  local device=${ASHIATO_CRASH_RESTART_DEVICE_ID:-}
  [[ -n "$device" ]] || return 2
  db_query "SELECT count(*) - count(DISTINCT (logical_source, content_hash)) FROM core.event WHERE device_id = '$device'"
}

# 止まっていた期間は、起こした収集アプリが前の印（last-seen）から今までを powered-off の記録で送る
# （marker::powered_off_span）。core.coverage_span は端末を持たないので使わない。起こし直した時刻より後に入った分を数える
db_now() {
  db_query "SELECT now()::text"
}

db_downtime() {
  local since=$1 device=${ASHIATO_CRASH_RESTART_DEVICE_ID:-}
  [[ -n "$device" && -n "$since" ]] || return 2
  db_query "SELECT count(*) FROM core.event WHERE logical_source = 'c02-window' AND device_id = '$device' AND payload->>'kind' = 'powered-off' AND ingest_time >= '$since'::timestamptz AND (payload->>'range_end')::timestamptz - (payload->>'at')::timestamptz >= interval '$((late_restart_wait_s * 4 / 5)) seconds'"
}

db_row_count() {
  local device=${ASHIATO_CRASH_RESTART_DEVICE_ID:-}
  [[ -n "$device" ]] || return 2
  db_query "SELECT count(*) FROM core.event WHERE logical_source = 'c02-window' AND device_id = '$device'"
}

wait_for_rows_to_grow() {
  local before=$1 deadline=$((SECONDS + 60)) count
  while :; do
    count=$(db_row_count) || return 2
    [[ "$count" =~ ^[0-9]+$ ]] || return 2
    (( count > before )) && return 0
    (( SECONDS < deadline )) || return 1
    sleep 1
  done
}

# 控えた識別子が全部 DB に入るまで待つ（送る契機は起動の直後と 5 分ごと。待たずに見ると送りかけで外れる）
# 待ちの上限は秒で数える（回数で数えると、Windows で 1 回の問い合わせが重いときに上限が何倍にも延びる）。
# 控えた識別子の照合は 1 回の comm で行う（1 件ずつ grep を起こすと Windows では 1 回に十数秒かかった）
wait_for_ids() {
  local before=$1 deadline=$((SECONDS + ${2:-180})) after missing
  while :; do
    after=$(db_ids) || return 2
    # 識別子で揃ったら終わる。欠けが 5 件以下なら内容でも引く（内容で入っていれば欠けではない）
    missing=$(comm -23 <(grep -v '^$' <<<"$before" | sort -u) <(sort -u <<<"$after") | grep -c . || true)
    (( missing == 0 )) && return 0
    (( missing <= 5 )) && [[ -z "$(unmatched_ids "$before" "$after" | head -n 1)" ]] && return 0
    (( SECONDS < deadline )) || return 1
    sleep 2
  done
}

wait_for_downtime() {
  local since=$1 deadline=$((SECONDS + ${2:-180})) count
  while :; do
    count=$(db_downtime "$since") || return 2
    [[ "$count" =~ ^[0-9]+$ ]] && (( count >= 1 )) && return 0
    (( SECONDS < deadline )) || return 1
    sleep 2
  done
}

wait_for_notice() {
  local file=$1 deadline=$((SECONDS + ${2:-120}))
  while :; do
    notification_ok "$file" && return 0
    (( SECONDS < deadline )) || return 1
    sleep 1
  done
}

# 未送信を積む。第 3 引数が append なら、置き場に残っている未送信の後ろに足す（強制終了の後に残った
# 送りかけを消さない）。それ以外は置き場を積み直す。第 4 引数（件数）があれば、雛形を繰り返してその件数を積む。
seed_backlog() {
  local state_dir=$1 rows=$2 mode=${3:-replace} count=${4:-0} template=${ASHIATO_CRASH_RESTART_BACKLOG_TEMPLATE:-}
  [[ -n "$state_dir" ]] || { echo '未送信の置き場（ASHIATO_CRASH_RESTART_STATE_DIR）が無い' >&2; return 2; }
  [[ -n "$template" && -r "$template" ]] || { echo "未送信の雛形を読めない: ${template:-（未設定）}" >&2; return 2; }
  mkdir -p "$state_dir" || { echo "未送信の置き場を作れない: $state_dir" >&2; return 2; }
  # 積むたびに識別子・時刻・本文を新しくする。雛形のままだと前の場面と同じ識別子になり、受け口が重ねて入れず
  # 行数が増えない（場面の「送り始めた」を見られない）。本文が同じだと content_hash の重複に数えられる
  local err=${work:-${TMPDIR:-/tmp}}/seed.err
  python3 - "$template" "$state_dir/outbox.jsonl" "$state_dir/outbox.enq.jsonl" "$mode" "$rows" "$count" 2>"$err" <<'PY' || { echo "未送信を積めない: $(head -c 400 "$err" | tr '\n' ' ')" >&2; return 1; }
import json, sys, uuid
from datetime import datetime, timedelta, timezone
template, outbox, enq, mode, limit, count = sys.argv[1:7]
now = datetime.now(timezone.utc)
nonce = uuid.uuid4().hex
rows = []
with open(template, encoding="utf-8") as src:
    lines = [l for l in src if l.strip()]
    total = int(count) or len(lines)
    for i in range(total if lines else 0):
        row = json.loads(lines[i % len(lines)])
        at = now - timedelta(seconds=max(60, total) - i)
        row["id"] = str(uuid.uuid4())
        row["event_time"] = at.strftime("%Y-%m-%dT%H:%M:%S.") + "%03dZ" % (at.microsecond // 1000)
        # 本文は収集アプリが組む前景の窓の記録と同じ形（kind・at）。題に回ごとの印を入れて重ならないようにする
        payload = {"kind": "foreground", "at": row["event_time"], "app_name": "crash-restart",
                   "title": "crash-restart %s %d" % (nonce, i)}
        row["raw"] = json.dumps(payload, separators=(",", ":"), ensure_ascii=False)
        row["payload"] = payload
        rows.append(row)
if not rows or len(rows) > int(limit):
    sys.exit(1)
flag = "a" if mode == "append" else "w"
stamp = now.isoformat().replace("+00:00", "Z")
with open(outbox, flag, encoding="utf-8", newline="\n") as out, open(enq, flag, encoding="utf-8", newline="\n") as led:
    for row in rows:
        out.write(json.dumps(row, separators=(",", ":"), ensure_ascii=False) + "\n")
        led.write(json.dumps({"id": row["id"], "at": stamp}) + "\n")
PY
}

# 識別子で DB に無い控えのうち、内容（event_time と raw）でも DB に無いものだけを出す。
# サーバは重複を内容の鍵（logical_source・event_time・raw）で弾くので、同じ内容の記録が別の識別子で先に入っていれば、
# 後から送った識別子は DB に残らない（強制終了の後に収集アプリが同じ記録を別の識別子で積み直したときに起きる。
# 2026-12-22 run 50891869461 の場面 1 の 2 件）。これは欠けではない。
# 外部識別子を持つ記録（ブラウザの訪問など）は、読み直しで中身が変わっていると内容の鍵でも一致しない。サーバは同じ
# 外部識別子の 1 件に畳み、新しい版だけを今の行にする（前の版は core.event_version か、古い到着なら残さない）。
# そこで、同じ外部識別子の行が**この控えと同じか新しい版**（source_updated_at）で DB にあるときだけ、欠けに数えない
unmatched_ids() {
  local before=$1 after=$2 id t m n source external version
  comm -23 <(grep -v '^$' <<<"$before" | sort -u) <(sort -u <<<"$after") | while IFS= read -r id; do
    [[ -n "$id" ]] || continue
    IFS=$'\t' read -r t m < <(content_key "$id") || { echo "$id"; continue; }
    m=${m%$'\r'}   # Windows の Python が行末に CR を付けても照合を外さない（review/code.md R32）
    [[ -n "$t" && -n "$m" ]] || { echo "$id"; continue; }
    n=$(db_query "SELECT count(*) FROM core.event WHERE event_time = '$t'::timestamptz AND md5(raw) = '$m'") || { echo "$id"; continue; }
    [[ "$n" =~ ^[0-9]+$ && "$n" -ge 1 ]] && continue
    if IFS=$'\t' read -r source external version < <(external_key "$id"); then
      version=${version%$'\r'}
      n=$(db_query "SELECT count(*) FROM core.event WHERE logical_source = '$source' AND external_id = '$external' AND source_updated_at >= '$version'::timestamptz") || { echo "$id"; continue; }
      if [[ "$n" == 1 ]]; then
        echo "新しい版に置き換わった: id=$id source=$source external_id=$external version=$version" >&2
        continue
      fi
    fi
    echo "$id"
  done
}

# 控えた行から、外部識別子を持つ記録の logical_source・external_id・版を出す。SQL に入れるので、形の決まった値だけを通す
external_key() {
  [[ -n "${work:-}" && -f "$work/outbox-seen.jsonl" ]] || return 1
  PYTHONUTF8=1 python3 - "$work/outbox-seen.jsonl" "$1" <<'PY'
import json, re, sys
sys.stdout.reconfigure(newline="\n")      # CR を付けない（content_key と同じ）
path, wanted = sys.argv[1:3]
with open(path, encoding="utf-8") as src:
    for line in src:
        try:
            r = json.loads(line)
        except ValueError:
            continue
        if r.get("id") != wanted:
            continue
        v = [r.get("logical_source"), r.get("external_id"), r.get("source_updated_at")]
        if all(isinstance(x, str) and re.fullmatch(r"[0-9A-Za-z:._+-]+", x) for x in v):
            sys.stdout.write("\t".join(v) + "\n")
            sys.exit(0)
sys.exit(1)
PY
}

# 控えた行（outbox-seen.jsonl）から、識別子の event_time と raw の md5 を出す（Windows の Python でも UTF-8 で読む）
content_key() {
  [[ -n "${work:-}" && -f "$work/outbox-seen.jsonl" ]] || return 1
  PYTHONUTF8=1 python3 - "$work/outbox-seen.jsonl" "$1" <<'PY'
import hashlib, json, sys
# Windows の Python は改行を CRLF で書く。CR が md5 の末尾に付くと、同じ内容の記録があっても必ず「無い」になる
sys.stdout.reconfigure(newline="\n")
path, wanted = sys.argv[1:3]
with open(path, encoding="utf-8") as src:
    for line in src:
        try:
            r = json.loads(line)
        except ValueError:
            continue
        if r.get("id") == wanted and isinstance(r.get("raw"), str) and r.get("event_time"):
            print("%s\t%s" % (r["event_time"], hashlib.md5(r["raw"].encode("utf-8")).hexdigest()))
            sys.exit(0)
sys.exit(1)
PY
}

# 識別子でも内容でも DB に無い控えを除いた控え（欠けの判定に渡す）。内容で見つかったものは除く
effective_before() {
  local before=$1 after=$2 unmatched id
  unmatched=$(unmatched_ids "$before" "$after")
  while IFS= read -r id; do
    [[ -z "$id" ]] && continue
    if grep -Fxq "$id" <<<"$after" || grep -Fxq "$id" <<<"$unmatched"; then echo "$id"; fi
  done <<<"$before"
}

# 落ちたときに、控えた識別子の数・DB に無い数・重複・置き場に残る数を 1 行で出す（どちらで落ちたかを追うため）
missing_summary() {
  local before=$1 after=$2 duplicate=$3 state_dir=$4 n missing lost left waiting
  n=$(grep -c . <<<"$before" || true)
  missing=$(comm -23 <(grep -v '^$' <<<"$before" | sort -u) <(sort -u <<<"$after") | grep -c . || true)
  lost=$(unmatched_ids "$before" "$after" | grep -c . || true)
  left=$(outbox_ids "$state_dir" 2>/dev/null | grep -c . || true)
  # 無い記録のうち、まだ置き場にあるもの（送っていないだけ）。残りが、どこにも無い記録
  waiting=$(comm -12 <(unmatched_ids "$before" "$after" 2>/dev/null | sort -u) <(outbox_ids "$state_dir" 2>/dev/null | sort -u) | grep -c . || true)
  printf '控え=%s 識別子で DB に無い=%s 内容でも無い=%s（うち未送信で置き場にある=%s・どこにも無い=%s） 重複=%s 置き場に残る=%s' \
    "$n" "$missing" "$lost" "$waiting" "$((lost - waiting))" "$duplicate" "$left"
  # 識別子でも内容でも DB に無い記録の種別と時刻を標準エラーに出す（Python を使わず grep で。題は出さない）
  if [[ -n "${work:-}" && -f "$work/outbox-seen.jsonl" ]]; then
    unmatched_ids "$before" "$after" | head -n 5 | while IFS= read -r id; do
      line=$(grep -F "\"id\":\"$id\"" "$work/outbox-seen.jsonl" | head -n 1)
      echo "DB に無い: id=$id $(grep -o '"event_time":"[^"]*"' <<<"$line" | head -n 1) $(grep -o '\\"kind\\":\\"[^\\]*\\"' <<<"$line" | head -n 1 | tr -d '\\')" >&2
    done
  fi
}

outbox_ids() {
  local state_dir=$1
  # 控えた時点の置き場の行を残す（落ちたときに、DB に無い識別子が何の記録かを出すため）
  [[ -z "${work:-}" || ! -f "$state_dir/outbox.jsonl" ]] || cat "$state_dir/outbox.jsonl" >>"$work/outbox-seen.jsonl" 2>/dev/null || true
  (python3 - "$state_dir/outbox.jsonl" <<'PY'
import json, sys
with open(sys.argv[1], encoding='utf-8') as src:
    for line in src:
        if line.strip():
            print(json.loads(line)['id'])
PY
  ) | tr -d '\r'
}

age_enqueue_ledger() {
  local state_dir=$1
  local native_dir
  native_dir=$(native_path "$state_dir")
  powershell.exe -NoProfile -NonInteractive -Command \
    "\$path = '$(ps_quote "$(native_path "$state_dir/outbox.enq.jsonl")")'; \$at = (Get-Date).ToUniversalTime().AddHours(-$notice_age_hours).ToString('o'); \$lines = @(Get-Content -LiteralPath \$path | ForEach-Object { \$e = \$_ | ConvertFrom-Json; \$e.at = \$at; \$e | ConvertTo-Json -Compress }); [IO.File]::WriteAllLines(\$path, \$lines, (New-Object Text.UTF8Encoding(\$false)))" \
    >/dev/null
  [[ -n "$native_dir" ]]
}

run_windows() {
  local server_zip=$1 collector_zip=$2 server_dir collector_dir collector exe other_exe state_dir
  local owned_pid server_pid before after after_late duplicate downtime status backlog_rows other_state rc=0
  local scenario_fast='送信の最中に PC の収集アプリを強制終了し、すぐ起こしても記録が続く'
  local scenario_late='数分おいて起こしても記録が続き、止まっていた期間が残る'
  local scenario_server='取り込みの最中にサーバを強制終了して起こし直しても、欠けも重複も無く届く'
  local scenario_notice='サーバが止まったまま未送信が 6 時間を超えると、PC が届いていないことを知らせる'
  local scenario_pid='強制終了は、試験が起こしたプロセスにだけ向く'
  # 「落ちた場面: 」の行は evidence-run.sh が job のログから抜く
  fail_scenario() { echo "落ちた場面: $1" >&2; rc=1; }
  # 場面の型を作れなかった（判定していない）。落ちた場面があれば rc=1 のまま
  skip_scenario() { echo "走らなかった（$1）" >&2; [[ "$rc" == 1 ]] || rc=2; }
  . "$root/tools/runtime-tests/guard.sh"
  runtime_guard || return $?
  work=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-crash-restart.XXXXXX")
  [[ -r "$server_zip" && -r "$collector_zip" ]] || { echo 'zip が無い、または読めない' >&2; return 2; }
  command -v sc.exe >/dev/null 2>&1 || { echo '走らなかった（Windows の sc.exe が無い）' >&2; return 2; }
  command -v taskkill.exe >/dev/null 2>&1 || { echo '走らなかった（Windows の taskkill.exe が無い）' >&2; return 2; }
  server_dir="$work/server"; collector_dir="$work/collector"
  mkdir -p "$server_dir" "$collector_dir"
  extract_zip "$server_zip" "$server_dir" || { echo 'zip を入れられない（サーバ）' >&2; return 2; }
  extract_zip "$collector_zip" "$collector_dir" || { echo 'zip を入れられない（収集アプリ）' >&2; return 2; }
  collector=$(find_exe 'ashiato-collector-windows.exe' "$collector_dir")
  [[ -n "$collector" ]] || { echo '落ちた（収集アプリの exe が無い）' >&2; return 1; }

  # 同じ名前の別プロセスを別の置き場から起こし、試験後も生きていることを控える。
  # 置き場が同じだと同じロックを取り合い、試験の収集アプリが断られる。置き場と端末の名前を分ける
  other_exe="$work/other/ashiato-collector-windows.exe"
  mkdir -p "${other_exe%/*}" "$work/other-state"; cp "$collector" "$other_exe"
  powershell.exe -NoProfile -NonInteractive -Command \
    "\$env:ASHIATO_STATE_DIR = '$(ps_quote "$(native_path "$work/other-state")")'; \$env:ASHIATO_DEVICE_ID = 'runtime-other'; (Start-Process -FilePath '$(ps_quote "$(native_path "$other_exe")")' -ArgumentList '--collect' -PassThru).Id" >"$work/other.pid"
  other_pid=$(tr -d '\r\n' <"$work/other.pid")
  [[ "$other_pid" =~ ^[0-9]+$ ]] || { fail_scenario "$scenario_pid"; return 1; }

  state_dir=${ASHIATO_CRASH_RESTART_STATE_DIR:-}
  # 既定は 250 件。1 束（200 件）より多く、起動の直後と 5 分後の 2 契機（400 件）で必ず送り切れる数にする。
  # 400 件だと、最初の束がサーバに入ってから収集アプリが受理を書く前に強制終了したとき、置き場に 400 件と足した 12 件が
  # 残り、2 契機で送り切れずに待ちの 420 秒を過ぎる（2026-12-22 run 51000111771: 414 件のうち 14 件が未送信のまま）
  backlog_rows=${ASHIATO_CRASH_RESTART_BACKLOG_ROWS:-250}
  [[ "$backlog_rows" =~ ^[0-9]+$ && "$backlog_rows" -le 400 ]] || {
    echo '走らなかった（場面ごとの未送信が 400 件を超える）' >&2
    return 2
  }
  # 場面 1 と 5 分後の場面も、場面 2 と同じく複数の束（1 束 200 件まで）になる件数を積み、最初の束が入り始めた所で
  # 止める。1 束に収まる件数だと、止めた時点で全部入り終わっていても区別できない（review/code.md R11）
  seed_backlog "$state_dir" "$backlog_rows" replace "$backlog_rows" || { echo '走らなかった（未送信を積むための試験用控えが無い）' >&2; return 2; }
  before=$(outbox_ids "$state_dir") || { echo '走らなかった（未送信の識別子を控えられない）' >&2; return 2; }
  [[ -n "$before" ]] || { echo '走らなかった（未送信の識別子を控えられない）' >&2; return 2; }
  local rows_before

  # (1) 送信中の収集アプリを PID で終了し、25 秒後に起こす。断らずに見回りを続け、記録が欠けずに届く
  echo "== 場面: $scenario_fast"
  # 基準の行数は起こす前に数える（起こした後だと、最初の束が先に入ると増えなくなる。review/code.md R16）
  rows_before=$(db_row_count) || fail_scenario "$scenario_fast（DB を読めない）"
  owned_pid=$(start_collector "$collector" "$work/collector-first.out")
  wait_for_rows_to_grow "$rows_before" || fail_scenario "$scenario_fast（送り始めない）"
  kill_owned_pid "$owned_pid" || fail_scenario "$scenario_fast（止められない）"
  if after=$(db_ids); then
    ids_remaining "$before" "$after" || skip_scenario "$scenario_fast: 止めた時点で控えが全部 DB にあった"
  else
    fail_scenario "$scenario_fast（DB を読めない）"
  fi
  sleep "$fast_restart_wait_s"
  seed_backlog "$state_dir" "$backlog_rows" append || fail_scenario "$scenario_fast（積めない）"
  before=$(printf '%s\n%s\n' "$before" "$(outbox_ids "$state_dir")")
  owned_pid=$(start_collector "$collector" "$work/collector-fast-restart.out")
  status=refused
  collector_alive_after_start "$owned_pid" && status=started
  collector_started_ok "$status" || fail_scenario "$scenario_fast（起こした収集アプリが断った）"
  # 送る契機は起動の直後と 5 分ごと。強制終了の後は起動の直後の 1 回で送りきれないことがあるので、5 分の契機を 1 回含めて待つ
  wait_for_ids "$before" 420 || true
  after=$(db_ids) || fail_scenario "$scenario_fast（DB を読めない）"
  duplicate=$(db_duplicates) || fail_scenario "$scenario_fast（DB を読めない）"
  collector_restart_ok "$(effective_before "$before" "$after")" "$after" "$duplicate" 0 0 ||
    fail_scenario "$scenario_fast（欠けか重複。$(missing_summary "$before" "$after" "$duplicate" "$state_dir")）"
  kill_owned_pid "$owned_pid" || true

  # (1') 5 分おいて起こす。止まっていた期間の記録が 1 件残る
  echo "== 場面: $scenario_late"
  seed_backlog "$state_dir" "$backlog_rows" replace "$backlog_rows" || fail_scenario "$scenario_late（積めない）"
  before=$(outbox_ids "$state_dir") || fail_scenario "$scenario_late（控えられない）"
  rows_before=$(db_row_count) || fail_scenario "$scenario_late（DB を読めない）"
  owned_pid=$(start_collector "$collector" "$work/collector-second.out")
  wait_for_rows_to_grow "$rows_before" || fail_scenario "$scenario_late（送り始めない）"
  kill_owned_pid "$owned_pid" || fail_scenario "$scenario_late（止められない）"
  if after=$(db_ids); then
    ids_remaining "$before" "$after" || skip_scenario "$scenario_late: 止めた時点で控えが全部 DB にあった"
  else
    fail_scenario "$scenario_late（DB を読めない）"
  fi
  sleep "$late_restart_wait_s"
  seed_backlog "$state_dir" "$backlog_rows" append || fail_scenario "$scenario_late（積めない）"
  before=$(printf '%s\n%s\n' "$before" "$(outbox_ids "$state_dir")")
  local restarted_at
  restarted_at=$(db_now) || fail_scenario "$scenario_late（DB を読めない）"
  owned_pid=$(start_collector "$collector" "$work/collector-late-restart.out")
  # 残りの束は起動の直後と 5 分後の 2 契機で送る（場面 1 と同じ待ち）
  wait_for_ids "$before" 420 || true
  wait_for_downtime "$restarted_at" || true
  after_late=$(db_ids) || fail_scenario "$scenario_late（DB を読めない）"
  duplicate=$(db_duplicates) || fail_scenario "$scenario_late（DB を読めない）"
  downtime=$(db_downtime "$restarted_at") || fail_scenario "$scenario_late（DB を読めない）"
  collector_restart_ok "$(effective_before "$before" "$after_late")" "$after_late" "$duplicate" "$(downtime_ok "$downtime" && echo 1 || echo 0)" 1 \
    || fail_scenario "$scenario_late（欠けか重複か止まっていた期間が無い: downtime=$downtime。$(missing_summary "$before" "$after_late" "$duplicate" "$state_dir")）"
  kill_owned_pid "$owned_pid" || true

  # (2) 取り込み中のサーバをサービスの PID で終了し、サービスを起こし直す。
  # 収集アプリは 1 回の送る契機で 1 束（200 件まで）しか送らないので、複数の束になる件数を積んで、
  # 最初の束が入り始めた所で止める
  echo "== 場面: $scenario_server"
  seed_backlog "$state_dir" "$backlog_rows" replace "$backlog_rows" || fail_scenario "$scenario_server（積めない）"
  before=$(outbox_ids "$state_dir") || fail_scenario "$scenario_server（控えられない）"
  # 基準の行数は起こす前に数える（起こした後だと、最初の束が先に入ると増えなくなる）
  rows_before=$(db_row_count) || fail_scenario "$scenario_server（DB を読めない）"
  owned_pid=$(start_collector "$collector" "$work/collector-server.out")
  if wait_for_rows_to_grow "$rows_before"; then
    server_pid=$(service_pid)
    if [[ "$server_pid" =~ ^[0-9]+$ && "$server_pid" != 0 ]]; then
      kill_owned_pid "$server_pid" || fail_scenario "$scenario_server（止められない）"
      sleep 3
      # サーバは止まっているか起き直した直後で、次の送る契機（5 分後）はまだ来ていない
      if after=$(db_ids); then
        ids_remaining "$before" "$after" || skip_scenario "$scenario_server: 止めた時点で控えが全部 DB にあった"
      else
        fail_scenario "$scenario_server（DB を読めない）"
      fi
      service_running_after_start || fail_scenario "$scenario_server（起こし直せない）"
    else
      fail_scenario "$scenario_server（サーバの PID が無い）"
    fi
  else
    fail_scenario "$scenario_server（送り始めない）"
  fi
  # 収集アプリは動いたまま。残りの束と断られた束は次の送る契機（5 分ごと）で 1 束ずつ送る。止めた束の
  # 送り直しと残りの束で 2 契機かかりうる。動いている収集アプリの置き場には書き足さない
  wait_for_ids "$before" 720 || true
  after=$(db_ids) || fail_scenario "$scenario_server（DB を読めない）"
  duplicate=$(db_duplicates) || fail_scenario "$scenario_server（DB を読めない）"
  server_restart_ok "$(effective_before "$before" "$after")" "$after" "$duplicate" ||
    fail_scenario "$scenario_server（欠けか重複。$(missing_summary "$before" "$after" "$duplicate" "$state_dir")）"
  kill_owned_pid "$owned_pid" || true

  # (3) サーバを止め、7 時間前に積んだ未送信を置いて起こす。送れない通知を出した覚えが残る
  echo "== 場面: $scenario_notice"
  # サーバのサービスには回復（10 秒後に起こし直す。自分で止まったときも効く failureflag）があり、止めても
  # 起き直すことがある（2026-12-22 run 50898552712: 止めた後に収集アプリが送れていた）。場面の間は無効にして止める
  sc.exe config ashiato-server start= disabled >/dev/null || fail_scenario "$scenario_notice（サーバを無効にできない）"
  sc.exe stop ashiato-server >/dev/null || true
  for _ in $(seq 1 60); do sc.exe query ashiato-server | tr -d '\r' | grep -q 'STOPPED' && break; sleep 1; done
  sc.exe query ashiato-server | tr -d '\r' | grep -q 'STOPPED' || fail_scenario "$scenario_notice（サーバが止まらない）"
  rm -f "$state_dir/unsent-notice.json"
  seed_backlog "$state_dir" "$backlog_rows" || fail_scenario "$scenario_notice（積めない）"
  age_enqueue_ledger "$state_dir" || fail_scenario "$scenario_notice（控えを古くできない）"
  local notice_pid
  notice_pid=$(start_collector "$collector" "$work/collector-notice.out") || fail_scenario "$scenario_notice（起こせない）"
  wait_for_notice "$state_dir/unsent-notice.json" || {
    fail_scenario "$scenario_notice（通知を出した覚えが無い）"
    if process_alive "$notice_pid"; then echo '収集アプリ: 動いている' >&2; else echo '収集アプリ: 止まっている' >&2; fi
    grep -hE 'unsent_notice|send|refused|already' "$state_dir/collector.log" 2>/dev/null | tail -n 10 >&2 || true
  }
  # 場面の間にサーバが起き直していないか（起き直していれば送れてしまい、通知の判定が意味を持たない）
  sc.exe query ashiato-server | tr -d '\r' | grep -q 'STOPPED' || fail_scenario "$scenario_notice（場面の間にサーバが起き直した）"
  kill_owned_pid "$notice_pid" || true
  sc.exe config ashiato-server start= auto >/dev/null || true
  service_running_after_start || true

  echo "== 場面: $scenario_pid"
  other_state=alive
  process_alive "$other_pid" || other_state=gone
  other_process_ok stopped "$other_state" || fail_scenario "$scenario_pid"
  if ! MSYS_NO_PATHCONV=1 taskkill.exe /F /PID "$other_pid" >/dev/null 2>&1; then :; fi
  # 落ちたときに原因を追えるよう、収集アプリのログの末尾を残す（件数と種別だけの行。D10）
  # （>&2 を先に書く。2>/dev/null を先に書くと、標準出力も捨てた先へ向く）
  [[ "$rc" == 0 ]] || tail -n 40 "$state_dir/collector.log" >&2 2>/dev/null || true
  return "$rc"
}

self_test() (
  local self_work fake_bin calls rc
  self_work=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-crash-restart-self.XXXXXX")
  trap 'rm -rf "$self_work"' EXIT
  fake_bin="$self_work/bin"; calls="$self_work/calls"
  mkdir -p "$fake_bin"; : >"$calls"
  cat >"$fake_bin/taskkill.exe" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"${CRASH_RESTART_CALLS:?}"
exit 0
EOF
  chmod +x "$fake_bin/taskkill.exe"
  echo '== Scenario: 送信の最中に PC の収集アプリを強制終了し、すぐ起こしても記録が続く'
  collector_restart_ok $'a\nb\nc' $'a\nb\nc\nd' 0 0 0 || return 1
  if collector_restart_ok $'a\nb\nc' $'a\nb' 0 0 0; then return 1; fi
  if collector_restart_ok $'a\nb\nc' $'a\nb\nc' 1 0 0; then return 1; fi
  echo '== Scenario: 数分おいて起こしても記録が続き、止まっていた期間が残る'
  collector_restart_ok $'a\nb\nc' $'a\nb\nc\nd' 0 1 1 || return 1
  if collector_restart_ok $'a\nb\nc' $'a\nb\nc\nd' 0 0 1; then return 1; fi
  # 止まっていた期間はちょうど 1 件（review/code.md R11）
  downtime_ok 1 || return 1
  for n in 0 2 '' x; do if downtime_ok "$n"; then echo "NG: 止まっていた期間 '$n' 件を通した" >&2; return 1; fi; done
  # 本人の決めた値（Q12・D10）: 25 秒・5 分・7 時間（review/code.md R10）
  [[ "$fast_restart_wait_s" == 25 && "$late_restart_wait_s" == 300 && "$notice_age_hours" == 7 ]] \
    || { echo "NG: 待ちの値が本人の決めた値と違う（$fast_restart_wait_s・$late_restart_wait_s・$notice_age_hours）" >&2; return 1; }
  local body
  body=$(declare -f run_windows age_enqueue_ledger)
  grep -Fq 'sleep "$fast_restart_wait_s"' <<<"$body" && grep -Fq 'sleep "$late_restart_wait_s"' <<<"$body" \
    && grep -Fq 'AddHours(-$notice_age_hours)' <<<"$body" \
    || { echo 'NG: 本体が待ちの値を使っていない' >&2; return 1; }
  if grep -Eq 'sleep +[0-9]{2,}|AddHours\(-[0-9]' <<<"$body"; then echo 'NG: 本体に待ちの値が直に書いてある' >&2; return 1; fi
  # 場面 1・5 分後・場面 2 は、起こす前に基準の行数を数え、止めた時点で控えが残ることを確かめる（review/code.md R11・R16）
  [[ "$(grep -c 'wait_for_rows_to_grow "$rows_before"' <<<"$body")" == 3 ]] || { echo 'NG: 起こす前の基準で待たない場面がある' >&2; return 1; }
  if grep -q 'wait_for_rows_to_grow "$(db_row_count)"' <<<"$body"; then echo 'NG: 起こした後に基準を数えている' >&2; return 1; fi
  [[ "$(grep -c 'ids_remaining "$before" "$after"' <<<"$body")" == 3 ]] || { echo 'NG: 止めた時点の控えを見ない場面がある' >&2; return 1; }
  echo '== Scenario: 取り込みの最中にサーバを強制終了して起こし直しても、欠けも重複も無く届く'
  server_restart_ok $'a\nb\nc' $'a\nb\nc' 0 || return 1
  if server_restart_ok $'a\nb\nc' $'a\nb\nc' 1; then return 1; fi
  if server_restart_ok $'a\nb\nc' $'a\nb' 0; then return 1; fi
  # 識別子で DB に無くても、同じ内容（event_time と raw）が DB にあれば欠けに数えない。内容でも無ければ欠けに数える
  work=$self_work
  printf '%s\n' '{"id":"a","event_time":"2026-12-21T00:00:01.000Z","raw":"{\"kind\":\"x\"}"}' '{"id":"b","event_time":"2026-12-21T00:00:02.000Z","raw":"{\"kind\":\"y\"}"}' >"$work/outbox-seen.jsonl"
  db_query() { [[ "$1" == *"$(printf '%s' '{"kind":"x"}' | md5sum | cut -d' ' -f1)"* ]] && echo 1 || echo 0; }
  [[ "$(unmatched_ids $'a\nb\nc' $'c')" == b ]] || return 1
  # 外部識別子を持つ記録: 同じ外部識別子の、同じか新しい版が DB にあれば欠けでない。古い版しか無ければ欠け
  printf '%s\n' '{"id":"d","event_time":"2026-12-21T00:00:03.000Z","raw":"{\"kind\":\"visit\"}","logical_source":"c02-browser-history","external_id":"v1:visit:ab","source_updated_at":"2026-12-21T00:00:05Z"}' >>"$work/outbox-seen.jsonl"
  [[ "$(external_key d)" == $'c02-browser-history\tv1:visit:ab\t2026-12-21T00:00:05Z' ]] || return 1
  [[ "$(content_key d; external_key d)" != *$'\r'* ]] || return 1
  if external_key a >/dev/null; then return 1; fi
  [[ "$(db_query() { case "$1" in *external_id*">= '2026-12-21T00:00:05Z'"*) echo 1 ;; *) echo 0 ;; esac; }; unmatched_ids $'d\nc' $'c' 2>/dev/null)" == '' ]] || return 1
  [[ "$(db_query() { echo 0; }; unmatched_ids $'d\nc' $'c' 2>/dev/null)" == d ]] || return 1
  # 鍵の行が CRLF で返っても（Windows の Python）、同じ内容があれば欠けに数えない（review/code.md R32）
  [[ "$(content_key() { printf '2026-12-21T00:00:01.000Z\t%s\r\n' "$(printf '%s' '{"kind":"x"}' | md5sum | cut -d' ' -f1)"; }
        db_query() { [[ "$1" == *"md5(raw) = '$(printf '%s' '{"kind":"x"}' | md5sum | cut -d' ' -f1)'"* ]] && echo 1 || echo 0; }
        unmatched_ids $'a\nc' $'c')" == '' ]] || { echo 'NG: CRLF の鍵で照合が外れる' >&2; return 1; }
  server_restart_ok "$(effective_before $'a\nc' $'c')" $'c' 0 || return 1
  if server_restart_ok "$(effective_before $'a\nb\nc' $'c')" $'c' 0; then return 1; fi
  # 無い記録を「未送信で置き場にある」と「どこにも無い」に分けて出す
  mkdir -p "$self_work/left" && printf '%s\n' '{"id":"b"}' >"$self_work/left/outbox.jsonl"
  printf '%s\n' '{"id":"e","event_time":"2026-12-21T00:00:04.000Z","raw":"{\"kind\":\"z\"}"}' >>"$work/outbox-seen.jsonl"
  missing_summary $'a\nb\nc\ne' $'c' 0 "$self_work/left" 2>/dev/null | grep -Fq '内容でも無い=2（うち未送信で置き場にある=1・どこにも無い=1）' \
    || { echo 'NG: 未送信とどこにも無い記録を分けていない' >&2; return 1; }
  # 既定の件数は、1 束より多く、2 契機で送り切れる
  grep -Fq 'ASHIATO_CRASH_RESTART_BACKLOG_ROWS:-250' <<<"$body" || { echo 'NG: 既定の件数が 2 契機で送り切れない' >&2; return 1; }
  # 止めた時点で控えが全部 DB にあれば、取り込みの最中に止めていない
  ids_remaining $'a\nb\nc' $'a\nc' || return 1
  if ids_remaining $'a\nb' $'a\nb\nc'; then return 1; fi
  # 件数を指定すると雛形を繰り返して積む。識別子と本文は重ならず、時刻は過去
  printf '%s\n' '{"id":"t1"}' '{"id":"t2"}' >"$self_work/template.jsonl"
  ASHIATO_CRASH_RESTART_BACKLOG_TEMPLATE="$self_work/template.jsonl" seed_backlog "$self_work/state" 400 replace 400 || return 1
  python3 - "$self_work/state/outbox.jsonl" <<'PY' || return 1
import json, sys
from datetime import datetime, timezone
rows = [json.loads(l) for l in open(sys.argv[1], encoding="utf-8")]
assert len(rows) == 400, len(rows)
assert len({r["id"] for r in rows}) == 400 and len({r["raw"] for r in rows}) == 400
now = datetime.now(timezone.utc)
assert all(datetime.fromisoformat(r["event_time"].replace("Z", "+00:00")) < now for r in rows)
PY
  echo '== Scenario: サーバが止まったまま未送信が 6 時間を超えると、PC が届いていないことを知らせる'
  # 通知を出した覚え（unsent-notice.json の notified_at）があれば通り、無い・空・null なら落ちる
  printf '%s\n' '{"notified_at":"2026-12-22T00:00:00Z"}' >"$self_work/unsent-notice.json"
  notification_ok "$self_work/unsent-notice.json" || return 1
  printf '%s\n' '{"notified_at":null}' >"$self_work/unsent-notice.json"
  if notification_ok "$self_work/unsent-notice.json"; then return 1; fi
  : >"$self_work/unsent-notice.json"
  if notification_ok "$self_work/unsent-notice.json"; then return 1; fi
  if notification_ok "$self_work/absent.json"; then return 1; fi
  echo '== Scenario: 強制終了は、試験が起こしたプロセスにだけ向く'
  collector_started_ok started || return 1
  if collector_started_ok refused; then return 1; fi
  other_process_ok stopped alive || return 1
  if other_process_ok stopped gone; then return 1; fi
  CRASH_RESTART_CALLS="$calls" PATH="$fake_bin:$PATH" kill_owned_pid 123 || return 1
  grep -Fxq '/F /PID 123' "$calls" || return 1
  if grep -q '/IM' "$calls"; then return 1; fi
  # 本体はプロセスの名前で終了させない。入口は本番の守りを最初に呼ぶ（review/code.md R10）
  body=$(declare -f run_windows kill_owned_pid cleanup)
  if grep -Eiq 'taskkill(\.exe)?[^|;]*/IM|Stop-Process[^|;]*-Name' <<<"$body"; then echo 'NG: 名前で終了させる行がある' >&2; return 1; fi
  local first
  first=$(grep -nE 'runtime_guard|extract_zip|sc\.exe|start_collector|taskkill' <<<"$(declare -f run_windows)" | head -n 1)
  [[ "$first" == *'runtime_guard || return'* ]] || { echo "NG: 入口で本番の守りを最初に呼んでいない（$first）" >&2; return 1; }
  echo 'OK: crash-restart self-test'
)

rc=0
if [[ "${1:-}" == --self-test ]]; then
  [[ $# == 1 ]] || usage
  self_test || rc=$?
elif [[ $# == 2 ]]; then
  run_windows "$1" "$2" || rc=$?
else
  usage
fi
[[ "${1:-}" == --self-test ]] && exit "$rc"
"$xfail" apply "$test_name" "$rc"
