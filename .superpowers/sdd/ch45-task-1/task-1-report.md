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

## Fix round 2

- F1/F11: Scenario の印を該当する試験へ移し、「今すぐ取るの失敗」は予定の失敗回数を増やさない回帰試験、「外付けが戻る」は既定置き場への先行取得・9:00 の選択置き場への 1 回取得・14:59 までの再取得なしを確認する試験にした。
- F3: 予定変更後の完全から増分への一時的な上書きは、変更後の新しい予定の完全が目録に現れた時点で終了するようにした。
- F4/F12: `controls::write` が既存の予定との差分を保存時刻つきで記録し、`enabled_since` と独立した `schedule_changed_at` を本番の書き込み経路で生成するようにした。

### Fix round 2 TDD Evidence

- RED: `cargo test -p ashiato-server --lib ch45_plan_` の初回実行は、新規の外付け復帰試験で `sets_in` の引数型が合わずコンパイル失敗した。試験の実装が誤っていたため修正した。
- GREEN: `scripts/quiet-run ch45-plan-focused -- cargo test -p ashiato-server --lib ch45_plan_` — 16 passed, 0 failed。
- GREEN: `scripts/quiet-run ch45-writer-focused -- cargo test -p ashiato-server --lib ch45_controls_write_records_schedule_change_time` — 1 passed, 0 failed。
- GREEN: `scripts/quiet-run ch45-recovery-focused -- cargo test -p ashiato-server --lib ch45_schedule_recovered_chosen_place_takes_once_before_next_due` — 1 passed, 0 failed。
- 全体: `scripts/quiet-run server-lib-fix-round -- cargo test -p ashiato-server --lib` — 2879 passed, 0 failed, 4 ignored。
- 項目検証: `scripts/verify-run 1.1` PASS、`scripts/verify-run 1.2` PASS。証跡は `openspec/changes/ch45-backup-controls-web/evidence.jsonl` に追記された。

### Fix round 2 self-review

- `cargo fmt --all -- --check` と `git diff --check` は通過した。
- `python3 scripts/check_scenarios.py .` は後続 Task が担保する CH45 Scenario 113 件不足で FAIL した。今回移動した Task 1 の印ではなく、Task 2 以降の未実装 Scenario が原因である。
