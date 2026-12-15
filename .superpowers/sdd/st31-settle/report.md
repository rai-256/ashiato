# ST31 settle

## 2026-12-16 settle R12/R21/R29/R50-R69（途中）

- 修正: restic の `--time` はローカル時刻の壁時計表記で渡し、proxy 環境変数を子プロセスから除去した。送信元は `run_to` が選んだ置き場から組み、既存保管庫の再利用、読めない送信元の失敗化、古い part の削除、Windows のドライブ照合も補正した。
- 修正: installer はサーバが書く receipt の形式を読めるようにし、鍵の置換・入力時に暗号化済み組を再帰的に検出し、昇格前に decrypt の相対パスを絶対化する。試験 rest-server は worktree/port ごとの作業場所、loopback 公開、都度の合言葉を使う。
- 試験: `scripts/quiet-run st31-settle-check4 -- cargo check -p ashiato-server -p ashiato-setup` rc=0（ログ: `.superpowers/sdd/logs/20261216-004908-st31-settle-check4.log`）。環境未読込の `st31_` 実行は `ASHIATO_TEST_RESTIC` 不在で失敗したため、PASS 証跡には用いていない。

## 2026-12-15 settle R26/R29/R31/R32/R43/R47

- R26: `spawn::command` が Windows の `\\` 区切りの設定済み実行ファイルを basename で照合するように直し、既存の Windows パスを含む `st31_spawn_` 3 本を走らせた。rc=0（3 passed）。
- R29: `BackupNotice.set_dir` の親を Sender の送信元に採用し、選んだ置き場の完全を既定の置き場で見失わないようにした。`st31_send_uses_the_directory_of_the_notified_set` を追加して実行し、rc=0（1 passed）。
- R31: 既存の上限・昼夜・再試行の試験に加え、既定の区切りを 2 GiB と固定する assert を追加した。送信元の選択も R29 の試験で経路として観測する。
- R32: `check-private.sh --self-test` に、CGNAT の範囲表記だけは通し、同じ行の実番地は止める 2 ケースを追加した。rc=0。
- R43: restic の子プロセスを起こす直前に毎回 private-network 検査をやり直すようにし、最初の検査結果を接続時まで再利用しない。`st31_spawn_` rc=0。
- R47: restic の版と OSV の Go module `github.com/restic/restic` を問い合わせ、公開版との差ではなく返された脆弱性 ID だけで失敗するようにした。`check-vulns.sh --self-test` を実行した。

## 2026-12-15 settle R27

- R27: `BackupNotice` が本番では常に `ClockDecision::Normal` と `previous_started_at: None` を受け、`clock_jumps` も ST30 の `backups/status.json` と異なる場所を読むことを再確認した。保持規則の `st31_retention_year_jump_keeps_crossing_only` は通るが、本番の予定実行から送信までを覆わない。時計が 1 年先へ進んだ回に境目をまたぐ写しが `prune` で中身ごと消える `loss: discarded` のため、修正・受容の選択を Q18 として `deep.md` と `deep-questions-r5.json` に積み、処置を `escalated` とした。`scripts/quiet-run st31-r27 -- cargo test -p ashiato-server st31_retention_year_jump_keeps_crossing_only` を実行した（rc=0）。

## 2026-12-15 settle R24–R49

