# CH30 spec review（ch30-store-video-originals）

## 機械の検査（最初に写す）

- `openspec validate ch30-store-video-originals --strict` → valid
- `python3 scripts/check_chain.py .` → 初回は FAIL（「整合の確認の後に要件が変わった: FR-5, FR-6, NFR-6」）。delta の更新（`docs/audit/2026-12-06-ch30-consistency.md`）の後に走らせ直して `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109 で CH30 と無関係）
- `python3 scripts/check_scenarios.py . ch30-store-video-originals` → FAIL。担保の無い Scenario は 59 件（実装の前なので当然）。ただし新しい Scenario は 60 本あり、1 本は名前がほかの capability と重なって担保ありに数えられている（R2）
- `python3 scripts/review_triage.py . ch30-store-video-originals` → FAIL 5 件（review/deep.md の R1・R2・R3・R7・R9 は escalated なのに、deep.md がその番号を名指していない）（R1）
- `python3 scripts/spec_overlap.py candidates . ch30-store-video-originals` → `[]`。`spec_overlap.py check` → `{"ok": true, "candidates": 0}` rc=0

途中で受けた delta の更新（MODIFIED「新しく撮ったものの原本はどの通信でも…」で順の条項を画像に絞った・導出元の FR-4 を外した・tasks 11.1 に `docs/collector-contract.md` の書き換えを足した）を読んだうえで書いた。前に見つけていた「動画の Requirement の導出元が FR-4 を置き換えると書いている」と、chain の FAIL の指摘は、この更新で解消したので外した。

## R1. review/deep.md の escalated の指摘 5 件を、deep.md が名指していない（triage が落ちる）
- 成果物: openspec/changes/ch30-store-video-originals/deep.md
- 根拠: `review_triage.py` の結果「deep.md R1/R2/R3/R7/R9: escalated なのに deep.md に R<n> が無い」。review/deep.md:44,52,60,89,103 は `処置: escalated Q1` / `escalated Q2`
- kind: technical
- 提案: deep.md の Q1・Q2 の節に「独立レビュー: R1・R2・R3・R7（Q1）、R9（Q2）を問いの note に写した」の 1 行を足す。それ以外は変えない
- 処置: fixed deep.md —— deep.md の Q1 の節に「独立レビュー: `review/deep.md` の R1・R2・R3・R7」、Q2 の節に「R9」を名指す 1 行を足した

## R2. 新しい Scenario「通知を出せなくても収集は止まらない」の名前が、正典の collection-coverage と同じなので、CH30 の試験が無くても担保ありに数えられる
- 成果物: openspec/changes/ch30-store-video-originals/specs/data-durability/spec.md:284
- 根拠: `openspec/specs/collection-coverage/spec.md:1709` に同じ名前がある。既存の印は `OutageNotifierTest.kt:99`・`outage_notice.rs:618`・`runtime.rs:3000`。check_scenarios の FAIL は 60 本ではなく 59 本で、この 1 本だけが既存の印で担保ありになっている
- kind: technical
- 提案: 名前を「空きの通知を出せなくても収集は止まらない」に変え、tasks の Global Constraints と 8.1 の印も同じ名前にする
- 処置: fixed 8.1 —— Scenario の名前を「空きの通知を出せなくても収集は止まらない」に変え、tasks の Global Constraints と 8.1 の印も同じ名前にした

## R3. 「後で送り直せる失敗」という言い方では、空き不足で長く断っている間に携帯が原本を諦めない、が保証されない（loss。P）
- 成果物: specs/device-collection/spec.md:63-64（原本の置き場の空きが下限を割る間は…）
- 根拠: 正典では「記録より先に届いた原本は送り直せる失敗になる」も「送り直せる失敗」と書かれていて、それは 409 `record_missing` のこと。携帯は 409 を 7 日続けて受けると欠け `record_missing` にして行を消す（`OriginalUploader.kt:13,21,357-364`）。携帯が行を残すのは、`HEAD` が 200・404 以外のとき（`:285`）と `PUT` の `else` 枝（503 など。`:353`）だけ。design D5 は 503 と書いているが、spec の条項と Scenario には状態符号も「何日続いても」も無い
- kind: technical
- loss: uncaptured
- loss の中身: 断っている間に 409 型で実装されると、7 日で欠けにして行を消し、その後で本人が端末から消すと戻らない
- 見立て: P（D5 の決定を spec に写すだけで、選び方は変わらない）
- 提案: 条項に「断っている間は何日続いても、端末は送り待ちの印を消さず、原本の欠けにもしない」を足し、Scenario を 1 本足す（例: 9 GiB のまま 8 日たって次の送る契機が来る → 印が残り、欠けは報告されない）。応答は 503 `storage_low` だと明記する
- 処置: fixed D5 仮 —— 失わない側（印を残す）を選んだ仮として provisional.jsonl に載せた（source `review/spec.md#R3`）。device-collection の空きの下限の Requirement に、503 `storage_low` で断ることと「断っている間は何日続いても、端末は送り待ちの印を消さず、原本の欠けにもしない」を条項で書き、Scenario「空き不足で 8 日断られ続けても、送り待ちの印は消えず欠けにもならない」を足した（携帯の試験 `Ch30VideoOriginalTest` に印）。D5（仮）にも 7 日で諦める道に乗せないことを書いた

## R4. 「断っている」の始まりと終わり、段 `refusing` の境が spec に決められていない
- 成果物: specs/device-collection/spec.md:63,67,110-114・specs/data-durability/spec.md:48,118,170
- 根拠: `PUT` は「空き − 本文の大きさ < 10 GiB」で断る（:63）ので、空きが 10.5 GiB のときに 1 GiB の動画を断る。一方で段 `refusing` は「空き < 10 GiB かつ原本を断っている」（data-durability:48）。そのため、10〜11 GiB の間は、断った回数と断り始めた時刻（:118）は出るのに段は `refusing` にならない。「戻り」（:67・:112）が、次に受け取れたときなのか、測った空きが 10 GiB 以上になったときなのか、60 秒の使い回し（D5）の後なのかも書かれていない。画面の「WHILE 原本を空き不足で断っている」（:170）も同じ定義に依る
- kind: technical
- 提案: 「断っている」を 1 つの式で定義する（例: 最後の空きの確かめで断り、その後に受け取れていない間）。段 `refusing` もその定義に合わせる。境の Scenario（空き 10.5 GiB・1 GiB の動画）で、段と断った回数がどうなるかを固定する
- 処置: fixed D5 —— 「断っている」を、空き不足で断った時点から次に空きの確かめを通る（`HEAD` でまだと返す・`PUT` で受け取る）までの間と条項で定義し、レベル `refusing` をこの状態で決めるようにした。境の Scenario（空き 10.5 GiB・1 GiB の動画を断った後のレベルと断った回数）を data-durability に足した。D5（仮）にも書いた

