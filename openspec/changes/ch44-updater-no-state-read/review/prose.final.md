# CH44 の GO 資料の文（推敲用）

`<!-- prose … -->` の行は変えない・消さない・並べ替えない。各行の下の文だけを推敲する。

<!-- prose purpose -->
外の配布元に問い合わせる更新係のアカウントが、記録と秘密を持つ状態の置き場（C:\ProgramData\ashiato）のどこも読めない形に戻る。本番の PC もこの版以降のインストーラを 1 回走らせれば直る。

<!-- prose impact.overview -->
インストーラは update フォルダに更新係の読みを付けなくなる。既に付いた項目は、更新係が登録済みで update フォルダがある PC で、更新・同じ版の走らせ直し（Q1 の推奨）・初回のときに消える。できなくなるのは、更新係のアカウントが update フォルダを読むことだけで、更新係のプログラムがそこを開く所は、crates/updater と crates/update-check を検索した範囲では見つからない。代わりに、走らせ直しが消す命令に依るようになり、命令が落ちればインストーラが止まる。

<!-- prose impact.problem -->
CH43 で判定の競合を直したら、CI の install-windows が「状態の ACL に更新係がある」で赤になった。本番の PC にも同じ項目が付いていて、CH43 はこの change が入るまで止まっている。

<!-- prose uses[U1].title -->
本番の PC を直して確かめる

<!-- prose uses[U1].trigger -->
CH44 が入った次の版が出た。本番の PC の update フォルダに更新係の読みが付いたままなのを直したい。

<!-- prose uses[U1].outcome -->
更新係のアカウントが状態の置き場を読めない形に戻ったと分かり、CH43 を進められる

<!-- prose uses[U1].without -->
本番の PC に更新係の読みが残り、CH43 の CI の install-windows も赤のまま止まる

<!-- prose uses[U1].steps[0].do -->
次の版の zip の ashiato-setup.exe を管理者で実行する（または、いま入っている版がこの change を含むなら走らせ直す）

<!-- prose uses[U1].steps[0].see -->
いつもの更新か走らせ直しの出力。手順は増えない

<!-- prose uses[U1].steps[1].do -->
管理者の端末で icacls C:\ProgramData\ashiato /T を実行する

<!-- prose uses[U1].steps[1].see -->
NT SERVICE\ashiato-updater の行が無い

<!-- prose uses[U1].steps[2].do -->
icacls C:\ProgramData\ashiato\update を実行する

<!-- prose uses[U1].steps[2].see -->
サーバと DB のサービスの読みは残っている

<!-- prose walkthroughs[W1].title -->
既に入っている PC でインストーラを走らせる

<!-- prose walkthroughs[W1].scene -->
本番の PC（update フォルダに更新係の読みが付いている）で、本人がこの change を含む版のインストーラを走らせる。PC の状態は場合で分かれる。

<!-- prose walkthroughs[W1].why -->
権限を付ける命令（/grant:r）は一覧に無い主体の項目を残すので、消す命令を別に足した。登録されていないサービスの SID は icacls が引けずに落ちるので、登録済みのときだけかける。

<!-- prose walkthroughs[W1].figure.caption -->
PC の状態ごとの結果（版の番号は説明用）

<!-- prose walkthroughs[W1].cases[0].result -->
update フォルダから更新係の項目が消え、ほかの権限は同じ

<!-- prose walkthroughs[W1].cases[1].result -->
古いコードが項目をまた付ける。次にこの版以降で入れ直すまで残る

<!-- prose walkthroughs[W1].cases[2].result -->
インストーラがその場で止まる（IMP-01）

<!-- prose walkthroughs[W1].exceptions[0].text -->
説明用の値。本番の PC の版の番号は確かめていない

<!-- prose walkthroughs[W1].exceptions[1].text -->
repair と rollback は update フォルダの権限に触れない

<!-- prose model.caption -->
誰がどの置き場を使うか

<!-- prose sections.makes.tldr -->
インストーラが更新係に付けていた update フォルダの読みを外し、既に入っている PC からも消す。

<!-- prose sections.change.tldr -->
update フォルダの権限から更新係が消え、同じ版の走らせ直しでも消す命令が走る。

<!-- prose sections.lost.tldr -->
更新係の読みが無くなる。走らせ直しは消す命令が落ちると止まるようになる。

<!-- prose sections.uses.tldr -->
次の版のインストーラを走らせ、icacls で更新係の行が無いことを見る。

<!-- prose sections.watch.tldr -->
直す前の版のインストーラで入れ直すと、項目がまた付く。

<!-- prose sections.findings.tldr -->
中 1 件（消す命令の終わり方は未確認）と小 1 件。どちらも重大ではない。

<!-- prose sections.rest.tldr -->
update フォルダのほかの権限のずれは直さない。CH43 のほかの行も持ち込まない。

<!-- prose features[grant].summary -->
update フォルダに付ける権限の一覧から更新係を外す

<!-- prose features[grant].tldr -->
インストーラは update フォルダに更新係の項目を付けなくなる。ほかの主体の権限は同じ。

<!-- prose points[grant.1].text -->
update フォルダに付ける権限は、Administrators と SYSTEM の書き、サーバと DB のサービスの読みだけになる。更新係の SID は命令に出ない

