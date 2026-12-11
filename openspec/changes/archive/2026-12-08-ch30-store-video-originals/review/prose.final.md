# CH30 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
携帯で撮った動画の原本も、写真と同じく自宅の原本の置き場に残る。携帯から動画を消しても自宅に残る。置き場の空きと増え方が稼働状況の画面に出て、足りなくなりそうなら携帯の通知で先に知らされ、ドライブを足すかを決められる。

<!-- prose impact.overview -->
携帯の動画の原本が Wi-Fi のときに自宅の原本の置き場へ届くようになる。置き場の空きを毎日測り、しきい値までの見込みを稼働状況の画面に出し、レベルが重くなれば携帯の通知（6 時間ごとに読む。このバージョンの携帯の収集アプリだけ）で知らせる。空きが 10 GiB を割る間は原本の受け取りだけを拒否し（携帯に残して送り直す）、記録の取り込みには手を入れない（原本以外の書き込みが空きを使い切る場合は IMP-02）。できなくなることは、Wi-Fi 待ちの間に携帯から消した動画を取り戻すことと、置き場のドライブの空き 10 GiB 未満の間に原本を受け取ること。バックアップの余白は 20 GB に縮む。

<!-- prose impact.problem -->
本人が携帯の容量を空けるために動画を消すと、今は動画の中身がどこにも残らない。動画を全部置くと C:（空き 49 GiB）が早く埋まり、気づかないうちにバックアップや受け取りが止まりうる。

<!-- prose uses[U1].title -->
携帯の容量を空けるために、動画を消してよいか確かめる

<!-- prose uses[U1].trigger -->
携帯の空きが少ない。撮りためた動画を消したいが、自宅に届いているか分からない。

<!-- prose uses[U1].outcome -->
待ちが 0 件なら、携帯から消しても自宅に原本が残ると分かる。待ちが残っていれば、もう少し Wi-Fi につないでおく

<!-- prose uses[U1].without -->
動画は記録だけが自宅に届き、携帯から消すと中身が何も残らない

<!-- prose uses[U1].steps[0].do -->
家の Wi-Fi につながった携帯で、しばらく待つ

<!-- prose uses[U1].steps[0].see -->
（携帯の画面には何も出ない。動画の原本が裏で送られる）

<!-- prose uses[U1].steps[1].do -->
PC で稼働状況の画面を開き、「原本の置き場」の欄を見る

<!-- prose uses[U1].steps[1].see -->
動画 17 件・0.8 GB、待ち 0 件。C: の空き 48.2 GB

<!-- prose uses[U1].steps[2].do -->
携帯から動画を消す

<!-- prose uses[U1].steps[2].see -->
自宅の置き場の動画はそのまま残る

<!-- prose uses[U2].title -->
通知を受けて、ドライブを足すかを決める

<!-- prose uses[U2].trigger -->
携帯に「自宅の保存の空きが減っています」と通知が来た。

<!-- prose uses[U2].outcome -->
止まる 3 週間前に気づき、バックアップを別のドライブへ移して、原本とバックアップの両方を続けられる

<!-- prose uses[U2].without -->
空きが尽きるまで気づかず、バックアップが気づかないうちに止まるか、置き場に書けなくなる

<!-- prose uses[U2].steps[0].do -->
通知を読む

<!-- prose uses[U2].steps[0].see -->
空き 33.0 GB・いちばん近いしきい値まで 21 日

<!-- prose uses[U2].steps[1].do -->
PC で稼働状況の画面を開く

<!-- prose uses[U2].steps[1].see -->
C: の行に、バックアップが止まるまで 21 日・原本を断るまで 36 日・年あたり 160 GB（目安 年 100 GB）と、手順の文書 docs/storage.md の名前

<!-- prose uses[U2].steps[2].do -->
外付けのドライブを買い、手順の文書のとおりにバックアップの置き場を移す

<!-- prose uses[U2].steps[2].see -->
次の測定で、C: と新しいドライブの 2 行になる

<!-- prose walkthroughs[W1].title -->
空きが減っていくと、何がいつ止まるか

<!-- prose walkthroughs[W1].scene -->
原本とバックアップが同じ C: にあり、動画が増えて空きが毎日 1 GiB ずつ減っていく。

<!-- prose walkthroughs[W1].why -->
下限 10 GiB は DB とサーバを空き不足で止めないためだけに置き、バックアップの線はその上にある。本人は「収集の停止をいちばん避けたい」と答えたので、バックアップが先に止まり、原本は下限まで受け取り続ける。

<!-- prose walkthroughs[W1].figure.caption -->
空きと起きること（減り方 1 日 1 GiB・組の見込み 5 GiB は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
C: の空きが戻り、原本もバックアップも止まらずに続く

