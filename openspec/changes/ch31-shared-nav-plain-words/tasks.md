# CH31 実装タスク — 画面の共通の行き先と、画面に出る作り手の言葉を直す

読む順: `proposal.md` → `design.md`（D1〜D14）→ `specs/`（browsing-views・collection-coverage・subjective-log・external-ingestion）→ このファイル →
`docs/changes/CH31.md`（依頼の逐語・壊してはいけないもの・完了の判定）→ `web/src/Root.tsx` → `web/src/messages.ts`。

この仕様は深掘り（`deep.md`）の推奨の答えで先に書いた。本人の答えが推奨と違えば、上流がこのファイルを直してから下流に渡る。

## Global Constraints

- **触ってよいのは** `web/src/**`・`web/e2e/**`・`docs/ui-direction.md`・`docs/changes/CH31.md`・`tools/recording/scenarios.d/<YYYYMMDDHHMM>_ch31.json`（新しいファイル）・`tools/recording/ch31/**`・`openspec/changes/ch31-shared-nav-plain-words/**` だけ。
  サーバ（`crates/`）・API の型と契約（`docs/openapi.json`）・移行・収集アプリ・`openspec/specs/` に触れない。達成の判定の計算（サーバの `coverage.rs`）を変えない（design D7）
- **衛星の節の文言と承認の欄を変えない**（`SatellitesPanel.tsx`・`SatelliteApprovals.tsx`・`messages.ts` の衛星の鍵。依頼の範囲外で、走っている ST45 が同じ節の文を直す）。上の帯（`UpdateBand`・`ApprovalBand`）の中身と位置も変えない
- **振る舞いの期待を緩めない**: 既存の試験で直してよいのは、変えた文言（行き先の文字・達成の表の見出しと数値・基準の文・形の確認の知らせ・失敗の文・引き継ぎの添え書き）と、外した自前の行き先の `data-testid` を照らしている箇所だけ。
  `web/e2e/archive-layout.spec.ts` の `test.fail`（640 px の土台が実寸で超えている。followup ST02）は外さない
- **新しい e2e は `web/e2e/ch31-*.spec.ts` に置く**（共有の台本の末尾に書き足さない）。印は `// Scenario: <名前>`（specs の名前を一字一句）。アサートするのは数値と経路（`boundingBox`・`scrollWidth`・`document.activeElement`・可視・URL）で、スクリーンショットの比較は使わない
- **携帯の幅（360 × 640 CSS px）と PC の幅（1,280 × 800 CSS px）の両方で崩れないこと**を、並び・ログイン画面・確かめの e2e で測る
- 文言は `messages.ts` に置く（画面の部品に文字を直書きしない）。新しく書く文言にも specs の「画面に作り手の言葉を出さない」の (1)〜(5) を当てる
- **長いコマンドは `scripts/quiet-run`**（e2e は `tools/stack.sh up` を立てるので数分かかる。1 回で待つ）。直している途中は `絞った検証:` を先に走らせる

## Task 1: 共通の行き先の並びを作り、どの画面にも同じ位置に置く

