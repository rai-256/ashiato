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

## settle（final review の R74〜R85）

rest-server は `tools/st31-offsite-env.sh up`（`$TMPDIR/st31-offsite.env`）、DB は `.env`。ログは `.superpowers/sdd/logs/`。

- R74: 環境ファイルを、読む側（ci.yml の rust の job・tasks.md の検証・`--self-test`）と同じ `$TMPDIR/st31-offsite.env` に戻した。R68 の衝突は、名前でなく守りで防ぐ: `up` は同じ `$TMPDIR` に別の port の環境があれば上書きせずに断り、`down` は自分の port の環境しか消さない。置き場（work_root・container）は port ごとのまま。`env-path` の口を足した。`--self-test` の合言葉は `up`（子）が書いた環境から読む（親の乱数とぶつけない）。自己試験に「別の port の up は断られ、別の port の down は環境と置き場を消さない」を足した。`tools/st31-offsite-env.sh --self-test` rc=0（`20261216-091551-envself.log`）。
- R75: restic を足す処理を `tools/release/build.sh` の `server-windows` の stage（`archive_directory` の前。`bundle_restic`）へ移し、番号付きの release と nightly（`build.sh server-windows` を直に呼ぶ）の zip にも入るようにした。`package.sh` の `add_windows_restic` は消した。版は `restic.lock` から読む（R85 の 7 行目）。`check-artifacts.sh` の `check_windows_contents` は `restic/restic.exe` と許諾の `== restic` を見て、無い zip を落とす自己試験を足した。`check-vulns.py` の番号の検査は `== restic` を版の無い見出しとして飛ばす（restic の版は `check_restic_vulnerabilities` が見る）。偽の配布物（`check-artifacts.sh` の `win_fixture`・`draft.sh` の `fake_windows_tree`）にも restic を置いた。
  - `tools/release/build.sh --self-test-restic` rc=0（偽の restic の zip を lock の指紋で取って置く。指紋を壊すと落ちる）、`tools/release/package.sh --self-test` rc=0、`draft.sh`・`publish-nightly.sh`・`number.sh`・`label.sh` の `--self-test` rc=0。`check-artifacts.sh --self-test`（本物の組み立てを含む）は手元で走らせていない（CI の package-artifacts が走らせる）。
- R76・R82（D25（仮））: `offsite-key new --replace` は暗号化した組が残っていても断らない（spec distribution の「前の紙の鍵で 30 日解ける」のとおり）。`enter` は鍵があっても断らず、`offsite\key.json` があれば同じ指紋の鍵だけ、無ければ拠点内の暗号化した組の指紋のどれかと合う紙だけを受ける（`offsite::enter_allowed`）。サーバ側は、今の鍵と違う指紋の組を、鍵が無い回と同じく印の欄だけで数える組（`metadata_only`）にした（`run.rs` の `other_key_set`）。これで R46 の「替えると組が `unreadable` に落ち、保持で消えない」が起きず、30 日で消え、鎖の親にも送る組にもならない。design に D25（仮）、`provisional.py add … --id D25 --source review/code.md#R82`。
  - `st31_local_enc_flow_replaced_key_keeps_counting_old_sets`（本番の流れ `run_once`）: 鍵 A で完全と増分 → 鍵 B に替える → 次の回は完全で指紋が B、前の 2 組は `unreadable` でなく `metadata_only`、前の紙で目録が解ける、32 回取ると前の 2 組が消える。`other_key_set` を `false &&` にすると `scan.unreadable` の assert で落ちた（`20261216-*-t82red.log`）。
  - installer: `st31_key_enter_accepts_the_same_key_while_encrypted_sets_remain`・`st31_key_enter_rejects_a_key_that_does_not_match`・`st31_key_enter_finds_nested_encrypted_set_fingerprints`。`cargo test -p ashiato-setup st31_` 25 passed。
