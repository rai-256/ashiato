# CH31 spec の独立レビュー（spec --draft・第 1 回の先読み）

対象: `openspec/changes/ch31-shared-nav-plain-words/`（proposal・specs 4 本・design・tasks）と `docs/changes/CH31.md`。
本人の答えはまだ無い。`deep.md` の `（答え待ち・推奨: …）` は推奨として読み、推奨（`deep-questions.json` の draft・recommended）が写っているかを見た。

## 機械の検査（先に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate ch31-shared-nav-plain-words --strict` | `Change 'ch31-shared-nav-plain-words' is valid`（rc=0） |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`。warn は FR-109（この change と関係なし）。change なので観点 8（再生成との一致）は無い |
| `python3 scripts/check_scenarios.py . ch31-shared-nav-plain-words` | `FAIL (担保なし 30 件)`。30 件はすべてこの change の新しい Scenario・直した Scenario で、spec の段ではまだテストが無い。30 件の名前を `tasks.md` の `Scenario: <名前>` と機械で照らすと **30/30 がどこかの Task に割り当て済み**。指摘にしない |
| `python3 scripts/review_triage.py . ch31-shared-nav-plain-words` | `triage: FAIL (5 件)` —— `deep.md R1/R2/R3/R9/R11: escalated なのに deep.md に R<n> が無い` → R15 |
| `python3 scripts/spec_overlap.py candidates . ch31-shared-nav-plain-words` | 1 件: `st45-satellite-read-gate` / `設定画面に「衛星と資格情報」の節がある`（名指し・相手 MODIFIED）→ 観点 7 |
| `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` | 「合言葉」4 件（`docs/requirements.md` の語。指摘しない）・「の道」1 件 → R16 |
| `python3 scripts/provisional.py check openspec/changes/ch31-shared-nav-plain-words` | rc=0（台帳は空。design の（仮）は `pr_body.py:78`・`deep_draft.py:137` が design から直に読むので、台帳に無くても漏れない。指摘にしない） |

---

## 観点 1: deep の決定（推奨）が正典に写っているか

確かめた範囲: Q1 の draft の各文（置き場所・1 行・今いる画面の示し方・過去の日の「今日」・場所のタブと衛星の節・暦に無い日付・勘定・気分の画面の戻り・ログイン画面）、Q2〜Q5 の recommended の gain と context、Q6 の recommended と points。数値（24 px・48 px・44 px・360 px・2 px・2,000 字・95 %）が Scenario にあることも確かめた。
MODIFIED にしていない正典の Scenario が、この change が変える文字や外す行き先を固定していないかも grep で見た（`archive-shape`・`形の確認`・`引き継`・`登録簿`・`で作った`・`分母`・`行き先`・`入口`）。personal-entities/spec.md:1700（稼働状況からマスタ管理への入口を押す）・external-ingestion/spec.md:818・:866（箱に形の確認を待つことを文字で出す）は新しい形でも成り立つ。登録簿・引き継ぎを画面の字面で固定した Scenario は無い（external-ingestion の「登録簿」はサーバの表の語）。
大半は写っている。写り方がずれているのは次の 4 件。

## R1. 勘定の起点を「本体の上端」にしたので、並びの行に加えてログアウトの行と上の帯も勘定から外れた。Q1 の推奨は並びの行だけを除くもの
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/collection-coverage/spec.md
- 根拠: deep-questions.json Q1 の draft「稼働状況のひとスクロールの予算は、書庫の箱と同じく**並びの行の高さを除いて**数える」/ delta の collection-coverage/spec.md:30「稼働状況の画面の本体の上端（どの画面にも付く上の帯と共通の行き先の並びの下）から」・:175「稼働状況の画面の本体の上端から 800 CSS px」/ 正典 openspec/specs/collection-coverage/spec.md:972「**画面の上端**から 800 CSS px」/ web/e2e/archive-layout.spec.ts:100-102（`gridBottom` は `g.y + scrollY + g.height` で、頁の上端から測っている。ログアウトの行と帯を含む）/ web/src/session.tsx:61（ログアウトの行は `Gate` が全画面の先頭に置く）。delta の :47 は「上の帯は前から格子の勘定に入っていなかった（勘定の試験は本体だけを描いて数えている）」と書くが、それは jsdom の試験の話で、正典の文と e2e は頁の上端から数えている。docs/changes/CH31.md:47 は予算を「壊してはいけないもの」に入れている
- kind: premise
- 提案: 起点を「頁の上端から、並びの行の高さ（48 px 以下）を除いて」に直して Q1 の推奨に合わせるか、ログアウトの行と帯も外すなら、その旨を Q1 の draft・context に書いて本人に見せる。どちらでも、`archive-layout.spec.ts` の 800 px の試験（`test.fail`）が Scenario と同じ起点で測るよう、Task 3.1 か 3.2 に直す工程を足す
- 処置: escalated —— Q1（本人の答え待ち）の draft「並びの行の高さを除いて数える」のとおりに specs/collection-coverage/spec.md を直した（起点は正典どおり画面の上端、並びの行は上限 48 px で除く）。本人は Q1 でこの勘定を見て選ぶ。design D1・Task 3.1 に archive-layout.spec.ts の 800 px の試験を並びの行を引いて測る工程を足した

## R2. 確かめを掛ける行き先の列挙から、30 日の暦の日と承認待ちの帯のリンクが抜けている。そこから離れると書きかけは黙って消える
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/subjective-log/spec.md
- 根拠: subjective-log/spec.md:28（確かめを掛けるのは「共通の行き先の並び・「一覧へ戻る」・前の日へ・次の日へ」だけ）/ web/src/FeelView.tsx:468（`<Calendar … onPick={goto} />`）と :173（`goto` は `window.location.hash` を書き換える。前の日へ・次の日へと同じ経路）/ 正典 openspec/specs/subjective-log/spec.md:998「暦の日を押すと、その日を対象にする」/ web/src/ApprovalBand.tsx:50（帯は気分を書く画面にも付き、`#/settings/satellites` へのリンクを持つ）/ design.md:133「画面の中で離れる道は全部ふさぐ」と食い違う。Q6 は `loss: discarded`
- kind: technical
- 提案: 列挙に「暦の日」と「上の帯のリンク」を足す（Q6 の推奨の範囲の中。作るものは増えない —— 暦は `goto` を通るので、確かめは同じ場所に掛かる）。ch31-feel-leave に暦の日を押す Scenario を 1 本足す
- 処置: fixed specs/subjective-log/spec.md —— 確かめを掛ける操作に暦の日・上の帯のリンク・ログアウトを足し（design D6）、送り直し待ちの Scenario で前後の日・暦の日・ログアウトを見る。Task 2.1・2.2

## R3. ブラウザの戻る・タブを閉じる・ログアウトでは確かめず書きかけが消える、という決定が Q6 の問いに出ていない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/design.md
- 根拠: subjective-log/spec.md:34「ブラウザの戻るの操作・タブを閉じる操作には、この確かめを掛けない」/ design.md:68-73（D6（仮）。反転条件は「失ったと言ったら別の change で」）/ web/src/session.tsx:61-70（ログアウトのボタンは気分を書く画面の上にもあり、押すと `FeelView` ごと消える。列挙にも除外にも無い）/ deep-questions.json Q6 の points 2 は今の戻るで消えることを述べるが、推奨の案（確かめてから移る）の gain・cost には、戻る・ログアウトは確かめないことが書かれていない。D6 は失う側（discarded）を選んだ決定に（仮）を付けている
- kind: irreversible
- 提案: Q6 の推奨の cost に「ブラウザの戻る・タブを閉じる・ログアウトでは今までどおり確かめずに消える」を書いて本人に見せる。ログアウトを確かめるか除くかを specs に書く。D6 の（仮）は外す（失わない側を選んだ決定ではない）
- 処置: escalated —— Q6（loss: discarded。本人の答え待ち）の推奨の代償に「ブラウザの戻るでは確かめられず、今までどおり消える」を書き、本人が Q6 で見て選ぶ。ログアウトは確かめる側に入れ、タブを閉じる・読み込み直すは beforeunload で確かめる Scenario を足した。design D6 の（仮）は外した

