# CH44 の仕様の検査（spec-review、`spec --draft`）

対象: `openspec/changes/ch44-updater-no-state-read/`（proposal.md・specs/distribution/spec.md・design.md・tasks.md）と `docs/changes/CH44.md`。
材料: deep.md・deep-questions.json・premises.md・review/deep.md・正典 `openspec/specs/distribution/spec.md`・
`crates/installer/src/{commands,main,lib}.rs`・`tools/release/update-{check,apply}-install.sh`・`.github/workflows/ci.yml`。

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate ch44-updater-no-state-read --strict` | valid（rc=0） |
| `python3 scripts/check_chain.py .` | chain: OK（warn 1 件は FR-109。この change と関係なし） |
| `python3 scripts/check_scenarios.py . ch44-updater-no-state-read` | FAIL（rc=1）。担保の無い Scenario 3 件はこの change が足した 3 本（「前の版が付けた更新係の読みは、版を上げる更新で消える」「…同じ版の走らせ直しで消える」「インストーラが更新の置き場に付ける権限は、更新係を名指さない」）。上流の段では印が無いのが当然で、tasks 1.1・3.1 が印を置き 4.2 が確かめる。ほかの warn はこの change と関係なし |
| `python3 scripts/review_triage.py . ch44-updater-no-state-read` | triage: OK（指摘 5 件。仮決め 0・要件へ戻すもの 0） |
| `python3 scripts/spec_overlap.py candidates . ch44-updater-no-state-read` | `[]`（0 件） |
| `python3 scripts/wording.py …/spec.md …/design.md` | 1 件（spec.md:5「合言葉」）。MODIFIED で写した既存の文で、この change が書いた文ではない |

追加で確かめたこと:
- spec の段で訂正した前提（登録されていないサービスは `*S-1-5-80-…` で渡しても icacls が 1332 で落ちる）: `git show ba0970130` の時点で `service_principal` は既に `*{sid}` の形で、コミットの説明が「サービス SID を名前解決できず 1332」と書いている。訂正は根拠がある。`/remove:g` も同じく落ちるかは未確認だが、掛けない側へ倒すのは安全側で、走らせ直しでは登録の後に置く（D2 の 3.）ので更新係を足し直す回も拾える。
- D4（仮）の出所: `gh run view 49616288008` で `install-windows` の `update-check-install.sh`（配る zip）の段が `NG: 状態の ACL に更新係がある` で落ちている。CH43 のブランチの 250 行は design D4・tasks 2.1 の字面と同じ（`git show origin/feat/ch43-fix-pipefail-grep-q-race:tools/release/update-check-install.sh`）。赤の出所としては成り立つ。さらに D3（仮）の前準備で「項目を付けた後に `icacls … /T` に更新係の行がある」ことを同じ判定の形で見るので、CH44 の CI の中でも判定の命令が項目を拾えることの陽性の対照になる。
- premises の 1 行目（更新係は更新の置き場を開かない）: `crates/updater/src`・`crates/update-check/src` で `ProgramData` を引くのは `update-check/src/lib.rs:48,53`（`ashiato-updater` の置き場）だけ。
- D3（仮）の時間: main の最近の成功の run で `install-windows` は約 66 分（上限 125 分）、`update-apply-install.sh` の段は約 36 分で 34 場面。2 場面を足しても反転条件には届かない見込み。

---

## R1. 本人に見せる Q2 の選択肢 A は「CH44 の PR で赤から緑を見る」と約束しているが、推奨で書いた design D4（仮）はそれをしない
- 成果物: openspec/changes/ch44-updater-no-state-read/design.md
- 根拠: `deep-questions.json:59,62-64`（Q2 の A の label「CH44 の CI で赤から緑を見る」、gain「CH44 の PR だけで、直す前に赤・直した後に緑を確かめられる。merge の前に分かる」、cost「赤で終わるまで次の push を待つ」）と `design.md:76-83`（D4（仮）「直す前の赤は、CH43 の run と単体の試験で見る。CH44 の PR では緑を見る」）。`deep.md:13` も A の字面のまま。本人が推奨のまま「回答をコピー」すると、問いの A（CH44 の中で赤を見る）に同意した記録が残り、仕様はそれと違うことをする。D4（仮）の判断そのもの（下流は Task ごとに push せず、`ci.yml:7-9` の取り消しで「判定の 1 行だけのコミット」の run を走りきらせる手順が無い）は妥当で、赤の出所の run 49616288008 も確かめた
- kind: premise
- 提案: 答えを受ける前に、Q2 の A の label・gain・cost・図を D4（仮）の形に直す（「判定の 1 行を CH43 と同じ字面で入れ、CH44 の PR では緑を見る。直す前の赤は CH43 の run 49616288008 と、CI の前準備で項目を付けた後に判定が拾うことで見る」。cost から「赤で終わるまで次の push を待つ」を外す）。本人が CH44 の中での赤を求めるなら、D4 の反転条件（使い捨てのブランチで 1 回走らせる）を C の選択肢として並べる。
- 処置: escalated —— 第 1 回の問いがまだ本人に渡っていないので、Q2 の A の label・gain・cost・図・context を design D4（仮）の形に直して本人に返す（deep.md の Q2 に R1 を書いた。HTML を作り直した）。CH44 の中での赤を求めるなら自由記入で、と context に書いた

## R2. Task 1.1 の検証は、Task 1.2 がする呼び出し側の直しが無いとコンパイルで落ちる
- 成果物: openspec/changes/ch44-updater-no-state-read/tasks.md
- 根拠: `tasks.md:28`（1.1 で `update_directory_acl_command` の引数 `updater_registered` を外す）と `tasks.md:39`（2 つの呼び出しから `service_exists(..)` の引数を外すのは 1.2）。呼び出しは `crates/installer/src/main.rs:1794,2800` で、どちらも `#[cfg(windows)]` の外（`main.rs` の `cfg` は 68・335・493 行など別の関数だけ）。`cargo test -p ashiato-setup` は bin の試験も組むので、1.1 を終えた時点で `main.rs` が 2 引数で呼んでいて組めない → 1.1 の検証 `cargo test -p ashiato-setup ch44_`（tasks.md:34）が rc≠0。lib.rs の既存の試験 `st58_update_directory_acl_names_updater_only_when_registered` も 2 引数で呼ぶ（lib.rs:622,629）が、こちらは 1.1 で置き換えるので問題ない
- kind: technical
- 提案: 「2 つの `update_directory_acl_command` の呼び出しから `service_exists(..)` の引数を外す」を 1.1 へ移す（1.1 の検証に `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` も足す）。1.2 は消す関数の置き場と 3 か所の呼び出しだけにする。
- 処置: fixed 1.1 —— `main.rs` の 2 つの呼び出しの直しを 1.1 へ移し、1.1 の検証に clippy（windows-gnu）を足した。1.2 は消す関数と 3 か所の呼び出しだけ

