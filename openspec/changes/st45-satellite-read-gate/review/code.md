<!-- 処置の判定: re-review -->
# ST45 code-verify（`st45-satellite-read-gate`。HEAD `9e3f737`）

## 申告と実測

申告: tasks.md の `[x]` は 12/12（13.1 は確認バッチ待ちの `[ ]`。`> 物理: realdata`）。証跡（evidence.jsonl）は 1.1〜11.1 の全コマンドと 12.1 の 1 本目に PASS がある。

| 項目 | 検証コマンド（要約） | 申告（証跡） | 実測（この席で 2026-12-05 に走らせた） |
|---|---|---|---|
| 1.1 | `cargo test st45_ledger_`（下限 2） | PASS | rc=0・3 本（`st45_` 一括の 80 本の中）。**ただし台帳に触る試験と一緒に走らせると 6 回中 5 回 deadlock（R4）** |
| 1.1 | `tools/check-immutable.sh` / `tools/check-migrations.sh` | PASS | rc=0 / rc=0 |
| 2.1 | `cargo test st45_strip_`（下限 7） | PASS | rc=0・10 本 |
| 3.1 | `st45_read_`（下限 21）/ `satellite_`（下限 40） | PASS | rc=0・22 本 / rc=0・57 本 |
| 4.1 | `st45_withhold_`（7）+ `st24_`（104） | PASS | rc=0・7 本 / rc=0・104 本 |
| 5.1 | `st45_fields_`（17） | PASS | rc=0・17 本 |
| 6.1 | `st45_erased_`（10）+ `export_`（136） | PASS | rc=0・10 本 / rc=0・203 本 |
| 7.1 | `st45_audit_`（10）+ `access_`（10） | PASS | rc=0・10 本 / rc=0・24 本 |
| 8.1 | `st45_export_`（1）+ `export_` | PASS | rc=0・1 本 / 上と同じ |
| 9.1 | 契約の検査・`st42_`（36）・`st38_declare_`（10）・`contract 1` の jq・`! git grep "版は 1.1"` | PASS | rc=0・36 本・10 本・（証跡を採用）・rc=0 |
| 10.1 | e2e 2 本・`tsc/vitest/lint`・`! git grep` 前の文 | PASS | e2e は下の全体（337 passed）に含む・（証跡を採用）・rc=0。録画の台本 `tools/recording/st38/st38-approvals.rec.ts:79` も新しい文 |
| 11.1 | `st45-ledger-volume.sh --self-test`・移行の検査・design の 2 行 | PASS | rc=0・rc=0・rc=0（行は design.md:198・211） |
| 12.1 | `cargo fmt --check && clippy -D warnings && cargo test --workspace` | PASS（`ac0f1fc`） | fmt rc=0・clippy rc=0・**workspace rc=101**（`st45_ledger_migration_applies_twice` が deadlock。2589 passed / 1 failed。R4） |
| 12.1 | `check-openapi && check-satellite-contract && check-migrations && check-log-private && check-secrets && check_scenarios` | **証跡なし** | rc=0（`scenarios: OK`） |
| 12.1 | `tools/smoke.sh` | **証跡なし** | rc=0（`縦串 OK`。ST45 の節は無い） |
| 12.1 | `cd web && npm run test:e2e`（全体） | **証跡なし** | rc=0（337 passed・10.1 分） |

実測: **不一致 1 件**（12.1 の `cargo test --workspace` が実測で赤。R4）。ほかは申告と一致。12.1 の絞っていない 3 本は証跡が無いまま `[x]` だったが、この席で走らせて rc=0。

## R1. 解析した値のオブジェクトのキーにある座標は、位置を承認していない衛星にも、消した滞在の時間でも、そのまま渡る（書き出しは同じ記録を除く）
- 成果物: `crates/server/src/satellite_read/strip.rs`（`candidates`・`collect` は値の文字列と数値の配列だけを集め、キーを見ない。:92-129）/ `specs/data-sensitivity/spec.md`（「座標を見つけた値の欄（文字列と、数値だけの配列）」。:97-100）
- 根拠: 複製に試しを 2 本足して走らせた（作業ツリーは触っていない）。
  (1) 衛星が `browser-history` だけを承認（`location` なし）、payload `{"title":"t","visits":{"35.6812,139.7671":3}}` → 返った `payload={"title":"t","visits":{"35.6812,139.7671":3}}`（`assert !contains("35.6812")` が落ちた）。
  (2) 本人が 10:00〜11:00 の滞在を消し、10:20 の `c02-browser-history`（原文も同じ JSON）を、`browser-history`・`location` を承認した衛星が読む → 200 で payload はキーの座標つきのまま。同じ記録に書き出しの判定を当てると `has_coordinates_sql=true`・`excluded_sql_scoped(coordinates_only=true)` が除く（`PROBE export has_coordinates=true export_excludes=true`）。
  本人の答え Q1 の得は「どの記録からも渡らない・書き出しと同じ範囲」、Q4 は「入り口に依らず渡らない」。spec の文は値だけに絞っており、実装は spec どおり。ずれは spec の文と本人の答えの間にある。渡した座標は取り消せない（`loss: exported`）
- kind: irreversible
- loss: exported
- 提案: `candidates` にオブジェクトのキーも入れ（持ち主はそのキー自身の場所）、spec の「座標を見つけた値の欄」を「値かキー」に広げる。2 つの規則（位置の承認なし・消した滞在の時間）のそれぞれに、キーに座標を持つ材料の試験を足す
- 処置: escalated —— 衛星に渡した座標は取り消せない（loss: exported）。仮の D27 は別の席（provisional-review.md）が否としたので台帳から外し、deep.md Q6（R1）で本人に返した。本人の答え（`deep-answers-5.txt`: 衛星に渡さず、台帳には親の欄の場所だけ書く）を design D27 に写し、実装済み（`strip::candidates` がキーを当てる・台帳の removed にキーの座標を書かない（commit `6e879941c`））。試験は `st45_fields_hidden_coordinate_shapes_do_not_reach_a_satellite_without_location`・`st45_erased_hidden_coordinate_shapes_do_not_reach_satellites`
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）

## R2. 台帳に書けずに書き直す `internal` のリクエストの行は、読めていた種類と期間を落とす
- 成果物: `crates/server/src/satellite_read.rs:222-238`（`record_internal` が `RequestRow::default()` で書く）/ `crates/server/src/st45_audit_tests.rs:407-435`（結果と件数だけを見る）
- 根拠: 複製に試しを足し、記録の行の表に書けない状態（試験と同じ `make_record_table_unwritable`）で `kind=location` の 1 日分を読んだ → 500。台帳の行は `("internal", kind_id=None, period_from=None)`。
  spec の Requirement（data-sensitivity「衛星が読んだ記録を…台帳に残す」）は、リクエストの行が「リクエストした種類（本体の種類の名前に当たったときだけ）・期間（読めたときだけ）」を持つと書いている。この経路ではどちらも当たって読めていたのに、行に残らない。design D8（仮）は `internal` の行の種類と期間について何も書いていない。書き直す行の目的は「何かをリクエストして渡らなかったことを残す」（spec の注記）だが、何をリクエストしたかが落ちる。後から作り直せない
- kind: technical
- 提案: `read_page` が落ちたときも、読めた `RequestRow` をハンドラへ返し（たとえば `Err` に添える）、`record_internal` がそれで書く。internal の行の Scenario の試験に、種類と期間の列を足す
- 処置: fixed 7.1 —— 再現した（直す前は `internal` の行の `kind_id`・`period_from` が空）。`RequestRow` を呼び出し側（`satellite_api::records_get`）が持ち、`read_page` が読めたものを埋め、落ちたときは `record_internal(…, &row)` がその種類・期間・カーソルの位置で書く。`st45_audit_unwritable_ledger_leaves_one_internal_row` に種類と期間の列の確かめを足した。design D8（仮）に 1 文足した
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）
- 判定: ADDRESSED（re-review 2 @d0f4559ab7b3c3857ce6eab8cbfb69badc66f6c9）
- 判定: ADDRESSED（re-review 3 @dfcb2b3bd70c7c8a9777c96e88b76a71fb43cfa3）

## R3. 台帳の量の反転条件は当たっていて、design が用意した持ち替え（ハッシュを bytea に・識別子を配列に）では閾値の下に戻らない
- 成果物: `openspec/changes/st45-satellite-read-gate/design.md:192`（D18（仮）の反転条件）・`:198`（年の量 約 25 GB。1 割の約 1.2 GB を超えると本人が書いた）/ `tools/st45-ledger-volume.sh` / tasks.md 13.1
- 根拠: この席の DB で行の大きさを測った（`pg_column_size`。道具と同じ式）。今の形は 1 行 271 B（行の頭・索引の 40 B を含む）。持ち替えの形（`event_id` と bytea のハッシュ 2 つだけ。`request_seq`・`ord`・`removed`・索引を除いた下限）は 134 B。
  design の想定の 約 9,900 万行/年に掛けると、今の形は 25.0 GiB、持ち替えは 12.4 GiB、識別子を配列にした場合（16+32+32 B）は 7.4 GiB、ハッシュ 2 つだけ（64 B）でも 5.9 GiB。どれも閾値 1.2 GiB の 5〜10 倍になる。
  テスト用の DB の件数は上限寄り（design の注記）だが、13.1 で本人の DB が超えたとき、D18（仮）の反転先では閾値の下に戻らない。持つもの（返した記録 1 件 1 行。C11・PERM-13）を変えないと閾値の下に入らない
- kind: premise
- 提案: 13.1 の前に、超えたときの次の手を決めておく。候補は、記録の行を種類と期間とページのハッシュに畳む（1 件ごとの表現のハッシュをやめる）か、NFR-9 の 1 割という閾値そのものを見直すか。どちらも spec（「返した記録 1 件ごとに 1 行」）か要件の側の判断になる
- 処置: escalated —— `deep.md` 第 2 回 Q5（premise・loss: uncaptured）。問いは `deep-questions-r2.json` / `docs/briefs/ST45-deep-r2.html`。settle の席で道具を直した後も記録の行は 271 B（R6 の self-test が表に入れて測った値）で、R3 の数字は変わらない。PERM-13（どの記録（識別子）を読んだか）を保つ限り、持ち替えでは 1 割に戻らないので、spec か要件の側の判断になる。**答え（2026-12-06、`deep-answers-3.txt`）**: 1 件 1 行の形を保ち、量が 1 割を超えたら拠点外の保管の試算（ST30 / ST31）に入れて決め直す。答えは commit `e2711040b` で写した —— design D18（仮）の反転条件を「量では替えない。列の型の持ち替えは 1/2〜1/4 で閾値に効かない（この R の実測）」に、D19（仮）の「超えたままなら」を D18（仮）の持ち方を替えない形に直し、tasks 13.1・defaults を合わせ、`docs/handoff/ST31.md` に台帳の量（271 B・上限寄りで年 約 25 GB・本人の量は 13.1 で測る）を申し送った。コードと spec（1 件 1 行。PERM-13）は変わらない。premise は fixed にできないので処置は escalated のまま

