#![allow(clippy::unwrap_used)]
//! CH37 Task 1: 起動の判定とロック。同じプロセスの中で別に開いた `File` でロックを持つ。

use ashiato_collector_windows::launch::{
    decide, try_acquire_lock, Decision, LaunchInput, LaunchKind, SystemEnv, Timing,
};
use chrono::{Duration as Cd, Utc};
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const ALIVE: &str = "update-alive.json";

fn timing() -> Timing {
    Timing {
        watch: Duration::from_millis(200),
        wait: Duration::from_millis(1500),
    }
}

fn input(kind: LaunchKind) -> LaunchInput {
    LaunchInput {
        kind,
        last_seen: None,
        clean_stop: false,
    }
}

fn write_alive(dir: &Path, lock: bool, age_sec: i64) {
    let at = (Utc::now() - Cd::seconds(age_sec)).to_rfc3339();
    std::fs::write(
        dir.join(ALIVE),
        format!(r#"{{"version":"0.0.1","at":"{at}","lock":{lock}}}"#),
    )
    .unwrap();
}

fn hold(dir: &Path) -> File {
    try_acquire_lock(dir).unwrap().expect("ロックが取れる")
}

fn lock_free(dir: &Path) -> bool {
    try_acquire_lock(dir).unwrap().is_some()
}

fn writer(dir: &Path, stop: Arc<AtomicBool>) -> std::thread::JoinHandle<()> {
    let dir = dir.to_owned();
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            write_alive(&dir, true, 0);
            std::thread::sleep(Duration::from_millis(300));
        }
    })
}

#[test]
fn ch37_alive_marker_still_progressing_after_a_stall_is_not_unresponsive() {
    // Scenario: 送信で見回りが止まっている収集アプリがいても、応答していないとはみなさない
    let dir = tempfile::tempdir().unwrap();
    let _lock = hold(dir.path());
    write_alive(dir.path(), true, 0);
    let stop = Arc::new(AtomicBool::new(false));
    let d = dir.path().to_owned();
    let s = stop.clone();
    // 見る長さ（200ms）のあいだは進まず、その後で進む。
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(600));
        while !s.load(Ordering::Relaxed) {
            write_alive(&d, true, 0);
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    let decision = decide(
        dir.path(),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    stop.store(true, Ordering::Relaxed);
    t.join().unwrap();
    assert!(matches!(decision, Decision::AlreadyRunning), "{decision:?}");
    assert_eq!(decision.log_kind(), Some("already_running"));
}

#[test]
fn ch37_unresponsive_owner_is_reported_without_creating_unsent_files() {
    // Scenario: 応答していない収集アプリがロックを持っていれば、起こさずに知らせる
    let dir = tempfile::tempdir().unwrap();
    let _lock = hold(dir.path());
    write_alive(dir.path(), true, 0);
    let decision = decide(
        dir.path(),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    assert!(matches!(decision, Decision::Unresponsive), "{decision:?}");
    assert_eq!(decision.log_kind(), Some("collector_unresponsive"));
    let mut names: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, vec!["collector.lock", ALIVE]);
}

#[test]
fn ch37_owner_that_ends_while_waiting_lets_the_new_one_start() {
    // Scenario: ロックの持ち主が待つ間に終われば、収集を始める
    let dir = tempfile::tempdir().unwrap();
    let lock = hold(dir.path());
    write_alive(dir.path(), true, 0);
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        drop(lock);
    });
    let decision = decide(
        dir.path(),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    t.join().unwrap();
    assert!(matches!(decision, Decision::Start(_)), "{decision:?}");
}

