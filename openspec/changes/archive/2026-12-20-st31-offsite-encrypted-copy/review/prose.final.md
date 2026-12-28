# ST31 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
火事や盗難でサーバの PC と外付けを一度に失っても、自宅の外の自分の機器に置いた暗号化した写しと紙の鍵から、最後に送れた日曜の時点まで記録を戻せるようにする。拠点内のバックアップも選べば暗号化できる。

<!-- prose impact.overview -->
保管先と鍵を設定すると、毎週の完全バックアップが暗号化されて、自宅の外の本人の機器へ送られ、12 か月分が残る。拠点内のバックアップも設定で暗号化できる。一方、送れているかは状態の API とログでしか分からず、本文ごと消した記録の本文は送った写しにふつう 12 か月残る。紙の鍵と資格情報ストアの両方を失うと写しは開けない。控えた保管庫が見えないときは、本人が確かめるまで送りを止める。

<!-- prose impact.problem -->
火事や盗難で PC と外付けを一度に失うと、ST30 のバックアップごと記録が全部消える。いまは自宅の外に写しが無い。

<!-- prose uses[U1].title -->
火事の後に、実家の機器から記録を取り戻す

<!-- prose uses[U1].trigger -->
家が火事で、サーバの PC と外付けを失った。実家に置いたミニ PC と、紙は無事だった。

<!-- prose uses[U1].outcome -->
火事の前の日曜の時点まで、記録と写真が戻る。それより後の数日分は戻らない

<!-- prose uses[U1].without -->
自宅の中の写ししか無く、記録とバックアップを一度に失う

<!-- prose uses[U1].steps[0].do -->
紙に書いた手順の場所（docs/backup-restore.md）を、別の PC で開く

<!-- prose uses[U1].steps[0].see -->
別の PC から私設網に入る方法と、機器のディスクを直に読む方法の 2 つ

<!-- prose uses[U1].steps[1].do -->
別の PC で Tailscale にログインし、紙の URL（rest:http://<機器の名前>:8000/<利用者>/）を restic で開いて、紙の 32 文字を打つ

<!-- prose uses[U1].steps[1].see -->
スナップショットの一覧。最後は火事の前の日曜の完全

<!-- prose uses[U1].steps[2].do -->
最後のスナップショットを取り出し、ST30 の手で戻す手順で組み直す

<!-- prose uses[U1].steps[2].see -->
その日曜の 2:00 の DB・原本の置き場・書庫の写し

<!-- prose uses[U2].title -->
月末に、実家の機器へ送れているかを見る

<!-- prose uses[U2].trigger -->
月末、実家の機器がちゃんと写しを受け取っているか気になる。

<!-- prose uses[U2].outcome -->
実家の機器の電源や回線を直しに行くか、保管先を設定し直すかを決められる

<!-- prose uses[U2].without -->
送れていないことに、火事の後まで気づかない

<!-- prose uses[U2].steps[0].do -->
画面にログインしたブラウザで GET /backup-status を開く

<!-- prose uses[U2].steps[0].see -->
offsite の状態 ok・最後に送れた組の時刻・保管庫の大きさ・費用 0 円

<!-- prose uses[U2].steps[1].do -->
状態が failing なら、最後の失敗の種類を見る

<!-- prose uses[U2].steps[1].see -->
unreachable（機器に届かない）や auth_failed（パスワードが違う）

<!-- prose walkthroughs[W1].title -->
初めての送りが夜中に止まる

<!-- prose walkthroughs[W1].scene -->
本人が保管先と鍵を設定した後の最初の日曜。組は 40 GB あり、送っている途中の月曜の朝に PC が再起動する。

<!-- prose walkthroughs[W1].why -->
restic は送りが終わるまで目録を書かず、止めた送りを再開しない。区切りごとにスナップショットとして確定させると、確定した分は送り直さない。

<!-- prose walkthroughs[W1].figure.caption -->
止まったときに送り直す量（量は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
その区切り（最大 2 GB）だけを送り直す

<!-- prose walkthroughs[W1].cases[1].result -->
次の区切りから続ける

