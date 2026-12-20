# CH46 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
本番でしか出なかった不具合の型（まっさらな Windows・実運用の量・異常終了）を、配る前に試験で落とせるようになる。落ちたとき・走らなかったときは受け皿の issue として本人に届く。製品の振る舞いは変わらない。

<!-- prose impact.overview -->
3 種の実行時試験（まっさらな Windows・本物の量・異常終了と再起動）を足し、落ちた・走らなかったときは受け皿に届ける。効くのは、配る物を変えた PR が入った確認バッチ（まっさらな Windows）と、毎晩の CI（量と異常終了）の範囲。できなくなるのは、本人の PC で install-check.sh・soak-install.sh に zip を渡して直に確かめること。製品の振る舞いは変えない。

<!-- prose impact.problem -->
本番で見つかった 7 件（DLL の欠け・置き場を作らず 503・携帯の未送信を捨てる・413 で溜まる・届かないを隠す・異常終了の後に起動を拒む・状態の置き場の権限）は、どれもレビューと確認バッチを通っていた。まっさらな Windows・実運用の量・異常終了の後でしか出ない型で、差分を読むだけでは見えなかった。

<!-- prose uses[U1].title -->
配る前に、まっさらな PC で入らないことに気づく

<!-- prose uses[U1].trigger -->
インストーラを直した PR が確認バッチに入った。前に、まっさらな Windows で DLL が無くて入らなかったことがある（CH28）。

<!-- prose uses[U1].outcome -->
配る前に、まっさらな PC では入らないと分かり、配るのを止めて直す依頼に進められる

<!-- prose uses[U1].without -->
配った後に、本人の別の PC や初めて入れる人の PC で初めて分かる

<!-- prose uses[U1].steps[0].do -->
確認バッチの確認手順書を開く

<!-- prose uses[U1].steps[0].see -->
冒頭に「まっさらな Windows の試験: #NNN 落ちた（段: DB の初期化）」の 1 行

<!-- prose uses[U1].steps[1].do -->
受け皿を見る

<!-- prose uses[U1].steps[1].see -->
「実行時試験: sandbox-install が落ちた」の issue と、ログへのリンク

<!-- prose walkthroughs[W1].title -->
本人の PC で入れる試験を直に走らせる

<!-- prose walkthroughs[W1].scene -->
AI が本人の PC（本番の ashiato が入っている）で、install-check.sh に今の版の zip を渡して確かめようとする。

<!-- prose walkthroughs[W1].why -->
今の install-check.sh は本番と同じ C:\ProgramData\ashiato に入れる。誤って本番の PC で走ると秘密や DB を作り直しうるので、入口で止める。

<!-- prose walkthroughs[W1].figure.caption -->
どこで走らせると何が起きるか

<!-- prose walkthroughs[W1].cases[0].result -->
rc=3 で終わり、直に確かめることはできない。Sandbox の試験で代える

<!-- prose walkthroughs[W1].cases[1].result -->
Sandbox の中で入れて確かめる。本番には触れない

<!-- prose walkthroughs[W1].cases[2].result -->
守りを呼ばないので今までどおり走る

<!-- prose walkthroughs[W1].exceptions[0].text -->
Sandbox を起こすだけのスクリプトは止めない

<!-- prose walkthroughs[W2].title -->
CH37 の修正を戻した版で、異常終了の試験が落ちる

<!-- prose walkthroughs[W2].scene -->
CH37（異常終了の後に起動を拒み、11 日間記録が作られなかった）の修正を戻した木を一時の枝に push し、CI で異常終了の試験を走らせる。

<!-- prose walkthroughs[W2].why -->
試験が本当に過去の型を捕まえるかは、直しを外した版で落ちることを見ないと分からない。一度示して証跡に残す。

<!-- prose walkthroughs[W2].figure.caption -->
戻した版と今の版の結果（件数は説明用）

<!-- prose walkthroughs[W2].cases[0].result -->
起こした収集アプリが収集を始めず、起こした後の記録が DB に入らないので落ちる

<!-- prose walkthroughs[W2].cases[1].result -->
前後の記録が欠けも重複も無く入り、通る

<!-- prose walkthroughs[W2].exceptions[0].text -->
値は説明用。実際の落ちた段は下流で走らせて証跡に書く

