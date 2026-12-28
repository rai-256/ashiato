<!-- 処置の判定: re-review -->
# CH39 コード検証（code_verify）

HEAD `9765f70b9`（merge-base `60b1818bd`）。作業ツリーで実行した。ログは `.superpowers/sdd/logs/2026121223*`。

## 申告: 22/24（`[x]` 22 件。`[ ]` は 8.1（Windows の実機の試験）と 12.1（人間の確認）の 2 件）

| 項目 | 検証コマンド（tasks.md の本文のまま） | 実測 | 一致 |
|---|---|---|---|
| 1.1 | `cargo test -p ashiato-server ch39_record_`・`--list` 4 本以上 | rc=0、4 passed | 一致 |
| 1.2 | `ch39_progress_`・6 本以上 | rc=0、13 passed | 一致 |
| 1.3 | `st30_` 250 本以上 / `ch30_` 77 本以上 | rc=0 256 passed / rc=0 76 passed と 1 ignored（`ch30_storage_volume_answers_within_a_second`。前からあるもの。`--list` は 77） | 一致 |
| 2.1 | `--lib ch39_judge_`・22 本以上 | rc=0、22 passed | 一致 |
| 3.1 | `ch39_ledger_` 8 本以上 / `tools/check-migrations.sh` / `tools/check-immutable.sh` | rc=0 10 passed / rc=0 / rc=0 | 一致 |
| 4.1 | `ch39_api_` 14 本以上 / `./tools/check-openapi.sh` | rc=0 20 passed / rc=0 | 一致（注 1） |
| 4.2 | `ch39_api_fixture_` 5 本以上 | rc=0、6 passed | 一致（注 1） |
| 4.3 | `st44_` 24 本以上 / `ch35_api_` 5 本以上 | rc=0 26 passed / rc=0 8 passed | 一致 |
| 5.1 | `ch39_export_` 1 本以上 / `export_view_columns_` 2 本以上 | rc=0 1 / rc=0 2 | 一致（注 1） |
| 6.1 | `--lib ch39_notice_`（PC）19 本以上 | rc=0、23 passed | 一致 |
| 7.1 | `--lib ch39_pc_poll_` 4 本以上 | rc=0、4 passed | 一致 |
| 7.2 | `--lib ch39_watch_` 3 本以上 / `--lib ch35_watch_run_` 13 本以上 | rc=0 / rc=0 | 一致 |
| 7.3 | `check-ch35-unchanged.sh`（機械の訂正の後） / `--lib st56_` 68 本以上 | rc=0 77 本 / rc=0 68 passed | 一致（R8） |
| 8.1 | Windows で `--test runtime_windows ch39_win_` | 走らせていない（Linux）。`tests/runtime_windows.rs` はあり、`fn ch39_win_` は 2 本 | 申告どおり `[ ]` |
| 9.1 | `*Ch39ServerAlertNoticeTest*` 23 本以上 | rc=0（コマンドの中の `test -ge 23` が真。素の実行の XML は次の 9.2 の実行で消えたので本数は写せていない） | 一致 |
| 9.2 | `*Ch39ServerAlertServiceTest*` 4 本以上 | rc=0（XML で 5 件・失敗 0） | 一致（R3） |
| 9.3 | `*Ch30StorageNoticeTest*`・`*Ch35OutageReasonTest*` 22 本以上 | rc=0 | 一致 |
| 10.1 | vitest `server-alert-band.test.tsx` | rc=0、6 passed | 一致 |
| 10.2 | playwright `ch39-server-alert-band.spec.ts` 8 本以上 | rc=0、8 passed（2.8m） | 一致 |
| 10.3 | playwright `ch35-outage-band.spec.ts` 9 本以上 | rc=0、9 passed | 一致 |
| 11.1 | `tools/smoke.sh` / `tools/check-no-push-relay.sh` | rc=0（ログに `== CH39:` の 2 節） / rc=0 | 一致（R7） |
| 11.2 | 申し送りの grep | rc=0 | 一致 |
| 11.3 | `check_scenarios.py` / clippy `-D warnings` / check-openapi / check-log-private / check-migrations / `ch39_` 63 本以上 / `st14_` 103 本以上 | すべて rc=0（`ch39_` 69 passed・`st14_` 103 passed） | 一致 |

注 1: tasks の順に 1 本のスクリプトで走らせると、3.1 の `tools/check-immutable.sh` が終わりに `docker compose down -v` で DB を落とす。そのため直後の 4.1・4.2・5.1・11.3 の `ch39_` が DB に繋がらず rc=101 で落ちた（`ch39_api_*` が FAILED。純粋な試験は ok）。e2e の土台が DB を立て直した後に同じコマンドを走らせ直すと、すべて rc=0 になった。実装の誤りではなく、走らせる順の問題として扱う。

**実測: 不一致（8 件。R1〜R8）。** `[x]` 22 件の検証コマンドの rc は申告と一致した（22/22 が rc=0）。そのうえで、緑の検証の内側で主張を固定できていない所が 8 件ある。

---

## R1. 起動の後の判定の待ち（2 時間の窓と、取り直しが済んだら待ちをやめること）が、どの試験からも固定されていない
- 成果物: `crates/server/src/backup/mod.rs:59`・`:76` / `crates/server/src/backup/alert.rs:573`・`:594`・`:620` / `crates/server/src/ch39_backup_tests.rs:152`・`:153`・`:169`・`:291`
- 根拠: `mod.rs:76` を `TimeDelta::minutes(90)` に書き換えて `cargo test -p ashiato-server ch39_` を走らせると、rc=0 で **69 passed / 0 failed**（`.superpowers/sdd/logs/20261212-234226-ct.log`）。`hours(1)` にしたときだけ `ch39_judge_boot_pending` が落ちた（起動から 1 時間ちょうどで待つかを見ているため）。Scenario「起動の後の取り直しが始まらなくても、起きてから 2 時間で判定する」は「1 時間 59 分後は待つ・2 時間 1 分後は判定」と言っている。しかし `alert.rs:620` は起動から 4 時間後しか見ていない。`ch39_backup_tests.rs:152`・`:291` は `BOOT_SETTLE_LIMIT ± 1 秒` と定数からの相対で書かれていて、値を変えても一緒に動く。上限を見るのは `:153`・`:169` の `!pending(起動 +2h)` だけなので、(1h, 2h] の値ならどれでも全部通る。`BACKUP_ALERT_AFTER`（`alert.rs:205`）と `RUNNING_LIMIT`（`ch39_backup_tests.rs:163`）には `assert_eq!` があるが、これにだけ無い。
  もう 1 つ壊した。`mod.rs:59` の `pending` から `!self.boot_settled &&` を外す（取り直しが取れても失敗しても、起きてから 2 時間は待ち続ける形）。この状態で `cargo test -p ashiato-server ch39_` を走らせると、rc=0 で **69 passed / 0 failed** だった（`.superpowers/sdd/logs/20261212-235726-ct.log`。戻した）。`ch39_judge_boot_settled_success_is_quiet`（`alert.rs:573`）と `…_failure_judges`（`:594`）は、どちらも起動から 4 時間後、つまり 2 時間の窓の外を見ているので、`finish_run()` の有無が結果に効かない。前者は記録も渡していない（`Ok(None)`。R2 と同じ分岐で抜ける）。Scenario「起動の後の取り直しが取れれば判定しない」「起動の後の取り直しが失敗すれば、すぐ判定する」は固定されていない
