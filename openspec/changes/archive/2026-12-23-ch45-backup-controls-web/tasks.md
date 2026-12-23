# CH45 実装タスク — 拠点内・拠点外のバックアップを画面から操作する

読む順: `deep.md`（**本人の答え Q1〜Q8**。推奨と違うのは Q1 の形と Q8）→ このファイル → `specs/data-durability/spec.md` → `specs/distribution/spec.md` → `design.md` → `premises.md`（`premise-checks/` の台本と結果）→ `CLAUDE.md`。

**前提**: requires の ST31（`st31-offsite-encrypted-copy`）は archive 前。下流の入口が ST31 の gate を通った SHA を取り込む（`python3 scripts/story_deps.py included CH45 ST31` rc=0 を確かめてから始める）。この change は ST30・ST31・CH39・ST59 の実装の上に積み、それらの Scenario の試験を書き換えない。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `.env` の接続先が前提（`docs/testing.md`）。
件数つきの検証は、試験を走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。
拠点外の試験は ST31 の使い捨ての rest-server（`tools/st31-offsite-env.sh up` が `$TMPDIR/st31-offsite.env` に書く環境）に送る。
**Windows の権限（置き場を作る・読み返す・ドライブの一覧）は下流の手元では走らない。** 純粋な部分（並べ替えに依らない比べ方・理由の決め方・持ち主の受け方）は Linux の `cargo test`、Windows の呼び出しは `x86_64-pc-windows-gnu` への `cargo clippy`、実物は Windows の CI の job `install-windows`（`tools/release/install-check.sh`。Task 10）で見る。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust・Kotlin・TypeScript はコメント（`// Scenario: …`）、bash は `echo "== Scenario: …"`。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change の Scenario**: `data-durability` の ADDED 105 本と MODIFIED で足した 11 本（「サーバは毎日の増分と毎週の完全のバックアップを自動で取る」の 3 本・「取る時刻を逃したら、起動の後に取り直す」の 5 本・「拠点内の組は状態の置き場の決まった場所に置き、系統で分ける」の 1 本・「サーバは、バックアップが続けて取れていないことを判定する」の 1 本・「サーバの異常の一覧を、…読める」の 1 本）、`distribution` の ADDED 7 本と MODIFIED で足した 2 本、計 **125 本に CH45 が印を置く**。全部このファイルのどこかの Task が名指しする。
  MODIFIED で本文をそのまま写した Scenario（`data-durability` の 6 つの Requirement の ST30・CH39 の分、`distribution` の `backup-dir` の 15 本は ST30）の印は、それぞれの Story・change が持つ。**消さない。** 写した Scenario の文に「既定の予定で」を足したものは、ST30 の試験がそのまま満たす（既定の予定で走る）
- **Scenario の印は、その Scenario の全部を観る試験にだけ置く。** 一部だけを観る試験・Windows の権限を差し込みで真似る Linux の試験は、試験の名前（`ch45_…`）だけにする（review/spec.md R12）
- **本人の決定（下流は変えない）**: Q1 設定画面のバックアップの節は、拠点内と拠点外をタブで切り替え、状態は節の先頭に 2 行、置き場・暗号化・送り先はいつも開き、タブごとの「保存」1 つで確定、切っている間は先頭に「切っています（いつから）」と今すぐを押せない、拠点外が未設定なら鍵を作る命令（置き場はドライブの一覧から選び、権限を付けられないものは理由つきで選べない。フォルダまでは PC の命令） / Q2 切っている間は帯に出し続け、7 日を超えたら OS の通知も出す。拠点外だけを切っても同じ。拠点内を切り拠点外を入れたままなら「拠点内を切っているので、送る新しい写しが無い」と出し、送るためだけに完全を取らない / Q3 画面で送り先の URL とパスワードを打てる。入力欄はブラウザに保存させず、保存した後は画面にも API にも出さない / Q4 間隔は毎日以上だけ（増分 毎日／12 時間／6 時間、完全 毎週）。時計の守りと 50 時間は変えない / Q5 今すぐ取るはボタン 1 つで予定と同じ種類 / Q6 画面で選んだ置き場はサーバが作り、権限を付けて読み返す（premises P1 確かさ 5） / Q7 切っている間も古い写しを消し続ける（最新は残す） / Q8 今すぐ送るは新しく完全を取ってから送る
  問いの前に決めた既定: 守りの弱まる変更（切る・暗号化を切る・置き場や送り先を変える）は画面のパスワードの打ち直し / 変えた設定は次の回から、途中の回は止めない / 予定と入切は `repair` で消えない所 / 残っている写しは出し続ける / 鍵は PC の命令でだけ作る・打ち込む / 今すぐ送るも昼は絞る
  仮: D1（`controls.json`）・D2（予定の並びと完全の時刻）・D3（入れ直しは次の予定から）・D4（入れ直したら未送の最新を送る）・D5（保持だけの回）・D6（今すぐは 1 つだけ待つ）・D9（打ち直しの範囲）・D10（断る理由の順）・D11（残っている写しの外し方）・D12（画面の作り）・D13（置き場の一覧の表示）・D14（7 日で種類を変える）・D15（領域 `offsite`）・D16（文言）・D18（`controls.json` が読めないとき）