<!-- prose points[grant.2].text -->
開発版（C:\ProgramData\ashiato-dev\update と ashiato-updater-dev）も同じ命令の組み方を通るので、同じく外れる。実地の Windows の判定は正式版だけで、開発版は単体の試験で見る

<!-- prose points[grant.3].text -->
更新係の置き場の権限、更新係が DB に繋ぐ部品を持たないこと、サービス専用のアカウントで自動で起きることは変えない

<!-- prose features[clean].summary -->
更新・走らせ直し・初回で、残っている更新係の項目を消す

<!-- prose features[clean].tldr -->
既に入っている PC は、この版以降のインストーラを 1 回走らせると更新係の項目が消える。

<!-- prose points[clean.1].text -->
版を上げる更新・同じ版の走らせ直し（消した後の入れ直しを含む）・初めてのインストールで、update フォルダ 1 つから更新係の項目だけを消す（icacls /remove:g、/T なし）

<!-- prose points[clean.2].text -->
更新係のサービスが登録されていないときと update フォルダが無いときは、消す命令をかけず、update フォルダも作らずに続ける。登録されていない間は、その項目で動くプロセスが無い

<!-- prose points[clean.3].text -->
この命令が落ちると、ほかの権限の命令と同じくインストーラはその場で止まる。Q1 の推奨では、同じ版の走らせ直しもこの命令に依るようになる

<!-- prose points[clean.4].text -->
この版より前の版のインストーラで入れ直すと、古いコードが項目をまた付ける。防がず、docs/install.md に 1 行書く。次にこの版以降で入れ直せば消える

<!-- prose features[verify].summary -->
Windows の CI で、新しく入れた PC と項目が付いた PC の両方を見る

<!-- prose features[verify].tldr -->
CH44 の PR の Windows の CI で、新しく入れた PC と、項目を先に付けた PC の両方を見る。

<!-- prose points[verify.1].text -->
新しく入れた PC では、icacls C:\ProgramData\ashiato /T のどこにも NT SERVICE\ashiato-updater の行が無いことを見る

<!-- prose points[verify.2].text -->
直す前の赤は CH44 の PR の中ではもう一度見ない。赤は CH43 の PR #522 の run で出ている。CH44 の CI で項目を先に付けた直後に同じ判定がその項目を拾うことは、足す場面が残る間の補助の確認で、この決め方の根拠ではない

<!-- prose points[verify.3].text -->
update-apply-install.sh に 2 つの場面を足す: 0.0.2 → 0.0.3 の更新と、0.0.2 の走らせ直し。どちらも前準備で読みを付け、付いたことを確かめてから走らせる（付かなければ場面が落ちる）

<!-- prose impact.scenarios[S1].result -->
項目が無いときの icacls /remove:g の終わり方は確かめていない。0 なら続き、0 以外ならインストーラが止まる

<!-- prose impact.scenarios[S1].lost -->
走らせ直しと更新を終えること

<!-- prose impact.rules[R1].legit -->
更新係のプログラムが update フォルダを開く所は検索した範囲で見つからず、止まる正当な利用は見つけていない

<!-- prose impact.rules[R2].legit -->
項目が無い PC で命令が 0 以外で終わるなら、本人の正当な更新と走らせ直しが止まる（確かめていない）

<!-- prose impact.rules[R3].legit -->
インストールを止めない側の規則で、正当な利用は止めない見込み

<!-- prose impact.findings[IMP-01].title -->
項目が無い PC で消す命令がどう終わるかを確かめていない

<!-- prose impact.findings[IMP-01].text -->
直した後の PC は項目を持たないので、更新と走らせ直しのたびに、項目の無い置き場に消す命令が走る。0 以外で終わるなら、更新は（前の更新の印が残っていなければ）前の版のまま止まり、走らせ直しは途中で止まる

<!-- prose impact.findings[IMP-02].title -->
更新係を消した PC の項目は名前でなく SID で出る

<!-- prose impact.findings[IMP-02].text -->
更新係を手で消したまま走らせ直さない PC では、項目は消えずに SID の文字列で残る。名前で探す判定（確認バッチの icacls の行探し）では見えない

<!-- prose impact.scope.covers[0].text -->
正式版と開発版のインストーラが update フォルダに付ける権限と、更新・走らせ直し・初回での更新係の項目の消し方

<!-- prose impact.scope.preconditions[0].text -->
消すのは、更新係のサービスが登録済みで update フォルダがあるときだけ

<!-- prose impact.scope.preconditions[1].text -->
走らせ直しで消すのは Q1 が推奨（A）のときだけ

<!-- prose impact.scope.excludes[0].text -->
repair・rollback・直す前の版のインストーラ（項目がまた付く）

<!-- prose impact.scope.excludes[1].text -->
update フォルダのほかの権限と、状態の置き場の正典とのずれ

<!-- prose impact.scope.residual[0].text -->
消す命令の終わり方は CI で初めて分かる（IMP-01）

<!-- prose impact.scope.residual[1].text -->
下のファイルが受け継いでいた項目が /T なしで消えるかは CI で初めて分かる（design D2 の反転条件）

