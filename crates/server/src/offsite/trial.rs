// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 戻せるかの試し（#610 / FR-71）。拠点外の最新の完全の写しを一時の場所へ取り出し、開いて件数を数え、消す。
//!
//! **本番のデータに書かない**ための形:
//! - 書くのは状態の置き場の `offsite/restore-trial`（と、結果の `offsite/restore-trial.json`）だけ
//! - 取り出した DB は待ち受けの無い 1 人用の形（`postgres --single`）で開く。ポートも役割も合言葉も使わない
//! - 写しに入っている DB の設定は読ませず、決めた設定に置き換える（本番のログや置き場を指す値が混じるため）
//! - 取り出した木にリンクがあれば開かない
//!
//! **打たれた鍵**は restic の環境変数へだけ渡す。状態・ログ・応答・引数・ファイルに書かない。サーバが持つ鍵は使わない
//! （紙の鍵で戻せるかを見るため）。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, FixedOffset, Months, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use super::key::OffsiteKey;
use super::restic::{self, Restic, ResticError, ResticFailure};
use crate::backup::now::{accepts_json_content_type, error};
use crate::backup::plan::{has_room, SetKind, MARGIN_BYTES};
use crate::backup::run::{BackupConfig, SetManifest, DB_SUBDIR, SET_MANIFEST};
use crate::backup::SenderSlot;
use crate::purge_compaction::Clock;

/// 前に戻せてから、次に促すまで（NFR-10）。
const INTERVAL: Months = Months::new(6);
/// 前に戻せた時刻がこれより先なら、時計が狂っていた回とみなして数えない（何年も促さなくなるのを防ぐ）。
const CLOCK_SLACK: TimeDelta = TimeDelta::days(1);
/// 取り出している間に空きを測り直す間。
const SPACE_POLL: Duration = Duration::from_secs(5);
/// 消せなかったときに試し直す回数と間（Windows は、終わった直後の子がファイルを握っていることがある）。
const REMOVE_TRIES: u32 = 25;
const REMOVE_WAIT: Duration = Duration::from_millis(200);
/// 起動の後の片付けで消せなかったとき、次に試すまでの間。
const CLEAN_RETRY: Duration = Duration::from_secs(2);

/// 一時の場所で開くときの DB の設定。写しに入っていた設定は使わない。
const TRIAL_CONF: &str = "# 戻せるかの試しのための設定。写しに入っていた設定は使わない\n\
listen_addresses = ''\n\
logging_collector = off\n\
archive_mode = off\n\
shared_preload_libraries = ''\n\
fsync = off\n";

/// 戻せなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TrialFailureReason {
    /// 打った鍵で保管庫が開かない。
    KeyMismatch,
    /// 保管している機器に届かない。
    Unreachable,
    /// 保管している機器がサーバのパスワードを断った。
    AuthFailed,
    /// 保管庫か、完全の写しが無い。
    NoCopy,
    /// 写しが欠けている・壊れている・開けない。
    Damaged,
    /// 取り出すための空きが足りない。
    NoSpace,
    /// サーバが止まった。
    Interrupted,
    /// 本人が取りやめた。
    Cancelled,
    /// そのほか（道具を起こせない・一時の場所に書けない）。
    Failed,
}

impl TrialFailureReason {
    const fn as_str(self) -> &'static str {
        match self {
            Self::KeyMismatch => "key_mismatch",
            Self::Unreachable => "unreachable",
            Self::AuthFailed => "auth_failed",
            Self::NoCopy => "no_copy",
            Self::Damaged => "damaged",
            Self::NoSpace => "no_space",
            Self::Interrupted => "interrupted",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }
}

/// 最後に戻せた試し。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct TrialSuccess {
    /// 戻せると分かった時刻。
    pub at: DateTime<Utc>,
    /// 開いた写しを取った時刻。
    pub copy_taken_at: DateTime<Utc>,
    /// 開いた写しにあった記録の件数。
    pub records: u64,
}