## R5. 見積もりの式に、Scenario だけが決めていて条項が決めていない値がある
- 成果物: specs/data-durability/spec.md:45-46
- 根拠: 条項は「直近 30 日の最初と最後の差」「30 日分たまっていない」「日数で割った値」と書くだけ。Scenario（:56-64）は「30 日前の行がある＝たまった」「見積もりは 30 で割る（5 日分のときも）」と読ませている。design D8:105 は「最初の行が 30 日前より新しい間は見積もり」「÷ 30」。条項のとおりに 5 日分を 5 日で割ると 1.2 GiB/日になり、Scenario の 0.2 と食い違う。直近 30 日の窓に 30 日前の行が入るのか（31 行か 30 行か）も条項から決まらない
- kind: technical
- 提案: 条項に「30 日前かそれより古い行があるとき、その最も新しい行と今日の行の差 ÷ その間の日数」「無いときは原本の合計 ÷ 30（×2）」と式を書く。境（ちょうど 30 日前の行がある・29 日前までしかない）の Scenario を 1 本足す
- 処置: fixed D8 —— 条項に式を書いた（30 日前かそれより古い行のうち最も新しい行と今日の行の差 ÷ その日数。無ければ直近 30 日の原本の合計 ÷ 30、同じドライブなら 2 倍）。境の Scenario「29 日前までの記録しか無ければ見積もりになる」を足し、D8（仮）の文も同じ式に直した

## R6. 量の単位が GB と GiB で混ざっていて、年の目安との比べ方が spec から決まらない
- 成果物: specs/data-durability/spec.md:49,112・289-319・specs/device-collection/spec.md
- 根拠: 線は「10 GiB」、余白は「20 GB」、目安は「年 100 GB」で、Scenario は「約 109.5 GiB と目安の年 100 GB」を並べている。GB を 1024 の 3 乗で数えることは design D10:128（画面の表示）と D6:89（余白の定数）にしかない。CH30.md の完了の判定 3 は「20 GiB」と書いている。画面の Scenario（:180 の「空き 49 GiB」）が画面で何という文字で出るか（`49.0 GB` か）も design にしかない（観点 3）
- kind: technical
- 提案: data-durability の新しい Requirement のどれか 1 つに「量は 1024 の 3 乗のバイトを GB として数え、表示は小数 1 桁」と書くか、表記を GiB に揃える。画面の Scenario の THEN に表示の文字を書く
- 処置: fixed D10 —— data-durability に「量は 1024 の 3 乗のバイトを 1 GB として数え、表示は小数 1 桁」を条項で書き、画面の Scenario の THEN に表示の文字（`49.0 GB`・`24 日`）を書いた。CH30.md の完了の判定も同じ数え方に揃えた

## R7. Scenario の AND に、割り当てた試験では観測できない主張がある
- 成果物: specs/device-collection/spec.md:84,90・specs/data-durability/spec.md:113
- 根拠: 「空きが下限を割ると、受け取り済みかの問い合わせで断る」の AND「端末はその写真のファイルを読まず、送り待ちの印が残る」と、「…受け取り済みの原本の問い合わせには済みと返す」の THEN の後半「端末はその送り待ちの印を消す」は、携帯の振る舞い。ところが印を置くのはサーバの試験 `ch30_floor_` だけ（tasks 2.1）。Task 6.1 の「空き不足の 503（HEAD）で動画を読まずに行が残る」は印の無い追加の 1 本になっている。「年あたりの増え方が目安と並んで出る」の AND「原本の受け取りは止まっていない」は、純粋な関数の試験（tasks 4.1 `ch30_watch_`）では観測できない
- kind: technical
- 提案: 携帯の主張は Scenario を分けて携帯の試験（`Ch30VideoOriginalTest`）に印を置く。「止まっていない」は、空きの Requirement 側でなく、受け口の Scenario（目安を超える増え方の見込みでも受け取られる）に移す
- 処置: fixed 6.1 —— 携帯の主張を Scenario「空き不足で問い合わせを断られると、端末は原本を読まずに送り待ちを残す」に分け、携帯の試験に印を置いた。サーバの Scenario の AND・THEN から携帯の振る舞いを外した。「原本の受け取りは止まっていない」は受け口の Scenario「増え方が年の目安を越えていても、空きが下限より上なら原本は受け取られる」に移した

## R8. 記録だけ送って端末から消えていた動画が、「まだ届いていない原本」にいつまでも数えられる。defaults.md C3 と design D3 が食い違っている
- 成果物: design.md:58・specs/device-collection/spec.md:32-35・MODIFIED「写真と画像の量と原本の進みを読み出せる」
- 根拠: defaults.md C3 は「端末から消えていたものは原本の欠けとして残す」。design D3:58 は「原本の欠けにはしない」と逆のことを書いていて、覆した理由も印も無い。量の読み出しの待ちは「原本も欠けの行も無い `kind=media` の記録」を数える（`media_summary.rs:106-118`）。そのため、CH30 の前に消された動画の記録は、`c01-video` の待ちに永遠に残る。画面の「動画の待ち N 件」が 0 にならず、tasks 13.1 の「17 本が届いた」の確かめと、ST10 の突き合わせ（C12）の不一致にも残り続ける
- kind: conflict
- 提案: どちらかに揃える。(a) C3 のとおり、流し込みのときに台帳（`LedgerEntry` は sha256・source を持つ）にあって一覧に無い動画を `vanished` の欠けにする。(b) D3 のままにするなら、待ちの数え方から「端末が消えたと報告した記録」を外す条項と Scenario を足し、C3 を覆したことを D3 に書く
- 処置: fixed D3 仮 —— (a) を採った。defaults.md C3 のとおり、初めての突き合わせで記録を作った動画が端末の一覧に無ければ `vanished` の欠けを一度だけ報告する条項と Scenario「記録だけ送った動画が端末から消えていれば、送り待ちに足さず欠けにする」を足し、D3 を同じ内容に直した

## R9. D2（仮）の失う側を和らげる「欠けの件数が画面に出る」は、spec のどこにも無い。反転条件も誰の目にも入らない
- 成果物: design.md:48-49・specs/data-durability/spec.md:165-172
- 根拠: D2 は「失ったことは `c01-video` の原本の欠け（`vanished`）として残り、量の読み出しと画面の量に出る」と書き、反転条件を「`vanished` が 1 か月に 1 本以上」にしている。ところが画面の Requirement（:169）が出すのは置いた件数・大きさ・待ちだけで、欠けの件数は出さない。`web/src` に原本の欠けを出す画面はほかに無い（grep で 0 件）
- kind: technical
- 提案: 画面の欄に、ソースごとの原本の欠けの件数（理由ごと。少なくとも `c01-video` の `vanished`・`too_large`）を足し、Scenario を 1 本足す
- 処置: fixed D10 —— 画面の欄に、ソースごとの原本の欠けの件数（理由ごと）を出す条項と Scenario「原本の欠けの件数が理由ごとに出る」を足した。D10（仮）の出すものにも書いた

