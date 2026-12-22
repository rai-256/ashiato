# CH53 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
携帯と PC に届いた Discord・LINE・X のメッセージが、自動で記録に残る。本人が承認すれば、AI などの衛星が「あの時、誰と何を話してたか」を記録から読める。

<!-- prose impact.overview -->
携帯と PC の通知に出た Discord・LINE・X の文字が、自動で記録に残るようになる。PC で読めると確かめたのは Discord のチャンネルの通知だけで、PC の LINE は取れない見込み、ほかの組は未確認。通知に出ない発言と過去の分は入らない。本人が「会話」を承認した衛星だけが読め、承認すると相手の発言も渡る。今できている操作で、できなくなるものはこの分析では見つけていない。

<!-- prose impact.problem -->
本人が AI に「あの時、誰と何を話してた？」と聞いても、会話の記録が 1 件も無いので答えられない。通知センターから消えた通知は後から読めず、受信を始めるまでの相手の発言は残らない。

<!-- prose uses[U1].title -->
待ち合わせの約束を思い出す

<!-- prose uses[U1].trigger -->
週末の夜、先月の旅行の集合場所を誰とどう決めたかを思い出せない。Discord を遡るのは手間がかかる。

<!-- prose uses[U1].outcome -->
だれと、いつ、何を決めたかが分かる。自分の返事は、続きの change まで入っていないことが多い

<!-- prose uses[U1].without -->
会話の記録が無いので、AI は答えられず、自分でアプリを遡ることになる

<!-- prose uses[U1].steps[0].do -->
先に、携帯で通知へのアクセスを 1 度許可しておく

<!-- prose uses[U1].steps[0].see -->
以後は操作なしで、届いた発言が残る

<!-- prose uses[U1].steps[1].do -->
設定画面で、使う衛星の「会話」を承認する

<!-- prose uses[U1].steps[1].see -->
「相手の発言も含みます。今後入る通話の記録も、この種類に含まれます」の説明

<!-- prose uses[U1].steps[2].do -->
その衛星で、旅行の前の日の「会話」を読む（AI の衛星が入れば、言葉で聞く）

<!-- prose uses[U1].steps[2].see -->
発言者「A」・会話の名前「旅行」・本文「10 時に駅で」・時刻

<!-- prose walkthroughs[W1].title -->
同じ会話が、携帯と PC でどう残るか

<!-- prose walkthroughs[W1].scene -->
本人が夜に PC で Discord を開いたまま、友人 A と旅行の相談をしている。後で AI に内容を聞きたい。

<!-- prose walkthroughs[W1].why -->
残すのは通知に出た文字だけで、アプリの中の会話は読まない。携帯と PC は別のソースとして全部残し、まとめるのは読むときにするため。

<!-- prose walkthroughs[W1].figure.caption -->
届き方ごとに残るもの

<!-- prose walkthroughs[W1].cases[0].result -->
発言が残り、承認した衛星が読める

<!-- prose walkthroughs[W1].cases[1].result -->
続きの change までは 2 件に見える

<!-- prose walkthroughs[W1].cases[2].result -->
通知に出ないので残らない

<!-- prose walkthroughs[W1].exceptions[0].text -->
説明用の値。開いている会話の通知が出ないことは、実機では確かめていない

<!-- prose walkthroughs[W2].title -->
携帯の許可を後回しにしたとき

<!-- prose walkthroughs[W2].scene -->
本人が携帯の収集アプリを更新し、説明で「あとで」を選んだまま使い続ける。

<!-- prose walkthroughs[W2].why -->
許可が抜けたことに気づけるように、読めない状態の生存信号を生きていた時刻に数えない。使わないと決めた場合との区別は無い。

<!-- prose walkthroughs[W2].figure.caption -->
許可しない間に起きること

<!-- prose walkthroughs[W2].cases[0].result -->
「携帯のメッセージの通知」が途切れの一覧に残り続ける

<!-- prose walkthroughs[W2].cases[1].result -->
読めるようになり、一覧から消える

<!-- prose walkthroughs[W2].exceptions[0].text -->
位置やアプリ利用など、ほかの収集は続く

<!-- prose model.caption -->
この change が一周させるもの

<!-- prose sections.makes.tldr -->
携帯と PC の通知に出た Discord・LINE・X の文字を、自動で「会話」として残す。

<!-- prose sections.change.tldr -->
許可を 1 度すると会話がたまり始め、承認の画面に「会話」が増える。

<!-- prose sections.lost.tldr -->
今できている操作で、できなくなるものはこの分析では見つけていない。

