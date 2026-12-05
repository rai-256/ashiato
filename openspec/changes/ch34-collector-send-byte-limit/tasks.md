# CH34 実装タスク — 収集アプリの送信を、サーバの本文の上限に収まる束で送る

読む順: `proposal.md` → `design.md`（D1〜D12）→ `specs/*/spec.md` → `premises.md` → `defaults.md`（C1〜C9 の根拠）→ このファイル → `docs/changes/CH34.md`（依頼の逐語・壊してはいけないもの・完了の判定）→
`crates/collector-windows/src/sender.rs` の `Sender::flush` と試験 → `crates/collector-windows/src/history/fetch.rs` の `vanished_chunks` と `history/collect.rs` の `queue_vanished` →
`collector-android/.../Sender.kt` の `nextBatch`・`verdictOf` と `Retention.kt` の `Drainer`。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。サーバの DB を使う試験は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list`（gradle は結果の XML）の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust / Kotlin はコメント（`// Scenario: 大きな記録が並んでも、1 回に送る本文は束の上限以下である`）、bash は `echo "== Scenario: …"`。
  印の名前は `specs/*/spec.md` の `#### Scenario:` と**一字一句合わせる**。この change の Scenario は 33 本（`desktop-collection` 19・`device-collection` 11・`record-envelope` 3）で、下の Task が全部を名指しする
- **PC の Task（1〜6）を先に終える。** PC の送信は本番で今も止まっている。携帯（Task 7・8）が大きくなって PC を遅らせると分かったら、手を止めて ledger に書き、A で返す（design D9 の反転条件。携帯を別の change に分けるかを人間が決める）
- **本人の決定**: Q1（携帯で 1 件でも送れない記録は、未送信に残し、今の保持の上限（90 日）で捨てる。推奨・答え待ち。design D10）。
  聞かない既定: D1・D8。仮: D2・D4・D5・D6・D7・D9（反転条件は design）
- **捨てない**: PC は何も捨てない・切り詰めない・別のファイルへ移さない（D6）。携帯の記録は Q1 のとおり、保持の上限より早く捨てない（D10）
- **見回りを止めない**: PC の 1 回の送信の契機で出す記録の要求は 1 つまで（413 で割った束は次の契機。D5）。`SUSPEND_GAP_SEC` を超えて止める形を作らない
- **今の送り方を壊さない**（`docs/changes/CH34.md` の「壊してはいけないもの」）: 件数の上限 200・受理された分だけを取り除く・426 / 401 / 読めない応答で何も取り除かない・断られた分を飛ばす印と `retry_all`・
  版で断られた行の `probe` と待ち・履歴を後ろへ回す並び・携帯の続けて送る規則と保持の上限・送り先の変更の保留。今ある `sender.rs` の試験と `Sender.kt` の試験は書き換えずに通す
- **送らない印は `skipped` と別の集合に持つ**（`too_large` / `tooLarge`）。`retry_all`・`clear_skipped` で消さない（D6）
- **バイト数は実際に送る本文の UTF-8 で測る**（携帯は `encodeToByteArray().size`。`String.length` を使わない。D2）
- **ログに私的な内容を出さない**（D8）: 新しいログは件数・バイト数・状態符号・理由の種別・論理ソースだけ。本文・URL・題名・原文を載せない
- **行の形と送信の契約を変えない**: 未送信の行の欄・送信の封筒・送信契約の版・`/contract` の応答（`tools/check-contract-version.sh` と `st54_tests.rs` の逐語の試験が落ちない）。サーバの上限の値は 2,097,152 のまま（D3）
- **新しい Rust の crate・Android の依存を足さない**（D3。上限の値は共有の材料 `docs/contracts/ingest-limits.json` で固定する）
- **長いコマンドは `scripts/quiet-run`**（cargo test・gradle・`tools/smoke.sh`）。試験の名前の接頭辞は `ch34_`（Rust）・`Ch34`（Kotlin のクラス名）。サーバの試験は `crates/server/src/ch34_tests.rs`
- 縦串は新しいファイル `tools/smoke.d/202612051300_ch34-send-byte-limit.sh` に置き、`tools/smoke.sh` の本体に書き足さない

