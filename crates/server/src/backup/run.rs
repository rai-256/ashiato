// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 1 回の組を書く段（ST30 / design D1・D2・D3・D6・D11・D13・D20・D21（仮）・D41（仮））と、
//! その前の空きの確かめ・後の保持（D4・D5・D7・D12・D18・D22（仮）・D26（仮））。
//!
//! `<組>.part` に DB の写し → 確かめ → 原本と書庫の写し → 目録の順に書き、最後に `.part` を外す。
//! 目録の無い組と `.part` の組は取れた回に数えず、次の回の始めに片付ける。
//! 余白の残らない回は取らない。取れた回と空きが足りずに取れなかった回の後に、古い組を鎖ごと消す。
//! 写す対象は DB・原本の置き場・書庫の写しの置き場だけ（書き出し・退避・取り込み待ち・設定は渡さない）。
//!
//! 道具の出力は読まない（DB の誤りの本文をどこにも残さない）。誤りは [`FailureReason`] の語だけになる。

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use anyhow::Context as _;
use ashiato_build_stamp::Channel;
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use sqlx::PgPool;
use sysinfo::{DiskRefreshKind, Disks};

use super::files::{
    copy_files, tree_bytes, unshared_bytes, FilesManifest, FilesStage, PreviousFull,
    ARCHIVE_COPY_SUBDIR, MEDIA_SUBDIR,
};
use super::plan::{
    estimate_bytes, has_room, japan_date, retention_skip, sets_to_delete, RetentionSkip, SetInfo,
    SetKind, SetName,
};
use crate::purge_compaction::Clock;

/// 写しを取る役割（D25（仮））。
const ROLE: &str = "ashiato_backup";
const DB_SUBDIR: &str = "db";
/// DB の写しの目録（`pg_basebackup` が書く）。
const DB_MANIFEST: &str = "backup_manifest";
/// 組の目録。これがある組だけが取れた回。
const SET_MANIFEST: &str = "manifest.json";
const PART_SUFFIX: &str = ".part";

/// 置き場の載るドライブの大きさと空き（バイト）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriveSpace {
    pub total: u64,
    pub free: u64,
}

/// 置き場の載るドライブを測る。測れなければ `None`。
pub type SpaceProbe = Arc<dyn Fn(&Path) -> Option<DriveSpace> + Send + Sync>;

/// 場所を含むドライブのうち、マウントの場所がいちばん深いもの。
pub fn drive_containing(
    path: &Path,
    drives: impl IntoIterator<Item = (PathBuf, DriveSpace)>,
) -> Option<DriveSpace> {
    drives
        .into_iter()
        .filter(|(mount, _)| path.starts_with(mount))
        .max_by_key(|(mount, _)| mount.components().count())
        .map(|(_, space)| space)
}

/// 実際のドライブを測る（D26（仮））。
fn measure_drive(path: &Path) -> Option<DriveSpace> {
    // unix はリンクの先のドライブで数える。Windows の canonicalize は `\\?\` の形になり、
    // マウントの場所（`C:\`）と比べられないのでそのまま比べる
    #[cfg(unix)]
    let path = &fs::canonicalize(path).ok()?;
    let disks = Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage());
    drive_containing(
        path,
        disks.list().iter().map(|disk| {
            let space = DriveSpace {
                total: disk.total_space(),
                free: disk.available_space(),
            };
            (disk.mount_point().to_path_buf(), space)
        }),
    )
}

/// 組を書くのに要る設定。
#[derive(Clone)]
pub struct BackupConfig {
    pub channel: Channel,
    /// 組の置き場。
    pub sets_dir: PathBuf,
    /// 状態の置き場の `backups`（状態の記録と戻した印）。
    pub state_dir: PathBuf,
    /// 状態の置き場の更新の途中の印（ST58）。ある間は予定の仕事が取らない。
    pub update_mark: PathBuf,
    /// DB の接続先。
    pub host: String,
    pub port: u16,
    /// `ashiato_backup` の合言葉。
    password: Option<String>,
    pub pg_basebackup: PathBuf,
    pub pg_verifybackup: PathBuf,
    pub media_dir: Option<PathBuf>,
    pub archive_copy_dir: Option<PathBuf>,
    /// 置き場のドライブの測り方（試験はドライブの大きさと空きを差し込む）。
    pub space: SpaceProbe,
    /// 試験の差し込み: このファイルを置いて、消されるまで原本の段の手前で待つ。
    #[cfg(ashiato_test_build)]
    pause: Option<PathBuf>,
    /// 試験の差し込み: 組がまだ無ければ、予定の仕事が取る時刻と起動の後の待ちを待たずに取る。
    #[cfg(ashiato_test_build)]
    pub(super) due_now: bool,
}