## R4. 確かめの文が「送っていないひとことがあります」だけで、快–不快の値だけが送り直しを待っているときにも同じ文が出る
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/subjective-log/spec.md
- 根拠: subjective-log/spec.md:28（文は「送っていないひとことがあります。捨てて移りますか」で固定）/ :26（(2) 届かずに送り直しを待つ記録）/ :61-64（Scenario: 快–不快を押しただけで送り直しを待つ状態でも確かめが出る —— このときひとことは無い）/ :27（(3) 送っている途中の記録。このとき「捨てて移る」を選んでも、送りは止まらず届くことがある）
- kind: technical
- 提案: 文を何を失うかに合わせる（例:「送れていない記録があります（快–不快・ひとこと）。移るとこの画面から消えます」）か、(1)〜(3) ごとに文を分ける。Q6 の推奨の文を直すことになるので、Q6 の gain の文も揃える
- 処置: fixed specs/subjective-log/spec.md —— 文を「送っていない入力があります。移ると、この画面から消えます」にし、何が送れていないか（ひとこと・快–不快と元気さの値）を添える。design D5・Q6 の gain も揃えた

---

## 観点 2: Scenario が検証可能か

確かめた範囲: specs の Scenario 65 本（MODIFIED で写しただけのものを含む）の WHEN / THEN。1 つの THEN に測るものを束ねた Scenario（「並びの行き先は 24 px を下回らず、横に揺れない」の大きさ・横スクロール・フォーカス、「「どうすれば？」を押すと…」の開く・畳む・高さ など）は、tasks（1.2・4.2）がそれぞれの値を同じ試験で測ると書いているので、片方だけで緑になる形ではない。指摘にしない。

## R5. 「画面に作り手の言葉を出さない」が、本人の記録と入力にも掛かる。1 日の画面の記録の題やドメイン、書庫のファイル名に当たる文字があれば、SHALL が成り立たない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md
- 根拠: browsing-views/spec.md:72-80（「どの画面にも…見える文字として出さない」。除くのは衛星の節と候補の座標だけ）/ web/src/DayView.tsx:714（記録の行は `r.title` と `r.domain` をそのまま出す。窓の題が `deploy.sh - …` や `my_notes.txt` なら (1)・(3) に当たる）/ web/src/messages.ts:355・340-341（書庫の箱は書庫の名前と中のパスを出す）/ 場所の名前・個人属性・ひとことも本人が入れた文字。e2e（tasks.md:98-101）は偽データで緑になるが、Requirement の文は本人の実データで破れる
- kind: technical
- 提案: 規則の対象を「画面そのものの文（見出し・ラベル・知らせ・失敗の文）」に限り、本人の記録・本人が入れた値・取り込んだファイルの名前は除く、と Requirement に書く。D11 の検査は `messages.ts` 由来の文字だけを集めるか、記録・入力の要素を `data-testid` で除く形にする
- 処置: fixed specs/browsing-views/spec.md —— 規則の対象を画面そのものの文に限り、本人の記録の中身・入れた値・取り込んだファイルの名前を外した。design D11 と Task 6.1・6.2 で `data-user-content` の要素を検査から除く

## R6. 「並びの外に同じ 4 つの画面への行き先を置かない」と位置の Scenario が、帯のリンク・暦に無い日付の画面と食い違い、測れない画面がある
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md
- 根拠: browsing-views/spec.md:8・:19（並びの外にこの 4 つの画面への行き先は無い）/ web/src/ApprovalBand.tsx:50（帯は `#/settings/satellites` へ。設定の画面への行き先で、CH31.md:50 は帯を「壊してはいけないもの」にしている）/ web/src/Root.tsx:63（暦に無い日付の画面に `#/day/` の「今日へ」。tasks.md:24 の外す一覧に無く、tasks.md:29 の検査（`href` が `#/day/`）で落ちる）/ browsing-views/spec.md:24（「その画面の見出しの上端より上」）—— 暦に無い日付の 2 つの画面には見出しが無い（web/src/Root.tsx:61-64・web/src/FeelView.tsx:75-80 は `<p role="alert">` とリンクだけ）
- kind: technical
- 提案: 「4 つの画面への行き先」を `href` が `#/day/`・`#/coverage`・`#/master`・`#/settings` ちょうどのリンクと定め、上の帯のリンクは除くと書く。Root.tsx:63 は外すか例外にするかを決め、外すなら Task 1.1 の一覧に足す。位置の Scenario は、見出しの無い画面では「本体の最初の要素の上」で測ると書く
- 処置: fixed specs/browsing-views/spec.md —— 「重ねない」を href がちょうど 4 つのアドレスのリンクと定め、上の帯のリンク・前後の日・気分の入口は除くと書いた。Root.tsx の「今日へ」のリンクは外す（design D1・Task 1.1）。見出しの無い画面は本体の最初の要素と比べる

## R7. ログイン画面の「中央」を測る枠が決まっていない。見出しを枠の外に置いて全体を中央に寄せると、入力欄とボタンの枠は 2 px に入らない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md
- 根拠: browsing-views/spec.md:114（「入力欄とボタンを囲む枠」の中心が画面の中心から 2 px 以内）/ :104（見出しは入力欄の上）/ design.md:118（見出しは「フォームの上」で、`main` を縦横中央揃え）/ tasks.md:108（測るのは「フォームの `boundingBox`」）/ web/src/session.tsx:147（断りの文はフォームの中に出て、フォームの高さが変わる）。見出し＋フォームを中央に置けば、フォームの縦の中心は見出しの高さの半分ずれる
- kind: technical
- 提案: 測る枠を「見出しと入力欄とボタンをまとめた枠」か「フォーム（見出しを含む）」のどちらかに決めて、Scenario・D12・Task 7.1 で同じ語にする。断りの文が出た状態は測らない（開いた直後）と書く
- 処置: fixed specs/browsing-views/spec.md —— 測る枠を「ログインの枠（見出しと入力欄とボタン）」に決め、開いた直後（断りの文が無い状態）で測ると書いた。design D12・Task 7.1 も同じ語

## R8. Requirement の本文だけが言っていて、Scenario が無い主張が 8 つある
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/subjective-log/spec.md
- 根拠: (a) subjective-log/spec.md:6「日付を含まないアドレスで開いたときは今日の 1 日の画面へ戻す」—— Scenario は :12-15 の日付ありだけ / (b) subjective-log/spec.md:8「戻る道を 24×24 px 以上・フォーカスを見えるように」—— Scenario に無い / (c) subjective-log/spec.md:28「次の日へ」—— Scenario は前の日へ（:61-64）だけ / (d) browsing-views/spec.md:79「表示名が分からないときは「前のソース」」—— Scenario は :96-99 の表示名がある場合だけ / (e) browsing-views/spec.md:106「入力欄とボタンの色と角を、ほかの画面と同じにする」—— :111-119 に無い / (f) collection-coverage/spec.md:38「読み上げの名前を「収集が動いていた日数」にする」—— Scenario も tasks.md:57-58 の検証も無い / (g) external-ingestion/spec.md:7「開いても閉じても、読めなかったこと・格納の失敗を省かない」—— :19-22 は高さだけで、読めなかった行が残ることを見ていない / (h) external-ingestion/spec.md:8「どうすれば？」を 24×24 px 以上 —— Scenario に無い（パスはどれも openspec/changes/ch31-shared-nav-plain-words/specs/ の下）
- kind: technical
- 提案: (a)〜(h) に Scenario を 1 本ずつ足し（どれも e2e で測れる値）、tasks の該当 Task の `Scenario:` 一覧と grep の検証に足す。足さないものは Requirement の本文から外す
- 処置: fixed specs/subjective-log/spec.md —— (a)(b) subjective-log に Scenario 2 本、(c) 送り直し待ちの Scenario に次の日へ・暦の日、(d)「前のソース」の Scenario、(e) ログイン画面の Scenario に色と角、(f) 達成の Scenario に読み上げの名前、(g)(h) external-ingestion に Scenario 1 本と 24 px。tasks の Scenario 一覧と grep に足した

