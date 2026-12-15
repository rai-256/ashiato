<!-- 処置の判定: re-review -->
# ST38 code-verify（`af950bc82`。コードは証跡の head `e5c33f8d6` と同じ。それ以降の commit は文書と証跡だけ）

## 申告: 11/11（Task 1〜11 が `[x]`。12.1 は人間の確認待ち）・検証コマンド一覧

| Task | 検証コマンド（tasks.md のとおり） | 実測 rc | 一致 |
|---|---|---|---|
| 1.1 | `cargo test -p ashiato-server st38_registry_` + `--list` ≥ 11 / `tools/check-migrations.sh` / `tools/check-openapi.sh` | 0（11 本）/ 0 / 0 | 一致 |
| 2.1 | `st38_myactivity_` ≥ 2 / `cargo test … archive_` | 0（3 本）/ 0（249 passed） | 一致（ただし R4） |
| 3.1 | `st38_reassign_` ≥ 9 / `check-openapi.sh` | 0（10 本）/ 0 | 一致 |
| 4.1 | `st38_issue_` ≥ 4 / `satellite_` / `check-openapi.sh` / `tools/smoke.sh` | 0（4 本）/ 0（53 passed）/ 0 / 0 | 一致 |
| 5.1 | `st38_declare_` ≥ 8 / `satellite_routes` と `st42_` / `check-satellite-contract.sh` / `--self-test` | 0（9 本）/ 0 / 0 / 0 | 一致 |
| 6.1 | `st38_approve_` ≥ 19 / `check-openapi.sh` | 0（20 本）/ 0 | 一致 |
| 7.1 | `st38_pending_` ≥ 9 と `satellite_` | 0（9 本）/ 0 | 一致 |
| 8.1 | `tools/check-immutable.sh` / `st38_export_` ≥ 1 と `export_` | 0 / 0（1 本・199 passed） | 一致（ただし R2） |
| 9.1 | e2e `st38-approvals.spec.ts settings-satellites.spec.ts` / `grep -c "// Scenario:"` ≥ 20 / `npx tsc --noEmit && npx vitest run && npm run lint` | 0 / 0（25）/ **1** | **不一致（R1）** |
| 10.1 | e2e `st38-approvals.spec.ts st59-change-secrets.spec.ts` / `grep -c` ≥ 25 | 0 / 0（25） | 一致 |
| 11.1 | `cargo fmt --check && cargo clippy -D warnings && cargo test --workspace` / 検査 5 本と `check_scenarios.py` / `smoke.sh` / e2e 全体 | 0 / 0 / 0 / 0（303 passed） | 一致 |

- 9.1 と 10.1 の e2e は、3 つのファイル（`st38-approvals`・`settings-satellites`・`st59-change-secrets`）をまとめて 1 回で走らせた。42 passed・rc=0
- tasks.md の cargo の検証コマンドは `--list` で本数を数えるが、本数は別に 1 回数えた（上の括弧の値）。cargo の試験は、各コマンドを書かれたとおりに `scripts/quiet-run` で走らせた
- `cargo test -p ashiato-server st38_` は 67 passed（rc=0）

## 手ごとの結果

- 手 1: spec の表を python で独立に読み、移行を当てた開発用の DB（`ashiato`）の実体と突き合わせた。論理ソースは、縦串が足した `seed-location` を除いて比べた。結果は、割当て 27 本・最初の承認 23 行・欄の表 32 行・種類 17 個（名前と表示名の組）とも一致（`True`）。st38 の試験に、直書きのハッシュの期待値は無い。
- 手 2: 一時的に壊して、試験が落ちるかを見た。毎回元に戻し、`git status --porcelain` と `git diff` が壊す前と同じことを確かめた。
  - 承認の口のパスワードの照合を外した → `st38_approve_` が 5 本落ちた
  - 発行の口のパスワードの照合を外した → `st38_issue_` が 3 本落ちた
  - 選び直しの口のパスワードの照合を外した → `st38_reassign_` が 2 本落ちた
  - 選び直しを `c03-myactivity-` に限る分岐を外した → 1 本落ちた
  - 衛星を外すときの承認の取り消しを外した → `st38_pending_` が 1 本落ちた
  - 最初の承認の表に、外部 AI の `search-watch` を足した → 5 本落ちた
  - 欄の表から `parsed` `*#coords` を抜いた → `st38_registry_` が 2 本落ちた
  - 宣言の門のうち、印を消す UPDATE を断る部分を潰した → `check-immutable.sh` も `st38_` の 67 本も **rc=0**（R2）
  - 製品名の一覧を狭めた → 67 本とも rc=0（R4）
  - アプリの接続で直に撃った。`core.data_kind` の名前の UPDATE、`core.initial_approval_applied` の DELETE と TRUNCATE は、どれも `permission denied` で断られた
- 手 3: `check_scenarios.py` は `scenarios: OK`（rc=0）。印の先まで読んだのは次の 6 本で、ほかの 83 本は機械の突き合わせと試験の通過までしか見ていない。
  - 層が合っていた:
    - 「本体の種類の名前は変えられない」: アプリと所有者の両方の接続で撃っている
    - 「移行の前からある表に無い論理ソースは未分類に入り、サーバは起動する」: 起動の入口 `crate::migrate` まで通している
    - 「衛星の資格情報では、まだどの口も通らない」: 口を `lib.rs` の router から引いている
    - 「選び直しの求めは読み出しの記録に残り、パスワードは残らない」: 読み出しの記録とログ出力の両方を探している
  - 層がずれていた:
    - 「取り消した最初の承認は、移行を当て直しても戻らない」（`st38_approve_tests.rs:360-365`）: `crate::MIGRATIONS` を直に当て直すだけで、Scenario の「サーバを起動し直して」（`migrate` と付与の当て直し）は通していない。印を見る分岐は移行の SQL の中にあるので、主張は観測できている。軽いずれとして記録にとどめる
    - 「…行は利用者識別子を持つ」: R3
    - パスワードを HTTP ヘッダーに出さない: R5