/// 最後の、戻せなかった試し。その後に戻せたら消す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct TrialFailure {
    pub at: DateTime<Utc>,
    pub reason: TrialFailureReason,
    /// 空きが足りないとき、要る空き（余白を含む）。
    #[serde(default)]
    pub needed_bytes: Option<u64>,
    /// 空きが足りないとき、いまの空き。
    #[serde(default)]
    pub free_bytes: Option<u64>,
}

/// 試しの記録。DB に置くと、本当に戻したときに一緒に巻き戻るので、状態の置き場に置く。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TrialRecord {
    pub last_success: Option<TrialSuccess>,
    pub last_failure: Option<TrialFailure>,
    /// 走っている試しの始まり。起動のときに残っていれば、前の試しは途中で止まった。
    pub running: Option<DateTime<Utc>>,
}

/// 状態の口に出す形。
#[derive(Debug, Clone, Default, Serialize, utoipa::ToSchema)]
pub struct RestoreTrialStatus {
    /// 試せる写しがある（拠点外を設定してあり、一度は送れた）。
    pub ready: bool,
    /// 試す時期が来ている。
    pub due: bool,
    /// 次に促す時期。一度も戻せていなければ空。
    pub next_due: Option<DateTime<Utc>>,
    /// 走っている試しの始まり。
    pub running_since: Option<DateTime<Utc>>,
    pub last_success: Option<TrialSuccess>,
    pub last_failure: Option<TrialFailure>,
}

fn record_path(state_root: &Path) -> PathBuf {
    state_root.join("offsite/restore-trial.json")
}

/// 取り出す一時の場所。
pub fn trial_dir(state_root: &Path) -> PathBuf {
    state_root.join("offsite/restore-trial")
}