## R10. 依頼の仮の決定「空きが見込みで 1 年分を切ったら知らせる」を外したことが、design に書かれていない
- 成果物: design.md D8（仮）・D9（仮）
- 根拠: 依頼の「AI の仮の決定」に、この知らせがある。deep.md の「当初案を覆したもの」は「残してよいが…止まる線までの残り日数で知らせる形を D（仮）で置く」と書く。spec にも design にも「1 年分」は無い（grep で 0 件）
- kind: technical
- 提案: D8 に「1 年分の知らせは置かない（Q2 の見込みでは初日から当たるため）。年の目安は表示だけ」を 1 行足す
- 処置: fixed D8 —— D8（仮）に、依頼の仮の決定「1 年分を切ったら知らせる」を置かない理由（Q2 の見込みでは初日から当たる）と、年の目安は表示だけであることを書いた

## R11. design にだけある観測できる振る舞い（観点 3）
- 成果物: design.md D5（仮）:76-77・D13（仮）:153・D3:57
- 根拠: (1)「`Content-Length` が無い `PUT` は 1 GiB とみなす」は、空き 10.5 GiB で小さい写真を断るかどうかを決める応答の振る舞いで、tasks 2.1 は試験まで置いているが、spec に無い。(2)「空きの値を 60 秒使い回す」は、空きが戻った直後の最大 60 秒は断り続けることを意味する（R4 の「戻り」に効く）。(3) D13「起動し直したら 1 回だけ試し直す」。(4) D3「記録がまだサーバに無い動画も足す」に対して、spec:8 は「すでに記録を送った動画のうち」と書いていて、範囲が違う
- kind: technical
- 提案: (1)(2) は空きの下限の Requirement の条項に書く。(3) は 24 時間の待ちの Scenario に足す。(4) は spec の語を「記録を作った動画」に直す
- 処置: fixed D5 —— (1)(2) は空きの下限の Requirement の条項に書き、Scenario「大きさが示されない本文は 1 GiB とみなして空きを確かめる」を足した。(3) は Scenario「起動し直すと、前の S-01 への待ちを忘れて 1 回試し直す」を足した。(4) は条項の語を「記録を作った動画（記録を送り済みかを問わない）」に直し、D3 の見出しも合わせた。Requirement・Scenario・Task 7 の名前の「記録だけ送った動画」は、主な場合（記録だけを送り、原本は送っていない 17 本）を指す呼び名としてわざと残した（範囲は条項が決める。名前を変えると、試験の印と申し送り・監査の参照もまとめて変わる）

## R12. tasks が、動画を断ることを前提にしている既存の試験の書き換えを名指していない
- 成果物: openspec/changes/ch30-store-video-originals/tasks.md 1.1・6.1
- 根拠: `media_missing_tests.rs:178-183`（`st09_miss_bad_items_are_refused_one_by_one` は `c01-video` の欠けが断られることを assert する）と、`OriginalLedgerTest.kt:231`（`a_video_..._leave_the_ledger_alone`）。この 2 つには Scenario の印が無いので、12.1 の grep にも掛からない。全体の試験（9.1・12.1）で落ちて初めて見つかり、そのとき直し方が決まっていない
- kind: technical
- 提案: 1.1 と 6.1 に、この 2 本を動画を受ける形に直すことを名指して足す
- 処置: fixed 1.1 —— tasks 1.1 に `media_missing_tests.rs` の `st09_miss_bad_items_are_refused_one_by_one` を、6.1 に `OriginalLedgerTest.kt` の動画の試験を、動画を受ける形に直すことを名指して足した

## R13. 新しく書いた文に、ハーネスや日常語の言い換えが残っている（観点 8）
- 成果物: specs/data-durability/spec.md:115-214・design.md
- 根拠: `python3 scripts/wording.py` の結果。「空きの読み出しの口」が 12 か所ある（API なのかエンドポイントなのかが読めない）。網に掛からないものでは、「線」（しきい値）、「段」（レベル）、「見張る」（監視する）、「覚え」（保存した状態）、「相乗り」がある
- kind: technical
- 提案: 「空きの読み出しの口」は「`GET /media/storage`（空きの読み出しのエンドポイント）」に、「線」は「しきい値」に、「段」は「レベル」に直す。重大度は低
- 処置: fixed design.md —— `scripts/wording.py` を spec・design・tasks・proposal で 0 件にした（「の口」→ エンドポイント、「断り」→ 拒否、「の道」→ 処理）。網の外の「線」→ しきい値、「段」→ レベル、「見張る」→ 監視する、「覚え」→ 保存する状態、「相乗り」→ 同じタイミングで行う、も直した

## R14. D5 と D12 で、移行の前の退避の大きさの前提が食い違っている
- 成果物: design.md:78・:144・premises.md
- 根拠: D5 は「移行の前の退避は DB の写し」として 348 MB 規模で数えている。D12 と premises は、本番で 878 バイトと測っている。`migrate_backup.rs` は移行のたびに `pg_dump` で全部を退避する。インストーラは最新の 1 つだけを残す（`crates/installer/src/lib.rs:122-135`）。878 バイトが何なのか（空の DB の退避か）は説明されていない。D12 の結論（空ける余地は無い）は変わらないが、D5 の 10 GiB の根拠の内訳と合わない
- kind: premise
- 提案: premises に 878 バイトの正体を 1 行書くか、D12 の文を「最新の 1 つしか残らず、DB の大きさ程度」に直す
- 処置: rejected: D5 と D12 は食い違っていない。サーバは移行を当てるたびに状態の置き場の `backups/pre-migrate` へ全部を退避する（`crates/server/src/lib.rs:465` → `migrate_backup.rs:102`）。インストーラは更新が通った後に `retain_update_artifacts`（`crates/installer/src/main.rs:2550-2587`。呼び出しは `:1956`・`:2527`）で `retain_backups`（`update_plan.rs:187`）を当て、この回の取り終えた 1 つだけを残してサーバが直に置いた退避も消す。D5 が数えるのは次の更新で作る DB 程度の退避 1 つで、本番に今ある 878 バイトはその前の回の 1 つ。読み違えないよう D5・D12 の文をこの形に揃え、premises.md に 1 行足した（878 バイトの正体は推測で、確かめていない）