impl std::fmt::Debug for BackupConfig {
    /// 合言葉は出さない。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BackupConfig")
            .field("channel", &self.channel)
            .field("sets_dir", &self.sets_dir)
            .field("state_dir", &self.state_dir)
            .finish_non_exhaustive()
    }
}

impl BackupConfig {
    /// プロセス環境を読む。
    pub fn from_env(channel: Channel) -> anyhow::Result<Self> {
        Self::from_values(channel, &std::env::vars().collect())
    }

    /// 設定の鍵（D21（仮））から組む。置き場は絶対の場所だけ。
    pub fn from_values(
        channel: Channel,
        values: &BTreeMap<String, String>,
    ) -> anyhow::Result<Self> {
        let get = |name: &str| values.get(name).filter(|v| !v.is_empty()).cloned();
        let absolute = |name: &str, path: PathBuf| {
            anyhow::ensure!(path.is_absolute(), "{name} は絶対の場所で指定する");
            Ok(path)
        };
        let service = get("ASHIATO_SERVICE_MODE").is_some();
        // 状態の置き場: サービスは設定のファイルの 2 つ上。開発は指定か、利用者のデータの置き場
        let state_root = if service {
            get("ASHIATO_SETTINGS_PATH")
                .and_then(|p| Path::new(&p).parent()?.parent().map(Path::to_path_buf))
        } else {
            get("ASHIATO_STATE_DIR").map(PathBuf::from).or_else(|| {
                get("LOCALAPPDATA")
                    .or_else(|| get("XDG_DATA_HOME"))
                    .map(PathBuf::from)
                    .or_else(|| get("HOME").map(|h| Path::new(&h).join(".local").join("share")))
                    .map(|base| base.join("ashiato"))
            })
        };
        let state_root = absolute(
            "ASHIATO_STATE_DIR",
            state_root.context("状態の置き場が決まらない")?,
        )?;
        let state_dir = state_root.join("backups");
        let sets_dir = match get("ASHIATO_BACKUP_DIR") {
            Some(dir) => absolute("ASHIATO_BACKUP_DIR", dir.into())?,
            None => state_dir.join(match channel {
                Channel::Official => "sets",
                Channel::Dev => "sets-dev",
            }),
        };
        let url = get("DATABASE_URL").context("DATABASE_URL が未設定")?;
        let target = crate::migrate_backup::dump_target(&url)?;
        let bundled = if service {
            let exe = std::env::current_exe().context("実行ファイルの場所が分からない")?;
            exe.parent().map(|dir| dir.join("pgsql").join("bin"))
        } else {
            None
        };
        let tool = |key: &str, name: &str| {
            get(key).map(PathBuf::from).unwrap_or_else(|| {
                bundled.as_ref().map_or_else(
                    || PathBuf::from(name),
                    |dir| dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)),
                )
            })
        };
        let media_dir = match crate::media::media_dir(get) {
            Some((dir, setting)) => Some(absolute(setting, dir)?),
            None => None,
        };
        let copies = crate::archive::config::from_values(values)?.copy_dir;
        Ok(Self {
            channel,
            sets_dir,
            state_dir,
            update_mark: state_root.join("update").join("state.json"),
            host: target.host,
            port: target.port,
            password: get("ASHIATO_BACKUP_ROLE_PASSWORD"),
            pg_basebackup: tool("PG_BASEBACKUP", "pg_basebackup"),
            pg_verifybackup: tool("PG_VERIFYBACKUP", "pg_verifybackup"),
            media_dir,
            archive_copy_dir: Some(copies).filter(|dir| !dir.as_os_str().is_empty()),
            space: Arc::new(measure_drive),
            #[cfg(ashiato_test_build)]
            pause: get("ASHIATO_SERVER_TEST_BACKUP_PAUSE").map(PathBuf::from),
            #[cfg(ashiato_test_build)]
            due_now: get("ASHIATO_SERVER_TEST_BACKUP_NOW").is_some(),
        })
    }

    fn per_channel(&self, official: &str, dev: &str) -> PathBuf {
        self.state_dir.join(match self.channel {
            Channel::Official => official,
            Channel::Dev => dev,
        })
    }

    /// 状態の記録（D27（仮））。
    pub fn status_file(&self) -> PathBuf {
        self.per_channel("status.json", "status-dev.json")
    }

    /// 手で戻す手順が置く「戻した」の印（D11）。
    pub fn restored_mark(&self) -> PathBuf {
        self.per_channel("restored", "restored-dev")
    }
}

