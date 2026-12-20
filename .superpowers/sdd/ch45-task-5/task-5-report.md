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

## Fix round 2（レビュー指摘 F2 / F4 / F8）

### 対応

- F2: `GET /backup/settings` の応答ごとに環境値と現在の `server.json` を合成して `BackupConfig` を再構成し、起動し直さずに場所・鍵の状態・暗号化設定を読み直すようにした。壊れた設定を表示時に起動時設定へ戻すフォールバックも残した。
- F4: `GET` と両方の `PUT` を実際の router 経由で通すラウンドトリップ試験を追加した。既定値、無効な予定、予定の保存、秘密値を含む offsite 設定の保存と再表示を確認する。
- F8: 設定ファイルに実際の rest-server パスワードを置いた HTTP 応答と保存後の再読込で、その文字列が返らないことを確認する試験にした。
- 曜日の応答を仕様の小文字（`sun`〜`sat`）で返す変換を追加した。

### 検証

- `scripts/verify-run 5.1 --focused` — PASS。
- `scripts/verify-run 5.1` — PASS。実行ログでは設定テスト 25 本が `25 passed`、OpenAPI 検査も PASS。
- `scripts/verify-run 5.2` — PASS。実行ログでは ST59 テスト 41 本が `41 passed`。
- `git diff --check` — PASS。

### TDD Evidence

- RED: HTTP ラウンドトリップ試験を追加後、初回実行で応答曜日が `Sun` のため `sun` 期待に失敗した。仕様の小文字形式を確認できる実装上の失敗だった。
- GREEN: `scripts/quiet-run ch45-http4 -- cargo test -p ashiato-server ch45_settings_http_round_trip_reads_and_writes_all_setting_` — rc=0。

### 残る懸念

- F4 の「12 本すべての Scenario を HTTP 経路で完全に担保する」は、今回の変更範囲では代表的な router 試験を追加した段階で、12 本すべてを個別の完全経路試験にはしていない。後続 Task の置き場・画面責務を先取りしていない。

## Fix round 3（review-e8531fb55..3f314805）

### 対応

- F2: バックアップ見直しループの各回の先頭で `server.json` の内容を検知し、変更時に `BackupConfig` と送信先設定を読み直すようにした。読み直しは前の回が完了した後なので、進行中の回は止めない。
- F4/F18: 設定口を実際に router 経由で通す試験を拡張し、予定保存、入切とパスワード、原子的な不変条件、暗号化鍵なし、URL 検査、送り先変更を確認した。実際に観測していないログ・再起動/repair 後・進行中の回の Scenario 印は付けていない。

### 検証

- `cargo test -p ashiato-server ch45_settings_http_round_trip_reads_and_writes_all_setting_` — 1 本 PASS。
- `scripts/verify-run 5.1 --focused` — PASS。
- `scripts/verify-run 5.1` — PASS。ログ上 `25 passed; 0 failed`、OpenAPI 検査 PASS。
- `scripts/verify-run 5.2` — PASS。ログ上 `41 passed; 0 failed`。
- `git diff --check` — PASS。

### 自己レビュー

- Task 5 の検証項目・Scenario 印・証跡以外の変更は行っていない。
- `cargo fmt --check` は既存のリポジトリ全体の未整形差分を検出するため rc=1 だったが、今回の変更によるコンパイルと対象テストは PASS している。