- **名前は統一する**: 口 `GET /backup/settings`・`PUT /backup/settings/local`・`PUT /backup/settings/offsite`・`GET /backup/drives`・`POST /backup/take-now`・`POST /backup/offsite/send-now`・元の保管庫の「片付けた」は `DELETE /backup/leftovers/repos/{index}`、ファイル `backups\controls.json`（開発版 `controls-dev.json`）、予定の値 `frequency`（`daily`・`every_12h`・`every_6h`）・`hour`（0〜23）・`full_weekday`（`sun`〜`sat`）、組の目録の欄 `origin`（`scheduled`・`now`・`send_now`）、異常の種類 `backup_off`・`backup_off_long`・`offsite_off`・`offsite_off_long`・`offsite_no_source`（領域 `offsite`）、ログの語 `settings_changed`・`retention_only`、断る語 `invalid_schedule`・`invalid_url`・`place_unusable`（理由 `permissions`・`not_empty`・`owner`・`network`・`not_ready`）・`no_key`・`backup_off`・`offsite_off`・`not_configured`・`busy`・`wrong_password`・`not_changeable`・`not_saved`、画面の部品 `web/src/BackupPanel.tsx`・`web/src/backup.ts`
- **秘密（rest-server のパスワード・暗号化の鍵・画面のパスワード）を、応答・ログ・読み出しの記録・状態の口・試験の期待値の出力に出さない**
- **ST30・ST31・CH39・ST59 を壊さない**: 既定の予定（毎日 2:00・日曜に完全・開発版 2:30）では取る時刻と種類を CH45 の前と同じにする。`st30_`・`st31_`・`ch39_`・`st59_` の試験は書き換えずに緑のまま（Task 11）
- **`unsafe` は書かない**（作業場の `unsafe_code = "forbid"`）。Windows の呼び出しは `windows` crate の安全な包みか、`unsafe` を閉じ込めた既にある crate（`crates/winsvc` の形）に置く
- **試験の差し込み（`ASHIATO_BACKUP_TEST_*`: 時計・ドライブの一覧・権限の読み返し）は試験の組み立てでだけ読み、配る組み立て（`ASHIATO_RELEASE=1`）には入れない**
- **長いコマンドは `scripts/quiet-run`**。試験の名前の接頭辞は `ch45_`。サーバの試験は `crates/server/src/ch45_tests.rs`（`lib.rs` の他の `*_tests` と同じ形。分けるなら `ch45_<区分>_tests.rs`）、インストーラは `crates/installer/src/` の `#[cfg(test)]`、PC の収集アプリは `crates/collector-windows` の `#[cfg(test)]`、携帯は `collector-android/app/src/test` の `Ch45*Test`、画面は `web/src/__tests__/backup-panel.test.tsx` と `web/e2e/ch45-backup-controls.spec.ts`
- 縦串・偽データの節は change ごとの新しいファイル（`tools/smoke.d/` `tools/seed.d/`）に置き、共有の台本の本体に書き足さない

## Task 1: 予定の値と `controls.json`、予定の並びの判定

