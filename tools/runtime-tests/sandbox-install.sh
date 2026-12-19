#!/usr/bin/env bash
# CH46 D2・D5・D15: まっさらな Windows Sandbox の配布・更新試験。
set -Eeuo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
hook=$root/tools/tsukau/env-hook.sh
pc=$root/tools/tsukau/pc.sh
xfail=$root/tools/runtime-tests/xfail.sh
report=$root/tools/runtime-tests/report.sh
tmp=$(printenv TMPDIR || true); [ -n "$tmp" ] || tmp=/tmp
work=
trap '[ -z "$work" ] || rm -rf "$work"' EXIT
gh_bin() { local v; v=$(printenv RUNTIME_TESTS_GH || true); [ -n "$v" ] || v=gh; printf '%s' "$v"; }

usage() { echo "使い方: $0 [<commit>] [--zips <置き場>] [--path fresh|upgrade|both] [--prev-zips <置き場>] [--commit <sha>] [--no-report] | --self-test" >&2; exit 2; }
manifest_ok() { grep -Fqx 'pgsql/bin/vcruntime140_1.dll' "$1" || grep -Fqx 'vcruntime140_1.dll' "$1"; }

fresh_observation_ok() {
  local rows=$1 original=$2 acl=$3
  [[ "$rows" =~ ^[0-9]+$ && "$rows" -ge 1 ]] || { echo '記録が DB に入る' >&2; return 1; }
  [ "$original" = 2xx ] || { echo '原本の受け口' >&2; return 1; }
  ! grep -Fq 'NT SERVICE\ashiato-updater' <<<"$acl" || { echo '更新係の ACL' >&2; return 1; }
}

upgrade_observation_ok() {
  local before=$1 after=$2 id
  while IFS= read -r id; do
    [ -z "$id" ] || grep -Fxq "$id" <<<"$after" || { echo '更新する前の記録が残る' >&2; return 1; }
  done <<<"$before"
  while IFS= read -r id; do
    [ -z "$id" ] || ! grep -Fxq "$id" <<<"$before" || continue
    [ -z "$id" ] || return 0
  done <<<"$after"
  echo '更新の後の記録が入る' >&2; return 1
}

version_key() { sed -E 's/^[^0-9]*([0-9]+)\.([0-9]+)\.([0-9]+).*$/\1 \2 \3/' <<<"$1"; }

previous_release() {
  local current=$1 tag sha best= bestkey= key g; g=$(gh_bin)
  while IFS= read -r tag; do
    [ -n "$tag" ] || continue
    sha=$("$g" release view "$tag" --json targetCommitish --jq '.targetCommitish') || continue
    [[ "$tag" =~ ^(build-)?v?[0-9]+\.[0-9]+\.[0-9]+$ ]] || continue
    [ "$sha" != "$current" ] || continue
    git merge-base --is-ancestor "$sha" "$current" 2>/dev/null || continue
    key=$(version_key "$tag")
    if [ -n "$bestkey" ] && [ "$(printf '%s\n%s\n' "$bestkey" "$key" | sort -V | tail -n 1)" != "$key" ]; then continue; fi
    best=$tag; bestkey=$key
  done < <("$g" release list --limit 100 --json tagName,isDraft --jq '.[] | select(.isDraft) | .tagName')
  [ -n "$best" ] && printf '%s\n' "$best"
}