<!-- prose walkthroughs[W1].exceptions[0].text -->
説明用の値。実際の量は確かめていない（P5）

<!-- prose walkthroughs[W1].exceptions[1].text -->
送り終える前に次の完全が取れたら、新しい組を送る。中身が同じ部分は重複の除去で送らない

<!-- prose walkthroughs[W2].title -->
紙を見られたので鍵を替える

<!-- prose walkthroughs[W2].scene -->
本人が紙を家族に見られたと気づき、offsite-key new --replace で新しい鍵と新しい保管庫に替える。半年後、替える前の時点に戻したくなる。

<!-- prose walkthroughs[W2].why -->
鍵を替えても restic の保管庫の中身の鍵は替わらないので、替えるときは新しい保管庫にする（P8）。前の保管庫は前の鍵でしか開けない。

<!-- prose walkthroughs[W2].figure.caption -->
前の紙の扱いと開ける写し（期間は説明用）

<!-- prose walkthroughs[W2].cases[0].result -->
前の保管庫は機器に残るが、開けない（IMP-02）

<!-- prose walkthroughs[W2].cases[1].result -->
前の保管庫も開け、替える前の時点に戻せる

<!-- prose walkthroughs[W2].exceptions[0].text -->
説明用の値。鍵を替える場面がどれくらい起きるかは確かめていない

<!-- prose walkthroughs[W3].title -->
拠点内を暗号化したまま前のバージョンへ戻す

<!-- prose walkthroughs[W3].scene -->
本人が外付けを置き場に選び、拠点内の暗号化を入れている。更新に問題があって前のバージョン（ST30）へ戻し、1 週間使う。

<!-- prose walkthroughs[W3].why -->
前のバージョンは暗号化の設定を知らず、選んだ置き場に ST30 の形で組を取る。暗号化した組は目録を読めない組として残し、消さない。

<!-- prose walkthroughs[W3].figure.caption -->
戻した間の組（置き場は説明用）

<!-- prose walkthroughs[W3].cases[0].result -->
暗号化を選んだ外付けに、平文の組が 1 週間分できる（IMP-03）

<!-- prose walkthroughs[W3].cases[1].result -->
平文は DB と同じ C: にだけあり、読める人は増えない

<!-- prose walkthroughs[W3].exceptions[0].text -->
説明用の値。前のバージョンへ戻す場面がどれくらい起きるかは確かめていない

<!-- prose walkthroughs[W4].title -->
PC を 10 日止めた後の 12 か月

<!-- prose walkthroughs[W4].scene -->
毎週日曜に送れていて、保管庫には組の日付が 2025-11-09 からの写しがある。本人は 2026-11-10 の回の後に PC を止めて旅行し、2026-11-20 に起こした。ST30 はこの回を、時計が先へ進んだ回と見る。

<!-- prose walkthroughs[W4].why -->
サーバには時計が狂ったのか PC を止めていたのかが見分けられない。進んだ時計で 12 か月分をまとめて外さないよう、止める前は 12 か月の内にあり、起こした日の時計では外に出る写しだけを、止めた日数 − 1 日だけ遅らせて外す。

<!-- prose walkthroughs[W4].figure.caption -->
写しごとの外れる日（日付は説明用）

<!-- prose walkthroughs[W4].cases[0].result -->
12 か月を 1 週過ぎて外れる。消した本文を含んでいれば、その分長く残る

<!-- prose walkthroughs[W4].cases[1].result -->
ふだんどおり 12 か月で外れる

<!-- prose walkthroughs[W4].cases[2].result -->
前の守りで残っている写しは延びず、次の送りで外れる

<!-- prose walkthroughs[W4].exceptions[0].text -->
説明用の値。仕様の Scenario と同じ日付を使った

<!-- prose model.caption -->
この Story が足す流れ

<!-- prose sections.makes.tldr -->
毎週の完全を暗号化して自宅の外の自分の機器へ送り、12 か月分を残す。

<!-- prose sections.change.tldr -->
インストーラに 5 つのサブコマンドが増え、サーバが restic を起こして送るようになる。

