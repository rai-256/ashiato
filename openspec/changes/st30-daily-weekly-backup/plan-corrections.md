# plan の訂正（凍結後の検証コマンドだけ）

`scripts/plan_fix.py` が書く。受け入れ条件は変えず、成立しないことが証跡で実証された検証コマンドだけを、人間の承認か機械の証跡による承認のうえで直した記録。

## 2026-11-29 7.1

- 旧: `tools/check-handoff-reaches-brief.sh`
- 新: `tools/check-st30-handoff.sh`
- 理由: 台本は Story の ID と見出しの語の 2 引数が要り、引数なしでは set -u の unbound variable で必ず落ちる。ST32 と ST31 の申し送りの節を change 名で照らす入口に置き換える
- 実証: evidence.jsonl の 2026-11-29T13:37:32+00:00（FAIL、rc=1、ログ .superpowers/sdd/logs/20261129-223732-evidence-7.1-0-cc4147-vkx3yj_wa.log、HEAD 50fbab7）
- 承認: machine: evidence.jsonl 2026-11-29T13:37:51+00:00 PASS

## 2026-11-30 7.1

- 旧: `tools/check-st30-handoff.sh`
- 新: `tools/check-st30-handoff.sh`
- 理由: 2026-11-29 の機械の承認の台本は、見出しに change 名を含む節が 1 つ届けば通り、ST32 の D10 の節を消しても落ちなかった（correction-review.md 7.1 2026-11-29T13:37:51+00:00・review/code.md R2）。台本の中身を、ST32 の Q5・Q6・D10 と ST31 の R14・R7・Q6 の節を 1 つずつ名指しで照らす形に替える（tasks.md 14.1。節を 1 つ消すと落ちることを `--self-test` で見る）
- 実証: correction-review.md の「結果: 落ちなかった」（壊しても落ちない検証であることの実証）
- 手で直した理由: 入口の名前と検証コマンドの字面は変わらず、旧い台本は PASS するので、plan_fix.py が求める「旧コマンドの FAIL」を満たさない
- 承認: 2026-11-30 本人（deep.md 第 3 回 Q13「節を名指しで照らす形に替える」。deep-answers-3.txt）