- [ ] 1.1 `web/src/SiteNav.tsx` を作り、`Root.tsx` が上の帯（`Bands`）のすぐ後・各画面の前に描く（design D1）。中身は「今日」（`#/day/`）・「稼働状況」（`#/coverage`）・「マスタ管理」（`#/master`）・「設定」（`#/settings`）をこの順で 1 行。
  今いる画面は `Root` がアドレスから決めて渡し（design D3 の表。気分を書く画面と暦に無い日付ではどれでもない —— D4）、`<span aria-current="page">` に太字（600）と下線で出す。リンクは 24×24 px 以上・フォーカスの輪郭（`FOCUS_ATTR`）・360 px で 1 行・高さ 48 px 以下（design D2）。
  幅 768 px 未満では `@media (max-width: 767.98px)` で並びを画面の下端に固定し（リンクの高さ 44 px・4 つで幅を等分）、`body` に並びの高さぶんの `padding-bottom` と `scroll-padding-bottom` を置く（design D15。DOM の順は帯の後のまま）。
  `DayView.tsx`・`App.tsx`・`MasterView.tsx`・`SettingsView.tsx` の自前の行き先と、`Root.tsx` の暦に無い日付の画面の「今日へ」のリンクを外し、`App.tsx` の「設定への入口（仮 —— 入口を決め直すのは ST25）」のコメントを入口ごと消す。`Root.tsx` の「入口を決め直すのは ST25」のコメントも今の形に直す。`messages.ts` の使わなくなった鍵（`coverage.toDay` など）を消し、並びの文言を `nav` の鍵に置く。
  今いる画面の決め方を `web/src/__tests__/site-nav.test.tsx` で表のとおりに確かめ（今日の日付は `todayInTz` を固定して渡す）、外した行き先を見ていた `app.test.tsx`・`st25-routes.test.tsx`・`DayView.test.tsx`・`master-view.test.tsx`・`SettingsView.test.tsx` を並びの行き先に合わせて直す。
  検証: `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` rc=0
  検証: `bash -c '! grep -rn "入口を決め直すのは ST25" web/src'` rc=0
  絞った検証: `bash -c 'cd web && npx vitest run src/__tests__/site-nav.test.tsx src/__tests__/st25-routes.test.tsx src/__tests__/app.test.tsx'` rc=0
- [ ] 1.2 `web/e2e/ch31-nav.spec.ts` を作る。並びの Scenario を本物のブラウザで確かめる（どの画面も、ログインした状態で `#/day/`・`#/day/2026-09-12`・`#/day/2026-13-45`・`#/coverage`・`#/master`・`#/master/places`・`#/settings`・`#/settings/satellites`・`#/feel`・暦に無い日付の `#/feel/…` を開く）:
  Scenario: どの画面にも同じ 4 つの行き先が同じ順で並ぶ（並びの外に `href` がちょうど `#/day/`・`#/coverage`・`#/master`・`#/settings` のリンクが無いことも見る。上の帯のリンク・前後の日・日付つきのリンクは数えない）・
  Scenario: PC の幅では、並びは帯の下・見出しの上の同じ位置にある（1,280。`boundingBox` の上端の大小と、並びの左端の x が画面の間で同じ。見出しの無い画面は本体の最初の要素と比べる）・
  Scenario: 携帯の幅では、並びは画面の下に固定され、スクロールしても動かない（360 × 640。頁の最後までスクロールする前と後で、並びの下端が画面の下端から 1 px 以内・左端 0・幅が画面の幅・リンクの高さ 44 以上・4 つのリンクの幅の差 1 px 以内）・
  Scenario: 並びの位置は幅 768 px を境に切り替わる（稼働状況を 767 × 640 と 768 × 640 で開き、頁の最後までスクロールする前と後で並びの下端を測る。767 は前後とも画面の下端から 1 px 以内、768 はスクロールの前に帯の下・見出しの上で、後には下端に無い）・
  Scenario: Tab の順は、どの幅でも帯・並び・本文（360 と 1,280 で 1 日の画面の先頭から Tab を押し、`document.activeElement` の順を見る）・
  Scenario: 携帯の幅で、下の並びは中身を隠さない（360 × 640。頁の最後までスクロールして本文の最後の要素の下端 < 並びの上端。設定の画面では本文の最後のフォーカスできる要素まで Tab で移り、その中心で `document.elementFromPoint` がその要素自身かその子孫を返す。気分を書く画面では、ひとことの欄・送り直しのボタン（送りを `page.route` で落として送り直しを待たせる）・離れる前の確かめの 2 つのボタンへ Tab でフォーカスを移し、それぞれの中心で `document.elementFromPoint` がその要素自身かその子孫を返す）・
  Scenario: 並びのリンクは 24 px を下回らず、横に揺れない（輪郭は既存の `FOCUS_ATTR` の e2e と同じ測り方）・Scenario: 並びから各画面へ移れる・Scenario: ログインしていない画面には並びが無い・
  Scenario: 今いる画面はリンクでなく、太字と下線で出る・Scenario: 過去の日を見ているときは「今日」で今日へ戻れる・Scenario: 場所のタブと衛星の節でも今いる画面が分かる・Scenario: 暦に無い日付と気分を書く画面では 4 つともリンク・
  Scenario: 稼働状況から 1 日の画面へ移れる・Scenario: 1 日の画面から設定へ移れる・Scenario: 共通の行き先の並びの行は 48 px を超えない（360 と 1,280 の両方で、並びの `boundingBox` の高さが 48 以下で、4 つのリンクの上端の差が 2 px 以内 = 1 行）。
  `web/e2e/day-timeline.spec.ts` の Scenario: 1 日の画面から稼働状況へ移れる・Scenario: 1 日の画面からマスタ管理へ移れる・Scenario: 開く操作と行き先は 24 px を下回らない は、並びの中のリンクを指すように直す（照らす先だけを直し、測る値は変えない）。
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-nav.spec.ts day-timeline.spec.ts surface.spec.ts st38-approvals.spec.ts st59-change-secrets.spec.ts'` rc=0
  絞った検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-nav.spec.ts'` rc=0
  検証: `bash -c 'for s in "どの画面にも同じ 4 つの行き先が同じ順で並ぶ" "PC の幅では、並びは帯の下・見出しの上の同じ位置にある" "携帯の幅では、並びは画面の下に固定され、スクロールしても動かない" "並びの位置は幅 768 px を境に切り替わる" "携帯の幅で、下の並びは中身を隠さない" "Tab の順は、どの幅でも帯・並び・本文" "並びのリンクは 24 px を下回らず、横に揺れない" "並びから各画面へ移れる" "ログインしていない画面には並びが無い" "今いる画面はリンクでなく、太字と下線で出る" "過去の日を見ているときは「今日」で今日へ戻れる" "場所のタブと衛星の節でも今いる画面が分かる" "暦に無い日付と気分を書く画面では 4 つともリンク" "稼働状況から 1 日の画面へ移れる" "1 日の画面から設定へ移れる" "共通の行き先の並びの行は 48 px を超えない"; do grep -qF "// Scenario: $s" web/e2e/ch31-nav.spec.ts || { echo "無い: $s"; exit 1; }; done'` rc=0

