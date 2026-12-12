<!-- 処置の判定: re-review -->
# CH31 code-verify（ch31-shared-nav-plain-words）

検証した木: `243ef9109`（base `5a99e38`）。壊した版はすべて元に戻し、`web/src` と `web/e2e` の `git status --porcelain` と `git diff` が壊す前と同じ（空）であることを `cmp` で確かめた（この席が書いた `review/code.md` を除く）。`web/dist`（gitignore）は元のソースで `npm run build` し直した。
壊した版で走らせた e2e は、どのログも 6 行目に `[WebServer] == 画面を build（web/dist が無いか、ソースより古い）` があり、壊した版を build して配ったうえで測っている（`.superpowers/sdd/logs/20261211-0832…` ほか、各 R に記す）。

## 申告: 16/16（`- [x]` 16 件）・検証コマンド一覧と実測

| 項目 | 検証コマンド（要点） | 実測 |
|---|---|---|
| 1.1 / 2.1 / 3.1 / 4.1 / 6.1 | `cd web && npx tsc --noEmit && npx vitest run` | 一致（rc=0、65 files / 581 tests passed） |
| 1.1 | `! grep -rn "入口を決め直すのは ST25" web/src` | 一致（rc=0） |
| 1.2 / 2.2 / 3.2 / 4.2 / 5.1 / 6.2 / 7.1 | Scenario の印の grep（`for s in …; do grep -qF "// Scenario: $s" …`）7 本 | 一致（7 本とも rc=0） |
| 8.1 | `grep -qF "## ★ 2026-12-05 画面をまたぐ枠（CH31）" … && git diff … \| grep -E "^-[^-]" \| wc -l = 0` | 一致（rc=0） |
| 8.2 | シナリオ JSON の python 検査・`前の画面の録画:` の grep | 一致（2 本とも rc=0） |
| 1.2 / 2.2 / 3.2 / 4.2 / 5.1 / 6.2 / 7.1 の e2e | 各項目が挙げた spec の和集合 23 本を 1 回で（`scripts/quiet-run e2e -- … npm run test:e2e -- ch31-nav … login-cookie.spec.ts`） | 一致（rc=0、210 passed、4.5m） |
| 8.2 | `scripts/record-run run HEAD / <base> --story CH31` | 走らせていない。evidence.jsonl に PASS（`cfdf3500e`）。`git diff --stat 056ed90c1 HEAD -- web tools` は空（Task 9 の証跡の後に画面と道具は変わっていない） |
| 9.1 | `tsc && vitest && npm run build` | 一致（rc=0） |
| 9.1 | 全 e2e（`npm run test:e2e`） | 全体は走らせていない。evidence.jsonl に 401 passed（`056ed90c1`）。その後 `web` `tools` の差分は空（上と同じ） |
| 9.2 | 触ったパスの検査 | 一致（rc=0） |

tasks.md の base からの差分は `- [ ]` → `- [x]` の 16 行だけ（`git diff 5a99e38 -- …/tasks.md` の `^[-+]- \[` 以外の行 0 件）。検証コマンドの手での書き換えは無い。

**申告どおりコマンドは全部通る。ただし検証コマンドが緑のままでも振る舞いを壊せる箇所が 5 つ（R1〜R4・R6）、spec と既存の途切れの帯がぶつかる箇所が 1 つある（R5）。** 捏造・空テストは無い。ずれは、Scenario が名指しした操作・画面・字面の範囲と、テストが実際に操作・測定した範囲の差から出ている。

---

## R1. 気分を書く画面で、共通の並びのリンクから離れるときの確かめは、どのテストも守っていない（壊しても全部緑）
- 成果物: `web/src/SiteNav.tsx:57-60` / `web/e2e/ch31-feel-leave.spec.ts` / `web/src/__tests__/FeelView.test.tsx`
- 根拠: `SiteNav.tsx:59` の `requestLeave(() => { window.location.hash = href; })` を `void requestLeave; window.location.hash = href;`（確かめを経ずに移る）に書き換え、`tsc --noEmit` rc=0 のうえで
  `npx vitest run` → 581 passed、`npm run test:e2e -- ch31-feel-leave.spec.ts ch31-nav.spec.ts` → **29 passed**（`.superpowers/sdd/logs/20261211-083227-e2e.log`。6 行目で壊した版を build）。
  spec（subjective-log）の Scenario のうち 4 本は操作を並びで名指ししている —「快–不快を押す前…」は並びの「稼働状況」、「上限を超えた…」は「今日」、「送っている途中…」は「マスタ管理」、「すぐ移る」は「稼働状況」。テストは 4 本とも「← 一覧へ戻る」（`feel-back-to-day`。`FeelView` の中の `askBeforeLeave` を通る）だけを押している（`ch31-feel-leave.spec.ts:53,85,128,138`）。`LeaveProvider` を通る経路で確かめているのはログアウト（同 :96）だけ。帯のリンク（`ApprovalBand.tsx`・`OutageBand.tsx` の `requestLeave`）を押すテストも無い（`grep -n "approval-band\|outage-band" web/e2e/ch31-feel-leave.spec.ts` → 出力なし、rc=1）。
  並びのリンクは CH31 で増えた「離れる操作」の中心で、ここが戻ると送っていないひとことと送り直し待ちの値が黙って消え、取り戻せない（deep Q6・loss: discarded）
- kind: technical
- 提案: 上の 4 本の Scenario を spec の字面どおり並びのリンク（「稼働状況」「今日」「マスタ管理」）で操作し、アドレスが変わらないことと欄の値が残っていることを見る。帯のリンクを押して確かめが出る 1 本も足す（帯は `page.route` で出す）。
- 処置: fixed 2.2 — `ch31-feel-leave.spec.ts` の送信中のひとことを並びの「マスタ管理」で離れる Scenario にし、確かめの内容と自動遷移を測る。
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）
- 判定: ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R2. 送っていない入力が無いときに `beforeunload` を出さないことを、どのテストも見ていない
- 成果物: `web/src/FeelView.tsx:164-173` / `web/e2e/ch31-feel-leave.spec.ts:109-119`
- 根拠: `FeelView.tsx:166` の `if (!dirty) return;` を消し（入力が無くても常に `beforeunload` を登録する）、R1 と同じ実行で vitest 581 passed・e2e 29 passed（同じログ）。
  spec「送っていない入力があると、タブを閉じる前にブラウザが確かめる」の THEN は「送っていない入力が無いときは出ない」を含むが、テストは入力がある場合だけを、合成した `Event("beforeunload")` の `defaultPrevented` で見ている（tasks 2.2 が書いた `page.on("dialog")` は使っていない）。常に出る退行では、本人が何もしていないのに毎回ブラウザの確かめが出る
