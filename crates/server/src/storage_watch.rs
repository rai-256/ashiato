// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 原本とバックアップの置き場のドライブの空きを 1 日 1 回測って残し、減り方・しきい値・レベルを決める（CH30 D7（仮）・D8（仮））。
//!
//! 見込みとレベルを決める [`forecast`] は純粋な関数（壁時計も置き場も読まない）。
//! 空きの記録（`<状態の置き場>\storage\free-history.json`。開発版は `free-history-dev.json`）の読み書きと、
//! 起動時と 1 日 1 回測る監視は、バックアップの予定と同じ差し込んだ時計で動く。
//! 記録にもログにも、記録の値・ファイルの名前・内容ハッシュ・置き場のフォルダの場所は書かない（ドライブの名前だけ）。

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ashiato_build_stamp::Channel;
use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{DateTime, Days, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sysinfo::{DiskRefreshKind, Disks};

use crate::backup::plan::{japan_date, GIB, MARGIN_BYTES};
use crate::backup::run::{BackupConfig, DriveSpace, NextSetParts};
use crate::media::FREE_FLOOR;
use crate::purge_compaction::{Clock, POLL};
use crate::{authorize, internal_at, App};

/// 空きの記録に残す日数（今日を含む。D7（仮））。
pub const KEEP_DAYS: u64 = 60;
/// 減り方を決めるのに見る日数（30 日前かそれより古い日の行。D8（仮））。
pub const WINDOW_DAYS: u64 = 30;
/// しきい値までの残り日数がこれ以下なら `soon`（D8（仮））。
pub const SOON_DAYS: f64 = 30.0;
/// しきい値から上の空きがこれ以下なら `soon`（D8（仮））。
pub const SOON_MARGIN_BYTES: u64 = 10 * GIB;
/// 年あたりの増え方と並べる目安（年 100 GB。表示だけ）。
pub const YEARLY_GUIDE_BYTES: u64 = 100 * GIB;
/// 空きの記録を読む上限（これを超えたら壊れているとみなして空から始める）。
const MAX_HISTORY_BYTES: u64 = 4 * 1024 * 1024;
/// 次に取る組の見込みのうち置き場を歩いて読む部分を使い回す間（code.md R21）。
/// バックアップは 1 日 1 回なので、見込みが 10 分遅れてもレベルの決め方は変わらない。
pub const ESTIMATE_REUSE: std::time::Duration = std::time::Duration::from_secs(10 * 60);

// ---------------------------------------------------------------------------
// 空きの記録（D7（仮））
// ---------------------------------------------------------------------------

/// 1 日の空きの記録 1 行。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayRow {
    /// 測った日（日本時間）。
    pub day: NaiveDate,
    /// 測った時刻。
    pub at: DateTime<Utc>,
    pub total: u64,
    pub free: u64,
}

/// 空きの記録のファイルの中身。ドライブの名前ごとに、日の昇順の行。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    pub drives: BTreeMap<String, Vec<DayRow>>,
}

/// `drive` に `row` を足す。同じ日の行は後の値に置き換え、直近 60 日（今日を含む）の外の行は落とす。
/// 最後の行より前の日の値（時計が過去へ戻った）は足さずに `false` を返す。記録の行は消さない
/// （バックアップの `clock_skip` と同じ扱い。code.md R4）。
pub fn record(history: &mut History, drive: &str, row: DayRow) -> bool {
    let rows = history.drives.entry(drive.to_owned()).or_default();
    if rows.last().is_some_and(|last| row.day < last.day) {
        return false;
    }
    rows.retain(|r| r.day != row.day);
    rows.push(row);
    rows.sort_by_key(|r| r.day);
    // 刈り込みは全部のドライブに効かせる。監視から外れたドライブ（置き場を移した前のドライブ）の行も残り続けない
    // （空になったドライブは記録から消す。code.md R34）
    let oldest = row.day.checked_sub_days(Days::new(KEEP_DAYS - 1));
    for rows in history.drives.values_mut() {
        rows.retain(|r| oldest.is_none_or(|oldest| r.day >= oldest));
    }
    history.drives.retain(|_, rows| !rows.is_empty());
    true
}

