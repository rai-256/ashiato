# ST38 実装タスク — 衛星ごとに、読む種類と書く種類を承認できる

読む順: `deep.md`（Q1〜Q7 と C1〜C11。第 1 回は推奨で先に書いてある）→ このファイル → `specs/data-sensitivity/spec.md` → `specs/satellite-platform/spec.md` → `design.md` → `premises.md` → `CLAUDE.md`。

**前提**: requires の ST29（衛星の資格情報）と ST42（衛星向けの契約）は archive 済みで main にある。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: …`）、TypeScript の e2e はコメント、bash は `echo "== Scenario: …"`。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change で ST38 が印を置く Scenario は 61 本**（data-sensitivity の ADDED 46 本・satellite-platform の ADDED 11 本・MODIFIED に足した 4 本）。全部このファイルのどこかの Task が名指しする。
  MODIFIED で本文をそのまま写した Scenario（satellite-platform の 3 つの Requirement の 20 本）の印は ST29・ST42 が持っている。**消さない・名前を変えない**。発行に合言葉が要るようになるので、その試験は合言葉を付けるよう直す（Task 6）
- **本人の決定（下流は変えない）**: 第 1 回の 7 問は推奨で書いた（答えが違えば `spec --answers` が写し直す）。Q1 外部 AI に検索・視聴の履歴を最初は承認しない / Q2 居た位置も URL の座標も「位置」として抜く欄に載せる /
  Q3 承認と発行（と種類の選び直し）で画面の合言葉を入れ直す / Q4 衛星が自分の資格情報で宣言を送る / Q5 知らない製品は未分類に入れ、本人が選ぶ / Q6 合言葉を変えた後に資格情報の一覧を出し、まとめて取り消せる / Q7 推奨の画面の形。
  聞かない既定: C1〜C11（deep.md）。決定: D1・D2・D4・D5・D7・D11・D13〜D17。仮: D3・D6・D8・D9・D10・D12・D18・D19（反転条件は design）
- **名前は統一する**: 種類の表 `core.data_kind`・欄の表 `core.kind_field`・宣言 `core.satellite_declaration`・承認 `core.satellite_approval`・印 `core.initial_approval_applied`・論理ソースの列 `core.source.kind_id`・トリガ `core.source_kind_fill`。
  口 `GET /kinds`・`PUT /sources/{logical_source}/kind`・`POST /satellites/{id}/approvals`・`DELETE /satellites/{id}/approvals/{kind}/{direction}`・`POST /satellites/{id}/declarations/{kind}/{direction}/dismiss`・`PUT /satellite/v1/declaration`・`GET /satellite/v1/declaration`。
  断りの種別 `wrong_password`・`not_declared`・`unclassified`・`removed`・`not_reassignable`・`unknown_kind`・`invalid_origin`・`invalid_body`・`builtin_satellite`。
  サーバの部品 `crates/server/src/kinds.rs`（種類の登録簿と口）・`crates/server/src/approvals.rs`（宣言・承認・見送る・状態）。試験の名前の接頭辞は `st38_`（`crates/server/src/st38_*_tests.rs`）。画面の e2e は `web/e2e/st38-approvals.spec.ts`
- **種類の名前（17 個）は spec のとおりに書き、変えない**（衛星向けの契約の版 1 に固まる。D1）
- **移行は当て直しで本人の状態を上書きしない**: 種類は空の行だけ埋める・最初の承認は印を見る・選び直した種類と取り消した承認を戻さない（D2・D5）
- **今の承認は行の状態で決める**（時刻を比べない。D4）。宣言と承認の行は消さない
- **この Story は記録を読む口も書く口も開けない**。衛星の資格情報で 2xx を返すのは `/satellite/v1/me` と宣言の 2 つの口だけ（MODIFIED「衛星の資格情報では、まだどの口も通らない」）。承認に従って記録を返す・欄を抜くのは ST45
- **入れた合言葉・資格情報の値を、読み出しの記録・ログ・応答の見出しに出さない**（試験の値も偽の値だけ）
- **壊してはいけないもの**（Story）: ST29 の衛星の登録と資格情報（発行に合言葉が要ること以外の振る舞い）・既存の論理ソースの登録簿（名前と既存の列）。既存の試験は、発行に合言葉を付ける直しのほかは変わらず通る
- **新しい Rust の crate・npm の依存を足さない**。移行は `migrations/<YYYYMMDDHHMM>_satellite_kinds.sql` と `.down.sql` の 1 対で、`migrations/ORDER` の末尾に 1 行
- **長いコマンドは `scripts/quiet-run`**（cargo test・e2e）。書き換え禁止の検査は Story ごとの新しいファイル `tools/check-immutable.d/<YYYYMMDDHHMM>_st38-satellite-approvals.sh` に置き、共有の台本の本体に書き足さない

## Task 1: 種類の表・論理ソースの種類・欄の表・最初の承認の移行と、種類を読む口（D1・D2・D4・D5・D6・D14 の `GET /kinds`・D17）

- [ ] 1.1 移行 `migrations/<YYYYMMDDHHMM>_satellite_kinds.sql`（と `.down.sql`、`migrations/ORDER` の末尾に 1 行）: `core.data_kind`（17 行・固定の番号）・`core.source.kind_id` と `core.source_kind_fill`（空なら未分類。`field_only` の種類は拒む）・27 本の割当て（空の行だけ）・
  実行時に足されていたマイアクティビティの行の割当て（`display_name` の製品名を D3 の一覧で。空の行だけ）・`kind_id` を `NOT NULL` に・`core.kind_field`（D6 の行。撮影位置の欄の名前は `crates/server/src/media.rs` の解析から写す）・
  `core.satellite_declaration`・`core.satellite_approval`（生きた行の一意の索引・`DELETE` を拒むトリガ・空の欄を埋める `UPDATE` だけを許すトリガ）・`core.initial_approval_applied` と最初の承認 23 行（印が無いときだけ）。`crates/server/src/grants.sql` に D17 の権限を足す。
  `crates/server/src/kinds.rs` に種類の読み出しと `GET /kinds`（画面のログインだけ。`docs/openapi.json` に載せる）を置く
  試験（`crates/server/src/st38_registry_tests.rs`。名前は `st38_registry_` で始める）: `移行の後、17 の種類が名前と表示名で並ぶ`・`種類の表示名を変えても、宣言と承認は同じ種類を指したまま`・`移行の後、すべての論理ソースが表のとおりの種類を持つ`・`種類を指さずに足した論理ソースは未分類に入る`・
  `種類を空にした論理ソースの行は作れない`・`写真の撮影位置は写真の位置の種類に属する`・`検索・視聴の履歴の居た位置と URL の座標は位置の種類に属する`・`移行の後、2 つの AI の承認は最初の表のとおり`・`取り消した最初の承認は、移行を当て直しても戻らない`（取り消しは DB に直に印を付けてよい）・`移行を当て直しても最初の承認は増えない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_registry_ && test "$(cargo test -p ashiato-server st38_registry_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0 /
  `tools/check-migrations.sh` rc=0 / `tools/check-openapi.sh` rc=0

