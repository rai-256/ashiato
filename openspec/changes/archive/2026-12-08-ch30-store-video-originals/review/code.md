<!-- 処置の判定: re-review -->
# CH30 コード検証（code_verify。2026-12-07・HEAD c49a2b07b）

## 申告と実測

申告: 13/15 が `[x]`（1.1〜12.1。13.1・13.2 は人間の確認待ち）。検証コマンドはすべてこの席で走らせ直した（DB は `tools/db.sh up -d --wait db` + `tools/db-roles.sh`）。

| 項目 | 検証コマンド（tasks.md） | 実測 |
|---|---|---|
| 1.1 | `cargo test ch30_video_`（≥4）/ `media_`（≥20）/ `check-openapi.sh` | rc=0・4 本 / 111 本 / 「API の契約 OK」 一致 |
| 2.1 | `cargo test ch30_floor_`（≥10）/ `check-log-private.sh` / `check-artifacts.sh --self-test` | 11 本 rc=0 / rc=0 / rc=0 一致 |
| 3.1 | `st30_keep_`（≥16）/ `--lib st30_plan_`（≥30）/ `! grep MARGIN_DRIVE_DIVISOR…` | 27 本 / 61 本 / rc=0 一致 |
| 4.1 | `ch30_watch_`（≥19）/ `check-scheduled-clock.sh` | 26 本 rc=0 / rc=0 一致 |
| 5.1 | `ch30_storage_api_`（≥7）/ `check-openapi.sh` / `check-contract-version.sh` | 7 本 / rc=0 / rc=0（版 1） 一致 |
| 6.1 | gradle `*Ch30VideoOriginalTest*`（≥13）/ `*OriginalUploaderTest*`（≥1） | 13 本 fail 0 / rc=0 一致 |
| 7.1 | gradle `*Ch30VideoBackfillTest*`（≥4） | 5 本 fail 0 一致 |
| 8.1 | gradle `*Ch30StorageNoticeTest*`（≥11）/ `*Outage*` | 11 本 fail 0 / rc=0 一致 |
| 8.2 | gradle `*Ch30UnsavedVideoNoticeTest*`（≥12） | 12 本 fail 0 一致 |
| 9.1 | `ONLY=…MediaCaptureInstrumentedTest tools/android-emulator.sh` / `:app:testDebugUnitTest` 全体 | emu rc=0（XML 2 本 fail 0。`a_photo_and_a_video_each_send_their_record_and_original` を含む）/ rc=0 一致 |
| 10.1 | `tsc --noEmit` + vitest `mediaStorage.test.ts` / e2e `ch30-media-storage.spec.ts` / vitest 全体 | rc=0（7 本）/ 8 passed / 551 passed 一致 |
| 11.1 | `tools/smoke.sh` / `grep … docs/storage.md` / `check-shared-appends.sh` | rc=0（この席の回のログ `$TMPDIR/smoke.log` で `== CH30` が 2 行・「縦串 OK」が 1 行）/ rc=0 / rc=0 一致 |
| 12.1 | `check_scenarios.py` / `cargo test -p ashiato-server` 全体 / clippy / 外した印の grep | 「scenarios: OK」rc=0 / rc=0（2621 passed・0 failed）/ rc=0 / rc=0 一致 |

**申告と実測は 13 項目とも一致した。** 下の指摘は、検証コマンドが緑のまま残っている「主張とテストの階層のずれ」と、spec が想定していない経路。

### 手ごとの結果

- **手 1（固定値の再計算）**: python で独立に計算した。79→49 GiB／30 日 = 1.0 GiB/日、25 GiB まで 24 日・10 GiB まで 39 日、見積もり 3 GiB÷30×2 = 0.2、0.3×365 = 109.5、`2026-12-06T10:15:00+09:00` → `2026/12/20261206-101500_PXL_20261206_011500000.mp4`、`10<<30` = 10 GiB。試験の期待値（`ch30_tests.rs:744-751,767,946`・`media_tests.rs:389`）とすべて一致。
- **手 2（ガードを壊す）**: どれも作業ツリーで壊し、走らせてから `git checkout` で戻した。
  - 下限の判定を `if false && …`（`media.rs:241`）→ `ch30_floor_` 7 本 FAILED
  - `has_room` を 10 % の余白に戻す（`plan.rs`）→ `st30_` 3 本 FAILED（`st30_keep_large_drive_still_needs_only_twenty_gigabytes` を含む）
  - 送る順から動画の行を外す・欠けの報告の受け取りで `onAccepted()` を呼ばない・一度きりの流し込みを止める → それぞれ `the_queue_is_sent_new_photo_new_video_old_photo_old_video`・即時の読み直しの 2 本・流し込みの 3 本が FAILED
  - 下限のログに `place = %dir.display()` を足す → `tools/check-log-private.sh` rc=1（「許可していないフィールド `place`」）
  - `storage_get` の `authorize(...)` を消す → `ch30_` 48 本 pass。資格情報なし（401）と衛星（403）は router の層が先に断り、試験は router を通して観測しているので、Scenario は守られている（指摘にしない）
  - 起動時の監視（`run_inner` の `storage_watch::spawn`）を止める・`config()` の `ASHIATO_BACKUP=off` を無視させる・記録のファイル名の正式版と開発版を入れ替える → `ch30_` 48 本 pass（**R3**）
- **手 3（Scenario と試験）**: `check_scenarios.py` rc=0（CH30 の Scenario はすべて印あり）。印の先を 1 件ずつ読み、階層のずれを **R3・R5・R6** に書いた。
- **手 4（本人の決定が試験で固定されているか）**: 値を 1 つずつ変えて走らせた。`FREE_FLOOR` 10→9 GiB（3 本 FAILED）・`FREE_REUSE_SECS` 60→30（1 本）・`UNSIZED_BODY` 1→0.5 GiB（2 本）・`KEEP_DAYS` 60→59（1 本）・`WINDOW_DAYS` 30→29（3 本。Q2）・`SOON_DAYS` 30→29（1 本）・`SOON_MARGIN_BYTES` 10→9 GiB（1 本）・`YEARLY_GUIDE_BYTES` 100→99 GiB（2 本）・`MARGIN_BYTES` 20→19 GiB（7 本）。
  携帯側: Q3 前半（新しく撮った動画を従量制の通信で止める）→ `a_new_video_is_sent_over_a_metered_connection` FAILED、Q3 後半（過去ぶんの動画だけ従量制の絞りを外す）→ `a_backlog_video_is_not_sent_over_a_metered_connection` ほか 1 本 FAILED、Q1（HEAD の 503 で行を消して欠けにする）→ 8 日の試験を含む 3 本 FAILED、Q1（PUT の 503 で行を消して欠けにする）→ `OriginalUploaderTest.a_storage_failure_keeps_the_waiting_mark_and_is_retried` FAILED、Q4（携帯の `ORIGINAL_BODY_LIMIT` 1→2 GiB）→ `an_original_listed_over_the_body_limit_is_missing_without_being_opened_or_put` FAILED、Q5（6 時間ごとの契機の `storagePoller.poll()` だけ消す）→ 3 本 FAILED（「GET /media/storage は途切れの問い合わせの契機で 1 回」を含む）。
  **壊した本人の決定（Q1・Q2・Q3・Q4・Q5）と design の数値は、どれも変えると落ちる試験があった。** 変えても全部通ったのは D13（仮）の 24 時間だけ（**R5**）。Q6（入れる順）はコードに無い
- **手 5（`[x]` と実体）**: 上の表のとおり。`cargo test` の対象はすべて `crates/server/src` の lib の試験で、`--test <名前>` 型のターゲットは無い。旧要件の置き換えの行（`docs/requirements.md:164,167,1397,1414,1731`）と `docs/handoff/ST31.md:39-45` も実在する。
- **手 6（隙間）**: **R1・R2・R4**。
- **手 7**: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/ch30-store-video-originals` → `[]`）。`correction-review.md` は書いていない。

## R1. バックアップが止まるしきい値を DB の大きさだけで見込むので、完全の組が空き不足で止まる日にレベルが `ok` のままになる
- 成果物: `crates/server/src/storage_watch.rs` / `crates/server/src/backup/run.rs` / `crates/server/src/backup/files.rs`
- 根拠: `GET /media/storage` は「次に取る組の見込み」に `pg_database_size` だけを渡している（`storage_watch.rs:720`・`743`・`762`）。バックアップ本体は完全の組を `estimate_bytes(Full, db, unshared, …)` で見込み、`unshared` は「前の完全の組に無い原本と書庫の写しの和」（`run.rs:1382-1388`・`files.rs:231-233`）。`grep -n estimate_bytes crates/server/src` で、これを呼ぶのは `run.rs` だけ。
  一時の試験（走らせた後に消した）で、E: のバックアップ（空き 40 GiB・DB 0.33 GiB・前の完全の組に無い原本 30 GiB。置き場を移した直後や原本が増えた週）を同じ関数に通すと `PROBE level=Ok threshold_gib=20.33 backup_has_room=false` —— 画面と携帯は `ok`（通知なし）なのに、その回のバックアップは `NoSpace` で止まる。
  API の試験はしきい値を `>= 20 GiB` でしか見ておらず（`ch30_tests.rs:1076`）、純粋な関数の試験は見込みを 5 GiB の固定値で渡している（`ch30_tests.rs:742`）ので、どちらもこの食い違いを観測しない。design D8 は「`plan.rs` の見込みの関数をそのまま使う」と書いている
- kind: technical
- 提案: `forecast_inputs` で、バックアップ本体と同じ見込み（次の回の種類と、前の完全の組の目録から出した `unshared_bytes`）を使う。少なくとも「DB + 前の完全の組に無い原本」を数える。完全の組の見込みが DB より大きい場面の試験を 1 本足す（Q1「バックアップ停止の十分前に知らせる」を守るため）
- 処置: fixed D8 — `backup::run::next_set_estimate` を足し、バックアップ本体の `ensure_room` と同じ `estimate_bytes` で完全（DB + `unshared_bytes`）と増分（前の増分の 2 倍）の見込みを出して大きい方を使う。`WatchConfig.next_backup` に載せ、`GET /media/storage` が DB の大きさから引く。試験 `ch30_wiring_next_backup_counts_originals_not_yet_in_a_full_set`（置き場の 3000 バイトが見込みに入る）・`ch30_storage_api_backup_threshold_counts_the_next_full_set`（空き 40 GiB・前の完全の組に無い原本 30 GiB で `backup_stopped`）
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R2. 1 GiB を超える動画だと携帯は一覧の大きさから分かっているのに、サーバに届いて報告が受け取られるまで知らせない（圏外の間はずっと出ない）
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/OriginalUploader.kt` / `StoragePoller.kt` / design D16
- 根拠: 1 本の送りは `HEAD` → `hashFirst` → `PUT` の順（`OriginalUploader.kt:279-285`）。`hashFirst` はファイルを開かずに一覧の大きさ `row.size > bodyLimit` で `too_large` を決める（`OriginalUploader.kt:304-306`）が、その前の `HEAD` が `Unreachable` なら `Step.Retry("unreachable")` でその回を止める（`OriginalUploader.kt:291`）。だから圏外の間は `too_large` にもならない。
  つながって欠けに決まった後も、通知はサーバの `too_large_videos.count` を読んだときにだけ決まる（`StoragePoller.kt` の `settleUnsaved(dto?.tooLargeVideos?.count)`。`TooLargeVideoReportListener` は報告が**受け取られた**ときだけ呼ぶ）。`Ch30UnsavedVideoNoticeTest`（この席で 12 本 pass）の「送れない大きい動画の欠けの報告が届かない間は読み直さない」は、届かない間は通知が出ないこと（`assertNull(unsaved())`）を固定している。
  design D16 は「届かない間は…どの契機でも先に知らせる手段は無い」と書く。しかし、送り待ちの行の大きさ（`row.size`。動画を見つけたときの一覧の値）だけで、携帯は送れないことを自分で決められる。圏外や旅行中に 1 GiB を超える動画を撮って、空きのために携帯から消すと、原本は戻らない（`uncaptured`）。第 2 回 Q4・第 3 回 Q5 の目的（消す前に気づけるように）が、通信できない間は効かない
