//! 画面から選ぶ拠点内バックアップの置き場（CH45 Task 6）。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const MARK: &str = "place.json";
const SETS_DIR: &str = "ashiato-backups";

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
#[schema(as = BackupDriveView)]
pub struct DriveView {
    pub name: String,
    pub filesystem: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub kind: String,
    pub selectable: bool,
    pub reason: Option<String>,
    pub place: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TestDrive {
    name: String,
    #[serde(default)]
    filesystem: String,
    #[serde(default)]
    total_bytes: u64,
    #[serde(default)]
    free_bytes: u64,
    #[serde(default = "default_kind")]
    kind: String,
    #[serde(default)]
    root: Option<PathBuf>,
}

fn default_kind() -> String {
    "fixed".to_owned()
}

/// 値はドライブ文字だけを受ける。フォルダや UNC はサーバに渡さない。
pub fn is_drive_value(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// SDDL の DACL を順序に依らず比較する。継承した ACE の印は比較から外す。
pub fn same_acl(default_sddl: &str, chosen_sddl: &str) -> bool {
    let Some((_default_protected, mut default_entries)) = acl_entries(default_sddl) else {
        return false;
    };
    let Some((chosen_protected, mut chosen_entries)) = acl_entries(chosen_sddl) else {
        return false;
    };
    if !chosen_protected {
        return false;
    }
    default_entries.sort();
    chosen_entries.sort();
    default_entries == chosen_entries
}

fn acl_entries(sddl: &str) -> Option<(bool, Vec<String>)> {
    let rest = sddl.trim().split_once("D:")?.1;
    let start = rest.find('(')?;
    let (flags, entries) = rest.split_at(start);
    let entries = entries.strip_prefix('(')?.strip_suffix(')')?;
    Some((
        flags.contains('P'),
        entries.split(")(").map(normalize_ace).collect(),
    ))
}

fn normalize_ace(entry: &str) -> String {
    let mut fields: Vec<String> = entry.split(';').map(str::to_owned).collect();
    if let Some(inheritance) = fields.get_mut(1) {
        *inheritance = inheritance
            .as_bytes()
            .chunks(2)
            .filter(|flag| *flag != b"ID")
            .flat_map(|flag| flag.iter().map(|b| char::from(*b)))
            .collect();
    }
    fields.join(";")
}

/// `created` はこの回に作ったフォルダか、既存置き場かを表す。
pub fn classify_contents(empty: bool, has_mark: bool) -> Result<(), &'static str> {
    if empty || has_mark {
        Ok(())
    } else {
        Err("not_empty")
    }
}

pub fn format_drive(
    name: &str,
    filesystem: &str,
    free_gb: u64,
    total_gb: u64,
    kind: &str,
) -> String {
    let kind = match kind {
        "external" => "外付け",
        "network" => "ネットワーク",
        _ => "",
    };
    if kind.is_empty() {
        format!("{name}（{filesystem}・空き {free_gb} GB / {total_gb} GB）")
    } else {
        format!("{name}（{filesystem}・空き {free_gb} GB / {total_gb} GB・{kind}）")
    }
}

/// テスト差し込みまたは実機からドライブ一覧を作る。
pub fn drives(current: Option<&Path>, state: Option<&Path>) -> Vec<DriveView> {
    let mut result = test_drives().unwrap_or_else(real_drives);
    for drive in &mut result {
        drive.place = current.and_then(|path| {
            drive_root(&drive.name)
                // `backup-dir` ではドライブ直下でなく任意のフォルダを選べる。
                // その選択を既定の `ashiato-backups\\sets` に作り直すと、画面は
                // 選ばれた行を示せない。選ばれた実際の sets の場所を返す。
                .filter(|root| path.starts_with(root))
                .map(|_| path.display().to_string())
        });
        if let (Some(path), Some(root)) = (state, drive_root(&drive.name)) {
            if path.starts_with(root) {
                drive.reason = Some("same_drive".to_owned());
            }
        }
    }
    result.sort_by(|left, right| {
        (left.place.is_none(), left.name.to_ascii_uppercase())
            .cmp(&(right.place.is_none(), right.name.to_ascii_uppercase()))
    });
    result
}

fn test_drives() -> Option<Vec<DriveView>> {
    #[cfg(not(ashiato_test_build))]
    return None;
    #[cfg(ashiato_test_build)]
    {
        let raw = std::env::var("ASHIATO_BACKUP_TEST_DRIVES").ok()?;
        let values: Vec<TestDrive> = serde_json::from_str(&raw).ok()?;
        Some(
            values
                .into_iter()
                .map(|d| {
                    let selectable =
                        matches!(d.filesystem.as_str(), "NTFS" | "ReFS") && d.kind != "network";
                    let reason = if d.kind == "network" {
                        Some("network".to_owned())
                    } else if d.filesystem.is_empty() {
                        Some("not_ready".to_owned())
                    } else if !matches!(d.filesystem.as_str(), "NTFS" | "ReFS") {
                        Some("no_permissions".to_owned())
                    } else {
                        None
                    };
                    DriveView {
                        name: d.name,
                        filesystem: d.filesystem,
                        total_bytes: d.total_bytes,
                        free_bytes: d.free_bytes,
                        kind: d.kind,
                        selectable,
                        reason,
                        place: None,
                    }
                })
                .collect(),
        )
    }
}

fn real_drives() -> Vec<DriveView> {
    #[cfg(windows)]
    {
        use sysinfo::{DiskRefreshKind, Disks};

        let disks =
            Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage());
        ashiato_winsvc::logical_drives()
            .into_iter()
            .map(|drive| {
                let root = PathBuf::from(format!(r"{}\", drive.name));
                let space = disks
                    .list()
                    .iter()
                    .filter(|disk| root.starts_with(disk.mount_point()))
                    .max_by_key(|disk| disk.mount_point().components().count());
                let selectable =
                    matches!(drive.filesystem.as_str(), "NTFS" | "ReFS") && drive.kind != "network";
                let not_ready = drive.filesystem.is_empty();
                let filesystem = drive.filesystem;
                DriveView {
                    name: drive.name,
                    filesystem,
                    total_bytes: space.map_or(0, |disk| disk.total_space()),
                    free_bytes: space.map_or(0, |disk| disk.available_space()),
                    kind: drive.kind.clone(),
                    selectable,
                    reason: if drive.kind == "network" {
                        Some("network".to_owned())
                    } else if not_ready {
                        Some("not_ready".to_owned())
                    } else if !selectable {
                        Some("no_permissions".to_owned())
                    } else {
                        None
                    },
                    place: None,
                }
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

fn drive_root(name: &str) -> Option<PathBuf> {
    #[cfg(ashiato_test_build)]
    {
        if let Ok(raw) = std::env::var("ASHIATO_BACKUP_TEST_DRIVES") {
            if let Ok(values) = serde_json::from_str::<Vec<TestDrive>>(&raw) {
                return values
                    .into_iter()
                    .find(|d| d.name.eq_ignore_ascii_case(name))
                    .and_then(|d| d.root);
            }
        }
    }
    #[cfg(windows)]
    {
        Some(PathBuf::from(format!(r"{name}\")))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn selected_sets(value: &str, sets_name: &str) -> Result<PathBuf, &'static str> {
    if !is_drive_value(value) {
        return Err("invalid");
    }
    let root = drive_root(value).ok_or("not_ready")?;
    if let Some(drive) = drives(None, None)
        .into_iter()
        .find(|drive| drive.name.eq_ignore_ascii_case(value))
    {
        if !drive.selectable {
            return Err(match drive.reason.as_deref() {
                Some("network") => "network",
                Some("no_permissions") => "permissions",
                Some("not_empty") => "not_empty",
                Some("permissions") => "permissions",
                Some("same_drive") => "same_drive",
                _ => "not_ready",
            });
        }
    }
    Ok(root.join(SETS_DIR).join(sets_name))
}

#[derive(Debug)]
pub struct PlaceSelection {
    pub sets: PathBuf,
    pub id: String,
    made: Made,
    old_mark: Option<Vec<u8>>,
}

impl PlaceSelection {
    pub fn rollback(self) {
        if self.made.sets {
            self.made.remove(&self.sets);
        } else if let Some(mark) = self.old_mark {
            let _ = fs::write(self.sets.join(MARK), mark);
        } else {
            let _ = fs::remove_file(self.sets.join(MARK));
        }
    }
}

/// この回に作ったフォルダ。断ったときに消すのはこれだけ（前からあったフォルダと組は消さない）。
#[derive(Debug, Clone, Copy)]
struct Made {
    sets: bool,
    parent: bool,
}

impl Made {
    fn remove(self, sets: &Path) {
        if self.sets {
            let _ = fs::remove_dir_all(sets);
        }
        if let (true, Some(parent)) = (self.parent, sets.parent()) {
            // 空のときだけ消える
            let _ = fs::remove_dir(parent);
        }
    }
}

/// `default_sets` は既定の置き場（`BackupConfig::sets_dir`）。権限の手本と、組の置き場の名前に使う。
/// 環境の `ASHIATO_BACKUP_DIR` は読まない —— インストーラはそれを設定に書かない。
pub fn select_place(value: &str, default_sets: &Path) -> Result<PlaceSelection, &'static str> {
    let sets_name = default_sets
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("sets");
    let sets = selected_sets(value, sets_name)?;
    let missing = |path: &Path| {
        path.try_exists()
            .map(|exists| !exists)
            .map_err(|_| "permissions")
    };
    let made = Made {
        sets: missing(&sets)?,
        parent: sets.parent().map_or(Ok(false), missing)?,
    };
    match prepare_place(&sets, default_sets, made.sets) {
        Ok((id, old_mark)) => Ok(PlaceSelection {
            sets,
            id,
            made,
            old_mark,
        }),
        Err(reason) => {
            made.remove(&sets);
            Err(reason)
        }
    }
}

/// 置き場を（無ければ）作り、中身と権限を確かめて新しい印を書く。返すのは新しい印と前の印。
fn prepare_place(
    sets: &Path,
    default_sets: &Path,
    create: bool,
) -> Result<(String, Option<Vec<u8>>), &'static str> {
    if create {
        create_place_dir(sets, default_sets).map_err(|_| "permissions")?;
    }
    let empty = fs::read_dir(sets)
        .map_err(|_| "permissions")?
        .next()
        .is_none();
    classify_contents(empty, sets.join(MARK).is_file())?;
    let (default_acl, mut chosen_acl) = acl_values(sets, default_sets)?;
    let older = older_place_service(&default_acl, &chosen_acl);
    let service = older.or_else(|| {
        same_acl(&default_acl, &chosen_acl)
            .then(|| acl_subject(&default_acl, SERVICE_MASK))
            .flatten()
    });
    if let Some(service) = service.filter(|_| !create) {
        // 前からある置き場は、使う前に毎回中まで閉じる（issue #627）。途中で止まると根だけが閉じた形で残るので、
        // 根の形では判断しない。もう閉じた物には書かない
        close_existing_place(sets, service)?;
        chosen_acl = acl_values(sets, default_sets)?.1;
    }
    if !same_acl(&default_acl, &chosen_acl) {
        return Err("permissions");
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let old_mark = fs::read(sets.join(MARK)).ok();
    fs::write(sets.join(MARK), serde_json::json!({"id": id}).to_string())
        .map_err(|_| "permissions")?;
    Ok((id, old_mark))
}

/// 前の版が作った置き場の形（受け継がず、サービスの書きと、1 人の利用者の読みだけ）なら、サービスの SID。
pub(crate) fn older_place_service<'a>(default_sddl: &'a str, chosen_sddl: &str) -> Option<&'a str> {
    let service = acl_subject(default_sddl, SERVICE_MASK)?;
    let (protected, entries) = acl_entries(chosen_sddl)?;
    let one_reader = entries.iter().any(|entry| {
        entry
            .strip_prefix("A;OICI;0x1200a9;;;")
            .is_some_and(|who| who == "LA" || who.starts_with("S-1-5-21-"))
    });
    let service_writes = entries.contains(&format!("A;OICI;0x{SERVICE_MASK:x};;;{service}"));
    (protected && entries.len() == 2 && one_reader && service_writes).then_some(service)
}

/// 替える物が残っていて、その持ち主がサーバのサービスでなければ断る（インストーラの走らせ直しで閉じる）。
/// 組の外と中身を分け合うファイルと、別の場所を指すリンクがあっても断る。
fn close_existing_place(sets: &Path, service: &str) -> Result<(), &'static str> {
    #[cfg(ashiato_test_build)]
    if test_acl_values().is_some() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let place = ashiato_winsvc::Place::Sets { reader: None };
        match ashiato_winsvc::close_directory_tree(sets, service, place) {
            Ok(closed) if closed.linked == 0 && closed.links == 0 => Ok(()),
            _ => Err("permissions"),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (sets, service);
        Ok(())
    }
}

fn create_place_dir(path: &Path, default_sets: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        let (default_acl, _) =
            ashiato_winsvc::read_directory_security(default_sets).map_err(io::Error::other)?;
        let sddl = place_sddl(&default_acl).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "service or owner SID is not in default ACL",
            )
        })?;
        ashiato_winsvc::create_secure_directory_tree(path, &sddl).map_err(io::Error::other)
    }
    #[cfg(not(windows))]
    {
        let _ = default_sets;
        fs::create_dir_all(path)
    }
}

/// 既定の置き場の権限（SDDL）から、新しい置き場に付ける権限を組む。持ち主はサービスで、受け継ぎを切る。
#[cfg(any(windows, test))]
pub(crate) fn place_sddl(default_sddl: &str) -> Option<String> {
    let service = acl_subject(default_sddl, SERVICE_MASK)?;
    Some(format!(
        "O:{service}G:{service}D:P(A;OICI;0x{SERVICE_MASK:x};;;{service})(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)"
    ))
}

/// サービスの書き（MODIFY）。ほかは管理者と SYSTEM だけが開ける（issue #627）。インストーラの
/// `content_entries` と同じ形。
const SERVICE_MASK: u32 = 0x0013_01BF;

fn acl_values(chosen: &Path, default_sets: &Path) -> Result<(String, String), &'static str> {
    #[cfg(ashiato_test_build)]
    {
        if let Some(value) = test_acl_values() {
            return value;
        }
    }

    #[cfg(windows)]
    return real_acl_values(chosen, default_sets);

    #[cfg(not(windows))]
    {
        let _ = (chosen, default_sets);
        Err("permissions")
    }
}

#[cfg(windows)]
fn real_acl_values(chosen: &Path, default_sets: &Path) -> Result<(String, String), &'static str> {
    let (default_sddl, _) =
        ashiato_winsvc::read_directory_security(default_sets).map_err(|_| "permissions")?;
    let (chosen_sddl, owner) =
        ashiato_winsvc::read_directory_security(chosen).map_err(|_| "permissions")?;
    if allowed_owner(&default_sddl, &owner) {
        Ok((default_sddl, chosen_sddl))
    } else {
        Err("owner")
    }
}