- 手 4: 本人の決定を 1 件ずつ見た。
  - Q1（外部 AI に `search-watch` を最初は承認しない）: 壊すと落ちる
  - Q2（居た位置と URL の座標を `location` の欄にする）: 壊すと落ちる（`*#coords` を抜く変異）
  - Q3（承認・発行・選び直しでパスワードを入れ直す）: 3 つの口とも、壊すと落ちる
  - Q4（衛星が自分の資格情報で宣言を送る）: `st38_declare_` が資格情報の無い求めと衛星でない資格情報を断ることを見ている。壊してはいない
  - Q5（知らない製品は未分類）: 未分類に入ることは固定されている。製品名の一覧は固定されていない（R4）
  - Q6（パスワードを変えた後の一覧）と Q7（画面の形・小節を畳む D22）: e2e の通過までで、壊してはいない
  - 数値 17・23・27・32・`1.1`: 試験の中の `assert_eq!` と定数で固定されている
- 手 5: 上の表のとおり。9.1 の `npm run lint` が rc=1（R1）。`--test <名前>` の形の検証は無い。
- 手 6:
  - 承認の口と宣言の置き換えは、どちらも衛星の行を `FOR UPDATE` で取っている（`approvals.rs:151,468`）
  - 時計が戻った後の取り消しは、試験がある
  - down 移行は「不可逆」と明記している
  - 宣言の印を消せる経路は R2 に書いた
  - 欄を抜く処理と原本の EXIF は、ST45 に回されている（R6。defer）
  - 衛星が作る種類・名前の検査・座標と幅（C10）は、`docs/handoff/ST39.md:68-78` に節があり、`docs/stories/ST39.md` の satisfies に FR-94 がある
- 手 7: 該当なし（`plan_fix.py pending` が `[]`）。

## R1. Task 9.1 の検証 `npm run lint` が rc=1 なのに `[x]` になっている。CI の web job も同じ lint で落ちる
- 成果物: `web/e2e/st38-approvals.spec.ts` / `openspec/changes/st38-satellite-kind-approvals/tasks.md`（9.1）/ `.github/workflows/ci.yml:359,371`
- 根拠:
  - `bash -c 'cd web && npx tsc --noEmit && npx vitest run && npm run lint'` → rc=1。tsc と vitest（535 passed）は通り、eslint が error を 2 件出す
  - 1 件目は `st38-approvals.spec.ts:537:26`（`no-empty-pattern`。`async ({}, testInfo)`）、2 件目は `:568:50`（`@typescript-eslint/no-unsafe-assignment`。`await res.json()`）
  - `git blame` では、2 行とも Task 10 の commit `989d199b1` が足した行。9.1 の証跡（`a43b6cafe`）は、この commit より前に取られていた
  - 10.1 と 11.1 の検証コマンドは lint を含まないので、後から入った違反を拾えなかった
  - CI の `web` job は `working-directory: web` で `npm run lint` を走らせる（`ci.yml:359,371`）
- kind: technical
- 提案: 2 行を lint に合わせて直す（空のパターンを使わない形にする。`res.json()` の値は `unknown` で受ける）。11.1 の全体の検証に `npm run lint` を足すことも考える
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）
- 判定: ADDRESSED（re-review 6 @51efafb8b7c1079edb3387577c3689ceda7970ad）

## R2. 宣言の行の「外した」「見送った」印を消す UPDATE を断る門を、どの検査も守っていない
- 成果物: `migrations/202612031200_satellite_kinds.sql`（`core.satellite_declaration_guard`）/ `tools/check-immutable.d/202612031400_st38-satellite-approvals.sh`
- 根拠:
  - guard の `OR (OLD.withdrawn_at IS NOT NULL …) OR (OLD.withdrawn_reason …) OR (OLD.dismissed_at …)` の 3 行を消し、`scripts/quiet-run immutable -- tools/check-immutable.sh` を走らせた → rc=0。ST38 の節は OK の 13 行のまま
  - 同じ変更で `cargo test -p ashiato-server st38_` を走らせた → 67 passed・rc=0。DB は `tools/db.sh up` と `db-roles.sh` で立て直してから走らせた
  - 台本が撃つのは、承認の取り消しの印を消す UPDATE と、取り消しの時刻の書き換えだけ（`:37-40`）。宣言の `withdrawn_*` と `dismissed_at` を消す UPDATE は撃っていない
  - アプリの役割は、宣言の表に UPDATE の権限を持つ（`grants.sql:27` が外すのは DELETE だけ）
  - そのため門が抜けると、外した宣言が生き返ったり、見送った種類が承認待ちに戻ったりする。それをどの検査も拾わない。tasks 8.1 の「生きていない行の取り消しの印を消す `UPDATE`」は、承認の側にしか当たっていない
- kind: technical
- 提案: 台本の `st38_refused` を 2 本足す。1 本は宣言の `withdrawn_at` と `withdrawn_reason` を NULL に戻す UPDATE、もう 1 本は `dismissed_at` を NULL に戻す UPDATE。その前に、外した宣言の行と見送った宣言の行を置く
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 2 @0f6fa0fdacaa0ee10d9ca9d4654a75c376024be0）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## R3. 種類の行（`core.data_kind`）は 17 行とも利用者識別子が NULL。spec の「種類の行に利用者識別子を持たせる」と食い違う
- 成果物: `migrations/202612031200_satellite_kinds.sql:11,15-33` / `crates/server/src/st38_pending_tests.rs:376-384`
- 根拠:
  - 移行の `:11` で `user_id uuid` は NULL を許し、`:15` からの INSERT は `user_id` に値を入れない
  - 移行を当てた DB で `select count(*) filter (where user_id is null), count(*) from core.data_kind` を引いた → `17|17`。欄の表の NULL は 0 件（nil が入っている）
  - spec `data-sensitivity`（spec.md:389）の SHALL は「種類・欄の種類・宣言・承認の行に利用者識別子を持たせる」と書く。design は D1（`design.md:35`）で列を置くだけで、値を書いていない
  - 「…行は利用者識別子を持つ」の試験（`st38_pending_tests.rs:376-384`）が数える NULL は、宣言と承認の表だけ
