# ST64 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
PR や main の組み立てを、誤って本人の PC の正式版の上に入れることが無くなる（この Story の後のインストーラと PC の収集アプリで）。今ラベルの無い 0.1.x で記録を集めている本人の PC と携帯を、記録を失わずに新しい形へ移す手順書と道具がそろう。

<!-- prose impact.overview -->
本人の機器は最初の本物のラベルの後に本人が移すまで、今と同じ 0.1.x のまま動く。番号に初めてラベルを付けるときに署名ファイルを足し、正式版の系統が入った PC のインストーラと、正式版の置き場で起こす PC の収集アプリがそれを確かめる。この Story の後のインストーラと PC の収集アプリでは、PR や main の配る形の組み立てを本人の PC に誤って入れても止まる（0.1.x のインストーラは対象外）。できなくなるのは、正式版の系統が入った PC で配る形のラベルの無い組み立てを試すことと、署名ファイルを置かずに PC の収集アプリを起こすこと。本人の機器を移す手順書と道具を置き、CI で予行する。インストーラの repair は spec では確かめないが、中で実行ファイルを写すので、守りを通らずに入りうる（IMP-08）

<!-- prose impact.problem -->
2026-11-19、本人の PC に PR の組み立てを入れていたため、同じ番号で中身の違う物が入った。今のインストーラは系統と版の文字しか見ない。本人の PC と携帯はラベルの無い 0.1.x で記録を集め続けていて、ST62 の番号とラベルの形へ移る手順が無い

<!-- prose uses[U1].title -->
エージェントが PR の組み立てを本人の PC に入れようとする

<!-- prose uses[U1].trigger -->
不具合の直しを本人の PC で確かめたくなり、エージェントが PR の成果物の zip を本人の PC に落とした（2026-11-19 と同じ形）。

<!-- prose uses[U1].outcome -->
本人の PC に入る組み立ては、ラベルを付けた番号だけになる。どの版で記録したかが番号と一致する

<!-- prose uses[U1].without -->
版が違えば更新として入り、同じ番号で中身の違う物が入る

<!-- prose uses[U1].steps[0].do -->
zip を展開して ashiato-setup.exe を走らせる

<!-- prose uses[U1].steps[0].see -->
何も書かれずに止まり、「ラベルを一度も付けていない組み立ては、正式版の上に入れません」と理由が出る

<!-- prose uses[U1].steps[1].do -->
どうしても試したいので、その番号にベータ版のラベルを付ける（本人が承認する）

<!-- prose uses[U1].steps[1].see -->
公開リリースに zip と署名ファイルが置かれ、両方を落とせば入る

<!-- prose uses[U2].title -->
最初の本物のラベルの後に、本人の PC と携帯を移す

<!-- prose uses[U2].trigger -->
最初の正式版のラベルが付いた。本人の PC と携帯はまだ 0.1.x で記録を集めている。

<!-- prose uses[U2].outcome -->
記録と PC の未送信を失わずに新しい形へ移り、以後はラベルの無い組み立てが入らない

<!-- prose uses[U2].without -->
移る手順が無く、本人の機器は守りの無い 0.1.x のまま記録を集め続ける

<!-- prose uses[U2].steps[0].do -->
docs/owner-migration.md を開き、サーバの zip と .sig を落としてインストーラで更新する

<!-- prose uses[U2].steps[0].see -->
記録の件数が移す前と同じ

<!-- prose uses[U2].steps[1].do -->
PC の収集アプリを止め、新しい zip と .sig を同じフォルダに展開し、--install-autostart で起こす

<!-- prose uses[U2].steps[1].see -->
未送信が届き、自動起動が新しい実行ファイルを指す

<!-- prose uses[U2].steps[2].do -->
サーバの PC で ashiato-setup.exe last-received を走らせる

<!-- prose uses[U2].steps[2].see -->
携帯の行に「追いついた」と、位置の最も新しい記録が 3 分前と出る

<!-- prose uses[U2].steps[3].do -->
携帯のアプリを消し、正式な鍵の APK を入れて設定し直す

<!-- prose uses[U2].steps[3].see -->
新しい端末の識別子で記録が届き始める。古い端末の行は時刻が止まったまま残る