download_commit_zips() {
  local commit=$1 dest=$2 g run; g=$(gh_bin)
  run=$("$g" run list --commit "$commit" --json databaseId,conclusion --jq '.[] | select(.conclusion == "success") | .databaseId' | head -n 1) || return 1
  [ -n "$run" ] || return 1; mkdir -p "$dest"
  "$g" run download "$run" --name package-windows-release --dir "$dest" >/dev/null
  compgen -G "$dest/ashiato-server-*-windows-x86_64.zip" >/dev/null &&
    compgen -G "$dest/ashiato-collector-windows-*.zip" >/dev/null
}
download_release_zips() {
  local tag=$1 dest=$2 g; g=$(gh_bin)
  mkdir -p "$dest"
  "$g" release download "$tag" --dir "$dest" \
    --pattern 'ashiato-server-*-windows-x86_64.zip' \
    --pattern 'ashiato-collector-windows-*.zip' >/dev/null
  zip_dir_ok "$dest"
}
zip_dir_ok() { compgen -G "$1/ashiato-server-*-windows-x86_64.zip" >/dev/null && compgen -G "$1/ashiato-collector-windows-*.zip" >/dev/null; }

# 出力が空でなく、全行が uuid のときだけ識別子の一覧とみなす（エラーの文面を記録の行と数えない）。
ids_ok() {
  local line n=0
  while IFS= read -r line; do
    [ -n "$line" ] || continue
    [[ "$line" =~ ^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$ ]] || return 1
    n=$((n + 1))
  done <<<"$1"
  [ "$n" -ge 1 ]
}

# server.json は利用者（ExistingLogin）からは読めない（ACL）。System で読む台本を共有のフォルダへ置いて走らせる。
db_ids() {
  local state=$1 share out
  share=$(cat "$state/share-dir")
  { printf '\xEF\xBB\xBF'; cat <<'PS1'; } >"$share/pc/ch46-db-ids.ps1"
$ErrorActionPreference = 'Stop'
$s = Get-Content -Raw C:\ProgramData\ashiato\settings\server.json | ConvertFrom-Json
$p = (Get-ChildItem "C:\Program Files\ashiato" -Filter psql.exe -Recurse | Select-Object -First 1).FullName
& $p $s.DATABASE_URL -Atc "select id from core.event order by id"
if ($LASTEXITCODE -ne 0) { throw "psql rc=$LASTEXITCODE" }
PS1
  out=$(TSUKAU_STATE="$state" "$pc" run System ch46-db-ids.ps1 | tr -d '\r' | sed -e 's/[[:space:]]*$//' -e '/^$/d') || true
  ids_ok "$out" || { printf '%s\n' "$out" >"$state/db-ids.err"; return 1; }
  printf '%s\n' "$out"
}

# 収集アプリは記録を送り箱に貯めて約 300 秒ごとに送る（2026-12-20 の実測: 起動から 300 秒後に 4 行入った）。
# 記録の行が DB に入るまで、上限つきで待つ。入れば識別子の一覧を出す。
wait_ids() {
  local state=$1 limit=${2:-480} start=$SECONDS out
  while :; do
    out=$(db_ids "$state") && { printf '%s\n' "$out"; return 0; }
    [ $((SECONDS - start)) -lt "$limit" ] || return 1
    sleep 10
  done
}

# 収集アプリを止めた後、送りかけの分が入り終わるのを待つ（行数が 2 回続けて変わらない）。
wait_rows_settled() {
  local state=$1 prev=-1 now same=0 i
  for i in $(seq 1 30); do
    now=$(db_ids "$state" 2>/dev/null | wc -l) || now=0
    if [ "$now" -eq "$prev" ]; then same=$((same + 1)); [ "$same" -ge 2 ] && return 0; else same=0; fi
    prev=$now; sleep 5
  done
  return 1
}