## Task 2: マイアクティビティの製品名で種類を入れる（D3）

- [ ] 2.1 `crates/server/src/archive/worker.rs` の `ensure_myactivity_source` が製品名から種類を決めて入れる（`SEARCH_WATCH_PRODUCTS`。既にある行は変えない）。一覧を `classify.rs` の試験の材料（製品「検索」）と突き合わせ、premises.md の P8 の行の結果を書き直す（確かさ 4 に上げる）
  試験（`crates/server/src/st38_myactivity_tests.rs`。名前は `st38_myactivity_` で始める。書庫の取り込みの試験の材料の作り方（`archive_flow_tests.rs`）に合わせる）: `書庫の検索・YouTube・Chrome の製品は検索・視聴の履歴に入る`・`書庫で初めて見た製品は未分類に入る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_myactivity_ && test "$(cargo test -p ashiato-server st38_myactivity_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server archive_'` rc=0（書庫の取り込みの既存の試験が通る）

## Task 3: 種類を選び直す口（D13・D14・D19）

- [ ] 3.1 `PUT /sources/{logical_source}/kind` を `kinds.rs` に置く。`c03-myactivity-` で始まる論理ソースだけ。`unclassified` へは合言葉なし、ほかへは `web_session.rs` の今の合言葉の照合（失敗の数えの共有・回数の制限）。断る順はログインの印 → 呼び出し元 → JSON → 回数の制限 → 合言葉 → 種類。
  読み出しの記録に口の名前 `source-kind` で 1 行（合言葉を残さない）。`docs/openapi.json` に載せる
  試験（`crates/server/src/st38_reassign_tests.rs`。名前は `st38_reassign_` で始める）: `合言葉を入れ直すと、未分類の製品を位置に選び直せる`・`合言葉が違えば種類は変わらない`・`未分類へ戻すのに合言葉は要らない`・`マイアクティビティでない論理ソースは選び直せない`・`移行を当て直しても、選び直した種類は戻らない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_reassign_ && test "$(cargo test -p ashiato-server st38_reassign_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` rc=0 / `tools/check-openapi.sh` rc=0

