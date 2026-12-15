# CH35 spec-review（第 1 回の深掘りは答え待ち。推奨で書いた版 `spec --draft`）

2026-12-05。書いた者の意図を知らずに、成果物どうしと正典・コードとの整合だけを見た。

## 機械の検査（先に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate ch35-surface-undelivered-records --strict` | valid（rc=0） |
| `python3 scripts/check_chain.py .` | chain: OK（warn 1 件: FR-109 の SHALL が 2 つ。CH35 とは関係しない） |
| `python3 scripts/check_scenarios.py . ch35-surface-undelivered-records` | FAIL（担保なし 68 件）。68 件は CH35 が新しく足した Scenario の数と同じ（ADDED 25＋MODIFIED に足した 10＋desktop 29＋device 4）で、実装前なので想定どおり。**ただし `見張りのタスクの登録は管理者の確認を求めない` は、実装しても FAIL のまま残る**（R1） |
| `python3 scripts/review_triage.py . ch35-surface-undelivered-records` | triage: OK（指摘 15 件 / 仮決め 1 件 / 要件へ戻すもの 0 件）。「要件へ戻すもの 0 件」は R10 |
| `python3 scripts/spec_overlap.py candidates . ch35-surface-undelivered-records` | `[]`（0 件） |
| `python3 scripts/wording.py <change>/specs/**/spec.md <change>/design.md` | 16 件（R19） |

MODIFIED の 2 つの Requirement（「途切れの判定は問い合わせの口から読める」「携帯と PC の収集アプリが途切れを OS の通知で知らせる」）は、正典の本文と機械で突き合わせた。差は CH35 が足した文と Scenario だけで、正典の文と Scenario は落ちていない。

---

## R1. 人間の確認待ちの 13.1 の Scenario の書き方では check_scenarios が拾えず、12.3 の `check_scenarios.py` rc=0 が必ず落ちる
- 成果物: openspec/changes/ch35-surface-undelivered-records/tasks.md
- 根拠: tasks.md:170 は `Scenario: \`見張りのタスクの登録は管理者の確認を求めない\``（バッククォートで囲む）。scripts/check_scenarios.py:39 の `MARK` はバッククォートも名前に含めて取り、:63 の `norm` は空白しか除かない。`human_waiting(tasks.md)` を実際に呼ぶと `{'`見張りのタスクの登録は管理者の確認を求めない`'}`（バッククォートつき）が返り、spec の名前と一致しない。機械の検査でもこの Scenario は `[wait]` ではなく `[FAIL] 担保の無い Scenario` に出ている。認識される例は openspec/changes/archive/2026-10-24-st13-scheduled-account-fetch/tasks.md:146 の `- Scenario: 数か月操作しなくても権限が剥がれない`（囲まない）
- kind: technical
- 提案: 13.1 の行を `- Scenario: 見張りのタスクの登録は管理者の確認を求めない`（バッククォートなし）に直し、`check_scenarios.py` がこれを `[wait]` で数えることを確かめる
- 処置: fixed 13.1 —— 印をバッククォートなしの `- Scenario: …` に直した

## R2. 依頼の本人の決定「重ねずに揃える」について、spec と問いの文は CH33 の測り方がまだ決まっていないのに「CH33 と同じ」と断定している。proposal 自身は CH33 の推奨が違うと書いている
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/desktop-collection/spec.md・specs/collection-coverage/spec.md・deep-questions.json・proposal.md
- 根拠: proposal.md:64「CH33 の深掘り Q6 の推奨は『最後にサーバに届いてから 24 時間』で、CH35 の Q2 が本人に示した『CH33 と同じ最も古い未送信を積んでから』と合わない。差し戻さず、`docs/handoff/CH33.md` に書く」。一方で、desktop spec.md:18 は「携帯の未送信の通知（CH33）と同じ測り方に揃える」、collection-coverage spec.md:63 は「端末の数え方（携帯の未送信の通知 CH33・PC の送れない通知）と同じ『最も古い未送信を積んでから』に揃える」と書き、deep-questions.json:85（Q2 の points）も「CH33 と同じ『最も古い未送信を積んでから』に揃える」と本人に示している。origin の CH33 の依頼（`git show origin/docs/ch33-upstream:docs/changes/CH33.md` の :28）は「最も古い未送信が 24 時間を超えたら」で Q2 の文と合うが、CH33 の深掘りはまだ答え待ちで、その推奨は proposal.md:64 のとおり違う側にある。依頼の本人の決定（docs/changes/CH35.md:20）は「携帯の未送信の知らせは CH33 が持つので、重ねずに揃える」。（補足: 同じ機械の CH33 の作業場所 `ashiato2-up-ch33` には未 push の commit `1f852ae2c` があり、その deep.md:33 の Q6 の推奨も「最後にサーバへ届いた時から 24 時間」。origin の `docs/ch33-upstream` にはまだ無い）。また `docs/handoff/CH33.md` はまだ無く、tasks 12.2（下流の最後）で作る。CH33 は今まさに上流にいるので、下流で書いた申し送りは CH33 の spec に間に合わない
- kind: conflict
- 提案: Q2 の points と spec の 2 か所の理由の文から「CH33 と同じ」を外し、「CH33 は最後に届いてからで測る案を推奨している。どちらに揃えるか」を本人に見せる（測り方を揃えるかは本人の決定「揃える」の幅の問題）。申し送り `docs/handoff/CH33.md`（D12 の「携帯は自分の `not_sending` を外す」と測り方の違い）は上流のうちに置く
- 処置: fixed D6 仮 —— specs の desktop-collection・collection-coverage と deep-questions.json Q2 から「CH33 と同じ」を外し、CH33 の深掘りの推奨が違い決まっていないと書いた。申し送り docs/handoff/CH33.md は上流のうちに置いた。D6 に CH33 の答えでの反転条件を足した

## R3. Q5 の問いの文が、spec と逆のこと（送信契約の版を上げる・インストーラが見張りを登録する）を本人に見せている。「上の範囲で進める」と答えると、spec と逆の範囲に合意したことになる
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json
- 根拠: deep-questions.json:171（Q5 の points）「変える: …、送信契約の版、…」と :177（context）「生存信号に欄を足すと、古いサーバは知らない欄として断るので、送信契約の版を上げる（扱いは spec で仮の決定にする）」「インストーラが見張りを登録する仕事」。context は版を spec の仮の決定に任せているが、points は「変える」に版を挙げたまま。spec は逆で、desktop spec.md:107・device spec.md:10「送信契約の版を変えない」、collection-coverage spec.md:8、design D3（仮）、docs/changes/CH35.md の「壊してはいけないもの」（版は 1 のまま）。見張りの登録も、インストーラではなく PC の収集アプリの `--install-autostart`・`setup`・更新（desktop spec.md:133、design D8）。proposal.md:41 は食い違いを自分で書いているが、本人に見せる問いの文は直っていない
- kind: technical
- 提案: 答えを受ける前に Q5 の points・context を spec に合わせる（「値は生存信号の原文の中に載せ、版は上げない（仮）」「PC の収集アプリが自動起動を仕込むときに見張りを登録する」）。そうでなければ、答えを受けた段が D3 を本人の答えと食い違う決定として扱う
- 処置: fixed deep-questions.json —— Q5 の points と context を spec に合わせた（原文の中に載せ版は上げない・PC の収集アプリが自動起動を仕込むときに見張りを登録する）

## R4. 正典の「取得できる状態の生存信号があれば記録が無くても途切れにならない」が条件なしで残り、ADDED の「生存信号が新しくても…送れていなければ途切れになる」と字面で矛盾する
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/collection-coverage/spec.md
- 根拠: 正典 openspec/specs/collection-coverage/spec.md:1318 の Scenario（WHEN 写真の最後の記録が 10 日前で、取得できる状態の生存信号が 1 時間前 → THEN 途切れにならない）は、未送信の値に触れていない。その Requirement「途切れは最後に生きていた時刻から想定間隔の 3 倍で判定する」は delta で MODIFIED されていない。CH35 の ADDED spec.md:67-70 は「取得できる状態の生存信号が 1 時間前に届き…最も古い未送信が 18 時間 1 分前 → not_sending の途切れ」。archive の後の正典には、生存信号が 1 時間前に届いたときの結論が違う 2 本が条件の書き分けなしで並ぶ。CH35 の spec.md:84 は「未送信の値を持たない」と条件を付けているが、正典の Scenario はそうなっていない（deep-review R12 が指した書き換え）
- kind: conflict
- 提案: 「途切れは最後に生きていた時刻から想定間隔の 3 倍で判定する」を MODIFIED に入れ、該当する Scenario の WHEN に「未送信の値を持たない（または 0 件の）」を足す。本文には「送れていないソースは別の Requirement で途切れになる」を 1 文で書く
- 処置: fixed D4 仮 —— specs/collection-coverage の「途切れは最後に生きていた時刻から想定間隔の 3 倍で判定する」を MODIFIED に入れ、送れていないソースは別の Requirement で途切れになると 1 文足し、該当 Scenario の WHEN に「未送信の値を持たない」を足した。D4 に書き分けを足した

