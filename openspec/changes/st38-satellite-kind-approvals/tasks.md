# ST38 実装タスク — 衛星ごとに、読む種類と書く種類を承認できる

読む順: `deep.md`（Q1〜Q7 と C1〜C11。第 1 回は推奨で先に書き、本人の答えと合意の違和感を写した）→ このファイル → `specs/data-sensitivity/spec.md` → `specs/satellite-platform/spec.md` → `design.md` → `premises.md` → `CLAUDE.md`。

**前提**: requires の ST29（衛星の資格情報）と ST42（衛星向けの契約）は archive 済みで main にある。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: …`）、TypeScript の e2e はコメント、bash は `echo "== Scenario: …"`。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change で ST38 が印を置く Scenario は 89 本**（data-sensitivity の ADDED 64 本・MODIFIED に足した 1 本、satellite-platform の ADDED 13 本・MODIFIED に足した 11 本）。全部このファイルのどこかの Task が名指しする。
  MODIFIED で本文をそのまま写した Scenario（satellite-platform の 8 つの Requirement の 55 本・data-sensitivity の 1 つの Requirement の 14 本）の印は ST28・ST29・ST42・ST44・ST59 が持っている。**消さない・名前を変えない**。
  発行にパスワードが要るようになるので、その試験はパスワードを付けるよう直す（Task 4）。版を `1.1` に上げるので、版の値 `1.0` を固定した試験は `1.1` に直す（Task 5）
- **本人の決定（下流は変えない）**: 第 1 回の 7 問は、本人の答え（`deep-answers-1.txt`）がどれも推奨と同じだった。Q7 の画面は推奨の形のまま、合意の違和感で衛星ごとの小節を畳めるようにした（D22）。Q1 外部 AI に検索・視聴の履歴を最初は承認しない / Q2 居た位置も URL の座標も「位置」として抜く欄に載せる /
  Q3 承認と発行（と種類の選び直し）で画面のパスワードを入れ直す / Q4 衛星が自分の資格情報で宣言を送る / Q5 知らない製品は未分類に入れ、本人が選ぶ / Q6 パスワードを変えた後に資格情報の一覧を出し、まとめて取り消せる / Q7 推奨の画面の形（衛星ごとの小節は見出しで畳める）。
  聞かない既定: C1〜C11（deep.md）。決定: D1・D2・D4・D5・D7・D11・D13〜D17。仮: D3・D6・D8・D9・D10・D12・D18〜D22（反転条件は design）
- **名前は統一する**: 種類の表 `core.data_kind`・欄の表 `core.kind_field`・宣言 `core.satellite_declaration`・承認 `core.satellite_approval`・印 `core.initial_approval_applied`・論理ソースの列 `core.source.kind_id`・トリガ `core.source_kind_fill`。
  口 `GET /kinds`・`PUT /sources/{logical_source}/kind`・`POST /satellites/{id}/approvals`・`DELETE /satellites/{id}/approvals/{kind}/{direction}`・`POST /satellites/{id}/declarations/{kind}/{direction}/dismiss`・`PUT /satellite/v1/declaration`・`GET /satellite/v1/declaration`。
  断りの種別 `wrong_password`・`not_declared`・`unclassified`・`removed`・`not_reassignable`・`unknown_kind`・`invalid_origin`・`invalid_body`・`builtin_satellite`。
  状態 `approved`・`pending`・`dismissed`・`not_approved`（最後は内部の `GET /satellites` の最初の 2 つの AI だけ）。読み出しの記録の口の名前 `satellite-approval`・`satellite-credential-issue`・`source-kind`。
  サーバの部品 `crates/server/src/kinds.rs`（種類の登録簿と口）・`crates/server/src/approvals.rs`（宣言・承認・見送る・状態）。試験の名前の接頭辞は `st38_`（`crates/server/src/st38_*_tests.rs`）。画面の e2e は `web/e2e/st38-approvals.spec.ts`
- **e2e の本数は `// Scenario:` の印で数える**（`grep -c "// Scenario:" web/e2e/st38-approvals.spec.ts`）。試験 1 本に印 1 つ
- **種類の名前（17 個）は spec のとおりに書き、変えない**（衛星向けの契約の版 1 に固まる。D1）
- **移行は当て直しで本人の状態を上書きしない**: 種類は空の行だけ埋める・最初の承認は印を見る・選び直した種類と取り消した承認を戻さない（D2・D5）
- **今の承認は行の状態で決める**（時刻を比べない。D4）。宣言と承認の行は消さない
- **この Story は記録を読む口も書く口も開けない**。衛星の資格情報で 2xx を返すのは `/satellite/v1/me` と宣言の 2 つの口だけ（MODIFIED「衛星の資格情報では、まだどの口も通らない」）。承認に従って記録を返す・欄を抜くのは ST45
- **入れたパスワード・資格情報の値を、読み出しの記録・ログ・応答の見出しに出さない**（試験の値も偽の値だけ）
- **壊してはいけないもの**（Story）: ST29 の衛星の登録と資格情報（発行にパスワードが要ること以外の振る舞い）・既存の論理ソースの登録簿（名前と既存の列）。既存の試験は、発行にパスワードを付ける直しのほかは変わらず通る
- **新しい Rust の crate・npm の依存を足さない**。移行は `migrations/<YYYYMMDDHHMM>_satellite_kinds.sql` と `.down.sql` の 1 対で、`migrations/ORDER` の末尾に 1 行
- **長いコマンドは `scripts/quiet-run`**（cargo test・e2e）。書き換え禁止の検査は Story ごとの新しいファイル `tools/check-immutable.d/<YYYYMMDDHHMM>_st38-satellite-approvals.sh` に置き、共有の台本の本体に書き足さない

