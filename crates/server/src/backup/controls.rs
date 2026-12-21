// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! バックアップの予定と入切を保存する `controls.json`。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc, Weekday};
use serde::{Deserialize, Serialize};

use super::plan::{Frequency, Schedule};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchState {
    pub enabled: bool,
    #[serde(default)]
    pub off_since: Option<DateTime<Utc>>,
    #[serde(default)]
    pub enabled_since: Option<DateTime<Utc>>,
}

impl Default for SwitchState {
    fn default() -> Self {
        Self {
            enabled: true,
            off_since: None,
            enabled_since: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetainedCopy {
    pub place: String,
    pub repository: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Controls {
    pub frequency: Frequency,
    pub hour: u8,
    pub full_weekday: Weekday,
    /// 予定を最後に変更した時刻。入れ直した時刻とは別に保持する。
    #[serde(default)]
    pub schedule_changed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub local: SwitchState,
    #[serde(default)]
    pub offsite: SwitchState,
    #[serde(default)]
    pub retained: Vec<RetainedCopy>,
    #[serde(default)]
    pub chosen_place_snapshot: Option<String>,
    #[serde(default)]
    pub offsite_url_snapshot: Option<String>,
}

impl Default for Controls {
    fn default() -> Self {
        let schedule = Schedule::default();
        Self {
            frequency: schedule.frequency,
            hour: schedule.hour,
            full_weekday: schedule.full_weekday,
            schedule_changed_at: None,
            local: SwitchState::default(),
            offsite: SwitchState::default(),
            retained: Vec::new(),
            chosen_place_snapshot: None,
            offsite_url_snapshot: None,
        }
    }
}

impl Controls {
    pub fn schedule(&self) -> Schedule {
        Schedule {
            frequency: self.frequency,
            hour: self.hour,
            full_weekday: self.full_weekday,
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        self.schedule().validate()
    }
}

pub fn path(state_dir: &Path, dev: bool) -> PathBuf {
    state_dir.join(if dev {
        "controls-dev.json"
    } else {
        "controls.json"
    })
}

pub fn read(file: &Path) -> io::Result<Controls> {
    let bytes = fs::read(file)?;
    let controls: Controls = serde_json::from_slice(&bytes)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    controls.validate().map_err(io::Error::other)?;
    Ok(controls)
}

pub fn read_or_default(file: &Path) -> io::Result<Controls> {
    match read(file) {
        Ok(value) => Ok(value),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Controls::default()),
        Err(error) => Err(error),
    }
}

pub fn write(file: &Path, controls: &Controls) -> io::Result<()> {
    let mut controls = controls.clone();
    controls.validate().map_err(io::Error::other)?;
    // 予定を保存する経路はこの関数に集約し、入れ直し時刻とは別に
    // 予定を変えた時刻を記録する。既存ファイルが無い初回保存は変更ではない。
    match read(file) {
        Ok(previous) if previous.schedule() != controls.schedule() => {
            controls.schedule_changed_at = Some(Utc::now());
        }
        // 壊れた controls.json を保存で直す経路でも、直前の予定の時刻を
        // 取り直しの対象にしない。以前の予定は読めないため、保存時刻から始める。
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            controls.schedule_changed_at = Some(Utc::now());
        }
        _ => {}
    }
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    // 書きかけの名前は書くたびに変える。同時に 2 つ書いても互いの書きかけを上書きしない（code.md R11）
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let next = file.with_extension(format!("json.tmp-{}-{seq}", std::process::id()));
    let bytes = serde_json::to_vec_pretty(&controls).map_err(io::Error::other)?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    use std::io::Write as _;
    let result = (|| {
        let mut target = options.open(&next)?;
        target.write_all(&bytes)?;
        target.sync_all()?;
        fs::rename(&next, file)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&next);
    }
    result?;
    // リネーム後も親を同期して、電源断後に古い controls.json へ戻らないようにする。
    // 付け替えは済んでいて保存はできているので、親の同期の失敗はログに残して Ok を返す
    // （Err にすると、画面に「保存できませんでした」と出るのに保存されている。code.md R50）。
    #[cfg(unix)]
    if sync_parent(file).is_err() {
        tracing::warn!(
            kind = "backup_controls",
            reason = "dir_sync_failed",
            "予定と入切の設定は書いたが、置き場のフォルダを同期できなかった"
        );
    }
    Ok(())
}

#[cfg(unix)]
fn sync_parent(file: &Path) -> io::Result<()> {
    #[cfg(test)]
    if tests::FAIL_DIR_SYNC.with(std::cell::Cell::get) {
        return Err(io::Error::other("dir sync failed (test)"));
    }
    fs::File::open(file.parent().unwrap_or_else(|| Path::new(".")))?.sync_all()
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default, clippy::unwrap_used)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    thread_local! {
        /// 親フォルダの同期をわざと落とす（このスレッドの試験だけ）。
        pub(super) static FAIL_DIR_SYNC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    // 付け替えの後に親の同期だけが落ちても、保存できたので Ok を返し、中身は書けている（code.md R50）
    #[cfg(unix)]
    #[test]
    fn ch45_controls_write_succeeds_when_only_the_dir_sync_fails() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("controls.json");
        let controls = Controls {
            hour: 5,
            ..Controls::default()
        };
        FAIL_DIR_SYNC.with(|fail| fail.set(true));
        let result = write(&file, &controls);
        FAIL_DIR_SYNC.with(|fail| fail.set(false));
        result.unwrap();
        assert_eq!(read_or_default(&file).unwrap().hour, 5);
    }

    #[test]
    fn ch45_controls_missing_file_uses_default_schedule() {
        let dir = TempDir::new().unwrap();
        let value = read_or_default(&dir.path().join("controls.json")).unwrap();
        assert_eq!(value.schedule(), Schedule::default());
        assert!(value.local.enabled);
    }

    #[test]
    fn ch45_controls_write_replaces_file_without_tmp_left_behind() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("controls.json");
        write(&file, &Controls::default()).unwrap();
        assert!(file.is_file());
        assert!(!dir.path().join("controls.json.tmp").exists());
        assert_eq!(read(&file).unwrap(), Controls::default());
    }

    #[test]
    fn ch45_controls_concurrent_writes_do_not_share_a_temporary_file() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("controls.json");
        let threads = (0..16u8)
            .map(|n| {
                let file = file.clone();
                std::thread::spawn(move || {
                    let mut value = Controls::default();
                    value.hour = n % 24;
                    write(&file, &value)
                })
            })
            .collect::<Vec<_>>();
        for thread in threads {
            thread.join().unwrap().unwrap();
        }
        read(&file).unwrap();
        let left = fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(left, 1, "書きかけが残った");
    }

    #[test]
    fn ch45_controls_invalid_json_is_an_error() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("controls.json");
        fs::write(&file, b"{").unwrap();
        assert_eq!(read(&file).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn ch45_controls_write_records_schedule_change_time() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("controls.json");
        write(&file, &Controls::default()).unwrap();

        let mut changed = Controls::default();
        changed.hour = 4;
        write(&file, &changed).unwrap();

        assert!(read(&file).unwrap().schedule_changed_at.is_some());
    }

    #[test]
    fn ch45_controls_repair_records_schedule_change_time() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("controls.json");
        fs::write(&file, b"{").unwrap();

        write(&file, &Controls::default()).unwrap();

        assert!(read(&file).unwrap().schedule_changed_at.is_some());
    }
}
