// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 拠点内の毎日と毎週のバックアップ（ST30）と、その予定の仕事。
//!
//! 60 秒ごとに差し込んだ時計で [`plan::decide`] を引き、取る回だけ [`run::run_to`] を走らせる
//! （長く眠らないので、眠りから覚めた後も次の見直しで拾う。D24（仮））。見直しは順に 1 つずつなので、
//! 前の回が走っている間は次を始めない。取る回は夜の書き直しと共有する錠を握る（D8）。
//! 本人が置き場を選んでいれば、見直しのたびに組を書く置き場を決めてから判定する（D35（仮）・D38）。

pub mod alert;
pub mod controls;
pub mod encryption;
pub mod files;
pub mod now;
pub mod place;
pub mod plan;
pub mod run;
pub mod settings;
pub mod status;

#[cfg(test)]
mod encryption_tests;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ashiato_build_stamp::Channel;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::purge_compaction::{Clock, MaintenanceLock, POLL};
use plan::{
    clock_skip, japan_date, taken_elsewhere, Decision, Destination, Place, ScheduleInput, SetInfo,
    SetOrigin, Wait, DEFAULT_MARK,
};
use run::{read_status, run_to, sets_in, BackupConfig, CompletedSet};

/// 起動後のバックアップ予定の仕事が口へ渡す、メモリだけの様子。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupProgress {
    pub booted_at: DateTime<Utc>,
    pub boot_settled: bool,
    pub running_since: Option<DateTime<Utc>>,
}

impl BackupProgress {
    pub fn new(booted_at: DateTime<Utc>) -> Self {
        Self {
            booted_at,
            boot_settled: false,
            running_since: None,
        }
    }

    pub fn settle(&mut self) {
        self.boot_settled = true;
    }

    pub fn begin_run(&mut self, at: DateTime<Utc>) {
        self.running_since = Some(at);
    }

    pub fn finish_run(&mut self) {
        self.running_since = None;
        self.boot_settled = true;
    }

    pub fn pending(&self, now: DateTime<Utc>) -> bool {
        (!self.boot_settled && now >= self.booted_at && now - self.booted_at < BOOT_SETTLE_LIMIT)
            || self
                .running_since
                .is_some_and(|started| now >= started && now - started <= RUNNING_LIMIT)
    }
}

pub type SharedProgress = Arc<Mutex<BackupProgress>>;

/// 回の「取っています」を立て、戻っても途中で panic しても下ろす（`begin_run` と `finish_run` の対。code.md R52）。
pub(crate) struct RunningMark(Option<SharedProgress>);

impl RunningMark {
    pub(crate) fn begin(progress: Option<SharedProgress>, at: DateTime<Utc>) -> Self {
        if let Some(progress) = &progress {
            progress
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .begin_run(at);
        }
        Self(progress)
    }
}

impl Drop for RunningMark {
    fn drop(&mut self) {
        if let Some(progress) = &self.0 {
            progress
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .finish_run();
        }
    }
}
pub(crate) type SharedSender = Arc<Mutex<crate::offsite::sender::Sender>>;
pub(crate) type SenderSlot = Arc<Mutex<Option<SharedSender>>>;

/// 画面から受けた今すぐの要求を、予定の仕事とは別に 1 つだけ待たせる。
pub use now::NowGate;

pub(crate) fn planned_kind(config: &BackupConfig, now: DateTime<Utc>) -> plan::SetKind {
    let sets: Vec<SetInfo> = sets_in(&config.current_place())
        .into_iter()
        .map(|set| set.info())
        .collect();
    let controls = controls::read_or_default(&config.controls_file()).unwrap_or_default();
    let due = plan::last_due(now, controls.schedule(), config.channel).unwrap_or(now);
    plan::kind_for(&sets, due, controls.schedule())
}

