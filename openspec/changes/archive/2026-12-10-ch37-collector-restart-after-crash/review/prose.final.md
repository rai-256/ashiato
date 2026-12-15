# CH37 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
PC の収集アプリが落ちた後や止めた直後に起動し直しても、黙って断られずに収集を始める。もう動いていて断ったときは、手で起動したなら通知で分かる。推奨の答えなら、窓を閉じて止めてしまうことが無くなり、落ちても 10 分以内に自分で戻る。

<!-- prose impact.overview -->
二重起動の検査を、止まっていた期間の印の時刻からロック（プロセスが生きているか）に替える。落ちた直後・止めた直後・更新の入れ替えでも起動が断られなくなり、手で起動して断ったときは通知で分かる。推奨の答えなら、窓を閉じて止めてしまうことが無くなり、一度この版で収集を始めてタスクが登録された後は、ログオン中に落ちても定期起動で戻る（10 分ごと。タスクを管理者の権限なしで登録できるかは確かめていない）。代わりに、窓を閉じて止めることと、自動起動のスクリプトを消して止めることはできなくなる（止めるのは stop）。固まったままロックを持つ収集アプリは、この change でも戻らない。

<!-- prose impact.problem -->
11-20 に PC の収集アプリが止まった印を書かずに終わり、本人が 25 秒後と 90 秒後に起動したが 2 回とも黙って断られ、12-01 まで 11 日、前景の窓・入力・アドレスバーの記録が作られなかった。

<!-- prose uses[U1].title -->
落ちたのに気づかなかった

<!-- prose uses[U1].trigger -->
朝、記録の画面を見ると、昨日の昼から PC の前景の窓の記録が無い。収集アプリが落ちていたらしい。

<!-- prose uses[U1].outcome -->
起動し直した時点から記録が戻ったと分かる。推奨の Q2 なら、落ちてから最長 10 分で定期起動が先に戻している

<!-- prose uses[U1].without -->
落ちた後 150 秒以内に起動すると黙って断られ、動いていると思ったまま次のログオンまで記録が作られない（11-20 から 11 日）

<!-- prose uses[U1].steps[0].do -->
収集アプリの実行ファイルをダブルクリックする

<!-- prose uses[U1].steps[0].see -->
窓に「収集を始めました。この窓を閉じても止まりません」と出て、窓が閉じる

<!-- prose uses[U1].steps[1].do -->
念のためもう一度ダブルクリックする

<!-- prose uses[U1].steps[1].see -->
「収集アプリはもう動いています」の通知が 1 回出る

<!-- prose uses[U2].title -->
しばらく記録を止めたい

<!-- prose uses[U2].trigger -->
人に画面を見せる打ち合わせの間だけ、前景の窓の記録を止めたい。

<!-- prose uses[U2].outcome -->
止めた期間は落ちた期間ではなく意図して止めた期間として残る。stop の間は定期起動も起こさない

<!-- prose uses[U2].without -->
窓を閉じて止めるしかなく、止めた期間は落ちた期間と区別されない

<!-- prose uses[U2].steps[0].do -->
コマンドで ashiato-collector-windows.exe stop を走らせる

<!-- prose uses[U2].steps[0].see -->
「止めました」

<!-- prose uses[U2].steps[1].do -->
打ち合わせの後、実行ファイルをダブルクリックする

<!-- prose uses[U2].steps[1].see -->
「収集を始めました…」

<!-- prose walkthroughs[W1].title -->
11-20 の止まり方をもう一度起こす

<!-- prose walkthroughs[W1].scene -->
収集アプリが止まった印を書かずに終わる。本人が 25 秒後と 90 秒後に起動し直す（11-20 と同じ）。

<!-- prose walkthroughs[W1].why -->
ロックはプロセスが終われば OS が外す。生きているプロセスはロックを持ち続けるので、固まっていても 2 つ目は起こさない（2 つが同じ未送信を書くと記録が消える）。

<!-- prose walkthroughs[W1].figure.caption -->
起動し直したときの結果

<!-- prose walkthroughs[W1].cases[0].result -->
ロックが取れるのですぐ始める

<!-- prose walkthroughs[W1].cases[1].result -->
60 秒待っても始めず「応答していません」。定期起動でも戻らず、PC を再起動するまで止まる（IMP-02）

<!-- prose walkthroughs[W1].exceptions[0].text -->
説明用の値（25 秒・90 秒は 11-20 の調査に合わせた）。この表は仕様から導いた結果で、走らせてはいない。固まる場面が実際に起きるかも確かめていない

<!-- prose walkthroughs[W2].title -->
前の版から、この版へ上がる最初の更新

