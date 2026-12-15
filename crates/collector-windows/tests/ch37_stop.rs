#![allow(clippy::unwrap_used)]
//! CH37 Task 4: わざと止める命令 `stop`。止める頼みを受ける側を試験の thread で回す。

use ashiato_collector_windows::launch::{try_acquire_lock, SystemEnv};
use ashiato_collector_windows::marker::Marker;
use ashiato_collector_windows::stop::{
    acknowledge_stop, clear_taken_request, run_stop, run_stop_observing, take_stop_request,
    take_stop_request_moving, Observed, StopOutcome, STOPPED_BY_USER,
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
    // 受けなかった頼みは受けた頼みとして残さない（review/code.md R51）
    assert!(!dir.path().join("stop-request.taken.json").exists());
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
                // rt.stop()（正しく止めた印を書く）の後、応答を書けずに終わる
                Marker::new(&dir).mark_clean_stop().unwrap();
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

#[test]
fn ch37_stop_that_stops_right_at_the_deadline_reports_stopped() {
    // 締め切りの見回りでは頼みを**先に**消してから止まったかを見る（review/code.md R33・R41）。
    // 見る口を差し替え、「頼みが消えた後に見れば止まっている」収集を置く: 頼みを受けて止まるのが、
    // 見てから消すまでの隙に当たった場面。見てから消す並びに戻すと NotStopped になり、印も消える
    let dir = tempfile::tempdir().unwrap();
    let _lock = try_acquire_lock(dir.path()).unwrap().unwrap();
    let request = dir.path().join(REQUEST);
    let mut observe = |_: &Path| {
        if request.exists() {
            Observed::Running
        } else {
            Observed::Answered
        }
    };
    let outcome = run_stop_observing(
        dir.path(),
        Duration::from_millis(200),
        &SystemEnv,
        &mut observe,
    )
    .unwrap();
    assert_eq!(outcome, StopOutcome::Stopped);
    assert!(dir.path().join(STOPPED_BY_USER).exists());
    assert!(!request.exists());
}

#[test]
fn ch37_stop_tells_apart_a_collector_that_had_ended_without_stopping() {
    // Scenario: stop の前に終わっていた収集アプリは、止めたと出さない
    // 応答が無いままロックが外れ、正しく止めた印も無い: 頼みと無関係に落ちていた（review/code.md R42）。
    // 止めたかった意図には合うので印は残して 0 で終わるが、窓には「止めました」と出さない
    let dir = tempfile::tempdir().unwrap();
    let lock = try_acquire_lock(dir.path()).unwrap().unwrap();
    let t = {
        let dir = dir.path().to_owned();
        std::thread::spawn(move || loop {
            if dir.join(REQUEST).exists() {
                // 頼みを受けずに落ちる（rt.stop() も応答も無い）
                drop(lock);
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        })
    };
    let outcome = run_stop(dir.path(), Duration::from_secs(10), &SystemEnv).unwrap();
    t.join().unwrap();
    assert_eq!(outcome, StopOutcome::EndedWithoutStopping);
    assert_eq!(outcome.exit_code(), 0);
    assert_eq!(
        outcome.message(),
        "収集アプリは止める前に終わっていました（正しく止めた印がありません）。次に手で起動するまで、定期起動からは起こしません"
    );
    assert!(dir.path().join(STOPPED_BY_USER).exists());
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

#[test]
fn ch37_stop_keeps_the_mark_when_the_collector_took_the_request_but_is_still_stopping() {
    // 締め切りに収集が頼みを受けて止まる途中（`rt.stop()` の中の送信）なら、窓は spec どおり「止まりませんでした」・1 だが、
    // わざと止めた印は消さない。収集はこの後に止まり、印が無いと定期起動が起こし直す（review/code.md R44）
    let dir = tempfile::tempdir().unwrap();
    let _lock = try_acquire_lock(dir.path()).unwrap().unwrap();
    let started_at = Utc::now() - Cd::seconds(5);
    let mut observe = |dir: &Path| {
        // 収集が頼みを受けたが、まだ止まっていない
        let _ = take_stop_request(dir, started_at).unwrap();
        Observed::Running
    };
    let outcome = run_stop_observing(
        dir.path(),
        Duration::from_millis(200),
        &SystemEnv,
        &mut observe,
    )
    .unwrap();
    assert_eq!(outcome, StopOutcome::NotStopped);
    assert_eq!(outcome.exit_code(), 1);
    assert!(dir.path().join(STOPPED_BY_USER).exists());
    assert!(!dir.path().join(REQUEST).exists());
}

#[test]
fn ch37_stop_does_not_read_an_earlier_clean_stop_mark_as_this_one() {
    // 前の回の正しく止めた印が残ったまま、収集が頼みを受けずに落ちた: 今の回の印と読まない（review/code.md R49）
    let dir = tempfile::tempdir().unwrap();
    Marker::new(dir.path()).mark_clean_stop().unwrap();
    let earlier = std::time::SystemTime::now() - Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(dir.path().join("clean-stop.txt"))
        .unwrap()
        .set_modified(earlier)
        .unwrap();
    let lock = try_acquire_lock(dir.path()).unwrap().unwrap();
    let t = {
        let dir = dir.path().to_owned();
        std::thread::spawn(move || loop {
            if dir.join(REQUEST).exists() {
                drop(lock); // 頼みを受けずに落ちる
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        })
    };
    let outcome = run_stop(dir.path(), Duration::from_secs(10), &SystemEnv).unwrap();
    t.join().unwrap();
    assert_eq!(outcome, StopOutcome::EndedWithoutStopping);
    assert!(dir.path().join(STOPPED_BY_USER).exists());
}

#[test]
fn ch37_stop_clears_its_mark_when_another_stop_removed_the_request() {
    // 締め切りに頼みが無くても、収集が受けたのでなく、ほかの `stop` が消しただけなら収集は止まらない:
    // この `stop` が書いた印を消す（review/code.md R51）。前の回に受けた頼みが残っていても数えない
    let dir = tempfile::tempdir().unwrap();
    let _lock = try_acquire_lock(dir.path()).unwrap().unwrap();
    let old = (Utc::now() - Cd::hours(1)).to_rfc3339();
    std::fs::write(
        dir.path().join("stop-request.taken.json"),
        format!(r#"{{"at":"{old}"}}"#),
    )
    .unwrap();
    let request = dir.path().join(REQUEST);
    let mut observe = |_: &Path| {
        let _ = std::fs::remove_file(&request); // ほかの `stop` の締め切り
        Observed::Running
    };
    let outcome = run_stop_observing(
        dir.path(),
        Duration::from_millis(200),
        &SystemEnv,
        &mut observe,
    )
    .unwrap();
    assert_eq!(outcome, StopOutcome::NotStopped);
    assert!(!dir.path().join(STOPPED_BY_USER).exists());
}

#[test]
fn ch37_stop_keeps_the_mark_when_the_collector_could_not_move_the_taken_request() {
    // 収集が受けた頼みを移せなかった（名前を変えられない）ときも、受けた頼みを書いてから頼みを消す:
    // 締め切りに収集が止まる途中なら、わざと止めた印は消さない（R44 の結末を戻さない。review/code.md R52）
    let dir = tempfile::tempdir().unwrap();
    let _lock = try_acquire_lock(dir.path()).unwrap().unwrap();
    let started_at = Utc::now() - Cd::seconds(5);
    let mut observe = |dir: &Path| {
        let mut cannot_move = |_: &Path, _: &Path| Err(std::io::Error::other("移せない（試験）"));
        let _ = take_stop_request_moving(dir, started_at, &mut cannot_move).unwrap();
        Observed::Running
    };
    let outcome = run_stop_observing(
        dir.path(),
        Duration::from_millis(200),
        &SystemEnv,
        &mut observe,
    )
    .unwrap();
    assert_eq!(outcome, StopOutcome::NotStopped);
    assert!(dir.path().join(STOPPED_BY_USER).exists());
    assert!(!dir.path().join(REQUEST).exists());
    assert!(dir.path().join("stop-request.taken.json").exists());
}

#[test]
fn ch37_collection_start_removes_the_previous_taken_request() {
    // 前の回に受けた頼みは、収集を始めるときに消す（置き場に残し続けない。review/code.md R53）
    let dir = tempfile::tempdir().unwrap();
    let taken = dir.path().join("stop-request.taken.json");
    clear_taken_request(dir.path()); // 無くても何もしない
    std::fs::write(&taken, format!(r#"{{"at":"{}"}}"#, Utc::now().to_rfc3339())).unwrap();
    clear_taken_request(dir.path());
    assert!(!taken.exists());
}
