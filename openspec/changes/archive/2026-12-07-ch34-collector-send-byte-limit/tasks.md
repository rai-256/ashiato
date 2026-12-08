# CH34 実装タスク — 収集アプリの送信を、サーバの本文の上限に収まる束で送る

読む順: `proposal.md` → `design.md`（D1〜D12）→ `specs/*/spec.md` → `premises.md` → `defaults.md`（C1〜C9 の根拠）→ このファイル → `docs/changes/CH34.md`（依頼の逐語・壊してはいけないもの・完了の判定）→
`crates/collector-windows/src/sender.rs` の `Sender::flush` と試験 → `crates/collector-windows/src/history/fetch.rs` の `vanished_chunks` と `history/collect.rs` の `queue_vanished` →
`collector-android/.../Sender.kt` の `nextBatch`・`verdictOf` と `Retention.kt` の `Drainer`。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。サーバの DB を使う試験は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list`（gradle は結果の XML）の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust / Kotlin はコメント（`// Scenario: 大きな記録が並んでも、1 回に送る本文は束の上限以下である`）、bash は `echo "== Scenario: …"`。
  印の名前は `specs/*/spec.md` の `#### Scenario:` と**一字一句合わせる**。この change で新しく担保する Scenario は 83 本（`desktop-collection` の ADDED 40 と MODIFIED で足した 1・`device-collection` の ADDED 40・`record-envelope` 2。深掘り第 3 回 Q3 の後。Task 11 で足した 22 本を含む）で、下の Task が全部を名指しする。
  MODIFIED で写した既存の Scenario（desktop 25・device 15）は今の試験が印を持っている —— その試験を書き換えずに通す
- **PC の Task（1〜6）を先に終える。** PC の送信は本番で今も止まっている。携帯（Task 7・8）が大きくなって PC を遅らせると分かったら、手を止めて ledger に書き、A で返す（design D9 の反転条件。Q2 で本人が残した。携帯を別の change に分けるかを人間が決める）
- **本人の決定**: Q1（携帯で 1 件だけで送れない記録は、未送信に残し、積んでからの日数では捨てない。送れない記録の台帳に載せて起動し直しても守る。design D10）。Q2（携帯の送信にも PC と同じ規則をこの change で入れる。design D9。反転条件は残す）。
  Q3（1 件だけの束の 413 は、同じ 1 件が続けて 3 回で、大きさに依らず送らない印を付ける。design D15・FR-8 ★ 2026-12-07）。Q4（413 の次の半分の束でも、半分を超える先頭はその 1 件だけで送る。今の作り。design D14）。
  聞かない既定: D1・D8・D11。仮: D2・D3・D4・D5・D6・D7・D13・D16・D17・D18（反転条件は design）
- **捨てない**: PC は何も捨てない・切り詰めない・別のファイルへ移さない（D6）。携帯の送れない記録は Q1 のとおり、積んでからの日数（90 日の側）では捨てず、端末の空きを守る規則（2 GB の側）だけが掛かる（D10）
- **見回りを止めない**: PC の 1 回の送信の契機で出す記録の要求は 1 つまで（413 で割った束は次の契機。D5）。`SUSPEND_GAP_SEC` を超えて止める形を作らない
- **今の送り方を壊さない**（`docs/changes/CH34.md` の「壊してはいけないもの」）: 件数の上限 200・受理された分だけを取り除く・426 / 401 / 読めない応答で何も取り除かない・断られた分を飛ばす印と `retry_all`・
  版で断られた行の `probe` と待ち・履歴を後ろへ回す並び・携帯の続けて送る規則と保持の上限（台帳に無い記録への 90 日の側と 2 GB の側）・送り先の変更の保留。今ある `sender.rs` の試験と `Sender.kt` の試験は書き換えずに通す
- **送らない印は `skipped` と別の集合に持つ**（`too_large` / `tooLarge`）。版で絞った候補（`eligible`）の段で外し、`retry_all`・全部が断られたときの読み直し・`clear_skipped` で消さない。未送信から無くなった行の印は外す（D6・D9）
- **バイト数は実際に送る本文の UTF-8 で測る**（携帯は `encodeToByteArray().size`。`String.length` を使わない。D2）
- **ログに私的な内容を出さない**（D8）: 新しいログは件数・バイト数・状態符号・理由の種別・論理ソースだけ。本文・URL・題名・原文を載せない
- **行の形と送信の契約を変えない**: 未送信の行の欄・送信の封筒・送信契約の版・`/contract` の応答（`tools/check-contract-version.sh` と `st54_tests.rs` の逐語の試験が落ちない）。サーバの上限の値は 2,097,152 のまま（D3）
- **新しい Rust の crate・Android の依存を足さない**（D3。上限の値は共有の材料 `docs/contracts/ingest-limits.json` で固定する）
- **長いコマンドは `scripts/quiet-run`**（cargo test・gradle・`tools/smoke.sh`）。試験の名前の接頭辞は `ch34_`（Rust）・`Ch34`（Kotlin のクラス名）。サーバの試験は `crates/server/src/ch34_tests.rs`
- 縦串は新しいファイル `tools/smoke.d/202612051300_ch34-send-byte-limit.sh` に置き、`tools/smoke.sh` の本体に書き足さない（change の節の名前 `ch<NN>` を `tools/smoke.d/README.md` の名前の形に 1 行足す。Task 6）

## Task 1: 上限の値を共有の材料で固定し、サーバの `/ingest` に明示する（design D3）

