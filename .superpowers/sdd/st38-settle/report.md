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

## settle 3（final review の R16〜R24）

### R16（パスワードを変えた後の一覧が発行の日付だけ）
- 変えたもの: `web/src/WebPasswordChangePanel.tsx` —— 発行を `momentLabel`（`2026/12/04 05:00`）で出す。使わなくなった `dayLabel` の import を外した
- 試験: `web/e2e/st38-approvals.spec.ts` の Scenario 10.1（変えた後の一覧）が `/発行 \d{4}\/\d{1,2}\/\d{1,2} \d{2}:\d{2}・まだ使われていない/` まで見る
- 壊して落ちるか: 発行を日付だけに戻して（`momentLabel(...).split(" ")[0]`）その 1 本を走らせる → 1 failed。元に戻した

### R17（書き出しの説明書の種類の表の user_id）
- 変えたもの: `crates/server/src/export.rs` の `DATA_KIND_COLUMNS` の `user_id` の説明を「本人が足した種類も、最初からある種類も今の利用者の値」に直した（D23 の後の実際の値）
- 試験: `cargo test -p ashiato-server export` → 206 passed

### R18（2 つ目の移行と手書きの戻しが design / tasks に無い）
- 変えたもの: design に `D24`（2 つ目の移行の経緯・共有の台本・ST29 の台本・ST09 の試験に入れた戻しの順の回り込み・規則）。Story をまたぐ規則なので ADR `docs/adr/202612040000-source-export-view-rebuild.md`（README の一覧にも足した）。`tools/check-migrations.sh` に `check_source_export` —— ORDER で `202612031300_source_export_view` より後の版が core.source の列を足す・消す・型を変える・名前を変えるのに `source_export` を名指ししなければ落とす
- 試験: `--self-test` に 5 本（落ちる 2: 列を足す・名前を変える、通る 3: 読み出しも作り直す・制約を足すだけ・別の表）。`tools/check-migrations.sh --self-test` → self-test OK、`tools/check-migrations.sh` → マイグレーション OK、`tools/check-adr.sh` rc=0
- 壊して落ちるか: 本体の `check_source_export` の呼び出しを外す → self-test NG（落ちるはずの 2 本が rc=0）。元に戻した

### R19（ST29 の台本で付与の当て直しの失敗を捨てていた）
- 再現: `|| true` を外して失敗を NG にすると、実際に落ちていた: `ERROR: permission denied for table satellite`。当て直した表は管理者（`ashiato`）の持ち物で、`ashiato_owner` が付与できない。つまりこの後の節は付与が無いまま走っていた（指摘の懸念どおり）
- 変えたもの: `tools/check-immutable.d/202610241210_st29-satellite-credentials.sh` —— 付与の前に `./tools/db-roles.sh`（所有を移す。ほかの節の作り直しと同じ手順）を当て、どちらの失敗も NG にする
- 走らせたもの: `scripts/quiet-run immutable -- tools/check-immutable.sh` → 「書き換え禁止 OK」（NG 0）

### R20（契約の KindState の説明に型に無い分類）
- 変えたもの: `crates/server/src/approvals.rs` の doc を「種類の名前と向き」に。`satellite_api contract 1` / `page 1` で `docs/satellite-api/v1/openapi.json`・`README.md` を作り直した（説明だけの差）
- 走らせたもの: `tools/check-satellite-contract.sh` → 衛星向けの契約の検査 OK

### R21（断りの形と順）
- (a) 発行の口の形の合わない本文: `SatelliteError::InvalidBody`（`invalid_body`）を足して `name_invalid` から変えた。画面の `REFUSAL_KINDS` と文言は `invalid_body` を既に持つ。`docs/openapi.json` を作り直した（`tools/check-openapi.sh` OK）。照合はこれまでどおり本文の検査より前（D13 の断る順）。試験 `st38_issue_malformed_body_is_invalid_body`（`{"label": 1, "password": 正しい}` → 400 `invalid_body`、発行 0）
- (c) 選び直しの口: 本文を読めなくても照合を先に通し（`unclassified` へと読めない本文は照合の要る側に倒す）、429 → 403 → 400 の順にした。承認の口（照合の後に本文を読む）と同じ。試験 `st38_reassign_malformed_body_is_refused_after_throttle_and_password`（正しい合言葉 → 400、違う → 403、制限に届いた後 → 429）
  - 壊して落ちるか: 照合の条件を `is_some_and`（読めない本文は照合しない＝直す前と同じ順）に戻す → `left: 400 right: 403` で FAILED。元に戻した