<!-- prose sections.lost.tldr -->
本文ごと消した記録の本文が、送った写しにふつう 12 か月残るようになる。

<!-- prose sections.uses.tldr -->
火事の後に、紙と別の PC で実家の機器から最後の日曜の時点まで戻せる。

<!-- prose sections.watch.tldr -->
送れていないことは状態を開くまで分からず、毎日の増分は送らない。

<!-- prose sections.findings.tldr -->
重大な判断事項は無い。中くらいが 6 件（気づけない・前の紙・前のバージョンへ戻す・範囲の設定・名前の引き直し・URL を替えた後の前の保管庫）。

<!-- prose sections.rest.tldr -->
戻す命令・画面の通知・クラウド・増分の送信は作らない。部品の細部は AI に任せた。

<!-- prose features[send].summary -->
確かめの通った毎週の完全を、暗号化して本人の機器へ送る

<!-- prose features[send].tldr -->
日曜の完全が取れて確かめが通ると、暗号化して本人の機器へ送る。毎日の増分は送らない。

<!-- prose points[send.1].text -->
毎週の完全が取れて DB の写しの確かめが通ったら、その組（DB・原本・書庫の写し）を restic で本人の機器の rest-server へ送る。日曜以外に取れた完全も送る

<!-- prose points[send.2].text -->
拠点外の写しは、拠点内の暗号化を切っていても、いつも暗号化する。設定のファイルと鍵は送らない

<!-- prose points[send.3].text -->
保管先と鍵の両方を設定するまで送らず、状態に not_configured と出す。何も設定しなければ ST30 のまま

<!-- prose points[send.4].text -->
毎日の増分は送らない。火事のときに戻せるのは、最後に送り終えた完全の時点まで（最大で 1 週間と、送りにかかった日数だけ古い）

<!-- prose points[send.5].text -->
送っている間も、拠点内の毎日の回・夜の書き直し・記録の受け取りは止まらない。機器に届かなくても拠点内の組は取れる

<!-- prose points[send.6].text -->
送り終える前に次の完全が取れたら新しい組へ切り替える。送っている組が拠点内の保持で消えたら、最も新しい完全を送る

<!-- prose points[send.7].text -->
拠点内の暗号化を入れていると、送る前に組の全部を状態の置き場（C:）へ解く。C: が狭いと拠点外へ送れない回が続く（Q13 の代償。拠点内の回は止まらない）。拠点内の回の空きが足りなければ、拠点外の一時の写しを消して拠点内を先に取る

<!-- prose points[send.8].text -->
送った写しに DB のメジャーバージョン（pg=17）を付ける。12 か月前の写しを戻すには、そのバージョンの PostgreSQL の道具が要る

<!-- prose features[resume].summary -->
区切りごとに確定させ、止まったら確定していない区切りから送る

<!-- prose features[resume].tldr -->
1 回の送りを 2 GB ずつの区切りに分けて確定させ、止まったら続きから送る。昼は速さを絞る。

<!-- prose points[resume.1].text -->
1 回の送りを、DB の写し・原本と書庫の写しを 2 GB ずつ区切った分・組の全体、の順にスナップショットとして確定させる。全体が確定したら区切りのスナップショットは外す

<!-- prose points[resume.2].text -->
restic は止めた送りを再開しない。区切りの途中で止まると、その区切り（最大 2 GB）は送り直す

<!-- prose points[resume.3].text -->
日本時間の 8:00〜24:00 は 1,024 KiB/s に絞り、0:00〜8:00 は絞らない。時間帯をまたぐと、次の区切りから新しい速さで送る

<!-- prose points[resume.4].text -->
送りをやめた組の区切りのスナップショットは、次の組の全体が確定したときに外す。止まった送りのロックは、次の送りの前に外す

<!-- prose features[target].summary -->
私設網の中の、控えた保管庫にだけ送る。サーバが起こすのは restic だけ

<!-- prose features[target].tldr -->
私設網の中の、控えた保管庫にだけ送る。サーバが起こせる実行ファイルは一覧に限る。

