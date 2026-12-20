# CH43 deep-review（深掘りの問いの独立検査）

対象: `openspec/changes/ch43-fix-pipefail-grep-q-race/deep-questions.json`（Q1〜Q4。どれも `kind: open`、`loss` なし = B。推奨は Q1「-q を外す」、Q2〜Q4 は「依頼の外まで広げる」側）と
`premises.md`（P1〜P8）、依頼 `docs/changes/CH43.md`、`lane.json` / `lane-verdict.json`。

## 独立にやり直した手順の記録（問いの一覧を見る前）

- **手順 1（要件どうしの衝突）**: CH43 は `satisfies: []`。突き合わせたのは依頼の本文と lane の申告。依頼の「どこまで」1 行目は
  プロセス置換（`grep -Fxq -- "$name" < <(list_scenarios)`）を例に挙げ、2 行目は「同じ形に直す」と書く。lane.json の `why` は
  「一致の判定の意味は変えず」と書く。プロセス置換は左の命令の終了コードを捨てるので、肯定の形（`cmd | grep -q 期待 || die`）では
  「意味は変えず」と食い違う（P4 を手元で再現: `(printf 'x\n'; exit 3) | grep -x x >/dev/null` は rc=3、`grep -qx x < <(…; exit 3)` は rc=0）。
  → Q1 が扱っている。ほかに食い違いは無い
- **手順 2（扉の幅）**: 該当なし（確かめた範囲: CH43.md の front matter に `satisfies` も `doors` も無い。`requires: []`）
- **手順 3（新たな一方通行）**: 捨てる・変換する・外に出すものは無い（CI と開発のスクリプトの判定の書き方だけ。DB・送信・配布物の
  形式には触れない。`tools/release/build.sh` の配る中身にもスクリプトは入らない）。ただし、否定の形（違反を見つける検査）を直すと、
  いままで競合で隠れていた本物の違反が赤として表に出うる → R3
- **手順 4（日常）**: 偽の赤で自動 merge が止まる（依頼の実測。PR #516、job `chain` = ci.yml:882、install-check の自己試験は ci.yml:933）。
  本人の操作は増えない。該当する決定は無い
- **手順 5（既存コードの突き合わせ）**: `grep -rnP '(?<!\|)\|(?!\|)[[:space:]]*grep[[:space:]]+[^|]*-[A-Za-z]*q' tools/` で 160 行・43 本。
  うち自分で `pipefail` を持たないのは `tools/load-repeat.sh`（単体で走る。範囲外）と
  `tools/check-immutable.d/202610241210_st29-satellite-credentials.sh:10`（`tools/check-immutable.sh:7` の `set -euo pipefail` の下で `:1222-1226` が `.` で読む。範囲内）。
  行をまたぐパイプが 4 か所（install-check.sh:769-770・1337-1338、check-android-backup-rules.sh:43-44・46-47）あり、1 行の grep では拾えない → R4。
  否定の形は 34 行で、違反を見つける形（`! … | grep -q 悪いもの || die`）が 22 行、`if ! … | grep -q 期待; then` が 12 行。
  競合の再現: 手元（bash 5.3.9・GNU grep 3.12、`env -i PATH=/usr/bin:/bin bash`）で `a=(hit $(seq 1 20000))` を 200 回、
  `printf … | grep -Fxq` は 200 回失敗、`… | grep -Fx … >/dev/null` とプロセス置換は 0 回（P1〜P3 と一致）
- **手順 6（過去の取りこぼし）**: 当てはまる観点:「同じ型の不成立が一度出たら grep で横展開する」→ Q2・Q4 が扱っている。
  「構造の検査を新しく作る Task には、どの CI の job が毎回走らせるかを書かせる」→ Q4 の `context` に job の名前が無い → R9。
  「守る振る舞いを 1 か所壊して落ちるかを試す」→ 依頼の 3 行目（直す前に落ちる）が 160 行のどこまでを示すかが決まっていない → R5。
  時計・保存場所・通知・削除の族は当てはまらない（確かめた範囲: CH43 は台帳・時刻・本人の記録に触れない）
