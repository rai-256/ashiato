## 4.3 2026-12-22T04:17:01+00:00
- 壊したもの: 「更新する前の記録が 1 行も欠けずに残る」を壊した。crates/server/src/lib.rs:581（`run_migrate` が移行を当て終えた直後）に、`core.event` と `core.event_version` の利用者トリガを外して id の最も小さい記録を 1 件消す SQL を一時的に入れた。`migrate` は rc=0 のまま（手元の使い捨ての DB で 3 行 → 2 行を先に確かめた）
- 実行: tools/runtime-tests/sandbox-upgrade-local.sh
- 結果: 落ちた
- 出力の要点: rc=1、`upgrade: 落ちた（更新する前後の記録）`。壊した木から組んだ配布物で本物の Windows Sandbox を 0.12.0 → 0.0.3（試験の組み立て）に更新し、控え 8 行のうち消した 1 行（控えの先頭の id）だけが更新の後に無く、新しい行は 6 行入っていた。ログ: .superpowers/sdd/logs/20261222-173020-hand7-43.log
- 戻した: crates/server/src/lib.rs の sha256 と、`git status --porcelain`・`git diff` が壊す前と同じ（HEAD ce2eac849）
