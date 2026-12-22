# ST27 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
本人の PC の Claude Desktop などの AI のアプリから、自分の記録を AI に読ませて問いに答えさせられるようになる。固定した 10 問を毎回同じ文で投げ、要るデータが揃っているかをスクリプト 1 本で確かめ、答えの採点を手元に残せる。

<!-- prose impact.overview -->
本人の PC の AI のアプリが AI の衛星を通して承認された種類の記録を読めるようになる（Claude Desktop で資格情報を読め、プロンプトを出せることは確認バッチで確かめる）。外部 AI に渡った記録は戻らない。携帯の AI のアプリからは使えず、place_periods を除いて 1 回のツールで読める期間には上限がある。既存の操作でできなくなるものは、この分析では見つけていない。

<!-- prose impact.problem -->
成功条件 2（AI に記録を読ませて問いに答えさせる）は、本体が衛星向けの API を AI の資格情報に開いた後も、AI のアプリから呼ぶものが無いので 1 度も試せていない。

<!-- prose uses[U1].title -->
この 1 年でいちばん長く居た場所を AI に聞く

<!-- prose uses[U1].trigger -->
年末に、この 1 年どこで時間を過ごしていたのかを、記録を自分で集計せずに知りたい。

<!-- prose uses[U1].outcome -->
場所は答えられたが、気持ちが抜けたのは承認していないから（収集の不足ではない）と分かり、主観を外部 AI に承認するか、ローカル AI で聞くかを決められる

<!-- prose uses[U1].without -->
AI から記録を読む手段が無く、成功条件 2 を試せない。点が低くても原因を分けられない

<!-- prose uses[U1].steps[0].do -->
Claude Desktop の入力欄でプロンプト QS-1 を選んで送る

<!-- prose uses[U1].steps[0].see -->
AI が place_time を 2026-01-01〜2026-12-31 で呼び、場所ごとの合計の時間を受け取る

<!-- prose uses[U1].steps[1].do -->
AI の答えを読む

<!-- prose uses[U1].steps[1].see -->
「自宅 4,800 時間、会社 1,900 時間…」と、気持ちの記録は外部 AI には承認されていないので読めなかったという一言

<!-- prose uses[U1].steps[2].do -->
「3 点」と言う

<!-- prose uses[U1].steps[2].see -->
AI が record_rating を呼び、ratings.jsonl に QS-1・3 点が 1 行残る

<!-- prose uses[U1].steps[3].do -->
開発の PC で tools/question-set.sh を走らせる

<!-- prose uses[U1].steps[3].see -->
QS-1  揃っている  承認なし: 外部 AI=subjective

<!-- prose walkthroughs[W1].title -->
ローカル AI の資格情報を、外部の AI のアプリに設定し間違える

<!-- prose walkthroughs[W1].scene -->
本人が Claude Desktop（外部 AI）で AI の衛星を使うつもりで、手元にあったローカル AI の資格情報を credential set で既定の名前 default に入れてしまう。

<!-- prose walkthroughs[W1].why -->
AI の衛星は起動のたびに本体の me で資格情報がどの衛星のものかを読み、それをそのまま役にする。AI のアプリのモデルがどこで動くかは見えず、深掘りで本人が設定に任せると決めたので、取り違えても止めない。

<!-- prose walkthroughs[W1].figure.caption -->
AI のアプリと、そこに設定した資格情報の組み合わせ

<!-- prose walkthroughs[W1].cases[0].result -->
外部 AI として読み、主観や写真は承認が無いので渡らない

<!-- prose walkthroughs[W1].cases[1].result -->
止まらずにローカル AI として読み、主観・写真を含む 15 種類が提供元に送られうる。応答の as が local になるだけ

<!-- prose walkthroughs[W1].exceptions[0].text -->
説明用の組み合わせ。本人が実際に使うアプリは Q2 の答えで決まる

<!-- prose walkthroughs[W2].title -->
1 年分のアプリの利用を聞く

<!-- prose walkthroughs[W2].scene -->
本人が QS-7（いちばん時間を使ったアプリ・サイトは何か）を投げ、AI が 1 年分の PC のアプリの時間を集めようとする。

