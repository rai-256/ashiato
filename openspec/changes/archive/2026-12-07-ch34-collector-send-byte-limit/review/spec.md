# spec-review（CH34 — PC の収集アプリの送信を、サーバの本文の上限に収まる束で送る）

対象: proposal.md / specs/{desktop-collection,device-collection,record-envelope}/spec.md / design.md / tasks.md / docs/changes/CH34.md。
材料: deep.md（Q1 答え待ち・推奨で先に書いた `spec --draft`）・deep-questions.json・defaults.md・premises.md・review/deep.md・provisional.jsonl。
正典: openspec/specs/{desktop-collection,device-collection,record-envelope}/spec.md。実物: sender.rs・runtime.rs・history/{fetch,collect}.rs・Sender.kt・Retention.kt・crates/server/src/lib.rs。

## 機械の検査

- `openspec validate ch34-collector-send-byte-limit --strict` → `Change 'ch34-collector-send-byte-limit' is valid`
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109 で、この change と関係ない）
- `python3 scripts/check_scenarios.py . ch34-collector-send-byte-limit` → `scenarios: FAIL (担保なし 33 件 / 名無しの確認待ち 0 件)`。
  33 件はこの change の Scenario 全部（desktop 19・device 11・record-envelope 3）で、試験を書く前の状態。tasks の Scenario の名指しは 33 本と一致した
- `python3 scripts/review_triage.py . ch34-collector-send-byte-limit` → `triage: FAIL (9 件)`（R13）
- `python3 scripts/spec_overlap.py candidates . ch34-collector-send-byte-limit` → `[]`（観点 7）
- `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` → `record-envelope/spec.md:6: 「断り」→ エラーレスポンス / 拒否`（R15）

## R1. PC の ADDED が、正典 desktop-collection の 2 つの本文を偽にする（MODIFIED が要る）
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/desktop-collection/spec.md
- 根拠:
  - 正典 openspec/specs/desktop-collection/spec.md:376「WHEN 取り込み口に再び到達できる THE SYSTEM SHALL 保持していた記録を送る」。ADDED の :52 は「1 件だけで取り込み口の本文の上限を超える記録…を送らず」で、届くようになっても送らない記録ができる。正典の本文には例外が無い
  - 正典 :1064「手元に残している行の最も古いものを積んでからの日数を Windows の通知で 1 回出す」。いまの実物は未送信の全部の行から最も古いものを取る（crates/collector-windows/src/runtime.rs:1121-1133 の `oldest`）。ADDED の :105 と Scenario :128-131 は送らない印の行をこの数えから外すので、正典の「手元に残している行の最も古いもの」の意味が変わる
  - proposal.md:37 は「どれも ADDED。既存の Requirement の文言は変えない」と書いている
- kind: technical
- 提案: 正典の 2 つの Requirement を MODIFIED にする。:376 に「1 件で取り込み口の本文の上限を超える記録を除く（次の Requirement）」を足し、:1064 の「手元に残している行」から送らない印の行を外すと書く（ADDED :105 の文はそちらへ移す）。
- 処置: fixed specs/desktop-collection/spec.md —— （MODIFIED に「PC 側の収集は到達できない間の記録を保持する」（送らない印の記録は送らずに保持し続ける例外）と「PC は契約の版で…知らせる」（日数の数えから送らない印の行を外す。ADDED にあった文と Scenario をこちらへ移した）を足した。proposal の Capabilities も直した）

## R2. 携帯の ADDED が、正典 device-collection の Scenario「失敗しても失われない」と「続けて送る」の件数の読み方を崩す
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/device-collection/spec.md
- 根拠:
  - 正典 openspec/specs/device-collection/spec.md:124-127「WHEN 送信が失敗する THEN その記録は未送信のまま残り、次の契機で再び送られる」。ADDED では 413 の後の次の契機に送るのは半分以下の件数（:39・:50-54）で、1 件の束の 413 では送らない印が付いて次の契機に送られない（:41・:61-64）。「送信が失敗する」に 413 が入らないことは正典の側に書かれていない
  - 正典 :59-62「未送信が 1 回の送信に載る件数より多く溜まっている間は…続けて送る」「溜まりが 1 回に載る件数以下になった」で止める。ADDED :5 で 1 回に載る件数がバイト数で変わるが、実物の判定は `recordsOutbox.hasMoreThan(MAX_BATCH)`（Retention.kt:289。200 件で固定）のまま。1 件 400 KB の行なら 1 回に 2 件しか載らず、正典の Scenario「溜まっている間は間隔を待たずに続けて送る」（:154-157。「1 回の送信に載る件数の 3 倍」= 6 件）で 2 回目が間隔を待つ
  - record-envelope の正典 :1132 の注記「今の携帯の収集アプリは 200 / 400 以外を一時的な失敗として 1 件も取り除かず」も、413 については古くなる
- kind: technical
- 提案: 正典 :124 の Scenario（か :65 の本文）を MODIFIED にして 413 を外すと書く。「1 回に載る件数」は件数の上限 200 件で数える、と ADDED か MODIFIED に 1 文足す（実物の判定のまま。変えるなら Drainer の Task を足す）。:1132 の注記は直すか、この change の注記で古くなったことを書く。
- 処置: fixed specs/device-collection/spec.md —— （MODIFIED に「到達できるとき未送信の記録をまとめて送る」を足し、「1 回の送信に載る件数」は件数の上限 200 件を指す・413 は一時的な失敗の枝から外して次の Requirement のとおり送る・Scenario「失敗しても失われない」から 413 を除く、と書いた。record-envelope の :1132 の注記は書いた時点の実物の観察の注記で規範の文ではないので、この change の device の ★ 注記で 413 の扱いが変わったことを書くにとどめた）

## R3. D5 の「束のバイトの上限を b/2 で覚え続ける」に下限が無く、413 が続くと 1 回 1 件まで落ち、起動し直すまで戻らない
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md
- 根拠: design.md:77-79（「以後、その送り手は束のバイトの上限を b/2（と B の小さい方）として起動し直すまで覚える」「件数の上限 n/2 は次の 1 回だけに当てる（小さな行が多い溜まりを流す速さを落とさない）」）/ tasks.md:53（`min(BATCH_BODY_LIMIT_BYTES, b/2)`）/ design.md:36（先頭の 1 件だけで上限を超えるなら 1 件だけの束）/ desktop 正典 :64（窓の 1 行 ≒ 891 B）。
  200 件の束（≒ 178 KB）の 413 1 回で上限は 89 KB（≒ 100 件）、8 回続くと 1 KB を切り、それ以後はどの行も「1 件だけで上限を超える」ので 1 回 1 件になる。ADDED の Scenario（desktop :72-75「どの要求にも 413 を返す送り先へ…4 回」）が想定する送り先で起き、送り先が直っても戻らない。7,013 行なら 5 分 1 件で約 24 日。
  design.md:158 の「小さな行の溜まりなら件数の上限で流れる速さはほぼ同じ」はこの場合に成り立たない
- kind: technical
- 提案: 覚えるバイトの上限に下限を置く（例: 1 件だけの束の 413 では覚えを縮めない・下限を B/2^k に止める）か、受け付けられた契機で B へ戻す。どちらにしても値と戻り方を Scenario に書く（R8）。
- 処置: fixed D5 仮 —— （2 件以上の束の 413 でだけ上限を縮め、下限 65,536 バイト。1 件の束の 413 では縮めない。Scenario「413 が続いても、束の上限は 65,536 バイトより下がらない」を PC と携帯に足し、Risks の見積もりを直した）

## R4. 413 で割った束に、版で断られた行の当たり直し（probe）を足すかの規則が無い
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md
- 根拠: crates/collector-windows/src/sender.rs:227-229（`room = MAX_BATCH - usize::from(probe.is_some())`、`batch.extend(probe)` で probe を束に足す）/ design.md:42（`probe` は今のまま）/ design.md:77（次の束は「件数 ≤ max(1, n/2)」かつ「バイト ≤ b/2」）/ tasks.md:41（probe を足しても本文が束の上限以下になるように切る、だけ）/ desktop ADDED :48・:50・:51。
  契約の版で断られた行（`version_rejected`）があるとき、割った後の「件数 ≤ max(1, n/2)」に probe を数えるか、件数かバイトで両方が入らないときにどちらを外すかを、どの成果物も書いていない。
  D5 のバイトの半分の規則があるので同じ 2 件の束が続くことにはならないが、spec（:48）は件数の半分しか言っていないので、probe のあるときの「同じ束を続けて送らない」「1 件だけの束が 413 なら印」は design にしか無い規則に依っている（R8）
- kind: technical
- 提案: design D5 と tasks 3.1 に「413 で割った束の件数には probe を数える／割った束には probe を足さない」のどちらかを書き、Scenario を 1 つ足す（「版で断られた行があっても、413 で割った束は 1 件だけの束まで割れ、その 1 件に印が付く」）。携帯の `nextBatch` の probe（Sender.kt:224-240）も同じ規則にする。
- 処置: fixed D5 仮 —— （413 で割った次の束には probe を足さない。Scenario「契約の版で断られた行があっても、413 で割った束にはその当たり直しを足さない」と tasks 3.1・7.1）

## R5. 「起動し直すと、1 件で断られた記録をもう一度だけ 1 件で送る」は、束の上限以下の記録では D2 の切り方と合わない
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/desktop-collection/spec.md
- 根拠: desktop ADDED :54・:94-97（WHEN は「1 件だけの束で 413 になった記録（2,097,152 バイト以下）」、THEN「その記録が 1 件だけの束で 1 回送られる」）/ :5・:8（束は上限まで詰める。1 件だけにするのは先頭の 1 件だけで束の上限 1,048,576 を超えるときだけ）/ design.md:97-99（印はメモリだけ）。
  起動し直すと印が無いので、1,048,576 バイト以下の記録はほかの記録と同じ束に詰められ、また 413 → 割る（最大 8 契機・約 40 分、その間は後ろが進まない）→ 1 件 → 印、になる。1 件だけの束で 1 回送られるのは、記録が束の上限を超えるときだけ。device ADDED :43 も同じ
