#!/usr/bin/env bash
set -Eeuo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
test_name=volume-android
xfail="$root/tools/runtime-tests/xfail.sh"
work=

cleanup() {
  emu_stop_own 2>/dev/null || true
  [[ -z "$work" ]] || rm -rf "$work"
}
trap cleanup EXIT

usage() {
  echo "使い方: $0 [--rows <件数>] | --self-test" >&2
  exit 2
}

# 件数の引数（10.2 の CH33 の証跡だけが使う。design D17）。正の整数でなければ走らなかった（rc=2）。
rows_ok() {
  [[ "${1:-}" =~ ^[1-9][0-9]*$ ]]
}

# 印を当てる前の rc を 1 行出してから印を当てる（10.2 の証跡はこの行の rc を写す。design D17）。
finish() {
  local rc=$1
  echo "試験の rc=$rc"
  "$xfail" apply "$test_name" "$rc"
}

self_test() {
  local rows
  # 本物のエミュレータは起こさず、台本が渡す量の入口だけを自己検査する。
  rows=$(sed -n 's/^PHONE_UNSENT_ROWS=//p' "$root/tools/runtime-tests/volumes.env")
  [[ "$rows" =~ ^[1-9][0-9]*$ ]] || {
    echo 'self-test: PHONE_UNSENT_ROWS が正の整数でない' >&2
    return 1
  }
  grep -q 'ashiatoVolumeRows' "$root/collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/Ch46VolumeInstrumentedTest.kt"
  local out rc table
  # --rows が正の整数でなければ、エミュレータに触れずに走らなかった（rc=2）にする
  for bad in 0 -1 abc ''; do
    rc=0
    out=$("$0" --rows "$bad" 2>&1) || rc=$?
    [[ "$rc" == 2 ]] || { echo "self-test: --rows '$bad' が rc=2 にならない（rc=$rc）" >&2; return 1; }
  done
  # 印のある表で偽の試験の rc=0 を通すと、試験の rc=0 の行が出てから「印が残っている」で rc=1 になる
  table=$(mktemp "${TMPDIR:-/tmp}/ashiato-volume-android-xfail.XXXXXX")
  printf 'volume-android\t#1\n' >"$table"
  rc=0
  out=$(RUNTIME_TESTS_XFAIL_FILE="$table" finish 0 2>&1) || rc=$?
  rm -f "$table"
  [[ "$rc" == 1 && "$(head -n 1 <<<"$out")" == '試験の rc=0' ]] && grep -q '印が残っている' <<<"$out" || {
    echo "self-test: 印のある表で試験の rc=0 の行と印の判定が出ない（rc=$rc）" >&2
    return 1
  }
  echo 'OK: volume-android self-test'
}

run_volume() {
  local rows_arg=${1:-} expected serial avd image apk test_apk output
  work=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-volume-android.XXXXXX")
  # shellcheck disable=SC1091
  . "$root/tools/emulator-start.sh"

  expected=${rows_arg:-$(sed -n 's/^PHONE_UNSENT_ROWS=//p' "$root/tools/runtime-tests/volumes.env")}
  echo "件数=$expected"
  rows_ok "$expected" || {
    echo '走らなかった（PHONE_UNSENT_ROWS が正の整数でない）' >&2
    return 2
  }
  emu_check_env || return 2
  serial=${SERIAL:-emulator-5554}
  if adb -s "$serial" get-state >/dev/null 2>&1; then
    : # android-emulator-runner（CI）か手元で起こした端末を再利用する。AVD と system image の検査は要らない
  else
    avd=${AVD:-ashiato-api35}
    image='system-images;android-35;google_apis;x86_64'
    [[ -x "$ANDROID_HOME/emulator/emulator" && -d "$ANDROID_HOME/system-images/android-35/google_apis/x86_64" ]] || {
      echo '走らなかった（Android emulator または system image が無い）' >&2
      return 2
    }
    emu_check_kvm || return 2
    if ! avdmanager list avd -c 2>/dev/null | grep -qx "$avd"; then
      echo no | avdmanager create avd -n "$avd" -k "$image" -d pixel_6 >/dev/null || return 2
    fi
    emu_start "$avd" -wipe-data -no-window -gpu swiftshader_indirect -noaudio -no-boot-anim -camera-back none -no-snapshot
    emu_wait_device "$serial" || return 2
    emu_wait_boot "$serial" || return 2
  fi
  adb -s "$serial" shell settings put global window_animation_scale 0
  adb -s "$serial" shell settings put global transition_animation_scale 0
  adb -s "$serial" shell settings put global animator_duration_scale 0

  # 長い組み立てを包む scripts/quiet-run はハーネスの道具で、CI の checkout には無い。gradle を直に呼び、
  # 出力は置き場のログに書いて、落ちたときだけ末尾を出す
  if ! "$root/collector-android/gradlew" -p "$root/collector-android" -q :app:assembleDebug :app:assembleDebugAndroidTest \
    -Pashiato.baseUrl=http://127.0.0.1:18787 >"$work/build.log" 2>&1; then
    command tail -n 80 "$work/build.log" >&2
    echo '走らなかった（Android APK の組み立て）' >&2
    return 2
  fi
  apk="$root/collector-android/app/build/outputs/apk/debug/app-debug.apk"
  test_apk="$root/collector-android/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk"
  adb -s "$serial" install -r "$apk" >/dev/null || return 2
  adb -s "$serial" install -r "$test_apk" >/dev/null || return 2
  adb -s "$serial" shell pm grant dev.ashiato.collector android.permission.ACCESS_FINE_LOCATION || return 2
  adb -s "$serial" shell pm grant dev.ashiato.collector android.permission.ACCESS_COARSE_LOCATION || return 2
  adb -s "$serial" shell pm grant dev.ashiato.collector android.permission.ACCESS_BACKGROUND_LOCATION || return 2
  adb -s "$serial" shell pm grant dev.ashiato.collector android.permission.POST_NOTIFICATIONS || true

  output=$(adb -s "$serial" shell am instrument -w -r \
    -e class dev.ashiato.collector.Ch46VolumeInstrumentedTest \
    -e ashiatoVolumeRows "$expected" \
    dev.ashiato.collector.test/androidx.test.runner.AndroidJUnitRunner) || {
    echo '落ちた（計測テストを起こせない）' >&2
    printf '%s\n' "$output" >&2
    return 1
  }
  printf '%s\n' "$output"
  if grep -q 'Input dispatching timed out' <<<"$output"; then
    echo '落ちた（MainActivity が Input dispatching timed out で応答しない）' >&2
    return 1
  fi
  if ! grep -q '^OK (1 test)' <<<"$output"; then
    echo '落ちた（携帯の未送信の件数または捨てた件数が期待と違う）' >&2
    return 1
  fi
}

rc=0
if [[ "${1:-}" == --self-test ]]; then
  [[ $# == 1 ]] || usage
  self_test || rc=$?
  exit "$rc"
elif [[ "${1:-}" == --rows ]]; then
  [[ $# == 2 ]] || usage
  rows_ok "$2" || { echo "走らなかった（--rows は正の整数: '$2'）" >&2; exit 2; }
  run_volume "$2" || rc=$?
else
  [[ $# == 0 ]] || usage
  run_volume || rc=$?
fi
finish "$rc"