- **手順 7（族の網羅）**: 「読み手が先に閉じて左が書けずに落ちる」族: `grep -q`（Q1）／`head`・`grep -m`（Q2）／
  **`awk '…{ print; exit }'`（8 か所。抜け → R7）**／`grep -l`・`-L`（tools/ のパイプには実質 0）／`sed …q`・`| read`（0）。
  「競合が起きたときに倒れる向き」の族: 一致しているのに落ちる（依頼）／違反があるのに通る（Q1 の context）／
  **`if ! … | grep -q 期待` で、あるのに「無い」側の枝へ入る（12 行。問いには出ていないが直し方は同じなので問いは要らない）**。
  「直した後に起きること」の族: 偽の赤が消える（依頼）／**隠れていた本物の違反が赤になる（抜け → R3）**。
  「pipefail の下にある」の族: 自分で `set -o pipefail` を持つスクリプト／**`.` で読まれる節（抜け → R4）**／workflow の `shell: bash` の段（Q3）
- **手順 8（前提の確かさ）**: `premises.md` はある。`loss` を持つ決定は無いので、確かさ 4 未満の前提に `loss` のある決定が載る箇所は無い。
  P6（確かさ 3）は手元で走らせて 4 に上げられる（`head -n1` 100/100 失敗、`grep -m1` 100/100 失敗）→ R7。
  P2 の「入力を最後まで読む」は GNU grep 2.27 以降の文書どおりの振る舞いで、早く抜ける指定（-q・-l・-L・-m）を残すと成り立たない → R6・R7。
  premises.md:3「外の形式に依る決定は無い」は、CI の ubuntu-24.04（bash 5.2・GNU grep 3.11）と windows-latest の Git Bash（左が Windows の
  ネイティブの .exe）を測っていない → R8

---
## R1. Q2・Q3・Q4 は「依頼の外へ広げる」側を推奨にした B で、答えが無ければ仮の決定のまま範囲を越える
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/deep-questions.json
- 根拠: .harness2/docs/flow-gates.md:277（「範囲を越えるのは本人の答えだけで、仮の決定では越えない」）/ .harness2/docs/understanding.md:71（「範囲を越える必要が出たら、差分だけを A の問いにする（仮の決定では越えない）」）/ scripts/ask_wizard.py:169-171（`loss` も STOP_KINDS も無い問いは B = 未回答なら推奨で進む）/ 問い自身が範囲の外と書いている: Q2 `points[1]`「依頼が名指ししたのは grep -q だけ」、Q3 `why`「依頼の範囲の外にある」、Q4 `points[2]`「依頼には無い追加」/ 依頼 docs/changes/CH43.md:22-24（`tools/` の台本の `… | grep -q`）/ 問いの `note`「推奨のままでよければ触らずに」
- kind: conflict
- 提案: Q2・Q4 は、推奨（未回答のときの既定）を「依頼の範囲どおり」に置き換えるか、答えの要る問い（A。差分だけを問う）にする。どちらにもしないなら範囲の外の案として受け皿へ回す。Q3 は R2 のとおり削る。
- 処置: escalated — Q2・Q4。推奨（未回答のときの既定）を依頼の範囲どおりの側（grep -q だけ・常設しない）へ移し、広げる側は本人が選び直したときだけにした。note と各問いの points に「推奨は依頼どおり、広げるならここで選ぶ」と書いた。Q3（workflow）は R2 で削った

