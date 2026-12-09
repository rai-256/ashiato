<!-- 処置の判定: re-review -->
# CH38 code-verify（ch38-satellite-derived-reads）

検証の対象は HEAD `2be2cef14`。

## 申告と実測

申告: 7/8。`[x]` は 1.1〜7.1 の 7 件。8.1 は人間の確認待ち（realdata）で `[ ]`。

| 項目 | 検証コマンド（要点） | 申告 | 実測 |
|---|---|---|---|
| 1.1 | `cargo test -p ashiato-server ch38_ledger_`（≥3）/ `st45_`（≥78）/ `tools/check-migrations.sh` / `tools/check-immutable.sh` | PASS | 一致。rc=0・3 本 / rc=0・88 本 / rc=0 / rc=0。試験は lib の中の `ch38_ledger_tests.rs` にあり、実在する |
| 2.1 | `ch38_gate_`（≥3）/ `st45_`（≥78） | PASS | 一致。rc=0・3 本 / rc=0・88 本 |
| 3.1 | `ch38_calc_`（≥8）と `places_tests::`（≥150） | PASS | 一致。rc=0・8 本 / rc=0・173 本 |
| 4.1 | `ch38_stay_places_`（≥14）/ `tools/check-satellite-contract.sh` / `st42_`（≥36）と `st38_declare_`（≥10） | PASS | 一致。rc=0・15 本 / rc=0 / rc=0・36 本 / rc=0・10 本 |
| 5.1 | `ch38_place_periods_`（≥9）/ 契約の検査 / `st42_` / `satellite_api contract 1` を jq で版 `1.3` と 2 つの道 | PASS | 一致。rc=0・11 本 / rc=0 / rc=0 / rc=0 |
| 6.1 | `ch38_audit_`（≥15）と `access_`（≥10） | PASS | 一致。rc=0・15 本 / rc=0・26 本 |
| 7.1 | `cargo fmt --check` / `clippy -D warnings` / `cargo test --workspace` / `ch38_` / `check-openapi`・`check-satellite-contract`・`check-migrations`・`check-log-private`・`check-secrets`・`check_scenarios.py` / `tools/smoke.sh` | PASS | 一致。どれも rc=0。workspace は passed=3522・failed=0（790 s）。`ch38_` は 55 本 |
| 8.1 | 本人の DB で量を数える（realdata） | `[ ]` | 走らせていない（物理） |

注記が 4 つある。

- 開始したとき、作業ツリーに未コミットの差分があった。`crates/server/src/satellite_derived.rs:371,513` の `origin: Some("derived")` → `origin: None` の 2 行で、mtime は 16:40（最後の commit の 16:26 より後）。前の検証の席が壊したまま戻さずに落ちた残骸と見て、`.superpowers/sdd/tmp/a/ch38cv/stray.patch` に控え、`git checkout` で HEAD に戻してから検証した。終えたときの `git status --porcelain` は `review/code.md` だけ。この差分は手 2 で「わざと壊す」1 つとして当て直した（R1）。
- `scripts/plan_fix.py pending` は `[]` だった。機械が承認した訂正は無い。
- 証跡（evidence.jsonl）の 7.1 の PASS は `7c45527` で取られており、その後に clippy の直しの commit `8021261` がある。HEAD で走らせ直して rc=0 だったので、不一致にはしない。
- `tools/check-immutable.sh` と `tools/smoke.sh` は、終わりにこの worktree の DB を `docker compose down -v` で落とす（`check-immutable.sh:10,16`・`smoke.sh:32,39`）。DB を使う試験を続けるときは、`tools/db.sh up -d --wait db` と `tools/db-roles.sh` をやり直す必要がある。落ちたまま走らせた試験は、どれも「Connection refused」で一律に落ちる。そうした回は結果に数えず、DB を上げ直して取り直した。

## 手ごとの記録

- **手 1: 固定値の独立な再計算**
  - `ch38_*` のテストに、期待値を直書きしたハッシュは無い（`grep -E '"[0-9a-f]{32,}"'` で 0 件）。
  - `used` の行の表現のハッシュ（D6）の試験（`ch38_audit_tests.rs:347-412`）は、`GET /satellite/v1/records` のレスポンスから切り出したバイト列を `sha2` で計算し直し、台帳の値と比べている。実装の出力を写した値ではない。
  - 版 `1.3` は `st42_tests.rs:134` が固定している。`versions.json` を `1.2` に戻した複製で、`tools/check-satellite-contract.sh` が rc=1 になった（「衛星向けの契約の検査 NG」）。
- **手 2: ガードを壊す**。下の表のとおり。
- **手 3: Scenario と test の突き合わせ**
  - `check_scenarios.py` は rc=0。新しい 36 本の印は、ch38 の 4 つのファイルに 2・11・9・14 本ある。
  - 36 本すべてについて、WHEN が名指す口とテストが呼ぶ口が同じことを確かめた。「画面の経路」の WHEN は、`GET /places`・`GET /places/candidates` のハンドラ（`lib.rs:4392,4407`）がそのまま呼ぶ `places_view`・`candidates_of` と比べている。
  - 36 本すべてについて、印の先の本文を spec の THEN（`specs/satellite-platform/spec.md:26-192`・`specs/data-sensitivity/spec.md:48-210,294-298`）と突き合わせた。THEN が名指す欄（`stays` の 4 欄と `next_cursor`・`since`・`first_day`/`last_day`/`minutes`・本文の鍵の一覧・500 と 403 の本文・台帳と読み出しの記録の行）は、どれも断言されていた。
  - 「本体の画面と同じ」の 3 本は、`places_view`・`candidates_of`（原文を読む DB の経路）と比べており、同じ純粋な関数を 2 回呼んでいるだけではない（`ch38_stay_places_tests.rs:306-338`・`ch38_place_periods_tests.rs:159-172,246-275`）。
  - 「同じ距離なら先に登録した場所」の 1 本は、経度を ±2^-10 度で対称に置き、距離を本当に等しくしている（`ch38_stay_places_tests.rs:222-246`）。
  - Task 3 の 8 本（`ch38_calc_*`）は、名前の 1 対 1 で tasks.md 3.1 の 8 つの主張と対応している。中身は名前と主張の照合までで、断言の一つひとつは読んでいない。
  - 主張と試験の階層のずれは R1 の 1 件。