- R77: `Sender` に予定の仕事の時計の今を渡す（`receive_at`）。失敗の時刻と試し直しの時刻（`RETRY_WAIT` = 1 時間）はその今で数える。予定の仕事は見直しのたびに `retry_offsite` で `retry_due(now)` を見て、過ぎていれば `retry_if_due` で最も新しい完全を送りにいく（次の完全の知らせを待たない。送っている最中は `try_lock` で飛ばす）。
  - `st31_wiring_failed_send_is_retried_after_an_hour_without_a_new_full`（予定の仕事 `watch` から通す）: 旗がある間 `connection refused` を返す restic の包みで 2:00 の完全の送りを `unreachable` で落とし、旗を消す。失敗の 59 分後の見直しでは restic を起こさず、61 分後の見直しで送り、最後に送れた組が 12-03 になる。`self.retry_offsite();` を外すと「試し直しの送り が来ない」で落ちた（`20261216-093402-red-77-78.log`）。
- R78: 送りの `backup` が終了コード 3（`source_unreadable`）を返したら、その組の区切りと全体のスナップショットを外して prune し（`retention::remove_unreadable_set`。確かめの失敗と同じ処理を共有）、失敗として返す（状態は `source_unreadable`、最後に送れた組は変えない）。
  - `st31_send_unreadable_backup_removes_the_set_and_is_not_counted`: 本物の restic で送ったうえで `backup` だけ 3 を返す包み。`set=<組>` のスナップショットが残らず、`last_sent` 無し、失敗の種類 `source_unreadable`。外す処理を消すと落ちた（同じ red-77-78 のログ）。
- R79: `serial_return`・`inferred_return` の先の日付・`future_snapshot` の判定を、今の組の `set=` でなく保管庫の全部の全体の写し（`is_full`）で見るようにした。通し番号の逆転は「今の組より小さい番号が後の時刻にある」に限る（入れ直しで番号が数え直された古い写しどうしの逆転を毎回の戻りと読まない。全部の組で並べたら `st31_wiring_clock_ahead_full_round_keeps_the_crossing_snapshots` が落ちたので、そう絞った）。D23 の 1（拠点内に残る組の通し番号の並び）を `retention::reduce_local_returns` として足し、送る回に `Sender::local_sets` から渡す。印 `local:<置き場>:<番号>` で 2 回減らさず、J の時点の最後の通し番号より後の組だけを当てる。保管庫の写しから見つけた戻り（D23 の 2）は、まだ減らした戻りの無い件にだけ当てる（`reduce_unreduced_jumps`）。
  - 本番の形（組ごとに名前が違う）の試験 `st31_retention_serial_return_across_sets_is_recorded`・`…_future_return_across_sets_is_distinguishable`・`…_future_snapshot_across_sets_is_kept`（`future_snapshot` の状態も見る）に Scenario の印を移した。`st31_retention_local_sets_find_the_return`・`…_before_the_jump_are_not_applied`・`…_local_return_is_not_counted_again_from_the_repository`・`…_renumbered_old_snapshots_are_not_a_return` を足した。`is_full` を今の組に絞ると across_sets の 3 本ほか 7 本が落ち（`20261216-*-ret-red.log`）、D23 の 2 を全部の件に当てると `local_return_is_not_counted_again` が落ちた（`*-ret-red2.log`）。
- R80: restic を `output_until_stopped` で起こし、50ms ごとに終わりとサーバの停止の知らせ（`service::stop_signal`）を見て、知らせが来たら子を kill して `Interrupted` で返す（4 つの起こし口すべて）。`Sender::new` の失敗は warn のログと、保管先と鍵がそろっていれば状態の `failing`（`send_failed`）に残す（`status::record_start_failure`）。送り手の錠が毒されても `lock_sender` で中身を取り出して続ける（warn を残す）。
  - `st31_restic_child_is_killed_when_the_server_stops`: `sleep 30` する restic の包みが、知らせの後 10 秒以内に `Interrupted` で返る。知らせが無ければ stdout と stderr を返す。
  - 子プロセスの検査 `tools/check-offsite.sh` は、HEAD の時点で sender.rs の試験（`std::process::Command::new`）が理由で rc=1 だった（2.2 の検証が落ちる）。試験も `spawn::command` から起こすように直し、rc=0。