- kind: technical
- 提案: Scenario の WHEN を「束の上限を超え、取り込み口の上限以下の記録」に限るか、THEN を「起動し直した後、その記録を含む束が 413 なら D5 のとおり割り、1 件だけの束で 413 になったら再び印が付く」に直す。起動のたびに割り直しが起きることを design の Risks に書く。
- 処置: fixed specs/desktop-collection/spec.md —— （起動し直しの Scenario の THEN を「再び要求に載る」に直し、携帯も同じ。D6 と Risks に、束の上限以下の行は割り直しが起こりうることを書いた）

## R6. D4 の「未送信にある『消えた』記録の訪問を積まない」は、置いた場所から未送信が読めず、送った後の記録も見えない
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md
- 根拠:
  - design.md:69-70・tasks.md:81-83 は手当てを `queue_vanished` に置く。`queue_vanished` は `plan`（history/collect.rs:645）から呼ばれ、`plan` は読みの thread（`HistoryWorker::spawn(move || planner.fetch(wall))`。collect.rs:479）で走る。未送信は見回りの側の `self.events` だけが持ち（runtime.rs:867-886 の `queue` 閉包が `events.add_many` を呼ぶ）、`Planner` には渡っていない
  - 積むのは 1 回 2,000 件ずつ見回りをまたいで進み（collect.rs:169・:431-439）、帳面の保存はその後（collect.rs:453）。見回りの中で送信も走る（runtime.rs:570-574）。古い版で積んだ「消えた」記録が、帳面を保存する前に送られて未送信から消え、その後に止まると、この版のやり直しは未送信にその記録を見つけられず、識別子の違う 2 件目がサーバに入る。正典 desktop-collection :992-996「その消えた訪問についての『消えた』記録は 1 件のままである」は版も送ったかも問わない
- kind: technical
- 提案: design D4 に、未送信の「消えた」記録の識別子をどう読みの thread へ渡すか（取得を始める時に見回りの側で写しを作る、など）を書く。送った後の記録の隙は、D4 の反転条件のとおり正典の Scenario を MODIFIED にして「区切りの件数を変えた版をまたいだ場合を除く」と書くか、隙が残ることを Risks に書く（失うものは無く、重なるだけ）。
- 処置: fixed D4 仮 —— （取得を始める時に見回りの側で未送信の「消えた」記録の訪問の識別子を写して Planner に渡す。送り終えた後の隙は、正典の Requirement「一度取った訪問が…」を MODIFIED にして例外に書いた。tasks 5.1）

## R7. record-envelope の「本文が 2,097,152 バイトを超えたら 413」は、401・426 が先に返る実物と合わず、2 つの文は外から観測できない
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/record-envelope/spec.md
- 根拠:
  - ADDED :6「IF 取り込み口への要求の本文が 2,097,152 バイトを超える THEN THE SYSTEM SHALL 413 で断り」は条件が付いていない。crates/server/src/lib.rs:2527-2529 は資格情報と見出しの検査を先に行い、コメントに「本文の断り（400 / 413 / 415）は資格情報と見出しの後（426 を先に。final review R8）」とある。合言葉が違うか版が新しすぎる 2 MiB 超の要求は 401 / 426 になる
  - ADDED :7「この上限の値を、サーバのコードに明示して持つ（使っている枠組みの既定の値に任せない）」と Scenario :26-29「共有の材料の値と比べる」は、コードの置き方の話で、API の外から真偽が決まらない。本文の :11 は枠組みの名前（axum）も持つ
- kind: technical
- 提案: :6 と Scenario :20-24 の WHEN を「正しい資格情報と受け付ける版で」に限る。:7 と :26-29 は design D3 と試験（tasks 1.1・2.1・7.1）へ移すか、観測できる形（収集アプリの束がサーバの上限の半分以下で切れる、はすでに desktop / device の Scenario にある）に言い換える。
- 処置: fixed specs/record-envelope/spec.md —— （WHEN と本文を「正しい資格情報で、受け付ける契約の版を名乗る」要求に限った。コードに明示する文と共有の値の Scenario は外し、design D3 と試験（印なし）に移した。枠組みの名前も外した）

## R8. 観測できる振る舞いが design にだけある（archive で正典から落ちる）
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md
- 根拠:
  - D5（design.md:77-79）: 413 の次の束は「バイト ≤ b/2」でもある・以後のバイトの上限を起動し直すまで覚える・件数の半分は次の 1 回だけ。spec（desktop :48、device :39）は件数の半分しか言っていない
  - D7（design.md:109-110）: 通知の題「送れない大きな記録があります」・本文「n 件の記録が大きすぎて送れません。PC に残しています。」・新しい札 `too-large`（ほかの通知を置き換えない）。正典は同じ種類のことを Scenario で固定している（desktop 正典 :1064 の文言・:1087「更新を促す通知は途切れの通知を置き換えない」・:1301「2 つの知らせは別の札で出す」）。ADDED :111-115 は「通知が 1 回出る」だけ
- kind: technical
- 提案: D5 の 3 つ（R3 の直しの後の値）と、D7 の文言（件数を含む）・ほかの通知を置き換えないことを、desktop / device の Requirement と Scenario に移す。
- 処置: fixed specs/desktop-collection/spec.md specs/device-collection/spec.md —— （413 の次の束のバイトの半分・下限つきの覚え・probe を足さないことを Requirement と Scenario に、PC の通知の文言と別の札を Requirement と Scenario に移した）

## R9. Requirement の本文だけが言っていて、Scenario が無い主張
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/desktop-collection/spec.md・specs/device-collection/spec.md
- 根拠:
  - desktop :9「生存信号の送信にも、同じ切り方を当てる」—— Scenario なし（tasks 2.1 は試験を持つが Scenario の印が無い）
  - desktop :53「送らない印を、断られた分を飛ばす印とは別に持ち」の帰結のうち、契約の版の待ちを抜けた契機（`clear_skipped`。runtime.rs:1109-1114）でも印が消えないこと —— Scenario なし（:89-92 は `retry_all` の場合だけ）
  - desktop :89-92 は「未送信が送らない印の記録だけ」の場合だけを見る。いまの `retry_all` は候補が飛ばす印の行だけになると `candidates = eligible`（sender.rs:200・:210・:224）で、`eligible` は版だけで絞る。design.md:94-95 の「`retry_all` は `skipped` だけを消すので」だけでは送らない印の行は候補から外れず、`eligible` の段で外す必要がある（tasks.md:55 の「候補から除き」はそれを含むと読めるが明記していない）。飛ばす印の行と送らない印の行が両方残る場合の Scenario が無い
  - desktop :104「覚えた識別子のうち、もう未送信に無い記録のものを忘れる」—— Scenario なし
  - device :9「記録・生存信号・破棄の報告・原本の欠けの報告の送信に、同じ切り方」・:41 の「1 件だけで取り込み口の本文の上限を超える」記録・:43 の起動し直し —— どれも携帯の Scenario なし（PC には :83-87・:94-97 がある）
- kind: technical
- 提案: 上の 7 つに Scenario を 1 つずつ足すか、試験で確かめないなら本文から外す。Task 2.1・3.1・4.1・7.1 の試験に印を足す。tasks 3.1 に「送らない印の行は `eligible` の段で外す（`retry_all` の候補にも入れない）」と書く。
- 処置: fixed specs/desktop-collection/spec.md specs/device-collection/spec.md —— （生存信号・clear_skipped・飛ばす印と送らない印が両方残る場合・覚えから外れる・携帯の生存信号ほか・携帯の上限超え・携帯の起動し直しの Scenario を足した。tasks 3.1 に eligible の段で外すと書いた）

## R10. 携帯の送らない印の集合が、保持の上限で捨てられた記録を忘れず、常駐の通知の件数が残り続ける
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/device-collection/spec.md
- 根拠: device ADDED :73-75（印の付いた記録も 90 日で捨てる。Q1 の推奨）・:88（WHILE 送らない印の付いた記録がある → 常駐の通知に件数）/ tasks.md:104-105（`tooLarge` はメモリだけ。もう未送信に無い記録を外す手順が無い。PC の tasks.md:55 にはある）/ Sender.kt:224-240（`headStored` は先頭の 200 件しか読まないので、印の記録が未送信に残っているかを読む段で確かめられない）/ tasks.md:123 の試験は 90 日後に破棄の報告に数えることだけを見て、通知の件数が 0 に戻ることを見ない。
  あわせて、全部が断られたときの読み直し（Sender.kt:238 `outbox.headStored(MAX_BATCH, maxVersion = upTo)`）は何も除かずに読むので、tasks.md:105 の「`retry` と `clearSkipped` で消さない」だけでは印の付いた記録がその読み直しに入る
- kind: technical
- 提案: 保持の上限で捨てた記録（と送れて取り除いた記録）の識別子を `tooLarge` から外す手順を design D9・tasks 7.1 に書き、Scenario「携帯で送らない記録が 90 日で捨てられると、常駐の通知の件数から消える」を足す（Q1 の答えが「すぐ捨てる」でも同じに要る）。読み直しでも `tooLarge` を除くと tasks 7.1 に書く。
- 処置: fixed D9 —— （D9 は 2026-12-06 の深掘り第 2 回 Q2 の本人の答えで決定になった。未送信から無くなった印を契機の頭で外す・全部が断られたときの読み直しでも除く。Scenario「携帯で送らない記録が保持の上限で捨てられると、常駐の通知から件数が消える」と tasks 7.1・8.1）

## R11. Scenario に主張が 2 つ以上束ねてあるもの・WHEN の前提が足りないもの
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/desktop-collection/spec.md・specs/device-collection/spec.md
- 根拠:
  - desktop :111-115「通知が 1 回出る」AND「次の契機で…出ない」は 2 つの主張（後者は :117-120 と別の振る舞い）
  - device :80-84「90 日を超えるまで未送信に残っている」AND「超えた後に取り除かれ…数えられる」は 2 つの主張
  - desktop :72-75・device :56-59「どの要求にも 413 を返す送り先へ…4 回」は未送信の件数を書いていない。未送信が 2 件以下なら（2 件 → 1 件 → 1 件 で印が付き尽くす）要求が 4 回出ず、THEN の「4 回の要求」が前提を欠く
- kind: technical
- 提案: 2 つを束ねた Scenario は割る。4 回の Scenario の WHEN に未送信の件数（例: 200 件）を書く。
- 処置: fixed specs/desktop-collection/spec.md specs/device-collection/spec.md —— （束ねた Scenario を割り、4 回の Scenario の WHEN に 200 件と 1 KB を書いた）

