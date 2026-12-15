#![allow(clippy::unwrap_used)]
//! CH37 Task 5: 起こした側（窓のプロセス）の判定と、結果のファイルの読み（design D8）。

use ashiato_collector_windows::launch::Env;
use ashiato_collector_windows::launcher::{
    await_result, parse_launch_id, plan, result_path, window_line, write_result, LaunchFacts,
    LaunchPlan, LaunchResult, Reason, ScheduledCheck, Waited, CHECKING_LINE,
};
use ashiato_collector_windows::start_notice::StartKind;
use chrono::{DateTime, Utc};
use std::cell::{Cell, RefCell};
use std::time::Duration;

/// 時計を進めるだけの環境（待たない）。
struct FakeEnv {
    slept: Cell<Duration>,
    /// この長さを待った後で呼ぶ
    on_sleep: RefCell<Box<dyn FnMut(Duration)>>,
}

impl FakeEnv {
    fn new(on_sleep: impl FnMut(Duration) + 'static) -> Self {
        Self {
            slept: Cell::new(Duration::ZERO),
            on_sleep: RefCell::new(Box::new(on_sleep)),
        }
    }
}

impl Env for FakeEnv {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
    fn sleep(&self, d: Duration) {
        self.slept.set(self.slept.get() + d);
        (self.on_sleep.borrow_mut())(self.slept.get());
    }
}

#[allow(clippy::fn_params_excessive_bools)]
fn facts(
    is_collector: bool,
    kind: StartKind,
    scheduled_idle: bool,
    needs_setup: bool,
    stdin_is_terminal: bool,
) -> LaunchFacts {
    LaunchFacts {
        is_collector,
        kind,
        scheduled: if scheduled_idle {
            ScheduledCheck::Idle
        } else {
            ScheduledCheck::Due
        },
        needs_setup,
        stdin_is_terminal,
    }
}

const LIMIT: Duration = Duration::from_secs(70);
const NOTICE: Duration = Duration::from_secs(5);

#[test]
fn ch37_plan_covers_collect_setup_terminal_combinations() {
    for kind in [StartKind::Manual, StartKind::Autostart] {
        for needs_setup in [false, true] {
            for terminal in [false, true] {
                // --collect あり: 起こし直さず、そのプロセスで収集する
                assert_eq!(
                    plan(facts(true, kind, false, needs_setup, terminal)),
                    LaunchPlan::CollectHere
                );
                // --collect なし: 設定が無く端末のときだけ設定を受け取る
                let expected = if needs_setup && terminal {
                    LaunchPlan::SpawnThenSetup
                } else {
                    LaunchPlan::Spawn
                };
                assert_eq!(
                    plan(facts(false, kind, false, needs_setup, terminal)),
                    expected
                );
            }
        }
    }
}

#[test]
fn ch37_plan_scheduled_never_asks_for_setup_and_idles_when_told() {
    for needs_setup in [false, true] {
        for terminal in [false, true] {
            assert_eq!(
                plan(facts(
                    false,
                    StartKind::Scheduled,
                    false,
                    needs_setup,
                    terminal
                )),
                LaunchPlan::Spawn
            );
            assert_eq!(
                plan(facts(
                    false,
                    StartKind::Scheduled,
                    true,
                    needs_setup,
                    terminal
                )),
                LaunchPlan::Nothing
            );
        }
    }
    // 更新の起動は常に収集のプロセス
    assert_eq!(
        plan(facts(false, StartKind::Update, false, true, true)),
        LaunchPlan::CollectHere
    );
}

#[test]
fn ch37_window_line_for_each_result() {
    assert_eq!(
        window_line(Some(&LaunchResult::Started)),
        "収集を始めました。この窓を閉じても止まりません"
    );
    let refused = |reason, notice_unavailable| {
        window_line(Some(&LaunchResult::Refused {
            reason,
            notice_unavailable,
        }))
    };
    assert_eq!(
        refused(Reason::AlreadyRunning, false),
        "収集アプリはもう動いています"
    );
    // 通知を出せなかったときも、窓には同じ文が出る
    assert_eq!(
        refused(Reason::AlreadyRunning, true),
        "収集アプリはもう動いています"
    );
    assert!(refused(Reason::MaybePreviousVersion, false).contains("前の版"));
    assert!(refused(Reason::Unresponsive, false).contains("応答していません"));
    assert_eq!(
        window_line(Some(&LaunchResult::Failed {
            kind: "exclusions_invalid".into(),
            notice_unavailable: false
        })),
        "収集アプリを起動できませんでした（exclusions_invalid）"
    );
    // 結果が来ない・読めない種別は「不明」
    assert_eq!(
        window_line(None),
        "収集アプリを起動できませんでした（不明）"
    );
    assert_eq!(
        window_line(Some(&LaunchResult::Failed {
            kind: "C:\\Users\\me".into(),
            notice_unavailable: false
        })),
        "収集アプリを起動できませんでした（不明）"
    );
}