- [x] 1.1 `crates/server/src/backup/controls.rs`（D1・D18）: `controls.json` の読み書き（書きかけを残さない名前の替え・無ければ既定・読めなければ誤り）、予定の値の検査（`invalid_schedule`）、入切と切った時刻・入れ直した時刻・残っている写しの一覧の型。`plan.rs`（D2）: `due_at`・`kind_for` を予定の値から作る予定の時刻の並びに作り直し、`decide` の「今日」を「最後に過ぎた予定の時刻」に、失敗の回数を予定の時刻ごとに、今すぐの組（目録の `origin`）を数えない形にし、拠点内を切っている間は取らず、入れ直した時刻より前の予定を取り直さない。開発版は 30 分ずらす。
  試験（印）: 「拠点内の予定の頻度と時刻と完全の曜日を、本人が画面で選べる」の `始まりの時刻を 4:00 に変えると、次の組は 4:00 に取る`・`完全の曜日を水曜に変えると、水曜に完全を取り、日曜は増分を取る`・`開発版の予定は 30 分ずれる` /「サーバは毎日の増分と毎週の完全のバックアップを自動で取る」で足した 3 本 /「取る時刻を逃したら、起動の後に取り直す」で足した 5 本 /「拠点内の組は状態の置き場の決まった場所に置き、系統で分ける」で足した `12 時間ごとの予定で外付けが戻ると、次の予定の時刻より前に選んだ置き場へ 1 回だけ取る`（ここでは `GET /backup/settings`・状態の欄・異常の種類で観る Scenario に印を置かない。それは Task 5・7。review/spec.md R4）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch45_plan_ && test "$(cargo test -p ashiato-server ch45_plan_ -- --list 2>/dev/null | grep -c ": test$")" -ge 12'` rc=0（`-- --list` で 12 本以上）
  絞った検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server --lib ch45_plan_'` rc=0
- [x] 1.2 既定の予定で ST30 の振る舞いが変わらないことを確かめる（作り直しの直後に見る）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ && test "$(cargo test -p ashiato-server st30_ -- --list 2>/dev/null | grep -c ": test$")" -ge 250'` rc=0（`-- --list` で 250 本以上）

## Task 2: 拠点内の切っている間の保持だけの回と、時計の守り

- [x] 2.1 `run.rs`（D5）: 拠点内を切っている間、始まりの時刻の予定で `retention()` だけを走らせる保持だけの回。状態の記録の「最後に取りにいった回」に数え、「最初に取りにいった回」「最後に取れた組の後で最初に失敗した回」に数えない。結果（時刻・消した組の数・消さなかった理由）を状態に残し、ログに `retention_only` の行。`controls.json` が読めなければ走らせない（D18）。
  試験（印）: 「切っている間も、1 日 1 回、決めた期間より古い写しを消す」の拠点内の 5 本（`拠点内を切っている間も、30 日より古い鎖は消える`・`拠点内を 60 日切っていても、最新の鎖は消えない`・`切っている間の保持だけの回が毎日続いても、時計が先へ進んだとはみなさない`・`切っている間に時計が 40 日進んだ保持だけの回は、古い組を消さない`・`保持だけの回は、取れていないの数え始めにならない`）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch45_retain_ && test "$(cargo test -p ashiato-server ch45_retain_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` rc=0（`-- --list` で 5 本以上）

## Task 3: 拠点外の入切・切っている間に保持だけで繋ぐ回・入れ直したときの送り

- [x] 3.1 ST31 の送る仕事（`crates/server/src/offsite/`）に、拠点外の入切（D3）を読む所を足す: 切っている間は送らない（区切りの途中は確定させて止める）、入れ直したら未送の最新の完全を送る（D4）、拠点内だけを切っている間は送るために完全を取らない。切っている間（拠点内か拠点外）の 1 日 1 回の保持だけで繋ぐ回（D5。送る先の確かめ → 12 か月より古いスナップショットと送りをやめた区切りを外す → `prune`。最後に送れたものは残す・`clock_behind`・繋がらなければ次の日）。
  試験（印）: 「本人は拠点内と拠点外のバックアップを、それぞれ画面から入れ切りできる」の `拠点外を切ると、毎週の完全が取れても送らない`・`送っている途中に拠点外を切っても、今の区切りは止めず、次の区切りを送らない`・`拠点内だけを切ると、拠点外へ送るためだけに完全を取らない`・`拠点外を入れ直すと、まだ送っていない最新の完全を送る` /「切っている間も、1 日 1 回、決めた期間より古い写しを消す」の拠点外の 5 本 / `止まった送りの続きも、切っている間は送らない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test -p ashiato-server ch45_offsite_ ; rc=$?; tools/st31-offsite-env.sh down; [ $rc -eq 0 ] && test "$(cargo test -p ashiato-server ch45_offsite_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0（`-- --list` で 10 本以上）

## Task 4: 今すぐ取る・今すぐ送る

- [x] 4.1 `POST /backup/take-now`・`POST /backup/offsite/send-now`（D6）: 1 つの枠で待たせる（409 `busy`）、取る種類（予定と同じ・今すぐ送るは完全）、予定の回と同じ規則とロック、目録の `origin`、今すぐの失敗を予定の時刻ごとの回数と「最初の失敗」に数えない、今すぐ送るは確かめが通った組だけを ST31 の送る仕事へ渡す（昼の絞りも同じ）、断る（`backup_off`・`offsite_off`・`not_configured`・401・403・415）。`docs/openapi.json` を作り直す。
  試験（印）: 「拠点内の「今すぐ取る」は、その時の予定と同じ種類の組を 1 つ取る」の 6 本 /「拠点外の「今すぐ送る」は、新しく完全を取り、確かめが通ったらそれを送る」の 6 本 /「本人は拠点内と拠点外のバックアップを、それぞれ画面から入れ切りできる」の `拠点内を切っている間は、今すぐ取るも今すぐ送るも断る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test -p ashiato-server ch45_now_ ; rc=$?; tools/st31-offsite-env.sh down; [ $rc -eq 0 ] && test "$(cargo test -p ashiato-server ch45_now_ -- --list 2>/dev/null | grep -c ": test$")" -ge 13'` rc=0（`-- --list` で 13 本以上） / `./tools/check-openapi.sh` rc=0