<!-- prose walkthroughs[W2].why -->
期間の上限は 1 回の呼び出しごとに当たり、呼び出しの回数は数えない。衛星向けの API は論理ソースで絞れず、読んだ記録は 1 件ごとに台帳に残る。

<!-- prose walkthroughs[W2].figure.caption -->
AI の呼び方と、本体の台帳に残る行（件数は説明用）

<!-- prose walkthroughs[W2].cases[0].result -->
エラーに上限の日数が出て、AI が期間を分けるか、短い期間で答える

<!-- prose walkthroughs[W2].cases[1].result -->
上限は 1 回ごとなので 1 年分が読め、そのぶんの行が消せない台帳に残る（IMP-01）

<!-- prose walkthroughs[W2].cases[2].result -->
台帳の行は 31 日分で済む

<!-- prose walkthroughs[W2].exceptions[0].text -->
説明用の値。実際の 1 年分のウィンドウの記録の件数は数えていない

<!-- prose model.caption -->
AI が記録を読む流れ

<!-- prose sections.makes.tldr -->
本人の PC で動く AI の衛星を作り、AI のアプリから承認された記録を読ませる。

<!-- prose sections.change.tldr -->
AI のアプリに AI の衛星を設定すると、AI が自分で記録を読んで答えるようになる。

<!-- prose sections.lost.tldr -->
この分析ではいまできる操作でできなくなるものを見つけていない。

<!-- prose sections.uses.tldr -->
Claude Desktop で QS-1 を選ぶと、1 年の場所の時間から答え、採点を残せる。

<!-- prose sections.watch.tldr -->
外部 AI に渡った記録は戻らない。ローカル AI の資格情報の設定先と、1 回の期間の上限に注意。

<!-- prose sections.findings.tldr -->
この分析で重大なものは見つけていない。携帯のアプリの時間の膨らみなど中くらいが 5 件。

<!-- prose sections.rest.tldr -->
携帯からの利用・配布物への同梱・採点を促す仕組みは作らない。MCP の部品（SDK）とツールの版の約束は AI に任せた。

<!-- prose features[connect].summary -->
本人の PC で動く MCP のプログラムを、AI のアプリが起動する

<!-- prose features[connect].tldr -->
AI のアプリが起動する別のプログラムで、衛星向けの API だけを読む。

<!-- prose points[connect.1].text -->
AI のアプリの設定に起動のしかた（serve --server <本体の接続先>）を書くと、AI の衛星 ashiato-ai は AI のアプリが起動する MCP のプログラムになる。最初に確かめる相手は Claude Desktop（本体と同じ自宅の PC）。

<!-- prose points[connect.2].text -->
本体へのリクエストは衛星向けの API の 4 つ（me・records・stay-places・place-periods）だけ。承認・「出さない」の印・欄の抜き取り・読み出しの台帳は本体の側で通り、AI の衛星は当て直さない。

<!-- prose points[connect.3].text -->
本体に足すのは内部の API GET /question-set だけ。衛星向けの契約 v1（版 1.3）と最初から登録された 2 つの AI の衛星は変えず、本体に MCP がある前提の正典の注記だけを直す。

<!-- prose points[connect.4].text -->
接続先が loopback 以外で http: なら起動しない（PC の収集アプリと同じ決まり）。別の PC から使うときは私設網の https の接続先を書く。

<!-- prose points[connect.5].text -->
携帯の AI のアプリからは使えない。携帯やクラウドのコネクタは提供元のクラウドから接続するので、本体を公開されたインターネットに出さない制約と合わない。

<!-- prose points[connect.6].text -->
AI の衛星は公開の配布物にもインストーラにも入れない。本人の PC には確認バッチ（作ったものを本人がまとめて確かめる回）の準備で組んだ実行ファイルを手で置く。

<!-- prose features[cred].summary -->
資格情報は Windows の資格情報マネージャに置き、設定ファイルに書かない

<!-- prose features[cred].tldr -->
資格情報はコマンドで資格情報マネージャに入れ、AI のアプリの設定には書かない。

<!-- prose points[cred.1].text -->
ashiato-ai credential set が標準入力から値を受け、資格情報マネージャの ashiato-ai/<名前> に入れる。名前は --credential-name で付け（英小文字・数字・- の 1〜32 文字、既定 default）、ほかの名前は断る。credential clear で消せる。