## R9. 失敗の文の Scenario が「利用者の言葉で出て」としか言っておらず、何を見れば真かが書かれていない。操作の失敗は Scenario が無い
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md
- 根拠: browsing-views/spec.md:94「失敗したことと失われていないことが利用者の言葉で出て」—— 観測できるのは `status_500` が無いことだけ / :78 の Requirement は「読み出しや**操作**に失敗したとき」/ design.md:83-85（D8（仮）は文の形と例を持つが specs に無い。対象に「消える件数」「気分」など操作の失敗を含む）/ web/src/messages.ts:465（`purgeFailed`）。同じ型で、browsing-views/spec.md:29「フォーカスのある行き先に周りと区別できる輪郭が出る」も測り方（輪郭の幅や色の比）が書かれていない
- kind: technical
- 提案: THEN を「今の文から括弧の中のエラーの名前を除いた文（例: 「1 日の並びの読み出しに失敗しました。滞在や記録が無いのではありません。」）が出る」のように字面で書く。操作の失敗（消える件数を数えられない、など）を 1 本足すか、Requirement を「読み出し」に絞る。輪郭は既存の `FOCUS_ATTR` の Scenario（ほかの画面の NFR-22 の測り方）と同じ言葉で書く
- 処置: fixed specs/browsing-views/spec.md —— Requirement と THEN を「今の文から括弧の中を除いた文」の字面にし、操作の失敗（消える件数）の Scenario を足した。輪郭の測り方は既存の正典と同じ言葉で、Task 1.2 に既存の FOCUS_ATTR の e2e と同じ測り方と書いた

---

## 観点 3: 置き場の誤り

確かめた範囲: design の D1〜D14 のうち観測できる振る舞いを述べるもの（D2・D3・D5・D6・D7・D8・D9・D10・D11・D14）と、specs の中の実装の名前。D3（今いる画面の表）・D5〜D7・D9・D14 の振る舞いは specs にある。specs に関数名・crate 名・列名は無い（`#/…` のアドレス・`aria-*` は画面で観測できる値）。proposal の Capabilities（4）・`specs/` のディレクトリ（4）・CH31.md の `capability:`（4）は一致し、前倒しは無い。

## R10. 基準が混ざる日の一覧の上の文の形が design（D10）にしかない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/design.md
- 根拠: design.md:97（混ざる日は「（一部の滞在は 半径 R2 m・M2 分）」）/ browsing-views/spec.md:189（Requirement は「一覧の上にそのすべての基準を出し」だけ）/ :201-203（Scenario は「一覧の上に 2 つの基準が出て」）—— 2 つ目の基準が「滞在は、…時間です」の文で出るのか括弧の形で出るのかを specs が決めておらず、archive の後の正典から落ちる。deep-questions.json Q2 の gain は「行に添える文も同じ言い方にする」と言うが、spec の行の文は「半径 R m・M 分」で、一覧の上の文と言い方が違う
- kind: technical
- 提案: 混ざる日の一覧の上の文の形を Requirement に写し、Scenario の THEN にその字面を書く。行の「半径 R m・M 分」が Q2 の「同じ言い方」に当たるかを Q2 の gain の文と揃える
- 処置: fixed specs/browsing-views/spec.md —— 混ざる日の一覧の上の文の形を Requirement に写し、Scenario の THEN に字面を書いた。行の「半径 R2 m・M2 分」は Q2 の推奨（行に添える文も同じ言い方）の短い形で、一覧の上と同じ値を出す

## R11. 並びの行の 48 px の上限を collection-coverage が「browsing-views が定める」と書くが、browsing-views の本文に 48 px が無い
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md
- 根拠: collection-coverage/spec.md:30（「共通の行き先の並びは browsing-views の…が定め、その行の高さを 48 CSS px 以下に収める」）/ browsing-views/spec.md:5-10（1 行に置くとはあるが、行の高さの上限は無い）/ collection-coverage/spec.md:187-190（48 px の Scenario は collection-coverage 側だけ）
- kind: technical
- 提案: 並びの行の高さ 48 px 以下を browsing-views の「どの画面も、同じ位置に…」の本文に置き、collection-coverage はそれを引くだけにする（Scenario はどちらに置いてもよいが、本文と同じ capability に置く）
- 処置: fixed specs/browsing-views/spec.md —— 1 行・48 px 以下を「どの画面も、同じ位置に共通の行き先の並びを持つ」の本文に置き、Scenario もそこへ移した。collection-coverage は引くだけにした

---

## 観点 4: tasks が検証を持つか

確かめた範囲: 1.1〜9.2 のすべての `- [ ]` のコマンドと終了条件、依存の順（並び → 気分の確かめ → 文言 → 全画面の検査 → 録画 → 全体）、人間の確認待ちの書き方。依存の順に誤りは無い。

## R12. Task 8.2 の検証はファイルがあるかだけで、録画が撮れるかも base の録画を撮る工程も無い
- 成果物: openspec/changes/ch31-shared-nav-plain-words/tasks.md
- 根拠: tasks.md:121（`scenarios.d/*_ch31.json` があって `spec` のパスがあることだけを見る。`.rec.ts` が 1 行も動かなくても rc=0）/ tasks.md:120（「base の commit でも撮れるように」と書くが、どの Task も base を撮らない）/ docs/changes/CH31.md:60（完了の判定 6「前の画面とは、同じシナリオを base で撮った録画で比べる」）/ 依頼の逐語「前後のスクリーンショットを確認バッチで見せる」（CH31.md:39）
- kind: technical
- 提案: 8.2 に `scripts/record-run run HEAD --story CH31` と `scripts/record-run run <base の commit> --story CH31`（`--story` に CH を渡せないなら、渡せる形）を検証として足し、rc=0 と動画ができたことを終了条件にする。base の録画を確認バッチの側が撮るなら、そう書く
- 処置: fixed tasks.md 8.2 —— 後の画面（HEAD）と前の画面（merge-base）を `scripts/record-run run … --story CH31` で撮ることを検証に足した

## R13. 「仮」のコメントを外したことの検証が無く、Root.tsx にも同じ古いコメントが残る
- 成果物: openspec/changes/ch31-shared-nav-plain-words/tasks.md
- 根拠: tasks.md:24（App.tsx のコメントを消す。検証は :26-27 の vitest だけで、コメントが残っていても通る）/ web/src/Root.tsx:53（「入口は S-1 の見出しの行。入口を決め直すのは ST25」—— 並びを Root に置いた後は事実と違う）/ 依頼の項目 1「App.tsx の「仮」のコメントを外す」（CH31.md:34）
- kind: technical
- 提案: 1.1 に `bash -c '! grep -rn "入口を決め直すのは ST25" web/src'` rc=0 を足し、Root.tsx:53 のコメントも直す対象に入れる
- 処置: fixed tasks.md 1.1 —— `! grep -rn "入口を決め直すのは ST25" web/src` rc=0 を足し、Root.tsx のコメントも直す対象に入れた

