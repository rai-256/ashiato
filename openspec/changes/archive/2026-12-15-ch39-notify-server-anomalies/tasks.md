# CH39 実装タスク — サーバが見つけた異常（バックアップの失敗など）を、画面を開かなくても本人に届ける

読む順: `deep.md`（Q1〜Q6。第 1 回は推奨で書いた。答えが推奨と違えば spec の段が写し直す）→ このファイル → `specs/data-durability/spec.md` → `specs/desktop-collection/spec.md` → `design.md` → `premises.md` → `review/spec.md` → `docs/changes/CH39.md` → `CLAUDE.md`。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `.env` の接続先が前提（`docs/testing.md`）。
件数つきの検証は、テストを走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。
Windows の実行時テスト（`tests/runtime_windows.rs`）は Windows でしか組まれない。検証は CI の `collector-windows-runtime`（windows-latest）か、手元の Windows（`docs/testing.md` §5）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust / Kotlin / TypeScript はコメント（`// Scenario: …`）、bash は `echo "== Scenario: …"`。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **新しく印を置く Scenario は 87 本**（data-durability の ADDED 5 つの Requirement）。全部このファイルのどこかの Task が名指しする。
  desktop-collection の MODIFIED「PC の見張りは、PC の収集アプリが動いていないときだけ途切れを問い合わせて知らせる」の 14 本の印は CH35 の試験（`ch35_watch_run_`）が持っている。**名前を変えない・印を消さない**。
  そのうち `収集アプリが止まっていれば見張りが途切れを知らせる` だけは THEN に「端末識別子つきのサーバの異常の一覧 1 件」が足されたので、その試験の要求の数の assert を直す（Task 7）
- **本人の決定**: 依頼の「議論で決めたこと」（何を・なぜ・どこまで。`docs/changes/CH39.md`）。深掘りの Q1〜Q6 は**答え待ちで、推奨で書いた**（`deep.md`）。答えが推奨と違えば spec の段が写し直す（この段では変えない）
- **本人の決定の値・推奨の値は定数にして試験が名指しで固定する**（`docs/testing.md` §3）: サーバの `BACKUP_ALERT_AFTER = 50 時間`（D2）・`BOOT_SETTLE_LIMIT = 2 時間`・`RUNNING_LIMIT = 24 時間`（D4）
- **仮の決定**: D1〜D7・D9〜D12（反転条件は design）。D8 は Q6 の推奨（A・答え待ち）
- **移行は 1 対だけ**（`migrations/<YYYYMMDDHHMM>_server_alert_ledger.sql` と `.down.sql`。名前は作成時刻）。`migrations/ORDER` の末尾へ 1 行
- **壊してはいけないもの**（`docs/changes/CH39.md`）: ST30 のバックアップの取り方と状態の口（`st30_` の試験が全部通る）/ `GET /backup-status` の欄と認可 / CH30 の空きの通知（`Ch30StorageNoticeTest`・`ch30_` が通る）/ CH35 の途切れの判定・通知・見張り・帯（`ch35_`・`st14_` が通る）/ 全記録の書き出し（`export_view_columns_` が通る）
- **外の中継を使わない**（メール・チャット・プッシュ通知の中継。依存を足さない。Task 11.1 の検査が固定する）
- **記録の値・置き場の場所・失敗の種類をログにも通知にも応答にも出さない**（製造準備 A-2）。新しいログは `tools/check-log-private.sh` を通る書き方にする
- **縦串のシナリオは新しいファイル**（`tools/smoke.d/<YYYYMMDDHHMM>_ch39-server-alerts.sh`）に置き、`tools/smoke.sh` の本体に書き足さない
- **試験の名前の接頭辞は Task ごとに重ならない**: サーバ `ch39_record_`・`ch39_progress_`（1）/ `ch39_judge_`（2）/ `ch39_ledger_`（3）/ `ch39_api_`（4）/ `ch39_export_`（5）、PC `ch39_notice_`（6）/ `ch39_pc_poll_`・`ch39_watch_`（7）/ `ch39_win_`（8）、携帯 `Ch39`（9）、画面 `ch39-server-alert-band`（10）
- **長いコマンドは `scripts/quiet-run`**（cargo test・gradle・e2e・smoke）。直している途中は接頭辞に絞って走らせ、通ったら Task 11 の全体を走らせる