<!-- prose walkthroughs[W2].scene -->
本人の PC に入っている前の版（この change より前）の更新の窓で、この change の版に入れ替える。

<!-- prose walkthroughs[W2].why -->
前の版の更新の窓はこの change では変わらない。新しい版は引数なしで起こされるので「生存印を書かない前の版がいるかもしれない」判定を見る。

<!-- prose walkthroughs[W2].figure.caption -->
前の版の状態ごとの結果

<!-- prose walkthroughs[W2].cases[0].result -->
新しい版が動き出す

<!-- prose walkthroughs[W2].cases[1].result -->
新しい版が断られ、戻した前の版も断られうる。定期起動はまだ登録されていないので、手で起動するまで止まる（IMP-01）

<!-- prose walkthroughs[W2].exceptions[0].text -->
説明用の場面。前の版の更新の窓の実際の動きは確かめていない（確認バッチ 10.1 で本人の PC で見る）

<!-- prose model.caption -->
起動から収集までの流れ

<!-- prose sections.makes.tldr -->
PC の収集アプリが落ちた後に起動し直しても、黙って断られずにすぐ収集を始める。

<!-- prose sections.change.tldr -->
落ちた直後・止めた直後・更新の直後でも起動が断られなくなり、止めるのは stop になる。

<!-- prose sections.lost.tldr -->
推奨なら、窓を閉じる・自動起動のスクリプトを消すでは止まらなくなる。止めるのは stop。

<!-- prose sections.uses.tldr -->
落ちたのに気づかなくても戻り、手で起動すれば結果が通知と窓で分かる。

<!-- prose sections.watch.tldr -->
固まった収集アプリは戻らない。前の版から上がる最初の 1 回は断られうる。

<!-- prose sections.findings.tldr -->
重大な問題は見つけていない。中 3 件（移行の 1 回・固まったとき・録画のスクリプト）と小 2 件。

<!-- prose sections.rest.tldr -->
通知領域のアイコン・届かないことの通知・固まったときの見張りは作らない。

<!-- prose features[launch].summary -->
置き場のロックが取れるかで、収集アプリが生きているかを決める

<!-- prose features[launch].tldr -->
ロックが取れれば、止まっていた期間の印がどれだけ新しくても始める。

<!-- prose points[launch.1].text -->
収集するプロセスは置き場の collector.lock に排他ロックを掛け、終わるまで持つ。取れれば、落ちた直後でも止めた直後でもすぐ始める

<!-- prose points[launch.2].text -->
取れず、生存印が 3 秒のうちに進めば、もう動いているので断る。未送信と印には何も書かない

<!-- prose points[launch.3].text -->
取れず、生存印が進まなければ最長 60 秒待つ。送信で見回りが 40 秒止まる収集アプリを固まったとみなさないため

<!-- prose points[launch.4].text -->
60 秒待ってもロックが取れず生存印も止まっていれば、起こさずに「応答していません」と知らせる。固まったプロセスは定期起動でも戻らない

<!-- prose points[launch.5].text -->
ロックを持たない前の版がいそうなときも断る（ロックを持たない版の新しい生存印、または生存印が無く印が 150 秒より新しく正しく止めた印も無い）

<!-- prose points[launch.6].text -->
止まっていた期間の印 last-seen.txt の書き方と、止まっていた期間の記録は今のまま

<!-- prose features[notice].summary -->
手で起動したときだけ通知を 1 回出し、自動の起動は黙ってログに残す

<!-- prose features[notice].tldr -->
手で起動して断ったときと起動できなかったときだけ、理由の通知を 1 回出す。

<!-- prose points[notice.1].text -->
手で起動して断ると「収集アプリはもう動いています」、固まっていれば「応答していません。PC を再起動してから…」、起動できなければ理由の種別を通知する

<!-- prose points[notice.2].text -->
自動起動と定期起動から断ったときは通知しない。気づけるのは手で起動したときだけ

<!-- prose points[notice.3].text -->
通知を出せないときは、起動した窓に同じ文を 1 行出してログに残す。文に題名・URL・資格情報は入れない

<!-- prose points[notice.4].text -->
前の版が書いた自動起動のスクリプトは、収集を始めたときに --autostart を持つ形へ書き直す。スクリプトに送り先・資格情報は今どおり書かない

<!-- prose features[stop].summary -->
stop で正しく止め、止めた期間を落ちた期間と分けて残す

<!-- prose features[stop].tldr -->
ashiato-collector-windows.exe stop で止めると、正しく止めた期間として残る。

<!-- prose points[stop.1].text -->
stop は止まる頼みを置き、収集アプリは手元の数えを吐き出して正しく止めた印を残して終わる

