# ST30 実装タスク — 毎日と毎週のバックアップが回る

読む順: `deep.md`（**本人の答え Q1〜Q15**。第 1 回は推奨で先に書き、第 2 回以降は答えの後に写した）→ `defaults.md`（聞かない既定 C1〜C11）→ このファイル → `specs/data-durability/spec.md` → `specs/distribution/spec.md` → `design.md` → `premises.md` → `CLAUDE.md`。

**前提**: ST09（原本の置き場）・ST12（書庫の写し）・ST23（夜の書き直し）・ST55（インストーラ）・ST58（更新の手順・移行の前の退避）は archive 済みで main にある。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

**本物の PostgreSQL 17 の道具（`pg_basebackup`・`pg_combinebackup`・`pg_verifybackup`）は手元と Linux の CI に無い。** 写しを取る段の試験は偽の道具（`migrate_backup.rs` の試験と同じ形）で論理を見て、本物での組み直しは `tools/backup-roundtrip.sh`（使い捨ての `postgres:17` のコンテナ。D29（仮））で見る。
**Windows で管理者の権限が要る確かめ（ProgramData の権限・同梱の道具・サービスのアカウント・インストーラの役割と設定）は、下流の手元では走らない。** Windows の CI の job `install-windows` が新しい `tools/release/backup-install.sh` で毎回見る（ST58 と同じ形）。手元は `--self-test` と `x86_64-pc-windows-gnu` への `cargo clippy` で閉じる。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: 平日の 2:00 に増分の組が取れる`）、bash は `echo "== Scenario: …"`。
  `scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change の Scenario**: `data-durability` の ADDED 104 本と、`distribution` の ADDED 27 本と MODIFIED で足した 2 本（`repair の後に、写しを取る役割の合言葉が設定にあり、それで繋げる`・`消すと、選んだバックアップの置き場の場所も示し、その組は残る`）、計 **133 本に ST30 が印を置く**。全部このファイルのどこかの Task が名指しする（Q8 の答えで足した 39 本は Task 8・11・12、Q11・Q12 の答えで足した 18 本は Task 13、Q14 の答えで足した 2 本は Task 15、Q15 の答えで足した 1 本は Task 16）。
  MODIFIED で文を変えた既存の Scenario（distribution の `Windows の配布物にインストーラと PostgreSQL が入り、管理画面は入らない`。3 つの道具を足した）は、今の印のある確かめ（`tools/release/check-artifacts.sh`）を新しい文に合わせて直す。**印を消さない**。MODIFIED の 8 本にある、ほかの既存の Scenario（48 本。Q8 の答えで MODIFIED に足した 4 本の 27 本を含む）は文を変えていないので、今の印（`tools/release/install-check.sh`・`check-artifacts.sh` など）のまま通す
- **本人の決定（下流は変えない）**: Q1 30 日は日付で数え、鎖ごと消す / Q2 DB は増分の物理バックアップ / Q3 原本の毎週の完全は変わらない原本をハードリンクで共有 / Q4 2:00・日曜は完全だけ・過ぎていたら起動の 10 分後 / Q5 状態の口とログだけ /
  Q6 戻した後に消した本文が戻ることは受け入れ、ST32・ST31 へ申し送る / Q7・Q12 時計が、前回に取りにいった回（失敗した回も含む）より前・2 日を超えて先なら消さない / Q11 2 日を超えて先へ進んだ回より前の組は、その回から 30 日のあいだ消さない / Q14 残している 30 日のあいだに時計がもう一度飛んだら、飛んだ間を 1 日と数える（D52）/ Q15 走らせた利用者の名前を対応表の文字で表せない更新・走らせ直し・入れ直しは、警告を出して準備を飛ばして続ける（D56。FR-66・FR-67 の例外）/ Q8 既定は C: の ProgramData、本人が別のドライブ・外付けを選べる（`backup-dir` の口。選んだ置き場も同じ権限・付けられない置き場は断る）/ Q9 設定と合言葉は写さない。
  聞かない既定: D1〜D11（`defaults.md` C1〜C11）。仮: D21〜D37・D39〜D48・D50・D53〜D55・D57・D58（反転条件は design。D34〜D37 は Q8 の答えに、D50 は Q11・Q12 の答えに伴って足した）。本人の決定: D52（Q14）・D56（Q15）・D38（Q8 の答えに伴って足し、deep.md Q10 で本人が選んだ。試し方と数え方は D33（仮）・D36（仮）に乗る。時計の守りの前回だけは Q12 で読み替えた）。申し送りの確かめは節を名指しで照らす（Q13）。（第 1 回は推奨で先に書き、本人の答えが推奨と違えば上流が写してから下流へ渡す）
- **名前は統一する**（D21（仮））: 組 `backups\sets\<UTC の YYYYMMDDTHHMMSSZ>-<full|incr>\`（書く間は `.part`）・中身 `db\`・`media\`・`archive-copy\`・`manifest.json`・状態 `backups\status.json`（開発版 `backups\status-dev.json`。組の置き場でなく状態の置き場）、開発版 `backups\sets-dev`、選んだ置き場 `<選んだフォルダ>\ashiato-backups\sets`（開発版 `sets-dev`）と印 `place.json`・設定の鍵 `ASHIATO_BACKUP_CHOSEN_DIR`・`ASHIATO_BACKUP_CHOSEN_ID`・インストーラの口 `backup-dir <フォルダ>` / `backup-dir default`（D19・D34（仮））、
  サーバのモジュール `crates/server/src/backup/`（`plan.rs`・`files.rs`・`run.rs`・`status.rs`・`mod.rs`）、口 `GET /backup-status`・試験の組み立てだけの口 `ashiato-server backup run [--full]`、設定の鍵 `ASHIATO_BACKUP_DIR`・`ASHIATO_BACKUP_ROLE_PASSWORD`、実行ファイル `PG_BASEBACKUP`・`PG_COMBINEBACKUP`・`PG_VERIFYBACKUP`、切る `ASHIATO_BACKUP=off`、
  役割 `ashiato_backup`、設定の塊の印 `# ashiato backup settings`、台本 `tools/backup-roundtrip.sh`・`tools/pg_backup-docker.sh`・`tools/release/backup-install.sh`、試験の差し込み `ASHIATO_SERVER_TEST_BACKUP_PAUSE`（組を書く途中で止まって待つ）・`ASHIATO_SETUP_TEST_STOP_AT=after-backup-role`（役割を作った直後に止まる）・`ASHIATO_SETUP_TEST_IDENT_ACCOUNT`（対応表の文字にできるかを見る名前だけを差し替える。Task 16）、戻した印 `backups\restored`（開発版 `backups\restored-dev`。状態の置き場）