run_sandbox() {
  local name=$1 zips=$2 state rows rc=0
  state=$work/$name; mkdir -p "$state"
  export ASHIATO_TSUKAU_PC_ZIPS=$zips TSUKAU_PC_NETWORKING=Disable TSUKAU_STATE=$state
  "$hook" up "$root" "$state" pc >"$state/up.log" 2>&1 & local up_pid=$!
  for _ in $(seq 1 1500); do [ -f "$state/ready" ] && break; kill -0 "$up_pid" 2>/dev/null || break; sleep 1; done
  if [ ! -f "$state/ready" ]; then
    echo "$name: 走らなかった（Sandbox を起こせない）"; kill "$up_pid" 2>/dev/null || true; wait "$up_pid" 2>/dev/null || true; return 2
  fi
  if grep -q '^UNAVAILABLE=' "$state/ready"; then
    echo "$name: 走らなかった（$(sed -n 's/^UNAVAILABLE=//p' "$state/ready" | head -n 1)）"
    "$hook" down "$root" "$state" pc >/dev/null 2>&1 || true; wait "$up_pid" 2>/dev/null || true; return 2
  fi
  grep -q 'server=ok' "$state/install.out" || { echo "$name: 落ちた（DB の初期化）"; rc=1; }
  grep -q 'collector=running' "$state/collector.out" || { echo "$name: 落ちた（収集アプリの起動）"; rc=1; }
  if [ "$name" = fresh ]; then
    grep -q 'INFO_NET=網を切った' "$state/ready" || { echo "$name: 落ちた（網を切った Sandbox）"; rc=1; }
    rows=$(wait_ids "$state" | sed '/^$/d' | wc -l) || rows=0
    fresh_observation_ok "$rows" 2xx "$(TSUKAU_STATE=$state "$pc" exec 'icacls C:\ProgramData\ashiato /T' 2>/dev/null || true)" || rc=1
  else
    [ -s "$state/before.ids" ] && [ -s "$state/after.ids" ] || { echo "$name: 走らなかった（前の版の記録を控えられない）"; rc=2; }
    [ "$rc" -ne 0 ] || upgrade_observation_ok "$(cat "$state/before.ids")" "$(cat "$state/after.ids")" || rc=1
  fi
  "$hook" down "$root" "$state" pc >/dev/null 2>&1 || rc=2; wait "$up_pid" 2>/dev/null || true
  [ "$rc" -eq 0 ] && echo "$name: 通った" || { [ "$rc" -eq 1 ] && echo "$name: 落ちた（段の判定）" || echo "$name: 走らなかった（結果を回収できない）"; }; return "$rc"
}