/// 空きの記録を読む。無い・読めない・大きすぎる・JSON でないときは空（S-01 を止めない）。
pub fn read_history(file: &Path) -> History {
    let read = || -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        fs::File::open(file)?
            .take(MAX_HISTORY_BYTES + 1)
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    match read() {
        Ok(bytes) if bytes.len() as u64 <= MAX_HISTORY_BYTES => serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| {
                tracing::warn!(
                    kind = "storage_history_unreadable",
                    "空きの記録を読めないので空から始める"
                );
                History::default()
            }),
        Ok(_) => {
            tracing::warn!(
                kind = "storage_history_unreadable",
                "空きの記録を読めないので空から始める"
            );
            History::default()
        }
        // まだ無いのは普通（初回）
        Err(e) if e.kind() == io::ErrorKind::NotFound => History::default(),
        Err(_) => {
            tracing::warn!(
                kind = "storage_history_unreadable",
                "空きの記録を読めないので空から始める"
            );
            History::default()
        }
    }
}

/// 空きの記録を書く。一時の名前に書いてから入れ替える（バックアップの状態と同じ）。
pub fn write_history(file: &Path, history: &History) -> io::Result<()> {
    write_json(file, history)
}

/// 状態の置き場の小さいファイルを、持ち主だけが読める形で入れ替える。
pub(crate) fn write_json(file: &Path, value: &impl Serialize) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let next = file.with_extension("json.tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut target = options.open(&next)?;
    target.write_all(&serde_json::to_vec(value).map_err(io::Error::from)?)?;
    target.sync_all()?;
    drop(target);
    fs::rename(next, file)
}

/// 空きの記録のファイル。状態の置き場（`backups` の 1 つ上）の `storage` の下。
pub fn history_file(config: &BackupConfig) -> Option<PathBuf> {
    Some(history_file_in(config.state_dir.parent()?, config.channel))
}

/// 空きの記録のファイルを、設定の鍵から状態の置き場だけを読んで決める。バックアップのほかの設定の誤り
/// （`ASHIATO_BACKUP_DIR` が相対など）では決まらなくならない（原本のドライブの監視を止めない。code.md R30）。
pub fn history_file_for(
    channel: Channel,
    values: &std::collections::BTreeMap<String, String>,
) -> anyhow::Result<PathBuf> {
    Ok(history_file_in(
        &crate::backup::run::state_root(values)?,
        channel,
    ))
}

fn history_file_in(root: &Path, channel: Channel) -> PathBuf {
    let name = match channel {
        Channel::Official => "free-history.json",
        Channel::Dev => "free-history-dev.json",
    };
    root.join("storage").join(name)
}

// ---------------------------------------------------------------------------
// 見込みとレベル（D8（仮）。純粋な関数）
// ---------------------------------------------------------------------------

/// 監視するドライブ 1 つと、その記録。
#[derive(Debug, Clone)]
pub struct WatchedDrive {
    pub name: String,
    pub total: u64,
    /// 今の空き。
    pub free: u64,
    /// 原本の置き場が載っている。
    pub original: bool,
    /// バックアップの組の置き場が載っている。
    pub backup: bool,
    /// このドライブの空きの記録（今日の行は無くてよい。今日の空きは `free`）。
    pub rows: Vec<DayRow>,
}

/// 見込みの入力。
#[derive(Debug, Clone)]
pub struct Inputs<'a> {
    /// 今日（日本時間）。
    pub today: NaiveDate,
    pub drives: &'a [WatchedDrive],
    /// 次に取る組の見込みの大きさ（`plan.rs` の見込みの関数の値）。
    pub next_backup_bytes: u64,
    /// 直近 30 日に撮って直近 30 日に D-02 に置いた原本の大きさの合計（減り方の見積もりに使う）。
    pub received_30d_bytes: u64,
    /// 原本の受け取りを空き不足で断っている（`StorageLow`。大きい本文を断った後も含む）。
    pub refusing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Original,
    Backup,
}

