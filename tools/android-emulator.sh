#!/usr/bin/env bash
# エミュレータを立てて、収集側の計測テスト（collector-android/app/src/androidTest）を走らせる（2026-09-14）。
#
#   ./tools/android-emulator.sh            # AVD が無ければ作る → 起動（画面なし）→ connectedDebugAndroidTest → 止める
#   KEEP=1 ./tools/android-emulator.sh     # 終わってもエミュレータを止めない（続けて手で触るとき）
#   ONLY=dev.ashiato.collector.<クラス> ./tools/android-emulator.sh  # CH19: 1 クラスだけを専用の段で確かめる
#
# 前提: tools/android-env.sh の SDK に emulator と system-images;android-35;google_apis;x86_64 が入っていること
#   sdkmanager --install "emulator" "system-images;android-35;google_apis;x86_64"
# WSL2 では /dev/kvm が要る。無ければ起動直後に終わる（この台本は起こす前に確かめて止まる）。CI（ubuntu）は KVM を有効にしてから同じことをする。
#
# 実機を adb で繋いでいるときはエミュレータを立てず、そのまま同じテストを実機で走らせる:
#   (cd collector-android && ./gradlew :app:connectedDebugAndroidTest -Pashiato.baseUrl=http://127.0.0.1:18787)
# 権限を拒否したときのテストだけは「未許可・未要求」から始めるので、下と同じ 2 段で走らせる。
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck disable=SC1091
. ./tools/android-env.sh
export PATH="$ANDROID_HOME/emulator:$PATH"

if [ -n "${ONLY:-}" ]; then
  case "$ONLY" in
    dev.ashiato.collector.St58PackageReplacedInstrumentedTest)
      echo "error: ONLY=$ONLY は tools/android-st58-replace.sh で走らせる" >&2
      exit 1
      ;;
    dev.ashiato.collector.UsageVolumeInstrumentedTest)
      echo "error: ONLY=$ONLY は tools/usage-volume.sh で走らせる" >&2
      exit 1
      ;;
  esac
  if [[ ! "$ONLY" =~ ^[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)+$ ]]; then
    echo "error: ONLY=$ONLY は完全修飾のクラス名 1 つの形でない（例: dev.ashiato.collector.St56BackupTest）" >&2
    exit 1
  fi
fi

AVD="${AVD:-ashiato-api35}"
IMAGE="system-images;android-35;google_apis;x86_64"
[ -x "$ANDROID_HOME/emulator/emulator" ] || { echo "error: emulator が無い。sdkmanager --install \"emulator\" \"$IMAGE\"" >&2; exit 1; }
[ -d "$ANDROID_HOME/system-images/android-35/google_apis/x86_64" ] || { echo "error: $IMAGE が無い" >&2; exit 1; }

# shellcheck disable=SC1091
. ./tools/emulator-start.sh
emu_check_env || exit 1

if ! avdmanager list avd -c 2>/dev/null | grep -x "$AVD" >/dev/null; then
  echo "== AVD $AVD を作る"
  echo no | avdmanager create avd -n "$AVD" -k "$IMAGE" -d pixel_6 >/dev/null
fi

EMU_CLEANUP_WITH_ADB=0
cleanup() {
  # 待ちの途中で止められたときも、自分の起こしたものは残さない（final R2）
  if [ "${EMU_CLEANUP_WITH_ADB:-0}" != 1 ]; then
    emu_stop_own
    return 0
  fi
  [ "${KEEP:-}" = "1" ] || { adb -s "${SERIAL:-emulator-5554}" emu kill >/dev/null 2>&1 || true; }
}
trap cleanup EXIT

emu_reject_existing_avd() {
  local avd=$1 serial existing_avd
  while read -r serial; do
    [ -n "$serial" ] || continue
    for _ in 1 2 3 4 5; do
      # emulator 37.1.11 は emu avd name が空でも rc=0 を返すため、まず boot property を使う。
      existing_avd=$(timeout 1 adb -s "$serial" shell getprop ro.boot.qemu.avd_name </dev/null 2>/dev/null | tr -d '\r' | sed -n '1p' || true)
      [ -n "$existing_avd" ] || existing_avd=$(timeout 1 adb -s "$serial" emu avd name </dev/null 2>/dev/null | tr -d '\r' | sed -n '1p' || true)
      [ -n "$existing_avd" ] && break
      sleep 1
    done
    if [ "$existing_avd" = "$avd" ]; then
      echo "error: 同じ AVD（$avd）のエミュレータが既に動いている（$serial）。KEEP=1 の残りなら adb -s $serial emu kill で止めてから" >&2
      return 1
    fi
  done < <(adb devices 2>/dev/null | awk '$1 ~ /^emulator-/ && $2 == "device" { print $1 }')
}

