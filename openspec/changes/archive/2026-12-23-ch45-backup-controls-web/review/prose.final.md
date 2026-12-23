# CH45 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
本人が拠点内と拠点外のバックアップを PC の前に行かずに、携帯や PC のブラウザの設定画面から操作できる。いつ取るか、取るか止めるか、どこへ置くか・送るかを自分で決め、切っている間もそれを忘れずにいられる。

<!-- prose impact.overview -->
拠点内のバックアップの予定・入切・今すぐ取る、拠点外への送りの入切・今すぐ送る、置き場・暗号化・送り先を、携帯や PC のブラウザの設定画面から変えられるようになる。切っている間は帯に出し続け、7 日を超えたら通知を出す。切っている間も古い写しは消し続けるので、切っておくだけでは古い組は残らない。毎日より少ない頻度・フォルダまでの置き場・鍵の作成は画面ではできない。

<!-- prose impact.problem -->
今は予定が毎日 2:00 に固定で、置き場・暗号化・送り先は PC の前でインストーラのサブコマンドを走らせないと変えられない。外付けの入れ替えや一時停止のために本人が PC の前に行く必要があり、止める手段も無い。

<!-- prose uses[U1].title -->
外付けを入れ替える間だけ止め、終わったら新しい外付けへ取る

<!-- prose uses[U1].trigger -->
外付けのドライブが古くなり、週末に新しい物へ入れ替えたい。入れ替えている間に半端な組を取りたくない。

<!-- prose uses[U1].outcome -->
入れ替えの間は取らず、新しい外付けに最初の完全ができたことを携帯で確かめられる。前の外付けの組は、手で消すまで残っていると分かる

<!-- prose uses[U1].without -->
PC の前で `backup-dir` を走らせる。止める手段は無く、外付けを外している間は既定の置き場へ取りにいく

<!-- prose uses[U1].steps[0].do -->
携帯で設定画面を開き、バックアップの節の「拠点内」タブで入切を切りにして「保存」

<!-- prose uses[U1].steps[0].see -->
「この変更にはログインのパスワードが要ります」と入力が出る

<!-- prose uses[U1].steps[1].do -->
ログインのパスワードを入れて「保存」

<!-- prose uses[U1].steps[1].see -->
状態の 1 行目が「拠点内: 切っています（12/13 10:00 から）」になり、どの頁にも帯が出る

<!-- prose uses[U1].steps[2].do -->
PC に新しい NTFS の外付けを挿し、置き場の一覧で「E:（NTFS・空き 1800 GB / 1863 GB・外付け）」を選び、入切を入れにして「保存」

<!-- prose uses[U1].steps[2].see -->
置き場を変えるのでパスワードを聞かれ、保存すると「保存しました。次の回から効きます」と、残っている写しに前の置き場が出る

<!-- prose uses[U1].steps[3].do -->
「今すぐ取る」を押す

<!-- prose uses[U1].steps[3].see -->
状態の 1 行目の末尾に「・取っています」。取り終わると「最後に取れた 12/13 10:32（完全）」

<!-- prose uses[U2].title -->
拠点外の機器を移す間だけ送りを止める

<!-- prose uses[U2].trigger -->
実家に置いた rest-server の機器を別の部屋へ移すので、数日つながらない。

<!-- prose uses[U2].outcome -->
移す間の送りの失敗を出さずに止められ、入れ直したら最新の完全が送られたと分かる

<!-- prose uses[U2].without -->
止める手段は無く、つながらない間は送りが失敗し続ける

<!-- prose uses[U2].steps[0].do -->
「拠点外」タブで入切を切りにして、パスワードを入れて保存

<!-- prose uses[U2].steps[0].see -->
状態の 2 行目が「拠点外: 切っています（12/14 09:00 から）」、帯に「拠点外へのバックアップを切っています」

<!-- prose uses[U2].steps[1].do -->
移し終えたら入切を入れにして保存（入れるだけなのでパスワードは聞かれない）

<!-- prose uses[U2].steps[1].see -->
まだ送っていない最新の完全が送られ、2 行目が「拠点外: 最後に送れた 12/14 の完全」になる

<!-- prose walkthroughs[W1].title -->
40 日切っておくと、何が残るか

<!-- prose walkthroughs[W1].scene -->
本人がある時点の組を残しておくつもりで、拠点内のバックアップを切ったまま 40 日置く。