## Task 1: 上限の値を共有の材料で固定し、サーバの `/ingest` に明示する（design D3）

- [ ] 1.1 `docs/contracts/ingest-limits.json` を作る（`{"ingest_body_limit_bytes": 2097152, "batch_body_limit_bytes": 1048576}`。頭の注記の欄は置かない —— JSON なので、意味は `docs/collector-contract.md` に書く（Task 9））。
  サーバ: `crates/server/src/ingest.rs` に `pub const INGEST_BODY_LIMIT_BYTES: usize = 2_097_152;` を置き、`crates/server/src/lib.rs` の `/ingest` の経路に `.layer(axum::extract::DefaultBodyLimit::max(ingest::INGEST_BODY_LIMIT_BYTES))` を付ける（ほかの経路は触らない）。
  `crates/server/src/ch34_tests.rs`（`lib.rs` に `#[cfg(test)] mod ch34_tests;`）に試験を置く: 本文がちょうど 2,097,152 バイトの要求（JSON として読めなくてよい）が 413 にならないこと、2,097,153 バイトが 413 で `core.event` の行が増えないこと、`INGEST_BODY_LIMIT_BYTES` が材料の `ingest_body_limit_bytes` と同じこと。
  Scenario「上限ちょうどの本文は、大きさを理由に断られない」「上限を 1 バイト超える本文は 413 で断られる」「収集アプリが持つ取り込み口の上限は、サーバの上限と同じ値である」（サーバの値の側）の印を置く。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server ch34_ && test "$(cargo test -p ashiato-server ch34_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server st54_'` rc=0

## Task 2: PC の束を、件数とバイト数の両方で切る（design D2・D3）

- [ ] 2.1 `crates/collector-windows/src/sender.rs` に `INGEST_BODY_LIMIT_BYTES = 2_097_152` と `BATCH_BODY_LIMIT_BYTES = INGEST_BODY_LIMIT_BYTES / 2` を置き、`Sender::flush` の束を「候補を今どおり並べた後、先頭から 200 件まで、かつ直列化した本文（`[`・`]`・`,` を含む UTF-8 のバイト数）が束の上限以下」で切る。
  先頭の 1 件だけで束の上限を超え `INGEST_BODY_LIMIT_BYTES` 以下なら、その 1 件だけの束にする。`probe`（版で断られた行の当たり直し）を足すときも、足した後の本文が束の上限以下になるように切る。
  送るたびに本文を組み直さず、1 件ずつ直列化した長さを足して決めてから、選んだ行だけで本文を 1 回組む（送る本文と測った本文が同じになること）。
  試験（`sender.rs` の `#[cfg(test)]`。偽の送り先で送った本文を受け取る）: 340 KB の行 7 件 + 小さな行の未送信で、送信の契機ごとにどの本文も 1,048,576 バイト以下で、受理されたぶん未送信が減ること／
  日本語の題名の行で文字数なら収まりバイト数では超える量のとき、本文の UTF-8 のバイト数が上限以下のこと／先頭が 1,500,000 バイトの行のとき、その 1 件だけを載せ、次の契機で後ろを載せること／1 KB の行 500 件で 200 件を載せること／
  生存信号の送り手（`Sender::heartbeat`）にも同じ切り方が当たること／`docs/contracts/ingest-limits.json` の 2 つの値が定数と同じこと。
  Scenario「大きな記録が並んでも、1 回に送る本文は束の上限以下である」「多バイトの文字を含む記録は、文字数でなくバイト数で測る」「束の上限を超える 1 件は、その 1 件だけで送る」「本文が小さければ、今どおり 1 回に 200 件まで送る」「収集アプリが持つ取り込み口の上限は、サーバの上限と同じ値である」（PC の値の側）の印を置く。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_batch_ && test "$(cargo test -p ashiato-collector-windows ch34_batch_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows sender::'` rc=0

## Task 3: PC の 413 を、次の契機で割って送り、1 件でも送れない行に送らない印を付ける（design D5・D6）

