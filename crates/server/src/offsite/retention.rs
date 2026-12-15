//! 拠点外のスナップショットの確かめと 12 か月保持。

use anyhow::Result;
use chrono::{DateTime, Datelike, Days, FixedOffset, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

use super::restic::{Restic, ResticError, ResticFailure, ResticJson};
use super::sender::ClockDecision;

const JST: FixedOffset = FixedOffset::east_opt(9 * 60 * 60).expect("日本の UTC オフセットは有効");

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetentionState {
    pub last_sent_snapshot: Option<String>,
    pub last_sent_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub clock_ahead: Vec<ClockAhead>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClockAhead {
    pub previous: NaiveDate,
    pub current: NaiveDate,
    pub extra_days: i64,
    #[serde(default)]
    pub last_seq: BTreeMap<String, u64>,
    #[serde(default)]
    pub reduced: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetentionOutcome {
    Verified,
    SourceUnreadable,
}

pub fn twelve_months_before(date: NaiveDate) -> NaiveDate {
    let year = date.year() - 1;
    let month = date.month();
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).expect("1 月 1 日は有効な日付")
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).expect("月初は有効な日付")
    };
    let last_day = (next - Days::new(1)).day();
    NaiveDate::from_ymd_opt(year, month, date.day().min(last_day)).expect("月末日は有効な日付")
}

fn japan_date(time: DateTime<Utc>) -> NaiveDate {
    time.with_timezone(&JST).date_naive()
}
fn tagged(snapshot: &ResticJson, set: &str, tag: &str) -> bool {
    snapshot.tags.as_ref().is_some_and(|tags| {
        tags.iter().any(|value| value == tag)
            && tags.iter().any(|value| value == &format!("set={set}"))
    })
}
fn snapshot_seq(snapshot: &ResticJson) -> Option<u64> {
    snapshot
        .tags
        .as_ref()?
        .iter()
        .find_map(|tag| tag.strip_prefix("seq=")?.parse().ok())
}
fn serial_return(snapshots: &[ResticJson], set: &str) -> Option<DateTime<Utc>> {
    let mut ordered = snapshots
        .iter()
        .filter(|snapshot| tagged(snapshot, set, "full") || tagged(snapshot, set, "part"))
        .filter_map(|snapshot| Some((snapshot.time?, snapshot_seq(snapshot)?)))
        .collect::<Vec<_>>();
    ordered.sort_by_key(|(time, _)| *time);
    ordered
        .windows(2)
        .find(|pair| pair[1].1 < pair[0].1)
        .map(|pair| pair[1].0)
}

fn inferred_return(
    snapshots: &[ResticJson],
    set: &str,
    current_date: NaiveDate,
    jumps: &[ClockAhead],
) -> Option<DateTime<Utc>> {
    if jumps.is_empty() {
        return None;
    }
    let current = snapshots
        .iter()
        .filter(|snapshot| tagged(snapshot, set, "full") || tagged(snapshot, set, "part"))
        .filter(|snapshot| {
            snapshot
                .time
                .is_some_and(|time| japan_date(time) <= current_date)
        })
        .filter_map(|snapshot| Some((snapshot.time?, snapshot_seq(snapshot)?)))
        .max_by_key(|(time, _)| *time);
    let current_seq = current.map(|(_, seq)| seq)?;
    let sequence_is_after_jump = |seq: u64| {
        jumps
            .iter()
            .any(|jump| jump.last_seq.is_empty() || jump.last_seq.values().all(|last| seq > *last))
    };
    let future = snapshots
        .iter()
        .filter(|snapshot| tagged(snapshot, set, "full") || tagged(snapshot, set, "part"))
        .filter_map(|snapshot| {
            let time = snapshot.time?;
            let seq = snapshot_seq(snapshot)?;
            Some((time, japan_date(time), seq))
        })
        .filter(|(_, date, seq)| {
            *date > current_date
                && *seq < current_seq
                && sequence_is_after_jump(current_seq)
                && jumps.iter().any(|jump| *date >= jump.current)
        })
        .max_by_key(|(time, _, _)| *time)
        .map(|(time, _, _)| time);
    future.or_else(|| serial_return(snapshots, set).filter(|_| sequence_is_after_jump(current_seq)))
}
fn should_keep(
    date: NaiveDate,
    boundary: NaiveDate,
    current: NaiveDate,
    jumps: &[ClockAhead],
) -> bool {
    date >= boundary
        || date > current
        || jumps.iter().any(|jump| {
            date >= twelve_months_before(jump.previous)
                && date < twelve_months_before(jump.current)
                && date
                    .checked_add_days(Days::new(jump.extra_days.max(0) as u64))
                    .is_some_and(|extended| extended >= boundary)
        })
}
fn source_unreadable(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<ResticError>()
        .is_some_and(|error| error.0 == ResticFailure::SourceUnreadable)
}

