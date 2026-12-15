# impact-review — st31-offsite-encrypted-copy

seen: IMP-01 medium, IMP-02 medium, IMP-03 medium, IMP-04 medium, IMP-05 low, IMP-06 low, IMP-07 low, IMP-08 low, IMP-09 low

## R1 — IMP-03 の前の版へ戻る道に、更新の自動の戻しがある。閉じ方の選択肢の片方はその道に届かない
- 対象: impact.findings[IMP-03].options / harm.when・unknown / situations[rollback]
- 種類: 閉じ方
- 指摘: `crates/installer/src/main.rs:1270-1330`（`update_install_with_rollback`）は、更新が落ちると本人の操作なしで前の版へ戻し、戻したままサーバを動かす。通知の文（同 1318 付近）に平文になる話は無い。IMP-03 は「前の版へ戻す場面がどれくらい起きるか」を `unknown` にし、options の「戻す前に backup-dir default を案内する」を挙げている。だが自動の戻しでは本人に「戻す前」が無く、この選択肢は効かない。docs/install.md に書くだけでは、戻ったことに気づいていない本人に届かない。扱うのは DB・写真の全部の平文で、盗まれた外付けからは戻せない。「利用者が自分で気づけない・配った後では直せない」に当たりうるので `medium` が軽すぎないかの判断材料が足りない
- 直し方の案: harm.when に「更新の自動の戻し」を足して unknown を実物（上の行）から言える形に直し、options に「戻した版の起動で外付けの暗号化の印を見て知らせる」など自動の道に届く手当てを足すか、`high` を検討する。
- 処置: fixed: IMP-03 の text と harm.when に更新の自動の戻しを足し、効かない案（戻す前に backup-dir default を案内）を「ST31 の版へ戻った後の起動で、選んだ置き場の平文の組を状態に出す」に替え、根拠に E14（main.rs:1270）を足した。平文は拠点内の外付けに出るだけで記録は失わず、本人が後から消せるので medium のまま

## R2 — IMP-03 / D2 の basis が observed だが、根拠は設計の文だけ
- 対象: impact.findings[IMP-03].basis・evidence、impact.dependencies[D2]
- 種類: 根拠
- 指摘: E5 は同じ change の design.md、E10 は ST30 の design.md。前の版が暗号化の設定を読まず平文で外付けに書くことを、コードでは見ていない（coverage.not_examined に「ST30 の実装の枝の中身」が自分で載っている）。E10「目録はあるが読めない組は消さない」が支えるのは「暗号化した組が消えない」だけで、「戻した間の組が平文」は支えない。設計から論理で言える `derived` が正しく、`observed` は言い過ぎ。
- 直し方の案: basis を `derived` にし、verify の「前の版を起こして平文の組ができることを見る」をそのまま閉じ方の材料にする。
- 処置: fixed: IMP-03 と D2 の basis を derived にし、D2 に refs（D5）を付けた

## R3 — 「最長 12 か月」の言い切りが IMP-08・R7・ST32 の申し送りと食い違う
- 対象: impact.overview / memory[one_way_door 1] / lost[0].after / findings[IMP-05].link / scope.residual
- 種類: 言い切り
- 指摘: 「本文ごと消した記録の本文は写しに最長 12 か月残る」と書くが、IMP-08（時計が進んだ後は 52 回になるまで外さない）と R7（最新の写し・時計が狂った回より前は消さない）は 12 か月より長く残ると言う。`docs/handoff/ST32.md:5` も「最新の写し・時計が狂った回などの例外の間はそれより長い。書庫の元のファイルの本文はその後も」と書く。「最長」は限定を落とした断定になっている。
- 直し方の案: 「通常は 12 か月。時計が狂った回・機器が止まった間は伸びる。書庫の元のファイルの本文はその後も」に直す。
- 処置: fixed: lost[0].after・keep12.5・memory・scope.residual・sections.lost・IMP-05 を「ふつう 12 か月（例外の間はそれより長い。書庫の元のファイルの本文はその後も）」に直した