/// しきい値までの残り。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "state", content = "days", rename_all = "snake_case")]
pub enum Remaining {
    /// 減っていない（残り日数は出ない）。
    NotDecreasing,
    /// もう割っている。
    Passed,
    /// あと何日（切り捨て）。
    Days(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ThresholdReport {
    pub role: Role,
    pub threshold_bytes: u64,
    pub remaining: Remaining,
    /// しきい値を割っている。
    pub below: bool,
}

/// 減り方。
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rate {
    /// 1 日あたりのバイト。0 以下なら減っていない。
    pub bytes_per_day: f64,
    /// 30 日分の記録が無く、置いた原本の量から見積もった。
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DriveReport {
    pub name: String,
    pub total: u64,
    pub free: u64,
    pub thresholds: Vec<ThresholdReport>,
    pub rate: Rate,
    /// 年あたりの増え方（減っていなければ 0）。
    pub yearly_bytes: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Ok,
    Soon,
    BackupStopped,
    Refusing,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Forecast {
    pub drives: Vec<DriveReport>,
    /// 年あたりの増え方と並べる目安。
    pub yearly_guide_bytes: u64,
    pub level: Level,
}

#[allow(clippy::cast_precision_loss)]
fn f(bytes: u64) -> f64 {
    bytes as f64
}

/// 減り方（D8（仮））。30 日前かそれより古い日の行のうち最も新しいものと今の空きの差を、日の差で割る。
/// 無ければ、直近 30 日に置いた原本の量を 30 で割った値で見積もる（原本と同じドライブにバックアップがあれば 2 倍）。
fn rate_of(input: &Inputs<'_>, drive: &WatchedDrive) -> Rate {
    let window = input.today.checked_sub_days(Days::new(WINDOW_DAYS));
    let base = window.and_then(|window| {
        drive
            .rows
            .iter()
            .filter(|r| r.day <= window)
            .max_by_key(|r| r.day)
    });
    if let Some(base) = base {
        let days = (input.today - base.day).num_days().max(1);
        #[allow(clippy::cast_precision_loss)]
        let days = days as f64;
        return Rate {
            bytes_per_day: (f(base.free) - f(drive.free)) / days,
            estimated: false,
        };
    }
    let per_day = f(input.received_30d_bytes) / f(WINDOW_DAYS);
    let factor = if drive.original && drive.backup {
        2.0
    } else {
        1.0
    };
    Rate {
        bytes_per_day: per_day * factor,
        estimated: true,
    }
}

fn threshold_report(role: Role, threshold: u64, free: u64, rate: Rate) -> (ThresholdReport, bool) {
    let below = free < threshold;
    let above = f(free.saturating_sub(threshold));
    let decreasing = rate.bytes_per_day > 0.0;
    let remaining = if below {
        Remaining::Passed
    } else if !decreasing {
        Remaining::NotDecreasing
    } else {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Remaining::Days((above / rate.bytes_per_day).floor() as u64)
    };
    // soon: 30 日以下、または、しきい値から上 10 GiB 以下
    let soon = !below
        && ((decreasing && above <= SOON_DAYS * rate.bytes_per_day)
            || free.saturating_sub(threshold) <= SOON_MARGIN_BYTES);
    (
        ThresholdReport {
            role,
            threshold_bytes: threshold,
            remaining,
            below,
        },
        soon,
    )
}

/// ドライブごとのしきい値・残り日数・減り方・年あたりの増え方と、全体のレベルを決める。
pub fn forecast(input: &Inputs<'_>) -> Forecast {
    let backup_threshold = MARGIN_BYTES.saturating_add(input.next_backup_bytes);
    let mut level = Level::Ok;
    let mut refusing = input.refusing;
    let mut backup_stopped = false;
    let mut soon = false;
    let mut drives = Vec::with_capacity(input.drives.len());
    for drive in input.drives {
        let rate = rate_of(input, drive);
        let mut thresholds = Vec::new();
        if drive.original {
            let (report, near) = threshold_report(Role::Original, FREE_FLOOR, drive.free, rate);
            refusing |= report.below;
            soon |= near;
            thresholds.push(report);
        }
        if drive.backup {
            let (report, near) = threshold_report(Role::Backup, backup_threshold, drive.free, rate);
            backup_stopped |= report.below;
            soon |= near;
            thresholds.push(report);
        }
        drives.push(DriveReport {
            name: drive.name.clone(),
            total: drive.total,
            free: drive.free,
            thresholds,
            rate,
            yearly_bytes: rate.bytes_per_day.max(0.0) * 365.0,
        });
    }
    if soon {
        level = Level::Soon;
    }
    if backup_stopped {
        level = Level::BackupStopped;
    }
    if refusing {
        level = Level::Refusing;
    }
    Forecast {
        drives,
        yearly_guide_bytes: YEARLY_GUIDE_BYTES,
        level,
    }
}

// ---------------------------------------------------------------------------
// 測る監視（起動時と 1 日 1 回）
// ---------------------------------------------------------------------------

/// 場所の載るドライブの名前と大きさ・空きを測る。測れなければ `None`。
pub type DriveProbe = Arc<dyn Fn(&Path) -> Option<(String, DriveSpace)> + Send + Sync>;

/// マウントの場所をドライブの名前にする（Windows の `C:\` は `C:`。根の `/` はそのまま）。
pub fn drive_name(mount: &Path) -> String {
    let text = mount.to_string_lossy();
    let trimmed = text.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        "/".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// 実際のドライブを測る。場所を含むマウントのうち、いちばん深いもの。
pub fn measure_named(path: &Path) -> Option<(String, DriveSpace)> {
    // unix はリンクの先のドライブで数える（Windows の canonicalize は `\\?\` の形になり比べられない）
    #[cfg(unix)]
    let path = &fs::canonicalize(path).ok()?;
    let disks = Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage());
    disks
        .list()
        .iter()
        .filter(|disk| path.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().components().count())
        .map(|disk| {
            (
                drive_name(disk.mount_point()),
                DriveSpace {
                    total: disk.total_space(),
                    free: disk.available_space(),
                },
            )
        })
}

/// 配る組み立てで使う測り方。試験の組み立てだけが `ASHIATO_SERVER_TEST_FREE_BYTES` を読み、
/// ドライブ 1 つ（`test`）の空きとみなす。
pub fn default_probe() -> DriveProbe {
    #[cfg(ashiato_test_build)]
    if let Some(free) = std::env::var("ASHIATO_SERVER_TEST_FREE_BYTES")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        return Arc::new(move |_| Some(("test".to_owned(), DriveSpace { total: free, free })));
    }
    Arc::new(measure_named)
}

/// 監視の設定。
#[derive(Clone)]
pub struct WatchConfig {
    /// 原本の置き場。
    pub original_dir: Option<PathBuf>,
    /// バックアップの組の置き場（見直しのたびに読む。切っていれば空）。
    pub backup_dirs: Arc<dyn Fn() -> Vec<PathBuf> + Send + Sync>,
    pub history_file: PathBuf,
    pub probe: DriveProbe,
    /// DB の大きさから、次に取る組の見込みの大きさを出す（バックアップ本体と同じ見込みの関数。code.md R1・R8）。
    /// バックアップを切っていれば DB の大きさのまま（バックアップのドライブが無いので使われない）。
    pub next_backup: Arc<dyn Fn(u64) -> u64 + Send + Sync>,
}

impl std::fmt::Debug for WatchConfig {
    /// 置き場の場所は出さない。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WatchConfig")
    }
}

/// 測れたドライブ 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measured {
    pub name: String,
    pub space: DriveSpace,
    pub original: bool,
    pub backup: bool,
}

/// 監視するドライブを測る。同じドライブは 1 つにまとめる。測れない置き場は飛ばす。
pub fn measure_drives(config: &WatchConfig) -> Vec<Measured> {
    let mut found: BTreeMap<String, Measured> = BTreeMap::new();
    let originals = config.original_dir.iter().cloned().map(|d| (d, true));
    let backups = (config.backup_dirs)().into_iter().map(|d| (d, false));
    for (dir, original) in originals.chain(backups) {
        let Some((name, space)) = (config.probe)(&dir) else {
            continue;
        };
        let entry = found.entry(name.clone()).or_insert(Measured {
            name,
            space,
            original: false,
            backup: false,
        });
        if original {
            entry.original = true;
        } else {
            entry.backup = true;
        }
    }
    found.into_values().collect()
}

/// 測って記録に足して書く。測れたドライブが無ければ何も書かずに `Ok(false)`（まだ測れていない）。
pub fn measure_and_record(config: &WatchConfig, now: DateTime<Utc>) -> io::Result<bool> {
    let measured = measure_drives(config);
    if measured.is_empty() {
        return Ok(false);
    }
    let day = japan_date(now);
    let mut history = read_history(&config.history_file);
    let mut added = false;
    for drive in &measured {
        added |= record(
            &mut history,
            &drive.name,
            DayRow {
                day,
                at: now,
                total: drive.space.total,
                free: drive.space.free,
            },
        );
    }
    // 時計が戻って 1 行も足さなかった日は書かない（測れてはいるので、その日は測り直さない）
    if added {
        write_history(&config.history_file, &history)?;
    }
    Ok(true)
}

/// 見直し 1 回。日本時間の今日をまだ測っていなければ測る。
/// 測れるドライブがまだ無ければ（置き場がまだ作られていないなど）、その日は次の見直し（60 秒後）で測り直す（code.md R14）。
pub(crate) async fn review(
    config: &WatchConfig,
    clock: &Clock,
    last_measured: &mut Option<NaiveDate>,
) {
    let now = clock();
    let today = japan_date(now);
    if *last_measured == Some(today) {
        return;
    }
    let config = config.clone();
    let wrote = tokio::task::spawn_blocking(move || measure_and_record(&config, now)).await;
    match wrote {
        Ok(Ok(false)) => return,
        Ok(Ok(true)) => {}
        _ => tracing::warn!(
            kind = "storage_history_unwritten",
            "空きの記録を書けなかった（次の日に測り直す）"
        ),
    }
    *last_measured = Some(today);
}

/// 起動時と 1 日 1 回測る仕事を起こす。バックアップの予定の見直しと同じ 60 秒ごとに日が変わったかを見る。
pub fn spawn(config: WatchConfig, clock: Clock) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut last = None;
        loop {
            review(&config, &clock, &mut last).await;
            tokio::time::sleep(POLL).await;
        }
    })
}