- kind: conflict
- 提案: 次のどちらかにする。どちらでも、試験が数える範囲を種類の表と欄の表まで広げる
  - 種類の行に今の利用者の値（承認・欄と同じ nil）を入れ、`NOT NULL` にする
  - 「本体の種類は利用者に属さない（利用者を持つのは衛星が作る種類から）」と spec と design を直す
- 処置: fixed D23 仮
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 2 @0f6fa0fdacaa0ee10d9ca9d4654a75c376024be0）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## R4. マイアクティビティの製品名の一覧（Q5・D3）が試験で固定されておらず、2 か所の一覧のずれも見ていない
- 成果物: `crates/server/src/archive/worker.rs:1120`（`SEARCH_WATCH_PRODUCTS`）/ `migrations/202612031200_satellite_kinds.sql:107`（`IN ('YouTube', '検索', 'Search', 'Google 検索', 'Chrome')`）/ `st38_myactivity_tests.rs:58-63` / `st38_registry_tests.rs:345-346`
- 根拠:
  - (a) `worker.rs` の一覧を `["YouTube", "検索", "Chrome"]` に狭めた（`Search` と `Google 検索` を抜いた） → `cargo test -p ashiato-server st38_` は 67 passed・rc=0
  - (b) 移行の一覧を `IN ('検索')` だけにした → 67 passed・rc=0
  - 取り込みの試験は「検索」「YouTube」「Chrome」しか使わない。移行の試験は「検索」と「マップ」しか使わない
  - spec（spec.md:95）は 5 つの製品名を完全一致で並べる。そのうち、取り込み側の 2 つと移行側の 4 つは、消しても落ちる試験が無い
  - 2 つの一覧を結ぶのはコメント（「移行の一覧と同じ」）だけ。12.1 で本人が実物と見比べる一覧なのに、下流で黙って変わりうる
- kind: technical
- 提案: 次のどちらかにする
  - 取り込みの試験を spec の 5 つ全部で回し、移行の試験も 5 つの製品の行を移行の前に置いて回す
  - `SEARCH_WATCH_PRODUCTS` と移行の SQL の `IN (…)` を突き合わせる試験を 1 本置く
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 2 @0f6fa0fdacaa0ee10d9ca9d4654a75c376024be0）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## R5. 「パスワードを HTTP ヘッダーに出さない」は、どの試験も応答の見出しを見ていない
- 成果物: `crates/server/src/st38_reassign_tests.rs:332-379` / `st38_approve_tests.rs` / `st38_issue_tests.rs`
- 根拠:
  - spec の選び直しと承認の SHALL（spec.md:104・258）と tasks の Global Constraints は、「入れたパスワードを記録・ログ・HTTP ヘッダーに出さない」と書く
  - `…パスワードは残らない` の試験は、読み出しの記録（`core.access_log` の全行の文字列）とログ出力（tracing の取り込み）だけを探している。`st38_reassign_tests.rs:355` では、`put_kind` が返す見出しを `_` で捨てている
  - 3 つのファイルを `grep -n "headers\|header"` で探すと、出てくるのは求めの見出しを組む行だけ。応答の見出しを調べる行は無い
- kind: technical
- 提案: 3 つの「…残らない」の試験で、応答の見出しの値を全部つなぎ、パスワード（と発行の口では値）が含まれないことも確かめる
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## R6. 欄を抜いて渡す処理（Q2 の実行）と、原本の EXIF の位置は ST45 に回されている。ただし ST45 の Story の本文には載っていない
- 成果物: `docs/handoff/ST45.md:40-47` / `docs/stories/ST45.md`
- 根拠:
  - ST38 は欄の表（`core.kind_field`）だけを持つ。何も外へ出さない（spec「種類をまたぐ欄を登録簿に持つ」の導出元の段）
  - 本人の決定 Q2（居た位置も URL の座標も抜いて渡す）を実際に行うのは ST45。`docs/handoff/ST45.md:40-47` には、欄の引き方・`locationInfos`・`*#coords`・試験の材料・原本の EXIF が書かれている
  - 一方 `docs/stories/ST45.md` を `grep -n "handoff\|欄\|kind_field\|位置"` で探すと 0 件。Story の本文の要件（FR-63・FR-100・PERM-13・PERM-15）は「種類ごとに返さない」で、欄を抜くことは申し送りにしか書かれていない
- kind: defer
- 提案: ST45 の深掘りと計画が `docs/handoff/ST45.md` を読むことを確かめる（`pr_body.py` が未処置の申し送りを拾う作りであることは確かめた）。必要なら、ST45 の完了の判定に「位置を承認していない衛星に座標が渡らない」を足す
- 処置: deferred ST45

## code-verify の結論
- 結論: 不一致（6 件。R1〜R6）。申告とずれたのは R1（Task 9.1 の `npm run lint` が rc=1）。R2・R4・R5 は検査の外側、R3 は spec との食い違い、R6 は ST45 への申し送り
- 確かめた範囲: tasks 1.1〜11.1 の検証コマンドを全部走らせた（cargo の絞った実行と workspace 全体・fmt・clippy・検査 5 本と check_scenarios・check-immutable・smoke・e2e の 3 ファイル 42 本と全体の 303 本・tsc・vitest・lint）。spec の表 4 つを独立に再計算した。パスワードの照合 3 か所・最初の承認・欄の表・選び直しの限定・衛星を外すときの取り消し・宣言の門・製品名の一覧を一時的に壊し、試験に当てた。handoff の ST45 と ST39 も読んだ
- 見ていない範囲:
  - 本物の Google Takeout の書庫での製品名（12.1。人間の確認待ち）。Windows と Android の実機
  - 印の先を読まなかった Scenario 83 本（機械の突き合わせと試験の通過まで）
  - Q4・Q6・Q7 の変異（壊して落ちるかは見ていない）
  - 断る順の組み合わせ（違うパスワードと知らない種類を同時に送る形）
  - 承認の門の DELETE と取り消しの印の部分を壊すこと（台本が直接撃つので省いた）
  - e2e の揺れ（`--repeat-each`）

