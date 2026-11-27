# ST30 実装タスク — 毎日と毎週のバックアップが回る

読む順: `deep.md`（**本人の答え Q1〜Q9**。第 1 回は推奨で先に書いてある）→ `defaults.md`（聞かない既定 C1〜C11）→ このファイル → `specs/data-durability/spec.md` → `specs/distribution/spec.md` → `design.md` → `premises.md` → `CLAUDE.md`。

**前提**: ST09（原本の置き場）・ST12（書庫の写し）・ST23（夜の書き直し）・ST55（インストーラ）・ST58（更新の手順・移行の前の退避）は archive 済みで main にある。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

**本物の PostgreSQL 17 の道具（`pg_basebackup`・`pg_combinebackup`・`pg_verifybackup`）は手元と Linux の CI に無い。** 写しを取る段の試験は偽の道具（`migrate_backup.rs` の試験と同じ形）で論理を見て、本物での組み直しは `tools/backup-roundtrip.sh`（使い捨ての `postgres:17` のコンテナ。D29（仮））で見る。
**Windows で管理者の権限が要る確かめ（ProgramData の権限・同梱の道具・サービスのアカウント・インストーラの役割と設定）は、下流の手元では走らない。** Windows の CI の job `install-windows` が新しい `tools/release/backup-install.sh` で毎回見る（ST58 と同じ形）。手元は `--self-test` と `x86_64-pc-windows-gnu` への `cargo clippy` で閉じる。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: 平日の 2:00 に増分の組が取れる`）、bash は `echo "== Scenario: …"`。
  `scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change の Scenario**: `data-durability` の ADDED 61 本と、`distribution` の ADDED 11 本と MODIFIED で足した 1 本（`repair の後に、写しを取る役割の合言葉が設定にあり、それで繋げる`）、計 **73 本に ST30 が印を置く**。全部このファイルのどこかの Task が名指しする。
  MODIFIED で文を変えた既存の Scenario（distribution の `Windows の配布物にインストーラと PostgreSQL が入り、管理画面は入らない`。3 つの道具を足した）は、今の印のある確かめ（`tools/release/check-artifacts.sh`）を新しい文に合わせて直す。**印を消さない**。MODIFIED の 4 本にある、ほかの既存の Scenario（20 本）は文を変えていないので、今の印（`tools/release/install-check.sh`・`check-artifacts.sh`）のまま通す
- **本人の決定（下流は変えない）**: Q1 30 日は日付で数え、鎖ごと消す / Q2 DB は増分の物理バックアップ / Q3 原本の毎週の完全は変わらない原本をハードリンクで共有 / Q4 2:00・日曜は完全だけ・過ぎていたら起動の 10 分後 / Q5 状態の口とログだけ /
  Q6 戻した後に消した本文が戻ることは受け入れ、ST32・ST31 へ申し送る / Q7 時計が前回より前・2 日を超えて先なら消さない / Q8 C: の ProgramData に置く / Q9 設定と合言葉は写さない。
  聞かない既定: D1〜D11（`defaults.md` C1〜C11）。仮: D21〜D33（反転条件は design）。（第 1 回は推奨で先に書き、本人の答えが推奨と違えば上流が写してから下流へ渡す）
- **名前は統一する**（D21（仮））: 組 `backups\sets\<UTC の YYYYMMDDTHHMMSSZ>-<full|incr>\`（書く間は `.part`）・中身 `db\`・`media\`・`archive-copy\`・`manifest.json`・状態 `backups\sets\status.json`、開発版 `backups\sets-dev`、
  サーバのモジュール `crates/server/src/backup/`（`plan.rs`・`files.rs`・`run.rs`・`status.rs`・`mod.rs`）、口 `GET /backup-status`・試験の組み立てだけの口 `ashiato-server backup run [--full]`、設定の鍵 `ASHIATO_BACKUP_DIR`・`ASHIATO_BACKUP_ROLE_PASSWORD`、実行ファイル `PG_BASEBACKUP`・`PG_COMBINEBACKUP`・`PG_VERIFYBACKUP`、切る `ASHIATO_BACKUP=off`、
  役割 `ashiato_backup`、設定の塊の印 `# ashiato backup settings`、台本 `tools/backup-roundtrip.sh`・`tools/pg_backup-docker.sh`・`tools/release/backup-install.sh`、試験の差し込み `ASHIATO_SERVER_TEST_BACKUP_PAUSE`（組を書く途中で止まって待つ）・`ASHIATO_SETUP_TEST_STOP_AT=after-backup-role`（役割を作った直後に止まる）、戻した印 `backups\sets\restored`