<!-- prose walkthroughs[W1].title -->
どのインストーラなら止まるか

<!-- prose walkthroughs[W1].scene -->
本人の PC には正式版のサーバが入っている。そこへ、ラベルの無い組み立てを入れようとする。

<!-- prose walkthroughs[W1].why -->
確かめるのは入れようとするインストーラ自身。守りを持つのはこの Story の後に組んだインストーラだけ。

<!-- prose walkthroughs[W1].figure.caption -->
入れようとする物ごとの結果（番号は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
何も書かずに止まる

<!-- prose walkthroughs[W1].cases[1].result -->
守りを持たないので入る。古いサーバの既存の守りで受ける

<!-- prose walkthroughs[W1].exceptions[0].text -->
番号は説明用の値。実際の番号は確かめていない

<!-- prose walkthroughs[W1].exceptions[1].text -->
rollback・uninstall は確かめない

<!-- prose walkthroughs[W2].title -->
PC の収集アプリを手で入れ直す

<!-- prose walkthroughs[W2].scene -->
本人がラベル付きの 0.2.6 へ PC の収集アプリを手で入れ直す。

<!-- prose walkthroughs[W2].why -->
PC の収集アプリは起動のたびに実行ファイルの横の署名ファイルだけを見る。zip は下書きと同じバイトのままなので、.sig は zip の外にある。

<!-- prose walkthroughs[W2].figure.caption -->
フォルダの中身と起動の結果（番号は説明用）

<!-- prose walkthroughs[W2].cases[0].result -->
ログオンのたびに止まり、通知が出る

<!-- prose walkthroughs[W2].cases[1].result -->
いつもどおり収集を始める

<!-- prose walkthroughs[W2].exceptions[0].text -->
番号は説明用の値

<!-- prose walkthroughs[W2].exceptions[1].text -->
入れ替え（自動）は署名ファイルも運ぶので置き忘れない

<!-- prose walkthroughs[W3].title -->
携帯を消してよいかを見る

<!-- prose walkthroughs[W3].scene -->
本人が携帯を入れ直す前に、サーバの PC で last-received を走らせる。

<!-- prose walkthroughs[W3].why -->
携帯は古い順に送るので、新しく作られた位置が届いていればそれより前も届いている。判定は端末が作った時刻で見る。

<!-- prose walkthroughs[W3].figure.caption -->
位置の最も新しい記録の作られた時刻と判定（分は説明用）

<!-- prose walkthroughs[W3].cases[0].result -->
数分で「追いついた」になる

<!-- prose walkthroughs[W3].cases[1].result -->
「まだ」が続く。表の時刻を見て本人が決める

<!-- prose walkthroughs[W3].exceptions[0].text -->
分は説明用の値。止まっている間に位置が作られるかは確かめていない

<!-- prose model.caption -->
この Story が一周させるもの

<!-- prose sections.makes.tldr -->
ラベルを付けた番号に署名ファイルを足し、PC 側がそれを確かめて、ラベルの無い組み立てを止める。

<!-- prose sections.change.tldr -->
正式版の系統の PC では、ラベルの無い組み立ては入らず、PC の収集アプリも起きなくなる。

<!-- prose sections.lost.tldr -->
本番の PC でラベルの無い組み立てを試すことと、.sig 無しで PC の収集アプリを起こすことができなくなる。

<!-- prose sections.uses.tldr -->
PR の組み立てを本人の PC に入れても止まる。最初の本物のラベルの後に手順書で機器を移す。

<!-- prose sections.watch.tldr -->
0.1.x のインストーラは止まらない。.sig を置き忘れた PC の収集アプリは毎回止まる。

<!-- prose sections.findings.tldr -->
重大な問題はこの分析では見つけていない。中程度 5 件（repair の抜け道を含む）・軽い 2 件。

<!-- prose sections.rest.tldr -->
本人の機器を実際に移すこと・携帯の守り・Linux のサーバは作らない。署名ファイルの行の形は AI に任せた。

<!-- prose features[sig].summary -->
初めてのラベルで、配布物とは別の .sig を公開リリースに置く

