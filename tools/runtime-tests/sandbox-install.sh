#!/usr/bin/env bash
# CH46 D2・D5・D15: まっさらな Windows Sandbox の配布・更新試験。
set -Eeuo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
hook=${RUNTIME_TESTS_HOOK:-$root/tools/tsukau/env-hook.sh}
pc=${RUNTIME_TESTS_PC:-$root/tools/tsukau/pc.sh}
xfail=$root/tools/runtime-tests/xfail.sh
report=${RUNTIME_TESTS_REPORT:-$root/tools/runtime-tests/report.sh}
tmp=$(printenv TMPDIR || true); [ -n "$tmp" ] || tmp=/tmp
work=
# RUNTIME_TESTS_KEEP=<置き場> なら、消す前に作業場所（Sandbox の出力・icacls の答え・控えた識別子）を写す（落ちた理由を追うため）
trap '[ -z "$work" ] || { [ -z "${RUNTIME_TESTS_KEEP:-}" ] || cp -r "$work" "$RUNTIME_TESTS_KEEP"/ 2>/dev/null || true; rm -rf "$work"; }' EXIT
gh_bin() { local v; v=$(printenv RUNTIME_TESTS_GH || true); [ -n "$v" ] || v=gh; printf '%s' "$v"; }

usage() { echo "使い方: $0 [<commit>] [--zips <置き場>] [--upgrade-zips <置き場>] [--path fresh|upgrade|both] [--prev-zips <置き場>] [--commit <sha>] [--no-report] | --self-test" >&2; exit 2; }
manifest_ok() { grep -Fqx 'pgsql/bin/vcruntime140_1.dll' "$1" || grep -Fqx 'vcruntime140_1.dll' "$1"; }
server_zip() { compgen -G "$1/ashiato-server-*-windows-x86_64.zip" | head -n 1; }
manifest_ok_zip() { local zip=$1 manifest=$2; zipinfo -1 "$zip" >"$manifest" 2>/dev/null && manifest_ok "$manifest"; }

fresh_observation_ok() {
  local rows=$1 original=$2 acl=$3
  [[ "$rows" =~ ^[0-9]+$ && "$rows" -ge 1 ]] || { echo '記録が DB に入る' >&2; return 1; }
  [ "$original" = 2xx ] || { echo '原本の受け口' >&2; return 1; }
  ! grep -Fq 'NT SERVICE\ashiato-updater' <<<"$acl" || { echo '更新係の ACL' >&2; return 1; }
}