- kind: technical
- 提案: 判定の試験に、起動から 1:59（`Pending`）と 2:01（`backup_stale`）を絶対時刻で書いた assert を足し、`assert_eq!(BOOT_SETTLE_LIMIT, TimeDelta::hours(2))` を置く。取り直しの 2 本は、起動から 2 時間の窓の内側（例: 起動 +15 分）で、記録（3 日前に取れた）を渡して判定する
- 処置: fixed 2.1 —— `ch39_judge_boot_pending` に `assert_eq!(BOOT_SETTLE_LIMIT, TimeDelta::hours(2))` と、起動から 1:59（`Pending`）・2:01（`backup_stale`）を絶対時刻で書いた assert を足した。取り直しの 2 本（`…_settled_success_is_quiet`・`…_settled_failure_judges`）は 2 時間の窓の内側（起動 +15 分）で、`finish_run()` の前は `Pending`、後は前者が取れた記録で `Ready(None)`、後者が 3 日前の記録と失敗で `backup_stale` を見る。壊して確かめた: `BOOT_SETTLE_LIMIT` を 90 分にすると `ch39_judge_boot_pending` が落ち、`pending` から `!self.boot_settled &&` を外すと取り直しの 2 本が落ちる（どちらも戻した）
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）
- 判定: ADDRESSED（re-review 2 @925fee27026f40386b21b2211ce58c001efd7881）
- 判定: ADDRESSED（re-review 3 @66591942952a2f7afb4a9beeaa9e8940b28536ab）
- 判定: ADDRESSED（re-review 4 @ae501d3edfd326b399444d1869290a99039ed130）
- 判定: ADDRESSED（re-review 5 @a0b02f4014d25bcdca68e78fc9b540e695118170）
- 判定: ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）
- 判定: ADDRESSED（re-review 7 @625f0497c5911a827edc4108c9d933fd4a536cfc）
- 判定: ADDRESSED（re-review 8 @32e4b54cebe50806f7b301e64939e496b8ce5d53）
- 判定: ADDRESSED（re-review 9 @f8bbe4f314e6dac69b809f3ef6a2a601eb2c3fe4）
- 判定: ADDRESSED（re-review 10 @f61ba542a893ef6bad2ddf926a10ab2ccefe9e68）

## R2. 状態の記録 `status.json` が無いと、置き場の最後の組が何十日前でも「取れていない」を知らせない
- 成果物: `crates/server/src/backup/alert.rs:106` / `crates/server/src/backup/status.rs:161` / design D5（`design.md:108`「ファイルが無いのは『まだ取りにいっていない』」）
- 根拠: `alert.rs` に一時の試験を足して実行し、終わった後に消した（`git status` は元に戻った）。条件は `BackupState::Running`・起動の待ちは済み・`record = Ok(None)`・既定の置き場の目録の最新が `2026-11-01T02:00Z`・now が `2026-12-11T03:00Z`（40 日後）。`judge` の戻りは **`Ready(None)`**（`CVTMP judged=Ready(None)`、rc=0）。`Ok(None)` の分岐（`alert.rs:106`）が、目録の時刻（D3 の数え始めの 1）を見る前に抜けている。実行で確かめたのは「状態の記録が無く、置き場に古い組がある」という条件だけ（記録が消された・失われた場合に当たる）。その後に回が走って記録を書き直せば数え始めが戻るが、それまでは置き場の組がどれだけ古くても黙る。記録を書けない・回が始まらない状態が続けば、黙ったままになる（この続く経路は実行していない）。D3 には「壊れた記録を次の回が書き直しても、置き場の組から最後に取れた時刻が戻る」とあるが、「無い」記録はこの規則の外にある。バックアップが取れないまま本人に届かない経路で、取れなかった日の写しは後から作れない
- kind: premise
- 提案: `Ok(None)` でも目録の時刻があれば、D3 の 1 で数える（記録が無い＝まだ取りにいっていない、という前提は、置き場に組がある時点で成り立たない）。spec の Scenario に「状態の記録が無く、置き場の組が 60 時間前」を足す
- 処置: escalated —— 前提（design D5「ファイルが無いのは『まだ取りにいっていない』」）が崩れた A（loss: uncaptured）として本人に返した Q-S1 に、本人が「知らせる（組の時刻、組も無ければ起こした時刻から 50 時間）」と答えた（`deep.md` の「settle」Q-S1）。その答えに沿って D16 を確定した。`Ok(None)` でも空の記録として D3 の順で数え、置き場の組の目録の時刻、組も無ければ予定の仕事を起こした時刻（`BackupProgress.booted_at`）から 50 時間で `backup_stale` を返す。spec の要件の文と Scenario 2 本、試験 `ch39_judge_missing_record_uses_manifest_time`・`ch39_judge_missing_record_without_sets_counts_from_boot` がある。`Ok(None)` を `Ready(None)` に戻すと 2 本とも落ちる

## R3. 携帯の「空きの読み出しが終わってから一覧を読む」（review/spec.md R4・D6）の試験は、直列の executor の上で走っている。問い合わせを別の糸に載せても通った（1 回の実行）
- 成果物: `collector-android/app/src/test/kotlin/dev/ashiato/collector/Ch39ServerAlertServiceTest.kt:23`・`:59` / `LocationServiceTest.kt:208`（`newOutageExecutor()` を `DirectExecutorService` に差し替え） / `LocationService.kt`（`serverAlertPoller` の `executor = outageExecutor`）
- 根拠: `LocationService.kt` の `serverAlertPoller` の `executor = outageExecutor` を `Executors.newSingleThreadExecutor()`（空きの問い合わせと別の糸）に書き換えた。その状態で `:app:testDebugUnitTest --tests '*Ch39ServerAlertNoticeTest*' --tests '*Ch39ServerAlertServiceTest*'` を走らせると、rc=0・`Ch39ServerAlertServiceTest` は tests=5 failures=0 だった（戻した後に `git status` が元どおりであることを確かめた）。試験の偽の空きの応答は `Thread.sleep(20)` で遅らせている（`:23`）。しかし試験の土台が executor を呼び出し元でそのまま走る形にしているので、遅らせても並びは変わらず、「同じ 1 本の糸に積む」ことを観測していない
- kind: technical
- 提案: この試験だけは本物の単一スレッドの executor（`newOutageExecutor` を差し替えない）で走らせ、空きの応答を遅らせた上で、`backup_stopped` を読んだ契機に `backup_stale` の通知が出ないことを見る。別の糸に載せたら落ちることを、一度壊して確かめる
- 処置: fixed 9.2 —— `Ch39ServerAlertServiceTest` に、`newOutageExecutor` を差し替えない本物の単一スレッドの executor で走る `SerialService` と試験「空きの読み出しと同じ1本の糸で後に一覧を読む」を足した。空きの応答を 200ms 遅らせ、その間に一覧を読んだら覚える。`backup_stopped` を読んだ契機で一覧は 1 回だけ読まれ、空きの読み出しの途中には読まれず、`backup_stale` の通知が出ないことを見る。`LocationService.kt` の `serverAlertPoller` の `executor` を `Executors.newSingleThreadExecutor()` に壊すとこの 1 本が落ちる（戻した）
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）
- 判定: ADDRESSED（re-review 9 @f8bbe4f314e6dac69b809f3ef6a2a601eb2c3fe4）

## R4. 携帯の Scenario「選んだ置き場に届かない通知は選んだ置き場の時刻と既定の置き場のことを出す」の試験は、時刻も「既定の置き場」の一文も見ていない
- 成果物: `collector-android/app/src/test/kotlin/dev/ashiato/collector/Ch39ServerAlertNoticeTest.kt:92-95` / `ServerAlertNotifier.kt`（`body` の `CHOSEN_UNAVAILABLE`）
- 根拠: `ServerAlertNotifier.body` の `CHOSEN_UNAVAILABLE` の文面を `"選んだ置き場に最後に取れたのは"`（日時と「いまは既定の置き場にだけ取っています」を消した形）に書き換えた。その状態で同じ gradle を走らせると、rc=0・`Ch39ServerAlertNoticeTest` は tests=24 failures=0 だった（戻した）。試験の assert は `contains("選んだ置き場に最後に取れたのは")` の 1 つだけ。携帯の試験には日時の文字列を見る assert が 1 つも無い（`grep -n "12/\|02:00"` が 0 件）。PC の同じ Scenario（`server_alert_notice.rs:201-206`）は日時と既定の置き場の一文まで固定している
- kind: technical
- 提案: 携帯の試験でも、本文が日時（端末の時刻帯の `M/d HH:mm`）と「いまは既定の置き場にだけ取っています」を持つことを assert する。時刻帯は試験の中で固定する
- 処置: fixed 9.1 —— `ServerAlertNotifier.body` に時刻帯の引数（既定は端末の時刻帯）を足し、試験「選んだ置き場の文面」は本文の全文を `assertEquals` で見る: `Asia/Tokyo` で「選んだ置き場に最後に取れたのは 12/9 02:00 です。いまは既定の置き場にだけ取っています」、UTC で「… 12/8 17:00 …」
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）
- 判定: ADDRESSED（re-review 9 @f8bbe4f314e6dac69b809f3ef6a2a601eb2c3fe4）