- **試験の差し込みは試験の組み立て（`cfg(ashiato_test_build)`）でだけ読む**。配る組み立てに持たせない（`tools/release/check-artifacts.sh` の差し込みの名前の一覧に足す）
- **予定は壁時計を直に読まない**。時刻は差し込まれた時計（`purge_compaction::Clock` と同じ形）から読み、待ちは 60 秒ごとの見直し（D24（仮））
- **合言葉は引数に載せない**（`PGPASSWORD` で渡す）。`ashiato_backup` の合言葉・DB の誤りの本文・記録の値・原本のファイルの名前を、ログ・状態の口・目録の外に出さない（目録は相対の場所を持つ。目録は置き場の権限の中にある）
- **移行を足さない・表を足さない**（D27（仮））。送信の封筒・送信契約の版・取り込みの口を変えない（`tools/check-contract-version.sh` が落ちない）
- **新しい依存はサーバの `sysinfo`（`disk` の機能だけ）1 つ**（D26（仮））。`tools/check-licenses.sh`・`tools/check-vulns.sh` に通す。`unsafe` は書かない
- **長いコマンドは `scripts/quiet-run`**（cargo test・`tools/backup-roundtrip.sh`）。試験の名前の接頭辞は `st30_`。サーバの試験は `crates/server/src/st30_tests.rs`、純粋な関数は `crates/server/src/backup/plan.rs` の `#[cfg(test)]`
- 縦串・書き換え禁止・偽データ・録画のシナリオを足すなら Story ごとの新しいファイル（`tools/smoke.d/` など）に置き、共有の台本の本体に書き足さない。Windows の確かめは `install-check.sh` に書き足さず、新しい `tools/release/backup-install.sh` に置く

## Task 1: 予定・保持・時計・空きの純粋な関数

- [x] 1.1 `crates/server/src/backup/plan.rs` に、壁時計も置き場も読まない純粋な関数を置く（D4・D5・D9・D11・D12・D15・D18・D22（仮）・D23（仮）・D24（仮）・D32（仮）・D33（仮））:
  今の時刻・系統・取れた組の一覧（名前・種類・通し番号・時刻・依る組）・起きた時刻・前の見直しの時刻・走っている回の有無・更新の途中の印・書き直しの錠・その日の失敗の時刻から「今取るか・完全か増分か・待つ理由」を決める関数（2:00 / 開発版 2:30・日曜は完全・起きて 10 分・眠りから覚めたら次の見直し・何日逃しても 1 回・最後の完全の後に日曜を過ぎていれば完全・前の目録が無ければ完全・失敗の後は 1 時間空けて 1 日 3 回まで）、
  組の一覧と今日から「消す組」を決める関数（組の日付は自分と通し番号で 1 つ前の組の時刻の遅い方・30 日前の日を含む鎖は丸ごと残す・最新の完全とそれに続く増分は残す・`backups\sets` の外の名前を受け取らない）、時計の守り（前回より前・2 日を超えて先・最新の組と 1 つ前の組の順の食い違い）、空きと見込みから「取るか」を決める関数（余白はドライブの 10 % と 20 GB の大きい方）。
  試験（`#[cfg(test)]`、名前は `st30_plan_`）: 曜日 7 つ × 2:00 の前後・開発版の 2:30・起きて 9 分と 10 分・時計の飛び・3 日と 12 日逃した・日曜を逃した・走っている間・更新の途中・書き直しの錠・失敗の後の 59 分と 60 分・4 回目、保持の境（30 日前の日が鎖の真ん中・鎖の始め・完全の日）・最新の 1 組だけが 50 日前・時計が戻っていた組の日付、時計の 3 つの守りと 2 日の境、空きの境（10 % と 20 GB のどちらが効くか）を 1 本ずつ（30 本以上）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server --lib st30_plan_ && test "$(cargo test -p ashiato-server --lib st30_plan_ -- --list 2>/dev/null | grep -c ": test$")" -ge 30'` rc=0

## Task 2: 原本と書庫の写しの増分・完全の共有・途中からの続き

- [x] 2.1 `crates/server/src/backup/files.rs` に原本と書庫の写しの段を置く（D2・D11・D14・D31（仮））: 置き場を歩き（`.incoming` を除く）、相対の場所・大きさ・SHA-256 を前の目録と比べて「増えた・消えた」を決め、増分は増えたものだけを写し、完全は前の完全と同じ原本をハードリンクで共有する（作れなければ写す。元の置き場のファイルとはリンクしない）。
  `.part` の組に写し終えたファイル（大きさと SHA-256 が合う）があれば写し直さない。前の目録と大きさか SHA-256 が違うものは「増えた」に入れる。この段は組のフォルダと前の目録を受け取って目録の断片を返す（DB の段と目録の書き出しは Task 3）。
  試験（`crates/server/src/st30_tests.rs`・名前は `st30_media_`。一時の置き場）: `// Scenario: 増分は前の回から増えた原本だけを写す`・`// Scenario: 前の回から消えた書庫の写しは、増分の目録に消えたファイルとして載る`・`// Scenario: 毎週の完全は、変わらない原本を前の完全と共有する`（unix の inode・Windows のファイルの番号を比べる）・`// Scenario: 共有した完全の組だけを読んでも原本が揃う`・`// Scenario: 共有できない置き場では、原本を写す`（試験の差し込みでリンクを作れなくした形）・
  `// Scenario: 組の原本の写しは元の原本と中身を共有しない`・`// Scenario: 書いている途中の原本は写さない`・`// Scenario: 途中で止まった回の続きは、写し終えた原本を写し直さない`（写し終えたファイルの更新の時刻が変わらない）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_media_ && test "$(cargo test -p ashiato-server st30_media_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` rc=0

## Task 3: 組を書く段（DB の写し・目録・片付け・写すものの範囲）