## R5. 生存信号の行に 2 列を足すと書き出し（export）の分類が無い列になり、書き出しが止まる。何を出すかを spec が決めていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/proposal.md・tasks.md（Task 2）
- 根拠: crates/server/src/export.rs:914-「`Include` の表で出すとも出さないとも決まっていない列を返す」（`unclassified`）と :1233 の `FailKind::UnclassifiedTable`。生存信号の表は :634-640 で `Include`（`excluded_columns: attempts, successes, raw, content_hash`、`columns: HEARTBEAT_COLUMNS`）。:366- の `HEARTBEAT_COLUMNS` は列を名指しで並べる。tasks 2.1 は `core.heartbeat` に `unsent_records`・`unsent_oldest_enqueued_at` を足すが、`export.rs` にも data-durability にも触れない。正典 openspec/specs/data-durability/spec.md:154-「書き出しは記録を全列・原文のまま…」は生存信号を出すと決め、原文を出さない理由を「取得の回数」に置いている（:167）。新しい 2 列を出すか出さないかは書き出しの中身（観測できる振る舞い）なのに、どこにも決まっていない。前例は ST51 の `collector_version`（書き出しの列に足し、説明書に意味を書いた。export.rs:379-382）
- kind: technical
- 提案: 2 列を書き出しに出すか（出すなら説明書の意味）を決め、`data-durability` の delta か、collection-coverage の Requirement に 1 文と Scenario を置く。Task 2 に `export.rs` の `HEARTBEAT_COLUMNS`（または `excluded_columns`）と書き出しの試験（`export_view_columns_` など）を足す。proposal の Capabilities と Impact にも足す
- 処置: fixed 2.2 —— specs/collection-coverage に書き出しへ 2 列を説明つきで含める文と Scenario、design D2・proposal の Impact、tasks 2.2（`export.rs` の `HEARTBEAT_COLUMNS`・`ch35_export_`）

## R6. 件数だけが読めて時刻が無い行の扱いが、design の中でも spec とも食い違い、サーバの判定での扱いも決まっていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/collection-coverage/spec.md・design.md
- 根拠: design.md:51 は「読めない（…型が違う・負・時刻が読めない）なら両方 NULL」と書いた直後に「件数が読めて時刻が読めないなら、件数だけ入れる」と書き、1 行の中で食い違っている。spec.md:6 は「件数が 0 以上の整数でない・時刻が読めないとき、**その値を**『分からない』として残し」で、どちらとも読める。tasks 2.1 は「時刻が読めない → 分からない」。spec.md:30 の唯一の Scenario は件数も時刻も壊すので、どちらの実装でも通る。さらに PC は控えの無い行だけなら**件数だけ**を載せる（desktop spec.md:104・:120-124）ので、サーバには「件数 2・時刻なし」の行が普通に来る。判定の spec.md:54 は「未送信が『分からない』か 0 件のソース」を今までどおりとするが、「件数 > 0・時刻なし」はどちらにも当たらない
- kind: technical
- 提案: 件数と時刻を別々に読む（片方が読めなくても他方は残す）かどうかを spec の本文で 1 つに決め、design.md:51 を合わせる。「件数が読めて時刻が読めない」と「件数 > 0 で時刻を持たない」の Scenario を 1 本ずつ足し、判定の Requirement に「時刻が無いソースは今までどおり」と書く
- 処置: fixed D2 仮 —— specs/collection-coverage を「件数と時刻を別々に読む。判定は時刻だけを使い、時刻が分からない・無いソースは件数に依らず今までどおり」にし、Scenario 2 本を足した

## R7. 書き換えを拒む表に入る値が「真の積んだ時刻か分からないだけ」という仮の決定 D2 の根拠が、携帯の 30 日の頭打ち・PC の未来の切り詰めと合わない
- 成果物: openspec/changes/ch35-surface-undelivered-records/design.md・provisional.jsonl・specs/device-collection/spec.md
- 根拠: provisional.jsonl の D2 の `keeps`「行に残る値は真の積んだ時刻か『分からない』だけになり、判定の閾値を後から変えても同じ値で計算し直せる」。一方 design D14（design.md:176）は「`AgeClock` が 30 日で頭打ちになるので、30 日より古い未送信は 30 日前として載る」、desktop spec.md:105 は「積んだ時刻がいまより後の行は、いまの時刻として載せる」。どちらも行に入った後は真の値と見分けられない。device spec.md:5-6 は 30 日の頭打ちに触れていない
- kind: technical
- 提案: 頭打ち・切り詰めを spec の本文に書き（device の Requirement に「30 日より古いものは 30 日前として載る」）、D2 の `keeps` を事実に合わせる。見分ける必要があるなら、頭打ちの時は時刻を載せない（件数だけ）か、原文に印の鍵を足す（D2 の反転条件と同じ足し方）
- 処置: fixed D2 仮 —— specs/device-collection に 30 日の頭打ちを本文と Scenario で書き、provisional.jsonl の D2 の keeps を決まった寄せ方つきに直した（判定の閾値は最大 3 日なので結論は変わらない）

## R8. 「送れていない」で始まった途切れの台帳の行に、どの時刻を「最後に生きていた時刻」として残すかが決まっていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/collection-coverage/spec.md
- 根拠: 正典の「途切れと戻りと届けたことは追記のみの台帳に残る」（openspec/specs/collection-coverage/spec.md:1555）は、始まりの行に「最後に生きていた時刻と判定した時刻」を残す。CH35 はこの Requirement を変えず（design D1「台帳の表・`judge_and_record` の…書き方は変えない」）、口の応答だけ「送れていないの 1 件は最後に生きていた時刻の欄に最も古い未送信を積んだ時刻を返す」（spec.md:195）とした。台帳の行は書き換えられないので、ここで入った値は後から直せない。理由が `not_sending` → `stopped` に変わると、口が返す時刻は変わるが台帳の始まりの行は最初の値のまま
- kind: technical
- 提案: 台帳の始まりの行に入る時刻を spec の本文に書き（例: 口が返した時刻と同じ＝最も古い未送信の時刻）、Scenario 1 本で固定する。理由の変わり目で台帳の時刻と応答の時刻がずれることも 1 文で書く
- 処置: fixed D5 仮 —— specs/collection-coverage に、台帳の始まりの行へ口が返すのと同じ最も古い未送信の時刻を残す文と Scenario を足した

## R9. 「積んだ時刻が発信時刻より後なら発信時刻で数える」の Scenario は、未来の値を無視する実装でも、いまに切り詰める実装でも通る
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/collection-coverage/spec.md
- 根拠: spec.md:97-100 は「1 時間前の生存信号が 1 年後に積んだと示す → 途切れにならない」。発信時刻（1 時間前）で数えても、値を「分からない」と捨てても、いまで数えても、どれも 18 時間に届かないので同じ結論になる。本文 spec.md:51 の「発信時刻で数える」を区別できない
- kind: technical
- 提案: 区別できる形にする。例: ウィンドウの最後の記録が 1 時間前（止まっていない）で、発信時刻が最も新しい生存信号が 19 時間前に発信され、最も古い未送信を 1 年後と示す → 発信時刻で数えると 19 時間で `not_sending`、捨てると途切れにならない
- 処置: fixed 3.1 —— specs/collection-coverage の Scenario を、発信時刻 19 時間前・積んだ時刻 1 年後で not_sending になる形に直した

## R10. FR-35 の本文の改訂が、proposal と CH35.md の散文にだけあり、機械の検査に掛からない
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep.md・proposal.md
- 根拠: proposal.md:62「要件へ戻すもの: FR-35。見張りを通知元に足す・送れていないソースを途切れに含める」、docs/changes/CH35.md の archive の判定「答えを受けた段が FR-35 の本文を ★ で改訂している」。docs/requirements.md:448-458 の FR-35 は今も「最後の記録または最後の生存信号から」「通知は携帯と PC の両方の収集アプリが」。scripts/review_triage.py:669-682 が ★ を検査するのは deep.md の「要件へ戻すもの」を名乗る節だけで、deep.md にその節は無い（triage は「要件へ戻すもの 0 件」）。答えを受けた段が FR-35 を書き忘れても、どの検査も落ちない
- kind: technical
- 提案: 答えを受けた段（record）が deep.md に `## 要件へ戻すもの` を置き FR-35 を挙げることを、tasks の Global Constraints か CH35.md に書いておく（その節があれば review_triage が ★ の無い FR-35 を FAIL にする）
- 処置: fixed proposal.md —— docs/changes/CH35.md の完了の判定にも、record が deep.md に `## 要件へ戻すもの` として FR-35 を挙げると書いた