<!-- prose walkthroughs[W1].why -->
切っている間も保持だけの回が 1 日 1 回走り、30 日前の日より前の鎖を消す。最新の鎖は日数に依らず残す（Q7）。

<!-- prose walkthroughs[W1].figure.caption -->
切ってからの置き場の組（日数は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
30 日より古い鎖は消え、切る直前の最新の鎖だけが残る

<!-- prose walkthroughs[W1].cases[1].result -->
期間の中の鎖は全部残り、入れ直した後の最初の予定の時刻から取る

<!-- prose walkthroughs[W1].exceptions[0].text -->
時計が大きく先へ進んだと見える日は消さない

<!-- prose walkthroughs[W1].exceptions[1].text -->
説明用の値。実際の鎖の数と日付は確かめていない

<!-- prose walkthroughs[W2].title -->
切ってから 7 日の通知が鳴る場合と鳴らない場合

<!-- prose walkthroughs[W2].scene -->
本人が拠点内のバックアップを切り、そのまま 8 日が過ぎる。

<!-- prose walkthroughs[W2].why -->
識別子は同じ領域の異常が続く間は同じで、収集アプリは鳴らした種類より重くなったときだけ鳴らし直す。

<!-- prose walkthroughs[W2].figure.caption -->
携帯の収集アプリが一覧を読んだときの動き（日付は説明用）

<!-- prose walkthroughs[W2].cases[0].result -->
7 日を超えたときに音つきの通知が 1 回出る

<!-- prose walkthroughs[W2].cases[1].result -->
同じ識別子で鳴らした重さより重くならないと、7 日を超えても鳴らない

<!-- prose walkthroughs[W2].exceptions[0].text -->
帯にはどちらの場合も出続ける

<!-- prose model.caption -->
CH45 で動くもの

<!-- prose sections.makes.tldr -->
拠点内と拠点外のバックアップを、携帯や PC のブラウザの設定画面から操作できるようにする。

<!-- prose sections.change.tldr -->
固定の 2:00 が選べる予定になり、止める・今すぐ・置き場の変更が画面からできる。

<!-- prose sections.lost.tldr -->
切っておくだけでは古い組は残らない。切っている間は「取れていない」の代わりに「切っている」と出る。

<!-- prose sections.uses.tldr -->
外付けや拠点外の機器を入れ替える間だけ止め、終わったら携帯から入れ直して今すぐ取る。

<!-- prose sections.watch.tldr -->
切る・暗号化を切る・置き場や送り先を変える保存だけ、ログインのパスワードを聞く。

<!-- prose sections.findings.tldr -->
重大な問題は見つけていない。中くらいの 3 件（7 日の通知・前の版へ戻す・repair の後）がある。

<!-- prose sections.rest.tldr -->
毎日より少ない頻度・画面での鍵の作成・前の組を画面から消す、は作らない。

<!-- prose features[schedule].summary -->
増分の頻度と始まりの時刻、完全の曜日を選択肢から選ぶ

<!-- prose features[schedule].tldr -->
拠点内の増分は毎日・12 時間ごと・6 時間ごとから選び、完全は曜日だけを選ぶ。

<!-- prose points[schedule.1].text -->
増分の頻度は「毎日／12 時間ごと／6 時間ごと」、始まりの時刻は日本時間の 0:00〜23:00 の正時、完全は曜日を選ぶ。拠点外へ送るのは毎週の完全の後のまま

<!-- prose points[schedule.2].text -->
予定の時刻は始まりの時刻から間隔ずつ進めた同じ日の時刻。完全の曜日には、始まりの時刻の回だけが完全になる

<!-- prose points[schedule.3].text -->
変えた予定は次の予定の時刻から効く。取っている途中の組は止めず、サーバは起こし直さない

<!-- prose points[schedule.4].text -->
予定を一度も変えていなければ、毎日 2:00・日曜に完全（今と同じ）。開発版は同じ予定から 30 分ずらす

<!-- prose points[schedule.5].text -->
毎日より少ない頻度・正時でない時刻・選択肢の外の値は 400 `invalid_schedule` で拒否し、何も変えない

<!-- prose points[schedule.6].text -->
逃した回の取り直しと失敗の 3 回は「予定の時刻ごと」に数える。6 時間ごとでは、ある時刻で 3 回失敗しても次の時刻からまた取りにいく