## R12. D3 が「仮」とも「聞かない既定」とも書かれず、台帳にも無い
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md
- 根拠: design.md:46（見出し「D3. 上限の値は共有の材料で固定し、サーバはコードに明示する（R8）」。（仮）も反転条件も無い）/ defaults.md の C2 は P で「定数の置き場…は spec の段の design で決める」と書いている / provisional.jsonl は D2・D4・D5・D6・D7・D9 だけ / tasks.md:16「聞かない既定: D1・D8。仮: D2・D4・D5・D6・D7・D9」に D3・D11 が無い。
  D3 は新しい crate か材料の JSON か、サーバに明示するかを AI が選んだもので、後の深掘りの答え（`spec --answers`）で D3 に触れる変更が入ると、仮でない D として合意の引き継ぎが止まる
- kind: technical
- 提案: D3 に（仮）と反転条件（例: サーバと収集アプリが共有できる crate ができたら定数へ移す）を書いて台帳に載せるか、聞かない既定と明記する。D11 にも（聞かない既定。C9）と書く。
- 処置: fixed D3 仮 —— （見出しに（仮）と反転条件、台帳に載せた。D11 に聞かない既定と書いた。tasks の Global Constraints も直した）

## R13. review/deep.md の処置が、review_triage の形に合わず FAIL のまま
- 成果物: openspec/changes/ch34-collector-send-byte-limit/review/deep.md
- 根拠: `python3 scripts/review_triage.py . ch34-collector-send-byte-limit` → `triage: FAIL (9 件)`。R1 は `escalated` なのに deep.md に R1 が無い（deep.md は Q1 だけ）、R2・R3 は loss があるのに `fixed`、R2・R4 は指す先が D<n> でもファイル名でもない、R5（daily）・R7（conflict）は `fixed D<n> 仮` でない
- kind: technical
- 提案: design ができたので、R3 → `fixed D5 仮`、R5 → `fixed D7 仮`、R7 → `fixed D4 仮`、R4 → `fixed premises.md` の形に直す。R2・R3 は loss を持つので `fixed` で閉じず、R2 は R1 と同じく `escalated Q1`、R3 は失わない側を選んだ仮として `fixed D5 仮`（provisional.jsonl の D5）にする。
- 処置: fixed review/deep.md —— （R1・R2 を escalated Q1 に、R3→fixed D5 仮・R5→fixed D7 仮・R7→fixed D4 仮・R8→fixed D3 仮・R4→fixed premises.md・R6→fixed defaults.md。deep.md の Q1 に出所 R1・R2 を書いた）

## R14. tasks の検証と置き方の細部
- 成果物: openspec/changes/ch34-collector-send-byte-limit/tasks.md
- 根拠:
  - tasks.md:132 `python3 scripts/check_scenarios.py .` は全部の change を見る。いまは openspec/changes/ に ch21・ch29・st45 もあり、それらの担保の無い Scenario でこの Task が落ちうる（この change の完了の証跡にならない）
  - tasks.md:27・:95 の `tools/smoke.d/202612051300_ch34-send-byte-limit.sh` は、tools/smoke.d/README.md の名前の形 `YYYYMMDDHHMM_st<NN>-<slug>.sh` と違い、`ch<NN>` の前例も tools/smoke.d に無い（読み込みは名前の順の `*.sh` なので動きはする。tools/smoke.sh 末尾の for）
- kind: technical
- 提案: 9.1 は `python3 scripts/check_scenarios.py . ch34-collector-send-byte-limit` にする。smoke.d の名前の形（`ch<NN>`）を README に足すか `st` 形に合わせる（どちらかに決めて書く）。
- 処置: fixed tasks.md —— （9.1 の check_scenarios を change の名指しにし、Task 6 で tools/smoke.d/README.md の名前の形に ch<NN> の行を足すと書いた）

## R15. 文: 「断り」「糸」
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/record-envelope/spec.md・design.md
- 根拠: `wording.py` → record-envelope/spec.md:6「413 で断り」。読んで拾ったもの: design.md:15・:84「別の糸」はスレッドの言い換え。（「束」は依頼の逐語 docs/changes/CH34.md:23-24 が使う語なので指摘しない）
- kind: technical
- 提案: 「413 を返し」「別のスレッド」に直す。
- 処置: fixed specs/record-envelope/spec.md design.md —— （「断り」→「413 を返し」「拒否」、「糸」→「スレッド」。wording.py が残す「の口」は MODIFIED で写した正典の文言なので直さない）

## R16. Q1 の答えが推奨と違ったときに直す場所が、D10 の挙げる 3 つより多い
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md
- 根拠: design.md:137「Q1 の答えが違えば、このD10 と…Requirement…と Task 8 だけを直す」。推奨は docs/changes/CH34.md:31（壊してはいけないもの）・:48（完了の判定 6）、tasks.md:15-17（Global Constraints の本人の決定・捨てない）、tasks.md:129（Task 9.1 の文書に「携帯は保持の上限に任せる」）、proposal.md:21 にも書かれている
- kind: technical
- 提案: D10 の「だけを直す」の列に上の 5 か所（CH34.md の 2 つ・tasks の 2 つ・proposal）を足す（`spec --answers` で答えを写すときの漏れを防ぐ）。
- 処置: fixed D10 —— （Q1 の答えが違ったときに直す場所に、tasks の Global Constraints と Task 9.1・proposal・CH34.md の 2 か所を足した）

## 観点 1: deep の決定が正典に写っているか
R16 のほかは該当なし（確かめた範囲: deep.md の Q1（答え待ち・推奨「未送信に残し、今の保持の上限（90 日）で捨てる」）→ device ADDED :71-84 と design D10・tasks 8.1・CH34.md の完了の判定 6 に同じ内容で写り、90 日の数値も Scenario :82-84 にある。defaults.md の C1〜C9 → design D1〜D11 と provisional.jsonl。数値（束の上限 1,048,576・取り込み口の上限 2,097,152・「消えた」記録 256 KiB・件数の上限 200）は Scenario にある。「当初案を覆したもの」の 4 件は覆した後の内容だけが specs にある。要件へ戻すものは無い）

## 観点 4: tasks が検証を持つか
R14 のほかは該当なし（確かめた範囲: 各 Task の検証コマンドと終了条件。接頭辞 `ch34_` / `ch34_batch_` / `ch34_too_large_` / `ch34_notice_` / `ch34_vanished_` / `Ch34SenderTest` / `Ch34RetentionTest` と下限 3 / 6 / 7 / 4 / 4 / 9 / 3 は、各 Task が挙げた新しい試験の本数と合う。package 名 `ashiato-server`・`ashiato-collector-windows` は Cargo.toml と一致。依存順は 1（材料）→ 2 → 3 → 4、5 は独立、6 は 2・3 の後、7・8 は PC の後、9 が最後。人間の確認待ちは 10.1 に `物理: realdata` つきで書かれている。履歴を後ろへ回す並び（`sends_late`。sender.rs:226）はバイトで切る前に並べ終えるので、design.md:42 のとおり並びの規則は変わらない（R9 の `retry_all` の候補だけが残る）。今の 413 の試験は sender.rs・runtime.rs・Sender.kt の試験に無く、「書き換えずに通す」と矛盾しない（OriginalUploaderTest の 413 は原本の口で別の送り手））

## 観点 5: change の文書（docs/changes/CH34.md）
該当なし（確かめた範囲: 「完了の判定」は 8 項目あり、tasks の番号（1.1〜10.1）と specs に合う。「壊してはいけないもの」の 9 項目のうち、件数の上限 200・見回りを止めない・識別子の決め方・ログは Scenario（desktop :35-38・:67-70・:151-154・:122-126）になり、残りは今の試験を書き換えずに通すこと（tasks.md:19-20）で固定している。依頼の (a)〜(d) と試験の 4 つは specs に写り、範囲を越えたもの（通知の状態のファイル・ST50 の日数の数え・サーバの上限の明示）は defaults.md C2・C6 と review/deep.md R5・R8 に根拠がある。front matter の capability は proposal と specs のディレクトリと一致）

## 観点 6: 答えが写ったか
該当なし（`spec --draft`。`--answers` の呼び出しでない）

観点 7: 該当なし（spec_overlap.py candidates が 0 件）

（補足: proposal.md:58-61 の st45-satellite-read-gate との重なりは crates/server/src/lib.rs の router のファイルの重なりで、Requirement の重なりではない。この change は st45・ch29・ch21 が足す振る舞いを当てにしていないので、requires が空で足りる）

---

# spec-review（`spec --answers Q1`。2026-12-06）

対象: `git diff 79e8adb1d` の作業木（device-collection の 2 つの ADDED Requirement とその前の Requirement の 3 行・design Goals / D9 / D10 / D12 / D13（仮）/ Risks・tasks Global Constraints / 7.1 / Task 8 / 9.1・proposal・premises・provisional.jsonl・docs/changes/CH34.md・docs/handoff/CH33.md）。
材料: deep-answers-1.txt・deep.md の Q1・docs/requirements.md の FR-8 / FR-9 / NFR-7 の ★ 2026-12-06・docs/audit/2026-12-06-ch34-fr8-consistency.md・`origin/docs/ch33-upstream` の CH33 の delta。

機械の検査:
- `openspec validate ch34-collector-send-byte-limit --strict` → valid
- `python3 scripts/check_chain.py .` → chain: OK（warn 1 件は FR-109。この change に関係しない）
- `python3 scripts/check_scenarios.py . ch34-collector-send-byte-limit` → FAIL（担保なし 55 件。上流の段で試験がまだ無いので想定どおり。55 は tasks.md:14 の本数と一致）
- `python3 scripts/review_triage.py . ch34-collector-send-byte-limit` → triage: OK（指摘 24 件 / 仮決め 10 件 / 要件へ戻すもの 3 件）
- `python3 scripts/spec_overlap.py candidates . ch34-collector-send-byte-limit` → `[]`（ただし R17 のとおり、相手の REMOVED を名指す関係は候補の作り方が拾わない）
- 古い推奨の残り: `rg '90 日で捨て|90 日を超えると破棄|今の保持の上限に任せる|保持の上限に任せ|答え待ち'` を specs / design / tasks / proposal / CH34.md に → design.md:147（「推奨の『90 日で捨てる』を退けた」の経緯）だけ。残りは無い
- Scenario の名指し: tasks の Task 8 の印 11 本は spec の `#### Scenario:` と一字一句一致（スクリプトで突き合わせた）。ADDED の device-collection は 24 本で tasks.md:14 の内訳と一致