- **試験の差し込みは試験の組み立て（`cfg(ashiato_test_build)`）でだけ読む**。配る組み立てに持たせない（`tools/release/check-artifacts.sh` の差し込みの名前の一覧に足す）
- **予定は壁時計を直に読まない**。時刻は差し込まれた時計（`purge_compaction::Clock` と同じ形）から読み、待ちは 60 秒ごとの見直し（D24（仮））
- **合言葉は引数に載せない**（`PGPASSWORD` で渡す）。`ashiato_backup` の合言葉・DB の誤りの本文・記録の値・原本のファイルの名前を、ログ・状態の口・目録の外に出さない（目録は相対の場所を持つ。目録は置き場の権限の中にある）
- **移行を足さない・表を足さない**（D27（仮））。送信の封筒・送信契約の版・取り込みの口を変えない（`tools/check-contract-version.sh` が落ちない）
- **新しい依存はサーバの `sysinfo`（`disk` の機能だけ）1 つ**（D26（仮））。`tools/check-licenses.sh`・`tools/check-vulns.sh` に通す。`unsafe` は書かない
- **長いコマンドは `scripts/quiet-run`**（cargo test・`tools/backup-roundtrip.sh`）。試験の名前の接頭辞は `st30_`。サーバの試験は `crates/server/src/st30_tests.rs`、純粋な関数は `crates/server/src/backup/plan.rs` の `#[cfg(test)]`
- 縦串・書き換え禁止・偽データ・録画のシナリオを足すなら Story ごとの新しいファイル（`tools/smoke.d/` など）に置き、共有の台本の本体に書き足さない。Windows の確かめは `install-check.sh` に書き足さず、新しい `tools/release/backup-install.sh` に置く

## Task 1: 予定・保持・時計・空きの純粋な関数

- [ ] 1.1 `crates/server/src/backup/plan.rs` に、壁時計も置き場も読まない純粋な関数を置く（D4・D5・D9・D11・D12・D15・D18・D22（仮）・D23（仮）・D24（仮）・D32（仮）・D33（仮））:
  今の時刻・系統・取れた組の一覧（名前・種類・通し番号・時刻・依る組）・起きた時刻・前の見直しの時刻・走っている回の有無・更新の途中の印・書き直しの錠・その日の失敗の時刻から「今取るか・完全か増分か・待つ理由」を決める関数（2:00 / 開発版 2:30・日曜は完全・起きて 10 分・眠りから覚めたら次の見直し・何日逃しても 1 回・最後の完全の後に日曜を過ぎていれば完全・前の目録が無ければ完全・失敗の後は 1 時間空けて 1 日 3 回まで）、
  組の一覧と今日から「消す組」を決める関数（組の日付は自分と通し番号で 1 つ前の組の時刻の遅い方・30 日前の日を含む鎖は丸ごと残す・最新の完全とそれに続く増分は残す・`backups\sets` の外の名前を受け取らない）、時計の守り（前回より前・2 日を超えて先・最新の組と 1 つ前の組の順の食い違い）、空きと見込みから「取るか」を決める関数（余白はドライブの 10 % と 20 GB の大きい方）。
  試験（`#[cfg(test)]`、名前は `st30_plan_`）: 曜日 7 つ × 2:00 の前後・開発版の 2:30・起きて 9 分と 10 分・時計の飛び・3 日と 12 日逃した・日曜を逃した・走っている間・更新の途中・書き直しの錠・失敗の後の 59 分と 60 分・4 回目、保持の境（30 日前の日が鎖の真ん中・鎖の始め・完全の日）・最新の 1 組だけが 50 日前・時計が戻っていた組の日付、時計の 3 つの守りと 2 日の境、空きの境（10 % と 20 GB のどちらが効くか）を 1 本ずつ（30 本以上）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server --lib st30_plan_ && test "$(cargo test -p ashiato-server --lib st30_plan_ -- --list 2>/dev/null | grep -c ": test$")" -ge 30'` rc=0

