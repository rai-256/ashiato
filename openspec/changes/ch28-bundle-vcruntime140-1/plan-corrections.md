# plan の訂正（凍結後の検証コマンドだけ）

`scripts/plan_fix.py` が書く。受け入れ条件は変えず、成立しないことが証跡で実証された検証コマンドだけを、人間の承認か機械の証跡による承認のうえで直した記録。

## 2026-12-03 1.1

- 旧: `bash -c 'd=$(mktemp -d "${TMPDIR:-/tmp}/fakepe.XXXXXX"); trap "rm -rf \"$d\"" EXIT; python3 tools/release/fake-pe.py "$d/a.dll" dll VCRUNTIME140.dll VCRUNTIME140_1.dll KERNEL32.dll && test "$(objdump -p "$d/a.dll" | grep -c "DLL Name:")" = 3 && python3 tools/release/fake-pe.py "$d/b.dll" dll && objdump -p "$d/b.dll" >/dev/null && ! grep -iqE "^(vcruntime|msvcp|concrt)" tools/release/windows-system-dlls.txt && test "$(grep -cv "^#" tools/release/dll-import-exceptions.txt)" = 10'`
- 新: `./openspec/changes/ch28-bundle-vcruntime140-1/verify-1.1.sh`
- 理由: 例外の表に Q6 の pgxs の 9 行を足した（9aa4f4a83）後、元の鎖の最後の「非注記の行が 10」が成立しない（いまは 19 行。code.md R1）。新しい入口は同じ鎖で、D4 の最初の 10 行（使わない言語の拡張）を pgxs の試験の道具の行と分けて数える
- 実証: evidence.jsonl の 2026-12-03T03:52:30+00:00（FAIL、rc=1、ログ .superpowers/sdd/logs/20261203-125230-evidence-1.1-0-aeb94c-vvl1rpno_.log、HEAD fa49659）
- 承認: machine: evidence.jsonl 2026-12-03T03:53:31+00:00 PASS
