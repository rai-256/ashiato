// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 空きの記録・減り方・しきい値・レベル（CH30 D7（仮）・D8（仮））。名前の接頭辞は `ch30_watch_`。
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Days, NaiveDate, TimeZone, Utc};

use crate::backup::run::DriveSpace;
use crate::purge_compaction::Clock;
use crate::storage_watch::{
    drive_name, forecast, measure_and_record, read_history, record, review, write_history, DayRow,
    DriveProbe, Forecast, History, Inputs, Level, Rate, Remaining, Role, WatchConfig, WatchedDrive,
};

const GIB: u64 = 1 << 30;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 6).unwrap()
}

fn ago(days: u64) -> NaiveDate {
    today().checked_sub_days(Days::new(days)).unwrap()
}

fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, mo, d, h, mi, s).unwrap()
}

fn row(day: NaiveDate, free: u64) -> DayRow {
    DayRow {
        day,
        at: utc(2026, 1, 1, 0, 0, 0),
        total: 931 * GIB,
        free,
    }
}

fn drive(name: &str, free: u64, original: bool, backup: bool, rows: Vec<DayRow>) -> WatchedDrive {
    WatchedDrive {
        name: name.to_owned(),
        total: 931 * GIB,
        free,
        original,
        backup,
        rows,
    }
}

/// 30 日前から毎日 `per_day`（バイト）ずつ減って今の空きになった記録つきのドライブ。
fn falling(name: &str, free: u64, per_day: u64, original: bool, backup: bool) -> WatchedDrive {
    drive(
        name,
        free,
        original,
        backup,
        vec![row(ago(30), free + 30 * per_day)],
    )
}

fn run(drives: &[WatchedDrive], next_backup: u64, received: u64, refusing: bool) -> Forecast {
    forecast(&Inputs {
        today: today(),
        drives,
        next_backup_bytes: next_backup,
        received_30d_bytes: received,
        refusing,
    })
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1.0
}

fn threshold(report: &Forecast, drive: usize, role: Role) -> crate::storage_watch::ThresholdReport {
    *report.drives[drive]
        .thresholds
        .iter()
        .find(|t| t.role == role)
        .unwrap()
}

// --- 空きの記録 -----------------------------------------------------------

fn probe(map: &[(&'static str, &'static str, u64, u64)]) -> DriveProbe {
    let map = map.to_vec();
    Arc::new(move |path: &Path| {
        map.iter()
            .find(|(prefix, ..)| path.starts_with(prefix))
            .map(|(_, name, total, free)| {
                (
                    (*name).to_owned(),
                    DriveSpace {
                        total: *total,
                        free: *free,
                    },
                )
            })
    })
}

fn config(
    tmp: &tempfile::TempDir,
    original: Option<&str>,
    backups: &[&str],
    probe: DriveProbe,
) -> WatchConfig {
    let backups: Vec<PathBuf> = backups.iter().map(PathBuf::from).collect();
    WatchConfig {
        original_dir: original.map(PathBuf::from),
        backup_dirs: Arc::new(move || backups.clone()),
        history_file: tmp.path().join("storage").join("free-history.json"),
        probe,
    }
}

fn fixed(at: DateTime<Utc>) -> Clock {
    Arc::new(move || at)
}

// Scenario: 起動すると空きが 1 つ測られて残る
#[tokio::test]
async fn ch30_watch_boot_measures_one_shared_drive() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(
        &tmp,
        Some("/d/originals"),
        &["/d/backups"],
        probe(&[("/d", "C:", 931 * GIB, 49 * GIB)]),
    );
    let at = utc(2026, 12, 6, 1, 0, 0);
    review(&cfg, &fixed(at), &mut None).await;
    let history = read_history(&cfg.history_file);
    assert_eq!(history.drives.len(), 1);
    let rows = &history.drives["C:"];
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].total, rows[0].free, rows[0].at),
        (931 * GIB, 49 * GIB, at)
    );
}

// Scenario: 原本とバックアップの置き場が別のドライブなら 2 つ測る
#[test]
fn ch30_watch_two_drives_when_places_differ() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(
        &tmp,
        Some("/c/originals"),
        &["/e/backups"],
        probe(&[
            ("/c", "C:", 500 * GIB, 200 * GIB),
            ("/e", "E:", 931 * GIB, 400 * GIB),
        ]),
    );
    measure_and_record(&cfg, utc(2026, 12, 6, 1, 0, 0)).unwrap();
    let history = read_history(&cfg.history_file);
    assert_eq!(
        history
            .drives
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["C:", "E:"]
    );
    assert!(history.drives.values().all(|rows| rows.len() == 1));
}