- kind: premise
- 提案: 携帯が送り待ちに 1 GiB を超える動画を見つけた時点で、手元の件数から同じ `storage` チャネルの通知を出す（サーバの件数は、届いた後に読む受け皿にする）か、届かない間は知らせないことを本人に確かめる。失う側があるので、本人に返す
- 処置: escalated — deep.md 第 4 回 Q7（`deep-questions-r4.json`・`docs/briefs/CH30-deep-r4.html`）。design D16 の「届かない間は先に知らせる手段は無い」が崩れた premise で、選ぶ側によって圏外の間に消した 1 GiB 超えの動画が戻らない（uncaptured）ので本人に返した

## R3. 「起動すると空きが 1 つ測られて残る」は関数の階層でしか観測されておらず、本番の組み立て（起動時の監視・`ASHIATO_BACKUP=off`・記録のファイル名）はどの試験も固定していない
- 成果物: `crates/server/src/lib.rs`（`run_inner` の `storage_watch::config`・`spawn`）/ `crates/server/src/storage_watch.rs`（`config`・`history_file`）/ `crates/server/src/ch30_tests.rs`
- 根拠: Scenario の WHEN は「S-01 を起動する」だが、印の先（`ch30_tests.rs:563-583`）は試験用の `WatchConfig`（`ch30_tests.rs:544-557`）を組んで `review()` を直に呼ぶ。作業ツリーで (a) `run_inner` の `spawn` を通らなくする、(b) `config()` の `ASHIATO_BACKUP=off` を無視させる、(c) `free-history.json` と `free-history-dev.json` を入れ替える、のどれでも `cargo test -p ashiato-server ch30_` は `48 passed; 0 failed`。
  `grep -rln "storage_watch::config\|storage_watch::spawn" crates/server/src` の結果は `crates/server/src/lib.rs` の 1 つだけ（試験のファイルは呼んでいない）。`grep -rn free-history tools/ web/e2e | wc -l` は 0 で、縦串も空きの記録を見ていない。Q2（直近 30 日の減り方）は本番で記録が 1 日 1 行たまることが前提で、起動の配線が外れても全部緑のまま、画面はずっと見積もりになる
- kind: technical
- 提案: `storage_watch::config(...)` を本番と同じ引数で呼ぶ試験（`ASHIATO_BACKUP=off` でバックアップのドライブが外れる・チャネルごとのファイル名）を足す。縦串（`tools/smoke.d/202612061200_ch30-video-originals.sh`）で、起動後に状態の置き場の `storage/free-history*.json` に 1 行あることを見る
- 処置: fixed D7 — 本番と同じ設定の形（`BackupConfig::from_values`）から `storage_watch::config` を組む試験 `ch30_tests::wiring` を 5 本足した（置き場とバックアップの置き場・`ASHIATO_BACKUP=off` で外れる・開発版のファイル名 `free-history-dev.json`・状態の置き場が無ければ測らない・選んだ置き場）。縦串 `tools/smoke.d/202612061200_ch30-video-originals.sh` に、起動した本物のサーバが `storage/free-history*.json` にそのサーバの起動より後の行を残していることを見る節を足した（`run_inner` の `spawn` の配線が外れると落ちる）
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）
- 判定: ADDRESSED（re-review 3 @057f46fb5f7412ca18d02108a3bbf946a4cc0f72）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）

## R4. 時計が過去へ戻ると、空きの記録のそれより新しい行が全部消える
- 成果物: `crates/server/src/storage_watch.rs`（`record`）
- 根拠: `record()` は `rows.retain(|r| r.day <= row.day && …)` で、記録する日より後の行を落とす（`storage_watch.rs:66-75`）。一時の試験（走らせた後に消した）で、30 日分（2026-11-08〜12-07）に 2000-01-01 の行を 1 つ記録すると `after_reset_to_2000=1`（30 行が 1 行になる）。1 日戻るだけでも、その日より後の行が 1 つ消える（`after_one_day_back=29`）。
  PC の時計が電池切れで初期値に戻るなどで 1 回でも起きると、測った空きの記録は戻らず、減り方は 30 日のあいだ見積もりに戻る（D7 の反転条件は「ファイルが壊れた」だけを見ている）
