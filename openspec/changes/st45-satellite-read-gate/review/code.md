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
- 提案: `candidates` にオブジェクトのキーも入れ（持ち主はそのキー自身の場所）、spec の「座標を見つけた値の欄」を「値かキー」に広げる。2 つの規則（位置の承認なし・消した滞在の時間）のそれぞれに、キーに座標を持つ材料の試験を足す

## R2. 台帳に書けずに書き直す `internal` のリクエストの行は、読めていた種類と期間を落とす
- 成果物: `crates/server/src/satellite_read.rs:222-238`（`record_internal` が `RequestRow::default()` で書く）/ `crates/server/src/st45_audit_tests.rs:407-435`（結果と件数だけを見る）
- 根拠: 複製に試しを足し、記録の行の表に書けない状態（試験と同じ `make_record_table_unwritable`）で `kind=location` の 1 日分を読んだ → 500。台帳の行は `("internal", kind_id=None, period_from=None)`。
  spec の Requirement（data-sensitivity「衛星が読んだ記録を…台帳に残す」）は、リクエストの行が「リクエストした種類（本体の種類の名前に当たったときだけ）・期間（読めたときだけ）」を持つと書いている。この経路ではどちらも当たって読めていたのに、行に残らない。design D8（仮）は `internal` の行の種類と期間について何も書いていない。書き直す行の目的は「何かをリクエストして渡らなかったことを残す」（spec の注記）だが、何をリクエストしたかが落ちる。後から作り直せない
- kind: technical
- 提案: `read_page` が落ちたときも、読めた `RequestRow` をハンドラへ返し（たとえば `Err` に添える）、`record_internal` がそれで書く。internal の行の Scenario の試験に、種類と期間の列を足す

## R3. 台帳の量の反転条件は当たっていて、design が用意した持ち替え（ハッシュを bytea に・識別子を配列に）では閾値の下に戻らない
- 成果物: `openspec/changes/st45-satellite-read-gate/design.md:192`（D18（仮）の反転条件）・`:198`（年の量 約 25 GB。1 割の約 1.2 GB を超えると本人が書いた）/ `tools/st45-ledger-volume.sh` / tasks.md 13.1
- 根拠: この席の DB で行の大きさを測った（`pg_column_size`。道具と同じ式）。今の形は 1 行 271 B（行の頭・索引の 40 B を含む）。持ち替えの形（`event_id` と bytea のハッシュ 2 つだけ。`request_seq`・`ord`・`removed`・索引を除いた下限）は 134 B。
  design の想定の 約 9,900 万行/年に掛けると、今の形は 25.0 GiB、持ち替えは 12.4 GiB、識別子を配列にした場合（16+32+32 B）は 7.4 GiB、ハッシュ 2 つだけ（64 B）でも 5.9 GiB。どれも閾値 1.2 GiB の 5〜10 倍になる。
  テスト用の DB の件数は上限寄り（design の注記）だが、13.1 で本人の DB が超えたとき、D18（仮）の反転先では閾値の下に戻らない。持つもの（返した記録 1 件 1 行。C11・PERM-13）を変えないと閾値の下に入らない
- kind: premise
- 提案: 13.1 の前に、超えたときの次の手を決めておく。候補は、記録の行を種類と期間とページのハッシュに畳む（1 件ごとの表現のハッシュをやめる）か、NFR-9 の 1 割という閾値そのものを見直すか。どちらも spec（「返した記録 1 件ごとに 1 行」）か要件の側の判断になる

## R4. `st45_ledger_migration_applies_twice` は、共有の回の DB で移行を当て直すので、台帳に書く試験と deadlock する（workspace 全体を赤にした）
- 成果物: `crates/server/src/st45_ledger_tests.rs:112-129`（`testdb::pool()`＝回の共有 DB に `DROP TRIGGER`/`CREATE TRIGGER` を含む移行を 2 回当てる）/ 同じ回の DB で台帳に書く `st45_export_tests.rs`・`st45_ledger_rows_cannot_be_rewritten`・`app_role_tests.rs`・`export_file_tests.rs`
- 根拠: `scripts/quiet-run all -- cargo test --workspace` → rc=101（`st45_ledger_migration_applies_twice` … `deadlock detected`。2589 passed / 1 failed）。
  切り分け: 作業ツリーのまま、私の試しを止めて `cargo test -p ashiato-server -- st45_ledger_ st45_export_ app_role_` を 6 回 → 5 回 FAILED（deadlock）、1 回 ok。巻き添えで `st45_export_includes_both_ledger_files_with_all_columns` と `st45_ledger_rows_cannot_be_rewritten` も落ちる。PostgreSQL の詳細は `waits for AccessExclusiveLock … blocked by` と `RowShareLock`/`AccessShareLock` の循環（トリガの付け直しと、外部キーつきの INSERT が逆の順で 2 つの表を取る）。
  証跡の PASS（`ac0f1fc`）は当たらなかった回。CI と次の Story の `cargo test --workspace` が確率で赤になる
- kind: daily
- 提案: 当て直しの試験は、試験ごとの使い捨ての DB（`World` と同じ作り方）か、移行だけを当てた別の database で走らせる。共有の回の DB では DDL を流さない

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
