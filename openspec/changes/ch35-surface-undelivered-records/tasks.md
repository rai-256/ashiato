# CH35 実装タスク — 記録が届かない状態を本人に知らせる（生存信号で隠さない）

読む順: `deep.md`（Q1〜Q6。第 1 回は推奨で書き、全問が推奨と同じ。Q6 は第 2 回）→ このファイル → `specs/collection-coverage/spec.md` → `specs/desktop-collection/spec.md` → `specs/device-collection/spec.md` → `design.md` → `premises.md` → `review/spec.md` → `docs/changes/CH35.md` → `docs/handoff/CH33.md` → `CLAUDE.md`。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `.env` の接続先が前提（`docs/testing.md`）。
件数つきの検証は、テストを走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。
Windows の実行時テスト（`tests/runtime_windows.rs`）は Windows でしか組まれない。検証は CI の `collector-windows-runtime`（windows-latest）か、手元の Windows（`docs/testing.md` §5）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust / Kotlin / TypeScript はコメント（`// Scenario: …`）、bash は `echo "== Scenario: …"`。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **新しく印を置く Scenario は 112 本**（collection-coverage の ADDED 36 本と MODIFIED に足した 18 本、desktop-collection 48 本、device-collection 10 本）。全部このファイルのどこかの Task が名指しする。
  MODIFIED の 3 つの Requirement（「途切れは最後に生きていた時刻から想定間隔の 3 倍で判定する」「途切れの判定は問い合わせの口から読める」「携帯と PC の収集アプリが途切れを OS の通知で知らせる」）に元からある 45 本の印は ST14 の試験が持っている。**名前を変えない・印を消さない**。
  `取得できる状態の生存信号があれば記録が無くても途切れにならない` は WHEN に「未送信の値を持たない」が足されただけで、ST14 の試験の材料（未送信の値を持たない生存信号）のままで成り立つ（review/spec.md R4）
  `途切れたソースの表示名と最後に生きていた時刻が返る` だけは THEN に理由 `stopped` が足されたので、その試験に理由の assert を足す（Task 4）
- **本人の決定（第 1 回は本人の答えが全問推奨と同じ。Q6 は第 2 回の本人の答え）**: Q1 PC に見張りを置き、画面にも帯を出す / Q2 最も古い未送信を積んでから 6 時間 / Q3 同じ一覧に理由を付けて返す / Q4 PC は自分の「送れていない」を外す・携帯は外さない（CH33 の後） / Q5 問いの範囲 / Q6（第 2 回）送らない印の付いた記録（携帯は送れない記録の台帳の記録）は最も古い未送信の時刻から外し、件数には数える（D16） / Q7（第 3 回）理由が「送れていない」から「止まっている」に変わったら、端末ごとにもう 1 回だけ音を鳴らす（D18）。
  依頼の本人の決定（2026-12-05）: 記録を失わない（指針）・止まったら本人に届く形で知らせる・携帯の未送信の知らせは CH33 が持つので重ねずに揃える
- **本人の決定の値は定数にして試験が名指しで固定する**（`docs/testing.md` §3）: PC の `UNSENT_NOTICE_AFTER = 6 時間`・見張りの `WATCH_ALIVE_WITHIN = 10 分`・`WATCH_UNREACHABLE_AFTER = 24 時間`・サーバの `ALERT_GAP_FACTOR = 3`（既存）
- **仮の決定**: D3〜D11（反転条件は design）。D2・D17 は別の席の否を受けて、本人の答え Q6 から仮でない決定にした（design の出所）
- **送信契約の版を上げない・生存信号の最上位の欄を足さない**（D3（仮））。未送信の値は生存信号の原文の中の鍵 `unsent_records` / `unsent_oldest_enqueued_at`（D2）。`tools/check-contract-version.sh` が変わらず通ること
- **移行は 1 対だけ**（`migrations/<YYYYMMDDHHMM>_heartbeat_unsent.sql` と `.down.sql`。名前は作成時刻）。`migrations/ORDER` の末尾へ 1 行
- **台帳 `core.outage_ledger` の表と、`judge_and_record` の錠・始まり・戻りの書き方を変えない**（D1）
- **壊してはいけないもの**（`docs/changes/CH35.md`）: ST14 の途切れの判定・通知・台帳（`st14_` の試験が全部通る）/ 設定直後の「送り先に届きません」と 401 の「サーバに断られています」（`st56_gate_` が通る）/ 契約待ちの通知（`st50_` が通る）/ 自動起動のスクリプト（`autostart` の既存の試験）/ 本文の上限の値と 413
- **記録の値（座標・題名・URL・アプリ名）をログにも通知にも出さない**（製造準備 A-2）。新しいログは `tools/check-log-private.sh` を通る書き方にする
- **縦串のシナリオは新しいファイル**（`tools/smoke.d/<YYYYMMDDHHMM>_ch35-unsent.sh`）に置き、`tools/smoke.sh` の本体に書き足さない
- **試験の名前の接頭辞は Task ごとに重ならない**: サーバ `ch35_hb_`（2）/ `ch35_judge_`・`ch35_inputs_`（3）/ `ch35_api_`（4）/ `ch35_log_`（5）、PC `ch35_pc_hb_`（6）/ `ch35_unsent_`（7）/ `ch35_notice_`（8）/ `ch35_watch_`（1・9）、携帯 `Ch35`（10）、画面 `ch35-outage-band`（11）
- **長いコマンドは `scripts/quiet-run`**（cargo test・gradle・e2e・smoke）。直している途中は接頭辞に絞って走らせ、通ったら Task 12 の全体を走らせる
- **CH33 のファイルを触らない**（`docs/ch33-upstream` の change）。携帯の未送信の保持と常駐の通知には触れない

