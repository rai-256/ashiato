spec-digest: c237d2810704d32982b99ea2e70716aad595680391b582743d57cdadca60844f
- Q1: 写った
- Q2: 写った
答え以外の変更: なし

## 確かめたこと（spec --answers Q1,Q2。2026-12-06）

### Q2（deep-answers-3.txt。深掘り第 2 回。問いは deep-questions-r2.json、記録は deep.md「深掘り（第 2 回）」）

答え: 「この change で携帯にも入れる」。補足: 出所は依頼の (d) と docs/brief.md の価値観 1「記録を失わない」。携帯で PC の直しが遅れると分かったら携帯を分けて PC を先に出す（PC は本番で今も止まっている）。

- 決定（携帯にも PC と同じ規則をこの change で入れる）→ design D9 の見出しが「D9. 携帯にも同じ規則を入れる（Q2。本人の答え。C8）」（design.md:132）。本文の先頭に本人の答えの逐語・出所（依頼の (d)・価値観 1）・仮から決定に移った経緯（provisional-review.md の条件 4 で否 → 本人に問い直した、台帳には戻さない）・土台（依頼の (d)・Q1・D10・D6・D2・D5）。deep.md の「読み」と同じ
- 規則の中身 → specs/device-collection の ADDED Requirement「1 回に送る本文をサーバの本文の上限より小さく切る」（spec:3-）・「本文が大きすぎると断られたら、束を小さくして後ろを流す」（spec:42-）と Scenario 13 本（spec:16-94）。バイトで切る（1,048,576）・413 で次の契機に件数とバイトを半分・下限 65,536・1 件で送れない記録に送らない印を付けて後ろを流す、がそれぞれ Scenario にある。導出元の行は 3 か所とも「D9」で（仮）が無い（spec:12・:53・:156。b2ae3c337 で外した）。この段で specs は変わっていない（`git diff HEAD` に specs は無い）
- 補足の反転条件 → design D9 の「反転条件（Q2 の補足で本人が残した）」（「PC は本番で今も止まっているので PC を先に出す」は補足の逐語どおり）。tasks Global Constraints の「PC の Task（1〜6）を先に終える」が反転条件の手順（手を止めて ledger に書き A で返す）を持ち、「Q2 で本人が残した」と出所を付けた。proposal.md:61 も反転条件を持つ（変更なし）
- tasks の「本人の決定」に Q2 が入り、「仮:」の列から D9 が外れ、D2・D3・D4・D5・D6・D7・D13 だけが残る。前の段の「D9 は別の席が否としたので人間へ返した」の文は消えた
- 仮の印 → `grep -rn D9` で design / tasks / proposal / specs / docs/changes/CH34.md / docs/handoff/CH33.md / docs/briefs/CH34-pr.md / premises.md / defaults.md を見て、「D9（仮）」はどこにも残っていない。design の「（仮）」は D2〜D7・D13 だけ。provisional.jsonl は D9 の resolved の行で閉じたまま、戻した行は無い
- docs/changes/CH34.md の範囲（依頼の (d)「同じなら同じ規則にする」・完了の判定 6 の携帯）と食い違わない
- docs/briefs/CH34-pr.md の Q2 の行・仮の列から D9 を外したこと・「Q1・Q2 は写った」は、答えを人間に見せる側の写しで、上と同じことを言っている

### Q1（deep-answers-1.txt。前の段で写し済み）

前の確かめ（a98ab02c5 の review/answers.md、digest 57833d3e…）から仕様が変わったのは、b2ae3c337（D9 の（仮）の印を design の見出し・spec の導出元 3 行・tasks の仮の列から外した）と今回の差分（D9 の見出しと本文の先頭・反転条件の文、tasks の Global Constraints 2 か所）だけ（`git diff --stat a98ab02c5 -- openspec/changes/ch34-collector-send-byte-limit docs/changes/CH34.md docs/handoff/CH33.md docs/requirements.md`）。Q1 を写した場所（spec:99- の Requirement と Scenario、design D10・D12・D13、tasks の本人の決定・捨てない・Task 8、proposal、CH34.md、要件の ★ 2026-12-06）には触れていない。tasks の「本人の決定」の Q1 の文はそのまま残る。Q1 は写ったまま崩れていない。

前の確かめで名指した D13（仮）は、引き続き（仮）で provisional.jsonl に載ったまま変わっていない（今回の差分も触れていない）。前の段で合意は引き継がれ accepted になっている（349473519）ので、今回の「答え以外の変更」には数えない。

## 答えに伴う変更と、答え以外の変更の分け方

- design D9 の見出しから（仮）を外し「Q2。本人の答え」を足したこと、本文の先頭 3 行（答え・出所・経緯・土台）: Q2 の答えそのもの
- 反転条件の文の書き換え（「Q2 の補足で本人が残した」・「PC は本番で今も止まっている」）: 補足の逐語を写した。条件の中身（携帯を別の change に分け PC を先に出す）は変えていない
- tasks Global Constraints の 2 か所（反転条件に出所・本人の決定に Q2・仮の列の文）: Q2 の答えの写し
- b2ae3c337 の spec の導出元 3 行と design の見出しの（仮）外し: D9 を台帳から外して Q2 で本人に問うことに伴う印の直し。Requirement の本文・Scenario は変えていない
- docs/briefs/CH34-pr.md: 上の写しを人間向けの資料に反映しただけ
- D9 の規則の本文（Sender.kt に D2・D5・D6 と同じ規則・知らせ・印の外し方）は変わっていない。Q2 の答えと関係の無い変更は無い