/// 組の目録 `manifest.json`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetManifest {
    pub kind: SetKind,
    /// 通し番号（取れた順に増える）。
    pub seq: u64,
    /// 依る組の名前（完全は無い）。
    pub depends_on: Option<String>,
    /// 組の時刻（取り始めた時刻）。
    pub taken_at: DateTime<Utc>,
    /// DB の写しの `backup_manifest` の SHA-256。
    pub db_manifest_sha256: String,
    #[serde(flatten)]
    pub files: FilesManifest,
}

/// 取れた組（目録の読めた組）。
#[derive(Debug, Clone)]
pub struct CompletedSet {
    pub name: SetName,
    pub manifest: SetManifest,
}

impl CompletedSet {
    /// 判定（`plan`）に渡す形。
    pub(super) fn info(&self) -> SetInfo {
        SetInfo {
            name: self.name.clone(),
            kind: self.manifest.kind,
            seq: self.manifest.seq,
            taken_at: self.manifest.taken_at,
            // 組の名前でない依り先は組を指さないので、依り先なしと同じに扱う
            depends_on: self.manifest.depends_on.as_deref().and_then(SetName::parse),
        }
    }
}

/// 組の置き場の中身。組の名前でないものは含めない。
#[derive(Debug, Default)]
pub struct Scan {
    /// 取れた組（通し番号の順）。
    pub sets: Vec<CompletedSet>,
    /// 目録はあるが読めない組。数えないが、消さない。
    pub unreadable: Vec<SetName>,
    /// `.part` の組と目録の無い組のフォルダ（名前の順）。次の回が片付ける。
    pub leftovers: Vec<PathBuf>,
}

/// 組の置き場を読む。
pub fn scan_sets(sets_dir: &Path) -> io::Result<Scan> {
    let mut scan = Scan::default();
    for entry in fs::read_dir(sets_dir)? {
        let entry = entry?;
        let Ok(folder) = entry.file_name().into_string() else {
            continue;
        };
        let stem = folder.strip_suffix(PART_SUFFIX);
        let Some(name) = SetName::parse(stem.unwrap_or(&folder)) else {
            continue;
        };
        if !entry.file_type()?.is_dir() {
            continue;
        }
        if stem.is_some() {
            scan.leftovers.push(entry.path());
            continue;
        }
        match fs::read(entry.path().join(SET_MANIFEST)) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(manifest) => scan.sets.push(CompletedSet { name, manifest }),
                Err(_) => scan.unreadable.push(name),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => scan.leftovers.push(entry.path()),
            Err(_) => scan.unreadable.push(name),
        }
    }
    scan.sets.sort_by_key(|set| set.manifest.seq);
    scan.leftovers.sort();
    Ok(scan)
}

/// 回が失敗した理由。状態の口とログに出す語はこれだけ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FailureReason {
    /// 余白が残らない（空きを測れないときも）。
    NoSpace,
    DbCopyFailed,
    VerifyFailed,
    MediaCopyFailed,
    ManifestUnwritable,
}

impl FailureReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoSpace => "no_space",
            Self::DbCopyFailed => "db_copy_failed",
            Self::VerifyFailed => "verify_failed",
            Self::MediaCopyFailed => "media_copy_failed",
            Self::ManifestUnwritable => "manifest_unwritable",
        }
    }
}

/// 最後に取れた組。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastSuccess {
    pub name: String,
    pub seq: u64,
    pub kind: SetKind,
    pub at: DateTime<Utc>,
}

/// 最後の失敗。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LastFailure {
    pub at: DateTime<Utc>,
    pub reason: FailureReason,
}

/// 最後に古い組を消さなかった回（D18）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RetentionSkipped {
    pub at: DateTime<Utc>,
    pub reason: RetentionSkip,
}

/// 状態の記録 `status.json`。1 回ごとに書き直す。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StatusRecord {
    pub last_success: Option<LastSuccess>,
    pub last_failure: Option<LastFailure>,
    /// その日（日本時間）の失敗の時刻。起き直しても回数と間を数え直さない（D33）。
    pub recent_failures: Vec<DateTime<Utc>>,
    pub retention_skipped: Option<RetentionSkipped>,
    /// 次に取れる回まで完全にする（DB の写しの確かめが通らなかった）。
    pub full_required: bool,
}

/// 状態の記録を読む。無ければ空。壊れていれば、前の回が分からないので次の回を完全にする。
pub fn read_status(config: &BackupConfig) -> StatusRecord {
    let unknown = StatusRecord {
        full_required: true,
        ..StatusRecord::default()
    };
    match fs::read(config.status_file()) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or(unknown),
        Err(e) if e.kind() == io::ErrorKind::NotFound => StatusRecord::default(),
        Err(_) => unknown,
    }
}