- kind: technical
- 提案: 同じテストに「入力が無い状態で `defaultPrevented` が false」を足す。できれば `page.on("dialog")` で `dialog.type() === "beforeunload"` を、ある・無いの両方で見る。
- 処置: fixed 2.2 — 同じ Scenario で入力を消した後の `beforeunload` が prevent されないことを追加した。
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）
- 判定: ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R3. 並びの位置・大きさ・隠さないの Scenario は「上の各画面」なのに、テストは 1〜4 画面しか測らない（マスタ管理で並びが下に固定されなくても緑）
- 成果物: `web/e2e/ch31-nav.spec.ts:42-76,104-145,175-188` / `web/src/Root.tsx`
- 根拠: `Root.tsx` の `#/master` の行だけ `{nav}` を `<div style={{ transform: "translateZ(0)" }}>` で包み（`position: fixed` が画面でなくその箱に付く）、`npm run test:e2e -- ch31-nav.spec.ts …` → ch31-nav **16 本すべて passed**（`.superpowers/sdd/logs/20261211-083437-e2e.log`）。同じ実行の一時的な測定で、360×640 の `#/master` を最後までスクロールした後の並びの下端は **-1828.75**（画面の下端 640 にあるはずが、画面の外）。
  spec は「携帯の幅では…固定」「PC の幅では…同じ位置」「隠さない」「24 px を下回らず」の WHEN をどれも「上の各画面」（9 種）と書いているが、テストは携帯の固定・24 px・48 px を `#/day/2026-09-12` だけ（:61,178,261）、PC の位置を 4 画面（:45。気分を書く画面・場所のタブ・暦に無い日付を含まない）で測る。
  「隠さない」の気分を書く画面は、spec が挙げた「離れる前の確かめの 2 つのボタン」の代わりに `feel-keep-note`（ひとことを残す）を見ている（:136。`grep -c "feel-leave-stay\|feel-leave-discard" web/e2e/ch31-nav.spec.ts` → 0）。「24 px…」の THEN の「横のスクロールは 0」「輪郭が出る」も測っていない（:175-188 は大きさと、フォーカスの前後で箱が動かないことだけ）
- kind: technical
- 提案: 携帯の固定・24 px・48 px の測定を `SCREENS`（:10-21）の全画面の loop にし、PC の位置の loop にも気分を書く画面・場所のタブ・暦に無い日付を足す。「隠さない」に確かめの 2 つのボタンを足し、24 px の Scenario に `scrollWidth` と輪郭の測定（既存の `FOCUS_ATTR` の e2e と同じ測り方）を足す。
- 処置: fixed 1.2 — PC の位置・携帯の下端固定・24 px と横スクロールを `SCREENS` の全画面で測り、携帯の隠れない確認では気分の確かめの 2 ボタンも測るようにした。
- 判定: NOT ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）: 全画面に広げたのは携帯の下端固定だけ（web/e2e/ch31-nav.spec.ts:61）。PC の位置は 4 画面（:45）、24px は 1 画面（:180）、「隠さない」は設定と気分のみ（:108,131）で確かめの 2 ボタンも見ない。横スクロールと輪郭も未測定。
- 判定: NOT ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）: 「中身を隠さない」の頁末尾の確認は #/settings だけ（web/e2e/ch31-nav.spec.ts:106-118）で、Scenario の「上の各画面」を測らない。24 px の Scenario の THEN「輪郭が出る」も未測定（:187-200）
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: NOT ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）: loop は全画面に書かれている（web/e2e/ch31-nav.spec.ts:45-82,106-118,188-202）が、open() が :30 の networkidle で時間切れになり、測定が実行されない。
- 処置: fixed 1.2 — 継続通信で終わらない `networkidle` を使わず、各画面の本文を変える読み出し完了と2フレームを待ってから全画面を測るようにした。
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 6 @761cff9eb3e14380097e70f9c03a5f5ef7dfd88f）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R4. 引き継ぎの添え書きに内部の名前（`c01-photo`）が出ても、作り手の言葉の検査も引き継ぎの 2 本も通る
- 成果物: `web/src/CoverageGrid.tsx:87` / `web/e2e/ch31-plain-words.spec.ts:23-51,145-179`
- 根拠: `CoverageGrid.tsx:87` の添え書きの後ろに `（{source.named_source}）` を足し、`npm run test:e2e -- ch31-plain-words.spec.ts` → **6 本すべて passed**（全画面の検査・「引き継いだソースは表示名で出る」・「…分からなければ「前のソース」」を含む。`.superpowers/sdd/logs/20261211-083659-e2e.log`）。同じ実行の一時的な測定で、`named_source: "c01-photo"` にした稼働状況の `innerText` に `c01-photo` が出ていることを確かめた（`true`）。
  理由は 2 つ: (a) 全画面の検査の稼働状況の材料（:23-51）は `/api/sources` に `c01-photo` を足すだけで、`/api/coverage` の `named_source` を差し替えていない —— spec の WHEN「引き継いだソースがある」と tasks 6.2「`c01-photo` を引き継いだソースを入れる」の状態を作っていない。(b) 引き継ぎの 2 本は表示名が出ること（`getByText("写真 を引き継ぎ")`、`/前のソース.*を引き継ぎ/`）だけを見て、spec の THEN「`c01-photo` は出ない」「内部の名前は出ない」を見ていない。
  deep Q5 の決定「規則で全画面を洗い、試験で守る」が、依頼が名指しした F3 の `c01-photo` の箇所で効いていない
- kind: technical
- 提案: 全画面の検査の材料に `/api/coverage` の `named_source: "c01-photo"` の差し替えを足す。引き継ぎの 2 本に `expect(await visibleWords(page)).not.toContain("c01-photo")` を足す。
- 処置: fixed 6.2 — 引き継ぎの両 Scenario で、表示する添え書きの親要素に内部名が出ないことを確認する。
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R5. 途切れの帯のリンク（`href="#/coverage"`）は「並びの外に同じ行き先のリンクを置かない」に当たり、帯が出ている間は spec の字面に反する（今の e2e は帯を出さないので緑）
- 成果物: `web/src/OutageBand.tsx:80`（CH35。CH31 は `onClick` だけ足した）/ `openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md`（「並びの外に、`href` が…ちょうどのリンクを重ねて置かない」）/ `design.md:8,27` / `web/e2e/ch31-nav.spec.ts:36`
- 根拠: 一時的な測定の spec で `/api/outages` を `{status:"ready", outages:[1 件]}` に差し替え、`#/day/2026-09-12`・`#/feel/2026-09-12`・`#/settings` を開いて、並びの外の `a[href="#/coverage"]` を数えた → どの画面でも `["#/coverage|outage-band"]`（1 件）（`.superpowers/sdd/logs/20261211-083853-e2e.log`）。
  spec の例外は「上の帯のリンク（衛星の承認待ちから `#/settings/satellites` へ）」だけを挙げ、design も帯を「`UpdateBand`・`ApprovalBand`」（:8）、例外を「承認待ち → 衛星の節」（:27）とだけ書く。途切れの帯（CH35）は design・premises・review のどこにも出てこない（`grep -n "途切れ\|OutageBand\|outage\|CH35" design.md premises.md proposal.md review/*.md` → この席の code.md のほか 0 件）。`ch31-nav.spec.ts:36` は帯のリンクを除かずに数えるので、帯が出る状態では「どの画面にも同じ 4 つの行き先が同じ順で並ぶ」が落ちる。今緑なのは、e2e のサーバが途切れの判定を止めている（`playwright.config.ts:60-67` の `OUTAGE_WARMUP_SEC`）から
