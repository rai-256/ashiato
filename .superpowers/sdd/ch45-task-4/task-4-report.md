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