/// 設定から監視の設定を組む。バックアップの設定を読めなければ（状態の置き場が決まらず）`None`（測らない）。
/// `backup_off`（`ASHIATO_BACKUP=off`）ならバックアップのドライブを外す。
/// バックアップのドライブは、いま組を書く置き場（選んだ置き場が読めればそこ、でなければ既定の置き場）の 1 つだけ（code.md R10）。
pub fn config(
    original_dir: Option<PathBuf>,
    backup: Option<&BackupConfig>,
    backup_off: bool,
) -> Option<WatchConfig> {
    let Some(history_file) = backup.and_then(history_file) else {
        tracing::warn!(
            kind = "storage_watch_disabled",
            "状態の置き場が決まらないので空きを測らない"
        );
        return None;
    };
    Some(config_at(original_dir, history_file, backup, backup_off))
}

/// 起動の組み立て（`run_inner`）。記録の置き場は状態の置き場だけで決め、バックアップの設定を読めなくても
/// 原本のドライブは測る（code.md R30）。状態の置き場が決まらなければ測らない。
pub fn from_settings(
    channel: Channel,
    settings: &std::collections::BTreeMap<String, String>,
    original_dir: Option<PathBuf>,
    backup: &anyhow::Result<BackupConfig>,
) -> Option<WatchConfig> {
    let history_file = match history_file_for(channel, settings) {
        Ok(file) => file,
        // 誤りの本文は出さない（場所を含み得る。状態の置き場が無いか、絶対の場所でないかのどちらか）
        Err(_) => {
            tracing::warn!(
                kind = "storage_watch_disabled",
                "状態の置き場（ASHIATO_STATE_DIR など）が決まらないか絶対の場所でないので空きを測らない"
            );
            return None;
        }
    };
    // 誤りの本文は接続先を含み得るので出さない（`backup::start` と同じ）
    if backup.is_err() {
        tracing::warn!(
            kind = "storage_watch_partial",
            "バックアップの設定を読めないので、バックアップの置き場の空きは測らない（原本の置き場は測る）"
        );
    }
    Some(config_at(
        original_dir,
        history_file,
        backup.as_ref().ok(),
        settings.get("ASHIATO_BACKUP").is_some_and(|v| v == "off"),
    ))
}

