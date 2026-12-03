# impact-review — st30-daily-weekly-backup

seen: IMP-01 medium, IMP-02 low, IMP-03 medium, IMP-04 medium

## R1 — lost_none と lost.tldr が「今の操作の結果は変えない」と言い切るが、本文ごと消す操作の結果（夜の書き直しの目的）は変わる
- 対象: impact.lost_none / impact.lost（空）/ sections.lost.tldr / impact.memory[2]（本文の残り）
- 種類: 言い切り
- 指摘: `openspec/specs/record-deletion/spec.md:949-954`「本文を消した表は、毎晩書き直して古い行の痕跡を追い出す」は、本文ごと消した後の古い行の中身を表のファイルから追い出すことを目的にしている。ST30 の物理の写し（`pg_basebackup`）は、書き直しの前の表のファイルをそのまま最長およそ 37 日組に残す。つまり夜の書き直しの結果（痕跡が追い出される）は、DB の外では起きなくなる。これは「今の操作の結果が変わる」に当たる。memory と Q6 には書いてあるのに、`lost_none`（「今の操作の…結果は変えない」）と `sections.lost.tldr`（「できなくなる操作は見つけていない」）が打ち消している。さらに同 spec の「完了の判定…ファイルの痕跡はこの書き直しまで残る（確認に出す）」から、ST23 の確認の文は「痕跡は次の書き直しまで」と本人に言っているはずで、ST30 の後はそれが 37 日になる。この文がいまの確認の文のままでよいかは、Q6 の推奨（確認の文は変えず申し送り）の帰結として分析に書かれていない。
- 直し方の案: `lost[]` に「本文ごと消した後の痕跡の追い出しが、組の中では最長 37 日効かない」を 1 件置くか、`lost_none` から「結果は変えない」を外して Q6 と ST23 の確認の文との食い違いを書く。
- 処置: fixed: impact.lost に「本文ごと消した痕跡が組の中に最長 37 日残る」を harm つきで 1 件置き、lost_none を空にし、sections.lost の結論を直した。ST23 の確認の文は Q6 の推奨（変えない側）の帰結として harm.unknown に書いた

## R2 — DB の置き場を作り直した（入れ直した）後は、増分が毎日断られ続ける道が仕様に無い
- 対象: impact.situations[recovery / carryover]、impact.findings（IMP-01 の範囲）、design D11
- 種類: 新しい帰結
- 指摘: D11 が完全に落とす条件は「前の目録が無い・読めない・要約の欠けで断られた・前の回の確かめが通らなかった・戻した印・位置が前より前」だけ。DB の置き場を消して入れ直す道は仕様自身が出口として認めている（`specs/distribution/spec.md:177`「元に戻す手は DB の置き場を消して入れ直すこと」）。状態の置き場の組は消えず（アンインストールは状態に触らない）、新しい DB は別の系の識別子を持つ。`pg_basebackup --incremental` は前の組の `backup_manifest` の識別子が今の DB と違えば断るはず（未確認。実測は P14 と同じ使い捨ての DB で 1 本で足りる）。その場合、位置が前の組より前なら完全に落ちるが、入れ直した DB が書き進んで前の組の位置を越えていれば、毎回増分を選んで断られ、1 日 3 回落ち、次の日も同じで、Q5 の推奨では画面にも通知にも出ない。IMP-01 はこれと同じ「取れない日が続いても気づかない」の形なのに、`no_space` だけを書いている。
- 直し方の案: 識別子の食い違いを完全に落とす条件に足す（または失敗が 2 日続いたら完全に落とす）ことを design に書き、IMP-01 の `derived` を「どの理由で取れなくても知らせが無い」へ広げる。
- 処置: fixed: IMP-03（medium・guess）を足した。識別子の食い違いで断るかは unknowns と verify に置いた。完全に落とす条件を足すかは仕様の直しなので options に出し、この段では spec を変えない