#[cfg(ashiato_test_build)]
fn test_acl_values() -> Option<Result<(String, String), &'static str>> {
    let value = std::env::var("ASHIATO_BACKUP_TEST_ACL").ok()?;
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&value) {
        return Some(Ok((
            value["default"]
                .as_str()
                .unwrap_or("D:P(A;;0x1;;;S-1-1)")
                .to_owned(),
            value["chosen"]
                .as_str()
                .unwrap_or("D:P(A;;0x1;;;S-1-1)")
                .to_owned(),
        )));
    }
    (value == "mismatch").then(|| Ok(("D:P(A;;0x1;;;S-1-1)".into(), "D:P(A;;0x2;;;S-1-1)".into())))
}

fn acl_subject(sddl: &str, wanted_mask: u32) -> Option<&str> {
    sddl.split('(').skip(1).find_map(|entry| {
        let fields: Vec<_> = entry.trim_end_matches(')').split(';').collect();
        let mask = fields.get(2)?.strip_prefix("0x")?;
        let subject = fields.get(5)?;
        (u32::from_str_radix(mask, 16).ok()? == wanted_mask).then_some(*subject)
    })
}

#[cfg(windows)]
fn allowed_owner(default_sddl: &str, owner: &str) -> bool {
    matches!(owner, "S-1-5-32-544" | "S-1-5-18")
        || acl_subject(default_sddl, SERVICE_MASK) == Some(owner)
}

pub fn retained_after_prune(
    entries: Vec<(String, Result<usize, ()>)>,
) -> Vec<(String, Option<usize>)> {
    entries
        .into_iter()
        .filter_map(|(place, count)| match count {
            Ok(0) => None,
            Ok(n) => Some((place, Some(n))),
            Err(()) => Some((place, None)),
        })
        .collect()
}

pub fn count_sets(path: &Path) -> io::Result<usize> {
    fs::read_dir(path)?.try_fold(0, |count, entry| {
        let entry = entry?;
        Ok(count
            + usize::from(
                entry.file_type()?.is_dir() && entry.path().join("manifest.json").is_file(),
            ))
    })
}
