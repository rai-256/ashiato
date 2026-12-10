# 整合の確認 — FR-70 を ST31 の深掘り第 3 回 Q15 の答えで補足した（2026-12-10）

- 基準: `b85477c3966ec0217dac8b2a65431a35ed17ebe4`..`a70676dea05af7db1c7830ec15e54c211212387e`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base b85477c3966ec0217dac8b2a65431a35ed17ebe4`（改訂した要件 1 件・扉 0 項）:

- FR-70（改訂）: `docs/handoff/ST30.md:40,42,43`・`docs/handoff/ST31.md:9,23,25,26,27`・`docs/handoff/ST32.md:5`・`docs/handoff/ST60.md:15`・`docs/production-prep.md:74`・`docs/stories/INDEX.md:54,55,575`・`docs/stories/stories.json:714,755`・`openspec/changes/st30-daily-weekly-backup/`（`deep-questions.json:25,26`・`design.md:22`・`proposal.md:6,18,33`・`provisional-review.md:3,8,16`・`review/deep.md:9,11,12,19,103,106,107`・`review/spec.md:61,63,65,66`・`specs/data-durability/spec.md:211,234,278,373`）・`openspec/changes/st31-offsite-encrypted-copy/`（`deep-questions-r2.json:27,214`・`deep-questions-r3.json:27,114`・`deep-questions.json:137,346`・`deep.md:32,92,141,157,159,168,188,196,198,212,213,222,232,241`・`defaults.md:58,60`・`design.md:14,49,118,122`・`go.json:1158,1289,3021`・`proposal.md:6,25`・`provisional-review.md:9,31,50,60`・`review/deep.md:10,11,46,48,51,175`・`review/spec.md:17,24`・`specs/data-durability/spec.md:182,288`・`specs/distribution/spec.md:109`）

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 1 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-70（この監査がそれに当たる）
- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂と関係しない。base でも同じ）
- 検査 10（判断の日より新しい訂正）は何も出していない。FR-70 を satisfies に持つ ST30・ST31 は change を持つので検査の外（`scripts/check_chain.py:217-218`、`has_change` は archive も数える）。ST31 の `judged` は 2026-12-10 に上げてある

この枝（`docs/st31-upstream`）と `origin/main` の分かれ目は `cea2252c3`。その後に main へ入ったもののうち、この改訂を受けるのは次の 3 つで、下の C1・C2・C4 はそこから拾った（この枝の作業木には無い。`git show origin/main:<path>` で読んだ）:

- `dd3ac79f7`（2026-12-10 commit）要件定義書の凍結（`docs/requirements.md` 冒頭の `<!-- harness2:requirements-frozen -->`、2026-12-09 本人）と製品ブリーフ `docs/brief.md`
- `d5a3061db` 費用の数字を目安にした本人の決定（2026-12-10）。NFR-9 に置き換えの行、ST31 の done の費用の行を書き換え
- `ff45b899c`（PR #429）ST30 の archive（`f9d7c46a7`）。ST30 のコード（`crates/server/src/backup/`）は main にある

`git merge-tree --write-tree origin/main a70676dea` は `docs/requirements.md`・`docs/stories/INDEX.md`・`docs/stories/ST30.md`・`docs/stories/ST31.md`・`docs/stories/stories.json` で content conflict を出す（base の `b85477c39` でも同じ 5 ファイル）。

## 1. 改訂後の要件と、ほかの文書

## C1. ★ 2026-12-10 は、main では凍結した要件定義書への新しい ★ の追記になる。凍結の規則は新しい約束を正典に書き、要件には置き換えの印だけを置くとしている
- 重大度: 中
- 文書: docs/requirements.md:963
- 要件: FR-70
- 根拠: この枝の requirements.md:963「★ 2026-12-10 補足。ST31 の深掘り Q15（本人の選択）。**時計が先へ狂ったまま送り続けた間は … 受け入れる**」。`origin/main:docs/requirements.md:7`「`<!-- harness2:requirements-frozen -->`」・`:14`「**新しい要求・仕様**は change を通して正典（`openspec/specs/`）に足す・直す。この文書に新しい FR・NFR・★ の追記をしない」・`:15`「change が項目を変えたら、その項目に `→ CH<NN>（日付）で <ID> の … を openspec/specs/<cap> に置き換え。以後は spec を正とする` を 1 行置く」・`:17`「★ の注記（2026-12-09 より前）は、その時点の本人の決定と経緯の記録として残す」。`.harness2/skills/story-upstream/stages/record.md:62-64`「新しい約束・変えた約束は change の spec（ADDED / MODIFIED）にだけ書く。変えた旧要件の項目には … の 1 行だけを置く（… 本文は書き換えない・★ を足さない）」。この枝は凍結より前の main から分かれているので、record の段は凍結を見ずに ★ を書いた。FR-70 の ★ 2026-11-30・★ 2026-12-05 は凍結の日より前の日付なので記録として残せるが、★ 2026-12-10 は凍結の後の日付。main を取り込むと、`docs/requirements.md` の FR-70 の塊は main 側の ★ 2026-12-02 とも衝突する
- 直すところ: requirements（main を取り込むときに、★ 2026-12-10 を FR-70 の置き換えの印（「→ ST31（2026-12-10）で FR-70 の拠点外の時計の守りの範囲を openspec/specs/data-durability に置き換え」の形）に替え、Q15 の受け入れの中身は `spec --answers Q15,Q16` で ST31 の data-durability の Requirement の本文と導出元に書く）
- 機械: 安く捕まえられる（`reqparse` が凍結の印を読めるので、凍結の日より新しい日付の ★ を `check_chain.py` で FAIL にする。いまはこの枝に凍結の印が無いので、取り込むまでどの検査も見ない）
- 行き先: leave: この枝は凍結（main `dd3ac79f7`）より前の main から分かれ、作業木の requirements.md に凍結の印が無い。FR-70 の ST31 の ★ 2026-11-30・2026-12-05 も main に無く、取り込むとき FR-70 の塊はどのみち衝突する。この枝だけで ★ 2026-12-10 を置き換えの印に替えると、同じ項目に 2 つの形が混ざる。main を取り込むとき（merge gate ⇄ fix）に、★ 2026-12-10 を直すところの形の置き換えの印に替え、Q15・Q16 の受け入れを `spec --answers Q15,Q16` で書いた data-durability・distribution の Requirement に残す。`deep.md` の「要件へ戻すもの（第 3 回）」に同じことを書いた

## C2. 再生成した ST31 の完了の判定は費用を「100 円以内」のままにしている。main では同じ日に本人が「100 円前後（目安）」に替え、ブリーフの制約もそうなっている
- 重大度: 中
- 文書: docs/stories/stories.json:771
- 要件: NFR-9（改訂した FR-70 と同じ done の配列）
- 根拠: この枝の stories.json:771（ST31.md:84 も同じ）「月あたりの費用が 100 円以内に収まっている」・:773「"judged": "2026-12-10"」。`origin/main:docs/stories/stories.json:768`「月あたりの費用が 100 円前後（目安）に収まる。越える見込みなら、得られる価値と費用を比べて本人に提案する（NFR-9。2026-12-10 本人）」。`origin/main:docs/brief.md:67`（制約）「運用費は月 100 円前後（目安。本人の目標は 0 円）。越える見込みがあれば、得られる製品価値と費用を比べて本人に提案する（2026-12-10 本人）」。`origin/main:docs/requirements.md:1501`（NFR-9）「→ 目安で、上限ではない（2026-12-10 本人 …）」。この枝の NFR-9 の ★ 2026-11-30（requirements.md:1407）「上限の値は今は変えない」も上限として読む前提のまま。この改訂は ST31 の done を直して `judged` を 2026-12-10 にしたので、同じ日の 2 つの判断が done の配列で content conflict になり、どちらの行を残すかで ST31 が上限の前提で作られうる。費用はブリーフの「本人しか変えられない制約」で、ブリーフが正
- 直すところ: stories（main を取り込むときに、ST31 の done はこの枝の 1〜3 行目と satisfies の FR-70 を残し、費用の行は main の行にする。make_story.py で貼り直す。NFR-9 は main の置き換えの行を残す）
- 機械: 捕まえられた（`git merge-tree` が stories.json・ST31.md・requirements.md の conflict を出す）。どちらの行を残すかはできない
- 行き先: leave: この改訂は費用の行に触れていない（done の 3 行目だけ）。main を取り込むときは、直すところのとおり、費用の行と NFR-9 の置き換えは main 側を残す。`deep.md` の「要件へ戻すもの（第 3 回）」に書いた

## C3. Q16 は「要件を変えない」とされたが、選んだ案は URL を替えた後の元の保管庫に 12 か月より古い写しを本人が手で消すまで残す。FR-70 が受け入れを書いている例外はアンインストールだけ
- 重大度: 中
- 文書: openspec/changes/st31-offsite-encrypted-copy/deep.md:243
- 要件: FR-70
- 根拠: deep.md:243「Q16 は要件を変えない（URL を替えるコマンドが示す案内で、spec distribution と design D24 に写す）」。同じ問いの deep.md:231「kind: irreversible（loss: exported。本人が知らないまま、元の保管庫の 12 か月より古い写しが期限なく残る）」・deep-questions-r3.json の Q16 の why「FR-70 と Q4・Q5（受け入れたのは 12 か月まで）を越える」。選んだ案（deep.md:230「URL を替えるとき、元の保管庫の場所と手で消す案内を示す」）は、知らせるだけで元の保管庫の写しを外さない。requirements.md:959「**拠点外の 12 か月より前の写しは消す。**」・:961「アンインストールしても拠点外の写しは消さない」。同じ形の例外は spec distribution の `offsite-key new --replace`（`specs/distribution/spec.md:11`「前の保管庫は消さない。12 か月の後に機器で手で消す」）・`offsite-dest off`（:69）・`offsite-repo new`（:104）にもあり、どれも FR-70 に記録が無い。ST31 の done（stories.json:770）「それより古いものは消えている」を字どおりに見る検査は、元の保管庫を含めると通らない
- 直すところ: requirements（FR-70 の拠点外の 12 か月に「保管先を替えた・外した・鍵を替えた後の元の保管庫は、本人に場所と手で消す案内を示し、手で消すまで残る」を足す。凍結の後なので C1 と同じく正典の data-durability の Requirement に書き、FR-70 には置き換えの印）か、leave（spec distribution の案内で足りると判断するなら、その理由を deep.md:243 に書く）
- 機械: できない
- 行き先: requirements（FR-70 の ★ 2026-12-10 に Q16 を足し、URL を替える・外す・鍵を替える・控えを外すときに案内を示し、本人が手で消すまで元の保管庫の写しが残ることを受け入れる、と書いた。`deep.md:243` の「Q16 は要件を変えない」も直した。main を取り込むときの扱いは C1 と同じ）

## C4. `docs/handoff/ST30.md` の FR-70 の申し送り（拠点内の側の ★ を足す）は、宛先の ST30 が archive され、手段の ★ も凍結で使えなくなった
- 重大度: 中
- 文書: docs/handoff/ST30.md:40
- 要件: FR-70, FR-51
- 根拠: docs/handoff/ST30.md:40「docs/audit/2026-12-05-st31-fr70-consistency.md C2 — 拠点内で本文ごと消した記録の本文が 30 日を越えて残ることを FR-70 に書く」・:43「どうする: ST30 の merge の後に、FR-70 に拠点内の側の ★（ST30 の本人の答えで、30 日を越えて残ることを受け入れた）を足す」。ST30 は main で merge・archive 済み（`ff45b899c` PR #429、`f9d7c46a7`「st30-daily-weekly-backup を archive し、正典を更新する」）。この申し送りはこの枝にだけあり、`origin/main:docs/handoff/ST30.md` に FR-70 の節は無い（ST30 が読まないまま閉じた）。`origin/main:docs/requirements.md:14`「この文書に新しい FR・NFR・★ の追記をしない」。main の FR-70（:1054-1055）は ★ 2026-12-02 だけで、拠点内で 30 日を越えて残る受け入れは無い。★ 2026-12-10 が拠点外について「狂った分だけ早く外れる」「最長で狂った日数だけ長く残る」を足したので、拠点外と拠点内の記録の差がさらに開いた
- 直すところ: その文書（handoff の節を、受け手の居る形に替える: main の正典 `openspec/specs/data-durability/spec.md`（ST30 の Requirement の導出元 :1302 に Q7・Q11・Q14 がある）で足りるなら leave の理由を書いて節を閉じる。足りないなら change（`hx change`）に送る）
- 機械: 安く捕まえられる（`docs/handoff/ST<NN>.md` の宛先の Story の change が archive 済みなのに、その節が main に無い・未処理のものを `check_chain.py` の warn にする）
- 行き先: leave: 前回の監査（2026-12-05）の C2 の申し送りで、今回の改訂（拠点外の側）とは関係しない。ST30 の change はこの枝に残り、archive と凍結は main にしか無いので、この枝からは確かめられない。main を取り込むときに、main の正典 data-durability の導出元で足りるかを見て、handoff ST30 の節を閉じるか change に送る。`deep.md` の「要件へ戻すもの（第 3 回）」に書いた

## C5. ★ 2026-12-10 の「時計が先へ狂った」は、同じ FR-70 の ★ 2026-12-05 が定義した「時計が狂った回」（PC を 2 日を超えて止めた回を含む）と別の概念なのに近い呼び名で並び、「その回」が指す回も書かれていない
- 重大度: 低
- 文書: docs/requirements.md:963
- 要件: FR-70
- 根拠: requirements.md:962（★ 2026-12-05）「時計が狂った回は ST30 が時計が先へ進んだと見た回（いまは PC を 2 日を超えて止めた回も含む …）」。:963（★ 2026-12-10）「時計が先へ狂ったまま送り続けた間は、**その回に** 12 か月の境目をまたがなかった写しが、狂った分だけ …」。:963 の「時計が先へ狂った」は実際の時計の誤り（PC を止めた回は「狂ったまま」続かない）で、:962 の「時計が狂った回」（ST30 の判定）とは指すものが違う。「その回」は直前に回の語が無く、時計が先へ進んだと見た回 J を指すと読める（deep.md Q15 の問い・design D23）。ST31 の done（stories.json:770）も「時計が狂った回の守り」と「時計が先へ狂ったまま」を 1 つの括弧に並べる
- 直すところ: leave（凍結の後は要件の文を直さない。C1 で Q15 を正典の data-durability に書くとき、「時計が先へ進んだと見た回 J」と「時計が実際に先へ狂ったまま」を書き分ける）
- 機械: できない
- 行き先: requirements（★ 2026-12-10 を「PC の時計が実際に先へ狂ったまま（PC を止めたのではなく）」と書き、外れるのは 2026-12-05 の補足の守りが当たらない写しであることを名指した。正典に写すときの書き分けは C1 のとおり）

## 2. 文書とコード

指摘なし（確かめたものは下。ST30 のコードはこの枝に無いので `origin/main` で見た）。

- ★ 2026-12-05 の「ST30 が時計が先へ進んだと見た回（いまは PC を 2 日を超えて止めた回も含む）」: `origin/main:crates/server/src/backup/plan.rs:25`「`const CLOCK_AHEAD_LIMIT: TimeDelta = TimeDelta::days(2);`」・`:612`「`round_at - previous > CLOCK_AHEAD_LIMIT`」と一致（`>` なので 2 日ちょうどは当たらない）
- Q15（deep.md:212）の「ST30 の `clock_jumps` は先へ進んだ回だけ」: `origin/main:crates/server/src/backup/plan.rs:467-484` の `count_round` は `RetentionSkip::ClockAhead` の回だけ `ClockJump` を足す。`:500-502` は 30 日を数え終えた件を外す（`origin/main:crates/server/src/backup/run.rs:677-678`「時計が先へ進んだ回のうち、30 日を数え終えていないもの」）。★ 2026-12-10 の「（狂っていた間に拠点外へ送れず、その間の拠点内の組も保持で消えた後）見つけられない」と向きが合う
- 拠点外へ送るコードはまだ無い（`git grep -il "restic\|offsite"` は `origin/main` の `crates` で 0 件、この枝では `tools/check-offsite.sh`・`tools/check-updater-deps.sh` だけ）。★ 2026-12-10 と食い違う実装は無い。ST31 の `tasks.md` は 23 件すべて未着手（`[x]` 0 件）
- 正典の Scenario のテストの印: `python3 scripts/check_scenarios.py .`（正典 + st31）の担保の無い 122 件はすべて `openspec/changes/st31-offsite-encrypted-copy/specs/` の Scenario（tasks の前）。正典は担保あり、人間の確認待ち 1 件（「数か月操作しなくても権限が剥がれない」。この改訂と関係しない）

## 未確認

- 拠点内の側（ST30。main で archive 済み）で、時計が先へ狂ったまま取り続けたときに 30 日の組が狂った分だけ早く消えるかは見ていない。`count_kept` の守りは時計が先へ進んだ回の前の鎖を残す形で、狂ったまま続く回の後の数え方は ST30 の design D52 と正典 data-durability を読まないと言えない。拠点外と同じ受け入れが拠点内に要るかは、ここでは判断していない（C4 の handoff と同じ所に効く）
- C1 の置き換えの印の形（`→ CH<NN>` の型を Story の `ST31` で書いてよいか）は、`reqparse.replaced_ids` の読み方を確かめていない
- Q15 の「一緒に直すもの」の、拠点内の組の時刻の並びと `future_snapshot` から戻った回を見つける形が、ST30 の組の時刻の記録（main の `SetInfo` の `taken_at`）だけで組めるかは見ていない（spec の段の仕事）

## 触らなくてよいと判断したもの

走っている change（`st31-offsite-encrypted-copy`。答えは `spec --answers Q15,Q16` で写す予定と `deep.md:215` に書いてある）の中は印だけ。失われるもの: なし（tasks はすべて未着手で、拠点外を送るコードも無い）:

- `specs/data-durability/spec.md:288`（12 か月の外し方の導出元）が FR-70 ★ 2026-12-05 までで、★ 2026-12-10・Q15 を名指ししていない。`:289`「守りで残したスナップショットは、12 か月より最長で（P の日付から J の日付までの日数 − 1 日）長く残る」は、戻ったことを見つけられないとき「最長で狂った日数だけ」長く残る受け入れを含まず、時計が狂ったまま続いて早く外れる側も書いていない
- `design.md:124`（D9 の代償）・`:212-226`（D23）: 早く外れる側の代償が無い。D23 の「知らせを取りこぼしたとき」（`:222`）は `clock_jumps` だけで補い、Q15 の「組の時刻の並びと `future_snapshot` から戻った回も見つける」が無い。D23 の `rests_on` に ST30 D50・D52 が無い（Q15 の「一緒に直すもの」）
- `design.md:228-236`（D24）・`specs/distribution/spec.md:104`（`offsite-repo new` の「元の保管庫が後で見つかったら、送られないまま残る」）: Q16 の答え（URL を替えたら元の保管庫の場所と手で消す案内）と「一緒に直すもの」がまだ無い
- `specs/data-durability/spec.md:182`・`:288`・`tasks.md:68,78,106,108` は D23・D24 を「（仮）」のまま名指す（design の見出しは deep.md:211 のとおり（仮）を外した）
- `go.json`・`agreement.json`（QA の合意）は第 2 回の答えを写した後の仕様に対するもの。Q15・Q16 を写すと仕様が変わる

走っている change（`st30-daily-weekly-backup`）: この枝の作業木にはまだあるが、main では archive 済み（`f9d7c46a7`）。中の FR-70 の名指し（拠点内の 30 日分と「拠点外は ST31」の振り分け）は拠点外の守りの範囲に触れない。印だけ

改訂が変えないもの:

- ST31 の done（stories.json:770）が ★ 2026-12-10 の 2 つ目の受け入れ（戻ったことを見つけられないとき長く残る）を書いていないのは、既にある「守りで残した写しは、守りの間は古くても消えない」に含まれる（守りが減らないまま続くだけ）
- `docs/handoff/ST32.md:5`「DB の本文はふつう 12 か月。最新の写し・時計が狂った回など消さない例外の間はそれより長い」: 早く外れる側は本文が残る期間が短くなるだけで、消し直す道（ST32）の前提を変えない。長く残る側は「それより長い」に含まれる
- `docs/handoff/ST31.md:19`「12 か月（時計の守りで残した写しがあれば、その分も長く。ST31 deep Q14）は前の版の道具が要る」: 見つけられないときの約 24 か月も「その分も長く」に含まれる
- `docs/handoff/ST60.md:15`・`docs/production-prep.md:74`・`docs/stories/INDEX.md:54,55,575`・`docs/handoff/ST31.md:9,23-27` は時計の守りの範囲に触れない
- 製品ブリーフ（`origin/main:docs/brief.md`）の価値観 1「記録を失わない」: Q15 で早く外れるのは拠点外の古い写しで、記録の本体（D-01・D-02）と拠点内の 30 日の組は残る。2026-12-10 の本人の選択がブリーフより新しく、ぶつかりは無いと読んだ
- `docs/briefs/ST31-deep-r3.html` などの生成物は、改訂の前の問いを載せる記録
