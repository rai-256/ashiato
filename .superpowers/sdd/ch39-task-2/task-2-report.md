# Task 2 実装レポート

## 実装したこと

- `crates/server/src/backup/alert.rs` を新設し、バックアップ異常の純粋な判定関数 `judge` と判定結果・異常種別を追加した。
- `BACKUP_ALERT_AFTER` を50時間として、50時間ちょうどでは判定しない境界を固定した。
- 最後の成功、目録の最新時刻、失敗開始時刻、初回試行時刻、選択置き場の初回試行時刻を仕様の優先順で判定するようにした。
- `Off`、未設定、起動後の待ち、実行中の待ち、状態記録の読めない場合、異常種別の優先を扱った。
- 22本の `ch39_judge_` Scenario テストを同じファイルに追加した。

## テスト結果

- focused: `scripts/quiet-run ct2 -- cargo test -p ashiato-server --lib ch39_judge_` — 22 passed, 0 failed
- Task gate: `scripts/verify-run 2.1` — PASS、22本以上の `-- --list` も PASS
- 全体: `scripts/quiet-run server-lib -- cargo test -p ashiato-server --lib` — 2821 passed, 0 failed, 4 ignored

## TDD Evidence

### RED

`cargo test -p ashiato-server --lib ch39_judge_` を実行し、6本が `not yet implemented`（`todo!()`）で失敗した。判定関数が未実装だったため期待どおりの失敗である。

### GREEN

実装後、`scripts/verify-run 2.1` が PASS。最終出力は `22 passed; 0 failed` で、`-- --list` の下限22本も満たした。

## 変更ファイル

- `crates/server/src/backup/alert.rs`
- `crates/server/src/backup/mod.rs`
- `openspec/changes/ch39-notify-server-anomalies/evidence.jsonl`
- `.superpowers/sdd/ch39-task-2/task-2-report.md`

## 自己レビュー

対象 Task の範囲内に限定し、既存の状態記録型と進捗型を再利用した。目録時刻が現在より先の場合に失敗時刻へ正しく切り替わること、異常の優先順、50時間境界、待機境界を確認した。

## 懸念

なし。

## Fix report: review 1 F1–F3

- F1: 「置き場を選んでいなければ」のテスト時刻を、既定の置き場の成功から50時間以内に修正し、Scenario の THEN `Ready(None)` を固定した。
- F2: `ch39_judge_stale_after_fifty_hours_not_at_boundary` に `assert_eq!(BACKUP_ALERT_AFTER, TimeDelta::hours(50));` を追加した。
- F3: 選択置き場の成功を `place_success` に記録し、より新しい `chosen_first_attempt` も併記して、選択置き場の成功時刻が優先されることをテストするようにした。
- 本番コードは変更していない。既存の `judge` が `place_success` を `chosen_first_attempt` より優先するため、修正後テストは focused 実行で直ちに通った。

### Fix verification

- `scripts/verify-run 2.1` — PASS、22 passed、`-- --list` も22本以上。
- `scripts/quiet-run server-lib-fix1 -- cargo test -p ashiato-server --lib` — PASS、2821 passed、0 failed、4 ignored。
