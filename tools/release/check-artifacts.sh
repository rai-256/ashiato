#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
die() { echo "NG: $*" >&2; exit 1; }
quiet_build() {
  local log="$1"; shift
  "$@" >"$log" 2>&1 || { tail -n 40 "$log" >&2; return 1; }
}
. "$root/tools/release/android-tools.sh"
# 正式版とベータ版の APK の署名を照らす照合番号のファイル。環境変数では替えられない（自己試験だけが、この変数を関数の中で差し替える）
official_cert_file="$root/tools/release/official-cert.sha256"
usage() { echo "使い方: $0 <置き場> [--channel <release|beta|nightly>] [--allow-debug-key] [--expect-version <版番号>] [--asset-version <名前の版>] [--expect-commit <commit>] [--expect-license <ファイル>] | check <置き場> [...] | label-verify <署名ファイル> <公開鍵> <サーバの zip> <PC の収集アプリの zip> | apk-same <署名した APK> <署名していない APK> | apk-version --expect-version <版番号> <apk...> | apk-build <版番号> | apk-label <apk> | apk-manifest <apk> | --self-test | --self-test-android" >&2; exit 2; }

label_verify() {
  [[ $# == 4 ]] || usage
  "$root/tools/release/label-key.sh" verify "$1" "$2" "$3" "$4"
}

apk_dump() {
  local apk="$1"; [ -f "$apk" ] || die "APK が無い: $apk"
  local aapt_cmd; aapt_cmd="$(android_tool aapt2 || android_tool aapt || true)"; [ -n "$aapt_cmd" ] || die "aapt が無い"
  "$aapt_cmd" dump badging "$apk"
}

apk_label() {
  local line; line="$(apk_dump "$1" | grep -E "^application-label:")" || die "APK のアプリ名が読めない"
  echo "$line"
}

apk_manifest() {
  local badging tree aapt_cmd
  badging="$(apk_dump "$1")"
  aapt_cmd="$(android_tool aapt2 || android_tool aapt || true)"; [ -n "$aapt_cmd" ] || die "aapt が無い"
  tree="$($aapt_cmd dump xmltree "$1" --file AndroidManifest.xml)"
  {
    sed -nE \
    -e "s/^uses-permission: name='([^']+)'.*/permission:\1/p" \
    -e "s/^uses-feature: name='([^']+)'.*/feature:\1/p" \
    <<<"$badging"
    awk '
      /^          E: (service|receiver) / { kind=$2; pending=1; next }
      pending && /android:name\(/ {
        value=$0; sub(/^.*Raw: "/, "", value); sub(/".*$/, "", value); print kind ":" value
        pending=0
      }
      pending && /^          E: / { pending=0 }
    ' <<<"$tree"
  } | sed -E 's/^permission:dev\.ashiato\.collector(\.dev)?\.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION$/permission:APP.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION/' | sort -u
}

self_test_android() {
  local v; v="$("$root/tools/release/version.sh" source)"
  local dev="$v-dev.20261102"
  local work; work="$(mktemp -d "${TMPDIR:-/tmp}/android-self-test.XXXXXX")"
  trap 'rm -rf "$work"' RETURN
  (cd "$root/collector-android" && ASHIATO_BUILD_VERSION="$dev" ./gradlew --no-daemon --no-build-cache --no-configuration-cache -q \
    -Pashiato.baseUrl= -Pashiato.apiToken= -Pashiato.userId= :app:assembleDebug)
  local apk="$root/collector-android/app/build/outputs/apk/debug/app-debug.apk" dev_apk="$work/ashiato-dev-self-test.apk"
  cp "$apk" "$dev_apk"
  echo "== Scenario: 開発版のアプリの名前は「あしあと。開発版」で、正式版は「あしあと。」のまま"
  grep -Fq "application-label:'あしあと。開発版'" <<<"$(apk_label "$apk")" || die "開発版のアプリ名が違う"
  (cd "$root/collector-android" && ASHIATO_BUILD_VERSION="$v" ./gradlew --no-daemon --no-build-cache --no-configuration-cache -q \
    -Pashiato.baseUrl= -Pashiato.apiToken= -Pashiato.userId= :app:assembleDebug)
  local official="$root/collector-android/app/build/outputs/apk/debug/app-debug.apk"
  grep -Fq "application-label:'あしあと。'" <<<"$(apk_label "$official")" || die "正式版のアプリ名が違う"
  echo "== Scenario: 開発版の携帯の収集アプリは、正式版と同じ権限と常駐の口を持つ"
  diff -u <(apk_manifest "$official") <(apk_manifest "$dev_apk")
  echo "OK: Android の開発版・正式版の名前と宣言を検査した"
}

apk_version() {
  local apk="$1" want="${2:-}" dump aapt_cmd
  [ -f "$apk" ] || die "APK が無い: $apk"
  aapt_cmd="$(android_tool aapt2 || android_tool aapt || true)"
  [ -n "$aapt_cmd" ] || die "aapt が無い"
  dump="$($aapt_cmd dump badging "$apk")"
  local line version_code version_name expected_code
  line="$(grep -Eo "versionCode='[0-9]+' versionName='[^']+'" <<<"$dump" | awk -v n=1 'NR<=n')"
  [ -n "$line" ] || die "APK の版番号が読めない: $apk"
  version_code="${line#versionCode=\'}"; version_code="${version_code%%\'*}"
  version_name="${line#*versionName=\'}"; version_name="${version_name%\'}"
  echo "== Scenario: 組み立てた APK の versionCode は、渡した版番号から計算した値"
  # 渡した版番号と必ず比べる（APK 自身の versionName から計算するだけでは、渡した値を無視した APK や、
  # 置き場に残った別の組み立ての APK でも通る。code_verify R25・code-verify R4）
  [ -n "$want" ] || die "比べる版番号（--expect-version）が無い: $apk"
  [ "$version_name" = "$want" ] || die "APK の versionName が渡した版番号と違う: $line（期待 $want）"
  expected_code="$("$root/tools/release/version.sh" code "$want")" || die "渡した版番号が不正: $want"
  [ "$version_code" = "$expected_code" ] || die "APK の versionCode が版番号から計算した値と違う: $line（期待 $expected_code）"
  echo "OK: $line"
}

# 渡した版番号で携帯の release を組み、組んだ APK の版を渡した版番号と比べる（tasks 2.2）。
# 前の組み立ての APK を拾わないよう、組む前に置き場を空にする（code-verify R4）
apk_build() {
  local v="$1" out="$root/collector-android/app/build/outputs/apk/release" apk n=0 log
  "$root/tools/release/version.sh" check "$v" >/dev/null
  rm -rf "$out"
  log="$(mktemp "${TMPDIR:-/tmp}/apk-build.XXXXXX")"
  quiet_build "$log" env ASHIATO_BUILD_VERSION="$v" "$root/collector-android/gradlew" -p "$root/collector-android" :app:assembleRelease \
    || { rm -f "$log"; die "携帯の release を組めない（版番号 $v）"; }
  rm -f "$log"
  for apk in "$out"/*.apk; do
    [ -f "$apk" ] || continue
    apk_version "$apk" "$v"; n=$((n + 1))
  done
  [ "$n" -ge 1 ] || die "組んだ APK が無い: $out"
}

artifact_stamp() {
  local artifact="$1" version="$2" text stamp
  case "$artifact" in
    *.apk) text="$(/usr/bin/unzip -p "$artifact" 'classes*.dex' 2>/dev/null | strings || true)" ;;
    *.tar.gz) text="$(tar -xOzf "$artifact" 2>/dev/null | strings || true)" ;;
    *.zip) text="$(/usr/bin/unzip -p "$artifact" 2>/dev/null | strings || true)" ;;
    *) text="$(strings "$artifact" 2>/dev/null || true)" ;;
  esac
  stamp="$(grep -Eo "${version//./\\.}\\+[0-9a-f]{40}(\\.dirty|\\.debug)*" <<<"$text" | sort -u)"
  [[ -n "$stamp" ]] || die "組み立ての印が読めない: $(basename "$artifact")"
  # Rust/Android の最適化物には、依存する compile unit の印が複数残ることがある。
  # dirty/debug の印を優先して 1 つに絞り、異なる dirty/debug 印が複数なら拒否する。
  local selected
  selected="$(grep -E '\.dirty(\.debug)?$' <<<"$stamp" || true)"
  [[ -n "$selected" ]] || selected="$(grep -E '\.debug$' <<<"$stamp" || true)"
  [[ -n "$selected" ]] && stamp="$selected"
  # .dirty / .debug は数より先に理由として示す（増分の debug 組み立てで古い dex の印が残り、2 つになることがある）
  if grep -Fq '.dirty' <<<"$stamp"; then die "$(basename "$artifact") に .dirty の印がある"; fi
  if grep -Fq '.debug' <<<"$stamp"; then die "$(basename "$artifact") に .debug の印がある"; fi
  [[ "$(wc -l <<<"$stamp")" == 1 ]] || die "組み立ての版番号が 1 つでない: $(basename "$artifact")"
  printf '%s' "$stamp"
}

artifact_file() {
  local artifact="$1" path="$2"
  case "$artifact" in
    *.tar.gz) tar -xOzf "$artifact" "$path" 2>/dev/null ;;
    *.zip|*.apk) /usr/bin/unzip -p "$artifact" "$path" 2>/dev/null ;;
    *) return 1 ;;
  esac
}

check_artifact_files() {
  local artifact="$1" name="$2" path license notices source source_commit stamp_commit
  if [[ "$artifact" == *.apk ]]; then
    path='assets/licenses/'
  else
    path=''
  fi
  for license in LICENSE THIRD-PARTY-NOTICES.txt SOURCE.txt; do
    local artifact_path="$path$license"
    if ! artifact_file "$artifact" "$artifact_path" >/dev/null; then
      die "$name に $artifact_path が無い"
    fi
  done
  cmp -s "$EXPECTED_LICENSE" <(artifact_file "$artifact" "$path"LICENSE 2>/dev/null) || die "$name の LICENSE が期待値と違う"
  notices="$(artifact_file "$artifact" "$path"THIRD-PARTY-NOTICES.txt 2>/dev/null || true)"
  if [[ "$artifact" == *.apk ]]; then
    grep -Fq '(gms の中の第三者)' <<<"$notices" || die "$name の依存の一覧に (gms の中の第三者) が無い"
    # 依存の一覧が部品を失っていないこと: 携帯は名指しの位置情報の部品を必ず持つ（code_verify R16・/code-review R27）
    grep -Eq '^== com\.google\.android\.gms:play-services-location ' <<<"$notices" || die "$name の依存の一覧に play-services-location が無い（部品が欠けている）"
  else
    grep -Fq '== rust-std ' <<<"$notices" || die "$name の依存の一覧に == rust-std が無い"
    # rust-std の 1 項だけの一覧は、部品を集めそこねている。サーバは画面に入る Node の部品（react）も持つ
    # pipe にしない（後段の grep -q が先に抜けると、pipefail の下で前段の SIGPIPE が失敗になる。再レビュー）
    awk '/^== / && !/^== rust-std /{f=1} END{exit !f}' <<<"$notices" || die "$name の依存の一覧に rust-std のほかの部品が無い（部品が欠けている）"
    if [[ "$name" == ashiato-server-* ]]; then
      grep -Eq '^== react ' <<<"$notices" || die "$name の依存の一覧に画面の部品（react）が無い（部品が欠けている）"
    fi
  fi
  # 部品の置き場を取り違えると（Windows のバックスラッシュの置き場で dirname が . になる等）、
  # すべての部品に木の LICENSE が入る。部品の本文がすべて木の LICENSE を含む一覧は落とす
  if ! python3 -c '
import re, sys
license=open(sys.argv[1], encoding="utf-8").read().strip()
notices=sys.stdin.read()
bodies=[]
for entry in re.split(r"(?m)^(?=== )", notices):
    lines=entry.splitlines()
    if not lines or not lines[0].startswith("== ") or lines[0].startswith("== rust-std "): continue
    body="\n".join(l for l in lines[1:] if not l.startswith("License:")).strip()
    if body: bodies.append(body)
sys.exit(1 if bodies and all(license in b for b in bodies) else 0)
' "$EXPECTED_LICENSE" <<<"$notices"; then
    die "$name の依存の一覧の部品の本文がすべて木の LICENSE と同じ（部品の置き場を取り違えている）"
  fi
  # ソースの場所は、どのチャンネルでも組み立ての印と同じ 40 桁の commit（D15）。--expect-commit があればそれとも比べる
  source="$(artifact_file "$artifact" "$path"SOURCE.txt 2>/dev/null || true)"
  stamp_commit="${ARTIFACT_STAMP#*+}"
  source_commit="$(grep -Eo '^Commit: [0-9a-fA-F]{40}$' <<<"$source" | sed 's/^Commit: //' || true)"
  [[ -n "$source_commit" && "$source_commit" == "$stamp_commit" ]] || die "$name の SOURCE.txt が組み立ての印の commit と違う（チャンネルの決まりと合わない）"
  if [[ -n "${EXPECT_COMMIT:-}" ]]; then
    [[ "$source_commit" == "$EXPECT_COMMIT" ]] || die "$name の SOURCE.txt が期待する commit と違う（チャンネルの決まりと合わない）"
  fi
}

check_apk_fields() {
  local apk="$1" text field value analyzer
  analyzer="$(android_tool apkanalyzer)" || die "apkanalyzer が無いので APK の BuildConfig を検査できない"
  text="$("$analyzer" dex code --class dev.ashiato.collector.BuildConfig "$apk" 2>/dev/null)" \
    || die "$(basename "$apk") の BuildConfig が読めない"
  local found=0
  while IFS='|' read -r field value; do
    [[ -z "$field" ]] && continue
    found=$((found + 1))
    [[ -z "$value" ]] || die "$(basename "$apk") の $field が空でない"
  done < <(sed -nE 's/^\.field public static final (BASE_URL|API_TOKEN|USER_ID):[^=]+ = "(.*)"$/\1|\2/p' <<<"$text")
  [[ "$found" == 3 ]] || die "$(basename "$apk") の BuildConfig の接続先項目が $found 個しか読めない"
  local update_url
  update_url="$(sed -nE 's/^\.field public static final UPDATE_CHECK_URL:[^=]+ = "(.*)"$/\1/p' <<<"$text")"
  [[ "$update_url" == "https://api.github.com" ]] || die "$(basename "$apk") の更新確認先が配布元でない: $update_url"
}

check_windows_contents() {
  local archive="$1" entries text
  entries="$(/usr/bin/unzip -l "$archive" | awk 'NR > 3 { sub(/^ +[0-9]+ +[0-9-]+ +[0-9:]+ +/, ""); sub(/[[:space:]]+$/, ""); if ($0 != "") print }' | sed '$d')" || die "Windows の zip が読めない: $(basename "$archive")"
  grep -Fxq 'ashiato-server.exe' <<<"$entries" || die "Windows の zip にサーバが無い"
  grep -Fxq 'ashiato-setup.exe' <<<"$entries" || die "Windows の zip にインストーラが無い"
  grep -Fxq 'ashiato-updater.exe' <<<"$entries" || die "Windows の zip に更新係が無い"
  grep -Fxq 'db-roles.sql' <<<"$entries" || die "Windows の zip に db-roles.sql が無い"
  grep -Eq '^pgsql/bin/postgres\.exe$' <<<"$entries" || die "Windows の zip に PostgreSQL が無い"
  # 毎日と毎週のバックアップを取る・組み直す道具（ST30）。pg_verifybackup は同じ場所の pg_waldump が要る
  local tool
  for tool in pg_basebackup pg_combinebackup pg_verifybackup pg_waldump; do
    grep -Fxq "pgsql/bin/$tool.exe" <<<"$entries" || die "Windows の zip に pgsql/bin/$tool.exe が無い"
  done
  # 同梱の PostgreSQL（EDB の MSVC の組み立て）が読む DLL が、読む側から見える置き場か Windows の一覧にあること（D33（仮）・review R28・CH28 D2）
  local dll_out
  dll_out="$("$root/tools/release/check-dll-imports.sh" "$archive" 2>&1)" || die "Windows の zip の読み込む DLL の検査で落ちた: $dll_out"
  # 拠点外の写しの道具（ST31）。番号付きの release と nightly の zip にも要る（review R75）
  grep -Fxq 'restic/restic.exe' <<<"$entries" || die 'Windows の zip に restic/restic.exe が無い'
  grep -Eq '(^|/)web/|(^|/)admin/' <<<"$entries" && die "Windows の zip に管理画面の配布物がある" || true
  # 同梱した PostgreSQL の許諾（ST55 D13・申し送り C12）。PostgreSQL があるなら、根の THIRD-PARTY-NOTICES.txt に見出しがある
  if grep -Eq '^pgsql/' <<<"$entries"; then
    grep -Fxq 'THIRD-PARTY-NOTICES.txt' <<<"$entries" || die 'Windows の zip に THIRD-PARTY-NOTICES.txt が無い（同梱の PostgreSQL の許諾）'
    local notices
    notices="$(/usr/bin/unzip -p "$archive" THIRD-PARTY-NOTICES.txt)"
    grep -Eq '^== PostgreSQL$' <<<"$notices" || die 'THIRD-PARTY-NOTICES.txt に PostgreSQL の許諾の見出しが無い'
    grep -Eq '^== Microsoft Visual C\+\+ Runtime$' <<<"$notices" || die 'THIRD-PARTY-NOTICES.txt に VC の実行時の DLL の見出しが無い'
    grep -Eq '^== rustls ' <<<"$notices" || die 'THIRD-PARTY-NOTICES.txt に更新係の rustls の見出しが無い'
    grep -Fxq '== restic' <<<"$notices" || die 'THIRD-PARTY-NOTICES.txt に restic の見出しが無い'
    # 許諾の一覧の VC ランタイムの名前と、zip の pgsql/bin の VC ランタイムの DLL の名前が同じこと（CH28 D7（仮））
    local listed present extra lacking
    listed="$(sed -n '/^== Microsoft Visual C++ Runtime$/,/^==/{s/^files: //p}' <<<"$notices" | tr ',' '\n' | sed -E 's/^[[:space:]]+//; s/[[:space:]]+$//; s#^pgsql\\bin\\##' | grep -v '^$' | tr 'A-Z' 'a-z' | sort -u || true)"
    present="$(sed -nE 's#^pgsql/bin/((vcruntime|msvcp|concrt)[^/]*\.dll)$#\1#Ip' <<<"$entries" | tr 'A-Z' 'a-z' | sort -u)"
    # 空の側を printf '%s\n' で渡すと空の 1 行が差に出て、示す名前が空になる。名前の無い行は比べない（code.md R9）
    [[ -n "$listed" ]] || die 'THIRD-PARTY-NOTICES.txt の VC ランタイムの節に files: の行（pgsql\bin\<名前>）が無い'
    extra="$(comm -13 <(grep -v '^$' <<<"$listed" || true) <(grep -v '^$' <<<"$present" || true) | tr '\n' ' ')"
    lacking="$(comm -23 <(grep -v '^$' <<<"$listed" || true) <(grep -v '^$' <<<"$present" || true) | tr '\n' ' ')"
    [[ -z "$extra" ]] || die "zip に有る VC ランタイムの DLL が許諾の一覧に無い: $extra"
    [[ -z "$lacking" ]] || die "許諾の一覧にある VC ランタイムの DLL が zip に無い: $lacking"
  fi
  local server_text setup_text updater_text entry
  server_text=""; setup_text=""; updater_text=""
  while IFS= read -r entry; do
    case "$entry" in
      ashiato-server.exe|*/ashiato-server.exe) server_text+="$(/usr/bin/unzip -p "$archive" "$entry" 2>/dev/null | strings || true)"$'\n' ;;
      ashiato-setup.exe|*/ashiato-setup.exe) setup_text+="$(/usr/bin/unzip -p "$archive" "$entry" 2>/dev/null | strings || true)"$'\n' ;;
      ashiato-updater.exe|*/ashiato-updater.exe) updater_text+="$(/usr/bin/unzip -p "$archive" "$entry" 2>/dev/null | strings || true)"$'\n' ;;
    esac
  done <<<"$entries"
  grep -Fq 'ASHIATO_SETUP_TEST_' <<<"$setup_text" && die 'Windows のインストーラに試験差し込みがある'
  grep -Fq 'ASHIATO_SERVICE_TEST_' <<<"$server_text" && die 'Windows のサーバに試験差し込みがある'
  grep -Fq 'ASHIATO_SERVER_TEST_' <<<"$server_text" && die 'Windows のサーバに試験差し込みがある'
  grep -Fq 'backup run [--full]' <<<"$server_text" && die 'Windows のサーバに試験の組み立てだけの口 backup run がある'
  grep -Fq 'ASHIATO_UPDATER_TEST_' <<<"$updater_text" && die 'Windows の更新係に試験差し込みがある'
  grep -Fq 'settings/test-hooks.json' <<<"$updater_text" && die 'Windows の更新係に試験用設定ファイルの差し込みがある'
  grep -Fq 'https://api.github.com/repos/rai-256/ashiato/releases?per_page=20' <<<"$updater_text" || die 'Windows の更新係に GitHub releases の宛先が無い'
  # Rust の 2 つは VC の実行時を静的に持つ（.cargo/config.toml の crt-static）。DLL は pgsql\bin にだけあり、
  # 根の 2 つが VCRUNTIME140.dll を読むと、まっさらな Windows ではインストーラが起きない（D33（仮）・review N1）
  local exe
  for exe in ashiato-server.exe ashiato-setup.exe ashiato-updater.exe; do
    /usr/bin/unzip -p "$archive" "$exe" 2>/dev/null | strings | grep -Ei '(vcruntime|msvcp)1[0-9]{2}[_0-9]*\.dll' >/dev/null &&
      die "Windows の zip の $exe が VC の実行時の DLL を読む（crt-static で組んでいない）"
  done
  return 0
}

