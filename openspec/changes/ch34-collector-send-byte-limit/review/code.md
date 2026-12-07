<!-- 処置の判定: re-review -->
# CH34 code-verify（`ch34-collector-send-byte-limit`。HEAD a548ff777）

## 申告と実測

申告: tasks の `[x]` 10/11（1.1〜9.1。10.1 は人間の確認待ち・物理 realdata で未チェックのまま）。検証コマンド 19 本。

| # | 項目 | 検証コマンド（要点） | 申告 | 実測 |
|---|---|---|---|---|
| 0 | 1.1 | `cargo test -p ashiato-server ch34_` ＋ `--list` ≥3 | rc=0 | rc=0（3 passed） |
| 1 | 1.1 | `cargo test -p ashiato-server st54_` | rc=0 | rc=0 |
| 2 | 2.1 | `cargo test -p ashiato-collector-windows ch34_batch_` ＋ ≥6 | rc=0 | rc=0 |
| 3 | 2.1 | `… sender::` | rc=0 | rc=0 |
| 4 | 3.1 | `… ch34_too_large_` ＋ ≥11 | rc=0 | rc=0 |
| 5 | 3.1 | `… sender::` | rc=0 | rc=0（46 passed） |
| 6 | 4.1 | `… ch34_notice_` ＋ ≥7 | rc=0 | rc=0 |
| 7 | 4.1 | `… contract_notice` | rc=0 | rc=0 |
| 8 | 5.1 | `… ch34_vanished_` ＋ ≥6 | rc=0 | rc=0 |
| 9 | 5.1 | `… history::` | rc=0 | rc=0 |
| 10 | 6.1 | `scripts/quiet-run smoke -- tools/smoke.sh` | rc=0 | rc=0。ログ 501 行目に `== Scenario: 2.5 MB ぶん…`、道具の stderr は `bytes=2500988 rounds=3 statuses={200: 3} left=0` |
| 11 | 6.1 | grep の印 ＋ `cargo build --example send_byte_limit_smoke` | rc=0 | rc=0 |
| 12 | 7.1 | gradle `*Ch34SenderTest*` ＋ XML の testcase ≥14 | rc=0 | rc=0 |
| 13 | 7.1 | gradle `:app:testDebugUnitTest`（全体） | rc=0 | rc=0 |
| 14 | 8.1 | `! grep -rqF "サーバが受け取らない記録" collector-android/app/src/main` | rc=0 | rc=0 |
| 15 | 8.2 | gradle `*Ch34RetentionTest*` ＋ ≥14 | rc=0 | rc=0（XML: tests=15 failures=0） |
| 16 | 8.2 | gradle `*Retention*` `*SegmentStore*` `*Outbox*` | rc=0 | rc=0 |
| 17 | 9.1 | 契約の文書の grep 3 つ | rc=0 | rc=0 |
| 18 | 9.1 | `python3 scripts/check_scenarios.py . ch34-collector-send-byte-limit` | rc=0 | rc=0（`scenarios: OK`） |

**実測: 19/19 一致。** 申告のコマンドはどれも実在し、rc=0 になる。ずれは「コマンドが通るか」ではなく、通った試験が何を守っているかに出た（R1〜R4）。

壊した実験（作業ツリーには触らず、`git archive HEAD` の複製で 1 つずつ壊して戻した。PC は `cargo test -p ashiato-collector-windows --lib`、サーバは `cargo test -p ashiato-server ch34_`、携帯は `:app:testDebugUnitTest` 全体。落ちた回の出力では 947 本。通った回はどれも `> Task :app:compileDebugKotlin` と `> Task :app:testDebugUnitTest` が実行され（UP-TO-DATE・FROM-CACHE でない）、`BUILD SUCCESSFUL`）:

| 印 | 壊したもの | 結果 |
|---|---|---|
| P1 | PC `BATCH_BODY_FLOOR_BYTES` 65_536 → 32_768 | 落ちた（`ch34_too_large_byte_limit_stays_above_the_floor`） |
| P2 | PC `VANISHED_PER_RECORD` 600 → 1000 | 落ちた（256 KiB の試験 2 本） |
| P3 | PC 束の測り方 `.len()` → `.chars().count()` | 落ちた（`ch34_batch_multibyte_is_measured_in_bytes`） |
| P4 | PC 413 の次の束のバイト `b / 2` → `b`（sender.rs:292） | **通った（484 passed）** → R2 |
| P5 | PC 413 の次の束の件数 `n / 2` → `n`（sender.rs:292） | **通った（484 passed）** → R2 |
| P6 | PC `eligible` の段で `too_large` を外さない | 落ちた（3 本） |
| P7 | PC 契約の版の通知の日数から送らない行を外さない | 落ちた |
| P8 | PC 取得の契機に未送信の「消えた」訪問を渡さない | 落ちた（`ch34_vanished_runtime_does_not_queue_a_visit_already_unsent`） |
| P9 | PC 1 件の束の 413 で `too_large` に入れない | 落ちた（3 本） |
| S1 | サーバの層を `INGEST_BODY_LIMIT_BYTES - 1` に | 落ちた（ちょうどの試験） |
| S2 | サーバの `/ingest` の層を外す | 通った —— 既定の値が同じ 2,097,152 なので design D3 のとおり。指摘にしない |
| A1 | 携帯 `LocationService.kt:813` の `Retention(… held = tooLargeLedger::ids)` を外す | **通った（rc=0）** → R1 |
| A2 | 携帯 `LocationService.kt:1135` の `heldLedger = tooLargeLedger` を外す | **通った（rc=0）** → R1 |
| A7 | 携帯 `LocationService.kt:824` の `RetentionNotifier(… held = tooLargeLedger::ids)` を外す | **通った（rc=0）** → R1 |
| A3 | 携帯 `Retention.enforce` の 90 日の側に `emptySet()` を渡す | 落ちた（4 本） |
| A4 | 携帯 `MIN_BATCH_BYTES` 65_536 → 32_768 | 落ちた |
| A5 | 携帯 `encodeToByteArray().size` → `length` | 落ちた |
| A6 | 携帯 台帳の起動時の読み込みを消す | 落ちた（2 本） |
| A8 | 携帯 `nextCountCap = maxOf(1, batch.size / 2)` → `batch.size`（Sender.kt:444） | **通った（rc=0）** → R2 |
| A9 | 携帯 `nextByteCap = bodyBytes / 2` → `bodyBytes`（Sender.kt:445） | **通った（rc=0）** → R2 |

サーバの S1・S2 は 1 回目に DB が止まっていて（`tools/smoke.sh` の後片付けで落ちていた。`Connection refused`）落ちたので、`tools/db.sh up -d --wait db` と `tools/db-roles.sh` の後に、壊さない複製（S0: 3 passed）で土台を確かめてから走らせ直した。上の S1・S2 は走らせ直した結果。