## security review（1ec94ed..5bd573a）

見た経路:
- 画面 → `GET /kinds` → `satellite_admin::web_session_only`（`kinds.rs:107`）→ 種類・論理ソースの表示名・欄の表を返す（4）
- 画面 → `PUT /sources/{logical_source}/kind` → `web_session::gate_json_web_session`（`kinds.rs:186`）→ `unclassified` 以外は `check_given_password` → `c03-myactivity-` で始まる行だけ UPDATE（bind）（4）
- 画面 → `POST /satellites/{id}/approvals` → `gate_json_web_session` → パスワード照合 → 宣言のある種類だけ INSERT（`approvals.rs:546-616`）（4）
- 画面 → `DELETE …/approvals/{kind}/{direction}`・`POST …/declarations/{kind}/{direction}/dismiss` → `gate_web_session` → 締める向きの UPDATE だけ（`approvals.rs:620-760`）（4）
- 画面 → `POST /satellites/{id}/credentials` → `gate_json_web_session` → パスワード照合 → 発行（`satellite_admin.rs:459-540`）（4）
- 衛星 → `PUT/GET /satellite/v1/declaration` → `caller_satellite`（`decided` が `Caller::Satellite` のときだけ。`satellite_api.rs:280`）→ `approvals::parse`（項目 64 まで・鍵は `read`/`write` だけ）→ 自分の `satellite` の行だけ置き換え・読む（4）
- 衛星の宣言 → 承認の表には書かない（宣言は承認待ちになるだけ。`approvals.rs:170-245` は `satellite_approval` を取り消す UPDATE しか持たない）（4）
- 書庫 → `ensure_myactivity_source` → 製品名は bind で比べるだけ、知らない製品は `unclassified`（`archive/worker.rs:1124-1143`）（3）
- 書き出し → 新しい 4 表と `source_export` の view。記録の中身の列は無く、`initial_approval_applied` は除外（`export.rs:465-720`）（2）
- 画面の新しい部品（`SatelliteApprovals.tsx`・`KindReassign.tsx`・`WebPasswordChangePanel.tsx`）→ パスワードは state だけで、`localStorage`・`console`・`innerHTML` へ渡す行は差分に無い（2）

安全の決め手: 新しい画面の口 8 つはどれも、handler の先頭で `Caller::WebSession` だけを通す前段（`web_session_only` か `gate_web_session` / `gate_json_web_session`）を通り、衛星の宣言の口は `Caller::Satellite` の自分の番号しか使わない —— 確かさ 4。
一時の試験を `st38_approve_tests.rs` の末尾に足して `scripts/quiet-run secprobe -- cargo test -p ashiato-server zz_secprobe -- --nocapture` で走らせた（rc=0。走らせた後に `git checkout` で戻した）。
`/kinds`・選び直し（パスワードあり・`unclassified`）・承認・取り消し・見送る・発行・`GET /satellites` の 8 つを、認証なし / ありもしない資格情報 → 401、API の合言葉 / 衛星の資格情報 → 403（32 通りすべて）。そのあとも生きた承認は 1 件、資格情報は 1 件のまま変わっていない。
`/satellite/v1/declaration` の PUT・GET は、認証なし → 401、画面のログイン / API の合言葉 → 403。衛星が `health` を宣言しても状態は `pending` で、承認は生まれない。衛星を外した後は同じ資格情報で 401、生きた承認は 0 件。
見ていない範囲: 画面の口の CSRF（Cookie の SameSite と Origin の検査は ST38 より前からの仕組みで、新しい口もそれに乗る。差分の中では辿っていない）。本物の Google Takeout の製品名（12.1）

指摘なし

## /code-review（1ec94ed..468b42f）

見た: Claude Code の組み込みの `/code-review`（8 件）。写しは scripts/code_review_record.py

## R7. `npm run lint` still fails on this branch, so CI's web job (`ci.yml` runs `npm run lint` in `web`) will go red. The failures are `async ({}, testInfo)` at :537 (`no-empty-pattern`) and the untyped `await res.json()` at :568 (`no-unsafe-assignment`). Both lines came in with Task 10, after Task 9.1's evidence was taken; code-verify R1 recorded this and it has not been fixed. Fix: use `async ({ page: _ }, testInfo)` or `test.beforeEach(async (_fixtures, testInfo) => …)`, and give the `res.json()` value an `unknown` annotation. Add `npm run lint` to the whole-tree check in 11.1.
- 成果物: web/e2e/st38-approvals.spec.ts:537
- 根拠: Push the branch and CI's web job reports 2 ESLint errors and fails, while Task 9.1 is still marked [x].（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 10.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）
- 判定: ADDRESSED（re-review 6 @51efafb8b7c1079edb3387577c3689ceda7970ad）

