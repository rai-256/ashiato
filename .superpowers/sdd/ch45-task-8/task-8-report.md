# Task 8 実装報告

## 実装内容

- Windows の収集アプリ／見張りのサーバ異常判定に `backup_off_long` と `offsite_off_long` を追加した。
- `backup_off`・`offsite_off`・`offsite_no_source` は既知通知から除外し、通知・音の状態を進めないようにした。
- 長期停止通知の題と本文を仕様どおり追加し、切った時刻（`since`）を本文に使うようにした。
- Android も同じ種類・通知文・通知判定にそろえた。

## TDD Evidence

### RED

- Windows: `scripts/quiet-run ch45-red-wu -- cargo test -p ashiato-collector-windows --lib ch45_notice_`
  - 3 tests 中 2 tests が失敗し、`*_long` が未認識で通知されないことを確認。`offsite_no_source` の除外テストは通過。
- Android: `scripts/quiet-run ch45-red-android -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch45OffNoticeTest*"`
  - 3 tests 中 1 test が `ClassCastException` で失敗し、長期停止通知が未実装であることを確認。

### GREEN

- Windows: `scripts/quiet-run ch45-green-wu-2 -- cargo test -p ashiato-collector-windows --lib ch45_notice_` — 3 passed。
- Android: `scripts/quiet-run ch45-green-android -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch45OffNoticeTest*"` — BUILD SUCCESSFUL。

## 検証

- Windows lib 全体: 630 passed, 1 ignored。
- Android unit 全体: BUILD SUCCESSFUL。
- `scripts/verify-run 8.1`: PASS、3 tests。
- `scripts/verify-run 8.2`: PASS、3 tests。
- `scripts/verify-run 8.3`: PASS、CH39 Windows 23 tests、Android 23 tests。

## 変更ファイル

- `crates/collector-windows/src/server_alert_notice.rs`
- `collector-android/app/src/main/kotlin/dev/ashiato/collector/ServerAlertNotice.kt`
- `collector-android/app/src/main/kotlin/dev/ashiato/collector/ServerAlertNotifier.kt`
- `collector-android/app/src/test/kotlin/dev/ashiato/collector/Ch45OffNoticeTest.kt`
- `openspec/changes/ch45-backup-controls-web/evidence.jsonl`

## 自己レビュー

Scenario の印は仕様名と一致している。短期3種類は `parse` で通知対象外となるため、音の状態にも残らず、長期種類への変化時に初回通知として音が出る。無関係な server ファイルの整形差分は除去した。懸念なし。
