#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
die() { echo "NG: $*" >&2; exit 1; }
usage() { echo "使い方: $0 <linux|windows> <置き場>|--self-test" >&2; exit 2; }

build="${ASHIATO_PACKAGE_BUILD:-$root/tools/release/build.sh}"

package() {
  local platform="$1" out="$2"
  mkdir -p "$out"
  # 版番号は build.sh が出所から解決する。ここでは PR と同じ release 経路だけを選ぶ。
  case "$platform" in
    linux)
      ASHIATO_RELEASE=1 env -u ASHIATO_BUILD_VERSION "$build" server-linux "$out"
      ASHIATO_RELEASE=1 env -u ASHIATO_BUILD_VERSION "$build" apk "$out"
      ;;
    windows)
      if [[ "${ASHIATO_PACKAGE_TEST_BUILD:-}" == 1 ]]; then
        [[ -n "${ASHIATO_BUILD_VERSION:-}" ]] || die 'Windows の試験の組み立てには ASHIATO_BUILD_VERSION が必要'
        local private public sig commit
        # 開発版（`-dev.`）は守りが確かめないので署名しない（ラベルの番号の形を持たず、zip の実行ファイルの名前も違う。
        # review/code.md R15）
        if [[ "$ASHIATO_BUILD_VERSION" == *-dev.* ]]; then
          ASHIATO_PACKAGE_TEST_BUILD=1 ASHIATO_BUILD_VERSION="$ASHIATO_BUILD_VERSION" ASHIATO_RELEASE=0 "$build" server-windows "$out"
          ASHIATO_PACKAGE_TEST_BUILD=1 ASHIATO_BUILD_VERSION="$ASHIATO_BUILD_VERSION" ASHIATO_RELEASE=0 "$build" collector-windows "$out"
          return 0
        fi
        # 組み立てが die（exit）で落ちても使い捨ての秘密の鍵を残さない（RETURN は exit で走らない。review/code.md R25）
        key_work="$(mktemp -d "${TMPDIR:-/tmp}/release-label-test.XXXXXX")"
        trap 'rm -rf "${key_work:-}"' EXIT
        private="$("$root/tools/release/label-key.sh" test "$key_work")"
        public="$key_work/label-test-key.pub"
        ASHIATO_PACKAGE_TEST_BUILD=1 ASHIATO_BUILD_VERSION="$ASHIATO_BUILD_VERSION" ASHIATO_RELEASE=0 "$build" server-windows "$out"
        ASHIATO_PACKAGE_TEST_BUILD=1 ASHIATO_BUILD_VERSION="$ASHIATO_BUILD_VERSION" ASHIATO_RELEASE=0 "$build" collector-windows "$out"
        commit="$(git -C "$root" rev-parse HEAD)"
        sig="$(cd "$out" && "$root/tools/release/label-key.sh" sign "$private" "$ASHIATO_BUILD_VERSION" "$commit" \
          "$out/ashiato-server-${ASHIATO_BUILD_VERSION}-windows-x86_64.zip" \
          "$out/ashiato-collector-windows-${ASHIATO_BUILD_VERSION}-x86_64.zip")"
        [[ -f "$sig" ]] || die '試験の署名ファイルが無い'
        cp "$public" "${out}.label-test-key.pub"
        rm -f "$private"
      else
        ASHIATO_RELEASE=1 env -u ASHIATO_BUILD_VERSION "$build" server-windows "$out"
        ASHIATO_RELEASE=1 env -u ASHIATO_BUILD_VERSION "$build" collector-windows "$out"
      fi
      ;;
    *) usage ;;
  esac
}

