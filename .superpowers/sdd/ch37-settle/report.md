# CH37 の処置の fix report（settle が追記する）

## settle（2026-12-09。R17・R19〜R26 の「成果物に触れる commit が無い」）

前の回の直しは作業ツリーに残ったまま commit されていなかった（todo の 9 件はどれもこれが原因）。中身を読み直し、全体の試験を走らせ、落ちた 1 件を直してから commit した。

- R19（stop.rs）: run_stop の「動いていない」枝は `if let Some(_lock)` で枝の終わりまでロックを持ち、その間に印を書く。動いているときは頼みより先に印を書き、止まったら書き直し、止まらなければ自分が書いた印だけ消す。試験 ch37_stop_writes_the_mark_before_the_collector_stops・ch37_stop_not_running_holds_the_lock_while_writing_the_mark・ch37_unanswered_stop_keeps_an_earlier_mark … ok
- R20（schedule.rs）: `schtasks /Create /F /TN <名前> /XML <一時ファイル>`。task_xml は 10 分ごと・conhost.exe --headless・DisallowStartIfOnBatteries=false・StopIfGoingOnBatteries=false。試験 ch37_scheduled_task_runs_on_battery_every_ten_minutes … ok（Windows 側の ch37_collecting_registers_the_scheduled_task の assert は CI の collector-windows-runtime で見る。この席では走らせていない）
- R21（update_apply.rs）: wait_for_alive(…, since) で起こす直前より前の生存印を数えない。**この回の追加の直し**: 全体の試験で st58_pc_update_replaces_twice_and_keeps_only_the_two_latest_versions が落ちた（試験の代わりの新しい版が `date -u +%Y-%m-%dT%H:%M:%SZ` で秒までの時刻を書くため、起こした同じ秒の印が since〔秒より細かい〕より前になる。ほか 3 本は同じ錠の PoisonError）。since を秒で切って比べるようにした。試験 update_apply::tests::ch37_update_does_not_count_an_alive_marker_written_before_the_spawn … ok、st58_pc_update 全体 ok
- R22（main.rs・launcher.rs）: launcher::started_by_previous_updater / start_kind。引数なしで versions の中の実行ファイルが ASHIATO_STATE_DIR と ASHIATO_DEVICE_ID を受けたら更新の起動としてこのプロセスで収集する。refresh_autostart_script は最初の生存印の後へ移した。試験 ch37_new_version_started_by_a_previous_updater_collects_here_as_an_update … ok
- R23（main.rs）: 最初の write_alive の失敗を RunError::Start("state_dir_unavailable") に。試験 ch37_manual_start_that_cannot_write_the_alive_marker_notifies_the_failure（runtime_windows.rs。Windows でだけ走る。CI の下限を 53 に上げた。`./crates/collector-windows/tests/ch37-runtime-floor.sh` rc=0）
- R24（stop.rs）: 待ちの間にロックが取れれば止まったと読み「止めました」＋印。試験 ch37_stop_treats_a_released_lock_as_stopped_without_an_answer … ok
- R25（main.rs・launcher.rs）: 起こす前に RESULT_KEEP（10 分）より古い launch-result-*.json を消す。試験 ch37_stale_launch_results_are_removed_before_the_next_launch … ok
- R26（schedule.rs・launch.rs）: launch::lock_is_held で collector.lock を作らずに見る。試験 ch37_scheduled_gate_idles_in_three_cases_and_creates_nothing_first … ok
- R17: この report を R ごとに書き、`git add -f` で追跡に入れる

