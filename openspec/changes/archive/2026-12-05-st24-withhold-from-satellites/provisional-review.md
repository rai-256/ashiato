## D31
- 判定: 否
- 根拠: 条件 4（`rests_on` に無い土台の決定がある）。条件 1〜3 は満たしている。
  - 条件 1（失うもの）: 失うものは無い。`chosen` は 1 件の API（D16（仮）`POST /records/withhold` ・ `/release`）を順に呼ぶだけで、台帳は記録ごとに 1 行のまま（design.md:174）。付ける向きが途中で止まっても印が一部に残るだけで、締める側に倒れる。外す向きが途中で止まっても、本人が確認した範囲の中で一部が外れるだけ。衛星の読み出しは ST45 なので、いま外へ出るものは無い（design.md:56）。後からまとめの API を足しても、既にある行は書き直さずに済む（`uncaptured` / `discarded` / `exported` / `rewrite-all` のどれにも当たらない）
  - 条件 2（代償）: 画面の Task 9 の中で閉じている。API・DB・要件の本文は変えない（design.md:94）
  - 条件 3: `follows` は null
  - 条件 4（否の理由）: まとめて外す向きは、D17（仮）の 409 `withheld_by_stay` と D13（Q1）の範囲に載っているのに、どちらも `rests_on`（D15・Q3）に無い。
    畳んだ行に入る記録の種類は `foreground` / `visit` / `archive` の 3 つ（web/src/timeline.ts:270 `FOLDABLE_KINDS`）。`archive` には `c03-timeline-visit` ・ `c03-timeline-move` ・ `c03-legacy-visit` と `c03-myactivity-*` ・ `c03-chrome-history` ・ `c03-youtube-*` が入る（crates/server/src/day_records.rs:298-324 `ARCHIVE_SOURCES`）。
    このうち前の 3 つは書庫の位置（crates/server/src/archive/mod.rs:22-28 `LOCATION_SOURCES`）。後ろの 3 つは、位置の欄を持てば範囲に入る項目（crates/server/src/stay_store.rs:916-931 `item_sources`）。どちらも、滞在を消す範囲（crates/server/src/deletion.rs:745-748）＝ D13 の印の範囲に入る。
    そのため、印を付けた滞在の時間に入る書庫の記録が同じ名前で続くと、畳んだ行の全件が `'user:span'` の印を持つ。画面は「まとめて衛星に出さないを外す」を出すが、1 件目の外す求めは 409 で拒まれる（specs/data-sensitivity/spec.md:285）。D31 の「途中で失敗したらそこで止める」により、何度押しても 1 件目で止まり、失敗だけが出る。
    D17（仮）の「1 日の画面の操作は…どれも 409 にならないので、画面は 409 のための表示を持たない」（design.md:100）は、畳んだ行に書庫の記録が入ることと合わない。D31 はこの前提の上に載っている。
    同じく、D17 の「1 件の `'user'` が時間帯に入っていると外しても件数 0 で印が残る」も、まとめて外したときに画面に残る印の出方を決める。これも `rests_on` に無い。
    `rests_on` に D17・D13（Q1）を足すこと。まとめの対象（`'user:span'` だけの記録を外す対象から除くか、まとめのボタンを出さないか）と 409 を受けたときの表示を、D31 か D17 で決めること

