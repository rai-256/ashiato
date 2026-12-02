
## settle（final review の R5・R6）

- R5: deep.md 22 行目に rebase 前後の commit の対応を 1 行足した（commit 1b02e97e9）。旧番号の 7 個は `git merge-base --is-ancestor` で HEAD の祖先でないこと、新番号（a025bdd46・238753567・f845abdd4・8920ccfab・60cfa6173・2c1dbca9e・e0f8c7248）は題の一致で突き合わせた。deep-questions-r1.json は変えていない
- R6: `scripts/verify-run <1.1..1.5> --change ch27-cross-spawn-upgrade` を HEAD 1b02e97e9 で走らせた。evidence.jsonl に追記された 6 行: 1.1 PASS / 1.2 PASS / 1.2 PASS / 1.3 PASS / 1.4 PASS / 1.5 PASS（すべて exit_code 0、head=1b02e97e9）
