# CH43 spec レビュー（spec --draft・第 1 回の先読み）

対象: `openspec/changes/ch43-fix-pipefail-grep-q-race/`（proposal / specs/test-timing / design / tasks / deep / premises / review/deep）と `docs/changes/CH43.md`。
deep.md の Q1〜Q4 は答え待ちなので、`（答え待ち・推奨: …）` を答えとして突き合わせた。

## 機械の検査（2026-12-15・この木で走らせた結果）

```
$ openspec validate ch43-fix-pipefail-grep-q-race --strict
Change 'ch43-fix-pipefail-grep-q-race' is valid                         rc=0

$ python3 scripts/check_chain.py .
chain: OK (0 件 / 未回収 0 件 / warn 1 件)   # warn は FR-109（この change と無関係）  rc=0

$ python3 scripts/check_scenarios.py . ch43-fix-pipefail-grep-q-race
  [FAIL] 担保の無い Scenario: 大きな一覧の先頭の名前でも、--list の名前の照合は通る
  [FAIL] 担保の無い Scenario: 一覧に無い名前は、--list の名前の照合で失敗する
  [FAIL] 担保の無い Scenario: パイプの左の命令が失敗したら、名前が一致していても照合は失敗する
  [FAIL] 担保の無い Scenario: 照合を grep -q の形に戻すと、大きな一覧の照合が落ちる
  [FAIL] 担保の無い Scenario: 違反が大きな出力の先頭にあっても、違反を見つける判定は見逃さない
scenarios: FAIL (担保なし 5 件 / 名無しの確認待ち 0 件)                     rc=1
# 実装の前なので担保なしは想定どおり（Task 2.1 が `# Scenario:` の印を置く。`MARK` の正規表現は `#` のコメントも拾う）

$ python3 scripts/review_triage.py . ch43-fix-pipefail-grep-q-race
  指摘 9 件 / 仮決め 0 件 / 要件へ戻すもの 0 件
  [FAIL] deep.md R1: escalated なのに deep.md に R1 が無い
  [FAIL] deep.md R3: escalated なのに deep.md に R3 が無い
triage: FAIL (2 件)                                                      rc=1   # → R5

$ python3 scripts/spec_overlap.py candidates . ch43-fix-pipefail-grep-q-race
[]                                                                       rc=0
```

## R1. Task 2.2 の検証は、照合を戻さなくても通る（写しの自己試験は別の理由で必ず落ちる）
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/tasks.md
- 根拠: tasks.md:42-44 は `tools/release/` だけを `mktemp -d` に写し、写しの `--self-test` が落ちることだけを見る（「自己試験が読む repo のファイルは `check-ng-observations.sh` だけ」と書く）。
  手で同じことを、照合を**戻さない**ままの写しで走らせた: `d=$(mktemp -d); mkdir -p "$d/tools/release"; cp -a tools/release/. "$d/tools/release/"; (cd "$d" && tools/release/install-check.sh --self-test)` → rc=1、
  `FileNotFoundError: … /tools/fixtures/takeout/shape.txt`（読むのは `install-check.sh:1561` の `fixture="$root/tools/fixtures/takeout/shape.txt"`）。同じ木の repo の根では rc=0（`OK: installer の確かめの部品と Scenario の印の置き場を確認した`）。
  つまり「写しの自己試験が落ちた」は照合を戻したことの証拠にならず、完了の判定 2.（依頼の「直す前に落ちる」）がこの検証では担保されない
- kind: technical
- 提案: 写しの置き場を自己試験が読むもの（少なくとも `tools/fixtures/`）まで含めるか、`git worktree`／`git archive` で木全体を写す。
  そのうえで「戻す前の写しは rc=0」の対照を同じ検証で走らせ、戻した写しの出力に場合 1 の失敗の文言が出ることを `grep … >/dev/null` で確かめる（落ちた理由を名指す）
- 処置: fixed 2.2 —— 写しを `tools/` 丸ごと（`tools/fixtures/` を含む）にし、戻す前の写しの `--self-test` が通ることを先に確かめる手順を足した。`cp -a tools "$d/"` の写しで `install-check.sh --self-test` が rc=0 になることを手元で確かめた

## R2. Requirement の本文の「`tools/` の pipefail のスクリプト全部」の約束を、どの Scenario も言っておらず、merge の後は何も見ない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/specs/test-timing/spec.md
- 根拠: spec.md:5-8 は `tools/` の pipefail の下のスクリプトと `.` で読む節の全部について「`-q`・`--quiet`・`--silent`・`-m`・`-l`・`-L` を付けず、標準出力を捨てる」と約束する。
  Scenario（spec.md:12-36）は 5 つとも `install-check.sh` の照合の関数と、自己試験の中で手で書いた式しか見ない。全体を見るのは change の置き場の `scan-grep-q.sh`（design D5）だけで、
  これは CI に常設しない（deep.md Q4 の推奨）。正典の Requirement が、archive の直後から誰も確かめない約束になり、次に同じ形が足されても spec が落ちない（design.md の Risks が自分で書いている）
- kind: technical
- 提案: どちらかに揃える。(a) 本文を、確かめられる範囲（`--list` の照合の関数と、この change で書き換えた行）に狭める、
  (b) 「`tools/` の pipefail のスクリプトに、`… | grep -q` の形の判定が残っていない」を Scenario にして `scan-grep-q.sh` に `# Scenario:` の印を置く。
  あわせて deep-questions.json の Q4 の「常設しない」の代償に「正典の約束を CI が見なくなる」を書き足す（本人がこの代償を見て選べるように）
