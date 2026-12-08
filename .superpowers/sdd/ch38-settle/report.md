# CH38 settle の fix report（1 回目・R1〜R6）

## R1（fixed 4.1）
- 変えたもの: `ch38_stay_places_tests.rs` に `stay_span_from`（由来を指定して `s01-stay` を置く。`stay_span` はこれに `derived` で委ねる）・`ledger_rows` と、試験 `ch38_stay_places_a_stay_of_another_origin_is_not_in_the_calculation` を足した。`ch38_place_periods_tests.rs` に `ch38_place_periods_a_stay_of_another_origin_is_not_in_the_calculation` を足した。実装は変えていない（絞り込みは元から正しく、試験が無かった）。
- 壊して確かめた: `satellite_derived.rs` の `origin: Some("derived")` 2 か所を `None` に（R3 の一致の検査も同時に外した）→ `cargo test -p ashiato-server ch38_` は 56 passed・4 failed。落ちたのは R1 の 2 本と R3 の 2 本（`.superpowers/sdd/logs/20261208-200923-ct.log`）。戻した後の diff は直しの分だけ。

## R2（fixed 1.1）
- 変えたもの: `ch38_ledger_tests.rs` に `ch38_ledger_endpoint_and_role_accept_only_the_known_values` を足した。本物の読み出しで書いた行を写し、`endpoint`（3 つの道は通る、`/satellite/v1/other`・空・`/satellite/v1/records/` は拒まれる）と `role`（`returned`・`used` は通る、`other`・空・`USED` は拒まれる）を、拒んだ制約の名前で断言する。
- 壊して確かめた: 移行 `202612081000_satellite_read_ledger_endpoint.sql` の `endpoint` の CHECK を消し、`cargo clean -p ashiato-server` で作り直して `cargo test -p ashiato-server ch38_ledger_` → 3 passed・1 failed（`left: None`、`right: Some("satellite_read_request_endpoint_check")`。`.superpowers/sdd/logs/20261208-201232-ct.log`）。移行は戻し（`git status` で差分なし）、もう一度 `cargo clean -p ashiato-server` で作り直した。

## R3（fixed 6.1）
- 再現: 承認の口は `USER_ID` 固定でしか承認を書かない（`approvals.rs:637-645`）。表は利用者の列を持つので、試験で `place` を別の利用者で置くと、直す前の `approve_both` は通していた（下の壊した回で、新しい 2 本が 200 になって落ちたことで確かめた）。
- 変えたもの: `satellite_derived.rs` の `approve_both` を `user_of("stay").zip(user_of("place")).filter(|(s, p)| s == p)` にし、違えば `not_approved` で断る。doc コメントに理由を書いた。試験 `ch38_stay_places_approvals_from_different_users_are_refused`・`ch38_place_periods_approvals_from_different_users_are_refused`（403 `not_approved`・記録の行 0）と、ヘルパ `approve_as` を足した。

## R4（rejected）
- 直していない。spec（`satellite-platform/spec.md:10`・`data-sensitivity/spec.md:88`）・本人の答え（deep.md Q2）・design D14（仮）（`design.md:141-146`。帰結・代わりの案・反転条件）・Risks（`design.md:172`）・8.1（量の確かめ）が、この増え方を決めて持っている。直し方はどれも Q2 か D14（仮）を覆す。

## R5（fixed 6.1）
- 変えたもの: `satellite_read.rs` の `kinds` の bind のコメントと `RequestRow::kinds` の doc、`export.rs` の `kinds` 列の説明を「このリクエストが参照した種類」に揃えた（断った行も同じ、使ったかは記録の行の `role`）。移行の `.sql` のコメントは移行を書き換えないので触れていない。

## R6（fixed 7.1）
- 変えたもの: `lib.rs` の doc コメント 3 か所（`ch38_ledger_tests` へ移す・`satellite_read` に ST45 の説明を戻す・`satellite_derived` に CH38 の説明）。

## 走らせたもの
- `cargo fmt --check -p ashiato-server` → rc=0
- `scripts/quiet-run clippy -- cargo clippy -p ashiato-server --all-targets -- -D warnings` → rc=0
- `scripts/quiet-run ct -- cargo test -p ashiato-server ch38_` → 60 passed・0 failed（`.superpowers/sdd/logs/20261208-200525-ct.log`。55 本 + 新しい 5 本）
- 作り直した後の `scripts/quiet-run ct -- cargo test -p ashiato-server -- ch38_ export st45_ access_` → 380 passed・0 failed（`.superpowers/sdd/logs/20261208-201711-ct.log`）
- `tools/check-openapi.sh` → 「API の契約 OK」、`tools/check-satellite-contract.sh` → 「衛星向けの契約の検査 OK」
- `cargo test --workspace` 全体と `tools/smoke.sh` は走らせていない