## Task 1: 種類の表・論理ソースの種類・欄の表・最初の承認の移行と、種類を読む口（D1・D2・D4・D5・D6・D14 の `GET /kinds`・D17・D20）

- [x] 1.1 移行 `migrations/<YYYYMMDDHHMM>_satellite_kinds.sql`（と `.down.sql`、`migrations/ORDER` の末尾に 1 行）: `core.data_kind`（17 行・固定の番号・名前を変える更新を拒むトリガ）・`core.source.kind_id` と `core.source_kind_fill`（空なら未分類。`field_only` の種類は拒む）・27 本の割当て（空の行だけ）・
  実行時に足されていたマイアクティビティの行の割当て（`display_name` の製品名を spec の製品名の一覧で。空の行だけ）・**残った空の行を `unclassified` で埋めてから** `kind_id` を `NOT NULL` に・`core.kind_field`（spec の表の 32 行。`source_pattern` で引く。`(source_pattern, part, path)` に一意の索引）・
  `core.satellite_declaration`・`core.satellite_approval`（生きた行の一意の索引・`DELETE` を拒むトリガ・空の欄を埋める `UPDATE` だけを許すトリガ）・`core.initial_approval_applied` と最初の承認 23 行（印が無いときだけ）。`crates/server/src/grants.sql` に D17 の権限を足す。
  `crates/server/src/kinds.rs` に種類の読み出しと `GET /kinds`（画面のログインだけ。欄の名前は spec のとおり。`docs/openapi.json` に載せる）を置く。
  移行の前の DB を作る試験は、ORDER でこの移行の 1 つ前までを当ててから行を足し、この移行を当てる（`testdb.rs` に、版を指して当てる助けが無ければ足す）
  試験（`crates/server/src/st38_registry_tests.rs`。名前は `st38_registry_` で始める。承認と衛星の一覧を使う Scenario は Task 6・7 に置く）: `移行の後、17 の種類が名前と表示名で並ぶ`・`本体の種類の名前は変えられない`・`移行の後、すべての論理ソースが表のとおりの種類を持つ`・`種類を指さずに足した論理ソースは未分類に入る`・
  `種類を空にした論理ソースの行は作れない`・`移行の前からある製品の行は、製品名で種類が入る`・`移行の前からある表に無い論理ソースは未分類に入り、サーバは起動する`・`写真の撮影位置は写真の位置の種類に属する`・`検索・視聴の履歴の居た位置と URL の座標は位置の種類に属する`・
  `移行を 2 回当てても欄の表の行の数は同じ`・`移行を当て直しても最初の承認は増えない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_registry_ && test "$(cargo test -p ashiato-server st38_registry_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` rc=0 /
  `tools/check-migrations.sh` rc=0 / `tools/check-openapi.sh` rc=0

## Task 2: マイアクティビティの製品名で種類を入れる（D3）