/// 記録を読む。無い・読めないときは「まだ試していない」（促す側に倒す）。
pub fn read(state_root: &Path) -> TrialRecord {
    fs::read(record_path(state_root))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write(state_root: &Path, record: &TrialRecord) -> io::Result<()> {
    let path = record_path(state_root);
    fs::create_dir_all(path.parent().unwrap_or(state_root))?;
    let temporary = path.with_extension("tmp");
    fs::write(
        &temporary,
        serde_json::to_vec(record).map_err(io::Error::other)?,
    )?;
    fs::rename(temporary, path)
}

/// 前に戻せた時刻から、次に促す時刻（日本時間の暦で 6 か月後の同じ時刻）。
fn next_due(at: DateTime<Utc>) -> DateTime<Utc> {
    let zone = FixedOffset::east_opt(9 * 3600)
        .unwrap_or_else(|| FixedOffset::east_opt(0).expect("0 は有効な時差"));
    at.with_timezone(&zone)
        .checked_add_months(INTERVAL)
        .map_or(at, |due| due.with_timezone(&Utc))
}

/// 数えてよい、最後に戻せた試し。
fn counted_success(record: &TrialRecord, now: DateTime<Utc>) -> Option<&TrialSuccess> {
    record
        .last_success
        .as_ref()
        .filter(|success| success.at <= now + CLOCK_SLACK)
}

/// 促す時期なら、いつからか。`copy_since` は拠点外へ送れた時刻（送れていなければ試す写しが無いので促さない）。
pub fn due_since(
    record: &TrialRecord,
    configured: bool,
    copy_since: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    if !configured {
        return None;
    }
    match counted_success(record, now) {
        Some(success) => Some(next_due(success.at)).filter(|due| *due <= now),
        None => copy_since.map(|at| at.min(now)),
    }
}

/// 拠点外へ最後に送れた時刻。
fn copy_since(state_root: &Path) -> Option<DateTime<Utc>> {
    super::status::read(state_root)
        .last_sent
        .map(|sent| sent.finished_at)
}

/// 促してよい設定か。拠点外が未設定なら試す物が無く、切ってあれば本人が止めている。
fn promptable(config: &BackupConfig) -> bool {
    config.offsite.configuration_status() == "ok"
        && crate::backup::controls::read_or_default(&config.controls_file())
            .map_or(true, |controls| controls.offsite.enabled)
}

/// 知らせの判定に渡す材料（促す時期なら、いつからかと、前に戻せた時刻）。
pub fn alert(
    config: &BackupConfig,
    now: DateTime<Utc>,
) -> Option<(DateTime<Utc>, Option<DateTime<Utc>>)> {
    let root = &config.offsite.state_dir;
    let record = read(root);
    let since = due_since(&record, promptable(config), copy_since(root), now)?;
    Some((
        since,
        counted_success(&record, now).map(|success| success.at),
    ))
}

/// 状態の口の欄。
pub fn status(config: &BackupConfig, gate: &TrialGate, now: DateTime<Utc>) -> RestoreTrialStatus {
    let root = &config.offsite.state_dir;
    let record = read(root);
    let configured = config.offsite.configuration_status() == "ok";
    let copy = copy_since(root);
    RestoreTrialStatus {
        ready: configured && copy.is_some(),
        due: due_since(&record, promptable(config), copy, now).is_some(),
        next_due: counted_success(&record, now).map(|success| next_due(success.at)),
        running_since: gate.running_since(),
        last_success: record.last_success,
        last_failure: record.last_failure,
    }
}

/// 試しを 1 つだけ走らせるゲート。
#[derive(Debug, Clone, Default)]
pub struct TrialGate(Arc<Mutex<Option<Active>>>);

#[derive(Debug, Clone)]
struct Active {
    /// 本人が押した試しの始まり。起動の後の片付けの間は空。
    started_at: Option<DateTime<Utc>>,
    cancel: Arc<AtomicBool>,
}

/// 走っている間だけ持つ印。落ちても外れる。
#[derive(Debug)]
pub struct TrialPermit {
    gate: TrialGate,
    cancel: Arc<AtomicBool>,
}

impl TrialGate {
    fn slot(&self) -> std::sync::MutexGuard<'_, Option<Active>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn try_begin(&self, started_at: Option<DateTime<Utc>>) -> Option<TrialPermit> {
        let mut slot = self.slot();
        if slot.is_some() {
            return None;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *slot = Some(Active {
            started_at,
            cancel: cancel.clone(),
        });
        Some(TrialPermit {
            gate: self.clone(),
            cancel,
        })
    }

    pub fn running_since(&self) -> Option<DateTime<Utc>> {
        self.slot().as_ref().and_then(|active| active.started_at)
    }

    /// 走っている試しを取りやめる。走っていなければ `false`。
    fn cancel(&self) -> bool {
        match self.slot().as_ref() {
            Some(active) if active.started_at.is_some() => {
                active.cancel.store(true, Ordering::SeqCst);
                true
            }
            _ => false,
        }
    }
}

impl Drop for TrialPermit {
    fn drop(&mut self) {
        *self.gate.slot() = None;
    }
}

/// 一時の場所を消す。リンクは辿らない（`remove_dir_all` はリンクそのものを消す）。
fn remove_dir(dir: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) if tries >= REMOVE_TRIES => return Err(error),
            Err(_) => {
                tries += 1;
                std::thread::sleep(REMOVE_WAIT);
            }
        }
    }
}

fn clean(state_root: &Path) -> bool {
    let removed = remove_dir(&trial_dir(state_root)).is_ok();
    if !removed {
        tracing::warn!(
            kind = "restore_trial",
            reason = "cleanup_failed",
            "試しの一時の場所を消せない（次の起動か次の試しで消す）"
        );
    }
    removed
}

/// 走っている試し。拠点内の回は画面の口を知らないので、状態の置き場で引く。
static RUNNING: Mutex<Vec<Running>> = Mutex::new(Vec::new());
/// 拠点内の回が、試しが場所を空けるのを待つ上限。
const YIELD_LIMIT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
struct Running {
    state_root: PathBuf,
    cancel: Arc<AtomicBool>,
    /// 拠点内の回に空きを譲った。
    yielded: Arc<AtomicBool>,
}

