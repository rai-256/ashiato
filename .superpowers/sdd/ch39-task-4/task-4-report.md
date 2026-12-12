# Task 4 修正ラウンド報告

## 実装

- `GET /server-alerts` の API 試験を、構造体や fixture だけを見る試験から、router・実 DB・認証を通る試験へ置き換えた。
- 収集アプリ資格情報の 200、画面ログインの 200、衛星資格情報の 403、資格情報なしの 401、公開応答の秘匿性を endpoint で確認する試験を追加した。
- `backup::alert` の判定と handler が同じ時刻規則を共有する helper を追加した。未来の成功時刻を除外し、選択置き場の成功時刻も同じ規則で応答へ載せる。handler 側の別計算を削除した。
- 空の応答形を返す本体専用テスト helper `backup_alert_response_shape` を削除した。
- fixture 5 件を `ServerAlertsResponse` として読み、未知の domain/kind を受け入れる契約を確認する試験を残した。

## 検証

- `scripts/verify-run 4.1`: PASS（API 試験、OpenAPI）
- `scripts/verify-run 4.2`: PASS（fixture 試験 5 本以上）
- `scripts/verify-run 4.3`: PASS（ST44、CH35）
- focused `cargo test -p ashiato-server ch39_api_`: 16 passed
- `./tools/check-openapi.sh`: PASS
- `cargo test -p ashiato-server`: FAIL。Task 4 と無関係な既存試験の失敗（`ch34_body_over_limit_is_413_and_stores_nothing` と export 系多数）があり、Task 4 の `ch39_api_`・fixture・ST44・CH35 は PASS。詳細ログ: `.superpowers/sdd/logs/20261212-181140-server-all.log`

## TDD evidence

- RED: レビューで示された旧 `ch39_api_tests.rs` は endpoint を一度も呼ばず、handler を壊しても通る状態だった。修正前の実装欠陥をこの構造で確認した。
- GREEN: `scripts/verify-run 4.1` と `4.2` が PASS。router 経由の `ch39_api_` は 16/16、fixture は 5/5。

## 変更ファイル

- `crates/server/src/ch39_api_tests.rs`
- `crates/server/src/backup/alert.rs`
- `crates/server/src/lib.rs`
- `openspec/changes/ch39-notify-server-anomalies/evidence.jsonl`

## 自己レビュー

- F1 の Scenario 試験は全て `/server-alerts` router を通る。
- 認証エラーの本文は JSON とは限らないため、試験補助は本文形式に依存しない。
- 全体試験の失敗は本変更箇所以外で、Task 4 の検証結果とは分離して記録した。

## 修正ラウンド 2（F1〜F3）

- F1: `ch39_api_` の Scenario 試験を、実 DB・一時バックアップ設定・実 router の応答を通る形に修正した。pending、認証、台帳非書き込み、秘匿性、`/backup-status` の認可も実応答で確認する。
- F2: 4 状態の fixture 試験を endpoint 応答との公開形比較に変更した。選択置き場ケースは実際の `ChosenPlace` と `place_success` を設定して比較する。
- F3: 判定結果に `last_success_at` を含め、`server_alert_store` 経由で handler へ渡すようにした。handler の別計算を削除し、未来の時刻を除外する判定規則を一箇所に統合した。

検証:

- `scripts/quiet-run ch39-api -- cargo test -p ashiato-server ch39_api_`: 20 passed
- `scripts/quiet-run ch39-all -- cargo test -p ashiato-server ch39_`: 68 passed
- `scripts/verify-run 4.1`: PASS（API・OpenAPI）
- `scripts/verify-run 4.2`: PASS（fixture 5 本）
- `scripts/verify-run 4.3`: PASS（ST44・CH35）

## 修正ラウンド 3（F1/F2）

- F1: 14 本の Scenario 試験を実 router の `GET /server-alerts` 呼び出しに揃え、認証結果、pending 時の `alerts` 欄の不存在、種類・時刻・識別子の継続/再開、秘匿値、台帳非書き込み、`/backup-status` の 403 を具体的に検証した。状態遷移試験は UUID 付き `user_id` で台帳を隔離した。
- F2: stale・stale-never・chosen-unavailable・unreadable の各 fixture 試験が対応するバックアップ状態を構成し、実 endpoint 応答の公開形（鍵・領域・種類・成功時刻の有無）と比較するようにした。

検証:

