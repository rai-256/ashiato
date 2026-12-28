# impact-review — ch44-updater-no-state-read

seen: IMP-01 medium, IMP-02 low

## R1 — ST64 は update-check-install.sh も触る（D6・D7 の範囲が狭い）
- 対象: impact.dependencies[D7]（と D6、coverage.examined の「同じスクリプトを触る走っている change」）
- 種類: 依存の見落とし
- 指摘: D7 は ST64 が触るのを update-apply-install.sh だけと書いているが、ST64 の tasks.md:69（5.1）は install-check.sh・update-check-install.sh・update-apply-install.sh・soak-install.sh の 4 本を挙げ、「続けて入れる段を試験の zip と公開鍵で通す」と書く。CH44 の tasks 2.1 が直す update-check-install.sh:250 の判定は、その段を通る場面の中にある。ST64 が先に入ると、CH44 が確かめたい場面の入れ方（zip・署名ファイル・環境変数）も変わる。さらに ST64 の 6.1 と ST31 の tasks は crates/installer に触る（ST31 は `last-received`）ので、main.rs で textual な衝突もありうる。D6 の evidence E11 も、CH43 が「CH44 を待つ」ことの根拠にはならない（ch43 の tasks.md:77 は「赤なら止めて聞く」だけ。待つ決定は docs/changes/CH44.md:28 にある）。
- 直し方の案: D7 の who・assumes に update-check-install.sh と installer の別の change の編集を足し、D6 の evidence を CH44.md:28 に替える。
- 処置: fixed: D7 の who・assumes・affects に update-check-install.sh と入れ方の変化を足し、D8（ST31・ST64 の crates/installer の編集）を足した。D6 の根拠 E11 を docs/changes/CH44.md:28（本人の決定）に替えた。coverage.examined に ST31 を足した

## R2 — 「更新係のプログラムは update フォルダを開かない（コードで確認）」の根拠が不在を示していない
- 対象: impact.overview / dependencies[D1] / lost[0] / rules[R1].legit（E4）
- 種類: 根拠
- 指摘: E4（crates/update-check/src/lib.rs:53）は更新係が自分の置き場 `C:\ProgramData\ashiato-updater` を持つ行で、update フォルダを読まないことは示さない。「開かない」は検索して見つからなかったという不在の主張である。D1 の searched は T1 にあるが、crates/updater・update-check を何で探したかが書かれていない。私が crates/updater/src と crates/update-check/src を `update`・`ProgramData`・`state_dir` で探した範囲では、状態の置き場への参照は見つからなかった。結論は外れていないが、書き方は「確かめた」より「この検索では見つからない」が正しい。
- 直し方の案: D1 に、探した語と範囲を `searched` として足し、overview の「（コードで確認）」を「（検索した範囲では見つからない）」にする。
- 処置: fixed: overview・features[grant].gist・sections.makes・lost[0].who・rules[R1].legit・D1.assumes を「検索した範囲では見つからない」に直し、T1 の searched に探した範囲と語を足した

## R3 — carryover / update の can が未確認の前提を落として言い切っている
- 対象: impact.situations[update].can・situations[carryover].can・scope.covers
- 種類: 言い切り
- 指摘: 「版を上げる更新で、前の版が付けた項目が消える」「本番の PC は項目が消える」は、仕様の Scenario を写している（basis: spec）。一方、同じ分析が residual で「下のファイルが受け継いでいた項目が /T なしで消えるかは CI で初めて分かる」、IMP-01 で「項目が無い置き場で /remove:g がどう終わるか未確認」と書いている。さらに本番の PC で更新係が登録済みかも not_examined に置いている。これらが外れれば can は成り立たないのに、can の側に条件が無い。update-check-install.sh:250 の判定は `/T` で状態の置き場全体を見るので、受け継いだ項目が残れば CI は赤になるが、本番で赤になるのは配った後である。
- 直し方の案: can に「CI で確かめるまでは見込み」を足し、basis を spec のままにせず unconfirmed の IMP・residual を引く。
- 処置: fixed: situations[update]・[carryover] の can に「CI で確かめるまでの見込み」と前提を書き、basis を unconfirmed にした。carryover の cannot に、本番で更新係が登録済みかは未確認と書いた