<!-- prose points[target.1].text -->
送るたびに rest-server の名前を引き、得た IP アドレスの全部が私設網の範囲（既定は Tailscale が配る範囲）に入るときだけ送る

<!-- prose points[target.2].text -->
初めて繋いだ保管庫の id を保管先の URL と組で控え、違う保管庫や自分の鍵で開けない保管庫には送らない（repo_mismatch）。URL を替えた後の最初の送りは、初めて繋ぐのと同じに扱う

<!-- prose points[target.3].text -->
控えた保管庫が見えないときは、作り直さずに送りを止めて repo_missing を残す。1 時間ごとに試し直し、外付けが戻るなどして元の保管庫が見えれば、そこへ送る。機器を入れ替えたなど本当に無いときは、本人が offsite-repo new で控えを外すまで送らない

<!-- prose points[target.4].text -->
サーバが起こせる実行ファイルは同梱の PostgreSQL の道具と restic だけ。子プロセスは 1 つの部品からしか起こさず、CI の検査で守る

<!-- prose points[target.5].text -->
rest-server のパスワードと鍵は restic の環境変数で渡し、コマンドの引数に置かない

<!-- prose points[target.6].text -->
サーバには保管庫の写しを消す権限がある。PC が乗っ取られると写しを消されうる。権限は rest-server の自分の場所に閉じ、機器のほかのファイルへは届かない

<!-- prose features[check].summary -->
送るたびに目録と 12 分の 1 のパックを読み戻す

<!-- prose features[check].tldr -->
送り終えるたびに保管庫を読み戻して確かめ、通らなければ送れたと数えない。

<!-- prose points[check.1].text -->
全体のスナップショットが確定したら、保管庫の目録の整合と、パックの 12 分の 1（週ごとに替わる）を読み戻す。通らなければ送れたと数えない（verify_failed）

<!-- prose points[check.2].text -->
組のファイルの一部を読めなかった送り（restic の終了コード 3）は、スナップショットを外し、送れたと数えない（source_unreadable）

<!-- prose points[check.3].text -->
送り・確かめ・古い写しを消す仕事のどれかが失敗した回は、種類を残して 1 時間後に試し直す

<!-- prose features[keep12].summary -->
12 か月より前のスナップショットを外し、中身も残さない

<!-- prose features[keep12].tldr -->
12 か月より前の写しは中身ごと消す。最新の写しと時計が狂った回の写しは消さない。

<!-- prose points[keep12.1].text -->
送れた組の日付から 12 か月前の同じ日（無い月は末日）より前のスナップショットを id で外し、外した写しにしか無い中身も残さない。境目の日は残す

<!-- prose points[keep12.2].text -->
最後に送れたスナップショットは、PC が長く止まって 12 か月を過ぎても消さない

<!-- prose points[keep12.3].text -->
時計が前へ戻った回は消さない（clock_behind）。ST30 が時計が先へ進んだと見た回（PC を 2 日を超えて止めた回を含む）では、その前後で 12 か月の境目をまたぐ写しだけを「止めた日数 − 1 日」遅らせて外す（clock_ahead）。1 つの写しを延ばすのは 1 回だけ。先の日付の写しは残す

<!-- prose points[keep12.6].text -->
時計が 12 か月未満だけ先へ狂ったまま何週も送り続けると、境目をまたがなかった写しは狂った分だけ早く外れる（狂ったままの週ごとに、およそ 1 つ）。12 か月以上狂ったときは、その 12 か月分の全部が守られる（IMP-11）

<!-- prose points[keep12.4].text -->
機器の空きが足りなくても、新しい写しを消して空きを作らない。送れずに no_space が残る

<!-- prose points[keep12.5].text -->
本文ごと消した記録の本文は、消す前に送った写しにふつう 12 か月残る（最新の写し・時計が狂った回の例外ではそれより長い）。本文を消すときの確認の文は変えず、拠点外の写しを挙げない

<!-- prose features[key].summary -->
機械が鍵を作り、紙から打ち直して合ってからサーバに渡す

<!-- prose features[key].tldr -->
機械が作った 32 文字の鍵を紙に書き、打ち直して合ってからサーバの資格情報ストアに入れる。

