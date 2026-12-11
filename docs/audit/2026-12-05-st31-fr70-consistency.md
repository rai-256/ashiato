# 整合の確認 — FR-70 を ST31 の深掘り第 2 回 Q14 の答えで補足した（2026-12-05）

- 基準: `85ffac694edabce7b372117aed83c024aff6f67b`..`ff646a3cee02a864b876bf53c7c995e372d7d93d`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base 85ffac694edabce7b372117aed83c024aff6f67b`（改訂した要件 1 件・扉 0 項）:

- FR-70（改訂）: `docs/handoff/ST31.md:9,23,25,26,27`・`docs/handoff/ST32.md:5`・`docs/handoff/ST60.md:15`・`docs/production-prep.md:74`・`docs/stories/INDEX.md:54,55,575`・`docs/stories/stories.json:714,755`・`openspec/changes/st30-daily-weekly-backup/`（`deep-questions.json:25,26`・`design.md:22`・`proposal.md:6,18,33`・`provisional-review.md:3,8,16`・`review/deep.md:9,11,12,19,103,106,107`・`review/spec.md:61,63,65,66`・`specs/data-durability/spec.md:211,234,278,373`）・`openspec/changes/st31-offsite-encrypted-copy/`（`deep-questions-r2.json:27,214`・`deep-questions.json:137,346`・`deep.md:32,92,141,157,159,167,187,195`・`defaults.md:58,60`・`design.md:14`・`go.json:1107,1143,2774`・`proposal.md:6,24`・`provisional-review.md:9,31`・`review/deep.md:10,11,46,48,51,175`・`review/spec.md:17,24`・`specs/data-durability/spec.md:268`）

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-70（この監査がそれに当たる）
- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂と関係しない。base でも同じ）
- 検査 10（判断の日より新しい訂正）は何も出していない。FR-70 を satisfies に持つ ST30（`judged` 2026-11-28）・ST31（`judged` 2026-11-30）はどちらも ★ 2026-12-05 より古いが、change を持つので検査の外（`scripts/check_chain.py:217-218` の `has_change`）。下の C1 はそこから拾った

走っている change（`openspec/changes/` の archive 以外）のうち、この改訂を受けるのは `st31-offsite-encrypted-copy`（この改訂の元。答えは `spec --answers Q12,Q13,Q14` で写す予定）と `st30-daily-weekly-backup`（枝 `origin/feat/st30-daily-weekly-backup` の `574a46150`。拠点内の時計の守り D18・D23（仮）・D52）。その中の食い違いは末尾に印だけを置き、差し戻しを書かない。

## 1. 改訂後の要件と、ほかの文書

## C1. ST31 の完了の判定「それより古いものは消えている」の例外は最新の写しだけで、FR-70 ★ 2026-12-05 が受け入れた「守りで残した写しが 12 か月より長く残る」を受けていない
- 重大度: 中
- 文書: docs/stories/stories.json:770
- 要件: FR-70
- 根拠: requirements.md:962「**時計が狂った回（PC を 2 日を超えて止めた回を含む）の守りは、その回の前後で 12 か月の境目をまたぐ写しだけに当て、次の回で重ねて延ばさない。** 守りで残した写しが 12 か月より長く残ること（本文ごと消した記録の本文を含む）は受け入れる」。stories.json:770（ST31.md:82 も同じ）「拠点外に 12 か月分が残っており、それより古いものは消えている（最新の写しは、古くても消えない）」。例外が最新の写しだけなので、字どおりの Scenario・検査は、PC を 3 日止めた直後の回に境目をまたぐ写しが消えていることを求める側（失う側 —— Q14 の案「守りを当てずに暦の 12 か月で外す」の `discarded`）になる。拠点内の側の ST30 は同じ形の例外を完了の判定に持つ（枝 `origin/feat/st30-daily-weekly-backup` の `docs/stories/stories.json:728`「最新の 1 組と、時計が先へ進んだ回・PC を 2 日を超えて止めた後の 30 日のあいだの組を除く」）。ST31 の done は ★ 2026-11-30（C6）の「時計が狂った回は消さない」のときから時計の例外を持っていない。検査 10 は change のある Story を見ないので、ST31 の `judged`（2026-11-30）より新しい ★ 2026-12-05 を捕まえない
- 直すところ: stories（ST31 の done の括弧に「時計が狂った回の守りで残した写しも、守りの間は消えない」を足し、`judged` を 2026-12-05 にして make_story.py で貼り直す。spec --answers Q14 の段と同じ枝で）
- 機械: 安く捕まえられる（検査 10 を change のある Story にも warn で当てる。いまは `has_change` で丸ごと外している）
- 行き先: stories（ST31 の done の括弧に「時計が狂った回の守りで残した写しは、守りの間は古くても消えない」を足し、`judged` を 2026-12-05 にして make_story.py で貼り直した。spec の Scenario は spec --answers Q14 で写す）

## C2. FR-70 の同じ一文を、ST31 は「12 か月を越えて残すのは受け入れが要る」と読んで ★ に残し、ST30 は「30 日を越えて残すのは要件の内側」と読んで何も残していない。拠点内で本文ごと消した記録の本文が 30 日を越えて残ることは要件に無い
- 重大度: 低
- 文書: docs/requirements.md:958
- 要件: FR-70, FR-51
- 根拠: requirements.md:958「THE SYSTEM SHALL バックアップを、拠点内に 30 日分、拠点外に 12 か月分保持する」。:962（★ 2026-12-05）は拠点外についてだけ「12 か月より長く残ること（本文ごと消した記録の本文を含む）は受け入れる」。枝 `origin/feat/st30-daily-weekly-backup` の `openspec/changes/st30-daily-weekly-backup/deep.md:102`「要件へ戻すものは無い（FR-70 は 30 日分を保持すると言い、Q11 で残す期間が延びるのはその内側）」・`:182`「Q14 は要件に触れない（FR-70 の 30 日分の保持の内側）」。同じ枝の `design.md:382`（D52）「毎週 3 日止める使い方では … 30 日が約 42 日」「3 日に 1 回だけ起こす … 1 組も消えない」。ST31 の `deep.md` Q14 の推奨は「ST30 D52 と同じ考え」と書くので、同じ規則に要件の側の記録が片方だけある。拠点内の組に本文ごと消した記録の本文が 30 日（およそ 37 日）を越えて残る使い方があることは、FR-51 の側にも FR-70 の側にも無い
- 直すところ: requirements（FR-70 に拠点内の側の ★ を置く: ST30 の深掘り Q7・Q11・Q14 の本人の答えで、時計が先へ進んだ回・PC を 2 日を超えて止めた後は 30 日を越えて残ることを受け入れた、と書く。ST30 の枝の requirements.md の同じ箇所と衝突するので、ST30 の merge の後に）
- 機械: できない
- 行き先: handoff ST30（ST30 の枝の requirements.md の同じ箇所と衝突するので、ST30 の merge の後に拠点内の側の ★ を FR-70 に置く。`docs/handoff/ST30.md` に書いた）

## C3. FR-70 ★ 2026-12-05 は「PC を 2 日を超えて止めた回」を要件に書いたが、2 日は ST30 の仮の決定（D23（仮））で、反転条件が判定ごと外す形を持つ
- 重大度: 低
- 文書: docs/requirements.md:962
- 要件: FR-70
- 根拠: requirements.md:962「時計が狂った回（**PC を 2 日を超えて止めた回を含む**）」。枝 `origin/feat/st30-daily-weekly-backup` の `design.md:148`「### D23（仮）. 「時計がずっと先」は前回に取りにいった回から 2 日を超えて先」、その反転条件（main の `design.md:148` と同じ文）「長く止める使い方で消さない回が続き置き場が溢れると分かったら、「2 日を超えて先」の判定を外し、通し番号と時刻の順の食い違いだけで見る形に替える」。コードは枝の `crates/server/src/backup/plan.rs:25`「`const CLOCK_AHEAD_LIMIT: TimeDelta = TimeDelta::days(2);`」・`:614`「`round_at - previous > CLOCK_AHEAD_LIMIT`」で、いまは字どおり。D23 が反転すると、PC を止めた回は時計が狂った回に当たらなくなり、★ の括弧だけが残る。ST31 は ST30 の判断を受け取る形（ST31 `design.md:183` D20「その回の時計の判断」）なので、値は ST30 にあれば足りる
- 直すところ: requirements（括弧を「ST30 が時計が先へ進んだと見た回。いまは PC を 2 日を超えて止めた回も含む」の形にし、値の正本を ST30 の design に置く）か leave
- 機械: できない
- 行き先: requirements（★ 2026-12-05 の括弧を「ST30 が時計が先へ進んだと見た回（いまは PC を 2 日を超えて止めた回も含む。値の正本は ST30 の design）」に直した）

## C4. ★ 2026-11-30 の「時計が狂った回は消さない」と ★ 2026-12-05 の「守りは境目をまたぐ写しだけに当てる」が並び、後者が前者を狭めるのかが書かれていない
- 重大度: 低
- 文書: docs/requirements.md:961
- 要件: FR-70
- 根拠: requirements.md:961「**拠点外に残る最新の写しと、時計が狂った回は消さない。**」、:962「時計が狂った回 … の守りは、その回の前後で 12 か月の境目をまたぐ写しだけに当て、次の回で重ねて延ばさない」。:961 を字どおり読むと時計が狂った回には何も消さない。:962 は守る写しを境目をまたぐものに限るので、前の時計が狂った回のためだけに残っている写し（12 か月を過ぎた写し）を、新しく時計が狂った回そのものの中で外してよいかが、2 つの ★ で違って読める。拠点内の ST30 は「その回は保持を走らせない」（D18）と「その後の残し方」（D52）を分けて決めている。:962 は「補足」で、:961 を名指ししていない
- 直すところ: requirements（:962 に「:961 の『時計が狂った回は消さない』は、その回に外さないことを言い、その後に残す写しの範囲はこの補足で決める」の形で、どちらの読みかを書く）か、spec の段に渡して leave
- 機械: できない
- 行き先: requirements（★ 2026-12-05 に「★ 2026-11-30 の『時計が狂った回は消さない』は、その回には外さないことを言い、その後に残す写しの範囲はこの補足で決める」を書いた）

## 2. 文書とコード

指摘なし（確かめたものは下）。

- C3 の「2 日を超えて」は、枝 `origin/feat/st30-daily-weekly-backup` の `crates/server/src/backup/plan.rs:25`・`:614` と一致する（`>` なので 2 日ちょうどは当たらない。`:1173` の試験が 2 日ちょうどを `clock_ahead` にしない）
- 拠点外へ送るコードはまだ無い（`crates` に `restic`・`offsite`・`clock_ahead` は無い。`tools/check-offsite.sh` だけ）。FR-70 の 12 か月の守りを実装した所は無く、食い違う実装も無い
- 正典の Scenario のテストの印: `python3 scripts/check_scenarios.py .`（正典 + st31）の担保の無い 113 件はすべて `openspec/changes/st31-offsite-encrypted-copy/specs/` の Scenario（tasks の前）。正典は担保あり、人間の確認待ち 1 件（「数か月操作しなくても権限が剥がれない」。この改訂と関係しない）

## 未確認

- 拠点外の守りをいつ外すか（境目をまたぐ写しを、時計が狂った回から何回・何か月残すか）は ★ にも design にも無い。`deep.md` Q14 の推奨が「どれだけ長く残るかの数え方は答えを写す段で design に決める」と送っている。12 か月より何日長く残りうるか（本文ごと消した記録の本文の残る長さ）は、その段まで数えられない
- ST30 の D52 の「1 つ前に取りにいった回の日に 30 日の保持を当てたときに残る鎖」が、FR-70 ★ 2026-12-05 の「境目をまたぐ写し」と同じ集合になるかは、拠点外の数え方（送れた組の時刻・月の末日の境目。ST31 D9）が決まっていないので照らしていない
- 枝 `origin/feat/st30-daily-weekly-backup` は監査の時点（`574a46150`）の中身で見た。merge までに D23・D52・done が変わりうる

## 触らなくてよいと判断したもの

走っている change（`st31-offsite-encrypted-copy`）の中（印だけ。答えは `spec --answers Q12,Q13,Q14` で写す予定と `deep.md:187-195` に書いてある）:

- `design.md:107-115`（D9 の「送れた組が 52 になるまで … 外さない」）・`specs/data-durability/spec.md:263`（同じ規則の SHALL）・`:313-317` の Scenario「拠点内が時計で消さなかった回は、拠点外も消さない」・`:268` の導出元（★ 2026-11-30 だけを名指し）は、FR-70 ★ 2026-12-05 と逆向きのまま。D9 の反転条件（:115「52 回を短くするかを本人に問う」）も Q14 の答えの前の形。tasks.md に Q14 に当たる行は無く、拠点外を送るコードもまだ無い。失われるもの: なし（写す前に実装すると `exported` になるが、実装は spec の後）
- `provisional-review.md:38`（D10 の条件 3「Q5 で本人が受け入れた残り方を **12 か月に収める**側」）は、★ 2026-12-05 で 12 か月を越える残り方も受け入れたので前提が広がった。D10 の判定（確か）は、外した写しの中身を残さないことについてで、向きは変わらない
- `design.md:189`（D21「拠点外の写しは 12 か月残るので、大きな版を上げた後も 12 か月は前の版の道具が要る」）と `docs/handoff/ST31.md:19`（同じ文）は、守りで残した写しがあると 12 か月より長く前の版の道具が要る。上げ方は FR-114 の未決に結んであり、ST31 の spec の段で D21 を直すときに合わせられる
- `proposal.md:24`「時計が狂ったと見える回は消さない」・`defaults.md:58-60`（C10・C11）は ★ 2026-12-05 と食い違わない

走っている change（`st30-daily-weekly-backup`）が受けるもの（印だけ）:

- この枝と `origin/feat/st30-daily-weekly-backup` は `docs/requirements.md` の FR-70 の直後（この枝の ★ 2026-11-30・★ 2026-12-05 と、ST30 の枝の ★ 2026-12-02）・`docs/stories/INDEX.md`・`docs/stories/ST30.md` で content conflict になる（`git merge-tree --write-tree`）。衝突は base（`85ffac694`）でも同じ 3 ファイルで起きていて、この改訂は同じ塊に 1 行足しただけ。どちらの ★ も残す形で解く。失われるもの: なし
- ST30 の done（枝の `stories.json:728`）は拠点内の時計の例外を持っていて、FR-70 ★ 2026-12-05（拠点外だけを言う）と食い違わない

改訂が変えないもの:

- `docs/handoff/ST32.md:5`「DB の本文はふつう 12 か月。最新の写し・時計が狂った回など消さない例外の間はそれより長い」は、★ 2026-12-05 の受け入れと同じ向き（2026-11-30 の監査の C7 で直してある）
- `docs/handoff/ST60.md:15`（Linux で FR-68〜FR-70 を満たす形）・`docs/production-prep.md:74`（扉 34 の署名鍵の控えの置き場）・`docs/stories/INDEX.md:54,55,575`・`docs/handoff/ST31.md:9,23-27`（費用の試算・satisfies への FR-70 の追加の記録）は 12 か月の守りの範囲に触れない
- ST30 の `openspec/changes/st30-daily-weekly-backup/`（main にある版）の FR-70 の名指しは拠点内の 30 日分と「拠点外は ST31」の振り分けで、拠点外の守りの範囲に触れない
- 2026-11-30 の監査の C14（本文ごと消すときの確認に拠点外の写しに残ることを並べない）は、Q5 の本人の答えで leave にした。★ 2026-12-05 の「本文ごと消した記録の本文を含む」もその受け入れの延長で、確認の文を変える理由を足さない
- 語の揺れ: 要件の「時計が狂った回」は ST31 の `clock_behind`・`clock_ahead` の両方、ST30 の「時計が先へ進んだ回」は `clock_ahead` だけを指す。改訂で名前を変えた概念は無く、古い呼び名の残りも無い
- `docs/briefs/ST31-deep-r2.html` などの生成物は、改訂の前の問いを載せる記録（`story_brief.py` で作り直せる）
