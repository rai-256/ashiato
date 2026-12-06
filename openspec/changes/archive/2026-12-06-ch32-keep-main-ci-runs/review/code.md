<!-- 処置の判定: re-review -->

## /code-review（cb17ce4..b8e8d56）

見た: Claude Code の組み込みの `/code-review`（3 件）。写しは scripts/code_review_record.py

## R1. The existing comment above `concurrency` says the group stops push and pull_request from both running for the same commit. That was already wrong, and with the new expression it now contradicts the CH32 comment right below it: push uses `ci-push-<sha>` and pull_request uses `ci-<ref>`, so they never share a group. Fix: delete line 5 or rewrite it to match the new grouping.
- 成果物: .github/workflows/ci.yml:5
- 根拠: A maintainer trusts the comment and thinks merging to main runs CI once, when two runs happen (the PR's merge ref and the main push). They may then 'fix' the group back to a shared key and quietly undo CH32.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.2 —— ci.yml の 5 行目の注記を「push と pull_request は別の組に入る（push は ci-push-<sha>、PR は ci-<ref>）。同じ組の run だけが畳まれる」に書き直した。concurrency の group・cancel-in-progress の行は変えていない（tasks 2.2 の検証で concurrency と chain の 1 段のほかは base と同じことを確かめた）
- 判定: ADDRESSED（re-review 1 @88986feaefa1f5f11f696f376c270fc21a4b8143）

## R2. With no argument, the script reads ci.yml from `${CHECK_CI_CH32_ROOT:-$here}`. With `--self-test`, it always builds its broken copies from `$here/.github/workflows/ci.yml` and ignores `CHECK_CI_CH32_ROOT`. The script's header says the override is for the no-argument mode, but the two modes reading different files is surprising. Fix: use `src="$root/.github/workflows/ci.yml"` in the self-test, or say in the header that the self-test ignores the override.
- 成果物: tools/check-ci-ch32-concurrency.sh:88
- 根拠: Run `CHECK_CI_CH32_ROOT=/other/tree ./tools/check-ci-ch32-concurrency.sh --self-test`: it tests the copies against this repo's ci.yml, not /other/tree. If /other/tree's ci.yml has no `./tools/check-version.sh` step, the self-test still passes instead of failing.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.1 —— 自己試験の写しの元を `$root/.github/workflows/ci.yml` にし、ヘッダに --self-test も同じ ci.yml を読むことを書いた。再現: check-version.sh の段を消した ci.yml を CHECK_CI_CH32_ROOT で指すと、直す前は自己試験が通り、直した後は rc=1 で落ちる（report.md）
- 判定: ADDRESSED（re-review 1 @88986feaefa1f5f11f696f376c270fc21a4b8143）

## R3. Rule (iv) requires the new check to sit directly after the `./tools/check-version.sh` step in `chain`. Another Story inserting an unrelated step there breaks this check, even though the concurrency setup it protects is unchanged. `make_copy` (line 57) also fails with a StopIteration traceback, not a readable error, if `./tools/check-version.sh` is renamed or removed. Fix: require only that `chain` calls the check exactly once (drop the position rule), and report a missing anchor with a normal error message.
- 成果物: tools/check-ci-ch32-concurrency.sh:40
- 根拠: A later Story adds `- run: ./tools/check-foo.sh` right after `./tools/check-version.sh`. The chain job fails with '(iv) 検査の段が ./tools/check-version.sh の段のすぐ次にない', though the concurrency group is still correct.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.1 —— 読めるエラーの半分を直した: make_copy で ./tools/check-version.sh の段が無いときは StopIteration の traceback でなく「<path> の chain に ./tools/check-version.sh の段が無い」を出して rc=1。位置の規則（直後）は外さない: 正典の差分 specs/distribution/spec.md の Scenario「毎回走る job が、形の検査とその自己試験を呼ぶ」の THEN が「./tools/check-version.sh を走らせる段の直後に…ちょうど 1 つ持つ」と決めており、docs/changes/CH32.md の完了の判定 3 と tasks 2.2 も同じ位置を求める。規則を外すのは要件の変更で settle の範囲を越える。別の段を間に挿む Story は、その Story の範囲で検査の段の位置を一緒に動かせば足りる
- 判定: ADDRESSED（re-review 1 @88986feaefa1f5f11f696f376c270fc21a4b8143）