## R1. 携帯の Q1（送れない記録を 90 日で捨てない）の本番の配線が、どの試験にも固定されていない
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt` / `collector-android/app/src/test/kotlin/dev/ashiato/collector/Ch34RetentionTest.kt`
- 根拠: 複製で `LocationService.kt:813`（`Retention` に `held = tooLargeLedger::ids`）・`:1135`（記録の送り手に `heldLedger = tooLargeLedger`）・`:824`（`RetentionNotifier` に `held`）を 1 つずつ外し、`./collector-android/gradlew -p collector-android :app:testDebugUnitTest` を走らせると、3 つともどれも **rc=0**（`> Task :app:testDebugUnitTest` が実行され `BUILD SUCCESSFUL`。同じ全体は落ちた回の出力で 947 本）。
  `:1135` を外すと本番では台帳に 1 行も書かれない。台帳が空なので、送らない印の記録は 90 日の側で捨てられる（本人の決定 Q1 の反対。捨てた記録は戻らない）。
  `Ch34RetentionTest.kt:34-41` は `Retention(… held = ledger::ids)` を試験の中で自分で組み（注記「本番の配線と同じ」）、起動し直しも「台帳と `Retention` を作り直す」で表している。そのため、Scenario「携帯で起動し直しても、送れない記録は積んでからの日数で捨てられない」「携帯で起動し直しても、常駐の通知に送れない記録の件数が出る」は「携帯の収集アプリが起動し直し、起動の時点の上限の見回りが走る」と主張しているのに、試験はアプリの階層を通っていない。
  `grep -rn "tooLargeLedger\|too-large-held\|TooLargeLedger" app/src/test app/src/androidTest`（Ch34RetentionTest を除く）は 0 件。`maintainForTest()` で `LocationService` を作り直す試験の型はもうある（`LocationServiceTest.kt:586` の `reborn.maintainForTest()`）。PC 側の同じ型は b0dd85778 で Runtime 越しに固定してある。
- kind: technical
- 提案: Robolectric で `LocationService` を通す試験を足す。送らない印の付いた記録を作り（1 件の束で 413）、時計を 120 日進め、サービスを作り直して `maintainForTest()` の後もその記録が未送信に残ること、常駐の文言に「送れない大きな記録 1 件」が出ることを見る。A1・A2・A7 のどれを外しても落ちる形にする。
  同じ型で、「…端末の空きを守る規則で捨てられると、常駐の通知から件数が消える」の試験（`Ch34RetentionTest.kt:218`）も、本番の `LocationService.onRecordsDropped` でなく試験の helper の `onDropped` を通っている（読んだだけで、壊していない）。足す試験の範囲に入れる。
- 処置: fixed 8.2 —— 本物の `LocationService` を通す Robolectric の試験 `Ch34LocationServiceTest.kt` を足した（1 件の束の 413 で印 → 起動し直して 120 日 → 見回りの後も未送信に残り、常駐の文言に「送れない大きな記録 1 件」。2 GB の側で捨てると件数が消え、起動し直しても戻らない）。A1・A2・A7 はそれぞれ落ちる。`onRecordsDropped` の台帳外しは送り手の `forgetTooLarge` と二重の経路で、両方を外すと落ちる
- 判定: ADDRESSED（re-review 1 @73deb221bd3a43225f3be028e13428e1b3d128f9）
- 判定: ADDRESSED（re-review 2 @fd0c0972d141d4278c32ab88751263f5ea67ada2）
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## R2. 413 の次の束を「件数を半分・バイトを半分」にする規則は、どちらを外しても試験が通る（PC・携帯）
- 成果物: `crates/collector-windows/src/sender.rs` / `collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt` / 両方の 413 の試験
- 根拠: PC の `sender.rs:292` の `(n / 2).max(1)` を `n.max(1)` にしたもの（P5）、`self.byte_limit.min(b / 2)` を `self.byte_limit.min(b)` にしたもの（P4）は、どちらも `cargo test -p ashiato-collector-windows --lib` で **rc=0（484 passed）**。
  携帯の `Sender.kt:444`（`batch.size / 2` → `batch.size`。A8）と `:445`（`bodyBytes / 2` → `bodyBytes`。A9）も `:app:testDebugUnitTest` で **rc=0**。
  理由: Scenario「413 で断られた束は、次の契機で件数とバイト数を半分以下にして送る」の試験（`sender.rs:1371` `ch34_too_large_halves_the_next_batch`、`Ch34SenderTest.kt:178`）は、同じ大きさの行（898・900 バイト）だけを使う。2 件以上の束の 413 で覚える上限 `max(65_536, min(B, b/2))` = 90,000 だけで、件数もバイトも半分に収まってしまう。
  束は先頭から詰めて、上限を超える最初の行で切る（PC も携帯も）。そのため、次の 1 回だけの半分の規則（design D5）が独立に効くのは次の 2 つの並びだけで、どちらの試験も無い。同じ詰め方を python で再現して数を追った。
  (a) 件数: 小さい行が先で大きい行が後ろ。例は 100 バイト × 150 件の後に 5,000 バイト × 50 件で、断られた束は 200 件・265,201 バイト。次の束は規則ありで 100 件、件数の規則なしで 173 件。
  (b) バイト: `b/2 < 65,536` で、大きい行が先。例は 20,000 バイト × 2 件の後に 1,000 バイト × 10 件で、断られた束は 12 件・50,013 バイト。次の束は規則ありで 1 件・20,002 バイト、バイトの規則なしで 6 件・44,007 バイト（b/2 = 25,006 を超える）。
- kind: technical
- 提案: 上の (a)（次の要求が `n/2` 件以下）と (b)（次の要求の本文が `b/2` 以下）の試験を、PC と携帯の両方に足す。足した試験は、P5・A8（件数）と P4・A9（バイト）でそれぞれ落ちることを確かめる。
- 処置: fixed 3.1 —— (a)（小さい行が先）と (b)（大きい行が先・b/2 < 65,536）の試験を PC（`sender.rs` の `ch34_too_large_next_batch_halves_the_count_on_its_own` / `…_bytes_on_its_own`）と携帯（`Ch34SenderTest.kt`）に足した。P5・A8 で件数の試験が、P4・A9 でバイトの試験が落ちる
- 判定: ADDRESSED（re-review 1 @73deb221bd3a43225f3be028e13428e1b3d128f9）
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## R3. 413 の次の束で、先頭の 1 件が断られた束の半分を超えると、その 1 件を単独で送り「バイト数の半分以下」を破る（PC で再現）
- 成果物: `crates/collector-windows/src/sender.rs:313` / `specs/desktop-collection/spec.md`（Requirement「…束を小さくして後ろを流す」）
- 根拠: 複製の `sender.rs` の tests に一時の試験を足して走らせた（`cargo test -p ashiato-collector-windows --lib zz_scratch -- --nocapture`、rc=101）。未送信は 900,000 字の行と 100,000 字の行の 2 件で、送り先は 1 回目だけ 413 を返す。
  要求は `SCRATCH seen(count,bytes)=[(2, 1000967), (1, 900484)]` で、413 の次の束は 900,484 バイト（断られた束の半分 500,483 を超える）。
  `sender.rs:313` の `if batch.is_empty() && bytes + len > byte_cap { batch.push(c); … }` が、半分の規則（`byte_cap = min(byte_limit, b/2)`）の下でも先頭を単独で載せるため。
  spec の本文は「413 の次の契機の束を…断られた束の本文のバイト数の半分以下にし」で例外を持たず、「先頭の 1 件だけで束の上限を超え…その 1 件だけを送る」の「束の上限」は 1,048,576 を指す。束は前と同じでなく、413 なら 1 件の束として送らない印が付くので、記録は失われない。
  携帯の `cutToBytes`（`Sender.kt:315`。先頭は `byteLimit` を見ずに載せる）も同じ形をしているが、携帯では走らせていない。
- kind: conflict
- 提案: どちらかに揃える。spec に「半分の規則の下でも、先頭の 1 件が半分を超えるときはその 1 件だけを送る」と例外を足すか、実装を変えてその行を飛ばし、後ろを半分以下で送るか。揃えた側を PC と携帯の両方の試験で固定する。
- 処置: escalated —— deep.md 第 3 回 Q4 で本人に返し、「その 1 件だけを送る（今の作り）」の答えを得た（仮の D14 は `provisional-review.md` で否となり、台帳から外した）。design D14 を本人の答えとして確定し、Task 11 で spec と試験を答えに合わせた。以下は仮で直したときの記録 —— spec 側に揃えた。PC と携帯の spec に「先頭の 1 件だけで断られた束の半分を超えるときは、その 1 件だけの束にする」と例外を足し、design D14（仮）と台帳に載せた。実装は今の形のまま（`sender.rs` と `Sender.kt` に注記）、PC と携帯の両方に試験（900,000 + 100,000 → 次は 900,000 の 1 件だけ → 断られたら次は後ろ）を足して固定した
- 判定: ADDRESSED（re-review 1 @73deb221bd3a43225f3be028e13428e1b3d128f9）
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）

## R4. Scenario「送らない記録を知らせる通知は、ほかの通知を置き換えない」の試験は、偽の口が自分で付けた札を見ているだけで、本物の札を観測していない
- 成果物: `crates/collector-windows/src/toast.rs`（`show_too_large` → `show_tagged(xml, true, TOO_LARGE_TAG)`）/ `crates/collector-windows/src/too_large_notice.rs:390-398` / `crates/collector-windows/tests/runtime_windows.rs`
- 根拠: `too_large_notice.rs:392` `ch34_notice_uses_its_own_tag` は、偽の `Fake::show_too_large`（`:266-`）が記録する札の名前を比べている。札を付ける本物の `WindowsToaster` の実装は `toast.rs` にあり、`lib.rs:50-51` の `#[cfg(windows)] pub mod toast;` で ubuntu の試験には入らない。
  `grep -rn "too-large\|TOO_LARGE" crates/collector-windows/tests/` は 0 件（rc=1）。本物の札を付ける行は、ubuntu の試験では組まれず、Windows の試験にも観測する試験が無い。
  前例の ST50 は同じ主張（「更新を促す通知は途切れの通知を置き換えない」）を、`runtime_windows.rs:1686` `st50_contract_toast_coexists_with_outage` で本物の通知の履歴の `Tag()` を読んで固定している。
- kind: technical
- 提案: `runtime_windows.rs` に、途切れの通知を出したあと `show_too_large` を出し、履歴の札が `[TAG, TOO_LARGE_TAG]` の 2 つになることを見る試験を足す（ST50 の試験と同じ形。Windows の runner で走る）。
- 処置: fixed 4.1 —— `runtime_windows.rs` に `ch34_too_large_toast_coexists_with_outage` を足した（途切れの通知の後に本物の `WindowsToaster::show_too_large` を出し、履歴の札が `[outage, too-large]`。件数を変えて出し直しても 2 つのまま）。WSL から Windows 側の cargo で走らせて ok、`show_too_large` の札を `TAG` にすると落ちる
- 判定: ADDRESSED（re-review 1 @73deb221bd3a43225f3be028e13428e1b3d128f9）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## 手ごとの結果

- 手 1: 一致。`VANISHED_PER_RECORD` の根拠（消えた訪問 1 つが `payload` 181 + `raw` 193 = 374 バイト、600 件 + 16 KiB = 240,784 バイト）を python の `json.dumps` で独立に計算して一致した。`age_days` が負（時計が戻る）の最大 `-9223372036854775808` でも 1 つ 376 バイト・241,984 バイトで 262,144 に収まる。上限の値 3 つは共有の材料 `docs/contracts/ingest-limits.json` と突き合わせる試験がある（P2・S1 が落ちることで確かめた）
- 手 2: サーバの層の値を 1 減らすと落ちる（S1）。層を外しても通る（S2。既定の値が同じなので design D3 のとおり）。縦串は 413 を数えて rc=1 にし、`psql` で件数を突き合わせる（実測 `statuses={200: 3}`）
- 手 3: `check_scenarios.py` は rc=0・`scenarios: OK`。主張の階層と試験の階層のずれは R1（アプリの起動し直しを部品の作り直しで代えている）と R4（本物の通知の札を偽の口で代えている）。
  印の先の本文を読んだのは次のとおり（壊した実験で落ちた試験は、落ちたことで観測を確かめた）。
  - `ch34_tests.rs` の全部
  - `sender.rs` の `ch34_batch_*` と、`ch34_too_large_` の半分・当たり直し・1 件の 413・上限超え（1371〜1495 行）
  - `runtime.rs` の `ch34_notice_*`、`too_large_notice.rs` の札と覚え
  - `Ch34RetentionTest.kt` の 1〜232 行、`Ch34SenderTest.kt` の 178〜192 行
  - 縦串の台本と道具

  `collect.rs` の `ch34_vanished_*` と、`Ch34SenderTest.kt`・`Ch34RetentionTest.kt` の残りは、本文を読まず、P2・P8・A3〜A6 で落ちることだけを見た