original_status() {
  local state=$1 share out port
  share=$(cat "$state/share-dir")
  port=$(tr -d '\r\n' <"$share/pc/server-port.txt")
  { printf '\xEF\xBB\xBF'; cat <<'PS1'; } >"$share/pc/ch46-original.ps1"
$ErrorActionPreference = 'Stop'
$s = Get-Content -Raw C:\ProgramData\ashiato\settings\server.json | ConvertFrom-Json
$body = Join-Path $env:TEMP "ch46-original-$PID.bin"
try {
  [System.IO.File]::WriteAllBytes($body, [byte[]](1,2,3,4))
  $sha = (Get-FileHash -Algorithm SHA256 -LiteralPath $body).Hash.ToLowerInvariant()
  $uri = "http://127.0.0.1:__CH46_PORT__/media/originals/${sha}?user_id=$($s.ASHIATO_ARCHIVE_USER_ID)"
  $auth = @{ Authorization = "Bearer $($s.API_TOKEN)" }
  $step = "record"
  try {
    # 原本は、同じ利用者に同じ sha256 の写真の記録があるときだけ受ける（media.rs の find_record。無ければ 409 record_missing）。
    # 携帯の原本の流れと同じく、記録 → 原本の順で送る（tools/smoke.d の ST09 と同じ記録の形）
    $payload = [ordered]@{ kind = 'media'; sha256 = $sha; media_id = 7; volume = 'external_primary'; display_name = 'ch46-original.jpg'
      relative_path = 'DCIM/Camera/'; time_basis = 'taken'; tz_basis = 'exif' }
    $record = [ordered]@{ id = [guid]::NewGuid().ToString(); user_id = $s.ASHIATO_ARCHIVE_USER_ID; logical_source = 'c01-photo'
      external_id = $sha; device_id = 'ch46-runtime-test'; origin = 'collected'
      event_time = (Get-Date).ToUniversalTime().ToString("yyyy-MM-dd'T'HH:mm:ss.ffffff'Z'"); tz_offset_min = 540; tz_id = 'Asia/Tokyo'
      schema_version = 1; raw = ($payload | ConvertTo-Json -Compress); payload = $payload }
    $json = ConvertTo-Json -InputObject @($record) -Depth 5 -Compress
    Invoke-WebRequest -UseBasicParsing -Method Post -Uri "http://127.0.0.1:__CH46_PORT__/ingest" -Headers $auth `
      -Body ([System.Text.Encoding]::UTF8.GetBytes($json)) -ContentType 'application/json' | Out-Null
    $step = "original"
    $r = Invoke-WebRequest -UseBasicParsing -Method Put -Uri $uri -Headers $auth -InFile $body -ContentType 'application/octet-stream'
    $r.StatusCode
  } catch {
    # 断った段（record / original）と本文を先に出し、最後の行に状態番号を出す（呼ぶ側は最後の 3 桁を読む）
    Write-Output "step=$step body=$($_.ErrorDetails.Message)"
    if ($_.Exception.Response) { $_.Exception.Response.StatusCode.value__ } else { 0 }
  }
} finally { Remove-Item -LiteralPath $body -Force -ErrorAction SilentlyContinue }
PS1
  sed -i "s/__CH46_PORT__/$port/" "$share/pc/ch46-original.ps1"
  TSUKAU_STATE="$state" "$pc" run System ch46-original.ps1 >"$state/original.out" 2>&1 || true
  out=$(tr -d '\r' <"$state/original.out" | sed -n 's/[^0-9]*\([0-9][0-9][0-9]\).*/\1/p' | tail -n 1) || true
  # 2xx でなければ、断った理由を読めるように中の出力を残す
  [[ "${out:-0}" =~ ^2[0-9][0-9]$ ]] || tr -d '\r' <"$state/original.out" | sed 's/^/原本の受け口の出力: /' >&2
  printf '%s\n' "${out:-0}"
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
    # repo の外から呼ばれても、この repo の履歴で祖先を見る（review/code.md R30）
    git -C "${RUNTIME_TESTS_REPO:-$root}" merge-base --is-ancestor "$sha" "$current" 2>/dev/null || continue
    key=$(version_key "$tag")
    if [ -n "$bestkey" ] && [ "$(printf '%s\n%s\n' "$bestkey" "$key" | sort -V | tail -n 1)" != "$key" ]; then continue; fi
    best=$tag; bestkey=$key
  done < <("$g" release list --limit 100 --json tagName,isDraft --jq '.[] | select(.isDraft) | .tagName')
  [ -n "$best" ] && printf '%s\n' "$best"
}

# その commit の ci の workflow の成功した run（ほかの workflow の run は配る zip を持たない。review/code.md R8・R17）
ci_run_for() {
  local commit=$1 g; g=$(gh_bin)
  "$g" run list --commit "$commit" --workflow ci.yml --json databaseId,conclusion \
    --jq '.[] | select(.conclusion == "success") | .databaseId' | head -n 1
}
# 配る zip を <dest> に、更新の経路に使う試験の組み立て（zip・署名ファイル・試験の公開鍵）を <upgrade_dest> に落とす
download_commit_zips() {
  local commit=$1 dest=$2 upgrade_dest=${3:-} g run; g=$(gh_bin)
  run=$(ci_run_for "$commit") || return 1
  [ -n "$run" ] || return 1; mkdir -p "$dest"
  "$g" run download "$run" --name package-windows-release --dir "$dest" >/dev/null
  if [ -n "$upgrade_dest" ]; then
    mkdir -p "$upgrade_dest"
    "$g" run download "$run" --name package-windows-test-new --dir "$upgrade_dest" >/dev/null || true
    "$g" run download "$run" --name package-windows-test-label-keys --dir "$upgrade_dest" >/dev/null || true
  fi
  compgen -G "$dest/ashiato-server-*-windows-x86_64.zip" >/dev/null &&
    compgen -G "$dest/ashiato-collector-windows-*.zip" >/dev/null
}

# 更新の経路に使う試験の組み立ての署名ファイルと試験の公開鍵を、Sandbox に渡す置き場 <out> へ並べる（design D22（仮）・
# review/code.md R1）。正式版の系統（前の版）が入った Windows には、ラベルの署名の無い組み立ては入らない（ST64 の守り）。
# 配る zip は署名ファイルを持たず、本物の鍵はここに無いので、CI の試験の組み立て（package.sh windows … --test-build。
# 使い捨ての鍵で署名する）で更新する。公開鍵は 32 バイトの 16 進（test-label-env.sh と同じ形）で out/label-test-pubkey.hex に書く
upgrade_label_inputs() {
  local dir=$1 out=$2 sig key hex
  sig=$(compgen -G "$dir/ashiato-label-*-build.sig" | head -n 1 || true)
  [ -n "$sig" ] || { echo '更新に使う試験の組み立ての署名ファイルが無い'; return 1; }
  # CI の鍵の成果物には組み立てごとの鍵が並ぶ（test-new・test-old・compat-…）。名前で選ばず、この署名を検証できる鍵を使う
  # （2026-12-22 の実測: 名前順の最初の compat-new の鍵を渡し、インストーラが「署名ファイルの鍵を信じられない」で断った）
  local server collector candidate
  server=$(server_zip "$dir" || true); collector=$(compgen -G "$dir/ashiato-collector-windows-*.zip" | head -n 1 || true)
  key=
  for candidate in "$dir"/*.label-test-key.pub "$dir.label-test-key.pub"; do
    [ -f "$candidate" ] || continue
    if "$root/tools/release/label-key.sh" verify "$sig" "$candidate" "$server" "$collector" >/dev/null 2>&1; then key=$candidate; break; fi
  done
  [ -n "$key" ] || { echo '更新に使う試験の組み立ての署名を検証できる公開鍵が無い'; return 1; }
  hex=$(openssl pkey -pubin -in "$key" -outform DER 2>/dev/null | tail -c 32 | od -An -v -tx1 | tr -d ' \n') || hex=
  [[ "$hex" =~ ^[0-9a-f]{64}$ ]] || { echo '更新に使う試験の組み立ての公開鍵を読めない'; return 1; }
  mkdir -p "$out" && cp -f "$sig" "$out/" && printf '%s\n' "$hex" >"$out/label-test-pubkey.hex"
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
# 更新係のサービスの SID（インストーラの commands::service_sid と同じ式）。icacls は名前を引けないと SID で出す
updater_sid() {
  python3 -c '
import hashlib, struct, sys
d = hashlib.sha1(sys.argv[1].upper().encode("utf-16-le")).digest()
print("S-1-5-80-" + "-".join(str(x) for x in struct.unpack("<5I", d)))
' ashiato-updater
}
# 状態の置き場の ACL に更新係が載っていれば落とす（CH44 の型）。icacls の答えが空なら読めなかったので落とす
# （2026-12-21: `exec … || true` が空で返り、黙って通っていた）。段の名前を出して 1 を返す
# `pc.sh exec` は利用者のセッション（昇格なし）で走り、管理者・SYSTEM・サービスだけに絞った更新の置き場（update）の
# ACL を読めない（2026-12-22 の実測: 戻した版の更新でも通った）。DB の識別子と同じく System で走らせる台本を置く
updater_acl_stage() {
  local state=$1 out share
  share=$(cat "$state/share-dir")
  { printf '\xEF\xBB\xBF'; printf '%s\r\n' 'icacls C:\ProgramData\ashiato /T /C'; } >"$share/pc/ch46-acl.ps1"
  out=$(TSUKAU_STATE=$state "$pc" run System ch46-acl.ps1 2>/dev/null | tr -d '\r') || out=
  # 落ちた・通った理由を追えるよう、ashiato のサービスの登録の有無を別に残す（判定には使わない）
  { printf '\xEF\xBB\xBF'; printf '%s\r\n' 'Get-Service ashiato* | Format-Table -AutoSize Name,Status,StartType | Out-String -Width 200'; } >"$share/pc/ch46-services.ps1"
  TSUKAU_STATE=$state "$pc" run System ch46-services.ps1 >"$state/services.out" 2>&1 || true
  printf '%s\n' "$out" >"$state/icacls.out"
  # 更新の置き場（update）の行が無ければ、そこを読めていない（空の答え・断られた答え）
  if ! grep -Fq 'ashiato\update' <<<"$out" || grep -Eq 'Access is denied|アクセスが拒否' <<<"$out"; then echo '状態の置き場の ACL を読めない'; return 1; fi
  if grep -Fq 'NT SERVICE\ashiato-updater' <<<"$out" || grep -Fq "$(updater_sid)" <<<"$out"; then
    echo '更新係のアカウントが状態の置き場を読めない'; return 1
  fi
}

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
  local name=$1 zips=$2 state rows rc=0 stage= server status reason down_rc=0
  state=$work/$name; mkdir -p "$state"
  export ASHIATO_TSUKAU_PC_ZIPS=$zips TSUKAU_PC_NETWORKING=Disable TSUKAU_STATE=$state
  "$hook" up "$root" "$state" pc >"$state/up.log" 2>&1 & local up_pid=$!
  for _ in $(seq 1 1500); do [ -f "$state/ready" ] && break; kill -0 "$up_pid" 2>/dev/null || break; sleep 1; done
  if [ ! -f "$state/ready" ]; then
    "$hook" down "$root" "$state" pc >/dev/null 2>&1 || true
    kill "$up_pid" 2>/dev/null || true; wait "$up_pid" 2>/dev/null || true
    result "$name: 走らなかった（Sandbox を起こせない）"; return 2
  fi
  if grep -q '^UNAVAILABLE=' "$state/ready"; then
    reason=$(sed -n 's/^UNAVAILABLE=//p' "$state/ready" | head -n 1)
    "$hook" down "$root" "$state" pc >/dev/null 2>&1 || true; wait "$up_pid" 2>/dev/null || true
    # 今の版のサーバを入れる段の失敗は「走らなかった」でなく「落ちた」（spec の「走らなかった」の列挙に無い）。
    # DLL の欠け（CH28 の型）は目録で段の名前を決める（実測 2026-12-21 CH46 10.2: vcruntime140_1.dll を抜いた zip が rc=2 になっていた）
    if [ "$name" = fresh ] && [[ "$reason" == サーバを入れられない* ]]; then
      stage='サーバを入れる'
      manifest_ok_zip "$(server_zip "$zips" || true)" "$state/server.manifest" || stage='DB の初期化'
      result "$name: 落ちた（$stage）"; return 1
    fi
    result "$name: 走らなかった（$reason）"; return 2
  fi
  server=$(server_zip "$zips" || true)
  if ! manifest_ok_zip "$server" "$state/server.manifest"; then rc=1; stage='DB の初期化'; fi
  if [ "$rc" -eq 0 ] && ! grep -q 'server=ok' "$state/install.out"; then rc=1; stage='DB の初期化'; fi
  if [ "$rc" -eq 0 ] && ! grep -q 'collector=running' "$state/collector.out"; then rc=1; stage='収集アプリの起動'; fi
  if [ "$name" = fresh ]; then
    # ready の INFO_NET は env-hook が TSUKAU_PC_NETWORKING から書く（この台本が渡した値の写し）。網が本当に無いことは
    # Sandbox の中で見る（review/code.md R30）
    if [ "$rc" -eq 0 ] && { ! grep -q 'INFO_NET=網を切った' "$state/ready" || ! network_off "$state"; }; then rc=1; stage='網を切った Sandbox'; fi
    if [ "$rc" -eq 0 ]; then rows=$(wait_ids "$state" | sed '/^$/d' | wc -l) || rows=0; [ "$rows" -ge 1 ] || { rc=1; stage='記録が DB に入る'; }; fi
    if [ "$rc" -eq 0 ]; then status=$(original_status "$state"); [[ "$status" =~ ^2[0-9][0-9]$ ]] || { rc=1; stage="原本の受け口（HTTP $status）"; }; fi
    if [ "$rc" -eq 0 ] && ! stage=$(updater_acl_stage "$state"); then rc=1; fi
  else
    if [ ! -s "$state/before.ids" ] || [ ! -s "$state/after.ids" ]; then rc=2; stage='前の版の記録を控えられない'; fi
    [ "$rc" -ne 0 ] || upgrade_observation_ok "$(cat "$state/before.ids")" "$(cat "$state/after.ids")" || { rc=1; stage='更新する前後の記録'; }
  fi
  "$hook" down "$root" "$state" pc >/dev/null 2>&1 || down_rc=$?
  wait "$up_pid" 2>/dev/null || true
  if [ "$rc" -eq 0 ] && [ "$down_rc" -ne 0 ]; then
    rc=2
    stage='Sandbox を畳めない'
  fi
  [ -n "$stage" ] || stage='結果を回収できない'
  [ "$rc" -eq 0 ] && result "$name: 通った" || { [ "$rc" -eq 1 ] && result "$name: 落ちた（$stage）" || result "$name: 走らなかった（$stage）"; }; return "$rc"
}

# Sandbox の中に使える網が無いか（.wsb の <Networking>Disable</Networking> が効いたか）。
# GetIsNetworkAvailable は loopback とトンネルを除いた網の口が 1 つでも上がっていれば True
network_off() {
  local state=$1 share out
  share=$(cat "$state/share-dir")
  { printf '\xEF\xBB\xBF'; printf '%s\r\n' '"net=" + [System.Net.NetworkInformation.NetworkInterface]::GetIsNetworkAvailable()'; } >"$share/pc/ch46-net.ps1"
  out=$(TSUKAU_STATE="$state" "$pc" run System ch46-net.ps1 2>/dev/null | tr -d '\r') || out=
  printf '%s\n' "$out" >"$state/net.out"
  grep -qx 'net=False' <<<"$out"
}

# 入っているサーバの版（`ashiato-server.exe --version`）。読めなければ空（ST57 より前の版は --version を断る）
installed_version() {
  local state=$1 share out
  share=$(cat "$state/share-dir")
  { printf '\xEF\xBB\xBF'; cat <<'PS1'; } >"$share/pc/ch46-version.ps1"
$p = 'C:\Program Files\ashiato\ashiato-server.exe'
if (-not (Test-Path -LiteralPath $p)) { 'version='; exit 0 }
$v = & $p --version 2>$null
"version=$v"
PS1
  out=$(TSUKAU_STATE="$state" "$pc" run System ch46-version.ps1 2>/dev/null | tr -d '\r') || out=
  sed -n 's/^version=\([0-9][0-9A-Za-z.+-]*\)[[:space:]]*$/\1/p' <<<"$out" | tail -n 1
}

# 配る zip の名前の版（ashiato-server-<版>-windows-x86_64.zip）
zip_version() {
  local zip
  zip=$(server_zip "$1" || true)
  [ -n "$zip" ] || return 1
  zip=${zip##*/}; zip=${zip#ashiato-server-}; zip=${zip%-windows-x86_64.zip}
  [[ "$zip" =~ ^[0-9]+\.[0-9]+\.[0-9]+ ]] && printf '%s\n' "$zip"
}

# 更新の後に入った版が今の版に替わったか（review/code.md R28）。前の版を入れ直したまま「通った」にしない
upgrade_version_ok() {
  local before=$1 after=$2 want=$3
  [ "$after" = "$want" ] || { echo "入った版（${after:-読めない}。期待は $want）"; return 1; }
  [ "$before" != "$after" ] || { echo "入った版が更新の前と同じ（$after）"; return 1; }
}

run_upgrade() {
  local current=$1 previous=$2 state before after rc=0 zipdir ids pw stage= status down_rc=0 want before_version after_version
  state=$work/upgrade; mkdir -p "$state"
  export ASHIATO_TSUKAU_PC_ZIPS=$previous TSUKAU_PC_NETWORKING=Disable TSUKAU_STATE=$state
  "$hook" up "$root" "$state" pc >"$state/up.log" 2>&1 & local up_pid=$!
  for _ in $(seq 1 1500); do [ -f "$state/ready" ] && break; kill -0 "$up_pid" 2>/dev/null || break; sleep 1; done
  if [ ! -f "$state/ready" ] || grep -q '^UNAVAILABLE=' "$state/ready"; then
    kill "$up_pid" 2>/dev/null || true; wait "$up_pid" 2>/dev/null || true
    "$hook" down "$root" "$state" pc >/dev/null 2>&1 || true; result 'upgrade: 走らなかった（前の版を入れられない）'; return 2
  fi
  # 前の版を入れる段は、記録が DB に入るまで（入らなければ前の版の問題で、今の版の不具合ではない）
  if ! wait_ids "$state" >/dev/null; then
    "$hook" down "$root" "$state" pc >/dev/null 2>&1 || true; wait "$up_pid" 2>/dev/null || true; result 'upgrade: 走らなかった（前の版の記録が DB に入らない）'; return 2
  fi
  TSUKAU_STATE=$state "$pc" exec 'Get-Process -Name ashiato-collector-windows -ErrorAction SilentlyContinue | ForEach-Object { taskkill.exe /T /F /PID $_.Id }' >/dev/null 2>&1 || true
  wait_rows_settled "$state" || true
  if ! before=$(db_ids "$state"); then
    "$hook" down "$root" "$state" pc >/dev/null 2>&1 || true; wait "$up_pid" 2>/dev/null || true; result 'upgrade: 走らなかった（前の版の記録を控えられない）'; return 2
  fi
  printf '%s\n' "$before" >"$state/before.ids"
  # 更新の前の版（読めなくても続ける。判定は「後の版が今の版で、前と違う」）
  before_version=$(installed_version "$state" || true)
  printf 'before=%s\n' "$before_version" >"$state/version.out"
  want=$(zip_version "$current" || true)
  if [ -z "$want" ]; then rc=2; stage='今の版の番号を読めない'
  elif [ "$before_version" = "$want" ]; then rc=2; stage="前の版と今の版が同じ版（$want）"; fi
  # 起動時に割り当てた前版の zip 置き場（C:\tsukau\zips）は読み取り専用で、中から差し替えられない
  # （2026-12-22 の実測: Access is denied のまま前の版を入れ直して「通った」になっていた）。
  # 今の版の zip は書ける共有の下に置き、入れる台本にその置き場を渡す。
  local share update_zips
  share=$(cat "$state/share-dir")
  update_zips="$share/in/update-zips"
  mkdir -p "$update_zips"
  cp "$current"/ashiato-server-*.zip "$current"/ashiato-collector-windows-*.zip "$update_zips/" || { rc=1; stage='更新する段'; }
  # 署名ファイルと試験の公開鍵（install-server.ps1 がインストーラの横に置き、環境に渡す。review/code.md R1）
  if [ "$rc" -eq 0 ] && ! upgrade_label_inputs "$current" "$update_zips" >"$state/label-inputs.out"; then rc=2; stage=$(cat "$state/label-inputs.out"); fi
  if [ "$rc" -eq 0 ] && ! manifest_ok_zip "$(server_zip "$current" || true)" "$state/current.manifest"; then rc=1; stage='DB の初期化'; fi
  pw=$(openssl rand -hex 24); printf '%s\n%s\n' "$pw" "$pw" >"$(cat "$state/share-dir")/in/pw.txt"
  [ "$rc" -ne 0 ] || TSUKAU_STATE=$state "$pc" run System install-server.ps1 'C:\tsukau\share\in\update-zips' >"$state/upgrade-install.out" 2>&1 || { rc=1; stage='更新する段'; }
  if [ "$rc" -eq 0 ] && { ! grep -q 'server=ok' "$state/upgrade-install.out" || grep -q '^wrap-error:' "$state/upgrade-install.out"; }; then rc=1; stage='更新する段'; fi
  if [ "$rc" -eq 0 ]; then
    after_version=$(installed_version "$state" || true)
    printf 'after=%s\nwant=%s\n' "$after_version" "$want" >>"$state/version.out"
    stage=$(upgrade_version_ok "$before_version" "$after_version" "$want") || rc=1
  fi
  rm -f "$(cat "$state/share-dir")/in/pw.txt"
  if [ "$rc" -eq 0 ]; then
    # install-server.ps1 はサーバだけを更新するため、今の版の collector zip を
    # Sandbox 内の起動場所へ明示的に入れ替える。
    TSUKAU_STATE=$state "$pc" exec '$z = Get-ChildItem C:\tsukau\share\in\update-zips\ashiato-collector-windows-*.zip | Select-Object -First 1; Remove-Item C:\tsukau\collector -Recurse -Force; New-Item -ItemType Directory -Path C:\tsukau\collector | Out-Null; Expand-Archive -LiteralPath $z.FullName -DestinationPath C:\tsukau\collector -Force' \
      >"$state/upgrade-collector-install.out" 2>&1 || { rc=1; stage='収集アプリの起動'; }
    # pc.sh exec は台本が throw しても rc=0 で戻ることがある（失敗は出力の wrap-error: にだけ出る）
    if grep -q '^wrap-error:' "$state/upgrade-collector-install.out"; then rc=1; stage='収集アプリの起動'; fi
  fi
  if [ "$rc" -eq 0 ]; then
    TSUKAU_STATE=$state "$pc" run ExistingLogin start-collector.ps1 >"$state/upgrade-collector.out" 2>&1 || { rc=1; stage='収集アプリの起動'; }
    if grep -q '^wrap-error:' "$state/upgrade-collector.out"; then rc=1; stage='収集アプリの起動'; fi
  fi
  if [ "$rc" -eq 0 ]; then
    # 同じセッションで前景の変化を作る。窓ができる前の AppActivate は
    # 例外になるため、Notepad のメイン窓を待って Win32 API で前景化し、
    # CH21 の案内どおり SendKeys を使う。
    # Sandbox には notepad.exe が無いことがある（2026-12-20 の実測）。無ければ cmd.exe の窓を使う。
    TSUKAU_STATE=$state "$pc" exec '$exe = if (Get-Command notepad.exe -ErrorAction SilentlyContinue) { "notepad.exe" } else { "cmd.exe" }; $p = Start-Process $exe -PassThru; for ($i = 0; $i -lt 20; $i++) { $p.Refresh(); if ($p.MainWindowHandle -ne 0) { break }; Start-Sleep -Milliseconds 500 }; if ($p.MainWindowHandle -eq 0) { throw "Notepad の窓ができない" }; Add-Type -TypeDefinition "using System; using System.Runtime.InteropServices; public static class Ch46Window { [DllImport(`"user32.dll`")] public static extern bool SetForegroundWindow(IntPtr hWnd); }"; if (-not [Ch46Window]::SetForegroundWindow($p.MainWindowHandle)) { "foreground-not-set" }; Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait("ashiato{ENTER}"); Start-Sleep -Seconds 10' \
      >"$state/upgrade-observation.out" 2>&1 || { rc=1; stage='更新後の収集アプリ'; }
    # 前景にできなかったこと自体では落とさない（成否は下の更新の前後の記録で決める）。窓が作れない等の失敗は落とす
    if grep -q '^wrap-error:' "$state/upgrade-observation.out"; then rc=1; stage='更新後の収集アプリ'; fi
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
    upgrade_observation_ok "$before" "$after" >/dev/null 2>&1 || { rc=1; stage='更新する前後の記録'; }
    if [ "$rc" -eq 0 ]; then status=$(original_status "$state"); [[ "$status" =~ ^2[0-9][0-9]$ ]] || { rc=1; stage="原本の受け口（HTTP $status）"; }; fi
    if [ "$rc" -eq 0 ] && ! stage=$(updater_acl_stage "$state"); then rc=1; fi
  fi
  "$hook" down "$root" "$state" pc >/dev/null 2>&1 || down_rc=$?
  wait "$up_pid" 2>/dev/null || true
  if [ "$rc" -eq 0 ] && [ "$down_rc" -ne 0 ]; then
    rc=2
    stage='Sandbox を畳めない'
  fi
  [ -n "$stage" ] || stage='更新する段'
  [ "$rc" -eq 0 ] && result 'upgrade: 通った' || { [ "$rc" -eq 1 ] && result "upgrade: 落ちた（$stage）" || result "upgrade: 走らなかった（$stage）"; }
  return "$rc"
}