- R24: restic 0.18.1 が受ける `%Y-%m-%d %H:%M:%S` に `--time` を直した。`cargo check -p ashiato-server -p ashiato-setup` rc=0。
- R25/R45: 使い捨て rest-server の環境ファイルで loopback の許可網を渡し、CI は `${TMPDIR:-/tmp}` から読むようにした。`tools/check-ports.sh --self-test` rc=0。
- R28/R34/R37: `Sender` を予定実行の生存期間に保持し、送信は backup lock を解放後 `spawn_blocking` で実行するようにした。再試行状態は次の見直しにも残る。`cargo check -p ashiato-server` rc=0。
- R30/R38/R44: `encrypt_key_missing` を `Sender::new` が上書きせず、送る物が無い成功時にも `sending` を消すようにした。`cargo check -p ashiato-server` rc=0。
- R33/R49: サービス起動時の `Sender::new` で前回の staging を消し、鍵引き継ぎが不正・失敗・タイムアウトなら平文 handoff を消すようにした。`cargo check -p ashiato-server -p ashiato-setup` rc=0。
- R35: 保持の候補を現在の組名に限らず全 `full` snapshot から選ぶようにした。`cargo check -p ashiato-server` rc=0。
- R36: 配布された restic の探索を `<install>/restic/restic.exe` に直した。`cargo check -p ashiato-server` rc=0。
- R39/R40/R41: repository-id の通信・認証失敗を `repo_missing` に畳まず、stderr と終了コードだけで restic の失敗を分類し、検証失敗を `verify_failed` として残すようにした。`cargo check -p ashiato-server` rc=0。
- R42: IPv6 リテラルと省略された標準 port を含む rest URL を私設網検査で正しく解くようにした。`cargo check -p ashiato-server` rc=0。
- R46: 暗号化された拠点内組が残る間は `offsite-key new --replace` を拒むようにした。`cargo check -p ashiato-setup` rc=0。
- R48: main と verify の rest-server port を専用の 18887 / 18888 に分離し、自己検査に加えた。`tools/check-ports.sh --self-test` rc=0。

- R1: `BackupConfig` から `SenderConfig` を組み、確かめ済みの組を完了した予定の仕事が `BackupNotice` を渡すようにした。`cargo check -p ashiato-server` rc=0。
- R2: 送信前の私設網判定と保管庫控え照合を実装したが、指摘の `loss: exported` は A のため処置を escalated とした。
- R3: 設定を文字列で保存する修正を入れたが、指摘の `loss: uncaptured` は A のため処置を escalated とした。
- R4: 最上位 `manifest.json` を復号し、`encryption.json` だけを除外した。`cargo check -p ashiato-setup` rc=0。
- R5: allowlist 外の実行ファイルを拒否し、`curl` を拒む試験を追加した。`cargo check -p ashiato-server` rc=0。
- R6: `check-offsite.sh` の子プロセス検査に `crates/offsite-key` を含め、restic は `spawn::ChildCommand` を返すようにした。`tools/check-offsite.sh --self-test` と本番走行は rc=0。
- R7: rest-server を使うテストの環境変数が無い場合は明示的に失敗させ、repository 名をテストごとに一意にした。`cargo test -p ashiato-server st31_restic_` は 3 passed。
- R13/R17: 暗号化した DB の staging を Drop cleanup で全早期終了時に消し、次の回の開始時にも前回の残りを消すようにした。`cargo check -p ashiato-server -p ashiato-setup` rc=0。
- R19: 復号出力から `encryption.json` を除き、暗号化済みの最上位 `manifest.json` を復号する試験で確認した。`cargo test -p ashiato-setup st31_decrypt_` は 2 passed。
- R8〜R10/R12/R14〜R23: 現在の修正と既存の直後の fix commit を対応 Task に記録した。R11 は Windows CI をどの完了証跡にするかという premise のため、`deep-questions-r4.json` と `docs/briefs/ST31-deep-r4.html` に Q17 を積み、処置を escalated とした。

## 2026-12-16 settle R52/R70/R71/R72

- R52/R71: Unix 専用の ST30 配線試験の import と補助関数を `cfg(unix)` に閉じ、restic のテストモジュールの lint を解消した。`scripts/quiet-run st31-settle-clippy-win -- cargo clippy -p ashiato-server -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` は rc=0（ログ: `.superpowers/sdd/logs/20261216-010043-st31-settle-clippy-win.log`）。
- R70: 未検証の通知は Sender の `sets_dir` を差し替えないようにし、`st31_send_unverified_notice_does_not_replace_the_sets_directory` を追加した。
- R72: 鍵の入力・置換時に、設定済みの `ASHIATO_BACKUP_CHOSEN_DIR` から導く組の置き場も再帰的に調べるようにした。
- R12: installer 側にも固定鍵の HKDF 指紋（`28f0d853` / `e8822aff`）を固定する試験を追加した。`cargo test -p ashiato-setup st31_installer_local_key_derivation_is_fixed` は rc=0。

## 2026-12-16 settle（re-review 2 の NOT ADDRESSED: R8/R9/R10/R12/R31/R52 と、R70 の成果物）

commit `3827daa00`。rest-server は `tools/st31-offsite-env.sh up`（port 19462）、DB は `.env`。

