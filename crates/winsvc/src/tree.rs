#![allow(unsafe_code)]
//! 中身が入るフォルダを、サービスと管理者だけが開ける形に閉じる（issue #627）。
//!
//! フォルダの権限だけを替えても、中の既存のファイルは前の権限のまま残り、場所が分かれば開ける。持ち主も権限を
//! 書き換えられる。そこで中の物を 1 つずつ見て、権限と持ち主を今の形にそろえる。上から順に替えるので、途中で
//! 止まっても開く向きの形は通らず、もう一度走らせれば残りだけを替える。もう合っている物には書かない。

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{
    NtCreateFile, FILE_OPEN, FILE_OPEN_FOR_BACKUP_INTENT, FILE_OPEN_REPARSE_POINT,
    FILE_SYNCHRONOUS_IO_NONALERT,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, RtlNtStatusToDosError, ERROR_ACCESS_DENIED,
    ERROR_FILENAME_EXCED_RANGE, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, ERROR_PATH_NOT_FOUND,
    ERROR_SHARING_VIOLATION, HANDLE, INVALID_HANDLE_VALUE, LUID, OBJ_CASE_INSENSITIVE,
    UNICODE_STRING,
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
    CreateFileW, FileFullDirectoryInfo, GetFileInformationByHandle, GetFileInformationByHandleEx,
    GetFinalPathNameByHandleW, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    FILE_FULL_DIR_INFO, FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, READ_CONTROL, SYNCHRONIZE, WRITE_DAC,
    WRITE_OWNER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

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
    /// 別の場所を指すリンク。指す先には触らない。
    pub links: u64,
}