## Task 1: 状態の記録の 2 つの欄と、予定の仕事の様子（サーバ）

`crates/server/src/backup/run.rs`（`StatusRecord` の `first_attempt`・`failing_since`、`chosen_first_attempt`、`run_to` の書き込み）・`backup/mod.rs`（`BackupProgress` を書く）・`lib.rs`（`App` にバックアップの様子 `Off` / `Unconfigured` / `Running(BackupProgress)` を持たせる。`backup::start` の戻り値を広げる）。試験は `crates/server/src/ch39_backup_tests.rs`（新規）。design D3（仮）・D4（仮）・D5（仮）。

- [x] 1.1 `StatusRecord` に `first_attempt`・`failing_since`・`chosen_first_attempt` を足し（`#[serde(default)]`。D3 の表）、回の結果を記録に写す純粋な関数（`note_attempt(&mut StatusRecord, started, result_at, ok)` の形）を `run_to` から呼ぶ。前の版の `status.json`（3 つの欄の無い JSON）を読めることと、選ぶ置き場が変わると `chosen_first_attempt` が書き直ることも試験する。
  Scenario: `最初に取りにいった時刻は後の回で書き換わらない` / `取れた回で、最後に取れた後の最初の失敗の時刻は消える`。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_record_ && test "$(cargo test -p ashiato-server ch39_record_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0（`-- --list` で 4 本以上）
- [x] 1.2 `BackupProgress`（`booted_at`・`boot_settled`・`running_since`）を予定の仕事が書くようにする（D4 の表）。`backup::start` は `Off` / `Unconfigured` / `Running` を返し、`App` が持つ。ST30 の試験の土台（`st30_tests.rs` の `crate::backup::watch` を差し込んだ時計で回す形）で、起動の後の取り直しが取れた・失敗した・更新の途中の印で始まらない・取る時刻の前（日本時間 1:00）に起きた（最初の見直しで待たなくなる）・今日の組がある日に起き直した（`BOOT_WAIT` の後の見直しで待たなくなる。`nothing_to_do` の分岐を通る）、の 5 つで様子が D4 のとおりになることと、組を取っている間だけ `running_since` があることを見る。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_progress_ && test "$(cargo test -p ashiato-server ch39_progress_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0（`-- --list` で 6 本以上）
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_progress_'` rc=0
- [x] 1.3 ST30 の振る舞いと、同じ設定を使う CH30 の空きの見張り（`GET /media/storage`）が変わらない。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ && test "$(cargo test -p ashiato-server st30_ -- --list 2>/dev/null | grep -c ": test$")" -ge 250'` rc=0（`-- --list` で 250 本以上） / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch30_ && test "$(cargo test -p ashiato-server ch30_ -- --list 2>/dev/null | grep -c ": test$")" -ge 77'` rc=0（`-- --list` で 77 本以上）

## Task 2: バックアップの異常の判定（サーバ。純粋な関数）

`crates/server/src/backup/alert.rs`（新規。`judge(mode, record, newest_manifest_at, progress, chosen, now) -> Judged { Pending | Ready(Option<BackupAlert>) }` と定数）。試験は同じファイルの `#[cfg(test)]`（`ch39_judge_`）。design D2（仮）〜D5（仮）。