<!-- prose features[sig].tldr -->
番号に初めてラベルを付けるとき、配布物を変えずに署名ファイルを 1 つ足す。

<!-- prose points[sig.1].text -->
label.yml で承認すると、label.sh が下書きの Windows の 2 つの zip から 4 つの実行ファイル（ashiato-setup.exe・ashiato-server.exe・ashiato-updater.exe・ashiato-collector-windows.exe）の SHA-256 を数え、番号・commit・鍵の指紋と一緒に Ed25519 で署名した ashiato-label-<番号>-build.sig を、公開の前に公開リリースへ置く。zip と APK は下書きと同じバイトのまま

<!-- prose points[sig.2].text -->
署名ファイルが表すのは「どのラベルか」でなく「一度でもラベルを付けたか」。ベータ版から正式版へ上げる 2 つ目のラベルでは作り直さず、取り下げても消さない

<!-- prose points[sig.3].text -->
配布物を置いた後、署名ファイルを置く前に落ちた番号は、走らせ直すと署名ファイルだけを足す（置いた配布物には触れない）

<!-- prose points[sig.4].text -->
番号の commit に公開鍵が 1 つも無い・今の鍵の公開鍵が無い・署名ファイルの形の版が違う番号には、ラベルを付けられない。最初の本物のラベルの前に、本人が鍵を作って公開鍵の PR を入れ、その後に組まれた番号を選ぶ

<!-- prose points[sig.5].text -->
PC の署名の鍵は新しく作る Ed25519 で、携帯の正式な鍵とは別。秘密の鍵は Environment release の secret に置き、承認の後の移動の手順にだけ渡す

<!-- prose points[sig.6].text -->
署名ファイルの名前は、今の更新の確認と PC の収集アプリの入れ替えが選ぶ配布物の名前と重ならない。公開リリースの説明文の行と記録のタグの扱いは ST62 のまま

<!-- prose features[keys].summary -->
配る組み立てはリポジトリの公開鍵だけ、試験の組み立ては試験の鍵も

<!-- prose features[keys].tldr -->
配る組み立てはリポジトリの公開鍵だけを信じる。確かめを外す手段は持たない。

<!-- prose points[keys.1].text -->
配る組み立て（ASHIATO_RELEASE=1）は、組んだ commit の tools/release/label-keys/ の公開鍵を全部組み込む。1 つも無ければ組み立ては落ちずに作られ、どの署名ファイルも通さない（正式版の系統の PC には入らず、PC の収集アプリは起きない）

<!-- prose points[keys.2].text -->
試験の組み立てだけが ASHIATO_SETUP_TEST_LABEL_PUBKEY・ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY で渡した公開鍵を 1 つ足して信じる。試験の鍵は組むたびに作り、秘密の鍵は組み終えたら消す

<!-- prose points[keys.3].text -->
確かめを外す起動の引数・環境変数・設定は無い。急ぎでラベルの無い組み立てを入れたいときは、その番号にベータ版のラベルを付ける（公開リリースとして外に出る。最初の本物のラベルより前はこの手段も無い）

<!-- prose points[keys.4].text -->
試験の組み立て（手元の cargo build や CI の試験の zip）に自分で作った鍵の署名ファイルを置き、環境変数で公開鍵を渡せば、正式版の系統の PC にも入る。止める対象は「配る形の組み立てを誤って入れる」ことで、意図して環境変数を入れる操作は対象外

<!-- prose points[keys.5].text -->
鍵を替える・漏れたときは、新しい公開鍵を足す PR と古い公開鍵を外す PR を入れる。前にラベルを付けた番号は自分に組み込んだ古い鍵で確かめ続ける。漏れた鍵で署名できるのは、外す PR より前の commit の組み立て

<!-- prose features[installer].summary -->
正式版の系統が入った PC では、install の前に署名ファイルを確かめる

<!-- prose features[installer].tldr -->
正式版の系統が入った PC では、install が何も書く前に署名ファイルを確かめ、通らなければ止まる。

<!-- prose points[installer.1].text -->
正式版の系統の部品が 1 つでも入っている PC でサブコマンド install（初めて・入れ直し・更新・中断した更新の再開）が走ると、サービスを止める前に、自分の番号の署名ファイルをインストーラと同じフォルダ → ダウンロードのフォルダの順に探して確かめる。網には繋がない

