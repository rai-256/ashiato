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