---

## 観点 5: change の文書（`docs/changes/CH31.md`）と specs が合っているか

確かめた範囲: 「完了の判定」は空でなく、7 項が deep の推奨・specs と合う（3 の字面「動いていた日／対象の日／必要な日（95 %）」・5 つの規則）。「依頼（逐語）」の節は `git diff docs/changes/CH31.md` で HEAD の逐語から字が変わっていない（場所が `価値` から `依頼（逐語）` へ移っただけ）。「壊してはいけないもの」の 7 項のうち、行き先が残ること・160 px・44 px・気分の 3 つの決まりは Scenario か正典の既存 Scenario が持ち、API・サーバは Task 9.2 の差分の検査が持ち、衛星の節と帯は既存の e2e（Task 1.2 が走らせる `st38-approvals.spec.ts`・`st59-change-secrets.spec.ts` と、Task 9.1 の全体）が持つ（9.2 は `web/src/` を丸ごと許すので、帯と衛星の節は守らない）。依頼の範囲を越える分（ログイン画面の見出し・確かめ）は deep Q1・Q6 に決定がある。依頼より狭い分 —— F3 が挙げた設定の衛星の識別子を残すこと、項目 3 の「入力欄を揃える」を 44 px のままにすること —— は Q4・Q1 の推奨（本人の答え待ち）に依る。予算の項は R1。

## R14. 完了の判定 1 は ch31-nav と ch31-feel-leave が 360 px と PC の幅で通ることを言うが、Scenario と tasks は大半を片方の幅でしか測らない
- 成果物: docs/changes/CH31.md
- 根拠: docs/changes/CH31.md:55（「`ch31-nav.spec.ts`・`ch31-feel-leave.spec.ts` が 360 px と PC の幅で通る」）/ web/playwright.config.ts:52（project は Desktop Chrome 1 つだけ）/ subjective-log/spec.md:41-79（幅を書いた Scenario は :76-79 の 360 px だけ）/ browsing-views/spec.md:26-29（360 px だけ）・:31-34・:50-68（幅の指定なし）/ tasks.md:16（両方の幅で測るのは「並び・ログイン画面・確かめ」）
- kind: technical
- 提案: 完了の判定 1 を、両方の幅で測る Scenario（位置・48 px・ログイン）に限る書き方に直すか、ch31-feel-leave の戻る道と確かめの Scenario に 1,280 px を足して Task 2.2 に書く
- 処置: fixed 2.2 —— docs/changes/CH31.md の完了の判定 1 を、両方の幅で測るものを名指す書き方にした。戻るリンクの Scenario は 360 と 1,280 の両方で測る

---

## 観点 6: 答えが写ったか

観点 6: 該当なし（spec --draft の第 1 回の先読みで、本人の答えがまだ無い。`answers.md` は作らない）

## 観点 7: 走っている change との前提関係
- st45-satellite-read-gate / 設定画面に「衛星と資格情報」の節がある: 独立（ST45 が変えるのは節の頭の文だけで、CH31 が引く識別子と登録の形を出す文は変わらない。CH31 は衛星の節を規則から丸ごと除き、節の文言を触らない）

確かめた範囲: `origin/main` と `origin/docs/st45-upstream` の ST45 の delta（同じ commit 時刻 2026-12-05 11:33）。正典 satellite-platform/spec.md:339・:344・:345 の文は ST45 の delta でも同じ。

---

## 機械の検査からの指摘

## R15. 機械の検査: deep.md が escalated の R1・R2・R3・R9・R11 を名指していない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/deep.md
- 根拠: `python3 scripts/review_triage.py . ch31-shared-nav-plain-words` → `[FAIL] deep.md R1: escalated なのに deep.md に R1 が無い`（R2・R3・R9・R11 も同じ）/ scripts/review_triage.py:642-644（deep.md の本文に R 番号の文字があるかを見る）/ deep.md:5-34（Q1〜Q6 に R の参照が無い）
- kind: technical
- 提案: deep.md の該当する Q に出どころを 1 行ずつ書く（Q6 ← review/deep.md R1、Q1 ← R2・R3、Q4 ← R9、Q5 ← R11）。record が deep.md を書き直すときに消えない書き方にする
- 処置: fixed deep.md —— Q1・Q4・Q5・Q6 に出どころ（review/deep.md R1・R2・R3・R9・R11）の行を足した

---

## 観点 8: 文

## R16. 「行き先」が、押すリンクとその先の画面の両方の意味で使われている。「戻る道」「設定への道」も比喩
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md
- 根拠: browsing-views/spec.md:7（「並びの行き先を、「今日」は今日の 1 日の画面（`#/day/`）…にする」—— 先の画面の意味）/ :9（「並びの行き先を 24×24 CSS px 以上にし」—— 押すリンクの意味）/ :134（「設定への道」。`python3 scripts/wording.py` が「の道」を挙げた）/ subjective-log/spec.md:7・:8（「この戻る道」）。依頼の逐語（CH31.md:28「戻る道が無い」）は本人の言葉なので指摘しないが、Requirement の本文では大きさを測る対象が要素なのか画面なのかが読めない
- kind: technical
- 提案: 要素は「リンク」（例:「並びのリンクを 24×24 CSS px 以上に」「「← M 月 D 日の一覧へ戻る」のリンク」）、先の画面は「行き先」と書き分ける。重大度は低
- 処置: fixed proposal.md —— specs と proposal で、押す要素は「リンク」、先の画面は「行き先」と書き分け、「戻る道」「設定への道」を「戻るリンク」「設定へのリンク」に直した（依頼の逐語の引用は残す）


---

# 第 1 回の答え（Q1）を写した版の確かめ（spec --answers Q1・2026-12-10）

対象: 直前の commit（`492536cc0`）からの作業ツリーの差分（`git diff HEAD -- openspec/changes/ch31-shared-nav-plain-words`）。
本人の答えは `deep-answers-1.txt` の Q1 と補足 4 行（逐語）。推奨と違うのは並びの置き場所（携帯の幅は画面の下に固定、PC の幅は上の行）だけ。

## 機械の検査（先に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate ch31-shared-nav-plain-words --strict` | `Change 'ch31-shared-nav-plain-words' is valid` |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109。この change と関係なし。change なので観点 8 は無い） |
| `python3 scripts/check_scenarios.py . ch31-shared-nav-plain-words` | `FAIL (担保なし 39 件 / 名無しの確認待ち 0 件)`。39 件の名前を `tasks.md` の `Scenario: <名前>` と照らすと **39/39 がどこかの Task に割り当て済み**（新しい 3 本「携帯の幅では、並びは画面の下に固定され、スクロールしても動かない」「並びの位置は幅 768 px を境に切り替わる」「携帯の幅で、下の並びは中身を隠さない」と、名前を変えた「PC の幅では、並びは帯の下・見出しの上の同じ位置にある」は Task 1.2 の本文と grep の検証の両方にある）。指摘にしない |
| `python3 scripts/review_triage.py . ch31-shared-nav-plain-words` | `triage: OK`（指摘 33 件 / 仮決め 0 件 / 要件へ戻すもの 0 件） |
| `python3 scripts/spec_overlap.py candidates . ch31-shared-nav-plain-words` | `[]`（0 件） |
| `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` | 「合言葉」3 件・「断り」2 件。どれも今回の差分の外（前のレビューで扱い済み）。網に掛からない言い換えは R24 |
| `python3 scripts/deep_draft.py status <change>` | `state: diverged`・`diverged: ["Q1"]`・`visual: ["Q1"]`（写し終えた印は `review/answers.md` が置く） |

