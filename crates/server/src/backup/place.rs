//! 画面から選ぶ拠点内バックアップの置き場（CH45 Task 6）。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const MARK: &str = "place.json";
const SETS: &str = "ashiato-backups/sets";

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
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
    let Some((default_protected, mut default_entries)) = acl_entries(default_sddl) else {
        return false;
    };
    let Some((chosen_protected, mut chosen_entries)) = acl_entries(chosen_sddl) else {
        return false;
    };
    if !chosen_protected || !default_protected {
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
pub fn drives(current: Option<&Path>) -> Vec<DriveView> {
    let mut result = test_drives().unwrap_or_else(real_drives);
    for drive in &mut result {
        drive.place = current.and_then(|path| {
            drive_root(&drive.name)
                .map(|root| root.join(SETS))
                .filter(|sets| path == sets)
                .map(|p| p.display().to_string())
        });
        if let (Some(path), Some(root)) = (current, drive_root(&drive.name)) {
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
                        Some("filesystem".to_owned())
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
        powershell_drives()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
fn powershell_drives() -> Vec<DriveView> {
    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-CimInstance Win32_LogicalDisk | ConvertTo-Json -Compress",
        ])
        .output()
        .ok();
    let Some(output) = output else {
        return Vec::new();
    };
    #[derive(Deserialize)]
    struct Disk {
        #[serde(rename = "DeviceID")]
        device_id: Option<String>,
        #[serde(rename = "FileSystem")]
        filesystem: Option<String>,
        #[serde(rename = "Size")]
        size: Option<u64>,
        #[serde(rename = "FreeSpace")]
        free_space: Option<u64>,
        #[serde(rename = "DriveType")]
        drive_type: Option<u8>,
    }
    let disks: Vec<Disk> = serde_json::from_slice(&output.stdout)
        .ok()
        .map(|one: Disk| vec![one])
        .or_else(|| serde_json::from_slice(&output.stdout).ok())
        .unwrap_or_default();
    disks
        .into_iter()
        .filter_map(|d| {
            let name = d.device_id?;
            let filesystem = d.filesystem.unwrap_or_default();
            let kind = if d.drive_type == Some(4) {
                "network"
            } else if d.drive_type == Some(2) {
                "external"
            } else {
                "fixed"
            };
            let selectable = matches!(filesystem.as_str(), "NTFS" | "ReFS") && kind != "network";
            Some(DriveView {
                name,
                filesystem: filesystem.clone(),
                total_bytes: d.size.unwrap_or(0),
                free_bytes: d.free_space.unwrap_or(0),
                kind: kind.to_owned(),
                selectable,
                reason: if kind == "network" {
                    Some("network".to_owned())
                } else if filesystem.is_empty() {
                    Some("not_ready".to_owned())
                } else if !selectable {
                    Some("filesystem".to_owned())
                } else {
                    None
                },
                place: None,
            })
        })
        .collect()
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

pub fn selected_sets(value: &str) -> Result<PathBuf, &'static str> {
    if !is_drive_value(value) {
        return Err("invalid");
    }
    let root = drive_root(value).ok_or("not_ready")?;
    if let Some(drive) = drives(None)
        .into_iter()
        .find(|drive| drive.name.eq_ignore_ascii_case(value))
    {
        if !drive.selectable {
            return Err(match drive.reason.as_deref() {
                Some("network") => "network",
                Some("filesystem") => "filesystem",
                Some("not_empty") => "not_empty",
                Some("permissions") => "permissions",
                Some("same_drive") => "same_drive",
                _ => "not_ready",
            });
        }
    }
    Ok(root.join(SETS))
}

#[derive(Debug)]
pub struct PlaceSelection {
    pub sets: PathBuf,
    pub id: String,
    pub created: bool,
    old_mark: Option<Vec<u8>>,
}

impl PlaceSelection {
    pub fn rollback(self) {
        if self.created {
            let _ = fs::remove_dir_all(&self.sets);
        } else if let Some(mark) = self.old_mark {
            let _ = fs::write(self.sets.join(MARK), mark);
        }
    }
}

pub fn select_place(value: &str) -> Result<PlaceSelection, &'static str> {
    let sets = selected_sets(value)?;
    let existed = sets.exists();
    if !existed {
        create_place_dir(&sets).map_err(|_| "permissions")?;
    }
    let entries = fs::read_dir(&sets)
        .map_err(|_| "permissions")?
        .filter_map(Result::ok)
        .collect::<Vec<_>>();
    let has_mark = sets.join(MARK).is_file();
    classify_contents(entries.is_empty(), has_mark).inspect_err(|_| {
        if !existed {
            let _ = fs::remove_dir_all(&sets);
        }
    })?;
    let (default_acl, chosen_acl) = acl_values(&sets)?;
    if !same_acl(&default_acl, &chosen_acl) {
        if !existed {
            let _ = fs::remove_dir_all(&sets);
        }
        return Err("permissions");
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let old_mark = fs::read(sets.join(MARK)).ok();
    fs::write(sets.join(MARK), serde_json::json!({"id": id}).to_string())
        .map_err(|_| "permissions")?;
    Ok(PlaceSelection {
        sets,
        id,
        created: !existed,
        old_mark,
    })
}

fn create_place_dir(path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        let default = std::env::var_os("ASHIATO_BACKUP_DIR").ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "default backup directory is not configured",
            )
        })?;
        let (default_acl, _) = ashiato_winsvc::read_directory_security(Path::new(&default))
            .map_err(io::Error::other)?;
        let service_sid = acl_subject(&default_acl, 0x0013_01BF).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "service SID is not in default ACL",
            )
        })?;
        let owner_sid = acl_subject(&default_acl, 0x0012_00A9).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "owner SID is not in default ACL",
            )
        })?;
        let sddl = format!(
            "O:{service_sid}G:{service_sid}D:P(A;;0x1301bf;;;{service_sid})(A;;0x1200a9;;;{owner_sid})"
        );
        ashiato_winsvc::create_secure_directory_tree(path, &sddl).map_err(io::Error::other)
    }
    #[cfg(not(windows))]
    {
        fs::create_dir_all(path)
    }
}

fn acl_values(chosen: &Path) -> Result<(String, String), &'static str> {
    #[cfg(ashiato_test_build)]
    {
        if let Ok(value) = std::env::var("ASHIATO_BACKUP_TEST_ACL") {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&value) {
                return Ok((
                    value["default"]
                        .as_str()
                        .unwrap_or("D:P(A;;0x1;;;S-1-1)")
                        .to_owned(),
                    value["chosen"]
                        .as_str()
                        .unwrap_or("D:P(A;;0x1;;;S-1-1)")
                        .to_owned(),
                ));
            }
            if value == "mismatch" {
                return Ok(("D:P(A;;0x1;;;S-1-1)".into(), "D:P(A;;0x2;;;S-1-1)".into()));
            }
        }
    }

    #[cfg(windows)]
    {
        let default = std::env::var_os("ASHIATO_BACKUP_DIR").ok_or("permissions")?;
        let default = Path::new(&default);
        let (default_sddl, _) =
            ashiato_winsvc::read_directory_security(default).map_err(|_| "permissions")?;
        let (chosen_sddl, owner) =
            ashiato_winsvc::read_directory_security(chosen).map_err(|_| "permissions")?;
        if allowed_owner(&default_sddl, &owner) {
            Ok((default_sddl, chosen_sddl))
        } else {
            Err("owner")
        }
    }

    #[cfg(not(windows))]
    Err("permissions")
}

#[cfg(windows)]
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
        || acl_subject(default_sddl, 0x0013_01BF) == Some(owner)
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
