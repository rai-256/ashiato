#![allow(unsafe_code)]
//! 中身が入るフォルダを、サービスと管理者だけが開ける形に閉じる（issue #627）。
//!
//! フォルダの権限だけを替えても、中の既存のファイルは前の権限のまま残り、場所が分かれば開ける。持ち主も権限を
//! 書き換えられる。そこで中の物を 1 つずつ見て、権限と持ち主を今の形にそろえる。上から順に替えるので、途中で
//! 止まっても開く向きの形は通らず、もう一度走らせれば残りだけを替える。もう合っている物には書かない。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND,
    ERROR_SHARING_VIOLATION, HANDLE, INVALID_HANDLE_VALUE, LUID,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, ConvertSidToStringSidW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION,
    SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    AdjustTokenPrivileges, LookupPrivilegeValueW, SetKernelObjectSecurity,
    DACL_SECURITY_INFORMATION, LUID_AND_ATTRIBUTES, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES,
    TOKEN_PRIVILEGES, TOKEN_QUERY, UNPROTECTED_DACL_SECURITY_INFORMATION,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, READ_CONTROL, WRITE_DAC,
    WRITE_OWNER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use crate::filesystem::{wide, wide_str, LocalAlloc};

const ADMINISTRATORS: &str = "S-1-5-32-544";
const SYSTEM: &str = "S-1-5-18";
/// サービスの書き（MODIFY）。
const MODIFY: u32 = 0x0013_01BF;
const FULL_CONTROL: u32 = 0x001F_01FF;

/// 閉じた結果。`changed` は書き直した物、`kept` はもう合っていた物の数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClosedTree {
    pub changed: u64,
    pub kept: u64,
    /// 別の場所にも名前があるファイル。替えると、その別の場所の権限まで変わるので触らない。
    pub linked: u64,
}

/// 閉じる根を、誰の持ち物なら受けるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootOwner {
    /// 状態の置き場の中（ほかの利用者は作れない）。
    Any,
    /// 別のドライブなど。管理者・SYSTEM・そのサービスが持ち主のときだけ閉じる。
    Trusted,
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: 開けたハンドルだけを包む。
        unsafe { CloseHandle(self.0) };
    }
}

fn error(what: &str, path: &Path) -> String {
    format!(
        "{what}: {}（{}）",
        path.display(),
        io::Error::last_os_error()
    )
}

fn enable_privilege(name: &str) -> Result<(), String> {
    let fail = || format!("特権 {name} を使えない（{}）", io::Error::last_os_error());
    let mut token: HANDLE = core::ptr::null_mut();
    // SAFETY: 出力の置き場はこの関数の変数で、失敗は戻り値で見る。
    unsafe {
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &raw mut token,
        ) == 0
        {
            return Err(fail());
        }
    }
    let token = Handle(token);
    let mut luid = LUID::default();
    let wide_name = wide_str(name);
    // SAFETY: 名前は 0 で終わる UTF-16、出力の置き場はこの関数の変数。
    if unsafe { LookupPrivilegeValueW(core::ptr::null(), wide_name.as_ptr(), &raw mut luid) } == 0 {
        return Err(fail());
    }
    let state = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: luid,
            Attributes: SE_PRIVILEGE_ENABLED,
        }],
    };
    // SAFETY: `state` は 1 件の並びで、前の値は受け取らない。
    let adjusted = unsafe {
        AdjustTokenPrivileges(
            token.0,
            0,
            &raw const state,
            0,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
        )
    };
    // 特権を持たないときも戻り値は成功で、最後の誤りにだけ出る
    // SAFETY: 直前の呼び出しの結果を読むだけ。
    if adjusted == 0 || unsafe { GetLastError() } != 0 {
        return Err(fail());
    }
    Ok(())
}

/// 物の種類ごとの、付ける権限（SDDL の DACL の項目の並び）。順は受け継ぎの順と同じ。
fn entries(service_sid: &str, flags: &str) -> String {
    [
        (MODIFY, service_sid),
        (FULL_CONTROL, ADMINISTRATORS),
        (FULL_CONTROL, SYSTEM),
    ]
    .iter()
    .map(|(mask, sid)| format!("(A;{flags};0x{mask:x};;;{sid})"))
    .collect::<Vec<_>>()
    .concat()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Root,
    Directory,
    File,
}

