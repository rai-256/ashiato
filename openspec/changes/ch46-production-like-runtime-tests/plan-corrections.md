# plan の訂正（凍結後の検証コマンドだけ）

`scripts/plan_fix.py` が書く。受け入れ条件は変えず、成立しないことが証跡で実証された検証コマンドだけを、人間の承認か機械の証跡による承認のうえで直した記録。

## 2026-12-22 4.3

- 旧: `bash -c 'z="$TMPDIR/ch46-zips"; scripts/quiet-run buildpc -- tools/tsukau/build-pc.sh "$z" && scripts/quiet-run sandbox -- tools/runtime-tests/sandbox-install.sh --no-report --path upgrade --zips "$z" --commit "$(git rev-parse HEAD)"'`
- 新: `tools/runtime-tests/sandbox-upgrade-local.sh`
- 理由: 旧コマンドは手元で組んだ配る zip だけを渡し --upgrade-zips を渡さない。R1 の直しで更新の経路は試験の組み立て（署名ファイルと公開鍵つき）を要するので、今のコードでは必ず upgrade: 走らなかった（更新に使う試験の組み立てが無い）rc=2 になる（review/code.md R19）
- 実証: evidence.jsonl の 2026-12-22T04:10:16+00:00（FAIL、rc=2、ログ .superpowers/sdd/logs/20261222-131016-evidence-4.3-1-55f15f-vykeboq0k.log、HEAD fb28f62）
- 承認: machine: evidence.jsonl 2026-12-22T04:17:01+00:00 PASS
