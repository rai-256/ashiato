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

---

# 追記: spec --answers Q2（2026-12-15・推奨で書いた版 HEAD f92e8c96f からの作業木の差分）

対象は `git diff HEAD` の範囲（proposal / specs/test-timing / design / tasks / `docs/changes/CH43.md`）。答えの写りは `review/answers.md`。

## 機械の検査（この木で走らせた結果）

```
$ openspec validate ch43-fix-pipefail-grep-q-race --strict
Change 'ch43-fix-pipefail-grep-q-race' is valid                          rc=0
$ python3 scripts/check_chain.py .
chain: OK (0 件 / 未回収 0 件 / warn 1 件)   # warn は FR-109（この change と無関係）  rc=0
$ python3 scripts/check_scenarios.py . ch43-fix-pipefail-grep-q-race
scenarios: FAIL (担保なし 7 件 / 名無しの確認待ち 0 件)                      rc=1
# 7 件はこの change の Scenario（Q2 で 2 件増えた）。実装の前なので想定どおり（Task 2.1 が `# Scenario:` の印を置く）
$ python3 scripts/review_triage.py . ch43-fix-pipefail-grep-q-race
triage: OK（指摘 20 件 / 仮決め 0 件 / 要件へ戻すもの 0 件）               rc=0
$ python3 scripts/spec_overlap.py candidates . ch43-fix-pipefail-grep-q-race
[]                                                                        rc=0
```

## R12. grep -q と head の書き換えが同じ行に重なる行を、`--check-diff` の自己試験が試さない（その行は Impact の否定の形の一覧にも無い）
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/tasks.md / design.md / proposal.md
- 根拠: merge-base 2a3de17fe の `tools/release/install-check.sh:1392` は `! { secret_values | head -n 2; url_password …; } | grep -Fxq -- "$value" ||`。
  D4 の grep -q の規則（design.md:99-103）と兄弟の型の表（design.md:105-112）の両方が同じ 1 行に当たる。tasks.md:27-31 の `--self-test` の場合
  `diff-ok`・`diff-sibling-ok` はどちらも片方だけの書き換えで、両方を当てた行を「規則どおり」と通す場合が無い（pipefail の下の `tools/` を手で洗うと、重なるのはこの 1 行）。
  あわせて、この行は違反を見つける否定の形だが、proposal.md:59 の一覧（D6・tasks 5.1 の「止めて本人に聞く」が指す行）に無い
- kind: technical
- 提案: tasks 1.1 に場合 `diff-combined`（1 行に grep -q と head の書き換えが両方ある行を通し、片方だけ規則の外の行を落とす）を足し、検証の `for c in …` にも足す。
  proposal の Impact の否定の形の一覧に `install-check.sh:1392` を足す
- 処置: fixed tasks.md 1.1 —— 自己試験の場合 `diff-combined`（`install-check.sh:1392` の形）を足し、検証の `for c in …` にも足した。proposal の Impact の否定の形の一覧に `install-check.sh:1392` を足した

## R13. 新しい 2 つの Scenario の THEN が「成功する」と「返す行」の 2 つを束ねている
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/specs/test-timing/spec.md
- 根拠: spec.md:42「20 回とも成功し、返すのは先頭の 1 行だけである」、spec.md:47「20 回とも成功し、返すのは最初に一致した 1 行だけである」。
  終了コードの確かめ（競合で落ちない）と出力の確かめ（取り出す値が変わらない）は別の主張で、試験が片方だけを見ても印の上は緑になる（R4 と同じ型）
- kind: technical
- 提案: Scenario を 2 つずつに割る（「…20 回とも成功する」と「…返すのは先頭の 1 行だけ」）か、THEN を 1 つにまとめられる形（例: 「20 回とも、終了コード 0 で先頭の 1 行だけを出す」を 1 回の比較で見る）を design D2 の場合 6・7 に書き、試験がその両方を見ると決める
- 処置: fixed specs/test-timing/spec.md —— 2 つの Scenario を、終了コードを見るものと返す行を見るものの 4 つに割り、design D2 の場合 6・7 を「別々に確かめる」に直した

## R14. Requirement の名前が `--list` の照合だけを言い、足した head・awk の書き換えた形の確かめを含まない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/specs/test-timing/spec.md
- 根拠: spec.md:3 の名前は「install-check.sh の --list の名前の照合は、grep が先に読み終えても結果を変えない」。spec.md:11 の本文と spec.md:39-47 の Scenario 2 つは
  `--list` の照合と関係の無い `head`・`awk` の書き換えた形の振る舞いを言う。archive の後は正典 `test-timing` に入り、名前から探すと見つからない
- kind: technical
- 提案: 書き換えた形の確かめを別の Requirement（例: 「読み終える前に閉じる命令を書き換えた形は、pipefail の下で大きな出力でも落ちず、同じ行を返す」）に分け、spec.md:11 の文と Scenario 2 つをそこへ移す
- 処置: fixed specs/test-timing/spec.md —— 書き換えた形の確かめを別の Requirement「先に読み終える命令を書き換えた形は、pipefail の下で大きな出力でも落ちず、書き換える前と同じ行を返す」に分け、proposal の Capabilities にも書いた

## R15. design D8 の確かめの命令の `\n` が改行になり、命令が 2 行に割れている
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/design.md
- 根拠: design.md:161-162 が `` `(printf 'x`` で行を終え、次の行が `` '; exit 3) | awk -v n=1 'NR<=n'` `` で始まる（`cat -A` で 161 行の末尾が `$`）。
  インラインのコードが行をまたいで壊れ、書き写すと別の命令になる
- kind: technical
- 提案: `` `(printf 'x\n'; exit 3) | awk -v n=1 'NR<=n'` `` を 1 行に戻す（premises.md の P4 と同じ書き方）
- 処置: fixed design.md —— D8 の確かめの命令を 1 行に戻した

## R16. 「兄弟の型」が、この change の中だけの呼び名のまま design・tasks・proposal の本文に入っている
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/design.md / tasks.md / proposal.md / docs/changes/CH43.md
- 根拠: `grep -c 兄弟` が design.md 4・proposal.md 5・tasks.md 4・CH43.md 1。深掘りの問いの見出し（Q2「兄弟の型（head・grep -m）」）から来た比喩で、
  初出の design.md:3 にも定義が無い（proposal.md:16 で初めて「読み手が先に閉じる」と括弧で説明する）。`wording.py` の網には掛からない（重大度は低）
- kind: technical
- 提案: 「先に読み終える命令（`head`・`grep -m`・`awk` の `exit`）」のように、何を指すかが読める言い方にそろえる。Q2 の見出しを引く箇所は残してよい
- 処置: fixed design.md —— proposal.md・tasks.md・docs/changes/CH43.md と合わせて、「兄弟の型」を「先に読み終える命令（`head`・`grep -m`・`awk` の `exit`）」にそろえ、初出（design の Context・proposal の Why）で中身を書いた

---

観点 1（追記分）: R12 のほかは該当なし（確かめた範囲: deep.md の Q2 の「効く先」—— D7 の反転条件・D3 の見る行・D4 の書き換え・proposal の範囲の外の行・CH43.md の完了の判定・tasks・影響の行の数 —— が
design.md:79-112・148-155、proposal.md:16-17・26-28・38-39・56・61-62、CH43.md:17・43・50・53・56、tasks.md:11-15・30-36・55・77 にある。古い「head 等は直さない」は specs / design / proposal / tasks / CH43.md に残っていない（`go.json` は対象外と指示された）。
本人の答えに数値は無い。要件へ戻すものは無い）

観点 2（追記分）: R13・R14 のほかは該当なし（確かめた範囲: spec.md:39-47 の WHEN は入力の大きさ（20,000 行）・回数（20 回）・式を名指しし、THEN は終了コードと出力で観測できる。
手元の pipefail の下で `awk -v n=1 'NR<=n'` と `awk '_done { next } /hit/ { print; _done = 1; next }'` は 20 回中 0 回失敗で期待の 1 行を返し、`head -n 1` は 20 回中 18 回失敗した）

観点 3（追記分）: R14 のほかは該当なし（確かめた範囲: D3・D4・D8 は change の置き場の道具と書き換えの規則で正典の対象でない。D2 の場合 6・7 は spec の Scenario に写っている。specs に足した実装の名前は無い（`awk` の式は試す入力として名指したもの））

観点 4（追記分）: R12 のほかは該当なし（確かめた範囲: 1.1 の検証の `for c in …` は足した 5 つの場合を含む。1.2 の名指しの行は merge-base で `label.sh:626` が `head -n "$count"`、`install-check.sh:568` が `awk … exit`、
`check-satellite-boundary.sh:42` は awk の外の `|| exit 1` だけ。手で洗うと grep -q が約 164 行・head が約 97 行（除外の 1 行を引いた数）・awk の exit が 8 行で、230 行の下限は届く。
D4 の表を `check-guards.sh:487` の awk に当てた形が同じ行を返すことを手元で確かめた。後の Task の作るものを前提にした検証は無い。
Windows でだけ走る awk の 5 行は、`install-windows`（ci.yml:765-835）が `install-check.sh`・`update-check-install.sh`・`update-apply-install.sh`・`backup-install.sh` を走らせるので 5.1 で通る）

観点 5（追記分）: 該当なし（確かめた範囲: 依頼の「どこまで」は grep -q だけだが、兄弟の型を足したのは本人の答え Q2（deep-answers-1.txt）による。CH43.md の「壊してはいけないもの」に兄弟の型の取り出す値（43 行）、完了の判定の 1・3・6 に兄弟の型が入っている）

観点 6: `review/answers.md` に書いた

観点 7: 該当なし（spec_overlap.py candidates が 0 件）

観点 8（追記分）: R16 のほかは該当なし（確かめた範囲: `wording.py` は CH43.md の題と依頼の逐語の「台本」だけを拾う（逐語なので指摘しない））

観点 9: 該当なし（explain.md が無い）

---

# 追記: R12〜R16 の処置の後の再確認（2026-12-15）

- `openspec validate --strict` rc=0・`review_triage.py` OK・`spec_overlap.py candidates` `[]`・`check_scenarios.py` は担保なし 9 件（この change の Scenario。実装の前なので想定どおり）
- R12〜R16 の処置は、それぞれ書かれた場所に入っている（tasks 1.1 の検証の `for c in …` に `diff-combined`、proposal の Impact に 1392、spec の 2 つ目の Requirement と Scenario 4 つ、design D2 の場合 6・7、design.md の D8 の命令が 1 行、「兄弟」は 0 件）
- 新しい指摘: なし

---

# 追記: Q5 の写し（`spec --answers Q2,Q5`、2026-12-16）の確認

```
$ openspec validate ch43-fix-pipefail-grep-q-race --strict      → valid
$ python3 scripts/check_chain.py .                              → chain: OK（warn 1 件は FR-109 で、この change の外）
$ python3 scripts/check_scenarios.py . ch43-fix-pipefail-grep-q-race → scenarios: OK
$ python3 scripts/review_triage.py . ch43-fix-pipefail-grep-q-race   → FAIL（code.md R10 の判定の後に b338682 が成果物に触れた。code.md の処置で、この差分の外）
$ python3 scripts/spec_overlap.py candidates . ch43-fix-pipefail-grep-q-race → []
```

## R17. 「別の change」が名前も起こす者も持たず、tasks 5.1 の待ちを機械が追えない（CH43.md の requires は空のまま）
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/tasks.md / design.md / docs/changes/CH43.md
- 根拠: 作業ツリーの差分で、tasks.md 5.1 に「別の change がこの違反を直して main に入るまで待ち、入った後に main に rebase した木で CI を回し直す」、
  design.md D6 に「その change が main に入った後に、CH43 を main に rebase して CI を回し直し」を足した。しかし直す側の change はまだ無い
  （`docs/changes/` は CH43 まで、走っている `openspec/changes/` に `update-check-install.sh:250`・`ashiato-updater` の読みを直すものは無い。
  `grep -rl ashiato-updater openspec/changes docs/changes` の走っているものは st64 と ch21 だけで、どちらも別の話）。誰がいつ起こすかも差分のどこにも書かれていない。
  CH43.md の `requires: []` のままでは、グラフは 5.1 を待ちとして扱えず、`install-windows` の赤を fix で回すか、5.1 を開けたまま止まるかのどちらかになる
- kind: technical
- 提案: 直す側の change を起こした（`hx change`。Q5 の答えが「別の change で直す」の本人の決定）ら、その `CH<NN>` を CH43.md の `requires` に足し、
  design D6 と tasks 5.1 の「別の change」をその番号で名指す。起こすまでの間は、D6 に「誰が起こすか（呼び出し元か本人か）」を 1 行書く
- 処置: fixed design.md D6 —— 直す側の change は本人が操作盤で起こすこと、起こしたらその番号を CH43.md の `requires` と D6・5.1 に名指すこと、それまで 5.1 を開けたままで `update-check-install.sh:250` の赤を fix で直しに行かないことを書いた。直す側の change はまだ無いので、`requires` には今は足さない（存在しない id を書くと admission が読めない）

観点 1（追記分）: R17 のほかは該当なし（確かめた範囲: deep.md:49-57 の Q5 の「決まったこと」—— CH43 は CI のスクリプトだけのまま・ACL と正典の Scenario に触れない・直し方は直す側で決める・main に入った後に CI を回し直して緑で merge —— が
design.md D6 の追記 4 項目、tasks.md の Global Constraints の追記と 5.1、proposal.md の Impact、CH43.md の完了の判定 6 にある。数値は無い。要件へ戻すものは無い。`update-check-install.sh:250` が「状態の ACL に更新係がある」の判定であることを手元で確かめた）

観点 2: 該当なし（確かめた範囲: Q5 の写しは specs に触れていない（`git diff --name-only -- specs` が 0 件）。Q5 は CH43 の進め方の決定で、CH43 の Scenario の振る舞いを変えない）

観点 3: 該当なし（確かめた範囲: D6 の追記は観測できる製品の振る舞いでなく、この change の進め方。design の `update_directory_acl_command` は design の中で、specs には入っていない）

観点 4（追記分）: R17 のほかは該当なし（確かめた範囲: 5.1 の済みの条件のコマンドは変わらず、回し直した run で `true` になったときに `[x]` にすると書かれている。済んだ Task の行は書き換わっていない）

観点 5（追記分）: 該当なし（確かめた範囲: CH43.md の完了の判定 6 の追記は Q5 の答えと合う。依頼の範囲を越える追加は無い —— ACL の直しは別の change へ出した）

観点 6: `review/answers.md` に書いた

観点 7: 該当なし（spec_overlap.py candidates が 0 件）

観点 8（追記分）: 該当なし（確かめた範囲: `wording.py design.md` は design.md:199 の「台本」だけで、Q5 の差分の外。差分の文に言い換えは無い）

観点 9: 該当なし（explain.md が無い）

# 追記: R17 の処置の後の再確認（2026-12-16）

- design.md D6 に 3 行（直す側の change は本人が操作盤で起こす・起こしたら CH43.md の `requires` と D6・5.1 で番号を名指す・それまで 5.1 は開けたままで 250 行目の赤を fix で直しに行かない）が入っている。R17 の提案のうち「起こすまでの間、誰が起こすかを D6 に書く」に当たる。`requires` に今は足さないこと（番号がまだ無い）も処置の理由として筋が通る
- Q5 の答え（別の change で直し、CH43 は待つ）と食い違う文は無い。`openspec validate --strict` は valid
- この 3 行は Q5 の答えの写しではなく R17 の処置なので、`answers.md` では答え以外の変更として書いた（仕様の決定は D6 で、仮ではない）
- 新しい指摘: なし