## Task 2: 気分を書く画面の戻る道と、離れる前の確かめ

- [ ] 2.1 `FeelView.tsx` に「← M 月 D 日の一覧へ戻る」（書いている日の `#/day/YYYY-MM-DD`。日付なしで開いたときは対象にした暦の今日）を見出しの上に置く。暦に無い日付の画面（`FeelInvalid`）には置かない。
  送っていない入力の判定（specs の (1)〜(3)）と、画面の中の確かめ（`role="alertdialog"`。「捨てて移る」44×44 px・「このまま残る」24×24 px・出したら「このまま残る」へフォーカス・Escape は残る・(3) が届いてほかに無くなれば閉じて移る）を作る（design D5）。
  確かめの文と添え書きは design D5。確かめを掛けるのは、気分を書く画面にいる間の共通の並びのリンク・「一覧へ戻る」・前の日へ・次の日へ・暦の日・上の帯のリンク・ログアウト（design D6）。並び・帯・ログアウトは `Root`・`session.tsx` が描くので、気分を書く画面にいる間だけそれらの押下を `FeelView` が受け取れる口（「離れる前に聞く」関数を 1 つ置き、並び・帯・ログアウトがそれを呼ぶ）を作る。
  送っていない入力があるときだけ `beforeunload` を登録する。ブラウザの戻るには掛けない。
  ひとことの欄から外れたときに送る今の振る舞い（FR-36）と、押した値・ひとことを消さない決まりは変えない。`web/src/__tests__/FeelView.test.tsx` に判定の (1)〜(3) と、送っていない入力が無いときに確かめを出さないことを足す。
  検証: `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` rc=0
  絞った検証: `bash -c 'cd web && npx vitest run src/__tests__/FeelView.test.tsx src/__tests__/FeelViewParts.test.tsx'` rc=0
