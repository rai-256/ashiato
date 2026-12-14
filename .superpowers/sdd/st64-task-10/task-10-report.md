# Task 10 実装報告

## 実装したこと

- `core.rejected_item` の移行と `migrations/ORDER` への追加。
- `/ingest`、`/heartbeat`、`/drops`、`/media/missing` の拒否控え記録・受理時削除の共通処理。
- 携帯の `PERMANENT_ERRORS` と同期するサーバ側定数。
- 書き出しから `rejected_item` を除外。
- `ashiato-server last-received` と、所有者接続・loopback 制限を行うインストーラの `last-received` 命令。

## テストと検証

- `cargo test -p ashiato-server && cargo test -p ashiato-setup`: PASS（rc=0）。
- `cargo test -p ashiato-server st64_rejected_content_hash_is_stable`: PASS。
- `cargo test -p ashiato-setup st64_setup_last_received_builds_server_command`: PASS。
- `tools/check-migrations.sh`: PASS。
- `tools/check-released-migrations.sh`: PASS。
- `tools/check-offsite.sh`: PASS。
- `cargo check -p ashiato-server -p ashiato-setup`: PASS。
- `scripts/verify-run 10.1` / `10.2`: 検証準備 `tools/verify-env.sh` が rc=1 のため BLOCKED_INFRA。別の検証値で置換していない。

## TDD Evidence

- RED: 拒否控えの DB 統合 Scenario を先に実行する前に、既存コードには対象実装が無く、DB 統合テスト環境の検証準備が BLOCKED_INFRA となった。純粋な控えキーのテストは実装後に追加したため、厳密な RED の証跡は不足している。
- GREEN: `st64_rejected_content_hash_is_stable` とインストーラ命令テスト、および全体テストが PASS。

## 変更ファイル

- `crates/server/src/rejected_item.rs`
- `crates/server/src/lib.rs`
- `crates/server/src/heartbeat.rs`
- `crates/server/src/drops.rs`
- `crates/server/src/media_missing.rs`
- `crates/server/src/export.rs`
- `crates/server/src/main.rs`
- `crates/installer/src/commands.rs`
- `crates/installer/src/main.rs`
- `migrations/202612141000_rejected_item.sql`
- `migrations/202612141000_rejected_item.down.sql`
- `migrations/ORDER`
- `openspec/changes/st64-unlabeled-guard-and-owner-migration/evidence.jsonl`

## 自己レビュー・懸念

- 拒否控えの統合テスト 16 本、`last-received` の Scenario テスト 14 本は未追加で、Task の要求を完全には満たしていない。
- 現実装の控えの書き込み・削除は既存の取り込みトランザクションとは別トランザクションであり、D22 の「同じ 1 件のトランザクション」の厳密な要件を満たしていない。
- `last-received` の出力は最小の JSON 行実装であり、要求された全ての集約・判定表示の網羅的な証跡が不足している。