- R81: 送る前の私設網の確かめを `target::ensure_private` にまとめ、名前解決の失敗（URL の形でない io の誤り）は `unreachable`、URL の形が読めないものは `send_failed` に写す。restic の起こし口と `send_set` の両方が使う。`st31_target_unresolvable_name_is_unreachable`。
- R85（Minor）:
  - `backup_with_options` が `-r`・`--cache-dir`・`--json` を重ねて付けていたのを消した
  - `send_set` は私設網の確かめを、組を解く前にした
  - `enough_staging_space` に区切りを `.part-N` へ写す分（`part_bytes` と組の大きさの小さい方）を足した
  - `clock_behind`: 1 つ前に取りにいった回の知らせと、控えの「その前に送れた組の時刻」（`last_sent_at`）の、どちらより前でも戻った回にした（spec の文のとおり）。`st31_retention_older_than_the_last_sent_set_is_clock_behind`。前の式に戻すと落ちた（`*-behind-red.log`）
  - `offsite_key_command` は `restart_server` が失敗したら引き継ぎのファイルを消してから返す
  - `check-vulns.sh` の restic の検査は、例外の表（`osv-scanner.toml`）に期限内の行がある勧告を除く（表の規則は `check-vulns.py` の `exceptions` をそのまま使う）。`--restic-only` の口を足し、自己試験に「表にある勧告は通る・表に無い勧告は落ちる」を足した。`tools/check-vulns.sh --self-test` rc=0
  - `package.sh` の版の直書きは R75 で消えた（`build.sh` が lock から読む）
  - 直さない: `stats --mode raw-data` の `total_size`。restic の CLI に保管庫のファイルの大きさの和を返す口は無く、差はパックの頭と索引（blob ごとに数十バイト）で、月の費用（0 円が既定）の見込みに効く桁ではない。spec の「rest-server の置き場での大きさ」の近似として残す
- R83・R84: A として本人へ返した（`処置: escalated`）。deep.md 第 6 回 Q19（`(未回答)`）・`deep-questions-r6.json`・`docs/briefs/ST31-deep-r6.html`。動画の原本と台帳で送る組の見込みが 1 年目 約 40 GB から約 100〜120 GB になり、Q13 の代償（C: に組の全部を解く）の大きさが変わること、今の作りは暗号化を切っているときも組の全部を C: に写していること（spec が求めるのは暗号化中だけ）、台帳は DB の物理の写しから外せず料金 0 円なので載せる前提であること、を問いにした。
- 全体: `cargo test -p ashiato-server st31_`（138 passed）・`cargo test -p ashiato-setup st31_`（25 passed）・`cargo test -p ashiato-server st30_`（255 passed）・`cargo test -p ashiato-server backup::`（105 passed）（`20261216-094649-all31b.log`）。`cargo clippy --workspace --all-targets -- -D warnings`・Windows 向けの同じもの・`cargo fmt --all --check` rc=0（`20261216-095217-clip2.log`）。`python3 scripts/check_scenarios.py . st31-offsite-encrypted-copy` OK、`tools/check-shared-appends.sh` OK、`python3 scripts/review_triage.py . st31-offsite-encrypted-copy --no-verdict` rc=0。

## settle（code-verify 5 回目の R86〜R88・/code-review の R89〜R94）

rest-server は `tools/st31-offsite-env.sh up`（`$TMPDIR/st31-offsite.env`）、DB は `.env`。ログは `.superpowers/sdd/logs/`。各 R の「壊すと落ちる」は、直しをその所だけ元に戻して試験 1 本を走らせた結果（`20261216-red-<R>.log`。戻した後は作業ツリーを元に戻した）。