fn status_jumps(backup_status_file: &Path) -> Vec<ClockAhead> {
    let Ok(bytes) = fs::read(backup_status_file) else {
        return Vec::new();
    };
    let Ok(status) = serde_json::from_slice::<crate::backup::run::StatusRecord>(&bytes) else {
        return Vec::new();
    };
    status
        .clock_jumps
        .into_iter()
        .map(|jump| ClockAhead {
            previous: japan_date(jump.previous),
            current: japan_date(jump.at),
            extra_days: (japan_date(jump.at) - japan_date(jump.previous))
                .num_days()
                .saturating_sub(1),
            last_seq: jump.last_seq,
            reduced: Vec::new(),
        })
        .collect()
}
fn add_unseen_jumps(receipt: &mut super::target::RepositoryReceipt, backup_status_file: &Path) {
    for jump in status_jumps(backup_status_file) {
        if !receipt
            .retention
            .clock_ahead
            .iter()
            .any(|old| old.previous == jump.previous && old.current == jump.current)
        {
            receipt.retention.clock_ahead.push(jump);
        }
    }
}

pub(crate) fn add_unseen_jumps_at_startup(state_dir: &Path, backup_status_file: &Path) {
    let Ok(Some(mut receipt)) = super::target::read_receipt(state_dir) else {
        return;
    };
    let before = receipt.retention.clock_ahead.len();
    add_unseen_jumps(&mut receipt, backup_status_file);
    if receipt.retention.clock_ahead.len() != before {
        let _ = super::target::write_receipt(state_dir, &receipt);
    }
}

/// 時計が戻った分だけ、控えの件の延ばす日数を減らす（同じ日の戻りで 2 回減らさない）。
fn reduce_jumps(
    receipt: &mut super::target::RepositoryReceipt,
    previous: DateTime<Utc>,
    current_date: NaiveDate,
) {
    let reduced = (japan_date(previous) - current_date).num_days().max(0);
    let marker = format!("behind:{current_date}");
    for jump in &mut receipt.retention.clock_ahead {
        if !jump.reduced.iter().any(|value| value == &marker) {
            jump.extra_days = jump.extra_days.saturating_sub(reduced).max(0);
            jump.reduced.push(marker.clone());
        }
    }
}

/// 時計が先へ進んだ回 J（1 つ前に取りにいった回 P から）を、控えに 1 件足す（同じ P・J は足さない）。
fn add_jump(
    receipt: &mut super::target::RepositoryReceipt,
    previous_date: NaiveDate,
    current_date: NaiveDate,
) {
    if !receipt
        .retention
        .clock_ahead
        .iter()
        .any(|old| old.previous == previous_date && old.current == current_date)
    {
        receipt.retention.clock_ahead.push(ClockAhead {
            previous: previous_date,
            current: current_date,
            extra_days: (current_date - previous_date).num_days().saturating_sub(1),
            last_seq: BTreeMap::new(),
            reduced: Vec::new(),
        });
    }
}

/// 送りが起きない回（平日の増分の回・取れなかった回。D20）の時計の判断を、その場で控えへ渡す。
/// 控えが無い（保管庫へまだ繋いでいない）ときは `false` を返し、呼び手が次の送りへ持ち越す。
pub(crate) fn record_unsent_clock(
    state_dir: &Path,
    clock: ClockDecision,
    started_at: DateTime<Utc>,
    previous_started_at: Option<DateTime<Utc>>,
) -> bool {
    let Some(previous) = previous_started_at.filter(|_| clock != ClockDecision::Normal) else {
        return false;
    };
    let Ok(Some(mut receipt)) = super::target::read_receipt(state_dir) else {
        return false;
    };
    let current = japan_date(started_at);
    match clock {
        ClockDecision::Ahead => add_jump(&mut receipt, japan_date(previous), current),
        ClockDecision::Behind => reduce_jumps(&mut receipt, previous, current),
        ClockDecision::Normal => return false,
    }
    super::target::write_receipt(state_dir, &receipt).is_ok()
}