- [ ] 3.1 `Sender::flush` で状態符号 413 を、今の「応答が読めない」の枝より先に見る: 何も取り除かず、ログ `send_too_large`（件数・バイト数・`413`）を出し、その契機を終える（2 つ目の要求を出さない）。
  断られた束（n 件・b バイト）を覚え、次の契機の束を「件数 ≤ max(1, n/2)」かつ「バイト ≤ b/2」にする（件数の上限は次の 1 回だけ）。以後その送り手の束のバイトの上限を `min(BATCH_BODY_LIMIT_BYTES, b/2)` として起動し直すまで覚える。
  1 件だけの束が 413 なら、その行を `too_large` の集合（`skipped` とは別。メモリだけ）に入れる。送る前に測って 1 件で `INGEST_BODY_LIMIT_BYTES` を超える行も、送らずに `too_large` に入れる。
  `too_large` の行は候補から除き、`retry_all` と `clear_skipped` では消さない。もう未送信に無い行は `too_large` から外す。行を捨てない・切り詰めない・`outbox.broken.jsonl` へ移さない。
  `Sender` に送らない行の件数と合計のバイト数と、送らない行の識別子を返す読み口を足す（Task 4 が使う）。
  試験: 200 件の束が 413 のとき、次の契機の束が 100 件以下で前と同じ束でなく、何も取り除かれていないこと／413 の契機で要求が 1 つだけであること／どの要求にも 413 を返す送り先で 4 契機続けて、続いた 2 回の束が同じでないこと／
  先頭 1 件の束が 413 の後、次の契機でその行を載せず後ろを載せ、その行が未送信に残ること／1 件で 2,097,152 バイトを超える行が先頭にあるとき、その行を載せた要求が出ず後ろが送られ、その行が残ること／
  送らない行だけが残ったとき要求が出ないこと（`retry_all` で送り直さない）／新しい `Sender`（起動し直しの代わり）が、1 件で 413 になった行（2,097,152 バイト以下）を 1 件だけの束で 1 回送ること／
  今の 426・401・読めない応答・件数の合わない応答の試験がそのまま通ること。
  Scenario「413 で断られた束は、次の契機で半分以下の件数にして送る」「413 で断られた契機では、送り直さない」「413 を返す送り先に、同じ束を 2 回続けて送らない」「1 件でも断られる記録は、後ろの記録を止めない」
  「取り込み口の上限を超える 1 件は、送らずに残し、後ろを送る」「送らない記録だけが残っても、送り直さない」「起動し直すと、1 件で断られた記録をもう一度だけ 1 件で送る」の印を置く。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_too_large_ && test "$(cargo test -p ashiato-collector-windows ch34_too_large_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows sender::'` rc=0

## Task 4: PC で送らない行を、ログと通知で知らせる（design D7・D8）

- [ ] 4.1 送らない行があれば、送信の契機ごとにログ `send_too_large_held`（件数・合計のバイト数・理由の種別 `413` / `over_limit`）を 1 行出す（`telemetry::line` の形。本文・URL・題名・原文を載せない）。
  新しい `crates/collector-windows/src/too_large_notice.rs`（純粋な決め方と状態のファイル。ubuntu で走る）: 知らせた行の識別子を PC の置き場の `too-large-notice.json` に覚え（書き方は `outage_notice.rs` の覚えと同じ）、
  まだ知らせていない行に送らない印が付いたときだけ「通知を出す」と決め、もう未送信に無い行の識別子を忘れる。書けない・読めないときはログに種別だけ残して収集を止めない。
  `toast.rs` に札 `TOO_LARGE_TAG = "too-large"` を足し、`runtime.rs` の送信の後で決め方を呼んで、出すときだけトーストを出す（題「送れない大きな記録があります」、本文「n 件の記録が大きすぎて送れません。PC に残しています。」。件数だけ）。
  `runtime.rs:1117-1134` の契約の版の通知の最も古い行の数えから、送らない印の行を外す。
  試験（`too_large_notice.rs` と `runtime.rs` の `#[cfg(test)]`。トーストは今の試験と同じく偽の口で数える）: 送らない行が 0 → 1 件で通知が 1 回出て、同じ 1 件のままの次の契機では出ないこと／
  覚えのファイルを残したまま決め方を作り直し（起動し直しの代わり）、同じ行に印が付き直しても出ないこと／URL と題名を持つ行に印が付いたときのログに件数・バイト数・種別があり、URL・題名・原文が無いこと／
  30 日前に積んだ送らない行と 2 日前に積んだ版で残している行があるとき、契約の版の通知の日数が 2 日であること。
  Scenario「送らない記録ができると、通知が 1 回出る」「起動し直しても、同じ件数で通知を出し直さない」「送らない記録のログに、本文と URL と題名が出ない」「送らない記録は、契約の版の通知の日数に数えない」の印を置く。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_notice_ && test "$(cargo test -p ashiato-collector-windows ch34_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0