## D33
- 判定: 確か
- 根拠: 条件 1〜4 を満たす。
  - 条件 1（失うもの）: 失うものは無い。`chosen` は畳まれない 1 件の行（`web/src/DayView.tsx:600-603` の `<li>`）に、畳んだ行の中の 1 件と同じボタンを置くだけで、呼ぶのは 1 件の API（D16（仮））。API・DB・台帳の形は変わらない（design.md:191-195）。
    畳まれない 1 件は `foldRuns` の `at: "one"`（`web/src/timeline.ts:278-300`。1 件だけの連続と、`FOLDABLE_KINDS` に無い種類）で、`/day/records` の行はどれも本物の記録の `id` を持つ（`crates/server/src/day_records.rs:425-447` の離席の行も enter の記録の `row.id`）。ボタンが識別子の無い行に付いて必ず失敗する、ということは起きない。
    付けるのは締める側、外すのは確認つきの 1 件で、衛星の読み出しは ST45 なのでいま外へ出るものは無い（design.md:56）。反転（押すと開く行にする）しても印と台帳はそのまま使える（`uncaptured` / `discarded` / `exported` / `rewrite-all` のどれにも当たらない）
  - 条件 2（代償）: Task 9 の中で閉じる。要件の本文は変えない（`browsing-views` spec:65・71 は「時刻順の記録 1 件」を畳まれ方で分けていない）。
    既存の試験は直す必要がある。`web/e2e/day-timeline.spec.ts:187`・`:267` は畳んだ行を `getByTestId("records").getByRole("button").first()` で取るため、畳んだ行より前に畳まれない 1 件があると「出さない」のボタンを取る（:267 の後は Enter で印を付けてしまう）。`web/src/__tests__/st25-open.test.tsx:47` の `detailTexts` は `<li>` の textContent を読むので、ボタンの文字が混ざる（:62-65・:105-107 は `toContain` / `toMatch(/^…/)` なので先頭の時刻は崩れないが、:107 の `not.toContain("（")` は「出さない（滞在の印）」の行なら落ちる）。
    どちらも Task 9.1 の検証（tasks.md:124 の `day-timeline.spec.ts` と `npx vitest run`）が走らせるので、気づかないまま通ることは無い。Story の範囲を越えるほど高くはない
  - 条件 3: `follows` は null
  - 条件 4: `rests_on`（D15・D32・Q2・Q3・Q4）で足りる。ボタンの振る舞い（D25（仮）の件数 0 の読み直し・D17（仮）の 409 と `'user'` → `'user:span'`）は「畳んだ行の中の 1 件と同じボタン」として引き継ぐだけで、それらが変わっても D33 の置き場の決定は崩れない。D31（否 → Q4 で D32）はまとめのボタンの話で、畳まれない 1 件には関わらない
  - 別件（D33 の置き場とは別。D15 の 1 件のボタン全体に当たる）: `/day/records` は 2 台の PC から届いた同じ訪問を `(event_time, url)` で 1 行に畳み、代表の 1 件だけを返す（`crates/server/src/day_records.rs:455-470` `fold_visits`、:531）。1 件のボタンは代表の識別子にだけ印を付けるので、もう 1 台の同じ訪問の記録は印の無いまま残り、画面は「出さない」と出しても衛星の読み出し（ST45）で外へ出うる（`exported`）。design・spec・tasks に、これを扱う記述が無い（`grep -n '訪問\|fold_visits\|代表\|2 台'` で該当なし）。畳まれない 1 件のボタンでも畳んだ行の中の 1 件でも同じように起きるので、D33 の否の理由にはしない。spec の席で別に扱う必要がある

