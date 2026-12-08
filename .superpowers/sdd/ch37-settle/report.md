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
