use chrono::{DateTime, Utc};
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::backup::run::{note_attempt, BackupConfig, ChosenFirstAttempt, StatusRecord};
use crate::backup::{watch_with_progress, BackupProgress, BOOT_SETTLE_LIMIT, RUNNING_LIMIT};
use crate::purge_compaction::MaintenanceLock;

#[cfg(unix)]
async fn watch_once(site: &crate::st30_tests::run::Site, config: BackupConfig) -> BackupProgress {
    let progress = Arc::new(Mutex::new(BackupProgress::new((site.clock())())));
    let (done, received) = tokio::sync::oneshot::channel();
    let done = Arc::new(Mutex::new(Some(done)));
    let task = tokio::spawn(watch_with_progress(
        site.pool.clone(),
        config,
        MaintenanceLock::default(),
        site.clock(),
        move || {
            if let Ok(mut done) = done.lock() {
                if let Some(done) = done.take() {
                    let _ = done.send(());
                }
            }
        },
        progress.clone(),
    ));
    assert!(received.await.is_ok());
    task.abort();
    progress_snapshot(&progress)
}

fn progress_snapshot(progress: &Arc<Mutex<BackupProgress>>) -> BackupProgress {
    match progress.lock() {
        Ok(snapshot) => snapshot.clone(),
        Err(error) => panic!("progress lock poisoned: {error:?}"),
    }
}

fn at(text: &str) -> DateTime<Utc> {
    match text.parse() {
        Ok(value) => value,
        Err(error) => panic!("invalid test timestamp: {text}: {error:?}"),
    }
}

// Scenario: 最初に取りにいった時刻は後の回で書き換わらない
#[test]
fn ch39_record_first_attempt_is_stable() {
    let mut record = StatusRecord::default();
    note_attempt(
        &mut record,
        at("2026-12-07T17:00:00Z"),
        at("2026-12-07T17:01:00Z"),
        false,
    );
    note_attempt(
        &mut record,
        at("2026-12-08T17:00:00Z"),
        at("2026-12-08T17:01:00Z"),
        false,
    );

    assert_eq!(record.first_attempt, Some(at("2026-12-07T17:00:00Z")));
}

// Scenario: 取れた回で、最後に取れた後の最初の失敗の時刻は消える
#[test]
fn ch39_record_success_clears_failing_since() {
    let mut record = StatusRecord::default();
    note_attempt(
        &mut record,
        at("2026-12-07T17:00:00Z"),
        at("2026-12-07T17:01:00Z"),
        false,
    );
    assert_eq!(record.failing_since, Some(at("2026-12-07T17:01:00Z")));

    note_attempt(
        &mut record,
        at("2026-12-08T17:00:00Z"),
        at("2026-12-08T17:01:00Z"),
        true,
    );
    assert_eq!(record.failing_since, None);
}

#[test]
fn ch39_record_reads_legacy_status_without_new_fields() {
    let record: StatusRecord = match serde_json::from_str(r#"{"last_attempt":null}"#) {
        Ok(record) => record,
        Err(error) => panic!("legacy status should deserialize: {error:?}"),
    };
    assert_eq!(record.first_attempt, None);
    assert_eq!(record.failing_since, None);
    assert_eq!(record.chosen_first_attempt, None);
}

#[test]
fn ch39_record_chosen_attempt_can_be_replaced_when_mark_changes() {
    let mut record = StatusRecord {
        chosen_first_attempt: Some(ChosenFirstAttempt {
            mark: "old".to_owned(),
            at: at("2026-12-07T17:00:00Z"),
        }),
        ..StatusRecord::default()
    };
    record.note_chosen_attempt(Some("new"), at("2026-12-08T17:00:00Z"));
    match record.chosen_first_attempt.as_ref() {
        Some(chosen) => {
            assert_eq!(chosen.mark, "new");
            assert_eq!(chosen.at, at("2026-12-08T17:00:00Z"));
        }
        None => panic!("chosen attempt should be recorded"),
    }

    record.note_chosen_attempt(None, at("2026-12-09T17:00:00Z"));
    assert_eq!(record.chosen_first_attempt, None);
}

#[test]
fn ch39_progress_starts_unsettled_and_not_running() {
    let progress = BackupProgress::new(at("2026-12-07T17:00:00Z"));
    assert!(!progress.boot_settled);
    assert_eq!(progress.running_since, None);
}

#[test]
fn ch39_progress_settles_after_idle_review() {
    let mut progress = BackupProgress::new(at("2026-12-07T17:00:00Z"));
    progress.settle();
    assert!(progress.boot_settled);
}