#[test]
fn ch37_result_file_roundtrip_and_launch_id_is_a_plain_name() {
    let tmp = tempfile::tempdir().unwrap();
    let id = parse_launch_id("--launch-id=abc-123").unwrap();
    write_result(tmp.path(), &id, &LaunchResult::Started).unwrap();
    assert!(result_path(tmp.path(), &id).ends_with("launch-result-abc-123.json"));
    let env = FakeEnv::new(|_| {});
    let mut window = Vec::new();
    let waited = await_result(
        tmp.path(),
        &id,
        &mut || true,
        &env,
        &mut window,
        LIMIT,
        NOTICE,
    );
    assert_eq!(waited, Waited::Result(LaunchResult::Started));
    assert!(window.is_empty(), "すぐ来たら「確かめています」を出さない");
    // 番号は置き場の外を指せない
    assert!(parse_launch_id("--launch-id=../x").is_none());
    assert!(parse_launch_id("--launch-id=").is_none());
    assert!(parse_launch_id("--other=1").is_none());
}

#[test]
fn ch37_await_says_checking_after_five_seconds_then_shows_result() {
    let tmp = tempfile::tempdir().unwrap();
    let id = parse_launch_id("--launch-id=late").unwrap();
    let dir = tmp.path().to_path_buf();
    let id2 = id.clone();
    let env = FakeEnv::new(move |slept| {
        if slept >= Duration::from_secs(8) {
            write_result(&dir, &id2, &LaunchResult::Started).unwrap();
        }
    });
    let mut window = Vec::new();
    let waited = await_result(
        tmp.path(),
        &id,
        &mut || true,
        &env,
        &mut window,
        LIMIT,
        NOTICE,
    );
    assert_eq!(waited, Waited::Result(LaunchResult::Started));
    assert_eq!(
        String::from_utf8(window).unwrap(),
        format!("{CHECKING_LINE}\n")
    );
}

#[test]
fn ch37_await_gives_up_when_child_ends_without_result_or_limit_passes() {
    let tmp = tempfile::tempdir().unwrap();
    let id = parse_launch_id("--launch-id=none").unwrap();
    let env = FakeEnv::new(|_| {});
    let mut window = Vec::new();
    // 来ずに収集のプロセスが終わった
    let waited = await_result(
        tmp.path(),
        &id,
        &mut || false,
        &env,
        &mut window,
        LIMIT,
        NOTICE,
    );
    assert_eq!(waited, Waited::ChildGone);
    // 終わらないまま 70 秒を過ぎた
    let mut window = Vec::new();
    let env = FakeEnv::new(|_| {});
    let waited = await_result(
        tmp.path(),
        &id,
        &mut || true,
        &env,
        &mut window,
        LIMIT,
        NOTICE,
    );
    assert_eq!(waited, Waited::TimedOut);
    assert!(env.slept.get() >= LIMIT && env.slept.get() < LIMIT + Duration::from_secs(1));
}

#[test]
fn ch37_result_written_just_before_child_exit_is_not_lost() {
    let tmp = tempfile::tempdir().unwrap();
    let id = parse_launch_id("--launch-id=race").unwrap();
    let dir = tmp.path().to_path_buf();
    let id2 = id.clone();
    let env = FakeEnv::new(|_| {});
    let mut window = Vec::new();
    // 終わったと分かる瞬間に結果が書かれている
    let waited = await_result(
        tmp.path(),
        &id,
        &mut || {
            write_result(&dir, &id2, &LaunchResult::Started).unwrap();
            false
        },
        &env,
        &mut window,
        LIMIT,
        NOTICE,
    );
    assert_eq!(waited, Waited::Result(LaunchResult::Started));
}

