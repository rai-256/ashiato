# ST30 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
本人が何もしなくても、サーバの PC の中に毎日バックアップが取れ、30 日分が残るようになる。DB の壊れ・誤操作・壊れた移行の後に、取った日の状態へ戻す材料ができる。戻す命令と PC の外への写しは、まだ無い。

<!-- prose impact.overview -->
サーバが毎日 2:00 に DB と原本と書庫の写しを同じ PC の中へ写し、30 日前の日に戻せる分を残す（最長およそ 37 日）。戻す命令と PC の外への写しはまだ無く、C: のドライブの故障からは守らない。できなくなることとして、37 日より前の状態には戻せず、空きの足りない PC では取れないまま本人が気づかないことがある。

<!-- prose impact.problem -->
いま写しは更新の直前の退避だけで、DB の壊れ・誤操作・更新と関係ない壊れの後に、溜めた記録を取り戻せない。

<!-- prose uses[U1].title -->
壊れた移行の後に、前の日の状態へ戻す

<!-- prose uses[U1].trigger -->
更新の後、画面の 1 日の記録が一部おかしい。前の日の夜まではちゃんと見えていた。前の日の状態に戻したい。

<!-- prose uses[U1].outcome -->
前の日の 2:00 の状態に戻せる。その後に届いた記録と、その後に本文ごと消した記録の扱いは手順の注意を読んで決める

<!-- prose uses[U1].without -->
移行の前の退避（その更新の直前の 1 つ）しか無く、それより前の日や、更新と関係ない壊れからは戻せない

<!-- prose uses[U1].steps[0].do -->
画面にログインしたまま GET /backup-status を開く

<!-- prose uses[U1].steps[0].see -->
最後に取れた組が今日の 2:00 の「増分」、組の数が 31 などの JSON

<!-- prose uses[U1].steps[1].do -->
docs/backup-restore.md の手順を開き、戻したい日の組と、それが依る日曜の完全を選ぶ

<!-- prose uses[U1].steps[1].see -->
組の置き場の日付つきのフォルダと、目録の「依る組」

<!-- prose uses[U1].steps[2].do -->
手順のとおりに組み直しの命令を打ち、DB と原本を入れ替え、設定を退けてインストーラの repair を走らせる

<!-- prose uses[U1].steps[2].see -->
前の日の 2:00 の記録が見える画面。携帯と PC には合言葉の入れ直しが要る

<!-- prose uses[U2].title -->
バックアップが取れているかを確かめる

<!-- prose uses[U2].trigger -->
PC を夜に止める日が多い。ちゃんとバックアップが取れているのか気になった。

<!-- prose uses[U2].outcome -->
夜に止めても朝に取れていると分かる。no_space なら C: の空きを作る

<!-- prose uses[U2].without -->
いまは毎日の写しが無く、確かめる対象そのものが無い

<!-- prose uses[U2].steps[0].do -->
朝に PC を起こし、10 分後に GET /backup-status を開く

<!-- prose uses[U2].steps[0].see -->
最後に取れた組の時刻が今朝の起動の 10 分後、種類「増分」

<!-- prose uses[U2].steps[1].do -->
失敗があれば last_failure を見る

<!-- prose uses[U2].steps[1].see -->
失敗の種類 no_space（空きが足りない）など

<!-- prose walkthroughs[W1].title -->
毎日取れているときに残る組

<!-- prose walkthroughs[W1].scene -->
本人が毎日 PC を動かしていて、ある水曜の 2:00 の回が取れた。どの組が残り、どれが消えるか。

<!-- prose walkthroughs[W1].why -->
増分は前の日の増分に依る。間の 1 つを抜くと、後の日の組み直しを道具が断る（premises P8 の実測）ので、消すのは鎖ごとになり、残る期間は最長でおよそ 37 日になる。

<!-- prose walkthroughs[W1].figure.caption -->
水曜の回が終わった後（日数は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
30 日前の日に戻すには日曜の完全から順に要るので、33 日前の完全も残る

<!-- prose walkthroughs[W1].cases[1].result -->
鎖ごと消える。この日々の状態には戻せなくなる

<!-- prose walkthroughs[W1].exceptions[0].text -->
説明用の値。実際の組の日付は確かめていない

<!-- prose walkthroughs[W1].exceptions[1].text -->
移行の前の退避は消さない

