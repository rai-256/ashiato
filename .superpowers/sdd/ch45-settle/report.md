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
