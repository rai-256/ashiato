# Task 4 レポート

## 実装内容

- MCP の `tools/list` に `whoami`、`read_records`、`stay_places`、`place_periods` を追加。
- RFC 3339 と日本時間の `YYYY-MM-DD` を本体向け期間へ正規化し、種類ごとの 7 日 / 366 日上限を本体リクエスト前に検査。
- 本体の `/records`・`/stay-places`・`/place-periods` を資格情報付きで呼び出し、`not_approved` と 401 をツールエラーへ変換。
- 記録を 200 件単位で返し、記録そのものを保持しない不透明な続きのトークンを実装。トークンは 16 個まで保持し、古いものを捨てる。
- 全ツール応答に `as` を付与。

## TDD Evidence

### RED

実装前に次を実行した。

```text
cargo test -p ashiato-ai-satellite st27_tools_ -- --nocapture
```

`allowed_period_days`、`page_token_limit`、`normalize_period` が未実装でコンパイルエラーになった。これは新しい期間上限・日付正規化・トークン上限のテストが実装を検出していることを確認する失敗だった。

### GREEN

```text
cargo test -p ashiato-ai-satellite st27_tools_ -- --nocapture
11 passed; 0 failed
```

実サーバ形状の試験用 TCP サーバを使い、`/satellite/v1/records` 呼び出しと `not_approved` の件数なし応答も確認した。

## 検証

- `scripts/quiet-run full -- cargo test -p ashiato-ai-satellite` — rc=0
- `scripts/verify-run 4.1` — PASS、11 tests、rc=0

## 変更ファイル

- `crates/ai-satellite/src/lib.rs`
- `crates/ai-satellite/tests/st27_mcp.rs`
- `openspec/changes/st27-ai-satellite/evidence.jsonl`（verify-run の証跡）

## 自己レビュー

Task 4 の範囲内で実装し、後続 Task のまとめツールやログ機能は追加していない。既存テストの期待値は変更していない。懸念はない。

## Fix round 1 report

- F1/F3: `read_records` と `stay_places` のページ継続トークンに最後の位置と件数を保存し、同一ページの残りを重複なく返すよう修正した。ページを使い切った場合は `next_cursor` へ進み、残りが無い場合は `next_page` を返さないようにした。
- F2: 試験用 TCP サーバを通る `session.dispatch` のテストを追加・修正し、1,450 件の 8 回継続、滞在の継続、古いトークン、取り消し後の続き、期間上限、366 日、日付境界、導いた結果、whoami、途中の 401 を実際のリクエストで確認した。
- F4: 本番の `SatelliteSession::dispatch` が通らない `mcp_dispatch` 側の期間上限検査を削除し、セッション経由で本体リクエストが出ないことを確認するテストへ変更した。
- F5: clippy の `manual_is_multiple_of`、`chunks_exact_to_as_chunks`、`let_and_return`、`iter_overeager_cloned` 相当の警告を解消した。

### Fix round verification

- RED: `scripts/quiet-run red4 -- cargo test -p ashiato-ai-satellite st27_tools_ -- --nocapture` — rc=1。滞在の 450 件が 600 件に重複し、ちょうど 200 件でも `next_page` が返ることを確認した。
- GREEN: `scripts/quiet-run final-tests2 -- cargo test -p ashiato-ai-satellite st27_tools_ -- --nocapture` — rc=0、17/17 passing。
- 全体: `scripts/quiet-run full -- cargo test -p ashiato-ai-satellite` — rc=0。
- 検証: `scripts/verify-run 4.1` — PASS、17 tests、rc=0。
- lint: `scripts/quiet-run clippy-lib -- cargo clippy -p ashiato-ai-satellite --lib --offline -- -D warnings` — rc=0。なお全ターゲットでは既存テスト群の `unwrap_used` が別途大量に検出されるため、ライブラリ対象で今回の本番コードを確認した。

変更ファイルは `crates/ai-satellite/src/lib.rs`、`crates/ai-satellite/tests/st27_mcp.rs`、`openspec/changes/st27-ai-satellite/evidence.jsonl`。

## Fix round 2 report