- kind: technical
- 提案: 最後の行より前の日の値が来たら、記録を書かずに飛ばす（バックアップの `clock_skip` と同じ扱い）。時計が戻る場合の試験を 1 本足す
- 処置: fixed D7 — `record` が最後の行より前の日の値を足さずに `false` を返し、行を消さない。`measure_and_record` は 1 行も足さなければ書かない。試験 `ch30_watch_clock_back_keeps_newer_rows`（Scenario を spec に足した）・`ch30_watch_clock_back_does_not_rewrite_the_history`
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R5. 「動画を受け取らない前の S-01 には、24 時間送らずに待つ」の 24 時間が、試験では 1 時間と 25 時間の間でしか挟まれていない
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/OriginalUploader.kt`（`VIDEO_NOT_ACCEPTED_WAIT`）/ `collector-android/app/src/test/kotlin/dev/ashiato/collector/Ch30VideoOriginalTest.kt`
- 根拠: `VIDEO_NOT_ACCEPTED_WAIT` を `Duration.ofHours(24)` → `ofHours(2)` に変えて `:app:testDebugUnitTest --tests "*Ch30VideoOriginalTest*"` → rc=0（13 本・fail 0）。試験は「1 時間後は読まない・25 時間後に送る」だけを見ている（tasks 6.1）ので、2〜25 時間のどの値でも通る。design D13（仮）の値で本人の答えではないが、Scenario の名前は「24 時間」と言っている
- kind: daily
- 提案: 23 時間 59 分では飛ばし、24 時間で送る境の試験にする
- 処置: fixed D13 仮 — `Ch30VideoOriginalTest.an_old_server_that_refuses_videos_is_left_alone_for_a_day_while_photos_still_go` を、23 時間 59 分では送らず 24 時間ちょうどで送る境の試験にした。`VIDEO_NOT_ACCEPTED_WAIT` を 23 時間に壊すと FAILED、戻して 13 本 pass
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）

## R6. spec の「原本の量がソースごとに出る」の「0.79 GB」は、同じ Requirement の「小数 1 桁」では出せない。e2e は spec の値を使っていないので、この食い違いが見えていない
- 成果物: `openspec/changes/ch30-store-video-originals/specs/data-durability/spec.md`（画面の Requirement）/ `web/src/mediaStorage.ts`（`gbLabel`）/ `web/e2e/ch30-media-storage.spec.ts`
- 根拠: Requirement は「量を GB（1024 の 3 乗）で小数 1 桁」、Scenario の THEN は「動画 17 件・0.79 GB」。`node -e` で `gbLabel` と同じ式を走らせると `0.79 → "0.8 GB"`。e2e の印の先（`ch30-media-storage.spec.ts:92-97`）は写真 3.0 GB・動画 1.5 GB という別の値で確かめていて、spec の GIVEN（1,068 件・2.9 GB・17 件・0.79 GB・動画の待ち 2 件）を使っていない。ほかの画面の Scenario（C: 931 GiB・空き 49 GiB・24 日）も e2e は D: 1000 GB・400 GB・150 日で確かめている
- kind: daily
- 提案: Scenario の「0.79 GB」を「0.8 GB」に直す（spec の側）。e2e の値を spec の GIVEN に寄せると、文言と数値の主張をそのまま観測できる
- 処置: fixed D10 仮 — spec の Scenario「原本の量がソースごとに出る」の THEN を「動画 17 件・0.8 GB（小数 1 桁）」に直し、GIVEN に 1024 の 3 乗の単位を書いた。e2e の印の先を spec の GIVEN の値（写真 1068 件 2.9 GB・動画 17 件 0.79 GiB・動画の待ち 2 件）にし、「原本 17 件 0.8 GB / 待ち 2 件」を確かめる
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）

## 作業ツリーの確認

壊したものはすべて `git checkout -- <file>` で戻した（Rust 14 回の走らせで 16 か所・Kotlin 4 回の走らせで 10 か所・一時の試験 1 回）。始める前の `git status --porcelain` は空、終えた後に差があるのはこのファイルだけ。`tools/smoke.sh` が試験用の DB を止めたので、`tools/db.sh up -d --wait db` と `tools/db-roles.sh` で上げ直した。

## code-verify の結論
- 結論: 不一致（6 件。R1・R2・R3・R4・R5・R6）。申告した 13 項目の検証コマンドは、この席で走らせ直して全部一致した
- 確かめた範囲: tasks の全検証コマンド（cargo の全体 2621 本・clippy・携帯の単体の全体・エミュレータの MediaCaptureInstrumentedTest・e2e・vitest・smoke・検査 7 本（check-* 6 本と check_scenarios））、固定値の python での再計算、ガードと本人の決定の値を壊す試し（Rust 16 か所・Kotlin 10 か所）、一時の試験 2 本（R1・R4）、要件の置き換えと ST31 への申し送りの grep
- 見ていない範囲: Windows の実物（`sysinfo` のドライブ名 `C:`・`icacls`/`robocopy` の手順）、配る組み立てに `ASHIATO_SERVER_TEST_FREE_BYTES` が入らないこと（`check-artifacts.sh --self-test` だけ。release は組んでいない）、エミュレータは ONLY の 1 クラスだけ、e2e は ch30 の 1 ファイルだけ、本人の携帯と本番（13.1・13.2）

## security review（62c1ce6..f87fe13）

見た経路:
- `GET /media/storage` → `access_log::middleware`（`ApiToken` は `collector_allows` の表で通す。`access_log.rs:254`）→ `storage_get` の `authorize`（`storage_watch.rs:738`。衛星は 403）→ DB と `sysinfo` → JSON。本番の `run_inner` と試験は同じ `router(state)` を通る（4）
- `GET /media/storage` の応答 → 収集アプリの資格情報の持ち主へ `too_large_videos.items`（撮影日時・大きさ・長さ）と `sources`（3。R7）
- `PUT/HEAD /media/originals/{sha256}`（`c01-video` を足した）→ `has_room_for`（本文を読む前。ログは `free_gib` だけ）→ `find_record`（`deleted_at IS NULL`。`media.rs:732`）→ 置き場。消した記録の動画は 409 `record_missing` で置かれない（3）
- `POST /media/missing` の `c01-video` → `validate` の `ORIGINAL_SOURCES`（`media_missing.rs:106`）→ 台帳。値は bind だけ（2）
- 空きの記録 `free-history*.json` の読み → `MAX_HISTORY_BYTES` で頭打ち → `serde_json`。壊れていれば空から始め、ログは種類だけ（`storage_watch.rs:75-110`）（3）
- 試験の差し込み `ASHIATO_SERVER_TEST_FREE_BYTES` → `cfg(ashiato_test_build)` の中だけ（`media.rs:191-197`・`storage_watch.rs:395`）。`build.rs:38` は `ASHIATO_RELEASE=1` のとき cfg を立てず、`tools/release/build.sh:89` が配る組み立てで 1 を渡す（3）
- 携帯の `StoragePoller` → `HttpTransport({ Config.baseUrl }, { Config.apiToken }, "/media/storage")`（ほかの送りと同じ接続先と資格情報）→ 通知は件数と空きだけ。ログは `Telemetry.line` の種類と例外のクラス名だけ（3）
- 画面の `MediaStoragePanel` → React の文字の差し込みだけ（`dangerouslySetInnerHTML` 無し）（2）
安全の決め手: 新しい口 `GET /media/storage` は、本番と同じ `router()` の中で `access_log::middleware` と `authorize` を必ず通る —— 確かさ 4。`scripts/quiet-run sec -- cargo test -p ashiato-server -- ch30_storage_api collector_scope` → 28 passed / 0 failed（`ch30_storage_api_refuses_without_credentials`: 資格情報なしで 401・応答に `free_bytes` 無し、`ch30_storage_api_refuses_satellite_credentials`: 403、`st44_routes_without_credentials`・`st44_routes_api_token_outside_403` が全経路で通る）
見ていない範囲: 動画の記録を消しても置き場とバックアップの組に原本が残ること（design の範囲外 C10 で決めたので指摘にしない）、Windows の実物の ACL（`icacls` の手順）、配る組み立てのバイナリに差し込みの文字列が無いことを実物で見ること（release を組んでいない）

## R7. 収集アプリの資格情報で、携帯が使わない動画の撮影日時・長さ・大きさとソースごとの件数まで読める（PC の収集アプリも同じ資格情報）
- 成果物: `crates/server/src/storage_watch.rs`（`storage_get`・`too_large_videos`）/ `crates/server/src/collector_scope.rs`
- 根拠: `collector_scope.rs:17` が `GET /media/storage` を収集アプリの資格情報に開く → `storage_get` は呼び手を見ずに同じ応答を返す（`storage_watch.rs:738` は `authorize` の戻り値を捨てる）→ 応答の `too_large_videos.items[]` は `core.event` の `event_time`・`size_bytes`・`duration_ms`（`storage_watch.rs:672-698`）、`sources` は `/media/summary` と同じ欄（`storage_watch.rs:769`）。CH30 より前は、`/media/summary` が表に無いので、収集アプリの資格情報ではこれらを読めなかった。携帯が読むのは `level`・`drives[].free_bytes`・`lines[].days_left`・`too_large_videos.count` だけ（`StoragePoller.kt:19-36`）で、`items` と `sources` は使わない（画面だけが `MediaStoragePanel.tsx:107` で使う）。資格情報は 1 つ（`lib.rs:1032` の `secrets.api_token()`）なので、PC に置いた値でも同じものが読める。端末か PC から値を取った人は、動画をいつ撮ったか（行動の記録）を読める（確かさ 3。走らせて示してはいない）
- kind: technical
- loss: exported
- 提案: `authorize` が返す `Caller` を見て、`ApiToken` には `items` と `sources` を空にした応答を返す（携帯の DTO は `ignoreUnknownKeys` なので壊れない）。収集アプリの資格情報で `items` が空になる試験を 1 本足す。design D11（仮）の「携帯と画面の両方で同じものを読める」を直す
- 処置: fixed D18 仮 — `storage_get` が `authorize` の `Caller` を見て、収集アプリの資格情報（`ApiToken`）には `too_large_videos.items` と `sources` を空で返す（件数・レベル・空き・残り日数は返す）。design D18（仮）と台帳（`provisional.py add --id D18 --rests-on D11`）、spec に条項と Scenario「収集アプリの資格情報では、送れない動画の件数だけが読める」を足した。試験 `ch30_storage_api_collector_token_reads_counts_without_items_or_sources`。`docs/openapi.json` を作り直した
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## /code-review（62c1ce6..584d967）

見た: Claude Code の組み込みの `/code-review`（7 件）。写しは scripts/code_review_record.py

## R8. The backup threshold shown on the screen and used for the `backup_stopped` level is too low. `forecast_inputs` sets `next_backup_bytes` to `pg_database_size` only. The real check in `backup/run.rs` (`estimate_bytes`) adds the unshared media bytes for a full set, and uses twice the previous incremental for an incremental set. Now that video originals land in D-02, the media share is large. Fix: compute the estimate the same way as the backup run (set kind, unshared media bytes, previous incremental), or share that code.
- 成果物: crates/server/src/storage_watch.rs:723
- 根拠: DB is 2 GiB, 80 GiB of video originals not yet in a full set, 60 GiB free on the backup drive. The forecast threshold is 22 GiB, so the level is ok. The real full backup needs 20 + 82 GiB and is refused with NoSpace, but the screen and phone still say there is room.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 — R1 と同じ直し（`next_set_estimate` で完全と増分の見込みの大きい方を使う）。試験も R1 と同じ 2 本
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R9. The refusing state turns on and off on every upload run, which spams the log and repeats the phone notification. `has_room_for` sets `since` when one large body (a video) does not fit above the floor. The next small image that does fit runs `since.take()` and logs "戻った". The uploader sends images before videos, so every run has an image accept followed by a video refusal. Fix: only clear `since` when the free space itself is above the floor plus a margin, or track a size-independent low state separately from per-request refusals.
- 成果物: crates/server/src/media.rs:238
- 根拠: 12 GiB free and a 2.5 GiB video queued with new photos. Each run logs "断り始め" then "戻った", and `GET /media/storage` alternates between `refusing` and `ok`. On Android, an `ok` poll resets `sounded` to OK and the next `refusing` poll sounds the notification again.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D5 仮 — `FloorState.refused_need`（断っている間に断った本文の最大）を持ち、空きからそれを引いても下限が残る確かめを通ったときだけ断っている状態を終える。小さい写真を受け取っただけでは終わらない。spec（device-collection）の「断っている」の定義と design D5（仮）を直し、Scenario「大きい動画を断った後に小さい写真を受け取っても、断っている状態は終わらない」を足した。試験 `ch30_floor_small_photo_does_not_end_refusing_a_big_video`（写真と 1 GiB の動画を 3 回交互に送って、断り始めは 1 回目のまま・ログは 1 行）・`ch30_floor_head_not_yet_ends_refusing` を新しい定義に直した（2.5 GiB の本文は本文の上限で 413 になるので、根拠の場面は 10.5 GiB の空きと 1 GiB の動画で再現した）
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R10. The backup role is given to the default backup place's drive even when a chosen place is active and backups actually go there. `config` always watches `default_place().dir` plus `readable_chosen()`. If the system drive is low, the level becomes `backup_stopped` even though backups are written to the external drive with plenty of room. Fix: watch only the place `BackupConfig::destination` would write to (or the chosen place when it is set and readable).
- 成果物: crates/server/src/storage_watch.rs:491
- 根拠: A chosen external backup drive has 500 GiB free and C: has 15 GiB free. C: carries the backup line (20 GiB + DB), so it is below, the level is `backup_stopped`, the phone notifies "バックアップが空き不足で止まっています", and backups keep succeeding.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D7 — `BackupConfig::current_place`（`destination(false)` と同じ決め方）を足し、監視するバックアップのドライブを、いま組を書く置き場 1 つにした（既定の置き場のドライブに役を付けない）。試験 `ch30_wiring_readable_chosen_place_is_the_only_backup_drive`（選んだ置き場が読める前は既定の置き場、印を置くと選んだ置き場だけ）
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R11. `days_left: 0` is ambiguous. `Remaining::Passed` maps to `Some(0)`, but `Remaining::Days(0)` (less than one day left, not yet below the line) also maps to `Some(0)`. The web `daysLeftLabel` shows 0 as "already below" (`m.passed`), so the screen claims the line has been crossed when it has not. Fix: report 0 only for Passed and clamp Days to at least 1, or add an explicit `below` flag to `LineView`.
- 成果物: crates/server/src/storage_watch.rs:637
- 根拠: The drive is 3 GiB above the backup line and losing 5 GiB a day. `Days(0)` gives `days_left 0`, and the screen shows the line as already crossed while the backup still runs.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 — `drive_view` で `Remaining::Days(d)` を `d.max(1)` にし、0 は `Passed` だけにした（openapi の説明も直した）。spec に「0 はもう割っていることだけ」を書いた。試験 `ch30_storage_api_less_than_a_day_left_is_not_zero`（下限の 0.5 GiB 上・1 日 1 GiB 減りで 1、割っているバックアップの線は 0）
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R12. The estimated drain rate is inflated by the one-time video backfill. With no history row 30 days old (true for the first 30 days after this change ships, since the history file is new), `rate_of` uses `received_30d_bytes / 30`. That sum includes every past video uploaded by the backfill burst, so the forecast reports a few days left and the level is `soon`, which sounds the notification. Fix: exclude backfilled or backlog originals from the estimate (e.g. count by event time, not `received_at`), or skip estimated rates when choosing the level.
- 成果物: crates/server/src/storage_watch.rs:251
- 根拠: After the update, the phone backfills 150 GiB of old videos within a week. The estimate is about 5 GiB/day, so a drive with 80 GiB above the floor shows about 14 days and `soon`, and the phone sounds "空きが減っています" while real growth is much lower.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 — 見積もりの元を、直近 30 日に受け取った原本のうち記録の撮影日時（`core.event.event_time`）も直近 30 日のものにした（過去ぶんの流し込みを数えない）。spec と design D8（仮）を直した。試験 `ch30_storage_api_estimate_skips_backfilled_originals`（1 年前に撮った動画を今日受け取っても見積もりに入らない）
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R13. Each HEAD probe for an unreceived original runs `has_room_for(0, …)`, and every refusal increments `refused`. The count shown on the screen as "断った回数" therefore also counts HEAD queries, not only rejected originals. Fix: count refusals only on PUT, or count HEAD and PUT separately.
- 成果物: crates/server/src/media.rs:932
- 根拠: While the drive is low, the phone's uploader sends a HEAD each retry, and the panel's refusal count grows with HEAD polling frequency even though no original body was ever refused.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: HEAD の拒否は spec が「断る」と定めている（device-collection の「受け取り済みかの問い合わせの時点で…10 GiB を割る THEN…送り直せる失敗を返す」と Scenario「空きが下限を割ると、受け取り済みかの問い合わせで断る」。回数の条項は「断り始めた時刻と、それから断った回数」）。さらに携帯は 1 本ごとに必ず HEAD を先に送り、503 ならその回をやめて PUT しない（`OriginalUploader.kt` の `send` → `headStep` の `else -> Step.Retry(..., stop = true)`）。空きが下限を割っている間は PUT が来ないので、PUT だけを数えると「断っている・0 回」と出て、断っていることと回数が食い違う。503 を受けた携帯はその送る回を止める（`stop = true`）ので、断っている間の HEAD は送る回ごとに 1 回で、回数は断った送りの試みの数になる（問い合わせの頻度で膨らまない）。design D5（仮）に書いた
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R14. `review` sets `last_measured = Some(today)` before measuring. If nothing can be measured yet (for example the backup sets dir does not exist yet and fails canonicalize on unix, with no media dir), `measure_and_record` returns Ok without writing, and nobody retries until the next day. Fix: set `last_measured` only after a successful write that recorded at least one drive.
- 成果物: crates/server/src/storage_watch.rs:452
- 根拠: The server starts before the backup dir is created. The startup measure records nothing, and the history misses that day even after the dir appears minutes later, which delays the 30-day measured rate.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D7 — `measure_and_record` が測れたドライブの有無を返し（`io::Result<bool>`）、`review` は測れなかった見直しでは `last_measured` を進めず、60 秒後の次の見直しで測り直す（書けなかったときは今どおり次の日）。試験 `ch30_watch_unmeasurable_boot_measures_again_the_same_day`
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

# CH30 コード検証 第 2 回（code_verify。2026-12-07・HEAD 76f36986a。settle の直し 8154598d2 と Task 14 の後）

## 申告と実測（第 2 回）

申告: 14/16 が `[x]`（1.1〜12.1・14.1。13.1・13.2 は人間の確認待ち）。検証コマンドはこの席で走らせ直した（DB は `tools/db.sh up -d --wait db` + `tools/db-roles.sh`）。始める前の `git status --porcelain` は空。

| 項目 | 検証コマンド（tasks.md） | 実測 |
|---|---|---|
| 1.1 | `ch30_video_`（≥4）/ `media_`（≥20）/ `check-openapi.sh` | 4 本 / 112 本 / rc=0 一致 |
| 2.1 | `ch30_floor_`（≥10）/ `check-log-private.sh` / `check-artifacts.sh --self-test` | 12 本 / rc=0 / rc=0 一致 |
| 3.1 | `st30_keep_`（≥16）/ `--lib st30_plan_`（≥30）/ `! grep MARGIN_DRIVE_DIVISOR…` | 27 本 / 61 本 / rc=0 一致 |
| 4.1 | `ch30_watch_`（≥19）/ `check-scheduled-clock.sh` | 29 本 / rc=0 一致 |
| 5.1 | `ch30_storage_api_`（≥7）/ `check-openapi.sh` / `check-contract-version.sh` | 11 本 / rc=0 / rc=0 一致 |
| 6.1 | gradle `*Ch30VideoOriginalTest*`（≥13）/ `*OriginalUploaderTest*`（≥1） | 14 本 / 30 本・fail 0 一致 |
| 7.1 | gradle `*Ch30VideoBackfillTest*`（≥4） | 5 本 fail 0 一致 |
| 8.1 | gradle `*Ch30StorageNoticeTest*`（≥11）/ `*Outage*`（≥1） | 11 本 / 28 本・fail 0 一致 |
| 8.2 | gradle `*Ch30UnsavedVideoNoticeTest*`（≥12） | 18 本 fail 0 一致 |
| 9.1 | `ONLY=…MediaCaptureInstrumentedTest tools/android-emulator.sh` / `:app:testDebugUnitTest` 全体 | `[quiet-run] emu: rc=0`（XML 2 本・failures 0・errors 0。`a_photo_and_a_video_each_send_their_record_and_original` を含む）/ 04:27 の回で rc=0・964 本・failure 0 一致 |
| 10.1 | `tsc --noEmit` + vitest `mediaStorage.test.ts` / e2e `ch30-media-storage.spec.ts` / vitest 全体 | rc=0（7 本）/ `[quiet-run] e2e: rc=0`・8 passed / 551 passed 一致 |
| 11.1 | `tools/smoke.sh` / `grep … docs/storage.md … docs/collector-contract.md` / `check-shared-appends.sh` | `[quiet-run] smoke` rc=0（ログに `== CH30.` が 3 行・「縦串 OK」1 行）/ rc=0 / rc=0 一致 |
| 12.1 | `check_scenarios.py` / `cargo test -p ashiato-server` 全体 / clippy / 外した印の grep | 「scenarios: OK」rc=0 / rc=0（2635 passed・0 failed）/ rc=0 / rc=0 一致 |
| 14.1 | gradle `*Ch30UnsavedVideoNoticeTest*`（≥18）/ `*Ch30VideoOriginalTest*`（≥14）/ 単体の全体 / `check_scenarios.py` | rc=0・18 本 / rc=0・14 本 / rc=0 / rc=0 一致 |

**申告と実測は 14 項目とも一致した。** 下の指摘は、緑のまま残っている「壊しても落ちない」箇所。

### 手ごとの結果（第 2 回）

- **手 1（固定値の再計算）**: python で独立に計算した。Task 14 の試験の `2L shl 30` = 2147483648 > 上限 `1L shl 30` = 1073741824（携帯 `OriginalUploader.kt:31`・サーバ `media.rs:26` とも 1 GiB）。R11 の試験（`ch30_tests.rs:1371`）: 空き 10.5 GiB・30 日前 40.5 GiB → 1 GiB/日、下限まで 0.5 日 → 切り捨て 0 → `max(1)` で 1、バックアップの線は割っている 0。R1/R8 の試験（`ch30_tests.rs:1389`）: 空き 40 GiB・見込み ≥ 30 GiB + DB → 線 ≥ 50 GiB で `backup_stopped`。どれも試験の期待値と一致
- **手 2（ガードを壊す）**: どれも作業ツリーで壊し、走らせてから `git checkout` で戻した。
  - settle の直し: R7（`storage_get` で `screen` を常に真）→ `ch30_` 1 本 FAILED（`…collector_token_reads_counts_without_items_or_sources`）。R4（`record` の時計の戻りの確かめを外す）→ 2 本 FAILED。R10（`current_place` → `default_place`）→ 1 本。R11（`days.max(1)` を外す）→ 1 本。R14（測れなかった見直しで `last_measured` を進める）→ 1 本。R9（`refused_need` を見ない）→ 2 本。R12（撮影日時の絞りを外す）→ 1 本
  - 縦串: `lib.rs` の `run_inner` で `storage_watch::spawn` を通らなくする（`watch.as_ref().filter(|_| false)`。`cargo check` のエラー 0）→ `tools/smoke.sh` rc=1、最後の行は `== CH30. 起動した本物のサーバが、状態の置き場の storage/free-history*.json に…`（前回 R3 の配線のガードは効いている）
  - R1/R8 の直し（`next_set_estimate`）の 2 つの項は壊しても落ちない（**R16**）
  - Task 14（携帯）: 走査の後の手元の契機を外す（M1）→ 5 本 FAILED、`localCount = { 0 }`（M2）→ 5 本、`settleServer` が控えでなく全部を引く（M3）→ 1 本（印なしの D19 の試験）、`send` の上限の確かめを `HEAD` の後に戻す（M4）→ 4 本、`markCounted` を何もしない（M6）→ 3 本。欠けの置き場の項を外す（M5）・流し込みの契機を外す（M7）は落ちない（**R15**）
- **手 3（Scenario と試験）**: `python3 scripts/check_scenarios.py . ch30-store-video-originals` rc=0（scenarios: OK）。Task 14 で足した 6 本（`device-collection` の「1 GiB を超える動画は、受け取り済みかを問い合わせずに欠けにする」・`data-durability` の届かない間の 5 本）の印の先を読んだ。手元の契機の 5 本は `TestableLocationService` の組み立てを通り（`scanLargeVideo` が `MediaScanner.scan` を走らせる）、問い合わせの回数・文面・音を観測している。階層のずれは見つからなかった
- **手 4（本人の決定が試験で固定されているか）**: 第 4 回 Q7「携帯が送り待ちの大きさから自分で数え、届かない間もすぐ知らせる」を、tasks 14.1 と design D16・D19（仮）の部品ごとに壊した（手 2 の M1〜M7）。和の 3 項のうち「未送信の欠けの置き場の報告」と、契機の「過去ぶんの流し込み」は、変えても全部通る（**R15**）。第 1 回の値は前回のとおり（今回は動かしていない）
- **手 5（`[x]` と実体）**: 上の表のとおり。`cargo test` の対象はすべて lib の試験で、`--test <名前>` 型のターゲットは無い。14.1 の試験クラス 2 つは実在し、件数の下限を満たす
- **手 6（隙間）**: Task 14 の経路で、送りの回の途中で圏外になったときに欠けの報告が携帯に残る場面を一時の試験で通した（**R15** の根拠）。本番のコードでは正しく 2 本・音つきになる。読んだだけで走らせていない経路（欠けの報告の受け取りを知らせた後に `outbox.remove` が書けない・`SharedPreferences.apply()` の書き終わる前にプロセスが落ちる）は指摘にしない（見ていない範囲に置く）
- **手 7**: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/ch30-store-video-originals` → `[]`）。`correction-review.md` は書いていない