## R3. D4（仮）が CH44 の中の「直す前の赤」に挙げる Task 1.1 の試験は、直す前のコードではコンパイルで落ちるだけで、違反を拾うことを示さず、証跡も残らない
- 成果物: openspec/changes/ch44-updater-no-state-read/design.md
- 根拠: `design.md:80`（「CH44 の中では Task 1.1 の単体の試験を直す前に落ちることで見る」）、`tasks.md:30-33`（新しい試験は 1 引数の `update_directory_acl_command(layout)` と、まだ無い `updater_cleanup_commands` を呼ぶ）。直す前のコード（`commands.rs:1312` は 2 引数、`updater_cleanup_commands` は無い）ではどちらも組めずに落ちる。tasks に「落ちた」を確かめるコマンドも終了の条件も無い（`tasks.md:30` は手順の文だけ）
- kind: technical
- 提案: D4 の「CH44 の中の赤」から Task 1.1 を外し、出所を CH43 の run 49616288008 と D3（仮）の前準備の陽性の確かめ（項目を付けた後に同じ判定の命令が拾う）にする。単体の試験の赤を残すなら、1.1 に「今の 2 引数の `update_directory_acl_command(&layout, true)` に更新係の SID が無いことを主張する試験を先に書き、`cargo test -p ashiato-setup ch44_` が rc≠0 で、出力に assertion の失敗（`panicked at`）がある」ことを検証として置く。
- 処置: fixed D4 —— D4 の CH44 の中の赤から Task 1.1 を外し、出所を CH43 の run 49616288008 と D3（仮）の前準備の陽性の確かめにした。tasks 1.1 の「直す前に落ちることを見る」を消した

