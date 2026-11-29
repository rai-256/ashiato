# plan の訂正（凍結後の検証コマンドだけ）

`scripts/plan_fix.py` が書く。受け入れ条件は変えず、成立しないことが証跡で実証された検証コマンドだけを、人間の承認か機械の証跡による承認のうえで直した記録。

## 2026-11-29 7.1

- 旧: `tools/check-handoff-reaches-brief.sh`
- 新: `tools/check-st30-handoff.sh`
- 理由: 台本は Story の ID と見出しの語の 2 引数が要り、引数なしでは set -u の unbound variable で必ず落ちる。ST32 と ST31 の申し送りの節を change 名で照らす入口に置き換える
- 実証: evidence.jsonl の 2026-11-29T13:37:32+00:00（FAIL、rc=1、ログ .superpowers/sdd/logs/20261129-223732-evidence-7.1-0-cc4147-vkx3yj_wa.log、HEAD 50fbab7）
- 承認: machine: evidence.jsonl 2026-11-29T13:37:51+00:00 PASS