## D35
- 判定: 確か
- 根拠: 条件 1〜4 を満たす。
  - 条件 1（失うもの）: 失うものは無い。`chosen` は、離席の記録の一方への付け外しを対のもう一方へ広げるだけ（`crates/server/src/withhold.rs:683-702` `idle_pair`、`:705-716` `companions` を `withhold_with_action`（:784-796）と `release`（:844-846）が呼ぶ）。台帳は記録ごとに 1 行（`put_user_mark` → `ledger`）。印の付き方は厳しい側にだけ広がる。
    対を探す鍵（利用者・`device_id`・`event_time`・`transition` が逆）は、読み出しが離席の行を組むときの対の取り方（`crates/server/src/day_records.rs:418-428` `normalize_all` の `(device_id, event_time)`）と、収集アプリが戻った記録に離席の始まりを入れること（`crates/collector-windows/src/engine.rs:572-574` `leave_record(since, …)`）と同じ。画面に出る行と印の付く対はずれない。
    後から届いた対は、保存と同じトランザクションの中で継ぐ（`crates/server/src/lib.rs:2124-2129` → `withhold.rs:977-1022` `inherit_idle_pair_mark`）。この処理はどちらの向き（離席した・戻った）にも効き、継ぎを待つ間に印の無い時間は無い。
    離席の記録は滞在の印の範囲（D13）に入らないので、`'user:span'` との組み合わせ（D17 の件数 0）は起きない。停止（`powered-off`）は 1 件の記録で行になる（`day_records.rs:233-239`）ので、対の族はほかに無い。そろえる段を外しても印の列と台帳はそのまま使える（`uncaptured` / `discarded` / `exported` / `rewrite-all` のどれにも当たらない）。衛星の読み出しは ST45（design.md D10）
  - 条件 2（代償）: 照会が 1 つ増えるだけで、Task 11.1 の中で閉じる。錠は離席の記録のときだけ取る（`withhold.rs:982-989`）。`docs/requirements.md`・`docs/stories/ST24.md` は main から変わっていない（`git diff --stat $(git merge-base HEAD origin/main) HEAD -- docs/requirements.md docs/stories/ST24.md` が空）
  - 条件 3: `follows` は null
  - 条件 4: `rests_on`（D34・Q5・D29・D30）で足りる。離席の記録は時間帯の印を持たないので、D20・D21 の上には立たない。後から届いた対を継ぐ処理は、D20 の判定（時間帯）を使わずに対の印だけを見る（`withhold.rs:996-1004`）

## D36
- 判定: 確か
- 根拠: 条件 1〜4 を満たす。
  - 条件 1（失うもの）: 失うものは無い。`chosen` は、`GapRow`（`web/src/DayView.tsx:96-103`）にボタンを置かないという画面の置き場の決定だけで、API・DB・台帳は変えない。`GapRow` は記録の識別子を持たない（`web/src/timeline.ts:52-53` の `Gap`）。
    同じ記録は、時刻順の記録の行（`isMarkable` は `background` 以外の全部。`web/src/timeline.ts:291`）で付けられる。時刻順の記録は、開いた行の範囲（`DayView.tsx:263` の `from` / `to` に `entry.start` / `entry.end`）で読み出され、離席の行の記録の時刻は離席の始まり（D35 の根拠と同じ）。
    後から一覧の行にボタンを足しても、失うものは無い
  - 条件 2（代償）: 画面の置き場だけで Task 11.2 の中で閉じる。要件の本文は変えない。spec（`specs/browsing-views/spec.md:39`）に「置かない」と明記してあり、Q5 の答え（時刻順の記録の行に置く。同 :37）とも合う。
    補足（否の理由にはしない）: 「同じ記録は、その時間を含む行を開けば出る」は、ほぼどこでも成り立つ。例外は 2 つ。1 つは design に書いてある「消した」の行。もう 1 つは、「消した」の時間を差し引いた端に残る短い区間（`openspec/specs/browsing-views/spec.md:209-210`。「記録なし」の行にならない）。
    `placeGaps` はこの 2 つを「どの行にも入らない」として扱う（`web/src/timeline.ts:108-109`・:120-125）。そこに入る記録は、離席に限らず、前景などどの種類でも、画面のどの行からも付けられない。D36 に固有の穴ではない
  - 条件 3: `follows` は null
  - 条件 4: `rests_on`（D34・Q5）で足りる。ボタンの形（D33）には立たない（置かない決定なので）

