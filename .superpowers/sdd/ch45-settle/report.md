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
