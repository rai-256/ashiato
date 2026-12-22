// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! バックアップの判定（ST30）: 予定・保持・時計の守り・空きの守り。
//!
//! **どれも壁時計も置き場も読まない。** 時刻・組の一覧・空きは呼ぶ側が渡す。
//! 日付と時刻は日本時間（夏時間が無いので +09:00 の固定）で数える。

use std::collections::{BTreeMap, HashMap, HashSet};

use ashiato_build_stamp::Channel;
use chrono::{
    DateTime, Datelike, Days, FixedOffset, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta,
    TimeZone, Timelike, Utc, Weekday,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Frequency {
    Daily,
    #[serde(rename = "every_12h")]
    Every12h,
    #[serde(rename = "every_6h")]
    Every6h,
}

impl Frequency {
    pub const fn hours(self) -> u32 {
        match self {
            Self::Daily => 24,
            Self::Every12h => 12,
            Self::Every6h => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    pub frequency: Frequency,
    pub hour: u8,
    pub full_weekday: Weekday,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            frequency: Frequency::Daily,
            hour: 2,
            full_weekday: Weekday::Sun,
        }
    }
}

impl Schedule {
    pub fn validate(self) -> Result<(), &'static str> {
        if self.hour < 24 {
            Ok(())
        } else {
            Err("invalid_schedule")
        }
    }
}

/// 起動が取る時刻を過ぎていたときに、起きてから待つ長さ（収集アプリの溜めた分が届くのを待つ。D24（仮））。
const BOOT_WAIT: TimeDelta = TimeDelta::minutes(10);
/// 失敗した回の後、次の試みまで空ける長さ（D33（仮））。
const RETRY_WAIT: TimeDelta = TimeDelta::hours(1);
/// 1 日に試す回数の上限（D33（仮））。
const DAILY_ATTEMPTS: usize = 3;
/// 戻せる日の下限は、今日のこの日数だけ前の日（D12）。
const KEEP_DAYS: Days = Days::new(30);
/// 時計が前回に取りにいった回からこれを超えて先なら、古い組を消さない（D23（仮））。
const CLOCK_AHEAD_LIMIT: TimeDelta = TimeDelta::days(2);
/// 残している間にもう一度進んだ回の間は、この長さとだけ数える（D52（deep.md Q14））。
/// 境目の [`CLOCK_AHEAD_LIMIT`] とは別の幅。
const KEPT_JUMP_SPAN: TimeDelta = TimeDelta::days(1);
/// 1 GB（Windows の表示と同じ 1024 の 3 乗）。
pub const GIB: u64 = 1024 * 1024 * 1024;
/// 余白。ドライブの大きさに依らない固定の 20 GiB（CH30 D6（仮））。
pub const MARGIN_BYTES: u64 = 20 * GIB;
/// 組の名前の時刻の形（UTC）。
const STAMP_FORMAT: &str = "%Y%m%dT%H%M%SZ";
/// 既定の置き場の組の目録に書く、置き場の印（D36（仮））。
pub const DEFAULT_MARK: &str = "default";

/// 組を書く置き場（D19）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// 既定の置き場。
    Default,
    /// 本人が選んだ置き場。
    Chosen,
}

/// 選んだ置き場を調べた結果。
#[derive(Debug, Clone, Copy)]
pub struct ChosenProbe<'a> {
    /// 組の置き場のフォルダがある。
    pub folder_exists: bool,
    /// 置き場の印 `place.json` の `id`（無い・読めないなら `None`）。
    pub mark: Option<&'a str>,
    /// 設定の `ASHIATO_BACKUP_CHOSEN_ID`。
    pub expected: Option<&'a str>,
    /// 置き場の下にファイルを書いて消せる。
    pub writable: bool,
}

impl ChosenProbe<'_> {
    /// フォルダがあり、印が設定と合う（ここの組を数えてよい）。
    pub fn readable(&self) -> bool {
        self.folder_exists && self.expected.is_some() && self.mark == self.expected
    }
}

/// その回に組を書く置き場。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Destination {
    pub place: Place,
    /// 置き場を選んでいるのに届かず、既定の置き場にした。
    pub chosen_unavailable: bool,
}

/// 組を書く置き場を決める（D35（仮））。`chosen` は選んでいなければ `None`。
/// 読めて書ける選んだ置き場だけを使い、ほかは既定の置き場にする。
pub fn destination(chosen: Option<&ChosenProbe<'_>>) -> Destination {
    let usable = chosen.map(|probe| probe.readable() && probe.writable);
    Destination {
        place: if usable == Some(true) {
            Place::Chosen
        } else {
            Place::Default
        },
        chosen_unavailable: usable == Some(false),
    }
}

/// 組を書く置き場の組のほかに、「その日の組」に数える取れた回の時刻（D38）。
///
/// 選んだ置き場に取る回と、置き場を選んでいないときは何も足さない（書く置き場の組だけで数える）。
/// 選んだ置き場に届かない回は、読める選んだ置き場の最後の組と、状態の記録の最後の成功を足す。
pub fn taken_elsewhere(
    destination: Destination,
    readable_chosen: &[SetInfo],
    last_success: Option<DateTime<Utc>>,
) -> Vec<DateTime<Utc>> {
    if !destination.chosen_unavailable {
        return Vec::new();
    }
    last_set(readable_chosen)
        .map(|set| set.taken_at)
        .into_iter()
        .chain(last_success)
        .collect()
}

/// 時計の守りの「前回に取りにいった回」の始まりの時刻（D18・D38）。状態の記録のもの（失敗した回も含む）。
/// 記録が無くなっていれば、読める置き場ごとの（この回に取れた `taken` より前の）最後の組のうち、いちばん遅い時刻。
pub fn previous_attempt(
    recorded: Option<DateTime<Utc>>,
    places: &[&[SetInfo]],
    taken: Option<&SetName>,
) -> Option<DateTime<Utc>> {
    recorded.or_else(|| {
        places
            .iter()
            .filter_map(|sets| {
                sets.iter()
                    .filter(|set| Some(&set.name) != taken)
                    .max_by_key(|set| set.seq)
            })
            .map(|set| set.taken_at)
            .max()
    })
}

/// 通し番号が最後の組。
fn last_set(sets: &[SetInfo]) -> Option<&SetInfo> {
    sets.iter().max_by_key(|set| set.seq)
}

/// 組の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum SetKind {
    /// それだけで組み直せる。
    Full,
    /// 依る組の上に組み直す。
    Incremental,
}

impl SetKind {
    const fn name_suffix(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Incremental => "incr",
        }
    }
}

/// 組のフォルダの名前 `<UTC の YYYYMMDDTHHMMSSZ>-<full|incr>`（D21（仮））。
///
/// この型の値は組の置き場の直下の 1 段の名前だけで、区切り文字・`..`・書きかけの `.part` は持てない。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetName(String);

impl SetName {
    /// 取り始めた時刻と種類から名前を作る。
    pub fn new(taken_at: DateTime<Utc>, kind: SetKind) -> Self {
        Self(format!(
            "{}-{}",
            taken_at.format(STAMP_FORMAT),
            kind.name_suffix()
        ))
    }

    /// 組の名前の形でなければ `None`。
    pub fn parse(name: &str) -> Option<Self> {
        let (stamp, suffix) = name.split_once('-')?;
        if ![SetKind::Full, SetKind::Incremental]
            .iter()
            .any(|kind| kind.name_suffix() == suffix)
        {
            return None;
        }
        // chrono は桁の足りない形や符号も読むので、字の並びを先に見る
        let shaped = stamp.len() == 16
            && stamp.bytes().enumerate().all(|(i, b)| match i {
                8 => b == b'T',
                15 => b == b'Z',
                _ => b.is_ascii_digit(),
            });
        if !shaped || NaiveDateTime::parse_from_str(stamp, STAMP_FORMAT).is_err() {
            return None;
        }
        Some(Self(name.to_owned()))
    }

    /// フォルダの名前。
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 組の名前に記録された、取り始めた UTC の時刻。
    pub fn taken_at(&self) -> DateTime<Utc> {
        let (stamp, _) = self.0.split_once('-').expect("validated set name");
        NaiveDateTime::parse_from_str(stamp, STAMP_FORMAT)
            .expect("validated set timestamp")
            .and_utc()
    }
}

/// 取れた組 1 つ（目録のある組だけを渡す）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetInfo {
    /// フォルダの名前。
    pub name: SetName,
    /// 種類。
    pub kind: SetKind,
    /// 通し番号（取れた順に増える）。
    pub seq: u64,
    /// 組の時刻（取り始めた時刻）。
    pub taken_at: DateTime<Utc>,
    /// 依る組（完全は `None`）。
    pub depends_on: Option<SetName>,
    /// この組が予定の回か、今すぐの回か。
    pub origin: SetOrigin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetOrigin {
    Scheduled,
    Now,
    SendNow,
}

#[allow(clippy::derivable_impls)]
impl Default for SetOrigin {
    fn default() -> Self {
        Self::Scheduled
    }
}

/// 「今取るか」を決める材料。
#[derive(Debug, Clone, Copy)]
pub struct ScheduleInput<'a> {
    /// 差し込んだ時計の今。
    pub now: DateTime<Utc>,
    /// サーバの系統（取る時刻が違う）。
    pub channel: Channel,
    /// 組を書く置き場の、取れた組の一覧（順は問わない）。
    pub sets: &'a [SetInfo],
    /// ほかに「その日の組」に数える取れた回の時刻（[`taken_elsewhere`]）。
    pub other_taken: &'a [DateTime<Utc>],
    /// サーバが起きた時刻。
    pub booted_at: DateTime<Utc>,
    /// 前の回が走っている。
    pub running: bool,
    /// 更新の途中の印がある。
    pub updating: bool,
    /// 夜の書き直しが錠を握っている。
    pub rewriting: bool,
    /// 失敗した回の時刻（今日より前のものが混ざっていてよい）。
    pub failures: &'a [DateTime<Utc>],
}

