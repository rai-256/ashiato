<!-- 処置の判定: re-review -->

# CH48 code-verify（ch48-st27-ai-as-satellite）

対象: HEAD `205dc8a22`（base `ae1d15106`）。作業ツリーは検証の前後とも clean（`git status --porcelain` 空・`git diff | sha256sum` = `e3b0c442…`。壊した箇所はすべて元に戻した）。

## 申告: 7/7（Task 1: 1.1〜1.3、Task 2: 2.1〜2.4 がすべて `[x]`）

| 項目 | 検証コマンド（要旨） | 実測 | 一致 |
|---|---|---|---|
| 1.1 | `cargo test -p ashiato-server ch48_` ＋ `-- --list` が 6 本以上 | rc=0。6 passed（ログ `20261220-191901-ct.log`）、`--list` も 6 本 | 一致 |
| 1.2 | `cargo test -p ashiato-server st45_` ＋ 40 本以上 | rc=0。`--list` で 88 本 | 一致 |
| 1.3 | `python3 scripts/check_scenarios.py . ch48-st27-ai-as-satellite` | rc=0、`scenarios: OK`（warn 3 件はどれも CH48 の外のファイル） | 一致 |
| 2.1 | stories.json・INDEX・ST27.md の requires と題、make_story で作り直した結果との `diff -r` | rc=0 | 一致 |
| 2.2 | FR-58/59/60 の印 3 件 ＋ `check_chain.py` ＋ `openspec validate --strict` ＋ `spec_merge.py dropped` | rc=0（chain OK・valid・dropped []） | 一致 |
| 2.3 | 触ったファイルが許された範囲の中だけ | rc=0 | 一致 |
| 2.4 | `lib.rs` は宣言 2 行だけ・`st45_read_tests.rs` は `pub(crate)` を付けただけ | rc=0（`git diff ae1d15106` でも `lib.rs` +2 行、`st45_read_tests.rs` は 1 行の `pub(crate)` だけ） | 一致 |

## 手ごとの結果

- **手 1（固定値を別に計算し直す）**: 試験が前提にしている最初の承認を、migration `202612031200_satellite_kinds.sql` から別に読んだ。ローカル AI は `subjective`・`location` を持ち、外部 AI は `location` を持って `subjective` を持たない。試験の GIVEN と一致した。ハッシュのような直書きの期待値は無い。
- **手 2（ガードをわざと壊す）**: 結果は下の表のとおり。どれも元に戻した。

| 壊したもの | 走らせたもの | 結果 |
|---|---|---|
| M1 `satellite_read.rs:581` 付近で `withheld_at IS NULL` と同じハッシュ・同じ訪問の印の除外を消した | `cargo test ch48_external_ai` | rc=101。left 2 件 / right 1 件で落ちた |
| M2 router に `/ai/query`（`records_get`）を足した | ch48_ 7 本（＋一時の探り） | ch48_ は rc=0。探りの試験では 403（衛星の資格情報は内部の道を通らない）で、記録は返らなかった。st42 は M5 で落ちた |
| M3 router に `/satellite/v1/ask`（`records_get`）を足した | ch48_ 7 本・`satellite_` 69 本・`check-satellite-contract.sh`・`check-openapi.sh` | すべて rc=0。探りの試験では 200 で記録を返した。**`st42_routes_match_both_contracts_health_and_version_catchers` だけが rc=101**（`lib.rs だけにある path: ["/satellite/v1/ask"]`）で捕まえた |
| 契約の写し a: 操作の `parameters` に `q` を足した | ch48 の契約の 2 本 | word_search が FAILED |
| 契約の写し b: パスの段の `parameters` に `q` を足した | 同上 | **2 本とも ok（すり抜けた）**。ただし `check-satellite-contract.sh` が rc=1 で止める。出力は `docs/satellite-api/v1/openapi.json` と `generated/v1/openapi.json` の diff（`@@ -429,16 +429,7 @@`）で、生成物とずれたファイルが落ちた。手で書き換えた形は入らないので、指摘にしない |
| 契約の写し c: `paths` を空にした | 同上 | 2 本とも FAILED（空なら緑になる、ということは無い） |
| 契約の写し d: `/satellite/v1/MCP` を足した | 同上 | mcp の試験が FAILED（大文字と小文字を区別しない） |
| M5 router に `/satellite/v1/mcp`（GET・POST とも `records_get`）と `/ai/query` を同時に足した | `cargo test ch48_mcp_paths` と `st42_routes_match` | **ch48_mcp_paths は rc=0・1 passed（すり抜けた）**。st42 は rc=101（`lib.rs だけにある path: ["/ai/query", "/satellite/v1/mcp"]`）→ R2 |
| M4 `satellite_read.rs` の `insert_request` を、1 回の読み出しでリクエストの行を 2 行書く形にした | `cargo test ch48_local_ai_read_records` と `st45_` | **ch48 は rc=0（すり抜けた）**。st45_ は rc=101（8 本が FAILED。例: `st45_audit_read_leaves_time_satellite_credential_kind_and_period` left 4 / right 2）→ R1 |