## R4. `st45_ledger_migration_applies_twice` は、共有の回の DB で移行を当て直すので、台帳に書く試験と deadlock する（workspace 全体を赤にした）
- 成果物: `crates/server/src/st45_ledger_tests.rs:112-129`（`testdb::pool()`＝回の共有 DB に `DROP TRIGGER`/`CREATE TRIGGER` を含む移行を 2 回当てる）/ 同じ回の DB で台帳に書く `st45_export_tests.rs`・`st45_ledger_rows_cannot_be_rewritten`・`app_role_tests.rs`・`export_file_tests.rs`
- 根拠: `scripts/quiet-run all -- cargo test --workspace` → rc=101（`st45_ledger_migration_applies_twice` … `deadlock detected`。2589 passed / 1 failed）。
  切り分け: 作業ツリーのまま、私の試しを止めて `cargo test -p ashiato-server -- st45_ledger_ st45_export_ app_role_` を 6 回 → 5 回 FAILED（deadlock）、1 回 ok。巻き添えで `st45_export_includes_both_ledger_files_with_all_columns` と `st45_ledger_rows_cannot_be_rewritten` も落ちる。PostgreSQL の詳細は `waits for AccessExclusiveLock … blocked by` と `RowShareLock`/`AccessShareLock` の循環（トリガの付け直しと、外部キーつきの INSERT が逆の順で 2 つの表を取る）。
  証跡の PASS（`ac0f1fc`）は当たらなかった回。CI と次の Story の `cargo test --workspace` が確率で赤になる
- kind: daily
- 提案: 当て直しの試験は、試験ごとの使い捨ての DB（`World` と同じ作り方）か、移行だけを当てた別の database で走らせる。共有の回の DB では DDL を流さない
- 処置: fixed D28 仮 —— `st45_ledger_migration_applies_twice` を、回の共有 DB でなく試験だけの database（`testdb::isolated()`。回のテンプレートの写し）で当て直す形にした。共有の DB には DDL を流さない（design D28（仮））
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）

## 手ごとの記録

- **手 1（固定値の再計算）**: st45 の試験に直書きのハッシュや 16 進の期待値は無い（`grep -E '"[0-9a-f]{32,}"'` で 0 件）。代わりに表現のハッシュを Python で計算し直した。複製に試しを足し、写真 2 件（引用符・`é`・U+2028・`2.5e10`・`-0.0` を含む）を読んだ本文のバイト列と台帳の `repr_sha256` を書き出した。`json.JSONDecoder.raw_decode` で `records` の n 件目を切り出し、`hashlib.sha256` で計算 → 2 件とも一致。
- **手 2（ガードを壊す）**: 移行から `satellite_read_record_immutable` のトリガを外した作業ツリーで `tools/check-immutable.sh` → rc=1（`NG owner から台帳が書き換えられた: UPDATE core.satellite_read_record SET ord=9`）。移行は元に戻し、壊す前と後で `git status --porcelain`・`git diff` が同じことを確かめた。
  `read_page` の除外の句を複製で 1 つずつ無効にした（句の中に `AND false` を足し、bind の数は変えない）。どれも該当の試験が落ちた: 印の行（3 本）・同じ内容ハッシュ・重複の訪問・印の時間帯・消した滞在の書庫の位置・本文ごと消した記録・取り消した承認（2 本）。
- **手 3（Scenario と試験）**: `check_scenarios.py . st45-satellite-read-gate` → `scenarios: OK`（rc=0）。印の先は 1 件ずつは読んでいない。手 2・手 4 で壊して落ちた試験と、次を読んだ: 表現のハッシュ（本文のバイト列から切り出す。spec と同じ階層）、台帳の書き出し（information_schema の列と jsonl のキーを突き合わせる）、台帳は出ない（内部の GET 26 本のうち 200 は 20 本、400 が 5 本・403 が 1 本。台帳の表を名指すコードは `satellite_read.rs`・`export.rs`・`export/dump.rs` だけ）、`internal` の行（R2）。
- **手 4（本人の決定が試験で固定されているか）**: 複製で壊して、どれも落ちた。
  - Q3: 期間を終わりの時刻で当てる → `st45_read_stay_crossing_midnight_belongs_to_the_day_it_starts`
  - Q4: 位置の承認なしの文字列の座標を残す → `st45_fields_` 7 本・`st45_strip_` 5 本
  - Q1: 消した滞在を座標のある記録だけで見る → `st45_erased_` 2 本。消した滞在で文字列の座標を残す → 4 本
  - Q2: 記録の台帳を書き出しの `Exclude` にする → `st45_export_includes_both_ledger_files_with_all_columns`
  - C13 の 1,000 件: 999 にする → `st45_read_pages_of_exactly_1000_with_a_cursor`
  - D8: 読み出しの記録を commit の後に書く → `st45_read_unwritable_access_log_returns_no_records_and_leaves_an_internal_row`
  - 最初の Q2 の壊し方（`excluded_columns` に `removed` を足す）は、出力の列に効かない（`export.rs:971-977` の分類の漏れの検査でしか読まれない）。なので数えていない。
- **手 5（`[x]` と実体）**: 上の表のとおり。試験名に挙がった `tests/<名前>.rs` 型のターゲットは無い（すべて `-p ashiato-server <接頭辞>` で、`-- --list` の本数は下限以上）。
- **手 6（隙間）**: R1（キーの座標）・R2（internal の行が落とすもの）・R4（試験の deadlock）。ほかに見たが、指摘にしないもの:
  - commit の後に応答が届かない場合、台帳は多く残る側に倒れる（D8 の意図どおり）
  - 時計が戻っても書いた順の番号で順が残る
  - 衛星を外しても行は消えない（`removed_at`）。台帳は衛星の番号で書き出しの `satellites.jsonl` と引ける
  - カーソルは署名しないが、同じ `kind`・`from`・`to` の中しか動かせない
