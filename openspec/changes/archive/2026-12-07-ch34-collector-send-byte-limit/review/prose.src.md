# CH34 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
12-01 から止まっている PC の記録の送信が、直した版を入れるだけで流れ出し、溜まった 7,013 行がサーバに届くようになる。PC と携帯は、記録の大きさに依らず送り続け、1 件だけ送れない記録があっても後ろの記録は止まらない。

<!-- prose impact.overview -->
PC と携帯の収集アプリが、記録の束を 200 件までに加えて本文 1 MiB 以下で切り、413 を受けても後ろの記録を流すようになる。本番の PC では、本番のサーバと同じ系統の正式版を入れたとき（入っている系統は読み直していない）、溜まった 7,013 行が捨てずに数時間かけて流れる見込み。できなくなることとして、1 件で断られた記録は起動し直すまで送らなくなり、携帯ではその記録が 90 日で捨てられうる（この分析で見つけた範囲）。

<!-- prose impact.problem -->
12-01 の昼から、本番の PC の収集アプリが 5 分ごとに同じ 2.5 MB の束を送っては 413 で断られ、ブラウザ履歴と窓の記録がサーバにほとんど届いていない（通ったのは 200 件の束が 2 回だけ）。本人は稼働状況の画面で PC の記録の途切れを見るが、同じ版のままでは何度送っても通らない。

<!-- prose uses[U1].title -->
止まっていた PC の記録を取り戻す

<!-- prose uses[U1].trigger -->
稼働状況の画面で、12-01 の昼から PC のブラウザ履歴と窓の記録が途切れている。PC の collector.log には 5 分ごとに 413 が並んでいる。

<!-- prose uses[U1].outcome -->
止まっていた間の PC の記録を 1 件も失わずに取り戻せたと分かる

<!-- prose uses[U1].without -->
同じ束を 5 分ごとに送り直し続け、新しい記録も後ろに溜まり続ける

<!-- prose uses[U1].steps[0].do -->
この change の入った正式版の PC の収集アプリを本番の PC に入れる

<!-- prose uses[U1].steps[0].see -->
収集アプリが同じ置き場の outbox.jsonl を読んで送り始める

<!-- prose uses[U1].steps[1].do -->
数十分後に collector.log と outbox.jsonl を見る

<!-- prose uses[U1].steps[1].see -->
413 が出なくなり、outbox.jsonl の行数が送信の契機ごとに減っている

<!-- prose uses[U1].steps[2].do -->
約 3 時間後に稼働状況の画面を開く

<!-- prose uses[U1].steps[2].see -->
12-01 以降の PC の記録が日付どおりに入っている

<!-- prose walkthroughs[W1].title -->
340 KB の記録が 7 件並んだ未送信を送る

<!-- prose walkthroughs[W1].scene -->
本番の PC の未送信の先頭に、前の版が積んだ「消えた」記録（1 件 340 KB 前後）が 7 件並び、その後ろに小さな窓の記録が続いている。

<!-- prose walkthroughs[W1].why -->
束を作る前に本文のバイトを測り、サーバの上限の半分で止めるので、断られる大きさの束を作らない。

<!-- prose walkthroughs[W1].figure.caption -->
送信の契機ごとの束（大きさは説明用の値）

<!-- prose walkthroughs[W1].cases[0].result -->
束が 2 MiB を超え、413 で同じ束を永久に送り直す。後ろの記録も届かない

<!-- prose walkthroughs[W1].cases[1].result -->
3 回目までに大きな記録が届き、以後は 200 件ずつ流れる

<!-- prose walkthroughs[W1].exceptions[0].text -->
説明用の値。実際の本番の束の並びは確かめていない

<!-- prose walkthroughs[W2].title -->
1 件だけで断られる記録が先頭にある

<!-- prose walkthroughs[W2].scene -->
送り先の途中に、2 MiB より小さな上限を持つ中継があり、先頭の 1.5 MB の記録が 1 件だけでも 413 になる。

<!-- prose walkthroughs[W2].why -->
1 件ではそれ以上割れないので、その記録だけを外して後ろを流す。印はメモリだけなので、起動し直すと送り直す。

<!-- prose walkthroughs[W2].figure.caption -->
契機ごとに起きること（PC と携帯で同じ）

<!-- prose walkthroughs[W2].cases[0].result -->
その記録は未送信に残り続け、件数が通知とログに出る

<!-- prose walkthroughs[W2].cases[1].result -->
その記録は保持の上限で捨てられ、破棄の報告に載る（IMP-02）