## Task 5: 「消えた」記録 1 件を 256 KiB 以下にし、版をまたぐやり直しで同じ訪問を 2 件目に積まない（design D4）

- [ ] 5.1 `crates/collector-windows/src/history/fetch.rs` の `vanished_chunks` の 1000 を、消えた訪問 1 つが記録の本文に占める最大のバイト数（識別子 `v1:visit:` + 64 桁・日数は `i64` の最大の桁・真偽 3 つ。`raw` と `payload` の両方に載る）と封筒の残りの欄の最大から、記録 1 件の本文が 262,144 バイト以下になる件数の定数 `VANISHED_PER_RECORD` に替える（計算の根拠をその定数の注記に書く）。
  整列してから件数で区切る形は変えない（バイトで区切らない）。`history/collect.rs` の `queue_vanished` で、そのブラウザ・プロファイルの「消えた」記録が未送信にあれば、載っている消えた訪問の識別子を集めて新しく積む分から除く（帳面からは今どおり外す）。
  未送信を読むのは、消えた訪問が 1 件以上あった取得のときだけ。未送信にある記録は区切り直さない。
  試験: 3000 件の消えた訪問で、積んだ記録の本文がどれも 262,144 バイト以下で、3000 件がちょうど 1 つずつの記録に載ること／`VANISHED_PER_RECORD` 件を日数と真偽が最大の大きさで作った記録が 262,144 バイト以下であること／
  同じ 3000 件の取得を成功を書く前に止めてやり直すと、同じ識別子の記録になること（未送信で畳まれて増えない）／1000 件を 1 件にまとめた記録を未送信に置き、帳面を保存する前の状態からこの版でやり直すと、その 1000 件の訪問が新しい記録に載らず、置いた記録がそのまま残ること／
  正典の「取得をやり直しても『消えた』記録は増えない」の今の試験がそのまま通ること。
  次の 3 つの Scenario の印を置く（名前は一字一句。中のかぎ括弧も含む）: `3000 件の訪問が消えても、「消えた」記録はどれも 256 KiB 以下である` / `同じ取得をやり直すと、同じ区切りの「消えた」記録になる` / `区切りの件数が違う版で積んだ「消えた」記録があっても、同じ訪問を 2 件目に載せない`。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_vanished_ && test "$(cargo test -p ashiato-collector-windows ch34_vanished_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows history::'` rc=0

## Task 6: PC の縦串 —— 2.5 MB の溜まりを本物の取り込み口へ送り切る