- **手 7**: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st45-satellite-read-gate` → `[]`）。

壊す試しは、作業ツリーの複製（`$TMPDIR/st45-mut`）で行った。作業ツリーを触ったのは手 2 の移行の 1 か所だけで、戻したことを確かめた。この席が作業ツリーに残した変更は、このファイルだけ。

## code-verify の結論
- 結論: 不一致（4 件。R1 irreversible・R2 technical・R3 premise・R4 daily。申告との数値の不一致は 12.1 の workspace の赤 1 件＝R4）
- 確かめた範囲: tasks 1.1〜12.1 の全検証コマンドを走らせ直した（cargo の各接頭辞と本数・workspace・fmt・clippy・書き換え禁止・移行・契約・Scenario の突き合わせ・縦串・e2e の全体 337 本）。表現のハッシュは Python で計算し直した。複製で 16 か所を壊した（本人の決定 Q1〜Q4・1,000 件・D8・除外の句 6 つ・承認・書き出し）。書き換え禁止の検査も、錠を外して落ちることを見た。キーの座標・internal の行・台帳の量・試験の deadlock を実際に走らせた。
- 見ていない範囲: 新しい Scenario 67 本の印の先を 1 件ずつは読んでいない（壊して落ちたものと上に挙げたものだけ）。`tsc/vitest/lint` と `satellite_api -- contract 1` の jq は証跡を採用し、走らせ直していない。本人の DB に当てる台帳の量（13.1・realdata）。実機・外部の AI からの実際の読み出しも見ていない。

---

# 再検証（code_verify をもう一度。HEAD `37752e5`、2026-12-06）

前回（`9e3f737`）からの commit は `review/code.md` だけで、コードは変わっていない（`git diff --stat 9e3f737 HEAD` は code.md の 1 本だけ）。
前回の表と R1〜R4 は申告として扱い、この席で走らせ直した。R1〜R4 の本文は書き換えない（merge gate が書き換えを FAIL にする）。前回の指摘を再現した結果は下の表に、新しい指摘は R5・R6 に書く。

## 申告と実測（この席で 2026-12-06 に走らせた）

申告: tasks.md の `[x]` は 12/12（13.1 は確認バッチ待ちの `[ ]`）。evidence.jsonl は 1.1〜11.1 と 12.1 の 1 本目に PASS がある。

| 項目 | 検証コマンド（要約） | 申告 | 実測 |
|---|---|---|---|
| 1.1 | `st45_ledger_`（下限 2）/ `check-immutable.sh` / `check-migrations.sh` | PASS | 3 本・書かれたとおりに 3 回走らせて 3 回とも rc=0 / rc=0（`quiet-run immutable` 181 秒）/ rc=0 |
| 2.1〜9.1 の cargo | 各接頭辞の `cargo test`（下限つき） | PASS | 本数は下の各行。**コマンドを 1 本ずつは走らせていない**。同じ試験を workspace の走り（rc=0）で通したことで代えた |
| 2.1 | `st45_strip_`（7） | PASS | 10 本・通過 |
| 3.1 | `st45_read_`（21）/ `satellite_`（40） | PASS | 22 本 / 57 本・通過 |
| 4.1 | `st45_withhold_`（7）+ `st24_`（104） | PASS | 7 本 / 104 本・通過 |
| 5.1 | `st45_fields_`（17） | PASS | 17 本・通過 |
| 6.1 | `st45_erased_`（10）+ `export_`（136） | PASS | 10 本 / 203 本・通過 |
| 7.1 | `st45_audit_`（10）+ `access_`（10） | PASS | 10 本 / 24 本・通過 |
| 8.1 | `st45_export_`（1）+ `export_` | PASS | 1 本・通過 |
| 9.1 | 契約の検査・`st42_`（36）・`st38_declare_`（10）・`contract 1` の jq・`! git grep "版は 1.1"` | PASS | rc=0・36 本・10 本・**jq rc=0（前回は走らせていない）**・rc=0 |
| 10.1 | e2e 2 本・`tsc/vitest/lint`・`! git grep` 前の文 | PASS | e2e は下の全体に含む・**tsc rc=0 / vitest 544 passed / lint rc=0（前回は走らせていない）**・rc=0 |
| 11.1 | `st45-ledger-volume.sh --self-test`・移行の検査・design の 2 行 | PASS | rc=0・rc=0・rc=0。**self-test はバイトを固定していない（R6）** |
| 12.1 | `cargo fmt --check && clippy -D warnings && cargo test --workspace` | PASS | fmt rc=0・clippy rc=0・workspace **rc=0**（3384 passed / 0 failed。今回は deadlock が当たらなかった。R4 は下で再現） |
| 12.1 | 絞った `cargo test -p ashiato-server st45_` | — | 書かれたとおりに 3 回走らせて 3 回とも rc=0（各 140〜149 秒） |
| 12.1 | `check-openapi && check-satellite-contract && check-migrations && check-log-private && check-secrets && check_scenarios` | 証跡なし | rc=0 |
| 12.1 | `tools/smoke.sh` | 証跡なし | rc=0（`縦串 OK`。97 秒） |
| 12.1 | `cd web && npm run test:e2e`（全体） | 証跡なし | rc=0（337 passed・8.4 分） |

実測: 走らせた検証コマンドは今回すべて rc=0（2.1〜9.1 の cargo は workspace の走りで代えた）。R4 の deadlock は、当て直しの試験が `app_role_` などの台帳に書く試験と並んだときに起きる。tasks の絞ったコマンド（1.1 の `st45_ledger_`・12.1 の `st45_`）には `app_role_` が入らないので、3 回ずつとも当たらなかった。12.1 の `cargo test --workspace` には入るので、確率で赤になる（前回の席は rc=101、今回は 1 回走らせて rc=0）。

### 前回の指摘の再現

| R | 再現の方法（この席） | 結果 |
|---|---|---|
| R1 | 複製に試しを足した。`browser-history` だけを承認（`location` なし）、payload `{"title":"t","visits":{"35.6812,139.7671":3}}`（`raw` も同じ JSON） | 200・payload はキーの座標つきのまま。同じ記録で書き出しの `has_coordinates_sql`=true。消した 10:00〜11:00 の滞在の 10:20 に置き、`location` も承認した場合も同じく渡り、書き出しの `excluded_sql_scoped(coordinates_only=true)` は除く。**再現した** |
| R2 | 複製で、記録の行の表に `BEFORE INSERT` で例外を投げるトリガを置き、`location` の 1 日分を読んだ | 500。台帳の行は `("internal", kind_id=None, period_from=None, period_to=None)`。**再現した** |
| R3 | この DB で `pg_column_size` を測り直した（道具と同じ式） | 今の形 271 B → 9,900 万行で 25.0 GiB。bytea の下限 134 B → 12.4 GiB、識別子を配列（80 B）→ 7.4 GiB、ハッシュ 2 つだけ（64 B）→ 5.9 GiB。閾値約 1.2 GB に収まるのは 64 B でも約 1,875 万行まで。**再現した** |
| R4 | 前回と同じ絞り込み `cargo test -p ashiato-server -- st45_ledger_ st45_export_ app_role_` を続けて 6 回（ほかの試しは止めた） | **6 回とも rc=101**（`deadlock detected`。落ちたのは 1〜3 本で、`st45_ledger_migration_applies_twice`・`st45_export_includes_both_ledger_files_with_all_columns` など）。対照として `--skip st45_ledger_migration_applies_twice` を付けると 3 回とも 9 passed。**再現した** |

## R5. 混ざった配列と前置きの名前の座標は、design は「書き出しも見落とす」と書くが、書き出しは除き、衛星には渡る（消した滞在の時間でも）
- 成果物: `openspec/changes/st45-satellite-read-gate/design.md:259`（Risks「[座標の見落とし]… 書き出しも原文の形で見るので、名前と値が離れた数値は同じく見落とす」）/ `crates/server/src/satellite_read/strip.rs`（`collect`。:99-129。配列は全部が数値のときだけ文字列にし、数値の値は名前が座標の名前のときだけ見る）/ `crates/server/src/st45_erased_tests.rs:265-319`（`登録簿のどの論理ソースからも、消した滞在の時間の座標は渡らない` の材料は `lat`・`lon`・`note`・`position` の 4 形だけ）
- 根拠: 複製に試しを足して走らせた（`c02-browser-history`、`raw` は payload と同じ JSON。PC の収集アプリも `raw` を `serde_json::to_string(payload)` で作る（`crates/collector-windows/src/contract.rs:357`）ので、同じ条件になる。作業ツリーは触っていない）。各形について (a) `location` を承認していない衛星、(b) 本人が 10:00〜11:00 の滞在を消し 10:20 の記録を `browser-history`・`location` を承認した衛星、の 2 通りで読み、同じ記録に書き出しの判定を当てた:
  - `{"title":"t","pt":["here",35.6812,139.7671]}`（数値と文字列の混ざった配列）→ (a)(b) とも 200 で payload そのまま。`has_coordinates_sql`=true、(b) の `excluded_sql_scoped(coordinates_only=true)` は除く
  - `{"title":"t","pt":[35.6812,139.7671,null]}`（`null` を含む数値の配列）→ 同じ（渡る・書き出しは除く）
  - `{"title":"t","start_lat":35.6812,"start_lng":139.7671}`（前置きの名前）→ 同じ（渡る・書き出しは除く。書き出しの原文の形 `(^|[^a-z])(lat|…)"?\s*[=:]` が `_lat":` に当たる）
  - 対照の `{"title":"35.6812,139.7671"}` → (a)(b) とも `{}`（欄ごと除いた）
  design の Risks は「書き出しも同じく見落とす」を前提に、この見落としを受け入れている。premises P3（確かさ 2、読んだだけ）は「書き出しの見つけ方に無い書き方は、どの案でも見落とす」としているが、上の 3 形は書き出しの見つけ方の内にある（小数の緯度経度の組と、`lat` の名前と値の組）。見落とすのは、同じ形を値ごとにしか当てない読み出しの側だけである。実測では、これら 3 つの形は書き出しが座標ありと読んで除き、読み出しだけが渡す。本人の Q1 の得「書き出しと同じ範囲」（整合の確認 C1「書き出しが緯度経度と読む欄をすべて抜く」）からずれる。Scenario「どの論理ソースからも…渡らない」の試験は 4 つの形しか置いていないので、この形では落ちない。渡した座標は戻らない（`loss: exported`）。R1（キーの座標）と同じ根で、spec が座標を探す場所を「文字列と数値だけの配列の値・座標の名前のキー」に限っていることが原因
- kind: irreversible
- loss: exported
- 提案: 書き出しと同じ範囲にするなら、`NO_COORD_SOURCES` の記録は欄ごとの判定の前に、記録の原文（または解析した値の全文）に `coord_in_raw_sql` を当て、当たったのに欄で拾えなければ値全体を `{}` にする（D24（仮）と同じ倒し方）。design:259 の前提の文を実測に合わせて直し、上の 3 形とキーの形を「どの論理ソースからも」の試験の材料に足す
- 処置: escalated —— 衛星に渡した座標は取り消せない（loss: exported）。仮の D29 は別の席（provisional-review.md）が否としたので台帳から外し、deep.md Q7（R5）で本人に返した。本人の答え（`deep-answers-5.txt`: 網をかけ、当たった記録は中身を全部 {} にする）は今の実装のとおりで、design D29 の土台と反転条件に写した。試験は R1 と同じ 2 本（混ざった配列・`null` を含む数値の配列・前置きの名前と座標の無い対照を材料に持つ）
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）
- 判定: ADDRESSED（re-review 2 @d0f4559ab7b3c3857ce6eab8cbfb69badc66f6c9）

## R6. 台帳の量の道具の self-test は、本人が 13.1 で判断に使う「年のバイト」を固定していない
- 成果物: `tools/st45-ledger-volume.sh:63-68`（1 行の大きさ `record_bytes`）/ `:119-120`（self-test はバイトが 1,000,000,000 を超えるかだけを見る）/ tasks.md 11.1・13.1
- 根拠: 道具の写しで 1 行の大きさの式を変え、写しを作業ツリーの DB（`COMPOSE_PROJECT_NAME=ashiato2-st45`）に当てて `--self-test` を走らせた（作業ツリーの道具は触っていない）。
  `+ 40 AS record_bytes`（主キーの索引の分）を `+ 0` にした → `ok: …` rc=0。`+ 40 + 300`（1 行を 2 倍以上にした）→ `ok: …` rc=0。元のまま → rc=0。
  行数（8,176,000・29,200）と 1 日あたりの件数は固定しているが、バイトは下限だけで、2 倍以上ずれても通る。13.1 は本人がこの数を閾値（1 割＝約 1.2 GB）と比べて D18（仮）を替えるかを決める項目で、判断する値そのものを試験が守っていない
- kind: technical
- 提案: self-test の材料（8,176,000 行・29,200 行）でバイトの期待値を 1 つの値（または ±数 % の幅）で固定する。1 行の大きさは合成した `ROW(...)` でなく、台帳の表に材料の行を実際に入れて `pg_total_relation_size` で測る形にすると、列の型を替えたとき（R3 の持ち替え）に式が追随する
- 処置: fixed 11.1 —— 1 行の大きさの式を、材料を台帳の表の行の型に当てる形（`ROW(…)::core.satellite_read_record`）にした（列の型を替えれば追随し、列を足し引きすると当てられずに落ちる）。self-test は同じ材料の行を使い捨ての DB の台帳の表に実際に入れて測った大きさと、道具の出す 1 行の大きさを突き合わせ、年のバイトを「年の行数 × 1 行の大きさ」で固定し、記録の行が 200〜400 B に収まることも見る。R6 の壊し方（索引の 40 を 0 に・340 に）で落ちることを確かめた
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）

## 手ごとの記録（再検証）

- **手 1（固定値の再計算）**: st45 の試験に直書きのハッシュは無い。複製の試しで、写真 2 件（引用符・`\`・U+2028・`é`・`2.5e10`・`-0.0`・絵文字・`</script>`・`-3e-7` を含む）を `photo`・`photo-location` を承認した衛星が読み、本文と台帳の `repr_sha256` を書き出した。Python の `json.JSONDecoder.raw_decode` で `records` の n 件目を本文から切り出し、`hashlib.sha256` で計算 → **2 件とも一致**（`e610d5ec…`・`f3dcaaa9…`）
- **手 2（ガードを壊す）**:
  - 複製の移行から `satellite_read_record_immutable` のトリガを外し、複製で `tools/check-immutable.sh` を走らせた → **rc=1**（`NG owner から台帳が書き換えられた: UPDATE core.satellite_read_record SET ord=9`・`DELETE …`・`NG 拒まれたのに台帳の記録の行が変わっている`）。ST45 の節（`check-immutable.d/202611201000_st45-satellite-read.sh`）は本体の走りで実際に呼ばれている（`== ST45: 台帳に 1 リクエスト・1 記録を置く` がログにある）
  - 契約の検査: 複製でページ（`docs/satellite-api/v1/README.md`）から `1,000` を消して `--generated` で走らせた → `NG docs/satellite-api/v1/README.md に 1,000 が無い`・rc=1。戻すとこの NG は消える（複製の置き場のせいで、相対リンクの NG は戻した後も出る）
  - 台帳の量の道具の self-test は、1 行の大きさを変えても通る（R6）
- **手 3（Scenario と試験）**: `check_scenarios.py . st45-satellite-read-gate` → `scenarios: OK`・rc=0。この change の spec の Scenario 134 本は、どれも印の先がある（ST45 の新しい試験 7 ファイルに 65 本、`st45_ledger_tests.rs` と書き換え禁止の節が共に持つものが 1 本、ほかは ST42・ST38 の試験・契約の検査・e2e 2 本など）。読んだのは否定形のうち 5 本（`どの論理ソースからも…渡らない`・`台帳は…出ない`・`前の版・文字起こし・原本は…返らない`・`承認を取り消すと…返らない`・`台帳には…残らない`）。どれも主張と同じ階層で観測している（本文の文字列・payload のキー・状態と種別）。ただし `どの論理ソースからも` は材料が 4 形だけで、主張より狭い（R5）
- **手 4（本人の決定が試験で固定されているか）**: 複製で 1 つずつ壊した。どれも落ちた。
  - Q3（始まりの時刻）: 期間を `coalesce(end_time, event_time)` で当てる → `st45_read_stay_crossing_midnight_belongs_to_the_day_it_starts` が落ちた
  - C13 の 1,000 件: `PAGE_SIZE` を 999 → `st45_read_pages_of_exactly_1000_with_a_cursor` が落ちた
  - Q4（位置を承認していない衛星から抜く）: 2 つ目の規則を無効にする → `st45_fields_` 7 本が落ちた
  - 整合の確認 C2（幅で読む）: 幅の終わりを `r.event_time` にする（`export/excluded.rs` の `width_end`）→ `st45_erased_video_starting_before_…`・`st45_erased_window_starting_before_…` の 2 本が落ちた
  - 整合の確認 K1（題名と URL の両方）: `title` の文字列を座標の候補から外す → 3 本、`url` を外す → 6 本が落ちた
  - Q1・Q2・D8 は前回の席が壊して確かめており、コードが変わっていないので今回は壊していない
- **手 5（`[x]` と実体）**: 上の表のとおり。各接頭辞の `-- --list` の本数は下限以上。`tests/<名前>.rs` 型のターゲットを名指す検証は無い
- **手 6（隙間）**: R5（混ざった配列・`null` を含む配列・前置きの名前）を新たに見つけた。R1（キー）・R2（internal の行）・R4（deadlock）は上の表で再現した。他 Story への持ち越しは無い
- **手 7**: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st45-satellite-read-gate` → `[]`）

