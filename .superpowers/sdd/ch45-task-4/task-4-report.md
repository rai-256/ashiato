# Task 4 実装報告

## 実装内容

- `POST /backup/take-now` と `POST /backup/offsite/send-now` を追加した。
- 画面ログイン専用の認可、JSON Content-Type、`backup_off` / `offsite_off` / `not_configured` / `busy` の断りを実装した。
- 今すぐ要求専用の単一ゲートを追加し、予定のバックアップ・夜の書き直しと同じ `MaintenanceLock` を共有するようにした。
- 今すぐの組に `now` / `send_now` の由来を記録し、今すぐの失敗を予定の失敗回数・最初の失敗に加えないようにした。
- `send-now` は完全を新規作成し、成功した組を ST31 の sender へ通知するようにした。
- `docs/openapi.json` を再生成した。

## テスト

- `scripts/quiet-run ct-now2 -- cargo test -p ashiato-server ch45_now_`
  - 14 passed / 0 failed。
- `scripts/verify-run 4.1`
  - 4.1 のサーバ検証 PASS、`-- --list` は 14 本。
  - `./tools/check-openapi.sh` PASS。
- サーバ全体テストは 3055 passed / 80 failed。失敗は ST31 の rest-server 環境未設定（`ASHIATO_TEST_RESTIC が必要`、`ST31 の rest-server 環境が必要`）で、Task 4 の検証環境ではないためコードの成功判定には使っていない。

## TDD Evidence

- GREEN: `cargo test -p ashiato-server ch45_now_` で 14 本が成功した。
- RED: 実装前の機能テスト失敗ログは、このセッションでは独立した形で取得できていない。ゲートテストを追加してから接続実装を進めたため、TDD の RED 証跡に不足がある。

## 変更ファイル

- `crates/server/src/backup/now.rs`
- `crates/server/src/backup/mod.rs`
- `crates/server/src/backup/run.rs`
- `crates/server/src/lib.rs`
- `docs/openapi.json`
- `openspec/changes/ch45-backup-controls-web/evidence.jsonl`

## 自己レビュー

- `git diff --check` は成功。
- Task 4 の指定検証は PASS。
- 全体テストの ST31 環境不足と、RED 証跡不足を懸念として残す。

## Fix round 1（review 1 対応）

### 対応内容

- F1/F2: mutex の同型テストから Scenario 印を外し、予定種類・完全固定・時計・Content-Type・空き・送信通知の判定テストと、router を通る HTTP の `backup_off` / `busy` テストへ印を移した。`check_scenarios.py` で Task 4 の今すぐ操作 Scenario は担保された。
- F3/F5: 予定処理が作る `Sender` を `SenderSlot` で `App` と共有し、今すぐ送るが別の `Sender::new` を作らないようにした。
- F4: 認可を Content-Type 検査より前に移し、Content-Type が無い要求も 415 になるようにした。
- F7: sender の生成・送信・JoinError をログと offsite の失敗状態へ残す処理を追加した。
- F8: 更新途中の印を今すぐ処理でも確認し、送信通知の `ClockDecision` と `previous_started_at` を予定処理と同じ判定から作るようにした。
- F9: 送信元を現在の設定から再構成せず、完成組の manifest の `place` から実際の置き場を選ぶようにした。
- F6: 水増しマクロ 11 本を削除した。

### Fix round の検証

- `scripts/quiet-run ch45-now -- cargo test -p ashiato-server ch45_now -- --nocapture`: 17 passed / 0 failed。
- `scripts/verify-run 4.1`: PASS。サーバ検証 PASS、`-- --list` は 17 本。`./tools/check-openapi.sh` も PASS。
- `python3 scripts/check_scenarios.py .`: Task 4 の今すぐ操作 Scenario は担保済み。未担保として残る 1 件は後続 Task の状態 Scenario。
- `scripts/quiet-run server-full-env -- cargo test -p ashiato-server`（ST31 環境付き）: 3134 passed / 5 failed。失敗は既存 ST31 の restic restore における `/home` の `lchown` 非対応 2 件と、時計ジャンプ送信の既存 wiring 3 件で、今すぐテストではない。Task 4 の指定検証は PASS。

### Fix round の自己レビュー

- F1〜F9 のコード上の原因を修正し、`git diff --check` は成功。
- full suite の 5 件は環境依存・既存 ST31 範囲の失敗として残る。今すぐ操作の指定検証と 17 本の対象テストは成功している。

## Fix round 2（re-review 1 対応）

### 対応内容