## R17. CH33 が後から archive すると、この change の Scenario 3 本が CH33 の正典と食い違う（「どちらが先でも成り立つ」は Scenario の水準で偽）
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/device-collection/spec.md・design.md（D12）・docs/handoff/CH33.md
- 根拠:
  - この change の ADDED は、CH33 が消す振る舞いを Scenario で言い切っている: spec:127-131「携帯で送れない記録が前にあっても、後ろの 90 日を超えた記録は捨てられる」（THEN 91 日の記録が理由「90 日を超えた」で捨てられる）・spec:176-179「…ほかの記録が 83 日に達すると知らせが鳴る」・spec:133-137 の THEN 理由「2 GB を超えた」。本文 spec:103-104 も Requirement「端末の未送信は、端末に積んでから 90 日かつ 2 GB を上限に保持する」を名指して「今どおりかけ」と言う
  - CH33 の delta（`git show origin/docs/ch33-upstream:openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md`）: :1063 その Requirement を REMOVED・:1068「上限が近づくと端末で知らせる」を REMOVED・:24-27 Scenario「端末に積んでから 90 日を超えた記録も捨てられない」・:545 理由「2 GB を超えた」を「容量の上限で捨てた」に置き換え
  - どちらの順で archive しても、REMOVED は CH34 の ADDED の Requirement に当たらないので、正典に「後ろの 90 日超えは捨てられる」と「90 日を超えた記録も捨てられない」が並ぶ。design.md:186-188 と proposal.md:60 は「どちらが先に archive しても成り立たせる」と書くが、それはコードと REMOVED / MODIFIED の当たりの話で、Scenario の真偽は CH33 の後に偽になる。spec:113 の「そのときこの例外は働く場所が無くなる」は導出の段落で、SHALL と Scenario を外さない
  - docs/handoff/CH33.md の 1〜3 はコード（`Retention.kt`・`RetentionNotifier`・知らせ）だけで、CH34 の Requirement・Scenario を CH33 の archive で外す / 書き換えることを申し送っていない
  - `spec_overlap.py candidates` は相手の ADDED / MODIFIED の名前だけを名指しとして拾う（scripts/spec_overlap.py:96 の `op in ("ADDED", "MODIFIED")`）ので、相手が REMOVED する Requirement をこちらが名指す組は候補に出ない
- kind: technical
- 提案: 順を決めて、後から archive する側が前の側の文を外す道を書く。例: (a) CH33 が先に入りそうなら、この change の 90 日・83 日・「2 GB を超えた」に依る Scenario 3 本と spec:103-104 を、archive の前に CH33 の正典に合わせて書き直す（台帳は件数と CH33 の日数の数えから外すためだけに残る）ことを D12 と tasks に書く。(b) この change が先なら、CH33 の archive の前に、この change の ADDED のその文と Scenario を MODIFIED / REMOVED にすることを docs/handoff/CH33.md に 4. として足す。どちらにするかは requires か D12 に書く。
- 処置: fixed D12 —— （後から archive する側が先の側の正典に合わせて delta を直す道を書いた。CH34 が後なら CH34 の上流に戻して Scenario 3 本を書き直す、CH33 が後なら CH33 の delta で CH34 の 2 つの Requirement を MODIFIED にする —— docs/handoff/CH33.md の 4. に足した）

## R18. 補足の「断られ続ける記録は件数を知らせる」の毎日の知らせ（申し送りの 3.）を、どの Task も持たず、D12 の「CH33 が先なら」の手順にも無い
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md（D12・D13（仮））・tasks.md（Task 8）・docs/handoff/CH33.md
- 根拠: deep-answers-1.txt の補足「断られ続ける記録は CH33 Q6 のとおり件数を知らせる」。design.md D13（仮）はこの change では常駐の文言とログだけにし、毎日の知らせは CH33 に申し送る。docs/handoff/CH33.md:9「3. CH33 の毎日の知らせ…の N に、台帳の件数を入れる」・:11「3. は CH33 の下流（か CH33 の後の小さな change）で足す。担当は CH34 の側」。しかし tasks.md の Task 8（:130-152）は申し送りが「書いてある」ことに触れるだけ（:148）で、CH33 が先に入ったときに N に台帳の件数を足す Task が無い。design.md:188 の「CH33 が先なら…常駐の日数の数えから台帳の記録を外すだけにする」も 3. を挙げない。CH33 の delta の Requirement「サーバに届いていないことを、1 日を過ぎたら毎日知らせる」（CH33 spec:108-）は、要求ごと断られた記録を N に数えない（整合の確認 C3）ので、CH33 の側だけでは入らない
- kind: technical
- 提案: 「担当は CH34 の側」にそろえて、D12 の「CH33 が先なら」の手順に「CH33 の N に台帳の件数を足す」を足し、Task 8 にその条件つきの項目（CH33 が main に在るときだけ。検証は CH33 の知らせの試験に台帳の 1 件を足した 1 本）を置く。CH34 が先なら、申し送りの 3. の担当を CH33 の下流と書き直す（どちらでも、受け持つ change の名を 1 つに決める）。
- 処置: fixed 8.2 —— （CH33 が先に main に在るときだけ CH34 の下流が N に台帳の件数を足す条件つきの項目を置き、D12 と handoff の担当を「後から merge する側の下流」に揃えた）

## R19. Requirement の本文の「起動し直して再び送るときも台帳から外さない」を言う Scenario が無い
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/device-collection/spec.md
- 根拠: spec:107「携帯の収集アプリが起動し直して、1 件だけの束で 413 になった記録を再び送るときも、その記録を台帳から外さない（受け付けられるまで）」。Scenario のうち起動し直しを扱う 3 本は、spec:122-125（見回りで捨てられない。送る前）・spec:139-142（受け付けられたら外れる）・spec:160-163（「送信の契機がまだ来ていない」と送る前に限る）で、再び送って 413 になった後に台帳に残る（常駐の件数が残る・90 日の側で捨てられない）ことを言うものが無い。再び送る時に台帳から外し、413 で付け直す実装でも全部が緑のまま、その間に見回りが走れば 90 日の側に当たる
- kind: technical
- 提案: 「携帯で起動し直して再び送った送れない記録が、また 413 になっても台帳に残る」（WHEN 120 日の台帳の記録を起動し直した後に送り、1 件の束で 413 になる、THEN 常駐の通知に件数が出たままで、続く見回りで未送信に残る）を 1 本足し、Task 8 の印と本数（:153 の `-ge 12`）を合わせる。
- 処置: fixed specs/device-collection/spec.md —— （Scenario「携帯で起動し直して再び送った送れない記録が、また 413 になっても台帳に残る」を足し、Task 8.1 の印と本数を合わせた）

## R20. 「上限が近い知らせは鳴らない」が 2 つの知らせを 1 本に束ねている
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/device-collection/spec.md
- 根拠: spec:170-174 の THEN「音の鳴る知らせは出ない」と AND「常駐の通知の文言の未送信の日数は 2 日」は別の知らせ（spec:148 の括弧の 2 つ）。音の知らせだけを台帳から外し、常駐の日数を外し忘れても、知らせが鳴らないことだけを見る試験で緑になる。常駐の日数は CH33 の後も残る数え（CH33 spec:124）で、こちらだけが CH33 の後まで効く
- kind: technical
- 提案: 「携帯で送れない記録だけが古くても、常駐の通知の未送信の日数に数えない」を分けて 1 本にし、Task 8 の印に足す。
- 処置: fixed specs/device-collection/spec.md —— （常駐の日数を Scenario「携帯で送れない記録だけが古くても、常駐の通知の未送信の日数に数えない」に分け、Task 8.1 の印に足した）

## R21. 文: 関数の引数を「口」と書いている（新しく書いた design の文）
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md・docs/handoff/CH33.md
- 根拠: `python3 scripts/wording.py …/design.md` → design.md:188「の口」。読んで拾ったもの: design.md:155「『飛ばす識別子の集合』を受け取る口（`Outbox.dropHead(...)`）」・:166「`Outbox.dropHead` の飛ばす口」・:187「90 日の側の飛ばす口」・:188「90 日の側の口を足さず」。指しているのは `dropHead` の引数 `skip` で、API でもエンドポイントでもない。呼び出し元の説明の「90 日の側を飛ばす口」も同じ
- kind: technical
- 提案: 「飛ばす識別子の集合を受け取る引数（`skip`）」「`dropHead` の `skip` 引数」に直す。
- 処置: fixed design.md docs/handoff/CH33.md —— （「口」を `dropHead` の `skip` 引数に直した）

## 観点 6: 答えが写ったか（`spec --answers Q1`）
結果は review/answers.md。Q1 は写った。答えに伴う変更とそれ以外の変更の分け方もそこに書いた（D13（仮）だけを「答え以外」に数えた）。

## 観点 7 の補足（この段）
spec_overlap.py candidates は 0 件。ただし読んで、`ch33-outbox-keep-until-storage-low`（`origin/docs/ch33-upstream`）が REMOVED する Requirement「端末の未送信は、端末に積んでから 90 日かつ 2 GB を上限に保持する」「上限が近づくと端末で知らせる」を、この change の ADDED の本文と Scenario が当てにしている（R17）。相手が足す振る舞いを当てにする「前提」ではなく、相手が消す振る舞いを当てにする逆向きの関係で、どちらの順で入っても正典が食い違う。順の付け方と、後から入る側が前の側の文を外す道は R17。

---

# spec-review（R17〜R21 の処置の後。2026-12-06）

機械の検査（処置の後）: `openspec validate --strict` valid。Task 8 の印 13 本は spec の `#### Scenario:` と一字一句一致（スクリプトで突き合わせた）。R19・R20 で足した Scenario 2 本は主張が 1 つずつで観測できる。

