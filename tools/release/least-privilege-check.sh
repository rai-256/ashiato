#!/usr/bin/env bash
# 設定のフォルダと、本番の様子だけを読む役割の権限を見る部品（issue #620）。install-check.sh・backup-install.sh・
# update-apply-install.sh が読み込む（Windows の Git Bash）。呼ぶ側が die を持つ。
#   . tools/release/least-privilege-check.sh
#   tools/release/least-privilege-check.sh --self-test
# 合言葉は引数にも出力にも出さない。

LP_STATE='C:/ProgramData/ashiato'
LP_PROGRAM='C:/Program Files/ashiato'
LP_PORT=55400
LP_READER="$LP_STATE/status-reader/reader.json"
LP_ADMINISTRATORS=S-1-5-32-544
LP_SYSTEM=S-1-5-18
LP_MODIFY=1245631 LP_FULL=2032127 LP_READ=1179817

lp_python() { if command -v python >/dev/null 2>&1; then python "$@"; else python3 "$@"; fi; }
lp_service_sid() {
  lp_python -c 'import hashlib,struct,sys; d=hashlib.sha1(sys.argv[1].upper().encode("utf-16-le")).digest(); print("S-1-5-80-"+"-".join(str(x) for x in struct.unpack("<5I", d)))' "$1" | tr -d '\r'
}

# 権限の形: 1 行目は受け継ぎ（protected / inherits）、続けて「種別 SID 権限の数 継ぎ方」を並べ替えて 1 行ずつ。読めなければ rc≠0
lp_acl_shape() {
  LP_PATH="$1" powershell.exe -NoProfile -NonInteractive -Command '
    $ErrorActionPreference = "Stop"
    $acl = Get-Acl -LiteralPath $env:LP_PATH
    if ($acl.AreAccessRulesProtected) { "protected" } else { "inherits" }
    $acl.GetAccessRules($true, $true, [System.Security.Principal.SecurityIdentifier]) | ForEach-Object {
      "{0} {1} {2} {3}" -f $_.AccessControlType, $_.IdentityReference.Value, [int]$_.FileSystemRights, [int]$_.InheritanceFlags
    }' | tr -d '\r' | { IFS= read -r first && printf '%s\n' "$first" && LC_ALL=C sort; }
}
# 期待の形を組む。$1 = 受け継ぎ、$2 = 継ぎ方（フォルダ 3・ファイル 0）、残り = SID=権限の数
lp_expected() {
  local first="$1" flags="$2" entry; shift 2
  printf '%s\n' "$first"
  for entry in "$@"; do printf 'Allow %s %s %s\n' "${entry%%=*}" "${entry#*=}" "$flags"; done | LC_ALL=C sort
}
lp_assert_shape() { # 見た形 期待 何の
  [[ "$1" == "$2" ]] || die "$3 の権限が違う"$'\n'"見た形:"$'\n'"$1"$'\n'"期待:"$'\n'"$2"
}

# 設定のフォルダと server.json を開けるのは、サーバのサービス・管理者・SYSTEM だけ
lp_assert_settings_closed() {
  local when="$1" entries
  entries=("$(lp_service_sid ashiato-server)=$LP_MODIFY" "$LP_ADMINISTRATORS=$LP_FULL" "$LP_SYSTEM=$LP_FULL")
  lp_assert_shape "$(lp_acl_shape "$LP_STATE/settings")" "$(lp_expected protected 3 "${entries[@]}")" "$when: 設定のフォルダ"
  lp_assert_shape "$(lp_acl_shape "$LP_STATE/settings/server.json")" "$(lp_expected inherits 0 "${entries[@]}")" "$when: 設定のファイル"
  lp_assert_trusted_owner "$LP_STATE/settings" "$when"
  lp_assert_trusted_owner "$LP_STATE/settings/server.json" "$when"
}