- R86（直に送る組が送っている途中で消える）: `sender.rs` に `gone_while_sending` を足した。区切りと全体の `backup` の後に、送った元（直に送る組は組のフォルダ、暗号化した組は一時の写し）の `manifest.json` がまだあるかを見る。ST30 の `delete_sets` は目録を先に外すので、送り終えた後に目録があれば読んでいる間は消えていない。無ければ、その送りの写し（同じ `set=` と、区切りなら `kind=…-N`、全体なら `full` の印を持つもの）だけを forget する（確定した区切りは消さない。新しい完全が確定したときに `finished_part_snapshot_ids` が外す）。組そのものが消えていれば `send_latest_available` で最も新しい完全へ移る（`source_unreadable` にしない）。
  - `st31_send_direct_set_removed_before_the_full_moves_to_the_newest_full`（全体の `backup` の直前に ST30 の順で組を消し、新しい完全を置く包み。restic は 0 で返す）と `st31_send_direct_set_removed_while_reading_a_part_moves_to_the_newest_full`（区切り 1 の `backup` の後に消して 3 で返す包み）。どちらも、結果 `Ok`・状態 `ok`・`last_sent` が新しい組・`last_failure` 無し・前の組の写しが保管庫に無い・`snapshots` 1 を見る。Scenario「送っている組が拠点内の保持で消えたら、最も新しい完全を送る」の印をこの 2 本へ移した（`st31_send_does_not_hold_local_backup_lock` からは外した）。
  - 壊す: 目録の確かめを外す（いつも `Gone::No`）と 2 本とも落ちた（`red-R86.log`）。
- R87（ST30 の回の空きが足りないときに、拠点外の一時の写しを消して先に取る）: `ensure_room` は、足りないときに `offsite/staging` の大きさを状態の置き場のドライブの空きに足せば足りるなら、`offsite::sender::discard_staging` で一時の写しを消して取る（組ごとに先に `manifest.json` を外してから消す）。送る側は R86 と同じ確かめで消えたことに気づき、組が残っていれば欠けた区切りだけを外して `no_space` の失敗で返す（1 時間後の試し直しで、確定した区切りの次から送る）。
  - `st31_local_enc_flow_round_discards_offsite_staging_when_short_of_space`（`run_once` から通す。暗号化を入れ、8 GiB に見える疎な一時の写しを置き、空きを「一時の写しを除けば 4 GiB 余る・無ければ 4 GiB 足りない」に差し込む）: 回が取れ、一時の写しが消え、最後の失敗が `no_space` でない。Scenario「拠点内の回の空きが足りなければ…」の印をここへ移した（`st31_send_staging_path_is_scoped` からは外した）。
  - `st31_send_staging_discarded_while_sending_keeps_parts_and_retries`（暗号化した組の区切り 1 の途中で一時の写しを消す包み）: 失敗の種類 `NoSpace`、区切り 0 は残り区切り 1 は無い、2 回目の `send_latest` で `full` が届く。
  - 壊す: `ensure_room` の消す分岐を外すと前者が、`Gone::Staging` を外すと後者が落ちた（`red-R87.log`・`red-R87s.log`）。
