# CH43 — CI のスクリプトの pipefail と grep -q の競合を直す

> 第 1 回の先読み（`deep.md` の推奨の答えで書いた版）。本人の答えが推奨と違えば、その問いだけを写し直す。

## Why

`tools/release/install-check.sh --self-test` が CI でときどき落ちる。`set -o pipefail` の下で `list_scenarios | grep -Fxq -- "$name"` の
`grep -q` が一致を見つけて先に終わると、左の `printf` が書き込みに失敗し（`printf: write error: Broken pipe`）、パイプ全体が失敗になって
「`--list` に無い Scenario の印」と誤って落ちる。2026-12-15 の確認バッチ 20261214-2041 の PR #516（job `chain`・run 49418691204）で起き、自動 merge が止まった。

同じ形（pipefail の下の `… | grep -q`）は `tools/` に約 160 行あり（premises.md の P1〜P5）、2 つの向きに倒れる:

- 一致を確かめる判定（`cmd | grep -q 期待 || die`）は、一致しているのに落ちる（依頼の実測）
- 違反を見つける判定（`! cmd | grep -q 悪いもの || die`）は、違反があるのに通る（手元で 200 回中 200 回見逃した。P5）

repo ではこれまで同じ原因を 1 か所ずつ 6 回直しており（`tools/release/version.sh:194` ほか）、そのたびに別の場所が残った。

## What Changes

- `tools/` の pipefail の下で動く bash のスクリプト（`.` で読まれる `tools/*.d/` の節と、行をまたぐパイプを含む）にある
  「`… | grep -q …`」を、grep が入力を最後まで読む形「`… | grep … >/dev/null`」に書き換える。`-q` と一緒に早く抜ける指定（`-m`・`-l`・`-L`）が
  あれば、それも外す（design D1・D4）
- `install-check.sh` の `--list` の名前の照合を、上の形で照合する関数にまとめ、`--self-test` に競合の再現の試験を足す:
  大きな一覧の先頭で一致させても照合が通ること・照合を `grep -q` の形に戻した写しでは同じ入力で落ちること・同じ形の否定の判定が
  大きな出力の先頭の語を見つけること・左の命令が失敗したら照合が失敗すること（design D2。CI の `chain` の job で毎回走る）
- 書き換えの漏れと書き換えの正しさを確かめる洗い出しのスクリプトを、この change の置き場に置く（`openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh`）。
  CI には常設しない（design D3・D5）

変えないもの:

- 判定の意味。一致すれば成功・しなければ失敗、左の命令が失敗すれば失敗（pipefail のとおり）は今と同じで、変わるのは「入力の大きさと終わる順で結果が変わる」ことだけ
- 製品のコード（`crates/`・`web/`・`collector-android/`・`migrations/`）・配布物の中身・`.github/workflows/`（直す行が無い。P7）
- `| head`・`| grep -m`（`-q` なし）・`| awk '…{exit}'` の同じ型の行（深掘り Q2 の推奨。別の change にする）

## Capabilities

### New Capabilities

なし

### Modified Capabilities

- `test-timing`: 「install-check.sh の --list の名前の照合は、grep が先に読み終えても結果を変えない」を ADDED で足す。
  `tools/` 全体の書き換えは、merge の後に見るものが無い（深掘り Q4 の推奨）ので正典の約束にせず、この change の完了の判定にだけ置く（design D5）。
  既存の Requirement は変えない（`MODIFIED` を書かない）。試験が実時間の混み具合で落ちない約束（CH09）と同じ族の、検査の偽の赤の約束なので、ここに積む

## Impact

- 触れるパス: `tools/**/*.sh`（約 160 行・42 本。行の数と本数は Task 1 の洗い出しで確定する）・`docs/changes/CH43.md`・
  `openspec/changes/ch43-fix-pipefail-grep-q-race/**`（洗い出しのスクリプトを含む）。`lane.json` の申告の範囲の中で、`.github/workflows/**` と `docs/testing.md` は触らない
- `tools/release/**` に触れるので CI の `windows` の判定が真になり、この PR で `install-windows`（Windows の実地の確かめ）が走る。
  違反を見つける判定（`install-check.sh` の 864・866・955・987・1252・1337-1338・1418・1419・1469 行、`update-check-install.sh:250`）は、
  いままで競合で見逃していた本物の違反があれば赤になる。そのときはこの change で製品を直さず、止めて本人に聞く（深掘り Q3 の推奨。design D6）
- 走っている change との重なり: 同じスクリプトに触れる予定の change がある（2026-12-15 に各 change の tasks.md・proposal.md の名指しで見た。
  `install-check.sh` は CH21・ST31・ST64、`smoke.sh`・`check-immutable.sh` は CH39、`check-guards.sh`・`update-check-install.sh`・`update-apply-install.sh` ほか 10 本超は ST64）。
  この change の書き換えは 1 行の中で閉じるので、重なっても衝突は行の単位で小さい。gate が main に rebase した後の木で洗い出しをやり直すので、
  先に merge された change が足した同じ形も、この change の中で直す（design D5）。この change の merge の後に別の change が同じ形を足しても、
  常設の検査が無いので CI では止まらない（深掘り Q4 の推奨。design D5 の反転条件）
- 依存・API・送信の契約・移行には触れない