- [x] 1.1 `docs/contracts/ingest-limits.json` を作る（`{"ingest_body_limit_bytes": 2097152, "batch_body_limit_bytes": 1048576}`。頭の注記の欄は置かない —— JSON なので、意味は `docs/collector-contract.md` に書く（Task 9））。
  サーバ: `crates/server/src/ingest.rs` に `pub const INGEST_BODY_LIMIT_BYTES: usize = 2_097_152;` を置き、`crates/server/src/lib.rs` の `/ingest` の経路に `.layer(axum::extract::DefaultBodyLimit::max(ingest::INGEST_BODY_LIMIT_BYTES))` を付ける（ほかの経路は触らない）。
  `crates/server/src/ch34_tests.rs`（`lib.rs` に `#[cfg(test)] mod ch34_tests;`）に試験を置く: 正しい資格情報と受け付ける契約の版の見出しで、本文がちょうど 2,097,152 バイトの要求（JSON として読めなくてよい）が 413 にならないこと、2,097,153 バイトが 413 で `core.event` の行が増えないこと、`INGEST_BODY_LIMIT_BYTES` が材料の `ingest_body_limit_bytes` と同じこと（Scenario ではない。design D3）。
  Scenario「上限ちょうどの本文は、大きさを理由に拒否されない」「上限を 1 バイト超える本文は 413 になる」の印を置く。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server ch34_ && test "$(cargo test -p ashiato-server ch34_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server st54_'` rc=0

## Task 2: PC の束を、件数とバイト数の両方で切る（design D2・D3）

- [x] 2.1 `crates/collector-windows/src/sender.rs` に `INGEST_BODY_LIMIT_BYTES = 2_097_152` と `BATCH_BODY_LIMIT_BYTES = INGEST_BODY_LIMIT_BYTES / 2` を置き、`Sender::flush` の束を「候補を今どおり並べた後、先頭から 200 件まで、かつ直列化した本文（`[`・`]`・`,` を含む UTF-8 のバイト数）が束の上限以下」で切る。
  先頭の 1 件だけで束の上限を超え `INGEST_BODY_LIMIT_BYTES` 以下なら、その 1 件だけの束にする。`probe`（版で断られた行の当たり直し）を足すときも、足した後の本文が束の上限以下になるように切る。
  送るたびに本文を組み直さず、1 件ずつ直列化した長さを足して決めてから、選んだ行だけで本文を 1 回組む（送る本文と測った本文が同じになること）。
  試験（`sender.rs` の `#[cfg(test)]`。偽の送り先で送った本文を受け取る）: 340 KB の行 7 件 + 小さな行の未送信で、送信の契機ごとにどの本文も 1,048,576 バイト以下で、受理されたぶん未送信が減ること／
  日本語の題名の行で文字数なら収まりバイト数では超える量のとき、本文の UTF-8 のバイト数が上限以下のこと／先頭が 1,500,000 バイトの行のとき、その 1 件だけを載せ、次の契機で後ろを載せること／1 KB の行 500 件で 200 件を載せること／
  生存信号の送り手（`Sender::heartbeat`）にも同じ切り方が当たること／`docs/contracts/ingest-limits.json` の 2 つの値が定数と同じこと。
  Scenario「大きな記録が並んでも、1 回に送る本文は束の上限以下である」「多バイトの文字を含む記録は、文字数でなくバイト数で測る」「束の上限を超える 1 件は、その 1 件だけで送る」「本文が小さければ、今どおり 1 回に 200 件まで送る」「生存信号も、本文が束の上限以下になるように切って送る」の印を置く（材料の値の試験は印なし）。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_batch_ && test "$(cargo test -p ashiato-collector-windows ch34_batch_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows sender::'` rc=0

## Task 3: PC の 413 を、次の契機で割って送り、1 件でも送れない行に送らない印を付ける（design D5・D6）

- [x] 3.1 `Sender::flush` で状態符号 413 を、今の「応答が読めない」の枝より先に見る: 何も取り除かず、ログ `send_too_large`（件数・バイト数・`413`）を出し、その契機を終える（2 つ目の要求を出さない）。
  断られた束（n 件・b バイト）を覚え、次の契機の束を「件数 ≤ max(1, n/2)」かつ「バイト ≤ b/2」にし、`probe` を足さない（件数の上限は次の 1 回だけ）。2 件以上の束の 413 では、以後その送り手の束のバイトの上限を `max(65_536, min(BATCH_BODY_LIMIT_BYTES, b/2))` として起動し直すまで覚える（1 件だけの束の 413 では縮めず、次の束に半分の規則も当てない）。
  1 件だけの束が 413 なら、その行を `too_large` の集合（`skipped` とは別。メモリだけ）に入れる。送る前に測って 1 件で `INGEST_BODY_LIMIT_BYTES` を超える行も、送らずに `too_large` に入れる。
  `too_large` の行は `eligible`（版で絞った候補）の段で外す —— `retry_all` は候補を `eligible` にするので、外す段がそれより後だと当たり直しに入る。`retry_all` と `clear_skipped` では `too_large` を消さない。もう未送信に無い行は `too_large` から外す。
  行を捨てない・切り詰めない・`outbox.broken.jsonl` へ移さない。`Sender` に送らない行の件数と合計のバイト数と、送らない行の識別子を返す読み口を足す（Task 4 が使う）。
  試験: 200 件・180,000 バイトの束が 413 のとき、次の契機の束が 100 件以下・90,000 バイト以下で前と同じ束でなく、何も取り除かれていないこと／413 の契機で要求が 1 つだけであること／
  1 KB の行 200 件で、どの要求にも 413 を返す送り先で 4 契機続けて、続いた 2 回の束が同じでないこと／1 KB の行 2,000 件で 413 を 10 契機続けた後、413 を返さない送り先で 1 回受け付けられた次の束が 50 件以上・65,536 バイト以下であること／
  版で断られて飛ばしている行があるときに 413 で割った次の束が半分以下の件数で、その行を載せないこと／先頭 1 件の束が 413 の後、次の契機でその行を載せず後ろを載せ、その行が未送信に残ること／
  1 件で 2,097,152 バイトを超える行が先頭にあるとき、その行を載せた要求が出ず後ろが送られ、その行が残ること／送らない行だけが残ったとき要求が出ないこと／飛ばしている行と送らない行だけが残ったとき、要求が飛ばしている行だけを載せること／
  送らない行がある状態で `clear_skipped` を呼んだ後の要求がその行を載せないこと／新しい `Sender`（起動し直しの代わり）で、1 件で 413 になった行（2,097,152 バイト以下）が再び要求に載ること／今の 426・401・読めない応答・件数の合わない応答の試験がそのまま通ること。
  Scenario「413 で断られた束は、次の契機で件数とバイト数を半分以下にして送る」「413 で断られた契機では、送り直さない」「413 を返す送り先に、同じ束を 2 回続けて送らない」「413 が続いても、束の上限は 65,536 バイトより下がらない」
  「契約の版で断られた行があっても、413 で割った束にはその当たり直しを足さない」「1 件でも断られる記録は、後ろの記録を止めない」「取り込み口の上限を超える 1 件は、送らずに残し、後ろを送る」「送らない記録だけが残っても、送り直さない」
  「断られて飛ばしている記録の当たり直しにも、送らない記録を載せない」「契約の版の待ちを抜けても、送らない印は消えない」「起動し直すと、1 件で断られた記録をもう一度送る」の印を置く。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_too_large_ && test "$(cargo test -p ashiato-collector-windows ch34_too_large_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows sender::'` rc=0