/// 予定を待たずに 1 回の組を書き、状態の記録を書き直す。`requested` が増分でも、
/// 前の回に積めないとき（D11）は完全にする。取れた回と空きが足りなかった回は、続けて保持を走らせる（D12）。
/// 同時に 2 つ走らせないのは呼ぶ側の役目（D8）。
pub async fn run_once(
    pool: &PgPool,
    config: &BackupConfig,
    requested: SetKind,
    clock: &Clock,
) -> Result<CompletedSet, FailureReason> {
    let mut status = read_status(config);
    // 回の始めに印があるときだけ消す（回の途中に置かれた印は次の回に効かせる）
    let restored = config.restored_mark().try_exists().unwrap_or(true);
    let started = clock();
    // 時計の守りは、この回より前の最後の成功と比べる（D18）
    let previous_success = status.last_success.as_ref().map(|s| s.at);
    let result = take(pool, config, requested, restored, &status, started).await;
    match &result {
        Ok(set) => {
            status.last_success = Some(LastSuccess {
                name: set.name.as_str().to_owned(),
                seq: set.manifest.seq,
                kind: set.manifest.kind,
                at: set.manifest.taken_at,
            });
            status.full_required = false;
            tracing::info!(kind = "backup", reason = "taken", "組を取った");
            if restored && fs::remove_file(config.restored_mark()).is_err() {
                tracing::warn!(kind = "backup_restored_mark_kept", "戻した印を消せない");
            }
        }
        Err(reason) => {
            let at = clock();
            status.last_failure = Some(LastFailure {
                at,
                reason: *reason,
            });
            status
                .recent_failures
                .retain(|f| japan_date(*f) == japan_date(at));
            status.recent_failures.push(at);
            status.full_required |= *reason == FailureReason::VerifyFailed;
            tracing::warn!(kind = "backup", reason = reason.as_str(), "組を取れない");
        }
    }
    let doomed = match &result {
        Ok(_) | Err(FailureReason::NoSpace) => {
            let taken = result.as_ref().ok().map(|set| &set.name);
            retention(config, &mut status, started, previous_success, taken)
        }
        Err(_) => Vec::new(),
    };
    // 消す途中で落ちても回の結果が残るように、記録を先に書く
    if write_status(config, &status).is_err() {
        tracing::error!(kind = "backup_status_unwritable", "状態の記録を書けない");
    }
    if !doomed.is_empty() {
        let sets_dir = config.sets_dir.clone();
        if blocking(move || delete_sets(&sets_dir, &doomed))
            .await
            .is_none_or(|deleted| deleted.is_err())
        {
            tracing::warn!(kind = "backup_retention_failed", "古い組を消し切れない");
        }
    }
    result
}

/// この回の保持（D12）で消す組を、新しい順に返す。時計が狂ったと見える回は理由を記録して何も返さない。
/// `taken` はこの回に取れた組、`previous_success` はこの回より前の最後の成功の時刻。
fn retention(
    config: &BackupConfig,
    status: &mut StatusRecord,
    started: DateTime<Utc>,
    previous_success: Option<DateTime<Utc>>,
    taken: Option<&SetName>,
) -> Vec<SetName> {
    // 見るのは組の置き場の直下の組の名前だけ（移行の前の退避は入らない。D7）
    let Ok(scan) = scan_sets(&config.sets_dir) else {
        tracing::warn!(kind = "backup_retention_failed", "組の置き場を読めない");
        return Vec::new();
    };
    let sets: Vec<SetInfo> = scan.sets.iter().map(CompletedSet::info).collect();
    // 記録が無くなっていれば、置き場の 1 つ前の組と比べる
    let previous_success = previous_success.or_else(|| {
        sets.iter()
            .rfind(|set| Some(&set.name) != taken)
            .map(|set| set.taken_at)
    });
    if let Some(reason) = retention_skip(started, previous_success, &sets) {
        status.retention_skipped = Some(RetentionSkipped {
            at: started,
            reason,
        });
        tracing::warn!(
            kind = "backup",
            reason = reason.as_str(),
            "古い組を消さない"
        );
        return Vec::new();
    }
    let doomed = sets_to_delete(&sets, japan_date(started));
    // 残す組が目録の読めない組に依るなら、その鎖がどこまで遡るか分からないので消さない
    let leaving: HashSet<&SetName> = doomed.iter().collect();
    let unknown_chain = sets
        .iter()
        .filter(|set| !leaving.contains(&set.name))
        .filter_map(|set| set.depends_on.as_ref())
        .any(|parent| scan.unreadable.contains(parent));
    if unknown_chain {
        tracing::warn!(
            kind = "backup_retention_held",
            "残す組が目録の読めない組に依るので、古い組を消さない"
        );
        return Vec::new();
    }
    doomed
}

