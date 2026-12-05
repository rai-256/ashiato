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

