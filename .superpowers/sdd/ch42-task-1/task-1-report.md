# Task 1 レポート

## 実装

`ch34_body_over_limit_is_413_and_stores_nothing` の database を `testdb::isolated()` に変更し、`db` をテスト終了まで保持するようにした。試験ごとの database で行数を数え、他の試験による揺れを避ける理由をコメントで残した。Scenario の印、本文サイズ、413 の assert、`core.event` の行数比較は変更していない。

## TDD Evidence

- RED: 指定の構造検査を変更前に実行し、`testdb::isolated()` が無いことで `AssertionError` になった。対象テストが共有 `testdb::pool()` を使っていたため、期待された失敗だった。
- GREEN: 同じ構造検査と `scripts/quiet-run ch34 -- cargo test -p ashiato-server --locked ch34_` を実行し、構造検査・対象 4 テスト以上の列挙・実行が成功した。

## 検証

- 対象 `ch34_`: PASS。4 テスト以上を列挙し、実行成功。
- server crate 全体の最初の連続実行: FAIL。`all-1` は PASS だったが、`all-2` は途中で回の database が無くなり、249 件が失敗した（exit 101）。詳細は Fix round 2。
- server crate 全体の再実行: PASS（`all-1` と `all-2` の連続 2 回、rc=0）。
- 整形・lint: PASS（`cargo fmt --all -- --check`、`cargo clippy -p ashiato-server --all-targets --locked -- -D warnings`）。
- 変更範囲検査: PASS。許可された `crates/server/src/ch34_tests.rs` のみ変更。

## 変更ファイル

- `crates/server/src/ch34_tests.rs`

## 自己レビュー

要求されたテストだけを変更し、隣の上限ちょうどのテストや製品コードには触れていない。`db` は `App` が使う pool の所有元としてスコープ内に保持され、panic 時も `TestDb` の Drop により片付く。

## 懸念

なし。

## Fix round 1

レビュー指摘 F1 に対応し、1.2 の初回全体実行が PASS だけではなかった事実を ledger に追記した。初回は 2786 件中 249 件失敗、2533 件成功、4 件 ignored で、代表的な失敗は `st59_tests::st59_swap_replacement_keeps_limiter_and_replaces_api_token`、`st59_tests::st59_both_write_failure_returns_not_saved`、`stay_tests::day_view_erased_merges_adjacent_ranges_with_restorable_ids`。失敗箇所は `crates/server/src/testdb.rs:580` の所有者接続で、Connection reset、`ashiato_owner` の password authentication failed、対象 database 不存在が記録されていた。ch34 の 4 試験は初回・再実行とも成功したため、この change の範囲では修正せず、DB 基盤の揺れとして上流へ返す旨を ledger に記録した。

### Fix verification

- 初回失敗の根拠: `.superpowers/sdd/logs/20261212-103707-evidence-1.2-0-827540-vl8vap2n3.log`（exit 101）。
- 再実行: `openspec/changes/ch42-fix-flaky-ch34-413-test/evidence.jsonl` の 1.2 PASS（exit 0）。
- 記録修正後の変更範囲検査: `scripts/verify-run 1.4` PASS（rc=0、20261212-112215-evidence-1.4-0-5b3458-vb9l8dcg9.log）。
- 変更は ledger と本レポートの記録に限定した。

## Fix round 2

レビュー指摘 F1/F2 に対応し、1.2 の初回失敗記録を CH42 の正しい ledger に置いた。初回は exit 101 で 249 件失敗（2533 passed / 4 ignored）。代表的な試験は `st59_tests::st59_swap_replacement_keeps_limiter_and_replaces_api_token`、`st59_tests::st59_both_write_failure_returns_not_saved`、`stay_tests::day_view_erased_merges_adjacent_ranges_with_restorable_ids`。失敗は `crates/server/src/testdb.rs:580` の所有者接続で、Connection reset、`ashiato_owner` の password authentication failed、対象 database 不存在が記録された。ch34 の 4 試験は初回・再実行とも成功し、DB 基盤の揺れとして上流へ返す旨を記録した。

誤った `.superpowers/sdd/st42-task-1/progress.md` は取り除き、ledger を `.superpowers/sdd/ch42-task-1/progress.md` へ移した。

### Fix verification

- 初回失敗の根拠: `.superpowers/sdd/logs/20261212-103707-evidence-1.2-0-827540-vl8vap2n3.log`（exit 101）。
- 再実行の根拠: `openspec/changes/ch42-fix-flaky-ch34-413-test/evidence.jsonl` の 1.2 PASS（exit 0）。
- 変更範囲の検証: `scripts/verify-run 1.4` PASS（rc=0、20261212-112447-evidence-1.4-0-5b3458-vb1cowk0n.log）。