- [x] 2.1 `crates/server/src/archive/worker.rs` の `ensure_myactivity_source` が製品名から種類を決めて入れる（spec の製品名の一覧。既にある行は変えない）。一覧を `classify.rs` の試験の材料（製品「検索」）と突き合わせ、premises.md の P8 の行の結果を書き直す（確かさ 4 に上げる）
  試験（`crates/server/src/st38_myactivity_tests.rs`。名前は `st38_myactivity_` で始める。書庫の取り込みの試験の材料の作り方（`archive_flow_tests.rs`）に合わせる）: `書庫の検索・YouTube・Chrome の製品は検索・視聴の履歴に入る`・`書庫で初めて見た製品は未分類に入る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_myactivity_ && test "$(cargo test -p ashiato-server st38_myactivity_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server archive_'` rc=0（書庫の取り込みの既存の試験が通る）

## Task 3: 種類を選び直す口（D13・D14・D19・D20）

- [x] 3.1 `PUT /sources/{logical_source}/kind` を `kinds.rs` に置く。`c03-myactivity-` で始まる論理ソースだけ。`unclassified` へはパスワードなし、ほかへは `web_session.rs` の今のパスワードの照合（失敗の数えは画面のパスワードを照らすすべての口で 1 つ・回数の制限）。断る順は spec のとおり。
  読み出しの記録に口の名前 `source-kind` で 1 行（行の結果は spec のとおり。パスワードを残さない）。`docs/openapi.json` に載せる
  試験（`crates/server/src/st38_reassign_tests.rs`。名前は `st38_reassign_` で始める）: `パスワードを入れ直すと、未分類の製品を位置に選び直せる`・`パスワードが違えば種類は変わらない`・`未分類へ戻すのにパスワードは要らない`・`マイアクティビティでない論理ソースは選び直せない`・`知らない種類と写真の位置には選び直せない`・
  `移行を当て直しても、選び直した種類は戻らない`・`書庫を取り込み直しても、選び直した種類は戻らない`・`選び直しの求めは読み出しの記録に残り、パスワードは残らない`・`別の種類に選び直した製品の居た位置も、位置の種類に属する`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_reassign_ && test "$(cargo test -p ashiato-server st38_reassign_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` rc=0 / `tools/check-openapi.sh` rc=0

## Task 4: 資格情報の発行にパスワードを求める（D13。ST29 の口を変える）

- [ ] 4.1 `satellite_admin.rs` の `credentials_post` に今のパスワードの照合を足す（本文 `{"label"?, "password"}`。断る順は spec のとおりで、JSON でなければ 415。読み出しの記録の口の名前は `satellite-credential-issue`。値とパスワードを残さない）。`docs/openapi.json` の本文の型を直す。
  資格情報を発行している既存の試験（`grep -rln "credentials" crates/server/src/*_tests.rs` で出るもの。ST29・ST42・ST44 の試験）と試験の助け（`testdb.rs` など）を、正しいパスワードを付けて発行するよう直す（印の名前と確かめる中身は変えない）。
  縦串の台本 `tools/smoke.d/202610241500_st29-satellite-credentials.sh` と録画の台本 `tools/recording/st29/st29-satellites.rec.ts` の発行にもパスワードを付ける（どちらも Story ごとのファイルなので、その中を直す）
  試験（`crates/server/src/st38_issue_tests.rs`。名前は `st38_issue_` で始める）: `パスワードが違えば資格情報は発行されない`・`失敗が回数の制限を超えると、正しいパスワードでも発行されない`・`発行の求めは読み出しの記録に残り、パスワードと値は残らない`・`発行の口は JSON でない本文を断る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_issue_ && test "$(cargo test -p ashiato-server st38_issue_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server satellite_'` rc=0（ST29 の試験がパスワードつきで通る）/ `tools/check-openapi.sh` rc=0 /
  `scripts/quiet-run smoke -- tools/smoke.sh` rc=0（縦串の発行がパスワードつきで通る）

## Task 5: 宣言の口と、衛星向けの契約の 1.1（D7・D8・D15）

