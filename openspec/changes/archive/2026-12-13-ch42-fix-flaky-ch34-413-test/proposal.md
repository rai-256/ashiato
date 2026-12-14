# CH42 — ch34 の 413 の試験が全体の cargo test で揺れるのを直す

> 軽い路（`lane.json` の `reason: same`）。深掘りと合意は省いてある。製品の振る舞いは変えず、試験 1 本の DB の置き場だけを直す。

## Why

`crates/server/src/ch34_tests.rs` の `ch34_body_over_limit_is_413_and_stores_nothing` は、単独では通るが全体の `cargo test` で揺れる。
試験は回の database（並んで走るほかの試験と共有する DB）の `core.event` の**全体の行数**を、送る前と後で数えて等しいことを見ている。
並んで走るほかの試験が同じ表へ書くと数がずれ、389 と 388 で落ちる（CH41 の 1.3、2026-12-11）。製品のコード（`/ingest` の 413）は正しい。
この揺れが CH41（毎夜の脆弱性検査を通す）の全体の `cargo test` を止めており、doctor の報告（`.git/hx/doctor/CH41-202612112028.md`）が別の change にするよう求めた。

## What Changes

- `ch34_body_over_limit_is_413_and_stores_nothing` が使う DB を、回の database から `testdb::isolated()`（回のテンプレートの写しで、この試験だけの database）に替える。
  ほかの試験の書き込みが混ざらないので、前後の行数の比べが揺れない。CH41 の作業ツリーで一度書いて動いた形（commit 0885af99a）と同じ
- 試験の Scenario の印（`// Scenario: 上限を 1 バイト超える本文は 413 になる`。正典 `record-envelope`）・送る本文の大きさ・2 つの assert（413 であること・`core.event` の行数が変わらないこと）は変えない
- 製品のコード・API・移行・依存・`testdb.rs`・ほかの試験は変えない

仕様を持たない（`.openspec.yaml` の `skip_specs: true`）。理由: 製品の振る舞いは何も変わらない。正典の Scenario「上限を 1 バイト超える本文は 413 になる」は字面のまま残り、
同じ試験がそれを担保し続ける（tasks 1.1 の検証が、印と assert が残ることを見る）。前例は CH25（時計の試験の許容幅）。

## 同じ型の試験の洗い出し（依頼の「ほかにあれば同じ直しを当てる」。2026-12-12）

`crates/server/src/*_tests.rs` の `count(*)` で `WHERE` の無いもの（表の全体を数えるもの）を全部見た。回の database の上で全体の行数を前後で比べるのは ch34 の 1 本だけだった。
ほかは次のどれかで、揺れない:

- この試験だけの database で数える（`testdb::isolated()` / `isolated_with_app()` / `scratch()` / `TempDb`。例: `st38_pending_tests.rs`・`collector_scope_tests.rs` の `protected_row_counts`・`st54_tests.rs`・`ch38_audit_tests.rs`・`st45_*_tests.rs`）
- 試験ごとの利用者や衛星の識別子で絞って数える（例: `authored_rule_tests.rs`・`st38_declare_tests.rs`・`purge_*_tests.rs`）
- 表を錠で止めてから数える（`app_role_tests.rs`）
- 増えたことだけを見る（`update_history_tests.rs` の `st51_rows_app_role_reads_and_inserts` は `after > before`。更新の履歴は門が削除を断るので、ほかの試験の書き込みでは減らない）
- 前後で比べず、0 以上などを見るだけ（`version_change_tests.rs`・`export_file_tests.rs`）

### 型の外の残り（この change では直さない）

`WHERE` で絞ってはいるが、試験ごとに固有でない条件で数える試験が 1 本ある（spec-review R1）: `st59_tests.rs` の `st59_both_changes_are_access_logged` は、
回の database で `core.access_log` の `('/web-password','forbidden',403)` と `('/collector-token','forbidden',403)` を前後で数える。同じ組の行を
`satellite_routes_tests.rs` の `every_route_refuses_satellite` が錠なしで書くので、並んで走ると揺れうる（コードを読んで分かる競合で、落ちたのは見ていない）。
依頼の型（全体の行数を前後で数える）の外なので入れず、受け皿 #497 に寝かせた。tasks 1.2 でこれが落ちたら、上流へ返す（範囲を広げるかは本人が決める）。

## Capabilities

### New Capabilities

なし

### Modified Capabilities

なし

## Impact

- 触れる予定のパス（`lane.json`）: `crates/server/src/*_tests.rs`・`crates/server/src/testdb.rs`。実際に触れるのは `crates/server/src/ch34_tests.rs` だけの見込み（`testdb.rs` は触れない）
- 試験 1 本が database の写しを 1 つ作るぶん、全体の `cargo test` が少し長くなる（写しは `COPY_ONE_AT_A_TIME` で 1 つずつ作る。ほかの多くの試験が既に同じ `testdb::isolated()` を使っている）
- 後続: merge の後に CH41 を retry する（依頼の完了の判定。グラフの外の操作）
