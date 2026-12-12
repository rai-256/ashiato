# CH39 —— サーバが見つけた異常（バックアップの失敗など）を、画面を開かなくても本人に届ける

change: `openspec/changes/ch39-notify-server-anomalies/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D1（仮）. 新しい読み出しのエンドポイント `GET /server-alerts` と応答の形（Q4 の推奨）
- D2（仮）. 知らせるまでの時間は 50 時間（Q2 の推奨）
- D3（仮）. 数え始めの時刻と、状態の記録に足す 2 つの欄
- D4（仮）. 判定を待つ条件（起動の直後・取っている途中）
- D5（仮）. 種類の優先と重さ、`backup_unreadable` の判定（Q3 の推奨）
- D6（仮）. 端末の決め方と覚え（Q5 の推奨・Q1 の推奨）
- D7（仮）. 通知の札・チャネルと文面
- D9（仮）. 台帳を全記録の書き出しに入れない
- D10（仮）. 画面の帯
- D11（仮）. 携帯の空きの通知との重なり（Q3 の推奨の細部）
- D12（仮）. 画面の e2e の作り
- D18（仮）. tasks.md 7.3 の本数の書き方（review/code.md R8）

全 Task の ledger の `Ruling:`（逐語）:
- Ruling: 帯は、最後に取れた時刻の欄が日時として読めない 1 件を飛ばす — 「まだ一度も取れていません」と読み替えると嘘になる（CH35 の帯の扱いと同じ） — 間違っていたときの費用: サーバが壊れた時刻を返す間、画面の帯だけが黙る（携帯と PC の通知は別の道）
- Ruling: Task 8 の試験 `ch39_win_`（2 本）を Task 11 で書いた — Task 8 は「CI の担当」で実装の席が起きず試験が無いままで、11.3 の Scenario の検査が通らず CI も閉じられないため。8.1 の `[x]` は CI に任せる — 間違っていた場合の費用は試験の置き直しだけ
- Ruling: `tools/check-no-push-relay.sh` は指定の 3 ファイルに加えて携帯の解決済みの依存のロックとルートの build.gradle.kts も見て、CI の rust の job に 1 行足した — 推移的な依存に中継の部品が入っても落とすため — 誤検知なら一覧か対象を削るだけ

## Task

11 Task のうち、埋めた Task は 10 本（Task 1, Task 2, Task 3, Task 4, Task 5, Task 6, Task 7, Task 9, Task 10, Task 11）。

残した項目:
- Task 8 の 8.1（CI の担当（この host では走らせられない検証））: 8.1 種類 `backup_stale` を返す試験のサーバに対して収集アプリの通知の処理（`ServerAlertPoller` と本物の `toast.rs`）を走らせ、Windows の通知の履歴に札 `backup` の 1 件があり、札 `outage` の通知と別であること、2 回目（同じ異常）の差し替えが `SuppressPopup` 付きで履歴の中身だけが変わることを見る。終わりに通知を消す。
- 12.1（人間の確認待ち（確認バッチが持つ））: 12.1 本人の携帯と PC で（この change を含む組み立てのサーバと収集アプリで）: サーバのバックアップの置き場を一時的に書けなくして（または選んだ置き場のドライブを外して）50 時間を超えて置くと、携帯と PC に音つきの通知が 1 通ずつ出て、ロック画面と通知の一覧に出る文面が種類の文言と日時だけである。置き場を戻して次の回が取れると、通知が黙って消える。

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_record_ && test "$(cargo test -p ashiato-server ch39_record_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` → rc=0（PASS・head 768eb17）
- 1.2 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_progress_ && test "$(cargo test -p ashiato-server ch39_progress_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` → rc=0（PASS・head 6401f55）
- 1.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ && test "$(cargo test -p ashiato-server st30_ -- --list 2>/dev/null | grep -c ": test$")" -ge 250'` → rc=0（PASS・head 768eb17）
- 1.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch30_ && test "$(cargo test -p ashiato-server ch30_ -- --list 2>/dev/null | grep -c ": test$")" -ge 77'` → rc=0（PASS・head 768eb17）
- 2.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server --lib ch39_judge_ && test "$(cargo test -p ashiato-server --lib ch39_judge_ -- --list 2>/dev/null | grep -c ": test$")" -ge 22'` → rc=0（PASS・head 60ab0d5）
- 3.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_ledger_ && test "$(cargo test -p ashiato-server ch39_ledger_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` → rc=0（PASS・head db9a0e4）
- 3.1 `tools/check-migrations.sh` → rc=0（PASS・head db9a0e4）
- 3.1 `scripts/quiet-run immutable -- tools/check-immutable.sh` → rc=0（PASS・head db9a0e4）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_api_ && test "$(cargo test -p ashiato-server ch39_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 14'` → rc=0（PASS・head db9a0e4）
- 4.1 `./tools/check-openapi.sh` → rc=0（PASS・head db9a0e4）
- 4.2 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_api_fixture_ && test "$(cargo test -p ashiato-server ch39_api_fixture_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` → rc=0（PASS・head 7ffd9e3）
- 4.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st44_ && test "$(cargo test -p ashiato-server st44_ -- --list 2>/dev/null | grep -c ": test$")" -ge 24'` → rc=0（PASS・head 7ffd9e3）
- 4.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_api_ && test "$(cargo test -p ashiato-server ch35_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` → rc=0（PASS・head 7ffd9e3）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_export_ && test "$(cargo test -p ashiato-server ch39_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` → rc=0（PASS・head 64f210a）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server export_view_columns_ && test "$(cargo test -p ashiato-server export_view_columns_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` → rc=0（PASS・head 64f210a）
- 6.1 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch39_notice_ && test "$(cargo test -p ashiato-collector-windows --lib ch39_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 19'` → rc=0（PASS・head 8e84f1e）
- 7.1 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch39_pc_poll_ && test "$(cargo test -p ashiato-collector-windows --lib ch39_pc_poll_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` → rc=0（PASS・head 5b7c489）
- 7.2 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch39_watch_ && test "$(cargo test -p ashiato-collector-windows --lib ch39_watch_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` → rc=0（PASS・head be58566）
- 7.2 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_watch_run_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_watch_run_ -- --list 2>/dev/null | grep -c ": test$")" -ge 13'` → rc=0（PASS・head be58566）
- 7.3 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_ -- --list 2>/dev/null | grep -c ": test$")" -ge 90'` → rc=1（FAIL・head 44c88d0）
- 7.3 `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib st56_ && test "$(cargo test -p ashiato-collector-windows --lib st56_ -- --list 2>/dev/null | grep -c ": test$")" -ge 68'` → rc=0（PASS・head be58566）
- 7.3 `./openspec/changes/ch39-notify-server-anomalies/check-ch35-unchanged.sh` → rc=0（PASS・head be58566）
- 9.1 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch39ServerAlertNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch39ServerAlertNoticeTest*.xml | grep -c "<testcase ")" -ge 23'` → rc=0（PASS・head 1d50bbc）
- 9.2 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch39ServerAlertServiceTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch39ServerAlertServiceTest*.xml | grep -c "<testcase ")" -ge 4'` → rc=0（PASS・head 1d50bbc）
- 9.3 `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30StorageNoticeTest*" --tests "*Ch35OutageReasonTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30StorageNoticeTest*.xml collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch35OutageReasonTest*.xml | grep -c "<testcase ")" -ge 22'` → rc=0（PASS・head 1d50bbc）
- 10.1 `bash -o pipefail -c 'cd web && npx vitest run src/__tests__/server-alert-band.test.tsx 2>&1 | tee "$TMPDIR/vt.log" && grep -Eq "Tests +[1-9][0-9]* passed" "$TMPDIR/vt.log"'` → rc=0（PASS・head c805ad8）
- 10.2 `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/ch39-server-alert-band.spec.ts 2>&1 | tee "$TMPDIR/et.log" && test "$(grep -Eo "[0-9]+ passed" "$TMPDIR/et.log" | tail -1 | cut -d" " -f1)" -ge 8'` → rc=0（PASS・head c805ad8）
- 10.3 `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/ch35-outage-band.spec.ts 2>&1 | tee "$TMPDIR/et35.log" && test "$(grep -Eo "[0-9]+ passed" "$TMPDIR/et35.log" | tail -1 | cut -d" " -f1)" -ge 9'` → rc=0（PASS・head c805ad8）
- 11.1 `scripts/quiet-run smoke -- tools/smoke.sh` → rc=0（PASS・head a39df4b）
- 11.1 `tools/check-no-push-relay.sh` → rc=0（PASS・head a39df4b）
- 11.2 `bash -c 'grep -q "server-alerts" docs/handoff/ST31.md && grep -q "server-alerts" docs/handoff/ST10.md && grep -q "CH39" docs/handoff/ST32.md'` → rc=0（PASS・head a39df4b）
- 11.3 `python3 scripts/check_scenarios.py . ch39-notify-server-anomalies` → rc=0（PASS・head a39df4b）
- 11.3 `scripts/quiet-run clippy -- cargo clippy --workspace --all-targets -- -D warnings` → rc=0（PASS・head a39df4b）
- 11.3 `./tools/check-openapi.sh` → rc=0（PASS・head a39df4b）
- 11.3 `tools/check-log-private.sh` → rc=0（PASS・head a39df4b）
- 11.3 `tools/check-migrations.sh` → rc=0（PASS・head a39df4b）
- 11.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_ && test "$(cargo test -p ashiato-server ch39_ -- --list 2>/dev/null | grep -c ": test$")" -ge 63'` → rc=0（PASS・head a39df4b）
- 11.3 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_ && test "$(cargo test -p ashiato-server st14_ -- --list 2>/dev/null | grep -c ": test$")" -ge 103'` → rc=0（PASS・head a39df4b）

## レビュー（`review/code.md`）

- 指摘 29 件（escalated 1・fixed 27・rejected 1）
- 処置の re-review: 8 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
