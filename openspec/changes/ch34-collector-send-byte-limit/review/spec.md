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