/// 空きの記録のファイルを決めてから組む。`backup` が無い（設定を読めない・切っている）ときは原本のドライブだけを測る（code.md R30）。
pub fn config_at(
    original_dir: Option<PathBuf>,
    history_file: PathBuf,
    backup: Option<&BackupConfig>,
    backup_off: bool,
) -> WatchConfig {
    type Dirs = Arc<dyn Fn() -> Vec<PathBuf> + Send + Sync>;
    type Estimate = Arc<dyn Fn(u64) -> u64 + Send + Sync>;
    let (backup_dirs, next_backup): (Dirs, Estimate) = match backup {
        Some(config) if !backup_off => {
            let (dirs, estimate) = (config.clone(), config.clone());
            // 置き場を歩いて読む部分は、同じ置き場なら ESTIMATE_REUSE の間使い回す。携帯は生存信号のたびにこの口を読むので、
            // 読むたびに原本の置き場の全部のファイルを数えない（code.md R21）
            let reused: std::sync::Mutex<Option<(std::time::Instant, PathBuf, NextSetParts)>> =
                std::sync::Mutex::default();
            (
                Arc::new(move || vec![dirs.current_place().dir]),
                Arc::new(move |db| {
                    let at = estimate.current_place();
                    let mut slot = reused
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let parts = match slot.as_ref() {
                        Some((when, dir, parts))
                            if *dir == at.dir && when.elapsed() < ESTIMATE_REUSE =>
                        {
                            *parts
                        }
                        _ => {
                            let parts = NextSetParts::measure(&estimate, &at);
                            *slot = Some((std::time::Instant::now(), at.dir.clone(), parts));
                            parts
                        }
                    };
                    parts.estimate(db)
                }),
            )
        }
        _ => (Arc::new(Vec::new), Arc::new(|db| db)),
    };
    WatchConfig {
        original_dir,
        backup_dirs,
        history_file,
        probe: default_probe(),
        next_backup,
    }
}