- [ ] 2.2 `web/e2e/ch31-feel-leave.spec.ts` を作る（届かない・応答が遅れるは `page.route` の差し替えで作り、DB に書く工程は既存の `feel-ch01.spec.ts` と同じく乱数で選んだ遠い日を使う）:
  Scenario: 気分を書く画面から、その日の 1 日の画面へ戻れる・Scenario: 日付を含まないアドレスで開いたときは、今日の 1 日の画面へ戻る・Scenario: 戻るリンクは 24 px を下回らず、フォーカスが見える（360 と 1,280 の両方）・Scenario: 暦に無い日付の気分の画面には戻るリンクが無い・Scenario: 快–不快を押す前に書いたひとことがあると、移る前に確かめる・Scenario: 「このまま残る」と Escape では移らず、何も消えない・
  Scenario: 「捨てて移る」を選ぶと移る・Scenario: 上限を超えたひとことがあると、移る前に確かめる・Scenario: 送り直しを待つ記録があると、移る前に確かめる（前の日へ・次の日へ・暦の日・ログアウト）・Scenario: 送っていない入力があると、タブを閉じる前にブラウザが確かめる（`page.on("dialog")` で `beforeunload` の型を見る）・Scenario: 送っている途中の記録が届けば、確かめを閉じて移る・Scenario: 送っていない入力が無ければ、すぐ移る・Scenario: 確かめの操作の大きさとフォーカス。
  移らないことはアドレス（`page.url()`）と見出しで、移ったことは行き先の画面の `data-testid` で見る。「12 月 4 日」は乱数で選んだ日に置き換えてよい（文の形「← M 月 D 日の一覧へ戻る」は変えない）。
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-feel-leave.spec.ts feel.spec.ts feel-ch01.spec.ts feel-limits.spec.ts feel-parts.spec.ts day-feeling.spec.ts'` rc=0
  絞った検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-feel-leave.spec.ts'` rc=0
  検証: `bash -c 'for s in "気分を書く画面から、その日の 1 日の画面へ戻れる" "日付を含まないアドレスで開いたときは、今日の 1 日の画面へ戻る" "戻るリンクは 24 px を下回らず、フォーカスが見える" "暦に無い日付の気分の画面には戻るリンクが無い" "快–不快を押す前に書いたひとことがあると、移る前に確かめる" "「このまま残る」と Escape では移らず、何も消えない" "「捨てて移る」を選ぶと移る" "上限を超えたひとことがあると、移る前に確かめる" "送り直しを待つ記録があると、移る前に確かめる" "送っていない入力があると、タブを閉じる前にブラウザが確かめる" "送っている途中の記録が届けば、確かめを閉じて移る" "送っていない入力が無ければ、すぐ移る" "確かめの操作の大きさとフォーカス"; do grep -qF "// Scenario: $s" web/e2e/ch31-feel-leave.spec.ts || { echo "無い: $s"; exit 1; }; done'` rc=0

## Task 3: 稼働状況の達成の表を利用者の言葉と整数にする

- [ ] 3.1 `AchievementPanel.tsx` と `messages.ts` の `achievement` を直す: 見出し「ソース」「動いていた日」「対象の日」「必要な日（95 %）」、必要な日は API の `threshold` を `Math.ceil` で切り上げた整数（design D7。対象の日から計算し直さない）、収集を開始していないソースは「未開始」、開始していて対象の日が 0 のソースは「—」、
  合否の文「5 本すべてが対象の日の 95 % 以上」「対象の日の 95 % に届かないソースがある」、読み上げの名前「収集が動いていた日数」。`web/src/__tests__/achievement-panel.test.tsx` の文字の期待を直し、切り上げ（線 90.25 → 91、線 19 → 19）と「—」の場合を足す。
  ひとスクロールの勘定の試験（`one-scroll.test.tsx`・`archive-one-scroll.test.tsx`）は `App` だけを描いて数える形のまま通ることを確かめる（並びは `Root` にあるので勘定の外。design D1）。勘定の試験の頭の説明に「幅 360 では並びは画面の下に固定されて中身を押し下げないので、並びのぶんは何も引かない（並びが覆う下 48 px までは予算から差し引かない）。jsdom では並びを描かないので、そのまま数えている」を 1 行足す。
  `web/e2e/archive-layout.spec.ts` の 800 px の試験（幅 360）は、並びが`position: fixed` で通常のフローから外れて中身を押し下げないので、測り方を変えない（`test.fail` も外さない。design D1）。
  検証: `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` rc=0
  絞った検証: `bash -c 'cd web && npx vitest run src/__tests__/achievement-panel.test.tsx src/__tests__/one-scroll.test.tsx src/__tests__/archive-one-scroll.test.tsx'` rc=0