## R15. CH33 が同じ Requirement「画像の原本は写しを作らず、送るときに端末から読んで D-02 へ送る」を MODIFIED にしていて、どちらを先に archive してももう片方の delta が止まる。CH30 の requires に CH33 が無い（観点 7）
- 成果物: docs/changes/CH30.md（requires）・openspec/changes/ch30-store-video-originals/specs/device-collection/spec.md:164-165
- 根拠: `python3 scripts/spec_overlap.py check . ch30-store-video-originals` rc=1。`git show origin/docs/ch33-upstream:openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md`:828 で、CH33 はこの Requirement を MODIFIED にしている。正典（origin/main）から変えたのは条項 2 つで、「記録の未送信の置き場（端末に積んでから 90 日かつ 2 GB）」は「（端末の空きが足りないときに古い順に捨てる）」に、「90 日・2 GB の上限で捨てない」は「端末に積んでからの経過でも、端末の空きが足りないときの破棄でも捨てない」になった。CH30 は同じ Requirement を REMOVED にし、名前を変えた ADDED の写し（spec.md:164-165）に main の古い 2 文をそのまま持っている。CH33 が先に入ると、CH30 の REMOVED は `spec_merge.py apply` の「REMOVED で正典が変わった」で rc=1 になり、ADDED の写しは CH33 が外した「90 日かつ 2 GB」を正典に戻す。CH30 が先に入ると、CH33 の MODIFIED は名前が正典から消えて openspec archive が not found で落ちる。docs/changes/CH30.md の `requires: [CH29]` に CH33 は無く、CH33.md も `requires: []`
- kind: technical
- 提案: CH30.md の requires に CH33 を足す（`requires: [CH29, CH33]`）。CH33 の archive の後に、ADDED「画像と動画の原本は写しを作らず…」の 164-165 行を CH33 の 2 文に合わせ、`spec_merge.py snapshot` の base を取り直す。逆の順（CH33 の requires に CH30 を足し、CH33 が改名後の名前へ MODIFIED を向け直す）でも解けるが、それは CH33 の側の判定になる
- 処置: fixed D17 —— 深掘り第 3 回 Q6 の本人の答え（2026-12-06）で、CH30 を先に入れる。docs/changes/CH30.md の requires は `[CH29]`（CH33 を外した）。CH33 は既に `requires: [CH30]` を持ち、CH30 の archive の後に MODIFIED の先を改名後の名前へ向け直す（CH33 の R18）。CH30 の ADDED の写しは正典の文のまま。（前の処置 `fixed D17 仮`（requires に CH33）は、CH33 の R18 と循環して別の席が否とした）

## 第 3 回の答え（Q5・Q6）の後の検査（2026-12-06）

- `openspec validate ch30-store-video-originals --strict` → valid
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109 で CH30 と無関係）
- `python3 scripts/check_scenarios.py . ch30-store-video-originals` → FAIL。担保なし 81 件（実装の前なので当然。新しい 2 本「送れない大きい動画の欠けの報告が受け取られると、途切れの問い合わせを待たずに通知が出る」「送れない大きい動画の欠けの報告が届かない間は読み直さない」を含む。tasks 8.2 が名指している）
- `python3 scripts/review_triage.py . ch30-store-video-originals` → `triage: OK`（指摘 26 件 / 仮決め 7 件）
- `python3 scripts/spec_overlap.py candidates . ch30-store-video-originals` → 1 件（ch33 / 画像の原本は写しを作らず…、自分 REMOVED / 相手 MODIFIED）。`spec_overlap.py check` は観点 7 を前提のまま走らせると「前提と判定したのに requires に無い: CH33」で落ちた。観点 7 の判定を独立に直した（下の節）
- `python3 scripts/wording.py <change>/specs/data-durability/spec.md <change>/design.md` → 出力なし rc=0。新しい文を読んでも、言い換え・内部の呼び名は無い（観点 8: 該当なし）

## R16. Scenario「送れない大きい動画の欠けの報告が届かない間は読み直さない」の THEN が「`GET /media/storage` は送られず」と言い切っていて、同じ間に来る 6 時間ごとの問い合わせと食い違う
- 成果物: openspec/changes/ch30-store-video-originals/specs/data-durability/spec.md
- 根拠: spec.md:336-339 の THEN は「`GET /media/storage` は送られず、送れない大きい動画の通知は変わらない」で、契機を限っていない。同じ Requirement の spec.md:312 は「途切れの問い合わせの契機でも同じ件数を読ませ」、空きの通知の Scenario（spec.md:298-301）は「位置の生存信号を送る契機に達する → `GET /media/storage` が 1 回だけ送られる」。報告が届かない間に 6 時間ごとの契機が来れば GET は送られる（届かなければ失敗するだけ）。文のとおりに試験を書くと、6 時間ごとの契機を含む試験とは両立しない
- kind: technical
- 提案: THEN を「その欠けの報告の契機では `GET /media/storage` は送られず、送れない大きい動画の通知は変わらない」のように、直後の読みの契機に限る
- 処置: fixed 8.2 —— specs/data-durability/spec.md（THEN を「その欠けの報告の契機では…送られず」に限った）

## R17. 新しい Scenario「…欠けの報告が受け取られると、途切れの問い合わせを待たずに通知が出る」の THEN が 2 つの主張（GET が 1 回送られる・音つきの通知が 1 通出る）を束ねていて、tasks 8.2 は両方を assert するとは書いていない
- 成果物: openspec/changes/ch30-store-video-originals/tasks.md
- 根拠: spec.md:330-334 の THEN。tasks.md 8.2 の括弧書きは「「0 本になると…」と「別々に出る」は、Scenario の THEN の 2 つの主張をどちらも assert する」で、この Scenario を挙げていない。通知だけを assert すると、6 時間ごとの契機を早めに回した偽の問い合わせでも緑になり、「途切れの問い合わせを待たずに」が確かめられない
- kind: technical
- 提案: 8.2 の括弧書きにこの Scenario を足し、GET が報告の受け取りの後に 1 回送られたこと（6 時間ごとの契機を起こしていないこと）と、音つきの通知の両方を assert すると書く
- 処置: fixed 8.2 —— tasks（この Scenario を両方 assert する対象に足した）

## R18. 直後の読みで空きのレベルも決め直すことが design D16 にだけあり、spec の空きの通知の Requirement も D9（仮）も、本人の答えも言っていない（観点 3・観点 6）
- 成果物: openspec/changes/ch30-store-video-originals/design.md
- 根拠: design.md:193「（空きのレベルも同じ応答で決め直す）」。空きの通知の Requirement（spec.md:238）は「途切れの判定を問い合わせる契機（…6 時間ごと。起動時の 1 回を含む）で、`GET /media/storage` を 1 回だけ問い合わせさせる」で、ほかの契機でレベルを決めることを言っていない。tasks 8.2 は 8.1 の `StoragePoller` で引くので、実装すると直後の読みで空きの通知が鳴り得る（観測できる振る舞い）。深掘り第 3 回 Q5 の答えは送れない大きい動画の件数の読み直しだけで、仮でない D16 の節に答えの外の振る舞いが入っているので、`review/answers.md` は `答え以外の変更: あり` で、決定の名指しを書けない（合意が引き継がれない）
- kind: technical
- 提案: どちらか。(a) この 1 句を D9（仮）の節に移し、空きの通知の Requirement に「送れない大きい動画の報告の直後の読みでも、同じ決め方でレベルを決める」の 1 文と Scenario を足す（answers.md は `答え以外の変更の決定: D9` で引き継げる）。(b) 直後の読みでは送れない大きい動画の件数だけを決め、空きのレベルは決めないと D16 に書く（空きの通知の振る舞いは今の spec のまま）
- 処置: fixed D16 —— (b) を採った: 直後の読みでは件数だけを決め、空きのレベルは決めないと D16 と tasks 8.2 に書いた。空きの通知の振る舞いは今の spec のまま）