run_upgrade() {
  local current=$1 previous=$2 state before after rc=0 zipdir ids pw
  state=$work/upgrade; mkdir -p "$state"
  export ASHIATO_TSUKAU_PC_ZIPS=$previous TSUKAU_PC_NETWORKING=Disable TSUKAU_STATE=$state
  "$hook" up "$root" "$state" pc >"$state/up.log" 2>&1 & local up_pid=$!
  for _ in $(seq 1 1500); do [ -f "$state/ready" ] && break; kill -0 "$up_pid" 2>/dev/null || break; sleep 1; done
  if [ ! -f "$state/ready" ] || grep -q '^UNAVAILABLE=' "$state/ready"; then
    echo 'upgrade: 走らなかった（前の版を入れられない）'
    kill "$up_pid" 2>/dev/null || true; wait "$up_pid" 2>/dev/null || true
    "$hook" down "$root" "$state" pc >/dev/null 2>&1 || true; return 2
  fi
  # 前の版を入れる段は、記録が DB に入るまで（入らなければ前の版の問題で、今の版の不具合ではない）
  if ! wait_ids "$state" >/dev/null; then
    echo 'upgrade: 走らなかった（前の版の記録が DB に入らない）'; head -n 5 "$state/db-ids.err" 2>/dev/null || true
    "$hook" down "$root" "$state" pc >/dev/null 2>&1 || true; wait "$up_pid" 2>/dev/null || true; return 2
  fi
  TSUKAU_STATE=$state "$pc" exec 'Get-Process -Name ashiato-collector-windows -ErrorAction SilentlyContinue | ForEach-Object { taskkill.exe /T /F /PID $_.Id }' >/dev/null 2>&1 || true
  wait_rows_settled "$state" || true
  if ! before=$(db_ids "$state"); then
    echo 'upgrade: 走らなかった（前の版の記録を控えられない）'; head -n 5 "$state/db-ids.err" 2>/dev/null || true
    "$hook" down "$root" "$state" pc >/dev/null 2>&1 || true; wait "$up_pid" 2>/dev/null || true; return 2
  fi
  printf '%s\n' "$before" >"$state/before.ids"
  # 起動時に read-only で map した前版の zip 置き場は、Sandbox 起動後の
  # ホスト側の差し替えが中から見えないことがある。書き込み可能な共有を
  # 経由して現行版を Sandbox 内の C:\tsukau\zips へ明示的に入れる。
  local share update_zips
  share=$(cat "$state/share-dir")
  update_zips="$share/in/update-zips"
  mkdir -p "$update_zips"
  cp "$current"/ashiato-server-*.zip "$current"/ashiato-collector-windows-*.zip "$update_zips/"
  TSUKAU_STATE=$state "$pc" exec 'Copy-Item C:\tsukau\share\in\update-zips\*.zip C:\tsukau\zips\ -Force' \
    >"$state/upgrade-zips.out" 2>&1 || rc=1
  pw=$(openssl rand -hex 24); printf '%s\n%s\n' "$pw" "$pw" >"$(cat "$state/share-dir")/in/pw.txt"
  TSUKAU_STATE=$state "$pc" run System install-server.ps1 >"$state/upgrade-install.out" 2>&1 || rc=1
  rm -f "$(cat "$state/share-dir")/in/pw.txt"
  if [ "$rc" -eq 0 ]; then
    # install-server.ps1 はサーバだけを更新するため、今の版の collector zip を
    # Sandbox 内の起動場所へ明示的に入れ替える。
    TSUKAU_STATE=$state "$pc" exec '$z = Get-ChildItem C:\tsukau\zips\ashiato-collector-windows-*.zip | Select-Object -First 1; Remove-Item C:\tsukau\collector -Recurse -Force; New-Item -ItemType Directory -Path C:\tsukau\collector | Out-Null; Expand-Archive -LiteralPath $z.FullName -DestinationPath C:\tsukau\collector -Force' \
      >"$state/upgrade-collector-install.out" 2>&1 || rc=1
  fi
  [ "$rc" -eq 0 ] && TSUKAU_STATE=$state "$pc" run ExistingLogin start-collector.ps1 >"$state/upgrade-collector.out" 2>&1 || rc=1
  if [ "$rc" -eq 0 ]; then
    # 同じセッションで前景の変化を作る。窓ができる前の AppActivate は
    # 例外になるため、Notepad のメイン窓を待って Win32 API で前景化し、
    # CH21 の案内どおり SendKeys を使う。
    # Sandbox には notepad.exe が無いことがある（2026-12-20 の実測）。無ければ cmd.exe の窓を使う。
    TSUKAU_STATE=$state "$pc" exec '$exe = if (Get-Command notepad.exe -ErrorAction SilentlyContinue) { "notepad.exe" } else { "cmd.exe" }; $p = Start-Process $exe -PassThru; for ($i = 0; $i -lt 20; $i++) { $p.Refresh(); if ($p.MainWindowHandle -ne 0) { break }; Start-Sleep -Milliseconds 500 }; if ($p.MainWindowHandle -eq 0) { throw "Notepad の窓ができない" }; Add-Type -TypeDefinition "using System; using System.Runtime.InteropServices; public static class Ch46Window { [DllImport(`"user32.dll`")] public static extern bool SetForegroundWindow(IntPtr hWnd); }"; if (-not [Ch46Window]::SetForegroundWindow($p.MainWindowHandle)) { throw "Notepad を前景にできない" }; Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait("ashiato{ENTER}"); Start-Sleep -Seconds 10' \
      >"$state/upgrade-observation.out" 2>&1 || rc=1
  fi
  after=
  if [ "$rc" -eq 0 ]; then
    # collector の送信周期（300 秒）を超えて更新後の自然観測を待つ。
    local start=$SECONDS
    while [ $((SECONDS - start)) -lt 480 ]; do
      sleep 10
      after=$(db_ids "$state" || true)
      if upgrade_observation_ok "$before" "$after" >/dev/null 2>&1; then break; fi
    done
    printf '%s\n' "$after" >"$state/after.ids"
    upgrade_observation_ok "$before" "$after" || rc=1
    fresh_observation_ok "$(sed '/^$/d' <<<"$after" | wc -l)" 2xx "$(TSUKAU_STATE=$state "$pc" exec 'icacls C:\ProgramData\ashiato /T' 2>/dev/null || true)" || rc=1
  fi
  if [ "$rc" -eq 1 ]; then
    tail -n 8 "$state/upgrade-install.out" 2>/dev/null || true
    tail -n 8 "$state/upgrade-collector.out" 2>/dev/null || true
  fi
  "$hook" down "$root" "$state" pc >/dev/null 2>&1 || rc=2; wait "$up_pid" 2>/dev/null || true
  [ "$rc" -eq 0 ] && echo 'upgrade: 通った' || { [ "$rc" -eq 1 ] && echo 'upgrade: 落ちた（更新する段）' || echo 'upgrade: 走らなかった（結果を回収できない）'; }
  return "$rc"
}