## R3 — 重大度: IMP-01 を medium に置くのは妥当だが、根拠の範囲が狭すぎて他の失敗を含んでいない
- 対象: impact.findings[IMP-01].severity / derived / unknowns
- 種類: 重大度
- 指摘: medium の理由（口とログで読める・配った後に帯を足せる・失うのは「これから作る写し」で既にある記録ではない）は妥当で、high にする必要は無い。ただし IMP-01 の `derived` は余白の規則（R2）だけを根拠にしており、`verify_failed` の繰り返し・R2 の識別子・`ashiato_backup` の合言葉が `repair` や DB を戻した後に食い違う場合（D20）も、同じく 1 日 3 回落ちて何も出ない。medium を維持するなら「いつから取れていないか」を本人が気づける最低限の手当て（ST31 の前に組が 0 のまま 7 日を超えたら起動時のログを警告にする、など）が無いと、確認バッチで答える人は Q5 の推奨を安く見積もる。
- 直し方の案: IMP-01 の範囲を「取れない状態が続く全部」に広げ、`options` に「N 日取れていなければログを警告にする」を足す（帯・通知より軽い）。
- 処置: fixed: IMP-01 の題・本文・derived を「どの理由で取れなくても気づかない」に広げ、options に「取れない日が N 日続いたらログを警告にする」を足した。medium は保った

## R4 — R5 の「黙って誤った DB を組まない」が、実測した分かれた歴史（P14）に対して言い過ぎ
- 対象: impact.rules[R5].target / legit、impact.situations[recovery].can
- 種類: 言い切り
- 指摘: R5 の `target` は「鎖の欠けた写しから、黙って誤った DB を組むこと」を防ぐと書く。しかし `premises.md` P14（確かさ 4）は、戻した DB が前の組の終わりを書き越えた後は、増分は受け付けられ組み直しも通り、分かれた歴史が黙って混ざると実測している。防ぐのは「戻した」の印だけで（D11）、印を置かずに戻した場合（`docs/backup-restore.md` の手順の 1 行を飛ばす・ST32 より前に別の手段で戻す）は検出する仕組みが無く、指紋の比べも通る。`pg_combinebackup` が断るのは欠けた組だけ。findings に IMP が無く、`lost`/`rules` にも出ていないため、GO 資料の読み手は「組み直しは壊れた組を拒否する」と受け取る。
- 直し方の案: R5 の `target` を「欠けた組からの組み直し」に限り、分かれた歴史の混ざりを IMP（medium、手順の印 1 行に依る）として足すか、`residual` に出す。
- 処置: fixed: rules[R5] の target を「依る組が欠けた写しからの組み直し」に限り、IMP-04（medium・derived・P14）と scope.residual に分かれた歴史の混ざりを足した

## R5 — 走っている st61 が `package-windows` の更新の試験の版と `update-apply-install.sh` を書き換えるのに、依存に無く proposal は「重ならない」と言い切る
- 対象: impact.dependencies（欠け）/ proposal.md の「走っている change との重なり」
- 種類: 依存の見落とし
- 指摘: `tasks.md:109-112`（Task 10.1）は ST30 の台本が「`update-apply-install.sh` が使う前の版の zip」から更新することを使う。一方 `openspec/changes/st61-auto-version-bump/tasks.md:97-101`（7.1）は、`ci.yml` の `package-windows` の更新の試験の組み立ての版を `0.0.2:old …` に替え、`update-apply-install.sh` の版の値を直す。ST30 は同じ `ci.yml` の job `install-windows` に台本を足し、spec の Scenario「インストーラとサーバの版番号はそろう」も持つ。proposal.md の「`st61-auto-version-bump`・`ch21-trial-use-before-verify`: 触るファイルが重ならない」は `ci.yml`・`update-apply-install.sh` の面で言えない。ch26 は `package-windows-test-old` を前の lock で組む形に変えるので、ST30 が `pgsql.lock` を変える PR では「前の版の zip」の中身も st61・ch26 の両方の影響を受ける。dependencies には ch26（D7）しか無い。
- 直し方の案: st61 を D として足す（`ci.yml` と更新の試験の版の値。後から merge する側が rebase。`backup-install.sh` が版の値を直書きしないことを Task 10 に 1 行）。
- 処置: fixed: dependencies に D8（st61。ci.yml の更新の試験の版と update-apply-install.sh）と根拠 E13 を足し、IMP-02 を ch26・st61 の両方に広げた。proposal の「重ならない」の言い切りは仕様の側なので、この段では直さない（GO 資料の依存に出した）