- **手 4: 本人の決定がテストで固定されているか**
  - Q1（日ごとの稼働は作らない）は、`st42_tests.rs:1016-1025` が衛星の契約の道の一覧を 5 本ちょうどで固定している。
  - Q2（使った記録を全部残す）は、B2 で 2 本が落ちた。`ch38_audit_tests.rs:551` の `[(1003,), (1203,)]` と、`ch38_stay_places_tests.rs:685` の `stays_before_the_period_are_kept_in_the_ledger_as_used` である。
  - Q3（名前の無い所も出す）は、`place_kind` の `unnamed` を直に比べる試験が 2 つの口にある（`ch38_stay_places_tests.rs:213`・`ch38_place_periods_tests.rs:66-76`）。
  - 1,000 件は上の 1003/1203 の断言と `ch38_stay_places_tests.rs:498` で固定されている。100 m は `places_tests.rs:3366` で固定されている。
- **手 5: tasks の `[x]` と実体**。上の表のとおり、7 件全部が実在し、rc=0 で、件数も下限以上だった。
- **手 6: 隙間**。下の 3 件を確かめ、どれも CH38 で新しく増えた経路は無かった。
  - 台帳に書けないときに結果が返る経路は無い。ハンドラは 1 つのトランザクションで読み出し・台帳・読み出しの記録を書き、commit が通ってから応答を組む（`satellite_api.rs:615-652`）。試験でも、記録の表に書けないときと読み出しの記録に書けないときの両方で 500・記録の行 0 を確かめた（`ch38_audit_` rc=0）。
  - `internal` の書き直し自体が落ちたときは、ログに残すだけになる（`satellite_api.rs:586-603`）。これは ST45 と同じ作りである。
  - 量（全期間の滞在と、ページごとの `used` の行）は、8.1（確認バッチ・realdata）が持っている。
- **手 7**: 該当なし。確かめた範囲は `python3 scripts/plan_fix.py pending openspec/changes/ch38-satellite-derived-reads` → `[]`。

### 壊したものと結果

B1〜B4 は `crates/server/src/satellite_derived.rs` を壊し、`scripts/quiet-run ct -- cargo test -p ashiato-server ch38_`（`-- --list` で 55 本）を走らせた。B1 の回は全文ログに `Compiling ashiato-server` があり、壊した版で作り直したバイナリで走った。M1・M2 は `migrations/202612081000_satellite_read_ledger_endpoint.sql` を壊し、`cargo clean -p ashiato-server` で作り直してから `ch38_ledger_` と `tools/check-migrations.sh` を走らせた。さらに M1 と M2 を同時に当てた複製で `tools/check-immutable.sh` を走らせた（この検査は `.sql` を `psql` で直に当てる。`check-immutable.sh:22-26`）。M1・M2 では、壊した文字列がテストのバイナリに入ったことを `grep -a` で確かめた（M2 は `DEFAULT 'used'` が 39 件、M1 は `endpoint_check` が 0 件、戻した後は 39 件）。戻しは全部、壊す前と後で `git status --porcelain` と `git diff` が同じだった。

| # | 壊したもの | rc | 落ちた試験 |
|---|---|---|---|
| B1 | `:371`・`:513` の `origin: Some("derived")` を `None` にした（開始時の迷子の差分そのもの） | **0** | なし。全文ログ `.superpowers/sdd/logs/20261208-185819-ct.log` は「test result: ok. 55 passed; 0 failed」 |
| B2 | 滞在の場所の `used` を、そのページの滞在だけに絞った（`:432` に `filter(page_ids)`） | 101 | 2 本 |
| B3 | カーソルの `kind` の欄を `@stay-places` → `stay`（`:181`） | 101 | `ch38_stay_places_bad_parameters_and_bad_cursors_are_refused` |
| B4 | 承認の `user_of("place")` を `user_of("stay")` にした（`:260`。場所の承認を見ない） | 101 | 5 本（片方だけの承認・拒否で記録の行なし・カーソルの前の取り消し ほか） |
| M2 | `role` の既定値を `'returned'` → `'used'` にした | 101 | `ch38_ledger_rows_before_the_endpoint_column_read_as_records_endpoint`（`["used","used"]` ≠ `["returned","returned"]`）。`check-migrations.sh` は rc=0 |
| M1+M2 | 上の 2 つを同時に当てた | 0（`check-immutable.sh`） | なし。`.superpowers/sdd/logs/20261208-195109-immutable.log` |
| M1 | `satellite_read_request_endpoint_check`（`endpoint` の CHECK）を消した | **0** | なし。`ch38_ledger_` は「3 passed; 0 failed」、`check-migrations.sh` も rc=0（R2） |

**範囲外の観察（CH38 の指摘ではない）**: 既存の移行の `.sql` の中身を変えても、`cargo test` は lib を作り直さなかった（`--message-format=json` で `fresh: true`、バイナリに変更後の文字列が 0 件）。`migrations/ORDER` に touch しても同じだった。`crates/server/build.rs` は `include_str!` で取り込んでおり、原因は確かめていない。

CH38 の移行は作成時の 1 commit（`02218d0ee`）しか変更が無いので、CH38 の証跡には効かない。移行は書き換えないのが規約で、ふだんはこの経路に入らない。