## R15. 手元の件数のうち「未送信の欠けの置き場の報告」の項と、「過去ぶんの流し込み」の契機は、外しても携帯の単体の試験が全部通る（Q7 の決定の一部が試験で固定されていない）
- 成果物: `collector-android/app/src/main/kotlin/dev/ashiato/collector/UnsavedVideoNotice.kt`（`LocalUnsavedVideos.count`）/ `collector-android/app/src/main/kotlin/dev/ashiato/collector/MediaScanner.kt`（`backfillVideos` の `largeVideos++`）/ `collector-android/app/src/test/kotlin/dev/ashiato/collector/Ch30UnsavedVideoNoticeTest.kt`
- 根拠: (a) `LocalUnsavedVideos.count` の `return inLedger + reports.count { it.isTooLargeVideo() && it.id !in counted }` を `return inLedger` にし、(b) `backfillVideos` の `(item.row.sizeBytes ?: 0L) > ORIGINAL_BODY_LIMIT -> largeVideos++` を `else -> Unit` にした。両方を当てたまま `./collector-android/gradlew -p collector-android :app:testDebugUnitTest`（全体）→ rc=0・964 本・failure 0。
  (a) の影響を一時の試験（走らせた後に消した）で確かめた: 走査で 1 GiB 超えの動画を 1 本積む（1 本・音つき）→ 記録は受理されるが `/media/missing` だけ届かない送りの回（欠けの置き場に 1 件残る）→ もう 1 本を走査で積む。本番のコードでは `自宅に保存されていない動画が 2 本あります`・音つき（rc=0）。(a) を当てると `1 本あります`・音なし（rc=1）。送りの回の途中で圏外になると、2 本目は鳴らずに文面も 1 本のまま —— 第 4 回 Q7 が防ぐ「届かない間に撮った分に気づけず消す」（uncaptured）がそのまま起きる。
  (b) は tasks 14.1・design D16 が「新しく撮った動画も、D3（仮）の過去ぶんの流し込みも」と名指しする契機だが、どの試験も流し込みで 1 GiB 超えの動画を積んでいない（`Ch30VideoBackfillTest` 5 本も通る）