# 作業場所 <work> を消えない置き場 <logs> へ写す。取ってきた配布物の zip（current・current-test・previous の置き場）は写さない
# （落ちるたびに数百 MB が溜まる。review/code.md R23）。ログ・観測・控えた識別子は写す
keep_logs() {
  local from=$1 to=$2
  mkdir -p "$to" && tar -C "$from" --exclude='*.zip' --exclude='./current' --exclude='./current-test' --exclude='./previous' -cf - . 2>/dev/null | tar -C "$to" -xf - 2>/dev/null
}

# 結果の行（fresh: / upgrade:）は画面と控え（$work/results）の両方へ出す（受け皿の段の名前に使う。review/code.md R6）
result() { printf '%s\n' "$1"; [ -z "$work" ] || printf '%s\n' "$1" >>"$work/results"; }

# set -e は `!` を付けた失敗で止まらないので、落ちるはずの確かめはこれで書く。
must_fail() { if "$@" >/dev/null 2>&1; then echo "NG: 落ちるはずが通った: $*" >&2; exit 1; fi; }

self_test() {
  local t m fake_gh fake_hook fake_pc output rc; t=$(mktemp -d "$tmp/ashiato-sandbox-self.XXXXXX"); trap 'rm -rf "$t"' RETURN
  # 自己試験の中で落とした回のログは、本物の状態の置き場でなく一時の置き場へ写す
  export XDG_STATE_HOME="$t/state-home"
  mkdir -p "$t/zips" "$t/server/pgsql/bin" "$t/collector"
  touch "$t/server/pgsql/bin/vcruntime140_1.dll" "$t/collector/collector.exe"
  (cd "$t/server" && zip -q "$t/zips/ashiato-server-test-windows-x86_64.zip" pgsql/bin/vcruntime140_1.dll)
  (cd "$t/collector" && zip -q "$t/zips/ashiato-collector-windows-test.zip" collector.exe)
  fake_hook=$t/hook
  fake_pc=$t/pc
  cat >"$fake_hook" <<'EOF'
#!/usr/bin/env bash
set -Eeuo pipefail
if [ "$1" = up ]; then
  state=$3; mkdir -p "$state/share/pc"; echo "$state/share" >"$state/share-dir"; echo 18700 >"$state/share/pc/server-port.txt"
  printf 'INFO_NET=網を切った\n' >"$state/ready"
  echo server=ok >"$state/install.out"; echo collector=running >"$state/collector.out"
elif [ "$1" = down ]; then
  : >"$3/down-called"
fi
EOF
  cat >"$fake_pc" <<'EOF'
#!/usr/bin/env bash
set -Eeuo pipefail
if [ "$1" = run ] && [ "$3" = ch46-db-ids.ps1 ]; then echo 00000000-0000-4000-8000-000000000001
  if [ -n "${UPGRADED_MARKER:-}" ] && [ -f "$UPGRADED_MARKER" ]; then echo 00000000-0000-4000-8000-000000000002; fi
elif [ "$1" = run ] && [ "$3" = ch46-net.ps1 ]; then echo "net=${FAKE_NET:-False}"
elif [ "$1" = run ] && [ "$3" = ch46-version.ps1 ]; then
  if [ -n "${UPGRADED_MARKER:-}" ] && [ -f "$UPGRADED_MARKER" ]; then echo "version=${FAKE_NEW_VERSION:-0.0.3}"; else echo 'version=0.0.1'; fi
elif [ "$1" = run ] && [ "$3" = install-server.ps1 ]; then
  echo server=ok; [ -z "${UPGRADED_MARKER:-}" ] || : >"$UPGRADED_MARKER"
  [ -z "${FAKE_INSTALL_ERROR:-}" ] || echo "wrap-error: $FAKE_INSTALL_ERROR"
elif [ "$1" = run ] && [ "$3" = ch46-original.ps1 ]; then : >"${ORIGINAL_MARKER:?}"; echo 201
elif [ "$1" = run ] && [ "$3" = ch46-acl.ps1 ]; then echo 'C:\ProgramData\ashiato\update BUILTIN\Administrators:(F)'
elif [ "$1" = exec ]; then echo 'BUILTIN\Administrators:(F)'
fi
EOF
  chmod +x "$fake_hook" "$fake_pc"
  m=$t/manifest; printf '%s\n' ashiato-server.exe pgsql/bin/vcruntime140_1.dll >"$m"
  echo '== Scenario: まっさらな Windows に配る zip を入れると、PC の収集アプリの記録がサーバに届く'; fresh_observation_ok 1 2xx 'BUILTIN\Administrators:(F)'
  original_marker=$t/original-called
  output=; rc=0; ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$fake_pc" "$0" --no-report --path fresh --zips "$t/zips" >"$t/fresh.out" 2>&1 || rc=$?
  [ "$rc" = 0 ]; grep -Fxq 'fresh: 通った' "$t/fresh.out"; [ -f "$original_marker" ]
  # 中に網が残っていれば（Networking の指定が効かない）、網を切った Sandbox として落とす（review/code.md R30）
  rc=0; FAKE_NET=True ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$fake_pc" "$0" --no-report --path fresh --zips "$t/zips" >"$t/net.out" 2>&1 || rc=$?
  [ "$rc" = 1 ] && grep -Fxq 'fresh: 落ちた（網を切った Sandbox）' "$t/net.out" || { echo "NG: 網の残る Sandbox を通した（rc=$rc）: $(cat "$t/net.out")" >&2; exit 1; }
  bad_hook=$t/bad-hook; sed '/echo server=ok/d' "$fake_hook" >"$bad_hook"; chmod +x "$bad_hook"
  output=; rc=0; RUNTIME_TESTS_HOOK="$bad_hook" RUNTIME_TESTS_PC="$fake_pc" ORIGINAL_MARKER="$original_marker" "$0" --no-report --path fresh --zips "$t/zips" >"$t/bad.out" 2>&1 || rc=$?
  [ "$rc" = 1 ]; grep -Fxq 'fresh: 落ちた（DB の初期化）' "$t/bad.out"; [ "$(grep -c '^fresh:' "$t/bad.out")" = 1 ]
  bad_zips=$t/bad-zips; mkdir "$bad_zips"
  (cd "$t/collector" && zip -q "$bad_zips/ashiato-collector-windows-test.zip" collector.exe)
  (cd "$t" && zip -q "$bad_zips/ashiato-server-test-windows-x86_64.zip" manifest)
  output=; rc=0; RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$fake_pc" ORIGINAL_MARKER="$original_marker" "$0" --no-report --path fresh --zips "$bad_zips" >"$t/bad-manifest.out" 2>&1 || rc=$?
  [ "$rc" = 1 ]; grep -Fxq 'fresh: 落ちた（DB の初期化）' "$t/bad-manifest.out"; [ "$(grep -c '^fresh:' "$t/bad-manifest.out")" = 1 ]
  # 本物の DLL の欠けは Sandbox の準備がサーバを入れられずに止まる。それも「落ちた（DB の初期化）」で、走らなかったにしない
  install_fail_hook=$t/install-fail-hook
  cat >"$install_fail_hook" <<'EOF'
#!/usr/bin/env bash
set -Eeuo pipefail
if [ "$1" = up ]; then printf 'UNAVAILABLE=サーバを入れられない（install.out）\n' >"$3/ready"; fi
EOF
  chmod +x "$install_fail_hook"
  output=; rc=0; RUNTIME_TESTS_HOOK="$install_fail_hook" RUNTIME_TESTS_PC="$fake_pc" "$0" --no-report --path fresh --zips "$bad_zips" >"$t/install-fail.out" 2>&1 || rc=$?
  [ "$rc" = 1 ]; grep -Fxq 'fresh: 落ちた（DB の初期化）' "$t/install-fail.out"
  output=; rc=0; RUNTIME_TESTS_HOOK="$install_fail_hook" RUNTIME_TESTS_PC="$fake_pc" "$0" --no-report --path fresh --zips "$t/zips" >"$t/install-fail2.out" 2>&1 || rc=$?
  [ "$rc" = 1 ]; grep -Fxq 'fresh: 落ちた（サーバを入れる）' "$t/install-fail2.out"
  echo '== Scenario: DLL の欠けた zip の目録を与えると、DB の初期化の段の判定が落ちる'; manifest_ok "$m"; sed -i '/vcruntime140_1.dll/d' "$m"; must_fail manifest_ok "$m"; printf '%s\n' vcruntime140_1.dll >>"$m"
  echo '== Scenario: Sandbox を起こせないときは、通ったと別の終了コードで終わり、受け皿に置く'
  cat >"$t/fail-hook" <<'EOF'
#!/usr/bin/env bash
set -Eeuo pipefail
if [ "$1" = down ]; then : >"${FAIL_HOOK_MARKER:?}"; fi
exit 1
EOF
  chmod +x "$t/fail-hook"
  fake_report=$t/fail-report; cat >"$fake_report" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >"${REPORT_MARKER:?}"
EOF
  chmod +x "$fake_report"
  rc=0; output=$(RUNTIME_TESTS_HOOK="$t/fail-hook" RUNTIME_TESTS_PC="$fake_pc" RUNTIME_TESTS_REPORT="$fake_report" FAIL_HOOK_MARKER="$t/down-called" REPORT_MARKER="$t/fail-report-called" "$0" --path fresh --zips "$t/zips" 2>&1) || rc=$?
  [ "$rc" = 2 ]; grep -Fxq 'fresh: 走らなかった（Sandbox を起こせない）' <<<"$output"; [ "$(grep -c '^fresh:' <<<"$output")" = 1 ]
  [ -f "$t/down-called" ]; grep -Fq 'sandbox-install not-run fresh: Sandbox を起こせない ' "$t/fail-report-called"
  # CH44 の型: 状態の置き場の ACL に更新係（名前か SID）が載る・icacls の答えが空なら、fresh も落ちる
  cat >"$t/acl-pc" <<'EOF2'
#!/usr/bin/env bash
if [ "$1" = run ] && [ "$3" = ch46-db-ids.ps1 ]; then echo 00000000-0000-4000-8000-000000000001
  if [ -n "${UPGRADED_MARKER:-}" ] && [ -f "$UPGRADED_MARKER" ]; then echo 00000000-0000-4000-8000-000000000002; fi
elif [ "$1" = run ] && [ "$3" = ch46-net.ps1 ]; then echo "net=${FAKE_NET:-False}"
elif [ "$1" = run ] && [ "$3" = ch46-version.ps1 ]; then
  if [ -n "${UPGRADED_MARKER:-}" ] && [ -f "$UPGRADED_MARKER" ]; then echo "version=${FAKE_NEW_VERSION:-0.0.3}"; else echo 'version=0.0.1'; fi
elif [ "$1" = run ] && [ "$3" = install-server.ps1 ]; then
  echo server=ok; [ -z "${UPGRADED_MARKER:-}" ] || : >"$UPGRADED_MARKER"
  [ -z "${FAKE_INSTALL_ERROR:-}" ] || echo "wrap-error: $FAKE_INSTALL_ERROR"
elif [ "$1" = run ] && [ "$3" = ch46-original.ps1 ]; then : >"${ORIGINAL_MARKER:?}"; echo 201
elif [ "$1" = run ] && [ "$3" = ch46-acl.ps1 ]; then printf '%s' "${FAKE_ACL-}"
fi
EOF2
  chmod +x "$t/acl-pc"
  for acl in 'C:\ProgramData\ashiato\update NT SERVICE\ashiato-updater:(OI)(CI)(RX)' "C:\ProgramData\ashiato\update *$(updater_sid):(OI)(CI)(RX)" '' 'C:\ProgramData\ashiato\update: Access is denied.'; do
    output=; rc=0; FAKE_ACL="$acl" ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$t/acl-pc" "$0" --no-report --path fresh --zips "$t/zips" >"$t/acl.out" 2>&1 || rc=$?
    [ "$rc" = 1 ] || { echo "NG: ACL '$acl' で fresh が落ちない（rc=$rc）" >&2; cat "$t/acl.out" >&2; exit 1; }
    if [[ "$acl" == *updater* || "$acl" == *S-1-5-80-* ]]; then grep -Fxq 'fresh: 落ちた（更新係のアカウントが状態の置き場を読めない）' "$t/acl.out"
    else grep -Fxq 'fresh: 落ちた（状態の置き場の ACL を読めない）' "$t/acl.out"; fi
  done
  echo '== Scenario: 前の版を入れてから今の版に更新しても、更新する前の記録が残り、更新の後の記録も届く'; upgrade_observation_ok $'a\nb' $'a\nb\nc'
  echo '== Scenario: 更新する前の記録の行が 1 つでも欠けると、更新する前の記録が残るの判定が落ちる'; must_fail upgrade_observation_ok $'a\nb' $'a\nc'
  echo '== Scenario: 更新の後に新しい記録の行が入らないと、更新の後の記録が入るの判定が落ちる'; must_fail upgrade_observation_ok $'a\nb' $'a\nb'
  echo '== Scenario: 前の版の配布物を取れないときは、前の版から更新する経路を走らなかったとして、通ったと別の終了コードで終わる'; fake_gh=$t/gh; printf '#!/usr/bin/env bash\nexit 1\n' >"$fake_gh"; chmod +x "$fake_gh"; RUNTIME_TESTS_GH="$fake_gh" must_fail download_commit_zips dead "$t/nope"
  output=; rc=0; output=$(ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$fake_pc" RUNTIME_TESTS_GH="$fake_gh" "$0" --no-report --path both --zips "$t/zips" --commit deadbeef 2>&1) || rc=$?
  [ "$rc" = 2 ]; grep -Fxq 'fresh: 通った' <<<"$output"; grep -Eq '^upgrade: 走らなかった（前の版を取れない）$' <<<"$output"
  printf 'sandbox-install\t#123\n' >"$t/xfail.txt"
  output=; rc=0; output=$(ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_XFAIL_FILE="$t/xfail.txt" RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$fake_pc" "$0" --no-report --path fresh --zips "$t/zips" 2>&1) || rc=$?
  [ "$rc" = 1 ]; grep -Fq '印が残っている: sandbox-install' <<<"$output"
  output=; rc=0; output=$(ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_XFAIL_FILE="$t/xfail.txt" RUNTIME_TESTS_HOOK="$bad_hook" RUNTIME_TESTS_PC="$fake_pc" "$0" --no-report --path fresh --zips "$t/zips" 2>&1) || rc=$?
  [ "$rc" = 0 ]; grep -Fq '既知の失敗 #123: sandbox-install' <<<"$output"
  fake_report=$t/report; cat >"$fake_report" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >"${REPORT_MARKER:?}"
EOF
  chmod +x "$fake_report"
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$t/no-xfail" RUNTIME_TESTS_REPORT="$fake_report" REPORT_MARKER="$t/report-called" "$0" --path fresh --zips "$t/missing-zips" >/dev/null 2>&1 || rc=$?
  [ "$rc" = 2 ]; grep -Fq 'sandbox-install not-run fresh: 配布物が無い ' "$t/report-called"
  mkdir "$t/repo"; git -C "$t/repo" init -q; git -C "$t/repo" config user.email test@example.invalid; git -C "$t/repo" config user.name test
  touch "$t/repo/a"; git -C "$t/repo" add a; git -C "$t/repo" commit -qm old; old=$(git -C "$t/repo" rev-parse HEAD)
  touch "$t/repo/b"; git -C "$t/repo" add b; git -C "$t/repo" commit -qm now; now=$(git -C "$t/repo" rev-parse HEAD)
  printf '#!/usr/bin/env bash\nold=%s\nnow=%s\nif [ "$2" = list ]; then printf "build-0.9.0\\nbuild-0.10.0\\nbuild-9.0.0\\nbuild-1.0.0\\n"; else case "$3" in build-0.9.0|build-0.10.0) printf "%%s\\n" "$old" ;; build-1.0.0) printf "%%s\\n" "$now" ;; *) printf "deadbeef\\n" ;; esac; fi\n' "$old" "$now" >"$fake_gh"; chmod +x "$fake_gh"
  chosen=$(cd / && RUNTIME_TESTS_REPO="$t/repo" RUNTIME_TESTS_GH="$fake_gh" previous_release "$now"); [ "$chosen" = build-0.10.0 ]
  # DB の読み取りが断られた文面を記録の行と数えない（2026-12-20: 利用者の権限の Access is denied を行数で数えていた）
  ids_ok $'0b9e2a4c-1f3d-4c5e-8a7b-6d5c4b3a2f10\n7c1d2e3f-4a5b-4c6d-9e8f-0a1b2c3d4e5f'
  must_fail ids_ok $'Get-Content : Access is denied\nAt C:\\tsukau\\share\\in\\cmd-4.ps1:2 char:10'
  must_fail ids_ok ''
  # CI の zip は ci の workflow の run から取り、更新の経路の試験の組み立て（zip・署名・公開鍵）も落とす（review/code.md R1・R8・R17）
  cat >"$fake_gh" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$*" >>"${GH_LOG:?}"
if [ "$1 $2" = 'run list' ]; then echo 42; exit 0; fi
if [ "$1 $2" = 'run download' ]; then
  dir=.; name=; while [ "$#" -gt 0 ]; do case "$1" in --dir) dir=$2 ;; --name) name=$3 ;; esac; [ "$1" = --name ] && name=$2; shift; done
  mkdir -p "$dir"
  case "$name" in
    package-windows-release) touch "$dir/ashiato-server-0.0.1-windows-x86_64.zip" "$dir/ashiato-collector-windows-0.0.1-x86_64.zip" ;;
    package-windows-test-new) touch "$dir/ashiato-server-0.0.3-windows-x86_64.zip" "$dir/ashiato-collector-windows-0.0.3-x86_64.zip" "$dir/ashiato-label-0.0.3-build.sig" ;;
    package-windows-test-label-keys) touch "$dir/package-windows-test-new.label-test-key.pub" ;;
  esac
