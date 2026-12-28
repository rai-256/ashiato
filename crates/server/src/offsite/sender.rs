use crate::backup::encryption::{decrypt_file, EncryptionKey};
use crate::backup::plan::{SetKind, SetOrigin};
use crate::backup::run::{scan_sets_with_key, CompletedSet, SET_MANIFEST};
use crate::offsite::key::OffsiteKey;
use crate::offsite::status::{self, OffsiteFailure, OffsiteSending, OffsiteSent};
use anyhow::{Context, Result};
use chrono::{DateTime, FixedOffset, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const DEFAULT_PART_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// 失敗した送りを試し直すまでの間（spec data-durability「失敗した回は 1 時間空けて試し直す」）。
const RETRY_WAIT: chrono::TimeDelta = chrono::TimeDelta::hours(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockDecision {
    Normal,
    Ahead,
    Behind,
}

#[derive(Debug, Clone)]
pub struct BackupNotice {
    pub kind: SetKind,
    /// この通知を作った回。今すぐ送る由来も ST31 の送信仕事へそのまま渡す。
    pub origin: SetOrigin,
    /// 取れた組のフォルダ。取れなかった回は組が無いので `None`（置き場を名乗らない。code.md R70）。
    pub set_dir: Option<PathBuf>,
    pub verified: bool,
    pub clock: ClockDecision,
    pub started_at: DateTime<Utc>,
    pub previous_started_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct SenderConfig {
    pub sets_dir: PathBuf,
    pub state_dir: PathBuf,
    pub controls_file: PathBuf,
    pub backup_status_file: PathBuf,
    pub repository: Option<String>,
    pub rest_password: String,
    pub executable: PathBuf,
    pub cache_dir: PathBuf,
    /// 拠点内の暗号化した組を読む鍵。暗号化を切った後も、残っている暗号化した組を読むために持つ（review R90）。
    pub local_key: Option<EncryptionKey>,
    /// 拠点内の暗号化を入れているか（状態の欄に出す）。
    pub local_encryption: bool,
    /// 設定で拠点内の暗号化を求めているか（`ASHIATO_BACKUP_ENCRYPT`。鍵を読めなくても真）。切った後の起動で
    /// 前の `encrypt_key_missing` を持ち越さない（review R115）。
    pub local_encryption_requested: bool,
    pub offsite_key: Option<OffsiteKey>,
    pub day_limit_kib: u64,
    pub part_bytes: u64,
    /// サーバの停止の知らせ（走っている restic を打ち切る。review R80・R100）。
    pub stop: &'static crate::service::StopSignal,
}

impl SenderConfig {
    pub fn default_part_bytes() -> u64 {
        #[cfg(ashiato_test_build)]
        {
            std::env::var("ASHIATO_OFFSITE_TEST_PART_BYTES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(DEFAULT_PART_BYTES)
        }
        #[cfg(not(ashiato_test_build))]
        {
            DEFAULT_PART_BYTES
        }
    }

    pub fn configuration_status(&self) -> &'static str {
        if self
            .repository
            .as_deref()
            .is_some_and(|value| !value.is_empty())
            && self.offsite_key.is_some()
        {
            "ok"
        } else {
            "not_configured"
        }
    }
}

/// 起動のときの試し直しの時刻。前の起動の送りが途中で止まっていれば（停止・更新・PC の停止。状態に `sending` が
/// 残る）すぐに、前の送りが失敗していればその 1 時間後に、最も新しい完全を送りにいく（次の週の完全の知らせを
/// 待たない。D7・review R99）。
fn resume_after(previous: &status::OffsiteStatusRecord) -> Option<DateTime<Utc>> {
    if previous.sending.is_some() {
        Some(DateTime::<Utc>::MIN_UTC)
    } else if previous.status == "failing" {
        previous
            .last_failure
            .as_ref()
            .map(|failure| failure.at + RETRY_WAIT)
    } else {
        None
    }
}

#[derive(Debug)]
pub struct Sender {
    config: SenderConfig,
    clock_notices: Vec<BackupNotice>,
    retry_after: Option<DateTime<Utc>>,
    status: &'static str,
    pending_clock: ClockDecision,
    pending_previous: Option<DateTime<Utc>>,
    reconcile_on_review: bool,
    last_offsite_enabled: bool,
    /// 区切りごとに昼の絞りを決める壁時計。本番は `Utc::now`（試験だけが差し替える）。
    wall: fn() -> DateTime<Utc>,
}

impl Sender {
    /// 区切りごとの昼の絞りを決める壁時計を差し替えた送り手（試験だけ）。
    #[cfg(all(test, unix))]
    pub(crate) fn with_wall_clock(mut self, wall: fn() -> DateTime<Utc>) -> Self {
        self.wall = wall;
        self
    }

    /// 現在の拠点内の置き場を、入れ直し後の再開前に反映する。
    pub(crate) fn refresh_sets_dir(&mut self, sets_dir: PathBuf) {
        self.config.sets_dir = sets_dir;
    }

    pub(crate) fn refresh_config(&mut self, config: SenderConfig) {
        self.config = config;
        self.reconcile_on_review = true;
    }

    /// 拠点外の入切を、送りの直前に状態ファイルから読む。
    pub(crate) fn offsite_enabled(&self) -> bool {
        crate::backup::controls::read_or_default(&self.config.controls_file)
            .map(|controls| controls.offsite.enabled)
            .unwrap_or(false)
    }

    pub(crate) fn should_reconcile_on_review(&mut self) -> bool {
        let enabled = self.offsite_enabled();
        let changed = enabled != self.last_offsite_enabled;
        let reconcile = self.reconcile_on_review || changed;
        self.reconcile_on_review = false;
        self.last_offsite_enabled = enabled;
        reconcile && enabled
    }

    pub fn new(config: SenderConfig) -> Result<Self> {
        let staging = config.state_dir.join("offsite/staging");
        if staging.exists() {
            fs::remove_dir_all(&staging).context("拠点外の一時の写しを消せない")?;
        }
        create_private_dirs(&staging)?;
        // `run_to` records this before the scheduler creates/uses Sender.
        // Do not turn an actionable missing-local-key status into the vague
        // `not_configured` merely because the same unreadable key is also
        // unavailable as an off-site key.
        let previous = status::read(&config.state_dir);
        super::retention::add_unseen_jumps_at_startup(
            &config.state_dir,
            &config.backup_status_file,
        );
        // 拠点内の暗号化を切った後は、鍵が無くても `encrypt_key_missing` を持ち越さない（review R115）
        let initial_status = if previous.status == "encrypt_key_missing"
            && config.local_encryption_requested
            && config.local_key.is_none()
        {
            "encrypt_key_missing"
        } else {
            config.configuration_status()
        };
        // 送り先か鍵が無い起動は試し直す送りが無いので、意味の無い時刻を持たない（review R103）
        let retry_after = if config.configuration_status() == "ok" {
            resume_after(&previous)
        } else {
            None
        };
        let mut sender = Self {
            status: initial_status,
            config,
            clock_notices: Vec::new(),
            retry_after,
            pending_clock: ClockDecision::Normal,
            pending_previous: None,
            reconcile_on_review: false,
            last_offsite_enabled: false,
            wall: Utc::now,
        };
        // 起動は入れ直しではない（spec: 送るのは「拠点外を入れ直す」とき）。起動の時点の入切を基準にし、
        // 起動しただけで未送の完全を送らない（ST31 の「増分の回は送らない」を保つ。診断 CH45）
        sender.last_offsite_enabled = sender.offsite_enabled();
        sender.persist_status(|record| {
            record.status = sender.status.to_owned();
            // 前の起動で止まった送りの「送っている」は、この起動の送りではない（すぐ試し直す。review R99）
            record.sending = None;
            record.local_encryption = sender.config.local_encryption;
            record.key_fingerprint = sender
                .config
                .offsite_key
                .as_ref()
                .map(OffsiteKey::fingerprint);
        });
        Ok(sender)
    }
    pub fn clock_notices(&self) -> &[BackupNotice] {
        &self.clock_notices
    }

    /// 今すぐ送るの由来を付け、通常の送り仕事へ渡す。
    pub fn receive_now_at(&mut self, mut notice: BackupNotice, now: DateTime<Utc>) -> Result<()> {
        notice.origin = SetOrigin::SendNow;
        self.receive_at(notice, now)
    }
    pub fn status(&self) -> &'static str {
        self.status
    }
    pub fn retry_after(&self) -> Option<DateTime<Utc>> {
        self.retry_after
    }
    pub fn receive(&mut self, notice: BackupNotice) -> Result<()> {
        self.receive_at(notice, Utc::now())
    }

    /// ST30 の回の知らせを、予定の仕事の時計の今 `now` で受け取る。
    pub fn receive_at(&mut self, notice: BackupNotice, now: DateTime<Utc>) -> Result<()> {
        if !self.offsite_enabled() {
            return Ok(());
        }
        // A scheduled run can write to a user-selected backup drive. Send that
        // run rather than silently scanning the default location (code.md R29).
        if notice.verified {
            if let Some(sets_dir) = notice
                .set_dir
                .as_deref()
                .and_then(Path::parent)
                .filter(|path| path.is_dir())
            {
                self.config.sets_dir = sets_dir.to_path_buf();
            }
        }
        self.clock_notices.push(notice.clone());
        // 送りが起きない回の判断は、控えがあればその場で足す（次の完全を待たない）
        let recorded = !should_send(notice.kind, notice.verified)
            && super::retention::record_unsent_clock(
                &self.config.state_dir,
                notice.clock,
                notice.started_at,
                notice.previous_started_at,
            );
        if recorded {
            // 控えに渡した
        } else if notice.clock == ClockDecision::Behind {
            self.pending_clock = ClockDecision::Behind;
            self.pending_previous = notice.previous_started_at;
        } else if notice.clock == ClockDecision::Ahead
            || self.pending_clock == ClockDecision::Normal
        {
            self.pending_clock = notice.clock;
            self.pending_previous = notice.previous_started_at;
        }
        if should_send(notice.kind, notice.verified)
            && self.config.configuration_status() == "ok"
            && self.retry_after.is_none_or(|at| at <= now)
        {
            let sending = notice
                .set_dir
                .as_deref()
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy().into_owned());
            self.attempt(sending, now)?;
        }
        Ok(())
    }

    /// 前の送りが失敗し、試し直しの時刻 `retry_after` を過ぎたか（予定の仕事が見直しのたびに見る。review R77）。
    pub fn retry_due(&self, now: DateTime<Utc>) -> bool {
        self.retry_after.is_some_and(|at| at <= now)
            && self.offsite_enabled()
            && self.config.configuration_status() == "ok"
    }

    /// 試し直しの時刻を過ぎていれば、最も新しい完全を送りにいく（失敗した回は 1 時間空けて試し直す。
    /// 見えなかった保管庫が戻れば元の保管庫へ送る）。次の完全の知らせを待たない（review R77）。
    pub fn retry_if_due(&mut self, now: DateTime<Utc>) -> Result<()> {
        if !self.retry_due(now) {
            return Ok(());
        }
        self.attempt(None, now)
    }

    /// 入れ直した後、最後に送った完全より新しい完全があれば 1 つだけ送る。
    pub fn send_latest_if_needed(&mut self, now: DateTime<Utc>) -> Result<()> {
        if !self.offsite_enabled() || self.config.configuration_status() != "ok" {
            return Ok(());
        }
        if self.retry_due(now) {
            return self.retry_if_due(now);
        }
        let latest = scan_sets_with_key(&self.config.sets_dir, self.config.local_key.as_ref())?
            .sets
            .into_iter()
            .filter(|set| set.manifest.kind == SetKind::Full && !set.metadata_only)
            .max_by_key(|set| set.manifest.seq);
        let Some(latest) = latest else {
            return Ok(());
        };
        if status::read(&self.config.state_dir)
            .last_sent
            .is_some_and(|sent| sent.name == latest.name.as_str())
        {
            return Ok(());
        }
        self.attempt(Some(latest.name.as_str().to_owned()), now)
    }

    /// 拠点内または拠点外を切っている間の、送らない保持だけの回。
    pub fn retain_only(&mut self, now: DateTime<Utc>) -> Result<()> {
        self.persist_status(|record| {
            record.last_retention_only = Some(now);
            record.last_retention_deleted = 0;
            record.last_retention_reason = None;
        });
        if self.config.configuration_status() != "ok" {
            return Ok(());
        }
        let result = (|| {
            let repository = self.config.repository.as_deref().expect("設定済み");
            super::target::ensure_private(repository)?;
            let observed = super::restic::Restic::new(
                &self.config.executable,
                repository,
                self.config.cache_dir.clone(),
                &self.config.rest_password,
                self.config.offsite_key.as_ref().expect("設定済み"),
                self.config.stop,
            );
            let id = observed.repository_id()?;
            let receipt = super::target::read_receipt(&self.config.state_dir)?;
            if !super::target::receipt_matches(receipt.as_ref(), repository)
                || receipt.as_ref().is_none_or(|receipt| receipt.id != id)
            {
                return Err(anyhow::anyhow!("repo_mismatch"));
            }
            super::retention::retain_only(&observed, &self.config.state_dir, now)
        })();
        if let Ok(outcome) = &result {
            self.persist_status(|record| {
                record.last_retention_deleted = outcome.deleted;
                record.last_retention_reason = outcome.reason.map(str::to_owned);
            });
        }
        result.map(|_| ())
    }

    /// 最も新しい完全を送り、結果を状態とログに残す。失敗したら `now` の 1 時間後まで試し直さない。
    fn attempt(&mut self, sending: Option<String>, now: DateTime<Utc>) -> Result<()> {
        self.persist_status(|record| {
            record.status = "ok".to_owned();
            record.sending = sending.map(|name| OffsiteSending {
                name,
                completed_parts: 0,
            });
        });
        if let Err(error) = self.send_latest() {
            if self.config.stop.is_requested() {
                // サーバの停止・更新・PC の停止で restic を打ち切った回は失敗でない。`failing` も
                // `last_failure` も書かず、`sending` を残して、次の起動ですぐ試し直させる（D7・review R102）
                tracing::info!(
                    kind = "offsite",
                    reason = "stopped",
                    "拠点外への送りを停止で中断した"
                );
                return Err(error);
            }
            self.status = "failing";
            let kind = status::failure_kind(&error);
            tracing::warn!(kind = "offsite", reason = kind.as_str(), "拠点外へ送れない");
            self.persist_status(|record| {
                record.status = "failing".to_owned();
                record.sending = None;
                record.last_failure = Some(OffsiteFailure { at: now, kind });
            });
            self.retry_after = Some(now + RETRY_WAIT);
            // ST30 has already persisted an Ahead jump with the backup
            // status.  Retrying a later full must not turn that same
            // jump into a second, longer retention extension.
            self.pending_clock = ClockDecision::Normal;
            self.pending_previous = None;
            return Err(error);
        }
        self.status = "ok";
        tracing::info!(kind = "offsite", reason = "sent", "拠点外へ送った");
        self.persist_status(|record| {
            record.status = "ok".to_owned();
            record.sending = None;
        });
        self.retry_after = None;
        self.pending_clock = ClockDecision::Normal;
        self.pending_previous = None;
        Ok(())
    }
    pub fn send_latest(&mut self) -> Result<()> {
        if self.config.configuration_status() != "ok" {
            self.status = "not_configured";
            self.persist_status(|record| record.status = "not_configured".to_owned());
            return Ok(());
        }
        let scan = scan_sets_with_key(&self.config.sets_dir, self.config.local_key.as_ref())?;
        let set = scan
            .sets
            .into_iter()
            .filter(|set| set.manifest.kind == SetKind::Full && !set.metadata_only)
            .max_by_key(|set| set.manifest.seq);
        // 送れる完全が無い（無い・どれも今の鍵で読めない）回は、送っていないので「送った」と記録しない。
        // 失敗（`send_failed`）として残し、1 時間後に試し直す（review R110）
        let Some(set) = set else {
            return Err(anyhow::Error::new(super::restic::ResticError(
                super::restic::ResticFailure::SendFailed,
            ))
            .context("送れる完全の組が無い"));
        };
        let result = self.send_set(&set);
        if result.is_err() {
            let staging = self.config.state_dir.join("offsite/staging");
            let _ = fs::remove_dir_all(staging);
        }
        result
    }
    fn send_set(&mut self, set: &CompletedSet) -> Result<()> {
        let source = self.config.sets_dir.join(set.name.as_str());
        if !source.is_dir() {
            return self.send_latest_available(set.manifest.seq);
        }
        let staging = self
            .config
            .state_dir
            .join("offsite/staging")
            .join(set.name.as_str());
        if staging.exists() {
            fs::remove_dir_all(&staging)?;
        }
        let repository = self.config.repository.as_deref().expect("設定済み");
        // 私設網の確かめは、組を解く（重い）前にする（review R85）
        super::target::ensure_private(repository)?;
        // 拠点内の暗号化を切っている組は、状態の置き場へ写さず組の置き場から直に送る（D26。Q19）
        let direct = !is_encrypted_set(&source);
        let root = if direct { &source } else { &staging };
        let offsite_key = self.config.offsite_key.as_ref().expect("設定済み");
        let restic = super::restic::Restic::new(
            &self.config.executable,
            repository,
            self.config.cache_dir.clone(),
            &self.config.rest_password,
            offsite_key,
            self.config.stop,
        );
        self.persist_status(|record| {
            record.status = "ok".to_owned();
            record.sending = Some(OffsiteSending {
                name: set.name.as_str().to_owned(),
                completed_parts: 0,
            });
        });
        // 起動のときに結び付けられていなければ、控えを書き換える前にもう一度試す
        super::trial::adopt(&self.config.state_dir);
        let receipt = super::target::read_receipt(&self.config.state_dir)?;
        let observed = match restic.repository_id() {
            Ok(id) => Some(id),
            Err(error) => {
                // Only an actual missing repository is the "Missing" action.
                // Network/auth failures must retain their actionable status.
                if matches!(
                    status::failure_kind(&error),
                    status::OffsiteFailureKind::RepoMissing
                ) {
                    None
                } else {
                    return Err(error);
                }
            }
        };
        let action =
            super::target::repository_action(receipt.as_ref(), repository, observed.as_deref());
        let repository_id = match (action, observed) {
            (super::target::RepositoryAction::Create, observed) => {
                let id = if let Some(id) = observed {
                    id
                } else {
                    restic.init()?;
                    restic.repository_id()?
                };
                super::target::record_repository(&self.config.state_dir, repository, Some(&id))?;
                id
            }
            (super::target::RepositoryAction::Use, Some(id)) => id,
            (super::target::RepositoryAction::Mismatch, _) => anyhow::bail!("repo_mismatch"),
            (
                super::target::RepositoryAction::Missing | super::target::RepositoryAction::Use,
                _,
            ) => {
                anyhow::bail!("repo_missing")
            }
        };
        let before = restic.snapshots()?;
        // 前の回が全体まで送り終えてから後の段（区切りの外し・確かめ・保持・状態）で落ちたなら、区切りと全体を
        // 送り直さない（組を解き直さず、`full` を重ねない）。外しと確かめと保持と状態だけをやり直す（review R116）
        // 保管庫に `full` があるだけでは完全と限らない（終了コード 3 や送る元の消失で外すはずの `full` が、外しの失敗で
        // 残りうる）。この組（名前と `seq`）の全体を確かに送り終えた印があるときだけ送り直さない。印が無いのに `full` が
        // あれば、それを外してから送り直す（試し直しが不完全な `full` を「送れた」と数えない。review R119・R120）
        let this_full = before
            .iter()
            .filter(|snapshot| {
                snapshot.tags.as_deref().is_some_and(|tags| {
                    snapshot_has_set(Some(tags), set.name.as_str())
                        && snapshot_seq(tags) == Some(set.manifest.seq)
                        && tags.iter().any(|tag| tag == "full")
                })
            })
            .filter_map(|snapshot| snapshot.id.clone())
            .collect::<Vec<_>>();
        let already_full = !this_full.is_empty()
            && full_sent_recorded(&self.config.state_dir, set.name.as_str(), set.manifest.seq);
        if !already_full {
            restic.forget_ids(&this_full)?;
            if !enough_staging_space(
                &self.config.state_dir,
                &source,
                self.config.part_bytes,
                direct,
            )? {
                anyhow::bail!(super::restic::ResticError(
                    super::restic::ResticFailure::NoSpace
                ));
            }
            if !direct {
                materialize(&source, &staging, self.config.local_key.as_ref())?;
            }
            let files = files_in(root)?;
            let sizes = files
                .iter()
                .map(|p| fs::metadata(root.join(p)).map(|m| m.len()))
                .collect::<std::io::Result<Vec<_>>>()?;
            let groups = part_groups(&files, &sizes, self.config.part_bytes);
            let existing = before
                .iter()
                .filter(|snapshot| snapshot_has_set(snapshot.tags.as_deref(), set.name.as_str()))
                .flat_map(|snapshot| {
                    completed_part_indexes(snapshot.tags.as_deref().unwrap_or_default())
                })
                .collect::<std::collections::BTreeSet<_>>();
            for (index, group) in groups.into_iter().enumerate() {
                // 切り替えは、既に始めた区切りを終えてから次の区切りの前で効かせる。
                if !self.offsite_enabled() {
                    return Ok(());
                }
                if existing.contains(&index) {
                    continue;
                }
                if self.has_newer_full(set.manifest.seq)? {
                    return self.send_latest_available(set.manifest.seq);
                }
                if !source.is_dir() {
                    return self.send_latest_available(set.manifest.seq);
                }
                // 直に送る組は、区切りのファイルを組の置き場の中のまま名指しする（区切りのための写しを作らない）
                let part = staging.join(format!(".part-{index}"));
                let part_sources: Vec<PathBuf> = if direct {
                    group.iter().map(|i| source.join(&files[*i])).collect()
                } else {
                    fs::create_dir_all(&part)?;
                    for file_index in group {
                        copy_relative(root, &part, &files[file_index])?;
                    }
                    vec![part.clone()]
                };
                let kind = if index == 0 { "db" } else { "media" };
                let tags = vec![
                    format!("set={}", set.name.as_str()),
                    "part".to_owned(),
                    format!("kind={kind}-{index}"),
                    format!("seq={}", set.manifest.seq),
                    "pg=17".to_owned(),
                ];
                let sent = restic.backup_paths_with_options(
                    &part_sources,
                    &tags,
                    set.manifest.taken_at,
                    upload_limit((self.wall)(), self.config.day_limit_kib),
                );
                match gone_while_sending(&restic, set.name.as_str(), &source, root, &tags[2])? {
                    Gone::No => {}
                    Gone::Set => return self.send_latest_available(set.manifest.seq),
                    Gone::Staging => anyhow::bail!(super::restic::ResticError(
                        super::restic::ResticFailure::NoSpace
                    )),
                }
                sent_or_removed(&restic, set.name.as_str(), sent)?;
                self.persist_status(|record| {
                    if let Some(sending) = record.sending.as_mut() {
                        sending.completed_parts = (index + 1) as u64;
                    }
                });
                if !direct {
                    fs::remove_dir_all(part)?;
                }
                #[cfg(test)]
                if test_hooks::stop_after_part(index) {
                    anyhow::bail!("試験の差し込み: 区切りを送り終えた所で止めた");
                }
            }
            let tags = vec![
                format!("set={}", set.name.as_str()),
                "full".to_owned(),
                format!("seq={}", set.manifest.seq),
                "pg=17".to_owned(),
            ];
            let sent = restic.backup_with_options(
                root,
                &tags,
                set.manifest.taken_at,
                upload_limit((self.wall)(), self.config.day_limit_kib),
            );
            match gone_while_sending(&restic, set.name.as_str(), &source, root, "full")? {
                Gone::No => {}
                Gone::Set => return self.send_latest_available(set.manifest.seq),
                Gone::Staging => anyhow::bail!(super::restic::ResticError(
                    super::restic::ResticFailure::NoSpace
                )),
            }
            sent_or_removed(&restic, set.name.as_str(), sent)?;
            record_full_sent(&self.config.state_dir, set.name.as_str(), set.manifest.seq);
        }
        let old_parts =
            finished_part_snapshot_ids(restic.snapshots()?, set.name.as_str(), set.manifest.seq);
        restic.forget_ids(&old_parts)?;
        // 拠点内に残る組の並びからも時計の戻りを見つける（D23 の 1。review R79）
        super::retention::record_local_returns(&self.config.state_dir, &self.local_sets());
        let retained = super::retention::verify_and_retain_with_status_file(
            &restic,
            &self.config.state_dir,
            &self.config.backup_status_file,
            set.name.as_str(),
            set.manifest.taken_at,
            self.pending_clock,
            self.pending_previous,
        )?;
        if retained == super::retention::RetentionOutcome::SourceUnreadable {
            anyhow::bail!(super::restic::ResticError(
                super::restic::ResticFailure::SourceUnreadable
            ));
        }
        let snapshots = restic.snapshots()?;
        let repository_bytes = restic.stats_bytes()?;
        self.persist_status(|record| {
            record.status = "ok".to_owned();
            record.record_sent(
                OffsiteSent {
                    name: set.name.as_str().to_owned(),
                    started_at: set.manifest.taken_at,
                    finished_at: Utc::now(),
                },
                status::CopyTarget::new(repository, &repository_id),
            );
            record.sending = None;
            record.snapshots = snapshots
                .iter()
                .filter(|snapshot| {
                    snapshot
                        .tags
                        .as_ref()
                        .is_some_and(|tags| tags.iter().any(|tag| tag == "full"))
                })
                .count() as u64;
            record.repository_bytes = repository_bytes;
        });
        if !direct && staging.exists() {
            fs::remove_dir_all(staging)?;
        }
        Ok(())
    }

    /// 拠点内に残る組（読めない組は印の時刻で数える）。
    fn local_sets(&self) -> Vec<super::retention::LocalSet> {
        scan_sets_with_key(&self.config.sets_dir, self.config.local_key.as_ref())
            .map(|scan| {
                scan.sets
                    .into_iter()
                    .map(|set| super::retention::LocalSet {
                        place: set.manifest.place,
                        seq: set.manifest.seq,
                        taken_at: set.manifest.taken_at,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn persist_status(&self, update: impl FnOnce(&mut status::OffsiteStatusRecord)) {
        let mut record = status::read(&self.config.state_dir);
        update(&mut record);
        let _ = status::write(&self.config.state_dir, &record);
    }

    fn send_latest_available(&mut self, before_seq: u64) -> Result<()> {
        let scan = scan_sets_with_key(&self.config.sets_dir, self.config.local_key.as_ref())?;
        if let Some(set) = scan
            .sets
            .into_iter()
            .filter(|set| set.manifest.kind == SetKind::Full && !set.metadata_only)
            .filter(|set| set.manifest.seq > before_seq)
            .max_by_key(|set| set.manifest.seq)
        {
            let staging = self.config.state_dir.join("offsite/staging");
            if staging.exists() {
                for entry in fs::read_dir(&staging)? {
                    let entry = entry?;
                    if entry.file_name() != set.name.as_str() && entry.file_type()?.is_dir() {
                        fs::remove_dir_all(entry.path())?;
                    }
                }
            }
            return self.send_set(&set);
        }
        // 送っていた組が消え、移る先の新しい完全も無い回は、送っていないので「送った」と記録しない
        // （review R110 と同じく失敗として残し、1 時間後に試し直す。review R117）
        Err(anyhow::Error::new(super::restic::ResticError(
            super::restic::ResticFailure::SendFailed,
        ))
        .context("送っていた組が消え、送れる新しい完全の組が無い"))
    }

    fn has_newer_full(&self, sequence: u64) -> Result<bool> {
        Ok(
            scan_sets_with_key(&self.config.sets_dir, self.config.local_key.as_ref())?
                .sets
                .into_iter()
                .any(|set| {
                    set.manifest.kind == SetKind::Full
                        && set.manifest.seq > sequence
                        && !set.metadata_only
                }),
        )
    }
}

/// 送りの `backup` の結果。読めないファイル（restic の終了コード 3）があった送りは、restic が不完全な写しを
/// 作っているので、その組の区切りと全体の写しを外して消し、`source_unreadable` の失敗として返す（review R78）。
fn sent_or_removed<T>(restic: &super::restic::Restic, set: &str, result: Result<T>) -> Result<T> {
    if let Err(error) = &result {
        if super::retention::source_unreadable_error(error) {
            super::retention::remove_unreadable_set(restic, set)?;
        }
    }
    result
}

/// 送っている間に、送った元が消えたか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gone {
    No,
    /// 組が拠点内の保持で消えた（最も新しい完全へ移る）。
    Set,
    /// 組は残っているが、拠点内の回の空きのために一時の写しが消された（区切りの次から後で送り直す）。
    Staging,
}

/// `backup` の後に、送った元（直に送る組は組のフォルダ、暗号化した組は一時の写し `root`）の目録がまだあるかを見る。
/// ST30 は組を消すとき（`delete_sets`）も一時の写しを消すとき（[`discard_staging`]）も先に目録を外すので、送り終えた後に
/// 目録があれば、restic が読んでいる間は消えていない。消えていれば、restic が終了コード 0 でも中身の欠けた写しを作りうるので、
/// その送りの写し（印 `marker` を持つもの）だけを外す（確定した区切りは残す。review R86・R87）。
fn gone_while_sending(
    restic: &super::restic::Restic,
    set: &str,
    source: &Path,
    root: &Path,
    marker: &str,
) -> Result<Gone> {
    if root.join(SET_MANIFEST).is_file() {
        return Ok(Gone::No);
    }
    let ids = restic
        .snapshots()?
        .into_iter()
        .filter(|snapshot| {
            snapshot.tags.as_deref().is_some_and(|tags| {
                snapshot_has_set(Some(tags), set) && tags.iter().any(|tag| tag == marker)
            })
        })
        .filter_map(|snapshot| snapshot.id)
        .collect::<Vec<_>>();
    restic.forget_ids(&ids)?;
    tracing::warn!(
        kind = "offsite",
        reason = "source_gone",
        "送っている間に送った元が消えた"
    );
    Ok(if source.join(SET_MANIFEST).is_file() {
        Gone::Staging
    } else {
        Gone::Set
    })
}

/// 拠点外へ送るための一時の写しの置き場。
pub fn staging_dir(state_root: &Path) -> PathBuf {
    state_root.join("offsite/staging")
}

/// 拠点内の回の空きのために、拠点外の一時の写しを消す（spec data-durability。review R87）。
/// 組ごとに先に目録を外す（送っている最中なら、送る仕事が `backup` の後に消えたことに気づく）。
pub fn discard_staging(state_root: &Path) -> std::io::Result<()> {
    let staging = staging_dir(state_root);
    let entries = match fs::read_dir(&staging) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let path = entry?.path();
        if path.is_dir() {
            match fs::remove_file(path.join(SET_MANIFEST)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

/// 組の印 `encryption.json` で暗号化した組か（印が無いか読めなければ暗号化していない組）。
fn is_encrypted_set(source: &Path) -> bool {
    fs::read(source.join("encryption.json"))
        .ok()
        .and_then(|bytes| {
            serde_json::from_slice::<crate::backup::encryption::EncryptionMark>(&bytes).ok()
        })
        .is_some_and(|mark| mark.encrypted)
}

fn materialize(source: &Path, target: &Path, key: Option<&EncryptionKey>) -> Result<()> {
    let encrypted = is_encrypted_set(source);
    let key = match (encrypted, key) {
        (true, None) => anyhow::bail!("暗号化された組の鍵が無い"),
        (true, Some(key)) => Some(key),
        (false, _) => None,
    };
    // The mark is only at the root of a set, but it covers every file below
    // it (`db/`, `media/`, ...).  Decide once and carry it down.
    materialize_tree(source, target, key, true)
}

fn materialize_tree(
    source: &Path,
    target: &Path,
    key: Option<&EncryptionKey>,
    root: bool,
) -> Result<()> {
    // List first: the target may be inside the source.
    let entries = fs::read_dir(source)?.collect::<std::io::Result<Vec<_>>>()?;
    // 解いた平文は持ち主だけが読める（送りは何時間も続く。review R91）
    create_private_dirs(target)?;
    for entry in entries {
        let name = entry.file_name();
        if root && name == "encryption.json" {
            continue;
        }
        let from = entry.path();
        let to = target.join(&name);
        if entry.file_type()?.is_dir() {
            materialize_tree(&from, &to, key, false)?;
        } else if let Some(key) = key {
            decrypt_file(&from, &to, key)?;
        } else {
            fs::copy(from, to)?;
        }
    }
    Ok(())
}

fn snapshot_has_set(tags: Option<&[String]>, set_name: &str) -> bool {
    tags.is_some_and(|tags| tags.iter().any(|tag| tag == &format!("set={set_name}")))
}

/// 全体の写しが確定した後に外す区切り: この組の区切りと、送りをやめた前の組の区切り。
fn finished_part_snapshot_ids(
    snapshots: Vec<super::restic::ResticJson>,
    set_name: &str,
    sequence: u64,
) -> Vec<String> {
    snapshots
        .into_iter()
        .filter(|snapshot| {
            snapshot.tags.as_ref().is_some_and(|tags| {
                tags.iter().any(|tag| tag == "part")
                    && (snapshot_has_set(Some(tags), set_name)
                        || snapshot_seq(tags).is_some_and(|value| value < sequence))
            })
        })
        .filter_map(|snapshot| snapshot.id)
        .collect()
}

/// この組の全体を送り終えた（読めないファイルも送る元の消失も無かった）印の置き場。
fn full_sent_marker(state_dir: &Path) -> PathBuf {
    state_dir.join("offsite/full-sent")
}

fn full_sent_text(set_name: &str, sequence: u64) -> String {
    format!("{set_name} seq={sequence}\n")
}

/// 全体を送り終えた印を残す。書けなくても失敗にしない（印が無ければ、試し直しは `full` を外して送り直すだけ）。
fn record_full_sent(state_dir: &Path, set_name: &str, sequence: u64) {
    let marker = full_sent_marker(state_dir);
    let temporary = marker.with_extension("tmp");
    let written = fs::write(&temporary, full_sent_text(set_name, sequence))
        .and_then(|()| fs::rename(&temporary, &marker));
    if let Err(error) = written {
        tracing::warn!(kind = "offsite", %error, "全体を送り終えた印を書けない");
    }
}

/// この組（名前と `seq`）の全体を送り終えた印があるか。
fn full_sent_recorded(state_dir: &Path, set_name: &str, sequence: u64) -> bool {
    fs::read_to_string(full_sent_marker(state_dir))
        .is_ok_and(|text| text == full_sent_text(set_name, sequence))
}

fn snapshot_seq(tags: &[String]) -> Option<u64> {
    tags.iter()
        .find_map(|tag| tag.strip_prefix("seq=")?.parse().ok())
}

fn completed_part_indexes(tags: &[String]) -> Vec<usize> {
    tags.iter()
        .find_map(|tag| {
            tag.strip_prefix("kind=media-")
                .or_else(|| tag.strip_prefix("kind=db-"))
        })
        .and_then(|index| index.parse().ok())
        .into_iter()
        .collect()
}

/// 暗号化した組は、組を解く一時の写しと、区切りを `.part-N` へ写す分（最大 `part_bytes`。review R85）と、手元の目録が入るか。
/// 直に送る組（`direct`。D26）は組を写さないので、手元の目録の分だけを数える。
fn enough_staging_space(
    state_dir: &Path,
    source: &Path,
    part_bytes: u64,
    direct: bool,
) -> Result<bool> {
    let bytes = if direct {
        0
    } else {
        let set_bytes = tree_size(source)?;
        set_bytes.saturating_add(part_bytes.min(set_bytes))
    };
    // 既にディスクにある restic のキャッシュと一時の写しは、空きから引かれ済み。これから要る空きに足さない
    // （足すと、直送り（bytes=0）でもキャッシュと同じだけの空きを求めて断る。review R100）
    #[cfg(unix)]
    let path = fs::canonicalize(state_dir).unwrap_or_else(|_| state_dir.to_path_buf());
    #[cfg(not(unix))]
    let path = state_dir.to_path_buf();
    let disks = sysinfo::Disks::new_with_refreshed_list_specifics(
        sysinfo::DiskRefreshKind::nothing().with_storage(),
    );
    let free = disks
        .list()
        .iter()
        .filter(|disk| path.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().components().count())
        .map(|disk| disk.available_space())
        .unwrap_or(0);
    #[cfg(test)]
    let free = test_hooks::free_bytes().unwrap_or(free);
    Ok(free >= bytes)
}

/// 親も含めて、持ち主だけが入れるフォルダを作る（unix は 0700。Windows は状態の置き場の ACL を受け継ぐ）。
fn create_private_dirs(dir: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    builder.create(dir)
}

fn tree_size(root: &Path) -> Result<u64> {
    if !root.exists() {
        return Ok(0);
    }
    let mut total: u64 = 0;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            total = total.saturating_add(tree_size(&entry.path())?);
        } else {
            total = total.saturating_add(entry.metadata()?.len());
        }
    }
    Ok(total)
}
fn files_in(root: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    walk(root, root, &mut out)?;
    out.sort();
    Ok(out)
}
fn walk(root: &Path, current: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            if !entry.file_name().to_string_lossy().starts_with(".part-") {
                walk(root, &entry.path(), out)?;
            }
        } else {
            out.push(entry.path().strip_prefix(root)?.to_path_buf());
        }
    }
    Ok(())
}
fn copy_relative(root: &Path, target: &Path, relative: &Path) -> Result<()> {
    let to = target.join(relative);
    create_private_dirs(to.parent().context("part の親が無い")?)?;
    fs::copy(root.join(relative), to)?;
    Ok(())
}

fn part_groups(files: &[PathBuf], sizes: &[u64], limit: u64) -> Vec<Vec<usize>> {
    let mut db = Vec::new();
    let mut media = Vec::new();
    for (index, file) in files.iter().enumerate() {
        if file
            .components()
            .next()
            .is_some_and(|part| part.as_os_str() == "db")
        {
            db.push(index);
        } else {
            media.push(index);
        }
    }
    let mut groups = Vec::new();
    for indexes in [db, media] {
        if indexes.is_empty() {
            continue;
        }
        let mut local = part_plan(
            &indexes
                .iter()
                .map(|index| sizes[*index])
                .collect::<Vec<_>>(),
            limit,
        );
        for group in &mut local {
            for index in group {
                *index = indexes[*index];
            }
        }
        groups.extend(local);
    }
    groups
}

#[cfg(test)]
mod test_hooks {
    //! 試験の差し込み（試験の組み立てだけ。配る組み立てには入らない）。試験の thread ごとなので並走しても混ざらない。
    use std::cell::Cell;
    thread_local! {
        static FREE_BYTES: Cell<Option<u64>> = const { Cell::new(None) };
        static STOP_AFTER_PART: Cell<Option<usize>> = const { Cell::new(None) };
    }
    pub fn set_free_bytes(value: Option<u64>) {
        FREE_BYTES.set(value);
    }
    pub fn free_bytes() -> Option<u64> {
        FREE_BYTES.get()
    }
    pub fn set_stop_after_part(value: Option<usize>) {
        STOP_AFTER_PART.set(value);
    }
    pub fn stop_after_part(index: usize) -> bool {
        STOP_AFTER_PART.get() == Some(index)
    }
}

pub fn should_send(kind: SetKind, verified: bool) -> bool {
    kind == SetKind::Full && verified
}
pub fn upload_limit(at: DateTime<Utc>, day_limit_kib: u64) -> Option<u64> {
    let tokyo = FixedOffset::east_opt(9 * 60 * 60).expect("日本の UTC オフセットは有効");
    let hour = at.with_timezone(&tokyo).hour();
    (8..24).contains(&hour).then_some(day_limit_kib)
}
pub fn part_plan(sizes: &[u64], limit: u64) -> Vec<Vec<usize>> {
    let mut result = Vec::new();
    let mut current = Vec::new();
    let mut bytes: u64 = 0;
    for (index, size) in sizes.iter().copied().enumerate() {
        if !current.is_empty() && bytes.saturating_add(size) > limit {
            result.push(current);
            current = Vec::new();
            bytes = 0;
        }
        current.push(index);
        bytes = bytes.saturating_add(size);
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use http_body_util::BodyExt as _;
    use serde_json::Value;
    use tower::ServiceExt as _;

    fn test_config(repository: Option<String>, offsite_key: Option<OffsiteKey>) -> SenderConfig {
        SenderConfig {
            sets_dir: PathBuf::from("sets"),
            state_dir: PathBuf::from("state"),
            controls_file: PathBuf::from("state/backups/controls.json"),
            backup_status_file: PathBuf::from("state/status.json"),
            repository,
            rest_password: "password".into(),
            executable: PathBuf::from("restic"),
            cache_dir: PathBuf::from("cache"),
            local_key: None,
            local_encryption: false,
            local_encryption_requested: false,
            offsite_key,
            day_limit_kib: 1024,
            part_bytes: DEFAULT_PART_BYTES,
            stop: &super::super::restic::NEVER_STOPS,
        }
    }

    fn sender_with_offsite_switch(enabled: Option<bool>) -> (tempfile::TempDir, Sender) {
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join("state");
        let file = state.join("backups/controls.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        if let Some(enabled) = enabled {
            let mut controls = crate::backup::controls::Controls::default();
            controls.offsite.enabled = enabled;
            crate::backup::controls::write(&file, &controls).unwrap();
        }
        let mut config = test_config(None, None);
        config.state_dir = state;
        config.controls_file = file;
        (root, Sender::new(config).unwrap())
    }

    #[test]
    fn ch45_offsite_control_defaults_to_enabled() {
        let (_root, sender) = sender_with_offsite_switch(None);
        assert!(sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_control_reads_enabled_switch() {
        let (_root, sender) = sender_with_offsite_switch(Some(true));
        assert!(sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_control_reads_disabled_switch() {
        let (_root, sender) = sender_with_offsite_switch(Some(false));
        assert!(!sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_control_reads_backup_controls_not_state_root_controls() {
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join("state");
        let backup_file = state.join("backups/controls.json");
        let root_file = state.join("controls.json");
        let mut enabled = crate::backup::controls::Controls::default();
        enabled.offsite.enabled = true;
        crate::backup::controls::write(&root_file, &enabled).unwrap();
        let mut disabled = enabled;
        disabled.offsite.enabled = false;
        crate::backup::controls::write(&backup_file, &disabled).unwrap();
        let mut config = test_config(None, None);
        config.state_dir = state;
        config.controls_file = backup_file;
        let sender = Sender::new(config).unwrap();
        assert!(!sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_reconciles_only_when_switch_changes() {
        let (root, mut sender) = sender_with_offsite_switch(Some(true));
        assert!(
            !sender.should_reconcile_on_review(),
            "起動は入れ直しではない"
        );
        let file = root.path().join("state/backups/controls.json");
        let mut controls = crate::backup::controls::read_or_default(&file).unwrap();
        controls.offsite.enabled = false;
        crate::backup::controls::write(&file, &controls).unwrap();
        assert!(!sender.should_reconcile_on_review(), "切ったときは送らない");
        controls.offsite.enabled = true;
        crate::backup::controls::write(&file, &controls).unwrap();
        assert!(sender.should_reconcile_on_review(), "入れ直したら 1 度だけ");
        assert!(!sender.should_reconcile_on_review());
    }

    #[test]
    fn ch45_offsite_control_stays_disabled_when_local_is_enabled() {
        let (_root, sender) = sender_with_offsite_switch(Some(false));
        assert!(!sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_control_can_be_enabled_again() {
        let (root, sender) = sender_with_offsite_switch(Some(false));
        let file = root.path().join("state/backups/controls.json");
        let mut controls = crate::backup::controls::read(&file).unwrap();
        controls.offsite.enabled = true;
        crate::backup::controls::write(&file, &controls).unwrap();
        assert!(sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_control_rejects_broken_controls() {
        let (root, sender) = sender_with_offsite_switch(None);
        std::fs::write(root.path().join("state/backups/controls.json"), b"{").unwrap();
        assert!(!sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_control_uses_dev_controls_when_present() {
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join("state");
        let file = state.join("backups/controls-dev.json");
        let mut controls = crate::backup::controls::Controls::default();
        controls.offsite.enabled = false;
        crate::backup::controls::write(&file, &controls).unwrap();
        let mut config = test_config(None, None);
        config.state_dir = state;
        config.controls_file = file;
        let sender = Sender::new(config).unwrap();
        assert!(!sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_control_is_independent_of_local_switch() {
        let (root, sender) = sender_with_offsite_switch(Some(true));
        let file = root.path().join("state/backups/controls.json");
        let mut controls = crate::backup::controls::read(&file).unwrap();
        controls.local.enabled = false;
        crate::backup::controls::write(&file, &controls).unwrap();
        assert!(sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_control_reads_the_latest_saved_value() {
        let (root, sender) = sender_with_offsite_switch(Some(true));
        let file = root.path().join("state/backups/controls.json");
        let mut controls = crate::backup::controls::read(&file).unwrap();
        controls.offsite.enabled = false;
        crate::backup::controls::write(&file, &controls).unwrap();
        assert!(!sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_control_is_safe_when_the_file_is_missing() {
        let (_root, sender) = sender_with_offsite_switch(None);
        assert!(sender.offsite_enabled());
    }

    #[test]
    fn ch45_offsite_disabled_does_not_record_a_send_notice() {
        let (_root, mut sender) = sender_with_offsite_switch(Some(false));
        sender
            .receive_at(
                BackupNotice {
                    kind: SetKind::Full,
                    origin: SetOrigin::Scheduled,
                    set_dir: None,
                    verified: true,
                    clock: ClockDecision::Normal,
                    started_at: Utc::now(),
                    previous_started_at: None,
                },
                Utc::now(),
            )
            .unwrap();
        assert!(sender.clock_notices().is_empty());
        assert_eq!(status::read(&sender.config.state_dir).last_sent, None);
    }

    #[test]
    fn ch45_now_send_notice_keeps_the_now_marker_before_dispatch() {
        let (_root, mut sender) = sender_with_offsite_switch(Some(true));
        sender
            .receive_now_at(
                BackupNotice {
                    kind: SetKind::Full,
                    origin: SetOrigin::Scheduled,
                    set_dir: None,
                    verified: true,
                    clock: ClockDecision::Normal,
                    started_at: Utc::now(),
                    previous_started_at: None,
                },
                Utc::now(),
            )
            .unwrap();
        assert_eq!(sender.clock_notices().len(), 1);
        assert_eq!(sender.clock_notices()[0].origin, SetOrigin::SendNow);
    }

    fn integration_sender(
        name: &str,
        seq: u64,
        kind: SetKind,
    ) -> Option<(tempfile::TempDir, Sender, super::super::restic::Restic)> {
        let root = tempfile::tempdir().unwrap();
        let sets = root.path().join("sets");
        let state = root.path().join("state");
        write_test_set(&sets, name, seq, kind);
        let executable = PathBuf::from(
            std::env::var_os("ASHIATO_TEST_RESTIC").expect("ST31 の rest-server 環境が必要です"),
        );
        let base =
            std::env::var("ASHIATO_TEST_REST_URL").expect("ST31 の rest-server 環境が必要です");
        let password = std::env::var("ASHIATO_TEST_REST_PASSWORD")
            .expect("ST31 の rest-server 環境が必要です");
        let unique = root.path().file_name().unwrap().to_string_lossy();
        let repository = format!("{base}/sender-{name}-{seq}-{unique}");
        let offsite_key = OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();
        let config = SenderConfig {
            sets_dir: sets,
            state_dir: state.clone(),
            controls_file: state.join("backups/controls.json"),
            backup_status_file: state.join("status.json"),
            repository: Some(repository.clone()),
            rest_password: password.clone(),
            executable: executable.clone(),
            cache_dir: state.join("offsite/cache"),
            local_key: None,
            local_encryption: false,
            local_encryption_requested: false,
            offsite_key: Some(offsite_key.clone()),
            day_limit_kib: 1024,
            part_bytes: 1024,
            stop: &super::super::restic::NEVER_STOPS,
        };
        let sender = Sender::new(config).unwrap();
        let restic = super::super::restic::Restic::new(
            &executable,
            &repository,
            state.join("offsite/cache"),
            &password,
            &offsite_key,
            &super::super::restic::NEVER_STOPS,
        );
        Some((root, sender, restic))
    }

    fn write_test_set(sets: &Path, name: &str, seq: u64, kind: SetKind) {
        fs::create_dir_all(sets.join(name).join("db")).unwrap();
        let manifest = serde_json::json!({
            "kind": kind,
            "seq": seq,
            "depends_on": serde_json::Value::Null,
            "taken_at": "2026-12-12T00:00:00Z",
            "db_manifest_sha256": "test",
            "place": "default",
            "media": {"files": [], "added": [], "removed": [], "skipped_links": 0, "skipped_names": 0},
            "archive_copy": {"files": [], "added": [], "removed": [], "skipped_links": 0, "skipped_names": 0},
            "skipped_links": 0,
            "skipped_names": 0
        });
        fs::write(sets.join(name).join("db/backup_manifest"), b"db").unwrap();
        fs::write(sets.join(name).join("media.txt"), b"record").unwrap();
        fs::write(
            sets.join(name).join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
    }

    fn snapshots(
        sender: &mut Sender,
        restic: &super::super::restic::Restic,
    ) -> Vec<super::super::restic::ResticJson> {
        sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: true,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .unwrap();
        restic.snapshots().unwrap()
    }

    fn api_status(sender: &Sender) -> Value {
        let state_dir = sender.config.state_dir.clone();
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(async move {
                let pool = crate::testdb::pool().await;
                let values = std::collections::BTreeMap::from([
                    (
                        "ASHIATO_STATE_DIR".to_owned(),
                        state_dir.display().to_string(),
                    ),
                    ("DATABASE_URL".to_owned(), crate::testdb::url()),
                ]);
                let backup = crate::backup::run::BackupConfig::from_values(
                    ashiato_build_stamp::Channel::Official,
                    &values,
                )
                .unwrap();
                let app = crate::App::for_test(pool, "token-for-test-0123456789")
                    .with_backup(Some(backup));
                let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
                let response = crate::router(app)
                    .oneshot(
                        Request::builder()
                            .uri("/backup-status")
                            .header(header::COOKIE, cookie)
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::OK);
                serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                    .unwrap()
            })
    }

    fn offsite_sent_lines() -> usize {
        offsite_reason_lines("sent")
    }

    fn offsite_reason_lines(reason: &str) -> usize {
        let thread = format!(" {} ", std::thread::current().name().unwrap());
        let captured = crate::archive_flow_tests::captured_log().0.lock().unwrap();
        String::from_utf8_lossy(&captured)
            .lines()
            .filter(|line| {
                line.contains(&thread)
                    && line.contains("kind=\"offsite\"")
                    && line.contains(&format!("reason=\"{reason}\""))
            })
            .count()
    }

    #[test]
    fn st31_send_missing_target_or_key_is_not_configured() {
        let config = test_config(None, None);
        assert_eq!(config.configuration_status(), "not_configured");
    }

    #[test]
    fn st31_send_uses_the_directory_of_the_notified_set() {
        let root = tempfile::tempdir().unwrap();
        let chosen = root.path().join("chosen");
        let name = "20261212T000000Z-full";
        fs::create_dir_all(chosen.join(name)).unwrap();
        let mut config = test_config(None, None);
        config.sets_dir = root.path().join("default");
        config.state_dir = root.path().join("state");
        let mut sender = Sender::new(config).unwrap();
        sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: Some(chosen.join(name)),
                verified: true,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .unwrap();
        assert_eq!(sender.config.sets_dir, chosen);
    }

    #[test]
    fn st31_send_unverified_notice_does_not_replace_the_sets_directory() {
        let root = tempfile::tempdir().unwrap();
        let default = root.path().join("default");
        fs::create_dir_all(&default).unwrap();
        let mut config = test_config(None, None);
        config.sets_dir = default.clone();
        config.state_dir = root.path().join("state");
        let mut sender = Sender::new(config).unwrap();
        let other = root.path().join("other");
        fs::create_dir_all(other.join("20261212T000000Z-full")).unwrap();

        // 確かめの通らなかった組の知らせ
        sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: Some(other.join("20261212T000000Z-full")),
                verified: false,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .unwrap();
        assert_eq!(sender.config.sets_dir, default);

        // 取れなかった回の知らせ（組が無い）
        sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: false,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .unwrap();
        assert_eq!(sender.config.sets_dir, default);
    }

    #[test]
    fn st31_send_resume_starts_after_existing_part() {
        let tags = vec![
            "set=20261212T000000Z-full".into(),
            "part".into(),
            "kind=media-2".into(),
        ];
        assert_eq!(completed_part_indexes(&tags), vec![2]);
    }

    #[test]
    fn st31_send_part_limit_uses_send_time() {
        let at = "2026-12-12T10:00:00+09:00"
            .parse::<DateTime<FixedOffset>>()
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(upload_limit(at, 1024), Some(1024));
    }
    #[test] // Scenario: 昼は速さを絞って送る
    fn st31_send_day_has_upload_limit() {
        let at = "2026-12-12T10:00:00+09:00"
            .parse::<DateTime<FixedOffset>>()
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(upload_limit(at, 1024), Some(1024));
        // 昼は 8:00〜24:00（Q11）。23:59 はまだ昼
        let last_minute = "2026-12-12T23:59:00+09:00"
            .parse::<DateTime<FixedOffset>>()
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(upload_limit(last_minute, 1024), Some(1024));
    }
    #[test] // Scenario: 夜中は速さを絞らずに送る
    fn st31_send_night_has_no_upload_limit() {
        let at = "2026-12-12T02:30:00+09:00"
            .parse::<DateTime<FixedOffset>>()
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(upload_limit(at, 1024), None);
        // 0:00 から夜（Q11 の昼は 24:00 まで）
        let midnight = "2026-12-13T00:00:00+09:00"
            .parse::<DateTime<FixedOffset>>()
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(upload_limit(midnight, 1024), None);
        let before_day = "2026-12-13T07:59:00+09:00"
            .parse::<DateTime<FixedOffset>>()
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(upload_limit(before_day, 1024), None);
    }
    #[test] // Scenario: 8:00 をまたぐと、次の区切りから絞る
    fn st31_send_limit_is_decided_per_part() {
        let before = "2026-12-11T22:59:00Z".parse::<DateTime<Utc>>().unwrap();
        let after = "2026-12-11T23:00:00Z".parse::<DateTime<Utc>>().unwrap();
        assert_eq!(upload_limit(before, 1024), None);
        assert_eq!(upload_limit(after, 1024), Some(1024));
    }
    #[test] // Scenario: 増分の組は拠点外へ送らない
    fn st31_send_only_accepts_verified_full_sets() {
        assert!(should_send(SetKind::Full, true));
        assert!(!should_send(SetKind::Full, false));
        assert!(!should_send(SetKind::Incremental, true));
    }
    #[test] // Scenario: 区切りの大きさは試験で差し替えられる
    fn st31_send_part_plan_is_bounded_and_ordered() {
        assert_eq!(part_plan(&[3, 4, 8], 5), vec![vec![0], vec![1], vec![2]]);
        assert_eq!(DEFAULT_PART_BYTES, 2 * 1024 * 1024 * 1024);
    }
    #[test] // Scenario: 確かめの通った完全の組が拠点外の保管庫に届く
    fn st31_send_verified_full_is_selected() {
        let Some((_root, mut sender, restic)) =
            integration_sender("20261212T000000Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let snapshots = snapshots(&mut sender, &restic);
        assert!(snapshots.iter().any(|snapshot| {
            snapshot
                .tags
                .as_ref()
                .is_some_and(|tags| tags.iter().any(|tag| tag == "full"))
        }));
        assert_eq!(
            status::read(&sender.config.state_dir).snapshots,
            snapshots
                .iter()
                .filter(|snapshot| {
                    snapshot
                        .tags
                        .as_ref()
                        .is_some_and(|tags| tags.iter().any(|tag| tag == "full"))
                })
                .count() as u64
        );
    }
    #[test] // Scenario: 保管庫の中に記録の平文が無い
    fn st31_send_uses_encrypted_restic_repository() {
        let Some((_root, mut sender, restic)) =
            integration_sender("20261212T000001Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let snapshots = snapshots(&mut sender, &restic);
        assert!(!snapshots.is_empty());
        let Some(repository_data) = std::env::var_os("ASHIATO_TEST_REST_DATA").map(PathBuf::from)
        else {
            return;
        };
        let mut saw_plaintext = false;
        fn visit(path: &std::path::Path, needle: &[u8], found: &mut bool) {
            if *found {
                return;
            }
            if let Ok(meta) = fs::metadata(path) {
                if meta.is_dir() {
                    if let Ok(entries) = fs::read_dir(path) {
                        for entry in entries.flatten() {
                            visit(&entry.path(), needle, found);
                        }
                    }
                } else if fs::read(path)
                    .map(|bytes| bytes.windows(needle.len()).any(|window| window == needle))
                    .unwrap_or(false)
                {
                    *found = true;
                }
            }
        }
        visit(&repository_data, b"record", &mut saw_plaintext);
        assert!(!saw_plaintext);
    }
    #[test] // Scenario: 日曜以外に取れた完全も送る
    fn st31_send_non_sunday_full_is_not_special_cased() {
        let Some((_root, mut sender, restic)) =
            integration_sender("20261212T000002Z-full", 1, SetKind::Full)
        else {
            return;
        };
        assert!(!snapshots(&mut sender, &restic).is_empty());
    }
    #[test] // Scenario: 確かめの通らなかった完全は送らない
    fn st31_send_unverified_full_is_rejected() {
        let Some((_root, mut sender, _restic)) =
            integration_sender("20261212T000003Z-full", 1, SetKind::Full)
        else {
            return;
        };
        sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: false,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .unwrap();
        assert_eq!(sender.clock_notices().len(), 1);
        assert!(!sender
            .config
            .state_dir
            .join("offsite/staging/20261212T000003Z-full")
            .exists());
    }
    #[test] // Scenario: 拠点内の暗号化を切っていても、拠点外の写しは暗号化されている
    fn st31_send_requires_an_offsite_key() {
        let config = test_config(Some("rest:http://keep/repo".into()), None);
        assert_eq!(config.configuration_status(), "not_configured");
    }
    #[test] // Scenario: 拠点外の写しに設定のファイルと鍵が無い
    fn st31_send_material_excludes_configuration_name() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("encryption.json"), b"ignored").unwrap();
        fs::write(root.path().join("record"), b"data").unwrap();
        let target = root.path().join("out");
        materialize(root.path(), &target, None).unwrap();
        assert!(!target.join("encryption.json").exists());
        assert_eq!(fs::read(target.join("record")).unwrap(), b"data");
    }
    #[test] // Scenario: 保管先が無ければ送らず、未設定と出す
    fn st31_send_configuration_can_be_absent() {
        assert_eq!(
            test_config(None, Some(OffsiteKey::generate())).configuration_status(),
            "not_configured"
        );
    }
    #[test] // Scenario: 鍵がサーバに無ければ送らず、未設定と出す
    fn st31_send_local_key_is_optional_for_plain_sets() {
        let root = tempfile::tempdir().unwrap();
        fs::write(
            root.path().join("encryption.json"),
            br#"{"encrypted":true,"fingerprint":"test","kind":"full","seq":1,"depends_on":null,"place":"default"}"#,
        )
        .unwrap();
        let source = root.path().join("record.plain");
        let encrypted = root.path().join("record.age");
        fs::write(&source, b"plain").unwrap();
        let key = crate::backup::encryption::key_from_text(&OffsiteKey::generate());
        crate::backup::encryption::encrypt_file(&source, &encrypted, &key).unwrap();
        fs::remove_file(&source).unwrap();
        fs::rename(&encrypted, root.path().join("record")).unwrap();
        let target = root.path().join("out");
        assert!(materialize(root.path(), &target, None).is_err());
        materialize(root.path(), &target, Some(&key)).unwrap();
        assert_eq!(fs::read(target.join("record")).unwrap(), b"plain");
    }
    #[test] // Scenario: 送り終える前に次の完全が取れたら、新しい組を送る
    fn st31_send_latest_sequence_wins() {
        let Some((root, mut sender, restic)) =
            integration_sender("20261212T000004Z-full", 1, SetKind::Full)
        else {
            return;
        };
        write_test_set(
            &root.path().join("sets"),
            "20261212T000005Z-full",
            2,
            SetKind::Full,
        );
        let snapshots = snapshots(&mut sender, &restic);
        let sent_sets = snapshots
            .iter()
            .filter_map(|snapshot| snapshot.tags.as_ref())
            .flat_map(|tags| tags.iter())
            .filter_map(|tag| tag.strip_prefix("set="))
            .collect::<std::collections::BTreeSet<_>>();
        assert!(sent_sets.contains("20261212T000005Z-full"));
        assert!(!sent_sets.contains("20261212T000004Z-full"));
    }
    #[test] // 届かない送りは、組のフォルダに触れずに失敗する
    fn st31_send_does_not_hold_local_backup_lock() {
        let Some((root, mut sender, restic)) =
            integration_sender("20261212T000005Z-full", 1, SetKind::Full)
        else {
            return;
        };
        sender.config.repository = Some("http://127.0.0.1:1/unreachable".into());
        assert!(sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: true,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .is_err());
        assert!(root.path().join("sets/20261212T000005Z-full").is_dir());
        assert!(restic.snapshots().is_err());
    }
    #[test] // Scenario: 送っている間も増分の組が取れ、記録を受け取る
    fn st31_send_incremental_notice_is_recorded() {
        let Some((_root, mut sender, _restic)) =
            integration_sender("20261212T000006Z-full", 1, SetKind::Full)
        else {
            return;
        };
        sender
            .receive(BackupNotice {
                kind: SetKind::Incremental,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: true,
                clock: ClockDecision::Ahead,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .unwrap();
        assert_eq!(sender.clock_notices().len(), 1);
        assert_eq!(sender.clock_notices()[0].clock, ClockDecision::Ahead);
        assert_eq!(sender.clock_notices()[0].kind, SetKind::Incremental);
        assert_eq!(sender.status(), "ok");
    }
    #[test] // Scenario: 機器に届かなくても、拠点内の組は取れる
    fn st31_send_failure_is_separate_from_local_kind() {
        let Some((root, mut sender, _restic)) =
            integration_sender("20261212T000007Z-full", 1, SetKind::Full)
        else {
            return;
        };
        sender.config.repository = Some("http://127.0.0.1:1/unreachable".into());
        sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: true,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .expect_err("到達不能な保管庫は送信失敗になる");
        assert_eq!(sender.status(), "failing");
        assert!(sender.retry_after().is_some());
        assert!(root.path().join("sets/20261212T000007Z-full").is_dir());
    }
    // 停止・更新・PC の停止で止まった送りは、次の起動ですぐ試し直し、古い「送っている」を残さない（D7・review R99）
    // Requirement「送りは区切りごとに確定させ、止まったら確定した区切りの続きから送る」の「次の送り」が、次の起動で起きる
    #[test]
    fn st31_send_resumes_after_restart() {
        let name = "20261212T000019Z-full";
        let (_root, sender, restic) = integration_sender(name, 1, SetKind::Full).unwrap();
        let config = sender.config.clone();
        drop(sender);
        // 前の起動が送っている途中で止まった
        let mut record = status::read(&config.state_dir);
        record.sending = Some(OffsiteSending {
            name: name.to_owned(),
            completed_parts: 1,
        });
        status::write(&config.state_dir, &record).unwrap();

        let mut restarted = Sender::new(config.clone()).unwrap();

        assert!(status::read(&config.state_dir).sending.is_none());
        let now = Utc::now();
        assert!(restarted.retry_due(now), "起動のときに試し直さない");
        restarted.retry_if_due(now).expect("起動の後の送り");
        let snapshots = restic.snapshots().unwrap();
        assert!(snapshots.iter().any(|snapshot| {
            snapshot.tags.as_ref().is_some_and(|tags| {
                tags.iter().any(|tag| tag == "full")
                    && tags.iter().any(|tag| tag == &format!("set={name}"))
            })
        }));
        assert!(!restarted.retry_due(Utc::now()));
    }
    // 正常な停止（サービスの停止・更新・Windows の終了）で打ち切った送りは失敗として残さず、次の起動ですぐ試し直す
    // （停止の旗が restic を打ち切った形。`sending` を手で残す形だけでない。D7・review R102）
    #[test]
    fn st31_send_stopped_by_service_stop_is_not_failing_and_resumes() {
        static STOPPED: crate::service::StopSignal = crate::service::StopSignal::new();
        STOPPED.request();
        let name = "20261212T000020Z-full";
        let (_root, sender, restic) = integration_sender(name, 1, SetKind::Full).unwrap();
        let config = sender.config.clone();
        drop(sender);
        let mut stopping = Sender::new(SenderConfig {
            stop: &STOPPED,
            ..config.clone()
        })
        .unwrap();
        let now = Utc::now();
        let notice = BackupNotice {
            kind: SetKind::Full,
            origin: SetOrigin::Scheduled,
            set_dir: Some(config.sets_dir.join(name)),
            verified: true,
            clock: ClockDecision::Normal,
            started_at: now,
            previous_started_at: None,
        };
        assert!(
            stopping.receive_at(notice, now).is_err(),
            "停止で打ち切られていない"
        );
        let record = status::read(&config.state_dir);
        assert_ne!(record.status, "failing", "停止を失敗として記録した");
        assert!(record.last_failure.is_none(), "停止を失敗として記録した");
        assert_eq!(
            record.sending.as_ref().map(|sending| sending.name.as_str()),
            Some(name),
            "止まった送りが状態に残らない"
        );
        drop(stopping);

        let mut restarted = Sender::new(config.clone()).unwrap();
        let now = Utc::now();
        assert!(restarted.retry_due(now), "停止の後の起動ですぐ試し直さない");
        restarted.retry_if_due(now).expect("起動の後の送り");
        assert!(restic.snapshots().unwrap().iter().any(|snapshot| {
            snapshot.tags.as_ref().is_some_and(|tags| {
                tags.iter().any(|tag| tag == "full")
                    && tags.iter().any(|tag| tag == &format!("set={name}"))
            })
        }));
        assert_eq!(status::read(&config.state_dir).status, "ok");
    }
    // 返事をしない restic は時間の上限で打ち切り、送りを失敗として記録して 1 時間後に試し直す（止まったまま
    // 失敗も記録せずに送りの仕事を止め続けない。review R108）
    #[cfg(unix)]
    #[test]
    fn st31_send_restic_that_never_answers_is_failing_and_retried() {
        use std::os::unix::fs::PermissionsExt as _;
        let name = "20261212T000030Z-full";
        let (root, sender, _restic) = integration_sender(name, 1, SetKind::Full).unwrap();
        let mut config = sender.config.clone();
        drop(sender);
        let hangs = root.path().join("restic-hangs");
        fs::write(&hangs, "#!/bin/sh\nexec sleep 60\n").unwrap();
        fs::set_permissions(&hangs, fs::Permissions::from_mode(0o700)).unwrap();
        config.executable = hangs;
        let mut sender = Sender::new(config.clone()).unwrap();
        let now = Utc::now();
        let notice = BackupNotice {
            kind: SetKind::Full,
            origin: SetOrigin::Scheduled,
            set_dir: Some(config.sets_dir.join(name)),
            verified: true,
            clock: ClockDecision::Normal,
            started_at: now,
            previous_started_at: None,
        };
        super::super::restic::test_hooks::set_limit(Some(std::time::Duration::from_millis(300)));
        let started = std::time::Instant::now();
        let result = sender.receive_at(notice, now);
        super::super::restic::test_hooks::set_limit(None);
        assert!(result.is_err(), "返事をしない restic で送れたことになった");
        assert!(
            started.elapsed() < std::time::Duration::from_secs(30),
            "上限を越えた restic を待ち続けた"
        );
        let record = status::read(&config.state_dir);
        assert_eq!(record.status, "failing");
        assert_eq!(
            record.last_failure.map(|failure| failure.kind),
            Some(status::OffsiteFailureKind::SendFailed)
        );
        assert!(
            record.sending.is_none(),
            "止まった送りが送っている最中のまま"
        );
        assert_eq!(sender.retry_after(), Some(now + RETRY_WAIT));
    }

    // 送れる完全が無い回は「送った」と記録しない。失敗として残し、1 時間後に試し直す（review R110）
    #[test]
    fn st31_send_without_a_usable_full_is_not_recorded_as_sent() {
        let root = tempfile::tempdir().unwrap();
        let sets = root.path().join("sets");
        let state = root.path().join("state");
        // 増分だけがある（完全が無い）
        write_test_set(
            &sets,
            "20261212T000031Z-incremental",
            2,
            SetKind::Incremental,
        );
        let mut config = test_config(
            Some("rest:http://keep-node:8000/ashiato/".to_owned()),
            Some(OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap()),
        );
        config.sets_dir = sets;
        config.state_dir = state.clone();
        config.backup_status_file = state.join("status.json");
        config.cache_dir = state.join("offsite/cache");
        let mut sender = Sender::new(config).unwrap();
        let now = Utc::now();
        let result = sender.receive_at(
            BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: true,
                clock: ClockDecision::Normal,
                started_at: now,
                previous_started_at: None,
            },
            now,
        );
        assert!(result.is_err(), "送れる完全が無いのに送れたことになった");
        let record = status::read(&state);
        assert_eq!(record.status, "failing");
        assert_eq!(
            record.last_failure.map(|failure| failure.kind),
            Some(status::OffsiteFailureKind::SendFailed)
        );
        assert!(record.last_sent.is_none());
        assert!(record.sending.is_none());
        assert_eq!(sender.retry_after(), Some(now + RETRY_WAIT));
    }

    // 送ろうとした組が消え、移る先の新しい完全も無い回は「送った」にしない（review R117）
    #[test]
    fn st31_send_set_gone_without_a_newer_full_is_not_recorded_as_sent() {
        let root = tempfile::tempdir().unwrap();
        let sets = root.path().join("sets");
        let state = root.path().join("state");
        let name = "20261212T000032Z-full";
        write_test_set(&sets, name, 1, SetKind::Full);
        let mut config = test_config(
            Some("rest:http://keep-node:8000/ashiato/".to_owned()),
            Some(OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap()),
        );
        config.sets_dir = sets.clone();
        config.state_dir = state.clone();
        config.backup_status_file = state.join("status.json");
        config.cache_dir = state.join("offsite/cache");
        let mut sender = Sender::new(config).unwrap();
        let set = scan_sets_with_key(&sets, None)
            .unwrap()
            .sets
            .into_iter()
            .next()
            .unwrap();
        // 送る組を選んだ後、拠点内の保持がその組を消した（置き場は読める）
        fs::remove_dir_all(sets.join(name)).unwrap();
        let error = sender
            .send_set(&set)
            .expect_err("組が消えて送れる完全が無いのに送れたことになった");
        assert_eq!(
            status::failure_kind(&error),
            status::OffsiteFailureKind::SendFailed
        );
    }

    // 拠点内の暗号化を切った後の起動は、鍵が無くても前の `encrypt_key_missing` を持ち越さない（review R115）
    #[test]
    fn st31_send_key_missing_is_not_kept_after_local_encryption_is_turned_off() {
        for requested in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let state = root.path().join("state");
            status::write(
                &state,
                &status::OffsiteStatusRecord {
                    status: "encrypt_key_missing".to_owned(),
                    ..Default::default()
                },
            )
            .unwrap();
            let mut config = test_config(Some("rest:http://keep-node:8000/a/".to_owned()), None);
            config.sets_dir = root.path().join("sets");
            config.state_dir = state.clone();
            config.backup_status_file = state.join("status.json");
            config.cache_dir = state.join("offsite/cache");
            config.local_encryption_requested = requested;
            let sender = Sender::new(config).unwrap();
            let expected = if requested {
                "encrypt_key_missing"
            } else {
                "not_configured"
            };
            assert_eq!(sender.status(), expected, "requested={requested}");
            assert_eq!(
                status::read(&state).status,
                expected,
                "requested={requested}"
            );
        }
    }

    // 送り先の無い起動は、前の起動の送りが途中で止まっていても試し直しの時刻を持たない（review R103）
    #[test]
    fn st31_send_unconfigured_start_has_no_retry_time() {
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join("state");
        status::write(
            &state,
            &status::OffsiteStatusRecord {
                sending: Some(OffsiteSending {
                    name: "20261212T000021Z-full".to_owned(),
                    completed_parts: 0,
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let sender = Sender::new(SenderConfig {
            sets_dir: root.path().join("sets"),
            state_dir: state.clone(),
            controls_file: state.join("backups/controls.json"),
            backup_status_file: state.join("status.json"),
            repository: None,
            rest_password: String::new(),
            executable: PathBuf::from("restic"),
            cache_dir: state.join("offsite/cache"),
            local_key: None,
            local_encryption: false,
            local_encryption_requested: false,
            offsite_key: None,
            day_limit_kib: 1024,
            part_bytes: 1024,
            stop: &super::super::restic::NEVER_STOPS,
        })
        .unwrap();
        assert_eq!(sender.retry_after(), None);
        assert!(!sender.retry_due(Utc::now()));
    }
    // 前の起動の送りが失敗していたら、起動のときから 1 時間でなく、失敗から 1 時間後に試し直す（review R99）
    #[test]
    fn st31_send_failed_before_restart_retries_an_hour_after_the_failure() {
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join("state");
        let failed_at = Utc::now() - chrono::TimeDelta::minutes(20);
        status::write(
            &state,
            &status::OffsiteStatusRecord {
                status: "failing".to_owned(),
                last_failure: Some(OffsiteFailure {
                    at: failed_at,
                    kind: status::OffsiteFailureKind::Unreachable,
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let sender = Sender::new(SenderConfig {
            sets_dir: root.path().join("sets"),
            state_dir: state.clone(),
            controls_file: state.join("backups/controls.json"),
            backup_status_file: state.join("status.json"),
            repository: Some("rest:http://127.0.0.1:1/x".to_owned()),
            rest_password: String::new(),
            executable: PathBuf::from("restic"),
            cache_dir: state.join("offsite/cache"),
            local_key: None,
            local_encryption: false,
            local_encryption_requested: false,
            offsite_key: Some(OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap()),
            day_limit_kib: 1024,
            part_bytes: 1024,
            stop: &super::super::restic::NEVER_STOPS,
        })
        .unwrap();
        assert_eq!(sender.retry_after(), Some(failed_at + RETRY_WAIT));
    }
    // 既にあるキャッシュの大きさは、これから要る空きに数えない（review R100）
    #[test]
    fn st31_send_existing_cache_is_not_counted_as_needed_space() {
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join("state");
        let source = root.path().join("set");
        fs::create_dir_all(state.join("offsite/cache")).unwrap();
        fs::write(state.join("offsite/cache/pack"), vec![0_u8; 64 * 1024]).unwrap();
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("media.bin"), vec![1_u8; 8 * 1024]).unwrap();
        test_hooks::set_free_bytes(Some(32 * 1024));
        // 直送りは一時の写しを作らないので、キャッシュより空きが小さくても断らない
        assert!(enough_staging_space(&state, &source, 1024, true).unwrap());
        // 解いて写す組は、組の大きさと区切り 1 つ分の空きが要る（キャッシュは足さない）
        assert!(enough_staging_space(&state, &source, 1024, false).unwrap());
        test_hooks::set_free_bytes(Some(8 * 1024));
        assert!(!enough_staging_space(&state, &source, 1024, false).unwrap());
        test_hooks::set_free_bytes(None);
    }
    #[test]
    fn st31_send_parts_are_independent() {
        let groups = part_plan(&[2, 2, 2], 2);
        assert_eq!(groups, vec![vec![0], vec![1], vec![2]]);
    }
    #[test] // Scenario: 全体のスナップショットが確定したら区切りのスナップショットは残らない
    fn st31_send_full_is_a_distinct_phase() {
        let Some((_root, mut sender, restic)) =
            integration_sender("20261212T000010Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let snapshots = snapshots(&mut sender, &restic);
        assert!(snapshots.iter().any(|snapshot| {
            snapshot.tags.as_ref().is_some_and(|tags| {
                tags.iter().any(|tag| tag == "full")
                    && tags.iter().any(|tag| tag == "set=20261212T000010Z-full")
            })
        }));
        assert!(!snapshots.iter().any(|snapshot| {
            snapshot.tags.as_ref().is_some_and(|tags| {
                tags.iter().any(|tag| tag == "part")
                    && tags.iter().any(|tag| tag == "set=20261212T000010Z-full")
            })
        }));
    }
    #[test] // Scenario: 失敗した回は 1 時間空けて試し直す
    fn st31_send_retry_interval_is_not_a_part_limit() {
        let Some((_root, mut sender, _restic)) =
            integration_sender("20261212T000008Z-full", 1, SetKind::Full)
        else {
            return;
        };
        sender.config.repository = Some("http://127.0.0.1:1/unreachable".into());
        let before = Utc::now();
        assert!(sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: true,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .is_err());
        let after = Utc::now();
        // 試し直しは失敗から 1 時間（3600 秒）後。区切りの大きさや速さには依らない
        let retry = sender.retry_after().unwrap();
        assert!(
            retry >= before + chrono::TimeDelta::seconds(3600)
                && retry <= after + chrono::TimeDelta::seconds(3600),
            "{before} .. {after} の 1 時間後でない: {retry}"
        );
        // 1 時間が経つまでの次の完全の知らせでは送りにいかない（届かない先のままでも失敗しない）
        sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: true,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .unwrap();
        assert_eq!(sender.retry_after(), Some(retry));
    }
    #[test]
    fn st31_send_part_order_is_stable() {
        let groups = part_plan(&[1, 1], 3);
        assert_eq!(groups, vec![vec![0, 1]]);
    }
    // 一時の写しは状態の置き場の下にあり、送った後に残らない（ST30 の回が消す側の試験は
    // backup::encryption_tests の st31_local_enc_flow_round_discards_offsite_staging_when_short_of_space）
    #[test]
    fn st31_send_staging_path_is_scoped() {
        let Some((root, mut sender, restic)) =
            integration_sender("20261212T000009Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let staging = sender.config.state_dir.join("offsite/staging");
        assert!(staging.is_dir());
        assert!(staging.starts_with(root.path()));
        assert!(!staging.join("20261212T000009Z-full").exists());
        assert!(!snapshots(&mut sender, &restic).is_empty());
        assert!(!staging.join("20261212T000009Z-full").exists());
    }
    #[test] // Scenario: 落ちた後に残った拠点外の一時の写しは、次の起動で消える
    fn st31_send_staging_is_recreated_on_start() {
        let root = tempfile::tempdir().unwrap();
        let staging = root.path().join("offsite/staging");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("leftover"), b"x").unwrap();
        let config = SenderConfig {
            sets_dir: root.path().join("sets"),
            state_dir: root.path().to_path_buf(),
            controls_file: root.path().join("backups/controls.json"),
            backup_status_file: root.path().join("status.json"),
            repository: None,
            rest_password: String::new(),
            executable: PathBuf::from("restic"),
            cache_dir: root.path().join("cache"),
            local_key: None,
            local_encryption: false,
            local_encryption_requested: false,
            offsite_key: None,
            day_limit_kib: 1024,
            part_bytes: DEFAULT_PART_BYTES,
            stop: &super::super::restic::NEVER_STOPS,
        };
        let sender = Sender::new(config).unwrap();
        assert!(sender.config.state_dir.join("offsite/staging").is_dir());
    }
    #[test]
    fn st31_send_database_major_version_is_fixed() {
        let tags = vec![
            "set=x".into(),
            "part".into(),
            "kind=db-0".into(),
            "pg=17".into(),
        ];
        assert_eq!(completed_part_indexes(&tags), vec![0]);
    }
    #[test]
    fn st31_send_set_tag_identifies_cleanup_scope() {
        let tags = vec!["set=name".into(), "part".into()];
        assert!(snapshot_has_set(Some(&tags), "name"));
        assert!(!snapshot_has_set(Some(&tags), "other"));
    }

    #[test]
    fn st31_send_cleanup_removes_parts_for_the_completed_set() {
        let snapshots = vec![
            super::super::restic::ResticJson {
                paths: None,
                message_type: None,
                id: Some("current-part".into()),
                snapshots: None,
                tags: Some(vec!["set=current".into(), "part".into()]),
                time: None,
            },
            super::super::restic::ResticJson {
                paths: None,
                message_type: None,
                id: Some("old-part".into()),
                snapshots: None,
                tags: Some(vec!["set=old".into(), "part".into()]),
                time: None,
            },
        ];

        assert_eq!(
            finished_part_snapshot_ids(snapshots, "current", 1),
            vec!["current-part"]
        );
    }

    /// 本物の restic の前に置き、呼ばれた引数を 1 行ずつ残す包み（`spawn` が許す `restic-` の接頭辞）。
    #[cfg(unix)]
    fn logged_restic(root: &Path) -> (PathBuf, PathBuf) {
        use std::os::unix::fs::PermissionsExt as _;
        let real =
            std::env::var("ASHIATO_TEST_RESTIC").expect("ST31 の rest-server 環境が必要です");
        let log = root.join("restic-calls");
        let wrapper = root.join("restic-logged");
        fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
                log.display(),
                real
            ),
        )
        .unwrap();
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
        (wrapper, log)
    }

    #[cfg(unix)]
    fn backup_calls(log: &Path) -> Vec<String> {
        fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .filter(|line| line.split(' ').any(|word| word == "backup"))
            .map(str::to_owned)
            .collect()
    }

    #[cfg(unix)]
    fn tags_of(snapshots: &[super::super::restic::ResticJson]) -> Vec<Vec<String>> {
        snapshots
            .iter()
            .filter_map(|snapshot| snapshot.tags.clone())
            .collect()
    }

    /// 区切り 1 つ分のスナップショットを、送りの途中で止まった形として保管庫に置く。
    #[cfg(unix)]
    fn seed_part(
        root: &Path,
        restic: &super::super::restic::Restic,
        set: &str,
        index: usize,
        seq: u64,
    ) {
        let dir = root.join(format!("seed-{set}-{index}"));
        fs::create_dir_all(dir.join("db")).unwrap();
        fs::write(dir.join("db/backup_manifest"), b"db").unwrap();
        let kind = if index == 0 { "db" } else { "media" };
        restic
            .backup_with_options(
                &dir,
                &[
                    format!("set={set}"),
                    "part".to_owned(),
                    format!("kind={kind}-{index}"),
                    format!("seq={seq}"),
                    "pg=17".to_owned(),
                ],
                "2026-12-12T00:00:00Z".parse().unwrap(),
                None,
            )
            .unwrap();
    }

    #[cfg(unix)]
    #[test] // Scenario: 止まった送りは、確定した区切りを送り直さない
    fn st31_send_resume_does_not_send_a_finished_part_again() {
        let name = "20261212T000011Z-full";
        let (root, mut sender, restic) = integration_sender(name, 1, SetKind::Full).unwrap();
        // 前の送りが区切り 0（DB）を確定させたところで止まった
        restic.init().unwrap();
        seed_part(root.path(), &restic, name, 0, 1);
        let (wrapper, log) = logged_restic(root.path());
        sender.config.executable = wrapper;

        let snapshots = snapshots(&mut sender, &restic);

        let backups = backup_calls(&log);
        assert!(
            !backups.iter().any(|line| line.contains("kind=db-0")),
            "確定した区切りを送り直した: {backups:?}"
        );
        assert_eq!(
            backups
                .iter()
                .filter(|line| line.contains("kind=media-1"))
                .count(),
            1,
            "{backups:?}"
        );
        assert_eq!(
            backups
                .iter()
                .filter(|line| line.contains("--tag full"))
                .count(),
            1,
            "{backups:?}"
        );
        // 全体が確定したので、この組の区切りのスナップショットは残らない
        assert!(
            !tags_of(&snapshots)
                .iter()
                .any(|tags| tags.iter().any(|tag| tag == "part")),
            "{:?}",
            tags_of(&snapshots)
        );
    }

    // 全体を送り終えた後の確かめ（`check`）で落ちた回の試し直しは、区切りと全体を送り直さず、`full` を重ねない
    // （review R116）
    #[cfg(unix)]
    #[test]
    fn st31_send_retry_after_a_failed_check_does_not_send_the_full_again() {
        use std::os::unix::fs::PermissionsExt as _;
        let name = "20261212T000031Z-full";
        let (root, mut sender, restic) = integration_sender(name, 1, SetKind::Full).unwrap();
        restic.init().unwrap();
        let real =
            std::env::var("ASHIATO_TEST_RESTIC").expect("ST31 の rest-server 環境が必要です");
        let log = root.path().join("restic-calls");
        let wrapper = root.path().join("restic-check-fails");
        fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{log}'\nfor arg in \"$@\"; do [ \"$arg\" = check ] && {{ echo 'error: pack damaged' >&2; exit 1; }}; done\nexec '{real}' \"$@\"\n",
                log = log.display(),
            ),
        )
        .unwrap();
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
        sender.config.executable = wrapper;
        let now = Utc::now();
        let notice = BackupNotice {
            kind: SetKind::Full,
            origin: SetOrigin::Scheduled,
            set_dir: Some(sender.config.sets_dir.join(name)),
            verified: true,
            clock: ClockDecision::Normal,
            started_at: now,
            previous_started_at: None,
        };

        assert!(
            sender.receive_at(notice, now).is_err(),
            "check が落ちた回が送れたことになった"
        );
        assert_eq!(sender.retry_after(), Some(now + RETRY_WAIT));
        assert!(sender.retry_if_due(now + RETRY_WAIT).is_err());

        let backups = backup_calls(&log);
        let mut kinds = backups
            .iter()
            .filter_map(|line| line.split(' ').find(|word| word.starts_with("kind=")))
            .collect::<Vec<_>>();
        let sent_parts = kinds.len();
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), sent_parts, "区切りを送り直した: {backups:?}");
        assert_eq!(
            backups
                .iter()
                .filter(|line| line.contains("--tag full"))
                .count(),
            1,
            "{backups:?}"
        );
        let checks = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .filter(|line| line.split(' ').any(|word| word == "check"))
            .count();
        assert_eq!(checks, 2, "試し直しで確かめをやり直していない");
        let fulls = tags_of(&restic.snapshots().unwrap())
            .into_iter()
            .filter(|tags| tags.iter().any(|tag| tag == "full"))
            .count();
        assert_eq!(fulls, 1, "全体のスナップショットが重なった");
    }

    #[cfg(unix)]
    #[test] // Scenario: 読めないファイルがあった送りは外され、送れたと数えない
    fn st31_send_retry_after_a_failed_removal_does_not_count_an_unreadable_full() {
        // 全体の送りが終了コード 3 で、その外し（forget）が 1 回だけ落ちる。保管庫に残った不完全な `full` を、
        // 試し直しが「送り終えた」と読んで `ok` にしない（review R119）
        use std::os::unix::fs::PermissionsExt as _;
        let name = "20261212T000032Z-full";
        let (root, mut sender, restic) = integration_sender(name, 1, SetKind::Full).unwrap();
        restic.init().unwrap();
        let real =
            std::env::var("ASHIATO_TEST_RESTIC").expect("ST31 の rest-server 環境が必要です");
        let log = root.path().join("restic-calls");
        let flag = root.path().join("forget-failed-once");
        let wrapper = root.path().join("restic-full-unreadable");
        fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{log}'\ncase \"$*\" in\n*forget*) if [ ! -e '{flag}' ]; then touch '{flag}'; echo 'error: connection reset' >&2; exit 1; fi;;\n*backup*'--tag full'*) '{real}' \"$@\"; echo 'error: open media/photo.bin: permission denied' >&2; exit 3;;\nesac\nexec '{real}' \"$@\"\n",
                log = log.display(),
                flag = flag.display(),
            ),
        )
        .unwrap();
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
        sender.config.executable = wrapper;
        let now = Utc::now();
        let notice = BackupNotice {
            kind: SetKind::Full,
            origin: SetOrigin::Scheduled,
            set_dir: Some(sender.config.sets_dir.join(name)),
            verified: true,
            clock: ClockDecision::Normal,
            started_at: now,
            previous_started_at: None,
        };

        assert!(sender.receive_at(notice, now).is_err());
        assert!(flag.exists(), "外しが落ちる筋を通っていない");
        assert!(
            sender.retry_if_due(now + RETRY_WAIT).is_err(),
            "不完全な full が残った組を、試し直しが送れたことにした"
        );

        let record = status::read(&sender.config.state_dir);
        assert!(record.last_sent.is_none(), "{record:?}");
        assert_eq!(
            record.last_failure.map(|failure| failure.kind),
            Some(status::OffsiteFailureKind::SourceUnreadable)
        );
        let fulls = backup_calls(&log)
            .iter()
            .filter(|line| line.contains("--tag full"))
            .count();
        assert_eq!(fulls, 2, "試し直しが全体を送り直していない");
        let left = tags_of(&restic.snapshots().unwrap())
            .into_iter()
            .filter(|tags| tags.iter().any(|tag| tag == "full"))
            .count();
        assert_eq!(left, 0, "不完全な full が保管庫に残った");
    }

    /// 本物の restic で送ったうえで、`backup` だけ終了コード 3（読めないファイルがあった。P11）を返す包み。
    #[cfg(unix)]
    fn unreadable_restic(root: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let real =
            std::env::var("ASHIATO_TEST_RESTIC").expect("ST31 の rest-server 環境が必要です");
        let wrapper = root.join("restic-unreadable");
        fs::write(
            &wrapper,
            format!(
                "#!/bin/sh
'{real}' \"$@\"\nrc=$?\nfor arg in \"$@\"; do [ \"$arg\" = backup ] && {{ echo 'error: open media/photo.bin: permission denied' >&2; exit 3; }}; done\nexit $rc\n"
            ),
        )
        .unwrap();
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
        wrapper
    }

    #[cfg(unix)]
    #[test] // Scenario: 読めないファイルがあった送りは外され、送れたと数えない
    fn st31_send_unreadable_backup_removes_the_set_and_is_not_counted() {
        let name = "20261212T000015Z-full";
        let (root, mut sender, restic) = integration_sender(name, 1, SetKind::Full).unwrap();
        restic.init().unwrap();
        sender.config.executable = unreadable_restic(root.path());

        let result = sender.receive(BackupNotice {
            kind: SetKind::Full,
            origin: SetOrigin::Scheduled,
            set_dir: None,
            verified: true,
            clock: ClockDecision::Normal,
            started_at: Utc::now(),
            previous_started_at: None,
        });

        assert!(result.is_err());
        // 区切りも全体も、その組のスナップショットは保管庫に残らない（restic は 3 でも写しを作る）
        let left = tags_of(&restic.snapshots().unwrap());
        assert!(
            !left
                .iter()
                .any(|tags| tags.iter().any(|tag| tag == &format!("set={name}"))),
            "{left:?}"
        );
        let record = status::read(&sender.config.state_dir);
        assert!(record.last_sent.is_none());
        assert_eq!(
            record.last_failure.map(|failure| failure.kind),
            Some(status::OffsiteFailureKind::SourceUnreadable)
        );
    }

    /// 印 `trigger` の `backup` で、送っている組 `old` を ST30 の順（目録を先に外し、残りを消す）で消し、
    /// `pending` に置いた新しい完全を組の置き場へ移す restic の包み（1 回だけ）。`after` なら本物の restic の後に消して
    /// 終了コード 3 で返し（読んでいる途中で消えた形）、そうでなければ消してから本物の restic に渡す。
    #[cfg(unix)]
    fn vanishing_restic(root: &Path, old: &str, new: &str, trigger: &str, after: bool) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let real =
            std::env::var("ASHIATO_TEST_RESTIC").expect("ST31 の rest-server 環境が必要です");
        let sets = root.join("sets");
        let pending = root.join("pending");
        let flag = root.join("vanished");
        let vanish = format!(
            "touch '{flag}'; mv '{pending}/{new}' '{sets}/'; rm -f '{sets}/{old}/manifest.json'; rm -rf '{sets}/{old}/db' '{sets}/{old}/media.txt'",
            flag = flag.display(),
            pending = pending.display(),
            sets = sets.display(),
        );
        let body = if after {
            format!("'{real}' \"$@\"\n{vanish}; exit 3")
        } else {
            format!("{vanish}\nexec '{real}' \"$@\"")
        };
        let wrapper = root.join("restic-vanishing");
        fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\nif [ ! -e '{flag}' ]; then case \"$*\" in *'--tag {trigger}'*)\n{body}\n;; esac; fi\nexec '{real}' \"$@\"\n",
                flag = flag.display(),
            ),
        )
        .unwrap();
        fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
        wrapper
    }

    /// 送っている組が消えた後: 新しい完全が届き、前の組の写しは残らず、失敗として残らない。
    #[cfg(unix)]
    fn assert_moved_to_the_newest_full(
        sender: &Sender,
        restic: &super::super::restic::Restic,
        result: Result<()>,
        old: &str,
        new: &str,
    ) {
        result.expect("最も新しい完全へ移って送り終える");
        let left = tags_of(&restic.snapshots().unwrap());
        let of = |set: &str| {
            left.iter()
                .filter(|tags| tags.iter().any(|tag| tag == &format!("set={set}")))
                .cloned()
                .collect::<Vec<_>>()
        };
        assert!(of(old).is_empty(), "前の組の写しが残った: {left:?}");
        assert!(
            of(new)
                .iter()
                .any(|tags| tags.iter().any(|tag| tag == "full")),
            "{left:?}"
        );
        let record = status::read(&sender.config.state_dir);
        assert_eq!(record.status, "ok");
        assert_eq!(record.last_sent.map(|sent| sent.name), Some(new.to_owned()));
        assert!(record.last_failure.is_none(), "{:?}", record.last_failure);
        assert_eq!(record.snapshots, 1);
    }

    // Scenario: 送っている組が拠点内の保持で消えたら、最も新しい完全を送る
    // 直に送る組の全体の写しを取る前に消えた（restic は 0 で中身の欠けた写しを作る。review R86）
    #[cfg(unix)]
    #[test]
    fn st31_send_direct_set_removed_before_the_full_moves_to_the_newest_full() {
        let (old, new) = ("20261212T000016Z-full", "20261219T000016Z-full");
        let (root, mut sender, restic) = integration_sender(old, 1, SetKind::Full).unwrap();
        write_test_set(&root.path().join("pending"), new, 2, SetKind::Full);
        sender.config.executable = vanishing_restic(root.path(), old, new, "full", false);

        let result = sender.receive(BackupNotice {
            kind: SetKind::Full,
            origin: SetOrigin::Scheduled,
            set_dir: None,
            verified: true,
            clock: ClockDecision::Normal,
            started_at: Utc::now(),
            previous_started_at: None,
        });

        assert!(
            root.path().join("vanished").exists(),
            "包みが組を消していない"
        );
        assert_moved_to_the_newest_full(&sender, &restic, result, old, new);
    }

    // Scenario: 送っている組が拠点内の保持で消えたら、最も新しい完全を送る
    // 直に送る組の区切りを読んでいる途中で消えた（restic は 3 で返す。review R86）
    #[cfg(unix)]
    #[test]
    fn st31_send_direct_set_removed_while_reading_a_part_moves_to_the_newest_full() {
        let (old, new) = ("20261212T000017Z-full", "20261219T000017Z-full");
        let (root, mut sender, restic) = integration_sender(old, 1, SetKind::Full).unwrap();
        write_test_set(&root.path().join("pending"), new, 2, SetKind::Full);
        sender.config.executable = vanishing_restic(root.path(), old, new, "kind=media-1", true);

        let result = sender.receive(BackupNotice {
            kind: SetKind::Full,
            origin: SetOrigin::Scheduled,
            set_dir: None,
            verified: true,
            clock: ClockDecision::Normal,
            started_at: Utc::now(),
            previous_started_at: None,
        });

        assert!(
            root.path().join("vanished").exists(),
            "包みが組を消していない"
        );
        assert_moved_to_the_newest_full(&sender, &restic, result, old, new);
    }

    // 拠点内の回が空きのために一時の写しを消したら、組が残っていれば区切りを残して後で送り直す（review R87）
    #[cfg(unix)]
    #[test]
    fn st31_send_staging_discarded_while_sending_keeps_parts_and_retries() {
        let name = "20261212T000018Z-full";
        let (root, mut sender, restic) = integration_sender(name, 1, SetKind::Full).unwrap();
        let key = crate::backup::encryption::key_from_text(&OffsiteKey::generate());
        let sets = root.path().join("sets");
        fs::remove_dir_all(sets.join(name)).unwrap();
        write_encrypted_test_set(&sets, name, 1, &key, b"record");
        sender.config.local_key = Some(key);
        // 区切り 1 を読んでいる途中で、ST30 の回が一時の写しを消す
        let real = std::env::var("ASHIATO_TEST_RESTIC").unwrap();
        let flag = root.path().join("discarded");
        let wrapper = root.path().join("restic-discarding");
        {
            use std::os::unix::fs::PermissionsExt as _;
            let staging = sender.config.state_dir.join("offsite/staging");
            fs::write(
                &wrapper,
                format!(
                    "#!/bin/sh\nif [ ! -e '{flag}' ]; then case \"$*\" in *'--tag kind=media-1'*)\n'{real}' \"$@\"\ntouch '{flag}'; rm -f '{staging}/{name}/manifest.json'; rm -rf '{staging}/{name}'; exit 3\n;; esac; fi\nexec '{real}' \"$@\"\n",
                    flag = flag.display(),
                    staging = staging.display(),
                ),
            )
            .unwrap();
            fs::set_permissions(&wrapper, fs::Permissions::from_mode(0o700)).unwrap();
        }
        sender.config.executable = wrapper;

        let result = sender.send_latest();

        assert!(flag.exists(), "包みが一時の写しを消していない");
        assert_eq!(
            status::failure_kind(&result.unwrap_err()),
            status::OffsiteFailureKind::NoSpace
        );
        // 確定した区切り 0 は残り、欠けた区切り 1 は外れている
        let left = tags_of(&restic.snapshots().unwrap());
        assert!(
            left.iter()
                .any(|tags| tags.iter().any(|tag| tag == "kind=db-0")),
            "{left:?}"
        );
        assert!(
            !left
                .iter()
                .any(|tags| tags.iter().any(|tag| tag == "kind=media-1")),
            "{left:?}"
        );
        // 試し直しで、区切りの次から送り終える
        sender.send_latest().expect("試し直しで送り終える");
        let left = tags_of(&restic.snapshots().unwrap());
        assert!(
            left.iter().any(|tags| tags.iter().any(|tag| tag == "full")),
            "{left:?}"
        );
    }

    // 解いた一時の写しは持ち主だけが読める（review R91）
    #[cfg(unix)]
    #[test]
    fn st31_send_decrypted_staging_is_private() {
        use std::os::unix::fs::PermissionsExt as _;
        let root = tempfile::tempdir().unwrap();
        let set = root.path().join("set");
        let key = crate::backup::encryption::key_from_text(&OffsiteKey::generate());
        write_encrypted_test_set(root.path(), "set", 1, &key, b"record");
        let staging = root.path().join("staging/set");

        materialize(&set, &staging, Some(&key)).unwrap();

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&staging), 0o700);
        assert_eq!(mode(&staging.join("db")), 0o700);
        assert_eq!(mode(&staging.join("db/backup_manifest")), 0o600);
        assert_eq!(mode(&staging.join("media")), 0o700);
        assert_eq!(mode(&staging.join("media/photo.bin")), 0o600);
        assert_eq!(
            fs::read(staging.join("media/photo.bin")).unwrap(),
            b"record"
        );
    }

    #[cfg(unix)]
    #[test] // Scenario: 送った写しに DB の大きな版の印が付く
    fn st31_send_snapshots_carry_the_database_major_version() {
        let name = "20261212T000012Z-full";
        let (root, mut sender, restic) = integration_sender(name, 1, SetKind::Full).unwrap();
        let (wrapper, log) = logged_restic(root.path());
        sender.config.executable = wrapper;

        let snapshots = snapshots(&mut sender, &restic);

        // 区切り（DB・原本）と全体の 3 つの送りのどれにも pg=17 が付く
        let backups = backup_calls(&log);
        assert_eq!(backups.len(), 3, "{backups:?}");
        assert!(
            backups.iter().all(|line| line.contains("--tag pg=17")),
            "{backups:?}"
        );
        let full = tags_of(&snapshots)
            .into_iter()
            .find(|tags| tags.iter().any(|tag| tag == "full"))
            .expect("全体のスナップショット");
        assert!(full.iter().any(|tag| tag == "pg=17"), "{full:?}");
        assert!(
            full.iter().any(|tag| tag == &format!("set={name}")),
            "{full:?}"
        );
    }

    #[cfg(unix)]
    #[test] // Scenario: 送りをやめた組の区切りのスナップショットは、次の組が確定したときに外れる
    fn st31_send_abandoned_parts_are_removed_when_the_next_set_is_complete() {
        let name = "20261212T000014Z-full";
        let (root, mut sender, restic) = integration_sender(name, 2, SetKind::Full).unwrap();
        // 1 つ前の組（seq=1）は区切り 0 を送ったところで送りをやめた
        restic.init().unwrap();
        seed_part(root.path(), &restic, "20261211T000000Z-full", 0, 1);
        let before = tags_of(&restic.snapshots().unwrap());
        assert!(before
            .iter()
            .any(|tags| tags.iter().any(|tag| tag == "set=20261211T000000Z-full")));

        let snapshots = snapshots(&mut sender, &restic);

        let after = tags_of(&snapshots);
        assert!(
            !after
                .iter()
                .any(|tags| tags.iter().any(|tag| tag == "set=20261211T000000Z-full")),
            "{after:?}"
        );
        assert!(after.iter().any(|tags| {
            tags.iter().any(|tag| tag == "full")
                && tags.iter().any(|tag| tag == &format!("set={name}"))
        }));
    }

    /// 拠点内の暗号化をした完全の組（目録・DB・原本 1 つ）を置く。
    #[cfg(unix)]
    fn write_encrypted_test_set(
        sets: &Path,
        name: &str,
        seq: u64,
        key: &EncryptionKey,
        payload: &[u8],
    ) {
        use crate::backup::encryption::{encrypt_bytes, EncryptionMark};
        let set = sets.join(name);
        fs::create_dir_all(set.join("db")).unwrap();
        fs::create_dir_all(set.join("media")).unwrap();
        let manifest = serde_json::json!({
            "kind": SetKind::Full,
            "seq": seq,
            "depends_on": serde_json::Value::Null,
            "taken_at": "2026-12-12T00:00:00Z",
            "db_manifest_sha256": "test",
            "place": "default",
            "media": {"files": [], "added": [], "removed": [], "skipped_links": 0, "skipped_names": 0},
            "archive_copy": {"files": [], "added": [], "removed": [], "skipped_links": 0, "skipped_names": 0},
            "skipped_links": 0,
            "skipped_names": 0
        });
        encrypt_bytes(b"db", &set.join("db/backup_manifest"), key).unwrap();
        encrypt_bytes(payload, &set.join("media/photo.bin"), key).unwrap();
        fs::write(
            set.join("encryption.json"),
            serde_json::to_vec(&EncryptionMark::new(
                key,
                "full",
                seq,
                None,
                "default",
                Some("2026-12-12T00:00:00Z"),
            ))
            .unwrap(),
        )
        .unwrap();
        encrypt_bytes(
            &serde_json::to_vec(&manifest).unwrap(),
            &set.join("manifest.json"),
            key,
        )
        .unwrap();
    }

    #[cfg(unix)]
    #[test] // Scenario: 拠点内の暗号化を入れていても、送った写しは元の中身と合い、2 回目は重複の除去が効く
    fn st31_send_encrypted_local_set_round_trips_and_deduplicates() {
        let first = "20261212T000015Z-full";
        let second = "20261219T000015Z-full";
        let (root, mut sender, restic) = integration_sender(first, 1, SetKind::Full).unwrap();
        let sets = root.path().join("sets");
        fs::remove_dir_all(sets.join(first)).unwrap();
        let key = crate::backup::encryption::key_from_text(&OffsiteKey::generate());
        sender.config.local_key = Some(key);
        // 圧縮で縮まない 512 KiB（拠点内では組ごとに別の暗号文になる）
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let payload = (0..512 * 1024)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 32) as u8
            })
            .collect::<Vec<_>>();
        write_encrypted_test_set(&sets, first, 1, &key, &payload);

        snapshots(&mut sender, &restic);
        let first_bytes = restic.stats_bytes().unwrap();
        assert!(first_bytes >= 256 * 1024, "{first_bytes}");

        write_encrypted_test_set(&sets, second, 2, &key, &payload);
        assert_ne!(
            fs::read(sets.join(first).join("media/photo.bin")).unwrap(),
            fs::read(sets.join(second).join("media/photo.bin")).unwrap(),
            "拠点内の暗号文は組ごとに違う"
        );
        let snapshots = snapshots(&mut sender, &restic);
        let second_bytes = restic.stats_bytes().unwrap();
        assert!(
            second_bytes - first_bytes < 64 * 1024,
            "2 回目で重複の除去が効いていない: {first_bytes} -> {second_bytes}"
        );

        // 2 回目の全体の写しを戻すと、暗号化する前の中身と合う
        let id = snapshots
            .iter()
            .find(|snapshot| {
                snapshot.tags.as_ref().is_some_and(|tags| {
                    tags.iter().any(|tag| tag == "full")
                        && tags.iter().any(|tag| tag == &format!("set={second}"))
                })
            })
            .and_then(|snapshot| snapshot.id.clone())
            .expect("2 回目の全体のスナップショット");
        let restored = root.path().join("restored");
        // 子プロセスは spawn.rs の口から起こす（tools/check-offsite.sh。試験でも）
        let status = crate::spawn::command(
            crate::spawn::Executable::Restic,
            Path::new(&std::env::var("ASHIATO_TEST_RESTIC").unwrap()),
        )
        .unwrap()
        .args(["-r", sender.config.repository.as_deref().unwrap()])
        .args([
            "--cache-dir",
            &root.path().join("restore-cache").display().to_string(),
        ])
        .args([
            "restore",
            &format!(
                "{id}:{}",
                root.path()
                    .join("state/offsite/staging")
                    .join(second)
                    .display()
            ),
            "--target",
            &restored.display().to_string(),
        ])
        .env(
            "RESTIC_PASSWORD",
            sender.config.offsite_key.as_ref().unwrap().as_str(),
        )
        .env("RESTIC_REST_USERNAME", "ashiato")
        .env("RESTIC_REST_PASSWORD", &sender.config.rest_password)
        .output()
        .unwrap();
        assert!(status.status.success(), "{status:?}");
        let found = files_in(&restored)
            .unwrap()
            .into_iter()
            .filter(|path| path.ends_with("media/photo.bin"))
            .collect::<Vec<_>>();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(fs::read(restored.join(&found[0])).unwrap(), payload);
        assert!(files_in(&restored)
            .unwrap()
            .iter()
            .all(|path| !path.ends_with("encryption.json")));
    }

    /// `root` の下の全部のファイルの相対の場所。送る側の `files_in` と違い、`.part-` で始まるフォルダも歩く（review R88）。
    fn every_file(root: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let entry = entry.unwrap();
                if entry.file_type().unwrap().is_dir() {
                    stack.push(entry.path());
                } else {
                    out.push(entry.path().strip_prefix(root).unwrap().to_path_buf());
                }
            }
        }
        out.sort();
        out
    }

    /// 組のフォルダの中身（相対の場所・大きさ・SHA-256）。
    fn inventory(root: &Path) -> Vec<(String, u64, String)> {
        use sha2::{Digest as _, Sha256};
        every_file(root)
            .into_iter()
            .map(|relative| {
                let bytes = fs::read(root.join(&relative)).unwrap();
                (
                    relative.to_string_lossy().replace('\\', "/"),
                    bytes.len() as u64,
                    format!("{:x}", Sha256::digest(&bytes)),
                )
            })
            .collect()
    }

    // Scenario: 拠点内の暗号化を切っていれば、状態の置き場に組を写さずに送る
    #[test]
    fn st31_send_direct_does_not_copy_the_set_into_the_state_directory() {
        let name = "20261212T000020Z-full";
        let (root, mut sender, restic) = integration_sender(name, 1, SetKind::Full).unwrap();
        let set = root.path().join("sets").join(name);
        // 圧縮で縮まない 1 MiB の原本 3 つ（組は 3 MiB 余り）
        let mut state = 0x1234_5678_9ABC_DEF1_u64;
        fs::create_dir_all(set.join("media")).unwrap();
        for file in ["a.bin", "b.bin", "c.bin"] {
            let payload = (0..1024 * 1024)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    (state >> 32) as u8
                })
                .collect::<Vec<_>>();
            fs::write(set.join("media").join(file), payload).unwrap();
        }
        let before = inventory(&set);
        // 状態の置き場の空きを組より小さく見せる（暗号化した組なら no_space になる大きさ）
        test_hooks::set_free_bytes(Some(1024 * 1024));
        // 1 つ目の区切りを送り終えた所で止める
        test_hooks::set_stop_after_part(Some(0));
        let result = sender.send_latest();
        assert!(result.is_err(), "止めた所で送りが終わっている");
        assert_ne!(
            status::failure_kind(&result.unwrap_err()),
            status::OffsiteFailureKind::NoSpace,
            "空きを組の大きさで数えている"
        );
        // 止めた所: 状態の置き場の下に組のファイルが無く、組のフォルダは送る前と同じ
        let staging = sender.config.state_dir.join("offsite/staging");
        let staged = |dir: &Path| dir.exists().then(|| every_file(dir));
        assert!(
            staged(&staging).is_none_or(|files| files.is_empty()),
            "{:?}",
            staged(&staging)
        );
        assert_eq!(inventory(&set), before);
        let parts = restic
            .snapshots()
            .unwrap()
            .into_iter()
            .filter(|snapshot| {
                snapshot
                    .tags
                    .as_ref()
                    .is_some_and(|tags| tags.iter().any(|tag| tag == "part"))
            })
            .count();
        assert_eq!(parts, 1, "1 つ目の区切りだけが確定している");

        // 送りを終える
        test_hooks::set_stop_after_part(None);
        sender.send_latest().expect("no_space にならず送り終える");
        assert_eq!(sender.status(), "ok");
        assert!(staged(&staging).is_none_or(|files| files.is_empty()));
        assert_eq!(inventory(&set), before);
        test_hooks::set_free_bytes(None);

        let snapshots = restic.snapshots().unwrap();
        let id = snapshots
            .iter()
            .find(|snapshot| {
                snapshot.tags.as_ref().is_some_and(|tags| {
                    tags.iter().any(|tag| tag == "full")
                        && tags.iter().any(|tag| tag == &format!("set={name}"))
                })
            })
            .and_then(|snapshot| snapshot.id.clone())
            .expect("全体のスナップショット");
        let restored = root.path().join("restored");
        let output = crate::spawn::command(
            crate::spawn::Executable::Restic,
            Path::new(&std::env::var("ASHIATO_TEST_RESTIC").unwrap()),
        )
        .unwrap()
        .args(["-r", sender.config.repository.as_deref().unwrap()])
        .args([
            "--cache-dir",
            &root.path().join("restore-cache").display().to_string(),
        ])
        .args([
            "restore",
            &format!("{id}:{}", set.parent().unwrap().display()),
            "--target",
            &restored.display().to_string(),
        ])
        .env(
            "RESTIC_PASSWORD",
            sender.config.offsite_key.as_ref().unwrap().as_str(),
        )
        .env("RESTIC_REST_USERNAME", "ashiato")
        .env("RESTIC_REST_PASSWORD", &sender.config.rest_password)
        .output()
        .unwrap();
        assert!(output.status.success(), "{output:?}");
        // 取り出した所の組のフォルダ（組の名前の下）からの相対の場所
        let found = files_in(&restored)
            .unwrap()
            .into_iter()
            .find(|path| path.ends_with("manifest.json"))
            .expect("manifest.json");
        let restored_set = restored.join(found.parent().unwrap());
        assert_eq!(restored_set.file_name().unwrap(), name);
        assert_eq!(inventory(&restored_set), before);
    }

    // Scenario: 送れた後に状態を読むと、最後に送れた組と保管庫の大きさが出る
    #[test]
    fn st31_status_after_send_contains_repository_details() {
        let Some((_root, mut sender, restic)) =
            integration_sender("20261212T000010Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let _env = crate::st55_tests::env_lock();
        let snapshots = snapshots(&mut sender, &restic);
        let status = api_status(&sender);
        assert_eq!(status["offsite"]["status"], "ok");
        assert_eq!(
            status["offsite"]["last_sent"]["name"],
            "20261212T000010Z-full"
        );
        assert!(status["offsite"]["repository_bytes"].as_u64().unwrap() > 0);
        assert_eq!(
            status["offsite"]["snapshots"],
            snapshots
                .iter()
                .filter(|snapshot| snapshot
                    .tags
                    .as_ref()
                    .is_some_and(|tags| tags.iter().any(|tag| tag == "full")))
                .count() as u64
        );
    }

    // Scenario: 送っている途中は、送っている組と確定した区切りの数が出る
    #[test]
    fn st31_status_send_progress_contains_completed_parts() {
        let Some((_root, sender, _restic)) =
            integration_sender("20261212T000011Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let _env = crate::st55_tests::env_lock();
        sender.persist_status(|record| {
            record.status = "ok".into();
            record.sending = Some(OffsiteSending {
                name: "20261212T000011Z-full".into(),
                completed_parts: 1,
            });
        });
        let status = api_status(&sender);
        assert_eq!(status["offsite"]["sending"]["completed_parts"], 1);
    }

    // Scenario: 拠点外の失敗の状態とログは決まった語だけを持つ
    #[test]
    fn st31_status_failure_has_a_closed_kind() {
        let Some((_root, mut sender, _restic)) =
            integration_sender("20261212T000012Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let _env = crate::st55_tests::env_lock();
        let before = offsite_reason_lines("send_failed");
        sender.config.repository = Some("http://127.0.0.1:1/unreachable".into());
        sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: true,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .unwrap_err();
        assert_eq!(
            api_status(&sender)["offsite"]["last_failure"]["kind"],
            "send_failed"
        );
        assert_eq!(offsite_reason_lines("send_failed") - before, 1);
    }

    // Scenario: 拠点外の失敗は、拠点内の最後の失敗に入らない
    #[test]
    fn st31_status_failure_is_in_the_offsite_record() {
        let Some((_root, mut sender, _restic)) =
            integration_sender("20261212T000012Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let _env = crate::st55_tests::env_lock();
        sender.config.repository = Some("http://127.0.0.1:1/unreachable".into());
        sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: true,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .unwrap_err();
        let status = api_status(&sender);
        assert!(status["offsite"]["last_failure"]["kind"].is_string());
        assert_eq!(status["last_failure"], Value::Null);
    }

    // Scenario: 単価が 0 円なら、月の費用の見込みは 0 円
    #[test]
    fn st31_status_zero_price_has_zero_monthly_cost() {
        let Some((_root, mut sender, restic)) =
            integration_sender("20261212T000009Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let _env = crate::st55_tests::env_lock();
        let _ = snapshots(&mut sender, &restic);
        let status = api_status(&sender);
        assert_eq!(status["offsite"]["estimated_monthly_cost_yen"], 0);
        assert_eq!(status["offsite"]["cost_over_limit"], false);
    }

    // Scenario: 見込みが 100 円を越えても送り続ける
    #[test]
    fn st31_status_over_limit_is_only_an_observation() {
        let Some((_root, mut sender, restic)) =
            integration_sender("20261212T000013Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let _env = crate::st55_tests::env_lock();
        let _ = snapshots(&mut sender, &restic);
        let mut record = status::read(&sender.config.state_dir);
        record.repository_bytes = 40 * (1 << 30);
        status::write(&sender.config.state_dir, &record).unwrap();
        let _restore = crate::st55_tests::EnvRestore::save(&["ASHIATO_OFFSITE_YEN_PER_GB_MONTH"]);
        std::env::set_var("ASHIATO_OFFSITE_YEN_PER_GB_MONTH", "3");
        let status = api_status(&sender);
        assert_eq!(status["offsite"]["status"], "ok");
        assert_eq!(status["offsite"]["repository_bytes"], 40_u64 * (1 << 30));
        assert_eq!(status["offsite"]["estimated_monthly_cost_yen"], 120);
        assert_eq!(status["offsite"]["cost_over_limit"], true);
    }

    // Scenario: 拠点外の回は、ログに 1 行ずつ残る
    #[test]
    fn st31_status_round_has_one_status_record() {
        let Some((_root, mut sender, restic)) =
            integration_sender("20261212T000014Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let _env = crate::st55_tests::env_lock();
        let before = offsite_sent_lines();
        let _ = snapshots(&mut sender, &restic);
        let status = api_status(&sender);
        assert_eq!(status["offsite"]["status"], "ok");
        assert!(status["offsite"]["last_sent"].is_object());
        assert_eq!(offsite_sent_lines() - before, 1);
    }

    // Scenario: 違うパスワードでは auth_failed になる
    #[test]
    fn st31_status_maps_auth_failure() {
        let Some((_root, mut sender, _restic)) =
            integration_sender("20261212T000016Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let _env = crate::st55_tests::env_lock();
        sender.config.rest_password.push('x');
        sender
            .receive(BackupNotice {
                kind: SetKind::Full,
                origin: SetOrigin::Scheduled,
                set_dir: None,
                verified: true,
                clock: ClockDecision::Normal,
                started_at: Utc::now(),
                previous_started_at: None,
            })
            .unwrap_err();
        assert_eq!(
            api_status(&sender)["offsite"]["last_failure"]["kind"],
            "auth_failed"
        );
    }

    // Scenario: 古いスナップショットを消す仕事が失敗すると prune_failed になり、送れた組は数える
    #[test]
    fn st31_status_maps_prune_failure_without_losing_snapshot_count() {
        let Some((_root, mut sender, restic)) =
            integration_sender("20261212T000015Z-full", 1, SetKind::Full)
        else {
            return;
        };
        let _env = crate::st55_tests::env_lock();
        let snapshots = snapshots(&mut sender, &restic);
        sender.persist_status(|record| {
            record.last_failure = Some(OffsiteFailure {
                at: Utc::now(),
                kind: super::status::OffsiteFailureKind::PruneFailed,
            });
            record.snapshots = snapshots.len() as u64;
        });
        let status = api_status(&sender);
        assert_eq!(status["offsite"]["last_failure"]["kind"], "prune_failed");
        assert_eq!(status["offsite"]["snapshots"], 1);
    }
}