## Task 2: 原本と書庫の写しの増分・完全の共有・途中からの続き

- [ ] 2.1 `crates/server/src/backup/files.rs` に原本と書庫の写しの段を置く（D2・D11・D14・D31（仮））: 置き場を歩き（`.incoming` を除く）、相対の場所・大きさ・SHA-256 を前の目録と比べて「増えた・消えた」を決め、増分は増えたものだけを写し、完全は前の完全と同じ原本をハードリンクで共有する（作れなければ写す。元の置き場のファイルとはリンクしない）。
  `.part` の組に写し終えたファイル（大きさと SHA-256 が合う）があれば写し直さない。前の目録と大きさか SHA-256 が違うものは「増えた」に入れる。この段は組のフォルダと前の目録を受け取って目録の断片を返す（DB の段と目録の書き出しは Task 3）。
  試験（`crates/server/src/st30_tests.rs`・名前は `st30_media_`。一時の置き場）: `// Scenario: 増分は前の回から増えた原本だけを写す`・`// Scenario: 前の回から消えた書庫の写しは、増分の目録に消えたファイルとして載る`・`// Scenario: 毎週の完全は、変わらない原本を前の完全と共有する`（unix の inode・Windows のファイルの番号を比べる）・`// Scenario: 共有した完全の組だけを読んでも原本が揃う`・`// Scenario: 共有できない置き場では、原本を写す`（試験の差し込みでリンクを作れなくした形）・
  `// Scenario: 組の原本の写しは元の原本と中身を共有しない`・`// Scenario: 書いている途中の原本は写さない`・`// Scenario: 途中で止まった回の続きは、写し終えた原本を写し直さない`（写し終えたファイルの更新の時刻が変わらない）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_media_ && test "$(cargo test -p ashiato-server st30_media_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` rc=0

## Task 3: 組を書く段（DB の写し・目録・片付け・写すものの範囲）

- [ ] 3.1 `crates/server/src/backup/run.rs` に 1 回の組を書く段を置く（D1・D2・D3・D6・D11・D13・D20・D21（仮））: `<組>.part` を作り、DB を `PG_BASEBACKUP`（完全は `-D <組>\db -c fast -X stream --manifest-checksums=SHA256`、増分は `--incremental=<前の組>\db\backup_manifest` を足す）で `ashiato_backup` として写し（合言葉は `PGPASSWORD`）、`PG_VERIFYBACKUP` で確かめ、
  Task 2 の段を呼び、`manifest.json`（種類・通し番号・依る組・時刻・DB の写しの目録の指紋・増えた / 消えたの一覧）を最後に書いて `.part` を外し、`backups\sets\status.json` を書き直す。完全に落とす条件（前の目録が無い・読めない・要約が届いていないで断られた・前の回の確かめが通らなかった・戻した印がある・今の DB の位置が前の組の終わりの位置より前）は D11 のとおり。取れたら戻した印を消す。始めに `.part` と目録の無い組を消す。書き出しの置き場・`backups\pre-migrate*`・取り込み待ちの置き場・`settings\` を写す対象に入れない。
  試験の組み立てでだけ、口 `ashiato-server backup run [--full]`（予定を待たずに 1 回取る）を `main.rs` に足す（D8。配る組み立てには持たせない。`tools/release/check-artifacts.sh` の差し込みの名前の一覧に `backup run` の口の文字列を足す）。
  試験（`st30_tests.rs`・**名前は `st30_run_`**・テスト用 DB・偽の `pg_basebackup` / `pg_verifybackup`（引数と `PGPASSWORD` の有無を記録し、`backup_manifest` を書く台本。「要約が届いていない」・確かめが通らない形も持つ））:
  `// Scenario: 前の回の目録が読めなければ、平日でも完全を取る`・`// Scenario: DB の変更の要約が前の回まで届いていなければ、完全を取る`・`// Scenario: DB の写しの確かめが通らなかった回の次は、完全を取る`・`// Scenario: 組の目録は、依る組と増えた・消えたファイルを持つ`・`// Scenario: 途中で止まった組は取れた回に数えない`（`ASHIATO_SERVER_TEST_BACKUP_PAUSE` で止めて落とし、`status.json` と置き場を読む）・`// Scenario: 次の回が目録の無い組を片付ける`・
  `// Scenario: 組に書き出しと退避と取り込み待ちと設定のファイルが無い`・`// Scenario: 組に設定のファイルの合言葉の値が無い`。ほかに、合言葉が偽の道具の引数に現れないこと・DB を写し終えてから原本の段が呼ばれる順を 1 本ずつ
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_run_ && test "$(cargo test -p ashiato-server st30_run_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0 / `tools/release/check-artifacts.sh --self-test` rc=0