/// 組を順に消す。先に目録を外して取れた組から除く。消せない組があればそこで止める
/// （順は新しい組からなので、残った組はそれが依る組を失わない）。
fn delete_sets(sets_dir: &Path, names: &[SetName]) -> io::Result<()> {
    for name in names {
        let dir = sets_dir.join(name.as_str());
        fs::remove_file(dir.join(SET_MANIFEST))?;
        sync_dir(&dir)?;
        remove_tree(&dir)?;
    }
    sync_dir(sets_dir)
}

async fn take(
    pool: &PgPool,
    config: &BackupConfig,
    requested: SetKind,
    restored: bool,
    status: &StatusRecord,
    started: DateTime<Utc>,
) -> Result<CompletedSet, FailureReason> {
    use FailureReason::{DbCopyFailed, ManifestUnwritable, MediaCopyFailed, VerifyFailed};

    create_private_dir(&config.sets_dir).map_err(|_| DbCopyFailed)?;
    let scan = scan_sets(&config.sets_dir).map_err(|_| DbCopyFailed)?;
    let previous = scan.sets.last();
    let parent = match previous {
        Some(previous)
            if requested == SetKind::Incremental
                && !restored
                && !status.full_required
                && latest_is_readable(previous, &scan, status) =>
        {
            extendable(pool, config, previous, &scan.sets)
                .await
                .then_some(previous)
        }
        _ => None,
    };
    let seq = 1 + previous
        .map_or(0, |p| p.manifest.seq)
        .max(status.last_success.as_ref().map_or(0, |s| s.seq));

    let mut kind = match parent {
        Some(_) => SetKind::Incremental,
        None => SetKind::Full,
    };
    // 要らない残りは空きを確かめる前に片付ける。引き継ぐ残りは、この回が取れなくても残る
    let adopted = {
        let leftovers = scan.leftovers.clone();
        blocking(move || clean_leftovers(&leftovers))
            .await
            .and_then(Result::ok)
            .ok_or(DbCopyFailed)?
    };
    ensure_room(pool, config, kind, &scan.sets, adopted.as_deref()).await?;
    let (mut name, mut taken_at) = free_name(&config.sets_dir, &scan.leftovers, started, kind);
    let mut part = part_dir(&config.sets_dir, &name);
    {
        let part = part.clone();
        blocking(move || prepare_part(adopted.as_deref(), &part))
            .await
            .and_then(Result::ok)
            .ok_or(DbCopyFailed)?;
    }

    let parent_manifest = parent.map(|p| db_manifest_path(&config.sets_dir.join(p.name.as_str())));
    let mut copied = copy_database(config, &part, parent_manifest.as_deref()).await;
    let mut depends_on = parent.map(|p| p.name.as_str().to_owned());
    // 増分を断られた理由は道具の言語で変わるので読まない。同じ回で完全を 1 回試す（D41（仮））
    if !copied && parent.is_some() {
        remove_tree(&part.join(DB_SUBDIR)).map_err(|_| DbCopyFailed)?;
        // 完全は増分の見込みより大きいので、空きを確かめ直す
        if let Err(reason) = ensure_room(pool, config, SetKind::Full, &scan.sets, Some(&part)).await
        {
            // 引き継いだ原本があれば残り、空の書きかけだけが消える
            let _ = fs::remove_dir(&part);
            return Err(reason);
        }
        kind = SetKind::Full;
        depends_on = None;
        (name, taken_at) = free_name(&config.sets_dir, &[], started, kind);
        let full_part = part_dir(&config.sets_dir, &name);
        fs::rename(&part, &full_part).map_err(|_| DbCopyFailed)?;
        part = full_part;
        copied = copy_database(config, &part, None).await;
    }
    if !copied {
        return Err(DbCopyFailed);
    }
    let mut verify = Command::new(&config.pg_verifybackup);
    verify.arg(part.join(DB_SUBDIR)).env_remove("PGPASSWORD");
    if !succeeds(verify).await {
        return Err(VerifyFailed);
    }
    let db_manifest_sha256 = sha256(&fs::read(db_manifest_path(&part)).map_err(|_| VerifyFailed)?);

    #[cfg(ashiato_test_build)]
    pause(config).await;

    let files = {
        let previous_files = previous.map(|p| p.manifest.files.clone());
        let previous_full = scan
            .sets
            .iter()
            .rfind(|s| s.manifest.kind == SetKind::Full)
            .map(|s| {
                (
                    config.sets_dir.join(s.name.as_str()),
                    s.manifest.files.clone(),
                )
            });
        let (set_dir, media_dir, archive_copy_dir) = (
            part.clone(),
            config.media_dir.clone(),
            config.archive_copy_dir.clone(),
        );
        blocking(move || {
            copy_files(&FilesStage {
                kind,
                set_dir: &set_dir,
                media_dir: media_dir.as_deref(),
                archive_copy_dir: archive_copy_dir.as_deref(),
                previous: previous_files.as_ref(),
                previous_full: previous_full
                    .as_ref()
                    .map(|(dir, files)| PreviousFull { dir, files }),
                link: |from, to| fs::hard_link(from, to),
            })
        })
        .await
        .and_then(Result::ok)
        .ok_or(MediaCopyFailed)?
    };

    if files.skipped_links > 0 {
        tracing::warn!(
            kind = "backup_skipped_links",
            count = files.skipped_links,
            "置き場の中のリンクは写さない"
        );
    }

    let manifest = SetManifest {
        kind,
        seq,
        depends_on,
        taken_at,
        db_manifest_sha256,
        files,
    };
    finish(&config.sets_dir, &part, &name, &manifest).map_err(|_| ManifestUnwritable)?;
    Ok(CompletedSet { name, manifest })
}

