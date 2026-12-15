# CH38 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
衛星（本体の記録を読んで別の見せ方をするアプリ）が、滞在ごとにどの登録した場所に居たかと、場所ごとの最初・最後に居た日と合計の時間を、本体の場所の画面と同じ当て方で読めるようになる。lookback の週の振り返りの「居た場所」「初めての場所」が、全期間の滞在を読まずに出せる。

<!-- prose impact.overview -->
衛星が `stay` と `place` を承認していれば、滞在ごとの場所と場所ごとの期間を、本体の場所の画面と同じ当て方で読めるようになる。計算の材料は衛星が自分で読める記録だけで、印や消した滞在があると画面と違う答え（少ないか、前の名前や座標に戻った答え）になる。この分析では、既存のエンドポイントでできなくなることは見つけていない。読んだ台帳の行は増える。

<!-- prose impact.problem -->
lookback の週の振り返りで「居た場所」「初めての場所」を出すには、いまは全期間の滞在と場所の記録を毎回読み、場所の当て方を写すことになる。写した当て方が本体とずれると、同じ日について答えが 2 通りになる。

<!-- prose uses[U1].title -->
週の振り返りで、初めて行った場所に気づく

<!-- prose uses[U1].trigger -->
日曜の夜、lookback の週の振り返りカードを開く。今週どこに居たか、初めて行った所はあったかを見たい。

<!-- prose uses[U1].outcome -->
今週初めて本屋に行ったと分かる。比べた期間も分かるので、記録が浅いうちの「初めて」を割り引いて読める。

<!-- prose uses[U1].without -->
lookback が全期間の滞在を毎回読み、場所の当て方を自分で作り直す。本体の場所の画面と答えが食い違いうる。

<!-- prose uses[U1].steps[0].do -->
lookback が今週の期間で `GET /satellite/v1/stay-places` を呼ぶ

<!-- prose uses[U1].steps[0].see -->
今週の滞在 30 件ほどのそれぞれに「カフェ」「事務所」などの場所か null

<!-- prose uses[U1].steps[1].do -->
lookback が `GET /satellite/v1/place-periods` を 1 回呼ぶ

<!-- prose uses[U1].steps[1].see -->
場所ごとの first_day。「本屋」の first_day が今週の水曜、since は 2026-03-20

<!-- prose uses[U1].steps[2].do -->
本人が週のカードを見る

<!-- prose uses[U1].steps[2].see -->
居た場所の一覧と、「初めての場所: 本屋（2026-03-20 からの記録と比べて）」

<!-- prose walkthroughs[W1].title -->
事務所を移した後に、その時間の滞在を消す

<!-- prose walkthroughs[W1].scene -->
本人が 11-15 に事務所の座標を移し、名前も「新事務所」に変えた。その直後の 10:01〜10:30 の滞在を、後から消した。lookback は 11-16 以降の滞在の場所を読む。

<!-- prose walkthroughs[W1].why -->
場所の記録の時刻の幅は「同じソースの次の記録まで」で、最後の記録は今まで続く。消した滞在の時間に重なる記録は衛星に中身を渡さないので、計算はその前の記録に戻る。

<!-- prose walkthroughs[W1].figure.caption -->
滞在を消したかどうかで変わる答え（日付は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
11-21 の滞在は「新事務所」に当たり、本体の場所の画面と同じ答え

<!-- prose walkthroughs[W1].cases[1].result -->
移した後の座標と名前の記録が衛星から {} になり、11-20 は前の名前「事務所」、11-21 は null。本体の画面とは違う答えになる

<!-- prose walkthroughs[W1].exceptions[0].text -->
記録を読むエンドポイント（`kind=place`）も今同じ答え。正典はこれを除き過ぎの側として受け入れている

<!-- prose walkthroughs[W1].exceptions[1].text -->
説明用の値。本人の DB でどれくらい起きるかは確かめていない

<!-- prose walkthroughs[W2].title -->
収集を始める前から通っていたカフェ

