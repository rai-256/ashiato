# 機械が承認した検証コマンドの訂正の確かめ（code_verify 手 7）

## 4.2 2026-12-17T09:58:09+00:00
- 壊したもの: 「触ったファイルは Global Constraints の範囲の中だけ」を破った。範囲の外の追跡済みファイル crates/server/src/lib.rs:5768 の末尾に 1 行（`// ch44-hand7-probe`）を足した。あわせて、新しく許した docs/handoff/CH43.md の隣に範囲の外の未追跡ファイル docs/handoff/zz-hand7.md を置く壊し方も別に試した（許可が `docs/handoff/` 全体へ広がっていないかを見るため）。どちらも直後に元へ戻し、前後で `git status --porcelain` と `git diff` が同じ（どちらも空）ことを確かめた
- 実行: ./openspec/changes/ch44-updater-no-state-read/check-scope.sh
- 結果: 落ちた
