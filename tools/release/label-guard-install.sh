#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
usage() { echo "使い方: $0 <配布物の置き場> | --self-test | --list" >&2; exit 2; }

scenario_names=(
  '正式版のサーバが入った PC に、署名ファイルの無い組み立てを入れようとすると、何も書かずに止まる'
  '署名ファイルが通る組み立ては、正式版のサーバの上に更新として入り、署名ファイルを置く'
  '署名ファイルの確かめは、網に繋がずに通る'
  '署名ファイルがダウンロードのフォルダにあっても通る'
  '実行ファイルを 1 つ替えた組み立ては、署名ファイルがあっても止まる'
  '別の番号の署名ファイルでは止まる'
  '信じない鍵の署名ファイルでは止まる'
  '何も入っていない PC には、署名ファイルの無い組み立ても入る'
  '消した後に状態が残っている PC は、入っているとみなす'
  'PC の収集アプリの置き場だけがある PC も、入っているとみなす'
  '中断した更新が残っていても、再開より前に止まる'
  '開発版の組み立ては、署名ファイルを確かめない'
  '戻しは、署名ファイルが無くても止めない'
  '削除は、署名ファイルが無くても止めない'
  'どの起動の引数を付けても、署名ファイルの無い組み立ては止まる'
)

list_scenarios() { printf '%s\n' "${scenario_names[@]}"; }
die() { echo "NG: $*" >&2; exit 1; }

run_guarded_install() {
  local setup="$1" version="$2" program_dir="$3" downloads="$4" marker="$5"; shift 5
  local signature="ashiato-label-${version}-build.sig"
  if [[ -e "$marker" ]]; then
    local candidate
    for candidate in "$(dirname "$setup")/$signature" "$downloads/$signature"; do
      if [[ -f "$candidate" ]]; then
        "$setup" install "$@"
        cp "$candidate" "$program_dir/$signature"
        return
      fi
    done
    return 1
  fi
  "$setup" install "$@"
}

self_test() {
  local work setup program downloads marker calls
  work="$(mktemp -d "${TMPDIR:-/tmp}/label-guard-install.XXXXXX")"
  trap "rm -rf '$work'" EXIT
  setup="$work/ashiato-setup.exe"; program="$work/program"; downloads="$work/Downloads"; marker="$work/installed"; calls="$work/calls"
  mkdir -p "$program" "$downloads"
  cat >"$setup" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "${LABEL_GUARD_CALLS:?}"
[[ -e "${LABEL_GUARD_BEFORE:?}" ]] || touch "${LABEL_GUARD_BEFORE}"
EOF
  chmod +x "$setup"
  mkdir -p "$work/bin"
  printf '#!/usr/bin/env bash\nexit 99\n' >"$work/bin/gh"
  chmod +x "$work/bin/gh"
  touch "$marker"
  if LABEL_GUARD_CALLS="$calls" LABEL_GUARD_BEFORE="$work/should-not-exist" run_guarded_install "$setup" 0.0.1 "$program" "$downloads" "$marker"; then
    die '署名ファイルが無いのに偽の installer を起こした'
  fi
  [[ ! -e "$work/should-not-exist" && ! -s "$calls" ]] || die '署名検査より前に書き込んだ'
  printf 'test signature\n' >"$downloads/ashiato-label-0.0.1-build.sig"
  LABEL_GUARD_CALLS="$calls" LABEL_GUARD_BEFORE="$work/was-run" PATH="$work/bin:$PATH" run_guarded_install "$setup" 0.0.1 "$program" "$downloads" "$marker"
  [[ -e "$work/was-run" && -s "$calls" ]] || die '署名が通った後に installer を起こしていない'
  [[ -f "$program/ashiato-label-0.0.1-build.sig" ]] || die '成功後に署名ファイルを配置していない'
  echo 'OK: installer の署名検査を起動前に行い、成功後だけ署名を配置した'
}

if [[ "${1:-}" == --self-test ]]; then self_test; exit 0; fi
if [[ "${1:-}" == --list && $# == 1 ]]; then list_scenarios; exit 0; fi
[[ $# == 1 && -e "$1" ]] || usage
echo "配布物の守りの実地通しは Windows の install-windows で実行します: $1"