## 観点 6: 答えが写ったか（Q1）

確かめた範囲: 補足 4 行のそれぞれと、deep.md Q1 の「仕様に効くこと」の 4 項目を、specs・design・tasks・proposal で 1 つずつ照らした。

- 置き場所（携帯は下に固定・PC は上の行）: browsing-views/spec.md:6（幅 768 未満は下端に固定、以上は帯の下・見出しの上）、Scenario :23・:28・:33、★ の文 :166、proposal.md:15、tasks 1.1（`@media`）・1.2（e2e の 4 本と grep の検証）・8.1（ui-direction の節）。写っている
- 今いる画面の示し方（推奨のまま）・気分を書く画面の戻り方（推奨のまま）・ログイン画面（推奨のまま）: 差分で触っていない（browsing-views の「今いる画面は…」・ログイン画面の Requirement、subjective-log は無変更）。推奨のまま残っている
- 下の並びが本文の最後の行・送るボタンを隠さない: browsing-views/spec.md:7 と Scenario :38、tasks 1.2（`elementFromPoint`）。写っている
- 予算から除く高さ（携帯では下の固定の並び）: collection-coverage/spec.md:30・:48 と Scenario 3 本、tasks 3.1。写っているが、言い方が 2 通りに読める（R17）・引用の出所が違う（R18）
- 本人が選んだ proto の形（`docs/briefs/CH31-proto.html:70-71`: 下のバーは `left:0;right:0;bottom:0`、リンクは `min-height:44px; flex:1`）: 左端 0・画面の幅・リンク 44 px・4 つで等分として browsing-views/spec.md:10・:31 に写っている

答え以外の変更（答えに無く、AI が決めた値・仕組み）は 3 つで、どれも（仮）の決定の中身として design に書かれている:
境の幅 768 CSS px（D15（仮）。spec :6・Scenario :33・tasks 1.1 / 1.2）、下の並びにも高さ 48 px の上限を掛けてリンク 44 px と組み合わせること（D2（仮）。spec :11・Scenario :48）、
中身を隠さないための頁の下の余白と `scroll-padding-bottom`（D15（仮）。tasks 1.1）。
DOM の順（帯 → 並び → 本文）は合意の版から変えていない（D1 は「置いたまま」と書くだけ）ので、答え以外の変更に数えない（ただし R23）。
勘定の扱い（下の並びは中身を押し下げず、覆うぶんを予算から差し引かない）は、Q1 の context（「携帯の下に固定する形は…画面の下 44 px を常に使う」「上の行に置くと格子がさらに 1 行ぶん下がる」）を本人が読んで選んだ帰結で、答えの写しに数えた。
premises.md の 1 行と Risks の 3 行は digest の外か説明だけで、振る舞いを変えない。

## R17. 稼働状況の勘定で、同じ並びに「除いて数える」と「差し引かない」が掛かり、Scenario の「覆う高さを除いて数えると」が 640 と 688 の 2 通りに読める
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/collection-coverage/spec.md
- 根拠: collection-coverage/spec.md:30（「共通の行き先の並びの高さ（48 CSS px を上限として）を除いて数える」の直後に「その覆う高さを予算から差し引かない（中身の位置は…画面の上端から数える）」）/ :167・:172・:177（THEN「画面の下に固定した共通の行き先の並びが覆う高さを除いて数えると（中身の位置は画面の上端から測る）」）。「除いて数える」を合意の版と同じく「中身の位置から並びの高さを引く」と読むと、幅 360 では並びが中身を押し下げないので、2 ソースの下端は 640 + 48 = 688 まで通る。design D1（design.md:34）と tasks 3.1（tasks.md:66。`archive-layout.spec.ts` の測り方を変えない）は「頁の上端からの位置をそのまま 640 / 800 / 1,280 と比べる」方で、こちらが Q1 の context と合う。Scenario の文だけでは、試験を書く者がどちらで測るかを決められない
- kind: technical
- 提案: 幅 360 の THEN を数で書く（例:「2 本目の Must のソースの直近 4 週の下端の、頁の上端からの位置（箱の高さを除き、並びのぶんは引かない）が 640 CSS px 以下」）。Requirement の :30 は「幅 360 では並びは中身を押し下げないので、並びのぶんは何も除かない」と言い切り、「除いて数える」は PC の幅の文だけに残す
- 処置: fixed specs/collection-coverage/spec.md —— Requirement を 2 文に分け、幅 360 では並びのぶんを位置から何も引かず、覆うぶんも予算から差し引かないと言い切った。勘定の Scenario 3 本の THEN を「頁の上端からの位置から箱の高さを引くと…640 / 1,280 CSS px 以下」の数で書き直した。design D1 も同じ測り方を書いた

## R18. 「本人の答えの補足『予算から除く高さ（携帯では下の固定の並び）』」は本人の逐語ではない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/collection-coverage/spec.md
- 根拠: deep-answers-1.txt:3-6（補足は 4 行で、置き場所・今いる画面・戻り方・ログイン画面だけ。予算の語は無い）/ deep.md:16（この句は「仕様に効くこと（次の `spec --answers Q1` で直す）」の項目で、記録の席が書いた要約）/ 引いている箇所: collection-coverage/spec.md:48、design.md:34。正典に入る注記が、本人の決めていない言い方を本人の言葉として残す。中身（覆うぶんを差し引かない）は Q1 の context を本人が読んで選んだ帰結として説明できるので、出所の書き方の誤り
- kind: technical
- 提案: 出所を「深掘り Q1 の本人の答え（携帯は下に固定）と、Q1 の context『携帯の下に固定する形は…画面の下 44 px を常に使う』」に直す。「本人の答えの補足」の引用符を外す
- 処置: fixed specs/collection-coverage/spec.md —— 注記と design D1 の出所を「深掘り Q1 の本人の答え（携帯は下に固定）と、本人が読んだ Q1 の context『画面の下 44 px を常に使う』」に直し、「本人の答えの補足」の引用を外した

## R19. Requirement の本文だけが言っていて、Scenario が無い主張が 3 つある
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md, openspec/changes/ch31-shared-nav-plain-words/specs/collection-coverage/spec.md
- 根拠: (1) collection-coverage/spec.md:30「PC の幅では並びは見出しの上の行にあり、その行の高さを除く」—— 勘定の Scenario（:164-187）はどれも 360 × 640 で、PC の幅の勘定を測るものが無い / (2) browsing-views/spec.md:10「4 つで幅を等分する」—— Scenario :31 は高さ 44 と並び全体の幅だけを見て、リンクごとの幅を見ない / (3) browsing-views/spec.md:7「キーボードでフォーカスを移した要素…が並びの下に隠れない」は全画面に掛かるが、Scenario :38 がフォーカスで測るのは気分を書く画面の 4 つの要素だけ（他の画面は最後の要素の下端だけ）。`scroll-padding-bottom` がフォーカスの移動で効くかはブラウザに依る（design D15 は仕組みを書くだけで確かめていない）
- kind: technical
- 提案: (1) は PC の幅の勘定を決まりにしないなら文を消す（予算の基準は 360 × 640 だけ）。(2) は Scenario :31 の THEN に「4 つのリンクの幅の差は 1 CSS px 以内」を足すか、本文から「等分」を外す。(3) は Scenario :38 の WHEN に「設定の画面で最後のボタンまで Tab で移る」など 1 画面を足すか、本文を気分を書く画面の 4 つに絞る
- 処置: fixed specs/browsing-views/spec.md —— (1) PC の幅の勘定の文は消した（予算の基準は 360 × 640 だけ）。(2) 「4 つのリンクの幅の差は 1 CSS px 以内」を本文と Scenario「携帯の幅では、並びは画面の下に固定され…」の THEN に足した。(3) Scenario「携帯の幅で、下の並びは中身を隠さない」の WHEN に、設定の画面で本文の最後のフォーカスできる要素まで Tab で移ることを足した。tasks 1.2 に同じ測り方を写した