## R1. 2 つの口の「由来 `derived` の滞在だけ」の絞り込みを外しても、`ch38_` の 55 本が全部通る
- 成果物: `crates/server/src/satellite_derived.rs:369-372` / `crates/server/src/satellite_derived.rs:510-514` / `crates/server/src/ch38_stay_places_tests.rs` / `crates/server/src/ch38_place_periods_tests.rs` / `crates/server/src/ch38_gate_tests.rs`
- 根拠: 2 か所を `origin: None` にした複製で、`scripts/quiet-run ct -- cargo test -p ashiato-server ch38_` が rc=0・「55 passed; 0 failed」（`.superpowers/sdd/logs/20261208-185819-ct.log`。同じログに `Compiling ashiato-server` があり、壊した版で作り直して走った）。spec は 2 つの口とも材料を「論理ソース `s01-stay`・由来 `derived`」と書き（`specs/satellite-platform/spec.md:5,88,146`）、tasks の Global Constraint も同じことを言う。ところが由来の違う `s01-stay` を置いて観測しているのは、門の関数に `Filter` を直に渡す `ch38_gate_tests.rs:174-235` の 1 本だけである。口の試験の滞在はどれも `origin='derived'` で置かれ（`ch38_stay_places_tests.rs:139-143`）、書庫の訪問の Scenario は論理ソースの違う `c03-timeline-visit` で確かめているので（`:361-386`、`ch38_place_periods_tests.rs:176-197`）、論理ソースの絞り込みだけで落ちる。主張は口の階層、試験は門の関数の階層にあり、呼び出し側が渡す値を変えても何も落ちない。
- kind: technical
- 提案: 2 つの口の試験に、由来の違う `s01-stay` を 1 件置く（`ch38_gate_tests.rs` の `put(&w, "s01-stay", "collected", …)` と同じ材料）。そのうえで、滞在の場所の `stays`、場所ごとの期間の `since`・`first_day`・`minutes`、台帳の `used` の行のどれにもその滞在が効かないことを断言する。
- 処置: fixed 4.1 —— 2 つの口の試験に、由来 `collected` の `s01-stay` を期間の前と中に置く 1 本ずつを足した（`ch38_stay_places_tests.rs` の `ch38_stay_places_a_stay_of_another_origin_is_not_in_the_calculation`・`ch38_place_periods_tests.rs` の `ch38_place_periods_a_stay_of_another_origin_is_not_in_the_calculation`。`stays`・名前の無い所の識別子・`since`・`first_day`・`minutes`・台帳の `used` の行を断言）。`satellite_derived.rs` の 2 か所を `origin: None` にした複製で 2 本とも落ちた（`.superpowers/sdd/logs/20261208-200923-ct.log`）。5.1 の口も同じ直し
- 判定: ADDRESSED（re-review 1 @f28b1665d3cad705eecb876c72b22b1042f80af3）
- 判定: ADDRESSED（re-review 2 @c1e061a0313487d2ee1d12e23262070153e5df6e）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## R2. 台帳の `endpoint` 列の CHECK を移行から消しても、`ch38_ledger_` と移行の 2 つの検査が通る
- 成果物: `migrations/202612081000_satellite_read_ledger_endpoint.sql:6-9` / `crates/server/src/ch38_ledger_tests.rs:132-176`
- 根拠: `CONSTRAINT satellite_read_request_endpoint_check CHECK (endpoint IN (…))` を消し、`cargo clean -p ashiato-server` で作り直した。バイナリの `endpoint_check` が 0 件になったことを確かめたうえで、`cargo test -p ashiato-server ch38_ledger_` が rc=0・「3 passed; 0 failed」（`.superpowers/sdd/logs/20261208-194259-ct.log`）、`tools/check-migrations.sh` も rc=0 だった。M1 と M2 を同時に当てた複製で `tools/check-immutable.sh` も rc=0 で、Task 1.1 の 4 つ目の検証は CH38 の移行の中身を見ていない。冪等の試験は、2 回当てて形が同じことと、`role` の CHECK の名前があることしか見ていない（`ch38_ledger_tests.rs:156-176`）。どの試験も、3 つの道のほかの値を `endpoint` に入れて拒まれることを確かめていない。tasks 1.1 は「3 つのエンドポイントの名前の CHECK」を作ると名指ししている。台帳は追記のみで、誤った値の行は後から直せない。
- kind: technical
- 提案: `ch38_ledger_` に、`endpoint` に 3 つの道のほかの値を入れた INSERT と、`role` に `returned`・`used` のほかの値を入れた INSERT が、どちらも拒まれることを断言する 1 本を足す。
- 処置: fixed 1.1 —— `ch38_ledger_tests.rs` に `ch38_ledger_endpoint_and_role_accept_only_the_known_values` を足した（書いた行を写して `endpoint` を 3 つの道のほか・`role` を `returned`/`used` のほかにした INSERT が、それぞれ `satellite_read_request_endpoint_check`・`satellite_read_record_role_check` で拒まれ、正しい値は通る）。移行の `endpoint` の CHECK を消して `cargo clean -p ashiato-server` で作り直した複製で、この 1 本が `left: None / right: Some("satellite_read_request_endpoint_check")` で落ちた（`.superpowers/sdd/logs/20261208-201232-ct.log`）
- 判定: ADDRESSED（re-review 1 @f28b1665d3cad705eecb876c72b22b1042f80af3）