<!-- prose points[cred.2].text -->
serve は引数・環境変数の資格情報を受け取らない。Windows でない機械（開発と試験）では 0600 のファイルに置き、それより広く読めるファイルなら止まる。

<!-- prose points[cred.4].text -->
名前は置き場を分けるだけで、外部 AI として読むかローカル AI として読むかは決めない。役は入れた資格情報で決まる。同じ PC で 2 つの AI のアプリを使うなら、アプリごとに別の名前で資格情報を入れ、起動の引数に --credential-name を書く。

<!-- prose points[cred.3].text -->
防ぐのは、設定ファイルに平文の写しが残ることまで。同じ Windows の利用者で動くプログラムは資格情報マネージャを読める。Claude Desktop が起動した AI の衛星から読めるかは確かめておらず、確認バッチで確かめる。

<!-- prose features[role].summary -->
どちらとして読むかは、設定した資格情報だけで決まる

<!-- prose features[role].tldr -->
役は入れた資格情報で決まり、どちらとして読んでいるかを応答に出す。取り違えても止めない。

<!-- prose points[role.1].text -->
起動時に、読んだ資格情報（--credential-name の名前、既定 default）で me を呼び、外部 AI の衛星なら外部 AI、ローカル AI の衛星ならローカル AI として読む。起動の引数で役は指定できない（--as は知らない引数として止まる）。どちらとして読んでいるかは、ツールの応答の as と whoami に出る。

<!-- prose points[role.2].text -->
me が返す衛星が AI でない（読書ログなど）・資格情報が取り消されている・本体に届かないときは、記録を 1 件も読まずに止まり、どの衛星の資格情報だったかなどの理由を出す。途中で取り消されたら、以後のツールはエラーになる。

<!-- prose points[role.3].text -->
ローカル AI の資格情報を外部の AI のアプリ（Claude Desktop など）に設定すると、AI の衛星はローカル AI として読み、ローカル AI にだけ承認した種類（主観・写真など）がそのアプリの提供元へ渡る。AI の衛星は止めず、応答の as に local と出すだけ。渡った記録は戻らない。AI の衛星からは、AI のアプリのモデルがどこで動くかを確かめられない。

<!-- prose features[approvals].summary -->
最初の承認のまま。外部 AI は 8 種類、ローカル AI は 15 種類

<!-- prose features[approvals].tldr -->
最初の承認は変えない。外部 AI には位置・滞在・アプリ・閲覧・稼働状況などの 8 種類が渡る。

<!-- prose points[approvals.1].text -->
外部 AI は 位置・滞在・場所・アプリの利用・ウィンドウ・閲覧履歴・健康・稼働状況 の 8 種類、ローカル AI はそれに主観・写真などを足した 15 種類を、最初から読める。人物はどちらも読めない。

<!-- prose points[approvals.2].text -->
外部 AI のツールが読んだ記録は、AI の会話として提供元（例: Anthropic）に送られ、承認を取り消しても戻らない。送られるのは、本人が問いを投げて AI がツールを呼んだ期間の分。

<!-- prose points[approvals.3].text -->
稼働状況には、携帯で健康データのどの項目（睡眠・心拍など）をいつ許したかの記録が入り、外部 AI に渡る。種類「健康」は今は記録が無いが、睡眠などの取り込みが入ると改めて問われずに渡る。

<!-- prose points[approvals.4].text -->
「出さない」の印を付けた記録と、本人が消した滞在は、外部 AI にもローカル AI にも渡らない。導いた結果も材料の種類の片方だけの承認では返らない。

<!-- prose points[approvals.5].text -->
place_periods は期間を指定せず、記録を始めてからの場所ごとの最初と最後の日と合計の時間を 1 回で返す。外部 AI には全期間の場所の要約が渡る。

<!-- prose features[tools].summary -->
API を写すツールと、まとめてから渡すツールの 2 層

<!-- prose features[tools].tldr -->
記録をそのまま読むツールと、場所・アプリ・サイト・1 日をまとめて渡すツールを出す。