## R11. 時計の向きの決まり（未来の時刻をどう数えるか）が Requirement の本文にだけあり、Scenario が無い
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/desktop-collection/spec.md・specs/device-collection/spec.md・specs/collection-coverage/spec.md
- 根拠: desktop spec.md:10「積んだ時刻がいまより後なら、いまの時刻として数える」（送れない通知）・:105「積んだ時刻がいまより後の行は、いまの時刻として載せる」（生存信号）・device spec.md:6「経過が負になるときは 0 として数える」・collection-coverage spec.md:50「発信時刻がいまより後の生存信号は受け取った時刻で並べる」。どれにも対応する Scenario が無い。Q2 の context（deep-questions.json）と deep-review R7 が「時計が戻る・進む」の族として推奨の細部にしたもの
- kind: technical
- 提案: 4 つに 1 本ずつ Scenario を足す（例: 控えの積んだ時刻が 2 日後の行だけが未送信の PC で 7 時間後に送る契機を回しても `unsent` は出ない／発信時刻が 1 年後の生存信号と 2 時間前の生存信号があるとき、判定に使うのは受け取った時刻で並べた新しい方）
- 処置: fixed 7.2 —— 未来の積んだ時刻（desktop 2 本）・発信時刻が未来の生存信号（collection-coverage）・経過が負（device）に 1 本ずつ Scenario を足し、tasks 6.1・7.2・3.2・10.1 で名指しした

## R12. 見張り・帯・登録の失敗の本文に、Scenario の無い主張がまとまってある。見張りの「動いている」の 10 分の境目も固定されていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/desktop-collection/spec.md・specs/collection-coverage/spec.md
- 根拠: 下の 6 か所の本文に、対応する Scenario が無いか、境目を区別できる Scenario が無い。
  - desktop spec.md:179「印のファイルが 10 分以内に書かれたか」—— Scenario は 2 分前（:193）と 3 時間前（:199）だけで、閾値が 2 時間の実装でも通る（tasks の Global Constraints は `WATCH_ALIVE_WITHIN = 10 分` を定数で固定すると書くが、Scenario が無いので check_scenarios には掛からない）
  - desktop spec.md:181「届いたら数えをやめ、その通知を消す」—— Scenario が無い。また見張りは収集アプリが動いている間は走らない（:179）ので、その間に届いたかは分からない。前に記録した「最初に届かなかった時刻」が残ったまま、収集アプリが止まった直後の 1 回目で 24 時間を超えたと数えうる。「続く」の数え方が決まっていない
  - desktop spec.md:183「送り先の確認を待っている PC では何も問い合わせない」—— Scenario は「設定の無い PC」（:227）だけ
  - desktop spec.md:137「タスクを登録できないとき、自動起動の仕込みは続け、理由の種別だけで窓とログに出す」—— Scenario が無い（tasks 9.2 は試験を置くが印の名前が無い）
  - collection-coverage spec.md:126「問い合わせに失敗する → 帯を出さない」・:127「帯に記録の中身を出さない」・:128「読み込んだときに 1 回だけ問い合わせる」—— Scenario が無い
  - collection-coverage spec.md:9「生存信号の冪等キーの作り方を変えない」—— Scenario が無い
- kind: technical
- 提案: 10 分の前後（9 分前は問い合わせない・11 分前は問い合わせる）、届いたら `watch-unreachable` が消える、収集アプリが動いていた間を挟んだときの数え方（数え直すか）、確認待ちの PC、登録の失敗、帯の失敗・中身・問い合わせの回数に Scenario を足す。冪等キーは原文の違う 2 件が 2 行になる Scenario で固定する
- 処置: fixed D8 仮 —— desktop に 10 分の前後・届いたら消える・収集アプリが動いていた間を挟むと数え直す（D8 に足した）・確認待ちの PC・登録の失敗、collection-coverage に帯の失敗・中身・問い合わせの回数・冪等キーの Scenario を足した

## R13. 1 つの Scenario に別の主張を束ねたものがある
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/desktop-collection/spec.md・specs/collection-coverage/spec.md
- 根拠: desktop spec.md:147-149「自動起動を仕込むと見張りのタスクが登録される」は THEN（タスクがある）と AND（走らせた見張りが台本と同じ置き場と端末識別子を使う）が別の振る舞い。前者は登録、後者は見張りの設定の読み方で、tasks 9.3 は両方を 1 本の Windows の試験に入れる。collection-coverage spec.md:185-187「本文の上限で断った要求が経路と大きさで残る」は 413 を返すこと、ログの行があること、行に本文も資格情報も無いことの 3 つ。desktop spec.md:201 は「受けた要求が 1 件だけ」と「通知が音つきで出る」の 2 つ
- kind: technical
- 提案: 登録と「見張りが同じ置き場と端末識別子を使う」を 2 本に分ける。413 の行は「行がある」と「行に本文・資格情報が無い」を分ける（413 を返すことは「本文の上限の値と 413 を変えない」の Scenario として別に置く）
- 処置: fixed 9.3 —— desktop の登録と「置き場・端末識別子」を 2 本に、collection-coverage の 413 のログを 3 本に分けた。desktop の「受けた要求が 1 件だけ」と「通知が音つきで出る」は、見張りが 1 回問い合わせて知らせるという 1 つの振る舞いの両面なので 1 本のまま

## R14. 観測できる振る舞いが design にだけある（保留の状態で出ている送れない通知・見張りの届かない通知の文面）
- 成果物: openspec/changes/ch35-surface-undelivered-records/design.md・specs/desktop-collection/spec.md
- 根拠: design D6 の表（design.md:96）「止める状態・401 → 何もしない（**出ている `unsent` も変えない**）」。spec.md:9 は「出さない」だけで、既に出ている `unsent` をどうするかを書いていない。D6 のとおりなら、`unsent` が出た後に 401 になると、`unsent` と既にある 401 の「サーバに断られています」が同時に出たままになる。これは spec.md:20 の「同じ状態を 2 通で知らせないため」と逆になる。また D11（design.md:152）の見張りの届かない通知は、題「サーバに届きません」・本文「<日時> から届いていません。記録が止まっていないか確かめてください」。spec.md:181 は「サーバに届きません。記録が止まっていないか確かめてください」で日時が無い。D9 の「理由の欄が無い（古いサーバ）なら帯は『途切れています』」（design.md:133）も、帯の Scenario が無い（通知の側には collection-coverage spec.md:429 がある）
- kind: technical
- 提案: 保留の状態に入ったときに出ている `unsent` を消すか残すかを spec の本文と Scenario で決める（2 通の重なりを避けるなら消す）。見張りの届かない通知の文面を spec と D11 で 1 つにする。帯の古いサーバの扱いに Scenario を 1 本足す
- 処置: fixed D6 仮 —— desktop に確認待ち・契約待ち・401 に入ると出ている `unsent` を黙って消す文と Scenario、D11 と spec の見張りの届かない通知の文面を 1 つに、collection-coverage に帯の古いサーバの Scenario を足した

## R15. 携帯の「未送信の記録の件数」から原本の欠けの報告を外していない
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/device-collection/spec.md
- 根拠: device spec.md:8 は「原本・生存信号・破棄の報告を数えない」。正典 openspec/specs/device-collection/spec.md:1923 は「原本の欠けの報告を、記録と同じ未送信の仕組みに乗せて再送し」、:1924「90 日・2 GB の上限で捨てない」。断られ続ける欠けの報告が残ると、それが最も古い未送信になって「送れていない」が誤って出うる（deep-review R10 の「意図して送らずに残す」の族）
- kind: technical
- 提案: 数えないものに原本の欠けの報告を足すか、数える理由を書く。Scenario を 1 本（欠けの報告だけが 3 日残る携帯の生存信号は `unsent_records` 0）
- 処置: fixed 10.1 —— specs/device-collection の数えないものに原本の欠けの報告を足し、Scenario を足した

