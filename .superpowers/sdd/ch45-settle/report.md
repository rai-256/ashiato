# CH45 settle fix report

## R22–R29

- `run_to_with_origin` が組を作る時点で `origin` を目録へ渡すようにし、暗号化済みの目録を平文で再書込みしない形にした（R22）。
- PC・Android の通知判定を種類に対応する領域で絞り、`offsite_off_long` は `offsite` 領域から通知するようにした（R23）。
- ドライブ一覧、状態、異常判定は設定ファイルを読み直した `BackupConfig` を使うようにした（R24、R27）。
- 残存コピーの検出は一覧を更新した後に控えを現在値へ揃え、URL の控えが無い場合は保管庫 receipt も読む（R25）。
- 今すぐの回は進行状態を開始・終了し、更新印が消えるまで同じ保守ロックの下で待ってから種類を決める（R26、R29）。
- `now.rs` の印が担保する Scenario を確認した。Scenario 検査では印を外すと担保なしになるため、印は維持した（R28 は次の re-review で統合試験の十分性を判定する）。

## R30

- `controls.json` の rename 後に親ディレクトリを同期し、利用者向け文書の「拠点外だけを切った場合」の今すぐ操作と 7 日後の通知の説明を実装と揃えた。

## 実行した検証

- `cargo test -p ashiato-server --lib ch45_now_` — rc=0、20 passed。
- `cargo test -p ashiato-server --lib ch45_controls_` — rc=0、5 passed。
- `cargo test -p ashiato-collector-windows --lib ch45_notice_` — rc=0、3 passed。
- Android の `*Ch45OffNoticeTest*` は Gradle のコンパイル完了まで進んだが、この sandbox の実行枠がテスト完了前に切れた。ログ: `.superpowers/sdd/logs/20261222-045525-ch45-settle-android.log`。

## R27–R37（re-review 4 の再処置）

- 設定を読み直した後の `no_key` 判定と状態のサイズキャッシュを、起動時の設定ではなく現在の設定と共有キャッシュに揃えた（R27, R33）。
- ドライブの選択済み表示と「状態の置き場と同じドライブ」の表示を別の基準で渡し、選んだ E: に誤って `same_drive` が付かないようにした（R32）。
- 更新印を待つ間は保守ロックを保持せず、取得後に印を再確認するようにした。保持だけの回は取得中表示を立てない（R30, R35）。
- OpenAPI の今すぐ操作の応答を実装と一致させ、通知本文の到達不能分岐を安全な文言へ替え、clippy の警告を解消した（R30, R31）。
- 送り先が無いとき receipt から残存コピーを再作成しないようにし、送り手を作れないが送り先設定はある経路を試験した（R36, R37）。

## 実行した検証（re-review 4）

- `cargo clippy -p ashiato-server --lib -- -D warnings` — rc=0。
- `cargo test -p ashiato-server --lib backup::now::tests::ch45_now_` — rc=0、19 passed。
- `cargo test -p ashiato-server --lib backup::tests::ch45_schedule_without_sender_does_not_block_local_backup_with_retention_only` — rc=0、1 passed。
- `cargo test -p ashiato-collector-windows --lib ch45_notice_` — rc=0、3 passed。
- `cargo test -p ashiato-server --lib ch45_` — rc=1。ST31 rest-server が未起動の 9 本と既存の環境依存 2 本が失敗（ログ: `.superpowers/sdd/logs/20261222-050601-ch45-settle-server.log`）。

## R24・R28・R30・R34・R38–R41（re-review 5 の再処置）