- R88: `st31_send_direct_does_not_copy_the_set_into_the_state_directory` の `inventory` と `staged` を、`.part-` のフォルダも歩く `every_file` にした。code-verify の B4（直に送る区切りを組のフォルダの `.part-N` に写して送る）を入れると落ちた（`red-R88.log`）。
- R89: `encrypt_db_tree` の親のフォルダを `create_private_dirs`（親まで作り、あれば使う）で作る。偽の `pg_basebackup` に `db_shape=nested`（`PG_VERSION`・`global/pg_control`・`base/1/1259`・`base/1/1260`）を足し、`st31_local_enc_flow_nested_db_tree_is_encrypted` で 4 つが鍵で解けて平文が無いことを見る。前の形に戻すと落ちた（`red-R89.log`）。直す前は再現どおり、2 つ目のファイルで `AlreadyExists`、`base/1` で `NotFound` になる形だった。
- R90: `SenderConfig` の `local_key` を読む鍵（`local_read_key`）にし、状態の「拠点内の暗号化」の印は新しい `local_encryption: bool` から書く。`st31_local_enc_flow_sender_reads_encrypted_sets_after_turning_off`: 暗号化した完全の後に暗号化を切った設定でも、送り手の鍵でその完全が `metadata_only` でない。戻すと落ちた（`red-R90.log`）。
- R91: 一時の写しのフォルダ（`offsite/staging`・`materialize_tree`・区切りの `.part-N`）を 0700、`decrypt_file` が作るファイルを 0600 にした（Windows は状態の置き場の ACL を受け継ぐ）。`st31_send_decrypted_staging_is_private`。`materialize_tree` を `create_dir_all` に戻すと落ちた（`red-R91.log`）。
- R92: installer の `offsite::place_handoff` が引き継ぎを置いてから設定を書き、書けなければ引き継ぎを消して返す。`offsite_key_command` はこれを使う。`st31_key_replace_removes_the_handoff_when_settings_cannot_be_written`。消す行を外すと落ちた（`red-R92.log`）。
- R93: `NextSetParts::measure` は `sets_in_with_key(at, config.local_read_key)` で読む。`st31_local_enc_flow_next_set_estimate_reads_encrypted_sets`: 暗号化した完全の後の `unshared` が 0。戻すと落ちた（`red-R93.log`）。
- R94: 空きの判定を `Room::fits` にまとめ、組の置き場と状態の置き場が同じドライブ（置き場が状態の置き場の下にある、または測ったドライブが同じ）なら、組の見込みと DB の平文の一時の写しの和で比べる。状態の置き場のドライブを測るのは前のとおり暗号化する回だけ（暗号化しない回で 2 回測ると ST30 の `st30_place_room_is_measured_where_the_set_is_written`・`st30_place_swapped_before_the_copy_is_never_written` が落ちたので、そう戻した）。`st31_local_enc_flow_same_drive_room_needs_both_estimates`（別のドライブなら入る・同じなら入らない・3 GiB 空ければ入る・暗号化しない回は組の見込みだけ）。同じドライブの分岐を外すと落ちた（`red-R94.log`）。共有の試験 DB の大きさは並走で揺れるので、和の境目は `Room` を直に試した。
- 全体: `cargo test -p ashiato-server st31_`（149 passed）・`cargo test -p ashiato-setup st31_`（26 passed）・`cargo test -p ashiato-server st30_`（255 passed）・`backup::`（110 passed）・`ch30_`（76 passed）。rc=0（`20261216-205009-all31.log`）。`cargo clippy --workspace --all-targets -- -D warnings`・Windows 向けの同じもの・`cargo fmt --all --check` rc=0（`20261216-205421-clip.log`。fmt は既存の `restic.rs` の試験の整形も直した）。`python3 scripts/check_scenarios.py . st31-offsite-encrypted-copy` OK、`tools/check-offsite.sh` rc=0、`tools/check-shared-appends.sh` OK、`python3 scripts/review_triage.py . st31-offsite-encrypted-copy --no-verdict` OK。

## settle（R95）

### R95 — fixed 6.2
- 再現: `st31_decrypt_correct_paper_key_is_accepted` に、下の階層 `files/encryption.json`（age で暗号化した利用者のファイル）を足し、
  出力に `files/encryption.json` が平文で残ることを assert。直す前は `cargo test -p ashiato-setup st31_decrypt_correct_paper_key_is_accepted`
  が `offsite.rs:590` の `fs::read(output.join("files").join("encryption.json"))` で `NotFound` により FAILED（指摘どおり黙って欠けた）。