## Task 1: 見張りの前提を本物の Windows で確かめる（premises.md の確かさ 1 の行）

`crates/collector-windows/src/watch_task.rs`（新規。タスクの命令を組む純粋な関数）と `tests/runtime_windows.rs`。design D8（仮）。**ほかの Task より先に終える**（結果で D8 の窓の出し方が変わる）。

- [x] 1.1 タスクの命令を組む純粋な関数を書く: `register_command(exe, channel) -> (program, args)` が `schtasks.exe /Create /F /SC HOURLY /TN ashiato-collector-watch[-dev] /TR "conhost.exe --headless \"<exe>\" watch"` を返し、`/RU`・`/RP`・`/RL` を含まない。`delete_command(channel)` も置く（確認バッチの手順書が使う）。
  試験（`watch_task.rs` の `#[cfg(test)]`。`ch35_watch_cmd_`）: 正式版と開発版の名前・命令の字面・資格情報の値や `ASHIATO_API_TOKEN` を含まないこと・`/RU` `/RL` を含まないこと。
  Scenario: `開発版の見張りのタスクは正式版と別の名前` / `見張りのタスクに資格情報が書かれない`（命令の字面の側。定義を読む側は 9.3）。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_watch_cmd_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_watch_cmd_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0（`-- --list` で 4 本以上）
- [x] 1.2 本物の Windows で前提を確かめる試験を `tests/runtime_windows.rs` に足す（`ch35_watch_probe_`）: 1.1 の命令の形で、`conhost.exe --headless` から一時フォルダにファイルを書く小さな命令を走らせるタスクを登録し、`schtasks /Run` で走らせて、ファイルが書かれること・走っている間にそのプロセスの木が見えるウィンドウ（`EnumWindows` で `IsWindowVisible`）を 1 つも作らないことを見て、タスクを消す。
  記録: 2026-12-09 の CI run 48192739160（head 7043e8c）の collector-windows-runtime で `ch35_watch_probe_headless_task_runs_without_a_visible_window ... ok`。ST54・ST56 の前例どおり CI の Windows の結果で閉じる（人間が gate_help で決めた）
  結果が「窓が出る」「`--headless` が使えない」なら、D8 の反転条件（窓を持たない 2 つ目の実行ファイル）に当たる。そのときは実装を止め、`escalated` として本人に返す（配る zip と更新の範囲が広がる）。
  検証: Windows で `bash -c 'cargo test -p ashiato-collector-windows --test runtime_windows ch35_watch_probe_ -- --test-threads=1 && test "$(cargo test -p ashiato-collector-windows --test runtime_windows ch35_watch_probe_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0（CI の Windows の job。`-- --list` で 1 本以上）

## Task 2: 生存信号の原文から未送信を読んで行に残す（サーバ）

`migrations/<YYYYMMDDHHMM>_heartbeat_unsent.sql`（新規）と `.down.sql`・`migrations/ORDER`・`crates/server/src/heartbeat.rs`・`lib.rs` の生存信号の格納。試験は `crates/server/src/ch35_heartbeat_tests.rs`（新規）。design D2・D3（仮）。

- [x] 2.1 移行を書く: `core.heartbeat` に `unsent_records integer NULL CHECK (unsent_records >= 0)` と `unsent_oldest_enqueued_at timestamptz NULL`。`.down.sql` は 2 列を落とす。書き換えを拒むトリガは変えない。
  `heartbeat.rs` に原文から 2 つの値を読む純粋な関数 `unsent_from_raw(&str) -> (Option<i32>, Option<DateTime<Utc>>)` を足し（D2 の規則: 件数と時刻を別々に読み、JSON でない・オブジェクトでない・負・型違い・時刻が読めない値だけを分からないにする。件数 0 → 時刻は無い）、格納の `INSERT` で 2 列に入れる。冪等キーと受け口の欄（`HeartbeatRequest`）は変えない。
  Scenario: `原文に載った未送信の件数と時刻が生存信号の行に残る` / `未送信を持たない原文の生存信号は「分からない」で残る` / `読めない未送信の値でも生存信号は断られない` / `JSON でない原文の生存信号も断られない` / `未送信が 0 件なら最も古い時刻は無い` / `未送信の値を最上位の欄に置いた生存信号は断られる` / `件数が読めて時刻が読めなければ件数だけが残る` / `原文の未送信だけが違う 2 件の生存信号は 2 行になる`。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_hb_ && test "$(cargo test -p ashiato-server ch35_hb_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` rc=0（`-- --list` で 8 本以上） / `tools/check-migrations.sh` rc=0 / `scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0 / `tools/check-contract-version.sh` rc=0

- [x] 2.2 全記録の書き出しの生存信号に 2 列を足す: `crates/server/src/export.rs` の `HEARTBEAT_COLUMNS` に `unsent_records`・`unsent_oldest_enqueued_at` を説明つきで足す（足さないと分類の無い列として書き出しが止まる。review/spec.md R5。前例は ST51 の `collector_version`）。試験は `crates/server/src/ch35_heartbeat_tests.rs`（`ch35_export_`）。
  Scenario: `書き出しの生存信号は未送信の 2 つの列を説明つきで持つ`。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_export_ && test "$(cargo test -p ashiato-server ch35_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0（`-- --list` で 1 本以上） / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server export_view_columns_ && test "$(cargo test -p ashiato-server export_view_columns_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0（`export_view_columns_` が `-- --list` で 2 本以上）

## Task 3: 送れていないソースの判定（サーバ）

`crates/server/src/outage.rs`（`SourceInput`・`Outage`・`judge`）と `outage_store.rs`（`inputs` の SQL）。試験は `outage.rs` の `#[cfg(test)]`（`ch35_judge_`）と `crates/server/src/ch35_outage_tests.rs`（新規。`ch35_inputs_`）。design D1・D4（仮）・D5（仮）。