- [x] 2.1 D3 の数え始め・D4 の待つ条件・D5 の優先を書き、境界を純粋な試験で固定する（`BACKUP_ALERT_AFTER`・`BOOT_SETTLE_LIMIT`・`RUNNING_LIMIT` を名指し。50 時間ちょうどは判定しない）。
  Scenario: `最後に取れてから 50 時間を超えると取れていないと判定する` / `1 回失敗しても翌日に取れれば判定しない` / `一度も取れていなければ最初に取りにいった時刻から数える` / `前の版の状態の記録で一度も取れていなければ、次に取りにいくまで判定しない` / `最後に取れた時刻が今より先なら、その後の失敗から数える` / `最後に取れた時刻が今より先で、その後に失敗が無ければ判定しない` / `選んだ置き場に 50 時間届かず既定の置き場に取れていれば、選んだ置き場に届かないと判定する` / `置き場を選んでいなければ、選んだ置き場に届かないと判定しない` / `取れていない間は、選んだ置き場に届かないより取れていないを返す` / `状態を読めない間は、取れていないより状態を読めないを返す` / `置き場を選び直した直後は、選んだ置き場に届かないと判定しない` / `選んだ置き場に最後に取れた時刻が今より先なら、選び直してからの回で数える` / `設定を読めずに予定の仕事を起こしていなければ、状態を読めないと判定する` / `状態の記録があるのに読めなければ、状態を読めないと判定する` / `開発用にバックアップを切っていれば何も返さない` / `起動の後の取り直しが済むまでは判定を待つ` / `起動の後の取り直しが取れれば判定しない` / `起動の後の取り直しが失敗すれば、すぐ判定する` / `起動の後の取り直しが始まらなくても、起きてから 2 時間で判定する` / `組を取っている途中は判定を待つ` / `24 時間を超えて終わらない組の途中は判定する` / `古い組を消さなかった回は異常に数えない`。
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server --lib ch39_judge_ && test "$(cargo test -p ashiato-server --lib ch39_judge_ -- --list 2>/dev/null | grep -c ": test$")" -ge 22'` rc=0（`-- --list` で 22 本以上）

## Task 3: 異常の台帳（サーバ）

`migrations/<YYYYMMDDHHMM>_server_alert_ledger.sql`（新規）と `.down.sql`・`migrations/ORDER`・`crates/server/src/server_alert_store.rs`（新規。`judge_and_record`）。試験は `crates/server/src/ch39_ledger_tests.rs`（新規）。design D8。

- [x] 3.1 移行を書く（D8 の列・書き換えと削除を拒むトリガ・`delivered` の一意の索引）。`.down.sql` は表を落とす。`server_alert_store::judge_and_record(pool, user, now, device_id, judged)` が助言ロックの中で続いている異常を読み、`opened` / `changed` / `closed` / `delivered` を足して、返す 1 件ごとの異常の識別子と数え始めを返す（`backup_unreadable` の数え始めはその種類になった行の `judged_at`）。`Pending` のときは呼ばない。
  Scenario: `新しく起きた異常は台帳に始まりが 1 行残る` / `種類が変わると台帳に 1 行残る` / `直ると台帳に直ったことが 1 行残る` / `端末に初めて返した異常が台帳に残る` / `種類が変わっても届けた行は増えない` / `端末識別子の無い問い合わせはサーバの異常を届けたことを残さない` / `サーバの異常の台帳の行は書き換えられない` / `サーバの異常の台帳に記録の値と置き場の場所が載らない`。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_ledger_ && test "$(cargo test -p ashiato-server ch39_ledger_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` rc=0（`-- --list` で 8 本以上） / `tools/check-migrations.sh` rc=0 / `scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0

## Task 4: 口 `GET /server-alerts` と、組で確かめる材料（サーバ）

`crates/server/src/lib.rs`（handler・router・`ServerAlertsResponse` など）・`collector_scope.rs`（許す口に 1 行）・`bin/openapi.rs`・`docs/openapi.json`・`crates/server/tests/fixtures/server-alerts/`（新規）。試験は `crates/server/src/ch39_api_tests.rs`（新規）。design D1（仮）・D5（仮）・D15。