- 手 4: 本人の決定 Q1・Q2 を、値と配線の両方で書き換えた。Q1 の `Retention` の中（A3）と台帳の読み込み（A6）は落ちる。本番の配線（A1・A2・A7）は落ちない → R1。Q2（携帯も同じ規則）の下限・バイトの測り方（A4・A5）は落ちる。半分の規則（A8・A9）は落ちない → R2。PC の決めた値（65,536・600・バイトの測り方）は落ちる
- 手 5: `[x]` の 10 項目の検証コマンドは 19 本とも実在し、rc=0。`cargo test --test <名前>` の形は無い。件数の下限は各コマンドの `-- --list` と XML の数えで同じコマンドの中で見ている
- 手 6: 携帯で未送信から行が消える経路を grep した。`Outbox.remove`（Sender の受理）・`dropHead`・`dropUntilBytes` の 3 つだけで、どれも台帳を外す（`Sender.kt` の受理・`onRecordsDropped`）。起動の順（`openStores()` 479 行 → `maintain(force = true)` 493 行）でも、台帳は見回りより前に開く。台帳が書けないまま起動し直した場合の隙は design の Risks に書いてある。新しい指摘は R1 だけ（配線が外れると捨てた記録が戻らない型）
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/ch34-collector-send-byte-limit` → `[]`。`correction-review.md` は作っていない）

## code-verify の結論
- 結論: 申告と実測が不一致（4 件。R1・R2・R3・R4）—— 検証コマンドは 19/19 が rc=0 で一致するが、携帯の Q1 の本番の配線（R1）と 413 の次の半分の規則（R2）は壊しても試験が通り、半分の規則には先頭 1 件の例外が spec に無い（R3）、PC の通知の札は本物の口で観測していない（R4）
- 確かめた範囲: tasks の検証コマンド 19 本（縦串の `tools/smoke.sh` を含む）・`check_scenarios.py`・`plan_fix.py pending`、複製で壊した実験 PC 9・サーバ 3・携帯 9 と一時の試験 1 本、`VANISHED_PER_RECORD` の python での独立の計算、携帯で未送信から行が消える経路と起動の順の grep
- 見ていない範囲: Windows の実機・runner での `tests/runtime_windows.rs`（本物のトースト）、携帯のエミュレータの計測テスト、本番の PC での流し切り（10.1・物理 realdata）、携帯での R3 の再現（読んだだけ）、印の先の試験の本文のうち `collect.rs` の `ch34_vanished_*` と携帯の 2 つの試験の残り（壊した実験で落ちることだけを見た）

## security review（ba0f8aa..fad5ec5）

見た経路: サーバ `POST /ingest` に本文の上限の層を足しただけ。認証は今どおり先 → 413 はその後（4）／ほか 9 行は下
- `POST /ingest`（上限超え・資格情報なし／誤り）→ `ingest_route`（`crates/server/src/lib.rs:2529` の `authorize_versioned` が `body?` より先）→ 401・行は入らない（4）
- 上限の値 2,097,152 は axum-core 0.5.6 の既定 `DEFAULT_LIMIT`（`ext_traits/request.rs:319`）と同じ。受け付ける大きさは広がっていない（2）
- PC 送り手の 413・上限超え → `sender.rs` の `too_large`（メモリ）→ ログ `send_too_large`／`send_too_large_held` は件数・バイト数・種別だけ（`telemetry::line` に中身を渡していない）（3）
- PC の通知 → `too_large_notice::toast_xml(count)` は件数だけ・押しても何も開かない → 覚え `too-large-notice.json` は行の UUID だけ（3）
- PC の取得 → `pending_vanished_of(self.events.snapshot())` は手元の未送信を読むだけ。外へ出さず、新しく積む分から除くだけ（3）
- 携帯の送り手 → `Sender.hold` のログは論理ソース・件数・バイト数・理由だけ → 台帳 `too-large-held.json`（`outboxDir()` の下。ほかの状態と同じ場所）は id・理由・バイト数だけ（3）
- 携帯の常駐の通知 → `RetentionNotifier` の文言に件数だけを足す（3）
- 携帯の 90 日の破棄 → 台帳の id を飛ばす（`SegmentStore.dropHead` の `skip`）。2 GB の側は飛ばさず、捨てたら台帳から外す（`onRecordsDropped` → `release`）。送らない行を残すのは決まった仕様（Q1）で、外へ出る経路は増えていない（3）
- 縦串 `send_byte_limit_smoke` は試験用の DB と使い捨ての合言葉だけを使う。`psql` に入る `device_id` は台本自身が UUID で作った値（3）
安全の決め手: 新しい経路はどれも外へ出す口を増やしていない。足した入口は `/ingest` の上限だけで、それも資格情報の判定（`authorize_versioned`）の後に断る —— 確かさ 4。`ch34_tests.rs` に一時の試験を足して `cargo test -p ashiato-server zzsec_` を走らせた（終えた後 `git checkout` で戻した）。資格情報なし・誤りのそれぞれで、本文 2,097,153 バイトと 6,291,456 バイトがどれも `401 Unauthorized`、`core.event` の行数は変わらず（`test result: ok. 1 passed`。ログ `.superpowers/sdd/logs/20261206-233131-sec.log`）。ログ・通知・台帳に中身が出ないことは読んだだけ（3）
見ていない範囲: Windows の実機での通知の表示（OS の通知の履歴に残る文言は件数だけと読んだのみ）・携帯の端末のバックアップの規則（差分の外）・携帯の台帳の id が未送信の外から消える経路（利用者の操作での削除）で外れるか

指摘なし

## /code-review（ba0f8aa..fe542be）

見た: Claude Code の組み込みの `/code-review`（6 件）。写しは scripts/code_review_record.py

## R5. A 413 that has nothing to do with row size (for example a proxy with a small limit, or a brief outage) ends up marking ordinary small rows as "too large to send". The 413 handler halves the row count with `(n / 2).max(1)`, which has no lower bound, so a run of 413s shrinks the batch to one row. That lone row then hits `if let [only]` and is marked too_large, and the user gets a "大きすぎて送れません" toast. Fix: only mark a single-row 413 when the row really is large (say, over BATCH_BODY_FLOOR_BYTES, or it was sent alone because of its size). Otherwise keep halving or keep the limit, and do the same on Android.
- 成果物: crates/collector-windows/src/sender.rs:381
- 根拠: A server or proxy sends 413 for every request. Batch sizes go 200→100→50→…→1. The single row (about 1 KB) gets a too_large mark and is not sent again until restart. The cycle then repeats with about 65 rows each time, so another innocent row gets marked about every 8 sends, and toasts keep appearing even after the proxy is fixed.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D15 仮 —— 再現した（PC: 1 KB × 3 件・どの要求にも 413 → 3 → 1 件まで落ちて、その 1 件に印が付いた）。1 件だけの束の 413 で印を付けるのは、本文が束の下限 65,536 バイトを超えるときだけにした（`sender.rs`）。以下なら印を付けず、上限も縮めず、次の契機は覚えた上限で送る。design D15（仮）・spec・台帳に載せた
- 判定: ADDRESSED（re-review 1 @73deb221bd3a43225f3be028e13428e1b3d128f9）
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## R6. Android has the same flaw as Windows: a 413 on a one-row batch is taken to mean the row is too large. The difference is that `hold` also writes the row to TooLargeLedger, which survives restarts and exempts the row from the 90-day retention drop. `nextCountCap = maxOf(1, batch.size / 2)` has no lower bound, so a 413 that keeps coming back for reasons unrelated to size records small rows in the persistent ledger. Fix: in `tooLargeVerdict`, only `hold` a one-row batch when the body is clearly large (for example, above MIN_BATCH_BYTES), or keep the count cap from falling below a minimum.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt:437
- 根拠: A misconfigured reverse proxy sends 413 for everything. Halving reaches one row (about 900 bytes), which is written to too-large-held.json. The resident notice keeps showing "送れない大きな記録 N 件", and these rows are never dropped by the 90-day rule.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D15 仮 —— R5 と同じ規則を携帯の `tooLargeVerdict` に入れた（本文が `MIN_BATCH_BYTES` 以下の 1 件の束の 413 は `hold` しない＝台帳にも載らない）。1 件の束の 413 を小さな行で表していた `Ch34RetentionTest` の 4 本は、行を 100,000 バイトにした
- 判定: ADDRESSED（re-review 1 @73deb221bd3a43225f3be028e13428e1b3d128f9）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## R7. On Android, the "未送信 N 日分" day count in the contract-version notice still includes rows held in the ledger. `oldestUnsentDays` uses `records.oldest()` as before. This change makes held rows immune to the 90-day drop, so they now stay at the head of the queue forever and the day count keeps rising past 90. RetentionNotifier skips them with `held`, and the PC side (D7) skips them too, but this path does not. Fix: like RetentionNotifier, compute the oldest row with `headStored(1, skip = tooLargeLedger.ids())`.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/ContractNotifier.kt:55
- 根拠: A row held in the ledger was queued 120 days ago. While the app is waiting for a server update, the notice reads "未送信 120 日分", which does not match the real age of the oldest row that can actually be sent, and the number grows every day.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 8.2 —— `oldestUnsentDays` に台帳の識別子を渡せるようにし（`RetentionNotifier` と同じ `headStored(1, skip = held)`）、`LocationService` の契約の版の通知から `tooLargeLedger.ids()` を渡した。device-collection の spec の数えの文に「サーバの更新を促す知らせの未送信 N 日分」を足し、Scenario と試験を足した
- 判定: ADDRESSED（re-review 1 @73deb221bd3a43225f3be028e13428e1b3d128f9）

## R8. A row that was refused on contract version and also carries a too-large mark gets dropped from versionRejected even though it is still in the outbox. `readCandidates` leaves the row out of `fresh` through `skipSet` (which now includes tooLarge), so `fresh.none { it.item.id == probe }` is true and the code wrongly treats the row as already removed. Fix: when deciding whether to drop the probe from versionRejected, ignore the tooLarge set (or check whether the row is in tooLarge first).
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt:290
- 根拠: A version-rejected row is re-tried by itself as the probe and gets a 413, so it is marked too large. On the next send, versionRejected.remove(probe) runs, the reason for the "waiting for server update" state is lost, and the state can be cleared even though the row is still waiting.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1 —— 再現した（版で断られた行が当たり直しの 1 件の束で 413 → 次の契機で `rejectedByVersion` が偽になる）。当たり直しの行を `versionRejected.firstOrNull { it !in tooLarge }` で選び、送らない印の行を読めないことを「未送信に無い」と取り違えないようにした。spec に文と Scenario、`Ch34SenderTest.kt` に試験を足した
- 判定: ADDRESSED（re-review 1 @73deb221bd3a43225f3be028e13428e1b3d128f9）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## R9. Rows that the heartbeat sender (`Sender::heartbeat()`) marks as withheld are never logged or shown in a notice. The runtime only reads `self.ingest.too_large()`. Heartbeat rows that are over the limit or refused one at a time with 413 just sit in the heartbeat outbox with nobody told. Fix: also read the heartbeat sender's `too_large()` and pass it to `held_line` / the notice, or at least log it.
- 成果物: crates/collector-windows/src/runtime.rs:1156
- 根拠: A proxy sends 413 for heartbeats. After halving, a single heartbeat row is marked too_large and is not resent until restart. No send_too_large_held log line appears, so the cause cannot be traced.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1 —— 生存信号の送る係の送らない行も、契機ごとに `kind=heartbeat_too_large_held`（件数・バイト数・種別だけ）でログに残すようにした（`runtime.rs`・`too_large_notice::heartbeat_held_line`）。生存信号は記録ではないので通知は出さない。`ch34_notice_runtime_logs_withheld_heartbeats` で固定した
- 判定: ADDRESSED（re-review 1 @73deb221bd3a43225f3be028e13428e1b3d128f9）
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）

## R10. Once there is anything to remember, every send trigger rewrites too-large-notice.json with atomic_write, even when nothing changed. `after_send` calls `remember(&decision.next, …)` without comparing `next` to `known`, and it also scans the whole outbox snapshot each time. Fix: only call `remember` when `decision.next != known`.
- 成果物: crates/collector-windows/src/too_large_notice.rs:212
- 根拠: While one withheld row remains, the state file is written atomically on every send trigger (every few minutes) and the whole outbox is scanned each time, which means needless disk I/O and CPU.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1 —— 覚えをファイルから読んだ値と比べ、変わらない契機では書き直さないようにした（`too_large_notice.rs` の `remember`。読めなかったときは今どおり書く）。未送信をなめるのは覚えがある契機だけで、外れた行を覚えから外すのに要るので残した。`ch34_notice_unchanged_memory_is_not_rewritten` で固定した
- 判定: ADDRESSED（re-review 1 @73deb221bd3a43225f3be028e13428e1b3d128f9）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## settle_review（re-review 1 @73deb22）: 処置の直しが新しく壊したもの

## R11. R7 の台帳 ID の渡し（oldestUnsentDays の第 3 引数）は、試験が関数の層だけで固定している。LocationService の渡しを外しても通る（R1 と同じ型の穴が小さく残る。報告が自分で断っている）。
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt:1195（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 8.2 —— 本番の配線ごと通す試験 `Ch34LocationServiceTest` の `本番の配線で契約の版の通知の日数は 台帳に載った送れない記録を数えない` を足した（413 で台帳に載った `big` を 32 日、対照の `plain` を 2 日にし、契約の問い合わせを 404 にして送る契機 → 画面の写しの日数が 2）。`LocationService.kt` の `tooLargeLedger.ids()` の渡しを外すと `expected:<2> but was:<32>` で落ちることを確かめ、元に戻した。渡しの行に試験の名を注記した
- 判定: ADDRESSED（re-review 2 @fd0c0972d141d4278c32ab88751263f5ea67ada2）
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## R12. どの要求にも 413 を返す送り先では、1 件まで割って元の上限に戻る循環が続く（1 周 7 回前後）。D15 の「失うもの」に明記済みの仮の判断で、反転条件も書いてある。
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md D15
- 根拠: openspec/changes/ch34-collector-send-byte-limit/design.md D15（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: rejected: 指摘の振る舞いは D15（仮）が「失うもの」として選んだ代償そのもので、新しく壊れたものではない。循環は送るたびに件数が増える方向へ戻るので有界（1 周 7 回前後・PC は 5 分ごと）で、記録は捨てず、同じ束を続けて送らない規則も保つ。止める側（同じ 1 件の連続した 413 で印を付ける）を取ると、小さな記録に印が付き携帯では 90 日で捨てられなくなる（R5・R6 が直した壊れ）。反転条件も D15 に書いてあり、確かめは provisional_review の席が持つ。D15 の文と既存の試験（PC `ch34_too_large_small_single_refusal_is_not_marked`、携帯 `どの要求にも413を返す送り先で 1件まで落ちても…`）は変えない
- 判定: ADDRESSED（re-review 2 @fd0c0972d141d4278c32ab88751263f5ea67ada2）
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## final review（ba0f8aa..086701b）

final reviewer の判定は「With fixes」。本番の止まり（2 MiB を超える束）を直す中身は PC と携帯の両方で正しく、R1〜R12 の処置は本物の経路で固定されていた。Critical はなし。直すべきなのは R13（Important）で、R14〜R18 は Minor。

## R13. 契約の文書の「413 を受けたときの扱い」が、処置で変えた規則（D14・D15・64 KiB の下限）に追いついていない
- 成果物: docs/collector-contract.md
- 根拠: docs/collector-contract.md:263-269 は「1 件だけの束で断られた行は送らない印を付ける」と条件なしに書いている。実装と spec（openspec/changes/ch34-collector-send-byte-limit/specs/ の desktop・device）は R5・R6・design.md D15 で「本文が 65,536 バイト以下の 1 件の 413 には印を付けない」に変わった。D14（413 の次の束でも、先頭 1 件が半分を超えるときはその 1 件だけを送る）と、D5（2 件以上の束が 413 になると、起動し直すまで束の上限を下げる。下限 64 KiB）も文書に無い。この節はサーバ・PC・携帯の共有の正本と名乗っている（「値を変えるときはこのファイルを先に直す」）ので、小さな 1 件の 413 について実装と逆のことを言っていることになる
- kind: technical
- 提案: 「413 を受けたときの扱い」に次の 3 点を足す。65,536 バイトの境目（それ以下の 1 件の 413 には印を付けない）、先頭 1 件の例外（D14）、起動し直すまで下げたままの束の上限（下限 64 KiB）
- 処置: fixed 9.1 —— `docs/collector-contract.md` の「413 を受けたときの扱い」に、半分の規則は 2 件以上の束の 413 の次の 1 回（応答が来るまで持つ）・先頭の 1 件が半分を超えるときはその 1 件だけ（D14）・2 件以上の束の 413 で束の上限を起動し直すまで下げる（下限 65,536。D5）・65,536 バイト以下の 1 件の 413 には印を付けない（D15）・起動し直した後の扱い（D6）を足し、「1 件だけの束で断られた行」に条件を付けた
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## R14. 携帯の送れない記録の台帳に、未送信に無い識別子が残り続けることがある（Task-8 F2 が未処置）
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/TooLargeLedger.kt
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/TooLargeLedger.kt:31（init で未送信と突き合わせない）・collector-android/app/src/main/kotlin/dev/ashiato/collector/Retention.kt:166- 。台帳から外れる経路は受理と 2 GB の側だけ。印を付けた行がほかの経路で未送信から消えると、識別子が台帳に残る（例: 書けていない `unwritten` の行が異常終了で失われる、読めない行を退避先へ移す）。その後は常駐の通知の「送れない大きな記録 N 件」が下がらず、利用者が直す手段も無い。記録は失われず、起こることは稀（Minor）
- kind: technical
- 提案: 起動の見回りで、未送信に無い台帳の識別子を `release` する
- 処置: fixed 8.2 —— 起動の時点に主糸の外で 1 度、台帳の識別子のうち未送信に無いものを外す `TooLargeLedger.releaseMissing` を足し、`LocationService.reconcileHeldLedger` から呼ぶ。未送信は `Outbox.presentOf`（`SegmentStore.presentOf`。1 件ずつ読み、読めない区切りがあれば null）で引き、読み切れなかったときは何も外さない（残っている記録を 90 日の側で捨てさせない）。試験は `Ch34RetentionTest` の 2 本と、本番の配線の `Ch34LocationServiceTest`（呼び出しを外すと落ちる）
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## R15. 413 の後の半分の規則の持ち方が PC と携帯で違う。PC は POST の前に消す（Task-3 F3 が未処置）
- 成果物: crates/collector-windows/src/sender.rs
- 根拠: crates/collector-windows/src/sender.rs:334 は POST の前に `refused = None` にする。そのため半分にした束が網の失敗で終わると、件数の半分の規則がそこで使い切られる。携帯（collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt:470）は応答が来るまで上限を持ち続ける。バイトの上限は `byte_limit` に残るので影響は小さい。ただし断られた束が 128 KiB 未満のときは、64 KiB の下限のせいで、網の失敗の次の契機に断られた束と同じ大きさの束を送りうる（「同じ束を 2 回続けて送らない」に触れうる。Minor）
- kind: technical
- 提案: PC も応答を受けてから `refused` を消す
- 処置: fixed 3.1 —— 再現した（100 件・100 KB の束が 413 → 半分の束が網の失敗 → 次の束が 64 件＝断られた束の半分を超える）。PC も `refused` を応答が来てから消す（`sender.rs` の `transport.post` の `Ok` の枝）。`ch34_too_large_halving_survives_a_network_failure` で固定し、POST の前で消す形に戻すと落ちる
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## R16. 送らない理由とバイト数の持ち方が PC と携帯で揃っていない（Task-3 F1、Task-4 F1・F2 が未処置）
- 成果物: crates/collector-windows/src/sender.rs / crates/collector-windows/src/too_large_notice.rs
- 根拠: crates/collector-windows/src/sender.rs:218 は理由を持たず、バイト数が `INGEST_BODY_LIMIT_BYTES` を超えるかで逆算している。記録するバイト数の定義も経路で違う（上限を超える行は sender.rs:306 の `len + 2`＝本文、413 の行は sender.rs:389 の `body.len() - 2`＝行の長さ）。携帯はどちらも本文のバイト数。ログの種別に design.md D8 に無い `mixed` がある（crates/collector-windows/src/too_large_notice.rs:120）。Minor
- kind: technical
- 提案: 理由を明示して持ち、バイト数は本文の長さに揃える。`mixed` を残すなら D8 に追記する
- 処置: fixed 4.1 —— `sender.rs` の送らない印に理由（`HeldReason::Refused413` / `OverLimit`）を持たせ、`Withheld.over_limit` はバイト数から逆算せず理由で数える。413 の行のバイト数を `body.len() - 2` から `body.len()`（その 1 件だけの束の本文）にし、上限を超える行（`len + 2`）と携帯の台帳と同じ定義に揃えた。`mixed` は PC が契機ごとに全体を 1 行に畳むので要るため残し、design D7 に種別の意味とバイト数の定義を足した。`ch34_too_large_single_refusal_does_not_stop_the_rest` にバイト数と理由の確かめを足した
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## R17. Task の Minor のうち、試験の弱さが 3 つ残っている（Task-4 F3・Task-5 F2・Task-6 F1）
- 成果物: crates/collector-windows/src/runtime.rs / crates/collector-windows/src/history/collect.rs / tools/smoke.d/202612051300_ch34-send-byte-limit.sh
- 根拠:
  - crates/collector-windows/src/runtime.rs の `ch34_notice_runtime_restart_does_not_notify_again` は、rt2 で同じ行に印が付き直したこと（`rt2.ingest.too_large().count == 1`）を見ていない。印が付かずに終わっても通る
  - crates/collector-windows/src/history/collect.rs:1335 の `n * 2 > 262_144 / 2` は実質 n > 65,536 で、注記の意味も逆（「多すぎない」でなく「少なすぎない」）。定数を大きく下げても落ちない
  - 縦串（tools/smoke.d/202612051300_ch34-send-byte-limit.sh とその道具）は、「消えた」記録 1 件が 340 KB 前後であることを見ていない。直列化が小さくなっても縦串は緑のままになる
- kind: technical
- 提案: 1 つ目は rt2 の印の件数を見る。2 つ目は 1 行のバイト数の上下を直接確かめ、注記を直す。3 つ目は送った束の本文のバイト数（2 MiB を超える分を積んだこと）を確かめる
- 処置: fixed 6.1 —— (1) `runtime.rs` の `ch34_notice_runtime_restart_does_not_notify_again` に `rt2.ingest.too_large().count == 1` を足した。(2) `collect.rs` の下限を `n > 262_144 / 2` にし、注記を「少なすぎない」に直した（上限 `n <= 262_144` と上下で挟む）。(3) 縦串の道具 `send_byte_limit_smoke.rs` が「消えた」記録 1 件ずつを 300,000〜400,000 バイトの範囲で確かめ、送った本文の合計が `INGEST_BODY_LIMIT_BYTES` を超えることを確かめる（外れたら rc=1）。`scripts/verify-run 6.1` PASS（`posted=2501029`）
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）

## R18. 起動し直すと送らない印（メモリ）が消え、印の行が普通の束に戻って再び 413 → 割り直しの間に束の上限が起動し直すまで下がる。この代償が design に書かれていない
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md
- 根拠: openspec/changes/ch34-collector-send-byte-limit/design.md の D5・D6。D6 の「起動し直すと送り直す」の副作用で、PC・携帯とも同じ仕組み（crates/collector-windows/src/sender.rs・collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt）。許せる範囲だが、意図した代償なら明記がない（Minor）
- kind: technical
- 提案: D5 か D6 の「失うもの」に一行足す
- 処置: fixed D6 —— design D6 に「失うもの」を足した: 起動し直した後、(a) の行を含む 2 件以上の束が 413 になり、D5 のとおり束の上限が下がって次に起動し直すまで戻らない（何も捨てない。携帯も同じ）。印をファイルに覚えるより軽いので受け入れ、反転条件（溜まりが 1 日で流し切れないなら (a) の印をファイルに覚える）を書いた。契約の文書（R13）にも同じ扱いを 1 行書いた
- 判定: ADDRESSED（re-review 3 @e0cf4af86c1a43e47e8fce167cb61b222e8e98bb）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## settle_review（re-review 3 @e0cf4af）: 処置の直しが新しく壊したもの

## R19. presentOf は @Synchronized のまま全区切りを読む。起動時に 1 度、主糸の外で呼ぶ設計だが、未送信が大きいと、その間は Outbox の add が待たされる。同じ型の span（countBacklog）も既存で、許容範囲。
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/Outbox.kt (presentOf)
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/Outbox.kt (presentOf)（re-review 3 の New Breakage。Minor）
- kind: technical
- 処置: fixed 8.2 —— Outbox.presentOf の KDoc に代償と受け入れる理由を書いた: 読む間は錠を持つので未送信が大きいと add が待たされる（span と同じ型）。台帳が空なら TooLargeLedger.releaseMissing が呼ばないので、待たされるのは 413 で送れない行を覚えている起動だけ。錠を外して読むと、読む間の remove と区切りの片付け（SegmentStore の区切りの削除）で行を「無い」と取り違え、台帳から誤って外すので、錠は残す。振る舞いは変えない（指摘自身も許容範囲と判定）
- 判定: ADDRESSED（re-review 4 @0a8b14f54ec556ef2791d230b7bc632fe1543472）

## final review（ba0f8aa..5d840b9）

2 回目の final reviewer の判定は「Yes」。R13〜R19 の処置はどれも差分で確かめられ、誤り・不足のある R は無い。PC と携帯の規則（半分の規則の持ち方・1 件の束の閾値・束の上限の下限・バイト数の定義）も揃っている。Critical・Important はなし。残りは Minor 3 件。

## R20. 起動の直後、常駐の通知の「送れない大きな記録 N 件」が、台帳の見直しの前の件数で 1 回出ることがある
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt:492-494。`reconcileHeldLedger()`（530 行）は `runCollection` で別の糸に預けられ、`maintain(force = true)` は onCreate の中で続けて走る。最初の通知の更新が見直しの前の台帳の件数で出ることがあり、次の見回りで直る（実害はほぼ無い。Minor）
- kind: technical
- 提案: 見直しで識別子を外したときに通知を 1 度更新する。直さないなら R19 と同じく注記に残す
- 処置: fixed 8.2 —— 再現した: 主糸の外の仕事を預かるだけの入口（`ParkingLocationService`）で起動すると、起動の見回りが見直しより先に走り、未送信に無い 1 件が常駐の通知に「送れない大きな記録 1 件」と出た。`LocationService.reconcileHeldLedger` が `releaseMissing` で 1 件以上外したら `refreshOngoingNotice()`（見回りと同じ錠の中で `notifier.update()` だけ。保持の上限の見回りは走らせない）を呼ぶ。試験 `Ch34LocationServiceTest` の「見直しが起動の見回りより後に済んでも 外した直後に常駐の通知から件数が消える」を足した（呼び出しを外すと落ち、戻すと通る）
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## R21. `ch34_too_large_halving_survives_a_network_failure` の `assert!(g.sent > 50)` は、括弧と区切りのぶんで半分の束が 49 件に収まるという数の偶然に頼っている
- 成果物: crates/collector-windows/src/sender.rs
- 根拠: crates/collector-windows/src/sender.rs:1526。行の長さや半分の計算が変わって半分の束が 50 件になると、正しい実装でも落ちる。意図は「規則が網の失敗の後に使い切られず、応答の後に消えたこと」（Minor）
- kind: technical
- 提案: `g.sent > halved`（半分にした束の件数より多い）か、未送信が空になったことで書く
- 処置: fixed 3.1 —— `g.sent > halved` は半分の束がちょうど 50 件だと残りも 50 件で同じく落ちるので採らず、意図そのものを書いた: 応答の後の束の本文が断られた束の半分を超える（規則が残っていれば半分に収まる。残りの件数がどうであれ、半分の件数以上の行の束は括弧と区切りのぶん半分を超える）こと、残りが 1 つの束で送られて未送信が空になること。`cargo test -p ashiato-collector-windows ch34_too_large` 17 本 PASS
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## R22. 送らない印のログ `send_too_large_held` が、送る要求を出さない契機（送り先が無効・系統の不一致で `send_at` が早く戻る経路）では出ないことが、design にも spec にも書かれていない（Task-4 の ⚠️ が未決着）
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md D7
- 根拠: crates/collector-windows/src/runtime.rs の `send_at` の早く戻る経路と、design.md D7 の「送信の契機ごと」。何も送らない契機なので出さないのが自然な読みだが、明記が無い（Minor）
- kind: technical
- 提案: design D7 の「送信の契機ごと」を「送る要求を出した契機ごと」とする
- 処置: fixed D7 —— `send_at` を読んで確かめた: 早く戻るのは送り先が無効（`send_held` の `destination`）と系統の不一致（`channel_mismatch`）の 2 つで、`/contract` の答えで送らずに残した契機（`send_held`）は送り手まで進み `send_too_large_held` も出る。「送る要求を出した契機」では後者を外してしまうので、design D7 を「送り手（記録の送信）まで進んだ送信の契機ごと」とし、出さない 2 つの契機とその理由（何も送ろうとせず印の行は変わらない。その契機自身のログだけを残す）、spec の「送信の契機ごと」がこの意味であることを書いた。`too_large_notice.rs` の頭の注記も同じに直した
- 判定: ADDRESSED（re-review 5 @f6eaacdaf6d3a446f49c6fe0067b20dd6a50d4aa）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## code-verify（2 回目。Task 11 の後。HEAD 1958c6004）

深掘り第 3 回（Q3・Q4）で足した Task 11（11.1 PC・11.2 携帯）の後に、全 Task の検証を最初からやり直した。前回の R1〜R22 と処置は上のまま残し、新しい指摘は R23 から番号を続ける。

### 申告と実測

申告: tasks の `[x]` は 12/13（1.1〜9.1・11.1・11.2）。10.1 は人間の確認待ちで、物理 realdata のため未チェック。検証コマンドは 29 本。

| # | 項目 | 検証コマンド（要点） | 申告 | 実測 |
|---|---|---|---|---|
| 1 | 1.1 | `cargo test -p ashiato-server ch34_` ＋ `--list` ≥3 | rc=0 | rc=0 |
| 2 | 1.1 | `… -p ashiato-server st54_` | rc=0 | rc=0 |
| 3 | 2.1 | `… -p ashiato-collector-windows ch34_batch_` ＋ ≥6 | rc=0 | rc=0 |
| 4 | 2.1・3.1 | `… sender::`（2 項目で同じコマンド） | rc=0 | rc=0 |
| 5 | 3.1・11.1 | `… ch34_too_large_` ＋ ≥11（2 項目で同じコマンド） | rc=0 | rc=0 |
| 6 | 4.1 | `… ch34_notice_` ＋ ≥7 | rc=0 | rc=0 |
| 7 | 4.1 | `… contract_notice` | rc=0 | rc=0 |
| 8 | 5.1 | `… ch34_vanished_` ＋ ≥6 | rc=0 | rc=0 |
| 9 | 5.1 | `… history::` | rc=0 | rc=0 |
| 10 | 6.1 | `scripts/quiet-run smoke -- tools/smoke.sh` | rc=0 | rc=0（111 秒）。ログ 501 行目に `== Scenario: 2.5 MB ぶん…`、505 行目に `bytes=2500988 posted=2501029 rounds=3 statuses={200: 3} left=0` |
| 11 | 6.1 | grep の印 ＋ `cargo build --example send_byte_limit_smoke` | rc=0 | rc=0 |
| 12 | 7.1 | gradle `--tests "*Ch34SenderTest*"` ＋ XML ≥14 | rc=0 | rc=0（**代えて走らせた**: 全体の実行（#13）の後に XML を数えた。`tests="20" failures="0"`） |
| 13 | 7.1・11.2 | gradle `:app:testDebugUnitTest`（全体。2 項目で同じコマンド） | rc=0 | rc=0（116 秒） |
| 14 | 8.1 | `! grep -rqF "サーバが受け取らない記録" …/main` | rc=0 | rc=0 |
| 15 | 8.2 | gradle `--tests "*Ch34RetentionTest*"` ＋ ≥14 | rc=0 | rc=0（**代えて走らせた**: #13 の XML で `tests="18" failures="0"`） |
| 16 | 8.2 | gradle `--tests "*Retention*" "*SegmentStore*" "*Outbox*"` | rc=0 | rc=0（**代えて走らせた**: #13 の全体に含まれる） |
| 17 | 9.1 | 契約の文書の grep 3 つ | rc=0 | rc=0 |
| 18 | 9.1・11.2 | `python3 scripts/check_scenarios.py . ch34-collector-send-byte-limit` | rc=0 | rc=0（`scenarios: OK`。warn は CH34 の外の既存の印だけ） |
| 19 | 11.1 | `… ch34_single413_` ＋ `--list` ≥11 | rc=0 | rc=0（12 passed。`--list` も 12） |
| 20 | 11.1 | `cargo test -p ashiato-collector-windows`（全体） | rc=0 | rc=0（lib 502 passed / 1 ignored、st57 25、st58 16） |
| 21 | 11.1 | 契約の文書の `! grep` 3 つ ＋ `grep` 2 つ | rc=0 | rc=0 |
| 22 | 11.2 | gradle `--tests "*Ch34Single413Test*"` ＋ XML ≥11 | rc=0 | rc=0（**代えて走らせた**: #13 の XML で `tests="12" failures="0"`） |
| 23 | 11.2 | gradle `detekt` | rc=0 | rc=0 |
| 24 | 11.2 | 録画の 2 ファイルへの `! grep` | rc=0 | rc=0 |
| 25 | 11.2 | `scripts/quiet-run rec -- scripts/record-run run HEAD --story CH34` | rc=0 | **走らせていない**（携帯はエミュレータ、PC は Windows Sandbox で撮り直す。実装側の evidence（b8042d6・719 秒・PASS）は実測として写さない。b8042d6..HEAD の差分は evidence.jsonl と tasks.md だけ） |

29 本のうち、#4・#5・#13・#18 はそれぞれ 2 項目で同じコマンドなので、表は 25 行。

**実測: 走らせた 28 本はどれも rc=0 で、申告と一致する（うち 4 本は全体の実行と XML の数えで代えた）。** 走らせていないのは録画の 1 本だけ。
ずれは「コマンドが通るか」ではなく、通った試験が何を固定しているかに出た（R23）。もう 1 つは、spec が想定していない時計の戻りで、印の記録の送り直しが遅れること（R24）。

壊す実験はどれも作業ツリーで一時的に行い、`git checkout --` で戻した。壊す前と後で `git status --porcelain` と `git diff` が同じ（どちらも空）であることを確かめた。
途中で 1 回、走らせていた道具の時間切れで携帯の 1 行が壊れたまま残った。気づいてすぐ `git checkout --` で戻し、空に戻ったことを確かめた。

## R23. PC の「24 時間後に送り直す」は、24 時間という値を変えても試験が全部通る（携帯は落ちる）

- 成果物: crates/collector-windows/src/sender.rs
- 根拠:
  - `sender.rs:30` は `pub const RETRY_413_AFTER_SEC: u64 = 24 * 60 * 60;`。試験は `sender.rs:1908` で `const DAY: u64 = RETRY_413_AFTER_SEC;` とし、時計を `DAY` と `DAY - 1` で進めるだけなので、定数の倍数しか見ていない。
  - 作業ツリーで `RETRY_413_AFTER_SEC` を `60 * 60`（1 時間）に書き換え、`cargo test -p ashiato-collector-windows`（全体）を走らせた → **rc=0（lib 502 passed / 0 failed）**。
  - 携帯は試験が `private val day = 24L * 60 * 60 * 1000` を自分で持つ（`Ch34Single413Test.kt:26`）。`RETRY_413_AFTER_MS` を 1 時間にすると `24時間後の送り直しが413なら …` が落ちる（`91 tests completed, 1 failed`）。
  - Scenario は「24 時間後にその 1 件だけで送り直す」「24 時間に満たない間に…載せない」と値を名指ししている。PC の `DAY` を使う 5 本の試験（`ch34_single413_marked_row_is_resent_alone_after_24_hours` など）は、主張のうち「定数の時間が経てば送り直す」までしか観測していない（D17 は仮で、本人の答えではない）。
- kind: technical
- 提案: PC の試験の `DAY` を `86_400` の直書きにする（携帯と同じ形）。または `assert_eq!(RETRY_413_AFTER_SEC, 86_400)` を 1 本置く（`heartbeat.rs:336` の `HISTORY_EXPECTED_GAP_SEC` と同じ形）。
- 処置: fixed 11.1 —— PC の試験の `DAY` を定数から写さず `86_400` の直書きにした（`sender.rs` の tests。携帯と同じ形）。`RETRY_413_AFTER_SEC` を `60 * 60` にすると `ch34_single413_resend_refused_again_waits_another_24_hours` が落ちる（`cargo test -p ashiato-collector-windows --lib ch34_single413_` → 12 passed / 1 failed）
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## R24. 印を付けた時に時計が進んでいて後で戻ると、413 の印の記録の送り直しが「戻った幅＋24 時間」遅れる（PC・携帯。失いはしない）

- 成果物: crates/collector-windows/src/sender.rs / collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt
- 根拠:
  - PC は印の時刻を壁時計（`SystemTime::now`。`sender.rs` の `Clock::system`）で持ち、`at.saturating_add(RETRY_413_AFTER_SEC) <= now`（`sender.rs:338`）で比べる。携帯も `System::currentTimeMillis` で持ち、`it.value + RETRY_413_AFTER_MS <= now`（`Sender.kt` の `dueRetry`）で比べる。どちらも単調な時計ではない。
  - PC の一時の試験（`sender.rs` の tests に足して実行後に消した）: 時計を 1 年進めた状態で先頭に印を付ける（`marked_head`）。時計を元（印の 1 年前＋3 日）に戻し、受け付ける送り先で 3 契機送る。
    - assert を置かない版は rc=0 で通った（3 契機の間、印の記録を載せた要求が無い）。
    - `assert!(resent)` を足した版は `cvtmp_clock_back_delays_resend ... FAILED`・rc=101。
  - 携帯の一時の試験（`CvTmpClockBackTest.kt`。実行後に消した）: 同じ並びで `AssertionError: CVTMP 時計が戻った後 3 日経っても送り直さない`、gradle rc=1。
  - 記録は未送信に残る（PC は未送信、携帯は台帳）。数え直しは起動し直すと解ける（印と時刻はメモリだけ）。PC の収集アプリも携帯の常駐サービスも滅多に起動し直さないので、D17 が防ぎたい「送り先が直った後も届くのが無期限に遅れる」が、時計の戻りという spec の外の状態で戻ってくる。このプロジェクトは時計のずれを扱う Story（ST05）を持つ。
- kind: technical
- 提案: 24 時間の待ちを単調な時計で測る（PC は `std::time::Instant`、携帯は `SystemClock.elapsedRealtime`）。どちらもメモリだけの値なので、起動をまたがない今の持ち方と合う。または、`at > now`（時計が印の時刻より前にある）を「経った」とみなす分岐を足し、時計を戻す試験を 1 本置く。
- 処置: fixed D17 仮 —— 印の時刻より時計が前に戻っていたら「24 時間経った」とみなす分岐を PC（`sender.rs` の送り直しの選び方 `|| *at > now`）と携帯（`Sender.kt` の `dueRetry` の `|| it.value > now`）に足した（提案の 2 つ目。注入した時計で試験できる側）。1 件の要求が早まるだけで何も失わない。design D17（仮）に 1 行足した。試験は根拠の並び（時計を 1 年進めて印 → 印の 1 年前＋3 日へ戻す → 受け付ける送り先）を PC `ch34_single413_clock_set_back_does_not_delay_the_resend`・携帯 `印を付けた後に時計が戻ると 次の契機でその1件だけを送り直す` に置き、分岐を外すとどちらも落ちる
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## 手ごとの結果（2 回目）

- 手 1: 上限の値を独立に計算して突き合わせた。python で `2*1024*1024 = 2097152`、`/2 = 1048576`、`256*1024 = 262144` を計算し、`docs/contracts/ingest-limits.json`・`crates/server/src/ingest.rs`・`sender.rs`・`LocationFix.kt:38-39` の値と一致した。
  `VANISHED_PER_RECORD`（`fetch.rs:222`、600）は、前回の検証（a548ff777）から `fetch.rs` に差分が無い（`git diff --stat a548ff777 HEAD`）ので、前回の独立の計算（1 つ 374 バイト、計 240,784 バイト）をそのまま採る。今回 python で欄名を仮置きして測った値（151 / 163）は本物の欄でないので、根拠にしない。
  Task 11 の試験には、実装の出力を写した固定値は無い。
- 手 2: Task 11 が足した検査は grep の 2 本。
  - 11.1 の契約の文書の検査を、Task 11 の前（8920052f6）の `docs/collector-contract.md` に当てると rc=1。
  - 11.2 の録画の 2 ファイルの検査を、8920052f6 のファイルに当てると rc=1。
  - どちらも、守る文を戻すと落ちる。
  - 11.2 の detekt の緑は、免除を新しく足したからではない。`config/detekt-baseline.xml` の差分は `verdictOf` と `Sender` の作り口の引数の変更に合わせた署名の書き換えだけ（4 行。同じ ID の付け替え）。
- 手 3: `check_scenarios.py` は rc=0。Task 11 の Scenario（PC 11 本・携帯 11 本）と試験を 1 本ずつ読み、spec の WHEN/THEN/AND を観測しているかを見た。
  - PC: 印の名前と試験の本文が spec の場面（100,000 バイトの先頭で 2 回目・3 回目の要求がその 1 件だけ／1 KB で 3 回／413・413・500・413／413・413・届かない・413／3 件とも印／24 時間後の受理・413・500・届かない／上限超え／新しい `Sender`）に合う。
  - ずれは R23 の 1 つ（24 時間の値を定数の倍数でしか見ていない）。
  - 「上限を超える記録は 24 時間経っても送り直さない」を守っているのは、送り直しの選び方（`Refused413` だけ）と束の組み立ての上限の検査（`sender.rs:390` 付近の `len + 2 > INGEST_BODY_LIMIT_BYTES`）の 2 段。P7 の実験で、前の段を壊しても Scenario の試験 `ch34_single413_over_limit_row_is_never_resent` は緑のまま、別の試験 `ch34_too_large_mark_survives_clear_skipped_and_retry_all` が落ちた。後ろの段が残っているので振る舞いは守られており、指摘にはしない。
  - 携帯: `device-collection/spec.md` の 11 本を抜き出し、THEN と AND の行を `Ch34Single413Test.kt` の assert と見比べた。spec が台帳を名指す行（2 回までは台帳に載らない／3 回で載る／500 を挟んでも最後の 413 で載る／3 件とも載る／24 時間後の受理で外れる／413 と 500 の後も載っている／起動し直しの後に載っていない）は、どれも `ledger.count()` か `ledger.ids()` で確かめている。台帳を assert していない 2 本（届かなかった回・24 時間後の送り直しが届かない）は、spec の AND が台帳を名指していない。ずれは無い。
  - 起動し直しの Scenario は、新しい `Sender` を作って起動し直しの代わりにしている。数はメモリだけ（`Sender` の欄）で、PC の `runtime.rs:351`・携帯の `LocationService.startFlushing` が起動ごとに 1 回作ることを読んで確かめたので、階層のずれとはしない。
- 手 4: 本人の決定と仮の決定を、値と分岐で壊した（作業ツリー。毎回戻した）。Q3 は PC・携帯とも落ちた。Q4 は PC で落ち、携帯では試験が終わらず緑にならなかった（A10）。等価な書き換えの P8 と、R23 の 24 時間（P3）を除けば、どれも落ちた。

  **PC**（`cargo test -p ashiato-collector-windows ch34_`。P3 だけは全体を走らせた）

  | 実験 | 壊したもの | rc | 落ちた試験 |
  |---|---|---|---|
  | P1 | Q3 の 3 回を 2 に | 101 | 11 本 |
  | P2 | Q3 の 3 回を 4 に | 101 | 12 本 |
  | P9 | Q3 の「大きさに依らず」を壊す（65,536 バイトの条件を戻す） | 101 | 8 本。`ch34_single413_three_in_a_row_mark_the_row_whatever_its_size` を含む |
  | P10 | Q4 の「半分を超える先頭はその 1 件だけで送る」を、飛ばす形に | 101 | 11 本 |
  | P4 | D16 の「413 以外の応答で数を保つ」を壊す | 101 | 1 本。`…other_response_keeps_the_count` |
  | P5 | D16 の「届かない回で数を保つ」を壊す | 101 | 1 本。`…unreachable_round_keeps_the_count` |
  | P6 | D17 の「応答で 24 時間を数え直す」を壊す | 101 | 2 本 |
  | P8 | 送り直しのとき半分の規則を外す分岐を消す | 0 | 落ちない。`count_cap` の `_ if forced.is_some() => (1, usize::MAX)` と `probe` の `forced.is_none()` が同じ働きをするので、振る舞いは変わらない（等価）。指摘にしない |

  **PC の P3**（24 時間を 1 時間に）は全体を走らせて rc=0・502 passed。R23 に書いた。

  **携帯**（gradle `--tests "*Ch34*" "*Sender*"`。落ちたことは、gradle の出力の `<クラス> > <試験名> FAILED` の行と `N tests completed, M failed` の行で読んだ。本数の「以上」は、出力を 8 行で切って写したため）

  | 実験 | 壊したもの | 結果 |
  |---|---|---|
  | A1 | 3 回を 2 に | 落ちた（`Ch34Single413Test` の 2 回までの試験ほか 8 本以上） |
  | A2 | 3 回を 4 に | 落ちた（`Ch34SenderTest`・`Ch34Single413Test` の 8 本以上） |
  | A3 | 24 時間を 1 時間に | 落ちた（1 本） |
  | A4 | 送り直しの応答で時刻を数え直さない | 落ちた（1 本） |
  | A5 | 受理で台帳から外さない | 落ちた（2 本） |
  | A6 | 413 以外の応答で数を消す | 落ちた（1 本） |
  | A7 | 届かない回で数を消す | 落ちた（1 本） |
  | A8 | 上限超えも送り直す | 落ちた（3 本） |
  | A9 | Q3 の「大きさに依らず」を壊す | 落ちた（8 本） |
  | A10 | Q4 を飛ばす形に | 緑にならなかった（試験が終わらない）。1 回目は `--tests "*Ch34*" "*Sender*"` で、`Ch34RetentionTest.kt:326` の試験が 10 分以上止まった（jstack で確かめた）。試験の JVM を止め、gradle rc=1。2 回目は `--tests "*Ch34SenderTest*"` に絞り `timeout 400` で走らせたが、`:app:testDebugUnitTest` のまま 400 秒で打ち切られた。どの assert で落ちるかは見ていない |

  Q1・Q2 の値と配線は Task 11 で変わっていない。前回の実験（A1〜A9・本番の配線の試験 `Ch34LocationServiceTest`）の結果に加え、今回の全体の実行で `Ch34LocationServiceTest` の 5 本と `Ch34RetentionTest` の 18 本が緑だった。今回と前回で壊した値のうち、書き換えても落ちないのは **PC の 24 時間（D17（仮）。R23）だけ**。
- 手 5: `[x]` の 12 項目の検証コマンド 29 本はどれも実在する。録画の 1 本を除く 28 本を走らせ、rc=0 だった（表）。`cargo test --test <名前>` の形は無い。件数の下限は `-- --list` か XML で数えた（`ch34_single413_` は 12 本・`Ch34Single413Test` は 12 本で、下限 11 を超える）。Task 11 が書き換えた既存の試験は `ch34_` / `Ch34*` だけ（`sender.rs` の 4 本と `Ch34SenderTest`・`Ch34RetentionTest`・`Ch34LocationServiceTest`）で、tasks の許した範囲に収まる。Task 11 の 2 commit（`8920052f6..21990d2d3`）の中では、CH34 より前からの試験に差分が無い。
- 手 6: 未送信から記録が消える経路は、前回から増えていない。携帯は `Sender.removeFromOutbox`（受理と恒久的な拒否）・`dropHead`・`dropUntilBytes`、PC は受理だけ。Task 11 の 413 の数と時刻はメモリだけで、消えても記録は残る（起動し直すと送り直す）。
  時計が戻る場合を一時の試験で確かめた → R24（遅れるだけで、失いはしない）。
  起動し直しで数が消え、3 回目の 413 の前に携帯の 90 日の側に当たりうる隙は、design D16（仮）が反転条件つきで受け入れている。
  携帯の送り手が起動ごとに 1 回だけ作られること（`startFlushing`。作り直すのは設定の保存 `ACTION_SETUP_CHANGED` と `onDestroy` だけ）を読み、数が契機ごとに消えて 3 回に届かない経路が無いことを確かめた。
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/ch34-collector-send-byte-limit` → `[]`。`correction-review.md` は作っていない）。