## R4. Scenario「インストーラが更新の置き場に付ける権限は、更新係を名指さない」は 2 つの命令の主張を束ね、消す命令の条件（登録済み・置き場あり）を言っていない
- 成果物: openspec/changes/ch44-updater-no-state-read/specs/distribution/spec.md
- 根拠: `spec.md:53-56`（THEN が「付ける命令に更新係の SID が無く」と「消す命令は更新の置き場の 1 つだけを対象にして、更新係の SID だけを名指す」の 2 つ。名前は前者だけ）。`tasks.md:31-33` は 2 本の試験（`ch44_update_directory_acl_never_names_updater` と `ch44_updater_cleanup_removes_only_updater_from_update_directory`）に同じ印を置くので、片方を消しても印は残り check_scenarios は緑になる。また 2 本目が確かめる「どちらかが偽なら 0 本」（tasks.md:33。design D2（仮）の条件）は Scenario のどこにも無い（Requirement の WHEN が「更新係のサービスが登録されている」を言うだけで、置き場が無いときは言わない）
- kind: technical
- 提案: 2 つに割る。(a)「インストーラが更新の置き場に付ける権限は、更新係を名指さない」（付ける命令だけ）。(b)「更新係の項目を消す命令は、更新係が登録され更新の置き場があるときだけ、更新の置き場の 1 つから更新係だけを消す」（WHEN に 4 通りの組、THEN に「両方が真のときだけ 1 本、対象は `<状態の置き場>\update` の 1 つ、名指すのは更新係の SID だけ」）。試験の印を 1 本ずつに分ける。
- 処置: fixed specs/distribution/spec.md —— Scenario を 2 つに割った（付ける命令だけの「…更新係を名指さない」と、4 通りの組を見る「更新係の項目を消す命令は、更新の置き場があり更新係が登録されているときだけ組まれる」）。tasks 1.1 の 2 本の試験の印を 1 本ずつに分けた

## R5. 走らせ直しを止めない条件（更新係が未登録・更新の置き場が無い）は観測できる振る舞いだが design D2（仮）にしか無く、正典から落ちる
- 成果物: openspec/changes/ch44-updater-no-state-read/design.md
- 根拠: `design.md:58-62`（「更新の置き場が無ければかけない」「更新係が登録されていなければかけない」「命令が落ちたらインストーラはその場で止まる」）。どれもインストーラの rc と、置き場が作られないことで外から見える。spec の Requirement（spec.md:10）は登録の条件だけで、置き場が無いときと、走らせ直しが rc=0 で終わることを言う Scenario は無い。正典の「消した後にもう一度インストールする…走らせ直しと同じに続ける」（正典 spec.md:1572）と「更新係の無い前のインストールの上で走らせ直す…」（正典 spec.md:1285）の上に、ST58 より前の状態（更新の置き場が無い）で走らせ直す道ができる（review/deep.md R1）。`openspec archive` は design を正典に写さない
- kind: technical
- 提案: Requirement に「更新の置き場が無いときは消す命令をかけず、作りもしない」を足し、R4 の (b) の Scenario（命令の組み立ての段で、置き場なし → 0 本）で担保する。Windows の実地で見る場面は足さなくてよい（前の版の zip が同じコミットから組まれ、置き場の無い状態を CI で作るのは重い）。
- 処置: fixed specs/distribution/spec.md —— Requirement に IF の 1 文（置き場が無い・未登録なら消す命令をかけず、置き場を作らずに続ける）を足し、R4 の 2 つ目の Scenario で担保する

## R6. CH44.md の「壊してはいけないもの」「価値」が空で、依頼の節に雛形の文が残っている
- 成果物: docs/changes/CH44.md
- 根拠: `docs/changes/CH44.md:51-53`（「壊してはいけないもの」が雛形の文「（上流が深掘りの後に書く…）」のまま）、`:13-14`（「価値」が空）、`:31`（「（`hx change` の依頼の逐語。上流の深掘りの後に…整える）」が残る）。この change は ACL の 1 主体だけを変える直しで、変えてはいけないものが本体に近い: 更新の置き場のサーバと DB のサービスの読み・書けないこと、Administrators と SYSTEM の書き、更新係の置き場（`C:\ProgramData\ashiato-updater`）の権限、同じ版の走らせ直しが更新の手順に入らないこと、更新係が未登録・置き場が無いときに走らせ直しが止まらないこと。proposal.md:37-38 の「変えないもの」と tasks.md:20 には書かれているが、確認バッチと archive の判定が読む CH44.md に無い
- kind: technical
- 提案: 「壊してはいけないもの」に上の 5 つを、それぞれ担保する既存の Scenario（正典「サーバのアカウントは、更新の途中の印を書けない」「同じ版で走らせ直すと、更新の手順に入らない」「更新係の置き場は、サーバが読めて書けない」）か、R5 で足す Scenario を添えて書く。「価値」に 1〜3 文（更新係を状態の置き場から切り離し、正典の守りに揃える）を書き、雛形の文を消す。
- 処置: fixed ../../../docs/changes/CH44.md —— 「価値」と「壊してはいけないもの」（5 つ。担保する Scenario つき）を書き、雛形の文を消した

