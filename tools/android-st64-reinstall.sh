#!/usr/bin/env bash
# ST64: debug 鍵の携帯を、追いつきを確かめてから正式鍵の携帯へ入れ直す予行。
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
serial="${ANDROID_SERIAL:-emulator-5554}"
pkg=dev.ashiato.collector
runner=dev.ashiato.collector.test/androidx.test.runner.AndroidJUnitRunner
work=""
started=0
srv_pid=""

die() { echo "error: $*" >&2; exit 1; }
# エミュレータの起動と待ちは CH10 の共有の部品（端末が現れない・起動の途中で終わる経路で無期限に待たない）
# shellcheck source=tools/emulator-start.sh
. "$root/tools/emulator-start.sh"
cleanup() {
  if [[ "$started" == 1 ]]; then
    timeout "${ASHIATO_ADB_CALL_TIMEOUT:-10}" adb -s "$serial" emu kill >/dev/null 2>&1 || true
    emu_stop_own
  fi
  if [[ -n "$srv_pid" ]]; then kill "$srv_pid" 2>/dev/null || true; fi
  [[ -z "$work" ]] || rm -rf "$work"
}
trap cleanup EXIT

self_test() {
  local output required missing
  output=$(cat <<'EOF'
== last-received: 追いついた
== Scenario: 鍵の違う版は、上書きでは入らない
== Scenario: 携帯は追いついたことを確かめてから入れ直すと、記録が届き続ける
位置間隔_ms=60000
送信間隔_ms=300000
EOF
)
  required=("追いついた" "鍵の違う版は、上書きでは入らない" "携帯は追いついたことを確かめてから入れ直すと、記録が届き続ける" "位置間隔_ms=60000" "送信間隔_ms=300000")
  for item in "${required[@]}"; do
    grep -Fq -- "$item" <<<"$output" || die "self-test の印が無い: $item"
  done
  missing="${output//$'== Scenario: 鍵の違う版は、上書きでは入らない'/}"
  local all_present=1
  for item in "${required[@]}"; do
    if ! grep -Fq -- "$item" <<<"$missing"; then all_present=0; break; fi
  done
  if [[ "$all_present" == 1 ]]; then
    die 'self-test の欠落検知に失敗'
  fi
  for needle in 'adb install -r' 'adb uninstall' 'emu geo fix' 'last-received' 'android-media-fixtures.sh' 'GET_USAGE_STATS' 'measure_intervals' 'hold_position' 'wait_drained' 'duplicate_groups' 'caught_up_devices' 'judge_overwrite_refused "$overwrite_rc"'; do
    grep -Fq -- "$needle" "$0" || die "self-test の台本に $needle が無い"
  done
  # 実地の判定そのものを試す（閾値・重なり・追いついた端末の読み方。review/code.md R8）
  expect_pass() { ( "$@" ) >/dev/null 2>&1 || die "self-test: 通るはずの判定が落ちた: $*"; }
  expect_fail() { if ( "$@" ) >/dev/null 2>&1; then die "self-test: 落ちるはずの判定が通った: $*"; fi; }
  expect_pass judge_intervals 5 60 300
  expect_pass judge_intervals 3 120 600
  expect_fail judge_intervals 2 60 300
  expect_fail judge_intervals '' 60 300
  expect_fail judge_intervals 5 121 300
  expect_fail judge_intervals 5 60 601
  expect_fail judge_intervals 5 '' 300
  [[ "$(judge_intervals 5 60 199 2>/dev/null)" == $'位置間隔_ms=60000\n送信間隔_ms=199000' ]] || die 'self-test: 間隔の出力の形が違う'
  expect_pass judge_overwrite_refused 1 'Failure [INSTALL_FAILED_UPDATE_INCOMPATIBLE: Existing package dev.ashiato.collector signatures do not match newer version; ignoring!]'
  expect_fail judge_overwrite_refused 0 'Success'
  expect_fail judge_overwrite_refused 1 'Failure [INSTALL_FAILED_VERSION_DOWNGRADE]'
  expect_fail judge_overwrite_refused 1 'Failure [INSTALL_FAILED_INSUFFICIENT_STORAGE]'
  # 送りの合間（5 分ごとの送りの間の 90 秒・4 分）を送り切りと取り違えない（review/code.md R36）
  expect_fail judge_drained 300 90 "$(drain_idle_seconds)"
  expect_fail judge_drained 300 240 "$(drain_idle_seconds)"
  expect_pass judge_drained 400 360 "$(drain_idle_seconds)"
  expect_fail judge_drained 90 400 "$(drain_idle_seconds)"
  expect_pass judge_after_reinstall 0 2 2
  expect_fail judge_after_reinstall 1 2 2
  expect_fail judge_after_reinstall 0 2 3
  local report
  report=$'{"kind":"status","device_id":"a","status":"追いついた"}\n{"kind":"status","device_id":"b","status":"まだ"}\n{"kind":"status","device_id":"c","status":"まだ（断った記録が残っている）"}\n{"kind":"record","device_id":"d","status":"追いついた"}'
  [[ "$(caught_up_devices "$report")" == a ]] || die 'self-test: 追いついた端末の読み方が違う'
  [[ "$(new_caught_up_device $'x\ny' "$report")" == a ]] || die 'self-test: 入れ直した後の端末を選べない'
  expect_fail new_caught_up_device $'a\nx' "$report"
  expect_fail new_caught_up_device x ''
  echo OK
}