## Task 5: 設定の口と、守りの弱まる変更のパスワードの打ち直し

- [x] 5.1 `GET /backup/settings`・`PUT /backup/settings/local`・`PUT /backup/settings/offsite`（D8・D9・D10）: `replace_setting` を鍵の集まりに広げ、`server.json` と `controls.json` を全部か何もで書く、ST59 の照合の部品（遅れ・回数の制限・失敗の数えの共有）、断る理由の順、開発の形の 409、見直しごとの設定の読み直し（サーバを起こし直さない）、パスワードと鍵を応答・ログ・読み出しの記録に出さない、`settings_changed` のログ。`docs/openapi.json` を作り直す。
  試験（印）: 「画面からバックアップの設定を読み、タブごとにまとめて変える口があり、…」の 12 本 /「拠点内の予定の頻度と時刻と完全の曜日を、本人が画面で選べる」の `毎日より少ない頻度と、選択肢の外の値は受けない`・`取っている途中に予定を変えても、その組は止まらない` /「バックアップの状態の口に、…を足す」の `設定を変えるとログに項目の名前だけが残る` /「拠点内の予定の頻度と時刻と完全の曜日を、…」の `予定を選んでいなければ、毎日 2:00・日曜に完全の予定を使う`・`予定は起こし直しても repair の後も変わらない`（サーバの側。`repair` は設定のファイルを作り直す形を試験の中で真似る）/「本人は拠点内と拠点外のバックアップを、…」の `入切は起こし直しても repair の後も変わらない`・`既定では拠点内も拠点外も入れている`。パスワードの失敗の数えは、画面のパスワードを照らすすべての口（衛星の承認・発行・種類の選び直しの口を含む）と 1 つにする（R5）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch45_settings_ && test "$(cargo test -p ashiato-server ch45_settings_ -- --list 2>/dev/null | grep -c ": test$")" -ge 19'` rc=0（`-- --list` で 19 本以上） / `./tools/check-openapi.sh` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch45_settings_'` rc=0
- [x] 5.2 ST59 の口が変わっていないことを確かめる（失敗の数えを共有したため）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st59_ && test "$(cargo test -p ashiato-server st59_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0（`-- --list` で 10 本以上）

## Task 6: 画面で選ぶ置き場（ドライブの一覧・サーバが作って読み返す）と、残っている写しの一覧

- [x] 6.1 `crates/server/src/backup/place.rs`（D7・D13）: ドライブの一覧（`GET /backup/drives`。ファイルシステムの名前・種類・空き・選べる理由）、置き場を作る（受け継ぎを切った DACL を作る瞬間に付ける）・前からある置き場の受け方（持ち主・項目・中身）・並べ替えに依らない読み返しの比べ方・この回に作ったものだけを消す・新しい印。Windows の呼び出しは試験の差し込み（`ASHIATO_BACKUP_TEST_DRIVES`・`ASHIATO_BACKUP_TEST_ACL`）の後ろに置き、Linux の試験は差し込みで走らせる。`PUT /backup/settings/local` の置き場の値をここへ繋ぐ。残っている写しの一覧（D11）: 前の置き場を足す・読むたびに数えて外す・届かなければ「確かめられない」、保管先の URL を変えたら控えた保管庫の URL を足す、`DELETE /backup/leftovers/repos/{index}`。
  試験（印）: 「画面で拠点内の置き場をドライブから選ぶと、…読み返す」のうち Linux で全部を観られる 6 本（`権限の読み返しが食い違えば、作ったフォルダを消して断る`・`既定の置き場に戻すと、設定から選んだ置き場が外れ、前の組は残る`・`インストーラで選んだフォルダは、画面にそのまま出る`・`前に選んでいた置き場を選び直すと、印は新しくなり、前の組は残る`・`印の無い中身がある置き場は選ばない`・`ドライブの文字でない置き場の値は受けない`。Windows の権限・持ち主・ファイルシステムで観る 6 本は Task 10）/「置き場や送り先を変えた後に、…出し続ける」の 7 本（`インストーラで置き場を変えても、前の置き場が出る`・`インストーラで送り先を変えても、元の保管庫が出る` は、サーバが起動のときに設定の値が `controls.json` の控えと違えば一覧に足す形で観る）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch45_place_ && test "$(cargo test -p ashiato-server ch45_place_ -- --list 2>/dev/null | grep -c ": test$")" -ge 13'` rc=0（`-- --list` で 13 本以上） / `cargo clippy -p ashiato-server --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0

## Task 7: 切っていることの異常と、状態の口の欄

- [x] 7.1 `backup/alert.rs`（D14・D15・D18）: 領域 `backup` の `backup_off`・`backup_off_long`（切ってから 7 日で替わる。同じ識別子）、領域 `offsite` の `offsite_off`・`offsite_off_long`・`offsite_no_source`、切っている間は `backup_stale` などを返さない、入れ直した時刻より前から数えない、`controls.json` が読めなければ `backup_unreadable`、`ASHIATO_BACKUP=off` は今のまま。台帳（CH39）は今の規則のまま領域を足す。`GET /backup-status` の欄（D17）。`docs/openapi.json` を作り直す。
  試験（印）: 「本人が切っている間は、取れていないの代わりに…種類を変える」の 8 本 /「バックアップの状態の口に、…を足す」の `設定を変えるとログに項目の名前だけが残る` を除く 4 本 /「本人は拠点内と拠点外のバックアップを、…」の `拠点内を切ると、予定の時刻にも取り直しにも組を取らない` / distribution「走らせ直し・更新・repair・…」の `予定と入切のファイルが読めなければ、取らずに状態を読めないと返す` / MODIFIED で足した `予定と入切の置き場が読めなければ、状態を読めないと判定する`・`切っていることの 1 件は、切った時刻を数え始めに持ち、最後に取れた時刻は空`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch45_alert_ && test "$(cargo test -p ashiato-server ch45_alert_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` rc=0（`-- --list` で 16 本以上） / `./tools/check-openapi.sh` rc=0