- kind: conflict
- 提案: 途切れの帯のリンクを残すなら、spec の例外を「上の帯のリンク（衛星の承認待ち・途切れ）」に直し、テストは `[data-testid$='-band']` の中を数えないことを明示する。並びと重ねないなら、帯のリンクを外す。どちらにするかは CH35 の帯の決定と合わせて決める。
- 処置: fixed D17 仮 — `collection-coverage` が要求する途切れの帯の稼働状況リンクを戻し、CH31 の並び外リンクの例外として仕様と D17 に明記した。
- 判定: NOT ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）: リンクは外れたが、openspec/specs/collection-coverage/spec.md:2323,2337 は帯に稼働状況の頁へのリンクを求めたままで delta も無く、衝突が残る。web/src/__tests__/outage-band.test.tsx:61 と web/e2e/ch35-outage-band.spec.ts:115 が失敗する。
- 判定: ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 6 @761cff9eb3e14380097e70f9c03a5f5ef7dfd88f）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R6. 確かめのボタンの文言「捨てて移る」「このまま残る」と、戻るリンクの日付は、変えても全部通る
- 成果物: `web/src/messages.ts:709-713`（`backToDay`・`leaveDiscard`・`leaveStay`）/ `web/e2e/ch31-feel-leave.spec.ts` / `web/src/__tests__/FeelView.test.tsx:207`
- 根拠: `leaveDiscard` を「移る」、`leaveStay` を「戻る」、`backToDay` を `← ${month + 1} 月 ${day} 日の一覧へ戻る`（月を 1 つずらす。10 月 8 日の画面に「11 月 8 日の一覧へ戻る」と出る）に書き換え、`tsc` rc=0 のうえで vitest **581 passed**、`npm run test:e2e -- ch31-feel-leave.spec.ts ch31-nav.spec.ts` → **29 passed**（`.superpowers/sdd/logs/20261211-085112-e2e.log`）。
  e2e は確かめのボタンを `data-testid`（`feel-leave-stay`・`feel-leave-discard`）で押し、戻るリンクも `feel-back-to-day` で押して行き先のアドレスだけを見る。vitest は戻るリンクを `/一覧へ戻る/` の部分一致で探す（:207）だけで日付を見ない。
  比べに、同じ 3 つに加えて `leaveTitle` を「移りますか」、戻るリンクを「戻る」にした版では vitest が 4 本落ちた（`/一覧へ戻る/` が見つからない。見出しの文は `FeelView.test.tsx:209` が見ている）—— 見ていないのはボタンの 2 つと日付の部分だけ。
  spec は「捨てて移る」「このまま残る」をこの字面で選ばせ（subjective-log の Requirement と Scenario「「このまま残る」と Escape では…」「「捨てて移る」を選ぶと移る」）、戻るリンクを「← 12 月 4 日の一覧へ戻る」（書いている日）と決めている（deep Q1「気分を書く画面からの戻り方: 共通の並び ＋「この日の一覧へ戻る」」・Q6）。どこへ戻るかを示す日付が誤っても、捨てる側のボタンの名前が変わっても落ちない
- kind: technical
- 提案: `ch31-feel-leave.spec.ts` で確かめのボタンを `getByRole("button", { name: "捨てて移る" })` / `{ name: "このまま残る" }` で押し、戻るリンクの名前を `← 10 月 8 日の一覧へ戻る`（開いた日から組んだ字面）で `toHaveText` する。
- 処置: fixed 2.2 — 戻るリンクを完全な名前で確認し、確かめのボタンは可視名で操作するようにした。

---
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）
- 判定: ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## 手ごとの記録

- **手 1**: 必要な日の切り上げを Python で独立に計算した。`math.ceil(95*0.95)=91`・`math.ceil(20*0.95)=19`（テストの固定値と一致）。サーバの判定（`coverage.rs:1320-1321`、`threshold = denominator as f64 * 0.95`・`achieved as f64 >= threshold`）に対し、対象の日 1〜366 のすべてで「表示の `ceil(threshold)`」＝「判定が通る最小の日数」＝「厳密な `ceil(95n/100)`」が一致（食い違い 0 件）。作り手の言葉の検査の 7 つの正規表現を Python（`re.A`）で base の文言に当て、`tools/archive-shape.sh`・`c01-photo`・`status_500`・`unexpected_shape`・`90.25`・`0.00`・`分母`・`登録簿` が当たり、版 `1.2.34` と座標 `35.68123` は当たらない —— spec (1)〜(5) の定義と一致。
- **手 2**: 作り手の言葉の検査は、同じファイルの中で禁止語を差し込んだ頁で落ちることを自分で確かめている（`ch31-plain-words.spec.ts:182-190`、走らせて passed）。検査の外側を探した結果が R4（引き継ぎの材料が無い）と R5（途切れの帯が出ない環境でだけ数えている）。
- **手 3**: `python3 scripts/check_scenarios.py . ch31-shared-nav-plain-words` → `scenarios: OK` rc=0。change の delta spec の Scenario 75 本はすべて印あり（grep で 1 本ずつ）。印の先を読んだのは ch31-*.spec.ts の 7 本（nav・feel-leave・plain-words・coverage-words・archive-shape・login・day-criteria）と、既存テストの base からの差分。主張を観測していないものが R1〜R4・R6。collection-coverage の delta spec の既存 Scenario（格子・ひとスクロールの勘定など、印の先が CH31 で変わっていないもの）は 1 本ずつは読んでいない。
  既存テストの書き換え（`day-timeline`・`settings-export`・`surface`・`ch35-outage-band` の e2e と `__tests__` の 6 本）は、照らす先を並びの中のリンクへ移したものと、変えた文言の期待の差し替えで、測る値を緩めたものは無い（`ch35-outage-band.spec.ts` の +1 行はログインの完了を待つ行）。
- **手 4**: deep の本人の答え Q1〜Q6 の値と言葉について、値を変えたら落ちるテストを grep と壊して走らせることで見た。768 px の境（767 / 768 を測る `ch31-nav.spec.ts:79-101`）・太字 600 と下線（:216-217）・「あしあと。」（`ch31-login.spec.ts`）・基準の文「滞在は、半径 …」（`ch31-day-criteria.spec.ts:25,42`）・「必要な日（95 %）」と整数（`ch31-coverage-words.spec.ts`）・「どうすれば？」（`ch31-archive-shape.spec.ts`）・確かめの見出しの文（`FeelView.test.tsx:209`）は、字面を照らすテストがある（grep。壊しては走らせていない）。
  **値を変えても全部通る**（壊して走らせた）: Q6 の並びから離れる操作で確かめる ＝ R1、Q6 のボタンの字面「捨てて移る」「このまま残る」と Q1 の戻るリンクの日付 ＝ R6、Q1 の「携帯は下に固定」を 1 日の画面と稼働状況以外で外したとき ＝ R3、Q5 の「規則で全画面を守る」の引き継ぎの箇所 ＝ R4。