- [x] 3.1 `crates/server/src/backup/run.rs` に 1 回の組を書く段を置く（D1・D2・D3・D6・D11・D13・D20・D21（仮））: `<組>.part` を作り、DB を `PG_BASEBACKUP`（完全は `-D <組>\db -c fast -X stream --manifest-checksums=SHA256`、増分は `--incremental=<前の組>\db\backup_manifest` を足す）で `ashiato_backup` として写し（合言葉は `PGPASSWORD`）、`PG_VERIFYBACKUP` で確かめ、
  Task 2 の段を呼び、`manifest.json`（種類・通し番号・依る組・時刻・DB の写しの目録の指紋・増えた / 消えたの一覧）を最後に書いて `.part` を外し、`backups\status.json` を書き直す。完全に落とす条件（前の目録が無い・読めない・要約が届いていないで断られた・前の回の確かめが通らなかった・戻した印がある・今の DB の位置が前の組の終わりの位置より前）は D11 のとおり。取れたら戻した印を消す。始めに `.part` と目録の無い組を消す。書き出しの置き場・`backups\pre-migrate*`・取り込み待ちの置き場・`settings\` を写す対象に入れない。
  試験の組み立てでだけ、口 `ashiato-server backup run [--full]`（予定を待たずに 1 回取る）を `main.rs` に足す（D8。配る組み立てには持たせない。`tools/release/check-artifacts.sh` の差し込みの名前の一覧に `backup run` の口の文字列を足す）。
  試験（`st30_tests.rs`・**名前は `st30_run_`**・テスト用 DB・偽の `pg_basebackup` / `pg_verifybackup`（引数と `PGPASSWORD` の有無を記録し、`backup_manifest` を書く台本。「要約が届いていない」・確かめが通らない形も持つ））:
  `// Scenario: 前の回の目録が読めなければ、平日でも完全を取る`・`// Scenario: DB の変更の要約が前の回まで届いていなければ、完全を取る`・`// Scenario: DB の写しの確かめが通らなかった回の次は、完全を取る`・`// Scenario: 組の目録は、依る組と増えた・消えたファイルを持つ`・`// Scenario: 途中で止まった組は取れた回に数えない`（`ASHIATO_SERVER_TEST_BACKUP_PAUSE` で止めて落とし、`status.json` と置き場を読む）・`// Scenario: 次の回が目録の無い組を片付ける`・
  `// Scenario: 組に書き出しと退避と取り込み待ちと設定のファイルが無い`・`// Scenario: 組に設定のファイルの合言葉の値が無い`。ほかに、合言葉が偽の道具の引数に現れないこと・DB を写し終えてから原本の段が呼ばれる順を 1 本ずつ
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_run_ && test "$(cargo test -p ashiato-server st30_run_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0 / `tools/release/check-artifacts.sh --self-test` rc=0

## Task 4: 保持・時計の守り・空きの守りを置き場に当てる

- [x] 4.1 回が終わった後の保持（取れた回も空きが足りずに取れなかった回も。D5・D7・D12・D18）と、取る前の空きの確かめ（D4・D22（仮）・D26（仮））を `run.rs` に置く。空きはサーバの `Cargo.toml` に `sysinfo = { version = "0.37", default-features = false, features = ["disk"] }` を足して測り、置き場の載るドライブを選ぶ（試験ではドライブの大きさと空きを差し込める形）。消さなかった回と空きの失敗を `status.json` とログに残す。
  試験（`st30_tests.rs`・名前は `st30_keep_`。差し込んだ時計と一時の置き場に、目録だけの組を日付をずらして並べる）: `// Scenario: 30 日前の日を含む鎖は丸ごと残る`・`// Scenario: 30 日より古い鎖は消える`・`// Scenario: 長く止まっていても、最新の 1 組は消えない`・`// Scenario: 空きが足りずに取れなかった回も、30 日より古い鎖を消す`・`// Scenario: 空きが足りなくても、30 日以内の組は消さない`・`// Scenario: 移行の前の退避は保持で消えない`・
  `// Scenario: 時計が 40 日進んでも古い組は消えない`・`// Scenario: 消さなかった回は、状態に理由が出る`・`// Scenario: 前回から 2 日ちょうど先なら消し、2 日と 1 分先なら消さない`・`// Scenario: 時計が戻った後に取った組は、時計が直っても消えない`・`// Scenario: 時計が直ってから 31 日経てば、時計が戻っていた間の組も消える`・`// Scenario: 時計が正しければ古い組は消える`・
  `// Scenario: 余白が残らない回は取らずに失敗として残す`・`// Scenario: 小さいドライブでは 20 GB の余白が効く`・`// Scenario: 大きいドライブでは 10 % の余白が効く`・`// Scenario: 余白が残る回は取る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_keep_ && test "$(cargo test -p ashiato-server st30_keep_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` rc=0 / `tools/check-licenses.sh` rc=0 / `tools/check-vulns.sh` rc=0

## Task 5: 予定の仕事をサーバに繋ぐ（取り直し・錠・更新の途中・系統）

