#!/usr/bin/env bash
# PC の配る zip（サーバ・収集アプリ）を、確認バッチの木から手元の Windows 側で組む（design D5（仮））。
# 使い方: build-pc.sh [--test-build <版>] [<置き場>]   置き場を省くと dist/tsukau-pc/<HEAD のコミット>/
#   --test-build <版>: 配る zip でなく、使い捨ての鍵で署名した試験の組み立て（CI の package-windows-test-new と同じ
#   package.sh windows … --test-build。出所の版は <版> に合わせる）を組み、署名ファイルと公開鍵（<名前>.label-test-key.pub）も
#   置き場に並べる。前の版から更新する経路の試験（sandbox-install.sh --upgrade-zips）に使う（CH46 review/code.md R19）
# 木を写すとき本物の合言葉（.env 系）と dist を Windows 側へ置かない。組めなければ rc≠0。
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
die() { echo "NG: build-pc: $*" >&2; exit 1; }

# 定数（design D5（仮））
WIN_BASE='C:\dev\ashiato2-tsukau-build'
WSL_BASE=/mnt/c/dev/ashiato2-tsukau-build
GIT_BASH='C:\Program Files\Git\bin\bash.exe'
CMD=/mnt/c/Windows/System32/cmd.exe
BUILD_LIMIT_S=2400

start=$SECONDS
command -v rsync >/dev/null || die 'rsync が無い'
[[ -x "$CMD" ]] || die "cmd.exe が無い: $CMD"
[[ -e "/mnt/c/Program Files/Git/bin/bash.exe" ]] || die 'Windows 側の Git Bash が無い'