#[test]
fn ch37_previous_version_without_lock_refuses_and_releases_the_lock() {
    // Scenario: ロックを持たない前の版が動いていれば、収集を始めない
    let dir = tempfile::tempdir().unwrap();
    write_alive(dir.path(), false, 30);
    let decision = decide(
        dir.path(),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    assert!(
        matches!(decision, Decision::MaybePreviousVersion),
        "{decision:?}"
    );
    assert_eq!(decision.log_kind(), Some("already_running"));
    drop(decision);
    assert!(lock_free(dir.path()), "断った後にロックが外れている");
    // 前の版の生存印が 120 秒より古ければ動いているとは読まない。
    write_alive(dir.path(), false, 121);
    let decision = decide(
        dir.path(),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    assert!(matches!(decision, Decision::Start(_)), "{decision:?}");
}

fn legacy(dir: &Path, last_seen_age: i64, clean_stop: bool, kind: LaunchKind) -> Decision {
    let input = LaunchInput {
        kind,
        last_seen: Some(Utc::now() - Cd::seconds(last_seen_age)),
        clean_stop,
    };
    decide(dir, &input, timing(), &SystemEnv).unwrap()
}

#[test]
fn ch37_legacy_without_alive_marker_is_respected_for_150_seconds() {
    // Scenario: 生存印を書かない前の版が動いているかもしれないときは、今どおり 150 秒は収集を始めない
    let dir = tempfile::tempdir().unwrap();
    let d = legacy(dir.path(), 30, false, LaunchKind::Interactive);
    assert!(matches!(d, Decision::MaybePreviousVersion), "{d:?}");
    drop(d);
    assert!(lock_free(dir.path()));
    let d = legacy(dir.path(), 151, false, LaunchKind::Interactive);
    assert!(matches!(d, Decision::Start(_)), "印 151 秒前: {d:?}");
    drop(d);
    let d = legacy(dir.path(), 30, true, LaunchKind::Interactive);
    assert!(matches!(d, Decision::Start(_)), "正しく止めた印: {d:?}");
    drop(d);
    let d = legacy(dir.path(), 30, false, LaunchKind::Update);
    assert!(matches!(d, Decision::Start(_)), "--update: {d:?}");
}

#[test]
fn ch37_alive_marker_left_by_a_crashed_lock_holder_does_not_refuse() {
    // Scenario: ロックを持つ版が落ちた後の生存印では断らない
    let dir = tempfile::tempdir().unwrap();
    write_alive(dir.path(), true, 5);
    let d = decide(
        dir.path(),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    assert!(matches!(d, Decision::Start(_)), "{d:?}");
}

#[test]
fn ch37_official_and_dev_locks_are_in_separate_state_dirs() {
    // Scenario: 正式版と開発版のロックは別の置き場に掛かる
    let dir = tempfile::tempdir().unwrap();
    let _official = hold(dir.path());
    let d = decide(
        &dir.path().join("dev"),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    assert!(matches!(d, Decision::Start(_)), "{d:?}");
}

#[test]
fn ch37_scheduled_launch_does_not_wait_when_the_lock_is_held() {
    let dir = tempfile::tempdir().unwrap();
    let _lock = hold(dir.path());
    let started = std::time::Instant::now();
    let d = decide(
        dir.path(),
        &input(LaunchKind::Scheduled),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    assert!(matches!(d, Decision::AlreadyRunning), "{d:?}");
    assert!(started.elapsed() < Duration::from_millis(150));
}

#[test]
fn ch37_progressing_alive_marker_during_the_watch_refuses_as_running() {
    let dir = tempfile::tempdir().unwrap();
    let _lock = hold(dir.path());
    write_alive(dir.path(), true, 0);
    let stop = Arc::new(AtomicBool::new(false));
    let t = writer(dir.path(), stop.clone());
    let d = decide(
        dir.path(),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    stop.store(true, Ordering::Relaxed);
    t.join().unwrap();
    assert!(matches!(d, Decision::AlreadyRunning), "{d:?}");
}

#[test]
fn ch37_lock_is_exclusive_for_the_same_state_dir() {
    let dir = tempfile::tempdir().unwrap();
    let first = hold(dir.path());
    assert!(try_acquire_lock(dir.path()).unwrap().is_none());
    drop(first);
    assert!(try_acquire_lock(dir.path()).unwrap().is_some());
}

// ---- Task 2: 断るとき・起動できないときの知らせ ----

mod notice {
    use ashiato_collector_windows::start_notice::{report, StartKind, StartOutcome, StartToaster};

    struct Failing;
    impl StartToaster for Failing {
        fn show_start(&self, _message: &str) -> anyhow::Result<()> {
            anyhow::bail!("toast show failed")
        }
    }

    #[derive(Default)]
    struct Recording(std::sync::Mutex<Vec<String>>);
    impl StartToaster for Recording {
        fn show_start(&self, message: &str) -> anyhow::Result<()> {
            self.0.lock().unwrap().push(message.to_owned());
            Ok(())
        }
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn ch37_unavailable_toast_falls_back_to_the_window_and_the_log() {
        // Scenario: 通知を出せないときは、起動した窓に 1 行出す
        let mut window = Vec::new();
        let mut log = Vec::new();
        report(
            StartKind::Manual,
            &StartOutcome::AlreadyRunning,
            Some(&Failing),
            Some(&mut window),
            &mut |line| log.push(line.to_owned()),
        );
        assert_eq!(
            String::from_utf8(window).unwrap(),
            "収集アプリはもう動いています\n"
        );
        assert_eq!(log.len(), 1);
        assert!(log[0].contains("start_notice_unavailable"), "{log:?}");

        // 差出人を登録できない（口が無い）ときも同じ
        let mut window = Vec::new();
        let mut log = Vec::new();
        report(
            StartKind::Manual,
            &StartOutcome::AlreadyRunning,
            None,
            Some(&mut window),
            &mut |line| log.push(line.to_owned()),
        );
        assert_eq!(
            String::from_utf8(window).unwrap(),
            "収集アプリはもう動いています\n"
        );
        assert_eq!(log.len(), 1);
    }

    #[test]
    fn ch37_only_a_manual_launch_notifies_for_each_kind_and_outcome() {
        let outcomes = [
            StartOutcome::AlreadyRunning,
            StartOutcome::MaybePreviousVersion,
            StartOutcome::Unresponsive,
            StartOutcome::Failed("exclusions_invalid"),
        ];
        for (kind, notifies) in [
            (StartKind::Manual, true),
            (StartKind::Autostart, false),
            (StartKind::Update, false),
        ] {
            for outcome in &outcomes {
                let toaster = Recording::default();
                let mut window = Vec::new();
                let mut log = Vec::new();
                report(
                    kind,
                    outcome,
                    Some(&toaster),
                    Some(&mut window),
                    &mut |line| log.push(line.to_owned()),
                );
                let shown = toaster.0.lock().unwrap();
                assert_eq!(shown.len(), usize::from(notifies), "{kind:?} {outcome:?}");
                assert!(window.is_empty(), "通知できたら窓には出さない");
                assert!(log.is_empty(), "出せたのでログに足さない");
            }
        }
    }

    #[test]
    fn ch37_messages_are_fixed_and_carry_only_the_kind() {
        let toaster = Recording::default();
        for outcome in [
            StartOutcome::AlreadyRunning,
            StartOutcome::MaybePreviousVersion,
            StartOutcome::Unresponsive,
            StartOutcome::Failed("exclusions_invalid"),
        ] {
            report(
                StartKind::Manual,
                &outcome,
                Some(&toaster),
                None,
                &mut |_| {},
            );
        }
        assert_eq!(
            *toaster.0.lock().unwrap(),
            vec![
                "収集アプリはもう動いています".to_owned(),
                "前の版の収集アプリが動いているかもしれません。3 分ほど待ってから起動してください"
                    .to_owned(),
                "収集アプリが応答していません。PC を再起動してから起動してください".to_owned(),
                "収集アプリを起動できませんでした（exclusions_invalid）".to_owned(),
            ]
        );
    }

    #[test]
    fn ch37_launch_kind_is_read_from_the_arguments() {
        assert_eq!(StartKind::from_args(&args(&["x"])), StartKind::Manual);
        assert_eq!(
            StartKind::from_args(&args(&["x", "--autostart"])),
            StartKind::Autostart
        );
        assert_eq!(
            StartKind::from_args(&args(&["x", "--collect", "--update"])),
            StartKind::Update
        );
    }
}

#[test]
fn ch37_update_start_is_not_refused_by_a_fresh_lockless_alive_marker() {
    // 更新の窓は前の版を止めてから `--update` で起こす。前の版が止まる前に書き直した生存印で断らない（review/code.md R13）
    let dir = tempfile::tempdir().unwrap();
    write_alive(dir.path(), false, 2);
    let d = decide(dir.path(), &input(LaunchKind::Update), timing(), &SystemEnv).unwrap();
    assert!(matches!(d, Decision::Start(_)), "--update: {d:?}");
    drop(d);
    // 手での起動は同じ印で今どおり断る（D9 の 1 つ目）
    let d = decide(
        dir.path(),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    assert!(matches!(d, Decision::MaybePreviousVersion), "{d:?}");
}

#[test]
fn ch37_previous_version_limits_refuse_just_inside_the_boundary() {
    // D9 の 120 秒・150 秒は境界の内側でも断る（上側だけでなく下側も固定する。review/code.md R6）
    let dir = tempfile::tempdir().unwrap();
    write_alive(dir.path(), false, 119);
    let d = decide(
        dir.path(),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    assert!(
        matches!(d, Decision::MaybePreviousVersion),
        "生存印 119 秒前: {d:?}"
    );
    drop(d);
    std::fs::remove_file(dir.path().join(ALIVE)).unwrap();
    let d = legacy(dir.path(), 149, false, LaunchKind::Interactive);
    assert!(
        matches!(d, Decision::MaybePreviousVersion),
        "印 149 秒前: {d:?}"
    );
}

#[test]
fn ch37_timing_constants_are_pinned() {
    // 本人の決定 D2（見る 3 秒・待つ 60 秒）と、それに依る値・AI の仮の値を固定する（review/code.md R5・R6）
    use ashiato_collector_windows::launch::{
        ALIVE_WATCH, LAST_SEEN_FRESH, LOCK_WAIT, PREVIOUS_ALIVE_FRESH,
    };
    use ashiato_collector_windows::launcher::{CHECKING_AFTER, RESULT_WAIT, STARTUP_WAIT};
    use ashiato_collector_windows::stop::STOP_WAIT;
    assert_eq!(ALIVE_WATCH, Duration::from_secs(3));
    assert_eq!(LOCK_WAIT, Duration::from_secs(60));
    // 差し込みが無ければ、配る組み立てと同じ長さを返す
    if std::env::var_os("ASHIATO_COLLECTOR_TEST_ALIVE_WATCH_MS").is_none()
        && std::env::var_os("ASHIATO_COLLECTOR_TEST_LOCK_WAIT_MS").is_none()
    {
        let t = Timing::from_env();
        assert_eq!((t.watch, t.wait), (ALIVE_WATCH, LOCK_WAIT));
    }
    // 起こした側の待ちは D2 の待ちより長い（D8）
    assert!(RESULT_WAIT > ALIVE_WATCH + LOCK_WAIT);
    assert_eq!(RESULT_WAIT, Duration::from_secs(70));
    assert_eq!(STARTUP_WAIT, Duration::from_secs(60));
    assert_eq!(CHECKING_AFTER, Duration::from_secs(5));
    assert_eq!(PREVIOUS_ALIVE_FRESH, Duration::from_secs(120));
    assert_eq!(LAST_SEEN_FRESH, Duration::from_secs(150));
    assert_eq!(STOP_WAIT, Duration::from_secs(30));
}

fn write_ack(dir: &Path, age_sec: u64) {
    let path = ashiato_collector_windows::update_apply::UpdateLayout::new(dir).ack_path();
    std::fs::write(&path, "{}").unwrap();
    let f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    f.set_modified(std::time::SystemTime::now() - Duration::from_secs(age_sec))
        .unwrap();
}

#[test]
fn ch37_handoff_ack_after_lockless_alive_marker_lets_the_new_one_start() {
    // Scenario: 前の版の更新の窓から上がると、前の版が止まる直前に書いた生存印では断らない
    let dir = tempfile::tempdir().unwrap();
    write_alive(dir.path(), false, 2);
    write_ack(dir.path(), 1);
    // 本番の道（review/code.md R22・R39）: 前の版の更新の窓が版ごとの置き場の新しい版を引数なしで起こすと、
    // 起動の種類は更新になり、この置き場の状態から断らずに始める（Q4 の決定を主に守っているのはこの道）
    {
        use ashiato_collector_windows::launcher::{start_kind, started_by_previous_updater};
        let staged = dir
            .path()
            .join("versions/0.6.0/ashiato-collector-windows.exe");
        let state_text = dir.path().display().to_string();
        let env = |k: &str| match k {
            "ASHIATO_STATE_DIR" => Some(state_text.clone()),
            "ASHIATO_DEVICE_ID" => Some("pc-01".to_owned()),
            _ => None,
        };
        let no_args = vec!["ashiato-collector-windows.exe".to_owned()];
        let previous = started_by_previous_updater(&no_args, &staged, dir.path(), &env);
        assert!(previous);
        let kind = start_kind(&no_args, previous).launch_kind();
        assert_eq!(kind, LaunchKind::Update);
        let d = legacy(dir.path(), 2, true, kind);
        assert!(matches!(d, Decision::Start(_)), "{d:?}");
    }
    // 引数を持つ起動（窓を持つ手での起動など）でも、止まった印が生存印より後なら始める（D9 の 1 つ目の例外）
    let d = legacy(dir.path(), 2, true, LaunchKind::Interactive);
    assert!(matches!(d, Decision::Start(_)), "{d:?}");
    drop(d);
    // 止まった印が無ければ今どおり断る。
    std::fs::remove_file(
        ashiato_collector_windows::update_apply::UpdateLayout::new(dir.path()).ack_path(),
    )
    .unwrap();
    let d = legacy(dir.path(), 2, true, LaunchKind::Interactive);
    assert!(matches!(d, Decision::MaybePreviousVersion), "{d:?}");
}

#[test]
fn ch37_stale_handoff_ack_does_not_hide_a_running_previous_version() {
    // Scenario: 古い止まった印が残っていても、ロックを持たない前の版が動いていれば収集を始めない
    let dir = tempfile::tempdir().unwrap();
    write_alive(dir.path(), false, 2);
    write_ack(dir.path(), 600);
    let d = decide(
        dir.path(),
        &input(LaunchKind::Interactive),
        timing(),
        &SystemEnv,
    )
    .unwrap();
    assert!(matches!(d, Decision::MaybePreviousVersion), "{d:?}");
    drop(d);
    assert!(lock_free(dir.path()), "断った後にロックが外れている");
}