- `cargo test -p ashiato-server 'ch39_api_tests::ch39_api_'`: 20 passed
- `scripts/verify-run 4.1`: PASS（API・OpenAPI）
- `scripts/verify-run 4.2`: PASS（fixture 5 本）
- `scripts/verify-run 4.3`: PASS（ST44・CH35）
- `scripts/quiet-run server-all -- cargo test -p ashiato-server`: FAIL（rc=101）。`ch34_body_over_limit_is_413_and_stores_nothing` と export 系など既存試験の失敗。ch39 API 試験は通過。ログ: `.superpowers/sdd/logs/20261212-185344-server-all.log`

自己レビュー:

- Scenario 試験の endpoint 呼び出しを確認し、構造体だけを検証する空の試験を残していない。
- fixture 比較は時刻・識別子を除外する一方、応答の公開契約に関わる `status`、`domain`、`kind`、`last_success_at` の形を比較している。
- 変更は `crates/server/src/ch39_api_tests.rs` と verify-run が更新した `evidence.jsonl` に限定した。

## 修正ラウンド 4（F1/F2）

- F1: 漏洩試験に実際の選択置き場・`last_failure`・秘匿値を設定した。unreadable は UUID と device_id 付きで 2 回 endpoint を呼び、最初の問い合わせ時刻が台帳由来で維持されることを確認する。復旧試験は壊れた記録の後に実際の `manifest.json` を置き、目録の時刻から `backup_stale` を数えることと `last_success_at` を確認する。
- F2: fixture 比較を最上位の応答全体に変更し、`status`・`alerts` の鍵、`domain`・`kind`、`last_success_at` の null / 非 null 形を保持したまま、識別子と時刻の値だけを動的値として正規化した。全 fixture の endpoint 問い合わせに user_id と device_id を付けた。

検証:

- `cargo test -p ashiato-server --lib 'ch39_api_tests::ch39_api_'`: 20 passed
- `cargo test -p ashiato-server --lib 'ch39_api_fixture_'`: 6 passed
- `scripts/verify-run 4.1`: PASS（OpenAPI を含む）
- `scripts/verify-run 4.2`: PASS
- `scripts/verify-run 4.3`: PASS
- `scripts/quiet-run server-all -- cargo test -p ashiato-server`: FAIL（rc=101）。Task 4 の ch39 API 試験は通過。既存の `export_component_version_tests`、`export_contract_version_tests`、`export_end_time_tests`、`export_file_tests` などが失敗。詳細ログ: `.superpowers/sdd/logs/20261212-191223-server-all.log`

自己レビュー:

- fixture 比較で時刻欄を削除せず、鍵と null / 非 null の形を比較している。
- endpoint を呼ばない構造体だけの Scenario 試験や、状態を構成しない unreadable/recovered 試験を残していない。
- `cargo fmt` が触れた既存の無関係な整形差分は戻し、変更は API 試験と証跡に限定した。

## 修正ラウンド 5（F10）

- F10: `ch39_api_response_does_not_expose_private_values` が JSON 全体の直列化文字列を検索していたため、応答を再帰的に走査し、JSON の文字列値そのものに `E:\\keep`・失敗理由・記録値が含まれないことを確かめるよう修正した。これにより JSON のバックスラッシュエスケープに依存せず、Scenario の置き場文字列を検証する。

検証:

- `scripts/quiet-run ch39-f10-red -- cargo test -p ashiato-server --lib ch39_api_response_does_not_expose_private_values`: PASS（1/1）
- `scripts/quiet-run ch39-api-f10 -- cargo test -p ashiato-server --lib 'ch39_api_'`: PASS（20/20）
- `scripts/verify-run 4.1`: PASS（API 検証・OpenAPI 検証）
- `scripts/quiet-run server-all-f10 -- cargo test -p ashiato-server`: FAIL（rc=101）。今回の `ch39_api_tests` は全件 PASS。失敗は `ch34_body_over_limit_is_413_and_stores_nothing`、`coverage::tests::states::started_on::migration_repairs_polluted_started_on`、export 系試験など既存の無関係なもの。詳細ログ: `.superpowers/sdd/logs/20261212-193136-server-all-f10.log`

自己レビュー:

- 本体コードは変更せず、F10 の検証方法だけを修正した。
- 配列・オブジェクトを再帰的に走査し、文字列以外の JSON 値は検査対象外にしている。