<!-- prose points[schedule.7].text -->
予定を変えても、「取れていない」と判定するまでの 50 時間と、時計の守り（前回から 2 日を超えて先なら古い組を消さない）は変わらない

<!-- prose features[onoff].summary -->
拠点内と拠点外を別々に切れる。切っている間も古い写しは消す

<!-- prose features[onoff].tldr -->
拠点内と拠点外を別々に切れる。切っている間も古い写しは 1 日 1 回消し続ける。

<!-- prose points[onoff.1].text -->
拠点内のバックアップと拠点外へ送ることを、別々に入切できる。既定はどちらも入れる。切った時刻を持つ

<!-- prose points[onoff.2].text -->
拠点内を切っている間は、予定の組も取り直しの組も取らない。「今すぐ取る」「今すぐ送る」は 409 `backup_off`

<!-- prose points[onoff.3].text -->
拠点外を切っている間は、毎週の完全の後も、止まった送りの続きも送らない。送り先・パスワード・保管庫の控え・鍵はそのまま残す（送り先を外す PC の命令 `offsite-dest off` とは別）

<!-- prose points[onoff.4].text -->
切ったときに取っている組・送っている区切りは止めずに終わらせ、その後の回を始めない

<!-- prose points[onoff.5].text -->
拠点内だけを切って拠点外を入れたままにすると、送る新しい写しができない。拠点外へ送るためだけに完全は取らない

<!-- prose points[onoff.6].text -->
入れ直すと、入れ直した後の最初の予定の時刻から取る。切っていた間の予定は取り直さない。拠点外を入れ直すと、まだ送っていない最新の完全を 1 つだけ送る

<!-- prose points[onoff.7].text -->
切っている間も、1 日 1 回、始まりの時刻に保持だけの回を走らせ、拠点内は 30 日・拠点外は 12 か月より古い写しを消す。最新の 1 組・1 写しは残す

<!-- prose points[onoff.8].text -->
拠点外を切っていても、保管先と鍵があれば 1 日 1 回 rest-server に繋ぐ（古い写しと送りかけの区切りを外すため）。届かなければ何も外さず、次の日にまた試す

<!-- prose points[onoff.9].text -->
保持だけの回も時計の守りに従う。時計が大きく進んだ・最後に送れた日より前に戻った日は消さない（`clock_ahead`・`clock_behind`）。保持だけの回は「取れていない」の数え始めにも試みの回数にも入れない

<!-- prose points[onoff.10].text -->
入切を置いたファイル（`controls.json`）が読めなければ、予定の組も保持だけの回も走らせず、`backup_unreadable` で知らせる。画面で保存し直せば直る

<!-- prose points[onoff.11].text -->
画面の「切る」は開発用にバックアップを切る設定（`ASHIATO_BACKUP=off`）とは別に扱う。開発用の設定は今のまま、異常も返さない

<!-- prose features[now].summary -->
ボタン 1 つで組を取る。今すぐ送るは新しく完全を取ってから送る

<!-- prose features[now].tldr -->
今すぐ取るは予定と同じ種類の組を、今すぐ送るは新しい完全を取って送る。

<!-- prose points[now.1].text -->
「今すぐ取る」は、その時刻に予定の回を取るとしたら取る種類（ふだんは増分。元が無ければ完全）の組を 1 つ取る

<!-- prose points[now.2].text -->
「今すぐ送る」は新しく完全の組を取り、DB の写しの確かめ（戻して読めるかの検査）が通ったら、それを拠点外へ送る。8:00〜24:00 は送る速さを絞る

<!-- prose points[now.3].text -->
今すぐ送るは予定が増分の時刻でも完全を取る。その週の予定の完全はずらさずに別に取るので、完全が週に 2 つになる

<!-- prose points[now.4].text -->
今すぐの組は予定の回に数えず、予定の時刻をずらさない。最後に取れた組・30 日の保持・増分の鎖には入る

<!-- prose points[now.5].text -->
取っている途中・夜の書き直しの途中・更新の途中は、今すぐのリクエストを待たせて後で取る。待たせている間の次のリクエストは 409 `busy`

<!-- prose points[now.6].text -->
今すぐ送るは、拠点外が未設定（`not_configured`）・拠点外を切っている（`offsite_off`）・送っている途中（`busy`）なら 409 で拒否し、組を取らない。完全が取れない・確かめが通らないときは送らない

