# CH42 実装タスク — ch34 の 413 の試験が全体の cargo test で揺れるのを直す

読む順: `proposal.md` → このファイル → `docs/changes/CH42.md`（依頼の逐語・壊してはいけないもの・完了の判定）。

軽い路（`lane.json` の `reason: same`）。仕様を持たない change（`.openspec.yaml` の `skip_specs: true`）。design.md は無い（決めることが無い）。
実装の後に、実際の diff が予定のパスの中にあることを機械が見る（外に触れると通常の路へ昇格する）。

## Global Constraints

- **触ってよいのは `crates/server/src/ch34_tests.rs`・`docs/changes/CH42.md`・`openspec/changes/ch42-fix-flaky-ch34-413-test/**` だけ**（グラフが置く `docs/briefs/CH42*` と `.superpowers/` は数えない）。
  製品のコード・`crates/server/src/testdb.rs`・ほかの `*_tests.rs`・移行・依存・`openspec/specs/` に触れない。`testdb.rs` に手を入れないと直らないと分かったら、触れる前に止めて上流へ返す
- **試験の意味を変えない**: Scenario の印（`// Scenario: 上限を 1 バイト超える本文は 413 になる`）・送る本文の大きさ（`INGEST_BODY_LIMIT_BYTES + 1`）・2 つの assert（`StatusCode::PAYLOAD_TOO_LARGE` と、`core.event` の行数が前後で等しいこと）はそのまま残す。
  行数を利用者などで絞る形に書き換えない（413 の本文は利用者を持たないので、絞ると「何も格納しない」を見なくなる）
- 隣の `ch34_body_at_limit_is_not_refused_for_size` は行数を数えないので触れない

## Task 1: 413 の試験をこの試験だけの database で数え、全体の cargo test で揺れないことを確かめる

- [ ] 1.1 `ch34_body_over_limit_is_413_and_stores_nothing` の DB を `testdb::isolated()` の写しに替える（`let db = testdb::isolated().await; let app = App::for_test(db.pool().await, TOKEN);`。
  `db` は試験の終わりまで生かす —— 落ちると database が捨てられる）。なぜ写しで数えるかを 1 行のコメントで残す。直す前の木では次の 1 つ目の検証が落ちる（`testdb::pool()` を使っているため）。
  検証: `python3 -c 'import re;s=open("crates/server/src/ch34_tests.rs").read();m=re.search(r"async fn ch34_body_over_limit_is_413_and_stores_nothing\(\) \{(.*?)\n\}",s,re.S);assert m;b=m.group(1);assert "// Scenario: 上限を 1 バイト超える本文は 413 になる" in b,b;assert "testdb::isolated()" in b and "testdb::pool()" not in b,b;assert "INGEST_BODY_LIMIT_BYTES + 1" in b and "StatusCode::PAYLOAD_TOO_LARGE" in b and "event_rows(&app).await, before" in b,b;assert s.count("// Scenario: 上限を 1 バイト超える本文は 413 になる")==1'` rc=0
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ch34 -- cargo test -p ashiato-server --locked ch34_ && test "$(cargo test -p ashiato-server ch34_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0
- [ ] 1.2 server の crate の全体の `cargo test` を、揺れの再現のため続けて 2 回通す（依頼の完了の判定）。どちらかで落ちたら、落ちた試験の名前と数を ledger に残す。ch34 以外の試験が揺れても、この change では直さずに上流へ返す（`st59_both_changes_are_access_logged` が揺れうることは分かっていて、受け皿 #497 に寝かせてある）。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run all-1 -- cargo test -p ashiato-server --locked && scripts/quiet-run all-2 -- cargo test -p ashiato-server --locked'` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ch34 -- cargo test -p ashiato-server --locked ch34_'` rc=0
- [ ] 1.3 整形と lint が通ることを確かめる（CI の rust の job の、server の crate の分）。
  検証: `bash -c 'cargo fmt --all -- --check && cargo clippy -p ashiato-server --all-targets --locked -- -D warnings'` rc=0
- [ ] 1.4 触ったファイルが予定のパスの中だけであることを確かめる（作業ツリーの変更と未追跡のファイルも見る。`git` が落ちたら落ちる）。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(crates/server/src/ch34_tests\.rs|docs/changes/CH42\.md|openspec/changes/ch42-fix-flaky-ch34-413-test/|docs/briefs/CH42|\.superpowers/|$)"'` rc=0
