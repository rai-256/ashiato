# CH30 仮で進めた決定の確かめ（deep-review・provisional）

確かめた台帳: `provisional.jsonl` の D2・D4・D5（2026-12-06）。条件は `provisional.py` の 1〜4（選んだ側で失うものが無いか・失わない側の費用・follows・rests_on）。

## D2
- 判定: 否
- 根拠: 条件 1 が成り立たない。選んだ側（新しく撮った動画もモバイル通信では送らない）で失うものが出る。台帳の `cost` が自分で「Wi-Fi まで待つ間に携帯から消した動画の原本は戻らない（uncaptured）」と書いており、design.md D2（仮）の「失うもの（`loss: uncaptured`）」、defaults.md C2 の「失う側あり（uncaptured）」とも一致する。失わない側は「新しく撮った動画はどの通信でも送る」。これは今の画像の扱い（`collector-android/app/src/main/kotlin/dev/ashiato/collector/OriginalUploader.kt:229` は `backlog && metered` だけを外す。正典 `openspec/specs/device-collection/spec.md:1742`、要件 FR-4 `docs/requirements.md:161`）と同じで、`next()` の 1 行で済む（design D2 の反転条件）。つまり台帳に載っているのは失う側を選んだ決定で、仮（P）の前提（選んだ側で失わない）に当たらない。`keeps` は通信量を守ることで、原本を守ることではない。
  あわせて: `rests_on` が D1 だけで、土台の D3（仮）が抜けている。「過去ぶんの動画」の行は D3 の流し込み（`backlog = true`）でしか生まれない。D13（仮）の `next()` の待ちも同じ絞り込みに載る。
  参考（処置は fix の席が決める）: 本人はこの失う側をすでに見ている。依頼 `docs/changes/CH30.md` の「AI の仮の決定（深掘りで P として扱ってよい）—— 動画の原本は Wi-Fi のときだけ送る」と、GO 資料 `docs/briefs/CH30-spec.html` の「取り消せない: Wi-Fi まで待つ間…に携帯から消した動画の原本は、取り戻せない」に対する QA「合意する」（`deep-answers-2.txt`・`agreement.json`）がある。ただ、どちらも Q<n> の答えではないので `follows` には当てられない

## D4
- 判定: 否
- 根拠: 条件 1 と 2 が成り立たない。(1) 選んだ側（1 GiB を超える動画は送らずに欠け `too_large` にする）で失うものが出る。台帳の `cost` が「送れない間に携帯から消した長い動画は戻らない（uncaptured）」と書いており、design.md D4（仮）・defaults.md C5 も同じ。コードでも、一覧の大きさが上限を超える行は読まれず、欠けとして報告されて送り待ちから消える（`OriginalUploader.kt` の `hashFirst` で `row.size > bodyLimit` → `settle(TOO_LARGE)` → `ledger.removeAll`）。行を消した後に本人が端末から消すと、原本はどこにも無い。(2) 失わない側（区切って送る・1 本の上限 1 GiB（`ORIGINAL_BODY_LIMIT`）を上げる）は、受け口と携帯の送りの作り直しになる。台帳の `keeps` も「受け口と携帯の送りの仕組みを変えずに済む」と書いており、高くつき、この change の範囲（design の Non-Goals「1 GiB を超える動画を区切って送る仕組み」）を越える。失わない側が高くつく問いは P ではなく A の形にあたる。
  参考: D2 と同じく、依頼の仮の決定（1 GiB を超える動画）と、GO 資料の「取り消せない: …1 GiB を超えて送れない間に携帯から消した動画の原本は、取り戻せない」への QA の合意がある（Q<n> の答えではない）。観測の最大は 163 MB（依頼の確認済みの事実）

## D5
- 判定: 確か
- 根拠: (1) 選んだ側（503 `storage_low` で断り、端末は印を消さず欠けにもしない）では、端末の送り待ちから何も落ちない。`OriginalUploader.kt` の `headStep`（`HTTP_OK` / `HTTP_NOT_FOUND` / 426 以外は `else -> Step.Retry("server_${status}", stop = true)`）と `putResult`（`else -> Step.Retry(...)`）は、どちらも `removed` / `settle` を呼ばない。日数で諦めるのは 409 の `recordMissing`（`GIVE_UP_DAYS = 7`）だけで、503 はそこを通らない。`HEAD` が 503 を返すので `hashFirst` までは進まず、断っている間は `too_large` / `vanished` で行が消えることも無い。サーバ側は design D5（仮）のとおり `.incoming` を作る前に断るので、受け取りかけたものを捨てることも無い。記録・生存信号・欠けの報告の受け口は空きを見ない（design D5（仮）、`docs/changes/CH30.md` の壊してはいけないもの 1）。台帳の `cost` に書かれた「断っている間に本人が端末から消した原本は戻らない」は、D5 で選んだ側から来るものではない。原本を断る下限は、本人が Q1 で選んだ答え A（`deep.md` Q1）から来ている。(2) 費用: 端末の作り直しは要らない（今の `else` 枝のまま）。サーバは受け口に空きの確かめを足すだけで、この change の範囲に収まり、要件の本文も変えない。(3) `follows` は無い。(4) `rests_on` は D1 だけで、本人の答え Q1 が載っていない。D5 の向きは Q1 の補足「未送信のデータは端末に可能な限り残し、空きができたら送り直して再開する（既存の再送の仕組みを使う）」そのもの（`deep-answers-1.txt`）。Q1 は仮ではない本人の答えで、D5 はそれを補う向きなので、確かさは崩れない。台帳を書き直せるときに `Q1` を足すとよい。下限の値 10 GiB も design D5（仮）の中にあり、ほかの仮の決定には寄りかかっていない