<!-- prose points[tools.1].text -->
写すツールは whoami・read_records・stay_places・place_periods。まとめるツールは place_time（場所ごとの時間）・phone_app_time・pc_app_time・site_visits・day（1 日の様子）。どの応答も外部 AI とローカル AI のどちらとして読んだかを持つ。

<!-- prose points[tools.2].text -->
承認されていない種類は件数なしで「この AI に承認されていない」と返す。まとめるツールは承認されていない材料を除いてまとめ、そう書く。

<!-- prose points[tools.3].text -->
上限を越える期間は本体に聞かずに断る。位置・ウィンドウ・閲覧履歴・アプリの利用・検索と視聴は 7 日、アプリとサイトのまとめは 31 日まで。「この 1 年でいちばん使ったアプリ」は 1 回では読めない。

<!-- prose points[tools.4].text -->
滞在は期間の始まりの 7 日前から読み、期間に重なる部分を数える。7 日以上前から続く滞在は数えず、応答にそう書く。場所ごとの時間は本体が位置から作った滞在だけを数え、書庫から取り込んだタイムラインの訪問は数えない。

<!-- prose points[tools.5].text -->
PC のアプリの時間は前景の記録から次の前景・離席などの記録までで、1 区間は 60 分で切る。記録は PC を見分けないので、2 台の PC の記録も 1 本の並びとして数え、応答にそう書く。

<!-- prose points[tools.6].text -->
1 回の応答は 200 件まで。続きのトークンで返し、続きのたびに本体へ聞き直す（記録を呼び出しをまたいで持たない。承認を取り消した後の続きは記録を返さない）。滞在と場所の結果も使い回さない。

<!-- prose points[tools.7].text -->
期間は日本時間の日（YYYY-MM-DD）か、オフセット付きの時刻で渡す。まとめるツールは位置の記録を読まない。

<!-- prose points[tools.8].text -->
携帯のアプリの時間の材料は、実物では年・月・週・日の 4 粒度と育ち途中の箱を積んでいて、仕様はどれを数えるかを決めていない。このままでは時間が何倍にもなる。

<!-- prose features[log].summary -->
ツールの呼び出しを、中身なしで PC の追記のみのログに残す

<!-- prose features[log].tldr -->
ツールを呼ぶたびに、何を読んで何件返したかを PC のログに 1 行残す。記録の中身は残さない。

<!-- prose points[log.1].text -->
calls.jsonl（Windows は %USERPROFILE%\ashiato-ai。AppData の外）に、時刻・役・ツール・引数・本体へのリクエスト・返した件数・結果を 1 行足してから AI に返す。続きの呼び出しの行は、元の引数と何件目からも持つ。記録の中身・場所の名前・まとめた値は書かない。

<!-- prose points[log.2].text -->
ログに書けない（ディスクが一杯・書き込めない）ときは、ツールのエラーにして記録を返さない。採点のツールの答えの文はログに書かない。

<!-- prose features[qs].summary -->
10 問をプロンプトで出し、(a) は本体が判定し、(b) の採点は手元に残す

<!-- prose features[qs].tldr -->
10 問は AI のアプリから選んで投げ、揃っているかはスクリプトで見て、採点は PC のファイルに残す。

<!-- prose points[qs.1].text -->
AI の衛星は QS-1〜QS-10 を MCP のプロンプトとして出す。本人は AI のアプリで選ぶだけ。採点は record_rating で ratings.jsonl に 1 行残し、AI が自分で点を付けないと説明に書く。

<!-- prose points[qs.2].text -->
tools/question-set.sh を開発の PC で走らせ、画面のパスワードでログインすると、問いごとに「揃っている」か「不足: <種類>」と、外部 AI・ローカル AI の承認の無い種類が並ぶ。

<!-- prose points[qs.3].text -->
GET /question-set は画面のログインだけで通り、衛星の資格情報と API キーは断る。本文は種類ごとの真偽だけで、件数と時刻を持たない。読むと読み出しの記録に残る。

<!-- prose points[qs.4].text -->
「揃っている」は、その種類の記録が直近 365 日に 1 件でもあること。365 日より前の記録と消した記録は数えない。量が薄くても揃っているとみなす。

<!-- prose points[qs.5].text -->
採点と AI の答えは本人の PC のファイルにだけ残り、repo・GitHub・本体には置かない。6 か月ごとに採点を促す仕組みは作らない。