<!-- prose walkthroughs[W1].cases[1].result -->
バックアップが止まる。その間に受け取った原本は、自宅には 1 つ（バックアップの組に無い）

<!-- prose walkthroughs[W1].cases[2].result -->
原本を断る。携帯に残っているので空きが戻れば届くが、その間に携帯から消した原本は戻らない

<!-- prose walkthroughs[W1].exceptions[0].text -->
数値は説明用の値。本番の減り方はまだ測っていない（入れてから 30 日は見積もり）

<!-- prose walkthroughs[W1].exceptions[1].text -->
記録・生存信号・欠けの報告はどの段でも受け取る

<!-- prose walkthroughs[W2].title -->
外で撮った動画が自宅に届くまで

<!-- prose walkthroughs[W2].scene -->
本人が外で動画を撮り、夜に家へ帰る。

<!-- prose walkthroughs[W2].why -->
動画は平均 47 MB・最大 163 MB で、モバイル通信の量を使わないために Wi-Fi のときだけ送る（仮の決定）。記録は今どおりどの通信でも送る。

<!-- prose walkthroughs[W2].figure.caption -->
動画を撮った後の場合ごとの結果

<!-- prose walkthroughs[W2].cases[0].result -->
原本が自宅の置き場に届き、携帯から消しても残る

<!-- prose walkthroughs[W2].cases[1].result -->
原本は戻らない。欠けとして件数が画面に出る

<!-- prose walkthroughs[W2].exceptions[0].text -->
欠けが月に 1 本以上出たら、新しく撮った動画はモバイル通信でも送る形に変える（反転条件）

<!-- prose model.caption -->
この change が一周させるもの

<!-- prose sections.makes.tldr -->
携帯の動画の原本も自宅の置き場に置き、空きを見張って止まる前に知らせる。

<!-- prose sections.change.tldr -->
動画の原本が自宅に届き、稼働状況の画面に「原本の置き場」の欄が増える。

<!-- prose sections.lost.tldr -->
空き 10 GiB 未満の間は原本が届かず、Wi-Fi 前に消した動画は戻らない。

<!-- prose sections.uses.tldr -->
動画を携帯から消してよいかを画面で確かめ、通知を受けてドライブを足せる。

<!-- prose sections.watch.tldr -->
同じ C: では、空きが減ると先にバックアップが止まり、その後に原本を断る。

<!-- prose sections.findings.tldr -->
重大な判断事項は見つけていない。中くらいの 2 件を確かめてほしい。

<!-- prose sections.rest.tldr -->
長い動画を区切って送る仕組み・自動の削除・PC への通知は作らない。

<!-- prose features[video].summary -->
動画も写真と同じ置き場へ。送るのは Wi-Fi のときだけ

<!-- prose features[video].tldr -->
動画の原本も写真と同じ置き場に置く。携帯が送るのは Wi-Fi のときだけ。

<!-- prose points[video.1].text -->
動画の原本は写真と同じ受け口・置き場の並び（撮影の年/月・`<撮影日時>_<元の名前>`）・欠けの記録・量の読み出しに乗る。動画を締め出していた 7 か所を全部外す

<!-- prose points[video.2].text -->
原本は形式を変えずバイトのまま送る。内容ハッシュはファイル全体で、端末のファイルとバイトが一致する

<!-- prose points[video.3].text -->
送る順は新しい写真 → 新しい動画 → 過去ぶんの写真 → 過去ぶんの動画。写真は今どおりモバイル通信でも送る

<!-- prose points[video.4].text -->
新しく撮った動画もモバイル通信では送らない。Wi-Fi につながる前に携帯から消した動画の原本は戻らない。消えたことは欠け（端末から消えた）として件数で残る

<!-- prose points[video.5].text -->
このバージョンを入れた後の最初の全部の突き合わせで、記録だけ送ってあった動画を一度だけ過去ぶんとして送り待ちに足す。もう携帯に無い動画は欠け（端末から消えた）として一度だけ報告する

<!-- prose points[video.6].text -->
1 GiB を超える動画は読まずに欠け（大きすぎた）にし、件数と一覧を画面に出す。区切って送る仕組みは、実際に超える動画が出たら別の change で足す（観測の最大は 163 MB）

<!-- prose points[video.7].text -->
携帯がサーバより先に新しくなると、前のサーバは動画を断る。新しい携帯は 24 時間動画を送らずに待ち（写真は送る）、起動し直したら 1 回試し直す