<!-- prose walkthroughs[W2].scene -->
本人は 2024 年からカフェに通っていて、Google のタイムラインの書き出しを取り込んである。本体の収集は 2026-03 から。lookback が「初めての場所」を判定する。

<!-- prose walkthroughs[W2].why -->
最初に居た日は、本体の場所の画面と同じ材料（本体が導いた滞在）だけから計算する。書庫の訪問は数えない。

<!-- prose walkthroughs[W2].figure.caption -->
場所ごとの期間の答え（日付は説明用）

<!-- prose walkthroughs[W2].cases[0].result -->
first_day 2026-05-03。本当に初めて行った日

<!-- prose walkthroughs[W2].cases[1].result -->
first_day 2026-04-01。lookback が since を見ずに読むと、4 月の週に「初めての場所」と出る

<!-- prose walkthroughs[W2].exceptions[0].text -->
書庫の訪問も数えるなら、新しいフィールドか新しいメジャーバージョンで足す

<!-- prose model.caption -->
この change が足す流れ

<!-- prose sections.makes.tldr -->
衛星が、滞在ごとの場所と場所ごとの期間を、本体と同じ当て方で読めるエンドポイントを 2 つ足す。

<!-- prose sections.change.tldr -->
衛星が場所の当て方を写さずに、本体の答えを読めるようになる。契約の版は 1.3 になる。

<!-- prose sections.lost.tldr -->
既存のエンドポイントでできなくなることは、この分析では見つけていない。

<!-- prose sections.uses.tldr -->
lookback の週のカードで、今週居た場所と初めて行った場所を出せる。

<!-- prose sections.watch.tldr -->
滞在を 1 件消すだけで、最後に書いた場所が衛星の答えから消えることがある。

<!-- prose sections.findings.tldr -->
重大な問題は見つけていない。中程度の 2 件（台帳の量・消した滞在での食い違い）がある。

<!-- prose sections.rest.tldr -->
日ごとの稼働・1 日の並び・写真・SDK は作らない。関数の分け方などは AI に任せた。

<!-- prose features[stays].summary -->
期間の滞在ごとに、当たった登録した場所の識別子と名前を返す

<!-- prose features[stays].tldr -->
期間を指定すると、滞在ごとに当たった場所（識別子と名前）か null が返る。

<!-- prose points[stays.1].text -->
`GET /satellite/v1/stay-places?from=…&to=…` は、始まりの時刻が期間に入る本体の滞在ごとに `stay_id`・`place_id`・`place_name` を返す。当たらなければ場所は null

<!-- prose points[stays.2].text -->
当て方は本体の場所の画面と同じ純粋な関数を使う。広さの中で一番近い場所、同じ距離なら先に登録した場所。座標を変えた場所は、滞在の始まりの時刻の座標で当てる

<!-- prose points[stays.3].text -->
結果は保存せず、リクエストのたびに計算する。場所の座標や広さを本人が変えると、過去の滞在の当たり方も次のリクエストから変わる

<!-- prose points[stays.4].text -->
名前の無いよく居た所と書庫の訪問は結果に出ない（場所は本人が登録したものだけ）

<!-- prose points[stays.5].text -->
カーソルはエンドポイントごとに別物。記録を読むエンドポイントのカーソルを渡すと 400 `invalid_cursor`、逆の向きも同じ

<!-- prose features[periods].summary -->
全期間で、場所ごとの最初・最後に居た日と合計の分を返す

<!-- prose features[periods].tldr -->
引数なしで、場所ごとの最初に居た日・最後に居た日・合計の分と、比べた期間の始まりが返る。

<!-- prose points[periods.1].text -->
`GET /satellite/v1/place-periods` は `{since, places:[{place_id, place_name, first_day, last_day, minutes}]}` を返す。`since` は計算に使った一番早い滞在の日

<!-- prose points[periods.2].text -->
並びは最初に居た日の古い順。ページで区切らず 1 回で全部返す