## R2. Q3 は不要。workflow の中に、pipefail で競合して落ちうる行が 1 つも無いので、どちらを選んでも差分が出ない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/deep-questions.json
- 根拠: `grep -nE '\|[[:space:]]*(grep[[:space:]][^|]*-[A-Za-z]*[qm]|head)' .github/workflows/*.yml` は 3 行だけ / ci.yml:513 はエミュレータの action の `script:` の中（ci.yml:508 `script: |`。P7 のとおり pipefail なし）/ ci.yml:740 の `head -5` は `echo` の引数の中のコマンド置換で、終了コードが段を落とさない（`bash --noprofile --norc -eo pipefail -c 'd=$(seq 1 200000); echo "x $(printf "%s" "$d" | head -5 | tr "\n" " ")" >/dev/null; echo survived'` → survived rc=0）/ vulns-nightly.yml:73 は `shell: bash` が無く（pipefail なし）、`find … -print -quit` は 1 行しか書かない
- kind: technical
- 提案: Q3 を削り、「workflow に落ちうる行は無い（ci.yml:513・740、vulns-nightly.yml:73 を確かめた）」を Q1 の `context` か design に事実として 1 行書く。
- 処置: fixed deep-questions.json — 旧 Q3 を削り、「workflow に落ちうる行は無い（ci.yml:513・740、vulns-nightly.yml:73）」を Q1 の context と premises.md の P7 に書いた

## R3. 抜け: 否定の形を直すと、いままで競合で隠れていた本物の違反が CI の赤として出うる。そのときこの change で製品を直すのか分けるのかが決まっていない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/deep-questions.json
- 根拠: P5（`! { echo bad; seq 1 200000; } | grep -q bad` は 200 回とも見逃し）= 否定の形では、違反があり出力が大きいときにほぼ毎回通っている。対象の多くは windows-latest の実地の確かめ（ci.yml:769 の job、ci.yml:789-790 が install-check.sh を走らせる）の中の安全の検査: install-check.sh:864・866（Docker / WSL）・955・1418・1419（ACL）・987（IPv6 の待ち受け）・1252（登録簿に合言葉の元の値）・1337-1338（一時の接続の規則）・1469（共有のアカウント）、update-check-install.sh:250 / Linux 側の自己試験の 2 つ（install-check.sh:1876、update-check-install.sh:413）はいま違反 0 件と手元で確かめた（`awk '/^self_test\(\)/{on=1} on' … | grep -cE …` → 0）。Windows 側は手元で確かめられない / lane.json `why`「製品のコード…には触れない」
- kind: defer
- 提案: 問いを 1 つ足すか、Q1 の `context` に「直した後に Windows の job で否定の形が赤になったら、製品の違反として別の change に分け、この change では <どう扱う> 」を既定として書く。製品のコードを直す側は依頼の範囲の外なので、出たときは差分だけを本人に問う。spec の段で、直した枝で windows-latest の job を一度走らせて確かめる項目を置く。
- 処置: escalated — Q3。「否定の形が本当の違反で赤になったら、止めて本人に聞く（製品の直しは別の change）か、この change で製品も直すか」を新しい問いにした。推奨は範囲どおりの「止めて聞く」。windows-latest の job を一度走らせる確認は spec の段で tasks に置く

## R4. 抜け: 「pipefail の下で」の洗い出しに、`.` で読まれる節と、行をまたぐパイプが入っていない（数も合わない）
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/deep-questions.json
- 根拠: tools/check-immutable.d/202610241210_st29-satellite-credentials.sh:10（`printf '%s' "$err" | grep -q "$3"`。自分では pipefail を持たないが、tools/check-immutable.sh:7 の `set -euo pipefail` の下で :1222-1226 が `.` で読む）/ 行をまたぐパイプ: install-check.sh:769-770、:1337-1338（否定の形）、check-android-backup-rules.sh:43-44・46-47 / Q1 `context`「約 160 か所（45 本）」に対し、1 行の走査では 160 行・43 本（自分で pipefail を持つのは 41 本、`.` で読まれる節 1 本、範囲外の load-repeat.sh 1 本）/ 依頼 CH43.md:23「`set -o pipefail`…の下で」
- kind: technical
- 提案: 問いにはしない（依頼の「pipefail の下で」から一意に決まる）。Q1 の `context` の数を直し、洗い出しの規則（`.` で読まれる `tools/*.d/` の節と、行末の `|` で続くパイプを含める。単体で走り pipefail を持たないものは除く）を design に書く。
- 処置: fixed deep-questions.json — Q1 の context の数を「約 160 行（43 本）」に直し、`.` で読まれる `tools/check-immutable.d/` の節と行をまたぐパイプを対象に含めると書いた。洗い出しの規則は spec の段で design に書く