## R5. 通知の日時の書き方が PC だけ `12/09`。spec は `M/D HH:mm` で、携帯と画面は `12/9`。PC の試験は実装の出力の `12/09` を固定している
- 成果物: `crates/collector-windows/src/server_alert_notice.rs:476`（`(at + Duration::hours(9)).format("%m/%d %H:%M")`）・`:204` / `collector-android/.../ServerAlertNotifier.kt:56`（`"M/d HH:mm"`・`ZoneId.systemDefault()`） / `web/e2e/ch39-server-alert-band.spec.ts`（`"12/9 02:00"`） / spec `data-durability/spec.md:333` / design D7（「途切れの通知と同じ書き方」）
- 根拠: 材料 `ch39-chosen-unavailable.json` の `last_success_at = 2026-12-08T17:00:00Z` を python の `datetime`（+09:00）で独立に組み直すと、`M/D HH:mm` は `12/9 02:00` になる。PC の `ch39_notice_chosen_unavailable_text` は `12/09 02:00` を固定していて、6.1 で rc=0 で通る。画面の e2e は `12/9 02:00` で通る（10.2 rc=0）。同じ異常で、PC は `12/09`、携帯と画面は `12/9` と出る。PC は時刻帯も「端末の時刻帯」（spec:333）ではなく +9 時間の固定。ただ、D7 は「途切れの通知と同じ書き方」と書いていて、CH35 の PC の途切れの通知（`outage_notice.rs:221`）も `%m/%d` なので、spec と design の間で食い違っている
- kind: conflict
- 提案: `M/D`（ゼロ詰め無し）と「途切れの通知と同じ」のどちらを正にするかを決める。PC の書式か spec の記法のどちらかを揃え、PC の試験の期待値を spec の側から書き直す
- 処置: fixed D7 仮 —— spec（端末の時刻帯の `M/D HH:mm`）を正にして PC を揃えた。`server_alert_notice::body` は `chrono::Local` で端末の時刻帯にし、`%-m/%-d %H:%M`（ゼロで詰めない）で書く（試験が時刻帯を固定する `body_in` を足した）。PC の試験 `ch39_notice_chosen_unavailable_text` の期待値を spec の側から `12/9 02:00`（+09:00）・`12/8 17:00`（UTC）の全文に書き直した。`%m/%d` に戻すと落ちる（戻した）。design D7（仮）に決めと反転条件を書き、「途切れの通知と同じ書き方」の食い違いを消した（CH35 の PC の途切れの通知は CH35 の振る舞いなので変えない）
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）

## R6. 台帳の「書き換えられない」の試験の UPDATE は、トリガが無くても形の制約で拒まれる。トリガを観測していない
- 成果物: `crates/server/src/ch39_ledger_tests.rs:254`（`UPDATE core.server_alert_ledger SET event = 'closed'`） / `migrations/202612121700_server_alert_ledger.sql`（`server_alert_ledger_shape`・`server_alert_ledger_append_only`）
- 根拠: 使い捨ての `postgres:17-alpine` に、移行のうち表と索引だけ（トリガと関数を外したもの）を当て、`opened` の行を 1 行入れて確かめた（終わった後にコンテナは止めた）。試験と同じ `UPDATE … SET event = 'closed'` は **`ERROR: … violates check constraint "server_alert_ledger_shape"`** で拒まれる。値だけを変える `UPDATE … SET judged_at = now() - interval '1 day'` は **`UPDATE 1`** で通り、`DELETE` も `DELETE 1` で通った。試験の `update.is_err()` は、トリガを消しても、トリガを `BEFORE DELETE` だけに狭めても緑のまま。トリガを観測しているのは DELETE の半分だけ。`grep -rc TRUNCATE crates/server/src/ch39_*.rs` の合計は 0 で、`BEFORE TRUNCATE` のトリガはどの試験も触れていない。3.1 の検証に挙がる `tools/check-immutable.sh` と `tools/check-immutable.d/*.sh` も、`server_alert` に 1 か所も触れていない（grep で 0 件）。この検査が新しい移行について確かめるのは「2 回当てても壊れない」ことまでで、台帳の書き換えの拒否は見ていない
- kind: technical
- 提案: UPDATE は形の制約に触れない列（`judged_at` など）で投げる。誤りの文言が「追記のみ」であることまで見る
- 処置: fixed 3.1 —— `ch39_ledger_is_append_only` は、形の制約に触れない `UPDATE … SET judged_at = judged_at - interval '1 day'`・`DELETE`・`TRUNCATE` を 1 文ずつ取引の中で撃って戻し、誤りの文言が「追記のみ」（トリガの `RAISE`）であることと、行が残ることを見る。使い捨てにせず試験の DB の取引の中でトリガ 2 つを外すと、同じ UPDATE は `UPDATE 2` で通り、トリガがあれば「サーバの異常の台帳（server_alert_ledger）は追記のみ」で拒まれることを確かめた（ROLLBACK で戻した。トリガは 2 つとも残っている）
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）
- 判定: ADDRESSED（re-review 3 @66591942952a2f7afb4a9beeaa9e8940b28536ab）
- 判定: ADDRESSED（re-review 4 @ae501d3edfd326b399444d1869290a99039ed130）

## R7. 外の中継の検査は名前の一覧との照合で、一覧に無いメールの部品を足しても通る
- 成果物: `tools/check-no-push-relay.sh:13`（`pattern=`） / spec の Scenario「サーバの異常の通知は外の中継の部品を使わない」
- 根拠: `tools/check-no-push-relay.sh` と対象のファイルを一時の木に写して走らせた。何も足さない写しは rc=0。`gradle.lockfile` に `com.google.firebase:firebase-messaging` を足すと rc=1（`NG …: firebase`）で、守りは効いている。一方、`Cargo.lock` に SMTP の crate の `mail-send` を足すと **rc=0** で通った。スクリプトの冒頭にも「限界: 名前の一覧に無い部品…は見つけない」とある。Scenario は「中継の部品は無い」と言い切っているが、検査は「一覧の名前が無い」までしか見ない（主張と検査の階層の違い）
- kind: technical
- 提案: 限界を受け入れるなら、Scenario の担保が名前の一覧までであることを spec か design に書く。広げるなら、`mail` / `push` / `notify` を名前に持つ部品を一覧に足すか、依存を足した差分を出して人が見る形にする
- 処置: fixed D17 —— `tools/check-no-push-relay.sh` の名前に、中継の部品が名前に持ちやすい語（`mail`・`push`・`apns`・`fcm`・`imap`・`ntfy`・`gotify`・`webhook`・`matrix-sdk`）の部分一致を足した（いまの依存には当たらない）。自己試験に、Cargo.lock の `mail-send` で落ちることと、中継でない crate で通ることを足した。それでも残る限界（どの語も持たない部品・標準の HTTP で直に呼ぶコード）を、スクリプトの冒頭と design D17 に Scenario の担保の範囲として書いた
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）
- 判定: ADDRESSED（re-review 2 @925fee27026f40386b21b2211ce58c001efd7881）

## R8. tasks.md 7.3 の本文に「`-- --list` で 90 本以上」が残っている（訂正後の入口は 77 本を見る）
- 成果物: `openspec/changes/ch39-notify-server-anomalies/tasks.md:95` / `check-ch35-unchanged.sh`
- 根拠: `grep -n "90 本以上" tasks.md` → `:95`。訂正の後の入口 `check-ch35-unchanged.sh` は `test "$n" -ge 77` で、実測は `ch35_ の試験: 77 本（下限 77）` rc=0。CH39 が `ch35_` の試験を足しも消しもしていないことは、`git diff 60b1818bd..HEAD -- crates/collector-windows | grep -cE '^[+-].*fn ch35_'` = 0 で確かめた
- kind: daily
- 提案: 7.3 の括弧書きを「77 本以上」に揃える（受け入れ条件は変わらない）
- 処置: fixed D18 仮 —— tasks.md 7.3 の括弧書きを「`-- --list` で 77 本以上。入口の中の下限」に揃えた（検証コマンドと受け入れ条件は変えていない）

---
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）
- 判定: ADDRESSED（re-review 10 @f61ba542a893ef6bad2ddf926a10ab2ccefe9e68）

## 手ごとの記録