<!-- prose walkthroughs[W2].exceptions[0].text -->
説明用の値。今の本番に、2 MiB より小さい上限の中継があるかは確かめていない

<!-- prose model.caption -->
この change が変える送信の流れ

<!-- prose sections.makes.tldr -->
PC と携帯の収集アプリが、束を本文 1 MiB 以下でも切り、413 でも後ろを流すようにする。

<!-- prose sections.change.tldr -->
束が 1 MiB でも切れ、413 の後は半分の束を送り、送らない記録の件数が通知に出る。

<!-- prose sections.lost.tldr -->
1 件で 413 になった記録は、起動し直すまで送らない。携帯ではそのまま 90 日で捨てられうる。

<!-- prose sections.uses.tldr -->
正式版を入れると、止まっていた PC の記録が約 3 時間で全部サーバに届く。

<!-- prose sections.watch.tldr -->
413 の後に下げた束の上限は、起動し直すまで戻らない（64 KiB より下げない）。

<!-- prose sections.findings.tldr -->
重大な問題は見つけていない。中くらいの 2 件（正式版を入れるまで流れない・携帯の 90 日）がある。

<!-- prose sections.rest.tldr -->
サーバ側で届かない状態を知らせることは作らない。上限の値の持ち方は AI に任せた。

<!-- prose features[batch].summary -->
200 件まで、かつ本文 1 MiB 以下

<!-- prose features[batch].tldr -->
PC と携帯は、送る束を 200 件までに加えて、本文が 1 MiB（サーバの上限の半分）以下になる件数で切る。

<!-- prose points[batch.1].text -->
束は 200 件まで、かつ本文が 1,048,576 バイト以下になる件数まで。記録・生存信号・携帯の破棄の報告と原本の欠けの報告も同じに切る

<!-- prose points[batch.2].text -->
本文が小さい間は今どおり 200 件ずつ送り、送る間隔 5 分も変えない

<!-- prose points[batch.3].text -->
先頭の 1 件だけで 1 MiB を超え 2 MiB 以下なら、その 1 件だけで送る

<!-- prose points[batch.4].text -->
バイトは文字数で測らない。携帯で文字数（UTF-16 の長さ）を使うと日本語の記録を約 3 分の 1 に少なく見積もる

<!-- prose points[batch.5].text -->
サーバの /ingest の上限 2,097,152 バイトをコードに明示する。値は今と同じで、ちょうどは通り、1 バイト超えると 413

<!-- prose features[refuse].summary -->
次の契機に半分の束。同じ束を続けて送らない

<!-- prose features[refuse].tldr -->
413 を受けたら何も取り除かず、次の送信の契機で件数とバイトを半分にした束を送る。同じ契機の中では送り直さない。

<!-- prose points[refuse.1].text -->
413 の束は 1 件も取り除かず、その契機は終える。次の契機の束は件数もバイトも半分以下で、前の束と同じにならない

<!-- prose points[refuse.2].text -->
割った束には、契約の版で断られた行の当たり直しを足さない（足すと半分にならない）

<!-- prose points[refuse.3].text -->
上限を下げたまま起動し直すまで戻らない。下限 64 KiB なので、窓の記録なら 1 回 70 件前後（200 件の約 3 分の 1 の速さ）

<!-- prose points[refuse.4].text -->
携帯は 413 の回で 1 件も取り除けないので、今の規則どおり続けて送るのを止めて 5 分の間隔に戻る

<!-- prose features[hold].summary -->
捨てずに未送信に残し、送らない印で後ろを流す

<!-- prose features[hold].tldr -->
1 件だけで 413 になる記録と 2 MiB を超える記録には送らない印を付け、未送信に残したまま後ろの記録を送る。

<!-- prose points[hold.1].text -->
送らない印の記録だけが残っても送り直さない。全部が断られたときの当たり直しにも、契約の版の待ちを抜けたときにも印は消えない

<!-- prose points[hold.2].text -->
携帯では、送らない印の記録も積んでから 90 日で捨てられ、破棄の報告に載る（83 日目に今どおり知らせが鳴る）

<!-- prose points[hold.3].text -->
PC は届くようになっても送らない印の記録を送らずに持ち続ける（到達できない間の記録を保持する規則の例外）

<!-- prose points[hold.4].text -->
起動し直すと印は消え、1 件で 413 になった記録（2 MiB 以下）は再び送る。中継が直っていれば通る