壊す試しは作業ツリーの複製（`$TMPDIR/st45-mut`。前回の席が置いたもので、コードが作業ツリーと同じことを `diff -rq` で確かめてから使った）と、道具の写し（`$TMPDIR/st45cv-vol`）で行った。どれも終わった後に消した。作業ツリーのコードは触っていない。最後に `git status --porcelain` は空（このファイルの追記の前）。この作業ツリーの試験用 DB（`ashiato2-st45-db-1`）は、始めたときに止まっていたので起動した。今も動いている。

## code-verify の結論
- 結論: 不一致（6 件。前回の R1 irreversible・R2 technical・R3 premise・R4 daily をこの席で再現し、新たに R5 irreversible・R6 technical。今回は検証コマンドがすべて rc=0 だったが、12.1 の workspace は R4 で確率的に赤になる）
- 確かめた範囲: tasks 1.1〜12.1 の検証コマンドを走らせ直した（2.1〜9.1 の cargo は workspace の走りと `-- --list` の本数で代えた。1.1 と 12.1 の絞ったものは書かれたとおりに 3 回ずつ。workspace・fmt・clippy・書き換え禁止・移行・契約・jq・tsc/vitest/lint・Scenario の突き合わせ・縦串・e2e 337 本）。表現のハッシュは Python で計算し直した。複製で、本人の決定・整合の確認の C2/K1・書き換え禁止の錠・契約のページを 8 か所壊し、どれも落ちることを見た。台帳の量の self-test も壊したが、こちらは落ちなかった（R6）。R1〜R4 は実際に走らせて再現した。座標は 5 つの形について、読み出しと書き出しの判定を突き合わせた（R5）
- 見ていない範囲: Scenario 134 本の印の先のうち、読んだのは否定形の 5 本と、壊して落ちた試験だけ。Q1・Q2・D8 は前回の壊しを採用し、今回は壊していない。本人の DB に当てる台帳の量（13.1・realdata）。R5 の 3 形を今の収集アプリや書庫が実際に作るか（`NO_COORD_SOURCES` の収集アプリの payload は決まった欄の形で、試しの形は衛星が書く記録・後から足される欄を想定したもの。どの論理ソースが作るかは数えていない）。実機・外部の AI からの実際の読み出し

## security review（5fa4a84..bdc0656）

見た経路:
- 衛星 → `GET /satellite/v1/records` → `api_router` の `route_layer(access_log::middleware)`（`lib.rs:4843-4855`）→ `satellite_request` は `Caller::Satellite` のときだけ `next.run`（`access_log.rs:218-226`）→ `records_get` も `decided` で衛星以外を 401/403（`satellite_api.rs:407-415`）（4）
- 衛星の資格情報 → `read_page` の承認（`satellite_read.rs:363-376`。`satellite_id = caller.satellite` かつ `revoked_at IS NULL`）→ 記録の論理ソースは `s.kind_id = $1`（`:392`）（4）
- クエリ文字列・カーソル（base64url の JSON）→ `RawQuery`・`decode_cursor` → SQL へは bind だけ。`format!` に入るのは `withhold`・`stay_store`・`export` の固定の断片だけ（`satellite_read.rs:387-411`）（3）
- 記録の `payload` → `strip::strip`（欄の表の `parsed` の行は今 `lat`・`lon`・`*#coords` だけ。写真の収集アプリの payload も最上位の `lat`・`lon`（`MediaRecord.kt:149-150`））→ 本文。`raw` は本文に載らない（3）
- 読み出しの失敗 → `internal_at`（`lib.rs:4684-4691`）は sqlstate だけをログに出す。新しい `satellite_read*`・st45 の試験に `println!`/`tracing` の記録の中身は無い（3）
- 台帳（`removed` の JSON Pointer・`repr_sha256`・`content_hash`）→ 全記録の書き出し。本文ごと消した後も残るが、`content_hash` は既に `core.event` と書き出しの events に残っており、確かめられる中身は増えない（`export.rs:223`・`deletion.rs:1154`）（3）
- 台帳の量の道具 `tools/st45-ledger-volume.sh` → `--url` は psql に渡すだけで echo しない（2）
- 依存: Cargo.toml・Cargo.lock・package.json・gradle の変更は無い（`git diff --stat`）（2）

安全の決め手: 「`/satellite/v1/records` は middleware が `Caller::Satellite` を確かめてからしかハンドラに届かず、承認は呼んだ衛星自身の `revoked_at IS NULL` の行だけで引く」—— 確かさ 4。作業ツリーの写し（`$TMPDIR/st45sec`。終わった後に消した）に使い捨ての試験を 1 本足し、作業ツリーの DB で `cargo test -p ashiato-server --lib secprobe` を走らせた（rc=0）。出力: 承認した衛星 A は `200`（記録あり）、A の承認だけがある別の衛星 B は `403 {"error":"not_approved"}`（本文に記録の識別子なし）、形の正しい偽の値は `401`、失効した資格情報は `401`、登録を取り消した衛星（`removed_at`）の資格情報は `401`。401 の前後で台帳の行数は `(3, 2)` のまま変わらず、`core.access_log` には `unauthorized/401` の行が middleware から残った。API の合言葉・画面のログイン・資格情報なしの 403/401 は既存の `st45_read_non_satellite_credentials_do_not_pass` が持つ
見ていない範囲: R1・R5（座標が欄の除去をすり抜ける）は前の席の指摘なので重ねていない。欄の表に将来足す、配列の中を指す path（`row_pointer` は配列を辿れない）は今の表に無いので試していない。HEAD（axum の `get` が受ける）で本文なしに台帳の行が残る点は漏れでないので追っていない。本人の DB・実機の衛星からの読み出し

指摘なし

## /code-review（5fa4a84..bcce9a0）

見た: Claude Code の組み込みの `/code-review`（8 件）。写しは scripts/code_review_record.py

## R7. If `from` or `to` has more than six fractional digits, page 2 always fails with `invalid_cursor`. `encode_cursor` saves `from`/`to` truncated to microseconds (`micros()`), but `decode_cursor` compares them with exact equality against the request's `from`/`to`, which keep nanoseconds. Fix: truncate the parsed request times to microseconds before comparing and before encoding (or compare the `micros()` strings), so the cursor matches what was stored.
- 成果物: crates/server/src/satellite_read.rs:298
- 根拠: A satellite sends `from=2026-01-01T00:00:00.0000001Z&to=...` and gets 1,000 records plus a `next_cursor`. It sends the same `kind`/`from`/`to` with that cursor. The cursor's `from` (`...00.000000Z`) differs from the request's `from` (100 ns), so `decode_cursor` returns None and the server answers 400 `invalid_cursor`. The rest of the period can never be read.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1 —— 再現した（`st45_read_cursor_matches_from_and_to_with_more_than_six_fractional_digits` が直す前は 2 ページ目で 400）。`parse_time` が秒の小数をマイクロ秒で切る（DB の `timestamptz` とカーソルと同じ細かさ。SQL へ渡る値は前から切られていた）
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）
- 判定: ADDRESSED（re-review 2 @d0f4559ab7b3c3857ce6eab8cbfb69badc66f6c9）
- 判定: ADDRESSED（re-review 3 @dfcb2b3bd70c7c8a9777c96e88b76a71fb43cfa3）

## R8. A HEAD request to `/satellite/v1/records` writes ledger rows saying records were returned, though none were sent. axum's `get()` also sends HEAD to `records_get`, which runs `read_page` and commits `satellite_read_request` (`ok`, returned=N) and N `satellite_read_record` rows; the body is then dropped. Fix: refuse HEAD with `method_not_allowed` (route only GET), or skip the ledger write for HEAD.
- 成果物: crates/server/src/lib.rs:4845
- 根拠: `curl -I` with a satellite credential and valid kind/from/to records `ok` with returned=1000 and 1,000 record rows. The audit ledger then lists reads that never sent any data.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1 —— `/satellite/v1/records` の経路に `.head(method_not_allowed)` を足し、HEAD を GET のハンドラへ回さない（405 `method_not_allowed`、断りは middleware が読み出しの記録に残す）。`st45_read_head_is_refused_and_leaves_no_ledger_row` を足した
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）

