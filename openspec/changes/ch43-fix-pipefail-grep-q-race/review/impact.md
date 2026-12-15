# impact-review — ch43-fix-pipefail-grep-q-race

seen: IMP-01 medium, IMP-02 medium, IMP-03 medium, IMP-04 medium

## R1 — 否定の形で新たに赤くなりうる範囲が Windows の job だけに絞られている
- 対象: impact.dependencies[D2] / impact.findings[IMP-01] / impact.lost[0] / impact.targets[T2].searched
- 種類: 依存の見落とし
- 指摘: D2 の who と IMP-01 は「install-windows の否定の判定」（install-check.sh:864・update-check-install.sh:250）だけを挙げている。しかし `! … | grep -…q` の形は Windows 以外にもある。`grep -rnE '^\s*!\s.*\|\s*grep\s[^|]*-[a-zA-Z]*q' tools` では、install-check.sh 13 行・update-check-install.sh 2 行・update-apply-install.sh / soak-install.sh 各 1 行のほかに、label.sh 2 行、number.sh 1 行、test-usage-volume.sh 1 行、android-st58-replace.sh 1 行が出る。これらは別の job（Linux・Android）で走りうる。これらで隠れていた違反が出ても merge は止まる。lost[0] の when / who は「この PR の install-windows」に限っており、IMP-01 の確かめ方（tasks 5.1 は install-windows だけを見る）では拾えない。lost の after は一般に「違反があれば毎回赤」と書いているので、書いてある範囲と確かめる範囲が合っていない。なお、`if ! … | grep -q; then` の形や install-check.sh の 13 行は、この grep の語句では数えきれていない可能性がある。
- 直し方の案: D2・IMP-01 の対象を「約 160 行のうち否定の形の全部（Windows 以外も）」に広げ、確かめ方に chain など他の job の緑も入れる。
- 処置: fixed: D2 の who を否定の形の全部（install-windows・chain の自己試験の label.sh / number.sh・エミュレータのスクリプト）に広げ、E11・E12 を足した。IMP-01 の text・harm・unknowns・verify と lost の when を chain まで広げ、確かめ方に tasks 3.4（書き換えたスクリプトの自己試験を全部）を入れた

## R2 — overview の効果の断定が、Windows 未確認と Q2 の除外を落としている
- 対象: impact.overview
- 種類: 言い切り
- 指摘: 「書き換えた行は、出力の大きさや終わる順で判定が変わらなくなる」は限定が付いていない。Linux は GNU grep の文書どおり（P9。CI では走らせていない）、Windows は IMP-03 / P10 で未確認（知識・確かさ 1）。overview の後半に除外の話はあるが、この前半の効果が Windows の行にも言えるかは書かれていない。「ほかに見つけていない」も、R1 のとおり Windows 以外の否定の形を探していない範囲について言っている。
- 直し方の案: 「Linux の grep では」と限定し、Windows 側は未確認と overview の中で言う。
- 処置: fixed: overview を「Linux の GNU grep では文書どおり」と限定し、Windows は確かめていない（IMP-03）と同じ段落で言った。「ほかに見つけていない」を「この分析の範囲では」にした

## R3 — IMP-02 の evidence が「新しい grep -q を足す」ことを支えていない
- 対象: impact.dependencies[D4] / impact.findings[IMP-02] / evidence E6・E7
- 種類: 根拠
- 指摘: E6（st64 tasks.md:72）は `install-check.sh --self-test` を検証として呼ぶ行で、`grep -q` を足す記述ではない。E7（ch21 tasks.md:127）の `grep -q` は検証コマンドの `bash -c '…'` の中で、pipefail の下の tools/ のスクリプトではない。この 2 つが示すのは「同じファイルに触れる／検証コマンドで grep -q を使う」までで、D4 の assumes（新しい pipefail 下の `… | grep -q` を足す）は言えない。IMP-02 は unknowns に書いているので重大度の置き方は妥当だが、D4 の basis を observed としているのは強すぎる。
- 直し方の案: D4 の basis を `guess` にするか、assumes を「同じファイルに触れる」までに縮める。
- 処置: fixed: D4 の assumes を「同じファイルに触れる。新しい grep -q を書くかもしれない（推測）」にし、basis を guess に下げ、E7 を外した。IMP-02 の unknowns も直した

