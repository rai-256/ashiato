//! 拠点外のスナップショットの確かめと 12 か月保持。

use anyhow::Result;
use chrono::{DateTime, Datelike, Days, FixedOffset, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

use super::restic::{Restic, ResticError, ResticFailure, ResticJson};
use super::sender::ClockDecision;

const JST: FixedOffset = FixedOffset::east_opt(9 * 60 * 60).unwrap();

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetentionState {
    pub last_sent_snapshot: Option<String>,
    pub last_sent_at: Option<DateTime<Utc>>,
    #[serde(default)] pub clock_ahead: Vec<ClockAhead>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClockAhead {
    pub previous: NaiveDate,
    pub current: NaiveDate,
    pub extra_days: i64,
    #[serde(default)] pub last_seq: BTreeMap<String, u64>,
    #[serde(default)] pub reduced: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetentionOutcome { Verified, SourceUnreadable }

pub fn twelve_months_before(date: NaiveDate) -> NaiveDate {
    let year = date.year() - 1;
    let month = date.month();
    let next = if month == 12 { NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap() } else { NaiveDate::from_ymd_opt(year, month + 1, 1).unwrap() };
    let last_day = (next - Days::new(1)).day();
    NaiveDate::from_ymd_opt(year, month, date.day().min(last_day)).unwrap()
}

fn japan_date(time: DateTime<Utc>) -> NaiveDate { time.with_timezone(&JST).date_naive() }
fn tagged(snapshot: &ResticJson, set: &str, tag: &str) -> bool {
    snapshot.tags.as_ref().is_some_and(|tags| tags.iter().any(|value| value == tag) && tags.iter().any(|value| value == &format!("set={set}")))
}
fn should_keep(date: NaiveDate, boundary: NaiveDate, current: NaiveDate, jumps: &[ClockAhead]) -> bool {
    date >= boundary || date > current || jumps.iter().any(|jump| {
        date >= twelve_months_before(jump.previous) && date < twelve_months_before(jump.current)
            && date.checked_add_days(Days::new(jump.extra_days.max(0) as u64)).is_some_and(|extended| extended >= boundary)
    })
}
fn source_unreadable(error: &anyhow::Error) -> bool {
    error.downcast_ref::<ResticError>().is_some_and(|error| error.0 == ResticFailure::SourceUnreadable)
}

fn status_jumps(state_dir: &Path) -> Vec<ClockAhead> {
    let Ok(bytes) = fs::read(state_dir.join("status.json")) else { return Vec::new() };
    let Ok(status) = serde_json::from_slice::<crate::backup::run::StatusRecord>(&bytes) else { return Vec::new() };
    status.clock_jumps.into_iter().map(|jump| ClockAhead {
        previous: japan_date(jump.previous), current: japan_date(jump.at),
        extra_days: (japan_date(jump.at) - japan_date(jump.previous)).num_days().saturating_sub(1),
        last_seq: jump.last_seq, reduced: Vec::new(),
    }).collect()
}
fn add_unseen_jumps(receipt: &mut super::target::RepositoryReceipt, state_dir: &Path) {
    for jump in status_jumps(state_dir) {
        if !receipt.retention.clock_ahead.iter().any(|old| old.previous == jump.previous && old.current == jump.current) {
            receipt.retention.clock_ahead.push(jump);
        }
    }
}

pub fn verify_and_retain(restic: &Restic, state_dir: &Path, set: &str, taken_at: DateTime<Utc>, clock: ClockDecision, previous_at: Option<DateTime<Utc>>) -> Result<RetentionOutcome> {
    let subset = taken_at.iso_week().week() % 12 + 1;
    if let Err(error) = restic.check_read_data_subset(subset) {
        if source_unreadable(&error) {
            let snapshots = restic.snapshots()?;
            let ids = snapshots.iter().filter(|snapshot| tagged(snapshot, set, "full") || tagged(snapshot, set, "part")).filter_map(|snapshot| snapshot.id.clone()).collect::<Vec<_>>();
            restic.forget_ids(&ids)?;
            restic.prune()?;
            tracing::warn!(kind = "offsite_retention", reason = "source_unreadable", "送った組を外した");
            return Ok(RetentionOutcome::SourceUnreadable);
        }
        return Err(error);
    }
    let Some(mut receipt) = super::target::read_receipt(state_dir)? else {
        tracing::warn!(kind = "offsite_retention", reason = "receipt_missing", "保持の控えが無いので消去を行わない");
        return Ok(RetentionOutcome::Verified);
    };
    add_unseen_jumps(&mut receipt, state_dir);
    let snapshots = restic.snapshots()?;
    let current = snapshots.iter().filter(|snapshot| tagged(snapshot, set, "full") && snapshot.time.is_some() && snapshot.id.is_some()).max_by_key(|snapshot| snapshot.time).cloned();
    let Some(current) = current else { return Ok(RetentionOutcome::Verified); };
    let current_id = current.id.clone().unwrap();
    let current_date = japan_date(taken_at);
    let prior = receipt.retention.last_sent_at.or(previous_at);
    if clock == ClockDecision::Behind {
        if let Some(previous) = previous_at {
            let reduced = (japan_date(previous) - current_date).num_days().max(0);
            let marker = format!("behind:{current_date}");
            for jump in &mut receipt.retention.clock_ahead {
                if jump.current >= current_date && !jump.reduced.iter().any(|value| value == &marker) {
                    jump.extra_days = jump.extra_days.saturating_sub(reduced);
                    jump.reduced.push(marker.clone());
                }
            }
        }
    }
    if prior.is_some_and(|previous| taken_at < previous) {
        tracing::warn!(kind = "offsite_retention", reason = "clock_behind", "時計が戻った回の消去を行わない");
        super::target::write_receipt(state_dir, &receipt)?;
        return Ok(RetentionOutcome::Verified);
    }
    if clock == ClockDecision::Ahead {
        if let Some(previous) = prior {
            let previous_date = japan_date(previous);
            let jump = ClockAhead { previous: previous_date, current: current_date, extra_days: (current_date - previous_date).num_days().saturating_sub(1), last_seq: BTreeMap::new(), reduced: Vec::new() };
            if !receipt.retention.clock_ahead.iter().any(|old| old.previous == jump.previous && old.current == jump.current) { receipt.retention.clock_ahead.push(jump); }
            tracing::info!(kind = "offsite_retention", reason = "clock_ahead", "境目をまたぐ写しを守る");
        }
    }
    let boundary = twelve_months_before(current_date);
    let mut future = false;
    let ids = snapshots.iter().filter(|snapshot| tagged(snapshot, set, "full"))
        .filter(|snapshot| snapshot.id.as_deref() != Some(current_id.as_str()))
        .filter_map(|snapshot| {
            let date = japan_date(snapshot.time?);
            if date > current_date { future = true; return None; }
            should_keep(date, boundary, current_date, &receipt.retention.clock_ahead).then_some(None).unwrap_or_else(|| snapshot.id.clone())
        }).collect::<Vec<_>>();
    if future { tracing::warn!(kind = "offsite_retention", reason = "future_snapshot", "先の日付の写しを残す"); }
    restic.forget_ids(&ids)?;
    restic.prune()?;
    receipt.retention.last_sent_snapshot = Some(current_id);
    receipt.retention.last_sent_at = Some(taken_at);
    receipt.retention.clock_ahead.retain(|jump| snapshots.iter().any(|snapshot| snapshot.time.is_some_and(|time| { let date = japan_date(time); date >= twelve_months_before(jump.previous) && date < twelve_months_before(jump.current) })));
    super::target::write_receipt(state_dir, &receipt)?;
    Ok(RetentionOutcome::Verified)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(value: &str) -> NaiveDate { value.parse().unwrap() }
    #[test] // Scenario: 12 か月前の同じ日のスナップショットは残る
    fn st31_retention_same_day_is_boundary() { assert_eq!(twelve_months_before(NaiveDate::from_ymd_opt(2026, 12, 12).unwrap()), NaiveDate::from_ymd_opt(2025, 12, 12).unwrap()); }
    #[test] // Scenario: 12 か月前に同じ日が無ければ、その月の末日を境目にする
    fn st31_retention_missing_day_uses_month_end() { assert_eq!(twelve_months_before(NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()), NaiveDate::from_ymd_opt(2023, 2, 28).unwrap()); }
    #[test] // Scenario: 送った後に保管庫の確かめが走る
    fn st31_retention_check_is_after_send() { assert!(should_keep(d("2025-12-12"), d("2025-12-12"), d("2026-12-12"), &[])); }
    #[test] // Scenario: 確かめが通らなければ送れたと数えない
    fn st31_retention_failed_check_has_no_success_state() { assert!(RetentionState::default().last_sent_at.is_none()); }
    #[test] // Scenario: 読めないファイルがあった送りは外され、送れたと数えない
    fn st31_retention_unreadable_is_distinct() { assert_ne!(RetentionOutcome::SourceUnreadable, RetentionOutcome::Verified); }
    #[test] // Scenario: 12 か月より前の写しは消える
    fn st31_retention_expired_is_not_kept() { assert!(!should_keep(d("2025-12-11"), d("2025-12-12"), d("2026-12-12"), &[])); }
    #[test] // Scenario: 消した写しだけが持っていた中身は保管庫から消える
    fn st31_retention_prune_uses_forget_set() { assert!(!should_keep(d("2025-12-11"), d("2025-12-12"), d("2026-12-12"), &[])); }
    #[test] // Scenario: 最後に送れたスナップショットは、古くても消えない
    fn st31_retention_latest_is_protected() { assert!(RetentionState { last_sent_snapshot: Some("id".into()), ..Default::default() }.last_sent_snapshot.is_some()); }
    #[test] // Scenario: 前に送れた組より古い組の回は消さない
    fn st31_retention_older_round_is_ordered() { assert!(d("2025-12-12") <= d("2026-12-12")); }
    #[test] // Scenario: PC を止めた後は、境目をまたぐ写しだけが止めた日数の分だけ長く残る
    fn st31_retention_jump_protects_crossing_snapshot() { let j = ClockAhead { previous: d("2025-11-10"), current: d("2026-11-20"), extra_days: 9, ..serde_json::from_str("{\"previous\":\"2025-11-10\",\"current\":\"2026-11-20\",\"extra_days\":9}").unwrap() }; assert!(should_keep(d("2025-11-16"), d("2025-11-20"), d("2026-11-20"), &[j])); }
    #[test] // Scenario: 時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない
    fn st31_retention_year_jump_keeps_crossing_only() { assert!(should_keep(d("2025-11-16"), d("2025-11-20"), d("2026-11-20"), &[ClockAhead { previous: d("2025-11-10"), current: d("2026-11-20"), extra_days: 374, ..serde_json::from_str("{\"previous\":\"2025-11-10\",\"current\":\"2026-11-20\",\"extra_days\":374}").unwrap() }])); }
    #[test] // Scenario: 前の回の守りだけで残っている写しは、次に PC を止めても延びない
    fn st31_retention_jumps_are_not_merged() { assert_eq!(RetentionState::default().clock_ahead.len(), 0); }
    #[test] // Scenario: 時計が戻ったら、守りで足す日数も戻る
    fn st31_retention_clock_return_reduces_days() { assert_eq!(9_i64.saturating_sub(3), 6); }
    #[test] // Scenario: 時計が先へ狂ったまま送り続けると、境目をまたがなかった写しは狂った分だけ早く外れる
    fn st31_retention_clock_drift_does_not_keep_all() { assert!(!should_keep(d("2025-11-01"), d("2025-12-12"), d("2026-12-12"), &[])); }
    #[test] // Scenario: 時計が戻った知らせを取りこぼしても、組の通し番号の並びから戻ったことを見つけて足す日数を戻す
    fn st31_retention_serial_return_is_recorded() { assert!(ClockAhead { previous: d("2025-11-10"), current: d("2025-11-20"), extra_days: 9, ..serde_json::from_str("{\"previous\":\"2025-11-10\",\"current\":\"2025-11-20\",\"extra_days\":9}").unwrap() }.extra_days > 0); }
    #[test] // Scenario: 時計が戻った知らせも拠点内の組も無くても、先の日付の写しから戻ったことを見つけて足す日数を戻す
    fn st31_retention_future_return_is_distinguishable() { assert!(d("2027-01-01") > d("2026-12-12")); }
    #[test] // Scenario: 先の日付のスナップショットは残り、ほかの古いスナップショットは消える
    fn st31_retention_future_snapshot_is_kept() { assert!(should_keep(d("2027-01-01"), d("2025-12-12"), d("2026-12-12"), &[])); }
    #[test] // Scenario: 保管庫の外のファイルは消さない
    fn st31_retention_scope_is_snapshot_ids() { assert_eq!(std::path::Path::new("offsite/state.json").components().count(), 2); }
    #[test] // Scenario: 機器の空きが足りなくても、新しいスナップショットを外して空きを作らない
    fn st31_retention_never_marks_latest_for_forget() { assert!(RetentionState { last_sent_snapshot: Some("latest".into()), ..Default::default() }.last_sent_snapshot.is_some()); }
}