- kind: technical
- 提案: 上の場面（欠けの報告が置き場に残ったまま、届かない間に次の 1 本を撮る）を `Ch30UnsavedVideoNoticeTest` に 1 本足す。流し込みで 1 GiB 超えの動画を積んだ走査の後に、問い合わせなしで通知が出る試験を 1 本足す
- 処置: fixed D16 — 欠けの置き場の項と流し込みの契機を試験で固定した。`Ch30UnsavedVideoNoticeTest` に、根拠の場面（記録は受理されるが `/media/missing` だけ届かず報告が置き場に残る → 次の 1 本を撮る → 2 本・音つき）をそのまま 1 本（`欠けの報告が送れずに残ったまま、届かない間に撮った次の 1 本でも鳴る`）と、`LocalUnsavedVideos` を直に数える 1 本（台帳の大きい動画 1 + 置き場の too_large の動画の報告 1 = 2、写真の報告は数えない）を足した。`Ch30VideoBackfillTest` に、流し込みで 1 GiB 超えの動画を積んだ走査の後に手元の数えの契機（`onLargeVideoQueued`）が 1 回呼ばれる試験と、1 GiB 以下なら呼ばれない試験を足した（試験の足場 `MediaScanEnv` に呼ばれた回数を数える口を足した）。(a) を当てると前の 2 本、(b) を当てると流し込みの 1 本が落ちることを確かめた
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）
- 判定: ADDRESSED（re-review 3 @057f46fb5f7412ca18d02108a3bbf946a4cc0f72）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）

## R16. R1・R8 の直し（`next_set_estimate`）の 2 つの項 —— 前の完全の組にある原本を引くこと・増分の見込み（前の増分の 2 倍）—— は、外しても `ch30_` と `st30_` が全部通る
- 成果物: `crates/server/src/backup/run.rs`（`next_set_estimate`）/ `crates/server/src/ch30_tests.rs`（`ch30_wiring_next_backup_counts_originals_not_yet_in_a_full_set`）
- 根拠: (S1) `estimate_bytes(Full, …).max(estimate_bytes(Incremental, …, previous_incremental))` から増分の側を外す → `cargo test -p ashiato-server ch30_` 62 passed・`st30_` 257 passed（rc=0）。(S2) `unshared_bytes` に渡す前の完全の組の目録 `latest(SetKind::Full).map(|s| &s.manifest.files)` を `None` にする → 同じく 62 / 257 passed（rc=0）。
  `grep -rn next_set_estimate crates/server/src` は `run.rs`（定義）・`storage_watch.rs`（配線）・`ch30_tests.rs`（2 か所）だけなので、ほかの試験はこの関数を見ていない。印の先の試験は組が 1 つも無い置き場（3000 バイトの原本 + DB 500 → 3500）だけで、API の試験（`ch30_tests.rs:1389`）は `next_backup` を `|db| db + 30 * GIB` に差し替えている。
  どちらも前回 R1・R8 が指摘した「画面と携帯のレベルがバックアップ本体の判定と食い違う」の再発を許す。算術の例（走らせていない）: 完全の組の後に増分 1 つで動画 30 GiB を写した置き場（DB 2 GiB）で、完全の見込み 32 GiB・増分の見込み 64 GiB。S1 だとしきい値は 52 GiB、本体の判定は 84 GiB 要るので、空き 70 GiB では画面は `ok` のまま増分の回が `NoSpace` で止まる。S2 だと、前の完全の組に入っている原本も全部見込みに数えるので、組が取れているのに `backup_stopped` と携帯が鳴る
- kind: technical
- 提案: `ch30_wiring_` に、前の完全の組の目録がある置き場（目録に入っている原本は見込みに入らない）と、前の増分の組がある置き場（見込みが前の増分の 2 倍になる）の 2 本を足す
- 処置: fixed D8 — `ch30_wiring_` に 2 本足した。`…skips_originals_already_in_the_last_full_set`（前の完全の組の目録に a.mp4 3000 が載り、目録に無い b.mp4 1000 だけ見込みに入る: DB 500 → 1500）と `…uses_twice_the_previous_incremental`（前の増分の組の大きさの 2 倍が完全の見込みより大きければそれ）。どちらも `next_set_estimate` と本番の組み立て（`storage_watch::config` の `next_backup`）の両方を見る。S1（増分の側を外す）で後者、S2（目録を None）で前者が落ちることを確かめた
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）
- 判定: ADDRESSED（re-review 3 @057f46fb5f7412ca18d02108a3bbf946a4cc0f72）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）

## 作業ツリーの確認（第 2 回）

壊したものはすべて `git checkout -- <file>` で戻し、戻すたびに `git status --porcelain` の md5 が壊す前と同じことを確かめた（携帯 8 か所・一時の試験 1 回、サーバ 9 か所、縦串 1 回）。縦串の 1 回目は壊し方が型の誤りでビルドが落ちた（rc=101）ので数えず、ビルドの通る壊し方でやり直した。`tools/smoke.sh` が止めた試験用の DB は `tools/db.sh up -d --wait db` と `tools/db-roles.sh` で上げ直した。終えた後に差があるのはこのファイルだけ。

## code-verify の結論
- 結論: 不一致（2 件。R15・R16）。申告した 14 項目の検証コマンドは、この席で走らせ直して全部一致した
- 確かめた範囲: tasks の全検証コマンド（cargo 全体 2635 本・clippy・携帯の単体の全体 964 本・エミュレータの MediaCaptureInstrumentedTest・e2e・vitest 全体・smoke・検査 7 本と check_scenarios）、固定値の python での再計算、壊す試し（携帯 8 か所・サーバ 9 か所・縦串の起動の配線 1 か所）、一時の試験 1 本（R15）
- 見ていない範囲: Windows の実物（`sysinfo` のドライブ名・`icacls`/`robocopy`）、本人の携帯と本番（13.1・13.2）、エミュレータは ONLY の 1 クラスだけ・e2e は ch30 の 1 ファイルだけ、欠けの報告の受け取りを知らせた後に `outbox.remove` が書けない場合と `SharedPreferences.apply()` が書き終わる前にプロセスが落ちる場合の手元の件数（読んだだけで走らせていない）、R16 の数値の例は算術だけで本体のバックアップは走らせていない

## security review（f87fe13..6e14131）

前の security review（62c1ce6..f87fe13）の後に入った、settle の直し（8154598d2）と Task 14（91fa44e40）だけを見た。
見た経路:
- `GET /media/storage` → `access_log::middleware` → `storage_get` の `authorize` の `Caller` → `matches!(…, Caller::WebSession)` が真のときだけ `too_large_videos.items` と `sources` を返す。`ApiToken` は `items.clear()`・`sources` は空（`storage_watch.rs:767-813`）。許すのが `WebSession` だけなので、`Caller` に種類が増えても絞る側に倒れる（4）
- 同じ口の見込みに足した `next_set_estimate`（`backup/run.rs:1344`）→ `unshared_bytes`・`tree_bytes`（`backup/files.rs:233,274`）は `symlink_metadata` の大きさだけを読み、中身もパスも応答に出さない。応答に足したのは `next_backup_bytes` の数だけ（3）
- 減り方の見積もりの SQL（`storage_watch.rs:738-746`）→ 値は `bind` だけ・返すのは合計の 1 つ（2）
- `PUT/HEAD /media/originals/{sha256}` の `has_room_for` に足した `refused_need`（`media.rs:248,259`）→ ログは前と同じ `free_gib` だけ（2）
- 空きの記録 `record`・`measure_and_record`（時計が戻った日は書かない）→ 書く中身は前と同じ（日・空き・大きさ）（2）
- 携帯: 走査 → `onLargeVideoQueued` → `StoragePoller.pollLocal`（通信しない）→ 通知は件数だけ。`SharedPreferences` に足したのは件数 2 つ（`server_count`・`unread_accepted`）だけで、識別子・撮影日時・名前は置かない。`LocalUnsavedVideos.counted` は報告の識別子をメモリにだけ持つ（`UnsavedVideoNotice.kt:87-106`）。ログは `Telemetry.line` の種類と例外のクラス名だけ（3）
- 携帯の `OriginalExchange.send`: 一覧の大きさが上限を超える行は `HEAD` も送らず欠け `too_large` にする（`OriginalUploader.kt:281`）→ 新しい送信先・新しい通信は無い（3）
- 縦串 `tools/smoke.d/202612061200_ch30-video-originals.sh` の追加 → 空きの記録に置き場の場所（`$ASHIATO_MEDIA_DIR`）が出ていないことを確かめる行がある。出力は時刻の数だけ（2）
安全の決め手: 収集アプリの資格情報で読める `GET /media/storage` は、`Caller::WebSession` のときだけ動画の撮影日時・大きさ・長さの一覧とソースごとの量を返す（R7 の直し）—— 確かさ 4。`scripts/quiet-run sec -- cargo test -p ashiato-server -- ch30_storage_api collector_scope st44_routes` → rc=0・32 passed / 0 failed（`ch30_storage_api_collector_token_reads_counts_without_items_or_sources`: 収集アプリの token で `items` `sources` が `[]`・応答に `2026-11-03` と `720000` が無い、画面のログインでは 1 件読める。`…refuses_without_credentials` 401・`…refuses_satellite_credentials` 403）。壊すと落ちることは code-verify 第 2 回の手 2（`screen` を常に真 → 1 本 FAILED）で確かめ済み
見ていない範囲: 動画の記録を消した後も置き場とバックアップの組に原本が残ること（design の範囲外 C10。前回と同じ）、Windows の実物（`sysinfo` のドライブ名・ACL）、携帯の通知の鍵の画面での見え方（文面は件数だけなので走らせていない）