// Scenario: 同じ日に 2 度測ると後の値だけが残る
#[test]
fn ch30_watch_same_day_keeps_the_later_value() {
    let tmp = tempfile::tempdir().unwrap();
    let morning = config(
        &tmp,
        Some("/d/o"),
        &[],
        probe(&[("/d", "C:", 931 * GIB, 49 * GIB)]),
    );
    let evening = config(
        &tmp,
        Some("/d/o"),
        &[],
        probe(&[("/d", "C:", 931 * GIB, 48 * GIB)]),
    );
    // 日本時間の 9:00 と 21:00（同じ日）
    measure_and_record(&morning, utc(2026, 12, 6, 0, 0, 0)).unwrap();
    measure_and_record(&evening, utc(2026, 12, 6, 12, 0, 0)).unwrap();
    let rows = &read_history(&morning.history_file).drives["C:"];
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].free, 48 * GIB);
}

// Scenario: 60 日より前の空きの記録は消える
#[test]
fn ch30_watch_rows_older_than_60_days_are_dropped() {
    let mut history = History::default();
    history.drives.insert(
        "C:".to_owned(),
        (1..=61)
            .rev()
            .map(|back| row(ago(back), 50 * GIB))
            .collect(),
    );
    record(&mut history, "C:", row(today(), 49 * GIB));
    let rows = &history.drives["C:"];
    assert_eq!(rows.len(), 60);
    assert_eq!(rows.first().unwrap().day, ago(59));
    assert!(rows.iter().all(|r| r.day != ago(61)));
    assert_eq!(rows.last().unwrap().day, today());
}

// Scenario: 空きの記録が壊れていても S-01 は止まらない
#[tokio::test]
async fn ch30_watch_corrupt_history_starts_over_from_today() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(
        &tmp,
        Some("/d/o"),
        &[],
        probe(&[("/d", "C:", 931 * GIB, 49 * GIB)]),
    );
    std::fs::create_dir_all(cfg.history_file.parent().unwrap()).unwrap();
    std::fs::write(&cfg.history_file, b"{ not json").unwrap();
    assert_eq!(read_history(&cfg.history_file), History::default());
    review(&cfg, &fixed(utc(2026, 12, 6, 1, 0, 0)), &mut None).await;
    let history = read_history(&cfg.history_file);
    assert_eq!(history.drives["C:"].len(), 1);
    assert_eq!(history.drives["C:"][0].day, today());
}

#[test]
fn ch30_watch_missing_history_is_empty() {
    let tmp = tempfile::tempdir().unwrap();
    assert_eq!(
        read_history(&tmp.path().join("storage").join("none.json")),
        History::default()
    );
}

#[test]
fn ch30_watch_write_replaces_without_leaving_the_temporary_name() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("storage").join("free-history.json");
    let mut history = History::default();
    record(&mut history, "C:", row(today(), 49 * GIB));
    write_history(&file, &history).unwrap();
    record(&mut history, "C:", row(ago(1), 50 * GIB));
    write_history(&file, &history).unwrap();
    assert_eq!(read_history(&file), history);
    assert!(!file.with_extension("json.tmp").exists());
    // 記録の値・ファイルの名前・内容ハッシュのキーを書かない（ドライブごとの行の 4 項目だけ）
    let text = std::fs::read_to_string(&file).unwrap();
    for key in ["day", "at", "total", "free"] {
        assert!(text.contains(&format!("\"{key}\"")));
    }
}

// 日本時間の日の変わり目（UTC 14:59:59 までが前の日、15:00:00 から次の日）
#[tokio::test]
async fn ch30_watch_japan_day_boundary_measures_once_per_japan_day() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = config(
        &tmp,
        Some("/d/o"),
        &[],
        probe(&[("/d", "C:", 931 * GIB, 49 * GIB)]),
    );
    let mut last = None;
    review(&cfg, &fixed(utc(2026, 12, 6, 14, 59, 59)), &mut last).await;
    // 同じ日本時間の日のうちは測り直さない
    review(&cfg, &fixed(utc(2026, 12, 6, 0, 0, 0)), &mut last).await;
    assert_eq!(read_history(&cfg.history_file).drives["C:"].len(), 1);
    review(&cfg, &fixed(utc(2026, 12, 6, 15, 0, 0)), &mut last).await;
    let rows = read_history(&cfg.history_file).drives["C:"].clone();
    assert_eq!(
        rows.iter().map(|r| r.day.to_string()).collect::<Vec<_>>(),
        ["2026-12-06", "2026-12-07"]
    );
}