走らせたもの（この席。HEAD bf71045f7 + 作業ツリー）:
- `scripts/quiet-run ct -- cargo test -p ashiato-collector-windows` rc=0（`test result` の合計 601 passed・0 failed。ログ .superpowers/sdd/logs/20261209-044609-ct.log）。直す前の実行（20261209-044349-ct.log）は st58_pc_update で 4 本 FAILED
- `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0
- `tools/check-no-time-server.sh` rc=0 / `./crates/collector-windows/tests/ch37-runtime-floor.sh` rc=0 / `python3 scripts/check_scenarios.py .` scenarios: OK
- `python3 scripts/review_triage.py . ch37-collector-restart-after-crash --no-verdict` triage: OK
- 走らせていない: Windows での runtime_windows.rs（R20 の登録したタスクの設定・R23 の試験）

## settle（re-review 2 の New Breakage: R27〜R29）

- R27（premises.md）: P14 の結果の文を「確かめた当時の登録（`/SC MINUTE`）は ExecutionTimeLimit 無し＝既定 72 時間、今の `/XML` の登録は同じ値 PT72H を明記（R20）」に直した。tasks 8.3 の grep（`^| P14 .*| 4 |$`）は今も一致。
- R28（launcher.rs `started_by_previous_updater`）: 再現 —— main の update_apply は新しい版の生存印を見てから `rewrite_existing_for_setup` で前の形の台本（`--autostart` なし・versions 内の exe）を書くので、CH37 の版の `refresh_autostart_script` と競ると、次のログオンの起動が判定に当たる。前の版の更新の窓は新しい版を起こす直前に `update-alive.json` を必ず消し（main の update_apply.rs:173-174）、前の版が止まる前に書く印は `lock` 欄を持たない。そこで「`lock: true` の生存印が無い」を条件に足した。試験 `ch37_previous_form_autostart_script_after_a_locking_version_is_not_an_update_start`（tests/ch37_launcher.rs）を足し、条件を外すと落ちる（rc=101、ch37_launcher.rs:494）ことを確かめてから戻した。
- R29（schedule.rs `task_xml`）: doc に PT72H をわざと書く理由（`--scheduled` の起動はすぐ終わる。P14）と、Task 8.3 の形に替えるときは PT0S にすることを書いた。
- 走らせた: `cargo test -p ashiato-collector-windows` rc=0（602 passed / 0 failed。.superpowers/sdd/logs/20261209-045155-ct.log）、`cargo test --test ch37_launcher` 12 passed（追加前）→ 13 本目を含め緑、`cargo clippy -p ashiato-collector-windows --all-targets -- -D warnings` rc=0。

## settle（final review の R30〜R40。2026-12-09）

- R30（stop.rs・runtime_windows.rs・ch37_stop.rs）: `StopOutcome::message` の NotRunning を `NOT_RUNNING_TEXT`（長い文）に。Windows の試験の `||` を外し、Linux の `ch37_stop_when_not_running_touches_no_marker` で `message()` を長い文に固定（前のコードでは "動いていません" を返すので落ちる）。
- R31（premises.md P8・tasks.md 10.1）: 再現して rejected。2026-12-09 に WSL（`whoami.exe /groups` = Medium Mandatory Level・BUILTIN\Administrators は「拒否のみ」）から、`task_xml`/`task_xml_bytes` が作る XML（exe は存在しない仮の道）で `schtasks.exe /Create /F /TN ashiato-ch37-p8-check /XML C:\Users\Public\ch37-p8\task.xml` → 「成功: … 正しく作成されました」rc=0。`/Query /XML` → `LogonType` InteractiveToken・`Interval` PT10M・`Command` conhost.exe・`Arguments` `--headless "…" --scheduled`・RunLevel なし。`/Delete /F` で消し、`/Query` が「見つかりません」を返すことと一時ファイルの削除を確かめた。P8 をこの実測に書き直し、10.1 に `schtasks /Query` と `schedule_register_failed` が無いことの確認を足した。HEAD の `runtime_windows` は走らせていない（PR の CI の `collector-windows-runtime` が 8.1 の終了の条件として走らせる）。
- R32（design.md D8・main.rs）: D8 に、窓を持たない収集のプロセスには終了の合図が来ずログオフ・シャットダウンで `rt.stop()` が走らないことと、受け入れる理由・反転条件を追記。ctrlc の handler に注釈。実機のログオフは試していない（確かさ 2 と明記）。
- R33（stop.rs・ch37_stop.rs）: 締め切りの見回りでは頼みを先に消してから ack とロックを見る並びに。試験 `ch37_stop_that_stops_right_at_the_deadline_reports_stopped` は締め切り直前の眠りでロックを手放す Env で Stopped・印あり・頼みなしを見る。**前の並びでも通る**（隙は 1 回の見回りの中にあり差し込めない）—— 並びの回帰の守りとしてだけ置いた。頼みを受けて `rt.stop()` の途中のまま締め切りに当たった場合は今も NotStopped（spec の 30 秒の上限どおり）。
- R34（stop.rs・ch37_stop.rs）: `clear_stopped_by_user` は bool を返し、NotFound 以外の失敗をログ `stopped_by_user_clear_failed` に残す。試験 `ch37_clearing_the_stop_mark_reports_a_failure_other_than_absence`（前の `()` を返す形ではコンパイルできない）。
- R35（main.rs・runtime_windows.rs）: `launch_collector` は起動できないとき（spawn と current_exe の失敗を含む）窓に 1 行出して `exit(1)`。`Err` を返さないので `Error: …` が出ない。Windows の試験 2 本に「Error が無い」「起動できの文が 1 回」を足した（Linux では走らない）。
- R36（main.rs）: 受け皿 `_` を外し、`Decision` の 4 変種を全部書いた。
- R37（schedule.rs・main.rs・ch37_schedule.rs）: `schedule::scheduled_idle` を足し、台本を読めないときは `None`（通常の起動へ）。試験 `ch37_scheduled_start_proceeds_when_the_autostart_script_cannot_be_read`。
- R38（README・premises P11/P12・tasks.md 6.1 と Global Constraints）: 文書を今の実装に。tasks.md の検証の行は変えていない。8.2・8.3 の P12・P14 の grep を走らせ rc=0。
- R39（launch.rs・ch37_launch.rs）: 注釈を分け、Scenario の試験に本番の道（`started_by_previous_updater` → `start_kind(..).launch_kind()` = Update → `decide` = Start）を足した。
- R40（update_apply.rs）: Err をログ `update_lock_unreadable` に、`request_handoff_if_running` を切り出して試験 `ch37_update_keeps_the_alive_marker_when_the_collector_is_not_running`、`layout.state_dir` を直接使う。
- 走らせた: `scripts/quiet-run ct -- cargo test -p ashiato-collector-windows` rc=0（lib 512・main 1・ch37_launch 19・ch37_launcher 12・ch37_runtime_floor 2・ch37_schedule 6・ch37_stop 13・st57 25・st58 16。runtime_windows は Linux で 0 本。.superpowers/sdd/logs/20261209-052600-ct.log）、`cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0、同 Linux rc=0、`tests/ch37-runtime-floor.sh` rc=0、`scripts/check_scenarios.py` OK、`review_triage.py --no-verdict` OK。