pub(crate) async fn run_now(
    pool: PgPool,
    config: BackupConfig,
    origin: SetOrigin,
    lock: MaintenanceLock,
    clock: Clock,
    sender_slot: SenderSlot,
    progress: Option<SharedProgress>,
) {
    let previous_started_at = read_status(&config).last_attempt;
    // 印を消す更新もこの錠を使うため、待つ間は錠を取らない。
    // 更新が途中で落ちて印が残ると待ち続けるので、待ち始めを 1 回だけログに残し、止めの求めでは抜ける（code.md R47）
    let mut waiting_logged = false;
    let _held = loop {
        while config.update_mark.try_exists().unwrap_or(false) {
            if config.stop.is_requested() {
                return;
            }
            if !waiting_logged {
                waiting_logged = true;
                tracing::warn!(
                    kind = "backup_now",
                    reason = "update_mark",
                    "更新の印が消えるまで今すぐの回を待つ"
                );
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let held = lock.lock().await;
        if !config.update_mark.try_exists().unwrap_or(false) {
            break held;
        }
    };
    let now = clock();
    let requested = if origin == SetOrigin::SendNow {
        plan::SetKind::Full
    } else {
        planned_kind(&config, now)
    };
    let destination = config.destination(true);
    let running = RunningMark::begin(progress, now);
    let result =
        run::run_to_with_origin(&pool, &config, destination, requested, origin, &clock).await;
    drop(running);
    if origin != SetOrigin::SendNow {
        return;
    }
    let Ok(set) = result else { return };
    let sender = sender_slot.lock().ok().and_then(|slot| slot.clone());
    let Some(sender) = sender else {
        tracing::error!(
            kind = "offsite",
            reason = "send_failed",
            "今すぐの送り手が無い"
        );
        let error = anyhow::anyhow!("sender_unavailable");
        crate::offsite::status::record_send_failure(&config.offsite.state_dir, clock(), &error);
        return;
    };
    let sets_dir = if set.manifest.place == DEFAULT_MARK {
        config.sets_dir.clone()
    } else {
        config
            .chosen
            .as_ref()
            .map(|place| place.sets_dir.clone())
            .unwrap_or_else(|| config.sets_dir.clone())
    };
    let set_dir = sets_dir.join(set.name.as_str());
    let now = clock();
    let notice = crate::offsite::sender::BackupNotice {
        kind: set.manifest.kind,
        origin: SetOrigin::SendNow,
        set_dir: Some(set_dir),
        verified: true,
        clock: clock_decision(set.manifest.taken_at, previous_started_at),
        started_at: set.manifest.taken_at,
        previous_started_at,
    };
    let state_dir = config.offsite.state_dir.clone();
    match tokio::task::spawn_blocking(move || {
        let mut sender = lock_sender(&sender);
        sender.receive_now_at(notice, now)
    })
    .await
    {
        Ok(Ok(())) => {}
        Ok(Err(error)) => {
            tracing::error!(
                kind = "offsite",
                reason = "send_failed",
                "今すぐの送りに失敗した"
            );
            crate::offsite::status::record_send_failure(&state_dir, clock(), &error);
        }
        Err(error) => {
            tracing::error!(
                kind = "offsite",
                reason = "send_failed",
                "今すぐの送りが落ちた"
            );
            let error = anyhow::anyhow!("sender_join_failed: {error}");
            crate::offsite::status::record_send_failure(&state_dir, clock(), &error);
        }
    }
}

/// バックアップ予定の仕事の設定状態。
#[derive(Debug, Clone)]
pub enum BackupState {
    Off,
    Unconfigured { booted_at: DateTime<Utc> },
    Running(SharedProgress),
}

pub const BOOT_SETTLE_LIMIT: chrono::TimeDelta = chrono::TimeDelta::hours(2);
pub const RUNNING_LIMIT: chrono::TimeDelta = chrono::TimeDelta::hours(24);

/// `start` の結果。従来の呼び出し側が持っていた task の停止口も残す。
#[derive(Debug)]
pub struct Started {
    pub state: BackupState,
    task: Option<tokio::task::JoinHandle<()>>,
    sender_slot: SenderSlot,
}

impl Started {
    pub fn task(mut self) -> Option<tokio::task::JoinHandle<()>> {
        self.task.take()
    }

    pub fn into_state(self) -> BackupState {
        self.state
    }

    pub(crate) fn sender_slot(&self) -> SenderSlot {
        self.sender_slot.clone()
    }
}

/// 設定（`values`）を読んで予定の仕事を起こす。`ASHIATO_BACKUP=off`（使い捨ての DB を使う開発と確認）と、
/// 設定を読めないときは起こさない。バックアップの設定の誤りで記録の受け取りは止めない。
pub fn start(
    pool: PgPool,
    channel: Channel,
    values: &BTreeMap<String, String>,
    lock: MaintenanceLock,
    clock: Clock,
) -> Started {
    if values.get("ASHIATO_BACKUP").is_some_and(|v| v == "off") {
        tracing::info!(kind = "backup_disabled", "バックアップを起こさない");
        return Started {
            state: BackupState::Off,
            task: None,
            sender_slot: Arc::new(Mutex::new(None)),
        };
    }
    match BackupConfig::from_values(channel, values) {
        Ok(config) => {
            let booted_at = clock();
            let progress = Arc::new(Mutex::new(BackupProgress::new(booted_at)));
            let sender_slot = Arc::new(Mutex::new(None));
            let task = spawn_with_progress(
                pool,
                config,
                lock,
                clock,
                progress.clone(),
                sender_slot.clone(),
            );
            Started {
                state: BackupState::Running(progress),
                task: Some(task),
                sender_slot,
            }
        }
        Err(_) => {
            // 誤りの本文は接続先を含み得るので出さない
            tracing::error!(
                kind = "backup_config",
                "バックアップの設定を読めないので起こさない"
            );
            Started {
                state: BackupState::Unconfigured { booted_at: clock() },
                task: None,
                sender_slot: Arc::new(Mutex::new(None)),
            }
        }
    }
}

/// 予定の仕事を起こす。起こした時刻を「起きた時刻」とする。
pub fn spawn(
    pool: PgPool,
    config: BackupConfig,
    lock: MaintenanceLock,
    clock: Clock,
) -> tokio::task::JoinHandle<()> {
    let progress = Arc::new(Mutex::new(BackupProgress::new(clock())));
    spawn_with_progress(
        pool,
        config,
        lock,
        clock,
        progress,
        Arc::new(Mutex::new(None)),
    )
}

fn spawn_with_progress(
    pool: PgPool,
    config: BackupConfig,
    lock: MaintenanceLock,
    clock: Clock,
    progress: SharedProgress,
    sender_slot: SenderSlot,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(watch_with_sender(
        pool,
        config,
        lock,
        clock,
        || {},
        progress,
        sender_slot,
    ))
}

fn settings_file_bytes() -> Option<Vec<u8>> {
    std::env::var_os("ASHIATO_SETTINGS_PATH").and_then(|path| std::fs::read(path).ok())
}

pub(crate) fn reload_config_from_settings(config: &BackupConfig) -> Option<BackupConfig> {
    let path = std::env::var_os("ASHIATO_SETTINGS_PATH")?;
    let settings = crate::service::load_settings(std::path::Path::new(&path))
        .ok()?
        .0;
    let mut values: BTreeMap<String, String> = std::env::vars().collect();
    values.extend(settings);
    BackupConfig::from_values(config.channel, &values).ok()
}

/// 見直しの繰り返し。`reviewed` は見直し 1 回（取った回は取り終え）の後に呼ぶ。
#[allow(dead_code)]
pub(crate) async fn watch(
    pool: PgPool,
    config: BackupConfig,
    lock: MaintenanceLock,
    clock: Clock,
    reviewed: impl FnMut() + Send,
) {
    let progress = Arc::new(Mutex::new(BackupProgress::new(clock())));
    watch_with_progress(pool, config, lock, clock, reviewed, progress).await;
}

pub(crate) async fn watch_with_progress(
    pool: PgPool,
    config: BackupConfig,
    lock: MaintenanceLock,
    clock: Clock,
    reviewed: impl FnMut() + Send,
    progress: SharedProgress,
) {
    watch_with_sender(
        pool,
        config,
        lock,
        clock,
        reviewed,
        progress,
        Arc::new(Mutex::new(None)),
    )
    .await;
}

async fn watch_with_sender(
    pool: PgPool,
    config: BackupConfig,
    lock: MaintenanceLock,
    clock: Clock,
    mut reviewed: impl FnMut() + Send,
    progress: SharedProgress,
    sender_slot: SenderSlot,
) {
    let booted_at = clock();
    // 起き直しても失敗の回数と間を数え直さない。記録を書けない回があるので、起きた後は手元でも数える
    let recorded = read_status(&config);
    let mut failures = Failures {
        default: recorded.recent_failures,
        chosen: recorded.recent_chosen_failures,
    };
    // Sender owns retry and clock state across scheduled rounds.  Its work is
    // blocking (restic and file materialization), so it must not borrow the
    // backup maintenance lock or a tokio worker.
    // 送り手は、予定の仕事と同じ停止の知らせで restic を打ち切る（review R100）
    // 置き場を調べ、前の一時の写しを消すので、tokio の worker の外で作る（選んだ外付けが応答しない回に止めない）
    let sender_config = offsite_sender_config(&config);
    let created =
        tokio::task::spawn_blocking(move || crate::offsite::sender::Sender::new(sender_config()))
            .await
            .map_err(anyhow::Error::from)
            .and_then(|created| created);
    let sender = match created {
        Ok(sender) => {
            let sender = Arc::new(Mutex::new(sender));
            if let Ok(mut slot) = sender_slot.lock() {
                *slot = Some(sender.clone());
            }
            Some(sender)
        }
        Err(_) => {
            // 黙って拠点外を無効にしない: ログと状態の口に残す（review R80）。誤りの本文はパスを含みうるので出さない
            tracing::warn!(
                kind = "offsite",
                reason = "send_failed",
                "拠点外へ送る準備ができない（この起動の間は送らない）"
            );
            if config.offsite.configuration_status() == "ok" {
                crate::offsite::status::record_start_failure(&config.offsite.state_dir, booted_at);
            }
            None
        }
    };
    let schedule = Schedule {
        pool,
        config,
        lock,
        clock,
        booted_at,
        progress,
        sender,
        settings_bytes: settings_file_bytes(),
        sender_outdated: false,
    };
    let mut schedule = schedule;
    let mut seen = Seen::default();
    loop {
        schedule.reload_settings().await;
        schedule.review(&mut failures, &mut seen).await;
        reviewed();
        tokio::time::sleep(POLL).await;
    }
}

/// 送り手の設定を組む（呼ぶと置き場を調べる。worker の外で呼ぶ）。組の置き場は、いま組を書く置き場（選んだ置き場が
/// 読めればそこ）から始める。起動の後の再開と試し直しは回の知らせ（`receive_at`）より前に走るので、既定の置き場から
/// 始めると、選んだ置き場に取った最新の完全を見ずに古い組を送る（review R109）。
pub(crate) fn offsite_sender_config(
    config: &BackupConfig,
) -> impl FnOnce() -> crate::offsite::sender::SenderConfig {
    let config = config.clone();
    move || crate::offsite::sender::SenderConfig {
        stop: config.stop,
        sets_dir: config.current_place().dir,
        ..config.offsite.clone()
    }
}

/// 送り手の錠を取る。前の送りが途中で panic して錠が毒されても、送り手の状態（試し直しの時刻など）は
/// そのまま使える。黙って送りをやめない（review R80）。
fn lock_sender(
    sender: &Mutex<crate::offsite::sender::Sender>,
) -> std::sync::MutexGuard<'_, crate::offsite::sender::Sender> {
    sender.lock().unwrap_or_else(|poisoned| {
        tracing::warn!(
            kind = "offsite",
            reason = "send_failed",
            "前の送りが途中で落ちた"
        );
        poisoned.into_inner()
    })
}

/// 送り手の錠を待たずに取る。送っている・戻せるかを試している最中なら `None`。
fn try_lock_sender(
    sender: &Mutex<crate::offsite::sender::Sender>,
) -> Option<std::sync::MutexGuard<'_, crate::offsite::sender::Sender>> {
    match sender.try_lock() {
        Ok(sender) => Some(sender),
        // `lock_sender` を呼び直すと、この誤りが持つ錠を同じスレッドで待って止まる
        Err(std::sync::TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

/// 取らない判定の間に、選んだ置き場へ試しのファイルを書く間（code.md R12。D43（仮））。
const WRITE_TEST_INTERVAL: chrono::TimeDelta = chrono::TimeDelta::hours(1);

/// 取らない判定の間の試しのファイルを、書いてよい時か。
fn write_test_due(last: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    last.is_none_or(|at| now < at || now - at >= WRITE_TEST_INTERVAL)
}

/// 見直しをまたいで覚えること。
#[derive(Debug, Default)]
struct Seen {
    /// 最後に試しのファイルを書いた時刻。
    write_tested: Option<DateTime<Utc>>,
    /// 最後に「今日の組がある」と分かった時刻と、そのとき組を書くはずだった置き場。
    done: Option<(DateTime<Utc>, Place)>,
    /// 最後の試しのファイルを選んだ置き場に書けなかった（その後に届かなくなれば消す）。
    unwritable: bool,
}

/// 見直し 1 回に要るもの。
struct Schedule {
    pool: PgPool,
    config: BackupConfig,
    lock: MaintenanceLock,
    clock: Clock,
    booted_at: DateTime<Utc>,
    progress: SharedProgress,
    sender: Option<Arc<Mutex<crate::offsite::sender::Sender>>>,
    settings_bytes: Option<Vec<u8>>,
    /// 送り手にまだ渡せていない設定がある（送っている・戻せるかを試している最中だった）。
    sender_outdated: bool,
}

/// 失敗した回の時刻。取りにいった置き場ごとに別に数える（D38）。
struct Failures {
    default: Vec<DateTime<Utc>>,
    chosen: Vec<DateTime<Utc>>,
}

impl Failures {
    fn of(&mut self, place: Place) -> &mut Vec<DateTime<Utc>> {
        match place {
            Place::Default => &mut self.default,
            Place::Chosen => &mut self.chosen,
        }
    }
}

/// 見直しの時に置き場から読んだもの。
struct Survey {
    /// 組を書く置き場（選んだ置き場は、印が合えば書けるとみなした形）。
    assumed: Destination,
    default: Vec<SetInfo>,
    /// 読める選んだ置き場の組。
    chosen: Vec<SetInfo>,
    /// 状態の記録の最後の成功の時刻。
    last_success: Option<DateTime<Utc>>,
    /// 状態の記録の最後に取りにいった回の始まり。
    last_attempt: Option<DateTime<Utc>>,
}

/// 置き場を読む。何も書かない。読めない置き場は空（取る回になれば、その回が失敗として残る）。
async fn survey(config: BackupConfig) -> Option<Survey> {
    tokio::task::spawn_blocking(move || {
        let infos = |sets: Vec<CompletedSet>| sets.iter().map(CompletedSet::info).collect();
        let status = read_status(&config);
        Survey {
            assumed: config.destination(false),
            default: infos(sets_in(&config.default_place())),
            chosen: config
                .readable_chosen()
                .map_or_else(Vec::new, |at| infos(sets_in(&at))),
            last_success: status.last_success.map(|s| s.at),
            last_attempt: status.last_attempt,
        }
    })
    .await
    .ok()
}

impl Schedule {
    async fn reload_settings(&mut self) {
        let current_bytes = settings_file_bytes();
        if current_bytes != self.settings_bytes {
            self.settings_bytes = current_bytes;
            if let Some(config) = reload_config_from_settings(&self.config) {
                self.config = config;
                self.sender_outdated = true;
            }
        }
        if !self.sender_outdated {
            return;
        }
        // 送り手の錠は、送りと戻せるかの試しが何時間も持つ。待つと拠点内の回まで止まるので、空いた見直しで渡す
        self.sender_outdated = match self.sender.clone() {
            Some(sender) => {
                let sender_config = offsite_sender_config(&self.config);
                tokio::task::spawn_blocking(move || match try_lock_sender(&sender) {
                    Some(mut sender) => {
                        sender.refresh_config(sender_config());
                        false
                    }
                    None => true,
                })
                .await
                .unwrap_or(true)
            }
            None => false,
        };
    }

    /// 失敗した拠点外の送りの試し直しの時刻を過ぎていれば、送りを起こす（次の完全の知らせを待たない。review R77）。
    /// 送っている最中（錠を握っている）なら、その回に任せる。
    fn retry_offsite(&self) {
        let Some(sender) = self.sender.clone() else {
            return;
        };
        let now = (self.clock)();
        let config = self.config.clone();
        drop(tokio::task::spawn_blocking(move || {
            let Ok(mut sender) = sender.try_lock() else {
                return;
            };
            sender.refresh_sets_dir(config.current_place().dir);
            if sender.retry_due(now) {
                let _ = sender.retry_if_due(now);
            } else if sender.should_reconcile_on_review() {
                let _ = sender.send_latest_if_needed(now);
            }
        }));
    }

    /// 今取るかを決め、取るなら 1 回取る。
    async fn review(&self, failures: &mut Failures, seen: &mut Seen) {
        if self.retention_only_due().await {
            let Ok(_held) = self.lock.try_lock() else {
                return;
            };
            let started = (self.clock)();
            if let Err(_error) = run::run_retention_only(&self.config, started).await {
                tracing::warn!(kind = "backup_retention_failed", "保持だけの回に失敗");
            }
            if let Some(sender) = self.sender.clone() {
                let offsite_state_dir = self.config.offsite.state_dir.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    // 送り手の錠を待つと、夜の書き直しと共有する錠を握ったまま止まる。次の日の回に任せる
                    let Some(mut sender) = try_lock_sender(&sender) else {
                        tracing::warn!(
                            kind = "backup_retention_skipped",
                            reason = "sender_busy",
                            "拠点外の保持だけの回を飛ばした（次の日の回で行う）"
                        );
                        return;
                    };
                    if let Err(error) = sender.retain_only(started) {
                        crate::offsite::status::record_retention_failure(
                            &offsite_state_dir,
                            started,
                            &error,
                        );
                    }
                })
                .await;
            }
            return;
        }
        self.retry_offsite();
        if let Some(wait) = self.nothing_to_do(failures, seen).await {
            if settles_boot(wait) {
                self.settle_boot_if_idle();
            }
            return;
        }
        let Some(survey) = survey(self.config.clone()).await else {
            tracing::warn!(kind = "backup_sets_unreadable", "組の置き場を読めない");
            return;
        };
        let mut destination = survey.assumed;
        let mut decision = self.decide(&survey, destination, failures);
        // 選んだ置き場に試しのファイルを書くのは、書けるかで結論が変わりうるときだけ。試した結果は
        // 「選んだ置き場に取る」（いまの判定）か「届かないので既定の置き場に取る」のどちらかなので、
        // いまの判定が待つなら、既定の置き場に取る判定になるときだけ、それも 1 時間に 1 回だけ試す
        // （その日の上限・失敗の後の間・更新や書き直しの途中に、選んだドライブへ毎分書かない。code.md R12）
        let now = (self.clock)();
        let fallback = (destination.place == Place::Chosen).then(|| {
            let unavailable = Destination {
                place: Place::Default,
                chosen_unavailable: true,
            };
            self.decide(&survey, unavailable, failures)
        });
        if fallback == Some(Decision::Wait(Wait::DoneToday)) {
            // 選んだ置き場が待つ間（その日の上限など）も、次からは目録を読まない（code.md R24）
            seen.done = Some((now, Place::Default));
        }
        let write_test = fallback.is_some_and(|fallback| {
            matches!(decision, Decision::Take(_))
                || (write_test_due(seen.write_tested, now) && matches!(fallback, Decision::Take(_)))
        });
        if write_test {
            seen.write_tested = Some(now);
            let config = self.config.clone();
            let Ok(probed) = tokio::task::spawn_blocking(move || config.destination(true)).await
            else {
                return;
            };
            destination = probed;
            seen.unwritable = probed.place == Place::Default;
            decision = self.decide(&survey, destination, failures);
        }
        let kind = match decision {
            Decision::Take(kind) => kind,
            Decision::Wait(Wait::DoneToday) => {
                seen.done = Some((now, destination.place));
                self.settle_boot_if_idle();
                return;
            }
            Decision::Wait(Wait::NotYetDue) => {
                self.settle_boot_if_idle();
                return;
            }
            Decision::Wait(Wait::Running) => return,
            Decision::Wait(wait) => {
                // log-ok: wait は中身を持たない自分の列挙（待つ理由の名前だけ）
                tracing::debug!(kind = "backup_waiting", reason = ?wait, "今は取らない");
                return;
            }
        };
        // 判定の後に書き直しが握ったら、次の見直しに回す
        let round_started_at = (self.clock)();
        let set = {
            let Ok(_held) = self.lock.try_lock() else {
                return;
            };
            let running = RunningMark::begin(Some(self.progress.clone()), (self.clock)());
            let result = run_to(&self.pool, &self.config, destination, kind, &self.clock).await;
            drop(running);
            match result {
                Ok(set) => Some(set),
                Err(_) => {
                    let at = (self.clock)();
                    let failures = failures.of(destination.place);
                    failures.retain(|f| japan_date(*f) == japan_date(at));
                    failures.push(at);
                    None
                }
            }
            // `_held` is dropped here: uploading must not block backups,
            // maintenance, deletion, or HTTP workers for hours.
        };
        if let Some(sender) = self.sender.clone() {
            let previous_started_at = survey.last_attempt;
            let started_at = set
                .as_ref()
                .map_or(round_started_at, |set| set.manifest.taken_at);
            let clock = clock_decision(started_at, previous_started_at);
            // 取れなかった回は組が無い。置き場のフォルダを組のフォルダとして渡すと、受け手が
            // その親（置き場の 1 つ上）を送り元と取り違える（code.md R70）。
            let (kind, set_dir, verified) = set.map_or(
                (kind, None, false),
                // `run_to` selects the target place.  Reconstructing this
                // from the default config loses chosen-drive rounds.
                |set| {
                    let sets_dir = if set.manifest.place == DEFAULT_MARK {
                        self.config.sets_dir.clone()
                    } else {
                        self.config
                            .chosen
                            .as_ref()
                            .map(|place| place.sets_dir.clone())
                            .unwrap_or_else(|| self.config.sets_dir.clone())
                    };
                    (
                        set.manifest.kind,
                        Some(sets_dir.join(set.name.as_str())),
                        true,
                    )
                },
            );
            let now = (self.clock)();
            drop(tokio::task::spawn_blocking(move || {
                let _ = lock_sender(&sender).receive_at(
                    crate::offsite::sender::BackupNotice {
                        kind,
                        origin: SetOrigin::Scheduled,
                        set_dir,
                        verified,
                        clock,
                        started_at,
                        previous_started_at,
                    },
                    now,
                );
            }));
        }
    }

    /// 切っている拠点内の、始まりの時刻に 1 日 1 回の保持だけの回（D5）。
    /// `controls.json` が壊れていれば、入切を決めずに何もしない（D18）。
    async fn retention_only_due(&self) -> bool {
        let controls = match controls::read_or_default(&self.config.controls_file()) {
            Ok(value) => value,
            Err(_) => return false,
        };
        if controls.local.enabled && controls.offsite.enabled {
            return false;
        }
        let now = (self.clock)();
        let daily = plan::Schedule {
            frequency: plan::Frequency::Daily,
            hour: controls.hour,
            full_weekday: controls.full_weekday,
        };
        let Some(due) = plan::last_due(now, daily, self.config.channel) else {
            return false;
        };
        if japan_date(due) != japan_date(now) {
            return false;
        }
        let config = self.config.clone();
        let local = controls.local.enabled;
        // 送り手が塞がっている間（送り・戻せるかの試し）は保持だけの回を進められない。ここへ入り続けて
        // 拠点内の予定の回まで止めないように、空くまでは「まだ」とする
        let has_sender = self
            .sender
            .as_ref()
            .is_some_and(|sender| try_lock_sender(sender).is_some());
        tokio::task::spawn_blocking(move || {
            if !local {
                return read_status(&config)
                    .last_attempt
                    .is_none_or(|last| last < due);
            }
            // sender が無いと retain_only は last_retention_only を進められない。
            // 拠点外を切っている間にここへ入ると、毎回 review を保持だけで終え、
            // 拠点内の予定の回まで止めてしまう（code.md R10）。
            if config.offsite.repository.is_none() || !has_sender {
                return false;
            }
            crate::offsite::status::read(&config.offsite.state_dir)
                .last_retention_only
                .is_none_or(|last| last < due)
        })
        .await
        .unwrap_or(false)
    }

    fn settle_boot_if_idle(&self) {
        if self.updating() || self.lock.try_lock().is_err() {
            return;
        }
        if let Ok(mut progress) = self.progress.lock() {
            progress.settle();
        }
    }

    /// 組の目録を読まなくても、今は取らないと分かる（目録は原本の一覧を全部持つので、毎分は読まない。
    /// code.md R24）。触れるのは、置き場を選んでいるときの選んだ置き場の印と、選んだ置き場が書けず、既定の置き場にも
    /// 今は取らない（今日の組がある・上限など）ときの試しのファイルだけ。
    async fn nothing_to_do(&self, failures: &mut Failures, seen: &mut Seen) -> Option<Wait> {
        // 試験の差し込みは、組がまだ無いことを置き場で見る
        #[cfg(ashiato_test_build)]
        if self.config.due_now {
            return None;
        }
        let now = (self.clock)();
        let only = |place| Destination {
            place,
            chosen_unavailable: place == Place::Default && self.config.chosen.is_some(),
        };
        // 今日の組は消えないので、同じ日のうちは見直さない。時計が戻ったら数え直す
        let done = seen
            .done
            .filter(|(at, _)| *at <= now && japan_date(*at) == japan_date(now));
        let waits = |place, failures: &mut Failures| match self.decide_from(
            &[],
            &[],
            only(place),
            failures,
        ) {
            Decision::Wait(wait) => Some(wait),
            Decision::Take(_) => None,
        };
        if self.config.chosen.is_none() {
            return if done.is_some() {
                Some(Wait::DoneToday)
            } else {
                waits(Place::Default, failures)
            };
        }
        if matches!(done, Some((_, Place::Chosen))) {
            return Some(Wait::DoneToday);
        }
        // 外した外付けが戻っていれば、その日のうちに取るかを見る（D38）
        let config = self.config.clone();
        let Ok(assumed) =
            tokio::task::spawn_blocking(move || config.destination(false).place).await
        else {
            return None;
        };
        let chosen_wait = waits(Place::Chosen, failures);
        match assumed {
            Place::Default => {
                // 外した外付けが戻ったら、書けるかを見直す
                seen.unwritable = false;
                if done.is_some() {
                    Some(Wait::DoneToday)
                } else {
                    waits(Place::Default, failures)
                }
            }
            // 書けなければ既定の置き場に取ることになるので、そちらも待つ（今日の組がある）か、
            // 試しのファイルをまだ書かないとき
            Place::Chosen if chosen_wait.is_some() => {
                if done.is_some() {
                    Some(Wait::DoneToday)
                } else if let Some(wait) = waits(Place::Default, failures) {
                    Some(match chosen_wait {
                        Some(chosen) if !settles_boot(chosen) => chosen,
                        _ => wait,
                    })
                } else if !write_test_due(seen.write_tested, now) {
                    chosen_wait
                } else {
                    None
                }
            }
            // 取りたいのに書けず、既定の置き場にも今は取らない。書けるようになったかだけを見る
            // （今日の組があれば毎回、既定の置き場が上限や失敗の後の間なら 1 時間に 1 回。D43（仮））
            Place::Chosen
                if seen.unwritable
                    && (done.is_some() || waits(Place::Default, failures).is_some()) =>
            {
                // 既定の置き場に今日の組があれば、選んだ置き場を試せなくても
                // 起動直後の判定待ちは終えられる。試すこと自体は続ける。
                let settled_today = done.is_some();
                if done.is_none() && !write_test_due(seen.write_tested, now) {
                    return Some(Wait::RetryLater);
                }
                seen.write_tested = Some(now);
                let config = self.config.clone();
                let chosen_still_unwritable =
                    tokio::task::spawn_blocking(move || config.destination(true).place)
                        .await
                        .is_ok_and(|place| place == Place::Default);
                // 4 通り: chosen_still_unwritable が false なら、今日の組の有無を
                // 問わず None にして選んだ置き場への回を続ける。true なら、今日の
                // 組ありは DoneToday で起動の待ちを解き、組なしは RetryLater で
                // 次の試しまで回を止める。
                if chosen_still_unwritable {
                    Some(if settled_today {
                        Wait::DoneToday
                    } else {
                        Wait::RetryLater
                    })
                } else {
                    None
                }
            }
            Place::Chosen => None,
        }
    }

    /// `destination` に取る前提の判定。
    fn decide(
        &self,
        survey: &Survey,
        destination: Destination,
        failures: &mut Failures,
    ) -> Decision {
        let sets = match destination.place {
            Place::Default => &survey.default,
            Place::Chosen => &survey.chosen,
        };
        let other_taken = taken_elsewhere(destination, &survey.chosen, survey.last_success);
        self.decide_from(sets, &other_taken, destination, failures)
    }

    /// 置き場の組 `sets` と、ほかに今日の組に数える時刻 `other_taken` からの判定。
    fn decide_from(
        &self,
        sets: &[SetInfo],
        other_taken: &[DateTime<Utc>],
        destination: Destination,
        failures: &mut Failures,
    ) -> Decision {
        let controls = match controls::read_or_default(&self.config.controls_file()) {
            Ok(value) => value,
            Err(_) => return Decision::Wait(Wait::Unreadable),
        };
        if !controls.local.enabled {
            return Decision::Wait(Wait::Disabled);
        }
        let decision = plan::decide_with_schedule_and_change(
            &ScheduleInput {
                now: (self.clock)(),
                channel: self.config.channel,
                sets,
                other_taken,
                booted_at: self.booted_at,
                // 見直しは順に 1 つずつなので、見直しの時に走っている回は無い
                running: false,
                updating: self.updating(),
                rewriting: self.lock.try_lock().is_err(),
                failures: failures.of(destination.place),
            },
            controls.schedule(),
            controls.local.enabled_since,
            controls.schedule_changed_at,
        );
        // 試験の差し込み（Windows の実地の確かめ）: 組がまだ無ければ、時刻と起動の後の待ちを飛ばして取る
        #[cfg(ashiato_test_build)]
        let decision = match decision {
            Decision::Wait(Wait::NotYetDue | Wait::BootDelay)
                if self.config.due_now && sets.is_empty() =>
            {
                Decision::Take(plan::SetKind::Full)
            }
            other => other,
        };
        decision
    }

    /// 更新の途中の印（ST58。`<状態の置き場>\update\state.json`）がある。
    /// 印の有無を確かめられないときは取る（取らない日が続くほうが失う）。
    fn updating(&self) -> bool {
        self.config.update_mark.try_exists().unwrap_or_else(|_| {
            tracing::warn!(
                kind = "backup_update_mark_unreadable",
                "更新の途中の印を確かめられない"
            );
            false
        })
    }
}

/// ST30 の時計の判定を、完全になった回の送信通知へ写す。
pub(crate) fn clock_decision(
    started_at: DateTime<Utc>,
    previous_started_at: Option<DateTime<Utc>>,
) -> crate::offsite::sender::ClockDecision {
    match clock_skip(started_at, previous_started_at) {
        Some(plan::RetentionSkip::ClockAhead) => crate::offsite::sender::ClockDecision::Ahead,
        Some(plan::RetentionSkip::ClockBehind) => crate::offsite::sender::ClockDecision::Behind,
        Some(plan::RetentionSkip::OrderMismatch) | None => {
            crate::offsite::sender::ClockDecision::Normal
        }
    }
}

pub(crate) fn settles_boot(wait: Wait) -> bool {
    matches!(wait, Wait::DoneToday | Wait::NotYetDue)
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    // 回が途中で panic しても「取っています」を下ろす（code.md R52）
    #[test]
    fn ch45_running_mark_is_cleared_when_the_round_panics() {
        let at: DateTime<Utc> = "2026-12-07T18:00:00Z".parse().unwrap();
        let progress: SharedProgress = Arc::new(Mutex::new(BackupProgress::new(at)));
        progress.lock().unwrap().settle();
        let shared = progress.clone();
        let result = std::panic::catch_unwind(move || {
            let _running = RunningMark::begin(Some(shared), at);
            panic!("回の途中で panic した");
        });
        assert!(result.is_err());
        assert!(!progress
            .lock()
            .unwrap()
            .pending(at + chrono::TimeDelta::minutes(1)));
    }

    // 起動の後の再開と試し直しは、回の知らせより前でも、選んだ置き場が読めればそこの組を送る（review R109）
    #[tokio::test]
    async fn st31_offsite_sender_starts_from_the_readable_chosen_place() {
        let site = crate::st30_tests::run::Site::new().await;
        let default = site.config().default_place().dir;
        assert_eq!(offsite_sender_config(&site.config())().sets_dir, default);
        let chosen = site.choose("chosen", "chosen");
        assert_ne!(chosen, default);
        assert_eq!(
            offsite_sender_config(&site.config())().sets_dir,
            chosen,
            "選んだ置き場が読めるのに既定の置き場から送る"
        );
        // 外付けが外れている間は、回が組を書く既定の置き場から送る
        fs::remove_dir_all(&chosen).expect("外付けを外す");
        assert_eq!(offsite_sender_config(&site.config())().sets_dir, default);
    }

    #[tokio::test]
    async fn ch39_progress_chosen_unwritable_with_today_taken_returns_done_today() {
        let site = crate::st30_tests::run::Site::new().await;
        let _taken = site.taken(plan::SetKind::Full).await;
        let chosen = site.choose("chosen", "chosen");
        fs::set_permissions(&chosen, fs::Permissions::from_mode(0o500))
            .expect("選んだ置き場を読取専用にする");
        assert!(
            fs::write(chosen.join("denied"), b"").is_err(),
            "権限で書きを断れない利用者（root）で走っている"
        );

        let now = (site.clock())();
        let schedule = Schedule {
            pool: site.pool.clone(),
            config: site.config(),
            lock: MaintenanceLock::default(),
            clock: site.clock(),
            // 選んだ置き場に今日の組が無いことだけで、通常の判定は取りにいく。
            booted_at: now - chrono::TimeDelta::hours(3),
            progress: Arc::new(Mutex::new(BackupProgress::new(now))),
            sender: None,
            settings_bytes: None,
            sender_outdated: false,
        };
        let mut failures = Failures {
            default: Vec::new(),
            chosen: Vec::new(),
        };
        let mut seen = Seen {
            done: Some((now, Place::Default)),
            unwritable: true,
            ..Seen::default()
        };

        assert_eq!(
            schedule.nothing_to_do(&mut failures, &mut seen).await,
            Some(Wait::DoneToday)
        );
        assert_eq!(seen.write_tested, Some(now));
        fs::set_permissions(&chosen, fs::Permissions::from_mode(0o700))
            .expect("選んだ置き場の書込権を戻す");
    }

    #[tokio::test]
    async fn ch45_schedule_runs_local_retention_only_at_the_daily_start_time() {
        let site = crate::st30_tests::run::Site::new().await;
        std::fs::create_dir_all(site.path("state/backups/sets")).unwrap();
        let config = site.config();
        let mut controls = controls::Controls::default();
        controls.local.enabled = false;
        controls::write(&config.controls_file(), &controls).unwrap();
        let now = (site.clock())();
        let schedule = Schedule {
            pool: site.pool.clone(),
            config,
            lock: MaintenanceLock::default(),
            clock: site.clock(),
            booted_at: now - chrono::TimeDelta::hours(3),
            progress: Arc::new(Mutex::new(BackupProgress::new(now))),
            sender: None,
            settings_bytes: None,
            sender_outdated: false,
        };

        schedule
            .review(
                &mut Failures {
                    default: Vec::new(),
                    chosen: Vec::new(),
                },
                &mut Seen::default(),
            )
            .await;

        assert_eq!(site.status().last_attempt, Some(now));
        assert_eq!(site.status().last_retention_only.unwrap().at, now);
    }

    #[tokio::test]
    async fn ch45_schedule_without_sender_does_not_block_local_backup_with_retention_only() {
        let site = crate::st30_tests::run::Site::new().await;
        let mut config = site.config();
        // ASHIATO_OFFSITE_URL があっても送り手を作れなかった場合を再現する。
        config.offsite.repository = Some("rest:http://example.invalid/repository".to_owned());
        let mut controls = controls::Controls::default();
        controls.offsite.enabled = false;
        controls::write(&config.controls_file(), &controls).unwrap();
        let now = (site.clock())();
        let schedule = Schedule {
            pool: site.pool.clone(),
            config,
            lock: MaintenanceLock::default(),
            clock: site.clock(),
            booted_at: now - chrono::TimeDelta::hours(3),
            progress: Arc::new(Mutex::new(BackupProgress::new(now))),
            sender: None,
            settings_bytes: None,
            sender_outdated: false,
        };

        assert!(!schedule.retention_only_due().await);
    }

    #[tokio::test]
    async fn ch45_schedule_recovered_chosen_place_takes_once_before_next_due() {
        // Scenario: 12 時間ごとの予定で外付けが戻ると、次の予定の時刻より前に選んだ置き場へ 1 回だけ取る
        let site = crate::st30_tests::run::Site::new().await;
        let chosen = site.choose("chosen", "chosen");
        let unplugged = site.path("unplugged");
        fs::rename(chosen.parent().unwrap().parent().unwrap(), &unplugged).unwrap();

        let config = site.config();
        let controls = controls::Controls {
            frequency: plan::Frequency::Every12h,
            hour: 3,
            ..Default::default()
        };
        controls::write(&config.controls_file(), &controls).unwrap();

        site.set_now("2026-11-30T03:00:30+09:00".parse().unwrap());
        run::run_to(
            &site.pool,
            &config,
            Destination {
                place: Place::Default,
                chosen_unavailable: true,
            },
            plan::SetKind::Full,
            &site.clock(),
        )
        .await
        .unwrap();

        fs::rename(&unplugged, chosen.parent().unwrap().parent().unwrap()).unwrap();
        site.set_now("2026-11-30T09:00:30+09:00".parse().unwrap());
        let chosen_sets = run::scan_sets(&chosen).unwrap().sets;
        let decision = plan::decide_with_schedule(
            &plan::ScheduleInput {
                now: site.clock()(),
                channel: Channel::Official,
                sets: &chosen_sets
                    .iter()
                    .map(CompletedSet::info)
                    .collect::<Vec<_>>(),
                other_taken: &[],
                booted_at: site.clock()() - chrono::TimeDelta::minutes(11),
                running: false,
                updating: false,
                rewriting: false,
                failures: &[],
            },
            controls.schedule(),
            None,
        );
        assert!(matches!(decision, Decision::Take(_)), "{decision:?}");

        let recovered = run::run_to(
            &site.pool,
            &config,
            Destination {
                place: Place::Chosen,
                chosen_unavailable: false,
            },
            match decision {
                Decision::Take(kind) => kind,
                Decision::Wait(_) => unreachable!(),
            },
            &site.clock(),
        )
        .await
        .unwrap();
        assert_eq!(run::scan_sets(&chosen).unwrap().sets.len(), 1);

        site.set_now("2026-11-30T14:59:30+09:00".parse().unwrap());
        let recovered_info = vec![recovered.info()];
        assert_eq!(
            plan::decide_with_schedule(
                &plan::ScheduleInput {
                    now: site.clock()(),
                    channel: Channel::Official,
                    sets: &recovered_info,
                    other_taken: &[],
                    booted_at: site.clock()() - chrono::TimeDelta::minutes(11),
                    running: false,
                    updating: false,
                    rewriting: false,
                    failures: &[],
                },
                controls.schedule(),
                None,
            ),
            Decision::Wait(Wait::DoneToday)
        );
    }

    #[tokio::test]
    async fn ch45_schedule_disabled_controls_are_wired_to_decision() {
        // Scenario: 切っている間は予定の時刻に達しても組を取らない
        let site = crate::st30_tests::run::Site::new().await;
        let config = site.config();
        let mut controls = controls::Controls::default();
        controls.local.enabled = false;
        controls::write(&config.controls_file(), &controls).unwrap();
        let now = (site.clock())();
        let schedule = Schedule {
            pool: site.pool.clone(),
            config,
            lock: MaintenanceLock::default(),
            clock: site.clock(),
            booted_at: now - chrono::TimeDelta::hours(3),
            progress: Arc::new(Mutex::new(BackupProgress::new(now))),
            sender: None,
            settings_bytes: None,
            sender_outdated: false,
        };
        let mut failures = Failures {
            default: Vec::new(),
            chosen: Vec::new(),
        };
        assert_eq!(
            schedule.decide_from(
                &[],
                &[],
                Destination {
                    place: Place::Default,
                    chosen_unavailable: false,
                },
                &mut failures,
            ),
            Decision::Wait(Wait::Disabled)
        );
    }

    #[tokio::test]
    async fn ch45_schedule_unreadable_controls_are_wired_to_decision() {
        let site = crate::st30_tests::run::Site::new().await;
        let config = site.config();
        fs::create_dir_all(config.controls_file().parent().unwrap()).unwrap();
        fs::write(config.controls_file(), b"{").unwrap();
        let now = (site.clock())();
        let schedule = Schedule {
            pool: site.pool.clone(),
            config,
            lock: MaintenanceLock::default(),
            clock: site.clock(),
            booted_at: now,
            progress: Arc::new(Mutex::new(BackupProgress::new(now))),
            sender: None,
            settings_bytes: None,
            sender_outdated: false,
        };
        let mut failures = Failures {
            default: Vec::new(),
            chosen: Vec::new(),
        };
        assert_eq!(
            schedule.decide_from(
                &[],
                &[],
                Destination {
                    place: Place::Default,
                    chosen_unavailable: false,
                },
                &mut failures,
            ),
            Decision::Wait(Wait::Unreadable)
        );
    }

    /// 送り手を持ったまま落ちた後も、待たずに取れる。
    #[tokio::test]
    async fn try_lock_sender_survives_a_poisoned_lock() {
        let site = crate::st30_tests::run::Site::new().await;
        let sender = Arc::new(Mutex::new(
            crate::offsite::sender::Sender::new(offsite_sender_config(&site.config())()).unwrap(),
        ));
        let broken = sender.clone();
        let _ = std::thread::spawn(move || {
            let _held = broken.lock().unwrap();
            panic!("送り手を持ったまま落ちる");
        })
        .join();
        assert!(sender.is_poisoned());
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = done.send(try_lock_sender(&sender).is_some());
        });
        assert_eq!(
            finished.recv_timeout(std::time::Duration::from_secs(10)),
            Ok(true)
        );
    }

    /// 拠点外だけを切っていて送り手が塞がっていても（戻せるかの試し）、拠点内の予定の回は取る。保持は空いてから。
    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn review_takes_the_local_round_while_the_sender_is_busy() {
        let site = crate::st30_tests::run::Site::new().await;
        let mut settings = site.settings();
        for (name, value) in [
            ("ASHIATO_OFFSITE_URL", "rest:http://127.0.0.1:1/r"),
            ("ASHIATO_OFFSITE_PASSWORD", "rest-pw"),
        ] {
            settings.insert(name.into(), value.into());
        }
        let config = site.config_for(ashiato_build_stamp::Channel::Official, &settings);
        let mut switches = controls::Controls::default();
        switches.offsite.enabled = false;
        controls::write(&config.controls_file(), &switches).unwrap();
        site.set_now(crate::st30_tests::sched::jst("2026-12-01T04:00:00"));
        let sender = Arc::new(Mutex::new(
            crate::offsite::sender::Sender::new(offsite_sender_config(&config)()).unwrap(),
        ));
        let now = (site.clock())();
        let schedule = Schedule {
            pool: site.pool.clone(),
            config: config.clone(),
            lock: MaintenanceLock::default(),
            clock: site.clock(),
            booted_at: now - chrono::TimeDelta::hours(3),
            progress: Arc::new(Mutex::new(BackupProgress::new(now))),
            sender: Some(sender.clone()),
            settings_bytes: None,
            sender_outdated: false,
        };
        let mut failures = Failures {
            default: Vec::new(),
            chosen: Vec::new(),
        };
        let busy = sender.lock().unwrap();
        schedule.review(&mut failures, &mut Seen::default()).await;
        assert_eq!(
            sets_in(&config.default_place()).len(),
            1,
            "拠点内の回を取る"
        );
        assert!(!schedule.retention_only_due().await);
        drop(busy);
        // 取れた回の知らせが、空いた直後に少しの間だけ送り手を使う
        let mut due = false;
        for _ in 0..100 {
            due = schedule.retention_only_due().await;
            if due {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert!(due, "空いたら保持の回");
    }

    /// 送り手が長く塞がっていても（送り・戻せるかの試し）、設定の読み直しは待たない。空いたら渡す。
    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn reload_settings_does_not_wait_for_a_busy_sender() {
        let _lock = crate::st55_tests::env_lock();
        let _env = crate::st55_tests::EnvRestore::save(&["ASHIATO_SETTINGS_PATH"]);
        let site = crate::st30_tests::run::Site::new().await;
        let settings = site.path("server.json");
        std::env::set_var("ASHIATO_SETTINGS_PATH", &settings);
        let config = site.config();
        let sender = Arc::new(Mutex::new(
            crate::offsite::sender::Sender::new(offsite_sender_config(&config)()).unwrap(),
        ));
        let now = (site.clock())();
        let mut schedule = Schedule {
            pool: site.pool.clone(),
            config,
            lock: MaintenanceLock::default(),
            clock: site.clock(),
            booted_at: now,
            progress: Arc::new(Mutex::new(BackupProgress::new(now))),
            sender: Some(sender.clone()),
            settings_bytes: None,
            sender_outdated: false,
        };
        fs::write(&settings, serde_json::to_vec(&site.settings()).unwrap()).unwrap();

        let busy = sender.lock().unwrap();
        tokio::time::timeout(
            std::time::Duration::from_secs(20),
            schedule.reload_settings(),
        )
        .await
        .expect("塞がった送り手を待った");
        assert!(schedule.sender_outdated);
        drop(busy);
        schedule.reload_settings().await;
        assert!(!schedule.sender_outdated);
    }
}
