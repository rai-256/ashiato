#!/usr/bin/env bash
# 使ってみる席が、携帯の相手（専用のエミュレータ）を触る口（CH21 design D25・D32・D35（仮）。立てるのは tools/tsukau/env-hook.sh）。
#
#   tools/tsukau/phone.sh shell <命令...>   端末の中で命令を走らせ、出力をそのまま返す（押す・打つは input tap / input text / input keyevent）
#   tools/tsukau/phone.sh shot <置き場>     端末の画面の写しを撮り、<置き場>/screen.png に置く
#   tools/tsukau/phone.sh ui                画面の部品の XML（uiautomator dump）を返す。押す場所を探す
#
# 席の PATH に adb は無い。この台本が adb を $ANDROID_HOME/platform-tools/adb で、<state> に残した箱（網を持たない名前空間）に
# 入って呼ぶ。serial も <state> に残したものだけを -s に渡し、引数でも ANDROID_SERIAL でも受けない（ほかの端末を名指す口を作らない）。
# 箱に入れなければ adb を呼ばずに終わる（この PC の adb のサーバへは落とさない）。
# 相手の置き場は TSUKAU_STATE（<state>。無ければ $TSUKAU_RUN/state）。そこの serial と box.pid を読む。
set -uo pipefail

usage() { sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }
die() { echo "phone.sh: $*" >&2; exit 1; }

case "${1:-}" in
  shell) [ $# -ge 2 ] || usage ;;
  shot) [ $# -eq 2 ] || usage ;;
  ui) [ $# -eq 1 ] || usage ;;
  *) usage ;;
esac
mode="$1"

# 席の環境の ANDROID_SERIAL は読まない（adb が自分で読むので、呼ぶ adb からも外す）
unset ANDROID_SERIAL

ADB="${ANDROID_HOME:+$ANDROID_HOME/platform-tools/adb}"
[ -n "$ADB" ] && [ -x "$ADB" ] || die "携帯の道具が見つからない（\$ANDROID_HOME/platform-tools/adb）"

STATE="${TSUKAU_STATE:-${TSUKAU_RUN:+$TSUKAU_RUN/state}}"
[ -n "$STATE" ] && [ -s "$STATE/serial" ] || die "相手の置き場（TSUKAU_STATE）に serial が無い"
SERIAL="$(cat "$STATE/serial")"
BOX="$(cat "$STATE/box.pid" 2>/dev/null)" || BOX=""
{ [ -n "$BOX" ] && kill -0 "$BOX" 2>/dev/null; } || die "網を持たない箱が無いか止まっている。この PC の adb へは落とさない"
BOX_NS="$(cat "$STATE/box.ns" 2>/dev/null)" || BOX_NS=""
[ -n "$BOX_NS" ] && [ "$(readlink "/proc/$BOX/ns/net" 2>/dev/null)" = "$BOX_NS" ] || die "網を持たない箱がこの回のものではない。この PC の adb へは落とさない"
NSENTER="${TSUKAU_TEST_NSENTER:-nsenter}"

box_adb() { "$NSENTER" --preserve-credentials --user --net --target "$BOX" "$ADB" -s "$SERIAL" "$@"; }

case "$mode" in
  shell)
    shift
    box_adb shell "$@" ;;
  shot)
    mkdir -p "$2" || die "置き場を作れない: $2"
    box_adb exec-out screencap -p >"$2/screen.png" || die "画面の写しを撮れない"
    [ -s "$2/screen.png" ] || die "写しが空だった" ;;
  ui)
    box_adb shell uiautomator dump /sdcard/tsukau-ui.xml >/dev/null || die "画面の部品を読めない"
    box_adb exec-out cat /sdcard/tsukau-ui.xml ;;
esac