- 直し: `crates/installer/src/offsite.rs` の `decrypt_tree` に `top: bool` を足し、`decrypt_backup_set` からは `true`、再帰では `false`。
  印を飛ばす条件を `top && entry.file_name() == "encryption.json"` にした（組の根の印だけを飛ばす）。根の `encryption.json` が出力に無いことの assert は残した。
- 走らせたもの:
  - `cargo test -p ashiato-setup st31_decrypt` → `2 passed; 0 failed`
  - `cargo test -p ashiato-setup` → `202 passed; 0 failed` / `25 passed; 0 failed`
  - `cargo clippy -p ashiato-setup --all-targets -- -D warnings` → 警告なし（依存の future-incompat の注意だけ）

## settle（final review 2 回目の R96〜R100）

### R96 — 本物の restic の zip に `restic.exe` が無い
- 再現: `restic_0.18.1_windows_amd64.zip`（sha256 `0c1a7134…515d`。lock と一致）を落として `unzip -l` → 中身は `restic_0.18.1_windows_amd64.exe` の 1 つだけ。直す前の `bundle_restic` をこの zip に当てると `die: restic.exe を展開できない`（rc=1）
- 直し: `tools/release/build.sh` の `bundle_restic` は `restic_<lock の版>_windows_amd64.exe` だけを一時の置き場に展開し、`restic/restic.exe` に改名する（zip に無ければ名前を挙げて die）。`build.sh --self-test-restic` と `restic.sh --self-test` の偽の zip を、本物と同じ版つきの名前の 1 ファイルにした
- 確かめ: 直した `bundle_restic` を本物の zip に当てて rc=0。`restic/restic.exe`（31,591,424 bytes）と許諾の節ができた。`build.sh --self-test-restic` rc=0、`restic.sh --self-test` rc=0
- check-artifacts の検査（zip の根と `program_files()` の突き合わせ）は足していない。R97 の Rust の試験と install-check の確かめで固定した