<!-- prose points[installer.2].text -->
通れば今までどおり更新の手順へ進み、終えた後に署名ファイルをサーバの実行ファイルの横に置く

<!-- prose points[installer.3].text -->
実行ファイルを 1 つでも替えた組み立て・別の番号の署名ファイル・信じない鍵の署名ファイルでは止まる。止まると 0 でない終了コードで、版と「ラベルを一度も付けていない組み立ては、正式版の上に入れません」と理由を出す

<!-- prose points[installer.4].text -->
「入っている」は、正式版の設定（server.json・owner.json）・D-01・サーバの実行ファイル・PC の収集アプリの置き場のどれか 1 つ。プログラムを消した後に設定や D-01 が残っていても、PC の収集アプリの置き場だけがあっても「入っている」

<!-- prose points[installer.5].text -->
何も入っていない PC と開発版のインストーラは確かめない

<!-- prose points[installer.6].text -->
rollback・uninstall・repair・password・update-check は確かめない（前の版へ戻すこと・消すことを止めない）。中断した更新の再開は install の中なので、再開より前に止まる

<!-- prose points[installer.7].text -->
守りを持つのはこの Story の後のインストーラだけ。0.1.x・PR の成果物・この Story の merge までの番号のインストーラは、走らせれば今のまま入る（受けるのは、古いサーバが知らない移行の当たった D-01 で起きない既存の守り）

<!-- prose features[collector].summary -->
正式版の置き場で起こすたびに、横の署名ファイルで自分を確かめる

<!-- prose features[collector].tldr -->
正式版の置き場で起こすたびに自分を確かめ、通らなければ何も始めずに通知で理由を出す。

<!-- prose points[collector.1].text -->
正式版の系統の PC の収集アプリは、状態の置き場が %LOCALAPPDATA%\ashiato\collector なら、引数なし・--setup・update・update-check・--install-autostart のどれでも、何かを始める前に実行ファイルの横の署名ファイルで自分の SHA-256 を確かめる。通ればいつもどおり収集を始める

<!-- prose points[collector.2].text -->
何も入っていない PC の最初の起動でも確かめる。PC の収集アプリでは起動することが入れることに当たるため（最初だけ通すと、2 回目から止まって 1 回目に積んだ未送信が残る）

<!-- prose points[collector.3].text -->
止まるときは、収集・送信・未送信への書き込み・設定の保存・自動起動のスクリプトの書き換えを始めずに 0 でない終了コードで終わり、通知とログに版と「ラベルを一度も付けていない組み立てなので収集を始めません」と理由を出す。未送信と除外の登録には触れない

<!-- prose points[collector.4].text -->
--config-from-env で起こしても、置き場が正式版の置き場なら確かめる。正式版の置き場でない置き場と開発版は確かめない

<!-- prose points[collector.5].text -->
署名ファイルは zip の中に入らない（配布物を変えないため）。手で展開するときは zip と同じフォルダに .sig を置く。置き忘れたときの手がかりは通知の文だけ

<!-- prose points[collector.6].text -->
判定の不具合で正しい版を止めると、その間の前景の窓・入力・アドレスバーは取れない（Q3 で受けた代償）。CI の Windows でラベル付きの試験の版が起きることを毎回確かめる

<!-- prose features[replace].summary -->
入れ替えは署名ファイルも一緒に運ぶ

<!-- prose features[replace].tldr -->
入れ替えは zip と一緒に署名ファイルを落として置く。無い公開リリースへは入れ替えない。

<!-- prose points[replace.1].text -->
入れ替えは、選んだ公開リリースから zip と ashiato-label-<版>-build.sig を同じ決まった宛先から落とし、versions\<版>\ に置いてから新しい版を起こす

<!-- prose points[replace.2].text -->
署名ファイルの無い公開リリースでは入れ替えず、前の版のまま動かしてコンソールに理由を出す

<!-- prose points[replace.3].text -->
署名ファイルが合わない新しい版は起きず、前の版が自分の署名ファイルで起き直す。今動いている版の鍵では確かめないので、鍵を替えた後の版へも入れ替えられる