check_collector_windows_contents() {
  local archive="$1" entries text
  entries="$(/usr/bin/unzip -l "$archive" | awk 'NR > 3 { sub(/^ +[0-9]+ +[0-9-]+ +[0-9:]+ +/, ""); sub(/[[:space:]]+$/, ""); if ($0 != "") print }' | sed '$d')" || die "PC の収集アプリの zip が読めない"
  grep -Eq '(^|/)ashiato-collector-windows(\.exe)?$' <<<"$entries" || die 'PC の収集アプリの zip に実行ファイルが無い'
  text="$(/usr/bin/unzip -p "$archive" ashiato-collector-windows.exe 2>/dev/null | strings || true)"
  grep -Fq 'ASHIATO_COLLECTOR_TEST_UPDATE_URL' <<<"$text" && die '配る PC の収集アプリに試験差し込みがある'
  grep -Fq 'ASHIATO_COLLECTOR_TEST_UPDATE_NO_ALIVE' <<<"$text" && die '配る PC の収集アプリに試験差し込みがある'
  grep -Fq 'ASHIATO_COLLECTOR_TEST_ALIVE_WATCH_MS' <<<"$text" && die '配る PC の収集アプリに試験差し込みがある'
  grep -Fq 'ASHIATO_COLLECTOR_TEST_LOCK_WAIT_MS' <<<"$text" && die '配る PC の収集アプリに試験差し込みがある'
  grep -Fq 'ASHIATO_COLLECTOR_TEST_TASK_NAME' <<<"$text" && die '配る PC の収集アプリに試験差し込みがある'
  grep -Fq 'ASHIATO_COLLECTOR_TEST_TOAST_LOG' <<<"$text" && die '配る PC の収集アプリに試験差し込みがある'
  grep -Fq 'ASHIATO_COLLECTOR_TEST_VERSION' <<<"$text" && die '配る PC の収集アプリに試験差し込みがある'
  grep -Fq 'ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY' <<<"$text" && die '配る PC の収集アプリに試験用のラベル鍵がある'
  grep -Fq 'https://api.github.com/repos/rai-256/ashiato/releases?per_page=20' <<<"$text" || die '配る PC の収集アプリに GitHub releases の宛先が無い'
  return 0
}