#[test]
fn ch37_await_waits_for_start_up_after_the_child_took_the_lock() {
    // ロックの待ちに 65 秒かかり、その後の立ち上げに 10 秒かかっても「不明」と出さない（review/code.md R10）
    use ashiato_collector_windows::launcher::STARTUP_WAIT;
    let tmp = tempfile::tempdir().unwrap();
    let id = parse_launch_id("--launch-id=slow").unwrap();
    let dir = tmp.path().to_path_buf();
    let id2 = id.clone();
    let env = FakeEnv::new(move |slept| {
        if slept >= Duration::from_secs(75) {
            write_result(&dir, &id2, &LaunchResult::Started).unwrap();
        } else if slept >= Duration::from_secs(65) {
            write_result(&dir, &id2, &LaunchResult::Starting).unwrap();
        }
    });
    let mut window = Vec::new();
    let waited = await_result(
        tmp.path(),
        &id,
        &mut || true,
        &env,
        &mut window,
        LIMIT,
        NOTICE,
    );
    assert_eq!(waited, Waited::Result(LaunchResult::Started));
    // 立ち上げに入った後も、待つのは STARTUP_WAIT まで
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let id2 = id.clone();
    let env = FakeEnv::new(move |slept| {
        if slept >= Duration::from_secs(10) {
            write_result(&dir, &id2, &LaunchResult::Starting).unwrap();
        }
    });
    let mut window = Vec::new();
    let waited = await_result(
        tmp.path(),
        &id,
        &mut || true,
        &env,
        &mut window,
        LIMIT,
        NOTICE,
    );
    assert_eq!(waited, Waited::TimedOut);
    let limit = Duration::from_secs(10) + STARTUP_WAIT;
    assert!(env.slept.get() >= limit && env.slept.get() < limit + Duration::from_secs(1));
    // 立ち上げに入ったまま子が終われば「不明」
    let tmp = tempfile::tempdir().unwrap();
    write_result(tmp.path(), &id, &LaunchResult::Starting).unwrap();
    let env = FakeEnv::new(|_| {});
    let mut window = Vec::new();
    let waited = await_result(
        tmp.path(),
        &id,
        &mut || false,
        &env,
        &mut window,
        LIMIT,
        NOTICE,
    );
    assert_eq!(waited, Waited::ChildGone);
    assert_eq!(
        window_line(Some(&LaunchResult::Starting)),
        "収集アプリを起動できませんでした（不明）"
    );
}

#[test]
fn ch37_scheduled_child_that_saw_the_stop_mark_reports_it() {
    assert_eq!(
        window_line(Some(&LaunchResult::Refused {
            reason: Reason::StoppedByUser,
            notice_unavailable: false
        })),
        "止めてあるので、定期起動からは起こしません"
    );
}

#[test]
fn ch37_stale_launch_results_are_removed_before_the_next_launch() {
    // 窓が待ちを諦めた後に書かれた結果は、次の起動で片付ける。待っている最中の結果とほかのファイルは残す（review/code.md R25）
    use ashiato_collector_windows::launcher::{
        remove_stale_results, RESULT_KEEP, RESULT_WAIT, STARTUP_WAIT,
    };
    assert!(RESULT_KEEP > RESULT_WAIT + STARTUP_WAIT);
    let dir = tempfile::tempdir().unwrap();
    let old = parse_launch_id("--launch-id=old1").unwrap();
    let fresh = parse_launch_id("--launch-id=fresh1").unwrap();
    write_result(dir.path(), &old, &LaunchResult::Started).unwrap();
    write_result(dir.path(), &fresh, &LaunchResult::Starting).unwrap();
    std::fs::write(dir.path().join("update-alive.json"), "{}").unwrap();
    let now = std::time::SystemTime::now();
    let long_ago = now - RESULT_KEEP - Duration::from_secs(60);
    let age = |path: std::path::PathBuf| {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
    };
    age(dir.path().join("update-alive.json"));
    age(result_path(dir.path(), &old));

    remove_stale_results(dir.path(), now, RESULT_KEEP);

    assert!(!result_path(dir.path(), &old).exists(), "古い結果は消す");
    assert!(
        result_path(dir.path(), &fresh).exists(),
        "待っている最中の結果は残す"
    );
    assert!(
        dir.path().join("update-alive.json").exists(),
        "結果でないファイルは消さない"
    );
}