- 手 1: 材料の日時を python で組み直した → R5。材料の固定値（`ch39-*.json`）は「識別子と時刻を除いた形」で実際の応答と比べていて、時刻は比べていない（`ch39_api_tests.rs` の `public_shape`）。固定値は無い
- 手 2: `check-no-push-relay.sh` を写しで壊した → R7。台帳のトリガを外した表で試験の SQL を投げた → R6。収集アプリの許可の一覧（`collector_scope.rs`）は `st44_scope_allowlist_is_nine` が 11 件を名指しで固定している（4.3 rc=0）
- 手 3: `check_scenarios.py` は `scenarios: OK`（rc=0。warn は他の Story の印だけ）。読んだ範囲は結論の塊に書いた。印の先を読み、携帯の 2 か所（R3・R4）と台帳（R6）は主張を観測していないことを、壊して確かめた。PC の `ch39_notice_state_is_device_local`（同じ純粋関数を既定の覚えで 2 回呼ぶだけ）と、PC・携帯の `…no_private_backup_details`（入力に入り得ない文字列が無いことを見るだけ）も、主張の観測は弱い。ただしこの 2 つは壊していないので、指摘にはしない
- 手 4: 50 時間（`alert.rs:205` の `assert_eq!` と 4:00 / 4:01 の境界）と 24 時間（`ch39_backup_tests.rs:163`）は固定されている。PC の重さの表は、`ChosenUnavailable => 2` に変えると `ch39_notice_heavier_kind_sounds_again`・`ch39_notice_chosen_to_unreadable_sounds` が落ちる（rc=101）ので固定されている。起動の待ちの 2 時間と、取り直しが済んだら待ちをやめること（`boot_settled`）は固定されていない → R1
- 手 5: `[x]` 22 件の検証コマンドはすべて実在し、rc=0（表）。`--test runtime_windows` の `tests/runtime_windows.rs` は実在する（8.1 は `[ ]`）
- 手 6: → R2
- 手 7: 訂正 1 件（7.3、`2026-12-12T12:27:53+00:00`）。CH35 の PC の通知の「自分の `not_sending` を除く」（`outage_notice.rs:99`）を壊すと、`check-ch35-unchanged.sh` は rc=101 で落ちた（`ch35_notice_*` 12 本と `ch35_watch_run_collector_does_not_ring_again_for_a_watch_outage` が FAILED）。戻した後の `git status --porcelain`・`git diff` は壊す前と同じ。`correction-review.md` に「結果: 落ちた」と書き、`plan_fix.py check` は rc=0。参考までに、先に「戻ったら消す」（`:139`）を壊したときは 77 本とも通った。これは訂正のせいではない。旧と新はどちらも同じ `--lib ch35_` を走らせていて、違うのは本数の下限（90→77）だけなので、旧のコマンドでも同じく通る

## code-verify の結論
- 結論: 不一致（8 件。R1〜R8。premise 1・conflict 1・technical 5・daily 1）。`[x]` 22 件の検証コマンドの rc は 22/22 で申告と一致した
- 確かめた範囲: `[x]` 22 件の検証コマンドを全部走らせた（cargo test・gradle・vitest・playwright・smoke・clippy・各 check）。値と振る舞いを一時的に壊して落ちるかを見た（BOOT_SETTLE_LIMIT 1h/90m・boot_settled の条件・PC の重さ・携帯の文面と executor・CH35 の除外・中継の検査の写し・台帳の SQL の使い捨て PG）。判定の隙間を一時の試験で確かめ、手 7 の訂正を確かめた。試験を読んだのは、`ch39_api_tests.rs` の全部、`alert.rs` の 485〜709 行、`ch39_ledger_tests.rs` の 235〜329 行、携帯の 2 ファイル、PC の `server_alert_notice.rs` の 160〜215 行、e2e の全部
- 見ていない範囲: 8.1 の Windows の実機の試験（`runtime_windows.rs` の `ch39_win_` 2 本。Linux では組まれない）、12.1 の本物のサーバでの 50 時間の経過と本人の携帯・PC の通知、携帯のエミュレータ・実機での通知の表示、ST14 の PC の試験（`st14_` の collector-windows 側）。印の先を 1 本ずつ読んでいないもの: `alert.rs` の 260〜485 行の判定の試験、`ch39_ledger_tests.rs` の 1〜234 行、`ch39_backup_tests.rs` の `ch39_record_` 4 本、PC の `server_alert_notice.rs` の試験の残り、`watch.rs`・`runtime.rs` の `ch39_` の 2 本目以降、vitest の `server-alert-band.test.tsx`

## security review（60b1818..50acdcc）

見た経路:
- `GET /server-alerts` → `server_alerts_get`（`crates/server/src/lib.rs:4324`）→ 最初に `authorize`（`lib.rs:1168`。衛星は 403・資格情報なしは 401）→ 判定 → `server_alert_store::judge_and_record` → 応答（4）
- 収集アプリの許す口 `COLLECTOR_ALLOWED` に `(GET, "/server-alerts")` を 1 行足した。衛星の許す口には足していない（`collector_scope.rs:16`。`st44_scope_allowlist_is_nine` が通る）（4）
- 応答の欄は `alert_id`・`domain`・`kind`・`since`・`last_success_at` だけ。置き場のパス・失敗の種類・記録の中身は載らない（`lib.rs:4299-4314`。`ch39_api_response_does_not_expose_private_values` が通る）（4）
- 問い合わせの `device_id`・`user_id` → 台帳 `core.server_alert_ledger` へ bind で入る（SQL の組み立てに文字列を混ぜない。`server_alert_store.rs:34-140`）。台帳は書き出しから外す（`export.rs:822`）（3）
- サーバが読む `status.json`・組の目録 → `read_bounded(MAX_STATUS_JSON_BYTES)`（`backup/status.rs:158`）。読めないことはログに出さず `backup_unreadable` だけを返す。CH39 が `backup/` に足した行に `tracing` は無い（3）
- PC: `HttpServerAlertQuery::fetch`（`collector-windows/src/sender.rs:844`）→ `tls::agent_builder`（OS の根で検証）→ `parse_reply` → `toast_xml`。通知の XML に入るのは固定の文と `DateTime` を書式にした日時だけで、サーバの文字列（`domain`・`kind`）は列挙との照合にしか使わない（`server_alert_notice.rs:466-515`）。ログは `telemetry::line` の固定の種別だけ（3）
- PC の収集アプリ: 時計の測定の契機 → `poll_server_alerts`（`runtime.rs:880`。`destination_enabled` で止まる）→ 作ったときの宛先と合言葉で送る（→ R9）（3）
- PC の見張り: `watch::run_once` → `destination_open` の後で、`cfg` からその回に作った問い合わせで読む（`watch.rs:171-176`・`main.rs:379`）（3）
- 携帯: 位置の生存信号の契機 → `ServerAlertPoller.poll`（`canQuery = destinationGate.maySend`）→ `HttpTransport({ Config.baseUrl }, { Config.apiToken }, "/server-alerts")`。宛先と合言葉は呼ぶたびに読み直す（`LocationService.kt:200-213`・`:427`）（3）
- 画面: `fetch("/api/server-alerts")`（同じ origin・画面のログイン）→ React の text で描く。`dangerouslySetInnerHTML` は無い（`web/src/serverAlerts.ts`・`ServerAlertBand.tsx`）（3）
- 依存: crate / npm / gradle の依存とロックの変更は無い（`git diff --stat` に `Cargo.*`・`package*.json`・`*.gradle*`・`*.lockfile` が無い）。CI に `tools/check-no-push-relay.sh` を 1 行足しただけ（3）

安全の決め手: 新しい口 `/server-alerts` は、判定や台帳に触る前に必ず既存の `authorize` を通る（`lib.rs:4329` が関数の最初の文）—— 確かさ 4。`cargo test -p ashiato-server -- ch39_api_satellite_is_forbidden ch39_api_missing_credentials_is_unauthorized ch39_api_collector_reads_server_alerts ch39_api_response_does_not_expose_private_values st44_scope_allowlist` を走らせ、5 passed / 0 failed（`.superpowers/sdd/logs/20261213-000100-sec.log`）。router を `oneshot` で呼び、資格情報なしは 401、衛星の資格情報は 403、収集アプリの合言葉は 200 で、応答に置き場のパス・失敗の種類・記録の中身が出ないことを確かめた
見ていない範囲: Windows の実機での通知の XML の描画と、`main.rs` の設定の読み直しの経路の実行（Linux では組まれない）。R9 は file:line で辿っただけ。携帯の `HttpTransport` の TLS の設定は CH39 では変わっていないので読んでいない