- [x] 4.1 handler を書く（`authorize` → 様子を読む → `spawn_blocking` で状態の記録と置き場の組の目録の最新の時刻を読む（D3 の 1）→ `alert::judge` → `Ready` なら `server_alert_store::judge_and_record`）。台帳を読むのも書くのも `Pending` でないときだけ。`tools/check-openapi.sh` の生成物を更新する。
  Scenario: `選んだ置き場に届かない 1 件は、選んだ置き場に最後に取れた時刻を持つ` / `収集アプリの資格情報でサーバの異常の一覧を読める` / `画面のログインでサーバの異常の一覧を読める` / `衛星の資格情報ではサーバの異常の一覧を読めない` / `資格情報の無い要求ではサーバの異常の一覧を読めない` / `異常が無ければ空の一覧が返る` / `判定を待っている間は一覧を返さない` / `種類が重くなっても異常の識別子は変わらない` / `直ってからまた起きた異常は別の識別子になる` / `サーバの異常の一覧に置き場の場所と記録の値が出ない` / `バックアップの状態のエンドポイントは画面のログインにだけ返したまま` / `判定を待つ間はサーバの異常の台帳に書かない` / `状態を読めない 1 件は、その種類になったと判定した時刻を数え始めに持つ` / `壊れた状態の記録を次の回が書き直した後は、置き場の組の時刻から数える`（置き場に目録のある組を置き、`last_success` の無い状態の記録を書いて読む）。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_api_ && test "$(cargo test -p ashiato-server ch39_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 14'` rc=0（`-- --list` で 14 本以上） / `./tools/check-openapi.sh` rc=0
- [x] 4.2 組で確かめる材料を作る（D15）: `ch39-stale.json`・`ch39-stale-never.json`・`ch39-chosen-unavailable.json`・`ch39-unreadable.json`（実際の応答と、識別子と時刻を除いた形を比べる）と `ch39-unknown.json`（領域 `backup` の知らない種類 1 件と、知らない領域 1 件。手で書き、`ServerAlertsResponse` として読めることだけを比べる）を置く。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_api_fixture_ && test "$(cargo test -p ashiato-server ch39_api_fixture_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` rc=0（`-- --list` で 5 本以上）
- [x] 4.3 ST44 の認可の試験と CH35 の `GET /outages` の試験が変わらず通る。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st44_ && test "$(cargo test -p ashiato-server st44_ -- --list 2>/dev/null | grep -c ": test$")" -ge 24'` rc=0（`-- --list` で 24 本以上） / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_api_ && test "$(cargo test -p ashiato-server ch35_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` rc=0（`-- --list` で 5 本以上）

## Task 5: 台帳を書き出しに入れない（サーバ）

`crates/server/src/export.rs` の分類の正本。試験は `crates/server/src/ch39_ledger_tests.rs`（`ch39_export_`）。design D9（仮）。