## code-verify の結論
- 結論: 不一致（2 件。R1・R2）。`[x]` の 7 件は、検証コマンドが実在し、HEAD で rc=0・件数も下限以上で、申告と一致した。食い違いは、由来の絞り込み（R1）と台帳の `endpoint` の CHECK（R2）を壊しても、どのテストも落ちないこと。
- 確かめた範囲: Task 1〜7 の検証コマンド全部と、実装 4 か所・移行 2 か所・契約の版を壊す試し、36 本の Scenario の WHEN・THEN と印の先の突き合わせ、Q1〜Q3・1,000 件・100 m・1.3 の固定の grep、`plan_fix.py pending`（`[]`）。
- 見ていない範囲: 8.1（本人の DB での量と、全期間を 1 回で読む応答の時間）、由来が `derived` でない `s01-stay` が本番の取り込みで作られうるか（R1 の重さ）、`export.rs` の列の一覧を壊す試し、`ch38_calc_*` 8 本の断言の中身、M1 で `ch38_` 全体を作り直して走らせること、縦串での 2 つの口（`tools/smoke.d/` に CH38 の台本が無い）。

## security review（1786b4d..b69a9e4）

見た経路:
- `GET /satellite/v1/stay-places`・`/place-periods`（`lib.rs:4873-4884`）→ `satellite_api::read_endpoint`（`satellite_api.rs:540-557`。`decided` で衛星の資格情報だけを通す）→ `approve_both`（`satellite_derived.rs:248-280`。`stay` と `place` の両方の有効な読む承認）→ 応答（4）
- 2 つの口の材料（滞在・場所の記録）→ `satellite_read::gather`（`satellite_read.rs:569-620`。`withheld_at`・消した記録・消した滞在の時間・「出さない」の地域・欄の除去を、記録を読むエンドポイントと同じ SQL と `strip` で当てる）→ `derive` → 本文。計算に入るのは除去の後の `payload` だけ（`derived_stay` `stored_place_record`。`satellite_derived.rs:212-237`）（3）
- 場所の名前・座標の記録が `{}`（印・除去）になったとき → `stored_record_from_payload` が `None` → 的にしない → 名前も `core.place` の識別子も出ない（`places.rs:1313-1333`、`ch38_audit_` の 3 本）（4）
- 名前の無い所の `place_id`（まとまりに最初に入った滞在の識別子）→ 材料が `gather` を通った滞在だけなので、印の付いた・消した滞在の識別子にはならない（`satellite_derived.rs:142-152`、`ch38_audit_a_withheld_stay_is_not_in_the_calculation`）（4）
- カーソル（`decode_cursor` の `kind` = `@stay-places`）→ 書き換えても動くのは承認した範囲の中の `after` だけ（`satellite_derived.rs:313-319`・`:333-344`）（3）
- 失敗の経路 → `internal_at("satellite_api.read", e)` は sqlx のエラーだけを出し、記録の中身をログに書く行は `satellite_derived.rs` に無い（`grep tracing::` 0 件）（3）
- 台帳の新しい列（`endpoint`・`kinds`・`role`）→ 書き出し（`export.rs:545-567`）は本人への書き出しで、外への新しい送信先ではない（2）
- 依存・待ち受け: `Cargo.toml`・`Cargo.lock` の差分なし、新しい listen・外への送信なし（`git diff --stat` 0 件）（3）

安全の決め手: 2 つの新しい口は `read_endpoint` の 1 つの入口だけを通り、衛星の資格情報 → `stay`・`place` の両方の承認 → `gather`（記録を読むエンドポイントと同じ除去）の順でしか材料に届かない —— 確かさ 4。一時の試験（`zz_ch38_sec_probe`。`/tmp/ch38sec/` に控え、走らせた後に消して `lib.rs` を戻した。`git status` は空）を本物の `router()` に当てた。2 つの口とも、資格情報なし・偽の `Bearer` → 401 `unauthorized`、収集の合言葉 → 403 `not_satellite`、片方だけの承認（stay のみ・place のみ）→ 403 `not_approved`、POST・HEAD・PUT → 405、承認した後に `place` を取り消し → 403、資格情報を取り消し → 401 で、どの本文にも場所の名前・場所の識別子・滞在の識別子が無かった（両方の承認では 200 で名前が出ることも同じ台本で確かめた）。`.superpowers/sdd/logs/20261208-195728-sec.log`「1 passed; 0 failed」。除去の側は `cargo test -p ashiato-server ch38_audit_` を走らせ「15 passed; 0 failed」（`.superpowers/sdd/logs/*-sec2.log`）。
見ていない範囲: 画面のログインの cookie での呼び出し（`Caller` が衛星でなければ一律に `not_satellite` になる分岐（`satellite_api.rs:554`）を収集の合言葉で通しただけ）・「出さない」の地域（`LocationScope`）に入る場所の座標の記録を 2 つの口で直に置く試し（`gather` が同じ SQL であることを辿っただけ）・本番の量（8.1）。

指摘なし

## /code-review（1786b4d..9be5f64）

見た: Claude Code の組み込みの `/code-review`（4 件）。写しは scripts/code_review_record.py

