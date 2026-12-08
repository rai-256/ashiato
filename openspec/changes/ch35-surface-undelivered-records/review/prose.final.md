# CH35 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
記録が送れていない状態と、携帯と PC の収集アプリが両方止まった状態を、生存信号が届いていても見逃さずに本人へ知らせる。PC は送れないことを 6 時間で自分で知らせ、サーバは送れていないソースを途切れとして返し、両方止まっても PC の見張りと画面の帯で気づける。

<!-- prose impact.overview -->
PC は送れない状態を 6 時間で自分で知らせ、サーバは生存信号が届いていても送れていないソースを「送れていない」で返し、携帯・PC・画面の帯が知らせる。両方の収集アプリが止まっても、見張りを登録した PC にログオンしていれば、見張りがソースの想定間隔の 3 倍（ウィンドウ・位置は 18 時間、ブラウザ履歴は 72 時間）を超えた後の 1 時間以内に知らせる（PC の電源が切れている間と、見張りがまだ入っていない PC は除く）。できなくなること: PC の収集アプリを前の版へ戻すとき、先に見張りのタスクを消す手間が増える。

<!-- prose impact.problem -->
12-01 から PC の記録が 413 で 1 件も届かず、11-23〜12-01 は携帯と PC が両方止まっていたのに、どの端末も画面も知らせなかった。生存信号が届く限り「生きている」とする判定と、収集アプリだけが通知する作りが原因。

<!-- prose uses[U1].title -->
PC の記録が大きすぎて送れない日

<!-- prose uses[U1].trigger -->
12-01 のように、PC の記録の束が本文の上限を超えて 413 で断られ続ける。生存信号は毎回届いている。

<!-- prose uses[U1].outcome -->
収集アプリは動いているが送れていないと分かり、送り先や束の大きさを見に行ける

<!-- prose uses[U1].without -->
12-01〜12-05 と同じく、どの端末も画面も何も知らせず、本人はサーバのログを読んでも 413 を見つけられない

<!-- prose uses[U1].steps[0].do -->
何もしない（PC で作業を続ける）

<!-- prose uses[U1].steps[0].see -->
6 時間後、PC に「記録を送れていません」「本文が大きすぎてサーバに断られています。12/1 09:00 からの 1,240 件が PC に残っています」

<!-- prose uses[U1].steps[1].do -->
そのまま 1 日置く

<!-- prose uses[U1].steps[1].see -->
18 時間を超えると、携帯にも「ウィンドウ: 12/1 09:00 から送れていません」が音つきで 1 回出る

<!-- prose uses[U1].steps[2].do -->
画面を開く

<!-- prose uses[U1].steps[2].see -->
見出しの上に「ウィンドウ: 12/1 09:00 から送れていません」と「稼働状況を見る」の帯

<!-- prose uses[U2].title -->
携帯と PC が両方止まった週

<!-- prose uses[U2].trigger -->
11-23〜12-01 のように、携帯の収集アプリも PC の収集アプリも止まっている。PC にはログオンしていて、見張りは登録済み。

<!-- prose uses[U2].outcome -->
位置やウィンドウなら止まってから 1 日以内に気づき、収集アプリを起こし直せる（見張りを登録した PC に限る。IMP-02）

<!-- prose uses[U2].without -->
11-23〜12-01 と同じく、誰も知らせない

<!-- prose uses[U2].steps[0].do -->
PC で作業を続ける

<!-- prose uses[U2].steps[0].see -->
見張りが 1 時間ごとに起き、印のファイルが古いので問い合わせる

<!-- prose uses[U2].steps[1].do -->
そのまま待つ

<!-- prose uses[U2].steps[1].see -->
位置なら止まってから 18 時間を超えた後の 1 時間以内に、PC に「位置: 11/23 08:10 から途切れています」などが音つきで 1 通（ソースごとに想定間隔の 3 倍で、ブラウザ履歴は 72 時間）

<!-- prose walkthroughs[W1].title -->
413 が続く PC（生存信号は届く）

<!-- prose walkthroughs[W1].scene -->
PC の記録の束が 413 で断られ続け、生存信号は 6 時間ごとに 200 で届く。本人は何も操作しない。

<!-- prose walkthroughs[W1].why -->
前は「最後に生きていた時刻」を生存信号でも更新したので、生存信号が届く限り途切れにならなかった。後は生存信号が運ぶ最も古い未送信の時刻でも測る。

<!-- prose walkthroughs[W1].figure.caption -->
最も古い未送信を積んでからの経過（時刻は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
前は何日でも何も出なかった。後は 6 時間で PC、18 時間で携帯と画面が知らせる