/// 付ける DACL。根だけが受け継ぎを切り、中は根から受け継いだ形（後から出来るファイルと同じ）にする。
fn wanted_dacl(kind: Kind, service_sid: &str) -> String {
    match kind {
        Kind::Root => format!("D:P{}", entries(service_sid, "OICI")),
        // AR を付けないと、受け継ぎの印（AI）が落ちる
        Kind::Directory => format!("D:ARAI{}", entries(service_sid, "OICIID")),
        Kind::File => format!("D:ARAI{}", entries(service_sid, "ID")),
    }
}

/// SDDL の DACL を「受け継ぎを切っているか」と項目の並びにする。
fn dacl_parts(sddl: &str) -> Option<(bool, &str)> {
    let rest = sddl.split_once("D:")?.1;
    let (flags, entries) = rest.split_at(rest.find('(')?);
    Some((flags.contains('P'), entries.trim_end_matches('\0')))
}

struct Descriptor(LocalAlloc);

impl Descriptor {
    fn parse(sddl: &str) -> Result<Self, String> {
        let text = wide_str(sddl);
        let mut descriptor = core::ptr::null_mut();
        // SAFETY: 文字は 0 で終わる UTF-16、返った領域は LocalAlloc が放す。
        let converted = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                text.as_ptr(),
                SDDL_REVISION,
                &raw mut descriptor,
                core::ptr::null_mut(),
            )
        };
        if converted == 0 {
            return Err(format!(
                "権限の形を作れない（{}）",
                io::Error::last_os_error()
            ));
        }
        Ok(Self(LocalAlloc(descriptor.cast())))
    }

    /// DACL の SDDL（OS が書く形にそろえる）。
    fn dacl_text(&self) -> Result<String, String> {
        let mut text = core::ptr::null_mut();
        let mut length = 0;
        // SAFETY: 読むのは自分が持つ記述子で、返った文字は LocalAlloc が放す。
        let converted = unsafe {
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                self.0 .0,
                SDDL_REVISION,
                DACL_SECURITY_INFORMATION,
                &raw mut text,
                &raw mut length,
            )
        };
        if converted == 0 {
            return Err(format!("権限を読めない（{}）", io::Error::last_os_error()));
        }
        let text = LocalAlloc(text.cast());
        // SAFETY: OS が返した長さの範囲だけを読む。
        let value = unsafe { std::slice::from_raw_parts(text.0.cast::<u16>(), length as usize) };
        Ok(String::from_utf16_lossy(value))
    }
}

/// 今の持ち主の SID と DACL。
fn read_security(handle: &Handle, path: &Path) -> Result<(String, String), String> {
    let mut owner = core::ptr::null_mut();
    let mut descriptor = core::ptr::null_mut();
    // SAFETY: 出力の置き場はこの関数の変数で、返った記述子は LocalAlloc が放す。
    let status = unsafe {
        GetSecurityInfo(
            handle.0,
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &raw mut owner,
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            core::ptr::null_mut(),
            &raw mut descriptor,
        )
    };
    if status != 0 {
        return Err(format!(
            "権限を読めない: {}（Windows error {status}）",
            path.display()
        ));
    }
    let descriptor = Descriptor(LocalAlloc(descriptor.cast()));
    let owner = if owner.is_null() {
        String::new()
    } else {
        let mut text = core::ptr::null_mut();
        // SAFETY: `owner` は上の記述子の中を指し、記述子はまだ生きている。
        if unsafe { ConvertSidToStringSidW(owner, &raw mut text) } == 0 {
            return Err(error("持ち主を読めない", path));
        }
        let text = LocalAlloc(text.cast());
        let mut length = 0;
        // SAFETY: OS が返した 0 で終わる UTF-16 を、0 まで読む。
        unsafe {
            while *text.0.cast::<u16>().add(length) != 0 {
                length += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(text.0.cast(), length))
        }
    };
    Ok((owner, descriptor.dacl_text()?))
}

