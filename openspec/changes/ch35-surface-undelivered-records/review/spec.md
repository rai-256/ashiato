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