- R8: `encryption_tests.rs` に `mod flow`（`cfg(unix)`）を足した。`st30_tests::run::Site` に `ASHIATO_BACKUP_ENCRYPT=true` と鍵を置き、`BackupConfig::from_values` → `run_once` の本番の流れで組を取る 12 本（`st31_local_enc_flow_*`）。Scenario の印 12 個を部品の試験からこちらへ移した（部品の試験は印なしの下支えとして残す）。見るもの: 組の全ファイルに印の文字列・原本の先頭 64 バイト・DB の目録の平文が無い、`encryption.json` の指紋 `e8822aff`、目録が JSON として読めず鍵で解ける、一時の場所が空、別の鍵では解けず出力を作らない、毎週の完全の原本が同じ inode、壊した前の原本は別の inode で解くと元の SHA-256、暗号化した完全の上に増分 2 つ（`--incremental=` と依る組）、入れる前の平文の組 3 つの SHA-256 が変わらない、切った後も暗号化した組が残り次の組は印なし、鍵が無い回は選んだ置き場でなく既定の置き場に平文で取り `encrypt_key_missing`。
  - 流れの試験で見つけた不具合 2 つを直した: (1) `state/backups` がまだ無い最初の回は、`staging` を作れず暗号化した回が必ず `DbCopyFailed` になった（`run.rs` の回の始めで親を作る）。(2) 暗号化を切った回は鍵を読まず、Scenario「暗号化した完全に依る平文の増分も組み直せる」に反して完全を取っていた（`BackupConfig.local_read_key` を足し、走査・鎖・親の目録を解くのに使う。解いた親の目録は組の中でなく `state/backups/staging/<組>/parent` に置き、回の終わりに消す。書く組は暗号化しない）。
  - 壊して走らせた（作業ツリーで一時に変え、戻した）: `run.rs:270` を `false && …` にすると `st31_local_enc_flow_` の 10 本が落ちた（`20261216-082404-st31-s3-mutA.log`）。目録を平文で書く（`run.rs:2252` を `write_private`）と 6 本が落ちた（`20261216-082630-st31-s3-mutB.log`。`encrypted_round_has_no_plaintext` は目録が JSON として読めて落ちた）。
- R9: sender の試験に、本物の restic の前に置いて引数を記録する包み（`restic-logged`。`spawn` が許す接頭辞）を足し、rest-server で起こす 4 本に印を移した。
  - `st31_send_resume_does_not_send_a_finished_part_again`: 区切り 0 を保管庫に置いてから送ると、`kind=db-0` の `backup` が 1 回も起きず、`kind=media-1` と全体が 1 回ずつ。
  - `st31_send_snapshots_carry_the_database_major_version`: 3 つの `backup` がどれも `--tag pg=17`、全体のスナップショットのタグに `pg=17`。
  - `st31_send_abandoned_parts_are_removed_when_the_next_set_is_complete`: 前の組（seq=1）の区切りを置いてから seq=2 を送ると外れる。
  - `st31_send_encrypted_local_set_round_trips_and_deduplicates`: 暗号化した組 2 つ（同じ 512 KiB の擬似乱数、拠点内の暗号文は別）を送ると 2 回目の `stats --mode raw-data` の増えが 64 KiB 未満で、2 回目の全体を `restore` すると元の中身、`encryption.json` は無い。
  - この試験で見つけた不具合 2 つを直した: (1) `materialize` が下の階層（`db/`・`media/`）で印を探し直し、**拠点内の暗号文のまま拠点外へ送っていた**（直す前は 541659 → 1071250 バイトで重複の除去が効かず、戻した中身が元と違った）。印は組の根で 1 回だけ読み、下へ渡すようにした。(2) 全体が確定した後も**その組の区切りのスナップショットが残っていた**（前の組の区切りしか外していなかった）。`finished_part_snapshot_ids` でこの組の区切りも外す。