- [x] 5.1 `server_alert_ledger` を `Class::Exclude`（理由つき）で足す。行のある台帳で書き出し、zip に台帳のファイルが無いことと、書き出しが止まらないことを見る。
  Scenario: `サーバの異常の台帳は書き出しに入らない`。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_export_ && test "$(cargo test -p ashiato-server ch39_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0（`-- --list` で 1 本以上） / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server export_view_columns_ && test "$(cargo test -p ashiato-server export_view_columns_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0（`-- --list` で 2 本以上）

## Task 6: PC の決め方と通知（札 `backup`）

`crates/collector-windows/src/server_alert_notice.rs`（新規。応答を読む・純粋な `decide`・覚え `server-alert-notice.json`・文面・問い合わせの口 `ServerAlertQuery` と別の糸で待たない `ServerAlertPoller`）・`toast.rs`（`BACKUP_TAG`）・`sender.rs`（`HttpServerAlertQuery`。200 以外は「届かない」と同じ）。試験は `server_alert_notice.rs` の `#[cfg(test)]`（`ch39_notice_`。Task 4.2 の材料を `include_str!` で読む）。design D6（仮）・D7（仮）・D15。

- [x] 6.1 D6 の決め方と D7 の文面を書き、純粋な試験で固定する（重さの表を名指し）。覚えは `NoticeStore` と同じ形で読み書きし、起動し直しを「書いて読み直す」で試す。
  Scenario: `新しいサーバの異常で音つきの通知が 1 通出る` / `続くサーバの異常では音を鳴らさずに通知が残る` / `種類が重くなるとサーバの異常の通知がもう 1 回鳴る` / `種類が軽くなるとサーバの異常の通知は音を鳴らさずに差し替わる` / `軽くなった後にまた重くなっても、鳴らした種類より重くなければ鳴らない` / `サーバの異常が直ると通知が黙って消える` / `サーバに届かない間はサーバの異常の通知が変わらない` / `判定を待っている間はサーバの異常の通知が変わらない` / `知らない種類の 1 件は飛ばす` / `一度も取れていなければ文面にそう出る` / `サーバの異常の通知に記録の値と置き場の場所が載らない` / `起動し直しても同じサーバの異常では鳴らない` / `同じサーバの異常でも端末ごとに 1 回鳴る`（PC の側。携帯の側は 9.1） / `選んだ置き場に届かない通知は選んだ置き場の時刻と既定の置き場のことを出す` / `状態を読めない通知は時刻を出さない` / `取れていないから状態を読めないに変わっても鳴らない` / `選んだ置き場に届かないから状態を読めないに変わるともう 1 回鳴る` / `前の版のサーバで一覧が読めなくても通知は変わらない` / `出せなかったサーバの異常の通知は次の契機で音つきで出る`（PC の側）。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch39_notice_ && test "$(cargo test -p ashiato-collector-windows --lib ch39_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 19'` rc=0（`-- --list` で 19 本以上）

## Task 7: PC の収集アプリの契機と見張り

`crates/collector-windows/src/runtime.rs`（`poll_outages` の隣に `poll_server_alerts`、`attach_notices` に問い合わせの差し替え口（`ServerAlertQuery`）を足す）・`watch.rs`（途切れの後に 1 回問い合わせ、同じ `decide` と覚え）・`main.rs`（見張りに本物の問い合わせを渡す）。試験は `runtime.rs` と `watch.rs` の `#[cfg(test)]`。design D6（仮）。

- [x] 7.1 収集アプリの契機に足す。偽の問い合わせで、時計の測定の契機に 1 回だけ端末識別子つきで問い合わせること、測り直しの契機・送り先の確認待ちでは問い合わせないこと、通知を出せなくても送る周期が続くことを見る。
  Scenario: `PC はサーバの異常の一覧を時計の測定の契機で 1 回読む` / `サーバの異常の通知を出せなければ諦めたことがログに残る` / `サーバの異常の通知を出せなくても収集は止まらない`（どちらも PC の側。携帯の側は 9.2）。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch39_pc_poll_ && test "$(cargo test -p ashiato-collector-windows --lib ch39_pc_poll_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0（`-- --list` で 4 本以上）
- [x] 7.2 見張りに足す。CH35 の試験 `収集アプリが止まっていれば見張りが途切れを知らせる` の要求の数の assert を「途切れ 1 件とサーバの異常の一覧 1 件、どちらも端末識別子つき」に直す（印の名前は変えない）。見張りの入口と収集アプリの入口を同じ `server-alert-notice.json` で交互に通す試験を書く。途切れの問い合わせが届かなかった回も一覧を 1 回問い合わせることを試験する。
  CH35 の「要求を送らない」系の 5 本（`収集アプリが動いていれば見張りは問い合わせない`・`送り先の確認待ちの PC では見張りは何もしない`・`自動起動を外した PC では見張りは何もしない`・`設定の無い PC では見張りは何もしない`・`見張りは記録を送らない`）の試験に、サーバの異常の一覧の問い合わせも 0 件であることの assert を足す（印の名前は変えない。review/spec.md R7）。
  Scenario: `PC の収集アプリが止まっていれば見張りがサーバの異常を知らせる` / `見張りが鳴らしたサーバの異常で PC の収集アプリは鳴り直さない`。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch39_watch_ && test "$(cargo test -p ashiato-collector-windows --lib ch39_watch_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0（`-- --list` で 3 本以上） / `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_watch_run_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_watch_run_ -- --list 2>/dev/null | grep -c ": test$")" -ge 13'` rc=0（`-- --list` で 13 本以上）
- [x] 7.3 CH35 の PC の通知と ST56 の通知が変わらない。
  検証: `./openspec/changes/ch39-notify-server-anomalies/check-ch35-unchanged.sh` rc=0（`-- --list` で 77 本以上。入口の中の下限） / `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib st56_ && test "$(cargo test -p ashiato-collector-windows --lib st56_ -- --list 2>/dev/null | grep -c ": test$")" -ge 68'` rc=0（`-- --list` で 68 本以上）

  （訂正 2026-12-12: 検証の入口を「bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_ -- --list 2>/dev/null | grep -c ": test$")" -ge 90'」から上の入口に。受け入れ条件は変えない。理由: 下限 90 本はソースの fn ch35_ の数（93）から数えた誤り。Linux の --lib で走る ch35_ は main（merge-base）でも 77 本で、CH39 は ch35_ の試験を足しも消しもしない。77 本が全部通っても下限で必ず落ちる 実証: evidence.jsonl 2026-12-12T12:12:58+00:00 FAIL。承認: machine: evidence.jsonl 2026-12-12T12:27:53+00:00 PASS。記録: plan-corrections.md）