## R20. design D2 の下の並びの組み立て（リンク 44 px＋上下 2 px の余白＋上の境界線）は 49 px で、自分の上限 48 px を超える
- 成果物: openspec/changes/ch31-shared-nav-plain-words/design.md
- 根拠: design.md:40（「リンクの高さ 44 px…と上下 2 px の余白と上の境界線で、どちらも 48 px に収める」—— 44 + 2 + 2 + 境界線 1 = 49）/ browsing-views/spec.md:10（リンクの高さ 44 以上）と :11（並びの高さ 48 以下）/ 本人が選んだ proto は `docs/briefs/CH31-proto.html:70-71`（`padding:4px 6px`・`border-top:1px`・`min-height:44px` で 53 px）。spec の 2 つの値は余白と境界線を合わせて 4 px 以下にすれば両立するが、D2 の書いた組み立てでは 1.1 の実装が Scenario :48 で落ちる
- kind: technical
- 提案: D2 を「上下の余白を合わせて 4 px 以下、境界線は余白の内側（または `box-shadow`）」に直すか、反転条件に沿って下の並びの上限を見直す。proto の 53 px との差（本人が見た形より余白が狭い）も D2 に 1 行書く
- 処置: fixed D2 仮 —— 下の並びはリンク 44 px と、境界線を含めた上下の余白を合わせて 4 px 以下にして 48 px に収めると直し、proto の 53 px から余白を 5 px 詰めることを書いた

## R21. 「並びの位置は幅 768 px を境に切り替わる」の THEN が、「画面の下に固定され」を何で測るかを書いていない
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md
- 根拠: browsing-views/spec.md:35-36（WHEN に高さが無く、THEN は「767 では並びが画面の下に固定され、768 では並びが帯の下・見出しの上にある」）/ tasks.md:34（「稼働状況を 767 と 768 で開く」だけで測る値が無い）。同じ節の :31 は「下端が画面の下端から 1 CSS px 以内（スクロールの前と後）」と測り方を持つ
- kind: technical
- 提案: THEN を「767 × 640 では :31 と同じ測り方（スクロールの前と後で下端が画面の下端から 1 px 以内）を満たし、768 × 640 では :26 と同じ上下の関係を満たす」と書き、tasks 1.2 の括弧に同じ測り方を写す
- 処置: fixed specs/browsing-views/spec.md —— WHEN を 767 × 640・768 × 640 にして頁の最後までスクロールさせ、THEN を下端の位置（767 は前後とも画面の下端から 1 px 以内、768 はスクロールの前に帯の下・見出しの上で、後には下端に無い）で書いた。tasks 1.2 に同じ測り方を写した

## R22. GO 資料（`go.json`）が、置き場所の古い文と、名前を変えた Scenario を指したまま
- 成果物: openspec/changes/ch31-shared-nav-plain-words/go.json
- 根拠: go.json `.features[0].points[0]`（「ログアウトの行と帯の下・見出しの上に 4 つの行き先を 1 行で並べる。携帯の幅でも PC の幅でも同じ位置」、refs の Scenario「並びは帯の下・見出しの上の同じ位置にある」は spec から消えた。いまは「PC の幅では、…」）/ `.features[3].points[2]`・`.impact.findings[0]`（IMP-01「実際の画面では格子が最大 48 px 下がる」・derived「並びは見出しの上に 1 行足すので…（Q1 の推奨の置き場所から）」）/ `.impact.scope.residual[2]` / `.model`。deep.md:16 が「GO 資料の IMP-01 の前提が携帯では変わる」と書いたが、差分に go.json が無い。go.json は digest の対象（scripts/agreement.py:50）で、確認バッチと PR の説明に古い置き場所が出る。携帯の幅では代わりに「画面の下 48 px を並びが常に覆う」（design.md Risks）が帰結になる
- kind: technical
- 提案: go.json の上の 4 か所を Q1 の答えに合わせて直し、IMP-01 を「携帯の幅では下 48 px を並びが覆う／PC の幅では 1 行下がる」に書き直す（refs は Q1・D2・D15 のまま）。proto.html（GO view）の並びの位置も同じに揃える
- 処置: fixed go.json —— 並びの点（nav.1）・稼働状況の注意（cov.3）・IMP-01（題・本文・導き・選択肢・確かめ方。重大度は medium のまま）・残るリスク・mixed の can / cannot・D5 の affects・R5 の決まり・全体の説明・図の文を Q1 の答え（携帯は下に固定・PC は上の行）に直し、消えた Scenario 名を新しい名前に置き換えた。proto.html の GO view を携帯は下の並びで描くようにし、新しい Scenario を状態の目録に置いた。`go_brief.py check` に残る FAIL は since_last が無いことだけで、HEAD でも同じ（合意の後の reading の段が書くもの）

## 観点 3: 置き場の誤り

## R23. キーボードと読み上げの順（帯 → 並び → 本文）が design D1 にだけあり、携帯の幅では見た目の順（並びが最後）と食い違う
- 成果物: openspec/changes/ch31-shared-nav-plain-words/design.md
- 根拠: design.md:32（「DOM の上では帯のすぐ後に置いたまま（読み上げとキーボードの順は幅に依らず「帯 → 並び → 本文」）、携帯の幅では…画面の下端に置く」）/ browsing-views/spec.md の並びの Requirement（:3-12）と Scenario に順の言及が無い。幅 768 未満では、Tab の最初の 4 回が画面の下端のリンクへ飛んでから本文の上へ戻る。観測できる振る舞いで、`openspec archive` は design を正典へ写さない
- kind: technical
- 提案: browsing-views の並びの Requirement に順を 1 文で書き（「どの幅でも、Tab の順は帯・並び・本文」）、Scenario を 1 本（360 × 640 で帯の後の Tab が並びの「今日」に止まる）足す。見た目の順に合わせる（並びを本文の後にする）方を採るなら D1 を直す
- 処置: fixed D15 仮 —— Tab と読み上げの順は幅に依らず「帯 → 並び → 本文」とする文を browsing-views の並びの Requirement に足し、Scenario「Tab の順は、どの幅でも帯・並び・本文」と tasks 1.2 の検証を置いた。理由と反転条件（携帯で順が見た目と違って迷うなら、携帯の幅だけ本文の後に回す）は D15 に書いた

## 観点 8: 文

## R24. 「流れの外」は CSS の通常フロー（normal flow）の言い換え
- 成果物: openspec/changes/ch31-shared-nav-plain-words/design.md
- 根拠: design.md:36（「並びが流れの外にあるので測り方を変えない」）/ tasks.md:66（「画面の下に固定されて流れの外にあるので」）。`wording.py` の網には掛からない
- kind: technical
- 提案: 「`position: fixed` で通常のフローから外れ、中身を押し下げないので」と書く。重大度は低
- 処置: fixed design.md —— design D1 と tasks 3.1 の「流れの外」を「`position: fixed` で通常のフローから外れて中身を押し下げない」に直した

## 観点 7: 走っている change との前提関係