<!-- prose impact.scenarios[S2].result -->
AI は 1 回では 1 年分を読めず、31 日ずつ呼ぶか、短い期間で答える

<!-- prose impact.scenarios[S2].lost -->
1 回で 1 年分を読むこと。分けて呼ぶと、そのぶん台帳に行が積まれる

<!-- prose impact.scenarios[S3].result -->
ツールが「手元のログに書けない」のエラーを返し、AI は記録なしで答える

<!-- prose impact.scenarios[S3].lost -->
空きを作るまで AI が記録を読めない

<!-- prose impact.scenarios[S4].result -->
読めれば動く。読めない環境なら止まり、ほかの渡し方は無い（確かめていない）

<!-- prose impact.scenarios[S4].lost -->
読めない環境では AI の衛星を使えない

<!-- prose impact.scenarios[S5].result -->
場所は答えるが、気持ちは「承認されていない」で読めない

<!-- prose impact.scenarios[S5].lost -->
外部 AI で気持ちまで答えること

<!-- prose impact.rules[R1].legit -->
この分析では見つけていない。PC の収集アプリが同じ決まりで、本体は私設網の https で届く前提

<!-- prose impact.rules[R2].legit -->
この分析では見つけていない。AI の衛星用の資格情報なら、外部 AI でもローカル AI でも止めない（取り違えも止めない）

<!-- prose impact.rules[R3].legit -->
「この 1 年でいちばん使ったアプリ」を 1 回で読むこと。AI が期間を分けて呼べば読めるが、そのぶん台帳に積む

<!-- prose impact.rules[R4].legit -->
ディスクが一杯・フォルダを書き込めないとき、AI が答えられない

<!-- prose impact.rules[R5].legit -->
AI のアプリが起動した AI の衛星から資格情報マネージャを読めない環境では止まる。仕様はほかの渡し方を定めていない（読めるかは確かめていない）

<!-- prose impact.rules[R6].legit -->
外部 AI に気持ちの問いを投げても、主観は読めない（10 問のどれも主観を要する）

<!-- prose impact.rules[R7].legit -->
この分析では見つけていない。スクリプトは画面のパスワードでログインする

<!-- prose impact.rules[R8].legit -->
この分析では見つけていない

<!-- prose impact.rules[R9].legit -->
この分析では見つけていない

<!-- prose impact.rules[R10].legit -->
この分析では見つけていない。読みに要るエンドポイントは衛星向けの API に揃っている

<!-- prose impact.rules[R11].legit -->
この分析では見つけていない

<!-- prose impact.findings[IMP-01].title -->
期間の上限は 1 回ごとで、分けて呼ぶと台帳に積み上がる

<!-- prose impact.findings[IMP-01].text -->
上限は 1 回の呼び出しに当たり、回数は数えない。31 日ずつ 12 回呼べば 1 年分を読め、その件数だけ消せない台帳に残る。stay-places はページの最後の滞在までの材料をページごとに足すので、1 年の place_time 1 回で 8,000 行を越えうる。 続きのたびに本体のページを読み直すので、1,000 件を 200 件ずつ 5 回で受け取ると、台帳の記録の行は最大で 3,000 行になる。

<!-- prose impact.findings[IMP-02].title -->
採点の記録は PC にだけあり、PC を失うと 6 か月ごとに比べる材料も失う

<!-- prose impact.findings[IMP-02].text -->
ratings.jsonl と calls.jsonl は本人の PC にだけ置き、本体にも本体のバックアップにも入らない。PC を作り直す・別の PC に移ると、前の回の採点が残らず、6 か月ごとに比べられない。

<!-- prose impact.findings[IMP-03].title -->
1 年より前に登録したきりの場所は、(a) で「不足: place」になる

<!-- prose impact.findings[IMP-03].text -->
場所の記録の出来事の時刻は場所を書いた時刻。直近 365 日に場所を登録・書き直していないと、場所があっても QS-1・QS-3・QS-4 が「不足: place」と出て、収集の不足に見える。

<!-- prose impact.findings[IMP-04].title -->
外部 AI の承認の列には、10 問のどれにも subjective が並ぶ

