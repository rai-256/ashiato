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
