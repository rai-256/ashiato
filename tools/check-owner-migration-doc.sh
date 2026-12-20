#!/usr/bin/env bash
set -Eeuo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
doc="${OWNER_MIGRATION_DOC:-$root/docs/owner-migration.md}"

die() { echo "NG: $*" >&2; exit 1; }

# 行 $2 を含む段（番号つきの項目か段落）の全文を 1 行に繋いだもの。行 $2 から上へ、番号つきの項目の行か
# 空行・見出しの次の行まで戻ってから、次の項目・空行・見出しの手前まで読む。
# 1 行目だけを見ると、段を折り返した正しい手順書が落ちる（review/code.md R46 の F2）。探す語の行から読むと、
# 探す語の前で折り返したときに段の 1 行目を読まない（review/code.md R48）。繋ぐのは、折り返した文を 1 つの文として照らすため
block_of() {
  awk -v n="$2" '
    { line[NR] = $0 }
    function stop(s) { return s ~ /^[[:space:]]*$/ || s ~ /^#/ }
    END {
      start = n
      while (start > 1 && line[start] !~ /^[0-9]+\. / && !stop(line[start - 1])) start--
      for (i = start; i <= NR; i++) {
        if (i > start && (stop(line[i]) || line[i] ~ /^[0-9]+\. /)) break
        s = line[i]; sub(/^[[:space:]]+/, "", s); printf "%s", s
      }
      print ""
    }' "$1"
}

# 段を探す語と別の、携帯の時計を直す文（R34・R44 の Scenario の THEN）。探す語の「時計が遅れ」「時計が進んでいます」や、
# 「時計を直した後も」には当たらない（review/code.md R47）
fix_clock='時計[^。]*を直します'

check_doc() {
  local file="$1" text server pc phone last_received erase restart restart_time accepted
  [[ -f "$file" ]] || die "手順書が無い: $file"
  text="$(<"$file")"
  server="$(grep -n '^## 2\. サーバを移す' "$file" | cut -d: -f1)" || true
  pc="$(grep -n '^## 3\. PC の収集アプリを移す' "$file" | cut -d: -f1)" || true
  phone="$(grep -n '^## 4\. 携帯を移す' "$file" | cut -d: -f1)" || true
  [[ -n "$server" && -n "$pc" && -n "$phone" ]] || die 'サーバ、PC、携帯の段がそろっていない'
  (( server < pc && pc < phone )) || die '移行の順がサーバ、PC、携帯になっていない'

  # last-received は新しい形のサーバにしか無い（0.1.x では走らない）。サーバの段より前に走らせない（review/code.md R3）
  first_last_received="$(grep -nF 'last-received' "$file" | head -1 | cut -d: -f1)" || true
  [[ -z "$first_last_received" || $first_last_received -gt $server ]] ||
    die 'last-received をサーバを移す前に走らせている（0.1.x のサーバでは走らない）'

  last_received="$(grep -nF 'last-received' "$file" | awk -F: -v p="$phone" '$1 >= p { print $1; exit }')" || true
  erase="$(grep -nE 'アンインストール|アプリを消す|アプリを削除' "$file" | awk -F: -v p="$phone" '$1 >= p { print $1; exit }')" || true
  apk="$(grep -nF '正式な鍵の APK' "$file" | awk -F: -v p="$phone" '$1 >= p { print $1; exit }')" || true
  [[ -n "$last_received" && -n "$erase" && -n "$apk" && $last_received -lt $erase && $erase -lt $apk ]] ||
    die '携帯の段で last-received、アンインストール、正式な鍵の APK の順が無い'

  restart="$(grep -nE '強制停止.*開き直|開き直し' "$file" | awk -F: -v p="$phone" '$1 >= p { print $1; exit }')" || true
  restart_time="$(grep -nE '時刻.*控|控.*時刻' "$file" | awk -F: -v p="$phone" -v r="${restart:-0}" '$1 >= p && $1 >= r { print $1; exit }')" || true
  [[ -n "$restart" && -n "$restart_time" && $restart -le $restart_time && $restart_time -lt $last_received ]] ||
    die '携帯の段で起動し直しと時刻の控えが last-received より前にない'

  grep -nF '起動し直しの時刻より後' "$file" | awk -F: -v p="$phone" '$1 >= p { found=1 } END { exit !found }' ||
    die '起動し直した時刻より後に届いた位置を見る記述が無い'
  grep -nF 'まだ（断った記録が残っている）' "$file" | awk -F: -v p="$phone" '$1 >= p { found=1 } END { exit !found }' ||
    die '断った記録が残る場合の判定が無い'
  grep -nE '入れ直しません|入れ直さない' "$file" | awk -F: -v p="$phone" '$1 >= p { found=1 } END { exit !found }' ||
    die '断った記録が残る場合に入れ直さない記述が無い'
  grep -nF '原本の欠けの報告' "$file" | awk -F: -v p="$phone" '$1 >= p { found=1 } END { exit !found }' ||
    die '受け入れる欠けに原本の欠けの報告が無い'
  # 判定できないときの段: アンインストールの行より前に、消さない・時計を直す・起動し直す・待つ（D25）
  cannot="$(grep -nF '判定できない' "$file" | awk -F: -v p="$phone" '$1 >= p { print $1; exit }')" || true
  [[ -n "$cannot" && $cannot -lt $erase ]] ||
    die '携帯の段に、アンインストールより前の判定できないときの段が無い'
  block_of "$file" "$cannot" | grep -qE '消さ(ず|ない)' || die '判定できないときの段に、アプリを消さない旨が無い'
  block_of "$file" "$cannot" | grep -qE "$fix_clock" || die '判定できないときの段に、時計を直す旨が無い'
  block_of "$file" "$cannot" | grep -qE '開き直|起動し直' || die '判定できないときの段に、起動し直す旨が無い'
  block_of "$file" "$cannot" | grep -qF '待' || die '判定できないときの段に、待つ旨が無い'
  block_of "$file" "$cannot" | grep -qF '位置の権限' ||
    die '判定できないときの段に、位置の記録が無い端末（位置の権限・位置の収集）の出口が無い'
  # 時計の遅れた携帯は送り続けても `まだ` のまま（判定は作られた時刻が 10 分以内の位置を求める）。
  # アンインストールより前に、消さずに時計を直して開き直して待つ段がある（review/code.md R34）
  behind="$(grep -nF '時計が遅れ' "$file" | awk -F: -v p="$phone" '$1 >= p { print $1; exit }')" || true
  [[ -n "$behind" && $behind -lt $erase ]] ||
    die '携帯の段に、アンインストールより前の時計の遅れた携帯の段が無い'
  block_of "$file" "$behind" | grep -qF '`まだ`' || die '時計の遅れの段に、ただの まだ の判定が無い'
  block_of "$file" "$behind" | grep -qE '消さ(ず|ない)' || die '時計の遅れの段に、アプリを消さない旨が無い'
  block_of "$file" "$behind" | grep -qE "$fix_clock" || die '時計の遅れの段に、時計を直す旨が無い'
  block_of "$file" "$behind" | grep -qE '開き直|起動し直' || die '時計の遅れの段に、起動し直す旨が無い'
  block_of "$file" "$behind" | grep -qF '待' || die '時計の遅れの段に、待つ旨が無い'
  # 時計の進んだ携帯は、時計が進む前の古い位置が残っていれば `判定できない` でなく `まだ` になり、位置の行は `先` と出る。
  # アンインストールより前に、その組み合わせを見分けて、消さずに時計を直して開き直して待つ段がある（review/code.md R44・D28（仮））
  ahead="$(grep -nF '時計が進んでいます' "$file" | awk -F: -v p="$phone" '$1 >= p { print $1; exit }')" || true
  [[ -n "$ahead" && $ahead -lt $erase ]] ||
    die '携帯の段に、アンインストールより前の、判定が まだ で位置の行が 先 の携帯の段が無い'
  block_of "$file" "$ahead" | grep -qF '`まだ`' || die '時計の進みの段に、ただの まだ の判定が無い'
  block_of "$file" "$ahead" | grep -qF '`先`' || die '時計の進みの段に、位置の行の 先 が無い'
  block_of "$file" "$ahead" | grep -qE '消さ(ず|ない)' || die '時計の進みの段に、アプリを消さない旨が無い'
  block_of "$file" "$ahead" | grep -qE "$fix_clock" || die '時計の進みの段に、時計を直す旨が無い'
  block_of "$file" "$ahead" | grep -qE '開き直|起動し直' || die '時計の進みの段に、起動し直す旨が無い'
  block_of "$file" "$ahead" | grep -qF '待' || die '時計の進みの段に、待つ旨が無い'
  # 時計を直した後も変わらない端末は、送れていない。待つ目安と、位置の権限・収集を確かめる出口がある（review/code.md R49 の (2)）
  block_of "$file" "$ahead" | grep -qE '[0-9]+ 分待' || die '時計の進みの段に、待つ時間の目安が無い'
  block_of "$file" "$ahead" | grep -qF '位置の権限' ||
    die '時計の進みの段に、時計を直しても変わらない端末（位置の権限・位置の収集）の出口が無い'
}

self_test() {
  local work="${TMPDIR:-/tmp}/owner-migration-doc.XXXXXX" bad
  work="$(mktemp -d "$work")"
  trap 'rm -rf "${work:-}"' EXIT
  cp "$doc" "$work/good.md"
  OWNER_MIGRATION_DOC="$work/good.md" check_doc "$work/good.md"
  bad="$work/bad.md"
  sed '/起動し直しの時刻より後/d' "$doc" >"$bad"
  if ( OWNER_MIGRATION_DOC="$bad" check_doc "$bad" ) >/dev/null 2>&1; then
    die '--self-test が不正な手順書を通した'
  fi
  bad="$work/bad-no-cannot-judge.md"
  grep -vF '判定が `判定できない` なら' "$doc" >"$bad"
  if ( OWNER_MIGRATION_DOC="$bad" check_doc "$bad" ) >/dev/null 2>&1; then
    die '--self-test が判定できないときの段の無い手順書を通した'
  fi
  bad="$work/bad-no-clock-behind.md"
  grep -vF '携帯の時計が遅れています' "$doc" >"$bad"
  if ( OWNER_MIGRATION_DOC="$bad" check_doc "$bad" ) >/dev/null 2>&1; then
    die '--self-test が時計の遅れた携帯の段の無い手順書を通した'
  fi
  bad="$work/bad-no-clock-ahead.md"
  sed 's/携帯の時計が進んでいます。/携帯を確かめます。/' "$doc" >"$bad"
  if ( OWNER_MIGRATION_DOC="$bad" check_doc "$bad" ) >/dev/null 2>&1; then
    die '--self-test が、判定が まだ で位置の行が 先 の携帯の段の無い手順書を通した'
  fi
  bad="$work/bad-ahead-erases.md"
  sed '/携帯の時計が進んでいます。/ s/携帯のアプリを消さず、/携帯の時計を見て、/g' "$doc" >"$bad"
  if ( OWNER_MIGRATION_DOC="$bad" check_doc "$bad" ) >/dev/null 2>&1; then
    die '--self-test が、時計の進みの段にアプリを消さない旨の無い手順書を通した'
  fi
  # 段を折り返しても（続きの行を字下げして次の行へ送っても）正しい手順書は通る（review/code.md R46 の F2）
  wrapped="$work/wrapped.md"
  sed -E '/^[0-9]+\. .*(判定できない|時計が遅れ|時計が進んでいます)/ s/直します。/直します。\n   /' "$doc" >"$wrapped"
  [[ "$(wc -l <"$wrapped")" -gt "$(wc -l <"$doc")" ]] || die '--self-test が段を折り返せていない'
  OWNER_MIGRATION_DOC="$wrapped" check_doc "$wrapped" || die '--self-test が段を折り返した正しい手順書を落とした'
  # 段を探す語の前で折り返しても、段の 1 行目（`まだ` の判定）から読んで通る（review/code.md R48）
  wrapped="$work/wrapped-before-word.md"
  sed -E -e 's/^(3\. .*、)(携帯の時計が遅れています。)/\1\n   \2/' \
    -e 's/^(4\. .*、)(携帯の時計が進んでいます。)/\1\n   \2/' \
    -e 's/^(6\. 判定が )(`判定できない` なら)/\1\n   \2/' "$doc" >"$wrapped"
  [[ "$(wc -l <"$wrapped")" -eq "$(( $(wc -l <"$doc") + 3 ))" ]] || die '--self-test が探す語の前で 3 段を折り返せていない'
  OWNER_MIGRATION_DOC="$wrapped" check_doc "$wrapped" ||
    die '--self-test が探す語の前で段を折り返した正しい手順書を落とした'
  # 各段から携帯の時計を直す文を消すと落ちる（review/code.md R47）
  local word
  for word in '携帯の時計が遅れています' '携帯の時計が進んでいます' '判定が `判定できない` なら'; do
    bad="$work/bad-no-fix-clock.md"
    sed "/$word/ s/携帯の時計（設定の日付と時刻の自動設定）を直します。//" "$doc" >"$bad"
    cmp -s "$doc" "$bad" && die "--self-test が「$word」の段から時計を直す文を消せていない"
    if ( OWNER_MIGRATION_DOC="$bad" check_doc "$bad" ) >/dev/null 2>&1; then
      die "--self-test が「$word」の段に時計を直す旨の無い手順書を通した"
    fi
  done
  bad="$work/bad-ahead-no-position.md"
  sed '/携帯の時計が進んでいます。/ s/携帯の位置の権限が許されているか/携帯の設定を/' "$doc" >"$bad"
  if ( OWNER_MIGRATION_DOC="$bad" check_doc "$bad" ) >/dev/null 2>&1; then
    die '--self-test が、時計の進みの段に位置の権限を確かめる出口の無い手順書を通した'
  fi
  bad="$work/bad-no-position.md"
  sed 's/携帯の位置の権限が許されているか/携帯の設定を/' "$doc" >"$bad"
  if ( OWNER_MIGRATION_DOC="$bad" check_doc "$bad" ) >/dev/null 2>&1; then
    die '--self-test が位置の記録の無い端末の出口の無い手順書を通した'
  fi
  bad="$work/bad-before-server.md"
  awk '/^## 1\. / { print; print "1. `ashiato-setup.exe last-received` を実行し、出力を保存します。"; next } { print }' "$doc" >"$bad"
  if ( OWNER_MIGRATION_DOC="$bad" check_doc "$bad" ) >/dev/null 2>&1; then
    die '--self-test がサーバを移す前の last-received を通した'
  fi
  echo 'OK: 手順書の順序・携帯の確認・欠けの記述を確認'
  rm -rf "$work"
  trap - EXIT
}

if [[ "${1:-}" == --self-test && $# == 1 ]]; then
  self_test
  exit 0
fi
[[ $# == 0 ]] || { echo "使い方: $0 | --self-test" >&2; exit 2; }
echo '== Scenario: 手順書は、サーバ・PC の収集アプリ・携帯の順で、携帯は追いついたことを見てから消す'
echo '== Scenario: 手順書の携帯の段は、アプリを起動し直してから見て、断った記録が残っていれば入れ直さない'
echo '== Scenario: 手順書の携帯の段は、判定できないときは消さずに、時計を直して起動し直してから待つ'
echo '== Scenario: 手順書の携帯の段は、判定が まだ で位置の行が 先 のときは消さずに、時計を直して起動し直してから待つ'
check_doc "$doc"
echo 'OK: owner-migration.md'