// ---------------------------------------------------------------------------
// 読み出し（`GET /media/storage`。D11（仮））
// ---------------------------------------------------------------------------

/// `?user_id=<uuid>`。
#[derive(Debug, Deserialize)]
pub struct StorageQuery {
    user_id: Option<uuid::Uuid>,
}

/// しきい値 1 つ（`original` は断る下限・`backup` はバックアップが止まる下限）。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct LineView {
    pub kind: String,
    pub bytes: u64,
    /// そこまでの残り日数（減っていなければ `null`。もう割っていれば 0。まだ割っていなければ 1 以上）
    pub days_left: Option<u64>,
}

/// 監視するドライブ 1 つ。**名前だけ**を載せる（置き場のフォルダの場所は載せない）。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct DriveView {
    pub name: String,
    /// `original` / `backup`
    pub roles: Vec<String>,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub lines: Vec<LineView>,
    /// 1 日あたりの減り方（バイト。0 以下は減っていない）
    pub daily_bytes: f64,
    /// 30 日分の記録が無く、置いた原本の量から見積もった
    pub estimated: bool,
    /// 年あたりの増え方（バイト）
    pub yearly_bytes: f64,
}

/// 原本の受け取りを空き不足で断っている状態（実行中だけ持つ）。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct RefusingView {
    pub since: DateTime<Utc>,
    /// `since` から断った回数（受け取り済みかの問い合わせも数える。原本の本数ではない）
    pub count: u64,
}

