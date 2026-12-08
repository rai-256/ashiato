# plan の訂正（凍結後の検証コマンドだけ）

`scripts/plan_fix.py` が書く。受け入れ条件は変えず、成立しないことが証跡で実証された検証コマンドだけを、人間の承認か機械の証跡による承認のうえで直した記録。

## 2026-12-08 8.1

- 旧: `bash -c 'grep -q "\-lt 36" .github/workflows/ci.yml'`
- 新: `tools/check-runtime-windows-floor.sh`
- 理由: review/code.md R4: 下限 36 は runtime_windows.rs の実体（52 本）より少なく、差の本数まで試験が消えても緑になる。ci.yml の下限を実体に合わせると旧コマンドの字面 -lt 36 が無くなり FAIL する。新しい台本は下限と #[test] の本数を突き合わせる（--self-test で下限を減らした ci.yml と試験を足した本体の両方を落とす）
- 実証: evidence.jsonl の 2026-12-08T12:21:19+00:00（FAIL、rc=1、ログ .superpowers/sdd/logs/20261208-212119-evidence-8.1-1-205605-vf7m6bxvi.log、HEAD 27d58c8）
- 承認: machine: evidence.jsonl 2026-12-08T12:21:45+00:00 PASS