<!-- prose features[notice].summary -->
ログは毎回、PC の通知は新しい記録のときだけ

<!-- prose features[notice].tldr -->
送らない記録の件数を、PC はログと通知で、携帯はログと常駐の通知の文言で知らせる。中身は出さない。

<!-- prose points[notice.1].text -->
PC: 「n 件の記録が大きすぎて送れません。PC に残しています。」を 1 回出す。途切れや更新の通知とは別に残る

<!-- prose points[notice.2].text -->
PC: 同じ記録だけなら、次の契機でも起動し直しても出し直さない。未送信から無くなった記録は覚えから外す

<!-- prose points[notice.3].text -->
携帯: 常駐の通知の文言に「送れない大きな記録 n 件」。保持の上限で捨てられたら件数は消える

<!-- prose points[notice.4].text -->
ログは件数・バイト数・理由の種別・論理ソースだけ。本文・URL・題名・原文は出さない

<!-- prose points[notice.5].text -->
PC の「サーバを更新してください」の通知の日数には、送らない記録を数えない（数えると日数が増え続ける）

<!-- prose features[vanished].summary -->
1 件を 256 KiB 以下に。区切りは件数で

<!-- prose features[vanished].tldr -->
ブラウザ履歴の「消えた」記録 1 件に載せる消えた訪問を 1000 件から 500 件前後に減らし、1 件を 256 KiB 以下にする。

<!-- prose points[vanished.1].text -->
3000 件消えても、どの「消えた」記録も 256 KiB 以下で、どの訪問もちょうど 1 つの記録に載る

<!-- prose points[vanished.2].text -->
取得をやり直すとき、未送信にある「消えた」記録（前の版が 1000 件で積んだものも）に載っている訪問は積まない

<!-- prose points[vanished.3].text -->
前の版の記録を送り終えた後、取得の成功を書く前に止まった場合だけ、同じ消えた事実が識別子の違う 2 件目としてサーバに入る（捨てるものは無い）

<!-- prose features[unblock].summary -->
正式版を入れれば溜まった分が流れる

<!-- prose features[unblock].tldr -->
本番の PC に、本番のサーバと同じ系統の正式版を入れれば、溜まった 7,013 行は捨てずに約 3 時間で流れる。

<!-- prose points[unblock.1].text -->
流れるのは正式版を入れたときだけ。確認バッチで、本番の PC の未送信が減り、413 が出なくなり、12-01 以降の記録がサーバに入ることを見る

<!-- prose points[unblock.2].text -->
縦串で、2.5 MB ぶんの未送信が本物のサーバに 413 なしで全部受け付けられることを確かめる

<!-- prose impact.scenarios[S1].result -->
中継が直っても印は消えない。起動し直さず、83 日目の知らせも見落とした（または通知を出せない端末の）場合、積んでから 90 日でその記録が捨てられ、破棄の報告に載る

<!-- prose impact.scenarios[S1].lost -->
その 1 件の記録

<!-- prose impact.scenarios[S2].result -->
印を版で絞った候補の段で外すので、当たり直しには飛ばしている記録だけが載る

<!-- prose impact.scenarios[S2].lost -->
この分析では見つけていない

<!-- prose impact.scenarios[S3].result -->
通知は 2 日と示す

<!-- prose impact.scenarios[S3].lost -->
この分析では見つけていない

<!-- prose impact.rules[R1].legit -->
正当な記録は遅れて届くだけで、止まらない

<!-- prose impact.rules[R2].legit -->
一時的な中継の問題で 413 になった記録も、起動し直すまで送らない

<!-- prose impact.rules[R3].legit -->
一時的に 413 になっただけの記録も、起動し直さないまま 90 日経つと捨てられる

<!-- prose impact.rules[R8].legit -->
大きな記録が並ぶと 1 回に送る件数が減るだけで、止まらない

<!-- prose impact.rules[R9].legit -->
この分析では見つけていない

<!-- prose impact.rules[R4].legit -->
収集アプリは 1 MiB で切るので、正当な束はこの上限に届かない

<!-- prose impact.rules[R5].legit -->
413 の記録は取り除かれない

<!-- prose impact.rules[R6].legit -->
この分析では見つけていない

<!-- prose impact.rules[R7].legit -->
この分析では見つけていない

<!-- prose impact.findings[IMP-01].title -->
今の詰まりは、本番と同じ系統の正式版を入れるまで解けない