### R97 — インストールした Windows に restic が置かれない
- 再現（読み）: `program_files()` は 4 つだけ。サーバは `<install>\restic\restic.exe` を探す（`run.rs:285-296`）
- 直し: `crates/installer/src/commands.rs` の `program_files()` に `restic` を足した（初回・入れ直し・更新が `copy_program_files` で写す。更新の退避（`previous\`）と戻し（`restore_program_files`）はプログラムの置き場の全部を動かすので、`restic\` も一緒に入れ替わる）。`lib.rs` の試験の期待値を 5 つにした。`tools/release/install-check.sh` に、インストールの後に `$PROGRAM/restic/restic.exe` があることの確かめを足した（本物は install-windows が見る）
- 確かめ: `cargo test -p ashiato-setup` rc=0、`install-check.sh --self-test` rc=0、`--check-coverage openspec/changes/st31-offsite-encrypted-copy` rc=0

### R98 — 先の日付の組を送った後、保持が毎回 `clock_behind` で止まる
- 再現: 下の 2 本の試験を、直す前の処理（戻った回で `last_sent_at` を進めない）で走らせると 2 本とも落ちた（`test result: FAILED. 4 passed; 2 failed`）
- 直し（`crates/server/src/offsite/retention.rs`）: (1) 戻った回（`clock_behind`）でも `last_sent_snapshot`・`last_sent_at` を今の組にする。(2) 保管庫の写しから見つけた戻り（`inferred`）を戻った回とするのは、`reduce_unreduced_jumps` が実際に件へ当てたときだけ（関数が `bool` を返す）
- 試験: `st31_retention_future_return_then_next_round_prunes`（Scenario「先の日付の写しから戻ったことを見つけて…」を、2027-12-05 の組を送る → 2026-12-13 → 起き直して 2026-12-20 と続けて回す）、`st31_retention_future_snapshot_then_next_rounds_prune`（Scenario「先の日付のスナップショットは残り…」を、戻った回 → 次の回と続けて回す）
- 既存の `st31_retention_local_return_is_not_counted_again_from_the_repository` が落ちた。拠点内の並びで減らし済みの件は、保管庫から見つけた同じ戻りでは戻った回にならなくなったので、保持がふつうに走り、境目をまたぐ写しが無いので件が控えから外れて `[0]` で panic した。「2 回減らさない」の確かめを、`reduce_unreduced_jumps` が `false` を返すことと、残った件が減らした日数のままであることにした
- 確かめ: `cargo test -p ashiato-server st31_retention_` rc=0（rest-server の環境で）

### R99 — 止まった送りが次の起動で再開しない
- 再現: 下の試験は、直す前の処理で `assertion failed: status::read(&config.state_dir).sending.is_none()` で落ちた。失敗の後の試験も `retry_after` が None で落ちた
- 直し（`crates/server/src/offsite/sender.rs`）: `Sender::new` は状態に前の起動の `sending` が残っていれば `retry_after` を「今すぐ」にし（予定の仕事の見直しの `retry_offsite` がすぐ送りにいく）、前の送りが `failing` なら失敗の時刻の 1 時間後にする。起動のときに古い `sending` を消す。design D7 に 1 文足した
- 試験: `st31_send_resumes_after_restart`（`sending` を残した状態で作り直す → `sending` が消え、`retry_due` が真、`retry_if_due` で全体のスナップショットが確定し、その後は `retry_due` が偽）、`st31_send_failed_before_restart_retries_an_hour_after_the_failure`
- 確かめ: `cargo test -p ashiato-server st31_send_` rc=0（43 本）

### R100 — Minor
- `STOP` の共有: `Restic::new` に停止の知らせ（`&'static StopSignal`）を渡す形にし、`output_until_stopped` はそれを読む。`SenderConfig` に `stop` を足し、本番は `backup/mod.rs` が予定の仕事と同じ `config.stop` を渡す（ST30 の試験の `NEVER_STOPS` も送り手まで届く）。試験は `offsite::restic::NEVER_STOPS` を使う
- doc コメントの位置: `output_until_stopped` の上へ戻した
- `PathListFile` の権限: unix では 0600 で作る
- `enough_staging_space`: 既にディスクにあるキャッシュと一時の写しを、これから要る空きに足さない。試験 `st31_send_existing_cache_is_not_counted_as_needed_space`
- Windows の FILE_SHARE_DELETE: 手元では確かめられない。design D20 に、起きうること・ST30 は目録を先に消して次の回の始めに片付けること・install-windows と 12.1 で見ることを書いた
- `enter_allowed`: 受け入れた。理由を design D25 に 1 行書いた（インストーラはどちらが今の鍵かを知らない。前の紙を入れても送りが `failing` で出るだけで、何も失わない）

### 全体の確かめ
- `cargo test -p ashiato-server st31_` rc=0（154 passed）、`st30_` rc=0、`st55_` rc=0、`cargo test -p ashiato-setup` rc=0
- `cargo clippy -p ashiato-server -p ashiato-setup --all-targets` を Linux と `x86_64-pc-windows-gnu` の両方で `-D warnings` rc=0
- `tools/check-offsite.sh` rc=0
- `tools/release/check-artifacts.sh --self-test` は rc=1 `NG: 許諾の全文が無い部品: bech32（MIT）`。この回は依存（Cargo.lock・`tools/licenses/`）に触れていない（`git diff HEAD --stat -- Cargo.lock tools/licenses` は空）ので、この回より前からの落ち。この回の処置には含めない
- `tools/check-licenses.sh` は rc=0（bech32 の落ちは check-artifacts の自己試験の許諾の全文の検査だけ）

## settle（re-review 7 の R101）