## Task 4: PC で送らない行を、ログと通知で知らせる（design D7・D8）

- [x] 4.1 送らない行があれば、送信の契機ごとにログ `send_too_large_held`（件数・合計のバイト数・理由の種別 `413` / `over_limit`）を 1 行出す（`telemetry::line` の形。本文・URL・題名・原文を載せない）。
  新しい `crates/collector-windows/src/too_large_notice.rs`（純粋な決め方と状態のファイル。ubuntu で走る）: 知らせた行の識別子を PC の置き場の `too-large-notice.json` に覚え（書き方は `outage_notice.rs` の覚えと同じ）、
  まだ知らせていない行に送らない印が付いたときだけ「通知を出す」と決め、もう未送信に無い行の識別子を忘れる。書けない・読めないときはログに種別だけ残して収集を止めない。
  `toast.rs` に札 `TOO_LARGE_TAG = "too-large"` を足し、`runtime.rs` の送信の後で決め方を呼んで、出すときだけトーストを出す（題「送れない大きな記録があります」、本文「n 件の記録が大きすぎて送れません。PC に残しています。」。件数だけ。ほかの札の通知を置き換えない）。
  `runtime.rs:1117-1134` の契約の版の通知の最も古い行の数えから、送らない印の行を外す。
  試験（`too_large_notice.rs` と `runtime.rs` の `#[cfg(test)]`。トーストは今の試験と同じく偽の口で数える）: 送らない行が 0 → 1 件で「1 件の記録が大きすぎて送れません。PC に残しています。」の通知が 1 回出ること／同じ 1 件のままの次の契機では出ないこと／
  覚えのファイルを残したまま決め方を作り直し（起動し直しの代わり）、同じ行に印が付き直しても出ないこと／途切れの通知が出ている間に出しても、札が別で 2 つ残ること（今の「更新を促す通知は途切れの通知を置き換えない」の試験と同じ形）／
  知らせた行が未送信から無くなった後の契機で、覚えのファイルにその識別子が無いこと／URL と題名を持つ行に印が付いたときのログに件数・バイト数・種別があり、URL・題名・原文が無いこと／
  30 日前に積んだ送らない行と 2 日前に積んだ版で残している行があるとき、契約の版の通知の日数が 2 日であること／今の契約の版の通知の試験がそのまま通ること。
  Scenario「送らない記録ができると、件数を示す通知が 1 回出る」「同じ記録だけに送らない印が付いている間は、通知を出し直さない」「起動し直しても、同じ記録で通知を出し直さない」「送らない記録を知らせる通知は、ほかの通知を置き換えない」
  「未送信から無くなった記録は、覚えから外れる」「送らない記録のログに、本文と URL と題名が出ない」「送らない記録は、契約の版の通知の日数に数えない」の印を置く。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_notice_ && test "$(cargo test -p ashiato-collector-windows ch34_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows contract_notice'` rc=0

## Task 5: 「消えた」記録 1 件を 256 KiB 以下にし、版をまたぐやり直しで同じ訪問を 2 件目に積まない（design D4）