- [ ] 3.2 `web/e2e/ch31-coverage-words.spec.ts` を作る（達成の値は `page.route` で `/api/coverage/achievement` を差し替える。前例 `archive-layout.spec.ts` の `page.route`）:
  Scenario: 5 本の達成日数と合否が出る（表の読み上げの名前 `aria-label` が「収集が動いていた日数」であることも見る）・Scenario: 必要な日は線を切り上げた整数で出る（対象の日 95・線 90.25 → 「91」、対象の日 20・線 19 → 「19」）・Scenario: 対象の日が 0 のソースの必要な日は「—」（「0.00」が無いことも見る）。
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-coverage-words.spec.ts coverage-sources.spec.ts coverage-year.spec.ts archive-layout.spec.ts'` rc=0
  絞った検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-coverage-words.spec.ts'` rc=0
  検証: `bash -c 'for s in "5 本の達成日数と合否が出る" "必要な日は線を切り上げた整数で出る" "対象の日が 0 のソースの必要な日は「—」"; do grep -qF "// Scenario: $s" web/e2e/ch31-coverage-words.spec.ts || { echo "無い: $s"; exit 1; }; done'` rc=0

## Task 4: 形の確認を待つ知らせからコマンド名を外し、直し方を押したときだけ出す

- [ ] 4.1 `LatestArchive.tsx` と `messages.ts` の `archive.pendingShape` を直す: 箱の文は「形の確認を待っている書庫が N 冊あります」と「どうすれば？」（`<button aria-expanded>`。24×24 px 以上）。押したときだけ、**箱のすぐ下（箱の外）**に直し方（design D9 の文。道具の名前を含む）を出し、もう一度押すと畳む。
  箱の高さの上限（160 px）と、読めなかったこと・格納に失敗していることを省かない決まりは変えない。`web/src/__tests__/archive-heading.test.tsx` ほか箱の文字を照らす試験を直し、開いた・畳んだの両方で箱の宣言の高さが 160 以下であることを足す。
  検証: `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` rc=0
  絞った検証: `bash -c 'cd web && npx vitest run src/__tests__/archive-heading.test.tsx src/__tests__/archive-one-scroll.test.tsx'` rc=0
- [ ] 4.2 `web/e2e/ch31-archive-shape.spec.ts` を作る（`/api/archives/status` を `page.route` で形の確認待ち 2 冊に差し替える）:
  Scenario: 形の確認を待つ知らせにコマンドの名前が出ない・Scenario: 「どうすれば？」を押すと直し方が箱の下に出る（直し方の上端が箱の下端以上にあること・箱の `boundingBox` の高さが 160 以下であること・「どうすれば？」が 24×24 以上であることを、開いた・畳んだの両方で測る）・Scenario: 直し方を開いても、読めなかった書庫の知らせは省かれない。
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-archive-shape.spec.ts latest-archive.spec.ts archive-layout.spec.ts'` rc=0
  絞った検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-archive-shape.spec.ts'` rc=0
  検証: `bash -c 'for s in "形の確認を待つ知らせにコマンドの名前が出ない" "「どうすれば？」を押すと直し方が箱の下に出る" "直し方を開いても、読めなかった書庫の知らせは省かれない"; do grep -qF "// Scenario: $s" web/e2e/ch31-archive-shape.spec.ts || { echo "無い: $s"; exit 1; }; done'` rc=0

## Task 5: 1 日の画面の基準の文を利用者の言葉にする