## R4 — IMP-03 は「緑なら受け入れる」案が緑を根拠にしないと自分で書いているのに、閉じ方がそこで止まっている
- 対象: impact.findings[IMP-03].options / impact.situations[mixed]
- 種類: 閉じ方
- 指摘: options の 1 つ目の「install-windows が緑なら受け入れる」は、直後に「競合は確率的で、緑は直った証拠にならない」と書いている。自分の注記と選択肢が食い違っていて、これを選ぶと未確認のまま通る。premises.md の P10 は「spec の段で、直した枝で windows-latest の job を一度走らせて確かめる」と書いているが、tasks にその一度の実行の確かめ（例えば `grep -q` の形と `>/dev/null` の形を Windows の job で数百回走らせる）が入っていない。手当てが予定にとどまっている。
- 直し方の案: 試験を Windows で走らせる Task を tasks.md に足すか、IMP-03 を「未確認のまま進める」と明示して options から「緑なら受け入れる」を外す。
- 処置: fixed: IMP-03 の options から「緑なら受け入れる」を外し、「未確認のまま進める」と「仕様を直して Windows の確かめを tasks に足す」にした。tasks に P10 の確かめが無いことは、この段では仕様を直せないので open に「未解決」として出した

## R5 — Windows の競合の再現の試験が Linux でしか走らず、書き換えた Windows 行の確かめになっていない（既に IMP-03 にあるが、scope が合っていない）
- 対象: impact.scope.covers[1] / impact.situations[normal]
- 種類: 言い切り
- 指摘: scope.covers は「tools/ の pipefail のスクリプトにある `… | grep -q` の行」全体を対象としているが、situations[normal] の can は Linux の CI での話だけを根拠にしている（refs は Scenario の 1 本）。Windows だけで走る行（install-check.sh の実地の確かめ部分）は normal の can の範囲に入らない。
- 直し方の案: normal の can を「Linux の CI で」と限定し、Windows は mixed の側に寄せる。
- 処置: fixed: situations[normal].can を「Linux の CI で」に限定し、Windows は mixed の行に寄せた



# 第 2 回（2026-12-15。Q2 の写しの後）

前回の R1〜R5 の処置は今の go.json でも成り立っている（D2 の who は否定の形の全部・D4 は guess・IMP-03 の options から「緑なら受け入れる」は外れている・normal は Linux に限定・overview は限定つき）。IMP は全部 open で、reflected / dismissed の申告は無い。

## R6 — 意図して `grep -q` で早く閉じさせている自己試験の行が、書き換えの対象に入って試験が空になる
- 対象: impact.dependencies（欠け）/ impact.targets[T2] / impact.overview（「ほかに見つけていない」）
- 種類: 新しい帰結
- 指摘: `tools/release/check-ng-observations.sh:549-556` の Scenario「記録する命令の出力をパイプが途中で閉じても、終了コードは命令のものになる」は、`trap "" PIPE` のうえで `sc.exe query | grep -q "^FIRSTLINE$" || rc1=$?`（554 行）と `sc.exe query | true`（555 行）を **わざと** 踏み、パイプが先に閉じても記録の包みが rc を壊さないことを見る（子は `run_case` が `set -euo pipefail` で走らせる。529 行）。この 554 行は D3 の拾う規則（pipefail の下の `| grep -q`）に当たる。D3 の除外は「パイプとして実行されない文字列」だけで、ここは子の bash が実行するので除外されない。設計の除外の一覧（design.md:89-91）と tasks 1.1 の一覧は check-guards.sh:803 と check-api-token-reads.sh の 2 件だけ。D4 のとおり `>/dev/null` に直すと左は最後まで読まれ、この試験は閉じる状況を作らなくなる。試験は通ったまま（tasks 3.4 の自己試験は緑）で、守っていた性質（パイプが閉じても rc が命令のもの）が確かめられなくなる。しかも赤にならないので、IMP-01 の「違反が出れば赤」とも、tasks 3.4 の確かめとも別の穴である。同じ型（左の失敗を「わざと」起こす試験）が他にもありうる（`install-check.sh` の `ng_fake` 周辺 1905〜1983 行は見たが該当なし）。
- 直し方の案: 554 行を除外の一覧に理由つきで入れ、spec / design の D3 に「閉じる状況を作ること自体が目的の試験の行は除外」を足し、IMP を 1 件足す（または IMP-01 の text に入れる）。overview の「ほかに見つけていない」を直す。
- 処置: fixed: 仕様の抜けとして open（未解決）に置き、IMP-05（medium。選択肢に「仕様を直し、554 行を除外の一覧に入れる」）と依存 D9・根拠 E18・E19 を足した。overview の「ほかに見つけていない」を IMP-05・IMP-06 を挙げる文に直した。この段は仕様を書き換えないので、design D3 と tasks 1.1 は直していない