## code-verify の結論
- 結論: 申告と実測が不一致（2 件。R23・R24）—— 走らせた検証コマンド 28 本はどれも rc=0 で申告と一致し、本人の決定 Q3（3 回・大きさに依らず）は PC・携帯とも、Q4 は PC で、壊すと試験が落ちる（携帯の Q4 は壊すと試験が終わらず、緑にならない）。ただし、PC の 24 時間（D17（仮））は値を変えても全部の試験が通り（R23）、時計が戻ると 413 の印の記録の送り直しが PC・携帯とも遅れる（R24。失いはしない）
- 確かめた範囲: tasks の検証コマンド 28 本（`tools/smoke.sh`・`cargo test` の全体・gradle の全体・detekt を含む。gradle の絞った 4 本は全体の実行と XML の数えで代えた）・`check_scenarios.py`・`plan_fix.py pending`。作業ツリーで一時的に壊した実験は PC 10・携帯 10（A10 は絞って 2 回）で、時計の戻りの一時の試験は PC 1・携帯 1。上限の値は python で独立に計算した。Task 11 の差分（`sender.rs`・`Sender.kt`・試験 4 ファイル・detekt の基準・契約の文書）を読み、Task 11 の前の文書と録画のファイルに検査の grep を当てた
- 見ていない範囲: 録画の撮り直し（`record-run`。エミュレータと Windows Sandbox）、Windows の実機と runner での `tests/runtime_windows.rs`（本物のトースト）、携帯のエミュレータの計測テスト、本番の PC での流し切り（10.1・物理 realdata）、携帯の A10（Q4 を壊した版）がどの assert で落ちるか（試験が終わらず JVM を止めた）、`VANISHED_PER_RECORD` の今回の独立の再計算（前回の結果を採った）

