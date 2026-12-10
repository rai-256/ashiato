<!-- 処置の判定: re-review -->

# CH37 code-verify（HEAD eb5ef0f53。2026-12-08）

## 申告と実測

申告: tasks 12/14 を `[x]`（残る 10.1・10.2 は人間の確認待ち）。検証コマンドは evidence.jsonl に全部 PASS。

| 項目 | 検証コマンド（要点） | 申告 | 実測（この席で走らせた結果） |
|---|---|---|---|
| 1.1 | `cargo test --test ch37_launch`（本数 ≥10）/ clippy windows-gnu | PASS | 一致。14 passed、`--list` 14 本、clippy rc=0 |
| 2.1 | ch37_launch ≥12 / `cargo test -p ashiato-collector-windows` / `check-artifacts.sh --self-test` | PASS | 一致。全体 rc=0（lib 508・ch37_launch 14・launcher 7・schedule 4・stop 5・st57 25・st58 16。runtime_windows は Linux で 0 本）、self-test rc=0 |
| 3.1 | `cargo test autostart`（≥4） | PASS | 一致。`--list` 7 本 |
| 4.1 | `--test ch37_stop`（≥4） | PASS | 一致。5 本 |
| 5.1 | `--test ch37_launcher`（≥4）/ `check-no-time-server.sh` | PASS | 一致。7 本、rc=0 |
| 6.1 | `--test ch37_schedule`（≥4）/ `check-no-time-server.sh --self-test` | PASS | 一致。4 本、rc=0 |
| 7.1 | `--test st58_pc_update`（≥12） | PASS | 一致。16 本 |
| 7.2 | `soak-install.sh --self-test` / grep 2 本 / 終了の条件: PR の CI の `install-windows` が緑 | PASS | コマンドは一致（rc=0 ×3）。**終了の条件は未実測**（PR も CI の run も無い。`gh pr list --head feat/ch37-…` = `[]`、`gh run list` = `[]`。PR は finish が作るので、この席の時点では流れどおり） |
| 8.1 | clippy `--tests` / `-lt 36` の grep / `^fn ch37_` ≥17 / 終了の条件: CI の `collector-windows-runtime` が緑 | PASS | コマンドは一致（rc=0、`^fn ch37_` = 25）。**終了の条件は未実測**。Windows での実行の記録は 2 本が FAILED のまま → R2・R3。下限 36 は実体より 15 本少ない → R4 |
| 8.2 | `--test ch37_schedule` / premises P12 の grep | PASS | 一致（rc=0 ×2） |
| 8.3 | 同上 / premises P14 の grep | PASS | 一致（rc=0 ×2） |
| 9.1 | 触ったパスの検査 / `check_scenarios.py` | PASS | 一致（rc=0 ×2。`scenarios: OK`） |

## R1. 前の版の更新の窓で CH37 の版へ上げると、前の版が動いている「ふつうの場面」で新しい版は断り、戻した前の版も断って、収集が止まったまま残る
- 成果物: crates/collector-windows/src/launch.rs / openspec/changes/ch37-collector-restart-after-crash/design.md
- 根拠: (a) 前の版（base 8c989405f）の動き: `update_apply.rs:173-184` は生存印を消して（175）から handoff を書く（177）。前の版の収集の見回りは `main.rs:286` で生存印（`lock` の欄なし）を書き、その後 `main.rs:305` で handoff を読み、`313-314` で止まって ack を返す。見回りは handoff を読んだ後に最長 1 秒待つ（`wait_for_change`）ので、その待ちの間に窓が「消す → handoff を書く」を済ませる大半の場合、handoff の直後の置き場には前の版が数秒前に書いた `lock` の無い生存印が残る（生存印を書いてから handoff を読むまでの短い間に窓が済ませたときだけ、生存印は残らず下の Start の側になる）。そのうえで前の版の窓は `spawn_staged_collector` で新しい版を**引数なし**で起こす（base `update_apply.rs:332-346`）→ 新しい版は `StartKind::Manual` → `LaunchKind::Interactive` になる。
  (b) この入力で `launch::decide` を一時のテストとして実行した（`tests/zz_probe_old_update.rs`。走らせた後に消し、`git status`/`git diff` は前と同じ）。生存印 `{"version":"0.4.0","at":<2 秒前>}`（lock なし）・`last_seen` 2 秒前・`clean_stop: true`・`Interactive` → `decision=MaybePreviousVersion log_kind=Some("already_running")`。生存印だけを消した同じ入力では `decision=Start(..)`。結果を決めているのは生存印の有無（`launch.rs` の `decide_with_lock` で `Some(a) if within(now, a.at, PREVIOUS_ALIVE_FRESH)`）。
  (c) その後は前の版の窓の `wait_for_alive` が 60 秒で切れて戻しに入る。戻した前の版は印の時刻（150 秒）で断る（premises P3。前の版の `rt.stop` が印を書き直す）。CH37 の版は一度も収集を始めていないので、定期起動のタスクも登録されない。収集は次のログオン（自動起動の台本は前の版を指したまま）まで止まり、その間の足跡は作られない。
  (d) これと反対のことを design が書いている: design.md:102「生存印は書かれるので入れ替えは通る」、design.md:193「前の版が動いているときの更新（ふつうの場面）は通る」。前の版の実行ファイルそのものは走らせていない（判定は CH37 のコードを、前の版が残す置き場の状態で走らせた）。`ch37_update_*` の試験は両方が CH37 の版で、この道を通らない（design D6 の Risks）
- kind: premise
- 提案: 確認バッチ 10.1 より前に人間へ返す。直す向きの例: (1) `update-handoff.ack` が生存印より新しければ「前の版は止まった」と読む、(2) 生存印の `version` が自分より古く、引き継ぎの印があれば始める。どちらにしても、前の版の置き場の状態（生存印は lock なし・ack あり）から始めることを Linux の試験で固定する
- 処置: escalated —— deep.md 第 3 回 Q4。前提「前の版が動いているときの更新は通る」が崩れた premise。直す向き〔止まった印を生存印より後と読むか・直さないか・インストーラで上げるか〕を本人に返す。docs/briefs/CH37-deep-r3.html

## R2. Windows の実行時試験 2 本は、残っている実行の記録では最後まで FAILED。それなのに premises P5・P13 はこの 2 本を名指しして「確かめた」確かさ 4 にしている
- 成果物: crates/collector-windows/tests/runtime_windows.rs / openspec/changes/ch37-collector-restart-after-crash/premises.md
- 根拠: Windows 側の作業コピー `C:\dev\ashiato2-rt-ch37` の実行の記録（`/tmp/ch37-*.log`）:
  `/tmp/ch37-all.log`（19:49）は `test result: FAILED. 18 passed; 7 failed`。落ちたのは `ch37_closing_the_launch_window_keeps_collecting`・`ch37_killed_process_does_not_block_restart_and_gap_is_kept`（どちらも `30s のうちに「前景の窓の記録が未送信に積まれる」にならない`。ch37_proc.rs:381）ほか 5 本。
  その後の再実行で通ったのは `/tmp/ch37-b.log`（19:52、6 本）と `/tmp/ch37-d.log`（19:59、1 本）だけで、この 2 本は入っていない。`/tmp/ch37-c.log`（19:55）では `ch37_killed_process_…` が同じ理由で `FAILED`（`rc=101`。未送信に積まれていたのは `idle`・`powered-off`・`clock-skew` だけで、前景の窓の記録は 0 件）。`ch37_closing_the_launch_window_…` は再実行の記録が無い。Windows 側の複製の `runtime_windows.rs` の更新時刻は 19:58:16 で、最後の FAILED（19:55）の後に書き換わっているが、その後にこの 2 本を走らせた記録は無い（git では b12ea9162 の 1 commit にまとまっていて、その後は fac4ba808 の 1 行だけ）。
  落ちる段は両方とも最後の `switch_foreground_and_expect_a_record`（runtime_windows.rs:2017。この 2 本だけが使う）。ロックが外れる・生存印が進む、の assert は通っている。
  premises.md:14（P5）は `ch37_closing_the_launch_window_keeps_collecting`、premises.md:22（P13）は `ch37_killed_process_…` を挙げて、どちらも確かさ 4。
  Scenario「起動した窓を閉じても、収集は止まらない」の THEN は「前景の窓の記録が未送信に積まれる」（spec desktop-collection:194）で、これがちょうど通っていない段。窓を持たない `--collect` のプロセスが前景を読めていないのか、試験の前景の切り替えが利用者のデスクトップで効いていないのかは、この席では切り分けていない（利用者の前景を奪うので Windows では走らせ直していない）
- kind: technical
- 提案: この 2 本を Windows で走らせ直し、前景の窓の記録が積まれることを確かめる。落ちるなら窓を持たないプロセスでの前景の読みを調べる。通った記録が残るまで、P5・P13 の確かさは「前景の記録までは未確認」と書き直す
- 処置: fixed 8.1 —— premises.md の P5・P13 の確かさを「窓を閉じても動き続ける／ロックが外れることまで。前景の記録は未確認」に書き直し、FAILED のままの段を名指しした。Windows での走らせ直しは利用者の前景と環境変数を使うのでこの席ではしていない。PR の CI の collector-windows-runtime〔8.1 の終了の条件〕が確かめる
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 3 @240b8a1006a85a27589b3e79a3220ad8224b2c67）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## R3. HEAD の試験の支え `ch37_proc.rs`（本物のタスクを無効にして戻す処理・レジストリの印）は、どこでも一度も実行されていない
- 成果物: crates/collector-windows/tests/support/ch37_proc.rs
- 根拠: 製品のコード（`src/` の 13 ファイル）と `runtime_windows.rs` は Windows 側の作業コピーと `cmp` で同じ。`tests/support/ch37_proc.rs` だけが違う（`diff`: 本物のタスク `ashiato-collector(-dev)` を `schtasks /Change /DISABLE` する処理、`HKCU\Software\ashiato-ch37-test` の印、`ASHIATO_STATE_DIR` の残りの扱い。commit fac4ba808・fe75b0dcb・80ce119e1、19:59〜20:05）。Windows の記録はどれもそれより前（最後は 19:59 の d.log）。PR も CI の run も無い（`gh pr list --head …` = `[]`、`gh run list --branch …` = `[]`）。この処理は利用者の本物のタスクを無効にし、落ちたら次の回で有効へ戻すもので、利用者の PC で走らせたときの戻り方は確かめられていない。なお、この PC には今 `ashiato-collector` のタスクも `HKCU\Environment` の `ASHIATO*` も `HKCU\Software\ashiato-ch37-test` も無い（`schtasks /Query`・`reg query` で確かめた。残り物は無い）
- kind: technical
- 提案: HEAD の `ch37_proc.rs` で runtime_windows を 1 回通す。本物のタスクがある状態（無効→有効へ戻る）を含めて確かめる
- 処置: fixed D16 —— 本物のタスクを無効にして戻す処理を TasksOff に分け、使い捨てのタスクで「ふつうに終わる／Drop が走らず落ちる／元から無効」の 3 通りを走らせる試験 ch37_test_support_restores_real_tasks_even_after_a_crash を runtime_windows.rs に足した。CI の Windows で走る
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）

## R4. CI の実行時試験の本数の下限 36 は、実体（51 本）より 15 本少ない。15 本までは消えても緑のまま
- 成果物: .github/workflows/ci.yml
- 根拠: ci.yml:366 `-lt 36`。Windows の記録 `/tmp/ch37-d.log` は `1 passed; … 50 filtered out` で、runtime_windows は 51 本。tasks 8.1 の「下限を 19 から 36 に」と「関数は 17 本以上」は 19 + 17 と読めるが、実際の `^fn ch37_` は 25 本（grep -c）
- kind: technical
- 提案: 下限を 51 にする（tasks 8.1 の検証の grep も `-lt 51` に合わせる）
- 処置: fixed 8.1 —— ci.yml の下限を 52〔試験を 1 本足した後の実体〕に上げ、下限と runtime_windows.rs の #[test]〔#[ignore] を除く〕の本数を突き合わせる tests/ch37_runtime_floor.rs〔下限を減らした ci.yml と試験を足した本体を落とす自己試験つき。Linux の cargo test で走る〕を足した。tasks 8.1 の検証の grep は plan_fix の機械の承認で入口 ./crates/collector-windows/tests/ch37-runtime-floor.sh に替えた〔plan-corrections.md〕
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 12 @aabb4f27c8438ab767dff6d5a33da4aaa6e08646）