## settle（final review の後 2 回目: R41〜R43）

- R41: `stop.rs` の見回り 1 回を `Observed`（Running / Answered / Gone）を返す `observe` に分け、`run_stop_observing(state_dir, wait, env, observe)` を足した（`run_stop` は既定の `observe_collector` を渡すだけ）。試験 `ch37_stop_that_stops_right_at_the_deadline_reports_stopped` を「頼みが消えた後に見れば止まっている」observe で書き直した。変異: 締め切りの枝を「見てから頼みを消す」並びに戻して `cargo test -p ashiato-collector-windows --test ch37_stop right_at_the_deadline` → rc=101（`left: NotStopped right: Stopped`、ch37_stop.rs:295）。戻して rc=0
- R42: 応答が無くロックが外れたとき、`Marker::has_clean_stop()` が無ければ `StopOutcome::EndedWithoutStopping`（文「収集アプリは止める前に終わっていました（正しく止めた印がありません）。次に手で起動するまで、定期起動からは起こしません」・rc 0・印は残す）。試験 `ch37_stop_tells_apart_a_collector_that_had_ended_without_stopping` を足し、R24 の試験 `ch37_stop_treats_a_released_lock_as_stopped_without_an_answer` は手放す前に clean-stop を書く形にした。design D7 に 1 文
- R43: rejected（CI の collector-windows-runtime が PR で必ず走り、merge gate が待つ。この段で利用者の PC の Windows 側では走らせない）。変更なし
- 走らせたもの: `scripts/quiet-run unit -- cargo test -p ashiato-collector-windows --test ch37_stop` rc=0（14 passed）／`cargo test -p ashiato-collector-windows` rc=0（合計 607 passed・FAILED 0）／`cargo clippy -p ashiato-collector-windows --all-targets -- -D warnings` rc=0／同 `--target x86_64-pc-windows-gnu` rc=0／`review_triage.py --no-verdict` rc=0