<!-- prose walkthroughs[W2].title -->
時計が 40 日進んだ

<!-- prose walkthroughs[W2].scene -->
サーバの PC の時計が何かの拍子に 40 日先へ進み、そのまま 2:00 の回が走った。

<!-- prose walkthroughs[W2].why -->
時計のまま消すと、40 日進んだ回で最新の 1 組の外がまとめて消える。前回の取れた組の時刻と比べ、ありえない飛びの回は消さない。

<!-- prose walkthroughs[W2].figure.caption -->
前回の取れた組から見た今の時計（日数は説明用）

<!-- prose walkthroughs[W2].cases[0].result -->
取るが、前からあった組は全部残る。時計を直して次の組が取れれば、元どおり消す

<!-- prose walkthroughs[W2].cases[1].result -->
前回から 2 日を超えて先なので、その回だけ消すのを見送る。次の日は消す

<!-- prose walkthroughs[W2].exceptions[0].text -->
説明用の値

<!-- prose walkthroughs[W3].title -->
C: の空きが少ない PC

<!-- prose walkthroughs[W3].scene -->
C: が 256 GB の PC で、原本の置き場が大きくなって空きが 30 GB になった。最初の完全を取ろうとする。

<!-- prose walkthroughs[W3].why -->
バックアップが空きを使い切ると DB と原本が書けなくなるので、余白が残らない回は取らない。古い組を先に消して空けることもしない。

<!-- prose walkthroughs[W3].figure.caption -->
取る前の見積もり（大きさは説明用）

<!-- prose walkthroughs[W3].cases[0].result -->
毎日 3 回 no_space で落ち、一度も組ができない。状態の口を読むまで本人は気づかない（IMP-01）

<!-- prose walkthroughs[W3].cases[1].result -->
次の 2:00 か再試行で完全が取れ、その後は増分で小さく済む

<!-- prose walkthroughs[W3].exceptions[0].text -->
説明用の値。本人の C: の大きさと空きは確かめていない

<!-- prose model.caption -->
この Story が回すもの

<!-- prose sections.makes.tldr -->
サーバが毎晩、DB と写真の原本を同じ PC の中へ写し、30 日分を残すようにする。

<!-- prose sections.change.tldr -->
サーバの PC に毎日の組が溜まり、インストーラが DB に写しの設定と役割を足す。

<!-- prose sections.lost.tldr -->
本文ごと消した痕跡が毎晩の書き直しの後も組の中に最長 37 日残るようになる。

<!-- prose sections.uses.tldr -->
壊れた移行や誤操作の後に、手で打つ手順で前の日の 2:00 の状態へ戻せる。

<!-- prose sections.watch.tldr -->
消すのは鎖ごとで最長 37 日残り、時計が狂った回は消さず、空きが足りなければ取らない。

<!-- prose sections.findings.tldr -->
重大な判断事項は無い。中くらいが 3 件（取れなくても気づかない・入れ直した後・印を忘れて戻した後）ある。

<!-- prose sections.rest.tldr -->
拠点外・戻す命令・知らせる帯は作らない。名前や部品の細部は AI に任せた。

<!-- prose features[take].summary -->
平日 2:00 は増分、日曜 2:00 は完全

<!-- prose features[take].tldr -->
毎日 2:00 に前の回からの変わった分を取り、日曜は全体を取る。逃したら起動の後に 1 回取る。

<!-- prose points[take.1].text -->
毎日 2:00（日本時間）に増分を、日曜 2:00 に完全を取る。日曜は増分を取らない。開発版は 2:30 に取る

<!-- prose points[take.2].text -->
DB の増分は 1 つ前の組の目録に対して取り、完全と増分を順に組み直すと取った時点の DB になる

<!-- prose points[take.3].text -->
2:00 に止まっていたら、起動から 10 分後に 1 回取る。眠りから覚めたときは 1 分以内に取る。何日逃しても 1 回

<!-- prose points[take.4].text -->
日曜の完全を逃した・前の目録が読めない・DB の変更の要約が切れた（10 日止まった）・確かめが通らなかった・手で戻した後は、平日でも完全を取る

<!-- prose points[take.5].text -->
前の回が走っている間・更新の途中・夜 3:30 の書き直しの間は始めない。書き直しの側もバックアップの間は待つ