## R5. 本人の決定 D2 の「見る 3 秒・待つ 60 秒」は、値を変えても Linux の試験が全部通り、Windows の試験は差し込みで別の値を使う
- 成果物: crates/collector-windows/src/launch.rs / crates/collector-windows/tests/ch37_launch.rs
- 根拠: launch.rs の `ALIVE_WATCH` を 3→30 秒、`LOCK_WAIT` を 60→6 秒に 1 つずつ書き換え、`cargo test -p ashiato-collector-windows --lib --test ch37_launch --test ch37_stop --test ch37_launcher --test ch37_schedule` を走らせた → どちらも rc=0（落ちた試験 0 本）。元に戻し、`git status`/`git diff` は前と同じ。
  `ch37_launch.rs:16-21` は自前の `Timing { watch: 200ms, wait: 1500ms }` を渡し、`Timing::from_env` と 2 つの定数をどの試験も参照しない（grep 0 件）。Windows の試験も `ASHIATO_COLLECTOR_TEST_ALIVE_WATCH_MS`/`LOCK_WAIT_MS` = 2500 を渡す（ch37_proc.rs:140-141・159-160）ので、配る組み立ての長さはどこからも見られていない。
  D2 は deep.md 第 2 回の注記で本人の合意から書いた決定（design.md:44「最長 60 秒待つ」）。design.md:119 の「起こした側が待つ 70 秒は D2 の待ち（3 + 60 秒）より長くとる」の大小も固定されていない（`RESULT_WAIT` を 70→7 秒にしても rc=0。`ch37_launcher.rs:61` は自前の `LIMIT = 70` を使う。Windows の試験に `RESULT_WAIT`・`CHECKING`・`確かめています` の参照は無い）
- kind: technical
- 提案: `Timing::from_env()`（差し込みなし）が 3 秒・60 秒を返すこと、`RESULT_WAIT > ALIVE_WATCH + LOCK_WAIT` であることを固定する試験を 1 本足す
- 処置: fixed 1.1 —— ch37_timing_constants_are_pinned を足し、ALIVE_WATCH=3 秒・LOCK_WAIT=60 秒・差し込みの無い Timing::from_env がそれを返すこと・RESULT_WAIT > ALIVE_WATCH + LOCK_WAIT を固定した
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## R6. AI の仮の値（D9 の 120 秒・150 秒の下側、`stop` の 30 秒、「確かめています」の 5 秒）も、変えて落ちる試験が無い（Linux で変えて実行、Windows の試験は grep で参照なし）
- 成果物: crates/collector-windows/src/launch.rs / crates/collector-windows/src/stop.rs / crates/collector-windows/src/launcher.rs
- 根拠: 同じ変異の実行で、`PREVIOUS_ALIVE_FRESH` 120→60 は rc=0（120→200 は `ch37_previous_version_without_lock_refuses_and_releases_the_lock` が落ちる）、`LAST_SEEN_FRESH` 150→100 は rc=0（150→200 は `ch37_legacy_without_alive_marker_is_respected_for_150_seconds` が落ちる）、`STOP_WAIT` 30→3 は rc=0、`CHECKING_AFTER` 5→50 は rc=0。Windows の試験（runtime_windows.rs・ch37_proc.rs）に `STOP_WAIT`・`RESULT_WAIT`・`CHECKING`・`確かめています` の参照は無い（grep 0 件）。試験は 30 秒前・121 秒前・151 秒前の生存印・印で、上側だけを見ている（ch37_launch.rs:136・152・180）。
  一方 `INTERVAL_MINUTES` "10"→"15"（本人の決定 Q2）は `ch37_schedule_arguments_are_pinned` が落ち、`gate` の 2 条件と `Scheduled` で待たない分岐を潰すと、それぞれ `ch37_scheduled_gate_idles_in_three_cases_and_creates_nothing_first`・`ch37_scheduled_launch_does_not_wait_when_the_lock_is_held` が落ちた。`clear_stopped_by_user` を何もしない形にしても Linux では rc=0（Windows の `ch37_manual_start_after_stop_brings_the_scheduled_start_back` runtime_windows.rs:2447 が持つが、未実測）
- kind: technical
- 提案: 120 秒・150 秒は境界の内側（119 秒・149 秒で断る）も試験に足し、30 秒・5 秒は定数の値を固定する
- 処置: fixed 1.1 —— 同じ試験で PREVIOUS_ALIVE_FRESH=120・LAST_SEEN_FRESH=150・STOP_WAIT=30・CHECKING_AFTER=5・RESULT_WAIT=70・STARTUP_WAIT=60 を固定し、ch37_previous_version_limits_refuse_just_inside_the_boundary で 119 秒・149 秒でも断ることを固定した。clear_stopped_by_user の分岐は R9 の settle_stopped_by_user の試験が Linux で持つ
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 3 @240b8a1006a85a27589b3e79a3220ad8224b2c67）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R7. Scenario「定期起動のタスクから戻した収集は、タスクが終わった後も動き続ける」の THEN のうち、タスクの形と「タスクが終わった」を試験が観測していない
- 成果物: crates/collector-windows/tests/runtime_windows.rs
- 根拠: spec desktop-collection:236 の THEN は「タスクが起こしたプロセスが終わった後も…`schtasks /Query /XML` で読むタスクは、収集を実行時間の上限で終わらせない形（起こしたプロセスがすぐ終わるか、`ExecutionTimeLimit` が `PT0S`）」と「90 秒待つ」。試験（runtime_windows.rs:2320-2362）は XML を読んで `let _ = xml;`（2360）で捨てる。待つのは `--scheduled` を持つ ashiato のプロセスの終わりと、その後の 20 秒だけ（2349-2353）。8.2 の後、タスクが直に起こすのは `conhost.exe --headless`（schedule.rs の `create_args`）で、conhost のプロセスやタスクの状態（実行中か）を見る assert は無い（`grep -n "conhost\|ExecutionTimeLimit\|PT0S" runtime_windows.rs ch37_proc.rs` で当たるのは 2313-2316 の `eprintln!` だけ。ch37_proc.rs の `schtasks` の呼び出しは `task_xml`（`/Query /XML`、442-450）・`run_task`（`/Run`、452-462。rc だけを見る）・本物のタスクの有効/無効の 3 つで、タスクの状態を読むものは無い）。P14 の「72 時間の上限で終わらされない」は、タスクの実行が終わっていることでしか言えない
- kind: technical
- 提案: `--scheduled` の後に `schtasks /Query /TN <名前> /FO LIST` の状態が実行中でない（タスクの実行が終わった）ことを assert する。待ちを spec の 90 秒に揃えるか、spec を 20 秒に直す
- 処置: fixed 8.1 —— ch37_scheduled_task_restarts_collecting_and_survives_the_task で、走らせてから spec どおり 90 秒待ち、Get-ScheduledTask の State が Running でない〔か ExecutionTimeLimit が PT0S〕ことを assert し、読んだ XML を捨てずに使う
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## 手ごとの記録

- 手 1（固定値の独立の再計算）: 該当なし（確かめた範囲: 直書きの期待値は `ch37_schedule_arguments_are_pinned` の引数の並びだけで、ハッシュのような計算で出す値は無い。並びは design D12・D13 の文と同じで、Windows の記録 `/tmp/ch37-b.log` では、登録したタスクを読んだ試験 `ch37_collecting_registers_the_scheduled_task`（`<Interval>PT10M</Interval>` を assert）が通っている）
- 手 2（ガードを壊す）: 指摘なし。`ASHIATO_RELEASE=1 cargo build --release --target x86_64-pc-windows-gnu` で配る組み立てを作り、`strings` で 7 つの差し込みの名前が 0 件。`main.rs` の `register_schedule` の `#[cfg(ashiato_test_build)]` を外した組み立て（名前が 1 件入る）を `check_collector_windows_contents` に通すと `DIE: 配る PC の収集アプリに試験差し込みがある` で rc=1、元の組み立ては rc=0（戻した後の `git status`/`git diff` は前と同じ）。`check-no-time-server.sh --self-test` は `Command::new(program)` の植え付けを落とす形を持ち rc=0。`soak-install.sh --self-test` rc=0。569 行の `schtasks.exe /Delete /TN ashiato-collector /F` を消した複製で `--self-test` は rc=1（689 行の検査が落とす）。戻した後の `git status` は前と同じ
- 手 3（Scenario と試験）: `check_scenarios.py` は `scenarios: OK`（rc=0）。desktop-collection 45 本・distribution 9 本の印はどれもファイルに当たる。うち 29 本（desktop-collection 26・distribution 3）は `runtime_windows.rs`（Windows でだけ走る）が持つ。中身まで読んで指摘にしたのは R2・R7
- 手 4（本人の決定）: Q2 の 10 分は固定されている（変えると落ちる）。D2 の 3 秒・60 秒は固定されていない → R5
- 手 5（`[x]` と実体）: 12 項目の検証コマンドは全部実在し、rc=0 を再現した（`--test` のターゲット `ch37_launch`・`ch37_stop`・`ch37_launcher`・`ch37_schedule`・`st58_pc_update` は `tests/*.rs` に実在）。CI に依る終了の条件（7.2・8.1）は PR がまだ無いので未実測（見ていない範囲に残す）
- 手 6（隙間）: R1（更新で前の版から上がる最初の 1 回に収集が止まる）。ほかに辿ったもの: `stop` が 30 秒で返らない（頼みを消して rc=1。記録には触れない）・時計が戻る（`decide` の「生存印が進む」は `c > b` なので、戻ると進まないと読んで「応答していない」と知らせる。動いている収集はそのまま）・定期起動の判定が置き場を読めない（通常の起動へ進んで理由を出す。main.rs `scheduled_is_idle`）。どれも記録は失わないので指摘にしていない
- 手 7（機械が承認した訂正）: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/ch37-collector-restart-after-crash` → `[]`）

## code-verify の結論
- 結論: 不一致（7 件。R1 前の版からの最初の更新で収集が止まる〔premise〕・R2 Windows の 2 本が FAILED のまま確かさ 4・R3 HEAD の試験の支えが一度も実行されていない・R4 CI の本数の下限・R5 D2 の 3 秒/60 秒が固定されていない・R6 仮の値の下側が固定されていない・R7 定期起動の Scenario の THEN の一部が未観測）
- 確かめた範囲: Linux の `cargo test -p ashiato-collector-windows` 全体と ch37 の 4 ターゲットの本数、clippy（windows-gnu、`--all-targets`/`--tests`）、tasks 1.1〜9.1 の検証コマンド全部、`check_scenarios.py`、配る組み立ての差し込みの名前の有無とガードの変異、14 通りの定数・分岐の変異、前の版の置き場の状態での `decide` の一時の試験、Windows 側の作業コピーとの `cmp`/`diff` と残っている実行の記録、この PC の本物のタスク・環境変数の残り物の有無
- 見ていない範囲: HEAD の `runtime_windows.rs` の Windows での実行（利用者の前景と `HKCU\Environment` を使うので走らせていない）、PR の CI（`collector-windows-runtime`・`install-windows`）、前の版の実行ファイルそのものからの更新、タスクの 72 時間の上限、本人の PC での見え方（10.1・10.2）

## security review（8c98940..4301c26）

見た経路:
- 手での起動 → `launch_collector`（main.rs:90）→ 自分自身を `--collect --launch-id=<uuid>` で起こす → 子が置き場の `launch-result-<id>.json` を書く → 親が `window_line` で窓に 1 行。id は英数と `-` の 64 字までで `../` を通さない（launcher.rs `parse_launch_id`）、種別は小文字・数字・`_` 以外なら「不明」（4: `ch37_result_file_roundtrip_and_launch_id_is_a_plain_name`・`ch37_window_line_for_each_result`）
- 断った・起動できない → `start_notice::report` → トーストの XML（toast.rs:290）。文は固定の文言と `&'static str` の種別だけ（main.rs:426・469、`telemetry::error_kind` は "timeout"/"unreachable" の 2 つ）（3）
- `stop` → 置き場に `stop-request.json` → 収集のプロセスが見回りで読む（stop.rs `take_stop_request`）→ ack。届くのは同じ利用者の置き場に書ける者だけで、できることは「止める」（プロセスを殺すのと同じ）（3。試験 5 本 ok で 4）
- 定期起動 → `schtasks.exe` を `%SystemRoot%\System32` の固定パスで、引数は固定の並び（schedule.rs:35、`/RU` 無し＝同じ利用者の権限）（4: `ch37_schedule_arguments_are_pinned`）
- `--scheduled` → `scheduled_is_idle`（main.rs:170）→ 置き場を書かずに読む → 何もしない／収集へ（4: `ch37_readonly_state_dir_read_creates_nothing`）
- 試験の差し込み（`ASHIATO_COLLECTOR_TEST_ALIVE_WATCH_MS` / `_LOCK_WAIT_MS` / `_TASK_NAME` / `_TOAST_LOG` / `_VERSION`）→ `#[cfg(ashiato_test_build)]` の中だけ。`ASHIATO_RELEASE=1` で lib を組み、`strings` で前 4 つは 0 件、`_VERSION` は doc コメントの 1 件だけ（4）。配る zip は `tools/release/check-artifacts.sh` が 5 つとも見る（2）
- 新しい listen・外への送信先: 差分の本体に無い（試験の `ReleaseServer` は `127.0.0.1:0`）（3）
- 依存: Cargo.toml / Cargo.lock の変更なし（`git diff --stat` に無い）（3）