## security review（62c1ce6..4d03d37）

見た経路:
- 外 → サーバ `POST /ingest`・`/api/ingest` → `DefaultBodyLimit::max(INGEST_BODY_LIMIT_BYTES)` の層 → `ingest_route` が `authorize_versioned` を本文の取り出し（`body?`）より先に呼ぶ（`crates/server/src/lib.rs:2529-2531`・`:4719-4724`）。上限の層を足しても認証の外に出る道は無い（4）
- PC 送信: `Sender::flush` の 413 → ログ `send_too_large`（件数・`413`・`bytes=`）→ 印 `too_large`（メモリ）→ `runtime.rs` → `too_large_notice::held_line` / `heartbeat_held_line`（件数・バイト数・理由の種別）（3。中身が出ないことは既存の試験 `ch34_notice_runtime_*` が URL・題名・`raw` を仕込んで見ている）
- PC 通知: `TooLargeNotice::after_send` → トースト `too-large`（文言は件数だけ・XML はエスケープ。`too_large_notice.rs:31-49`）→ 状態のファイル `too-large-notice.json`（行の UUID だけ。`NoticeState`）（2）
- PC 履歴: 見回りの未送信 → `pending_vanished_of`（`c02-browser-history` の `kind: vanished` の `external_id` を集めるだけ）→ `Planner` → `queue_vanished` で新しく積む分から除く。メモリの中だけで、外へ出ず保存もしない（2）
- 携帯送信: `Sender.kt` の `hold` → `Telemetry.line("send_too_large_held", source, count=1, bytes, error=理由)`（論理ソース・件数・バイト数・理由だけ）→ `TooLargeLedger` → 端末のファイル `too-large-held.json`（識別子・理由・バイト数だけ。アプリの置き場 `store(...)`）（2）
- 携帯保持: `Retention.enforce` の 90 日の側 → `Outbox.dropHead(..., skip = 台帳)` → `SegmentStore.dropHead` が台帳の行を飛ばす。2 GB の側（`dropUntilBytes`）は台帳を見ず、捨てた識別子を `onRecordsDropped` が台帳と印から外す（2。保持の延長は本人の答え Q1・D10）
- 縦串: `tools/smoke.d/202612051300_ch34-send-byte-limit.sh` → `examples/send_byte_limit_smoke.rs`（tempdir の未送信を `http://$BIND` へ送る。合言葉を引数で渡すのは ST08 の台本と同じ型）。録画の `ch34-desktop.ps1` の偽サーバは `IPAddress::Loopback` で待つ（2）
安全の決め手: サーバの `/ingest` は本文を取り出す前に資格情報を確かめる（`ingest_route` の `authorize_versioned` が `body?` より先）ので、足した上限の層は認証の外から届く道を作らない —— 確かさ 4。一時の試験（`crates/server/src/zz_secprobe_tests.rs`。走らせた後に消し、`lib.rs` を戻した）で本物の router に要求を組み、`/ingest` と `/api/ingest` のそれぞれで本文 10 B・2,097,152 B・2,097,153 B を送った: 資格情報なし・誤った token はどれも `401`、正しい token は `400`・`400`・`413`（`test result: ok. 1 passed`）。収集アプリ側の新しいログ・通知・ファイルは件数・バイト数・理由・UUID だけで、記録の中身を持たない（2〜3。PC は既存の試験が中身を仕込んで落とす形）
見ていない範囲: Windows の本物のトースト（`toast.rs` の `show_tagged`）と携帯の常駐の通知の実機表示、録画の台本 `tools/recording/ch34/*` の Windows Sandbox での実行、携帯の `Sender.kt` の束の組み立ての全行（ログと台帳への書き込みの行だけを読んだ）

