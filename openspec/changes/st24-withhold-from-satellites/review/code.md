<!-- 処置の判定: re-review -->

# ST24 code-verify（st24-withhold-from-satellites。HEAD df9c79ef6）

## 申告と実測

申告: 11/11（`- [x]` 1.1・2.1・2.2・3.1・4.1・5.1・6.1・7.1・8.1・9.1・10.1 の 11 項目すべて [x]）。検証コマンドは tasks.md の各項目の「検証:」のとおり。

| 項目 | 検証コマンド（要旨） | 申告 | 実測（2026-12-04） |
|---|---|---|---|
| 1.1 | `cargo test st24_migration_`（≥8）/ check-migrations / check-immutable / `cargo test export`（≥30） | PASS | rc は一致。全体の試験 rc=0 に含まれる。`--list` は 11 本・207 本。check-migrations rc=0。check-immutable rc=0（ST24 の節は 8 行出る。`== ST24:` が 2 行・`== Scenario:` が 6 行） |
| 2.1 | `cargo test st24_api_`（≥18）/ check-openapi | PASS | rc は一致。18 本。check-openapi rc=0 |
| 2.2 | `cargo test st24_feeling_`（≥3）/ `feelings`（≥10） | PASS | rc は一致。4 本・122 本。滞在の気分は試験の外にある → R2 |
| 3.1 | `cargo test st24_stay_`（≥7）/ `deletion`（≥20） | PASS | rc は一致。8 本・34 本 |
| 4.1 | `cargo test st24_span_`（≥17）/ `stay`（≥20） | PASS | rc は一致。17 本・238 本。409 の Scenario は HTTP を見ていない → R1 |
| 5.1 | `cargo test st24_lock_`（≥6）/ check-immutable | PASS | rc は一致。6 本。check-immutable rc=0 |
| 6.1 | `cargo test st24_view_`（≥4）/ `export_readme_fold_rule`（≥1） | PASS | rc は一致。4 本・1 本 |
| 7.1 | `cargo test st24_read_`（≥6）/ `export` / check-openapi / tsc | PASS | rc は一致。6 本。tsc rc=0 |
| 8.1 | e2e `st24-withhold day-erase st23-purge day-stays` / tsc+vitest / D10 の grep | PASS | rc は一致。e2e は 8.1 と 9.1 の 6 ファイルをまとめて 1 回走らせ、70 passed・rc=0。vitest 528 passed。grep rc=0 |
| 9.1 | e2e `st24-withhold day-timeline day-feeling` / tsc+vitest | PASS | rc は一致（上と同じ 1 回の実行）。滞在の気分の外す確認 → R2、離席などの行に操作が無い → R3、1 件のボタンの 24 px → R5 |
| 10.1 | check_scenarios / `cargo test -p ashiato-server` 全体 + `st24_`（≥69）/ clippy / check-migrations | PASS | rc は一致。check_scenarios rc=0（`scenarios: OK`）。全体の試験 rc=0（lib 2147 passed・server_startup 53 passed、`st24_` 75 本）。clippy rc=0。check-migrations rc=0 |

注:
- 全体の試験の 1 回目は rc=101 だった（`server_startup` の `st48_server_starts_with_fingerprint_warning`・`st51_bin_migrate_backup_failed_row` が `PoolTimedOut`）。私が複製で書き換え禁止の検査を同時に走らせ、DB の負荷が重なった回だった。`--test server_startup` だけを走らせ直すと 53 passed・rc=0。全体を単独で走らせ直しても rc=0（`.superpowers/sdd/logs/20261204-054616-ct.log`）。ST24 の不具合とはみなさない
- 8.1・9.1 の e2e の証跡（evidence.jsonl 06:16Z・06:37Z）は、Task 10 の直し（63a689246。commit は 2026-12-03T06:52:11Z）より前に取ったもの。今の HEAD で走らせ直して 70 passed
- 既にある移行 2 本（`202609120943_version_and_ledger.sql`・`202610300030_contract_version.sql`）に「印の列をもう持っているビューは作り直さない」守りを足している。`git ls-remote --tags origin 'v*'` は rc=0 で出力 0 行、手元にも `v*` のタグは無い。`tools/check-released-migrations.sh` は「配った印が 0 個」で rc=0。前例（ST50 の注記「配った印より前の版なので直してよい。ST48 Q1」）と同じ扱いなので、指摘にしない

## 手 1: 固定値の再計算

手 1: 該当なし（確かめた範囲: 差分のコード・試験・移行を `[0-9a-f]{32}|sha256|md5|hash_is|pinned` で grep した。実装の出力を写したハッシュや固定値の期待は無い。`sha256` は写真の原本の鍵として使う列名と JSON の鍵だけで、`media.rs:543,608,655` の `payload->>'sha256'` と同じ鍵を試験も使う）

## 手 2: ガードをわざと壊す

| 壊したもの | 実行 | 結果 |
|---|---|---|
| `migrations/202612030900_withhold_mark.sql` の台帳のトリガに `IF TG_OP = 'UPDATE' THEN RETURN NEW` を足す。時間帯のトリガから `AND OLD.released_at IS NULL` を消す（`git worktree add` で作った複製で。`env-init.sh` で別のポートと subnet を割り当てた） | `tools/check-immutable.sh` | rc=1。`NG owner から書き換えられた: UPDATE core.withhold_ledger …`・`NG 拒まれたのに印の台帳が変わっている`・`NG owner/app から書き換えられた: UPDATE core.withhold_span SET released_at = now()`。落ちた |
| M1 `withhold.rs` `release_post` の `if !req.confirmed` を `if false && …` にする | `cargo test -p ashiato-server st24_` | rc=101。`st24_api_release_without_confirmation_is_refused` が落ちた |
| M2 `web_session_only` の `Caller::WebSession => Ok(())` を `_ => Ok(())` にする | 同上 | rc=0。ただし router を通す `st24_api_*_with_api_token_is_forbidden` は 403 のまま通った。呼び出し元は 3 種類だけ（`web_session.rs:52-60` の `Caller`: WebSession・ApiToken・Satellite）。API の合言葉は `collector_scope.rs:6-24` の許可の一覧で先に 403 になり、衛星の資格情報は `lib.rs:1034-1036` の `authorize` が 403 を返す。つまりこの腕は二重の守りで、振る舞いは守られている。指摘にしない |
| M3 `mark_ingested` を常に何もしない形にする | 同上 | rc=101。`st24_span_arrival_*` など 4 本が落ちた |
| M4 `inherit_feeling_mark` を常に `Ok(false)` にする | 同上 | rc=101。`st24_feeling_later_write_on_a_withheld_day_is_marked` が落ちた |
| M5 `mark_rebuilt_stays` を常に何もしない形にする | 同上 | rc=101。`st24_span_split_stays_both_keep_the_mark` など 3 本が落ちた |
| M6 `stay_store.rs:1095` の書庫の `mark_arrivals` の範囲を空にする | 同上 | rc=101。`st24_span_archive_arrival_inside_the_span_is_marked` が落ちた |
| M7 `release_post` の 409 を 500 にする（本文の `WithheldByStay` はそのまま） | 同上 | **rc=0。75 本すべて緑のまま**（→ R1） |
| M8 `RecordMarks.tsx` の時刻順の 1 件のボタン（`record-withhold-button`）を 8×8 px にする | e2e `st24-withhold day-timeline day-feeling`（`WEB_PORT=5248`）・vitest | **e2e は 52 passed・rc=0、vitest は 528 passed のまま**（→ R5） |

M1〜M8 は作業ツリーで 1 つずつ壊し、試験の後に `git checkout` で戻した。毎回 `git status --porcelain` と `git diff` が、この `code.md` の変更以外は空に戻ったことを確かめた。M0（壊さない状態）は 75 passed・rc=0。
（1 回目の M1〜M6 は、私が DB を既定のポート 55432 で立て直していたため、どの変異でも同じ接続失敗で落ちた。これは無効として捨て、`tools/db.sh` で正しいポートに立て直してから全部を走らせ直した。M8 の 1 回目も、既定の 5180 を別の作業場所のサーバが使っていてログインが 401 になったので、`WEB_PORT` を変えて走らせ直した。上の表は走らせ直した結果）

## 手 3: Scenario と test の突き合わせ

`python3 scripts/check_scenarios.py . st24-withhold-from-satellites` は rc=0（`scenarios: OK`。全体の 3407 件のうち担保ありは 3406 件。人間の確認待ちの 1 件は device-collection のもので、ST24 のものではない）。
`[warn] spec に無い Scenario を指す印: $scenario（tools/check-immutable.d/202612030900_st24-withhold.sh）` が出る。これは関数の中の `echo "== Scenario: $scenario"` を印として読んだもの。この 4 本の名前には Rust の `st24_lock_` にも印があるので、担保は欠けていない。

抜き取って中身を読んだもの:
- `滞在の印の範囲は滞在を消す範囲と同じ`（withhold_tests.rs:1230）: 印の集合と、消した集合が等しいことを、本物の `deletion::erase` を通して比べている。主張どおり
- `印の台帳は書き出しに入らない` と `印のある記録も書き出しに出て、印の列を持つ`: 本物の書き出しの zip の `manifest.json`・`README.txt`・`events.jsonl` を読んでいる。主張どおり
- 404・401・403・400 の API の Scenario: `router(...).oneshot` を通している（withhold_tests.rs:644-668）。主張どおり
- `滞在の印で付いた位置は 1 件では外せない`: 関数の戻り値だけを見ていて、HTTP の 409 と応答の本文を見ていない → R1
- e2e: `全件が滞在の印ならまとめのボタンを出さない`（spec.ts:601 で `fold-withhold` が 0 個）と、滞在のボタンの 24 px（spec.ts:115-116）には assert がある

## 手 4: 本人の決定が test で固定されているか

`web/e2e/st24-withhold.spec.ts` で文言を grep した件数: 「この滞在とその時間の位置の印を外しますか。」1・「この 1 件の印を外しますか。」2・「この日の気分の印を外しますか。」1・「件の印を外しますか」4・「出さない（滞在の印）」4・「まとめて衛星に出さない」5・「衛星に出さないを外す」13・「やめる」9。どれも定数を import せず、文字そのもので比べている。
- **「この滞在の気分の印を外しますか。」だけは 0 件**（→ R2）
- **Q3 の「操作対象は 24×24px 以上」**: 測っているのは滞在のボタン（spec.ts:111-117）だけ。`day-timeline.spec.ts`・`day-feeling.spec.ts` の寸法の assert（`measure24` など）が測るのは、行・開く操作・行き先・「この滞在を消す」で、印のボタンは測っていない。1 件のボタンを 8 px にしても全部通った（M8 → R5）

## 手 5: tasks の `[x]` と実体

すべての `[x]` について、検証コマンドが実在し rc=0 になることを、上の表で確かめた。`cargo test <名前>` 型は、どれも `-- --list` の本数が下限以上ある（st24_migration_ 11/8・st24_api_ 18/18・st24_feeling_ 4/3・st24_stay_ 8/7・st24_span_ 17/17・st24_lock_ 6/6・st24_view_ 4/4・export_readme_fold_rule 1/1・st24_read_ 6/6・st24_ 75/69）。`--test <名前>` 型の検証は無い。
既にある試験の差分も読んだ（`deletion_tests.rs` の `pub(crate)`・`purge_tests.rs` の読み手の許可の一覧に 2 つ足したもの・`stay_tests.rs`・`day_records_tests.rs`・`feelings_read_tests.rs` の欄の追加・`media_migration_tests.rs` の down の順）。どれも期待値は変えておらず、組み立てを合わせたものだった。

## 手 6: 隙間

- 退避から D-01 を戻すと、退避の後に付けた印と台帳が消える（「捨てたものは戻らない」型。印が外れる側に転ぶ）→ R4（defer）
- 錠の順（印の錠・滞在の錠・行ロック）は、`rebuild_day_in`・`deletion.rs:146-163`・取り込みの `lib.rs:1845` がそろえていることを、読んで確かめた。並行を見る試験は `st24_feeling_concurrent_marks_on_one_target_do_not_deadlock` の 1 本だけ。取り込みと印の API の並行は走らせていないので、指摘にしない（見ていない範囲に書く）

## 手 7: 機械が承認した検証コマンドの訂正