- (b) 生きた承認の無い取り消しは変えない（code.md の処置に理由）。spec data-sensitivity `:256` は取り消しの後の状態（承認が無い）だけを決め、`:258` は成功も失敗も 1 行残すと決める。生きた承認が無いときの断りの形は spec に無く、求めの後の状態は求めどおり（承認は無い）なので `ok` は偽の記録でない。断りを足すと spec に無い断りの形を作り、画面の二重押し・再送で失敗の理由が出る

### R22（試験の穴）
- (a) `st38_issue_and_reassign_refuse_api_token_and_satellite_credential` —— 発行と選び直しの口に API の合言葉と衛星の資格情報で求めて、どちらも 403・発行は増えず・種類は変わらない
- (b) `st38_registry_tests.rs` —— `sqlstate()` を足し、アプリの接続は 42501、所有者は門の P0001、欄だけの種類は P0001 と文言、空にするのは 23502 を見る
- (c) `st38_pending_revoke_works_after_clock_goes_back` —— 行の `granted_at` が 12:00、`revoked_at` が 11:00（承認より前）であることを見る
- (d) `st38_declare_changing_only_the_origin_returns_the_write_to_pending` —— 行の数でなく、画面のログインで `GET /satellites` を読み、「睡眠」の `health` の書くが `pending` であることを見る
- 走らせたもの: `scripts/quiet-run st38 -- cargo test -p ashiato-server st38`（`-- --list` で 76 本）→ 76 passed

### R23（画面の細部）
- (a) `messages.ts` の使われていない `satellites.collapse` と `approvals.openKind` を消した
- (b) `SatelliteApprovals` に `onWorking` を足し、承認・見送る・取り消しを送っている間は親の `busy` を立てる（`SatellitesPanel` は `setBusy` を渡す）。発行・外す・登録は送っている間押せない。試験 `SatelliteApprovals.test.tsx`「取り消しを送っている間は、親に…」—— `onWorking` が true → false の順に呼ばれる。壊して（`onWorking` を呼ばない）→ FAILED。元に戻した
- (c) `ApprovalBand` は読めなかったとき前の件数を保つ（0 にしない）。試験 `ApprovalBand.test.tsx`「読み直しが読めなかったときは…」。壊して（失敗で 0 に戻す）→ FAILED。元に戻した

### R24（細かいもの）
- (a) `lib.rs` —— `approvals` の doc を「衛星の宣言と承認の状態」に、`kinds` に「種類の登録簿の読み出しと、論理ソースの種類の選び直し」の doc を付けた
- (b) `web_session::check_given_password` の `#[allow(dead_code)]` を外した（clippy `-D warnings` 0）
- (c) `premises.md` の P8 の注を「spec の段では 2 で止め、下流の Task 2 が 4 に上げた」に直し、表の確かさ 4 と合わせた
- (d) 最初の承認の前に、最初の 2 つの AI の行が 2 行無ければ `RAISE EXCEPTION`（JOIN で黙って減らして印だけ入れない）。試験は `tools/check-immutable.d/202612031400_st38-satellite-approvals.sh` の新しい節 —— 取引の中で印を消し、`ashiato.ai-local` の識別子を変えて版を当て直し、`ERROR:` と文言で落ちることを見て ROLLBACK する
  - 壊して落ちるか: `RAISE EXCEPTION` を `RAISE NOTICE` にして `check-immutable.sh` → 「NG 欠けた DB で落ちなかった」・書き換え禁止 NG。（最初は文言だけを見ていて NOTICE でも通ったので、`ERROR:` まで見る形に直してから確かめた。）元に戻した