- [x] 3.1 `SourceInput.latest_unsent_oldest_at` と `Outage.reason`（`Stopped` / `NotSending`）を足し、`judge` を D1 のとおりに直す（止まっているが先・対象外は除く・書庫とサーバのソースには当てない・積んだ時刻が発信時刻より後なら発信時刻）。純粋な試験で境界を固定する。
  Scenario: `生存信号が新しくても記録が 18 時間を超えて送れていなければ途切れになる` / `最も古い未送信が 18 時間ちょうどでは途切れにならない` / `未送信が空なら生存信号だけで生きているとする` / `件数があって時刻の無い生存信号は今までどおりに判定する` / `積んだ時刻が発信時刻より後なら発信時刻で数える` / `止まっていて送れてもいないソースの理由は stopped` / `対象外のソースは送れていなくても途切れにならない`。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_judge_ && test "$(cargo test -p ashiato-server ch35_judge_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` rc=0（`-- --list` で 7 本以上）
- [x] 3.2 `inputs` の SQL に、ソースごとの発信時刻が最も新しい生存信号（いまより後の発信時刻は受け取った時刻で並べる）の `unsent_oldest_enqueued_at`（発信時刻で上を切る）を 1 列足す。DB を使う試験で、取れない状態の生存信号の値も使うこと・最新の 1 件だけを使うことを固定する。
  Scenario: `判定に使うのは最も新しい生存信号の未送信` / `取れない状態の生存信号の未送信も判定に使う` / `発信時刻がいまより後の生存信号は受け取った時刻で並べる`。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_inputs_ && test "$(cargo test -p ashiato-server ch35_inputs_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0（`-- --list` で 3 本以上）
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_inputs_'` rc=0
- [x] 3.3 ST14 の判定と材料の試験が変わらず通る（`st14_judge_`・`st14_inputs_`）。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_judge_ && test "$(cargo test -p ashiato-server st14_judge_ -- --list 2>/dev/null | grep -c ": test$")" -ge 24'` rc=0（`-- --list` で 24 本以上） / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_inputs_ && test "$(cargo test -p ashiato-server st14_inputs_ -- --list 2>/dev/null | grep -c ": test$")" -ge 24'` rc=0（`-- --list` で 24 本以上）

## Task 4: `GET /outages` の理由の欄と、組で確かめる材料（サーバ）

`lib.rs` の `OutageItem`・OpenAPI（`docs/openapi.json`）・`crates/server/tests/fixtures/outages/`（新規）。試験は `crates/server/src/ch35_outage_api_tests.rs`（新規。`ch35_api_`）と既存の `outage_api_tests.rs`。design D5（仮）・D15。

- [x] 4.1 `OutageItem.reason`（`"stopped" | "not_sending"`。必須）を足し、`not_sending` の 1 件の `last_alive_at` に最も古い未送信の時刻を入れる。`tools/check-openapi.sh` の生成物を更新する。
  既存の試験 `途切れたソースの表示名と最後に生きていた時刻が返る`（`outage_api_tests.rs`）に理由 `stopped` の assert を足す（印の名前は変えない）。
  Scenario: `送れていないソースは理由 not_sending と最も古い未送信の時刻で返る` / `理由の欄を足しても応答に記録の中身が含まれない` / `送れていない状態から止まっても同じ識別子が返る` / `送れるようになると戻りが台帳に残る` / `送れていないで始まった途切れの台帳の行は最も古い未送信の時刻を持つ`。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_api_ && test "$(cargo test -p ashiato-server ch35_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` rc=0（`-- --list` で 5 本以上） / `./tools/check-openapi.sh` rc=0