<!-- prose points[now.7].text -->
今すぐの失敗（空き不足など）は状態とログに残すが、予定の時刻の試みの回数には数えない

<!-- prose points[now.8].text -->
2 つのエンドポイントは画面のログインが要る。ログインが無ければ 401、収集アプリと衛星の資格情報は 403

<!-- prose features[place].summary -->
置き場はドライブから選び、サーバが作って権限を付ける

<!-- prose features[place].tldr -->
置き場はドライブの一覧から選び、サーバがフォルダを作って既定と同じ権限を付ける。

<!-- prose points[place.1].text -->
置き場はサーバから見えるドライブの一覧から選ぶ。選べるのは NTFS・ReFS の、ネットワークでない、読めるドライブ。C:（状態の置き場と同じドライブ）も選べるが「ドライブの故障は守りません」と出る

<!-- prose points[place.2].text -->
選んで保存すると、サーバが `X:\ashiato-backups\sets` を作り、既定の置き場と同じ権限（書けるのはサーバだけ、読めるのはサーバと本人だけ）を付けて読み返し、印 `place.json` を置く

<!-- prose points[place.3].text -->
サーバが作った置き場の持ち主はサーバのサービスになる（インストーラが作ると管理者）。PC の `backup-dir` はこの持ち主も受け、選び直すと管理者に付け替える

<!-- prose points[place.4].text -->
権限を付けられない（exFAT・FAT32）・印の無い中身がある・持ち主が他の利用者・値の形が違う置き場は 400 `place_unusable` で拒否し、この回に作ったフォルダだけを消す

<!-- prose points[place.5].text -->
フォルダまで選ぶ置き場は画面では選べず、PC の `ashiato-setup.exe backup-dir <フォルダ>` で選ぶ。そうして選んだ場所は、画面にそのまま出る

<!-- prose points[place.6].text -->
拠点内の組の暗号化を画面で入切できる。入れても切っても前に取った組は書き換えない。鍵がサーバに無ければ入れられない（409 `no_key`）。拠点外はいつも暗号化

<!-- prose points[place.7].text -->
拠点外の送り先の URL と rest-server のパスワードを画面で打てる。保存したパスワードは画面・API・ログ・読み出しの記録に出さず、持っていることだけを返す。空欄で保存しても変えない

<!-- prose points[place.8].text -->
置き場や送り先を変えても、前の置き場の組・元の保管庫は消さない。前の置き場は組が無くなれば一覧から外れ、元の保管庫は本人が「片付けた」を押すまで出し続ける

<!-- prose points[place.9].text -->
「片付けた」は一覧から行を外すだけで、保管庫には繋がない。中身は本人が機器で手で消す。ログインが要る

<!-- prose points[place.10].text -->
設定のファイルを指さずに起こしたサーバ（開発の形）では、置き場・暗号化・送り先は 409 `not_changeable` で変えられない。予定と入切は変えられる

<!-- prose features[screen].summary -->
状態 2 行とタブ。守りの弱まる保存だけパスワードを聞く

<!-- prose features[screen].tldr -->
状態を 2 行で出し、拠点内と拠点外をタブで切り替え、タブごとの「保存」1 つで確定する。

<!-- prose points[screen.1].text -->
設定画面の全記録の書き出しの節の次にバックアップの節を置く。先頭に拠点内と拠点外の状態を 1 行ずつ出し、その下の「拠点内」「拠点外」のタブで操作する

<!-- prose points[screen.2].text -->
保存はタブごとに 1 つ（`PUT /backup/settings/local`・`/offsite`）。1 回のリクエストの値は、全部変わるか何も変わらないかのどちらか

<!-- prose points[screen.3].text -->
保存する値に「切る・暗号化を切る・置き場を変える・送り先の URL かパスワードを変える」が 1 つでも含まれるときだけ、ログインのパスワードを打ち直す。入れる・暗号化を入れる・予定は聞かない

<!-- prose points[screen.4].text -->
パスワードの失敗は、ログインなど画面のパスワードを照らすエンドポイントと合わせて数える。回数の制限を超えると、正しいパスワードでも 429 で断る

<!-- prose points[screen.5].text -->
暗号化の鍵がサーバに無ければ、拠点外は「設定されていません」と出て、PC で鍵を作る命令（`offsite-key new`）を案内する。鍵は画面で作らず、打ち込まず、出さない（指紋だけ）