<!-- prose points[take.6].text -->
失敗した回の後は 1 時間空け、1 日 3 回まで試す。3 回とも落ちた日は、次の日の 2:00 まで取らない

<!-- prose points[take.7].text -->
途中で止まった回の続きは、写し終えた原本を写し直さない。書き終えた印（目録）の無い組は取れた回に数えず、次の回が片付ける

<!-- prose features[copy].summary -->
サーバを止めず、DB を先に写す

<!-- prose features[copy].tldr -->
取っている間も記録と原本は受け取り続ける。写すのは DB と原本と書庫の写しだけ。

<!-- prose points[copy.1].text -->
取っている間もサーバは止まらず、携帯と PC からの記録と原本を受け取る

<!-- prose points[copy.2].text -->
1 つの組の中で DB を先に写し、終わってから原本と書庫の写しを写す。書いている途中の原本（.incoming）は写さない

<!-- prose points[copy.3].text -->
写すのは DB・原本の置き場・書庫の写しの置き場。書き出し・移行の前の退避・取り込み待ち・設定のファイルは写さない

<!-- prose features[media].summary -->
変わらない原本は前の週と共有する

<!-- prose features[media].tldr -->
原本は増えた分だけを写し、毎週の完全では変わらない原本を前の週の写しと共有する。

<!-- prose points[media.1].text -->
増分の組は、前の回から増えた原本だけを写し、消えたファイル（書庫の確認待ちの写しなど）は一覧に記す

<!-- prose points[media.2].text -->
毎週の完全では、中身が同じ原本を前の完全の写しと共有する。共有できない置き場では写す。どの組も、自分が指す原本を全部持つ

<!-- prose points[media.3].text -->
共有した中身が壊れると、その原本はどの週の写しからも戻せない。元の原本の置き場のファイルとは共有しないので、元の壊れは写しに及ばない

<!-- prose features[keep].summary -->
日付で数え、鎖ごと消す

<!-- prose features[keep].tldr -->
30 日前の日に戻せる組を残し、それより前の鎖を丸ごと消す。最長でおよそ 37 日分が残る。

<!-- prose points[keep.1].text -->
回が終わるたびに、30 日前の日より前の鎖を丸ごと消す。30 日前の日を含む鎖は丸ごと残るので、最長でおよそ 37 日分が残る

<!-- prose points[keep.2].text -->
最新の完全とそれに続く増分は、期間を過ぎても消さない。PC が 50 日止まっていても 1 組は残る

<!-- prose points[keep.3].text -->
時計が前回の取れた組より前か、前回から 2 日を超えて先なら、その回は古い組を消さない（取るのは止めない）。理由は状態とログに出る

<!-- prose points[keep.4].text -->
時計が戻っていた間の組は、1 つ前の組の時刻で日付を数える。時計が直ってから 31 日経てば鎖ごと消える

<!-- prose points[keep.5].text -->
移行の前の退避（backups\pre-migrate）はこの規則で消さない。空きを作るために新しい組を消すこともしない

<!-- prose features[space].summary -->
余白が残らない回は取らない

<!-- prose features[space].tldr -->
取った後にドライブの 10 % か 20 GB の大きい方が残らない回は、取らずに失敗として残す。

<!-- prose points[space.1].text -->
取る前に、写す見込みの大きさを足しても余白（ドライブの 10 % と 20 GB の大きい方）が残るかを見る。残らなければ取らず、失敗 no_space を残す

<!-- prose points[space.2].text -->
最初の完全には、原本の置き場 1 つ分と DB の写しと余白の空きが要る。本人の C: の空きは確かめていない

<!-- prose features[status].summary -->
状態の口とログだけ

<!-- prose features[status].tldr -->
結果はログインが要る口 GET /backup-status とログに出る。画面の帯と通知は作らない。

<!-- prose points[status.1].text -->
GET /backup-status が、最後に取れた組・最後の失敗・組の数と大きさ・消さなかった回・写しの無い確認待ちの数を返す。ログインが要る

<!-- prose points[status.2].text -->
失敗と消さなかった理由は決まった語だけで返し、ログにも 1 回 1 行で同じ語を残す。記録の値・ファイル名・合言葉は出さない

<!-- prose points[status.3].text -->
組の記録は DB の表でなく、組のフォルダの目録と置き場の status.json に持つ。DB を戻しても組の記録は戻らない