/// 長い場所（260 字を超える原本や組の中）でも開ける形。
fn extended(path: &Path) -> PathBuf {
    let text = path.as_os_str().to_string_lossy();
    if text.starts_with(r"\\") {
        path.to_path_buf()
    } else {
        PathBuf::from(format!(r"\\?\{}", text.replace('/', r"\")))
    }
}

/// 権限と持ち主を替えられる形で開く。リンクは行き先でなくリンクそのものを開く。無くなっていれば `None`。
/// 動いている DB が消している途中のファイルは、少しの間だけ断られるので待ってやり直す。
fn open(path: &Path) -> Result<Option<(Handle, BY_HANDLE_FILE_INFORMATION)>, String> {
    let name = wide(extended(path).as_os_str());
    let mut tries = 0;
    let handle = loop {
        // SAFETY: 名前は 0 で終わる UTF-16、返ったハンドルは Handle が閉じる。
        let handle = unsafe {
            CreateFileW(
                name.as_ptr(),
                READ_CONTROL | WRITE_DAC | WRITE_OWNER,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                core::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                core::ptr::null_mut(),
            )
        };
        if handle != INVALID_HANDLE_VALUE {
            break Handle(handle);
        }
        // SAFETY: 直前の呼び出しの結果を読むだけ。
        let code = unsafe { GetLastError() };
        if matches!(code, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
            return Ok(None);
        }
        if tries == 20 || !matches!(code, ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION) {
            return Err(format!(
                "権限を替えるために開けない: {}（Windows error {code}）",
                path.display()
            ));
        }
        tries += 1;
        std::thread::sleep(Duration::from_millis(100));
    };
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: 出力の置き場はこの関数の変数。
    if unsafe { GetFileInformationByHandle(handle.0, &raw mut information) } == 0 {
        return Err(error("種類を読めない", path));
    }
    Ok(Some((handle, information)))
}

/// 1 つの物の権限と持ち主をそろえる。書き直したら `true`。
fn close_one(handle: &Handle, path: &Path, kind: Kind, service_sid: &str) -> Result<bool, String> {
    let wanted = wanted_dacl(kind, service_sid);
    let expected = Descriptor::parse(&wanted)?.dacl_text()?;
    let (owner, current) = read_security(handle, path)?;
    let owner_trusted = [ADMINISTRATORS, SYSTEM, service_sid].contains(&owner.as_str());
    if owner_trusted && dacl_parts(&current) == dacl_parts(&expected) {
        return Ok(false);
    }
    let mut information = DACL_SECURITY_INFORMATION
        | if kind == Kind::Root {
            PROTECTED_DACL_SECURITY_INFORMATION
        } else {
            UNPROTECTED_DACL_SECURITY_INFORMATION
        };
    let sddl = if owner_trusted {
        wanted
    } else {
        information |= OWNER_SECURITY_INFORMATION;
        format!("O:BA{wanted}")
    };
    let descriptor = Descriptor::parse(&sddl)?;
    // SAFETY: 記述子は自分が持ち、ハンドルは WRITE_DAC と WRITE_OWNER で開いてある。
    if unsafe { SetKernelObjectSecurity(handle.0, information, descriptor.0 .0) } == 0 {
        return Err(error("権限を替えられない", path));
    }
    Ok(true)
}

/// `root` と、その中の既存のファイルとフォルダを、サービス（MODIFY）・管理者・SYSTEM だけが開ける形にする。
/// ほかの主体が持ち主の物は、持ち主を管理者に替える。リンクの行き先には触らない。サービスが動いていてもよい。
/// 管理者に上がっていれば、backup と restore の特権で、項目の無い物も替える。
pub fn close_directory_tree(
    root: &Path,
    service_sid: &str,
    root_owner: RootOwner,
) -> Result<ClosedTree, String> {
    // 特権が無い呼び手（サーバのサービス）は、自分が持ち主の物だけを替えられる。替えられない物では下で失敗する
    for name in ["SeBackupPrivilege", "SeRestorePrivilege"] {
        let _ = enable_privilege(name);
    }
    let mut result = ClosedTree::default();
    let mut waiting = vec![(root.to_path_buf(), Kind::Root)];
    while let Some((path, expected)) = waiting.pop() {
        let Some((handle, information)) = open(&path)? else {
            if expected == Kind::Root {
                return Err(format!("フォルダが無い: {}", path.display()));
            }
            continue;
        };
        let attributes = information.dwFileAttributes;
        let link = attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0;
        let directory = attributes & FILE_ATTRIBUTE_DIRECTORY != 0;
        if expected == Kind::Root && (link || !directory) {
            return Err(format!(
                "フォルダでないかリンクなので閉じない: {}",
                path.display()
            ));
        }
        if expected == Kind::Root && root_owner == RootOwner::Trusted {
            let (owner, _) = read_security(&handle, &path)?;
            if ![ADMINISTRATORS, SYSTEM, service_sid].contains(&owner.as_str()) {
                return Err(format!(
                    "ほかの利用者が持ち主なので閉じない: {}",
                    path.display()
                ));
            }
        }
        if !directory && information.nNumberOfLinks > 1 {
            result.linked += 1;
            continue;
        }
        let kind = match (expected, directory) {
            (Kind::Root, _) => Kind::Root,
            (_, true) => Kind::Directory,
            (_, false) => Kind::File,
        };
        if close_one(&handle, &path, kind, service_sid)? {
            result.changed += 1;
        } else {
            result.kept += 1;
        }
        drop(handle);
        if !directory || link {
            continue;
        }
        // フォルダを替えた後に中を並べるので、この後に出来る物は初めから新しい形を受け継ぐ
        let listing = match fs::read_dir(extended(&path)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            listing => listing,
        }
        .map_err(|error| format!("中を並べられない: {}（{error}）", path.display()))?;
        for entry in listing {
            let entry = entry
                .map_err(|error| format!("中を並べられない: {}（{error}）", path.display()))?;
            waiting.push((path.join(entry.file_name()), Kind::File));
        }
    }
    Ok(result)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::read_directory_security;
    use std::os::windows::fs::OpenOptionsExt as _;
    use std::process::Command;
    use std::time::Instant;

    /// `NT SERVICE\TrustedInstaller`（どの Windows にもあるサービスの SID）。
    const SERVICE: &str = "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";

    fn temporary(name: &str) -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix(&format!("ashiato-close-{name}-"))
            .tempdir()
            .unwrap()
    }

    fn icacls(path: &Path, args: &[&str]) {
        let done = Command::new("icacls")
            .arg(path)
            .args(args)
            .output()
            .unwrap();
        assert!(done.status.success(), "{done:?}");
    }

    fn assert_closed(path: &Path, protected: bool, flags: &str) {
        let (sddl, owner) = read_directory_security(&extended(path)).unwrap();
        let (is_protected, entries) = dacl_parts(&sddl).unwrap();
        assert_eq!(is_protected, protected, "{}: {sddl}", path.display());
        assert_eq!(
            entries,
            format!("(A;{flags};0x1301bf;;;{SERVICE})(A;{flags};FA;;;BA)(A;{flags};FA;;;SY)"),
            "{}: {sddl}",
            path.display()
        );
        assert!(
            [ADMINISTRATORS, SYSTEM, SERVICE].contains(&owner.as_str()),
            "{}: {owner}",
            path.display()
        );
    }

    fn me() -> String {
        let output = Command::new("whoami")
            .args(["/user", "/fo", "csv", "/nh"])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        format!(
            "S-1-{}",
            text.rsplit("S-1-")
                .next()
                .unwrap()
                .trim_matches(['"', '\r', '\n'])
        )
    }

    #[test]
    fn h627_closes_existing_files_and_owners_and_is_repeatable() {
        let folder = temporary("tree");
        let outside = temporary("outside");
        let root = folder.path().join("root");
        let deep = (0..12).fold(root.clone(), |path, n| {
            path.join(format!("{n}-{}", "d".repeat(30)))
        });
        fs::create_dir_all(extended(&deep)).unwrap();
        fs::write(extended(&deep.join("photo.jpg")), b"x").unwrap();
        fs::write(root.join("open.txt"), b"x").unwrap();
        fs::write(outside.path().join("kept.txt"), b"x").unwrap();
        // 中のファイルに、フォルダとは別の広い項目・切った受け継ぎ・本人の持ち物を残す
        let me = me();
        icacls(
            &root.join("open.txt"),
            &["/inheritance:d", "/grant", "*S-1-1-0:F"],
        );
        icacls(&root.join("open.txt"), &["/setowner", &format!("*{me}")]);
        icacls(&root, &["/grant", "*S-1-1-0:(OI)(CI)RX"]);
        // 外を指すリンクと、外にも名前があるファイル
        let junction = root.join("junction");
        let made = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&junction)
            .arg(outside.path())
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        fs::hard_link(outside.path().join("kept.txt"), root.join("linked.txt")).unwrap();
        let before = read_directory_security(&outside.path().join("kept.txt")).unwrap();
        let outside_before = read_directory_security(outside.path()).unwrap();
        // ほかのプログラムが共有なしで開いていても替えられる（動いている DB のファイル）
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(root.join("open.txt"))
            .unwrap();

        let first = close_directory_tree(&root, SERVICE, RootOwner::Any).unwrap();
        drop(held);
        // 根・12 のフォルダ・2 つのファイル・リンクそのもの
        assert_eq!((first.changed, first.linked), (16, 1), "{first:?}");
        assert_closed(&root, true, "OICI");
        assert_closed(&deep, false, "OICIID");
        assert_closed(&deep.join("photo.jpg"), false, "ID");
        assert_closed(&root.join("open.txt"), false, "ID");
        assert_eq!(
            read_directory_security(&outside.path().join("kept.txt")).unwrap(),
            before
        );
        assert_eq!(
            read_directory_security(outside.path()).unwrap(),
            outside_before
        );

        // 後から出来たファイルも同じ形で、走らせ直しは何も書かない
        fs::create_dir(root.join("later")).unwrap();
        fs::write(root.join("later").join("new.txt"), b"x").unwrap();
        icacls(&root.join("later"), &["/setowner", "*S-1-5-32-544", "/T"]);
        let second = close_directory_tree(&root, SERVICE, RootOwner::Any).unwrap();
        assert_eq!((second.changed, second.kept), (0, 18), "{second:?}");
        assert_closed(&root.join("later").join("new.txt"), false, "ID");
    }

    #[test]
    fn h627_refuses_a_link_a_file_and_a_chosen_folder_of_another_owner() {
        let folder = temporary("refuse");
        let target = folder.path().join("target");
        fs::create_dir(&target).unwrap();
        fs::write(folder.path().join("file"), b"x").unwrap();
        let link = folder.path().join("link");
        let made = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
        let before = read_directory_security(&target).unwrap();
        for path in [link, folder.path().join("file"), folder.path().join("none")] {
            assert!(close_directory_tree(&path, SERVICE, RootOwner::Any).is_err());
        }
        // LOCAL SERVICE（信じる一覧に無い主体）が持ち主
        icacls(&target, &["/setowner", "*S-1-5-19"]);
        assert!(close_directory_tree(&target, SERVICE, RootOwner::Trusted).is_err());
        assert_eq!(read_directory_security(&target).unwrap().1, "S-1-5-19");
        icacls(&target, &["/setowner", "*S-1-5-32-544"]);
        assert_eq!(
            dacl_parts(&read_directory_security(&target).unwrap().0),
            dacl_parts(&before.0)
        );
        close_directory_tree(&target, SERVICE, RootOwner::Trusted).unwrap();
        assert_closed(&target, true, "OICI");
    }

    /// 件数を増やしたときの時間を出す（`ASHIATO_CLOSE_TREE_FILES` で件数を替える）。
    #[test]
    #[allow(clippy::print_stdout)]
    fn h627_reports_the_time_for_many_files() {
        let count: usize = std::env::var("ASHIATO_CLOSE_TREE_FILES")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(2_000);
        let folder = temporary("many");
        for index in 0..count {
            let directory = folder.path().join(format!("{:02x}", index % 256));
            if index < 256 {
                fs::create_dir(&directory).unwrap();
            }
            fs::write(directory.join(format!("{index}.jpg")), b"x").unwrap();
        }
        let started = Instant::now();
        let first = close_directory_tree(folder.path(), SERVICE, RootOwner::Any).unwrap();
        let closing = started.elapsed();
        let started = Instant::now();
        let second = close_directory_tree(folder.path(), SERVICE, RootOwner::Any).unwrap();
        println!(
            "記録: 権限の付け直し files={count} first_ms={} again_ms={}",
            closing.as_millis(),
            started.elapsed().as_millis()
        );
        assert_eq!(first.changed as usize, count + count.min(256) + 1);
        assert_eq!(second.changed, 0);
    }
}
