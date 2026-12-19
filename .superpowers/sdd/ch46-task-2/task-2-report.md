# Task 2 実装報告

## 実装内容

- `tools/runtime-tests/guard.sh` を追加し、`runtime_guard` を実装した。
- Windows の `sc.exe query` で正式版・開発版の4サービスを確認し、登録時は理由を1行出して rc=3 で停止する。
- `GITHUB_ACTIONS=true` または `USERNAME=WDAGUtilityAccount` の場合は守りを通過させる。
- `install-check.sh` と `soak-install.sh` は、自己試験・一覧などを除く実際の入口で守りを呼ぶ。
- guard の自己試験で、登録済み／開発版のみ／Sandbox／CI／登録なし、および両入口が導入・停止命令を呼ばず rc=3 になることを確認する。

## TDD Evidence

- RED: `tools/runtime-tests/guard.sh --self-test` — `rc=127`、対象ファイルがまだ存在しないため失敗。
- GREEN: `tools/runtime-tests/guard.sh --self-test` — `rc=0`、4つの Scenario 印と `OK: runtime guard self-test` を確認。

## 検証

`scripts/verify-run 2.1` を実行し、以下の4項目がすべて PASS（最終実行）:

- `tools/runtime-tests/guard.sh --self-test`
- `tools/release/install-check.sh --self-test`
- 既存スクリプトの差分検査
- `tools/release/soak-install.sh --self-test`

## 変更ファイル

- `tools/runtime-tests/guard.sh`
- `tools/release/install-check.sh`
- `tools/release/soak-install.sh`
- `openspec/changes/ch46-production-like-runtime-tests/evidence.jsonl`

## Self-review / concerns

- `bash -n` と `git diff --check` は通過。
- `verify-run` は guard 自己試験の実行時に観測用 `.ng-*` 等5ファイルの残留警告を出した。guard 自身の一時作業ディレクトリは削除され、検証は PASS しているが、観測機構側の一時ファイル残留として記録する。
