#![allow(clippy::unwrap_used)]
//! CH37 Task 4: わざと止める命令 `stop`。止める頼みを受ける側を試験の thread で回す。

use ashiato_collector_windows::launch::{try_acquire_lock, SystemEnv};
use ashiato_collector_windows::marker::Marker;
use ashiato_collector_windows::stop::{
    acknowledge_stop, run_stop, take_stop_request, StopOutcome, STOPPED_BY_USER,
};
use chrono::{Duration as Cd, Utc};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const REQUEST: &str = "stop-request.json";

/// 収集のプロセスの見回りの代わり。頼みを受けたら `rt.stop()` の代わりに印を書いてから応答する。
fn collector(
    dir: &Path,
    started_at: chrono::DateTime<Utc>,
    done: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    let dir = dir.to_owned();
    std::thread::spawn(move || {
        while !done.load(Ordering::Relaxed) {
            if take_stop_request(&dir, started_at).unwrap() {
                std::thread::sleep(Duration::from_millis(300)); // rt.stop() の間
                let marker = Marker::new(&dir);
                marker.touch(Utc::now()).unwrap();
                marker.mark_clean_stop().unwrap();
                acknowledge_stop(&dir).unwrap();
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    })
}

#[test]
fn ch37_stop_when_not_running_touches_no_marker() {
    // Scenario: 動いていないときの stop は何もしない
    let dir = tempfile::tempdir().unwrap();
    let marker = Marker::new(dir.path());
    marker.touch(Utc::now() - Cd::hours(3)).unwrap();
    marker.mark_clean_stop().unwrap();
    let seen = std::fs::read(dir.path().join("last-seen.txt")).unwrap();
    let clean = std::fs::read(dir.path().join("clean-stop.txt")).unwrap();

    let outcome = run_stop(dir.path(), Duration::from_secs(5), &SystemEnv).unwrap();

    assert_eq!(outcome, StopOutcome::NotRunning);
    assert_eq!(outcome.exit_code(), 0);
    assert_eq!(
        std::fs::read(dir.path().join("last-seen.txt")).unwrap(),
        seen
    );
    assert_eq!(
        std::fs::read(dir.path().join("clean-stop.txt")).unwrap(),
        clean
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join(STOPPED_BY_USER)).unwrap(),
        "動いていません。次に手で起動するまで、定期起動からは起こしません"
    );
    assert!(!dir.path().join(REQUEST).exists());
}

#[test]
fn ch37_stop_reports_stopped_only_after_the_collector_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let _lock = try_acquire_lock(dir.path()).unwrap().unwrap();
    let done = Arc::new(AtomicBool::new(false));
    let t = collector(dir.path(), Utc::now() - Cd::seconds(1), done.clone());

    let outcome = run_stop(dir.path(), Duration::from_secs(10), &SystemEnv).unwrap();

    t.join().unwrap();
    assert_eq!(outcome, StopOutcome::Stopped);
    assert_eq!(outcome.exit_code(), 0);
    // 応答は rt.stop() の後: 止まった印が先に書かれている
    assert!(Marker::new(dir.path()).has_clean_stop());
    assert!(dir.path().join(STOPPED_BY_USER).exists());
    assert!(!dir.path().join(REQUEST).exists());
    assert!(!dir.path().join("stop-request.ack.json").exists());
}