- [x] 5.1 `crates/server/src/backup/mod.rs` の `spawn` を `lib.rs` の夜の書き直しの隣で起こす（D8・D9・D15・D24（仮）・D32（仮）・D33（仮））: 60 秒ごとに差し込んだ時計で `plan.rs` を引き、取るときは書き直しと共有する錠を握る。`purge_compaction::run_once` も同じ錠を握る（握れなければ `POLL` ごとに見直す）。更新の途中の印（ST58 の `<状態の置き場>\update\state.json`）があれば始めない。
  置き場は系統で分ける（正式版 `backups\sets`・開発版 `backups\sets-dev`。`server.json` の `ASHIATO_BACKUP_DIR` か、無ければ状態の置き場から）。`ASHIATO_BACKUP=off` なら起こさない。`tools/stack.sh`・`tools/dev.sh` と確認バッチの環境で `ASHIATO_BACKUP=off` を渡す（`MIGRATE_BACKUP=off` を渡している所と同じ）。
  試験（`st30_tests.rs`・名前は `st30_sched_`。`tokio` の `test-util` で時を進め、偽の道具で組を取る）: `// Scenario: 平日の 2:00 に増分の組が取れる`・`// Scenario: 日曜の 2:00 には完全だけが取れる`・`// Scenario: 2:00 に止まっていた PC は、起動の 10 分後に取る`・`// Scenario: 眠りから覚めて取る時刻を過ぎていれば、次の見直しで取る`・`// Scenario: 3 日逃しても、取り直しは 1 回`・`// Scenario: 日曜の完全を逃したら、次の回は完全`・`// Scenario: 前の回が走っている間は次を始めない`・
  `// Scenario: 更新の途中の印がある間は取らない`・`// Scenario: 夜の書き直しの間はバックアップが待つ`・`// Scenario: バックアップの間は夜の書き直しが待つ`・`// Scenario: 失敗した回の後、1 時間は次を始めない`・`// Scenario: 1 日に 3 回失敗したら、次の日まで取らない`・`// Scenario: 時計が前回の成功より前でも取る`・`// Scenario: 開発版は 2:30 に取る`・`// Scenario: 正式版の組は backups\sets に、開発版の組は backups\sets-dev に置かれる`。
  既にある夜の書き直しの試験（`purge_compaction_tests.rs`）が錠を足した後も通る
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_sched_ && test "$(cargo test -p ashiato-server st30_sched_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15'` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server purge_compaction && test "$(cargo test -p ashiato-server purge_compaction -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0 / `tools/check-scheduled-clock.sh` rc=0

## Task 6: 状態の口 `GET /backup-status` とログ

- [x] 6.1 `crates/server/src/backup/status.rs` と `lib.rs` の画面の口の並びに `GET /backup-status` を足す（D16・D28（仮））: `status.json` と組の目録から、spec の欄（最後の成功・最後の失敗・組の数と大きさ・消さなかった回・写しの無い書庫の確認待ちの数（DB の確認待ちの行のうち、書庫の写しの置き場にファイルが無いもの））を返す。失敗と消さなかった理由は spec の閉じた語だけ。ログの 1 行も同じ語（`kind = "backup"`）。`docs/openapi.json` を作り直す。
  試験（`st30_tests.rs`・名前は `st30_status_`）: `// Scenario: 取れた後に状態を読むと最後の時刻と種類が出る`・`// Scenario: 状態の組の数と大きさの合計は、置き場の組と合う`・`// Scenario: ログインしていなければ状態を読めない`・`// Scenario: 失敗の状態とログは決まった語だけを持つ`（偽の道具に DB の誤りの本文と記録の値に似た文字を標準エラーへ出させる）・`// Scenario: 取れた回・失敗した回・消さなかった回は、ログに 1 行ずつ残る`。`status.json` が壊れている・1 MB を超えるときに欄が `null` になることを 1 本
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_status_ && test "$(cargo test -p ashiato-server st30_status_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0 / `./tools/check-openapi.sh` rc=0 / `tools/check-log-private.sh` rc=0

## Task 7: 手で戻す手順と申し送り

- [x] 7.1 `docs/backup-restore.md` に、ST32 より前に手で戻す手順を書く（D10・D17・D20）: サーバと DB のサービスを止める → `pg_combinebackup` で DB を組み直して（依る組が欠ければ道具が断る）DB の置き場と入れ替える → 原本と書庫の写しを目録の順に組み直す（依る組が置き場に無ければ進まない・消えたファイルを戻さない）→ サービスを開始し、繋げなければ `server.json` を退けてインストーラの `repair` で設定を揃え直す → 携帯と PC の合言葉を確かめる。組は既定の置き場（`C:\ProgramData\ashiato\backups\sets`）か選んだ置き場（`<選んだフォルダ>\ashiato-backups\sets`）にあり、1 つの鎖は 1 つの置き場の中で閉じる（D35（仮））ことと、戻すときに両方の置き場を見ること、`repair` で設定を作り直した後は `backup-dir` で置き場を選び直すこと（D34（仮））を書く。台本は組み直しの最後に戻した印 `backups\restored`（開発版 `backups\restored-dev`。状態の置き場） を置き、戻した後の最初の回は完全になることを書く。
  戻すと、組を取った後に本文ごと消した記録の本文が戻り、その消去の行と後の書き出しの台帳は戻らないこと（ST23 C9・ST33 R23）を注意として書く。原本と書庫の写しを組み直す手順は、`tools/backup-restore-files.sh`（目録を読んで組み直す台本。Task 8 の試験が使う）として置き、文書はそれを指す。
  `docs/handoff/ST32.md` と `docs/handoff/ST31.md` に、Q6 の番号つきで「戻した後に消した本文が戻ること・後の書き出しが台帳から外れることを、戻す手順（ST32）と拠点外の写し（ST31）でどう扱うか」と、「配る戻す命令（欠けた組で断る・消えたファイルを戻さないを製品で持つか）は ST32 の上流で決める。その命令は戻した印を必ず置く（置かずに戻すと、次の増分が分かれた歴史に積まれる。premises P14）」の申し送りを足す（無ければ作る。今の節は消さない）
  検証: `tools/check-st30-handoff.sh` rc=0 / `bash -c 'grep -q "Q6" docs/handoff/ST32.md && grep -q "Q6" docs/handoff/ST31.md && grep -q "repair" docs/backup-restore.md && grep -q "ashiato-backups" docs/backup-restore.md && grep -q "backup-dir" docs/backup-restore.md && grep -qF "backups\\restored" docs/backup-restore.md && test -x tools/backup-restore-files.sh'` rc=0

  （訂正 2026-11-29: 検証の入口を「tools/check-handoff-reaches-brief.sh」から上の入口に。受け入れ条件は変えない。理由: 台本は Story の ID と見出しの語の 2 引数が要り、引数なしでは set -u の unbound variable で必ず落ちる。ST32 と ST31 の申し送りの節を change 名で照らす入口に置き換える 実証: evidence.jsonl 2026-11-29T13:37:32+00:00 FAIL。承認: machine: evidence.jsonl 2026-11-29T13:37:51+00:00 PASS。記録: plan-corrections.md）
## Task 8: 本物の PostgreSQL 17 で取って組み直す

- [x] 8.1 `tools/pg_backup-docker.sh`（`tools/pg_dump-docker.sh` と同じ形。コンテナの中の `pg_basebackup` / `pg_combinebackup` / `pg_verifybackup` を、組の置き場を同じ場所に据えて呼ぶ。合言葉は `PGPASSWORD` を値なしで渡す）と `tools/backup-roundtrip.sh`（D29（仮））を置く。
  台本は**試験の組み立て（`RUSTFLAGS=--cfg ashiato_test_build`）のサーバ**を組み、使い捨ての `postgres:17` を空いた番号で起こし（`summarize_wal = on`・`ashiato_backup`・終わったら消す）、`ashiato-server migrate`（`MIGRATE_BACKUP=off`）で表を作り、サーバを起こして記録と原本を送り、`ashiato-server backup run --full` → 記録と原本を足す → `backup run` → もう一度足す → `backup run`、そして `pg_combinebackup` と `tools/backup-restore-files.sh`（Task 7）で組み直して比べる。
  `--list` で Scenario の名前を出し、`--only <名前>` で 1 つだけ走らせる。CI の job `rust` に足す（`--list` の一覧と spec の突き合わせも、ST58 の `update-apply-install.sh` と同じ形で）。
  `echo "== Scenario: 増分を順に組み直すと、取った時点の DB になる"`（表ごとの行の指紋）・`echo "== Scenario: 写しから DB を戻した後の最初の回は完全"`（戻した DB に、前の組の終わりの位置を越えるまで書いてから次の回を取る）・`echo "== Scenario: バックアップの間も記録と原本を受け取る"`（`ASHIATO_SERVER_TEST_BACKUP_PAUSE` で止めた間に送る）・`echo "== Scenario: 組み直した DB が指す原本は、同じ組の原本の写しに揃っている"`・
  `echo "== Scenario: 組み直した原本と書庫の写しは、取った時点の中身と合う"`・`echo "== Scenario: 消えたファイルとして載った写しは戻らない"`・`echo "== Scenario: 依る組が欠けていると組み直さない"`・`echo "== Scenario: 組み直した後、写しの無い確認待ちの数が状態に出る"`・`echo "== Scenario: 選んだ置き場に戻った回は、その置き場の 1 つ前の組に対する増分を取る"`（置き場を 2 つ据え、1 つ目に完全 → 2 つ目に完全 → 1 つ目に増分を取り、1 つ目の 2 つから組み直す。premises P16）
  検証: `scripts/quiet-run roundtrip -- tools/backup-roundtrip.sh` rc=0 / `bash -c 'test "$(tools/backup-roundtrip.sh --list | grep -c .)" -ge 9'` rc=0
  絞った検証: `scripts/quiet-run roundtrip -- tools/backup-roundtrip.sh --only 増分を順に組み直すと、取った時点の DB になる` rc=0

## Task 9: インストーラが増分の設定と写しの役割を整える（純粋な関数）

- [x] 9.1 `crates/installer` に、DB の設定の塊（印 `# ashiato backup settings`・`summarize_wal = on`）を「無ければ足した中身」を返す関数、`server.json` に `ASHIATO_BACKUP_ROLE_PASSWORD` を「無ければ作って足す」関数（合言葉は OS の暗号の乱数・32 文字以上）、`ashiato_backup` を作る・合言葉を替える SQL（`REPLICATION`・`LOGIN`・表の権限なし）、組の置き場（自分の系統の `backups\sets` / `sets-dev`）の ACL の命令を組む関数を置く（D19・D25（仮））。
  並びは「合言葉を設定に書く → 一時の `hba_file` で DB を起こす → 役割を作る / 合言葉を替える → 一時のファイルを消していつもの形で起こし直す」。初めてのインストールは DB を作る段で、更新と走らせ直しは `repair` と同じ一時の `hba_file` で。`repair` の作り直す秘密に `ashiato_backup` を足す（distribution の MODIFIED）。
  `tools/release/pgsql.lock` の `executables` に `pg_basebackup`・`pg_combinebackup`・`pg_verifybackup` を足し（D30（仮））、`tools/release/check-artifacts.sh` の `Scenario: Windows の配布物にインストーラと PostgreSQL が入り、管理画面は入らない` の確かめに 3 つを足す。
  試験（`#[cfg(test)]`、名前は `st30_setup_`）: `// Scenario: 写しを取る役割の合言葉は、インストールごとに違う`・印のある・無い・`CONF_MARKER` だけある `postgresql.conf`・2 回当てても塊が 1 つ・役割の SQL に `SUPERUSER` / `CREATEROLE` / `GRANT` が現れない・`ashiato_app` の SQL に `REPLICATION` が現れない・合言葉がある `server.json` を上書きしない・役割があり合言葉が無い形で `ALTER ROLE` を組む・並び（設定を書く命令が役割を作る命令より前）・合言葉が命令の引数に現れない・開発版が正式版の置き場を選ばない（10 本以上）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st30_setup_ && test "$(cargo test -p ashiato-setup st30_setup_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0 / `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `tools/release/check-artifacts.sh --self-test` rc=0

## Task 10: Windows の本物で、インストール・更新・バックアップを通す

- [x] 10.1 `tools/release/backup-install.sh` を置き、CI の job `install-windows` に足す（`update-apply-install.sh` と同じく `--list` の一覧を spec と突き合わせる。判定は `die` / `die_seen`。`--self-test` を job `rust` で走らせる）。配る zip でインストールし、
  `echo "== Scenario: 初めてのインストールで、変更の要約が有効になる"`・`echo "== Scenario: 写しを取る役割は複製だけを持ち、表の権限を持たない"`・`echo "== Scenario: 写しを取る役割の合言葉は設定にあり、それで複製の接続が通る"`・`echo "== Scenario: 実行時の役割は複製の権限を持たない"`・`echo "== Scenario: 走らせ直しても、写しの役割の合言葉と設定の塊は増えも変わりもしない"`・`echo "== Scenario: 写しの役割の合言葉は出力とログに出ない"`・
  `echo "== Scenario: 役割はあるのに合言葉が無いと、新しい合言葉で揃え直す"`（試験の組み立ての差し込み `ASHIATO_SETUP_TEST_STOP_AT=after-backup-role`）・`echo "== Scenario: repair の後に、写しを取る役割の合言葉が設定にあり、それで繋げる"` を見る。
  ST30 より前の版の zip（`update-apply-install.sh` が使う前の版の zip）から更新して `echo "== Scenario: ST30 より前のインストールを更新すると、設定と役割が足される"`・`echo "== Scenario: ST30 より前のインストールを更新しても、記録は変わらない"`・`echo "== Scenario: 更新と走らせ直しの後に、合言葉なしの入口と一時の番号が残らない"` を見る。
  加えて、サービスのサーバに予定を今にする差し込み（試験の組み立て）で組を取らせ、`echo "== Scenario: 組の置き場はサーバのサービスだけが書け、本人が読める"`（ACL）と、`C:\ProgramData\ashiato\backups\sets` に目録のある組ができ、同梱の `pg_combinebackup.exe` で組み直せることを見る
  検証: `tools/release/backup-install.sh --self-test` rc=0 / `tools/release/check-ng-observations.sh tools/release/backup-install.sh` rc=0（全 Scenario の担保の確かめ `check_scenarios.py` は、Q8 の 20 本の印を置く Task 12 の最後で見る）
  **終わりの条件（CI 待ち）**: 上の 3 つに加えて、PR の CI の job `install-windows` が通り、その記録の `== Scenario:` の行が `tools/release/backup-install.sh --list` の一覧と一致すること。premises P3・P6・P13 の Windows 側と D30（仮）の DLL は、この job でしか確かめられない

## Task 11: サーバが既定の置き場と選んだ置き場を扱う（Q8 の答え）

- [x] 11.1 `crates/server/src/backup/plan.rs` に、その回に組を書く置き場を決める純粋な関数（選んだ置き場の有無・フォルダの有無・印 `place.json` の `id` と `ASHIATO_BACKUP_CHOSEN_ID` の一致・書けるか → 選んだ置き場か既定の置き場か、と `chosen_unavailable` の印）と、2 つの置き場に当てる保持（置き場ごとに 30 日の規則・最新の鎖は読める 2 つの置き場の中で最も新しいもの・今の印を持たない組は受け取らない）と、2 つの置き場を通した「その日の組」「前回の取れた回」（通し番号・保持の日付・順の食い違いは鎖ごと）を足す（D19・D35（仮）・D36（仮）・D38）。書けるかは `sets` の下に試しのファイルを書いて消して確かめる。目録に置き場の印を書く。
  `run.rs` は決めた置き場に組を書き、増分は同じ置き場の 1 つ前の取れた組に対して取る（その置き場に取れた組が無ければ完全）。選んだ置き場のフォルダ（`ashiato-backups`・`sets`）を作らない。空きは組を書く置き場のドライブで確かめる（D22（仮））。`status.json` は状態の置き場の `backups\status.json`（開発版 `status-dev.json`）に書き、`last_success.place`・`chosen_unavailable`（D28（仮））を足す。ログの語 `chosen_unavailable`。`docs/openapi.json` を作り直す。
  試験（`st30_tests.rs`・名前は `st30_place_`。置き場は `$TMPDIR` の下の 2 つのフォルダ）: `// Scenario: 選んだ置き場があれば、組はそこに置かれる`・`// Scenario: 選んだ置き場に届かない回は、既定の置き場に完全を取る`・`// Scenario: 選んだ置き場に届かなかった時刻が、状態とログに出る`・`// Scenario: 選んだ置き場に届かず既定の置き場に取れた回は、失敗に数えない`・`// Scenario: 印は合うが書けない選んだ置き場には届かないとみなす`・`// Scenario: 選んだ置き場に届かず、既定の置き場の空きも足りなければ、どちらも残る`・`// Scenario: 既定の置き場に取った日に外付けが戻ると、その日のうちに選んだ置き場へ 1 回だけ取る`・`// Scenario: 選んだ置き場にその日の組があれば、その日はもう取らない`・`// Scenario: 外付けが戻った日の 1 回が失敗したら、1 時間空けて 3 回まで試す`・`// Scenario: 同じフォルダを選び直す前の組は、保持で消えない`・`// Scenario: 選んだ置き場に戻った回は、その置き場の 1 つ前の組に対する増分を取る`（偽の道具で依る組を見る。本物は Task 8）・`// Scenario: 選んだ置き場に取れた後は、最後に取れた組の置き場が chosen になる`・`// Scenario: 今の印を持たない組は、状態の組の数に数えない`・`// Scenario: 置き場を選んでいなければ、届かなかった回の欄は空`・`// Scenario: 選んだ置き場が読めない回の組の数は、既定の置き場の分だけ`・`// Scenario: 選んだ置き場の印が合わなければ、そこに書かない`・`// Scenario: 置き場を替えた後の最初の回は完全を取る`・`// Scenario: 保持は 2 つの置き場のそれぞれに当たる`・`// Scenario: 選んだ置き場に新しい鎖があれば、既定の置き場の最後の鎖も期間を過ぎて消える`・`// Scenario: 選んだ置き場が読めない回は、既定の置き場の最後の鎖を消さない`・`// Scenario: 選び直した後も、前に選んでいた置き場の組は残る`・`// Scenario: 正式版と開発版が同じフォルダを選んでも、組は分かれる`。加えて、印の無いフォルダの下にサーバが何も作らないこと・`status.json` が組の置き場に無いことを 1 本ずつ（25 本以上）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_place_ && test "$(cargo test -p ashiato-server st30_place_ -- --list 2>/dev/null | grep -c ": test$")" -ge 25'` rc=0 / `./tools/check-openapi.sh` rc=0 / `tools/check-log-private.sh` rc=0

## Task 12: インストーラの口 `backup-dir` と、消す手順（Q8 の答え）

- [x] 12.1 `crates/installer` にサブコマンド `backup-dir <フォルダ>` / `backup-dir default` を足す（D19・D34（仮）・D37（仮））: 管理者に上がる起こし直しは 1 回（`update-check` と同じ形）。場所を確かめる純粋な関数（ドライブの文字で始まる絶対の場所・`\\` で始まらない・状態の置き場とプログラムの置き場の中でない）、ネットワークのドライブの判定、`<フォルダ>\ashiato-backups\sets`（開発版 `sets-dev`）を無ければ作って既定の置き場（`backups\sets`）と同じ ACL を付けて読み返す命令（食い違えば、この回に作ったものだけを消して断る。試験の組み立ての差し込みで読み返しを食い違わせられ、ドライブの種類をネットワークと見せられる）、印 `place.json`（OS の暗号の乱数。選ぶたびに新しく）を置き、`server.json` に `ASHIATO_BACKUP_CHOSEN_DIR`・`ASHIATO_BACKUP_CHOSEN_ID` を書く（`default` は 2 つの鍵を外す）、その間だけ足した書きの権限を外し、`ashiato-server` を起こし直す。出力に新しい置き場・前の置き場の場所・前の組を消さないこと・同じドライブなら「同じドライブです。ドライブの故障は守りません」。走らせ直しと更新は 2 つの鍵を変えない。`repair` は作り直した設定に 2 つの鍵を持たせず、`backup-dir` で選び直す案内を出す。`uninstall` の出力に選んだ置き場の場所を足す。
  `docs/install.md` の「消す」に、選んだバックアップの置き場（`<選んだフォルダ>\ashiato-backups`）も所有権を取ってから消す手順を書き、「入れる」の後に `backup-dir` の使い方（外付けを外した日は C: に取ること・外付けを別の PC に挿すとその PC の管理者は読めること）を書く。
  試験（`#[cfg(test)]`、名前は `st30_backupdir_`）: 場所の確かめ（`\\nas\keep`・`keep`・`C:\ProgramData\ashiato\keep`・`C:\Program Files\ashiato\keep`・ネットワークのドライブを断り、`E:\keep` を通す）・`// Scenario: backup-dir の管理者に上がる起こし直しは 1 回だけ`・選ぶたびに印が新しい・失敗の片付けが前からあったものを消す命令を組まない・組を写す / 動かす / 消す命令を組まない・ACL の命令が状態の置き場と同じ項目を持つ・読み返しが食い違えば片付けの命令を組む・`server.json` の鍵の足し外し（ほかの鍵を変えない）・走らせ直しが 2 つの鍵を変えない・合言葉と印の値が出力に出ない・同じドライブの判定（12 本以上）
  Windows の本物（`tools/release/backup-install.sh` に足し、job `install-windows` で回す）: `echo "== Scenario: 別のドライブのフォルダを選ぶと、組の置き場と印ができ、サーバが起き直す"`・`echo "== Scenario: 選んだ置き場の権限は既定の置き場と同じになる"`・`echo "== Scenario: 権限を付けられない置き場は選ばせない"`・`echo "== Scenario: ネットワークの場所と、状態の置き場の中は選ばせない"`・`echo "== Scenario: 選び直すと前の置き場の場所を示し、前の組は残る"`・`echo "== Scenario: 既定の置き場に戻せる"`・`echo "== Scenario: 状態の置き場と同じドライブのフォルダを選ぶと、故障を守らないことを示す"`・`echo "== Scenario: 置き場を選んだ後に、書きの権限が残らない"`・`echo "== Scenario: 走らせ直しても、選んだ置き場の設定は変わらない"`・`echo "== Scenario: 既定の置き場から選ぶと、既定の置き場の組は残り、選んだ置き場は空で始まる"`・`echo "== Scenario: 前に使ったフォルダを選び直すと、印は新しくなり、前の組は残る"`・`echo "== Scenario: 前からある置き場で権限の読み返しが食い違っても、前の組は消さない"`・`echo "== Scenario: 更新しても、選んだ置き場の設定は変わらない"`（ST30 の zip から、版番号だけ上げた zip へ更新する）・`echo "== Scenario: repair で設定を作り直すと、置き場の選び直しを示す"`・`echo "== Scenario: 消すと、選んだバックアップの置き場の場所も示し、その組は残る"`・`echo "== Scenario: 選んだ置き場も、サーバのサービスだけが書け、本人が読める"`。CI の Windows に別のドライブが無ければ VHD で作ったドライブの文字を使う（`subst` は ACL が元のドライブのものになるので使わない）。exFAT で作った VHD に `backup-dir` を当てて断ることも 1 回見て、記録に残す（premises P15 を上げる。見られなければ P15 は 1 のまま）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st30_backupdir_ && test "$(cargo test -p ashiato-setup st30_backupdir_ -- --list 2>/dev/null | grep -c ": test$")" -ge 12'` rc=0 / `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `tools/release/backup-install.sh --self-test` rc=0 / `bash -c 'grep -q "ashiato-backups" docs/install.md && grep -q "backup-dir" docs/install.md'` rc=0 / `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` rc=0
  **終わりの条件（CI 待ち）**: Task 10 と同じく、PR の CI の job `install-windows` が通り、その記録の `== Scenario:` の行が `tools/release/backup-install.sh --list` の一覧と一致すること

## Task 13: 時計の守りの「前回」と、時計が先へ進んだ回の後に残す組（Q11・Q12 の答え）

- [x] 13.1 時計の守りを、前回に取りにいった回（取れた回も失敗した回も。始まりの時刻）と比べる形に替え、時計が先へ進んだ回より前の組を 30 日のあいだ残す（D18・D23（仮）・D38・D52（仮）・D50（仮））。`crates/server/src/backup/plan.rs` に、壁時計も置き場も読まない純粋な関数として、前回との比べ（`clock_behind` / `clock_ahead`）、時計が先へ進んだ回の記録の足し・数え方（もう一度飛んだ間の 2 日・時計が戻った回の数え直し）・30 日を数え終えた件の除き、記録と組の一覧と今日から「残す鎖」を決める関数、記録が無いときに組の時刻の並びから数え直す関数（結果は記録に書く）を置き、`sets_to_delete` / `places_to_delete` がその鎖を消す組から除く。`run.rs` は `status.json` に `last_attempt` と `clock_jumps` を足し、**回が取れたか・どの理由で失敗したかに依らず**両方を書き、時計が先へ進んだ回は保持を走らせない失敗の回でも `retention_skipped` の `clock_ahead` を残す。`docs/openapi.json` は変わらない。
  直す既存の試験: `st30_keep_set_taken_under_a_rewound_clock_stays_after_recovery`（直った回も時計が先へ進んだ回なので、その次の日に前の組が消えることを期待しない）・`previous_success` の名前の関数の試験（名前と期待を替える）。ほかに落ちる既存の試験があれば、spec の Scenario と照らして理由を報告に書く。Scenario の印は消さない。`st30_keep_rewound_set_is_removed_thirty_one_days_after_recovery` と `st30_keep_two_days_ahead_is_the_boundary` の期待は変えない。
  試験（新しい名前 `st30_ahead_`。置き場を使うものは `st30_tests.rs`、純粋な関数は `plan.rs`）: `// Scenario: 時計が 40 日進んだまま次の日の組が取れても、進む前の組は残る`・`// Scenario: 時計が先へ進んだ回から 29 日後の組が取れても、進む前の組は残る`・`// Scenario: 時計が先へ進んだ回から 30 日後の組が取れると、進む前の鎖は消える`・`// Scenario: 時計が先へ進んだ回が失敗しても、次の日の回は進む前の組を消さない`・`// Scenario: 時計が先へ進んだ回が失敗しても、消さなかった理由は clock_ahead で残る`・`// Scenario: 進む前の組を残している間の回は、消さなかった回に数えない`・`// Scenario: 時計が直った後も、進む前の組は直った回から 29 日後まで残る`・`// Scenario: 時計が直った回から 30 日後の組が取れると、進む前の鎖は消える`・`// Scenario: 3 日止めた PC を起こした次の日も、止める前の組は残る`・`// Scenario: 毎週 3 日止める使い方でも、90 日より前の組は残らない`・`// Scenario: 時計が戻った回が失敗した次の日に、戻ったまま取れた回の理由は order_mismatch になる`・`// Scenario: PC を止めた後の 30 日のうちに時計が 1 回だけ進んで直っても、止める前の組は残る`・`// Scenario: 時計が先へ進んだまま、もう一度 40 日進んでも、最初に進む前の組は残る`・`// Scenario: 届かない回が既定の置き場で 3 日続けて失敗した後も、選んだ置き場に取れた回は 30 日より古い鎖を消す`・`// Scenario: 状態の記録を失っても、時計が先へ進んだ回より前の組は残る`・`// Scenario: 空きが足りない日が 3 日続いても、30 日より古い鎖は消える`・`// Scenario: 時計が先へ進んだ回は、空きが足りなくても古い組を消さない`・`// Scenario: 選んだ置き場が読めない間に時計が先へ進んでも、選んだ置き場の進む前の組は残る`。加えて、進んだ回の失敗が記録に残ったまま時計が直っても毎日 `clock_behind` にならないこと・時計が先へ進んだ回の種類を本番の判定（`plan::decide` の `Take`）で決めた形でも進む前の組が残ること（review/code.md R1 の観測）・時計が 2 回先へ進んだときにどちらかが残す鎖が残ることを 1 本ずつ（21 本以上。いま `st30_ahead_` の試験は 0 本）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ahead_ && test "$(cargo test -p ashiato-server st30_ahead_ -- --list 2>/dev/null | grep -c ": test$")" -ge 21'` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ && test "$(cargo test -p ashiato-server st30_ -- --list 2>/dev/null | grep -c ": test$")" -ge 199'` rc=0 / `./tools/check-openapi.sh` rc=0 / `tools/check-log-private.sh` rc=0 / `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ahead_'` rc=0

## Task 14: 申し送りの確かめを、節を名指しで照らす形に替える（Q13 の答え）

- [x] 14.1 `tools/check-st30-handoff.sh` を、ST32 の `Q5`・`Q6`・`D10` と ST31 の `R14`・`R7`・`Q6` の節（見出しが `## st30-daily-weekly-backup <語> ` で始まる節。ST31 の R7 の見出しだけは `## st30-daily-weekly-backup review/spec.md R7 `）を 1 つずつ名指しで照らす形に書き換える。名指しの節が無ければ落ち、節の見出しと本文が brief に逐語で載ることは今までどおり `tools/check-handoff-reaches-brief.sh` で見る。引数なしの入口の名前は変えない（7.1 の検証コマンドの字面はそのまま。訂正の承認は `plan-corrections.md` の 2026-11-30 の節 = 本人の Q13 の答え）。
  `--self-test` を足す: `docs/handoff/ST32.md`・`ST31.md` を `$TMPDIR` の写しにし、6 つの節を 1 つずつ消した 6 通りのそれぞれで、その節の名前を示して落ちることを確かめる（作業ツリーの `docs/handoff/` は書き換えない）。1 通りでも落ちなければ rc≠0。終わりに `OK: 6/6` を出す。節の無い写しを照らせるように、申し送りの場所は環境か引数で差し替えられる形にしてよい
  検証: `tools/check-st30-handoff.sh` rc=0 / `bash -c 'set -o pipefail; tools/check-st30-handoff.sh --self-test | tail -n 1 | grep -x "OK: 6/6"'` rc=0

## Task 15: 残している 30 日のあいだに時計がもう一度飛んだら、飛んだ間を 1 日と数える（Q14 の答え）

- [x] 15.1 `crates/server/src/backup/plan.rs` の、時計が先へ進んだ回より前の組を残している間の数え方（`count_kept` など。いまは `CLOCK_AHEAD_LIMIT` の 2 日を引いた分だけ 30 日の 1 日目をずらす）を、飛んだ間を 1 日とだけ数える形に替える（D52。1 日を超えた分だけずらす）。**時計が先へ進んだ回と見る境目（前回から 2 日を超えて先。`CLOCK_AHEAD_LIMIT`・D18・D23（仮））は変えない** —— 境目の定数と、残している間に数える幅の定数を分ける。記録を失ったときの数え直し（`recount_jumps`。D50（仮）・D53（仮））も同じ 1 日で数える。時計が 1 日目より前に戻ったときの数え直し・どの鎖を残すか・既に 30 日を過ぎた鎖を残し直さないこと（D52 のほかの決まり）は変えない。関数と定数の説明の「2 日とだけ数える」を 1 日に直し、説明の「D52（仮）」（`plan.rs` に 4 件）を「D52（deep.md Q14）」に替える。
  直す既存の試験: `st30_ahead_plan_another_jump_counts_as_two_days`（名前を `st30_ahead_plan_another_jump_counts_as_one_day` に替え、40 日の間を 1 日と数えて残りの 39 日だけ 1 日目を後ろへずらす期待にする）。ほかに落ちる既存の試験があれば、spec の Scenario と照らして理由を報告に書く。Scenario の印は消さない。`st30_keep_two_days_ahead_is_the_boundary`・`// Scenario: 前回から 2 日ちょうど先なら消し、2 日と 1 分先なら消さない`・`// Scenario: 毎週 3 日止める使い方でも、90 日より前の組は残らない`（模型では 1 日と数えて最も古い組は 85 日前）の期待は変えない。
  試験（名前は `st30_ahead_`。置き場を使うものは `st30_tests.rs`、純粋な関数は `plan.rs`）: `// Scenario: 時計が先へ進んだ後に 10 日続けて飛んでも、進む前の組は 29 日後まで残る`・`// Scenario: 時計が先へ進んだ後に 10 日続けて飛んでも、30 回目の回で進む前の鎖は消える`（どちらも、時計が 40 日先へ進んだ回の後、続く 10 日の回で時計を前回から 3 日ずつ先へ進め、その後は進んだまま 1 日ずつ進める。飛ぶ回は保持を走らせないので、消えるかは飛び終えた後の回で見る）。前者は、2 日と数える今の実装で落ちる（模型では 21 日後に消える）ことを直す前に `scripts/verify-run 15.1 --focused` で記録する。加えて、純粋な関数で、2 日を超えて飛ぶ回が 10 回続いても、残している 30 日が 1 回につき 1 日だけ進むこと・記録を失った後の数え直しも飛んだ間を 1 日と数えることを 1 本ずつ（`st30_ahead_` は 37 本以上。いま 33 本）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ahead_ && test "$(cargo test -p ashiato-server st30_ahead_ -- --list 2>/dev/null | grep -c ": test$")" -ge 37'` rc=0 / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ && test "$(cargo test -p ashiato-server st30_ -- --list 2>/dev/null | grep -c ": test$")" -ge 248'` rc=0 / `./tools/check-openapi.sh` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ahead_'` rc=0

## Task 16: 利用者名を表せない管理者の更新は、警告を出して準備を飛ばして続ける（Q15 の答え）

- [ ] 16.1 コードの振る舞いは変えない（`crates/installer/src/main.rs` の `configure_backup_database` の今の形。D56）。試験の組み立てだけの差し込み `ASHIATO_SETUP_TEST_IDENT_ACCOUNT`（`test_hook!`。対応表の文字にできるかを見るときだけ、`whoami` の代わりにこの名前を使う。ACL・所有者・サービスのアカウントには使わない）を足し、表せない名前の枝を Windows の本物で通せるようにする（配る組み立てに無いことは `tools/release/check-artifacts.sh` の `ASHIATO_SETUP_TEST_` の検査が見る）。表せない名前は、絵文字など、ANSI のコード頁（65001 以外）で表せない文字を含む名前にする。ANSI のコード頁が UTF-8（65001）の Windows では絵文字も表せて枝に入らないので、`backup-install.sh` はこの確かめの前に ANSI のコード頁を読み、65001 なら理由を示して落ちる（`die`。黙って飛ばさない）。
  コメントを D56 と D25（仮）の今の本文に合わせる: `main.rs` の `configure_backup_database` の「D56（仮）」を「D56（deep.md Q15）」に、更新の手順の「落ちたら移行の失敗と同じく前の版へ戻る」に「名前を表せないときは D56 のとおり戻さず続ける」を足す。
  試験（`#[cfg(test)]`、名前は `st30_setup_`）: 飛ばす判定が道（更新・走らせ直し・入れ直し）に依らず `configure_backup_database` の 1 か所にあること（どの道もそこを通る。D56）を前提に、名前を表せないと分かった時点で、一時の接続の規則・DB の設定・役割・`server.json` に触る命令を 1 つも組まないこと（判定を純粋な関数に切り出してよい）と、警告の文が理由と「この PC のバックアップは取れません」を持つことを見る（`st30_setup_` は 15 本以上。いま 14 本）
  Windows の本物（`tools/release/backup-install.sh` に足し、job `install-windows` で回す。ST30 より前の版の zip からの更新は `== Scenario: ST30 より前のインストールを更新すると、設定と役割が足される` と同じ作り）: `echo "== Scenario: 利用者名を表せない管理者で前の版から更新すると、警告を出して写しの役割を整えずに続ける"`（`ASHIATO_SETUP_TEST_IDENT_ACCOUNT` を表せない名前にして更新し、終了コード 0・出力の警告・新しい版のサーバが動く・`ashiato_backup` が無い・`# ashiato backup settings` の印が無い・`server.json` に合言葉が無い・一時の接続の規則のファイルが無いことを見る）。この後に差し込み無しで走らせ直すと設定と役割が揃うことも同じ所で見る（表せる名前の管理者で走らせ直せば整う）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st30_setup_ && test "$(cargo test -p ashiato-setup st30_setup_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15'` rc=0 / `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `tools/release/backup-install.sh --self-test` rc=0 / `tools/release/check-ng-observations.sh tools/release/backup-install.sh` rc=0 / `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` rc=0
  絞った検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st30_setup_'` rc=0
  **終わりの条件（CI 待ち）**: Task 10 と同じく、PR の CI の job `install-windows` が通り、その記録の `== Scenario:` の行が `tools/release/backup-install.sh --list` の一覧と一致すること
