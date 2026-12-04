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

