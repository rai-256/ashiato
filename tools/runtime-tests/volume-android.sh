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
  echo "使い方: $0 | --self-test" >&2
  exit 2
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
  echo 'OK: volume-android self-test'
}

run_volume() {
  local expected serial avd image apk test_apk output
  work=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-volume-android.XXXXXX")
  # shellcheck disable=SC1091
  . "$root/tools/emulator-start.sh"

  expected=$(sed -n 's/^PHONE_UNSENT_ROWS=//p' "$root/tools/runtime-tests/volumes.env")
  [[ "$expected" =~ ^[1-9][0-9]*$ ]] || {
    echo '走らなかった（PHONE_UNSENT_ROWS が正の整数でない）' >&2
    return 2
  }
  avd=${AVD:-ashiato-api35}
  image='system-images;android-35;google_apis;x86_64'
  [[ -x "$ANDROID_HOME/emulator/emulator" && -d "$ANDROID_HOME/system-images/android-35/google_apis/x86_64" ]] || {
    echo '走らなかった（Android emulator または system image が無い）' >&2
    return 2
  }
  emu_check_env || return 2
  emu_check_kvm || return 2
  if ! avdmanager list avd -c 2>/dev/null | grep -qx "$avd"; then
    echo no | avdmanager create avd -n "$avd" -k "$image" -d pixel_6 >/dev/null || return 2
  fi

  serial=${SERIAL:-emulator-5554}
  if adb -s "$serial" get-state >/dev/null 2>&1; then
    : # android-emulator-runner が起こした端末を再利用する。
  else
    emu_start "$avd" -wipe-data -no-window -gpu swiftshader_indirect -noaudio -no-boot-anim -camera-back none -no-snapshot
    emu_wait_device "$serial" || return 2
    emu_wait_boot "$serial" || return 2
  fi
  adb -s "$serial" shell settings put global window_animation_scale 0
  adb -s "$serial" shell settings put global transition_animation_scale 0
  adb -s "$serial" shell settings put global animator_duration_scale 0

  if ! "$root/scripts/quiet-run" volume-android-build -- \
    "$root/collector-android/gradlew" -p "$root/collector-android" -q :app:assembleDebug :app:assembleDebugAndroidTest \
    -Pashiato.baseUrl=http://127.0.0.1:18787; then
    echo '落ちた（Android APK の組み立て）' >&2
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
else
  [[ $# == 0 ]] || usage
  run_volume || rc=$?
fi
[[ "${1:-}" == --self-test ]] && exit "$rc"
"$xfail" apply "$test_name" "$rc"