<!-- prose model.caption -->
3 種の試験と、結果の届き先

<!-- prose sections.makes.tldr -->
まっさらな Windows・本物の量・異常終了の 3 種の試験を足し、落ちたら受け皿に届ける。

<!-- prose sections.change.tldr -->
確認バッチの手順書に Sandbox の結果が載り、毎晩の試験が落ちると受け皿に issue が開く。

<!-- prose sections.lost.tldr -->
本人の PC で install-check.sh に zip を渡して直に確かめることはできなくなる。

<!-- prose sections.uses.tldr -->
配る前に、まっさらな PC で入らないことを確認手順書の冒頭で知る。

<!-- prose sections.watch.tldr -->
確認バッチの準備中に Sandbox の窓が数分出る。走らなかったことも受け皿に届く。

<!-- prose sections.findings.tldr -->
重大なものは見つけていない。中程度 3 件（うち 1 件は守りの範囲の外のスクリプト）。

<!-- prose sections.rest.tldr -->
見つけた不具合の修正・実機の試験・上げる経路は作らない。証跡の形などは AI に任せた。

<!-- prose features[sandbox].summary -->
Sandbox に配る zip を入れ、記録が DB に届くまで通す

<!-- prose features[sandbox].tldr -->
配る物を変えた PR が確認バッチに入ると、準備の中で Sandbox に入れて記録が届くまでを確かめる。

<!-- prose points[sandbox.1].text -->
Sandbox に配るサーバと PC の収集アプリの zip を入れ、DB の初期化・サーバの起動・収集アプリの起動を経て、記録が DB に 1 行以上入れば通る。落ちたら通らなかった段の名前を 1 行出す

<!-- prose points[sandbox.2].text -->
新しく入れる経路だけを通す。前の版から上げる経路は、今までどおり CI の install-windows が確かめる

<!-- prose points[sandbox.3].text -->
走るのは確認バッチの準備の中で、配る物を変えた PR があるときだけ。その間、本人の画面に Sandbox の窓が数分出る。PR が無ければ起こさず「走らせない」の 1 行を書く

<!-- prose points[sandbox.4].text -->
PR の head の zip で試すので、確認バッチに一緒に入るほかの PR との組み合わせで初めて出る不具合はこの試験では見ない

<!-- prose points[sandbox.5].text -->
試験が落ちる・Sandbox を起こせないときも、準備は残りを作り終え、準備の終了コードは変えない。結果と理由は確認手順書の冒頭に書く

<!-- prose points[sandbox.6].text -->
確認バッチの外からも sandbox-install.sh <commit> で手で走らせられる

<!-- prose features[guard].summary -->
ashiato のサービスがある PC では、入れる試験は何もせず終わる

<!-- prose features[guard].tldr -->
入れる・止める試験は Sandbox と CI の中でだけ進み、本人の PC で直に走らせると rc=3 で何もせずに終わる。

<!-- prose points[guard.1].text -->
入れる・止める試験の入口で、ashiato-server・ashiato-db（正式版）と ashiato-server-dev・ashiato-db-dev（開発版）のどれかが登録されていれば、理由の 1 行を出して rc=3 で終わる。本番の置き場・サービス・動いている収集アプリには触れない

<!-- prose points[guard.2].text -->
Windows Sandbox の中（利用者名 WDAGUtilityAccount）と CI の runner（GITHUB_ACTIONS=true）では止めない

<!-- prose points[guard.3].text -->
本人の PC で install-check.sh・soak-install.sh に zip を渡して直に走らせる確かめ方は、この後はできない（Sandbox が使える PC なら Sandbox の試験で代える見込み）。--self-test と --list は今までどおり走る

<!-- prose points[guard.4].text -->
強制終了は、試験が起こしたときに控えたプロセスの番号にだけ向ける。同じ名前の別の収集アプリは動き続ける

<!-- prose points[guard.5].text -->
Sandbox を起こすだけのスクリプト（Sandbox の外では何も入れない）は、この守りの対象にしない

<!-- prose features[stats].summary -->
本番の写しから数だけを取り、repo には丸めた量と日付だけ

<!-- prose features[stats].tldr -->
本番の DB の写しを使い捨ての DB に戻して数だけを数え、repo には丸めた量と統計の日付だけを書く。