<!-- prose points[key.1].text -->
`offsite-key new` が 160 ビットの鍵を紛れる文字の無い 32 文字で示し、本人が紙から打ち直して合うまで（3 回まで）確かめてからサーバに渡す。対話できない端末では作らない

<!-- prose points[key.2].text -->
紙には鍵・rest-server の URL・機器の置き場所・PC なしで機器に入る手立て・手順の場所（docs/backup-restore.md）を書き、自宅の外に置く

<!-- prose points[key.3].text -->
鍵はサーバのサービスのアカウントの資格情報ストアに入る。設定のファイル・ログ・コマンドの引数・組・写しには出ない。紙から入れ直す口もある（offsite-key enter）

<!-- prose points[key.4].text -->
紙と資格情報ストアの両方を失うと、拠点外の写しも暗号化した拠点内の組も開けない

<!-- prose points[key.5].text -->
鍵があると new は断る。替えるには --replace で新しい保管庫にする。前の保管庫は消さず、開くには前の紙が要る

<!-- prose features[local].summary -->
拠点内の組の暗号化を入れ切りできる。既定は切る

<!-- prose features[local].tldr -->
拠点内の組の暗号化を `backup-encrypt on` で入れられる。既定は切りで、ST30 の組のまま。

<!-- prose points[local.1].text -->
既定は切る（ST30 の組のまま）。`backup-encrypt on` は、サーバが鍵を持つときだけ入る。走らせ直しでは入れ切りは変わらない

<!-- prose points[local.2].text -->
入れている間は組の全部のファイルをファイルごとに暗号化する。平文の写しを C: の一時の場所に置くのは DB の写しだけで、原本と書庫の写しは元のファイルを読みながら暗号化して外付けへ直に書く。C: に要る一時の空きは DB の写し 1 つ分。書いたファイルは読み戻して確かめる

<!-- prose points[local.3].text -->
ST30 の原本の共有・毎日の増分・組み直しはそのまま効く。暗号化した組と平文の組が鎖に混ざってもよい

<!-- prose points[local.4].text -->
入れても切っても、前に取った組は書き換えない。入れる前の平文の組は、保持で消えるまで（30 日）外付けに残る

<!-- prose points[local.5].text -->
入れたまま鍵を読めない回は、外付けでなく既定の置き場（C:）に暗号化せずに取り、encrypt_key_missing を残す。暗号化した組は鍵が無くても保持で消える

<!-- prose points[local.6].text -->
手で戻すときは `backup-decrypt` に紙の鍵を打ち込み、ST30 の組と同じ形に解く。違う鍵では何も書かない

<!-- prose points[local.7].text -->
外付けを別の PC に挿されると、その PC の管理者は所有権を取って読める。暗号化を入れていれば、組の中身は鍵なしで解けない

<!-- prose features[status].summary -->
送れたか・失敗・保管庫の大きさ・月の費用を状態の API とログに出す

<!-- prose features[status].tldr -->
送れたかどうかは `GET /backup-status` とログでだけ分かる。画面の表示と通知は無い。

<!-- prose points[status.1].text -->
`GET /backup-status` に offsite の欄が付く: 状態・最後に送れた組・送っている組と確定した区切りの数・最後の失敗・保管庫の大きさ・鍵の指紋・拠点内の暗号化の入れ切り

<!-- prose points[status.2].text -->
失敗は決まった語で出し、ログに 1 回 1 行残す。restic の誤りの本文・パスワード・鍵は出さない。拠点外の失敗は拠点内の最後の失敗に入れない

<!-- prose points[status.3].text -->
画面の表示と通知は無い。送れていないことは、状態を開くかログを読むまで分からない

<!-- prose points[status.4].text -->
月の費用の見込みは設定の単価（既定 0 円）× 保管庫の大きさ。100 円を越える見込みでも送り続け、越えることを状態に出す。機器の電気代は数えない

<!-- prose features[install].summary -->
保管先の設定と restic の同梱。消しても写しと鍵は残す