## R6 — D6 の `holds: unknown` は、実物で yes に決められる
- 対象: impact.dependencies[D6]、E5
- 種類: 根拠
- 指摘: E5 の引用（proposal の「サービスのアカウントだけが書ける server.json にある」）は、ST59 が書くことは言うが「ほかの鍵を残す」までは言わない。`openspec/changes/st59-change-password-from-web/tasks.md:47-50` は `server.json` を読み直して 1 つの鍵だけを置き換える・ほかの鍵と値は同じ、と書いている（design.md:50-51 も環境から組み立て直さないと明記）。ST30 の `ASHIATO_BACKUP_ROLE_PASSWORD` が ST59 の書き戻しで消えることは無いので、`affects` の前半は yes と書ける。残る unknown は「DB を戻した後に役割の合言葉が食い違う」だけで、これは S3 と同じ。E5 を tasks.md:47 に替えるのがよい。
- 直し方の案: D6 を「書き戻しはほかの鍵を残す（ST59 tasks 2.1）」の yes と、「戻した後の食い違い」の別の依存に分け、E5 の loc を差し替える。
- 処置: fixed: D6 を yes（1 つの鍵だけを置き換える）にし、E5 を st59 tasks.md:47 に差し替えた。戻した後の食い違いは D9（no → S3）に分けた

## R7 — situations[mixed] の `cannot`「見つけていない」は、同じ C: を 2 系統が分け合う空きの守りを見ていない
- 対象: impact.situations[mixed]、impact.rules[R2]
- 種類: 言い切り
- 指摘: `crates/installer/src/layout.rs:21-40` は正式版（`ProgramData\ashiato`・DB 55400）と開発版（`ProgramData\ashiato-dev`・55401）で状態の置き場も DB も別。空きの守り（D4・D22）は各サーバが自分の組と自分の見込みだけを見るので、2 系統が 30 分差で取ると、先の系統の完全が空きを食った後の系統が `no_space` で落ちる（D32 の反転条件が「30 分に収まらないとき」だけを書く）。R2 の「余白」は PC の空きに対してなので、両方の組が同じ C: に溜まることを足した見込みにはならない。`review/deep.md:133` は「2 つ分の容量」を既に指摘しているが、`situations[mixed].cannot` は「見つけていない」。また「別の置き場（sets・sets-dev）」は、開発版の状態の置き場が元から別（`ashiato-dev`）なので、`sets-dev` の名前は区別の役に立たない（spec の書き方が `ashiato\backups\sets-dev` とも読める）。
- 直し方の案: `mixed.cannot` に「2 系統の組が同じドライブを使い、先の系統が空きを使うと後の系統が取れない」を書き、spec の置き場の文に開発版の絶対の場所を 1 つ書く。
- 処置: fixed: situations[mixed].cannot を「空きの守りは自分の系統の組しか見ず、2 つの系統が同じ C: の余白を食い合うかは確かめていない」に直した

