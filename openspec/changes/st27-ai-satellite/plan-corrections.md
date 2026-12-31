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

## 2026-12-23 11.1

- 旧: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'`
- 新: `tools/check-workspace.sh`
- 理由: 全体の試験には拠点外（ST31）の試験用 rest-server が要り、元のコマンドは起こさないので、手元の検証では st31_ の試験が必ず落ちる（CI は rust の job が別の段で起こす）。共通の準備（verify-env.sh）に置くと、どの Task・change の検証でも起きるので、この検査の間だけ起こして片付ける台本にした。見るもの（fmt・clippy・cargo test --workspace）は同じ
- 実証: evidence.jsonl の 2026-12-22T22:52:01+00:00（FAIL、rc=101、ログ .superpowers/sdd/logs/20261223-075201-evidence-11.1-0-2634e4-v447s2jlu.log、HEAD 92357a3）
- 承認: machine: evidence.jsonl 2026-12-22T23:21:01+00:00 PASS

## 2026-12-23 1.1

- 旧: `./tools/check-winsvc-credential-test.sh`
- 新: `./tools/check-winsvc-credential.sh`
- 理由: 旧い台本は Linux では組み立てだけで、資格情報を消す処理を壊しても落ちなかった（correction-review.md 1.1・review/code.md R26）。Linux では成功にしない形に直し、同じ credential.rs を OS の口の代わりの上で走らせて書く・読む・消すを見る台本に替える。本物の資格情報マネージャでの実行は CI の Windows の job（10.1）
- 実証: evidence.jsonl の 2026-12-23T04:17:28+00:00（FAIL、rc=101、ログ .superpowers/sdd/logs/20261223-131728-evidence-1.1-0-f565b4-v1cache_1.log、HEAD b518964）
- 承認: machine: evidence.jsonl 2026-12-23T04:18:10+00:00 PASS

## 2026-12-23 10.1

- 旧: `tools/check-st27-task-10.sh`
- 新: `tools/check-ci-ai-satellite.py`
- 理由: 旧い台本は ci.yml の run の塊と旗の書き方を読めず必ず落ちる（review/code.md R25・R37）。job ごとに run の行を読み、旗の正規表現を 2 つの crate のパスに当てる台本に替える
- 実証: evidence.jsonl の 2026-12-23T04:17:48+00:00（FAIL、rc=1、ログ .superpowers/sdd/logs/20261223-131748-evidence-10.1-0-9d78ed-vm699_ry_.log、HEAD b518964）
- 承認: machine: evidence.jsonl 2026-12-23T04:18:24+00:00 PASS