#[test]
fn ch30_watch_drive_name_is_the_drive_letter() {
    assert_eq!(drive_name(Path::new("C:\\")), "C:");
    assert_eq!(drive_name(Path::new("/")), "/");
    assert_eq!(drive_name(Path::new("/mnt/d/")), "/mnt/d");
}

// --- 減り方と残り日数 -----------------------------------------------------

// Scenario: 30 日分の空きの記録から減り方と残り日数が出る
#[test]
fn ch30_watch_rate_and_remaining_from_30_days() {
    let d = [drive(
        "C:",
        49 * GIB,
        true,
        true,
        vec![row(ago(30), 79 * GIB)],
    )];
    let report = run(&d, 5 * GIB, 0, false);
    let rate = report.drives[0].rate;
    assert!(near(rate.bytes_per_day, GIB as f64));
    assert!(!rate.estimated);
    let backup = threshold(&report, 0, Role::Backup);
    assert_eq!(backup.threshold_bytes, 25 * GIB);
    assert_eq!(backup.remaining, Remaining::Days(24));
    let original = threshold(&report, 0, Role::Original);
    assert_eq!(original.threshold_bytes, 10 * GIB);
    assert_eq!(original.remaining, Remaining::Days(39));
}

// Scenario: 30 日分たまっていなければ、置いた原本の量から見積もる
#[test]
fn ch30_watch_estimates_from_received_originals() {
    let d = [drive(
        "C:",
        100 * GIB,
        true,
        true,
        (1..=5).map(|n| row(ago(n), 100 * GIB)).collect(),
    )];
    let report = run(&d, 0, 3 * GIB, false);
    let rate = report.drives[0].rate;
    assert!(rate.estimated);
    assert!(near(rate.bytes_per_day, 0.2 * GIB as f64));
}

#[test]
fn ch30_watch_estimate_is_single_when_backup_is_elsewhere() {
    let d = [drive("C:", 100 * GIB, true, false, vec![])];
    let rate = run(&d, 0, 3 * GIB, false).drives[0].rate;
    assert!(rate.estimated);
    assert!(near(rate.bytes_per_day, 0.1 * GIB as f64));
}

// Scenario: 29 日前までの記録しか無ければ見積もりになる
#[test]
fn ch30_watch_29_days_of_history_is_an_estimate() {
    let d = [drive(
        "C:",
        49 * GIB,
        true,
        true,
        vec![row(ago(29), 79 * GIB)],
    )];
    let rate: Rate = run(&d, 0, 0, false).drives[0].rate;
    assert!(rate.estimated);
}

#[test]
fn ch30_watch_exactly_30_days_old_row_is_enough() {
    let d = [drive(
        "C:",
        49 * GIB,
        true,
        false,
        vec![
            row(ago(31), 100 * GIB),
            row(ago(30), 79 * GIB),
            row(ago(29), 78 * GIB),
        ],
    )];
    let rate = run(&d, 0, 0, false).drives[0].rate;
    // 30 日前の行（最も新しい古い行）を使う: (79 - 49) / 30
    assert!(!rate.estimated);
    assert!(near(rate.bytes_per_day, GIB as f64));
}

// Scenario: 空きが減っていなければ残り日数は出ない
#[test]
fn ch30_watch_not_decreasing_has_no_remaining_days() {
    let d = [drive(
        "C:",
        200 * GIB,
        true,
        true,
        vec![row(ago(30), 200 * GIB)],
    )];
    let report = run(&d, 0, 0, false);
    assert_eq!(
        threshold(&report, 0, Role::Backup).remaining,
        Remaining::NotDecreasing
    );
    assert_eq!(
        threshold(&report, 0, Role::Original).remaining,
        Remaining::NotDecreasing
    );
    assert_eq!(report.level, Level::Ok);
}

// --- レベル ---------------------------------------------------------------

// Scenario: しきい値まで 30 日を切るとレベルは soon になる
#[test]
fn ch30_watch_level_soon_within_30_days() {
    // バックアップが止まるしきい値 20 GiB（見込み 0）の 25 GiB 上 = 空き 45 GiB。1 日 1 GiB
    let d = [falling("E:", 45 * GIB, GIB, false, true)];
    assert_eq!(run(&d, 0, 0, false).level, Level::Soon);
}

// Scenario: 減り方が遅くても、しきい値から上 10 GiB 以内ならレベルは soon になる
#[test]
fn ch30_watch_level_soon_within_10_gib_above_threshold() {
    // 1 日 0.1 GiB。しきい値の 8 GiB 上（残り 80 日）
    let d = [falling("E:", 28 * GIB, GIB / 10, false, true)];
    let report = run(&d, 0, 0, false);
    assert!(matches!(
        threshold(&report, 0, Role::Backup).remaining,
        Remaining::Days(d) if d >= 70
    ));
    assert_eq!(report.level, Level::Soon);
}

