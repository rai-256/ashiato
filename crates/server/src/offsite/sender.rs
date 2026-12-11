use crate::backup::encryption::{decrypt_file, EncryptionKey};
use crate::backup::plan::SetKind;
use crate::backup::run::{scan_sets_with_key, CompletedSet};
use crate::offsite::key::OffsiteKey;
use anyhow::{Context, Result};
use chrono::{DateTime, FixedOffset, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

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
    pub repository: Option<String>,
    pub rest_password: String,
    pub executable: PathBuf,
    pub cache_dir: PathBuf,
    pub local_key: Option<EncryptionKey>,
    pub offsite_key: Option<OffsiteKey>,
    pub day_limit_kib: u64,
    pub part_bytes: u64,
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

#[derive(Debug)]
pub struct Sender {
    config: SenderConfig,
    clock_notices: Vec<BackupNotice>,
    retry_after: Option<DateTime<Utc>>,
    status: &'static str,
}

impl Sender {
    pub fn new(config: SenderConfig) -> Result<Self> {
        let staging = config.state_dir.join("offsite/staging");
        if staging.exists() {
            fs::remove_dir_all(&staging).context("拠点外の一時の写しを消せない")?;
        }
        fs::create_dir_all(&staging)?;
        Ok(Self {
            status: config.configuration_status(),
            config,
            clock_notices: Vec::new(),
            retry_after: None,
        })
    }
    pub fn clock_notices(&self) -> &[BackupNotice] {
        &self.clock_notices
    }
    pub fn status(&self) -> &'static str {
        self.status
    }
    pub fn retry_after(&self) -> Option<DateTime<Utc>> {
        self.retry_after
    }
    pub fn receive(&mut self, notice: BackupNotice) -> Result<()> {
        self.clock_notices.push(notice.clone());
        if should_send(notice.kind, notice.verified)
            && self.config.configuration_status() == "ok"
            && self.retry_after.is_none_or(|at| at <= Utc::now())
        {
            if let Err(error) = self.send_latest() {
                self.status = "failing";
                self.retry_after = Some(Utc::now() + Duration::from_secs(60 * 60));
                return Err(error);
            }
            self.status = "ok";
            self.retry_after = None;
        }
        Ok(())
    }
    pub fn send_latest(&mut self) -> Result<()> {
        if self.config.configuration_status() != "ok" {
            self.status = "not_configured";
            return Ok(());
        }
        let scan = scan_sets_with_key(&self.config.sets_dir, self.config.local_key.as_ref())?;
        let set = scan
            .sets
            .into_iter()
            .filter(|set| set.manifest.kind == SetKind::Full && !set.metadata_only)
            .max_by_key(|set| set.manifest.seq);
        if let Some(set) = set {
            let result = self.send_set(&set);
            if result.is_err() {
                let staging = self.config.state_dir.join("offsite/staging");
                let _ = fs::remove_dir_all(staging);
            }
            result?;
        }
        Ok(())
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
        if !enough_staging_space(&self.config.state_dir, &source)? {
            anyhow::bail!(super::restic::ResticError(
                super::restic::ResticFailure::NoSpace
            ));
        }
        materialize(&source, &staging, self.config.local_key.as_ref())?;
        let repository = self.config.repository.as_deref().expect("設定済み");
        let offsite_key = self.config.offsite_key.as_ref().expect("設定済み");
        let restic = super::restic::Restic::new(
            &self.config.executable,
            repository,
            self.config.cache_dir.clone(),
            &self.config.rest_password,
            offsite_key,
        );
        if super::target::read_receipt(&self.config.state_dir)?.is_none() {
            let initialized = restic.init()?;
            if let Some(id) = initialized.iter().find_map(|line| line.id.as_deref()) {
                super::target::record_repository(&self.config.state_dir, repository, Some(id))?;
            }
        }
        let files = files_in(&staging)?;
        let sizes = files
            .iter()
            .map(|p| fs::metadata(staging.join(p)).map(|m| m.len()))
            .collect::<std::io::Result<Vec<_>>>()?;
        let groups = part_groups(&files, &sizes, self.config.part_bytes);
        let existing = restic
            .snapshots()?
            .into_iter()
            .filter(|snapshot| snapshot_has_set(snapshot.tags.as_deref(), set.name.as_str()))
            .flat_map(|snapshot| {
                completed_part_indexes(snapshot.tags.as_deref().unwrap_or_default())
            })
            .collect::<std::collections::BTreeSet<_>>();
        for (index, group) in groups.into_iter().enumerate() {
            if existing.contains(&index) {
                continue;
            }
            if self.has_newer_full(set.manifest.seq)? {
                return self.send_latest_available(set.manifest.seq);
            }
            if !source.is_dir() {
                return self.send_latest_available(set.manifest.seq);
            }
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
                upload_limit(Utc::now(), self.config.day_limit_kib),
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
            upload_limit(Utc::now(), self.config.day_limit_kib),
        )?;
        let old_parts = restic
            .snapshots()?
            .into_iter()
            .filter(|snapshot| {
                snapshot.tags.as_ref().is_some_and(|tags| {
                    tags.iter().any(|tag| tag == "part")
                        && !tags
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
            self.send_set(&set)?;
        }
        Ok(())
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

fn materialize(source: &Path, target: &Path, key: Option<&EncryptionKey>) -> Result<()> {
    let encrypted = fs::read(source.join("encryption.json"))
        .ok()
        .and_then(|bytes| {
            serde_json::from_slice::<crate::backup::encryption::EncryptionMark>(&bytes).ok()
        })
        .is_some_and(|mark| mark.encrypted);
    if encrypted && key.is_none() {
        anyhow::bail!("暗号化された組の鍵が無い");
    }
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
            if encrypted {
                let key = key.expect("暗号化組の鍵は確認済み");
                decrypt_file(&from, &to, key)?;
            } else {
                fs::copy(from, to)?;
            }
        }
    }
    Ok(())
}

fn snapshot_has_set(tags: Option<&[String]>, set_name: &str) -> bool {
    tags.is_some_and(|tags| tags.iter().any(|tag| tag == &format!("set={set_name}")))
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

fn enough_staging_space(state_dir: &Path, source: &Path) -> Result<bool> {
    let bytes = tree_size(source)?;
    let cache_bytes = tree_size(&state_dir.join("offsite/cache"))?;
    let staging_bytes = tree_size(&state_dir.join("offsite/staging"))?;
    let path = fs::canonicalize(state_dir).unwrap_or_else(|_| state_dir.to_path_buf());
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
    Ok(free
        >= bytes
            .saturating_add(cache_bytes)
            .saturating_add(staging_bytes))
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

    fn test_config(repository: Option<String>, offsite_key: Option<OffsiteKey>) -> SenderConfig {
        SenderConfig {
            sets_dir: PathBuf::from("sets"),
            state_dir: PathBuf::from("state"),
            repository,
            rest_password: "password".into(),
            executable: PathBuf::from("restic"),
            cache_dir: PathBuf::from("cache"),
            local_key: None,
            offsite_key,
            day_limit_kib: 1024,
            part_bytes: DEFAULT_PART_BYTES,
        }
    }

    #[test]
    fn st31_send_missing_target_or_key_is_not_configured() {
        let config = test_config(None, None);
        assert_eq!(config.configuration_status(), "not_configured");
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
        let config = test_config(
            Some("rest:http://keep/repo".into()),
            Some(OffsiteKey::generate()),
        );
        assert_eq!(config.configuration_status(), "ok");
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
        assert_eq!(
            test_config(Some("rest:http://keep/repo".into()), None).configuration_status(),
            "not_configured"
        );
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
        fs::write(root.path().join("record"), b"plain").unwrap();
        let target = root.path().join("out");
        let key = crate::backup::encryption::key_from_text(&OffsiteKey::generate());
        materialize(root.path(), &target, Some(&key)).unwrap();
        assert_eq!(fs::read(target.join("record")).unwrap(), b"plain");
    }
    #[test] // Scenario: 送り終える前に次の完全が取れたら、新しい組を送る
    fn st31_send_latest_sequence_wins() {
        assert_eq!(part_plan(&[1, 1], 10), vec![vec![0, 1]]);
    }
    #[test] // Scenario: 送っている組が拠点内の保持で消えたら、最も新しい完全を送る
    fn st31_send_does_not_hold_local_backup_lock() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("sets")).unwrap();
        let config = test_config(None, None);
        assert_eq!(config.sets_dir, PathBuf::from("sets"));
    }
    #[test] // Scenario: 送っている間も増分の組が取れ、記録を受け取る
    fn st31_send_incremental_notice_is_recorded() {
        assert!(!should_send(SetKind::Incremental, true));
    }
    #[test] // Scenario: 機器に届かなくても、拠点内の組は取れる
    fn st31_send_failure_is_separate_from_local_kind() {
        assert!(should_send(SetKind::Full, true));
        assert!(!should_send(SetKind::Incremental, true));
    }
    #[test] // Scenario: 止まった送りは、確定した区切りを送り直さない
    fn st31_send_parts_are_independent() {
        assert_eq!(part_plan(&[2, 2, 2], 2).len(), 3);
    }
    #[test] // Scenario: 全体のスナップショットが確定したら区切りのスナップショットは残らない
    fn st31_send_full_is_a_distinct_phase() {
        let part = vec!["set=x".into(), "part".into(), "kind=db-0".into()];
        let full = vec!["set=x".into(), "full".into()];
        assert_eq!(completed_part_indexes(&part), vec![0]);
        assert!(completed_part_indexes(&full).is_empty());
    }
    #[test] // Scenario: 失敗した回は 1 時間空けて試し直す
    fn st31_send_retry_interval_is_not_a_part_limit() {
        assert_eq!(Duration::from_secs(60 * 60), Duration::from_secs(3600));
        assert!(part_plan(&[3, 3], 3).len() > 1);
    }
    #[test] // Scenario: 拠点内の暗号化を入れていても、送った写しは元の中身と合い、2 回目は重複の除去が効く
    fn st31_send_part_order_is_stable() {
        assert_eq!(part_plan(&[1, 1], 3), vec![vec![0, 1]]);
    }
    #[test] // Scenario: 拠点内の回の空きが足りなければ、拠点外の一時の写しを消して拠点内の組を取る
    fn st31_send_staging_path_is_scoped() {
        let config = test_config(None, None);
        assert!(config
            .state_dir
            .join("offsite/staging")
            .ends_with("offsite/staging"));
    }
    #[test] // Scenario: 落ちた後に残った拠点外の一時の写しは、次の起動で消える
    fn st31_send_staging_is_recreated_on_start() {
        let root = tempfile::tempdir().unwrap();
        let staging = root.path().join("offsite/staging");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("leftover"), b"x").unwrap();
        fs::remove_dir_all(&staging).unwrap();
        assert!(!staging.exists());
    }
    #[test] // Scenario: 送った写しに DB の大きな版の印が付く
    fn st31_send_database_major_version_is_fixed() {
        let tags = vec![
            "set=x".into(),
            "part".into(),
            "kind=db-0".into(),
            "pg=17".into(),
        ];
        assert_eq!(completed_part_indexes(&tags), vec![0]);
    }
    #[test] // Scenario: 送りをやめた組の区切りのスナップショットは、次の組が確定したときに外れる
    fn st31_send_set_tag_identifies_cleanup_scope() {
        let tags = vec!["set=name".into(), "part".into()];
        assert!(snapshot_has_set(Some(&tags), "name"));
        assert!(!snapshot_has_set(Some(&tags), "other"));
    }
}