## R8 — ASHIATO_BACKUP=off を渡す場所が tasks に 3 つしか無い
- 対象: impact.targets[T1]（searched）、tasks.md:70
- 種類: 依存の見落とし
- 指摘: `tasks.md:70` は `tools/stack.sh`・`tools/dev.sh` と確認バッチの環境にだけ off を渡す。`tools/smoke.sh:50`・`tools/check-panic-log.sh:22` は `ashiato-server` を直に起こし、`MIGRATE_BACKUP=off` を `migrate` にだけ付けている（同じ形の取りこぼし）。起動の 10 分後に取り直す仕様（D24）なので、短い台本では当たらないが、止まらず走る確認の環境や手元で起こしたサーバは、役割の無い DB に対して毎回 3 回落ちてログを汚す。
- 直し方の案: 既定を「`ASHIATO_BACKUP` が `on` のときだけ起こす」にするか、サーバを直に起こす台本の洗い出しを Task 5.1 の検証（grep の 0 件）にする。
- 処置: fixed: GO 資料の open（未解決）に、smoke.sh など直にサーバを起こす台本へ ASHIATO_BACKUP=off を渡す行が tasks に無いことを書いた（この段は tasks を直さない）


## R9 — 外付けに毎日届かなくても気づかない、という帰結が IMP に無い（Q8 の答えで新しく出る）
- 対象: impact.findings（欠け）/ impact.rules[R14] / impact.scope.residual
- 種類: 新しい帰結
- 指摘: 外付けは、外してある・ドライブの文字が変わる（E: が F: になる）・別の外付けに替わる、が普通に起きる。そのとき D35（design.md:225-229）は失敗に数えず、その回を C: の既定の置き場へ取る。`chosen_unavailable` が出るのは状態の口とログだけで（spec data-durability:411-412）、IMP-01 の「気づかない」は余白・確かめの失敗の話で、この「外付けを選んだつもりで毎日 C: にだけ取れている」を含まない。本人は「C: が壊れても外付けから戻せる」つもりで選んでおり、それが毎日外れても何も起きない。さらに外付けを選ぶ人は C: が小さい人かもしれず、その回は C: に DB と原本の完全が要る（D35「費用」）ので `no_space` で何も取れない日も出る。`scope.residual` にも R14 にも「届かない日が続く」は無い。severity は medium が相当（口で読める・外付けを挿せば戻る・取れない日の分は戻れない）。
- 直し方の案: IMP を足す（medium・derived・D35）。options に「届かない日が N 日続いたらログを警告にする（IMP-01 と同じ口）」「届かなければ C: に取らず失敗にする（D35 の反転条件）」を置き、IMP-01 の範囲を「選んだ置き場に届かない日」まで広げる。
- 処置: fixed: IMP-05（medium・derived・D35・Q5）を足した。options に「N 日届かなければログを警告にする」と D35 の反転条件を出し、verify は確認バッチで外付けを外して 1 晩動かす

## R10 — 選び直し・消した後の前の置き場の組は消されないので、「最長およそ 37 日」と lost の `harm` が当たらない
- 対象: impact.lost[0].after / harm.when、overview、sections の保持の `tldr`（「最長 37 日残り」）、memory（形 A の扉）
- 種類: 言い切り
- 指摘: `lost[0]` は、本文ごと消した記録の痕跡が組に残るのは「最長およそ 37 日」「37 日以内に…」と言い切る。しかし D36（design.md:232-236）と place.7・R18 は、前に選んでいた置き場の組、同じフォルダを選び直す前の組、サーバを消した後の選んだ置き場の組を、サーバが二度と消さないと言う。選んだ外付けが届かない間も保持は走らない（読めない置き場は触らない）。位置・健康・写真の原本を含む私的な組が、暗号化されない持ち運べる媒体に上限なく残り、本人が手で消すしかない。memory の 1 件目・末尾は「別の PC の管理者が読める」までで、「アプリ内で消した後も古い置き場の組には残り続ける（37 日で消えない）」という、消せなくする扉が形 A に書かれていない。
- 直し方の案: `lost[0]` と保持の `tldr` の 37 日に「今の置き場の組について」と限定を足し、memory に前の置き場の組が残り続けること（消す口は本人の手だけ）を 1 件足す。
- 処置: fixed: memory に一方通行の扉「前の置き場・選び直す前・消した後の組はサーバがもう消さず、本人が手で消すまで残る」を足し、scope.residual にも置いた。lost[0] の「最長およそ 37 日」は Q1・Q6 に依る点で、Q8 の答えでは変えられない（変えると合意を引き継げない）ので、上の 2 か所で限定を補った