# 署名していない APK（D2（仮））: 署名した APK と同じ組み立ての印を持ち、署名を持たない
check_unsigned_apk() {
  local unsigned="$1" signed="$2" version="$3" name signer entries signed_stamp
  name="$(basename "$unsigned")"
  ARTIFACT_STAMP="$(artifact_stamp "$unsigned" "$version")" || exit 1
  signed_stamp="$(artifact_stamp "$signed" "$version")" || exit 1
  [[ "$ARTIFACT_STAMP" == "$signed_stamp" ]] || die "$name の組み立ての印が署名した APK と違う: $ARTIFACT_STAMP（署名した APK $signed_stamp）"
  check_artifact_files "$unsigned" "$name"
  check_apk_fields "$unsigned"
  # 一覧を先に取る（grep -q が早く閉じると unzip が SIGPIPE で落ち、pipefail が拾う）
  entries="$(/usr/bin/unzip -Z1 "$unsigned")" || die "$name を読めない"
  if grep -Eiq '^META-INF/.*\.(SF|RSA|DSA|EC)$' <<<"$entries"; then die "$name が署名を持つ"; fi
  signer="$(android_tool apksigner)" || die "apksigner が無い"
  if "$signer" verify "$unsigned" >/dev/null 2>&1; then die "$name が署名を持つ"; fi
  return 0
}

# 署名した APK と署名していない APK が、署名のファイル（META-INF の *.SF *.RSA *.DSA *.EC *.MF）以外の項目の名前と CRC で同じか（D18）。
# APK の署名の区画は項目でないので、項目の一覧だけを比べる
apk_same() {
  local signed="$1" unsigned="$2" want got
  [[ -f "$signed" ]] || die "APK が無い: $signed"
  [[ -f "$unsigned" ]] || die "APK が無い: $unsigned"
  entries_without_signature() {
    python3 -I -c '
import re, sys, zipfile
for i in zipfile.ZipFile(sys.argv[1]).infolist():
    if not re.match(r"^META-INF/[^/]*\.(SF|RSA|DSA|EC|MF)$", i.filename, re.I):
        print(i.filename, format(i.CRC, "08x"))
' "$1" | sort
  }
  want="$(entries_without_signature "$unsigned")" || die "$unsigned を読めない"
  got="$(entries_without_signature "$signed")" || die "$signed を読めない"
  [[ -n "$want" && -n "$got" ]] || die "APK の項目を読めない"
  [[ "$want" == "$got" ]] || die "署名のファイル以外の項目が違う: $(diff <(printf '%s\n' "$want") <(printf '%s\n' "$got") | awk -v n=6 'NR<=n' | tr '\n' ' ')"
  echo "OK: 署名のファイル以外の項目が同じ"
}