## R4 — IMP-05 の「本人が Q5 で出さない側を選んだ」は本人の答えではない
- 対象: impact.findings[IMP-05].text・undefined / lost[0] / scope.residual
- 種類: どれくらい困るか
- 指摘: Q5 の答え（deep.md:34-39）は「受け入れ、消し直す道を ST32 へ申し送る」だけ。確認の文を変えない・並べないのは `deep.md:131` の C14（整合の確認から来た既定）。IMP-05 の `undefined: なし（本人の答えで決まっている）` は、人間が選んでいない決定を選んだことにしている。しかも文は `web/src/messages.ts:417` で「戻せません」と言い、「消えずに残るもの」の並びを全部に見せる。本文を消す動機が「本当に消したい」ときだけに、その確認が拠点外の残りに黙っていることを `low` で受け入れる決定として、本人は見ていない。
- 直し方の案: 本人が選んだのは写しが残ることだけで、確認の文の扱いは AI の仮であると書き、確認の文に 1 行足す案を option に置く（重大度の見直しを含む）。
- 処置: kept: Q5 の選択肢（deep-questions.json の Q5）は「受け入れ、消すときの確認の文に『拠点外にも最長 12 か月残る』と出す」を案 B として並べ、本人はそれでなく案 A を選んだ。確認の文を変えないことは本人の答えから言える（docs/audit/2026-11-30-st31-fr69-consistency.md の C14 も同じ読み）

## R5 — IMP-02 の option「前の紙を 12 か月残す」は、鍵を替える理由と衝突する
- 対象: impact.findings[IMP-02].options / harm.who、impact.scenarios[S2]
- 種類: どれくらい困るか
- 指摘: S2 の initial は「紙を人に見られたので --replace した」。前の紙を 12 か月残す案は、見られた鍵の紙を残すことになり、前の保管庫は機器に 12 か月、その鍵で開けるまま残る（design D17）。harm.who の「本人だけ」はこの面を落としている。2 つの選択肢のどちらにも、見られた鍵で前の保管庫が読める間の危険が出てこない。また spec の「前の紙は 30 日残す」（distribution/spec.md:11）は文脈が拠点内の組なので、IMP-02 の「そう読める」という導出は妥当だが、直し方が 1 つに寄っている。
- 直し方の案: 案に「見られた場合は前の保管庫を早く消し、履歴を諦める」を並べ、who に紙を見た人を足す。
- 処置: fixed: IMP-02 の harm.link に、見られた紙を残す間は見た人も前の保管庫を開けること・早く消すと履歴が無くなることを足し、options の先頭に替えた理由で案内を分ける案を置いた

## R6 — lost[0].harm.who「鍵が無ければ機器の持ち主にも読めない。本人だけ」は、紙の中身を落としている
- 対象: impact.lost[0].harm / memory[0].why
- 種類: どれくらい困るか
- 指摘: 紙には鍵・保管先の URL・機器の置き場所・機器に入る手立てを一緒に書く（spec 同ファイル:5・design D17）。紙は自宅の外に置く。紙と機器のディスクが同じ人（実家など）の手に渡れば、写しは開く。S2 自身が「家族に見られた」を想定しているのに、harm は「本人だけ」と言い切っている。
- 直し方の案: who に「紙を見た人が機器にも触れる場合」を足し、`unknown` に紙の置き場所が機器と同じ場所かを移す。
- 処置: fixed: lost[0].harm.who に、紙には鍵と機器への入り方が一緒に書いてあり、紙を手にした人は写しを開けることを足した

## R7 — IMP-07 の「ST30 の実装は…起こしている」は見ていない
- 対象: impact.findings[IMP-07].text・basis・evidence、impact.dependencies[D7]
- 種類: 根拠
- 指摘: evidence は E2（`crates/server/src/migrate_backup.rs:122`、main にある）だけ。`crates/server/src` の main の `Command::new` は migrate_backup 以外はテスト部品のみで、ST30 の写しの道具が起こす場所は coverage.not_examined（「ST30 の実装の枝の中身」）のとおり読んでいない。D7 の who「ST30 の写しの道具」・affects「ST30 のコードも移す」と、IMP-07 の「ST30 の実装も…起こしている」は `observed` でなく `guess`。harm.who「なし」は、ST30 の未 merge の枝を書き換える段取りを持つことを落とす。
- 直し方の案: ST30 の部分を `unconfirmed` にし、ST30 の枝の `Command::new` を 1 回探すか、unknowns に移す。
- 処置: kept: D7 と IMP-07 の observed は migrate_backup.rs:122（main にある）で支える。ST30 の枝は origin/feat/st30-daily-weekly-backup を git grep して backup/run.rs の Command::new（1229・1613 行）を見たが、この木に無いので根拠に置けない。そのことを coverage.not_examined に書き直した

