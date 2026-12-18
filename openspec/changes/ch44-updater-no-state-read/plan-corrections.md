# plan の訂正（凍結後の検証コマンドだけ）

`scripts/plan_fix.py` が書く。受け入れ条件は変えず、成立しないことが証跡で実証された検証コマンドだけを、人間の承認か機械の証跡による承認のうえで直した記録。

## 2026-12-17 4.2

- 旧: `bash -c 'base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; if printf "%s\n" "$files" | grep -vE "^(crates/installer/src/(commands|main|lib)\.rs|tools/release/update-(apply|check)-install\.sh|docs/install\.md|docs/changes/CH44\.md|openspec/changes/ch44-updater-no-state-read/|docs/briefs/CH44|\.superpowers/|$)"; then echo "範囲の外に触れた"; exit 1; fi'`
- 新: `./openspec/changes/ch44-updater-no-state-read/check-scope.sh`
- 理由: CH44 review R3・R4 の処置で申し送り docs/handoff/CH43.md を足した（settle の規則が求める置き場）。旧コマンドの許可の一覧にこれが無く、いまの HEAD で「範囲の外に触れた」で rc=1 になる（CH44 review R8）。新しい台本は同じ比べに docs/handoff/CH43.md を足しただけ
- 実証: evidence.jsonl の 2026-12-17T09:57:54+00:00（FAIL、rc=1、ログ .superpowers/sdd/logs/20261217-185754-evidence-4.2-1-e5e46f-vhe50ec_n.log、HEAD cdfd68c）
- 承認: machine: evidence.jsonl 2026-12-17T09:58:09+00:00 PASS