## R9. Ledger rows always get `user_id = Uuid::nil()`, but the read uses the approval's `a.user_id` (`user`) for `LocationScope::of_user`. The two can disagree. Fix: bind `user` (from the approval) into `insert_request` and `insert_records` instead of the constant. For the `internal` fallback, pick a consistent value.
- 成果物: crates/server/src/satellite_read.rs:204
- 根拠: An approval row whose user_id is not nil (for example from a test fixture or a future multi-user setup) gets location scope from that user. The ledger rows are written under nil, so the export's per-user ledger no longer matches the user whose data was read.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1 —— 台帳のリクエストの行と記録の行の `user_id` を、読んだ記録の持ち主（承認の行の `user_id`。`LocationScope::of_user` に渡すのと同じ値）にした。承認を引く前の断り（と、そこまでで落ちた `internal`）は 1 人の利用者の番号のまま。`st45_read_ledger_rows_carry_the_user_of_the_approval` を足し、design D18（仮）に 1 文足した
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）
- 判定: ADDRESSED（re-review 2 @d0f4559ab7b3c3857ce6eab8cbfb69badc66f6c9）
- 判定: ADDRESSED（re-review 3 @dfcb2b3bd70c7c8a9777c96e88b76a71fb43cfa3）

## R10. The records query does not fold duplicates. Two live, unwithheld rows with the same `content_hash` (or the same browser visit from two PCs) both go to the satellite, while the screen shows them as one (`folded_by_hash_sql` / `folded_visit_sql` are only used to propagate the withhold mark). Fix: check whether the design wants folding. If so, keep only the representative row, as `day_records` does.
- 成果物: crates/server/src/satellite_read.rs:393
- 根拠: One browser visit arrives from two PCs (same time and URL, `c02-browser-history`). The satellite gets two records with different ids for one visit and double-counts it. The ledger also logs both.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: design D7（仮）が「同じ内容ハッシュの行・2 台の PC から届いた同じ訪問は、まとめずに行ごとに返す（識別子と時刻を行のまま保ち、カーソルの位置が 1 つに決まる）」と決めていて、spec satellite-platform の Scenario `印の無い重複の行は、まとめずにどちらも返る`（`specs/satellite-platform/spec.md:101`）がそのとおりの振る舞いを求め、`crates/server/src/st45_read_tests.rs:560` の試験が固定している。指摘の筋書き（2 台の PC の同じ訪問が 2 件返る）は仕様どおりの振る舞いで、まとめた形で読みたいときはパラメータを版 1 の中の追加として足す（D7（仮）の反転条件）
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）
- 判定: ADDRESSED（re-review 2 @d0f4559ab7b3c3857ce6eab8cbfb69badc66f6c9）
- 判定: ADDRESSED（re-review 3 @dfcb2b3bd70c7c8a9777c96e88b76a71fb43cfa3）

## R11. A doc comment is now attached to the wrong constant. The new `SATELLITE_READ_REQUEST_COLUMNS` was inserted between ST38's comment "衛星の承認（ST38）…" and `SATELLITE_APPROVAL_COLUMNS`. That comment now documents the ledger columns, and the approval columns have no doc. Fix: move the comment back above `SATELLITE_APPROVAL_COLUMNS` and give the two ledger constants their own comments.
- 成果物: crates/server/src/export.rs:528
- 根拠: Rustdoc and readers see the read-request columns described as "衛星の承認。生きた承認は revoked_at が空の行", which is wrong.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 8.1 —— ST38 の「衛星の承認（ST38）…」の doc コメントを `SATELLITE_APPROVAL_COLUMNS` の上へ戻し、台帳の 2 つの定数にそれぞれの doc コメントを足した
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）

## R12. The contract says `from`/`to` are "オフセットを持つ RFC 3339" but never says the `+` in an offset must be percent-encoded. A literal `+09:00` in the query string decodes as a space, `parse_time` fails, and the request gets `invalid_query`. Fix: say in the parameter description (`satellite_api.rs` `records_get` params, which generate this page) that the value must be URL-encoded, e.g. `%2B09:00`, or that a `Z` offset is recommended.
- 成果物: docs/satellite-api/v1/README.md:83
- 根拠: A satellite sends `?kind=location&from=2026-01-01T00:00:00+09:00&to=...` and always gets 400 `invalid_query`. Nothing in the page explains why.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 9.1 —— `records_get` の `from`・`to` の説明に「クエリ文字列では URL エンコードする（`+09:00` の `+` は `%2B09:00`。符号化しない `+` は空白と読まれ `invalid_query`。`Z` なら符号化は要らない）」を足し、`satellite_api` の bin で契約（`docs/satellite-api/v1/openapi.json`）とページ（`docs/satellite-api/v1/README.md`）を作り直した
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）
- 判定: ADDRESSED（re-review 2 @d0f4559ab7b3c3857ce6eab8cbfb69badc66f6c9）

## R13. `record_in_tx` has a default implementation that writes straight to the DB. Test sinks that override only `record` (`FailingSink` in `st42_tests.rs` / `access_log_tests.rs`, `Tee`, `Recorder`) silently bypass the fake on `/satellite/v1/records`. A "failing" sink then succeeds, and a recording sink sees no entry. Fix: make `record_in_tx` a required method, or have the default call `record`, so every sink handles the records route on purpose.
- 成果物: crates/server/src/access_log.rs:47
- 根拠: A test installs `FailingSink` and calls `/satellite/v1/records`, expecting a 500. The default `record_in_tx` inserts into `core.access_log` and the request returns 200, so the test passes or fails for the wrong reason.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1 —— `AccessSink::record_in_tx` の既定を `record` へ回す形にし、本物（`PgAccessSink`）だけが渡されたトランザクションに書くよう差し替えた。`record` だけを差し替えた偽の口（書けない）で記録を返す口が 500 になり、台帳に `internal` が残ることを `st45_read_sink_overriding_only_record_also_governs_the_records_route` で確かめた
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）
- 判定: ADDRESSED（re-review 3 @dfcb2b3bd70c7c8a9777c96e88b76a71fb43cfa3）

## R14. Branch commits use the subjects `chore(ST45):` (23) and `docs(st45):` (4). CLAUDE.md says: "コミットは `feat:` / `fix:` / `docs:` / `chore:` + 日本語 1 行". Fix: use bare `chore:` / `docs:`, or update the rule if scoped prefixes are intended (these commits come from the graph).
- 成果物: CLAUDE.md:1
- 根拠: Rule in /home/yosis/dev/ashiato2-st45/CLAUDE.md (git section): "コミットは `feat:` / `fix:` / `docs:` / `chore:` + 日本語 1 行、本文に「なぜ」". Commits such as `docs(st45): security-review の指摘を記録する` do not use the stated prefix.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 規則の読み違い。`docs(st45):` は Conventional Commits の型 `docs` に範囲 `(st45)` を添えた形で、CLAUDE.md の「`feat:` / `fix:` / `docs:` / `chore:` + 日本語 1 行」の型の語を守っている。この形はグラフが付ける題で、main の直近 400 件の題でも `docs(st24):` 72 件・`docs(st62):` 37 件・`fix(st38):` 20 件・`chore(ST62):` 16 件など、統合済みの Story がすべて同じ形を使う（`git log --format=%s origin/main -400`）。また履歴（commit の題）は書き換えない（settle の規則）ので、成果物（CLAUDE.md）を変えて直すものでもない
- 判定: ADDRESSED（re-review 1 @ca6d23539d5de20cc6a015f207ff2ed9057e88b2）

## final review（5fa4a84..b9ce96a）

見た: whole-branch の package（`.superpowers/sdd/tasks/review-5fa4a8483..b9ce96afc.diff`、58 commit）を `requesting-code-review` の `code-reviewer.md` で。Task 1〜12 の findings の Minor と ⚠️ を全体で仕分けた。R1〜R14 の処置に誤りは見つからなかった（R10・R14 の rejected は根拠どおり）。申し送り（`docs/handoff/ST45.md`）は開始時から増えていない。
Minor で merge を止めないもの（R にしない）: 台帳の量の道具の 1 行の大きさが行の頭 24 B を 2 回足す（安全な側。Task 11 F2 の後半）・`--kinds` の知らない名前が黙って落ちる（Task 11 F3）・`strip::remove_at` が配列の親で何もしないのに `removed` に載る（今の欄の表では届かない。Task 2 F1）・D26 の 2 つ目の機械の検査が無い（可視性で守られている。Task 3 F3）・設定画面の節の頭の文で「書かせる」が落ちた（確認バッチで本人が見る。Task 10 F1）・`satellite_read.rs:407` の別名 `s` の隠し（Task 4 F3）・試験の小さな穴（Task 1 F2〜F4・Task 4 F1/F2・Task 6 F3・Task 7 F2/F3/F5〜F7・Task 8 F1/F2）

## R15. 消した滞在の判定のページの絞りが、ページより前の同じ組の全行 × ページの 1,000 件を突き合わせ、書庫の位置のような大きなソースでは 1 ページに数秒〜十数秒かかる（Task 6 F1 の残り）
- 成果物: `crates/server/src/export/excluded.rs`（`page_event` の `EXISTS … p.event_time <= e.event_time`。:232-240）/ `openspec/changes/st45-satellite-read-gate/design.md`（D16（仮）。:155〜）
- 根拠: `excluded.rs:232-240` の相関 `EXISTS` は `IS NOT DISTINCT FROM` と `<=` を鍵にできず Join Filter に落ちる。窓は上へ `max(end_at)` まで開いたままなので、組が同じでページより前の行（書庫の `c03-legacy-location`・`c03-timeline-*` の何十万行）を 1,000 件全部と比べる。同じ形を手で書いた代わりの照会を 60 万行の合成の表（ページは真ん中の 1,000 件）に当てて `Rows Removed by Join Filter: 100000000`・10.3 秒（final reviewer の使い捨て DB。`excluded_sql_scoped` が出す文字列そのものではない）。D21 の EXPLAIN（1〜2 ms）は本体の照会だけでこの枝を測っていない（Task 11 の ⚠️ の未検証の部分）。REPEATABLE READ のトランザクションもその間開いたまま。正しさは変わらない
- kind: technical
- 提案: ページを組ごとの `min(event_time)`・`max(event_time)` にまとめ、窓の events の枝をその組と `[組の min, 組の max]`（と組ごとに `event_time > max` の最初の 1 行を `LIMIT 1`）の範囲に絞って `event_by_source_time` の範囲引きにする。直したら書庫の規模で EXPLAIN ANALYZE を取り D16 に「計画:」として残す。後に回すなら D16 に反転条件として書き、13.1 で時間も測る
- 処置: fixed D16 —— 再現した（70 万行の合成の表・ページは真ん中の 1,000 件で、直す前の形は `Rows Removed by Join Filter: 300499500`・31.5 秒）。窓のページの絞りを、ページの記録の組ごとの `[組の最小の時刻, 組の最大の時刻（消した時間の最後の終わりで頭を打つ）]` の範囲引きと、その後の組の最初の 1 行（`LATERAL … LIMIT 1`）に替えた（`page_groups`）。同じ表で 26 ms、ソースの最後のページでも 23 ms。計画（`event_by_source_time` の範囲引きと `Limit`）と、`OFFSET 0`・`IS TRUE` を外したときの計画を design D16（仮）に「計画:」として書いた。書き出し（`ExcludedScope::EXPORT`）の文字列は変わらない
- 判定: ADDRESSED（re-review 2 @d0f4559ab7b3c3857ce6eab8cbfb69badc66f6c9）
- 判定: ADDRESSED（re-review 3 @dfcb2b3bd70c7c8a9777c96e88b76a71fb43cfa3）
- 判定: ADDRESSED（re-review 4 @d0d9987c929edfe2af9cbc77f2f91c53c9118166）