## Task 8: PC の通知を本物の Windows で確かめる

`crates/collector-windows/tests/runtime_windows.rs`（`ch39_win_`）。design D7（仮）。

- [x] 8.1 種類 `backup_stale` を返す試験のサーバに対して収集アプリの通知の処理（`ServerAlertPoller` と本物の `toast.rs`）を走らせ、Windows の通知の履歴に札 `backup` の 1 件があり、札 `outage` の通知と別であること、2 回目（同じ異常）の差し替えが `SuppressPopup` 付きで履歴の中身だけが変わることを見る。終わりに通知を消す。
  Scenario: `PC のサーバの異常の通知は途切れと別の札で Windows の通知に出る` / `PC のサーバの異常の音なしの差し替えは画面の端に出ない`。
  検証: Windows で `bash -c 'cargo test -p ashiato-collector-windows --test runtime_windows ch39_win_ -- --test-threads=1 && test "$(cargo test -p ashiato-collector-windows --test runtime_windows ch39_win_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0（CI の Windows の job。`-- --list` で 2 本以上）
  - 記録: CI run 49232078035（head fb3b696）の collector-windows-runtime で ok

## Task 9: 携帯の決め方・通知・契機

`collector-android/app/src/main/kotlin/dev/ashiato/collector/` の `ServerAlertPoller.kt`（新規。応答を `ignoreUnknownKeys` で読む。自分の糸を持たず `StoragePoller` と同じ糸に積む。D6）・`ServerAlertNotice.kt`（新規。純粋な `decide` と SharedPreferences の覚え）・`ServerAlertNotifier.kt`（新規。チャネル `backup`）・`StoragePoller.kt` / `StorageNotice.kt`（最後に読めた空きのレベル `last_read_level` を残す）・`LocationService.kt`（2 か所で `storagePoller.poll()` の後に `serverAlertPoller.poll()`）。
試験は `app/src/test/kotlin/dev/ashiato/collector/Ch39ServerAlertNoticeTest.kt` と `Ch39ServerAlertServiceTest.kt`（新規。Robolectric。Task 4.2 の材料を写さずに試験の資源として読む。置き方は `Ch35OutageReasonTest` に合わせる）。design D6（仮）・D7（仮）・D11（仮）・D15。

- [x] 9.1 決め方・文面・重なりを書き、Robolectric で確かめる（PC の 6.1 と同じ規則。D11 の重なりは携帯だけ。PC と同じ名前の印を携帯の試験にも置く）。
  Scenario: `携帯で空きの通知がバックアップの止まる段なら取れていないを出さない` / `携帯で空きのレベルが下がった後は取れていないを音つきで出す` / `携帯で空きの通知が出ていても選んだ置き場に届かないは出す` / `携帯のサーバの異常の通知はバックアップのチャネルで出る` / `同じサーバの異常でも端末ごとに 1 回鳴る`（携帯の側） / `新しいサーバの異常で音つきの通知が 1 通出る` / `種類が重くなるとサーバの異常の通知がもう 1 回鳴る` / `サーバの異常が直ると通知が黙って消える` / `知らない種類の 1 件は飛ばす` / `起動し直しても同じサーバの異常では鳴らない`（同じ SharedPreferences で作り直す） / `続くサーバの異常では音を鳴らさずに通知が残る` / `種類が軽くなるとサーバの異常の通知は音を鳴らさずに差し替わる` / `軽くなった後にまた重くなっても、鳴らした種類より重くなければ鳴らない` / `サーバに届かない間はサーバの異常の通知が変わらない` / `判定を待っている間はサーバの異常の通知が変わらない` / `一度も取れていなければ文面にそう出る` / `サーバの異常の通知に記録の値と置き場の場所が載らない` / `選んだ置き場に届かない通知は選んだ置き場の時刻と既定の置き場のことを出す` / `状態を読めない通知は時刻を出さない` / `取れていないから状態を読めないに変わっても鳴らない` / `選んだ置き場に届かないから状態を読めないに変わるともう 1 回鳴る` / `前の版のサーバで一覧が読めなくても通知は変わらない` / `出せなかったサーバの異常の通知は次の契機で音つきで出る`（携帯の側）。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch39ServerAlertNoticeTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch39ServerAlertNoticeTest*.xml | grep -c "<testcase ")" -ge 23'` rc=0（23 本以上）