# 記録・原本・写し・組が入るフォルダは、中の既存のファイルまで、書くサービス・管理者・SYSTEM だけが開ける（issue #627）。
# 全部のファイルとフォルダの、項目の並びと持ち主を見る。$1 = いつの後か、残り = 別の場所の「サービス=フォルダ」。
# LP_STOPPED_OWNER があれば、更新の途中で止まった直後として、移行の前の退避に限りその持ち主も受ける（項目は同じく見る）
LP_CONTENT=(ashiato-db=db ashiato-server=backups ashiato-server=media ashiato-server=archive-copies ashiato-server=offsite)
lp_content_offenders() { # サービスの SID フォルダ
  LP_SID="$1" LP_PATH="$2" LP_STOPPED_OWNER="${LP_STOPPED_OWNER:-}" powershell.exe -NoProfile -NonInteractive -Command '
    $ErrorActionPreference = "Stop"
    $sid = $env:LP_SID; $count = 0
    $trusted = @("S-1-5-32-544", "S-1-5-18", $sid)
    function Wanted($flags) { @("(A;$flags;0x1301bf;;;$sid)", "(A;$flags;FA;;;BA)", "(A;$flags;FA;;;SY)") | Sort-Object }
    $root = Get-Item -LiteralPath $env:LP_PATH -Force
    foreach ($item in @($root) + @(Get-ChildItem -LiteralPath $env:LP_PATH -Recurse -Force)) {
      # 動いている DB とサーバが消したファイルは飛ばす
      try { $acl = $item.GetAccessControl("Access, Owner") } catch { if (Test-Path -LiteralPath $item.FullName) { throw }; continue }
      $count++
      $isRoot = $item.FullName -eq $root.FullName
      $flags = if ($isRoot) { "OICI" } elseif ($item.PSIsContainer) { "OICIID" } else { "ID" }
      $sddl = $acl.GetSecurityDescriptorSddlForm("Access")
      $entries = [regex]::Matches($sddl, "\([^)]*\)") | ForEach-Object { $_.Value } | Sort-Object
      $owner = $acl.GetOwner([System.Security.Principal.SecurityIdentifier]).Value
      $stopped = $owner -eq $env:LP_STOPPED_OWNER -and $item.FullName -like ($root.FullName + "\pre-migrate\*")
      if ($acl.AreAccessRulesProtected -ne $isRoot -or ($entries -join "") -ne ((Wanted $flags) -join "") -or ($trusted -notcontains $owner -and -not $stopped)) {
        "{0} {1} {2}" -f $item.FullName, $owner, $sddl
      }
    }
    "seen $count"' | tr -d '\r'
}
lp_assert_content_offenders() { # 出力 何の
  local seen
  seen="$(sed -n 's/^seen \([0-9][0-9]*\)$/\1/p' <<<"$1")"
  [[ -n "$seen" && "$seen" -ge 1 ]] || die "$2 の権限を見られない"$'\n'"$1"
  [[ "$(grep -c . <<<"$1")" == 1 ]] || die "$2 に、決めた形でない物がある"$'\n'"$(awk 'NR<=20' <<<"$1")"
}
lp_assert_content_closed() {
  local when="$1" pair path out; shift
  for pair in "${LP_CONTENT[@]}" "$@"; do
    path="${pair#*=}"
    [[ "$path" == ?:* ]] || path="$LP_STATE/$path"
    [[ -d "$path" ]] || die "$when: フォルダが無い: $path"
    out="$(lp_content_offenders "$(lp_service_sid "${pair%%=*}")" "$path")" || die "$when: 権限を読めない: $path"$'\n'"$out"
    lp_assert_content_offenders "$out" "$when: $path"
  done
}
lp_assert_closed() { # いつの後か 別の場所の「サービス=フォルダ」…
  lp_assert_settings_closed "$1"
  lp_assert_content_closed "$@"
}

# 更新の途中で止まった直後。走らせ直すまで、取ったばかりの退避は走らせた管理者の持ち物のまま残る（2026-12-28 本人が認めた隙）
lp_assert_closed_when_stopped() { local LP_STOPPED_OWNER; LP_STOPPED_OWNER="$(lp_current_sid)"; lp_assert_closed "$@"; }

