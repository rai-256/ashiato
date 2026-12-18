# CH44 —— インストーラが更新係に状態の置き場の update フォルダの読みを付けている違反を直す

change: `openspec/changes/ch44-updater-no-state-read/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D2（仮）. 既に付いた更新係の項目は、更新の置き場だけに `/remove:g` をかけて消す。更新係が登録され、更新の置き場があるときだけかける
- D3（仮）. 既に入っている PC が直ることは、CI の更新の試験で、前の版の状態を試験の側で作って確かめる
- D6（仮）. 直す前の版のインストーラで更新し直すと項目はまた付く。防がず、`docs/install.md` に書く

全 Task の ledger に `Ruling:` の行は無い。

## Task

4 Task のうち、埋めた Task は 4 本。

残した項目:
- 5.1（人間の確認待ち（確認バッチが持つ））: 5.1 この change の PR の CI で、`chain`・`package-windows`・`install-windows` が緑になる。`install-windows` は、Task 2 の判定（新しく入れた PC）と Task 3.1 の 2 つの場面（既に項目が付いた PC）を本物の Windows で走らせる。
- 5.2（人間の確認待ち（確認バッチが持つ））: 5.2 本番の PC にこの change を含む版を入れた後（更新か【Q1】同じ版の走らせ直し）、`icacls C:\ProgramData\ashiato /T` に `NT SERVICE\ashiato-updater` の行が無く、

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup ch44_ && test "$(cargo test -p ashiato-setup ch44_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` → rc=0（PASS・head 3332fb4）
- 1.1 `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head 3332fb4）
- 1.1 `bash -c 'grep -n "pub fn update_directory_acl_command(layout: &Layout) -> SetupCommand" crates/installer/src/commands.rs'` → rc=0（PASS・head 3332fb4）
- 1.2 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup'` → rc=0（PASS・head 3332fb4）
- 1.2 `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head 3332fb4）
- 1.2 `bash -c 'test "$(grep -c "remove_updater_from_update_directory(" crates/installer/src/main.rs)" -ge 4'` → rc=0（PASS・head 3332fb4）
- 2.1 `bash -c 'b=$(git merge-base origin/main HEAD) || exit 1; test "$(git diff -U0 "$b" -- tools/release/update-check-install.sh | grep -cE "^[-+][^-+]")" -eq 2'` → rc=0（PASS・head 58a7631）
- 2.1 `bash -c 'grep -nE "grep -Fi .NT SERVICE.ashiato-updater. >/dev/null [|][|] die" tools/release/update-check-install.sh && ! grep -nE "grep -Fqi .NT SERVICE.ashiato-updater" tools/release/update-check-install.sh'` → rc=0（PASS・head 58a7631）
- 2.1 `tools/release/update-check-install.sh --self-test` → rc=0（PASS・head 58a7631）
- 3.1 `tools/release/update-apply-install.sh --self-test` → rc=0（PASS・head d9e5a68）
- 3.1 `bash -c 'out=$(tools/release/update-apply-install.sh --list) || exit 1; for n in "前の版が付けた更新係の読みは、版を上げる更新で消える" "前の版が付けた更新係の読みは、同じ版の走らせ直しで消える"; do grep -Fx -- "$n" <<<"$out" >/dev/null || { echo "場面が無い: $n"; exit 1; }; done'` → rc=0（PASS・head d9e5a68）
- 4.1 `bash -c 'grep -n "更新係の読み" docs/install.md'` → rc=0（PASS・head 094135a）
- 4.2 `python3 scripts/check_scenarios.py . ch44-updater-no-state-read` → rc=0（PASS・head 683f174）
- 4.2 `bash -c 'base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; if printf "%s\n" "$files" | grep -vE "^(crates/installer/src/(commands|main|lib)\.rs|tools/release/update-(apply|check)-install\.sh|docs/install\.md|docs/changes/CH44\.md|openspec/changes/ch44-updater-no-state-read/|docs/briefs/CH44|\.superpowers/|$)"; then echo "範囲の外に触れた"; exit 1; fi'` → rc=1（FAIL・head cdfd68c）
- 4.2 `./openspec/changes/ch44-updater-no-state-read/check-scope.sh` → rc=0（PASS・head 683f174）

## レビュー（`review/code.md`）

- 指摘 13 件（fixed 11・followup 2）
- 処置の re-review: 4 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

- R3. 判定の 1 行（update-check-install.sh:250）は、icacls が何も出さずに失敗しても緑になる（CH43 の持ち物） —— followup CH43 —— `docs/handoff/CH43.md` に R4 と一緒に書いた（CH43 は tasks.md がある＝凍結なので deferred ではなく followup）
- R4. The negative check can still pass when the updater line is present. `windows_icacls ... /T | grep -Fi ... >/dev/null` runs under `set -euo pipefail`, so a non-zero exit from icacls becomes the pipeline's status even when grep matched, and the leading `!` then turns that into success. Fix: capture the output first (`acl="$(windows_icacls 'C:\ProgramData\ashiato' /T || true)"`) and grep the captured string, so the icacls exit code cannot hide a match. —— followup CH43 —— 再現した（icacls を「更新係の行を出して rc=1」の stub にして 250 行を `set -euo pipefail` の下で走らせると die に届かず通る）。ただしこの 1 行の字面は本人の決定 Q2（CH43 と同じ字面。design D4）で固定され、行の持ち主は CH43 なので CH44 では変えない。R3 と同じ行の同じ型（パイプの左の失敗を `!` が成功にする）として `docs/handoff/CH43.md` に直し方の案（出力を先に取り、rc と読んだ範囲を別に確かめてから grep する）と書いた