## R5. 抜け: 依頼の「直す前に落ち、直した後に通る」試験が、どこに置かれ、160 行のどこまでを示すのかが決まっていない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/deep-questions.json
- 根拠: 依頼 CH43.md:24 / lane.json `why`「self-test か新しい検査として置き、要れば CI の job に 1 行つなぐ」（置き場が未定）/ 作った大きな入力で仕組みを再現する試験は、書き換えた 160 行の 1 行ずつを示さない（install-check.sh:1874 の実物の出力は `--list` で 5,917 バイトしかなく、CI でも「時々」しか落ちない）/ Windows のネイティブの .exe が左にある行（R3 の行）は Linux では再現できない / 「残り 0 か所」を示す一回の走査は完了の証拠として範囲の中、それを CI に常設するのが Q4（範囲の外）
- kind: technical
- 提案: B の既定（仮）として design に書く: 仕組みの再現は既存の自己試験（ci.yml:933 の `install-check.sh --self-test` か新しい `tools/check-*.sh --self-test`）に置き、走らせる job を名指す。完了の判定は「再現の試験が直す前の形で落ち、直した形で通る」＋「洗い出しの走査が 0 行を返す」の 2 つにする。Q4 は「その走査を CI に常設するか」だけを問う形に狭める。
- 処置: fixed deep-questions.json — Q4 を「残りが 0 かを確かめる走査を CI に常設するか」に狭めた。再現の試験は `install-check.sh --self-test`（CI の rust の job）に置くと Q4 の context に書いた。完了の判定を「再現の試験」と「走査が 0 行」の 2 つにするのは spec の段で CH43.md に書く

## R6. Q1 の選択肢に、repo がすでに 6 か所で使っている直し方（先に変数へ取り `<<<` で渡す・ファイルを直に渡す）が無い
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/deep-questions.json
- 根拠: tools/release/version.sh:194-195・:208-209（一覧を先に変数へ取る）/ tools/release/check-dll-imports.sh:27-29（`targets="$(objdump …)"; grep -q … <<<"$targets"`）/ tools/check-adr.sh:681-682（ファイルを直に渡す）/ .github/workflows/ci.yml:82-83（`grep -qE "$1" <<<"$files"`）/ lane.json `why`「プロセス置換・here-string など」/ Q2 `why` は同じ 6 か所を「過去の直し」として挙げている
- kind: technical
- 提案: Q1 に 3 つ目の案「出力を変数に取ってから `grep -q … <<<"$out"` で見る（左の失敗は代入で `set -e`／`|| die` に掛かる）」を足し、得と代償（大きな出力をメモリに持つ、否定の形では左の失敗の扱いが今と変わるか）を並べる。既存の 6 か所との揃い方も `points` に書く。
- 処置: fixed deep-questions.json — Q1 に案「先に変数へ取り、<<< で渡す」を足し、得と代償を並べた。points に、過去の 6 か所がこの形であることを書いた

## R7. Q2 の族に `awk '…{ print; exit }'` が無い。また推奨の Q1 の形のまま `grep -m1 … >/dev/null` にしても直らない（P6 は走らせて 4 にできる）
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/deep-questions.json
- 根拠: `awk … exit` を右に置くパイプが 8 か所: install-check.sh:568、update-check-install.sh:61、update-apply-install.sh:183、backup-install.sh:323・866、pgsql-prev-lock.sh:67、check-guards.sh:487、usage-volume.sh:134 / 手元（`env -i PATH=/usr/bin:/bin bash`、`a=(hit $(seq 1 20000))`、pipefail）で 100 回: `| head -n1` 100 回失敗、`| grep -m1 hit` 100 回失敗、`| grep -m1 -Fx hit >/dev/null` 100 回失敗、`| grep -Fx hit >/dev/null` 0 回 / /usr/share/doc/grep/NEWS.gz:376-381（「-q・-l・-L・-m のような早く抜ける指定が無ければ、grep は seek できない標準入力を最後まで読む」grep 2.27 から）/ Q2 `cost`「約 260 か所」の内訳には `local x=$(… | head)` や引数の中のコマンド置換のように終了コードが効かない行も入っている
- kind: technical
- 提案: Q2 の族に `awk … exit` を足す。Q1 の案 A の説明と premises の P2 に「-m・-l・-L も外す（残すと直らない）」を書く。P6 を上の測定で確かさ 4 にし、Q2 の `context`「個別には走らせていない」を直す。数は、終了コードが判定に効く行だけで数え直す。
- 処置: fixed premises.md — P6 に awk の exit を足し、手元で head・grep -m1・awk の exit を 100 回ずつ走らせて（3 つとも 100 回中 100 回失敗）確かさを 4 にした。P2 に「-m・-l・-L を残すと直らない」を書き、Q1 の context と Q2 の族にも反映した。数は spec の段で、終了コードが効く行だけで数え直すと Q2 の context に書いた