#[test]
fn ch39_progress_records_only_the_running_interval() {
    let mut progress = BackupProgress::new(at("2026-12-07T17:00:00Z"));
    progress.begin_run(at("2026-12-07T18:00:00Z"));
    assert_eq!(progress.running_since, Some(at("2026-12-07T18:00:00Z")));
    progress.finish_run();
    assert_eq!(progress.running_since, None);
    assert!(progress.boot_settled);
}

#[test]
fn ch39_progress_waits_during_boot_settle_window() {
    let progress = BackupProgress::new(at("2026-12-07T17:00:00Z"));
    assert!(progress
        .pending(at("2026-12-07T17:00:00Z") + BOOT_SETTLE_LIMIT - chrono::TimeDelta::seconds(1)));
    assert!(!progress.pending(at("2026-12-07T19:00:00Z")));
}

#[test]
fn ch39_progress_waits_while_a_run_is_within_limit() {
    let mut progress = BackupProgress::new(at("2026-12-07T17:00:00Z"));
    progress.settle();
    progress.begin_run(at("2026-12-07T18:00:00Z"));
    assert!(progress.pending(at("2026-12-08T17:00:00Z")));
    assert!(!progress.pending(at("2026-12-08T18:00:01Z")));
    assert_eq!(RUNNING_LIMIT, chrono::TimeDelta::hours(24));
}

#[test]
fn ch39_progress_boot_window_ends_at_the_declared_limit() {
    let progress = BackupProgress::new(at("2026-12-07T17:00:00Z"));
    assert!(!progress.pending(at("2026-12-07T19:00:00Z")));
}

#[test]
fn ch39_progress_settles_only_after_a_non_take_idle_decision() {
    use crate::backup::plan::Wait;

    assert!(super::backup::settles_boot(Wait::DoneToday));
    assert!(super::backup::settles_boot(Wait::NotYetDue));
    assert!(!super::backup::settles_boot(Wait::BootDelay));
    assert!(!super::backup::settles_boot(Wait::DailyLimit));
}

#[tokio::test]
#[cfg(unix)]
async fn ch39_progress_watch_records_a_real_round_and_clears_running_since() {
    let site = crate::st30_tests::run::Site::new().await;
    let progress = watch_once(&site, site.config_due_now()).await;
    assert!(progress.boot_settled);
    assert_eq!(progress.running_since, None);
}

