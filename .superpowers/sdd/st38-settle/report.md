# ST38 settle の fix report

## 回 1（R1〜R14）

### R1 / R7（`npm run lint` が rc=1）
- 変えたもの: `web/e2e/st38-approvals.spec.ts` —— `await res.json()` を `const json: unknown = …` で受ける。`test.beforeEach(async ({}, testInfo)` は、`(_fixtures, testInfo)` にすると Playwright が「First argument must use the object destructuring pattern」で全体を落とした（e2e で確かめた）ので、空の形のまま `// eslint-disable-next-line no-empty-pattern` と理由の注釈を付けた（Playwright の求める形）
- 走らせたもの: `cd web && npx tsc --noEmit && npx vitest run && npm run lint` → tsc rc=0・vitest 59 files / 537 passed・eslint は error 0（rc=0）
- 11.1 の検証コマンドに lint を足すことはしていない（tasks.md の `[x]` の Task の検証コマンドの書き換えは plan_fix の道で、この指摘は検証コマンドが不成立なのではなく違反そのもの。直した後の木で 9.1 の lint は通る）

### R2（宣言の「外した」「見送った」印を消す UPDATE を守る検査が無い）
- 変えたもの: `tools/check-immutable.d/202612031400_st38-satellite-approvals.sh` —— 衛星「旅行メモ」に `health`（外す）と `stay`（見送る）の宣言を置き、アプリの接続で空の欄を埋める UPDATE が通ることを見た後、`st38_refused` を 3 本足した（外した宣言の `withdrawn_at`/`withdrawn_reason` を NULL に戻す・外した理由を書き換える・見送った宣言の `dismissed_at` を NULL に戻す）。最後の数え上げを `3,2,1`（宣言 3 行・印のある宣言 2 行・取り消した承認 1 行）に
- 走らせたもの: `scripts/quiet-run immutable -- tools/check-immutable.sh`（結果は下の「全体」）

### R3（`core.data_kind` の利用者識別子が NULL）
- 変えたもの: `migrations/202612031200_satellite_kinds.sql` —— `user_id uuid NOT NULL`、本体の 17 行に nil の UUID を入れる（`INSERT … SELECT … FROM (VALUES …)`）。`design.md` に `D23（仮）`（反転条件つき）、`provisional.py add … --id D23 --source review/code.md#R3`。`st38_pending_tests.rs` の「…行は利用者識別子を持つ」の数え上げに `core.data_kind` と `core.kind_field` を足した
- 走らせたもの: `cargo test -p ashiato-server st38_`（下の「全体」）

### R4（製品名の一覧が試験で固定されていない）
- 変えたもの: `st38_myactivity_tests.rs` に `st38_myactivity_product_list_matches_spec_and_migration` —— `SEARCH_WATCH_PRODUCTS` と移行の `IN (…)` の行（`include_str!`）を、それぞれ spec の 5 つと突き合わせる
- 壊して落ちるか: `worker.rs` の一覧から `Google 検索` を抜いた → FAILED。移行の一覧を `IN ('YouTube', '検索')` にした → FAILED。どちらも元に戻した

### R5（応答の見出しを見ていない）
- 変えたもの: `st38_approve_tests.rs` / `st38_issue_tests.rs` / `st38_reassign_tests.rs` —— 求めを送る helper（`send` / `issue` / `put_kind`）が応答の見出しを thread_local に積み、3 つの「…残らない」の試験で、見出しが空でないことと、パスワード（発行は値も）を含まないことを足した
- 壊しては見ていない（今のコードが見出しにパスワードを出す経路を持たない）

### R6（ST45 の Story の本文に欄を抜くことが無い）
- `deferred ST45`。ST45 には openspec の change が無く（`ls openspec/changes | grep st45` は 0 件）、申し送りは `docs/handoff/ST45.md:38-49` の節に、欄の引き方・試験の材料（位置を承認していない衛星に座標が渡らない）・原本の EXIF まで書いてある。Story の本文は `/stories` が要件から作るもので、この段では書き換えない

### R8（衛星を外しても帯の件数が古いまま）
- 変えたもの: `web/src/SatellitesPanel.tsx` の `run` —— 口が通ったら一覧を読み直した後に `notifyApprovalsChanged()`（外す・登録・発行のどれでも）。`ApprovalBand.tsx` の説明の文も直した
- 試験: `satellites.test.tsx` に「衛星を外したら、承認待ちの帯に読み直しを知らせる（R8）」。直す前の `SatellitesPanel.tsx` に戻すと FAILED、直した後は passed