<!-- prose features[install].tldr -->
インストーラで保管先を設定する。restic を同梱し、消しても拠点外の写しと鍵は消さない。

<!-- prose points[install.1].text -->
`offsite-dest <URL>` が URL の形を確かめ、パスワードを打たせて server.json に書き、サーバを起こし直す。rest-server には繋がず、保管庫を作るのは最初の送り

<!-- prose points[install.2].text -->
`offsite-dest off` は保管先を外すだけで、機器の保管庫は消さない

<!-- prose points[install.6].text -->
`offsite-repo new` は、サーバが控えた保管庫の id を外させ、前の保管庫の場所と「後で見つかっても送られないまま残る。要らなければ 12 か月の後に機器で手で消す」ことを示す。rest-server には繋がず、新しい保管庫を作るのはサーバの次の送り。控えが無ければ何も変えない

<!-- prose points[install.3].text -->
配布物にバージョンと SHA-256 を固定した restic 0.18.1 と許諾の文を入れる。指紋が違えば組まない。脆弱性の検査が restic のバージョンを見る

<!-- prose points[install.4].text -->
消しても、拠点外の保管庫と資格情報ストアの鍵は消さない。保管庫の場所と、要らなければ機器で手で消すことを示す。入れ直すと同じ鍵で続けて送る

<!-- prose points[install.5].text -->
repair は保管先と暗号化の入れ切りを持たない設定を作り、offsite-dest・offsite-key enter・backup-encrypt on で設定し直すよう示す

<!-- prose impact.scenarios[S1].result -->
送らず、状態に not_private_network が出る

<!-- prose impact.scenarios[S1].lost -->
拠点外の写しが作られない

<!-- prose impact.scenarios[S2].result -->
開けない。前の保管庫は機器に残っているが、読めない

<!-- prose impact.scenarios[S2].lost -->
替える前の 12 か月の履歴

<!-- prose impact.scenarios[S3].result -->
作らずに止まり、状態とログに repo_missing が出る。1 時間ごとに試し直すが、保管庫は戻らない

<!-- prose impact.scenarios[S3].lost -->
本人が気づいて offsite-repo new を走らせるまでの週の拠点外の写し。拠点内にも 30 日の保持の間しか残らないので、それより後に気づくと途中の週の写しはどこにも無い（offsite-repo new の後に送るのは最新の完全だけ）

<!-- prose impact.rules[R1].legit -->
Tailscale 以外の VPN を使う本人も、範囲を替えないと送れない

<!-- prose impact.rules[R2].legit -->
機器を入れ替えた・初期化したなど元の保管庫が本当に無いときも止まり、本人が気づいて offsite-repo new を走らせるまで拠点外の写しが増えない（Q12 で本人が受け入れた）。気づく道は状態の API とログだけ（IMP-01）

<!-- prose impact.rules[R3].legit -->
止まるのは設定するまでだけ

<!-- prose impact.rules[R4].legit -->
火事の後に、最後の完全より後の記録は戻らない（本人が Q7 で選んだ）

<!-- prose impact.rules[R5].legit -->
止まるのは壊れた回だけ。次の完全で送り直す

<!-- prose impact.rules[R6].legit -->
1 年より前の時点の写しは残らない（本人が Q4 で選んだ）

<!-- prose impact.rules[R7].legit -->
守った写しは 12 か月より（止めた日数 − 1 日）長く残る（Q14 で本人が受け入れた）。時計が 12 か月未満狂ったまま送り続けると、守られない写しが早く外れる（D23 の代償）

<!-- prose impact.rules[R8].legit -->
止まるのは書き写しを確かめるまで

<!-- prose impact.rules[R9].legit -->
鍵を替えた後、前の紙を手放していると前の組・前の保管庫を開けない

<!-- prose impact.rules[R10].legit -->
止まるのは鍵を作るまで

<!-- prose impact.rules[R11].legit -->
その回の組は C: にあり、外付けのドライブの故障からは守られる一方、C: の故障は守らない

<!-- prose impact.rules[R12].legit -->
この分析では正当な利用を止める場合を見つけていない

<!-- prose impact.rules[R13].legit -->
止まるのは配布物を組むときだけ