<!-- prose points[stats.1].text -->
stats.sh は D: の写しを使い捨ての postgres コンテナに戻し、ソースごとの件数・1 件の大きさの分布・1 日の最大を数え、統計を取った日の日付 1 つと一緒に JSON に書く。コンテナは通っても落ちても消す

<!-- prose points[stats.2].text -->
記録の文字列・位置・時刻・識別子と、統計の日以外の日付は出さない。DB のエラーの文も出さず、落ちた段の名前と SQLSTATE だけを出す。本番の写しで落ちたら AI は直さずに本人へ返す

<!-- prose points[stats.3].text -->
repo の volumes.env には、試験に使う量（有効数字 2 桁）と統計の日付だけを書く。ソースごと・日ごとの表は置かない

<!-- prose points[stats.4].text -->
PC の溜まりの量 = 1 日の最大 × 11 日 × 2（本番で起きた最大の途切れの 2 倍）。携帯の未送信も同じ式で決める。1 件の大きさは大部分を中央値、5% を 95 パーセンタイル、1 日 1 件を最大にする

<!-- prose points[stats.5].text -->
統計を取るまでの仮の量: PC は 14,000 行・約 29 MB（CH34 の実測 7,013 行の 2 倍）、携帯は 20,000 件

<!-- prose features[volume].summary -->
PC と携帯の大きな未送信を、本物のサーバと受け口に流しきる

<!-- prose features[volume].tldr -->
PC の大きな溜まりを本物のサーバに流しきり、携帯は 90 日より古い未送信を捨てずに送ることを毎晩確かめる。

<!-- prose points[volume.1].text -->
PC の置き場に volumes.env の量の未送信を積み、送信の部品で本物のサーバへ流しきる。積んだ件数と DB の行数が同じ・重複 0・置き場の未送信 0・413 の応答 0 で通る

<!-- prose points[volume.2].text -->
携帯は年齢の控えを 91 日前にして volumes.env の量の未送信を置き、収集アプリを起こす。受け口が受けた件数が置いた件数と同じで、捨てた件数 0 で通る（エミュレータ）

<!-- prose points[volume.3].text -->
本物のプロセスは 5 分に 1 束（200 件）しか送らないので、溜まりの流しきりは送信の部品を直に回す。プロセスの間隔そのものは異常終了の試験の数束で見る

<!-- prose points[volume.4].text -->
控えでは起こせない場面が見つかったら、製品のコードに差し込みを足さずに本人へ問いとして返す

<!-- prose features[crash].summary -->
収集アプリとサーバを殺して起こし、記録が続くかと知らせを見る

<!-- prose features[crash].tldr -->
収集アプリとサーバを送信・取り込みの最中に強制終了して起こし直し、記録が欠けず重ならず続くことを毎晩見る。

<!-- prose points[crash.1].text -->
PC の収集アプリを送信の最中にプロセスの番号で殺し、25 秒後と 5 分後に起こす。起こした収集アプリは止まらずに収集を始め、前後の記録が DB に欠けも重複も無く入る。5 分後の場合は止まっていた期間の記録が 1 件残る

<!-- prose points[crash.2].text -->
サーバを取り込みの最中に強制終了してサービスを起こし直しても、止める前に積んだ記録は全部 1 行ずつ DB に入る

<!-- prose points[crash.3].text -->
サーバを止め、最も古い未送信の控えを 7 時間前にして収集アプリを起こすと、通知の書き出しに「記録が届いていない」の行が 1 つある

<!-- prose points[crash.4].text -->
通知を見るために試験の組み立ての zip を入れる。配る zip そのものの異常終了は、この試験では通さない

<!-- prose features[run].summary -->
夜間の workflow で走らせ、落ちた・走らなかったら issue

<!-- prose features[run].tldr -->
夜間の workflow が毎晩走り、落ちた・走らなかったときは受け皿に issue が開く（同じ試験なら追記）。

