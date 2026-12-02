
## settle（final review の R5・R6）

- R5: deep.md 22 行目に rebase 前後の commit の対応を 1 行足した（commit 1b02e97e9）。旧番号の 7 個は `git merge-base --is-ancestor` で HEAD の祖先でないこと、新番号（a025bdd46・238753567・f845abdd4・8920ccfab・60cfa6173・2c1dbca9e・e0f8c7248）は題の一致で突き合わせた。deep-questions-r1.json は変えていない
- R6: `scripts/verify-run <1.1..1.5> --change ch27-cross-spawn-upgrade` を HEAD 1b02e97e9 で走らせた。evidence.jsonl に追記された 6 行: 1.1 PASS / 1.2 PASS / 1.2 PASS / 1.3 PASS / 1.4 PASS / 1.5 PASS（すべて exit_code 0、head=1b02e97e9）

## settle（R7）

- R7: rejected。再現: `wc -l deep.md` = 22、`grep -n 7bac122e3` は 16・21 行目（ae9d39478 は 20 行目）。R5 を足した 901b4cdca の版でも deep.md は 21 行で同じ行番号（`git show 901b4cdca:…/deep.md | grep -n`）→ R5 の 143・147〜148 行目は当時から誤り。
  提案の直し方（R5 の「根拠」の行番号を書き換える）は、commit 済みの根拠の書き換えで scripts/review_triage.py:312（`altered`）が FAIL にする。正しい行番号は R7 の根拠にあるので、成果物は変えない。
- 走らせたもの: `python3 scripts/review_triage.py . ch27-cross-spawn-upgrade --no-verdict` → `triage: OK`（rc=0）