- 処置: fixed specs/test-timing/spec.md —— Requirement を、自己試験が毎回確かめる `install-check.sh` の `--list` の照合に絞った。`tools/` 全体の書き換えは正典の約束にせず、完了の判定と tasks（1.2・3.2・4.2）にだけ置く理由と、Q4 で「常設する」なら正典に足す反転条件を design D5 に書いた。Q4 の選択肢の代償と得にも、正典に書く・書かないの差を足し、問いの HTML を作り直した

## R3. 「違反を見つける判定は見逃さない」の Scenario は、repo の否定の形の判定を 1 行も試さない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/specs/test-timing/spec.md
- 根拠: spec.md:33-36 の WHEN は、自己試験が自分で書く `! <出力> | grep <違反の語> >/dev/null` を 20 回走らせるだけ。`install-check.sh:864`・`866`・`955`・`987`・`1252`・`1338`・`1418`・`1419`・`1469`、
  `update-check-install.sh:250` を `-q` のまま残しても、この Scenario は緑のまま（bash と grep の振る舞いの確かめで、この change の書き換えの確かめになっていない）
- kind: technical
- 提案: 否定の形の書き換えを確かめる担保を別に置く（R2 の (b) の Scenario で「否定の形も含めて残っていない」を言う、か、否定の形の行が `--check-diff` の規則で書き換わったことを Scenario にする）。
  この Scenario を残すなら、名前を「書き換えた後の形は、大きな出力の先頭の違反を見逃さない」に寄せ、何を守るものかを読み違えないようにする
- 処置: fixed specs/test-timing/spec.md —— Scenario を「最後まで読む形の否定の判定は、大きな出力の先頭の語を見つける」に改め、試すのは CI の grep の振る舞い（P9）だと Requirement と design D2 の場合 5 に明記した。repo の否定の形の行は `--check-diff`（3.3）と PR の `install-windows`（5.1）で確かめると design D2 に書いた

## R4. 「照合を grep -q の形に戻すと…」の Scenario が THEN と AND で 2 つの主張を束ねている
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/specs/test-timing/spec.md
- 根拠: spec.md:27-31。THEN「1 回以上、照合が失敗する」と AND「写しと元のスクリプトは、照合の関数の外で同じである」。後者は写しの作り方の前提で、片方だけ通っても緑になる
- kind: technical
- 提案: AND の内容を WHEN の条件（「照合の関数の外は元と同じ写し」）へ移し、THEN を 1 つにする
- 処置: fixed specs/test-timing/spec.md —— 「関数の外は元と同じ写し」を WHEN の前提に移し、THEN を 1 つの主張にした

## R5. deep.md が escalated の R1・R3 を名指していない（review_triage が FAIL）
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/deep.md
- 根拠: `python3 scripts/review_triage.py . ch43-fix-pipefail-grep-q-race` → `[FAIL] deep.md R1: escalated なのに deep.md に R1 が無い`・`[FAIL] deep.md R3: …`。
  deep-questions.json の Q2・Q3・Q4 の context には「（review/deep.md の R1）」「（… R3）」があるが、deep.md（1-23 行）には写っていない
- kind: technical
- 提案: deep.md の Q2・Q3・Q4 に、対応する review/deep.md の R 番号を書く（deep-questions.json の context と同じ対応）
- 処置: fixed deep.md —— Q2・Q4 に review/deep.md の R1、Q3 に R3 を出所として名指した