## R3. The derived endpoints can mix stays from one user with place records from another. approve_both reads stay_user and place_user separately but never checks that they match. Places are then gathered and core.place is queried for place_user, while derive() matches them against stay_user's stays. Every ledger row, including the place records' rows, is written under stay_user (insert_records(conn, seq, stay_user, ...) at lines 425 and 536). Fix: refuse with not_approved, or return an error, when stay_user != place_user, or write the place rows under place_user.
- 成果物: crates/server/src/satellite_derived.rs:253
- 根拠: A satellite holds a 'stay' read approval from user A and a 'place' read approval from user B. GET /satellite/v1/place-periods matches A's stays against B's registered places and returns B's place names, attached to A's movements. The ledger then records B's place records as used under user_id A.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1 —— 再現: 承認の口は利用者を固定の `USER_ID` でしか書かない（`approvals.rs:637-645`）ので今の木では起きないが、承認の表は利用者の列を持ち（`migrations/202612031200_satellite_kinds.sql:176-178`）、`stay` と `place` を別の利用者で置くと `approve_both` は通していた。`satellite_derived.rs` の `approve_both` で 2 つの承認の利用者が違えば `not_approved` で断るようにし、2 つの口に `…_approvals_from_different_users_are_refused`（403 `not_approved`・記録の行 0）を足した。一致の検査を外した複製で 2 本とも落ちた（`.superpowers/sdd/logs/20261208-200923-ct.log`）
- 判定: ADDRESSED（re-review 1 @f28b1665d3cad705eecb876c72b22b1042f80af3）
- 判定: ADDRESSED（re-review 2 @c1e061a0313487d2ee1d12e23262070153e5df6e）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## R4. Each stay-places page redoes all earlier work, so read cost and ledger size grow quadratically. For every page, read_stay_places gathers every stay from the start of history up to the page's last stay, plus every place record, with no limit. It runs the full strip and coordinate-check pipeline on all of them and writes every one as a 'used' row in core.satellite_read_record. Paging through a long history with cursors re-reads and re-records the early stays on every page, and the ledger is append-only. Fix: write 'used' rows only for the stays this page newly needs, or carry incremental state, or bound the materials. At minimum, document and test the growth.
- 成果物: crates/server/src/satellite_derived.rs:400
- 根拠: A user has 10,000 derived stays and the satellite pages through them (10 pages). The server re-strips about 55,000 stay records in total and inserts about 55,000 'used' ledger rows plus 10 copies of every place record. These rows can never be removed because of the immutable triggers.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 指摘の増え方（ページごとに最後の滞在までの全部を読み、全部を `used` で残す）は欠陥でなく、仕様と設計が決めた振る舞い。spec `specs/satellite-platform/spec.md:10` が材料を「そのページの最後の滞在までの全部（`from` より前を含む）と場所の記録の全部」とし、台帳の `used` の行は「この材料の全部」と書く。`specs/data-sensitivity/spec.md:88` は材料にした記録 1 件ごとに `used` の行を残すと書き、これは本人の答え（`deep.md` Q2「計算に使った記録を全部残す」）である。design `design.md:141-146`（D14（仮））は帰結（1 ページあたりの `used` の行は前の滞在の数＋場所の記録の数）・採らなかった代わりの案・反転条件（8.1 の量の確かめで許せないと分かったとき）を書き、`design.md:172` の Risks にも同じ増え方がある。量は `tasks.md:104` の 8.1（realdata）が数える。増え方の試験は `ch38_stay_places_tests.rs` の `ch38_stay_places_stays_before_the_period_are_kept_in_the_ledger_as_used`（期間より前の滞在が `used` で残る）と、code-verify の B2（ページの滞在だけに絞ると 2 本落ちる）が固定している。指摘の直し（新しく要る滞在だけを `used` にする・材料を絞る）は Q2 と D14（仮）を覆すので、settle で直さない。反転条件は 8.1 が持つ
- 判定: ADDRESSED（re-review 1 @f28b1665d3cad705eecb876c72b22b1042f80af3）
- 判定: ADDRESSED（re-review 2 @c1e061a0313487d2ee1d12e23262070153e5df6e）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## R5. The comments describing `kinds` contradict each other and the code. The bind comment says 'リクエストした種類の番号 1 つ', but the derived endpoints write two kinds. The export column description (export.rs:551) says '計算に使った種類の番号の一覧', but records-endpoint rows store the requested kind. Refused derived requests (invalid_cursor or not_approved after approve_both) also store [stay, place] even though nothing was used. Fix: reword both descriptions, for example to 'the kinds this request referred to', and fix the bind comment.
- 成果物: crates/server/src/satellite_read.rs:228
- 根拠: Someone auditing the exported satellite_read_requests.jsonl sees kinds=[stay,place] on a not_approved or invalid_cursor row. Because the column description says 計算に使った種類, they conclude that data was used in a computation when none was.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1 —— 説明を「このリクエストが参照した種類」に揃えた。`satellite_read.rs` の bind のコメント（記録を読むエンドポイントは 1 つ・導いた結果の 2 つの口は `stay` と `place`・断った行も同じ）と `RequestRow::kinds` の doc、`export.rs` の `kinds` 列の説明（断った行も同じで、使ったかは記録の行の `role` で見る）。`cargo test -p ashiato-server -- ch38_ export st45_ access_` は 380 passed（`.superpowers/sdd/logs/20261208-201711-ct.log`）
- 判定: ADDRESSED（re-review 1 @f28b1665d3cad705eecb876c72b22b1042f80af3）
- 判定: ADDRESSED（re-review 2 @c1e061a0313487d2ee1d12e23262070153e5df6e）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## R6. Doc comments in lib.rs are attached to the wrong modules. '/// CH38: 台帳の列（エンドポイント・使った種類・役割）の移行と書き込み' sits on `mod ch38_calc_tests`, but it describes ch38_ledger_tests. The '/// 衛星が記録を読む門（ST45 / design D2）。' comment was moved onto `pub mod satellite_derived`, which leaves satellite_read without a doc comment and gives satellite_derived the wrong description. Fix: move the CH38 comment onto ch38_ledger_tests, restore the ST45 comment on satellite_read, and give satellite_derived its own CH38 description.
- 成果物: crates/server/src/lib.rs:61
- 根拠: rustdoc and code navigation say that satellite_derived is the ST45 records gate, and that ch38_calc_tests covers the ledger migration. This sends readers to the wrong module.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1 —— `lib.rs` の doc コメントを付け直した。CH38 の台帳の説明を `ch38_calc_tests` から `ch38_ledger_tests` へ移し、ST45 の「衛星が記録を読む門」を `satellite_read` に戻し、`satellite_derived` に CH38 の説明（本体が導いた結果の計算と読み出し）を付けた。`cargo fmt --check`・`cargo clippy -p ashiato-server --all-targets -D warnings` は rc=0
- 判定: ADDRESSED（re-review 1 @f28b1665d3cad705eecb876c72b22b1042f80af3）

