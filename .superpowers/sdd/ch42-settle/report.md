# CH42 settle report

## R1

- 変更: `.superpowers/sdd/ch42-task-1/task-1-report.md` の「検証」を、最初の連続実行では all-1 が通り all-2 が 249 件失敗した事実と、再実行で all-1/all-2 が通った事実に訂正した。
- 検証: `python3 scripts/review_triage.py . ch42-fix-flaky-ch34-413-test --no-verdict`（処置を記入後に PASS）。

## R2

- 変更: 失敗ログを再調査した Ruling を `.superpowers/sdd/ch42-task-1/progress.md` に追記し、`review/code.md` へ却下理由を記録した。`HARNESS_RESET: testdb` は連続2回の全体テスト前に一度だけで、all-1 は 2782 passed、all-2 の途中で回の database が消えた。ch34 の4試験は両回とも PASS だった。
- 検証: `scripts/verify-run 1.2 --focused` PASS（rc=0、41秒）。続けて `scripts/verify-run 1.2` を実行し、内側の連続2回は各 2782 passed / 0 failed（589.07秒、595.72秒）。この実行は rc=0・1257秒で完了し、stage settle の 1.2 PASS 証跡が `evidence.jsonl` に記録された。

## R3

- 変更: `ch34_body_at_limit_is_not_refused_for_size` は行数を比較せず、Task 1 の Global Constraints が触れないと定めるため、将来の仮定だけで隔離DB化しない却下理由を `review/code.md` に記録した。
- 検証: `scripts/verify-run 1.2 --focused` PASS（同上）。

## R4

- 変更: R2 の `scripts/verify-run 1.2` の結果を、外側の実行枠で終了したものではなく、rc=0・1257秒で完了して `evidence.jsonl` に PASS として記録された実行であることに訂正した。
- 検証: `.superpowers/sdd/logs/20261212-113111-ch42-settle-1.2.log` の `[evidence] 1.2 PASS rc=0 1257s` と、`openspec/changes/ch42-fix-flaky-ch34-413-test/evidence.jsonl` の stage settle・item 1.2・exit_code 0・status PASS を照合。