- R24・R41: `GET /backup/drives` は、選んだ置き場（`chosen.sets_dir`）をそのまま渡す。読めなくなると既定に倒れる `current_place()` は使わない（settings.rs）。ドライブの行の `place` は、選んだ sets がそのドライブの下にあれば実パスを返し、既定の `ashiato-backups\sets` に作り直さない（place.rs）。画面は選んでいる置き場を一番上に、場所ごと選んだ形で出す。ドライブが一覧に無ければ、場所だけの行を選んだ形で出す（BackupPanel.tsx。D13）。
- R28・R34: now.rs の Scenario の印を全部外した。本物の口（`POST /backup/take-now`・`/backup/offsite/send-now`）を router で叩き、`run_now` が終わるまで待ってから、組の目録（種類・由来・依る組・時刻）・`/backup-status`・保管庫（ST31 の rest-server）・送りの restic の引数を読む 13 本を `crates/server/src/backup/now_scenarios.rs` に置いた。sender.rs の「今すぐ送るを押すと…」「昼に今すぐ送ると…」の印（通知の印・`upload_limit` だけを見ていた）も同じファイルへ移した。
  - 口の時計を `Arc::new(Utc::now)` から `App::now`（本番は壁時計のまま、試験は `App::at`）に替えた（now.rs）。
  - 送り手は区切りごとに壁時計で昼の絞りを決めるので、試験だけが差し替える `Sender::with_wall_clock` を足した（sender.rs。本番は `Utc::now` のまま）。
  - spec の「今すぐ送るで取った完全は、その週の予定の完全をずらさない」の筋書き（火曜に送り、日曜 2:00）は、日曜 2:00 が必ず完全になるので、`kind_for` が今すぐの完全を予定の完全に数えても落ちない。印はその筋書きの試験に置き、壊すと落ちる単体の試験 `ch45_now_send_full_does_not_stand_in_for_the_weekly_full`（印なし。日曜 2:00 を逃して 10:00 に送った後の回は完全）を now.rs に足した。
- R30: T1 F13 は、壊れた `controls.json` を保存で直す経路でも `schedule_changed_at` を記録する（controls.rs。`ch45_controls_repair_records_schedule_change_time`）。T4 F13 は R39 で `docs/openapi.json` を作り直した。
- R38: 片付けたを外せないことを見る DELETE に `?repository=` を付け、404 まで届くようにした（ch45_place_tests.rs）。
- R39: `docs/openapi.json` を `src/bin/openapi.rs` で作り直した（take-now・send-now の 202・401・403・409・415）。
- R40: `current_config` は、起動した App と状態の置き場が違う設定（並走する別の試験の `ASHIATO_SETTINGS_PATH`）を採らない（settings.rs）。回帰の試験 `ch45_status_ignores_a_settings_file_of_another_state_dir` を status.rs に足した。

## 実行した検証（re-review 5 の再処置）

- `cargo test -p ashiato-server --lib ch45_now_scenario`（ST31 の rest-server を `tools/st31-offsite-env.sh up` で立てた）— rc=0、13 passed。
- `cargo test -p ashiato-server --lib ch45_`（同じ環境）— rc=0、177 passed（`ch45_place_http_scenarios_use_drive_and_acl_hooks` と、一括実行で落ちていた `ch45_status_endpoint_reports_retention_only_result` を含む）。ログ: `.superpowers/sdd/logs/20261222-054738-ch45srv.log`。
- 壊すと落ちるかの確かめ（どれも確かめた後に戻した）:
  - `run_now` が保守の錠を取らない → `ch45_now_scenario_take_waits_for_the_running_round` が FAILED（予定の回が終わる前に今すぐの組を取った）。
  - 今すぐ送るの種類を予定の種類にする → `ch45_now_scenario_send_takes_a_new_full_and_sends_it` が FAILED。
  - `kind_for` が今すぐの完全も予定の完全に数える → `ch45_now_scenario_send_full_does_not_shift_the_weekly_full` は ok のまま（上の理由）、`ch45_now_send_full_does_not_stand_in_for_the_weekly_full` が FAILED。
  - 送り手の壁時計を差し込まない（本物の時計で夜に走らせた）→ `ch45_now_scenario_send_at_noon_limits_the_upload` が FAILED（`--limit-upload` が無い）。
  - `current_config` の状態の置き場の比べを外す → `ch45_status_ignores_a_settings_file_of_another_state_dir` が FAILED。