- [ ] 5.1 `crates/server/src/approvals.rs` に宣言の置き換え（衛星の行を `FOR UPDATE`・差だけを行に・外した種類の承認を `'undeclared'` で取り消す・分類の変更は外して宣言し直す・同じなら何もしない）と状態の決め方（D4）を置く。
  `satellite_api.rs` に `PUT /satellite/v1/declaration` と `GET /satellite/v1/declaration` を足す（`lib.rs` の router に字面の `.route(` で。最初の 2 つの AI は 409）。`SatelliteApiDoc` に 2 つの口と型を載せ、`docs/satellite-api/versions.json` の版 1 を `1.1` にし、`docs/satellite-api/v1/*` を bin で書き出し直してコミットする。
  `satellite-platform` の MODIFIED「衛星の資格情報では、まだどの口も通らない」の印を持つ試験（`satellite_routes_tests.rs`・`st42_tests.rs`）が、宣言の口を衛星向けの契約の口として数えて通るように直す（印の名前は変えない）。
  版の値 `1.0` を固定した ST42 の試験（`crates/server/src/st42_tests.rs` の `info.version`・`/satellite/v1/me` の `api_versions`・今の版の一覧を返す助け。`grep -n '"1.0"' crates/server/src/st42_tests.rs` で出る行のうち、今の版の一覧を指すもの）を `1.1` に直す（MODIFIED で `1.1` に直した 5 つの Requirement の Scenario。印の名前は変えない。自前の材料の `1.0` は直さない）
  試験（`crates/server/src/st38_declare_tests.rs`。名前は `st38_declare_` で始める）: `宣言を送ると、宣言した種類が承認待ちで返る`・`状態を読む口は今の宣言と承認を返す`・`知らない種類・未分類・形の合わない本文は断られ、宣言は変わらない`・`同じ宣言を何度送っても、宣言と承認の行は増えない`・
  `書く種類の分類だけを変えると、書く承認は承認待ちに戻る`・`最初の AI の資格情報では宣言できない`・`資格情報の無い求めと、衛星でない資格情報は宣言の口を通らない`・`衛星向けの契約は宣言の口を載せ、版は 1.1`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_declare_ && test "$(cargo test -p ashiato-server st38_declare_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server satellite_routes && scripts/quiet-run ct -- cargo test -p ashiato-server st42_'` rc=0 /
  `scripts/quiet-run contract -- tools/check-satellite-contract.sh` rc=0 / `tools/check-satellite-contract.sh --self-test` rc=0

## Task 6: 承認・取り消し・見送るの口と、衛星の一覧の状態（D4・D5・D8・D13・D14・D18）

- [ ] 6.1 `approvals.rs` に承認の口（パスワードの照合は Task 3 と同じ。断る順は spec のとおり）・取り消しの口（パスワードなし。`'person'` で取り消し、宣言に `dismissed_at`）・見送るの口を置く。読み出しの記録の口の名前は `satellite-approval`（行の結果は spec のとおり）。
  `GET /satellites` に衛星ごとの `kinds`・`declared` と `pending_total` を足す（最初の 2 つの AI は `unclassified` を除く 16 種類の読むを並べ、承認していない種類は `not_approved`。D8）。どの口も `docs/openapi.json` に載せる
  試験（`crates/server/src/st38_approve_tests.rs`。名前は `st38_approve_` で始める）: `移行の後、2 つの AI の承認は最初の表のとおり`・`取り消した最初の承認は、移行を当て直しても戻らない`・`移行の後、衛星の承認待ちの件数は 0`・`外部 AI の承認を取り消すと、承認していない状態になり、承認待ちは増えない`・
  `外部 AI に検索・視聴の履歴を後から承認できる`・`パスワードを入れ直すと、宣言された種類を承認できる`・`パスワードが違えば承認されない`・`失敗が回数の制限を超えると、正しいパスワードでも承認できない`・`宣言していない種類と未分類は承認できない`・`書く種類もパスワードを入れ直して承認する`・
  `取り消しにパスワードは要らない`・`API の合言葉と衛星の資格情報では承認できない`・`ログインの印の無い求めと、JSON でない本文は承認の口を通らない`・`外した衛星には承認できない`・`見送った種類と取り消した種類も、後から承認できる`・
  `発行の口で回数の制限まで失敗すると、承認の口と選び直しの口も断る`・`承認の求めは読み出しの記録に残り、パスワードは残らない`・`取り消しと見送るの求めも読み出しの記録に残る`・`承認・発行・選び直しの求めの行の結果は、返した状態のとおりに残る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_approve_ && test "$(cargo test -p ashiato-server st38_approve_ -- --list 2>/dev/null | grep -c ": test$")" -ge 19'` rc=0 / `tools/check-openapi.sh` rc=0