<!-- prose features[restore].summary -->
戻す命令は作らず、試験で確かめる

<!-- prose features[restore].tldr -->
本人が使う戻す命令は作らない。取った組から組み直せることを、本物の PostgreSQL 17 で確かめる。

<!-- prose points[restore.1].text -->
どの組からも、その組と依る組だけでDB と原本と書庫の写しを取った時点の中身に組み直せる。依る組が欠けていれば組み直さない

<!-- prose points[restore.2].text -->
組から戻すと、その組を取った後に本文ごと消した記録の本文が戻り、その後の消去の記録と書き出しの台帳は戻らない。戻す手順の ST32 と拠点外の ST31 へ申し送る

<!-- prose points[restore.3].text -->
DB を戻すと役割の合言葉は取った時点のものになる。設定のファイルを退けてからインストーラの repair で揃え直し、携帯と PC に合言葉を入れ直す

<!-- prose points[restore.4].text -->
組み直した後、写しの無い書庫の確認待ちを数えて状態に出し、消さない

<!-- prose features[install].summary -->
変更の要約と写しの役割を足す

<!-- prose features[install].tldr -->
インストーラが DB の設定と写しだけを取る役割を足し、既に入れた環境へは更新で届ける。

<!-- prose points[install.1].text -->
初めてのインストール・更新・走らせ直しで、DB の設定に変更の要約（summarize_wal = on）と写しだけを取る役割 ashiato_backup が無ければ足す

<!-- prose points[install.2].text -->
写しの役割は複製と接続だけを持ち、記録の表の権限を持たない。実行時の役割には複製の権限を与えない

<!-- prose points[install.3].text -->
合言葉はインストールごとに乱数で作り、設定のファイルに書き終えてから役割を作る。役割だけあって合言葉が無ければ新しい合言葉で揃え直す。出力とログに出さない

<!-- prose points[install.4].text -->
更新と走らせ直しでは、管理者として繋ぐために一時の接続の規則で DB を起こす。終わる前にそれを消し、いつもの規則と待ち受けで起こし直す

<!-- prose points[install.5].text -->
組の置き場は C:\ProgramData\ashiato\backups\sets（開発版は sets-dev）。サーバのサービスだけが書け、それと本人だけが読める

<!-- prose points[install.6].text -->
同梱の PostgreSQL に pg_basebackup・pg_combinebackup・pg_verifybackup を足す（同じ EDB の zip にある）

<!-- prose impact.scenarios[S1].result -->
40 日前の日の組は無い。残る最も古い組も壊れた後のもの

<!-- prose impact.scenarios[S1].lost -->
壊れる前の状態に戻すこと

<!-- prose impact.scenarios[S2].result -->
毎日 3 回 no_space で落ち、組は 1 つもできない。画面にも通知にも出ない

<!-- prose impact.scenarios[S2].lost -->
壊れたときに戻すこと

<!-- prose impact.scenarios[S3].result -->
サーバが DB に繋げないことがある。設定を退けて repair を走らせ、携帯と PC に合言葉を入れ直す

<!-- prose impact.scenarios[S3].lost -->
戻した直後にそのまま使うこと

<!-- prose impact.scenarios[S4].result -->
写しの無い確認待ちの数が状態に出る。消さない

<!-- prose impact.scenarios[S4].lost -->
その確認待ちを元の写しで進めること

<!-- prose impact.scenarios[S5].result -->
別の印の塊として summarize_wal を足し、役割を作って DB を起こし直す。失敗したら前の版へ戻る

<!-- prose impact.scenarios[S5].lost -->
この分析では見つけていない

<!-- prose impact.rules[R1].legit -->
37 日より前に起きた壊れに後から気づいた本人は、その前の日へ戻せない

<!-- prose impact.rules[R2].legit -->
空きの少ない PC の本人は、組が 1 つもできず、気づくのは状態の口を読んだとき

<!-- prose impact.rules[R3].legit -->
止めるのは消すことだけで、取るのは止めない

<!-- prose impact.rules[R4].legit -->
3 回とも一時の失敗で落ちた日は、その日の組ができない。次の日の 2:00 には取る

<!-- prose impact.rules[R5].legit -->
鎖の途中の 1 組が後から壊れると、その後の日々へは次の完全まで戻せない