- [x] 9.2 契機に足す。位置の生存信号の契機（起動時と 6 時間ごと）に端末識別子つきで 1 回だけ問い合わせること、通知の権限が無くても記録と生存信号の送信が続き、ログに `server_alert_notice_skipped` が残ることを見る。同じ契機で空きのレベルが `backup_stopped` に変わったとき、その契機の判断がそのレベルを使う（空きの読み出しが終わってから一覧を読む）ことを、空きの応答を遅らせた偽のサーバで見る（review/spec.md R4）。
  Scenario: `携帯はサーバの異常の一覧を途切れの問い合わせの契機で 1 回読む` / `サーバの異常の通知を出せなければ諦めたことがログに残る` / `サーバの異常の通知を出せなくても収集は止まらない`（どちらも携帯の側）。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch39ServerAlertServiceTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch39ServerAlertServiceTest*.xml | grep -c "<testcase ")" -ge 4'` rc=0（4 本以上）
- [x] 9.3 CH30 の空きの通知と CH35 の途切れの通知が変わらない。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch30StorageNoticeTest*" --tests "*Ch35OutageReasonTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch30StorageNoticeTest*.xml collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch35OutageReasonTest*.xml | grep -c "<testcase ")" -ge 22'` rc=0（22 本以上）

## Task 10: 画面の帯

`web/src/ServerAlertBand.tsx`（新規）・`Root.tsx` の `Bands`・`messages.ts`・`web/src/serverAlerts.ts`（新規。応答の型と文面の組み立て）。試験は `web/e2e/ch39-server-alert-band.spec.ts`（新規。本物のブラウザ）と `web/src/__tests__/server-alert-band.test.tsx`（形の守りと文面の組み立てだけ）。design D10（仮）・D12（仮）・D15。

- [x] 10.1 帯を書き、`Bands` の `OutageBand` の次に置く。頁の読み込みで `/api/server-alerts` を 1 回。`ready` で知っている 1 件があるときだけ出す。文面は D7。
  検証: `bash -o pipefail -c 'cd web && npx vitest run src/__tests__/server-alert-band.test.tsx 2>&1 | tee "$TMPDIR/vt.log" && grep -Eq "Tests +[1-9][0-9]* passed" "$TMPDIR/vt.log"'` rc=0
- [x] 10.2 本物のブラウザで確かめる（D12: 表示の Scenario は `page.route` で Task 4.2 の材料を返す。端末識別子の Scenario はブラウザが送った要求の URL を見る）。アサートは帯の有無・文字・問い合わせの回数と URL。
  Scenario: `サーバの異常があると 1 日の画面の上に帯が出る` / `サーバの異常の帯は稼働状況の頁にも出る` / `サーバの異常が無ければ帯は出ない` / `判定を待っている間はサーバの異常の帯が出ない` / `サーバの異常の問い合わせに失敗したら帯は出ない` / `サーバの異常の帯は頁を開いたときに 1 回だけ問い合わせる` / `知らない種類の 1 件は帯に出ない` / `画面はサーバの異常の一覧を端末識別子を添えずに問い合わせる`。
  検証: `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/ch39-server-alert-band.spec.ts 2>&1 | tee "$TMPDIR/et.log" && test "$(grep -Eo "[0-9]+ passed" "$TMPDIR/et.log" | tail -1 | cut -d" " -f1)" -ge 8'` rc=0（8 本以上）