## R9. PC の収集アプリは、設定の読み直しで送り先と合言葉が変わっても、サーバの異常の問い合わせだけ前の送り先へ前の合言葉を送り続ける
- 成果物: `crates/collector-windows/src/main.rs:619-623`・`:716-721` / `crates/collector-windows/src/sender.rs:824`（`HttpServerAlertQuery::reload`）/ `crates/collector-windows/src/runtime.rs:284-288`・`:880-883`
- 根拠: `collect` は起動時の `cfg.base_url`・`cfg.api_token` で `HttpServerAlertQuery` を作る（`main.rs:619-623`）。見回りの輪で `cfg.reload_from_disk()` が `Ok(true)`（送り先か合言葉が変わった）を返すと、`transport`・`date_clock`・`outage_query` は `reload` するが、`server_alert_query.reload` は呼ばない（`main.rs:718-720`。`grep -rn "\.reload(" crates/collector-windows/src` に `server_alert_query` は無い。`HttpServerAlertQuery::reload` は定義だけで、どこからも呼ばれない）。続く `rt.reload_config(&cfg)` は宛先の門 `destination_enabled` を**新しい** `cfg` で決め直す（`runtime.rs:284-288`）。`poll_server_alerts` はこの門だけを見て、作ったときの問い合わせで送る（`runtime.rs:880-883`）。このため、本人が設定の文字列を入れ直して送り先を B に変え、B の門が開くと、プロセスが起き直すまで 1 時間ごとに、**前の送り先 A** へ `Authorization: Bearer <A の合言葉>`・`device_id`・`user_id` が送られる。送り先ごとの門（`destination_gate`）と、資格情報を送り先に結ぶ扱い（`config.rs:310-314`。「新しい送り先と古い資格情報が揃う」のを避けている）が、この 1 本の要求だけで外れる。前の送り先が本人のものでなくなった場合（引っ越した・住所を打ち間違えた）、合言葉と端末の識別子が本人の今の送り先でない相手に届く。ただし、送り先が loopback の外なら OS の根で証明書を確かめる（`tls.rs:14-19`・`config.rs:317`）ので、受け取れるのは A の名前の正しい証明書を持つ相手に限る。実行での再現はしていない（`main.rs` の輪は Linux の試験から呼べない）（確かさ 3）
- kind: technical
- 提案: `main.rs:720` の隣に `server_alert_query.reload(&cfg.base_url, &cfg.api_token);` を足す。試験で「`reload` の後の `fetch` が新しい送り先を打つ」ことを固定するか、送り先を読む口を `outage_query` と 1 つにまとめて、読み直しを忘れられない形にする
- 処置: fixed 7.1 —— `sender::reload_queries`（途切れとサーバの異常の問い合わせをまとめて新しい送り先と合言葉へ向ける）を足し、`main.rs` の読み直しの分岐はそれを呼ぶ。`HttpOutageQuery::reload`・`HttpServerAlertQuery::reload` は `pub(crate)` にして、crate の外（`main`）からは片方だけを読み直せない形にした。試験 `ch39_pc_poll_server_alert_query_follows_reloaded_destination`（読み直しの後、サーバの異常の問い合わせの送り先と合言葉が新しい値になる）。`reload_queries` から `server_alert.reload` を外すと落ちる（戻した）。Windows 向けの clippy（`--target x86_64-pc-windows-gnu -D warnings`）で `main.rs` も通る

範囲外: `/outages` と同じく、`device_id` の長さと `user_id` の値は上限も照合もないまま台帳へ入る（`outage_store.rs:245` の既存の形を写したもの。CH39 が新しく開いた経路ではない）。
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）

## /code-review（60b1818..2c97953）

見た: Claude Code の組み込みの `/code-review`（6 件）。写しは scripts/code_review_record.py

## R10. After the user changes the server URL or API token, the PC collector keeps asking the old server for `/server-alerts` with the old token, so it never shows backup alerts until the process restarts. The config reload branch calls `reload` on `transport`, `date_clock` and `outage_query`, but not on the new `server_alert_query` (created at line 619 and passed to the runtime). Fix: add `server_alert_query.reload(&cfg.base_url, &cfg.api_token);` next to `outage_query.reload(...)`.
- 成果物: crates/collector-windows/src/main.rs:720
- 根拠: The user changes base_url or api_token on disk → `cfg.reload_from_disk()` returns Ok(true) → `HttpServerAlertQuery` still holds the old URL and token → each hourly poll gets 401 or no answer → `parse_reply` returns Unreachable → `decide` returns Nothing, so a real backup_stale alert is never shown.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1 —— R9 と同じ直し（`main.rs` の読み直しの分岐が `c02::sender::reload_queries(&outage_query, &server_alert_query, …)` を呼ぶ）。試験 `ch39_pc_poll_server_alert_query_follows_reloaded_destination`
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）

## R11. If `status.json` is missing, `judge` returns `Ready(None)` (no alert) as soon as the boot wait ends. It does not look at manifests or at how long it has been. So when the server can never write its status record, every backup can fail and no alert ever fires. Fix: when `Ok(None)` and the boot wait is over, decide from the manifest times or from boot time plus `BACKUP_ALERT_AFTER` instead of returning quiet without conditions.
- 成果物: crates/server/src/backup/alert.rs:106
- 根拠: The state folder can't be written (permissions or full disk), so `write_status` fails every run and logs `backup_status_unwritable`. `read_record_for_alert` returns Ok(None), `judge` returns Ready(None), `/server-alerts` stays empty for days, and no device is notified.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D16 —— R2 と同じ直し。状態の記録を書けない（`Ok(None)` が続く）ときも、置き場の組の時刻か、組が無ければ予定の仕事を起こした時刻から 50 時間で `backup_stale` を返す。本人の Q-S1 の答えに沿って D16 は確定済み。試験 `ch39_judge_missing_record_without_sets_counts_from_boot`・`ch39_judge_missing_record_uses_manifest_time`
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）
- 判定: ADDRESSED（re-review 2 @925fee27026f40386b21b2211ce58c001efd7881）

## R12. When the outage query has just failed because the server is unreachable, the watcher still makes a second blocking request for server alerts, adding up to a 10-second timeout to every watcher run. The result is always Unreachable, so the request does nothing. Fix: skip `server_alert_query.fetch` when `result == OutageResult::Unreachable`.
- 成果物: crates/collector-windows/src/watch.rs:236
- 根拠: The server is down and the collector is stopped. Each hourly watcher run first waits about 10 s on `/outages`, then about 10 s more on `/server-alerts`, and the second wait never changes the outcome.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 「結果はいつも Unreachable で、2 本目の要求は何もしない」が成り立たない。途切れの問い合わせの `Unreachable` は届かないときだけでなく、200 番台以外の答えと JSON として読めない答えでも返る（`crates/collector-windows/src/outage_notice.rs:276-282` の `parse_reply`、`:300` の知らない `status`）。`/outages` だけが 500 などを返して `/server-alerts` は 200 を返す場合、提案どおり飛ばすとバックアップの異常を見張りが知らせなくなる。この振る舞いは意図して試験で固定してある（`watch.rs` の `ch39_watch_run_reads_server_alerts_even_when_outage_query_is_unreachable`。「途切れの問い合わせが届かなくても、サーバの異常の一覧は読む」）。費用は、毎時の見張り（利用者の操作を待たせない予定のタスク）でサーバが落ちているときに最大 10 秒待つことだけで、通知と覚えには響かない
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）