## R22. 8.2 を差し込んだ位置で、8.1 の検証と Scenario の印が 8.2 の下に移り、8.1 が検証を持たなくなった
- 成果物: openspec/changes/ch34-collector-send-byte-limit/tasks.md
- 根拠: tasks.md:132-148 の 8.1 は「…CH33 への申し送りは上流で…書いてある」で終わり、`検証:` が 0 行（`awk '/^- \[ \] 8.1/,/^- \[ \] 8.2/' | grep -c 検証:` → 0）。8.1 の Scenario の印 13 本（:152-155）と `Ch34RetentionTest` の `-ge 14`（:156）・`*Retention*` ほか（:157）が、条件つきの 8.2（:149「CH33 が先に main に入っているときだけ」）の検証（:151）の後ろに並んでいる。8.1 は検証なしでチェックでき、8.2 は CH33 が無いときに「何もしない」のに、全部の Scenario を担保する検証を持つ形になった
- kind: technical
- 提案: :152-157 の Scenario の印と検証 2 行を 8.1 の末尾（:148 の後ろ）に戻し、8.2 は自分の条件つきの検証（:151）だけを持つ形にする。
- 処置: fixed 8.1 —— （Scenario の印 13 本と検証 2 行を 8.1 の末尾に戻し、8.2 を Task 8 の最後に置いた）

## R23. 8.2 の条件は CH33 の仕様が main にあるだけで真になり、CH33 のコードが無い間に「CH33 の知らせに足す」を求める。CH33 が先のときに 8.1 の Scenario が偽になる場合の止め方も無い
- 成果物: openspec/changes/ch34-collector-send-byte-limit/tasks.md（8.2）・design.md（D12）
- 根拠:
  - tasks.md:149 の条件「`openspec/changes/ch33-*` か `openspec/changes/archive/*-ch33-*` がある」。上流の PR が merge されると change のディレクトリは main に現れる（`git ls-tree --name-only origin/main openspec/changes/` に、まだ下流の ch21・ch29・st45 がある）ので、CH33 の上流だけが merge された時点で条件が真になる。そのとき CH33 の毎日の知らせ（「サーバが受け取らない記録が N 件あります」）と常駐の日数の数えのコードは main に無く、8.2 の「N に台帳の件数を足す」「`Ch34Ch33NoticeTest`」は足し先が無い。同じ時点で 8.1 の 90 日の側の `skip` 引数と 83 日の知らせを「足さない」とするので、CH33 のコードが入るまで台帳の記録が今の 90 日の側で捨てられる
  - CH33 のコードが先に main にあるとき、8.1 の Scenario のうち「後ろの 90 日を超えた記録は捨てられる」「上限が近い知らせは鳴らない」「ほかの記録が 83 日に達すると知らせが鳴る」と、理由「2 GB を超えた」を見る「空きを守る規則では古い順に捨てられる」は、CH33 が 90 日の側・83 日の知らせを消し理由の名を変える（CH33 delta :1063・:1068・:545）ので試験が通らない。design.md の D12 は「この change が後なら、archive の前に…書き直す（上流の段に戻す）」と書くが、8.2 は「足さない」と言うだけで、その Scenario の印と `-ge 14` を残したまま（R22）。下流で止めて A で返すとは書かれていない
- kind: technical
- 提案: 8.2 の条件を CH33 のコードが main にあること（例: CH33 の毎日の知らせの組み立てか `openspec/changes/archive/*-ch33-*` だけ）で判定する。CH33 のコードがあるときは、8.1 の 90 日・83 日・「2 GB を超えた」に依る 4 本に手を付ける前に手を止めて ledger に書き、A で返す（D12 の「上流の段に戻す」）と 8.2 に書く。
- 処置: fixed 8.2 —— （条件を CH33 の携帯のコード（知らせの文言）の有無で機械が見る形にし、在れば手を止めて A で返し、上流で 2 つの ADDED Requirement を書き直すと 8.2・D12・handoff に書いた。条件つきの N の足し込みは上流の書き直しへ移した）

## R24. 文: tasks の 8.1 に「口」が 1 つ残っている
- 成果物: openspec/changes/ch34-collector-send-byte-limit/tasks.md
- 根拠: tasks.md:135「`Retention.enforce` の 90 日の側は**この口に**台帳の識別子を渡す」。R21 で design と handoff は `skip` 引数に直したが、tasks の同じ箇所が残っている
- kind: technical
- 提案: 「この `skip` 引数に」に直す。
- 処置: fixed tasks.md —— （「この口に」を「この `skip` 引数に」に直した）

## 観点 6: 答えが写ったか（処置の後に取り直し）
review/answers.md を、処置の後の仕様の digest で取り直した。Q1 は写った。D12（仮でない）に足した文は答えに伴う変更とした（理由は answers.md）。答え以外の変更として名指したのは D13（仮）だけで、前回と同じ。

---

# spec-review（R22〜R24 の処置の後。2026-12-06）

確かめたこと: 8.1 は Scenario の印 13 本と検証 2 行（`-ge 14`・`*Retention*` ほか）を持つ（tasks.md:151-156）。8.2 の検証 `! grep -rqF "サーバが受け取らない記録" collector-android/app/src/main` は、いまの main のソースでは当たらず（`grep -rlF` が rc=1）、CH33 の tasks（`origin/docs/ch33-upstream` の tasks.md:67）がその文言を携帯の知らせに出すので、CH33 の上流だけが merge された時点では真にならない（R23 の前半は解けた）。D12 と handoff の「CH33 のコードが先なら CH34 が受け持つ（8.2 で止めて上流で書き直す）」は 8.2 と揃っている。R24 の「この口に」と「引く口」は直っている。`openspec validate --strict` valid。

## R25. 「着手の前に確かめる」8.2 が、8.1 の後ろに並んでいる
- 成果物: openspec/changes/ch34-collector-send-byte-limit/tasks.md
- 根拠: tasks.md:155 の 8.2「**着手の前に、CH33 のコードが main に無いことを確かめる**…そのときは手を止めて ledger に書き、A で返す」が、8.1（:132-156）の後ろにある。Task は番号の順に進むので、CH33 のコードが先に入っていると、8.1 で 90 日の側の `skip` 引数・83 日の知らせの数えを実装し、その Scenario の試験（`-ge 14`）が CH33 の後のコードで通らずに 8.1 の中で直そうとし始め、8.2 の止める判定に届く前に CH33 の書き換えと取り合う
- kind: technical
- 提案: 8.2 の確かめを 8.1 の前（Task 8 の最初の項目か、Global Constraints の携帯の行）に移し、8.1 は「8.2（前の項目）が rc=0 のときだけ」と書く。
- 処置: fixed 8.1 —— （CH33 のコードの確かめを Task 8 の最初の項目 8.1 に移し、実装を 8.2 にした。D12・handoff・CH34.md の完了の判定 6 の番号を合わせた）

## 観点 6: 答えが写ったか（R22〜R24 の処置の後に取り直し）
review/answers.md を取り直した。判定は前回と同じ（Q1 は写った。答え以外の変更として名指したのは D13（仮）だけ）。D12 の「CH33 のコードが先なら下流で止めて上流に戻し、ADDED の 2 つの Requirement を CH33 の正典に合わせて書き直す」は、C2 が名指した順の受けで、いまの仕様の振る舞いを変えないので、答えに伴う変更とした。

---

# spec-review（R25 の処置の後。2026-12-06）

番号の入れ替えの食い違い: 該当なし（確かめた範囲: tasks.md の 8.1 が CH33 のコードの確かめ（検証 `! grep -rqF "サーバが受け取らない記録" collector-android/app/src/main`）で 8.2 より前、8.2 が実装で Scenario の印 13 本（spec の `#### Scenario:` と一字一句一致）と検証 2 行を持つ。8.1 の本文は「8.2 の Scenario」を指し、design.md:188「tasks 8.1 が機械で見る」・docs/handoff/CH33.md:13「CH34 tasks 8.1 で手を止め」・docs/changes/CH34.md:48 の完了の判定 6「tasks 7.1・8.2」・docs/briefs/CH34-pr.md:21・:31 は入れ替えた後の番号と合う。tasks.md:13 の 57 本は device-collection の ADDED 26 本（数え直した）と合う。`openspec validate --strict` valid、`review_triage.py` OK）。

観点 6: review/answers.md を取り直した。判定は前回と同じ（Q1 は写った。答え以外の変更として名指したのは D13（仮）だけ）。

---

# spec-review（`spec --answers Q1,Q3,Q4`。2026-12-07）

対象: `git diff HEAD -- openspec/changes/ch34-collector-send-byte-limit docs/changes/CH34.md` の作業木（design D6・D10・D14・D15 の書き直しと D16（仮）・D17（仮）・D18（仮）・Risks、specs の desktop-collection / device-collection の 413 の Requirement と Scenario 16 本の追加・2 本の削除・Q1 の Requirement の 3 か所、proposal、provisional.jsonl の 3 行、tasks の Global Constraints と Task 11、CH34.md の壊してはいけないもの・完了の判定 3・6）。
材料: deep-answers-1.txt（Q1）・deep-answers-5.txt（Q3・Q4）・deep-questions-r3.json・deep.md「深掘り（第 3 回）」・docs/requirements.md の FR-8 ★ 2026-12-07・docs/audit/2026-12-07-ch34-fr8-q3-consistency.md。

機械の検査:
- `openspec validate ch34-collector-send-byte-limit --strict` → valid
- `python3 scripts/check_chain.py .` → chain: OK（warn 1 件は FR-109。この change に関係しない）
- `python3 scripts/check_scenarios.py . ch34-collector-send-byte-limit` → FAIL（担保なし 16 件。どれも今回足した Scenario で、Task 11 が未実装のため。想定どおり）。warn に消した Scenario 2 本の印（`sender.rs:1480`・`Ch34SenderTest.kt` の「小さな記録 1 件だけの束が 413 になっても…」）。Task 11 が試験ごと消す
- `python3 scripts/review_triage.py . ch34-collector-send-byte-limit` → FAIL 16 件。code.md の (b)（判定の後の commit 6929a9b・6e84826 が成果物に触れた）15 件は前からのもの。**code.md R3「design.md の D14 に「仮」の印が無い」は今回の差分が起こした**（R34）
- `python3 scripts/spec_overlap.py candidates . ch34-collector-send-byte-limit` → `[]`
- `python3 scripts/provisional.py check` → FAIL（D16・D17・D18 に provisional-review.md の確かめが無い。グラフの provisional_review が書くので想定どおり）
- 済んだ Task: `git diff HEAD -- tasks.md` は Global Constraints の 2 か所と Task 11 の追加だけで、`[x]` の行と証跡（evidence.jsonl）は変わっていない。`docs/briefs/CH34-pr.md`・`review/code.md` は `git status` に無い（触れていない）
- 古い D15 の残り: `rg '65,536|65_536'` を specs / design / tasks に → 束の上限の下限（D5）・経緯（design.md:203）・済んだ Task 3.1 / 7.1 の本文・Task 11 の本文だけ。印の条件として残っている所は無い

