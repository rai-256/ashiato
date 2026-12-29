#![allow(unsafe_code)]

use std::ffi::OsStr;
use std::iter;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{GetLastError, LocalFree, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, ConvertSidToStringSidW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION,
    SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    DACL_SECURITY_INFORMATION, OBJECT_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateDirectoryW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
};

#[derive(Debug, Clone)]
pub struct DriveInfo {
    pub name: String,
    pub filesystem: String,
    pub kind: String,
}

pub(crate) fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(iter::once(0)).collect()
}

pub(crate) fn wide_str(value: &str) -> Vec<u16> {
    wide(OsStr::new(value))
}

pub(crate) struct LocalAlloc(pub(crate) *mut core::ffi::c_void);

impl Drop for LocalAlloc {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { LocalFree(self.0) };
        }
    }
}

fn error() -> String {
    format!("Windows error {}", unsafe { GetLastError() })
}

/// GetLogicalDrives/GetVolumeInformationW/GetDriveTypeW の結果を返す。
pub fn logical_drives() -> Vec<DriveInfo> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|bit| mask & (1 << bit) != 0)
        .map(|bit| {
            let letter = char::from(b'A' + bit as u8);
            let root = format!(r"{letter}:\");
            let root_w = wide_str(&root);
            let mut filesystem = [0u16; 32];
            let ok = unsafe {
                GetVolumeInformationW(
                    root_w.as_ptr(),
                    core::ptr::null_mut(),
                    0,
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    filesystem.as_mut_ptr(),
                    filesystem.len() as u32,
                )
            } != 0;
            let filesystem = if ok {
                String::from_utf16_lossy(
                    &filesystem[..filesystem
                        .iter()
                        .position(|c| *c == 0)
                        .unwrap_or(filesystem.len())],
                )
            } else {
                String::new()
            };
            let drive_type = unsafe { GetDriveTypeW(root_w.as_ptr()) };
            let kind = match drive_type {
                4 => "network",
                2 => "external",
                _ => "fixed",
            };
            DriveInfo {
                name: format!("{letter}:"),
                filesystem,
                kind: kind.to_owned(),
            }
        })
        .collect()
}

/// CreateDirectoryW の SECURITY_ATTRIBUTES に明示的な DACL を渡して、親から継がずに作る。
pub fn create_secure_directory_tree(path: &Path, sddl: &str) -> Result<(), String> {
    let mut current = PathBuf::new();
    for component in path.components() {
        current.push(component);
        if current.exists() {
            continue;
        }
        let path_w = wide(current.as_os_str());
        let sddl_w = wide_str(sddl);
        let mut descriptor: PSECURITY_DESCRIPTOR = core::ptr::null_mut();
        let mut descriptor_len = 0;
        let converted = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl_w.as_ptr(),
                SDDL_REVISION,
                &raw mut descriptor,
                &raw mut descriptor_len,
            )
        };
        if converted == 0 {
            return Err(error());
        }
        let descriptor = LocalAlloc(descriptor.cast());
        let attributes = windows_sys::Win32::Security::SECURITY_ATTRIBUTES {
            nLength: core::mem::size_of::<windows_sys::Win32::Security::SECURITY_ATTRIBUTES>()
                as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: 0,
        };
        let created = unsafe { CreateDirectoryW(path_w.as_ptr(), &raw const attributes) };
        if created == 0 && unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
            return Err(error());
        }
    }
    Ok(())
}

/// DACL と所有者を SDDL で読み返す。呼び出し側で順序に依らず比較する。
pub fn read_directory_security(path: &Path) -> Result<(String, String), String> {
    let path_w = wide(path.as_os_str());
    let mut owner = core::ptr::null_mut();
    let mut dacl = core::ptr::null_mut();
    let mut descriptor = core::ptr::null_mut();
    let info: OBJECT_SECURITY_INFORMATION = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    let status = unsafe {
        GetNamedSecurityInfoW(
            path_w.as_ptr(),
            SE_FILE_OBJECT,
            info,
            &raw mut owner,
            core::ptr::null_mut(),
            &raw mut dacl,
            core::ptr::null_mut(),
            &raw mut descriptor,
        )
    };
    if status != 0 {
        return Err(format!("Windows error {status}"));
    }
    let descriptor = LocalAlloc(descriptor.cast());
    let mut text = core::ptr::null_mut();
    let mut len = 0;
    let converted = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor.0,
            SDDL_REVISION,
            info,
            &raw mut text,
            &raw mut len,
        )
    };
    if converted == 0 {
        return Err(error());
    }
    let text = LocalAlloc(text.cast());
    let value = unsafe { std::slice::from_raw_parts(text.0.cast::<u16>(), len as usize) };
    let sddl = String::from_utf16_lossy(value)
        .trim_end_matches('\0')
        .to_owned();
    let owner = if owner.is_null() {
        String::new()
    } else {
        let mut sid_text = core::ptr::null_mut();
        if unsafe { ConvertSidToStringSidW(owner, &raw mut sid_text) } == 0 {
            return Err(error());
        }
        let sid_text = LocalAlloc(sid_text.cast());
        let mut length = 0;
        while unsafe { *sid_text.0.cast::<u16>().add(length) } != 0 {
            length += 1;
        }
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(sid_text.0.cast(), length) })
    };
    Ok((sddl, owner))
}