- [ ] 6.1 `crates/collector-windows/examples/send_byte_limit_smoke.rs` を作る（引数は送り先の URL と合言葉）: 一時の置き場に PC の未送信を作り、本物の形の 340 KB 前後の「消えた」記録 7 件（1000 件ずつ。今の版が積んだ形）と、1 KB 前後の前景の窓の記録を合わせて 2.5 MB ぶん積む。
  `HttpTransport` と `Sender::ingest()` で、`GET /contract` の版を確かめてから、未送信が空になるまで（上限 100 回）送信を繰り返す。各要求の状態符号を数え、413 が 1 度でもあるか、空にならなければ rc=1。最後に積んだ件数を標準出力に 1 行で出す。
  `tools/smoke.d/202612051300_ch34-send-byte-limit.sh` を作る: `echo "== Scenario: 2.5 MB ぶん溜まった未送信が、本物の取り込み口に全部受け付けられる"` の後で、その道具を `"http://$BIND"` と `$API_TOKEN` で走らせ、
  `core.event` にその道具が使った端末識別子の行が積んだ件数だけあることを `psql` で確かめる（違えば `exit 1`）。
  検証: `scripts/quiet-run smoke -- tools/smoke.sh` rc=0
  検証: `bash -c 'grep -Fq "== Scenario: 2.5 MB ぶん溜まった未送信が、本物の取り込み口に全部受け付けられる" tools/smoke.d/202612051300_ch34-send-byte-limit.sh && cargo build -q -p ashiato-collector-windows --example send_byte_limit_smoke'` rc=0

## Task 7: 携帯の束をバイト数でも切り、413 を割って次の契機で送る（design D2・D3・D5・D9）

- [ ] 7.1 `collector-android/.../LocationFix.kt` の `MAX_BATCH` の隣に `INGEST_BODY_LIMIT_BYTES = 2_097_152` と `BATCH_BODY_LIMIT_BYTES = INGEST_BODY_LIMIT_BYTES / 2` を置く。
  `Sender.kt` の `nextBatch` で読んだ候補（今どおり先頭から最大 200 件）を、送る本文の UTF-8 のバイト数（`encodeToByteArray().size`。配列の括弧と区切りを含む）が束の上限以下になる件数で切る。先頭の 1 件だけで束の上限を超え取り込み口の上限以下なら、その 1 件だけにする。
  `verdictOf` で 413 を「一時的な失敗」の枝から外し、PC の Task 3 と同じに扱う: 何も取り除かず、次の契機の束を「件数 ≤ max(1, n/2)」かつ「バイト ≤ b/2」、以後の束のバイトの上限を覚える、1 件の束の 413 と 1 件で取り込み口の上限を超える行に送らない印（`tooLarge`。`skipped` とは別。メモリだけ）。
  `tooLarge` は `headStored` で `skipped` と同じに除き、全部が断られたときの読み直し（`retry`）と `clearSkipped` で消さない。ログは `send_too_large`（件数・バイト数・`413`・論理ソース。`logEachSource` の形）。
  記録・生存信号・破棄の報告・原本の欠けの報告の送り手に同じに当たる（同じ `Sender`）。
  試験（`app/src/test/.../Ch34SenderTest.kt`。JUnit4 + 偽の送り先）: 400 KB の行 5 件 + 小さな行で、どの本文も 1,048,576 バイト以下で受理されたぶん取り除かれること／日本語の文字の行で UTF-8 のバイト数が上限以下のこと／先頭 1,500,000 バイトの行を 1 件だけで送ること／
  1 KB の行 500 件で最初の要求が 200 件であること／200 件の束の 413 の後の束が 100 件以下で前と同じでなく、何も取り除かれていないこと／どの要求にも 413 を返す送り先で 4 契機続けて、続いた 2 回の束が同じでないこと／
  先頭 1 件の束の 413 の後、次の契機でその行を載せず後ろを載せること／送らない行だけが残ったとき要求が出ないこと／定数が `docs/contracts/ingest-limits.json` の値と同じこと／今の `Sender` と `Drainer` の試験がそのまま通ること。
  Scenario「携帯で大きな記録が並んでも、1 回に送る本文は束の上限以下である」「携帯で多バイトの文字を含む記録は、UTF-8 のバイト数で測る」「携帯で束の上限を超える 1 件は、その 1 件だけで送る」「携帯で本文が小さければ、今どおり 1 回に 200 件まで送る」
  「携帯で 413 で断られた束は、次の契機で半分以下の件数にして送る」「携帯で 413 を返す送り先に、同じ束を 2 回続けて送らない」「携帯で 1 件でも断られる記録は、後ろの記録を止めない」「携帯で送らない記録だけが残っても、送り直さない」
  「収集アプリが持つ取り込み口の上限は、サーバの上限と同じ値である」（携帯の値の側）の印を置く。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch34SenderTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch34SenderTest*.xml | grep -c "<testcase ")" -ge 9'` rc=0
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest'` rc=0
  絞った検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Sender*" --tests "*Drainer*" --tests "*Ch34*"'` rc=0