## R26. 「大きさに依らず」の大きい側（65,536 バイトを超える 1 件が、1 回の 413 では印を受けない）を言う Scenario が無い
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/desktop-collection/spec.md・specs/device-collection/spec.md
- 根拠: 3 回の規則を言う Scenario は 60,000 バイト（desktop:132-136・device:105-109）と 1 KB（desktop:138-142・device:111-115）だけで、どちらも前の仮の D15 の閾値 65,536 以下。前の作り（`sender.rs:396-404`・`Sender.kt:449-450`）は 65,536 を超える 1 件に 1 回目の 413 で印を付ける。実装が「65,536 以下は 3 回まで数える・超えるものは今どおり 1 回で印」と残しても、16 本は全部緑になる。整合の確認 K1 の (b)「65,536 バイトを超える 1 件は 1 回目の 413 で印が付き台帳に載る（「3 回に届くまでは … 送り直す」に反する）」と、その機械の案「100,000 バイトの 1 件でも 1 回では付かない」。tasks 11.1（tasks.md:193）・11.2 は 100,000 バイトの試験を挙げるが、Scenario の名前を持たない（Global Constraints の「テストには Scenario の印を置く」から外れ、archive の後の正典に残らない）
- kind: technical
- 提案: PC と携帯に 1 本ずつ「1 件だけの束の 413 は、65,536 バイトを超える記録でも 1 回では印を付けない」（例: 100,000 バイトの記録の 1 件の束が 413 で 1 回断られ → 印が付かず、携帯は台帳に載らない）を足し、tasks 11.1・11.2 の 100,000 バイトの試験にその印を置く。
- 処置: fixed specs/desktop-collection/spec.md —— （Scenario「1 件だけの束の 413 が 2 回までなら、…」の記録を 60,000 から 100,000 バイトにした（65,536 を超える 1 件が 1 回・2 回の 413 では印を受けない）。携帯の同じ Scenario も。tasks 11.1・11.2 の試験を合わせた）

## R27. 「413 が 2 回までなら」の Scenario の「2 回目の 413」が、3 回目の 413 と読め、3 回の規則と食い違う
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/desktop-collection/spec.md・specs/device-collection/spec.md・tasks.md
- 根拠: desktop:134-136「その記録 1 件だけの束が 413 で断られた後、送信の契機を 2 回迎える」→「2 回の契機の要求は、どちらもその記録 1 件だけを載せる」「**2 回目の 413 の後も**、その記録に送らない印は付かず」（device:105-109 も同じ）。送り先はその記録を載せた要求に 413 を返すので、413 は最初の 1 回と 2 つの契機で合わせて 3 回になり、2 つ目の契機の 413 の後には規則（desktop:58）どおり印が付く。「2 回目の 413」を通しの 2 回目と読めば真、「2 回目の契機の 413」と読めば偽。tasks.md:189 の試験の書き方「2 契機の要求がどちらもその 1 件だけで、**2 回目の後も印が無く**」は後の読みに寄っていて、正しい実装で落ちる試験か、3 回目で印を付けない実装を書かせる
- kind: technical
- 提案: WHEN を「その記録 1 件だけの束が続けて 2 回 413 で断られ、次の送信の契機が来る」、THEN を「その契機の要求はその記録 1 件だけを載せる」「その時点でその記録に送らない印は付いていない」のように、413 の回数を通しで数えて書く（主張も 1 つずつに分ける）。tasks 11.1・11.2 の試験の書き方を合わせる。
- 処置: fixed specs/desktop-collection/spec.md —— （WHEN を「1 回目の 413 → 次の契機が 2 回目の 413 → その次の契機」、THEN を「2 回目と 3 回目の契機の要求がその 1 件だけ・2 回目の 413 の後も印なし」に書き直した。携帯も。tasks 11.1 の試験の書き方を合わせた）

## R28. 1 件だけの束に 413 以外の応答が返った・届かなかった次の契機に何を送るかを spec が言わず、Scenario 2 本がそれに依る（届かない回の扱いは design D16 にだけある）
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/desktop-collection/spec.md・specs/device-collection/spec.md・design.md
- 根拠: 「次の契機でその 1 件だけの束をもう一度送る」は 413 のときだけの文（desktop:57・device:48）。:59 / device:50 は数を 0 に戻す・変えないことだけを言い、次の束の中身を言わない。今の送信契約は半分の規則を「応答が来た次の 1 回だけに当て」る（docs/collector-contract.md:264）ので、500 の後は覚えた上限の 2 件以上の束に戻りうる。すると Scenario「1 件だけの束の 413 の間に別の応答が返ると、数え直す」（desktop:144-148・device:117-121）の「その後の 2 回の要求がまた 413」は 2 件以上の束になり、「続く 1 回の要求も 413 なら、送らない印が付く」は偽になる。届かない回は design.md:216「次の契機でも同じ 1 件だけの束を送る」が言うが、spec に無い（観測できる振る舞いが design にだけあり、archive で正典から落ちる）。Scenario「届かなかった回は、413 の数を変えない」（desktop:150-153・device:123-126）はこれに依る
- kind: technical
- 提案: 413 以外の応答の後と届かなかった後の次の契機の束を spec の SHALL に書く（例: 届かなければ同じ 1 件だけの束をもう一度送る。413 以外の応答なら今どおりの束に戻る / 同じ 1 件だけを送る、のどちらか）。その上で 2 本の Scenario の WHEN に「同じ 1 件だけの束の要求」と束の中身を明記する。
- 処置: fixed specs/desktop-collection/spec.md —— （Requirement に「印が付くか受理されるまで、次の契機もその 1 件だけの束を送る」を足し、500・届かない の Scenario 2 本の THEN に「その後の契機の要求もその 1 件だけ」を置いた。携帯も）

## R29. D16（仮）の「413 以外の応答で 0 に戻す」「起動し直しで 0 から」は、携帯で後ろの記録が 90 日の側に当たる道を残し、失わない側（数え直さない側）を取っていない。keeps の「90 日の側に当たる記録は増えない」も成り立たない
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md（D16）・provisional.jsonl:14
- 根拠:
  - design.md:220 の反転条件と provisional.jsonl:14 の cost「413 と別の応答が交互に返る送り先では印が付かず、後ろが流れない」。携帯では印の付いていない先頭と後ろの記録は台帳に載らず、積んでから 90 日で捨てられる（deep.md 第 3 回の前置き・Q3 の補足「1 件の詰まりで後ろの記録が携帯で 90 日を過ぎて捨てられるのを防ぎ」）。失う場合を「分かったら」の反転条件に回す形は、前の D15 が provisional-review で否とされた理由（provisional.jsonl:13「反転条件が失う場合を「見つかってから」に回している」）と同じ
  - design.md:217「数え直しで 90 日の側に当たる記録は増えない」は、台帳に載った（3 回に届いた）記録の話で、数がメモリだけのため 3 回に届く前に起動し直すと、まだ台帳に無い先頭と後ろは守られない。起動し直すたびに束の上限も 1 MiB に戻るので、1 件だけの束に落ちてから 3 回までに 10 契機前後（5 分ごと。`LocationFix.kt:17` の `SEND_INTERVAL_MS = 300_000`）かかる
  - 反対側（受理か未送信から無くなるまで 0 に戻さない＝通算）は、早めに印が付くだけで、印の記録は D17（仮）が 24 時間ごとに送り直し、捨てない（PC は未送信、携帯は台帳）。D17 がある今は、通算の側に失う場合が無い
- kind: technical
- 提案: D16 を失わない側（例: 同じ記録の 1 件だけの束の 413 を、受理されるか未送信から無くなるまで数え直さない。D17 で早まった印は 24 時間で送り直る）に替えるか、いまの側を残すなら失う道（交互の応答・3 回の前の起動し直し）を keeps / cost に正しく書いて、仮で進めず A として問う。D16 の Scenario（desktop:144-148・device:117-121）は選んだ側に合わせる。
- 処置: fixed D16 仮 —— （D16 を通算の側に替えた: 印が付くか受理されるまで同じ 1 件だけを送り、その間の 413 を通算で数え、413 以外の応答・届かない回で 0 に戻さない。Scenario を「間に別の応答が返っても、413 の数を保つ」に替え、provisional.jsonl の D16 の行（chosen・keeps・cost・source）を直した。起動し直しで数が消える場合の扱いは design D16 に、後ろが 90 日に当たる条件（15 分以内の起動し直しが 90 日続く）と反転条件として書き直した）

## R30. Requirement の本文だけが言っていて、Scenario が無いもの（D16・D17 の細部）
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/desktop-collection/spec.md・specs/device-collection/spec.md
- 根拠: (a) desktop:59・device:50「数をメモリだけに持つ」（起動し直したら 0 から数える。design.md:217）—— 2 回 413 の後に起動し直し、1 回の 413 では印が付かないことを言う Scenario が無い。(b) desktop:60・device:51「応答が来なければ次の契機でもう一度その 1 件だけを送る」（24 時間後の送り直しが届かなかった回）—— Scenario が無い。(c) 同じ文の「413 **かそのほかの応答**なら印を残して 24 時間を数え直し」—— 413 の側（desktop:167-171）だけで、500 などの側が無い
- kind: technical
- 提案: (b) と (c) を 1 本ずつ足す（例: 24 時間後の送り直しが網の失敗で届かず、次の契機の要求がその記録 1 件だけを載せる／24 時間後の送り直しに 500 が返り、24 時間に満たない契機でその記録を載せない）。(a) は R29 で数え方を決めた後に、選んだ側を言う Scenario を 1 本足す。
- 処置: fixed specs/desktop-collection/spec.md —— （Scenario を 3 本ずつ足した: 「24 時間後の送り直しが届かなければ、次の契機でもう一度その 1 件だけを送る」「24 時間後の送り直しに 413 と受理以外の応答が返っても、印を残す」「起動し直すと、1 件だけの束の 413 の数は 0 から数える」。携帯も。tasks 11.1・11.2 の試験・印・件数の下限（11 本）と Global Constraints の本数（83 本）を合わせた）