<!-- prose sections.uses.tldr -->
数週間前の約束の中身を、AI の衛星から聞き出す材料がそろう。

<!-- prose sections.watch.tldr -->
通知に出ない発言は入らない。相手が取り消した発言と、認証番号の通知は残る。

<!-- prose sections.findings.tldr -->
PC の収集アプリから読めなければ、実装の最初に止めて聞く。ほかに中 4 件・小 1 件。

<!-- prose sections.rest.tldr -->
過去の分・自分の発言・同じ発言のまとめは作らない。続きの change に送る。

<!-- prose features[phone].summary -->
許可を 1 度すれば、通知に出た発言が 1 件ずつ残る

<!-- prose features[phone].tldr -->
通知へのアクセスを 1 度許可すると、以後は操作なしで発言が 1 件ずつ残る。

<!-- prose points[phone.1].text -->
会話の形の通知は発言 1 件を 1 件の記録にし、発言者・会話の名前・本文・発言の時刻を分けて持つ。

<!-- prose points[phone.2].text -->
収集のサービスが止まっている間に届いた通知も端末の中に書き、動き出したときに送る。

<!-- prose points[phone.3].text -->
自動の説明は 1 度だけ。許可が無い間は、常駐の通知の「メッセージの保存を許可」から同じ説明を開ける。

<!-- prose points[phone.4].text -->
会話の形でない通知は、通知 1 件を 1 件の記録にする。時刻は通知が出た時刻になる。

<!-- prose points[phone.5].text -->
通知に出ない発言は入らない。通知を切った会話、開いて読んでいる会話、自分が別の端末で送った発言がこれに当たる。過去の分と自分の発言は、書き出しファイルを読む続きの change で足す。

<!-- prose features[pc].summary -->
通知センターに残っている間に読み、1 件ずつ残す

<!-- prose features[pc].tldr -->
PC の収集アプリが通知センターを数秒おきに見て、新しい通知を 1 件ずつ残す。

<!-- prose points[pc.1].text -->
Discord のチャンネルの通知は、題名を発言者と会話の名前に分ける。分けられない通知は題名のまま残す。

<!-- prose points[pc.2].text -->
5 秒ごとに変化を確かめ、変化が無くても 60 秒ごとに読む。CPU の増分が 1 コアの 1% を超えたら、間隔を 10 秒に延ばす。

<!-- prose points[pc.3].text -->
時刻は Windows が通知を受け取った時刻で、発言の時刻ではない。記録にもそう分かる欄を持つ。

<!-- prose points[pc.4].text -->
読む前に消えた通知は残らない。Windows の LINE は、LINE の通知の設定が「Windows」でないと通知センターに残らず、本人の PC では取れない見込み。

<!-- prose features[target].summary -->
3 サービスの通知は全部残し、ほかの通知はどこにも残さない

<!-- prose features[target].tldr -->
Discord・LINE・X の通知は全部残し、ほかの通知は件数も残さない。

<!-- prose points[target.1].text -->
対象は 3 つのアプリと、ブラウザの通知のうち差出人のサイトが `discord.com`・`x.com`・`twitter.com`・`line.me`（下位ドメインを含む）と分かるもの。

<!-- prose points[target.2].text -->
対象の外の通知は題名・本文・アプリの名前・件数のどれも、記録・ログ・生存信号に残さない。

<!-- prose points[target.3].text -->
差出人のサイトが分からないブラウザの通知は残さない。本文にサイトの名前があるだけでは対象にしない。

<!-- prose points[target.4].text -->
Discord や LINE に届いた認証番号・公式アカウントの通知・着信・いいねも残る。「違う」「分からない」の印が付き、読む側が分けられる。

<!-- prose features[dup].summary -->
読み直しても増えず、連投は件数のまま残る

<!-- prose features[dup].tldr -->
同じ通知を何度読んでも 1 件。同じ文の連投は件数のまま残る。

<!-- prose points[dup.1].text -->
読んだ控えが失われても、サーバが同じ記録と見分けるので増えない。

<!-- prose points[dup.2].text -->
時刻・発言者・本文が同じ連投は、何件目かを区別して件数だけ残す。

<!-- prose points[dup.3].text -->
相手が取り消した・編集した発言も消えない。編集後の文が通知で届けば、別の記録になる。

<!-- prose points[dup.4].text -->
携帯と PC の両方に出た発言は、この change では 2 件に見える。1 件に見せるのは続きの change。

<!-- prose features[exclude].summary -->
除外に当たる通知は本文を残さず、件数だけ残す

<!-- prose features[exclude].tldr -->
PC で除外に登録したアプリや題名に当たる通知は、件数だけを残す。