check_artifacts() {
  local dir="$1" channel=release allow_debug=0 expected_version="" asset_version="" expected_license="" expected cert apk name
  EXPECT_COMMIT=""
  shift
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --channel) channel="$2"; shift 2 ;;
      --allow-debug-key) allow_debug=1; shift ;;
      --expect-version) expected_version="$2"; shift 2 ;;
      --asset-version) asset_version="$2"; shift 2 ;;
      --expect-commit) EXPECT_COMMIT="$2"; shift 2 ;;
      --expect-license) expected_license="$2"; shift 2 ;;
      *) die "不明な引数: $1" ;;
    esac
  done
  if [[ -z "$expected_license" ]]; then expected_license="$root/LICENSE"; fi
  [[ -f "$expected_license" ]] || { echo "NG: 期待する LICENSE が無い: $expected_license" >&2; exit 2; }
  EXPECTED_LICENSE="$expected_license"
  [[ -d "$dir" ]] || die "配布物の置き場が無い: $dir"
  if [[ -z "$expected_version" ]]; then
    expected_version="$(find "$dir" -maxdepth 1 -type f -printf '%f\n' | sed -nE \
      -e '/-unsigned\.apk$/d' \
      -e 's/^ashiato-server-(.*)-linux-x86_64\.tar\.gz$/\1/p' \
      -e 's/^ashiato-server-(.*)-windows-x86_64\.zip$/\1/p' \
      -e 's/^ashiato-collector-windows-(.*)-x86_64\.zip$/\1/p' \
      -e 's/^ashiato-collector-dev-(.*)\.apk$/\1/p' \
      -e 's/^ashiato-collector-(.*)\.apk$/\1/p' | awk -v n=1 'NR<=n')"
  fi
  if [[ -z "$expected_version" && -n "$asset_version" ]]; then expected_version="${asset_version%-build}"; fi
  [[ -n "$expected_version" ]] || die "版番号を名前から読めない"
  # 名前の版（番号の組み立ては <番号>-build）。組み立ての印の版番号は expected_version のまま（D6）
  [[ -n "$asset_version" ]] || asset_version="$expected_version"
  [[ -z "$EXPECT_COMMIT" || "$EXPECT_COMMIT" =~ ^[0-9a-f]{40}$ ]] || die "--expect-commit が 40 桁の 16 進でない: $EXPECT_COMMIT"
  local -a expected_names=(
    "ashiato-server-${asset_version}-linux-x86_64.tar.gz"
    "ashiato-server-${asset_version}-windows-x86_64.zip"
    "ashiato-collector-windows-${asset_version}-x86_64.zip"
  )
  if [[ "$channel" == nightly ]]; then
    expected_names+=("ashiato-collector-dev-${asset_version}.apk")
  else
    expected_names+=("ashiato-collector-${asset_version}.apk")
  fi
  EXPECTED_VERSION="$expected_version"
  # 署名していない APK は番号の下書きの置き場（--allow-debug-key の検査）にだけ置く。公開へ上げる置き場にあれば落とす（D2（仮）・code.md R17）
  if [[ "$allow_debug" != 1 ]]; then
    for name in "$dir"/*-unsigned.apk; do
      [[ -e "$name" ]] && die "署名していない APK は下書きの置き場にだけ置く（公開する置き場にある）: $(basename "$name")"
    done
  fi
  for name in "${expected_names[@]}"; do
    [[ -f "$dir/$name" ]] || die "欠けた配布物: $name"
    ARTIFACT_STAMP="$(artifact_stamp "$dir/$name" "$expected_version")" || exit 1
    check_artifact_files "$dir/$name" "$name"
    if [[ "$name" == ashiato-server-*-windows-x86_64.zip ]]; then
      echo '== Scenario: Windows の配布物にインストーラと PostgreSQL が入り、管理画面は入らない'
      check_windows_contents "$dir/$name"
      echo '== Scenario: 組んだ Windows の配布物は、読み込む DLL が全部そろっている'
      # 一覧は変数に取ってから比べる（grep -q が先に抜けて unzip が SIGPIPE になるのを避ける）
      local vc zip_listing vc_names
      zip_listing="$(/usr/bin/unzip -Z1 "$dir/$name")" || die "$name の一覧を読めない"
      # 名前は build.sh の vc_runtime_dlls から読む（並びは 1 つ。code.md R8）
      vc_names="$("$root/tools/release/build.sh" --print-vc-runtime-dlls)" || die 'build.sh から VC ランタイムの名前を読めない'
      for vc in $vc_names; do
        grep -Fxq "pgsql/bin/$vc" <<<"$zip_listing" || die "$name の pgsql/bin に $vc が無い"
      done
    fi
    if [[ "$name" == ashiato-collector-windows-*-x86_64.zip ]]; then
      echo '== Scenario: 配る組み立ては宛先を変える口を持たない'
      check_collector_windows_contents "$dir/$name"
    fi
  done
  local windows_archive="$dir/ashiato-server-${asset_version}-windows-x86_64.zip"
  local server_stamp installer_stamp windows_text
  server_stamp="$(artifact_stamp "$windows_archive" "$expected_version")"
  installer_stamp="$(/usr/bin/unzip -p "$windows_archive" ashiato-setup.exe 2>/dev/null | strings | grep -Eo "${expected_version//./\\.}\\+[0-9a-f]{40}" | sort -u)"
  [[ "$server_stamp" == "$installer_stamp" ]] || die 'Windows のサーバとインストーラの版印が違う'
  local updater_stamp
  updater_stamp="$(/usr/bin/unzip -p "$windows_archive" ashiato-updater.exe 2>/dev/null | strings | grep -Eo "${expected_version//./\\.}\\+[0-9a-f]{40}" | sort -u)"
  [[ "$server_stamp" == "$updater_stamp" ]] || die 'Windows のサーバと更新係の版印が違う'
  windows_text="$(/usr/bin/unzip -p "$windows_archive" ashiato-server.exe ashiato-setup.exe ashiato-updater.exe 2>/dev/null | strings || true)"
  grep -Fq 'ASHIATO_SETUP_TEST_' <<<"$windows_text" && die '配るインストーラに試験差し込みがある'
  grep -Fq 'ASHIATO_SETUP_TEST_LABEL_PUBKEY' <<<"$windows_text" && die '配るインストーラに試験用のラベル鍵がある'
  grep -Fq 'ASHIATO_SERVICE_TEST_' <<<"$windows_text" && die '配るサーバに試験差し込みがある'
  grep -Fq 'ASHIATO_SERVER_TEST_' <<<"$windows_text" && die '配るサーバに試験差し込みがある'
  grep -Fq 'backup run [--full]' <<<"$windows_text" && die '配るサーバに試験の組み立てだけの口 backup run がある'
  local linux_archive="$dir/ashiato-server-${asset_version}-linux-x86_64.tar.gz"
  if [[ -f "$linux_archive" ]]; then
    local linux_entries
    linux_entries="$(tar -tzf "$linux_archive")"
    echo '== Scenario: Linux の配布物は PostgreSQL を持たない'
    grep -Eq '(^|/)pgsql(/|$)|(^|/)ashiato-setup|(^|/)ashiato-updater' <<<"$linux_entries" && die 'Linux の配布物に PostgreSQL、インストーラ、または更新係がある' || true
  fi
  if [[ "$channel" == nightly ]]; then
    apk="$dir/ashiato-collector-dev-${asset_version}.apk"
    for name in "$dir"/*.apk; do
      [[ -e "$name" ]] || continue
      [[ "$(basename "$name")" == "$(basename "$apk")" ]] || die "nightly に想定外の APK がある: $(basename "$name")"
    done
    check_apk_fields "$apk"
    if [[ "$allow_debug" != 1 ]]; then
      local signer
      signer="$(android_tool apksigner)" || die "apksigner が無い"
      cert="$(apk_cert_sha256 "$signer" "$apk")"
      [[ -n "${ASHIATO_EXPECT_CERT_SHA256:-}" && "$cert" == "$ASHIATO_EXPECT_CERT_SHA256" ]] || die "APK の署名の指紋が期待値と違う"
    fi
  else
    apk="$dir/ashiato-collector-${asset_version}.apk"
    check_apk_fields "$apk"
    if [[ "$allow_debug" != 1 ]]; then
      local signer
      signer="$(android_tool apksigner)" || die "apksigner が無い"
      cert="$(apk_cert_sha256 "$signer" "$apk")"
      local expect_cert
      expect_cert="$(official_cert_sha256 "$official_cert_file")" || die "正式な証明書の照合番号のファイル official-cert.sha256 が無いか形が違い、APK の署名の指紋を照らせない"
      [[ "$cert" == "$expect_cert" ]] || die "APK の署名の指紋が照合番号のファイルと違う"
    fi
  fi
  # 番号の置き場（D2（仮））: 署名していない APK があれば、debug の鍵の APK と同じ組み立てで、署名を持たないことを見る
  local unsigned="$dir/ashiato-collector-${asset_version}-unsigned.apk"
  if [[ "$channel" != nightly && -f "$unsigned" ]]; then
    check_unsigned_apk "$unsigned" "$dir/ashiato-collector-${asset_version}.apk" "$expected_version"
  fi
  echo "OK: $channel の配布物を検査した（版 $expected_version・名前の版 $asset_version）"
}

range_self_test() {
  local work clone
  work="$(mktemp -d "${TMPDIR:-/tmp}/gradle-range.XXXXXX")"
  trap 'rm -rf "$work"' RETURN
  clone="$work/clone"
  git clone -q --local --no-hardlinks "$root" "$clone"
  echo "== Scenario: 桁を超える版番号では、携帯の組み立てが失敗する"
  # 出所 0.0.1・左の数字のファイル 0 の写しの木に、真ん中の数字が上限 999 を超える番号（左は MAJOR と同じ）を渡す
  sed -i 's/^version = "[^"]*"/version = "0.0.1"/' "$clone/Cargo.toml"
  printf '0\n' >"$clone/tools/release/MAJOR"
  local output
  if output=$(cd "$clone/collector-android" && ASHIATO_BUILD_VERSION=0.1000.0 ./gradlew --no-build-cache --no-configuration-cache -q :app:assembleDebug 2>&1); then
    die "桁を超えた版番号の検査が成功した"
  fi
  grep -Fq '真ん中の数字が上限 999 を超えた' <<<"$output" || die "Gradle が真ん中の数字の超過以外の理由で失敗した: $output"
  echo "OK: 桁を超えた版番号を Gradle の版検査が拒否した"
}

# 自己試験が追跡中の lib.rs を一時に書き換えている間だけ控えを持ち、どこで終わっても戻す（final review R16）
SELF_TEST_WORK=""
SELF_TEST_LIB_BACKUP=""
SELF_TEST_LIB="$root/crates/server/src/lib.rs"
self_test_cleanup() {
  if [[ -n "$SELF_TEST_LIB_BACKUP" ]]; then
    cp "$SELF_TEST_LIB_BACKUP" "$SELF_TEST_LIB"
    SELF_TEST_LIB_BACKUP=""
  fi
  [[ -z "$SELF_TEST_WORK" ]] || rm -rf "$SELF_TEST_WORK"
}

self_test() {
  echo "== Scenario: 配る形の実行ファイルは、試験の鍵の環境変数の名前を持たない"
  echo "== Scenario: 携帯の配る APK の宛先は配布元である"
  local work; work="$(mktemp -d "${TMPDIR:-/tmp}/artifact-self-test.XXXXXX")"
  SELF_TEST_WORK="$work"
  trap self_test_cleanup EXIT
  trap 'self_test_cleanup; exit 130' INT TERM
  "$root/tools/release/check-dll-imports.sh" --self-test
  "$root/tools/release/build.sh" --self-test-vc-runtime
  "$root/tools/release/build.sh" --self-test-restic
  # apksigner の出力の形は build-tools の版で違う（36.x: `Signer #1 …`、37.0.0: `V2 Signer: …`。CI の runner は 37）。
  # 手元の SDK の版に依らず、両方の形を読めることを固定の文字列で確かめる
  local fp=54b02d70bc1ee41c22df5c9bccafd3bc2de77a99e2b14c16ff15842beeb2136c
  [[ "$(printf 'Signer #1 certificate DN: CN=x\nSigner #1 certificate SHA-256 digest: %s\nSigner #1 certificate SHA-1 digest: 00\n' "$fp" | apk_cert_from_print_certs)" == "$fp" ]] \
    || die 'apksigner 36 の形の指紋を読めない'
  [[ "$(printf 'V2 Signer: certificate DN: CN=x\nV2 Signer: certificate SHA-256 digest: %s\nV2 Signer: certificate SHA-1 digest: 00\n' "$fp" | apk_cert_from_print_certs)" == "$fp" ]] \
    || die 'apksigner 37 の形の指紋を読めない'
  [[ "$(printf 'Signer (minSdkVersion=24, maxSdkVersion=32) certificate DN: CN=x\nSigner (minSdkVersion=24, maxSdkVersion=32) certificate SHA-256 digest: %s\nSigner (minSdkVersion=24, maxSdkVersion=32) certificate SHA-1 digest: 00\n' "$fp" | apk_cert_from_print_certs)" == "$fp" ]] \
    || die 'apksigner の SDK 範囲付きの形の指紋を読めない'
  [[ "$(printf 'V2 Scheme Signer: certificate DN: CN=x\nV2 Scheme Signer: certificate SHA-256 digest: %s\nV2 Scheme Signer: certificate SHA-1 digest: 00\n' "$fp" | apk_cert_from_print_certs)" == "$fp" ]] \
    || die 'apksigner の署名者名が変わる形の指紋を読めない'
  # 版番号は生きた出所の版から組む（出所の版を上げても壊れない。final review R10）
  local v; v="$("$root/tools/release/version.sh" source)"
  # 偽の配布物の依存の一覧。rust-std のほかに、自分の本文を持つ Rust と Node の部品を 1 つずつ持つ
  fake_notices() { printf '== rust-std 1\nLicense: MIT OR Apache-2.0\n\n== anyhow 1.0.0\nLicense: MIT\nMIT License of anyhow\n\n== react 18.0.0\nLicense: MIT\nMIT License of react\n\n== rustls 1.0.0\nLicense: MIT\nMIT License of rustls\n'; }
  # ST55 の Windows のサーバの zip の形（インストーラ・PostgreSQL・db-roles.sql）に、ST53 の許諾の 3 点を足した偽物。
  # LICENSE と SOURCE.txt は $work の今の中身を写す
  win_fixture() {
    local stage="$1" stamp_file="$2" zip_out="$3" pe="$root/tools/release/fake-pe.py" e
    rm -rf "$stage"; mkdir -p "$stage/pgsql/bin" "$stage/pgsql/lib"
    # 偽物の中身は design D6 の表のとおり（draft.sh の偽の zip と同じ）。印の文字列は --text で末尾に持たせる
    for e in ashiato-server ashiato-setup ashiato-updater; do
      python3 "$pe" "$stage/$e.exe" exe --text "$stamp_file" KERNEL32.dll ws2_32.dll
    done
    printf 'https://api.github.com/repos/rai-256/ashiato/releases?per_page=20\n' >> "$stage/ashiato-updater.exe"
    python3 "$pe" "$stage/pgsql/bin/postgres.exe" exe --text "$stamp_file" VCRUNTIME140.dll libpq.dll KERNEL32.dll
    python3 "$pe" "$stage/pgsql/bin/libpq.dll" dll VCRUNTIME140.dll KERNEL32.dll
    python3 "$pe" "$stage/pgsql/bin/msvcp140.dll" dll VCRUNTIME140.dll VCRUNTIME140_1.dll KERNEL32.dll api-ms-win-crt-runtime-l1-1-0.dll
    python3 "$pe" "$stage/pgsql/bin/vcruntime140.dll" dll KERNEL32.dll api-ms-win-crt-runtime-l1-1-0.dll
    python3 "$pe" "$stage/pgsql/bin/vcruntime140_1.dll" dll KERNEL32.dll api-ms-win-crt-runtime-l1-1-0.dll VCRUNTIME140.dll
    python3 "$pe" "$stage/pgsql/lib/plpgsql.dll" dll postgres.exe VCRUNTIME140.dll KERNEL32.dll
    python3 "$pe" "$stage/pgsql/bin/icudt67.dll" dll
    # 毎日と毎週のバックアップの道具（ST30）。本物と同じく libpq と VC の実行時を読む
    local tool
    for tool in pg_basebackup pg_combinebackup pg_verifybackup pg_waldump; do
      python3 "$pe" "$stage/pgsql/bin/$tool.exe" exe VCRUNTIME140.dll libpq.dll KERNEL32.dll
    done
    # build.sh の vc_runtime_dlls に足した名前も、組み立てと同じに置いて許諾の行に挙げる（code.md R8）
    local vc vc_line=""
    for vc in $("$root/tools/release/build.sh" --print-vc-runtime-dlls); do
      [[ -f "$stage/pgsql/bin/$vc" ]] || python3 "$pe" "$stage/pgsql/bin/$vc" dll KERNEL32.dll
      vc_line+="${vc_line:+, }pgsql\\bin\\$vc"
    done
    cp "$root/tools/db-roles.sql" "$stage/db-roles.sql"
    mkdir -p "$stage/restic"
    python3 "$pe" "$stage/restic/restic.exe" exe KERNEL32.dll
    cp "$work/LICENSE" "$work/SOURCE.txt" "$stage/"
    { fake_notices; printf '\n%s\n' '== PostgreSQL' 'PostgreSQL Database Management System' '== Microsoft Visual C++ Runtime' "files: $vc_line" '' '== restic'; } >"$stage/THIRD-PARTY-NOTICES.txt"
    rm -f "$zip_out"; (cd "$stage" && zip -q -r "$zip_out" .)
  }
  local out="$work/out" real="$work/real"; mkdir -p "$out" "$real"
  printf '%s+0000000000000000000000000000000000000000' "$v" > "$work/missing-stamp"
  cp "$root/LICENSE" "$work/LICENSE"
  fake_notices >"$work/THIRD-PARTY-NOTICES.txt"
  printf 'Commit: 0000000000000000000000000000000000000000\n' >"$work/SOURCE.txt"
  tar -czf "$out/ashiato-server-$v-linux-x86_64.tar.gz" -C "$work" missing-stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  win_fixture "$work/windows" "$work/missing-stamp" "$out/ashiato-server-$v-windows-x86_64.zip"
  /usr/bin/unzip -l "$out/ashiato-server-$v-windows-x86_64.zip" | grep -E '[[:space:]]ashiato-updater\.exe$' >/dev/null || die '偽の Windows zip に更新係が無い'
  mkdir -p "$work/assets/licenses"
  cp "$work/LICENSE" "$work/assets/licenses/LICENSE"
  cp "$work/SOURCE.txt" "$work/assets/licenses/SOURCE.txt"
  cp "$work/THIRD-PARTY-NOTICES.txt" "$work/assets/licenses/THIRD-PARTY-NOTICES.txt"
  cp "$work/missing-stamp" "$work/classes.dex"
  (cd "$work" && zip -q "$out/ashiato-collector-$v.apk" classes.dex assets/licenses/LICENSE assets/licenses/SOURCE.txt assets/licenses/THIRD-PARTY-NOTICES.txt)
  if output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then return 1; fi
  grep -Fq "ashiato-collector-windows-$v-x86_64.zip" <<<"$output" || { echo "$output"; return 1; }
  rm -f "$out"/*
  # Task 7 の追加シナリオは、実ビルドに依存しない小さな配布物で 3 点の検査だけを確認する。
  local mini="$work/mini" mini_tar="$work/mini.tar.gz" mini_zip="$work/mini.zip"
  mkdir -p "$mini"
  cp "$root/LICENSE" "$mini/LICENSE"
  fake_notices >"$mini/THIRD-PARTY-NOTICES.txt"
  printf 'SOURCE\n' >"$mini/SOURCE.txt"
  printf '%s+%040d\n' "$v" 0 >"$mini/stamp"
  tar -czf "$mini_tar" -C "$mini" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  (cd "$mini" && zip -q "$mini_zip" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt)
  EXPECTED_LICENSE="$root/LICENSE" ARTIFACT_STAMP="$v+$(printf '%040d' 0)" EXPECTED_VERSION="$v"
  echo "== Scenario: 許諾のファイルが欠けた配布物は、公開しない"
  tar -czf "$work/missing-notice.tar.gz" -C "$mini" stamp LICENSE SOURCE.txt
  if output=$(check_artifact_files "$work/missing-notice.tar.gz" missing-notice.tar.gz 2>&1); then return 1; fi
  grep -Fq 'THIRD-PARTY-NOTICES.txt' <<<"$output" || { echo "$output"; return 1; }
  echo "== Scenario: 配布物の LICENSE が木の LICENSE と違えば、公開しない"
  printf 'AGPL の全文だけ\n' >"$mini/LICENSE"
  tar -czf "$work/wrong-license.tar.gz" -C "$mini" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  cp "$root/LICENSE" "$mini/LICENSE"
  if output=$(check_artifact_files "$work/wrong-license.tar.gz" wrong-license.tar.gz 2>&1); then return 1; fi
  grep -Fq 'LICENSE が期待値と違う' <<<"$output" || { echo "$output"; return 1; }
  echo "== Scenario: PR の組み立てと下書きの配布物の検査は、head の commit のソースの場所で通る"
  local commit; commit=0123456789abcdef0123456789abcdef01234567
  printf 'Commit: %s\n' "$commit" >"$mini/SOURCE.txt"
  tar -czf "$mini_tar" -C "$mini" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  ARTIFACT_STAMP="$v+$commit" check_artifact_files "$mini_tar" mini.tar.gz >/dev/null
  echo "== Scenario: debug の鍵を許す検査でも、組み立ての印の commit でないソースの場所の配布物は落ちる"
  local bad_source
  for bad_source in "Ref: v$v" 'Commit: main' 'Commit: 0123456' 'Commit: 0123456789abcdef0123456789abcdef01234568'; do
    printf '%s\n' "$bad_source" >"$mini/SOURCE.txt"
    tar -czf "$mini_tar" -C "$mini" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
    if output=$(ARTIFACT_STAMP="$v+$commit" check_artifact_files "$mini_tar" mini.tar.gz 2>&1); then return 1; fi
    grep -Fq 'SOURCE.txt' <<<"$output" || { echo "$output"; return 1; }
  done
  printf 'Commit: %s\n' "$commit" >"$mini/SOURCE.txt"
  echo "== Scenario: Rust の実行ファイルの依存の一覧は、標準ライブラリを含む"
  : >"$mini/THIRD-PARTY-NOTICES.txt"
  tar -czf "$mini_tar" -C "$mini" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  if output=$(check_artifact_files "$mini_tar" mini.tar.gz 2>&1); then return 1; fi
  grep -Fq 'rust-std' <<<"$output" || { echo "$output"; return 1; }
  fake_notices >"$mini/THIRD-PARTY-NOTICES.txt"
  echo "== Scenario: 部品の本文がすべて木の LICENSE と同じ依存の一覧の配布物は、公開しない"
  # Windows のバックスラッシュの置き場で dirname が . に化け、全部の部品に木の LICENSE が入った偽物
  { printf '== rust-std 1\nLicense: MIT OR Apache-2.0\n\n'
    for crate in anyhow serde; do printf '== %s 1.0.0\nLicense: MIT\n' "$crate"; cat "$root/LICENSE"; printf '\n'; done
  } >"$mini/THIRD-PARTY-NOTICES.txt"
  tar -czf "$mini_tar" -C "$mini" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  if output=$(check_artifact_files "$mini_tar" mini.tar.gz 2>&1); then return 1; fi
  grep -Fq '部品の本文がすべて木の LICENSE と同じ' <<<"$output" || { echo "$output"; return 1; }
  # 部品が自分の許諾の本文を持てば通る
  printf '== rust-std 1\nLicense: MIT OR Apache-2.0\n\n== anyhow 1.0.0\nLicense: MIT\nMIT License of anyhow\n' >"$mini/THIRD-PARTY-NOTICES.txt"
  tar -czf "$mini_tar" -C "$mini" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  ARTIFACT_STAMP="$v+$commit" check_artifact_files "$mini_tar" mini.tar.gz >/dev/null
  fake_notices >"$mini/THIRD-PARTY-NOTICES.txt"
  echo "== Scenario: 部品を失った依存の一覧（rust-std だけ・画面の部品の無いサーバ・位置情報の部品の無い携帯）の配布物は、公開しない"
  printf '== rust-std 1\nLicense: MIT OR Apache-2.0\n' >"$mini/THIRD-PARTY-NOTICES.txt"
  tar -czf "$mini_tar" -C "$mini" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  if output=$(ARTIFACT_STAMP="$v+$commit" check_artifact_files "$mini_tar" mini.tar.gz 2>&1); then return 1; fi
  grep -Fq 'rust-std のほかの部品が無い' <<<"$output" || { echo "$output"; return 1; }
  printf '== rust-std 1\nLicense: MIT OR Apache-2.0\n\n== anyhow 1.0.0\nLicense: MIT\nMIT License of anyhow\n' >"$mini/THIRD-PARTY-NOTICES.txt"
  tar -czf "$mini_tar" -C "$mini" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  if output=$(ARTIFACT_STAMP="$v+$commit" check_artifact_files "$mini_tar" "ashiato-server-$v-linux-x86_64.tar.gz" 2>&1); then return 1; fi
  grep -Fq '画面の部品（react）が無い' <<<"$output" || { echo "$output"; return 1; }
  fake_notices >"$mini/THIRD-PARTY-NOTICES.txt"
  tar -czf "$mini_tar" -C "$mini" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  ARTIFACT_STAMP="$v+$commit" check_artifact_files "$mini_tar" "ashiato-server-$v-linux-x86_64.tar.gz" >/dev/null
  local nolocation="$work/nolocation"
  mkdir -p "$nolocation/assets/licenses"
  cp "$root/LICENSE" "$nolocation/assets/licenses/LICENSE"
  printf '== com.google.android.gms:play-services-base 18.0.0\nLicense: x\n(gms の中の第三者)\n' >"$nolocation/assets/licenses/THIRD-PARTY-NOTICES.txt"
  printf 'Commit: %s\n' "$commit" >"$nolocation/assets/licenses/SOURCE.txt"
  (cd "$nolocation" && zip -q "$work/nolocation.apk" assets/licenses/LICENSE assets/licenses/SOURCE.txt assets/licenses/THIRD-PARTY-NOTICES.txt)
  if output=$(EXPECTED_LICENSE="$root/LICENSE" ARTIFACT_STAMP="$v+$commit" check_artifact_files "$work/nolocation.apk" nolocation.apk 2>&1); then return 1; fi
  grep -Fq 'play-services-location が無い' <<<"$output" || { echo "$output"; return 1; }
  echo "== Scenario: 携帯の APK の依存の一覧は、Google のライブラリの中の第三者を含む"
  local apkmini="$work/apkmini"
  mkdir -p "$apkmini/assets/licenses"
  cp "$root/LICENSE" "$apkmini/assets/licenses/LICENSE"
  printf '== com.google.android.gms:play-services-location 21.0.0\nLicense: x\n(gms の中の第三者)\n' >"$apkmini/assets/licenses/THIRD-PARTY-NOTICES.txt"
  printf 'Commit: %s\n' "$commit" >"$apkmini/assets/licenses/SOURCE.txt"
  (cd "$apkmini" && zip -q "$work/mini.apk" assets/licenses/LICENSE assets/licenses/SOURCE.txt assets/licenses/THIRD-PARTY-NOTICES.txt)
  EXPECTED_LICENSE="$root/LICENSE" ARTIFACT_STAMP="$v+$commit" check_artifact_files "$work/mini.apk" mini.apk >/dev/null
  echo "== Scenario: 配布物の LICENSE は、渡した期待する LICENSE と比べる"
  cp "$root/LICENSE" "$work/expected-license"
  printf '%s\n' 'extra expected line' >>"$work/expected-license"
  cp "$work/expected-license" "$mini/LICENSE"
  (cd "$mini" && zip -q -FS "$mini_zip" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt)
  EXPECTED_LICENSE="$work/expected-license" ARTIFACT_STAMP="$v+$commit" check_artifact_files "$mini_zip" mini.zip >/dev/null
  if output=$(EXPECTED_LICENSE="$root/LICENSE" ARTIFACT_STAMP="$v+$commit" check_artifact_files "$mini_zip" mini.zip 2>&1); then return 1; fi
  grep -Fq 'LICENSE が期待値と違う' <<<"$output" || { echo "$output"; return 1; }
  echo "== 実物の release 成果物を組み立てる"
  ASHIATO_BUILD_VERSION="$v" "$root/tools/release/build.sh" server-linux "$real"
  ASHIATO_BUILD_VERSION="$v" "$root/tools/release/build.sh" apk "$real"
  if (cd "$root/collector-android" && ASHIATO_BUILD_VERSION="$v" ./gradlew --no-daemon --no-build-cache --no-configuration-cache -q -PupdateCheckUrl=http://127.0.0.1:1 :app:assembleRelease >/dev/null 2>&1); then
    die 'release の組み立てが -PupdateCheckUrl を受け入れた'
  fi
  # C-02 の release rlib から印を読み、Windows runner の成果物と同じ形の写しにする。
  local stamp
  (cd "$root" && cargo build --release -p ashiato-collector-windows >/dev/null)
  stamp="$(strings -n 8 "${CARGO_TARGET_DIR:-$root/target}/release/libashiato_collector_windows.rlib" | grep -Eo "${v//./\\.}\+[0-9a-f]{40}" | sort -u)"
  [[ -n "$stamp" ]] || die 'C-02 の rlib から組み立ての印が読めない'
  printf '%s' "$stamp" > "$work/stamp"
  printf 'Commit: %s\n' "${stamp#*+}" >"$work/SOURCE.txt"
  fake_notices >"$work/THIRD-PARTY-NOTICES.txt"
  printf 'https://api.github.com/repos/rai-256/ashiato/releases?per_page=20\n' >"$work/ashiato-collector-windows.exe"
  win_fixture "$work/windows-real" "$work/stamp" "$real/ashiato-server-$v-windows-x86_64.zip"
  (cd "$work" && zip -q "$real/ashiato-collector-windows-$v-x86_64.zip" stamp ashiato-collector-windows.exe LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt)
  cp "$real"/* "$out/"
  echo "== Scenario: 配る組み立ては試験の差し込みを持たない"
  local bad_windows="$work/bad-windows"
  mkdir -p "$bad_windows"
  (cd "$bad_windows" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  printf 'ASHIATO_SETUP_TEST_BAD\n' >> "$bad_windows/ashiato-setup.exe"
  printf 'ASHIATO_SERVICE_TEST_BAD\n' >> "$bad_windows/ashiato-server.exe"
  grep -Fq 'ASHIATO_SETUP_TEST_BAD' "$bad_windows/ashiato-setup.exe" || die 'self-test の偽インストーラに試験差し込みが無い'
  (cd "$bad_windows" && zip -q -r "$out/bad-windows.zip" .)
  if output=$(check_windows_contents "$out/bad-windows.zip" 2>&1); then die '試験差し込みのある Windows zip を通した'; fi
  grep -Fq '試験差し込みがある' <<<"$output" || die "試験差し込みが別の理由で落ちた: $output"
  rm -f "$out/bad-windows.zip"
  # 試験の組み立てだけの口（予定を待たずに組を取る）も、単独で落ちる
  rm -rf "$bad_windows"; mkdir -p "$bad_windows"
  (cd "$bad_windows" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  printf 'backup run [--full]\n' >> "$bad_windows/ashiato-server.exe"
  (cd "$bad_windows" && zip -q -r "$out/bad-windows.zip" .)
  if output=$(check_windows_contents "$out/bad-windows.zip" 2>&1); then die 'backup run の口のある Windows zip を通した'; fi
  grep -Fq 'backup run' <<<"$output" || { echo "$output"; die 'backup run の口以外の理由で落ちた'; }
  rm -f "$out/bad-windows.zip"
  # 更新係の試験差し込み・試験用設定ファイル・宛先の欠落も配る形では落ちる
  rm -rf "$bad_windows"; mkdir -p "$bad_windows"
  (cd "$bad_windows" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  printf 'ASHIATO_UPDATER_TEST_BAD\nsettings/test-hooks.json\n' >> "$bad_windows/ashiato-updater.exe"
  (cd "$bad_windows" && zip -q -r "$out/bad-windows.zip" .)
  if output=$(check_windows_contents "$out/bad-windows.zip" 2>&1); then die '更新係の試験差し込みを通した'; fi
  grep -Fq '更新係に試験' <<<"$output" || die "更新係の試験差し込みが別の理由で落ちた: $output"
  rm -f "$out/bad-windows.zip"
  rm -rf "$bad_windows"; mkdir -p "$bad_windows"
  (cd "$bad_windows" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  python3 "$root/tools/release/fake-pe.py" "$bad_windows/ashiato-updater.exe" exe --text "$work/stamp" KERNEL32.dll ws2_32.dll
  (cd "$bad_windows" && zip -q -r "$out/bad-windows.zip" .)
  if output=$(check_windows_contents "$out/bad-windows.zip" 2>&1); then die '宛先の無い更新係を通した'; fi
  grep -Fq 'GitHub releases の宛先が無い' <<<"$output" || die "宛先の無い更新係が別の理由で落ちた: $output"
  rm -f "$out/bad-windows.zip"
  rm -rf "$bad_windows"; mkdir -p "$bad_windows"
  (cd "$bad_windows" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  sed -i 's#https://api.github.com/repos/rai-256/ashiato/releases##g' "$bad_windows/ashiato-updater.exe"
  printf 'https://api.github.com\n' >> "$bad_windows/ashiato-updater.exe"
  (cd "$bad_windows" && zip -q -r "$out/bad-windows.zip" .)
  if output=$(check_windows_contents "$out/bad-windows.zip" 2>&1); then die 'GitHub API だけの更新係を通した'; fi
  grep -Fq 'GitHub releases の宛先が無い' <<<"$output" || die "GitHub API だけの更新係が別の理由で落ちた: $output"
  rm -f "$out/bad-windows.zip"
  rm -rf "$bad_windows"; mkdir -p "$bad_windows"
  (cd "$bad_windows" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  printf 'settings/test-hooks.json\nhttps://api.github.com/repos/rai-256/ashiato/releases\n' >> "$bad_windows/ashiato-updater.exe"
  (cd "$bad_windows" && zip -q -r "$out/bad-windows.zip" .)
  if output=$(check_windows_contents "$out/bad-windows.zip" 2>&1); then die '試験用設定ファイルのある更新係を通した'; fi
  grep -Fq '試験用設定ファイルの差し込み' <<<"$output" || die "試験用設定ファイルが別の理由で落ちた: $output"
  rm -f "$out/bad-windows.zip"
  # 根の実行ファイルが VC の実行時の DLL を読めば落ちる（review N1）
  echo "== Scenario: 根の exe が VC ランタイムを読む文字を持てば、今までどおり落ちる"
  # spec の GIVEN の ashiato-server.exe を含め、根の 3 つそれぞれに当てる（code.md R5）
  local root_exe
  for root_exe in ashiato-server.exe ashiato-setup.exe ashiato-updater.exe; do
    rm -rf "$bad_windows"; mkdir -p "$bad_windows"
    (cd "$bad_windows" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
    printf '\0VCRUNTIME140.dll\0' >> "$bad_windows/$root_exe"
    rm -f "$out/bad-windows.zip"; (cd "$bad_windows" && zip -q -r "$out/bad-windows.zip" .)
    if output=$(check_windows_contents "$out/bad-windows.zip" 2>&1); then die "VC ランタイムを読む文字を持つ $root_exe を通した"; fi
    grep -Fq "$root_exe が VC の実行時の DLL を読む" <<<"$output" || die "$root_exe が別の理由で落ちた: $output"
  done
  rm -f "$out/bad-windows.zip"
  # PostgreSQL を同梱した zip の許諾の見出しが無ければ落ちる（申し送り C12）
  local unnoticed="$work/unnoticed-windows"
  mkdir -p "$unnoticed"
  (cd "$unnoticed" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  printf '%s\n' 'no heading' >"$unnoticed/THIRD-PARTY-NOTICES.txt"
  (cd "$unnoticed" && zip -q -r "$out/unnoticed-windows.zip" .)
  if output=$(check_windows_contents "$out/unnoticed-windows.zip" 2>&1); then die 'PostgreSQL の許諾の見出しの無い依存一覧を通した'; fi
  grep -Fq 'PostgreSQL の許諾の見出し' <<<"$output" || return 1
  rm -f "$unnoticed/THIRD-PARTY-NOTICES.txt" "$out/unnoticed-windows.zip"
  (cd "$unnoticed" && zip -q -r "$out/unnoticed-windows.zip" .)
  if output=$(check_windows_contents "$out/unnoticed-windows.zip" 2>&1); then die 'THIRD-PARTY-NOTICES.txt の無い zip を通した'; fi
  grep -Fq 'THIRD-PARTY-NOTICES.txt が無い' <<<"$output" || return 1
  rm -f "$out/unnoticed-windows.zip"
  # 更新係だけが持つ rustls の節が無い依存一覧は落ちる
  rm -rf "$unnoticed"; mkdir -p "$unnoticed"
  (cd "$unnoticed" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  sed -i '/^== rustls /d' "$unnoticed/THIRD-PARTY-NOTICES.txt"
  (cd "$unnoticed" && zip -q -r "$out/unnoticed-windows.zip" .)
  if output=$(check_windows_contents "$out/unnoticed-windows.zip" 2>&1); then die 'rustls の無い依存一覧を通した'; fi
  # 別の理由（読み込みの検査など）で落ちても緑にしない（code.md R13）
  grep -Fq 'rustls の見出しが無い' <<<"$output" || die "rustls の見出しを消した zip が別の理由で落ちた: $output"
  rm -f "$out/unnoticed-windows.zip"
  # VC の実行時の DLL が無い zip は落ちる（review R28）。読み込みの検査が、抜けた名前を示す
  local nocrt="$work/nocrt-windows"
  mkdir -p "$nocrt"
  (cd "$nocrt" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip" && rm -f pgsql/bin/vcruntime140_1.dll && zip -q -r "$out/nocrt-windows.zip" .)
  if output=$(check_windows_contents "$out/nocrt-windows.zip" 2>&1); then return 1; fi
  grep -Fq 'VCRUNTIME140_1.dll' <<<"$output" || { echo "$output"; return 1; }
  rm -f "$out/nocrt-windows.zip"
  # バックアップの道具が 1 つでも無い zip は落ちる（ST30）
  local missing_tool
  for missing_tool in pg_basebackup pg_combinebackup pg_verifybackup pg_waldump; do
    rm -rf "$nocrt"; mkdir -p "$nocrt"
    (cd "$nocrt" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip" && rm -f "pgsql/bin/$missing_tool.exe" && zip -q -r "$out/nocrt-windows.zip" .)
    if output=$(check_windows_contents "$out/nocrt-windows.zip" 2>&1); then die "$missing_tool の無い Windows zip を通した"; fi
    grep -Fq "pgsql/bin/$missing_tool.exe が無い" <<<"$output" || { echo "$output"; die "$missing_tool 以外の理由で落ちた"; }
    rm -f "$out/nocrt-windows.zip"
  done
  # restic の無い zip は落ちる（ST31。review R75）
  rm -rf "$nocrt"; mkdir -p "$nocrt"
  (cd "$nocrt" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip" && rm -rf restic && zip -q -r "$out/nocrt-windows.zip" .)
  if output=$(check_windows_contents "$out/nocrt-windows.zip" 2>&1); then die 'restic の無い Windows zip を通した'; fi
  grep -Fq 'restic/restic.exe が無い' <<<"$output" || { echo "$output"; die 'restic 以外の理由で落ちた'; }
  rm -f "$out/nocrt-windows.zip"
  echo "== Scenario: 許諾の一覧に zip の VC ランタイムの名前が欠ければ落ちる"
  rm -rf "$unnoticed"; mkdir -p "$unnoticed"
  (cd "$unnoticed" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  sed -i 's#, pgsql\\bin\\vcruntime140_1\.dll##' "$unnoticed/THIRD-PARTY-NOTICES.txt"
  grep -Fq 'vcruntime140_1' "$unnoticed/THIRD-PARTY-NOTICES.txt" && die 'self-test: 許諾の行から名前を抜けていない'
  (cd "$unnoticed" && zip -q -r "$out/unnoticed-windows.zip" .)
  if output=$(check_windows_contents "$out/unnoticed-windows.zip" 2>&1); then die '許諾の一覧に欠けた名前を通した'; fi
  grep -Fq 'vcruntime140_1.dll' <<<"$output" || { echo "$output"; return 1; }
  grep -Fq '許諾の一覧に無い' <<<"$output" || { echo "$output"; return 1; }
  rm -f "$out/unnoticed-windows.zip"
  # files: の行が無い節は、空の名前でなく、行が無いと示して落ちる（code.md R9）
  rm -rf "$unnoticed"; mkdir -p "$unnoticed"
  (cd "$unnoticed" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  sed -i '/^files: /d' "$unnoticed/THIRD-PARTY-NOTICES.txt"
  (cd "$unnoticed" && zip -q -r "$out/unnoticed-windows.zip" .)
  if output=$(check_windows_contents "$out/unnoticed-windows.zip" 2>&1); then die '許諾の files: の行が無い zip を通した'; fi
  grep -Fq 'files: の行' <<<"$output" || { echo "$output"; return 1; }
  rm -f "$out/unnoticed-windows.zip"
  echo "== Scenario: 許諾の一覧が zip に無い VC ランタイムの名前を挙げれば落ちる"
  rm -rf "$unnoticed"; mkdir -p "$unnoticed"
  (cd "$unnoticed" && unzip -q "$out/ashiato-server-$v-windows-x86_64.zip")
  sed -i 's#^\(files: .*\)$#\1, pgsql\\bin\\concrt140.dll#' "$unnoticed/THIRD-PARTY-NOTICES.txt"
  grep -Fq 'concrt140.dll' "$unnoticed/THIRD-PARTY-NOTICES.txt" || die 'self-test: 許諾の行へ名前を足せていない'
  (cd "$unnoticed" && zip -q -r "$out/unnoticed-windows.zip" .)
  if output=$(check_windows_contents "$out/unnoticed-windows.zip" 2>&1); then die '許諾の一覧にだけある名前を通した'; fi
  grep -Fq 'concrt140.dll' <<<"$output" || { echo "$output"; return 1; }
  grep -Fq 'zip に無い' <<<"$output" || { echo "$output"; return 1; }
  rm -f "$out/unnoticed-windows.zip"
  echo "== Scenario: インストーラとサーバの版番号はそろう"
  local windows_name="ashiato-server-$v-windows-x86_64.zip" windows_saved="$work/windows-saved.zip"
  cp "$out/$windows_name" "$windows_saved"
  rm -rf "$work/mismatched-windows"; mkdir -p "$work/mismatched-windows"
  (cd "$work/mismatched-windows" && unzip -q "$windows_saved")
  printf '%s+1111111111111111111111111111111111111111\n' "$v" >"$work/mismatched-windows/ashiato-setup.exe"
  (cd "$work/mismatched-windows" && zip -q -r "$out/$windows_name" .)
  if output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then return 1; fi
  grep -Eiq '版印|版番号' <<<"$output" || { echo "$output"; return 1; }
  cp "$windows_saved" "$out/$windows_name"
  expected_names=(
    ashiato-server-$v-linux-x86_64.tar.gz
    ashiato-server-$v-windows-x86_64.zip
    ashiato-collector-$v.apk
    ashiato-collector-windows-$v-x86_64.zip
  )
  mapfile -t actual_names < <(find "$out" -maxdepth 1 -type f -printf '%f\n' | sort)
  mapfile -t sorted_expected < <(printf '%s\n' "${expected_names[@]}" | sort)
  [[ "${actual_names[*]}" == "${sorted_expected[*]}" ]] || die "release の配布物の名前または個数が違う"
  echo "== heavy artifact regression: missing notice"
  cp "$out/ashiato-server-$v-linux-x86_64.tar.gz" "$work/missing-notice.tar.gz"
  tar -czf "$work/missing-only.tar.gz" -C "$work" stamp LICENSE SOURCE.txt
  cp "$work/missing-only.tar.gz" "$out/ashiato-server-$v-linux-x86_64.tar.gz"
  if output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then return 1; fi
  grep -Fq 'THIRD-PARTY-NOTICES.txt' <<<"$output" || { echo "$output"; return 1; }
  cp "$work/missing-notice.tar.gz" "$out/ashiato-server-$v-linux-x86_64.tar.gz"
  cp "$out/ashiato-server-$v-linux-x86_64.tar.gz" "$work/good-linux.tar.gz"
  echo "== heavy artifact regression: wrong license"
  printf 'AGPL の全文だけ\n' >"$work/wrong-license"
  cp "$work/wrong-license" "$work/LICENSE"
  tar -czf "$out/ashiato-server-$v-linux-x86_64.tar.gz" -C "$work" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  cp "$root/LICENSE" "$work/LICENSE"
  if output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then return 1; fi
  grep -Fq 'LICENSE が期待値と違う' <<<"$output" || { echo "$output"; return 1; }
  cp "$work/good-linux.tar.gz" "$out/ashiato-server-$v-linux-x86_64.tar.gz"
  echo "== heavy artifact regression: matching source commit"
  check_artifacts "$out" --allow-debug-key --expect-version "$v" >/dev/null
  echo "== heavy artifact regression: bad source"
  printf 'Ref: v%s\n' "$v" >"$work/SOURCE.txt"
  tar -czf "$out/ashiato-server-$v-linux-x86_64.tar.gz" -C "$work" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  if output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then return 1; fi
  grep -Fq 'SOURCE.txt' <<<"$output" || { echo "$output"; return 1; }
  cp "$work/good-linux.tar.gz" "$out/ashiato-server-$v-linux-x86_64.tar.gz"
  printf 'Commit: %s\n' "${stamp#*+}" >"$work/SOURCE.txt"
  echo "== Scenario: ソースの場所がチャンネルの決まりと合わない配布物は、公開しない"
  # 1 つ目: SOURCE.txt が commit でなく印 v<番号>。2 つ目: 組み立ての印と同じだが、渡した期待する commit と違う commit
  printf 'Ref: v%s\n' "$v" >"$work/SOURCE.txt"
  tar -czf "$out/ashiato-server-$v-linux-x86_64.tar.gz" -C "$work" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  if output=$(check_artifacts "$out" --channel beta --expect-version "$v" --expect-commit "${stamp#*+}" 2>&1); then return 1; fi
  grep -Fq 'SOURCE.txt' <<<"$output" || { echo "$output"; return 1; }
  printf 'Commit: %s\n' "${stamp#*+}" >"$work/SOURCE.txt"
  tar -czf "$out/ashiato-server-$v-linux-x86_64.tar.gz" -C "$work" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  if output=$(check_artifacts "$out" --channel beta --expect-version "$v" --expect-commit 1111111111111111111111111111111111111111 2>&1); then return 1; fi
  grep -Fq 'SOURCE.txt' <<<"$output" || { echo "$output"; return 1; }
  cp "$work/good-linux.tar.gz" "$out/ashiato-server-$v-linux-x86_64.tar.gz"
  echo "== heavy artifact regression: rust std"
  : >"$work/THIRD-PARTY-NOTICES.txt"
  tar -czf "$out/ashiato-server-$v-linux-x86_64.tar.gz" -C "$work" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  if output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then return 1; fi
  grep -Fq 'rust-std' <<<"$output" || { echo "$output"; return 1; }
  cp "$work/good-linux.tar.gz" "$out/ashiato-server-$v-linux-x86_64.tar.gz"
  fake_notices >"$work/THIRD-PARTY-NOTICES.txt"
  echo "== heavy artifact regression: gms notices"
  cp "$out/ashiato-collector-$v.apk" "$work/no-gms.apk"
  /usr/bin/zip -q -d "$work/no-gms.apk" 'assets/licenses/THIRD-PARTY-NOTICES.txt'
  mkdir -p "$work/gms-missing/assets/licenses"
  : >"$work/gms-missing/assets/licenses/THIRD-PARTY-NOTICES.txt"
  (cd "$work/gms-missing" && /usr/bin/zip -q "$work/no-gms.apk" assets/licenses/THIRD-PARTY-NOTICES.txt)
  cp "$work/no-gms.apk" "$out/ashiato-collector-$v.apk"
  if output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then return 1; fi
  grep -Fq 'gms' <<<"$output" || { echo "$output"; return 1; }
  cp "$real/ashiato-collector-$v.apk" "$out/ashiato-collector-$v.apk"
  echo "== Scenario: 4 つの配布物は、許諾・依存の一覧・ソースの場所を持つ"
  check_artifacts "$out" --allow-debug-key --expect-version "$v" >/dev/null
  echo "== heavy artifact regression: expected license"
  cp "$root/LICENSE" "$work/expected-license"
  check_artifacts "$out" --allow-debug-key --expect-version "$v" --expect-license "$work/expected-license" >/dev/null
  echo "== Scenario: .dirty の印を持つ配布物があれば公開しない"
  cp "$SELF_TEST_LIB" "$work/server-lib.rs"
  SELF_TEST_LIB_BACKUP="$work/server-lib.rs"
  printf '%s\n' '// self-test dirty' >> "$SELF_TEST_LIB"
  local dirty_rc=0
  CARGO_TARGET_DIR="$work/dirty-target" ASHIATO_BUILD_VERSION="$v" "$root/tools/release/build.sh" server-linux "$work/dirty" || dirty_rc=$?
  cp "$SELF_TEST_LIB_BACKUP" "$SELF_TEST_LIB"
  SELF_TEST_LIB_BACKUP=""
  [[ "$dirty_rc" == 0 ]] || return 1
  cp "$work/dirty/ashiato-server-$v-linux-x86_64.tar.gz" "$out/"
  if output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then return 1; fi
  grep -Fq "ashiato-server-$v-linux-x86_64.tar.gz" <<<"$output" || { echo "$output"; return 1; }
  grep -Fq '.dirty' <<<"$output" || { echo "$output"; return 1; }
  cp "$real/ashiato-server-$v-linux-x86_64.tar.gz" "$out/"
  echo "== Scenario: .debug の印を持つ配布物があれば公開しない"
  cp "$real/ashiato-collector-$v.apk" "$out/ashiato-collector-$v.apk"
  printf '%s.debug\n' "$stamp" >"$work/classes.dex"
  (cd "$work" && zip -q "$out/ashiato-collector-$v.apk" classes.dex)
  if output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then return 1; fi
  grep -Fq "ashiato-collector-$v.apk" <<<"$output"
  grep -Fq '.debug' <<<"$output"
  cp "$real/ashiato-collector-$v.apk" "$out/"
  echo "== Scenario: 資格情報を焼き込んだ APK があれば公開せず、値を示さない"
  (cd "$root/collector-android" && ASHIATO_BUILD_VERSION="$v" ./gradlew --no-daemon --no-build-cache --no-configuration-cache -Pkotlin.incremental=false -q \
    -Pashiato.baseUrl= -Pashiato.apiToken=secret-token-for-test -Pashiato.userId= :app:assembleRelease)
  cp "$root/collector-android/app/build/outputs/apk/release/app-release.apk" "$out/ashiato-collector-$v.apk"
  mkdir -p "$work/credential-assets/assets/licenses"
  for license_file in LICENSE THIRD-PARTY-NOTICES.txt SOURCE.txt; do
    /usr/bin/unzip -p "$real/ashiato-collector-$v.apk" "assets/licenses/$license_file" >"$work/credential-assets/assets/licenses/$license_file"
  done
  (cd "$work/credential-assets" && zip -q "$out/ashiato-collector-$v.apk" assets/licenses/LICENSE assets/licenses/THIRD-PARTY-NOTICES.txt assets/licenses/SOURCE.txt)
  if output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then return 1; fi
  grep -Fq API_TOKEN <<<"$output" || { echo "$output"; return 1; }
  if grep -Fq secret-token-for-test <<<"$output"; then
    echo "資格情報の値が検査出力に漏れた" >&2
    return 1
  fi
  cp "$real/ashiato-collector-$v.apk" "$out/"
  echo "== Scenario: 綺麗な release で資格情報の無い配布物は、検査を通る"
  if ! output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then
    echo "$output"
    return 1
  fi
  local release_out="$work/release"
  mkdir -p "$release_out"
  ASHIATO_BUILD_VERSION="$v" "$root/tools/release/build.sh" server-linux "$release_out"
  ASHIATO_BUILD_VERSION="$v" "$root/tools/release/build.sh" apk "$release_out"
  printf 'Commit: %s\n' "${stamp#*+}" >"$work/SOURCE.txt"
  printf 'https://api.github.com/repos/rai-256/ashiato/releases?per_page=20\n' >"$work/ashiato-collector-windows.exe"
  win_fixture "$work/release-windows" "$work/stamp" "$release_out/ashiato-server-$v-windows-x86_64.zip"
  (cd "$work" && zip -q "$release_out/ashiato-collector-windows-$v-x86_64.zip" stamp ashiato-collector-windows.exe LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt)
  # --allow-debug-key 無しの経路も、署名の指紋の一致・不一致を検査する（final review R7）。
  local signer cert
  signer="$(android_tool apksigner)" || die 'apksigner が見つからない'
  cert="$(apk_cert_sha256 "$signer" "$release_out/ashiato-collector-$v.apk")"
  [[ -n "$cert" ]] || die '署名の指紋を読めない'
  local official_cert_file="$work/official-cert.sha256"  # check_artifacts はこの関数の値を見る
  printf '%s\n' "$cert" >"$official_cert_file"
  if ! output=$(check_artifacts "$release_out" --expect-version "$v" 2>&1); then
    echo "$output"
    return 1
  fi
  echo "== Scenario: 照合番号のファイルが無い・空・別の番号なら、配布物の検査が落ちる"
  # 正しい番号を環境変数で渡しても、ファイルの代わりにはならない
  local bad_cert
  for bad_cert in missing empty other; do
    case "$bad_cert" in
      missing) rm -f "$official_cert_file" ;;
      empty) : >"$official_cert_file" ;;
      other) printf '%064d\n' 0 >"$official_cert_file" ;;
    esac
    if output=$(ASHIATO_EXPECT_CERT_SHA256="$cert" check_artifacts "$release_out" --expect-version "$v" 2>&1); then echo "照合番号のファイルが $bad_cert なのに通した"; return 1; fi
    grep -Fq '署名の指紋' <<<"$output" || { echo "$output"; return 1; }
  done
  printf '%s\n' "$cert" >"$official_cert_file"
  echo "== Scenario: 署名していない APK は、公開する置き場にあれば検査が落ちる"
  cp "$release_out/ashiato-collector-$v.apk" "$release_out/ashiato-collector-$v-unsigned.apk"
  if output=$(check_artifacts "$release_out" --expect-version "$v" 2>&1); then return 1; fi
  grep -Fq '署名していない APK は下書きの置き場にだけ置く' <<<"$output" || { echo "$output"; return 1; }
  rm -f "$release_out/ashiato-collector-$v-unsigned.apk"
  # apk-version --expect-version は APK の版を渡した版番号と比べる（code_verify R25）
  (apk_version "$real/ashiato-collector-$v.apk" "$v") >/dev/null
  if output=$( (apk_version "$real/ashiato-collector-$v.apk" "$v-beta.2") 2>&1); then return 1; fi
  grep -Fq '渡した版番号と違う' <<<"$output" || { echo "$output"; return 1; }
  # 比べる版番号を渡さなければ、APK 自身の版だけで通さない（code-verify R4）
  if output=$("$0" apk-version "$real/ashiato-collector-$v.apk" 2>&1); then return 1; fi
  if output=$( (apk_version "$real/ashiato-collector-$v.apk" "") 2>&1); then return 1; fi
  grep -Fq -- '--expect-version' <<<"$output" || { echo "$output"; return 1; }
  local nightly="$work/nightly"; mkdir -p "$nightly"
  local nightly_version="$v-dev.20261102"
  echo "== Scenario: 開発版のリリースの配布物は、開発版の APK を含む 4 つで、同じ版番号を持つ"
  printf '%s+0000000000000000000000000000000000000000' "$nightly_version" > "$work/stamp"
  printf 'Commit: 0000000000000000000000000000000000000000\n' >"$work/SOURCE.txt"
  fake_notices >"$work/THIRD-PARTY-NOTICES.txt"
  printf 'https://api.github.com/repos/rai-256/ashiato/releases?per_page=20\n' >"$work/ashiato-collector-windows.exe"
  tar -czf "$nightly/ashiato-server-$nightly_version-linux-x86_64.tar.gz" -C "$work" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  win_fixture "$work/nightly-windows" "$work/stamp" "$nightly/ashiato-server-$nightly_version-windows-x86_64.zip"
  (cd "$work" && zip -q "$nightly/ashiato-collector-windows-$nightly_version-x86_64.zip" stamp ashiato-collector-windows.exe LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt)
  local dev_key="$work/nightly-dev.jks" dev_password=self-test-password dev_b64 dev_cert
  printf '%s\n' "$dev_password" | "$root/tools/release/make-key.sh" dev "$dev_key" >/dev/null
  dev_b64="$(base64 -w0 "$dev_key")"
  GRADLE_OPTS="${GRADLE_OPTS:-} -Dkotlin.compiler.execution.strategy=in-process" ASHIATO_BUILD_VERSION="$nightly_version" ASHIATO_APK_UNSIGNED=1 quiet_build "$work/build-nightly.log" "$root/tools/release/build.sh" apk "$work/nightly-build"
  dev_cert="$(keytool -J-Duser.language=en -J-Duser.country=US -list -v -keystore "$dev_key" -storepass "$dev_password" 2>/dev/null | sed -n 's/^\s*SHA256: //p' | tr -d ':' | tr 'A-F' 'a-f' | awk -v n=1 'NR<=n')"
  ASHIATO_EXPECT_DEV_CERT_SHA256="$dev_cert" ASHIATO_SIGNING_KEYSTORE_B64="$dev_b64" ASHIATO_SIGNING_STORE_PASSWORD="$dev_password" ASHIATO_SIGNING_KEY_ALIAS=ashiato-dev ASHIATO_SIGNING_KEY_PASSWORD="$dev_password" \
    "$root/tools/release/sign-apk.sh" "$work/nightly-build/ashiato-collector-$nightly_version.apk" dev "$nightly/ashiato-collector-dev-$nightly_version.apk" >/dev/null
  ASHIATO_EXPECT_CERT_SHA256="$dev_cert" check_artifacts "$nightly" --channel nightly --expect-version "$nightly_version" >/dev/null
  echo "== Scenario: 開発版の置き場に携帯の APK が無ければ、検査は落ちる"
  rm -f "$nightly/ashiato-collector-dev-$nightly_version.apk"
  if output=$(check_artifacts "$nightly" --channel nightly --expect-version "$nightly_version" 2>&1); then return 1; fi
  grep -Fq "ashiato-collector-dev-$nightly_version.apk" <<<"$output"
  echo "== Scenario: 開発版の置き場に正式版の名前の APK があれば、検査は落ちてその名前を示す"
  cp "$work/nightly-build/ashiato-collector-$nightly_version.apk" "$nightly/ashiato-collector-dev-$nightly_version.apk"
  touch "$nightly/ashiato-collector-$nightly_version.apk"
  if output=$(ASHIATO_EXPECT_CERT_SHA256="$dev_cert" check_artifacts "$nightly" --channel nightly --expect-version "$nightly_version" 2>&1); then return 1; fi
  grep -Fq "ashiato-collector-$nightly_version.apk" <<<"$output"
  rm -f "$nightly/ashiato-collector-$nightly_version.apk"
  echo "== Scenario: 開発版の置き場に正式版の名前の APK があれば、検査は落ちてその名前を示す"
  cp "$nightly/ashiato-collector-dev-$nightly_version.apk" "$nightly/ashiato-collector-$nightly_version.apk"
  if output=$(ASHIATO_EXPECT_CERT_SHA256="$dev_cert" check_artifacts "$nightly" --channel nightly --expect-version "$nightly_version" 2>&1); then return 1; fi
  grep -Fq "ashiato-collector-$nightly_version.apk" <<<"$output"
  echo "== Scenario: 1 つのリリースの配布物は、決めた名前の 4 つで、同じ版番号を持つ"
  if ! output=$(check_artifacts "$out" --allow-debug-key --expect-version "$v" 2>&1); then
    echo "$output"
    return 1
  fi
  # 番号 0.2.1 で組んだ 4 つ + 署名していない APK の 5 つ（番号の置き場。D2（仮））。名前の版は 0.2.1-build（D6）。
  # 携帯の 2 つは実物、残りは同じ印を持つ偽物
  local n=0.2.1 nb=0.2.1-build num="$work/numbered" nstamp ncommit
  mkdir -p "$num"
  ASHIATO_BUILD_VERSION="$n" ASHIATO_ASSET_VERSION="$nb" ASHIATO_APK_ALSO_UNSIGNED=1 "$root/tools/release/build.sh" apk "$num"
  nstamp="$(artifact_stamp "$num/ashiato-collector-$nb.apk" "$n")"
  ncommit="${nstamp#*+}"
  printf '%s' "$nstamp" >"$work/stamp"
  printf 'Commit: %s\n' "$ncommit" >"$work/SOURCE.txt"
  tar -czf "$num/ashiato-server-$nb-linux-x86_64.tar.gz" -C "$work" stamp LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt
  win_fixture "$work/windows-numbered" "$work/stamp" "$num/ashiato-server-$nb-windows-x86_64.zip"
  (cd "$work" && zip -q "$num/ashiato-collector-windows-$nb-x86_64.zip" stamp ashiato-collector-windows.exe LICENSE SOURCE.txt THIRD-PARTY-NOTICES.txt)
  echo "== Scenario: 番号を付けた配布物の印は、番号と commit を持つ"
  check_artifacts "$num" --allow-debug-key --expect-version "$n" --asset-version "$nb" >/dev/null
  [[ "$(find "$num" -maxdepth 1 -type f | wc -l)" == 5 ]] || die '番号の置き場が 5 つでない'
  for name in "ashiato-server-$nb-linux-x86_64.tar.gz" "ashiato-server-$nb-windows-x86_64.zip" \
    "ashiato-collector-windows-$nb-x86_64.zip" "ashiato-collector-$nb.apk"; do
    [[ "$(artifact_stamp "$num/$name" "$n")" == "$n+$ncommit" ]] || die "$name の印が $n+<commit> でない"
  done
  [[ "$ncommit" =~ ^[0-9a-f]{40}$ ]] || die "印の commit が 40 桁でない: $ncommit"
  echo "== Scenario: 署名していない APK は、debug の鍵の APK と同じ組み立て"
  local unsigned="$num/ashiato-collector-$nb-unsigned.apk" signed="$num/ashiato-collector-$nb.apk" badging
  [[ "$(artifact_stamp "$unsigned" "$n")" == "$(artifact_stamp "$signed" "$n")" ]] || die '署名していない APK の印が違う'
  for name in "$signed" "$unsigned"; do
    badging="$(apk_dump "$name")"
    grep -Fq "versionCode='20001' versionName='$n'" <<<"$badging" || die "$(basename "$name") の versionCode が 20001 でない"
  done
  if "$(android_tool apksigner)" verify "$unsigned" >/dev/null 2>&1; then die '署名していない APK が署名を持つ'; fi
  "$(android_tool apksigner)" verify "$signed" >/dev/null || die 'debug の鍵の APK の署名が読めない'
  # 署名した APK を「署名していない」名前で置くと落ちる
  local unsigned_keep="$work/unsigned-keep.apk"
  cp "$unsigned" "$unsigned_keep"
  cp "$signed" "$unsigned"
  if output=$(check_artifacts "$num" --allow-debug-key --expect-version "$n" --asset-version "$nb" 2>&1); then return 1; fi
  grep -Fq '署名を持つ' <<<"$output" || { echo "$output"; return 1; }
  cp "$unsigned_keep" "$unsigned"

  # ラベルを付けるときの置き場: 署名していない APK を使い捨ての正式な鍵で署名し、署名していない APK は置かない（D6・D18）
  local lab="$work/labeled" official_key="$work/label-official.jks" key_password=self-test-password official_b64 official_cert
  mkdir -p "$lab"
  printf '%s\n' "$key_password" | "$root/tools/release/make-key.sh" official "$official_key" >/dev/null
  official_b64="$(base64 -w0 "$official_key")"
  official_cert="$(keytool -J-Duser.language=en -J-Duser.country=US -list -v -keystore "$official_key" -storepass "$key_password" 2>/dev/null | sed -n 's/^\s*SHA256: //p' | tr -d ':' | tr 'A-F' 'a-f' | awk -v n=1 'NR<=n')"
  [[ -n "$official_cert" ]] || die '使い捨ての正式な鍵の指紋を読めない'
  # 署名の台本は自分の木の照合番号を読むので、使い捨ての鍵の番号を置いた写しの木で走らせる
  local sign_tree="$work/sign-tree/tools/release"
  mkdir -p "$sign_tree"
  cp "$root/tools/release/sign-apk.sh" "$root/tools/release/android-tools.sh" "$sign_tree/"
  printf '%s\n' "$official_cert" | tee "$sign_tree/official-cert.sha256" >"$official_cert_file"
  cp "$num/ashiato-server-$nb-linux-x86_64.tar.gz" "$num/ashiato-server-$nb-windows-x86_64.zip" "$num/ashiato-collector-windows-$nb-x86_64.zip" "$lab/"
  ASHIATO_SIGNING_KEYSTORE_B64="$official_b64" ASHIATO_SIGNING_STORE_PASSWORD="$key_password" \
    ASHIATO_SIGNING_KEY_ALIAS=ashiato-official ASHIATO_SIGNING_KEY_PASSWORD="$key_password" \
    "$sign_tree/sign-apk.sh" "$unsigned" official "$lab/ashiato-collector-$nb.apk" >/dev/null
  echo "== Scenario: 番号の組み立ての名前の 4 つは、ラベルを付けるときの配布物の検査を通る"
  local label_channel
  for label_channel in beta release; do
    check_artifacts "$lab" --channel "$label_channel" --expect-version "$n" --asset-version "$nb" --expect-commit "$ncommit" >/dev/null \
      || { echo "$label_channel の検査が落ちた"; return 1; }
  done
  for name in "ashiato-server-$nb-linux-x86_64.tar.gz" "ashiato-server-$nb-windows-x86_64.zip" \
    "ashiato-collector-windows-$nb-x86_64.zip" "ashiato-collector-$nb.apk"; do
    [[ "$(artifact_stamp "$lab/$name" "$n")" == "$n+$ncommit" ]] || die "$name の組み立ての印の版番号が $n でない"
  done
  echo "== Scenario: ラベルを付けた配布物のソースの場所は、その番号を組んだ commit"
  for name in "ashiato-server-$nb-linux-x86_64.tar.gz" "ashiato-server-$nb-windows-x86_64.zip" \
    "ashiato-collector-windows-$nb-x86_64.zip" "ashiato-collector-$nb.apk"; do
    local label_source label_prefix=""
    [[ "$name" == *.apk ]] && label_prefix=assets/licenses/
    label_source="$(artifact_file "$lab/$name" "${label_prefix}SOURCE.txt")"
    grep -Fxq "Commit: $ncommit" <<<"$label_source" || die "$name の SOURCE.txt が組んだ commit でない"
    ! grep -Fq "v$n" <<<"$label_source" || die "$name の SOURCE.txt に v$n の文字がある"
  done
  # 組み立てた commit と違う期待する commit は落ちる（--channel release|beta の鍵の検査より前に SOURCE.txt で落ちる）
  if output=$(check_artifacts "$lab" --channel release --expect-version "$n" --asset-version "$nb" --expect-commit 2222222222222222222222222222222222222222 2>&1); then return 1; fi
  grep -Fq '期待する commit' <<<"$output" || { echo "$output"; return 1; }
  # 携帯の APK が debug の鍵なら、ラベルの検査は落ちる
  cp "$signed" "$lab/ashiato-collector-$nb.apk"
  if output=$(check_artifacts "$lab" --channel release --expect-version "$n" --asset-version "$nb" --expect-commit "$ncommit" 2>&1); then return 1; fi
  grep -Fq '署名の指紋' <<<"$output" || { echo "$output"; return 1; }
  # 署名した APK は、署名していない APK と署名のファイル以外の項目が同じ。1 つ変えると落ちる
  ASHIATO_SIGNING_KEYSTORE_B64="$official_b64" ASHIATO_SIGNING_STORE_PASSWORD="$key_password" \
    ASHIATO_SIGNING_KEY_ALIAS=ashiato-official ASHIATO_SIGNING_KEY_PASSWORD="$key_password" \
    "$sign_tree/sign-apk.sh" "$unsigned" official "$lab/ashiato-collector-$nb.apk" >/dev/null
  "$0" apk-same "$lab/ashiato-collector-$nb.apk" "$unsigned" >/dev/null || { echo 'apk-same が同じ APK を落とした'; return 1; }
  local changed="$work/changed.apk" extra="$work/extra-entry"
  cp "$lab/ashiato-collector-$nb.apk" "$changed"
  printf 'changed\n' >"$extra"
  (cd "$work" && zip -q -u "$changed" extra-entry)
  if output=$("$0" apk-same "$changed" "$unsigned" 2>&1); then return 1; fi
  grep -Fq '署名のファイル以外の項目が違う' <<<"$output" || { echo "$output"; return 1; }
  cp "$lab/ashiato-collector-$nb.apk" "$changed"
  /usr/bin/zip -q -d "$changed" 'assets/licenses/SOURCE.txt'
  if output=$("$0" apk-same "$changed" "$unsigned" 2>&1); then return 1; fi
  grep -Fq '署名のファイル以外の項目が違う' <<<"$output" || { echo "$output"; return 1; }
  echo "OK: 実物の release、欠落、印、資格情報、名前、チャンネルを検査した"
}

case "${1:-}" in
  label-verify) shift; label_verify "$@" ;;
  apk-version) shift
    [ "${1:-}" = --expect-version ] && [ "$#" -ge 2 ] || usage
    want="$2"; shift 2
    [ "$#" -ge 1 ] || die "APK が無い"; for apk in "$@"; do apk_version "$apk" "$want"; done ;;
  apk-build) [ "$#" = 2 ] || usage; apk_build "$2" ;;
  apk-same) [ "$#" = 3 ] || usage; apk_same "$2" "$3" ;;
  --self-test) self_test ;;
  --self-test-android) self_test_android ;;
  apk-label) [ "$#" = 2 ] || usage; apk_label "$2" ;;
  apk-manifest) [ "$#" = 2 ] || usage; apk_manifest "$2" ;;
  check) shift; [ "$#" -ge 1 ] || die "置き場が無い"; check_artifacts "$@" ;;
  --self-test-gradle-range) range_self_test ;;
  *)
    if [[ $# -ge 1 && -d "$1" ]]; then dir="$1"; shift; check_artifacts "$dir" "$@"
    else usage
    fi ;;
esac