## Task 8: 携帯で送れない記録を未送信に残し、件数を常駐の通知とログに出す（Q1。design D9・D10）

- [ ] 8.1 送らない印の付いた記録を未送信から取り除かない（`rejectedForGood` に回さない）。保持の上限（`Retention.kt` の 90 日・2 GB）は今どおり全部の未送信にかかる —— 印の付いた記録を上限の見回りから外さない（Q1 の推奨。答えが違えば design D10 のとおりこの Task だけを直す）。
  `Sender` に送らない記録の件数を返す読み口を足し、常駐の通知の文言（`ongoingBaseText` の組み立て）に「送れない大きな記録 n 件」を足す（0 件なら足さない。音の鳴る通知は増やさない）。
  印を付けたとき、ログ `send_too_large_held`（件数・合計のバイト数・理由の種別 `413` / `over_limit`・論理ソース）を出し、記録の原文と本文の値を載せない。
  試験（`app/src/test/.../Ch34RetentionTest.kt`。今の `Retention` の試験と同じ偽の時計）: 送らない印の記録が、積んでから 90 日を超えるまで未送信に残り、超えた後に取り除かれて理由「90 日を超えた」の破棄の報告に数えられること／
  送らない記録が 2 件のとき常駐の通知の文言に 2 件が出ること／写真の目録の記録に印が付いたときのログに件数・バイト数・種別・論理ソースがあり、原文と本文の値が無いこと。
  Scenario「携帯で送れない記録は未送信に残り、90 日で破棄の報告に載る」「携帯で送らない記録があると、常駐の通知に件数が出る」「携帯で送らない記録のログに、記録の中身が出ない」の印を置く。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch34RetentionTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch34RetentionTest*.xml | grep -c "<testcase ")" -ge 3'` rc=0

## Task 9: 送信の契約の文書と、完了の判定

- [ ] 9.1 `docs/collector-contract.md` の送る形（「送る間隔」の節の近く）に、束の切り方（200 件まで、かつ本文が 1,048,576 バイト以下。測るのは UTF-8 のバイト数）・取り込み口の上限 2,097,152 バイトと共有の材料 `docs/contracts/ingest-limits.json`・
  413 の扱い（何も取り除かず次の契機で半分。1 件で断られる行と上限を超える行は送らない印で後ろを流す。PC は残し続け、携帯は保持の上限に任せる）を書く。`docs/changes/CH34.md` の「完了の判定」が tasks の番号と合っていることを確かめる。
  検証: `bash -c 'grep -Fq "ingest-limits.json" docs/collector-contract.md && grep -Fq "1,048,576" docs/collector-contract.md && grep -Fq "413" docs/collector-contract.md'` rc=0
  検証: `python3 scripts/check_scenarios.py .` rc=0

## 人間の確認待ち（確認バッチ。PR が main に入った後）

Scenario ではない —— 完了の判定の実地の確かめ（design D11）。本番の PC に溜まった実物の未送信は、機械の側に写せない。

- [ ] 10.1 **本番の PC に正式版を入れて、溜まった記録が流れる**（D11）: CH34 の入った main で組んだ PC の収集アプリの**正式版**（本番のサーバと同じ系統）を本番の PC に入れ、
  `%LOCALAPPDATA%\ashiato\collector\outbox.jsonl` の行数が送信の契機ごとに減っていき、`collector.log` に 413（`send_too_large`）と `send_reply_unreadable` の 413 が出なくなること。7,013 行はおよそ 3 時間で流れる見込み。
  流れ切ったら、ブラウザ履歴と前景の窓の記録が 12-01 以降の日付でサーバに入っていること（稼働状況の画面か読み出し）。WSL から PC のログと置き場を読んで確かめてよい（読み取りだけ）。
  > 物理: realdata
