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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetentionOnlyResult {
    pub deleted: u64,
    pub reason: Option<&'static str>,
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
/// 全体のスナップショット（組を問わない）。組の名前は回ごとに違うので、時計の戻りと先の日付の写しは
/// 今の組でなく、保管庫の全部の全体の写しで見る（review R79）。
fn is_full(snapshot: &ResticJson) -> bool {
    snapshot
        .tags
        .as_ref()
        .is_some_and(|tags| tags.iter().any(|tag| tag == "full"))
}

/// 今の組の写し（時刻 `current_time`・通し番号 `current_seq`）より小さい通し番号なのに、後の時刻を持つ全体の写し
/// （その間に時計が戻った）の、最も新しい時刻。比べるのは今の組との間だけにする: 入れ直しで通し番号が 1 から
/// 数え直された古い写しどうしの逆転を、毎回の戻りと読まない（review R79）。
fn serial_return(
    snapshots: &[ResticJson],
    current_time: DateTime<Utc>,
    current_seq: u64,
) -> Option<DateTime<Utc>> {
    snapshots
        .iter()
        .filter(|snapshot| is_full(snapshot))
        .filter_map(|snapshot| Some((snapshot.time?, snapshot_seq(snapshot)?)))
        .filter(|(time, seq)| *seq < current_seq && *time > current_time)
        .map(|(time, _)| time)
        .max()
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
    let (current_time, current_seq) = current?;
    let sequence_is_after_jump = |seq: u64| {
        jumps
            .iter()
            .any(|jump| jump.last_seq.is_empty() || jump.last_seq.values().all(|last| seq > *last))
    };
    let future = snapshots
        .iter()
        .filter(|snapshot| is_full(snapshot))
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
    future.or_else(|| {
        serial_return(snapshots, current_time, current_seq)
            .filter(|_| sequence_is_after_jump(current_seq))
    })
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

/// 読めないファイルがあった組（restic の終了コード 3）の写しを、区切りも全体も外して消す。`backup` が 3 を返した
/// 送り（review R78）と、送った後の確かめが 3 を返した回の両方が使う。
pub(crate) fn remove_unreadable_set(restic: &Restic, set: &str) -> Result<()> {
    let ids = restic
        .snapshots()?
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
    Ok(())
}

pub(crate) fn source_unreadable_error(error: &anyhow::Error) -> bool {
    source_unreadable(error)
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

/// [`reduce_jumps`] と同じだが、既に何かで減らした件には当てない（D23 の 2）。1 件でも当てたら `true`
/// （当てる件が無ければ、その戻りは前の回で数え済み。review R98）。
fn reduce_unreduced_jumps(
    receipt: &mut super::target::RepositoryReceipt,
    previous: DateTime<Utc>,
    current_date: NaiveDate,
) -> bool {
    let reduced = (japan_date(previous) - current_date).num_days().max(0);
    let marker = format!("behind:{current_date}");
    let mut applied = false;
    for jump in &mut receipt.retention.clock_ahead {
        if jump.reduced.is_empty() {
            jump.extra_days = jump.extra_days.saturating_sub(reduced).max(0);
            jump.reduced.push(marker.clone());
            applied = true;
        }
    }
    applied
}

/// 拠点内に残る組 1 つ（置き場の印・通し番号・組の時刻）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSet {
    pub place: String,
    pub seq: u64,
    pub taken_at: DateTime<Utc>,
}

/// 拠点内に残る組の並びから時計の戻りを見つけ、控えの件の延ばす日数を減らす（D23 の 1。review R79）。
///
/// 置き場の印ごとに通し番号の順に並べ、前の組より前の時刻を持つ組を戻った回とし、戻った分は前の組の日付から
/// その組の日付までの日数にする。件に控えた J の時点の最後の通し番号より後の組の戻りだけを、その件に当てる。
/// 同じ戻り（置き場の印と通し番号）で同じ件を 2 回減らさない。控えを書き換えたら `true`。
pub fn reduce_local_returns(
    receipt: &mut super::target::RepositoryReceipt,
    sets: &[LocalSet],
) -> bool {
    let mut by_place: BTreeMap<&str, Vec<&LocalSet>> = BTreeMap::new();
    for set in sets {
        by_place.entry(set.place.as_str()).or_default().push(set);
    }
    let mut changed = false;
    for (place, mut ordered) in by_place {
        ordered.sort_by_key(|set| set.seq);
        for pair in ordered.windows(2) {
            let (before, returned) = (pair[0], pair[1]);
            if returned.taken_at >= before.taken_at {
                continue;
            }
            let days = (japan_date(before.taken_at) - japan_date(returned.taken_at))
                .num_days()
                .max(0);
            let marker = format!("local:{place}:{}", returned.seq);
            for jump in &mut receipt.retention.clock_ahead {
                let after_jump = jump
                    .last_seq
                    .get(place)
                    .is_none_or(|last| returned.seq > *last);
                if after_jump && !jump.reduced.iter().any(|value| value == &marker) {
                    jump.extra_days = jump.extra_days.saturating_sub(days).max(0);
                    jump.reduced.push(marker.clone());
                    changed = true;
                }
            }
        }
    }
    changed
}

/// 送る回と起動のときに、拠点内の組の並びから戻りを見つけて控えに書く（D23 の 1）。
pub(crate) fn record_local_returns(state_dir: &Path, sets: &[LocalSet]) {
    let Ok(Some(mut receipt)) = super::target::read_receipt(state_dir) else {
        return;
    };
    if reduce_local_returns(&mut receipt, sets) {
        let _ = super::target::write_receipt(state_dir, &receipt);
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
            remove_unreadable_set(restic, set)?;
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
    // spec の「その前に送れた組の時刻より前」（控えの last_sent_at）と、1 つ前に取りにいった回の知らせの、
    // どちらより前でも戻った回にする（知らせだけで比べると、送れた組より前の組を送る回を見落とす。review R85）
    let noticed = [previous_at, receipt.retention.last_sent_at]
        .into_iter()
        .flatten()
        .filter(|previous| taken_at < *previous)
        .max();
    let returned = if clock == ClockDecision::Behind || noticed.is_some() {
        if let Some(previous) = noticed.or(previous_at) {
            reduce_jumps(&mut receipt, previous, current_date);
        }
        noticed.or(inferred).is_some()
    } else if let Some(previous) = inferred {
        // 保管庫の写しから見つけた戻り（D23 の 2）は、まだ減らした戻りの無い件にだけ当てる
        // （拠点内の組の並び（D23 の 1）と同じ戻りを 2 回減らさない）。先の日付の写しは実時間が追いつくまで
        // 残るので、前の回で数え済みの戻り（当てる件が無い）を、毎回の戻りと読まない（review R98）
        reduce_unreduced_jumps(&mut receipt, previous, current_date)
    } else {
        false
    };
    if returned {
        record_prune_skipped(state_dir, "clock_behind");
        tracing::warn!(
            kind = "offsite_retention",
            reason = "clock_behind",
            "時計が戻った回の消去を行わない"
        );
        // 戻った回も送れた組にする。先の日付の組の時刻を控えに残すと、実時間がその日付に追いつくまで
        // 後の回が全部「送れた組より前」になり、消さないままになる（review R98）
        receipt.retention.last_sent_snapshot = Some(current_id);
        receipt.retention.last_sent_at = Some(taken_at);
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
        is_full(snapshot)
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

/// 送らずに保管庫へ繋ぐ回の保持。最後に送れた完全は残し、古い完全と送りかけの区切りだけを外す。
pub fn retain_only(
    restic: &Restic,
    state_dir: &Path,
    now: DateTime<Utc>,
) -> Result<RetentionOnlyResult> {
    let current_date = japan_date(now);
    let boundary = twelve_months_before(current_date);
    let receipt = super::target::read_receipt(state_dir)?;
    if receipt
        .as_ref()
        .and_then(|value| value.retention.last_sent_at)
        .is_some_and(|last| japan_date(last) > current_date)
    {
        record_prune_skipped(state_dir, "clock_behind");
        return Ok(RetentionOnlyResult {
            deleted: 0,
            reason: Some("clock_behind"),
        });
    }
    let snapshots = restic.snapshots()?;
    let last_sent = receipt
        .as_ref()
        .and_then(|value| value.retention.last_sent_snapshot.as_deref());
    let ids = snapshots
        .iter()
        .filter_map(|snapshot| {
            let id = snapshot.id.as_ref()?;
            let date = japan_date(snapshot.time?);
            let tags = snapshot.tags.as_ref()?;
            let full = tags.iter().any(|tag| tag == "full");
            let part = tags.iter().any(|tag| tag == "part");
            let old_full = full && date < boundary && Some(id.as_str()) != last_sent;
            let abandoned_part = part && date <= current_date;
            (old_full || abandoned_part).then(|| id.clone())
        })
        .collect::<Vec<_>>();
    let deleted = ids.len() as u64;
    if !ids.is_empty() {
        restic.forget_ids(&ids)?;
        restic.prune()?;
    }
    Ok(RetentionOnlyResult {
        deleted,
        reason: None,
    })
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
        fixture_with(name, dates, fail_check, false)
    }
    /// 本番と同じく、組ごとに名前の違う写し（最後の 1 つだけが今の組）を置く（review R79）。
    fn fixture_distinct(name: &str, dates: &[&str]) -> Fixture {
        fixture_with(name, dates, false, true)
    }
    fn fixture_with(name: &str, dates: &[&str], fail_check: bool, distinct_sets: bool) -> Fixture {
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
            &super::super::restic::NEVER_STOPS,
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
                        if distinct_sets && index + 1 < dates.len() {
                            format!("set={set}-earlier-{index}")
                        } else {
                            format!("set={set}")
                        },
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
    #[test]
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
    #[test]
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
    #[test]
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

    fn all_full_dates(fixture: &Fixture) -> Vec<NaiveDate> {
        let mut dates = fixture
            .restic
            .snapshots()
            .unwrap()
            .into_iter()
            .filter(is_full)
            .filter_map(|snapshot| snapshot.time.map(japan_date))
            .collect::<Vec<_>>();
        dates.sort_unstable();
        dates
    }
    fn retain_now(f: &Fixture) {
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
    }
    fn first_jump(f: &Fixture) -> ClockAhead {
        super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap()
            .retention
            .clock_ahead[0]
            .clone()
    }

    // 組の名前は回ごとに違う（本番の形）。先の日付の写しも通し番号の逆転も、ほかの組にしか現れない（review R79）
    #[test] // Scenario: 時計が戻った知らせを取りこぼしても、組の通し番号の並びから戻ったことを見つけて足す日数を戻す
    fn st31_retention_serial_return_across_sets_is_recorded() {
        let f = fixture_distinct("serial-return-sets", &["2027-01-01", "2026-12-12"]);
        add_jump(&f);
        retain_now(&f);
        let jump = first_jump(&f);
        assert_eq!(jump.extra_days, 0);
        assert_eq!(jump.reduced.len(), 1);
    }
    #[test] // Scenario: 時計が戻った知らせも拠点内の組も無くても、先の日付の写しから戻ったことを見つけて足す日数を戻す
    fn st31_retention_future_return_across_sets_is_distinguishable() {
        let f = fixture_distinct("future-return-sets", &["2027-01-01", "2026-12-12"]);
        add_jump(&f);
        retain_now(&f);
        assert_eq!(first_jump(&f).reduced.len(), 1);
        assert_eq!(
            all_full_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
            ]
        );
    }
    #[test] // Scenario: 先の日付のスナップショットは残り、ほかの古いスナップショットは消える
    fn st31_retention_future_snapshot_across_sets_is_kept() {
        let f = fixture_distinct("future-sets", &["2025-12-11", "2027-01-01", "2026-12-12"]);
        retain_now(&f);
        assert_eq!(
            all_full_dates(&f),
            vec![
                NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
                NaiveDate::from_ymd_opt(2027, 1, 1).unwrap()
            ]
        );
        assert_eq!(
            super::super::status::read(&f.state)
                .prune_skipped
                .map(|skipped| skipped.reason),
            Some("future_snapshot".to_owned())
        );
    }

    /// 本番と同じく、新しい名前の組を 1 つ送り（`seq` はその組の通し番号）、送った後の確かめと保持を回す
    /// （先の日付の組 → 戻った組 → 次の組、と続けて回す試験に使う。review R98）
    fn send_round(
        f: &Fixture,
        label: &str,
        date: &str,
        seq: u64,
        clock: ClockDecision,
        previous: Option<&str>,
    ) {
        let set = format!("{}-{label}", f.set);
        let source = f.root.path().join(format!("source-{label}"));
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("payload"), label).unwrap();
        f.restic
            .backup_with_options(
                &source,
                &[
                    format!("set={set}"),
                    "full".to_owned(),
                    format!("seq={seq}"),
                    "pg=17".to_owned(),
                ],
                at(date),
                None,
            )
            .unwrap();
        let outcome = verify_and_retain_with_status_file(
            &f.restic,
            &f.state,
            &f.state.join("status.json"),
            &set,
            at(date),
            clock,
            previous.map(at),
        )
        .unwrap();
        assert_eq!(outcome, RetentionOutcome::Verified);
    }
    fn weekly_sundays(from: &str, to: &str) -> Vec<String> {
        let (mut day, last) = (at(from).date_naive(), at(to).date_naive());
        let mut dates = Vec::new();
        while day <= last {
            dates.push(day.to_string());
            day = day + Days::new(7);
        }
        dates
    }
    fn prune_reason(f: &Fixture) -> Option<String> {
        super::super::status::read(&f.state)
            .prune_skipped
            .map(|skipped| skipped.reason)
    }
    fn ymd(value: &str) -> NaiveDate {
        at(value).date_naive()
    }

    // 続けて回す: 先の日付の組を送る → 戻った組（消さない）→ 起き直した後の次の組（境目で消す）。
    // 先の日付の組の時刻を控えに残したまま・同じ戻りを毎回の戻りと読むと、次の組でも消さない（review R98）
    #[test] // Scenario: 時計が戻った知らせも拠点内の組も無くても、先の日付の写しから戻ったことを見つけて足す日数を戻す
    fn st31_retention_future_return_then_next_round_prunes() {
        let weekly = weekly_sundays("2025-12-07", "2026-11-29");
        let dates = weekly.iter().map(String::as_str).collect::<Vec<_>>();
        let f = fixture_distinct("future-return-flow", &dates);
        let mut seq = dates.len() as u64;
        // 2026-12-05 の回の次の回で時計が 1 年先へ進み、その完全の組（2027-12-05）を送った
        seq += 1;
        send_round(
            &f,
            "jump",
            "2027-12-05",
            seq,
            ClockDecision::Ahead,
            Some("2026-12-05"),
        );
        assert!(all_full_dates(&f).contains(&ymd("2025-12-07")));
        // 時計が直った。戻った知らせは受けていない
        seq += 1;
        send_round(&f, "back", "2026-12-13", seq, ClockDecision::Normal, None);
        assert_eq!(prune_reason(&f).as_deref(), Some("clock_behind"));
        assert!(
            all_full_dates(&f).contains(&ymd("2025-12-07")),
            "戻った回に消した"
        );
        // 起き直した後（1 つ前の回の知らせは無い）
        seq += 1;
        send_round(&f, "next", "2026-12-20", seq, ClockDecision::Normal, None);
        let after = all_full_dates(&f);
        assert!(after.contains(&ymd("2027-12-05")), "先の日付の写しを消した");
        assert!(
            !after.contains(&ymd("2025-12-07")),
            "戻った後の回でも消さない"
        );
        assert!(after.contains(&ymd("2025-12-14")));
        assert_eq!(prune_reason(&f).as_deref(), Some("future_snapshot"));
    }

    // 続けて回す: 先の日付の組を最後に送った後に、戻った組 → 次の組（review R98）
    #[test] // Scenario: 先の日付のスナップショットは残り、ほかの古いスナップショットは消える
    fn st31_retention_future_snapshot_then_next_rounds_prune() {
        let f = fixture_distinct("future-flow", &["2025-11-01", "2027-06-01"]);
        let mut receipt = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap();
        receipt.retention.last_sent_at = Some(at("2027-06-01"));
        super::super::target::write_receipt(&f.state, &receipt).unwrap();
        send_round(&f, "back", "2026-11-29", 3, ClockDecision::Normal, None);
        assert_eq!(prune_reason(&f).as_deref(), Some("clock_behind"));
        assert_eq!(all_full_dates(&f).len(), 3, "戻った回に消した");
        send_round(&f, "next", "2026-12-06", 4, ClockDecision::Normal, None);
        assert_eq!(
            all_full_dates(&f),
            vec![ymd("2026-11-29"), ymd("2026-12-06"), ymd("2027-06-01")]
        );
        assert_eq!(prune_reason(&f).as_deref(), Some("future_snapshot"));
    }

    fn local(place: &str, seq: u64, date: &str) -> LocalSet {
        LocalSet {
            place: place.to_owned(),
            seq,
            taken_at: at(date),
        }
    }
    fn receipt_with_jump(last_seq: &[(&str, u64)]) -> super::super::target::RepositoryReceipt {
        super::super::target::RepositoryReceipt {
            url: String::new(),
            id: String::new(),
            retention: RetentionState {
                clock_ahead: vec![ClockAhead {
                    previous: NaiveDate::from_ymd_opt(2026, 11, 20).unwrap(),
                    current: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
                    extra_days: 10,
                    last_seq: last_seq
                        .iter()
                        .map(|(k, v)| ((*k).to_owned(), *v))
                        .collect(),
                    reduced: Vec::new(),
                }],
                ..Default::default()
            },
        }
    }
    // spec「送れた組の時刻が、その前に送れた組の時刻より前」: 1 つ前の回の知らせが前でも、控えの送れた時刻と比べる（review R85）
    #[test]
    fn st31_retention_older_than_the_last_sent_set_is_clock_behind() {
        let f = fixture("behind-last-sent", &["2025-12-01", "2026-12-12"]);
        let mut receipt = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap();
        receipt.retention.last_sent_at = Some(at("2027-01-01"));
        super::super::target::write_receipt(&f.state, &receipt).unwrap();
        verify_and_retain_with_status_file(
            &f.restic,
            &f.state,
            &f.state.join("status.json"),
            &f.set,
            f.current,
            ClockDecision::Normal,
            Some(at("2026-12-11")),
        )
        .unwrap();
        assert_eq!(snapshot_dates(&f).len(), 2, "戻った回に古い写しを消した");
        assert_eq!(
            super::super::status::read(&f.state)
                .prune_skipped
                .map(|skipped| skipped.reason),
            Some("clock_behind".to_owned())
        );
    }

    // D23 の 1: 拠点内に残る組の通し番号の並び（review R79）
    #[test]
    fn st31_retention_local_sets_find_the_return() {
        let mut receipt = receipt_with_jump(&[("default", 4)]);
        let sets = [
            local("default", 4, "2026-12-01"),
            local("default", 5, "2026-12-04"),
            // 時計が戻った回: 前の組（12-04）より前の時刻
            local("default", 6, "2026-11-30"),
        ];
        assert!(reduce_local_returns(&mut receipt, &sets));
        let jump = &receipt.retention.clock_ahead[0];
        assert_eq!(jump.extra_days, 6, "12-04 から 11-30 の 4 日を減らす");
        assert_eq!(jump.reduced, ["local:default:6"]);
        // 同じ戻りで 2 回減らさない（送る回と起動のときの両方で見る）
        assert!(!reduce_local_returns(&mut receipt, &sets));
        assert_eq!(receipt.retention.clock_ahead[0].extra_days, 6);
    }
    #[test]
    fn st31_retention_local_sets_before_the_jump_are_not_applied() {
        // J の時点の最後の通し番号（6）以前の戻りは、その件に当てない
        let mut receipt = receipt_with_jump(&[("default", 6)]);
        let sets = [
            local("default", 5, "2026-12-04"),
            local("default", 6, "2026-11-30"),
        ];
        assert!(!reduce_local_returns(&mut receipt, &sets));
        assert_eq!(receipt.retention.clock_ahead[0].extra_days, 10);
        // 置き場ごとに並べる: ほかの置き場の組との時刻の前後は戻りにしない
        let mut receipt = receipt_with_jump(&[]);
        let sets = [
            local("default", 5, "2026-12-04"),
            local("chosen", 6, "2026-11-30"),
        ];
        assert!(!reduce_local_returns(&mut receipt, &sets));
    }
    #[test]
    fn st31_retention_local_return_is_not_counted_again_from_the_repository() {
        // 拠点内の並びで減らした件は、保管庫の写しから見つけた同じ戻りで 2 回減らさない（D23 の 2 の条件）
        // 2025-11-28 は件の境目（2025-11-20〜2025-12-01）をまたぐ写しで、今の回（2026-11-25）の 12 か月の内に
        // あるので消えず、件が控えに残る（空の控えで下の assert が素通りしない。review R103）
        let f = fixture_distinct(
            "local-then-repo",
            &["2025-11-28", "2027-01-01", "2026-11-25"],
        );
        add_jump(&f);
        let mut receipt = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap();
        reduce_local_returns(
            &mut receipt,
            &[
                local("default", 1, "2027-01-01"),
                local("default", 2, "2026-11-25"),
            ],
        );
        super::super::target::write_receipt(&f.state, &receipt).unwrap();
        let reduced = first_jump(&f).extra_days;
        // 保管庫の写しから見つけた同じ戻りは、減らし済みの件に当てない（当てなければ戻った回と読まない。review R98）
        assert!(!reduce_unreduced_jumps(
            &mut receipt.clone(),
            at("2027-01-01"),
            at("2026-11-25").date_naive()
        ));
        retain_now(&f);
        // 減らし済みの件は、境目をまたぐ写しが残らなければ控えから外れる。残っていれば減らした日数のまま
        let after = super::super::target::read_receipt(&f.state)
            .unwrap()
            .unwrap()
            .retention
            .clock_ahead;
        // 件が残っていることも見る（空の控えでは「2 回減らさない」を何も確かめない。review R103）
        assert!(!after.is_empty(), "減らし済みの件が控えから消えた");
        assert!(after
            .iter()
            .all(|jump| jump.extra_days == reduced && jump.reduced.len() == 1));
    }

    #[test]
    fn st31_retention_renumbered_old_snapshots_are_not_a_return() {
        let snapshot = |seq: u64, date: &str| ResticJson {
            paths: None,
            message_type: Some("snapshot".to_owned()),
            id: Some(format!("id-{seq}-{date}")),
            snapshots: None,
            tags: Some(vec![
                format!("set=set-{seq}-{date}"),
                "full".to_owned(),
                format!("seq={seq}"),
            ]),
            time: Some(at(date)),
        };
        // 入れ直しで通し番号が 1 から数え直された。古い写しどうしの逆転（6 の後に 5）も、今の組（1）との比べも戻りでない
        let snapshots = vec![
            snapshot(6, "2026-10-01"),
            snapshot(5, "2026-10-08"),
            snapshot(1, "2026-12-12"),
        ];
        assert_eq!(serial_return(&snapshots, at("2026-12-12"), 1), None);
        // 今の組より小さい番号が後の時刻にあれば、戻り
        let snapshots = vec![snapshot(7, "2027-01-01"), snapshot(8, "2026-12-12")];
        assert_eq!(
            serial_return(&snapshots, at("2026-12-12"), 8),
            Some(at("2027-01-01"))
        );
    }

    #[test]
    fn st31_retention_infers_return_without_behind_notice() {
        let set = "return-inference";
        let snapshots = vec![
            ResticJson {
                paths: None,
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
                paths: None,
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
            &super::super::restic::NEVER_STOPS,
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
