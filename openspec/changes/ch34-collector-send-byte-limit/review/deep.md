# deep-review（CH34 — PC の収集アプリの送信を、サーバの本文の上限に収まる束で送る）

検査の対象は `deep.md` と `premises.md`（`deep-questions.json` は無い）。schema の手順 1〜5 は deep.md を見ずにやり直し、そのあとで突き合わせた。
6〜8 も足した。下の R は deep.md の結論との差分だけ。

## R1. 携帯（C8）では、送れない 1 行を未送信に残しても 90 日の保持の上限で捨てられる。依頼の「捨てずに」と C-01 の保持の上限がぶつかっていて、失う側（discarded）がある
- 成果物: openspec/changes/ch34-collector-send-byte-limit/deep.md
- 根拠: docs/requirements.md:1395-1397（NFR-7「C-01 の端末内バッファは 90 日分かつ 2 GB」。★ 2026-09-14「**上限は C-01 だけ**で、C-02 の未送信には置かない」）/ collector-android/app/src/main/kotlin/dev/ashiato/collector/Retention.kt:16-18（`maxAgeMs = 90 日`・`maxBytes = 2 GiB`）・:42（「**送れない理由を見ない**（本人の決定 Q1）—— 到達できない・断られ続ける…どれでも同じ」）・:63-66（`dropHead` で積んでから 90 日を過ぎた行を捨てる）/ docs/requirements.md:203-205（FR-10: C-01 は恒久的に断られた記録を「捨て、捨てた事実を残す」。ST03 Q4/Q5）/ collector-android/.../LocationService.kt:1106-1112（`dropPermanentlyRejected = true`）/ deep.md:27（手順 2 は「正典の『保持に上限は置かない』（NFR-7 ★）」を change 全体に当てているが、★の本文は C-02 だけ）/ deep.md:74-75（C5「何も失われない」の根拠は PC の未送信に上限が無いことだけ）/ deep.md:79（C8 が C5 をそのまま携帯に当てている）
- kind: conflict
- loss: discarded
- 提案: C8 の「1 件でも送れない行」は携帯では「未送信に残す → 積んでから 90 日で Retention が捨て、破棄の報告に載る」になる。依頼の (c)「捨てずに」と、ST04 Q1（送れない理由を問わず 90 日で捨てる）・NFR-7 のどちらを取るかは、失わない側（携帯でその行を保持の上限から外す）が NFR-7・FR-8 の本文を変えるので A。ただし先に R2 の前提（携帯の行が 1 件でサーバの上限を超えることがあるか）を確かさ 4 以上で確かめ、「起きない」と言えれば問いは要らない。そのときは C8 に「携帯ではこの道は起きない（根拠）。起きたら ST04 Q1 のとおり 90 日で捨てる」と書き、rests_on に ST04 Q1 と FR-10（ST03 Q4/Q5）を入れる。
- 処置: escalated Q1（携帯で 1 件でも送れない記録の扱い。kind: conflict・loss: discarded。deep-questions.json）。defaults.md の手順 1〜3 と C8 を直した

## R2. 「携帯の行が 1 件でサーバの上限に届かない」の根拠が誤っていて、premises.md にも載っていない。確かさ 1 の前提に、失う側のある決定（C8）が載っている
- 成果物: openspec/changes/ch34-collector-send-byte-limit/premises.md
- 根拠: deep.md:53（「目録の EXIF は値ごとに 256 バイトまで」）に対して、collector-android/.../MediaRecord.kt:31（`OMIT_BINARY_OVER = 256` は「型が UNDEFINED / BYTE のタグ」だけ）・:204-206（「**文字のタグは長さで落とさない**（review R4）」）・:207-214（長さで落とすのは `MakerNote` など 6 つだけ）・:249-280（原文には端末が返した全部の列と全部の文字のタグが入る）/ premises.md:13（1 件で 2 MiB を超える行。確かさ 1）・premises.md:16-17（「確かさ 1 の前提には、失われるものを持つ決定を載せていない —— 起きても…捨てずに残す」は携帯では成り立たない。R1）/ premises.md に Retention.kt（90 日・2 GB）の行が無い
- kind: premise
- loss: discarded
- 提案: premises.md に 2 行足す。(1) 携帯の保持の上限（Retention.kt:16-18。確かさ 4 以上）と、上限を越えた行の行き先（捨てて破棄の報告）。(2) 携帯の記録の種類ごと（位置・アプリの使用・まとめ・写真の目録・健康・破棄の報告）の 1 行の最大の大きさ。文字のタグに上限が無いので、写真の目録は形式ごとの EXIF の入れ物の上限で抑えられるか、実物か試験で測る。(2) が確かさ 4 未満のままなら、R1 は A として問う。
- 処置: fixed premises.md（携帯の保持の上限の行（確かさ 2）と、携帯の行が 1 件で上限を超えるかの行（確かさ 1）を足し、EXIF の誤りを defaults.md 手順 5 で直した）。確かさ 1 のまま、失う側は Q1 で本人に問う