## R8 — IMP-01 の unknowns に、サービスが Tailscale へ繋がる条件が足りない
- 対象: impact.findings[IMP-01].unknowns / dependencies[D6]
- 種類: 依存の見落とし
- 指摘: unknowns は「名前が引けるか」だけ。サーバはログオン前に起動するサービスで動く。私設網のクライアントが、ログオンしていない間も網に繋がっているか（常駐の設定）は別の条件で、確認バッチの「1 回送る」は本人がログオンしている間に走ると通ってしまいうる。IMP-01 は黙って送れなくなる点が眼目なので、通る条件が抜けたままの `medium`＋「確認バッチで 1 回」は、確かめの組として弱い（verification 第 3 行も同じ）。
- 直し方の案: unknowns と verification の第 3 行に「ログオンしていない間（再起動の直後）に送れるか」を足す。
- 処置: fixed: IMP-01 の unknowns に「だれもログオンしていない間に私設網へ届くか」を足し、verify に「再起動してログオンしないまま送れるか」を足した

## R9 — D2 の範囲の確認と restic の接続の間に名前解決が 2 回ある
- 対象: impact.rules[R1] / scenarios[S1]
- 種類: 新しい帰結
- 指摘: design.md:38 は「送るたびにサーバが名前解決し、IP の全部が範囲に入るときだけ送る」。だが送るのは restic で、restic が自分で名前を引き直す。確かめた IP に繋ぐ（固定する）とはどこにも書かれていない。引き直しで範囲の外に変わると、rest-server のパスワードを HTTP で公開のネットワークへ出す。R1 の `target: 設定の誤りで公開のネットワークを通ること` は、名前の引き直しには効かない。書いた確かめ（verification）にもこの組は無い。
- 直し方の案: restic に確かめた IP を使わせる方法（hosts 相当・IP の直指定）を design に決めるか、`unknown` として残りに置く。
- 処置: fixed: 新しい IMP-10（medium。名前を引いて範囲を確かめた後、restic が名前を引き直す）を足した。案は確かめた IP で URL を組み直す・HTTPS を勧める・受け入れる

## R10 — R2 の「別の保管庫には送らない」は、空の道には当てはまらない
- 対象: impact.rules[R2].rule・legit
- 種類: 言い切り
- 指摘: design D3 は「控えた id があるのに保管庫が無ければ、作り直して送る（`repo_recreated`）」。URL の道を打ち間違えて空の別の道を指した場合は、取り違えとして断られず、新しい保管庫に全量を送る。R2 は「控えた id と違う保管庫には送らない」とだけ書き、`legit: 見つけていない` とするが、機器の入れ替えと打ち間違えの区別が付かない点は、R2 の守りの外。
- 直し方の案: R2 の rule に「保管庫が無い場合は作り直す」を足して target を限る。
- 処置: fixed: rules[R2].legit に、保管庫が無いときは作り直すので、URL の利用者の部分の打ち間違いで空の場所へ全量を送り直すことを足した

## R11 — IMP-06 の harm が書き戻される秘密の中身を落としている
- 対象: impact.findings[IMP-06].harm.link / severity
- 種類: どれくらい困るか
- 指摘: `crates/server/src/service.rs:276-282` で、サーバが書き戻すのは `WEB_PASSWORD_VERIFIER` と `API_TOKEN` だけ（呼び出し元 `web_session.rs:929`・`:1310`）。インストーラが読んでから書く間に API_TOKEN の更新が挟まると、古い値が戻る。harm.link は「auth_failed かログインできない」だけで、集めた記録を送る収集アプリ（携帯・PC）が、新しい API_TOKEN と合わず取り込みを断られうることが出ない。`low`・「本人だけ」の根拠が薄く、D3 の `holds: unknown` もコード（このファイルの読み→書き）から見える部分は見えている。また書きの一時ファイルが固定名の `server.json.writing`（同 280）なので、インストーラが同じ名前を使うと衝突する。
- 直し方の案: harm.link に API_TOKEN と収集アプリを足し、インストーラの一時ファイル名を別にするか、重なる窓をなくす手当て（書く間は止める）を `low` の理由にする。
- 処置: fixed: IMP-06 の harm に、書き戻すのが画面のパスワードと API_TOKEN で、古い値に戻るとログインできない・収集アプリが断られうること、一時ファイル名が固定なことを足し、根拠に E15（service.rs:276）を足した


