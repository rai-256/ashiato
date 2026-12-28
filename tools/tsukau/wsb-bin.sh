# shellcheck shell=bash
# wsb（Windows Sandbox の命令）の置き場を 1 行で出す。見つからなければ何も出さない（rc=0）。
# verify-batch.sh・env-hook.sh・pc.sh が source する（3 か所の重複を 1 つにした。review/code.md R39 の 4）。
# ハーネスの PATH には Windows のフォルダが無いので、PATH に無ければ、いま WSL を使っている Windows の利用者の
# %LOCALAPPDATA% の WindowsApps を見る（/mnt/c/Users/* を総なめにすると、利用者が複数いるとき他人の wsb.exe を選びうる）。
wsb_bin() {
  local lad
  if [ -n "${TSUKAU_TEST_WSB:-}" ]; then echo "$TSUKAU_TEST_WSB"; return 0; fi
  command -v wsb 2>/dev/null && return 0
  command -v wsb.exe 2>/dev/null && return 0
  [ -x /mnt/c/Windows/System32/cmd.exe ] || return 0
  lad="$(cd /mnt/c 2>/dev/null && /mnt/c/Windows/System32/cmd.exe /d /c 'echo %LOCALAPPDATA%' 2>/dev/null | tr -d '\r')" || return 0
  case "$lad" in '' | *%*) return 0 ;; esac
  lad="$(wslpath -u "$lad" 2>/dev/null)" || return 0
  if [ -e "$lad/Microsoft/WindowsApps/wsb.exe" ]; then echo "$lad/Microsoft/WindowsApps/wsb.exe"; fi
  return 0
}