- [ ] 5.1 `messages.ts` の `day.criteria`・`day.criteriaOthers`・`day.rowCriteria`・`day.criteriaLabel` を design D10 の形にする（一覧の上「滞在は、半径 R m の中に M 分以上とどまった時間です」、混ざる日はその後に「（一部の滞在は 半径 R2 m・M2 分）」、行「半径 R2 m・M2 分」）。出す場所と出す条件は変えない。
  `web/src/__tests__/DayView.test.tsx` の Scenario: 基準を変えて作り直すと一覧の基準の表示が変わる・Scenario: 基準の違う滞在が混ざると行に基準が添えられる の文字の期待を直す。
  `web/e2e/ch31-day-criteria.spec.ts` を作り、同じ 2 本を本物のブラウザで確かめる（1 日の並びの応答を `page.route` で、基準が 半径 50 m / 10 分 だけの日と、100 m と 50 m が混ざる日に差し替える。混ざる日の一覧の上の文は specs の字面「滞在は、半径 100 m の中に 10 分以上とどまった時間です（一部の滞在は 半径 50 m・10 分）」で見る。「で作った」の文字が無いことも見る）。
  サーバの `crates/server/src/stay_tests.rs` の同名の Scenario は API の値を見ているので触らない。
  検証: `bash -c 'cd web && npx tsc --noEmit && npx vitest run src/__tests__/DayView.test.tsx'` rc=0
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-day-criteria.spec.ts day-stays.spec.ts'` rc=0
  検証: `bash -c 'for s in "基準を変えて作り直すと一覧の基準の表示が変わる" "基準の違う滞在が混ざると行に基準が添えられる"; do grep -qF "// Scenario: $s" web/e2e/ch31-day-criteria.spec.ts || { echo "無い: $s"; exit 1; }; done'` rc=0

## Task 6: 画面から作り手の言葉を除き、全画面を検査で守る

- [ ] 6.1 読み出しと操作の失敗の文を design D8 の形にする: `messages.ts` の `failed(why)`・`…Failed(why)` の形の文すべて（稼働状況・達成・1 日の並び・記録・詳細・消える件数・個人属性・場所・居た所・気分 ほか。`grep -n "(why" web/src/messages.ts` で全部を挙げる）から括弧の中のエラーの名前を外し、
  何ができなかったかと何は失われていないかを残し、名前は文に添えた `<details>`（「詳しく」）の中に出す（共通の部品を 1 つ作り、各画面はそれを使う）。衛星の節の文は変えない（Global Constraints）。
  本人の記録の中身・本人が入れた値・取り込んだファイルの名前を出す要素に `data-user-content` を付ける（design D11。規則の外）。
  引き継ぎの添え書き（`grid.succeeded`）を、`/api/sources` から引いた表示名（引けなければ「前のソース」）にする（design D14）。稼働状況の空の文の「登録簿を確認してください」など、specs の (1)〜(5) に当たる文言をほかの画面からも探して直す。
  失敗の文・引き継ぎの添え書きを照らす既存の試験（`src/__tests__/` と `web/e2e/`。`grep -rln "status_\|を引き継ぎ\|登録簿" web/src/__tests__ web/e2e` で挙げる）を直す。
  検証: `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` rc=0
  絞った検証: `bash -c 'cd web && npx vitest run src/__tests__/app.test.tsx src/__tests__/DayView.test.tsx src/__tests__/master-view.test.tsx'` rc=0
