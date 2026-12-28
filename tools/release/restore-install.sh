#!/usr/bin/env bash
# Windows の本物で、手で戻す手順（docs/backup-restore.md）を最初から最後まで通す（issue #627。CI の job install-windows-restore）。
# 打つ命令は、手順書の中の powershell と bash の枠から取り出す（書いてある物と確かめる物を分けない）。替えるのは
# 組の名前と、WSL の場所（/mnt/c/）だけ。
#
#   tools/release/restore-install.sh <試験の zip>
#   tools/release/restore-install.sh --self-test   手順書からの取り出しと、台本の形だけを見る（Linux）
#   tools/release/restore-install.sh --list        Scenario の名前
#
# 道具（インストール・サービス・記録を送る・権限を読む）は backup-install.sh と least-privilege-check.sh のものを使う。
# 終わりに PC を何も入っていない形へ戻す。
set -Eeuo pipefail

. "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/backup-install.sh"
. "$root/tools/release/check-ng-observations.sh"
usage() { echo "使い方: $0 <試験の zip> | --self-test | --list" >&2; exit 2; }

restore_scenario_names=(
  '手で戻す手順で戻すと、記録と原本と書庫の写しが組を取った時点に戻る'
  '戻した後も、状態の置き場の権限は戻す前の形で、原本と書庫の写しは管理者とサーバだけが開ける'
  '戻した後のサーバは、記録と原本を受け取り、次の組を完全で取る'
  '戻した DB の合言葉が今の設定と違っても、手順の repair で起きる'
  '前の復元の残りがあると、サービスを止める前に手順が止まる'
  '入れ替えた後にやめると、戻す前の記録と原本と書庫の写しに帰る'
  '中身のフォルダを管理者とサービスだけに閉じた形でも、手で戻す手順が通り、閉じたままになる'
)
restore_doc="$root/docs/backup-restore.md"
photo_fixture="$root/collector-android/app/src/test/resources/media/camera-gps.jpg"
DB_SERVICE=ashiato-db
MEDIA="$STATE/media"
COPIES="$STATE/archive-copies"