/// 写す見込みの大きさ（D4）を足しても置き場のドライブに余白（D22（仮））が残るかを確かめる。
/// 空きを測れないときも取らない。
async fn ensure_room(
    pool: &PgPool,
    config: &BackupConfig,
    kind: SetKind,
    sets: &[CompletedSet],
    partial: Option<&Path>,
) -> Result<(), FailureReason> {
    let database: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
        .fetch_one(pool)
        .await
        .map_err(|_| FailureReason::DbCopyFailed)?;
    let latest = |kind| sets.iter().rfind(|s| s.manifest.kind == kind);
    let previous_full = latest(SetKind::Full).map(|s| s.manifest.files.clone());
    let previous_incremental =
        latest(SetKind::Incremental).map(|s| config.sets_dir.join(s.name.as_str()));
    let (media_dir, archive_copy_dir, partial, sets_dir, space) = (
        config.media_dir.clone(),
        config.archive_copy_dir.clone(),
        partial.map(Path::to_path_buf),
        config.sets_dir.clone(),
        config.space.clone(),
    );
    let measured = blocking(move || {
        let (unshared, previous_bytes) = match kind {
            SetKind::Full => (
                unshared_bytes(
                    media_dir.as_deref(),
                    archive_copy_dir.as_deref(),
                    previous_full.as_ref(),
                    partial.as_deref(),
                )?,
                None,
            ),
            // 前の増分の大きさを読めなければ、無いとき（DB の大きさ）と同じに数える
            SetKind::Incremental => (
                0,
                previous_incremental.and_then(|dir| tree_bytes(&dir).ok()),
            ),
        };
        io::Result::Ok((unshared, previous_bytes, space(&sets_dir)))
    })
    .await;
    let Some(Ok((unshared, previous_bytes, drive))) = measured else {
        return Err(FailureReason::MediaCopyFailed);
    };
    let Some(drive) = drive else {
        tracing::warn!(
            kind = "backup_space_unmeasured",
            "置き場のドライブの空きを測れない"
        );
        return Err(FailureReason::NoSpace);
    };
    let estimate = estimate_bytes(
        kind,
        u64::try_from(database).unwrap_or(0),
        unshared,
        previous_bytes,
    );
    if has_room(drive.total, drive.free, estimate) {
        Ok(())
    } else {
        Err(FailureReason::NoSpace)
    }
}

/// 通し番号が最後の読める組が、本当に 1 つ前の取れた回か。後の組の目録が読めなくなっていれば違う。
fn latest_is_readable(latest: &CompletedSet, scan: &Scan, status: &StatusRecord) -> bool {
    match &status.last_success {
        Some(last) => last.name == latest.name.as_str() || last.seq < latest.manifest.seq,
        // 記録が無ければ名前（時刻）で比べる
        None => scan
            .unreadable
            .iter()
            .all(|name| name.as_str() < latest.name.as_str()),
    }
}