fn running() -> std::sync::MutexGuard<'static, Vec<Running>> {
    RUNNING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// 一時の場所を消し終えるまで持つ印。落ちても外れる。
struct RunningEntry(Running);

impl RunningEntry {
    fn new(state_root: &Path, cancel: Arc<AtomicBool>) -> Self {
        let entry = Running {
            state_root: state_root.to_path_buf(),
            cancel,
            yielded: Arc::default(),
        };
        running().push(entry.clone());
        Self(entry)
    }
}

impl Drop for RunningEntry {
    fn drop(&mut self) {
        running().retain(|entry| !Arc::ptr_eq(&entry.yielded, &self.0.yielded));
    }
}

/// 拠点内の回の空きのために、走っている試しをやめさせ、一時の場所が消えるまで待つ。消えたら `true`。
pub(crate) fn yield_space(state_root: &Path) -> bool {
    let find = || {
        running()
            .iter()
            .find(|entry| entry.state_root == state_root)
            .cloned()
    };
    let Some(entry) = find() else {
        return false;
    };
    entry.yielded.store(true, Ordering::SeqCst);
    entry.cancel.store(true, Ordering::SeqCst);
    let started = std::time::Instant::now(); // wall-clock-ok: 待つ間（戻らない時計）だけ
    while find().is_some() {
        if started.elapsed() >= YIELD_LIMIT {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    !trial_dir(state_root).exists()
}

/// 起動の後に、前の試しの残りを片付ける。途中で止まっていた試しは「サーバが止まった」と残す。
/// サーバだけが落とされたときは、取り残された restic が終わるまで書き続けて消せないことがあるので、消えるまで試す。
fn recover(state_root: &Path, now: DateTime<Utc>, stopped: impl Fn() -> bool) {
    let mut record = read(state_root);
    if record.running.take().is_some() {
        record.last_failure = Some(failure(now, TrialFailureReason::Interrupted));
        if write(state_root, &record).is_err() {
            tracing::warn!(
                kind = "restore_trial",
                reason = "record_failed",
                "試しの記録を書けない"
            );
        }
    }
    while !clean(state_root) && !stopped() {
        std::thread::sleep(CLEAN_RETRY);
    }
}

/// 起動の後の片付けを裏で起こす。終わるまで新しい試しは受けない。
pub fn spawn_recovery(gate: &TrialGate, config: &BackupConfig, now: DateTime<Utc>) {
    let Some(permit) = gate.try_begin(None) else {
        return;
    };
    let state_root = config.offsite.state_dir.clone();
    let stop = config.stop;
    drop(tokio::task::spawn_blocking(move || {
        recover(&state_root, now, || stop.is_requested());
        drop(permit);
    }));
}

fn failure(at: DateTime<Utc>, reason: TrialFailureReason) -> TrialFailure {
    TrialFailure {
        at,
        reason,
        needed_bytes: None,
        free_bytes: None,
    }
}

/// 途中でやめる理由。
#[derive(Debug)]
struct Stop {
    reason: TrialFailureReason,
    needed_bytes: Option<u64>,
    free_bytes: Option<u64>,
}

impl From<TrialFailureReason> for Stop {
    fn from(reason: TrialFailureReason) -> Self {
        Self {
            reason,
            needed_bytes: None,
            free_bytes: None,
        }
    }
}

/// restic の失敗を、画面に出す理由にする。`fallback` は、鍵で開けた後に分からない理由で落ちたときの読み方。
fn restic_reason(error: &anyhow::Error, fallback: TrialFailureReason) -> TrialFailureReason {
    match error.downcast_ref::<ResticError>().map(|error| error.0) {
        Some(ResticFailure::RepoMismatch) => TrialFailureReason::KeyMismatch,
        Some(ResticFailure::Unreachable) => TrialFailureReason::Unreachable,
        Some(ResticFailure::AuthFailed) => TrialFailureReason::AuthFailed,
        Some(ResticFailure::RepoMissing) => TrialFailureReason::NoCopy,
        Some(ResticFailure::NoSpace) => TrialFailureReason::NoSpace,
        Some(_) => fallback,
        // 名前を引けない・私設網の外を指した（restic を起こす前に止まる）
        None => TrialFailureReason::Unreachable,
    }
}

/// 試し 1 回。結果を記録に残し、一時の場所を消す。
fn run(config: &BackupConfig, key: &OffsiteKey, permit: &TrialPermit, clock: &Clock) {
    let root = &config.offsite.state_dir;
    let entry = RunningEntry::new(root, permit.cancel.clone());
    let mut record = read(root);
    record.running = Some(clock());
    // 途中で落ちたことを次の起動で言えるように、始める前に書く。書けなければ結果も残せないので始めない
    let outcome = if write(root, &record).is_ok() {
        attempt(config, key, &entry.0, clock())
    } else {
        Err(TrialFailureReason::Failed.into())
    };
    clean(root);
    drop(entry);
    let at = clock();
    record.running = None;
    match outcome {
        Ok((copy_taken_at, records)) => {
            tracing::info!(
                kind = "restore_trial",
                reason = "restored",
                "写しから戻せた"
            );
            record.last_success = Some(TrialSuccess {
                at,
                copy_taken_at,
                records,
            });
            record.last_failure = None;
        }
        Err(stop) => {
            tracing::warn!(
                kind = "restore_trial",
                reason = stop.reason.as_str(),
                "写しから戻せなかった"
            );
            record.last_failure = Some(TrialFailure {
                at,
                reason: stop.reason,
                needed_bytes: stop.needed_bytes,
                free_bytes: stop.free_bytes,
            });
        }
    }
    if write(root, &record).is_err() {
        tracing::error!(
            kind = "restore_trial",
            reason = "record_failed",
            "試しの記録を書けない"
        );
    }
}

fn attempt(
    config: &BackupConfig,
    key: &OffsiteKey,
    running: &Running,
    now: DateTime<Utc>,
) -> Result<(DateTime<Utc>, u64), Stop> {
    let stop = config.stop;
    let cancel = running.cancel.clone();
    let outcome = restore_and_open(config, key, &cancel, now);
    // 打ち切った子は別の失敗に見えるので、止めた理由を先に見る
    if running.yielded.load(Ordering::SeqCst) && outcome.is_err() {
        return Err(TrialFailureReason::NoSpace.into());
    }
    if cancel.load(Ordering::SeqCst) && outcome.is_err() {
        return Err(TrialFailureReason::Cancelled.into());
    }
    if stop.is_requested() && outcome.is_err() {
        return Err(TrialFailureReason::Interrupted.into());
    }
    outcome
}

fn restore_and_open(
    config: &BackupConfig,
    key: &OffsiteKey,
    cancel: &Arc<AtomicBool>,
    now: DateTime<Utc>,
) -> Result<(DateTime<Utc>, u64), Stop> {
    let root = &config.offsite.state_dir;
    let dir = trial_dir(root);
    let failed = |_| Stop::from(TrialFailureReason::Failed);
    remove_dir(&dir).map_err(failed)?;
    create_private_dirs(&dir).map_err(failed)?;
    let repository = config
        .offsite
        .repository
        .as_deref()
        .ok_or(TrialFailureReason::NoCopy)?;
    // 手元に残っている目録（送りの cache）は使わない。PC を失った後と同じく、保管庫だけから読む
    let restic = Restic::new(
        &config.offsite.executable,
        repository,
        dir.join("cache"),
        &config.offsite.rest_password,
        key,
        config.stop,
    )
    .read_only(cancel.clone());
    restic
        .repository_id()
        .map_err(|error| restic_reason(&error, TrialFailureReason::Failed))?;
    let snapshot = newest_full(
        restic
            .snapshots()
            .map_err(|error| restic_reason(&error, TrialFailureReason::Damaged))?,
        now,
    )
    .ok_or(TrialFailureReason::NoCopy)?;
    let size = restic
        .restore_size(&snapshot)
        .map_err(|error| restic_reason(&error, TrialFailureReason::Damaged))?;
    let free = || (config.space)(&dir).map(|space| space.free);
    let before = free().ok_or(TrialFailureReason::Failed)?;
    let short_of_space = |free: Option<u64>| Stop {
        reason: TrialFailureReason::NoSpace,
        needed_bytes: Some(size.saturating_add(MARGIN_BYTES)),
        free_bytes: free,
    };
    if !has_room(before, size) {
        return Err(short_of_space(Some(before)));
    }
    // 取り出している間に拠点内の回などが空きを使ったら、譲ってやめる
    let squeezed = AtomicBool::new(false);
    let measured = Mutex::new(std::time::Instant::now()); // wall-clock-ok: 測る間（戻らない時計）だけ
    let out = dir.join("out");
    let crowded = || {
        let mut last = measured
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if last.elapsed() >= SPACE_POLL {
            *last = std::time::Instant::now(); // wall-clock-ok: 測る間（戻らない時計）だけ
            if free().is_some_and(|free| free < MARGIN_BYTES) {
                squeezed.store(true, Ordering::SeqCst);
            }
        }
        squeezed.load(Ordering::SeqCst)
    };
    if let Err(error) = restic.restore(&snapshot, &out, crowded) {
        return Err(if squeezed.load(Ordering::SeqCst) {
            short_of_space(free())
        } else {
            match restic_reason(&error, TrialFailureReason::Damaged) {
                TrialFailureReason::NoSpace => short_of_space(free()),
                reason => reason.into(),
            }
        });
    }
    let set = find_set(&out).ok_or(TrialFailureReason::Damaged)?;
    let manifest = check_set(&set).ok_or(TrialFailureReason::Damaged)?;
    let records = open_database(config, &set.join(DB_SUBDIR), || {
        config.stop.is_requested() || cancel.load(Ordering::SeqCst) || crowded()
    })
    .map_err(|stop| {
        if squeezed.load(Ordering::SeqCst) {
            short_of_space(free())
        } else {
            stop
        }
    })?;
    Ok((manifest.taken_at, records))
}

/// 最も新しい完全の写し。時計が狂った回の先の日付の写しは、ほかに無いときだけ選ぶ。
fn newest_full(snapshots: Vec<restic::ResticJson>, now: DateTime<Utc>) -> Option<String> {
    snapshots
        .into_iter()
        .filter(|snapshot| {
            snapshot
                .tags
                .as_ref()
                .is_some_and(|tags| tags.iter().any(|tag| tag == "full"))
        })
        .filter_map(|snapshot| Some((snapshot.time?, snapshot.id?)))
        .max_by_key(|(time, _)| (*time <= now + CLOCK_SLACK, *time))
        .map(|(_, id)| id)
}

/// 取り出した先から組のフォルダを探す。送ったときの絶対の場所の並びのまま入るので、1 本道を下りる。
fn find_set(out: &Path) -> Option<PathBuf> {
    let mut dir = out.to_path_buf();
    loop {
        if fs::symlink_metadata(dir.join(SET_MANIFEST)).is_ok_and(|meta| meta.is_file()) {
            return Some(dir);
        }
        let mut entries = fs::read_dir(&dir).ok()?;
        let only = entries.next()?.ok()?;
        if entries.next().is_some() || !only.file_type().ok()?.is_dir() {
            return None;
        }
        dir = only.path();
    }
}

/// 組の目録と、取り出した中身を突き合わせる。中身そのものは restic の `--verify` が保管庫と照らしている。
fn check_set(set: &Path) -> Option<SetManifest> {
    if has_link(set)? {
        return None;
    }
    let manifest: SetManifest =
        serde_json::from_slice(&fs::read(set.join(SET_MANIFEST)).ok()?).ok()?;
    if manifest.kind != SetKind::Full {
        return None;
    }
    let db_manifest = fs::read(set.join(DB_SUBDIR).join("backup_manifest")).ok()?;
    if format!("{:x}", Sha256::digest(&db_manifest)) != manifest.db_manifest_sha256 {
        return None;
    }
    for (folder, tree) in [
        (crate::backup::files::MEDIA_SUBDIR, &manifest.files.media),
        (
            crate::backup::files::ARCHIVE_COPY_SUBDIR,
            &manifest.files.archive_copy,
        ),
    ] {
        for entry in &tree.files {
            let found = fs::symlink_metadata(set.join(folder).join(&entry.path)).ok()?;
            if !found.is_file() || found.len() != entry.size {
                return None;
            }
        }
    }
    Some(manifest)
}

/// 木の中にリンクがあるか。組にリンクは入らないので、あれば壊れているとみなす（開くと外のファイルに書きうる）。
fn has_link(root: &Path) -> Option<bool> {
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            let kind = entry.file_type().ok()?;
            if kind.is_symlink() {
                return Some(true);
            }
            if kind.is_dir() {
                dirs.push(entry.path());
            }
        }
    }
    Some(false)
}