<!-- prose impact.rules[R14].legit -->
止まるのは形の違う URL だけ

<!-- prose impact.rules[R15].legit -->
消した後も機器に写しが、PC に鍵が残る。要らなければ手で消す

<!-- prose impact.rules[R16].legit -->
ST30 で決めたとおり。この Story は暗号化の一文を足すだけ

<!-- prose impact.rules[R18].legit -->
区切りの途中で止まると、その区切り（最大 2 GB）の通信が無駄になる

<!-- prose impact.rules[R17].legit -->
機器の空きが無くなると送れなくなる（no_space）

<!-- prose impact.rules[R19].legit -->
後で元の保管庫が見つかっても、そこへは送られず、12 か月の外し方も走らない。要らなければ本人が機器で手で消す（サブコマンドが示す）

<!-- prose impact.findings[IMP-01].title -->
送れていないことに、状態を開くまで気づけない

<!-- prose impact.findings[IMP-01].text -->
保管先の URL やパスワードの誤り・機器の停止・サービスのアカウントから機器へ届かないこと・控えた保管庫が見えないこと（repo_missing）・C: が狭くて送れないことは、どれも状態の API とログにしか出ない。本人が開かなければ、火事の後に初めて写しが古いと分かる

<!-- prose impact.findings[IMP-02].title -->
鍵を替えた後、前の保管庫は前の紙でしか開けないが、案内は前の紙を 30 日残すとだけ言う

<!-- prose impact.findings[IMP-02].text -->
--replace の案内は前の保管庫を 12 か月残すと言いつつ、前の紙は 30 日残せばよいと読める。案内どおりにすると、替える前の履歴を開けなくなる

<!-- prose impact.findings[IMP-03].title -->
拠点内の暗号化を入れたまま前のバージョンへ戻すと、戻した間の組は外付けに平文で書かれる

<!-- prose impact.findings[IMP-03].text -->
前のバージョンは暗号化の設定を読まないので、選んだ外付けに平文の組を取る。更新が落ちてインストーラが自動で戻したときも起き、本人が暗号化を選んだ外付けに、知らないうちに平文が出る

<!-- prose impact.findings[IMP-04].title -->
私設網の範囲・昼の速さ・単価を替えるサブコマンドが無い

<!-- prose impact.findings[IMP-04].text -->
既定は設定で替えられるが、その設定を書くサブコマンドが無い。Tailscale 以外の私設網の本人は、管理者の権限で server.json を手で書き換えるまで送れない

<!-- prose impact.findings[IMP-05].title -->
本文を消す確認の文は、拠点外の写しに残ることを挙げない

<!-- prose impact.findings[IMP-05].text -->
「消えずに残るもの」の並びに拠点外の写しが無く、並びが全部に見える。本人が Q5 で出さない側を選んだ

<!-- prose impact.findings[IMP-06].title -->
サーバとインストーラが server.json を同時に書くと、片方の値が消えうる

<!-- prose impact.findings[IMP-06].text -->
サーバは秘密を書き戻し、インストーラは保管先を書く。どちらも読み直して書くが、重なったときの順は決めていない

<!-- prose impact.findings[IMP-07].title -->
子プロセスを 1 つの部品に集めるので、ST30 の写しの道具の起こし方も移す

<!-- prose impact.findings[IMP-07].text -->
ST30 の実装と移行の前の退避は、それぞれの場所で PostgreSQL の道具を起こしている。この Story の検査を通すには、それを spawn.rs へ移す

<!-- prose impact.findings[IMP-09].title -->
ST62 の配る物だけを見る脆弱性の検査に、restic が入るか分からない

<!-- prose impact.findings[IMP-09].text -->
ST62 は配る物の依存を THIRD-PARTY-NOTICES の見出しとロックファイルで突き合わせる。restic は別の lock に版を持つので、その検査から漏れうる

<!-- prose impact.findings[IMP-10].title -->
名前を引いて範囲を確かめた後、restic が名前を引き直す