## R3. C4 の「同じ契機の中で割って送り直す」は見回りを止め、2 分を超えると眠っていたことにされて前景の観測を失う。失わない側が安く取れる
- 成果物: openspec/changes/ch34-collector-send-byte-limit/deep.md
- 根拠: crates/collector-windows/src/sender.rs:350-351（「**見回りの輪の中で呼ぶ**ので、無期限に待たない —— 待っている間は前景を 1 度も観測できず、2 分を超えると眠っていたことにされる」）・:352（`REQUEST_TIMEOUT_SEC = 30`）/ crates/collector-windows/src/runtime.rs:56（`SUSPEND_GAP_SEC = 120`）・:491-497（見回りの間が 120 秒を超えると `report_suspend`）・:985-996（送信は見回りの中で同期して呼ばれる）/ crates/collector-windows/src/engine.rs:457-481（眠りの出入りの記録を作り、:471 で観測中の前景の `pending` を捨てる）/ deep.md:72-73（C4「束を半分に割って、同じ契機の中で先頭の半分から送り直す」）。200 件 → 1 件まで割ると最大 8 回の要求で、1 回 30 秒まで待つので最悪 240 秒
- kind: technical
- loss: uncaptured
- 提案: C4 を失わない側の P に直す。1 つの契機で送る要求の合計時間に `SUSPEND_GAP_SEC` より十分短い上限を置くか、割った後の束は次の契機で送る。keeps に「見回りを `SUSPEND_GAP_SEC` 以上止めない」を書き、rests_on に sender.rs:350 の規律を挙げる。携帯の Drainer は位置の取得と別の流れで動くので対象外でよいが、そう確かめたことを書く。
- 処置: fixed defaults.md C4（P を失わない側へ。割った束は次の契機で送る。見回りを SUSPEND_GAP_SEC 以上止めない。反転条件に合計時間の上限）

## R4. premises.md の「直した版を入れても未送信は残る（版に依らず同じ置き場）」は系統で置き場が変わることを落としている。C9 の完了の判定がこれに依っている
- 成果物: openspec/changes/ch34-collector-send-byte-limit/premises.md
- 根拠: crates/collector-windows/src/config.rs:158-164（開発版は `<置き場>/dev` を使う）・:700-717（試験 `st54_dev_state_dir_differs_from_official_state_dir`：正式版と開発版の outbox は別のファイル）/ crates/collector-windows/src/runtime.rs:1031-1050（サーバの系統と違うと、その契機は記録を送らずに戻る）/ 調査 §2.2・§7（本番の未送信は `AppData\Local\ashiato\collector\outbox.jsonl`。`dev` の下ではない）/ premises.md:14（確かさ 2・「置き場は版に依らず同じ」）/ deep.md:81-82（C9）
- kind: premise
- 提案: premises.md:14 に「正式版の系統で、本番のサーバと同じ系統の版を入れたときだけ、同じ `outbox.jsonl` を読んで送る」を足し、確かめ方に config.rs:158-164 と runtime.rs:1031 を書く。C9 と spec の完了の判定に、配る系統（正式版）を書く。記録は失われない（開発版を入れても正式版の置き場は残る）ので A ではない。
- 処置: fixed premises.md（正式版の系統と本番のサーバと同じ系統の版だけが同じ outbox を読む）・defaults.md C9（完了の判定に正式版を書く）

## R5. C6 の「件数が増えたときだけ 1 回通知」は、印をファイルに書かない（C5）ので、PC の収集アプリが起動し直すたびに通知が出直す
- 成果物: openspec/changes/ch34-collector-send-byte-limit/deep.md
- 根拠: deep.md:74-77（C5「印は…ファイルに書かない」、C6「通知に件数が増えたときだけ 1 回」）/ crates/collector-windows/src/sender.rs:136-141（`skipped` はメモリだけ）/ crates/collector-windows/src/autostart.rs:19-20（スタートアップの `.cmd` で、ログオンのたびに起動する。調査 §1.2）/ crates/collector-windows/src/runtime.rs:1117-1134（ST50 の「未送信 n 日分を PC に残しています」は未送信の最も古い行で数えるので、送らない行が残る間は日数が増え続ける）
- kind: daily
- 提案: 送らない行が 1 行でもある間、ログオンのたびに通知が 1 回出る。これを既定にするか、知らせた件数を状態のファイルに持つか（`outage-notice.json` と同じ形）を C6 に書く。どちらを選んでも失うものは無いので P のままでよい。ST50 の日数の通知が送らない行を数えに入れるかも、同じ C6 に書く。
- 処置: fixed defaults.md C6（知らせた件数を状態のファイルに持ち、増えたときだけ 1 回。ST50 の日数は送らない行を数えない）。P