## Task 4: 宣言の口と、衛星向けの契約の 1.1（D7・D8・D15）

- [ ] 4.1 `crates/server/src/approvals.rs` に宣言の置き換え（衛星の行を `FOR UPDATE`・差だけを行に・外した種類の承認を `'undeclared'` で取り消す・分類の変更は外して宣言し直す・同じなら何もしない）と状態の決め方（D4）を置く。
  `satellite_api.rs` に `PUT /satellite/v1/declaration` と `GET /satellite/v1/declaration` を足す（`lib.rs` の router に字面の `.route(` で。最初の 2 つの AI は 409）。`SatelliteApiDoc` に 2 つの口と型を載せ、`docs/satellite-api/versions.json` の版 1 を `1.1` にし、`docs/satellite-api/v1/*` を bin で書き出し直してコミットする。
  `satellite-platform` の MODIFIED「衛星の資格情報では、まだどの口も通らない」の印を持つ試験（`satellite_routes_tests.rs`・`st42_tests.rs`）が、宣言の口を衛星向けの契約の口として数えて通るように直す（印の名前は変えない）
  試験（`crates/server/src/st38_declare_tests.rs`。名前は `st38_declare_` で始める）: `宣言を送ると、宣言した種類が承認待ちで返る`・`状態を読む口は今の宣言と承認を返す`・`知らない種類・未分類・形の合わない本文は断られ、宣言は変わらない`・`同じ宣言を何度送っても、宣言と承認の行は増えない`・
  `書く種類の分類だけを変えると、書く承認は承認待ちに戻る`・`最初の AI の資格情報では宣言できない`・`資格情報の無い求めと、衛星でない資格情報は宣言の口を通らない`・`衛星向けの契約は宣言の口を載せ、版は 1.1`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_declare_ && test "$(cargo test -p ashiato-server st38_declare_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server satellite_routes && scripts/quiet-run ct -- cargo test -p ashiato-server st42_'` rc=0 /
  `scripts/quiet-run contract -- tools/check-satellite-contract.sh` rc=0 / `tools/check-satellite-contract.sh --self-test` rc=0

## Task 5: 承認・取り消し・見送る・衛星を外すと取り消す（D4・D13・D14・D18）

