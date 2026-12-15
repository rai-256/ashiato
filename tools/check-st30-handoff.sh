#!/usr/bin/env bash
# ST30 の申し送り（docs/handoff/ST32.md・ST31.md）の節を 1 つずつ名指しで照らす（ST30 tasks 14.1。Q13）。
# 名指しの節（見出しが `## st30-daily-weekly-backup <語> ` で始まる節）が無ければ落ち、
# 節の見出しと本文がその Story の brief に逐語で載ることも確かめる。
# 使い方: tools/check-st30-handoff.sh              名指しの節の有無と、brief に載ること
#         tools/check-st30-handoff.sh --self-test  節を 1 つずつ消した写しで落ちることを確かめる
#         --handoff-dir <dir>                      節の有無を見る場所の差し替え（--self-test が写しに使う）。
#                                                  brief との照らし合わせは docs/handoff/ のまま
set -euo pipefail
cd "$(dirname "$0")/.."

sections=(
  "ST32:Q5"
  "ST32:Q6"
  "ST32:D10"
  "ST31:R14"
  "ST31:review/spec.md R7"
  "ST31:Q6"
)

heading() { printf '## st30-daily-weekly-backup %s ' "$1"; }

check() {
  local dir="$1" entry sid word missing=0
  for entry in "${sections[@]}"; do
    sid="${entry%%:*}" word="${entry#*:}"
    if ! awk -v p="$(heading "$word")" 'index($0, p) == 1 { found = 1 } END { exit !found }' "$dir/$sid.md"; then
      echo "  NG $sid の申し送りに節が無い: $(heading "$word")"
      missing=1
    fi
  done
  [ "$missing" -eq 0 ] || return 1
  for entry in "${sections[@]}"; do
    sid="${entry%%:*}" word="${entry#*:}"
    tools/check-handoff-reaches-brief.sh "$sid" "st30-daily-weekly-backup $word "
  done
}

self_test() {
  local tmp entry sid word out passed=0
  tmp="$(mktemp -d)"
  trap "rm -rf $(printf '%q' "$tmp")" EXIT
  # 消す前の写しで通らなければ、下の「落ちた」は何も示さない。
  cp docs/handoff/ST32.md docs/handoff/ST31.md "$tmp/"
  if ! out="$("$0" --handoff-dir "$tmp" 2>&1)"; then
    printf '%s\n  NG 何も消していない写しで落ちた\n' "$out"
    return 1
  fi
  for entry in "${sections[@]}"; do
    sid="${entry%%:*}" word="${entry#*:}"
    cp docs/handoff/ST32.md docs/handoff/ST31.md "$tmp/"
    awk -v p="$(heading "$word")" '/^## / { skip = index($0, p) == 1 } !skip' "docs/handoff/$sid.md" >"$tmp/$sid.md"
    if out="$("$0" --handoff-dir "$tmp" 2>&1)"; then
      echo "  NG $sid の $word の節を消しても落ちない"
    elif ! grep -qF "NG $sid の申し送りに節が無い: $(heading "$word")" <<<"$out"; then
      printf '%s\n  NG %s の %s の節を消すと落ちたが、その節の名前を示さない\n' "$out" "$sid" "$word"
    else
      echo "  ok $sid の $word の節を消すと落ちる"
      passed=$((passed + 1))
    fi
  done
  if [ "$passed" -ne "${#sections[@]}" ]; then
    echo "NG: $passed/${#sections[@]}"
    return 1
  fi
  echo "OK: $passed/${#sections[@]}"
}

case "${1-}" in
  "") check docs/handoff ;;
  --handoff-dir) check "${2:?--handoff-dir には場所が要る}" ;;
  --self-test) self_test ;;
  *) echo "知らない引数: $1" >&2; exit 2 ;;
esac