<!-- prose points[replace.4].text -->
どの公開リリースを選ぶかは今のまま（ST63 が変える）。今の確認はラベルの付いた番号を新しい版に数えないので、ST63 までは新しい番号へ手で入れ替える

<!-- prose features[freeze].summary -->
0.1.0 の移行も配った移行として凍結の検査に数える

<!-- prose features[freeze].tldr -->
本人の PC に入った 0.1.0 の commit を一覧に書き、その移行の書き換えを検査で落とす。

<!-- prose points[freeze.1].text -->
tools/release/owner-installed.txt に de49710d1 の 40 桁を書き、配った移行の検査は記録のタグ v[0-9]* に加えてこの commit も配った版として数える。その commit の移行の名前と中身を変えると落ち、後から足すのは止めない

<!-- prose points[freeze.2].text -->
一覧の commit を読めない（浅い履歴）・一覧から de49710d1 を消すと、検査は落ちる。本人の機器を移した後も外さない

<!-- prose features[lastrecv].summary -->
最後に届いた時刻と「追いついた」を出す

<!-- prose features[lastrecv].tldr -->
ashiato-setup.exe last-received が端末とソースごとの最後に届いた時刻と、追いついたかを出す。

<!-- prose points[lastrecv.1].text -->
サーバの PC で ashiato-setup.exe last-received を走らせると、端末の識別子 × 論理ソースごとに、最後に届いた時刻・その記録を端末が作った時刻・今からの分を出す。生存信号は 6 時間ごとなので別の行で出す。画面は足さない

<!-- prose points[lastrecv.2].text -->
端末ごとの判定は、位置の最も新しく作られた記録が今から 10 分以内なら「追いついた」、10 分より前なら「まだ」、位置の記録が無ければ「判定できない」。携帯は古い順に送るので、新しい記録が届いていればそれより前も届いている

<!-- prose points[lastrecv.3].text -->
出すのは端末の識別子・ソースの名前・時刻・分と判定だけで、座標や題名は出さない。D-01 を読むだけで、記録と読み出しの記録（access_log）に何も書かない

<!-- prose points[lastrecv.4].text -->
「追いついた」と出ても、送る間隔の 5 分ぶん（最大 10 分ぶん）の位置は携帯に残っていることがある。判定は位置だけを見るので、生存信号と破棄の報告の列が残っていても分からない。消すとそれは戻らない（Q5 で受けた欠け）。手順書は 5 分以内になるまで待つことを勧める

<!-- prose features[migrate].summary -->
手順書と、CI の Windows・エミュレータでの予行

<!-- prose features[migrate].tldr -->
本人の機器はこの Story では移さない。手順書を置き、同じ手順を CI で毎回予行する。

<!-- prose points[migrate.1].text -->
手順書 docs/owner-migration.md を 1 枚置く（docs/release.md §7 はそこへ向ける）。順はサーバ（ラベル付きの zip と署名ファイルで更新）→ PC の収集アプリ（新しい zip と .sig を同じフォルダに展開し、--install-autostart で自動起動を向け直す）→ 携帯（last-received で追いついたことを見てから消し、正式な鍵の APK を入れて設定し直す）

<!-- prose points[migrate.2].text -->
CI の Windows で毎回、0.1.0（de49710d1）の木で組んだサーバと PC の収集アプリに記録・原本・未送信を積み、今の試験の組み立てへ手順書どおりに移して、記録と原本が全部残る・未送信が届く・自動起動が新しい実行ファイルを指すことを見る。続けて署名ファイルの無い組み立てが入らないことも見る

<!-- prose points[migrate.3].text -->
エミュレータで毎回、debug の鍵の携帯の収集アプリに記録を積んで送り、追いついたことを確かめてから消し、試験用の正式な鍵の版を入れて設定し直すと記録が届き続けることを見る。上書きで入れようとすると鍵の違いで断られることも見る

<!-- prose points[migrate.4].text -->
本人の PC と携帯はこの Story の確認バッチでは移さない。最初の本物のラベル（鍵を入れ、ST63 の後）の後に本人が手順書で移す。それまで本人の機器は守りの無い 0.1.x のまま

