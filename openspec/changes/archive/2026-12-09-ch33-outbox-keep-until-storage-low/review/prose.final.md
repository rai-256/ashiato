# CH33 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
携帯がサーバに送れない記録を、日数が経っても捨てずに持ち続ける。送れない状態が 1 日を過ぎたら毎日知らせるので、本人は数日のうちに気づいて直せる。捨てるのは、端末の空きが本当に足りないときの要る分だけ。

<!-- prose impact.overview -->
携帯がサーバに送れない記録を、日数が経っても捨てずに持つようになる。送れない状態が 24 時間を超えると毎日 8〜21 時に知らせる。捨てるのは、端末の空きが下限を切り、捨てれば戻るときの不足分だけ。代わりに「あと N 日で捨てます」の予告は無くなり、未送信が端末の空きを長く使いうる（この分析で見つけた範囲）。

<!-- prose impact.problem -->
2026-11-23〜12-04 にサーバが約 11 日記録を受け取れなかったが、携帯は常駐の通知の文言に日数を出すだけで、本人は気づかなかった。気づくのが 90 日を過ぎれば記録は捨てられていた。

<!-- prose uses[U1].title -->
サーバの PC が止まっていたことに翌日気づく

<!-- prose uses[U1].trigger -->
サーバの PC が止まったが、本人は気づいていない（11 月 23 日〜12 月 4 日の約 11 日と同じ場面）。

<!-- prose uses[U1].outcome -->
11 日気づかないままにならず、翌日に直せる。直すのが遅れても、期限では 1 件も捨てられていない。

<!-- prose uses[U1].without -->
常駐の通知の文言に日数が出るだけで気づかず、90 日を過ぎた記録から捨てられる。

<!-- prose uses[U1].steps[0].do -->
ふだんどおり携帯を持ち歩く

<!-- prose uses[U1].steps[0].see -->
常駐の通知の文言は今のまま。1 日目は何も鳴らない

<!-- prose uses[U1].steps[1].do -->
翌日の 10 時ごろ

<!-- prose uses[U1].steps[1].see -->
「サーバに届いていません（1 日・N 件）」が音つきで出る

<!-- prose uses[U1].steps[2].do -->
サーバの PC を起動し直す

<!-- prose uses[U1].steps[2].see -->
次の送信の契機（5 分以内）で記録が届き、知らせが消える

<!-- prose walkthroughs[W1].title -->
空きが下限を切ったとき、どれだけ捨てるか

<!-- prose walkthroughs[W1].scene -->
128 GB の携帯（下限は約 2.6 GB）で空きが減った。本人は写真をたくさん撮っていて、サーバにもしばらく届いていない。

<!-- prose walkthroughs[W1].why -->
捨てるのは携帯のほかの機能を守るためで、捨てても空きが戻らないなら記録だけを失うから（Q4 の推奨）。

<!-- prose walkthroughs[W1].figure.caption -->
空きの下限が 2 GB のときの例（値は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
不足分 0.5 GB だけ、積んだ順の古い記録が捨てられ、破棄の報告と「N 件捨てました」が出る

<!-- prose walkthroughs[W1].cases[1].result -->
1 件も捨てない。空きは戻らないが、記録も失わない

<!-- prose walkthroughs[W1].cases[2].result -->
未送信が何 GB あっても捨てない

<!-- prose walkthroughs[W1].exceptions[0].text -->
説明用の値。実際の端末で空きを読む値と、カメラが保存に失敗し始める空きは Task 1 で実測する

<!-- prose walkthroughs[W2].title -->
断られ続ける記録があるとき、何が鳴るか

<!-- prose walkthroughs[W2].scene -->
サーバには届いているが、登録簿に無いソースの記録 3 件だけが 1 件ごとに断られ続けている。

<!-- prose walkthroughs[W2].why -->
最後に届いた時より前は数えないので、断られ続ける古い 1 件だけでは「届いていません」にならない（Q6 の推奨）。

<!-- prose walkthroughs[W2].figure.caption -->
地方時 10 時台の契機で出る知らせ

<!-- prose walkthroughs[W2].cases[0].result -->
「届いていません」は鳴らず、件数の知らせだけが 1 日 1 回出る

<!-- prose walkthroughs[W2].cases[1].result -->
「サーバに届いていません」が 1 日 1 回、音つきで出る

<!-- prose walkthroughs[W2].exceptions[0].text -->
2 つの知らせは同時には出ず、合わせて 1 日 1 回

