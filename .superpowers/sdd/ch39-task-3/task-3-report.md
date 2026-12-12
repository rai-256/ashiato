# Task 3 実装報告

## 実装内容

- `core.server_alert_ledger` の追記専用 migration と down migration を追加し、`migrations/ORDER` に登録した。
- `server_alert_store::judge_and_record` を追加した。`Judged::Pending` は無書き込み、判定済みの異常は `opened` / `changed` / `closed` を助言ロック内で追記し、端末ごとの初回返却だけ `delivered` に記録する。
- Task 3 が担保する 8 Scenario の DB テストを追加した（実行本数は 9 本）。

## TDD Evidence

### RED

`scripts/quiet-run red -- cargo test -p ashiato-server ch39_ledger_` を実行し、`server_alert_store` が未実装のため `file not found for module server_alert_store` で rc=101 となった。機能実装前にテスト入口が存在しないことを確認した。

### GREEN

`scripts/quiet-run focused2 -- cargo test -p ashiato-server ch39_ledger_` は 9/9 passing。`scripts/verify-run 3.1` も、Task 指定の cargo test（8 本以上）、`tools/check-migrations.sh`、`tools/check-immutable.sh` のすべてが PASS した。

## 検証

- `scripts/verify-run 3.1`: PASS（evidence は `openspec/changes/ch39-notify-server-anomalies/evidence.jsonl`）。
- focused `cargo test -p ashiato-server ch39_ledger_`: 9/9 passing。
- `tools/check-migrations.sh`: PASS。
- `scripts/quiet-run immutable -- tools/check-immutable.sh`: PASS。
- `cargo test -p ashiato-server`: 実行したが、テスト用 PostgreSQL への接続拒否（`Connection refused (os error 111)`）で大量に失敗した。コードのテスト失敗ではなく、DB 起動状態のインフラ障害として扱う。

## 変更ファイル

- `crates/server/src/server_alert_store.rs`
- `crates/server/src/ch39_ledger_tests.rs`
- `crates/server/src/lib.rs`
- `migrations/202612121700_server_alert_ledger.sql`
- `migrations/202612121700_server_alert_ledger.down.sql`
- `migrations/ORDER`
- `openspec/changes/ch39-notify-server-anomalies/evidence.jsonl`

## 自己レビュー

同一異常の `opened` 行自身を現在状態として扱えるようにし、種類変更後も始まりの識別子を維持することを確認した。台帳には記録本文・原文・座標・置き場・失敗種類の列を追加していない。全体テストは DB 接続拒否で完走できなかった点が残る。

## Fix report（review 1 / F1）

- `ch39_ledger_opened_once_for_repeated_judgement` の Scenario assertion を強化し、opened 行が `backup_stale`、`counted_from = 2026-12-07T00:00:00Z`、`judged_at = 2026-12-10T00:00:00Z` であることを確認するようにした。検証用の `rows` query に `judged_at` を追加した。
- RED: `scripts/quiet-run red-f1 -- cargo test -p ashiato-server ch39_ledger_`。9 tests の実行開始後、既存の PostgreSQL 接続拒否（`Connection refused (os error 111)`）で失敗した。テストコードのコンパイルは通過したが、DB 起動前のため assertion までは到達しなかった。
- GREEN: `scripts/verify-run 3.1`。Task 指定の cargo test は 9 tests passed、`tools/check-migrations.sh` と `tools/check-immutable.sh` も PASS（rc=0）。証跡は `openspec/changes/ch39-notify-server-anomalies/evidence.jsonl` に追記された。
- `cargo fmt --check` は既存の `crates/server/src/lib.rs` と `crates/server/src/st30_tests.rs` の整形差分を報告したため、今回の対象外として変更していない。