## R16. 公開する契約の `SatelliteRefusal.error` の説明が版 1 の値を並べるのに、記録の読み出しの 4 つの断り（`invalid_query`・`field_only_kind`・`not_approved`・`invalid_cursor`）が無い（Task 9 F2 が未処置）
- 成果物: `crates/server/src/satellite_api.rs`（:133-138 の doc コメント）/ `docs/satellite-api/v1/openapi.json`・`docs/satellite-api/v1/README.md`（ここから生成）
- 根拠: `satellite_api.rs:133-138` は「版 1 の値は …」と数え上げ、`unknown_kind` も「宣言が名指しした種類を知らない」だけ。`records_get` の 400/403 の応答の説明には 4 つが出ているので契約の検査は通るが、スキーマの説明だけを読む衛星の作り手は 1.2 が返す値を取りこぼす
- kind: technical
- 提案: doc コメントに 4 つを足し、`unknown_kind` を「宣言か記録の読み出しが名指しした種類を知らない」にし、`satellite_api` の bin で契約とページを作り直す
- 処置: fixed 9.1 —— `SatelliteRefusal.error` の doc コメントに `invalid_query`・`field_only_kind`・`not_approved`・`invalid_cursor` を状態の番号つきで足し、`unknown_kind` を「宣言か記録の読み出しが名指しした種類を知らない」にした。ページの断りの表（bin の `REFUSALS`）にも同じ 4 つを足し、`satellite_api` の bin で契約（`docs/satellite-api/v1/openapi.json`）とページ（`docs/satellite-api/v1/README.md`）を作り直した。説明と表の一致は `st42_page_refusals_match_contract_description` が見る
- 判定: ADDRESSED（re-review 2 @d0f4559ab7b3c3857ce6eab8cbfb69badc66f6c9）

## R17. `records_get` が認証を引き直して `LookupFailed` になると、台帳の行を書かずに 500 を返す（spec は「ハンドラまで届いたリクエストの全部」を台帳に残す）
- 成果物: `crates/server/src/satellite_api.rs`（:413-420）
- 根拠: middleware（`access_log::satellite_request`）がもう `Caller::Satellite` を確かめた後で、ハンドラが `decided(&app, &headers)` をもう一度呼び、`Authn::LookupFailed` で `refusal(500, "internal")` を返す（:420）。この枝は `record_internal` を通らないので、台帳の `internal` の行が残らない（D8（仮）の「書けないときも 1 行」と食い違う）。起きるのは引き直しが一時的に落ちたときだけ
- kind: technical
- 提案: middleware が決めた `Caller` を拡張（`Extension`）でハンドラへ渡して引き直しをやめるか、`LookupFailed` の枝でも `record_internal` を通す
- 処置: rejected: ハンドラの `decided` は middleware と同じ判定を読む。`router()` は全部の道に `web_session::refresh_cookie`（`lib.rs:4865-4868`）を外側の層として置き、そこで 1 回だけ下した判定を `crate::AUTHN.scope(authn, next.run(req))`（`web_session.rs:642-643`）で内側に渡す。`decided`（`lib.rs:1086-1090`）は `AUTHN` があればそれを返し、引き直さない。middleware（`access_log.rs:290-296`）は同じ値が `LookupFailed` ならハンドラを呼ばずに返し、`satellite_request`（`access_log.rs:229`）は `Caller::Satellite` のときだけ `next.run` する。したがって `records_get` に届いた求めでは `decided` は必ず `Decided(Some(Caller::Satellite{..}))` で、`satellite_api.rs:420` の `LookupFailed` の枝に入る道は無い（`records_get` を `router()` を通さずに呼ぶ所も無い: `grep -rn records_get crates/server/src` は `lib.rs:4846` の道の登録と `satellite_api.rs` の定義・契約の `paths` だけ）。「引き直しが一時的に落ちる」は起きない
- 判定: ADDRESSED（re-review 2 @d0f4559ab7b3c3857ce6eab8cbfb69badc66f6c9）

## R18. 記録のバイト列化の失敗を `unwrap_or_default()` で空にし、空列とそのハッシュを本文と台帳に入れうる
- 成果物: `crates/server/src/satellite_read.rs`（:489）
- 根拠: `serde_json::to_vec(&record).unwrap_or_default()`。`Value` と文字列だけの構造体なので今は失敗しないが、失敗すれば空のバイト列が返す本文と `repr_sha256` に使われ、読めなかった記録が「返した」と台帳に残る。D8（仮）の向き（落ちたら `internal`）に沿わない
- kind: technical
- 提案: `?` 相当で誤りを返し、`internal` の経路に乗せる
- 処置: fixed 3.1 —— `serde_json::to_vec(&record)` の失敗を `sqlx::Error::Encode` にして `?` で返す。`read_page` の誤りは `records_get` の `internal` の経路（トランザクションを捨て、`record_internal` で `internal` の行を書き直し、500）に乗り、空のバイト列とそのハッシュは本文にも台帳にも入らない
- 判定: ADDRESSED（re-review 2 @d0f4559ab7b3c3857ce6eab8cbfb69badc66f6c9）
- 判定: ADDRESSED（re-review 3 @dfcb2b3bd70c7c8a9777c96e88b76a71fb43cfa3）

## final review（5fa4a84..8360e7e）: 指摘なし

見た: whole-branch の package（`.superpowers/sdd/tasks/review-5fa4a8483..8360e7efe.diff`、61 commit）を `requesting-code-review` の `code-reviewer.md` で。d0f4559ab（R15〜R18 の処置）を中心に、ブランチ全体を読み直した。R15 の `page_groups`（`crates/server/src/export/excluded.rs`）は旧い形と同じ結果を返す（「次」の記録は (t, hi] の中か hi の後の最初の 1 行にあり、`overlap_sql` が見る行は全部 [lo, hi] に入る。lo > hi の組・NULL の扱い・`end_at` が全部 NULL のときも結果は同じ）。R16 の doc コメント・bin の `REFUSALS`・`docs/satellite-api/v1/openapi.json`・README は揃い、`tools/check-satellite-contract.sh` と `scripts/check_scenarios.py` は OK。R17 の rejected と R18 の直しは根拠どおり。Task の ⚠️ のうち前の回が触れていないもの（Task 4 の書き出しのバイトの揺れ・Task 5 の本文と台帳のハッシュの一致・Task 8 の台帳を読む所・Task 2 の候補の番号の振り分け）は確かめられた。申し送り（`docs/handoff/ST45.md`）は開始時から増えていない。
Minor で merge を止めないもの（R にしない）: R15 の処置の「書き出しの文字列は変わらない」は、`event_rows` の `None` の枝で空白だけの 2 行が消えていて字面としては違う（照会の意味と計画は同じ）・`page_groups` の計画を決める書き方（`OFFSET 0`・`IS TRUE`）を守る「ページで絞った結果 = 全件の結果をページの id に絞ったもの」の差分の試験が無い（hi が `max(end_at)` で抑えられる組・lo > hi の組・1 ページに複数の組は直接見ていない。後の change で足すとよい）・`satellite_read.rs` の `encode_cursor` に `unwrap_or_default()` が残る（文字列だけの構造体で失敗しない）

---

# 再検証 3（code_verify をもう一度。HEAD `7f063942c`、2026-12-06）

前回の検証（final review `8360e7e`・`bd09b74`）の後に入ったのは、深掘り第 3 回の Q6・Q7（D27・D29 を本人に返した答え）と、それを写した Task 14（`6e879941c` 台帳の除いた欄に、キーの座標を書かない）。
ST45 のコードの差分は `crates/server/src/satellite_read.rs`・`satellite_read/strip.rs` と試験 3 本（`st45_audit_`・`st45_erased_`・`st45_fields_`）だけ。`git diff --stat bd09b74 HEAD -- crates` にはほかに main から取り込んだ CH29 の `service.rs`・`media_tests.rs`・`st55_tests.rs` が出る（下の workspace の走りに含む）。`-- web` の差分は空。ほかは spec・design・録画のシナリオと、CH29・CH32 の archive。
R1〜R18 の本文は書き換えない。この回の新しい指摘は無い。

## 申告と実測（この席で 2026-12-06 に走らせた）

申告: tasks.md の `[x]` は 13（`grep -c '^- \[x\]'`。1.1〜12.1 と 14.1。13.1 は確認バッチ待ちの `[ ]`。`> 物理: realdata`）。evidence.jsonl の 14.1 は 4 行: 1 本目（cargo）は PASS が 2 回、2 本目（fmt・clippy・Scenario）は 1 回目が FAIL（`cargo fmt --check` の差分 `strip.rs:58`）、整形の後の 2 回目が PASS。どれも head `e944839`（直した commit の前。作業ツリーの tree で取った）。

| 項目 | 検証コマンド（要約） | 申告 | 実測 |
|---|---|---|---|
| 14.1 | `st45_audit_`（下限 11）・`st45_erased_`（11）・`st45_fields_`（18）を quiet-run と `-- --list` で | PASS | rc=0。11 passed・11 passed・18 passed。`-- --list` も 11・11・18 |
| 14.1 | `cargo fmt --check && clippy -D warnings && check_scenarios` | PASS | fmt rc=0・clippy は警告なし（`Finished`）・`scenarios: OK` |
| 12.1 | `cargo fmt --check && clippy -D warnings && scripts/quiet-run all -- cargo test --workspace` | PASS（前回の回） | rc=0。workspace は 3398 passed / 0 failed（前回 R4 の deadlock は出ない） |
| 12.1 | `check-openapi && check-satellite-contract && check-migrations && check-log-private && check-secrets && check_scenarios` | PASS | rc=0（鎖ごとの rc を取り直した。`scenarios: OK`。warn は他 Story の印だけ） |
| 12.1 | `scripts/quiet-run smoke -- tools/smoke.sh` | PASS | 2 回走らせ、1 回目は最後の行 `縦串 OK（…tools/smoke.d/ の節）`、2 回目は rc=0 を写した。縦串は後片付けで `docker compose down -v` をするので、この木の試験用 DB を止める。試験の前に `tools/db.sh up -d --wait db` と `tools/db-roles.sh` で起こし直し、最後も起こした状態に戻した |
| 12.1 | `cd web && npm run test:e2e`（全体・絞った 2 本） | PASS | **走らせ直していない**。この席が最後に e2e を走らせたのは再検証 2（`37752e5`。337 passed）で、そこから `web/` の差分は無い（`git diff --stat 37752e5 HEAD -- web` が空）。サーバ側は R7〜R18・Task 14 で変わっており、e2e が触れる経路（設定の衛星の節）への影響は workspace の緑と縦串でしか見ていない |
| 1.1 | `tools/check-immutable.sh` | PASS | rc=0 |
| 1.1〜11.1 | 各接頭辞の cargo | PASS | 上の workspace の 3398 本に含む。1 本ずつは走らせていない |