- [ ] 6.2 `web/e2e/ch31-plain-words.spec.ts` を作る（design D11）。各画面を幅 360 px で開き、`document.body.innerText` から設定の衛星の節（`data-testid="satellites-section"`）と場所の候補の座標（`data-testid` を付けて囲む）を除いた文字に、D11 の表の正規表現のどれも当たらないことを見る。
  `data-user-content` の要素の文字も除く。画面: ログイン画面・1 日の画面（滞在と記録のある日）・暦に無い日付・稼働状況（`page.route` で、暫定の達成・対象の日 0 のソース・形の確認待ちの書庫・`c01-photo` を引き継いだソースを入れる）・マスタ管理の 2 つのタブ・設定・気分を書く画面。
  当たったときは、どの画面のどの文字が当たったかを失敗の文に出す。検査そのものが働くことを、当たる文字（`status_500`・`tools/x.sh`・`c01-photo`・`90.25`・`分母`）を差し込んだ頁で落ちることで同じファイルの中で確かめる。
  Scenario: どの画面の見える文字にも作り手の言葉が出ない・Scenario: 読み出しに失敗しても、エラーの名前は開くまで出ない（1 日の並び・稼働状況・達成・個人属性・場所の読み出しを `page.route` で 500 にし、出る文を specs の字面で見て、「詳しく」を開くと `status_500` が出る）・Scenario: 操作に失敗しても、エラーの名前は開くまで出ない（消える件数の数えを 500 に）・Scenario: 引き継いだソースは表示名で出る・Scenario: 引き継いだ元の表示名が分からなければ「前のソース」。
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-plain-words.spec.ts'` rc=0
  検証: `bash -c 'for s in "どの画面の見える文字にも作り手の言葉が出ない" "読み出しに失敗しても、エラーの名前は開くまで出ない" "操作に失敗しても、エラーの名前は開くまで出ない" "引き継いだソースは表示名で出る" "引き継いだ元の表示名が分からなければ「前のソース」"; do grep -qF "// Scenario: $s" web/e2e/ch31-plain-words.spec.ts || { echo "無い: $s"; exit 1; }; done'` rc=0

## Task 7: ログイン画面を中央に置く

- [ ] 7.1 `session.tsx` の `LoginForm` を design D12 の形にする（画面いっぱいの高さで縦横の中央・幅は最大 360 px・フォームの上に見出し「あしあと。」（`h1`）・`INPUT_FLOOR`（44 px）と配色は変えない）。
  `web/e2e/ch31-login.spec.ts` を作る: Scenario: ログイン画面は携帯の幅でも PC の幅でも中央にある（360 × 640 と 1,280 × 800 で、開いた直後のログインの枠（見出しを含む）の `boundingBox` の中心と画面の中心の差が縦横とも 2 px 以内・幅 360 以下・`scrollWidth` が画面の幅以下）・
  Scenario: ログイン画面に見出しがあり、入力欄とボタンは 44 px を下回らない（入力欄とボタンの `background-color` と `border-radius` を、ログインした後の設定の画面の合言葉の欄と主ボタンの値と比べる）。既存の `login.spec.ts`・`login-cookie.spec.ts` も通ることを確かめる。
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- ch31-login.spec.ts login.spec.ts login-cookie.spec.ts'` rc=0
  検証: `bash -c 'for s in "ログイン画面は携帯の幅でも PC の幅でも中央にある" "ログイン画面に見出しがあり、入力欄とボタンは 44 px を下回らない"; do grep -qF "// Scenario: $s" web/e2e/ch31-login.spec.ts || { echo "無い: $s"; exit 1; }; done'` rc=0

## Task 8: `docs/ui-direction.md` に「画面をまたぐ枠」の節を足し、録画のシナリオを置く

- [ ] 8.1 `docs/ui-direction.md` の末尾に節「## ★ 2026-12-05 画面をまたぐ枠（CH31）」を足す（design D13）。頭に「この節は、2026-10-12 の逐語のうち導線の置き場を、2026-12-05 の本人の依頼（CH31）で置き換える。骨格と表面は変えない」と書き、
  共通の行き先の並び（中身・順・位置 —— 携帯の幅（768 px 未満）では画面の下に固定、PC の幅では帯の下・見出しの上 —— ・今いる画面の示し方）・戻り方（気分を書く画面の「一覧へ戻る」と書きかけの確かめ）・画面に出してよい言葉の規則（D11 の 5 つと例外）を短く書く。既存の節の文（2026-10-12 の prompt 出力の逐語を含む）は 1 文字も変えない。
  検証: `bash -c 'grep -qF "## ★ 2026-12-05 画面をまたぐ枠（CH31）" docs/ui-direction.md && base=$(git merge-base origin/main HEAD) && git diff "$base" -- docs/ui-direction.md | grep -E "^-[^-]" | wc -l | grep -qx 0'` rc=0