- [x] 4.2 組で確かめる材料を作る（D15）: 3 つの状態（PC のウィンドウの生存信号が古い未送信を持つ・PC の記録も生存信号も 18 時間を超えて来ない・携帯の位置の生存信号が古い未送信を持つ）で、携帯と PC の端末識別子を添えて問い合わせた応答を、`crates/server/tests/fixtures/outages/ch35-pc-not-sending.json`・`ch35-pc-stopped.json`・`ch35-phone-not-sending.json` に置き、サーバの試験（`ch35_api_fixture_`）が実際の応答と材料の形（鍵・理由・表示名。識別子と時刻は除く）が一致することを比べる。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_api_fixture_ && test "$(cargo test -p ashiato-server ch35_api_fixture_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0（`-- --list` で 3 本以上）
- [x] 4.3 ST14 の口と台帳の試験が変わらず通る。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_api_ && test "$(cargo test -p ashiato-server st14_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11'` rc=0（`-- --list` で 11 本以上） / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_ledger_ && test "$(cargo test -p ashiato-server st14_ledger_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` rc=0（`-- --list` で 9 本以上）

## Task 5: サーバのログ 2 つ

`crates/server/src/ingest_tally.rs`（新規）・`lib.rs`（受け口の件数・router の middleware・起動の仕事）。試験は `crates/server/src/ch35_log_tests.rs`（新規。`ch35_log_`）。design D10（仮）。

- [x] 5.1 件数の箱と 1 時間ごとの仕事を足す（`tokio::time::interval`。試験は `tokio::time::pause` で時刻を進める。`tools/check-scheduled-clock.sh` が通る書き方）。受け口（記録・生存信号・破棄の報告）が受け付けた件数を足す。行は `kind="ingest_hourly"` と 4 つの件数だけ。
  Scenario: `要求が無い 1 時間も件数の行が書かれる` / `受け付けた件数が 1 時間の行に出る`。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_log_hourly_ && test "$(cargo test -p ashiato-server ch35_log_hourly_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0（`-- --list` で 2 本以上） / `tools/check-scheduled-clock.sh` rc=0 / `tools/check-log-private.sh` rc=0
- [x] 5.2 413 を書く middleware を足す（`MatchedPath` と `Content-Length` だけ）。上限の値と答えが変わらないことも見る。原本の口の上限（1 GiB）は既存の `st09_up_put_` の試験（`st09_up_put_over_one_gib_is_too_large`・`st09_up_put_three_mb_body_passes_the_default_two_mb_limit`）が変わらず通ることで固定する（review/spec.md R18）。
  Scenario: `本文の上限で断った要求が経路と大きさで残る` / `本文の上限で断った要求のログに本文も資格情報も含まれない` / `本文の上限を超えた記録の要求は今までどおり 413 で断られる`。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch35_log_body_ && test "$(cargo test -p ashiato-server ch35_log_body_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0（`-- --list` で 3 本以上） / `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st09_up_put_ && test "$(cargo test -p ashiato-server st09_up_put_ -- --list 2>/dev/null | grep -c ": test$")" -ge 24'` rc=0（`-- --list` で 24 本以上） / `tools/check-log-private.sh` rc=0

## Task 6: PC の生存信号に未送信を載せる

`crates/collector-windows/src/outbox.rs`（`oldest_enqueued`）・`heartbeat.rs`（`signal` の原文）・`runtime.rs`（`maybe_beat` が値を渡す）。試験は各モジュールの `#[cfg(test)]`（`ch35_pc_hb_`）。design D2・D7（仮）・D16・D17。

- [x] 6.1 `Outbox::oldest_enqueued(source, withheld)` を足し（件数と、控えのある行のうち `withheld` に無いものの最も古い積んだ時刻。控えがいまより後ならいま。`withheld` の行も件数に数える）、`withheld` を送る係の送らない印と外す記録の覚え `withheld.json` の和にして渡し（D17。覚えは送る周期の最後で（覚え ∩ 未送信）∪ いまの印に更新し、通知を出せたかに依らず書く。読めない・書けなければ印だけ・メモリだけでログ `withheld_state_unwritable`）、`heartbeat::signal` が原文に `unsent_records` と `unsent_oldest_enqueued_at`（控えが無ければ置かない）を載せる。既存の試験 `heartbeat_raw_has_no_private_content` の鍵の一覧を直す。
  Scenario: `PC の生存信号の原文にソースごとの未送信が載る` / `控えの無い行しか無ければ件数だけを載せる` / `PC の生存信号の最上位の欄は変わらない` / `積んだ時刻がいまより後の行は生存信号にいまの時刻で載る` / `送らない印の付いた記録は PC の生存信号の時刻に入らず件数に入る` / `送らない印の付いた記録だけなら PC の生存信号は件数だけを載せる` / `起動し直した後も、通知を出せなかった送らない印の記録は PC の生存信号の時刻に入らない`。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_pc_hb_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_pc_hb_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` rc=0（`-- --list` で 7 本以上） / `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib heartbeat && test "$(cargo test -p ashiato-collector-windows --lib heartbeat -- --list 2>/dev/null | grep -c ": test$")" -ge 29'` rc=0（`-- --list` で 29 本以上）

## Task 7: PC の送れない通知（札 `unsent`）

`crates/collector-windows/src/unsent_notice.rs`（新規。純粋な `decide` と覚えの読み書き）・`runtime.rs`（送る周期の最後で決める・直近の失敗の答えを覚える）・`toast.rs`（札 `unsent`）・`sender.rs`（失敗の答えの種類を返す）。試験は `unsent_notice.rs` と `runtime.rs` の `#[cfg(test)]`（`ch35_unsent_`。偽の送り先は既存の `st56_runtime` の試験の土台と同じ形）。design D6（仮）・D7（仮）・D11（仮）・D16・D17。

- [x] 7.1 `decide` と覚えを書き、D6 の表を純粋な試験で固定する（`UNSENT_NOTICE_AFTER` を名指し）。
  Scenario: `送れない状態が続くと 24 時間ごとに出し直す` / `送れると通知が黙って消える` / `送り先の確認待ちの間は送れない通知を出さない` / `契約の版で手元に残している間は送れない通知を出さない` / `401 で断られている間は送れない通知を出さない` / `出し直しの数えは再起動をまたいで続く` / `送れない通知に記録の中身が載らない`。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_unsent_decide_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_unsent_decide_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` rc=0（`-- --list` で 7 本以上）
- [x] 7.2 送る周期に組み込み、偽の送り先で通しで確かめる（記録の送信に 413・生存信号に 200 を返す送り先、接続を拒む送り先、400 を返す送り先、200 件だけ受け付ける送り先）。最も古い未送信は 6.1 と同じ `oldest_enqueued`（送らない印と外す記録の覚えを外す）で決め、送らない印の付いた記録 1 件だけを送り直した要求の答えを理由に使わず「試した」にも数えない（D6（仮）・D17）。
  Scenario: `413 が続き生存信号は届く送り先で、6 時間を超えると通知が 1 回出る` / `届かない送り先では理由が「サーバに届きません」になる` / `1 件ごとに断られ続けると理由が「サーバに断られています」になる` / `1 束だけ通っても先頭が詰まったままなら数えを戻さない` / `積んだ時刻の控えの無い行は古さに数えない` / `起こした直後は送りを試してから数える` / `送り先の確認待ちに入ると出ていた送れない通知が消える` / `積んだ時刻がいまより後の行はいまの時刻として数える` / `送らない印の付いた記録だけが古くても、送れない通知は出ない` / `送らない印の付いた記録があっても、ほかの記録が送れなければ送れない通知が出る` / `起動し直した後も、大きすぎて送れないと知らせた記録は古さに数えない` / `送らない印の付いた記録だけを送り直した答えは、送れない通知の理由にならない` / `長く眠った後に印の記録だけを送り直しても、送りを試したことにしない`。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_unsent_runtime_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_unsent_runtime_ -- --list 2>/dev/null | grep -c ": test$")" -ge 13'` rc=0（`-- --list` で 13 本以上）
- [x] 7.3 既にある通知が変わらない（設定直後の「届かない」・401・送り先の確認待ち・契約待ち）。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib st56_gate_ && test "$(cargo test -p ashiato-collector-windows --lib st56_gate_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` rc=0（`-- --list` で 16 本以上） / `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib st50_ && test "$(cargo test -p ashiato-collector-windows --lib st50_ -- --list 2>/dev/null | grep -c ": test$")" -ge 36'` rc=0（`-- --list` で 36 本以上）

## Task 8: PC の途切れの通知の理由の文面と、自分のソースの除外

`crates/collector-windows/src/outage_notice.rs`（`parse_reply`・`Outage`・`decide`・文面）。試験は `outage_notice.rs` の `#[cfg(test)]`（`ch35_notice_`。Task 4.2 の材料を `include_str!` で読む）。design D5（仮）・D11（仮）・D13・D18。

- [x] 8.1 応答の `reason` を読み（無ければ `stopped`）、文面を理由で分け、収集アプリの決め方の入口で自分のソース（`c02-window`・`c02-browser-history`）の `not_sending` を除く（除いた後が空なら「一覧が空」と同じ）。見張りの入口（Task 9）は除かない形で同じ `decide` を呼べるようにする。
  Scenario: `止まっている途切れは「途切れています」の文言で出る` / `PC は自分のソースの送れていない途切れを通知に出さない` / `PC は自分のソースの送れていない途切れだけなら通知を出さない` / `理由の欄の無い応答は止まっている途切れとして出る` / `送れていない携帯の途切れを PC が知らせる`（最後の 1 本は `ch35-phone-not-sending.json` を読む）。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_notice_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5'` rc=0（`-- --list` で 5 本以上） / `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib outage_ && test "$(cargo test -p ashiato-collector-windows --lib outage_ -- --list 2>/dev/null | grep -c ": test$")" -ge 20'` rc=0（`-- --list` で 20 本以上）
- [x] 8.2 覚え `NoticeState` に `seen_not_sending`（理由 `not_sending` を受けた途切れ）と `resounded`（`not_sending` → `stopped` の変わり目で鳴らした途切れ）を足し、`decide` を D18 の決め方にする（`sounded` に無いか、`stopped` で `seen_not_sending` にあり `resounded` に無い途切れがあれば音つき）。`decide` に除く前の一覧と除いた後の一覧の両方を渡し、覚えは除く前の一覧で保つ（収集アプリが外した自分のソースの覚えを消さない）。2 つの鍵の無い前の版の `outage-notice.json` は空の集合として読む。試験は収集アプリの入口（自分のソースの `not_sending` を除く関数を通す）で書き、`decide` を直に呼ぶだけの試験にしない。
  Scenario: `送れていないから止まっているに変わると音がもう 1 回鳴る` / `止まっているから送れていないに変わっても音は鳴らない` / `止まっているで始まった途切れも送れていないを挟んで止まっているに戻ると 1 回鳴る` / `止まっているで鳴らし直した後は理由が行き来しても鳴らない` / `起動し直した後も止まっているで鳴らした途切れでは鳴らない`（`NoticeStore` に書いて読み直す） / `理由を覚える前の版の覚えで鳴らした途切れは更新後に鳴らない`・`前の版で鳴らした送れていない途切れは止まっているに変わると鳴る`（`{"sounded":[…],"shown":true}` の JSON を読む） / `PC の自分のソースが送れていないから止まっているに変わると鳴る`。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_notice_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_notice_ -- --list 2>/dev/null | grep -c ": test$")" -ge 13'` rc=0（`-- --list` で 13 本以上。8.1 の 5 本と 8.2 の 8 本） / `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib outage_ && test "$(cargo test -p ashiato-collector-windows --lib outage_ -- --list 2>/dev/null | grep -c ": test$")" -ge 20'` rc=0（`-- --list` で 20 本以上）

## Task 9: PC の見張り（引数 `watch` と登録）

`crates/collector-windows/src/main.rs`（引数の振り分け）・`src/watch.rs`（新規。1 回の見張り）・`autostart.rs`（`install` と `rewrite_existing_for_setup` から登録）・`watch_task.rs`（Task 1）・`toast.rs`（札 `watch-unreachable`）。試験は `watch.rs` の `#[cfg(test)]`（`ch35_watch_run_`）と `tests/runtime_windows.rs`（`ch35_watch_win_`）。design D8（仮）・D13・D18。

- [x] 9.1 1 回の見張りを書く（印のファイルの時刻で動いているかを見る・設定が無い／送り先の確認待ちなら何もしない・`HttpOutageQuery` で 1 回問い合わせ・除かない `decide`・同じ `outage-notice.json`・`watch-state.json` で 24 時間届かないを数え、収集アプリが動いているのを見たら数えを消す・記録を送らない）。問い合わせと通知を差し替えられる形にして Linux で試験する。
  Scenario: `収集アプリが動いていれば見張りは問い合わせない` / `収集アプリが止まっていれば見張りが途切れを知らせる` / `見張りは自分のソースの送れていない途切れも知らせる` / `見張りが鳴らした途切れで収集アプリは鳴り直さない` / `見張りはサーバに 24 時間届かないと 1 回知らせる` / `見張りは記録を送らない` / `設定の無い PC では見張りは何もしない` / `印のファイルが 10 分以内なら動いているとする` / `届くようになると見張りの届かない通知は消える` / `送り先の確認待ちの PC では見張りは何もしない` / `収集アプリが動いていた間を挟むと届かない数えは数え直す` / `見張りは送れていないから止まっているに変わった途切れでもう 1 回鳴らす` / `収集アプリが外した後も見張りは鳴らした自分のソースの途切れで鳴り直さない`（最後の 1 本は見張りの入口と収集アプリの入口を同じ `outage-notice.json` で交互に通す）。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_watch_run_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_watch_run_ -- --list 2>/dev/null | grep -c ": test$")" -ge 13'` rc=0（`-- --list` で 13 本以上）