## R16. 見張りの前提（確かさ 1）を確かめる Task の範囲がはっきりしない。premises の行も spec の形と合っていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/tasks.md・premises.md
- 根拠: premises.md:18 の確かめること (1)「登録した作業がログオン中の本人の画面に通知を出す」は、Task 1.2 では確かめない（ファイルを書くこと・窓を出さないことだけ）。9.3 の「印のファイルを古くして…見張りを走らせると Windows の通知の履歴に 1 件ある」も、タスク（`schtasks /Run` と `conhost.exe --headless`）から起こすのか、試験から実行ファイルを直接起こすのかを書いていない。直接起こすと前提 (1) は確かめられない。premises.md:12 の「設定の道具は管理者で走る」と (2)「インストーラを別の管理者で昇格させたときの登録先」（Windows Sandbox で確かめる）は、spec の登録の形（PC の収集アプリの `--install-autostart`・`setup`・更新。desktop spec.md:133）と前提がずれている。PC の収集アプリにはインストーラが無く（docs/audit/2026-11-15-st58-fr114-fr119-fr120-consistency.md:151）、`grep -rn -- --install-autostart crates/installer` は 0 件。ただし昇格した経路から収集アプリの `setup`・更新が起こされることが無いとまでは確かめていない。(2) を確かめる Task は tasks.md に無い（13.1 は昇格していない利用者だけ）
- kind: premise
- 提案: 9.3 の通知の確認は登録したタスクを `schtasks /Run` で起こす形にすると書く。premises.md の (2) と「管理者で走る」を、いまの登録の形に合わせて見直し、昇格した経路から登録が走りうるならそれを確かめる Task を足す（Q1 は失う側のある問いなので、前提の確かめは外さない）
- 処置: escalated —— 前提（確かさ 1）は Q1 の「確かめていないこと」で本人に返している（Q1 は答え待ちの A）。task の範囲は直した: tasks 9.3 の通知の確認を登録したタスクの `schtasks /Run` で起こす形にし、premises.md の登録の形を PC の収集アプリに合わせ、(2) 昇格した経路は確認バッチ 13.1 でタスクの持ち主を見る。Q1 の unknown の文も合わせた。deep.md の Q1 に R16 を書いた

## R17. tasks の検証で、本数を確かめていないもの・下限が低すぎて回帰の試験が消えても通るものがある
- 成果物: openspec/changes/ch35-surface-undelivered-records/tasks.md
- 根拠: 1.2（tasks.md:39）と 9.3（:128）は `cargo test … --test runtime_windows ch35_watch_probe_` / `ch35_watch_win_` の rc=0 だけ。絞り込みに当たる試験が 0 本でも rc=0 になる（.github/workflows/ci.yml:364 の「passed」の検査は全体の実行にしか効かない）。7.3（:107）は `st56_gate_` と `st50_` に `-ge 1`、12.3（:164）は `st56_` に `-ge 1`。関数名の grep（`grep -rhoE "fn st56_gate_[A-Za-z0-9_]*" crates/collector-windows/src | sort -u | wc -l`）の目安では `st56_gate_` 16、`st50_` 36、`st56_` 68、サーバの `st14_` 103（試験でない補助の関数を含みうる。12.3 の `st14_` の下限 78 とも合わない）
- kind: technical
- 提案: 1.2・9.3 に `-- --list` の本数（1.2 は 1 本以上、9.3 は 5 本以上）を足す。7.3・12.3 の下限を、いまの `cargo test … -- --list` で数えた本数に上げる（grep の数をそのまま写さない。補助の関数を数えると、凍結した検証が偽の赤になる）
- 処置: fixed 12.3 —— 1.2・9.3 に `-- --list` の本数を足し、7.3・12.3・8.1・6.1 の下限を 2026-12-08 に `cargo test … -- --list` で数えた本数に上げた（st56_gate_ 16・st50_ 36・st56_ 68・heartbeat 29・outage_ 20・サーバの st14_ 103）

## R18. 「壊してはいけないもの」の原本の口の上限（1 GiB）は、Scenario も試験の名指しも無い
- 成果物: docs/changes/CH35.md・openspec/changes/ch35-surface-undelivered-records/tasks.md
- 根拠: docs/changes/CH35.md の「壊してはいけないもの」に「本文の上限（2 MB・原本の口は 1 GiB）と、超えたときの 413」。design D10（design.md:142）は原本の口も新しい middleware を通すと書く。CH35 の Scenario は `/ingest` の 3 MB（collection-coverage spec.md:183）だけで、tasks 5.2 の「上限の値と答えが変わらないことも同じ試験で見る」は原本の口を名指ししていない
- kind: technical
- 提案: 5.2 に、原本の口の上限で断られることが変わらないことを見る既存の試験（または新しい 1 本）を名指しで足す
- 処置: fixed 5.2 —— 原本の口の 1 GiB を既存の `st09_up_put_` の試験（24 本）が変わらず通ることで固定する

## R19. 新しく書いた文に、一般的な技術用語を言い換えた語がある
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/collection-coverage/spec.md・specs/desktop-collection/spec.md・design.md
- 根拠: `scripts/wording.py` は 16 件。そのうち collection-coverage spec.md:194・:197・:209 の「口」は正典の本文を写したもの（Requirement 名に揃えた語）なので除く。新しく書いた文では、collection-coverage spec.md:132「最後の道」（手段）、design.md:12・:61・:64「配った印」（リリースのタグ）、design.md:117「合言葉」（パスワード）。網に掛からないものとして、design.md:43「JSON の物」（オブジェクト）、design.md:139「件数の箱」（カウンタ）・「手綱」（タスクのハンドル）。desktop spec.md:133・:136・:149 の「台本」（スクリプト）は正典の desktop-collection でも 12 回使われている語だが、wording.py の網には掛かる
- kind: technical
- 提案: 「最後の道」→「最後の手段」、「配った印」→「リリースのタグ」、「合言葉」→「パスワード」、「JSON の物」→「JSON のオブジェクト」、「件数の箱」→「カウンタ」、「手綱」→「ハンドル」。「台本」は正典に揃えるなら残し、「自動起動のスクリプト（.cmd）」と最初の 1 回だけ言い直す
- 処置: fixed design.md —— specs と design の語を直した（最後の手段・リリースのタグ・パスワード・JSON のオブジェクト・カウンタ・ハンドル・スクリプト）


## R20. Scenario「送らない印の付いた記録だけが古くても、送れない通知は出ない」は、外す実装が無くても通る
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/desktop-collection/spec.md
- 根拠: desktop spec.md:111-115 の GIVEN は「1 件で本文の上限を超えるので送らない印の付いた記録 1 件だけ」。正典の CH34（openspec/specs/desktop-collection/spec.md:1477-1478）はこの記録を送らず、24 時間後の送り直しもしない。そのためこの契機では記録の送信が 1 回も起きず、同じ Requirement の「起動し直した後や PC を起こした後は、記録の送信を 1 回試すまで札 `unsent` の通知を出さない」（spec.md:12）だけで通知が出ない。最も古い未送信から印の記録を外す実装（D16）が無くても THEN が真になる（`spec --answers Q6` の確かめ）
- kind: technical
- 提案: GIVEN に「この起動で記録の送信を試し終えた後」を足す（例: 1 時間前に積んだ記録 1 件が送り先に受け付けられた後）。そうすれば、印の記録を時刻に入れる実装だけが赤になる

- 処置: fixed 7.2 —— desktop-collection の Scenario の GIVEN に 1 時間前に積んだ記録を足し、それが受け付けられた後（この起動で送りを試した後）の契機で通知が無いことを見る形にした
## R21. 「印の記録 1 件だけを送り直した要求の答えを、理由にも『試した』にも数えない」を確かめる Scenario が無い
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/desktop-collection/spec.md・tasks.md
- 根拠: desktop spec.md:13 の THE SYSTEM SHALL（D17（仮）、design.md:211）を言う `#### Scenario:` は無い（spec.md:111-127 の 3 本はどれも、最も古い未送信から外すことだけを見る）。tasks 7.2（tasks.md:108）は本文で求めているが、名指しする Scenario も本数の下限も無く、試験が 0 本でも 7.2 は通る
- kind: technical
- 提案: 1 本足す。例: 24 時間後に 413 で送らない印の記録を 1 件だけ送り直して 413 が返り、ほかの記録（7 時間前に積んだもの）の直近の失敗が「届かない」のとき、札 `unsent` の理由は「サーバに届きません」のまま。あわせて 7.2 の名指しと下限（11 → 12）を直す