# 前の版の形にする: 中身のフォルダは本人（走らせている利用者）が読め、原本の 1 つは本人の持ち物で、受け継ぎも切れている。
# 先に管理者の項目がある間に、中の持ち主と項目をそろえる
lp_make_old_content() {
  local owner directory service sample="$LP_STATE/media/2024/01/lp-old.jpg" out
  owner="$(lp_current_sid)"
  mkdir -p "${sample%/*}"
  printf 'old original' >"$sample"
  for directory in db backups media archive-copies offsite; do
    service=ashiato-server; [[ "$directory" != db ]] || service=ashiato-db
    directory="${LP_STATE//\//\\}\\$directory"
    MSYS2_ARG_CONV_EXCL='*' icacls.exe "$directory" /inheritance:r /grant:r "*$(lp_service_sid "$service"):(OI)(CI)M" \
      "*$owner:(OI)(CI)RX" /L >/dev/null || die "前の版の形にできない: $directory"
    MSYS2_ARG_CONV_EXCL='*' icacls.exe "$directory" /remove:g "*$LP_ADMINISTRATORS" "*$LP_SYSTEM" /L >/dev/null ||
      die "前の版の形にできない（管理者の項目）: $directory"
  done
  MSYS2_ARG_CONV_EXCL='*' takeown.exe /F "${sample//\//\\}" >/dev/null || die '前の版の原本を本人の持ち物にできない'
  MSYS2_ARG_CONV_EXCL='*' icacls.exe "${sample//\//\\}" /inheritance:r /grant:r "*$owner:F" /L >/dev/null ||
    die '前の版の原本の権限を作れない'
  out="$(lp_content_offenders "$(lp_service_sid ashiato-server)" "$LP_STATE/media")"
  grep -Fq 'lp-old.jpg' <<<"$out" || die '前の版の形にならない（確かめの前提が無い）'
}
# 別のドライブの置き場を、前の版が作った形（受け継がず、サービスの書きと本人の読みだけ）にする。中も受け継ぎで替わる
lp_make_old_place() {
  local path="${1//\//\\}" owner
  owner="$(lp_current_sid)"
  MSYS2_ARG_CONV_EXCL='*' icacls.exe "$path" /inheritance:r /grant:r "*$(lp_service_sid ashiato-server):(OI)(CI)M" \
    "*$owner:(OI)(CI)RX" /L >/dev/null || die "前の版の置き場の形にできない: $1"
  MSYS2_ARG_CONV_EXCL='*' icacls.exe "$path" /remove:g "*$LP_ADMINISTRATORS" "*$LP_SYSTEM" /L >/dev/null ||
    die "前の版の置き場の形にできない（管理者の項目）: $1"
}
lp_make_old_state() { lp_make_old_settings; lp_make_old_content; }

# 前の版で、サーバが設定を書き直した後（画面で合言葉を変えた後など）の形にする: フォルダは根（本人が読める）を受け継ぎ、
# server.json の持ち主はサーバのサービスで、管理者の項目が無い。持ち主を先に替える（根の形では管理者に替える権限が無い）
lp_make_old_settings() {
  local settings="${LP_STATE//\//\\}\\settings" shape
  MSYS2_ARG_CONV_EXCL='*' icacls.exe "$settings\\server.json" /setowner "*$(lp_service_sid ashiato-server)" /L >/dev/null ||
    die '設定のファイルの持ち主をサーバのサービスにできない'
  MSYS2_ARG_CONV_EXCL='*' icacls.exe "$settings" /reset /L >/dev/null || die '設定のフォルダを前の版の形にできない'
  shape="$(lp_acl_shape "$LP_STATE/settings/server.json")" || die '前の版の形にした設定のファイルの権限を読めない'
  grep -Eq "^Allow S-1-5-21-[0-9-]+ $LP_READ " <<<"$shape" && ! grep -Fq " $LP_ADMINISTRATORS " <<<"$shape" ||
    die "前の版の設定のファイルの形にならない"$'\n'"$shape"
}

lp_status_password() {
  lp_python -c 'import json,sys,urllib.parse; print(urllib.parse.unquote(urllib.parse.urlsplit(json.load(open(sys.argv[1],encoding="utf-8"))["DATABASE_STATUS_URL"]).password))' "$LP_READER" | tr -d '\r'
}
# 観測で伏せる値（呼ぶ側の ng_secret_values が足す）。ファイルが無ければ何も出さない
lp_secret_values() { [[ ! -e "$LP_READER" ]] || lp_status_password; }