## R6. 本人に見せる問い（deep-questions.json）の Q4 の job 名と Q1 の本数が、仕様と食い違ったまま
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/deep-questions.json
- 根拠: Q4 の context は「`install-check.sh --self-test`（CI の `rust` の job で走る）」。実物は `.github/workflows/ci.yml:933` で `chain` の job。design.md:18 は訂正を design にだけ書いた。
  Q1 の context は「約 160 行（43 本）」、proposal.md の Impact と design.md の Context は「42 本」（手で `set … pipefail` を持つ `tools/**/*.sh` の行の中の `| grep -…q…` を数えると 146 行・42 本。`.` で読む節と行をまたぐ形は別）
- kind: technical
- 提案: deep-questions.json の Q4 の context を `chain` に、Q1 の本数を proposal / design と同じ数（か「Task 1 で確定」）に直す。design.md:18 の訂正の注記は、問いを直せば要らない
- 処置: fixed deep-questions.json —— Q4 の前置きの job を `chain` に、Q1 の本数を 42 本に直し、`ask_wizard.py` で docs/briefs/CH43-deep.html を作り直した

## R7. design D5 は rebase の後のやり直しを「Task 5 の検証」と書くが、tasks では 4.2 で、しかも rebase の前に走る
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/design.md / tasks.md
- 根拠: design.md:106「gate が main に rebase した後の木でも `--root` をやり直す（Task 5 の検証）」。tasks.md の Task 5（5.1）は CI の緑の確かめで、洗い出しのやり直しは 4.2（tasks.md:64-65）。
  4.2 の検証は `git merge-base origin/main HEAD` からの差分を、その時点の作業ブランチで見るだけで、rebase を含まない。先に merge された change が足した同じ形は、gate が rebase の後に 4.2 を取り直さない限り拾えない
- kind: technical
- 提案: design の参照を 4.2 に直す。4.2 の本文に「gate の rebase の後に取り直す」ことが、どの仕組みで起きるか（起きないなら、4.2 の先頭で `origin/main` を取り込んでから洗う）を書く
- 処置: fixed design.md D5・4.2 —— 「Task 5」を 4.2 に直し、4.2 は rebase の後に走らせ直したときだけ main に新しく入った同じ形を拾え、走らせ直さずに merge されたものは偽の赤が出るまで残ると書いた

## R8. `--check-diff` が `install-check.sh` の「D2 の足し分」を、どの行まで許すかが決まっていない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/design.md
- 根拠: design.md:102 は「D4 の規則どおりの書き換えか、D2 の `install-check.sh` の足し分（照合の関数と自己試験の場合）かを見る」とだけ書く。
  `install-check.sh` は書き換える行が最も多いファイル（864・866・955・987・1252・1338・1418・1419・1469・1874・1876 ほか）で、足し分の許し方が「このファイルの + 行は通す」に寄ると、
  否定の形の行を規則の外で書き換えても task 3.3 の検証が通る
- kind: technical
- 提案: 許す足し分を「削った行と対にならない純粋な足し（照合の関数の定義と `self_test` の中）と、1874 の `grep -Fxq` → 関数の呼び出しの 1 行」に限ると D5 に書き、`--self-test` の `diff-bad` に「`install-check.sh` の否定の形を規則の外で書き換えた行を落とす」を足す
- 処置: fixed design.md D5・1.1 —— `--check-diff` が `install-check.sh` で許す足し分を (a) 照合の関数の定義 (b) `self_test()` の中に足した行 (c) 1874 行を呼び出しに替えた 1 行、に決め、自己試験の場合 `diff-install-check` を足した

## R9. task 3.3 の「左に終わらない命令が無い」の検証は、行をまたぐパイプの左を見ない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/tasks.md
- 根拠: tasks.md:55 は `git diff -U0` の `+` 行だけを `tail -f`・`yes`・`logcat` で見る。行をまたぐ形（例: `install-check.sh:1337-1338`。書き換わるのは 1338 の `grep -Fiq 'hba_file'` で、左の `powershell.exe …` は 1337）は、左の行が差分に出ないので見られない
- kind: technical
- 提案: `scan-grep-q.sh` が文をつないで読む（D3）ので、そちらで書き換えた文の左に終わらない命令が無いことを確かめる場合を足し、task 3.3 はその出力を見る形にする
- 処置: fixed design.md D5・3.3・1.1 —— 終わらない命令の確かめを `--check-diff` に移し、行をまたぐパイプはつないだ文の左を見る形にした。自己試験の場合 `endless-left` を足し、3.3 の grep による確かめは消した