## R13. On Android, one alert with a timestamp that can't be parsed throws inside `parse` and drops the whole poll, including the other valid alerts. The web parser (`serverAlerts.ts`) skips only the bad entry, and Windows uses serde. `OffsetDateTime.parse` is called outside the `runCatching` that wraps the JSON decode. Fix: parse each alert inside `runCatching` and use `mapNotNull` to skip bad ones.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/ServerAlertPoller.kt:49
- 根拠: The server returns [valid backup_stale, entry with a bad `since`] → DateTimeParseException → pollOnce logs `server_alert_poll_crashed` → the valid stale alert is never shown.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 9.1 —— `ServerAlertPoller.parse` は 1 件ずつ `runCatching` で組み、時刻を読めない 1 件だけを `mapNotNull` で飛ばす（画面の `serverAlerts.ts` と同じ）。試験「時刻を読めない1件だけを飛ばす」（正しい `backup_stale` と `since` が読めない 1 件を返すと、通知が出て覚えに 102 だけが入る）。1 件ずつの `runCatching` を外すとこの 1 本が落ちる（戻した）
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）
- 判定: ADDRESSED（re-review 9 @f8bbe4f314e6dac69b809f3ef6a2a601eb2c3fe4）

## R14. The time in the notice text differs by platform. Windows always adds +9h and prints `12/09 02:00`. Android uses the phone's time zone and prints `12/9 02:00`, while the web uses Asia/Tokyo. The same alert therefore shows different text on PC and phone, and a different hour when the phone's zone is not JST. Fix: pick one rule (Asia/Tokyo with zero-padded `MM/dd`, as on Windows and the web) and apply it in `ServerAlertNotifier.FORMAT` on Android too.
- 成果物: crates/collector-windows/src/server_alert_notice.rs:476
- 根拠: Phone set to UTC: Windows shows "最後に取れたのは 12/09 02:00" and Android shows "12/8 17:00" for the same `last_success_at`.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D7 仮 —— R5 と同じ直し。PC の `server_alert_notice.rs:476` の +9 時間の固定と `%m/%d` をやめ、`chrono::Local`（端末の時刻帯）の `%-m/%-d %H:%M` にした。提案の「携帯も Asia/Tokyo のゼロ詰めに揃える」は採らない: spec（data-durability「…OS の通知で知らせる」）は収集アプリの通知を「端末の時刻帯の `M/D HH:mm`」と決めていて、携帯の `M/d`・`ZoneId.systemDefault()` はそのとおり。画面だけが `Asia/Tokyo`（spec の画面の帯の Requirement）。同じ時刻帯の PC と携帯は同じ文字列を出す（PC の試験と携帯の試験が +09:00 で `12/9 02:00` を見る）。design D7（仮）に反転条件（本人が日本時間で揃えたいと言ったら携帯と PC を `Asia/Tokyo` に固定）を書いた
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）

## R15. `ServerAlertNotice.LAST_READ_LEVEL` is declared but never used. The storage level is actually read through `StorageNotice.lastReadLevel()`, which has its own key of the same name, so a reader may think this class's prefs hold it. Fix: remove the constant.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/ServerAlertNotice.kt:67
- 根拠: Someone reads the level from `ServerAlertNotice.PREFS` using this key and always gets null, so the BACKUP_STOPPED filter is silently skipped.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 9.1 —— 使われていない `ServerAlertNotice.LAST_READ_LEVEL` を消した（空きのレベルは `StorageNotice.lastReadLevel()` だけが読む）
- 判定: ADDRESSED（re-review 1 @efbea9b0a8d78cc3ce306299b391a14fca122af0）
- 判定: ADDRESSED（re-review 9 @f8bbe4f314e6dac69b809f3ef6a2a601eb2c3fe4）

## settle_review（re-review 1 @efbea9b）: 処置の直しが新しく壊したもの

## R16. 自己試験が `a2` を「中継でない crate」として扱い、rc=0 で通ることを固定している（:78-79）。私の知る限り、crates.io の `a2` は APNs の送信クライアントで中継の部品そのもの。一覧に足すと自己試験が落ちる。対照には無関係な crate 名を使い、`a2` は一覧に足すか限界として書くのがよい。
- 成果物: tools/check-no-push-relay.sh
- 根拠: tools/check-no-push-relay.sh:68（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 11.1 —— `a2` を Cargo crate 名の完全一致で中継の部品として検出する（短い名前なので部分一致にはしない）。自己試験は `a2` で検査が落ち、無関係な `serde` は通ることを見る
- 判定: ADDRESSED（re-review 2 @925fee27026f40386b21b2211ce58c001efd7881）

## R17. コメントが「design D16（仮）」のまま。D16 は本人の答えで確定し、design の見出しからは（仮）が外れている。
- 成果物: crates/server/src/backup/alert.rs
- 根拠: crates/server/src/backup/alert.rs:105（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 2.1 —— 状態の記録が無いときの判定を説明するコメントを、確定済みの `design D16` への参照に直した
- 判定: ADDRESSED（re-review 2 @925fee27026f40386b21b2211ce58c001efd7881）

## final review（60b1818..53c10e1）

reviewer の実測（HEAD）: `cargo clippy -p ashiato-collector-windows -p ashiato-server --all-targets -- -D warnings` rc=0、`cargo test -p ashiato-server ch39_` 71 passed、`cargo test -p ashiato-collector-windows --lib ch39_` 31 passed、`scripts/check_scenarios.py` OK、`tools/check-no-push-relay.sh` rc=0。Critical なし。R1〜R17 の処置と各 Task の open 項目に誤りは見つからなかった。各 Task の ⚠️（task-2/3/4/6/9/11）は全体で確かめ、task-4 の「Unconfigured の since」だけが残った（R18）。

## R18. Scenario「状態を読めない 1 件は、その種類になったと判定した時刻を数え始めに持つ」が試験で固定されていない（task-4 F11 の残り）
- 成果物: `crates/server/src/ch39_api_tests.rs:360-376`（`ch39_api_unreadable_has_public_judgement_time`） / `crates/server/src/ch39_ledger_tests.rs`
- 根拠: spec（`specs/data-durability/spec.md:260-264`）は、設定を読めず予定の仕事を起こしていないサーバ（`BackupState::Unconfigured`）が起きて 2 時間 5 分後に初めて問い合わせられ、**その 1 時間後に**引いたとき、since が初めての時刻のままであることを言う。試験は `Running` に壊れた `status.json` を置き、**同じ now で 2 回**引いている。そのため `server_alert_store.rs` の同じ種類の腕で台帳の `current_since` を `alert.since.unwrap_or(now)` に変えても通る。`ch39_ledger_tests.rs` に `since: None`（Unreadable）を時刻をずらして 2 回流す試験は無い（`grep Unreadable` 0 件）。handler から `Unconfigured` を通す `ch39_` の試験も無い（`alert.rs` の判定の単体試験だけ）。実装は正しく読めるが、spec が名指しする振る舞いが試験に縛られていない
- kind: technical
- 提案: `App::for_test(..).with_backup_state(BackupState::Unconfigured { booted_at })` で `.at(booted_at + 2h5m)` に 1 回目、`.at(+1h)` の複製で 2 回目を引き、`since == 1 回目の now`・`last_success_at == null` を assert する。台帳の試験にも `since: None` を時刻をずらして 2 回流し、2 回目の since が 1 回目の now になる 1 本を足す
- 処置: fixed 4.1 — `ch39_api_unconfigured_keeps_public_judgement_time` と `ch39_ledger_unreadable_keeps_first_judgement_time` を追加し、初回から 1 時間後も初回の `since` を返すことを固定した
- 判定: ADDRESSED（re-review 3 @66591942952a2f7afb4a9beeaa9e8940b28536ab）
- 判定: ADDRESSED（re-review 4 @ae501d3edfd326b399444d1869290a99039ed130）
- 判定: ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）
- 判定: ADDRESSED（re-review 7 @625f0497c5911a827edc4108c9d933fd4a536cfc）

## R19. 選んだ置き場が書けない分岐では、今日の組があっても起動の待ちを解かない（task-1 F10 の残り。Minor）
- 成果物: `crates/server/src/backup/mod.rs:446`（`nothing_to_do` の `seen.unwritable` の腕）
- 根拠: `done.is_some()` でも `RetryLater` を返すので `settles_boot` が偽のまま。上限の 2 時間で判定に入るので害は小さいが、Scenario「起動の後の取り直しが取れれば判定しない」の趣旨から外れる経路が残る
- kind: technical
- 提案: `done.is_some()` のときは `DoneToday` を返す（または起動の待ちを解く）
- 処置: fixed 1.2 — 選んだ置き場の再確認後も、既定の置き場に今日の組がある回は `Wait::DoneToday` を返すようにした
- 判定: ADDRESSED（re-review 3 @66591942952a2f7afb4a9beeaa9e8940b28536ab）
- 判定: ADDRESSED（re-review 4 @ae501d3edfd326b399444d1869290a99039ed130）
- 判定: ADDRESSED（re-review 5 @a0b02f4014d25bcdca68e78fc9b540e695118170）
- 判定: ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）
- 判定: ADDRESSED（re-review 8 @32e4b54cebe50806f7b301e64939e496b8ce5d53）
- 判定: ADDRESSED（re-review 10 @f61ba542a893ef6bad2ddf926a10ab2ccefe9e68）