<!-- prose points[exclude.1].text -->
アプリの登録は通知を出したアプリと、題名の登録は通知の題名と、URL の登録は差出人のサイトと照らし合わせる。本文とは照らし合わせない。

<!-- prose points[exclude.2].text -->
登録を足しても、保存済みの記録は消えない。登録を外すと、通知センターに残っている分は保存される。

<!-- prose points[exclude.3].text -->
登録のファイルが壊れている間は 1 件も保存せず、読めない状態として報告する。

<!-- prose points[exclude.4].text -->
携帯に除外の設定は無く、同じ会話は携帯の通知から残る。サーバの名前で登録しても、題名にその名前が無い通知には当たらない。

<!-- prose features[health].summary -->
読めない理由を報告し、読めなかった期間を記録に残す

<!-- prose features[health].tldr -->
許可が無い・読めない状態は途切れとして知らされ、読めなかった期間も残る。

<!-- prose points[health.1].text -->
許可の有無だけでなく、実際に読めたかで報告する。PC は一覧がずっと空なら、自分の通知を音も表示も無しで出して、見えるかを確かめる。

<!-- prose points[health.2].text -->
途切れの判定には、記録の件数ではなく生存信号でも生きていると数える今の規則を使う。

<!-- prose points[health.3].text -->
収集が止まっていた期間と、通知の一覧が上限まで溜まって古い分が押し出されたかもしれない期間を残す。会話の中身は持たない。

<!-- prose points[health.4].text -->
取りこぼした期間は稼働状況の画面には出ない。PC を毎晩切るだけでも残る期間なので、日の状態を変えない。

<!-- prose features[share].summary -->
「会話」を承認した衛星にだけ渡り、相手の発言も含む

<!-- prose features[share].tldr -->
本人が「会話」を承認した衛星にだけ渡る。承認すると相手の発言も渡る。

<!-- prose points[share.1].text -->
種類は 17 から 18 になる。既にある種類の名前と承認の状態は変わらない。携帯と PC のメッセージはどちらも「会話」に入る。

<!-- prose points[share.2].text -->
承認の画面に「相手の発言も含みます。今後入る通話の記録も、この種類に含まれます」と出す。

<!-- prose points[share.3].text -->
承認を取り消しても、それまでに衛星へ渡った発言は戻らない。

<!-- prose points[share.4].text -->
消した滞在の時間の発言は、座標や地図の URL を含む本文だけが除かれ、ほかの本文は渡る。

<!-- prose points[share.5].text -->
会話の記録を 1 件ずつ消す操作は作らない。「衛星に出さない」の印は API で 1 件ずつ付けられるが、付ける画面は無い（IMP-03）。

<!-- prose impact.scenarios[S1].result -->
対象と確かめられないので、件数も残さずに捨てる

<!-- prose impact.scenarios[S1].lost -->
その会話の PC 側の記録

<!-- prose impact.scenarios[S2].result -->
本文は残らず、件数だけが残る

<!-- prose impact.scenarios[S2].lost -->
そのチャンネルの発言（携帯の通知に出れば、そちらには残る）

<!-- prose impact.scenarios[S3].result -->
始めた日の 0 時から 18 時間を超えると、「携帯のメッセージの通知」が途切れとして知らされ、許可するまで一覧と画面の帯に残る

<!-- prose impact.scenarios[S3].lost -->
途切れの知らせが空の状態（本当の途切れの見分けやすさ）

<!-- prose impact.rules[R1].legit -->
差出人のサイトが分からないブラウザの Discord・X の通知も残らない。件数も無いので、後から気づく材料は残らない

<!-- prose impact.rules[R2].legit -->
題名の一部で登録した語が、残したかった会話の題名にも当たると、その本文は残らない。携帯の通知には効かないので、除外した会話も携帯の側には残る（IMP-06）

<!-- prose impact.rules[R3].legit -->
直すまでの全部の会話が止まる。理由は生存信号に載り、残っている通知は直した後に読まれる

<!-- prose impact.rules[R4].legit -->
許可しないと決めた本人にも、途切れの知らせが出続ける

<!-- prose impact.rules[R5].legit -->
稼働状況の画面だけでは、取りこぼした期間があったことが分からない（記録には残る）

<!-- prose impact.rules[R6].legit -->
承認する操作を画面で 1 度すれば読める

<!-- prose impact.rules[R7].legit -->
座標でない本文は渡るので、会話の側の利用は止めない。場所を言葉で書いた発言は残る（IMP-05）

<!-- prose impact.rules[R8].legit -->
連投は件数のまま残す。携帯では、会話の識別子の無い 2 つの会話で、同じ人の同じ文が同じミリ秒に届くと 1 件になる