## R19. 「送れないと分かった直後」は、実際には次の送信の契機（最長 5 分）の後で、design の「それでも残る遅れ」に書かれていない
- 成果物: openspec/changes/ch30-store-video-originals/design.md
- 根拠: `Retention.kt:283` で `missing` を flush した後、`Retention.kt:307` の `afterRecords` で原本の送り手を別の糸で起こす（`LocationService.kt:1177-1180`）。`settle(TOO_LARGE)`（`OriginalUploader.kt:293,304,351,320-323`）は `OriginalMissingReporter.report`（`OriginalLedger.kt:263-275`）で `media-missing` に積むだけで、送り手は flush しない。だから欠けの報告は次の `drainer.tick()`（`LocationService.kt:1194`、`SEND_INTERVAL_MS = 300_000`、`LocationFix.kt:17`）で初めて送られる。spec（spec.md:311「報告をサーバに受け取られる → その直後に」）とは矛盾しないが、design.md:200 の「それでも残る遅れ」は「欠けの報告がサーバに届くまで（届かない間）」だけを挙げ、届く間も最長 5 分待つことを書いていない。答え（Q5「送れないと分かった直後に…すぐ通知」）と CH30.md の完了の判定 5 を読む人には、この 5 分が見えない
- kind: technical
- 提案: design.md:200 に「届く間も、報告は次の送信の契機（5 分ごと）で送られるので、`too_large` が決まってから最長 5 分遅れる」を足す。縮めたいなら、`settle(TOO_LARGE)` の後に原本の送りの回の終わりで `missing` を 1 回 flush する、を D16 に足す（どちらも答えの範囲）
- 処置: fixed D16 —— 「それでも残る遅れ」に、届く間も次の送信の契機（5 分ごと）まで最長 5 分遅れることを書いた。縮める仕組みは足さない

## R20. 直後に読む「1 回」の単位（報告 1 本ごとか、送信の回ごとか）が spec と tasks で違う
- 成果物: openspec/changes/ch30-store-video-originals/specs/data-durability/spec.md
- 根拠: spec.md:311 は「欠けの報告をサーバに受け取られる」ことを WHEN にして「その直後に `GET /media/storage` を 1 回読ませ」で、報告ごとに読むとも読める。tasks.md 8.2 と design.md:193 は「受け取られた送信の回の直後」に 1 回（回の中に何本あっても 1 回）。過去ぶんの動画の流し込みでは 1 回の flush で `too_large` が何本も受け取られ得て、`Drainer.tick` の中で続けて送る回（`Retention.kt:264-290`）ごとに `missing` を flush する。Scenario は 1 本の場合しか無いので、どちらの実装でも緑になる
- kind: technical
- 提案: spec.md:311 を「1 回の送信の回で受け取られた報告が何本でも、その回の直後に 1 回」に直し、2 本の報告が同じ回で受け取られても GET が 1 回だけ送られる Scenario を 1 本足す（tasks 8.2 の印と数えも）

観点 1（deep の決定が spec に写っているか）: Q1 の補足を 1 つずつ照らした結果は次のとおり。
- 記録の継続を最優先: device-collection:66・Scenario「空きが下限を割っても、記録と生存信号は受け取られる」に写っている
- DB とサーバを守る下限だけ: 10 GiB が条項と Scenario に、根拠と反転条件が D5（仮）に写っている
- 十分前に画面を見なくても気づける形で知らせる: data-durability の通知の Requirement と `soon`（30 日・10 GiB）に写っている。C8 を覆したことも書かれている
- ドライブの追加で続けられる: D14・`docs/storage.md`・画面に出す手順の文書の名前の Scenario に写っている
- 最新のバックアップの組は消さない: 正典のままで、CH30.md の壊してはいけないもの 4 に書かれている
- 大規模にしない: Non-Goals に書かれている
- 線は AI が決める: D5・D8 に書かれている

D12（空ける余地は作らない）は、本人が挙げた 3 種（一時ファイル・再生成できるもの・古い移行前の退避）を本番の実物で測ったうえでの判断で、妥当と見る（数字の食い違いは R14）。漏れとして残るのは R3（諦めないこと）と R8・R9（失ったものが見える形）。
依頼の決定済みと仮の決定（全部保存・目安を理由に止めない・Wi-Fi のときだけ・1 GiB 超・503 と下限・年 100 GB）は、R10 の「1 年分」を除いて spec に写っている。

観点 2: R4・R5・R6・R7 のほかは該当なし。確かめた範囲: 線・段・残り日数の Scenario の数値はすべて定義どおりに計算できる。30 日で 79→49 GiB は 1 GiB/日で、線 25 GiB まで 24 日、10 GiB まで 39 日。見積もりは 3/30×2 = 0.2。soon・ok・backup_stopped・refusing の 4 例。0.3×365 = 109.5。下限の 10.5−1 < 10 と 12 GiB − 1 MiB。

観点 3: R11 のほかは該当なし。確かめた範囲: proposal の Capabilities と specs のディレクトリと CH30.md の capability は一致している。collection-coverage を前倒しで作っていない理由は proposal にある。spec の本文に実装の名前は無い（`storage_low` は応答の値）。

観点 4: R12 のほかは該当なし。確かめた範囲: 検証のコマンドと道具はすべて実在する（`check-openapi.sh`・`check-log-private.sh`・`release/check-artifacts.sh --self-test`・`check-scheduled-clock.sh`・`check-contract-version.sh`・`check-shared-appends.sh`・`smoke.sh`・`android-emulator.sh`・`npm run test:e2e`）。件数の下限は既存の本数（st30_keep_ 27・st30_plan_ 61・media_ が 20 以上）を下回らない。新しい 60 本（19 + 41）は、すべてどれかの Task が名指している。外した 3 つの Scenario の印の付け替えは 4 ファイルとも 1.1・3.1・6.1・9.1・11.1 にあり、12.1 の grep が残りを落とす。画面の 7 本は `web/e2e/ch30-media-storage.spec.ts` に置かれる。人間の確認待ち（13.1 device・13.2 realdata）には物理の理由が書かれている。