## R6. 手順 4 の「1 MiB の束なら 15 回前後」は誤り。件数の上限と 5 分ごとの送信で、少なくとも 36 回（約 3 時間）かかる
- 成果物: openspec/changes/ch34-collector-send-byte-limit/deep.md
- 根拠: deep.md:43 / crates/collector-windows/src/sender.rs:17（`MAX_BATCH = 200`）/ crates/collector-windows/src/runtime.rs:53（`SEND_INTERVAL_SEC = 300`）・:985-996（1 回の契機で `flush` は 1 回）。7,013 行 ÷ 200 件 = 36 回。束をバイトで切っても回数は減らない
- kind: technical
- 提案: 見積もりを「件数で 36 回以上・約 3 時間」に直し、C2 の反転条件（1 日で流れない）の根拠をこの数で書く。失うものは無い。
- 処置: fixed defaults.md 手順 4（少なくとも 36 回・約 3 時間）

## R7. C3 の版をまたぐやり直しの隙は、正典の Scenario「取得をやり直しても『消えた』記録は増えない」を破る。注記で済ませず、spec の差分か手当てが要る
- 成果物: openspec/changes/ch34-collector-send-byte-limit/deep.md
- 根拠: openspec/specs/desktop-collection/spec.md:992-996（THEN「その消えた訪問についての『消えた』記録は 1 件のままである」。版の条件は無い）/ crates/collector-windows/src/history/contract.rs:216-228（識別子は束の中の識別子を整列したものの digest）/ crates/collector-windows/src/history/collect.rs:799-814（積んでから帳面を保存する。間で止まるとやり直す）/ deep.md:68-71（C3 の注記）
- kind: conflict
- 提案: 版をまたいで束の件数が変わると、同じ消えた訪問に識別子の違う 2 行目ができる（重なるだけで、捨てるものは無い）。spec の段で、(a) この Scenario を MODIFIED にして「区切りの件数を変えた版をまたいだ場合を除く」と書くか、(b) やり直しのとき、未送信にすでにある `vanished` の行に入っている訪問を積まない手当てを入れるか、を決める。失う側が無いので P でよい。あわせて、C3 が依頼の「件数でなくバイトでも区切る」を「件数で区切り、その件数を 1 件の最大の大きさから決める」と読み替えたことを「当初案を覆したもの」に書く（deep.md:86 は「なし」）。
- 処置: fixed defaults.md C3（P: やり直しのとき未送信にある vanished の行の訪問を積まない。反転条件で Scenario の MODIFIED）・「当初案を覆したもの」に件数での読み替えを書いた

## R8. C2 の「サーバと共有する定数」を置ける場所が、今のコードに無い
- 成果物: openspec/changes/ch34-collector-send-byte-limit/deep.md
- 根拠: crates/collector-windows/Cargo.toml:29-30・:34（サーバと共有している crate は `ashiato-build-stamp` と `ashiato-update-check` だけ）/ premises.md:8（サーバの 2 MiB は axum の既定で、サーバのコードに定数は無い）/ crates/server/src/lib.rs:4722-4727（本文の上限を明示しているのは原本の経路だけ）/ lane-verdict.json `declared.paths`（サーバ側は `ingest.rs` と `*_tests.rs` だけで、`lib.rs` が無い）
- kind: technical
- 提案: 依頼は「共有する定数か `/contract`」なので、C2 は依頼に反していない。ただ、design で定数の置き場（今ある crate か新しい crate か）と、サーバが `/ingest` に `DefaultBodyLimit::max(<定数>)` を明示して付けるか（付けるなら `lib.rs` を触る）を決める。携帯は Kotlin なので定数を写すことになる。写した値がずれたら落ちる試験を置くことを、C8 に書く。
- 処置: fixed defaults.md C2（定数の置き場とサーバで明示するかを spec の段の design で決める。携帯は値を写し、ずれたら落ちる試験）

## 手順ごとの結果（R に挙げなかったもの）