fi
EOF
  chmod +x "$fake_gh"
  : >"$t/gh.log"
  GH_LOG="$t/gh.log" RUNTIME_TESTS_GH="$fake_gh" download_commit_zips abc "$t/dl/release" "$t/dl/test"
  grep -Fxq 'run list --commit abc --workflow ci.yml --json databaseId,conclusion --jq .[] | select(.conclusion == "success") | .databaseId' "$t/gh.log"
  grep -Fq 'run download 42 --name package-windows-test-new' "$t/gh.log"
  grep -Fq 'run download 42 --name package-windows-test-label-keys' "$t/gh.log"
  zip_dir_ok "$t/dl/release"; zip_dir_ok "$t/dl/test"
  # 署名ファイルと試験の公開鍵（16 進）を Sandbox に渡す置き場へ並べる。どちらかが無ければ更新の経路は走らない
  # 鍵は名前でなく署名を検証できるものを選ぶ（ほかの組み立ての鍵が名前順で先に並んでも取り違えない）
  local private other
  private=$("$root/tools/release/label-key.sh" test "$t/key")
  other=$("$root/tools/release/label-key.sh" test "$t/key-other")
  mkdir -p "$t/up"
  mkdir -p "$t/signed-server" "$t/signed-collector"
  for f in ashiato-setup.exe ashiato-server.exe ashiato-updater.exe; do printf '%s\n' "$f" >"$t/signed-server/$f"; done
  printf 'collector\n' >"$t/signed-collector/ashiato-collector-windows.exe"
  (cd "$t/signed-server" && zip -q "$t/up/ashiato-server-0.0.3-windows-x86_64.zip" ashiato-setup.exe ashiato-server.exe ashiato-updater.exe)
  (cd "$t/signed-collector" && zip -q "$t/up/ashiato-collector-windows-0.0.3-x86_64.zip" ashiato-collector-windows.exe)
  (cd "$t/up" && "$root/tools/release/label-key.sh" sign "$private" 0.0.3 0123456789abcdef0123456789abcdef01234567 \
    "$t/up/ashiato-server-0.0.3-windows-x86_64.zip" "$t/up/ashiato-collector-windows-0.0.3-x86_64.zip" >/dev/null)
  cp "$t/key-other/label-test-key.pub" "$t/up/package-windows-test-compat-new.label-test-key.pub"
  must_fail upgrade_label_inputs "$t/up" "$t/up-out0"
  cp "$t/key/label-test-key.pub" "$t/up/package-windows-test-new.label-test-key.pub"
  upgrade_label_inputs "$t/up" "$t/up-out" >/dev/null
  [ -f "$t/up-out/ashiato-label-0.0.3-build.sig" ]
  want=$(openssl pkey -pubin -in "$t/key/label-test-key.pub" -outform DER | tail -c 32 | od -An -v -tx1 | tr -d ' \n')
  [ "$(cat "$t/up-out/label-test-pubkey.hex")" = "$want" ] || { echo 'NG: 署名を検証できる鍵を選んでいない' >&2; exit 1; }
  : "$other"
  mv "$t/up/ashiato-label-0.0.3-build.sig" "$t/sig.bak"; must_fail upgrade_label_inputs "$t/up" "$t/up-out2"
  mv "$t/sig.bak" "$t/up/ashiato-label-0.0.3-build.sig"; rm "$t/up/package-windows-test-new.label-test-key.pub"; must_fail upgrade_label_inputs "$t/up" "$t/up-out3"
  # 更新の経路を偽の Sandbox で通す: 入った版が今の版に替わったときだけ通り、前の版のまま・wrap-error: は落ちる（review/code.md R28）
  mkdir -p "$t/upv" "$t/signed-server/pgsql/bin"
  : >"$t/signed-server/pgsql/bin/vcruntime140_1.dll"
  (cd "$t/signed-server" && zip -q "$t/upv/ashiato-server-0.0.3-windows-x86_64.zip" ashiato-setup.exe ashiato-server.exe ashiato-updater.exe pgsql/bin/vcruntime140_1.dll)
  cp "$t/up/ashiato-collector-windows-0.0.3-x86_64.zip" "$t/upv/"
  (cd "$t/upv" && "$root/tools/release/label-key.sh" sign "$private" 0.0.3 0123456789abcdef0123456789abcdef01234567 \
    "$t/upv/ashiato-server-0.0.3-windows-x86_64.zip" "$t/upv/ashiato-collector-windows-0.0.3-x86_64.zip" >/dev/null)
  cp "$t/key/label-test-key.pub" "$t/upv/package-windows-test-new.label-test-key.pub"
  [ "$(zip_version "$t/upv")" = 0.0.3 ]
  upgrade_version_ok 0.0.1 0.0.3 0.0.3
  [ "$(upgrade_version_ok 0.0.1 0.0.1 0.0.3)" = '入った版（0.0.1。期待は 0.0.3）' ]
  must_fail upgrade_version_ok '' '' 0.0.3
  must_fail upgrade_version_ok 0.0.3 0.0.3 0.0.3
  echo '== 場面: 更新の後に入った版が今の版なら、更新の経路は通る'
  rc=0; UPGRADED_MARKER="$t/upgraded-ok" ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$fake_pc" \
    "$0" --no-report --path upgrade --zips "$t/zips" --upgrade-zips "$t/upv" --prev-zips "$t/zips" --commit deadbeef >"$t/upgrade-ok.out" 2>&1 || rc=$?
  [ "$rc" = 0 ] && grep -Fxq 'upgrade: 通った' "$t/upgrade-ok.out" || { echo "NG: 更新の経路が通らない（rc=$rc）: $(cat "$t/upgrade-ok.out")" >&2; exit 1; }
  echo '== 場面: 更新しても前の版のままなら、更新の経路は落ちる'
  rc=0; FAKE_NEW_VERSION=0.0.1 UPGRADED_MARKER="$t/upgraded-same" ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$fake_pc" \
    "$0" --no-report --path upgrade --zips "$t/zips" --upgrade-zips "$t/upv" --prev-zips "$t/zips" --commit deadbeef >"$t/upgrade-same.out" 2>&1 || rc=$?
  [ "$rc" = 1 ] && grep -Fxq 'upgrade: 落ちた（入った版（0.0.1。期待は 0.0.3））' "$t/upgrade-same.out" || { echo "NG: 前の版のままを通した（rc=$rc）: $(cat "$t/upgrade-same.out")" >&2; exit 1; }
  echo '== 場面: 更新の台本が wrap-error: を返せば、更新の経路は落ちる'
  rc=0; FAKE_INSTALL_ERROR='Access is denied' UPGRADED_MARKER="$t/upgraded-err" ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$fake_pc" \
    "$0" --no-report --path upgrade --zips "$t/zips" --upgrade-zips "$t/upv" --prev-zips "$t/zips" --commit deadbeef >"$t/upgrade-err.out" 2>&1 || rc=$?
  [ "$rc" = 1 ] && grep -Fxq 'upgrade: 落ちた（更新する段）' "$t/upgrade-err.out" || { echo "NG: wrap-error: を通した（rc=$rc）: $(cat "$t/upgrade-err.out")" >&2; exit 1; }
  output=; rc=0; output=$(ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$fake_pc" "$0" --no-report --path both --zips "$t/zips" --prev-zips "$t/zips" --commit deadbeef 2>&1) || rc=$?
  [ "$rc" = 2 ]; grep -Fxq 'upgrade: 走らなかった（更新に使う試験の組み立てが無い）' <<<"$output"
  # 受け皿の段の名前は通らなかった経路の結果の行で、ログは消えない置き場に写したパス（review/code.md R6）
  rc=0; RUNTIME_TESTS_XFAIL_FILE="$t/no-xfail" RUNTIME_TESTS_REPORT="$fake_report" REPORT_MARKER="$t/report-stage" RUNTIME_TESTS_REPORT_CONTEXT='#7 ' \
    XDG_STATE_HOME="$t/state-home" ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_HOOK="$bad_hook" RUNTIME_TESTS_PC="$fake_pc" \
    "$0" --path fresh --zips "$t/zips" >/dev/null 2>&1 || rc=$?
  [ "$rc" = 1 ]
  report_args=$(cat "$t/report-stage")
  [[ "$report_args" == "sandbox-install failed #7 fresh: DB の初期化 $t/state-home/ashiato2/runtime-tests/logs/sandbox-install-"* ]] \
    || { echo "NG: 受け皿への段の名前とログ: $report_args" >&2; exit 1; }
  logs=${report_args##* }
  [ -d "$logs" ] && [ -f "$logs/fresh/up.log" ] || { echo "NG: 消えない置き場にログが無い: $logs" >&2; exit 1; }
  # 写すのはログだけで、取ってきた配布物の zip は写さない（review/code.md R23）
  mkdir -p "$t/kw/current" "$t/kw/current-test" "$t/kw/previous" "$t/kw/upgrade"
  : >"$t/kw/current/ashiato-server-1-windows-x86_64.zip"; : >"$t/kw/current-test/a.label-test-key.pub"; : >"$t/kw/previous/p.zip"
  echo log >"$t/kw/upgrade/up.log"; : >"$t/kw/upgrade/stray.zip"; echo 'upgrade: 落ちた（x）' >"$t/kw/results"
  keep_logs "$t/kw" "$t/kl"
  [ -f "$t/kl/upgrade/up.log" ] && [ -f "$t/kl/results" ] || { echo 'NG: ログを写していない' >&2; exit 1; }
  [ -z "$(find "$t/kl" -name '*.zip' -o -name 'current*' -o -name previous)" ] || { echo "NG: 配布物まで写した: $(find "$t/kl")" >&2; exit 1; }
  # 控えに通らなかった行が無くても（通ったのに xfail の印で rc=1）、受け皿へ渡してから終わる（review/code.md R20）
  printf 'sandbox-install\t#1\n' >"$t/xfail-pass"
  rm -f "$t/report-stage"; rc=0
  RUNTIME_TESTS_XFAIL_FILE="$t/xfail-pass" RUNTIME_TESTS_REPORT="$fake_report" REPORT_MARKER="$t/report-stage" \
    XDG_STATE_HOME="$t/state-home2" ORIGINAL_MARKER="$original_marker" RUNTIME_TESTS_HOOK="$fake_hook" RUNTIME_TESTS_PC="$fake_pc" \
    "$0" --path fresh --zips "$t/zips" >/dev/null 2>&1 || rc=$?
  [ "$rc" = 1 ] || { echo "NG: 通ったのに印が残るときの rc=$rc" >&2; exit 1; }
  grep -q '^sandbox-install failed 結果を回収できない ' "$t/report-stage" || { echo "NG: 受け皿へ渡していない: $(cat "$t/report-stage" 2>/dev/null)" >&2; exit 1; }
  echo 'OK: sandbox-install self-test'
}

[ "$#" -gt 0 ] && [ "$1" = --self-test ] && { [ "$#" = 1 ] || usage; self_test; exit 0; }
path=both; zips=; upgrade_zips=; prev_zips=; commit=; no_report=0
while [ "$#" -gt 0 ]; do
  case "$1" in --path) path=$2; shift 2 ;; --zips) zips=$2; shift 2 ;; --upgrade-zips) upgrade_zips=$2; shift 2 ;; --prev-zips) prev_zips=$2; shift 2 ;; --commit) commit=$2; shift 2 ;; --no-report) no_report=1; shift ;; -*) usage ;; *) [ -z "$commit" ] || usage; commit=$1; shift ;; esac