- [x] 7.2 CH39 の判定と台帳が変わっていないことを確かめる
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server --lib ch39_judge_ && test "$(cargo test -p ashiato-server --lib ch39_judge_ -- --list 2>/dev/null | grep -c ": test$")" -ge 22'` rc=0（`-- --list` で 22 本以上） / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_ledger_ && test "$(cargo test -p ashiato-server ch39_ledger_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` rc=0（`-- --list` で 8 本以上）

## Task 8: 収集アプリと見張りの通知（7 日を超えた種類だけ）

- [x] 8.1 PC の収集アプリと見張り（`crates/collector-windows`。D16）: 文言の表に `backup_off_long`・`offsite_off_long` を足し、`backup_off`・`offsite_off`・`offsite_no_source` を通知に出さず音の判断にも数えない種類にする。
  試験（印）: 「切っていることの異常を、帯はすぐに出し、OS の通知は 7 日を超えてから出す」の `切ってから 7 日を超えると、PC にも通知が 1 回出る`・`PC の収集アプリが止まっていれば、見張りが切っていることを 7 日を超えてから知らせる`、`拠点外へ送る写しが無いことは、通知に出さない`（PC の側）
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch45_notice_ && test "$(cargo test -p ashiato-collector-windows --lib ch45_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0（`-- --list` で 3 本以上）
- [x] 8.2 携帯の収集アプリ（`collector-android`。D16）: 同じ表の変更。
  試験（印）: `切ってから 7 日までは、携帯に通知を出さない`・`切ってから 7 日を超えると、携帯に音つきの通知が 1 通出る`、`拠点外へ送る写しが無いことは、通知に出さない`（携帯の側）
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch45OffNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch45OffNoticeTest*.xml | grep -c "<testcase ")" -ge 3'` rc=0（3 本以上）
- [x] 8.3 CH39 の通知の試験が変わっていないことを確かめる
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch39_notice_ && test "$(cargo test -p ashiato-collector-windows --lib ch39_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 19'` rc=0（`-- --list` で 19 本以上） / `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch39ServerAlertNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch39ServerAlertNoticeTest*.xml | grep -c "<testcase ")" -ge 23'` rc=0（23 本以上）

