# Task 2 実装レポート

## 実装内容

- 拠点内バックアップを切っているとき、始まりの時刻の日次予定で組を取らず保持だけを走らせる経路を追加した。
- `last_attempt` だけを更新し、`first_attempt` / `failing_since` は更新しないよう既存の時計記録処理を再利用した。
- `controls.json` が壊れている場合は保持だけの回を走らせない。
- `last_retention_only` に時刻・削除した組数・今回の `clock_ahead` などの理由を保存し、`retention_only` の構造化ログを追加した。
- 5 Scenario のテストと、日次予定からのスケジューラ経由テストを追加した。

## テスト

- RED: `scripts/quiet-run ch45-retain-red -- cargo test -p ashiato-server ch45_retain_` — 未実装の `run_retention_only` / `last_retention_only` で rc=101。
- GREEN: `scripts/quiet-run ch45-retain-green2 -- cargo test -p ashiato-server ch45_retain_` — 5 passed。
- 回帰: `scripts/quiet-run st30-retention-regression -- cargo test -p ashiato-server st30_keep_` — 27 passed。
- スケジューラ: `scripts/quiet-run ch45-schedule-retention3 -- cargo test -p ashiato-server ch45_schedule_runs_local_retention_only_at_the_daily_start_time` — passed。
- Task 検証: `scripts/verify-run 2.1` — PASS、5本以上の列挙確認を含む。証跡は `openspec/changes/ch45-backup-controls-web/evidence.jsonl`。
- 全体: `scripts/quiet-run full-server -- cargo test -p ashiato-server` — 2884 passed、4 ignored、0 failed。
- `cargo fmt --all -- --check` と `git diff --check` — passed。

## 変更ファイル

- `crates/server/src/backup/mod.rs`
- `crates/server/src/backup/run.rs`
- `crates/server/src/st30_tests.rs`
- `openspec/changes/ch45-backup-controls-web/evidence.jsonl`

## TDD Evidence

RED で新しい API と状態欄が未実装であることを確認し、最小実装後に GREEN で5 Scenarioを確認した。その後、既存 ST30 保持回帰とサーバ全体を実行した。

## 自己レビュー

Task の範囲内で、既存の `retention()`・時計の守り・状態書き込みを再利用した。拠点外の保持、状態 API の表示、画面は後続 Task の範囲として変更していない。

## 懸念

なし。

## Fix round 1

### 対応

- F1: 保持だけの回でも `scan_places` で既定・選択済み置き場を読み、現在の書き込み先を `destination(false)` から渡すよう修正した。選択済み置き場だけに存在する古い鎖を消す回帰テストを追加した。
- F2: 最新鎖のテストと時計を40日進めるテストに前日の `last_attempt` と連続した完全・増分を設定し、初回の保持回が時計飛びを理由に見送られないことを担保した。
- F3: スケジューラ経由の保持だけの回で状態書き込みが失敗した場合、`backup_retention_failed` の警告を残すよう修正した。

### 検証

- RED: `scripts/quiet-run red -- cargo test -p ashiato-server ch45_retain_ -- --nocapture` — 選択済み置き場の古い鎖が残り rc=101。失敗は新規回帰テストの期待どおり。
- GREEN: `scripts/quiet-run green -- cargo test -p ashiato-server ch45_retain_ -- --nocapture` — 6 passed、0 failed。
- Task 検証: `scripts/verify-run 2.1` — PASS、6本実行・一覧5本以上。証跡は `openspec/changes/ch45-backup-controls-web/evidence.jsonl`。
- 全体: `scripts/quiet-run full-server-fix -- cargo test -p ashiato-server` — rc=0、2983行の出力、失敗なし。
- `cargo fmt --all -- --check` と `git diff --check` — passed。

### 自己レビュー

F1〜F3以外の挙動は変更していない。F1の回帰テストは選択済み置き場の目録印も設定し、実際の `scan_places` 経路を通している。