- `python3 scripts/check_scenarios.py . ch45-backup-controls-web` — `scenarios: OK`（前の回の直しで「今すぐ取るを押すと、平日なら増分の組が 1 つできる」の担保が無くなっていたのを戻した）。
- `tools/check-openapi.sh` — rc=0。
- `cargo clippy -p ashiato-server --lib -- -D warnings` — rc=0。`--all-targets` は、今回触っていない `backup/mod.rs` の試験（24 件）と `st31_offsite_tests.rs`（17 件）の既存の指摘で落ちる。
- `cd web && npx tsc --noEmit -p .` — rc=0。`npx vitest run src/__tests__` — 616 passed。
- `cd web && npx playwright test e2e/ch45-backup-controls.spec.ts` — 18 passed / 1 failed。新しい「選んだフォルダの置き場を一番上に選んだ形で出す」は通った。落ちたのは「今すぐ取るのボタン」（:90）で、拠点内のタブには描かない「今すぐ送る」のボタンを待って落ちる。この行は a5addade1 で入ったもので、今回の R の外なので直していない（ログ: `.superpowers/sdd/logs/20261222-055056-e2e45.log`）。
- `npm run lint` は、今回触っていない行（BackupPanel.tsx:107・108・113、backup.ts:70・71、e2e の :55・:64）の既存の 11 件で落ちる。今回足した行には出ていない。
- `python3 scripts/review_triage.py . ch45-backup-controls-web --no-verdict` — `triage: OK`。

## R2・R42（re-review 6 の再処置）

- R2: 「今すぐ取るのボタン」（web/e2e/ch45-backup-controls.spec.ts:95）は、拠点内のタブに描かない「今すぐ送る」を待って毎回落ちていた。押す前に拠点外のタブで「今すぐ送る」が押せることを確かめ、拠点内で「今すぐ取る」を押した後、求めを止めている間に拠点外のタブへ移って「今すぐ送る」が押せないことを見て、拠点内へ戻って「今すぐ取る」も押せないままであることを見る。止めている間に押せないボタンを `force` でもう一度押し、求めが 1 回だけ（`calls === 1`）であることも見る。後ろの「押せるように戻る」「いまは別のバックアップを取っています」も実行されるようになった。
- R42: 置き場の並びを保存した値（`settings.local.place`）から決め、選んでいる印だけを下書き（`draft.local.place`）から付けるようにした（BackupPanel.tsx の `savedDrive` / `savedFolder`）。別のドライブを選んでも行は動かない。保存した場所の行（インストーラで選んだフォルダ、ドライブが一覧に無いときの場所だけの行）は、別の行を選んでも残り、押せば選び直せる（前は `readOnly` で選び直せず、別の行を選ぶと消えた）。保存した場所のドライブの行を選び直したときは、ドライブの名前ではなく保存した場所を下書きに戻す。そのため、選び直してから保存しても置き場は変わらない。
  - 試験 `置き場を選んでも並びが変わらない`（e2e。D13 の注記。Scenario の印は付けない）: 並びが `E:`・既定・`C:`・`F:` のまま、F: を選び、矢印キーで C: へ移り、E: へ戻す。保存の PUT の `place` がフォルダのままであることも見る。ドライブを外した後も、既定を選んでから場所だけの行で選び直せることを見る。

## 実行した検証（re-review 6 の再処置）