手 7: 該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/st24-withhold-from-satellites` は `[]`・rc=0）

---

## R1. 409 `withheld_by_stay`（状態符号と `stays`）を観測する試験が無い。409 を 500 に変えても全部通る
- 成果物: crates/server/src/withhold.rs / crates/server/src/withhold_tests.rs / specs/data-sensitivity/spec.md
- 根拠: `withhold.rs` の `release_post` の `StatusCode::CONFLICT` を `StatusCode::INTERNAL_SERVER_ERROR` に変えて `cargo test -p ashiato-server st24_` を走らせると、rc=0（75 passed）。Scenario「滞在の印で付いた位置は 1 件では外せない」（spec.md:294-297）の THEN は「求めは 409 で断られ、応答に 10:00 から 11:00 の滞在の識別子があり」。ところが印の先の試験（withhold_tests.rs:1757-1771）は、`withhold::release` の戻り値 `Err(WithholdError::HeldByStay(stays))` を見るだけで、router を通していない。`grep -n "withheld_by_stay\|CONFLICT" crates/server/src/*_tests.rs` で ST24 の試験に当たる行は 0。e2e は、画面が外すボタンを出さない（D32）ので 409 を受けない。主張は HTTP の層、試験は関数の層にある
- kind: technical
- 提案: 既にある `Client::release`（withhold_tests.rs:688）を通して、状態符号 409・本文の `reason == "withheld_by_stay"`・`stays == [stay]` を assert する。今の関数の層の assert は残す
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R2. 滞在の気分の印を外す確認（「この滞在の気分の印を外しますか。」）と、滞在の気分を外す操作を見る試験が無い
- 成果物: web/src/DayView.tsx / web/src/messages.ts / web/e2e/st24-withhold.spec.ts / crates/server/src/withhold_tests.rs
- 根拠: `grep -rn "この滞在の気分の印\|withholdStayFeelingConfirm" web/src web/e2e` で当たるのは、`messages.ts` の定義と `DayView.tsx:734` の参照だけ。e2e も vitest も 0 件。browsing-views の spec.md:63 は <対象> を 4 つ定めている（滞在・1 件・その日の気分・滞在の気分）。このうち試験で文面を固定していないのは、滞在の気分だけ（手 4 の件数）。サーバの側でも、`st24_feeling_*` の 4 本（withhold_tests.rs:1034-1088）は紐づけ先がどれも `day` で、紐づけ先が滞在の気分を外す試験は無い。e2e の `滞在の気分に印を付けられる`（spec.ts:513）は付ける向きだけを見ていて、滞在の気分の「外す」を押す試験は無い。Q3 の決定（外すときだけ短く確認）のうち、滞在の気分の確認の文言は、変えても試験が落ちない
- kind: technical
- 提案: e2e に 1 本足す。滞在の気分の「衛星に出さないを外す」を押すと「この滞在の気分の印を外しますか。」が出て、やめると外れず、外すとその滞在の気分の記録の全部が印なしになることを見る。この操作には Scenario が無いので、browsing-views に Scenario を 1 本足すかどうかも上流で決める
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R3. PC の記録のうち離席・停止・除外の行と、携帯の取れていない行に、印の操作が無い。理由の注記も事実と違う
- 成果物: web/src/timeline.ts / web/src/RecordMarks.tsx / crates/server/src/day_records.rs / specs/browsing-views/spec.md / design.md D33
- 根拠: `npx vite-node` で `isMarkable` を種類ごとに呼んだ結果は、`foreground` `visit` `archive` が true、`away` `stopped` `excluded` `unavailable` `background` が false。false の行では `RecordMarkSlot` が null を返し、ボタンも文字も出さない（RecordMarks.tsx:127）。ところが `isMarkable` の注記には「取れていない時間の行には記録の識別子が無い」とあり、これは事実と違う。`/day/records` の 1 件 `DayRecord.id` は全種類で `Uuid`（day_records.rs:585）で、`away` `stopped` `excluded` は `c02-window` の記録そのもの（day_records.rs:226-250 の許可リスト。`sources: &["c02-window"]` は 227・235・243 行）。画面は `recordText`（timeline.ts:343-353）で、これらを時刻順の 1 件として出している。spec の browsing-views.md:36 は「時刻順の記録 1 件（PC のウィンドウ・…）」に操作を置くと書き、:37 の「画面に置かない」種類の列挙にもこれらは入っていない。design D33 も「`browsing-views`「1 日の画面から印を付けられる記録」は時刻順の記録 1 件の全部を言い、畳まれ方で分けていない」と書いている。Q2 の本人の答えは「1 日の画面の全部」
- kind: premise
- 提案: これらの行（PC の離席・停止・除外の件数、携帯の取れていない区間）にも印を付けられるようにするか、置かないなら理由を添えて spec の「画面に置かない」側に書くかを、上流で決める。どちらにしても、`isMarkable` の注記は事実に合わせて直す
- 処置: escalated

## R4. 退避から D-01 を戻すと、退避の後に付けた印と台帳が消える。担当の ST32 の Story の本文には書かれていない
- 成果物: docs/handoff/ST32.md / docs/stories/ST32.md / design.md D12
- 根拠: 印・台帳・時間帯は、どれも D-01 の中にある（移行 `202612030900_withhold_mark.sql`）。D12 と `docs/handoff/ST32.md:15-21` は、戻すと印の無い記録に戻ること（ST45 の後なら衛星へ出る）を ST32 の上流へ申し送っている。ところが `grep -n "ST24\|出さない\|印" docs/stories/ST32.md` で当たるのは、見出し「高リスクの印（機械）」の 1 行だけで、Story の本文には入っていない。ST32 にはまだ change が無い（`openspec/changes` にも archive にも無い）ので、申し送りが上流で読まれる経路は handoff のファイルだけになっている。handoff の本文で一緒に挙げている ST58（更新の手順が DB を戻す回）は、すでに archive 済み（`2026-11-18-st58-update-apply-rollback`）
- kind: defer
- 提案: ST32 の上流の始まりで、`docs/handoff/ST32.md` の ST24 の節を読むことを確かめる。今のうちに `docs/stories/ST32.md` へ 1 行入れておいてもよい。ST58 の回（退避を取ってから戻すまでの間に、印の口が開いているか）も、ST32 の上流で問うときに一緒に確かめる
- 処置: deferred ST32

## R5. 時刻順の 1 件・まとめ・気分の印のボタンの 24×24 px を測る試験が無い。8 px にしても全部通る
- 成果物: web/src/RecordMarks.tsx / web/src/DayFeeling.tsx / web/src/DayView.tsx / web/e2e/st24-withhold.spec.ts
- 根拠: deep.md Q3 の逐語は「操作対象は 24×24px 以上」で、印の操作の全体に掛かっている（browsing-views spec.md:59 は滞在のボタンについて書き、:66 は 1 件・気分に「同じ形のボタン」を置くと書く）。ST24 の e2e が寸法を測るのは、滞在のボタン（spec.ts:111-117）だけ。`day-timeline.spec.ts`・`day-feeling.spec.ts` の寸法の assert も、印のボタンは測っていない。`RecordMarks.tsx` の `record-withhold-button` の style を `width: 8, height: 8`（min も 8）に変え、e2e `st24-withhold day-timeline day-feeling` を走らせると 52 passed・rc=0、vitest も 528 passed のままだった。今は共通の `controlStyle`（surface.ts:52-53 の `MIN_TARGET_PX`）で 24 px が出ているが、それを固定している試験は無い
- kind: technical
- 提案: `st24-withhold.spec.ts` の 1 件・まとめ・その日の気分・滞在の気分のボタンを開いた状態で `boundingBox` を測り、幅と高さが 24 以上であることを assert する（滞在のボタンの試験と同じ形。定数を import せず 24 で比べる）
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）

## code-verify の結論
- 結論: 不一致（5 件。R1・R2・R3・R4・R5）。tasks の検証コマンドは 11 項目とも rc=0 で、申告の rc とは一致する。ずれは、試験が主張を固定していないもの（R1・R2・R5）、spec・Q2 と実装の範囲のずれ（R3）、ST32 への defer（R4）
- 確かめた範囲: tasks の全検証コマンドを実行した（サーバの全試験・`--list` の本数・clippy・check-migrations・check-immutable・check-openapi・tsc・vitest・e2e 6 ファイル 70 本・check_scenarios・check-released-migrations・origin のタグ）。壊した複製で、DB のトリガを壊すと check-immutable が落ちることを確かめた。印の配線と 400・403・409 の分岐を 7 通り、1 件のボタンの寸法を 1 通り壊した。Scenario の印の先は抜き取り（範囲・書き出し・API・409・e2e のまとめと 24 px）。本人の決定の文言を e2e で grep した。既存の試験の差分を読んだ。退避からの戻しと錠の順を読んだ
- 見ていない範囲: 88 本の Scenario のうち抜き取り以外の印の先の中身。取り込みと印の API の並行（deadlock・取り逃し）の実測。書庫の格納と印付けの間でプロセスが落ちたときの取り逃し。実機の Android・Windows の収集アプリを通した取り込み。ST58 の更新の手順で戻したときの印。まとめ・気分のボタンの寸法の変異（壊したのは 1 件のボタンだけ）

## security review（688a759..e689b95）

見た経路:
- `POST /records/withhold`・`/records/withhold/release`（lib.rs:4625-4626、`api_router` の中）→ `withhold::web_session_only`（withhold.rs:819-824）→ `authorize`（lib.rs:1029-1036。衛星は 403）→ `Caller::WebSession` 以外は 403、資格情報なしは 401（4）
- 同じ 2 つの口を衛星の資格情報で呼ぶ → `satellite_routes_tests::every_route_refuses_satellite` が `ApiDoc::openapi()` から口を列挙（docs/openapi.json:1475・1515 に両方あり）、`st42_routes_match_both_contracts_*` が lib.rs の route と契約の一致を見る（4）
- 本文の `id`・`user_id` → `target_row`（withhold.rs:76-103）は持ち主を行から決め、添えた `user_id` は照合だけ。他の利用者の記録は 404（4。`st24_api_other_users_record_is_not_found`）
- withhold.rs の `format!` で組む SQL（180・272-290・304・329・378・401・463-472・525・551 行）→ 差し込むのは定数（`MARK_SPAN`・`'s01-stay'`）とコードの別名・`stay_store` の SQL 片だけ。値はすべて `bind`（3）
- 取り込み（lib.rs:1843-1847・2095-2108）→ `mark_ingested`・`inherit_feeling_mark` は印を足すだけ。API の合言葉（収集アプリ・拾った端末）から印を外す・台帳を書き換える経路は無い（3）
- 移行 202612030900 → 台帳は UPDATE/DELETE/TRUNCATE をトリガで拒み、grants.sql で実行時の役割から UPDATE・DELETE を外す。時間帯は `released_at` を空→値以外拒む（2）
- 本文ごと消した後の `core.withhold_span`（start_at/end_at・stay_id が消えずに残る）→ 同じ時間帯は既存の `core.erasure_span` も持ち、記録の `event_time` も消さない（deletion.rs:1140-1153）ので、新しく残る私的データではない（3）
- 書き出し（export.rs:212-219・633-644）→ 記録の行に印の 2 列を足すだけ。台帳と時間帯の表は Exclude（2）
- 画面（web/src/withhold.ts・RecordMarks.tsx・DayView.tsx・DayFeeling.tsx）→ 同じ origin の `/api/...` へ fetch するだけ。`dangerouslySetInnerHTML`・`console.*`・保存域への書き込み・外部の送信先は差分に 0 件（2）
- cookie は `SameSite=Strict; HttpOnly; Secure`（web_session.rs:600）で、新しい POST の口を別サイトから cookie 付きで叩けない（2）
安全の決め手: 2 つの新しい口は必ず `web_session_only`（→ `authorize`）を通り、`Caller::WebSession` 以外を断る —— 確かさ 4。`scripts/quiet-run sec -- cargo test -p ashiato-server -- every_route_refuses_satellite st24_api_ st42_routes_` で 21 passed（`st24_api_withhold_without_login_is_unauthorized`・`st24_api_withhold_with_api_token_is_forbidden`・release の同じ 2 本・`every_route_refuses_satellite`・`st42_routes_match_both_contracts_health_and_version_catchers` を含む。ログ `.superpowers/sdd/logs/20261204-060551-sec.log`）
見ていない範囲: 印が衛星の読み出しで効くこと（読み出しの口はまだ `/me` だけで、記録を返す口は ST45。`docs/handoff/ST45.md`）。依存・待ち受けの変更は差分に無い。退避から戻すと印が消えること（R4 で defer 済み）

指摘なし

範囲外: なし

## /code-review（688a759..0524ad3）

見た: Claude Code の組み込みの `/code-review`（9 件）。写しは scripts/code_review_record.py

## R6. Releasing a stay can leave the stay still withheld, but the screen shows it as released. useMarkControl calls onChange(false) whenever the response is ok and never looks at `released`. The server returns released=0 when release_stay keeps the stay under another active span by moving it to 'user:span'. Fix: when the release count is 0, re-read the stay (or the day) and show what the server returns, the same way useRecordMarks already calls refresh().
- 成果物: web/src/MarkControl.tsx:29
- 根拠: Stay S is 'user:span' because it overlaps an absorbed stay's span. The user withholds S, so it becomes 'user' and gets its own span, then releases it. release_stay cuts only S's own span. The older span still covers S, so the server responds {released:0} and S keeps withheld_by='user:span'. The row-withheld tag disappears and the button reads 'withhold', but S is still withheld on the server.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）

## R7. Folded rows show a mark from any row in the group, but withhold and release act only on the representative id. Both FETCH_SQL (min over PARTITION BY content_hash) and fold_visits (same url and time from two PCs) merge marks across the folded rows. A duplicate visit or same-hash row from another PC therefore keeps no mark while the UI shows it withheld. A duplicate that carries a mark cannot be released at all. Fix: withhold and release every member of the folded group, or return the member ids so the UI can mark all of them.
- 成果物: crates/server/src/day_records.rs:511
- 根拠: The same visit arrives from PC-A and PC-B as two rows with different content_hash. The day view shows one record, and the user presses 'withhold', which marks only PC-A's id. PC-B's row has withheld_at NULL and is still exposed to satellites. In the reverse case, PC-B's row is 'user' and PC-A's has no mark. Release on PC-A returns 0, the refresh still shows the record withheld, and every later release returns 0, so the user cannot clear it.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）

## R8. After the user withholds or releases a stay, the open stay's record list keeps showing its old marks. onWithheld only updates withheldNow for the row and never re-reads the time-ordered records. On the server, spread_to_span/free_locations have changed the located records in the stay to or from 'user:span'. Fix: call refreshRecords() (or reset useRecordMarks) after a stay mark change succeeds.
- 成果物: web/src/DayView.tsx:737
- 根拠: The user opens a stay that contains a located archive item and presses the stay's 'withhold'. The server marks the item 'user:span', but the item still shows the plain 'withhold' button with no tag. Pressing it silently turns the item's mark into 'user'. When the user later releases the stay, items that were freed still show the 'withheld by stay' text until the page is reloaded.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）

## R9. A location record can stay 'user:span' with no way to release it. free_locations rebuilds LocationScope from the user's current criteria at release time, while the marks were placed under the criteria in force at withhold time. Fix: free 'user:span' rows by the span_id recorded in withhold_ledger rather than recomputing the scope, or free every 'user:span' row in [start,end] that no other active span covers, whatever its source.
- 成果物: crates/server/src/withhold.rs:374
- 根拠: Stay S is withheld while criteria include source X, so X's location rows become 'user:span'. Criteria then change to drop X, and the user releases S. free_locations no longer includes X in points/intervals, so those rows keep 'user:span' with no active span. A single-record release returns 409 withheld_by_stay with an empty stays list, and the UI shows only the 'withheld by stay' text with no button.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R10. Locking is inconsistent between withhold and erase/purge. Withholding a stay takes the withhold lock and the stay row lock, then runs a multi-row UPDATE over location rows in arbitrary order. Erase/purge (deletion.rs erase_using_action, purge_using_span_scope) take only the stay lock and also run multi-row UPDATEs over the same location rows. Neither path serializes against the other, so row-level deadlocks between the two bulk UPDATEs are possible. Fix: take withhold::lock_user in erase/purge after the stay lock, as rebuild_day_in and restore now do.
- 成果物: crates/server/src/withhold.rs:163
- 根拠: One user withholds stay A while erasing or purging stay B, and the location scopes of A and B overlap (an interval source spanning both). The two transactions update the shared location rows in different orders. Postgres detects the deadlock and aborts one of them, and the user gets a 500.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R11. Mark overrides on the screen can go stale. withheldNow (stays) and feelingNow (feelings, line 143) are never cleared when the day data or feelings are reloaded, and they take precedence over the server's withheld value. Fix: reset these maps when view/data or feelings reload (for example, key the state by reload generation).
- 成果物: web/src/DayView.tsx:237
- 根拠: The user withholds stay S, so withheldNow[S] becomes true. Later, a restore or purge triggers reload(), or a release elsewhere frees S on the server. The day list re-reads S with withheld=false, but the row still shows the withheld tag because the override wins.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）

## R12. The ledger can record the wrong span for released rows. release_stay calls free_locations once per cut span with the same [start,end]. The first call frees every row and logs it under the first span. Later calls do nothing, and the stay and absorbed rows are also logged under `first` only. Fix: call free_locations once, and record the actual covering span per row (or the list of cut spans).
- 成果物: crates/server/src/withhold.rs:460
- 根拠: A 'user:span' stay overlaps two active spans, P1 from stay A and P2 from stay B. Releasing it cuts both spans, but every freed location row is logged with span_id=P1, including rows that only P2 covered. The audit trail then attributes the release to the wrong span.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R13. core.event_folded gains withheld_at but not withheld_by, so the folded view cannot tell a 'user' mark from a 'user:span' mark. The Rust read path (FETCH_SQL) does expose withheld_by. Fix: add min(withheld_by) AS withheld_by after withheld_at so the folded view matches day_records.
- 成果物: migrations/202612030900_withhold_mark.sql:137
- 根拠: A satellite or reader built on event_folded needs to show whether a record was withheld by itself or by a stay (D32). It has to join back to core.event per row to find out, and the folded group may contain several rows with different marks.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）

## R14. Each located ingest now evaluates is_located_arrival twice. settle_arrival and mark_ingested each call it, and each call runs current_criteria. mark_ingested also takes the per-user withhold advisory lock even when no span exists. Fix: compute `located` once in ingest_request and pass it to both, and skip mark_arrivals when the user has no active withhold_span.
- 成果物: crates/server/src/stay_store.rs:1287
- 根拠: During a bulk upload of c01-location points, every insert runs an extra criteria query plus an advisory lock. All of one user's ingest transactions serialize on the withhold lock even though nothing is withheld.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1 —— `located` を 1 回だけ求めて 2 つに渡す。時間帯が無いときに錠を省く部分は採らない（錠を取らずに「時間帯が無い」と読むと、同時に付けた滞在の印と互いを見落とす。理由と根拠は settle の report）

---
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）

# ST24 code-verify（2 回目。HEAD daff32e1e。見た差分は e689b95..HEAD）

1 回目（上の R1〜R5）の後に、settle の直し（R1〜R14）と Task 11（Q5。R3 を本人に問うた答え「置く」）が入った。この回は 14 項目の検証コマンドを今の HEAD で走らせ直し、Task 11 を中心に壊して確かめた。R1〜R14 の直しが妥当かは settle_review の席が判定する。ここでは R1・R2・R5 の試験があることを抜き取りで確かめただけ。

## 申告と実測

申告: 14/14（1.1〜10.1 と 11.1・11.2・11.3 がすべて [x]）。

| 項目 | 検証コマンド（要旨） | 申告 | 実測（2026-12-04、HEAD daff32e1e） |
|---|---|---|---|
| 1.1 | `st24_migration_`（8 本以上）/ check-migrations / check-immutable / `export`（30 本以上） | PASS | 一致。全体の試験 rc=0 に含まれる。`--list` は 11/8・207/30。check-migrations rc=0。check-immutable rc=0（`20261204-095452-immutable.log`。最後の行は「書き換え禁止 OK」）。check-released-migrations rc=0 |
| 2.1 | `st24_api_`（18 本以上）/ check-openapi | PASS | 一致。全体の試験 rc=0。`--list` は 18/18。check-openapi rc=0（`20261204-095717-openapi.log`） |
| 2.2・3.1・4.1・5.1・6.1・7.1 | `st24_feeling_` / `st24_stay_` / `st24_span_` / `st24_lock_` / `st24_view_` / `st24_read_` と関連の試験 | PASS | 一致。全体の試験 rc=0 に含まれる（lib は 2155 passed・3 ignored、server_startup は 53 passed。ログ `20261204-091802-ct.log`）。`--list` は st24_feeling_ 4/3・feelings 122/10・st24_stay_ 8/7・deletion 34/20・st24_span_ 17/17・stay 238/20・st24_lock_ 6/6・st24_view_ 4/4・export_readme_fold_rule 1/1・st24_read_ 6/6 |
| 8.1 | e2e `st24-withhold` / e2e `day-erase st23-purge day-stays` / tsc+vitest / D10 の grep | PASS | 一致。st24-withhold は下の 11.2 の 1 回にまとめて走らせた。day-erase など 3 ファイルは 18 passed・rc=0。tsc+vitest は 528 passed・rc=0。D10 の grep は rc=0 |
| 9.1 | e2e `st24-withhold day-timeline day-feeling` / tsc+vitest | PASS | 一致。11.2 と同じコマンド |
| 10.1 | check_scenarios / 全体の試験 / clippy / check-migrations | PASS | 一致。check_scenarios rc=0（`scenarios: OK`）。clippy rc=0。`st24_` の `--list` は 83/69 |
| 11.1 | `cargo test st24_` と、`st24_away_pair_` が 3 本以上・`st24_` が 83 本以上 | PASS | 一致。`--list` は `st24_away_pair_` が 3 本、`st24_` が 83 本（下限ちょうど）。ただし 3 本はどれも端末を 1 つしか使わない → R15 |
| 11.2 | e2e `st24-withhold day-timeline day-feeling` / tsc+vitest | PASS | 一致。61 passed・rc=0（`20261204-092541-e2e.log`）。vitest は 528 passed |
| 11.3 | check_scenarios / `cargo test -p ashiato-server` 全体と `st24_`（83 本以上）/ clippy | PASS | 一致。全体の試験 rc=0（上の 2155 passed・53 passed）。clippy rc=0（`20261204-092522-clippy.log`） |

## 手 1: 固定値の再計算

手 1: 該当なし（確かめた範囲: `git diff e689b95c5 HEAD -- crates web migrations` で足された行を `[0-9a-f]{32}|sha256|md5|hash_is|pinned` で grep して 0 件）

## 手 2: ガードをわざと壊す（Task 11）

| 壊したもの | 実行 | 結果 |
|---|---|---|
| M1 `withhold.rs:669` の `companions` で、離席の対（`idle_pair`）を空にする | `cargo test -p ashiato-server st24_` | rc=101。`st24_away_pair_marking_the_leave_marks_the_enter_too`・`st24_away_pair_releasing_clears_both` の 2 本が落ちた |
| M2 `inherit_idle_pair_mark` を、何もせず `Ok(false)` を返す形にする | 同上 | rc=101。`st24_away_pair_a_leave_arriving_later_inherits_the_mark` が落ちた |
| M3 対を探す鍵から端末を外す（`withhold.rs:649` の `o.device_id IS NOT DISTINCT FROM r.device_id` と `:946` の同じ条件を `true` にする） | 同上 / e2e `st24-withhold day-timeline day-feeling` | **cargo は rc=0（lib 83 passed。`20261204-093036-ct.log`）、e2e も 61 passed・rc=0（`20261204-094228-e2e.log`）**（→ R15） |
| M4 後から届いた離席の記録が、対の印の有無に関わらず印を持つようにする（`withhold.rs:951` の `AND o.withheld_by = 'user'` を `AND true` にする） | 同上 / e2e `st24-withhold` | cargo は rc=0（lib 83 passed。`20261204-093114-ct.log`）。e2e は rc=1 で 2 failed（「…押すと、確認なしに印が付く」「滞在に印を付けた時間の中の離席の行には印が無く…」。印の無い対が一緒に届いて、押す前から印があった）。振る舞いは e2e（11.2）が守っている。11.1 の検証コマンド（cargo だけ）では捕まらないことだけ書いておく |
| M5 `timeline.ts` の `isMarkable` から `excluded` を外す | e2e `st24-withhold` | rc=1、2 failed（4 つの行を付ける試験と、外す試験）。Q5 の「置く」は固定されている |

M1〜M5 は作業ツリーで 1 つずつ壊し、走らせた後に `git checkout -- <file>` で戻した。毎回 `git status --porcelain` が空に戻ったことを確かめた。

## 手 3: Scenario と test の突き合わせ

`python3 scripts/check_scenarios.py . st24-withhold-from-satellites` は rc=0（`scenarios: OK`）。出た `[warn]` 3 件は、どれも ST24 の外のファイル（`tools/release/version.sh`・`tools/st12_delta_diff.py`・`web/src/__tests__/satellites.test.tsx`）のもの。
Task 11 で足した 7 本の Scenario について、印の先を全部読んだ:
- data-sensitivity の 3 本（withhold_tests.rs:2594-2677）: 付けると対の両方に `user`・台帳は記録ごとに 1 行・件数 1・外すと両方が外れる・後から届いた戻った記録は取り込み API（`send_one`）を通して印を持つ、を assert している。主張どおり。ただし「同じ端末」の部分は、どの試験にも端末が 1 つしか無い → R15。「離席の行は印ありと示される」は `read_day` → `DayRecord::from` を読み、HTTP の `/day/records` は通していない。R1 と同じ型だが、壊して確かめてはいないので指摘にしない
- browsing-views の 4 本（st24-withhold.spec.ts:843-916）: 4 つの行ごとに、確認が出ない・文字「出さない」・ボタンの文字・24 px・サーバの印、を別々の assert にしている。外す確認の文と「外す」「やめる」、滞在の印の時間の中の離席の行に印が無い・「出さない（滞在の印）」が出ない・押すと確認なしに付く、も別々に見ている。主張どおり
- 1 回目の R1・R2・R5 は抜き取りで見た: HTTP の 409 と `withheld_by_stay`（withhold_tests.rs:1788-1790）、「この滞在の気分の印を外しますか。」（spec.ts:695-718）、4 種類のボタンの 24 px（spec.ts:729-743）の試験がある

## 手 4: 本人の決定が test で固定されているか

Q5「置く（ほかの 1 件と同じボタンと確認）」: e2e は 4 つの行それぞれで「出さない」「出さないを外す」「この 1 件の印を外しますか。」を文字そのもので比べている（定数は import していない）。`isMarkable` から 1 種類を外すと落ちた（M5）。Q1〜Q4 の文言の固定は 1 回目の手 4 で見た。そのときの R2・R5 の穴は、上の抜き取りで埋まっていた。
1 日の一覧の取れていない時間の行（`row-gap`）に印の操作を置かないこと（D36。仮で、本人の決定ではない）を見る試験は、見た範囲には無い（`row-gap` を参照する e2e は `web/e2e` 全体で 0 件、`st24-withhold.spec.ts` の `gap-|data-kind` も 0 件。ほかの選び方の e2e は見ていない）。本人の決定ではないので、この手の対象外とする。

## 手 5: tasks の `[x]` と実体

11.1〜11.3 の検証コマンドは実在し、rc=0。`cargo test <名前>` 型の本数は、tasks.md に書かれた全部の接頭辞を `-- --list` で数え、どれも下限以上だった（上の表）。11.1 の `st24_away_pair_` は 3/3、`st24_` は 83/83 で、どちらも下限ちょうど。11.1 の試験の名前・3 本の Scenario の印は tasks のとおり。11.2 の偽データは、試験の中から取り込み API で置いている（tasks が許した 2 つの置き方の一方）。`--test <名前>` 型の検証は無い。

## 手 6: 隙間

- 対の作り方を収集アプリと突き合わせた（`crates/collector-windows/src/engine.rs:547-577` の `enter_record(since)`・`leave_record(since, resumed)`。理由が入れ替わったときは `leave(away.since)` の後に `enter(obs.at)`（:342-349）、再起動のときは前の `away.since` の `leave`（:265-268））。どの経路でも、1 つの離席の「離席した」と「戻った」は同じ `since` を持つ。続く 2 つの離席が同じ `since` を持つ経路は見つからなかった
- 「戻った」が先に届いてから「離席した」が届く順でも、`inherit_idle_pair_mark` は `enter` / `leave` のどちらにも効く（`withhold.rs:929-936`）。新しい記録を書くのは取り込み口 1 つだけ（`lib.rs:1940`・`:1952`。`stay_store.rs:1433` は `insert_stay` で、`origin = 'derived'` の滞在の行だけを書く）で、印の段（`lib.rs:2106-2124`）を通らずに `c02-window` を入れる経路は無い
- 退避から D-01 を戻すと印が消える件は、1 回目の R4（ST32 へ defer 済み）のまま。新しい「捨てたものは戻らない」型は見つからなかった

## 手 7: 機械が承認した検証コマンドの訂正

手 7: 該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/st24-withhold-from-satellites` は `[]`）

## R15. 離席の対を「同じ端末」に限る条件を、どの試験も固定していない。条件を消しても cargo と e2e が全部通る
- 成果物: crates/server/src/withhold.rs / crates/server/src/withhold_tests.rs / specs/data-sensitivity/spec.md
- 根拠: `withhold.rs:649`（`idle_pair`）と `:946`（`inherit_idle_pair_mark`）の `o.device_id IS NOT DISTINCT FROM …` を `true` にして `cargo test -p ashiato-server st24_` を走らせると、rc=0（lib 83 passed）。e2e `st24-withhold day-timeline day-feeling` も 61 passed・rc=0。Requirement「離席の記録は、離席した記録と戻った記録の対で印を持つ」は 3 か所すべてで「同じ端末」と書いている。ところが `st24_away_pair_*` の 3 本（withhold_tests.rs:2596-2677）は端末を 1 つしか使わず、e2e の `makeBlankDay` も PC が 1 台だけ。条件が無くなると、2 台の PC が同じ時刻に離席したとき、片方を外すともう片方の 1 件の印も一緒に外れる（印が外れる側に転ぶ）。付ける側も、別の PC の記録に印が付く
- kind: technical
- 提案: `st24_away_pair_` に 1 本足す。同じ `event_time` で別の `device_id` の離席の対を置き、(a) 一方の端末の対に付けても、もう一方の端末の記録には付かない、(b) 両方に付けてから一方を外しても、もう一方は `user` のまま、(c) 別の端末の印のある「離席した」記録と同じ時刻の「戻った」記録が届いても、印を持たない、を assert する
- 処置: fixed 11.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## code-verify の結論
- 結論: 不一致（1 件。R15）。14 項目の検証コマンドは今の HEAD でどれも rc=0 で、申告の rc とは一致する。ずれは、spec の「同じ端末」をどの試験も固定していないこと（R15）
- 確かめた範囲: tasks の全検証コマンドを走らせ直した（全体の試験 2155+53・tasks.md の全接頭辞の `--list` の本数・clippy・check-migrations・check-immutable・check-released-migrations・check-openapi・check_scenarios・tsc・vitest 528・e2e 61 本と 18 本・D10 の grep）。Task 11 の守りを 5 通り壊した（離席の対・後から届く・端末の鍵・印の有無の条件・isMarkable）。Task 11 の 7 本の Scenario の印の先を全部読んだ。対の作り方を収集アプリの engine.rs と突き合わせた。R1・R2・R5 の試験があることを抜き取りで確かめた
- 見ていない範囲: R1〜R14 の直しが妥当か（settle_review の席の判定）。HTTP の `/day/records` を通した離席の行の印の読み出し（関数の層だけ読んだ）。1 日の一覧の取れていない時間の行に印の操作が無いこと（D36）の画面での確かめ。実機の Windows の収集アプリから届く離席の対。取り込みと印の API の並行の実測

## security review（688a759..c15b5b0）

見た経路:
- `POST /records/withhold`・`/records/withhold/release` → `access_log::middleware`（衛星は 403・合言葉なしは 401）→ `web_session_only`（`withhold.rs:1004`。`Caller::WebSession` 以外は 403）→ `target_row` が持ち主を記録の行から決め、添えた `user_id` は照合だけ（`withhold.rs:100`）（4）
- 印を外す（`withheld_at = NULL`）SQL は `withhold.rs:412`・`:513`・`:863` の 3 か所だけで、どれも `release`（`:789`）の下。`release` の呼び手は `release_post` だけ（`grep withhold::` の結果）。取り込み・作り直し・消去は印を付けるか錠を取るだけ（3）
- 取り込み（API の合言葉）→ `ingest_request` → `mark_ingested` / `inherit_idle_pair_mark` / `inherit_feeling_mark`（`lib.rs:2089-2124`）。届いた値は bind だけで、`format!` に入るのは定数（`MARK_SPAN`）・別名・`stay_store` の SQL 片だけ（`withhold.rs:180`・`:304`・`:329`）（3）
- 1 日の読み出し・`/stays/detail` → 応答に `withheld` / `withheld_by` を足すだけ。本文の欄は増えない（`lib.rs:3295-3298`）（2）
- 移行 → `core.withhold_ledger`（`event_id`・`logical_source`・印・時間帯の id。本文を持たない）と `core.withhold_span`（滞在の始まり・終わり。削除を `grants.sql` と trigger で断る）。本文ごと消した滞在の時間は既存の `core.erasure_span`（`202610240500_record_purge.sql:28`）が既に残しているので、新しく残る私的データは無い（3）
- 画面 → `web/src/withhold.ts` は同じ origin の `fetch` の JSON。cookie は `SameSite=Strict`（`web_session.rs:600`）。`innerHTML` などの追加は 0 件（2）
- 衛星向けの口 → まだ記録を返さない（`access_log.rs:171` の注記）。印を効かせるのは ST45 で、この差分で印を無視して記録を出す口は増えていない（2）
安全の決め手: 印を外せる経路は `release` 1 つで、その入口 `release_post` は必ず `web_session_only` を通る —— 確かさ 4。`tools/verify-env.sh` の後に `scripts/quiet-run sec -- cargo test -p ashiato-server --lib -- st24_api_ every_route_refuses_satellite` を走らせ、rc=0・19 passed（ログ `.superpowers/sdd/logs/20261204-095953-sec.log`）。ログインなしは 401、API の合言葉は 403（`st24_api_withhold_with_api_token_is_forbidden`・`st24_api_release_with_api_token_is_forbidden`）、衛星の資格情報は openapi の全部の口で 403（`every_route_refuses_satellite`。`docs/openapi.json:1475`・`:1515` に新しい 2 本が載っている）。外す SQL が 3 か所だけであることは grep で確かめた（3）
見ていない範囲: 書き出し（`export.rs`）の印の列の中身。e2e の偽データの置き方（既存の開発用の合言葉の既定値をそのまま使っている。新しい秘密は無い）。依存の追加は無い（`Cargo.toml`・`package.json`・gradle の差分 0）

指摘なし

## /code-review（688a759..f7fdf4c）

見た: Claude Code の組み込みの `/code-review`（5 件）。写しは scripts/code_review_record.py

## R16. Saving a withhold mark and running the archive late-arrival sweep at the same time can deadlock, and one of them fails with a 500. `mark_archive_arrivals` takes the stay lock, then `mark_late_arrivals` updates location rows (`mark_late` / `purge_late_body` hold row locks), and only then does `withhold::mark_arrivals` take the withhold lock. That is stay lock → row lock → withhold lock, which breaks the stated order (stay lock → withhold lock → row lock) that `rebuild_day_in`, `erase` and `restore` follow. Fix: call `crate::withhold::lock_user(&mut tx, user)` right after `lock(&mut tx, user)`, before `mark_late_arrivals`.
- 成果物: crates/server/src/stay_store.rs:1095
- 根拠: Transaction A, the withhold API (`withhold` on a stay → `spread_to_span` → `mark_locations`), holds the withhold lock and runs UPDATE on archive location rows in the stay's time. Transaction B, `mark_archive_arrivals` for the same user, holds the stay lock, has already written `user:late` on one of those archive location rows with `mark_late`, and is waiting for the withhold lock inside `mark_arrivals`. A waits for B's row lock and B waits for A's withhold lock, so PostgreSQL detects a deadlock and aborts one of them. Either the withhold request returns 500, or the late-arrival marks and withhold marks for the archive import roll back.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）

## R17. During a bulk release on a folded row, results that come back after a re-read are thrown away, so the screen still shows records as withheld after their marks were removed. `setMarks` holds the `loaded` value from the render that created `many`. Once `apply` calls `refresh()` partway through the loop, `loaded` becomes a new object, so later `setMarks` calls write a stale `of` and `held.of === loaded` is false. Fix: keep `loaded` in a ref and compare against the latest value, or re-read the records once after the loop ends, not partway through.
- 成果物: web/src/RecordMarks.tsx:583
- 根拠: A folded run has 3 records with `user`. The first record falls inside an active span, so release turns it into `user:span` and the API answers `released: 0`. `refresh()` re-reads the records (records 2 and 3 still read as `user`), which produces a new `loaded`. Records 2 and 3 then return `released: 1`, but `setMarks` saves them under the old `of`, so the render discards them. The screen keeps showing "出さない" and the "出さないを外す" button on records 2 and 3, even though the server has removed their marks.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）

## R18. Removing a `user` mark and receiving a new record judge the same record by different rules. `kept_by_span` passes `in_withheld_time_sql("e", false)` and so ignores marked stays. `mark_arrivals` passes `true`, so a record that falls within the time of a marked stay also gets `user:span`. When only `user` is removed from a record that is inside the time of a stay marked through a rebuild, but outside any active span, the record loses its mark entirely, while a new record at the same time is marked. Fix: use the same `with_stays` setting in both, or record the reason for the difference as a design decision.
- 成果物: crates/server/src/withhold.rs:593
- 根拠: A rebuild merges stays into a `user:span` stay that extends past its span. After that, a location record within the extended part, outside the span, gets its own `user` mark and then has it removed. `kept_by_span` returns false, so `withheld_at` becomes NULL and the record can be handed to satellites. A record arriving afterwards at the same time is marked by `mark_arrivals`, so the outcome is not consistent.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R19. Asking to remove the mark on a folded record can quietly return `released: 0` with nothing changed, when it should return 409 `withheld_by_stay`. The check only looks at whether the representative row is `user:span`. It does not cover an unmarked representative row whose companions (same `content_hash` / the idle pair) are all `user:span`. Fix: decide whether to return `HeldByStay` from the marks of the whole group, for example `own_marked.is_empty() && group.iter().any(|(_, m)| m.as_deref() == Some(MARK_SPAN))`.
- 成果物: crates/server/src/withhold.rs:812
- 根拠: Two rows share a `content_hash`. One of them was deleted and later restored, so only that row has `user:span`. The read-out (`min` over the window) shows the representative row as `user:span`. When a release is sent for the representative id, `own_marked` is empty and the representative's own `withheld_by` is None, so the response is 200 `released: 0` with nothing changed. The caller cannot get the stay ids that hold the mark.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R20. Every new record now triggers an extra criteria lookup (`is_located_arrival` → `current_criteria`), even when the in-transaction settle (`Settle::InTx`) does not run. Every new location record also takes the withhold lock and runs an extra `item_sources` query in `mark_arrivals`. Before this change the lookup only ran inside `settle_arrival`. Fix: compute `located` only when `settle == Settle::InTx` or when there may be an active span, or cache `item_sources`.
- 成果物: crates/server/src/lib.rs:2089
- 根拠: During a bulk archive import (`Settle` other than InTx), every row runs the criteria lookup, the `item_sources` query and the withhold lock. That adds round trips per row, and the withhold API waits on the import transactions holding the lock.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1 —— 書庫の格納（`Settle::Later`）では基準を読まず 1 件ごとの印も付けない（格納の直後の `mark_archive_arrivals` が同じ判定でまとめて付ける。D20（仮））。取り込み API の 1 件では `item_sources` の照会を省く。位置の取り込みで印の錠を取るのは残す（R14 の処置のとおり、錠を省くと同時に付けた滞在の印と互いを見落とす）。re-review 2 の指摘（`inherit_fold_mark` が書庫の格納でも 1 件ごとに印の錠と `fold_group` を取る）も直した: lib.rs の呼び出しを `settle == Settle::InTx` のときだけにし、書庫の分は `mark_archive_arrivals` が錠を 1 回取って `withhold::inherit_fold_marks` でまとめて継ぐ（格納の結果の DB の行で指す。D38（仮）に追記。R28 と同じ直し）。試験 `st24_settle_archive_store_inherits_fold_mark_in_the_sweep_without_per_row_lock`（印の錠を握ったまま `store_one` が待たずに返る・見回りで継ぐ）
- 判定: ADDRESSED（re-review 1 @d718baab83fc8c1362d42c4e83e39392b977e473）
- 判定: NOT ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）: withhold.rs:574〜 の inherit_fold_mark が、滞在以外の取り込みのたびに lock_user と fold_group（FOR UPDATE）を取る。lib.rs:2118〜 の呼び出しは row.is_some() だけが条件で、Settle::Later（書庫の格納）も含む。R20 が省いた行ごとの印の錠と照会が戻った。inherit_idle_pair_mark は対象外の記録で早期に抜ける（withhold.rs:966〜975）が、こちらは抜けない。
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## final review（688a759..03daf35）

申し送り「st17-daily-feeling R18 — 主観の既定の感度はコードの分岐で持っている」（docs/handoff/ST24.md）は対応済み。主観の錠（`core.reject_feeling_rewrite()`、migrations/202610231200_event_end_time.sql:279〜）は、凍結する列を 1 列ずつ拒む形で、印の 2 列は対象に入っていない。試験は `st24_lock_feeling_mark_passes`（crates/server/src/withhold_tests.rs:2041）で、付け外しが通ることと、凍結した列が引き続き拒まれることを見ている。指摘にはしない。

## R21. 吸収された滞在の気分が混ざると、滞在の気分の印が一部の記録にしか付かない。画面は全部に付いたと出す
- 成果物: web/src/DayFeeling.tsx:83 / web/src/DayFeeling.tsx:94 / crates/server/src/withhold.rs:754 / crates/server/src/withhold.rs:855 / crates/server/src/withhold.rs:899 / crates/server/src/withhold_tests.rs
- 根拠: 画面の「滞在の気分」の箱には、吸収をたどった先の生きている滞在の気分に加えて、吸収された元の滞在の気分も入る（crates/server/src/feelings.rs:713 `resolve_stay`、Scenario「吸収された滞在の気分は吸収先の行に出る」）。`stayFeelingMark` はその箱でいちばん新しい 1 件の id を送り、サーバはその 1 件の `payload.target.stay`（元の滞在 id）と同じ気分にしか付け外ししない（withhold.rs:754〜 の UPDATE、:855 付近の release の気分の枝）。紐づけ先が違う気分は印なしで残るのに、画面は `records.some(withheld)` と `setFeelingMark` で「出さない」と出す。外すときも紐づけ先が違う側の `'user'` が残り、同じ id で何度外しても件数 0 のままで、画面からは外せない。後から吸収先に書いた気分も、元の滞在の印を継がない（:899 `inherit_feeling_mark`）。Scenario「滞在の気分に印を付けられる」（browsing-views）の THEN「その滞在の気分の記録の全部に印が付き」に反し、緩い側に転ぶ。data-sensitivity の要件は「同じ紐づけ先」とだけ書いていて、吸収のときに元の滞在と吸収先のどちらを紐づけ先とみなすかを決めていない（計画の穴でもある）。サーバの試験は日の気分だけを見ている。コードを読んで確かめた。実行はしていない
- kind: technical
- 提案: (a) 付け外しと継承で、吸収をたどった先の滞在が同じ気分を全部対象にする。または (b) 画面が、紐づけ先ごとの代表の id を全部送る。どちらにしても決定を design に書き、吸収をまたぐ気分の試験を 1 本足す
- 処置: fixed D37 仮 —— (a) を採った。滞在の気分の紐づけ先を、画面が同じ行に出す滞在の全部（吸収をたどった先の生きている滞在と、そこへ吸収された滞在。`feelings::stay_family`。吸収のたどり方は読み出しと同じ `absorb_chain` を共有）とし、付ける・外す・後から書いた気分の継承（`withhold.rs` の `feeling_keys`）で同じに扱う。画面の欄は記録の全部に印があるときだけ「出さない」と出す（印の後に別の滞在が吸収されて印の無い気分が入ったときに、付いたと出さない）。design D37（仮）・`data-sensitivity` の Requirement の文と Scenario「吸収された滞在の気分も、吸収先の滞在の気分と一緒に印を持ち、一緒に外れる」を足した
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R22. 畳まれる仲間（もう 1 台の PC の同じ訪問・同じ content_hash の行）が印の後に届くと、印を持たない
- 成果物: crates/server/src/lib.rs:2108 / crates/server/src/withhold.rs:613 / crates/server/src/withhold_tests.rs
- 根拠: 取り込みで印を継ぐのは、時間帯の位置・離席の対・気分の 3 つだけ（lib.rs:2108〜2124）。`fold_group`（withhold.rs:613）は操作した時点にある行にしか付けない。PC-A の訪問に印を付けた後で PC-B の同じ訪問（時刻と URL が同じ）が届くと、新しい行は印なしで入る。それでも読み出しは `fold_visits` の `merge_withheld`、または `FETCH_SQL` の `min()` で、畳んだ行を「出さない」と出す。`core.event_folded` は content_hash でしか畳まないので、訪問を畳む型の新しい行（端末が違えばハッシュも違いうる）はビューでも印なしになる。R7 で直した食い違い（画面は印あり、行は印なし）が、遅れて届いた側で再び起きる。`st24_settle_release_clears_a_mark_held_by_another_folded_row`（withhold_tests.rs:2444）はこの状態を UPDATE で手作りしており、自然に起きる経路があるのに、印を継ぐ段が無い。離席の対には、同じ理由で D35「後から届いた対は印を継ぐ」を置いている。コードを読んで確かめた。実行はしていない
- kind: technical
- 提案: `inherit_idle_pair_mark` と同じ形の段を足す。新しい行に `fold_group` と同じ条件の仲間があり、その中に `'user'` があれば、保存と同じまとまりで `'user'` を付けて台帳に積む。後から届く場合の試験を 1 本足す。「付けない」と決めるなら、design に決定として書き、docs/handoff/ST45.md に「行ごとに読むと漏れる」と申し送る
- 処置: fixed D38 —— 提案のとおり `inherit_idle_pair_mark` と同じ形の `inherit_fold_mark` を足し、取り込み口が保存と同じまとまりで呼ぶ。`fold_group` と同じ条件の仲間に `'user'` があれば、新しい行に `'user'` を付けて台帳に積む。design D38（仮）・docs/handoff/ST45.md に書いた
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R23. 外すのに失敗した後で確認を閉じても、失敗の文言が残る
- 成果物: web/src/MarkControl.tsx:46 / web/src/RecordMarks.tsx
- 根拠: `cancel` が `failed` を消さない。`RecordMarks` の「やめる」も同じ（Task 8 F3 が HEAD でも残っている）
- kind: technical
- 提案: 確認を閉じるときに `failed` も消す
- 処置: fixed 9.1 —— `useMarkControl` の `cancel` と、`useRecordMarks` に足した `cancel`（1 件と畳んだ行の「やめる」）が、確認を閉じるときに `failed` も消す
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）

## R24. 滞在の終わりの式を手で書いていて、同じファイルの `stay_end_sql` を使っていない
- 成果物: crates/server/src/withhold.rs:277
- 根拠: Task 4 F2 が HEAD でも残っている。滞在の終わりの定義を変えると、2 か所がずれる
- kind: technical
- 提案: `stay_end_sql` を使う
- 処置: fixed 4.1 —— `in_withheld_time_sql` の滞在の終わりを `stay_end_sql("st")` にした（`purge_range_reader_allowlist` の許可の一覧から、ST24 が足した `withhold.rs:in_withheld_time_sql` を外した）
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R25. `isDayRecords` が `withheld` / `withheld_by` の型を検査しない
- 成果物: web/src/timeline.ts:244
- 根拠: 想定外の文字列が `WithheldBy` 型のまま素通りする（Task 7 F3 が HEAD でも残っている）
- kind: technical
- 提案: 型の守りで `withheld` は真偽、`withheld_by` は null か既知の値であることを確かめる
- 処置: fixed 7.1 —— `isDayRecords` に `withheldOk` を足し、`withheld` は無いか真偽、`withheld_by` は無いか null か `user` / `user:span` であることを確かめる
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）

## R26. 既にある試験に ST24 の down の先当てを足したのに、agreed-test-changes.md に載っていない
- 成果物: crates/server/src/media_migration_tests.rs / openspec/changes/st24-withhold-from-satellites/agreed-test-changes.md
- 根拠: `st09_mig_down_drops_when_empty_and_keeps_tables_with_rows` に ST24 の down を先に当てる手順を足した。期待は変わらないが、既存の試験を変えたことの記録が抜けている
- kind: technical
- 提案: agreed-test-changes.md に 1 行足す
- 処置: fixed 1.1 —— agreed-test-changes.md に、試験 `st09_mig_down_drops_when_empty_and_keeps_tables_with_rows`（Scenario の印は無い）の 1 行を足した
- 判定: ADDRESSED（re-review 2 @b74c8074e56f7712d173884884fbc72d4841d44a）

## R27. `core.media_original_withheld` が論理ソースで絞らず、索引も無い
- 成果物: migrations/（ST24 の移行のうち `core.media_original_withheld` を作る版）
- 根拠: Task 1 F2 が HEAD でも残っている。厳しい側に倒れるので漏れは無いが、行数が増えると遅くなる
- kind: defer
- 提案: ST45 で読み方を決めるときに直す。docs/handoff/ST45.md に申し送る
- 処置: followup ST45 —— docs/handoff/ST45.md に「st24-withhold-from-satellites review/code.md R27」の節を足した（門がこのビューを引くと決めたら、論理ソースの絞りと式の索引を新しい移行で足す。今はどの読み出しもこのビューを引かない）

## settle_review（re-review 2 @b74c807）: 処置の直しが新しく壊したもの

## R28. `inherit_fold_mark` が滞在以外のすべての取り込み（書庫の格納 `Settle::Later` を含む）で、利用者ごとの印の錠と `fold_group` の照会（`content_hash` 結合・`FOR UPDATE`）を取る。一括取り込みでは行ごとに錠を取るので、印の API の待ちが増える。R20 が省いた経路に費用が戻る。`inherit_idle_pair_mark` のように対象でなければ早期に抜けるか、`Settle::InTx` のときだけ呼ぶか、錠なしの先読みで仲間に `user` があるときだけ錠を取る形にする。
- 成果物: crates/server/src/withhold.rs
- 根拠: crates/server/src/withhold.rs:574（re-review 2 の New Breakage。Important）
- kind: technical
- 処置: fixed D38 —— `inherit_fold_mark` は 1 件ずつ保存する取り込み（`Settle::InTx`）だけが呼ぶ（lib.rs）。書庫の格納（`Settle::Later`）は 1 件ごとに錠も `fold_group` も取らず、格納の直後の書庫の見回り（`stay_store::mark_archive_arrivals`）が印の錠を 1 回取り、`withhold::inherit_fold_marks`（`fold_group` と同じ 2 つの畳み方を共有の SQL 断片 `folded_by_hash_sql` / `folded_visit_sql` で持つ 1 本の UPDATE）でまとめて継ぐ。位置の無い書庫でも継ぐ（滞在の錠は取らない。R78 の試験はそのまま通る）。継ぐ行は格納の結果（`StoreOutcome::row_id`。入れた行も重複だった既存の行も）で指す —— 書庫の要求の識別子は読みごとに `new_v4()` で作り直すので、見回りが落ちて読み直した周では重複の行を指さず、印を継げなくなる（`mark_archive_arrivals` に `rows` を足し、`archive/worker.rs` の 2 か所が格納の結果から渡す）。格納は commit 済みなので、見回りの前に仲間へ付けた印はその求めの `fold_group` がこの行も見て付ける —— 錠を省いた 1 件ごとの先読みは、同時の付け外しと互いを見落とすので採らない。D38（仮）に置き場を追記。試験 `st24_settle_archive_store_inherits_fold_mark_in_the_sweep_without_per_row_lock`（格納は錠を待たない・見回りを飛ばして読み直した周の重複の行でも継ぐ。lib.rs の条件を外すと「書庫の格納が印の錠を待った」、見回りが要求の識別子で指すと「同じ訪問は継ぐ（読み直しでも）」で落ちることを確かめた）
- 判定: ADDRESSED（re-review 3 @9e2b41d8766552eac7a147d8d81c0d1b133b4aa9）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## final review 2 回目（688a759..c368c9e）

申し送り「st17-daily-feeling R18 — 主観の既定の感度はコードの分岐で持っている」（docs/handoff/ST24.md）は、1 回目の final review で対応済みと判断した。開始時より後に増えた項目は無い。今回は 03daf35..HEAD の直しを全部読み、枝の全体は withhold.rs・取り込みの後段・書庫の見回り・画面の印の部品を読み直した。deletion.rs・day_records.rs の差分、DayView.tsx の本文、.down.sql の全体は読み直していない。結論はすべてコードを読んで出したもので、試験は走らせていない。

## R29. 最後のコードの木で、サーバの試験全体が緑になった証跡が無い。最後に全体を走らせたときは、直しが触った書庫の経路の試験が 1 本落ちた
- 成果物: crates/server/src/archive_flow_tests.rs:3696 / crates/server/src/stay_store.rs（`mark_archive_arrivals`）/ crates/server/src/archive/worker.rs
- 根拠:
  - `.superpowers/sdd/verify-attempts.jsonl` の最後の `cargo test -p ashiato-server` は、2026-12-04T11:41:14 に FAIL した。走らせた木 `77dd8976c` は e576fb0df（最後のコードの commit）の木と同じ。
  - ログ `.superpowers/sdd/logs/20261204-113446-unit.log` の結果は `2162 passed; 1 failed`。落ちたのは `archive_flow_tests::archive_erased_window_persistent_marking_failure_is_ledgered_and_throttled` で、文言は「store_failed の後も走査のたびに読み直している left: 5 right: 3」。
  - その後は、この 1 本だけに絞った実行（2 回とも PASS）しか無い。
  - `evidence.jsonl` の最新（11.3 / 9.1）は、1852ea053 と e576fb0df より前に取ったもの。
  - AGENTS.md は「絞った実行は Task の完了の証跡にしない」と定めている。
  - 失敗の側の振る舞いは、引数が増えた以外に変わっていないとコードからは読める。時間に依る揺れの見込みが高いが、それを実証したものは無い。
- kind: technical
- 提案: HEAD で `scripts/verify-run 11.3` と `9.1` を走らせ、全体の PASS の証跡を取り直す。再現したら、throttle の判定と見回りの失敗の数え方を、`mark_archive_arrivals` に `rows` を渡すようにした直しとの関係で調べる
- 処置: fixed 11.3 —— 落ちた試験は時間に依る揺れでなく、本物の競合だった。走査は読み手を待たず（`mpsc::channel(32)`）、1 回の読みが走査の間隔（1 秒）より長いと同じ書庫が列に積まれる。3 回目の失敗で `record_store_failure` が 1 時間の待ちを置いても、待ちの前に積まれた分を読み手がそのまま読み直していた（全体の試験の負荷の下で 1 回の読みが延びると「5 ≠ 3」）。読み手が列から取り出したときにも `archive_sighting.retry_after` を見て、待ちの中なら捨てる（`archive/worker.rs`）。試験 `archive_throttled_archive_queued_before_the_wait_is_not_reread`（印付けを落とす前に 2.5 秒待たせて列に積ませる）を足した。worker.rs を HEAD に戻すと、この試験が同じ「left: 5 right: 3」で落ちる（再現）。直して PASS。HEAD bfb602f4f で `scripts/verify-run 11.3` を走らせ、check_scenarios・`cargo test -p ashiato-server` 全体（2166 passed; 0 failed）・clippy が PASS（evidence.jsonl）。1 回目の全体は `drops_tests::drops_api_idempotent` の deadlock（40P01。DDL の AccessExclusiveLock との取り合い。前の回の report にも同じ記録）で落ち、2 回目で PASS。9.1 も走らせ直した（report）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）

## R30. 畳んだ行の仲間に印をそろえる振る舞い（R7 の付け外しの範囲、D38 の後から届いた行の継承）と、滞在の気分の欄の出し方（D37）が、spec の Requirement と Scenario に無い
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md / openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md / crates/server/src/withhold_tests.rs / web/src/__tests__/st24-stay-feeling-mark.test.ts
- 根拠:
  - data-sensitivity に足した Requirement は、気分（D37、363 行目）と離席の対（D35、395 行目）まで。「畳んで 1 件に見える同じ content_hash の行と、2 台の PC の同じ訪問は、付ける・外す・後から届いた行の継承で印をそろえる。書庫の行は格納の後の見回りで継ぐ」という観測できる振る舞いは、design D38（仮）と review/code.md にしか書かれていない。
  - 試験 `st24_settle_folded_visit_arriving_later_inherits_the_mark` と `st24_settle_archive_store_inherits_fold_mark_in_the_sweep_without_per_row_lock` に Scenario の印が無い。
  - 同じ種類の決定でも、D35 と D37 は Requirement を足しているのに D38 は足しておらず、扱いがそろっていない。
  - D37 の画面の規則「欄の記録の全部に印があるときだけ『出さない』と出す」は、design と jsdom の試験にしか無い。browsing-views:88 の文だけでは、一部の記録にだけ印がある欄をどう出すかが決まらない。
  - ST45 の門と後の作り直しが正典として読むのは spec なので、仮の決定が反転したときに、外す対象を Scenario からたどれない。
- kind: technical
- 提案: data-sensitivity に、畳んだ行の仲間の印の Requirement と Scenario を足し、上の 2 本の試験に印を付ける。browsing-views に、気分の欄の印の出し方を 1 文足す。直した後に `check_scenarios.py` を走らせ直す
- 処置: fixed D38 —— data-sensitivity に Requirement「畳んで 1 件に見える同じ記録の行は、付ける・外す・後から届くで印がそろう」と Scenario 4 本（付け外し・取り込みの継承・書庫の見回りの継承・時間帯の印の上げ。R32）を足し、`withhold_tests.rs` の `st24_settle_withhold_marks_every_folded_row`・`st24_settle_folded_visit_arriving_later_inherits_the_mark`・`st24_settle_archive_store_inherits_fold_mark_in_the_sweep_without_per_row_lock`・`st24_settle_fold_inheritance_upgrades_a_span_mark_to_user` に印を付けた。書庫の格納から見回りまでの隙間も Requirement の説明に書いた。browsing-views の「印の付け外しは…」に、気分の欄は欄の記録の全部が印を持つときだけ印のある欄とし、一部だけなら印の無い欄とする 1 文を足した（D37。`DayFeeling.tsx` の `markOf` は日と滞在の両方で `every`）。`check_scenarios.py . st24-withhold-from-satellites` は `scenarios: OK`、`openspec validate --strict` は valid
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R31. R28 の処置の後で、D38 の台帳の文と ST45 への申し送りが古いままになっている
- 成果物: openspec/changes/st24-withhold-from-satellites/provisional.jsonl（D38）/ openspec/changes/st24-withhold-from-satellites/design.md（D38）/ docs/handoff/ST45.md
- 根拠:
  - D38 の `chosen` には「保存と同じまとまりで新しい行にも…付け」とあるが、書庫ではもう当てはまらない。書庫の行は、格納を commit した後の見回りで継ぐ。
  - D38 の `cost` は「照会が 1 つ増える」とだけ書いている。1 件ずつ保存する取り込みが毎回、利用者ごとの錠（`inherit_fold_mark` → `lock_user`）を取ることが書かれていない。
  - docs/handoff/ST45.md の畳んだ行の仲間の節には、書庫の格納から見回りまでの間（見回りが落ちて読み直すまでを含む）は印が無い状態で読める、という注記が無い。1 行上の D20 の節には同じ種類の注記がある。
- kind: technical
- 提案: 書庫は格納の後の見回りで継ぐことと、その間に印が無い隙間があることを、D38 の `chosen` と `cost`、design、ST45 への申し送りにそれぞれ 1 文足す。`cost` には、取り込みのたびに錠を取ることも書く
- 処置: fixed D38 —— provisional.jsonl の D38 の `chosen` を「1 件ずつ保存する取り込みは保存と同じまとまりで、書庫の格納は commit した後の見回りでまとめて継ぐ（時間帯の印だけの行は上げる）」に、`cost` を「1 件ずつ保存する取り込みは滞在以外の行を保存するたびに利用者ごとの印の錠を取る・照会が 1 つ増える・書庫の行は格納から見回りまで（読み直すまでを含む）印なしで読める」に書き直した。design D38 に隙間の文と「費用」の項（錠を取る・見回りは継ぐ行が無ければ取らない）を足した。docs/handoff/ST45.md の畳んだ行の仲間の節に、書庫の行の隙間とそれを門が許すかを決めることを足した
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R32. 印の継承は、既に `user:span` を持つ行を `user` へ上げない
- 成果物: crates/server/src/withhold.rs（`inherit_fold_mark` / `inherit_fold_marks`）
- 根拠:
  - 付けるときの `put_user_mark` は、仲間の `user:span` を `user` に上げる（D21）。継承の 2 つの関数は `withheld_at IS NULL` の行にしか付けない。
  - 継承は `mark_ingested` / `mark_arrivals` の後に走る。そのため、先に `user:span` が付いた後着の行は、`user:span` のまま残る。
  - その後で滞在の印を外すと、`free_locations` がその行の印を外し、仲間だけが `user` のまま残る。R7 と R22 で直したのと同じ食い違いになる。
  - 今の取り込みでは、この状態には至らないと読んだ。書庫の位置の行は `external_id: None`（archive/worker.rs:1084）なので、同じ content_hash の行が入らない。訪問を畳むのは `c02-browser-history` だけで、位置の範囲の外にある。
- kind: technical
- 提案: 継承でも `user:span` を `user` に上げる。上げないなら、至らない理由を D38 に書く
- 処置: fixed D38 —— `inherit_fold_mark` と `inherit_fold_marks` は、印の無い行に加えて時間帯の印（`user:span`）だけの行も 1 件の印へ上げる（`withheld_at` は `COALESCE` で動かさない。D21 と同じ。台帳には「付ける / user」を積む）。design D38 の 1 つ目の項に書いた。試験 `st24_settle_fold_inheritance_upgrades_a_span_mark_to_user`（後着の 2 行に時間帯の印を置き、取り込みの継承と位置の無い書庫の見回りの継承でそれぞれ `user` になり、時刻が変わらず、台帳が 1 行で、最初の行を外すと全部が外れる）。withhold.rs を HEAD に戻すとこの試験が FAILED（withhold_tests.rs の `時間帯の印は 1 件の印へ上がる`）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R33. 位置の無い書庫の見回りは、継ぐ行が空でも印の錠を取る
- 成果物: crates/server/src/stay_store.rs（`mark_archive_arrivals` の位置の無い枝）
- 根拠: `rows` が空でも（全件が弾かれたときなど）トランザクションを開き、`lock_user` を取る
- kind: technical
- 提案: 枝の先頭で `rows` が空なら抜ける
- 処置: fixed D38 —— `mark_archive_arrivals` の位置の無い枝の先頭で、`rows` が空なら錠を取らずに抜ける（stay_store.rs）。試験 `st24_settle_archive_sweep_without_rows_takes_no_mark_lock`（印の錠を握ったまま、位置の無い要求 1 件・行 0 件で見回りを呼び、5 秒以内に返る）。stay_store.rs を HEAD に戻すと「継ぐ行が無いのに印の錠を待った」で FAILED
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）

## R34. 1 日の並びの行の直列化が、D16 の読み出しの形と合っていない（Task 10 F1。HEAD でも残っている）
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md（D16）/ crates/server/src/stay_store.rs:1625
- 根拠:
  - D16（仮）は、読み出しで `withheld: boolean` を返し、印が無ければ `withheld_by: null` を返すと定めている。
  - `DayEntry` は、`withheld` が false で `withheld_by` が None のとき、欄ごと出さない。
  - OpenAPI ではこの 2 つの欄が required に入っていないので、契約のファイルとは合っている。合っていないのは design の文だけ。
- kind: technical
- 提案: D16 に「1 日の並びの行では、印が無ければ欄ごと出さない」と書く
- 処置: fixed D16 —— D16 の読み出しの欄の項に、1 日の並び（`/day/records`）の行は印が無ければ 2 つの欄を省く（読む側は欄が無いことを印なしと読む。OpenAPI でも必須でない）と書いた
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R35. 外部識別子の更新で、有効な時間帯へ時刻が移った既存の行に印が付かないことが、design に書かれていない（Task 4 F6。HEAD でも残っている）
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md / crates/server/src/lib.rs（取り込みの後段の `mark_ingested`）
- 根拠:
  - 取り込み口は、新しく入った行（`row.is_some()`）にだけ `mark_ingested` を呼ぶ。
  - 書庫の経路では、見回りの `mark_arrivals(..., None)` が時間帯の範囲で拾うので、この漏れは起きない。
  - 1 件ずつ保存する経路で外部識別子を持つ位置のソースは、読んだ範囲には無かった。起きる見込みは低い。
- kind: technical
- 提案: design の「残るもの」に 1 行書く
- 処置: fixed D20 —— D20（仮）に「残るもの」を足した: 取り込み API が印を付けるのは新しく入った行だけで、外部識別子の一致で既存の行の時刻が有効な時間帯へ移ったときは印が付かない（次の作り直しか印の付け直しまで印なしで読める）。書庫の経路は見回りが時間帯の範囲で拾うので起きず、1 件ずつ保存する取り込みで外部識別子を持つ位置のソースは今は無い
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R36. check-immutable の ST24 の台本は判定が緩い（Task 5 F2・F3。HEAD でも残っている）
- 成果物: tools/check-immutable.d/202612030900_st24-withhold.sh:62 / tools/check-immutable.d/202612030900_st24-withhold.sh:78
- 根拠:
  - 凍結した列の書き換えを拒んだかを「何かのエラーが出たか」で判定している。SQL の誤りや権限のエラーでも OK になる。
  - `echo "== Scenario: $scenario"` は変数のままなので、Scenario の突き合わせに数えられない。Scenario は Rust の試験の印で押さえてある。
- kind: technical
- 提案: `out` を錠の文言で照合する。Scenario の名前は文字どおりに書く
- 処置: fixed 5.1 —— `st24_mark_case` が凍結した列の書き換えの拒否を、その記録の錠の文言（主観「主観の記録の出来事の時刻は書き換えられない」・主張「主張した日時は書き換えられない」・場所「場所の記録を書いた日時は書き換えられない」・収集「収集した記録の書き換えは、同じまとまりに**更新前の版**の履歴があるときだけ通る」）で照合し、違う理由で落ちたら NG にする。文言は一度台本に拒否の出力を出させて実測した。`echo "== Scenario: …"` を呼ぶ側で文字どおりに 4 行書いた。`scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0（4 件とも「凍結した列は錠に拒まれる」、NG 0 行）
- 判定: ADDRESSED（re-review 4 @74013f9f503b907e73f94e1c4281775bbd6198af）

# ST24 code-verify（3 回目。HEAD 0cef51b01。見た差分は daff32e1e..HEAD）

2 回目（上の R15）の後に、settle の直し（R15〜R36）と Task 12（Q6「継ぐ」の確かめと、試験の足し）が入った。この回は 16 項目の検証コマンドを今の HEAD で走らせ直し、Q6 の継ぐ段とそのまわりを 8 通り壊して確かめた。R16〜R36 の直しが妥当かは settle_review の席が判定する。

## 申告と実測

申告: 16/16（1.1〜10.1・11.1〜11.3・12.1・12.2 がすべて [x]）。

| 項目 | 検証コマンド（要旨） | 申告 | 実測（2026-12-04、HEAD 0cef51b01） |
|---|---|---|---|
| 1.1 | `st24_migration_`（8 本以上）/ check-migrations / check-immutable / `export`（30 本以上） | PASS | 一致。全体の試験 rc=0 に含まれる（`20261204-151059-ct.log`）。`--list` は 11/8・207/30。check-migrations rc=0。check-immutable rc=0（`20261204-152022-immutable.log`、壊して戻した後も `20261204-154610-immutable.log` で rc=0。NG の行は 0） |
| 2.1 | `st24_api_`（18 本以上）/ check-openapi | PASS | 一致。`--list` は 18/18（下限ちょうど）。check-openapi rc=0（`20261204-151946-openapi.log`） |
| 2.2・3.1・4.1・5.1・6.1・7.1 | `st24_feeling_` / `st24_stay_` / `st24_span_` / `st24_lock_` / `st24_view_` / `st24_read_` と関連の試験 | PASS | 一致。全体の試験 rc=0（lib 2167 passed・3 ignored、2 passed、server_startup 53 passed）。`--list` は st24_feeling_ 5/3・feelings 123/10・st24_stay_ 8/7・deletion 34/20・st24_span_ 19/17・stay 240/20・st24_lock_ 6/6・st24_view_ 4/4・export_readme_fold_rule 1/1・st24_read_ 6/6 |
| 8.1 | e2e `st24-withhold` / e2e `day-erase st23-purge day-stays` / tsc+vitest / D10 の grep | PASS | 一致。st24-withhold は下の 9.1 の 1 回に含む。day-erase など 3 ファイルは 18 passed・rc=0（`20261204-151854-e2e.log`）。tsc+vitest は 58 ファイル 533 passed。D10 の grep rc=0 |
| 9.1・11.2 | e2e `st24-withhold day-timeline day-feeling` / tsc+vitest | PASS | **条件つきで一致**。DB を作り直す条件（`HARNESS_VERIFY=1`。ハーネスと CI と同じ）では 63 passed・rc=0（`20261204-152331-e2e.log`）。作り直さない条件（tasks の文面のままを手元で）では rc=1・1 failed（`20261204-151704-e2e.log`。day-feeling の「最初の記録より前の日は…」）→ R39 |
| 10.1・11.3 | check_scenarios / 全体の試験 / clippy / check-migrations | PASS | 一致。check_scenarios rc=0（`scenarios: OK`）。clippy rc=0（`20261204-151933-clippy.log`）。`st24_` の `--list` は 94（下限 69・83 以上） |
| 11.1 | `cargo test st24_` と、`st24_away_pair_` が 3 本以上・`st24_` が 83 本以上 | PASS | 一致。`st24_away_pair_` 4/3 |
| 12.1 | check_scenarios / `cargo test st24_` と、`st24_settle_` が 12 本以上・`st24_` が 94 本以上 | PASS | 一致。`st24_settle_` 12/12・`st24_` 94/94（どちらも下限ちょうど）。足した試験 `st24_settle_same_hash_row_arriving_later_inherits_the_mark_on_both_paths` は実在し緑 |
| 12.2 | check_scenarios / `cargo test st24_`（94 本以上）/ e2e `st24-withhold` | PASS | 一致。4 本の印は実在（withhold_tests.rs:1672・:1104・:3349、st24-withhold.spec.ts:671）。e2e は 9.1 の 1 回に含む |

## 手 1: 固定値の再計算

手 1: 該当なし（確かめた範囲: `git diff daff32e1e HEAD -- crates web migrations` で足された行を `[0-9a-f]{32}|sha256|md5|hash_is|pinned` で grep して 0 件。Task 12 の試験の内容ハッシュは `ingest::content_hash_of` で求めていて、直書きの値ではない）

## 手 2: ガードをわざと壊す（Task 12・Q6 のまわり）

| 壊したもの | 実行 | 結果 |
|---|---|---|
| M1 内容ハッシュの畳み方を無効にする（`withhold.rs:631` の末尾に `AND false`。付け外しと 2 つの継承の全部に効く） | `cargo test -p ashiato-server st24_` | rc=101、2 failed（Task 12 の `…same_hash_row_arriving_later…` と R19 の `…release_on_a_fold_held_only_by_a_companion_is_refused`）。**Scenario「同じ訪問の一方に印を付けると畳んだ仲間の全部が…」の試験 `st24_settle_withhold_marks_every_folded_row` は緑のまま**（→ R37） |
| M2 付け外しの仲間（`companions`）から、同じ内容ハッシュだけの仲間を外す（同じ訪問と離席の対は残す） | 同上 / e2e `st24-withhold`（`HARNESS_VERIFY=1`） | cargo は rc=101、1 failed（R19 の 409 の試験だけ）。e2e は 34 passed・rc=0 |
| M2b M2 と同じ形を、**付ける側（`withhold.rs:778`）だけ**に当てる（外す側の `:847` は元のまま） | `cargo test -p ashiato-server st24_` / 全体 | **`st24_` は rc=0、94 passed（`20261204-153819-ct.log`）**。全体は rc=101 で 2166 passed・1 failed（`20261204-155247-ct.log`）。落ちたのは `archive_scan_interval_default_is_120_seconds`（「10 分の走査は 4 回以上 6 回以下のはず: 3」。走査の回数を時間で数える試験で、印に触れない）で、木を戻して単独で走らせると 1 passed。印に関わる試験は全部緑（→ R37） |
| M3 `inherit_fold_mark` を何もせず `Ok(false)` を返す形にする | 同上 | rc=101、3 failed（`…folded_visit_arriving_later…`・`…same_hash_row_arriving_later…`・`…upgrades_a_span_mark_to_user`） |
| M4 `inherit_fold_marks` を何もせず `Ok(0)` を返す形にする | 同上 | rc=101、3 failed（`…archive_store_inherits_fold_mark…`・`…same_hash_row_arriving_later…`・`…upgrades_a_span_mark_to_user`） |
| M5 `inherit_fold_marks` の内容ハッシュの枝だけを無効にする（`withhold.rs:1088` に `AND false`） | 同上 | rc=101、1 failed（Task 12 で足した試験）。Task 12 の試験が内容ハッシュの継承を書庫の側でも固定している |
| M6 書庫の worker が見回りに渡す行を空にする（`archive/worker.rs:1840`・`:2684` の `&stored_rows(&stored_outcomes)` を `&[]`。`rows` は `mark_archive_arrivals` の中で畳んだ仲間の継承にだけ使われる） | `cargo test -p ashiato-server archive` / `st24_` / 全体 | **3 つとも rc=0**（archive 260+1 passed・st24_ 94 passed・全体 2167+2+53 passed。`20261204-154029-ct.log`）（→ R38） |
| M7 時間帯の守りから `AND OLD.released_at IS NULL` を外す（`migrations/202612030900_withhold_mark.sql:84` を `AND true`） | `tools/check-immutable.sh` | rc=1。`NG owner から書き換えられた: UPDATE core.withhold_span SET released_at = now()` と app の同じ行。R36 の直しの後も台本は守りの欠けを捕まえる |

M1〜M7 は作業ツリーで 1 つずつ壊し、走らせた後に `git checkout -- <file>` で戻した。毎回 `git status --porcelain` が空（この節を書いた後は `review/code.md` だけ）に戻ったことを確かめた（壊す前は `git status --porcelain` も `git diff` も空）。check-immutable は終わりに DB を止めるので、その後の 2 回（M2b の `st24_` と M2b の全体）は全件が接続の失敗で落ちた。DB を起こして走らせ直した結果を書いた。

## 手 3: Scenario と test の突き合わせ

`python3 scripts/check_scenarios.py . st24-withhold-from-satellites` は rc=0（`scenarios: OK`。`[warn]` はどれも ST24 の外のファイル）。
Task 12 の 9 本の印の先を全部読んだ:
- `同じ訪問の一方に印を付けると畳んだ仲間の全部が印を持ち、外すと全部が外れる`（withhold_tests.rs:2471）: Scenario は「同じ訪問の 2 行」と「同じ内容ハッシュの 2 行」の 2 つを主張する。ところが試験の同じ内容ハッシュの 2 行（c・d）は、URL・時刻も同じなので同じ訪問の畳み方でも仲間になる。内容ハッシュの畳み方を外しても緑（M1）→ R37
- `印のある記録と同じ内容ハッシュの行が後から届くと印を持つ`（:2715）: 先の記録は訪問でない種類（`x-st24-record` の `focus`）で、外部識別子が違う。取り込み API の行は保存の直後に印あり、書庫の行は格納の直後に印なし・見回りの後に印あり、台帳はそれぞれ「付ける」が 1 行。tasks 12.1 の注文どおり別々の assert にしている。ただし書庫の側は `store_one` と `mark_archive_arrivals` を直に呼んでいて、書庫の worker を通していない（→ R38）
- `印のある訪問と同じ訪問が後から届くと印を持つ`・`書庫から入った同じ訪問は格納の後の見回りで印を持つ`・`時間帯の印だけを持つ後着の仲間は 1 件の印へ上がる`: 主張どおり。最後の 1 本は「付けた時刻は変わらない」（`withheld_at` が元の値のまま）も見ている
- 12.2 の 4 本: `統合で広がった部分の位置の 1 件の印を外しても、滞在の印は残る`（:1672。件数 0・`user:span` のまま・同じ時刻に後から届いた位置も `user:span`）、`吸収された滞在の気分も…`（:1104。A の気分・後から B に書いた気分が印を持ち、A から外すと全部が外れる）、`別の端末の同じ時刻の離席の記録は、対として扱わない`（:3349。R15 の提案の (a)(b)(c) を全部見ている）、e2e の `まとめて外す途中で…`（spec.ts:671。確認の文「3 件」、10:05 が「出さない（滞在の印）」、10:10・10:15 が読み直さずに「出さない」、サーバの印も無い）。どれも主張どおり

## 手 4: 本人の決定が test で固定されているか

deep.md の第 4 回 Q6「継ぐ」（kind: irreversible、loss: exported）と、推奨の細部（仲間に 1 件の印があれば後着にも 1 件の印と台帳・時間帯の印は 1 件の印へ上げて時刻は動かさない・1 件ずつの取り込みは保存と同じまとまり・書庫は格納の後の見回り）を 1 つずつ壊した:
- 1 件ずつの取り込みで継ぐ: M3 で 3 本落ちる。固定されている
- 書庫の見回りで継ぐ（関数の層）: M4・M5 で落ちる。固定されている
- 書庫の見回りで継ぐ（worker から見回りへ行を渡す配線）: M6 で全体が緑。**固定されていない**（→ R38）
- 時間帯の印を 1 件の印へ上げ、時刻は動かさない: `st24_settle_fold_inheritance_upgrades_a_span_mark_to_user` が `withheld_by` と `withheld_at` の両方を見ている（M3・M4 で落ちる）
Q1〜Q5 の文言とボタンの固定は 1 回目・2 回目の手 4 で見た。2 回目の後に `withhold_tests.rs` と `st24-withhold.spec.ts` から消えた行は 2 行で、assert・`expect(`・Scenario の印は 0 行（`git diff daff32e1e HEAD -- … | grep '^-[^-]'`）。今回の差分（`web/src` の `MarkControl.tsx`・`RecordMarks.tsx`・`DayFeeling.tsx`・`timeline.ts`）でそれらの文言は変わっていない（`git diff daff32e1e HEAD -- web/src/messages.ts` は空）。

## 手 5: tasks の `[x]` と実体

12.1・12.2 の検証コマンドは実在し、rc=0。名指しのテストと印は実在する（上の表）。`cargo test <名前>` 型の本数は tasks.md に書かれた全部の接頭辞を `-- --list` で数え、どれも下限以上。`st24_settle_` 12/12、`st24_` 94/94、`st24_api_` 18/18 は下限ちょうど。`--test <名前>` 型の検証は無い。9.1・11.2 の e2e は、DB を作り直さない手元の走らせ方では rc=1 になる（R39）。

## 手 6: 隙間

- 書庫の見回りが落ちたとき: どちらの呼び出し口（`archive/worker.rs:1836` の `reread_archive`、`:2680` の `spawn_inspecting` の中）も、落ちたら `read` の台帳の行を書かずに返し、次の走査で読み直す（格納は内容の鍵で増えない）。格納と見回りの間でプロセスが落ちても同じ。継ぐ前の行が「読み終えた」扱いで残る経路は見つからなかった。取り込み API の継承は保存と同じトランザクション（`inherit_fold_mark`）
- 書庫の行が格納から見回りまで印なしで読める隙は spec（data-sensitivity の導出元の段）と Q6 の代償に書かれ、ST45 へ申し送り済み
- 新しく見つけたのは、記録を失う型ではなく試験の独立性の隙（R39）。退避から D-01 を戻すと印が消える件は 1 回目の R4（ST32 へ defer 済み）のまま

## 手 7: 機械が承認した検証コマンドの訂正

手 7: 該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/st24-withhold-from-satellites` は `[]`）

## R37. 同じ内容ハッシュの行を付ける側でそろえることを、どの試験も固定していない。付ける側だけを外しても `st24_` が全部通る
- 成果物: crates/server/src/withhold.rs / crates/server/src/withhold_tests.rs / specs/data-sensitivity/spec.md
- 根拠: `withhold.rs:778` の付ける側の仲間（`companions`）を、同じ訪問と離席の対だけに絞った（M2b）。`cargo test -p ashiato-server st24_` は rc=0、94 passed（`20261204-153819-ct.log`）。全体を走らせても、落ちたのは印に触れない走査の回数の試験 1 本だけ（`20261204-155247-ct.log`。木を戻して単独で走らせると通る）。付け外しの両方から同じ内容ハッシュだけの仲間を外した M2 でも、落ちたのは R19 の 409 の 1 本だけで、e2e `st24-withhold` は 34 passed・rc=0。Requirement「畳んで 1 件に見える同じ記録の行は…」の 1 文目（同じ内容ハッシュの行と同じ訪問の行の全部に付け、台帳に記録ごとに積む）と、Scenario「同じ訪問の一方に印を付けると畳んだ仲間の全部が…」の「同じ内容ハッシュのもう一方も印を持ち」が守られていない。印の先の試験（withhold_tests.rs:2493-2516）の c・d は同じ URL（`https://example.com/y`）・同じ時刻なので、内容ハッシュの畳み方を外しても同じ訪問の畳み方で付く（M1 で緑のまま）。この経路が壊れると、画面は畳んだ行を「出さない」と出すのに、もう 1 行が印なしで残る（R7 の事故がそのまま戻る）
- kind: technical
- 提案: `st24_settle_withhold_marks_every_folded_row` の同じ内容ハッシュの 2 行を、Task 12 の試験と同じく訪問でない種類（外部識別子で畳むソース・同じ `content_hash`・外部識別子は別）にする。一方に付けるともう一方が `user` を持ち台帳に「付ける」が 1 行あること、もう一方から外すと両方が外れ件数 1 であることを assert する
- 処置: fixed 12.1 —— `st24_settle_withhold_marks_every_folded_row` の同じ内容ハッシュの 2 行（c・d）を、訪問でない種類（外部識別子で畳むソース `x-st24-record`・同じ `content_hash`・外部識別子と端末は別）に替えた。d が `user` を持ち台帳に「付ける」が 1 行あること、d から外すと c・d の両方が外れ件数 1 であることを assert に足した。付ける側の仲間を同じ訪問と離席の対だけに絞る壊し（M2b と同じ）で、この試験が落ちることを確かめた
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R38. 書庫の worker が見回りへ格納の行を渡すこと（Q6 の書庫の側）を、どの試験も固定していない。渡す行を空にしても全体が通る
- 成果物: crates/server/src/archive/worker.rs / crates/server/src/stay_store.rs / crates/server/src/withhold_tests.rs / crates/server/src/archive_flow_tests.rs
- 根拠: `archive/worker.rs:1840`（`reread_archive`）と `:2684`（`spawn_inspecting`）が `mark_archive_arrivals` に渡す `&stored_rows(&stored_outcomes)` を `&[]` にした（M6）。`stay_store.rs` の `mark_archive_arrivals` の中で `rows` は `inherit_fold_marks` にだけ使われる。`cargo test -p ashiato-server archive` は rc=0（260+1 passed）、`st24_` は rc=0（94 passed）、全体も rc=0（2167+2+53 passed。`20261204-154029-ct.log`）。Q6（本人の答え「継ぐ」。kind: irreversible、loss: exported）の「書庫は格納の後の見回りで継ぐ」を試す試験（`…archive_store_inherits_fold_mark…`・`…same_hash_row_arriving_later…`）は、どちらも `store_one` と `mark_archive_arrivals` を直に呼び、worker を通していない。`archive_flow_tests.rs` には `withheld` を見る行が 1 つも無い。この配線が抜けると、書庫から入った仲間は印なしのまま「読み終えた」になり、ST45 の後に衛星へ出る
- kind: technical
- 提案: `archive_flow_tests.rs` に 1 本足す。先に 1 件の印を持つ記録を置き、同じ内容ハッシュ（または同じ訪問）の項目を持つ書庫を worker の読み（`reread_archive` か走査の入口）に通して、戻った後に後着の行が `user` を持ち、台帳に「付ける」が 1 行あることを assert する
- 処置: fixed 12.1 —— `archive_flow_tests.rs` に `archive_flow_st24_worker_passes_stored_rows_to_the_withhold_sweep` を足した。worker の 2 つの入口を本物の書庫で通す: (1) 走査の入口（`spawn_inspecting`）: 視聴履歴を読み、同じ内容ハッシュ・外部識別子つきの別の行に 1 件の印を置いて（仲間を継ぐ前に見回りが落ちた状態）から、同じ項目を含む別の書庫を読むと、格納の結果の既存の行が `user` を持ち台帳に「付ける」が 1 行。(2) 読み直しの入口（形の確認の後の `reread_archive`）: 確認済みの形で 1 件を読み、印を置いてから、同じ項目のバイト列を含む確認待ちの形の書庫を置き、形を確認すると同じく継ぐ。`worker.rs` の `:1840` だけ・`:2684` だけをそれぞれ `&[]` にすると、この試験はそれぞれの入口の段で落ちる
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R39. ST24 の e2e が 2021 年の日に気分を書き残すので、DB を作り直さない走らせ方では day-feeling の 1 本が落ちる。9.1・11.2 の緑は DB の作り直しとファイルの並び順に頼っている
- 成果物: web/e2e/st24-withhold.spec.ts / web/e2e/day-feeling.spec.ts
- 根拠: 9.1・11.2 の検証コマンドを `HARNESS_VERIFY` なしで走らせると rc=1・1 failed・62 passed（`20261204-151704-e2e.log`）。落ちたのは `day-feeling.spec.ts:128`「最初の記録より前の日は「気分 使い始める前」で…」で、`2026-09-04` が「気分 未記入書く」になった。DB を作り直して同じコマンドを走らせると 63 passed・rc=0（`20261204-152331-e2e.log`）。その直後に作り直さずに `day-feeling.spec.ts` だけを走らせると rc=1・同じ 1 本が落ちる（`20261204-152519-e2e.log`）。DB を作り直して 3 ファイルを走らせた後、DB の `s01-feeling` の最も早い記録は 2021-01-16 だった。`web/e2e` で `feelingItem|s01-feeling` が当たるのは `st24-withhold.spec.ts` だけ（`stayWithFeelings` が `takeEmptyDay` の 2021 年の日に書く）。day-feeling は「最初の記録」が seed の 09-05 である前提に立つ。作り直した DB で通るのは、playwright がファイル名の順に走らせて day-feeling（ログの 1〜10 本目）が st24-withhold より先に走るため。手元の `npm run test:e2e` は `STACK_RESET` なしでは DB を作り直さないので、st24-withhold を走らせた後の DB では day-feeling が落ちる（実測の手順: 作り直して 3 ファイル → 作り直さずに day-feeling だけ → rc=1）
- kind: technical
- 提案: st24-withhold の気分の試験を、seed の最初の記録の日（2026-09-05）以後の空いた日に書くか、気分の読み出しを `page.route` で差し替える形にする。どちらもできなければ、day-feeling の前提（最初の記録の日）を試験の中で `/feelings` から読む形にする
- 処置: fixed 9.1 —— `web/e2e/st24-withhold.spec.ts` の自分の日を `2021-01-01` からでなく `2500-01-01` から取る（seed の最初の気分 2026-09-05 より後。ほかの spec の遠い日 2100・2200（feel-parts）・2300 と被らない）。気分を書いても「最初の記録の日」が前へ動かず、`day-feeling.spec.ts` と `feel-parts.spec.ts` の「使い始める前」の日が変わらない。今日より後の日でも、この spec は気分の状態の文字を見ず、印は記録から出る。DB を作り直して st24 を走らせた後に作り直さずに day-feeling・feel-parts を走らせて緑（直す前は day-feeling の 1 本が落ちた。2200 年にした途中の版では feel-parts の 2 本が落ちたので 2500 年にした）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）

## code-verify の結論
- 結論: 不一致（3 件。R37・R38・R39）。16 項目の検証コマンドは、ハーネスと同じ DB を作り直す条件で今の HEAD でどれも rc=0 で、申告の rc とは一致する。ずれは、Q6 の要の 2 か所を試験が固定していないこと（同じ内容ハッシュの仲間を付ける側でそろえる R37、書庫の worker から見回りへの配線 R38）と、ST24 の e2e が DB に書き残して day-feeling を落とすこと（R39）
- 確かめた範囲: tasks の全検証コマンドを走らせ直した（全体の試験 2167+2+53・tasks.md の全接頭辞の `--list` の本数・clippy・check-migrations・check-immutable 2 回・check-openapi・check_scenarios・tsc・vitest 533・e2e 63 本（作り直しあり・なしの両方）と 18 本・D10 の grep）。Q6 とそのまわりを 8 通り壊した（M1〜M7 と M2b。内容ハッシュの畳み方・付け外しの仲間・付ける側だけ・2 つの継承・書庫の継承の内容ハッシュの枝・worker の配線・時間帯の守り）。Task 12 の 9 本の Scenario の印の先を全部読んだ。deep.md の Q4〜Q6 の答えと推奨の細部を読んで突き合わせた。書庫の見回りが落ちたとき・プロセスが落ちたときの経路を worker で読んだ
- 見ていない範囲: `feel*.spec.ts` が画面から気分を書く経路（R39 の grep の外）。R16〜R36 の直しが妥当か（settle_review の席の判定。今回は M7 で R36 の台本を、手 3 で R15 の試験を見ただけ）。Q6 以外の今回の差分（`feelings.rs`・`stay_store.rs`・`lib.rs` の settle の直し、画面の `MarkControl.tsx`・`RecordMarks.tsx`・`DayFeeling.tsx`）を壊して確かめること。CI の上での e2e 全体（手元では 3 ファイルと 3 ファイルだけ）。実機の Windows の収集アプリから届く同じ訪問・本物の Takeout の書庫。取り込みと印の API・書庫の見回りの並行の実測

## security review（cea2252..0d31dae）

見た経路:
- `POST /records/withhold`・`/records/withhold/release` → `access_log::middleware`（衛星の資格情報は `access_log.rs:250` で 403、API の合言葉は `collector_allows` に無いので 403）→ `withhold::web_session_only`（`withhold.rs:1137`。`Caller::WebSession` 以外は 403、資格情報が無ければ `authorize` が 401）→ `target_row`（`withhold.rs:95`。`user_id` を添えれば行の持ち主と照らし、違えば 404）（4）
- 外す求め → `confirmed: true` が無ければ 400 `confirm_required`（`withhold.rs:1188`）。cookie での別サイトからの送信は `Json` の取り出しが `application/json` を求めるので、既存の守りのまま（3）
- 取り込み（`ingest_request`）→ `withhold::mark_ingested` / `inherit_idle_pair_mark` / `inherit_fold_mark` / `inherit_feeling_mark`（`lib.rs:2115〜2146`）→ `core.event` の印の 2 列と `core.withhold_ledger`。値はすべて bind。`format!` に入るのは `MARK_SPAN`・`stay::SOURCE`・表の別名・`stay_store` の SQL 片といった定数だけで、要求の値は入らない（`withhold.rs` の `{…}` の展開を全部見た）（3）
- 書庫の見回り（`archive/worker.rs` → `mark_archive_arrivals` に `stored_rows`）→ 格納した行の識別子だけを渡す。パスや ZIP の中身は新しく SQL・ファイルへ入らない（3）
- 1 日の画面・滞在の詳細（`stays_detail_get`・`day_records`・`feelings`）→ `withheld` / `withheld_by` を足しただけで、入口は既存の `authorize`（衛星は 403）。衛星向けの口（`satellite_api.rs`）は記録を返さず、この差分も触れていない（3）
- 書き出し（`export.rs`）→ 印の 2 列を本人の書き出しに出し、台帳と時間帯の表は `Class::Exclude`（3）
- 失敗の出し方 → `refusal` / `internal_at`（`lib.rs:4575`）はログに `op` と `sqlstate` だけを出し、記録の中身・識別子は出さない。`withhold.rs` は `tracing` を呼ばない（3）
- 台帳 `core.withhold_ledger`（`event_id`・`logical_source`・時刻だけで本文・位置は持たない）・時間帯 `core.withhold_span`（滞在の始まりと終わり）。`grants.sql` が台帳の UPDATE/DELETE と時間帯の DELETE を外し、トリガが書き換え・切り詰めを断る（2）
- e2e・録画の台本の合言葉は `process.env.API_TOKEN` か開発用の既定値（`tools/stack.sh:34` と同じ値）で、新しい固定の秘密は無い。依存（Cargo / npm / gradle）の変更は無い。新しい待ち受け・外への送信先は無い（2）

安全の決め手: 印を付け外しする 2 つの口は、`access_log::middleware` と `web_session_only` の 2 段を必ず通り、画面のログイン以外（無し・API の合言葉・衛星の資格情報。衛星は cookie を併せ持っても）は 401/403 で、印は変わらない —— 確かさ 4。
既存の試験 `scripts/quiet-run sec -- cargo test -p ashiato-server -- st24_api_withhold_without_login st24_api_withhold_with_api_token st24_api_release_without_login st24_api_release_with_api_token st24_api_other_users` は 5 passed（401・403・403・401・404）。
衛星の資格情報の試験は無かったので、一時の試験 `sec_tmp_satellite_cannot_withhold_or_release` を `withhold_tests.rs` に足して走らせ（1 passed、走らせた後に元へ戻した）、`cookie=false/true × withhold/release` の 4 通りがすべて `403 forbidden` で、画面で付けた印が残ることを確かめた。

見ていない範囲: 画面（`web/src` の `RecordMarks.tsx` `MarkControl.tsx` `DayView.tsx`）は React の既定のエスケープに頼っていることを grep（`dangerouslySetInnerHTML` / `innerHTML` 無し）で見ただけで、描画は辿っていない。衛星が印を見て絞る読み出し（ST45）はこの差分に無い。

指摘なし

範囲外: 本文ごと消した滞在の時間（始まりと終わり）は、既存の本文ごと消した範囲の表（`202610240500_record_purge.sql`）にも残り、この差分の `core.withhold_span` だけの性質ではない（design D17 の「残るもの」）。

## /code-review（cea2252..6916eb8）

見た: Claude Code の組み込みの `/code-review`（6 件）。写しは scripts/code_review_record.py

## R40. Releasing a stay can strip marks that belong to another stay the user marked directly. When the released stay only has a `user:span` mark, `release_stay` sets `released_at` on every active span that overlaps it, including spans owned by a different stay B that still has a `user` mark (for example an overlapping stay from another criteria, which `mark_rebuilt_stays` gave a `user:span` mark through B's span). Fix: when `own_mark` is false, only cut spans whose owning stay no longer holds a `user` mark, or keep B's part of the span; this matches the doc comment's rule that other stays' spans are kept.
- 成果物: crates/server/src/withhold.rs:481
- 根拠: Stay B (criteria 1) is marked 'user', which creates span S_B. Stay A (criteria 2) overlaps B, so a rebuild gives A 'user:span' via S_B. The user releases A. The UPDATE cuts S_B over A's time, `free_locations` clears 'user:span' from B's location rows in that time, and B still shows '出さない'. Records the user withheld are now exposed to satellites.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D17 —— 再現した（`st24_settle_releasing_a_span_stay_keeps_another_stays_own_span`: b に 1 件の印・重なる a に `user:span`・a を外すと、直す前は b の時間帯が a の時間の分だけ切られ b の時間の位置の印が外れた）。`release_stay` の `'user:span'` の枝でやめる時間帯から、付けた滞在が今読める滞在として `user` を持ち続けているもの（外す滞在以外）を除いた。a は b の時間帯に重なって印を保つ（件数 0）。D17（仮）に除く条件を書いた。既存の `st24_settle_release_ledger_names_the_covering_span` は a・b を吸収された形（統合の後）にして R12 の台帳の確かめを保った
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R41. Locations that are still inside a withheld stay's time can lose their mark when a stay is released. `free_locations` only checks active `withhold_span` rows before clearing 'user:span'. `mark_arrivals` and `kept_by_span` also count the time of a stay that still has a mark (`in_withheld_time_sql(.., true)`), so the release rule and the mark rule disagree. Fix: use `in_withheld_time_sql("e", true)` in the NOT EXISTS of `free_locations` (excluding the stay being released).
- 成果物: crates/server/src/withhold.rs:435
- 根拠: A merged stay C has 'user:span' and its time is wider than any span. The user releases an overlapping stay. Location rows in C's wider time get their mark cleared, but C is still withheld. A late arrival or the next rebuild marks the same time again. Until then those rows count as releasable (satellite-visible) while sitting inside a withheld stay.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D18 —— 再現した（`st24_settle_release_keeps_locations_inside_a_marked_stays_time`: 印を持つ c の時間に入る位置が、重なる d を外すと印を失い、同じ時刻に後から届いた位置には印が付いた）。`free_locations` の残す判定を `in_withheld_time_sql("e", true)`（付ける側と同じ）にし、外す滞在と吸収された滞在の印を片付けた後に呼ぶ順にした（外れた滞在の時間は残す理由に数えない）。D18（仮）を書き直した。既存の `st24_stay_release_keeps_locations_inside_another_active_span` は新しい判定に合わせ、first が重なりで印を保つ間はその時間の位置も保ち、second・first を順に外すと外れることまでを assert にした
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R42. Records can end up with a mark nobody can remove. `release_stay` re-inserts the parts of a cut span that fall outside the stay's current time as new active spans, still carrying the old `stay_id`. If the stay has shrunk since it was marked, no live stay covers those leftover spans. Records inside them return 409 from `release`, and `stays_holding` gives an empty `stays` list, so the UI has no stay to point the user at. Fix: drop leftover pieces that no live stay overlaps, or make `stays_holding` and the 409 path offer a way to release spans that have no stay.
- 成果物: crates/server/src/withhold.rs:496
- 根拠: Stay X (10:00-12:00) is marked 'user', so span 10:00-12:00 exists. A rebuild shrinks X to 10:00-11:00 with the same id. The user releases X, which re-inserts span 11:00:00.000001-12:00. Locations at 11:30 stay 'user:span'. Releasing one of them gives 409 `{stays: []}` every time.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D39 仮 —— 再現した（`st24_settle_release_of_a_shrunk_stay_keeps_the_part_outside_strictly`: 10:00〜12:00 で付けた滞在が同じ識別子で 10:00〜11:00 に縮んだ後に外すと、11:30 の位置は `user:span` のまま、1 件で外すと 409・`stays` が空）。外す側（外に残る部分も外す）は、外す確認の文が示す今の滞在の時間を越えて衛星へ出る。残す側は外へ出るものが増えず、印・台帳・時間帯が残るので後から外す口を足せる（D17（仮）の「残るもの」と同じ型）。失わない側の残すを仮で選び、design に D39（仮）、台帳に `provisional.py add … --id D39 --source review/code.md#R42`。`withhold.rs` の `release_stay` の説明に残す規則を書き、試験は残す振る舞いを固定した
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R43. An updated record does not get marks re-checked. The withhold hooks (`mark_ingested`, `inherit_fold_mark`, `inherit_idle_pair_mark`) only run when `row.is_some()`, which means a new insert. An update by external id (`Update::Applied`) rewrites `event_time` and `content_hash` but never re-evaluates the mark. Fix: after an applied update, run `mark_arrivals` (only=id) and the fold-mark inheritance for the updated row too, or say explicitly that updates are out of scope.
- 成果物: crates/server/src/lib.rs:2117
- 根拠: An external-id record updated to a time inside an active withhold span stays unmarked, so it is exposed. An update that moves `content_hash` into a group whose rows have a 'user' mark shows up as withheld in `/day/records` (window `min`). The row itself has no mark, so anything that reads per row (export, satellites) treats it as releasable.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D20 —— 再現した（直す前は、外部識別子の更新で内容ハッシュが印のある仲間に入った行が印なしで残った）。`withhold::recheck_updated` を足し、取り込み口（`lib.rs`）が `Update::Applied`・`Settle::InTx` のとき、書き換えた後の行で同じまとまりのうちに呼ぶ: 時間帯・印のある滞在の時間への移動（`mark_ingested`）・離席の対・仲間の 1 件の印の継承、加えて 1 件の印を持つ行が印の無い仲間に入ったら仲間にも付ける。試験 `st24_settle_update_into_a_marked_fold_inherits_the_mark`・`st24_settle_update_of_a_marked_row_into_a_fold_marks_the_companions`（取り込み API を通す）・`st24_settle_update_moving_a_location_into_a_span_marks_it`（時刻の移動）。D20（仮）の「残るもの」（R35）を直した形に書き換えた（見直しは足すだけで外さない）
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R44. `/day/records` can show a mark state that disagrees with what the API acts on. The window `min(withheld_by) OVER (PARTITION BY logical_source, content_hash)` only sees rows that are in `event_live` and inside the requested time range. `withhold::fold_group` also includes deleted rows and rows of the same hash at any time. Fix: compute the shown mark with the same set of rows as `fold_group` (for example a subquery over `core.event` by hash), or limit `fold_group` to the rows the reader can see.
- 成果物: crates/server/src/day_records.rs:514
- 根拠: Two rows share a content_hash and one is deleted with 'user'. The screen shows the live row as unmarked. Withholding it then also re-marks the deleted row, and releasing it releases both. Visits in `fold_visits` are merged only within the fetched range, so the shown marks can differ from what the API changed.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D16 —— 再現した（`st24_settle_day_records_read_the_mark_from_the_whole_fold`: 同じ内容ハッシュの消した行だけが `user` を持つと、1 日の並びは今読める行を印なしと出し、外すと消した行の印も外れた）。`day_records` の読み出しの SQL を `fetch_sql()` にし、印を `withhold::fold_group` と同じ 2 つの畳み方（`folded_by_hash_sql`・`folded_visit_sql` を共有）で `core.event` の全部（消した行・範囲の外を含む）から読む相関の副問い合わせにした。D16（仮）に書いた。`st25_read_sql_uses_source_time_index`（論理ソースが索引条件に乗る）は緑のまま
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）

## R45. Withholding a stay that already has a span mark returns 0. `put_user_mark` returns false when it raises 'user:span' to 'user', so `withhold` answers `{withheld: 0}` even though the stay now has its own mark and a new span. Fix: count the raise to 'user' as 1, or document that 0 means "already withheld" and make sure callers do not read 0 as a failure.
- 成果物: crates/server/src/withhold.rs:771
- 根拠: The user presses 出さない on a stay shown as 'user:span' (merged by a rebuild). The API returns `withheld: 0` while it creates a new span and changes the row to 'user'. Anything that checks `withheld > 0` treats the request as having done nothing.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 件数 0 は design D21（仮）の決定どおり（「`withheld_by` が `'user:span'` なら `'user'` に移し…台帳に行を積む（件数 0）」）。D16 の API の件数も「指定した 1 件だけを数える」で、新しく印が付いた行を数える。試験 `st24_span_releasing_a_user_mark_in_the_widened_part_keeps_the_stay_mark`（`withhold_tests.rs`）がこの 0 を固定している。応答を読む画面は付ける側で件数を読まない: `RecordMarks.tsx` の `apply` は付ける（`to`）なら件数を見ずに印を立て、`MarkControl.tsx` の `onChange(now, count)` を受ける `DayView.tsx` の `onStayWithheld` は `now || count > 0` で付けたときは件数を見ない。件数 0 を失敗と読む呼び手は無い
- 判定: ADDRESSED（re-review 5 @14de408b2548398c7d9be9df5ee0080753296cf1）
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## final review 3 回目（cea2252..a573065）

この回で読んだもの:
- 前の席の指摘 R1〜R45 と、その処置と判定
- 直前の処置の commit `14de408b2` の差分。`withhold.rs` は全文、`lib.rs` の取り込みのフック、`day_records.rs`、`deletion.rs`、`stay_store.rs`
- 移行・grants と、画面の印の部品

結論はコードを読んで出したもので、試験は走らせていない。

申し送り「st17-daily-feeling R18 — 主観の既定の感度はコードの分岐で持っている」は、1 回目の final review で対応済みと判断している。開始の後に増えた申し送りは「st38-satellite-kind-approvals review/deep.md R4 — 「出さない」の印を外す確認を、承認と同じ形に揃える」で、R47 に書く。

## R46. R43 の処置（`recheck_updated`）で、外部識別子の更新の経路だけ錠の順が逆になった。先に行ロック、後で印の錠を取る。印の API と同時に走ると deadlock する
- 成果物: crates/server/src/lib.rs:2144 / crates/server/src/withhold.rs:1091 / crates/server/src/withhold_tests.rs
- 根拠:
  - 外部識別子の更新では、`apply_external_update`（lib.rs:2029 付近）が既存の行 R を UPDATE する。このため取り込みのトランザクションは R の行ロックを持つ。
  - その後で `recheck_updated` が、`mark_ingested`→`mark_arrivals`（位置のとき）か `inherit_fold_mark`（滞在以外のとき）の中で初めて `lock_user` を取る。
  - 同じ時に本人が R（または R の畳む仲間・離席の対）で「出さない」か「外す」を押すとする。API 側は `target_row` で `lock_user` を取ってから、R を `FOR UPDATE` で待つ。仲間なら `fold_group` / `idle_pair` の `FOR UPDATE` で待つ。
  - その結果、2 つのトランザクションがお互いの錠を待つ。advisory lock も deadlock の検出の対象なので、どちらかが 40P01 で落ちる。取り込みなら 500（`ingest.update_withhold`）になり、API なら画面に失敗が出る。
  - R43 より前は、新しく入った行だけがフックを通った。その行はまだ commit されておらず他から見えないので、この循環は起きなかった。この branch は錠の順（滞在の錠 → 印の錠 → 行ロック）を規則にしていて、同じ種類の R10・R16 は直している。
  - コードを読んで確かめた。実行はしていない
- kind: technical
- 提案: 取り込みが外部識別子の更新に当たり、`settle == Settle::InTx` のときは、`apply_external_update` の前に `withhold::lock_user(&mut tx, req.user_id)` を取る。`recheck_updated` の中の錠は取り直すだけになる。更新のときだけ取るので、新しく入る行の取り込みには費用が戻らない（R20・R28）。試験は既存の `holder` を使う型にする。印の錠と R の `FOR UPDATE` を持たせたまま更新を送り、両方が成功することを見る
- 処置: fixed D20 —— 再現した（新しい試験 `st24_settle_update_takes_the_withhold_lock_before_the_row_lock`: 印の錠を持たせたまま外部識別子の更新を送ると、直す前は更新が既存の行を書き換えて行ロックを持ったまま錠を待ち、付け外しの側の `FOR UPDATE NOWAIT` が落ちた（ロックを外して確かめた）。取り込み口（`lib.rs`）で、更新に当たり `Settle::InTx` のときは `apply_external_update` の前に `withhold::lock_user` を取るようにした。`recheck_updated` の中の錠は取り直しで素通りする。新しく入る行と書庫の格納には錠を足していない（R20・R28）。D20（仮）と `recheck_updated` の説明に錠の順を書いた。試験は直した後に緑
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R47. 申し送り「st38-satellite-kind-approvals review/deep.md R4 — 「出さない」の印を外す確認を、承認と同じ形に揃える」に応えていない。印を外すときの確認は「印を外しますか」＋外す / やめる だけで、合言葉を入れ直さない
- 成果物: web/src/MarkControl.tsx / web/src/RecordMarks.tsx / crates/server/src/withhold.rs:1188
- 根拠:
  - docs/handoff/ST24.md の上の見出しの節は、印を外す確認を ST38 の承認と同じ形にするよう求めている。同じ形とは、今の合言葉を照合し、ログインの口と失敗の数えを共有し、回数を制限し、読み出しの記録に合言葉を残さないこと。理由は PERM-9 の 2 つの操作で確認の強さがそろわないと、ログインしたままの携帯を拾った人が弱い側から記録を外へ出せるから。
  - ST24 の外す口（withhold.rs:1188 付近）は、画面のログインだけを通す（D6）。画面の確認は、deep.md Q3 で本人が選んだ短い確認（「印を外しますか」＋外す / やめる）。
  - この申し送りは ST24 の深掘りの答え（2026-12-03 record）と同じ頃に届いた。本人の Q3 の答えは、申し送りの求めを知らずに出されたものかもしれない。
- kind: premise
- loss: exported —— 合言葉の入れ直しにすると、本人が Q3 で選んだ「短く確かめるだけ」の手軽さを失う。今の形のままでは、PERM-9 の 2 つの操作の確認の強さがそろわず、ログインしたままの端末からは印を外して記録を衛星へ出せる
- 提案: 本人に返して決める。(a) 外す確認を ST38 の承認と同じ合言葉の入れ直しにする。web_session.rs の今の合言葉の照合を使う（ST38 D13 と同じ）。(b) Q3 の短い確認のまま残す。その場合は、確認の強さがそろわないことを design に書き、ST38 への申し送りで返す
- 処置: escalated —— 本人に返し、`deep.md` 第 5 回 Q7 で答えを得た（「今のまま（短い確認）」。推奨と違う選択肢、ST38 の申し送りを知ったうえで）。外す確認は Q3 の「<対象>の印を外しますか。」＋外す / やめる のまま、外す口も画面のログインだけ（D6）で、合言葉の照合は足さない。`web/src/MarkControl.tsx` / `web/src/RecordMarks.tsx` / `crates/server/src/withhold.rs` は変えない。答えは `spec --answers Q7` で写した（b2b39c292）: design に本人の決定 D40 と Risks（確認の強さがそろわないこと・ログインしたままの端末から印を外して衛星へ出せる残り）、`specs/browsing-views/spec.md` の導出元、ST38 へ「そろえないことにした」（`docs/handoff/ST38.md`）。loss（exported）は本人が引き受けたので、この指摘は人間の答えで閉じる（escalated のまま）

## R48. Task 12 の F1 が残っている。D38 は本人が第 4 回 Q6 で決めた仮でない決定なのに、コードの説明が `D38（仮）` のまま
- 成果物: crates/server/src/withhold.rs:1039 / crates/server/src/withhold.rs:1124 / crates/server/src/withhold_tests.rs:2621 / crates/server/src/withhold_tests.rs:2686 / crates/server/src/withhold_tests.rs:2813 / crates/server/src/lib.rs:2132 / crates/server/src/stay_store.rs:1057 / crates/server/src/stay_store.rs:1083 / crates/server/src/stay_store.rs:1122
- 根拠: design.md の D38（223〜225 行付近）は、Q6 の答えとして決めたもの。`.superpowers/sdd/st24-task-12/task-12-findings.md` の F1 が同じことを指摘しているが、まだ直っていない。後から読む人が、本人に返す仮の決定と取り違える
- kind: technical
- 提案: 9 か所の `D38（仮）` を `D38・Q6` に直す
- 処置: fixed D38 —— 9 か所の `D38（仮）` を `D38・Q6` に直した（`withhold.rs`・`withhold_tests.rs`・`lib.rs`・`stay_store.rs`）。`withhold_tests.rs` の 1 か所は元が `D38（仮）・Q6` だったので重ならないよう `D38・Q6` にした。`grep -rn 'D38（仮）' crates/` は 0 件
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R49. Task 12 の F2 が残っている。後から届いた行が同じ content_hash で保存されたことを、試験が assert していない
- 成果物: crates/server/src/withhold_tests.rs:2815
- 根拠: `st24_settle_same_hash_row_arriving_later_inherits_the_mark_on_both_paths` は、`api_row`・`archive_row` が `first` と同じ `content_hash` で保存されたことを見ていない。ハッシュの作り方が変わって割れると、この試験は「継がない」で落ちる。そのとき、原因が畳み方なのか継承なのかを見分けられない（task-12-findings.md F2）
- kind: technical
- 提案: `SELECT content_hash … WHERE id = ANY(...)` で 3 行のハッシュが一致することを 1 行 assert する
- 処置: fixed D38 —— `st24_settle_same_hash_row_arriving_later_inherits_the_mark_on_both_paths` に、`first`・`api_row`・`archive_row` の `content_hash` を `SELECT DISTINCT content_hash … WHERE id = ANY($1)` で読み、1 つ（最初の行のハッシュ）だけであることの assert を足した。試験は緑
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R50. `recheck_updated` に渡す「書き換えた後の行」が、DB の行でなく届いた要求の値（`req.clone()`）になっている
- 成果物: crates/server/src/lib.rs:2145 / crates/server/src/withhold.rs:1091
- 根拠: 判定に使う値の出どころが DB の行ではない。`is_located_arrival` は `req.raw` を見て、`inherit_idle_pair_mark` は `req.payload` を見る。今は、保存の時に payload を正規化した値と要求の値の差がこれらの判定に効かないので、実害はない。ただ、正規化が増えると、保存した行と判定がずれる（確かさ 1）
- kind: technical
- 提案: 書き換えた後の行を DB から読み直して渡す。または `recheck_updated` の説明に「要求の値が保存した値と判定上同じであること」を前提として書く
- 処置: fixed D20 —— 取り込み口（`lib.rs`）で、`recheck_updated` に渡す行の時刻・本文・payload・終わりを、書き換えた後の `core.event` の行から読み直して入れるようにした（識別子は前から DB の行）。`recheck_updated` の説明と D20（仮）に書いた。R43 の 3 本の試験（取り込み API を通す 2 本と時刻の移動）は緑
- 判定: ADDRESSED（re-review 6 @b7e41df906747d9ab5519c2bed64f59a378a6d0c）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## final review 4 回目（cea2252..786c4e2）

この回で読んだもの:
- 前の席の指摘 R1〜R50 と、その処置と判定
- 前回からの差分 `5cb508050` の全部と、docs の commit（deep.md 第 5 回 Q7・design D20 / D40・Risks・browsing-views の導出元・handoff ST24 / ST38）
- `lib.rs` の `ingest_request` の 1700〜2200 行と、`withhold.rs` の 60〜1200 行のほぼ全部
- `stay_store.rs` の錠の部分、移行 202612030900 の up と down、grants
- task-12 の帳簿。F1・F2 は R48・R49 で直っていた。F3 は範囲外。⚠️ と parked の行は無い

reviewer が HEAD でサーバの試験の全体を走らせた。lib は 2176 passed・3 ignored、server_startup は 53 passed で、rc=0 だった。R29 の「全体の緑の証跡が無い」は、これで HEAD について埋まった。

申し送りは 2 つとも前の回で扱った。「st17-daily-feeling R18 — 主観の既定の感度はコードの分岐で持っている」は 1 回目の final で対応済みと判断した。「st38-satellite-kind-approvals review/deep.md R4 — 「出さない」の印を外す確認を、承認と同じ形に揃える」は R47 で扱い、本人の答え（第 5 回 Q7）で閉じた。

## R51. R46 の直しで、外部識別子の更新と新しい行の取り込みの間に新しい deadlock ができた。同じ利用者・同じソース・同じ日の取り込みが並ぶと、片方が 500 になる
- 成果物: crates/server/src/lib.rs:2033 / crates/server/src/lib.rs:2075 / crates/server/src/withhold_tests.rs / openspec/changes/st24-withhold-from-satellites/design.md
- 根拠:
  - 更新の経路（`Settle::InTx`）は次の順に錠を取る。
    1. lib.rs:2033 で印の錠（`withhold::lock_user`）
    2. `apply_external_update` で行の UPDATE
    3. lib.rs:2075 で `core.coverage` の upsert。`ON CONFLICT DO UPDATE` は、加える数が 0 でもその日の coverage の行をロックする
  - 新しい行の取り込み（`Settle::InTx` の滞在以外の全部）は次の順に取る。
    1. INSERT
    2. lib.rs:2075 で coverage の行ロック
    3. `inherit_fold_mark` の中で印の錠。位置の記録なら `mark_ingested` の中で取る
  - 2 つの経路で順が逆なので、互いの錠を待つ。直す前（R46 の前）は、更新も印の錠を最後（`recheck_updated` の中）に取っていたので、順がそろっていた。
  - 普通の運用で起きる。`c02-browser-history` は `external_id_kind='record'` で、end_time が変わっただけで `is_update` が真になる。2 台の PC が同じ日の閲覧履歴を同時に送れば、「片方は訪問の更新、もう片方は新しい訪問」という組ができる。片方が 500 になり、まとめ送りの全体を送り直すことになる（D20）。外へは漏れない。R10・R16・R46 と同じ種類の不具合。
  - reviewer が、壊していない HEAD を `/tmp` の worktree に取って再現した。
    - 更新は本物の取り込みで送った。新しい行の側は、coverage の同じ upsert を打ってから `lock_user` を呼んで模した。
    - HEAD では、更新の取り込みが 500（`Refusal(Response { status: 500 …`）になった。
    - lib.rs:2033 の錠を外すと、同じ試験は ok になった。
    - SQLSTATE（40P01）は取っていない。
  - re-review 6 は、5cb508050 を「New Breakage: None」と判定している。この再現と食い違う。
  - D20（仮）と `recheck_updated` の説明は「印の錠 → 行ロック」と書いている。実際は、新しい行のどの経路でも、coverage の行ロックを印の錠より先に取っている。
- kind: technical
- 提案:
  - coverage の upsert と `touch_started_on` を、更新のブロックより前に移す（`folded` を求めた直後、`let mut outcome` の前）。件数は `row.is_some()` だけで決まるので、前に移しても値は変わらない。こうすると、更新は「coverage → 印の錠 → 行」、新しい行は「coverage → 印の錠」の順になり、2 つの経路の順がそろう。reviewer が `/tmp` で試した。`-- review4_ st24_ ingest` の 255 本は通ったが、全体は走らせていない。
  - 本番のコードで `core.coverage` に書くのは lib.rs:2075 の 1 か所だけ。
  - 次の直し方は採らない。lib.rs:2033 の錠を外すと R46 が戻る。どの取り込みでも最初に印の錠を取ると、R20・R28 で省いた費用が戻る。
  - 錠の順「coverage → 滞在の錠 → 印の錠 → 行ロック」を、D20 と lib.rs の注記の 1 か所に正本として書く。
  - 回帰試験を `withhold_tests.rs` の `mod resettle` の R46 の試験の隣に置く。形は次のとおり。
    1. 最初の行を取り込む。
    2. 別のトランザクションで、同じ日の coverage の upsert を打つ。
    3. 同じ外部識別子の更新を spawn する。
    4. その別のトランザクションで `lock_user` を取る。
    5. 両方とも成功することを見る。
  - 待ちは sleep で済ませず、`pg_locks` で確かめる（R52）。
- 処置: fixed D20 —— 再現した（新しい試験 `st24_settle_update_writes_coverage_before_the_withhold_lock`: 最初の行を取り込み、別のトランザクションでその日の `core.coverage` の行を持たせたまま同じ外部識別子の更新を送り、更新がその錠を待つのを `pg_blocking_pids` で確かめてから印の錠を取る。直す前の `lib.rs` では更新の取り込みが 500 になって落ちた）。取り込み口（`lib.rs` の `ingest_request`）で、稼働記録（`core.coverage` の upsert と `touch_started_on`）を `folded` を求めた直後・更新の判定より前に移した。件数は `row.is_some()` だけで決まるので値は変わらない。錠の順「稼働記録の行 → 滞在の錠 → 印の錠 → 記録の行ロック」を `lib.rs` の稼働記録の注記と D20（仮）に正本として書いた。`lib.rs` の更新の錠（R46）は残した。試験は直した後に緑
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R52. R46 の錠の順の試験は、遅い環境では何も確かめずに通りうる
- 成果物: crates/server/src/withhold_tests.rs:3796
- 根拠: `st24_settle_update_takes_the_withhold_lock_before_the_row_lock` は、500ms の sleep で「更新が印の錠を待っている状態」になるのを待つ。その間に更新が錠まで進んでいないと、`!is_finished()` の確かめも `FOR UPDATE NOWAIT` の確かめも素通りになり、試験は通ってしまう。誤って落ちることはない。ただし、壊れていても緑になりうる。R51 の回帰試験を同じ形で書くと、同じ穴を持つ。
- kind: technical
- 提案: `pg_locks` で、更新の接続が advisory lock を待っている（`granted = false`）ことを確かめるまで待つ。上限の時間を置き、超えたら落とす。それから NOWAIT を打つ。R51 の試験も同じ形にする。
- 処置: fixed D20 —— sleep を外し、`withhold_tests.rs` の `mod resettle` に `wait_blocked_by`（別のプールで `pg_stat_activity` と `pg_blocking_pids` を引き、holder の錠を待つ接続が現れるまで待つ。30 秒で落とす）を足して、R46 の試験と R51 の試験の両方をこの形にした。R46 の試験は、`lib.rs` の更新の錠を外すと `FOR UPDATE NOWAIT` が 55P03 で落ちることを確かめた（確かめた後に戻した）
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）

## R53. `withhold.rs:1125` の「D38・Q6の書庫の置き場」で、空白が抜けている
- 成果物: crates/server/src/withhold.rs:1125
- 根拠: R48 の置き換えで「D38（仮）の」が「D38・Q6の」になり、続く語との間の区切りが無くなった。re-review 6 も同じことを書いている。
- kind: technical
- 提案: 「D38・Q6 の書庫の置き場」にする。
- 処置: fixed D38 —— `withhold.rs` の `inherit_fold_marks` の説明を「D38・Q6 の書庫の置き場」にした
- 判定: ADDRESSED（re-review 7 @87080b28c903b85993bdb9664e88af4d3ce930cd）