fn record_prune_skipped(state_dir: &Path, reason: &str) {
    let mut record = super::status::read(state_dir);
    record.prune_skipped = Some(super::status::OffsitePruneSkipped {
        at: Utc::now(),
        reason: reason.to_owned(),
    });
    let _ = super::status::write(state_dir, &record);
}

pub fn verify_and_retain_with_status_file(
    restic: &Restic,
    state_dir: &Path,
    backup_status_file: &Path,
    set: &str,
    taken_at: DateTime<Utc>,
    clock: ClockDecision,
    previous_at: Option<DateTime<Utc>>,
) -> Result<RetentionOutcome> {
    let subset = taken_at.iso_week().week() % 12 + 1;
    if let Err(error) = restic.check_read_data_subset(subset) {
        if source_unreadable(&error) {
            let snapshots = restic.snapshots()?;
            let ids = snapshots
                .iter()
                .filter(|snapshot| tagged(snapshot, set, "full") || tagged(snapshot, set, "part"))
                .filter_map(|snapshot| snapshot.id.clone())
                .collect::<Vec<_>>();
            restic.forget_ids(&ids)?;
            restic.prune()?;
            tracing::warn!(
                kind = "offsite_retention",
                reason = "source_unreadable",
                "送った組を外した"
            );
            return Ok(RetentionOutcome::SourceUnreadable);
        }
        return Err(error);
    }
    let mut receipt = super::target::read_receipt(state_dir)?.unwrap_or_else(|| {
        super::target::RepositoryReceipt {
            url: String::new(),
            id: String::new(),
            retention: Default::default(),
        }
    });
    add_unseen_jumps(&mut receipt, backup_status_file);
    let snapshots = restic.snapshots()?;
    let current = snapshots
        .iter()
        .filter(|snapshot| {
            tagged(snapshot, set, "full") && snapshot.time.is_some() && snapshot.id.is_some()
        })
        .filter(|snapshot| snapshot.time.is_some_and(|time| time <= taken_at))
        .max_by_key(|snapshot| snapshot.time)
        .or_else(|| {
            snapshots
                .iter()
                .filter(|snapshot| {
                    tagged(snapshot, set, "full")
                        && snapshot.time.is_some()
                        && snapshot.id.is_some()
                })
                .min_by_key(|snapshot| snapshot.time)
        })
        .cloned();
    let Some(current) = current else {
        return Ok(RetentionOutcome::Verified);
    };
    let current_id = current.id.clone().expect("current は id を持つ");
    let current_date = japan_date(taken_at);
    // A notice describes the immediately preceding round.  Prefer it over the
    // persisted send time: the latter may belong to an older successful send
    // after a restart or a skipped notification.
    let prior = previous_at.or(receipt.retention.last_sent_at);
    let inferred = inferred_return(
        &snapshots,
        set,
        current_date,
        &receipt.retention.clock_ahead,
    );
    let returned_at = prior.filter(|previous| taken_at < *previous).or(inferred);
    if clock == ClockDecision::Behind || returned_at.is_some() {
        if let Some(previous) = returned_at.or(previous_at) {
            reduce_jumps(&mut receipt, previous, current_date);
        }
    }
    if returned_at.is_some() {
        record_prune_skipped(state_dir, "clock_behind");
        tracing::warn!(
            kind = "offsite_retention",
            reason = "clock_behind",
            "時計が戻った回の消去を行わない"
        );
        super::target::write_receipt(state_dir, &receipt)?;
        return Ok(RetentionOutcome::Verified);
    }
    if clock == ClockDecision::Ahead {
        if let Some(previous) = prior {
            let previous_date = japan_date(previous);
            add_jump(&mut receipt, previous_date, current_date);
            tracing::info!(
                kind = "offsite_retention",
                reason = "clock_ahead",
                "境目をまたぐ写しを守る"
            );
            record_prune_skipped(state_dir, "clock_ahead");
        }
    }
    let boundary = twelve_months_before(current_date);
    let ids = snapshots
        .iter()
        // Set names are per-run timestamps.  Retention must consider full
        // snapshots from every set, not only the set just uploaded.
        .filter(|snapshot| {
            snapshot
                .tags
                .as_ref()
                .is_some_and(|tags| tags.iter().any(|tag| tag == "full"))
        })
        .filter(|snapshot| snapshot.id.as_deref() != Some(current_id.as_str()))
        .filter_map(|snapshot| {
            let date = japan_date(snapshot.time?);
            if date > current_date {
                return None;
            }
            if should_keep(date, boundary, current_date, &receipt.retention.clock_ahead) {
                None
            } else {
                snapshot.id.clone()
            }
        })
        .collect::<Vec<_>>();
    if snapshots.iter().any(|snapshot| {
        (tagged(snapshot, set, "full") || tagged(snapshot, set, "part"))
            && snapshot
                .time
                .is_some_and(|time| japan_date(time) > current_date)
    }) {
        record_prune_skipped(state_dir, "future_snapshot");
        tracing::warn!(
            kind = "offsite_retention",
            reason = "future_snapshot",
            "先の日付の写しを残す"
        );
    }
    restic.forget_ids(&ids)?;
    restic.prune()?;
    receipt.retention.last_sent_snapshot = Some(current_id);
    receipt.retention.last_sent_at = Some(taken_at);
    let remaining = restic.snapshots()?;
    receipt.retention.clock_ahead.retain(|jump| {
        remaining.iter().any(|snapshot| {
            snapshot.time.is_some_and(|time| {
                let date = japan_date(time);
                date >= twelve_months_before(jump.previous)
                    && date < twelve_months_before(jump.current)
            })
        })
    });
    if !receipt.url.is_empty() && !receipt.id.is_empty() {
        super::target::write_receipt(state_dir, &receipt)?;
    }
    Ok(RetentionOutcome::Verified)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use tempfile::TempDir;

    struct Fixture {
        root: TempDir,
        state: std::path::PathBuf,
        restic: Restic,
        set: String,
        current: DateTime<Utc>,
        // 呼び出しを残す包み（sh の台本。unix だけ）で同じ保管庫を開くのに使う
        #[cfg_attr(not(unix), allow(dead_code))]
        url: String,
        #[cfg_attr(not(unix), allow(dead_code))]
        password: String,
    }
    fn at(value: &str) -> DateTime<Utc> {
        DateTime::parse_from_str(&format!("{value} 12:00:00 +0000"), "%Y-%m-%d %H:%M:%S %z")
            .unwrap()
            .with_timezone(&Utc)
    }
    fn fixture(name: &str, dates: &[&str]) -> Fixture {
        fixture_mode(name, dates, false)
    }
    fn fixture_mode(name: &str, dates: &[&str], fail_check: bool) -> Fixture {
        let real_executable =
            std::env::var_os("ASHIATO_TEST_RESTIC").expect("ASHIATO_TEST_RESTIC が必要");
        let base = std::env::var("ASHIATO_TEST_REST_URL").expect("ASHIATO_TEST_REST_URL が必要");
        let password =
            std::env::var("ASHIATO_TEST_REST_PASSWORD").expect("ASHIATO_TEST_REST_PASSWORD が必要");
        let root = tempfile::tempdir().unwrap();
        let executable = if fail_check {
            let wrapper = root.path().join("restic-check-fails");
            std::fs::write(
                &wrapper,
                format!(
                    "#!/bin/sh\nfor arg in \"$@\"; do [ \"$arg\" = check ] && exit 3; done\nexec \"{}\" \"$@\"\n",
                    real_executable.to_string_lossy()
                ),
            )
            .unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut permissions = std::fs::metadata(&wrapper).unwrap().permissions();
                permissions.set_mode(0o700);
                std::fs::set_permissions(&wrapper, permissions).unwrap();
            }
            wrapper.into_os_string()
        } else {
            real_executable
        };
        let state = root.path().join("state");
        let set = format!("retention-{name}-{}", uuid::Uuid::new_v4());
        let url = format!("{base}/{set}");
        let key = super::super::key::OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();
        let restic = Restic::new(
            std::path::Path::new(&executable),
            &url,
            root.path().join("cache"),
            &password,
            &key,
        );
        restic.init().unwrap();
        let id = restic.repository_id().unwrap();
        super::super::target::record_repository(&state, &url, Some(&id)).unwrap();
        for (index, date) in dates.iter().enumerate() {
            let source = root.path().join(format!("source-{index}"));
            std::fs::create_dir_all(&source).unwrap();
            std::fs::write(source.join("payload"), format!("{name}-{index}")).unwrap();
            restic
                .backup_with_options(
                    &source,
                    &[
                        format!("set={set}"),
                        "full".to_owned(),
                        format!("seq={}", index + 1),
                        "pg=17".to_owned(),
                    ],
                    at(date),
                    None,
                )
                .unwrap();
        }
        Fixture {
            root,
            state,
            restic,
            set,
            current: at(dates.last().unwrap()),
            url,
            password,
        }
    }
    fn run(name: &str, dates: &[&str], clock: ClockDecision, previous: Option<&str>) -> Fixture {
        run_mode(name, dates, clock, previous, false)
    }
    fn run_mode(
        name: &str,
        dates: &[&str],
        clock: ClockDecision,
        previous: Option<&str>,
        fail_check: bool,
    ) -> Fixture {
        let fixture = fixture_mode(name, dates, fail_check);
        let outcome = verify_and_retain_with_status_file(
            &fixture.restic,
            &fixture.state,
            &fixture.state.join("status.json"),
            &fixture.set,
            fixture.current,
            clock,
            previous.map(at),
        )
        .unwrap();
        assert_eq!(
            outcome,
            if fail_check {
                RetentionOutcome::SourceUnreadable
            } else {
                RetentionOutcome::Verified
            }
        );
        fixture
    }
    fn add_jump(fixture: &Fixture) {
        let mut receipt = super::super::target::read_receipt(&fixture.state)
            .unwrap()
            .unwrap();
        receipt.retention.clock_ahead.push(ClockAhead {
            previous: NaiveDate::from_ymd_opt(2026, 11, 20).unwrap(),
            current: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            extra_days: 10,
            last_seq: BTreeMap::new(),
            reduced: Vec::new(),
        });
        super::super::target::write_receipt(&fixture.state, &receipt).unwrap();
    }
    fn snapshot_dates(fixture: &Fixture) -> Vec<NaiveDate> {
        let mut dates = fixture
            .restic
            .snapshots()
            .unwrap()
            .into_iter()
            .filter(|snapshot| tagged(snapshot, &fixture.set, "full"))
            .filter_map(|snapshot| snapshot.time.map(japan_date))
            .collect::<Vec<_>>();
        dates.sort_unstable();
        dates
    }
    #[test] // Scenario: 12 か月前の同じ日のスナップショットは残る
    fn st31_retention_same_day_is_boundary() {
        let f = run(
            "same-day",
            &["2025-12-12", "2026-12-12"],
            ClockDecision::Normal,
            None,
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2025, 12, 12).unwrap(),
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap()
            ]
        );
    }
    #[test] // Scenario: 12 か月前に同じ日が無ければ、その月の末日を境目にする
    fn st31_retention_missing_day_uses_month_end() {
        let f = run(
            "month-end",
            &["2023-02-28", "2024-02-29"],
            ClockDecision::Normal,
            None,
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2023, 2, 28).unwrap(),
                NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()
            ]
        );
    }
    #[test] // Scenario: 送った後に保管庫の確かめが走る
    fn st31_retention_check_is_after_send() {
        let f = run("check", &["2026-12-12"], ClockDecision::Normal, None);
        let receipt = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap();
        assert_eq!(receipt.retention.last_sent_at, Some(f.current));
        assert!(receipt.retention.last_sent_snapshot.is_some());
    }
    #[test] // Scenario: 確かめが通らなければ送れたと数えない
    fn st31_retention_failed_check_has_no_success_state() {
        let f = run_mode(
            "failed-check",
            &["2026-12-12"],
            ClockDecision::Normal,
            None,
            true,
        );
        let receipt = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap();
        assert!(receipt.retention.last_sent_at.is_none());
        assert!(receipt.retention.last_sent_snapshot.is_none());
    }
    #[test] // Scenario: 読めないファイルがあった送りは外され、送れたと数えない
    fn st31_retention_unreadable_is_distinct() {
        let f = run_mode(
            "unreadable",
            &["2026-12-12"],
            ClockDecision::Normal,
            None,
            true,
        );
        assert!(snapshot_dates(&f).is_empty());
        let receipt = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap();
        assert!(receipt.retention.last_sent_at.is_none());
        assert!(receipt.retention.last_sent_snapshot.is_none());
    }
    #[test] // Scenario: 12 か月より前の写しは消える
    fn st31_retention_expired_is_not_kept() {
        let f = run(
            "expired",
            &["2025-12-11", "2026-12-12"],
            ClockDecision::Normal,
            None,
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![NaiveDate::from_ymd_opt(2026, 12, 12).unwrap()]
        );
    }
    #[test]
    fn st31_retention_prune_uses_forget_set() {
        let f = run(
            "prune",
            &["2025-12-11", "2026-12-12"],
            ClockDecision::Normal,
            None,
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![NaiveDate::from_ymd_opt(2026, 12, 12).unwrap()]
        );
    }
    #[test] // Scenario: 最後に送れたスナップショットは、古くても消えない
    fn st31_retention_latest_is_protected() {
        let f = run("latest", &["2025-12-11"], ClockDecision::Normal, None);
        assert_eq!(
            snapshot_dates(&f),
            vec![NaiveDate::from_ymd_opt(2025, 12, 11).unwrap()]
        );
    }
    #[test] // Scenario: 前に送れた組より古い組の回は消さない
    fn st31_retention_older_round_is_ordered() {
        let f = run(
            "older",
            &["2026-12-12", "2025-12-11"],
            ClockDecision::Behind,
            Some("2026-12-12"),
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2025, 12, 11).unwrap(),
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap()
            ]
        );
    }
    #[test]
    fn st31_retention_jump_protects_crossing_snapshot() {
        let f = run(
            "jump",
            &["2025-11-16", "2026-11-20"],
            ClockDecision::Ahead,
            Some("2025-11-10"),
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2025, 11, 16).unwrap(),
                NaiveDate::from_ymd_opt(2026, 11, 20).unwrap()
            ]
        );
        assert_eq!(
            super::super::status::read(&f.state)
                .prune_skipped
                .as_ref()
                .map(|value| value.reason.as_str()),
            Some("clock_ahead")
        );
    }
    #[test] // Scenario: 時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない
    fn st31_retention_year_jump_keeps_crossing_only() {
        let f = run(
            "year-jump",
            &["2025-11-16", "2026-11-20"],
            ClockDecision::Ahead,
            Some("2025-11-10"),
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2025, 11, 16).unwrap(),
                NaiveDate::from_ymd_opt(2026, 11, 20).unwrap()
            ]
        );
    }
    #[test] // Scenario: 前の回の守りだけで残っている写しは、次に PC を止めても延びない
    fn st31_retention_jumps_are_not_merged() {
        let f = run(
            "no-merge",
            &["2025-11-16", "2026-11-20"],
            ClockDecision::Ahead,
            Some("2025-11-10"),
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2025, 11, 16).unwrap(),
                NaiveDate::from_ymd_opt(2026, 11, 20).unwrap()
            ]
        );
    }
    #[test] // Scenario: 時計が戻ったら、守りで足す日数も戻る
    fn st31_retention_clock_return_reduces_days() {
        let f = run(
            "return",
            &["2026-11-20"],
            ClockDecision::Behind,
            Some("2026-11-23"),
        );
        let receipt = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap();
        assert!(receipt.retention.clock_ahead.is_empty());
    }
    #[test] // Scenario: 時計が先へ狂ったまま送り続けると、境目をまたがなかった写しは狂った分だけ早く外れる
    fn st31_retention_clock_drift_does_not_keep_all() {
        let f = run(
            "drift",
            &["2025-11-01", "2026-12-12"],
            ClockDecision::Normal,
            None,
        );
        assert_eq!(f.restic.snapshots().unwrap().len(), 1);
    }
    #[test] // Scenario: 時計が戻った知らせを取りこぼしても、組の通し番号の並びから戻ったことを見つけて足す日数を戻す
    fn st31_retention_serial_return_is_recorded() {
        let f = fixture("serial-return", &["2027-01-01", "2026-12-12"]);
        add_jump(&f);
        verify_and_retain_with_status_file(
            &f.restic,
            &f.state,
            &f.state.join("status.json"),
            &f.set,
            f.current,
            ClockDecision::Normal,
            None,
        )
        .unwrap();
        let receipt = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap();
        assert_eq!(receipt.retention.clock_ahead[0].extra_days, 0);
        assert_eq!(receipt.retention.clock_ahead[0].reduced.len(), 1);
    }
    #[test] // Scenario: 時計が戻った知らせも拠点内の組も無くても、先の日付の写しから戻ったことを見つけて足す日数を戻す
    fn st31_retention_future_return_is_distinguishable() {
        let f = fixture("future-return", &["2027-01-01", "2026-12-12"]);
        add_jump(&f);
        verify_and_retain_with_status_file(
            &f.restic,
            &f.state,
            &f.state.join("status.json"),
            &f.set,
            f.current,
            ClockDecision::Normal,
            None,
        )
        .unwrap();
        let receipt = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap();
        assert_eq!(receipt.retention.clock_ahead[0].reduced.len(), 1);
        assert_eq!(
            snapshot_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
            ]
        );
    }
    #[test] // Scenario: 先の日付のスナップショットは残り、ほかの古いスナップショットは消える
    fn st31_retention_future_snapshot_is_kept() {
        let f = run(
            "future",
            &["2025-12-11", "2027-01-01", "2026-12-12"],
            ClockDecision::Normal,
            None,
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
            ]
        );
    }

    #[test]
    fn st31_retention_infers_return_without_behind_notice() {
        let set = "return-inference";
        let snapshots = vec![
            ResticJson {
                message_type: Some("snapshot".to_owned()),
                id: Some("future".to_owned()),
                snapshots: None,
                tags: Some(vec![
                    format!("set={set}"),
                    "full".to_owned(),
                    "seq=7".to_owned(),
                ]),
                time: Some(at("2027-01-01")),
            },
            ResticJson {
                message_type: Some("snapshot".to_owned()),
                id: Some("current".to_owned()),
                snapshots: None,
                tags: Some(vec![
                    format!("set={set}"),
                    "full".to_owned(),
                    "seq=8".to_owned(),
                ]),
                time: Some(at("2026-12-12")),
            },
        ];
        let jumps = vec![ClockAhead {
            previous: NaiveDate::from_ymd_opt(2026, 11, 20).unwrap(),
            current: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            extra_days: 10,
            last_seq: BTreeMap::new(),
            reduced: Vec::new(),
        }];

        assert_eq!(
            inferred_return(
                &snapshots,
                set,
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                &jumps,
            )
            .map(japan_date),
            Some(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap())
        );
    }
    /// 本物の restic の前に置き、呼ばれた引数を 1 行ずつ残す包みで、同じ保管庫を開く。
    #[cfg(unix)]
    fn logged(f: &Fixture) -> (Restic, std::path::PathBuf) {
        use std::os::unix::fs::PermissionsExt as _;
        let real = std::env::var("ASHIATO_TEST_RESTIC").expect("ASHIATO_TEST_RESTIC が必要");
        let log = f.root.path().join("restic-calls");
        let wrapper = f.root.path().join("restic-logged");
        std::fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
                log.display(),
                real
            ),
        )
        .unwrap();
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700)).unwrap();
        let key = super::super::key::OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();
        let restic = Restic::new(
            &wrapper,
            &f.url,
            f.root.path().join("cache"),
            &f.password,
            &key,
        );
        (restic, log)
    }

    /// `date` の全体の写しを送った形にして、送った後の確かめと保持を走らせる。
    fn send_on(f: &Fixture, date: &str) {
        let source = f.root.path().join(format!("later-{date}"));
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("payload"), date).unwrap();
        f.restic
            .backup_with_options(
                &source,
                &[
                    format!("set={}", f.set),
                    "full".to_owned(),
                    "pg=17".to_owned(),
                ],
                at(date),
                None,
            )
            .unwrap();
        verify_and_retain_with_status_file(
            &f.restic,
            &f.state,
            &f.state.join("status.json"),
            &f.set,
            at(date),
            ClockDecision::Normal,
            None,
        )
        .unwrap();
    }

    #[cfg(unix)]
    #[test] // Scenario: 消した写しだけが持っていた中身は保管庫から消える
    fn st31_retention_check_and_prune_use_the_fixed_arguments() {
        let f = fixture("arguments", &["2025-12-11", "2026-12-12"]);
        let before = f.restic.stats_bytes().unwrap();
        let (restic, log) = logged(&f);

        let outcome = verify_and_retain_with_status_file(
            &restic,
            &f.state,
            &f.state.join("status.json"),
            &f.set,
            f.current,
            ClockDecision::Normal,
            None,
        )
        .unwrap();

        assert_eq!(outcome, RetentionOutcome::Verified);
        let calls = std::fs::read_to_string(&log).unwrap();
        // 2026-12-12 は ISO 週 50。50 % 12 + 1 = 3 番目の 12 分の 1 を読む（D11）
        assert!(
            calls
                .lines()
                .any(|line| line.ends_with("check --read-data-subset 3/12")),
            "{calls}"
        );
        // 使わなくなった中身を残さない（D10）
        assert!(
            calls
                .lines()
                .any(|line| line.ends_with("prune --max-unused 0")),
            "{calls}"
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![NaiveDate::from_ymd_opt(2026, 12, 12).unwrap()]
        );
        let after = f.restic.stats_bytes().unwrap();
        assert!(
            after < before,
            "消した写しの中身が残っている: {before} -> {after}"
        );
    }

    #[test] // Scenario: PC を止めた後は、境目をまたぐ写しだけが止めた日数の分だけ長く残る
    fn st31_retention_crossing_snapshot_stays_the_stopped_days_then_goes() {
        // P = 2025-11-10、J = 2025-11-20（10 日離れる）。延ばす日数は 10 − 1 = 9 日（D23）
        let f = run(
            "crossing-days",
            &["2024-11-05", "2024-11-12", "2025-11-20"],
            ClockDecision::Ahead,
            Some("2025-11-10"),
        );
        let receipt = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap();
        assert_eq!(receipt.retention.clock_ahead.len(), 1);
        assert_eq!(receipt.retention.clock_ahead[0].extra_days, 9);
        // 境目をまたがない 2024-11-05 は J の回で外れ、またぐ 2024-11-12 は残る
        assert_eq!(
            snapshot_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2024, 11, 12).unwrap(),
                NaiveDate::from_ymd_opt(2025, 11, 20).unwrap()
            ]
        );
        // 守りが無ければ 2025-11-13 に外れる写しが、9 日後の 2025-11-21 まで残る
        send_on(&f, "2025-11-21");
        assert!(snapshot_dates(&f).contains(&NaiveDate::from_ymd_opt(2024, 11, 12).unwrap()));
        // 10 日目の 2025-11-22 に外れる
        send_on(&f, "2025-11-22");
        assert!(!snapshot_dates(&f).contains(&NaiveDate::from_ymd_opt(2024, 11, 12).unwrap()));
    }

    #[test] // Scenario: 保管庫の外のファイルは消さない
    fn st31_retention_scope_is_snapshot_ids() {
        let f = run("scope", &["2026-12-12"], ClockDecision::Normal, None);
        assert!(f.state.join("offsite/state.json").exists());
    }
    #[test] // Scenario: 機器の空きが足りなくても、新しいスナップショットを外して空きを作らない
    fn st31_retention_never_marks_latest_for_forget() {
        let f = run(
            "latest-space",
            &["2025-12-11", "2026-12-12"],
            ClockDecision::Normal,
            None,
        );
        assert_eq!(
            snapshot_dates(&f),
            vec![NaiveDate::from_ymd_opt(2026, 12, 12).unwrap()]
        );
    }
}