## R11 — place.4「既定の置き場へ回った日の最初の回は完全になる」が D35 より強い
- 対象: impact.features[place.4].text
- 種類: 言い切り
- 指摘: D35（design.md:228）は「既定の置き場に取れた組が無ければ完全」で、増分は「同じ置き場の 1 つ前の組」に対して取る。選んでから日が浅く、既定の置き場に直近の組（選ぶ前のもの）が残っていれば、その回は増分になりうる（D11 の 10 日を超えなければ）。「最初の回は完全」は置き場を替えた直後の選んだ置き場についてだけ正しい。
- 直し方の案: 「既定の置き場に 1 つ前の組が無い、または要約が足りないときは完全」に直す。
- 処置: fixed: place.4 を「既定の置き場に直近の組が無ければ完全」に直した

## R12 — S6 の `decision`「NTFS に整えて」は、外付けの中身を消す操作を軽く言う
- 対象: impact.scenarios[S6].decision / R13.legit
- 種類: 言い切り
- 指摘: exFAT・FAT32 の外付けを NTFS にするのは、ふつう整形（外付けの中身が消える）で、その外付けに他の用途のデータがある本人には軽くない。R13 は「選べないかもしれない」と P15 の未確認に合わせているのに、S6 の `trigger`「読み返すと同じにならない」と `result` は exFAT で起きる前提で書かれている（P15 は確かめていない）。`not_examined` に出しているので重大ではないが、`decision` が「整えて」で済んでいる。
- 直し方の案: 「別の NTFS の外付けを用意する（整形すると中身は消える）か、既定の置き場で使う」に直す。
- 処置: fixed: S6 の initial を「exFAT がそうなるかは確かめていない」に、basis を unconfirmed に、decision に「整形すると中身は消える」を書いた

## R13 — R13 の `target`「別の PC から読める場所」は、このルールでは防げない
- 対象: impact.rules[R13].target
- 種類: 言い切り
- 指摘: backup-dir が断るのはネットワークの場所と、権限を付けて読み返せない置き場だけ。place.9 と memory 末尾が言うとおり、NTFS の外付けを別の PC に挿せばその PC の管理者は読める。R13 の `target` の「別の PC から読める場所に組ができること」は、このルールが防ぐことと食い違う。
- 直し方の案: `target` を「ネットワーク越しや、権限を付けられない場所に組ができること」に限る。
- 処置: fixed: R13 の target を「ネットワーク共有やほかの利用者が読めるフォルダ」に限り、別の PC の管理者は防がないと書いた

## R14 — recovery.can と overview が、C: の保持の消え方（R15）と「守らない」の限定を揃えていない
- 対象: impact.situations[recovery].can、impact.overview
- 種類: 言い切り
- 指摘: `recovery.can`「C: を失っても選んだ置き場の組は残る」は、外付けに毎日届いた場合の話。届かない日の組は C: にだけあり（D35）、C: を失えば無い。また `overview` の「C: のドライブの故障からは守らない」は、since_last が「既定のままの話として読む」と断っているだけで、限定は overview の文に無い。読み手は overview だけを読むことがある。
- 直し方の案: `recovery.can` に「届いた日の分」を足し、overview は「既定の置き場のままなら」を文に入れる（合意した文の変更が要るなら、since_last の説明を残す）。
- 処置: fixed: recovery.can を「選んだ置き場に届いた日の組は残る」に直した。kept: overview は合意したときの文で、答えの写しで変えると合意を引き継げないため変えない。since_last に「既定の置き場のままの場合の話として読む」を書いてある