指摘なし

範囲外: なし

## /code-review（62c1ce6..6619e96）

見た: Claude Code の組み込みの `/code-review`（4 件）。写しは scripts/code_review_record.py

## R25. After one 413 on a 1-row batch, every later send sends only that one row until it gets two more 413s, is accepted, or is rejected per-item. Any other reply (5xx, 401, 426, unreadable body) or a network failure leaves `single_413` unchanged, so the pin stays and no other row in the outbox is sent. The Kotlin `Sender.forcedBatch` behaves the same way through `single413`. Fix: count a send as an attempt even when the reply is not a 413, or end the pin after N sends that are not 413s, so the rows behind can still go.
- 成果物: crates/collector-windows/src/sender.rs:326
- 根拠: A reverse proxy returns 413 once for a 1.5 MB row, then 502 for that body from then on. `single_413 = (id, 1)` never reaches 3, `forced` is always that row, and every later record (PC or phone) stays in the outbox indefinitely.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 釘（`single_413`）を外しても、後ろの行は流れない。先頭の 1 件を含む本文に 502 を返す送り先では、釘が無くても次の束は同じ先頭から組まれる（未送信の順。1 MiB を超える行は単独の束、小さな行は後ろと同じ束）ので、どちらの作りでも要求はすべて先頭を含み、後ろは送られない。一時の試験で再現した（`sender.rs` の tests に足して走らせ、消した。未送信は先頭（1,500,000 バイト／1,000 バイト）＋1,000 バイトの行 2 件、送り先は 1 回目だけ 413・以後は先頭を含む本文に 502・含まない本文は受理、12 契機）: 今の作り `SCRATCH head=1500000 requests=12 with_head=12 tail_only=0 left=3`・`head=1000 … with_head=12 tail_only=0 left=3`、提案の直し（413 以外の応答で釘を外す一時の行を足した版）も同じ `with_head=12 tail_only=0 left=3`。後ろを止めているのは先頭の行に 502 を返す送り先で、釘ではない（D16（仮）の「413 以外の応答では数を変えない」は、413 と別の応答が交互に返る送り先で印が付かなくなるのを防ぐための形で、そのまま残す）。網の失敗・401・426 も同じで、釘の有無に依らずその契機は何も受理されない
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## R26. `forcedBatch` calls `outbox.presentOf`, which reads every segment while holding the outbox lock, on the send path. Its own doc says not to use it there ('全区切りを読むので送信の経路では使わない'), and `add` waits while it runs. It runs whenever the pinned or due-for-retry row is missing from the 200-row head window. `dueRetry()` does not filter by contract version, but `headStored(..., upTo)` does. Fix: filter `dueRetry` by `contractVersion <= upTo` and use a cheap way to check that the row still exists, or skip the check when the window is short.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt:371
- 根拠: A 413-held row is due for its 24h retry while the server's accepted version A is below the row's version, or the row has fallen outside the window. Every flush then decodes the whole outbox under the lock (up to 2 GB), which stalls collection writes on each send.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 11.2 —— `forcedBatch`（`Sender.kt`）の窓を版で絞らずに読むようにした（版が A を超える行を「窓に無い」と取り違えて全区切りを読まない。版が A を超えれば送らず、いつもの束を組む）。窓に無いときの `presentOf` は、同じ記録について 1 時間に 1 回まで（読めない区切りがあれば null で印を外さない今の扱いは残す）。`presentOf` を Sender の引数にして試験で数える。試験 `送り直しの記録の版がAを超えても 契機ごとに全区切りを読まず 要求も出さない`（3 契機で 0 回）と `窓に無い送り直しの記録は 全区切りを1時間に1回だけ読み 無ければ印を外す`（3 契機で 1 回・1 時間後に 2 回目で印が外れる）を足した。窓を版で絞る形に戻すと前者が、1 時間の間引きを外すと後者が落ちる
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）