## R8. Removing a satellite that has pending declarations leaves the pending band ("衛星の承認待ち N") at the top of the page showing the old count. On the server, `satellites_delete` withdraws the declarations, but `remove` (and `run`) never calls `notifyApprovalsChanged()`. ApprovalBand only refreshes on `hashchange` and `APPROVALS_CHANGED`. Fix: call `notifyApprovalsChanged()` after a successful `removeSatellite`, or simply after every successful `run`.
- 成果物: web/src/SatellitesPanel.tsx:130
- 根拠: Satellite A has 2 pending declarations and the band reads "承認待ち 2". The user removes A in Settings, which succeeds and makes `pending_total` 0. The band still shows "承認待ち 2" and its link leads to a section with nothing to approve, until the user changes page.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R9. The export view is defined with `SELECT s.*`, so its column list is fixed when the view is created. Later columns added to `core.source` will not appear in the view, and `ALTER`/`DROP COLUMN` on `core.source` will be blocked by the view dependency. This already forced a change to the down order in `check-immutable.sh`. Fix: list the columns explicitly, and document that migrations adding columns to `core.source` must recreate the view (for example with a comment or a check).
- 成果物: migrations/202612031300_source_export_view.sql:4
- 根拠: A later Story adds `core.source.foo` and puts it in SOURCE_COLUMNS. The view still lacks `foo`, so `missing_view_columns` flags it and the export fails. A migration that changes the type of an existing column fails with `cannot alter type of a column used by a view`.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## R10. Satellites can declare the field-only kind `photo-location`, including for write. The list of nameable kinds is built from `name <> 'unclassified'` only, so `field_only` is not checked. A field-only kind can never be a logical source's kind (spec data-sensitivity:173), so a write declaration for it becomes a pending item that means nothing. Fix: in `replace`, reject field-only kinds for write with `unknown_kind`, or confirm with the spec that this is allowed.
- 成果物: crates/server/src/approvals.rs:163
- 根拠: A satellite sends `PUT /satellite/v1/declaration` with `{"write":[{"kind":"photo-location","origin":"derived"}]}` and gets 200 with state pending. The approvals band and the satellite's section then show a pending item the person cannot meaningfully approve.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: spec が許す形で、直すと spec から外れる。`openspec/changes/st38-satellite-kind-approvals/specs/satellite-platform/spec.md:7` は「宣言が名指しできる種類を本体の種類（`unclassified` を除く）に限り」と書き、欄だけの種類を書く宣言から外す文は無い（`grep -n "field_only\|欄だけ" specs/satellite-platform/spec.md` は 0 件）。欄だけの種類が論理ソースの種類になれない（data-sensitivity spec.md:173）のは選び直しの口の話で、`kinds.rs` の `AND NOT field_only` が持つ。ST38 では衛星が書く口がまだ無く（`docs/handoff/ST39.md` の ST38 の節「記録を書く口も無い」）、どの種類の書く承認も今は何も許さないので、`photo-location` の書く宣言だけが意味を持たないのではない。書き込みの口を作る ST39 が、欄だけの種類の書く承認が何を許すかを決めるか断るかを選べるよう、`docs/handoff/ST39.md` の ST38 の節に申し送りを足した
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R11. `parse` rejects unknown top-level keys, extra keys in write items, and more than 64 items with `invalid_body`. The published contract (`DeclarationBody`/`DeclaredWrite` in docs/satellite-api/v1/openapi.json) states neither `additionalProperties: false` nor any item limit. Fix: put `#[serde(deny_unknown_fields)]` and a maximum item count into the schema so the contract matches the behaviour, or loosen `parse`.
- 成果物: crates/server/src/approvals.rs:95
- 根拠: A satellite following the contract sends `{"read":["location"],"note":"v2"}` or a write item with an extra `comment` field. It gets 400 `invalid_body` even though the contract allows the body.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R12. On `Authn::LookupFailed`, `gate_web_session` returns 500 without writing an access-log entry. The new routes (approve, revoke, dismiss, issue, reassign) are excluded from the access_log middleware, so these 500s leave no record at all. That contradicts the handler comment "どの断りも行を 1 つ残す". Fix: write a forbidden/500 entry before returning on LookupFailed (as best effort).
- 成果物: crates/server/src/web_session.rs:1107
- 根拠: The DB lookup in `decided` fails while `POST /satellites/{id}/approvals` is being handled. The client gets 500, and `core.access_log` has no entry for that approval request.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R13. `check_given_password` drops the check permit (`.0`) and the secrets snapshot as soon as the password check returns. A web password change can then complete between the check and the approval commit, so an approval made with the old password still commits. Issue and reassign have the same gap. Fix: as `collector_*` does (R14), hold the permit until the commit (use `check_given_password_with_current_secrets` and keep `_permit` alive).
- 成果物: crates/server/src/approvals.rs:572
- 根拠: Request A starts an approval with the old password and passes the check. Request B then changes the password and commits. A's approval still commits afterwards, so an approval goes through with a password that is no longer valid.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R14. `refresh` does not cancel earlier calls to `listSatellites()`, so whichever response arrives last wins. Firing `hashchange` and `APPROVALS_CHANGED` back to back can leave an older pending count on screen. Fix: number the requests and ignore responses from older ones.
- 成果物: web/src/ApprovalBand.tsx:21
- 根拠: Right after an approval, `APPROVALS_CHANGED` and a page change fire together. The older response (count 1) arrives after the newer one (count 0), so the band shows "承認待ち 1" when nothing is pending.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 1 @b5e7d0f8a8b03173bf9e366b16fff9be1881db36）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## settle_review（re-review 1 @b5e7d0f）: 処置の直しが新しく壊したもの

## R15. 既に旧版の移行を当てた DB は、CREATE TABLE IF NOT EXISTS と ON CONFLICT DO NOTHING のため user_id が NULL のまま残る。ST38 は未 merge なので、影響は開発用の DB に限られる。
- 成果物: migrations/202612031200_satellite_kinds.sql
- 根拠: migrations/202612031200_satellite_kinds.sql:11（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 2 @0f6fa0fdacaa0ee10d9ca9d4654a75c376024be0）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## final review（1ec94ed..9b4a1f7）

見た: `superpowers:requesting-code-review` の code-reviewer（whole-branch）。Task ごとの指摘の Minor・⚠️・parked も確かめた。I1・I2 は final の席で該当行を読んで確かめた