/// 取り出した DB を確かめ、1 人用の形で開いて記録を数える。
fn open_database(
    config: &BackupConfig,
    db: &Path,
    stopped: impl Fn() -> bool + Copy,
) -> Result<u64, Stop> {
    use crate::spawn::{command, Executable};
    let failed = |_| Stop::from(TrialFailureReason::Failed);
    let mut verify = command(Executable::PgVerifybackup, &config.pg_verifybackup)
        .map_err(|_| TrialFailureReason::Failed)?;
    verify.arg(db).env_remove("PGPASSWORD");
    let verified =
        restic::output_until(&mut verify, None, stopped, restic::LONG_LIMIT).map_err(failed)?;
    if !verified.status.success() {
        return Err(TrialFailureReason::Damaged.into());
    }
    isolate(db).map_err(failed)?;
    let mut postgres = command(Executable::Postgres, &config.pg_postgres)
        .map_err(|_| TrialFailureReason::Failed)?;
    postgres
        .arg("--single")
        .arg("-D")
        .arg(db)
        // 設定に本番の置き場が書かれていても、ここが勝つ
        .arg("-c")
        .arg(format!("data_directory={}", db.display()))
        .arg(&config.database)
        .env_remove("PGDATA")
        .env_remove("PGPASSWORD");
    let output = restic::output_until(
        &mut postgres,
        Some(b"SELECT count(*) AS restored_records FROM core.event;\n"),
        stopped,
        restic::LONG_LIMIT,
    )
    .map_err(failed)?;
    if !output.status.success() {
        return Err(TrialFailureReason::Damaged.into());
    }
    // 1 人用の形は SQL の誤りでも 0 で終わるので、答えがあることで見る
    counted(&output.stdout).ok_or_else(|| TrialFailureReason::Damaged.into())
}