<!-- prose points[video.8].text -->
写真の原本の送り方・受け取り方（写しを作らない・90 日を過ぎても送り待ちを捨てない・受け取り済みは送り直さない・ハッシュが合うものだけ置く・書きかけを残さない など）は今どおり

<!-- prose features[refuse].summary -->
空き 10 GiB を割ると原本だけを拒否し、携帯に残して送り直す

<!-- prose features[refuse].tldr -->
置き場のドライブの空きが 10 GiB を割る間は原本だけを断る。記録は止めない。

<!-- prose points[refuse.1].text -->
受け口は受け取り済みかの問い合わせ（HEAD）と本文の送り（PUT）のどちらでも、本文を読む前に置き場のドライブの空きを確かめる。空きから本文の大きさを引いて 10 GiB を割るなら、送り直せる失敗（503・`storage_low`）を返し、何も書かない

<!-- prose points[refuse.2].text -->
断っている間も、記録・生存信号・原本の欠け・破棄の報告は受け取る。受け取り済みの原本の問い合わせには済みと返す

<!-- prose points[refuse.3].text -->
断られた原本は何日続いても携帯の送り待ちから消えず、欠けにもならない。空きが戻れば送り直される。断っている間に本人が携帯から消した原本だけは戻らない

<!-- prose points[refuse.4].text -->
年の目安（年 100 GB）を越えても、空きが下限より上なら受け取る。目安は表示だけ

<!-- prose points[refuse.5].text -->
断り始めと戻りをサーバのログに 1 行ずつ残し、断り始めた時刻と断った回数を読み出せる（サーバを起動し直すと数え直す）

<!-- prose points[refuse.6].text -->
空ける仕組み（古いものを自動で消す）は作らない。本番で探した消せるもの（書きかけ・移行の前の退避・ログ）はどれも小さいか、消すと戻れない。最新のバックアップの組は消さない

<!-- prose features[watch].summary -->
1 日 1 回測り、直近 30 日の減り方でしきい値までの日数を出す

<!-- prose features[watch].tldr -->
空きを 1 日 1 回測って 60 日残し、しきい値までの残り日数と 4 つのレベルを出す。

<!-- prose points[watch.1].text -->
原本の置き場のドライブと、バックアップの置き場のドライブ（切っていなければ）を、起動時と 1 日 1 回測る。同じドライブなら 1 つ。記録は状態の置き場のファイルに 1 日 1 行・60 日分

<!-- prose points[watch.2].text -->
空きの記録が壊れていても、サーバは止まらず、今日の 1 行から始め直す。記録にはドライブの大きさと空きと時刻だけを書く

<!-- prose points[watch.3].text -->
減り方は 30 日以上前の行と今日の空きの差を日数で割る。しきい値は、原本のドライブが 10 GiB、バックアップのドライブが 20 GB と次に取る組の見込みの和

<!-- prose points[watch.4].text -->
入れてから 30 日は測った値がたまらないので、直近 30 日に置いた原本の量から見積もる（同じドライブにバックアップがあれば 2 倍）。書庫の写しや書き出しの分は数えない。画面には見積もりと出る

<!-- prose points[watch.5].text -->
レベルは重い順に refusing（原本を断っている）・backup_stopped（バックアップのしきい値を割った）・soon（30 日以下か上 10 GiB 以内）・ok

<!-- prose points[watch.6].text -->
依頼の仮の決定にあった「見込みで 1 年分を切ったら知らせる」は置かない。今の空きでは初日から 1 年分を切り、知らせが出続けるため。年あたりの増え方は年 100 GB の目安と並べて出す

<!-- prose features[read].summary -->
GET /media/storage。ログインか収集アプリの資格情報で読む

<!-- prose features[read].tldr -->
新しい読み出しのエンドポイント GET /media/storage が、空き・見込み・レベル・送れない動画を返す。

<!-- prose points[read.1].text -->
ドライブごとの役割・名前・大きさ・空き・しきい値と残り日数・減り方と見積もりかどうか・年あたりの増え方と目安・レベル、断っているか（始めた時刻・回数）、送れない動画の件数と撮影日時・大きさ・長さを返す

<!-- prose points[read.2].text -->
応答に位置・ファイル名・原文・内容ハッシュ・置き場のフォルダの場所を載せない（`D:\ashiato-media` なら `D:` だけ）。資格情報の無い要求と衛星の資格情報は断る

<!-- prose points[read.3].text -->
既にある量の読み出し（`/media/summary`）は、動画の置いた原本・待ち・欠けも返すようになる。欠けにした後で届いた原本は欠けに数えない

<!-- prose features[screen].summary -->
空き・残り日数・増え方・量・欠け・断っていることを出す