## settle（final review の R7〜R12）— code commit e22f24707

- R7（fixed 6.1）: `satellite_derived.rs` に `note_kinds` を足し、`read_stay_places`・`read_place_periods` の最初（`read_period` より前）で `row.kinds = [stay, place]` を入れる。`approve_both` は番号を引数で受ける。断る順（invalid_query → not_approved → invalid_cursor）は変わらない。試験 `ch38_audit_a_derived_request_refused_for_its_query_still_notes_both_kinds` を追加。
- R8（fixed 4.1）: `stay_places_body`・`place_periods_body` を `Result<Vec<u8>, sqlx::Error>` にし、`map_err(|e| sqlx::Error::Encode(Box::new(e)))?`。今の型では失敗しないので試験は無し。
- R9（fixed 6.1）: `satellite_api.rs` のログ名を `satellite_api.read.ledger`、文言を「衛星が読む口の読み出しの記録を書き直せない」に。
- R10（fixed 6.1）: `satellite_api.rs` に `pub(crate) fn request_row(read)`（`endpoint: Some(read.route())`）を足し、`read_endpoint` が `serve` の前に使う。`Read` を `pub(crate)` に。`begin` は試験で落とせないため、`ch38_audit_an_internal_row_before_the_endpoint_runs_keeps_the_route` で `request_row` の行を `record_internal` で書き、3 つの口の endpoint を断言。`satellite_read.rs` の `RequestRow::endpoint` の doc も合わせた。
- R11（fixed 6.1）: `export.rs` の `SATELLITE_READ_RECORD_COLUMNS` の見出しと `ord`・`event_id`・`content_hash`・`repr_sha256` の説明を used の行に合わせた。
- R12（fixed 5.1）: `ch38_place_periods_on_the_same_first_day_are_ordered_by_place_id` を追加（同じ日に始まる登録 2 つ＋名前の無い所 1 つが place_id の順）。

走らせたもの:
- `scripts/quiet-run ch38 -- cargo test -p ashiato-server ch38_` → rc=0、63 passed（`.superpowers/sdd/logs/20261208-204253-ch38.log`）
- 壊して落ちるか: R7 は `row.kinds = None`、R10 は `request_row` の endpoint を `None`、R12 は `sort_periods` を first_day だけに → 新しい 3 本がすべて FAILED（`.superpowers/sdd/logs/20261208-204621-mut.log`）。元に戻した
- `cargo fmt --check -p ashiato-server` rc=0、`cargo clippy -p ashiato-server --all-targets -- -D warnings` rc=0（`.superpowers/sdd/logs/20261208-204827-clippy.log`）
- `cargo test -p ashiato-server -- st45_ export` → rc=0、298 passed（`.superpowers/sdd/logs/20261208-204853-st45.log`）
- `python3 scripts/review_triage.py . ch38-satellite-derived-reads --no-verdict` → triage: OK

## settle（R13〜R16 の成果物の commit）

前の回は R13〜R16 の処置を code.md に書いて commit したが、成果物の直し（working tree の変更）を commit していなかった。
直しの中身は前の回の処置のとおりで、この回は変えていない。検証し直して commit した。

- R13（fixed 5.1）: `ch38_place_periods_tests.rs` の `ch38_place_periods_sort_breaks_a_tie_on_the_first_day_by_place_id`、`satellite_derived.rs` の `sort_periods` を `pub(crate)`
- R14（fixed 6.1）: `satellite_derived.rs` の口の中の `row.endpoint = Some(...)` 2 か所を消し、`ch38_audit_tests.rs` の R10 の試験にコメント
- R15（fixed 6.1）: `satellite_read.rs` の `RECORDS_ENDPOINT` を消し `crate::satellite_api::RECORDS_ROUTE` を使う。`RequestRow::endpoint` の doc
- R16（fixed 6.1）: `export.rs` の `returned` 列の説明

走らせたもの:
- `cargo fmt --check -p ashiato-server` → rc=0
- `scripts/quiet-run clippy -- cargo clippy -p ashiato-server --all-targets -- -D warnings` → rc=0（`.superpowers/sdd/logs/20261208-233112-clippy.log`）
- `scripts/quiet-run ch38 -- cargo test -p ashiato-server ch38_` → rc=0、64 passed（`.superpowers/sdd/logs/20261208-233136-ch38.log`）
- `scripts/quiet-run st45 -- cargo test -p ashiato-server -- st45_ export` → rc=0、298 passed（`.superpowers/sdd/logs/20261208-233440-st45.log`）
- R13 を壊して確かめた: `sort_periods` を `first_day` だけの比較に → 新しい試験が FAILED（`.superpowers/sdd/logs/20261208-234038-mut.log`）。元に戻した
