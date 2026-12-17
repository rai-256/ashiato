# CH42 仕様レビュー（ch42-fix-flaky-ch34-413-test）

レビューした日: 2026-12-12。軽い路（`lane.json` の reason: same）、`skip_specs: true`、design.md と explain.md は無い。

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate ch42-fix-flaky-ch34-413-test --strict` | valid（rc=0。skip_specs のため delta は 0 件で受理） |
| `python3 scripts/check_chain.py .` | chain: OK（rc=0。warn 1 件は FR-109 で、この change とは関係しない） |
| `python3 scripts/check_scenarios.py . ch42-fix-flaky-ch34-413-test` | scenarios: OK（rc=0。担保あり 4204 / 4206。人間の確認待ち 2 件と warn はこの change とは関係しない） |
| `python3 scripts/review_triage.py . ch42-fix-flaky-ch34-413-test` | triage: OK（指摘 0 / 仮決め 0 / 要件へ戻すもの 0） |
| `python3 scripts/spec_overlap.py candidates . ch42-fix-flaky-ch34-413-test` | `[]`（候補 0 件） |
| `python3 scripts/wording.py proposal.md tasks.md docs/changes/CH42.md` | rc=0、出力なし |

tasks の検証コマンドを手で走らせた結果:
- 1.1 の 1 つ目（python の静的な検査）: 今の木で rc=1。`git show 0885af99a:crates/server/src/ch34_tests.rs` を一時ディレクトリに置いた版で rc=0。その版から 2 つ目の assert を消すと rc=1（assert が消えれば落ちる）
- 1.4（触ったパスの検査）: 今の上流の木で rc=0（差分は `docs/changes/CH42.md` と change のディレクトリだけ）
- 1.1 の 2 つ目・1.2・1.3（cargo）: 走らせていない。この作業ツリーには `.env` も `target/` も無く、この木の port の DB の容器も動いていない（`docker ps` に ch42 の容器が無い）。コマンドの形だけを読んだ: crate 名 `ashiato-server` は `crates/server/Cargo.toml` と合う。`ch34_` に当たる試験は 4 本あり（`ch34_tests.rs:38,46,56,67`）、`-ge 4` と合う

## R1. 依頼の「同じ型」の外で、同じ仕組みで揺れうる試験がある（st59 の読み出しの記録の件数）。洗い出しが「WHERE の無い count(*)」に限っているので拾っていない
- 成果物: openspec/changes/ch42-fix-flaky-ch34-413-test/proposal.md（「同じ型の試験の洗い出し」）、docs/changes/CH42.md（「壊してはいけないもの」の 3 つ目、「価値」）
- 根拠:
  - `crates/server/src/st59_tests.rs:1058` `st59_both_changes_are_access_logged` は回の database（`testdb::pool()`、`st59_app()` も `st59_tests.rs:145` で `testdb::pool()`）で、`core.access_log` の `route='/web-password' AND outcome='forbidden' AND status=403` と `route='/collector-token' AND outcome='forbidden' AND status=403` を前後で数え、`count == old + 1` を求める。絞り込みは試験ごとに固有ではない（利用者や衛星の識別子で絞っていない）
  - `crates/server/src/satellite_routes_tests.rs:123` `every_route_refuses_satellite` も回の database（`testdb::pool()`、:133）を使う。内部の API の全部の操作（`ApiDoc::openapi()`。`/web-password` は `web_session.rs:721`、`/collector-token` は `web_session.rs:1203` で契約に載っている）を衛星の資格情報で呼び、1 つの操作につき `('<path>', 'forbidden', 403)` の行を `core.access_log` に 1 行書く（:156-180 の assert がその行を確かめている）
  - st59 の試験は環境変数の錠（`st55_tests::env_lock()`）で互いを順に走らせるが、`every_route_refuses_satellite` はその錠を取らない。どちらも同じ lib の試験の実行ファイルに入り（`lib.rs:285`, `lib.rs:364`）、並んで走る。st59 の試験が前後で数える間に `every_route_refuses_satellite` が走ると `old + 2` になって落ちる。ch34 と同じ仕組みの揺れ（実際に落ちたのは確かめていない。読んで分かる競合）
  - proposal の洗い出しは「`count(*)` で `WHERE` の無いもの」だけを見ている。WHERE はあっても試験ごとに固有でない絞り込み（上の st59）と、`fetch_all(..).len()` の形は見ていない。同じ見方で回の database の試験を見直したところ、ほかの `WHERE` 付き・`.len()` の比べ（`authored_rule_tests.rs:127`、`purge_hidden_tests.rs:379`、`satellite_access_tests.rs:172`、`stay_tests.rs`、`withhold_tests.rs`、`day_tests.rs`、`purge_nested_day_tests.rs`）は試験ごとの利用者（`testdb::user()` は `testdb.rs:853` で毎回 `Uuid::new_v4()`）・衛星・id で絞っていて揺れない。st59 の 3 本のうち、`st59_both_rejection_statuses_are_recorded`（409 / 400 / 401 / 429）と `st59_both_write_failure_returns_not_saved`（204 / 200 / 500）は、ほかに同じ組の行を書く試験が錠の外に見当たらなかった
  - 依頼の「同じ型」の定義は「回の database の全体の行数を前後で数える」なので、proposal の「全体の行数を前後で比べるのは ch34 の 1 本だけ」は定義どおりに読めば正しい。ただ、価値（「全体の `cargo test` を完了の証跡にする change が無関係の赤で止まらない」）はこの 1 本を残すと満たしきれない。tasks 1.2 は「ch34 以外の試験が揺れても直さずに上流へ返す」なので、1.2 がこれで落ちると change が差し戻される
- kind: defer
- kind の見直し（上流）: premise から defer に変えた。依頼の型の定義どおりなら洗い出しの前提は正しく、指摘の中身は範囲を広げる提案のため
- 処置: rejected: 依頼の型は「回の database の全体の行数を前後で数える」（docs/changes/CH42.md:25）で、st59 の試験（crates/server/src/st59_tests.rs:1058）はその外。範囲を広げると本人の同意の外になるので入れず、受け皿 #497（寝かせ中）に置いた。proposal の「型の外の残り」と tasks 1.2 に書いた。完了の判定（全体の cargo test を 2 回）は、この競合が実際に落ちたのを見ていないので成り立つ。1.2 で落ちたら上流へ返す
- 提案: 依頼の範囲の差分（「同じ型」に、試験ごとに固有でない条件で絞って前後で数える試験も入れるか）を人間に聞く。入れないなら proposal の洗い出しに「型の外だが同じ仕組みで揺れうる: `st59_both_changes_are_access_logged` × `every_route_refuses_satellite`」と書き、受け皿（または別の change）へ送る。CH42.md の「ほかの試験と testdb.rs: 触れない」の根拠の文（「ch34 の 1 本だけだった」）も、どの定義で数えたかを添える

## R2. 1.3 は「CI の rust の job と同じ」と書くが、コマンドは CI と違う
- 成果物: openspec/changes/ch42-fix-flaky-ch34-413-test/tasks.md（1.3）
- 根拠: `.github/workflows/ci.yml:157-158` は `cargo fmt --all --check` と `cargo clippy --workspace --all-targets -- -D warnings`。tasks 1.3 は `cargo clippy -p ashiato-server --all-targets --locked -- -D warnings`（server の crate だけ）。触るのは `crates/server/src/ch34_tests.rs` だけなので、server の crate に絞っても検証の効きは変わらない。違うのは「同じ」という文だけ
- kind: technical
- 処置: fixed 1.3
- 提案: 「CI の rust の job と同じ」を「CI の rust の job の、server の crate の分」に直す（コマンドは変えなくてよい）

## R3. 「同じ口を使っている」の「口」が何を指すか読めない
- 成果物: openspec/changes/ch42-fix-flaky-ch34-413-test/proposal.md:46
- 根拠: 「ほかの多くの試験が既に同じ口を使っている」。指しているのは `testdb::isolated()` の関数だが、このリポジトリでは「口」を API の操作（`/ingest` の「取り込み口」など）にも使うので、どちらか読めない。`wording.py` の網には掛からない
- kind: technical
- 処置: fixed proposal.md
- 提案: 「同じ `testdb::isolated()` を使っている」と書く（重大度は低）

## 観点ごとの確かめ

- 観点 1: 該当なし（確かめた範囲: deep.md は軽い路の機械の申告の写しで、本人の答え・効く先・数値の決定が無い。要件定義書は凍結されているが、この change は要件にも正典にも触れない（`satisfies: []`、`capability: []`、skip_specs））
- 観点 2: 該当なし（確かめた範囲: specs の delta が無い。守る Scenario は正典 `record-envelope/spec.md:1460-1464`「上限を 1 バイト超える本文は 413 になる」（THEN 413、AND 記録は 1 件も格納されていない）で、tasks 1.1 の静的な検査が印 1 個と 2 つの assert（`StatusCode::PAYLOAD_TOO_LARGE`・`event_rows(&app).await, before`）が残ることを見る。2 つの assert は Scenario の THEN と AND に 1 対 1 で合う）
- 観点 3: 該当なし（確かめた範囲: design.md は無い。proposal の Capabilities は新規・変更とも「なし」、`specs/` も無く、CH42.md の `capability: []` と合う。INDEX の capability 表に当たる行は無い）
- 観点 4: R2 のほかは該当なし（確かめた範囲: 1.1〜1.4 がどれもコマンドと rc=0 の終了条件を持つ。1.1 の 1 つ目は今の木で rc=1、0885af99a の版で rc=0。1.1 の 2 つ目は `-- --list` で 4 本以上を見る。順は 直す → 1 本 → 全体を 2 回 → lint → パスの検査で、依存に逆らう順は無い。人間の確認待ちが要るものは無い（画面も実機も無い））
- 観点 5: R1 のほかは該当なし（確かめた範囲: change なので `docs/changes/CH42.md` を見た。完了の判定は空でなく、依頼の完了の判定（verify-run で全体の `cargo test` を 2 回以上・merge 後に CH41 を retry）を両方含み、tasks 1.1〜1.4 と 1 対 1 で合う。壊してはいけないもの（`/ingest` の 413 と何も格納しないこと）は正典の Scenario と既存の試験がそのまま担保し、tasks の Global Constraints が印・本文の大きさ・2 つの assert を残すことを求める。依頼の範囲を越える足し分は無い（製品のコード・`testdb.rs`・ほかの試験に触れない））
- 予定のパスと Global Constraints の整合（依頼の (3)）: 該当なし。`lane.json` の paths（`crates/server/src/*_tests.rs`・`crates/server/src/testdb.rs`）は Global Constraints の許す範囲（`crates/server/src/ch34_tests.rs` と change の文書）を含む上位集合で、Global Constraints が狭める向きだけ。`testdb.rs` は lane では許すが tasks では「触れる前に止めて上流へ返す」で、lane の申告の理由（「isolated() に手を入れる必要が出たときのため」）と食い違わない。1.4 の正規表現は Global Constraints の列挙と同じ（`docs/briefs/CH42`・`.superpowers/` を数えないことも同じ）
- 観点 6: 該当なし（`spec --answers` の呼び出しではない）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: R3 のほかは該当なし（確かめた範囲: proposal.md・tasks.md・CH42.md の新しく書いた文。`wording.py` は rc=0）
- 観点 9: 該当なし（explain.md が無い。reason: same では書かない規則）
