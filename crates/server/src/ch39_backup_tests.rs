use chrono::{DateTime, Utc};

use crate::backup::run::{note_attempt, ChosenFirstAttempt, StatusRecord};
use crate::backup::{BackupProgress, BOOT_SETTLE_LIMIT, RUNNING_LIMIT};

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