## D16
- 判定: 否
- 根拠: 条件 1 と 4 が成り立たない。(1) 選んだ側（件数は 6 時間ごとの `GET /media/storage` の問い合わせでだけ読む）では、`too_large` が決まってから通知が出るまでの最長 6 時間（`specs/data-durability/spec.md:239`・`:310`、design.md:15）に本人が端末から消した 1 GiB 超えの動画の原本が戻らない（`uncaptured`）。この通知は「消す前に気づけるように」するためのもの（`docs/changes/CH30.md:18`、`deep.md` Q4 の答え）なので、通知が遅れる時間はそのまま失う時間になる。Q3 で新しく撮った動画はどの通信でも送ることになったので、`too_large` は撮ってすぐに決まる（`OriginalUploader.kt:293`・`:304`・`:351` → `settle` → `ledger.removeAll`。`:320-327`）。容量を空けるために撮ってから数時間のうちに大きい動画を消すのは、十分ありうる。design D16 の反転条件（design.md:195「通知が届く前に本人が消した回があれば…」）も、この遅れで失う回があることを前提にしている。台帳の `keeps`（「件数はサーバが持ち続けるので記録は失わない」）は件数のことで、失うのは原本の方なので当たらない。
  失わない側（`too_large` の欠けを報告した直後にも同じ判定で 1 回読む、または端末の `settle(TOO_LARGE)` を契機に通知する）は安い。差し込み口は既にある（`OriginalUploader.kt:116`・`:264` の `onOutcome`、`:320` の `settle`）。増える問い合わせは `too_large` が起きたときだけ（観測の最大は 163 MB で、まだ 0 回）なので電池の理由（D9（仮））にも当たらない。Task 8.2 の中に収まり、`docs/requirements.md` の本文も変えない（変わるのはこの change の ADDED の「新しい問い合わせを足さない」の 1 文だけ）。つまり、失わない側が安いのに失う側を選んでいる。
  (3) `follows: Q4` は向きとしては合っている（通知は出す）。Q4 の「効くところ」は「いつ」を仮でよいとしているが、これは AI が書いた文で、本人の答えではない。仮の条件（選んだ側で失わない）の代わりにはならない。(4) `rests_on` が空になっている。実際には D9（仮）の `StoragePoller`・問い合わせの契機と、D11（仮）の `too_large_videos.count` の欄に乗っている（design.md:189）

## D17
- 判定: 否
- 根拠: 条件 2 が成り立たない。台帳の `cost`（「CH33 の archive まで CH30 の archive が待つ」）が実際と違う。CH33 の側はすでに逆の順を選んでいる。`git show origin/docs/ch33-upstream:docs/changes/CH33.md` の 5 行目は `requires: [CH30]`（commit 5d5eb5648、2026-12-06 19:41。CH33 の `review/spec.md` R18 の処置「CH30 の archive の後に MODIFIED の先を『画像と動画の原本は写しを作らず…』に変え、base を取り直す」）。一方、CH30 は `docs/changes/CH30.md:5` で `requires: [CH29, CH33]` を持つので、requires が循環する。どちらも相手の archive を待つことになり、待ちは終わらない（`scripts/check_chain.py:189` はこれを「requires に循環」として落とす）。
  design D17 の反転条件（design.md:200「CH33 の側が CH30 を requires に持ち、MODIFIED を改名後の名前へ向け直すと決めたら、この requires を外す」）は、R18 の処置で成り立っている。向け直す作業は CH30 の archive の後に行う約束で、まだ行っていない。
  失うもの（条件 1）は無い。順の付け方だけなので、4 つのどれも起きない。それでも、選んだ側をこのまま置くと両方の archive が止まる。どちらの順にするか（CH30 の requires から CH33 を外すか、CH33 の側から外すか）は 2 つの change をまたぐ決めごとになる。この change の中で仮に決めて済ませられる範囲を越えている