emu_reject_existing_avd "$AVD" || exit 1
emu_check_kvm || exit 1
emu_start "$AVD" -no-window -gpu swiftshader_indirect -noaudio -no-boot-anim -camera-back none -no-snapshot
emu_wait_device "${SERIAL:-}" || exit 1
emu_wait_boot "${SERIAL:-}" || exit 1
for key in window_animation_scale transition_animation_scale animator_duration_scale; do
  timeout "${ASHIATO_ADB_CALL_TIMEOUT:-10}" adb shell settings put global "$key" 0 >/dev/null || { emu_fail 'アニメーション設定が終わらない'; exit 1; }
done
EMU_CLEANUP_WITH_ADB=1

echo "== 計測テストの写真と動画を入れる（別のアプリが入れたものとして。ST09）"
./tools/android-media-fixtures.sh

echo "== 計測テスト"
# -Pashiato.baseUrl は平文 HTTP を 127.0.0.1（端末の中のテスト用サーバ）へ許すためだけ。送信先には使われない
# **2 段に分ける。** 権限を拒否したときのテスト（@NeedsPristinePermissions）は「未許可・未要求」から
# 始める必要があるが、自分の権限を自分で外すと計測テストのプロセスが死ぬ
# （実測 2026-09-18: `pm revoke` / `am force-stop` で `Process crashed`。9 本中 6 本しか走らなかった）。
# 状態を作るのはテストの外の仕事にする。`pm clear` は前のテストが残した前景サービスがあると
# `Failed` で rc=1 になる（実測）ので、権限だけを戻す `pm reset-permissions` を使う。
A=dev.ashiato.collector.NeedsPristinePermissions
# **前の台本が AVD に残した状態を持ち込まない**（code-verify R29）。AVD の userdata は起動をまたいで残り、
# gradle の `install -r` は入っているアプリの app-op を引き継ぐ —— `tools/usage-volume.sh` が付けた
# 「利用状況へのアクセス」の許可が残ったまま suite が走り、`UsageAccessInstrumentedTest` が前提不備で、
# `RetentionInstrumentedTest` がアプリ利用の記録ぶん（129800 / 129600）で落ちた（実測 2026-09-27:
# `appops get dev.ashiato.collector GET_USAGE_STATS` → `allow`）。入っていなければ何もしない。
adb uninstall dev.ashiato.collector.test >/dev/null 2>&1 || true
adb uninstall dev.ashiato.collector >/dev/null 2>&1 || true
# **段ごとの結果の XML を別の置き場に残す**（ST17 deep QR1・ST09 deep Q18）。結果のファイル名は端末ごとに 1 つ
# （`TEST-<AVD>-_app-.xml`）で、次の段が同じ名前で上書きする —— 前の段のクラスが走ったかを後から数えられなかった。
# 置き場は `androidTest-results-stage<N>`。検証はファイル名でなく XML の中のクラス名（`classname="…"`）で数える
OUT=collector-android/app/build/outputs
STAGE=0
keep_stage() {
  STAGE=$((STAGE + 1))
  rm -rf "$OUT/androidTest-results-stage$STAGE" && mkdir -p "$OUT/androidTest-results-stage$STAGE"
  find "$OUT/androidTest-results" -name 'TEST-*.xml' -exec cp {} "$OUT/androidTest-results-stage$STAGE"/ \;
}
rm -rf "$OUT"/androidTest-results-stage*  # 前の実行の段の XML を数えない
if [ -n "${ONLY:-}" ]; then
  echo "== 絞った実行（ONLY=$ONLY）。全体ではない" >&2
  rm -rf "$OUT/androidTest-results"
  if [ "$ONLY" = dev.ashiato.collector.St56BackupTest ]; then
    (cd collector-android && ./gradlew -q :app:installDebug :app:installDebugAndroidTest)
    adb shell bmgr enable true
    adb shell bmgr enabled | grep -x 'Backup Manager currently enabled' >/dev/null
    prepare_out=$(adb shell am instrument -w -r -e class dev.ashiato.collector.St56BackupTest#prepareBackup \
      dev.ashiato.collector.test/androidx.test.runner.AndroidJUnitRunner | tr -d '\r')
    echo "$prepare_out"
    grep -q '^OK (1 test)' <<<"$prepare_out" \
      || { echo "error: St56BackupTest のバックアップの準備が通らない" >&2; exit 1; }
    ./tools/android-backup-roundtrip.sh
    verify_out=$(adb shell am instrument -w -r -e class dev.ashiato.collector.St56BackupTest#verifyRestored \
      dev.ashiato.collector.test/androidx.test.runner.AndroidJUnitRunner | tr -d '\r')
    echo "$verify_out"
    grep -q '^OK (1 test)' <<<"$verify_out" \
      || { echo "error: St56BackupTest の復元の確かめが通らない" >&2; exit 1; }
    exit 0
  fi
  adb shell am force-stop dev.ashiato.collector
  adb shell pm reset-permissions
  (cd collector-android && ./gradlew -q :app:connectedDebugAndroidTest -Pashiato.baseUrl=http://127.0.0.1:18787 \
     -Pandroid.testInstrumentationRunnerArguments.class="$ONLY")
  keep_stage
  if ! grep -rqF --include='TEST-*.xml' "classname=\"$ONLY\"" "$OUT/androidTest-results-stage1"; then
    echo "error: ONLY=$ONLY のテストが 1 本も走っていない" >&2
    exit 1
  fi
  echo "== 結果: collector-android/app/build/reports/androidTests/connected/（段ごとの XML は $OUT/androidTest-results-stage1）"
  exit 0