/// 1 GiB を超えて送れない動画 1 本。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct TooLargeVideo {
    pub captured_at: Option<DateTime<Utc>>,
    pub size_bytes: Option<i64>,
    pub duration_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct TooLargeVideos {
    pub count: usize,
    /// 画面のログインだけに返す（収集アプリの資格情報では空）
    pub items: Vec<TooLargeVideo>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct MediaStorage {
    pub drives: Vec<DriveView>,
    pub yearly_guide_bytes: u64,
    pub level: Level,
    /// 断っていなければ `null`
    pub refusing: Option<RefusingView>,
    pub too_large_videos: TooLargeVideos,
    /// 画面のログインだけに返す（収集アプリの資格情報では空）
    pub sources: Vec<crate::media_summary::MediaSourceSummary>,
}

fn drive_view(report: &DriveReport, watched: &WatchedDrive) -> DriveView {
    let mut roles = Vec::new();
    if watched.original {
        roles.push("original".to_owned());
    }
    if watched.backup {
        roles.push("backup".to_owned());
    }
    DriveView {
        name: report.name.clone(),
        roles,
        total_bytes: report.total,
        free_bytes: report.free,
        lines: report
            .thresholds
            .iter()
            .map(|t| LineView {
                kind: match t.role {
                    Role::Original => "original",
                    Role::Backup => "backup",
                }
                .to_owned(),
                bytes: t.threshold_bytes,
                days_left: match t.remaining {
                    Remaining::NotDecreasing => None,
                    Remaining::Passed => Some(0),
                    // 0 は「もう割っている」だけに使う（1 日未満で割る見込みは 1。code.md R11）
                    Remaining::Days(days) => Some(days.max(1)),
                },
            })
            .collect(),
        daily_bytes: report.rate.bytes_per_day,
        estimated: report.rate.estimated,
        yearly_bytes: report.yearly_bytes,
    }
}

/// いま測ったドライブと、記録の行を合わせる。
fn watched_drives(config: &WatchConfig) -> Vec<WatchedDrive> {
    let history = read_history(&config.history_file);
    measure_drives(config)
        .into_iter()
        .map(|m| WatchedDrive {
            rows: history.drives.get(&m.name).cloned().unwrap_or_default(),
            name: m.name,
            total: m.space.total,
            free: m.space.free,
            original: m.original,
            backup: m.backup,
        })
        .collect()
}

/// 理由「大きすぎた」の `c01-video` の欠けのうち、まだ原本が届いていないもの。撮影日時・大きさ・長さは記録から引く。
async fn too_large_videos(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
) -> Result<TooLargeVideos, sqlx::Error> {
    type Row = (Option<DateTime<Utc>>, Option<i64>, Option<i64>);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT e.event_time,
                CASE WHEN e.payload->>'size_bytes' ~ '^[0-9]{1,15}$'
                     THEN (e.payload->>'size_bytes')::bigint END,
                CASE WHEN e.payload->>'duration_ms' ~ '^[0-9]{1,15}$'
                     THEN (e.payload->>'duration_ms')::bigint END
           FROM (SELECT DISTINCT m.sha256 FROM core.media_missing m
                  WHERE m.user_id = $1 AND m.reason = 'too_large'
                    AND m.logical_source = 'c01-video'
                    AND NOT EXISTS (SELECT 1 FROM core.media_original o
                                     WHERE o.user_id = m.user_id AND o.sha256 = m.sha256)
                    -- 欠けの報告が、止めた時間の記録より先に届いた分（issue #612）
                    AND NOT EXISTS (SELECT 1 FROM core.pause_skipped_original p
                                     WHERE p.user_id = m.user_id AND p.sha256 = m.sha256
                                       AND NOT EXISTS (SELECT 1 FROM core.event x
                                                        WHERE x.user_id = p.user_id AND x.external_id = p.sha256
                                                          AND x.logical_source = 'c01-video'
                                                          AND x.deleted_at IS NULL))) m
           LEFT JOIN LATERAL (
                SELECT x.event_time, x.payload FROM core.event x
                 WHERE x.user_id = $1 AND x.deleted_at IS NULL AND x.payload->>'kind' = 'media'
                   AND x.logical_source = 'c01-video' AND x.payload->>'sha256' = m.sha256
                 ORDER BY x.event_time LIMIT 1) e ON true
          ORDER BY e.event_time NULLS LAST, m.sha256",
    )
    .bind(user)
    .fetch_all(pool)
    .await?;
    let items: Vec<TooLargeVideo> = rows
        .into_iter()
        .map(|(captured_at, size_bytes, duration_ms)| TooLargeVideo {
            captured_at,
            size_bytes,
            duration_ms,
        })
        .collect();
    Ok(TooLargeVideos {
        count: items.len(),
        items,
    })
}