- [x] 5.1 `crates/collector-windows/src/history/fetch.rs` の `vanished_chunks` の 1000 を、消えた訪問 1 つが記録の本文に占める最大のバイト数（識別子 `v1:visit:` + 64 桁・日数は `i64` の最大の桁・真偽 3 つ。`raw` と `payload` の両方に載る）と封筒の残りの欄の最大から、記録 1 件の本文が 262,144 バイト以下になる件数の定数 `VANISHED_PER_RECORD` に替える（計算の根拠をその定数の注記に書く）。
  整列してから件数で区切る形は変えない（バイトで区切らない）。
  版をまたぐやり直しの手当て（design D4）: 取得を始める時に、見回りの側（`runtime.rs` の `self.events`）で未送信の「消えた」記録（`c02-browser-history` の `kind: vanished`）に載っている消えた訪問の識別子を、ブラウザ・プロファイルごとの集合に写して `Planner` に渡す（`queue_vanished` は読みのスレッドで走り、未送信を持っていない）。
  `history/collect.rs` の `queue_vanished` は、その集合に入っている訪問を新しく積む分から除く（帳面からは今どおり外す）。写すのは取得の契機だけ。未送信にある記録は区切り直さない。
  試験: 3000 件の消えた訪問で、積んだ記録の本文がどれも 262,144 バイト以下であること／3000 件がちょうど 1 つずつの記録に載ること／`VANISHED_PER_RECORD` 件を日数と真偽が最大の大きさで作った記録が 262,144 バイト以下であること／
  同じ 3000 件の取得を成功を書く前に止めてやり直すと、同じ識別子の記録になること（未送信で畳まれて増えない）／1000 件を 1 件にまとめた記録を未送信に置き、帳面を保存する前の状態からこの版でやり直すと、その 1000 件の訪問が新しい記録に載らないこと／
  1000 件を 1 件にまとめた記録を未送信に置いたまま、この版の `Sender` で送ると、その記録が 1000 件を載せたまま要求に載ること／正典の「取得をやり直しても『消えた』記録は増えない」の今の試験がそのまま通ること。
  次の Scenario の印を置く（名前は一字一句。中のかぎ括弧も含む）: `3000 件の訪問が消えても、「消えた」記録はどれも 256 KiB 以下である` / `3000 件の消えた訪問は、どれもちょうど 1 つの「消えた」記録に載る` / `同じ取得をやり直すと、同じ区切りの「消えた」記録になる` /
  `区切りの件数が違う版で積んだ「消えた」記録があっても、同じ訪問を 2 件目に載せない` / `前の版が積んだ「消えた」記録は区切り直さない`。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_vanished_ && test "$(cargo test -p ashiato-collector-windows ch34_vanished_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows history::'` rc=0

## Task 6: PC の縦串 —— 2.5 MB の溜まりを本物の取り込み口へ送り切る

- [x] 6.1 `crates/collector-windows/examples/send_byte_limit_smoke.rs` を作る（引数は送り先の URL と合言葉）: 一時の置き場に PC の未送信を作り、本物の形の 340 KB 前後の「消えた」記録 7 件（1000 件ずつ。今の版が積んだ形）と、1 KB 前後の前景の窓の記録を合わせて 2.5 MB ぶん積む。
  `HttpTransport` と `Sender::ingest()` で、`GET /contract` の版を確かめてから、未送信が空になるまで（上限 100 回）送信を繰り返す。各要求の状態符号を数え、413 が 1 度でもあるか、空にならなければ rc=1。最後に積んだ件数を標準出力に 1 行で出す。
  `tools/smoke.d/202612051300_ch34-send-byte-limit.sh` を作る: `echo "== Scenario: 2.5 MB ぶん溜まった未送信が、本物の取り込み口に全部受け付けられる"` の後で、その道具を `"http://$BIND"` と `$API_TOKEN` で走らせ、
  `core.event` にその道具が使った端末識別子の行が積んだ件数だけあることを `psql` で確かめる（違えば `exit 1`）。
  `tools/smoke.d/README.md` の名前の形の行に、change の節は `YYYYMMDDHHMM_ch<NN>-<slug>.sh` と書く 1 行を足す（読み込みは名前の順の `*.sh` なので動きは変わらない）。
  検証: `scripts/quiet-run smoke -- tools/smoke.sh` rc=0
  検証: `bash -c 'grep -Fq "== Scenario: 2.5 MB ぶん溜まった未送信が、本物の取り込み口に全部受け付けられる" tools/smoke.d/202612051300_ch34-send-byte-limit.sh && cargo build -q -p ashiato-collector-windows --example send_byte_limit_smoke'` rc=0

## Task 7: 携帯の束をバイト数でも切り、413 を割って次の契機で送る（design D2・D3・D5・D9）