## R16. パスワードを変えた後の衛星の資格情報の一覧が、「発行の日時」でなく日付だけを出す
- 成果物: web/src/WebPasswordChangePanel.tsx:95
- 根拠: `dayLabel(r.issuedAt)`（`web/src/export.ts:149` は日付の部分だけを返す）。spec `openspec/changes/st38-satellite-kind-approvals/specs/satellite-platform/spec.md:66`・`:74`・`:81` は「発行の日時」。e2e `web/e2e/st38-approvals.spec.ts:635` は `/発行 .+・…/` しか見ず時刻が無くても通る。同じ日に拾った人が発行した 1 本を見分けられない。申し送り `## st59-change-password-from-web R5（review/deep.md）— 締め出しの後も、拾った携帯から発行された衛星の資格情報が残る（2026-11-11、ST59 の深掘り）` の「発行した日時を見せる」が未達（Task 10 の F2 を spec の SHALL からのずれとして上げた）
- kind: technical
- 提案: `momentLabel(r.issuedAt)` にし、e2e で `\d{2}:\d{2}` まで見る
- 処置: fixed 10.1
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R17. 書き出しの説明書が、種類の表の `user_id` を「最初からある種類は空」と書いたまま（R3 の直しが届いていない）
- 成果物: crates/server/src/export.rs:478
- 根拠: R3（D23）の後、最初からある 17 行は今の利用者の識別子を持ち列は `NOT NULL`（`migrations/202612031200_satellite_kinds.sql`）。`DATA_KIND_COLUMNS` の説明は書き出しの説明書として本人に渡る（`crates/server/src/export.rs:167`）
- kind: technical
- 提案: 「利用者の識別子（最初からある種類も今の利用者の値）」のように実際の値に合わせる
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R18. 計画からのずれ: 2 つ目の移行と、共有の台本・ST29 の台本・既存の試験への手書きの戻しが、design / tasks に記録されていない
- 成果物: openspec/changes/st38-satellite-kind-approvals/design.md
- 根拠: tasks.md の Global Constraints は「移行は 1 対・ORDER の末尾に 1 行」「書き換え禁止の検査は Story ごとの新しいファイルに置き、共有の台本の本体に書き足さない」。実際は `migrations/202612031300_source_export_view.sql`（Task 8 の F1 への直し）・`tools/check-immutable.sh:1238-1240` の途中への挿入・`tools/check-immutable.d/202610241210_st29-satellite-credentials.sh` への ST38 の版名の直書き・`crates/server/src/media_migration_tests.rs:461` の手書きの `DROP VIEW`。原因は「core.source を変える版は `source_export` も作り直す」という Story をまたぐ規則が SQL の注釈にしか無いこと（design・tasks に grep 0 件）
- kind: technical
- 提案: design に D を 1 つ足して経緯と規則を記録する。Story をまたぐ規則なら ADR。可能なら `check-migrations.sh` で、`core.source` を ALTER する版が `source_export` を作り直さなければ落とす
- 処置: fixed D24
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R19. ST29 の書き換え禁止の台本で、付与の当て直しの失敗が `|| true` で黙って捨てられる
- 成果物: tools/check-immutable.d/202610241210_st29-satellite-credentials.sh:76
- 根拠: `... < crates/server/src/grants.sql >/dev/null 2>&1 || true`。付与が落ちると、後の拒否の確かめが「権限が無いから断られた」で OK になりうる（Task 8 の F2）
- kind: technical
- 提案: 前後の行と同じく失敗を NG にする
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R20. 公開した衛星向けの契約の `KindState` の説明に、型に無い「書くときの分類」が載っている
- 成果物: crates/server/src/approvals.rs:43
- 根拠: `docs/satellite-api/v1/README.md:103`・`docs/satellite-api/v1/openapi.json:311` にも写っている。衛星の作り手が `origin` の欄を探す（Task 5 の F3）
- kind: technical
- 提案: 説明を型に合わせて直し、契約（openapi.json・README）を作り直す
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R21. 断りの細部が spec の断りの形・順からずれている
- 成果物: crates/server/src/satellite_admin.rs
- 根拠: (a) 発行の口は本文の形が壊れていると 400 `name_invalid`（`issue_in_tx` の冒頭）。ほかの口は `invalid_body`（Task 4 の F2）。(b) 生きた承認が無いときの取り消しも 200 と `ok` の行を返す（`crates/server/src/approvals.rs:695`）。何も変えていない求めが `ok` で記録に残る（Task 6 の F1）。(c) 選び直しの口は壊れた本文を 429 より前に 400 で返す（`crates/server/src/kinds.rs:207`）。spec の断る順に無い位置（Task 3 の F2）
- kind: technical
- 提案: (a) は `invalid_body` にそろえる。(b)(c) は spec の該当の Scenario と突き合わせ、合わせるか spec に沿う理由を処置に書く
- 処置: fixed 6.1 —— (a)(c) は直した。(b) は変えない: spec data-sensitivity の取り消しの SHALL（`specs/data-sensitivity/spec.md:256`「次の求めからその承認を無いものとして扱う」・`:258`「成功も失敗も読み出しの記録に 1 行残し」）は、生きた承認が無いときの断りを決めておらず、求めの後に承認が無い（求めの結果どおり）ので `ok` は偽でない。DELETE を冪等にしておくと、画面の二重押しや再送で失敗の理由が出ない。断りを足すと spec に無い断りの形を作ることになる（詳しくは report）
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R22. 試験の穴（実害は今のところ無い）
- 成果物: crates/server/src/st38_registry_tests.rs:254
- 根拠: (a) 選び直しと発行の口で、API の合言葉と衛星の資格情報が 403 になる試験が無い（Task 3 の F3。security review は一時の試験で確かめただけ）。(b) `crates/server/src/st38_registry_tests.rs:254,318,335` は `as_database_error().is_some()` でどの DB の誤りでも通る（Task 1 の F1）。(c) `crates/server/src/st38_pending_tests.rs:299-308` は時計を戻した時刻で取り消したこと（`revoked_at < granted_at`）を見ていない（Task 7 の F1）。(d) `crates/server/src/st38_declare_tests.rs:354` は Scenario の「衛星の一覧の…」を一覧の口でなく承認の表の行数で確かめている（Task 5 の F2）
- kind: technical
- 提案: (a) 403 の試験を足す。(b) SQLSTATE まで見る。(c)(d) assert を Scenario の観測に合わせる
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R23. 画面の細部: 使われない文言・送信中の二重操作・読めなかったときの帯
- 成果物: web/src/SatelliteApprovals.tsx
- 根拠: (a) `web/src/messages.ts:207` の `collapse` と `:278` の `openKind` はどこからも使われていない。(b) `SatelliteApprovals` の `working` が親（`web/src/SatellitesPanel.tsx`）の `busy` に伝わらず、承認を送っている間も同じ小節の発行や外すが押せる。(c) `web/src/ApprovalBand.tsx` は読めなかったとき 0 件として帯を消す（R14 で直したのは答えの順だけ）（Task 9 の F2・F3・F4）
- kind: technical
- 提案: (a) 消す。(b) 送信中は小節の操作を止める。(c) 読めなかったときは前の件数を保つか、読めないことを出す
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## R24. 細かいもの（doc の付き先・不要な allow・premises の食い違い・最初の承認の JOIN）
- 成果物: crates/server/src/lib.rs:37
- 根拠: (a) 「種類の登録簿の読み出し」の doc が `pub mod approvals` に付き、`pub mod kinds`（`crates/server/src/lib.rs:146`）に doc が無い（Task 5 の F1）。(b) `crates/server/src/web_session.rs:1482` の `#[allow(dead_code)]` は本番の道から使われるようになり不要。(c) `openspec/changes/st38-satellite-kind-approvals/premises.md:21` の「P8 は確かさ 2 で止めた」が `:14` の確かさ 4 と食い違う（Task 2 の F2）。(d) 最初の承認は `JOIN core.satellite` で組むため（`migrations/202612031200_satellite_kinds.sql`）、組み込みの衛星の行が無いと行が黙って減り印だけ入る（Task 1 の F2）
- kind: technical
- 提案: (a)(b)(c) は直す。(d) は組み込みの衛星の行が無いときに落とすか、無い前提を注釈に書く
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 3 @2deca8ceb45d50ee3ca5e2df3c31ae064f04ad13）