<!-- prose walkthroughs[W1].cases[1].result -->
数えは戻らず、通知は出たまま

<!-- prose walkthroughs[W1].cases[2].result -->
PC の通知は黙って消える。携帯の「送れていません」は次の生存信号で消える（ウィンドウは最大 6 時間後、ブラウザ履歴は最大 24 時間後）

<!-- prose walkthroughs[W1].exceptions[0].text -->
時刻は説明用。本番の 12-01 の件数・時刻とは限らない

<!-- prose walkthroughs[W2].title -->
PC の収集アプリを前の版へ戻す

<!-- prose walkthroughs[W2].scene -->
本人がこの change を含む版から前の版へ PC の収集アプリを戻す（zip を展開し直す）。見張りのタスクは登録済み。

<!-- prose walkthroughs[W2].why -->
前の版の引数の振り分けは知らない引数で止まらずに収集アプリとして起動する。二重起動の防ぎ（印のファイル）があるので、2 つが同時に動くことは無い。

<!-- prose walkthroughs[W2].figure.caption -->
戻し方ごとの結果

<!-- prose walkthroughs[W2].cases[0].result -->
前の版が 1 つだけ動く

<!-- prose walkthroughs[W2].cases[1].result -->
二重起動の防ぎで、2 つ目は起動してすぐ終わる

<!-- prose walkthroughs[W2].cases[2].result -->
1 時間以内に、止めたはずの収集アプリが窓の無い形で起動し、収集を再開する。窓が無いので閉じにくい

<!-- prose walkthroughs[W2].exceptions[0].text -->
窓の無い形で起動した前の版を本人がどう止めるか（タスクマネージャーなど）は確かめていない

<!-- prose model.caption -->
この change が足す流れ

<!-- prose sections.makes.tldr -->
生存信号が届いていても、記録が送れていない状態と、収集アプリが両方止まった状態を本人に知らせる。

<!-- prose sections.change.tldr -->
413 や届かない状態が続くと 6 時間で PC が、18 時間で携帯と画面が知らせる。両方止まると見張りが知らせる。

<!-- prose sections.lost.tldr -->
PC の収集アプリを前の版へ戻す・自動起動をやめるときは、見張りのタスクを手で消す手間が増える。

<!-- prose sections.uses.tldr -->
12-01 の 413 や 11-23 の両方の停止のような状態に、1 日以内に気づける。

<!-- prose sections.watch.tldr -->
前の版からの 1 回目の更新では見張りが入らない。詰まりが解けても「送れていません」は次の生存信号まで残る。

<!-- prose sections.findings.tldr -->
中くらいの 6 件と小さい 1 件。重大なものはこの分析では見つけていない。

<!-- prose sections.rest.tldr -->
起こし直し・束の大きさ・携帯の未送信の通知は作らない。文言とログの形は AI に任せた。

<!-- prose features[pc_unsent].summary -->
最も古い未送信を積んでから 6 時間で通知

<!-- prose features[pc_unsent].tldr -->
PC は最も古い未送信を積んでから 6 時間を超えても送れていなければ、理由と件数を添えて通知する。

<!-- prose points[pc_unsent.1].text -->
記録の送信を試した後に、最も古い未送信を積んでから 6 時間を超えていれば、札 unsent の通知を出す。1 束だけ通っても、先頭が詰まったままなら数えを戻さない

<!-- prose points[pc_unsent.2].text -->
理由は直近の失敗した送信の答えで決める。413 は「本文が大きすぎてサーバに断られています」、接続できない・時間切れ・5xx は「サーバに届きません」、それ以外のエラーレスポンスは「サーバに断られています」

<!-- prose points[pc_unsent.3].text -->
送り先の確認待ち・契約の版で手元に残している間・401 の間は出さず、出ていれば黙って消す。起動し直した直後は、送りを 1 回試すまで数えない。送らない印の付いた記録 1 件だけの送り直しは「試した」に数えず、その送り直しへの答えを、通知の理由にも使わない

<!-- prose points[pc_unsent.4].text -->
古さは積んだ時刻の控えで測る。控えの無い行（ST50 より前から残っている行）と送らない印の付いた記録は件数にだけ数え、古さには数えない。そういう行しか無いと通知は出ない

<!-- prose points[pc_unsent.5].text -->
送らない印の付いた記録（大きすぎて送らない記録）が何日前のものでも、それだけでは送れない通知は出ない。ほかの記録が 6 時間を超えて送れなければ出て、件数には印の記録も入る。起動し直して印が消えても、印を付けた記録（通知を出せたかに依らず覚える）は古さに数えない

