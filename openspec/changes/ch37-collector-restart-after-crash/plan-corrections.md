# plan の訂正（凍結後の検証コマンドだけ）

`scripts/plan_fix.py` が書く。受け入れ条件は変えず、成立しないことが証跡で実証された検証コマンドだけを、人間の承認か機械の証跡による承認のうえで直した記録。

## 2026-12-08 8.1

- 旧: `bash -c 'grep -q "\-lt 36" .github/workflows/ci.yml'`
- 新: `./crates/collector-windows/tests/ch37-runtime-floor.sh`
- 理由: review/code.md R4: 下限 36 は runtime_windows.rs の実体（52 本）より少なく、差の本数まで試験が消えても緑になる。ci.yml の下限を実体に合わせると旧コマンドの字面 -lt 36 が無くなり FAIL する。新しい入口は tests/ch37_runtime_floor.rs（下限と #[test] の本数の突き合わせと、下限を減らした ci.yml・試験を足した本体を落とす自己試験）を走らせ、2 本走ったことも見る
- 実証: evidence.jsonl の 2026-12-08T12:25:55+00:00（FAIL、rc=1、ログ .superpowers/sdd/logs/20261208-212555-evidence-8.1-1-205605-va917bpwm.log、HEAD 132a664）
- 承認: machine: evidence.jsonl 2026-12-08T12:26:07+00:00 PASS
