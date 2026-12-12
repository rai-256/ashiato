# Task 7 実装報告

## 実装

- PC runtime に `ServerAlertPoller` の差し替え口を追加し、時計の測定契機で端末識別子つきの問い合わせを 1 回行うよう配線した。測り直し・送り先が閉じた状態では問い合わせない。
- `attach_notices` と Windows の本番組み立てに `HttpServerAlertQuery` を接続した。
- PC の見張りにサーバ異常の問い合わせを追加し、収集アプリの途切れ問い合わせの結果に依存せず、同じ `server-alert-notice.json` と `decide` を使うようにした。
- CH35 の見張り試験に、サーバ異常一覧を問い合わせない条件の確認を追加した。

## TDD Evidence

- RED: `scripts/quiet-run ch39-red -- cargo test -p ashiato-collector-windows --lib ch39_pc_poll_`。`set_server_alert_poller` が未実装でコンパイル失敗した。
- GREEN: `scripts/verify-run 7.1` が PASS（`ch39_pc_poll_` 4/4）。`scripts/verify-run 7.2` が PASS（`ch39_watch_` 3/3、`ch35_watch_run_` 19/19）。

## 検証

- `scripts/quiet-run collector-windows-full -- cargo test -p ashiato-collector-windows --lib`: 621 passed, 0 failed, 1 ignored。
- `scripts/verify-run 7.1`: PASS。
- `scripts/verify-run 7.2`: PASS。
- 現行木で再実行した `scripts/verify-run 7.1`: PASS（4本）。
- 現行木で再実行した `scripts/verify-run 7.2`: PASS（`ch39_watch_` 3本、`ch35_watch_run_` 19本）。
- 現行木で再実行した `scripts/verify-run 7.3`: `ch35_` の個別テストは 77 passed だが、指定下限 90 本に届かず FAIL。`st56_` は 68 passed で PASS。これは本 Task の実装コードの失敗ではなく、既存の `ch35_` テスト本数と検証下限の不整合。
- `scripts/check_scenarios.py .` は Task 7 範囲外の携帯・画面 Scenario を含む未担保 16 件で FAIL。

## 変更ファイル

- `crates/collector-windows/src/runtime.rs`
- `crates/collector-windows/src/watch.rs`
- `crates/collector-windows/src/main.rs`
- `openspec/changes/ch39-notify-server-anomalies/evidence.jsonl`

## Self-review

- 通知失敗時は既存 `server_alert_notice::apply_decision` の `server_alert_notice_skipped` ログ経路を通り、poller の失敗で収集処理を止めないことを確認した。
- Task の本番配線とテスト配線の両方で問い合わせ口を渡している。
- 7.3 の指定本数不足は未解決の懸念として残る。

## Fix report（review 1 の F1〜F5）

- F1: CH35 の停止中試験を `run_once` の実入口で実行し、途切れとサーバ異常一覧がともに `pc-watch-01` へ 1 回送られることを固定した。
- F2/F5: 通知失敗試験に Scenario の印を追加し、スレッド間ログ捕捉で `server_alert_notice_skipped` を確認するとともに、記録と生存信号の送信継続を `/ingest`・`/heartbeat` の受信で確認した。
- F3: 未送信記録を残した送り先確認待ちへ再読み込みし、切替後のサーバ異常一覧問い合わせが 0 件であることを確認した。
- F4: 同じ一時 state_dir で見張りの `run_once` と収集アプリの `ServerAlertPoller.poll` を順に通し、2 回目が同じ内容を音なしで差し替えることを確認した。

### Fix verification

- `scripts/quiet-run task7-pc-final -- cargo test -p ashiato-collector-windows --lib ch39_pc_poll_`: 4 passed, 0 failed。
- `scripts/quiet-run task7-watch-final -- cargo test -p ashiato-collector-windows --lib ch39_watch_`: 3 passed, 0 failed。
- `scripts/verify-run 7.1`: PASS（4 tests）。
- `scripts/verify-run 7.2`: PASS（`ch39_watch_` 3 tests、`ch35_watch_run_` 19 tests）。
- `scripts/quiet-run collector-windows-full-fix -- cargo test -p ashiato-collector-windows --lib`: 621 passed, 0 failed, 1 ignored。

## Fix report（review 1 F3）

- 確認待ちの状態で `destination_enabled == false` になっていることを明示し、`poll_server_alerts` の問い合わせ口を直接進めても問い合わせが 0 件であることを追加検証した。これにより、`poll_server_alerts` 内の送り先ガードを外すと試験が失敗する。

### TDD Evidence

- RED（ガードの変異検証）: `scripts/quiet-run task7-f3-red -- cargo test -p ashiato-collector-windows --lib ch39_pc_poll_does_not_query_while_destination_confirmation_is_pending`。`poll_server_alerts` の `destination_enabled` ガードを一時的に外すと、問い合わせが `left: 1` になり、期待値 0 で失敗した（rc=101）。確認後、ガードを復元した。
- GREEN: `scripts/quiet-run task7-f3-green -- cargo test -p ashiato-collector-windows --lib ch39_pc_poll_does_not_query_while_destination_confirmation_is_pending`。1 passed, 0 failed。

### Fix verification

- `scripts/verify-run 7.1`: PASS（`ch39_pc_poll_` 4本）。
- `scripts/quiet-run task7-full-after-f3 -- cargo test -p ashiato-collector-windows --lib`: 621 passed, 0 failed, 1 ignored。