<!-- prose features[signal].summary -->
件数と最も古い積んだ時刻を原文に

<!-- prose features[signal].tldr -->
携帯と PC はソースごとの未送信の件数と、最も古い未送信を積んだ時刻を、生存信号の原文に載せる。

<!-- prose points[signal.1].text -->
PC はソースごとに件数（unsent_records）と、控えのある行の最も古い積んだ時刻（unsent_oldest_enqueued_at）を載せる。時刻に数える行が無ければ件数だけ

<!-- prose points[signal.2].text -->
携帯は再起動をまたぐ経過の時計から積んだ時刻を作る。原本（写真・動画）・原本の欠けの報告は数えない。端末の電源を切っていた間は 1 回につき 30 日までしか数えないが、端末が動いている間はそのまま数え、合計に上限は無い

<!-- prose points[signal.3].text -->
サーバは 2 つの値を別々に読み、生存信号の行の新しい 2 列に残す。生存信号の行は書き換えを拒むので、残った値は後から計算し直せない。全記録の書き出しにも 2 列が説明つきで出る

<!-- prose points[signal.4].text -->
値を最上位の欄に置いた生存信号は今までどおり断られる。原文が JSON でない・値が読めない生存信号は断らずに「分からない」で残す

<!-- prose points[signal.5].text -->
送らない印の付いた記録（PC）と送れない記録の台帳の記録（携帯）は、件数に入るが時刻には入らない。そういう記録しか無ければ件数だけを載せる。生存信号の時刻からは、印の記録が残っている期間を後から調べられない

<!-- prose features[judge].summary -->
生存信号が新しくても not_sending

<!-- prose features[judge].tldr -->
最新の生存信号の最も古い未送信が想定間隔の 3 倍より古ければ、生存信号が届いていても途切れの一覧に「送れていない」で返る。

<!-- prose points[judge.1].text -->
ソースごとに、発信時刻が最も新しい生存信号の値を使う（取得できない状態の生存信号でも使う）。いま − 最も古い未送信 が想定間隔の 3 倍を超えたら not_sending。PC のウィンドウなら 18 時間

<!-- prose points[judge.2].text -->
GET /outages の 1 件に reason が増える。not_sending の last_alive_at は最も古い未送信を積んだ時刻。理由が変わっても途切れの識別子は同じで、台帳の始まりの行も書き換えない。not_sending から stopped に変わったときの音は、サーバではなく端末が決める（notify.4）

<!-- prose points[judge.3].text -->
詰まりが解けても、次の生存信号が届くまで「送れていない」が残る（ウィンドウは最大 6 時間、ブラウザ履歴は最大 24 時間）。消えるときは音を鳴らさない

<!-- prose points[judge.4].text -->
未送信が 0 件・分からない・件数だけで時刻の無いソースは今までどおり。対象外のソース・書庫・サーバのソースには当てない。積んだ時刻が発信時刻より後なら発信時刻で数える

<!-- prose features[notify].summary -->
理由で文言を分け、PC は自分の分を外す

<!-- prose features[notify].tldr -->
携帯と PC の途切れの通知は理由ごとに「途切れています」「送れていません」と出す。PC は自分のソースの「送れていない」を外す。

<!-- prose points[notify.1].text -->
文面は 1 行ずつ「<表示名>: <日時> から途切れています」か「…から送れていません」。理由の欄が無い応答（前の版のサーバ）は「途切れています」

<!-- prose points[notify.2].text -->
PC と携帯は互いの途切れを知らせる。止まった PC・送れない PC は携帯が、送れない携帯は PC が知らせる

<!-- prose points[notify.3].text -->
PC は自分のソース（ウィンドウ・ブラウザ履歴）の not_sending を外す。外した後が空なら通知を出さない。携帯は自分の not_sending も出す

<!-- prose points[notify.4].text -->
同じ途切れで理由が not_sending から stopped に変わると、端末ごとにもう 1 回だけ音を鳴らす。逆の向きでは鳴らさず、鳴らし直した後は理由が行き来しても鳴らない。理由が stopped で始まった途切れも、not_sending を挟んで stopped に戻ると 1 回鳴る

<!-- prose points[notify.5].text -->
端末は音を鳴らした途切れに加えて、「送れていない」で受けた途切れと鳴らし直した途切れを、起動し直しても覚えておく。更新する前の版の覚えには理由が無いので、更新した時点で既に理由が stopped に変わっていた途切れでは鳴らし直さない

<!-- prose features[watch].summary -->
収集アプリが止まっていたら毎時確かめる

