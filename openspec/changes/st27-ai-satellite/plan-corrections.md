# plan の訂正（凍結後の検証コマンドだけ）

`scripts/plan_fix.py` が書く。受け入れ条件は変えず、成立しないことが証跡で実証された検証コマンドだけを、人間の承認か機械の証跡による承認のうえで直した記録。

## 2026-12-22 1.1

- 旧: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-winsvc && test "$(grep -c "fn st27_cred_" crates/winsvc/src/credential.rs)" -ge 1'`
- 新: `./tools/check-winsvc-credential-test.sh`
- 理由: winsvc crate は lib.rs 全体が cfg(windows) のため Linux の本文コマンドでは Windows 限定試験が 0 本になり、verify-run が FAIL と判定する。台本は Windows では実行し、Linux では同じ Windows test binary を compile-only で確認する。
- 実証: evidence.jsonl の 2026-12-22T10:11:08+00:00（FAIL、rc=0、ログ .superpowers/sdd/logs/20261222-191108-evidence-1.1-0-5bb2d0-vscsdv13q.log、HEAD e8fad82）
- 承認: machine: evidence.jsonl 2026-12-22T10:11:25+00:00 PASS

## 2026-12-23 10.1

- 旧: `bash -c 'grep -q "cargo test -p ashiato-winsvc --lib st27_cred_" .github/workflows/ci.yml && grep -q "cargo test -p ashiato-ai-satellite" .github/workflows/ci.yml && grep -q "ashiato-ai-satellite.*x86_64-pc-windows-gnu\|x86_64-pc-windows-gnu.*ashiato-ai-satellite" .github/workflows/ci.yml && grep -q "crates/ai-satellite" .github/workflows/ci.yml'`
- 新: `tools/check-st27-task-10.sh`
- 理由: 静的な CI 配線検査なのに、コマンド文字列中の cargo test を共通の実行本数判定が誤検出して rc=0 を FAIL にするため、同じ4条件をリポジトリ内の検査台本へ移す
- 実証: evidence.jsonl の 2026-12-22T17:51:00+00:00（FAIL、rc=0、ログ .superpowers/sdd/logs/20261223-025100-evidence-10.1-0-06cadc-vcsk08f_g.log、HEAD 9503e8d）
- 承認: machine: evidence.jsonl 2026-12-22T17:51:15+00:00 PASS
