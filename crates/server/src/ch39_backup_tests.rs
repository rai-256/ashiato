use chrono::{DateTime, Utc};
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

use crate::backup::run::{note_attempt, BackupConfig, ChosenFirstAttempt, StatusRecord};
use crate::backup::{watch_with_progress, BackupProgress, BOOT_SETTLE_LIMIT, RUNNING_LIMIT};
use crate::purge_compaction::MaintenanceLock;

#[cfg(unix)]
async fn watch_once(site: &crate::st30_tests::run::Site, config: BackupConfig) -> BackupProgress {
    let progress = Arc::new(Mutex::new(BackupProgress::new(at("2026-11-29T17:00:00Z"))));
    let (done, received) = tokio::sync::oneshot::channel();
    let done = Arc::new(Mutex::new(Some(done)));
    let task = tokio::spawn(watch_with_progress(
        site.pool.clone(),
        config,
        MaintenanceLock::default(),
        site.clock(),
        move || {
            if let Some(done) = done.lock().unwrap().take() {
                let _ = done.send(());
            }
        },
        progress.clone(),
    ));
    received.await.unwrap();
    task.abort();
    let snapshot = progress.lock().unwrap().clone();
    snapshot
}

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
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
    let record: StatusRecord = serde_json::from_str(r#"{"last_attempt":null}"#).unwrap();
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
    assert_eq!(record.chosen_first_attempt.as_ref().unwrap().mark, "new");
    assert_eq!(
        record.chosen_first_attempt.as_ref().unwrap().at,
        at("2026-12-08T17:00:00Z")
    );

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
async fn ch39_progress_watch_records_a_failed_round() {
    let site = crate::st30_tests::run::Site::new().await;
    let bad_tool = site.path("tools/bad-pg-basebackup");
    fs::write(&bad_tool, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&bad_tool, fs::Permissions::from_mode(0o700)).unwrap();
    let mut config = site.config_due_now();
    config.pg_basebackup = bad_tool;
    let progress = watch_once(&site, config).await;
    assert!(progress.boot_settled);
    assert_eq!(progress.running_since, None);
}

#[tokio::test]
#[cfg(unix)]
async fn ch39_progress_watch_does_not_settle_while_updating() {
    let site = crate::st30_tests::run::Site::new().await;
    let config = site.config_due_now();
    fs::create_dir_all(config.update_mark.parent().unwrap()).unwrap();
    fs::write(&config.update_mark, b"updating").unwrap();
    let progress = watch_once(&site, config).await;
    assert!(!progress.boot_settled);
    assert_eq!(progress.running_since, None);
}

#[tokio::test]
#[cfg(unix)]
async fn ch39_progress_watch_settles_before_the_due_time() {
    let site = crate::st30_tests::run::Site::new().await;
    site.set_now(at("2026-11-29T15:30:00Z"));
    let progress = watch_once(&site, site.config()).await;
    assert!(progress.boot_settled);
    assert_eq!(progress.running_since, None);
}
