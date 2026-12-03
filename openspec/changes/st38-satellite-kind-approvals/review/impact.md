# impact-review — st38-satellite-kind-approvals

seen: IMP-01 medium, IMP-02 medium, IMP-03 low, IMP-04 low

## R1 — 外部 AI への最初の承認（8 種類）が帰結の欄に無い
- 対象: impact.memory[0] と impact.findings / impact.lost
- 種類: 新しい帰結
- 指摘: memory の 1 件目は「本人が何もしなくても外部 AI へ渡る・取り消しても戻らない」と書く。しかし findings にも lost にも、これを受ける IMP が無い。IMP-01（退避から戻す）は、この帰結の一部を別の入口から書いたものにとどまる。外部 AI へ渡す 8 種類には、位置・ブラウザ履歴・健康・アプリ利用が入る。docs/handoff/ST27.md:30 は、稼働状況に入る c01-health-permission の許可の状態も外部 AI へ出ると書く。impact はこれを拾っていない。Q1 は推奨のままで、「検索・視聴を承認しない」以外の 7 種類の渡し方を本人が選べる場は、移行の前に無い。unknowns も無い。
- 直し方の案: 「更新した時点で外部 AI が 8 種類を読む承認を持つ」を IMP にする。重大度は、ST27・ST45 の後で戻せない点を根拠に置く。ST27 への申し送りで足りるのか、更新の前に確かめる場があるのかを `if_accepted` / `unknowns` に書く。
- 処置: fixed: IMP-05（medium）を足した。外部 AI の 8 種類が ST27・ST45 の後に本人の操作なしで渡り戻らないこと、稼働状況に入る健康データの権限の状態（docs/handoff/ST27.md:30 を E14 で引く）、渡し始める前の見直しの場が仕様に無いことを unknowns に書いた。medium にした理由（ST27・ST45 まで何も渡らず、その間に画面で取り消せる）は text に書いた

## R2 — IMP-01 の重大度と選択肢が、戻せない帰結を軽く見せている
- 対象: impact.findings[IMP-01]（severity・options[1]・harm）
- 種類: 重大度 / 閉じ方
- 指摘: 取り消した外部 AI の承認が、退避から戻すと無言で復活する。ST27・ST45 の後なら、渡った記録は戻らない（memory の one_way_door）。これは「気づけない・配った後では直せない」に当たる。それでも medium で、unknowns は「頻度」と「ST32 の挙動」だけである。選択肢 2「戻すと全部が退避の時点に戻るのと同じ」は、プライバシーの取り消しが静かに外れる点を、一般の巻き戻しと同じ重さに見せている。選択肢 1 は ST32 がまだ無い（coverage.not_examined に「上流が無い」と書いてある）ので予定にとどまり、いま進めて安全とは言えない。verification の表にも、この場面を確かめる行が無い。
- 直し方の案: high にするか、medium のままなら理由を書く。ST32 が決まるまでの手当て（戻した直後に承認を全部「承認待ち」へ落とす、など）が実在するかを書き、verification に行を足す。
- 処置: kept: IMP-01 は medium のまま。理由（ST27・ST45 より前は何も渡らない・戻す手順 ST32 がまだ無い）を text に書いた。選択肢 2 を「取り消しの決定が、本人に知らされずに退避の時点へ戻る」に書き直し、手で戻す手順（ST30）が見直しに触れるかを unknowns に足し、verification に ST32 の上流で確かめる行を足した

## R3 — situations[rollback].can が確かめていない戻し方を言い切っている
- 対象: impact.situations[rollback].can
- 種類: 言い切り
- 指摘: 「更新の前に取った退避から戻せば、前の版のサーバで動く」は basis: spec で、refs は D2 だけ。戻す手順は ST32 で、E6 は「本人が使う戻す命令は作らない（ST32）」と書き、上流もまだ無い。ST30 の退避が移行の版の記録ごと戻るかも、この分析は読んでいない。仕様の Scenario を写した文でもない。
- 直し方の案: 「ST32 が決まるまで未確認」と限定する。または ST30 の退避の中身を読んで、basis を derived にする。
- 処置: fixed: situations[rollback].can を「この分析では前の版へ戻す道を確かめていない。戻す手順は ST32」に直し、basis を unconfirmed にした

## R4 — D2 の根拠 E11 が、主張の「画面から選び直せない」を支えない
- 対象: impact.dependencies[D2].evidence（E11）
- 種類: 根拠
- 指摘: E11（design.md:46）は「トリガは挿入にしか効かない」と言うだけで、これは ORDER で ST38 より前の移行が足した行を指す。D2 の affects は「後の Story が書き忘れた論理ソースは未分類になり、画面から選び直せない」である。後半は D19（選び直しは製品だけ）から言え、E11 からは言えない。E11 だけを挙げると、観測ではなく推測であることが隠れる。
- 直し方の案: evidence に D19 を言う design.md の行を足す。または `basis` を guess にして unknowns に書く。
- 処置: fixed: D2 の evidence に design.md:182（D19 の「で始まる論理ソースだけを選び直せる」）を E12 として足した

## R5 — D6 の前提の書き方が、現状のコードと S1 の決定欄と食い違う
- 対象: impact.dependencies[D6].assumes と impact.scenarios[S1].decision
- 種類: 根拠
- 指摘: D6 は「数えはログインとパスワードを変える API の失敗だけ」と書く。web_session.rs:1350・1540 の照合の呼び出しを見ると、ST56・ST59 の口（/collector-setup・/collector-token。lib.rs:4625-4626）も同じ数えを共有している。design.md:13 も同じ内容である。S1 の決定欄「ST59 から同じ数えを共有している」とは合うが、D6 の「だけ」とは合わない。
- 直し方の案: D6 の assumes を、実際の共有先（ログイン・パスワード変更・collector 系の口）に書き直す。
- 処置: fixed: D6 の assumes を、ログイン・パスワードを変える API・/collector-setup・/collector-token で共有している今の形に書き直し、lib.rs:4625 を E13 として足した

## R6 — IMP-04 の探した範囲が、unknowns の穴と食い違う
- 対象: impact.findings[IMP-04] と impact.dependencies[D3][D4]
- 種類: 依存の見落とし
- 指摘: 呼び出し元は、smoke・録画・e2e を挙げている。web/src/satellites.ts（発行の呼び出しと本文の型）、web/src/__tests__/satellites.test.tsx、crates/server/src/satellite_admin_tests.rs も /credentials を呼ぶ。tasks.md の Task 4・9 には入っているが、impact の dependencies には無い。書いてあるのは、リポジトリの外と、smoke・録画・e2e だけである。発行の画面そのものは T8 の範囲なので害は軽いが、coverage.examined の「発行を呼ぶ側（画面・…サーバの試験）」は、依存の表に落ちていない。
- 直し方の案: D3・D4 に画面と試験の呼び元を足すか、「tasks が直す」とまとめて 1 件にする。
- 処置: fixed: D4 の who に web/src/satellites.ts・satellites.test.tsx・satellite_admin_tests.rs を足した（どれも Task 4・Task 9 が直す）