<!-- prose model.caption -->
この change が変える流れ

<!-- prose sections.makes.tldr -->
携帯の未送信を期限で捨てず、空き不足のときだけ捨て、届かなければ毎日知らせる。

<!-- prose sections.change.tldr -->
90 日・2 GB の上限と「あと N 日で捨てます」が無くなり、毎日の知らせが加わる。

<!-- prose sections.lost.tldr -->
捨てる日の予告が無くなり、未送信が端末の空きを長く使いうる。

<!-- prose sections.uses.tldr -->
サーバの PC が止まっても、翌日の知らせで気づいて直せる。

<!-- prose sections.watch.tldr -->
断られ続ける記録だけなら「届いていません」は鳴らない。前の版に戻すと溜まりが捨てられる。

<!-- prose sections.findings.tldr -->
重大なものは見つけていない。中程度 4 件（戻したとき・通知を切ったとき・恒久的な拒否）。

<!-- prose sections.rest.tldr -->
サーバ側の知らせと PC は作らない。空きの読み方と下限の値は実測で決める。

<!-- prose features[keep].summary -->
経過日数では捨てない。空き不足のときだけ不足分を古い順に捨てる

<!-- prose features[keep].tldr -->
90 日の期限は無くなる。空きが下限を切り、捨てれば戻るときだけ不足分を捨てる。

<!-- prose points[keep.1].text -->
端末に積んでから何日経っても、経過を理由には捨てない。サーバに断られ続ける記録も同じ

<!-- prose points[keep.2].text -->
空き容量が下限を下回り、未送信が不足分以上あるときだけ、不足分を積んだ順の古いものから捨てる

<!-- prose points[keep.3].text -->
空きを占めているのが写真などで、未送信を全部捨てても下限に戻らないときは 1 件も捨てない

<!-- prose points[keep.4].text -->
空き容量を読めなかった回は 1 件も捨てない（次の 5 分後の契機でまた読む）

<!-- prose points[keep.5].text -->
空き容量は OS が消せるキャッシュも空きに数える読み方で読み、下限は全容量の 2 %。どちらも値を決める前にエミュレータで実測する

<!-- prose points[keep.6].text -->
写真・動画の原本、生存信号、破棄の報告、原本の欠けの報告は、未送信のバイトに数えず、この規則で捨てない

<!-- prose points[keep.7].text -->
溜まりは 90 日ぶんを超えうる。送る順は今のまま古い順なので、180 日ぶんでも新しい記録が 1 時間以内に届くかを実測する

<!-- prose features[notify].summary -->
届かない状態が 24 時間を超えたら、8〜21 時に 1 日 1 回音つきで知らせる

<!-- prose features[notify].tldr -->
届いていない時間が 24 時間を超えたら、閉じても毎日 8〜21 時に 1 回、音つきで知らせる。

<!-- prose points[notify.1].text -->
届いていない時間が 24 時間を超えると「サーバに届いていません」を日数と件数つきで、音の鳴る通知で出す

<!-- prose points[notify.2].text -->
出すのは地方時の 8 時〜21 時に 1 日 1 回。夜に条件を満たしたら翌朝 8 時台に出す。閉じても次の日にまた出る

<!-- prose points[notify.3].text -->
記録が 1 件でも受理されると知らせは消える

<!-- prose points[notify.4].text -->
最後に届いた時より前に積んだ記録は数えない。断られ続ける記録が古くても、ほかが届いていれば「届いていません」は鳴らず、「サーバが受け取らない記録が N 件あります」が出る

<!-- prose points[notify.5].text -->
溜まりを送り切る途中の、まだ一度も送っていない記録は「受け取らない記録」に数えない

<!-- prose points[notify.6].text -->
「サーバを更新してください」「サーバに断られています」「送り先に届きません」が出ている間は「サーバに届いていません」を出さない（同じ原因で 1 日に 2 回鳴らさない）

<!-- prose points[notify.7].text -->
常駐の通知の「未送信 N 日」は今のまま。時計の飛びや再起動の空白で日数が狂わない数え方も同じ

<!-- prose points[notify.8].text -->
通知の許可が無い・通知チャネルを切られている間は出したことにせず、戻ったら出す。前の版の「未送信の保持」の通知チャネルは更新後の起動で消える

<!-- prose features[space].summary -->
空きが下限の 2 倍を下回ると 1 回、捨てたらその日の件数を知らせる