安全の決め手: この差分の新しい入口（`stop`・`--collect`・`--scheduled`・`launch-result`・`stop-request`・`collector.lock`）は、どれも**同じ利用者の置き場のファイルと同じ利用者の権限のプロセス**にしか届かず、外（窓・通知・ログ）へ出るのは固定の文言と自分で名付けた種別だけ —— 確かさ 4。`cargo test -p ashiato-collector-windows --test ch37_launcher --test ch37_stop --test ch37_schedule` で 16 本 ok（`../x` の id を拒む、置き場の道 `C:\Users\me` を種別に入れても窓は「不明」、タスクの引数の固定、読みで置き場を作らない）。release の組み立てで試験の差し込みが消えることも `strings` で確かめた
見ていない範囲: Windows 側の実行時の試験（`runtime_windows.rs`）は走らせていない。タスクの `/TR` の `conhost.exe` がパス無しで、タスク スケジューラがどこから探すかは確かめていない（同じ利用者の権限の中なので権限の境は越えない）

## R8. 実行時の試験が利用者の本物の `HKCU\Environment` に試験の送り先・置き場を書き、プロセスごと殺されると次のログオンで本物の収集アプリがそれを読む
- 成果物: crates/collector-windows/tests/support/ch37_proc.rs
- 根拠: `UserEnv::set`（ch37_proc.rs:646〜677）が `ASHIATO_CONFIG_FROM_ENV=1`・`ASHIATO_BASE_URL=http://127.0.0.1:9`・`ASHIATO_STATE_DIR=%TEMP%\ch37-…\state` を本物の利用者の環境変数へ書き、本物のタスクを無効にする。戻すのは `Drop`（:686）だけで、unwind しない終わり方（タイムアウトでの kill・abort）では戻らない（次の試験の `stale` の検出 :672 と `read_disabled_mark` :616 で初めて戻る）。設定は印があれば環境変数を先に読む（config.rs:193〜201 `read_state_dir`、`from_launch` :168）ので、その間のログオンで自動起動の台本が起こす本物の収集アプリは、記録を一時フォルダの置き場へ書き、送り先の無い 127.0.0.1:9 へ送ろうとし続け、定期起動のタスクも無効のまま。ログオン時に explorer が `HKCU\Environment` を読むのは Windows の振る舞いで、ここでは実行していない（確かさ 2）。本人は WSL から Windows 側で実行時の試験を回す運用
- kind: daily
- 提案: `HKCU\Environment` を使わず、試験のタスクの `/TR` に試験の置き場を引数で渡す形にする。環境変数を使い続けるなら、戻す処理を `Drop` だけに頼らず、殺されても走る所（試験を回す台本の前後）にも置く
- 処置: fixed D16 仮 —— 利用者の環境変数を書いておく間を、タスクが起こした --scheduled のプロセスが起きるまでの数秒に縮めて、その時点で戻す。引数で置き場を渡す形は選ばず、反転条件〔残った例が 1 度でも出たら引数の形へ〕を design D16（仮）に書いた
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）

## /code-review（8c98940..9731583）

見た: Claude Code の組み込みの `/code-review`（8 件）。写しは scripts/code_review_record.py

## R9. A scheduled (`--scheduled`) start can wipe the user's deliberate stop. In `run`, every `Decision::Start` calls `clear_stopped_by_user`, whatever the kind, but the comment says only manual, autostart and update starts should. `gate` checks `stopped-by-user.txt` in the parent before the child is spawned, so a `stop` that lands between that check and the child's `decide` is lost. Fix: call `clear_stopped_by_user` only when `kind != StartKind::Scheduled`, and have the scheduled child check `is_stopped_by_user` again after it takes the lock.
- 成果物: crates/collector-windows/src/main.rs:443
- 根拠: The collector is not running. The 10-minute task fires and the parent's `gate` passes. The user runs `stop`, which takes the lock, writes `stopped-by-user.txt` and prints 動いていません. The scheduled child then gets the lock, deletes the marker and collects. The user's stop is silently undone, and later scheduled runs keep restarting the collector.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D11 —— stop::settle_stopped_by_user を足し、定期起動は印を消さずロックを取った後に印を見直して、あれば始めない〔結果 Refused StoppedByUser〕。ほかの起動は今どおり消す。試験 ch37_scheduled_start_keeps_the_stop_mark_and_does_not_start
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R10. The launcher window can report 不明 (unknown) and exit 1 even though collection starts. `RESULT_WAIT` (70 s) only covers the child's `decide` (up to 3 + 60 s) plus about 7 s. The child writes `Started` only after `collect()` finishes Zone, engine load, `Runtime` build, `rt.start` and the first `write_alive`. Fix: start the 70 s clock after the child reports it has the lock, or make `RESULT_WAIT` cover the lock wait plus a realistic start-up bound.
- 成果物: crates/collector-windows/src/launcher.rs:17
- 根拠: The user starts the collector while the old process is still exiting, so the lock wait takes about 60 s. Start-up then takes about 10 s (history reader, outbox). The parent's `await_result` times out and prints 収集アプリを起動できませんでした（不明）, and the process exits with an error. The collector is actually running, so the user is misled and may launch it again.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D15 —— 収集のプロセスがロックを取ったら結果のファイルに starting を書き、起こした側はそこから STARTUP_WAIT〔60 秒。D15（仮）〕まで待ち直す。試験 ch37_await_waits_for_start_up_after_the_child_took_the_lock
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 3 @240b8a1006a85a27589b3e79a3220ad8224b2c67）

## R11. Any collector start can rewrite the user's real autostart script to point at whatever executable is running. `refresh_autostart_script` runs unconditionally, while `register_schedule` deliberately skips `config_from_env` and test builds. When the real script is in the old format, any `--collect` run under the real `APPDATA` rewrites it with `current_exe()`. The tests already needed `StartupScriptGuard` to undo exactly this. Fix: apply the same gating as `task_to_register`: skip when `cfg.config_from_env`, and in test builds unless the test opts in.
- 成果物: crates/collector-windows/src/main.rs:83
- 根拠: A developer or test run uses `--config-from-env` with the real `APPDATA`, and the installed autostart script has no `--autostart`. The script is rewritten to start `target\debug\ashiato-collector-windows.exe`. At the next logon, autostart starts the dev or test binary instead of the installed collector.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D3 —— autostart::refreshes_autostart_script を足し、--config-from-env と試験の組み立てでは台本を書き直さない。タスクの登録と同じ分け方。試験 ch37_dev_and_test_starts_do_not_refresh_the_autostart_script
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R12. A `stop` sent while the collector is still starting up is dropped, and the collector keeps running. The collector sets `started_at` only after the lock is taken and all of start-up is done (main.rs:581). `take_stop_request` throws away any request older than that. `run_stop` sees the lock held, writes a request with an earlier time, and waits its full 30 s. Fix: set `started_at` before `decide` takes the lock, or take the lock before the timestamp, so any request written while the lock is held is accepted.
- 成果物: crates/collector-windows/src/stop.rs:48
- 根拠: The collector has taken `collector.lock` and is still building the runtime (several seconds). The user runs `stop` at T, while `started_at` is later than T. The first loop pass deletes the request without acting on it. `stop` prints 止まりませんでした and exits 1, the collector keeps running, and no `stopped-by-user.txt` is written.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D7 —— started_at をロックを取りに行く前の時刻にし、collect へ渡す。立ち上げの途中に書かれた頼みは started_at 以後なので受ける
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R13. Update starts can now be refused as 'previous version running', which makes the update roll back. In `decide_with_lock`, the arm for a fresh lock-less alive marker returns `MaybePreviousVersion` for every kind, including `LaunchKind::Update`; the `alive None` branch exempts Update but this arm does not. Before this change the update window always deleted the alive marker, so this case could not happen. Now D6 keeps the marker when the collector is not running. Fix: exempt `LaunchKind::Update` here too, as the `None` branch does, or explain why updates should be refused.
- 成果物: crates/collector-windows/src/launch.rs:154
- 根拠: A collector that writes alive without `lock` (pre-CH37, e.g. still running after an installer upgrade) crashes. Within 120 s the user runs `update`. `collector_is_running` is false, so the alive marker is kept. The staged collector starts with `--update` and is refused as `MaybePreviousVersion`. `wait_for_alive` times out, and the update is rolled back with a 更新を戻しました toast.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D6 —— decide_with_lock の「ロックを持たない前の版の新しい生存印」の枝で --update を断らない。試験 ch37_update_start_is_not_refused_by_a_fresh_lockless_alive_marker
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## R14. The update window now decides whether a collector is running only from `collector.lock`, so a running collector that does not take the lock (an earlier version) counts as not running. No handoff is requested, and the new version is started while the old one still runs. The old check based on alive freshness is gone with nothing to replace it for lock-less writers. Fix: also treat a fresh alive marker with `lock: false` as running (send the handoff), matching D9 in launch.rs.
- 成果物: crates/collector-windows/src/update_apply.rs:343
- 根拠: A collector without lock support is running with fresh alive, and the installed exe has been upgraded to CH37. `update` sees the lock as free, sends no handoff, and starts the staged collector. The staged collector is refused (`MaybePreviousVersion`), so the update rolls back. Each retry fails the same way until the old process is killed.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D6 —— collector_is_running は、ロックが取れなくても、ロックを持たない前の版の生存印が 120 秒より新しければ動いているとみなして止まるよう頼む。試験 ch37_update_treats_a_fresh_lockless_alive_marker_as_running。R13 と合わせて、頼んだ後の --update の起動は断られない
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## R15. A brief file error while reading a `stop` request ends the collector with an error, not a clean stop. `take_stop_request` returns an error when the read fails (other than NotFound) or `remove_file` fails, and `serve_stop_request` passes it up so `collect` exits with `Err`. No ack is sent and `stopped-by-user.txt` is never written. Fix: on I/O errors, log them and retry on the next loop pass instead of returning `Err`; do not end the collector because the request file was briefly locked.
- 成果物: crates/collector-windows/src/stop.rs:49
- 根拠: `stop` writes `stop-request.json` atomically (rename). At the same moment the collector's read hits a sharing violation, or antivirus holds the file open during `remove_file`. The collector exits with an error, `stop` times out and prints 止まりませんでした, and the scheduled task restarts the collector within 10 minutes, against the user's intent.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D7 —— serve_stop_request は頼みを読めないとき収集を終わらせずログ stop_request_unreadable を 1 行残して次の見回りで読み直す。消せなくても受けた頼みは受ける。試験 ch37_unreadable_stop_request_does_not_end_the_collector
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R16. The README gives the wrong maximum wait for the launcher window. It says 最長 63 秒 (at most 63 s), but the code waits up to `RESULT_WAIT = 70` s (launcher.rs:17, design D8). Fix: change the README to 70 s, or explain that 63 s is the child's decision time and 70 s is the window's limit.
- 成果物: crates/collector-windows/README.md:56
- 根拠: A user or tester expects the window to close within 63 s, sees it stay open until 70 s, and reports a hang or a mismatch with the documentation.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 —— README を「子が判定を終えるのは最長 63 秒で、窓が判定を待つのは最長 70 秒。立ち上げに入ったらさらに最長 60 秒」に直した
- 判定: ADDRESSED（re-review 1 @af4ee491317a4f6ba3b009b5f57c91e2a9b8283b）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## settle_review（re-review 1 @af4ee49）: 処置の直しが新しく壊したもの

## R17. fix report が見出し 1 行だけで、直した試験の名前も出力も書かれていない。証跡は evidence.jsonl にあり、HEAD af4ee49 で cargo test -p ashiato-collector-windows・clippy（windows-gnu）・check-no-time-server が PASS。個々の新しい試験の名前を出した出力は無い。
- 成果物: .superpowers/sdd/ch37-settle/report.md
- 根拠: .superpowers/sdd/ch37-settle/report.md:1（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed D16 —— commit 3327dae が消した fix report の本文（90 行）を 3327dae^ の版から戻し、re-review 9 の後の節を追記した（今は 95 行。R17〜R53 の節ごとに試験の名前・コマンド・rc と本数がある）。もとの処置: この回の fix report（.superpowers/sdd/ch37-settle/report.md）に、R ごとに直したもの・足した試験の名前・走らせたコマンドと出力（rc・本数）を書き、強制で追跡に入れた（.superpowers/sdd/.gitignore が全体を外すので、ほかの change の settle の report と同じく git add -f）。前の回（re-review 1）の分の個々の試験の名前は code.md の R5〜R16 の処置に書いてある
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 3 @240b8a1006a85a27589b3e79a3220ad8224b2c67）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: NOT ADDRESSED（re-review 9 @3327daef93e8c73acc32c14c4f0434dc0408cb59）: .superpowers/sdd/ch37-settle/report.md:1 は見出し 1 行だけ（wc -l = 1）。commit 3327dae が report.md から 90 行を削除しており、試験の名前・コマンド・出力は今の HEAD には無い。処置に書かれた「R ごとに試験名と出力を書いた」状態は成り立たない。
- 判定: ADDRESSED（re-review 10 @9a537b03037455719edc48f84b5366e4cdd6b7d4）