fi
# 採寸専用テストは usage access の許可とイベント生成を `tools/usage-volume.sh` が準備して明示実行する。
(cd collector-android && ./gradlew -q :app:connectedDebugAndroidTest -Pashiato.baseUrl=http://127.0.0.1:18787 \
   -Pandroid.testInstrumentationRunnerArguments.notAnnotation="$A" \
   -Pandroid.testInstrumentationRunnerArguments.notClass="dev.ashiato.collector.St56BackupTest,dev.ashiato.collector.UsageVolumeInstrumentedTest,dev.ashiato.collector.Ch46VolumeInstrumentedTest,dev.ashiato.collector.St58PackageReplacedInstrumentedTest")
keep_stage
# St56BackupTest は instrumentation が対象プロセス内で動くため、データ消去と restore は
# テストプロセスの外で行う。Gradle の connected task は invocation 後に APK を外すので、
# APK を一度 install してから am instrument を直接呼ぶ。
(cd collector-android && ./gradlew -q :app:installDebug :app:installDebugAndroidTest)
adb shell bmgr enable true
adb shell bmgr enabled | grep -x 'Backup Manager currently enabled' >/dev/null
adb shell am instrument -w -r -e class dev.ashiato.collector.St56BackupTest#prepareBackup \
  dev.ashiato.collector.test/androidx.test.runner.AndroidJUnitRunner
keep_stage
./tools/android-backup-roundtrip.sh
# 確かめも am instrument で直接呼ぶ。Gradle の connected task は APK を入れ直し、復元したデータを消す
# （prepare と verify の間で入れ直さない。2026-11-06 に verify が「未送信が戻らない」で落ちた）。
verify_out=$(adb shell am instrument -w -r -e class dev.ashiato.collector.St56BackupTest#verifyRestored \
  dev.ashiato.collector.test/androidx.test.runner.AndroidJUnitRunner | tr -d '\r')
echo "$verify_out"
grep -q '^OK (1 test)' <<<"$verify_out" \
  || { echo "error: St56BackupTest の復元の確かめが通らない" >&2; exit 1; }