<!-- prose points[migrate.5].text -->
入れ直した携帯は別の端末の識別子で届く（途切れの判定はソースごとなので鳴り続けない）。写真の原本を全部送り直すが、サーバは内容の SHA-256 で重ねないので記録は増えない

<!-- prose points[migrate.6].text -->
本人の携帯の 0.1.x がどの debug の鍵かは確かめていない（Q4 の補足）。どちらの鍵でも同じ手順で進める。照らしたい人のための 3 行を手順書の付録に置く

<!-- prose impact.scenarios[S1].result -->
何も書かずに止まり、コンソールに理由が出る

<!-- prose impact.scenarios[S1].lost -->
ラベルを付けずに本番の PC で試すこと

<!-- prose impact.scenarios[S2].result -->
起動のたびに何も始めずに終わり、通知に理由が出る

<!-- prose impact.scenarios[S2].lost -->
止まっている間の窓・入力・アドレスバーの記録

<!-- prose impact.scenarios[S3].result -->
PC の収集アプリは止まる。Task 5 は試験の組み立てに替えるが、正典の Requirement の文は配る形のまま

<!-- prose impact.scenarios[S3].lost -->
配る形の PC の収集アプリを 5 分動かして確かめること

<!-- prose impact.scenarios[S4].result -->
最も新しい位置が 10 分より前になり、「まだ」と出続ける

<!-- prose impact.scenarios[S4].lost -->
判定を頼りに入れ直す時を決めること

<!-- prose impact.scenarios[S5].result -->
承認の前の判定が断る。鍵の後の番号を選び直す

<!-- prose impact.scenarios[S5].lost -->
鍵の前の番号をそのまま出すこと

<!-- prose impact.rules[R1].legit -->
本人が急ぎの直しを、ラベルを付けずに本番の PC で試すことも止まる

<!-- prose impact.rules[R2].legit -->
ラベル付きの版でも .sig を置き忘れれば止まる。CI の置く段と録画・使ってみる席の配る形の起動も止まる

<!-- prose impact.rules[R3].legit -->
この Story の後にラベルを付けた公開リリースはどれも署名ファイルを持つので、正当な入れ替えは止めない

<!-- prose impact.rules[R4].legit -->
鍵を入れる前にベータ版で試した番号を正式版にすることも止まる

<!-- prose impact.rules[R5].legit -->
0.1.0 の移行の誤りを直すには、新しい移行を足す（書き換えない）。正当な直し方は残る

<!-- prose impact.rules[R6].legit -->
位置が作られない間は、送り終えていても「まだ」か「判定できない」と出る

<!-- prose impact.rules[R7].legit -->
追いついた後の数分の未送信は消える（Q5 で本人が受けた）

<!-- prose impact.rules[R8].legit -->
署名ファイルを足すだけで、正当な操作を止めない

<!-- prose impact.rules[R9].legit -->
署名ファイルは行を外しても残るので、前の番号も入れられる

<!-- prose impact.rules[R10].legit -->
署名ファイルは配布物の名前と重ならないので、配布物を選ぶ操作は今のまま

<!-- prose impact.findings[IMP-01].title -->
CI の置く段の PC の収集アプリが、配る形から試験の組み立てに替わる

<!-- prose impact.findings[IMP-01].text -->
正典の Requirement（CH22）は配る形の PC の収集アプリを 5 分動かすと書くが、配る形は署名ファイルが無く起きない。Task 5 は試験の組み立てに替えるのに、この Story の spec はその Requirement を書き直していない

<!-- prose impact.findings[IMP-02].title -->
署名ファイルを置き忘れると、PC の収集アプリが自動起動のたびに止まる

<!-- prose impact.findings[IMP-02].text -->
zip に署名ファイルは入らない。手で入れ直したときに .sig を落とし忘れると、ログオンのたびに止まり、気づく手がかりは通知だけになる

<!-- prose impact.findings[IMP-03].title -->
最初の本物のラベルまで、本人の機器は守りの無い 0.1.x のまま