<!-- prose impact.findings[IMP-04].text -->
最初の承認のままなら、(a) の表は 10 問すべてで「承認なし: 外部 AI=subjective」を出す。本人が意図した状態でも毎回出る。

<!-- prose impact.findings[IMP-05].title -->
携帯のアプリの時間が、粒度と育ち途中の箱を重ねて足し、何倍にもなる

<!-- prose impact.findings[IMP-05].text -->
c01-app-usage-rollup は年・月・週・日の 4 粒度の箱を同じ論理ソースに積み、育ち途中の日の箱も別の 1 件として積む。仕様は粒度も育ち途中の箱も絞らないので、phone_app_time と day の携帯のアプリの時間が実際の何倍にもなり、AI はその数字のまま答える。

<!-- prose impact.findings[IMP-06].title -->
(a) の「揃っている」は、AI が実際に読める範囲より広い

<!-- prose impact.findings[IMP-06].text -->
(a) は種類の論理ソースのどれかに記録があれば真。「出さない」の印の記録、タイムラインの訪問だけの stay、1 回ごとの利用だけの app-usage でも真になるが、まとめるツールはそれを使わない。表が両方真でも AI は答えられず、原因が「渡し方」に見える。

<!-- prose impact.findings[IMP-07].title -->
QS-2・QS-6・QS-9 は、この Story の後も「不足」と出る

<!-- prose impact.findings[IMP-07].text -->
health と person には記録を入れる論理ソースがまだ無い（健康の取り込みは ST34）。AI を繋いでも 10 問のうち 3 問は要るデータが揃わず、(a) は収集の不足と出る。

<!-- prose impact.scope.covers[0].text -->
本人の PC で AI のアプリが起動する AI の衛星と、それが読む衛星向けの API の 4 つのエンドポイント

<!-- prose impact.scope.covers[1].text -->
10 問の (a) を返す本体の内部の API とスクリプト

<!-- prose impact.scope.preconditions[0].text -->
AI のアプリが手元のプログラムを MCP として起動できる（Claude Desktop は公式文書で確かめた）

<!-- prose impact.scope.preconditions[1].text -->
外部 AI かローカル AI かは、設定した資格情報が me で返す衛星だけで決まる。起動の引数では指定しない

<!-- prose impact.scope.preconditions[2].text -->
接続先は loopback か https のときだけ

<!-- prose impact.scope.preconditions[3].text -->
AI に返るのは承認された種類で「出さない」の印の無い記録だけ。最初の承認は 1 回だけ入る

<!-- prose impact.scope.preconditions[4].text -->
まとめるツールは本体が位置から作った滞在だけを数え、期間の始まりより 7 日以上前から続く滞在は数えない

<!-- prose impact.scope.preconditions[5].text -->
1 回の応答は 200 件まで。続きのトークンはプロセスが動いている間だけ

<!-- prose impact.scope.preconditions[6].text -->
資格情報は保管場所からだけ読み、Windows でない機械では 0600 のファイルだけ

<!-- prose impact.scope.preconditions[7].text -->
ログと採点は追記だけ。採点の答えの文はログに書かない

<!-- prose impact.scope.preconditions[8].text -->
最初から登録されているのは外部 AI とローカル AI の 2 つだけ

<!-- prose impact.scope.preconditions[9].text -->
AI の衛星が本体へ出すリクエストは衛星向けの API の 4 つのエンドポイントだけ

<!-- prose impact.scope.preconditions[10].text -->
GET /question-set は画面のログインのときだけ通り、本文は種類ごとの真偽だけ

<!-- prose impact.scope.excludes[0].text -->
携帯の AI のアプリ・クラウドのコネクタから使うこと

<!-- prose impact.scope.excludes[1].text -->
AI のアプリのモデルがどこで動くかを確かめること（ローカル AI の資格情報を外部の AI のアプリに設定しても止めない）

<!-- prose impact.scope.residual[0].text -->
外部 AI に渡った記録は戻らない

<!-- prose impact.scope.residual[1].text -->
分けて呼べば上限を越えた分も台帳に積む（IMP-01）

<!-- prose impact.scope.residual[2].text -->
採点は PC を失うと戻らない（IMP-02）