<!-- prose features[screen].tldr -->
稼働状況の画面に「原本の置き場」の欄が増え、空き・残り日数・量が見える。

<!-- prose points[screen.1].text -->
ドライブごとに役割・空き / 大きさ・しきい値ごとの残り日数・年あたりの増え方と年 100 GB の目安・レベルの文言を出す。量は GB（1024 の 3 乗）で小数 1 桁、日数は整数

<!-- prose points[screen.2].text -->
見積もりの間は残り日数に見積もりと付く。欠けは理由ごとの件数で出る（Wi-Fi 待ちや 1 GiB 超えで失った動画がここで見える）

<!-- prose points[screen.3].text -->
断っている間は、断っていること・始めた時刻・回数と「断られた原本は携帯に残り、空きが戻れば届く」を出す。送れない大きい動画は一覧で出す

<!-- prose points[screen.4].text -->
レベルが ok でなければ、置き場を別のドライブへ移す手順とバックアップの置き場を選ぶ手順の文書（`docs/storage.md`）の名前を出す。手順は既にある設定（原本の置き場の設定とインストーラの backup-dir）を使い、新しい設定項目は作らない

<!-- prose points[screen.5].text -->
読み出しが失敗しても格子は出て、欄には読めなかったことが出る

<!-- prose features[notify].summary -->
途切れの問い合わせのついでに読み、重くなったときだけ鳴らす

<!-- prose features[notify].tldr -->
携帯が 6 時間ごとにレベルを読み、重くなったときだけ音つきで知らせる。

<!-- prose points[notify.1].text -->
位置の生存信号を送る契機（6 時間ごと・起動時）に、途切れの問い合わせと一緒に `GET /media/storage` を 1 回読む。電池のために新しく起きる仕組みは足さない

<!-- prose points[notify.2].text -->
最後に音を鳴らしたレベルより重くなったら音つきで 1 通。同じか軽ければ音なしで差し替え。ok になれば黙って消す。最後に鳴らしたレベルは起動し直しても覚えている

<!-- prose points[notify.3].text -->
知らせるのは原本を断り始める前とバックアップが止まる前（残り 30 日以下か上 10 GiB 以内）。最初に置いた「断り始めたときだけ通知」は、本人の答えで覆した

<!-- prose points[notify.4].text -->
サーバに届かない間は通知を変えない。通知を出せない（権限が無い）ときはログに残し、収集と送信は続ける

<!-- prose points[notify.5].text -->
文面はレベルごとの決まった文言・空き（GB）・残り日数だけ。専用の通知チャネル「保存の空き」で出し、外の中継（メール・チャット・プッシュ）は使わない。PC の収集アプリには出さない

<!-- prose features[backup].summary -->
大きいドライブで 10 % の余白が効かないようにする

<!-- prose features[backup].tldr -->
バックアップの余白を 20 GB の固定にし、931 GB の C: でも取れるようにする。

<!-- prose points[backup.1].text -->
組を取る前に、写す見込みを足しても置き場のドライブに 20 GB の余白が残るかを確かめる。残らない回は取らず、空き不足（`no_space`）として残す。小さいドライブでも大きいドライブでも余白は 20 GB

<!-- prose points[backup.2].text -->
原本とバックアップが同じ C: なら、バックアップが止まる線（約 25 GiB）は原本を断る線（10 GiB）より上にある。空きが減ると先にバックアップが止まり、その後も原本は受け取り続ける（本人の答え）

<!-- prose impact.scenarios[S1].result -->
原本は断られて携帯に残る。記録は届く。空きが戻れば送り直される

<!-- prose impact.scenarios[S1].lost -->
断っている間に携帯から消した原本

<!-- prose impact.scenarios[S2].result -->
記録は届くが、原本は欠け（端末から消えた）になる

<!-- prose impact.scenarios[S2].lost -->
その動画の原本

<!-- prose impact.scenarios[S3].result -->
送られず欠け（大きすぎた）になり、画面の一覧に出る

<!-- prose impact.scenarios[S3].lost -->
携帯から消すとその動画の原本

<!-- prose impact.scenarios[S4].result -->
組は取られず no_space。原本は受け取り続ける。レベルは backup_stopped で通知が来る

<!-- prose impact.scenarios[S4].lost -->
止まっている間に受け取った原本の、自宅での 2 つ目の写し

<!-- prose impact.scenarios[S5].result -->
携帯は 24 時間動画を送らない（写真は送る）。収集アプリが起動し直すと、動画 1 本を読んで本文ごと送り、また拒否される

<!-- prose impact.scenarios[S5].lost -->
通信量と電池（失う記録は無い。行は残る）

