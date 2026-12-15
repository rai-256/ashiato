
# settle（R1〜R3、/code-review の分）

- R1: `.github/workflows/ci.yml` 5 行目の注記を新しい組の分け方に合わせて書き直した（push は `ci-push-<sha>`、PR は `ci-<ref>`。別の組）。group・cancel-in-progress の行は触っていない。
- R2: `tools/check-ci-ch32-concurrency.sh` の自己試験の写しの元を `$here` から `$root`（`CHECK_CI_CH32_ROOT` を尊重）に変え、ヘッダに書いた。
  再現: `check-version.sh` の段を消した ci.yml を置いた一時 root を `CHECK_CI_CH32_ROOT` で指して `--self-test` → 直した後は
  「自己試験: <path> の chain に ./tools/check-version.sh の段が無い…」で rc=1（直す前は `$here` の ci.yml を読むので通っていた）。同じ root に本物の ci.yml を置くと rc=0。
- R3: make_copy で `./tools/check-version.sh` の段が無いとき、StopIteration の traceback でなく読めるメッセージで rc=1（上の再現と同じ出力）。
  位置の規則は外さない: spec の Scenario「毎回走る job が、形の検査とその自己試験を呼ぶ」の THEN が「直後に」と決めている（CH32.md 完了の判定 3・tasks 2.2 も同じ）。
- 走らせたもの: `tools/check-ci-ch32-concurrency.sh` rc=0（5 つの Scenario の印）、`--self-test` rc=0（自己試験 OK）、`bash -n` OK、
  `scripts/verify-run` 1.1 / 1.2 / 1.3 / 2.1 / 2.2 / 3.1（evidence.jsonl に記録）、`review_triage.py --no-verdict` rc=0。