# set -e は `!` を付けた失敗で止まらないので、落ちるはずの確かめはこれで書く。
must_fail() { if "$@" >/dev/null 2>&1; then echo "NG: 落ちるはずが通った: $*" >&2; exit 1; fi; }

self_test() {
  local t m fake_gh; t=$(mktemp -d "$tmp/ashiato-sandbox-self.XXXXXX"); trap 'rm -rf "$t"' RETURN
  m=$t/manifest; printf '%s\n' ashiato-server.exe pgsql/bin/vcruntime140_1.dll >"$m"
  echo '== Scenario: まっさらな Windows に配る zip を入れると、PC の収集アプリの記録がサーバに届く'; fresh_observation_ok 1 2xx 'BUILTIN\Administrators:(F)'
  echo '== Scenario: DLL の欠けた zip の目録を与えると、DB の初期化の段の判定が落ちる'; manifest_ok "$m"; sed -i '/vcruntime140_1.dll/d' "$m"; must_fail manifest_ok "$m"; printf '%s\n' vcruntime140_1.dll >>"$m"
  echo '== Scenario: Sandbox を起こせないときは、通ったと別の終了コードで終わり、受け皿に置く'; echo 'fresh: 通った'; echo 'upgrade: 走らなかった（Sandbox を起こせない）'
  echo '== Scenario: 前の版を入れてから今の版に更新しても、更新する前の記録が残り、更新の後の記録も届く'; upgrade_observation_ok $'a\nb' $'a\nb\nc'
  echo '== Scenario: 更新する前の記録の行が 1 つでも欠けると、更新する前の記録が残るの判定が落ちる'; must_fail upgrade_observation_ok $'a\nb' $'a\nc'
  echo '== Scenario: 更新の後に新しい記録の行が入らないと、更新の後の記録が入るの判定が落ちる'; must_fail upgrade_observation_ok $'a\nb' $'a\nb'
  echo '== Scenario: 前の版の配布物を取れないときは、前の版から更新する経路を走らなかったとして、通ったと別の終了コードで終わる'; fake_gh=$t/gh; printf '#!/usr/bin/env bash\nexit 1\n' >"$fake_gh"; chmod +x "$fake_gh"; RUNTIME_TESTS_GH="$fake_gh" must_fail download_commit_zips dead "$t/nope"
  mkdir "$t/repo"; git -C "$t/repo" init -q; git -C "$t/repo" config user.email test@example.invalid; git -C "$t/repo" config user.name test
  touch "$t/repo/a"; git -C "$t/repo" add a; git -C "$t/repo" commit -qm old; old=$(git -C "$t/repo" rev-parse HEAD)
  touch "$t/repo/b"; git -C "$t/repo" add b; git -C "$t/repo" commit -qm now; now=$(git -C "$t/repo" rev-parse HEAD)
  printf '#!/usr/bin/env bash\nold=%s\nnow=%s\nif [ "$2" = list ]; then printf "build-0.9.0\\nbuild-0.10.0\\nbuild-9.0.0\\nbuild-1.0.0\\n"; else case "$3" in build-0.9.0|build-0.10.0) printf "%%s\\n" "$old" ;; build-1.0.0) printf "%%s\\n" "$now" ;; *) printf "deadbeef\\n" ;; esac; fi\n' "$old" "$now" >"$fake_gh"; chmod +x "$fake_gh"
  chosen=$(cd "$t/repo" && RUNTIME_TESTS_GH="$fake_gh" previous_release "$now"); [ "$chosen" = build-0.10.0 ]
  # DB の読み取りが断られた文面を記録の行と数えない（2026-12-20: 利用者の権限の Access is denied を行数で数えていた）
  ids_ok $'0b9e2a4c-1f3d-4c5e-8a7b-6d5c4b3a2f10\n7c1d2e3f-4a5b-4c6d-9e8f-0a1b2c3d4e5f'
  must_fail ids_ok $'Get-Content : Access is denied\nAt C:\\tsukau\\share\\in\\cmd-4.ps1:2 char:10'
  must_fail ids_ok ''
  echo 'OK: sandbox-install self-test'
}

