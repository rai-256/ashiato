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