/// DB の大きさと、直近 30 日に撮って直近 30 日に置いた原本の量。
/// 撮影日時が 30 日より前の原本（過去ぶんの一度きりの流し込み・溜まっていた送り待ち）は、これからの減り方ではないので数えない（code.md R12）。
/// 撮影日時を見る記録は、消していない・原本を持つソースのものだけ（消した記録や別のソースの同じハッシュで数えない。code.md R22）。
/// 呼び手の `user` で絞る。ドライブは全員で共有するが、本体の利用者は本人 1 人なので本番では全件と同じになる。
/// 絞らないと、DB を共有して並べて走る試験がほかの試験の原本を数えて見込みが揺れる（code.md R34。task-5 F1）。
async fn forecast_inputs(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
) -> Result<(u64, u64), sqlx::Error> {
    let received: i64 = sqlx::query_scalar(
        "SELECT coalesce(sum(o.size_bytes), 0)::bigint FROM core.media_original o
          WHERE o.user_id = $1 AND o.received_at > $2
            AND EXISTS (SELECT 1 FROM core.event e
                         WHERE e.user_id = o.user_id AND e.event_time > $2
                           AND e.deleted_at IS NULL AND e.logical_source = ANY($3)
                           AND e.payload->>'kind' = 'media' AND e.payload->>'sha256' = o.sha256)",
    )
    .bind(user)
    .bind(now - chrono::TimeDelta::days(i64::try_from(WINDOW_DAYS).unwrap_or(30)))
    .bind(crate::media::ORIGINAL_SOURCES.to_vec())
    .fetch_one(pool)
    .await?;
    let database: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
        .fetch_one(pool)
        .await?;
    Ok((
        u64::try_from(database).unwrap_or(0),
        u64::try_from(received).unwrap_or(0),
    ))
}

/// 監視するドライブごとの空き・見込み・レベルと、送れない大きい動画と、ソースごとの量を返す。
#[utoipa::path(get, path = "/media/storage",
    params(("user_id" = uuid::Uuid, Query, description = "利用者")),
    responses((status = 200, body = MediaStorage), (status = 400), (status = 401), (status = 403)))]
pub async fn storage_get(
    State(app): State<App>,
    Query(q): Query<StorageQuery>,
    headers: HeaderMap,
) -> Result<Json<MediaStorage>, (StatusCode, String)> {
    // 収集アプリの資格情報（携帯と PC が持つ 1 つの値）には、送れない動画の撮影日時・大きさ・長さの一覧と
    // ソースごとの量を返さない。携帯が読むのはレベル・空き・残り日数・件数だけ（D18（仮）。code.md R7）
    let screen = matches!(
        authorize(&app, &headers).await?,
        crate::web_session::Caller::WebSession
    );
    let user = q
        .user_id
        .ok_or((StatusCode::BAD_REQUEST, "user_id is required".to_string()))?;
    let now = app.now();
    let (database_bytes, received_30d_bytes) = forecast_inputs(&app.pool, user, now)
        .await
        .map_err(|e| internal_at("media_storage.inputs", e))?;
    let (drives, next_backup_bytes) = match app.storage_watch.clone() {
        Some(config) => tokio::task::spawn_blocking(move || {
            (
                watched_drives(&config),
                (config.next_backup)(database_bytes),
            )
        })
        .await
        .map_err(|_| {
            tracing::error!(kind = "media_storage_measure", "空きを測る仕事が落ちた");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal error".to_string(),
            )
        })?,
        None => (Vec::new(), database_bytes),
    };
    let low = app.media_storage_low();
    let forecast = forecast(&Inputs {
        today: japan_date(now),
        drives: &drives,
        next_backup_bytes,
        received_30d_bytes,
        refusing: low.since.is_some(),
    });
    let mut too_large = too_large_videos(&app.pool, user)
        .await
        .map_err(|e| internal_at("media_storage.too_large", e))?;
    let sources = if screen {
        crate::media_summary::source_summaries(&app, user).await?
    } else {
        too_large.items.clear();
        Vec::new()
    };
    Ok(Json(MediaStorage {
        drives: forecast
            .drives
            .iter()
            .zip(&drives)
            .map(|(report, watched)| drive_view(report, watched))
            .collect(),
        yearly_guide_bytes: forecast.yearly_guide_bytes,
        level: forecast.level,
        refusing: low.since.map(|since| RefusingView {
            since,
            count: low.refused,
        }),
        too_large_videos: too_large,
        sources,
    }))
}