self_test() {
  local work fake calls
  work="$(mktemp -d "${TMPDIR:-/tmp}/release-package.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  fake="$work/build.sh"; calls="$work/calls"
  cat >"$fake" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
if [[ "${ASHIATO_PACKAGE_TEST_BUILD:-}" == 1 ]]; then
  [[ "${ASHIATO_RELEASE:-}" == 0 && -n "${ASHIATO_BUILD_VERSION:-}" ]] || { echo "test release/version 環境が違う" >&2; exit 24; }
else
  [[ "${ASHIATO_RELEASE:-}" == 1 && -z "${ASHIATO_BUILD_VERSION:-}" ]] || { echo "release/version 環境が違う" >&2; exit 24; }
fi
printf '%s\n' "$*" >> "${PACKAGE_CALLS:?}"
[[ "${PACKAGE_FAIL_KIND:-}" != "$1" ]] || { echo "fake build failure: $1" >&2; exit 23; }
mkdir -p "$2"
touch "$2/$1.ok"
if [[ "${ASHIATO_PACKAGE_TEST_BUILD:-}" == 1 ]]; then
  if [[ "$1" == server-windows ]]; then
    for name in ashiato-setup.exe ashiato-server.exe ashiato-updater.exe; do printf '%s\n' "$name" >"$2/$name"; done
    (cd "$2" && zip -q "$2/ashiato-server-${ASHIATO_BUILD_VERSION}-windows-x86_64.zip" ashiato-setup.exe ashiato-server.exe ashiato-updater.exe)
  elif [[ "$1" == collector-windows ]]; then
    printf '%s\n' ashiato-collector-windows.exe >"$2/ashiato-collector-windows.exe"
    (cd "$2" && zip -q "$2/ashiato-collector-windows-${ASHIATO_BUILD_VERSION}-x86_64.zip" ashiato-collector-windows.exe)
  fi
elif [[ "$1" == server-windows ]]; then
  mkdir -p "$2/fake-stage"
  printf 'base license\n' >"$2/fake-stage/LICENSE"
  printf 'base notices\n' >"$2/fake-stage/THIRD-PARTY-NOTICES.txt"
  (cd "$2/fake-stage" && zip -q -r "$2/ashiato-server-test-windows-x86_64.zip" .)
  rm -rf "$2/fake-stage"
fi
EOF
  chmod +x "$fake"
  echo "== Scenario: 配る形を壊した PR は、その PR の CI で落ちる"
  PACKAGE_CALLS="$calls" ASHIATO_BUILD_VERSION=wrong ASHIATO_PACKAGE_BUILD="$fake" "$0" linux "$work/success" || die '成功する package を落とした'
  grep -q '^server-linux ' "$calls" || die '成功時の Linux server build が走っていない'
  grep -q '^apk ' "$calls" || die '成功時の APK build が走っていない'
  : >"$calls"
  if PACKAGE_CALLS="$calls" PACKAGE_FAIL_KIND=apk ASHIATO_BUILD_VERSION=wrong \
      ASHIATO_PACKAGE_BUILD="$fake" "$0" linux "$work/fail" >/dev/null 2>&1; then
    die '失敗した build を package が通した'
  fi
  grep -q '^server-linux ' "$calls" || die 'Linux の server build が走っていない'
  grep -q '^apk ' "$calls" || die '失敗した APK build が走っていない'
  [[ "$(wc -l <"$calls")" == 2 ]] || die 'APK の前に別の build が余計に走った'
  # Windows の配る経路も、残った ASHIATO_BUILD_VERSION を持ち込まない（Linux と同じ。review R56）
  : >"$calls"
  PACKAGE_CALLS="$calls" ASHIATO_BUILD_VERSION=wrong ASHIATO_PACKAGE_BUILD="$fake" "$0" windows "$work/windows" ||
    die 'Windows の配る経路が ASHIATO_BUILD_VERSION を持ち込んだ'
  grep -q '^server-windows ' "$calls" && grep -q '^collector-windows ' "$calls" || die 'Windows の build が走っていない'
  # restic は build.sh server-windows が足す（番号付きの release と nightly も通る経路。review R75）。自己試験は build.sh --self-test-restic
  echo "OK: package の build 失敗を伝播した"
  echo "== Scenario: 試験の組み立ての zip は、使い捨ての試験の鍵の署名ファイルを持ち、秘密の鍵を残さない"
  local test_out="$work/test-build"
  PACKAGE_CALLS="$calls" ASHIATO_BUILD_VERSION=0.0.1 ASHIATO_PACKAGE_BUILD="$fake" "$0" windows "$test_out" --test-build
  [[ -f "$test_out.label-test-key.pub" ]] || die '試験の公開鍵が置き場の外に無い'
  [[ -f "$test_out/ashiato-label-0.0.1-build.sig" ]] || die '試験の署名ファイルが無い'
  ! find "$test_out" -name 'label-test-key.pem' -print -quit | grep -q . || die '秘密の鍵が残っている'
  # 開発版の試験の組み立て（CI の dev-old・dev-new）は署名せずに組める（review/code.md R15）
  local dev_out="$work/test-build-dev"
  PACKAGE_CALLS="$calls" ASHIATO_BUILD_VERSION=0.0.2-dev.20261115 ASHIATO_PACKAGE_BUILD="$fake" "$0" windows "$dev_out" --test-build ||
    die '開発版の試験の組み立てが落ちた'
  [[ -f "$dev_out/ashiato-server-0.0.2-dev.20261115-windows-x86_64.zip" ]] || die '開発版の試験の zip が無い'
  ! compgen -G "$dev_out/ashiato-label-*-build.sig" >/dev/null || die '開発版に署名ファイルを作った'
  [[ ! -f "$dev_out.label-test-key.pub" ]] || die '開発版に試験の公開鍵を作った'
  # 組み立てが落ちても、使い捨ての鍵の置き場（秘密の鍵）を TMPDIR に残さない（review/code.md R25）
  mkdir -p "$work/tmp"
  if TMPDIR="$work/tmp" PACKAGE_CALLS="$calls" PACKAGE_FAIL_KIND=collector-windows ASHIATO_BUILD_VERSION=0.0.1 \
      ASHIATO_PACKAGE_BUILD="$fake" "$0" windows "$work/test-build-fail" --test-build >/dev/null 2>&1; then
    die '落ちた試験の組み立てを通した'
  fi
  ! compgen -G "$work/tmp/release-label-test.*" >/dev/null || die '落ちた組み立てが使い捨ての秘密の鍵を残した'
}

if [[ "${1:-}" == --self-test ]]; then self_test; exit 0; fi
if [[ $# == 3 && "$1" == windows && "$3" == --test-build ]]; then
  ASHIATO_PACKAGE_TEST_BUILD=1 package windows "$2"
elif [[ $# == 2 ]]; then
  package "$1" "$2"
else
  usage
fi