<!-- prose impact.findings[IMP-03].text -->
本人の機器を移すのは、本人が鍵を作り、ST63 の後に最初の本物のラベルを付けた後。それまで 0.1.x のインストーラは今のまま入るので、2026-11-19 と同じ形の事故はその間も起きうる

<!-- prose impact.findings[IMP-04].title -->
「追いついた」の判定は、位置が 1 分ごとに作られることに依る

<!-- prose impact.findings[IMP-04].text -->
判定は位置の列だけを見る。生存信号と破棄の報告は別の列なので、「追いついた」と出ても残っていることがある。位置が作られない間は「まだ」が続く。前提の確かさは 2（コードを読んだだけ）

<!-- prose impact.findings[IMP-05].title -->
公開リリースの一覧の答えが、署名ファイルの分だけ大きくなる

<!-- prose impact.findings[IMP-05].text -->
今の更新の確認は 1 頁 20 件の一覧を取り、答えが 64 KiB を超えると読めないとして扱う。署名ファイルで公開リリース 1 つに 1 項目増える

<!-- prose impact.findings[IMP-06].title -->
録画の環境と CH21 の使ってみる席は、試験の鍵を渡さないと PC の収集アプリが起きない

<!-- prose impact.findings[IMP-06].text -->
どちらも Sandbox の正式版の置き場で PC の収集アプリを起こす。この Story で録画の環境は直す。CH21 の tools/tsukau は今 main に無いので、申し送りで手当てする

<!-- prose impact.findings[IMP-08].title -->
インストーラの repair は実行ファイルを写すのに、署名ファイルを確かめない

<!-- prose impact.findings[IMP-08].text -->
spec と design D5 は repair を確かめないと決めたが、repair は終わりに install() を呼び、プログラムの置き場へ実行ファイルを写す。設定のファイルが消えた PC でラベルの無い組み立ての repair を走らせると、守りを通らずに入る

<!-- prose impact.scope.covers[0].text -->
この Story の後のインストーラが、正式版の系統の部品が入った Windows の PC で install するとき

<!-- prose impact.scope.covers[1].text -->
この Story の後の PC の収集アプリを、正式版の置き場で起こすとき（何も入っていない PC を含む）

<!-- prose impact.scope.covers[2].text -->
この Story の後にラベルを付けた番号の公開リリース

<!-- prose impact.scope.preconditions[0].text -->
署名ファイルが通るのは、組み込んだ鍵で署名が通り、番号と実行ファイルの SHA-256 が合うときだけ

<!-- prose impact.scope.preconditions[1].text -->
試験用の環境変数を読むのは試験の組み立てだけ。秘密の鍵は承認の後の移動の手順にだけ渡す

<!-- prose impact.scope.preconditions[2].text -->
last-received は位置の記録が 1 分ごとに作られ、古い順に送られることを前提にする

<!-- prose impact.scope.preconditions[3].text -->
予行は CI の Windows とエミュレータでだけ行い、本人の機器は最初の本物のラベルの後に移す

<!-- prose impact.scope.preconditions[4].text -->
本人の機器に入った版の一覧は de49710d1 だけを持つ

<!-- prose impact.scope.preconditions[5].text -->
署名ファイルは初めてラベルを付けるときだけ作り、2 つ目のラベルと取り下げでは触らない

<!-- prose impact.scope.preconditions[6].text -->
入れ替えは、選んだ公開リリースに署名ファイルがあるときだけ行う

<!-- prose impact.scope.excludes[0].text -->
0.1.x・PR の成果物・この Story の merge までの番号のインストーラ（守りを持たない）

<!-- prose impact.scope.excludes[1].text -->
開発版のインストーラと PC の収集アプリ、正式版の置き場でない置き場で起こした PC の収集アプリ

<!-- prose impact.scope.excludes[2].text -->
携帯の収集アプリの守り（Android が鍵の違いで上書きを止める）と Linux のサーバ（ST60）

<!-- prose impact.scope.residual[0].text -->
移すまでの間、本人の機器は守りの無い 0.1.x のまま（IMP-03）

<!-- prose impact.scope.residual[1].text -->
漏れた鍵は、外す PR より前の commit の組み立てに署名できる

<!-- prose impact.scope.residual[2].text -->
携帯を消すとき、最後の数分の未送信は失う