test_version=
if [[ "${1:-}" == --test-build ]]; then
  [[ $# -ge 2 && "$2" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die '--test-build には <版>（例 0.0.3）が要る'
  test_version="$2"; shift 2
fi
[[ $# -le 1 ]] || die '使い方: build-pc.sh [--test-build <版>] [<置き場>]'
if [[ $# -ge 1 ]]; then
  dest="$1"
else
  head_sha="$(git -C "$root" rev-parse HEAD)" || die 'HEAD のコミットを読めない'
  dest="$root/dist/tsukau-pc/$head_sha"
fi
mkdir -p "$dest"
dest="$(cd "$dest" && pwd)"

src="$WSL_BASE/src" out="$WSL_BASE/out"
mkdir -p "$src" "$out"

# 同じ置き場（$WSL_BASE）を使う組み立てを同時に 2 つ走らせない（review/code.md R35 の 2）。
# 錠は WSL の側に置く（drvfs の上の flock は当てにしない）。別の回が組んでいれば待たずに落ちる
lock=/tmp/ashiato2-tsukau-build.lock
exec 9>"$lock" || die "錠を開けない: $lock"
flock -n 9 || die "別の build-pc.sh が組んでいる（錠: $lock）"

# .git は除く（削除の対象にもならない。P で写し側の .git を守る）。下の LICENSE だけの小さな履歴は、build.sh が HEAD の LICENSE を読むため。
# git が無視するもの（.gitignore。.claude/settings.local.json・.superpowers の作業場など）も写さず、前に写した分も消す（review/code.md R35 の 1）
rsync -a --delete --delete-excluded \
  --filter='P /.git/' --exclude .git \
  --exclude target --exclude node_modules --exclude web/dist --exclude dist/ \
  --exclude .env --exclude '.env.*' --exclude collector-android/local.properties \
  --exclude /.claude/settings.local.json --exclude /.superpowers/ \
  --filter=':- .gitignore' \
  "$root/" "$src/"
# 木を写したので、上の除外が効いたか確かめる（本物の合言葉を Windows 側の写しに置かない）
[[ ! -e "$src/.env" && ! -e "$src/dist" ]] || die '除外したはずの .env か dist が写しにある'

if [[ ! -d "$src/.git" ]]; then git -C "$src" -c safe.directory='*' init -q; fi
git -C "$src" -c safe.directory='*' -c user.name=tsukau -c user.email=tsukau@localhost add -f LICENSE
if ! git -C "$src" -c safe.directory='*' diff --cached --quiet HEAD -- LICENSE 2>/dev/null; then
  git -C "$src" -c safe.directory='*' -c user.name=tsukau -c user.email=tsukau@localhost commit -q -m license --allow-empty
fi

# 試験の組み立ては出所の版を <版> に替えて組む（CI の set_source と同じ。写しの Cargo.toml だけを替え、次の rsync が戻す）
if [[ -n "$test_version" ]]; then
  sed -i "/^\[workspace\.package\]/,/^\[/ s/^version = \".*\"/version = \"$test_version\"/" "$src/Cargo.toml"
  grep -q "^version = \"$test_version\"" "$src/Cargo.toml" || die "写しの出所の版を $test_version に替えられない"
fi
rm -rf "$out" "$out.label-test-key.pub"; mkdir -p "$out"
win_src="$(wslpath -w "$src")" win_out="$(wslpath -w "$out")"
echo "== build-pc: Windows 側で組む（上限 ${BUILD_LIMIT_S} 秒）"
# cmd.exe に長い 1 行を渡すと引用符が壊れるので、命令は .cmd の台本に書いて呼ぶ
step="$WSL_BASE/build-step.cmd"
{
  printf '@echo off\r\n'
  printf 'cd /d %s\r\n' "$win_src"
  printf 'set "PATH=%%USERPROFILE%%\\.cargo\\bin;%%ProgramFiles%%\\nodejs;%%PATH%%"\r\n'
  printf 'set "CARGO_TARGET_DIR=%s\\target"\r\n' "$WIN_BASE"
  printf 'set "PGSQL_CACHE_DIR=%s\\pgsql-cache"\r\n' "$WIN_BASE"
  # RUSTFLAGS は置かない: 置くと .cargo/config.toml の target の rustflags（crt-static）を上書きする（review/code.md R35 の 3）
  printf 'set "RUSTFLAGS="\r\n'
  if [[ -n "$test_version" ]]; then
    printf 'set "ASHIATO_BUILD_VERSION=%s"\r\n' "$test_version"
    printf '"%s" tools/release/package.sh windows "%s" --test-build\r\n' "$GIT_BASH" "${win_out//\\//}"
  else
    printf '"%s" tools/release/package.sh windows "%s"\r\n' "$GIT_BASH" "${win_out//\\//}"
  fi
  printf 'exit /b %%ERRORLEVEL%%\r\n'
} >"$step"
# WSL の timeout が殺すのは WSL 側の cmd.exe だけで、Windows 側の bash・cargo・rustc は残る（review/code.md R35 の 2）。
# 上限を超えたときと、外から TERM・INT・HUP が来たときは、命令行に置き場の名前を持つ Windows のプロセスを木ごと止める。
# 前面で待つと bash は trap を子が終わるまで遅らせるので、背景で走らせて wait で待つ
PS=/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe
kill_win_build() {
  [[ -x "$PS" ]] || return 0
  (cd /mnt/c && "$PS" -NoProfile -NonInteractive -Command \
    "Get-CimInstance Win32_Process | Where-Object { \$_.ProcessId -ne \$PID -and \$_.CommandLine -like '*ashiato2-tsukau-build*' } | ForEach-Object { & taskkill.exe /T /F /PID \$_.ProcessId *> \$null }") \
    >/dev/null 2>&1 || true
}
step_win="$(wslpath -w "$step")"
(cd /mnt/c && exec timeout --foreground "$BUILD_LIMIT_S" "$CMD" /c "$step_win") &
build_pid=$!
trap 'kill "$build_pid" 2>/dev/null; kill_win_build; die "組み立てを止めた（信号）"' TERM INT HUP
rc=0
wait "$build_pid" || rc=$?
trap - TERM INT HUP
if ((rc != 0)); then
  if ((rc == 124)); then kill_win_build; die "Windows 側の組み立てが上限 ${BUILD_LIMIT_S} 秒を超えた（Windows 側のプロセスを止めた）"; fi
  die "Windows 側の組み立てが落ちた（rc=$rc）"
fi

shopt -s nullglob
servers=("$out"/ashiato-server-*-windows-x86_64.zip) collectors=("$out"/ashiato-collector-windows-*.zip)
[[ ${#servers[@]} -eq 1 ]] || die "サーバの zip が ${#servers[@]} 個（1 個のはず）"
[[ ${#collectors[@]} -eq 1 ]] || die "収集アプリの zip が ${#collectors[@]} 個（1 個のはず）"
rm -f "$dest"/ashiato-server-*-windows-x86_64.zip "$dest"/ashiato-collector-windows-*.zip
cp "${servers[0]}" "${collectors[0]}" "$dest/"
if [[ -n "$test_version" ]]; then
  sigs=("$out"/ashiato-label-*-build.sig)
  [[ ${#sigs[@]} -eq 1 ]] || die "試験の組み立ての署名ファイルが ${#sigs[@]} 個（1 個のはず）"
  [[ -f "$out.label-test-key.pub" ]] || die '試験の組み立ての公開鍵が無い'
  rm -f "$dest"/ashiato-label-*-build.sig "$dest"/*.label-test-key.pub
  cp "${sigs[0]}" "$dest/"
  cp "$out.label-test-key.pub" "$dest/test-build.label-test-key.pub"
fi
echo "== build-pc: $((SECONDS - start)) 秒"