## R8. 前提: 手元の bash 5.3.9 だけで測っており、CI の 2 つの環境（ubuntu-24.04 と windows-latest の Git Bash）を前提の表が扱っていない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/premises.md
- 根拠: premises.md:3「外の形式に依る決定は無い…手元の bash 5.3.9 で走らせて確かめた」/ CI は ubuntu-24.04（ci.yml:24 ほか）と windows-latest（ci.yml:769、install-check.sh の実地の確かめ）/ Windows 側の左は sc.exe・icacls.exe・reg.exe・netstat.exe・powershell.exe などのネイティブの .exe で、SIGPIPE ではなく書き込みの失敗として扱われる。競合がそこで起きるか（直す前に落ちるか）は測っていない / P2 の根拠は「手元の 200 回」だけで、版に依る文書の裏付け（NEWS.gz:376-381、grep 2.27 から）を書いていない
- kind: premise
- 提案: premises に 2 行足す。(1) P2 の振る舞いは GNU grep 2.27 以降の文書どおり（ubuntu-24.04 の grep 3.11、Git for Windows の GNU grep もこの範囲）、早く抜ける指定を残すと成り立たない。(2) windows-latest の Git Bash でネイティブの .exe が左にあるときの競合は測っていない（確かさ 2）。`loss` のある決定は載っていないので、Q の分類は変えなくてよい。
- 処置: fixed premises.md — 冒頭に GNU grep 3.12 で測ったことを書き、P9（ubuntu-24.04 の GNU grep は NEWS 2.27 どおり。確かさ 2）と P10（windows-latest の Git Bash でネイティブの .exe が左にあるときは未確認。確かさ 1）を足した。P10 は Q3 の points で未確認と明示した

## R9. Q4 は、検査を走らせる CI の job を名指していない、検査が見落とす形を書いていない、ハーネスの内部の語「印」を使っている
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/deep-questions.json
- 根拠: Q4 `context`「CI の job に 1 行つなぐ」（どの job かが無い。`upstream_misses.py report` の「構造の検査を新しく作る Task には、どの CI の job が毎回走らせるかを書かせる」）/ 1 行ずつ見る検査は R4 の行をまたぐパイプ（install-check.sh:1337-1338 など）と `.` で読まれる節を拾えない / Q4 `points[1]`「本当に必要な例外は印を付けて許す」、`cost`「例外の印の書き方」（skills/story-upstream/SKILL.md:27 が資料に持ち込まない語として挙げている「印」）
- kind: technical
- 提案: R1 で Q4 を残すなら、`context` に走らせる job（例: 自己試験が並ぶ `rust`（ci.yml:137 から。:163-259 に `--self-test` が並ぶ）か、`chain`（ci.yml:882））と、検査が見る範囲（行をまたぐパイプ・`.` で読まれる節を含めるか）を書く。「印」は「許可のコメント（例: `# sigpipe-ok: <理由>`）」のように中身で書く。
- 処置: fixed deep-questions.json — Q4 の context に、常設するなら CI の chain の job に足すこと、例外は許可のコメント（`# sigpipe-ok: <理由>`）で書くこと、行をまたぐパイプは行末の `|` をつないで読むことを書いた。「印」の語を消した