#[test]
fn ch37_stop_request_older_than_the_start_is_removed_unaccepted() {
    let dir = tempfile::tempdir().unwrap();
    let old = (Utc::now() - Cd::minutes(5)).to_rfc3339();
    std::fs::write(dir.path().join(REQUEST), format!(r#"{{"at":"{old}"}}"#)).unwrap();

    let accepted = take_stop_request(dir.path(), Utc::now()).unwrap();

    assert!(!accepted);
    assert!(!dir.path().join(REQUEST).exists());
    assert!(!dir.path().join("stop-request.ack.json").exists());
    // 読めない頼みも受けずに消す
    std::fs::write(dir.path().join(REQUEST), b"{").unwrap();
    assert!(!take_stop_request(dir.path(), Utc::now()).unwrap());
    assert!(!dir.path().join(REQUEST).exists());
}

#[test]
fn ch37_stop_that_gets_no_answer_removes_the_request_and_fails() {
    let dir = tempfile::tempdir().unwrap();
    let _lock = try_acquire_lock(dir.path()).unwrap().unwrap();

    let outcome = run_stop(dir.path(), Duration::from_millis(300), &SystemEnv).unwrap();

    assert_eq!(outcome, StopOutcome::NotStopped);
    assert_eq!(outcome.exit_code(), 1);
    assert_eq!(outcome.message(), "止まりませんでした");
    assert!(!dir.path().join(REQUEST).exists());
    assert!(!dir.path().join(STOPPED_BY_USER).exists());
}

#[test]
fn ch37_serve_stop_request_acknowledges_only_after_stop_ran() {
    let dir = tempfile::tempdir().unwrap();
    let started = Utc::now() - Cd::seconds(1);
    std::fs::write(
        dir.path().join(REQUEST),
        serde_json::json!({ "at": Utc::now() }).to_string(),
    )
    .unwrap();
    let ack = dir.path().join("stop-request.ack.json");
    let ran = std::cell::Cell::new(false);
    let served = ashiato_collector_windows::stop::serve_stop_request(dir.path(), started, || {
        assert!(!ack.exists(), "stop の前に止まった印を書いてはいけない");
        ran.set(true);
    })
    .unwrap();
    assert!(served && ran.get());
    assert!(ack.exists());
    assert!(!dir.path().join(REQUEST).exists());
    // 頼みが無ければ stop は呼ばれず、印も書かれない
    std::fs::remove_file(&ack).unwrap();
    let again = ashiato_collector_windows::stop::serve_stop_request(dir.path(), started, || {
        panic!("頼みが無いのに stop を呼んだ")
    })
    .unwrap();
    assert!(!again && !ack.exists());
}

#[test]
fn ch37_scheduled_start_keeps_the_stop_mark_and_does_not_start() {
    // 起こした側が印を見た後、子がロックを取るまでに `stop` が印を書いても、定期起動はそれを消さない（review/code.md R9）
    use ashiato_collector_windows::launch::LaunchKind;
    use ashiato_collector_windows::stop::settle_stopped_by_user;
    let dir = tempfile::tempdir().unwrap();
    let mark = dir.path().join(STOPPED_BY_USER);
    std::fs::write(&mark, "止めました").unwrap();
    assert!(!settle_stopped_by_user(dir.path(), LaunchKind::Scheduled));
    assert!(mark.exists(), "定期起動は印を消さない");
    // 手での起動・自動起動・更新の起動は印を消して始める
    assert!(settle_stopped_by_user(dir.path(), LaunchKind::Interactive));
    assert!(!mark.exists());
    std::fs::write(&mark, "止めました").unwrap();
    assert!(settle_stopped_by_user(dir.path(), LaunchKind::Update));
    assert!(!mark.exists());
    // 印が無ければ定期起動も始める
    assert!(settle_stopped_by_user(dir.path(), LaunchKind::Scheduled));
}

#[test]
fn ch37_unreadable_stop_request_does_not_end_the_collector() {
    // 頼みのファイルを一瞬読めないだけでは、収集を終わらせず次の見回りで読み直す（review/code.md R15）
    let dir = tempfile::tempdir().unwrap();
    // 読めない形（ファイルの名前の場所にフォルダ）
    std::fs::create_dir(dir.path().join(REQUEST)).unwrap();
    let served =
        ashiato_collector_windows::stop::serve_stop_request(dir.path(), Utc::now(), || {
            panic!("読めない頼みで stop を呼んだ")
        })
        .unwrap();
    assert!(!served);
    // 読めるようになれば受ける
    std::fs::remove_dir(dir.path().join(REQUEST)).unwrap();
    let started = Utc::now() - Cd::seconds(1);
    std::fs::write(
        dir.path().join(REQUEST),
        serde_json::json!({ "at": Utc::now() }).to_string(),
    )
    .unwrap();
    let ran = std::cell::Cell::new(false);
    let served =
        ashiato_collector_windows::stop::serve_stop_request(dir.path(), started, || ran.set(true))
            .unwrap();
    assert!(served && ran.get());
}