- **手 3（Scenario と試験の突き合わせ）**: `check_scenarios.py` は rc=0。6 本の印の先を 1 本ずつ読んだ。5 本は Scenario が言っていることを見ている。「AI の衛星が読んだ記録は、ほかの衛星と同じ台帳に残る」だけは、「1 行増え」「そのリクエストの行を指す記録の行」を見ていない（R1）。契約を読む 2 本は、Scenario が契約の階層の主張なので階層は合っている。本体の router との結びつきは、既存の st42 の試験が持っている（M3・M5）。「AI の資格情報で MCP の URL パスを呼んでも、記録は返らない」の試験は、その道に記録を返すハンドラを付けても緑のままだった（R2）。
- **手 4（本人の決定が試験で固定されているか）**: 依頼の本人の決定を 1 件ずつ見た。
  - 語の検索を入れない: `ch48_satellite_contract_has_no_word_search_endpoint`（契約の写し a で落ちる）
  - 本体に MCP を足さない: `ch48_internal_and_satellite_contracts_have_no_mcp_endpoint`（d で落ちる）と、st42 の router と契約の突き合わせ（M5 で落ちる）。`ch48_mcp_paths_…` は M5 でも落ちなかった（R2）
  - ST27 の requires を `[ST45]`、ST36 を `[ST26]` のまま: 2.1 の assert
  - FR の印: 2.2 の件数 3

  値を変えても全部通ってしまうものは見つからなかった。
- **手 5（`[x]` と実体）**: 7 項目すべてで、コマンドと試験の名前が実在し、rc=0 だった。`cargo test --test` の形は使っていない。
- **手 6（隙間）**: この change は試験と文書だけで、本番のコードには触れていない（2.4 と `git diff` で確認）。記録が失われる道は増えていない。資格情報を付けて MCP の 4 つの道を呼ぶと、2xx でなく、台帳の記録の行も増えない（試験は通った）。
- **手 7: 該当なし**（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/ch48-st27-ai-as-satellite` → `[]`、rc=0）

## R1. 台帳の Scenario の試験が、リクエストの行が「1 行」増えたことと、記録の行がそのリクエストを指すことを見ていない
- 成果物: crates/server/src/ch48_ai_satellite_tests.rs / openspec/changes/ch48-st27-ai-as-satellite/specs/satellite-platform/spec.md
- 根拠: 実行したもの: M4（`satellite_read.rs` の `insert_request` が 1 回で 2 行書く）を入れて `cargo test -p ashiato-server ch48_local_ai_read_records` を走らせると、rc=0・1 passed だった。tasks 1.1 の「増えた 1 行の…を見る」という申告と合わない。同じ壊し方で `st45_` は rc=101（8 本 FAILED）なので、衛星一般としては既存の試験が担保している。ただ、AI の資格情報で Scenario が言っている「1 行増え」を固定している試験は無い。原因（読んだだけで、壊しては確かめていない）: `ch48_ai_satellite_tests.rs:90` の `fetch_one` は `ORDER BY seq` の最初の行だけを取る。種類は `:86` の `kinds[1]` だけを見ている。記録の行の問い合わせ（`:109` まで）は、衛星の ID で JOIN して数えるだけ
- kind: technical
- 処置: fixed 1.1
- 提案: リクエストの行を `fetch_all` で取り、`len()==1` を assert する。記録の行の `request_seq` がその行の `seq` と同じことも assert する。`kinds` は配列全体（`= ARRAY[location の id]`）を比べる
- 判定: ADDRESSED（re-review 1 @78ab9a7b4056f41c118fa165991581203db0f91f）
- 判定: ADDRESSED（re-review 2 @b0acc54153f483640b089a70676c93e45aa16f50）

## R2. MCP の URL パスの試験は、その道に記録を返すハンドラを付けても落ちない
- 成果物: crates/server/src/ch48_ai_satellite_tests.rs / openspec/changes/ch48-st27-ai-as-satellite/specs/satellite-platform/spec.md
- 根拠: M5（`lib.rs` の router に `.route("/satellite/v1/mcp", get(satellite_api::records_get).post(satellite_api::records_get))` を足した）で `cargo test -p ashiato-server ch48_mcp_paths` を走らせると、rc=0・1 passed だった。試験はクエリ無しで呼ぶので、記録を返すハンドラでも 2xx にならずに緑になる。M3 では同じハンドラがクエリ付きで 200 と記録を返した。この壊し方を捕まえたのは既存の `st42_routes_match_both_contracts_health_and_version_catchers`（rc=101）だけ。ch48 の試験そのものは、MCP の道が無いことを見ていない
- kind: technical
- 処置: fixed 1.1
- 提案: 試験に、その資格情報で読める期間のクエリ（`kind`・`from`・`to`）を付けて呼ぶ。または、Scenario の主張を守るものとして st42 の router と契約の突き合わせを名指し、tasks の検証に加える
- 判定: ADDRESSED（re-review 1 @78ab9a7b4056f41c118fa165991581203db0f91f）
- 判定: ADDRESSED（re-review 2 @b0acc54153f483640b089a70676c93e45aa16f50）

## code-verify の結論
- 結論: 不一致（2 件。R1・R2）。検証コマンドは 7/7 rc=0。R1: 台帳の試験は、1 回の読み出しで 2 行書いても緑（tasks 1.1 の申告と合わない。衛星一般としては st45_ が担保）。R2: MCP の道の試験は、その道に記録を返すハンドラを付けても緑（st42 だけが捕まえる）
- 確かめた範囲: 1.1〜2.4 の検証コマンドをすべて実行した。M1〜M5 と契約の写しの 4 通り（a〜d）をわざと壊して、ch48_・st45_・satellite_・st42_・collector_scope_・check-satellite-contract.sh・check-openapi.sh を走らせ、元に戻した。最初の承認を migration から別に読んだ。requirements・handoff・stories の印と requires を grep で確かめた
- 見ていない範囲: 実機と本物の AI の衛星（ST27 で作るもの）、CI の全体の job（cargo test の全体・web・Android）、`check_scenarios.py` の warn 3 件（CH48 の外）

## /code-review（ae1d151..8c5cebf）

見た: Claude Code の組み込みの `/code-review`（0 件）。写しは scripts/code_review_record.py

指摘なし