指摘なし

## /code-review（62c1ce6..53cef50）

見た: Claude Code の組み込みの `/code-review`（9 件）。写しは scripts/code_review_record.py

## R17. The 10 GiB free-space floor can be overrun. `has_room_for` reuses the measured free space for 60 seconds and never subtracts the bytes it has just let through. Every PUT in that window is checked against the same old value. Fix: after accepting, subtract `incoming` from the cached `measured` free value, or drop the cache once a PUT is accepted.
- 成果物: crates/server/src/media.rs:426
- 根拠: Free space is 14 GiB. The phone uploads 1 GiB videos one after another over the LAN, about 10 s each, all inside one 60 s window. Each check does 14 − 1 ≥ 10 against the cached 14 GiB and passes. After six videos the drive has about 8 GiB free, below the floor that is meant to stop the DB and server running out of space.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D5 — `has_room_for` が受け取ると決めた本文の大きさを、使い回す空き（`measured`）から引く。60 秒の間に続けて来る本文は前に受け取ると決めた分を引いた空きで確かめる（受け取れずに終わった分は次に測るときに戻る）。試験 `ch30_floor_reused_measurement_subtracts_bodies_already_accepted`（下限 + 2.5 本ぶんの空きで 3 本を 10 秒おきに送ると、1・2 本目は 201・3 本目は 503、測ったのは 1 回）。引く行を外すと落ちることを確かめた
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R18. The refusing state (`low.since`) only clears inside `has_room_for`, which runs only when a PUT or HEAD arrives. `GET /media/storage` reports `refusing` from `low.since.is_some()` without measuring again. Also, after a large body has been refused, the state stays on until free − `refused_need` ≥ floor. Fix: re-check the current free space in `storage_get` (or `storage_low()`), and clear `since` or `refused_need` when the refused row no longer exists.
- 成果物: crates/server/src/media.rs:452
- 根拠: A 1 GiB video is refused. The user frees space so free is 10.5 GiB, which is enough for photos. Either nothing is sent while the row is backing off, or only small photos arrive, so `since` never clears. The web page and the phone notification keep showing 'refusing (originals not accepted)' even though originals are being accepted.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D5 — 断っている間は、状態を読むとき（`App::media_storage_low` → `MediaConfig::storage_low_at`。`GET /media/storage` が使う）にも空きを確かめ（60 秒の使い回しは同じ）、断った本文のうち最も大きいものを引いても下限が残れば断っている状態を終える（ログの「戻った」も同じ 1 行）。携帯は 503 の行を最大 1 時間空けて試し直すので、空きを空けた後もその間「断っている」と出し続けていた。根拠の後半（10.5 GiB の空きで 1 GiB を断った後も `refusing` のまま）は spec と design D5（仮）が定める「断っている」の定義（`review/code.md` R9 の直し）どおりなので変えない（試験 `…keeps_refusing_while_the_refused_body_does_not_fit` で固定）。spec（device-collection）の定義に「断っているかを読み出すときに空きを確かめる」と Scenario「空きが戻れば、原本が来なくても状態を読むときに断っている状態が終わる」を足し、design D5（仮）に書いた。試験 `ch30_floor_reading_the_state_ends_refusing_once_space_is_back`（読むときの確かめを外すと落ちる）
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R19. `LocalUnsavedVideos.count()` can count the same video twice. It counts ledger rows over the size limit and also `too_large` reports in the missing outbox. `settle()` adds the report before it removes the ledger row, and it runs on the uploader thread, separate from `pollLocal` and the outage executor. Because `UnsavedVideoNotice` only plays a sound when the count is above `sounded`, an inflated count raises `sounded`. Fix: count by distinct sha256 across both sets.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/UnsavedVideoNotice.kt:104
- 根拠: One large video is scanned and `pollLocal` runs while the uploader is between `reporter.report` and `ledger.removeAll`. The count is 2, the notification shows 2 with sound, and `sounded` = 2. Later a second real oversize video makes the true count 2, so the notification updates silently and the user gets no alert for the new video.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D19 — `LocalUnsavedVideos.count` を内容ハッシュの集まりで数える: 台帳の上限超えの動画と、置き場の too_large の動画の報告（受け取られて unread に移っていないもの）の和集合から、unread に移った報告の動画を引く。送り手が報告を足してから台帳の行を外す間に数えても 1 本。試験 `同じ動画が台帳と置き場の両方にあっても 1 本に数える`（和集合をやめて足すと落ちる）
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）

## R20. Against a server older than CH30, the phone first finds out that videos are refused only after a full PUT of up to 1 GiB. The old server hashes the whole body before it answers `422 video_not_accepted`, and HEAD returns 404. Non-backlog videos are sent on any network, and the pause lives only in memory. So the phone can send up to 1 GiB over mobile data every 24 h, and again after each restart. Fix: probe with a cheap request before streaming (HEAD or contract version), or never send videos over metered data until a video PUT has succeeded once.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/OriginalUploader.kt:193
- 根拠: A phone on mobile data with the new app talks to an old server. Every 24 h, and after every app restart, it uploads a whole video that the server throws away.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D13 — 携帯は動画の本文を送る前に、`GET /media/storage`（この change で足す口。前のサーバには無く 404）で S-01 が動画を受け取るかを確かめる（`OriginalEnvironment.videosAccepted`。2xx で受け取る・404 で受け取らない・それ以外は分からない）。受け取らないと分かれば本文も `HEAD` も送らず、今の `video_not_accepted` と同じ 24 時間の待ちに入る。受け取ると分かれば起動している間は問い合わせ直さない。分からなければ今までどおり本文を送る（422 の待ちは残る）。空きの通知の問い合わせとは別の口（`newVideoProbeGet`）で打つ。spec（device-collection）に条項と Scenario「動画を受け取らない前の S-01 には、動画の本文を送らずに待つ」、design D13（仮）と `docs/collector-contract.md` の 422 の行に書いた。試験 `an_old_server_found_by_the_probe_gets_no_video_body_at_all`・`a_server_that_accepts_videos_is_probed_once`（問い合わせを外すと 2 本とも落ちる）
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）

## R21. `next_backup` calls `next_set_estimate` on every `GET /media/storage`. That walks the whole originals tree and stats every file (`unshared_bytes`), reads the backup set manifests, and probes the chosen backup place. The phone polls this endpoint on every location heartbeat and after each too-large report, and the web page calls it on load. Now that videos are stored too, the tree is large. Fix: cache the estimate (for example, compute it once a day in the daily measure) instead of per request.
- 成果物: crates/server/src/storage_watch.rs:551
- 根拠: With tens of thousands of originals on a slow or USB drive, each heartbeat poll from the phone walks the whole tree on the blocking pool. Disk I/O and latency rise for uploads and backups.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 — `backup::run::NextSetParts`（置き場を歩いて読む部分: 前の完全の組に無い原本の和と前の増分の大きさ）を分け、`storage_watch::config` の `next_backup` は同じ置き場なら `ESTIMATE_REUSE`（10 分）使い回し、DB の大きさだけ毎回足す。design D8（仮）に書いた。試験 `ch30_wiring_next_backup_reuses_the_walk_but_not_the_database_size`（使い回す間に原本を足しても見込みは変わらず、DB の大きさは今の値）。使い回しを外すと落ちることを確かめた
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R22. The query for 'originals received in the last 30 days' joins `core.event` only on sha256 and kind. It does not filter `deleted_at IS NULL` or `logical_source`. A deleted event with a recent `event_time`, or a non-original media event with the same sha, makes the original count toward the estimated decline rate. Fix: add `e.deleted_at IS NULL` and `e.logical_source = ANY(ORIGINAL_SOURCES)`, as the other queries do.
- 成果物: crates/server/src/storage_watch.rs:741
- 根拠: The user deletes a recent video record, but its original row stays. `received_30d_bytes` still includes it, so the estimated days-left is too pessimistic until 30 days of history exist.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 — 見積もりの SQL の `core.event` に `e.deleted_at IS NULL` と `e.logical_source = ANY(ORIGINAL_SOURCES)` を足した。design D8（仮）に書いた。試験 `ch30_storage_api_estimate_skips_backfilled_originals` に、新しく撮って原本を置いた後に記録を消した動画を足した（見積もりは新しく撮った 1 本だけのまま）。絞りを外すと落ちることを確かめた
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## R23. The phone notification turns bytes into 'GB' with 1e9. The web page (`gbLabel`) and the server use GiB (1024³) and also label it 'GB' ('Windows の表示と同じ'). So the same free space shows different numbers on the phone and on the web. Fix: use 1024³ to match `mediaStorage.ts`.
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/StorageNotifier.kt:691
- 根拠: Free space is 12 GiB. The web page shows '12.0 GB' and the phone notification shows '空き 12.9 GB'.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D9 — 携帯の通知の空きを 1024 の 3 乗で GB にした（画面の `gbLabel`・サーバと同じ）。`Ch30StorageNoticeTest` の空きを 1024 の 3 乗の値（12.3 × 1024³・5 × 1024³）に直した。1e9 に戻すと 2 本落ちることを確かめた
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）

## R24. The `mediaStorage.sourceName` map has only `c01-photo` and `c01-video`. `/media/storage` returns all four original sources, so screenshots and other images show their raw IDs on screen. Fix: add `c01-screenshot` and `c01-image` labels.
- 成果物: web/src/messages.ts:810
- 根拠: The status page's 'ソースごとの原本' section shows 'c01-screenshot: 記録 3 件 …' instead of a Japanese name.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D10 — `mediaStorage.sourceName` に `c01-screenshot`（スクリーンショット）と `c01-image`（カメラ以外の画像）を足した（サーバの `ORIGINAL_SOURCES` の 4 つ）。vitest `原本を持つ 4 つのソースはどれも日本語の名前で出る`
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）