観点 5（change）: 該当なし。確かめた範囲: CH30.md の完了の判定は空でなく、deep の決定と合っている。壊してはいけないもの 1〜3 は Scenario になっている（3 の「長く続いても」は R3）。4・5 は正典と既存の検査が持っている。chain は delta の更新の後に OK。依頼の範囲を越えたものは、通知（Q1 で決まった）と余白の変更（C9・review/deep.md R2）だけで、どちらも deep / defaults に決定がある。
携帯のコードとの突き合わせ: `headStep` の `else → Retry(stop=true)`、`putResult` の `else → Retry`、`LedgerEntry` の欄、`OutagePoller` の単一スレッドの executor と、位置の生存信号の契機（`LocationService.kt:1241,1248`）での呼び出し、`authorize` が衛星を 403 で断ること（`lib.rs:1074`）は、design と premises の記述どおり。
補足: 空き 10〜11 GiB の間は `HEAD` が通るので、携帯は 1 回目の読み（ハッシュの確かめ）で動画を全部読んでから `PUT` で断られる（`OriginalAndroid.kt:65,92` の固定長の流し送り。早く閉じられると `Unreachable` になって行は残る）。原本は失わないが、C6 の「端末はファイルを読まずに止まる」はこの間は成り立たない（R4 で境を決めるときに一緒に扱う）。
- 処置: fixed 8.2 —— specs/data-durability/spec.md と tasks（条項を「送信の回の直後に 1 回（同じ回の報告が何本でも 1 回）」に直し、Scenario「同じ送信の回で送れない大きい動画の欠けの報告が 2 本受け取られても、読み直しは 1 回」を足した。数えを 12 本・56 本に）

## R21. 「直後の読みでは空きのレベルは決めない」を確かめる Scenario も assert も無く、8.1 の `StoragePoller` をそのまま使う実装でも全部緑になる
- 成果物: openspec/changes/ch30-store-video-originals/tasks.md
- 根拠: R18 の処置で design.md:193 と tasks.md 8.2 に「この読みでは空きのレベルは決めない」が入った。一方 tasks.md 8.2 は「件数は 8.1 の `StoragePoller` が引いた応答…から取る」で、8.1 の `StoragePoller` は引いた応答でレベルも決める（tasks.md 8.1・design D9（仮））。spec は直後の読みの条項（spec.md:311）で「送れない大きい動画の通知を決めさせる」とだけ言い、空きの通知の Requirement（spec.md:238）は契機を途切れの問い合わせに置くが、直後の読みで空きの通知が変わらないことを言う Scenario は無い。8.2 の 12 本の印にも、空きの通知を見る assert は無い（「別々に出る」は 2 つの通知が別であることだけ）。直後の読みで空きの通知が鳴っても、どの試験も落ちない
- kind: technical
- 提案: 8.2 の「欠けの報告が受け取られると…」の試験に、偽の応答がレベル `soon` を返しても空きの通知が出ず音も鳴らないことの assert を足すと書く（Scenario の主張を増やさずに担保するなら tasks で。spec で持つなら「送れない大きい動画の報告の直後の読みでは、空きの通知は変わらない」の Scenario を 1 本足して数えを 13 本・57 本に）
- 処置: fixed 8.2 —— tasks 8.2 の「欠けの報告が受け取られると…」の試験に、偽の応答が `soon` を返しても空きの通知が出ず音も鳴らないことの assert を足すと書いた（Scenario は足さない。数えは 12 本・56 本のまま）

## 観点 7: 走っている change との前提関係

- ch33-outbox-keep-until-storage-low / 画像の原本は写しを作らず、送るときに端末から読んで D-02 へ送る: 独立（深掘り第 3 回 Q6 で CH30 が先に入る。CH30 の Scenario・設計は CH33 が足す / 変える振る舞い（空きが足りないときだけ捨てる）を当てにせず、写しの 2 文は正典の文のまま（device-collection spec.md:164-165）で、CH33 が変わっても CH30 は書き直しにならない。archive の順は CH33 の側の `requires: [CH30]`（`origin/docs/ch33-upstream` の docs/changes/CH33.md）が持ち、CH33 が自分の観点 7 で前提と判定して R18 で MODIFIED の先を改名後の名前へ向け直す。前の判定「前提」（R15）は CH33 の requires と循環した）

参考として、candidates に出ない相手の delta を読んだ結果（どれも requires は要らない）:
- `st31-offsite-encrypted-copy`（`origin/docs/st31-upstream`）の data-durability: ADDED だけで、CH30 が REMOVED にした「取った後に余白が残らないときは取らない」を名指していない。Scenario（:409）は「余白の分」と書いていて、余白の値に依らない。どちらの順で入っても意味は変わらない（独立）
- `st45-satellite-read-gate`（`origin/docs/st45-upstream`）: 「衛星の資格情報では、まだどの口も通らない」は router の全部の口を衛星で呼んで 403 を見る。CH30 の `GET /media/storage` は `authorize` で 403 を返すので、そのまま通る。内部の API の契約（`docs/openapi.json`）と経路の突き合わせ（:472）にも、CH30 は契約を作り直すことで合う（独立）
- `ch21-trial-use-before-verify`: distribution・verify-environment だけで、重なりは無い

## 第 4 回の答え（Q7）の後の検査（2026-12-07）

- `openspec validate ch30-store-video-originals --strict` → valid
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109 で CH30 と無関係）
- `python3 scripts/check_scenarios.py . ch30-store-video-originals` → FAIL。担保なし 4 件。どれも Q7 で足した Scenario（device-collection 1・data-durability 3）で、Task 14.1 が名指している（未実装なので当然）
- `python3 scripts/review_triage.py . ch30-store-video-originals` → FAIL 13 件。どれも code.md の処置に re-review の判定が無いもの（settle_review が書く。spec の写しとは無関係）
- `python3 scripts/spec_overlap.py candidates . ch30-store-video-originals` → 1 件（ch33 / 画像の原本は写しを作らず…）。前回の観点 7 の判定（独立）から変わる差分は無い（Q7 の差分は動画の送りの Requirement と通知の Requirement で、その Requirement を触っていない）
- `python3 scripts/provisional.py check openspec/changes/ch30-store-video-originals` → D18・D19 に provisional-review が無い（グラフの後の段が書く）
- `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` → 出力なし（R25 は読んで拾った）
- 本人の補足「サーバと画面は変えない」: `git diff HEAD --stat` は文書 7 ファイルだけ。`GET /media/storage` と画面の Requirement・Scenario は変わっていない