観点 7: 該当なし（spec_overlap.py candidates が 0 件）

## 観点 9: 人間向けの説明

観点 9: 該当なし（確かめた範囲: `openspec/changes/ch31-shared-nav-plain-words/explain.md` が無い）

## 観点 1・2・4・5 の残り

- 観点 1: 該当なし（確かめた範囲: Q1 の答えの 4 行と、Q1 の数値 —— 境 768・下端 1 px・リンク 44 px・並び 48 px —— が Scenario にあること。要件へ戻すものは deep.md の「なし」のまま）
- 観点 2: R17・R19・R21 のほかは該当なし（確かめた範囲: 差分で足した・直した Scenario 7 本）
- 観点 4: 該当なし（確かめた範囲: 差分の tasks 1.1・1.2・3.1・8.1。どれもコマンドと rc=0 の終了条件を持ち、1.2 の grep の検証に新しい Scenario 名が 4 本とも入っている。ソフトウェアキーボードの重なりは premises.md の「確かめていない」に置かれ、spec の Scenario には載っていない）
- 観点 5: 該当なし（確かめた範囲: docs/changes/CH31.md:19 は Q1 の答え（携帯は下に固定・PC は上の行）と同じ、:63 の完了の判定 1 は「並びの位置と行の高さ…は 360 px と PC の幅の両方で測る」で、Scenario :23（1,280）・:28（360）・:48（両方）と合う）

---

# R17〜R24 の直しの確かめ（2026-12-10）

対象: 呼び出し元が R17〜R24 を直した後の作業ツリー（`git diff HEAD -- openspec/changes/ch31-shared-nav-plain-words`。specs/browsing-views・specs/collection-coverage・design・tasks・go.json・proto.html）。

## 機械の検査（直しの後）

| コマンド | 結果 |
|---|---|
| `openspec validate ch31-shared-nav-plain-words --strict` | valid |
| `python3 scripts/check_scenarios.py . ch31-shared-nav-plain-words` | `FAIL (担保なし 40 件)`。1 件増えたのは新しい「Tab の順は、どの幅でも帯・並び・本文」。40 件とも `tasks.md` の `Scenario: <名前>` に割り当て済み（照らして 0 件の漏れ）。指摘にしない |
| `python3 scripts/review_triage.py . ch31-shared-nav-plain-words` | `triage: OK` |
| `python3 scripts/spec_overlap.py candidates . ch31-shared-nav-plain-words` | `[]` |
| `python3 scripts/wording.py …` | 今回の差分の外の「合言葉」「断り」だけ |
| `python3 scripts/go_brief.py check openspec/changes/ch31-shared-nav-plain-words` | `[FAIL] … since_last が無い` の 1 件だけ（呼び出し元の言うとおり。HEAD でも同じ） |

## 各処置の確かめ

- R17: 一部だけ解けた。collection-coverage の Requirement（:30・:31）と勘定の Scenario 3 本（:168・:173・:178）は「箱の高さだけを引き、並びのぶんは何も引かない」の 1 通りに読めるようになった。go.json の cov.3・R5 も同じ。一方、同じ勘定を「並びの高さを除いて数える」と言う古い文が、ほかの成果物に 5 か所残っている → R25
- R18: 解けた。「本人の答えの補足」の引用は collection-coverage・design から消え（grep で 0 件）、出所が Q1 の答えと context に直った
- R19: 解けた。(1) collection-coverage から PC の幅の勘定の文が消えた（基準の画面 360 × 640 は同じ spec の :72 にある）。(2) 等分は browsing-views :11 の本文と Scenario :32 の THEN に「幅の差 1 CSS px 以内」で入った。(3) Scenario :41 の WHEN に設定の画面の最後の要素まで Tab で移ることが入り、tasks 1.2 に `elementFromPoint` の測り方が写った
- R20: 解けた。D2 は境界線を含めた上下の余白を合わせて 4 px 以下にし（44 + 4 = 48）、proto の 53 px から詰めることも書いた
- R21: 解けた。Scenario :36-37 は 767 × 640・768 × 640 で、スクロールの前と後の下端で測る。tasks 1.2 に同じ測り方がある
- R22: 一部だけ解けた。並びの点（nav.1）・cov.3・IMP-01・R5・`.model`・proto.html の GO view と状態の目録は直り、消えた Scenario 名への参照も 0 件になった（spec と正典の Scenario 名で照らした）。機能の見出しの文と、影響の分析の 1 か所は古いまま → R26
- R23: 解けた（順の文と Scenario が specs に入り、理由と反転条件は D15（仮）にある）。ただし Requirement の文と Scenario の始点が食い違う → R27
- R24: 解けた（design D1・tasks 3.1 から「流れの外」が消えた）

## R25. 「並びの高さを除いて数える」という古い勘定の文が、browsing-views・proposal・design D1 / D2・tasks 3.1 に残り、直した collection-coverage と食い違う
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md
- 根拠: 直した collection-coverage/spec.md:31「並びのぶんは位置から何も引かず」に対して、残る文は次の 5 か所:
  browsing-views/spec.md:12「（稼働状況のひとスクロールの勘定は、この高さを除いて数える。`collection-coverage`…）」/
  proposal.md:32「ひとスクロールの勘定で並びの高さ（上限 48 px。携帯の幅では下に固定した並びが覆う高さ）を除く」/
  design.md:34 の先頭の文「書庫の箱と同じく並びの高さ（48 px を上限）を除く」（同じ段の後ろの文は「箱の高さだけを引いて」で、段の中で食い違う）/
  design.md:40「ひとスクロールの勘定は、画面の上端から数えて、書庫の箱と同じくこの高さ（上限 48 px）を除く（`collection-coverage` の MODIFIED）」と :43 の反転条件「勘定から除く量を黙って増やさない」/
  tasks.md:66（勘定の試験の頭に足す説明「並びの高さ（上限 48 px。幅 360 では画面の下に固定した並びが覆う高さ）は除く。…除いた後の値をそのまま数えている」）。
  browsing-views:12 は正典に入る文で、archive の後は 2 つの capability が逆のことを言う。tasks 3.1 の説明は試験のコードに書き写される
- kind: technical
- 提案: 5 か所を collection-coverage :31 に揃える（例: browsing-views:12 は「並びは稼働状況のひとスクロールの勘定に入れない —— 幅 360 では下に固定されて中身を押し下げず、覆うぶんも予算から差し引かない」、tasks 3.1 の説明は「並びは中身を押し下げないので勘定に入らない。jsdom では並びを描かない」）。D2 の反転条件は「上限 48 px を黙って上げない」に直す
- 処置: fixed specs/browsing-views/spec.md —— 並びの Requirement の勘定の括弧を「基準の画面（360 px）では並びのぶんは何も引かない」に直し、proposal.md の capability の行・design D1 の段の先頭（箱の高さだけを除く）・D2 の勘定の文と反転条件（上限を黙って上げない）・tasks 3.1 の試験の頭の説明を同じ言い方に揃えた