/// `previous` の上に増分を積めるか（D11）: 依る組と DB の写しの目録が全部そろって読め、
/// 今の DB の位置が `previous` の写しの終わりの位置より前でない。
async fn extendable(
    pool: &PgPool,
    config: &BackupConfig,
    previous: &CompletedSet,
    sets: &[CompletedSet],
) -> bool {
    let by_name: HashMap<&str, &CompletedSet> = sets.iter().map(|s| (s.name.as_str(), s)).collect();
    let mut current = previous;
    let mut previous_end = None;
    // 目録が壊れて依り方が輪になっていても終わるように、組の数で打ち切る
    for _ in 0..sets.len() {
        let path = db_manifest_path(&config.sets_dir.join(current.name.as_str()));
        let Ok(bytes) = fs::read(path) else {
            return false;
        };
        if sha256(&bytes) != current.manifest.db_manifest_sha256 {
            return false;
        }
        if previous_end.is_none() {
            let Some(end) = end_lsn(&bytes) else {
                return false;
            };
            previous_end = Some(end);
        }
        match &current.manifest.depends_on {
            Some(parent) => match by_name.get(parent.as_str()) {
                Some(found) => current = found,
                None => return false,
            },
            None => {
                let now: Result<String, _> =
                    sqlx::query_scalar("SELECT pg_current_wal_lsn()::text")
                        .fetch_one(pool)
                        .await;
                return now
                    .ok()
                    .and_then(|text| parse_lsn(&text))
                    .zip(previous_end)
                    .is_some_and(|(now, end)| now >= end);
            }
        }
    }
    false
}

/// `backup_manifest` の WAL の範囲の終わりの位置。
fn end_lsn(bytes: &[u8]) -> Option<u64> {
    #[derive(Deserialize)]
    struct Range {
        #[serde(rename = "End-LSN")]
        end: String,
    }
    #[derive(Deserialize)]
    struct Manifest {
        #[serde(rename = "WAL-Ranges")]
        ranges: Vec<Range>,
    }
    let manifest: Manifest = serde_json::from_slice(bytes).ok()?;
    manifest
        .ranges
        .iter()
        .map(|r| parse_lsn(&r.end))
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max()
}

/// `X/Y`（16 進の上位と下位の 32 ビット）。
fn parse_lsn(text: &str) -> Option<u64> {
    let (high, low) = text.split_once('/')?;
    let high = u32::from_str_radix(high, 16).ok()?;
    let low = u32::from_str_radix(low, 16).ok()?;
    Some(u64::from(high) << 32 | u64::from(low))
}

/// まだ使われていない組の名前。同じ秒の組があれば 1 秒ずつ後ろへずらす（`leftovers` はこの回が片付ける）。
fn free_name(
    sets_dir: &Path,
    leftovers: &[PathBuf],
    started: DateTime<Utc>,
    kind: SetKind,
) -> (SetName, DateTime<Utc>) {
    let mut at = started;
    loop {
        let name = SetName::new(at, kind);
        let path = sets_dir.join(name.as_str());
        if !path.exists() || leftovers.contains(&path) {
            return (name, at);
        }
        at += TimeDelta::seconds(1);
    }
}

fn part_dir(sets_dir: &Path, name: &SetName) -> PathBuf {
    sets_dir.join(format!("{}{PART_SUFFIX}", name.as_str()))
}

fn db_manifest_path(set_dir: &Path) -> PathBuf {
    set_dir.join(DB_SUBDIR).join(DB_MANIFEST)
}

/// 目録の無い組を片付ける。写し終えた原本があるいちばん新しい残りは、この回が引き継ぐので、
/// 原本と書庫の写しだけにして返す。
fn clean_leftovers(leftovers: &[PathBuf]) -> io::Result<Option<PathBuf>> {
    let holds_files = |dir: &&PathBuf| {
        [MEDIA_SUBDIR, ARCHIVE_COPY_SUBDIR]
            .iter()
            .any(|sub| dir.join(sub).is_dir())
    };
    let adopted = leftovers.iter().rev().find(holds_files);
    for leftover in leftovers.iter().filter(|dir| Some(*dir) != adopted) {
        if remove_tree(leftover).is_err() {
            tracing::warn!(kind = "backup_cleanup_failed", "目録の無い組を消せない");
        }
    }
    let Some(adopted) = adopted else {
        return Ok(None);
    };
    for entry in fs::read_dir(adopted)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == MEDIA_SUBDIR || name == ARCHIVE_COPY_SUBDIR {
            continue;
        }
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(Some(adopted.clone()))
}

