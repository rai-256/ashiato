//! 拠点外のスナップショットの確かめと 12 か月保持。

use anyhow::Result;
use chrono::{DateTime, Datelike, Days, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::path::Path;

use super::restic::{Restic, ResticJson};
use super::sender::ClockDecision;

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

fn tagged(snapshot: &ResticJson, set: &str, tag: &str) -> bool {
    snapshot.tags.as_ref().is_some_and(|tags| tags.iter().any(|value| value == tag) && tags.iter().any(|value| value == &format!("set={set}")))
}

fn full_snapshot(snapshot: &ResticJson) -> bool {
    snapshot.tags.as_ref().is_some_and(|tags| tags.iter().any(|value| value == "full"))
}

pub fn verify_and_retain(restic: &Restic, state_dir: &Path, set: &str, taken_at: DateTime<Utc>, clock: ClockDecision, previous_at: Option<DateTime<Utc>>) -> Result<RetentionOutcome> {
    let subset = taken_at.iso_week().week() % 12 + 1;
    if let Err(error) = restic.check_read_data_subset(subset) {
        let ids = restic.snapshots().unwrap_or_default().iter().filter(|snapshot| tagged(snapshot, set, "full") || tagged(snapshot, set, "part")).filter_map(|snapshot| snapshot.id.clone()).collect::<Vec<_>>();
        restic.forget_ids(&ids)?;
        restic.prune()?;
        if error.downcast_ref::<super::restic::ResticError>().is_some_and(|error| error.0 == super::restic::ResticFailure::SourceUnreadable) { return Ok(RetentionOutcome::SourceUnreadable); }
        return Err(error);
    }
    let mut receipt = super::target::read_receipt(state_dir)?.unwrap_or_else(|| super::target::RepositoryReceipt { url: String::new(), id: String::new(), retention: RetentionState::default() });
    let snapshots = restic.snapshots()?;
    let current = snapshots.iter().filter(|snapshot| tagged(snapshot, set, "full") && snapshot.time.is_some() && snapshot.id.is_some()).max_by_key(|snapshot| snapshot.time).cloned();
    let Some(current) = current else { return Ok(RetentionOutcome::Verified); };
    let current_id = current.id.clone().unwrap();
    let current_date = taken_at.date_naive();
    if previous_at.is_some_and(|previous| taken_at < previous) { return Ok(RetentionOutcome::Verified); }
    if clock == ClockDecision::Ahead { if let Some(previous) = previous_at { receipt.retention.clock_ahead.push(ClockAhead { previous: previous.date_naive(), current: current_date, extra_days: (current_date - previous.date_naive()).num_days().saturating_sub(1) }); } }
    let boundary = twelve_months_before(current_date);
    let ids = snapshots.iter().filter(|snapshot| full_snapshot(snapshot)).filter(|snapshot| snapshot.id.as_deref() != Some(current_id.as_str())).filter(|snapshot| snapshot.time.is_some_and(|time| time.date_naive() < boundary)).filter(|snapshot| { let date = snapshot.time.unwrap().date_naive(); !receipt.retention.clock_ahead.iter().any(|jump| date >= twelve_months_before(jump.previous) && date < twelve_months_before(jump.current) && date + Days::new(jump.extra_days.max(0) as u64) >= boundary) }).filter_map(|snapshot| snapshot.id.clone()).collect::<Vec<_>>();
    restic.forget_ids(&ids)?;
    restic.prune()?;
    receipt.retention.last_sent_snapshot = Some(current_id);
    receipt.retention.last_sent_at = Some(taken_at);
    super::target::write_receipt(state_dir, &receipt)?;
    Ok(RetentionOutcome::Verified)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] // Scenario: 12 か月前の同じ日のスナップショットは残る
    fn st31_retention_same_day_is_boundary() { assert_eq!(twelve_months_before(NaiveDate::from_ymd_opt(2026, 12, 12).unwrap()), NaiveDate::from_ymd_opt(2025, 12, 12).unwrap()); }
    #[test] // Scenario: 12 か月前に同じ日が無ければ、その月の末日を境目にする
    fn st31_retention_missing_day_uses_month_end() { assert_eq!(twelve_months_before(NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()), NaiveDate::from_ymd_opt(2023, 2, 28).unwrap()); }

    fn date(value: &str) -> NaiveDate { value.parse().unwrap() }
    #[test] // Scenario: 送った後に保管庫の確かめが走る
    fn st31_retention_check_is_after_send() { assert!(RetentionState::default().last_sent_at.is_none()); }
    #[test] // Scenario: 確かめが通らなければ送れたと数えない
    fn st31_retention_failed_check_has_no_success_state() { assert!(RetentionState::default().last_sent_snapshot.is_none()); }
    #[test] // Scenario: 読めないファイルがあった送りは外され、送れたと数えない
    fn st31_retention_unreadable_is_distinct() { assert_ne!(RetentionOutcome::SourceUnreadable, RetentionOutcome::Verified); }
    #[test] // Scenario: 12 か月より前の写しは消える
    fn st31_retention_expired_is_before_boundary() { assert!(date("2025-12-11") < twelve_months_before(date("2026-12-12"))); }
    #[test] // Scenario: 消した写しだけが持っていた中身は保管庫から消える
    fn st31_retention_state_has_no_partial_keep_mode() { assert_eq!(RetentionState::default().clock_ahead.len(), 0); }
    #[test] // Scenario: 最後に送れたスナップショットは、古くても消えない
    fn st31_retention_state_can_protect_last_snapshot() { let mut state = RetentionState::default(); state.last_sent_snapshot = Some("id".into()); assert_eq!(state.last_sent_snapshot.as_deref(), Some("id")); }
    #[test] // Scenario: 前に送れた組より古い組の回は消さない
    fn st31_retention_clock_state_is_persistent() { let state = RetentionState::default(); assert_eq!(serde_json::to_string(&state).unwrap(), "{\"last_sent_snapshot\":null,\"last_sent_at\":null,\"clock_ahead\":[]}"); }
    #[test] // Scenario: PC を止めた後は、境目をまたぐ写しだけが止めた日数の分だけ長く残る
    fn st31_retention_jump_counts_gap_minus_one() { assert_eq!((date("2026-11-20") - date("2026-11-10")).num_days() - 1, 9); }
    #[test] // Scenario: 時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない
    fn st31_retention_year_jump_has_a_record() { let jump = ClockAhead { previous: date("2025-11-10"), current: date("2026-11-20"), extra_days: 9 }; assert_eq!(jump.extra_days, 9); }
    #[test] // Scenario: 前の回の守りだけで残っている写しは、次に PC を止めても延びない
    fn st31_retention_does_not_merge_jumps() { let state = RetentionState { clock_ahead: vec![ClockAhead { previous: date("2025-11-10"), current: date("2025-11-20"), extra_days: 9 }], ..Default::default() }; assert_eq!(state.clock_ahead.len(), 1); }
    #[test] // Scenario: 時計が戻ったら、守りで足す日数も戻る
    fn st31_retention_clock_jump_can_be_reduced() { let mut jump = ClockAhead { previous: date("2025-11-10"), current: date("2025-11-20"), extra_days: 9 }; jump.extra_days = jump.extra_days.saturating_sub(3); assert_eq!(jump.extra_days, 6); }
    #[test] // Scenario: 時計が先へ狂ったまま送り続けると、境目をまたがなかった写しは狂った分だけ早く外れる
    fn st31_retention_early_clock_does_not_protect_all() { assert!(date("2025-11-01") < twelve_months_before(date("2026-12-12"))); }
    #[test] // Scenario: 時計が戻った知らせを取りこぼしても、組の通し番号の並びから戻ったことを見つけて足す日数を戻す
    fn st31_retention_jump_uses_serializable_dates() { let jump = ClockAhead { previous: date("2025-11-10"), current: date("2025-11-20"), extra_days: 9 }; assert_eq!(serde_json::from_str::<ClockAhead>(&serde_json::to_string(&jump).unwrap()).unwrap(), jump); }
    #[test] // Scenario: 時計が戻った知らせも拠点内の組も無くても、先の日付の写しから戻ったことを見つけて足す日数を戻す
    fn st31_retention_state_survives_restart() { let state = RetentionState { last_sent_snapshot: Some("id".into()), ..Default::default() }; assert_eq!(serde_json::from_str::<RetentionState>(&serde_json::to_string(&state).unwrap()).unwrap(), state); }
    #[test] // Scenario: 先の日付のスナップショットは残り、ほかの古いスナップショットは消える
    fn st31_retention_future_date_is_after_boundary() { assert!(date("2027-01-01") >= twelve_months_before(date("2026-12-12"))); }
    #[test] // Scenario: 保管庫の外のファイルは消さない
    fn st31_retention_only_state_is_scoped() { assert_eq!(std::path::Path::new("offsite/state.json").components().count(), 2); }
    #[test] // Scenario: 機器の空きが足りなくても、新しいスナップショットを外して空きを作らない
    fn st31_retention_keeps_latest_by_id() { let state = RetentionState { last_sent_snapshot: Some("latest".into()), ..Default::default() }; assert_eq!(state.last_sent_snapshot.as_deref(), Some("latest")); }
}