### R101 — restic.sh の自己試験の偽の zip に版を直に書いている
- 再現: 直す前の `tools/release/restic.sh:54-55` は偽の zip の中身を `restic_0.18.1_windows_amd64.exe`、`:70` は保存先を `restic_0.18.1_windows_amd64.zip` と直に書いていた。`build.sh` の `bundle_restic` / `self_test_restic` は `restic.lock` の `version` から組む
- 直し: `self_test` で `inner="restic_$(lock_value version)_windows_amd64.exe"` を組み、偽の zip の中身と、`fetch windows` の保存先の確かめ（`restic_$(lock_value version)_windows_amd64.zip`）を lock の版から作る。直後の `grep -n '0\.18' tools/release/restic.sh` は `:15` の 1 件だけ（`fetch` が lock の版と URL を受け入れる前の固定の検査。lock の版を上げると `die 'lock の版または URL が不正'` で大きな音を立てて落ちるので、黙ってずれることはない。今回は変えていない）
- 走らせたもの: `tools/release/restic.sh --self-test` → `== Scenario: restic の指紋が違えば組まない` / `OK: restic の取得と指紋検査に成功`（rc=0）

## settle（R102・R103。final review 3 回目の後）

### R102 → fixed 7.1
- 再現: `sender.rs` の `attempt` の失敗の枝は停止の旗を見ずに `failing`・`sending=None`・`last_failure` を書いていた（下の試験で、直しを外すと `left: "failing"` で落ちることを確かめた）。
- 変えたもの: `crates/server/src/offsite/sender.rs` の `attempt` の失敗の枝の先頭で `self.config.stop.is_requested()` を見て、立っていれば `failing` も `last_failure` も書かず、`warn!("拠点外へ送れない")` も出さず、`sending` を残したまま（`send_set` が restic を起こす前に組の名前を書いている）`info!(reason="stopped")` だけを出して返す。次の起動の `resume_after` は `sending` を見てすぐ試し直す。
- 試験: `st31_send_stopped_by_service_stop_is_not_failing_and_resumes`（試験ごとの static の `StopSignal` を立てた送り手で、確かめの済んだ完全の知らせを受ける → restic が打ち切られる → 状態が `failing` でない・`last_failure` が無い・`sending` が組の名前 → `NEVER_STOPS` の送り手を起こし直すと `retry_due(now)` が真で、送りが通り `full` の写しができ、状態が `ok`）。
- 守りを壊す確かめ: 判定を `if false && …` にすると `assertion left != right failed: 停止を失敗として記録した (left: "failing")` で落ち、戻すと通る。

### R103 → fixed 8.1（1 つ目）・7.1（2 つ目）
- 1 つ目の再現: `!after.is_empty()` を足して走らせると `減らし済みの件が控えから消えた` で落ちた（前の fixture では件が控えから消えていて、末尾の `all(...)` は空の列で素通りしていた）。
  - 変えたもの: `crates/server/src/offsite/retention.rs` の `st31_retention_local_return_is_not_counted_again_from_the_repository` の fixture を `["2025-11-28", "2027-01-01", "2026-11-25"]` にした。2025-11-28 は件の境目の窓（2025-11-20〜2025-12-01 の 12 か月前）の中で、今の回（2026-11-25）の 12 か月の内なので消えず、件が控えに残る。`!after.is_empty()` を assert に足した。拠点内の並びと `reduce_unreduced_jumps` の日付も今の回の日付に合わせた。
- 2 つ目: `Sender::new` で `configuration_status() != "ok"` のときは `retry_after` を None にする（`retry_due` と同じ条件）。試験 `st31_send_unconfigured_start_has_no_retry_time`（`sending` を残した状態で送り先も鍵も無い起動 → `retry_after()` が None・`retry_due` が偽）。

### 走らせたもの
- `tools/st31-offsite-env.sh up` → `scripts/quiet-run ct -- cargo test -p ashiato-server --lib st31_` → `down`: `test result: ok. 156 passed; 0 failed`（rc=0。ログ `.superpowers/sdd/logs/20261217-191511-ct.log`）
- `cargo test -p ashiato-server --lib st31_send_stopped_by_service_stop -- --list`: 1 本
- `cargo clippy -p ashiato-server --all-targets -- -D warnings`: rc=0
