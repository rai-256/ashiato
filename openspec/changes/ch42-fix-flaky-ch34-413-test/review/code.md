<!-- 処置の判定: re-review -->

## /code-review（bc207e4..83346da）

見た: Claude Code の組み込みの `/code-review`（3 件）。写しは scripts/code_review_record.py

## R1. The report's 検証 section says the first full server run (`all-1`) passed (rc=0). The evidence says otherwise: the first 1.2 run exited 101 with 249 failures, and only a later rerun passed. The Fix rounds further down correct this, but the summary at the top was never changed, so the report contradicts itself and overstates the completion check. Fix: rewrite the 検証 lines to say the first 1.2 run failed (exit 101, 249 failures) and the rerun passed, or point them at the Fix round 2 section.
- 成果物: .superpowers/sdd/ch42-task-1/task-1-report.md:14
- 根拠: A reviewer or the merge gate reads the 検証 summary, sees two clean full runs, and accepts the flakiness fix as proven. In fact only one full run passed, and the first one failed with 249 tests.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R2. The full `cargo test -p ashiato-server` run failed 249 tests at the owner-connection panic in `testdb::pool()`. The errors were Connection reset, password authentication failed for `ashiato_owner`, and a missing database. The change writes this off as DB infrastructure flakiness and does not fix it, so 1.2 (two consecutive full runs pass) is not reliably met. The new `testdb::isolated()` call creates and force-drops one more database per run, which adds a little admin load; nobody checked that this is unrelated. Fix: decide whether the shared run database is being dropped or reset during the run, for example by the `HARNESS_RESET: testdb` step or another worktree, and record or track it as an upstream issue.
- 成果物: crates/server/src/testdb.rs:580
- 根拠: The full server test suite on this branch failed once with 249 failures (2533 passed) through the `testdb.rs:580` panic, then passed on rerun. CI can go red the same way, and the CH42 goal of stopping the suite from flaking is only half met.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R3. The sibling test `ch34_body_at_limit_is_not_refused_for_size` still uses the shared `testdb::pool()`. It only checks that the status is not 413 and never counts rows, so it does not flake the same way. It still sends a request at the size limit into the shared run database, while the 413 test now runs alone. Fix: no change is needed unless this test later asserts on stored rows. If it does, switch it to `testdb::isolated()` as well.
- 成果物: crates/server/src/ch34_tests.rs:40
- 根拠: If someone later adds an `event_rows` check to the at-limit test, it would flake the same way the 413 test did, because it shares the run database with tests running in parallel.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