## final review（1786b4d..5db13d8）

見た: SDD の final reviewer（`requesting-code-review` の `code-reviewer.md`）が `.superpowers/sdd/tasks/review-1786b4dd3..5db13d89f.diff` を読んだ。HEAD で `cargo test -p ashiato-server ch38_` を走らせて rc=0・60 passed（`.superpowers/sdd/logs/20261208-203552-ch38rev.log`）。判定は「With fixes」で、指摘はどれも Minor。Task の ⚠️ 12 件は全部確かめて、成り立つか実害なしだった。gather の `Filter`、`ROLE_USED`、除去の後の `payload` と `tz_offset_min`、D12 の `used` の試験、500 の経路、素の表と `raw` を読まないこと、access_log はどれも根拠つきで確かめた。申し送り（`docs/handoff/CH38.md`）は無い。

## R7. 導いた結果の 2 つの口で `invalid_query` で断った行の `kinds` が空になり、R5 で直した書き出しの説明「導いた結果のエンドポイントは stay と place。断った行も同じ」と合わない。空の配列になる分岐を固定する試験も無い
- 成果物: crates/server/src/satellite_derived.rs
- 根拠: `crates/server/src/satellite_derived.rs:340-346`（`:499` も同じ）。`row.kinds` に種類が入るのは `approve_both`（`:258`）の中だけで、`read_period` が落ちると `kinds` を空のまま `refuse` する。説明は `crates/server/src/export.rs:551`。`ch38_ledger_tests.rs` の 4 本は空の配列の行を断言していない（T1 F1）。台帳は追記のみなので、説明と合わない行が残り続ける（確かさ 3）
- kind: technical
- 提案: `read_period` より前に 2 つの種類の番号を引いて `row.kinds` に入れる（断る順は変えない）か、説明に「パラメータの誤りで断った行は空」と書き足す。どちらにしても `invalid_query` の行の `kinds` を断言する試験を 1 本足す
- 処置: fixed 6.1 —— `satellite_derived.rs` に `note_kinds` を足し、2 つの口の始め（`read_period` より前、断る順は変えない）で `stay` と `place` の番号を `row.kinds` に入れるようにした（`approve_both` は番号を受け取る）。`ch38_audit_tests.rs` に `ch38_audit_a_derived_request_refused_for_its_query_still_notes_both_kinds`（`from=x&to=y` で断った行の `kinds` が `[stay, place]`）を足した。`row.kinds = None` に壊すと落ちることを確かめた。`cargo test -p ashiato-server ch38_` は rc=0・63 passed（`.superpowers/sdd/logs/20261208-204253-ch38.log`）
- 判定: ADDRESSED（re-review 2 @c1e061a0313487d2ee1d12e23262070153e5df6e）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## R8. 導いた結果の本文を直列化できないと、空の本文のまま 200 を返す
- 成果物: crates/server/src/satellite_derived.rs
- 根拠: `crates/server/src/satellite_derived.rs:205-206`・`:485` の `serde_json::to_vec(..).unwrap_or_default()`。ST45 の R18 は「バイト列にできなければ空の列で返さず internal にする」と決めた（`crates/server/src/satellite_read.rs:671-673`）。今の型では失敗しないので実害は無いが、その前例と食い違う（T4 F4・T5 F5）（確かさ 3）
- kind: technical
- 提案: `map_err(|e| sqlx::Error::Encode(Box::new(e)))?` にして、失敗を internal に流す
- 処置: fixed 4.1 —— `stay_places_body`・`place_periods_body` を `Result<Vec<u8>, sqlx::Error>` にし、`unwrap_or_default()` を `map_err(|e| sqlx::Error::Encode(Box::new(e)))` に替えた（ST45 R18 と同じ。失敗は `serve` から internal の経路に乗り、トランザクションは commit されない）。今の型では失敗しないので試験は足していない。`cargo test -p ashiato-server ch38_` は rc=0・63 passed（`.superpowers/sdd/logs/20261208-204253-ch38.log`）
- 判定: ADDRESSED（re-review 2 @c1e061a0313487d2ee1d12e23262070153e5df6e）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## R9. 書き直しの失敗のログの名前と文言が記録を読む口のままで、導いた結果の口で落ちても `satellite_api.records.ledger` と出る
- 成果物: crates/server/src/satellite_api.rs
- 根拠: `crates/server/src/satellite_api.rs:594` の `internal_at("satellite_api.records.ledger", e)`。`:604` の「記録を読む口の読み出しの記録を書き直せない」も同じ。この経路は `read_endpoint` が 3 つの口で共有している（T4 F5）（確かさ 3）
- kind: technical
- 提案: 名前を `satellite_api.read.ledger` のような口に依らない名前にし、文言も口に依らない形にする
- 処置: fixed 6.1 —— `satellite_api.rs` の書き直しの失敗のログを `satellite_api.read.ledger` に、読み出しの記録の文言を「衛星が読む口の読み出しの記録を書き直せない」に替えた（3 つの口で共有の経路）。`cargo test -p ashiato-server ch38_` は rc=0・63 passed（`.superpowers/sdd/logs/20261208-204253-ch38.log`）
- 判定: ADDRESSED（re-review 2 @c1e061a0313487d2ee1d12e23262070153e5df6e）