## Task 9: インストーラ（サーバが作った置き場を受ける・repair の案内・`controls.json` に触れない）

- [x] 9.1 `crates/installer/src/backup_dir.rs`（D7）: `replace_command` の受ける持ち主にサーバのサービスの SID を足し、選び直したら持ち主を管理者へ付け替える。ほかの持ち主は今のまま断る。`repair` の案内に「画面の設定のバックアップの節」を足す。インストール・走らせ直し・更新・`repair`・消すが `backups\controls.json` を書かず消さないことを、命令を組む純粋な関数の試験で見る（消す・`repair` が組む命令の一覧に、そのファイルの場所が無い）。
  試験（印）: distribution MODIFIED で足した `ほかの利用者が持ち主の置き場は、backup-dir で選ばない`（持ち主の受け方の判定。命令を組む純粋な関数で全部を観られる）。`画面で選んだ置き場を、backup-dir で選び直せる` と `repair の後も、予定と入切は変わらず、案内に画面が出る` は Task 10 で印を置き、ここでは試験の名前（`ch45_setup_trusted_owner_`・`ch45_setup_repair_hint_`）だけにする
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup ch45_ && test "$(cargo test -p ashiato-setup ch45_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0（`-- --list` で 3 本以上） / `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0

## Task 10: Windows の通し

- [x] 10.1 ST30 の Windows の通し `tools/release/backup-install.sh`（CI の job `install-windows`）に CH45 の段を足す: 試験の組み立てのサーバに画面のログインで `PUT /backup/settings/local` を送り、runner に作った NTFS の仮想ディスク（今の台本と同じ VHD）と exFAT の仮想ディスクで置き場を選ぶ。`--self-test` に CH45 の段の判定の論理（偽の道具）を足し、`scenario_names` に下の名前を足す。
  通しで印を置く（data-durability）: `NTFS のドライブを選ぶと、置き場と印ができ、次の組はそこに取る`・`画面で作った置き場の権限は、既定の置き場と同じ項目を持つ`・`権限を持たないファイルシステムのドライブは、一覧で選べず、保存しても断る`・`状態の置き場と同じドライブも選べ、そう示す`・`持ち主がほかの利用者の置き場は選ばない`・`インストーラが作った置き場を、画面から選び直せる`（次の組は `POST /backup/take-now` で取る）、（distribution）`画面で選んだ置き場を、backup-dir で選び直せる`・`画面で予定と送り先を変えた後に backup-encrypt を走らせても、画面の値は消えない`・`backup-dir で選んだ後に、画面で暗号化を入れても置き場は変わらない`・`画面で変えた値は、更新と走らせ直しで変わらない`・`repair の後も、予定と入切は変わらず、案内に画面が出る`・`記録を残して消して入れ直しても、予定と入切は変わらない`・`予定と入切のファイルは、サーバだけが書ける`
  検証: `tools/release/backup-install.sh --self-test` rc=0 / `bash -c 'tools/release/backup-install.sh --list > "$TMPDIR/names.txt" && for n in "NTFS のドライブを選ぶと、置き場と印ができ、次の組はそこに取る" "画面で作った置き場の権限は、既定の置き場と同じ項目を持つ" "権限を持たないファイルシステムのドライブは、一覧で選べず、保存しても断る" "状態の置き場と同じドライブも選べ、そう示す" "持ち主がほかの利用者の置き場は選ばない" "インストーラが作った置き場を、画面から選び直せる" "画面で選んだ置き場を、backup-dir で選び直せる" "画面で予定と送り先を変えた後に backup-encrypt を走らせても、画面の値は消えない" "backup-dir で選んだ後に、画面で暗号化を入れても置き場は変わらない" "画面で変えた値は、更新と走らせ直しで変わらない" "repair の後も、予定と入切は変わらず、案内に画面が出る" "記録を残して消して入れ直しても、予定と入切は変わらない" "予定と入切のファイルは、サーバだけが書ける"; do grep -qxF "$n" "$TMPDIR/names.txt" || { echo "無い: $n"; exit 1; }; done'` rc=0（本物の通しは PR の CI の `install-windows` が見る。merge gate が CI の緑を見る）