- [x] 7.1 `collector-android/.../LocationFix.kt` の `MAX_BATCH` の隣に `INGEST_BODY_LIMIT_BYTES = 2_097_152` と `BATCH_BODY_LIMIT_BYTES = INGEST_BODY_LIMIT_BYTES / 2` を置く。
  `Sender.kt` の `nextBatch` で読んだ候補（今どおり先頭から最大 200 件）を、送る本文の UTF-8 のバイト数（`encodeToByteArray().size`。配列の括弧と区切りを含む）が束の上限以下になる件数で切る。先頭の 1 件だけで束の上限を超え取り込み口の上限以下なら、その 1 件だけにする。
  `verdictOf` で 413 を「一時的な失敗」の枝から外し、PC の Task 3 と同じに扱う: 何も取り除かず、次の契機の束を「件数 ≤ max(1, n/2)」かつ「バイト ≤ b/2」にして `probe` を足さない、2 件以上の束の 413 で以後の束のバイトの上限を `max(65_536, min(B, b/2))` として覚える（1 件だけの束の 413 では縮めず、次の束に半分の規則も当てない）、
  1 件の束の 413 と 1 件で取り込み口の上限を超える行に送らない印（`tooLarge`。`skipped` とは別。メモリだけ）。
  `tooLarge` は `headStored` で `skipped` と同じに除き、全部が断られたときの読み直し（`Sender.kt:238`。今は何も除かずに読む）でも除き、`clearSkipped` で消さない。`Retention` の上限の見回りが捨てた行の識別子（`Outbox.dropUntilBytes` の `commit` が受け取る一覧）を記録の送り手に渡し、`tooLarge` から外す（`Outbox` に識別子で引く関数は無いので、未送信を読み直さない）。台帳（Task 8）にも同じ識別子を渡す。
  ログは `send_too_large`（件数・バイト数・`413`・論理ソース。`logEachSource` の形）。記録・生存信号・破棄の報告・原本の欠けの報告の送り手に同じに当たる（同じ `Sender`）。`Drainer` の「続けて送る」の判定（`hasMoreThan(MAX_BATCH)`）は件数のまま変えない。
  試験（`app/src/test/.../Ch34SenderTest.kt`。JUnit4 + 偽の送り先）: 400 KB の行 5 件 + 小さな行で、どの本文も 1,048,576 バイト以下で受理されたぶん取り除かれること／日本語の文字の行で UTF-8 のバイト数が上限以下のこと／先頭 1,500,000 バイトの行を 1 件だけで送ること／
  1 KB の行 500 件で最初の要求が 200 件であること／生存信号・破棄の報告・原本の欠けの報告の送り手でも本文が上限以下のこと／200 件・180,000 バイトの束の 413 の後の束が 100 件以下・90,000 バイト以下で前と同じでなく、何も取り除かれていないこと／
  1 KB の行 200 件で、どの要求にも 413 を返す送り先で 4 契機続けて、続いた 2 回の束が同じでないこと／1 KB の行 2,000 件で 413 を 10 契機続けた後、413 を返さない送り先で 1 回受け付けられた次の束が 50 件以上・65,536 バイト以下であること／
  先頭 1 件の束の 413 の後、次の契機でその行を載せず後ろを載せること／1 件で 2,097,152 バイトを超える行で要求が出ず後ろが送られること／送らない行だけが残ったとき要求が出ないこと／
  飛ばしている行と送らない行だけが残ったとき、要求が飛ばしている行だけを載せること／新しい `Sender`（起動し直しの代わり）で 1 件で 413 になった行が再び要求に載ること／定数が `docs/contracts/ingest-limits.json` の値と同じこと（印なし）／今の `Sender` と `Drainer` の試験がそのまま通ること。
  Scenario「携帯で大きな記録が並んでも、1 回に送る本文は束の上限以下である」「携帯で多バイトの文字を含む記録は、UTF-8 のバイト数で測る」「携帯で束の上限を超える 1 件は、その 1 件だけで送る」「携帯で本文が小さければ、今どおり 1 回に 200 件まで送る」
  「携帯の生存信号・破棄の報告・原本の欠けの報告も、束の上限以下に切って送る」「携帯で 413 で断られた束は、次の契機で件数とバイト数を半分以下にして送る」「携帯で 413 を返す送り先に、同じ束を 2 回続けて送らない」「携帯で 413 が続いても、束の上限は 65,536 バイトより下がらない」
  「携帯で 1 件でも断られる記録は、後ろの記録を止めない」「携帯で取り込み口の上限を超える 1 件は、送らずに後ろを送る」「携帯で送らない記録だけが残っても、送り直さない」「携帯で断られて飛ばしている記録の読み直しにも、送らない記録を載せない」
  「携帯で起動し直すと、1 件で断られた記録をもう一度送る」の印を置く。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch34SenderTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch34SenderTest*.xml | grep -c "<testcase ")" -ge 14'` rc=0
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest'` rc=0
  絞った検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Sender*" --tests "*Drainer*" --tests "*Ch34*"'` rc=0

## Task 8: 携帯の送れない記録を台帳に載せ、積んでからの日数では捨てず、件数を常駐の通知とログに出す（Q1。design D9・D10・D13（仮））

- [x] 8.1 **8.2 に着手する前に、CH33 のコードが main に無いことを確かめる**（design D12）。CH33（`ch33-outbox-keep-until-storage-low`）の携帯のコードが先に入っていると（携帯の収集アプリのソースに CH33 の知らせの文言「サーバが受け取らない記録」がある）、
  90 日の側と 83 日の知らせはもう無く、8.2 の Scenario のうち 90 日・83 日・理由「2 GB を超えた」に依るものの試験が成り立たない。そのときは手を止めて ledger に書き、A で返す（この change の device-collection の 2 つの ADDED Requirement を CH33 の正典に合わせて上流で書き直し、CH33 の毎日の知らせの N に台帳の件数を足す項目をそこで置く）。CH33 のコードが無ければ、8.2 のとおり進める。
  検証: `bash -c '! grep -rqF "サーバが受け取らない記録" collector-android/app/src/main'` rc=0