- [x] 9.2 `install` と `rewrite_existing_for_setup` からタスクを登録する（失敗しても続け、`kind="watch_register_failed"` と終了コードだけを出す）。登録を差し替えられる形にして、Linux で「スクリプトがあるときだけ登録を呼ぶ」「失敗してもスクリプトは書かれる」を試験する。
  Scenario: `見張りのタスクを登録できなくても自動起動は仕込まれる`。
  検証: `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib ch35_watch_install_ && test "$(cargo test -p ashiato-collector-windows --lib ch35_watch_install_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0（`-- --list` で 2 本以上）
- [x] 9.3 本物の Windows で通しを確かめる（`tests/runtime_windows.rs` の `ch35_watch_win_`）: `--install-autostart` で見張りのタスクが登録され、登録したタスクを `schtasks /Run` で走らせた見張りが自動起動のスクリプトと同じ置き場と端末識別子を使う／実行ファイルを移して `setup` を保存するとタスクが 1 つだけで移した先を指す／開発版と正式版で 2 つのタスク／見張りのプロセスが見えるウィンドウを作らない／タスクの定義（`schtasks /Query /XML`）に資格情報の値が無い／印のファイルを古くして、途切れを返す試験のサーバに対して、登録したタスクを `schtasks /Run` で走らせると（実行ファイルを試験から直接起こさない。タスクから通知が出ることが premises.md の前提 (1)）Windows の通知の履歴に 1 件ある。終わりにタスクを消す。
  記録: 2026-12-09 の CI run 48192739160（head 7043e8c）の collector-windows-runtime で `ch35_watch_win_` の 7 本が全部 ok。ST54・ST56 の前例どおり CI の Windows の結果で閉じる（人間が gate_help で決めた）
  Scenario: `自動起動を仕込むと見張りのタスクが登録される` / `見張りは自動起動のスクリプトと同じ置き場と端末識別子を使う` / `設定し直すと見張りのタスクが置き換わる` / `開発版の見張りのタスクは正式版と別の名前` / `見張りは窓を出さずに走る` / `見張りのタスクに資格情報が書かれない`。
  検証: Windows で `bash -c 'cargo test -p ashiato-collector-windows --test runtime_windows ch35_watch_win_ -- --test-threads=1 && test "$(cargo test -p ashiato-collector-windows --test runtime_windows ch35_watch_win_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0（CI の Windows の job。`-- --list` で 6 本以上）