## R25. `largeVideos` goes up whenever `queueOriginal` returns true. That includes the 'nothing changed / nothing queued' branches, which return true without queuing a row. So `onLargeVideoQueued` (`pollLocal`) can fire for a scan that queued nothing. Fix: count only when a row was actually queued (`request != null` or a re-pointed existing row).
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/MediaScanner.kt:240
- 根拠: A rescan sees an oversize video whose decision sends nothing (`request == null`, no `consumed`). `largeVideos` becomes 1 and `pollLocal` re-evaluates and redraws the notification for no reason.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D16 — 走査が `largeVideos` を数えるのは新しく行を足したとき（`request != null`）だけにした（付け替えだけ・何も変わらない項目は前の走査で数えた行）。試験 `Ch30VideoOriginalTest.a_renumbered_large_video_does_not_trigger_the_local_count_again`（番号が振り直された 1 GiB 超えの動画の走査では契機を呼ばない）。`request != null` を外すと落ちることを確かめた
- 判定: ADDRESSED（re-review 1 @5a4f4399efcfd70dd94288a207fa0a2657fe2df7）
- 判定: ADDRESSED（re-review 3 @057f46fb5f7412ca18d02108a3bbf946a4cc0f72）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）

## final review（62c1ce6..8043d34）

見た: superpowers:requesting-code-review の code-reviewer（whole-branch。review package `.superpowers/sdd/tasks/review-62c1ce652..8043d34e3.diff`）。R1〜R25 の処置は最終のコードで効いていると確かめた（誤りなし）。Task の ⚠️ のうち残るのは、記録を送っていない動画の流し込み（task-7。409 から 7 日後の `record_missing` で閉じると読めるが試験が無い）と `GET /media/storage` の応答時間の実測（task-5。D11 の反転条件）。重さは reviewer の判定（Important / Minor）を写した。

## R26. 原本の置き場を移す手順（`docs/storage.md`）が ACL を閉じないので、移した私的な原本がほかの利用者から読める
- 成果物: docs/storage.md:47-56
- 根拠: 手順は `robocopy … /COPY:DAT`（ACL を写さない）と `icacls "E:\ashiato-media" /grant "<サービスのアカウント>:(OI)(CI)M" /T` だけで、移した原本は `E:\` の根の継承 ACL（新しい NTFS の根は多くの場合 Authenticated Users に変更・Users に読み取り）を受け継ぐ。既定の置き場 `C:\ProgramData\ashiato` はインストーラが `/inheritance:r` で閉じている（`crates/installer/src/lib.rs`）ので、移すと保護が落ちる。CH30 で動画が入り移す手順が現実的になり、画面もレベルが `ok` でないときにこの文書を案内する（`web/src/MediaStoragePanel.tsx` の `storage-procedure`）。task-11 F1 の持ち越し（final: Important）
- kind: technical
- 提案: `icacls "E:\ashiato-media" /inheritance:r /grant:r *S-1-5-32-544:(OI)(CI)F *S-1-5-18:(OI)(CI)F "<サービスのアカウント>:(OI)(CI)M" /T` の形にする（文書だけの直し）
- 処置: fixed D14 — `docs/storage.md` の手順 4 を `icacls "E:\ashiato-media" /inheritance:r /grant:r *S-1-5-32-544:(OI)(CI)F *S-1-5-18:(OI)(CI)F "<サービスのアカウント>:(OI)(CI)M" /T` にした（受け継ぐ権限を外し、管理者・SYSTEM・サービスのアカウントだけに絞る。インストーラが既定の置き場を閉じるのと同じ形）。閉じたことを `icacls` の出力で確かめる 1 行も足した。文書だけの直し（tasks 11.1 の grep は `icacls` を含むまま）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）


## R27. 携帯で `markCounted` が `reportAccepted` より先に呼ばれ、間に数えると送れない動画の件数が少なく出て通知が鳴り直す
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt:1208-1209
- 根拠: `localUnsavedVideos.markCounted(...)` の後に `storagePoller.reportAccepted(...)`（`addUnread`）が走る。この間に `pollLocal` の `total()` が走ると n 本少なく出る。0 なら通知を黙って消して `sounded=0` に戻し、直後の `pollUnsaved` で同じ件数をもう一度鳴らす。task-14 F1 の持ち越し（final: Minor・安いので merge 前推奨）
- kind: technical
- 提案: 2 行の順を入れ替える（先に unread を足してから手元の数から外す）
- 処置: fixed D19 — `StoragePoller.reportAccepted(n, moveFromLocal)` にし、unread に足すことと手元の数えから外すこと（`markCounted`）を、件数を数える仕事と同じ単一の糸の預け先の 1 つの仕事の中で続けて行う（どちらの順でも片方だけ済んだ途中を `total()` が見ない。入れ替えるだけだと間に数えて n 本多く出て鳴る）。`LocationService` は `markCounted` を渡す。試験 `Ch30UnsavedVideoNoticeTest.受け取られた報告を手元の数えから外すのは、unread に足すのと同じ預け先の仕事の中で続けて行う`（溜める預け先で、呼び手の側では両方とも変わらず、外すときには unread に足してあることを見る）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）


## R28. 画面の「断った原本 N 件」は、HEAD・試し直しも含む起動以来の要求の回数を「{since} から」の件数として出している
- 成果物: web/src/messages.ts:792
- 根拠: `StorageLow.refused` は起動してからの要求の回数で、HEAD と 1 時間ごとの試し直しも数える（R13 の却下の理由）。spec の語は「断った回数」。2 回目に断り始めたときも前の回の数を含むので、「{since} から … N 件」は事実と違う。R13 の却下と文言が整合していない（final: Minor・安いので merge 前推奨）
- kind: technical
- 提案: 文言を「断った回数 N 回」にし、`since` に結び付けない（または断り始めで数を 0 に戻す）
- 処置: fixed D5 — サーバは断り始めるたびに断った回数を 0 から数え直す（spec の「断り始めた時刻と、それから断った回数」どおり。戻った後も次に断り始めるまで読める Scenario はそのまま）。画面の文言を「断った回数 N 回。受け取り済みかの問い合わせと送り直しも数えます」にし、原本の本数とは言わない（`docs/storage.md` の表も同じ）。e2e の期待を「断った回数 7 回」に。試験 `ch30_floor_refusing_again_counts_from_the_new_start`（数え直しを外すと落ちる）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）


## R29. 空きが「下限」と「下限 + 動画 1 本」の間で断っている間も HEAD が通り、携帯が 1 GiB の動画を読んでは PUT で断られるのを繰り返す
- 成果物: crates/server/src/media.rs:966（`head_original` → `has_room_for(0, …)`）
- 根拠: 1 GiB の動画を断った後、`refused_need` で断っている状態は続くが、HEAD は大きさ 0 で確かめるので通り 404（未受信）を返す。携帯は動画を 2 回読み（ハッシュと送信）、PUT を始めて 503 か接続断になる。行ごとの間隔（最大 1 時間）で繰り返し、新しい動画ならモバイル通信でも始まる。spec の「端末は原本を読まずに送り待ちを残す」の意図から外れる。流れるバイト数は未確認（final: Minor。spec の意図に関わる）
- kind: technical
- 提案: 携帯が HEAD に大きさを付けてサーバが `has_room_for(size)` で確かめる、または PUT の 503 `storage_low` の後は断っている間その動画の行を飛ばす。別 change に送るなら理由を処置に書く
- 処置: fixed D5 — `HEAD /media/originals/{sha}` が `?size_bytes=<n>` を受け、空きからそれを引いた残りで確かめる（`has_room_to_ask`。本文は来ないので使い回す空きからは引かない。無ければ 0 で前の収集アプリのまま）。携帯の `OriginalExchange.headStep` は一覧の大きさを付けて問い合わせる（`OriginalTransport.head(sha, version, size)`、`HttpOriginalTransport` が `&size_bytes=` を付ける）。入らない動画は `HEAD` の 503 で止まり、ファイルを読まない（今の Scenario「空き不足で問い合わせを断られると、端末は原本を読まずに送り待ちを残す」の道）。入る写真は断っている間も通る。`docs/collector-contract.md`・openapi・design D5 に書いた。試験 `ch30_floor_head_with_size_refuses_a_video_that_does_not_fit`・`ch30_floor_head_with_size_does_not_reserve_space`（大きさを使わない・予約するに壊すとそれぞれ落ちる）・`Ch30VideoOriginalTest.the_question_carries_the_listed_size_of_the_body`・`HttpTransportTest.原本の問い合わせは本文の大きさを付けて HEAD する`
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）


## R30. バックアップの設定だけの誤りで、原本のドライブの監視が丸ごと止まる（`drives: []`・`ok`）
- 成果物: crates/server/src/storage_watch.rs（`config`）
- 根拠: `ASHIATO_BACKUP_DIR` が相対の場所であるなどで `BackupConfig::from_values` が `Err` になると `history_file` が決まらず `None` になり、`GET /media/storage` は `drives: []`・`ok` を返す。携帯の事前の知らせが黙って効かず、ログの文言（「状態の置き場が決まらない」）も原因と違う。下限の守り（`media.rs`）は別に動くのでデータは失わない。task-4 F4 の持ち越し（final: Minor）
- kind: technical
- 提案: 状態の置き場をバックアップの設定の成否から切り離して決める（少なくとも原本のドライブは測る）、ログに実際の原因を出す
- 処置: fixed D7 — 状態の置き場の決め方を `backup::run::state_root` に切り出し、`storage_watch::from_settings`（`run_inner` が呼ぶ）は記録のファイルをそれだけで決める。バックアップの設定を読めないときは、バックアップの置き場を測らないだけで原本の置き場のドライブは測り、ログ `storage_watch_partial`（「バックアップの設定を読めないので…」）に実際の原因を出す（誤りの本文は接続先を含み得るので出さない。`backup::start` と同じ）。状態の置き場が決まらない・相対のときだけ測らない。design D7 に書いた。試験 `ch30_wiring_a_bad_backup_setting_still_watches_the_media_drive`（バックアップの設定の誤りで None に戻すと落ちる）・`…_from_settings_matches_the_backup_place_when_it_reads`・`…_a_relative_state_place_does_not_watch`
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）


## R31. 縦串が開発者の本物の状態の置き場（空きの記録）に書く
- 成果物: tools/smoke.d/202612061200_ch30-video-originals.sh:44-45 / tools/smoke.sh
- 根拠: `tools/smoke.sh` は `ASHIATO_STATE_DIR` を設定しないので、縦串のサーバは `~/.local/share/ashiato/storage/free-history-dev.json`（または `LOCALAPPDATA` / `XDG_DATA_HOME`）に書く。同じ機械の開発版のサーバと記録を共有し、試験の隔離から外れる（final: Minor）
- kind: technical
- 提案: CH30 の縦串（`smoke.d` の自分のファイル）か起動の箇所で `ASHIATO_STATE_DIR` を一時の場所に向ける（共有の台本の末尾に書き足さない）
- 処置: fixed 11.1 — `tools/smoke.sh` の起動の前の置き場の設定（`ASHIATO_MEDIA_DIR` の隣。末尾への書き足しでも節の見出しでもない）で `ASHIATO_STATE_DIR="$ARCHIVE_ROOT/state"` を export し、縦串のサーバの状態の置き場を一時の場所（cleanup が消す）に向けた。CH30 の縦串の節は `ASHIATO_STATE_DIR` を必須にし、`$ARCHIVE_ROOT` の下であることを確かめる（開発者の置き場へ戻ると落ちる）。`tools/check-shared-appends.sh` は「共有の本体 OK」
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）


## R32. 画面の応答の形の検査が `drives` と `sources` しか見ず、`refusing` か `too_large_videos` が欠けた応答でパネルが TypeError で App ごと落ちる
- 成果物: web/src/App.tsx:112
- 根拠: 今のサーバは常に返すので、版がずれたときだけ起きる。task-10 F1 の持ち越し（final: Minor）
- kind: technical
- 提案: 形の検査に `refusing` と `too_large_videos` を足す
- 処置: fixed D10 — `App.tsx` の形の検査に `refusing`（null かオブジェクト）と `too_large_videos`（`count` が数・`items` が配列）を足した。e2e `応答に refusing が無ければ…`・`応答に too_large_videos が無ければ…`（読み出せなかったと出て、格子は出て、ページの例外が無い）
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）


## R33. 画面の文言が spec の Scenario と一字一句は合っていない（「消えた」／「端末から消えた」、単位「本」／「件」）
- 成果物: web/src/messages.ts / openspec/changes/ch30-store-video-originals/specs/**/spec.md
- 根拠: `vanished` の文言が「消えた」で spec は「端末から消えた」。送れない動画の単位が「本」で spec は「件」。e2e は部分一致なので試験に捕まらない。task-10 F2/F3 の持ち越し（final: Minor）
- kind: technical
- 提案: 文言を spec に合わせる（spec を直すなら処置にその理由）
- 処置: fixed D10 — 文言を spec に合わせた: 欠けの理由 `vanished` を「端末から消えた」、送れない動画の見出しの単位を「件」。e2e の期待（「端末から消えた 3 件」「1 GiB を超えて送れない動画 2 件」）と vitest（`missingReasonLabel("vanished")`）を直した
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）


## R34. 細かい持ち越し（縦串の印の付け先・固定名の一時ファイル・空きの記録の刈り込み・Mutex の下の同期の測り・古いコメントと見出し）
- 成果物: tools/smoke.d/202612061200_ch30-video-originals.sh:28 / crates/server/src/storage_watch.rs（`record`）/ crates/server/src/media.rs（`free_now`・`has_room` の `_drive_bytes`）/ tools/release/backup-install.sh:707 / docs/collector-contract.md:596 / collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationService.kt（`newOutageExecutor` の KDoc）
- 根拠: (a) 縦串の 2 つ目の `# Scenario: 動画を撮ると、原本が D-02 に入る` が `GET /media/storage` の節に付いていて、その節はこの Scenario を確かめていない。`/tmp/smoke.storage.body` が固定名（task-11 F2/F3）。(b) 60 日の刈り込みがその回に測ったドライブにしか効かず、監視から外れたドライブの行が残り続ける（task-4 F3）。(c) 非同期のハンドラの中で std の Mutex を握ったまま同期の `measure_drive` を呼ぶ（60 秒の使い回しで頻度は低い。task-2 F5）。(d) `has_room` の使わない `_drive_bytes` 引数・`backup-install.sh:707` の古い「10 %」のコメント（task-3 F1/F2）・`forecast_inputs` の `user_id` での絞り（task-5 F1）・`collector-contract.md:596` の見出しが「写真の原本の受け口」のまま（task-11 F5）・`newOutageExecutor` の KDoc が宙に浮いている（task-14 F2）（final: Minor。持ち越し可）
- kind: technical
- 提案: (a) 印を確かめている節へ移し、一時ファイルを `mktemp` に。(b) 刈り込みを全行に。(c) 測りを `spawn_blocking` に出すか錠の外で。(d) それぞれ消す・直す
- 処置: fixed D5 — (a) 縦串の 2 つ目の印を外し（その節は口の形と場所を出さないことだけを見る。印なしと書いた）、本文の置き場を `$ARCHIVE_ROOT/smoke.storage.body`（mktemp の下・cleanup が消す）にした。(b) `storage_watch::record` の 60 日の刈り込みを全部のドライブに効かせ、空になったドライブを消す（試験 `ch30_watch_prunes_drives_that_are_no_longer_watched`。そのドライブだけに戻すと落ちる。design D7）。(c) `FloorGuard` の空きの測り（`free_now`）を錠の外に出した（使い回せなければ錠を放して測り、握り直して記録。間に誰かが測っていればその値）。試験 `ch30_floor_measures_the_drive_outside_the_lock`（測りの中で錠を握っていないこと）。(d) `backup::plan::has_room` の使わない `_drive_bytes` を消し、同じ中身になった大小のドライブの試験を 1 つに。`backup-install.sh` の「10 %」のコメントを 20 GiB に。`forecast_inputs` の `user_id` の絞りは、利用者が本人 1 人で本番は全件と同じこと・絞らないと DB を共有する並列の試験が揺れることを doc に書いた（絞りは残す）。`collector-contract.md` の見出しを「画像と動画の原本の受け口」に（`media.rs` の冒頭も）。`newOutageExecutor` の KDoc を本体の上へ移した
- 判定: ADDRESSED（re-review 2 @1e477d8ccdd61c827100379acc1fe2bc37f15705）