- [x] 8.2 送らない印の付いた記録を未送信から取り除かない（`rejectedForGood` に回さない）。
  **送れない記録の台帳**: 新しい `TooLargeLedger`（`collector-android/.../TooLargeLedger.kt`。端末のファイル `too-large-held.json` を `retention-alerted` と同じ置き場に置く）に、送らない印を付けた記録の識別子・理由の種別（`413` / `over_limit`）・バイト数を書き、起動し直しても読む。
  記録が受け付けられて未送信から取り除かれたとき（`Sender` の受理）と、2 GB の側で捨てたとき（Task 7.1 で渡す識別子）だけ台帳から外す。起動し直して (ii) を再び送るときは外さない。書けない・読めないときはログに種別だけ残し、メモリの写しで続ける。
  `Outbox.dropHead` と `SegmentStore.dropHead` に飛ばす識別子の集合（`skip`）を足す: 集合に入る行は捨てず、止まる理由にもせずに先へ進み、集合に無い行で条件が偽になったら今どおり止まる。`Retention.enforce` の 90 日の側は、この `skip` 引数に台帳の識別子を渡す。2 GB の側（`dropUntilBytes`）は台帳を見ない。
  `RetentionNotifier.update` の「最も古い未送信」を、台帳に無い記録のうちで数える（`Outbox.headStored(1, skip = 台帳)`）—— 常駐の「未送信 N 日」も 83 日の音の鳴る知らせも同じ数え。
  常駐の通知の文言（`ongoingBaseText` の組み立て）に「送れない大きな記録 n 件」（n は台帳の件数。0 件なら足さない。音の鳴る通知は増やさない —— D13（仮））を足す。
  印を付けたとき、ログ `send_too_large_held`（件数・合計のバイト数・理由の種別・論理ソース）を出し、記録の原文と本文の値を載せない。
  試験（`app/src/test/.../Ch34RetentionTest.kt`。今の `Retention` の試験と同じ偽の時計。起動し直しは Robolectric で `LocationService` を作り直すか、台帳と `Retention` を同じファイルから作り直す）:
  送らない印の記録が積んでから 120 日経っても見回りの後に未送信に残り、理由「90 日を超えた」の破棄の報告に数えられないこと／
  1 件の束で 413 になった記録（2,097,152 バイト以下）が 120 日の状態で起動し直し、起動の時点の見回り（`maintainForTest`）の後に未送信に残ること／
  先頭に送らない記録 1 件・後ろに 91 日の記録 1 件で、後ろの 1 件だけが理由「90 日を超えた」で捨てられること／
  合計が 2 GB の上限（試験では小さくした上限）を超え、最も古いのが送らない記録のとき、それが理由「2 GB を超えた」で捨てられて台帳から外れること／
  起動し直した後に 1 件の束で再び送って 413 になった 120 日の記録が、台帳に残り、常駐の件数が出たまま、続く見回りの後も未送信に残ること／起動し直した後に受け付けられた送らない記録が台帳から外れること／送らない記録が 2 件のとき常駐の通知の文言に「送れない大きな記録 2 件」が出ること／
  台帳に 1 件のまま起動し直し、送信の前に常駐の通知の文言に「送れない大きな記録 1 件」が出ること／送らない記録 1 件が 2 GB の側で捨てられた後の契機で、常駐の通知の文言に件数が出ないこと／
  84 日の送らない記録と 2 日の記録だけのとき、音の鳴る知らせが出ないこと／同じ状態で常駐の日数が 2 日であること／100 日の送らない記録が残ったまま、ほかの記録が 83 日に達すると音の鳴る知らせが 1 回出ること／
  写真の目録の記録に印が付いたときのログに件数・バイト数・種別・論理ソースがあり、原文と本文の値が無いこと／`SegmentStore.dropHead` に飛ばす集合を渡したとき、集合の行を残して後ろの条件に合う行を捨て、集合に無い偽の行で止まること（印なし）／
  今の `Retention`・`RetentionNotifier`・`SegmentStore` の試験がそのまま通ること。CH33 への申し送りは上流で `docs/handoff/CH33.md` に書いてある（design D12・D13（仮））。
  Scenario「携帯で送れない記録は、積んでから 90 日を超えても未送信に残る」「携帯で起動し直しても、送れない記録は積んでからの日数で捨てられない」「携帯で送れない記録が前にあっても、後ろの 90 日を超えた記録は捨てられる」
  「携帯で送れない記録も、端末の空きを守る規則では古い順に捨てられる」「携帯で起動し直して再び送った送れない記録が、また 413 になっても台帳に残る」「携帯で起動し直した後に受け付けられた送れない記録は、台帳から外れる」「携帯で送らない記録があると、常駐の通知に件数が出る」
  「携帯で起動し直しても、常駐の通知に送れない記録の件数が出る」「携帯で送らない記録が端末の空きを守る規則で捨てられると、常駐の通知から件数が消える」「携帯で送れない記録だけが古くても、上限が近い知らせは鳴らない」「携帯で送れない記録だけが古くても、常駐の通知の未送信の日数に数えない」
  「携帯で送れない記録が残っていても、ほかの記録が 83 日に達すると知らせが鳴る」「携帯で送らない記録のログに、記録の中身が出ない」の印を置く。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch34RetentionTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch34RetentionTest*.xml | grep -c "<testcase ")" -ge 14'` rc=0
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Retention*" --tests "*SegmentStore*" --tests "*Outbox*"'` rc=0

## Task 9: 送信の契約の文書と、完了の判定

- [x] 9.1 `docs/collector-contract.md` の送る形（「送る間隔」の節の近く）に、束の切り方（200 件まで、かつ本文が 1,048,576 バイト以下。測るのは UTF-8 のバイト数）・取り込み口の上限 2,097,152 バイトと共有の材料 `docs/contracts/ingest-limits.json`・
  413 の扱い（何も取り除かず次の契機で半分。1 件で断られる行と上限を超える行は送らない印で後ろを流す。PC は残し続け、携帯は送れない記録の台帳に載せて積んでからの日数では捨てず、端末の空きを守る規則だけを掛ける）を書く。`docs/changes/CH34.md` の「完了の判定」が tasks の番号と合っていることを確かめる。
  検証: `bash -c 'grep -Fq "ingest-limits.json" docs/collector-contract.md && grep -Fq "1,048,576" docs/collector-contract.md && grep -Fq "413" docs/collector-contract.md'` rc=0
  検証: `python3 scripts/check_scenarios.py . ch34-collector-send-byte-limit` rc=0

## 人間の確認待ち（確認バッチ。PR が main に入った後）

Scenario ではない —— 完了の判定の実地の確かめ（design D11）。本番の PC に溜まった実物の未送信は、機械の側に写せない。

- [ ] 10.1 **本番の PC に正式版を入れて、溜まった記録が流れる**（D11）: CH34 の入った main で組んだ PC の収集アプリの**正式版**（本番のサーバと同じ系統）を本番の PC に入れ、
  `%LOCALAPPDATA%\ashiato\collector\outbox.jsonl` の行数が送信の契機ごとに減っていき、`collector.log` に 413（`send_too_large`）と `send_reply_unreadable` の 413 が出なくなること。7,013 行はおよそ 3 時間で流れる見込み。
  流れ切ったら、ブラウザ履歴と前景の窓の記録が 12-01 以降の日付でサーバに入っていること（稼働状況の画面か読み出し）。WSL から PC のログと置き場を読んで確かめてよい（読み取りだけ）。
  > 物理: realdata

## Task 11: 1 件だけの束の 413 を続けて 3 回で印にし、印の記録を 24 時間ごとに送り直す（深掘り第 3 回 Q3・Q4。design D14・D15・D16（仮）・D17（仮）・D18（仮））