## R18. R12 の起点を decide の前へ移したため、ロックの待ち（最長 60 秒）の間に書かれた stop の頼みも新しい収集が受ける。前の収集が頼みを取る前に落ちた場合だけ新しい収集が止まる。止めたい意図とは合うので害は小さい。
- 成果物: crates/collector-windows/src/main.rs（run の started_at）
- 根拠: crates/collector-windows/src/main.rs（run の started_at）（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: rejected: 害が無い。started_at を判定の前にしたので、新しい起動 B がロックを待つ間に書かれた頼み（時刻 T1 ≥ B の started_at）も B は受けうる。だが B が受けるのは、前の収集 A が頼みを取らずに終わった場合だけ（A が動いていれば A が先に受けて頼みを消し、止まった印を返す）。そのとき B を止めるのは、B を起動した後に `stop` した利用者の意図どおりで、B は止まった印を返すので `stop` も「止めました」を出す。ロックの待ちの間の頼みを捨てる形に戻すと、立ち上げの途中の頼みを捨てる R12 が戻る。今回の R24 の直しでは、A が応答せずに終わったとき `stop` は頼みを残したまま「止めました」を返し、B が立ち上げの後に受けて止まる（試験 ch37_stop_treats_a_released_lock_as_stopped_without_an_answer は A の終わりまでを見る）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

# CH37 code-verify 2 回目（HEAD d4b15c77a。2026-12-09。Task 11〔深掘り第 3 回 Q4〕の後）

前回（HEAD eb5ef0f53）の R1〜R18 は上に残す。この回は新しい指摘なし（指摘を書くなら R19 から振る）。

## 申告と実測

申告: tasks 13/15 を `[x]`（残る 10.1・10.2 は人間の確認待ち）。検証コマンドは evidence.jsonl では全部 PASS。

この席では tasks.md の `[x]` の項目の検証コマンド（同じものをまとめて 24 本）を HEAD d4b15c77a でそのまま走らせた。結果は全部 rc=0。

| 項目 | 検証コマンド（要点） | 申告 | 実測（この席で走らせた結果） |
|---|---|---|---|
| 1.1 | `--test ch37_launch`（本数 ≥10）/ clippy windows-gnu `--all-targets` | PASS | 一致。19 passed、`--list` 19 本。clippy rc=0 |
| 2.1 | ch37_launch ≥12 / `cargo test -p ashiato-collector-windows` / `check-artifacts.sh --self-test` | PASS | 一致。全体 rc=0（11 ターゲット、合わせて 593 passed・0 failed。runtime_windows は Linux では 0 本）。self-test rc=0 |
| 3.1 | `cargo test autostart`（≥4） | PASS | 一致。`--list` 8 本 |
| 4.1 | `--test ch37_stop`（≥4） | PASS | 一致。7 本 |
| 5.1 | `--test ch37_launcher`（≥4）/ `check-no-time-server.sh` | PASS | 一致。9 本、rc=0 |
| 6.1 | `--test ch37_schedule`（≥4）/ `check-no-time-server.sh`（`--self-test` も） | PASS | 一致。4 本、rc=0 ×2 |
| 7.1 | `--test st58_pc_update`（≥12） | PASS | 一致。16 本 |
| 7.2 | `soak-install.sh --self-test` / grep 2 本 / 終了の条件: PR の CI の `install-windows` | PASS | コマンドは一致（rc=0 ×3）。**終了の条件は未実測**（`gh pr list --head feat/ch37-collector-restart-after-crash --state all` = `[]`、`gh run list --branch …` = `[]`） |
| 8.1 | clippy `--tests` / `ch37-runtime-floor.sh`（訂正後の入口）/ `^fn ch37_` ≥17 / 終了の条件: CI の `collector-windows-runtime` | PASS | コマンドは一致（rc=0。floor は 2 passed、`^fn ch37_` は 25 本）。**終了の条件は未実測**（PR も run も無い） |
| 8.2 | `--test ch37_schedule` / premises P12 の grep | PASS | 一致（rc=0 ×2） |
| 8.3 | 同上 / premises P14 の grep | PASS | 一致（rc=0 ×2） |
| 9.1 | 触ったパスの検査 / `check_scenarios.py` | PASS | 一致（rc=0 ×2。`scenarios: OK`） |
| 11.1 | ch37_launch ≥19 / 全体 / clippy / `check_scenarios.py` | PASS | 一致（rc=0 ×4。ch37_launch はちょうど 19 本） |

前回の処置（R5〜R16）で名前が挙がった試験 10 本は、どれも実在する。8 本は全体の実行のログ（`.superpowers/sdd/logs/20261208-235717-ct.log`）で `... ok` だった。残る 2 本（`ch37_test_support_restores_real_tasks_even_after_a_crash`・`ch37_scheduled_task_restarts_collecting_and_survives_the_task`）は `runtime_windows.rs` に `fn` として在るが、Windows でしか走らないので未実行。

## 手ごとの記録（2 回目）

- 手 1（固定値の独立の再計算）: CI の下限 52（ci.yml:366）を python の `re` で数え直した。`runtime_windows.rs` の属性の塊ごとに `fn` を拾うと、`#[test]` は 52 本で `#[ignore]` は 0 本。`tests/ch37_runtime_floor.rs` の行頭の数え方の結果と一致した（`#![cfg(windows)]` はファイル全体に掛かる 1 つだけで、試験ごとの `#[cfg]` は無い）。ハッシュのような計算で出す期待値はこの差分にも無い
- 手 2（ガードを壊す）: Task 11 の分岐を 3 通りに壊して `cargo test --test ch37_launch` を走らせた。
  - (a) `&& !handoff_ack_is_after(..)` を消す → `ch37_handoff_ack_after_lockless_alive_marker_lets_the_new_one_start` が落ちた（rc=101）
  - (b) 時刻を見ずに「止まった印があれば始める」にする → `ch37_stale_handoff_ack_does_not_hide_a_running_previous_version` が落ちた（rc=101）
  - (c) `>` を `<` に変える → 2 本とも落ちた（rc=101）
  - どれも、戻した後の `git status`/`git diff` は壊す前と同じ
  - この回の差分（`git show --stat 73e62111f`）は launch.rs・update_apply.rs（`ack_path` を `pub` に）・ch37_launch.rs の 3 つだけ。前回壊して確かめたガード（配る組み立ての差し込みの検査・`soak-install.sh` の自己試験）には触れていない。どちらの self-test も rc=0
- 手 3（Scenario と試験）: `check_scenarios.py` は `scenarios: OK`（rc=0）。Q4 の 2 本は `ch37_launch.rs` の 2 本が持つ。Linux の試験が観測しているのは**判定（`decide` の結果）まで**。
  - GIVEN の生存印・止まった印・止まっていた期間の印・正しく止めた印は、Scenario の時刻どおりに置いている。2 本目は「判定の後にロックが外れている」も assert している
  - THEN の「ログに `already_running` の行が無い／1 行足される」と、WHEN の「引数なしで起動する」（引数なし → `Interactive` の対応）は、この 2 本では見ていない。`log_kind` を assert するのは別の試験（ch37_launch.rs:85・148）だけ
  - tasks 11.1 が「Linux で判定を固定する」とこの階層を指定しているので、指摘にはしない。プロセスとして起動したときの観測は 10.1 と `runtime_windows` の側に残る
- 手 4（本人の決定）:
  - Q4: 手 2 の (a)〜(c) で固定されていることを確かめた
  - Q2 の 10 分（`schedule.rs` の `INTERVAL_MINUTES` を "15" に）: 変えると `ch37_schedule_arguments_are_pinned` が落ちた（rc=101）
  - D2 の 3 秒（`ALIVE_WATCH` を 30 秒に）・60 秒（`LOCK_WAIT` を 6 秒に）: 変えるとどちらも `ch37_timing_constants_are_pinned` が落ちた（rc=101。前回の R5 の直しが効いている）
  - Q1・Q3: Linux の試験が固定しているのは `/TR` の文字列だけ（ch37_schedule.rs:32）。窓を持たない起こし方の旗（`DETACHED_PROCESS`。main.rs:108-109）と「タスクが終わっても動き続ける」は、Windows の `runtime_windows.rs` だけが見ている（未実測。見ていない範囲に残す）
- 手 5（`[x]` と実体）: 13 項目の検証コマンドは全部実在し、rc=0 を再現した。`--test` のターゲット `ch37_launch`・`ch37_stop`・`ch37_launcher`・`ch37_schedule`・`st58_pc_update`・`ch37_runtime_floor`（`ch37-runtime-floor.sh` が呼ぶ）は、どれも `tests/*.rs` に実在する。本数はどれも下限以上（11.1 は下限 19 と実体 19 が同じ）。CI に依る終了の条件（7.2・8.1）は PR が無いので未実測
- 手 6（隙間）: 指摘なし。辿ったものは次の 3 つ。
  - **止まった印と生存印の時刻の出所の違い**: `handoff_ack_is_after` は、止まった印の**ファイルの更新時刻**と、生存印の中の**時刻 `at`**（前の版が `Utc::now()` で取ったもの）を比べる。
    - Linux（WSL）: 一時の試験 `tests/zz_probe_q4.rs` で、前の版の形の生存印を書いた直後に `acknowledge_handoff` で止まった印を書いた。間が 0〜2 ms だと、更新時刻が `at` より最大 5.9 ms 前に丸められ、40 回中 39〜40 回 `MaybePreviousVersion` になった。間が 10 ms 以上なら 0 回
    - Windows（本人の PC の NTFS、`%TEMP%`）: 同じ順序（`sync_all` と rename を含む）を `cargo.exe run --release` の一時のプログラムで測った。間 0〜50 ms の 7 通り × 40 回の全部で、止まった印の更新時刻は `at` より後だった（`ack_mtime<=at 0/40`）
    - 製品は Windows でだけ動くので、記録を失う道にはならない。一時の試験と一時のプログラムはどちらも消した（作業ツリーの `git status`/`git diff` は前と同じ、`%TEMP%` に残り無し）
  - **戻しの後の古い止まった印**: 新しい版が動き出さずに戻したとき、止まった印は残る。それでも戻した前の版が見回りのたびに生存印を書き直すので、生存印のほうが新しくなり、今どおり断る（Scenario 2 と同じ形。二重には収集しない）
  - **時計が戻った場合**: 止まった印が残ったまま時計が大きく戻ると、動いている前の版の生存印が止まった印より古く見えうる。ただ、これには「前の版を戻した後」「時計が大きく戻る」「手で新しい版を起こす」の 3 つが重なる必要があり、試していない。実行していないので指摘にはしない
- 手 7（機械が承認した訂正）: 8.1（at 2026-12-08T12:26:07+00:00）を確かめ、`correction-review.md` に書いた。
  - ci.yml の下限を 52 から 36 に戻すと、新しい入口 `./crates/collector-windows/tests/ch37-runtime-floor.sh` は rc=1 で落ちた（`left: [36] right: [52]`、2 本とも FAILED）
  - もう 1 通り、`runtime_windows.rs` の `#[test]` を 1 つ外した場合も rc=1 だった
  - どちらも戻した後の `git status`/`git diff` は壊す前と同じ。結果は「落ちた」。`plan_fix.py check` も rc=0

## code-verify の結論
- 結論: 申告と実測が一致（新しい指摘 0 件。tasks の `[x]` 13 項目の検証コマンドは全部 rc=0 を再現した。8.1 の訂正は壊すと落ちる）
- 確かめた範囲: HEAD d4b15c77a で検証コマンド 24 本を全部走らせた（Linux の `cargo test` 593 本・clippy windows-gnu・自己試験）。Task 11 の分岐を 3 通り壊し、Q2・D2 の値も変えて落ちるのを確かめた。ほかに、止まった印の更新時刻の粗さを Linux と Windows（NTFS）で測る一時の試験、CI の下限の python での数え直し、8.1 の訂正を壊す試し（ci.yml の下限・試験の本数）、前回の処置で名前が挙がった試験 10 本の実在を見た
- 見ていない範囲: 前回の直しの commit（27d58c8aa〜af4ee4913）は、検証コマンドの再実行・値の変異・試験名の実在まで（中身を読み直して壊すことはしていない）。Windows での `runtime_windows.rs` の実行（Q1 の起こし方・Q3 のタスク）、前の版の実行ファイルそのものからの更新、PR の CI（`collector-windows-runtime`・`install-windows`。PR は未作成）、タスクの 72 時間の上限、本人の PC での見え方（10.1・10.2）も見ていない

## security review（8c98940..18bf737）