<!-- prose impact.rules[R9].legit -->
止める側の規則ではなく、正当な利用を止める場面は見つけていない

<!-- prose impact.findings[IMP-01].title -->
PC の収集アプリ自身から通知を読めるかは、まだ分からない

<!-- prose impact.findings[IMP-01].text -->
本人の PC で読めたのは PowerShell からで、収集アプリの実行ファイルでは試していない。空の一覧しか返らなければ、PC の側を作る前に止めて、方法か範囲を本人に聞く。

<!-- prose impact.findings[IMP-02].title -->
許可しないと決めても、途切れの知らせが出続ける

<!-- prose impact.findings[IMP-02].text -->
新しいソースは既定で途切れの判定の対象になり、許可が無いことを伝える生存信号でも収集が始まったと数える。許可しない間は、途切れの一覧と画面の帯に残る。音が鳴るのは最初の 1 回。

<!-- prose impact.findings[IMP-03].title -->
会話の 1 件を消す操作も、「衛星に出さない」を付ける画面も無い

<!-- prose impact.findings[IMP-03].text -->
この印を付けるボタンは 1 日の画面の記録に付く。会話は 1 日の画面に並ばないので、記録の識別子も画面から分からない。API を直に呼ぶことになる。本体から 1 件だけ消す操作も無い。

<!-- prose impact.findings[IMP-04].title -->
PC がサーバへ送れないとき、知らせが二重に出る

<!-- prose impact.findings[IMP-04].text -->
PC の収集アプリは、自分が送る 2 つのソースの「送れていない」を途切れの通知から外している。この一覧に「PC のメッセージの通知」を足す作業が、仕様にも tasks にも無い。

<!-- prose impact.findings[IMP-06].title -->
PC で除外した会話が、携帯の通知から残って渡りうる

<!-- prose impact.findings[IMP-06].text -->
除外の登録は携帯の通知に効かない。PC で除外した相手の発言も携帯の通知に出れば残り、「会話」を承認した衛星に渡る。

<!-- prose impact.findings[IMP-05].title -->
消した滞在の場所が、発言の言葉から衛星に伝わりうる

<!-- prose impact.findings[IMP-05].text -->
滞在を消しても、除くのは座標や地図の URL を含む本文だけ。「今、駅前のカフェにいる」のような発言は、「会話」を承認した衛星に渡る。

<!-- prose impact.scope.covers[0].text -->
携帯と PC の通知に出た、Discord・LINE・X の文字

<!-- prose impact.scope.preconditions[0].text -->
携帯は通知へのアクセスの許可があり、OS が通知を渡している間だけ読める

<!-- prose impact.scope.preconditions[1].text -->
PC は収集アプリが動き、Windows が読み取りを許している間だけ読める。読む前に消えた通知は入らない

<!-- prose impact.scope.preconditions[2].text -->
残すのは対象の 3 サービスと分かる通知に限る

<!-- prose impact.scope.preconditions[3].text -->
読み直しで増やさないのは同じ通知・同じ発言だけ。連投と編集後の文は別の記録

<!-- prose impact.scope.preconditions[4].text -->
渡るのは「会話」を承認した衛星だけ。最初の承認に「会話」は入らない

<!-- prose impact.scope.preconditions[5].text -->
消した滞在の時間に除くのは、座標を含む値だけ

<!-- prose impact.scope.excludes[0].text -->
PC の除外の登録は、携帯の通知には効かない

<!-- prose impact.scope.excludes[1].text -->
除外の件数だけの記録はアプリや相手の名前を持たない。プロファイルの登録は通知と照らし合わせない

<!-- prose impact.scope.excludes[2].text -->
一覧があふれた判定は、PC ではブラウザを除く。取りこぼした期間は始まり・終わり・理由だけを持つ

<!-- prose impact.scope.excludes[3].text -->
取りこぼした期間は稼働状況の記録ありにも日の状態にも数えない（日の状態に効くのはアプリ利用の分に限る）

<!-- prose impact.scope.residual[0].text -->
PC で確かめたのは Discord のアプリのチャンネルの通知だけ。PC の LINE は取れない見込みで、PC の X・ブラウザの Discord と X・Discord の DM は未確認

<!-- prose impact.scope.residual[1].text -->
携帯の 3 アプリの通知が会話の形かは未確認。形が違えば、発言者や会話の名前が分かれない記録になる

<!-- prose impact.scope.residual[2].text -->
相手が表示名を変えると、その時に通知の一覧に残っている発言がもう 1 度記録になる