- `cd web && npx playwright test e2e/ch45-backup-controls.spec.ts` — rc=0、20 passed（ログ: `.superpowers/sdd/logs/20261222-060052-e2e45.log`）。
- 壊すと落ちるかの確かめ（どちらも確かめた後に `cmp` で戻ったことを確かめた）:
  - BackupPanel.tsx を HEAD に戻す → `置き場を選んでも並びが変わらない` が FAILED（F: を選ぶと並びが `F:, default, C:, E:` になる）。`選んだフォルダの置き場を一番上に選んだ形で出す` は ok。ログ: `.superpowers/sdd/logs/*e2e45-break42.log`。
  - 「今すぐ送る」の `disabled` から `busy` を外す → `今すぐ取るのボタン` が FAILED（拠点外のタブで「今すぐ送る」が enabled）。ログ: `.superpowers/sdd/logs/*e2e45-break2.log`。
- `npx tsc --noEmit -p .` — rc=0。`npx vitest run src/__tests__` — 616 passed。
- `npx eslint src/BackupPanel.tsx e2e/ch45-backup-controls.spec.ts` — 前からある 6 件（BackupPanel.tsx の直書きの文言 4 件は 4 行ずれて 111・112・117、e2e の :55・:64）。今回足した行には出ていない。

## R2（re-review 7 の再処置）

- 試験「送り先の秘密入力の属性」（`web/e2e/ch45-backup-controls.spec.ts`、Scenario「保存した rest-server のパスワードは、入力に戻らず、保存済みと出る」）を WHEN / THEN のとおりに書き直した。GET はパスワードの無い（`password_set: false`・`url: null`）設定を返し、PUT `/api/backup/settings/offsite` が通ると `password_set: true` を返す。拠点外のタブで URL とパスワード（`rest-secret`）を入れ、「保存」→ ログインのパスワードを聞かれ（聞く欄は `type=password` の 1 つだけ、節に `autocomplete=username` / `type=email` の欄は無い）、正しいログインのパスワードを入れて保存する。その後で、PUT が 1 回で本文が `url`・`password`・`login_password` を持つこと、「保存しました」、パスワードの入力が空に戻ったこと（保存の前は `rest-secret` だったことも見る）、`type=password`・`autocomplete=off`、「保存済み（変えるときだけ入れる）」が保存の前は無く後で出ることを見る。

## 実行した検証（re-review 7 の再処置）

- `scripts/quiet-run e2e45 -- bash -c 'cd web && npx playwright test e2e/ch45-backup-controls.spec.ts'` — rc=0、20 passed（ログ: `.superpowers/sdd/logs/20261222-061009-e2e45.log`）。
- 壊すと落ちるかの確かめ: `web/src/BackupPanel.tsx:73` の `setOffsitePassword("");` を消して `-g "送り先の秘密入力の属性"` を流すと rc=1、`toHaveValue` で `Expected: ""`・`Received: "rest-secret"`（ログ: `.superpowers/sdd/logs/20261222-061157-e2e45-break-r2.log`）。戻した後に `cmp` で元と同じことを確かめた。

## R43–R53（final review 2 回目の指摘）

