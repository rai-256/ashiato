# Task 5 実装報告

## 実装したこと

- `GET /backup/settings`、`PUT /backup/settings/local`、`PUT /backup/settings/offsite` を追加した。
- `server.json` の鍵集合を原子的に置き換える `replace_settings_at` を追加し、既存の他の鍵を保持するようにした。
- `controls.json` の予定・入切を API から更新できるようにし、予定値・URL・開発形の検査、パスワード再照合、秘密値を応答・ログへ出さない処理を追加した。
- `settings_changed` ログには変更した項目名だけを残すようにした。
- `Frequency` の JSON 名を仕様の `every_12h` / `every_6h` に合わせた。
- OpenAPI を再生成した。

## テスト

- `scripts/verify-run 5.1` — PASS（`ch45_settings_` 20 本、OpenAPI 検査 PASS）
- `scripts/verify-run 5.2` — PASS（`st59_` 41 本）
- `scripts/quiet-run server-full -- cargo test -p ashiato-server` — FAIL
  - 既存 `drops_tests::drops_api_idempotent` の PostgreSQL deadlock
  - ST31 の rest-server 環境変数未設定（`ASHIATO_TEST_RESTIC` / ST31 rest-server）による既存テスト群の失敗
  - 新規 `ch45_settings_` は全体実行中も通過

## TDD Evidence

- RED: `cargo test -p ashiato-server ch45_settings_replaces_a_set_of_allowed_keys_atomically -- --exact`。`replace_settings_at` が未実装でコンパイル失敗した。
- GREEN: `scripts/quiet-run ch45-final -- bash -c 'cargo test -p ashiato-server ch45_settings_ && test "$(cargo test -p ashiato-server ch45_settings_ -- --list 2>/dev/null | grep -c ": test$")" -ge 19'`。20 本 PASS。

## 変更ファイル

- `crates/server/src/backup/settings.rs`
- `crates/server/src/ch45_settings_tests.rs`
- `crates/server/src/backup/mod.rs`
- `crates/server/src/backup/plan.rs`
- `crates/server/src/lib.rs`
- `crates/server/src/service.rs`
- `docs/openapi.json`
- `openspec/changes/ch45-backup-controls-web/evidence.jsonl`

## 自己レビュー

- `git diff --check` は PASS。
- `./tools/check-log-private.sh` は PASS（設定項目名は許可済みの `field` として記録）。
- 秘密の実値を API 応答・設定変更ログへ含めていない。
- 全体テストの失敗は今回の設定 API ではなく、既存の DB 並行実行と ST31 外部環境の不足によるものと確認した。