## R31. 録画の直し（整合の確認 K2）の検証が grep だけで、録画を走らせもコンパイルもしない。`flush()` の行数 4 以上は正しい書き方を落としうる
- 成果物: openspec/changes/ch34-collector-send-byte-limit/tasks.md（11.2）
- 根拠: tasks.md:218 の検証は scenarios.d の note の文と `grep -c "flush()" tools/recording/ch34/Ch34RecordingTest.kt` ≥ 4（今は 2）だけ。`Ch34RecordingTest.kt` は unit 試験にも `compileDebugAndroidTestKotlin` にも入らず（整合の確認 K2「録画は確認バッチの前にしか走らないので、CI では捕まらない」）、:89 の `assertEquals(…, 1, held.tooLargeCount)` が 3 回の 413 の後に正しく直ったかを 11.2 のどの検証も確かめない。`repeat(3) { held.flush() }` と書けば行数は 3 で落ち、`flush()` を 2 行足すだけなら印の確かめを直さなくても通る。録画を足した commit fa7732d は `scripts/record-run run HEAD --story CH34` rc=0 で確かめている
- kind: technical
- 提案: 11.2 に `scripts/record-run run HEAD --story CH34`（エミュレータが要るなら `> 物理:` か「確認バッチの前の録画で走る」と明記）か、少なくとも録画の Kotlin をコンパイルする検証を足し、`flush()` の行数の検査は外すか「1 回の 413 の後に `tooLargeCount` を 1 と確かめる行が無い」の形にする。
- 処置: fixed 11.2 —— （`flush()` の行数の検査を外し、録画の中の古い assert の文（「1 件の束の 413 で送らない印が付かない」）が残らないことの検査と、`scripts/quiet-run rec -- scripts/record-run run HEAD --story CH34` rc=0 の検証を足した）

## R32. 送信契約（整合の確認 C2）の検証が :268 の 1 文だけを見て、:267「65,536 バイトを超えるもの」と :264 の限定の無い「同じ束を 2 回続けて送らない」の残りを落とさない
- 成果物: openspec/changes/ch34-collector-send-byte-limit/tasks.md（11.1）
- 根拠: tasks.md:202 `! grep -nF "65,536 バイト以下の 1 件" docs/collector-contract.md && grep -Fq "続けて 3 回" … && grep -Fq "24 時間" …`。docs/collector-contract.md:267「1 件だけの束で断られた行のうち、本文が 65,536 バイトを超えるもの」と :264「同じ束を 2 回続けて送らない」（1 件だけの束を除かない）は C2 が直す対象に名指すが、どちらも検証に掛からず、3 つの語を足すだけで通る。「24 時間」は契約の別の所（読めない 200 の 24 時間など）に既にあれば常に真
- kind: technical
- 提案: `! grep -nF "65,536 バイトを超えるもの" docs/collector-contract.md` を足し、「2 件以上の束」と「24 時間ごと」のように今回の文に固有の語で確かめる。
- 処置: fixed 11.1 —— （契約の検証に「65,536 バイトを超えるもの」「同じ束を 2 回続けて送らない」が残らないことと、「24 時間ごとに 1 件だけで送り直す」があることを足した。本文の指示も「2 件以上の束は、断られた束と同じ束を続けて送らない」の字面にした）

## R33. D18（仮）の土台に、携帯の常駐の文言（D10・D13）が無い
- 成果物: openspec/changes/ch34-collector-send-byte-limit/provisional.jsonl:16
- 根拠: D18 の題は「大きすぎて送れません」（PC の通知。D7）と「送れない大きな記録」（携帯の常駐の通知。design.md:152・:172 の D10、D13（仮））の 2 つだが、rests_on は `["D15", "D7"]`。第 3 回 Q4 の upstream_miss の再発防止「同じ回で足した仮の決定どうしは、互いの keeps が相手に乗っていないかを rests_on で突き合わせる」に当たる。D13 が仮のまま変われば D18 の「確かめた文言の試験・録画もそのまま」の keeps が崩れる
- kind: technical
- 提案: D18 の rests_on に D10 と D13 を足す。
- 処置: fixed D18 仮 —— （provisional.jsonl の D18 の rests_on に D10・D13 を足した）

## R34. D14・D15 が決定になったので、review/code.md の R3・R5・R6 の処置「D14 仮」「D15 仮」と PR 本文の仮決めの一覧が古く、review_triage が R3 で FAIL する
- 成果物: openspec/changes/ch34-collector-send-byte-limit/review/code.md（この段では触れない）・docs/briefs/CH34-pr.md（同じ）
- 根拠: `review_triage.py` → `[FAIL] code.md R3: design.md の D14 に「仮」の印が無い`（design.md:187 の D14 は「（Q4。本人の答え。…）」になった）。code.md:163・:173 の処置「fixed D15 仮 —— … 本文が束の下限 65,536 バイトを超えるときだけにした」も、決定と反対の振る舞いを指す。docs/briefs/CH34-pr.md:19-20 は「D14（仮）」「D15（仮）. … 65,536 バイトを超えるときだけ」のまま
- kind: technical
- 提案: 呼び出し元が code.md の R3・R5・R6 の処置を「D14（Q4）」「D15（Q3）。Task 11 で 3 回の規則に替える」に付け直し、PR 本文は Task 11 の後に `scripts/pr_body.py` で組み直す（仮決めの一覧から D14・D15 を外し D16〜D18 を足す）。
- 処置: rejected: この段（下流で受けた答えを写す spec --answers）は review/code.md の処置と PR 本文に触れない決まり（.claude/skills/story-upstream/SKILL.md:477「処置（`fixed …` / `escalated …`）の書き直しも settle の仕事で、ここではしない」・:478「PR 本文（`docs/briefs/ST<NN>-pr.md`）は書かない（下流の最後の段の finish が組み直す）」）。D14・D15 の仮の印は本人の答え（Q3・Q4）で外れたのが正しく、design の見出しには戻さない。code.md R3・R5・R6 の処置と CH34-pr.md の仮決めの一覧は、Task 11 の後の settle と finish が付け直す

## 観点 1: deep の決定が正典に写っているか
R26 のほかは該当なし（確かめた範囲: Q3 の答え「同じ 1 件が続けて 3 回 413 なら、大きさに関わらず印」→ design D15（design.md:200-211。逐語の補足・覆した前の仮・FR-8 ★ 2026-12-07）、spec の SHALL（desktop:56-58・device:47-49）と Scenario（3 回で印・2 回までは印なし・どの要求にも 413 でも捨てない）、数値 3 は Scenario にある。「当初案を覆したもの」の前の D15 の Scenario「小さな記録 1 件だけの束が 413 になっても、送らない印を付けない」は 2 か所とも消え、SHALL にも 65,536 の印の条件は残らない。Q4 の答え「その 1 件だけを送る」→ design D14（:187-198。土台に D15（Q3）、反転条件は A で問い直す形）、spec desktop:54・device:45 の「ただし…その 1 件だけの束にする」と Scenario desktop:127-130・device:100-103 はそのまま。Q1 は review/answers.md のとおり崩れていない。要件へ戻すもの（FR-8 ★ 2026-12-07）は docs/requirements.md:199-200 に入っている）

## 観点 3: 置き場の誤り
R28 のほかは該当なし（確かめた範囲: D16・D17・D18 の観測できる振る舞い —— 413 以外の応答で 0・届かない回は数を変えない・メモリだけ・24 時間後に 1 件だけ・その契機の要求はそれだけ・受理で取り除く・413 / そのほかで 24 時間を数え直す・上限を超える側は送り直さない —— は spec の SHALL にある。届かない回の次の束だけが design にある（R28）。spec の新しい文に関数名・crate 名・列名は無い（`too_large` などは tasks と design だけ）。proposal の Capabilities と specs のディレクトリ、CH34.md の capability は変わらず一致）

## 観点 4: tasks が検証を持つか
R31・R32 のほかは該当なし（確かめた範囲: 11.1 は `ch34_single413_` の本数 9 以上（8 つの場面と 100,000 バイト）・`ch34_too_large_` の 11 以上（今 17 本。1 本消しても足りる）・全体の `cargo test`・契約の grep、11.2 は `Ch34Single413Test` の testcase 9 以上・全体の unit・detekt・`check_scenarios.py` rc=0。1 回の 413 で印を作る既存の CH34 の試験は、全体の試験が落ちるので直し忘れが残らない。Global Constraints の Scenario の数 77 本は ADDED desktop 37・device 37 と MODIFIED で足した 1・record-envelope 2 に合う。整合の確認の受け方: C1 は CH34.md の完了の判定 3・6 に入った。C2 は 11.1 が契約の :264・:267-268 を名指す（検証は R32）。C3 は D17（仮）・D18（仮）で受けた。C5 は spec・design・tasks の該当箇所が直り、go.json:177・:179 の Scenario 名は今もある Scenario で古くない。K1 は 11.1・11.2 が条件の除去・数・逆を固定した試験の削除を名指す（Scenario の隙は R26）。K2 は 11.2 が録画の 3 か所を名指す（検証は R31））

## 観点 5: change の文書（docs/changes/CH34.md）
該当なし（確かめた範囲: 完了の判定 3 は「2 件以上の束は同じ束を 2 回続けて送らない・1 件だけの束は続けて 3 回で（大きさに依らず）印・24 時間ごとに送り直す」になり、spec の SHALL と合う。判定 6 も携帯に同じ。依頼の逐語 :25 の「同じ束を 2 回続けて送らない」は書き換えていない。壊してはいけないものの携帯の行は FR-8 ★ 2026-12-07 の定義に揃った。D17 の 24 時間の送り直しは依頼の (c) を越えるが、deep.md 第 3 回 Q3 の読みが「印をいつ外して送り直すか」を spec の段に預けている）

## 観点 6: 答えが写ったか
結果は review/answers.md。Q1・Q3・Q4 は写った。答え以外の変更は D16（仮）・D17（仮）・D18（仮）で、どれも deep.md 第 3 回 Q3 の読みが spec の段に預けた範囲（「続けて」の数え方・印をいつ外して送り直すか・知らせの語）。P の条件は D17・D18 は満たし、D16 は R29（失わない側を取っていない）。