<!-- prose impact.findings[IMP-10].text -->
サーバが確かめた IP アドレスに送り先を固定する決めが無い。確かめた後に名前が範囲の外を指すと、restic は HTTP で rest-server のパスワードを外へ出しうる

<!-- prose impact.findings[IMP-08].title -->
時計が先へ進んだ後に送れない週が続くと、12 か月より古い写しが長く残る

<!-- prose impact.findings[IMP-08].text -->
時計が進んだ回の後は、送れた組が 52 になるまで古い写しを外さない。送れない週が多いほど、消した本文を含む古い写しが長く残る

<!-- prose impact.findings[IMP-11].title -->
時計が 12 か月未満先へ狂ったまま送り続けると、拠点外の履歴が早く縮む

<!-- prose impact.findings[IMP-11].text -->
守るのは狂った回に境目をまたいだ写しだけなので、狂ったままの週ごとに、およそ 1 つずつ写しが本来より早く外れる。外した写しは戻せない。Q14 で本人が受け入れたのは長く残る側で、こちらは数え方（D23（仮））から出る

<!-- prose impact.findings[IMP-12].title -->
保管先の URL を替えると、前の保管庫は外されず、知らされないまま残る

<!-- prose impact.findings[IMP-12].text -->
URL を替えた後の最初の送りは初めて繋ぐのと同じに扱うので、前の URL の保管庫へはもう送らず、12 か月の外し方も走らない。offsite-dest は URL を替えるときに前の保管庫の場所も、手で消す案内も示さない（off と offsite-repo new は示す）

<!-- prose impact.scope.covers[0].text -->
Windows のサーバの毎週の完全を、私設網の中の本人の機器の rest-server へ送ること

<!-- prose impact.scope.covers[1].text -->
拠点内の組の暗号化の入れ切りと、紙の鍵で解くこと

<!-- prose impact.scope.preconditions[0].text -->
本人が自宅の外の機器で rest-server を起こし、私設網（既定は Tailscale）で届くようにしてある

<!-- prose impact.scope.preconditions[1].text -->
送るのは、確かめの通った完全の組だけ

<!-- prose impact.scope.preconditions[2].text -->
拠点内の暗号化は、サーバが鍵を持つときだけ入る

<!-- prose impact.scope.preconditions[3].text -->
サーバが起こす実行ファイルは PostgreSQL の道具と restic だけ。restic を起こすのは送る・確かめる・消すときだけ

<!-- prose impact.scope.preconditions[4].text -->
12 か月の外し方は送れて確かめの通った回にだけ働く。保管庫の外は消さない

<!-- prose impact.scope.preconditions[5].text -->
状態の API の拠点外の欄は、画面にログインしているときだけ読める

<!-- prose impact.scope.preconditions[6].text -->
鍵を端末に示すのは offsite-key new の 1 回だけ。サーバに渡すのは打ち直しが合ったときだけ

<!-- prose impact.scope.preconditions[7].text -->
置き場を選べるのは、権限を付けられるドライブの文字のフォルダだけ（ST30 のまま）

<!-- prose impact.scope.preconditions[8].text -->
offsite-repo new の引き継ぎのファイルは、サーバのサービスのアカウントと管理者だけが読め書ける。rest-server には繋がない

<!-- prose impact.scope.excludes[0].text -->
毎日の増分の送信・クラウドの保管先・画面の帯と通知

<!-- prose impact.scope.excludes[1].text -->
戻す命令と戻す練習（ST32）・Linux の配るサーバ（ST60）

<!-- prose impact.scope.excludes[2].text -->
設定のファイルと鍵を送ること

<!-- prose impact.scope.residual[0].text -->
送れていないことに状態を開くまで気づけない（IMP-01）

<!-- prose impact.scope.residual[1].text -->
PC が乗っ取られると写しを消されうる（Q8）

<!-- prose impact.scope.residual[2].text -->
消した本文が写しにふつう 12 か月残る（Q5。PC を止めた・時計が進んだ回の守りの間はそれより長い）

<!-- prose impact.scope.residual[3].text -->
機器を入れ替えた後は、本人が offsite-repo new を走らせるまで拠点外へ送らない（Q12）