- R43: `backup/mod.rs` の `mod tests` に `#[allow(clippy::unwrap_used)]`、`st31_offsite_tests.rs` の先頭に `#![allow(clippy::unwrap_used)]` を付けた（`now_scenarios.rs` と同じ形）。CI と同じ `--workspace --all-targets` で走らせると、もう 1 件 `field_reassign_with_default`（mod.rs の `ch45_schedule_*` の試験。同じ範囲）が出たので、`Controls { frequency, hour, ..Default::default() }` に書き直した。
- R44: `Sender::with_wall_clock` の印を `#[cfg(all(test, unix))]` にした（呼ぶのは unix だけの `now_scenarios.rs`）。
- R45: 画面の文言の直書きを `web/src/messages.ts` の `settings.backup` へ移した（`statusLine`・`kindExternal`・`kindNetwork`・`drive`）。`backup.ts` の `driveLabel` は `msg("settings").backup` から組む。`BackupPanel.tsx` の状態の 2 行は `m.statusLine(...)`、タブの「切っています（… から）」は前からある `offSince`（`m.disabledSince`）で組む（出る文字列は同じ）。e2e の `Array<T>` を `T[]` に、`JSON.parse` の受けに `as Record<string, unknown>` を付けた。
- R46: `current_config` を async にし、中で `spawn_blocking` へ逃がす（`server.json` の読みと鍵の読み出しを worker の外で）。同期の版は `current_config_blocking`（private。`get_drives` の `off_runtime` の中だけが使う）。`/backup-status`（status.rs）・`server_alerts_get`（lib.rs）・`put_local`（settings.rs）・今すぐの口（now.rs）は `.await` で呼ぶ。同期の版を async から呼べないので、同じ型の指摘を型で防ぐ。
- R47: `run_now` の更新の印の待ちで、待ち始めに 1 回だけ `warn`（`kind=backup_now reason=update_mark`）を出し、`config.stop` が求められたら抜ける。試験 `ch45_now_take_waits_while_the_update_mark_is_present`（now_scenarios.rs。印は置かない）: 印を置いて今すぐ取るを送ると、300ms 後も組が無く求めは待っている。印を消すと今すぐの組が 1 つできる。
- R48: 試験 `ch45_now_take_with_encryption_leaves_a_readable_set`（now_scenarios.rs。`Now` に `encrypt` を足し、`ASHIATO_BACKUP_ENCRYPT=true` と鍵を置く）: 本物の口で今すぐ取り、`scan_sets_with_key` が読めない組なし・`metadata_only` でない完全・由来 `Now` を返す。
- R49: spec は変えず、Scenario の印の付いた `ch45_now_scenario_send_full_does_not_shift_the_weekly_full` に、区別の付く筋書きを足した（Scenario の THEN「その週の予定の完全をずらさない」を、spec の火曜の筋書きのまま見た後で）。次の週は日曜 2:00 の回を逃し、同じ日の 10:00 に本物の口で今すぐ送るで完全を取る。月曜 1:58 にサーバを起こし、2:00 の予定の回が完全であることを見る（今すぐの完全を数えると増分になる）。日曜に起きて取り直す回は `full_due == due` で必ず完全になり区別が付かないので、月曜の回を見る。
- R50: `controls::write` は付け替えの後の親フォルダの同期の失敗を `warn`（`kind=backup_controls reason=dir_sync_failed`）に残して `Ok` を返す。試験 `ch45_controls_write_succeeds_when_only_the_dir_sync_fails`（試験だけの thread_local で同期を落とす）。
- R51: 状態の置き場が違う設定を捨てる守りを `current_config` から `refreshed_config` へ移した。`response_settings`・`current_config` のどちらもここを通る（違えば起動した設定を返す。呼び手は前から `.or_else(|| app.backup.clone())` なので振る舞いは同じ）。試験 `ch45_settings_refreshed_config_ignores_a_settings_file_of_another_state_dir`。
- R52: `begin_run` と `finish_run` を対にする drop の guard `RunningMark`（mod.rs）を足し、今すぐの回（`run_now`）と予定の回（`review` の中）の両方で使う。毒の入った Mutex でも下ろす。試験 `ch45_running_mark_is_cleared_when_the_round_panics`（`catch_unwind` の中で panic させ、`pending` が false）。
- R53: take-now / send-now の注釈の 403 に `description = "API の合言葉では通らない"` を付け、`docs/openapi.json` を作り直した（403 の 2 か所だけが変わる）。

## 実行した検証（R43–R53）