# Windows の Python に渡す場所（MSYS の道の書き換えを切ってあるので、自分で替える）
native_path() { if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else printf '%s' "$1"; fi; }
# 手順書の「## <番号>. 」の節から、言葉 $2 の枠を全部（$3 があればその番目だけ）出す
doc_block() { # 節の番号 言葉 [何番目]
  PY -c 'import re, sys
text = open(sys.argv[1], encoding="utf-8").read()
found = [s for s in re.split(r"(?m)^## (?=\d+\. )", text) if s.startswith(sys.argv[2] + ". ")]
assert len(found) == 1, "節が 1 つでない"
fence = chr(96) * 3
blocks = re.findall("(?ms)^" + fence + sys.argv[3] + r"\n(.*?)^" + fence + "$", found[0])
assert blocks, "枠が無い"
if len(sys.argv) > 4:
    blocks = [blocks[int(sys.argv[4]) - 1]]
sys.stdout.buffer.write("".join(blocks).encode("utf-8"))' "$(native_path "$restore_doc")" "$@"
}
# 手順 2 の最初の枠（場所と組）の組の名前を、本物の名前に替える
doc_variables() { # 組の名前…
  doc_block 2 powershell 1 | PY -c 'import re, sys
text, count = re.subn(r"(?m)^\$chain = .*$", lambda _: "$chain = " + ", ".join(chr(34) + name + chr(34) for name in sys.argv[1:]), sys.stdin.buffer.read().decode("utf-8"))
assert count == 1, "組の名前の行が 1 つでない"
sys.stdout.buffer.write(text.encode("utf-8"))' "$@"
}
# 手で打つ人は、エラーが出たら止まる。同じになるよう、外の命令の行の後に終了コードの確かめを足す（BOM 付きで書く）
stop_on_errors() {
  PY -c 'import re, sys
out = ["$ErrorActionPreference = \"Stop\""]
for line in sys.stdin.buffer.read().decode("utf-8").splitlines():
    out.append(line)
    if re.match(r"\s*(icacls|&) ", line):
        out.append("if ($LASTEXITCODE -ne 0) { throw \"rc=$LASTEXITCODE\" }")
sys.stdout.buffer.write(("\r\n".join(out) + "\r\n").encode("utf-8-sig"))'
}
# 手順書の命令が、この言葉を出して止まることを見る
must_stop_doc_powershell() { # 何の 出力のファイル 言葉
  stop_on_errors <"$WORK/doc.txt" >"$WORK/doc.ps1"
  ! powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$(win "$WORK/doc.ps1")" >"$2" 2>&1 </dev/null || die "手順書の$1が止まらない"
  grep -Fq "$3" "$2" || die_seen "手順書の$1が別の理由で止まった" "$(cat "$2")"
}
run_doc_powershell() { # 何の 出力のファイル。打つ命令は $WORK/doc.txt（取り出しが途中で落ちたら、ここまで来ない）
  stop_on_errors <"$WORK/doc.txt" >"$WORK/doc.ps1"
  powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$(win "$WORK/doc.ps1")" >"$2" 2>&1 </dev/null ||
    { ng_report "手順書の$1が失敗" '' 2 "$2"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
}

# ---------------------------------------------------------------------------
# 中身を作る・控える
# ---------------------------------------------------------------------------
upload_photo() { # 1 枚の写真の記録と原本
  local file="$WORK/photo.jpg" sha json="$WORK/photo.json" code token
  { cat "$photo_fixture"; PY -c 'import secrets; print(secrets.token_hex(16))'; } >"$file"
  sha="$(sha256sum <"$file" | awk '{print $1}')"
  token="$(json_get "$SETTINGS" API_TOKEN)"
  PY -c 'import json, sys, uuid
sha = sys.argv[1]
raw = {"kind": "media", "sha256": sha, "media_id": 7, "volume": "external_primary", "display_name": sha[:12] + ".jpg",
       "relative_path": "DCIM/Camera/", "time_basis": "taken", "tz_basis": "exif"}
print(json.dumps([{"id": str(uuid.uuid4()), "user_id": "00000000-0000-0000-0000-000000000000", "logical_source": "c01-photo",
  "external_id": sha, "device_id": "restore-install", "origin": "collected", "event_time": "2026-09-08T02:00:00Z",
  "tz_offset_min": 540, "tz_id": "Asia/Tokyo", "schema_version": 1, "raw": json.dumps(raw), "payload": raw}]))' "$sha" >"$json"
  code="$(curl -s -o "$WORK/photo.response" -w '%{http_code}' -H "Authorization: Bearer $token" \
    -H 'Content-Type: application/json' --data-binary "@$(cygpath -m "$json")" "$URL/ingest" || true)"
  [[ "$code" == 200 ]] && grep -Eq '"accepted"[[:space:]]*:[[:space:]]*true' "$WORK/photo.response" || die "写真の記録が受理されない（HTTP $code）"
  code="$(curl -s -o "$WORK/photo.response" -w '%{http_code}' -X PUT -H "Authorization: Bearer $token" \
    -H 'Content-Type: application/octet-stream' --data-binary "@$(cygpath -m "$file")" \
    "$URL/media/originals/$sha?user_id=00000000-0000-0000-0000-000000000000" || true)"
  [[ "$code" == 201 ]] || die "原本が受け取られない（HTTP $code）"
}
file_count() { if [[ -d "$1" ]]; then find "$1" -type f | wc -l | tr -d ' '; else echo 0; fi; }
# 形の分からない書庫を取り込み待ちに置き、写しが 1 つ増えるまで待つ
add_archive_copy() { # 書庫の名前
  local before deadline inbox
  before="$(file_count "$COPIES")"
  inbox="$(json_get "$SETTINGS" ASHIATO_INBOX_DIR)"
  PY -c 'import json, sys, zipfile
name = sys.argv[2]
with zipfile.ZipFile(sys.argv[1], "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("Takeout/YouTube " + name + "/watch-history.json", json.dumps([{"time": "2026-09-11T03:00:00Z",
      "title": "restore " + name, "titleUrl": "https://www.youtube.com/watch?v=" + name, "products": ["YouTube"]}]))' \
    "$WORK/takeout-$1.zip" "$1"
  cp "$WORK/takeout-$1.zip" "$inbox/takeout-$1.zip"
  deadline=$((SECONDS + 300))
  until [[ "$(file_count "$COPIES")" -gt "$before" ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] || die '書庫の写しが 5 分で増えない'
    sleep 2
  done
}
# 場所と中身の一覧。読めないファイルがあれば rc≠0
tree_listing() {
  [[ -d "$1" ]] || die "フォルダが無い: $1"
  (cd "$1" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum)
}
# 戻す前後で比べる中身
snapshot() { # 書き出す先の頭
  records_fingerprint >"$1.records"
  app_sql 'SELECT count(*) FROM core.archive_pending_shape' >"$1.pending"
  tree_listing "$MEDIA" >"$1.media"
  tree_listing "$COPIES" >"$1.copies"
}
assert_snapshot() { # 取った時点 今 いつ
  local part
  for part in records pending media copies; do
    [[ -s "$1.$part" ]] || die "$3: 比べる元の $part が空"
    cmp -s "$1.$part" "$2.$part" || die_seen "$3: $part が組を取った時点と違う" "$(diff "$1.$part" "$2.$part" | awk 'NR<=20')"
  done
  echo "記録: $3: 記録 $(awk '{print $1}' "$2.records") 件・原本 $(wc -l <"$2.media" | tr -d ' ') 件・書庫の写し $(wc -l <"$2.copies" | tr -d ' ') 件が、比べる元と一致"
}