## R4 — IMP-02 は low でよいが、acceptance の 2 本目がその状態を見逃す
- 対象: impact.findings[IMP-02].harm / impact.acceptance[1]
- 種類: どれくらい困るか
- 指摘: harm の「本人には見えない。その SID で動くプロセスは無い」は、更新係が未登録の間だけ正しい。NT SERVICE の SID は名前から決まるので、同じ名前で登録し直した瞬間に残った項目が効く。登録し直しは docs/install.md:46 で走らせ直し（登録の後に消える）と決めてあるため低いままでよいが、「手で sc create して戻す」道は塞がれていない（unknown に無い）。また acceptance の「icacls に NT SERVICE\ashiato-updater の行が無い」は、IMP-02 の状態（SID の文字列で残る）では空振りで通る。IMP-02 が「名前の判定には見えない」と書いているのに、受け入れの判定が同じ名前の判定で、本番の完了の確認にならない。
- 直し方の案: acceptance[1] に、更新係の登録が無い PC では SID の文字列（S-1-5-80-…）の行も探す、または「登録済みの PC に限る」と条件を書く。unknown に手で登録し直す道を足す。
- 処置: fixed: acceptance の 2 本目を「更新係が登録済みの本番の PC」に限った。IMP-02 の harm.who を「未登録の間は」に直し、unknown に手で sc create して登録し直す手順を足した

## R5 — IMP-01 の harm が、止まった後に繰り返し止まることを書いていない
- 対象: impact.findings[IMP-01].harm・text / dependencies[D3]
- 種類: どれくらい困るか
- 指摘: 走らせ直しの cleanup は updater_acl_commands の後（main.rs:2917-2945 の分岐）に置くので、0 以外で終わるなら毎回同じ所で止まる。docs/install.md:46 は更新係を足す手段が「走らせ直し」しか無いと書いている。つまり落ちるなら、走らせ直しでも更新でも、この版のインストーラでは続ける道が無く、古い版のインストーラに戻すしかない。harm の who・link は「失敗として見える」「CI で赤」までで、この継続の深さが無い。medium・unconfirmed の置き方自体は、CI の既存の更新の場面（同じ commit から組むので項目が付かない: ci.yml:695）が実際に同じ道を通るので妥当だが、閉じ方が CI だけなら、走らせ直しの場面にも項目が無い状態の確かめがあるか（tasks 3.1 は項目を付けた場面だけ足す）を明示するべき。
- 直し方の案: harm.when に「毎回」を足し、verify に走らせ直しで項目が無い PC の場面が既存のどれに当たるかを書く（無ければ 3.1 に足す）。
- 処置: fixed: IMP-01 の harm.when に、走らせ直しは毎回同じ所で止まり、この版のインストーラでは続けられないことを足した。verify に、項目が無い状態で消す命令が走る既存の場面（「同じ版で走らせ直すと、更新の手順に入らない」と既存の更新の場面）を名指しした。tasks は reading の段では変えない

## R6 — D3 の holds が unknown のままだが、コードの位置からは範囲が言える
- 対象: impact.dependencies[D3]
- 種類: 根拠
- 指摘: D3 の「落ちたら更新の印を書く前に止まる」は、update_install_attempt（main.rs:1779-1803）で update_directory_acl_command の直後（write_update_stage の前）に cleanup を置く設計なので、コードの順では言える。ただ、update_install_with_rollback（main.rs:1594-1603）は `update_stage_path(layout).exists()` だけで分けるので、前の失敗した更新の印が残っていればこの経路でも戻しに入る。印が成功・失敗の後に消えるかは見ていない。E7 はこの分岐の入口で、印が無いときを言うだけ。したがって「前の版のまま止まる」（IMP-01.text）は印が無いときの話で、印が残る PC は別の帰結になる。
- 直し方の案: D3 の assumes に「前の更新の印が残っていないとき」を足し、残るときの扱いを unknowns に入れる。
- 処置: fixed: D3 の assumes に「前の失敗した更新の印が残っていないとき」を足し、IMP-01 の text と unknowns に印が残る PC の扱いを書いた

## R7 — 決定の ID が 2 系統で衝突している
- 対象: impact.dependencies[].id と refs.decisions（D1〜D6）
- 種類: 言い切り
- 指摘: dependencies の id（D1〜D7）と、design の決定（D1〜D6）が同じ綴りで、dependencies[D5]（docs/install.md の手で消す手順）と situations[mixed].refs.decisions の「D5」（design D5=開発版）は別物。findings の `deps: ["D3","D4"]` は依存側だが、`decisions: ["D2"]` は設計側で、読み手が取り違えやすい。意味は変わらないが人間が「同意する」を選ぶ表なので混乱の元になる。
- 直し方の案: dependencies の id を DEP-1 のような別の綴りにする。
- 処置: kept: go_brief が依存の id を D<n> の形に限る（check_dependencies の fullmatch）ので、別の綴りにできない。HTML は依存の表と決定の出所を別の場所に描く