/// この回の `.part` を用意する。`adopted` があれば、その原本を引き継ぐ
/// （原本の段が大きさと SHA-256 を確かめて、写し直さない。D31（仮））。
fn prepare_part(adopted: Option<&Path>, part: &Path) -> io::Result<()> {
    match adopted {
        Some(adopted) => fs::rename(adopted, part),
        None => create_private_dir(part),
    }
}

/// DB を `part\db` に写す（D13）。`parent` は前の組の DB の写しの目録。
async fn copy_database(config: &BackupConfig, part: &Path, parent: Option<&Path>) -> bool {
    let mut command = Command::new(&config.pg_basebackup);
    command
        .args(["--no-password", "-h", &config.host, "-p"])
        .arg(config.port.to_string())
        .args(["-U", ROLE, "-D"])
        .arg(part.join(DB_SUBDIR))
        .args(["-c", "fast", "-X", "stream", "--manifest-checksums=SHA256"])
        .env_remove("PGPASSWORD");
    if let Some(parent) = parent {
        let mut flag = std::ffi::OsString::from("--incremental=");
        flag.push(parent);
        command.arg(flag);
    }
    // 合言葉は引数に載せない（同じ PC のプロセス一覧に出る）
    if let Some(password) = &config.password {
        command.env("PGPASSWORD", password);
    }
    succeeds(command).await && db_manifest_path(part).is_file()
}

/// 道具を走らせて、成功で終わったか。出力は捨てる。
async fn succeeds(mut command: Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    blocking(move || command.status().is_ok_and(|status| status.success()))
        .await
        .unwrap_or(false)
}

/// 止まる呼び出しを別のスレッドで走らせる。走り切れなければ `None`。
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

#[cfg(ashiato_test_build)]
async fn pause(config: &BackupConfig) {
    let Some(mark) = &config.pause else {
        return;
    };
    if fs::write(mark, b"").is_err() {
        return;
    }
    while mark.exists() {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

/// 目録を最後に書き、`.part` を外す（D6）。
fn finish(sets_dir: &Path, part: &Path, name: &SetName, manifest: &SetManifest) -> io::Result<()> {
    write_private(
        &part.join(SET_MANIFEST),
        &serde_json::to_vec(manifest).map_err(io::Error::from)?,
    )?;
    fs::rename(part, sets_dir.join(name.as_str()))?;
    sync_dir(sets_dir)
}

fn write_status(config: &BackupConfig, status: &StatusRecord) -> io::Result<()> {
    create_private_dir(&config.state_dir)?;
    let file = config.status_file();
    let next = file.with_extension("json.tmp");
    write_private(&next, &serde_json::to_vec(status).map_err(io::Error::from)?)?;
    fs::rename(next, file)?;
    sync_dir(&config.state_dir)
}

/// 持ち主だけが読めるファイルに書いて、ディスクに落とす。
fn write_private(file: &Path, body: &[u8]) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut target = options.open(file)?;
    target.write_all(body)?;
    target.sync_all()
}

/// 名前の変更をディスクに落とす（Windows はフォルダを開けないので何もしない）。
fn sync_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    fs::File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// 持ち主だけが入れるフォルダを作る（unix は 0700。Windows は置き場の権限に従う）。
fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    builder.create(dir)
}

fn remove_tree(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// `ashiato-server backup run [--full]` の使い方。配る組み立てに無いことを
/// `tools/release/check-artifacts.sh` がこの文字列で見る。
#[cfg(ashiato_test_build)]
const COMMAND_USAGE: &str = "backup run [--full]";

/// 試験の組み立てだけの口: 予定を待たずに 1 回取る（D8）。夜の書き直しとの錠の外になるので配らない。
#[cfg(ashiato_test_build)]
pub async fn run_command(args: impl Iterator<Item = String>) -> anyhow::Result<()> {
    let args: Vec<String> = args.collect();
    let requested = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["run"] => SetKind::Incremental,
        ["run", "--full"] => SetKind::Full,
        _ => anyhow::bail!("{COMMAND_USAGE}"),
    };
    tracing_subscriber::fmt().with_env_filter("info").init();
    let url = std::env::var("DATABASE_URL").context("DATABASE_URL が未設定")?;
    if !crate::net_guard::db_host_is_local(&url) {
        crate::net_guard::refuse("db_not_loopback");
    }
    let config = BackupConfig::from_env(crate::build_channel())?;
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await?;
    let clock: Clock = std::sync::Arc::new(Utc::now);
    match run_once(&pool, &config, requested, &clock).await {
        Ok(set) => {
            io::stdout().write_all(format!("{}\n", set.name.as_str()).as_bytes())?;
            Ok(())
        }
        Err(reason) => anyhow::bail!("組を取れない: {}", reason.as_str()),
    }
}