# 読むだけの役割で 1 文を流す。エラーは SQLSTATE だけにする（言い回しに依らない）
lp_sql() {
  PGPASSWORD="$(lp_status_password)" PGPASSFILE=NUL PGOPTIONS="${2:-}" \
    "$LP_PROGRAM/pgsql/bin/psql.exe" -X -A -t -q -w -v ON_ERROR_STOP=1 -v VERBOSITY=sqlstate \
    -h 127.0.0.1 -p "$LP_PORT" -U ashiato_status -d "${3:-ashiato}" -c "$1" 2>&1 | tr -d '\r'
}
lp_assert_refused() { # 出力 rc 文
  [[ "$2" != 0 ]] || die "読むだけの役割で通った: $3"
  grep -Eq 'ERROR:[[:space:]]+42501$' <<<"$1" || die "読むだけの役割が、権限でない理由で断られた: $3"$'\n'"$1"
}
LP_VIEWS=(source_arrival heartbeat outage archive archive_pending archive_scan version_history db_size)
# どれも、読むだけの取引を自分で外した上で断られること
LP_REFUSED=(
  'SELECT count(*) FROM core.event'
  'SELECT count(*) FROM core.source'
  'SELECT count(*) FROM migration_ledger.applied'
  'SELECT count(*) FROM pg_authid'
  "UPDATE status.version_history SET outcome = 'x'"
  'DELETE FROM status.archive_scan'
  'CREATE TABLE public.lp_probe (a int)'
  'CREATE SCHEMA lp_probe'
  'CREATE TEMPORARY TABLE lp_probe (a int)'
  'SELECT lo_create(0)'
  'SELECT lo_creat(-1)'
  "SELECT lo_from_bytea(0, 'x')"
  "SELECT pg_read_file('postgresql.conf')"
  'CREATE ROLE lp_probe'
  'CREATE DATABASE lp_probe'
  'SET ROLE ashiato_app'
  'SET ROLE ashiato_owner'
)