- 処置: fixed 7.2 —— Scenario「送らない印の付いた記録だけを送り直した答えは、送れない通知の理由にならない」を足し、7.2 で名指して下限を 12 にした。「試した」に数えない文は spec と D17 から外した（印は起動し直すと消えるので、印の記録だけの送り直しはその起動でほかの送りを試した後にしか起きず、確かめられる場合が無い）
## R22. 起動し直した後の PC の生存信号から「知らせて覚えている記録」を外すことを確かめる Scenario が無い
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/desktop-collection/spec.md・tasks.md
- 根拠: desktop spec.md:137 は生存信号の時刻から「『大きすぎて送れません』と知らせて覚えている記録」も外すと言うが、生存信号の Scenario（spec.md:166-176）は 2 本とも「送らない印の付いた記録」だけで、起動し直して印が消えた後の場合を持たない。起動し直した後の場合を確かめるのは送れない通知の Scenario（spec.md:123-127）だけ。生存信号の時刻は書き換えを拒む表に入るので（provisional.jsonl の D17 の question）、ここが誤るとこの change で後から直せない値が残る。tasks 6.1（tasks.md:97）は `withheld` を和にすると書くが、それを名指す Scenario が無い
- kind: technical
- 提案: 1 本足す。例: 「大きすぎて送れません」と知らせた 2026-11-28T00:00:00Z の記録 1 件と 2026-12-01T03:00:00Z の 2 件があるまま起動し直した PC で、ウィンドウの生存信号を作ると、原文は `unsent_records` 3 と `unsent_oldest_enqueued_at` 2026-12-01T03:00:00Z を持つ。6.1 の名指しと下限（6 → 7）を直す

- 処置: fixed 6.1 —— Scenario「起動し直した後も、大きすぎて送れないと知らせた記録は PC の生存信号の時刻に入らない」を足し、6.1 で名指して下限を 7 にした
## R23. tasks の Global Constraints に、第 1 回が「答え待ち」のままの文が残っている
- 成果物: openspec/changes/ch35-surface-undelivered-records/tasks.md
- 根拠: tasks.md:3 の読む順は今回「第 1 回は推奨で書き、全問が推奨と同じ」に直した（deep-answers-1.txt も全問が推奨どおり）が、tasks.md:16 は「本人の決定（第 1 回は答え待ち。推奨で書いた。答えが違えば spec の段が直す）」のまま。同じファイルの中で第 1 回の状態が食い違う
- kind: technical
- 提案: tasks.md:16 の括弧を「第 1 回は本人の答えが全問推奨と同じ。Q6 は第 2 回の本人の答え」に揃える

- 処置: fixed tasks.md —— Global Constraints の括弧を「第 1 回は本人の答えが全問推奨と同じ。Q6 は第 2 回の本人の答え」に揃えた

## R24. 「試した」に数えない文を外した理由は起動し直しにしか当たらず、PC を起こした後には、印の記録の送り直しだけで「試した」になる
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/desktop-collection/spec.md・design.md
- 根拠: R21 の処置と design.md:211 は「印は起動し直すと消えるので、印の記録だけの送り直しは、その起動でほかの送りを試した後にしか起きない」を理由に、「試した」に数えない文を外した。ところが desktop spec.md:12 は「起動し直した後**や PC を起こした後**は、記録の送信を 1 回試すまで出さない」で、PC を眠らせて起こしても送る係のメモリ（送らない印）は残る。正典の CH34（openspec/specs/desktop-collection/spec.md:1477）は、印を付けてから 24 時間が経てば「次の契機でその記録 1 件だけの束を送り（その契機の要求はそれだけ）」。そのため 24 時間より長く眠った後、起こした最初の契機の送信は印の記録 1 件だけになる。これが「試した」に数えられると、ほかの記録を 1 度も送っていないのに、眠る前の失敗の理由（D6 の「前の失敗の理由を使う」）で札 `unsent` が音つきで出うる。spec.md:99「起こした直後は送りを試してから数える」（R11）が避けた場合と同じで、これを確かめる Scenario も無い。design D6 の止める状態（design.md:96「この起動で記録の送信を 1 度も試していない」）も、起こした後を言っていない
- kind: technical
- 提案: 「送らない印の付いた記録 1 件だけを送り直した要求は『記録の送信を試した』に数えない」を spec と D17 に戻し、Scenario を 1 本足す（例: 眠る前に接続を拒まれ、24 時間より長く眠って起こした PC で、最初の契機が印の記録 1 件だけを送り直したとき、札 `unsent` は出ない）。外したままにするなら、design.md:211 の理由を起こした後の場合も含めて書き直す

- 処置: fixed 7.2 —— 「試した」に数えない文を desktop-collection の Requirement と design D6・D17（仮）に戻し、理由を眠った後の場合で書き直した。Scenario「長く眠った後に印の記録だけを送り直しても、送りを試したことにしない」を足し、7.2 で名指して下限を 13 にした
---

観点 1: 本人の答えはまだ無い（第 1 回は答え待ち）。推奨の答え（Q1 見張りと帯・Q2 6 時間・Q3 理由つき・Q4 PC は外し携帯は外さない・Q5 範囲）は、どれも specs に Scenario で写っていた。数値（6 時間・24 時間ごと・想定間隔の 3 倍＝18 時間・見張りの 24 時間・1 時間ごと）は Scenario にある。食い違いは Q5 の版（R3）と、本人の決定「揃える」の読み方（R2）。見張りの 10 分は仮の細部で、R12 に挙げた。

観点 3 で指摘の出なかった確かめ: proposal の Capabilities・CH35.md の capability・specs のディレクトリは 3 つとも一致。specs に関数名・crate 名・列名は無い（`unsent_records` などは原文の鍵、`watch` は引数、`unsent` などは通知の札で、どれも外から見える名前）。

観点 4 で指摘の出なかった確かめ: Task の依存順（1 → 2 → 3 → 4 の材料 → 8・10 が読む、6 → 7、8 → 9）は前後していない。人間の確認待ち 13.1〜13.3 は `> 物理: device` を持つ。

観点 5（change）: CH35.md の「完了の判定」は空でなく、tasks の番号と Scenario の本数（68）に合っている。「壊してはいけないもの」は R18 の 1 件を除き Scenario か名指しの試験がある。依頼の範囲を越えるもの（見張り・帯）は Q1 に、測り方の変更（最後の成功 → 最も古い未送信）は Q2 にあり、deep に問いがある。

観点 6: 該当なし（`spec --draft`。`--answers` ではないので answers.md は書かない）。

観点 7: 該当なし（spec_overlap.py candidates が 0 件）。

---

# 第 3 回の答えの写しの確かめ（`spec --answers Q6,Q7`。2026-12-08）

書いた者の意図を知らずに、未 commit の差分（Q7 の写し）と commit 38cfd2319（D2・D17 の仮を外した）の後の仕様を、FR-35 の改訂後の本文・正典・コードと突き合わせた。

## 機械の検査（先に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate ch35-surface-undelivered-records --strict` | valid（rc=0） |
| `python3 scripts/check_chain.py .` | chain: OK（warn 1 件: FR-109 の SHALL が 2 つ。CH35 とは関係しない） |
| `python3 scripts/check_scenarios.py . ch35-surface-undelivered-records` | FAIL（担保なし 106 件＋人間の確認待ち 1 件＝107 件）。tasks.md:12 の「107 本」と合う。実装前なので想定どおり |
| `python3 scripts/review_triage.py . ch35-surface-undelivered-records` | triage: OK（指摘 39 件 / 仮決め 9 件 / 要件へ戻すもの 1 件） |
| `python3 scripts/spec_overlap.py candidates . ch35-surface-undelivered-records` | `[]`（0 件） |
| `python3 scripts/wording.py <change>/specs/**/spec.md <change>/design.md` | 4 件。この段で新しく書いた文に当たるのは design.md:226 の「断り」だけ（R31）。「の口」3 件は正典から引き継いだ文 |

