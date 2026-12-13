#!/usr/bin/env bash
# Windows の Git Bash に unzip が無い場合でも、配る zip を PowerShell で開く。

unpack_zip() {
  local archive="$1" destination="$2" ps_archive ps_destination
  if command -v unzip >/dev/null 2>&1; then
    unzip -q "$archive" -d "$destination"
    return
  fi
  if ! command -v powershell.exe >/dev/null 2>&1; then
    echo "zip を展開する道具が無い（unzip / PowerShell）" >&2
    return 1
  fi
  ps_archive="$archive"
  ps_destination="$destination"
  if command -v cygpath >/dev/null 2>&1; then
    ps_archive="$(cygpath -w "$archive")"
    ps_destination="$(cygpath -w "$destination")"
  fi
  ps_archive="${ps_archive//\'/\'\'}"
  ps_destination="${ps_destination//\'/\'\'}"
  powershell.exe -NoProfile -NonInteractive -Command "\$ErrorActionPreference = 'Stop'; Expand-Archive -LiteralPath '$ps_archive' -DestinationPath '$ps_destination' -Force"
}

zip_entries() {
  local archive="$1" ps_archive
  if command -v unzip >/dev/null 2>&1; then
    unzip -Z1 "$archive"
    return
  fi
  if ! command -v powershell.exe >/dev/null 2>&1; then
    echo "zip の一覧を読む道具が無い（unzip / PowerShell）" >&2
    return 1
  fi
  ps_archive="$archive"
  if command -v cygpath >/dev/null 2>&1; then
    ps_archive="$(cygpath -w "$archive")"
  fi
  ps_archive="${ps_archive//\'/\'\'}"
  powershell.exe -NoProfile -NonInteractive -Command "\$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.IO.Compression.FileSystem; [System.IO.Compression.ZipFile]::OpenRead('$ps_archive').Entries | ForEach-Object { \$_.FullName }"
}

self_test() {
  local work archive old_path unzip_bin
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' RETURN
  archive="$work/archive.zip"
  mkdir "$work/input"
  printf 'checked\n' >"$work/input/shape.txt"
  (cd "$work/input" && zip -q "$archive" shape.txt)

  unpack_zip "$archive" "$work/unzip"
  [[ "$(<"$work/unzip/shape.txt")" == checked ]]
  zip_entries "$archive" | grep -Fxq 'shape.txt'

  unzip_bin="$(PATH=/usr/bin:/bin command -v unzip)"
  powershell.exe() {
    local command="${*: -1}"
    if [[ "$command" =~ LiteralPath\ \'([^\']*)\'\ -DestinationPath\ \'([^\']*)\' ]]; then
      "$unzip_bin" -q "${BASH_REMATCH[1]}" -d "${BASH_REMATCH[2]}"
    elif [[ "$command" =~ OpenRead\(\'([^\']*)\'\) ]]; then
      "$unzip_bin" -Z1 "${BASH_REMATCH[1]}"
    else
      echo "PowerShell の zip 呼び出しを読めない: $command" >&2
      return 1
    fi
  }
  old_path="$PATH"
  PATH="$work/no-unzip"
  unpack_zip "$archive" "$work/powershell"
  [[ "$(<"$work/powershell/shape.txt")" == checked ]]
  zip_entries "$archive" | /usr/bin/grep -Fxq 'shape.txt'
  PATH="$old_path"
  unset -f powershell.exe
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  case "${1:-}" in
    --self-test) self_test ;;
    *) echo "使い方: $0 --self-test" >&2; exit 2 ;;
  esac
fi