## R20. `App.backup_state` の `#[allow(dead_code)]` が古い（Minor）
- 成果物: `crates/server/src/lib.rs:699`
- 根拠: `server_alerts_get`（`lib.rs:4341`）が `app.backup_state` を読むので、allow は要らない
- kind: technical
- 提案: allow を外す
- 処置: fixed 4.1 — `App.backup_state` の `#[allow(dead_code)]` を外した
- 判定: ADDRESSED（re-review 3 @66591942952a2f7afb4a9beeaa9e8940b28536ab）

## R21. `/server-alerts` が要求のたびに全部の組の目録を読み、JSON として解く（Minor）
- 成果物: `crates/server/src/backup/status.rs:167-178`（`manifest_times_for_alert` → `run::sets_in`）
- 根拠: `backup/mod.rs` の `nothing_to_do` は「目録は原本の一覧を全部持つので毎分は読まない」と避けているが、この口は各端末の毎時の問い合わせと画面を開くたびに全部の組の `SET_MANIFEST` を読む。`spawn_blocking` なので受け口は塞がず、`/backup-status` も同じ形なので新しい危険ではない。組が増えるほど遅くなる
- kind: technical
- 提案: 組の名前（`SetName`）から最新を選んでその 1 つだけ目録を読む。この change で直さないなら、組を増やす Story への申し送りに 1 行置く
- 処置: fixed 4.1 — `manifest_times_for_alert` は `SetName` の時刻順で最新の組を選び、その 1 件だけの目録を読んで現在の印を確かめる
- 判定: ADDRESSED（re-review 3 @66591942952a2f7afb4a9beeaa9e8940b28536ab）
- 判定: ADDRESSED（re-review 4 @ae501d3edfd326b399444d1869290a99039ed130）
- 判定: ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）

## settle_review（re-review 3 @6659194）: 処置の直しが新しく壊したもの

## R22. R19 の直しで、既定の置き場に今日の組があると、試し書きで選んだ置き場が書けると分かっても DoneToday を返し、その日は選んだ置き場に取らなくなった（直す前は None を返して取っていた）。既存の試験 st30_place_unwritable_chosen_place_does_not_read_the_sets_again が落ちる（cargo test -p ashiato-server st30_place_unwritable: rc=101、st30_tests.rs:4541 が left: 0 / right: 1）。writable_default が偽なら今日の組の有無に関係なく None を返し、起動の待ちを解くのは書けないままのときだけにする。
- 成果物: crates/server/src/backup/mod.rs
- 根拠: crates/server/src/backup/mod.rs:457（re-review 3 の New Breakage。Important）
- kind: technical
- 処置: fixed 1.2 —— 選んだ置き場の試し書きが通った（`writable_default == false`）なら、既定の置き場に当日の組があっても `None` を返して選んだ置き場への回を続ける。書けないまま既定だけに取るときだけ `DoneToday` で起動の待ちを解く。`st30_place_unwritable_chosen_place_does_not_read_the_sets_again` と Task 1.2 の検証を通した
- 判定: ADDRESSED（re-review 4 @ae501d3edfd326b399444d1869290a99039ed130）
- 判定: ADDRESSED（re-review 5 @a0b02f4014d25bcdca68e78fc9b540e695118170）
- 判定: ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）
- 判定: ADDRESSED（re-review 8 @32e4b54cebe50806f7b301e64939e496b8ce5d53）
- 判定: ADDRESSED（re-review 10 @f61ba542a893ef6bad2ddf926a10ab2ccefe9e68）

## R23. 最新の名前の組を 1 つ選んでから印を確かめるため、その目録が壊れている・読めない・印が違うと、現在の印で読める古い組があっても None になる（以前は飛ばして次の組を使った）。新しい名前から順に見て、印が合う最初の組を採る。
- 成果物: crates/server/src/backup/status.rs
- 根拠: crates/server/src/backup/status.rs:171（re-review 3 の New Breakage。Minor）
- kind: technical
- 処置: fixed 4.1 —— 組名の新しい順に目録を読み、読めないもの・現在の印と違うものを飛ばして、最初に読める現在の印の組の時刻を返す。新しい別の印の組と古い現在の印の組を同居させる `ch39_api_recovered_record_uses_endpoint` を足し、古い組の時刻を使うことを固定した
- 判定: ADDRESSED（re-review 4 @ae501d3edfd326b399444d1869290a99039ed130）
- 判定: ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）

## R24. R18 で足した 2 本の // Scenario: の印（ch39_ledger_tests.rs:90 も）が spec に無い名前を指し、check_scenarios.py が warn を出す。spec.md:260 の Scenario 名にする。
- 成果物: crates/server/src/ch39_api_tests.rs
- 根拠: crates/server/src/ch39_api_tests.rs:379（re-review 3 の New Breakage。Minor）
- kind: technical
- 処置: fixed 3.1 —— API と台帳の 2 本の `Scenario:` 印を spec の「状態を読めない 1 件は、その種類になったと判定した時刻を数え始めに持つ」へ一字一句合わせた。`check_scenarios.py . ch39-notify-server-anomalies` は CH39 の印について警告なく PASS
- 判定: ADDRESSED（re-review 4 @ae501d3edfd326b399444d1869290a99039ed130）
- 判定: ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）
- 判定: ADDRESSED（re-review 7 @625f0497c5911a827edc4108c9d933fd4a536cfc）

## settle_review（re-review 4 @ae501d3）: 処置の直しが新しく壊したもの

## R25. R22 の直しで、選んだ置き場が書けないまま今日の組が無い場合（既定の置き場が上限か失敗の後の間）の戻り値が Some(RetryLater) から None に変わった。回が続いて組の目録を読み直し、試し書きをもう一度行う。既存の試験 st30_place_unwritable_with_the_default_limit_does_not_read_the_sets_again が落ちる（cargo test -p ashiato-server st30_place_: 48 passed / 1 failed、st30_tests.rs:4608 が left: 9 / right: 1）。writable_default が真の腕は Some(if settled_today { Wait::DoneToday } else { Wait::RetryLater }) を返す。
- 成果物: crates/server/src/backup/mod.rs
- 根拠: crates/server/src/backup/mod.rs:474（re-review 4 の New Breakage。Important）
- kind: technical
- 処置: fixed 1.2 —— `writable_default` が真でも、既定の置き場に当日の組が無いときは `Some(Wait::RetryLater)` を返すように戻した。当日の組があるときだけ `DoneToday` を返すため、選んだ置き場が書けない間は 1 時間後まで回と目録の再読を抑止しつつ、R22 の「書けるようになった選んだ置き場では回を続ける」を保つ。`st30_place_unwritable_with_the_default_limit_does_not_read_the_sets_again` は rc=0（1 passed）。
- 判定: ADDRESSED（re-review 5 @a0b02f4014d25bcdca68e78fc9b540e695118170）
- 判定: ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）
- 判定: ADDRESSED（re-review 8 @32e4b54cebe50806f7b301e64939e496b8ce5d53）
- 判定: ADDRESSED（re-review 10 @f61ba542a893ef6bad2ddf926a10ab2ccefe9e68）

## final review（60b1818..585dc36）

2 回目の final。53c10e1..HEAD（`backup/mod.rs`・`backup/status.rs`・`backup/plan.rs`・試験・`lib.rs`）を中心に読み、それより前の範囲は 1 回目の final が見たため、task-*-open.md の open 項目の処置が HEAD でまだ生きているかを抜き取りで確かめた。reviewer の実測（HEAD）: `cargo test -p ashiato-server -- st30_place_ ch39_` rc=0（122 passed）、`cargo clippy -p ashiato-server -p ashiato-collector-windows --all-targets -- -D warnings` rc=0、`check_scenarios.py . ch39-notify-server-anomalies` rc=0、`tools/check-no-push-relay.sh` rc=0。Critical / Important なし。R19→R22→R25 の後の `nothing_to_do` は、選んだ置き場（書けないまま／書けるようになった）× 既定の置き場の今日の組（あり／なし）の 4 通りとも仕様どおりで、待ちを解く条件（`settles_boot` は `DoneToday | NotYetDue` だけ）も正しい。R18・R20・R21・R23・R24 の処置も壊れていない。