前回の security review（8c98940..4301c26）の後に入った分（4301c26..18bf737：R9〜R15 の直し・Task 11・CI の下限の検査）を見た。前回の経路はそのまま残っているので繰り返さない。

見た経路:
- 起動の判定 → `handoff_ack_is_after`（launch.rs:144）→ 置き場の止まった印の**更新時刻**だけを読み、中身は読まない → 判定が `Start` / `MaybePreviousVersion` に分かれるだけで、外へは出ない（4: `ch37_handoff_ack_after_lockless_alive_marker_lets_the_new_one_start`・`ch37_stale_handoff_ack_does_not_hide_a_running_previous_version` ok）
- 更新の窓 → `collector_is_running`（update_apply.rs:344）→ 置き場の生存印の JSON を `read_alive` で読み、`lock`・`at` だけで真偽を返す（3）
- 子 → `launch-result-<id>.json` に `Starting` / `Refused{StoppedByUser}` → 親の `window_line`（launcher.rs:140）→ 窓に 1 行。どちらも固定の文言。理由に道（`C:\Users\me\x`）を入れた JSON・余分な欄を持つ `starting` は窓で「不明」になり道は出ない（4: 一時の試験 `zz_sec_probe` を走らせて消した）。id の形の検査（`parse_launch_id`）は前回のまま（4: `ch37_result_file_roundtrip_and_launch_id_is_a_plain_name` ok）
- `Starting` を見た親 → `await_result` の締め切りを `STARTUP_WAIT`（60 秒）だけ延ばす。延ばすのは 1 回だけ（`starting` の旗。launcher.rs:244〜249）なので、同じ利用者が置き場に `Starting` を書き続けても待ちは 70+60 秒で終わる（3）
- `stop` の頼みを読めない → `serve_stop_request`（stop.rs:68）→ ログは `telemetry::line("stop_request_unreadable", None, None, None)` で種別だけ。`anyhow` の context（道を含みうる io エラー）は捨てる（3。4: `ch37_unreadable_stop_request_does_not_end_the_collector` ok）
- 定期起動で止めた印あり → `settle_stopped_by_user`（stop.rs:92）→ ログは `kind=stopped_by_user count=1` の固定の行（main.rs:451〜454）（3）
- 自動起動の台本の書き直し → `refreshes_autostart_script(config_from_env, test_build)`（autostart.rs:69）→ 開発・試験の起動では利用者の台本を書き換えなくなった（入口が狭まる向き）（4: `ch37_dev_and_test_starts_do_not_refresh_the_autostart_script` を含む `cargo test autostart` は前回の code-verify で ok）
- 試験の支え → `TasksOff` / `UserEnv`（tests/support/ch37_proc.rs:654〜748）。前回の R8 の値（`HKCU\Environment` の試験の送り先・置き場）の書き込みは残り、本物のタスクの無効化を `TasksOff` に分けただけ。`task_state` の powershell の `-Command` に入るのは試験が作ったタスク名だけ（2）
- CI の下限の検査 → `ch37_runtime_floor.rs` は `include_str!` でリポジトリの 2 ファイルを読むだけ（3）
- 依存・待ち受け・外への送信先: この範囲の差分に Cargo.toml / Cargo.lock・listen・新しい URL は無い（`git diff --stat 4301c26..HEAD`）（3）

安全の決め手: 新しく足した読み書き（止まった印の更新時刻・生存印の `lock`・`Starting` / `StoppedByUser` の結果・読めない頼み）は、どれも**同じ利用者の置き場のファイル**からしか来ず、外（窓・ログ）へ出るのは固定の文言と自分で名付けた種別だけで、置き場の中身や io エラーの文は出ない —— 確かさ 4。`cargo test -p ashiato-collector-windows --test ch37_launch --test ch37_stop --test ch37_launcher --test ch37_schedule` が 19+7+9+4 本 ok。一時の試験 `zz_sec_probe` で、道を混ぜた結果の JSON 2 通りが窓で「不明」になり `Users` を含まないことを確かめた（実行後に消した。`git status` は前と同じ）
見ていない範囲: Windows での `runtime_windows.rs`・`ch37_proc.rs`（`TasksOff` が殺されたときに本物のタスクを無効のまま残す間と、R8 の `HKCU\Environment` の残り）は走らせていない。前の版の実行ファイルからの実際の更新も見ていない

指摘なし

## /code-review（8c98940..b9f1750）

見た: Claude Code の組み込みの `/code-review`（8 件）。写しは scripts/code_review_record.py

## R19. `stop` can report "stopped" or "not running" while a collector the scheduled task just started keeps running. In the NotRunning branch, the lock from `try_acquire_lock` is a temporary in the `if` condition, so it is released before `stopped-by-user.txt` is written. In the Stopped branch, the mark is written only after the collector's ack. Fix: write `stopped-by-user.txt` while holding the lock (bind it to a variable and keep it until the write ends). For Stopped, write the mark before writing the request, and remove it on NotStopped.
- 成果物: crates/collector-windows/src/stop.rs:135
- 根拠: No collector is running and the user runs `stop`. stop takes the lock and releases it. Before the mark is written, the 10-minute scheduled task fires: gate sees no mark, the child takes the lock, `settle_stopped_by_user` finds no mark and collection starts. stop then writes the mark and prints "動いていません", but a collector is running. The same thing can happen in the Stopped path, between the ack and the mark write. This is the R9 race fixed on the child side, reintroduced on the stop side.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D7 —— run_stop の「動いていない」枝はロックを `if let Some(_lock)` で枝の終わりまで持って印を書く。動いているときは頼みより先に印を書き、止まったのを見た後にもう一度書き、止まらなかったら自分が書いた印だけを消す。試験 ch37_stop_writes_the_mark_before_the_collector_stops（前の stop.rs では落ちる）・ch37_stop_not_running_holds_the_lock_while_writing_the_mark・ch37_unanswered_stop_keeps_an_earlier_mark
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R20. The scheduled task is created with plain `schtasks /Create /SC MINUTE` and keeps Task Scheduler's defaults: DisallowStartIfOnBatteries=true and StopIfGoingOnBatteries=true. On a laptop running on battery, the restart after a crash never fires. Fix: register through `/XML` with `DisallowStartIfOnBatteries`/`StopIfGoingOnBatteries` set to false, or change those settings after registering (e.g. PowerShell `New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries`).
- 成果物: crates/collector-windows/src/schedule.rs:37
- 根拠: On a laptop on battery the collector is killed abnormally. The `--scheduled` task does not start while on battery, so collection stays stopped until AC power is connected or the user logs on again. The CH37 goal of "restart after a crash" fails on battery.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D10 —— タスクを `schtasks /Create /F /TN <名前> /XML <一時ファイル>` で登録し、中身（schedule::task_xml）は今の形〔10 分ごと・conhost.exe --headless・利用者を書かない〕に DisallowStartIfOnBatteries=false・StopIfGoingOnBatteries=false を足した。試験 ch37_scheduled_task_runs_on_battery_every_ten_minutes（Linux）と、ch37_collecting_registers_the_scheduled_task に登録したタスクの 2 つの設定の assert を足した（Windows。CI の collector-windows-runtime が確かめる。この席では Windows で試しのタスクを作る操作が許されず走らせていない）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 3 @240b8a1006a85a27589b3e79a3220ad8224b2c67）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）

## R21. The alive marker is no longer deleted when the collector is not running, so `wait_for_alive` can be satisfied by an old alive marker. `wait_for_alive` only checks `version == latest` and that the marker is less than 60 seconds old. If an alive marker for the same version from before the spawn is still there, the update is judged successful even if the new version never started. Fix: record the time just before the spawn and make `wait_for_alive` accept only `alive.at` after it. Alternatively, move the alive marker aside before the spawn, after the start decision has read it.
- 成果物: crates/collector-windows/src/update_apply.rs:197
- 根拠: The new version from an earlier attempt writes alive (version=latest) and crashes within 60 seconds. The user retries the update: `collector_is_running` is false, so the alive marker is kept. The new spawn fails immediately (e.g. `exclusions_invalid`), but `wait_for_alive` sees the old marker and returns true. The autostart script is rewritten to the new version, old versions are deleted, and no rollback happens.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D6 —— wait_for_alive に since〔新しい版を起こす直前の時刻〕を足し、それより前に書かれた生存印を数えない。試験 update_apply::tests::ch37_update_does_not_count_an_alive_marker_written_before_the_spawn。比べるのは秒まで（時刻を秒までしか書かない書き手が起こした同じ秒に書いた印を落とさない。秒で切らないと st58_pc_update_replaces_twice_and_keeps_only_the_two_latest_versions が落ちた）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## R22. A pre-CH37 updater starts the staged new version without `--collect`. The new version then acts as the launcher and starts a DETACHED collector child. If the update times out, the old updater's `child.kill()` kills only the launcher; the detached collector keeps running, and `spawn_previous_collector` starts the previous version too. In addition, the staged child runs `refresh_autostart_script` before the start decision, so the autostart script already points at the unconfirmed staged exe. Fix: when the parent is an updater (or `ASHIATO_STATE_DIR`/`ASHIATO_DEVICE_ID` is set without arguments), collect in this process. Also do not refresh the autostart script when running from the versions folder, or refresh it only after a successful start.
- 成果物: crates/collector-windows/src/main.rs:82
- 根拠: During the first update from an old version to the CH37 version, the new version's startup takes longer than 60 seconds. The old updater kills the launcher only and starts the old version. The new version's collector and the old lockless version then collect together (records rewritten or lost), and the autostart script points at the staged exe it is meant to roll back from.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D3 —— 引数なしで、置き場の versions の中の実行ファイルが ASHIATO_STATE_DIR と ASHIATO_DEVICE_ID を環境変数で受けて起こされたら、前の版の更新の窓が起こした新しい版とみなし --update と同じ更新の起動としてこのプロセスで収集する（launcher::started_by_previous_updater・start_kind）。自動起動の台本の書き直しは最初の生存印を書けた後に移した。試験 ch37_new_version_started_by_a_previous_updater_collects_here_as_an_update
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R23. When the first `write_alive` fails, the error becomes `RunError::Other` through `.into()`. No launch result and no notice are produced. The process holds the lock and has written `Starting`, but exits without a result, so the launcher shows "起動できませんでした（不明）" and a manual start gets no failure notice. Fix: map it to `RunError::Start(error_kind(&e), e)` like the other startup failures.
- 成果物: crates/collector-windows/src/main.rs:620
- 根拠: Writing `update-alive.json` in the state folder fails (permissions, or another process has it open). A manual start shows neither the spec's "起動できませんでした（理由）" notice nor a reason; the window only shows "不明".（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 —— 最初の write_alive の失敗を RunError::Start("state_dir_unavailable") にし、結果のファイルと手での起動の通知を出す（種別は判定でロックを開けないときと同じ）。試験 ch37_manual_start_that_cannot_write_the_alive_marker_notifies_the_failure（Windows。CI の下限を 53 に上げた）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R24. If `acknowledge_stop` fails after `rt.stop()`, the collector has already stopped, but `stop` keeps waiting for the ack. After 30 seconds it prints "止まりませんでした", exits with code 1, and never writes `stopped-by-user.txt`. Fix: when the ack cannot be written, write the stop mark from the collector side, or treat "lock can be taken" as stopped in run_stop's wait loop.
- 成果物: crates/collector-windows/src/stop.rs:87
- 根拠: Writing `stop-request.ack.json` fails. The collector stops collecting and exits, but `stop` reports a failure and leaves no mark, so the scheduled task restarts the collector within 10 minutes even though the user stopped it on purpose.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D7 —— run_stop の待ちの間にロックが取れるようになれば、止まった印が来なくても収集のプロセスは終わったと読み「止めました」にして、わざと止めた印を残す。試験 ch37_stop_treats_a_released_lock_as_stopped_without_an_answer（前の stop.rs では 10 秒待って落ちる）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R25. When the launcher times out, it calls `remove_result` and exits. If the child writes `Started` afterwards, `launch-result-<id>.json` stays in the state folder, and files pile up with each launch. Fix: have the collector delete its result file after a set time, or delete old `launch-result-*.json` files at startup.
- 成果物: crates/collector-windows/src/main.rs:128
- 根拠: Every time startup is slow (TimedOut), a leftover `launch-result-*.json` builds up in the state folder.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D8 —— 起こした側は起こす前に、10 分〔RESULT_KEEP。待つ最長 70 + 60 秒より長い〕より古い launch-result-*.json を消す（launcher::remove_stale_results）。試験 ch37_stale_launch_results_are_removed_before_the_next_launch
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R26. The scheduled-start gate (`gate`) calls `try_acquire_lock`, which creates `collector.lock` (and the folder) with `create(true)`. This goes against the spec rule that a scheduled start must check the idle conditions "before writing any file to the state folder". Its momentary lock also briefly blocks an Interactive start, or a `--scheduled` child that skips the wait. Fix: open the file without creating it (no `create(true)`); if it does not exist, treat it as not running.
- 成果物: crates/collector-windows/src/schedule.rs:102
- 根拠: In a state folder made by a version before CH37, the scheduled-start check alone creates `collector.lock`. A `--scheduled` child that sees the lock held by gate or `stop` at the same moment wrongly concludes `already_running` and exits.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D11 —— launch::lock_is_held を足し、定期起動の gate は collector.lock を作らずに見る（ファイルが無ければ誰も持っていない）。試験 ch37_scheduled_gate_idles_in_three_cases_and_creates_nothing_first に「進むときもロックのファイルを作らない」を足した（前の schedule.rs では落ちる）
- 判定: ADDRESSED（re-review 2 @8f568334a425008fb6490741397d90acec4a9d88）
- 判定: ADDRESSED（re-review 3 @240b8a1006a85a27589b3e79a3220ad8224b2c67）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）