/// 閉じるフォルダの種類。状態の置き場の外は、サーバが書ける設定の値だけを根拠にせず、フォルダそのものが
/// この製品の置き場の形をしているときだけ閉じる。
#[derive(Clone, Copy)]
#[allow(missing_debug_implementations)] // 判定の関数を持つ
pub enum Place<'a> {
    /// 状態の置き場の中（ほかの利用者は書けない）。
    State,
    /// バックアップの組の置き場。持ち主が管理者・SYSTEM・サービスで、権限が今の形か、前の版が作った形
    /// （サービスの書きと、1 人の読みだけ）のときだけ閉じる。`reader` があれば、その 1 人はその利用者に限る。
    Sets { reader: Option<&'a str> },
    /// 設定で移した置き場。サービスに書きの権限が付けてあり、中が全部 `layout` のとおりの名前（根からの名前の並び・
    /// フォルダか）で、持ち主が管理者・SYSTEM・サービスか `people`（手で移した本人）で、ファイルが 1 つ以上ある
    /// ときだけ閉じる。
    Moved {
        people: &'a [String],
        layout: &'a dyn Fn(&[String], bool) -> bool,
    },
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

/// `parent` の中の `name` を開く（名前が空なら `parent` そのものを、別の権限で開き直す）。道の名前をたどり直さない
/// ので、途中のフォルダが差し替えられても別の場所を開かない。リンクは行き先でなくリンクそのものを開く。
fn open_in(parent: &Handle, name: &[u16], access: u32, any_case: bool) -> Result<Handle, u32> {
    let bytes = u16::try_from(name.len() * 2).map_err(|_| ERROR_FILENAME_EXCED_RANGE)?;
    let name = UNICODE_STRING {
        Length: bytes,
        MaximumLength: bytes,
        Buffer: name.as_ptr().cast_mut(),
    };
    let attributes = OBJECT_ATTRIBUTES {
        Length: core::mem::size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: parent.0,
        ObjectName: &raw const name,
        Attributes: if any_case { OBJ_CASE_INSENSITIVE } else { 0 },
        ..Default::default()
    };
    let mut handle: HANDLE = core::ptr::null_mut();
    let mut status_block = IO_STATUS_BLOCK::default();
    // SAFETY: 名前と親のハンドルは呼び出しの間生きていて、出力の置き場はこの関数の変数。
    let status = unsafe {
        NtCreateFile(
            &raw mut handle,
            access | SYNCHRONIZE,
            &raw const attributes,
            &raw mut status_block,
            core::ptr::null(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            FILE_OPEN,
            FILE_OPEN_REPARSE_POINT | FILE_OPEN_FOR_BACKUP_INTENT | FILE_SYNCHRONOUS_IO_NONALERT,
            core::ptr::null(),
            0,
        )
    };
    if status < 0 {
        // SAFETY: 値を替えるだけ。
        return Err(unsafe { RtlNtStatusToDosError(status) });
    }
    Ok(Handle(handle))
}

/// 道の名前で開くのは、ドライブの根と、状態の置き場の中のフォルダだけ。
fn open_path(path: &Path, access: u32) -> Result<Handle, String> {
    let name = wide(extended(path).as_os_str());
    // SAFETY: 名前は 0 で終わる UTF-16、返ったハンドルは Handle が閉じる。
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            access | SYNCHRONIZE,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            core::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            core::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(error("フォルダを開けない", path));
    }
    Ok(Handle(handle))
}

fn information(handle: &Handle, path: &Path) -> Result<BY_HANDLE_FILE_INFORMATION, String> {
    let mut information = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: 出力の置き場はこの関数の変数。
    if unsafe { GetFileInformationByHandle(handle.0, &raw mut information) } == 0 {
        return Err(error("種類を読めない", path));
    }
    Ok(information)
}

fn is_link(information: &BY_HANDLE_FILE_INFORMATION) -> bool {
    information.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

fn is_directory(information: &BY_HANDLE_FILE_INFORMATION) -> bool {
    information.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0
}

const LOOK: u32 = READ_CONTROL | FILE_READ_ATTRIBUTES;

/// 根を開く。状態の置き場の外は、ドライブの根から 1 段ずつリンクでないことを見て開き、開いた物の実際の場所が
/// 求めた道と同じことまで確かめる（リンク・割り当てたドライブ・短い名前を通った別の場所を閉じない）。
fn open_root(path: &Path, place: Place<'_>) -> Result<Handle, String> {
    let handle = if matches!(place, Place::State) {
        open_path(path, LOOK)?
    } else {
        let text = path.to_string_lossy().replace('/', r"\");
        let (drive, rest) = text
            .split_once('\\')
            .filter(|(drive, rest)| drive.len() == 2 && drive.ends_with(':') && !rest.is_empty())
            .ok_or_else(|| format!("ドライブからの場所でない: {}", path.display()))?;
        let mut handle = open_path(Path::new(&format!(r"{drive}\")), FILE_READ_ATTRIBUTES)?;
        for part in rest.trim_end_matches('\\').split('\\') {
            if matches!(part, "" | "." | "..") {
                return Err(format!("場所の書き方が違う: {}", path.display()));
            }
            let name: Vec<u16> = part.encode_utf16().collect();
            handle = open_in(&handle, &name, LOOK, true).map_err(|code| {
                format!(
                    "フォルダを開けない: {}（Windows error {code}）",
                    path.display()
                )
            })?;
            if is_link(&information(&handle, path)?) {
                return Err(format!("途中にリンクがある: {}", path.display()));
            }
        }
        let mut actual = vec![0u16; 1024];
        // SAFETY: 渡した長さの中にだけ書かれる。
        let length = unsafe {
            GetFinalPathNameByHandleW(handle.0, actual.as_mut_ptr(), actual.len() as u32, 0)
        } as usize;
        let actual = String::from_utf16_lossy(actual.get(..length).unwrap_or_default());
        let wanted = format!(r"\\?\{}", text.trim_end_matches('\\'));
        if actual.to_lowercase() != wanted.to_lowercase() {
            return Err(format!("実際の場所が違う: {}", path.display()));
        }
        handle
    };
    let information = information(&handle, path)?;
    if is_link(&information) || !is_directory(&information) {
        return Err(format!("フォルダでないかリンク: {}", path.display()));
    }
    Ok(handle)
}

/// 開いたフォルダの中の名前。
fn list(directory: &Handle, path: &Path) -> Result<Vec<Vec<u16>>, String> {
    let fail = |code: u32| {
        format!(
            "中を並べられない: {}（Windows error {code}）",
            path.display()
        )
    };
    let reading = open_in(directory, &[], FILE_LIST_DIRECTORY, false).map_err(fail)?;
    let mut names = Vec::new();
    let mut buffer = vec![0u64; 8 * 1024];
    let size = buffer.len() * 8;
    loop {
        // SAFETY: 8 バイトにそろえた、渡した長さの中にだけ書かれる。
        let read = unsafe {
            GetFileInformationByHandleEx(
                reading.0,
                FileFullDirectoryInfo,
                buffer.as_mut_ptr().cast(),
                size as u32,
            )
        };
        if read == 0 {
            // SAFETY: 直前の呼び出しの結果を読むだけ。
            let code = unsafe { GetLastError() };
            return if code == ERROR_NO_MORE_FILES {
                Ok(names)
            } else {
                Err(fail(code))
            };
        }
        let mut offset = 0;
        loop {
            // SAFETY: OS が書いた項目の並びを、項目が示す次の位置と名前の長さだけで読む。
            let (next, name) = unsafe {
                // 項目は 8 バイトにそろえて並ぶ
                let entry = buffer.as_ptr().add(offset / 8).cast::<FILE_FULL_DIR_INFO>();
                let length = (*entry).FileNameLength as usize / 2;
                let first = (&raw const (*entry).FileName).cast::<u16>();
                (
                    (*entry).NextEntryOffset as usize,
                    std::slice::from_raw_parts(first, length).to_vec(),
                )
            };
            if name != [u16::from(b'.')] && name != [u16::from(b'.'); 2] {
                names.push(name);
            }
            if next == 0 {
                break;
            }
            offset += next;
        }
    }
}

/// 親のハンドルを持ったまま待つ、これから開く物。
struct Child {
    parent: Rc<Handle>,
    name: Vec<u16>,
    path: PathBuf,
    parts: Vec<String>,
}

impl Child {
    /// 無くなっていれば `None`。動いている DB が消している途中のファイルは、少しの間だけ断られるので待ってやり直す。
    fn open(&self) -> Result<Option<(Handle, BY_HANDLE_FILE_INFORMATION)>, String> {
        let mut tries = 0;
        loop {
            match open_in(&self.parent, &self.name, LOOK, false) {
                Ok(handle) => {
                    let information = information(&handle, &self.path)?;
                    return Ok(Some((handle, information)));
                }
                Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => return Ok(None),
                Err(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION) if tries < 20 => {
                    tries += 1;
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(code) => {
                    return Err(format!(
                        "開けない: {}（Windows error {code}）",
                        self.path.display()
                    ))
                }
            }
        }
    }
}

fn children(directory: &Rc<Handle>, path: &Path, parts: &[String]) -> Result<Vec<Child>, String> {
    Ok(list(directory, path)?
        .into_iter()
        .map(|name| {
            let text = String::from_utf16_lossy(&name);
            Child {
                parent: Rc::clone(directory),
                path: path.join(&text),
                parts: parts.iter().cloned().chain([text]).collect(),
                name,
            }
        })
        .collect())
}

/// 1 つの物の権限と持ち主をそろえる。書き直したら `true`。
fn close_one(handle: &Handle, path: &Path, kind: Kind, service_sid: &str) -> Result<bool, String> {
    let wanted = wanted_dacl(kind, service_sid);
    let expected = Descriptor::parse(&wanted)?.dacl_text()?;
    let (owner, current) = read_security(handle, path)?;
    let owner_trusted = trusted(&owner, service_sid);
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
    // 替える物だけを、替える権限で開き直す（合っている物しか無い置き場は、読めるだけの呼び手でも通る）
    let access = if owner_trusted {
        WRITE_DAC
    } else {
        WRITE_DAC | WRITE_OWNER
    };
    let writing = open_in(handle, &[], access, false).map_err(|code| {
        format!(
            "権限を替えるために開けない: {}（Windows error {code}）",
            path.display()
        )
    })?;
    // SAFETY: 記述子は自分が持ち、ハンドルは上で替える権限で開いてある。
    if unsafe { SetKernelObjectSecurity(writing.0, information, descriptor.0 .0) } == 0 {
        return Err(error("権限を替えられない", path));
    }
    Ok(true)
}

fn trusted(owner: &str, service_sid: &str) -> bool {
    [ADMINISTRATORS, SYSTEM, service_sid].contains(&owner)
}

fn sorted_entries(entries: &str) -> Vec<&str> {
    let mut entries: Vec<_> = entries.split_inclusive(')').collect();
    entries.sort_unstable();
    entries
}

fn same_root(entries: &str, wanted: &str) -> Result<bool, String> {
    let text = Descriptor::parse(wanted)?.dacl_text()?;
    Ok(dacl_parts(&text)
        .is_some_and(|(_, wanted)| sorted_entries(wanted) == sorted_entries(entries)))
}

/// 根が、閉じた形か。
fn closed_root(sddl: &str, service_sid: &str) -> Result<bool, String> {
    match dacl_parts(sddl) {
        Some((true, entries)) => same_root(entries, &wanted_dacl(Kind::Root, service_sid)),
        _ => Ok(false),
    }
}

/// 組の置き場の根が、今の形か、前の版が作った形か。
fn sets_form(sddl: &str, service_sid: &str, reader: Option<&str>) -> Result<bool, String> {
    if closed_root(sddl, service_sid)? {
        return Ok(true);
    }
    let Some((true, entries)) = dacl_parts(sddl) else {
        return Ok(false);
    };
    let writes = format!("(A;OICI;0x{MODIFY:x};;;{service_sid})");
    if let Some(reader) = reader {
        return same_root(entries, &format!("D:P{writes}(A;OICI;0x1200a9;;;{reader})"));
    }
    let found = sorted_entries(entries);
    Ok(found.len() == 2
        && found.contains(&writes.as_str())
        && found.iter().any(|entry| {
            entry
                .strip_prefix("(A;OICI;0x1200a9;;;")
                .is_some_and(|who| who == "LA)" || who.starts_with("S-1-5-21-"))
        }))
}

/// 移した置き場の中が、全部この製品の置いた物か。替える前に、開いた根から読むだけで見る。
fn check_moved(
    root: &Rc<Handle>,
    path: &Path,
    owned: &dyn Fn(&str) -> bool,
    layout: &dyn Fn(&[String], bool) -> bool,
) -> Result<u64, String> {
    let mut files = 0u64;
    let mut waiting = children(root, path, &[])?;
    while let Some(child) = waiting.pop() {
        let Some((handle, information)) = child.open()? else {
            continue;
        };
        let directory = is_directory(&information);
        let (owner, _) = read_security(&handle, &child.path)?;
        if is_link(&information)
            || (!directory && information.nNumberOfLinks > 1)
            || !owned(&owner)
            || !layout(&child.parts, directory)
        {
            return Err("ほかの物も入っています".into());
        }
        if directory {
            waiting.extend(children(&Rc::new(handle), &child.path, &child.parts)?);
        } else {
            files += 1;
        }
    }
    Ok(files)
}

fn check_root(
    root: &Rc<Handle>,
    path: &Path,
    service_sid: &str,
    place: Place<'_>,
) -> Result<(), String> {
    if matches!(place, Place::State) {
        return Ok(());
    }
    let (owner, sddl) = read_security(root, path)?;
    let people = match place {
        Place::Moved { people, .. } => people,
        _ => &[],
    };
    let owned =
        |owner: &str| trusted(owner, service_sid) || people.iter().any(|known| known == owner);
    if !owned(&owner) {
        return Err("ほかの利用者が持ち主です".into());
    }
    match place {
        Place::State => Ok(()),
        Place::Sets { reader } => {
            if sets_form(&sddl, service_sid, reader)? {
                Ok(())
            } else {
                Err("この製品が作った置き場の権限と違います".into())
            }
        }
        Place::Moved { layout, .. } => {
            // サービスに書きを付けられるのは、フォルダの持ち主か管理者だけ
            let granted = format!("(A;OICI;0x{MODIFY:x};;;{service_sid})");
            if !dacl_parts(&sddl)
                .is_some_and(|(_, entries)| sorted_entries(entries).contains(&granted.as_str()))
            {
                return Err("サーバのサービスに書きの権限が付いていません".into());
            }
            let files = check_moved(root, path, &owned, layout)?;
            // 空のフォルダは、もう閉じた形のときだけこの製品の置き場とみなす
            if files == 0 && !closed_root(&sddl, service_sid)? {
                return Err("中が空で、この製品の置き場か分かりません".into());
            }
            Ok(())
        }
    }
}

/// `root` と、その中の既存のファイルとフォルダを、サービス（MODIFY）・管理者・SYSTEM だけが開ける形にする。
/// ほかの主体が持ち主の物は、持ち主を管理者に替える。リンクの行き先には触らない。サービスが動いていてもよい。
/// 根が閉じていても中まで見るので、途中で止まった跡も次の回でそろう。
/// 管理者に上がっていれば、backup と restore の特権で、項目の無い物も替える。
pub fn close_directory_tree(
    root: &Path,
    service_sid: &str,
    place: Place<'_>,
) -> Result<ClosedTree, String> {
    // 特権が無い呼び手（サーバのサービス）は、自分が持ち主の物だけを替えられる。替えられない物では下で失敗する
    for name in ["SeBackupPrivilege", "SeRestorePrivilege"] {
        let _ = enable_privilege(name);
    }
    let handle = Rc::new(open_root(root, place)?);
    check_root(&handle, root, service_sid, place)?;
    close_from(&handle, root, service_sid, &mut |_| ())
}

/// 別の名前もあるファイル。組は、変わらない原本を前の組と同じ中身のまま別の名前で指すので、名前の全部が根の中に
/// あれば閉じる。根の外にも名前があれば、その場所の権限まで替わるので触らない。
struct Shared {
    first: Child,
    names: u64,
    seen: u64,
}

/// 開いた根から下を閉じる。`listed` は、フォルダを替えて中の名前を読んだ後・中を開く前に呼ぶ（試験の差し込み）。
/// 替えられない物があっても残りは替え、最後に失敗を返す。
fn close_from(
    root: &Rc<Handle>,
    path: &Path,
    service_sid: &str,
    listed: &mut dyn FnMut(&Path),
) -> Result<ClosedTree, String> {
    let mut result = ClosedTree::default();
    let mut failures: Vec<String> = Vec::new();
    let mut shared: HashMap<(u32, u32, u32), Shared> = HashMap::new();
    let mut count = |closed: Result<bool, String>, failures: &mut Vec<String>| match closed {
        Ok(true) => result.changed += 1,
        Ok(false) => result.kept += 1,
        Err(error) => failures.push(error),
    };
    // 根を先に替える。後に回すと、中を替える間に出来る物が前の形を受け継いで残る
    count(
        Ok(close_one(root, path, Kind::Root, service_sid)?),
        &mut failures,
    );
    let (mut linked, mut links) = (0, 0);
    // フォルダを替えた後に中を並べるので、この後に出来る物は初めから新しい形を受け継ぐ
    let mut waiting = children(root, path, &[])?;
    listed(path);
    while let Some(child) = waiting.pop() {
        let (handle, information) = match child.open() {
            Ok(Some(opened)) => opened,
            Ok(None) => continue,
            Err(error) => {
                failures.push(error);
                continue;
            }
        };
        let directory = is_directory(&information);
        let link = is_link(&information);
        if !directory && information.nNumberOfLinks > 1 {
            shared
                .entry(file_id(&information))
                .or_insert(Shared {
                    first: child,
                    names: u64::from(information.nNumberOfLinks),
                    seen: 0,
                })
                .seen += 1;
            continue;
        }
        links += u64::from(link);
        let kind = if directory {
            Kind::Directory
        } else {
            Kind::File
        };
        count(
            close_one(&handle, &child.path, kind, service_sid),
            &mut failures,
        );
        if directory && !link {
            match children(&Rc::new(handle), &child.path, &child.parts) {
                Ok(found) => waiting.extend(found),
                Err(error) => failures.push(error),
            }
            listed(&child.path);
        }
    }
    for (id, file) in shared {
        if file.seen < file.names {
            linked += file.seen;
            continue;
        }
        match file.first.open() {
            Ok(Some((handle, information))) if file_id(&information) == id => count(
                close_one(&handle, &file.first.path, Kind::File, service_sid),
                &mut failures,
            ),
            Ok(_) => {}
            Err(error) => failures.push(error),
        }
    }
    if let Some(first) = failures.first() {
        return Err(format!("{} 個を替えられない。{first}", failures.len()));
    }
    result.linked = linked;
    result.links = links;
    Ok(result)
}

fn file_id(information: &BY_HANDLE_FILE_INFORMATION) -> (u32, u32, u32) {
    (
        information.dwVolumeSerialNumber,
        information.nFileIndexHigh,
        information.nFileIndexLow,
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::read_directory_security;
    use std::fs;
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

        let first = close_directory_tree(&root, SERVICE, Place::State).unwrap();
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
        let second = close_directory_tree(&root, SERVICE, Place::State).unwrap();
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
            assert!(close_directory_tree(&path, SERVICE, Place::State).is_err());
        }
        assert_eq!(read_directory_security(&target).unwrap(), before);
    }

    fn junction(link: &Path, target: &Path) {
        let made = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
    }

    /// 短い名前（8.3）を含まない一時フォルダの場所。
    fn real(path: &Path) -> PathBuf {
        let text = fs::canonicalize(path).unwrap();
        PathBuf::from(text.to_str().unwrap().trim_start_matches(r"\\?\"))
    }

    fn older(path: &Path, reader: &str) {
        icacls(path, &["/setowner", "*S-1-5-32-544"]);
        icacls(
            path,
            &[
                "/inheritance:r",
                "/grant:r",
                &format!("*{SERVICE}:(OI)(CI)M"),
                &format!("*{reader}:(OI)(CI)RX"),
            ],
        );
    }

    #[test]
    fn h627_closes_a_backup_place_only_in_the_form_this_product_made() {
        let folder = temporary("sets");
        let base = real(folder.path());
        let me = me();
        let sets = base.join("keep").join("sets");
        fs::create_dir_all(&sets).unwrap();
        fs::write(sets.join("place.json"), b"x").unwrap();
        let place = Place::Sets { reader: Some(&me) };
        let refused = |path: &Path, place: Place<'_>| {
            let before = read_directory_security(&sets).unwrap();
            assert!(close_directory_tree(path, SERVICE, place).is_err());
            assert_eq!(read_directory_security(&sets).unwrap(), before);
        };
        // 受け継いだだけの権限、別の 1 人の読み、信じる一覧に無い持ち主（LOCAL SERVICE）
        icacls(&sets, &["/setowner", "*S-1-5-32-544"]);
        refused(&sets, place);
        older(&sets, "S-1-1-0");
        refused(&sets, place);
        refused(&sets, Place::Sets { reader: None });
        icacls(&sets, &["/reset"]);
        older(&sets, &me);
        icacls(&sets, &["/setowner", "*S-1-5-19"]);
        refused(&sets, place);
        icacls(&sets, &["/setowner", "*S-1-5-32-544"]);
        // 親がリンクの道から来たら、行き先を閉じない
        junction(&base.join("link"), &base.join("keep"));
        refused(&base.join("link").join("sets"), place);

        close_directory_tree(&sets, SERVICE, place).unwrap();
        assert_closed(&sets, true, "OICI");
        assert_closed(&sets.join("place.json"), false, "ID");

        // 根だけ閉じて止まった跡でも、中まで見る
        icacls(&sets.join("place.json"), &["/grant", &format!("*{me}:R")]);
        let again = close_directory_tree(&sets, SERVICE, place).unwrap();
        assert_eq!(again.changed, 1, "{again:?}");
        assert_closed(&sets.join("place.json"), false, "ID");
    }

    #[test]
    fn h627_closes_a_moved_folder_only_when_it_holds_nothing_else() {
        let folder = temporary("moved");
        let base = real(folder.path());
        let moved = base.join("moved");
        fs::create_dir(&moved).unwrap();
        let layout = |parts: &[String], directory: bool| {
            if directory {
                parts == ["2026"]
            } else {
                parts.len() == 2 && parts[1].ends_with(".jpg")
            }
        };
        let people = [me()];
        let place = Place::Moved {
            people: &people,
            layout: &layout,
        };
        let refused = || {
            let before = read_directory_security(&moved).unwrap();
            assert!(close_directory_tree(&moved, SERVICE, place).is_err());
            assert_eq!(read_directory_security(&moved).unwrap(), before);
        };
        fs::create_dir(moved.join("2026")).unwrap();
        fs::write(moved.join("2026").join("a.jpg"), b"x").unwrap();
        icacls(&moved, &["/setowner", "*S-1-5-32-544", "/T"]);
        // サービスに書きが付いていない（設定の値だけで名指された）フォルダ
        refused();
        icacls(&moved, &["/grant", &format!("*{SERVICE}:(OI)(CI)M")]);
        // ほかの名前・本人の持ち物・リンク・空
        fs::write(moved.join("family.txt"), b"x").unwrap();
        refused();
        fs::remove_file(moved.join("family.txt")).unwrap();
        icacls(
            &moved.join("2026").join("a.jpg"),
            &["/setowner", "*S-1-5-19"],
        );
        refused();
        icacls(
            &moved.join("2026").join("a.jpg"),
            &["/setowner", "*S-1-5-32-544"],
        );
        fs::create_dir(base.join("other")).unwrap();
        junction(&moved.join("2026").join("b.jpg"), &base.join("other"));
        refused();
        fs::remove_dir(moved.join("2026").join("b.jpg")).unwrap();
        fs::rename(moved.join("2026").join("a.jpg"), base.join("a.jpg")).unwrap();
        refused();
        fs::rename(base.join("a.jpg"), moved.join("2026").join("a.jpg")).unwrap();
        close_directory_tree(&moved, SERVICE, place).unwrap();
        assert_closed(&moved, true, "OICI");
        assert_closed(&moved.join("2026").join("a.jpg"), false, "ID");
    }

    #[test]
    fn h627_a_folder_swapped_for_a_link_does_not_lead_outside() {
        let folder = temporary("swap");
        let base = real(folder.path());
        let root = base.join("root");
        let outside = base.join("outside");
        for directory in [root.join("sub").join("deep"), outside.join("deep")] {
            fs::create_dir_all(&directory).unwrap();
            fs::write(directory.join("file"), b"x").unwrap();
            fs::write(directory.parent().unwrap().join("near"), b"x").unwrap();
        }
        let seen = [
            outside.clone(),
            outside.join("near"),
            outside.join("deep"),
            outside.join("deep").join("file"),
        ];
        let read = || {
            seen.each_ref()
                .map(|path| read_directory_security(path).unwrap())
        };
        let before = read();
        let handle = Rc::new(open_root(&root, Place::State).unwrap());
        let mut swapped = 0;
        // 中の名前を読んだ後・中を開く前に、読んだフォルダそのものを外へのリンクに替える
        close_from(&handle, &root, SERVICE, &mut |path| {
            if path == root.join("sub") {
                fs::rename(path, root.join("away")).unwrap();
                junction(path, &outside);
                swapped += 1;
            }
        })
        .unwrap();
        assert_eq!(swapped, 1);
        assert_eq!(read(), before);
        assert_closed(&root.join("away").join("near"), false, "ID");
        assert_closed(&root.join("away").join("deep").join("file"), false, "ID");
    }

    /// サーバは毎週の組で、変わらない原本を前の組と同じ中身のまま別の名前で指す。
    #[test]
    fn h627_files_shared_between_sets_are_closed() {
        let folder = temporary("shared");
        let root = folder.path().join("root");
        for name in ["one", "two"] {
            fs::create_dir_all(root.join(name)).unwrap();
        }
        let first = root.join("one").join("a.jpg");
        let second = root.join("two").join("a.jpg");
        fs::write(&first, b"x").unwrap();
        icacls(&first, &["/grant", &format!("*{}:R", me())]);
        fs::hard_link(&first, &second).unwrap();
        let closed = close_directory_tree(&root, SERVICE, Place::State).unwrap();
        assert_eq!(closed.linked, 0, "{closed:?}");
        assert_closed(&first, false, "ID");
        assert_closed(&second, false, "ID");
        assert_eq!(
            close_directory_tree(&root, SERVICE, Place::State)
                .unwrap()
                .changed,
            0
        );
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
        let first = close_directory_tree(folder.path(), SERVICE, Place::State).unwrap();
        let closing = started.elapsed();
        let started = Instant::now();
        let second = close_directory_tree(folder.path(), SERVICE, Place::State).unwrap();
        println!(
            "記録: 権限の付け直し files={count} first_ms={} again_ms={}",
            closing.as_millis(),
            started.elapsed().as_millis()
        );
        assert_eq!(first.changed as usize, count + count.min(256) + 1);
        assert_eq!(second.changed, 0);
    }
}