### R9（書き出しの view が `SELECT s.*`）
- 変えたもの: `migrations/202612031300_source_export_view.sql` —— 列を名指し（今の `core.source` の 17 列 + `kind`。開発用の DB の `information_schema.columns` と同じ順）。後の版が `core.source` を変えるときは読み出しも作り直すことを注釈に書いた（注釈に `DROP VIEW` の語を書くと `tools/check-migrations.sh` が破壊的変更とみなすので、言い換えた）。`export.rs` の `SOURCE_COLUMNS` にも同じことを書いた
- `s.*` のままだと、後の版が `core.source` に列を足した後でこの版を当て直すと、`kind` の位置がずれて CREATE OR REPLACE が落ちる。名指しにすれば当て直しは同じ定義になる。足し忘れは既にある `missing_view_columns`（export の試験）が落とす
- 走らせたもの: 開発用の DB に当て直し `psql -v ON_ERROR_STOP=1 < migrations/202612031300_source_export_view.sql` → rc=0。`cargo test -p ashiato-server`（下の「全体」）

### R10（欄だけの種類の書く宣言）
- `rejected`。spec（satellite-platform spec.md:7）は名指しできる種類を「本体の種類（`unclassified` を除く）」とし、欄だけの種類を書く宣言から外す文が無い。ST38 では衛星が書く口が無く、どの書く承認もまだ何も許さない。`docs/handoff/ST39.md` の ST38 の節に、書き込みの口を作るときに決めることとして申し送りを足した

### R11（契約が `invalid_body` の形を載せていない）
- 変えたもの: `satellite_api.rs` の `DeclarationBody` / `DeclaredWrite` に `#[serde(deny_unknown_fields)]`（契約では `additionalProperties: false`）と `read` / `write` の `#[schema(max_items = 64)]`。`approvals::MAX_ITEMS` を `pub` に。契約とページを `cargo run -p ashiato-server --bin satellite_api -- contract 1 / page 1 / index` で作り直した（`docs/satellite-api/v1/openapi.json` と `v1/README.md` が変わる。版の一覧の README は同じ）
- 試験: `st38_declare_tests.rs` に `st38_declare_contract_states_what_parse_refuses` —— 契約の `additionalProperties` と `maxItems` が `MAX_ITEMS` と同じこと、`parse` が上限ちょうどを通し、65 個・ほかの欄を断ること
- 壊して落ちるか: `DeclarationBody` の `deny_unknown_fields` を消した → FAILED。元に戻した
- 走らせたもの: `scripts/quiet-run satcheck -- tools/check-satellite-contract.sh` → rc=0（「衛星向けの契約の検査 OK」）

### R12（`LookupFailed` で行が残らない）
- 変えたもの: `web_session.rs` の `gate_web_session` —— `LookupFailed` のとき、`entry(None, "forbidden", 500)` を書けたら書いてから 500 を返す（DB が落ちていれば書けないので、書けなくても 500）
- 試験: `st38_approve_tests.rs` に `st38_approve_lookup_failure_leaves_a_row` —— `AUTHN` を `LookupFailed` にして承認の口を直に呼び、500 と `("forbidden", 500)` の行 1 つを見る
- 壊して落ちるか: 足した書き込みを消した → FAILED。元に戻した

### R13（照合の印が commit の前に放される）
- 変えたもの: `web_session::check_given_password` が `(PasswordCheck, Option<LoginCheckPermit>)` を返し、通ったときだけ印を返す（断ったときは返さない。失敗の遅れの間ほかの照合を止めない R26 のまま）。`approvals.rs`（承認）・`satellite_admin.rs`（発行）・`kinds.rs`（選び直し）が印を関数の終わり（commit の後）まで持つ。画面のパスワードの差し替えは同じ `LOGIN_CHECK` の印を取るので、照合と commit の間に差し替えが終わらない
- 試験: `st38_approve_tests.rs` の `held_until_commit` —— pool の外の接続で書き込みの手前の行（衛星の行・論理ソースの行）を `FOR UPDATE` で押さえ、求めが錠を待っている間に印が 300 ms 取れないこと、錠を放した後に求めが通り印が取れることを見る。承認・発行・選び直しの 3 本（`st38_*_holds_the_check_permit_until_commit`）
- 壊して落ちるか: `check_given_password` が通ったときも印を放すようにした → 3 本とも FAILED。元に戻した

### R14（帯の読み直しの答えの順）
- 変えたもの: `web/src/ApprovalBand.tsx` —— 読み直しに番号を振り、最後に出した読み直しの答えだけを件数に使う
- 試験: 新しい `web/src/__tests__/ApprovalBand.test.tsx` —— 2 本の読み直しを重ね、新しい答え（0 件）の後に古い答え（1 件）を着かせて、帯が出ないことを見る。直す前の `ApprovalBand.tsx` に戻すと FAILED、直した後は passed

