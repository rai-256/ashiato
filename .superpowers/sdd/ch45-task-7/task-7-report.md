# Task 7 実装報告

## 実装内容

- `backup/alert.rs` に拠点内・拠点外の入切異常、7 日後の `_long` 変化、拠点内停止時の `offsite_no_source`、`controls.json` 読み取り不能時の `backup_unreadable` を追加した。
- 入切中は `backup_stale` / `backup_chosen_unavailable` を返さず、`off_since` から数え、最後の成功時刻を返さないようにした。
- `/server-alerts` で `controls.json` と拠点外状態を読み、領域 `backup` / `offsite` を台帳へ保存するようにした。`ASHIATO_BACKUP=off` は従来どおり無異常。
- `/backup-status` に `local` と拡張した `offsite` の状態欄を追加し、次回予定・実行中・保持だけの回などを返すようにした。
- `docs/openapi.json` を再生成した。

## テスト

- RED: `scripts/quiet-run red -- cargo test -p ashiato-server ch45_alert_` — 未実装の `AlertControls` / 判定関数が無く、期待どおりコンパイル失敗。
- GREEN: `scripts/quiet-run final-test -- cargo test -p ashiato-server ch45_alert_` — 18 本成功。
- `scripts/quiet-run api2 -- cargo test -p ashiato-server --lib ch39_api_` — 21 本成功。
- `scripts/quiet-run ledger -- cargo test -p ashiato-server --lib ch39_ledger_` — 11 本成功。
- `scripts/quiet-run verify-openapi -- ./tools/check-openapi.sh` — PASS。

全体の `cargo test -p ashiato-server --lib` は、Task 外の ST44/ST31 のテスト用資材・restic 初期化に起因する失敗が発生した。Task 7 の対象テストと CH39 の互換テストは成功している。

## 変更ファイル

- `crates/server/src/backup/alert.rs`
- `crates/server/src/backup/now.rs`
- `crates/server/src/backup/status.rs`
- `crates/server/src/lib.rs`
- `crates/server/src/server_alert_store.rs`
- `docs/openapi.json`

## 自己レビュー

Task の範囲に限定した。既存の CH39 の判定・台帳テストは書き換えていない。全体テストの環境依存失敗は未解消の concern として残る。

## Task gate 証跡（追補）

- `scripts/verify-run 7.1` — 7.1 の `ch45_alert_`（16 本以上）と `./tools/check-openapi.sh` の両方が PASS。
- `scripts/verify-run 7.2` — `ch39_judge_` 24 本と `ch39_ledger_`（8 本以上）が PASS。
- 証跡は `openspec/changes/ch45-backup-controls-web/evidence.jsonl` に記録した。

## Fix round 1 report

### 修正内容

- F1/F2: 担保する Scenario 印を API/状態の試験側へ移し、部分的な純粋関数試験に付いていた印を除いた。
- F3: 入れ直した時刻を判定へ渡し、再有効化から 50 時間を数えるようにした。
- F4: 7 日ちょうどは短い種類、1 分後から `_long` にする境界へ修正した。
- F5/F6: 拠点内の判定と拠点外の判定を独立して組み立て、同時に返せるようにした。
- F7: 台帳の close を領域引数で行い、`backup` と `offsite` を別々に閉じるようにした。
- F8: 拠点内を切っている間は `next_due` を `null` にした。
- F9: 保持だけの回を時刻・削除数・理由の応答型へ変更し、拠点外にも削除数・理由を状態記録して返すようにした。
- F10: `backup::place::DriveView` を `BackupDriveView` schema として分離し、OpenAPI を再生成した。

### TDD Evidence

- RED: `scripts/quiet-run ch45-alert-red -- cargo test -p ashiato-server ch45_alert_` — 7 日ちょうどを `_long` とする既存期待、および拠点外停止時に stale を抑止する既存期待が失敗し、境界・領域分離の欠陥を確認した。
- GREEN: `scripts/quiet-run ch45-final-focused -- cargo test -p ashiato-server --lib ch45_alert_` — 19/19 passing。
- `scripts/verify-run 7.1` — PASS（`ch45_alert_` の件数条件、OpenAPI）。
- `scripts/verify-run 7.2` — PASS（`ch39_judge_` 24 本、`ch39_ledger_` 件数条件）。
- 全体 `cargo test -p ashiato-server --lib` は ST44/ST31 の既存テスト資材・rest-server 環境不足で失敗。Task 7 の focused test と正式 verify-run は PASS。

### 変更ファイル

`crates/server/src/backup/alert.rs`, `crates/server/src/backup/place.rs`, `crates/server/src/backup/status.rs`, `crates/server/src/ch39_api_tests.rs`, `crates/server/src/lib.rs`, `crates/server/src/offsite/retention.rs`, `crates/server/src/offsite/sender.rs`, `crates/server/src/offsite/status.rs`, `crates/server/src/server_alert_store.rs`, `crates/server/src/st30_tests.rs`, `docs/openapi.json`, `openspec/changes/ch45-backup-controls-web/evidence.jsonl`

### 自己レビュー

Task 7 の指摘 F1〜F10 に限定して修正した。OpenAPI と evidence は修正後の木で再生成・再検証済み。
