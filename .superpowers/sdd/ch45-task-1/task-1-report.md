# Task 1 実装報告

## 実装したこと

- `backup/controls.rs` を追加し、`controls.json`（開発版は `controls-dev.json`）の既定値読み込み、検証、所有者限定の一時ファイル書き込みと名前替えを実装した。
- `Schedule` / `Frequency` と `SetOrigin` を追加し、始まりの時刻から6時間・12時間・毎日の予定を生成する判定へ `plan.rs` を拡張した。
- 完全の曜日、開発版の30分ずらし、予定時刻ごとの失敗回数、入れ直し時刻、今すぐ由来の組の除外を判定に反映した。
- `Schedule` が見直しごとに `controls.json` を読み、拠点内が切れている間は取らず、読めない場合は `Unreadable` で止まるよう接続した。

## TDD Evidence

### RED

新規の `controls.rs` と可変予定 API が存在しない状態で、`cargo test -p ashiato-server --lib ch45_` を実行し、未実装の型・関数によりコンパイル失敗した。これはテストが新しい API の欠落を検出していることを確認するための失敗だった。

### GREEN

- `scripts/quiet-run ch45-plan -- cargo test -p ashiato-server ch45_plan_`
  - 12 passed, 0 failed
- `scripts/verify-run 1.1`
  - PASS、`ch45_plan_` のテスト数下限12本以上
- `scripts/verify-run 1.2`
  - PASS、`st30_` のテスト数下限250本以上

## 変更ファイル

- `crates/server/src/backup/controls.rs`
- `crates/server/src/backup/mod.rs`
- `crates/server/src/backup/plan.rs`
- `crates/server/src/backup/run.rs`
- `crates/server/src/st30_tests.rs`（既存のテスト用目録に予定由来を明示）
- `openspec/changes/ch45-backup-controls-web/evidence.jsonl`

## 自己レビュー

- 既定の予定に対する ST30 の予定判定59本が通過した。
- 指定の全体検証2項目が PASS した。
- `cargo fmt --all` 後に `git diff --check` を実行し、空白エラーは無かった。

## 懸念

- 全体の `st30_` 実行の途中で DB テスト基盤が初回データベース作成に失敗した試行があったが、`scripts/verify-run 1.2` の最終実行は PASS した。

## Fix round 1

- F1: brief が名指しする 9 Scenario の印を、予定判定・切断・controls 読み取りの回帰試験へ追加した。
- F2/F3: 入れ直しの `enabled_since` と予定変更の `schedule_changed_at` を分離し、入れ直し後の取りこぼし完全を増分へ上書きしないようにした。
- F4: 実際の controls 経路から `schedule_changed_at` を予定判定へ渡すようにした。
- F5: 日次だけに始まり時刻前の特例を残し、6/12 時間予定は `last_due` の最後に過ぎた時刻をそのまま使うようにした。
- F6: `controls.json` が切断中なら `Disabled`、壊れて読めなければ `Unreadable` を返す結線を、実際の `Schedule::decide_from` で確認する試験を追加した。

### Fix round TDD Evidence

- RED: レビュー記録 `task-1-review-1.md` が、旧実装で再有効化後の完全が増分へ変わり、間隔予定が `NotYetDue` になる失敗を記録している。この fix round ではその記録を根拠に回帰試験を追加した。
- GREEN: `scripts/quiet-run ch45-plan3 -- cargo test -p ashiato-server --lib ch45_plan_` — 14 passed, 0 failed。
- GREEN: `scripts/quiet-run ch45-wiring -- cargo test -p ashiato-server --lib ch45_schedule` — 2 passed, 0 failed。
- 全体: `scripts/quiet-run server-lib -- cargo test -p ashiato-server --lib` — 2875 passed, 0 failed, 4 ignored。
- 項目検証: `scripts/verify-run 1.1` PASS、`scripts/verify-run 1.2` PASS。証跡は `openspec/changes/ch45-backup-controls-web/evidence.jsonl` に追記された。

## Fix round self-review

- `schedule_changed_at` は後続の設定保存処理が予定変更時に記録し、`enabled_since` は入れ直し時刻だけを表す形にした。旧 controls JSON は `serde(default)` で読める。
- `cargo fmt --all` と全 lib テスト後に差分を確認し、Task 1 の指摘以外の機能変更は加えていない。
