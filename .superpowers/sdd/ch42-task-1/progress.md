# Task 1 ledger

Ruling: 1.2 の初回全体実行は 249 件失敗（2533 passed / 4 ignored）。代表的な失敗は `st59_tests::st59_swap_replacement_keeps_limiter_and_replaces_api_token`、`st59_tests::st59_both_write_failure_returns_not_saved`、`stay_tests::day_view_erased_merges_adjacent_ranges_with_restorable_ids`。いずれも `crates/server/src/testdb.rs:580` の所有者接続で止まり、Connection reset、`ashiato_owner` の password authentication failed、対象 database 不存在が記録された。ch34 の 4 試験は初回・再実行とも成功した。実装対象外の DB 基盤の揺れとして、この change では直さず上流へ返す。

Ruling: code review R2 の再調査では、失敗ログの `HARNESS_RESET: testdb` はシェル全体の開始前に 1 回だけで、最初の `cargo test` は 2782 passed / 0 failed で完走した。249 件の失敗は続く 2 回目の途中で起き、`ch34_body_over_limit_is_413_and_stores_nothing` を含む ch34 の 4 試験は両回とも成功している。したがって reset がこの実行中に回の database を消した、または CH42 の `isolated()` が原因だと示す証跡は無い。回の database が外部から失われた事象はこの ledger に残すが、CH42 の範囲（ch34 の行数競合の除去）外であり、testdb の変更はこの凍結済み task には加えない。