# 読むだけの役割: 接続のファイルは本人の読みと管理者だけ・集計は全部読める・記録と書き込みは DB が断る。
# $1 = いつの後か、$2 = 本人の SID、残り = 合言葉が出ていないことを見る出力のファイル
lp_assert_status_role() {
  local when="$1" owner="$2" entries view sql out rc file password db sid; local -a logs=(); shift 2
  entries=("$owner=$LP_READ" "$LP_ADMINISTRATORS=$LP_FULL" "$LP_SYSTEM=$LP_FULL")
  lp_assert_shape "$(lp_acl_shape "$LP_STATE/status-reader")" "$(lp_expected protected 3 "${entries[@]}")" "$when: 様子を読む接続のフォルダ"
  lp_assert_shape "$(lp_acl_shape "$LP_READER")" "$(lp_expected inherits 0 "${entries[@]}")" "$when: 様子を読む接続のファイル"
  lp_assert_trusted_owner "$LP_STATE/status-reader" "$when"
  lp_assert_trusted_owner "$LP_READER" "$when"
  for view in "${LP_VIEWS[@]}"; do
    out="$(lp_sql "SELECT count(*) FROM status.$view")" || die "$when: 集計 $view を読めない: $out"
    [[ "$out" =~ ^[0-9]+$ ]] || die "$when: 集計 $view の答えが数でない: $out"
  done
  [[ "$(lp_sql 'SHOW default_transaction_read_only')" == on ]] || die "$when: 役割の既定が読むだけの取引でない"
  for sql in "${LP_REFUSED[@]}"; do
    rc=0
    out="$(lp_sql "$sql" '-c default_transaction_read_only=off')" || rc=$?
    lp_assert_refused "$out" "$rc" "$sql"
  done
  for db in postgres template1; do
    rc=0
    out="$(lp_sql 'SELECT 1' '' "$db")" || rc=$?
    [[ "$rc" != 0 ]] && grep -Fq 'permission denied for database' <<<"$out" || die "$when: 読むだけの役割が DB $db に入れた（rc=$rc）: $out"
  done
  password="$(lp_status_password)"
  [[ "${#password}" -ge 32 ]] || die "$when: 様子を読む役割の合言葉が短い（${#password} 文字）"
  # ログは本人とサービスだけが読める。走らせている利用者が本人でない回は、出力だけを見る
  sid="$(lp_current_sid)"
  [[ "$sid" =~ ^S-1-5-21(-[0-9]+){4}$ ]] || die "$when: 走らせている利用者の SID を読めない: $sid"
  if [[ "$sid" == "$owner" ]]; then
    logs=("$LP_STATE"/logs/server/*.log "$LP_STATE"/logs/db/*.log)
  else
    echo "記録: $when: 走らせている利用者が本人でないので、ログの中は見ない"
  fi
  for file in "$@" "${logs[@]}"; do lp_assert_absent "$password" "$file" "$when"; done
}
# ファイルに合言葉が無い。読めない・無いのを「合言葉が無い」と読まない
lp_assert_absent() { # 合言葉 ファイル いつ
  local rc=0
  grep -Fq -- "$1" "$2" 2>/dev/null || rc=$?
  [[ "$rc" != 0 ]] || die "$3: 様子を読む役割の合言葉がある: $2"
  [[ "$rc" == 1 ]] || die "$3: 合言葉が無いことを見るファイルを読めない: $2"
}
lp_current_sid() {
  powershell.exe -NoProfile -NonInteractive -Command '[System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value' | tr -d '\r'
}
# 持ち主は、権限の項目が無くても権限を書き換えられる。本人が持ち主でないこと
lp_assert_trusted_owner() { # 場所 いつ
  local owner sid
  owner="$(LP_PATH="$1" powershell.exe -NoProfile -NonInteractive -Command '(Get-Acl -LiteralPath $env:LP_PATH).GetOwner([System.Security.Principal.SecurityIdentifier]).Value' | tr -d '\r')"
  for sid in "$LP_ADMINISTRATORS" "$LP_SYSTEM" "$(lp_service_sid ashiato-server)"; do [[ "$owner" != "$sid" ]] || return 0; done
  die "$2: 持ち主が管理者・SYSTEM・サーバのサービスでない: $1（$owner）"
}

lp_self_test() {
  local good bad out
  die() { echo "NG: $*" >&2; exit 1; }
  good="$(lp_expected protected 3 S-1-5-18=2032127 S-1-5-32-544=2032127)"
  ( lp_assert_shape "$good" "$good" x ) || die '正しい形で落ちた'
  for bad in "$good"$'\nAllow S-1-5-21-7 1179817 3' "${good/protected/inherits}" '' "${good/2032127/1179817}"; do
    ! ( lp_assert_shape "$bad" "$good" x ) >/dev/null 2>&1 || die "違う形で落ちない: $bad"
  done
  ( lp_assert_content_offenders 'seen 3' x ) || die '全部合っている答えで落ちた'
  for bad in '' 'seen 0' $'C:\\x S-1-5-21-7 D:\nseen 3' 'C:\x S-1-5-21-7 D:'; do
    ! ( lp_assert_content_offenders "$bad" x ) >/dev/null 2>&1 || die "合わない物があるのに落ちない: $bad"
  done
  ( lp_assert_refused 'ERROR:  42501' 1 x ) || die '権限で断られた答えで落ちた'
  ! ( lp_assert_refused '1' 0 x ) 2>/dev/null || die '通った文で落ちない'
  ! ( lp_assert_refused 'ERROR:  42P01' 1 x ) 2>/dev/null || die '権限でない理由で落ちない'
  ! ( lp_assert_refused 'psql: error: connection refused' 2 x ) 2>/dev/null || die 'つながらないのを、断られたと読んだ'
  out="$(mktemp)"; printf 'x secret-1 y\n' >"$out"
  ! ( lp_assert_absent secret-1 "$out" x ) 2>/dev/null || die '合言葉のあるファイルで落ちない'
  ( lp_assert_absent secret-2 "$out" x ) || die '合言葉の無いファイルで落ちた'
  rm -f "$out"
  ! ( lp_assert_absent secret-1 "$out" x ) 2>/dev/null || die '無いファイルを、合言葉が無いと読んだ'
  [[ "$(lp_service_sid ashiato-server)" =~ ^S-1-5-80(-[0-9]+){5}$ ]] || die 'サービスの SID の形が違う'
  out="$(LP_READER="$(mktemp -u)"; lp_secret_values)" && [[ -z "$out" ]] || die '無いファイルで何か出した'
  echo 'OK: least-privilege-check self-test'
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  set -euo pipefail
  [[ "${1:-}" == --self-test && $# == 1 ]] || { echo "使い方: $0 --self-test（ほかの台本から読み込む部品）" >&2; exit 2; }
  lp_self_test
fi