## settle_review（re-review 3 @2deca8c）: 処置の直しが新しく壊したもの

## R25. `#[allow(dead_code)]` を消した跡で、check_given_password の doc が `///` の空行をはさんで 2 段に分かれる。見た目だけで、動作には影響しない。
- 成果物: crates/server/src/web_session.rs
- 根拠: crates/server/src/web_session.rs:749-756（re-review 3 の New Breakage。Minor）
- kind: technical
- 処置: rejected: 再現しない。`check_given_password` の doc（`crates/server/src/web_session.rs:1479-1485`）は `///` が 7 行切れ目なく続いて関数に付く。間の `///`（中身の無い doc の行）は Markdown の段落の区切りで、`#[allow(dead_code)]` を消す前からあった（`git show 2deca8ceb -- crates/server/src/web_session.rs` で、消した行の次が元からの `///`）。`///` の直後に空行がある箇所は `crates/server/src/*.rs` に 0 件（awk で `///` の次の行が空の行を探して 0 件）。doc は 2 つに割れておらず、直すものが無い
- 判定: ADDRESSED（re-review 4 @7c4d799de7443b786dc0e134f6e6528553d090cc）

## R26. source_column_alters の正規表現は、列の型の無い `ADD …` を拾いにくい。正規表現の検査としては十分で、今ある self-test 5 本は通る。
- 成果物: tools/check-migrations.sh
- 根拠: tools/check-migrations.sh:1335-1340（re-review 3 の New Breakage。Minor）
- kind: technical
- 処置: fixed 1.1 —— 再現した: 直す前の `source_column_alters` は `ADD note2 text`（数字入りの列名）・`DROP retired_on`・`ALTER retired_on TYPE date`（COLUMN の語を省いた形。PostgreSQL では書ける）・`ADD "Note" text`（引用符の列名）を拾わず、書き出し用の読み出しを作り直さない版を通していた。句（`,` 区切り）ごとに、COLUMN を省ける形・数字や `$`・引用符の列名を拾い、制約の付け外し・既定値・NOT NULL は拾わない形に直し、self-test に 6 本足した
- 判定: ADDRESSED（re-review 4 @7c4d799de7443b786dc0e134f6e6528553d090cc）
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## final review（1ec94ed..dcb3589）

見た: `superpowers:requesting-code-review` の code-reviewer（whole-branch。2 回目。`9b4a1f7..HEAD` の 31 ファイルは全部、ほかは R1〜R26 の該当箇所）。Task ごとの指摘の Minor・⚠️・parked も確かめた（Task 1 ⚠️・Task 3 ⚠️1・Task 6 F3・Task 9 ⚠️1/⚠️2・Task 11 F2 は解消を確かめた）。申し送り（`docs/handoff/ST38.md`）は開始時から増えていない。I1 は final の席で移行と check-immutable の該当行を読んで確かめた

