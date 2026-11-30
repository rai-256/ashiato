// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 1 回の組を書く段（ST30 / design D1・D2・D3・D6・D11・D13・D20・D21（仮）・D41（仮））と、
//! その前の空きの確かめ・後の保持（D4・D5・D7・D12・D18・D22（仮）・D26（仮））。
//!
//! `<組>.part` に DB の写し → 確かめ → 原本と書庫の写し → 目録の順に書き、最後に `.part` を外す。
//! 目録の無い組と `.part` の組は取れた回に数えず、次の回の始めに片付ける。
//! 余白の残らない回は取らない。取れた回と空きが足りずに取れなかった回の後に、古い組を鎖ごと消す。
//! 写す対象は DB・原本の置き場・書庫の写しの置き場だけ（書き出し・退避・取り込み待ち・設定は渡さない）。
//!
//! 組の置き場は既定の置き場と、本人が選んだ置き場の 2 つまで（D19・D35（仮）・D36（仮）・D38）。
//! 鎖・増分・保持は置き場ごとに、今の印を持つ組だけで数える。選んだ置き場のフォルダは作らない。
//! 状態の記録はいつも状態の置き場に書く。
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
    clock_skip, count_round, destination, estimate_bytes, has_room, japan_date, kept_chains,
    note_unread_places, order_mismatched, places_to_delete, previous_attempt, recount_jumps,
    retention_skip, ChosenProbe, ClockJump, Destination, Place, PlaceSets, RetentionSkip, SetInfo,
    SetKind, SetName, DEFAULT_MARK,
};
use crate::purge_compaction::Clock;
use crate::update_status::read_bounded;

/// 写しを取る役割（D25（仮））。
const ROLE: &str = "ashiato_backup";
const DB_SUBDIR: &str = "db";
/// DB の写しの目録（`pg_basebackup` が書く）。
const DB_MANIFEST: &str = "backup_manifest";
/// 組の目録。これがある組だけが取れた回。
const SET_MANIFEST: &str = "manifest.json";
const PART_SUFFIX: &str = ".part";
/// 選んだ置き場の印（インストーラが置く。D34（仮））。
const PLACE_MARK: &str = "place.json";
const MAX_PLACE_MARK_BYTES: usize = 4096;
/// 選んだ置き場に書けるかを確かめる試しのファイル（書いてすぐ消す）。
const WRITE_TEST: &str = "write-test.tmp";

fn default_mark() -> String {
    DEFAULT_MARK.to_owned()
}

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

/// 本人が選んだ置き場（設定の `ASHIATO_BACKUP_CHOSEN_DIR`・`ASHIATO_BACKUP_CHOSEN_ID`）。
#[derive(Debug, Clone)]
pub struct ChosenPlace {
    /// 選んだフォルダの下の組の置き場。
    pub sets_dir: PathBuf,
    /// 置き場の印。
    id: Option<String>,
}

/// 置き場 1 つ: 組のフォルダと、そこで今の鎖に数える組の印。
#[derive(Debug, Clone)]
pub struct PlaceAt {
    pub place: Place,
    pub dir: PathBuf,
    pub mark: String,
}

/// 組を書くのに要る設定。
#[derive(Clone)]
pub struct BackupConfig {
    pub channel: Channel,
    /// 既定の組の置き場。
    pub sets_dir: PathBuf,
    /// 本人が選んだ置き場。選んでいなければ `None`。
    pub chosen: Option<ChosenPlace>,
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
        let sets_name = match channel {
            Channel::Official => "sets",
            Channel::Dev => "sets-dev",
        };
        let sets_dir = match get("ASHIATO_BACKUP_DIR") {
            Some(dir) => absolute("ASHIATO_BACKUP_DIR", dir.into())?,
            None => state_dir.join(sets_name),
        };
        // 絶対の場所でない指定は設定の誤りにせず、届かない置き場にする（既定の置き場には取り続ける）
        let chosen = get("ASHIATO_BACKUP_CHOSEN_DIR").map(|dir| ChosenPlace {
            sets_dir: Path::new(&dir).join("ashiato-backups").join(sets_name),
            id: get("ASHIATO_BACKUP_CHOSEN_ID"),
        });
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
            chosen,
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

