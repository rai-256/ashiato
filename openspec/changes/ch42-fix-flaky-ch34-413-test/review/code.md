<!-- 処置の判定: re-review -->

## /code-review（bc207e4..83346da）

見た: Claude Code の組み込みの `/code-review`（3 件）。写しは scripts/code_review_record.py

## R1. The report's 検証 section says the first full server run (`all-1`) passed (rc=0). The evidence says otherwise: the first 1.2 run exited 101 with 249 failures, and only a later rerun passed. The Fix rounds further down correct this, but the summary at the top was never changed, so the report contradicts itself and overstates the completion check. Fix: rewrite the 検証 lines to say the first 1.2 run failed (exit 101, 249 failures) and the rerun passed, or point them at the Fix round 2 section.
- 成果物: .superpowers/sdd/ch42-task-1/task-1-report.md:14
- 根拠: A reviewer or the merge gate reads the 検証 summary, sees two clean full runs, and accepts the flakiness fix as proven. In fact only one full run passed, and the first one failed with 249 tests.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.2 — task report の要約を、初回の all-1 PASS / all-2 249 件失敗（exit 101）と、その後の連続 2 回 PASS に直した。
- 判定: ADDRESSED（re-review 1 @badaafcef2260bb3a752bcebd08be197cc9b38c1）

## R2. The full `cargo test -p ashiato-server` run failed 249 tests at the owner-connection panic in `testdb::pool()`. The errors were Connection reset, password authentication failed for `ashiato_owner`, and a missing database. The change writes this off as DB infrastructure flakiness and does not fix it, so 1.2 (two consecutive full runs pass) is not reliably met. The new `testdb::isolated()` call creates and force-drops one more database per run, which adds a little admin load; nobody checked that this is unrelated. Fix: decide whether the shared run database is being dropped or reset during the run, for example by the `HARNESS_RESET: testdb` step or another worktree, and record or track it as an upstream issue.
- 成果物: crates/server/src/testdb.rs:580
- 根拠: The full server test suite on this branch failed once with 249 failures (2533 passed) through the `testdb.rs:580` panic, then passed on rerun. CI can go red the same way, and the CH42 goal of stopping the suite from flaking is only half met.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 失敗ログでは `HARNESS_RESET: testdb` は連続した 2 回の cargo 実行の前に 1 回だけで、1 回目は 2782 passed / 0 failed。2 回目の途中で回の database が消えた。ch34 の 4 試験は両回とも成功しており、`isolated()` 追加との因果は再現・確認できない。この外部 DB 破棄の事象と根拠は `.superpowers/sdd/ch42-task-1/progress.md` に記録した。task の Global Constraints は `testdb.rs` を変更しないため、CH42 の修正対象にはしない。
- 判定: ADDRESSED（re-review 1 @badaafcef2260bb3a752bcebd08be197cc9b38c1）

## R3. The sibling test `ch34_body_at_limit_is_not_refused_for_size` still uses the shared `testdb::pool()`. It only checks that the status is not 413 and never counts rows, so it does not flake the same way. It still sends a request at the size limit into the shared run database, while the 413 test now runs alone. Fix: no change is needed unless this test later asserts on stored rows. If it does, switch it to `testdb::isolated()` as well.
- 成果物: crates/server/src/ch34_tests.rs:40
- 根拠: If someone later adds an `event_rows` check to the at-limit test, it would flake the same way the 413 test did, because it shares the run database with tests running in parallel.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: Task 1 の Global Constraints は、行数を数えない `ch34_body_at_limit_is_not_refused_for_size` を触れないと明記する。この試験は共有DBの全体件数を比較せず、現在の要求で防ぐべき競合を持たない。将来の仮定だけでは試験のDBを増やさない。
- 判定: ADDRESSED（re-review 1 @badaafcef2260bb3a752bcebd08be197cc9b38c1）

## settle_review（re-review 1 @badaafc）: 処置の直しが新しく壊したもの

## R4. report は `scripts/verify-run 1.2` が evidence.jsonl への最終記録前に終了し、PASS 証跡として扱わないと書いている。実際には同じ diff の evidence.jsonl に stage settle の 1.2 PASS（exit 0、1257 秒）が足されていて、20261212-113111-ch42-settle-1.2.log:2 にも PASS が出ている。控えめに書く方向の誤りで、完了の判定は過大にならない。
- 成果物: .superpowers/sdd/ch42-settle/report.md
- 根拠: .superpowers/sdd/ch42-settle/report.md:11（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 1.2 — R2 の検証記録を、`scripts/verify-run 1.2` が rc=0・1257秒で完了し、stage settle の 1.2 PASS が evidence.jsonl に記録された事実へ訂正した。
- 判定: ADDRESSED（re-review 2 @f632a3cbaa6a62b95f8151e776b77bc2b66fb825）