## R26. go.json の機能の見出しと影響の分析の 1 か所が、まだ合意の前の置き場所と勘定を言っている
- 成果物: openspec/changes/ch31-shared-nav-plain-words/go.json
- 根拠: `.features[id=nav].summary`「どの画面も帯の下・見出しの上に同じ 4 つの行き先が並ぶ」（携帯の幅は下に固定に変わった。同じ機能の nav.1 は直っている）/ `.features[id=cov].summary`「並びの行は勘定から除く」・`.features[id=cov].gist[1]`「ひとスクロールの勘定は、並びの行の高さ（上限 48 px）を除いて数える。」（同じ機能の cov.3 は「差し引かない」に直っている）/ 影響の分析の T4（`"name": "稼働状況のひとスクロールの勘定"`）の `"change": "並びの行の高さ（上限 48 px）を除いて数える"`。go.json は digest の対象で、確認バッチと PR の説明に出る。機能の見出しは GO 資料の一覧で最初に読まれる
- kind: technical
- 提案: nav の summary を「どの画面にも同じ 4 つの行き先。携帯の幅は画面の下に固定、PC の幅は帯の下・見出しの上」、cov の summary と gist、T4 の change を cov.3 と同じ言い方（並びのぶんは引かず、覆うぶんも予算から差し引かない）に直す
- 処置: fixed go.json —— 前後の比較の行き先の after・nav の summary・cov の summary と gist[1]・影響の分析 T4 の change を、携帯は下に固定・勘定は前と同じ位置で数え、覆うぶんは差し引かない言い方に直した

## R27. Tab の順の Requirement は「上の帯のリンク → 並び → 本文」で、Scenario と実際の頁の先頭（ログアウトの行）と食い違う
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/browsing-views/spec.md
- 根拠: browsing-views/spec.md:7（「Tab を押して移る順を、どの幅でも「上の帯のリンク → 並び → 本文」にする」）/ Scenario :52（「ログアウトの行と上の帯のリンクの後に、並びの…」）/ web/src/session.tsx:39・:84（`Gate` が全画面の先頭にログアウトのボタンを置き、`Root` の帯と並びはその後）/ design D15（design.md:50）・D1（:32）も「帯 → 並び → 本文」。Requirement の字面どおりなら、ログアウトのボタンが並びより先に来る今の順は Requirement に合わない
- kind: technical
- 提案: Requirement を「ログアウトの行と上の帯のリンク → 並び → 本文」に直し、Scenario :49 の名前と D1・D15 の言い方も揃える（名前を変えるなら tasks 1.2 の grep の検証と proto.html の `always` も一緒に）
- 処置: fixed specs/browsing-views/spec.md —— Tab の順を「ログアウトの行と上の帯のリンク → 並び → 本文」にして Scenario と今の頁（`session.tsx` の `Gate` がログアウトを先に置く）に揃えた。design D1・D15 の言い方も同じに直した

## R28. collection-coverage の勘定の起点「中身の頁の上端」が、本体の上端（ログアウトの行と帯の下）とも読める
- 成果物: openspec/changes/ch31-shared-nav-plain-words/specs/collection-coverage/spec.md
- 根拠: collection-coverage/spec.md:30（「この 2 つの高さを、中身の頁の上端からの位置で…数える」）/ 同じ節の注記 :49「ログアウトの行と上の帯は今までどおり勘定に入る」・Scenario :168「頁の上端からの位置」・:178「画面の上端から 800 CSS px」/ 正典 openspec/specs/collection-coverage/spec.md:972（「画面の上端から」）。「中身の」が付くと、R1（起点を本体の上端にしてログアウトの行と帯を勘定から外した）と同じ読み方ができる。Scenario は「頁の上端」なので試験は揺れないが、正典に入る Requirement の字面が起点を 2 通りにする
- kind: technical
- 提案: :30 の「中身の頁の上端」を、Scenario と同じ「頁の上端（ログアウトの行と上の帯を含む）」にする。重大度は低
- 処置: fixed specs/collection-coverage/spec.md —— 起点を「頁の上端（ログアウトの行と上の帯を含む画面の一番上）」と書き、Scenario の「頁の上端」と揃えた

## 観点 6: 答え以外の変更と決定（直しの後の差分）

`git diff HEAD` で、Q1 の答え（携帯は下に固定・PC は上の行。補足の残り 3 つは推奨のまま）に無い変更を数え直した:
- 境の幅 768 CSS px と、767 / 768 での測り方（D15（仮）。spec :6・Scenario :34-37・tasks 1.1 / 1.2）
- 下の並びの高さの上限 48 px とリンク 44 px の組み合わせ・余白 4 px 以下（D2（仮）。spec :12・Scenario :54-57・design :40）
- 中身を隠さないための頁の下の余白と `scroll-padding-bottom`（D15（仮）。tasks 1.1）
- Tab と読み上げの順を、どの幅でも並びを本文より先にすること（D15（仮）に理由と反転条件がある。spec :7・Scenario :49-52・tasks 1.2・proto.html の `always`）。これは今回の直しで新しく足された変更
数えなかったもの: 等分（幅の差 1 px 以内）は本人が選んだ proto の `flex:1`（`docs/briefs/CH31-proto.html:71`）。勘定の言い方の直しと PC の幅の文を消したことは、R17〜R19 の検証の直し（基準の画面は 360 × 640 だけ）で、振る舞いを足していない。設定の画面で Tab の最後まで確かめることは、Q1 から来た「中身を隠さない」の検証を広げたもの。go.json・proto.html の直しは spec に合わせただけ。
どの変更も D2・D15（どちらも（仮））の中身として design に書かれている。R25〜R28 は文の食い違いで、振る舞いの決定を足さない。

---

# R25〜R28 の直しの確かめ（2026-12-10）

機械の検査（直しの後）: `openspec validate --strict` は valid / `check_scenarios.py` は `FAIL (担保なし 40 件)` で、40 件とも tasks に割り当て済み（漏れ 0 件）/ `review_triage.py` は `triage: OK` / `spec_overlap.py candidates` は `[]` / `go_brief.py check` の FAIL は since_last が無いことの 1 件だけ。

- R25: 解けた。browsing-views/spec.md:12・proposal.md:32・design.md:34（段の先頭も「箱の高さ（160 px を上限）だけを除く」）・design.md:40 と :43（反転条件は「上限を黙って上げない」）・tasks.md:66 が、collection-coverage :31 と同じ「並びのぶんは何も引かず、覆う下 48 px までは予算から差し引かない」になった。change の中で「並びの…を除いて数える」と言う文は、`base/`（書いた時点の正典の写し）・deep.md と deep-questions.json の推奨の文・proto.html の選択肢「上の行（推奨）」の説明（本人が見た選択肢の記録）にだけ残り、どれも今の振る舞いの文ではない
- R26: 解けた。go.json の nav の summary・cov の summary と gist[1]・影響の分析 T4 の change・前後の比較の after が Q1 の答えと直した勘定に揃った。仮決めの一覧の D15 の行（「境 768 px と、Tab の順（どの幅でもログアウトの行と帯 → 並び → 本文）」、refs は D15）は design D15 と合う
- R27: 解けた。browsing-views/spec.md:7 は「ログアウトの行と上の帯のリンク → 並び → 本文」で、Scenario :52 と `web/src/session.tsx:84`（`Gate` がログアウトを先に置く）に合う。design D1（:32）・D15（:50）も同じ言い方。Scenario の名前（:49「Tab の順は、どの幅でも帯・並び・本文」）は変えていないので、tasks 1.2 の grep と proto.html の `always` とも食い違わない
- R28: 解けた。collection-coverage/spec.md:30 の起点は「頁の上端（ログアウトの行と上の帯を含む画面の一番上）」で、Scenario :168・:173 の「頁の上端」と、注記の「ログアウトの行と上の帯は今までどおり勘定に入る」と合う

新しい食い違い: 該当なし（確かめた範囲: 直した 6 文書の差分を読み、「除いて数え」「除く（」「中身の頁」「勘定から除く」「帯 → 並び」を change 全体で grep した）。

観点 6: 今回の直しは文の言い方を揃えただけで、振る舞いを足していない。答え以外の変更とその決定（D2 D15）は前の確かめのまま。`review/answers.md` は digest だけを取り直した。