<!-- prose impact.rules[R1].legit -->
空きが少ない間、本人の写真と動画の原本が自宅に届かない（携帯に残る）

<!-- prose impact.rules[R2].legit -->
外で撮った動画を、家に帰る前に消すと原本が残らない

<!-- prose impact.rules[R3].legit -->
1 GiB を超える動画（長さは画質による。本人の端末では測っていない）は自宅に置かれない

<!-- prose impact.rules[R4].legit -->
空きが少ない C: ではバックアップが止まり、その間に受け取った原本は自宅に 1 つだけになる

<!-- prose impact.rules[R5].legit -->
正当な利用（画面・収集アプリ）は読める

<!-- prose impact.rules[R6].legit -->
動画が届くのが遅れる。待つ時刻は実行中だけ持つので、収集アプリが起動し直すたびに動画 1 本を読み、本文（最大 1 GiB）を前のサーバへ送って拒否される

<!-- prose impact.rules[R8].legit -->
正当な利用は止めない（動画も届くようになる）

<!-- prose impact.rules[R9].legit -->
正当な利用は止めない

<!-- prose impact.rules[R10].legit -->
正当な利用は止めない（重くなればまた鳴る）

<!-- prose impact.rules[R7].legit -->
60 日より前の空きの推移は見られない（見込みに使うのは 30 日）

<!-- prose impact.findings[IMP-01].title -->
入れた後、C: の空きはバックアップの組の分も一緒に減り始める

<!-- prose impact.findings[IMP-01].text -->
今の本番ではバックアップが 1 回も取れていない。余白を 20 GB に下げると C: で組が取れるようになり、組は原本（動画を含む）も写すので、原本の量の 2 倍近くで空きが減る。レベルが早めに soon になりうる

<!-- prose impact.findings[IMP-02].title -->
下限 10 GiB を守るのは原本の受け取りだけ

<!-- prose impact.findings[IMP-02].text -->
空きが 10 GiB を割っても、書庫の写しの取り込み・書き出しの ZIP・更新の前の退避・ログは C: へ書き続ける（バックアップは余白 20 GB を見て先に止まる）。大きいものが重なると、下限を使い切って DB かサーバが止まりうる

<!-- prose impact.findings[IMP-03].title -->
拠点外の写し（ST31）に動画の原本も載る

<!-- prose impact.findings[IMP-03].text -->
拠点外の写しは毎週の完全の組から作るので、動画の原本も拠点外へ送られる。ST31 の量と費用の見込みに入っていない。ST31 へ申し送り済み

<!-- prose impact.scope.covers[0].text -->
Android の携帯で撮った・保存した動画（c01-video）の原本

<!-- prose impact.scope.covers[1].text -->
原本の置き場のドライブと、バックアップの置き場のドライブの空き

<!-- prose impact.scope.preconditions[0].text -->
動画の原本は Wi-Fi のときだけ送る。1 GiB を超える動画は送らない

<!-- prose impact.scope.preconditions[1].text -->
原本を断るのは、置き場のドライブの空きから本文の大きさを引いて 10 GiB を割るときだけ

<!-- prose impact.scope.preconditions[2].text -->
見込みは、30 日分の空きの記録がたまるまで置いた原本の量からの見積もり

<!-- prose impact.scope.preconditions[3].text -->
携帯の通知は、位置の生存信号を送る契機（6 時間ごと）でだけ読む

<!-- prose impact.scope.preconditions[4].text -->
空きのエンドポイントは収集アプリの資格情報か画面のログインでだけ読める

<!-- prose impact.scope.preconditions[5].text -->
バックアップの余白は 20 GB だけ（大きいドライブでも）

<!-- prose impact.scope.preconditions[6].text -->
写真の原本の送り方と受け取り方は今どおり（初回の過去ぶんは Wi-Fi のときだけ）

<!-- prose impact.scope.preconditions[7].text -->
量の読み出しは、欠けにした後で届いた原本を欠けに数えない

<!-- prose impact.scope.excludes[0].text -->
PC の収集アプリへの通知・1 GiB を超える動画を区切って送ること・空きを作るための自動の削除

<!-- prose impact.scope.excludes[1].text -->
空きの記録の 60 日より前の行

<!-- prose impact.scope.residual[0].text -->
Wi-Fi 待ち・空き不足・1 GiB 超えの間に携帯から消した動画は戻らない（欠けとして残る）

<!-- prose impact.scope.residual[1].text -->
バックアップの組が C: の空きを使い、レベルが早めに上がりうる（IMP-01）

<!-- prose impact.scope.residual[2].text -->
原本以外の書き込みは下限で止まらない（IMP-02）