## Task 10: 携帯の生存信号に未送信を載せ、途切れの通知に理由を出す

`collector-android/app/src/main/kotlin/dev/ashiato/collector/Heartbeat.kt`（`HeartbeatEmitter.buildAndStore` の原文）・`OutagePoller.kt`（`OutageItemDto.reason`。無ければ `stopped`）・`OutageNotice.kt` / `OutageNotifier.kt`（文面）。試験は `app/src/test/.../Ch35HeartbeatUnsentTest.kt` と `Ch35OutageReasonTest.kt`（新規。Robolectric）。design D12・D14・D16・D18。

- [x] 10.1 原文に `unsent_records` と `unsent_oldest_enqueued_at`（`emitted_at - max(0, AgeClock.now() - enqAgeMs)`。0 件なら置かない）を載せる。数えるのはそのソースの記録の未送信だけ（原本・原本の欠けの報告・生存信号・破棄の報告は数えない）。送れない記録の台帳（`TooLargeLedger`）に載っている記録は、最も古いものを探すときに飛ばし、件数には数える（D16。台帳の記録だけなら時刻を置かない）。`AgeClock` はそのまま使う（電源を切っていた 1 回の間だけを 30 日まで数え、経過の合計に上限は無い。D14）。
  Scenario: `携帯の生存信号の原文に未送信が載る` / `携帯の未送信が 0 件なら件数だけを載せる` / `送らずに残している原本は未送信の件数に入らない` / `携帯の生存信号の最上位の欄は変わらない` / `40 日続けて動いた携帯の未送信は 40 日前として載る` / `電源を切っていた 40 日は 30 日として数えて載る` / `原本の欠けの報告は未送信の件数に入らない` / `積んでからの経過が負なら作った時刻で載る` / `送れない記録の台帳の記録は携帯の生存信号の時刻に入らず件数に入る` / `送れない記録の台帳の記録だけなら携帯の生存信号は件数だけを載せる`。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch35HeartbeatUnsentTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch35HeartbeatUnsentTest*.xml | grep -c "<testcase ")" -ge 10'` rc=0（10 本以上）