### 全体
- `cargo fmt --all -- --check` rc=0 / `cargo clippy --workspace --all-targets -- -D warnings` rc=0
- `scripts/quiet-run server -- cargo test -p ashiato-server` → 2147 passed・1 failed（新しい `st38_issue_malformed_body_is_invalid_body` が `"not json"` を送っていて、照合が先なので 403 —— 試験の誤り。合言葉つきの壊れた本文に直し、st38 の 76 本で passed）。その後 `media_migration` 13 passed・`export` 206 passed
- `scripts/quiet-run immutable -- tools/check-immutable.sh` → 書き換え禁止 OK
- `tools/check-migrations.sh`（と `--self-test`）OK / `tools/check-openapi.sh` OK / `tools/check-satellite-contract.sh` OK / `tools/check-adr.sh` rc=0 / `tools/check-shared-appends.sh` OK
- `cd web && npx tsc --noEmit && npx vitest run && npm run lint` → rc=0（539 passed）
- `WEB_PORT=5238 scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts settings-satellites.spec.ts st59-change-secrets.spec.ts'` → 42 passed（5180 は ashiato2-st24 の vite が使っていて、既定のままだとそのサーバを使い回して global-setup のログインが 401 になったので、空いた番号で立てた）

## settle（re-review 3 の New Breakage R25・R26）

### R25（rejected）
- 再現しない。`crates/server/src/web_session.rs:1479-1485` の doc は `///` が切れ目なく続いて `check_given_password` に付く。中ほどの `///`（中身の無い doc の行）は段落の区切りで、`#[allow(dead_code)]` の行の前から元々あった（`git show 2deca8ceb -- crates/server/src/web_session.rs`: `-#[allow(dead_code)]` の次の行が元からの ` ///`）
- `awk` で `crates/server/src/*.rs` から「`///` の次の行が空」の箇所を探して 0 件。コードは変えていない

### R26（fixed）
- 再現: 直す前の版（`git show HEAD:tools/check-migrations.sh`）の `source_column_alters` に `ALTER TABLE core.source ADD note2 text;` / `DROP retired_on;` / `ALTER retired_on TYPE date;` を通すと、どれも空（拾わない）
- 直し: `ALTER TABLE core.source` の後ろを `,` で句に割り、句ごとに `ADD [COLUMN] [IF NOT EXISTS] <列> <型>` / `DROP [COLUMN] [IF EXISTS] <列>` / `ALTER [COLUMN] <列> [SET DATA] TYPE` / `RENAME` を拾う。列名は `[a-z_][a-z0-9_$]*` か引用符。`ADD CONSTRAINT|PRIMARY|UNIQUE|CHECK|FOREIGN|EXCLUDE`・`DROP CONSTRAINT` の句は外す（`ALTER COLUMN … SET DEFAULT / SET NOT NULL / DROP DEFAULT` は TYPE が無いので拾わない）
- 手で 13 の文を通した: `ADD col2 int`・`DROP note`・`ALTER note TYPE varchar`・`ALTER COLUMN note SET DATA TYPE text`・`ADD "Note" text`・`ADD COLUMN note numeric(10,2)`・`ADD CONSTRAINT c CHECK (true), DROP x`（`DROP x` だけ）・`RENAME a TO b` は拾い、`ALTER COLUMN note DROP DEFAULT`・`DROP CONSTRAINT x`・`ADD CONSTRAINT c CHECK (a IN (1,2))`・`ENABLE ROW LEVEL SECURITY`・`core.source_kind ADD x int` は拾わない
- self-test に足した: fail 5 本（`ADD note2 text`・`ADD "Note" text`・`DROP retired_on`・`ALTER retired_on TYPE date`・`ADD CONSTRAINT … , DROP retired_on`）、pass 1 本（`ALTER COLUMN retired_on SET DEFAULT now(), ALTER retired_on SET NOT NULL`）。`DROP DEFAULT` / `DROP CONSTRAINT` の pass 例は、別の規則（前進側の破壊的変更。`DROP` を含む ALTER TABLE を一律に見る）が落とすので置かなかった
- 走らせたもの: `tools/check-migrations.sh --self-test` → `self-test OK`（rc=0）/ `tools/check-migrations.sh` → `マイグレーション OK`（rc=0）