## Task 4: 保持・時計の守り・空きの守りを置き場に当てる

- [ ] 4.1 回が終わった後の保持（取れた回も空きが足りずに取れなかった回も。D5・D7・D12・D18）と、取る前の空きの確かめ（D4・D22（仮）・D26（仮））を `run.rs` に置く。空きはサーバの `Cargo.toml` に `sysinfo = { version = "0.37", default-features = false, features = ["disk"] }` を足して測り、置き場の載るドライブを選ぶ（試験ではドライブの大きさと空きを差し込める形）。消さなかった回と空きの失敗を `status.json` とログに残す。
  試験（`st30_tests.rs`・名前は `st30_keep_`。差し込んだ時計と一時の置き場に、目録だけの組を日付をずらして並べる）: `// Scenario: 30 日前の日を含む鎖は丸ごと残る`・`// Scenario: 30 日より古い鎖は消える`・`// Scenario: 長く止まっていても、最新の 1 組は消えない`・`// Scenario: 空きが足りずに取れなかった回も、30 日より古い鎖を消す`・`// Scenario: 空きが足りなくても、30 日以内の組は消さない`・`// Scenario: 移行の前の退避は保持で消えない`・
  `// Scenario: 時計が 40 日進んでも古い組は消えない`・`// Scenario: 消さなかった回は、状態に理由が出る`・`// Scenario: 前回から 2 日ちょうど先なら消し、2 日と 1 分先なら消さない`・`// Scenario: 時計が戻った後に取った組は、時計が直っても消えない`・`// Scenario: 時計が直ってから 31 日経てば、時計が戻っていた間の組も消える`・`// Scenario: 時計が正しければ古い組は消える`・
  `// Scenario: 余白が残らない回は取らずに失敗として残す`・`// Scenario: 小さいドライブでは 20 GB の余白が効く`・`// Scenario: 大きいドライブでは 10 % の余白が効く`・`// Scenario: 余白が残る回は取る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_keep_ && test "$(cargo test -p ashiato-server st30_keep_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` rc=0 / `tools/check-licenses.sh` rc=0 / `tools/check-vulns.sh` rc=0

## Task 5: 予定の仕事をサーバに繋ぐ（取り直し・錠・更新の途中・系統）