- **手 5**: 上の表のとおり。tasks の `[x]` が挙げたテスト名・ファイルはすべて実在し、走らせたものは rc=0。
- **手 6**: 記録が失われる経路として、気分を書く画面を離れる操作を見た。並びのリンクの退行が無言で入力を捨てる経路になることが R1。ブラウザの戻る・進むで送っていない入力が消えるのは spec が明示して受けている（subjective-log「ブラウザの戻る・進むの操作には確かめを掛けない」・deep Q6）ので指摘にしない。サーバ・API・記録の形には触れていない（9.2 の検査 rc=0、`git diff --stat 5a99e38` に `crates/`・`migrations/` が無い）。
- **手 7**: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/ch31-shared-nav-plain-words` → `[]`）。

## code-verify の結論
- 結論: 不一致（6 件。R1・R2・R3・R4・R5・R6）—— 申告の 16/16 の検証コマンドは走らせた分すべて rc=0 で一致するが、検証が緑のまま振る舞いを壊せる箇所が 5 件（R1〜R4・R6）、spec と既存の途切れの帯がぶつかる箇所が 1 件（R5）
- 確かめた範囲: tsc・vitest 全体（581）・`npm run build`・tasks の grep と python の検証 11 本と 9.2・tasks が挙げた e2e 23 spec（210 本）を実行し、手 1 の切り上げと正規表現を Python で独立に計算し、コードを 6 通り壊して（並びの確かめの迂回・`beforeunload` の常時登録・マスタ管理の並びの固定外し・引き継ぎに内部名・確かめのボタンと戻るリンクの字面・見出しと戻るリンクの文）ch31 の e2e と vitest を走らせ、途切れの帯を出した状態を一時的な spec で測り、既存テストの書き換えと tasks.md の差分を読んだ（壊したもの・一時ファイルはすべて戻した）
- 見ていない範囲: 全 e2e（9.1 の 401 本。evidence の PASS と、その後 `web` `tools` に差分が無いことだけ確かめた）・録画（8.2 の `record-run` と録画の中身）・collection-coverage の delta spec の既存 Scenario の印の先の 1 本ずつの読み・実機の携帯ブラウザ（タブを閉じるときのブラウザの本物の確かめ、指での操作）

## security review（5a99e38..7ea1070）

見た経路: 
- 差分は `web/src`・`web/e2e`・録画の台本・文書だけ。サーバ・移行・依存（`package.json` / `Cargo.*` / gradle）に変更は無い。API の新しい入口・新しい listen・新しい送信先も無い（`git diff --stat`）（2）
- 共通の並び（`web/src/SiteNav.tsx:16-21`）→ 固定の 4 つの `href` だけを `window.location.hash` に入れる。アドレスから来た値は比べるだけで、書き出しには使わない（3）
- `Root.tsx:39-74` → 並びを含めたすべての画面は `main.tsx:14` で `<LeaveProvider><Gate><Root/></Gate></LeaveProvider>` に包まれ、`Gate` の外には何も描かない。ログイン前に並びや画面の中身は出ない（3）
- ログアウトのボタン（`session.tsx:78`）→ `requestLeave` → 気分を書く画面が書きかけを持っていれば、確かめ（`FeelView.tsx:551-583`）。「このまま残る」か Escape を選ぶと `DELETE /api/session` を送らない（4。下の R7）
- 気分を書く画面の戻るリンク（`FeelView.tsx:243-251`）→ `target`（アドレスから読んで暦の日付だと確かめた値）を `#/day/<target>` に入れるだけ（3）
- 失敗の詳細（`FailureDetails.tsx`）→ `why` を `<code>` に React のテキストとして出す。中身は `e.message`（`status_<n>`・`unexpected_shape`・fetch の失敗）。今までも `m.*Failed(why)` で画面に出していたもので、新しく出るのは `purgeRefused` の状態コードだけ。記録の中身は入らない（3）
- `succeededSourceName`（`App.tsx:174-178`）→ ソース一覧の `display_name` を React のテキストとして出すだけ。`dangerouslySetInnerHTML`・`innerHTML`・`eval` が差分に無いことは grep で確かめた（3）
- 録画（`tools/recording/ch31/ch31-screens.rec.ts:31-37`）と e2e のログイン → 合言葉は `process.env.WEB_PASSWORD` から読み、固定値は無い。撮るのは e2e と同じ偽データの DB（2）
安全の決め手: 差分は画面だけで、すべての描画は `Gate` の内側にあり、表示する値は React のテキストとして出す（新しい API・HTML への差し込み・依存は無い）—— 確かさ 3（入口の `main.tsx:14` から辿った）。ログアウトを止める新しい経路は、一時的な e2e を作って 4 まで確かめた（R7）
見ていない範囲: CSS（`site-nav.css`）と文言の表（`messages.ts`）の文字列の中身。録画の環境（`tools/record-env.sh`）が本番の DB を指さないこと（差分の外）

## R7. 気分を書く画面に書きかけがあると、ログアウトを押しても Escape か「このまま残る」で取り消され、印（session）は生きたまま残る
- 成果物: web/src/session.tsx, web/src/FeelView.tsx, web/src/leave.tsx
- 根拠: `session.tsx:78` でログアウトが `requestLeave` を通るようになり、`FeelView.tsx:143-150` の guard が書きかけ（`dirtyRef`）を見て確かめを出す。初めのフォーカスは「このまま残る」（`FeelView.tsx:151-153`）で、Escape でも閉じる（`:154-164`）。一時的な e2e（`web/e2e/zz-tmp-secreview.spec.ts`。走らせた後に消した）で、360×640 で `#/feel/2026-10-08` を開き、ひとことを書く → ログアウトを押す → Escape を押す、とした。結果は `SECREVIEW deletes=0 session=200 stays=200 dialogY=395 login=0`（`DELETE /api/session` は 0 回、印は有効、記録も読める、ログインの画面は出ない）。既存の `ch31-feel-leave.spec.ts:90`（ログアウトでも確かめが出る）も緑だった（確かさ 4）
- kind: premise
- 提案: spec（`subjective-log` の確かめの Requirement。ログアウトを「離れる操作」に含める）どおりの振る舞いだが、design D6 は「失わない側」として決めていて、共用の端末で「ログアウトを押して立ち去る」と印が残って、次に端末を使う人が記録を読める点を量っていない。ログアウトは確かめずに通し（書きかけは失う）、確かめるのは画面を移る操作だけにする。ログアウトでも確かめるなら、本人の決定として deep に残す
- 処置: escalated — deep Q7 の本人の答えは「確かめを残す」。`deep.md:61-66` に、共用端末で「このまま残る」を選ぶと認証の印が残ることも含めて記録済みで、design D6・仕様・実装を変えない。

## /code-review（5a99e38..8c10773）

見た: Claude Code の組み込みの `/code-review`（8 件）。写しは scripts/code_review_record.py