<!-- prose points[periods.3].text -->
書庫の訪問は数えない。2024 年に行ったカフェでも、収集を始めた後の最初の滞在が 2026-04-01 なら first_day は 2026-04-01。この意味は版 1 の中では変えない

<!-- prose points[periods.4].text -->
日をまたぐ滞在は、始まりの日を最初に居た日に、終わりの日を最後に居た日に数える（本体の画面の最後に居た日と同じ）

<!-- prose features[gate].summary -->
承認・印・消した滞在の除去は、記録を読むときと同じ関数で当てる

<!-- prose features[gate].tldr -->
衛星が記録を読むエンドポイントで自分で読める記録だけから計算し、それ以上は渡さない。

<!-- prose points[gate.1].text -->
どちらのエンドポイントも `stay` と `place` の両方の読む承認が要る。片方でも無ければ 403 `not_approved` で、件数も中身も返さない

<!-- prose points[gate.2].text -->
計算の材料は、承認・「出さない」の印・消した記録・消した滞在の時間の除去を当てた後の値だけ。原文は読まない。本体の画面は原文を読むので、そのまま使うと消した時間に付けた場所の名前が渡る

<!-- prose points[gate.3].text -->
衛星が記録を読む経路を「記録を読むエンドポイント」と「導いた結果のエンドポイント」の 2 種類に広げ、どちらも同じ 1 つの関数を通す

<!-- prose points[gate.4].text -->
場所の最後に書いた記録が衛星から読めなくなると（その時間の滞在を消した等）、名前・座標は読める中で最後のものに戻る。名前か座標が 1 件も読めない場所は場所として扱わない

<!-- prose points[gate.5].text -->
印や消した滞在があると、衛星の答えは本体の場所の画面と違うことがある（画面は印を見ない）。一致を確かめる試験は印も消した滞在も無い材料で行う

<!-- prose features[ledger].summary -->
エンドポイントと使った種類、計算に使った記録の全部を残す

<!-- prose features[ledger].tldr -->
導いた結果を渡すたびに、計算に使った滞在と場所の記録が全部 used の行で台帳に残る。

<!-- prose points[ledger.1].text -->
リクエストの行に `endpoint`（3 つのどれか）と `kinds`（使った種類）を、記録の行に `role`（`returned`・`used`）を足す。前からの行は既定値で records の行・returned として読める

<!-- prose points[ledger.2].text -->
計算に使った記録は、当たらなかったものも含めて全部 `used` の行で残す。滞在の場所でも、1 ページごとに読める場所の記録の全部が行になる

<!-- prose points[ledger.3].text -->
読み出しの記録と台帳は、返す前に同じトランザクションで書く。書けなければ場所も滞在も返さず 500 で、結果 `internal` の 1 行だけが残る

<!-- prose points[ledger.4].text -->
拒否したリクエスト（403・400）はリクエストの行だけを残し、記録の行は残さない

<!-- prose features[contract].summary -->
契約を 1.3 に上げる。日ごとの稼働は延期する

<!-- prose features[contract].tldr -->
衛星向けの契約は 1.2 → 1.3（足すだけ）。日ごとの稼働のエンドポイントは作らない。

<!-- prose points[contract.1].text -->
衛星向けの契約と版の一覧を `1.3` に上げ、2 つのエンドポイントを載せる。版の値を固定している既存のテストは値だけを直す

<!-- prose points[contract.2].text -->
2 つのエンドポイントの URL パス・本文のフィールド・日の区切り・並び・エラーの種別は、版 1 の中では変えない。変えるなら新しいメジャーバージョン

<!-- prose points[contract.3].text -->
日ごとの稼働（取れた／取れていない／動いていたが取れなかった）は作らない。作ると、生存信号や停止から導いた日の状態が `operation` を承認した衛星に渡る

<!-- prose impact.scenarios[S1].result -->
新しい座標の滞在は null、前の座標の滞在は前の名前の「事務所」に当たる

<!-- prose impact.scenarios[S1].lost -->
その間、週のカードの居た場所が本体の場所の画面と違って見える