## R25. 「止まっている」で始まった途切れが「送れていない」を挟んでまた「止まっている」に変わっても鳴らず、FR-35 の改訂後の本文の字面と食い違う
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/collection-coverage/spec.md
- 根拠: docs/requirements.md:470「同じ途切れの中で理由が『送れていない』から『止まっている』に変わったときは、もう 1 回だけ音を鳴らす」は、途切れが何から始まったかを限っていない。一方 spec.md:452 の WHEN は「理由『止まっている』ではまだ音を鳴らしていない途切れ」に限り、design.md:231 の次の覚え（`sounded_stopped` = いまの `stopped` ∪（前の `sounded_stopped` ∩ いまの識別子））では、止まっている（鳴る）→ 送れていない → 止まっている の途切れは最初の `stopped` で `sounded_stopped` に入ったまま残り、鳴り直さない。design.md:231 の「止まっている → 送れていない → 止まっている と行き来しても、鳴らし直すのは 1 回だけ」は、この順では鳴らし直しが 0 回になる。止まった PC の収集アプリを起こし直し、1 件ずつ断られた記録で「送れていない」が続くうちにもう一度止まる場合で、Q7 が避けた害（慣れた後に本当に止まっても鳴らない。deep.md 第 3 回 Q7 の kind）と同じことが起きる。これを決める Scenario は無い（spec.md:584 は「送れていない」で始まる順だけ）
- kind: technical
- 提案: どちらかに揃える。(a) FR-35 の字面に合わせ、覚えを「途切れごとに、送れていない → 止まっている で鳴らし直したか」にして、始まりの理由に依らず 1 回鳴らし直す。止まっている → 送れていない → 止まっている の Scenario を 1 本足す。(b) いまの決め方を残すなら、FR-35 の例外の文を「その途切れで『止まっている』の音をまだ鳴らしていなければ」に直す（要件の文が変わるので本人に返す）
- 処置: fixed D18 —— kind を conflict から technical に直した: 決め方は FR-35 の改訂後の本文（requirements.md:470。本人の Q7 の答え）が既に決めていて、仕様をその字面に合わせるだけで要件は変えない。覚えを `seen_not_sending`・`resounded` にし、始まりの理由に依らず `not_sending` → `stopped` で 1 回鳴らし直す。Scenario「止まっているで始まった途切れも送れていないを挟んで止まっているに戻ると 1 回鳴る」を足した

## R26. PC の収集アプリが自分のソースの「送れていない」を外すと覚えも消え、同じ途切れで見張りが何度も鳴らす
- 成果物: openspec/changes/ch35-surface-undelivered-records/design.md
- 根拠: 今の `decide`（crates/collector-windows/src/outage_notice.rs:80-99）は、一覧が空なら覚えを既定値に戻し、空でなければ `sounded` をいまの一覧の識別子に置き換える。spec.md:457 と D13 は外した後の一覧で決めるので、外した自分のソースの識別子は覚えから落ちる。D18（design.md:234）は「そのソースが `stopped` に変わると `sounded` に無い途切れとして鳴る（新しい決め方を足さなくても成り立つ）」と最初の 1 回だけを見ている。PC の収集アプリが落ちる → 見張りがウィンドウ `not_sending` で鳴らす → `stopped` で鳴らし直す（Q7）→ 収集アプリが戻る（生存信号は新しく、未送信は古いまま `not_sending`。外して覚えが消える）→ また落ちる → 見張りが同じ識別子で `not_sending` を鳴らし、`stopped` でまた鳴らす。同じ途切れの識別子（spec.md:73）で、落ちるたびに 2 回ずつ鳴る。FR-35（requirements.md:469-470「途切れ 1 回につき音は 1 回」「もう 1 回だけ」）、desktop-collection の spec.md:268「同じ端末識別子と覚えを使うので、収集アプリが戻っても鳴らした途切れで鳴り直さない」、collection-coverage の spec.md:584 の Scenario と食い違う。携帯は外さないので鳴らない（R25 の決め方のまま）。2 台で振る舞いが分かれる
- kind: technical
- 提案: 収集アプリの入口で、外した識別子のうち前の覚えにあったものは覚えに残す（次の `sounded` = 外した後の識別子 ∪（前の `sounded` ∩ 外した識別子）。`sounded_stopped` も同じ）。外した後が空で通知を消すときも、外した識別子の覚えは消さない。「見張りが鳴らした自分のソースの途切れは、収集アプリが外した後に見張りがまた受けても鳴らない」の Scenario を足し、8.2 で名指す。R25 の決め方を変えるならそれに合わせる
- 処置: fixed D18 —— 覚えは除く前の一覧で保ち、外した自分のソースの覚えを消さない。collection-coverage の覚えの文と、desktop-collection の Scenario「収集アプリが外した後も見張りは鳴らした自分のソースの途切れで鳴り直さない」・tasks 8.2・9.1

## R27. Q7 の Scenario は「端末」とウィンドウで書かれ、PC の収集アプリでは前提が作れないか THEN が偽になる。試験が `decide` を直に呼べば、実際の PC と違っても通る
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/collection-coverage/spec.md
- 根拠: spec.md:574・579・584・589 は「ウィンドウの途切れを理由 `not_sending` で受けて音を鳴らした端末」など、ウィンドウ（PC の自分のソース）で書かれている。PC の収集アプリは自分のソースの `not_sending` を外す（spec.md:457。Scenario「PC は自分のソースの送れていない途切れだけなら通知を出さない」）ので、PC の収集アプリの入口では「`not_sending` で鳴らした」が起きず、spec.md:579 の THEN「『送れていません』の文言に差し替わり」は、PC の収集アプリでは偽（ウィンドウは外され、一覧が空なら通知は消える）。tasks.md の 8.2 はこの 4 本を PC の `ch35_notice_` の試験に名指し、決め方を「収集アプリの入口と見張りの入口で同じ `decide`」と書くので、入口を通さずに `decide` を直に呼ぶ試験でも緑になる。一方、Q7 の元の場合（PC の収集アプリが本当に止まる）で PC 自身が鳴らし直すのは見張りの入口だけだが、見張りの側の Scenario（desktop-collection spec.md:258 からの Requirement）にも tasks の Task 9 にも、送れていない → 止まっている の Scenario は無い
- kind: technical
- 提案: 4 本の Scenario のソースを位置（どの端末も外さない）にするか、主語を「携帯の収集アプリ」「見張り」と書く。見張りがウィンドウを `not_sending` で鳴らし、`stopped` で鳴らし直す Scenario を desktop-collection の見張りの Requirement に 1 本足し、Task 9 で見張りの入口を通して名指す
- 処置: fixed 8.2 —— specs/collection-coverage/spec.md の Q7 の Scenario のソースを位置に。見張りの Scenario「見張りは送れていないから止まっているに変わった途切れでもう 1 回鳴らす」を desktop-collection に足し 9.1 で名指し。8.2 は収集アプリの入口を通す試験にした

## R28. 「前の版の途切れはどれも理由『止まっている』」は、Migration Plan の入れる順では成り立たない
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/collection-coverage/spec.md
- 根拠: spec.md:463 と design.md:233 は、`sounded_stopped` の無い覚えを `sounded` の写しとして読む理由を「前の版の途切れはどれも理由『止まっている』」とする。ところが design.md:264 はサーバを先に入れ、収集アプリは後から入れ替える。サーバと PC の収集アプリ（未送信の値を送る）が新しく、携帯がまだ前の版の間は、サーバが PC のウィンドウを `not_sending` で返し、前の版の携帯はそれを音つきで出して覚える。後から携帯を新しくすると、その途切れは「止まっている」で鳴らしたと読まれ、PC が本当に止まっても携帯は鳴らし直さない。CH35 の元の出来事（PC の記録が 413 で届かない。依頼の【確認】）が続いたまま入れ替えると、まさにこの順になる
- kind: technical
- 提案: 鍵の無い覚えを初めて読むときは、最初に受けた一覧で `sounded` のうちいま理由 `stopped` の識別子だけを `sounded_stopped` にする（いま `not_sending` のものは、後で `stopped` に変われば鳴らし直す）。この形にするなら Scenario「理由を覚える前の版の覚えで鳴らした途切れは更新後に鳴らない」に、`not_sending` で受けた場合の 1 本を足す。いまの読み方のままにするなら、spec.md:463 の括弧の理由を外し、D18 の代償に入れ替えの間の取りこぼしを書く
- 処置: fixed D18 —— 前の版の覚えは 2 つの集合を空として読む。Scenario「前の版で鳴らした送れていない途切れは止まっているに変わると鳴る」を足し、更新時点で既に止まっていた途切れの取りこぼしを D18 の代償に書いた

## R29. docs/changes/CH35.md の「完了の判定」が Q7 の後の本数と中身に合っていない
- 成果物: docs/changes/CH35.md
- 根拠: docs/changes/CH35.md:47「`check_scenarios.py` が 101 本の新しい印を見つける」。tasks.md:12 は 107 本で、`check_scenarios.py` も担保なし 106＋人間の確認待ち 1＝107 件を返す。「完了の判定」には Q6 の行（CH35.md:42）はあるが Q7（理由が変わったときの鳴らし直し。tasks 8.2・10.2）の行が無い。この段では「壊してはいけないもの」の音の行だけを直している
- kind: technical
- 提案: 101 を 107 に直し、「理由が『送れていない』から『止まっている』に変わると、携帯・PC・見張りでもう 1 回だけ音が鳴り、逆の向きと 2 回目以降は鳴らない（tasks 8.2・10.2。第 3 回の深掘り Q7）」の行を足す
- 処置: fixed tasks.md —— docs/changes/CH35.md の本数を 112 に、Q7 の完了の判定の行を足した