## R10. `serve` の `satellite_read::begin` で落ちたとき、internal の台帳の行の `endpoint` が既定の `/satellite/v1/records` になる
- 成果物: crates/server/src/satellite_api.rs
- 根拠: `row.endpoint` を入れるのは `read_stay_places`・`read_place_periods` の中（`crates/server/src/satellite_derived.rs:340,499`）で、その前の `begin`（`crates/server/src/satellite_read.rs:246-256`）で落ちると、`record_internal` は既定のままの `endpoint` で書く。読み出しの記録の行は `read.route()` を使うので正しく、2 つの記録が食い違う。2 本の「書けない」試験は落ちる位置がこれより後なので、この経路を捕まえない（確かさ 3）
- kind: technical
- 提案: `read_endpoint` で `row.endpoint = Some(read.route())` を先に入れる（records は `None` のままでよい）。begin で落ちる場合を断言する試験を足す
- 処置: fixed 6.1 —— `satellite_api.rs` に `request_row(read)` を足し、`read_endpoint` が `serve`（`begin`）より前に `endpoint: Some(read.route())` の行を作るようにした。`begin` は試験で落とせないので、`ch38_audit_tests.rs` の `ch38_audit_an_internal_row_before_the_endpoint_runs_keeps_the_route` で、`request_row` の行を落ちたときと同じ `record_internal` で書き、3 つの口の `endpoint` がそれぞれの道になることを断言した。`request_row` を既定の行に戻すと落ちることを確かめた。`cargo test -p ashiato-server ch38_` は rc=0・63 passed（`.superpowers/sdd/logs/20261208-204253-ch38.log`）
- 判定: ADDRESSED（re-review 2 @c1e061a0313487d2ee1d12e23262070153e5df6e）

## R11. 書き出しの記録の行の列の説明が「返した記録」のままで、`role = used`（返していない、計算に使った記録）の行と合わない
- 成果物: crates/server/src/export.rs
- 根拠: `crates/server/src/export.rs:553-561`。見出しの「返した記録 1 件につき 1 行」、`ord` の「レスポンスの中の順」、`event_id`・`content_hash`・`repr_sha256` の「返した」。CH38 で `role` の列を足したので、`used` の行もこの表に入る。本人が書き出しを読むときの説明である（確かさ 3）
- kind: technical
- 提案: 「返したか、計算に使った記録 1 件につき 1 行」のように直す。`ord` の意味も `used` の行に合わせて書く
- 処置: fixed 6.1 —— `export.rs` の `SATELLITE_READ_RECORD_COLUMNS` の見出しを「返したか計算に使った記録 1 件につき 1 行」に、`ord`（returned はレスポンスの中の順・used は集めた順）・`event_id`・`content_hash`・`repr_sha256`（used は同じ形でバイト列にしたもの）を `used` の行に合う説明に直した。`cargo test -p ashiato-server ch38_` は rc=0・63 passed（`.superpowers/sdd/logs/20261208-204253-ch38.log`）
- 判定: ADDRESSED（re-review 2 @c1e061a0313487d2ee1d12e23262070153e5df6e）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## R12. D10 の並びのうち「最初に居た日が同じなら `place_id` の順」（spec の SHALL の 1 文）を固定する試験が無い
- 成果物: crates/server/src/ch38_place_periods_tests.rs
- 根拠: `openspec/changes/ch38-satellite-derived-reads/specs/satellite-platform/spec.md:91`。`ch38_place_periods_are_ordered_by_first_day`（`crates/server/src/ch38_place_periods_tests.rs:199-220`）の 3 か所は、最初に居た日がどれも違う（T5 F4）（確かさ 3）
- kind: technical
- 提案: 同じ日に始まる登録した場所と名前の無い所を置き、`place_id` の順（`Uuid` の順）で並ぶことを断言する 1 本を足す
- 処置: fixed 5.1 —— `ch38_place_periods_tests.rs` に `ch38_place_periods_on_the_same_first_day_are_ordered_by_place_id` を足した（同じ日に始まる登録した場所 2 つと名前の無い所 1 つが `place_id` の順）。`sort_periods` を `first_day` だけに壊すと落ちることを確かめた。`cargo test -p ashiato-server ch38_` は rc=0・63 passed（`.superpowers/sdd/logs/20261208-204253-ch38.log`）
- 判定: ADDRESSED（re-review 2 @c1e061a0313487d2ee1d12e23262070153e5df6e）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## final review（1786b4d..93ec990）

見た: SDD の final reviewer（`requesting-code-review` の `code-reviewer.md`）が `.superpowers/sdd/tasks/review-1786b4dd3..93ec99016.diff` を読んだ（2 回目。R7〜R12 の直し e22f24707 と f28b1665d を中心に、ブランチ全体を見た）。HEAD で次を走らせ、どれも rc=0 だった。
- `cargo test -p ashiato-server ch38_`: 63 passed（`.superpowers/sdd/logs/20261208-210043-t.log`）
- `st45_ st42_ access_ export st38_declare_ places_tests`: 540 passed
- `cargo fmt --check`・`clippy -D warnings`・`tools/check-log-private.sh`・`tools/check-satellite-contract.sh`

判定は「With fixes」で、指摘はどれも Minor。最新の直しは新しい不具合を持ち込んでいない。Task の ⚠️ 11 件は全部確かめ、成り立つか実害なしだった。T3 の nonce の補完は、今は実害が無い。ただし `parse_place_record` の規則を厳しくすると、黙って `None` になる。申し送り（`docs/handoff/CH38.md`）は無い。