/// 今は取らない理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    /// 前の回が走っている。
    Running,
    /// 今日の取る時刻の前。
    NotYetDue,
    /// 今日の組がある。
    DoneToday,
    /// 更新の途中。
    Updating,
    /// 夜の書き直しの途中。
    Rewriting,
    /// 起きてからの待ちの間。
    BootDelay,
    /// 今日は上限の回数まで失敗した。
    DailyLimit,
    /// 失敗の後の間を空けている。
    RetryLater,
    /// 予定の設定を読めない。
    Unreadable,
    /// 拠点内のバックアップを切っている。
    Disabled,
}

/// 1 回の見直しの結論。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// この種類の組を今取る。
    Take(SetKind),
    /// 次の見直しまで待つ。
    Wait(Wait),
}

fn japan() -> FixedOffset {
    FixedOffset::east_opt(9 * 3600).expect("+09:00")
}

/// その時刻の日本時間の日付。
pub fn japan_date(at: DateTime<Utc>) -> NaiveDate {
    at.with_timezone(&japan()).date_naive()
}

/// `date`（日本時間）の取る時刻。正式版は 2:00、開発版は 2:30（D15・D32（仮））。
pub fn due_at(date: NaiveDate, channel: Channel) -> DateTime<Utc> {
    let minute = match channel {
        Channel::Official => 0,
        Channel::Dev => 30,
    };
    let time = NaiveTime::from_hms_opt(2, minute, 0).expect("02:00 か 02:30");
    japan()
        .from_local_datetime(&date.and_time(time))
        .single()
        .expect("固定の差")
        .with_timezone(&Utc)
}

/// 最後に過ぎた予定の時刻。始まりの時刻から間隔を足して日付をまたぐ。
#[allow(clippy::flat_map_option)]
pub fn last_due(now: DateTime<Utc>, schedule: Schedule, channel: Channel) -> Option<DateTime<Utc>> {
    let today = japan_date(now);
    let interval = schedule.frequency.hours();
    (-8i64..=1i64)
        .flat_map(|offset| {
            let base = if offset < 0 {
                today.checked_sub_days(Days::new((-offset) as u64))?
            } else {
                today.checked_add_days(Days::new(offset as u64))?
            };
            Some((0..24 / interval).filter_map(move |slot| {
                let local = base
                    .and_hms_opt(schedule.hour as u32, 0, 0)?
                    .checked_add_signed(TimeDelta::hours((slot * interval) as i64))?;
                let shifted = if matches!(channel, Channel::Dev) {
                    local.checked_add_signed(TimeDelta::minutes(30))?
                } else {
                    local
                };
                japan()
                    .from_local_datetime(&shifted)
                    .single()
                    .map(|v| v.with_timezone(&Utc))
            }))
        })
        .flatten()
        .filter(|due| *due <= now)
        .max()
}

/// 見直し 1 回の判定。何日逃していても、取るのは今日の 1 回だけ。
///
/// 眠りから覚めて取る時刻を飛び越えた回は、覚めた後の最初の見直しがそのまま拾う。
pub fn decide(input: &ScheduleInput<'_>) -> Decision {
    decide_with_schedule(input, Schedule::default(), None)
}

pub fn decide_with_schedule(
    input: &ScheduleInput<'_>,
    schedule: Schedule,
    enabled_since: Option<DateTime<Utc>>,
) -> Decision {
    decide_with_schedule_and_change(input, schedule, enabled_since, None)
}

pub fn decide_with_schedule_and_change(
    input: &ScheduleInput<'_>,
    schedule: Schedule,
    enabled_since: Option<DateTime<Utc>>,
    schedule_changed_at: Option<DateTime<Utc>>,
) -> Decision {
    let now = input.now;
    if input.running {
        return Decision::Wait(Wait::Running);
    }
    let Some(due) = last_due(now, schedule, input.channel) else {
        return Decision::Wait(Wait::NotYetDue);
    };
    let local_now = now.with_timezone(&japan());
    let start_minute =
        schedule.hour as u32 * 60 + u32::from(matches!(input.channel, Channel::Dev)) * 30;
    // 日次だけは、始まりの時刻より前に前日の回を取り直さない。間隔予定は
    // `last_due` が返す「最後に過ぎた予定」をそのまま使う。
    if schedule.frequency == Frequency::Daily
        && local_now.hour() * 60 + local_now.minute() < start_minute
    {
        return Decision::Wait(Wait::NotYetDue);
    }
    if enabled_since.is_some_and(|enabled| due < enabled) {
        return Decision::Wait(Wait::NotYetDue);
    }
    // 最後の組だけを見る。今より先の時刻の組（時計が戻った）は今日の組に数えず、取るのを止めない
    let latest = input
        .sets
        .iter()
        .filter(|set| set.origin == SetOrigin::Scheduled)
        .max_by_key(|set| set.seq)
        .map(|set| set.taken_at);
    let mut counted = latest.iter().chain(input.other_taken);
    if counted.any(|at| due <= *at && *at <= now) {
        return Decision::Wait(Wait::DoneToday);
    }
    if input.updating {
        return Decision::Wait(Wait::Updating);
    }
    if input.rewriting {
        return Decision::Wait(Wait::Rewriting);
    }
    // 起きた時点で取る時刻を過ぎていた回だけ待つ。起きた時刻が今より先（時計が戻った）なら待たない
    let booted = input.booted_at;
    if due <= booted && booted <= now && now - booted < BOOT_WAIT {
        return Decision::Wait(Wait::BootDelay);
    }
    let failed_due = || {
        input
            .failures
            .iter()
            .filter(|f| last_due(**f, schedule, input.channel) == Some(due))
    };
    if failed_due().count() >= DAILY_ATTEMPTS {
        return Decision::Wait(Wait::DailyLimit);
    }
    // 時計が戻る前の（今より先の）失敗は、回数には数えるが間の起点にしない
    let last_failure = failed_due().filter(|f| **f <= now).max();
    if last_failure.is_some_and(|f| now - *f < RETRY_WAIT) {
        return Decision::Wait(Wait::RetryLater);
    }
    let kind = kind_for(input.sets, due, schedule);
    // 予定を変えた直後は、変更前に取れた直近の完全を新しい予定の鎖の根として使う。
    // 変更時刻より後の完全を逃していれば、通常の曜日判定（完全）を優先する。
    let kind = if kind == SetKind::Full
        && due.with_timezone(&japan()).weekday() != schedule.full_weekday
        && schedule_changed_at.is_some_and(|changed| {
            let had_previous_full = input.sets.iter().any(|set| {
                set.kind == SetKind::Full
                    && set.origin == SetOrigin::Scheduled
                    && set.taken_at < changed
            });
            let has_new_full = input.sets.iter().any(|set| {
                set.kind == SetKind::Full
                    && set.origin == SetOrigin::Scheduled
                    && set.taken_at >= changed
            });
            had_previous_full && !has_new_full
        }) {
        SetKind::Incremental
    } else {
        kind
    };
    Decision::Take(kind)
}

/// 今日取る組の種類。日曜、取れた完全が無い、最後の完全の後に日曜の取る時刻を過ぎた、のどれかで完全。
pub fn kind_for(sets: &[SetInfo], due: DateTime<Utc>, schedule: Schedule) -> SetKind {
    let due_day = japan_date(due);
    let full_due = (0..=7)
        .filter_map(|days| {
            let day = due_day.checked_sub_days(Days::new(days))?;
            if day.weekday() != schedule.full_weekday {
                return None;
            }
            let minute = due.with_timezone(&japan()).time().minute();
            japan()
                .from_local_datetime(&day.and_hms_opt(schedule.hour as u32, minute, 0)?)
                .single()
                .map(|value| value.with_timezone(&Utc))
        })
        .filter(|at| *at <= due)
        .max();
    let last_full = sets
        .iter()
        .filter(|s| s.kind == SetKind::Full && s.origin == SetOrigin::Scheduled)
        .max_by_key(|s| s.seq);
    match last_full {
        _ if full_due == Some(due) => SetKind::Full,
        Some(full) if full_due.is_some_and(|at| full.taken_at >= at) => SetKind::Incremental,
        _ => SetKind::Full,
    }
}

/// 鎖の根（完全）の名前。依る組が一覧に無ければ、その無い組の名前を根にする。
fn chain_root<'a>(set: &'a SetInfo, by_name: &HashMap<&SetName, &'a SetInfo>) -> &'a SetName {
    let mut current = set;
    // 目録が壊れて依り方が輪になっていても終わるように、組の数で打ち切る
    for _ in 0..by_name.len() {
        let Some(parent) = &current.depends_on else {
            break;
        };
        match by_name.get(parent) {
            Some(found) => current = found,
            None => return parent,
        }
    }
    &current.name
}

/// 置き場 1 つの中の、保持の期間を過ぎても残す組。
pub type KeptSets = HashSet<SetName>;

/// 置き場が 1 つのときの保持で消す組（D5・D12）。`today` は日本時間の今日。
///
/// 組の日付は、その組と通し番号で 1 つ前の組の時刻の遅い方。30 日前の日以降の組を含む鎖と、
/// 最新の完全の鎖・最後の組の鎖は丸ごと残し、ほかの鎖を丸ごと返す。`kept` の組を含む鎖
/// （[`kept_chains`]）は返さない。返す順は新しい組から（途中で止まっても、残った組は組み直せる）。
pub fn sets_to_delete(sets: &[SetInfo], today: NaiveDate, kept: &KeptSets) -> Vec<SetName> {
    expired(sets, today, true, kept)
}