#[tokio::test]
#[cfg(unix)]
async fn ch39_progress_watch_exposes_running_since_during_a_round() {
    let site = crate::st30_tests::run::Site::new().await;
    let (config, pause) = site.config_paused_due_now();
    let progress = Arc::new(Mutex::new(BackupProgress::new((site.clock())())));
    let (reviewed, received) = tokio::sync::oneshot::channel();
    let reviewed = Arc::new(Mutex::new(Some(reviewed)));
    let task = tokio::spawn(watch_with_progress(
        site.pool.clone(),
        config,
        MaintenanceLock::default(),
        site.clock(),
        move || {
            if let Ok(mut reviewed) = reviewed.lock() {
                if let Some(reviewed) = reviewed.take() {
                    let _ = reviewed.send(());
                }
            }
        },
        progress.clone(),
    ));
    let waiting = tokio::time::timeout(Duration::from_secs(30), async {
        while !pause.exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(waiting.is_ok(), "backup did not reach its pause point");
    assert!(progress_snapshot(&progress).running_since.is_some());
    assert!(fs::remove_file(pause).is_ok());
    assert!(received.await.is_ok());
    task.abort();
    assert_eq!(progress_snapshot(&progress).running_since, None);
}

#[tokio::test]
#[cfg(unix)]
async fn ch39_progress_watch_records_a_failed_round() {
    let site = crate::st30_tests::run::Site::new().await;
    let bad_tool = site.path("tools/bad-pg-basebackup");
    assert!(fs::write(&bad_tool, "#!/bin/sh\nexit 1\n").is_ok());
    assert!(fs::set_permissions(&bad_tool, fs::Permissions::from_mode(0o700)).is_ok());
    let mut config = site.config_due_now();
    config.pg_basebackup = bad_tool;
    let progress = watch_once(&site, config).await;
    assert!(progress.boot_settled);
    assert_eq!(progress.running_since, None);
    assert!(site.status().last_failure.is_some());
}

#[tokio::test]
#[cfg(unix)]
async fn ch39_progress_watch_does_not_settle_while_updating() {
    let site = crate::st30_tests::run::Site::new().await;
    let config = site.config_due_now();
    let Some(parent) = config.update_mark.parent() else {
        panic!("update mark has no parent");
    };
    assert!(fs::create_dir_all(parent).is_ok());
    assert!(fs::write(&config.update_mark, b"updating").is_ok());
    let progress = watch_once(&site, config).await;
    assert!(!progress.boot_settled);
    assert_eq!(progress.running_since, None);
    assert!(site.calls("pg_basebackup").is_empty());
}

#[tokio::test]
#[cfg(unix)]
async fn ch39_progress_watch_settles_before_the_due_time() {
    let site = crate::st30_tests::run::Site::new().await;
    site.set_now(at("2026-11-29T15:30:00Z"));
    let progress = watch_once(&site, site.config()).await;
    assert!(progress.boot_settled);
    assert_eq!(progress.running_since, None);
    assert!(site.calls("pg_basebackup").is_empty());
}

#[tokio::test]
#[cfg(unix)]
async fn ch39_progress_watch_settles_when_today_is_already_taken() {
    let site = crate::st30_tests::run::Site::new().await;
    let _taken = site.taken(crate::backup::plan::SetKind::Full).await;
    tokio::time::pause();
    let progress = Arc::new(Mutex::new(BackupProgress::new((site.clock())())));
    let (reviewed, mut reviews) = tokio::sync::mpsc::unbounded_channel();
    let task = tokio::spawn(watch_with_progress(
        site.pool.clone(),
        site.config(),
        MaintenanceLock::default(),
        site.clock(),
        move || {
            let _ = reviewed.send(());
        },
        progress.clone(),
    ));

    assert!(reviews.recv().await.is_some());
    assert!(!progress_snapshot(&progress).boot_settled);
    let booted_at = (site.clock())();
    site.set_now(booted_at + BOOT_SETTLE_LIMIT + chrono::TimeDelta::seconds(1));
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_secs(60) + Duration::from_millis(1)).await;
    assert!(reviews.recv().await.is_some());

    task.abort();
    let snapshot = progress_snapshot(&progress);
    assert!(snapshot.boot_settled);
    assert_eq!(snapshot.running_since, None);
    assert_eq!(site.calls("pg_basebackup").len(), 1);
    tokio::time::resume();
}

#[tokio::test]
#[cfg(unix)]
async fn ch39_progress_watch_settles_when_chosen_is_unwritable_and_today_is_taken() {
    let site = crate::st30_tests::run::Site::new().await;
    let _taken = site.taken(crate::backup::plan::SetKind::Full).await;
    // 既定の置き場の組は残し、状態の記録だけを失わせる。これで最初の見直しは
    // 選んだ置き場に取りにいく判定になり、既定の置き場の今日の組を fallback として見る。
    fs::write(
        site.config().status_file(),
        serde_json::to_vec(&StatusRecord::default()).unwrap(),
    )
    .unwrap();
    let chosen = site.choose("chosen", "chosen");
    fs::set_permissions(&chosen, fs::Permissions::from_mode(0o500)).unwrap();
    assert!(
        fs::write(chosen.join("denied"), b"").is_err(),
        "権限で書きを断れない利用者（root）で走っている"
    );

    tokio::time::pause();
    let progress = Arc::new(Mutex::new(BackupProgress::new((site.clock())())));
    let (reviewed, mut reviews) = tokio::sync::mpsc::unbounded_channel();
    let lock = MaintenanceLock::default();
    let held = lock.clone().try_lock_owned().unwrap();
    let task = tokio::spawn(watch_with_progress(
        site.pool.clone(),
        site.config(),
        lock,
        site.clock(),
        move || {
            let _ = reviewed.send(());
        },
        progress.clone(),
    ));

    assert!(reviews.recv().await.is_some());
    assert!(!progress_snapshot(&progress).boot_settled);
    let booted_at = (site.clock())();
    site.set_now(booted_at + BOOT_SETTLE_LIMIT + chrono::TimeDelta::seconds(1));
    tokio::task::yield_now().await;
    tokio::time::advance(Duration::from_secs(60) + Duration::from_millis(1)).await;
    assert!(reviews.recv().await.is_some());
    // この回で seen.unwritable と既定の置き場の今日の組がそろうが、保持中の錠が
    // settle を止める。次の回が settled_today の腕を通ったことだけで待ちを解く。
    assert!(!progress_snapshot(&progress).boot_settled);
    drop(held);
    tokio::time::advance(Duration::from_secs(60) + Duration::from_millis(1)).await;
    assert!(reviews.recv().await.is_some());

    task.abort();
    let snapshot = progress_snapshot(&progress);
    assert!(snapshot.boot_settled);
    assert_eq!(snapshot.running_since, None);
    assert_eq!(site.calls("pg_basebackup").len(), 1);
    fs::set_permissions(&chosen, fs::Permissions::from_mode(0o700)).unwrap();
    tokio::time::resume();
}
