# CH45 settle — 2026-12-22

- R1: 作成時の ACE に継承印を付け、読み返しは既定側の保護印を要求しないようにした。
- R2/R5/R7: 実ブラウザ試験を補い、今すぐ操作は JSON を送るようにした。
- R8-R10/R13-R15/R17/R18: 設定の再読込、送信ロック、保持だけの判定、選択済み表示、Windows のパス構築・dev の sets 名、Windows 台本、ログイン確認 permit を修正した。
- R12: repository 以外の retained 行を削除できないようにした。

検証:

- `cd web && npx tsc --noEmit` — PASS
- `tools/release/backup-install.sh --self-test` — PASS
- `cargo test -p ashiato-server ch45_place_` — この sandbox では Rust の再コンパイル開始後に実行枠が切れ、完了結果を取得できなかった。

## 診断の席（doctor CH45、2026-12-22 04:00）が残り 5 件を処置

- R3（壊れた controls.json から画面で戻れない）: 表示（GET）は 500 にせず既定の値と `controls_unreadable: true` を返し、壊れたファイルは書かない。拠点内・拠点外の保存は、壊れた中身を `controls.json.broken-<時刻>` に写して残してから、画面の値で書き直す。画面に「読めない・保存し直すと表示の値で書き直す」の 1 行。試験: `ch45_settings_unreadable_controls_are_rewritten_from_the_screen`・vitest 2 本。API 契約を作り直した。
- R4（拠点外の保持の試験が 4 回に 1 回落ちる）: 原因は試験の隔離。予定の仕事は見直しのたびに `ASHIATO_SETTINGS_PATH` の設定を読み直して組み直す。画面の設定の試験が並んでこの環境を書き換えると、拠点外の試験の予定の仕事が別の試験の server.json で組み直され、別の予定と入切・状態の置き場を見て保持だけの回（と、`ch45_offsite_disabled_full_is_not_sent` の完全）を取りこぼした。`Wired` が環境の錠を持ち、試験の間は `ASHIATO_SETTINGS_PATH` を空にする。同じ形で `backup::now` の試験も（R8 の直しで設定を読み直すようになった）錠を持つ。
- R6: 前の置き場の行を「片付けた」で外す求めは 404（settle の R12 の直しと同じ所）。それまで 200 を期待していた `ch45_place_http_scenarios_use_drive_and_acl_hooks` を、404 と一覧に残ることを見る形に直した。
- R11: `controls.json` を読んで書き直す 4 つの経路（表示・拠点内・拠点外・片付け）を 1 つの錠で通し、錠の中で読み直す。書きかけの名前は書くたびに変え、失敗したら消す。試験: `ch45_settings_controls_updates_wait_for_each_other`・`ch45_controls_concurrent_writes_do_not_share_a_temporary_file`。
- R16: ドライブの一覧・置き場の選択・前の置き場を数える表示を、worker の外（spawn_blocking）で走らせる。設定を変えたログは求めを受けた側で、保存できた回だけ出す。

検証:
- `cargo test -p ashiato-server ch45_`（rest-server つき）: 159 passed を 3 回続けて（R4 の 2 本を含む）
- `cargo clippy -p ashiato-server --all-targets --target x86_64-pc-windows-gnu -- -D warnings`: rc=0
- `tools/check-openapi.sh`: rc=0
- `web`: `tsc --noEmit` OK、`vitest run src/__tests__/backup-panel.test.tsx` 17 passed

## settle 2（R2・R10・R19）

- R2: `taking` を返す本物の画面で、状態 1 行目の「・取っています」を e2e が確認するようにした。
- R10: sender を作れない状態では、拠点内が入っている予定を保持だけの回で早期終了しないようにした。`ch45_schedule_without_sender_does_not_block_local_backup_with_retention_only` を追加した。
- R19: 「片付けた」は、画面が表示した repository を query で照合して削除する。GET 後に別の repository が先頭へ入っても、元の repository だけが消える試験を追加した。D9 に照らし、これは実データも保管先設定も削らないため、web login だけを要件どおり維持した。

検証:

- `cargo fmt` / `git diff --check` — PASS
- `cd web && npx tsc --noEmit` — PASS
- `scripts/quiet-run ch45-settle-rust -- cargo test -p ashiato-server ch45_` — この実行環境では 30 秒後に結果を返さずプロセスも継続しなかったため、完了結果を取得できなかった（ログ: `.superpowers/sdd/logs/20261222-041747-ch45-settle-rust.log`）。

## settle 3（R20・R21）

- R20/R21: `DELETE /backup/leftovers/repos/{index}` は、URL で元の保管庫を照合して別行を外さないまま、指定された表示番号が `controls.retained` の範囲外なら 404 にするようにした。これにより、存在しない番号と URL だけで片付けることはできず、パスの番号も API 契約どおり検証される。

検証:

- `scripts/quiet-run ch45-r20-r21 -- cargo test -p ashiato-server ch45_scenario_clearing_repository_requires_web_login` — PASS（1 passed）
- `scripts/quiet-run ch45-r19-regression -- cargo test -p ashiato-server ch45_scenario_changed_destination_lists_old_repository_until_cleared` — PASS（1 passed）
- `git diff --check` — PASS