- [ ] 5.1 `approvals.rs` に承認の口（合言葉の照合は Task 3 と同じ）・取り消しの口（合言葉なし。`'person'` で取り消し、宣言に `dismissed_at`）・見送るの口を置く。`satellite_admin.rs` の衛星を外す処理が、同じまとまりで生きた承認を `'removed'` で取り消し、生きた宣言を `'removed'` で外す。
  `GET /satellites` に衛星ごとの `kinds`・`declared` と `pending_total` を足す（最初の 2 つの AI は `unclassified` を除く 16 種類の読むを並べる。D8）。読み出しの記録の口の名前は `satellite-approval`。どの口も `docs/openapi.json` に載せる
  試験（`crates/server/src/st38_approve_tests.rs`。名前は `st38_approve_` で始める。時刻はアプリの時計を差し替えて進める・戻す）: `外部 AI に検索・視聴の履歴を後から承認できる`・`合言葉を入れ直すと、宣言された種類を承認できる`・`合言葉が違えば承認されない`・`失敗が回数の制限を超えると、正しい合言葉でも承認できない`・
  `宣言していない種類と未分類は承認できない`・`書く種類も合言葉を入れ直して承認する`・`取り消しに合言葉は要らない`・`API の合言葉と衛星の資格情報では承認できない`・`承認の求めは読み出しの記録に残り、合言葉は残らない`・
  `宣言を増やすと、増えた種類だけが承認待ちになる`・`宣言から外した種類の承認は取り消され、もう一度宣言すると承認待ちから`・`見送った種類は承認待ちから外れる`・`取り消した種類は承認待ちに戻らない`・
  `衛星を外すと承認が取り消され、登録し直すと何も承認していない`・`時計が戻った後の取り消しも効く`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_approve_ && test "$(cargo test -p ashiato-server st38_approve_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15'` rc=0 / `tools/check-openapi.sh` rc=0

## Task 6: 資格情報の発行に合言葉を求める（D13。ST29 の口を変える）

- [ ] 6.1 `satellite_admin.rs` の `credentials_post` に今の合言葉の照合を足す（本文 `{"label"?, "password"}`。JSON でなければ 415。読み出しの記録の口の名前は `satellite-credential-issue`。値と合言葉を残さない）。`docs/openapi.json` の本文の型を直す。
  資格情報を発行している既存の試験（`grep -rln "credentials" crates/server/src/*_tests.rs` で出るもの。ST29・ST42・ST44 の試験）と試験の助け（`testdb.rs` など）を、正しい合言葉を付けて発行するよう直す（印の名前と確かめる中身は変えない）
  試験（`crates/server/src/st38_issue_tests.rs`。名前は `st38_issue_` で始める）: `合言葉が違えば資格情報は発行されない`・`失敗が回数の制限を超えると、正しい合言葉でも発行されない`・`発行の求めは読み出しの記録に残り、合言葉と値は残らない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_issue_ && test "$(cargo test -p ashiato-server st38_issue_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server satellite_'` rc=0（ST29 の試験が合言葉つきで通る）/ `tools/check-openapi.sh` rc=0

## Task 7: 行を消せないことと、書き出し（D4・D11・D17）

- [ ] 7.1 `tools/check-immutable.d/<YYYYMMDDHHMM>_st38-satellite-approvals.sh` を足す（ST29 のファイルと同じ形。アプリの接続で宣言と承認の行の `DELETE`・`TRUNCATE`、生きていない行の取り消しの印を消す `UPDATE`、`core.source.kind_id` を空にする `UPDATE` が拒まれることを見る）。
  `export.rs` の分類に 4 つの表を `Include`（列の一覧を足す）、`initial_approval_applied` を `Exclude` で足し、`SOURCE_COLUMNS` に種類を足す
  試験: bash の台本の中に `宣言と承認の行は消せない`（`echo "== Scenario: 宣言と承認の行は消せない"`）。Rust（`crates/server/src/st38_export_tests.rs`。名前は `st38_export_` で始める）: `種類と承認は全記録の書き出しに入る`
  検証: `scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_export_ && test "$(cargo test -p ashiato-server st38_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1 && scripts/quiet-run ct -- cargo test -p ashiato-server export_'` rc=0

## Task 8: 画面の承認の欄・種類の選び直し・承認待ちの帯・発行の合言葉（D9・D10・D14）