# 画面の「今すぐ」で組を取り、組の名前を SET に置く。$1 = 期待する種類（full|incr|any）
SET=''
take_now() {
  local before code deadline
  web_login
  # 予定の回が取っている最中なら断られるので、空くまで待つ
  deadline=$((SECONDS + 300))
  while :; do
    before="$(set_manifests "$SETS")"
    code="$(web_post /backup/take-now '{}' "$WORK/take.json")"
    [[ "$code" != 202 ]] || break
    [[ "$code" == 409 && "$SECONDS" -lt "$deadline" ]] || die "今すぐ取るが受理されない（HTTP $code・$(web_error "$WORK/take.json")）"
    sleep 2
  done
  wait_for_a_set "$SETS" "$before"
  SET="$(basename "${TAKEN%/manifest.json}")"
  [[ "$1" == any || "$SET" == *"-$1" ]] || die "取れた組の種類が $1 でない: $SET"
  deadline=$((SECONDS + 300))
  until [[ "$(trial_status local.now_pending)" == False ]]; do
    [[ "$SECONDS" -lt "$deadline" ]] || die '今すぐの回が 5 分で終わらない'
    sleep 1
  done
}
# 「今すぐ」の組が、日曜でも増分になるようにする。予定の回の完全が 1 つ要り、完全の曜日は今日から遠い日にする。
# 始まりの時刻は今の時刻に合わせ、試験の間に次の予定が来ないようにする
prepare_incrementals() {
  local hour weekday code
  take_a_set "$SETS" "$(set_manifests "$SETS")" "$ROOMY_DRIVE"
  roomy_server
  read -r hour weekday < <(PY -c 'import datetime
now = datetime.datetime.now(datetime.timezone(datetime.timedelta(hours=9)))
print(now.hour, ("mon", "tue", "wed", "thu", "fri", "sat", "sun")[(now.weekday() - 3) % 7])')
  weekday="${weekday%$'\r'}"
  web_login
  code="$(web_put /backup/settings/local "{\"hour\":$hour,\"frequency\":\"daily\",\"full_weekday\":\"$weekday\",\"password\":\"$SCREEN_PASSWORD\"}" "$WORK/schedule.json")"
  [[ "$code" == 200 ]] || die "予定を保存できない（HTTP $code・$(web_error "$WORK/schedule.json")）"
}
# サーバのサービスに、C: の空きだけを差し込む（runner の C: は余白に足りないことがある。backup-install.sh と同じ理由）
roomy_server() {
  reg.exe add "$SERVICE_ENVIRONMENT_KEY" /v Environment /t REG_MULTI_SZ /d "ASHIATO_SERVER_TEST_BACKUP_SPACE=$ROOMY_DRIVE" /f >/dev/null ||
    die 'サーバのサービスの環境に差し込みを置けない'
  stop_service ashiato-server
  start_service ashiato-server
  wait_healthz
}

# ---------------------------------------------------------------------------
# 権限の形
# ---------------------------------------------------------------------------
closed_shape() { # サービス 受け継ぎ 継ぎ方
  lp_expected "$2" "$3" "$(lp_service_sid "$1")=$LP_MODIFY" "$LP_ADMINISTRATORS=$LP_FULL" "$LP_SYSTEM=$LP_FULL"
}
assert_closed() { # フォルダ サービス いつ
  local sample
  lp_assert_shape "$(lp_acl_shape "$1")" "$(closed_shape "$2" protected 3)" "$3: $1"
  lp_assert_trusted_owner "$1" "$3"
  sample="$(find "$1" -type f | awk 'NR<=1')"
  [[ -n "$sample" ]] || die "$3: 中にファイルが無い: $1"
  lp_assert_shape "$(lp_acl_shape "$sample")" "$(closed_shape "$2" inherits 0)" "$3: $1 の中のファイル"
}
# 管理者と SYSTEM の項目を足した形（手順 3 が DB の置き場に残す）。形は標準入力
with_admins() {
  { cat; printf 'Allow %s %s 3\n' "$LP_ADMINISTRATORS" "$LP_FULL" "$LP_SYSTEM" "$LP_FULL"; } | {
    IFS= read -r first
    printf '%s\n' "$first"
    LC_ALL=C sort -u
  }
}
# 中身のフォルダを、サービスと管理者だけの形にする（中の持ち主も管理者にする）。サービスは止まっていること
close_data_directories() {
  local directory service path owner
  owner="$(lp_current_sid)"
  while read -r directory service; do
    path="$(win "$STATE/$directory")"
    takeown.exe /F "$path" /A /R /D Y >/dev/null || die "持ち主を管理者にできない: $directory"
    icacls.exe "$path" /inheritance:r /grant:r "*$(lp_service_sid "$service"):(OI)(CI)M" \
      "*$LP_ADMINISTRATORS:(OI)(CI)F" "*$LP_SYSTEM:(OI)(CI)F" /L >/dev/null || die "閉じた形にできない: $directory"
    icacls.exe "$path" /remove:g "*$owner" /L >/dev/null || die "本人の項目を外せない: $directory"
    icacls.exe "$path\\*" /reset /T /L /Q >/dev/null || die "中を受け継ぐ形にできない: $directory"
  done <<<$'db ashiato-db\nmedia ashiato-server\narchive-copies ashiato-server\nbackups ashiato-server'
}

# ---------------------------------------------------------------------------
# 手順書のとおりに戻す
# ---------------------------------------------------------------------------
CHAIN=()
# 組が依る並び（完全から）を目録で辿り、CHAIN に置く
chain_from_manifest() { # 組の名前
  local name="$1" parent
  CHAIN=("$name")
  while parent="$(json_get "$SETS/$name/manifest.json" depends_on)"; [[ -n "$parent" && "$parent" != None ]]; do
    CHAIN=("$parent" "${CHAIN[@]}")
    name="$parent"
  done
}
fill_and_take() { # 回の名前。組を 2 つ取り、CHAIN と $WORK/<回>.taken を作る
  send_record
  send_record
  upload_photo
  add_archive_copy "$1-a"
  take_now any
  send_record
  upload_photo
  add_archive_copy "$1-b"
  take_now incr
  chain_from_manifest "$SET"
  (( ${#CHAIN[@]} >= 2 )) || die "$1: 増分の組が、依る組を持たない"
  snapshot "$WORK/$1.taken"
  # 組の後に受け取った物は、戻すと無くなる
  send_record
  upload_photo
  snapshot "$WORK/$1.later"
  ! cmp -s "$WORK/$1.taken.records" "$WORK/$1.later.records" || die '組の後の記録が増えていない'
  ! cmp -s "$WORK/$1.taken.media" "$WORK/$1.later.media" || die '組の後の原本が増えていない'
}
follow_steps_to_swap() { # 回の名前。手順 1〜5
  local chain script
  chain="$(PYTHON=python bash "$root/tools/backup-restore-files.sh" --chain "$SETS/${CHAIN[-1]}" | tr -d '\r')" || die '依る組を出せない'
  assert_equal "$chain" "$(printf '%s\n' "${CHAIN[@]}")" '手順 1 で出る組の並び'
  { doc_variables "${CHAIN[@]}"; doc_block 2 powershell 2; doc_block 2 powershell 3; doc_block 2 powershell 4; doc_block 3 powershell; doc_block 4 powershell; } >"$WORK/doc.txt"
  run_doc_powershell '手順 2〜4' "$WORK/$1-step4.out"
  grep -Fq 'backup successfully verified' "$WORK/$1-step4.out" || die_seen '組み直した DB の確かめの文が無い' "$(tail -n 20 "$WORK/$1-step4.out")"
  script="$(doc_block 5 bash | tr -d '\r' | sed "s#/mnt/c/#C:/#g; s#20261103T170000Z-incr#${CHAIN[-1]}#")"
  assert_contains "$script" "${CHAIN[-1]}" '手順 5 の台本'
  (cd "$root" && PYTHON=python bash -euc "$script") >"$WORK/$1-step5.out" 2>&1 </dev/null ||
    { ng_report '手順書の手順 5 の台本が失敗' '' 2 "$WORK/$1-step5.out"; exit 1; } # ng-observations: 直前の ng_report が理由と出力を出す
  { doc_variables "${CHAIN[@]}"; doc_block 5 powershell; } >"$WORK/doc.txt"
  run_doc_powershell '手順 5' "$WORK/$1-step5b.out"
  tr -d '\r' <"$WORK/$1-step5b.out" | grep -Fx True >/dev/null || die '戻した印が見えない'
}
follow_step_start() { # 回の名前。手順 6
  { doc_variables "${CHAIN[@]}"; doc_block 6 powershell; } >"$WORK/doc.txt"
  run_doc_powershell '手順 6' "$WORK/$1-step6.out"
}
assert_restored() { # 回の名前
  local path
  wait_healthz
  wait_database
  snapshot "$WORK/$1.restored"
  assert_snapshot "$WORK/$1.taken" "$WORK/$1.restored" "$1"
  for path in "$MEDIA" "$COPIES" "$STATE/db/17"; do
    [[ ! -e "$path.restored" ]] || die "$1: 組み直しの途中のフォルダが残った: $path.restored"
    [[ -d "$path.before-restore" ]] || die "$1: 戻す前の物が残っていない: $path.before-restore"
  done
}
# 戻す前の物を消す（次の回が同じ名前を使う）
drop_before_restore() {
  local path
  for path in "$MEDIA" "$COPIES" "$STATE/db/17"; do remove_restricted "$path.before-restore"; done
}
assert_service_works() { # 回の名前
  send_record
  upload_photo
  [[ -e "$STATE/backups/restored" ]] || die "$1: 次の組を取る前に、戻した印が無い"
  take_now full
  [[ ! -e "$STATE/backups/restored" ]] || die "$1: 次の組を取った後も、戻した印が残っている"
}

check_restore_by_hand() {
  local out="$WORK/restore.out" root_before db_before backups_before
  clean_machine
  unpack "$1" new
  must_setup '手で戻す試験の初めてのインストール' "$out" install
  wait_healthz
  assert_equal "$(app_sql "UPDATE core.source SET fetch_interval_sec = 1 WHERE logical_source = 's01-archive-inbox' RETURNING 1")" 1 '見回りの間隔を短くした行'
  send_records
  prepare_incrementals
  root_before="$(lp_acl_shape "$STATE")"

  # 1 回目: 今の権限の形から
  fill_and_take first
  db_before="$(lp_acl_shape "$STATE/db")"
  backups_before="$(lp_acl_shape "$STATE/backups")"
  follow_steps_to_swap first
  follow_step_start first
  assert_restored first
  echo '== Scenario: 手で戻す手順で戻すと、記録と原本と書庫の写しが組を取った時点に戻る'

  lp_assert_shape "$(lp_acl_shape "$STATE")" "$root_before" '戻した後: 状態の置き場'
  lp_assert_shape "$(lp_acl_shape "$STATE/backups")" "$backups_before" '戻した後: バックアップの置き場'
  lp_assert_shape "$(lp_acl_shape "$STATE/db")" "$(with_admins <<<"$db_before")" '戻した後: DB の置き場'
  lp_assert_trusted_owner "$STATE/db/17" '戻した後'
  lp_assert_trusted_owner "$STATE/db/17/PG_VERSION" '戻した後'
  assert_closed "$MEDIA" ashiato-server '戻した後'
  assert_closed "$COPIES" ashiato-server '戻した後'
  lp_assert_settings_closed '戻した後'
  echo '== Scenario: 戻した後も、状態の置き場の権限は戻す前の形で、原本と書庫の写しは管理者とサーバだけが開ける'

  assert_service_works first
  { doc_variables "${CHAIN[@]}"; doc_block 8 powershell; } >"$WORK/doc.txt"
  run_doc_powershell '手順 8' "$WORK/first-step8.out"
  wait_healthz
  lp_assert_status_role '戻して走らせ直した後' "$(lp_current_sid)" "$WORK/first-step8.out"
  echo '== Scenario: 戻した後のサーバは、記録と原本を受け取り、次の組を完全で取る'
  drop_before_restore

  # 2 回目: 組を取った後に合言葉が替わっていて、戻した DB にサーバが繋げない
  fill_and_take second
  with_settings_write mv "$SETTINGS" "$WORK/server.json.away"
  must_setup '合言葉を替える repair' "$out" repair
  wait_healthz
  follow_steps_to_swap second
  follow_step_start second
  # 前提: DB は起きていて、今の設定の合言葉だけが断られる
  local deadline=$((SECONDS + 120))
  until "$PROGRAM/pgsql/bin/pg_isready.exe" -q -h 127.0.0.1 -p "$DB_PORT"; do
    [[ "$SECONDS" -lt "$deadline" ]] || die '戻した DB が 120 秒で待ち受けない'
    sleep 1
  done
  ! app_sql 'SELECT 1' >"$WORK/second-auth.out" 2>&1 || die '戻した DB に、今の設定の合言葉で繋げた（repair の試験の前提が無い）'
  grep -Fq 'password authentication failed' "$WORK/second-auth.out" || grep -Fq 'パスワード認証に失敗' "$WORK/second-auth.out" ||
    die_seen '繋げない理由が合言葉でない' "$(cat "$WORK/second-auth.out")"
  # repair は画面の合言葉を対話で聞くので、手順 7 の名前の変更だけを取り出して打ち、repair は台本の口で走らせる
  assert_contains "$(doc_block 7 powershell 1)" 'ashiato-setup.exe" repair' '手順 7'
  { doc_variables "${CHAIN[@]}"; doc_block 7 powershell 1 | grep '^Rename-Item'; } >"$WORK/doc.txt"
  run_doc_powershell '手順 7' "$WORK/second-step7.out"
  must_setup '戻した後の repair' "$out" repair
  assert_restored second
  lp_assert_settings_closed '戻して repair した後'
  assert_service_works second
  echo '== Scenario: 戻した DB の合言葉が今の設定と違っても、手順の repair で起きる'
  drop_before_restore

  # 3 回目: 中身のフォルダを閉じた形から
  stop_service ashiato-server
  stop_service "$DB_SERVICE"
  close_data_directories
  start_service "$DB_SERVICE"
  start_service ashiato-server
  wait_healthz
  fill_and_take third
  follow_steps_to_swap third
  follow_step_start third
  assert_restored third
  { doc_variables "${CHAIN[@]}"; doc_block 2 powershell 3; } >"$WORK/doc.txt"
  must_stop_doc_powershell '残りの確かめ' "$WORK/third-leftover.out" 'before-restore'
  assert_equal "$(app_sql 'SELECT 1')" 1 '残りで止まった後も動いている DB'
  echo '== Scenario: 前の復元の残りがあると、サービスを止める前に手順が止まる'
  # 組が取れて印が消えた後に帰る（帰った先でも、次の組は完全でなければならない）
  take_now full
  [[ ! -e "$STATE/backups/restored" ]] || die '組を取った後も、戻した印が残っている'
  { doc_variables "${CHAIN[@]}"; doc_block 9 powershell; } >"$WORK/doc.txt"
  run_doc_powershell '手順 9' "$WORK/third-step9.out"
  [[ -e "$STATE/backups/restored" ]] || die 'やめて帰る手順が、戻した印を置かない'
  follow_step_start third
  wait_healthz
  wait_database
  snapshot "$WORK/third.back"
  assert_snapshot "$WORK/third.later" "$WORK/third.back" 'やめて帰った後'
  lp_assert_shape "$(lp_acl_shape "$STATE")" "$root_before" 'やめて帰った後: 状態の置き場'
  take_now full
  [[ ! -e "$STATE/backups/restored" ]] || die 'やめて帰って組を取った後も、印が残っている'
  echo '== Scenario: 入れ替えた後にやめると、戻す前の記録と原本と書庫の写しに帰る'
  local path
  for path in "$MEDIA" "$COPIES" "$STATE/db/17"; do remove_restricted "$path.restored"; done
  follow_steps_to_swap third
  follow_step_start third
  assert_restored third
  assert_closed "$STATE/db" "$DB_SERVICE" '閉じた形で戻した後'
  assert_closed "$STATE/backups" ashiato-server '閉じた形で戻した後'
  assert_closed "$MEDIA" ashiato-server '閉じた形で戻した後'
  assert_closed "$COPIES" ashiato-server '閉じた形で戻した後'
  lp_assert_trusted_owner "$STATE/db/17/PG_VERSION" '閉じた形で戻した後'
  lp_assert_shape "$(lp_acl_shape "$STATE/db/17/PG_VERSION")" "$(closed_shape "$DB_SERVICE" inherits 0)" '閉じた形で戻した後: DB の中のファイル'
  lp_assert_shape "$(lp_acl_shape "$STATE")" "$root_before" '閉じた形で戻した後: 状態の置き場'
  assert_service_works third
  echo '== Scenario: 中身のフォルダを管理者とサービスだけに閉じた形でも、手で戻す手順が通り、閉じたままになる'
}

restore_self_test() {
  WORK="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-restore-install-self.XXXXXX")"
  trap 'rm -rf "$WORK"' EXIT
  expect_fail() { ! ("$@") >/dev/null 2>&1 || die "壊れた入力で通った: $1"; }
  local section text marked

  # 手順書のどの節からも取り出せて、組の名前が替わる
  for section in 2 3 4 5 6 7 8 9; do [[ -n "$(doc_block "$section" powershell)" ]] || die "手順 $section の命令を取り出せない"; done
  expect_fail doc_block 99 powershell
  expect_fail doc_block 2 bash
  text="$(doc_variables A-full B-incr)"
  assert_contains "$text" '$chain = "A-full", "B-incr"' '組の名前を替えた枠'
  ! grep -Fq 20261101T170000Z <<<"$text" || die '見本の組の名前が残っている'
  assert_contains "$(doc_block 5 bash)" '/mnt/c/ProgramData/ashiato/backups/sets/20261103T170000Z-incr' '手順 5 の台本'
  # 外の命令の後にだけ、終了コードの確かめが入る。命令は 1 行に収める（続きの行があると、確かめが途中に入る）
  text="$(printf 'icacls a\nRename-Item a b\n  icacls c\n& "x" y\n' | stop_on_errors | tr -d '\r')"
  assert_equal "$(grep -c 'LASTEXITCODE -ne 0' <<<"$text")" 3 '終了コードの確かめの数'
  for section in 2 3 4 5 6 8 9; do
    ! doc_block "$section" powershell | grep "$(printf '\140')"'[[:space:]]*$' >&2 || die "手順 $section の命令が続きの行を持つ"
  done

  assert_equal "$(with_admins <<<$'protected\nAllow S-1-5-80-1 1245631 3')" \
    "$(lp_expected protected 3 S-1-5-80-1=1245631 "$LP_ADMINISTRATORS=$LP_FULL" "$LP_SYSTEM=$LP_FULL")" '管理者を足した形'

  # 中身の比べ
  mkdir -p "$WORK/tree/a"
  echo x >"$WORK/tree/a/b c"
  tree_listing "$WORK/tree" >"$WORK/one.media"
  cp "$WORK/one.media" "$WORK/one.copies"
  echo '3 abc' >"$WORK/one.records"
  echo 1 >"$WORK/one.pending"
  for section in records pending media copies; do cp "$WORK/one.$section" "$WORK/two.$section"; done
  assert_snapshot "$WORK/one" "$WORK/two" 自己試験 >/dev/null
  echo '4 abc' >"$WORK/two.records"
  expect_fail assert_snapshot "$WORK/one" "$WORK/two" 自己試験
  : >"$WORK/one.records"
  : >"$WORK/two.records"
  expect_fail assert_snapshot "$WORK/one" "$WORK/two" 自己試験
  expect_fail tree_listing "$WORK/none"

  # 依る組の並び
  SETS="$WORK/sets"
  mkdir -p "$SETS/a-full" "$SETS/b-incr"
  echo '{"depends_on": null}' >"$SETS/a-full/manifest.json"
  echo '{"depends_on": "a-full"}' >"$SETS/b-incr/manifest.json"
  chain_from_manifest b-incr
  assert_equal "${CHAIN[*]}" 'a-full b-incr' '依る組の並び'

  marked="$(sed -n "s/^  echo '== Scenario: \(.*\)'\$/\1/p" "${BASH_SOURCE[0]}")"
  [[ "$(sort <<<"$marked")" == "$(printf '%s\n' "${restore_scenario_names[@]}" | sort)" ]] || die_seen '--list と印が一致しない' "$marked"
  "$root/tools/release/check-ng-observations.sh" "${BASH_SOURCE[0]}" || die '観測の検査に失敗'
  echo 'OK: restore-install の自己試験'
}

run_restore_check() {
  [[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]] || die '実地の確かめは Windows（Git Bash）でだけ走る'
  export MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' PYTHONUTF8=1 PYTHONIOENCODING=utf-8
  [[ -f "$1" && "$1" == *package-windows-test* ]] || die "試験の zip が無い: $1"
  WORK="$(mktemp -d "${TMPDIR:-/tmp}/ashiato-restore-install.XXXXXX")"
  trap windows_cleanup EXIT
  WORK="$(cygpath -m -l "$WORK")"
  ng_inputs
  powershell.exe -NoProfile -NonInteractive -Command 'Set-Culture ja-JP' || die '地域の設定を ja-JP にできない'
  check_restore_by_hand "$1"
  clean_machine
  echo 'OK: 手で戻す手順の実地の確かめ'
}

[[ "${BASH_SOURCE[0]}" == "$0" ]] || return 0
case "${1:-}" in
  --list) printf '%s\n' "${restore_scenario_names[@]}" ;;
  --self-test) restore_self_test ;;
  '' | --*) usage ;;
  *) run_restore_check "$1" ;;
esac