- **手順 1（要件どうしの衝突）**: R1・R7。deep.md:18-23 の 3 件のほかに、携帯について FR-10（docs/requirements.md:203-205）と NFR-7（:1395-1397）が依頼の「捨てずに」とぶつかる。PC（C-02）の未送信には上限が無い（crates/collector-windows/src/outbox.rs:4、openspec/specs/desktop-collection/spec.md:1012、NFR-7 ★）。
- **手順 2（扉の幅）**: change に doors は無い。NFR-7 ★の読み違い（携帯にも当てた）は R1。
- **手順 3（新たな一方通行）**:
  - **C5（PC）**: 失うものは無いと確かめた。PC の未送信に上限と破棄は無い（outbox.rs:4・:118「件数でも内容でもふるい落とさない」、spec.md:1012・1051-1052）。印はメモリだけ（sender.rs:136-141）で、行の形を変えないので、旧版の行が読めずに `outbox.broken.jsonl` へ退避される心配も無い（outbox.rs:56-73）。すべての行に印が付いたときは、今の `retry_all`（sender.rs:208-213）で当たり直すが、送る前に大きさを測るので送らない。依頼の「退避」はこのコードでは壊れた行を `broken.jsonl` へ移すことを指していて、送り直す道が無い（outbox.rs:12-13・:60-73）。deep.md が「印を付ける」と読み替えたのは、依頼の「捨てずに」「後続を流す」に合う。
  - **C5・C8（携帯）**: R1・R2。
  - **C3**: 同じ版の中のやり直しでは、正典を壊さないと確かめた。`vanished_chunks` は識別子で整列してから件数で区切る（fetch.rs:214-218）ので、同じ集合からは同じ束ができ、識別子も同じになる（contract.rs:226-228）。1 件の形は 5 つの欄で固定されている（fetch.rs:52-58）ので、件数で区切ってもバイトの上限を守れる。`age_days` は取得の時刻で変わる（fetch.rs:85）ので、バイトで区切ると同じ集合でも束の境目がずれる、という deep.md の理由も合っている。版をまたぐ場合は R7。
  - 外に出るもの（`exported`）と、全行の書き直し（`rewrite-all`）は無い。サーバの `/contract` の本文を変えない（C2）ので、逐語の試験（crates/server/src/st54_tests.rs:186・195）も動かない。
- **手順 4（日常）**: R5・R6。
- **手順 5（既存コード）**: deep.md がコードについて言っていることは、R6 の回数と R2 の EXIF を除いて実物と合っている。`MAX_BATCH = 200`（sender.rs:17）、413 は `send_reply_unreadable` で何も取り除かず、飛ばす印も付けない（sender.rs:276-294）、`vanished_chunks` の 1000 件（fetch.rs:213-218）、識別子の決め方（contract.rs:216-228）、携帯の `MAX_BATCH = 200`（LocationFix.kt:31）、413 を一時的な失敗として扱う（Sender.kt:365-371）、携帯の保持の上限 90 日・2 GB（Retention.kt:16-18）。携帯の `Drainer` は件数で続けるかを決める（Retention.kt:289 `hasMoreThan(MAX_BATCH)`）が、束をバイトで切っても止まらない。
- **手順 6（過去の取りこぼし）**: 当てはまったのは 4 つ。「『送らずに残すので失わない』には、残した行に掛かる上限（携帯の 90 日・2 GB）を挙げる」と「その置き場の保持の上限（Retention.kt・outbox.rs）を premises に置く」は R1・R2。「同じプロセスの他の観測を止めないか」は R3。「同じ状況を扱う既存の本人の決定を grep して rests_on に挙げる」（ST04 Q1・ST03 Q4/Q5）は R1。時計の族は、C3 が時刻に依らない区切りを選んでいるので当てはまらない。
- **手順 7（族の網羅）**: 「大きすぎて断られる」族の兄弟は、413・本文を書いている途中の切断（`unreachable`。premises.md:10）・サーバの上限が収集アプリの定数より小さい・古いサーバ・中継（Tailscale serve など）が別の状態符号で断る、の 5 つ。どれも C2（送る前に測る）と C4 の反転条件で扱われていて、どれも行を失わない。抜けは無い。「送らない行の扱い」の族のうち、携帯（R1）と通知の出直し（R5）は抜けていた。
- **手順 8（前提の確かさ）**: R2（確かさ 1 に失う側のある C8 が載っている）、R4（確かさ 2 の前提が不完全）。premises.md:8 の確かさ 2（axum の source を読んだだけ）に載っている C2 には失う側が無いので、指摘しない。C1（依頼の CH 案 2・3 と付け足しを範囲から外す）は、依頼（docs/changes/CH34.md）が CH 案 1 だけを登録しているので、依頼に反していない。
