# 深掘り（第 1 回）

> 推奨の答えで先に仕様と GO 資料を書いた（2026-10-20 の流れ）。本人の答え（`deep-answers-1.txt`、2026-12-15）で書き換えた。
> Q2 は推奨と違う答え（本人の選択）。仕様は推奨（grep -q だけ）で書いてあるので、`spec --answers Q2` で直す。

### Q1. 直し方の形

- 問い: 危ない「… | grep -q」を、どの形に書き換えるか
- 答え: (推奨のまま: -q を外して出力を捨てる（grep … >/dev/null）)

### Q2. 兄弟の型（head・grep -m）

- 問い: 「| head」「grep -m」「awk の exit」も同じ change で直すか
- 答え: 同じ change で直す（本人の選択。推奨は「grep -q だけ直し、残りは別の change にする」）
- 効くところ: design D7（仮）の反転条件が当たる。D3 の見る行に `| head`・`| grep -m`（`-q` なし）・`| awk '…{exit}'` を足し、D4 にその書き換えを足す。
  proposal の範囲の外の行・`docs/changes/CH43.md` の完了の判定・tasks・GO 資料の影響（書き換える行の数）を合わせて直す
- 出所: review/deep.md の R1（escalated）

### Q3. 否定の形が本物の違反で赤になったとき

- 問い: 直した否定の形が、本当の違反で赤になったらどうするか
- 答え: (推奨のまま: 止めて本人に聞く（製品の直しは別の change）)
- 出所: review/deep.md の R3（escalated）

### Q4. 再発を止める検査

- 問い: 残りが 0 かを確かめる走査を、CI に常設するか
- 答え: (推奨のまま: 常設しない（この change の確認にだけ使う）)
- 出所: review/deep.md の R1（escalated）

## 仕様への合意（第 1 回）

- QA: 合意する（`agreement.json` に機械が記録。IMP-01〜03 は medium で合意に含めた）
- ただし Q2 が推奨と違うので、仕様は `spec --answers Q2` で書き直す

## 要件へ戻すもの

- 無し（change。要件定義書は凍結されており、この change は旧要件の項目を変えない）
