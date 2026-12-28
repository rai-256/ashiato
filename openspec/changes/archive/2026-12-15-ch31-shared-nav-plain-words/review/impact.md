# impact-review — ch31-shared-nav-plain-words

seen: IMP-01 medium, IMP-02 low

## R1 — D3 の根拠が、試験ではなく文言の定義を指している
- 対象: impact.dependencies[D3].evidence（E4）／ impact.findings[IMP-02].evidence
- 種類: 根拠
- 指摘: D3 は「リンクの文字が『1 日の画面へ』と思って照らす試験」が依存だと言う（holds: no）。E4 は `web/src/messages.ts:306` の定義の行で、照らす側ではない。実際に文字を照らしているのは `web/src/__tests__/st25-routes.test.tsx:60-64`（`link.textContent).toBe("1 日の画面へ")`）で、web/e2e と tools/recording には「1 日の画面へ」は 1 件も無い（grep 済み）。who も「操作」としか書かれず、名前が出ていない。IMP-02 は「e2e と録画のスクリプト」の話として書かれているが、確実に落ちるのは vitest 側。
- 直し方の案: E4 を st25-routes.test.tsx:64 に差し替え、who にその試験の名前を書く。
- 処置: fixed: E4 を st25-routes.test.tsx:64 に差し替え、D3 の who に試験の名前を書いた

## R2 — 確実に落ちる vitest の文字の照らしが依存に無く、IMP-02 が「見込み」止まり
- 対象: impact.dependencies / impact.findings[IMP-02].text・unknowns
- 種類: 依存の見落とし
- 指摘: T3 が変える文字を、vitest が直接照らしている。`web/src/__tests__/DayView.test.tsx:99,145,148`（「この一覧は 半径 100 m / 10 分 で作った」）、`achievement-panel.test.tsx:13,22,27`（「分母」）、`archive-heading.test.tsx:55`（`status_500`）。どれも依存表に無く、IMP-02 は「落ちうる」「通る見込み」と書いている。文言の置き換えは spec の要件そのものなので、これらは「落ちうる」ではなく書き換えが要る。tasks 9.1 が vitest を全部走らせるので手当ては実在するが、依存と IMP-02 の text はそれを言っていない。
- 直し方の案: D を足して上の 3 試験を who に挙げ、IMP-02 の「見込み」を「書き換えが要る」に直す。
- 処置: fixed: D9（単体試験 3 本）と根拠 E20・E21 を足し、IMP-02 を「書き換えが要る」に直した

## R3 — day-timeline の「360×640 で 6 行以上」が、並びの行で下がる影響を見ていない
- 対象: impact.targets[T1] / impact.findings（IMP-01 と同じ型の帰結）
- 種類: 依存の見落とし
- 指摘: `web/e2e/day-timeline.spec.ts:119-131` は 360×640 の画面の上端から数えて、行が 640 px 以内に 6 行以上入ることを測る。並びは帯の下・見出しの上に 1 行足される（design.md:27 と spec のシナリオ）ので、1 日の画面でも先頭の行が並びの行のぶん下がる。DayView の自前の行き先の行（178–183）は外れるので差し引きは未測だが、分析は IMP-01 で稼働状況の格子だけを挙げ、1 日の画面の同じ測りを挙げていない。tasks.md:35 はこのファイルの Scenario のうち行き先 3 本だけを直すと書いていて、この試験は「測る値は変えない」側にいる。
- 直し方の案: D を足して 6 行の試験を who に挙げ、IMP-01 の deps か別の IMP で、1 日の画面の差し引きを実測する verify を置く。
- 処置: fixed: D10（day-timeline の 6 行の試験・holds unknown）を足し、IMP-01 の題・本文・deps・verify に 1 日の画面を含めた

## R4 — overview と situations の「できなくなること」が lost の 3 件目を落としている
- 対象: impact.overview・impact.situations[normal].cannot・impact.situations[recovery].cannot
- 種類: 言い切り
- 指摘: overview は「できなくなることは 2 つ」と数え、normal.cannot は「失敗の名前と形の確認の手順」だけを挙げる。一方 `lost` には「達成の表の線が 90.25 のように小数まで見える」が 3 件目にある。overview の「2 つ」はそのうち 1 つ（格子）が lost でなく IMP-01 のものなので、数が合って見えるが、小数の件は overview・cannot のどちらにも出ない。
- 直し方の案: overview と normal.cannot に「線の小数を見ること」を足すか、「2 つ」と数えるのをやめる。
- 処置: fixed: overview で数えるのをやめ、線の小数を overview と normal.cannot に足した

## R5 — IMP-01 の「実寸では既に予算を超えている」は古い見積りで、根拠が弱い
- 対象: impact.findings[IMP-01].text・evidence（E5）／ impact.dependencies[D5]
- 種類: 根拠
- 指摘: E5 は `archive-layout.spec.ts:159` の `test.fail` の理由の文字列（「ST02 の 640 px の土台が実寸で超えている」）で、コメントの数値（約 63 px 超え）は 2026 年 10 月の見積りで今の実測ではない。しかもこの試験が測るのは 800 px 側（`toBeLessThanOrEqual(800)`）で、IMP-01 の text が言う「実寸では今も予算を超えていて」は 640 px の土台の話と混ざる。unknowns に「並びの高さは測っていない」はあるが、「今も超えているか」を確かめていない旨は無い。severity は medium のまま妥当だが、text は断定を弱める必要がある。
- 直し方の案: 「今も」を「ST13 の時点の注記では」に直し、unknowns に「今の実寸は測っていない」を足す。
- 処置: fixed: IMP-01 の本文から「今も超えている」を外し、unknowns に今の実寸を測っていないことを足した。D5 の assumes を 800 px の試験の中身に直した

## R6 — 戻るで書きかけが消えることが `lost` に無い
- 対象: impact.lost / impact.memory[one_way_door 1 件目]
- 種類: 閉じ方
- 指摘: memory には「ブラウザの戻るは今と同じ」と書き、design.md:77,139 は戻るでは確かめないと決めている。だが、この change が「離れる操作を止める確かめ」を入れた結果、確かめが付く経路（並び・前後の日など）と付かない経路（戻る）が並ぶ。本人には「確かめが出る画面なのに戻ると消える」という差が新しく生まれる。lost は 3 件とも文言の話で、この差は失うものとして載らず、harm の対象にも入っていない。
- 直し方の案: lost に「戻るでは確かめない」を足し、harm.when に携帯の戻る操作で書きかけが消える場面を書く（本人が書く量は unknown に移す）。
- 処置: kept: 戻るで消えるのは今と同じで、変更の前にできたことが失われるわけではないので lost には載せない。思い込みやすい差は scope.residual に書き足し、要点 feel.3（変更困難・直感注意、GO の前に確かめてほしい点）と Q6 の代償にも出ている
