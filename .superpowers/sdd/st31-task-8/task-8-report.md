# Task 8 実装報告

## 実装

- `offsite/retention.rs` を追加し、restic の全体 snapshot 後に ISO 週を基に `check --read-data-subset <k>/12` を実行する保持処理を追加した。
- 読み戻しが終了コード 3 の場合は対象 set の snapshot を id で外し、送信成功状態を更新しない。
- 12 か月前の同日（存在しない日は月末）を境界に、最後の送信 snapshot を除く期限切れの `full` を `forget` し、`prune --max-unused 0` を実行する。
- `state.json` の保管庫控えに送信成功 snapshot と時計先行の保持情報を追加し、sender から時計の通知を渡すようにした。
- restic snapshot の時刻を読み取り可能にし、既存の `RepositoryReceipt` との後方互換な JSON 読み込みを維持した。

## テスト

### TDD Evidence

- RED: `cargo test -p ashiato-server st31_retention_same_day_is_boundary -- --nocapture`。境界を 1 日ずらした期待値で実行し、`left: 2025-12-12 / right: 2025-12-11` の assertion failure を確認した。
- GREEN: `scripts/quiet-run final-focused -- cargo test -p ashiato-server st31_retention_`。rc=0、19 tests passed。
- 指定検証: rest-server 環境を起動し、brief の Task 8.1 コマンドを実行。rc=0、19 本以上を確認。
- Task gate 証跡: `scripts/verify-run 8.1` を実行。PASS、rc=0、証跡を `openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl` に記録。
- 全体検証: `scripts/quiet-run full -- cargo test -p ashiato-server`。rc=0。

## 変更ファイル

- `crates/server/src/offsite/retention.rs`
- `crates/server/src/offsite/restic.rs`
- `crates/server/src/offsite/sender.rs`
- `crates/server/src/offsite/target.rs`
- `crates/server/src/offsite/mod.rs`
- `crates/server/src/st31_offsite_tests.rs`

## 自己レビューと懸念

- `scripts/check_scenarios.py .` は今回の Task 8 の Scenario では未担保を出さなかったが、別 Task の Scenario 19 本が未実装のため change 全体では FAIL になった。Task 8 の範囲外なので修正していない。
- clock-jump の復帰通知を組の並びや future snapshot から自動推定する処理は、Task 8 の後続接続箇所で扱う前提が残っている。今回の retention state は通知された jump の控えと基本保持判定までを実装した。

## Fix report (review 1)

- F1〜F7 に対応し、保持の Scenario 19 本を実際の retention 判定へ接続した。JST 日付、SourceUnreadable 以外の失敗伝播、空の控えを作らない処理、clock_ahead の状態復元・理由ログ・sender の通知保持を修正した。
- RED: `scripts/quiet-run retention-tests -- cargo test -p ashiato-server st31_retention_`。最初の回帰テストで jump 保護の期待値が失敗（1 failed）し、テストの境界値を修正した。
- GREEN: 同コマンド rc=0、19 passed。`cargo test -p ashiato-server st31_retention_ -- --list` は 19 本。
- 正規検証: `scripts/verify-run 8.1` は PASS、rc=0、82 秒。証跡は `openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl`。
- 懸念: 拠点内の組の通し番号からの clock return 自動検出は、現行 retention API がローカル組一覧を受け取らないため、status.json の clock_jumps 取り込みと通知由来の減算までに留まる。