観点 7: 該当なし（spec_overlap.py candidates が 0 件）

## 観点 8: 文
該当なし（確かめた範囲: `python3 scripts/wording.py` の当たりは desktop:295-355 の「の口」7 件で、どれも MODIFIED で写した既存の正典の文。今回書いた Requirement・Scenario・D14〜D18 の文に、日常語への言い換えやハーネスの内部の呼び名は無い。「網の失敗」は正典が使う語（`openspec/specs/` に「網」が 40 か所以上）に合わせている）


---

# spec-review（R26〜R34 の処置の後。2026-12-07）

機械の検査（処置の後）: `openspec validate --strict` valid。`check_chain.py` OK（warn は FR-109）。`check_scenarios.py` FAIL 担保なし 22 件（Task 11 が未実装。前の 16 本と R30 で足した 3 本 × 2）。`review_triage.py` は前と同じ 16 件（code.md の (b) 15 件と R3。R34 は rejected）。`spec_overlap.py candidates` `[]`。`wording.py` の当たりは desktop:312-372 の MODIFIED の既存の文だけ。Global Constraints の 83 本は ADDED desktop 40・device 40・MODIFIED で足した 1・record-envelope 2 と合う。11.1・11.2 の下限 11 は 11 の場面（R26 の 100,000 バイトは「2 回までなら」の Scenario に入った）と合う。

直しの確かめ:
- R26: 「2 回までなら」の記録が 100,000 バイトになり、65,536 を超える側が 1 回・2 回で印を受けないことを言う。1 KB の「続けて 3 回で印」と合わせて閾値の両側がある。直った
- R27: WHEN が 413 を通しで数える形（1 回目の 413 → 次の契機が 2 回目 → その次の契機）になり、THEN「2 回目の 413 の後も印なし」は規則と食い違わない。tasks 11.1 の書き方も同じ。直った
- R28: SHALL（desktop:59・device:50）が「印が付くか受理されるまで、次の契機もその 1 件だけの束を送る」を言い、500・届かない の Scenario の THEN に「その後の契機の要求もその 1 件だけ」がある。直った
- R29: D16 が通算の側になり、provisional.jsonl:14 の chosen・keeps・cost も同じ。失う道（交互の応答）は消えた。起動し直しの道は R36、土台は R37
- R30: Scenario 3 本（24 時間後の送り直しが届かない・500・起動し直しで 0 から）が PC・携帯にあり、主張は 1 つか 2 つで観測できる。直った
- R31: 11.2 の検証が古い assert の文の不在と `scripts/record-run run HEAD --story CH34` になった。直った
- R32: 11.1 の検証が契約の :267・:264 の古い文の不在と「24 時間ごとに 1 件だけで送り直す」を見る。今の契約で 3 つの `! grep` はどれも当たる（直す前は落ちる）。直った
- R33: D18 の rests_on が D15・D7・D10・D13。直った
- R34: rejected の根拠（SKILL.md:477-478）を受ける。ただしその「- 処置:」の行は R34 の節でなく「## 観点 8」の後ろに置かれている（review/spec.md の前の節の末尾）。triage は今それで落ちていないが、R34 の節の中へ移すほうが読み違えない

## R35. 印を付ける条件の文が「続けて 3 回」のままで、D16 の通算（413・413・500・413 で印）と字面で食い違う
- 成果物: openspec/changes/ch34-collector-send-byte-limit/specs/desktop-collection/spec.md・specs/device-collection/spec.md
- 根拠: 印を付ける IF は desktop:58「IF 同じ 1 件だけの束が**続けて 3 回** 413 で断られる THEN … 送らない印を付け」・device:49 も同じ・Q1 の Requirement の IF device:180「同じ 1 件だけの束が続けて 3 回 413 になったか」。一方 desktop:57 / device:48 は「その記録の 413 の**数**が 3 回に届いていない」、:59 / :50 は「その間の 413 を**通算**で数える」、Scenario「1 件だけの束の 413 の間に別の応答が返っても、413 の数を保つ」（desktop:144-148）は 413・413・500・413 で印が付くと言う。「続けて」を 413 が途切れずに 3 回と読むと、この Scenario は IF に当たらず印の根拠が無い。design D16 は「「続けて」= その 1 件だけの束の要求の並び」と定めるが（design.md:215）、spec にその定義は無い。FR-8 ★ 2026-12-07 の語も「続けて 3 回」で、読みが spec の段に預けたのは数え方なので、spec がその読みを言わないと正典が二通りに読める
- kind: technical
- 提案: IF（desktop:58・device:49・device:180）を「1 件だけの束の 413 の数が 3 回に届く（数え方は下の文）」の形にするか、:59 / :50 に「この Requirement の「続けて」は、印が付くか受理されるまで同じ 1 件だけの束を送る間の並びをいい、間の 413 以外の応答・届かない回では途切れない」を足す。
- 処置: fixed specs/desktop-collection/spec.md —— （印を付ける IF を「1 件だけの束の 413 の数（上の通算）が 3 回に届く」にした。携帯の :49 と Q1 の Requirement の IF（「413 の数が通算で 3 回に届いたか」）も）

## R36. D16 の「後ろが 90 日の側に当たるのは 15 分以内の起動し直しが 90 日続くときだけ」と反転条件の「15 分」は、起動し直した後に 1 件だけの束へ落ちるまでの契機を数えていない
- 成果物: openspec/changes/ch34-collector-send-byte-limit/design.md（D16）
- 根拠: design.md:222-223「後ろが 90 日の側に当たるのは、3 回目の 413 の前に起動し直すこと（5 分ごとの契機で 15 分以内）が 90 日続くときだけ」「反転条件: 起動し直しが 15 分より短い間隔で繰り返される端末が見つかったら」。起動し直すと束の上限は 1 MiB に戻り（desktop:55・device:46「起動し直すまで保つ」）、先頭はほかの行と同じ束に詰められるので、1 件だけの束になるまで 2 件以上の束の 413 と半分を数回くり返す（例: 先頭 60,000 バイト・後ろが 1 KB の行なら 約 260 KB → 130 KB → 65 KB で 3 契機、その後に 1 件だけの束で 3 契機、合わせて 6 契機 ≈ 30 分。design D15 も「半分を繰り返して 1 件に落ちるまで 7 回前後の要求」と書く）。15〜30 分ほどの間隔で起動し直す端末では印が付かず後ろが流れないのに、反転条件に掛からない
- kind: technical
- 提案: 条件を「1 件だけの束に落ちるまでの契機と 3 回の合計（数十分）より短い間隔の起動し直し」に直し、反転条件の 15 分も同じ値（例: 1 時間）にする。
- 処置: fixed D16 仮 —— （起動し直しから 3 回目の 413 までを「半分を繰り返して 1 件の束に落ちるまで 7 回前後と 3 回で 10 契機前後・およそ 50 分」に直し、反転条件を「1 時間より短い間隔」にした。D15 の「1 件あたり 3 契機」も同じ勘定に直した）

## R37. D16 の keeps が D17 に乗っているのに、rests_on に D17 が無い
- 成果物: openspec/changes/ch34-collector-send-byte-limit/provisional.jsonl:14
- 根拠: D16 の keeps「早めに付いた印は D17 で 24 時間後に送り直す」・design.md:221「通算の側は … D17（仮）で 24 時間後に送り直すので失うものは無い」。rests_on は `["D15", "Q3", "D10"]`。D17 が否とされると、通算で早めに付いた印は起動し直すまで送られず、D16 の「失わない側」の理由が崩れる（第 3 回 Q4 の upstream_miss と同じ形）
- kind: technical
- 提案: D16 の rests_on に D17 を足す。

観点 6: review/answers.md を処置の後の spec-digest で取り直した。Q1・Q3・Q4 は写った。答え以外の変更は今も D16（仮）・D17（仮）・D18（仮）に依る（処置で足した文・Scenario・試験はどれもこの 3 つか Q3 の写し）。
- 処置: fixed D16 仮 —— （provisional.jsonl の D16 の rests_on に D17 を足した）


---

# spec-review（R35〜R37 の処置の後。2026-12-07）

機械の検査: `openspec validate --strict` valid・`check_chain.py` OK（warn は FR-109）・`check_scenarios.py` FAIL 担保なし 22 件（Task 11 が未実装。前と同じ）・`review_triage.py` 16 件（前と同じ。code.md の (b) 15 件と R3）・`spec_overlap.py candidates` `[]`。`docs/briefs/CH34-pr.md` と `review/code.md` は差分が無い。

直しの確かめ:
- R35: 印を付ける IF が desktop:58「1 件だけの束の 413 の数（上の通算）が 3 回に届く」・device:49 も同じ・Q1 の Requirement の IF device:180「413 の数が通算で 3 回に届いたか」になり、:59 / :50 の通算と Scenario「…別の応答が返っても、413 の数を保つ」に合う。残る「続けて 3 回」は Scenario の名前・WHEN（途切れない 3 回は通算 3 回の特別な場合で、食い違わない）・導出の段落・design D6 / D10 / D14 / D15（「続けて」は design D16 が定める）・proposal・CH34.md の要約で、どれも規則と反対のことを言わない。直った
- R36: D16 の勘定が「半分を繰り返して 1 件の束に落ちるまで 7 回前後と 3 回で 10 契機前後・およそ 50 分」、反転条件が「1 時間より短い間隔」になった（design.md:222-223）。D15 の「1 件あたり」（design.md:211）も同じ勘定。直った
- R37: provisional.jsonl の D16 の rests_on が D15・Q3・D10・D17。直った
- R34 の「- 処置:」の行は R34 の節の中（review/spec.md:373）に移り、「## 観点 8」の後ろには残っていない

新しい食い違い: 該当なし（確かめた範囲: R35〜R37 で変わった specs の 3 つの IF・design D15 / D16・provisional.jsonl:14 を、Scenario と tasks 11.1・11.2 の試験の書き方と突き合わせた）。

観点 6: review/answers.md を処置の後の spec-digest で取り直した。判定は前と同じ（Q1・Q3・Q4 は写った。答え以外の変更の決定は D16 D17 D18。どれも design の見出しに（仮）がある）。