<!-- prose features[watch].tldr -->
PC に 1 時間ごとの Windows のタスクを登録し、PC の収集アプリが止まっていれば途切れを問い合わせて通知する。

<!-- prose points[watch.1].text -->
schtasks で本人の利用者のタスクを 1 時間ごとに登録する（ログオン中だけ走る）。命令は conhost.exe --headless で窓を出さない。資格情報はタスクに書かず、置き場から読む

<!-- prose points[watch.2].text -->
収集アプリが止まっていれば、収集アプリと同じ端末識別子と覚えで途切れを問い合わせ、同じ決め方で通知する（理由が not_sending から stopped に変わったときの鳴らし直しも同じ）。自分のソースの not_sending も外さない。収集アプリが外した途切れでも、見張りが鳴らした覚えは消えない

<!-- prose points[watch.3].text -->
サーバに 24 時間届かなければ「サーバに届きません」を 1 回出し、届いたら黙って消す。登録に失敗しても自動起動の仕込みは続け、失敗したことだけを窓とログに出す。見張りは記録を送らない

<!-- prose points[watch.4].text -->
タスクは PC に残る。PC の収集アプリを前の版へ戻す前に、タスクを消す手順が要る（前の版は watch を知らず、収集アプリを止めていると、それを毎時起動する）。登録・窓を出さない・再起動の後も走ることは、まだ本物の Windows で確かめていない

<!-- prose features[band].summary -->
どの頁でも見出しの上に

<!-- prose features[band].tldr -->
画面のどの頁でも、見出しの上に途切れ・送れていないソースの帯を出し、稼働状況へリンクする。

<!-- prose points[band.1].text -->
1 件ごとに「<表示名>: <日時> から途切れています／送れていません」と、末尾に「稼働状況を見る」。更新の帯の次に並ぶ

<!-- prose points[band.2].text -->
途切れが無い・判定を待っている（サーバの起動から 30 分）・問い合わせに失敗したときは帯を出さない。頁を開いている間に問い合わせ直さない

<!-- prose features[logs].summary -->
毎時の件数と 413 の行

<!-- prose features[logs].tldr -->
サーバは要求が無くても 1 時間ごとに受け付けた件数を 1 行書き、本文の上限で断った要求を経路と大きさだけ 1 行書く。

<!-- prose points[logs.1].text -->
起動から 1 時間ごとに、記録・生存信号・破棄の報告・413 の件数を 1 行（0 件でも書く）。サーバが落ちるとその 1 時間の件数は失われる

<!-- prose points[logs.2].text -->
413 の行は経路の型と申告された大きさだけ。本文・資格情報・端末識別子は書かない

<!-- prose impact.scenarios[S1].result -->
前の版の PC は理由を読まず「途切れています」と最も古い未送信の時刻で出す

<!-- prose impact.scenarios[S1].lost -->
止まったのか送れないのかの区別

<!-- prose impact.rules[R1].legit -->
正当な収集アプリは原文に載せるので止まらない

<!-- prose impact.rules[R2].legit -->
既にある通知が知らせるので、本人への知らせは止まらない

<!-- prose impact.rules[R3].legit -->
PC の送れない通知が壊れていると、PC では気づけない（携帯は知らせる）

<!-- prose impact.rules[R4].legit -->
動いている間は収集アプリ自身が知らせる

<!-- prose impact.rules[R5].legit -->
サーバの起動から 30 分は帯が出ない

<!-- prose impact.rules[R6].legit -->
束の大きさは CH34 が直した。原因を直すのはこの change の外

<!-- prose impact.rules[R7].legit -->
古い収集アプリの送れない状態は今までどおり見えない

<!-- prose impact.rules[R8].legit -->
起動直後の 30 分は帯も通知も変わらない

<!-- prose impact.rules[R9].legit -->
原文の中に載せるので、どの版のサーバにも届く

<!-- prose impact.rules[R10].legit -->
開発版と正式版は名前が違うので、互いを置き換えない

<!-- prose impact.rules[R11].legit -->
本人が台帳の記録の古さをサーバの生存信号の時刻から後で調べることはできなくなる（件数・端末の台帳・ログには残る）。記録を捨てる規則ではない

<!-- prose impact.findings[IMP-01].title -->
前の版へ戻すと、止めた収集アプリを見張りのタスクが毎時起こす

<!-- prose impact.findings[IMP-01].text -->
前の版は引数 watch を知らず、収集アプリとして起動する。動いていれば二重起動の防ぎで終わるが、本人が止めていると窓の無い形で収集を再開する。仕様は戻す前にタスクを消す手順を確認バッチの手順書に書くとしている