keep_stage
adb shell am force-stop dev.ashiato.collector
adb shell pm reset-permissions            # `pm clear` は前景サービスが残っていると Failed になる（実測）
(cd collector-android && ./gradlew -q :app:connectedDebugAndroidTest -Pashiato.baseUrl=http://127.0.0.1:18787 \
   -Pandroid.testInstrumentationRunnerArguments.annotation="$A" \
   -Pandroid.testInstrumentationRunnerArguments.notClass="dev.ashiato.collector.MediaPremisesInstrumentedTest,dev.ashiato.collector.HealthPermissionGrantInstrumentedTest,dev.ashiato.collector.HealthPermissionHistoryDeniedInstrumentedTest,dev.ashiato.collector.HealthPermissionDeniedInstrumentedTest")
keep_stage
# MediaPremises は 1 本目が写真の権限を許可して残す。同じ run で後ろに並んだ PermissionDenied が「写真の権限が無い」前提を
# 失うので、3 段目に分けて権限を戻してから単独で走らせる（クラスの並びは dex 次第で、クラスを足すと変わる）
adb shell am force-stop dev.ashiato.collector
adb shell pm reset-permissions
(cd collector-android && ./gradlew -q :app:connectedDebugAndroidTest -Pashiato.baseUrl=http://127.0.0.1:18787 \
   -Pandroid.testInstrumentationRunnerArguments.class="dev.ashiato.collector.MediaPremisesInstrumentedTest")
keep_stage
# ST11: 本物の Health Connect の権限の画面を押す 3 クラス。**始まりの状態ごとに 1 段**（spec-review R6）。
# Health Connect の権限は自分では外せない（プロセスが死ぬ）ので、前の段が許した状態は次の段の前の `pm reset-permissions` で戻す。
# 2 回断ると画面が出なくなる（premises P6）ので、断る本は 1 段に 1 つまで・断る段は最後に置く
adb shell am force-stop dev.ashiato.collector
adb shell pm reset-permissions
(cd collector-android && ./gradlew -q :app:connectedDebugAndroidTest -Pashiato.baseUrl=http://127.0.0.1:18787 \
   -Pandroid.testInstrumentationRunnerArguments.class="dev.ashiato.collector.HealthPermissionGrantInstrumentedTest")
keep_stage
adb shell am force-stop dev.ashiato.collector
adb shell pm reset-permissions
(cd collector-android && ./gradlew -q :app:connectedDebugAndroidTest -Pashiato.baseUrl=http://127.0.0.1:18787 \
   -Pandroid.testInstrumentationRunnerArguments.class="dev.ashiato.collector.HealthPermissionHistoryDeniedInstrumentedTest")
keep_stage
adb shell am force-stop dev.ashiato.collector
adb shell pm reset-permissions
(cd collector-android && ./gradlew -q :app:connectedDebugAndroidTest -Pashiato.baseUrl=http://127.0.0.1:18787 \
   -Pandroid.testInstrumentationRunnerArguments.class="dev.ashiato.collector.HealthPermissionDeniedInstrumentedTest")
keep_stage
# ST58: 入れ替えの後の受け手の試験は、段ごとに権限を pm grant / revoke で整えて am instrument --no-restart で見る
# （1 段目の gradle の実行では、前のクラスが許した裏の位置の権限が残り、前提が崩れる）。結果は台本が `OK (1 test)` で照らす。
# 台本はアプリを入れ直して設定と状態を残すので、既存の段の前提を崩さないよう全段の後に置く
./tools/android-st58-replace.sh
adb shell am force-stop dev.ashiato.collector
adb shell pm reset-permissions            # 見つけたときの状態（未許可）へ戻す
# Task の証跡コマンドは connected 配下だけを読む。段ごとの XML は同名で上書きされるため、
# ST57 の計測結果だけは connected の専用ディレクトリにも残す。前回の
# 写しを数えないよう、今回の段から採れなければ専用ディレクトリを残さない。
rm -rf "$OUT/androidTest-results/connected/st57-update"
mkdir -p "$OUT/androidTest-results/connected/st57-update"
for result in "$OUT"/androidTest-results-stage*/TEST-*.xml; do
  if grep -q 'classname="dev.ashiato.collector.St57UpdateQueryTest"' "$result"; then
    cp "$result" "$OUT/androidTest-results/connected/st57-update/TEST-St57UpdateQueryTest.xml"
    break
  fi
done
echo "== 結果: collector-android/app/build/reports/androidTests/connected/（段ごとの XML は $OUT/androidTest-results-stage1〜$STAGE）"