## R27. 書き出し用の読み出しの版は、ADR の手順に従った次の Story で「当て直し」の検査に落ちる（R9・R18 の直しが次の Story までは届いていない）
- 成果物: migrations/202612031300_source_export_view.sql:10
- 根拠: `tools/check-immutable.sh:30-37` は ORDER の全部の版を 2 回当てる（前からある版は当て直せる。design D12）。`docs/adr/202612040000-source-export-view-rebuild.md:14` のとおり後の版が `core.source_export` の末尾に列を足すと、2 回目に `202612031300` の 18 列の `CREATE OR REPLACE VIEW` が 19 列の読み出しに当たり、PostgreSQL は `cannot drop columns from view` で落とす。消す・型を変える版（外して作り直す）でも、当て直しが消えた列を名指しして落ちる。移行の注釈（`:4-6`「名指しなら当て直しは同じ定義になり…CREATE OR REPLACE で済む」）と ADR の記述が実際と違う。ADR に従った最初の Story が CI で赤になり、ST38 の移行を書き換えることになる
- kind: technical
- 提案: `202612031300` を「無いときだけ作る」形にする（例: `DO $$ BEGIN IF to_regclass('core.source_export') IS NULL THEN CREATE VIEW … END IF; END $$;`。`DROP VIEW` は破壊的変更の検査に当たるので使わない）。移行の注釈と ADR を直す。列を足した後の版を置いて全部を 2 回当てる形を、ST38 の check-immutable の台本か `check-migrations.sh` の self-test に 1 つ置く
- 処置: fixed 8.1 —— 再現した: 全部の版を当てた DB で core.source に列を足し、読み出しの末尾にも足した（ADR の手順の形）後、直す前の `202612031300_source_export_view.sql` を当て直すと `ERROR:  cannot drop columns from view` で落ちる。版を `DO` の中で `to_regclass('core.source_export') IS NULL` のときだけ `CREATE VIEW` する形に直した（`DROP VIEW` は使わない）。移行の注釈と ADR を実際の動きに合わせ、ADR に「後の版も、足した列がもう読み出しにあるときは何もしない」と理由（全部を 2 回当てる）を書いた。`tools/check-immutable.d/202612031400_st38-satellite-approvals.sh` に、列を足した後の版を置いて全部の版を当て直す節を足した（取引の中で試して ROLLBACK）
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## R28. `check_source_export` は前進側しか見ず、ADR の「戻し側も同じ順にする」を機械が見ていない
- 成果物: tools/check-migrations.sh:540
- 根拠: `f="$d/$line.sql"` だけを見る。後の版の `.down.sql` が core.source の列を消すのに読み出しを外さないと、戻しが依存で落ちる。拾えるのは戻しを撃つ試験があるときだけ（`docs/adr/202612040000-source-export-view-rebuild.md:15`）
- kind: technical
- 提案: 同じ判定を `.down.sql` にも当てるか、ADR に「戻し側は検査の外」と書く
- 処置: fixed 8.1 —— 再現した: 直す前の `check_source_export` は `$line.sql` だけを見て、後の版の `.down.sql` が `ALTER TABLE core.source DROP COLUMN IF EXISTS note;` だけ（読み出しを外さない）でも通した。前進側と戻し側（`.down.sql`）の両方に同じ判定を当てる形に直し、self-test に戻し側の fail 1 本・pass 1 本を足した。ADR の決定にも戻し側を見ることを書いた
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## R29. 戻しの試験が、本物の戻し手順の写しを手で持っている（Task 11 F1。R18 は記録しただけ）
- 成果物: crates/server/src/media_migration_tests.rs:462
- 根拠: 手書きの `DROP VIEW core.source_export`。同じファイルの `MEDIA_DOWN` は `include_str!` で本物を当てている。R27 の直しなどで戻しの中身が変わると、試験だけが本番の戻しの順からずれる
- kind: technical
- 提案: `include_str!("../../../migrations/202612031300_source_export_view.down.sql")` で当てる
- 処置: fixed 11.1 —— `crates/server/src/media_migration_tests.rs` の手書きの `DROP VIEW core.source_export` を、`include_str!("../../../migrations/202612031300_source_export_view.down.sql")` で本物の戻し手順を当てる形に直した（`MEDIA_DOWN` と同じ形）。手書きの `DROP VIEW` は `crates/server/src`・`tools/*.sh`・`tools/*.d` に残っていない（grep 0 件）
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## R30. パスワードが残らないことを見る試験で、ログの捕捉が空振りしても通る（Task 3 F4）
- 成果物: crates/server/src/st38_reassign_tests.rs:369
- 根拠: `crates/server/src/st38_reassign_tests.rs:369-402`。見出しの側は `!headers.is_empty()` を見るが、ログの側は何かを捕捉したことを見ていない。`set_default` はスレッドごとで、照合は `spawn_blocking`（別のスレッド）で走るため、照合の中のログはもともと捕捉の外にある
- kind: technical
- 提案: 捕捉が働いていることを 1 つ assert する（捕捉を全スレッドに効かせるか、わざと出す 1 行を捕捉できたことを見る）
- 処置: fixed 3.1 —— 再現した: 照合は `spawn_blocking` の別のスレッドで走り、スレッド局所の `set_default` はそこで出たログを拾わない（`export_job_tests.rs` の R24 の実測と同じ）。試験をプロセス全体の受け口 `crate::archive_flow_tests::captured_log()` に替え、先に blocking のスレッドで出した印（`PROBE-<uuid>`）が届くことを assert する正の対照を足した（捕捉が空振りすると落ちる）。手元の `CapturedLog` は不要になったので外した
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）

## R31. 細かいもの（手で数えた前置きの長さ・黙って捨てる待ちの timeout）
- 成果物: migrations/202612031200_satellite_kinds.sql:114
- 根拠: (a) `left(s.logical_source, 15) = 'c03-myactivity-'` は今は長さが合っているが読み違えやすく、`crates/server/src/kinds.rs` の `REASSIGNABLE_PREFIX` と二重に持つ（Task 1 F3）。(b) `web/e2e/st59-change-secrets.spec.ts:46` の `waitForResponse(…, { timeout: 5_000 }).catch(() => undefined)`（このブランチが足した行）は待ちが効かなくなっても気づけず、parked の F1（issue #410）が e2e の揺れとして戻る（Task 10 F3）
- kind: technical
- 提案: (a) `LIKE 'c03-myactivity-%'` にする（版の書き換えが検査に当たるなら、処置で理由を書いて見送ってよい）。(b) 待てなかったことをログに出すか、#410 を直すときに `.catch` を外す
- 処置: fixed 1.1 —— (a) `migrations/202612031200_satellite_kinds.sql` の `left(s.logical_source, 15) = 'c03-myactivity-'` と表示名の `left(…, length(…))` を `starts_with(…)` にした（長さを数えない。`kinds.rs` の `REASSIGNABLE_PREFIX` と同じ前置きだと注釈で名指し）。版は main に未 merge なので書き換えられ、`tools/check-migrations.sh` と `tools/check-immutable.sh` は通る。(b) `web/e2e/st59-change-secrets.spec.ts` の `.catch(() => undefined)` を、待てなかったことを試験の注記（`test.info().annotations` の `warning`。playwright の報告に出る）に残す形にした（`console` は lint の `no-console` に当たる）。`.catch` を外すのは #410 を直すとき
- 判定: ADDRESSED（re-review 5 @8d64f9206a3c6f0987b84192d127b0ce9870e85c）