### 全体
- `cargo fmt --all -- --check` rc=0 / `cargo clippy --workspace --all-targets -- -D warnings` rc=0（warning 0）
- `scripts/quiet-run server -- cargo test -p ashiato-server` → lib 2145 passed・0 failed・3 ignored、bin 53 passed（rc=0）。1 回目は DB のコンテナが消えていて接続できず落ちたので、`tools/db.sh up -d --wait db` と `tools/db-roles.sh` で立て直して走らせ直した
- `scripts/quiet-run immutable -- tools/check-immutable.sh` → 「書き換え禁止 OK」。ST38 の節は OK 17 行（足した 4 行を含む）
- R2 の壊し: 移行の `satellite_declaration_guard` から `withdrawn_at` / `withdrawn_reason` / `dismissed_at` の 3 行を消して `check-immutable.sh` → rc=1・「書き換え禁止 NG」。NG は「外した宣言の印を消す UPDATE が通ってしまった」「外した宣言の理由を書き換える UPDATE が通ってしまった」「見送った宣言の印を消す UPDATE が通ってしまった」「行の数か取り消しの印が変わった: 3,0,1（3,2,1 のはず）」の 4 行。移行は元に戻した
- `tools/check-migrations.sh` rc=0 / `tools/check-openapi.sh` 「API の契約 OK」/ `tools/check-satellite-contract.sh` 「衛星向けの契約の検査 OK」
- `cd web && npx tsc --noEmit && npx vitest run && npm run lint` → rc=0（vitest 59 files・537 passed、eslint の error 0）
- `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts settings-satellites.spec.ts st59-change-secrets.spec.ts'` → 42 passed
- `python3 scripts/review_triage.py . st38-satellite-kind-approvals --no-verdict` → triage: OK

## settle 2（R15）

### R15（前の形を当てた DB で種類の表の user_id が空のまま残る）
- 再現: 前の版（b5e7d0f8a より前。`user_id uuid` で空を許し、行は user_id 無しで入れていた）の形を、`ALTER TABLE core.data_kind ALTER COLUMN user_id DROP NOT NULL; UPDATE core.data_kind SET user_id = NULL;` で作り、HEAD の `202612031200_satellite_kinds.sql` を当て直した → `CREATE TABLE IF NOT EXISTS` と `ON CONFLICT (id) DO NOTHING` が何もせず、17 行の user_id が空・列は空を許したまま（下の検査の出力 `17,YES`）。指摘のとおり
- 変えたもの: `migrations/202612031200_satellite_kinds.sql` —— 種類の行を入れた直後に `UPDATE core.data_kind SET user_id = <nil> WHERE user_id IS NULL;` と `ALTER TABLE core.data_kind ALTER COLUMN user_id SET NOT NULL;`。user_id の更新は種類の門（`data_kind_guard`。番号・名前・欄だけの印だけを止める）に当たらない。新しい DB では UPDATE は 0 行・ALTER は何もしない
- 試験: `tools/check-immutable.d/202612031400_st38-satellite-approvals.sh` の末尾に節「ST38: 前の形の種類の表へ当て直すと、user_id の空が埋まり必須になる」—— 上の再現の形を作って版を当て直し、空の数と `is_nullable` が `0,NO` であることを見る
- 壊して落ちるか: 移行を HEAD の版に戻して `scripts/quiet-run immutable-old -- tools/check-immutable.sh` → 「書き換え禁止 NG」・`NG 当て直した後の種類の表: 17,YES（0,NO のはず）`（ログ `.superpowers/sdd/logs/20261204-024757-immutable-old.log:1479`）。直した版に戻した
- 走らせたもの:
  - `scripts/quiet-run immutable -- tools/check-immutable.sh` → 「書き換え禁止 OK」・`OK 空の user_id は埋まり、列は必須になった`
  - `tools/check-migrations.sh` → 「マイグレーション OK」
  - `scripts/quiet-run st38 -- cargo test -p ashiato-server st38`（`-- --list` で 73 本）→ 73 passed・0 failed。1 回目は試験の DB が起動しておらず接続できずに落ちたので、`tools/db.sh up -d --wait db` と `tools/db-roles.sh` の後に走らせ直した
- 限界: 版の記録（`migration_ledger.applied`）に前の版が載っている DB では、版は当て直されない（指紋の違いを警告に出すだけ。`migration_ledger.rs` の `warn_changed_fingerprints`）。ST38 は main に入っておらず（`git show main:migrations/ORDER` に版が無い）、前の版を当てた DB は ST38 の開発用だけなので、作り直せば足りる。当て直す経路（記録の無い古い DB・`check-immutable.sh` の 2 回当て）はこの直しで揃う
