# Task 1 ledger

Ruling: 1.2 の初回全体実行は 249 件失敗（2533 passed / 4 ignored）。代表的な失敗は `st59_tests::st59_swap_replacement_keeps_limiter_and_replaces_api_token`、`st59_tests::st59_both_write_failure_returns_not_saved`、`stay_tests::day_view_erased_merges_adjacent_ranges_with_restorable_ids`。いずれも `crates/server/src/testdb.rs:580` の所有者接続で止まり、Connection reset、`ashiato_owner` の password authentication failed、対象 database 不存在が記録された。ch34 の 4 試験は初回・再実行とも成功した。実装対象外の DB 基盤の揺れとして、この change では直さず上流へ返す。