done
[[ "$path" == fresh || "$path" == upgrade || "$path" == both ]] || usage
work=$(mktemp -d "$tmp/ashiato-sandbox-install.XXXXXX")
overall=0
current_reason=
if [ -z "$zips" ]; then
  [ -n "$commit" ] || commit=$(git -C "$root" rev-parse HEAD)
  zips=$work/current
  [ -n "$upgrade_zips" ] || upgrade_zips=$work/current-test
  download_commit_zips "$commit" "$zips" "$upgrade_zips" || current_reason='今の版の配布物を取れない'
fi
zip_dir_ok "$zips" || [ -n "$current_reason" ] || current_reason='配布物が無い'
if [ -n "$current_reason" ]; then
  [ "$path" = upgrade ] || result "fresh: 走らなかった（$current_reason）"
  [ "$path" = fresh ] || result "upgrade: 走らなかった（$current_reason）"
  overall=2
elif [ "$path" = fresh ] || [ "$path" = both ]; then
  run_sandbox fresh "$zips" || overall=$?
fi
if [ "$path" = upgrade ] || [ "$path" = both ]; then
  if [ "$overall" -eq 2 ] && ! zip_dir_ok "$zips"; then :
  elif [ -z "$commit" ]; then result 'upgrade: 走らなかった（今の版の commit が分からない）'; [ "$overall" -eq 0 ] && overall=2
  else
    if [ -z "$prev_zips" ]; then tag=$(previous_release "$commit" || true); prev_zips=$work/previous; [ -n "$tag" ] && download_release_zips "$tag" "$prev_zips" || true; fi
    if ! zip_dir_ok "$prev_zips"; then result 'upgrade: 走らなかった（前の版を取れない）'; [ "$overall" -eq 0 ] && overall=2
    elif [ -z "$upgrade_zips" ] || ! zip_dir_ok "$upgrade_zips"; then result 'upgrade: 走らなかった（更新に使う試験の組み立てが無い）'; [ "$overall" -eq 0 ] && overall=2
    else run_upgrade "$upgrade_zips" "$prev_zips" || { rc=$?; [ "$overall" -eq 1 ] || overall=$rc; }; fi
  fi