## settle（final review 2 回目の R44〜R49）

- R44（stop.rs）: 締め切りで頼みが既に無い（収集が受けて止まる途中）なら NotStopped・1 のまま、わざと止めた印は消さない。spec の「最長 30 秒」を守るため待ちは延ばさない。試験 `ch37_stop_keeps_the_mark_when_the_collector_took_the_request_but_is_still_stopping` を足した。`!accepted` を外すと FAILED を確認
- R45（spec.md・design.md・ch37_stop.rs）: spec の stop の Requirement に IF の 1 文と Scenario「stop の前に終わっていた収集アプリは、止めたと出さない」を足し、試験に Scenario の印と窓の文の逐語の assert を付けた
- R46（schedule.rs・main.rs）: 注釈だけ。台本を読めないときは設定の読みも落ち、理由は stderr だけ（定期起動では見えない）と書いた
- R47（soak-install.sh）: 起こし直しの窓の中で番号が現れたら restart_used=1。自己試験 collector-launcher-2-swap を足した。直しを外すと `NG: self-test: fail case unexpectedly passed: …/collector-launcher-2-swap` を確認
- R48（stop.rs）: 注釈を「締め切りの回を除き」に直した
- R49（stop.rs・marker.rs）: clean-stop.txt の時刻が頼みのファイルの時刻以後のときだけ今の回の印と読む。試験 `ch37_stop_does_not_read_an_earlier_clean_stop_mark_as_this_one` を足した。時刻を見ない形に戻すと FAILED を確認

走らせたもの:
- `scripts/quiet-run cwtest -- cargo test -p ashiato-collector-windows` rc=0（lib 512・main 1・ch37_launch 19・ch37_launcher 12・ch37_runtime_floor 2・ch37_schedule 6・ch37_stop 16・st57 25・st58 16。runtime_windows は Linux で 0 本）
- `cargo clippy -p ashiato-collector-windows --target x86_64-pc-windows-gnu --all-targets -- -D warnings` rc=0、`cargo fmt --check` 差分なし
- `tools/release/soak-install.sh --self-test` → `OK: soak-install self-test`
- `python3 scripts/check_scenarios.py . ch37-collector-restart-after-crash` → `scenarios: OK`
- `python3 scripts/review_triage.py . ch37-collector-restart-after-crash --no-verdict` → `triage: OK`

## settle（R50・R51）

