# Task 14 実施報告

## 実装したこと

- `/dev/kvm` を使える環境で `tools/tsukau/env-hook.sh real-check-android` を 3 回実行し、現行の `box.ns`・箱内 `ss`・`box_mine_alive`・`box_is_ours`・`box_sweep` 経路で PASS を確認した。
- `premises.md` の Task 10.1 が名指す 7 行に、2026-12-15 の「片付けを変えた後の経路（box.ns）で」の 3 回実測を追記した。Task 10.1 の `[x]` 行は変更していない。
- `scripts/verify-run 10.1` と `scripts/verify-run 14.1` を実行し、最新の証跡を追記した。
- 自己試験の通し番号期待値が、`pc.sh exec` が消費する番号とずれていたため、自己試験の参照先を実際の `exec-args-5.txt` に修正した。

## テスト結果

- `tools/tsukau/env-hook.sh --self-test`: PASS
- `scripts/verify-run 10.1`: PASS（本物のエミュレータ 3 回）
- `scripts/verify-run 14.1`: PASS（real-check、self-test、premises 7 行、evidence check）
- `git diff --check`: PASS

## TDD Evidence

### RED

- `tools/tsukau/env-hook.sh --self-test`: 既存の自己試験が `引数は wsb の command line でなく args ファイルにあり、空白とメタ文字が保たれる` で失敗した。`pc.sh exec` の呼び出し順に対して `exec-args-3.txt` を固定参照していたためで、実際の対象は 5 番だった。

### GREEN

- 期待値を `exec-args-5.txt` に修正後、`scripts/quiet-run task14-self-test-2 -- tools/tsukau/env-hook.sh --self-test`: rc=0、全自己試験 PASS。
- 最終の `scripts/verify-run 14.1` でも self-test は PASS。

## 変更ファイル

- `tools/tsukau/env-hook.sh`
- `openspec/changes/ch21-trial-use-before-verify/premises.md`
- `openspec/changes/ch21-trial-use-before-verify/evidence.jsonl`
- `.superpowers/sdd/ch21-task-14/task-14-report.md`

## 自己レビュー・懸念

- 最初の `verify-run 14.1` は DB ポート `55460` の一時的な `address already in use` で `BLOCKED_INFRA` になったが、残留コンテナ・プロセス・待ち受けは無く、再実行で PASS した。
- 最終 PASS の verify-run には harness の一時フォルダ 6 件の残留注意（`adb.0.log`、`android-yosis`、`hostapd_*.conf`、`node-compile-cache`）が出た。検証結果は PASS だが、これらは harness/Android 実行環境由来の注意として証跡に残っている。

## Fix report（review 1 F1）

- `premises.md` の Task 10.1 が名指す 7 行について、2026-12-15 の「片付けを変えた後の経路（box.ns）」での 3 回実測を「確かめ方」列から「結果」列へ移した。
- 検査: 対象 7 行の結果列に `2026-12-15` と `box.ns` があり、確かめ方列に同日付が無いことを確認する Python チェック — `7/7 対象行の結果列を確認`
- `git diff --check` — PASS