<!-- prose impact.findings[IMP-01].text -->
直したコードが merge されても、本番の PC に正式版を入れるまで 413 は続く。開発版を入れると別の置き場を使うので、溜まった 7,013 行は流れない。

<!-- prose impact.findings[IMP-02].title -->
携帯で一時的な 413 の記録が、起動し直さないまま 90 日で捨てられうる

<!-- prose impact.findings[IMP-02].text -->
送らない印はメモリだけで、外れるのは起動し直したときと捨てられたときだけ。中継が直っても送り直さないので、携帯のアプリが 90 日動き続けるとその記録は保持の上限で捨てられる。

<!-- prose impact.findings[IMP-03].title -->
版をまたいだ特別な場合に、同じ消えた事実が 2 件サーバに入る

<!-- prose impact.findings[IMP-03].text -->
サーバでこの記録を読む処理は今は見つけていない。後で消えた件数を数える処理（ST22 など）を作るとき、同じ訪問が 2 件の記録に載りうることを前提にする必要がある。

<!-- prose impact.findings[IMP-05].title -->
携帯で大きな記録が並ぶと、残りの 200 件以下は次の契機まで待つ

<!-- prose impact.findings[IMP-05].text -->
続けて送るかは件数（200 件より多く残っているか）だけで決まる。束がバイトで短く切れると、残りが 200 件以下になった時点で続けて送らず、5 分後の契機まで待つ。

<!-- prose impact.findings[IMP-04].title -->
サーバの router の行が、走っている st45 と同じ場所で変わる

<!-- prose impact.findings[IMP-04].text -->
この change は /ingest の行に上限の層を付け、st45-satellite-read-gate は同じ router に経路を足す。振る舞いは重ならないが、後から merge する側で行の衝突を直す手間がある。ch21-trial-use-before-verify はハーネスと道具の change で、触るファイルは重ならない。

<!-- prose impact.scope.covers[0].text -->
PC と携帯の収集アプリが /ingest・/heartbeat などへ送る束

<!-- prose impact.scope.covers[1].text -->
PC のブラウザ履歴の「消えた」記録の区切り

<!-- prose impact.scope.preconditions[0].text -->
取り込み口の上限は、正しい資格情報で受け付ける契約の版を名乗る要求に当たる（401・426 が先に返る）

<!-- prose impact.scope.preconditions[1].text -->
PC は届くようになっても、送らない印の記録だけは送らずに保持する

<!-- prose impact.scope.preconditions[2].text -->
版の待ちの通知の日数は、送らない印の行を除いた最も古い行から数える

<!-- prose impact.scope.preconditions[3].text -->
同じ取得のやり直しで 2 件目を残さない規則は、前の版の記録を送り終えた後に止まった場合を除く

<!-- prose impact.scope.preconditions[4].text -->
携帯の「1 回の送信に載る件数」は件数の上限 200 件を指す。413 は一時的な失敗の枝から外す

<!-- prose impact.scope.preconditions[5].text -->
送らない印の付いた携帯の記録にも、今の保持の上限がほかの未送信と同じにかかる

<!-- prose impact.scope.preconditions[6].text -->
1 件だけで束の上限を超えるときは、2 MiB 以下の記録に限って 1 件で送る

<!-- prose impact.scope.preconditions[7].text -->
1 件だけの束の 413 では束の上限を下げない

<!-- prose impact.scope.preconditions[8].text -->
PC の通知は、知らせた記録だけに印が付いている間は出し直さない

<!-- prose impact.scope.preconditions[9].text -->
携帯の常駐の通知は、送らない記録がある間だけ件数を出す

<!-- prose impact.scope.preconditions[10].text -->
「消えた」記録は、取得を始めた時点で未送信にある記録の訪問だけを除く

<!-- prose impact.scope.excludes[0].text -->
サーバ側で記録が届かない状態を知らせること・異常終了の後の起動・サーバの 413 のログ

<!-- prose impact.scope.excludes[1].text -->
前の版が積んだ「消えた」記録の区切り直し

<!-- prose impact.scope.residual[0].text -->
携帯で一時的な 413 の記録が、起動し直さないまま 90 日で捨てられうる（IMP-02）

<!-- prose impact.scope.residual[1].text -->
版をまたいだ特別な場合の「消えた」記録の重なり（IMP-03）

<!-- prose impact.scope.residual[2].text -->
PC で起動し直すたびに、1 件で 413 になった記録を再び送り、割り直しで最大 8 契機（約 40 分）遅れうる