- [x] 10.2 応答の理由を読み、文面を分ける。自分のソースの `not_sending` も除かない（D12）。Task 4.2 の材料（`ch35-pc-not-sending.json`・`ch35-pc-stopped.json`・`ch35-phone-not-sending.json`）を試験の資源として読む（写さずに repo の材料を読む。置き方は既存の材料を読む試験に合わせる）。
  覚え `NoticeState` に `seen_not_sending` と `resounded`（SharedPreferences の新しい鍵 2 つ）を足し、`OutageNotice.decide` を D18 の決め方にする（PC の 8.2 と同じ規則。携帯は何も除かない。鍵の無い前の版の覚えは空の集合として読む）。
  Scenario: `送れていない途切れは「送れていません」の文言で出る` / `携帯は自分のソースの送れていない途切れも通知に出す` / `止まった PC の途切れを携帯が知らせる` / `送れていないから止まっているに変わると音がもう 1 回鳴る` / `止まっているから送れていないに変わっても音は鳴らない` / `止まっているで鳴らし直した後は理由が行き来しても鳴らない` / `止まっているで始まった途切れも送れていないを挟んで止まっているに戻ると 1 回鳴る` / `起動し直した後も止まっているで鳴らした途切れでは鳴らない`（同じ SharedPreferences で `OutageNotice` を作り直す） / `理由を覚える前の版の覚えで鳴らした途切れは更新後に鳴らない`・`前の版で鳴らした送れていない途切れは止まっているに変わると鳴る`（新しい鍵の無い SharedPreferences を読む）。
  検証: `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*Ch35OutageReasonTest*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*Ch35OutageReasonTest*.xml | grep -c "<testcase ")" -ge 10'` rc=0（10 本以上） / `bash -c 'scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests "*OutageNotice*" && test "$(cat collector-android/app/build/test-results/testDebugUnitTest/TEST-*OutageNotice*.xml | grep -c "<testcase ")" -ge 5'` rc=0（5 本以上）

## Task 11: 画面の途切れの帯

`web/src/OutageBand.tsx`（新規）・`Root.tsx` の `Bands`・`messages.ts`。試験は `web/e2e/ch35-outage-band.spec.ts`（新規。本物のブラウザ）と `web/src/__tests__/outage-band.test.tsx`（形の守りと文面の組み立てだけ）。design D9（仮）。

- [x] 11.1 帯を書き、`Bands` の `UpdateBand` の次に置く。頁の読み込みで `/api/outages` を 1 回。`ready` で 1 件以上のときだけ出す。文面は D11。
  検証: `bash -o pipefail -c 'cd web && npx vitest run src/__tests__/outage-band.test.tsx 2>&1 | tee "$TMPDIR/vt.log" && grep -Eq "Tests +[1-9][0-9]* passed" "$TMPDIR/vt.log"'` rc=0