- `cargo clippy --workspace --all-targets -- -D warnings` — rc=0（最後の編集の後。`.superpowers/sdd/logs/20261222-070120-clippyall.log`）。
- `cargo clippy -p ashiato-server -p ashiato-winsvc -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` — rc=0（同。`.superpowers/sdd/logs/20261222-070138-clippywin.log`）。
- `cargo test -p ashiato-server --lib`（rest-server あり）— rc=0、3253 passed・4 ignored（`.superpowers/sdd/logs/20261222-064453-srvlib.log`）。
- `cd web && npm run lint` — rc=0（0 件）。`npx tsc --noEmit -p .` — rc=0。`npx vitest run src/__tests__` — 616 passed。
- `cd web && npx playwright test e2e/ch45-backup-controls.spec.ts` — 20 passed（`.superpowers/sdd/logs/20261222-064515-e2e45.log`）。
- `tools/check-openapi.sh` — rc=0。`cargo fmt --all --check` — rc=0。
- `cargo test -p ashiato-server --lib ch45_`（`tools/st31-offsite-env.sh up` の rest-server あり）— rc=0、182 passed（`.superpowers/sdd/logs/20261222-064202-ch45srv.log`）。
- 壊すと落ちるかの確かめ（どれも確かめた後に元へ戻した）:
  - `RunningMark` の drop で `finish_run` を呼ばない・`run_now` の印の待ちを外す・`controls::write` で同期の失敗を `?` で返す・`refreshed_config` の状態の置き場の比べを外す → 足した 4 本がどれも FAILED（`.superpowers/sdd/logs/20261222-063641-break.log`）。
  - `kind_for` が今すぐの完全も予定の完全に数える → `ch45_now_scenario_send_full_does_not_shift_the_weekly_full` が FAILED（月曜 2:00 が `Incremental`。`.superpowers/sdd/logs/20261222-064032-r49-break.log`）。足す前の筋書き（日曜の取り直しを見る版）では ok のままだったので、月曜の回を見る形にした（`20261222-063919-r49-break.log`）。
  - `run_now` の後で目録を平文で書き直す（R22 の退行を作る）→ `ch45_now_take_with_encryption_leaves_a_readable_set` が FAILED（`.superpowers/sdd/logs/20261222-064101-r48-break.log`）。
- `python3 scripts/check_scenarios.py . ch45-backup-controls-web` — `scenarios: OK`。
- `python3 scripts/review_triage.py . ch45-backup-controls-web --no-verdict` — `triage: OK`。

## re-review 9 の後（R51）

- R51: `refreshed_config` の中身を `refreshed`（設定と「`server.json` が別の Site のもの＝状態の置き場が違う」の印を返す）に移し、`refreshed_config` はその薄い包みにした。`response_settings` は印が立ったとき、読み込んだ `server.json` の値を捨て、表示の値を起動した設定から組む（`values_of_started`: 暗号化の求め・保管先の URL・rest-server のパスワードの有無。置き場は `place_from_config`）。前の置き場・保管先の記録（`controls.json` を書く区画）も印が立っている間は走らせない（settings.rs の `.filter(|_| !controls_unreadable && !foreign)`）。本番は `ASHIATO_SETTINGS_PATH` を 1 つしか持たないので印は立たず、振る舞いは変わらない。
- 試験 `ch45_settings_response_ignores_values_of_another_state_dir`: 別の Site の `server.json`（保管先の URL と暗号化を入れたもの）を `ASHIATO_SETTINGS_PATH` に指させ、`response_settings` の戻り値の URL・暗号化・置き場が起動した設定のものであること、この App の `controls.json` が呼ぶ前と同じであることを観る。
- 壊すと落ちるか: 値の差し替え・記録の区画の印・置き場の分岐の 3 つを外す → 同じ試験が FAILED（`left: Some("rest:http://other-site:8000/repo")`, `right: None`。`.superpowers/sdd/logs/20261222-070820-r51-break.log`）。元に戻して ok（`20261222-070720-r51.log`、`ch45_settings_re` の 11 本 passed）。
- `cargo fmt --all --check` rc=0。`cargo clippy --workspace --all-targets -- -D warnings` rc=0（`20261222-070907-clippyall.log`）。windows-gnu の clippy rc=0（`20261222-070926-clippywin.log`）。
- `cargo test -p ashiato-server --lib`（`tools/st31-offsite-env.sh up` の rest-server あり）rc=0、3254 passed・4 ignored（`.superpowers/sdd/logs/20261222-070957-srvlib.log`）。