## Task 7: 宣言の増減と承認待ち・衛星を外すと取り消す・行の持ち方（D4・D18・D21）

- [ ] 7.1 宣言の置き換え（Task 5）と承認の状態（Task 6）を合わせて、宣言の増減・見送り・取り消しの後の承認待ちが spec のとおりになるようにする（見送りの印は、その種類が外されてもう一度宣言されたときだけ外れる。D21）。
  `satellite_admin.rs` の衛星を外す処理が、同じまとまりで生きた承認を `'removed'` で取り消し、生きた宣言を `'removed'` で外す
  試験（`crates/server/src/st38_pending_tests.rs`。名前は `st38_pending_` で始める。時刻はアプリの時計を差し替えて進める・戻す）: `宣言を増やすと、増えた種類だけが承認待ちになる`・`宣言から外した種類の承認は取り消され、もう一度宣言すると承認待ちから`・`見送った種類は承認待ちから外れる`・
  `取り消した種類は承認待ちに戻らない`・`見送った種類は、宣言から外されてもう一度宣言されると承認待ちに戻る`・`衛星を外すと承認が取り消され、登録し直すと何も承認していない`・`時計が戻った後の取り消しも効く`・
  `種類の表示名を変えても、宣言と承認は同じ種類を指したまま`・`取り消しと見送るは行に時刻と理由を付けるだけで、行は利用者識別子を持つ`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_pending_ && test "$(cargo test -p ashiato-server st38_pending_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9 && scripts/quiet-run ct -- cargo test -p ashiato-server satellite_'` rc=0

## Task 8: 行を消せないことと、書き出し（D4・D11・D17）

- [ ] 8.1 `tools/check-immutable.d/<YYYYMMDDHHMM>_st38-satellite-approvals.sh` を足す（ST29 のファイルと同じ形。アプリの接続で宣言と承認の行の `DELETE`・`TRUNCATE`、生きていない行の取り消しの印を消す `UPDATE`、`core.source.kind_id` を空にする `UPDATE` が拒まれることを見る）。
  `export.rs` の分類に 4 つの表を `Include`（列の一覧を足す）、`initial_approval_applied` を `Exclude` で足し、`SOURCE_COLUMNS` に種類を足す
  試験: bash の台本の中に `宣言と承認の行は消せない`（`echo "== Scenario: 宣言と承認の行は消せない"`）。Rust（`crates/server/src/st38_export_tests.rs`。名前は `st38_export_` で始める）: `種類と承認は全記録の書き出しに入る`
  検証: `scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st38_export_ && test "$(cargo test -p ashiato-server st38_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1 && scripts/quiet-run ct -- cargo test -p ashiato-server export_'` rc=0

## Task 9: 画面の承認の欄・衛星の小節を畳む・種類の選び直し・承認待ちの帯・発行のパスワード（D9・D10・D14・D22）