## settle_review（re-review 2 @8f56833）: 処置の直しが新しく壊したもの

## R27. P14 は「登録したタスクの XML に ExecutionTimeLimit は無い（既定の 72 時間）」と書く。R20 の直しで登録は /XML 経由になり、schedule.rs:97 が PT72H を明記するようになったので、確かめた事実の記述が今の登録の形と食い違う。
- 成果物: openspec/changes/ch37-collector-restart-after-crash/premises.md
- 根拠: openspec/changes/ch37-collector-restart-after-crash/premises.md:23（re-review 2 の New Breakage。Minor）
- kind: technical
- 処置: fixed premises.md —— premises.md の P14 の結果を「確かめた当時の登録（`/SC MINUTE`）の XML に ExecutionTimeLimit は無く既定の 72 時間で、今の登録（`/XML`。R20）は同じ値 PT72H を明記する」に直した（確かさ 4 の grep は今も一致）
- 判定: ADDRESSED（re-review 3 @240b8a1006a85a27589b3e79a3220ad8224b2c67）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## R28. 判定は「引数が 1 つ以下・環境変数が 2 つ・exe が versions 内」だけ。CH37 より前の形の自動起動の台本（--autostart なし。環境変数を set して versions 内の exe を起こす）も、1 回目の起動に限り更新の起動と読まれる。D9 の前の版の断りを通り、止まった印も消す。台本は最初の生存印の後に書き直されるので 1 回限りで、害は小さい。
- 成果物: crates/collector-windows/src/launcher.rs (started_by_previous_updater)
- 根拠: crates/collector-windows/src/launcher.rs (started_by_previous_updater)（re-review 2 の New Breakage。Minor）
- kind: technical
- 処置: fixed D3 —— 再現した: 前の版の更新の窓は新しい版の生存印を見てから台本を前の形（`--autostart` なし・versions 内の exe）で書き直すので、新しい版の書き直しと競ると次のログオンの起動が判定に当たる。前の版の更新の窓は起こす直前に生存印を必ず消し、前の版が止まる前に書き直す印は `lock` を持たないので、started_by_previous_updater に「`lock: true` の生存印が無い」を足した（ロックを持つ版が収集した後の台本からの起動は当たらない）。試験 ch37_previous_form_autostart_script_after_a_locking_version_is_not_an_update_start を足した（直しを外すと落ちる）
- 判定: ADDRESSED（re-review 3 @240b8a1006a85a27589b3e79a3220ad8224b2c67）

## R29. 登録するタスクの XML は ExecutionTimeLimit=PT72H を明記する。R7 の Scenario は「起こしたプロセスがすぐ終わるか PT0S」を求めるので、PT72H のままタスクが走り続ける形になると試験は落ちる。今の conhost 経由の形ではすぐ終わるので問題は出ないが、P14 の記述と合わせて意図を書いておくとよい。
- 成果物: crates/collector-windows/src/schedule.rs
- 根拠: crates/collector-windows/src/schedule.rs:97（re-review 2 の New Breakage。Minor）
- kind: technical
- 処置: fixed D10 —— schedule.rs の task_xml の doc に、PT72H をわざと書く理由（`--scheduled` の起動はすぐ終わるので上限で収集は終わらされない。P14）と、定期起動のプロセスが自分で収集する形（D10（仮）の反転条件・Task 8.3）に替えるときは PT0S にすることを書いた
- 判定: ADDRESSED（re-review 3 @240b8a1006a85a27589b3e79a3220ad8224b2c67）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）

## final review（8c98940..709b4ca）

final reviewer（superpowers:requesting-code-review の code-reviewer.md）の指摘。HEAD で `cargo test -p ashiato-collector-windows` は rc=0（lib 511・ch37_launch 19・ch37_launcher 12・ch37_runtime_floor 2・ch37_schedule 5・ch37_stop 11・st57 25・st58 16。runtime_windows は Linux で 0 本）。判定は With fixes（R30 を直し、R31 の CI が緑になることが条件）。

## R30. 動いていないときの `stop` は窓に「動いていません」だけを出し、spec の「動いていません。次に手で起動するまで、定期起動からは起こしません」を出さない。Windows の試験は `||` で短い文も通すので、このずれが隠れている
- 成果物: crates/collector-windows/src/stop.rs / crates/collector-windows/src/main.rs / crates/collector-windows/tests/runtime_windows.rs
- 根拠: stop.rs:120-126 の `StopOutcome::message` は NotRunning で「動いていません」を返し、main.rs:40 はそれだけを窓に書く。長い文（stop.rs:26 `NOT_RUNNING_TEXT`）は `stopped-by-user.txt` の中身にしか書かれない。spec desktop-collection:228（Requirement の本文）と :267（Scenario「動いていないときに stop を走らせても、定期起動から起こさない」の THEN）は窓の文を長い文に決めている。runtime_windows.rs:2603-2607 は `contains(長い文) || contains("動いていません")` なので短い文でも通る。Linux の ch37_stop.rs:61-63 が見ているのはファイルの中身で、窓の文ではない。Task 8 の F5 は「冗長」として Minor にしていた（確かさ 4）
- kind: technical
- 提案: NotRunning のときは窓に長い文を出す（Stopped を揃えるかは spec の「止めました」に合わせて決める）。試験の `||` を外し、長い文の一致で固定する。Linux でも窓の文（標準出力）を固定する
- 処置: fixed D7 —— StopOutcome::message の NotRunning を長い文（NOT_RUNNING_TEXT「動いていません。次に手で起動するまで、定期起動からは起こしません」）にした（main.rs は message() をそのまま窓に出す）。runtime_windows.rs の `||` を外して長い文の一致で固定し、Linux の ch37_stop_when_not_running_touches_no_marker で message() を長い文に固定した（前の stop.rs では落ちる）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R31. HEAD の Windows 実行時試験（53 本）は一度も走っていない。premises P8（管理者でなくても登録できる）の根拠は R20 より前の `/SC MINUTE` の形のままで、`/XML` の登録が管理者でない利用者で通るかはどこでも確かめていない
- 成果物: openspec/changes/ch37-collector-restart-after-crash/premises.md / openspec/changes/ch37-collector-restart-after-crash/tasks.md
- 根拠: premises.md:17（P8）の結果は「昇格していない権限で `schtasks /Create` が通り」で、確かめたのは 2026-12-08 の `/SC MINUTE` の形。R20 で登録は `/XML`（schedule.rs の task_xml、UTF-16 の XML）に変わり、R27 は P14 だけを直した。evidence.jsonl の 8.1 は本数の grep で、runtime_windows を実行した記録は無い。Windows での最後の実行は 12-08 19:59（`/tmp/ch37-d.log`）で、その後に足した R20・R22（`--collect --update`）・R23・D16 の TasksOff・R7 の 90 秒待ちは Windows で走っていない。CI の runner は昇格した管理者で走る（Task 8 の ⚠️）ので、CI が緑でも管理者でない利用者の登録は確かめられない。登録に失敗してもログ `schedule_register_failed` が 1 行出るだけで収集は続くため、主機能（落ちた後に戻す）が黙って無いままになりうる（確かさ 4。害の見込みは 2）
- kind: premise
- 提案: P8 の結果を `/XML` の形で確かめ直すか「`/XML` では未確認」と書き直す。tasks.md 10.1（確認バッチ）に「管理者でない本物の PC で `schtasks /Query /TN ashiato-collector` にタスクがあり、collector.log に `schedule_register_failed` が無い」を足す。PR の CI の `collector-windows-runtime`・`install-windows` が緑になることを merge の条件にする（8.1・7.2 の終了の条件）
- 処置: rejected: 再現して確かめた —— 2026-12-09 に昇格していない権限（whoami /groups: 整合性 Medium・Administrators は拒否のみ）から、schedule.rs の task_xml/task_xml_bytes が作る今の XML で使い捨ての名前に `schtasks /Create /F /TN ashiato-ch37-p8-check /XML <ファイル>` が rc=0（「正しく作成されました」）で通り、`/Query /XML` は LogonType=InteractiveToken・RunLevel なし・PT10M・conhost.exe --headless "<exe>" --scheduled（直後に /Delete）。/XML の登録が管理者の昇格なしで通らないという害は起きない。P8 の結果を /XML の形の実測に書き直し（管理者のグループに居ない利用者そのものは未確認と明記）、tasks.md 10.1 に「schtasks /Query にタスクがあり collector.log に schedule_register_failed が無い」を足した。HEAD の Windows 実行時試験は 8.1・7.2 の終了の条件（PR の CI の collector-windows-runtime・install-windows が緑）として流れの中で走る（この席の時点で PR が無いのは流れどおり）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## R32. 窓を持たない収集のプロセス（DETACHED_PROCESS）では、ctrlc の終了の合図の handler にログオフ・シャットダウンの合図が届かず、`rt.stop()`（engine.flush・`clean-stop.txt`）が走らないまま終わりうる。design にこの変化の検討が無い
- 成果物: crates/collector-windows/src/main.rs / openspec/changes/ch37-collector-restart-after-crash/design.md
- 根拠: main.rs:636-639 の `ctrlc::set_handler`。ctrlc（features `termination`）はコンソールにつながったプロセスにしか合図が届かない。CH37 で収集は `creation_flags(0x0000_0008 | 0x0000_0200)`（main.rs:130）で窓を持たないプロセスになった。記録は次の起動で `close_previous` が閉じるので失うのは最後の保存からの分だけだが、`clean_stop` の付き方が前の版と変わりうる。前の版（`start /min` の窓）で合図が実際に届いていたかは確かめていない（確かさ 2）
- kind: technical
- 提案: Windows でログオフ時の扱いを確かめるか、design に変化と受け入れる理由を 1 行書く
- 処置: fixed D8 —— design D8 に、窓を持たない収集のプロセスには終了の合図が届かずログオフ・シャットダウンで rt.stop() が走らないことと、受け入れる理由（前の版も user32 を読むコンソールのプロセスにはログオフ・シャットダウンの合図が届かない見込み〔確かさ 2〕・失うのは最後の保存からの分・lock: true の生存印なら clean-stop.txt を見ずに始めるので断られない）と反転条件を書いた。main.rs の ctrlc の handler に同じ注釈
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R33. `stop` の 30 秒の締め切りで、最後に止まった印を見てから頼みを消すまでの間に収集が止まると、「止まりませんでした」・rc=1 になり、自分が書いた `stopped-by-user.txt` も消す（Task 4 F2 が未処置）
- 成果物: crates/collector-windows/src/stop.rs
- 根拠: stop.rs:186-191。締め切りの枝は頼みを消して `clear_stopped_by_user` して NotStopped を返し、その直前の確認と消すまでの間に収集が頼みを取って止まった場合を見直さない。結果、10 分以内に定期起動が起こし直す。間は 50ms ほどで稀（確かさ 3）
- kind: technical
- 提案: 頼みを消した後に、止まった印とロックをもう一度見て、止まっていれば Stopped にする
- 処置: fixed D7 —— run_stop の締め切りの見回りで、頼みを**先に**消してから止まった印とロックを見るように並べ替えた（見てから消すまでの隙で止まっても「止めました」にし、印を消さない）。試験 ch37_stop_that_stops_right_at_the_deadline_reports_stopped（締め切りの直前にロックを手放す。前の並びでも通る —— 隙は 1 回の見回りの中にあり、試験で差し込めない）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R34. `clear_stopped_by_user` は削除の失敗を `let _` で捨てる。NotFound 以外で消せないと印が残り、定期起動は黙って起こさないままになる（Task 4 F4 が未処置）
- 成果物: crates/collector-windows/src/stop.rs
- 根拠: stop.rs:86 `let _ = std::fs::remove_file(path(state_dir, STOPPED_BY_USER));`（確かさ 3）
- kind: technical
- 提案: NotFound 以外の失敗はログに 1 行残す
- 処置: fixed D11 —— clear_stopped_by_user は印が無い・消せたら true、無いこと以外で消せなければログ stopped_by_user_clear_failed を 1 行残して false を返す。試験 ch37_clearing_the_stop_mark_reports_a_failure_other_than_absence（同じ名前のフォルダで消せない）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R35. 起動できなかったとき、窓に 1 行でなく 2 行出る。spec は結果を窓に 1 行（Task 5 F2 が未処置）
- 成果物: crates/collector-windows/src/main.rs
- 根拠: main.rs:132 の spawn の失敗の `?` と、main.rs:185 付近の `window_line` の後の `bail!` で main が `Err` を返し、`Error: …` がもう 1 行出る（確かさ 4）
- kind: technical
- 提案: 窓に書いた後は終了コードだけで終える（`std::process::exit(1)` など）。2 行目が出ないことを試験で固定する
- 処置: fixed D8 —— launch_collector は spawn（と current_exe）の失敗で窓に window_line(None) の 1 行だけ出して exit(1)、結果が始めた・断った以外のときも Err を返さず exit(1) で終える（`Error: …` の 2 行目を出さない）。runtime_windows の ch37_manual_start_failure_notifies_the_reason_kind に「起動できの文が 1 回・Error が無い」、R23 の試験に「Error が無い」を足した（Windows の CI が走らせる）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R36. 判定の結果を受ける match が受け皿 `_ => StartOutcome::AlreadyRunning` のままで、`Decision` に変種が増えると黙って「もう動いています」になる（Task 2 F2 が未処置）
- 成果物: crates/collector-windows/src/main.rs
- 根拠: main.rs:512（確かさ 4）
- kind: technical
- 提案: 受け皿を外し、変種を全部書く
- 処置: fixed D9 —— run の判定の match から受け皿を外し、Decision の 4 つの変種を全部書いた（Start は Ok、断る 3 つは対応する StartOutcome の Err）。変種が増えるとコンパイルが落ちる
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R37. `scheduled_is_idle` は台本の読みの失敗を `.ok().flatten()` で捨て、既定の置き場を見に行く。既定でない置き場の利用者では `NeverCollected` になり、ログも無いまま定期起動が効かない。関数の doc（読めないときは通常の起動へ進める）とも食い違う（Task 6 F1 が一部未処置）
- 成果物: crates/collector-windows/src/main.rs
- 根拠: main.rs:190-193（doc は :190、`read_startup_script(channel).ok().flatten()` は :193）。稀（確かさ 3）
- kind: technical
- 提案: 台本を読めないときは doc どおり通常の起動へ進めるか、少なくともログに 1 行残す
- 処置: fixed D11 —— 判定を schedule::scheduled_idle に移し、自動起動の台本を読めないとき（と置き場・ロックを読めないとき）は何もしない側に倒さず None（通常の起動へ進み、Config::from_launch が理由を出す）にした。main の scheduled_is_idle はそれを呼ぶだけ。試験 ch37_scheduled_start_proceeds_when_the_autostart_script_cannot_be_read（台本が読めたら既定の置き場で NeverCollected、読めなければ None）
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R38. 文書が今の実装からずれている
- 成果物: crates/collector-windows/README.md / openspec/changes/ch37-collector-restart-after-crash/premises.md / openspec/changes/ch37-collector-restart-after-crash/tasks.md
- 根拠: (1) README:69 の「次に手で起動するまで」—— 印を消すのは手での起動・自動起動・更新の 3 つ（Task 9 F2 が未処置）。(2) premises P11 は本文に「試していない」と書きながら確かさ 4（Task 8 F3）。(3) premises P12 は前提（窓が一瞬出る）が当たっていたのに「外れた」と書く（Task 8 F2）。(4) tasks.md 6.1 が `/SC MINUTE /TR` の形のまま（R20 で `/XML`）。(5) tasks.md の Global Constraints の名前の一覧に `launcher.rs`・`start_notice.rs` とログの種別 `stopped_by_user`・`stop_request_unreadable`・`previous_updater_start`・`autostart_refresh_failed` が無い（Task 5 F4・Task 6 F4）（確かさ 4）
- kind: technical
- 提案: それぞれ今の実装に合わせて書き直す
- 処置: fixed premises.md —— (1) README の「次に手で起動するまで」を「手で起動するか、ログオンの自動起動か更新で収集を始めるまで」に。(2) P11 の確かさを「2（前提そのものは試していない。選んだ形で窓が開くことは 4）」に。(3) P12 を「当たった（窓が作られた）ので conhost --headless を介する形へ替えた」に。(4) tasks.md 6.1 の文を /XML の登録の形に（検証の行は変えていない）。(5) Global Constraints の名前の一覧に launcher.rs・start_notice.rs とログの種別 stopped_by_user・stop_request_unreadable・previous_updater_start・autostart_refresh_failed（とこの回に足した stopped_by_user_clear_failed・update_lock_unreadable）を足した。8.2・8.3 の P12・P14 の grep は今も rc=0
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## R39. Q4 の枝（`handoff_ack_is_after`）は R22 の後、本番の道では通らなくなった。試験は `Interactive` で判定を固定していて本番の道を見ていない。注釈「ただし止まった印が…」は `--update` の例外に読める（Task 11 F2 を含む）
- 成果物: crates/collector-windows/src/launch.rs
- 根拠: launch.rs:183-189。前の版の更新の窓が起こす新しい版は R22 で `StartKind::Update` になり、`handoff_ack_is_after` に来る前に Update の例外で始まる。試験 `ch37_handoff_ack_after_lockless_alive_marker_lets_the_new_one_start` は `Interactive`。本人の決定（新しい版は断らずに始める）は R22 の道で満たされているので害は無い（確かさ 3）
- kind: technical
- 提案: 注釈を分け、Q4 の決定を主に守っているのが R22 の道だと書く。R22 の道（`started_by_previous_updater` → Update）で Q4 の Scenario を固定する試験があるかを確かめ、無ければ足す
- 処置: fixed D9 —— launch.rs の注釈を分け、Q4 の決定を本番で主に守っているのは R22 の道（started_by_previous_updater → 更新の起動の例外）で、handoff_ack_is_after は更新の起動に当たらない形で起こされたときの備えだと書いた。Scenario の試験 ch37_handoff_ack_after_lockless_alive_marker_lets_the_new_one_start に、同じ置き場の状態から started_by_previous_updater → start_kind → launch_kind が Update になり decide が Start を返す本番の道を足した
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## R40. 更新の窓まわりの小さな残り（Task 7 F2・F3・F4 が未処置）
- 成果物: crates/collector-windows/src/update_apply.rs
- 根拠: update_apply.rs:357-361。(F2) `try_acquire_lock` の Err を記録せずに「動いていない」へ倒す。(F3) 「動いていないときは生存印を残す（D6）」を固定する試験が無い（R21 の前提）。(F4) `alive_path().parent()` の回り道が残る（確かさ 3）
- kind: technical
- 提案: Err はログに残す。D6 の挙動を試験で固定する。回り道は置き場の path を直接使う
- 処置: fixed D6 —— (F2) collector_is_running は try_acquire_lock の Err をログ update_lock_unreadable に 1 行残す。(F3) 頼む部分を request_handoff_if_running に切り出し、試験 ch37_update_keeps_the_alive_marker_when_the_collector_is_not_running で「動いていなければ生存印を残し頼みを書かない・動いていれば消して頼む」を固定した。(F4) alive_path().parent() の回り道をやめ layout.state_dir を直接使う
- 判定: ADDRESSED（re-review 4 @05c4651e6b3151c17c676ed427c121d33fdf7777）