- [x] 10.3 CH35 の途切れの帯が変わらない。
  検証: `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/ch35-outage-band.spec.ts 2>&1 | tee "$TMPDIR/et35.log" && test "$(grep -Eo "[0-9]+ passed" "$TMPDIR/et35.log" | tail -1 | cut -d" " -f1)" -ge 9'` rc=0（9 本以上）

## Task 11: 縦串・申し送り・全体の検査

`tools/smoke.d/<YYYYMMDDHHMM>_ch39-server-alerts.sh`（新規）・`tools/check-no-push-relay.sh`（新規）・`docs/handoff/`（上流の段で書いた。実装と食い違えば直す）・`docs/changes/CH39.md`。

- [x] 11.1 縦串のスクリプトを足す: 縦串のサーバ（`ASHIATO_BACKUP=off`）に収集アプリの資格情報で `GET /server-alerts?device_id=…` を引き、200・`status == "ready"`・`alerts == []` を `jq` で見る。資格情報を付けない要求が 401 になることも見る。
  検証: `scripts/quiet-run smoke -- tools/smoke.sh` rc=0
  外の中継の検査 `tools/check-no-push-relay.sh` を足す: `collector-android/app/build.gradle.kts`・`collector-android/gradle/libs.versions.toml`（あれば）・`Cargo.lock` に、押し通知・メール・チャットの中継の部品（`firebase`・`com.google.firebase`・`lettre`・`smtp`・`slack`・`twilio` などの名前）が無いことを見て、あれば名前を出して rc=1。`echo "== Scenario: サーバの異常の通知は外の中継の部品を使わない"` を置く。わざと名前を 1 つ足した一時の写しで落ちることも同じスクリプトの自己試験で見る。
  検証: `tools/check-no-push-relay.sh` rc=0
- [x] 11.2 申し送りが実装と合っている（口の名前・領域の足し方）。
  検証: `bash -c 'grep -q "server-alerts" docs/handoff/ST31.md && grep -q "server-alerts" docs/handoff/ST10.md && grep -q "CH39" docs/handoff/ST32.md'` rc=0
- [x] 11.3 全体を走らせる: Scenario の印・lint・契約・回帰。
  検証: `python3 scripts/check_scenarios.py . ch39-notify-server-anomalies` rc=0 /
  `scripts/quiet-run clippy -- cargo clippy --workspace --all-targets -- -D warnings` rc=0 /
  `./tools/check-openapi.sh` rc=0 / `tools/check-log-private.sh` rc=0 / `tools/check-migrations.sh` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch39_ && test "$(cargo test -p ashiato-server ch39_ -- --list 2>/dev/null | grep -c ": test$")" -ge 63'` rc=0（`-- --list` で 63 本以上） /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_ && test "$(cargo test -p ashiato-server st14_ -- --list 2>/dev/null | grep -c ": test$")" -ge 103'` rc=0（`-- --list` で 103 本以上）

## 人間の確認待ち（確認バッチ）

- [ ] 12.1 本人の携帯と PC で（この change を含む組み立てのサーバと収集アプリで）: サーバのバックアップの置き場を一時的に書けなくして（または選んだ置き場のドライブを外して）50 時間を超えて置くと、携帯と PC に音つきの通知が 1 通ずつ出て、ロック画面と通知の一覧に出る文面が種類の文言と日時だけである。置き場を戻して次の回が取れると、通知が黙って消える。
  CI ではサーバの本物の 2:00 の回と 50 時間の経過、本人の携帯のロック画面を再現できない。
- Scenario: 本物のサーバでバックアップが 50 時間取れないと携帯と PC に通知が出る
  > 物理: device