- F1/F8/F9: `stay_places` の token に本体ページ内の位置を保存し、同一ページの続きでは `last_id` の直後から返すようにした。`last_id` が続きの間に消えた場合は、保存した位置から 1 件戻して残りを重複・欠落なく返す。`next_cursor` へ移るときは `last_id` と `offset` をリセットする。
- F2: 試験用 TCP サーバを通るテストを強化し、366 日の実記録 2 件、導出結果の `stay_places` と `place_periods`、read_records の途中 401 後に place_periods を呼ばないこと、1 件削除後の滞在継続、次ページ遷移を確認する。

### Fix round 2 TDD Evidence

- RED: `scripts/quiet-run red -- cargo test -p ashiato-ai-satellite st27_tools_stay_places_` — rc=101。削除後の続きで `stay_id` 200 を飛ばす失敗を確認した（2/3 passed, 1 failed）。
- GREEN: `scripts/quiet-run green -- cargo test -p ashiato-ai-satellite st27_tools_stay_places_` — rc=0、3/3 passing。

### Fix round 2 verification

- `scripts/quiet-run ct -- cargo test -p ashiato-ai-satellite st27_tools_ && test "$(cargo test -p ashiato-ai-satellite st27_tools_ -- --list 2>/dev/null | grep -c ': test$')" -ge 11` — rc=0、20/20 passing。
- `scripts/verify-run 4.1` — PASS、20 tests、rc=0。証跡は `openspec/changes/st27-ai-satellite/evidence.jsonl` に追加された。
- `scripts/quiet-run full -- cargo test -p ashiato-ai-satellite` — rc=0、10 + 38 tests passing。
- `cargo fmt --all -- --check` — rc=0。

### Fix round 2 self-review

指摘された F1/F2/F8/F9 の範囲だけを変更し、後続 Task の実装は追加していない。`git diff --check` も通過している。追加の懸念はない。

## Fix round 3 report

- F8: `stay_places` が部分的に消費した本体ページから `next_cursor` で次ページへ移るとき、旧ページの `last_id` と `offset` を `None` / `0` にリセットするよう修正した。
- F8 の回帰試験 `st27_tools_stay_places_resets_position_after_partial_page_transition` を追加し、250 件のページを 200+50 件で読み、次ページの 150 件を飛ばさず合計 400 件を返すことを確認した。

### Fix round 3 TDD Evidence

- RED: `scripts/quiet-run red-f8b -- cargo test -p ashiato-ai-satellite st27_tools_stay_places_resets_position_after_partial_page_transition -- --nocapture` — rc=101、250 件しか返らず、次ページの記録が欠落した。
- GREEN: `scripts/quiet-run green-f8 -- cargo test -p ashiato-ai-satellite st27_tools_stay_places_resets_position_after_partial_page_transition -- --nocapture` — rc=0、1/1 passing。

### Fix round 3 verification

- `scripts/quiet-run task4-focused -- bash -c 'cargo test -p ashiato-ai-satellite st27_tools_ -- --nocapture && test "$(cargo test -p ashiato-ai-satellite st27_tools_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` — rc=0、21/21 passing。
- `scripts/quiet-run crate-full -- cargo test -p ashiato-ai-satellite` — rc=0。
- `scripts/verify-run 4.1` — PASS、21 tests、rc=0。証跡は `openspec/changes/st27-ai-satellite/evidence.jsonl` に追加された。
- `git diff --check` — rc=0。

### Fix round 3 self-review

F8 の指摘に必要な本番コードと回帰試験だけを変更した。レビュー記録にある final review 担当の `place_periods` 上限と Task 9 の縦串検証は、この Task の fix 対象外として実装していない。

## Fix round 4 report

- F8: 現在の本番コード（`3b6070cf`）で `stay_places` が本体の `next_cursor` へ進むとき、`last_id = None` と `offset = 0` にリセットされることを確認した。既存の二ページ回帰試験がこの境界を検証しているため、追加のコード変更は行っていない。

### Fix round 4 verification

- `scripts/quiet-run f8-focused -- cargo test -p ashiato-ai-satellite st27_tools_stay_places_resets_position_after_partial_page_transition -- --nocapture` — rc=0、1/1 passing。

### Fix round 4 self-review

F8 の対象範囲を確認し、`stay_places` のページ遷移時に前ページの `last_id` と `offset` が残らないこと、回帰試験が 250 件の前ページと 150 件の次ページを重複・欠落なく返すことを確認した。F8 以外の指摘対象外の変更は行っていない。