## settle_review（re-review 4 @05c4651）: 処置の直しが新しく壊したもの

## R41. ch37_stop_that_stops_right_at_the_deadline_reports_stopped は前の並びでも通る（report.md:122 が認めている）ので、R33 の並べ替えの回帰を守らない。
- 成果物: crates/collector-windows/tests/ch37_stop.rs
- 根拠: crates/collector-windows/tests/ch37_stop.rs:1905（re-review 4 の New Breakage。Minor）
- kind: technical
- 処置: fixed D7 —— run_stop の見回り 1 回（応答があるか・ロックが取れるか）を `observe` として差し替えられる `run_stop_observing` に分け（本番の `run_stop` は既定の見回りを渡すだけ）、試験 ch37_stop_that_stops_right_at_the_deadline_reports_stopped を「頼みが消えた後に見れば止まっている」収集で書き直した。締め切りの見回りを前の並び（見てから頼みを消す）に戻すと `left: NotStopped right: Stopped` で落ちることを確かめた
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R42. 収集が stop と無関係に落ちたとき、頼みの応答が無くてもロックが取れれば「止めました」にして印を残す。「止まった」と「落ちていた」を区別しない。利用者が止めたかったという意図には合うので害は小さい。
- 成果物: crates/collector-windows/src/stop.rs
- 根拠: crates/collector-windows/src/stop.rs:run_stop（gone 判定）（re-review 4 の New Breakage。Minor）
- kind: technical
- 処置: fixed D7 —— 応答が無いままロックが外れたとき、正しく止めた印 `clean-stop.txt` があれば（rt.stop() の後に応答だけ書けなかった。R24）「止めました」、無ければ新しい結果 `EndedWithoutStopping`（窓に「収集アプリは止める前に終わっていました（正しく止めた印がありません）。次に手で起動するまで、定期起動からは起こしません」、終了コード 0、わざと止めた印は残す）にした。収集のプロセスは起動のたびに clean-stop.txt を読んで消す（runtime.rs:463）ので、あれば今の回の印。試験 ch37_stop_tells_apart_a_collector_that_had_ended_without_stopping を足し、R24 の試験は rt.stop() の代わりに印を書いてから手放す形にした
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R43. R7・R20・R23・R30・R35 の Windows 専用の assert はどれも未実行で、PR の CI の collector-windows-runtime が最初の実行になる。
- 成果物: crates/collector-windows/tests/runtime_windows.rs
- 根拠: crates/collector-windows/tests/runtime_windows.rs:2456（re-review 4 の New Breakage。Minor）
- kind: technical
- 処置: rejected: 欠陥でなく、未実行のまま merge されることも無い。ci.yml:102 の windows の判定は `^crates/` の変更で true になり、collector-windows-runtime（ci.yml:327・362 で runtime_windows を直列に走らせる）がこの PR で必ず走る。merge gate（.harness2/scripts/merge_gate.sh:101 の ci_wait.py）は head の全 workflow の run を待ち、赤なら通さない。runtime_windows.rs を変えて「実行済み」にはできない。この席で利用者の PC の Windows 側で走らせると本物の前景の窓・入力・タスクスケジューラを触る（R31 の根拠のとおり本物のタスクを無効にして戻す処理を含む）ので、人間のいないこの段では走らせず、CI の windows-latest を最初の実行にする
- 判定: ADDRESSED（re-review 5 @3e2a5579369416c815a8cb22e0bf09c6993a4122）

## final review（8c98940..1a7c84b）

2 回目の final review。final reviewer（superpowers:requesting-code-review の code-reviewer.md）の指摘。709b4ca..HEAD の差分は全部読み、ブランチ全体は 3 回に分けて読んだ。HEAD で `cargo test -p ashiato-collector-windows` は rc=0（lib 512・ch37_launch 19・ch37_launcher 12・ch37_runtime_floor 2・ch37_schedule 6・ch37_stop 14・st57 25・st58 16。runtime_windows は Linux なので 0 本）。`cargo clippy --target x86_64-pc-windows-gnu --all-targets -D warnings` も rc=0。Windows の実行時試験（53 本）は今も一度も走っていない（R43 のとおり CI が最初の実行になる）。判定は With fixes（R44・R45 を直し、`collector-windows-runtime`・`install-windows` が緑になることが条件）。