実測: **一致**（不一致 0 件）。

## 手ごとの記録（再検証 3）

- **手 1（固定値の再計算）**: 該当なし（確かめた範囲: Task 14 の差分に直書きのハッシュ・16 進の期待値は無い。新しい期待値は JSON の場所と理由で、spec の Scenario の文から読める値。表現のハッシュは前回 Python で計算し直したまま、その計算の経路（`serde_json::to_vec(&record)` の 1 回のバイト列を本文と台帳に使う）は、R18 で失敗を空列にせず `internal` へ回すようになった以外は変わっていない）。
- **手 2（ガードを壊す）**: 作業ツリーの複製（`$TMPDIR/st45-mut`。`git archive HEAD` から作った。作業ツリーは触っていない）で 5 か所を壊した（1 つずつ。壊すたびに元のファイルを写し戻した）。
  - M1: `Removed::ledger_path` がキーの欄でも `pointer`（キーの名前つき）をそのまま返す → `cargo test -p ashiato-server st45_` が 85 passed / **3 failed**（`st45_audit_key_coordinates_leave_no_key_name_in_ledger`・`st45_erased_hidden_coordinate_shapes_do_not_reach_satellites`・`st45_fields_hidden_coordinate_shapes_do_not_reach_a_satellite_without_location`）
  - M2: 台帳へ書く組から `"key": true` を落とす → 同じ 3 本が落ちた
  - M3: 網（D29）に当たった記録を `{}` にする 1 行を無効にする → 86 passed / **2 failed**（`st45_erased_hidden_…`・`st45_fields_hidden_…`）
  - M4: キーの文字列を座標の候補に積まない（`strip::collect` のオブジェクトの枝）→ `st45_` が 86 passed / **3 failed**（M1 と同じ 3 本）
  - Q1 の当て直し: R15（`d0f4559`）で書き直した消した滞在の窓のうち、「組のページの後の最初の 1 行」（`export/excluded.rs` の `e.event_time > g.hi`）に `AND false` を足す → `st45_erased_` が 11 passed / **1 failed**（`st45_erased_width_of_the_last_record_of_a_page_comes_from_the_next_record_outside_it`）
  - 書き換え禁止の検査は rc=0（前回、錠を外して rc=1 になるのを見ている。移行は変わっていない）
- **手 3（Scenario と試験）**: `python3 scripts/check_scenarios.py . st45-satellite-read-gate` → `scenarios: OK`（rc=0）。新しい Scenario `キーの中の座標で除いた欄は、台帳にキーの名前を残さない` の印の先（`st45_audit_tests.rs:554-590`）を読んだ。spec の THEN「1 件目は `/visits`・キーの印・`no-location` の 2 組、2 件目は空の文字列・キーの印の 1 組、台帳の記録の行のどの列にも `35.6812`・`34.7025` が無い」に対し、試験は `removed` の JSON の等しさと、リクエストの行と記録の行の両方の表の行全体（`r::text`）に文字列が無いことを見る。主張と同じ階層（台帳の列そのもの）で、spec より広い（リクエストの行も見る）。GIVEN の「消した滞在の時間に入らない」「`location` を承認していない」も材料どおり。
  spec の「キーの印は、キーで除いた組にだけ付ける（値全体を空にした組には付けない）」は、既存の試験が値全体を空にした組を `{"path": "", "reason": …}` の完全一致で見ているので、印を足せば落ちる（読みで確かめた。`st45_erased_tests.rs:418`・`st45_fields_tests.rs:595`）。
- **手 4（本人の決定が試験で固定されているか）**:
  - Q6「衛星に渡さず、台帳には親の欄の場所だけ書く（キーの座標は書かない）」→ 台帳の側は M1・M2、渡さない側は M4 で、どれも 3 本落ちる。固定されている
  - Q7「網をかけ、当たった記録は中身を全部 `{}` にする」→ M3 で 2 本落ちる。固定されている
  - Q1（消した滞在の時間）は、R15 で書き直した窓を壊して当て直した（上の手 2）。Q2〜Q4・C13 の 1,000 件・D8 は前回までの回の壊しを採用し、今回は壊していない。その後の R7〜R18 の修正（`ca6d235`・`d0f4559`）が経路に触れているが、workspace の緑しか見ていない
- **手 5（`[x]` と実体）**: 14.1 の試験名 `st45_audit_key_coordinates_leave_no_key_name_in_ledger` は実在し、`-- --list` の本数は下限ちょうど（11・11・18）。期待を直すと書かれた 2 本（`st45_erased_tests.rs`・`st45_fields_tests.rs`）は `/visits`＋`"key": true` に直っている。`tests/<名前>.rs` 型のターゲットは無い（すべて `-p ashiato-server <接頭辞>`）。
- **手 6（隙間）**: 台帳にキーの座標が写る経路を、spec の Scenario に無い形で探した。複製に試しを 2 本足し、6 つの形を 2 つの経路で実際に読ませた。経路 1 は `location` を承認していない衛星が `browser-history` を読む（`no-location`）。経路 2 は `browser-history`・`location` を承認した衛星が、消した 10:00〜11:00 の滞在の時間に置いた `c02-browser-history` を読む（`erased-stay`。Q6 が名指しした害の側）。経路 1 の結果:
  `{"35.6812,139.7671": {"34.7025,135.4959": 1}}`（入れ子のキー）→ `[{"key":true,"path":""}]` /
  `{"a": {"35.6812,139.7671": "34.7025,135.4959"}}`（キーと値の両方）→ `[{"key":true,"path":"/a"}]` /
  `{"visits": [{"35.6812,139.7671": 1}], "ok": "x"}`（配列の中のキー）→ `[{"key":true,"path":"/visits/0"}]` /
  `{"a": {"35.6812,139.7671": {"t": "34.7025,135.4959"}}}`（キーの下の座標の値）→ `/a` の 1 組 /
  `{"a": {"35.6812,139.7671": {"lat": 1}}}`（キーの下の座標の名前）→ `/a` の 1 組 /
  `{"a/b": {"35.6812,139.7671": 1}}`（`/` を含む親の名前）→ `/a~1b` の 1 組。
  経路 2 も同じ場所（`""`・`/a`・`/visits/0`・`/a`・`/a`・`/a~1b`）で理由が `erased-stay`、応答の本文にも座標は無かった。
  両経路の 12 件とも記録の行の全列（`r::text`）に `35.6812`・`34.7025` は無かった（`PROBE leak35=false leak34=false`）。内側の欄は `strip` の「外側の欄で足りる」の畳み込みで落ち、子孫の場所が台帳に出ない。衛星への応答の本文は除いた欄の一覧を持たない（`satellite_read.rs:474-511`。`removed` は `LedgerRecord` にだけ入る）。指摘にするものは無かった。
