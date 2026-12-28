# plan の訂正（凍結後の検証コマンドだけ）

`scripts/plan_fix.py` が書く。受け入れ条件は変えず、成立しないことが証跡で実証された検証コマンドだけを、人間の承認か機械の証跡による承認のうえで直した記録。

## 2026-12-12 7.3

- 旧: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_ -- --list 2>/dev/null | grep -c ": test$")" -ge 90'`
- 新: `./openspec/changes/ch39-notify-server-anomalies/check-ch35-unchanged.sh`
- 理由: 下限 90 本はソースの fn ch35_ の数（93）から数えた誤り。Linux の --lib で走る ch35_ は main（merge-base）でも 77 本で、CH39 は ch35_ の試験を足しも消しもしない。77 本が全部通っても下限で必ず落ちる
- 実証: evidence.jsonl の 2026-12-12T12:12:58+00:00（FAIL、rc=1、ログ .superpowers/sdd/logs/20261212-211258-evidence-7.3-0-238164-v5c8ce6on.log、HEAD 44c88d0）
- 承認: machine: evidence.jsonl 2026-12-12T12:27:53+00:00 PASS