fi
xfail_rc=0
"$xfail" apply sandbox-install "$overall" || xfail_rc=$?
final_rc=$xfail_rc
if [ "$final_rc" -ne 0 ] && [ "$no_report" -eq 0 ]; then
  kind=not-run; [ "$final_rc" -eq 1 ] && kind=failed
  # 段の名前は通らなかった経路の結果の行（review/code.md R6）。確認バッチの準備は PR の番号を前に付けて渡す
  # 控えに通らなかった行が無くても（通ったのに xfail の印が残って rc=1 のとき）grep の rc=1 で台本を止めない（review/code.md R20）
  stage=$({ grep -E '^(fresh|upgrade): (落ちた|走らなかった)（' "$work/results" 2>/dev/null || true; } | sed -E 's/^([a-z]+): (落ちた|走らなかった)（(.*)）$/\1: \3/' | paste -sd '/' - | sed 's|/| / |g')
  [ -n "$stage" ] || stage='結果を回収できない'
  stage="${RUNTIME_TESTS_REPORT_CONTEXT:-}$stage"
  # ログは作業場所ごと、消えない置き場（この PC の状態の置き場）へ写して、そのパスを渡す（作業場所は終わると消える）
  logs="${XDG_STATE_HOME:-$HOME/.local/state}/ashiato2/runtime-tests/logs/sandbox-install-$(date +%Y%m%d-%H%M%S)-$$"
  keep_logs "$work" "$logs" || logs="$work（写せなかった）"
  "$report" sandbox-install "$kind" "$stage" "$logs" || true
fi
exit "$final_rc"