## settle（final review 2 回目の R27〜R31）

### R27（fixed）
- 再現: このブランチの全部の版を当てた scratch の DB（`st38neg`）で `ALTER TABLE core.source ADD COLUMN st38_probe text` と、末尾に `s.st38_probe` を足した `CREATE OR REPLACE VIEW core.source_export` を当てた後、直す前の版（`git show HEAD:migrations/202612031300_source_export_view.sql`）を当てると `ERROR:  cannot drop columns from view`。直した後の版で全部の版を当て直すと落ちず、読み出しに `st38_probe` が残る（1）
- 直し: `migrations/202612031300_source_export_view.sql` を `DO $$ … IF to_regclass('core.source_export') IS NULL THEN CREATE VIEW … $$` に。注釈を実際の動きに合わせた（注釈の `cannot drop columns` は破壊的変更の検査の正規表現に当たるので日本語に言い換えた）。ADR `docs/adr/202612040000-source-export-view-rebuild.md` の決定に「足した列がもう読み出しにあるときは何もしない」と理由を足した
- 検査: `tools/check-immutable.d/202612031400_st38-satellite-approvals.sh` に「読み出しに列を足した後の版の後でも、全部の版を当て直せる」節（取引の中で列を足した後の版の形を置き、ORDER の全部の版を当て直して ROLLBACK）
- 走らせたもの: `scripts/quiet-run imm -- tools/check-immutable.sh` → `OK 足した列を持ったまま、全部の版を当て直せた`・`書き換え禁止 OK`（rc=0）

### R28（fixed）
- 再現: 直す前の `check_source_export` は `f="$d/$line.sql"` だけを読む（戻し側を見ない）
- 直し: `$line.sql` と `$line.down.sql` の両方に同じ判定。self-test に fail（戻しが `DROP COLUMN IF EXISTS note` だけ）・pass（戻しが `DROP VIEW IF EXISTS` → `DROP COLUMN` → `CREATE VIEW`）を足した
- 走らせたもの: `tools/check-migrations.sh --self-test` → `self-test OK` / `tools/check-migrations.sh` → `マイグレーション OK`

### R29（fixed）
- `st09_mig_down_drops_when_empty_and_keeps_tables_with_rows` の手書きの `DROP VIEW` を `SOURCE_EXPORT_DOWN`（`include_str!` で本物の `.down.sql`）に
- 走らせたもの: 下の cargo test で `media_migration_tests::st09_mig_down_drops_when_empty_and_keeps_tables_with_rows ... ok`

### R30（fixed）
- 試験の受け口をプロセス全体の `crate::archive_flow_tests::captured_log()` に替え、`spawn_blocking` の中で出した `PROBE-<uuid>` が届くことを先に assert（`export_job_tests.rs` の R24 と同じ形）。手元の `CapturedLog` は外した
- 走らせたもの: `scripts/quiet-run r -- cargo test -p ashiato-server -- st38_ st09_mig_ export media_migration` → `294 passed; 0 failed`（`st38_reassign_tests::st38_reassign_requests_are_logged_without_the_password ... ok`）/ `cargo clippy -p ashiato-server --all-targets -- -D warnings` rc=0

### R31（fixed）
- (a) `left(…, 15)` と表示名の `left(…, length(…))` を `starts_with(…)` に。`tools/check-immutable.sh`（全版を当てる・当て直す）と上の cargo test（st38 の種類の試験）で通る
- (b) `.catch(() => undefined)` を `test.info().annotations.push({ type: "warning", … })` に（`console.warn` は eslint の `no-console` で落ちた）
- 走らせたもの: `npx eslint e2e/st59-change-secrets.spec.ts --max-warnings 0` rc=0 / `npm run typecheck` rc=0 / `scripts/quiet-run e2e -- bash -c 'cd web && npm run -s test:e2e -- st59-change-secrets'` → `9 passed`