## R30. 携帯の「30 日で頭打ち」の文と Scenario が、38cfd2319 で直した D2・D14 と `AgeClock` に合わない
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/device-collection/spec.md
- 根拠: device-collection spec.md:6「経過の時計は 30 日で頭打ちになるので、30 日より古い未送信は 30 日前に積んだものとして載る」、Scenario spec.md:38「積んでから 40 日経った」→ THEN「2026-11-05T12:00:00Z（30 日前）」、tasks.md:142「`AgeClock` の 30 日の頭打ちはそのまま（30 日より古いものは 30 日前として載る）」。commit 38cfd2319 は design D14（design.md:187）を「起動をまたぐ 1 回の止まっていた間を 30 日まで数え…（経過の合計に上限は無い）」に、D2（design.md:55）を同じ向きに直したが、spec と tasks は直していない。`AgeClock.kt:86-87` も頭打ちにするのは起動をまたぐ 1 回の空白だけで、40 日続けて動いた携帯は 40 日前を載せる。このままだと Scenario を通すために経過を 30 日で切る実装になりうる。それは積んだ時刻でない値を書き換えを拒む表に入れることになり、仮でない D2 の「寄せるのは決まった規則の 2 つだけ」と食い違う（provisional-review.md:8 の指摘が spec に届いていない）
- kind: technical
- 提案: spec.md:6 の文を D14 と同じ中身（起動をまたぐ 1 回の空白を 30 日まで数える。合計には上限が無い）に直し、Scenario を「電源を切っていた 40 日を挟んだ携帯では、積んだ時刻が 30 日ぶん新しく載る」と「40 日続けて動いた携帯では 40 日前で載る」の形に分け、tasks 10.1 の括弧を合わせる
- 処置: fixed 10.1 —— specs/device-collection/spec.md の文を D14 に合わせ、Scenario を「40 日続けて動いた携帯の未送信は 40 日前として載る」「40 日止まっていた間は 30 日として数えて載る」に分け、tasks 10.1 を合わせた

## R31. design の新しい文に「断り」がある
- 成果物: openspec/changes/ch35-surface-undelivered-records/design.md
- 根拠: design.md:226「（`sender.rs` の 1 件ごとの断り）」（`python3 scripts/wording.py` が「断り」→ エラーレスポンス / 拒否 と挙げる。この段で足した D18 の文）
- kind: technical
- 提案: 「1 件ごとの拒否（4xx）」にする
- 処置: fixed D18 —— 「1 件ごとに拒否（4xx）された」に直した

---

観点 1: Q6（第 2 回）は、38cfd2319 の後も desktop-collection の 2 つの Requirement（spec.md:11・:149）と device-collection（spec.md:7）が「時刻に数えず、件数にだけ数える」と言い、Scenario（desktop :111・:137・:178・:184・:190、device :56・:62）が tasks 6.1・7.2・10.1 に名指されている。起動し直した後も通知の成否に依らず外す形（D17 の `withheld.json`）は、Q6 の答えを起動をまたいで守る側で、答えの外へは出ていない。Q7（第 3 回）は、Requirement の WHEN（collection-coverage spec.md:452-453）・覚えの文（:462-463）・Scenario 6 本（:574-602）・D18・D13 の表・tasks 8.2・10.2 にある。FR-35 は requirements.md:470 と :513-516 に ★ 2026-12-08 追加（理由の変わり目の音）で入っている。覆した D5 の「音は鳴り直さない」は、design・specs・tasks・CH35.md のどこにも残っていない（`grep 鳴り直` で確かめた）。Q7 に数値は無い。食い違いは、始まりの理由が違う順（R25）と PC の外し方（R26）。

観点 2: R27（主語とソースで真偽が変わる Scenario）・R30（いまの `AgeClock` では偽の THEN）。新しい 6 本の Scenario は、いずれも 1 本に 1 つの主張を持つ。

観点 3: 該当なし（確かめた範囲: この段で足した specs の文に関数名・crate 名・列名は無い。`sounded_stopped`・`NoticeState`・`outage-notice.json` は design の D18 にだけある。proposal・CH35.md・specs の capability は 3 つで一致）。

観点 4: 該当なし（確かめた範囲: 8.2・10.2 は `-- --list` / `<testcase ` の本数で 11 本・8 本の下限を持ち、8.1・10.2 の前の本数（5・3）に新しい本数（6・5）を足した数になっている。新しい 6 本の Scenario 名は tasks に一字一句ある。8.2 は Task 9（見張り）より前で、見張りが同じ `decide` を使う依存の順になっている。ただし 8.2 の試験の入口は R27）。

観点 5（change）: R29。「壊してはいけないもの」の音の行は Q7 の例外を書き、tasks の Global Constraints の本人の決定にも Q7 がある。依頼の範囲を越える変更は無い（Q7 は整合の確認 C1 から deep で本人に問うた）。

観点 6: answers.md に書いた。答え以外の変更として数えたのは D5（仮）の新しい反転条件だけ。D18 の「前の版の覚えの読み方」は、Q7 の効く先（deep.md 第 3 回「携帯・PC・見張りの通知の決め方（覚えに理由を持つ）」）を、FR-35 の「途切れ 1 回につき音は 1 回」を破らずに入れるのに要る写しとして数えた（中身の誤りは R28）。commit 38cfd2319 の D2・D17 の書き直しは、この段の差分ではないので answers.md の数えに入れていない（Q6 の写しとしては上の観点 1 のとおり答えの内にある。ただし D7（仮）の反転条件の差し替えと D2・D14 の `AgeClock` の書き直しは答えに無い中身で、後者は R30）。

観点 7: 該当なし（spec_overlap.py candidates が 0 件）。

観点 8: R31。

観点 9: 該当なし（`explain.md` が無い）。

---

# R25〜R31 の直しの確かめ（2026-12-08）

未 commit の差分（D18 の作り直し・collection-coverage / desktop-collection / device-collection・tasks 8.2・9.1・10.1・10.2・CH35.md）を見た。

## 機械の検査（先に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate ch35-surface-undelivered-records --strict` | valid（rc=0） |
| `python3 scripts/check_chain.py .` | chain: OK（warn 1 件: FR-109。CH35 とは関係しない） |
| `python3 scripts/check_scenarios.py . ch35-surface-undelivered-records` | FAIL（担保なし 111 件＋人間の確認待ち 1 件＝112 件）。tasks.md:12 と CH35.md の「112 本」と合う。実装前なので想定どおり。この段で足した 12 本の Scenario 名は、どれも tasks に一字一句ある |
| `python3 scripts/review_triage.py . ch35-surface-undelivered-records` | triage: OK（指摘 46 件 / 仮決め 9 件 / 要件へ戻すもの 1 件） |
| `python3 scripts/spec_overlap.py candidates . ch35-surface-undelivered-records` | `[]`（0 件） |
| `python3 scripts/wording.py <change>/specs/**/spec.md <change>/design.md` | 3 件（「の口」。正典から引き継いだ文）。R31 の「断り」は消えた |

R25〜R31 の直しは、それぞれの指摘を閉じている。D18 の新しい覚え（`sounded` / `seen_not_sending` / `resounded`。除く前の一覧で保つ）を、次の順で追って確かめた: 送れていない→止まっている（1 回鳴らし直す）、止まっている→送れていない→止まっている（1 回鳴らし直す。R25）、その後の行き来（鳴らない）、見張りが鳴らし直した後に収集アプリが外し、また落ちる（鳴らない。R26）、外した自分のソースが止まっているに変わる（`sounded` に無いので 1 回鳴り、`resounded` に入る）、前の版の覚え（止まっているのまま続けば鳴らず、送れていないを受けてから止まっているに変われば鳴る。R28）。どれも FR-35（requirements.md:469-470）の「途切れ 1 回につき 1 回、送れていない→止まっていたときにもう 1 回だけ」と合う。R25 の kind を technical に直したことに異論は無い（決め方は FR-35 の改訂後の本文が既に決めていて、仕様をその字面に合わせただけ）。

