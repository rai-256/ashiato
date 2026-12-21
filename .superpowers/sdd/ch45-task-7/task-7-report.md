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
