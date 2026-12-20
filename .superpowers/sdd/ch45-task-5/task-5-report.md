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

## Fix round 1（review-c129e7ad3..0d8a05e69fb9ad909012ecd3d120cf038c496335）

### 対応

- F1: `put_offsite` が `enabled` と `off_since` / `enabled_since` を `Controls` に適用してから保存するようにした。
- F2: 設定応答で `server.json` の現在値から選択場所と暗号鍵の指紋を読み直すようにした。設定ファイルで選択場所を外した場合は既定場所を返す。
- F3: 開発形の `not_changeable` を `place_unusable` / `invalid_url` より先に判定するようにした。
- F5: Scenario 印を純粋関数テストから外し、HTTP 入口の認証試験を `ch45_settings_tests.rs` に追加した。
- F6: JSON 構文エラーは 415 のまま、未知の欄・型の不正は 400 `invalid_schedule` とし、未知の欄を拒む OpenAPI を再生成した。
- F7: controls 書き込み失敗時は `server.json` の旧バイト列を同期・名前替えで復元するようにした。
- F8/F9: パスワード欄を応答へ含めないことを確認するテストを維持し、`controls.json` の読めない誤りを既定値で上書きせず `not_saved` にした。

### Fix round の検証

- `scripts/verify-run 5.1` — PASS。設定テスト 23 本、`-- --list` 20 本以上、OpenAPI 検査 PASS。
- `scripts/verify-run 5.2` — PASS。ST59 の検証 PASS、`-- --list` 10 本以上。
- `scripts/quiet-run server-full -- cargo test -p ashiato-server` — FAIL。`ASHIATO_TEST_RESTIC が必要`（`crates/server/src/offsite/retention.rs:612`）で ST31 の既存テスト群が失敗。今回の設定テストは PASS。
- `git diff --check` — PASS。

### 残る懸念

- レビュー F4 の「12 Scenario すべてを HTTP 経路で担保する」要求は、認証境界の HTTP 試験を追加したが、12 本すべての完全な経路試験まではこの fix round では追加できていない。後続 Task の画面・置き場の責務を先取りしないため、ここは DONE_WITH_CONCERNS とする。