<!-- prose impact.rules[R6].legit -->
戻した後に repair と合言葉の入れ直しが要る（手順はある）

<!-- prose impact.rules[R7].legit -->
本人はログインして読める

<!-- prose impact.rules[R8].legit -->
この分析では見つけていない

<!-- prose impact.rules[R9].legit -->
この分析では見つけていない

<!-- prose impact.rules[R11].legit -->
この分析では見つけていない（条件に当たれば完全に落とす）

<!-- prose impact.rules[R12].legit -->
この分析では見つけていない

<!-- prose impact.rules[R10].legit -->
この分析では見つけていない

<!-- prose impact.findings[IMP-01].title -->
取れない状態が続いても、本人は気づかない

<!-- prose impact.findings[IMP-01].text -->
失敗は状態の口とログにだけ出る。空きが足りない・確かめが通らない・DB を入れ直した後（IMP-03）など、同じ理由で落ち続けると組ができないまま日が過ぎ、本人は口を読むまで知らない

<!-- prose impact.findings[IMP-03].title -->
DB を入れ直した後、増分が断られ続けるかもしれない

<!-- prose impact.findings[IMP-03].text -->
DB の置き場を消して入れ直しても組の置き場は残る。新しい DB が前の組の終わりの位置を越えて書き進んでいると、完全に落とす条件に当たらず、毎回増分を選ぶ

<!-- prose impact.findings[IMP-04].title -->
印を置かずに戻すと、分かれた歴史が気づかないうちに混ざる

<!-- prose impact.findings[IMP-04].text -->
戻した DB が前の組の終わりの位置を書き越えると、増分は受け付けられ組み直しも通る。防ぐのは手で戻す手順が置く「戻した」の印 1 つだけ

<!-- prose impact.findings[IMP-02].title -->
走っている ch26・st61 と、同梱の道具と CI の更新の試験がぶつかる

<!-- prose impact.findings[IMP-02].text -->
走っている ch26 は同梱の PostgreSQL を 17.12 へ上げ、実行ファイルの一覧は変えないとしている。ST30 は同じ行に 3 つ足し、確かめは 17.6 で行った

<!-- prose impact.scope.covers[0].text -->
サーバの PC の中（拠点内）の、DB・原本の置き場・書庫の写しの置き場の毎日と毎週の組

<!-- prose impact.scope.covers[1].text -->
インストール・更新・走らせ直し・repair で整える DB の設定と写しの役割

<!-- prose impact.scope.preconditions[0].text -->
取るのはサーバが動いている間だけ。PC が止まっていれば、起動の後に 1 回だけ取り直す

<!-- prose impact.scope.preconditions[1].text -->
増分は 1 つ前の取れた回に対してだけ取る。条件に当たれば完全に落とす

<!-- prose impact.scope.preconditions[2].text -->
空きが余白を残せる回だけ取る

<!-- prose impact.scope.preconditions[3].text -->
時計が正しいと見える回だけ古い組を消す

<!-- prose impact.scope.preconditions[4].text -->
取れた回に数えるのは目録のある組だけ

<!-- prose impact.scope.preconditions[5].text -->
組み直しは、その組と依る組が揃っているときだけ

<!-- prose impact.scope.preconditions[6].text -->
状態の口はログインしているときだけ読める

<!-- prose impact.scope.preconditions[7].text -->
インストーラは足りないときだけ足し、移行はインストールのときだけ当てる

<!-- prose impact.scope.preconditions[8].text -->
配布物は要るものだけを持つ

<!-- prose impact.scope.excludes[0].text -->
書き出し・移行の前の退避・取り込み待ち・設定のファイルは写さない

<!-- prose impact.scope.excludes[1].text -->
移行の前の退避は保持で消さない

<!-- prose impact.scope.excludes[2].text -->
C: のドライブの故障（拠点外の ST31 まで守らない）

<!-- prose impact.scope.excludes[3].text -->
Linux の配るサーバ

<!-- prose impact.scope.residual[0].text -->
取れない日が続いても、本人は状態の口を読むまで知らない（IMP-01）

<!-- prose impact.scope.residual[1].text -->
印を置かずに戻すと、分かれた歴史が混ざりうる（IMP-04）

<!-- prose impact.scope.residual[2].text -->
戻すと、組を取った後に消した本文が戻る（Q6 の申し送り）