- [ ] 8.1 `web/src/satellites.ts`（型と口）・新しい `web/src/kinds.ts`・`web/src/SatellitesPanel.tsx`（衛星の欄の「承認」・承認待ちの頭寄せと件数・押すと開く中身・合言葉の確認・取り消し・見送る・宣言の未着の文・PERM-12 の文 2 か所・発行の欄の合言葉）・
  マイアクティビティの製品の種類を選び直す欄（設定画面の「衛星と資格情報」の後）・`web/src/App.tsx` の承認待ちの帯（画面を移るたびに `GET /satellites` を読み直す）。文言は spec のとおり
  単体（`web/src/__tests__`。vitest + jsdom。指定と勘定まで）: 状態ごとの並べ方（承認待ちが頭・件数）と、帯の件数の計算
  e2e（`web/e2e/st38-approvals.spec.ts`。本物の Chromium。衛星 5 つ・宣言・承認を API で積んでから操作する。数値は実寸・可視・フォーカスの位置で見る）: `衛星の欄に宣言された種類が読む・書くで並び、承認待ちが頭に来る`・`承認の切り替えを押すと合言葉の確認が開き、正しい合言葉で承認される`・`違う合言葉では切り替えが戻る`・
  `承認済みの切り替えを押すと確認なしで取り消される`・`取り消しても戻らないことが承認の欄に出ている`・`種類を押すと中身が開く`・`見送ると承認待ちから外れる`・`宣言がまだ届いていない衛星の欄には、そのことが出る`・`画面で未分類の製品を位置に選び直すと合言葉の確認が開く`・
  `承認の欄は触れる大きさと幅の下限を守る`・`承認待ちがあると、日の画面にも帯が出て、押すと設定の衛星の節へ移る`・`承認待ちが無ければ帯は出ない`・`画面で違う合言葉を入れると資格情報は発行されない`。
  既存の `web/e2e/settings-satellites.spec.ts` の発行の操作に合言葉の入力を足す（印の名前は変えない）
  検証: `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts settings-satellites.spec.ts'` rc=0 /
  `bash -c 'cd web && test "$(npx playwright test st38-approvals --list 2>/dev/null | grep -c "Scenario")" -ge 13'` rc=0 / `bash -c 'cd web && npx tsc --noEmit && npx vitest run && npm run lint'` rc=0

## Task 9: 合言葉を変えた後の資格情報の一覧（D12）

- [ ] 9.1 `web/src/WebPasswordChangePanel.tsx` が、変え終えた後に `GET /satellites` から取り消していない資格情報を発行の新しい順に並べ、選ぶ印と「選んだ資格情報を取り消す」を出す（今の取り消しの口を選んだ数だけ呼ぶ。落ちた行は残して「取り消せなかった資格情報があります」）。無ければ「衛星の資格情報はありません」
  e2e（`web/e2e/st38-approvals.spec.ts` に足す。合言葉を変える試験は ST59 の e2e の作り方（設定のファイルを指したサーバ）に合わせる）: `合言葉を変えると、衛星の資格情報の一覧が新しい順に出る`・`選んだ資格情報だけが取り消される`・`衛星の資格情報が無ければ、無いことが出る`
  検証: `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts st59-change-secrets.spec.ts'` rc=0 /
  `bash -c 'cd web && test "$(npx playwright test st38-approvals --list 2>/dev/null | grep -c "Scenario")" -ge 16'` rc=0

## Task 10: 全体

- [ ] 10.1 `cargo fmt --all -- --check`・`cargo clippy --workspace --all-targets -- -D warnings`・`cargo test --workspace`・契約の検査・e2e の全体・Scenario の突き合わせ
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` rc=0 /
  `bash -c 'tools/check-openapi.sh && tools/check-satellite-contract.sh && tools/check-migrations.sh && tools/check-log-private.sh && tools/check-secrets.sh && python3 scripts/check_scenarios.py . st38-satellite-kind-approvals'` rc=0 /
  `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e'` rc=0

## 人間の確認待ち（確認バッチ）

- [ ] 11.1 本物の書庫を取り込んだ画面で、マイアクティビティの製品ごとの種類を見る（検索・YouTube・Chrome が「検索・視聴の履歴」に、ほかが「未分類」に入っているか。製品名の一覧が実物と合うか。premises P8・D3）
  > 物理: realdata（本物の Google Takeout の書き出しは本人の手元にだけあり、試験の材料で再現できない）