<!-- prose points[run.1].text -->
runtime-nightly.yml は毎晩 16:00 UTC に走り、本物の量（PC・携帯）と異常終了の試験の結果を job summary に 1 試験 1 行で出す。実行時試験を変えた PR と一時の枝 runtime-check/** でも走る

<!-- prose points[run.2].text -->
毎晩の run か確認バッチの中の試験が落ちた・走らなかったら、ラベル 依頼・寝かせ中・実行時試験 の issue を開く。同じ試験の開いた issue があれば追記する

<!-- prose points[run.3].text -->
「走らなかった」（Sandbox を起こせない・zip を取れない・エミュレータが起きない・組み立てが落ちた）は rc=2 で、落ちた（rc=1）と同じく受け皿に届く

<!-- prose points[run.4].text -->
issue の本文は試験の名前・段の名前・結果の種類・ログへのリンクだけ。記録の値・統計の数・ログの本文は書かない

<!-- prose points[run.5].text -->
既知の失敗の表（xfail.txt）に issue 番号つきで載った試験は、落ちれば全体を通し、通ってしまえば「表に残っている」として落とす。番号の無い行は表の検査が落とす

<!-- prose features[proof].summary -->
直しを戻した版で落ち、今の版で通る記録を一度残す

<!-- prose features[proof].tldr -->
過去の 7 件の修正を戻した版で試験が落ち、今の版で通る記録を一度残し、作り出した型は毎回の自己試験で見る。

<!-- prose points[proof.1].text -->
当て先: CH28・CH29・CH44 → まっさらな Windows、CH34・CH33 → 本物の量、CH35・CH37 → 異常終了と再起動。7 件それぞれの戻し方・コマンドか run・終了コード・落ちた段を evidence/reverted.md に書き、check-reverted.sh が揃っているかを見る

<!-- prose points[proof.2].text -->
戻せない CH28（外の依存の DLL）は zip から vcruntime140_1.dll を抜いて同じ型を作る。こうして作れる型は各スクリプトの --self-test が毎回作り、判定が落ちることを見る

<!-- prose points[proof.3].text -->
Windows で組む CH35・CH37 は、戻した木を一時の枝 runtime-check/<名前> に push して CI で走らせ、記録を取ったら枝を消す。公開の repo に一時的に戻した差分が載る

<!-- prose points[proof.4].text -->
製品のコード（crates/*/src の本体・collector-android/app/src/main・web/src・migrations）は変えない。install-check.sh・soak-install.sh は守りを読み込む行だけを足す

<!-- prose impact.scenarios[S1].result -->
rc=3 で終わり、何も入れない

<!-- prose impact.scenarios[S1].lost -->
本人の PC で直に確かめること

<!-- prose impact.scenarios[S2].result -->
段の名前と SQLSTATE だけが出て、AI は直さずに止まる

<!-- prose impact.scenarios[S2].lost -->
AI がその場で直して取り直すこと

<!-- prose impact.rules[R1].legit -->
本人の PC で zip を渡して導入を直に確かめること（開発版だけが入った PC でも止まる）

<!-- prose impact.rules[R2].legit -->
本番の写しで落ちたとき、原因を本人が手で調べ直す手間が増える

<!-- prose impact.rules[R3].legit -->
この分析では正当な利用を止める経路を見つけていない（番号を書けば通る）

<!-- prose impact.rules[R4].legit -->
控えで起こせない場面は、本人の答えが出るまで試験にできない

<!-- prose impact.rules[R5].legit -->
この分析では正当な利用を止める経路を見つけていない

<!-- prose impact.rules[R6].legit -->
この分析では正当な利用を止める経路を見つけていない（試験の判定で、製品は止めない）

<!-- prose impact.rules[R7].legit -->
この分析では正当な利用を止める経路を見つけていない（試験の判定で、製品は止めない）

<!-- prose impact.rules[R8].legit -->
CI の runner の中だけで止めるので、本人の収集は止めない

<!-- prose impact.rules[R9].legit -->
この分析では正当な利用を止める経路を見つけていない

<!-- prose impact.findings[IMP-01].title -->
本人が PC の前にいない・画面がロックされた時の確認バッチの準備で、Sandbox の試験が走るか分からない

<!-- prose impact.findings[IMP-01].text -->
収集アプリを Sandbox で起こすには窓を開く必要がある。準備が本人の不在中に走ったとき窓を開けなければ、配る物を変えた PR があるたびに「走らなかった」になり、受け皿の issue に追記が重なる。