## R27. `/ingest` now sets an explicit 2 MiB body limit and clients rely on a 413 reply. But the utoipa annotation that feeds the generated API contract (`src/bin/openapi.rs`) still lists only 200/400/401/426. Fix: add `(status = 413)` to the `responses(...)` of the `#[utoipa::path]` for `/ingest`.
- 成果物: crates/server/src/lib.rs:2512
- 根拠: Anyone writing a client from the generated OpenAPI contract never sees a 413 response, although `docs/collector-contract.md` and both collectors now treat it as a defined outcome.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.1 —— `/ingest` の `#[utoipa::path]` に `(status = 413, description = …)` を足し、`docs/openapi.json` を `cargo run -p ashiato-server --bin openapi` で作り直した。試験 `ch34_openapi_lists_413_for_ingest`（`ch34_tests.rs`。生成した契約の `/ingest` の応答に 413 がある）を足した
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）

## R28. `after_send` reads `too-large-notice.json` from disk on every send, even when nothing is held and nothing has ever been notified. The module and runtime comments say this work happens only when needed. Fix: return early when `held.count == 0` and the in-memory `session` is empty and the file was already loaded once, or keep the loaded state in memory.
- 成果物: crates/collector-windows/src/too_large_notice.rs:177
- 根拠: A normal PC with no oversized rows still does a file read every 5 minutes for the whole session. If the state directory cannot be read, it also writes a `too_large_notice_state_unreadable` log line on every send.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1 —— `TooLargeNotice` に「前の契機で覚え（ファイルとメモリ）が空で、送らない行も無かった」印を持たせ、その間は送らない行が現れるまでファイルを読まない（空のファイルを変えるのはこの係だけ）。試験 `ch34_notice_nothing_held_does_not_read_the_memory_every_round`（読めないファイルを置いても「読めない」のログが出ない・送らない行が現れたら読む・知らせた行が無くなって覚えが空に戻るとまた読まない）を足した。早く戻る行を外すと落ちる
- 判定: ADDRESSED（re-review 6 @f240b0789e8a70374747bdb37a63e15063289076）


