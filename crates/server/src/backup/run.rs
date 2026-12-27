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
use std::time::{Duration, Instant};

use anyhow::Context as _;
use ashiato_build_stamp::Channel;
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use sqlx::PgPool;
use sysinfo::{DiskRefreshKind, Disks};

use super::encryption::{decrypt_bytes, encrypt_bytes, key_from_text, EncryptionKey};
use super::files::{
    copy_files, remove_entry, tree_bytes, unshared_bytes, FilesManifest, FilesStage, PreviousFull,
    ARCHIVE_COPY_SUBDIR, MEDIA_SUBDIR,
};
use super::plan::{
    clock_skip, count_kept, count_round, destination, estimate_bytes, has_room, japan_date,
    kept_chains, note_unread_places, order_mismatched, places_to_delete, previous_attempt,
    recount_jumps, retention_skip, ChosenProbe, ClockJump, Destination, Place, PlaceSets,
    RetentionSkip, SetInfo, SetKind, SetName, SetOrigin, DEFAULT_MARK,
};
use crate::purge_compaction::Clock;
use crate::service::StopSignal;
use crate::update_status::read_bounded;

/// 写しを取る役割（D25（仮））。
const ROLE: &str = "ashiato_backup";
pub(crate) const DB_SUBDIR: &str = "db";
/// DB の写しの目録（`pg_basebackup` が書く）。
const DB_MANIFEST: &str = "backup_manifest";
/// 組の目録。これがある組だけが取れた回。
pub(crate) const SET_MANIFEST: &str = "manifest.json";
const PART_SUFFIX: &str = ".part";
/// 選んだ置き場の印（インストーラが置く。D34（仮））。
const PLACE_MARK: &str = "place.json";
const MAX_PLACE_MARK_BYTES: usize = 4096;
const MAX_WRITING_BYTES: usize = 64 * 1024;
/// 1 つの道具（写し・確かめ）を待つ上限（D55（仮）。code.md R26）。
const TOOL_LIMIT: Duration = Duration::from_secs(6 * 60 * 60);
/// 道具が終わったか・止める知らせが来たかを見る間の上限。
const TOOL_POLL: Duration = Duration::from_millis(50);
/// 打ち切った道具が終わるのを待つ上限（ドライブの応答が無いと、打ち切っても終わらないことがある）。
const KILL_WAIT: Duration = Duration::from_secs(5);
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
pub(crate) fn measure_drive(path: &Path) -> Option<DriveSpace> {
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

#[cfg(test)]
impl ChosenPlace {
    pub(crate) fn for_test(sets_dir: PathBuf, id: &str) -> Self {
        Self {
            sets_dir,
            id: Some(id.to_owned()),
        }
    }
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
    /// 戻せるかの試しで、取り出した DB を 1 人用の形で開く。
    pub pg_postgres: PathBuf,
    /// 記録の入っているデータベースの名前。
    pub database: String,
    pub media_dir: Option<PathBuf>,
    pub archive_copy_dir: Option<PathBuf>,
    pub local_encryption: Option<EncryptionKey>,
    /// 暗号化した組を読むための鍵。暗号化を切っていても、鍵がサーバにあれば持つ
    /// （切った後の増分が、暗号化した完全に依れるように。書く組は暗号化しない）。
    pub local_read_key: Option<EncryptionKey>,
    pub local_encryption_requested: bool,
    pub local_encryption_key_missing: bool,
    /// 拠点外へ送るための設定。送信そのものは予定の仕事が組を確定した後に起こす。
    pub offsite: crate::offsite::sender::SenderConfig,
    /// 置き場のドライブの測り方（試験はドライブの大きさと空きを差し込む）。
    pub space: SpaceProbe,
    /// 1 つの道具を待つ上限（試験は短くする）。
    pub tool_limit: Duration,
    /// サーバが止まる知らせ（試験は自分の知らせを差し込む）。
    pub stop: &'static StopSignal,
    /// 状態の口が数えた組の大きさの控え。
    pub(super) sizes: super::status::SizeCache,
    /// 試験の差し込み: このファイルを置いて、消されるまで原本の段の手前で待つ。
    #[cfg(ashiato_test_build)]
    pause: Option<PathBuf>,
    /// 試験の差し込み: 組がまだ無ければ、予定の仕事が取る時刻と起動の後の待ちを待たずに取る。
    #[cfg(ashiato_test_build)]
    pub(super) due_now: bool,
}

#[cfg(ashiato_test_build)]
#[allow(dead_code)]
impl BackupConfig {
    pub(crate) fn with_due_now_for_tests(mut self) -> Self {
        self.due_now = true;
        self
    }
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

/// 状態の置き場の根（`backups` や `storage` の 1 つ上）。サービスは設定のファイルの 2 つ上。開発は指定か、利用者のデータの置き場。
/// 絶対の場所でなければ誤り。バックアップのほかの設定（置き場・DB の接続先など）には依らない（空きの監視も使う。code.md R30）。
pub fn state_root(values: &BTreeMap<String, String>) -> anyhow::Result<PathBuf> {
    let get = |name: &str| values.get(name).filter(|v| !v.is_empty()).cloned();
    let root = if get("ASHIATO_SERVICE_MODE").is_some() {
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
    }
    .context("状態の置き場が決まらない")?;
    anyhow::ensure!(
        root.is_absolute(),
        "ASHIATO_STATE_DIR は絶対の場所で指定する"
    );
    Ok(root)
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
        let state_root = state_root(values)?;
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
        #[cfg(ashiato_test_build)]
        let space = match get("ASHIATO_SERVER_TEST_BACKUP_SPACE") {
            Some(value) => fixed_space(&value)?,
            None => Arc::new(measure_drive) as SpaceProbe,
        };
        #[cfg(not(ashiato_test_build))]
        let space: SpaceProbe = Arc::new(measure_drive);
        let encryption_requested = get("ASHIATO_BACKUP_ENCRYPT").as_deref() == Some("true");
        let stored_key = crate::offsite::key::read_stored(&state_root);
        let local_read_key = stored_key
            .as_ref()
            .ok()
            .and_then(Option::as_ref)
            .map(key_from_text);
        let (local_encryption, local_encryption_key_missing) = if encryption_requested {
            match local_read_key {
                Some(key) => (Some(key), false),
                None => (None, true),
            }
        } else {
            (None, false)
        };
        let restic = get("ASHIATO_RESTIC").map(PathBuf::from).unwrap_or_else(|| {
            bundled.as_ref().map_or_else(
                || PathBuf::from("restic"),
                |dir| {
                    // `bundled` is <install>/pgsql/bin.  restic is a sibling
                    // of pgsql in the release root.
                    dir.parent()
                        .and_then(Path::parent)
                        .unwrap_or(dir)
                        .join("restic")
                        .join(format!("restic{}", std::env::consts::EXE_SUFFIX))
                },
            )
        });
        let offsite = crate::offsite::sender::SenderConfig {
            sets_dir: sets_dir.clone(),
            state_dir: state_root.clone(),
            controls_file: super::controls::path(&state_dir, matches!(channel, Channel::Dev)),
            backup_status_file: PathBuf::new(),
            repository: get("ASHIATO_OFFSITE_URL"),
            rest_password: get("ASHIATO_OFFSITE_PASSWORD").unwrap_or_default(),
            executable: restic,
            cache_dir: state_root.join("offsite/cache"),
            // 送り手は暗号化を切った後も、残っている暗号化した組を読む（review R90）
            local_key: local_read_key,
            local_encryption: local_encryption.is_some(),
            local_encryption_requested: encryption_requested,
            offsite_key: stored_key.ok().flatten(),
            day_limit_kib: get("ASHIATO_OFFSITE_DAY_LIMIT_KIB")
                .and_then(|value| value.parse().ok())
                .unwrap_or(1024),
            part_bytes: crate::offsite::sender::SenderConfig::default_part_bytes(),
            stop: crate::service::stop_signal(),
        };
        let mut config = Self {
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
            pg_postgres: tool("PG_POSTGRES", "postgres"),
            database: target.database,
            media_dir,
            archive_copy_dir: Some(copies).filter(|dir| !dir.as_os_str().is_empty()),
            local_encryption,
            local_read_key,
            local_encryption_requested: encryption_requested,
            local_encryption_key_missing,
            offsite,
            space,
            tool_limit: TOOL_LIMIT,
            stop: crate::service::stop_signal(),
            sizes: super::status::SizeCache::default(),
            #[cfg(ashiato_test_build)]
            pause: get("ASHIATO_SERVER_TEST_BACKUP_PAUSE").map(PathBuf::from),
            #[cfg(ashiato_test_build)]
            due_now: get("ASHIATO_SERVER_TEST_BACKUP_NOW").is_some(),
        };
        config.offsite.backup_status_file = config.status_file();
        Ok(config)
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

    /// 選んだ置き場の印（判定の応答に場所そのものを出さずに使う）。
    pub fn chosen_mark(&self) -> Option<&str> {
        self.chosen.as_ref()?.id.as_deref()
    }

    /// いま組を書く置き場（D35（仮））。`write_test` が偽なら、印が合う置き場は書けるとみなして何も書かない。
    pub fn destination(&self, write_test: bool) -> Destination {
        match &self.chosen {
            Some(chosen) => probe_chosen(chosen, write_test, |probe| destination(Some(probe))),
            None => destination(None),
        }
    }

    /// いま組を書く置き場の場所（`destination(false)` と同じ決め方。何も書かない）。
    /// 空きの監視（CH30 D7（仮））が、バックアップの役を持つドライブをこれ 1 つに決める。
    pub fn current_place(&self) -> PlaceAt {
        match self.destination(false).place {
            Place::Chosen => self.chosen_place(),
            Place::Default => None,
        }
        .unwrap_or_else(|| self.default_place())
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

    /// 予定と入切の記録。
    pub fn controls_file(&self) -> PathBuf {
        super::controls::path(&self.state_dir, matches!(self.channel, Channel::Dev))
    }

    /// いま書いている `.part` の場所を残すファイル（D54（仮））。
    fn writing_file(&self) -> PathBuf {
        self.per_channel("writing.json", "writing-dev.json")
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
    let file = dir.join(PLACE_MARK);
    if !unlinked(dir) || !fs::symlink_metadata(&file).ok()?.file_type().is_file() {
        return None;
    }
    let bytes = read_bounded(&file, MAX_PLACE_MARK_BYTES).ok()?;
    serde_json::from_slice::<Mark>(&bytes).ok().map(|m| m.id)
}

/// 場所の途中にリンクが無い（あると、行き先を回の途中で替えられる。code.md R34）。設定にある場所は
/// インストーラがリンクを解いたもの（D47（仮））。
fn unlinked(dir: &Path) -> bool {
    let Ok(resolved) = fs::canonicalize(dir) else {
        return false;
    };
    #[cfg(windows)]
    {
        let text = |path: &Path| path.to_string_lossy().to_lowercase().replace('/', "\\");
        text(&resolved).strip_prefix(r"\\?\") == Some(text(dir).as_str())
    }
    #[cfg(not(windows))]
    {
        resolved == dir
    }
}

/// `at` が今も印の合う置き場か（既定の置き場に印は無い）。
fn holds_mark(at: &PlaceAt) -> bool {
    match at.place {
        Place::Default => true,
        Place::Chosen => read_mark(&at.dir).as_ref() == Some(&at.mark),
    }
}

/// [`holds_mark`] を別のスレッドで見る。
async fn still_holds(at: &PlaceAt) -> bool {
    let at = at.clone();
    blocking(move || holds_mark(&at)).await.unwrap_or(false)
}

/// 開いたままにする選んだ置き場の印。NTFS では、下のファイルが開かれている間、その上のフォルダは名前を替えられず、
/// この開き方では印も消せない（回の途中に置き場を替えさせない。code.md R34）。
struct HeldMark {
    _file: Option<fs::File>,
}

/// 選んだ置き場の印を開いて持ち、印が合うことを確かめる。既定の置き場では何もしない。
fn hold_mark(at: &PlaceAt) -> Option<HeldMark> {
    if at.place == Place::Default {
        return Some(HeldMark { _file: None });
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        // FILE_SHARE_READ だけ（書きと消すことを許さない）
        options.share_mode(1);
    }
    let file = options.open(at.dir.join(PLACE_MARK)).ok()?;
    holds_mark(at).then_some(HeldMark { _file: Some(file) })
}

/// 置き場の下に試しのファイルを書いて消せるか。
fn can_write(dir: &Path) -> bool {
    let file = dir.join(WRITE_TEST);
    // 前の回の残りは先に消す（リンクならリンクだけが消える。その名前のフォルダは下ごと消す）。
    // 消せない残りは、書けない理由をログに分けて残す（届かない置き場と区別する。code.md R50）
    let leftover = match fs::symlink_metadata(&file) {
        Ok(meta) if meta.file_type().is_dir() => fs::remove_dir_all(&file),
        Ok(_) => fs::remove_file(&file),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    };
    if leftover.is_err() {
        tracing::warn!(
            kind = "backup_write_test_stuck",
            "選んだ置き場の書き込みの試しの残りを消せない"
        );
        return false;
    }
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
    /// この組を始めた理由。古い目録は予定の回として扱う。
    #[serde(default)]
    pub origin: SetOrigin,
    #[serde(flatten)]
    pub files: FilesManifest,
}

/// 取れた組（目録の読めた組）。
#[derive(Debug, Clone)]
pub struct CompletedSet {
    pub name: SetName,
    pub manifest: SetManifest,
    /// 鍵なしで `encryption.json` だけから復元した印。中身の共有判定には使えない。
    pub(crate) metadata_only: bool,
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
            origin: self.manifest.origin,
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
    scan_sets_with_key(sets_dir, None)
}

pub fn scan_sets_with_key(sets_dir: &Path, key: Option<&EncryptionKey>) -> io::Result<Scan> {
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
        match fs::read(entry.path().join(SET_MANIFEST)).and_then(|bytes| {
            let bytes =
                if let Some(key) = key.filter(|_| entry.path().join("encryption.json").is_file()) {
                    decrypt_bytes(&entry.path().join(SET_MANIFEST), key)?
                } else {
                    bytes
                };
            Ok(bytes)
        }) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(manifest) => scan.sets.push(CompletedSet {
                    name,
                    manifest,
                    metadata_only: false,
                }),
                Err(_) => {
                    if key.is_none_or(|key| other_key_set(&entry.path(), key)) {
                        if let Some(set) = metadata_only_set(&entry.path(), name.clone()) {
                            scan.sets.push(set);
                            continue;
                        }
                    }
                    scan.unreadable.push(name);
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => scan.leftovers.push(entry.path()),
            Err(_) => {
                // 鍵が無い回と、鍵を替える前の鍵で暗号化した組（D25（仮））は、印の時刻と依り方だけで数える。
                // 保持がそれを数えて 30 日で消し、鎖の親にも送る組にもしない（中身を読めないので）
                if key.is_none_or(|key| other_key_set(&entry.path(), key)) {
                    if let Some(set) = metadata_only_set(&entry.path(), name.clone()) {
                        scan.sets.push(set);
                        continue;
                    }
                }
                scan.unreadable.push(name)
            }
        }
    }
    scan.sets.sort_by_key(|set| set.manifest.seq);
    scan.leftovers.sort();
    Ok(scan)
}

/// 組の印が、`key` と違う鍵（鍵を替える前の鍵）の指紋を持つか（D25（仮）。review R82）。
fn other_key_set(set_dir: &Path, key: &EncryptionKey) -> bool {
    fs::read(set_dir.join("encryption.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<super::encryption::EncryptionMark>(&bytes).ok())
        .is_some_and(|mark| {
            mark.encrypted && mark.fingerprint != super::encryption::key_fingerprint(key)
        })
}

fn metadata_only_set(set_dir: &Path, name: SetName) -> Option<CompletedSet> {
    let bytes = fs::read(set_dir.join("encryption.json")).ok()?;
    let mark = serde_json::from_slice::<super::encryption::EncryptionMark>(&bytes).ok()?;
    if !mark.encrypted {
        return None;
    }
    let kind = parse_kind(&mark.kind)?;
    let taken_at = mark.taken_at.as_deref()?.parse().ok()?;
    Some(CompletedSet {
        name,
        manifest: SetManifest {
            kind,
            seq: mark.seq,
            depends_on: mark.depends_on,
            taken_at,
            db_manifest_sha256: String::new(),
            origin: SetOrigin::Scheduled,
            place: mark.place,
            files: FilesManifest::default(),
        },
        metadata_only: true,
    })
}

fn parse_kind(value: &str) -> Option<SetKind> {
    match value {
        "full" => Some(SetKind::Full),
        "incremental" | "incr" => Some(SetKind::Incremental),
        _ => None,
    }
}

/// 組の目録が書き換わっていないかを見る値（更新の時刻と大きさ）。
pub type ManifestStamp = (Option<std::time::SystemTime>, u64); // wall-clock-ok: ファイルの更新の時刻の型だけ

/// 置き場の直下の、目録のある組のフォルダ（中身は読まない）。
pub fn set_folders(sets_dir: &Path) -> io::Result<Vec<(PathBuf, ManifestStamp)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(sets_dir)? {
        let entry = entry?;
        let is_set = entry
            .file_name()
            .to_str()
            .is_some_and(|name| SetName::parse(name).is_some());
        if !is_set || !entry.file_type()?.is_dir() {
            continue;
        }
        if let Ok(manifest) = fs::metadata(entry.path().join(SET_MANIFEST)) {
            found.push((entry.path(), (manifest.modified().ok(), manifest.len())));
        }
    }
    Ok(found)
}

/// 組の目録の、取った置き場の印。読めなければ `None`。
pub fn place_of(set_dir: &Path) -> Option<String> {
    manifest_of(set_dir)
        .map(|manifest| manifest.place)
        .or_else(|| Some(encryption_mark_of(set_dir)?.place))
}

/// 組の目録が指定した置き場の印を持つときだけ、目録に記録した取り始めた時刻を返す。
/// 暗号化した組（ST31）は目録を鍵なしで読めないので、平文の印（`encryption.json`）の時刻を使う。
pub fn taken_at_in_place(set_dir: &Path, mark: &str) -> Option<DateTime<Utc>> {
    if let Some(manifest) = manifest_of(set_dir) {
        return (manifest.place == mark).then_some(manifest.taken_at);
    }
    let encrypted = encryption_mark_of(set_dir)?;
    if encrypted.place != mark {
        return None;
    }
    encrypted.taken_at.as_deref()?.parse().ok()
}

fn manifest_of(set_dir: &Path) -> Option<SetManifest> {
    let bytes = fs::read(set_dir.join(SET_MANIFEST)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn encryption_mark_of(set_dir: &Path) -> Option<super::encryption::EncryptionMark> {
    let bytes = fs::read(set_dir.join("encryption.json")).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// 置き場の中身を読み、取れた組は今の印を持つものだけにする（D36（仮））。
pub fn scan_place(at: &PlaceAt) -> io::Result<Scan> {
    scan_place_with_key(at, None)
}

pub fn scan_place_with_key(at: &PlaceAt, key: Option<&EncryptionKey>) -> io::Result<Scan> {
    let mut scan = scan_sets_with_key(&at.dir, key)?;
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

fn sets_in_with_key(at: &PlaceAt, key: Option<&EncryptionKey>) -> Vec<CompletedSet> {
    match scan_place_with_key(at, key) {
        Ok(scan) => scan.sets,
        Err(_) => Vec::new(),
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

/// 最後に走った保持だけの回（D5）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct RetentionOnly {
    pub at: DateTime<Utc>,
    pub deleted: u64,
    pub reason: Option<RetentionSkip>,
}

/// 選んだ置き場で最初に取りにいった回。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenFirstAttempt {
    pub mark: String,
    pub at: DateTime<Utc>,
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
    pub last_retention_only: Option<RetentionOnly>,
    /// 最後に取りにいった回（取れた回も失敗した回も）の始まりの時刻。時計の守りの前回（D18）。
    pub last_attempt: Option<DateTime<Utc>>,
    /// 時計が先へ進んだ回のうち、30 日を数え終えていないもの（D50（仮））。
    pub clock_jumps: Vec<ClockJump>,
    /// 記録を失った回に読めず、組の時刻から数え直していない置き場の印（D53（仮））。
    pub recount_pending: Option<String>,
    /// 次に取れる回まで完全にする（DB の写しの確かめが通らなかった）。
    pub full_required: bool,
    /// この版で最初に取りにいった回の始まり。
    pub first_attempt: Option<DateTime<Utc>>,
    /// 最後に取れた回の後で最初に失敗した時刻。
    pub failing_since: Option<DateTime<Utc>>,
    /// いま選んでいる置き場で最初に取りにいった回。
    pub chosen_first_attempt: Option<ChosenFirstAttempt>,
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

    /// いま選んでいる置き場の印が変わったら、その置き場の起点を作り直す。
    pub fn note_chosen_attempt(&mut self, mark: Option<&str>, started: DateTime<Utc>) {
        self.chosen_first_attempt = mark.map(|mark| {
            if self
                .chosen_first_attempt
                .as_ref()
                .is_some_and(|previous| previous.mark == mark)
            {
                return self
                    .chosen_first_attempt
                    .clone()
                    .expect("印が同じなら値がある");
            }
            ChosenFirstAttempt {
                mark: mark.to_owned(),
                at: started,
            }
        });
    }
}

/// 取りにいった回の結果を状態の記録へ反映する。
pub fn note_attempt(
    status: &mut StatusRecord,
    started: DateTime<Utc>,
    result_at: DateTime<Utc>,
    ok: bool,
) {
    if status.first_attempt.is_none() {
        status.first_attempt = Some(started);
    }
    if ok {
        status.failing_since = None;
    } else if status.failing_since.is_none() {
        status.failing_since = Some(result_at);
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

/// 拠点内を切っている間に、組を取らず保持だけを走らせる（D5）。
/// 設定が読めないときは、入切が分からないため何もしない（D18）。
pub async fn run_retention_only(config: &BackupConfig, started: DateTime<Utc>) -> io::Result<()> {
    let controls = super::controls::read_or_default(&config.controls_file())?;
    if controls.local.enabled {
        return Ok(());
    }

    let mut status = read_status(config);
    let owned = config.clone();
    let scanned = blocking(move || scan_places(&owned)).await;
    let doomed = retention(
        config,
        &mut status,
        scanned,
        config.destination(false).place,
        started,
        None,
        true,
    );
    let reason = status
        .retention_skipped
        .as_ref()
        .filter(|skipped| skipped.at == started)
        .map(|skipped| skipped.reason);
    let mut deleted = 0;
    for (sets_dir, names) in doomed {
        let count = names.len() as u64;
        match blocking(move || delete_sets(&sets_dir, &names)).await {
            Some(Ok(())) => deleted += count,
            _ => tracing::warn!(kind = "backup_retention_failed", "古い組を消し切れない"),
        }
    }
    status.last_retention_only = Some(RetentionOnly {
        at: started,
        deleted,
        reason,
    });
    write_status(config, &status)?;
    tracing::info!(
        kind = "retention_only",
        at = %started,
        count = deleted,
        reason = reason.map(RetentionSkip::as_str).unwrap_or("none"),
        "保持だけの回"
    );
    Ok(())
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
    run_to_with_origin(
        pool,
        config,
        destination,
        requested,
        SetOrigin::Scheduled,
        clock,
    )
    .await
}

/// `run_to` の今すぐ版。由来が `Now` / `SendNow` の回は予定の失敗回数に入れない。
pub async fn run_to_with_origin(
    pool: &PgPool,
    config: &BackupConfig,
    destination: Destination,
    requested: SetKind,
    origin: SetOrigin,
    clock: &Clock,
) -> Result<CompletedSet, FailureReason> {
    let mut status = read_status(config);
    // 前の暗号化回が停止・失敗して残した平文の DB（と解いた親の目録）は、次の回を始める前に消す。
    // 鍵を読めない回も消す（鍵を失う前の暗号化回が残したものを、鍵が戻るまで置きっぱなしにしない）。
    // 作り直すのは、この回が鍵を使うときだけ。
    // 予定の仕事は 1 つずつしか走らないため、ここで別の回の staging を消すことはない。
    let staging = config.state_dir.join("staging");
    let recreate = config.local_read_key.is_some();
    blocking(move || -> io::Result<()> {
        if staging.exists() {
            remove_tree(&staging)?;
        }
        if !recreate {
            return Ok(());
        }
        // The first round after install may run before `backups` exists.
        if let Some(parent) = staging.parent() {
            fs::create_dir_all(parent)?;
        }
        private_dir_builder().create(&staging)
    })
    .await
    .and_then(Result::ok)
    .ok_or(FailureReason::DbCopyFailed)?;
    // 回の始めに印があるときだけ消す（回の途中に置かれた印は次の回に効かせる）
    let restored = config.restored_mark().try_exists().unwrap_or(true);
    let started = clock();
    status.note_chosen_attempt(
        config
            .chosen_place()
            .as_ref()
            .map(|place| place.mark.as_str()),
        started,
    );
    if destination.chosen_unavailable {
        status.chosen_unavailable = Some(started);
    }
    let key_missing_fallback = config.local_encryption_requested
        && config.local_encryption_key_missing
        && destination.place == Place::Chosen;
    if config.local_encryption_key_missing {
        tracing::warn!(
            kind = "backup",
            reason = "encrypt_key_missing",
            "拠点内暗号化の鍵を読めない"
        );
        // 状態の置き場の読み書きも worker の外でする（review R112）
        let state_root = config
            .state_dir
            .parent()
            .unwrap_or(&config.state_dir)
            .to_path_buf();
        blocking(move || {
            let mut offsite = crate::offsite::status::read(&state_root);
            offsite.status = "encrypt_key_missing".to_owned();
            offsite.local_encryption = false;
            let _ = crate::offsite::status::write(&state_root, &offsite);
        })
        .await;
    }
    let target = match destination.place {
        Place::Chosen => config.chosen_place(),
        Place::Default => None,
    }
    .filter(|_| !key_missing_fallback)
    .unwrap_or_else(|| config.default_place());
    // 印は、古い組を消し終えるまで持つ（落とすのはこの関数の終わり）
    let holding = target.clone();
    let held = blocking(move || hold_mark(&holding)).await.flatten();
    let result = if held.is_some() {
        take(
            pool, config, &target, requested, restored, &status, started, origin,
        )
        .await
    } else {
        Err(FailureReason::DbCopyFailed)
    };
    // サーバが止まるので途中でやめた回は、途中で落ちた回と同じに数える（失敗に残さない。D55（仮））
    if result.is_err() && config.stop.is_requested() {
        return result;
    }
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
        }
        Err(reason) => {
            let at = clock();
            status.last_failure = Some(LastFailure {
                at,
                reason: *reason,
            });
            if origin == SetOrigin::Scheduled {
                let failures = status.failures_in(target.place);
                failures.retain(|f| japan_date(*f) == japan_date(at));
                failures.push(at);
            }
            status.full_required |= *reason == FailureReason::VerifyFailed;
            tracing::warn!(kind = "backup", reason = reason.as_str(), "組を取れない");
        }
    }
    if origin == SetOrigin::Scheduled {
        note_attempt(&mut status, started, clock(), result.is_ok());
    }
    let taken = result.as_ref().ok().map(CompletedSet::info);
    let retain = matches!(result, Ok(_) | Err(FailureReason::NoSpace));
    // 置き場を読むことと記録を書くことは、応答の無いドライブで実行環境を塞がないよう別のスレッドで行う（code.md R47）
    let owned = config.clone();
    let scanned = blocking(move || scan_places(&owned)).await;
    let doomed = retention(
        config,
        &mut status,
        scanned,
        target.place,
        started,
        taken.as_ref(),
        retain,
    );
    // 消す途中で落ちても回の結果が残るように、記録を先に書く
    let (owned, succeeded) = (config.clone(), result.is_ok());
    let written = blocking(move || {
        write_status(&owned, &status)
            .map(|()| !(restored && succeeded) || fs::remove_file(owned.restored_mark()).is_ok())
    })
    .await;
    match written {
        Some(Ok(true)) => {}
        // 印を消すのは `extend_floor` を書き終えてから。書けなければ印を残し、次の回も完全にする（code.md R35）
        Some(Ok(false)) => tracing::warn!(kind = "backup_restored_mark_kept", "戻した印を消せない"),
        _ => tracing::error!(kind = "backup_status_unwritable", "状態の記録を書けない"),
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
        // 設定に印が無いと、外付けを挿しても届かない。外した回と区別できるよう理由を分けて残す（code.md R51）
        if config
            .chosen
            .as_ref()
            .is_some_and(|chosen| chosen.id.is_none())
        {
            tracing::warn!(
                kind = "backup_config",
                reason = "chosen_id_missing",
                "選んだ置き場の印が設定に無い"
            );
        }
    }
    result
}

/// 保持が見る置き場を読む。見るのは既定の置き場と今の選んだ置き場の、直下の組の名前だけ
/// （移行の前の退避も、前に選んでいた置き場も入らない。D7・D36（仮））。
fn scan_places(config: &BackupConfig) -> Vec<(PlaceAt, io::Result<Scan>)> {
    [Some(config.default_place()), config.readable_chosen()]
        .into_iter()
        .flatten()
        .map(|at| {
            let scan = scan_place_with_key(&at, config.local_read_key.as_ref());
            (at, scan)
        })
        .collect()
}

/// この回の時計を記録に数え（D50（仮））、保持（D12・D36（仮））で消す組を置き場ごとに新しい順に返す。
/// 時計が狂ったと見える回は理由を記録して何も返さない。`scanned` は [`scan_places`] の結果（読み切れなければ `None`）、
/// `written` はこの回に組を書く置き場、`taken` はこの回に取れた組。`retain` が偽の回（空き以外の失敗）は保持を走らせない。
fn retention(
    config: &BackupConfig,
    status: &mut StatusRecord,
    scanned: Option<Vec<(PlaceAt, io::Result<Scan>)>>,
    written: Place,
    started: DateTime<Utc>,
    taken: Option<&SetInfo>,
    retain: bool,
) -> Vec<(PathBuf, Vec<SetName>)> {
    let mut places = Vec::new();
    // 読みに出したスレッドが戻らなければ、どの置き場も読めなかった回と同じに数える
    let mut unreadable_place = scanned.is_none();
    if unreadable_place {
        tracing::warn!(kind = "backup_retention_failed", "組の置き場を読めない");
    }
    for (at, scan) in scanned.into_iter().flatten() {
        match scan {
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
    let counted = recount(config, status, places, taken);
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
    // 数え直しがこの回の組でこの回を数えていれば、重ねて足さない。ほかの件（残している件と、ほかの
    // 置き場の件）には、この回の飛び・戻りを必ず数える（code.md R15）
    if counted.is_empty() {
        count_round(&mut status.clock_jumps, previous, started, &last_seq);
    } else {
        count_kept(&mut status.clock_jumps, previous, started);
        status.clock_jumps.extend(counted);
    }
    note_unread_places(&mut status.clock_jumps, places);
    status.last_attempt = Some(started);
}

/// 記録を失っていれば、読めた置き場の組の時刻から時計の記録を数え直す（D50（仮））。そのとき
/// 読めなかった選んだ置き場は、後で読めた回に数え直して足す（D53（仮））。この回に取れた組 `taken` の置き場の
/// 数え直しがこの回を時計が先へ進んだ回と数えていれば、その置き場の件は足さずに返す。
fn recount(
    config: &BackupConfig,
    status: &mut StatusRecord,
    places: &[PlaceSets<'_>],
    taken: Option<&SetInfo>,
) -> Vec<ClockJump> {
    let read = |mark: &str| places.iter().find(|place| place.mark == mark).copied();
    let recounted: Vec<PlaceSets<'_>> = if status.last_attempt.is_none() {
        status.clock_jumps = Vec::new();
        status.recount_pending = config
            .chosen_place()
            .map(|at| at.mark)
            .filter(|mark| read(mark).is_none());
        places.to_vec()
    } else if let Some(place) = status.recount_pending.as_deref().and_then(read) {
        status.recount_pending = None;
        vec![place]
    } else {
        Vec::new()
    };
    let mut counted = Vec::new();
    for place in recounted {
        let jumps = recount_jumps(&[place]);
        let this_round = taken.is_some_and(|taken| {
            place.sets.iter().any(|set| set.name == taken.name)
                && jumps.iter().any(|jump| jump.at == taken.taken_at)
        });
        if this_round {
            counted = jumps;
        } else {
            status.clock_jumps.extend(jumps);
        }
    }
    counted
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

/// 1 つの組を書く。失敗した回の置き場が印の合う置き場でなくなっていれば、書きかけを残さない
/// （替わった先のフォルダに DB と原本の写しを置いていかない。code.md R34）。
#[allow(clippy::too_many_arguments)]
async fn take(
    pool: &PgPool,
    config: &BackupConfig,
    target: &PlaceAt,
    requested: SetKind,
    restored: bool,
    status: &StatusRecord,
    started: DateTime<Utc>,
    origin: SetOrigin,
) -> Result<CompletedSet, FailureReason> {
    let mut written = None;
    let result = write_set(
        pool,
        config,
        target,
        requested,
        restored,
        status,
        started,
        &mut written,
        origin,
    )
    .await;
    if let (Err(_), Some(part)) = (&result, written) {
        if !still_holds(target).await
            && blocking(move || remove_tree(&part))
                .await
                .is_none_or(|removed| removed.is_err())
        {
            tracing::warn!(kind = "backup_cleanup_failed", "目録の無い組を消せない");
        }
    }
    result
}

/// [`take`] の本体。`written` に、いま書いている `.part` を残す。
#[allow(clippy::too_many_arguments)]
async fn write_set(
    pool: &PgPool,
    config: &BackupConfig,
    target: &PlaceAt,
    requested: SetKind,
    restored: bool,
    status: &StatusRecord,
    started: DateTime<Utc>,
    written: &mut Option<PathBuf>,
    origin: SetOrigin,
) -> Result<CompletedSet, FailureReason> {
    use FailureReason::{DbCopyFailed, ManifestUnwritable, MediaCopyFailed, VerifyFailed};

    let sets_dir = target.dir.as_path();
    // 選んだ置き場のフォルダは作らない（別の外付けが挿さると、親の権限を継いだ置き場ができる。D34（仮））
    if target.place == Place::Default {
        create_private_dirs(sets_dir).map_err(|_| DbCopyFailed)?;
    }
    let scan = {
        let at = target.clone();
        let key = config.local_read_key;
        blocking(move || scan_place_with_key(&at, key.as_ref()))
            .await
            .and_then(Result::ok)
            .ok_or(DbCopyFailed)?
    };
    let previous = scan.sets.last();
    let parent = match previous {
        Some(previous)
            if requested == SetKind::Incremental
                && !restored
                && !status.full_required
                && previous.manifest.seq >= status.extend_floor
                // 記録に無い置き場は `extend_floor` を失ったかもしれないので、組があっても積まない（code.md R43）
                && status
                    .last_success_in(&target.mark)
                    .is_some_and(|last| latest_is_readable(previous, last)) =>
        {
            extendable(
                pool,
                sets_dir,
                previous,
                &scan.sets,
                config.local_read_key.as_ref(),
            )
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
        let (at, leftovers) = (target.clone(), scan.leftovers.clone());
        let written = last_written(config);
        blocking(move || clean_leftovers(&at, &leftovers, written.as_deref()))
            .await
            .and_then(Result::ok)
            .ok_or(DbCopyFailed)?
    };
    clean_default_leftovers(config, target).await;
    ensure_room(pool, config, sets_dir, kind, &scan.sets, adopted.as_deref()).await?;
    if !still_holds(target).await {
        return Err(DbCopyFailed);
    }
    let (mut name, mut taken_at) = free_name_apart(sets_dir, started, kind).await?;
    let mut part = part_dir(sets_dir, &name);
    record_writing(config, &part).map_err(|_| DbCopyFailed)?;
    *written = Some(part.clone());
    {
        let part = part.clone();
        blocking(move || prepare_part(adopted.as_deref(), &part))
            .await
            .and_then(Result::ok)
            .ok_or(DbCopyFailed)?;
    }

    if !still_holds(target).await {
        return Err(DbCopyFailed);
    }
    struct StageCleanup(Option<PathBuf>);

    impl StageCleanup {
        fn disarm(&mut self) {
            self.0 = None;
        }
    }

    impl Drop for StageCleanup {
        fn drop(&mut self) {
            if let Some(path) = self.0.take() {
                let _ = remove_tree(&path);
            }
        }
    }

    let encrypted = config.local_encryption.is_some();
    let mut db_stage = if encrypted {
        let path = config.state_dir.join("staging").join(name.as_str());
        blocking({
            let path = path.clone();
            move || private_dir_builder().create(&path)
        })
        .await
        .and_then(Result::ok)
        .ok_or(DbCopyFailed)?;
        path
    } else {
        part.clone()
    };
    // 暗号化する DB の平文は、以降のどの失敗・停止の経路でも残さない。
    // `db_stage` は state_dir 配下だけなので、通常の .part を消すことはない。
    let mut staging_cleanup = encrypted.then(|| StageCleanup(Some(db_stage.clone())));
    // 暗号化した親の目録は、状態の置き場の一時の場所に解く。暗号化を切った回でも、組の中には置かない
    // （切っている間の組は ST30 の形のまま）。
    let parent_stage = config.state_dir.join("staging").join(name.as_str());
    let mut parent_cleanup = None;
    let parent_manifest =
        if let (Some(parent), Some(key)) = (parent, config.local_read_key.as_ref()) {
            let parent_dir = sets_dir.join(parent.name.as_str());
            // 選んだ外付けにある組を見るので、worker の外で見る（review R112）
            let marker = parent_dir.join("encryption.json");
            if blocking(move || marker.is_file()).await.unwrap_or(false) {
                let destination = parent_stage.join("parent");
                let source = parent_dir.join(DB_SUBDIR).join("backup_manifest");
                let key = *key;
                let manifest_destination = destination.clone();
                if !encrypted {
                    parent_cleanup = Some(StageCleanup(Some(parent_stage.clone())));
                }
                blocking(move || {
                    if let Some(parent) = destination.parent() {
                        fs::create_dir_all(parent.parent().unwrap_or(parent))?;
                        match private_dir_builder().create(parent) {
                            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
                                return Err(error)
                            }
                            _ => {}
                        }
                    }
                    private_dir_builder().create(&destination)?;
                    let bytes = decrypt_bytes(&source, &key)?;
                    fs::write(destination.join("backup_manifest"), bytes)
                })
                .await
                .and_then(Result::ok)
                .ok_or(DbCopyFailed)?;
                Some(manifest_destination.join("backup_manifest"))
            } else {
                Some(db_manifest_path(&parent_dir))
            }
        } else {
            parent.map(|p| db_manifest_path(&sets_dir.join(p.name.as_str())))
        };
    // 解いた親の目録は、この回が終わる（どの経路で抜けても）ときに消す
    let _parent_cleanup = parent_cleanup;
    let mut copied = copy_database(config, &db_stage, parent_manifest.as_deref()).await;
    let mut depends_on = parent.map(|p| p.name.as_str().to_owned());
    // 増分を断られた理由は道具の言語で変わるので読まない。同じ回で完全を 1 回試す（D41（仮））
    if copied == Tool::Failed && parent.is_some() {
        let db = db_stage.join(DB_SUBDIR);
        blocking(move || remove_tree(&db))
            .await
            .and_then(Result::ok)
            .ok_or(DbCopyFailed)?;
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
            let empty = db_stage.clone();
            let _ = if encrypted {
                blocking(move || remove_tree(&empty)).await
            } else {
                blocking(move || fs::remove_dir(&empty)).await
            };
            return Err(reason);
        }
        kind = SetKind::Full;
        depends_on = None;
        (name, taken_at) = free_name_apart(sets_dir, started, kind).await?;
        let full_part = part_dir(sets_dir, &name);
        // 名前を替えられてから記録を替える。替えられなければ、記録は引き継げる元の `.part` を指したまま
        // （次の回が原本を写し直さない。code.md R48）
        {
            let (from, to) = (part.clone(), full_part.clone());
            blocking(move || fs::rename(from, to))
                .await
                .and_then(Result::ok)
                .ok_or(DbCopyFailed)?;
        }
        // 記録を替えられなければ名前を戻す。記録は引き継げる元の `.part` を指したまま（code.md R54。
        // 替えた直後にサーバが落ちた窓と、名前を戻すのも落ちた二重の失敗は残り、次の回は原本を写し直す。
        // D41（仮）。code.md R60）
        if record_writing(config, &full_part).is_err() {
            let (from, to) = (full_part.clone(), part.clone());
            let back = blocking(move || fs::rename(from, to)).await;
            if back.is_none_or(|renamed| renamed.is_err()) {
                *written = Some(full_part);
            }
            return Err(DbCopyFailed);
        }
        part = full_part;
        if !encrypted {
            db_stage = part.clone();
        }
        *written = Some(part.clone());
        if !still_holds(target).await {
            return Err(DbCopyFailed);
        }
        copied = copy_database(config, &db_stage, None).await;
    }
    if copied != Tool::Done {
        return Err(DbCopyFailed);
    }
    let mut verify = match crate::spawn::command(
        crate::spawn::Executable::PgVerifybackup,
        &config.pg_verifybackup,
    ) {
        Ok(command) => command,
        Err(_) => return Err(VerifyFailed),
    };
    verify
        .arg(db_stage.join(DB_SUBDIR))
        .env_remove("PGPASSWORD");
    if run_tool(config, verify).await != Tool::Done {
        return Err(VerifyFailed);
    }
    let db_manifest_sha256 = {
        let manifest = db_manifest_path(&db_stage);
        sha256(
            &blocking(move || fs::read(manifest))
                .await
                .and_then(Result::ok)
                .ok_or(VerifyFailed)?,
        )
    };

    let staged_db = db_stage.join(DB_SUBDIR);
    let output_db = part.join(DB_SUBDIR);
    if let Some(key) = config.local_encryption.as_ref() {
        let key = *key;
        let stop: &'static StopSignal = config.stop;
        blocking(move || encrypt_db_tree(&staged_db, &output_db, key, stop))
            .await
            .and_then(Result::ok)
            .ok_or(MediaCopyFailed)?;
    } else if encrypted {
        blocking(move || {
            if let Some(parent) = output_db.parent() {
                private_dir_builder().create(parent)?;
            }
            fs::rename(staged_db, output_db)
        })
        .await
        .and_then(Result::ok)
        .ok_or(MediaCopyFailed)?;
    }
    if encrypted {
        let cleanup_stage = db_stage.clone();
        let _ = blocking(move || remove_tree(&cleanup_stage)).await;
        if let Some(cleanup) = &mut staging_cleanup {
            cleanup.disarm();
        }
    }

    #[cfg(ashiato_test_build)]
    pause(config).await;

    if !still_holds(target).await {
        return Err(MediaCopyFailed);
    }
    let files = {
        // 置き場を替えた直後は、もう一方の置き場の最後の組と比べる
        // （原本の置き場が見えないことを「空」と数えない。D40（仮））
        let previous_files = previous.map(|p| p.manifest.files.clone());
        let (elsewhere, written_place) = (config.clone(), target.place);
        let previous_full = scan
            .sets
            .iter()
            .rfind(|s| s.manifest.kind == SetKind::Full)
            .map(|s| (sets_dir.join(s.name.as_str()), s.manifest.files.clone()));
        let stop = config.stop;
        let (set_dir, media_dir, archive_copy_dir) = (
            part.clone(),
            config.media_dir.clone(),
            config.archive_copy_dir.clone(),
        );
        let encryption = config.local_encryption;
        // 前の完全の印は選んだ外付けにありうるので、worker の外で読む（review R112）
        let previous_mark = previous_full
            .as_ref()
            .map(|(dir, _)| dir.join("encryption.json"));
        let previous_full_fingerprint = blocking(move || {
            previous_mark.and_then(|mark| {
                fs::read(mark).ok().and_then(|bytes| {
                    serde_json::from_slice::<super::encryption::EncryptionMark>(&bytes)
                        .ok()
                        .map(|mark| mark.fingerprint)
                })
            })
        })
        .await
        .flatten();
        blocking(move || {
            let previous_files =
                previous_files.or_else(|| latest_files_elsewhere(&elsewhere, written_place));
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
                stop,
                encryption: encryption.as_ref(),
                previous_full_fingerprint: previous_full_fingerprint.as_deref(),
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
        depends_on: depends_on.clone(),
        taken_at,
        db_manifest_sha256,
        place: target.mark.clone(),
        origin,
        files,
    };
    if let Some(key) = config.local_encryption.as_ref() {
        let mark = super::encryption::EncryptionMark::new(
            key,
            &format!("{:?}", kind).to_lowercase(),
            seq,
            depends_on.as_deref(),
            &target.mark,
            Some(&taken_at.to_rfc3339()),
        );
        write_private(
            &part.join("encryption.json"),
            &serde_json::to_vec(&mark).map_err(|_| ManifestUnwritable)?,
        )
        .map_err(|_| ManifestUnwritable)?;
    }
    let (at, set_name, written_manifest) = (target.clone(), name.clone(), manifest.clone());
    let encryption = config.local_encryption;
    blocking(move || {
        finish(
            &at,
            &part,
            &set_name,
            &written_manifest,
            encryption.as_ref(),
        )
    })
    .await
    .and_then(Result::ok)
    .ok_or(ManifestUnwritable)?;
    Ok(CompletedSet {
        name,
        manifest,
        metadata_only: false,
    })
}

fn encrypt_db_tree(
    root: &Path,
    output: &Path,
    key: EncryptionKey,
    stop: &StopSignal,
) -> io::Result<()> {
    fn files(root: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
        for entry in fs::read_dir(root)? {
            let path = entry?.path();
            if path.is_dir() {
                files(&path, out)?;
            } else if path.is_file() {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut paths = Vec::new();
    files(root, &mut paths)?;
    for source in paths {
        let relative = source.strip_prefix(root).map_err(io::Error::other)?;
        let target = output.join(relative);
        // DB の写しは入れ子のフォルダ（`base/1/…`）に何個もファイルを持つ。親まで作り、あれば使う（review R89）
        if let Some(parent) = target.parent() {
            create_private_dirs(parent)?;
        }
        super::encryption::encrypt_file_with_stop(&source, &target, &key, || stop.is_requested())?;
    }
    Ok(())
}

/// `written` でない方の読める置き場の、最後の組の原本の目録。
fn latest_files_elsewhere(config: &BackupConfig, written: Place) -> Option<FilesManifest> {
    let other = match written {
        Place::Default => config.readable_chosen(),
        Place::Chosen => Some(config.default_place()),
    }?;
    sets_in_with_key(&other, config.local_read_key.as_ref())
        .into_iter()
        .rev()
        .find(|set| !set.metadata_only)
        .map(|set| set.manifest.files)
}

/// 次の回に `at` へ書く組の見込みの大きさ（D4。空きの見込み CH30 D8（仮）が読む）。中身は読まない。
///
/// 回の種類は回の始めまで決まらない（日曜・鎖・前の回の結果）ので、[`ensure_room`] と同じ見込みの関数で
/// 完全（DB + 前の完全の組に無い原本と書庫の写し）と増分（前の増分の 2 倍、無ければ DB）を出し、大きい方を返す。
/// 引き継ぐ書きかけの組は数えない（見込みは大きい側に寄る）。原本の置き場を読めなければ DB の分だけで数える
/// （その回のバックアップも原本を写せずに失敗し、状態の口に出る）。
pub fn next_set_estimate(config: &BackupConfig, at: &PlaceAt, db_bytes: u64) -> u64 {
    NextSetParts::measure(config, at).estimate(db_bytes)
}

/// 次に取る組の見込みのうち、置き場を歩いて読む部分（DB の大きさに依らない）。
/// 読むのは重い（原本の置き場の全部のファイルの大きさと組の目録）ので、状態の口はこれを使い回す（code.md R21）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextSetParts {
    /// 前の完全の組に無い原本と書庫の写しの和。
    pub unshared: u64,
    /// 前の増分の組の大きさ（無ければ `None`）。
    pub previous_incremental: Option<u64>,
}

impl NextSetParts {
    /// 置き場 `at` の組と原本の置き場を読む。
    pub fn measure(config: &BackupConfig, at: &PlaceAt) -> Self {
        // 暗号化した組は鍵で目録を読む（鍵なしでは印の欄だけの組になり、前の完全が無いと数える。review R93）
        let sets = sets_in_with_key(at, config.local_read_key.as_ref());
        let latest = |kind| {
            sets.iter()
                .rfind(|s| s.manifest.kind == kind && !s.metadata_only)
        };
        let unshared = unshared_bytes(
            config.media_dir.as_deref(),
            config.archive_copy_dir.as_deref(),
            latest(SetKind::Full).map(|s| &s.manifest.files),
            None,
        )
        .unwrap_or(0);
        let previous_incremental = latest(SetKind::Incremental)
            .and_then(|s| tree_bytes(&at.dir.join(s.name.as_str())).ok());
        Self {
            unshared,
            previous_incremental,
        }
    }

    /// 完全と増分の見込みの大きい方（[`ensure_room`] と同じ [`estimate_bytes`]）。
    pub fn estimate(self, db_bytes: u64) -> u64 {
        estimate_bytes(SetKind::Full, db_bytes, self.unshared, None).max(estimate_bytes(
            SetKind::Incremental,
            db_bytes,
            0,
            self.previous_incremental,
        ))
    }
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
    let latest = |kind| {
        sets.iter()
            .rfind(|s| s.manifest.kind == kind && !s.metadata_only)
    };
    let previous_full = latest(SetKind::Full).map(|s| s.manifest.files.clone());
    let previous_incremental = latest(SetKind::Incremental).map(|s| sets_dir.join(s.name.as_str()));
    let (media_dir, archive_copy_dir, partial, sets_dir, space) = (
        config.media_dir.clone(),
        config.archive_copy_dir.clone(),
        partial.map(Path::to_path_buf),
        sets_dir.to_path_buf(),
        config.space.clone(),
    );
    let state_dir = config.state_dir.clone();
    let offsite_staging = crate::offsite::sender::staging_dir(&config.offsite.state_dir);
    let trial_dir = crate::offsite::trial::trial_dir(&config.offsite.state_dir);
    let place = sets_dir.clone();
    let needs_state_space = config.local_encryption.is_some();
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
        let same_drive = sets_dir.starts_with(&state_dir);
        io::Result::Ok((
            unshared,
            previous_bytes,
            space(&sets_dir),
            // 状態の置き場のドライブを測るのは暗号化する回だけ（暗号化しない回は、既定の置き場なら同じドライブと分かる）
            if needs_state_space {
                space(&state_dir)
            } else {
                None
            },
            same_drive,
            // 拠点外へ送るために解いた一時の写し（状態の置き場のドライブにある）
            tree_bytes(&offsite_staging).unwrap_or(0),
            // 戻せるかの試しが取り出している写し（同じドライブ）
            tree_bytes(&trial_dir).unwrap_or(0),
        ))
    })
    .await;
    let Some(Ok((
        unshared,
        previous_bytes,
        drive,
        state_drive,
        under_state,
        offsite_bytes,
        trial_bytes,
    ))) = measured
    else {
        return Err(FailureReason::MediaCopyFailed);
    };
    let Some(drive) = drive else {
        tracing::warn!(
            kind = "backup_space_unmeasured",
            "置き場のドライブの空きを測れない"
        );
        return Err(FailureReason::NoSpace);
    };
    let db = u64::try_from(database).unwrap_or(0);
    let estimate = estimate_bytes(kind, db, unshared, previous_bytes);
    let mut room = Room {
        estimate,
        // 暗号化する回は、状態の置き場に DB の平文の写しを 1 つ置いてから暗号化して組へ書く（D5）
        state_estimate: config
            .local_encryption
            .is_some()
            .then(|| staging_estimate(kind, db, estimate)),
        drive,
        state_drive,
        // 置き場が状態の置き場の下にある（既定の置き場）か、測ったドライブが同じ（D22（仮）。review R94）
        same_drive: under_state || state_drive == Some(drive),
    };
    if room.fits(0) {
        return Ok(());
    }
    // 戻せるかの試しをやめさせれば足りるなら、やめさせて測り直す（拠点内の回を先に取る。#610）
    if trial_bytes > 0
        && !room.fits(offsite_bytes)
        && room.fits(offsite_bytes.saturating_add(trial_bytes))
    {
        let state_root = config.offsite.state_dir.clone();
        let (space, state_dir) = (config.space.clone(), config.state_dir.clone());
        let freed = blocking(move || {
            crate::offsite::trial::yield_space(&state_root)
                .then(|| (space(&place), space(&state_dir)))
        })
        .await
        .flatten();
        if let Some((Some(drive), state_drive)) = freed {
            tracing::warn!(
                kind = "backup",
                reason = "restore_trial_stopped",
                "拠点内の回の空きのために、戻せるかの試しをやめた"
            );
            room.drive = drive;
            room.state_drive = room.state_drive.and(state_drive);
            if room.fits(0) {
                return Ok(());
            }
        }
    }
    // 拠点外の一時の写しを消せば足りるなら、消して拠点内の回を先に取る（spec data-durability。review R87）
    if offsite_bytes > 0 && room.fits(offsite_bytes) {
        let state_root = config.offsite.state_dir.clone();
        let discarded = blocking(move || crate::offsite::sender::discard_staging(&state_root))
            .await
            .and_then(Result::ok);
        if discarded.is_some() {
            tracing::warn!(
                kind = "backup",
                reason = "offsite_staging_discarded",
                "拠点内の回の空きのために、拠点外の一時の写しを消した"
            );
            return Ok(());
        }
    }
    Err(FailureReason::NoSpace)
}

/// 暗号化する回に、状態の置き場に置く DB の平文の写しの見込み。完全は DB の大きさ。増分は `pg_basebackup` が
/// 変わったブロックだけを書くので、組の見込み（前の増分の 2 倍、無ければ DB の大きさ。`estimate_bytes`）と同じ
/// （毎日 DB 1 つ分の空きを求めない。review R113）。
pub(crate) fn staging_estimate(kind: SetKind, db: u64, set_estimate: u64) -> u64 {
    match kind {
        SetKind::Full => db,
        SetKind::Incremental => set_estimate,
    }
}

/// 回の空きの判定に使う見込みと、測ったドライブ。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Room {
    /// 組の置き場へ書く見込み（D4）。
    pub(crate) estimate: u64,
    /// 暗号化する回だけ、状態の置き場に置く DB の平文の写しの大きさ。
    pub(crate) state_estimate: Option<u64>,
    pub(crate) drive: DriveSpace,
    pub(crate) state_drive: Option<DriveSpace>,
    /// 組の置き場と状態の置き場が同じドライブ。
    pub(crate) same_drive: bool,
}

impl Room {
    /// 状態の置き場のドライブで `freed` バイトを空けたとき、どの見込みも余白（D22（仮））を残して入るか。
    /// 同じドライブなら、組と状態の置き場の一時の写しは同時に要るので和で比べる（review R94）。
    pub(crate) fn fits(&self, freed: u64) -> bool {
        let sets_free = if self.same_drive {
            self.drive.free.saturating_add(freed)
        } else {
            self.drive.free
        };
        let Some(state_estimate) = self.state_estimate else {
            return has_room(sets_free, self.estimate);
        };
        let Some(state_drive) = self.state_drive else {
            return false;
        };
        if self.same_drive {
            has_room(sets_free, self.estimate.saturating_add(state_estimate))
        } else {
            has_room(sets_free, self.estimate)
                && has_room(state_drive.free.saturating_add(freed), state_estimate)
        }
    }
}

/// 通し番号が最後の読める組が、本当に 1 つ前の取れた回か。後の組の目録が読めなくなっていれば違う。
fn latest_is_readable(latest: &CompletedSet, recorded: &LastSuccess) -> bool {
    recorded.name == latest.name.as_str() || recorded.seq < latest.manifest.seq
}

/// `previous` の上に増分を積めるか（D11）: 依る組と DB の写しの目録が全部そろって読め、
/// 今の DB の位置が `previous` の写しの終わりの位置より前でない。
async fn extendable(
    pool: &PgPool,
    sets_dir: &Path,
    previous: &CompletedSet,
    sets: &[CompletedSet],
    key: Option<&EncryptionKey>,
) -> bool {
    // 目録を読むのは別のスレッド（応答の無いドライブで実行環境を塞がない。code.md R47）
    let (dir, previous_owned, sets_owned, key) = (
        sets_dir.to_path_buf(),
        previous.clone(),
        sets.to_vec(),
        key.copied(),
    );
    let Some(Some(previous_end)) =
        blocking(move || chain_end(&dir, &previous_owned, &sets_owned, key.as_ref())).await
    else {
        return false;
    };
    let now: Result<String, _> = sqlx::query_scalar("SELECT pg_current_wal_lsn()::text")
        .fetch_one(pool)
        .await;
    now.ok()
        .and_then(|text| parse_lsn(&text))
        .is_some_and(|now| now >= previous_end)
}

/// `previous` から完全の組まで、依る組と DB の写しの目録が全部そろって読めれば、`previous` の写しの
/// 終わりの位置。
fn chain_end(
    sets_dir: &Path,
    previous: &CompletedSet,
    sets: &[CompletedSet],
    key: Option<&EncryptionKey>,
) -> Option<u64> {
    let by_name: HashMap<&str, &CompletedSet> = sets.iter().map(|s| (s.name.as_str(), s)).collect();
    let mut current = previous;
    let mut previous_end = None;
    // 目録が壊れて依り方が輪になっていても終わるように、組の数で打ち切る
    for _ in 0..sets.len() {
        let set_dir = sets_dir.join(current.name.as_str());
        let manifest = db_manifest_path(&set_dir);
        let bytes = if set_dir.join("encryption.json").is_file() {
            decrypt_bytes(&manifest, key?).ok()?
        } else {
            fs::read(manifest).ok()?
        };
        if sha256(&bytes) != current.manifest.db_manifest_sha256 {
            return None;
        }
        if previous_end.is_none() {
            previous_end = Some(end_lsn(&bytes)?);
        }
        match &current.manifest.depends_on {
            Some(parent) => current = by_name.get(parent.as_str())?,
            None => return previous_end,
        }
    }
    None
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

/// [`free_name`] を別のスレッドで（置き場は外付けでありうる。応答の無いドライブで実行環境を塞がない。code.md R52）。
async fn free_name_apart(
    sets_dir: &Path,
    started: DateTime<Utc>,
    kind: SetKind,
) -> Result<(SetName, DateTime<Utc>), FailureReason> {
    let dir = sets_dir.to_path_buf();
    blocking(move || free_name(&dir, started, kind))
        .await
        .ok_or(FailureReason::DbCopyFailed)
}

/// まだ使われていない組の名前。同じ秒の名前か、その `.part` に何かあれば 1 秒ずつ後ろへずらす。残りを片付けた後に呼ぶ
/// （片付けられなかった残りの名前は使わない。最後に名前を替えるところで落ちる。code.md R49・R53）。
/// リンクも辿らずに「ある」と数える。
fn free_name(sets_dir: &Path, started: DateTime<Utc>, kind: SetKind) -> (SetName, DateTime<Utc>) {
    let taken = |path: PathBuf| fs::symlink_metadata(path).is_ok();
    let mut at = started;
    loop {
        let name = SetName::new(at, kind);
        if !taken(sets_dir.join(name.as_str())) && !taken(part_dir(sets_dir, &name)) {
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

/// 最後に書き始めた `.part` の場所。記録が無い・読めないときは `None`（何も引き継がない）。
fn last_written(config: &BackupConfig) -> Option<PathBuf> {
    let bytes = read_bounded(&config.writing_file(), MAX_WRITING_BYTES).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// これから書く `.part` の場所を、状態の置き場（サービスだけが書ける）に残す。
fn record_writing(config: &BackupConfig, part: &Path) -> io::Result<()> {
    create_private_dirs(&config.state_dir)?;
    let file = config.writing_file();
    let next = file.with_extension("json.tmp");
    write_private(&next, &serde_json::to_vec(part).map_err(io::Error::from)?)?;
    fs::rename(next, file)
}

/// 選んだ置き場に書く回は、既定の置き場の書きかけも片付ける（書かない方の書きかけを見る者がいないと、
/// 後で本文ごと消した記録が保持の外に残り続ける。D54（仮）。code.md R22）。消せなくても回は続ける。
async fn clean_default_leftovers(config: &BackupConfig, target: &PlaceAt) {
    if target.place == Place::Default {
        return;
    }
    let default = config.default_place();
    let cleaned = blocking(move || match scan_place(&default) {
        Ok(scan) => clean_leftovers(&default, &scan.leftovers, None).is_ok(),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    })
    .await;
    if cleaned != Some(true) {
        tracing::warn!(kind = "backup_cleanup_failed", "目録の無い組を消せない");
    }
}

/// 書きかけか: `.part` か、中身の並びを読み切れて目録が無い（読めないことを「無い」と数えない）。
fn unfinished(dir: &Path) -> bool {
    let part = dir
        .file_name()
        .is_some_and(|name| name.to_string_lossy().ends_with(PART_SUFFIX));
    part || fs::read_dir(dir).is_ok_and(|mut listed| {
        listed.all(|entry| entry.is_ok_and(|entry| entry.file_name() != SET_MANIFEST))
    })
}

/// 目録の無い組を片付ける。サーバ自身が最後に書き始めた `written` に写し終えた原本があれば、この回が
/// 引き継ぐので、原本と書庫の写しだけにして返す。ほかの残りは、ほかの利用者が置いた物かもしれないので
/// 引き継がない（D54（仮）。code.md R21）。
pub(crate) fn clean_leftovers(
    at: &PlaceAt,
    leftovers: &[PathBuf],
    written: Option<&Path>,
) -> io::Result<Option<PathBuf>> {
    if !holds_mark(at) {
        return Err(io::Error::other("置き場の印が合わない"));
    }
    // リンクは辿らない
    let real_dir = |path: &Path| fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_dir());
    let holds_files = |dir: &&PathBuf| {
        [MEDIA_SUBDIR, ARCHIVE_COPY_SUBDIR]
            .iter()
            .any(|sub| real_dir(&dir.join(sub)))
    };
    let adopted = leftovers
        .iter()
        .find(|dir| Some(dir.as_path()) == written)
        .filter(holds_files);
    for leftover in leftovers.iter().filter(|dir| Some(*dir) != adopted) {
        // 読めなかっただけの取れた組を消さない（外付けが外れて戻った。code.md R36）
        if !holds_mark(at) || !unfinished(leftover) || remove_tree(leftover).is_err() {
            tracing::warn!(kind = "backup_cleanup_failed", "目録の無い組を消せない");
        }
    }
    let Some(adopted) = adopted else {
        return Ok(None);
    };
    for entry in fs::read_dir(adopted)? {
        let entry = entry?;
        let name = entry.file_name();
        let is_dir = entry.file_type()?.is_dir();
        if is_dir && (name == MEDIA_SUBDIR || name == ARCHIVE_COPY_SUBDIR) {
            continue;
        }
        if is_dir {
            fs::remove_dir_all(entry.path())?;
        } else {
            remove_entry(&entry.path())?;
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
async fn copy_database(config: &BackupConfig, part: &Path, parent: Option<&Path>) -> Tool {
    let mut command = match crate::spawn::command(
        crate::spawn::Executable::PgBasebackup,
        &config.pg_basebackup,
    ) {
        Ok(command) => command,
        Err(_) => return Tool::Failed,
    };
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
    match run_tool(config, command).await {
        Tool::Done => {
            // 置き場（外付けでありうる）の stat は worker で直に行わない（code.md R47・R59）
            let manifest = db_manifest_path(part);
            if blocking(move || manifest.is_file()).await.unwrap_or(false) {
                Tool::Done
            } else {
                Tool::Failed
            }
        }
        end => end,
    }
}

/// 道具の終わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Done,
    Failed,
    /// 待つ上限を過ぎたか、サーバが止まるので打ち切った。
    Cut,
}

/// 道具を走らせて、終わるのを待つ。出力は捨てる。上限を過ぎたとき・サーバが止まるときは打ち切る
/// （錠を握ったまま待ち続けない・サービスの停止を塞がない。D55（仮）。code.md R23・R26）。
async fn run_tool(config: &BackupConfig, mut command: Command) -> Tool {
    let (stop, limit) = (config.stop, config.tool_limit);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    blocking(move || {
        let Ok(mut child) = command.spawn() else {
            return Tool::Failed;
        };
        let started = Instant::now(); // wall-clock-ok: 待った長さ（戻らない時計）だけ
        let mut pause = Duration::from_millis(1);
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Tool::Done,
                Ok(None) => {}
                _ => return Tool::Failed,
            }
            let stopped = stop.is_requested();
            if stopped || started.elapsed() >= limit {
                if !stopped {
                    tracing::warn!(
                        kind = "backup_tool_timeout",
                        "道具が上限までに終わらないので打ち切る"
                    );
                }
                kill(&mut child);
                return Tool::Cut;
            }
            std::thread::sleep(pause);
            pause = TOOL_POLL.min(pause * 2);
        }
    })
    .await
    .unwrap_or(Tool::Failed)
}

/// 道具を打ち切り、終わるのを少しだけ待つ。
fn kill(child: &mut std::process::Child) {
    if child.kill().is_err() {
        return;
    }
    let started = Instant::now(); // wall-clock-ok: 待った長さ（戻らない時計）だけ
    while started.elapsed() < KILL_WAIT && matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(TOOL_POLL);
    }
}

/// 止まる呼び出しを別のスレッドで走らせる。走り切れなければ `None`。
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

/// 試験の差し込み `ASHIATO_SERVER_TEST_BACKUP_SPACE=<大きさ>:<空き>`（バイト）: 置き場のドライブを測らず、
/// この大きさと空きとみなす。CI の runner の C: の空きは余白（D22（仮））に足りないことがあるので、
/// 既定の置き場に取らせる Windows の確かめだけが使う。読めない値は設定の誤りにして起動を止める
/// （黙って実測に戻ると、空きの失敗の待ちで同じ形に落ちる）。
#[cfg(ashiato_test_build)]
fn fixed_space(value: &str) -> anyhow::Result<SpaceProbe> {
    let parsed = value
        .split_once(':')
        .and_then(|(total, free)| Some((total.parse().ok()?, free.parse().ok()?)));
    let Some((total, free)) = parsed else {
        anyhow::bail!(
            "ASHIATO_SERVER_TEST_BACKUP_SPACE は <大きさ>:<空き>（バイト）で指定する: {value}"
        );
    };
    let fixed = DriveSpace { total, free };
    tracing::info!(
        kind = "backup_test_space",
        "試験の差し込み: 置き場のドライブを測らずに決めた大きさと空きとみなす"
    );
    Ok(Arc::new(move |_: &Path| Some(fixed)))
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
/// 置き場が替わっていれば書かない（原本の段は、フォルダを作り直しながら書く。code.md R34）。
pub(crate) fn finish(
    at: &PlaceAt,
    part: &Path,
    name: &SetName,
    manifest: &SetManifest,
    encryption: Option<&EncryptionKey>,
) -> io::Result<()> {
    if !holds_mark(at) {
        return Err(io::Error::other("置き場の印が合わない"));
    }
    let bytes = serde_json::to_vec(manifest).map_err(io::Error::from)?;
    match encryption {
        Some(key) => encrypt_bytes(&bytes, &part.join(SET_MANIFEST), key)?,
        None => write_private(&part.join(SET_MANIFEST), &bytes)?,
    }
    fs::rename(part, at.dir.join(name.as_str()))?;
    sync_dir(&at.dir)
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
