## 8.1 2026-12-08T12:26:07+00:00
- 壊したもの: CI の実行時試験の本数の下限を、実体（52 本）より少ない元の値に戻した（.github/workflows/ci.yml:366 の `[int]$Matches[1] -lt 52` を `-lt 36` に。HEAD d4b15c77a の作業ツリーで一時的に。戻した後の `git status --porcelain` と `git diff` は壊す前と同じ）
- 実行: ./crates/collector-windows/tests/ch37-runtime-floor.sh
- 結果: 落ちた
