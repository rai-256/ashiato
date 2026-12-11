#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
die() { echo "NG: $*" >&2; exit 1; }
usage() { echo "使い方: $0 <linux|windows> <置き場>|--self-test" >&2; exit 2; }

build="${ASHIATO_PACKAGE_BUILD:-$root/tools/release/build.sh}"

add_windows_restic() {
  local out="$1" archive stage restic_zip
  archive="$(find "$out" -maxdepth 1 -type f -name 'ashiato-server-*-windows-x86_64.zip' -print -quit)"
  [[ -n "$archive" ]] || die 'Windows の配布 zip が無い'
  stage="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-restic-stage.XXXXXX")"
  trap 'rm -rf "${stage:-}"' RETURN
  unzip -q "$archive" -d "$stage"
  restic_zip="$($root/tools/release/restic.sh fetch windows "$stage/.restic")"
  mkdir -p "$stage/restic"
  (cd "$stage/restic" && unzip -q "$restic_zip")
  [[ -f "$stage/restic/restic.exe" ]] || die 'restic.exe を展開できない'
  {
    cat "$stage/THIRD-PARTY-NOTICES.txt"
    printf '\n== restic\nversion: 0.18.1\nlocation: restic\\restic.exe\nlicense: BSD-2-Clause\nfull text: licenses\\BSD-2-Clause.txt\n'
  } >"$stage/THIRD-PARTY-NOTICES.txt.new"
  mv "$stage/THIRD-PARTY-NOTICES.txt.new" "$stage/THIRD-PARTY-NOTICES.txt"
  mkdir -p "$stage/licenses"
  cp "$root/tools/licenses/texts/BSD-2-Clause.txt" "$stage/licenses/BSD-2-Clause.txt"
  rm -f "$archive"
  (cd "$stage" && zip -q -r "$archive" .)
  trap - RETURN
  rm -rf "$stage"
}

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
        ASHIATO_PACKAGE_TEST_BUILD=1 ASHIATO_BUILD_VERSION="$ASHIATO_BUILD_VERSION" "$build" server-windows "$out"
      else
        ASHIATO_RELEASE=1 env -u ASHIATO_BUILD_VERSION "$build" server-windows "$out"
        ASHIATO_RELEASE=1 env -u ASHIATO_BUILD_VERSION "$build" collector-windows "$out"
      fi
      add_windows_restic "$out"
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
[[ "${ASHIATO_RELEASE:-}" == 1 && -z "${ASHIATO_BUILD_VERSION:-}" ]] || { echo "release/version 環境が違う" >&2; exit 24; }
printf '%s\n' "$*" >> "${PACKAGE_CALLS:?}"
[[ "${PACKAGE_FAIL_KIND:-}" != "$1" ]] || { echo "fake build failure: $1" >&2; exit 23; }
mkdir -p "$2"
touch "$2/$1.ok"
if [[ "$1" == server-windows ]]; then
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
  mkdir -p "$work/restic-source"
  printf 'fake restic' >"$work/restic-source/restic.exe"
  (cd "$work/restic-source" && zip -q "$work/restic.zip" restic.exe)
  restic_sha="$(sha256sum "$work/restic.zip" | awk '{print $1}')"
  sed -e "s#^sha256_windows=.*#sha256_windows=$restic_sha#" "$root/tools/release/restic.lock" >"$work/restic.lock"
  PACKAGE_CALLS="$calls" ASHIATO_BUILD_VERSION=wrong ASHIATO_PACKAGE_BUILD="$fake" RESTIC_LOCK_FILE="$work/restic.lock" \
    RESTIC_URL="file://$work/restic.zip" "$0" windows "$work/windows" ||
    die 'Windows の配る経路が ASHIATO_BUILD_VERSION を持ち込んだ'
  grep -q '^server-windows ' "$calls" && grep -q '^collector-windows ' "$calls" || die 'Windows の build が走っていない'
  mkdir -p "$work/package"
  # package() の fake build が作った zip を対象に、restic と許諾を追加する。
  mkdir -p "$work/package-stage"
  printf 'base license\n' >"$work/package-stage/LICENSE"
  printf 'base notices\n' >"$work/package-stage/THIRD-PARTY-NOTICES.txt"
  (cd "$work/package-stage" && zip -q -r "$work/package/ashiato-server-test-windows-x86_64.zip" .)
  ASHIATO_BUILD_VERSION=wrong ASHIATO_PACKAGE_BUILD="$fake" RESTIC_LOCK_FILE="$work/restic.lock" \
    RESTIC_URL="file://$work/restic.zip" PACKAGE_CALLS="$calls" "$0" windows "$work/package" >/dev/null
  python3 - "$work/package/ashiato-server-test-windows-x86_64.zip" <<'PY' || die '配布物に restic.exe が無い'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    assert 'restic/restic.exe' in z.namelist()
    assert '== restic' in z.read('THIRD-PARTY-NOTICES.txt').decode()
PY
  echo "OK: package の build 失敗を伝播した"
}

if [[ "${1:-}" == --self-test ]]; then self_test; exit 0; fi
if [[ $# == 3 && "$1" == windows && "$3" == --test-build ]]; then
  ASHIATO_PACKAGE_TEST_BUILD=1 package windows "$2"
elif [[ $# == 2 ]]; then
  package "$1" "$2"
else
  usage
fi