## D37
- 判定: 確か
- 根拠: 条件 1〜4 を満たす。
  - 条件 1（失うもの）: 失うものは無い。紐づけ先の一覧は `feelings::stay_family`（`crates/server/src/feelings.rs:674-706`）。画面と同じ `resolve_stay`（:457-472）を使い、同じ生きている滞在に着くものだけを残す。
    この一覧を、付ける（`withhold.rs:801-833`）・外す（:897-913）・後から書いた気分の継承（:937-970）が同じに使う。付ける向きは印の無い気分に広がるだけなので、厳しい側になる。
    外す向きは、画面の欄が「出さないを外す」を出すときだけ押せる。欄は箱の記録の全部に印があるときだけ「出さない」と出し（`web/src/DayFeeling.tsx:84-86` の `every`、`DayView.tsx:374`）、本人が見ている箱より外は外さない。
    吸収が作り直しで変わっても印は記録ごとに残る。分かれた側はそれぞれの行で印ありと出るので、書いたときの滞在ごとに戻しても印と台帳はそのまま使える（`uncaptured` / `discarded` / `exported` / `rewrite-all` のどれにも当たらない）。吸収の後に印の無い気分が入る隙は ST45 へ申し送ってある（`docs/handoff/ST45.md:45`）
  - 条件 2（代償）: 照会が数回増えるだけで、Story の範囲の中で閉じる。spec の要件（`specs/data-sensitivity/spec.md:369`）は「同じ紐づけ先」の解釈を書き足すだけで、`docs/requirements.md` は変えない
  - 条件 3: `follows` は null
  - 条件 4: `rests_on`（D30）で足りる。気分は滞在の印の範囲（D13）に入らないので、D17・D21 の上には立たない

## D38
- 判定: 否
- 根拠: 条件 4（`rests_on` に無い土台の決定がある）。条件 1〜3 は満たしている。
  - 条件 1（失うもの）: いまは失うものが無い。1 件ずつ保存する取り込みは、保存と同じトランザクションで継ぐ（`crates/server/src/lib.rs:2135-2140` → `withhold.rs:1031-1069` `inherit_fold_mark`）。印の付け外しと同じ錠（:1038）を取るので、同時の付け外しとも食い違わない。
    書庫は格納の後の見回りで継ぐ（`crates/server/src/stay_store.rs:1081-1092`・:1122-1123 → `withhold.rs:1077-1108` `inherit_fold_marks`）。見回りが落ちたときは、`read` の台帳を書かずに次の周で読み直す（`crates/server/src/archive/worker.rs:1830-1845`・:2672-2693）。
    格納から見回りまでの間は印なしで読めるが、衛星の読み出しは ST45（design.md D10）なので、いま外へ出るものは無い。この隙は `docs/handoff/ST45.md:46` に申し送ってある。継ぐ段を外しても印の列と台帳はそのまま使える（`uncaptured` / `discarded` / `exported` / `rewrite-all` のどれにも当たらない）
  - 条件 2（代償）: Story の範囲で閉じ、要件の本文は変えない。補足: `inherit_fold_mark` は、滞在以外の行なら、仲間が無いときでも利用者ごとの錠を取る（`withhold.rs:1038` が `fold_group` より前）。そのため、同じ利用者の取り込みどうしも、この段から commit まで順番に待つ。`cost` は「印の付け外しと待ち合う」としか書いておらず、取り込みどうしの待ちを書いていない。高くつくほどではないと見て、否の理由にはしない
  - 条件 3: `follows` は null
  - 条件 4（否の理由）: `chosen` の 2 つの部分が、`rests_on`（D35 だけ）に無い仮の決定の上に立っている。
    1. 「時間帯の印だけの行は 1 件の印へ上げる（付けた時刻は動かさない）」は、D21（仮）の「1 件の印は時間帯の印の上に重ねる・二度目の印は付けた時刻を変えない」と同じ規則。design 自身も「付けるときの D21（仮）と同じ」と書いている（design.md:225）。コードも同じ規則を写している（`withhold.rs:1043-1053`・:1091-1092 の `COALESCE(withheld_at, now())` と `withheld_by = 'user:span'` の上書きは、`put_user_mark` の :727-728 と同じ）。D21 が反転して 1 件の印を時間帯の印に重ねなくなると、継ぐときだけ上げることになり、付けるときと食い違う
    2. 「書庫の格納は格納を commit した後の見回りでまとめて継ぐ」とその隙（格納から見回りまで印なしで読める）は、D20（仮）の書庫の置き場（格納の直後の見回りで印を付ける。design.md:124）をそのまま使っている。design も「D20（仮）の書庫の位置と同じ隙間」と書いている（design.md:226）。D20 の置き場が変われば、D38 の書庫の継ぎ方と、`cost` に書いた隙も変わる
    `rests_on` に D21・D20 を足すこと（D35 は「同じ形」の例えで、土台ではない）。あわせて、`cost` に「同じ利用者の取り込みどうしが、印の錠で待ち合う」を書くこと