## R44. R33 の直しは隙の一部しか塞いでいない。`stop` の締め切りの時点で、収集が頼みを受け取って止まる途中（`rt.stop()` の中の `send()`）なら「止まりませんでした」・rc=1 を出し、わざと止めた印を消す。収集はその後に止まり、10 分以内に定期起動が起こし直す
- 成果物: crates/collector-windows/src/stop.rs
- 根拠: stop.rs:229-252（締め切りの枝）。収集は頼みを受けた時点で `take_stop_request` が `stop-request.json` を消し、`rt.stop()` を終えてから応答を書く。runtime.rs:631-655 の `stop_at` は `mark_clean_stop` の後に `send()`（`GET /contract`。接続 10 秒・要求 30 秒の時間切れ）を呼ぶので、送り先が返事をしないと最長およそ 30 秒かかる。締め切りに収集が `send()` の中にいると、`remove_file(REQUEST)` は NotFound で無視され、見回りは「ロックあり・応答なし」で Running と読み、NotStopped と `clear_stopped_by_user` になる。R33 の「50ms の隙」とは別物で、隙の長さは `send()` の長さそのもの。design D7 の反転条件「30 秒で止まらない例が出たら延ばす」は待ちの長さの話で、印を消して起こし直される結末には触れていない（確かさ 3）
- kind: technical
- 提案: 締め切りで頼みのファイルが既に無かった（`remove_file` が NotFound、または前の見回りで既に消えていた）なら、収集が頼みを受けて止まる途中と読む。印を消さずに `send` の最長ぶん追加で待つか、印を残したまま別の結果にする。頼みが残っていたときだけ、今どおり NotStopped にして印を消す。この分岐を `run_stop_observing` の試験で固定する
- 処置: fixed D7 —— 締め切りの見回りで頼みを消すとき、既に無かった（NotFound。収集が頼みを受けて止まる途中）なら、窓は spec の「30 秒のうちに止まらなければ…止まりませんでした」どおり NotStopped・終了コード 1 のまま、わざと止めた印は消さないようにした（stop.rs の `accepted`）。待ちを 30 秒より延ばす案は spec の「最長 30 秒」と食い違うので採らない。印を残すのは spec の「動いているかに依らず stop は印を残す」とも合う。試験 ch37_stop_keeps_the_mark_when_the_collector_took_the_request_but_is_still_stopping を足し、`!accepted` を外すと落ちることを確かめた。design D7 に書いた
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R45. R42 の直しは、spec に無い利用者向けの結果（`EndedWithoutStopping`。窓の文「収集アプリは止める前に終わっていました（正しく止めた印がありません）…」と終了コード 0）を足した。この振る舞いは design D7（仮）にしか書かれていない
- 成果物: crates/collector-windows/src/stop.rs / openspec/changes/ch37-collector-restart-after-crash/specs/desktop-collection/spec.md / openspec/changes/ch37-collector-restart-after-crash/design.md
- 根拠: stop.rs:27-28,131-152,240-245、design.md:122。spec desktop-collection の stop の Requirement（spec.md:156）が決めているのは「止まったのを最長 30 秒待って『止めました』・終了コード 0」と「止まらなければ『止まりませんでした』」の 2 つだけ。3 つ目の窓の文とその終了コードは、spec の Requirement・Scenario にも docs/changes/CH37.md にも無い（grep 0 件）。観測できる振る舞いが design にだけあると、archive したときに正典の spec に残らない（確かさ 4）
- kind: technical
- 提案: spec の stop の Requirement に 1 文と Scenario を足す（「応答が無いままロックが外れ、正しく止めた印も無ければ、窓に…と出して終了コード 0。わざと止めた印は残す」）。またはこの結果をやめて spec どおり「止めました」に戻し、R42 は害が小さいとして rejected にする
- 処置: fixed D7 —— spec の stop の Requirement に IF の 1 文（応答が無いままロックが外れ、頼みより後の正しく止めた印も無ければ、窓の文・終了コード 0・印を残す）と Scenario「stop の前に終わっていた収集アプリは、止めたと出さない」を足し、試験 ch37_stop_tells_apart_a_collector_that_had_ended_without_stopping に Scenario の印を付けて窓の文を逐語で固定した。導出元に R42・R45 を足した
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R46. R37 の直しの注釈「（台本を読めないときは）通常の起動へ進み、そちらが理由を出す」は、定期起動では当たらない
- 成果物: crates/collector-windows/src/schedule.rs / crates/collector-windows/src/main.rs
- 根拠: schedule.rs:171-174、main.rs:196-197。`scheduled_idle` が None を返した後、`Config::from_launch` は同じ `read_startup_script` で Err になり、`init_logging` より前に `?` で終わる。理由は窓を持たない conhost（`--headless`）の stderr にしか出ず、ログに残らない。どの起動でも収集できない場面なので、振る舞いは直す前と同じで害は無い（確かさ 4）
- kind: technical
- 提案: 注釈を実際に合わせて直す。または、定期起動の枝で読めなかったことをログに 1 行残す
- 処置: fixed D11 —— schedule.rs の `scheduled_idle` と main.rs の `scheduled_is_idle` の注釈を実際に合わせた（台本を読めないときは設定の読みも同じ理由で落ちてログを作る前に終わり、理由は stderr だけに出て定期起動では見えない。どの起動でも収集できない場面で、振る舞いは変わらない）
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）
- 判定: ADDRESSED（re-review 11 @057b65f029bb1a3548e6702f0c6be25e63e06804）

## R47. Task 7 F1 が未処置のまま、R にも載っていない。@restart の後、起こした側の窓の中で新しい番号が現れても `restart_used` が 1 にならないので、窓の後に予期しない番号の入れ替わりが 1 回起きても数えられない
- 成果物: tools/release/soak-install.sh
- 根拠: soak-install.sh:262-285。置き終わりの検査は、実地では自己試験より 1 回ぶん緩い（確かさ 4）
- kind: technical
- 提案: 窓の中で新しい番号が現れたら `restart_used=1` にし、窓の後の入れ替わりを数えるようにする。自己試験に「窓の後の入れ替わり 1 回で落ちる」場合を足す
- 処置: fixed 7.2 —— soak-install.sh の `soak_collector_pid` で、起こし直しの窓（@restart の後・2 番目の status の時刻まで）の中で番号が現れたら `restart_used=1` にし、窓の後の入れ替わりを数えるようにした。自己試験に collector-launcher-2-swap（窓の中で現れた番号が窓の後に 1 回入れ替わる）を expect_fail で足し、直しを外すと「fail case unexpectedly passed」で落ちることを確かめた
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）

## R48. stop.rs:233 の注釈「ロックが外れただけのときは頼みを残す」は、締め切りの回では成り立たない
- 成果物: crates/collector-windows/src/stop.rs
- 根拠: stop.rs:233-235。R33 の並べ替えで、締め切りの回は先に頼みを消す。実害は無い（確かさ 4）
- kind: technical
- 提案: 注釈を「締め切りの回を除き」と条件付きに直す
- 処置: fixed D7 —— stop.rs の注釈を「締め切りの回を除き、ロックが外れただけのときは頼みを残す」に直した
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R49. `EndedWithoutStopping` を判定する `has_clean_stop` が、前の回の `clean-stop.txt` を今回の印と読むことがある
- 成果物: crates/collector-windows/src/stop.rs
- 根拠: stop.rs:242。収集はロックを取ってから `start_at` で `clean-stop.txt` を消すまで（Zone・除外・Runtime の組み立て）、前の回の印を残している。その間に `stop` の頼みが来て立ち上げに失敗して終わると、前の回の印のせいで「止めました」と出る。誤るのは窓の文だけで、印と終了コードは同じ（確かさ 2）
- kind: technical
- 提案: R45 で結果を残す場合だけ扱う。収集がロックを取った直後に前の回の印を消すか、`clean-stop.txt` に回の番号を書いて照合する
- 処置: fixed D7 —— 頼みを書いた直後に頼みのファイルの時刻を読み、正しく止めた印 `clean-stop.txt` がその時刻以後に書かれたときだけ今の回の印と読むようにした（`clean_stop_written_since`・marker.rs の `clean_stop_modified`。頼みの時刻を読めないときは前どおり印があるかだけを見る）。試験 ch37_stop_does_not_read_an_earlier_clean_stop_mark_as_this_one（1 時間前の時刻の印を置いて頼みを受けずに落ちる）を足し、時刻を見ない形に戻すと落ちることを確かめた。design D7 に書いた
- 判定: ADDRESSED（re-review 6 @480d885cbe4c93db6408fe2151eaec29cb90aad0）
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## settle_review（re-review 6 @480d885）: 処置の直しが新しく壊したもの

## R50. 頼みを書いた直後に metadata を読むまでの間に収集が頼みを受けて消すと requested_at が None になり、has_clean_stop の存在だけの判定に戻って前の回の印を今回のものと読みうる（R49 の誤りが再び出る）。誤るのは窓の文だけで、印と終了コードは同じ。窓は非常に狭い。
- 成果物: crates/collector-windows/src/stop.rs（requested_at の読み）
- 根拠: crates/collector-windows/src/stop.rs（requested_at の読み）（re-review 6 の New Breakage。Minor）
- kind: technical
- 処置: fixed D7 —— 頼みの時刻を、置き換えた後の `stop-request.json` からでなく、置き換える前の一時ファイルから読むようにした（fsutil.rs の `atomic_write_stamped`。名前を変えてもファイルの時刻は変わらない）。置き換えた直後に収集が頼みを受けて移しても時刻は読めているので、印があるかだけの判定へ戻らない。試験 atomic_write_stamped_returns_the_written_file_time（返す時刻が置き換えた後のファイルの時刻と同じ）を足した。収集が頼みを受ける隙を決まった並びで起こす試験は置けていない（窓は書き込みと読みの間の数マイクロ秒）。design D7 に書いた
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R51. 頼みの削除が NotFound になる理由を区別しない。収集が受けた以外に別の stop が消した場合も accepted になり、この stop が書いた印を消さずに残す。印を残す側に倒れるだけで害は小さい。
- 成果物: crates/collector-windows/src/stop.rs（締め切りの accepted）
- 根拠: crates/collector-windows/src/stop.rs（締め切りの accepted）（re-review 6 の New Breakage。Minor）
- kind: technical
- 処置: fixed D7 —— 収集は受けた頼みを消さずに `stop-request.taken.json` へ移し（移せなければ前どおり消す）、`stop` は締め切りで頼みが無いとき、受けた頼みがこの頼みの時刻以後のものかを見て（`taken_since`）からだけ「受けた」と読むようにした。ほかの `stop` が消しただけなら印を消す。前の回に受けた頼みは時刻で数えない。試験 ch37_stop_clears_its_mark_when_another_stop_removed_the_request（古い受けた頼みを置き、見回りで頼みを消すだけ）を足し、`taken_since` を外すと落ちることを確かめた。R44 の試験は収集の受け方を本物の `take_stop_request` に変えた。design D7 に書いた
- 判定: ADDRESSED（re-review 7 @20e70409fa594954c174f55d1cac6b786ff99afc）
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## settle_review（re-review 7 @20e7040）: 処置の直しが新しく壊したもの

## R52. take_stop_request の taken.json への rename が失敗して頼みを消した場合、taken_since が false になり、収集が受けて止まる途中でも stop は印を消す側に倒れる（R44 の結末が戻る）。rename が失敗するのは稀で、害は小さい。
- 成果物: crates/collector-windows/src/stop.rs
- 根拠: crates/collector-windows/src/stop.rs:56（re-review 7 の New Breakage。Minor）
- kind: technical
- 処置: fixed D7 —— 収集が受けた頼みを `stop-request.taken.json` へ移せなかったときは、読んだ中身を受けた頼みとして書き（`fsutil::atomic_write`。名前を変えるのと違い新しいファイルを書くので、元の頼みを動かせないだけなら書ける）、**その後で**頼みを消すようにした（`take_stop_request_moving`）。締め切りに頼みが無いとき `taken_since` が受けた頼みを読めるので、印を消す側に倒れない。それも書けなければログに 1 行（`stop_request_taken_unrecorded`）残す。試験 ch37_stop_keeps_the_mark_when_the_collector_could_not_move_the_taken_request（移す 1 歩を差し替えて失敗させる）を足し、書き直しを外すと印の検査で落ちることを確かめた。design D7 に書いた
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## R53. stop-request.taken.json を削除する場所が無く、置き場に残り続ける。時刻で数えるので古いものは効かず害は無いが、置き場に増えるファイルが 1 つ増える。
- 成果物: crates/collector-windows/src/stop.rs
- 根拠: crates/collector-windows/src/stop.rs:22（re-review 7 の New Breakage。Minor）
- kind: technical
- 処置: fixed D7 —— 収集を始めると決めたとき（main.rs の `settle_stopped_by_user` が始めてよいと返した後）に、前の回に受けた頼みを消す `stop::clear_taken_request` を呼ぶようにした（前の回の収集はロックを外して終わっているので、それを待つ `stop` は無い。無いこと以外の理由で消せなければログに 1 行残して始める）。試験 ch37_collection_start_removes_the_previous_taken_request を足した（main.rs の呼び出しは試験から通せない）。design D7 に書いた
- 判定: ADDRESSED（re-review 8 @29a051234490251d20dc0a54392af915dfb9d9d7）

## settle_review（re-review 9 @3327dae）: 処置の直しが新しく壊したもの

## R54. commit 3327dae が fix report の本文（90 行）を削除して見出し 1 行に戻した。R17 の直しを打ち消し、ほかの R の証跡も失っている。
- 成果物: .superpowers/sdd/ch37-settle/report.md
- 根拠: .superpowers/sdd/ch37-settle/report.md:1（re-review 9 の New Breakage。Important）
- kind: technical
- 処置: fixed D16 —— `git show 3327daef9^:.superpowers/sdd/ch37-settle/report.md` の 90 行をそのまま戻した（`diff` で差なし）。その後に re-review 9 の後の節を追記。消したのは判定を確かめる席の commit なので、次の回にまた消えうることを report に申し送った
- 判定: ADDRESSED（re-review 10 @9a537b03037455719edc48f84b5366e4cdd6b7d4）