- R10: 値を固定した。`st31_send_retry_interval_is_not_a_part_limit` は試し直しが失敗の 3600 秒後で、その前の知らせでは送りにいかないこと。`st31_send_day_has_upload_limit` は 23:59 が昼、`st31_send_night_has_no_upload_limit` は 0:00 と 7:59 が夜。`st31_retention_check_and_prune_use_the_fixed_arguments` は restic の呼び出しの記録で `check --read-data-subset 3/12`（2026-12-12 は ISO 週 50）と `prune --max-unused 0` を見て、消した写しの中身が減ることも見る。`st31_retention_crossing_snapshot_stays_the_stopped_days_then_goes` は P=2025-11-10・J=2025-11-20 で延ばす日数 9、またがない 2024-11-05 は J で外れ、2024-11-12 は 2025-11-21 まで残り 2025-11-22 に外れる。
  - 値を変えて走らせた（作業ツリーで一時に変え、戻した）: 試し直し 2 時間・昼の終わり 23 時・区切り 1 GiB・`/12`→`/6`・暗号化の分岐を同時に変えると、`retry_interval`・`day_has_upload_limit`・`part_plan_is_bounded`・`check_and_prune`（`3/6`）ほかが落ちた（mutA）。`/6` が check の段で先に落ちて他を隠すので、`/12` を戻して `--max-unused 5%` と「− 0」だけにすると、`check_and_prune`（prune の行が無い）と `crossing_snapshot`（延ばす日数が 10）が落ちた（mutB）。
- R12: age の受け手と秘密の文字列を、Rust とは別に Python（`hmac` で HKDF-SHA256、`cryptography` で X25519、bech32 は手で）計算した。受け手は `age1x3nckud4en0qsxx33k02wap7upj960dqz0f54kqsn889ez3xfezq7fhefa`、秘密の文字列の SHA-256 の先頭は `dc0c39392ac1c636`。server の `st31_local_enc_full_has_stable_key` と installer の `st31_installer_local_key_derivation_is_fixed` の両方に、指紋 2 つと合わせて固定した（秘密そのものは書かない）。両方 ok。
- R31: 上の R8・R9・R10・R12 のとおり、試験そのものを足し、値・経路を変えると落ちることを確かめた。
- R52: 前回の `cfg(unix)` に加え、Linux の clippy に残っていた `offsite/key.rs:91・104`（`_state_dir`）と `st31_offsite_tests.rs` の `unwrap()` 4 か所（`must` に替えた）を直した。
  - `cargo clippy --workspace --all-targets -- -D warnings`（ci.yml:158 の形）: error 0（`20261216-083028-st31-s3-clippy3.log`）
  - `cargo clippy -p ashiato-server -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings`（13.1。3.1 の `-p ashiato-server` を含む）: error 0（`20261216-082234-st31-s3-clippywin.log`）
  - `cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings`（11.1）: error 0（`20261216-082256-st31-s3-clippywin-ws.log`）
- R70: `BackupNotice.set_dir` を `Option<PathBuf>` にし、`backup/mod.rs` は取れなかった回に `None` を渡す（置き場のフォルダを組のフォルダとして名乗らない）。`st31_send_unverified_notice_does_not_replace_the_sets_directory` は、確かめの通らない組の知らせと `None` の知らせのどちらでも送り元が変わらないことを見る。
- 全体: `cargo test -p ashiato-server st31_`（124 passed）・`cargo test -p ashiato-setup st31_`（23 passed）・`cargo test -p ashiato-server st30_`（255 passed）。rc=0（`20261216-082735-st31-s3-all.log`）。`cargo fmt --check` ok。spec の Scenario 131 個はどれも印を持つ。

## settle（re-review 3 の後）

- R73: `run_to` の回の始めの staging 掃除を、鍵の有無に依らず走らせるようにした（`crates/server/src/backup/run.rs`）。残っている `state/backups/staging` はどの回でも消し、作り直すのは `local_read_key` がある回だけ。消せなければ今までどおり `DbCopyFailed`。
  - 試験 `st31_local_enc_flow_missing_key_round_clears_stale_staging`（`backup/encryption_tests.rs`）: 鍵を置かずに `staging/old-set/db/base.tar`（印の平文）を置き、暗号化を入れた設定で 1 回取ると、staging が空で `old-set` が無い。
  - 直す前の `run.rs` で走らせると `assertion failed: staging_is_empty(&site)` で FAILED（`.superpowers/sdd/logs/20261216-083452-red.log`）。直した後は `cargo test -p ashiato-server backup::` が 104 passed（`20261216-083540-green.log`）。`cargo clippy -p ashiato-server --all-targets` は警告 0、`cargo fmt --check` ok。