<!-- prose features[space].tldr -->
「あと N 日で捨てます」は無くなり、空きが近づいたときと捨てたときの知らせに替わる。

<!-- prose points[space.1].text -->
未送信がある状態で空きが下限の 2 倍を下回ると「端末の空きが少なくなっています」を音つきで 1 回出す。2 倍以上に戻ってまた下回れば再び出す

<!-- prose points[space.2].text -->
空きが足りずに捨てたら「N 件捨てました」を出す。同じ日に続けて捨てると件数を合計し、音は最初の 1 回だけ

<!-- prose points[space.3].text -->
夜に条件を満たしたら翌朝 8 時台に出す。通知の許可が無い間は出したことにしない

<!-- prose features[originals].summary -->
記録が未送信に残る間は、原本の 7 日の打ち切りを数えない

<!-- prose features[originals].tldr -->
写真の記録が届くのが遅れても、原本は記録が届いた後に送られる。

<!-- prose points[originals.1].text -->
原本の送りが「記録が届いていない」で断られても、その写真の記録が未送信に残っている間は打ち切らず、同じ間隔で試し直す

<!-- prose points[originals.2].text -->
記録が未送信に無いのに 409 が 7 日続く原本は、今どおり欠けとして報告される

<!-- prose features[report].summary -->
破棄の報告の形と値は今のまま。空き不足は理由 bytes で送る

<!-- prose features[report].tldr -->
サーバとの約束は変えない。空き不足で捨てた記録は今の「2 GB を超えた」と同じ値で報告する。

<!-- prose points[report.1].text -->
空きが足りずに捨てた記録は、理由「容量の上限で捨てた」（値は今の bytes）で、範囲と 1 時間ごとの件数つきで報告する

<!-- prose points[report.2].text -->
更新の前に積んであった理由 age の報告は、更新後もそのまま送られ、サーバは今どおり受け付ける

<!-- prose points[report.3].text -->
時計のずれの測定記録・契約の版で残した記録・資格情報で断られている記録・送り先の保留中の記録も、期限では捨てず、空き不足のときだけ捨てる

<!-- prose points[report.4].text -->
「サーバを更新してください」の画面と通知は今のまま。前にあった「上限の 7 日前」の言い添えだけが無くなる

<!-- prose features[confirm].summary -->
期限で捨てないことは試験で、知らせは本人の携帯で確かめる

<!-- prose features[confirm].tldr -->
本人は携帯で知らせを 2 日見る。120 日経っても捨てないことは試験が毎回確かめる。

<!-- prose points[confirm.1].text -->
確認バッチで、本人の携帯に入れて送れない状態にし、「サーバに届いていません」が出て鳴ること・閉じても翌日に出ること・戻すと消えることを見る

<!-- prose points[confirm.2].text -->
要件の置き換えの 1 行は箇条の外に置くので、Story の逐語には写らない。Story から読む人には 90 日・2 GB のまま見える

<!-- prose impact.scenarios[S1].result -->
不足分 0.5 GB の古い記録が捨てられ、破棄の報告と「N 件捨てました」が出る

<!-- prose impact.scenarios[S1].lost -->
捨てた 0.5 GB ぶんの記録

<!-- prose impact.scenarios[S2].result -->
「端末の空きが少なくなっています」が 1 回出る。日数の予告は無い

<!-- prose impact.scenarios[S2].lost -->
捨てるまでの日数の予告

<!-- prose impact.scenarios[S3].result -->
記録が未送信にあった間の 409 は数えていないので、原本は送られる

<!-- prose impact.scenarios[S3].lost -->
この分析では見つけていない。原本の 409 のたびに未送信を流し読みする費用は測っていない（D10（仮）の反転条件）

<!-- prose impact.rules[R1].legit -->
本人が残したい記録でも、空きが足りなければ古いものから捨てる（本人の決定どおりの代償）

<!-- prose impact.rules[R2].legit -->
夜に 24 時間を超えたときは翌朝まで最大 11 時間遅れる。原因の知らせを見落とすと、届いていない知らせも出ない

<!-- prose impact.rules[R3].legit -->
記録が未送信にある間は数えないので、遅れて届く記録の原本は止めない

<!-- prose impact.rules[R4].legit -->
手元に残した記録は期限で捨てなくなったので、更新までの間に失われない

<!-- prose impact.rules[R5].legit -->
新しい理由の値を足さないので、携帯の報告は止まらない