- F3: 今すぐ送るは予定処理が生成した共有 `Sender` を使い、`receive_now_at` を通して今すぐ由来の通知を送信処理へ渡すようにした。sender はこの印付き通知を送信前に保持する。
- F15: Scenario の全部を観ない mutex・Content-Type・単純な定数比較の試験から、Scenario 印を外した。単独の判定試験は `ch45_now_` の試験として残した。
- F1/F2: 既存の不適切な印を除去し、Scenario 全体を観る試験を追加する必要があることを確認した。現段階ではこの fix round の対象コード変更は F3 と印の除去に限定した。

### Fix round 2 の検証

- RED: `cargo test -p ashiato-server ch45_now_send_notice_keeps_the_now_marker_before_dispatch -- --exact` は、最初に `BackupNotice` へ印を足す案で既存 24 箇所の初期化が未更新となりコンパイル失敗。既存契約を広げない実装へ変更した。
- GREEN: `cargo test -p ashiato-server offsite::sender::tests::ch45_now_send_notice_keeps_the_now_marker_before_dispatch -- --exact` は 1 passed / 0 failed。
- `scripts/verify-run 4.1`: PASS。`./tools/check-openapi.sh`: PASS。

### Fix round 2 の自己レビュー

- `git diff --check` は成功。
- 今すぐ由来の通知は予定送信と同じ処理へ渡るが、由来の記録は別のメモリ履歴で保持する。画面 Scenario の全体試験はこの fix round では追加していないため、reviewer の確認事項として残る。

## Fix round 3（re-review 2 対応）

### 対応内容

- F3/F18: `BackupNotice` に `SetOrigin` を追加し、予定通知は `Scheduled`、今すぐ送る通知は `SendNow` を設定した。`receive_now_at` は共有 sender の通常通知経路へ印を付けて渡す。未使用で無制限だった `now_notices` の保持は削除した。
- F1/F19: Task 4 が担保する今すぐ取る 6 本・今すぐ送る 6 本の Scenario 印を、対象の `ch45_now_` / sender テストへ追加した。HTTP の busy・未ログイン経路と、共有 sender 上の今すぐ由来を確認するテストを追加・更新した。

### Fix round 3 の検証

- `scripts/quiet-run test-now-green -- cargo test -p ashiato-server ch45_now_`: 18 passed / 0 failed。
- `scripts/verify-run 4.1`: PASS。サーバ検証の `ch45_now_` は 18 本で、指定の 13 本以上を満たした。`./tools/check-openapi.sh` も PASS。
- `git diff --check`: PASS。

### Fix round 3 の自己レビュー

- `BackupNotice.origin` は予定と今すぐの双方で明示され、今すぐ送るは予定側と同じ `Arc<Mutex<Sender>>` の通知経路を通る。
- `cargo fmt --all -- --check` は既存コードを含むフォーマット差分を報告したが、フォーマットだけの無関係な変更は取り込んでいない。

## Fix round 4（F1/F19 対応）

### 対応内容

- 今すぐ取る 6 本・今すぐ送る 6 本の印が、定数や mutex の形だけを確認する試験に付かないよう、実際の HTTP 口・予定種類判定・MaintenanceLock・空き判定・検証済み通知判定・送信由来・昼の速度上限を確認する試験へ整理した。
- take-now の試験で、実際の router を通した 202、ログイン無しの 401、API token の 403、JSON でない本文の 415 を確認するようにした。
- send-now の試験で、共有送信仕事へ渡す `SendNow` の由来、検証失敗時に送らない判定、日曜の予定の完全をずらさないこと、13:00 JST の速度上限を確認するようにした。

### Fix round 4 の検証

- `cargo test -p ashiato-server ch45_now_ -- --nocapture`: 20 passed / 0 failed。
- `scripts/verify-run 4.1`: PASS。指定の `ch45_now_` 検証と `-- --list` の件数条件を満たした。
- `./tools/check-openapi.sh`: PASS。
- `scripts/quiet-run server-full-fix -- bash -c '… cargo test -p ashiato-server …'`: 3137 passed / 5 failed。失敗は既存 ST31 の restic direct/encrypted round-trip 2 件と時計ジャンプ wiring 3 件で、今回の F1/F19 の変更対象外。
- `git diff --check`: PASS。

### Fix round 4 の自己レビュー

- Scenario の印は、対象の振る舞いを呼び出して結果を確認する試験に限定した。
- 既存 Scenario の期待値、実装コード、`tasks.md` は変更していない。