- R50: `fsutil::atomic_write_stamped` を足し、置き換える前の一時ファイルの時刻を返す。`run_stop_observing` は頼みの時刻をこれで得る（置き換えた後の metadata を読まない）。試験 `fsutil::tests::atomic_write_stamped_returns_the_written_file_time` を足した。収集が隙に頼みを受ける並びを決まって起こす試験は無い（申告どおり）。
- R51: 収集の `take_stop_request` は受けた頼みを `stop-request.taken.json` へ移す（失敗したら消す）。`stop` の締め切りの accepted は「頼みが NotFound かつ `taken_since(at)`」。試験 `ch37_stop_clears_its_mark_when_another_stop_removed_the_request` を足し、`&& taken_since(state_dir, at)` を外すと FAILED（0 passed; 1 failed）になるのを確かめて戻した。R44 の試験は見回りで `take_stop_request` を呼ぶ形に変えた。古い頼みの試験に taken が残らないことの assert を足した。
- 走らせたもの: `cargo test -p ashiato-collector-windows --test ch37_stop --lib -- stop atomic_write` → lib 14 passed・ch37_stop 17 passed。`cargo clippy -p ashiato-collector-windows --all-targets -- -D warnings` rc=0。`cargo fmt --check` OK。

## settle（re-review 7 の後）: R52・R53

### R52
- 変えたもの: `crates/collector-windows/src/stop.rs` の `take_stop_request` を `take_stop_request_moving`（移す 1 歩を差し替えられる口。`#[doc(hidden)]`）に分けた。受けた頼みを `stop-request.taken.json` へ移せなければ、読んだ中身を `fsutil::atomic_write` で受けた頼みとして書いてから頼みを消す。書けなければ `stop_request_taken_unrecorded` をログに 1 行。design D7 に追記。
- 試験: `crates/collector-windows/tests/ch37_stop.rs` に `ch37_stop_keeps_the_mark_when_the_collector_could_not_move_the_taken_request` を足した（移す 1 歩を常に失敗させ、締め切りで NotStopped・印が残る・受けた頼みがある）。
- 壊して落ちるか: 書き直しを `if true {`（書かずにログだけ）に替えると `ch37_stop.rs:452`（印が残る）で FAILED。戻して PASS。

### R53
- 変えたもの: `stop::clear_taken_request` を足し、`main.rs` で `settle_stopped_by_user` が始めてよいと返した直後に呼ぶ（前の回に受けた頼みを消す。NotFound 以外の失敗はログに 1 行 `stop_request_taken_clear_failed` で始める）。design D7 に追記。
- 試験: `ch37_collection_start_removes_the_previous_taken_request`（関数だけ。main.rs の呼び出しは試験から通せない）。

### 走らせたもの
- `scripts/quiet-run unit -- cargo test -p ashiato-collector-windows --test ch37_stop` → rc=0、19 passed
- `scripts/quiet-run clippy -- cargo clippy -p ashiato-collector-windows --all-targets -- -D warnings` → rc=0
- `scripts/quiet-run unit -- cargo test -p ashiato-collector-windows` → rc=0、全体で 613 passed / 0 failed
- `python3 scripts/review_triage.py . ch37-collector-restart-after-crash --no-verdict` → triage: OK

## settle（re-review 9 の後）: R17・R54
- 変えたもの: commit 3327dae（グラフの「前の回で書いた判定 を別の席で確かめる」）が report.md を見出し 1 行に戻していた。`git show 3327daef9^:.superpowers/sdd/ch37-settle/report.md` で消える前の 90 行をそのまま戻し、この節を追記した。コードは変えていない。
- 確かめたもの: `wc -l .superpowers/sdd/ch37-settle/report.md` が 1 でなく、R17〜R53 の各節（試験の名前・コマンド・rc と本数）が戻っていること。`diff <(git show 3327daef9^:.superpowers/sdd/ch37-settle/report.md) <(head -90 .superpowers/sdd/ch37-settle/report.md)` が差なし。
- 申し送り: 消したのは settle でなく、判定を確かめる席の commit（report.md の 90 行削除と correction-review.md の 4 行追加が同じ commit）。その席が fix report を初期化しているなら、次の回でもまた消える。ハーネス側（harness2）で確かめてほしい。