## final review（62c1ce6..97b9b21）

3 回目の final reviewer の判定は「With fixes」。Task 11 と R23〜R28 の処置は、振る舞いとしては D15〜D17 と契約の文書のとおりで、記録を失う経路も無い。ただし R26 の処置（f240b07）で携帯の detekt が落ちている（R29。Important）。R30〜R34 は Minor で、うち R31〜R33・R34 は Task 11 の reviewer の F1〜F3・⚠️1 が未処置のまま残っていたもの。Task 11 の F4（報告の数の誤記）と ⚠️2（送り直しで通知を出し直さないこと。`sender.rs:437-439` で印を外さず時刻だけを書き換えるので構造で担保）・⚠️3（Scenario の印。`check_scenarios.py` OK）は問題なし。参考: R25 の却下の根拠「釘が無くても要求は必ず先頭を含む」は、PC が `sender.rs:375` の `sort_by_key(sends_late)` で履歴の行を後ろへ回すので、釘の行が 1 MiB 近い履歴の行のときだけ不完全。ただし履歴の行は小さく前景の行と同じ束に入るので、結論（判定）は変わらない。

## R29. 携帯の detekt が HEAD で落ちる（tasks 11.2 の検証コマンドと CI の `./gradlew detekt` が赤）
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt / collector-android/app/src/test/kotlin/dev/ashiato/collector/Ch34Single413Test.kt / collector-android/config/detekt-baseline.xml
- 根拠: `./collector-android/gradlew -p collector-android detekt` が 5 weighted issues で BUILD FAILED。collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt:53 の LongParameterList（R26 の処置で作り口に `presentOf` が増え、collector-android/config/detekt-baseline.xml:350 の ID が古い署名のまま）・Sender.kt:382 の `forcedBatch` の NestedBlockDepth と ReturnCount（return が 4 つ）・collector-android/app/src/test/kotlin/dev/ashiato/collector/Ch34Single413Test.kt:352・:370 の Wrapping（`;` の後に改行が無い）。R26 の処置（f240b07）で入った。2 回目の code-verify（1958c6004）は detekt を緑と記録しているが、re-review 6 は detekt を走らせていない（Important）
- kind: technical
- 提案: 試験の 2 か所は文を行に分ける。`forcedBatch` は窓に無いときの確かめ（presentOf の間引き）を小さな関数に切り出し、深さと return の数を下げる。作り口の LongParameterList は baseline の ID を新しい署名に付け替える（Task 11 と同じ形）。直した後に tasks 11.2 の detekt の検証コマンドを走らせ直す
- 処置: fixed 11.2 —— 試験 `Ch34Single413Test.kt` の 2 か所の `;` で並べた文を行に分けた。`forcedBatch`（`Sender.kt`）は、窓に無い記録の確かめを `recheckPresence` に、期限の来た印を `dueRetries` に切り出し、return を 2 つにした（R31 と一緒）。作り口の LongParameterList は `collector-android/config/detekt-baseline.xml` の ID を `presentOf` を足した署名に付け替えた（Task 11 と同じ形）。tasks 11.2 の検証 `./collector-android/gradlew -p collector-android detekt` → BUILD SUCCESSFUL（rc=0）
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）


## R30. 携帯で、24 時間後の送り直しが 413 になると、直前の 413 で立てた半分の規則が消える（PC と逆。R15 と同じ型の不揃い）
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt:539-540。`tooLargeVerdict` は 1 件の束なら `retrying` かどうかに依らず `nextCountCap` / `nextByteCap` を null にする。同じファイルの `verdictOf`（:577-581）の注記「24 時間後の送り直しは割った束とは別なので、その規則に触れない」とも、PC（crates/collector-windows/src/sender.rs:434-441。送り直しのときは `refused` に触れない）とも食い違う。順: 2 件以上の束が 413 → 次の契機に送り直しの期限が来る → 送り直しも 413 → 次の普通の束から件数の半分の規則が抜ける。バイトの側は `byteCeiling` が残るので多くは断られた本文の半分以下に収まり、失うものは無い（Minor）
- kind: technical
- 提案: 539-540 を `if (retrying == null)` で囲み、送り直しの 413 の後も半分の規則が残ることを試験で固定する
- 処置: fixed 11.2 —— `tooLargeVerdict`（`Sender.kt`）の 1 件の束の分岐で、`nextCountCap` / `nextByteCap` を消すのを `retrying == null` のときだけにした（PC の `sender.rs` と同じ。送り直しの 413 は半分の規則に触れない）。試験 `2件以上の束の413の後に 24時間後の送り直しも413なら 次の束は半分のまま` を足した。直す前の本体では `expected:<2> but was:<4>` で落ちる
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）


## R31. 携帯の `dueRetry` が窓に無い・版が A を超える印を選び続け、ほかに期限の来た印が送り直されない（Task-11 F2 が未処置。R26 の処置でも解けていない）
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt:406-410（`dueRetry` は期限の来た印から識別子の最小を 1 件選び、版でも窓でも絞らない）と :382-400（その記録が窓に無い・版が A を超えると `forcedBatch` は null を返し、次の契機も同じ識別子が選ばれる）。R26 の提案の前半（`dueRetry` を版で絞る）は採られていない。PC は `pending` を版で絞ってから選ぶ（crates/collector-windows/src/sender.rs:330-345）のでこの偏りが無い。窓の外は `clearSkipped` の後のような一時的な場面、A が下がるのはサーバを戻したときだけで、失うものは無い（Minor）
- kind: technical
- 提案: 候補を「窓にあって版 ≤ A」の印に絞ってから最小を選ぶ（PC と同じ形）
- 処置: fixed 11.2 —— `forcedBatch`（`Sender.kt`）は、期限の来た印の全部（`dueRetries`）を窓から探し、「窓にあって版 ≤ A」の印から識別子の最小を選ぶ（PC と同じ形）。どれも選べないときだけ、窓に無い印の最小を 1 時間に 1 回まで全区切りで確かめる（R26 の間引きは残す）。試験 `期限の来た印の最小の記録の版がAを超えても ほかの期限の来た記録をその1件だけで送り直す` を足した。直す前の本体では `expected:<[[b]]> but was:<[]>` で落ちる
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）


## R32. PC は、数えている記録が `eligible` から外れた契機で 1 件の 413 の数（`single_413`）を消す。携帯は保つ（Task-11 F1 が未処置）
- 成果物: crates/collector-windows/src/sender.rs
- 根拠: crates/collector-windows/src/sender.rs:321-325。`eligible` は契約の版 A でも絞るので、`/contract` が一時的に低い版を返すと 413 の数が 0 に戻る。D16 が数を消すのは「受理」と「1 件ごとの結果で断られた」だけで、携帯（collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt:398 の `forcedBatch`）は未送信に残っていれば数を保つ。PC は何も捨てず、印が付くのが遅れるだけ（Minor）
- kind: technical
- 提案: 消す条件を「`pending_ids` に無い」だけにする
- 処置: fixed 11.1 —— `sender.rs` の `single_413` を消す条件を「`pending_ids` に無い」だけにした（携帯と同じ）。試験 `ch34_single413_lower_contract_version_round_keeps_the_count`（413 を 3 回 → 版 A=0 の契機は送らない → 版 A=1 の契機の 413 で印が付く）を足した。`eligible` で見る形に戻すと `版の下がった契機で数が消えた` で落ちる
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）


## R33. 携帯の送り直しの 413 で `heldAt[retrying] = clock()` を 2 度入れている（Task-11 F3 が未処置）
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt:574（`verdictOf`）で入れた後、:541（`tooLargeVerdict`）が同じ代入をもう一度する。害は無いが、413 のときだけ特別に時刻を数え直すように読める（Minor）
- kind: technical
- 提案: :541 を消す（R30 と一緒に直せる）
- 処置: fixed 11.2 —— `tooLargeVerdict`（`Sender.kt`）の `heldAt[id] = clock()` を消した（`verdictOf` の頭で入れる 1 回だけ）。R30 と同じ変更。24 時間の数え直しは既存の試験 `24時間後の送り直しが413なら 印と台帳を残し 24時間に満たない契機は載せず 通知の元の件数も増えない` が通ることで確かめた
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）


## R34. tasks.md の 11.1 の文書の項目が「413 以外の応答で数え直し」と書き、同じ節と D16（0 に戻さない）に矛盾する（Task-11 ⚠️1 が未処置。誤りは計画の側）
- 成果物: openspec/changes/ch34-collector-send-byte-limit/tasks.md
- 根拠: openspec/changes/ch34-collector-send-byte-limit/tasks.md:187 と :184・design.md D16。実装（PC・携帯）と docs/collector-contract.md:268（「`413` 以外の応答では 0 に戻さず」）は D16 に従っている（Minor）
- kind: technical
- 提案: tasks.md:187 の文を D16 に合わせる（実装は変えない）
- 処置: fixed 11.1 —— tasks.md 11.1 の文書の項目を「413 以外の応答でも届かない回でも数を 0 に戻さない（D16）」に直した。実装と `docs/collector-contract.md` は変えていない
- 判定: ADDRESSED（re-review 7 @ef99309a32f13532471e20e60de58330ffc8b96b）