start_emulator() {
  if [[ "$(timeout "${ASHIATO_ADB_CALL_TIMEOUT:-10}" adb -s "$serial" get-state 2>/dev/null || true)" == device ]]; then return; fi
  local avd="${AVD:-ashiato-api35}" image='system-images;android-35;google_apis;x86_64'
  if ! avdmanager list avd -c 2>/dev/null | grep -qx "$avd"; then
    echo no | avdmanager create avd -n "$avd" -k "$image" -d pixel_6 >/dev/null
  fi
  emu_check_env || exit 1
  emu_check_kvm || exit 1
  EMU_LOG="${work:-${TMPDIR:-/tmp}}/emulator.log"
  emu_start "$avd" -no-window -gpu swiftshader_indirect -noaudio -no-boot-anim -no-snapshot
  started=1
  emu_wait_device "$serial" || exit 1
  emu_wait_boot "$serial" || exit 1
}

# 既定は試験だけの値。サーバは 16 文字未満の API_TOKEN で起動しない（CI は .env を持たない）
api_token="${ASHIATO_API_TOKEN:-${API_TOKEN:-st64-reinstall-test-token}}"

build_apks() {
  local old_version new_version user_id
  old_version="$($root/tools/release/version.sh source)"
  new_version="$($root/tools/release/version.sh major).1.0"
  user_id="${ASHIATO_USER_ID:-00000000-0000-0000-0000-000000000000}"
  (cd "$root/collector-android" && ASHIATO_BUILD_VERSION="$old_version" ./gradlew --no-daemon --no-build-cache --no-configuration-cache -q \
    -Pashiato.baseUrl=http://127.0.0.1:18787 -Pashiato.apiToken="$api_token" -Pashiato.userId="$user_id" :app:assembleDebug)
  cp "$root/collector-android/app/build/outputs/apk/debug/app-debug.apk" "$work/debug.apk"
  (cd "$root/collector-android" && ASHIATO_BUILD_VERSION="$new_version" ./gradlew --no-daemon --no-build-cache --no-configuration-cache -q \
    -Pashiato.baseUrl=http://127.0.0.1:18787 -Pashiato.apiToken="$api_token" -Pashiato.userId="$user_id" :app:assembleRelease)
  # 使い捨ての keystore の合言葉は実行のたびに作る（字面で書くと check-db-secret.sh の型に当たる。review/code.md R33）
  local unsigned="$root/collector-android/app/build/outputs/apk/release/app-release.apk" password
  password="$(openssl rand -hex 16)" || die 'keystore の合言葉を作れない'
  keytool -J-Duser.language=en -J-Duser.country=US -genkeypair -noprompt -keystore "$work/official.jks" \
    -storepass "$password" -keypass "$password" -alias st64 -keyalg RSA -keysize 2048 -validity 1 \
    -dname 'CN=ST64 rehearsal' >/dev/null 2>&1
  "$(. "$root/tools/release/android-tools.sh"; android_tool apksigner)" sign --ks "$work/official.jks" \
    --ks-pass "pass:$password" --key-pass "pass:$password" --ks-key-alias st64 --out "$work/official.apk" "$unsigned" >/dev/null
}

server_bin() {
  local server="${ASHIATO_SERVER_BIN:-}"
  if [[ -z "$server" ]]; then server="$(command -v ashiato-server || true)"; fi
  if [[ -z "$server" ]]; then
    (cd "$root" && cargo build -q -p ashiato-server --bin ashiato-server)
    server="$root/target/debug/ashiato-server"
  fi
  [[ -x "$server" ]] || die 'ashiato-server が無い（ASHIATO_SERVER_BIN または PATH で指定する）'
  printf '%s\n' "$server"
}

# 端末の 127.0.0.1:18787 を、手元のサーバ（BIND）へ繋ぐ。移行はサーバが当てないのでここで当てる（使い捨ての DB）
start_server() {
  local server bind
  server="$(server_bin)"
  bind="${BIND:?BIND（手元のサーバの待ち受け）が無い}"
  [[ -n "${DATABASE_OWNER_URL:-}" ]] || die 'DATABASE_OWNER_URL が無い'
  MIGRATE_BACKUP=off DATABASE_OWNER_URL="$DATABASE_OWNER_URL" "$server" migrate >/dev/null
  ASHIATO_BACKUP=off API_TOKEN="$api_token" \
    env -u POSTGRES_PASSWORD -u OWNER_DB_PASSWORD -u DATABASE_OWNER_URL "$server" >"$work/server.log" 2>&1 &
  srv_pid=$!
  # timing-ok: 60 回 × 1 秒で、混雑時に長くなる側へだけ外れる起動待ち
  for _ in $(seq 1 60); do curl -sf "http://$bind/healthz" >/dev/null && break; sleep 1; done
  curl -sf "http://$bind/healthz" >/dev/null || { tail -20 "$work/server.log" >&2; die '手元のサーバが起動しない'; }
  adb -s "$serial" reverse tcp:18787 "tcp:${bind##*:}" >/dev/null
}

last_received() {
  local server
  server="$(server_bin)"
  [[ -n "${DATABASE_OWNER_URL:-}" ]] || die 'DATABASE_OWNER_URL が無い'
  DATABASE_OWNER_URL="$DATABASE_OWNER_URL" "$server" last-received --now "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
}

# 所有者の資格で SQL を 1 本流す（読むだけ。値は 1 行 1 値の素の文字）
sql() {
  if command -v psql >/dev/null 2>&1; then
    psql "$DATABASE_OWNER_URL" -Atq -c "$1"
  else
    # psql の無い手元は、compose の db の中の psql で読む（コンテナの中の port は 5432）
    (cd "$root" && docker compose exec -T db psql "$(sed -E 's#(@[^:/]+):[0-9]+/#\1:5432/#' <<<"$DATABASE_OWNER_URL")" -Atq -c "$1")
  fi
}

# 判定が `追いついた` の端末の識別子（1 行 1 件）
caught_up_devices() {
  jq -r 'select(.kind=="status" and .status=="追いついた") | .device_id // empty' <<<"$1"
}

# 位置の取る間隔・送る間隔（P23）。止まっている間（geo fix は 1 回だけ）の記録で測り、外れたら D10 の前提が崩れた印として落ちる。
# 取る間隔: 同じ端末の位置の記録の event_time の隣どうしの差の最大（1 分から 2 分を越えて開けば外れ）
# 送る間隔: 記録を作ってからサーバに届くまでの最大（5 分ごとの送りが 10 分を越えて遅れたら外れ）
measure_intervals() {
  local device="$1" since="$2" row count max_gap_s max_lag_s
  row="$(sql "SELECT count(*), coalesce(round(max(gap)),-1), coalesce(round(max(send_lag)),-1) FROM (
      SELECT extract(epoch FROM event_time - lag(event_time) OVER (ORDER BY event_time)) AS gap,
             extract(epoch FROM ingest_time - event_time) AS send_lag
        FROM core.event WHERE logical_source='c01-location' AND device_id='$device' AND event_time >= '$since') t")"
  IFS='|' read -r count max_gap_s max_lag_s <<<"$row"
  if ! [[ "$count" =~ ^[0-9]+$ && "$count" -ge 3 ]]; then
    echo '== 手がかり: 届いた位置の event_time と ingest_time' >&2
    sql "SELECT event_time, ingest_time FROM core.event WHERE logical_source='c01-location' AND device_id='$device' AND event_time >= '$since' ORDER BY event_time" >&2 || true
    diag
  fi
  judge_intervals "$count" "$max_gap_s" "$max_lag_s"
}

# 測った値の判定（純粋。--self-test が閾値を越えた値を食わせて落ちることを見る。review/code.md R8）
judge_intervals() {
  local count="$1" max_gap_s="$2" max_lag_s="$3"
  [[ "$count" =~ ^[0-9]+$ && "$count" -ge 3 ]] || die "位置の記録が $count 件しか無く、間隔を測れない（取る間隔が 1 分から外れた疑い。D10 の前提 P23 が崩れた。上流へ返す）"
  [[ "$max_gap_s" =~ ^-?[0-9]+$ && "$max_lag_s" =~ ^-?[0-9]+$ ]] || die "間隔の測りの値が数でない: gap=$max_gap_s lag=$max_lag_s"
  echo "位置間隔_ms=$((max_gap_s * 1000))"
  echo "送信間隔_ms=$((max_lag_s * 1000))"
  (( max_gap_s <= 120 )) || die "位置を取る間隔が 1 分から外れた（最大 ${max_gap_s} 秒。止まっている間に位置が作られない）。D10 の前提 P23 が崩れた。上流へ返す"
  (( max_lag_s <= 600 )) || die "送りが 10 分を越えて遅れた（最大 ${max_lag_s} 秒）。D10 の前提 P23 が崩れた。上流へ返す"
}

# 上書きが断られた理由の判定（純粋。review/code.md R28）。版の下げ（INSTALL_FAILED_VERSION_DOWNGRADE）や
# 置き場の不足など、鍵の違い以外の理由で断られたときは Scenario「鍵の違う版は、上書きでは入らない」を満たさない
judge_overwrite_refused() {
  local rc="$1" out="$2"
  [[ "$rc" != 0 ]] || die '鍵の違う版が上書きで入った'
  grep -Fq 'INSTALL_FAILED_UPDATE_INCOMPATIBLE' <<<"$out" ||
    die "上書きは断られたが、理由が鍵の違い（INSTALL_FAILED_UPDATE_INCOMPATIBLE）でない: $(tr '\n' ' ' <<<"$out")"
  echo '上書きの拒否: INSTALL_FAILED_UPDATE_INCOMPATIBLE'
}

# 入れ直した後の判定（純粋。review/code.md R8）
judge_after_reinstall() {
  local dup="$1" media_before="$2" media_after="$3"
  [[ "$dup" == 0 ]] || die "入れ直した後に同じ内容の記録が重なった（$dup 組）。P11・P12 が外れた。上流へ返す"
  (( media_after == media_before )) || die "入れ直した後に写真類の件数が増えた（$media_before → $media_after）。P11 が外れた。上流へ返す"
}

# 写真・画面の写し・画像・動画（P11）とアプリの利用（P12）の件数と、同じ内容（時刻と中身が同じ）の組の数
media_sources="'c01-photo','c01-screenshot','c01-image','c01-video'"
usage_sources="'c01-app-usage','c01-app-usage-rollup'"
count_events() { sql "SELECT count(*) FROM core.event WHERE logical_source IN ($1)"; }
duplicate_groups() {
  sql "SELECT count(*) FROM (SELECT 1 FROM core.event WHERE logical_source IN ($media_sources,$usage_sources)
        GROUP BY logical_source, event_time, payload::text HAVING count(*) > 1) t"
}

# 追いつかないときの手がかり（端末の記録の末尾・サーバの記録の末尾。秘密は出さない）
diag() {
  echo '== 手がかり: 端末の logcat（収集アプリ）' >&2
  adb -s "$serial" shell dumpsys activity activities 2>/dev/null | grep -m3 -i 'mResumedActivity\|topResumedActivity' >&2 || true
  adb -s "$serial" logcat -d 2>/dev/null | grep ' ashiato ' | tail -40 >&2 || true
  echo '== 手がかり: サーバの記録' >&2
  tail -20 "$work/server.log" >&2 || true
}

# 入口の権限の問い（位置・通知・写真・健康データ）は画面から答えられないので、載せている権限を先に許す。
# 許せないもの（特別な権限・この版に無いもの）は無視する —— 収集は許されたものだけで始まる
grant_permissions() {
  local perm
  while read -r perm; do
    adb -s "$serial" shell pm grant "$pkg" "$perm" </dev/null >/dev/null 2>&1 || true   # adb が read の入力を食わない様に
  done < <(adb -s "$serial" shell dumpsys package "$pkg" | tr -d '\r' \
    | sed -n 's/^ *\([A-Za-z0-9_.]*permission[A-Za-z0-9_.]*\)\(: granted=.*\)\{0,1\}$/\1/p' | sort -u)
}

# 止まっている間の位置を模す。エミュレータは geo fix を 1 回しか流さない（本物の端末の GPS は止まっていても毎秒報告する）ので、
# 同じ座標を 20 秒ごとに流し直す。取る間隔を 1 分に絞るのは収集アプリの仕事で、間隔の測りはそこを見る
hold_position() {
  local seconds="$1" lon="$2" lat="$3" waited=0
  while (( waited < seconds )); do
    adb -s "$serial" emu geo fix "$lon" "$lat" >/dev/null
    sleep 20
    waited=$((waited + 20))
  done
}

# 入れ直した直後の携帯は、アプリの利用を最大 30 日ぶん読み直して 200 件ずつ送る（P12）。位置の記録はその後ろに並ぶので、
# 件数が増えなくなる（送り切った）まで待ってから間隔を測る。止まっている間の位置は流し続ける
# 携帯は 5 分ごとに束をまとめて送るので、送りの合間（5 分）は読み直しが残っていても届かない。読み直す記録が
# 送りの 1 周期を越えて届かないことで送り切ったとみなす（90 秒では送りの合間を送り切りと取り違え、位置がアプリの
# 利用の後ろに詰まったまま測りの窓が始まった。review/code.md R36）
drain_idle_seconds() { printf '%s\n' "${ASHIATO_ST64_DRAIN_IDLE_SECONDS:-360}"; }
wait_drained() {
  local lon="$1" lat="$2" idle waited=0 need
  need="$(drain_idle_seconds)"
  while (( waited < 2400 )); do
    hold_position 30 "$lon" "$lat"
    waited=$((waited + 30))
    # 読み直す記録（写真類・アプリの利用）が最後に届いてからの秒数
    idle="$(sql "SELECT coalesce(round(extract(epoch FROM now() - max(ingest_time))), -1) FROM core.event
                  WHERE logical_source IN ($media_sources,$usage_sources)")"
    if judge_drained "$waited" "$idle" "$need"; then
      echo "== 送り切った: $(date -u +%H:%M:%SZ)（読み直した記録が ${idle} 秒届いていない。待った ${waited} 秒）"
      return 0
    fi
  done
  die '40 分待っても、読み直した記録を送り切らない'
}

# 送り切ったか（純粋。--self-test が送りの合間を送り切りと取り違えないことを見る。review/code.md R36）
judge_drained() {
  local waited="$1" idle="$2" need="$3"
  (( waited >= 120 && idle >= need ))
}

# 入れ直す前の端末に無い、`追いついた` の端末の識別子（純粋。1 件目だけ出す。無ければ落ちる）
new_caught_up_device() {
  local before_ids="$1" report="$2" id
  while read -r id; do
    [[ -n "$id" ]] || continue
    if ! grep -Fxq -- "$id" <<<"$before_ids"; then printf '%s\n' "$id"; return 0; fi
  done < <(caught_up_devices "$report")
  return 1
}

# 入れ直した後、別の端末の識別子が `追いついた` になるまで、上限つきで待つ（止まっている間の位置は流し続ける）。
# 判定の窓（作った時刻も届いた時刻も 10 分以内）は変えない。携帯は 5 分ごとの束で送り、入れ直した直後は読み直しの
# 後ろに位置が並ぶので、決まった秒数の後の 1 回の読みでは、送った最新の位置が窓を外れ、次の位置が次の束を待つ
# 合間に当たることがある（CI run 50346981814: 18:53:58 に作った位置が 19:04:08 の読みで 10 分を越え、18:59:52 以降の
# 位置は 19:04:48 の束を待っていた）。上限は wait_drained と同じ 40 分
wait_new_caught_up() {
  local before_ids="$1" lon="$2" lat="$3" waited=0 id
  while (( waited < 2400 )); do
    report="$(last_received)"
    if id="$(new_caught_up_device "$before_ids" "$report")"; then
      new_id="$id"
      echo "== 別の端末の識別子で追いついた: $(date -u +%H:%M:%SZ)（待った追加 ${waited} 秒）"
      return 0
    fi
    hold_position 30 "$lon" "$lat"
    waited=$((waited + 30))
  done
  return 1
}

rehearse() {
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-st64-reinstall.XXXXXX")"
  export ANDROID_SERIAL="$serial"
  start_emulator
  start_server
  build_apks
  adb -s "$serial" uninstall "$pkg" >/dev/null 2>&1 || true
  adb -s "$serial" install "$work/debug.apk" >/dev/null
  grant_permissions
  "$root/tools/android-media-fixtures.sh"
  adb -s "$serial" shell appops set "$pkg" GET_USAGE_STATS allow
  adb -s "$serial" shell am start -W -a android.settings.SETTINGS >/dev/null
  adb -s "$serial" shell input keyevent 3 >/dev/null
  adb -s "$serial" emu geo fix 139.7671 35.6812 >/dev/null
  adb -s "$serial" shell monkey -p "$pkg" 1 >/dev/null
  echo '== 位置・写真・アプリ利用を積んで送る'
  wait_drained 139.7671 35.6812
  local measure_from; measure_from="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  hold_position "${ASHIATO_ST64_WARMUP_SECONDS:-400}" 139.7671 35.6812
  local report before_ids debug_device media_before usage_before
  report="$(last_received)"
  before_ids="$(caught_up_devices "$report")"
  [[ -n "$before_ids" ]] || { printf '%s\n' "$report" >&2; diag; die 'debug 鍵の携帯が追いついていない'; }
  echo '== last-received: 追いついた'
  debug_device="$(head -1 <<<"$before_ids")"
  measure_intervals "$debug_device" "$measure_from"
  media_before="$(count_events "$media_sources")"
  usage_before="$(count_events "$usage_sources")"
  (( media_before + usage_before > 0 )) || die '写真もアプリの利用も届いていない（P11・P12 を数えられない）'
  echo "== 入れ直す前: 写真類=$media_before アプリ利用=$usage_before"
  echo '== Scenario: 鍵の違う版は、上書きでは入らない'
  local old_code
  old_code="$(adb -s "$serial" shell dumpsys package "$pkg" | sed -n 's/.*versionCode=\([0-9]*\).*/\1/p' | head -1)"
  [[ -n "$old_code" ]] || die '上書き前の versionCode が読めない'
  local overwrite_out overwrite_rc=0
  overwrite_out="$(adb -s "$serial" install -r "$work/official.apk" 2>&1)" || overwrite_rc=$?
  judge_overwrite_refused "$overwrite_rc" "$overwrite_out"
  [[ "$(adb -s "$serial" shell dumpsys package "$pkg" | sed -n 's/.*versionCode=\([0-9]*\).*/\1/p' | head -1)" == "$old_code" ]] \
    || die '上書き拒否後に旧版の versionCode が残っていない'
  adb -s "$serial" uninstall "$pkg" >/dev/null
  adb -s "$serial" install "$work/official.apk" >/dev/null
  grant_permissions
  adb -s "$serial" shell am force-stop "$pkg"
  adb -s "$serial" shell monkey -p "$pkg" 1 >/dev/null
  adb -s "$serial" emu geo fix 139.7672 35.6813 >/dev/null
  wait_drained 139.7672 35.6813
  hold_position "${ASHIATO_ST64_REINSTALL_WAIT_SECONDS:-400}" 139.7672 35.6813
  local new_id=""
  wait_new_caught_up "$before_ids" 139.7672 35.6813 || true
  [[ -n "$new_id" ]] || { printf '%s\n' "$report" >&2; diag; die '入れ直し後に、別の端末の識別子で追いついていない'; }
  echo "== last-received: 別の端末の識別子で追いついた（$debug_device → $new_id）"
  echo '== Scenario: 携帯は追いついたことを確かめてから入れ直すと、記録が届き続ける'
  local media_after dup
  media_after="$(count_events "$media_sources")"
  dup="$(duplicate_groups)"
  echo "== 入れ直した後: 写真類=$media_after アプリ利用=$(count_events "$usage_sources") 同じ内容の組=$dup"
  judge_after_reinstall "$dup" "$media_before" "$media_after"
}

case "${1:-}" in
  --self-test) self_test ;;
  '') rehearse ;;
  *) echo "使い方: $0 [--self-test]" >&2; exit 2 ;;
esac