<!-- prose points[screen.6].text -->
暗号化を入れたまま鍵を失っても、暗号化を切ることだけは画面でできる

<!-- prose points[screen.7].text -->
rest-server のパスワードの入力は文字を出さず、ブラウザに保存させない指定（`autocomplete="off"`・ログインの名前の欄を置かない）にする。ブラウザが実際に保存を提案しないかは確かめていない

<!-- prose points[screen.8].text -->
切っている側のタブの先頭に「切っています（<日時> から）」を出し、今すぐのボタンを押せない形にする。拠点内だけを切ると、拠点外の行に「送る新しい写しがありません」と出る

<!-- prose points[screen.9].text -->
保存が断られたら理由を 1 行で出し、打ったパスワードを空にし、変えた値は残す。保存していない値はタブを切り替えても残る

<!-- prose points[screen.10].text -->
置き場の一覧では、選べないドライブを理由つきで押せない形にし、置き場の下に `backup-dir` の案内を出す。残っている写し（前の置き場・元の保管庫）も節の中に出し続ける

<!-- prose points[screen.11].text -->
360 px の幅で横にスクロールさせず、押せる所は 24 px 以上、キーボードだけで操作できる

<!-- prose points[screen.12].text -->
状態の API（`GET /backup-status`）は欄を足すだけ（入切・予定・次の回・今すぐ・保持だけの回）。設定を変えた回は、変えた項目の名前だけを `settings_changed` としてログに残す

<!-- prose features[alerts].summary -->
切るとすぐ帯に出し、7 日を超えたら OS の通知を 1 回出す

<!-- prose features[alerts].tldr -->
切っている間は帯に出し続け、7 日を超えたら携帯と PC に通知を 1 回出す。

<!-- prose points[alerts.1].text -->
拠点内を切っている間は、サーバの異常の一覧に「取れていない」の代わりに `backup_off` を返す。拠点外は新しい領域 `offsite` に `offsite_off` を返す

<!-- prose points[alerts.2].text -->
切ってから 7 日を超えると、同じ識別子のまま種類が `_long` に変わり、携帯と PC の収集アプリ（PC の収集アプリが止まっていれば見張り）が音つきの通知を 1 回出す

<!-- prose points[alerts.3].text -->
画面の帯は、切った直後からどの頁にも「拠点内のバックアップを切っています（<日時> から取っていません。…）」を出す

<!-- prose points[alerts.4].text -->
拠点内だけを切っているときの「拠点外へ送る新しい写しがありません」（`offsite_no_source`）は帯だけに出し、通知しない（同じことで 2 回鳴らさない）

<!-- prose points[alerts.5].text -->
入れ直すと「切っている」は直ったとして消え、その後 50 時間は、切っていたことを理由に「取れていない」を返さない

<!-- prose points[alerts.6].text -->
拠点外の保管先か鍵が無ければ、拠点外は使っていないとみなし、領域 `offsite` には何も返さない

<!-- prose points[alerts.7].text -->
前の版の収集アプリは新しい種類を知らずに飛ばすので、帯にだけ出て通知は出ない

<!-- prose features[coexist].summary -->
画面と PC の命令は同じ設定を読み書きする。予定と入切は別のファイルに置く

<!-- prose features[coexist].tldr -->
画面と PC の命令は同じ設定を読み書きし、予定と入切は repair で消えないファイルに置く。

<!-- prose points[coexist.1].text -->
画面の保存とインストーラのサブコマンド（`backup-dir`・`backup-encrypt`・`offsite-dest`）は、`settings\server.json` の同じ項目を、書く直前に読み直して自分の項目だけを書く。PC の命令は今のまま使える

<!-- prose points[coexist.2].text -->
予定・入切と切った時刻・残っている写しの一覧は `backups\controls.json` に置く。サーバだけが書け、インストーラは書かず消さないので、起こし直し・更新・`repair`・記録を残した入れ直しの後も残る

<!-- prose points[coexist.3].text -->
`repair` は `server.json` を作り直すので、選んだ置き場と送り先は今と同じく消える。出力の案内に「画面のバックアップの節からも選び直せる」を足す

<!-- prose points[coexist.4].text -->
`backup-dir` の今の振る舞い（フォルダまで選ぶ・管理者の確認・権限の読み返し・前の組を消さない）は変えない