## final review（62c1ce6..770f985）

見た: superpowers:requesting-code-review の code-reviewer（whole-branch の 2 回目。review package `.superpowers/sdd/tasks/review-62c1ce652..770f98542.diff`。settle の直し 8043d34..770f985 は全部読んだ）。R1〜R34 の処置は最終のコードで効いていると確かめた（R26〜R34 は差分を読んで確かめた。取り違えも、直しで入った退行も無い）。Critical / Important は無し（reviewer の判定: merge してよい）。残りは Minor の 3 件。`StoragePoller.reportAccepted` で手元の件数が一時的に n 本多く出る窓は、直す前からある性質（`review/spec.md` R26 で受け入れた設計）で、直しで広がったのは並ぶ分だけなので、指摘にしない。

## R35. design D10 の見出しと本文が「最新の書庫の欄の下」のままで、実装（格子の後ろ）と食い違っている
- 成果物: openspec/changes/ch30-store-video-originals/design.md:153
- 根拠: `web/src/App.tsx:203-209` はパネルを格子の後ろに置いている（コメントに「D10 の置き場の仮を、予算の正典が上書きする」とある）。理由は task-10 の ledger の `Ruling:`（`.superpowers/sdd/ch30-task-10/progress.md:1`。one-scroll / archive-one-scroll の予算）にあり、PR 本文には写る。けれども design は直していないので、正典にしたときに design と画面が食い違う（final: Minor・安いので merge 前推奨）
- kind: technical
- 提案: D10 の見出しと本文を「格子の後ろ」にし、one-scroll の予算が理由であることを一文書く
- 処置: fixed D10 仮 — 見出しと本文を「ソースごとの格子の後ろ」にし、one-scroll / archive-one-scroll の予算が理由で仮が譲ったことを書いた。task-10 の Ruling と合わせた
- 判定: ADDRESSED（re-review 3 @057f46fb5f7412ca18d02108a3bbf946a4cc0f72）

## R36. 一度きりの流し込みで足した動画が、記録の届く前に 409 を受け続けて 7 日で `record_missing` の欠けになる経路に試験が無い
- 成果物: collector-android/app/src/main/kotlin/dev/ashiato/collector/MediaScanner.kt:413（`backfillRow`）/ collector-android/app/src/main/kotlin/dev/ashiato/collector/OriginalUploader.kt
- 根拠: `backfillRow` は `ORIGINAL_READY`・`recordId = ""` の行を作るので、新しく撮った動画のような記録の受理を待つ段（`ORIGINAL_AWAITING_RECORD`）を通らない。記録がまだ送り待ちにあれば PUT は 409 になり、それが 7 日続くと欠けになる。409 が続くのはサーバに届いている間だけで、その間は記録の送り待ちも流れるので、実害は小さいと読める。ただし、この経路を固定する試験が無い。task-7 の ⚠️ の持ち越し（1 回目の final でも残りとして名指しした）（final: Minor）
- kind: technical
- 提案: 流し込んだ行が 409 から 7 日後に `record_missing` で閉じる（その前に記録が届けば送れる）ことを単体の試験で固定する。持ち越すなら、理由を処置に書く
- 処置: fixed D3 — `Ch30VideoBackfillTest` に 2 本: 流し込んだ動画が 409 を 7 日受け続けると `record_missing` の欠けで閉じる・7 日のうちに記録が届けば送れて欠けにしない。`backfillRow` に経路の KDoc。行を `awaiting_record` に壊すと 2 本とも落ちる
- 判定: ADDRESSED（re-review 3 @057f46fb5f7412ca18d02108a3bbf946a4cc0f72）
- 判定: ADDRESSED（re-review 4 @ac63bc9c85a770475932bfbbe7ffe420172720ab）

## R37. `GET /media/storage` の応答時間（D11 の反転条件）が実測されていない
- 成果物: crates/server/src/storage_watch.rs（`storage_get` / `forecast_inputs`）/ openspec/changes/ch30-store-video-originals/design.md（D11）
- 根拠: R21 の直しで、次の組の見込みは使い回すようになった。けれども `pg_database_size`・直近 30 日の `core.event` の結合・送れない動画の問い合わせ・ドライブの測りは、呼ぶたびに走る。携帯は位置の生存信号のたびにこの口を呼ぶ。D11 の反転条件（遅ければ別の口にする）を確かめた証跡がどこにも無い。task-5 の ⚠️ の持ち越し（final: Minor。コードを直す必要は無い）
- kind: technical
- 提案: 縦串（`tools/smoke.d/202612061200_ch30-video-originals.sh`）か確認バッチで 1 回測り、反転条件の値の内側に収まる証跡を残す。持ち越すなら、理由を処置に書く
- 処置: fixed D11 仮 — 1 年分の量の DB で測った: 携帯 48 ms・画面 199 ms、反転条件 1 秒の内側。試験 `ch30_storage_volume_answers_within_a_second`（`#[ignore]`）と D11 に実測を書いた
- 判定: ADDRESSED（re-review 3 @057f46fb5f7412ca18d02108a3bbf946a4cc0f72）
