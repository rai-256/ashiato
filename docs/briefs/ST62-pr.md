# ST62 —— 正式版とベータ版のラベルを、操作 1 つで番号へ動かして出す（上流）

change: `openspec/changes/st62-promote-labels/`

第 1 回の深掘りは推奨の答えで先に proposal・specs・design・tasks を書き、本人の答え（2026-12-03）を受けた。推奨と違ったのは Q2 だけで、`spec --answers Q2` で写した。ほかは推奨と同じ側。

## 深掘りで本人が決めたこと（A）

- Q1 携帯の APK に正式な鍵で署名する時期（推奨: ラベルを付けるときに足す。D7（仮））
- Q2 番号ごとの組み立てをいつまで残すか（**本人の答え: ラベルの無い番号は 90 日で消す**。推奨「全部残す」と違う側。D8、細部は D19（仮））
- Q6 最初の本物の公開をいつするか（推奨: 確かめは使い捨ての場所で済ませ、最初の公開は ST63・ST64 の後。D12（仮））
- Q7 承認を経ずに公開できる経路（推奨: 最初の公開の前に設定で塞ぐ。設定を入れても、書き込みの権限で下書きの公開とラベルの行の書き換えは残る。D13（仮））

## 仮決め（B と、推奨で書いた A）

design の（仮）:
- D1（仮）. ラベルを付けた番号の記録は、注釈つきの Git タグ `v<番号>`（premises の C1。review/deep.md R7）
- D2（仮）. 付ける前に、移行と送信契約を、ラベルのある全番号と main の HEAD に照らす（premises の C6。review/deep.md R1）
- D3（仮）. ラベルを付けた配布物に、FR-136 の「ラベルを付けた記し」を足さない（review/deep.md R13）
- D4（仮）. ラベルの操作は手動実行 `label.yml`。読むだけの判定 → 承認 → 書く（premises の C5。review/deep.md R15・review/spec.md R5）
- D5（仮）. 脆弱性の検査は、配る物に入る依存だけ。版は番号の commit、例外は main（deep.md Q8）
- D6（仮）. 配布元での表し方: 番号ごとの公開リリース `v<番号>`・説明文の行 `ashiato-labels:`・配布物の名前 `<番号>-build`（premises の C2・P16〜P18。review/deep.md R4・R8、review/spec.md R4・R6・R7・R8）
- D7（仮）. 携帯の APK は、その番号に初めてラベルを付けるときに 1 回だけ正式な鍵で署名する（deep.md Q1。premises の C3・P3）
- D9（仮）. 急ぎの直しは main で直して次の番号へ正式版のラベルを動かす（deep.md Q3）
- D10（仮）. ラベルは前の番号へも動かせる（deep.md Q4）
- D11（仮）. 正式版がベータ版より新しい番号へ動いたら、ベータ版も同じ番号へ動く（deep.md Q5）
- D12（仮）. 最初の本物の公開は ST63・ST64 の後。リポジトリ変数 `ASHIATO_LABELS_OPEN` は誤って開かないための仕掛け（deep.md Q6。premises の P1・P8・P15）
- D13（仮）. 書く前に、配布元の守りの設定を機械が確かめる。読めない設定は本人が確かめる（deep.md Q7。premises の C4・P10・P11・P14・P16）
- D14（仮）. 取り下げは、ラベルの無い公開リリースを下書きへ戻す（deep.md Q9）
- D19（仮）. 90 日で消す手順の細部（下書きに書いた日時の行から数える・消した印の行・番号の job で走らせる・変数 `ASHIATO_LABELS_OPEN` を開けるまで消さない・91 日の余白。deep.md Q2 の答えに伴う）

B の問い（Q3・Q4・Q5・Q8・Q9）は推奨で書いた。

## capability の前倒し

`dependency-vulnerability-scan` は `docs/stories/INDEX.md` で ST62 に割り当てられていない。FR-135 の補足が脆弱性の関門をラベルの操作へ移すことを求め、今の「正式版とベータ版の印は…組まない」は `release.yml` を外すと成り立たないので、REMOVED と ADDED を置いた（proposal と INDEX.md の訂正の節に理由）。後続の振る舞いの前倒しではない。

## Task

10 Task・検証つきの項目 15 個と、人間の確認待ち 6 個（11.1〜11.6。使い捨てのリポジトリでの通し・workflow の token での通し・取り下げ・承認の画面・本物の配布元がまだ開いていないこと・下書きの配布物を消す GitHub の振る舞い）。
Scenario は 135 本（`distribution` 122・`record-envelope` 5・`dependency-vulnerability-scan` 8）。新しい名前の 84 本は tasks が全部名指しする。

## レビュー

- `review/deep.md`（問いのレビュー）: 17 件 —— fixed 11（うち仮 5）・escalated 6（Q1・Q2・Q6・Q7）
- `review/spec.md`（仕様のレビュー）: 21 件 —— fixed 16（うち仮 4: D4・D6）・escalated 5（すべて Q7: 設定を入れても残る経路・例外の範囲・変数を書ける人・公開した配布物の固定（開発版の作り直しと両立しないので求めない）・ST64 への申し送りの範囲）
- 主な直し: 配布物の名前を、番号の下書きも公開リリースも `<番号>-build` の 1 組にした（公開した後に配布物を足さない・今の更新の確認が拾わない・PC の入れ替えに入らない）。判定の job に下書きを読む権限を与えた。管理者でしか読めない設定は本人が走らせる `check-guards.sh owner` に分けた
- 申し送り: `docs/handoff/ST63.md`（ラベルの行の読み方・答えの上限 64 KiB・入れ替えの名前の比べ・ST62 の更新の確認の Scenario の置き換え）・`docs/handoff/ST64.md`（0.1.x の機器を手で入れ替える・FR-136 の記し）

## 要件へ戻すもの（record の段で）

FR-135 の未決（Q1）・FR-105 の未決（Q3）・完了の判定 1 つ目（Q6）・FR-136（D3）。proposal の「要件へ戻すもの」。