## D39
- 判定: 確か
- 根拠: 条件 1〜4 を満たす。
  - 条件 1（失うもの）: 失うものは無い。`chosen` は、`release_stay`（`crates/server/src/withhold.rs:478-523`）がいまする動きそのもの。外す範囲の時間帯に `released_at` を書き、滞在の今の時間の外にはみ出す部分を、元の `stay_id` のまま新しい有効な時間帯として足し直す（:508-522）。
    外れるのは、どの有効な時間帯とも重ならない行だけ（:524-528 の `alive`。D18（仮））なので、外の時間の位置は `'user:span'` のまま残る。厳しい側にだけ倒れるので、外へ出るものは増えない。衛星の読み出しは ST45 なので、いま外へ出るものは無い（design.md D10）。
    残した時間帯の行・印・台帳は書き換えずに残るので、反転（外の部分も外す・滞在を指さずに時間帯ごと外す口を足す）をしても、取り戻せないものは無い（`uncaptured` / `discarded` / `exported` / `rewrite-all` のどれにも当たらない）。
    実行して確かめた: `scripts/quiet-run t39 -- cargo test -p ashiato-server st24_settle_release_of_a_shrunk_stay` で 1 本 ok（`withhold_tests.rs:3642`）。10:00〜12:00 で付けた滞在を同じ識別子のまま 10:00〜11:00 に縮めてから外すと、10:30 の位置は外れ、11:30 は `user:span` のまま残る。11:30 を 1 件で外すと 409 になり、`stays` は空。
    抜け道もある: 縮んだ外の時間に後から今読める滞在 Y が入ると、作り直しが Y に `'user:span'` を付ける（D19（仮））。Y を外すと、`stay_id` が Y と違い、`'user'` の印を持つ今読める滞在を指さない時間帯として、残した時間帯も切られる（:489-494）。Y に 1 件で付けていても、外すといったん `'user:span'` に移る（D17（仮））ので、もう一度外せば同じように切られる。
    つまり「外す手段が無い」のは、design.md:237 の `cost` に書いてあるとおり、その時間がどの今読める滞在にも入らない間だけ。閉じ込められたままにはならない
  - 条件 2（代償）: 高くつかない。いまある振る舞いを説明（`withhold.rs:472-473`）と試験で固定しただけで、新しい処理は無い。要件の本文は変えない（`git diff --stat $(git merge-base HEAD origin/main) HEAD -- docs/requirements.md docs/stories/ST24.md` が空）。
    PERM-9（外す向きは明示の確認）と扉 #15（厳しい側の既定）にも反しない。外す確認の文が示す範囲（今の滞在の時間）より狭く外すだけなので、確認の範囲を越えて外へ出すことは起きない
  - 条件 3: `follows` は null
  - 条件 4: `rests_on`（D17・D18）で足りる。土台は 3 つあり、どれも D17・D18 にある。
    1. 今の時間の部分だけをやめ、外を足し直す規則は D17（仮）
    2. 時間帯に重なる行は外さない判定は D18（仮）
    3. 409 の `stays` を今読める滞在に限る規則は D17（仮）の本文（design.md:107）
    残りの 2 つは土台にならない。
    - 画面が `'user:span'` の記録に外すボタンを出さないこと（D32・Q4）は、本人の答え。D39 が反転しても変わらない
    - 作り直しの印（D19（仮））は、上の抜け道に関わるだけ。D19 が「後のまとまりで付ける」に反転しても、残した時間帯は有効なまま後から付くので、D39 の残す決定は崩れない
