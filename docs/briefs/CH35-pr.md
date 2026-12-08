# CH35 —— 記録が届かない状態を本人に知らせる（生存信号で隠さない）

change: `openspec/changes/ch35-surface-undelivered-records/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D3（仮）. 値は生存信号の原文の中に載せ、最上位の欄と送信契約の版は変えない
- D4（仮）. 「最も古い未送信」は、発信時刻が最も新しい生存信号の値
- D5（仮）. 理由の優先と、時刻の欄の中身
- D6（仮）. PC の送れない通知（札 `unsent`）
- D7（仮）. PC の手元の「最も古い未送信」
- D8（仮）. PC の見張り
- D9（仮）. 画面の帯
- D10（仮）. サーバのログ 2 つ
- D11（仮）. 通知の文面

全 Task の ledger に `Ruling:` の行は無い。

## Task

12 Task のうち、埋めた Task は 10 本（Task 2, Task 3, Task 4, Task 5, Task 6, Task 7, Task 8, Task 10, Task 11, Task 12）。

残した項目:
- Task 1 の 1.2（CI の担当（この host では走らせられない検証））: 1.2 本物の Windows で前提を確かめる試験を `tests/runtime_windows.rs` に足す（`ch35_watch_probe_`）: 1.1 の命令の形で、`conhost.exe --headless` から一時フォルダにファイルを書く小さな命令を走らせるタスクを登録し、`schtasks /Run` で走らせて、ファイルが書かれること・走っている間にそのプロセスの木が見えるウィンドウ（`EnumWindows` で `IsWindowVisible`）を 1 つも作らないことを見て、タスクを消す。
- Task 9 の 9.3（CI の担当（この host では走らせられない検証））: 9.3 本物の Windows で通しを確かめる（`tests/runtime_windows.rs` の `ch35_watch_win_`）: `--install-autostart` で見張りのタスクが登録され、登録したタスクを `schtasks /Run` で走らせた見張りが自動起動のスクリプトと同じ置き場と端末識別子を使う／実行ファイルを移して `setup` を保存するとタスクが 1 つだけで移した先を指す／開発版と正式版で 2 つのタスク／見張りのプロセスが見えるウィンドウを作らない／タスクの定義（`schtasks /Query /XML`）に資格情報の値が無い／印のファイルを古くして、途切れを返す試験のサーバに対して、登録したタスクを `schtasks /Run` で走らせると（実行ファイルを試験から直接起こさない。タスクから通知が出ることが premises.md の前提 (1)）Windows の通知の履歴に 1 件ある。終わりにタスクを消す。
- 13.1（人間の確認待ち（確認バッチが持つ））: 13.1 本人の PC で（この change を含む組み立ての PC の収集アプリで `setup` を走らせ直した後）: 管理者に昇格していない本人の利用者で、昇格の確認が出ずに見張りのタスクが登録されている（タスクスケジューラの一覧に `ashiato-collector-watch`）。PC の収集アプリを止めて 1 時間以上待つと、見張りが走り、窓が出ない。PC を再起動した後も、ログオン中に見張りが走る（タスクの最後の実行時刻が進む）。
- 13.2（人間の確認待ち（確認バッチが持つ））: 13.2 本人の携帯と PC で: PC の収集アプリを止めて（見張りのタスクも無効にして）18 時間以上置くと、携帯に音つきの途切れの通知が出て、ロック画面に出る文面が表示名・日時・「途切れています」だけである。
- 13.3（人間の確認待ち（確認バッチが持つ））: 13.3 戻す手順の確かめ: 確認バッチの手順書に、PC の収集アプリを前の版へ戻す前に `schtasks /Delete /TN ashiato-collector-watch /F` を走らせる手順を書き、本人の PC で走らせてタスクが消えることを見る（design の Migration Plan の 4）。

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_watch_cmd_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_watch_cmd_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` → rc=0（PASS・head 66b368f）
- 2.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_hb_ && test "$(cargo test -p ashiato-server ch35_hb_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` → rc=0（PASS・head d91b3fb）
- 2.1 `tools/check-migrations.sh` → rc=0（PASS・head d91b3fb）
- 2.1 `scripts/quiet-run immutable -- tools/check-immutable.sh` → rc=0（PASS・head d91b3fb）
- 2.1 `tools/check-contract-version.sh` → rc=0（PASS・head d91b3fb）
- 2.2 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_export_ && test "$(cargo test -p ashiato-server ch35_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` → rc=0（PASS・head 2336250）
- 2.2 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server export_view_columns_ && test "$(cargo test -p ashiato-server export_view_columns_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` → rc=0（PASS・head 2336250）
- 3.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_judge_ && test "$(cargo test -p ashiato-server ch35_judge_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` → rc=0（PASS・head 562ead6）
- 3.2 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_inputs_ && test "$(cargo test -p ashiato-server ch35_inputs_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` → rc=0（PASS・head 562ead6）
- 3.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_judge_ && test "$(cargo test -p ashiato-server st14_judge_ -- --list 2>/dev/null | grep -c ": test$")" -ge 24'` → rc=0（PASS・head 8b1f438）
- 3.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_inputs_ && test "$(cargo test -p ashiato-server st14_inputs_ -- --list 2>/dev/null | grep -c ": test$")" -ge 24'` → rc=0（PASS・head 8b1f438）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_api_ && test "$(cargo test -p ashiato-server ch35_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` → rc=0（PASS・head d5b7426）
- 4.1 `./tools/check-openapi.sh` → rc=0（PASS・head d5b7426）
- 4.2 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_api_fixture_ && test "$(cargo test -p ashiato-server ch35_api_fixture_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` → rc=0（PASS・head d5b7426）
- 4.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_api_ && test "$(cargo test -p ashiato-server st14_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` → rc=0（PASS・head d5b7426）
- 4.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_ledger_ && test "$(cargo test -p ashiato-server st14_ledger_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` → rc=0（PASS・head d5b7426）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_log_hourly_ && test "$(cargo test -p ashiato-server ch35_log_hourly_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` → rc=0（PASS・head 562ead6）
- 5.1 `tools/check-scheduled-clock.sh` → rc=0（PASS・head 562ead6）
- 5.1 `tools/check-log-private.sh` → rc=0（PASS・head 562ead6）
- 5.2 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_log_body_ && test "$(cargo test -p ashiato-server ch35_log_body_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` → rc=0（PASS・head d91b3fb）
- 5.2 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st09_up_put_ && test "$(cargo test -p ashiato-server st09_up_put_ -- --list 2>/dev/null | grep -c ": test$")" -ge 24'` → rc=0（PASS・head d91b3fb）
- 5.2 `tools/check-log-private.sh` → rc=0（PASS・head d91b3fb）
- 6.1 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_pc_hb_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_pc_hb_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` → rc=0（PASS・head 562ead6）
- 6.1 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib heartbeat && test "$(cargo test -p ashiato-collector-windows --lib heartbeat -- --list 2>/dev/null | grep -c ": test$")" -ge 29'` → rc=0（PASS・head 562ead6）
- 7.1 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_unsent_decide_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_unsent_decide_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` → rc=0（PASS・head d91b3fb）
- 7.2 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_unsent_runtime_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_unsent_runtime_ -- --list 2>/dev/null | grep -c ": test$")" -ge 13'` → rc=0（PASS・head d91b3fb）
- 7.3 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib st56_gate_ && test "$(cargo test -p ashiato-collector-windows --lib st56_gate_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` → rc=0（PASS・head a811258）
- 7.3 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib st50_ && test "$(cargo test -p ashiato-collector-windows --lib st50_ -- --list 2>/dev/null | grep -c ": test$")" -ge 36'` → rc=0（PASS・head a811258）
- 8.1 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_notice_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` → rc=0（PASS・head fd1c9d7）
- 8.1 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib outage_ && test "$(cargo test -p ashiato-collector-windows --lib outage_ -- --list 2>/dev/null | grep -c ": test$")" -ge 20'` → rc=0（PASS・head fd1c9d7）
- 8.2 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_notice_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 13'` → rc=0（PASS・head fd1c9d7）
- 8.2 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib outage_ && test "$(cargo test -p ashiato-collector-windows --lib outage_ -- --list 2>/dev/null | grep -c ": test$")" -ge 20'` → rc=0（PASS・head fd1c9d7）
- 9.1 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_watch_run_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_watch_run_ -- --list 2>/dev/null | grep -c ": test$")" -ge 13'` → rc=0（PASS・head 562ead6）
- 9.2 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_watch_install_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_watch_install_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` → rc=0（PASS・head 94282b8）
- 10.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch35HeartbeatUnsentTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch35HeartbeatUnsentTest*.xml | grep -c "<testcase ")" -ge 10'` → rc=0（PASS・head d91b3fb）
- 10.2 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch35OutageReasonTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch35OutageReasonTest*.xml | grep -c "<testcase ")" -ge 10'` → rc=0（PASS・head 8d27319）
- 10.2 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*OutageNotice*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*OutageNotice*.xml | grep -c "<testcase ")" -ge 5'` → rc=0（PASS・head 8d27319）
- 11.1 `bash -o pipefail -c 'cd web && npx vitest run src/__tests__/outage-band.test.tsx 2>&1 | tee "$TMPDIR/vt.log" && grep -Eq "Tests +[1-9][0-9]* passed" "$TMPDIR/vt.log"'` → rc=0（PASS・head d91b3fb）
- 11.2 `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/ch35-outage-band.spec.ts 2>&1 | tee "$TMPDIR/et.log" && test "$(grep -Eo "[0-9]+ passed" "$TMPDIR/et.log" | tail -1 | cut -d" " -f1)" -ge 9'` → rc=0（PASS・head 562ead6）
- 12.1 `scripts/quiet-run smoke -- tools/smoke.sh` → rc=0（PASS・head 562ead6）
- 12.2 `bash -c 'grep -q "unsent_oldest_enqueued_at" docs/collector-contract.md && grep -q "not_sending" docs/handoff/CH33.md'` → rc=0（PASS・head 74b8e2b）
- 12.3 `python3 scripts/check_scenarios.py . ch35-surface-undelivered-records` → rc=0（PASS・head d91b3fb）
- 12.3 `scripts/quiet-run clippy -- cargo clippy --workspace --all-targets -- -D warnings` → rc=0（PASS・head d91b3fb）
- 12.3 `tools/check-contract-version.sh` → rc=0（PASS・head d91b3fb）
- 12.3 `./tools/check-openapi.sh` → rc=0（PASS・head d91b3fb）
- 12.3 `tools/check-log-private.sh` → rc=0（PASS・head d91b3fb）
- 12.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_ && test "$(cargo test -p ashiato-server st14_ -- --list 2>/dev/null | grep -c ": test$")" -ge 103'` → rc=0（PASS・head d91b3fb）
- 12.3 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib st56_ && test "$(cargo test -p ashiato-collector-windows --lib st56_ -- --list 2>/dev/null | grep -c ": test$")" -ge 68'` → rc=0（PASS・head d91b3fb）

## レビュー（`review/code.md`）

- 指摘 24 件（fixed 22・rejected 2）
- 処置の re-review: 3 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