#[test]
fn ch30_watch_level_boundary_exactly_10_gib_above_is_soon() {
    let flat = |free| [drive("E:", free, false, true, vec![row(ago(30), free)])];
    assert_eq!(run(&flat(30 * GIB), 0, 0, false).level, Level::Soon);
    assert_eq!(run(&flat(30 * GIB + 1), 0, 0, false).level, Level::Ok);
}

#[test]
fn ch30_watch_level_boundary_exactly_30_days_is_soon() {
    // 1 日 1 GiB でしきい値の 30 GiB 上 = ちょうど 30 日
    let at = [falling("E:", 50 * GIB, GIB, false, true)];
    assert_eq!(run(&at, 0, 0, false).level, Level::Soon);
    // 1 バイト上なら 30 日を超える
    let over = [falling("E:", 50 * GIB + 1, GIB, false, true)];
    assert_eq!(run(&over, 0, 0, false).level, Level::Ok);
}

// Scenario: しきい値まで 30 日を超えて 10 GiB より上ならレベルは ok
#[test]
fn ch30_watch_level_ok_when_far_and_above_margin() {
    // 1 日 0.5 GiB。バックアップのドライブはしきい値の 20 GiB 上、原本のドライブは 35 GiB 上
    let d = [
        falling("C:", 45 * GIB, GIB / 2, true, false),
        falling("E:", 40 * GIB, GIB / 2, false, true),
    ];
    let report = run(&d, 0, 0, false);
    assert!(matches!(
        threshold(&report, 1, Role::Backup).remaining,
        Remaining::Days(40)
    ));
    assert_eq!(report.level, Level::Ok);
}

// Scenario: 空きがバックアップが止まるしきい値を割るとレベルは backup_stopped になる
#[test]
fn ch30_watch_level_backup_stopped_below_backup_threshold() {
    let d = [drive("E:", 22 * GIB, false, true, vec![])];
    let report = run(&d, 5 * GIB, 0, false);
    let backup = threshold(&report, 0, Role::Backup);
    assert_eq!(backup.threshold_bytes, 25 * GIB);
    assert!(backup.below);
    assert_eq!(backup.remaining, Remaining::Passed);
    assert_eq!(report.level, Level::BackupStopped);
}

// Scenario: 原本を断っているとレベルは refusing になる
#[test]
fn ch30_watch_level_refusing_when_originals_are_refused() {
    let d = [drive("C:", 9 * GIB, true, false, vec![])];
    assert_eq!(run(&d, 0, 0, true).level, Level::Refusing);
}

// Scenario: 空きが下限より上でも、大きい本文を断った後はレベルは refusing になる
#[test]
fn ch30_watch_level_refusing_after_a_big_body_was_refused() {
    let d = [drive("C:", 10 * GIB + GIB / 2, true, false, vec![])];
    let report = run(&d, 0, 0, true);
    assert!(!threshold(&report, 0, Role::Original).below);
    assert_eq!(report.level, Level::Refusing);
}

#[test]
fn ch30_watch_level_refusing_is_heavier_than_backup_stopped() {
    let d = [
        drive("C:", 9 * GIB, true, false, vec![]),
        drive("E:", 22 * GIB, false, true, vec![]),
    ];
    assert_eq!(run(&d, 5 * GIB, 0, false).level, Level::Refusing);
}

// Scenario: 別のドライブのバックアップは、そのドライブのしきい値で決まる
#[test]
fn ch30_watch_backup_on_another_drive_uses_its_own_threshold() {
    let d = [
        drive("C:", 200 * GIB, true, false, vec![]),
        drive("E:", 22 * GIB, false, true, vec![]),
    ];
    let report = run(&d, 5 * GIB, 0, false);
    assert_eq!(report.level, Level::BackupStopped);
    assert!(!threshold(&report, 0, Role::Original).below);
    assert!(threshold(&report, 1, Role::Backup).below);
    assert_eq!(report.drives[0].thresholds.len(), 1);
}

// Scenario: 年あたりの増え方が目安と並んで出る
#[test]
fn ch30_watch_yearly_growth_is_shown_with_the_guide() {
    // 1 日 0.3 GiB（30 日で 9 GiB）
    let d = [falling("C:", 100 * GIB, GIB * 3 / 10 + 1, true, false)];
    let report = run(&d, 0, 0, false);
    assert!((report.drives[0].yearly_bytes / GIB as f64 - 109.5).abs() < 0.1);
    assert_eq!(report.yearly_guide_bytes, 100 * GIB);
}