## R7. 版を上げる更新と同じ版の走らせ直しの Scenario の THEN が 3 つの主張を束ねている
- 成果物: openspec/changes/ch44-updater-no-state-read/specs/distribution/spec.md
- 根拠: `spec.md:45`・`:51`（「rc=0 で」「どこにも `NT SERVICE\ashiato-updater` の項目が無く」「サーバと DB のサービスのアカウントが読めて書けない」）。後ろの 2 つは別の判定（`icacls … /T` の否定と `assert_update_acl`。tasks.md:59）で、3 つ目は正典の「サーバのアカウントは、更新の途中の印を書けない」（正典 spec.md:3104-3107）と重なる。tasks 3.1 は 3 つとも判定するので今は緑の取り違えは起きないが、場面の判定から 1 つを落としても Scenario の文からは分からない
- kind: technical
- 提案: THEN を「rc=0 で、状態の置き場とその下の全部に `NT SERVICE\ashiato-updater` の項目が無い」に絞り、サーバと DB の読みは既存の Scenario に任せる（CI の場面では引き続き `assert_update_acl` を走らせてよい）。残すなら、tasks 3.1 に 3 つの判定のどれが落ちても場面が落ちることを `--self-test` で見る行を足す。
- 処置: fixed specs/distribution/spec.md —— 2 つの Scenario の THEN を「rc=0 で、状態の置き場とその下の全部に更新係の項目が無い」に絞った。tasks 3.1 は `assert_update_acl` を引き続き走らせ、サーバと DB の読みは既存の Scenario に任せると書いた

## R8. 消す命令を組む関数の名前と形が design と tasks で違う
- 成果物: openspec/changes/ch44-updater-no-state-read/design.md
- 根拠: `design.md:51`（`commands::remove_updater_from_update_directory_command(layout)`。条件は `main.rs` の関数が見る、`design.md:52`）と `tasks.md:18,29`（`commands::updater_cleanup_commands(layout, update_dir_is_real, updater_registered)`。条件を引数で受けて 0 本か 1 本を返す）。tasks の形の方が R4 (b) の条件を単体で試せる
- kind: technical
- 提案: design D2 を tasks の名前と形（条件を引数で受ける純粋な関数＋ `main.rs` の `remove_updater_from_update_directory(layout, trace)`）に揃える。
- 処置: fixed D2 —— design D2（仮）を tasks の名前と形（`commands::updater_cleanup_commands(layout, update_dir_is_real, updater_registered)` と `main.rs` の `remove_updater_from_update_directory(layout, trace)`）に揃えた

## R9. Requirement の ★ CH44 の 1 行は Q1 が答えられたかのように書いており、「答えに依る部分」の表に載っていない
- 成果物: openspec/changes/ch44-updater-no-state-read/specs/distribution/spec.md
- 根拠: `spec.md:13`（「既に入っている PC の項目は更新と同じ版の走らせ直しで消す（深掘り Q1）」）。`design.md:33-39` の表と「Q1 が B なら」の差し替えの指示は Requirement の WHEN と走らせ直しの Scenario だけを挙げ、この ★ の文を挙げていない。Q1 が B なら正典に古い方の文が残る
- kind: technical
- 提案: 表の Q1 の行の「依る Requirement・Scenario」に ★ CH44 の文を足す（B なら「走らせ直しで」を外す）。
- 処置: fixed design.md —— 「答えに依る部分」の表の Q1 の行に ★ CH44 の行と IF の文を足し、B のときの差し替えに ★ の直しを書いた