<!-- prose points[stop.2].text -->
動いていないときの stop は印に触れず「動いていません」と出す。止まらなかった stop の頼みは、次に起動した収集アプリを止めない

<!-- prose features[window].summary -->
収集は窓を持たないプロセスで行い、起動した窓は結果を 1 行出して閉じる

<!-- prose features[window].tldr -->
推奨なら、起動した窓を閉じても収集は止まらない。設定と更新の窓は今どおり開く。

<!-- prose points[window.1].text -->
手で・自動起動・定期起動の起動は、--collect を付けて窓を持たないプロセスを起こし、その結果を窓に 1 行出して閉じる

<!-- prose points[window.2].text -->
実行ファイルはコンソールのまま。setup と update の窓は今どおり開き、設定を待つ間も収集は続く

<!-- prose points[window.3].text -->
動いているかは窓では見えない。確かめるのはもう一度起動したときの通知で、止めるのは stop

<!-- prose features[sched].summary -->
10 分ごとの定期起動のタスクで、落ちた収集アプリを起こし直す

<!-- prose features[sched].tldr -->
推奨なら、落ちても 10 分以内に自分で戻る。stop の後は戻さない。

<!-- prose points[sched.1].text -->
収集を始めると、今の実行ファイルを --scheduled で 10 分ごとに起こすタスクを登録し直す（管理者の権限なし・ログオン中だけ）

<!-- prose points[sched.2].text -->
定期起動からの起動は、動いているとき・stop の後・一度も収集していない置き場では何も出さずに終わる。断っても通知しない

<!-- prose points[sched.3].text -->
自動起動のスクリプトを消しても、定期起動で戻る。止め続けるには stop を使う

<!-- prose points[sched.4].text -->
定期起動が一瞬窓を出すかは確かめていない。出るなら conhost.exe --headless 経由に替える

<!-- prose points[sched.5].text -->
試験と CI は本物のタスクを登録しない（試験が渡した使い捨ての名前のときだけ）

<!-- prose features[upd].summary -->
更新の窓もロックで生死を見て、入れ替えと戻しで起こす版が断られないようにする

<!-- prose features[upd].tldr -->
更新で起こした新しい版も戻した前の版も、断られずに動き出す。

<!-- prose points[upd.1].text -->
更新の窓は、動いているかを生存印の時刻ではなくロックで決め、生存印を消すのは止まるよう頼むときだけにする

<!-- prose points[upd.2].text -->
新しい版と戻しの前の版は --collect --update で起こす。印による前の版の疑いを見ないので、止めた直後でも断られない

<!-- prose points[upd.3].text -->
この版へ上がる最初の 1 回は、前の版の更新の窓が行う。この change はその窓を変えられない。前の版が落ちた直後に更新すると、新しい版が断られうる（IMP-01）

<!-- prose features[soak].summary -->
置く段は、強制終了から 5 秒後に起こし直しても動き続けることを確かめる

<!-- prose features[soak].tldr -->
150 秒空けて起こし直していた確かめを、5 秒後に改める。

<!-- prose points[soak.1].text -->
置く段は 1 回強制終了し、5 秒後に起こし直して置き終わりまで動き続けるかを見る。配布元に問い合わせないことの確かめは今どおり

<!-- prose points[soak.2].text -->
起こした側から収集のプロセスへ番号が移ることと、定期起動ですぐ終わるプロセスは、収集の終わりと数えない。置き終わりにタスクを消す

<!-- prose impact.scenarios[S1].result -->
収集を始めず「収集アプリが応答していません。PC を再起動してから起動してください」の通知

<!-- prose impact.scenarios[S1].lost -->
PC を再起動するまでの記録。定期起動からも戻らない

<!-- prose impact.scenarios[S2].result -->
新しい版が断られ、更新の窓が前の版に戻すが、前の版も印の時刻で断られうる

<!-- prose impact.scenarios[S2].lost -->
本人が手で起動するまでの記録（定期起動はまだ登録されていない）

<!-- prose impact.scenarios[S3].result -->
「収集アプリはもう動いています」と通知して断る（実際はもう動いていない）

<!-- prose impact.scenarios[S3].lost -->
120 秒が過ぎて起動し直すまでの記録

<!-- prose impact.scenarios[S4].result -->
定期起動は何もしない

<!-- prose impact.scenarios[S4].lost -->
本人が手で起動するまでの記録

<!-- prose impact.rules[R1].legit -->
正当な利用は止めない（動いている 1 つ目が収集を続ける）

<!-- prose impact.rules[R2].legit -->
本人が固まった収集アプリを起動し直して戻したい操作も止まる。PC を再起動するまで記録が作られない

<!-- prose impact.rules[R3].legit -->
前の版が落ちた直後に新しい版を起動すると、前の版がもう居なくても 120〜150 秒断られる