本人の答え（Q3）で、前の仮の D15（65,536 バイトを超える 1 件だけ・1 回の 413 で印）を替える。Task 3・7 で書いた 1 件の束の 413 の扱いと、その試験・送信契約・録画を、改訂後の spec に合わせて直す。
Q4 は今の作り（半分を超える先頭はその 1 件だけで送る）のままで、コードは変えない。整合の確認 `docs/audit/2026-12-07-ch34-fr8-q3-consistency.md` の C2・C5・K1・K2 をここで受ける。
CH34 が書いた試験（`ch34_` / `Ch34*`）は、1 回の 413 で印を期待するところを、続けて 3 回の 413 にしてから確かめる形に直してよい（Scenario の名前と期待する結果は spec のとおり）。CH34 より前からある試験は今どおり書き換えずに通す。

- [x] 11.1 PC（`crates/collector-windows/src/sender.rs`）: 1 件だけの束の 413 で、`body.len() > BATCH_BODY_FLOOR_BYTES` の条件を外し、記録ごとの 413 の数を持つ（メモリだけ）。
  印が付くか受理されるまでは、束の上限を下げず、次の契機の束も同じ 1 件だけにする（元の上限の束に戻さない）。その間の 413 を通算で数え、3 回で `too_large` に `Refused413` で入れ、次の契機で後ろを流す（D15）。
  その間に 413 以外の応答（500 など）が返っても、応答が来なかった回（網の失敗・時間切れ）でも、数を 0 に戻さず、次の契機も同じ 1 件だけを送る。1 件ごとの結果で断られたら今どおり飛ばし、数を消す。数はメモリだけ（D16（仮））。2 件以上の束の 413 は今どおり（D5）。
  `Refused413` の印を付けた時刻を持ち、24 時間経った記録は次の契機でその 1 件だけの束で送る（その契機の要求はそれだけ）。受理で取り除き、413 かそのほかの応答なら印を残して 24 時間を数え直し、応答が来なければ次の契機でもう一度その 1 件だけを送る。`OverLimit` の印は送り直さない（D17（仮））。
  時刻は `Sender` に注入できる時計から読む（試験で 24 時間を進める。今の作り方の既定は今の時刻）。送り直しで印が付き直しても通知は出し直さない（知らせた識別子の覚えは今のまま。D7）。知らせの語は変えない（D18（仮））。
  `docs/collector-contract.md` の 413 の扱い（今の :264・:267-268 の付近）を書き直す: 「2 件以上の束は、断られた束と同じ束を続けて送らない」（今の「同じ束を 2 回続けて送らない」の字面は残さない）、1 件だけの束は同じ 1 件が続けて 3 回 413 で大きさに依らず印、413 以外の応答でも届かない回でも数を 0 に戻さない（D16）、
  413 の側の印は 24 時間ごとに 1 件だけで送り直す、上限を超える側は送り直さない。「本文が 65,536 バイト以下の 1 件の `413` には印を付けない」の文を消す（整合の確認 C2）。
  試験（`sender.rs` の `#[cfg(test)]`。名前の接頭辞 `ch34_single413_`）: 100,000 バイトの先頭の記録の 1 件の束が 1 回目の 413、次の契機が 2 回目の 413 の後、2 回目と 3 回目の契機の要求がどちらもその 1 件だけで、2 回目の 413 の後も印が無く未送信に残ること（65,536 バイトを超える 1 件も 1 回・2 回では印を受けない。整合の確認 K1 の (b)・review/spec.md R26・R27）／
  1 KB の先頭の記録の 1 件の束が続けて 3 回 413 の後、印が付き、次の要求がその記録を載せずに後ろを載せ、その記録が未送信に残ること／413・413・500 の後の契機の要求がその 1 件だけで、続く 413 で印が付くこと／413・413・届かない の後の契機の要求がその 1 件だけで、続く 413 で印が付くこと／
  1 KB の記録 3 件をどの要求にも 413 を返す送り先へ 3 件とも印が付くまで送り、3 件とも未送信に残り、2 件以上の束で続いた 2 回の束が同じものが無いこと／
  印を付けてから時計を 24 時間進め、受け付ける送り先で次の要求がその 1 件だけで、受理されて未送信から無くなること／24 時間後の送り直しが 413 の後、24 時間に満たない契機の要求がその記録を載せないこと／`OverLimit` の記録が 24 時間後も要求に載らないこと／
  24 時間後の送り直しが届かない後、次の契機の要求がその 1 件だけであること／24 時間後の送り直しに 500 が返った後、24 時間に満たない契機の要求がその記録を載せず、記録が未送信に残ること／
  1 件の束の 413 を 2 回受けた後に新しい `Sender`（起動し直しの代わり）で同じ 1 件の束が 413 になっても、印が付かないこと。
  Task 3 の試験のうち「1 件でも断られる記録は、後ろの記録を止めない」「起動し直すと、1 件で断られた記録をもう一度送る」と、送らない印を作って使う試験（送らない行だけ・飛ばしている行・`clear_skipped`・通知の試験）を、続けて 3 回の 413 で印を作る形に直す。
  Scenario「小さな記録 1 件だけの束が 413 になっても、送らない印を付けない」の試験（`ch34_too_large_small_single_refusal_is_not_marked`）は、その Scenario が spec から無くなったので消す（反対の振る舞いは上の試験が確かめる）。
  Scenario「1 件だけの束の 413 が 2 回までなら、送らない印を付けずに同じ 1 件を送り直す」「同じ 1 件だけの束が続けて 3 回 413 なら、大きさに依らず送らない印を付ける」「1 件だけの束の 413 の間に別の応答が返っても、413 の数を保つ」
  「1 件だけの束の要求が届かなかった回は、413 の数を変えない」「どの要求にも 413 を返す送り先でも、記録は捨てずに残る」「413 で送らない印を付けた記録は、24 時間後にその 1 件だけで送り直す」
  「24 時間後の送り直しも 413 なら、印を残してまた 24 時間待つ」「取り込み口の上限を超える記録は、24 時間経っても送り直さない」「24 時間後の送り直しが届かなければ、次の契機でもう一度その 1 件だけを送る」
  「24 時間後の送り直しに 413 と受理以外の応答が返っても、印を残す」「起動し直すと、1 件だけの束の 413 の数は 0 から数える」の印を置く。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_single413_ && test "$(cargo test -p ashiato-collector-windows ch34_single413_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_too_large_ && test "$(cargo test -p ashiato-collector-windows ch34_too_large_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` rc=0
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows'` rc=0
  検証: `bash -c '! grep -nF "65,536 バイト以下の 1 件" docs/collector-contract.md && ! grep -nF "65,536 バイトを超えるもの" docs/collector-contract.md && ! grep -nF "同じ束を 2 回続けて送らない" docs/collector-contract.md && grep -Fq "続けて 3 回" docs/collector-contract.md && grep -Fq "24 時間ごとに 1 件だけで送り直す" docs/collector-contract.md'` rc=0
  絞った検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows ch34_'` rc=0

- [x] 11.2 携帯（`collector-android/.../Sender.kt` の `tooLargeVerdict` と `nextBatch`）: 11.1 と同じ規則を入れる —— `bodyBytes > MIN_BATCH_BYTES` の条件を外し、記録ごとの 413 の数（メモリだけ）、3 回に届くまでは印を付けず次の契機も同じ 1 件だけ、続けて 3 回で `HELD_413` の印と台帳（`TooLargeLedger`）への記入、
  印が付くか受理されるまで同じ 1 件だけを送り、その間の 413 を通算で数える（500 などの応答・`Outcome` の網の失敗で 0 に戻さない。1 件ごとの結果で断られたら今どおり飛ばして数を消す）、`HELD_413` の印は 24 時間経ったら次の回にその 1 件だけで送り直し（受理で未送信と台帳から外す。413 かそのほかの応答なら印と台帳を残して 24 時間を数え直す）、`over_limit` は送り直さない。
  時刻は `Sender` に注入できる時計（`() -> Long` の形。既定は今の時刻）から読む。印を付けた時刻はメモリだけに持つ（起動し直したら今どおり再び送る。台帳は外さない）。常駐の通知の語は変えない（D18（仮））。記録・生存信号・破棄の報告・原本の欠けの報告の送り手に同じに当たる。
  試験（`app/src/test/.../Ch34Single413Test.kt`。JUnit4 + 偽の送り先と偽の時計）: 11.1 の試験と同じ 11 の場面（印と一緒に台帳に載る・載らない、24 時間後の受理で台帳から外れる、を確かめる。起動し直しは新しい `Sender` を同じ台帳から作る）。
  `Ch34SenderTest`・`Ch34RetentionTest` のうち 1 回の 413 で印を作っている試験を、続けて 3 回の 413 で作る形に直す。Scenario「携帯で小さな記録 1 件だけの束が 413 になっても、送らない印を付けない」の試験（`Ch34SenderTest.kt` の同名の印）は、その Scenario が spec から無くなったので消す。
  録画 `tools/recording/ch34/Ch34RecordingTest.kt` の 413 で印を付ける所（`held.flush()` を 1 回呼んで印を確かめる所）を、続けて 3 回の 413 の後に印と台帳を確かめる形に直し、注記（「束の下限（65,536 バイト）を超え … 1 件の束の 413 で印が付く」）と
  `tools/recording/scenarios.d/202612071200_ch34.json` の note の「1 件だけの束でも 413 で断られて送らない印が付き」を「同じ 1 件だけの束が続けて 3 回 413 で断られて送らない印が付き」に揃える（整合の確認 K2）。
  Scenario「携帯で 1 件だけの束の 413 が 2 回までなら、送らない印を付けずに同じ 1 件を送り直す」「携帯で同じ 1 件だけの束が続けて 3 回 413 なら、大きさに依らず送らない印を付ける」「携帯で 1 件だけの束の 413 の間に別の応答が返っても、413 の数を保つ」
  「携帯で 1 件だけの束の要求が届かなかった回は、413 の数を変えない」「携帯でどの要求にも 413 を返す送り先でも、記録は捨てずに残る」「携帯で 413 で送らない印を付けた記録は、24 時間後にその 1 件だけで送り直す」
  「携帯で 24 時間後の送り直しも 413 なら、印を残してまた 24 時間待つ」「携帯で取り込み口の上限を超える記録は、24 時間経っても送り直さない」「携帯で 24 時間後の送り直しが届かなければ、次の契機でもう一度その 1 件だけを送る」
  「携帯で 24 時間後の送り直しに 413 と受理以外の応答が返っても、印を残す」「携帯で起動し直すと、1 件だけの束の 413 の数は 0 から数える」の印を置く。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch34Single413Test*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch34Single413Test*.xml | grep -c "<testcase ")" -ge 11'` rc=0
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest'` rc=0
  検証: `bash -c 'scripts/quiet-run lint -- ./collector-android/gradlew -p collector-android detekt'` rc=0
  検証: `bash -c '! grep -nF "1 件だけの束でも 413 で断られて送らない印が付き" tools/recording/scenarios.d/202612071200_ch34.json && ! grep -nF "1 件の束の 413 で送らない印が付かない" tools/recording/ch34/Ch34RecordingTest.kt'` rc=0
  検証: `bash -c 'scripts/quiet-run rec -- scripts/record-run run HEAD --story CH34'` rc=0（録画を本当に撮り直す。携帯はエミュレータ、PC は Windows Sandbox。commit してから走らせる。review/spec.md R31）
  検証: `python3 scripts/check_scenarios.py . ch34-collector-send-byte-limit` rc=0
  絞った検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch34*" --tests "*Sender*"'` rc=0