---

# 追記 — 第 2 回の答え（Q12〜Q14）を写した後の確かめ

seen: IMP-01 medium, IMP-02 medium, IMP-03 medium, IMP-04 medium, IMP-05 low, IMP-06 low, IMP-07 low, IMP-08 low(reflected), IMP-09 low, IMP-10 medium

## R12 — IMP-01 が Q12・Q13 で増えた「黙って止まり続ける」道を言っていない
- 対象: impact.findings[IMP-01].text・harm.when・options、situations / scenarios[S3]、features send.7
- 種類: 新しい帰結
- 指摘: S3 は `imp: IMP-01` を指すが、IMP-01 の text・harm.when は「URL・パスワードの誤り・機器の停止・届かない」のままで（go.json の IMP-01）、`repo_missing` を挙げない。Q12 の前は作り直して自分で直った（`repo_recreated`）道が、いまは本人が offsite-repo new を走らせるまで永久に止まる（spec data-durability:179。一時の外れは 1 時間ごとの試し直しで戻るが、入れ替えは戻らない）。気づく道は状態の API とログだけ（R2.legit も自分でそう書く）。もう 1 つ、Q13 の代償（send.7・D19）で C: が組の全部より狭いと拠点外へ送れない回が「続く」。こちらは `no_space` 系で、同じく状態を開くまで分からず、IMP にも落とした先が無い（send.7 は「直感注意」だけ）。拠点外を持つ目的（火事の後に写しがある）を黙って欠く点は IMP-01 の眼目そのもの。`high` の 3 条件のうち「仕様から見える道が無い」は当たらない（サブコマンドがある）ので medium は妥当だが、本文が追いついていない。
- 直し方の案: IMP-01 の text・harm.when に「機器の入れ替え後（repo_missing）」「C: が狭くて解けない回（no_space）」を足し、options に「repo_missing が 1 週を超えたら画面かログの目立つ場所へ出す」など気づく手当てを置く。
- 処置: fixed: IMP-01 の text と harm.when に repo_missing と C: が狭くて送れない回（Q13 の代償）を足し、refs に Q12・Q13 を足した。R2 の target に、見えないだけの保管庫を作り直して元を置き去りにすることを足した

## R13 — S3 の `lost`「拠点内には残る」は 30 日までしか言えない
- 対象: impact.scenarios[S3].lost、rules[R2].legit
- 種類: 言い切り
- 指摘: S3.lost は「本人が気づくまでの週の写し（拠点内には残る）」。拠点内の組は保持で 30 日（最長およそ 37 日。lost[0] の before）で消える。本人が気づくのが 1 か月を過ぎれば、その間の週の完全は拠点内にも拠点外にも無い。offsite-repo new の後に送るのは最新の完全だけ（D7・D20）なので、途中の週は後から拠点外へ入らない。「残る」は気づくのが早い場合だけ。R2.legit の「拠点外の写しが増えない」も、この期限の限定が無い。
- 直し方の案: S3.lost を「拠点内にあるのは 30 日分まで。それを過ぎて気づくと、その週の写しはどこにも無い」に直し、S3 の occurs_when か unknown に気づくまでの日数を確かめていないと置く。
- 処置: fixed: S3.lost を、拠点内は 30 日の保持の間しか残らず、それより後に気づくと途中の週の写しはどこにも無い（offsite-repo new の後に送るのは最新の完全だけ）に直した