## R22. D19（仮）の和は、報告が受け取られた後にサーバの件数を読めないまま圏外に戻ると、圏外で撮った次の動画で鳴らない。D19 の「失うものが無い」は成り立たない
- 成果物: openspec/changes/ch30-store-video-originals/design.md
- 根拠: design.md:241-243・data-durability spec.md:326 と :333（届かない・失敗のときは保存したサーバの件数を変えない）。次の順で失う: (1) 圏外で動画 A（1 GiB 超え）を撮り、手元の 1 本で鳴る（最後に鳴らした件数 1、保存したサーバの件数 0）。(2) 届いて A の欠けの報告が受け取られ、手元の本数から外れる。直後の読みが失敗する（つながってすぐ切れた）。保存したサーバの件数は 0 のまま。(3) また圏外で動画 B を撮る。手元の契機で和 = 0 + 1 = 1 で、最後に鳴らした件数 1 を超えないので音は鳴らず、文面も「1 本」のまま（実際は 2 本）。圏外の間は読み出しが無いので、B は Q7 が防ごうとした「圏外の間に気づけず消すと戻らない」（uncaptured）に入る。D19 は一時的な少なさを「直後の読みで戻る」としているが、その読みが失敗したときの受け皿の 6 時間ごとの読みも圏外では走らない
- kind: technical
- 提案: 失わない側は安く範囲内（反転条件に書いた「受け取られた報告の本数を、次にサーバの件数を読むまで手元に残して数える」。`SharedPreferences` の数 1 つ）なので、反転条件を待たずに本文にする。D19 の「失わない側」の文を直し、data-durability に Scenario「欠けの報告が受け取られた後にサーバの件数を読めないまま、届かない間に撮った分でも鳴る」を足し、Task 14.1 の試験と数えの下限（15 → 16）に入れる
- 処置: fixed D19 仮 —— 受け取られた後まだサーバの件数を読めていない報告の本数を手元の本数に足して保存し、読めたら 0 に戻す形を本文にした（反転条件は入れ直しの直後の多めの数えに替えた）。data-durability に Scenario「欠けの報告が受け取られた後にサーバの件数を読めないまま、届かない間に撮った分でも鳴る」を足し、Task 14.1 の試験と数えの下限（17）に入れた

## R23. 「サーバが返した件数を起動し直しても保存する」が本文にしか無く、Scenario が無い。記憶にだけ持つ実装でも全部緑になり、起動し直した後の圏外の分で鳴らない
- 成果物: openspec/changes/ch30-store-video-originals/specs/data-durability/spec.md
- 根拠: spec.md:326 の「サーバが返した件数を収集アプリを起動し直しても保存させる」。起動し直しの Scenario（「収集アプリを起動し直しても同じ件数では鳴らない」）は最後に鳴らした件数だけを見る。Task 14.1 の「サーバにすでに送れない動画がある端末でも…」の試験は「保存したサーバの件数 2・最後に鳴らした件数 2」から始めると書くだけで、起動し直しを通さない。サーバの件数を記憶にだけ持つと、サーバに 2 本ある端末（最後に鳴らした件数 2 は保存されている）が起動し直した後に圏外で 1 本撮ると、和 = 0 + 1 = 1 で鳴らない（携帯の再起動は圏外の旅行中にも起きる）
- kind: technical
- 提案: Scenario「収集アプリを起動し直した後でも、届かない間に撮った分で鳴る」（GIVEN サーバが最後に返した件数 2 で 2 本鳴らした端末を起動し直し、届かない / WHEN 1 GiB 超えの動画を 1 本積む / THEN 3 本の文面で音が鳴る）を足し、Task 14.1 に印と数えの下限を足す
- 処置: fixed 14.1 —— Scenario「収集アプリを起動し直した後でも、届かない間に撮った分で鳴る」を足し、条項に受け取られた後に読めていない本数の保存も書いた。Task 14.1 に印と下限（17 本）を足した

## R24. 手元の契機（走査の直後）の試験が `Ch30UnsavedVideoNoticeTest` の偽の問い合わせの上にだけあり、携帯の読み手の走査から決め方までのつなぎ（`MediaScanner`・`LocationService` の組み立て）を通さない
- 成果物: openspec/changes/ch30-store-video-originals/tasks.md
- 根拠: tasks.md 14.1 の試験の項は、Scenario「自宅のサーバに届かない間に 1 GiB を超える動画を撮ると…」「サーバにすでに送れない動画がある端末でも…」を `Ch30UnsavedVideoNoticeTest.kt`（Robolectric・偽の問い合わせ）に置き、assert は「偽の問い合わせが 0 回で、音つきの通知が 1 通」。両 Scenario の WHEN は「携帯の読み手がそれを原本の送り待ちに積む」だが、試験が手元の件数で `decide` を直に呼ぶだけでも緑になる。直す対象に `MediaScanner.kt` と `LocationService.kt`（組み立て）があるのに、走査から通知までを通す試験の名指しが無い。Q7 の発端の code.md R2 も、個々の部品は正しく順と契機のつなぎが欠けていたもの
- kind: technical
- 提案: 14.1 の 2 本の試験は、1 GiB 超えの動画の行を返す偽の一覧で `MediaScanner.scan` を走らせ（既存の `MediaScannerTest.kt` の形）、組み立てと同じ契機で通知が決まることを assert すると書く。または組み立てを通す試験を 1 本名指す
- 処置: fixed 14.1 —— 手元の契機の試験は偽の一覧で `MediaScanner.scan` を走らせ、`LocationService` と同じつなぎ方を通って通知が決まることを assert し、`decide` を直に呼ぶだけの試験にしないと書いた

## R25. 新しく書いた Scenario と design の「携帯の読み手」は、ふつうの言い方でない（観点 8）
- 成果物: openspec/changes/ch30-store-video-originals/specs/data-durability/spec.md
- 根拠: data-durability spec.md:342-352 の Scenario 2 本の WHEN「携帯の読み手がそれを原本の送り待ちに積む」、design.md:76・D16「携帯の読み手（`MediaScanner`）」。正典の device-collection には「読み手」も `MediaScanner` の呼び名も無く（`grep 読み手 openspec/specs/device-collection/spec.md` が 0 件）、この change の HEAD にも無かった。正典の他の「読み手」は「JSON の読み手」「設定の秘密の読み手」のような読む道具で、写真・動画の一覧を走査する部品と読める根拠が無い
- kind: technical
- 提案: 「収集アプリが写真と動画の一覧を走査し、その動画を原本の送り待ちに積む」のように、何をする部品かで書く（低）
- 処置: fixed specs/data-durability/spec.md —— 「携帯の読み手」を「収集アプリが写真と動画の一覧を走査し」に直した（design D16・tasks 14.1 も）

## R22〜R25 の直しの確かめ（2026-12-07）