## Task 11: 設定画面のバックアップの節と帯の文言

- [x] 11.1 `web/src/backup.ts`（型・文言）・`web/src/BackupPanel.tsx`（D12・D13）を書き、`SettingsView.tsx` の書き出しの節の次に置く。`ServerAlertBand.tsx` の文言の表に 5 つの種類を足す。単体（jsdom）は文言と、保存の求めにパスワードを付けるかの判定（どの値の変化でパスワードを求めるか）までにする。
  検証: `bash -o pipefail -c 'cd web && npx vitest run src/__tests__/backup-panel.test.tsx 2>&1 | tee "$TMPDIR/vt.log" && grep -Eq "Tests +[1-9][0-9]* passed" "$TMPDIR/vt.log"'` rc=0 / `bash -c 'cd web && npx tsc --noEmit'` rc=0
- [x] 11.2 e2e `web/e2e/ch45-backup-controls.spec.ts`（本物の Chromium。スタックのサーバへ偽の状態を置く差し込みは `tools/seed.d/ch45.sh` に置く）: 画面の Scenario は全部ここで担保する。数値と経路（実寸・横スクロール量・フォーカスの位置・送った求めの数と本文・入力の指定）をアサートする。
  試験（印）: 「設定画面にバックアップの節があり、…」の 16 本 /「切っていることの異常を、帯はすぐに出し、…」の `拠点内を切ると、どの頁の帯にも切っていることが出る`・`拠点内だけを切っていると、帯に拠点外へ送る写しが無いことも出る`
  検証: `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/ch45-backup-controls.spec.ts 2>&1 | tee "$TMPDIR/et.log" && test "$(grep -Eo "[0-9]+ passed" "$TMPDIR/et.log" | tail -1 | cut -d" " -f1)" -ge 18'` rc=0（18 本以上）
  絞った検証: `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/ch45-backup-controls.spec.ts'` rc=0
- [x] 11.3 CH39 の帯の e2e が変わっていないことを確かめる
  検証: `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/ch39-server-alert-band.spec.ts 2>&1 | tee "$TMPDIR/et39.log" && test "$(grep -Eo "[0-9]+ passed" "$TMPDIR/et39.log" | tail -1 | cut -d" " -f1)" -ge 8'` rc=0（8 本以上）

## Task 12: 文書と全体の確かめ

- [x] 12.1 文書: `docs/install.md` のバックアップの節に、画面のバックアップの節（予定・入切・今すぐ・置き場・暗号化・送り先）と、フォルダまで選ぶときは `backup-dir`、鍵は `offsite-key new`、`repair` の後に画面で選び直せることを書く。
  検証: `bash -c 'grep -q "バックアップの節" docs/install.md && grep -q "backup-dir" docs/install.md && grep -q "今すぐ" docs/install.md'` rc=0 / `python3 scripts/check_chain.py .` rc=0
- [x] 12.2 Scenario の印が全部あり、全体の試験が通る
  検証: `python3 scripts/check_scenarios.py . ch45-backup-controls-web` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; tools/st31-offsite-env.sh up && set -a && . "$TMPDIR/st31-offsite.env" && set +a && scripts/quiet-run ct -- cargo test --workspace ; rc=$?; tools/st31-offsite-env.sh down; exit $rc'` rc=0 / `cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e'` rc=0

## 人間の確認待ち

- [ ] 13.1 本人の PC で、本物の外付けのドライブ（USB の NTFS）を携帯のブラウザから置き場に選び、「今すぐ取る」の組がそのドライブの `ashiato-backups\sets` にでき、設定画面の状態の 1 行目に出ることを見る（Windows の CI の仮想ディスクでなく、本物の外付けのドライブの種類・外付けの印・抜き差しでの見え方を確かめる）
  > 物理: device