## R32. 携帯の経過の時計の文と Scenario が、30 日まで数える条件を「収集アプリが止まっていた間」と書くが、`AgeClock` が 30 日で切るのは端末の再起動をまたぐ間だけ
- 成果物: openspec/changes/ch35-surface-undelivered-records/specs/device-collection/spec.md
- 根拠: spec.md:6「経過の時計は、収集アプリが止まっていた 1 回の間（起動をまたぐ間）を 30 日まで数え、動いている間はそのまま数える」と、Scenario spec.md:44「40 日止まっていた間は 30 日として数えて載る」の GIVEN「積んだ直後に止まり、40 日後に起動し直した携帯の収集アプリ」。`AgeClock.kt` は、単調時計（`SystemClock.elapsedRealtime()`。AgeClock.kt:25）が戻らず起動の回数（`Settings.Global.BOOT_COUNT`。:28）が同じなら同じ起動として単調時計の差をそのまま数え（:74-83）、30 日で切るのは端末を起動し直した（起動の回数が変わった・単調時計が戻った）ときだけ（:84-87）。端末の電源は入ったまま収集アプリだけが 40 日止まっていた（OS に止められた・本人が止めた）なら 40 日と数えるので、この Scenario の THEN（30 日前の 2026-11-05T12:00:00Z）は偽になる。読み方で真偽が変わる Scenario で、試験の材料（起動の回数を変えるか）も決まらない
- kind: technical
- 提案: spec.md:6 を「端末を起動し直したとき（電源を切っていた間）を 1 回につき 30 日まで数え、同じ起動の間は収集アプリが止まっていても全部数える」に、Scenario の GIVEN を「積んだ直後に端末の電源を切り、40 日後に端末を起動した」に直す。同じ起動の間に収集アプリだけが止まっていた場合の Scenario（40 日前で載る）を足すかは任意。design D14 の「起動をまたぐ 1 回の止まっていた間」も同じ向きに直す
- 処置: fixed 10.1 —— device-collection の文と Scenario（名前を「電源を切っていた 40 日は 30 日として数えて載る」に）と GIVEN を端末の電源を切っていた間に直し、design D2・D14 の書き方と tasks 10.1 を合わせた

## R33. Task 8.1 の検証の行が消え、8.1 にコマンドと終了条件が無い
- 成果物: openspec/changes/ch35-surface-undelivered-records/tasks.md
- 根拠: tasks.md:118 の 8.1 は Scenario の行だけで、`検証:` の行が無い。HEAD の tasks.md では 8.1 が `cargo test … ch35_notice_ … -ge 5` と `outage_ … -ge 20` の検証を持っていたが、8.2 を足した差分（`git diff HEAD -- tasks.md` の Task 8 の節）がその行を消し、8.2 の検証（`-ge 13`）に置き換えた。8.1 は 8.2 より前に完了の印を付けるので、そのときに走らせるコマンドが無い（ST14 の回帰を見る `outage_ … -ge 20` も 8.2 にしか無い）
- kind: technical
- 提案: 8.1 に前の検証の行（`ch35_notice_` 5 本以上・`outage_` 20 本以上）を戻す。8.2 の検証はそのまま
- 処置: fixed 8.1 —— 8.1 の検証（`ch35_notice_` 5 本以上・`outage_` 20 本以上）を戻した

## R34. D13 の表の出す条件が、作り直す前の D18 の決め方のまま
- 成果物: openspec/changes/ch35-surface-undelivered-records/design.md
- 根拠: design.md:175（PC）と :180（携帯）の出す条件は「…鳴らしていない途切れか、`stopped` で鳴らしていない途切れ（D18）」。作り直した D18（design.md の D18 の「鳴らす条件」）は「`stopped` で `seen_not_sending` にあり `resounded` に無い」で、`stopped` で始まった途切れは `stopped` で鳴らしていても、送れていないを挟めば鳴らし直す。表の字面は前の `sounded_stopped` の決め方を指す
- kind: technical
- 提案: 2 行の出す条件を「…鳴らしていない途切れか、送れていない→止まっているの変わり目でまだ鳴らし直していない途切れ（D18）」にする
- 処置: fixed D13 —— 表の出す条件を D18 の決め方（`not_sending` を受けた後に `stopped` に変わってまだ鳴らし直していない）に揃えた

---

観点 1: Q6・Q7 とも写っている（answers.md）。Q7 の答えは、作り直した D18 と collection-coverage の WHEN 2 文・覚えの文 3 つ・Scenario 8 本・desktop-collection の見張りの Scenario 2 本・tasks 8.2・9.1・10.2 にあり、FR-35 の字面（始まりの理由を限らない）と合う。

観点 2: R32。

観点 3: R34（design の中の食い違い）。specs の新しい文に関数名・crate 名・列名は無い。

観点 4: R33。8.2・9.1・10.1・10.2 の下限（13・13・10・10）は、前の本数にこの段で足した Scenario の本数を足した数と合う。8.2 は「収集アプリの入口を通す」と試験の入口を決めている（R27 の直し）。

観点 5（change）: CH35.md の「完了の判定」は 112 本と Q7 の行を持つ（R29 の直し）。

観点 6: answers.md を書き直した。答え以外の変更は D5（仮）の反転条件と、R30 の device-collection の直し（D14・D2 に依る。仮でない）の 2 つ。後者に仮でない決定を含むので、`答え以外の変更の決定:` の行は書いていない。R26 の「覚えを除く前の一覧で保つ」は、Q7 の鳴らし直しを PC の自分のソースでも FR-35 の「もう 1 回だけ」に収めるのに要る写しとして、答えの内に数えた。

観点 7: 該当なし（spec_overlap.py candidates が 0 件）。

観点 8: 該当なし（確かめた範囲: wording.py の 3 件は正典から引き継いだ文。この段で足した文を読んだ）。

観点 9: 該当なし（`explain.md` が無い）。

---

# R32〜R34 の直しの確かめ（2026-12-08）

## 機械の検査（先に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate ch35-surface-undelivered-records --strict` | valid（rc=0） |
| `python3 scripts/check_chain.py .` | chain: OK（warn 1 件: FR-109。CH35 とは関係しない） |
| `python3 scripts/check_scenarios.py . ch35-surface-undelivered-records` | FAIL（担保なし 111 件＋人間の確認待ち 1 件＝112 件。実装前なので想定どおり）。名を変えた Scenario「電源を切っていた 40 日は 30 日として数えて載る」は tasks 10.1 に一字一句ある |
| `python3 scripts/review_triage.py . ch35-surface-undelivered-records` | triage: OK |
| `python3 scripts/spec_overlap.py candidates . ch35-surface-undelivered-records` | `[]`（0 件） |
| `python3 scripts/wording.py <change>/specs/**/spec.md <change>/design.md` | 3 件（「の口」。正典から引き継いだ文） |

R32 は閉じている: device-collection spec.md:6 と 2 本の Scenario の GIVEN は「端末の電源を切っていた間」と「電源を切らずに」で分かれ、`AgeClock.kt:74-87`（同じ起動なら単調時計の差をそのまま、起動をまたいだときだけ 30 日で切る）と合う。design D2（:55）・D14（:187）・tasks 10.1 も同じ書き方になった。
R33 は閉じている: tasks 8.1 に `ch35_notice_` 5 本以上・`outage_` 20 本以上の検証が戻った。
R34 は閉じている: design.md:175・:180 の出す条件が作り直した D18 の決め方（`not_sending` を受けた後に `stopped` に変わり、まだ鳴らし直していない）と合う。

## R35. design の「今の形」の節に、`AgeClock` を「30 日で頭打ち」とする前の書き方が残っている
- 成果物: openspec/changes/ch35-surface-undelivered-records/design.md
- 根拠: design.md:11「古さは `AgeClock`（再起動をまたぐ経過の時計。30 日で頭打ち）で測る」。R30・R32 の直しで D2（:55）・D14（:187）・device-collection spec.md:6 は「端末の起動をまたぐ 1 回の間を 30 日まで数え、合計には上限が無い」になったが、この行だけが合計が 30 日で止まるとも読める前の書き方のまま（`grep -rn "30 日で頭打ち"` で残るのはこの 1 か所）
- kind: technical
- 提案: 「再起動をまたぐ経過の時計。電源を切っていた 1 回の間だけを 30 日まで数える」にする

---

観点 1: 変わらない（Q6・Q7 とも写っている）。観点 2: 該当なし（確かめた範囲: 直した device-collection の 2 本の Scenario は、どちらの読み方でも真偽が一つに決まる）。観点 3: R35。観点 4: 該当なし（確かめた範囲: 8.1 の検証が戻り、10.1 の下限 10 は Scenario 10 本と合う）。観点 5: 該当なし（確かめた範囲: CH35.md の 112 本と Q7 の行はそのまま）。観点 6: answers.md を書き直した。R32 の直しは R30 と同じく D14・D2（仮でない）に依る答え以外の変更として数え、`答え以外の変更の決定:` の行は書いていない。観点 7: 該当なし（spec_overlap.py candidates が 0 件）。観点 8: 該当なし（確かめた範囲: この段で直した文）。観点 9: 該当なし（`explain.md` が無い）。
- 処置: fixed D14 —— design.md の「今の形」の `AgeClock` の説明を「電源を切っていた 1 回の間だけを 30 日まで数える」に直した