- R22: 解けた。D19 の手元の本数に「受け取られた後まだサーバの件数を読めていない報告」が入り（design.md:240）、条項（data-durability の和の条項）と Scenario「欠けの報告が受け取られた後にサーバの件数を読めないまま、届かない間に撮った分でも鳴る」、Task 14.1 の試験がある。R22 の順（1 本鳴らす → 報告が受け取られ直後の読みが失敗 → 圏外で 1 本）は 0 + 1 + 1 = 2 > 1 で鳴る。ただし 0 に戻す時の取り違えが残る（R26）
- R23: 解けた。条項が両方の数の保存を言い、Scenario「収集アプリを起動し直した後でも…」と 14.1 の試験（保存した状態を残して組み立てを作り直す）がある
- R24: 解けた。14.1 が `MediaScanner.scan` から組み立てを通すことを assert し、`decide` を直に呼ぶだけの試験にしないと書いた。`TooLargeVideoReportListener` は実在する（StoragePoller.kt:131）
- R25: spec・tasks では解けた。design に 1 か所残る（R28）
- 数え: data-durability の通知の Scenario は 17 本（spec と tasks.md:14 が合う）。14.1 の下限 17 は 8.2 の 12 + 新しい 5

## R26. 「受け取られた後に読めていない本数」を、読めたときに 0 に戻すと、受け取りより前に送った読みで、受け取った報告を数えから落とす
- 成果物: openspec/changes/ch30-store-video-originals/design.md
- 根拠: design.md:240「`GET /media/storage` が読めたとき（サーバの件数を書き換えるとき）に 0 に戻す」・tasks.md 14.1 同じ。報告の受け取りは送信の側（`TooLargeVideoReportListener.accepted`。StoragePoller.kt:131。LocationService.kt:1174 で `missingSender.listener`）で数え、読みは `StoragePoller` の executor で走る別の流れなので、6 時間ごとの読みが受け取りより前にサーバで答えられ、受け取りの後に戻ってきて 0 に戻すことがある。そのときサーバの件数はその報告を含まないので、和は 1 本少ない。続く直後の読み（同じ executor で後に積まれる）が通れば戻るが、それも失敗したまま圏外に戻ると R22 と同じ順で次の動画が鳴らない。狭い窓だが、失わない側は安い
- kind: technical
- 提案: 読みを送る時点の本数を控え、読めたらその控えの分だけ引く（0 に戻さない）と D19 と 14.1 に書く。試験は「読みの途中で報告が受け取られても、読めた後の件数が減らない」を 14.1 に足す（Scenario にするなら数えも直す）
- 処置: fixed D19 仮 —— 読めたときは問い合わせを送る時点で控えた本数だけを引く形に直した（design D19・tasks 14.1 に、送った後・応答の前に受け取られた報告が落ちないことの assert を足した）

## R27. D19 の反転条件「入れ直しの後の最初のサーバの読みまで手元の行を数えない」は失う側で、そのことが書かれていない
- 成果物: openspec/changes/ch30-store-video-originals/design.md
- 根拠: design.md の D19 の反転条件。入れ直しの後に自宅のサーバに届かないまま（旅行中の入れ直しなど）1 GiB 超えの動画を撮ると、最初のサーバの読みまで数えないので鳴らず、Q7 が防いだ「圏外の間に気づけず消すと戻らない」（uncaptured）に戻る。D19 の「失わない側」の項は今の選択についてだけ書き、反転した先の代償を書いていない。確認バッチで本人が「多めに出る」を違和感と言えば、失う側へ黙って移る
- kind: technical
- 提案: 反転条件に代償（入れ直しの後に届かない間に撮った分は、最初の読みまで鳴らない）を書き足す。または失わない形の反転（入れ直しの後の最初の読みまでは、サーバの件数を 0 とみなしたまま手元を数え、読めたら和を取り直す。今の形と同じで、多めに出る分は文面の差し替えで戻る）に替える
- 処置: fixed D19 仮 —— 反転条件を失わない形（数え方は変えずに、多めに出うることを文面に添える）に替え、手元の行を数えない形を取らない理由を書いた

## R28. design D16 の「それでも残る遅れ」に「今の読み手の契機」が残っている（R25 の残り。観点 8）
- 成果物: openspec/changes/ch30-store-video-originals/design.md
- 根拠: design.md:215「今の読み手の契機のまま」。R25 の処置で spec・tasks・D16 の他の箇所は「収集アプリの走査」に直ったが、ここだけ残っている（`grep -n 読み手` が 1 件）
- kind: technical
- 提案: 「今の走査の契機のまま」に直す（低）
- 処置: fixed D16 —— 「今の読み手の契機のまま」を「今の走査の契機のまま」に直した

## R26〜R28 の直しの確かめ（2026-12-07）

- R26: 解けた。design.md:240 と tasks.md 14.1 が「問い合わせを送る時点で控えた本数だけを引く（送った後に受け取られた分は残す）」になった。送った後・応答の前に受け取られた報告は残るので落ちない（サーバの応答が既にそれを含んでいた場合は 1 本多めに出るが、次の読みで戻り、記録は失わない）。spec の条項は「受け取られた後にまだサーバの件数を読めていない同じ報告」で、控えの仕方は実装の細部として design に置いてよい
- R27: 解けた。反転条件は数え方を変えずに文面に添える形になり、手元の行を数えない形を取らない理由（入れ直しの後に届かないまま撮った分で鳴らない）が書かれた
- R28: 解けた。`grep -n 読み手` は change の specs・design・tasks で 0 件

## R29. R26 の「送った後・応答の前に受け取られた報告が数えから落ちない」の assert が、どの試験に置くかも数えも決まっておらず、無くても 14.1 の検証が全部通る
- 成果物: openspec/changes/ch30-store-video-originals/tasks.md
- 根拠: tasks.md:151 の括弧書き「試験: 問い合わせを送った後・応答の前に報告が受け取られても、その本数が数えから落ちないことを assert する」。置くファイルも、どの `// Scenario:` の試験に足すかも名指しが無く、14.1 の検証の下限（`Ch30UnsavedVideoNoticeTest` の 17 本）は Scenario 5 本 + 8.2 の 12 本で埋まる。0 に戻す実装（R26 の前の形）のままでも、検証コマンドは全部 rc=0 になる
- kind: technical
- 提案: assert を `Ch30UnsavedVideoNoticeTest.kt` の `// Scenario: 欠けの報告が受け取られた後にサーバの件数を読めないまま、届かない間に撮った分でも鳴る` の試験に足すと名指すか、別の試験として下限を 18 に上げる（低）
- 処置: fixed 14.1 —— 送った後・応答の前に受け取られた報告が数えから落ちないことを、印を持たない別の試験として名指し、Ch30UnsavedVideoNoticeTest の下限を 18 本に上げた

## R29 の直しの確かめ（2026-12-07）

- R29: 解けた。tasks.md 14.1 が `Ch30UnsavedVideoNoticeTest` に印を持たない試験を 1 本名指し（偽の問い合わせを送った後・応答の前に報告が受け取られ、応答がそれを含まないとき、受け取られた後に読めていない本数が 1 のまま残ることを assert）、下限を 18（8.2 の 12 + Scenario 5 + この 1）に上げた。0 に戻す実装ではこの試験が落ちる
- 新しい指摘: なし