<!-- prose impact.rules[R6].legit -->
送らない間の記録は期限で捨てられなくなり、空き不足のときだけ捨てられる

<!-- prose impact.rules[R7].legit -->
捨てる日の予告（あと N 日）も無くなる。空きの知らせに替わる（S2）

<!-- prose impact.findings[IMP-01].title -->
前の版に戻すと、90 日を超えた溜まりがすぐ捨てられる

<!-- prose impact.findings[IMP-01].text -->
前の版へ上から戻せれば、90 日を超えた溜まりが直後の契機で理由 age で捨てられる。上から戻せずアンインストールするなら、溜まりは全部消え、破棄の報告も残らない。

<!-- prose impact.findings[IMP-02].title -->
毎日の知らせを切ると、空きと捨てた知らせも止まる

<!-- prose impact.findings[IMP-02].text -->
4 つの知らせが同じ通知チャネルなので、毎日の音がわずらわしくてチャネルを切ると、捨てる前の空きの知らせも出なくなる。

<!-- prose impact.findings[IMP-03].title -->
11 月の不達が恒久的な拒否だったなら、この知らせでは気づけない

<!-- prose impact.findings[IMP-03].text -->
サーバが記録を 1 件ごとに恒久的に断ると、携帯はその場で未送信から取り除くので、届いていない知らせの対象にならない（コードで確かめた）。11 月の不達がこの形だったかは確かめていない。

<!-- prose impact.findings[IMP-04].title -->
ほかの正典の説明文に 90 日・2 GB が残る

<!-- prose impact.findings[IMP-04].text -->
data-sensitivity・record-deletion・distribution の理由の文に「90 日」が残る。record-deletion の「消した後に後から届く位置」は 90 日を超えても届くようになるが、印を付ける規則は期間を問わない。

<!-- prose impact.findings[IMP-05].title -->
原因の知らせの通知を切っていると、どちらの知らせも出ない

<!-- prose impact.findings[IMP-05].text -->
「サーバに届いていません」を抑えるのは原因の知らせの条件が続く間で、その知らせを実際に出せたかは見ない。原因の知らせの通知チャネルを切っていると、11 日気づかなかったときと同じく、どの知らせも出ない。

<!-- prose impact.findings[IMP-06].title -->
再起動の直後は「受け取らない記録」の件数が 0 になる

<!-- prose impact.findings[IMP-06].text -->
1 件ごとに受理されなかった印はメモリにだけあり、再起動の後は最初の送信で断られ直すまで数えられない。

<!-- prose impact.scope.covers[0].text -->
携帯の収集アプリの未送信の保持と、携帯での知らせ

<!-- prose impact.scope.covers[1].text -->
写真の原本の送り待ちの打ち切り

<!-- prose impact.scope.preconditions[0].text -->
捨てるのは空きが下限を下回り、かつ未送信が不足分以上あるときだけ。空きを読めない回は捨てない

<!-- prose impact.scope.preconditions[1].text -->
知らせは地方時の 8〜21 時のあいだだけ、原因を名指す知らせが出ていないときだけ出す

<!-- prose impact.scope.preconditions[2].text -->
原本の打ち切りを止めるのは、その写真の記録が未送信に残っている間だけ

<!-- prose impact.scope.preconditions[3].text -->
破棄の報告の受け口は、全部が不正なときだけ要求ごと断る（今のまま）

<!-- prose impact.scope.preconditions[4].text -->
空きの知らせは未送信の記録があるときだけ

<!-- prose impact.scope.preconditions[5].text -->
生存信号・破棄の報告・原本の欠けの報告は数えず、捨てない（今のまま）

<!-- prose impact.scope.preconditions[6].text -->
契約の版で送らない行・送り先の保留・資格情報で断られている記録の扱いは今のまま

<!-- prose impact.scope.excludes[0].text -->
サーバ側で届いていないことを知らせる（別の change）

<!-- prose impact.scope.excludes[1].text -->
PC の収集アプリ（元から上限が無い）

<!-- prose impact.scope.excludes[2].text -->
送る順の変更（D11（仮）の実測で要れば別の change）

<!-- prose impact.scope.residual[0].text -->
前の版に戻すと 90 日を超えた溜まりが捨てられる（IMP-01）

<!-- prose impact.scope.residual[1].text -->
毎日の知らせを切ると空きの知らせも止まる（IMP-02）