<!-- prose points[coexist.5].text -->
インストーラで置き場や送り先を変えても、前の置き場・元の保管庫は残っている写しの一覧に載る

<!-- prose impact.scenarios[S1].result -->
選択肢に無く、リクエストを作っても 400 で拒否される。平日は既定の置き場へ取りにいく

<!-- prose impact.scenarios[S1].lost -->
週 1 回だけ取る予定

<!-- prose impact.scenarios[S2].result -->
正しいパスワードでも 429 で断られ、「しばらく待ってから試してください」と出る

<!-- prose impact.scenarios[S2].lost -->
窓の時間が過ぎるまで切れない

<!-- prose impact.scenarios[S3].result -->
一覧で押せず「権限を付けられないファイルシステム」と出る。保存しても 400

<!-- prose impact.scenarios[S3].lost -->
その外付けを置き場に使うこと（NTFS に作り直せば使える）

<!-- prose impact.scenarios[S4].result -->
30 日より古い鎖は消え、最後に取れた鎖だけは残る

<!-- prose impact.scenarios[S4].lost -->
30 日より古い時点の組

<!-- prose impact.scenarios[S5].result -->
予定の組も保持だけの回も走らず、`backup_unreadable` が帯と通知に出る。画面で保存し直すまで取らない

<!-- prose impact.scenarios[S5].lost -->
保存し直すまでの間の組

<!-- prose impact.scenarios[S6].result -->
「拠点外: 設定されていません」と `offsite-key new` の案内が出て、今すぐ送るは押せない

<!-- prose impact.scenarios[S6].lost -->
PC の前に行くまで拠点外を始められない

<!-- prose impact.rules[R1].legit -->
外付けを週末だけ繋ぐ本人が、週 1 回だけ取る予定にできない

<!-- prose impact.rules[R2].legit -->
この分析では見つけていない（止めるのは本人の操作だけ）

<!-- prose impact.rules[R3].legit -->
本人が打ち間違えを重ねると、その窓の間はバックアップの保存もログインも止まる

<!-- prose impact.rules[R4].legit -->
exFAT・FAT32 の外付けしか持たない本人は、画面でも PC の命令でも置き場に選べない

<!-- prose impact.rules[R5].legit -->
古い時点の組を残すつもりで切った本人の、30 日より古い組が消える

<!-- prose impact.rules[R6].legit -->
この分析では見つけていない（待っている 1 つが終われば押せる）

<!-- prose impact.rules[R7].legit -->
本人は入れていたのに、ファイルが壊れた間は取れない

<!-- prose impact.rules[R8].legit -->
この分析では見つけていない（本人の正式版は設定のファイルを指す）

<!-- prose impact.rules[R9].legit -->
切って 7 日までは、画面を開かないと切っていることに気づけない

<!-- prose impact.rules[R10].legit -->
この分析では見つけていない

<!-- prose impact.rules[R11].legit -->
鍵を作る・入れ直すには PC の前で `offsite-key` を走らせる必要がある

<!-- prose impact.rules[R12].legit -->
この分析では見つけていない（失敗の種類と件数は出る）

<!-- prose impact.rules[R13].legit -->
ほぼ同時に書いたときは、ミリ秒の重なりで片方が消えうる（design の Risks）

<!-- prose impact.findings[IMP-01].title -->
「取れていない」で鳴った後に切ると、7 日の通知が鳴らないことがある

<!-- prose impact.findings[IMP-01].text -->
「取れていない」で鳴った識別子のまま切ると、7 日を超えたときに鳴らすかが `backup_off_long` と `backup_stale` の重さを比べて決まるが、その順を仕様が決めていない

<!-- prose impact.findings[IMP-02].title -->
6 時間ごとにすると、30 日のあいだ残す組が 1 日あたり 4 つになる

<!-- prose impact.findings[IMP-02].text -->
30 日の保持は日数で数えるので、6 時間ごとでは置き場に残る組の数が毎日の予定の 4 倍になる。増分の大きさは前の回からの差分だけなので、空きへの響きは測っていない

<!-- prose impact.findings[IMP-03].title -->
前の版へ戻すと、切っていたバックアップと送りが入った状態で動き出す

<!-- prose impact.findings[IMP-03].text -->
前の版は `controls.json` を読まないので、切っていた拠点内と拠点外が既定（入れる）で動き出し、予定も 2:00 に戻る。前の版の `backup-dir` は、画面で作った置き場の持ち主を受けない

