# CH45 settle fix report

## R22–R29

- `run_to_with_origin` が組を作る時点で `origin` を目録へ渡すようにし、暗号化済みの目録を平文で再書込みしない形にした（R22）。
- PC・Android の通知判定を種類に対応する領域で絞り、`offsite_off_long` は `offsite` 領域から通知するようにした（R23）。
- ドライブ一覧、状態、異常判定は設定ファイルを読み直した `BackupConfig` を使うようにした（R24、R27）。
- 残存コピーの検出は一覧を更新した後に控えを現在値へ揃え、URL の控えが無い場合は保管庫 receipt も読む（R25）。
- 今すぐの回は進行状態を開始・終了し、更新印が消えるまで同じ保守ロックの下で待ってから種類を決める（R26、R29）。
- `now.rs` の印が担保する Scenario を確認した。Scenario 検査では印を外すと担保なしになるため、印は維持した（R28 は次の re-review で統合試験の十分性を判定する）。

## R30

- `controls.json` の rename 後に親ディレクトリを同期し、利用者向け文書の「拠点外だけを切った場合」の今すぐ操作と 7 日後の通知の説明を実装と揃えた。

## 実行した検証

- `cargo test -p ashiato-server --lib ch45_now_` — rc=0、20 passed。
- `cargo test -p ashiato-server --lib ch45_controls_` — rc=0、5 passed。
- `cargo test -p ashiato-collector-windows --lib ch45_notice_` — rc=0、3 passed。
- Android の `*Ch45OffNoticeTest*` は Gradle のコンパイル完了まで進んだが、この sandbox の実行枠がテスト完了前に切れた。ログ: `.superpowers/sdd/logs/20261222-045525-ch45-settle-android.log`。

## R27–R37（re-review 4 の再処置）

- 設定を読み直した後の `no_key` 判定と状態のサイズキャッシュを、起動時の設定ではなく現在の設定と共有キャッシュに揃えた（R27, R33）。
- ドライブの選択済み表示と「状態の置き場と同じドライブ」の表示を別の基準で渡し、選んだ E: に誤って `same_drive` が付かないようにした（R32）。
- 更新印を待つ間は保守ロックを保持せず、取得後に印を再確認するようにした。保持だけの回は取得中表示を立てない（R30, R35）。
- OpenAPI の今すぐ操作の応答を実装と一致させ、通知本文の到達不能分岐を安全な文言へ替え、clippy の警告を解消した（R30, R31）。
- 送り先が無いとき receipt から残存コピーを再作成しないようにし、送り手を作れないが送り先設定はある経路を試験した（R36, R37）。

## 実行した検証（re-review 4）

- `cargo clippy -p ashiato-server --lib -- -D warnings` — rc=0。
- `cargo test -p ashiato-server --lib backup::now::tests::ch45_now_` — rc=0、19 passed。
- `cargo test -p ashiato-server --lib backup::tests::ch45_schedule_without_sender_does_not_block_local_backup_with_retention_only` — rc=0、1 passed。
- `cargo test -p ashiato-collector-windows --lib ch45_notice_` — rc=0、3 passed。
- `cargo test -p ashiato-server --lib ch45_` — rc=1。ST31 rest-server が未起動の 9 本と既存の環境依存 2 本が失敗（ログ: `.superpowers/sdd/logs/20261222-050601-ch45-settle-server.log`）。