- **手 7**: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st45-satellite-read-gate` → `[]`）。

壊す試しは複製（`$TMPDIR/st45-mut`。`git archive HEAD` から作り、壊す試しの途中（M3 を戻した後）に、壊す 3 ファイルが作業ツリーと同じことを `cmp` で確かめた）だけで行い、DB はこの木の port（`ASHIATO_DB_PORT=55545`）を指した。複製は終わった後に消した。作業ツリーに残した変更はこのファイルだけ（`git status --porcelain` は始める前は空、今はこのファイルの 1 行だけ）。この木の試験用 DB は縦串で止まったので起こし直し、今も動いている。

## code-verify の結論
- 結論: 申告と実測が一致（新しい指摘 0 件。R1〜R18 は前回までの処置のまま）
- 確かめた範囲: Task 14.1 の検証コマンド 2 本・12.1 の fmt・clippy・`cargo test --workspace`（3398 passed）・契約／移行／秘密／Scenario の検査の鎖・縦串・書き換え禁止を走らせ直した。複製で 5 か所を壊し（台帳の場所・キーの印・キーの候補・D29 の網・R15 の後の消した滞在の窓）、Q6・Q7・Q1 を守る試験が落ちることを見た。キーの座標の 6 つの形を、位置の承認なしと消した滞在の時間の 2 つの経路で実際に読ませ、応答にも台帳にも座標が写らないことを確かめた
- 見ていない範囲: e2e（`37752e5` から `web/` の差分が無いので再検証 2 の 337 passed を採用）・`tsc/vitest/lint`。Q2〜Q4・C13・D8 は R7〜R18 の後に壊し直していない（workspace の緑だけ）。1.1〜11.1 の接頭辞ごとのコマンドは 1 本ずつは走らせていない。本人の DB に当てる台帳の量（13.1・realdata）。実機・外部の AI からの実際の読み出し

## security review（daec580..0805713）

見た経路:
- `GET /satellite/v1/records` → `access_log::middleware` の `satellite_request`（`access_log.rs:229-238`。衛星の資格情報だけ `next.run`）→ `records_get` が `decided()` で `Caller::Satellite` 以外を 401/403（`satellite_api.rs:577-585`）。HEAD は 405（`lib.rs:4844-4849`）（4）
- 種類・期間・カーソル → `read_page`（`satellite_read.rs`）。値は全部 bind で SQL に入り、`format!` に入るのは内部の SQL 片と定数 `$1::uuid[]` だけ（`satellite_read.rs` の 5 の照会・`excluded.rs:300-421`）。カーソルは署名なしだが `kind`・`from`・`to` に縛られ、ずらせるのは承認済みの種類・同じ期間の中の位置だけ（3）
- 承認は衛星の有効な `read` の行をリクエストごとに引く。記録の照会は `e.user_id` で絞らないが、利用者は 1 人（FR-29。`satellite_read.rs:27`）なので他人の記録へは届かない（3）
- 返す形: `raw`・端末の識別子・内容ハッシュは本文に載らない（`SatelliteRecord` の 10 欄）。`payload` は `strip::strip` → `residual` の網 → `blank` の順（`strip.rs`）（2）
- 失敗の出口: `internal_at` は sqlstate だけをログに出し（`lib.rs:4684-4691`）、`records_get` の `tracing::error!` も中身を持たない。本文は `{"error":"internal"}` だけ（2）
- 台帳 → 書き出し（`export.rs` の 2 つの `Class::Include`）: 載るのは識別子・内容ハッシュ・表現のハッシュ・除いた欄の場所と理由。キーで除いた欄はキーの名前を書かず親の場所にする（`strip.rs` の `ledger_path`）。書き出しは本人の手元へ出るだけで衛星にも記録の読み出しにも出ない（3）
- 道具: `tools/st45-ledger-volume.sh` は件数と大きさだけを出し、URL は出さない。`check-immutable.d` の節は compose の開発用 DB だけを触る。新しい listen・外への送信先・依存の追加は無い（2）

安全の決め手: 記録を読む口は middleware（`satellite_request`）とハンドラ（`records_get` の `decided()`）の 2 か所で `Caller::Satellite` 以外を断り、ハンドラの先でしか記録の表を読まない —— 確かさ 4。`scripts/quiet-run st45sec -- cargo test -p ashiato-server --lib -- st45_read_non_satellite st45_read_satellite_credential_cannot st45_read_head_is_refused st45_strip st45_read_unapproved` → `14 passed; 0 failed`（ログ `.superpowers/sdd/logs/20261206-202047-st45sec.log`）。収集アプリの token と画面の cookie は 403 `not_satellite`、資格情報なしは 401 `unauthorized`、承認の無い種類は 403 `not_approved`、HEAD は台帳に行を残さないことを、本物の router に要求を組んで確かめた
見ていない範囲: 座標の判定そのもの（`export::coord_in_raw_sql` の正規表現の取りこぼし）は書き出しと同じ範囲という設計（D24（仮））に従い、書き出しを超える形（`x`/`y` のような名前の数値の組）は辿っていない。台帳の `removed` の場所に、座標でない中身のキー（地名を持つオブジェクトのキーなど）が祖先として載る形を持つソースが実在するかは確かめていない

指摘なし

範囲外: なし

## /code-review（daec580..ae2444f）

見た: Claude Code の組み込みの `/code-review`（3 件）。写しは scripts/code_review_record.py

## R19. A satellite can get records from slightly outside the period it asked for, or get `invalid_query` for a valid period. `parse_time` rounds `from` and `to` down to the microsecond before `read_page` checks `f < t` and runs the `event_time >= from AND event_time < to` query. Fix: round `from` up and `to` down only for the SQL comparison, or refuse times with more than 6 fractional digits, and keep the `from < to` check on the untruncated values.
- 成果物: crates/server/src/satellite_read.rs:262
- 根拠: Asking for `to=2026-01-01T00:00:00.0000005Z` leaves out an event stored at `00:00:00.000000Z`, even though that event is before `to`. A `from` with 7 or more fractional digits pulls in an event up to 1µs before `from`, which breaks the half-open period in D25. If `from=…00.0000001Z` and `to=…00.0000009Z`, both round to the same value and the request is refused as `invalid_query`, although the period is in order.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 3.1 —— `crates/server/src/satellite_read.rs`。再現した（下の試験が直す前の木で `left: [] right: [<id>]` で落ちた）。`parse_time` の切り捨てをやめ、`parse_exact`（書かれたまま）で `from < to` を見てから、`ceil_micros` でマイクロ秒へ切り上げる。記録の時刻はマイクロ秒なので `e >= t ⇔ e >= ceil(t)`・`e < t ⇔ e < ceil(t)` で「from 以上 to 未満」が変わらず、カーソルの一致（R7）も切り上げた値で見る。試験 `st45_read_period_with_more_than_six_fractional_digits_stays_half_open`（to が 0.5µs 後なら返る・from が 0.5µs 後なら返らない・同じマイクロ秒の中の from < to は 200 で空）
- 判定: ADDRESSED（re-review 3 @dfcb2b3bd70c7c8a9777c96e88b76a71fb43cfa3）

## R20. For some sinks, the access-log row for `/satellite/v1/records` is written outside the read transaction. The default `AccessSink::record_in_tx` ignores the connection it gets and calls `record`, which writes through its own pool. That applies to any sink that overrides only `record`, including the `Tee` wrappers around the real sink in `collector_scope_tests.rs` and `contract_version_tests.rs`. Fix: have wrapping sinks pass `record_in_tx` on to the inner sink, or make the default fail loudly instead of quietly leaving the transaction.
- 成果物: crates/server/src/access_log.rs:123
- 根拠: With a `Tee` wrapping `PgAccessSink`, the handler writes a 200 access row in its own commit. If the ledger insert or `tx.commit()` then fails, the ledger work rolls back but the 200 row stays. The error path then adds a 500 row, so one request ends up with two access rows and one of them reports a success that never happened. That breaks the D8 rule that the access row and the ledger commit together.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1 —— `crates/server/src/access_log.rs`。`AccessSink::record_in_tx` の既定がトランザクションの外に書くことと、本物の口を包む口は中の口の `record_in_tx` へ回すことを、トレイトの文に書いた（既定を「大きく落とす」形にしないのは R13 の決定 —— `record` だけを差し替えた書けない口が記録を返す口でも効く —— を保つため）。指摘の 3 つの `Tee`（`collector_scope_tests.rs`・`access_log_tests.rs`・`contract_version_tests.rs`）は `record_in_tx` を本物の `record_in_tx` へ回すようにした。本番の口は `PgAccessSink` だけで、もとから渡されたトランザクションに書く（`access_log.rs` の `impl AccessSink for PgAccessSink`）
- 判定: ADDRESSED（re-review 3 @dfcb2b3bd70c7c8a9777c96e88b76a71fb43cfa3）

## R21. Refusals made before the approval lookup (`invalid_query`, `unknown_kind`, `field_only_kind`, and `not_approved`) are written to the ledger with `user_id` set to the nil UUID, not the real user. The ledger is append-only and is included in the full export. `insert_request` falls back to `USER_ID` whenever `row.user` is unset. Fix: check whether per-user scoping (FR-29) is acceptable with these placeholder rows, or look up the satellite's owning user before refusing.
- 成果物: crates/server/src/satellite_read.rs:208
- 根拠: A satellite sends a request with no `kind`. The request row gets `user_id = 00000000-…`, so in `satellite_read_requests.jsonl` it is not linked to the user whose ledger it belongs to. Any later per-user filter on `user_id` misses these rows, and the append-only trigger stops anyone from fixing them.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 置き換えの値ではなく、今の唯一の利用者の値である。利用者は 1 人で `Uuid::nil()` に固定され、承認の行もその値で入る —— `crates/server/src/approvals.rs:25`（`const USER_ID: Uuid = Uuid::nil()`、:644 で `satellite_approval` に bind）・`migrations/202612031200_satellite_kinds.sql:255-256`（最初の承認も `00000000-…` で入れる）。読み出しが使う `a.user_id`（`satellite_read.rs` の承認の引き）も同じ値になるので、承認の前の断りの行と後の行で `user_id` は食い違わない。`core.satellite` には利用者の列が無く（`migrations/202610241200_satellite_credentials.sql:7-15`）、衛星から利用者を引く先も無い。複数の利用者を持つときは承認と同じ所で引き方を変える（R9 で承認の行の利用者を使うようにした所）
- 判定: ADDRESSED（re-review 3 @dfcb2b3bd70c7c8a9777c96e88b76a71fb43cfa3）

## final review（daec580..d0df62b）

見た: whole-branch の package（`.superpowers/sdd/tasks/review-daec5806b..d0df62b37.diff`、78 commit）を `requesting-code-review` の `code-reviewer.md` で。重点は 8360e7e 以後（深掘り第 3 回 Q6・Q7 を写した D27・D29、Task 14 `6e879941c`、R19〜R21 の処置 `dfcb2b3bd`）。8360e7e より前の面は前の 2 回の final review と code-verify の記録を引き継いだ。HEAD で `cargo test -p ashiato-server --lib -- st45_ access_log collector_scope contract_version`（170 passed）・`st45_read_`（27 passed）・`cargo fmt --check`・`cargo clippy --all-targets -D warnings` が緑（final reviewer が走らせた。`dfcb2b3bd` の後の走りは evidence.jsonl に無いので、これがその代わり）。R19 の切り上げ（`ceil_micros`。書かれたままの値で `from < to` を見てから切り上げ、半開が保たれ、R7 のカーソルの一致も崩れない）・R20 の `Tee` 3 つ（本物の口を包むのはこの 3 つだけ）・Task 14 のキーの印（`ledger_path` の `rsplit_once('/')`・一番外側の `""`）は spec と本人の答え Q6 に合う。R1〜R21 の処置に誤りは見つからなかった。申し送り（`docs/handoff/ST45.md`）は開始時から増えていない。
Minor で merge を止めないもの（R にしない）: `satellite_read.rs:515-521` の `if r.key` と `ledger_path()` の分けが二重（Task 14 F1。`Removed::ledger_entry()` に寄せるとよい）・R19 の後、秒の小数 7 桁以上の `from`・`to` は台帳の `period_from`・`period_to`（`satellite_read.rs:362-365` の断りの行も）に切り上げた値で入ることが D4・D18 に書かれていない・Task 14 F2（台帳の path の途中にキーの名前が残る）は今の規則では届かない（座標のキーと子孫は同じ規則で一緒に除かれ外側へ畳まれる。欄の表の行は座標のキーより深くならない）が守りの `debug_assert` か単体の試験は無い・F3（RED の実測なし）と F4（ほかの Story の Scenario の印の warn）は記録だけ・前回の `page_groups` の差分の試験は後の change で

## R22. design D29 の「土台」が、2 つ目の規則の範囲を逆に書いている（`location`・`stay`・`place` は 2 つ目の規則を当てない種類）
- 成果物: `openspec/changes/st45-satellite-read-gate/design.md`（D29 の「土台」の行。:194）
- 根拠: :194 は「2 つ目の規則が効く種類 `location`・`stay`・`place`」と書くが、`crates/server/src/satellite_read/strip.rs:15`（`POSITION_KINDS`）と :181（`!POSITION_KINDS.contains(&input.source_kind) && !input.approved.contains(LOCATION_KIND)`）では、この 3 つは 2 つ目の規則を**当てない**種類。同じ節の :189 は「位置が中身でない種類」と正しく書いていて、2 行が食い違う。249f70c54（Q6・Q7 を写した commit）で入った。D15（仮）を反転させるとき（`stay`・`place` を除く側に移す）に、読み手が範囲を逆に取る
- kind: technical
- 提案: 「2 つ目の規則を当てない種類 `location`・`stay`・`place`（位置が中身の種類）」に直す。コードは変えない
- 処置: fixed D29 —— `design.md` の D29 の「土台」の行を「2 つ目の規則を当てない種類 `location`・`stay`・`place`（位置が中身の種類）」に直した。`strip.rs:15`（`POSITION_KINDS`）と `second_rule`（:181 `!POSITION_KINDS.contains(..)`）で、この 3 つが 2 つ目の規則を当てない種類であることを確かめた。コードは変えていない
- 判定: ADDRESSED（re-review 4 @d0d9987c929edfe2af9cbc77f2f91c53c9118166）