<!-- prose impact.findings[IMP-02].title -->
異常終了の試験が、組み立てを含めて 1 つの job の 90 分に収まるか分からない

<!-- prose impact.findings[IMP-02].text -->
同じ job の中で試験の組み立ての zip を組んでから 3 つの場面（最大 60 分）を通す。組み立てを足すと上限 90 分を超えうる。超えると毎晩時間切れになり、受け皿に毎晩追記が重なる。

<!-- prose impact.findings[IMP-03].title -->
手元で走った試験の issue に、手元のログの置き場のパスが載りうる

<!-- prose impact.findings[IMP-03].text -->
spec は issue の本文を「ログへのリンク」に限るが、tasks 3.1 は report.sh に「ログの URL か置き場」を渡す。確認バッチの中の Sandbox の試験はログが本人の PC にしか無いので、置き場のパスを書くと公開の repo に手元のパス（home の名前を含みうる）が出る。

<!-- prose impact.findings[IMP-04].title -->
Sandbox の中を System の権限で走る段では、利用者名で Sandbox と見分けられない見込み

<!-- prose impact.findings[IMP-04].text -->
Sandbox の中の命令は wsb exec -r System で走る。そのときの利用者名は WDAGUtilityAccount ではない見込みで、サービスを入れた後に守りを呼ぶと、Sandbox の中なのに rc=3 で止まりうる。

<!-- prose impact.findings[IMP-05].title -->
本番と同じ置き場を消すほかの Windows の確認用スクリプトは、守りの対象に入らない

<!-- prose impact.findings[IMP-05].text -->
守りは install-check.sh・soak-install.sh と新しいスクリプトだけに掛かる。update-check-install.sh は掃除で C:/ProgramData/ashiato を消し、update-apply-install.sh・backup-install.sh も同じ類のスクリプトだが、本人の PC で直に走らせても止まらない。

<!-- prose impact.scope.covers[0].text -->
配る物を変えた PR が入った確認バッチでの、まっさらな Windows への新規の導入

<!-- prose impact.scope.covers[1].text -->
毎晩の、PC と携帯の大きな未送信と、収集アプリとサーバの異常終了

<!-- prose impact.scope.preconditions[0].text -->
まっさらな Windows の試験は、配る物を変える PR があるときだけ、その PR の head の CI の zip で走る

<!-- prose impact.scope.preconditions[1].text -->
守りが止めないのは Sandbox の中（利用者名 WDAGUtilityAccount）と CI の中（GITHUB_ACTIONS=true）だけ

<!-- prose impact.scope.preconditions[2].text -->
受け皿に開くのは予定で起きた夜間の run と確認バッチの中の試験だけで、PR・一時の枝・--no-report は除く

<!-- prose impact.scope.preconditions[3].text -->
統計の JSON に出す日付は統計を取った日の 1 つだけ

<!-- prose impact.scope.preconditions[4].text -->
異常終了の試験は試験の組み立ての zip を使い、各場面で積むのは 400 件まで

<!-- prose impact.scope.preconditions[5].text -->
製品のコードに数えないのは *_tests.rs だけ

<!-- prose impact.scope.preconditions[6].text -->
既知の失敗の表の行は issue 番号を持つものだけ

<!-- prose impact.scope.preconditions[7].text -->
戻した版の証跡は一度だけ取り、戻した差分は main に置かない

<!-- prose impact.scope.excludes[0].text -->
まっさらな Windows で前の版から上げる経路

<!-- prose impact.scope.excludes[1].text -->
携帯の実機・見つけた不具合の直し

<!-- prose impact.scope.excludes[2].text -->
配る zip そのものでの異常終了（試験の組み立ての zip で見る）

<!-- prose impact.scope.residual[0].text -->
PR どうしの組み合わせで初めて出る不具合は、まっさらな Windows では見ない

<!-- prose impact.scope.residual[1].text -->
Sandbox は外への網を切るので、外への接続で初めて出る型は CH21 の試用で見る

<!-- prose impact.scope.residual[2].text -->
IMP-01〜IMP-05 は確かめていない前提に依る

<!-- prose impact.scope.residual[3].text -->
update-check-install.sh などの本番と同じ置き場を使うスクリプトは守りの対象外（IMP-05）