<!-- prose impact.findings[IMP-02].title -->
前の版からの 1 回目の更新では見張りが入らない

<!-- prose impact.findings[IMP-02].text -->
PC の更新は入っている版のコードが自動起動を書き直す。前の版のコードは見張りを知らないので、この版へ更新しただけでは見張りは登録されない。setup か --install-autostart を走らせるまで、両方止まったときの知らせは無い

<!-- prose impact.findings[IMP-03].title -->
CH33 は携帯の未送信の通知を別の測り方で決めた

<!-- prose impact.findings[IMP-03].text -->
CH33 の上流は main に入り、Q6 は「最後に届いた時と最も古い未送信を積んだ時の遅いほうから 24 時間」に決まった（origin/main の CH33 の deep.md）。CH35 の PC は「最も古い未送信から 6 時間」、サーバは「最も古い未送信から想定間隔の 3 倍」。携帯は自分の not_sending を外さないので、CH33 が入ると送れない携帯に 2 通出うる

<!-- prose impact.findings[IMP-04].title -->
見張りが動く前提はまだ実機で確かめていない

<!-- prose impact.findings[IMP-04].text -->
昇格せずにタスクを登録できること・ログオン中の画面に通知を出せること・窓を出さないこと・再起動の後も走ることは知識だけ。外れると見張りが黙って動かず、両方止まったときは今と同じく誰も知らせない

<!-- prose impact.findings[IMP-06].title -->
見張りのタスクを消す経路が収集アプリに無い

<!-- prose impact.findings[IMP-06].text -->
仕様は、自動起動をやめる・収集アプリを消すときにタスクを消す操作を定めていない（いまは手で schtasks /Delete を走らせる）。仕様は自動起動のスクリプトが無い PC で見張りが何をするかも言っていない

<!-- prose impact.findings[IMP-07].title -->
送れない状態から完全に止まっても、音は鳴り直さない

<!-- prose impact.findings[IMP-07].text -->
通知済みかは途切れの識別子で決まり、理由が not_sending から stopped に変わっても識別子は同じ。携帯は先に「送れていません」を鳴らした後、その端末が生存信号ごと止まっても文面が音なしで「途切れています」に変わるだけになる

<!-- prose impact.findings[IMP-05].title -->
サーバを前の版へ戻すと 2 列の値が消える

<!-- prose impact.findings[IMP-05].text -->
移行の .down.sql は 2 列を落とす。戻すと、それまでに残した未送信の件数と時刻は失われる。記録そのものは消えない

<!-- prose impact.scope.covers[0].text -->
PC のウィンドウ・ブラウザ履歴と、携帯の記録のソース（未送信を持つ端末のソース）

<!-- prose impact.scope.covers[1].text -->
どの頁の画面の帯と、PC の見張り

<!-- prose impact.scope.preconditions[0].text -->
送れていないの判定は、未送信の値を載せた新しい収集アプリの生存信号があるソースだけ。値の無い・分からない・時刻の無いソースは今までどおり

<!-- prose impact.scope.preconditions[1].text -->
PC の送れない通知は、積んだ時刻の控えがある行だけで古さを測る。送り先の確認待ち・契約待ち・401 の間は出さない

<!-- prose impact.scope.preconditions[2].text -->
見張りは自動起動を仕込んだ PC で、本人がログオンしている間だけ。収集アプリが動いていないときだけ問い合わせる

<!-- prose impact.scope.preconditions[3].text -->
PC は自分のソースの not_sending だけを途切れの通知から外す。携帯は外さない

<!-- prose impact.scope.preconditions[4].text -->
携帯が数えるのはそのソースの記録の未送信だけ（原本・原本の欠けの報告・生存信号・破棄の報告は数えない）。0 件なら件数だけ

<!-- prose impact.scope.preconditions[5].text -->
帯は判定が返ったときだけ。ログは経路と大きさだけ

<!-- prose impact.scope.preconditions[6].text -->
途切れの一覧が返すのは識別子・表示名・論理ソース名・時刻・理由だけ

<!-- prose impact.scope.excludes[0].text -->
止まった収集アプリの起こし直し・束の大きさ（CH34）・携帯の未送信の通知（CH33）・格子の表示

<!-- prose impact.scope.excludes[1].text -->
PC の電源が切れている間・PC の収集アプリが無い構成の見張り

<!-- prose impact.scope.residual[0].text -->
PC の電源が切れている間に両方止まると、画面を開くまで気づけない

<!-- prose impact.scope.residual[1].text -->
見張りの前提は実機で未確認（IMP-04）