- [ ] 8.2 確認バッチで前後の画面を見せる録画のシナリオを置く: `tools/recording/scenarios.d/<YYYYMMDDHHMM>_ch31.json`（`id: CH31-screens`・`story: CH31`）と `tools/recording/ch31/ch31-screens.rec.ts`。
  中身は、ログイン画面 → 1 日の画面 → 稼働状況 → マスタ管理の 2 つのタブ → 設定 → 気分を書く画面を、360 × 640 と 1,280 × 800 の両方で順に開いて各画面で `page.screenshot` を残し、並びの「今日」で戻る・気分を書く画面の「一覧へ戻る」・書きかけの確かめを 1 回ずつ操作する。
  アサーションは `ch31-nav.spec.ts`・`ch31-feel-leave.spec.ts` から写して弱めない。画面を開く工程はアドレスだけで進め、CH31 の部品が無くても開ける形にする（base の commit でも `scripts/record-run run <base>` で同じ画面を撮れるように。CH31 の部品を操作する工程は、部品が無ければ飛ばす）。
  検証: `python3 -c 'import glob,json;f=glob.glob("tools/recording/scenarios.d/*_ch31.json");assert len(f)==1,f;d=json.load(open(f[0],encoding="utf-8"));assert d[0]["id"]=="CH31-screens" and d[0]["story"]=="CH31";import os;assert os.path.exists(d[0]["spec"]),d[0]["spec"]'` rc=0
  検証（後の画面が撮れる）: `scripts/quiet-run rec -- scripts/record-run run HEAD --story CH31` rc=0
  検証（前の画面が撮れる）: `scripts/quiet-run rec -- bash -c 'scripts/record-run run "$(git merge-base origin/main HEAD)" --story CH31'` rc=0
  前の画面の録画の置き場（`record-run` の出力の動画の場所）を、`docs/changes/CH31.md` の「完了の判定」6 の行の後に「前の画面の録画: <場所>（<base の commit>）」の 1 行で書く（確認バッチは後の画面の録画を自動で添え、問いは完了の判定を引く）。
  検証: `bash -c 'grep -qE "^前の画面の録画: .+（[0-9a-f]{7,}）" docs/changes/CH31.md'` rc=0

## Task 9: 全体を走らせ、触ったのが予定のパスだけであることを確かめる

- [ ] 9.1 文言と行き先を変えたので、画面の試験を全部走らせる（ほかの Story の e2e が、外した行き先や変えた文字を照らしていないか）。落ちたら、Global Constraints の「振る舞いの期待を緩めない」の範囲で照らす先だけを直す。
  検証: `bash -c 'cd web && npx tsc --noEmit && npx vitest run && npm run build'` rc=0
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e'` rc=0
- [ ] 9.2 この change が触ったファイルが予定のパスの中だけであることを確かめる（作業ツリーの変更と未追跡のファイルも見る）。
  検証: `bash -c 'set -o pipefail; base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; ! printf "%s\n" "$files" | grep -vE "^(web/src/|web/e2e/|docs/ui-direction\.md|docs/changes/CH31\.md|tools/recording/scenarios\.d/[0-9]{12}_ch31\.json|tools/recording/ch31/|openspec/changes/ch31-shared-nav-plain-words/|docs/briefs/CH31|\.superpowers/|$)"'` rc=0

## 人間の確認待ち

**無し。** 画面の Scenario はすべて上の e2e（本物のブラウザ）が担保する。機械が再現できない物理（ロック・電池・本物の GPS・時間そのもの・実機）に当たるものは、この change に無い。
確認バッチの手順書が change ごとに聞く「触ってみて違和感は無かったか」で、本人は CH31 の録画（Task 8.2。360 px と PC の幅の各画面。確認バッチが自動で添える）と、`docs/changes/CH31.md` の「完了の判定」6 に書いた前の画面の録画を比べる。
