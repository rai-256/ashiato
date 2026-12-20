# CH43 — CI のスクリプトの pipefail と grep -q の競合を直す

> 第 1 回の先読み（`deep.md` の推奨の答えで書いた版）に、推奨と違った本人の答え Q2（`head`・`grep -m`・`awk` の `exit` も直す。2026-12-15）を写した。

## Why

`tools/release/install-check.sh --self-test` が CI でときどき落ちる。`set -o pipefail` の下で `list_scenarios | grep -Fxq -- "$name"` の
`grep -q` が一致を見つけて先に終わると、左の `printf` が書き込みに失敗し（`printf: write error: Broken pipe`）、パイプ全体が失敗になって
「`--list` に無い Scenario の印」と誤って落ちる。2026-12-15 の確認バッチ 20261214-2041 の PR #516（job `chain`・run 49418691204）で起き、自動 merge が止まった。

同じ形（pipefail の下の `… | grep -q`）は `tools/` に約 160 行あり（premises.md の P1〜P5）、2 つの向きに倒れる:

- 一致を確かめる判定（`cmd | grep -q 期待 || die`）は、一致しているのに落ちる（依頼の実測）
- 違反を見つける判定（`! cmd | grep -q 悪いもの || die`）は、違反があるのに通る（手元で 200 回中 200 回見逃した。P5）

入力を最後まで読まずに終わる命令（以下「先に読み終える命令」。`| head`・`| grep -m`・`| awk '…{exit}'`）も、同じく左を落とす（P6。3 つとも 100 回中 100 回失敗）。
pipefail の下の `tools/` には `| head` が約 95 行・`| awk '…{exit}'` が 8 行ある（`| grep -m` は `-q` なしでは 0 行）。

repo ではこれまで同じ原因を 1 か所ずつ 6 回直しており（`tools/release/version.sh:194` ほか）、そのたびに別の場所が残った。

## What Changes

- `tools/` の pipefail の下で動く bash のスクリプト（`.` で読まれる `tools/*.d/` の節と、行をまたぐパイプを含む）にある
  「`… | grep -q …`」を、grep が入力を最後まで読む形「`… | grep … >/dev/null`」に書き換える。`-q` と一緒に早く抜ける指定（`-m`・`-l`・`-L`）が
  あれば、それも外す（design D1・D4）
- 同じスクリプトの先に読み終える命令も、取り出す値を変えずに右が最後まで読む形に書き換える（深掘り Q2 の答え。design D3・D4・D8（仮））:
  `| head -n <X>` → `| awk -v n=<X> 'NR<=n'`、`| grep … -m <N> …` → `-m` を抜いて `| awk -v n=<N> 'NR<=n'` をつなぐ、
  `| awk '…{…; exit}'` → 先頭に `_done { next }` を足し、`exit` を `_done = 1; next` に替える
- `install-check.sh` の `--list` の名前の照合を、上の形で照合する関数にまとめ、`--self-test` に競合の再現の試験を足す:
  大きな一覧の先頭で一致させても照合が通ること・照合を `grep -q` の形に戻した写しでは同じ入力で落ちること・同じ形の否定の判定が
  大きな出力の先頭の語を見つけること・左の命令が失敗したら照合が失敗すること・`head` と `awk` の `exit` を書き換えた形が大きな出力でも落ちずに同じ値を返すこと（design D2。CI の `chain` の job で毎回走る）
- 書き換えの漏れと書き換えの正しさを確かめる洗い出しのスクリプトを、この change の置き場に置く（`openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh`）。
  CI には常設しない（design D3・D5）

変えないもの:

- 判定の意味。一致すれば成功・しなければ失敗、左の命令が失敗すれば失敗（pipefail のとおり）は今と同じで、変わるのは「入力の大きさと終わる順で結果が変わる」ことだけ。
  先に読み終える命令も、取り出す値（先頭の行・最初の一致）と左の命令が失敗したときの判定は今と同じ
- 製品のコード（`crates/`・`web/`・`collector-android/`・`migrations/`）・配布物の中身・`.github/workflows/`（直す行が無い。P7）
- 中で標準入力を `grep -q` で読む関数や別のスクリプトをパイプの右に置く間接の形（design D7（仮））

## Capabilities

### New Capabilities

なし

### Modified Capabilities

- `test-timing`: 「install-check.sh の --list の名前の照合は、grep が先に読み終えても結果を変えない」と、「先に読み終える命令を書き換えた形は、pipefail の下で大きな出力でも落ちず、書き換える前と同じ行を返す」（深掘り Q2 の答えに伴う。design D2・D8（仮））を ADDED で足す。
  `tools/` 全体の書き換えは、merge の後に見るものが無い（深掘り Q4 の推奨）ので正典の約束にせず、この change の完了の判定にだけ置く（design D5）。
  既存の Requirement は変えない（`MODIFIED` を書かない）。試験が実時間の混み具合で落ちない約束（CH09）と同じ族の、検査の偽の赤の約束なので、ここに積む

## Impact

- 触れるパス: `tools/**/*.sh`（`grep -q` が約 160 行・42 本と、先に読み終える命令が約 100 行。行の数と本数は Task 1 の洗い出しで確定する）・`docs/changes/CH43.md`・
  `openspec/changes/ch43-fix-pipefail-grep-q-race/**`（洗い出しのスクリプトを含む）。`lane.json` の申告の範囲の中で、`.github/workflows/**` と `docs/testing.md` は触らない
- `tools/release/**` に触れるので CI の `windows` の判定が真になり、この PR で `install-windows`（Windows の実地の確かめ）が走る。
  違反を見つける判定（`install-check.sh` の 864・866・955・987・1252・1337-1338・1392・1418・1419・1469 行、`update-check-install.sh:250`）は、
  いままで競合で見逃していた本物の違反があれば赤になる。そのときはこの change で製品を直さず、止めて本人に聞く（深掘り Q3 の推奨。design D6）。
  2026-12-16 に `update-check-install.sh:250` が本物の違反（状態の置き場の下の `update` に更新係の読み。ST58 由来）で赤になった。本人の答え（深掘り Q5）で、
  違反は別の change で直し、CH43 はそれが main に入ってから CI を回し直して merge する（design D6）
  先に読み終える命令のうち `awk` の `exit` の 5 行（`sc.exe query`・`queryex` の状態と PID を読む関数。`install-check.sh:568`・`update-check-install.sh:61`・`update-apply-install.sh:183`・`backup-install.sh:323`・`:866`）も
  Windows でだけ走るので、書き換えが取り出す値を変えていないことは、この PR の `install-windows` の job で確かめる
- 走っている change との重なり: 同じスクリプトに触れる予定の change がある（2026-12-15 に各 change の tasks.md・proposal.md の名指しで見た。
  `install-check.sh` は CH21・ST31・ST64、`smoke.sh`・`check-immutable.sh` は CH39、`check-guards.sh`・`update-check-install.sh`・`update-apply-install.sh` ほか 10 本超は ST64）。
  この change の書き換えは 1 行の中で閉じるので、重なっても衝突は行の単位で小さい。gate が main に rebase した後の木で洗い出しをやり直すので、
  先に merge された change が足した同じ形も、この change の中で直す（design D5）。この change の merge の後に別の change が同じ形を足しても、
  常設の検査が無いので CI では止まらない（深掘り Q4 の推奨。design D5 の反転条件）
- 依存・API・送信の契約・移行には触れない