<!-- prose impact.scenarios[S2].result -->
403 not_approved で、件数も中身も返らない

<!-- prose impact.scenarios[S2].lost -->
名前を使わない用途でも、導いた答えは読めない。kind=stay を読んで自分で数えることはできる

<!-- prose impact.rules[R1].legit -->
滞在だけ承認した衛星は、名前を使わない用途（最初・最後に居た日だけ）でも読めない。代わりに kind=stay の記録を読んで自分で数えられる

<!-- prose impact.rules[R2].legit -->
本人が消していない滞在まで、場所が null か前の名前になる（次に場所の記録を書くまで）

<!-- prose impact.rules[R3].legit -->
この分析では、正当な利用を止める場面を見つけていない

<!-- prose impact.rules[R4].legit -->
DB が書けない間は、衛星は答えを得られない（記録を読むエンドポイントと同じ）

<!-- prose impact.rules[R5].legit -->
この分析では、正当な利用を止める場面を見つけていない。通るエンドポイントが 2 つ増えるだけ

<!-- prose impact.rules[R6].legit -->
この分析では、正当な利用を止める場面を見つけていない。この change は足すだけで、外す版も無い

<!-- prose impact.findings[IMP-01].title -->
場所ごとの期間は呼ぶたびに全期間を読み、台帳の行も全期間ぶん増える

<!-- prose impact.findings[IMP-01].text -->
場所ごとの期間は 1 回で全期間の滞在と場所の記録が、滞在の場所は 1 ページごとに場所の記録の全部が used の行になる。台帳は追記のみで、積んだ行は後から消せない。

<!-- prose impact.findings[IMP-02].title -->
滞在を消すと、最後に書いた場所が衛星の答えから消えることがある

<!-- prose impact.findings[IMP-02].text -->
場所の記録はどの場所のものでも 1 つの並びで、最後に書いた記録は今まで続く。その後の滞在を 1 件消すと、その記録が読めなくなり、名前と座標を 1 回ずつしか書いていない場所は場所ごと消える。保存し直すと戻り、記録は失われないので medium にした。

<!-- prose impact.findings[IMP-03].title -->
収集の前から通っていた場所が「初めての場所」に出うる

<!-- prose impact.findings[IMP-03].text -->
最初に居た日に書庫の訪問を数えないので、収集の前からの場所も収集後の最初の週に初めてに見える。since で割り引ける。

<!-- prose impact.findings[IMP-04].title -->
版の値を 1.2 と決め打ちしている衛星は確かめていない

<!-- prose impact.findings[IMP-04].text -->
契約の版が 1.3 になる。本体のテストは直すが、lookback が値を決め打ちしていれば合わせる必要がある。

<!-- prose impact.scope.covers[0].text -->
stay と place を承認した衛星が読む、本体が導いた滞在と本人が登録した場所

<!-- prose impact.scope.preconditions[0].text -->
材料は、その衛星が記録を読むエンドポイントで読める記録だけ（印・消した記録・消した滞在の時間を除いた後）

<!-- prose impact.scope.preconditions[1].text -->
当てるのは本体が導いた滞在（s01-stay・derived）と本体の場所の記録（s01-place）だけ

<!-- prose impact.scope.preconditions[2].text -->
台帳の used の行は、導いた結果のエンドポイントのときだけ

<!-- prose impact.scope.preconditions[3].text -->
衛星の資格情報で通るのは、契約に載るエンドポイントだけ

<!-- prose impact.scope.excludes[0].text -->
名前の無いよく居た所・書庫の訪問・日ごとの稼働

<!-- prose impact.scope.excludes[1].text -->
版の一覧・宣言・自分が誰かを確かめるエンドポイントの振る舞い（版の値だけが変わる）

<!-- prose impact.scope.residual[0].text -->
量は測っていない（IMP-01）

<!-- prose impact.scope.residual[1].text -->
滞在を消すと本体の画面と答えが違いうる（IMP-02）