- [x] 11.2 本物のブラウザで確かめる（サーバに途切れの状態を作る方法は既存の e2e の土台に合わせる。待ちの 30 分は `OUTAGE_WARMUP_SEC=0` の起動で外し、「判定を待っている間」の試験だけ既定の待ちの起動を使う）。アサートは帯の有無・文字・リンクの行き先（URL の遷移）と、台帳の行の数（DB を読む）。
  Scenario: `途切れがあると 1 日の画面の上に帯が出る` / `途切れの帯は稼働状況の頁にも出る` / `途切れが無ければ帯は出ない` / `判定を待っている間は帯が出ない` / `画面の問い合わせは届けたことを台帳に残さない` / `途切れの問い合わせに失敗したら帯は出ない` / `帯は頁を開いたときに 1 回だけ問い合わせる` / `理由の欄の無い 1 件は帯に「途切れています」で出る` / `帯に記録の中身が出ない`。
  検証: `bash -o pipefail -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npx playwright test e2e/ch35-outage-band.spec.ts 2>&1 | tee "$TMPDIR/et.log" && test "$(grep -Eo "[0-9]+ passed" "$TMPDIR/et.log" | tail -1 | cut -d" " -f1)" -ge 9'` rc=0（9 本以上）

## Task 12: 縦串・契約の文書・申し送り・全体の検査

`tools/smoke.d/<YYYYMMDDHHMM>_ch35-unsent.sh`（新規）・`docs/collector-contract.md`（生存信号の原文の鍵）・`docs/handoff/CH33.md`（新規か追記）・`docs/changes/CH35.md`。

- [x] 12.1 縦串のスクリプトを足す: `OUTAGE_WARMUP_SEC=0` で起こしたサーバに、PC の形のウィンドウの生存信号（原文に 4 日前の `unsent_oldest_enqueued_at`）を送り、携帯の端末識別子で `/outages` を問い合わせて、ウィンドウが `reason == "not_sending"` で返ることを `jq` で見る。続けて未送信 0 件の生存信号を送り、一覧から消えることを見る。
  検証: `scripts/quiet-run smoke -- tools/smoke.sh` rc=0
- [x] 12.2 文書を書く: `docs/collector-contract.md` に生存信号の原文の 2 つの鍵（D2 の表。版は上げないこと・前の版のサーバは読まないだけで断らないこと）。`docs/handoff/CH33.md`（上流の段で置いた。実装と食い違えば直す）の D12 の申し送り（携帯の未送信の通知が入ったら自分のソースの `not_sending` を途切れの通知から外す・CH35 が載せる値は最も古い未送信を積んだ時刻で固定・CH33 の深掘り Q6 の推奨「最後に届いてから」と CH35 の測り方の違い）。
  検証: `bash -c 'grep -q "unsent_oldest_enqueued_at" docs/collector-contract.md && grep -q "not_sending" docs/handoff/CH33.md'` rc=0
- [x] 12.3 全体を走らせる: Scenario の印・lint・契約・ST14 と ST56 の回帰。
  検証: `python3 scripts/check_scenarios.py . ch35-surface-undelivered-records` rc=0 /
  `scripts/quiet-run clippy -- cargo clippy --workspace --all-targets -- -D warnings` rc=0 /
  `tools/check-contract-version.sh` rc=0 / `./tools/check-openapi.sh` rc=0 / `tools/check-log-private.sh` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st14_ && test "$(cargo test -p ashiato-server st14_ -- --list 2>/dev/null | grep -c ": test$")" -ge 103'` rc=0（`-- --list` で 103 本以上） /
  `bash -c 'scripts/quiet-run wu -- cargo test -p ashiato-collector-windows --lib st56_ && test "$(cargo test -p ashiato-collector-windows --lib st56_ -- --list 2>/dev/null | grep -c ": test$")" -ge 68'` rc=0（`-- --list` で 68 本以上）

## 人間の確認待ち（確認バッチ）

- [ ] 13.1 本人の PC で（この change を含む組み立ての PC の収集アプリで `setup` を走らせ直した後）: 管理者に昇格していない本人の利用者で、昇格の確認が出ずに見張りのタスクが登録されている（タスクスケジューラの一覧に `ashiato-collector-watch`）。PC の収集アプリを止めて 1 時間以上待つと、見張りが走り、窓が出ない。PC を再起動した後も、ログオン中に見張りが走る（タスクの最後の実行時刻が進む）。
  CI の `windows-latest` は管理者のセッションで、昇格していない利用者での登録と再起動の後を再現できない。
- Scenario: 見張りのタスクの登録は管理者の確認を求めない
  > 物理: device
- [ ] 13.2 本人の携帯と PC で: PC の収集アプリを止めて（見張りのタスクも無効にして）18 時間以上置くと、携帯に音つきの途切れの通知が出て、ロック画面に出る文面が表示名・日時・「途切れています」だけである。
  > 物理: device
- [ ] 13.3 戻す手順の確かめ: 確認バッチの手順書に、PC の収集アプリを前の版へ戻す前に `schtasks /Delete /TN ashiato-collector-watch /F` を走らせる手順を書き、本人の PC で走らせてタスクが消えることを見る（design の Migration Plan の 4）。
  > 物理: device