## R26. R19 の「書けないまま既定の置き場に今日の組があれば起動の待ちを解く」を試験が固定していない（Minor）
- 成果物: `crates/server/src/backup/mod.rs:464-468`（`settled_today` の腕） / `crates/server/src/ch39_backup_tests.rs`
- 根拠: `settled_today` の腕を `Wait::RetryLater` に戻しても、今ある試験は全部通る見込み（`grep boot_settled` で該当の試験が無い。変異は走らせていない推論）。`st30_tests.rs:4522` は目録を読み直さないことだけを見て、待ちを解くことは見ない。この経路に入るのは初回の見直しが書き直しの錠などで `settle_boot_if_idle` を飛ばした後だけなので、害は小さい
- kind: technical
- 提案: `ch39_progress_watch_settles_when_today_is_already_taken` を、選んだ置き場が書けない形にした変種を 1 本足し、起動の待ちが解けることを assert する
- 処置: fixed 1.2 —— 前の見張り全体の試験は `settled_today` の腕まで到達していなかったため、置き換えた。`backup::tests::ch39_progress_chosen_unwritable_with_today_taken_returns_done_today` は `seen.unwritable = true` と既定の置き場の当日の組を直接そろえ、選んだ置き場を実際に書込み不能にして `Schedule::nothing_to_do` を呼ぶ。戻り値が `Some(Wait::DoneToday)` で、試し書きの時刻が記録されることを assert する。腕の `DoneToday` を `RetryLater` に変えるとこの試験は落ちる。
- 判定: NOT ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）: 新しい試験（ch39_backup_tests.rs:243-276）は settled_today の腕を通らない。2 回目の見直しは seen.unwritable が偽で mod.rs:475 に落ち、:328-330 の本筋が待ちを解いた直後に task が止まる。/tmp の写しで mod.rs:467 を RetryLater に変えても 1 passed だった
- 判定: NOT ADDRESSED（re-review 7 @625f0497c5911a827edc4108c9d933fd4a536cfc）: /tmp の写しで settled_today の腕の DoneToday を RetryLater に変えても ch39_progress_watch_settles_when_chosen_is_unwritable_and_today_is_taken は 1 passed、腕の手前の eprintln も出ない。錠を持つ間は plan.rs:317 が Rewriting を返して nothing_to_do が早く戻り、seen.unwritable が偽のまま。錠を離した後は Place::Chosen => None から本筋の DoneToday が待ちを解く。直し方の案: seen.unwritable=true と当日の done を置いて nothing_to_do を直接呼び Some(DoneToday) を assert する（backup の子モジュールの試験）
- 判定: ADDRESSED（re-review 8 @32e4b54cebe50806f7b301e64939e496b8ce5d53）
- 判定: ADDRESSED（re-review 9 @f8bbe4f314e6dac69b809f3ef6a2a601eb2c3fe4）
- 判定: ADDRESSED（re-review 10 @f61ba542a893ef6bad2ddf926a10ab2ccefe9e68）

## R27. `writable_default` の名前が意味と逆に読める（Minor）
- 成果物: `crates/server/src/backup/mod.rs:456`
- 根拠: 真になるのは「試し書きの結果、選んだ置き場に書けないので既定の置き場に取る」とき。R22 の処置の文も「試し書きが通った（`writable_default == false`）」と書いており、読み違いを誘う。R19→R22→R25 と同じ腕で 3 回直しが連鎖した一因になりうる
- kind: technical
- 提案: `chosen_still_unwritable` などへ改名し、腕の上に 4 通りの組み合わせ（戻り値と起動の待ち）をコメントで残す
- 処置: fixed 1.2 —— `writable_default` を `chosen_still_unwritable` に改め、選んだ置き場の書ける／書けないと当日の組の有無の 4 通りについて、戻り値と起動の待ちの扱いをコメントに記録した。
- 判定: ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）
- 判定: ADDRESSED（re-review 8 @32e4b54cebe50806f7b301e64939e496b8ce5d53）
- 判定: ADDRESSED（re-review 10 @f61ba542a893ef6bad2ddf926a10ab2ccefe9e68）

## R28. `/server-alerts` の `last_success_at` が目録の `taken_at` ではなく組名の時刻（秒で切り捨て）になった。壊れた最新の目録を飛ばす経路は試験が無い（Minor）
- 成果物: `crates/server/src/backup/status.rs:186`（`manifest_times_for_alert`） / `crates/server/src/ch39_api_tests.rs`
- 根拠: R21/R23 の直しで `name.taken_at()`（`backup/plan.rs:196` の `SetName::taken_at`）を使うようになった。`free_name` は名前と目録に同じ `at` を使うので差は 1 秒未満で、時間単位の判定には響かないが、`/backup-status` の値と秒未満でずれうる。また R23 が挙げた「新しい組の目録が壊れている・読めない」場合は試験が無く、`ch39_api_recovered_record_uses_endpoint` は印が違う場合だけを見る
- kind: technical
- 提案: 秒未満のずれを意図としてコメントに残す（または目録の `taken_at` を返す）。最新の組の目録を壊し、古い現在の印の組の時刻を採る試験を 1 本足す
- 処置: fixed 4.1 —— `manifest_times_for_alert` は現在の印を持つ読める目録の `taken_at` を返すようにし、`ch39_api_recovered_record_uses_endpoint` で秒未満の値と壊れた最新目録を置き、古い読める現在の印の時刻を返すことを固定した。
- 判定: ADDRESSED（re-review 6 @bb9771d839df22eb2558d880ffb7a60c82916f1a）
- 判定: ADDRESSED（re-review 7 @625f0497c5911a827edc4108c9d933fd4a536cfc）

## settle_review（re-review 6 @bb9771d）: 処置の直しが新しく壊したもの

## R29. R28 の試験を足すときに、R23 で足した「新しい別の印の組」を「壊れた目録」に置き換えたため、印の違う組を飛ばすことを見る部分が無くなった。/tmp の写しで backup/run.rs:87 の印の照合を外しても cargo test -p ashiato-server --lib ch39_ は 74 passed / 0 failed。壊れた目録の組に加えて、別の印の新しい組ももう 1 つ置く。
- 成果物: crates/server/src/ch39_api_tests.rs
- 根拠: crates/server/src/ch39_api_tests.rs:197（re-review 6 の New Breakage。Minor）
- kind: technical
- 処置: fixed 4.1 —— `ch39_api_recovered_record_uses_endpoint` に、壊れたよりも新しい別の印の読める目録を加えた。現在の印の古い目録の秒未満の `taken_at` が返ることを assert するため、印の照合を外すと新しい別の印の時刻になって試験が落ちる。
- 判定: ADDRESSED（re-review 7 @625f0497c5911a827edc4108c9d933fd4a536cfc）

## settle_review（re-review 10 @f61ba54）: 処置の直しが新しく壊したもの

## R30. zip を展開する PowerShell の命令（build.sh:228・:231）から $ErrorActionPreference = 'Stop' が消えた。Expand-Archive が非終了エラーを出した場合、rc=0 のまま欠けた PostgreSQL の展開で組み立てが進みうる（実行では未確認）。soak-install.sh:355・:358 には指定が残る。main 由来か競合の解消で落ちたかは、この diff からは切り分けていない
- 成果物: tools/release/build.sh
- 根拠: tools/release/build.sh:228（re-review 10 の New Breakage。Minor）
- kind: technical
- 処置: fixed 11.3 —— `powershell.exe` と `pwsh` の `Expand-Archive` の前に `$ErrorActionPreference = 'Stop'` を戻した。自己試験の偽 `powershell.exe` でもこの指定を必須にし、指定を外すと展開の検査が失敗する。
- 判定: ADDRESSED（re-review 11 @7c50f7e5cf25bb2f4d3d463befbbb6fc15793455）