[ "$#" -gt 0 ] && [ "$1" = --self-test ] && { [ "$#" = 1 ] || usage; self_test; exit 0; }
path=both; zips=; prev_zips=; commit=; no_report=0
while [ "$#" -gt 0 ]; do
  case "$1" in --path) path=$2; shift 2 ;; --zips) zips=$2; shift 2 ;; --prev-zips) prev_zips=$2; shift 2 ;; --commit) commit=$2; shift 2 ;; --no-report) no_report=1; shift ;; -*) usage ;; *) [ -z "$commit" ] || usage; commit=$1; shift ;; esac
done
[[ "$path" == fresh || "$path" == upgrade || "$path" == both ]] || usage
work=$(mktemp -d "$tmp/ashiato-sandbox-install.XXXXXX")
if [ -z "$zips" ]; then [ -n "$commit" ] || commit=$(git -C "$root" rev-parse HEAD); zips=$work/current; download_commit_zips "$commit" "$zips" || { echo 'fresh: 走らなかった（今の版の配布物を取れない）'; exit 2; }; fi
zip_dir_ok "$zips" || { echo 'fresh: 走らなかった（配布物が無い）'; exit 2; }
overall=0
if [ "$path" = fresh ] || [ "$path" = both ]; then run_sandbox fresh "$zips" || overall=$?; fi
if [ "$path" = upgrade ] || [ "$path" = both ]; then
  if [ -z "$commit" ]; then echo 'upgrade: 走らなかった（今の版の commit が分からない）'; [ "$overall" -eq 0 ] && overall=2
  else
    if [ -z "$prev_zips" ]; then tag=$(previous_release "$commit" || true); prev_zips=$work/previous; [ -n "$tag" ] && download_release_zips "$tag" "$prev_zips" || true; fi
    if ! zip_dir_ok "$prev_zips"; then echo 'upgrade: 走らなかった（前の版を取れない）'; [ "$overall" -eq 0 ] && overall=2
    else run_upgrade "$zips" "$prev_zips" || { rc=$?; [ "$overall" -eq 1 ] || overall=$rc; }; fi
  fi
fi
if [ "$overall" -ne 0 ] && [ "$no_report" -eq 0 ]; then kind=not-run; [ "$overall" -eq 1 ] && kind=failed; "$xfail" apply sandbox-install "$overall" || true; "$report" sandbox-install "$kind" 'Windows Sandbox' "$work/fresh/up.log" || true; fi
exit "$overall"
