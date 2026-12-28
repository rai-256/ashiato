#![allow(unsafe_code)]
//! 中身が入るフォルダを、サービスと管理者だけが開ける形に閉じる（issue #627）。
//!
//! フォルダの権限だけを替えても、中の既存のファイルは前の権限のまま残り、場所が分かれば開ける。持ち主も権限を
//! 書き換えられる。そこで中の物を 1 つずつ見て、権限と持ち主を今の形にそろえる。上から順に替えるので、途中で
//! 止まっても開く向きの形は通らず、もう一度走らせれば残りだけを替える。もう合っている物には書かない。

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
use windows_sys::Wdk::Storage::FileSystem::{
    FileHardLinkInformation, NtCreateFile, NtQueryInformationFile, FILE_LINKS_INFORMATION,
    FILE_LINK_ENTRY_INFORMATION, FILE_OPEN, FILE_OPEN_FOR_BACKUP_INTENT, FILE_OPEN_REPARSE_POINT,
    FILE_SYNCHRONOUS_IO_NONALERT,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, RtlNtStatusToDosError, ERROR_ACCESS_DENIED,
    ERROR_FILENAME_EXCED_RANGE, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, ERROR_PATH_NOT_FOUND,
    ERROR_SHARING_VIOLATION, HANDLE, INVALID_HANDLE_VALUE, LUID, OBJ_CASE_INSENSITIVE,
    STATUS_BUFFER_OVERFLOW, UNICODE_STRING,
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

/// 閉じるフォルダの種類。状態の置き場の外は、渡された場所だけを根拠にせず、フォルダそのものがこの製品の置き場の
/// 形をしているときだけ閉じる。
#[derive(Clone, Copy)]
#[allow(missing_debug_implementations)] // 判定の関数を持つ
pub enum Place<'a> {
    /// 状態の置き場の中（ほかの利用者は書けない）。
    State,
    /// バックアップの組の置き場。持ち主が管理者・SYSTEM・サービスで、受け継がず、サービスの書きが付き、ほかの項目が
    /// 管理者・SYSTEM と、個別のアカウントの読みと実行だけのときに閉じる（前の版が作った形と、エクスプローラーの
    /// 「続行」が開いた利用者の読みを足した形を含む）。広い群の項目や、ほかの書きの権限があれば閉じない。
    Sets,
    /// 設定で移した置き場。サービスに書きの権限が付けてあり、中が全部 `layout` のとおりの名前（根からの名前の並び・
    /// フォルダか）で、持ち主が管理者・SYSTEM・サービスか `people`（手で移した本人）で、ファイルが 1 つ以上ある
    /// ときだけ閉じる。
    Moved {
        people: &'a [String],
        layout: &'a dyn Fn(&[String], bool) -> bool,
    },
}