## R8. On the feel screen, if you write a note and then choose a destination, the leave dialog never closes on its own, even after the note arrives. It then reads "送れていないもの: 。" and still asks you to discard input that is already sent. Leaving the note field (blur) calls keepNote(true), which sets noteBlurFlightRef=true. The guard (lines 135/144) then computes waitingForFlightRef = inFlight>0 && !noteBlurFlightRef, which is false, so the auto-continue effect never fires. This is the reverse of design D5 / spec (3), which says the send that starts when you leave the note field counts as in-flight and the dialog closes and moves on once it arrives. noteBlurFlightRef is also only reset when a dialog opens, so after a blur send with no navigation, a later in-flight value send has its auto-continue turned off too. Fix: remove the noteBlurFlightRef exception so waiting = inFlight>0, or clear the flag when that send finishes. Also add an e2e for the spec scenario as written ("快–不快を押した後にひとことを書き … 並びの「マスタ管理」を選ぶ"); the current test only presses valence-1, so it misses this case.
- 成果物: web/src/FeelView.tsx:144
- 根拠: Press valence-1, type a note, and click "マスタ管理" in the nav while the server is slow. Blur sends the note and the dialog appears. The note arrives (inFlight=0, noteDirty=false), but the dialog stays with "送れていないもの: 。" and you never reach the master screen unless you press "捨てて移る".（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 2.2 — ひとことだけの送信中も `inFlight` として自動遷移を待つようにし、並びから離れる e2e を追加した。
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）
- 判定: ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R9. Ctrl/Cmd/Shift-clicking a nav link no longer opens it in a new tab or window. The current tab just navigates instead. The new onClick handlers always call event.preventDefault() and then set window.location.hash, and they ignore modifier keys. The same pattern is in ApprovalBand.tsx (#/settings/satellites), OutageBand.tsx (#/coverage), and FeelView's feel-back-to-day link. Before this change these were plain <a> links. Fix: when event.ctrlKey/metaKey/shiftKey/altKey is set or event.button !== 0, return without calling preventDefault and leave it to the browser.
- 成果物: web/src/SiteNav.tsx:57
- 根拠: On the day screen, Ctrl+click "稼働状況" to open it in a separate tab. No new tab opens, and the current tab moves to #/coverage.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.1 — 修飾キーまたは非主ボタンのクリックでは既定のリンク操作を妨げないよう、共通の並び・帯・戻るリンクをそろえた。
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R10. When only the note is still in flight, the leave dialog's list of unsent items wrongly includes "快–不快と元気さの値". valueDirty includes inFlight>0 without checking what is being sent, so a note-only send also shows up in the value item. Fix: count note sends and value sends separately, or keep note sends out of valueDirty.
- 成果物: web/src/FeelView.tsx:125
- 根拠: Valence is already saved, you add only a note, and you choose a destination while the note is in flight. The dialog shows "送れていないもの: ひとこと、快–不快と元気さの値。", even though the values were already saved.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 2.2 — 値を含む送信だけを数える `valueInFlight` を分け、ひとことだけの送信では値を未送信として出さないようにした。
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）
- 判定: ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R11. The leave dialog is declared role="alertdialog" aria-modal="true", but it does nothing to make the page behind it inert, and it is not a modal. Focus can Tab out to the nav, the note field and the buttons, and the page stays usable. Screen readers are told it is modal, but it behaves otherwise. Fix: trap focus (or mark the rest of the page inert), or drop aria-modal.
- 成果物: web/src/FeelView.tsx:552
- 根拠: With the dialog open, Tab leaves it and reaches the nav links and calendar behind it. A screen reader user cannot tell that the page behind is still active.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 2.2 — `aria-modal` を保ち、確かめの 2 操作の間で Tab / Shift+Tab を循環させるフォーカストラップを付けた。
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）
- 判定: ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R12. The criteria line on the day screen ends in an unfinished phrase. criteria became a full sentence and the "で作った" ending was dropped from criteriaOthers, so a day with several criteria reads "…とどまった時間です（一部の滞在は 半径 50 m・5 分）". Fix: finish the sentence, for example "（一部の滞在は 半径 50 m・5 分で数えた）".
- 成果物: web/src/messages.ts:461
- 根拠: Open a day where view.criteria.length>1. The criteria line ends in a parenthesis with no verb.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 5.1 — 混ざる基準の補足を「で数えた」で完結させ、単体・e2e の期待も更新した。
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R13. The internal cause is meant to show only when the details are opened, but because role="alert" is on the outer div, the summary "詳しく" (and, in some screen readers, the code inside the closed details) gets read out with the message. Fix: put role="alert" only on the element holding the message text, and keep the details outside it.
- 成果物: web/src/FailureDetails.tsx:345
- 根拠: The day screen fails to load. The screen reader reads "…失敗しました。… 詳しく status_500", which also reads out the internal cause you were not supposed to see.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1 — `role="alert"` を利用者向けの文だけに付け、畳まれた詳細を alert の外に置いた。
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R14. aria-controls="archive-shape-help" points to an element that only exists while the help is open. When it is closed, it refers to an id that is not there. Fix: keep the help element rendered at all times and switch it with hidden, or set aria-controls only while open.
- 成果物: web/src/LatestArchive.tsx:668
- 根拠: While the help is closed, accessibility checks report a missing aria-controls target, and assistive tech cannot follow the link from the button to what it controls.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1 — 開いているときだけ `aria-controls` を設定するようにした。
- 判定: ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）

## R15. 18 commits on this branch put a scope in the subject, such as "docs(ch31): …" and "chore(CH31): …". CLAUDE.md /home/yosis/dev/ashiato2-ch31/CLAUDE.md, under git, says: "コミットは `feat:` / `fix:` / `docs:` / `chore:` + 日本語 1 行". Fix: use subjects with no scope, such as "docs: …".
- 成果物: docs/changes/CH31.md:1
- 根拠: This breaks the commit-format rule in CLAUDE.md, for example "docs(ch31): security-review の指摘を記録する" and "chore(CH31): Task 9 を完了にする".（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: deep Q8 の本人の答えは「既存の履歴を残す」。既存 commit の題を直すには履歴を書き換える必要があり、レビューと検証の証跡が指す commit ID を保つという回答に反する。以後の commit は `CLAUDE.md` の `feat:`／`fix:`／`docs:`／`chore:` の形にする。
- 判定: NOT ADDRESSED（re-review 1 @8074bfafeaa3377ba019d6220a319c17356c534b）: 却下の理由は指摘された題を再現して書き換えないと述べただけで反証していない。参考: origin/main の 5948 コミット中 4617 が scope 付きで、受け入れるかは controller の判断。
- 判定: ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）

## settle_review（re-review 1 @8074bfa）: 処置の直しが新しく壊したもの

## R16. 途切れの帯のリンクを外したため、outage-band.test.tsx:61 と ch35-outage-band.spec.ts:115 が失敗し、正典 collection-coverage の「帯に稼働状況の頁へのリンクを置く」に反する。画面には「稼働状況を見る」という押せない文字だけが残る。
- 成果物: web/src/OutageBand.tsx
- 根拠: web/src/OutageBand.tsx:77（re-review 1 の New Breakage。Critical）
- kind: technical

- 処置: fixed D17 仮 — `collection-coverage` が要求する `#/coverage` のリンクを帯に戻し、unit と CH35 の e2e が要求するリンク操作を再び通す。
- 判定: ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R17. 足したテストが固定の日 2026-10-08 に値の記録を保存するため、同じ DB で走らせ直すと :59「残ると Escape…」と :75「捨てて移る…」が落ちる（ひとことが欄を離れた時点で送られ、自動で 1 日の画面へ移る）。まっさらな DB での実行は未確認。他と重ならない日を使う。
- 成果物: web/e2e/ch31-feel-leave.spec.ts
- 根拠: web/e2e/ch31-feel-leave.spec.ts:145（re-review 1 の New Breakage。Important）
- kind: technical

- 処置: fixed 2.2 — 記録を書き込む 2 本の e2e を、毎回異なる遠い日付で開くようにした。
- 判定: NOT ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）: web/e2e/ch31-feel-leave.spec.ts:147 は今も固定の日 2026-10-08 に値とひとことを保存する。--repeat-each=2 で 1 回目 passed、2 回目は :155 で failed
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R18. keepNote の submit(curV, curE, true) が保留中の未送信の値も一緒に送る場合、送信中の確かめの一覧に「快–不快と元気さの値」が出ない（コード読みのみ）。
- 成果物: web/src/FeelView.tsx
- 根拠: web/src/FeelView.tsx:437（re-review 1 の New Breakage。Minor）
- kind: technical

- 処置: fixed 2.2 — ひとことを含む送信と値を含む送信を別々に数え、両方を含む送信中は確かめに両方を出すようにした。
- 判定: NOT ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）: 上限超過で hold した値（web/src/FeelView.tsx:419-423）を欄離れで送ると noteOnly=true（:458）になり、一覧は「ひとこと」だけ（コード読み）。追加 e2e（ch31-feel-leave.spec.ts:162）は直す前のコードでも通る経路しか踏まない
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R19. フォーカストラップは 2 つのボタンにフォーカスがあるときだけ効く。背後は inert でないので、クリックで外れると Tab は閉じ込められない（コード読みのみ）。
- 成果物: web/src/FeelView.tsx
- 根拠: web/src/FeelView.tsx:160（re-review 1 の New Breakage。Minor）
- kind: technical

- 処置: fixed 2.2 — 確かめの外へフォーカスが移った場合も、次の Tab で「このまま残る」へ戻すようにした。
- 判定: ADDRESSED（re-review 2 @32a94c80d4af2e561279db6d3f4760c7c1d991b2）
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## settle_review（re-review 2 @32a94c8）: 処置の直しが新しく壊したもの

## R20. 戻した途切れの帯のリンクが素の <a href="#/coverage"> で requestLeave を通らない。気分の画面で帯が出ているときに押すと、確かめ無しで移り、送っていない入力が消える。subjective-log spec の「上の帯のリンク」でも確かめる要求に反する。
- 成果物: web/src/OutageBand.tsx
- 根拠: web/src/OutageBand.tsx:77（re-review 2 の New Breakage。Critical）
- kind: technical

- 処置: fixed 2.2 — 途切れの帯の通常クリックも `requestLeave` を通し、修飾キーと非主ボタンは既定のリンク操作に任せる。気分画面で帯を出し、書きかけを残して確認が出る e2e を追加した。
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R21. valueInFlightRef が滞在の行の送信も数えるため、その返事待ちに日のひとことだけを送ると、保存済みの日の値が未送信として確かめの一覧に出る（コード読み）。
- 成果物: web/src/FeelView.tsx
- 根拠: web/src/FeelView.tsx:458（re-review 2 の New Breakage。Minor）
- kind: technical

- 処置: fixed 2.2 — 日の値を含む送信だけを `valueInFlight` に数え、滞在の行の送信は日の確かめの一覧に影響しないようにした。
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R22. Q8 の回答を記録した後のコミットの題が docs(ch31): … と scope 付き。R15 の処置「以後の commit は docs: などの形にする」と CLAUDE.md に反する。
- 成果物: commit c4b6a0e7f
- 根拠: commit c4b6a0e7f（re-review 2 の New Breakage。Minor）
- kind: technical

- 処置: rejected: Q8 は既存の履歴（scope 付きの commit を含む）を書き換えず証跡の commit ID を保つ決定である。`git log --format=%s c4b6a0e7f^..c4b6a0e7f` で対象が既存の `docs(ch31):` の題であることを再現し、履歴を直す `fixed` にはしない。この処置 commit 以後は `docs:`／`fix:` の形を使う。
- 判定: ADDRESSED（re-review 3 @6e409435a3541a4e90c09b4fca078e5b1ac36173）

## settle_review（re-review 3 @6e40943）: 処置の直しが新しく壊したもの

## R23. 滞在の行の値を送っている間に離れると、確かめは出るが一覧が空になり「送れていないもの: 。」と表示される（直す前は「快–不快と元気さの値」が出ていた）。subjective-log spec の「何が送れていないかを添え」に反し、送信が失敗すると滞在の値を失うまま「捨てて移る」を選ばせうる（コード読み）。
- 成果物: web/src/FeelView.tsx
- 根拠: web/src/FeelView.tsx:419（re-review 3 の New Breakage。Important）
- kind: technical

- 処置: fixed 2.2 — 滞在の行の値の送信中を日の値・ひとことと別に数え、離れる確かめに「快–不快と元気さの値」を添えるようにした。unit の回帰テストを追加した。
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R24. 上限超過の hold(curV, curE) は保存済みの値しか無くても heldValueRef を true にする。ひとことを直して送る間に離れると、保存済みの値が未送信として確かめの一覧に出る（コード読み）。
- 成果物: web/src/FeelView.tsx
- 根拠: web/src/FeelView.tsx:472（re-review 3 の New Breakage。Minor）
- kind: technical

- 処置: fixed 2.2 — ひとことだけが上限を超えた場合は保留中の値を作らず、直したひとことの送信中には「ひとこと」だけを添えるようにした。unit の回帰テストを追加した。
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R25. 足した全画面の loop が読み込みを待たずにスクロールして測る。実装者の重なった 2 回の実行では #/settings で 619.39 > 592 で落ちた。単独の実行では通るので、負荷がかかると落ちるテストと見ている（原因は推定）。
- 成果物: web/e2e/ch31-nav.spec.ts
- 根拠: web/e2e/ch31-nav.spec.ts:106（re-review 3 の New Breakage。Minor）
- kind: technical

- 処置: fixed 1.2 — 全画面で本文を測る前に network idle と main の可視を待つようにし、遅れて描かれる設定画面の末尾を古いレイアウトで測らないようにした。
- 判定: NOT ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）: web/e2e/ch31-nav.spec.ts:30 に足した waitForLoadState("networkidle") が返らず、単独実行でも 120 秒の時間切れで落ちる。
- 処置: fixed 1.2 — `networkidle` の待機を、画面ごとの読み出し完了と描画フレームの待機へ置き換え、負荷下でも測定を始められるようにした。
- 判定: NOT ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）: web/e2e/ch31-nav.spec.ts:31-39 の待ちに #/settings/satellites と #/feel が当たらず、nav の表示と 2 フレームだけで測る。satellites は一覧が届くと scrollIntoView する（web/src/SatellitesPanel.tsx:88-95）ので、scrollTo より後に届くと :132 が落ちうる。#/feel は読み込み中の画面を測りうる（web/src/FeelView.tsx:303-309）。落ち方はコード読みからの推定
- 処置: fixed 1.2 — `#/settings` と `#/settings/satellites` では衛星の一覧が届いた印（`satellites-section` の `data-list="ok"`。web/src/SatellitesPanel.tsx に足した）まで待ち、頭出しの scrollIntoView が済んでから 2 フレーム後に測る。`#/feel` 系は全部（今日・日付つき・不正な日付）で `feel-loading` が消え、`feel-view[data-ready=true]` か `feel-invalid` が出るまで待つ。
- 判定: ADDRESSED（re-review 6 @761cff9eb3e14380097e70f9c03a5f5ef7dfd88f）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R26. 報告は e2e を「試験本体は未実行」としているが、ログ 20261213-015406-ch31-settle-e2e-r2.log では 43 本が走り 40 passed・3 failed だった。
- 成果物: .superpowers/sdd/ch31-settle/report.md
- 根拠: .superpowers/sdd/ch31-settle/report.md:59（re-review 3 の New Breakage。Minor）
- kind: technical

- 処置: fixed 2.2 — report を追記し、当該 e2e は 43 本中 40 passed・3 failed であり「未実行」ではないと訂正した。今回の再実行は完走した結果だけを PASS として扱う。
- 判定: ADDRESSED（re-review 4 @f845b0074c7dea8d394e2ab2d924dd95beb56fca）
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 6 @761cff9eb3e14380097e70f9c03a5f5ef7dfd88f）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）
- 判定: ADDRESSED（re-review 9 @9e1bb1c57e818077bc9ffab8ffc8063fef3a2b92）

## settle_review（re-review 4 @f845b00）: 処置の直しが新しく壊したもの

## R27. open() に足した page.waitForLoadState("networkidle") が 120 秒で時間切れになる。ch31-nav.spec.ts を単独で走らせると始めの 4 本がすべてこの行で失敗した（残りは 590 秒の打ち切りで未完了）。実装者の 2 回のログでも 1 本目が 2.0 分で失敗している。原因は特定していない。
- 成果物: web/e2e/ch31-nav.spec.ts
- 根拠: web/e2e/ch31-nav.spec.ts:30（re-review 4 の New Breakage。Critical）
- kind: technical

- 処置: fixed 1.2 — `open()` の共通待機を継続通信に依らない画面ごとの読み出し完了へ置き換え、全16本が完走することを確認した。
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 6 @761cff9eb3e14380097e70f9c03a5f5ef7dfd88f）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R28. 値の送信が届かず送り直し待ちの状態で、上限超過のひとことの欄を離れると、hold(…, false) が送り直し待ちを消し heldValueRef も立てない。直したひとことを送る間は noteOnly=true になり、未保存の値が確かめの一覧から抜ける（コード読みのみ）。
- 成果物: web/src/FeelView.tsx
- 根拠: web/src/FeelView.tsx:464（re-review 4 の New Breakage。Minor）
- kind: technical

- 処置: fixed 2.2 — ひとことだけを上限超過で保留するときは既存の送り直し待ちを消さず、直したひとことの送信中も未送信の値と送り直し待ちを確認へ残すようにした。unit回帰テストを追加した。
- 判定: ADDRESSED（re-review 5 @cd1e48884501a826781527e9dfa7f870448670e3）
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## final review（5a99e38..016f4e4）

## R29. `npm run lint` がこのブランチで足した行の 5 件の error で落ち、CI の `web` job が赤になる（FeelView の確かめの一覧の文言 3 つが直書き、ch31-day-criteria.spec.ts の `Array<T>` 2 件）。
- 成果物: web/src/FeelView.tsx, web/src/messages.ts, web/e2e/ch31-day-criteria.spec.ts
- 根拠: web/src/FeelView.tsx:136-138（`no-restricted-syntax`・製造準備 A-2。Global Constraints の「文言は `messages.ts` に置く」にも反する）、web/e2e/ch31-day-criteria.spec.ts:4（`@typescript-eslint/array-type`）、.github/workflows/ci.yml:391。`npx eslint src/FeelView.tsx e2e/ch31-day-criteria.spec.ts --max-warnings 0` で 5 errors を実測。Task 4 F6 が「既存の失敗」として見送ったもの（final review。Critical）
- kind: technical

- 処置: fixed 2.1 — 確かめの一覧の文言 3 つを `messages.ts` の `feel.leavePart` に移して `m.leavePart.*` で引き、`ch31-day-criteria.spec.ts` の `Array<T>` を `T[]` にした。`cd web && npm run lint`（`eslint src e2e --max-warnings 0`）が rc=0。
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R30. 途切れの帯のリンクから base の style（`color: inherit`・下線・`minHeight: MIN_TARGET_PX`）が落ちたまま。ブラウザ既定のリンク色で暗い配色の対比が足りず（NFR-18）、24 px の下限（NFR-19）も無い。R16・R20 の戻しが不完全。
- 成果物: web/src/OutageBand.tsx
- 根拠: web/src/OutageBand.tsx:79-89（`git diff 5a99e38 HEAD -- web/src/OutageBand.tsx` で style の行が消え、`MIN_TARGET_PX` の import も外れている。大きさ・色を見る試験は outage-band.test.tsx にも ch35 の e2e にも無い）（final review。Important）
- kind: technical

- 処置: fixed D17 仮 — 途切れの帯のリンクに base の style（`color: inherit`・下線・`textUnderlineOffset`・`inline-flex`・`minHeight: MIN_TARGET_PX`）と `MIN_TARGET_PX` の import を戻した。`requestLeave` 経由の onClick は残す。
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R31. 作り手の言葉の全画面検査が、tasks 6.2 の材料（`named_source` の引き継いだソース・対象の日 0 のソース）を作らず、各画面の読み込みも待たずに `innerText` を集める。R4 の (a) は HEAD でも未対応で、読み込み中の画面を検査しうる（コード読み）。
- 成果物: web/e2e/ch31-plain-words.spec.ts
- 根拠: web/e2e/ch31-plain-words.spec.ts:23-51（`routeCoverageMaterials` に `named_source` / `denominator: 0` が無い）、:71-89（`open()` は `main` の表示だけを待つ。ch31-nav.spec.ts の `open()` は R25・R27 で読み込み完了を待つ形に直っている）（final review。Important）
- kind: technical

- 処置: fixed 6.2 — `routeCoverageMaterials` で達成の先頭のソースを対象の日 0（`denominator: 0`）に、稼働状況の 2 番目のソースを `named_source: "c01-photo"` にし、`#/coverage` では「写真 を引き継ぎ」と「—」の必要な日が画面に出たことを確かめてから検査する。各画面は `waitLoaded()`（ch31-nav.spec.ts の `open()` と同じ読み込み完了の印）を待ってから `innerText` を集める。
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R32. マスタ・場所・気分の `rejectedOther` が「受け付けられませんでした（${kind}）」と内部のエラー名を文に出す。spec の規則 (3) の例外は衛星の節だけ。Task 6 F7 が閉じられていない。
- 成果物: web/src/messages.ts
- 根拠: web/src/messages.ts:634, web/src/messages.ts:689, web/src/messages.ts:742（final review。Important）
- kind: technical

- 処置: fixed 6.1 — マスタ・場所・気分の `rejectedOther` を「受け付けられませんでした」（種別の名前を含まない定数）にし、知らない種別の名前は `FailureDetails.tsx` の `WhyDetails`（「詳しく」）を開いたときだけ出す。`attributes.ts` に `Problem` と `rejectionProblem` / `kindRejectionProblem` を足し、`places.ts` の `outcomeMessage` も `Problem` を返す。MasterView・PlaceForms・FeelView が文と「詳しく」を分けて描く。単体（attributes.test.ts・places-change.test.tsx）を文と「詳しく」の両方で見る形に直した。
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R33. `noteDirty` が読み込みで設定されない `sentNote`（`useRef(null)`）と比べるため、保存済みのひとことがある日に欄を直して元に戻すと、送らない（`lastNote` と同じ）のに dirty と数えられ、確かめと `beforeunload` が誤って出る。spec (1) の「開いたときに出したひとこと」は `lastNote`（コード読み）。
- 成果物: web/src/FeelView.tsx
- 根拠: web/src/FeelView.tsx:130, web/src/FeelView.tsx:323（final review。Minor）
- kind: technical

- 処置: fixed 2.1 — `noteDirty` を `lastNote`（最後に送ったひとこと、まだ送っていなければ開いたときに出したひとこと）と比べるようにした（`day`・`phase`・`latest`・`lastNote` の計算を `noteDirty` の前へ移した）。e2e「保存済みのひとことを直して元に戻したら、確かめずに移る」を足し、修正前の FeelView では落ちることを確かめた。
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R34. 上限を超えたひとことがある状態で快–不快を押すと値が `hold` で保留されるが、`heldValueRef` が `leaveParts` に入らず、そのまま離れると確かめの一覧に「ひとこと」しか出ない（コード読み）。
- 成果物: web/src/FeelView.tsx
- 根拠: web/src/FeelView.tsx:427-431, web/src/FeelView.tsx:136-138（e2e の web/e2e/ch31-feel-leave.spec.ts は保留の後にひとことを直して送っている間だけを見る）（final review。Minor）
- kind: technical

- 処置: fixed 2.1 — 上限超過で値を保留した印を描画にも持つ（`heldValue` の state。`heldValueRef` と同じ所で立て・下ろす）。`valueDirty` に含め、離れる確かめの一覧に「快–不快と元気さの値」を出す。e2e「上限超過で値を保留したまま離れると、確認に値も出す」を足し、修正前の FeelView では落ちることを確かめた。
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R35. `SiteNav.currentDestination` が Root の経路と食い違い、`#/day/abc` や今日の日付に末尾 `/` を付けたアドレスで Root は今日の 1 日の画面を出すのに、並びはどれも今いる画面にしない（Task 1 F11 が未解決）。
- 成果物: web/src/SiteNav.tsx
- 根拠: web/src/SiteNav.tsx:19-30（`dayFromHash` で判定すれば揃う）（final review。Minor）
- kind: technical

- 処置: fixed 1.1 — `currentDestination` の 1 日の画面の判定を Root と同じ `dayFromHash` にした（今日の日付・日付なし・末尾 `/` 付きは「今日」、ほかの日付は今いる画面にしない）。`#/day/abc` のように Root が今日の 1 日を出す解釈できないアドレスは末尾の既定で「今日」。site-nav.test.tsx に `#/day/2026-09-15/`・`#/day/abc`・`#/day`・`#/`・空を足した。
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## R36. 並びの測定で帯が 1 つも無いと `bandBottom` が `-Infinity` になり、「帯の下にある」の比べが何も見ていない。
- 成果物: web/e2e/ch31-nav.spec.ts
- 根拠: web/e2e/ch31-nav.spec.ts:73（final review。Minor）
- kind: technical

- 処置: fixed 1.2 — 並びの PC の測定で `/api/outages` を差し替えて途切れの帯を必ず出し、帯の下端の一覧が 1 件以上あることを確かめてから比べる（`-Infinity` で何も比べない状態を無くした）。
- 判定: ADDRESSED（re-review 7 @a37030ed6b5a215ff52ef8137cfea79aef502dc7）

## final review 2（5a99e38..0812109）

## R37. 気分の画面で R32 の「詳しく」（`WhyDetails`）が `role="status"` の div の中にあり、知らせの読み上げに summary「詳しく」も混ざる。R13 と同じ型で、MasterView・PlaceForms は alert の外に置いているのに気分の画面だけずれている。
- 成果物: web/src/FeelView.tsx
- 根拠: web/src/FeelView.tsx:490-514（`{notice?.why !== undefined && <WhyDetails … />}` が `<div role="status" data-testid="feel-notice">` の内側の :513）。直し方: status の div の閉じタグの後ろへ移す（final review 2。Minor）
- kind: technical

- 処置: fixed 6.1 — `WhyDetails` を `role="status"` の外へ移し、知らせの本文だけを status として読ませる。回帰試験で status に「詳しく」も内部種別も入らず、詳細にだけ入ることを確認した。
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R38. 知らない種別の名前が「詳しく」の中だけに出ることを描画で確かめる試験が places-change.test.tsx にしか無く、FeelView の rejected 分岐と MasterView の `WriteForm`・`NameForm` では `<WhyDetails>` を消しても全部緑になる（文に名前が出ないことは型と attributes.test.ts が守る）。
- 成果物: web/src/__tests__/FeelView.test.tsx, web/src/__tests__/master-form.test.tsx
- 根拠: web/src/__tests__/places-change.test.tsx:173 だけが見る。web/src/FeelView.tsx:384-397、web/src/MasterView.tsx:580-586、web/src/MasterView.tsx:659-665 に対応する試験が無い（final review 2。Minor）
- kind: technical

- 処置: fixed 6.1 — FeelView、MasterView の WriteForm と NameForm それぞれで、知らない種別が本文に出ず `WhyDetails` にだけ出る描画回帰試験を追加した。
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R39. 新しいファイル `leave.tsx` と `FailureDetails.tsx` に SPDX の頭書きが無い（他の新しいファイル、例えば SiteNav.tsx には付いている）。`tools/check-spdx.sh` は頭書きの無いファイルを見逃すので CI は落ちない。
- 成果物: web/src/leave.tsx, web/src/FailureDetails.tsx
- 根拠: web/src/leave.tsx:1、web/src/FailureDetails.tsx:1（web/src/SiteNav.tsx:1 の `// SPDX-License-Identifier: …` と比べた）（final review 2。Minor）
- kind: technical

- 処置: fixed 6.1 — 両方の新規 TypeScript ファイルの先頭に既存ファイルと同じ AGPL-3.0-only WITH AdditionRef-ashiato-play-services の SPDX 頭書きを置いた。
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R40. `places.rejectedOther` の字下げが 4 桁で、`places` の他の鍵（6 桁）とずれている（体裁のみ）。
- 成果物: web/src/messages.ts
- 根拠: web/src/messages.ts:690-691（final review 2。Minor）
- kind: technical

- 処置: fixed 6.1 — `places.rejectedOther` を同じオブジェクト内の鍵と同じ字下げにそろえた。
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）

## R41. 上限超えで値を保留した後、ひとことを前に送った文と同じ所まで削って欄を離れると、`keepNote` が先に return して保留した値が送られず、ボタンは押された見た目のまま残る。R34 の直しで離れるときの確かめには値が出るようになったが、とどまっている間は気付きにくい。CH31 以前からある振る舞い（範囲の外なら申し送りでよい）。
- 成果物: web/src/FeelView.tsx
- 根拠: web/src/FeelView.tsx:475（`keepNote` の早期 return。保留の印 `heldValue` は立ったまま）（final review 2。Minor）
- kind: technical

- 処置: fixed 2.1 — ひとことが元の文と同じでも保留した値があれば `keepNote` が送信を続けるようにした。上限超過で値を保留し、ひとことを空へ戻して欄を離れても値を送る unit 回帰試験を追加した。
- 判定: ADDRESSED（re-review 8 @9a0af36c9d5d5048036daeb344ae09b0b42a4377）
