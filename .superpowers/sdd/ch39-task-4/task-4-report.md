# Task 4 実装報告

## 実装内容

- `GET /server-alerts` を追加し、API token / web session を認可、satellite は拒否するようにした。
- 起動・実行中の pending 判定では状態記録と台帳に触れず、ready のときだけ `spawn_blocking` で状態記録と manifest の最新時刻を読み、`alert::judge` と `server_alert_store::judge_and_record` を呼ぶようにした。
- `ServerAlertsResponse` / `ServerAlertItem` / `ServerAlertsStatus`、collector scope、OpenAPI と fixture 5 種を追加した。
- 新しい collector scope に合わせ、ST44 の allowlist 件数期待値を 11 に更新した。

## TDD Evidence

### RED

`cargo test -p ashiato-server ch39_api_response_has_ready_alert_shape -- --exact` を実行し、`super::backup_alert_response_shape` が未実装のため `no ... in the root` で失敗した。機能がまだ存在しないことによる期待どおりの RED である。

### GREEN

`scripts/quiet-run ch39-api -- cargo test -p ashiato-server ch39_api_` — rc=0、17 tests passed。

## 検証

- `scripts/verify-run 4.1` — PASS（API テスト件数・OpenAPI）。
- `scripts/verify-run 4.2` — PASS（fixture テスト件数）。
- `scripts/verify-run 4.3` — PASS（ST44・CH35 API）。
- `./tools/check-openapi.sh` — PASS。
- `scripts/quiet-run server-all-final -- cargo test -p ashiato-server` — FAIL。既存の大量テストが DB/環境依存で失敗し、Task 4 の対象テストは通過した。詳細は `.superpowers/sdd/logs/20261212-174408-server-all-final.log`。
- `python3 scripts/check_scenarios.py .` — 既存の下流 Task 分を含む 41 件の未担保で FAIL。今回追加した Task 4 の印は登録されている。

## 変更ファイル

- `crates/server/src/lib.rs`
- `crates/server/src/backup/run.rs`
- `crates/server/src/backup/status.rs`
- `crates/server/src/collector_scope.rs`
- `crates/server/src/collector_scope_tests.rs`
- `crates/server/src/ch39_api_tests.rs`
- `crates/server/tests/fixtures/server-alerts/ch39-*.json`
- `docs/openapi.json`

## 自己レビュー

Task 4 の API、pending 時の台帳非接触、非公開情報を応答に載せない形、OpenAPI、認可範囲、fixture 材料を確認した。全体テストの失敗は今回の対象テスト外の既存/環境依存失敗として懸念に残る。