- [ ] 5.1 `crates/server/src/backup/mod.rs` の `spawn` を `lib.rs` の夜の書き直しの隣で起こす（D8・D9・D15・D24（仮）・D32（仮）・D33（仮））: 60 秒ごとに差し込んだ時計で `plan.rs` を引き、取るときは書き直しと共有する錠を握る。`purge_compaction::run_once` も同じ錠を握る（握れなければ `POLL` ごとに見直す）。更新の途中の印（ST58 の `<状態の置き場>\update\state.json`）があれば始めない。
  置き場は系統で分ける（正式版 `backups\sets`・開発版 `backups\sets-dev`。`server.json` の `ASHIATO_BACKUP_DIR` か、無ければ状態の置き場から）。`ASHIATO_BACKUP=off` なら起こさない。`tools/stack.sh`・`tools/dev.sh` と確認バッチの環境で `ASHIATO_BACKUP=off` を渡す（`MIGRATE_BACKUP=off` を渡している所と同じ）。
  試験（`st30_tests.rs`・名前は `st30_sched_`。`tokio` の `test-util` で時を進め、偽の道具で組を取る）: `// Scenario: 平日の 2:00 に増分の組が取れる`・`// Scenario: 日曜の 2:00 には完全だけが取れる`・`// Scenario: 2:00 に止まっていた PC は、起動の 10 分後に取る`・`// Scenario: 眠りから覚めて取る時刻を過ぎていれば、次の見直しで取る`・`// Scenario: 3 日逃しても、取り直しは 1 回`・`// Scenario: 日曜の完全を逃したら、次の回は完全`・`// Scenario: 前の回が走っている間は次を始めない`・
  `// Scenario: 更新の途中の印がある間は取らない`・`// Scenario: 夜の書き直しの間はバックアップが待つ`・`// Scenario: バックアップの間は夜の書き直しが待つ`・`// Scenario: 失敗した回の後、1 時間は次を始めない`・`// Scenario: 1 日に 3 回失敗したら、次の日まで取らない`・`// Scenario: 時計が前回の成功より前でも取る`・`// Scenario: 開発版は 2:30 に取る`・`// Scenario: 正式版の組は backups\sets に、開発版の組は backups\sets-dev に置かれる`。
  既にある夜の書き直しの試験（`purge_compaction_tests.rs`）が錠を足した後も通る
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_sched_ && test "$(cargo test -p ashiato-server st30_sched_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15'` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server purge_compaction && test "$(cargo test -p ashiato-server purge_compaction -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0 / `tools/check-scheduled-clock.sh` rc=0

## Task 6: 状態の口 `GET /backup-status` とログ

- [ ] 6.1 `crates/server/src/backup/status.rs` と `lib.rs` の画面の口の並びに `GET /backup-status` を足す（D16・D28（仮））: `status.json` と組の目録から、spec の欄（最後の成功・最後の失敗・組の数と大きさ・消さなかった回・写しの無い書庫の確認待ちの数（DB の確認待ちの行のうち、書庫の写しの置き場にファイルが無いもの））を返す。失敗と消さなかった理由は spec の閉じた語だけ。ログの 1 行も同じ語（`kind = "backup"`）。`docs/openapi.json` を作り直す。
  試験（`st30_tests.rs`・名前は `st30_status_`）: `// Scenario: 取れた後に状態を読むと最後の時刻と種類が出る`・`// Scenario: 状態の組の数と大きさの合計は、置き場の組と合う`・`// Scenario: ログインしていなければ状態を読めない`・`// Scenario: 失敗の状態とログは決まった語だけを持つ`（偽の道具に DB の誤りの本文と記録の値に似た文字を標準エラーへ出させる）・`// Scenario: 取れた回・失敗した回・消さなかった回は、ログに 1 行ずつ残る`。`status.json` が壊れている・1 MB を超えるときに欄が `null` になることを 1 本
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_status_ && test "$(cargo test -p ashiato-server st30_status_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0 / `./tools/check-openapi.sh` rc=0 / `tools/check-log-private.sh` rc=0

## Task 7: 手で戻す手順と申し送り

- [ ] 7.1 `docs/backup-restore.md` に、ST32 より前に手で戻す手順を書く（D10・D17・D20）: サーバと DB のサービスを止める → `pg_combinebackup` で DB を組み直して（依る組が欠ければ道具が断る）DB の置き場と入れ替える → 原本と書庫の写しを目録の順に組み直す（依る組が置き場に無ければ進まない・消えたファイルを戻さない）→ サービスを開始し、繋げなければ `server.json` を退けてインストーラの `repair` で設定を揃え直す → 携帯と PC の合言葉を確かめる。台本は組み直しの最後に戻した印 `backups\sets\restored` を置き、戻した後の最初の回は完全になることを書く。
  戻すと、組を取った後に本文ごと消した記録の本文が戻り、その消去の行と後の書き出しの台帳は戻らないこと（ST23 C9・ST33 R23）を注意として書く。原本と書庫の写しを組み直す手順は、`tools/backup-restore-files.sh`（目録を読んで組み直す台本。Task 8 の試験が使う）として置き、文書はそれを指す。
  `docs/handoff/ST32.md` と `docs/handoff/ST31.md` に、Q6 の番号つきで「戻した後に消した本文が戻ること・後の書き出しが台帳から外れることを、戻す手順（ST32）と拠点外の写し（ST31）でどう扱うか」と、「配る戻す命令（欠けた組で断る・消えたファイルを戻さないを製品で持つか）は ST32 の上流で決める。その命令は戻した印を必ず置く（置かずに戻すと、次の増分が分かれた歴史に積まれる。premises P14）」の申し送りを足す（無ければ作る。今の節は消さない）
  検証: `tools/check-handoff-reaches-brief.sh` rc=0 / `bash -c 'grep -q "Q6" docs/handoff/ST32.md && grep -q "Q6" docs/handoff/ST31.md && grep -q "repair" docs/backup-restore.md && test -x tools/backup-restore-files.sh'` rc=0

## Task 8: 本物の PostgreSQL 17 で取って組み直す

- [ ] 8.1 `tools/pg_backup-docker.sh`（`tools/pg_dump-docker.sh` と同じ形。コンテナの中の `pg_basebackup` / `pg_combinebackup` / `pg_verifybackup` を、組の置き場を同じ場所に据えて呼ぶ。合言葉は `PGPASSWORD` を値なしで渡す）と `tools/backup-roundtrip.sh`（D29（仮））を置く。
  台本は**試験の組み立て（`RUSTFLAGS=--cfg ashiato_test_build`）のサーバ**を組み、使い捨ての `postgres:17` を空いた番号で起こし（`summarize_wal = on`・`ashiato_backup`・終わったら消す）、`ashiato-server migrate`（`MIGRATE_BACKUP=off`）で表を作り、サーバを起こして記録と原本を送り、`ashiato-server backup run --full` → 記録と原本を足す → `backup run` → もう一度足す → `backup run`、そして `pg_combinebackup` と `tools/backup-restore-files.sh`（Task 7）で組み直して比べる。
  `--list` で Scenario の名前を出し、`--only <名前>` で 1 つだけ走らせる。CI の job `rust` に足す（`--list` の一覧と spec の突き合わせも、ST58 の `update-apply-install.sh` と同じ形で）。
  `echo "== Scenario: 増分を順に組み直すと、取った時点の DB になる"`（表ごとの行の指紋）・`echo "== Scenario: 写しから DB を戻した後の最初の回は完全"`（戻した DB に、前の組の終わりの位置を越えるまで書いてから次の回を取る）・`echo "== Scenario: バックアップの間も記録と原本を受け取る"`（`ASHIATO_SERVER_TEST_BACKUP_PAUSE` で止めた間に送る）・`echo "== Scenario: 組み直した DB が指す原本は、同じ組の原本の写しに揃っている"`・
  `echo "== Scenario: 組み直した原本と書庫の写しは、取った時点の中身と合う"`・`echo "== Scenario: 消えたファイルとして載った写しは戻らない"`・`echo "== Scenario: 依る組が欠けていると組み直さない"`・`echo "== Scenario: 組み直した後、写しの無い確認待ちの数が状態に出る"`
  検証: `scripts/quiet-run roundtrip -- tools/backup-roundtrip.sh` rc=0 / `bash -c 'test "$(tools/backup-roundtrip.sh --list | grep -c .)" -ge 8'` rc=0
  絞った検証: `scripts/quiet-run roundtrip -- tools/backup-roundtrip.sh --only 増分を順に組み直すと、取った時点の DB になる` rc=0

## Task 9: インストーラが増分の設定と写しの役割を整える（純粋な関数）

- [ ] 9.1 `crates/installer` に、DB の設定の塊（印 `# ashiato backup settings`・`summarize_wal = on`）を「無ければ足した中身」を返す関数、`server.json` に `ASHIATO_BACKUP_ROLE_PASSWORD` を「無ければ作って足す」関数（合言葉は OS の暗号の乱数・32 文字以上）、`ashiato_backup` を作る・合言葉を替える SQL（`REPLICATION`・`LOGIN`・表の権限なし）、組の置き場（自分の系統の `backups\sets` / `sets-dev`）の ACL の命令を組む関数を置く（D19・D25（仮））。
  並びは「合言葉を設定に書く → 一時の `hba_file` で DB を起こす → 役割を作る / 合言葉を替える → 一時のファイルを消していつもの形で起こし直す」。初めてのインストールは DB を作る段で、更新と走らせ直しは `repair` と同じ一時の `hba_file` で。`repair` の作り直す秘密に `ashiato_backup` を足す（distribution の MODIFIED）。
  `tools/release/pgsql.lock` の `executables` に `pg_basebackup`・`pg_combinebackup`・`pg_verifybackup` を足し（D30（仮））、`tools/release/check-artifacts.sh` の `Scenario: Windows の配布物にインストーラと PostgreSQL が入り、管理画面は入らない` の確かめに 3 つを足す。
  試験（`#[cfg(test)]`、名前は `st30_setup_`）: `// Scenario: 写しを取る役割の合言葉は、インストールごとに違う`・印のある・無い・`CONF_MARKER` だけある `postgresql.conf`・2 回当てても塊が 1 つ・役割の SQL に `SUPERUSER` / `CREATEROLE` / `GRANT` が現れない・`ashiato_app` の SQL に `REPLICATION` が現れない・合言葉がある `server.json` を上書きしない・役割があり合言葉が無い形で `ALTER ROLE` を組む・並び（設定を書く命令が役割を作る命令より前）・合言葉が命令の引数に現れない・開発版が正式版の置き場を選ばない（10 本以上）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st30_setup_ && test "$(cargo test -p ashiato-setup st30_setup_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0 / `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `tools/release/check-artifacts.sh --self-test` rc=0

## Task 10: Windows の本物で、インストール・更新・バックアップを通す

- [ ] 10.1 `tools/release/backup-install.sh` を置き、CI の job `install-windows` に足す（`update-apply-install.sh` と同じく `--list` の一覧を spec と突き合わせる。判定は `die` / `die_seen`。`--self-test` を job `rust` で走らせる）。配る zip でインストールし、
  `echo "== Scenario: 初めてのインストールで、変更の要約が有効になる"`・`echo "== Scenario: 写しを取る役割は複製だけを持ち、表の権限を持たない"`・`echo "== Scenario: 写しを取る役割の合言葉は設定にあり、それで複製の接続が通る"`・`echo "== Scenario: 実行時の役割は複製の権限を持たない"`・`echo "== Scenario: 走らせ直しても、写しの役割の合言葉と設定の塊は増えも変わりもしない"`・`echo "== Scenario: 写しの役割の合言葉は出力とログに出ない"`・
  `echo "== Scenario: 役割はあるのに合言葉が無いと、新しい合言葉で揃え直す"`（試験の組み立ての差し込み `ASHIATO_SETUP_TEST_STOP_AT=after-backup-role`）・`echo "== Scenario: repair の後に、写しを取る役割の合言葉が設定にあり、それで繋げる"` を見る。
  ST30 より前の版の zip（`update-apply-install.sh` が使う前の版の zip）から更新して `echo "== Scenario: ST30 より前のインストールを更新すると、設定と役割が足される"`・`echo "== Scenario: ST30 より前のインストールを更新しても、記録は変わらない"`・`echo "== Scenario: 更新と走らせ直しの後に、合言葉なしの入口と一時の番号が残らない"` を見る。
  加えて、サービスのサーバに予定を今にする差し込み（試験の組み立て）で組を取らせ、`echo "== Scenario: 組の置き場はサーバのサービスだけが書け、本人が読める"`（ACL）と、`C:\ProgramData\ashiato\backups\sets` に目録のある組ができ、同梱の `pg_combinebackup.exe` で組み直せることを見る
  検証: `tools/release/backup-install.sh --self-test` rc=0 / `tools/release/check-ng-observations.sh tools/release/backup-install.sh` rc=0 / `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` rc=0
  **終わりの条件（CI 待ち）**: 上の 3 つに加えて、PR の CI の job `install-windows` が通り、その記録の `== Scenario:` の行が `tools/release/backup-install.sh --list` の一覧と一致すること。premises P3・P6・P13 の Windows 側と D30（仮）の DLL は、この job でしか確かめられない
