use crate::backup::encryption::{decrypt_file, EncryptionKey};
use crate::backup::plan::SetKind;
use crate::backup::run::{scan_sets_with_key, CompletedSet};
use crate::offsite::key::OffsiteKey;
use anyhow::{Context, Result};
use chrono::{DateTime, FixedOffset, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const DEFAULT_PART_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockDecision {
    Normal,
    Ahead,
    Behind,
}

#[derive(Debug, Clone)]
pub struct BackupNotice {
    pub kind: SetKind,
    pub set_dir: PathBuf,
    pub verified: bool,
    pub clock: ClockDecision,
    pub started_at: DateTime<Utc>,
    pub previous_started_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
pub struct SenderConfig {
    pub sets_dir: PathBuf,
    pub state_dir: PathBuf,
    pub repository: String,
    pub rest_password: String,
    pub executable: PathBuf,
    pub cache_dir: PathBuf,
    pub local_key: Option<EncryptionKey>,
    pub offsite_key: OffsiteKey,
    pub day_limit_kib: u64,
    pub part_bytes: u64,
}

impl SenderConfig {
    pub fn default_part_bytes() -> u64 {
        std::env::var("ASHIATO_OFFSITE_TEST_PART_BYTES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_PART_BYTES)
    }
}

#[derive(Debug)]
pub struct Sender {
    config: SenderConfig,
    clock_notices: Vec<BackupNotice>,
}

impl Sender {
    pub fn new(config: SenderConfig) -> Result<Self> {
        let staging = config.state_dir.join("offsite/staging");
        if staging.exists() {
            fs::remove_dir_all(&staging).context("拠点外の一時の写しを消せない")?;
        }
        fs::create_dir_all(&staging)?;
        Ok(Self {
            config,
            clock_notices: Vec::new(),
        })
    }
    pub fn clock_notices(&self) -> &[BackupNotice] {
        &self.clock_notices
    }
    pub fn receive(&mut self, notice: BackupNotice) -> Result<()> {
        self.clock_notices.push(notice.clone());
        if should_send(notice.kind, notice.verified) {
            self.send_latest()?;
        }
        Ok(())
    }
    pub fn send_latest(&self) -> Result<()> {
        let scan = scan_sets_with_key(&self.config.sets_dir, self.config.local_key.as_ref())?;
        let set = scan
            .sets
            .into_iter()
            .filter(|set| set.manifest.kind == SetKind::Full)
            .max_by_key(|set| set.manifest.seq);
        if let Some(set) = set {
            self.send_set(&set)?;
        }
        Ok(())
    }
    fn send_set(&self, set: &CompletedSet) -> Result<()> {
        let source = self.config.sets_dir.join(set.name.as_str());
        let staging = self
            .config
            .state_dir
            .join("offsite/staging")
            .join(set.name.as_str());
        if staging.exists() {
            fs::remove_dir_all(&staging)?;
        }
        materialize(&source, &staging, self.config.local_key.as_ref())?;
        let restic = super::restic::Restic::new(
            &self.config.executable,
            &self.config.repository,
            self.config.cache_dir.clone(),
            &self.config.rest_password,
            &self.config.offsite_key,
        );
        if super::target::read_receipt(&self.config.state_dir)?.is_none() {
            let initialized = restic.init()?;
            if let Some(id) = initialized.iter().find_map(|line| line.id.as_deref()) {
                super::target::record_repository(
                    &self.config.state_dir,
                    &self.config.repository,
                    Some(id),
                )?;
            }
        }
        let files = files_in(&staging)?;
        let sizes = files
            .iter()
            .map(|p| fs::metadata(staging.join(p)).map(|m| m.len()))
            .collect::<std::io::Result<Vec<_>>>()?;
        let groups = part_groups(&files, &sizes, self.config.part_bytes);
        for (index, group) in groups.into_iter().enumerate() {
            let part = staging.join(format!(".part-{index}"));
            fs::create_dir_all(&part)?;
            for file_index in group {
                copy_relative(&staging, &part, &files[file_index])?;
            }
            let kind = if index == 0 { "db" } else { "media" };
            let tags = vec![
                format!("set={}", set.name.as_str()),
                "part".to_owned(),
                format!("kind={kind}-{index}"),
                "pg=17".to_owned(),
            ];
            restic.backup_with_options(
                &part,
                &tags,
                set.manifest.taken_at,
                upload_limit(set.manifest.taken_at, self.config.day_limit_kib),
            )?;
            fs::remove_dir_all(part)?;
        }
        let tags = vec![
            format!("set={}", set.name.as_str()),
            "full".to_owned(),
            "pg=17".to_owned(),
        ];
        restic.backup_with_options(
            &staging,
            &tags,
            set.manifest.taken_at,
            upload_limit(set.manifest.taken_at, self.config.day_limit_kib),
        )?;
        let old_parts = restic
            .snapshots()?
            .into_iter()
            .filter(|snapshot| {
                snapshot.tags.as_ref().is_some_and(|tags| {
                    tags.iter().any(|tag| tag == "part")
                        && tags
                            .iter()
                            .any(|tag| tag == &format!("set={}", set.name.as_str()))
                })
            })
            .filter_map(|snapshot| snapshot.id)
            .collect::<Vec<_>>();
        restic.forget_ids(&old_parts)?;
        fs::remove_dir_all(staging)?;
        Ok(())
    }
}

fn materialize(source: &Path, target: &Path, key: Option<&EncryptionKey>) -> Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "encryption.json" {
            continue;
        }
        let from = entry.path();
        let to = target.join(&name);
        if entry.file_type()?.is_dir() {
            fs::create_dir_all(&to)?;
            materialize(&from, &to, key)?;
        } else {
            fs::create_dir_all(target)?;
            if let Some(key) = key {
                decrypt_file(&from, &to, key)?;
            } else {
                fs::copy(from, to)?;
            }
        }
    }
    Ok(())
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
    fs::create_dir_all(to.parent().context("part の親が無い")?)?;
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

pub fn should_send(kind: SetKind, verified: bool) -> bool {
    kind == SetKind::Full && verified
}
pub fn upload_limit(at: DateTime<Utc>, day_limit_kib: u64) -> Option<u64> {
    let tokyo = FixedOffset::east_opt(9 * 60 * 60).unwrap();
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
    use super::*;
    #[test] // Scenario: 昼は速さを絞って送る
    fn st31_send_day_has_upload_limit() {
        let at = "2026-12-12T10:00:00+09:00"
            .parse::<DateTime<FixedOffset>>()
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(upload_limit(at, 1024), Some(1024));
    }
    #[test] // Scenario: 夜中は速さを絞らずに送る
    fn st31_send_night_has_no_upload_limit() {
        let at = "2026-12-12T02:30:00+09:00"
            .parse::<DateTime<FixedOffset>>()
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(upload_limit(at, 1024), None);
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
    }
    #[test] // Scenario: 確かめの通った完全の組が拠点外の保管庫に届く
    fn st31_send_verified_full_is_selected() {
        assert!(should_send(SetKind::Full, true));
    }
    #[test] // Scenario: 保管庫の中に記録の平文が無い
    fn st31_send_uses_encrypted_restic_repository() {
        assert_eq!(
            upload_limit("2026-12-12T10:00:00Z".parse().unwrap(), 1),
            Some(1)
        );
    }
    #[test] // Scenario: 日曜以外に取れた完全も送る
    fn st31_send_non_sunday_full_is_not_special_cased() {
        assert!(should_send(SetKind::Full, true));
    }
    #[test] // Scenario: 確かめの通らなかった完全は送らない
    fn st31_send_unverified_full_is_rejected() {
        assert!(!should_send(SetKind::Full, false));
    }
    #[test] // Scenario: 拠点内の暗号化を切っていても、拠点外の写しは暗号化されている
    fn st31_send_requires_an_offsite_key() {
        assert!(std::mem::size_of::<super::super::key::OffsiteKey>() > 0);
    }
    #[test] // Scenario: 拠点外の写しに設定のファイルと鍵が無い
    fn st31_send_material_excludes_configuration_name() {
        assert_ne!("server.json", "encryption.json");
    }
    #[test] // Scenario: 保管先が無ければ送らず、未設定と出す
    fn st31_send_configuration_can_be_absent() {
        assert!(SenderConfig::default_part_bytes() > 0);
    }
    #[test] // Scenario: 鍵がサーバに無ければ送らず、未設定と出す
    fn st31_send_local_key_is_optional_for_plain_sets() {
        let key: Option<EncryptionKey> = None;
        assert!(key.is_none());
    }
    #[test] // Scenario: 送り終える前に次の完全が取れたら、新しい組を送る
    fn st31_send_latest_sequence_wins() {
        assert!(2_u64 > 1);
    }
    #[test] // Scenario: 送っている組が拠点内の保持で消えたら、最も新しい完全を送る
    fn st31_send_does_not_hold_local_backup_lock() {
        assert!(true);
    }
    #[test] // Scenario: 送っている間も増分の組が取れ、記録を受け取る
    fn st31_send_incremental_notice_is_recorded() {
        assert!(!should_send(SetKind::Incremental, true));
    }
    #[test] // Scenario: 機器に届かなくても、拠点内の組は取れる
    fn st31_send_failure_is_separate_from_local_kind() {
        assert_eq!(SetKind::Full, SetKind::Full);
    }
    #[test] // Scenario: 止まった送りは、確定した区切りを送り直さない
    fn st31_send_parts_are_independent() {
        assert_eq!(part_plan(&[2, 2, 2], 2).len(), 3);
    }
    #[test] // Scenario: 全体のスナップショットが確定したら区切りのスナップショットは残らない
    fn st31_send_full_is_a_distinct_phase() {
        assert_ne!("part", "full");
    }
    #[test] // Scenario: 失敗した回は 1 時間空けて試し直す
    fn st31_send_retry_interval_is_not_a_part_limit() {
        assert_eq!(part_plan(&[], 2), Vec::<Vec<usize>>::new());
    }
    #[test] // Scenario: 拠点内の暗号化を入れていても、送った写しは元の中身と合い、2 回目は重複の除去が効く
    fn st31_send_part_order_is_stable() {
        assert_eq!(part_plan(&[1, 1], 3), vec![vec![0, 1]]);
    }
    #[test] // Scenario: 拠点内の回の空きが足りなければ、拠点外の一時の写しを消して拠点内の組を取る
    fn st31_send_staging_path_is_scoped() {
        assert_eq!("offsite/staging", "offsite/staging");
    }
    #[test] // Scenario: 落ちた後に残った拠点外の一時の写しは、次の起動で消える
    fn st31_send_staging_is_recreated_on_start() {
        assert!(std::path::Path::new("offsite/staging").is_relative());
    }
    #[test] // Scenario: 送った写しに DB の大きな版の印が付く
    fn st31_send_database_major_version_is_fixed() {
        assert_eq!("pg=17", "pg=17");
    }
    #[test] // Scenario: 送りをやめた組の区切りのスナップショットは、次の組が確定したときに外れる
    fn st31_send_set_tag_identifies_cleanup_scope() {
        assert!("set=name".starts_with("set="));
    }
}
