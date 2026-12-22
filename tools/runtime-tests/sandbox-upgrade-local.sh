#!/usr/bin/env bash
# CH46 D15: 前の版から更新する経路（sandbox-install.sh --path upgrade）を、手元の木から組んだ配布物で走らせる（review/code.md R19）。
# 配る zip（build-pc.sh）と、更新に使う試験の組み立て（build-pc.sh --test-build。CI の package-windows-test-new と同じ版）を
# 組み、--upgrade-zips に渡す。前の版の配布物は sandbox-install.sh が gh で取る。
# rc は sandbox-install.sh のまま（通った 0・落ちた 1・走らなかった 2）。組めなければ 2（試験を走らせていない）。
# 使い方: sandbox-upgrade-local.sh [<置き場>] | --self-test   置き場を省くと $TMPDIR の下に作る
set -Eeuo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
build_pc=${RUNTIME_TESTS_BUILD_PC:-$root/tools/tsukau/build-pc.sh}
sandbox_install=${RUNTIME_TESTS_SANDBOX_INSTALL:-$root/tools/runtime-tests/sandbox-install.sh}
# CI の試験の組み立ての「新しい側」と同じ版（.github/workflows/ci.yml の 0.0.3:new）
test_version=0.0.3

usage() { echo "使い方: $0 [<置き場>] | --self-test" >&2; exit 2; }

run_local() {
  local base=$1 commit
  commit=$(git -C "$root" rev-parse HEAD) || { echo 'upgrade: 走らなかった（今の版の commit が分からない）'; return 2; }
  mkdir -p "$base"
  "$build_pc" "$base/current" || { echo 'upgrade: 走らなかった（配る zip を組めない）'; return 2; }
  "$build_pc" --test-build "$test_version" "$base/current-test" || { echo 'upgrade: 走らなかった（更新に使う試験の組み立てを組めない）'; return 2; }
  "$sandbox_install" --no-report --path upgrade --zips "$base/current" --upgrade-zips "$base/current-test" --commit "$commit"
}

self_test() (
  t=$(mktemp -d "${TMPDIR:-/tmp}/ashiato-upgrade-local-self.XXXXXX")
  trap 'rm -rf "$t"' EXIT
  cat >"$t/build-pc" <<'EOF'
#!/usr/bin/env bash
printf 'build %s\n' "$*" >>"${FAKE_CALLS:?}"
[ "${FAKE_BUILD_FAIL:-}" != "$1" ] || exit 1
mkdir -p "${@: -1}"
EOF
  cat >"$t/sandbox-install" <<'EOF'
#!/usr/bin/env bash
printf 'sandbox %s\n' "$*" >>"${FAKE_CALLS:?}"
exit "${FAKE_SANDBOX_RC:-0}"
EOF
  chmod +x "$t/build-pc" "$t/sandbox-install"
  run() {
    local rc=0
    : >"$t/calls"
    FAKE_CALLS="$t/calls" RUNTIME_TESTS_BUILD_PC="$t/build-pc" RUNTIME_TESTS_SANDBOX_INSTALL="$t/sandbox-install" \
      "$0" "$t/base" >"$t/out" 2>&1 || rc=$?
    echo "$rc"
  }
  head=$(git -C "$root" rev-parse HEAD)

  echo '== 場面: 手元の木から、配る zip と更新に使う試験の組み立てを組み、更新の経路に渡す'
  [ "$(run)" = 0 ] || { echo 'NG: 通ったのに rc≠0' >&2; exit 1; }
  grep -Fxq "build $t/base/current" "$t/calls" || { echo 'NG: 配る zip を組んでいない' >&2; exit 1; }
  grep -Fxq "build --test-build 0.0.3 $t/base/current-test" "$t/calls" || { echo 'NG: 試験の組み立てを組んでいない' >&2; exit 1; }
  grep -Fxq "sandbox --no-report --path upgrade --zips $t/base/current --upgrade-zips $t/base/current-test --commit $head" "$t/calls" \
    || { echo "NG: 更新の経路への渡し方: $(cat "$t/calls")" >&2; exit 1; }

  echo '== 場面: 更新の経路の結果の終了コードをそのまま返す'
  [ "$(FAKE_SANDBOX_RC=1 run)" = 1 ] || { echo 'NG: 落ちたのに rc≠1' >&2; exit 1; }
  [ "$(FAKE_SANDBOX_RC=2 run)" = 2 ] || { echo 'NG: 走らなかったのに rc≠2' >&2; exit 1; }

  echo '== 場面: 試験の組み立てを組めなければ、更新の経路を走らせず走らなかったにする'
  [ "$(FAKE_BUILD_FAIL=--test-build run)" = 2 ] || { echo 'NG: 組めないのに rc≠2' >&2; exit 1; }
  ! grep -q '^sandbox ' "$t/calls" || { echo 'NG: 組めないのに更新の経路を走らせた' >&2; exit 1; }
  grep -Fxq 'upgrade: 走らなかった（更新に使う試験の組み立てを組めない）' "$t/out" || { echo 'NG: 走らなかったの行が無い' >&2; exit 1; }
  echo '== 場面: 置き場を省くと、自分で作った置き場を終わりに消す'
  mkdir -p "$t/tmpdir"
  FAKE_CALLS="$t/calls" RUNTIME_TESTS_BUILD_PC="$t/build-pc" RUNTIME_TESTS_SANDBOX_INSTALL="$t/sandbox-install" TMPDIR="$t/tmpdir" \
    FAKE_SANDBOX_RC=1 "$0" >"$t/out" 2>&1 && { echo 'NG: 落ちたのに rc=0' >&2; exit 1; }
  [ -z "$(ls -A "$t/tmpdir")" ] || { echo "NG: 置き場が残った: $(ls -A "$t/tmpdir")" >&2; exit 1; }
  [ -d "$t/base" ] || { echo 'NG: 渡した置き場を消した' >&2; exit 1; }
  echo 'OK: sandbox-upgrade-local self-test'
)

if [ "${1:-}" = --self-test ]; then
  [ "$#" = 1 ] || usage
  self_test
  exit 0
fi
[ "$#" -le 1 ] || usage
case "${1:-}" in -*) usage ;; esac
tmp=$(printenv TMPDIR || true); [ -n "$tmp" ] || tmp=/tmp
if [ -n "${1:-}" ]; then
  base=$1
else
  # 自分で作った置き場だけを消す（渡された置き場は呼んだ側のもの。review/code.md R24）
  base=$(mktemp -d "$tmp/ashiato-upgrade-local.XXXXXX")
  trap 'rm -rf "$base"' EXIT
fi
run_local "$base"