## R7 — 「取り出す値を変えずに」は行の値までしか確かめておらず、head と awk の差を落としている
- 対象: impact.situations[normal].can / impact.rules[R3].rule / impact.scope.covers[2] / walkthroughs W3
- 種類: 言い切り
- 指摘: Scenario と D8 の試験は「先頭の行が同じ」「最初に一致した行だけ」を見る。`head -n N` は最終行に改行が無ければ改行を足さないが、`awk 'NR<=n'` は足す。`$(…)` に取る行なら同じだが、ファイルへの書き出しや `cmp`・`printf '%s'` に直に渡す `head` では出力のバイトが変わる。`head -n "$count"` の count が数でないとき（head は落ち、awk は `-v` で 0 扱い）も変わる。T4 の searched に、約 95 行の `head` の右側（`$(…)` で取るか・直に使うか）を見たとは書かれていない。R3 の legit「止める場面は見つけていない」と、normal の「値が…左右されない」は、この範囲を落としている。
- 直し方の案: 「行の内容が同じ」に限定し、`$(…)` 以外で `head` の出力を使う行と `-n` に変数を渡す行を数えて unknowns に入れる（または D4 の「機械的に当てられない行」に加える）。
- 処置: fixed: 手元で確かめた（最後の改行が無いと awk は改行を足す。`head -n abc` は rc=1、`awk -v n=abc 'NR<=n'` は全部の行を出して rc=0）。IMP-06 を足し、R3・normal・scope.covers を「行の内容」に限り、T4 の searched に数えていない範囲を書き、early.1 に差を足した

## R8 — D8 / D6 の根拠が、依存の主張（書き換えた後も同じ値を返す）を支えていない
- 対象: impact.dependencies[D8].holds / impact.dependencies[D6].evidence
- 種類: 根拠
- 指摘: D8 は `holds: yes`・basis observed だが、E16（check-guards.sh:487）は書き換え前の awk の字面を示すだけで、書き換えた後（`_done { next }` の足し・`f && /^ - /{_done = 1; next}`）に同じ段が取れることは示さない。Scenario は `head` と単純な `exit` の形で、範囲指定（`f=1 … f&&…{exit}`）の形は試験に無い。`yes` は「いまの形が成り立つ」にとどまり、`derived`/`unknown` が正しい。D6 は backup-install.sh（323・866 行）も who に入れるが、evidence は update-apply（ci.yml:809）と install-check・update-check-install だけで、backup-install（ci.yml:824）の E が無い。
- 直し方の案: D8 の holds を unknown にして verify に「範囲指定の形の試験」を足す。D6 に ci.yml:824 の evidence を足す。
- 処置: fixed: D8 を holds unknown・basis derived にし、範囲を切り出す形を check-guards.sh の自己試験で見る verify を足した。D6 に E17（ci.yml:824 の backup-install.sh）を足した