<!-- prose impact.rules[R4].legit -->
既定でない置き場を使い、自動起動のスクリプトを消した PC では、定期起動が戻さない

<!-- prose impact.rules[R5].legit -->
正当な利用は止めない

<!-- prose impact.rules[R6].legit -->
正当な利用は止めない（CI の確かめの変更）

<!-- prose impact.rules[R7].legit -->
正当な利用は止めない（setup の窓は今どおり開く）

<!-- prose impact.rules[R8].legit -->
この change では振る舞いを変えない（--autostart を足すだけ）。この分析では、正当な利用を止める新しい場面は見つけていない

<!-- prose impact.findings[IMP-01].title -->
前の版から上がる最初の更新で、前の版が落ちた直後だと断られうる

<!-- prose impact.findings[IMP-01].text -->
前の版の更新の窓はこの change では変わらないので、前の版が落ちて約 120〜150 秒の間に上げると、新しい版も戻した前の版も断られうる。定期起動もまだ無いので、手で起動するまで止まる。

<!-- prose impact.findings[IMP-02].title -->
固まったままロックを持つ収集アプリは、定期起動でも戻らない

<!-- prose impact.findings[IMP-02].text -->
固まったプロセスはロックを手放さないので、2 つ目は起こさず「応答していません」と知らせるだけ。定期起動は黙って終わるので、本人が手で起動するまで気づけない。

<!-- prose impact.findings[IMP-03].title -->
前の版が落ちた直後に新しい版を手で起動すると「もう動いています」と出る

<!-- prose impact.findings[IMP-03].text -->
ロックを持たない前の版の生存印は、前の版が死んでいても 120 秒は「動いている」と読む。そのとき出る通知は「もう動いています」で、実際と違う。

<!-- prose impact.findings[IMP-05].title -->
録画のスクリプト 3 本が、Q1 推奨で収集のプロセスを掴めなくなる

<!-- prose impact.findings[IMP-05].text -->
録画のスクリプトは起こしたプロセスを収集とみなして終わりを見て止める。Q1 推奨では起こした側がすぐ終わるので、録画が誤って落ちるか、収集を止められず次の起動が断られる。tasks に直す Task が無い。

<!-- prose impact.findings[IMP-04].title -->
/tsukau の Sandbox の中でも定期起動のタスクが登録される

<!-- prose impact.findings[IMP-04].text -->
ch21 の Sandbox で配る形の収集アプリを起こすと、Sandbox の中にタスクが登録される。Sandbox は閉じると消える見込みで、本人の PC には残らない。

<!-- prose impact.scope.covers[0].text -->
PC の収集アプリの起動・止め方・定期起動と、更新の入れ替えと戻しで起こす版

<!-- prose impact.scope.preconditions[0].text -->
ロックはプロセスが終われば OS が外す（強制終了を含む）。Windows の CI で確かめてから進める

<!-- prose impact.scope.preconditions[1].text -->
定期起動は今の利用者がログオンしている間だけ。管理者の権限なしで登録できる見込み（確かめていない）

<!-- prose impact.scope.preconditions[2].text -->
通知を出すのは手での起動のときだけ。自動起動のスクリプト・定期起動・更新の窓からは出さない

<!-- prose impact.scope.preconditions[3].text -->
定期起動は既定の置き場かスクリプトが指す置き場に last-seen.txt があるときだけ起こす

<!-- prose impact.scope.preconditions[4].text -->
窓を持たないプロセスへの移し替えは Q1 の推奨、定期起動は Q2 の推奨のときだけ

<!-- prose impact.scope.preconditions[5].text -->
置く段の起こした側の読みの扱いは、Q1 が推奨のときだけ使う

<!-- prose impact.scope.preconditions[6].text -->
資格情報は今の Windows の利用者だけが戻せる形のまま。自動起動のスクリプトに書くのは実行ファイルの場所・--autostart・置き場と端末の識別子だけ

<!-- prose impact.scope.preconditions[7].text -->
同時に収集しないのはロックを持つプロセスだけが収集するから。ロックを持たない前の版との組み合わせは D9 の判定に依る

<!-- prose impact.scope.excludes[0].text -->
固まった収集アプリを外から終わらせること・通知領域のアイコン・記録が届かないことの通知

<!-- prose impact.scope.excludes[1].text -->
インストーラ・送信の契約・サーバ・画面・移行

<!-- prose impact.scope.residual[0].text -->
固まったままロックを持つ収集アプリは戻らない（IMP-02）

<!-- prose impact.scope.residual[1].text -->
前の版から上がる最初の 1 回で、前の版が落ちた直後だと断られうる（IMP-01）