## R14 — D23 の代償（時計が 12 か月未満狂ったまま送り続けると早く外れる）を keep12.6 の 1 点に置くのは軽い
- 対象: features keep12.6、rules[R7].legit、since.4
- 種類: 重大度
- 指摘: これは記録を早く捨てる側の帰結で、外した写しは戻せない。Q14 の問い（docs/briefs/ST31-deep-r2.html・deep.md:154 以降）に出ていた「守りを当てない案」の代償は「最新以外を外す」で、この「守りを当てても、狂ったまま送り続けると 12 − k か月まで縮む」は問いに無い（`早く外れ` は design.md と go.json にしか無い）。本人が受け入れたのは「長く残る」側（R7.legit も Q14 で受け入れたのは延びる側と書く）で、早く外れる側は D23（仮）＝AI の数え方から出た。keep12.6 には refs の scenarios が 1 つも無く、spec にこの場面の Scenario が無い（時計 1 年先の Scenario は 12 か月以上の場合だけ）。since.4 は「これで IMP-08 は起きなくなった」と言い、裏返しの帰結が一覧に無い。起きる頻度が低く（時計が数週狂ったまま）、本人の手元の拠点内にも写しは残るので `low` の IMP が妥当で、keep12.6（caution）だけでは「確認バッチで人間が見る」入口が無い。
- 直し方の案: 新しい IMP（low、basis: derived、refs に D9・D23・keep12.6、unknowns に時計が狂う頻度）を立てて keep12.6 から指す。Q14 を聞き直さない仮の決定なら、その旨を since に書く。
- 処置: fixed: 新しい IMP-11（low。時計が 12 か月未満先へ狂ったまま送り続けると履歴が早く縮む。D23（仮）から出る）を足し、keep12.6 から IMP-11 を指した

## R15 — IMP-08 の `reflected` は実質は成り立つが、resolution と since.4 の言い切りが広い
- 対象: impact.findings[IMP-08].resolution・harm.unknown、since_last[since.4]
- 種類: 閉じ方
- 指摘: 確かめた。送れた組を 52 まで数える規則は消え（design.md:112-126）、延びは E = P→J の日数 − 1 日で、送れた回の数に依らない（D23:216-218）。元の場面（1 日だけ 1 年先→翌日直る・2 週に 1 回送る）は、時計が戻った回で E が戻った分だけ減る（spec:283・Scenario「時計が戻ったら…」）ので、24 か月残る道は閉じている。ただし (a) 「起きなくなった」は言い過ぎ: 守った写しが 12 か月より E 日長く残る帰結は残り、受け入れた（Q14）ので閉じたのは「期限なく残る」だけ。(b) E を減らすのは ST30 が戻った回を知らせたときだけ（D23:220）。直す間に PC が止まっていて戻った回が無い・知らせも clock_jumps（ST30 D50 の 30 日の消し込み、ST30 設計 :389）も取りこぼすと E は減らない。(c) harm.unknown「送れない週がどれくらい続くか」は、この resolution で意味が変わったのに残っている。
- 直し方の案: resolution と since.4 を「期限なく残る道を閉じた。残る帰結は E 日（Q14 で受け入れ）」に限り、harm.unknown を E が減らない場合（知らせの取りこぼし）に差し替える。
- 処置: fixed: IMP-08 の resolution から「起きなくなった」の言い切りを外し、E 日長く残ることは残る（Q14 で受け入れた）・E を減らすのは知らせか clock_jumps を読めたときだけ、と書いた。harm.unknown を取りこぼしの頻度に直した

## R16 — offsite-dest で URL を替えると、前の保管庫が黙って放置され、12 か月の外し方も走らなくなる
- 対象: features target.2、rules[R19]、impact.rules[R2].legit（旧 R10 の文が消えた）
- 種類: 新しい帰結
- 指摘: D3 は id を URL と組で控えるので、offsite-dest で URL を替えた後の最初の送りは初めて繋ぐのと同じ（spec data-durability:234-238）。新しい URL に保管庫が無ければ、全量を送る新しい保管庫ができる。前の保管庫は forget が走らず、本文ごと消した記録が期限なく残る（Q12 が止めると決めた理由と同じ `exported`）。spec distribution:67 の offsite-dest <URL> には、前の保管庫の場所と手で消す案内を示す文が無い（示すのは `off`（:69）・`--replace`（:11）・`offsite-repo new`（:104）だけ）。URL の打ち間違えで空の道を指しても同じで、旧 R10 で R2.legit に足した「打ち間違えで空の場所へ全量を送り直す」が、今回の書き直しで消えている。R19.legit は offsite-repo new の場合だけを言う。
- 直し方の案: offsite-dest <URL> が控えのある状態で別の URL に替えるときも、前の保管庫の場所と「forget が走らなくなる・手で消す」ことを示す Requirement/Scenario を足し、R2.legit に打ち間違えの 1 文を戻す。
- 処置: fixed: 新しい IMP-12（medium。URL を替えると前の保管庫が外されず黙って残る。案: offsite-dest で前の保管庫の場所と手で消す案内を示す／受け入れる）を足し、根拠に E16（spec distribution:67）を置いた。打ち間違えの件は IMP-12 の unknown に置いた