## R13. R12 の試験は、`sort_periods` を壊しても 1/6 の回は通る
- 成果物: crates/server/src/ch38_place_periods_tests.rs
- 根拠: `crates/server/src/ch38_place_periods_tests.rs:221-253` の `ch38_place_periods_on_the_same_first_day_are_ordered_by_place_id`。`place_id` は毎回作り直す乱数（`register`・`stay_at`）。`sort_periods` を `first_day` だけの安定ソートに壊すと、並びは `derive` が出した順（station → cafe → unnamed）のまま残る。乱数の順がたまたまこれと一致すると、壊しても通る（3 つの並びのうち 1/6）。処置の「壊すと落ちることを確かめた」は 1 回の実行の結果にすぎない（確かさ 3）
- kind: technical
- 提案: 期待の順が `derive` の出す順と必ず違うように組む（同じ日の中で、後に作った場所ほど `place_id` が小さくなるまで作り直す、など）。または、壊した版の順と期待の順が違うことを試験の中で `assert_ne!` する
- 処置: fixed 5.1 —— `sort_periods` を `pub(crate)` にし、`ch38_place_periods_tests.rs` に純粋な試験 `ch38_place_periods_sort_breaks_a_tie_on_the_first_day_by_place_id` を足した。決まった識別子（`Uuid::from_u128`）で、同じ日の中を識別子の大きい順・登録した場所 → 名前の無い所の順に入れ、期待の順と必ず違う入力にした。乱数に依らず、`first_day` だけの安定ソートに壊すと毎回落ちる（`.superpowers/sdd/logs/` の `*-ch38mut.log` で FAILED を確かめ、元に戻した）。`cargo test -p ashiato-server ch38_` は rc=0・64 passed（`.superpowers/sdd/logs/20261208-211538-ch38.log`）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## R14. R10 の試験は `read_endpoint` の呼び口を固定していない
- 成果物: crates/server/src/ch38_audit_tests.rs
- 根拠: `crates/server/src/ch38_audit_tests.rs:590-621` の `ch38_audit_an_internal_row_before_the_endpoint_runs_keeps_the_route` は、`request_row` を直に呼んで `record_internal` に渡すだけである。`crates/server/src/satellite_api.rs:592` の `let mut row = request_row(read);` を `RequestRow::default()` に戻しても、この試験は通る。通常の経路では `read_stay_places:354`・`read_place_periods:518`（`crates/server/src/satellite_derived.rs`）が `endpoint` を入れ直すので、ほかの試験でも捕まらない。`begin` を試験で落とせない制約は理解できる（確かさ 2）
- kind: technical
- 提案: `read_endpoint` が `request_row` を通ることを固定する。たとえば、行を組む所を `read_endpoint` から試験で呼べる 1 つの関数に寄せ、その関数を試験から呼ぶ。または、`begin` の前に落とせる差し込み口（試験の時だけ有効）を設ける。どちらも過剰なら、制約を処置に書いて却下する
- 処置: fixed 6.1 —— R15 と合わせて、`satellite_derived.rs` の `read_stay_places`・`read_place_periods` の `row.endpoint = Some(...)` を消した。台帳の行の `endpoint` は `read_endpoint` の `request_row(read)` だけが入れるので、それを `RequestRow::default()` に戻すと、導いた結果の口の通常の行が既定の記録を読む口になり、`ch38_audit_the_request_row_keeps_endpoint_and_used_kinds` など 6 本が落ちる（壊して確かめ、元に戻した）。R10 の試験のコメントにこのことを書き足した。`cargo test -p ashiato-server ch38_` は rc=0・64 passed（`.superpowers/sdd/logs/20261208-211538-ch38.log`）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## R15. 台帳の行の `endpoint` の正本が 3 か所に分かれている
- 成果物: crates/server/src/satellite_derived.rs
- 根拠: `request_row`（`crates/server/src/satellite_api.rs`）を足した今は、`crates/server/src/satellite_derived.rs:354,518` の `row.endpoint = Some(...)` が重複している。さらに、`crates/server/src/satellite_read.rs:200` の `RECORDS_ENDPOINT` と `crates/server/src/satellite_api.rs:378` の `RECORDS_ROUTE` は、同じ文字列を持つ別の定数である。片方だけ変えると、台帳と読み出しの記録が食い違う（確かさ 3）
- kind: technical
- 提案: 定数を 1 つに寄せる（`satellite_read.rs` が `satellite_api::RECORDS_ROUTE` を使う、など）。口の中での再代入は消すか、「`request_row` と同じ値」とコメントする
- 処置: fixed 6.1 —— `satellite_read.rs` の `RECORDS_ENDPOINT` を消し、既定の道を `crate::satellite_api::RECORDS_ROUTE` から取る。`satellite_derived.rs` の口の中での `endpoint` の入れ直し 2 か所を消し、道の正本を `request_row`（`Read::route`）だけにした。`RequestRow::endpoint` の doc も合わせた。`cargo clippy -p ashiato-server --all-targets -- -D warnings` rc=0。`cargo test -p ashiato-server ch38_` は rc=0・64 passed（`.superpowers/sdd/logs/20261208-211538-ch38.log`）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）

## R16. 書き出しの `returned` 列の説明「返した記録の件数」が、導いた結果の 2 つの口と合わない
- 成果物: crates/server/src/export.rs
- 根拠: `crates/server/src/export.rs:543` の `("returned", "返した記録の件数")`。導いた結果の口は、この列に返した滞在の数（`crates/server/src/satellite_derived.rs:455` の `stays.len()`）と場所の数（`:557` の `periods.len()`）を書く。どちらの口も記録は 1 件も返していない。R5・R11 と同じ種類の、本人が読む説明の食い違いである（確かさ 3）
- kind: technical
- 提案: 説明を「返した件数（記録を読む口は記録、滞在の場所は滞在、場所ごとの期間は場所の数）」のように直す
- 処置: fixed 6.1 —— `export.rs` の `returned` の説明を「返した件数（記録を読むエンドポイントは記録の数、滞在の場所は滞在の数、場所ごとの期間は場所の数）」に直した（変更の spec の data-sensitivity の文言「返した件数（記録の数、滞在の場所では滞在の数、場所ごとの期間では場所の数）」に合わせた）。`cargo test -p ashiato-server -- st45_ export` は rc=0・298 passed（`.superpowers/sdd/logs/20261208-212202-st45.log`）
- 判定: ADDRESSED（re-review 3 @de7b1307b83111cfdc81285344cabf6d85d5880a）