/// 保持で消す組を、置き場ごとに返す（D36（仮））。`places` は読める置き場の、今の印を持つ組。
/// 30 日の規則はそれぞれに当て、期間を過ぎても残す最新の鎖は、いちばん新しい組のある置き場のものだけ。
/// `kept` は置き場ごとの、時計が先へ進んだ回のために残す組（`places` と同じ順。足りない分は空）。
pub fn places_to_delete(
    places: &[&[SetInfo]],
    today: NaiveDate,
    kept: &[KeptSets],
) -> Vec<Vec<SetName>> {
    let newest_in = |sets: &[SetInfo]| sets.iter().map(|set| set.taken_at).max();
    let newest = places.iter().filter_map(|sets| newest_in(sets)).max();
    let none = KeptSets::new();
    places
        .iter()
        .enumerate()
        .map(|(i, sets)| {
            let kept = kept.get(i).unwrap_or(&none);
            expired(sets, today, newest_in(sets) == newest, kept)
        })
        .collect()
}

/// `keep_latest` は、最新の完全の鎖と最後の組の鎖を期間を過ぎても残す。
fn expired(
    sets: &[SetInfo],
    today: NaiveDate,
    keep_latest: bool,
    also_kept: &KeptSets,
) -> Vec<SetName> {
    let cutoff = today - KEEP_DAYS;
    let mut ordered: Vec<&SetInfo> = sets.iter().collect();
    ordered.sort_by_key(|s| s.seq);
    let by_name: HashMap<&SetName, &SetInfo> = ordered.iter().map(|s| (&s.name, *s)).collect();

    let mut kept: HashSet<&SetName> = ordered
        .iter()
        .filter(|s| also_kept.contains(&s.name))
        .map(|s| chain_root(s, &by_name))
        .collect();
    let mut previous: Option<&SetInfo> = None;
    for set in &ordered {
        let dated = previous.map_or(set.taken_at, |p| p.taken_at.max(set.taken_at));
        if japan_date(dated) >= cutoff {
            kept.insert(chain_root(set, &by_name));
        }
        previous = Some(set);
    }
    if keep_latest {
        let latest_full = ordered.iter().rfind(|s| s.kind == SetKind::Full);
        for set in latest_full.into_iter().chain(ordered.last()) {
            kept.insert(chain_root(set, &by_name));
        }
    }

    ordered
        .iter()
        .rev()
        .filter(|s| !kept.contains(chain_root(s, &by_name)))
        .map(|s| s.name.clone())
        .collect()
}

/// 時計が先へ進んだ回 1 件の記録（D50（仮）・D52（deep.md Q14））。この回より前の組を 30 日のあいだ残す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClockJump {
    /// その回の始まりの時刻。
    pub at: DateTime<Utc>,
    /// その 1 つ前に取りにいった回の始まりの時刻。残す鎖は、この日の 30 日の保持で決める。
    pub previous: DateTime<Utc>,
    /// 30 日を数え始める時刻（この日本時間の日が 1 日目）。
    pub counting_from: DateTime<Utc>,
    /// 置き場の印ごとの、その回より前の最後の通し番号。印が無い置き場は、次に読めた回に
    /// [`note_unread_places`] が埋める。
    pub last_seq: BTreeMap<String, u64>,
}

impl ClockJump {
    /// `today` が 30 日の中（1 日目から 30 日目まで）か、それより前。
    fn counting(&self, today: NaiveDate) -> bool {
        today < japan_date(self.counting_from) + KEEP_DAYS
    }
}

/// 置き場 1 つの、印と取れた組。
#[derive(Debug, Clone, Copy)]
pub struct PlaceSets<'a> {
    pub mark: &'a str,
    pub sets: &'a [SetInfo],
}

/// 取りにいった回 1 つを、時計が先へ進んだ回の記録に数える（D52（deep.md Q14））。`previous` は 1 つ前に
/// 取りにいった回、`last_seq` はこの回より前の、置き場の印ごとの最後の通し番号。
///
/// 先へ進んだ回は、残している件の飛んだ間を 1 日とだけ数えて 1 件足す。時計が 1 日目より前に戻った件は
/// この回を 1 日目にする。30 日を数え終えた件は、時計が戻ったとも進んだとも見ない回だけで除く。
pub fn count_round(
    jumps: &mut Vec<ClockJump>,
    previous: Option<DateTime<Utc>>,
    round_at: DateTime<Utc>,
    last_seq: &BTreeMap<String, u64>,
) {
    let skip = clock_skip(round_at, previous);
    count_kept(jumps, previous, round_at);
    if let Some(previous) = previous.filter(|_| skip == Some(RetentionSkip::ClockAhead)) {
        jumps.push(ClockJump {
            at: round_at,
            previous,
            counting_from: round_at,
            last_seq: last_seq.clone(),
        });
    }
}

/// この回を、もう残している件（この回より前の時計が先へ進んだ回）にだけ数える: 飛んだ間は 1 日とだけ数え、
/// 1 日目より前に戻っていればこの回の日から数え直し、30 日を数え終えた件を外す。
pub fn count_kept(
    jumps: &mut Vec<ClockJump>,
    previous: Option<DateTime<Utc>>,
    round_at: DateTime<Utc>,
) {
    let skip = clock_skip(round_at, previous);
    if let Some(previous) = previous.filter(|_| skip == Some(RetentionSkip::ClockAhead)) {
        let excess = round_at - previous - KEPT_JUMP_SPAN;
        for jump in jumps.iter_mut() {
            jump.counting_from += excess;
        }
    }
    let today = japan_date(round_at);
    for jump in jumps.iter_mut() {
        if today < japan_date(jump.counting_from) {
            jump.counting_from = round_at;
        }
    }
    if skip.is_none() {
        jumps.retain(|jump| jump.counting(today));
    }
}

/// 状態の記録を失ったときの数え直し（D50（仮））。置き場ごとに、組の時刻を通し番号の順に
/// 回の時刻とみなして、最初から数える。ほかの置き場の通し番号は分からないので記録に入れない。
pub fn recount_jumps(places: &[PlaceSets<'_>]) -> Vec<ClockJump> {
    let mut all = Vec::new();
    for place in places {
        let mut ordered: Vec<&SetInfo> = place.sets.iter().collect();
        ordered.sort_by_key(|s| s.seq);
        let mut jumps = Vec::new();
        for pair in ordered.windows(2) {
            let last_seq = BTreeMap::from([(place.mark.to_owned(), pair[0].seq)]);
            count_round(
                &mut jumps,
                Some(pair[0].taken_at),
                pair[1].taken_at,
                &last_seq,
            );
        }
        all.extend(jumps);
    }
    all
}

/// 進んだ回に読めなかった（通し番号の分からない）置き場は、次に読めた回の組を全部、前の組とみなす
/// （D50（仮））。`places` はこの回に読めた置き場。
pub fn note_unread_places(jumps: &mut [ClockJump], places: &[PlaceSets<'_>]) {
    for jump in jumps {
        for place in places {
            let last = last_set(place.sets).map_or(0, |set| set.seq);
            jump.last_seq.entry(place.mark.to_owned()).or_insert(last);
        }
    }
}

/// 時計が先へ進んだ回のために残す組を、置き場ごとに返す（`places` と同じ順。D52（deep.md Q14））。
///
/// 30 日を数えている件ごとに、その回より前の組へ、1 つ前に取りにいった回の日の保持を当てたときに
/// 残る組。どれか 1 件でも残すと決めれば残す。
pub fn kept_chains(
    jumps: &[ClockJump],
    places: &[PlaceSets<'_>],
    today: NaiveDate,
) -> Vec<KeptSets> {
    let mut kept = vec![KeptSets::new(); places.len()];
    for jump in jumps.iter().filter(|jump| jump.counting(today)) {
        let earlier: Vec<Vec<SetInfo>> = places
            .iter()
            .map(|place| {
                // 印の無い置き場は、全部を前の組とみなす
                let last = jump.last_seq.get(place.mark).copied().unwrap_or(u64::MAX);
                place
                    .sets
                    .iter()
                    .filter(|set| set.seq <= last)
                    .cloned()
                    .collect()
            })
            .collect();
        let slices: Vec<&[SetInfo]> = earlier.iter().map(Vec::as_slice).collect();
        let doomed = places_to_delete(&slices, japan_date(jump.previous), &[]);
        for ((kept, sets), doomed) in kept.iter_mut().zip(&earlier).zip(doomed) {
            let doomed: HashSet<SetName> = doomed.into_iter().collect();
            kept.extend(
                sets.iter()
                    .map(|set| set.name.clone())
                    .filter(|name| !doomed.contains(name)),
            );
        }
    }
    kept
}

/// 古い組を消さなかった理由（D18）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RetentionSkip {
    /// 時計が前回に取りにいった回より前。
    ClockBehind,
    /// 時計が前回に取りにいった回から 2 日を超えて先。
    ClockAhead,
    /// 最後の組と 1 つ前の組で、時刻の順が通し番号の順と食い違う。
    OrderMismatch,
}

impl RetentionSkip {
    /// 状態の口とログに出す語。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClockBehind => "clock_behind",
            Self::ClockAhead => "clock_ahead",
            Self::OrderMismatch => "order_mismatch",
        }
    }
}