#[test]
fn ch37_new_version_started_by_a_previous_updater_collects_here_as_an_update() {
    // CH37 より前の版の更新の窓は、版ごとの置き場の新しい版を引数なしで起こす。
    // 窓を持たない孫を起こさず、このプロセスで更新の起動として収集する（review/code.md R22）
    use ashiato_collector_windows::launcher::{start_kind, started_by_previous_updater};
    use std::path::Path;
    let state = Path::new("/state/ashiato");
    let staged = Path::new("/state/ashiato/versions/0.6.0/ashiato-collector-windows.exe");
    let env_both = |k: &str| match k {
        "ASHIATO_STATE_DIR" => Some("/state/ashiato".to_owned()),
        "ASHIATO_DEVICE_ID" => Some("pc-01".to_owned()),
        _ => None,
    };
    let no_args = vec!["ashiato-collector-windows.exe".to_owned()];
    assert!(started_by_previous_updater(
        &no_args, staged, state, &env_both
    ));
    let kind = start_kind(&no_args, true);
    assert_eq!(kind, StartKind::Update);
    assert_eq!(
        plan(facts(false, kind, false, false, false)),
        LaunchPlan::CollectHere
    );
    // 大文字と小文字の違う道（Windows）も同じ置き場
    let upper = Path::new("/STATE/Ashiato/Versions/0.6.0/ashiato-collector-windows.exe");
    assert!(started_by_previous_updater(
        &no_args, upper, state, &env_both
    ));

    // 当たらない: 引数がある（CH37 の窓の `--collect --update`・手での `--collect`・自動起動）
    let with_args = vec![
        "ashiato-collector-windows.exe".to_owned(),
        "--collect".to_owned(),
    ];
    assert!(!started_by_previous_updater(
        &with_args, staged, state, &env_both
    ));
    // 当たらない: 置き場の外の実行ファイル（入れた場所から手で起こした）
    let installed = Path::new("/apps/ashiato/ashiato-collector-windows.exe");
    assert!(!started_by_previous_updater(
        &no_args, installed, state, &env_both
    ));
    // 当たらない: 環境変数で置き場と端末を渡されていない（エクスプローラから版の置き場の実行ファイルを開いた）
    assert!(!started_by_previous_updater(
        &no_args,
        staged,
        state,
        &|_| None
    ));
    let only_dir = |k: &str| (k == "ASHIATO_STATE_DIR").then(|| "/state/ashiato".to_owned());
    assert!(!started_by_previous_updater(
        &no_args, staged, state, &only_dir
    ));
    // 当たらなければ今どおり引数で決める（引数なしは手での起動 → 窓を持たないプロセスを起こす）
    let manual = start_kind(&no_args, false);
    assert_eq!(manual, StartKind::Manual);
    assert_eq!(
        plan(facts(false, manual, false, false, true)),
        LaunchPlan::Spawn
    );
}

#[test]
fn ch37_previous_form_autostart_script_after_a_locking_version_is_not_an_update_start() {
    // 前の版の更新の窓は新しい版を起こす直前に生存印を消す。前の形の自動起動の台本
    // （`--autostart` なし・同じ環境変数・置き場の中の実行ファイル）が残るのはロックを持つ版が収集した後だけで、
    // その版の生存印（`lock: true`）が残っている。これは更新の起動と読まない（review/code.md R28）
    use ashiato_collector_windows::launcher::started_by_previous_updater;
    let tmp = tempfile::tempdir().unwrap();
    let state = tmp.path();
    let staged = state.join("versions/0.6.0/ashiato-collector-windows.exe");
    let state_text = state.display().to_string();
    let env_both = |k: &str| match k {
        "ASHIATO_STATE_DIR" => Some(state_text.clone()),
        "ASHIATO_DEVICE_ID" => Some("pc-01".to_owned()),
        _ => None,
    };
    let no_args = vec!["ashiato-collector-windows.exe".to_owned()];
    let alive = state.join("update-alive.json");

    // 生存印が無い（前の版の更新の窓が消した直後）: 更新の起動
    assert!(started_by_previous_updater(
        &no_args, &staged, state, &env_both
    ));
    // 前の版が止まる前に書き直した生存印（欄 `lock` なし）: 更新の起動
    std::fs::write(
        &alive,
        br#"{"version":"0.5.0","at":"2026-12-08T00:00:00Z"}"#,
    )
    .unwrap();
    assert!(started_by_previous_updater(
        &no_args, &staged, state, &env_both
    ));
    // ロックを持つ版の生存印が残っている（前の形の自動起動の台本からのログオン時の起動）: 更新の起動でない
    std::fs::write(
        &alive,
        br#"{"version":"0.6.0","at":"2026-12-08T00:00:00Z","lock":true}"#,
    )
    .unwrap();
    assert!(!started_by_previous_updater(
        &no_args, &staged, state, &env_both
    ));
}