- [ ] 9.1 `web/src/satellites.ts`（型と口）・新しい `web/src/kinds.ts`・`web/src/SatellitesPanel.tsx`（衛星の欄の「承認」・承認待ちの頭寄せと件数・押すと開く中身と別の種類に属する欄の文・パスワードの確認・取り消し・見送る・宣言の未着の文・PERM-12 の文 2 か所・発行の欄のパスワード・節の頭の文・小節の見出しで畳む・開く（D22。最初は開いていて覚えない・畳んでも中身を捨てない・畳んだ見出しにも「承認待ち N」））・
  マイアクティビティの製品の種類を選び直す欄（設定画面の「衛星と資格情報」の後）・`web/src/App.tsx` の承認待ちの帯（画面を開いたとき・頁を移るたび・承認と見送ると取り消しの後に `GET /satellites` を読み直す）。文言は spec のとおり
  単体（`web/src/__tests__`。vitest + jsdom。指定と勘定まで）: 状態ごとの並べ方（承認待ちが頭・件数）と、帯の件数の計算
  e2e（`web/e2e/st38-approvals.spec.ts`。本物の Chromium。衛星 5 つ・宣言・承認を API で積んでから操作する。数値は実寸・可視・フォーカスの位置で見る）: `衛星の欄に宣言された種類が読む・書くで並び、承認待ちが頭に来る`・`承認の切り替えを押すとパスワードの確認が開き、正しいパスワードで承認される`・`違うパスワードでは切り替えが戻る`・
  `承認済みの切り替えを押すと確認なしで取り消される`・`取り消しても戻らないことが承認の欄に出ている`・`種類を押すと中身が開く`・`見送ると承認待ちから外れる`・`宣言がまだ届いていない衛星の欄には、そのことが出る`・`画面で未分類の製品を位置に選び直すとパスワードの確認が開く`・
  `承認の欄は触れる大きさと幅の下限を守る`・`承認待ちがあると、日の画面にも帯が出て、押すと設定の衛星の節へ移る`・`承認待ちが無ければ帯は出ない`・`設定画面で承認すると、帯の件数がその場で減る`・`画面で違うパスワードを入れると資格情報は発行されない`・`節の頭に、承認してもまだ渡らないことが出る`・
  `衛星の小節は見出しを押すと畳め、もう一度押すと開く`・`畳んだ小節の見出しにも承認待ちの件数が出る`・`発行した値を開いたまま畳んでも、もう一度開くと値は残っている`・`承認の確認を開いたまま Space で畳んでも、もう一度開くと確認は残っている`・`畳んだ小節は、設定画面を読み込み直しても、ほかの頁から戻っても開いている`。
  既存の `web/e2e/settings-satellites.spec.ts` の発行の操作にパスワードの入力を足す（印の名前は変えない）
  検証: `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts settings-satellites.spec.ts'` rc=0 /
  `bash -c 'test "$(grep -c "// Scenario:" web/e2e/st38-approvals.spec.ts)" -ge 20'` rc=0 / `bash -c 'cd web && npx tsc --noEmit && npx vitest run && npm run lint'` rc=0

## Task 10: パスワードを変えた後の資格情報の一覧（D12）

- [ ] 10.1 `web/src/WebPasswordChangePanel.tsx` が、変え終えた後に `GET /satellites` から取り消していない資格情報を発行の新しい順に並べ、選ぶ印と「選んだ資格情報を取り消す」を出す（今の取り消しの口を選んだ数だけ呼ぶ。落ちた行は残して「取り消せなかった資格情報があります」）。無ければ「衛星の資格情報はありません」。別の画面へ移ったら一覧を捨てる
  e2e（`web/e2e/st38-approvals.spec.ts` に足す。パスワードを変える試験は ST59 の e2e の作り方（設定のファイルを指したサーバ）に合わせる。取り消しの失敗は、その 1 本の求めだけを playwright の経路の差し替えで落とす）: `パスワードを変えると、衛星の資格情報の一覧が新しい順に出る`・`選んだ資格情報だけが取り消される`・`衛星の資格情報が無ければ、無いことが出る`・
  `取り消せなかった資格情報は一覧に残る`・`別の画面へ移ると一覧は出ない`
  検証: `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts st59-change-secrets.spec.ts'` rc=0 /
  `bash -c 'test "$(grep -c "// Scenario:" web/e2e/st38-approvals.spec.ts)" -ge 25'` rc=0

## Task 11: 全体

- [ ] 11.1 `cargo fmt --all -- --check`・`cargo clippy --workspace --all-targets -- -D warnings`・`cargo test --workspace`・契約の検査・縦串・e2e の全体・Scenario の突き合わせ
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` rc=0 /
  `bash -c 'tools/check-openapi.sh && tools/check-satellite-contract.sh && tools/check-migrations.sh && tools/check-log-private.sh && tools/check-secrets.sh && python3 scripts/check_scenarios.py . st38-satellite-kind-approvals'` rc=0 /
  `scripts/quiet-run smoke -- tools/smoke.sh` rc=0 /
  `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e'` rc=0

## 人間の確認待ち（確認バッチ）

- [ ] 12.1 本物の書庫を取り込んだ画面で、マイアクティビティの製品ごとの種類を見る（検索・YouTube・Chrome が「検索・視聴の履歴」に、ほかが「未分類」に入っているか。製品名の一覧が実物と合うか。premises P8・D3）
  > 物理: realdata（本物の Google Takeout の書き出しは本人の手元にだけあり、試験の材料で再現できない）
