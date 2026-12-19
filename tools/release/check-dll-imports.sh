#!/usr/bin/env bash
# Windows の配布 zip の exe・dll が読み込む DLL が、読む側から見える置き場か Windows の一覧にあることを確かめる。
# 使い方: check-dll-imports.sh <zip> | --self-test   （CH28 design D2〜D6・D9）
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
here="$root/tools/release"
usage() { echo "使い方: $0 <zip> | --self-test" >&2; exit 2; }

# 読む側から見える置き場。根の exe は根、pgsql/bin と pgsql/lib の直下は pgsql/bin（PostgreSQL は拡張の依存を postgres.exe の置き場から探す）。
# pgsql/lib/pgxs/… などの下の階層は含めず、自分と同じ置き場を見る（code.md R16・R20）
visible_dir() {
  local p="$1" d
  d="$(dirname "$p")"
  case "$d" in
    pgsql/bin|pgsql/lib) echo "pgsql/bin" ;;
    .) echo "." ;;
    *) echo "$d" ;;
  esac
}

check_zip() {
  # ASHIATO_WINDOWS_SYSTEM_DLLS は自己試験用の差し替え口（CRLF の一覧の試し。code.md R12・R22）。CI と台本は設定しない
  local zip="$1" sysfile="${ASHIATO_WINDOWS_SYSTEM_DLLS:-$here/windows-system-dlls.txt}"
  local exc="${ASHIATO_DLL_IMPORT_EXCEPTIONS:-$here/dll-import-exceptions.txt}"
  [ -f "$zip" ] || { echo "NG: zip が無い: $zip" >&2; return 1; }
  # 出力は変数に取ってから見る（grep -q が先に抜けて objdump が SIGPIPE で落ち、pipefail で誤って落ちるのを避ける。code.md R10）
  local targets; targets="$(objdump -i 2>/dev/null || true)"
  grep -q 'pei-x86-64' <<<"$targets" || { echo "NG: objdump が Windows の PE を読めない（pei-x86-64 が無い）" >&2; return 1; }
  local work; work="$(mktemp -d "${TMPDIR:-/tmp}/dllimports.XXXXXX")"
  # set -e で抜けても置き場を残さない（RETURN の trap は exit で走らない。code.md R6）
  trap "rm -rf $(printf '%q' "$work")" EXIT
  unzip -q "$zip" -d "$work/x" || { echo "NG: zip を展開できない: $zip" >&2; return 1; }

  declare -A orig=() have=() imports=() sys=()
  local line f lp name
  while IFS= read -r line; do
    line="${line%$'\r'}"  # Windows で保存した一覧（CRLF）の行末の CR を落とす（code.md R12）
    line="${line#"${line%%[![:space:]]*}"}"; line="${line%"${line##*[![:space:]]}"}"  # 前後の空白も落とす（code.md R23）
    [[ -z "$line" || "$line" == \#* ]] && continue
    sys["${line,,}"]=1
  done <"$sysfile"
  # 置き場にある exe・dll（小文字の相対パス → 元の相対パス）
  while IFS= read -r -d '' f; do
    f="${f#"$work/x/"}"; lp="${f,,}"
    orig["$lp"]="$f"
    have["$(dirname "$lp")/${lp##*/}"]=1
  done < <(find "$work/x" -type f \( -iname '*.exe' -o -iname '*.dll' \) -print0 | sort -z)

  local ng=0 out dll d
  local sorted; sorted="$(printf '%s\n' "${!orig[@]}" | sort)"
  while IFS= read -r lp; do
    [ -n "$lp" ] || continue
    f="${orig[$lp]}"
    # objdump は ELF なども rc=0 で読むので、形式が PE（pei-）であることまで見る（code.md R3）
    if ! out="$(objdump -p "$work/x/$f" 2>/dev/null)" || [[ "$(sed -n 's/.*[[:space:]]file format //p' <<<"$out" | awk -v n=1 'NR<=n')" != pei-* ]]; then
      echo "NG: $f: PE として読めない" >&2; ng=1; imports["$lp"]=""; continue
    fi
    # objdump -p は遅延読み込みの DLL を DLL Name: に出さない。名前を読めないまま通さず落とす（code.md R2）
    if [[ "$(awk '$1 == "Entry" && $2 == "d" { print $3 }' <<<"$out")" =~ [1-9a-fA-F] ]]; then
      echo "NG: $f: 遅延読み込みの表を持つ（この検査は遅延読み込みの DLL の名前を読めない）" >&2; ng=1
    fi
    imports["$lp"]="$(sed -n 's/^[[:space:]]*DLL Name: *//p' <<<"$out" | tr -d '\r' | tr 'A-Z' 'a-z' | sort -u | tr '\n' ' ')"
    d="$(visible_dir "$lp")"
    # 例外の表を (場所, DLL) の組で引く
    for dll in $(sed -n 's/^[[:space:]]*DLL Name: *//p' <<<"$out" | tr -d '\r' | sort -u); do
      name="${dll,,}"
      [[ -n "${have["$d/$name"]:-}" || -n "${sys[$name]:-}" || "$name" == api-ms-win-* ]] && continue
      if [ -f "$exc" ] && awk -F'\t' -v p="$lp" -v n="$name" '{sub(/\r$/, "")} /^#/||NF<2{next} p ~ /^pgsql\/lib\// && tolower($1)==p && tolower($2)==n {f=1} END{exit !f}' "$exc"; then continue; fi
      echo "NG: $f: $dll が読む側から見える置き場にも Windows の一覧にも無い" >&2; ng=1
    done
  done <<<"$sorted"

  # postgres.exe の読み込みが 1 つも取れないまま通さない
  if [ -n "${orig[pgsql/bin/postgres.exe]:-}" ] && [ -z "$(tr -d ' ' <<<"${imports[pgsql/bin/postgres.exe]:-}")" ]; then
    echo "NG: ${orig[pgsql/bin/postgres.exe]}: 読み込みが 1 つも取れない" >&2; ng=1
  fi

  # 古くなった例外（zip にその場所のファイルがあるときだけ見る）。行末の CR は落とす（Windows で保存した表。code.md R11）
  if [ -f "$exc" ]; then
    local place edll
    while IFS=$'\t' read -r place edll _; do
      place="${place%$'\r'}"; edll="${edll%$'\r'}"
      [[ -z "$place" || "$place" == \#* || -z "$edll" ]] && continue
      # 例外は pgsql/lib の下（使わない言語の拡張・拡張を作るときの試験の道具）に限る。
      # pgsql/bin や根の行を足すと、今回の VC ランタイムの欠けのような本物の欠けを黙って通す（code.md R4）
      if [[ "${place,,}" != pgsql/lib/* ]]; then
        echo "NG: 例外の表の行は pgsql/lib の下に限る: $place $edll" >&2; ng=1; continue
      fi
      lp="${place,,}"; name="${edll,,}"
      [ -n "${orig[$lp]:-}" ] || continue
      d="$(visible_dir "$lp")"
      if [[ " ${imports[$lp]:-}" != *" $name "* ]] || [[ -n "${have["$d/$name"]:-}" || -n "${sys[$name]:-}" || "$name" == api-ms-win-* ]]; then
        echo "NG: 古くなった例外: $place $edll" >&2; ng=1
      fi
    done <"$exc"
  fi
  return "$ng"
}

self_test() {
  command -v objdump >/dev/null || { echo "NG: objdump が無い" >&2; return 1; }
  local pe="$here/fake-pe.py" work; work="$(mktemp -d "${TMPDIR:-/tmp}/dllimpst.XXXXXX")"
  # 落ちて exit しても置き場を残さない（code.md R6）
  trap "rm -rf $(printf '%q' "$work")" EXIT
  local rc out
  # 偽の zip を組む。引数: 名前。stage は $work/<名前>/z（design D6 の表）。
  mk() { # <stage> : D6 の表のとおりの偽の zip の中身を作る
    local s="$1"; rm -rf "$s"; mkdir -p "$s/pgsql/bin" "$s/pgsql/lib"
    local e; for e in ashiato-server ashiato-setup ashiato-updater; do python3 "$pe" "$s/$e.exe" exe KERNEL32.dll ws2_32.dll; done
    python3 "$pe" "$s/pgsql/bin/postgres.exe" exe VCRUNTIME140.dll libpq.dll KERNEL32.dll
    python3 "$pe" "$s/pgsql/bin/libpq.dll" dll VCRUNTIME140.dll KERNEL32.dll
    python3 "$pe" "$s/pgsql/bin/msvcp140.dll" dll VCRUNTIME140.dll VCRUNTIME140_1.dll KERNEL32.dll api-ms-win-crt-runtime-l1-1-0.dll
    python3 "$pe" "$s/pgsql/bin/vcruntime140.dll" dll KERNEL32.dll api-ms-win-crt-runtime-l1-1-0.dll
    python3 "$pe" "$s/pgsql/bin/vcruntime140_1.dll" dll KERNEL32.dll api-ms-win-crt-runtime-l1-1-0.dll VCRUNTIME140.dll
    python3 "$pe" "$s/pgsql/lib/plpgsql.dll" dll postgres.exe VCRUNTIME140.dll KERNEL32.dll
    python3 "$pe" "$s/pgsql/bin/icudt67.dll" dll
  }
  zipit() { local s="$1" z="$2"; rm -f "$z"; (cd "$s" && zip -q -r "$z" .); }
  run() { out="$("$@" 2>&1)" && rc=0 || rc=$?; }
  expect_pass() { [ "$rc" = 0 ] || { echo "通るはずが落ちた: $out" >&2; return 1; }; }
  expect_fail() { [ "$rc" = 1 ] || { echo "落ちるはずが rc=$rc: $out" >&2; return 1; }; }
  shows() { local s; for s in "$@"; do grep -Fiq -- "$s" <<<"$out" || { echo "出力に $s が無い: $out" >&2; return 1; }; done; }
  hides() { local s; for s in "$@"; do ! grep -Fiq -- "$s" <<<"$out" || { echo "出力に $s がある: $out" >&2; return 1; }; done; }
  local me="$here/check-dll-imports.sh" s="$work/s" z="$work/t.zip"
  # 試験用の例外の表（本番の表に依らない）
  printf '# 試験用\npgsql/lib/plfake.dll\tfakelang.dll\t試験\n' >"$work/exc.txt"
  printf '# 空\n' >"$work/exc-empty.txt"
  export ASHIATO_DLL_IMPORT_EXCEPTIONS="$work/exc-empty.txt"

  echo "== Scenario: 読み込む DLL が置き場か Windows の一覧にあれば、名前の大文字と小文字が揺れても通る"
  mk "$s"; zipit "$s" "$z"; run "$me" "$z"; expect_pass

  # Windows で保存した一覧（CRLF）や行末に空白のある一覧でも名前で効く（code.md R12・R23）
  sed 's/$/ \t\r/' "$here/windows-system-dlls.txt" >"$work/sys-crlf.txt"
  mk "$s"; zipit "$s" "$z"; ASHIATO_WINDOWS_SYSTEM_DLLS="$work/sys-crlf.txt" run "$me" "$z"; expect_pass

  echo "== Scenario: msvcp140.dll が読む vcruntime140_1.dll を抜いた zip は、検査で落ちる"
  mk "$s"; rm "$s/pgsql/bin/vcruntime140_1.dll"; zipit "$s" "$z"; run "$me" "$z"; expect_fail
  shows "pgsql/bin/msvcp140.dll" "VCRUNTIME140_1.dll"

  echo "== Scenario: 読む DLL が zip にあっても、読む側から見えない置き場なら落ちる"
  mk "$s"; python3 "$pe" "$s/ashiato-setup.exe" exe KERNEL32.dll libpq.dll; zipit "$s" "$z"; run "$me" "$z"; expect_fail
  shows "ashiato-setup.exe" "libpq.dll"

  echo "== Scenario: pgsql/lib の dll が pgsql/lib にだけある DLL を読むと落ちる"
  mk "$s"; python3 "$pe" "$s/pgsql/lib/plsample.dll" dll libsample.dll; python3 "$pe" "$s/pgsql/lib/libsample.dll" dll KERNEL32.dll
  zipit "$s" "$z"; run "$me" "$z"; expect_fail
  shows "pgsql/lib/plsample.dll" "libsample.dll"

  echo "== Scenario: Windows の一覧にも zip にも無い DLL を読むと落ちる"
  mk "$s"; python3 "$pe" "$s/pgsql/bin/postgres.exe" exe VCRUNTIME140.dll libpq.dll libnotbundled.dll; zipit "$s" "$z"; run "$me" "$z"; expect_fail
  shows "pgsql/bin/postgres.exe" "libnotbundled.dll"

  echo "== Scenario: PE として読めない exe か dll があれば落ちる"
  mk "$s"; : >"$s/pgsql/bin/empty.dll"; zipit "$s" "$z"; run "$me" "$z"; expect_fail
  shows "pgsql/bin/empty.dll"
  # PE でない形式（ELF）を objdump は rc=0 で読む。形式まで見て落とす（code.md R3）
  mk "$s"; cp "$(type -P true)" "$s/pgsql/bin/elf.dll"; cp "$(type -P true)" "$s/ashiato-server.exe"
  zipit "$s" "$z"; run "$me" "$z"; expect_fail
  shows "pgsql/bin/elf.dll: PE として読めない" "ashiato-server.exe: PE として読めない"
  # 遅延読み込みの表の名前は objdump -p が出さない。読めないものとして落とす（code.md R2）
  mk "$s"; python3 "$pe" "$s/pgsql/bin/delayed.dll" dll --delay KERNEL32.dll; zipit "$s" "$z"; run "$me" "$z"; expect_fail
  shows "pgsql/bin/delayed.dll" "遅延読み込み"

  echo "== Scenario: objdump が PE を読めなければ、検査は飛ばさずに落ちる"
  mk "$s"; zipit "$s" "$z"
  mkdir -p "$work/fakebin"
  printf '#!/bin/sh\nif [ "$1" = "-i" ]; then echo "elf64-x86-64"; exit 0; fi\nexec %q "$@"\n' "$(command -v objdump)" >"$work/fakebin/objdump"
  chmod +x "$work/fakebin/objdump"
  run env PATH="$work/fakebin:$PATH" "$me" "$z"; expect_fail
  shows "objdump が Windows の PE を読めない"

  echo "== Scenario: postgres.exe から読み込みが 1 つも取れなければ落ちる"
  mk "$s"; python3 "$pe" "$s/pgsql/bin/postgres.exe" exe; zipit "$s" "$z"; run "$me" "$z"; expect_fail
  shows "pgsql/bin/postgres.exe"

  echo "== Scenario: 例外の表の拡張は通り、表に無い組は落ちる"
  mk "$s"; python3 "$pe" "$s/pgsql/lib/plfake.dll" dll fakelang.dll; python3 "$pe" "$s/pgsql/lib/other.dll" dll fakelang.dll
  zipit "$s" "$z"; ASHIATO_DLL_IMPORT_EXCEPTIONS="$work/exc.txt" run "$me" "$z"; expect_fail
  shows "pgsql/lib/other.dll"; hides "pgsql/lib/plfake.dll"
  # pgsql/lib の外の行で VC ランタイムの欠けを隠せない（code.md R4）
  printf 'pgsql/bin/msvcp140.dll\tVCRUNTIME140_1.dll\t隠す\n' >"$work/exc-vc.txt"
  mk "$s"; rm "$s/pgsql/bin/vcruntime140_1.dll"; zipit "$s" "$z"
  ASHIATO_DLL_IMPORT_EXCEPTIONS="$work/exc-vc.txt" run "$me" "$z"; expect_fail
  shows "pgsql/lib の下に限る" "pgsql/bin/msvcp140.dll: VCRUNTIME140_1.dll"
  # Windows で保存した表（CRLF）でも組で効く（code.md R11）
  printf '# 試験用\r\npgsql/lib/plfake.dll\tfakelang.dll\r\n' >"$work/exc-crlf.txt"
  mk "$s"; python3 "$pe" "$s/pgsql/lib/plfake.dll" dll fakelang.dll
  zipit "$s" "$z"; ASHIATO_DLL_IMPORT_EXCEPTIONS="$work/exc-crlf.txt" run "$me" "$z"; expect_pass

  echo "== Scenario: 例外が要らなくなった拡張があれば落ちる"
  mk "$s"; python3 "$pe" "$s/pgsql/lib/plfake.dll" dll fakelang.dll; python3 "$pe" "$s/pgsql/bin/fakelang.dll" dll KERNEL32.dll
  zipit "$s" "$z"; ASHIATO_DLL_IMPORT_EXCEPTIONS="$work/exc.txt" run "$me" "$z"; expect_fail
  shows "古くなった例外" "pgsql/lib/plfake.dll" "fakelang.dll"
  mk "$s"; python3 "$pe" "$s/pgsql/lib/plfake.dll" dll KERNEL32.dll
  zipit "$s" "$z"; ASHIATO_DLL_IMPORT_EXCEPTIONS="$work/exc.txt" run "$me" "$z"; expect_fail
  shows "古くなった例外" "pgsql/lib/plfake.dll" "fakelang.dll"

  echo "== Scenario: zip に無い拡張の例外の行は見ない"
  mk "$s"; zipit "$s" "$z"; ASHIATO_DLL_IMPORT_EXCEPTIONS="$work/exc.txt" run "$me" "$z"; expect_pass

  echo "== Scenario: Windows の一覧は VC ランタイムの名前を持たない"
  if grep -iqE '^(vcruntime|msvcp|concrt)' "$here/windows-system-dlls.txt"; then
    echo "Windows の一覧が VC ランタイムの名前を持つ" >&2; return 1
  fi
  echo "OK: check-dll-imports self-test"
}

case "${1:-}" in
  --self-test) [ $# = 1 ] || usage; self_test ;;
  ""|-*) usage ;;
  *) [ $# = 1 ] || usage; check_zip "$1" ;;
esac