## R10. CH43.md の `capability: []` が、正典の `test-timing` に Requirement を足すことと合っていない
- 成果物: docs/changes/CH43.md
- 根拠: docs/changes/CH43.md:6 `capability: []`。proposal.md の Modified Capabilities と specs/ は `test-timing`。正典に足す change の多くは名指す（CH14・CH16・CH19・CH21 など）。ただし同じ `test-timing` に足した CH09 も `[]`（docs/changes/CH09.md:6）
- kind: technical
- 提案: `capability: [test-timing]` にする（CH09 の前例に揃えるなら、揃える理由を proposal に 1 行）
- 処置: fixed proposal.md —— proposal の Capabilities（test-timing）に合わせ、docs/changes/CH43.md の front matter を `capability: [test-timing]` にした

## R11. 一般の技術用語を言い換えている（「緩衝」「選択肢の束」）
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/design.md
- 根拠: design.md:11・54・67「パイプの緩衝（Linux で 64KiB）」はパイプのバッファ。design.md:77・88「選択肢の束（`-Fxq`）」はまとめて書いた短いオプション。
  `python3 scripts/wording.py …/specs/test-timing/spec.md …/design.md docs/changes/CH43.md` は CH43.md の題と依頼の逐語の「台本」だけを拾い（指摘しない）、この 2 つは網に掛からない
- kind: technical
- 提案: 「パイプのバッファ（Linux で 64KiB）」「まとめて書いた短いオプション（`-Fxq` など）」にする（重大度は低）

---

観点 1: 該当なし（確かめた範囲: deep.md の Q1〜Q4 の推奨が、Q1 → design D1・spec.md:6-7・tasks の Global Constraints、Q2 → design D7・proposal の「変えないもの」・CH43.md の「壊してはいけないもの」、
Q3 → design D6・tasks.md:14・70、Q4 → design D5・proposal の Impact に写っている。覆した答えは無い（答え待ち）。要件へ戻すものは無い。本人の決定に数値は無い（20,000 行・20 回は design D2 の AI の値で、spec に入っている））

観点 3（置き場）: R8・R10 のほかは該当なし（確かめた範囲: design の D1〜D7 で観測できる振る舞いを言うのは D2 の場合 1〜5 で、spec の Scenario に写っている。D3・D5 は change の置き場の使い捨ての道具の振る舞いで、正典の対象でない。
specs の `install-check.sh`・`--list`・`--self-test` は道具の名前で、正典の test-timing も `tools/load-repeat.sh`・`tools/break-check.sh` を名指す前例がある。proposal の Capabilities と specs/ は `test-timing` で一致。INDEX の capability 表に change は載らない）

観点 4（tasks）: R1・R7・R9 のほかは該当なし（確かめた範囲: 1.1〜4.2 はどれもコマンドと rc の終了条件を持つ。2.2 の `sed` の置換は手で走らせて関数の 1 行だけを戻せた（差 2 行）。
`$TMPDIR` は `scripts/verify-run` → `.harness2/scripts/evidence.py:442・498` が渡す。各 Task は後の Task の作るものを前提にしていない。実機は 5.1（CI の記録を AI が見る）にだけある）

観点 5（change）: R10 のほかは該当なし（確かめた範囲: 「完了の判定」は 6 項あり、deep の推奨と specs に合う。「壊してはいけないもの」のうち判定の意味は Scenario 2・3、書き換えの形は task 3.3、自己試験は task 3.4、範囲は task 4.1 が担う。
依頼の「どこまで」の 3 項（照合の直し・同じ型の洗い出しと直し・直す前に落ち直した後に通る試験）を specs / tasks が覆い、越える足し分は無い（洗い出しの常設は Q4 の推奨で外し、兄弟の型は Q2 の推奨で外している）。
直し方が依頼の例（プロセス置換）と違う点は Q1 として本人に問うている）

観点 6: 該当なし（`spec --draft` のため。answers.md は書かない）

観点 7: 該当なし（spec_overlap.py candidates が 0 件）

観点 9: 該当なし（explain.md が無い）
- 処置: fixed design.md —— 「緩衝」を「パイプのバッファ」、「選択肢の束」を「まとめて書いた短いオプション」、「選択肢」を「オプション」に直した