    /// 既定の置き場。
    pub fn default_place(&self) -> PlaceAt {
        PlaceAt {
            place: Place::Default,
            dir: self.sets_dir.clone(),
            mark: default_mark(),
        }
    }

    /// 選んだ置き場。選んでいないか、設定に印が無ければ `None`。
    fn chosen_place(&self) -> Option<PlaceAt> {
        let chosen = self.chosen.as_ref()?;
        Some(PlaceAt {
            place: Place::Chosen,
            dir: chosen.sets_dir.clone(),
            mark: chosen.id.clone()?,
        })
    }

    /// 読める（フォルダがあり、印が設定と合う）選んだ置き場。何も書かない。
    pub fn readable_chosen(&self) -> Option<PlaceAt> {
        let chosen = self.chosen.as_ref()?;
        probe_chosen(chosen, false, |probe| probe.readable())
            .then(|| self.chosen_place())
            .flatten()
    }

    /// いま組を書く置き場（D35（仮））。`write_test` が偽なら、印が合う置き場は書けるとみなして何も書かない。
    pub fn destination(&self, write_test: bool) -> Destination {
        match &self.chosen {
            Some(chosen) => probe_chosen(chosen, write_test, |probe| destination(Some(probe))),
            None => destination(None),
        }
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

/// 選んだ置き場を調べて `judge` に渡す。試しのファイルを書くのは、印が合うフォルダだけ。
fn probe_chosen<T>(
    chosen: &ChosenPlace,
    write_test: bool,
    judge: impl FnOnce(&ChosenProbe<'_>) -> T,
) -> T {
    let dir = &chosen.sets_dir;
    let folder_exists = dir.is_absolute() && dir.is_dir();
    let mark = folder_exists.then(|| read_mark(dir)).flatten();
    let mut probe = ChosenProbe {
        folder_exists,
        mark: mark.as_deref(),
        expected: chosen.id.as_deref(),
        writable: true,
    };
    if write_test && probe.readable() {
        probe.writable = can_write(dir);
    }
    judge(&probe)
}

/// 置き場の印の `id`。
fn read_mark(dir: &Path) -> Option<String> {
    #[derive(Deserialize)]
    struct Mark {
        id: String,
    }
    let bytes = read_bounded(&dir.join(PLACE_MARK), MAX_PLACE_MARK_BYTES).ok()?;
    serde_json::from_slice::<Mark>(&bytes).ok().map(|m| m.id)
}

/// 置き場の下に試しのファイルを書いて消せるか。
fn can_write(dir: &Path) -> bool {
    let file = dir.join(WRITE_TEST);
    // 前の回の残りは先に消す（リンクならリンクだけが消える）
    let _ = fs::remove_file(&file);
    // 新しく作るときだけ書く。置かれたリンクの先は開かない
    let Ok(mut probe) = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
    else {
        return false;
    };
    let written = probe.write_all(b"ashiato").is_ok() && probe.sync_all().is_ok();
    drop(probe);
    // 書き切れなかった残りも消す
    let removed = fs::remove_file(&file).is_ok();
    written && removed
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
    /// この組を取った置き場の印（既定の置き場は `default`）。
    #[serde(default = "default_mark")]
    pub place: String,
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
    pub(crate) fn info(&self) -> SetInfo {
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

/// 置き場の中身を読み、取れた組は今の印を持つものだけにする（D36（仮））。
pub fn scan_place(at: &PlaceAt) -> io::Result<Scan> {
    let mut scan = scan_sets(&at.dir)?;
    scan.sets.retain(|set| set.manifest.place == at.mark);
    Ok(scan)
}

/// 置き場の今の印の組。置き場がまだ無ければ空。読めなければ空で、ログに種別を残す。
pub fn sets_in(at: &PlaceAt) -> Vec<CompletedSet> {
    match scan_place(at) {
        Ok(scan) => scan.sets,
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                tracing::warn!(kind = "backup_sets_unreadable", "組の置き場を読めない");
            }
            Vec::new()
        }
    }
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
    /// 取った置き場の印。
    #[serde(default = "default_mark")]
    pub place: String,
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
    /// その日（日本時間）の、既定の置き場に取りにいった回の失敗の時刻。起き直しても回数と間を数え直さない（D33）。
    pub recent_failures: Vec<DateTime<Utc>>,
    /// 同じく、選んだ置き場に取りにいった回の失敗の時刻。回数は別に数える（D38）。
    pub recent_chosen_failures: Vec<DateTime<Utc>>,
    /// 置き場の印ごとの最後に取れた組。
    pub place_success: BTreeMap<String, LastSuccess>,
    /// 最後に選んだ置き場に届かなかった回。
    pub chosen_unavailable: Option<DateTime<Utc>>,
    /// この通し番号より前の組には増分を積まない（戻した後の最初の組の番号。D11）。
    pub extend_floor: u64,
    pub retention_skipped: Option<RetentionSkipped>,
    /// 最後に取りにいった回（取れた回も失敗した回も）の始まりの時刻。時計の守りの前回（D18）。
    pub last_attempt: Option<DateTime<Utc>>,
    /// 時計が先へ進んだ回のうち、30 日を数え終えていないもの（D50（仮））。
    pub clock_jumps: Vec<ClockJump>,
    /// 記録を失った回に読めず、組の時刻から数え直していない置き場の印（D53（仮））。
    pub recount_pending: Option<String>,
    /// 次に取れる回まで完全にする（DB の写しの確かめが通らなかった）。
    pub full_required: bool,
}

impl StatusRecord {
    /// 印 `mark` の置き場の最後に取れた組。
    fn last_success_in(&self, mark: &str) -> Option<&LastSuccess> {
        self.place_success
            .get(mark)
            .or_else(|| self.last_success.as_ref().filter(|last| last.place == mark))
    }

    fn failures_in(&mut self, place: Place) -> &mut Vec<DateTime<Utc>> {
        match place {
            Place::Default => &mut self.recent_failures,
            Place::Chosen => &mut self.recent_chosen_failures,
        }
    }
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

/// 予定を待たずに、いま届く置き場に 1 回の組を書く（[`run_to`]）。
pub async fn run_once(
    pool: &PgPool,
    config: &BackupConfig,
    requested: SetKind,
    clock: &Clock,
) -> Result<CompletedSet, FailureReason> {
    let probed = config.clone();
    // 調べ切れなければ、選んだ置き場には書かずに既定の置き場にする
    let destination = blocking(move || probed.destination(true))
        .await
        .unwrap_or(Destination {
            place: Place::Default,
            chosen_unavailable: config.chosen.is_some(),
        });
    run_to(pool, config, destination, requested, clock).await
}

/// 決めた置き場に 1 回の組を書き、状態の記録を書き直す。`requested` が増分でも、
/// 同じ置き場の前の回に積めないとき（D11・D35（仮））は完全にする。
/// どの回も時計の記録を書き（D50（仮））、取れた回と空きが足りなかった回は、続けて保持を走らせる（D12）。
/// 同時に 2 つ走らせないのは呼ぶ側の役目（D8）。
pub async fn run_to(
    pool: &PgPool,
    config: &BackupConfig,
    destination: Destination,
    requested: SetKind,
    clock: &Clock,
) -> Result<CompletedSet, FailureReason> {
    let mut status = read_status(config);
    // 回の始めに印があるときだけ消す（回の途中に置かれた印は次の回に効かせる）
    let restored = config.restored_mark().try_exists().unwrap_or(true);
    let started = clock();
    if destination.chosen_unavailable {
        status.chosen_unavailable = Some(started);
    }
    let target = match destination.place {
        Place::Chosen => config.chosen_place(),
        Place::Default => None,
    }
    .unwrap_or_else(|| config.default_place());
    let result = take(pool, config, &target, requested, restored, &status, started).await;
    match &result {
        Ok(set) => {
            let success = LastSuccess {
                name: set.name.as_str().to_owned(),
                seq: set.manifest.seq,
                kind: set.manifest.kind,
                at: set.manifest.taken_at,
                place: set.manifest.place.clone(),
            };
            // 前に選んでいた置き場の記録は残さない
            let chosen = config.chosen_place().map(|at| at.mark);
            status
                .place_success
                .retain(|mark, _| mark == DEFAULT_MARK || Some(mark) == chosen.as_ref());
            status
                .place_success
                .insert(success.place.clone(), success.clone());
            status.last_success = Some(success);
            status.full_required = false;
            if restored {
                status.extend_floor = set.manifest.seq;
            }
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
            let failures = status.failures_in(target.place);
            failures.retain(|f| japan_date(*f) == japan_date(at));
            failures.push(at);
            status.full_required |= *reason == FailureReason::VerifyFailed;
            tracing::warn!(kind = "backup", reason = reason.as_str(), "組を取れない");
        }
    }
    let taken = result.as_ref().ok().map(CompletedSet::info);
    let retain = matches!(result, Ok(_) | Err(FailureReason::NoSpace));
    let doomed = retention(
        config,
        &mut status,
        target.place,
        started,
        taken.as_ref(),
        retain,
    );
    // 消す途中で落ちても回の結果が残るように、記録を先に書く
    if write_status(config, &status).is_err() {
        tracing::error!(kind = "backup_status_unwritable", "状態の記録を書けない");
    }
    for (sets_dir, names) in doomed {
        if blocking(move || delete_sets(&sets_dir, &names))
            .await
            .is_none_or(|deleted| deleted.is_err())
        {
            tracing::warn!(kind = "backup_retention_failed", "古い組を消し切れない");
        }
    }
    // 届かなかった回のログは、回の終わりに残す（失敗には数えない。D35（仮））
    if destination.chosen_unavailable {
        tracing::warn!(
            kind = "backup",
            reason = "chosen_unavailable",
            "選んだ置き場に届かない"
        );
    }
    result
}

/// この回の時計を記録に数え（D50（仮））、保持（D12・D36（仮））で消す組を置き場ごとに新しい順に返す。
/// 時計が狂ったと見える回は理由を記録して何も返さない。`written` はこの回に組を書く置き場、
/// `taken` はこの回に取れた組。`retain` が偽の回（空き以外の失敗）は保持を走らせない。
fn retention(
    config: &BackupConfig,
    status: &mut StatusRecord,
    written: Place,
    started: DateTime<Utc>,
    taken: Option<&SetInfo>,
    retain: bool,
) -> Vec<(PathBuf, Vec<SetName>)> {
    // 見るのは既定の置き場と今の選んだ置き場の、直下の組の名前だけ
    // （移行の前の退避も、前に選んでいた置き場も入らない。D7・D36（仮））
    let mut places = Vec::new();
    let mut unreadable_place = false;
    for at in [Some(config.default_place()), config.readable_chosen()]
        .into_iter()
        .flatten()
    {
        match scan_place(&at) {
            Ok(scan) => places.push((at, scan)),
            // 既定の置き場は、選んだ置き場にしか取っていなければ作られていない
            Err(e) if e.kind() == io::ErrorKind::NotFound && at.place != written => {}
            Err(_) => {
                tracing::warn!(kind = "backup_retention_failed", "組の置き場を読めない");
                unreadable_place = true;
            }
        }
    }
    let sets: Vec<Vec<SetInfo>> = places
        .iter()
        .map(|(_, scan)| scan.sets.iter().map(CompletedSet::info).collect())
        .collect();
    let slices: Vec<&[SetInfo]> = sets.iter().map(Vec::as_slice).collect();
    let marked: Vec<PlaceSets<'_>> = places
        .iter()
        .zip(&slices)
        .map(|((at, _), sets)| PlaceSets {
            mark: &at.mark,
            sets,
        })
        .collect();
    // 記録を失っていて置き場も読み切れない回は、数え直せないので何も消さず、次の回で数え直す
    if status.last_attempt.is_none() && unreadable_place {
        return Vec::new();
    }
    let previous = previous_attempt(status.last_attempt, &slices, taken.map(|set| &set.name));
    count_clock(config, status, &marked, previous, started, taken);
    let written_at = places.iter().position(|(at, _)| at.place == written);
    // 時計が先へ進んだ回は、保持を走らせない回でも理由を残す
    let skip = match written_at {
        Some(i) if retain => retention_skip(started, previous, slices[i]),
        _ => clock_skip(started, previous).filter(|skip| *skip == RetentionSkip::ClockAhead),
    };
    if let Some(reason) = skip {
        skip_retention(status, started, reason);
        return Vec::new();
    }
    if !retain || written_at.is_none() {
        return Vec::new();
    }
    let today = japan_date(started);
    let kept = kept_chains(&status.clock_jumps, &marked, today);
    let mut doomed = Vec::new();
    let expired = places_to_delete(&slices, today, &kept);
    for (((at, scan), sets), names) in places.iter().zip(&slices).zip(expired) {
        // 届かなかった選んだ置き場には、消すことも含めて何も書かない
        let reachable = at.place == Place::Default || written == Place::Chosen;
        if names.is_empty() || !reachable {
            continue;
        }
        // 書かなかった置き場の時刻の順の食い違いは、その置き場だけを消さない（D38: 鎖ごと）
        if order_mismatched(sets) {
            skip_retention(status, started, RetentionSkip::OrderMismatch);
            continue;
        }
        // 残す組が目録の読めない組に依るなら、その鎖がどこまで遡るか分からないので消さない
        let leaving: HashSet<&SetName> = names.iter().collect();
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
            continue;
        }
        doomed.push((at.dir.clone(), names));
    }
    doomed
}

/// この回を時計の記録に数える。`previous` はこの回より前に取りにいった回の時刻、`places` は
/// この回に読めた置き場（取れた組 `taken` も含む）。記録を失っていれば、組の時刻から数え直す。
fn count_clock(
    config: &BackupConfig,
    status: &mut StatusRecord,
    places: &[PlaceSets<'_>],
    previous: Option<DateTime<Utc>>,
    started: DateTime<Utc>,
    taken: Option<&SetInfo>,
) {
    let recounted_any = recount(config, status, places);
    // この回より前の、置き場ごとの最後の通し番号。読めない置き場は最後の成功の記録を使う
    let mut last_seq: BTreeMap<String, u64> = [Some(config.default_place()), config.chosen_place()]
        .into_iter()
        .flatten()
        .filter_map(|at| {
            let seq = status.place_success.get(&at.mark)?.seq;
            Some((at.mark, seq))
        })
        .collect();
    for place in places {
        let before = place
            .sets
            .iter()
            .filter(|set| taken.is_none_or(|taken| taken.name != set.name))
            .map(|set| set.seq)
            .max()
            .unwrap_or(0);
        last_seq.insert(place.mark.to_owned(), before);
    }
    // 数え直しがこの回の組でこの回を数えていれば、重ねて数えない
    let recounted = recounted_any
        && taken.is_some_and(|taken| {
            status
                .clock_jumps
                .iter()
                .any(|jump| jump.at == taken.taken_at)
        });
    if !recounted {
        count_round(&mut status.clock_jumps, previous, started, &last_seq);
    }
    note_unread_places(&mut status.clock_jumps, places);
    status.last_attempt = Some(started);
}

/// 記録を失っていれば、読めた置き場の組の時刻から時計の記録を数え直す（D50（仮））。そのとき
/// 読めなかった選んだ置き場は、後で読めた回に数え直して足す（D53（仮））。数え直したかを返す。
fn recount(config: &BackupConfig, status: &mut StatusRecord, places: &[PlaceSets<'_>]) -> bool {
    let read = |mark: &str| places.iter().find(|place| place.mark == mark).copied();
    if status.last_attempt.is_none() {
        status.clock_jumps = recount_jumps(places);
        status.recount_pending = config
            .chosen_place()
            .map(|at| at.mark)
            .filter(|mark| read(mark).is_none());
        return true;
    }
    let Some(place) = status.recount_pending.as_deref().and_then(read) else {
        return false;
    };
    status.clock_jumps.extend(recount_jumps(&[place]));
    status.recount_pending = None;
    true
}

fn skip_retention(status: &mut StatusRecord, at: DateTime<Utc>, reason: RetentionSkip) {
    status.retention_skipped = Some(RetentionSkipped { at, reason });
    tracing::warn!(
        kind = "backup",
        reason = reason.as_str(),
        "古い組を消さない"
    );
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
    target: &PlaceAt,
    requested: SetKind,
    restored: bool,
    status: &StatusRecord,
    started: DateTime<Utc>,
) -> Result<CompletedSet, FailureReason> {
    use FailureReason::{DbCopyFailed, ManifestUnwritable, MediaCopyFailed, VerifyFailed};

    let sets_dir = target.dir.as_path();
    // 選んだ置き場のフォルダは作らない（別の外付けが挿さると、親の権限を継いだ置き場ができる。D34（仮））
    if target.place == Place::Default {
        create_private_dirs(sets_dir).map_err(|_| DbCopyFailed)?;
    }
    let scan = scan_place(target).map_err(|_| DbCopyFailed)?;
    let previous = scan.sets.last();
    let parent = match previous {
        Some(previous)
            if requested == SetKind::Incremental
                && !restored
                && !status.full_required
                && previous.manifest.seq >= status.extend_floor
                && latest_is_readable(previous, &scan, status.last_success_in(&target.mark)) =>
        {
            extendable(pool, sets_dir, previous, &scan.sets)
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
    ensure_room(pool, config, sets_dir, kind, &scan.sets, adopted.as_deref()).await?;
    let (mut name, mut taken_at) = free_name(sets_dir, &scan.leftovers, started, kind);
    let mut part = part_dir(sets_dir, &name);
    {
        let part = part.clone();
        blocking(move || prepare_part(adopted.as_deref(), &part))
            .await
            .and_then(Result::ok)
            .ok_or(DbCopyFailed)?;
    }

    let parent_manifest = parent.map(|p| db_manifest_path(&sets_dir.join(p.name.as_str())));
    let mut copied = copy_database(config, &part, parent_manifest.as_deref()).await;
    let mut depends_on = parent.map(|p| p.name.as_str().to_owned());
    // 増分を断られた理由は道具の言語で変わるので読まない。同じ回で完全を 1 回試す（D41（仮））
    if !copied && parent.is_some() {
        remove_tree(&part.join(DB_SUBDIR)).map_err(|_| DbCopyFailed)?;
        // 完全は増分の見込みより大きいので、空きを確かめ直す
        let room = ensure_room(
            pool,
            config,
            sets_dir,
            SetKind::Full,
            &scan.sets,
            Some(&part),
        );
        if let Err(reason) = room.await {
            // 引き継いだ原本があれば残り、空の書きかけだけが消える
            let _ = fs::remove_dir(&part);
            return Err(reason);
        }
        kind = SetKind::Full;
        depends_on = None;
        (name, taken_at) = free_name(sets_dir, &[], started, kind);
        let full_part = part_dir(sets_dir, &name);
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
        // 置き場を替えた直後は、もう一方の置き場の最後の組と比べる
        // （原本の置き場が見えないことを「空」と数えない。D40（仮））
        let previous_files = previous
            .map(|p| p.manifest.files.clone())
            .or_else(|| latest_files_elsewhere(config, target.place));
        let previous_full = scan
            .sets
            .iter()
            .rfind(|s| s.manifest.kind == SetKind::Full)
            .map(|s| (sets_dir.join(s.name.as_str()), s.manifest.files.clone()));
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
    if files.skipped_names > 0 {
        tracing::warn!(
            kind = "backup_skipped_names",
            count = files.skipped_names,
            "名前が UTF-8 でないファイルは写さない"
        );
    }

    let manifest = SetManifest {
        kind,
        seq,
        depends_on,
        taken_at,
        db_manifest_sha256,
        place: target.mark.clone(),
        files,
    };
    finish(sets_dir, &part, &name, &manifest).map_err(|_| ManifestUnwritable)?;
    Ok(CompletedSet { name, manifest })
}

/// `written` でない方の読める置き場の、最後の組の原本の目録。
fn latest_files_elsewhere(config: &BackupConfig, written: Place) -> Option<FilesManifest> {
    let other = match written {
        Place::Default => config.readable_chosen(),
        Place::Chosen => Some(config.default_place()),
    }?;
    sets_in(&other).pop().map(|set| set.manifest.files)
}

/// 写す見込みの大きさ（D4）を足しても置き場のドライブに余白（D22（仮））が残るかを確かめる。
/// 空きを測れないときも取らない。
async fn ensure_room(
    pool: &PgPool,
    config: &BackupConfig,
    sets_dir: &Path,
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
    let previous_incremental = latest(SetKind::Incremental).map(|s| sets_dir.join(s.name.as_str()));
    let (media_dir, archive_copy_dir, partial, sets_dir, space) = (
        config.media_dir.clone(),
        config.archive_copy_dir.clone(),
        partial.map(Path::to_path_buf),
        sets_dir.to_path_buf(),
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
fn latest_is_readable(latest: &CompletedSet, scan: &Scan, recorded: Option<&LastSuccess>) -> bool {
    match recorded {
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
    sets_dir: &Path,
    previous: &CompletedSet,
    sets: &[CompletedSet],
) -> bool {
    let by_name: HashMap<&str, &CompletedSet> = sets.iter().map(|s| (s.name.as_str(), s)).collect();
    let mut current = previous;
    let mut previous_end = None;
    // 目録が壊れて依り方が輪になっていても終わるように、組の数で打ち切る
    for _ in 0..sets.len() {
        let path = db_manifest_path(&sets_dir.join(current.name.as_str()));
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
        // 組の置き場は作らない（調べた後に外れた外付けの場所に、フォルダを作り直さない）
        None => private_dir_builder().create(part),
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
    create_private_dirs(&config.state_dir)?;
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

/// 持ち主だけが入れるフォルダを作る形（unix は 0700。Windows は置き場の権限に従う）。
fn private_dir_builder() -> fs::DirBuilder {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    builder
}

/// 親も含めて、持ち主だけが入れるフォルダを作る。
fn create_private_dirs(dir: &Path) -> io::Result<()> {
    private_dir_builder().recursive(true).create(dir)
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
    let clock: Clock = std::sync::Arc::new(Utc::now); // wall-clock-ok: 試験の組み立てだけの口が壁時計を差し込む
    match run_once(&pool, &config, requested, &clock).await {
        Ok(set) => {
            io::stdout().write_all(format!("{}\n", set.name.as_str()).as_bytes())?;
            Ok(())
        }
        Err(reason) => anyhow::bail!("組を取れない: {}", reason.as_str()),
    }
}