/// この回の時計を、前回に取りにいった回の時刻と比べる（D18・D23（仮））。
pub fn clock_skip(
    round_at: DateTime<Utc>,
    previous_attempt: Option<DateTime<Utc>>,
) -> Option<RetentionSkip> {
    let previous = previous_attempt?;
    if round_at < previous {
        Some(RetentionSkip::ClockBehind)
    } else if round_at - previous > CLOCK_AHEAD_LIMIT {
        Some(RetentionSkip::ClockAhead)
    } else {
        None
    }
}

/// この回の保持を見送るか。`round_at` はこの回の時刻（取り始め）、`previous_attempt` は
/// **この回より前の**最後に取りにいった回の時刻。`sets` はこの回に組を書く置き場の、取れた組も含む一覧。
pub fn retention_skip(
    round_at: DateTime<Utc>,
    previous_attempt: Option<DateTime<Utc>>,
    sets: &[SetInfo],
) -> Option<RetentionSkip> {
    clock_skip(round_at, previous_attempt)
        .or_else(|| order_mismatched(sets).then_some(RetentionSkip::OrderMismatch))
}

/// 同じ置き場の最後の組と 1 つ前の組で、時刻の順が通し番号の順と食い違う（D18）。
pub fn order_mismatched(sets: &[SetInfo]) -> bool {
    let mut ordered: Vec<&SetInfo> = sets.iter().collect();
    ordered.sort_by_key(|s| s.seq);
    matches!(
        ordered.as_slice(),
        [.., before, latest] if latest.taken_at < before.taken_at
    )
}

/// 写す見込みの大きさ（D4）。完全は DB と共有できない原本の和。増分は前の増分の 2 倍、無ければ DB の大きさ。
pub fn estimate_bytes(
    kind: SetKind,
    db_bytes: u64,
    unshared_media_bytes: u64,
    previous_incremental_bytes: Option<u64>,
) -> u64 {
    match kind {
        SetKind::Full => db_bytes.saturating_add(unshared_media_bytes),
        SetKind::Incremental => {
            previous_incremental_bytes.map_or(db_bytes, |previous| previous.saturating_mul(2))
        }
    }
}