/// 写しの DB を、本番の設定と切り離す。
fn isolate(db: &Path) -> io::Result<()> {
    fs::write(db.join("postgresql.conf"), TRIAL_CONF)?;
    fs::write(db.join("postgresql.auto.conf"), "")?;
    for name in ["recovery.signal", "standby.signal", "postmaster.pid"] {
        match fs::remove_file(db.join(name)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// 1 人用の形の答え（`restored_records = "5"`）から件数を読む。
fn counted(stdout: &[u8]) -> Option<u64> {
    String::from_utf8_lossy(stdout)
        .split_once("restored_records = \"")?
        .1
        .split_once('"')?
        .0
        .parse()
        .ok()
}

fn create_private_dirs(dir: &Path) -> io::Result<()> {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    builder.recursive(true).create(dir)
}

/// 試しの求め。鍵を持つので、`Serialize` は付けず、`Debug` にも字を出さない。
#[derive(Deserialize, utoipa::ToSchema)]
pub struct RestoreTrialRequest {
    /// 紙に書いた鍵。大文字と小文字、空白、`-` の違いは問わない。
    pub key: String,
}

impl std::fmt::Debug for RestoreTrialRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RestoreTrialRequest(..)")
    }
}

#[allow(clippy::result_large_err)]
async fn authorize_web(app: &crate::App, headers: &HeaderMap) -> Result<(), Response> {
    match crate::authorize(app, headers).await {
        Ok(crate::web_session::Caller::WebSession) => Ok(()),
        Err((StatusCode::UNAUTHORIZED, _)) => Err(error(StatusCode::UNAUTHORIZED, "unauthorized")),
        _ => Err(error(StatusCode::FORBIDDEN, "forbidden")),
    }
}

/// 戻せるかの試しを始める。終わりは `GET /backup-status` の `restore_trial` で見る。
#[utoipa::path(post, path = "/backup/offsite/restore-trial", operation_id = "startRestoreTrial", request_body = RestoreTrialRequest, responses((status = 202), (status = 400, description = "鍵の形でない"), (status = 401), (status = 403, description = "API の合言葉では通らない"), (status = 409, description = "拠点外が未設定・写しが無い・送っている最中か試している最中"), (status = 415)))]
pub async fn start(
    State(app): State<crate::App>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    if let Err(response) = authorize_web(&app, &headers).await {
        return response;
    }
    if !accepts_json_content_type(&headers) {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type");
    }
    // 誤りの本文（打った字を含みうる）は、応答にもログにも出さない
    let Some(key) = serde_json::from_slice::<RestoreTrialRequest>(&body)
        .ok()
        .and_then(|request| OffsiteKey::parse(&request.key).ok())
    else {
        return error(StatusCode::BAD_REQUEST, "invalid_key");
    };
    let Some(config) = crate::backup::settings::current_config(&app)
        .await
        .or_else(|| app.backup.clone())
        .filter(|config| config.offsite.configuration_status() == "ok")
    else {
        return error(StatusCode::CONFLICT, "not_configured");
    };
    if copy_since(&config.offsite.state_dir).is_none() {
        return error(StatusCode::CONFLICT, "no_copy");
    }
    let clock_app = app.clone();
    let clock: Clock = Arc::new(move || clock_app.now());
    let Some(permit) = app.restore_trial.try_begin(Some(clock())) else {
        return error(StatusCode::CONFLICT, "busy");
    };
    if begin(config, key, permit, app.backup_sender.clone(), clock).await {
        StatusCode::ACCEPTED.into_response()
    } else {
        error(StatusCode::CONFLICT, "busy")
    }
}

/// 裏で試しを始める。送り手が送っている・古い写しを消している最中なら始めず `false`。
/// 試している間は送り手の錠を持ち、読んでいる写しを消させない。
async fn begin(
    config: BackupConfig,
    key: OffsiteKey,
    permit: TrialPermit,
    sender: SenderSlot,
    clock: Clock,
) -> bool {
    let (accepted, answer) = tokio::sync::oneshot::channel();
    drop(tokio::task::spawn_blocking(move || {
        let sender = sender.lock().ok().and_then(|slot| slot.clone());
        let held = sender.as_ref().map(|sender| sender.try_lock());
        if matches!(held, Some(Err(std::sync::TryLockError::WouldBlock))) {
            drop(permit);
            let _ = accepted.send(false);
            return;
        }
        let _ = accepted.send(true);
        run(&config, &key, &permit, &clock);
        drop(held);
        drop(permit);
    }));
    answer.await.unwrap_or(false)
}

/// 走っている試しを取りやめる。
#[utoipa::path(delete, path = "/backup/offsite/restore-trial", operation_id = "cancelRestoreTrial", responses((status = 202), (status = 401), (status = 403, description = "API の合言葉では通らない"), (status = 409, description = "試していない")))]
pub async fn cancel(State(app): State<crate::App>, headers: HeaderMap) -> Response {
    if let Err(response) = authorize_web(&app, &headers).await {
        return response;
    }
    if app.restore_trial.cancel() {
        StatusCode::ACCEPTED.into_response()
    } else {
        error(StatusCode::CONFLICT, "not_running")
    }
}

#[cfg(all(test, unix))]
#[path = "trial_tests.rs"]
mod tests;