impl ClosedTree {
    fn count(&mut self, changed: bool) {
        if changed {
            self.changed += 1;
        } else {
            self.kept += 1;
        }
    }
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

/// 動いている DB が消している途中のファイルは、少しの間だけ断られる。待ってやり直す回数は、1 本の木で合わせて数える
/// （1 つずつ数えると、替える権限の無い置き場で待ち続ける）。
struct Waits(u32);

impl Waits {
    fn again(&mut self) -> bool {
        if self.0 == 0 {
            return false;
        }
        self.0 -= 1;
        std::thread::sleep(Duration::from_millis(100));
        true
    }
}

const WAITS: u32 = 50;

impl Child {
    /// 無くなっていれば `None`。
    fn open(
        &self,
        waits: &mut Waits,
    ) -> Result<Option<(Handle, BY_HANDLE_FILE_INFORMATION)>, String> {
        loop {
            match open_in(&self.parent, &self.name, LOOK, false) {
                Ok(handle) => {
                    let information = information(&handle, &self.path)?;
                    return Ok(Some((handle, information)));
                }
                Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => return Ok(None),
                Err(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION) if waits.again() => {}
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

/// 組の置き場の根が、この製品が作った形か（`Place::Sets`）。サービス・管理者・SYSTEM のほかは、個別のアカウントの
/// 読みと実行だけを許す。
fn sets_form(sddl: &str, service_sid: &str) -> bool {
    let Some((true, entries)) = dacl_parts(sddl) else {
        return false;
    };
    let writes = format!("(A;OICI;0x{MODIFY:x};;;{service_sid})");
    let entries = sorted_entries(entries);
    entries.contains(&writes.as_str())
        && entries.iter().all(|entry| {
            let fields: Vec<_> = entry.trim_matches(['(', ')']).split(';').collect();
            matches!(fields[..], ["A", _, mask, "", "", who]
                if who == service_sid
                    || matches!(who, "BA" | "SY")
                    || own_account(who) && only_reads(mask))
        })
}

/// 読みと実行（`0x1200a9`）に収まる権限か。知らない書き方は収まらないとみなす。
fn only_reads(mask: &str) -> bool {
    const READ_AND_EXECUTE: u32 = 0x0012_00A9;
    matches!(mask, "FR" | "FX")
        || mask
            .strip_prefix("0x")
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .is_some_and(|mask| mask & !READ_AND_EXECUTE == 0)
}

/// この PC・ドメイン・Microsoft Entra（`S-1-12-1-`）のアカウントか（`LA` は組み込みの管理者。決まったアカウントと群の番号は 1000 より小さい）。
/// 番号からは利用者と手で作った群を見分けられず、消えたアカウントは名前も引けない。どちらでも読みだけなので受ける。
fn own_account(who: &str) -> bool {
    who == "LA"
        || who.starts_with("S-1-12-1-")
        || who.starts_with("S-1-5-21-")
            && who
                .rsplit('-')
                .next()
                .and_then(|last| last.parse::<u32>().ok())
                .is_some_and(|last| last >= 1000)
}

/// 移した置き場の中が、全部この製品の置いた物か。替える前に、開いた根から読むだけで見る。
fn check_moved(
    root: &Rc<Handle>,
    path: &Path,
    owned: &dyn Fn(&str) -> bool,
    layout: &dyn Fn(&[String], bool) -> bool,
) -> Result<u64, String> {
    let mut files = 0u64;
    let mut waits = Waits(WAITS);
    let mut waiting = children(root, path, &[])?;
    while let Some(child) = waiting.pop() {
        let Some((handle, information)) = child.open(&mut waits)? else {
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
        Place::Sets => {
            if sets_form(&sddl, service_sid) {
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

/// 開いたファイルの名前が全部、閉じたフォルダ（`directories`）の中にあるか。名前は開いた物から引く（数えた名前の数で
/// 決めると、数える間に名前が替わったときに外れる）。引けなければ、外にもあるとみなす。
fn named_only_inside(handle: &Handle, directories: &HashSet<u64>) -> bool {
    let mut buffer = vec![0u64; 512];
    loop {
        let size = buffer.len() * 8;
        let mut status_block = IO_STATUS_BLOCK::default();
        // SAFETY: 8 バイトにそろえた、渡した長さの中にだけ書かれる。
        let status = unsafe {
            NtQueryInformationFile(
                handle.0,
                &raw mut status_block,
                buffer.as_mut_ptr().cast(),
                size as u32,
                FileHardLinkInformation,
            )
        };
        if status == STATUS_BUFFER_OVERFLOW && size < 1 << 20 {
            buffer.resize(buffer.len() * 4, 0);
            continue;
        }
        if status < 0 {
            return false;
        }
        // SAFETY: OS が書いた頭。長さは上で足りている。
        let count = unsafe { (*buffer.as_ptr().cast::<FILE_LINKS_INFORMATION>()).EntriesReturned };
        let mut offset = core::mem::offset_of!(FILE_LINKS_INFORMATION, Entry);
        for _ in 0..count {
            // SAFETY: OS が書いた項目の並びを、項目が示す次の位置だけで読む。項目は 8 バイトにそろえて並ぶ。
            let entry = unsafe {
                &*buffer
                    .as_ptr()
                    .add(offset / 8)
                    .cast::<FILE_LINK_ENTRY_INFORMATION>()
            };
            if !directories.contains(&(entry.ParentFileId as u64)) {
                return false;
            }
            offset += entry.NextEntryOffset as usize;
        }
        return count > 0;
    }
}

/// 1 つの子を見た結果。
enum Seen {
    Gone,
    /// 別の名前もあるファイル。中のフォルダを全部見た後で決める。
    Shared(u64),
    Closed {
        changed: bool,
        link: bool,
        /// フォルダなら、その番号と中の物。
        inside: Option<(u64, Vec<Child>)>,
    },
}

/// 動いている DB が途中で消した物は、開き直して無いことを見てから飛ばす。
fn close_child(child: &Child, service_sid: &str, waits: &mut Waits) -> Result<Seen, String> {
    loop {
        let Some((handle, information)) = child.open(waits)? else {
            return Ok(Seen::Gone);
        };
        let directory = is_directory(&information);
        let link = is_link(&information);
        if !directory && information.nNumberOfLinks > 1 {
            return Ok(Seen::Shared(file_id(&information)));
        }
        let kind = if directory {
            Kind::Directory
        } else {
            Kind::File
        };
        let closed = close_one(&handle, &child.path, kind, service_sid).and_then(|changed| {
            let inside = if directory && !link {
                let found = children(&Rc::new(handle), &child.path, &child.parts)?;
                Some((file_id(&information), found))
            } else {
                None
            };
            Ok(Seen::Closed {
                changed,
                link,
                inside,
            })
        });
        match closed {
            Err(_) if waits.again() => {}
            closed => return closed,
        }
    }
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
    let mut waits = Waits(WAITS);
    // 根を先に替える。後に回すと、中を替える間に出来る物が前の形を受け継いで残る
    result.count(close_one(root, path, Kind::Root, service_sid)?);
    // 組は、変わらない原本を前の組と同じ中身のまま別の名前で指すので、名前の全部が中にあれば閉じる
    let mut directories = HashSet::from([file_id(&information(root, path)?)]);
    let mut shared: HashMap<u64, Vec<Child>> = HashMap::new();
    // フォルダを替えた後に中を並べるので、この後に出来る物は初めから新しい形を受け継ぐ
    let mut waiting = children(root, path, &[])?;
    listed(path);
    while let Some(child) = waiting.pop() {
        match close_child(&child, service_sid, &mut waits) {
            Ok(Seen::Gone) => {}
            Ok(Seen::Shared(id)) => {
                shared.entry(id).or_default().push(child);
            }
            Ok(Seen::Closed {
                changed,
                link,
                inside,
            }) => {
                result.count(changed);
                result.links += u64::from(link);
                if let Some((id, found)) = inside {
                    directories.insert(id);
                    waiting.extend(found);
                    listed(&child.path);
                }
            }
            Err(error) => failures.push(error),
        }
    }
    for names in shared.into_values() {
        // 動いているサーバが古い組を消すと、名前の一部が無くなる。残った名前で開く
        for child in names {
            match child.open(&mut waits) {
                Ok(None) => continue,
                Ok(Some((handle, _))) if named_only_inside(&handle, &directories) => {
                    match close_one(&handle, &child.path, Kind::File, service_sid) {
                        Ok(changed) => result.count(changed),
                        Err(error) => failures.push(error),
                    }
                }
                Ok(Some(_)) => result.linked += 1,
                Err(error) => failures.push(error),
            }
            break;
        }
    }
    if let Some(first) = failures.first() {
        return Err(format!("{} 個を替えられない。{first}", failures.len()));
    }
    Ok(result)
}

/// 同じドライブの中での、ファイルとフォルダの番号。
fn file_id(information: &BY_HANDLE_FILE_INFORMATION) -> u64 {
    u64::from(information.nFileIndexHigh) << 32 | u64::from(information.nFileIndexLow)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "tree_tests.rs"]
mod tests;
