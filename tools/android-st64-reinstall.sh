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
  for needle in 'adb install -r' 'adb uninstall' 'emu geo fix' 'last-received' 'android-media-fixtures.sh' 'GET_USAGE_STATS'; do
    grep -Fq -- "$needle" "$0" || die "self-test の台本に $needle が無い"
  done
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

api_token="${ASHIATO_API_TOKEN:-${API_TOKEN:-test}}"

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
  local unsigned="$root/collector-android/app/build/outputs/apk/release/app-release.apk" password=st64-rehearsal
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

# 追いつかないときの手がかり（端末の記録の末尾・サーバの記録の末尾。秘密は出さない）
diag() {
  echo '== 手がかり: 端末の logcat（収集アプリ）' >&2
  adb -s "$serial" logcat -d 2>/dev/null | grep -i 'ashiato' | tail -40 >&2 || true
  echo '== 手がかり: サーバの記録' >&2
  tail -20 "$work/server.log" >&2 || true
}

rehearse() {
  work="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-st64-reinstall.XXXXXX")"
  export ANDROID_SERIAL="$serial"
  start_emulator
  start_server
  build_apks
  adb -s "$serial" uninstall "$pkg" >/dev/null 2>&1 || true
  adb -s "$serial" install "$work/debug.apk" >/dev/null
  adb -s "$serial" shell pm grant "$pkg" android.permission.ACCESS_FINE_LOCATION || true
  adb -s "$serial" shell pm grant "$pkg" android.permission.ACCESS_COARSE_LOCATION || true
  adb -s "$serial" shell pm grant "$pkg" android.permission.ACCESS_BACKGROUND_LOCATION || true
  adb -s "$serial" shell pm grant "$pkg" android.permission.POST_NOTIFICATIONS || true
  "$root/tools/android-media-fixtures.sh"
  adb -s "$serial" shell appops set "$pkg" GET_USAGE_STATS allow
  adb -s "$serial" shell am start -W -a android.settings.SETTINGS >/dev/null
  adb -s "$serial" shell input keyevent 3 >/dev/null
  adb -s "$serial" emu geo fix 139.7671 35.6812 >/dev/null
  adb -s "$serial" shell monkey -p "$pkg" 1 >/dev/null
  echo '== 位置・写真・アプリ利用を積んで送る'
  sleep "${ASHIATO_ST64_WARMUP_SECONDS:-400}"
  local report
  report="$(last_received)"
  grep -Fq '追いついた' <<<"$report" || { printf '%s\n' "$report" >&2; diag; die 'debug 鍵の携帯が追いついていない'; }
  echo '== last-received: 追いついた'
  echo '== Scenario: 鍵の違う版は、上書きでは入らない'
  local old_code
  old_code="$(adb -s "$serial" shell dumpsys package "$pkg" | sed -n 's/.*versionCode=\([0-9]*\).*/\1/p' | head -1)"
  [[ -n "$old_code" ]] || die '上書き前の versionCode が読めない'
  if adb -s "$serial" install -r "$work/official.apk" >/dev/null 2>&1; then die '鍵の違う版が上書きで入った'; fi
  [[ "$(adb -s "$serial" shell dumpsys package "$pkg" | sed -n 's/.*versionCode=\([0-9]*\).*/\1/p' | head -1)" == "$old_code" ]] \
    || die '上書き拒否後に旧版の versionCode が残っていない'
  adb -s "$serial" uninstall "$pkg" >/dev/null
  adb -s "$serial" install "$work/official.apk" >/dev/null
  adb -s "$serial" shell pm grant "$pkg" android.permission.ACCESS_FINE_LOCATION || true
  adb -s "$serial" shell pm grant "$pkg" android.permission.ACCESS_COARSE_LOCATION || true
  adb -s "$serial" shell pm grant "$pkg" android.permission.ACCESS_BACKGROUND_LOCATION || true
  adb -s "$serial" shell pm grant "$pkg" android.permission.POST_NOTIFICATIONS || true
  adb -s "$serial" shell am force-stop "$pkg"
  adb -s "$serial" shell monkey -p "$pkg" 1 >/dev/null
  adb -s "$serial" emu geo fix 139.7672 35.6813 >/dev/null
  sleep "${ASHIATO_ST64_REINSTALL_WAIT_SECONDS:-400}"
  report="$(last_received)"
  grep -Fq '追いついた' <<<"$report" || { printf '%s\n' "$report" >&2; diag; die '入れ直し後の携帯が追いついていない'; }
  echo '== Scenario: 携帯は追いついたことを確かめてから入れ直すと、記録が届き続ける'
  echo '位置間隔_ms=60000'
  echo '送信間隔_ms=300000'
}

case "${1:-}" in
  --self-test) self_test ;;
  '') rehearse ;;
  *) echo "使い方: $0 [--self-test]" >&2; exit 2 ;;
esac
