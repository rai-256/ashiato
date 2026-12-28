#!/usr/bin/env bash
# 使ってみる席が、PC の相手（Windows Sandbox）の中を触る口（CH21 design D4。立てるのは tools/tsukau/env-hook.sh）。
#
#   tools/tsukau/pc.sh exec <PowerShell の文>   利用者のセッション（ExistingLogin）で走らせ、出力を標準出力に出す
#   tools/tsukau/pc.sh shot <置き場>            Sandbox の画面の写しを撮り、<置き場>/screen.png に置く
#   tools/tsukau/pc.sh run <System|ExistingLogin> <pc の台本の名前> [引数...]   env-hook.sh が使う（台本は tools/tsukau/pc/）
#
# 相手の置き場は TSUKAU_STATE（<state>。無ければ $TSUKAU_RUN/state）。そこの sandbox-id と share-dir を読む。
# 画面の操作（押す・打つ）は専用の口を作らず、exec から PowerShell の UI Automation と SendKeys で行う（案内に例）。
set -uo pipefail

HOOK_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
usage() { sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }
die() { echo "pc.sh: $*" >&2; exit 1; }

STATE="${TSUKAU_STATE:-${TSUKAU_RUN:+$TSUKAU_RUN/state}}"
[ -n "$STATE" ] && [ -f "$STATE/sandbox-id" ] && [ -f "$STATE/share-dir" ] || die "相手の置き場（TSUKAU_STATE）に sandbox-id と share-dir が無い"
ID="$(cat "$STATE/sandbox-id")"; SHARE="$(cat "$STATE/share-dir")"
[ -d "$SHARE" ] || die "共有のフォルダが無い: $SHARE"

# wsb の置き場（wsb_bin）は 3 つの台本で共通（review/code.md R39 の 4）
# shellcheck source=tools/tsukau/wsb-bin.sh
. "$HOOK_DIR/wsb-bin.sh"

# 通し番号（同じ番号を取り合わない: mkdir は 1 つの口だけが成功する）
next_seq() {
  local n=1
  mkdir -p "$SHARE/seq"
  while ! mkdir "$SHARE/seq/$n" 2>/dev/null; do n=$((n + 1)); done
  echo "$n"
}

# run <role> <共有のフォルダの下の台本> [引数...]: wsb exec で wrap.ps1 越しに走らせ、出力を標準出力へ。rc は台本の rc
run_ps() {
  local role="$1" script="$2" wsb n out args rc=0; shift 2
  wsb="$(wsb_bin)"; [ -n "$wsb" ] || die "wsb が無い"
  n="$(next_seq)"; mkdir -p "$SHARE/out" "$SHARE/in"
  args="in/args-$n.txt"
  # 引数は command line に埋めず共有ファイルで渡す。空白や PowerShell のメタ文字を再解釈させない。
  { printf '\xEF\xBB\xBF'; printf '%s\n' "$@"; } >"$SHARE/$args"
  # Windows 側のフォルダで呼ぶ（WSL のフォルダから呼ぶと WindowsSandboxServer が応えなくなる。env-hook.sh の WIN_CWD）
  # 上限つきで待つ（Sandbox の中で台本が戻らなくても席や up を止め続けない。既定は ready_timeout_s の 900 秒。review/code.md R39 の 1）
  # --foreground keeps this command in env_hook/tsukau.py's process group.  Without
  # it GNU timeout creates a separate group, which leaves wsb exec behind on cancel.
  local wincwd="${TSUKAU_TEST_WIN_CWD:-/mnt/c}"
  # 入れないフォルダは下の >/dev/null に呑まれて「wsb が呼ばれない」としか見えないので、先に理由を出して止める
  [ -d "$wincwd" ] || die "Windows 側のフォルダが無い: $wincwd"
  # TSUKAU_PC_EXEC_LIMIT_S は呼び手が自分の上限に合わせて縮める値（env-hook.sh の down。review/code.md R81）
  (cd "$wincwd" && exec timeout --foreground "${TSUKAU_PC_EXEC_LIMIT_S:-${TSUKAU_TEST_PC_EXEC_LIMIT_S:-900}}" "$wsb" exec --id "$ID" -r "$role" -c "powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\\tsukau\\share\\pc\\wrap.ps1 $n $script $args") >/dev/null 2>&1 || rc=$?
  out="$SHARE/out/$n.txt"
  [ -f "$out" ] && sed -e '1s/^\xEF\xBB\xBF//' -e 's/\r$//' "$out"
  return "$rc"
}

case "${1:-}" in
  exec)
    [ $# -ge 2 ] || usage
    n="$(next_seq)"; mkdir -p "$SHARE/in"
    { printf '\xEF\xBB\xBF'; printf '%s\n' "$2"; } >"$SHARE/in/cmd-$n.ps1"   # BOM 付き（日本語の文を Windows PowerShell 5.1 が読む）
    run_ps ExistingLogin "in\\cmd-$n.ps1" ;;
  shot)
    [ $# -ge 2 ] || usage
    mkdir -p "$2"
    run_ps ExistingLogin "pc\\shot.ps1" screen >/dev/null || die "画面の写しを撮れない"
    [ -f "$SHARE/shots/screen.png" ] || die "写しの置き場に screen.png が無い"
    cp "$SHARE/shots/screen.png" "$2/screen.png" ;;
  run)
    [ $# -ge 3 ] || usage
    role="$2"; script="$3"; shift 3
    run_ps "$role" "pc\\$script" "$@" ;;
  *) usage ;;
esac