<!-- prose impact.findings[IMP-04].title -->
収集アプリが領域 offsite を読む作業が tasks に無い

<!-- prose impact.findings[IMP-04].text -->
携帯と PC の収集アプリは領域 `backup` だけを通知の対象にしている。tasks 8.1・8.2 は種類の表に足す作業だけで、領域を広げる作業が無い

<!-- prose impact.findings[IMP-05].title -->
repair の後、拠点外は入れたまま黙って止まる

<!-- prose impact.findings[IMP-05].text -->
`repair` は送り先を消すが `controls.json` は残るので、拠点外は「入れる」のまま送れなくなる。送り先が無いと領域 `offsite` は何も返さないので、帯にも通知にも出ない

<!-- prose impact.scope.covers[0].text -->
拠点内のバックアップの予定・入切・今すぐ取る・置き場・暗号化

<!-- prose impact.scope.covers[1].text -->
拠点外への送りの入切・今すぐ送る・送り先の URL とパスワード

<!-- prose impact.scope.covers[2].text -->
切っている間の保持・帯・通知と、状態の API

<!-- prose impact.scope.preconditions[0].text -->
ST31（拠点外のバックアップ）の実装が入っている。拠点外の操作はその上に積む

<!-- prose impact.scope.preconditions[1].text -->
画面で選べるのは NTFS・ReFS の、ネットワークでない、読めるドライブの根の直下だけ

<!-- prose impact.scope.preconditions[2].text -->
パスワードを聞くのは守りの弱まる変更を含む保存のときだけ。予定・入れる・暗号化を入れるだけなら聞かない

<!-- prose impact.scope.preconditions[3].text -->
拠点外の異常と保持だけで繋ぐ回は、保管先と鍵があるときだけ

<!-- prose impact.scope.preconditions[4].text -->
OS の通知は `_long` の 2 種類だけ。切ってから 7 日までと `offsite_no_source` は帯だけ

<!-- prose impact.scope.preconditions[5].text -->
拠点外を切っても送り先と保管庫の控えは残す。送るためだけに完全を取るのは、拠点内を入れているときの今すぐ送るだけ

<!-- prose impact.scope.preconditions[6].text -->
既定の予定（毎日 2:00・日曜）のときだけ、取り直しと失敗の数え方は今と同じ

<!-- prose impact.scope.preconditions[7].text -->
`repair` は `server.json` が無いときに走り、予定と入切は残すが置き場と送り先は選び直しになる

<!-- prose impact.scope.preconditions[8].text -->
画面と PC の命令は同じ項目を読み直してから自分の分だけ書く。状態の API は欄を足すだけ

<!-- prose impact.scope.preconditions[9].text -->
前の置き場は目録のある組が残る間だけ、元の保管庫は「片付けた」を押すまで出す

<!-- prose impact.scope.preconditions[10].text -->
今すぐの組は予定の回に数えない。今すぐ送るは確かめが通ったときだけ送る

<!-- prose impact.scope.preconditions[11].text -->
切っている間の種類を返すのは、本人が画面で切ったときだけ（開発用の設定は今のまま）

<!-- prose impact.scope.preconditions[12].text -->
異常の一覧は種類と時刻だけを持ち、知らない領域と種類は読み手が飛ばす

<!-- prose impact.scope.excludes[0].text -->
毎日より少ない頻度・正時でない時刻・自由な書式

<!-- prose impact.scope.excludes[1].text -->
画面での鍵の作成と打ち込み、送り先を外すこと（`offsite-dest off`）

<!-- prose impact.scope.excludes[2].text -->
前の置き場の組・元の保管庫を画面から消すこと、元の保管庫が残っているかを繋いで確かめること

<!-- prose impact.scope.excludes[3].text -->
フォルダまで選ぶ置き場（PC の `backup-dir` で選ぶ）

<!-- prose impact.scope.residual[0].text -->
「取れていない」で鳴った後に切ると、7 日の通知が鳴らないことがある（IMP-01）

<!-- prose impact.scope.residual[1].text -->
前の版へ戻すと切っていたバックアップが動き出す（IMP-03）

<!-- prose impact.scope.residual[2].text -->
`repair` の後、拠点外は帯にも通知にも出ずに止まる（IMP-05）

<!-- prose impact.scope.residual[3].text -->
ブラウザが送り先のパスワードの保存を提案しないかは確かめていない