/// 見込みの分を写した後も、置き場のドライブに 20 GiB の余白が残るか。
pub fn has_room(free_bytes: u64, estimate: u64) -> bool {
    free_bytes
        .checked_sub(estimate)
        .is_some_and(|left| left >= MARGIN_BYTES)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::needless_update)]
    #![allow(clippy::unwrap_used)]
    use super::*;
    use chrono::{Datelike, Days, TimeDelta, Weekday};

    // ---- 組み立ての道具 ----

    /// 日本時間の `YYYY-MM-DDTHH:MM:SS`。
    fn jst(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(&format!("{s}+09:00"))
            .unwrap()
            .with_timezone(&Utc)
    }

    fn day(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn set(seq: u64, taken: &str, kind: SetKind, depends_on: Option<&SetInfo>) -> SetInfo {
        let taken_at = jst(taken);
        SetInfo {
            name: SetName::new(taken_at, kind),
            kind,
            seq,
            taken_at,
            depends_on: depends_on.map(|s| s.name.clone()),
            origin: SetOrigin::Scheduled,
        }
    }

    /// `from`（日曜なら完全から始まる）から `until` の前の日まで、毎日 2:00 の組。最初の組は完全。
    fn daily(from: &str, until: &str) -> Vec<SetInfo> {
        let mut sets: Vec<SetInfo> = Vec::new();
        let mut d = day(from);
        while d < day(until) {
            let kind = if sets.is_empty() || d.weekday() == Weekday::Sun {
                SetKind::Full
            } else {
                SetKind::Incremental
            };
            let depends = match kind {
                SetKind::Full => None,
                SetKind::Incremental => sets.last(),
            };
            let next = set(
                sets.len() as u64 + 1,
                &format!("{d}T02:00:00"),
                kind,
                depends,
            );
            sets.push(next);
            d = d.checked_add_days(Days::new(1)).unwrap();
        }
        sets
    }

    fn input<'a>(now: &str, sets: &'a [SetInfo]) -> ScheduleInput<'a> {
        ScheduleInput {
            now: jst(now),
            channel: Channel::Official,
            sets,
            other_taken: &[],
            booted_at: jst("2026-11-01T12:00:00"),
            running: false,
            updating: false,
            rewriting: false,
            failures: &[],
        }
    }

    const TAKE_FULL: Decision = Decision::Take(SetKind::Full);
    const TAKE_INCR: Decision = Decision::Take(SetKind::Incremental);

    /// `date` の 2:00 の前は待ち、2:00 には `expected` を取る。
    fn assert_due_at_two(date: &str, expected: Decision) {
        let sets = daily("2026-11-22", date);
        assert_eq!(
            decide(&input(&format!("{date}T01:59:59"), &sets)),
            Decision::Wait(Wait::NotYetDue)
        );
        assert_eq!(decide(&input(&format!("{date}T02:00:00"), &sets)), expected);
    }

    // ---- 予定 ----

    #[test]
    fn st30_plan_monday_takes_incremental_at_two() {
        assert_due_at_two("2026-11-30", TAKE_INCR);
    }

    #[test]
    fn st30_plan_tuesday_takes_incremental_at_two() {
        assert_due_at_two("2026-12-01", TAKE_INCR);
    }

    #[test]
    fn st30_plan_wednesday_takes_incremental_at_two() {
        assert_due_at_two("2026-12-02", TAKE_INCR);
    }

    #[test]
    fn st30_plan_thursday_takes_incremental_at_two() {
        assert_due_at_two("2026-12-03", TAKE_INCR);
    }

    #[test]
    fn st30_plan_friday_takes_incremental_at_two() {
        assert_due_at_two("2026-12-04", TAKE_INCR);
    }

    #[test]
    fn st30_plan_saturday_takes_incremental_at_two() {
        assert_due_at_two("2026-12-05", TAKE_INCR);
    }

    #[test]
    fn st30_plan_sunday_takes_full_at_two() {
        assert_due_at_two("2026-12-06", TAKE_FULL);
    }

    #[test]
    fn st30_plan_dev_channel_takes_at_half_past_two() {
        // 開発版の履歴: 日曜 2:30 の完全だけ
        let sets = [set(1, "2026-11-29T02:30:00", SetKind::Full, None)];
        let dev = |now| ScheduleInput {
            channel: Channel::Dev,
            ..input(now, &sets)
        };
        assert_eq!(
            decide(&dev("2026-11-30T02:00:00")),
            Decision::Wait(Wait::NotYetDue)
        );
        assert_eq!(
            decide(&dev("2026-11-30T02:29:59")),
            Decision::Wait(Wait::NotYetDue)
        );
        assert_eq!(decide(&dev("2026-11-30T02:30:00")), TAKE_INCR);
    }

    #[test]
    fn ch45_plan_start_hour_change_uses_the_next_schedule() {
        // Scenario: 始まりの時刻を 4:00 に変えると、次の組は 4:00 に取る
        let sets = [set(1, "2026-11-29T02:00:00", SetKind::Full, None)];
        let schedule = Schedule {
            hour: 4,
            ..Schedule::default()
        };
        let changed = jst("2026-11-30T01:00:00");
        assert_eq!(
            decide_with_schedule_and_change(
                &input("2026-11-30T03:59:59", &sets),
                schedule,
                None,
                Some(changed),
            ),
            Decision::Wait(Wait::NotYetDue)
        );
        assert_eq!(
            decide_with_schedule_and_change(
                &input("2026-11-30T04:01:00", &sets),
                schedule,
                None,
                Some(changed),
            ),
            TAKE_INCR
        );
    }

    #[test]
    fn ch45_plan_full_weekday_is_used_for_full_and_other_days_increment() {
        // Scenario: 完全の曜日を水曜に変えると、水曜に完全を取り、日曜は増分を取る
        let schedule = Schedule {
            full_weekday: Weekday::Wed,
            ..Schedule::default()
        };
        let sunday = [set(1, "2026-11-29T02:00:00", SetKind::Full, None)];
        let wed = set(2, "2026-12-02T02:00:00", SetKind::Full, Some(&sunday[0]));
        assert_eq!(
            decide_with_schedule(&input("2026-12-02T02:01:00", &sunday), schedule, None),
            TAKE_FULL
        );
        assert_eq!(
            decide_with_schedule(
                &input("2026-12-06T02:01:00", &[sunday[0].clone(), wed]),
                schedule,
                None
            ),
            TAKE_INCR
        );
    }

    #[test]
    fn ch45_plan_dev_schedule_is_shifted_thirty_minutes() {
        // Scenario: 開発版の予定は 30 分ずれる
        let schedule = Schedule {
            frequency: Frequency::Every12h,
            hour: 3,
            ..Schedule::default()
        };
        let sets: [SetInfo; 0] = [];
        let at = |now| ScheduleInput {
            channel: Channel::Dev,
            ..input(now, &sets)
        };
        let enabled = Some(jst("2026-11-30T00:00:00"));
        assert_eq!(
            decide_with_schedule(&at("2026-11-30T03:29:59"), schedule, enabled),
            Decision::Wait(Wait::NotYetDue)
        );
        assert_eq!(
            decide_with_schedule(&at("2026-11-30T03:30:00"), schedule, enabled),
            TAKE_FULL
        );
        assert_eq!(
            decide_with_schedule(&at("2026-11-30T15:30:00"), schedule, enabled),
            TAKE_FULL
        );
    }

    #[test]
    fn ch45_plan_twelve_hour_schedule_has_two_due_times() {
        // Scenario: 12 時間ごとの予定では、平日に増分の組が 2 つ取れる
        let schedule = Schedule {
            frequency: Frequency::Every12h,
            hour: 3,
            ..Schedule::default()
        };
        let mut sets = Vec::new();
        assert_eq!(
            decide_with_schedule(&input("2026-11-30T03:01:00", &sets), schedule, None),
            TAKE_FULL
        );
        sets.push(set(1, "2026-11-30T03:00:00", SetKind::Full, None));
        assert_eq!(
            decide_with_schedule(&input("2026-11-30T15:01:00", &sets), schedule, None),
            TAKE_INCR
        );
        sets.push(set(
            2,
            "2026-11-30T15:00:00",
            SetKind::Incremental,
            sets.last(),
        ));
        assert_eq!(
            decide_with_schedule(&input("2026-12-01T02:59:59", &sets), schedule, None),
            Decision::Wait(Wait::DoneToday)
        );
    }

    #[test]
    fn ch45_plan_six_hour_schedule_wraps_to_the_next_day() {
        // Scenario: 6 時間ごとの予定では、完全の曜日の始まりの時刻に完全、ほかの時刻に増分が取れる
        let schedule = Schedule {
            frequency: Frequency::Every6h,
            hour: 2,
            full_weekday: Weekday::Wed,
            ..Schedule::default()
        };
        let mut sets = Vec::new();
        assert_eq!(
            decide_with_schedule(&input("2026-12-02T02:01:00", &sets), schedule, None),
            TAKE_FULL
        );
        sets.push(set(1, "2026-12-02T02:00:00", SetKind::Full, None));
        for (seq, at, after) in [
            (2, "2026-12-02T08:00:00", "2026-12-02T08:01:00"),
            (3, "2026-12-02T14:00:00", "2026-12-02T14:01:00"),
            (4, "2026-12-02T20:00:00", "2026-12-02T20:01:00"),
        ] {
            assert_eq!(
                decide_with_schedule(&input(after, &sets), schedule, None),
                TAKE_INCR
            );
            sets.push(set(seq, at, SetKind::Incremental, sets.last()));
        }
    }

    #[test]
    fn ch45_plan_counts_failures_per_due_time() {
        // Scenario: 6 時間ごとの予定で 3 回失敗したら、次の予定の時刻まで取らない
        let schedule = Schedule {
            frequency: Frequency::Every6h,
            hour: 2,
            ..Schedule::default()
        };
        let failures = [
            jst("2026-11-30T08:00:00"),
            jst("2026-11-30T09:00:00"),
            jst("2026-11-30T10:00:00"),
        ];
        let value = ScheduleInput {
            failures: &failures,
            ..input("2026-11-30T13:59:00", &[])
        };
        assert_eq!(
            decide_with_schedule(&value, schedule, None),
            Decision::Wait(Wait::DailyLimit)
        );
        let value = ScheduleInput {
            now: jst("2026-11-30T14:01:00"),
            ..value
        };
        assert_eq!(decide_with_schedule(&value, schedule, None), TAKE_FULL);
    }

    #[test]
    fn ch45_plan_now_origin_does_not_complete_a_scheduled_due() {
        // Scenario: 今すぐ取った組があっても、その後の予定の時刻には組を取る
        let mut now = set(1, "2026-11-30T03:00:00", SetKind::Full, None);
        now.origin = SetOrigin::Now;
        let sets = [now];
        let value = input("2026-11-30T03:01:00", &sets);
        assert_eq!(
            decide_with_schedule(&value, Schedule::default(), None),
            TAKE_FULL
        );
    }

    #[test]
    fn ch45_plan_scheduled_origin_completes_a_due() {
        // Scenario: 予定の時刻の後に今すぐ取った組は、その予定の時刻の組に数えない
        let scheduled = set(1, "2026-11-30T02:00:00", SetKind::Full, None);
        let sets = [scheduled];
        let value = input("2026-11-30T02:01:00", &sets);
        assert_eq!(
            decide_with_schedule(&value, Schedule::default(), None),
            Decision::Wait(Wait::DoneToday)
        );
    }

    #[test]
    fn ch45_plan_invalid_schedule_rejects_non_hour() {
        assert_eq!(
            Schedule {
                hour: 24,
                ..Schedule::default()
            }
            .validate(),
            Err("invalid_schedule")
        );
    }

    #[test]
    fn ch45_plan_default_schedule_is_daily_at_two_on_sunday() {
        let schedule = Schedule::default();
        assert_eq!(schedule.frequency, Frequency::Daily);
        assert_eq!(schedule.hour, 2);
        assert_eq!(schedule.full_weekday, Weekday::Sun);
    }

    #[test]
    fn ch45_plan_enabled_since_skips_old_due_times() {
        let input = input("2026-11-30T04:00:00", &[]);
        let schedule = Schedule {
            hour: 4,
            ..Schedule::default()
        };
        assert_eq!(
            decide_with_schedule(&input, schedule, Some(jst("2026-11-30T03:00:00"))),
            TAKE_FULL
        );
    }

    #[test]
    fn ch45_plan_six_hour_kind_after_full_is_incremental() {
        let schedule = Schedule {
            frequency: Frequency::Every6h,
            ..Schedule::default()
        };
        let full = set(1, "2026-11-29T02:00:00", SetKind::Full, None);
        let sets = [full];
        assert_eq!(
            decide_with_schedule(&input("2026-11-29T08:01:00", &sets), schedule, None),
            TAKE_INCR
        );
    }

    #[test]
    fn ch45_plan_now_failure_does_not_count_toward_scheduled_attempts() {
        // Scenario: 今すぐ取るの失敗は、予定の時刻の試みの回数に数えない
        let schedule = Schedule::default();
        let failures = [jst("2026-11-30T02:00:00"), jst("2026-11-30T03:00:00")];
        let value = ScheduleInput {
            failures: &failures,
            ..input("2026-11-30T04:01:00", &[])
        };
        assert_eq!(decide_with_schedule(&value, schedule, None), TAKE_FULL);
    }

    #[test]
    fn ch45_plan_schedule_change_stops_overriding_after_new_full() {
        let schedule = Schedule {
            full_weekday: Weekday::Wed,
            ..Schedule::default()
        };
        let changed = jst("2026-11-30T10:00:00");
        let old_full = set(1, "2026-11-29T02:00:00", SetKind::Full, None);
        let new_full = set(2, "2026-12-02T02:00:00", SetKind::Full, Some(&old_full));
        assert_eq!(
            decide_with_schedule_and_change(
                &input("2026-12-06T02:01:00", &[old_full.clone(), new_full]),
                schedule,
                None,
                Some(changed),
            ),
            TAKE_INCR
        );
    }

    #[test]
    fn ch45_plan_reenabled_before_missed_full_keeps_full_kind() {
        // Scenario: 入れ直した後は、切っていた間の予定を取り直さない
        let prior_full = set(1, "2026-11-22T02:00:00", SetKind::Full, None);
        let schedule = Schedule::default();
        assert_eq!(
            decide_with_schedule(
                &input("2026-12-03T02:01:00", &[prior_full]),
                schedule,
                Some(jst("2026-12-02T10:00:00")),
            ),
            TAKE_FULL
        );
    }

    #[test]
    fn ch45_plan_interval_uses_the_last_due_across_midnight() {
        let schedule = Schedule {
            frequency: Frequency::Every12h,
            hour: 3,
            ..Schedule::default()
        };
        assert_eq!(
            decide_with_schedule(&input("2026-11-30T00:30:00", &[]), schedule, None,),
            TAKE_FULL
        );
    }

    #[test]
    fn st30_plan_second_set_of_the_day_is_not_taken() {
        let sets = daily("2026-11-22", "2026-12-01");
        assert_eq!(
            decide(&input("2026-11-30T09:00:00", &sets)),
            Decision::Wait(Wait::DoneToday)
        );
    }

    #[test]
    fn st30_plan_set_before_the_scheduled_time_does_not_count_for_the_day() {
        let mut sets = daily("2026-11-22", "2026-11-30");
        let early = set(9, "2026-11-30T00:30:00", SetKind::Incremental, sets.last());
        sets.push(early);
        assert_eq!(decide(&input("2026-11-30T02:00:00", &sets)), TAKE_INCR);
    }

    #[test]
    fn st30_plan_nine_minutes_after_boot_waits() {
        let sets = daily("2026-11-22", "2026-11-30");
        let booted = ScheduleInput {
            booted_at: jst("2026-11-30T08:00:00"),
            ..input("2026-11-30T08:09:00", &sets)
        };
        assert_eq!(decide(&booted), Decision::Wait(Wait::BootDelay));
    }

    #[test]
    fn st30_plan_ten_minutes_after_boot_takes() {
        let sets = daily("2026-11-22", "2026-11-30");
        let booted = ScheduleInput {
            booted_at: jst("2026-11-30T08:00:00"),
            ..input("2026-11-30T08:10:00", &sets)
        };
        assert_eq!(decide(&booted), TAKE_INCR);
    }

    #[test]
    fn st30_plan_boot_before_the_scheduled_time_takes_without_delay() {
        let sets = daily("2026-11-22", "2026-11-30");
        let booted = ScheduleInput {
            booted_at: jst("2026-11-30T01:55:00"),
            ..input("2026-11-30T02:00:00", &sets)
        };
        assert_eq!(decide(&booted), TAKE_INCR);
    }

    #[test]
    fn st30_plan_clock_jumping_over_the_time_takes_at_the_next_check() {
        // 起きたまま 1:00 から 9:00 へ飛んだ
        let sets = daily("2026-11-22", "2026-11-30");
        let woke = ScheduleInput {
            booted_at: jst("2026-11-29T12:00:00"),
            ..input("2026-11-30T09:00:00", &sets)
        };
        assert_eq!(decide(&woke), TAKE_INCR);
    }

    #[test]
    fn st30_plan_clock_moved_back_past_boot_does_not_hold_the_boot_delay() {
        // 起きた後に時計が戻り、起きた時刻が今より先になっても、待ち続けない
        let sets = daily("2026-11-22", "2026-11-30");
        let back = ScheduleInput {
            booted_at: jst("2026-12-20T08:00:00"),
            ..input("2026-11-30T09:00:00", &sets)
        };
        assert_eq!(decide(&back), TAKE_INCR);
    }

    #[test]
    fn st30_plan_clock_behind_the_last_success_still_takes() {
        // 前回の成功（12/1 2:00）より 1 日戻った
        let sets = daily("2026-11-22", "2026-12-02");
        assert_eq!(decide(&input("2026-11-30T02:00:00", &sets)), TAKE_INCR);
    }

    #[test]
    fn st30_plan_three_missed_days_are_taken_once() {
        let mut sets = daily("2026-11-22", "2026-11-30");
        assert_eq!(decide(&input("2026-12-03T09:00:00", &sets)), TAKE_INCR);
        let caught_up = set(9, "2026-12-03T09:00:00", SetKind::Incremental, sets.last());
        sets.push(caught_up);
        assert_eq!(
            decide(&input("2026-12-03T09:01:00", &sets)),
            Decision::Wait(Wait::DoneToday)
        );
    }

    #[test]
    fn st30_plan_twelve_missed_days_are_taken_once_as_full() {
        let mut sets = daily("2026-11-22", "2026-11-30");
        assert_eq!(decide(&input("2026-12-12T09:00:00", &sets)), TAKE_FULL);
        let caught_up = set(9, "2026-12-12T09:00:00", SetKind::Full, None);
        sets.push(caught_up);
        assert_eq!(
            decide(&input("2026-12-12T09:01:00", &sets)),
            Decision::Wait(Wait::DoneToday)
        );
    }

    #[test]
    fn st30_plan_missed_sunday_makes_the_next_set_full() {
        // 日曜（11/29）の組が無いまま月曜
        let sets = daily("2026-11-22", "2026-11-29");
        assert_eq!(decide(&input("2026-11-30T02:00:00", &sets)), TAKE_FULL);
    }

    #[test]
    fn st30_plan_no_previous_set_makes_full() {
        assert_eq!(decide(&input("2026-11-30T02:00:00", &[])), TAKE_FULL);
    }

    #[test]
    fn st30_plan_no_listed_full_makes_full() {
        let mut sets = daily("2026-11-29", "2026-11-30");
        sets.push(set(
            2,
            "2026-11-30T02:00:00",
            SetKind::Incremental,
            sets.last(),
        ));
        sets.remove(0);
        assert_eq!(decide(&input("2026-12-01T02:00:00", &sets)), TAKE_FULL);
    }

    #[test]
    fn st30_plan_running_round_blocks_the_next() {
        let busy = ScheduleInput {
            running: true,
            ..input("2026-11-30T02:00:00", &[])
        };
        assert_eq!(decide(&busy), Decision::Wait(Wait::Running));
    }

    #[test]
    fn st30_plan_update_in_progress_blocks() {
        let updating = ScheduleInput {
            updating: true,
            ..input("2026-11-30T02:00:00", &[])
        };
        assert_eq!(decide(&updating), Decision::Wait(Wait::Updating));
    }

    #[test]
    fn st30_plan_rewrite_lock_blocks() {
        let rewriting = ScheduleInput {
            rewriting: true,
            ..input("2026-11-30T03:30:00", &[])
        };
        assert_eq!(decide(&rewriting), Decision::Wait(Wait::Rewriting));
    }

    #[test]
    fn st30_plan_fifty_nine_minutes_after_failure_waits() {
        let failures = [jst("2026-11-30T02:00:00")];
        let after = ScheduleInput {
            failures: &failures,
            ..input("2026-11-30T02:59:00", &[])
        };
        assert_eq!(decide(&after), Decision::Wait(Wait::RetryLater));
    }

    #[test]
    fn st30_plan_sixty_minutes_after_failure_takes() {
        let failures = [jst("2026-11-30T02:00:00")];
        let after = ScheduleInput {
            failures: &failures,
            ..input("2026-11-30T03:00:00", &[])
        };
        assert_eq!(decide(&after), TAKE_FULL);
    }

    #[test]
    fn st30_plan_fourth_attempt_of_the_day_is_refused() {
        let failures = [
            jst("2026-11-30T02:00:00"),
            jst("2026-11-30T03:00:00"),
            jst("2026-11-30T04:00:00"),
        ];
        let after = ScheduleInput {
            failures: &failures,
            ..input("2026-11-30T23:59:00", &[])
        };
        assert_eq!(decide(&after), Decision::Wait(Wait::DailyLimit));
    }

    #[test]
    fn st30_plan_next_day_after_three_failures_takes_at_two() {
        let failures = [
            jst("2026-11-30T02:00:00"),
            jst("2026-11-30T03:00:00"),
            jst("2026-11-30T04:00:00"),
        ];
        let at = |now| ScheduleInput {
            failures: &failures,
            ..input(now, &[])
        };
        assert_eq!(
            decide(&at("2026-12-01T01:59:00")),
            Decision::Wait(Wait::NotYetDue)
        );
        assert_eq!(decide(&at("2026-12-01T02:00:00")), TAKE_FULL);
    }

    #[test]
    fn st30_plan_failure_ahead_of_a_rewound_clock_does_not_remove_the_spacing() {
        // 時計が戻る前の失敗が残っていても、戻った後の失敗から 1 時間空ける
        let failures = [jst("2026-11-30T09:00:00"), jst("2026-11-30T03:00:00")];
        let after = ScheduleInput {
            failures: &failures,
            ..input("2026-11-30T03:01:00", &[])
        };
        assert_eq!(decide(&after), Decision::Wait(Wait::RetryLater));
    }

    // ---- 組の名前 ----

    #[test]
    fn st30_plan_set_name_is_utc_stamp_and_kind() {
        let name = SetName::new(jst("2026-11-30T02:00:05"), SetKind::Incremental);
        assert_eq!(name.as_str(), "20261129T170005Z-incr");
        assert_eq!(SetName::parse(name.as_str()), Some(name));
        assert!(SetName::parse("20261129T170005Z-full").is_some());
    }

    #[test]
    fn st30_plan_names_outside_the_sets_folder_are_rejected() {
        for bad in [
            "",
            "..",
            "pre-migrate",
            "../20261129T170005Z-full",
            "..\\pre-migrate",
            "20261129T170005Z-full/..",
            "20261129T170005Z-full\\db",
            "C:\\20261129T170005Z-full",
            "20261129T170005Z-full.part",
            "20261129T170005Z-other",
            "20261329T170005Z-full",
            "20261129T170005-full",
            "2026112AT170005Z-full",
            "20261129T17000５Z-full",
        ] {
            assert_eq!(SetName::parse(bad), None, "{bad:?}");
        }
    }

    // ---- 保持 ----

    /// 消す組の通し番号（小さい順）。
    fn deleted(sets: &[SetInfo], today: &str) -> Vec<u64> {
        let names = sets_to_delete(sets, day(today), &HashSet::new());
        let mut seqs: Vec<u64> = sets
            .iter()
            .filter(|s| names.contains(&s.name))
            .map(|s| s.seq)
            .collect();
        seqs.sort_unstable();
        assert_eq!(seqs.len(), names.len());
        seqs
    }

    // 11/15（日）から毎日。通し番号 1–7 が 11/15 の鎖、8–14 が 11/22 の鎖、15–21 が 11/29 の鎖。

    #[test]
    fn st30_plan_keeps_the_chain_with_the_cutoff_day_in_its_middle() {
        // 下限は 11/25（水）
        let sets = daily("2026-11-15", "2026-12-26");
        assert_eq!(deleted(&sets, "2026-12-25"), (1..=7).collect::<Vec<_>>());
    }

    #[test]
    fn st30_plan_cutoff_on_a_full_day_drops_every_earlier_chain() {
        // 下限は 11/29（日）
        let sets = daily("2026-11-15", "2026-12-30");
        assert_eq!(deleted(&sets, "2026-12-29"), (1..=14).collect::<Vec<_>>());
    }

    #[test]
    fn st30_plan_keeps_the_chain_whose_last_day_is_the_cutoff() {
        // 下限は 11/28（土）
        let sets = daily("2026-11-15", "2026-12-29");
        assert_eq!(deleted(&sets, "2026-12-28"), (1..=7).collect::<Vec<_>>());
    }

    #[test]
    fn st30_plan_deletes_newest_first_so_leftovers_stay_restorable() {
        let sets = daily("2026-11-15", "2026-12-30");
        let names = sets_to_delete(&sets, day("2026-12-29"), &HashSet::new());
        let expected: Vec<SetName> = sets[..14].iter().rev().map(|s| s.name.clone()).collect();
        assert_eq!(names, expected);
    }

    #[test]
    fn st30_plan_cutoff_counts_japan_dates() {
        // 日本時間 11/30 2:00（UTC では 11/29）の 1 組だけの鎖は、下限 11/30 で残る
        let old = set(1, "2026-11-30T02:00:00", SetKind::Full, None);
        let new = set(2, "2026-12-30T02:00:00", SetKind::Full, None);
        assert_eq!(
            deleted(&[old.clone(), new.clone()], "2026-12-30"),
            Vec::<u64>::new()
        );
        assert_eq!(deleted(&[old, new], "2026-12-31"), vec![1]);
    }

    #[test]
    fn st30_plan_keeps_the_only_chain_even_fifty_days_old() {
        let sets = daily("2026-11-15", "2026-11-18");
        assert_eq!(deleted(&sets, "2027-01-06"), Vec::<u64>::new());
    }

    #[test]
    fn st30_plan_keeps_only_the_latest_chain_when_all_are_old() {
        let sets = daily("2026-11-15", "2026-11-25");
        assert_eq!(deleted(&sets, "2027-01-13"), (1..=7).collect::<Vec<_>>());
    }

    #[test]
    fn st30_plan_removes_old_incrementals_whose_full_is_gone() {
        let mut sets = daily("2026-11-15", "2026-11-25");
        sets.remove(0);
        assert_eq!(deleted(&sets, "2027-01-13"), (2..=7).collect::<Vec<_>>());
    }

    #[test]
    fn st30_plan_set_taken_under_a_rewound_clock_is_dated_by_its_predecessor() {
        let first = set(1, "2026-12-20T02:00:00", SetKind::Full, None);
        // 時計が 35 日戻っている間に取った完全
        let rewound = set(2, "2026-11-16T02:00:00", SetKind::Full, None);
        let latest = set(3, "2026-12-22T02:00:00", SetKind::Full, None);
        assert_eq!(
            deleted(&[first, rewound, latest], "2026-12-22"),
            Vec::<u64>::new()
        );
    }

    #[test]
    fn st30_plan_rewound_set_ages_out_with_its_predecessors_date() {
        let first = set(1, "2026-12-20T02:00:00", SetKind::Full, None);
        let rewound = set(2, "2026-11-16T02:00:00", SetKind::Full, None);
        let latest = set(3, "2027-01-20T02:00:00", SetKind::Full, None);
        // 前の組の日付 12/20 は下限 12/21 より前
        assert_eq!(deleted(&[first, rewound, latest], "2027-01-20"), vec![1, 2]);
    }

    // ---- 時計の守り ----

    fn two_sets(previous: &str, latest: &str) -> Vec<SetInfo> {
        let a = set(1, previous, SetKind::Full, None);
        let b = set(2, latest, SetKind::Incremental, Some(&a));
        vec![a, b]
    }

    #[test]
    fn st30_plan_clock_before_the_previous_attempt_skips_retention() {
        assert_eq!(
            retention_skip(
                jst("2026-11-30T01:59:59"),
                Some(jst("2026-11-30T02:00:00")),
                &[]
            ),
            Some(RetentionSkip::ClockBehind)
        );
    }

    #[test]
    fn st30_plan_exactly_two_days_ahead_runs_retention() {
        let previous = jst("2026-11-28T02:00:00");
        assert_eq!(
            retention_skip(previous + TimeDelta::days(2), Some(previous), &[]),
            None
        );
    }

    #[test]
    fn st30_plan_two_days_and_a_minute_ahead_skips_retention() {
        let previous = jst("2026-11-28T02:00:00");
        let round = previous + TimeDelta::days(2) + TimeDelta::minutes(1);
        assert_eq!(
            retention_skip(round, Some(previous), &[]),
            Some(RetentionSkip::ClockAhead)
        );
    }

    #[test]
    fn st30_plan_latest_set_older_than_its_predecessor_skips_retention() {
        let sets = two_sets("2026-11-29T02:00:00", "2026-11-25T02:00:00");
        assert_eq!(
            retention_skip(jst("2026-11-25T02:00:00"), None, &sets),
            Some(RetentionSkip::OrderMismatch)
        );
    }

    #[test]
    fn st30_plan_only_the_last_two_sets_are_compared_for_order() {
        let mut sets = two_sets("2026-11-29T02:00:00", "2026-10-25T02:00:00");
        sets.push(set(3, "2026-11-30T02:00:00", SetKind::Full, None));
        assert_eq!(
            retention_skip(
                jst("2026-12-01T02:00:00"),
                Some(jst("2026-11-30T02:00:00")),
                &sets
            ),
            None
        );
    }

    #[test]
    fn st30_plan_no_previous_attempt_runs_retention() {
        assert_eq!(retention_skip(jst("2026-11-30T02:00:00"), None, &[]), None);
    }

    #[test]
    fn st30_plan_skip_reasons_use_the_closed_words() {
        assert_eq!(RetentionSkip::ClockBehind.as_str(), "clock_behind");
        assert_eq!(RetentionSkip::ClockAhead.as_str(), "clock_ahead");
        assert_eq!(RetentionSkip::OrderMismatch.as_str(), "order_mismatch");
    }

    // ---- 空き ----

    // 余白はドライブの大きさに依らず 20 GiB（CH30。大きさは引数にも取らない）
    #[test]
    fn st30_plan_refuses_below_twenty_gigabytes() {
        assert!(!has_room(24 * GIB, 5 * GIB));
    }

    #[test]
    fn st30_plan_takes_above_twenty_gigabytes() {
        assert!(has_room(26 * GIB, 5 * GIB));
    }

    #[test]
    fn st30_plan_leaving_exactly_the_margin_is_enough() {
        assert!(has_room(25 * GIB, 5 * GIB));
        assert!(!has_room(25 * GIB - 1, 5 * GIB));
    }

    #[test]
    fn st30_plan_estimate_larger_than_free_space_is_refused() {
        assert!(!has_room(GIB, u64::MAX));
    }

    #[test]
    fn st30_plan_full_estimate_is_database_plus_unshared_media() {
        assert_eq!(estimate_bytes(SetKind::Full, 10, 3, Some(100)), 13);
    }

    #[test]
    fn st30_plan_incremental_estimate_doubles_the_previous_one() {
        assert_eq!(estimate_bytes(SetKind::Incremental, 10, 3, Some(4)), 8);
        assert_eq!(estimate_bytes(SetKind::Incremental, 10, 3, None), 10);
    }

    // ---- 置き場（Task 11） ----

    fn probe(
        folder_exists: bool,
        mark: Option<&'static str>,
        expected: Option<&'static str>,
        writable: bool,
    ) -> ChosenProbe<'static> {
        ChosenProbe {
            folder_exists,
            mark,
            expected,
            writable,
        }
    }

    #[test]
    fn st30_plan_no_chosen_place_writes_the_default_one() {
        assert_eq!(
            destination(None),
            Destination {
                place: Place::Default,
                chosen_unavailable: false
            }
        );
    }

    #[test]
    fn st30_plan_chosen_place_is_used_only_when_marked_and_writable() {
        let usable = probe(true, Some("a"), Some("a"), true);
        assert_eq!(
            destination(Some(&usable)),
            Destination {
                place: Place::Chosen,
                chosen_unavailable: false
            }
        );
        for unusable in [
            probe(false, Some("a"), Some("a"), true),
            probe(true, None, Some("a"), true),
            probe(true, Some("b"), Some("a"), true),
            // 設定に印が無ければ、印の無いフォルダとも合ったことにしない
            probe(true, None, None, true),
            probe(true, Some("a"), Some("a"), false),
        ] {
            assert_eq!(
                destination(Some(&unusable)),
                Destination {
                    place: Place::Default,
                    chosen_unavailable: true
                },
                "{unusable:?}"
            );
        }
    }

    #[test]
    fn st30_plan_other_places_count_for_the_day_only_when_unreachable() {
        let chosen = [set(1, "2026-11-30T02:00:00", SetKind::Full, None)];
        let last = Some(jst("2026-11-30T03:00:00"));
        let to = |place, chosen_unavailable| Destination {
            place,
            chosen_unavailable,
        };
        assert!(taken_elsewhere(to(Place::Default, false), &chosen, last).is_empty());
        assert!(taken_elsewhere(to(Place::Chosen, false), &chosen, last).is_empty());
        assert_eq!(
            taken_elsewhere(to(Place::Default, true), &chosen, last),
            [jst("2026-11-30T02:00:00"), jst("2026-11-30T03:00:00")]
        );
        let other = [jst("2026-11-30T03:00:00")];
        let done = ScheduleInput {
            other_taken: &other,
            ..input("2026-11-30T09:00:00", &[])
        };
        assert_eq!(decide(&done), Decision::Wait(Wait::DoneToday));
    }

    #[test]
    fn st30_plan_lost_record_takes_the_latest_set_as_the_previous_attempt() {
        let default = [set(1, "2026-11-28T02:00:00", SetKind::Full, None)];
        let chosen = [
            set(2, "2026-11-29T02:00:00", SetKind::Full, None),
            set(3, "2026-11-30T02:00:00", SetKind::Full, None),
        ];
        let places: [&[SetInfo]; 2] = [&default, &chosen];
        assert_eq!(
            previous_attempt(None, &places, Some(&chosen[1].name)),
            Some(jst("2026-11-29T02:00:00"))
        );
        let recorded = Some(jst("2026-11-27T02:00:00"));
        assert_eq!(previous_attempt(recorded, &places, None), recorded);
    }

    #[test]
    fn st30_plan_only_the_newest_place_keeps_its_old_chain() {
        let old = daily("2026-11-15", "2026-11-18");
        let newer = daily("2026-11-22", "2026-11-25");
        let today = day("2027-01-30");

        let doomed = places_to_delete(&[&old, &newer], today, &[]);

        assert_eq!(doomed[0].len(), 3);
        assert!(doomed[1].is_empty());
        // 読める置き場が 1 つなら、その最新の鎖が残る
        assert!(places_to_delete(&[&old], today, &[])[0].is_empty());
        // 組の無い置き場は数えない
        assert!(places_to_delete(&[&old, &[]], today, &[])[0].is_empty());
    }

    // ---- 時計が先へ進んだ回の後に残す組（Task 13） ----

    fn jump(previous: &str, at: &str, last_seq: u64) -> ClockJump {
        ClockJump {
            at: jst(at),
            previous: jst(previous),
            counting_from: jst(at),
            last_seq: BTreeMap::from([(DEFAULT_MARK.to_owned(), last_seq)]),
        }
    }

    fn counted(jumps: &mut Vec<ClockJump>, previous: &str, round: &str) {
        count_round(jumps, Some(jst(previous)), jst(round), &BTreeMap::new());
    }

    fn counting_days(jumps: &[ClockJump]) -> Vec<NaiveDate> {
        jumps.iter().map(|j| japan_date(j.counting_from)).collect()
    }

    #[test]
    fn st30_ahead_plan_only_a_round_more_than_two_days_ahead_is_recorded() {
        let mut jumps = Vec::new();
        counted(&mut jumps, "2026-12-01T02:00:00", "2026-12-03T02:00:00");
        counted(&mut jumps, "2026-12-03T02:00:00", "2026-12-02T02:00:00");
        assert!(jumps.is_empty(), "{jumps:?}");
        let last_seq = BTreeMap::from([(DEFAULT_MARK.to_owned(), 7)]);
        count_round(
            &mut jumps,
            Some(jst("2026-12-03T02:00:00")),
            jst("2026-12-05T02:01:00"),
            &last_seq,
        );
        assert_eq!(
            jumps,
            [jump("2026-12-03T02:00:00", "2026-12-05T02:01:00", 7)]
        );
    }

    #[test]
    fn st30_ahead_plan_thirtieth_day_is_the_last_one_counted() {
        let mut jumps = vec![jump("2026-11-30T02:00:00", "2026-12-04T02:00:00", 1)];
        counted(&mut jumps, "2027-01-01T02:00:00", "2027-01-02T02:00:00");
        assert_eq!(jumps.len(), 1);
        counted(&mut jumps, "2027-01-02T02:00:00", "2027-01-03T02:00:00");
        assert!(jumps.is_empty(), "{jumps:?}");
    }

    #[test]
    fn st30_ahead_plan_another_jump_counts_as_one_day() {
        let mut jumps = vec![jump("2026-12-01T02:00:00", "2026-12-10T02:00:00", 1)];
        counted(&mut jumps, "2026-12-11T02:00:00", "2027-01-20T02:00:00");
        // 40 日の間を 1 日と数え、残りの 39 日だけ 1 日目を後ろへずらす
        assert_eq!(
            counting_days(&jumps),
            [day("2027-01-18"), day("2027-01-20")]
        );
    }

    #[test]
    fn st30_ahead_plan_ten_jumps_in_a_row_advance_the_count_one_day_each() {
        let mut jumps = vec![jump("2026-12-01T02:00:00", "2026-12-10T02:00:00", 1)];
        let mut at = jst("2026-12-10T02:00:00");
        for _ in 0..10 {
            let next = at + TimeDelta::days(3);
            count_round(&mut jumps, Some(at), next, &BTreeMap::new());
            at = next;
        }
        // 3 日の間を 1 日と数えるので、1 日目は 1 回に 2 日ずつ後ろへずれ、30 日は 1 回につき 1 日だけ進む
        let first = jumps[0].counting_from;
        assert_eq!(first, jst("2026-12-10T02:00:00") + TimeDelta::days(20));
        assert_eq!(jumps.len(), 11);
    }

    #[test]
    fn st30_ahead_plan_recount_counts_a_jump_between_jumps_as_one_day() {
        let a = set(1, "2026-11-01T02:00:00", SetKind::Full, None);
        let b = set(2, "2026-12-11T02:00:00", SetKind::Full, None);
        let c = set(3, "2027-01-20T02:00:00", SetKind::Full, None);
        let sets = [a, b, c];
        let jumps = recount_jumps(&[PlaceSets {
            mark: DEFAULT_MARK,
            sets: &sets,
        }]);
        // b の 1 日目 12-11 は、c への 40 日の間のうち 39 日だけ後ろへずれる
        assert_eq!(
            counting_days(&jumps),
            [day("2027-01-19"), day("2027-01-20")]
        );
    }

    #[test]
    fn st30_ahead_plan_rewind_before_the_first_day_restarts_the_count() {
        let mut jumps = vec![jump("2026-12-01T02:00:00", "2027-01-10T02:00:00", 1)];
        counted(&mut jumps, "2027-01-10T02:00:00", "2026-12-05T02:00:00");
        assert_eq!(counting_days(&jumps), [day("2026-12-05")]);
        // 1 日目より後への戻りは数え直さない
        counted(&mut jumps, "2026-12-09T02:00:00", "2026-12-07T02:00:00");
        assert_eq!(counting_days(&jumps), [day("2026-12-05")]);
        counted(&mut jumps, "2026-12-07T02:00:00", "2026-12-02T02:00:00");
        assert_eq!(counting_days(&jumps), [day("2026-12-02")]);
    }

    #[test]
    fn st30_ahead_plan_counted_out_jumps_stay_during_a_skipped_round() {
        let mut jumps = vec![jump("2026-10-01T02:00:00", "2026-10-05T02:00:00", 1)];
        counted(&mut jumps, "2026-12-10T02:00:00", "2026-12-09T02:00:00");
        assert_eq!(jumps.len(), 1, "戻った回では除かない");
        counted(&mut jumps, "2026-12-09T02:00:00", "2026-12-10T02:00:00");
        assert!(jumps.is_empty(), "{jumps:?}");
    }

    #[test]
    fn st30_ahead_plan_either_of_two_jumps_keeps_its_chains() {
        // 11/1 の鎖（1–7）・11/8 の鎖（8–14）・12/20 の鎖（15–16）・1/20 の鎖（17）
        let mut sets = daily("2026-11-01", "2026-11-15");
        let third = set(15, "2026-12-20T02:00:00", SetKind::Full, None);
        let incr = set(
            16,
            "2026-12-21T02:00:00",
            SetKind::Incremental,
            Some(&third),
        );
        let latest = set(17, "2027-01-20T02:00:00", SetKind::Full, None);
        sets.extend([third, incr, latest]);
        // 1 件目は 11/1 の鎖から残し、2 件目の 1 つ前の回の日には 11/1 と 11/8 の鎖は期間を過ぎている
        let first = jump("2026-11-14T02:00:00", "2026-12-20T02:00:00", 14);
        let second = jump("2026-12-21T02:00:00", "2027-01-20T02:00:00", 16);
        let today = day("2027-01-18");
        let doomed = |jumps: &[ClockJump]| {
            let places = [PlaceSets {
                mark: DEFAULT_MARK,
                sets: &sets,
            }];
            let kept = kept_chains(jumps, &places, today);
            let names = places_to_delete(&[&sets], day("2027-02-20"), &kept).remove(0);
            let mut seqs: Vec<u64> = sets
                .iter()
                .filter(|s| names.contains(&s.name))
                .map(|s| s.seq)
                .collect();
            seqs.sort_unstable();
            seqs
        };
        assert_eq!(doomed(&[]), (1..=16).collect::<Vec<_>>());
        assert_eq!(doomed(std::slice::from_ref(&first)), [15, 16]);
        assert_eq!(
            doomed(std::slice::from_ref(&second)),
            (1..=14).collect::<Vec<_>>()
        );
        assert!(doomed(&[first, second]).is_empty());
    }

    #[test]
    fn st30_ahead_plan_a_kept_set_keeps_its_whole_chain() {
        let sets = daily("2026-11-01", "2026-11-22");
        let kept = HashSet::from([sets[2].name.clone()]);
        let doomed = sets_to_delete(&sets, day("2027-01-20"), &kept);
        let expected: Vec<SetName> = sets[7..14].iter().rev().map(|s| s.name.clone()).collect();
        assert_eq!(doomed, expected);
    }

    #[test]
    fn st30_ahead_plan_unread_place_is_noted_when_it_is_read_again() {
        let sets = daily("2026-11-01", "2026-11-04");
        let mut jumps = vec![jump("2026-11-03T02:00:00", "2026-12-20T02:00:00", 9)];
        let places = [
            PlaceSets {
                mark: DEFAULT_MARK,
                sets: &sets,
            },
            PlaceSets {
                mark: "chosen",
                sets: &sets,
            },
        ];
        note_unread_places(&mut jumps, &places);
        assert_eq!(
            jumps[0].last_seq,
            BTreeMap::from([(DEFAULT_MARK.to_owned(), 9), ("chosen".to_owned(), 3)])
        );
    }

    #[test]
    fn st30_ahead_plan_recount_reads_the_set_times_of_each_place() {
        let first = set(1, "2026-11-01T02:00:00", SetKind::Full, None);
        let jumped = set(2, "2026-12-11T02:00:00", SetKind::Full, None);
        // 時計が直った組: 進んだ回の 1 日目を数え直す
        let recovered = set(3, "2026-11-02T02:00:00", SetKind::Full, None);
        let sets = [recovered, first, jumped];
        let other = daily("2026-11-01", "2026-11-04");
        let jumps = recount_jumps(&[
            PlaceSets {
                mark: DEFAULT_MARK,
                sets: &sets,
            },
            PlaceSets {
                mark: "chosen",
                sets: &other,
            },
        ]);
        let mut expected = jump("2026-11-01T02:00:00", "2026-12-11T02:00:00", 1);
        expected.counting_from = jst("2026-11-02T02:00:00");
        assert_eq!(jumps, [expected]);
    }
}