## R10. D2（仮）の「未登録なら誰も読めない」は、後から更新係を登録し直す道で崩れ、Q1 の B の代償にそれが出ていない
- 成果物: openspec/changes/ch44-updater-no-state-read/design.md
- 根拠: `design.md:60`（「登録されていなければ、その SID で動くプロセスは無いので、項目が残っても誰も読めない」）。`docs/install.md:40-46` は更新係を `sc.exe delete` で手で消し、同じ版の走らせ直しで足し直す手順を案内している。更新の手順（`main.rs:1779-` の `update_install_attempt`）は更新係を登録しない（登録は `main.rs:2781`（初回）と `:2923`（走らせ直し）だけ）ので、更新係を消した PC で版を上げても項目は残り、その後の走らせ直しで登録された時点で項目が効き始める。Q1 が A なら D2 の 3.（登録の後）で消えるが、B だと次の版を上げるまで残る。`deep-questions.json` の Q1 の B の cost は「次の版を配るまで、本番の PC に項目が残る」だけ。また登録されていない SID の項目は icacls が名前でなく SID の文字列で出すので、`update-check-install.sh` の名前の判定（`grep -Fi 'NT SERVICE\ashiato-updater'`）は拾わない
- kind: technical
- 提案: D2（仮）の理由を「登録されていない間は効かず、走らせ直しで登録し直した後に D2 の 3. で消す」に直す。Q1 が B のときの差し替え（design.md:38）に「走らせ直しで更新係を新しく登録した回だけは消す命令をかける」を足すか、B の cost に「更新係を手で消して足し直した PC では、版を上げても項目が残り、足し直した後に効く」を書く。
- 処置: fixed D2 仮 —— D2（仮）の理由を「登録されていない間は効かず、登録し直すのは初回と走らせ直しだけで、3. は登録の後に置くので効き始める前に消える」に直した。Q1 が B のときの差し替えに「走らせ直しで更新係を新しく登録した回だけは消す」を足し、Q1 の B の cost に足し直した PC の代償を書いた

---

観点 1（deep の決定が正典に写っているか）: R1・R9 のほかは該当なし（確かめた範囲: Q1・Q2 は答え待ちで、推奨の答えが Requirement の WHEN・走らせ直しの Scenario・D2（仮）の 3.・tasks 1.2・3.1（Q1）、D4（仮）・tasks 2.1（Q2）に写っている。数値の決定は無い。「要件へ戻すもの」は無く、`docs/requirements.md` は変わっていない（`git status`）。凍結の後の日付の追記も無い）。

観点 2（Scenario が検証可能か）: R4・R7。ほかに Requirement の本文だけが言うことは R5。「Administrators と SYSTEM の書きは変えない」（spec.md:10）は正典の「サーバのアカウントは、更新の途中の印を書けない」（正典 spec.md:3104-3107）が言っており、`assert_update_acl` が CI で見るので指摘しない。

観点 3（置き場の誤り）: R5・R8。specs に関数名・crate 名・列名は無い（確かめた範囲: spec.md 全文）。proposal の Capabilities（`distribution` の MODIFIED 1）と `specs/distribution/` は一致し、`docs/stories/INDEX.md:112` の表で配布とインストーラは `distribution`。前倒しなし。

観点 4（tasks が検証を持つか）: R2・R3。ほかの `- [ ]` はコマンドと rc の終了の条件を持つ（確かめた範囲: 1.1〜4.2）。5.1・5.2 は物理の理由（deploy）つきの人間の確認待ちで、5.1 は `gh run view` の済みの条件を持つ。Task 3.1 は Task 1 の作るものを CI の段でだけ当てにし、手元の検証（`--self-test`・`--list`）は 3.1 だけで閉じる。Task 2.1 は CH43 が先に main に入ると差分が 0 行になり検証（`-eq 2`）が落ちるが、CH43 の CI は CH44 が入るまで赤なので先に入らない。

観点 5（change と依頼の一致）: R6。完了の判定は書かれ、deep の推奨・specs・tasks と合っている（確かめた範囲: CH44.md:55-65 の 1〜5 と tasks 1.1・1.2・2.1・3.1・5.1・5.2）。依頼の「どこまで」の 3 つ（読めない形に揃える／既に入っている PC が次の配布で直る道／CH43 の判定で赤が消える）はそれぞれ D1、D2（仮）・D3（仮）、完了の判定 4 が受ける。範囲を越える足し分は無い（`docs/install.md` の 1 行は「直る道」の注意書きで、利用者から見て変わる機能ではない。初めてのインストールで消す命令をかけるのは、依頼の「読めない形に揃える」の中）。

観点 6: 該当なし（`spec --draft` で、答えはまだ無い）。

観点 7: 該当なし（spec_overlap.py candidates が 0 件）。ファイルの重なり（`update-check-install.sh` の 250 行を CH43 と同じ字面で触る、`update-apply-install.sh` を CH43・ST64 も触る、`docs/install.md` を ST64・ST31 も触る）は Requirement の重なりではなく、proposal.md:61-66 が扱っている。

観点 8: 該当なし（確かめた範囲: 足した Requirement の 1 文・★ の 1 行・Scenario 3 本・design.md 全文。wording.py の 1 件は写した既存の文。「命令」「置き場」「項目」「更新係」は正典の distribution と同じ呼び方）。

観点 9: 該当なし（`explain.md` が無い）。
