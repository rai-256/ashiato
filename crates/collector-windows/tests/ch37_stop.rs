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
    // 窓の文（main.rs が `message()` をそのまま出す）も長い文に固定する（review/code.md R30）
    assert_eq!(
        outcome.message(),
        "動いていません。次に手で起動するまで、定期起動からは起こしません"
    );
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

#[test]
fn ch37_stop_writes_the_mark_before_the_collector_stops() {
    // 収集が止まってから印を書くまでの間に、定期起動が起こし直さない（review/code.md R19）
    let dir = tempfile::tempdir().unwrap();
    let lock = try_acquire_lock(dir.path()).unwrap().unwrap();
    let mark = dir.path().join(STOPPED_BY_USER);
    let seen_mark = {
        let dir = dir.path().to_owned();
        let mark = mark.clone();
        std::thread::spawn(move || loop {
            if take_stop_request(&dir, Utc::now() - Cd::seconds(5)).unwrap() {
                // 頼みを受けた時点で、印はもう書かれている
                let seen = mark.exists();
                acknowledge_stop(&dir).unwrap();
                drop(lock);
                return seen;
            }
            std::thread::sleep(Duration::from_millis(10));
        })
    };
    let outcome = run_stop(dir.path(), Duration::from_secs(10), &SystemEnv).unwrap();
    assert!(seen_mark.join().unwrap(), "頼みより先に印を書く");
    assert_eq!(outcome, StopOutcome::Stopped);
    assert!(mark.exists());
}

#[test]
fn ch37_stop_not_running_holds_the_lock_while_writing_the_mark() {
    // 動いていないときは、ロックを持ったまま印を書く（その間に定期起動の子がロックを取らない。R19）
    let dir = tempfile::tempdir().unwrap();
    let outcome = run_stop(dir.path(), Duration::from_secs(1), &SystemEnv).unwrap();
    assert_eq!(outcome, StopOutcome::NotRunning);
    // 終わった後はロックを手放している
    assert!(try_acquire_lock(dir.path()).unwrap().is_some());
    assert!(dir.path().join(STOPPED_BY_USER).exists());
}

#[test]
fn ch37_stop_treats_a_released_lock_as_stopped_without_an_answer() {
    // 収集が止まったのに応答を書けなかったときも、ロックが外れれば止めたと読み、印を残す（review/code.md R24）
    let dir = tempfile::tempdir().unwrap();
    let lock = try_acquire_lock(dir.path()).unwrap().unwrap();
    let t = {
        let dir = dir.path().to_owned();
        std::thread::spawn(move || loop {
            if take_stop_request(&dir, Utc::now() - Cd::seconds(5)).unwrap() {
                // rt.stop() の後、応答を書けずに終わる
                drop(lock);
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        })
    };
    let started = std::time::Instant::now();
    let outcome = run_stop(dir.path(), Duration::from_secs(10), &SystemEnv).unwrap();
    t.join().unwrap();
    assert_eq!(outcome, StopOutcome::Stopped);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "待ちの上限まで待たない"
    );
    assert!(dir.path().join(STOPPED_BY_USER).exists());
    // 頼みはこの収集のプロセスが受けて消した
    assert!(!dir.path().join(REQUEST).exists());
}

#[test]
fn ch37_unanswered_stop_keeps_an_earlier_mark() {
    // 止まらなかったときに消すのは、この stop が書いた印だけ
    let dir = tempfile::tempdir().unwrap();
    let _lock = try_acquire_lock(dir.path()).unwrap().unwrap();
    std::fs::write(dir.path().join(STOPPED_BY_USER), "前の印").unwrap();
    let outcome = run_stop(dir.path(), Duration::from_millis(200), &SystemEnv).unwrap();
    assert_eq!(outcome, StopOutcome::NotStopped);
    assert!(dir.path().join(STOPPED_BY_USER).exists());
}

/// 待つ間の眠りを数え、最後の眠りで収集のプロセスの終わり（ロックを手放す）を起こす。
struct ReleaseAtLastSleep {
    lock: std::cell::RefCell<Option<std::fs::File>>,
    sleeps_left: std::cell::Cell<u32>,
}

impl ashiato_collector_windows::launch::Env for ReleaseAtLastSleep {
    fn now(&self) -> chrono::DateTime<Utc> {
        Utc::now()
    }
    fn sleep(&self, _d: Duration) {
        let left = self.sleeps_left.get().saturating_sub(1);
        self.sleeps_left.set(left);
        if left == 0 {
            self.lock.borrow_mut().take();
        }
    }
}

#[test]
fn ch37_stop_that_stops_right_at_the_deadline_reports_stopped() {
    // 締め切りの見回りで止まっていれば「止めました」にし、書いた印を残す（review/code.md R33）
    let dir = tempfile::tempdir().unwrap();
    let env = ReleaseAtLastSleep {
        lock: std::cell::RefCell::new(Some(try_acquire_lock(dir.path()).unwrap().unwrap())),
        // 200ms を 50ms ごと: 4 回目の眠りの後が締め切り
        sleeps_left: std::cell::Cell::new(4),
    };
    let outcome = run_stop(dir.path(), Duration::from_millis(200), &env).unwrap();
    assert_eq!(outcome, StopOutcome::Stopped);
    assert!(dir.path().join(STOPPED_BY_USER).exists());
    // 締め切りでは頼みを消している
    assert!(!dir.path().join(REQUEST).exists());
}

#[test]
fn ch37_clearing_the_stop_mark_reports_a_failure_other_than_absence() {
    // 無いのは失敗でない。消せないときは false（ログに 1 行。review/code.md R34）
    use ashiato_collector_windows::stop::clear_stopped_by_user;
    let dir = tempfile::tempdir().unwrap();
    assert!(clear_stopped_by_user(dir.path()));
    std::fs::write(dir.path().join(STOPPED_BY_USER), "印").unwrap();
    assert!(clear_stopped_by_user(dir.path()));
    assert!(!dir.path().join(STOPPED_BY_USER).exists());
    // 同じ名前のフォルダは remove_file で消せない
    std::fs::create_dir(dir.path().join(STOPPED_BY_USER)).unwrap();
    assert!(!clear_stopped_by_user(dir.path()));
}
