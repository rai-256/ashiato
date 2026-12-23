//! 拠点外の鍵を Windows の資格情報ストアに読み書きする FFI の境界（ST31 design D4）。
//! `unsafe` を許すのはこのファイルだけ（`tools/check-unsafe-scope.sh` の許す場所）。

#[cfg(not(windows))]
use stand_in::{Credentials, Foundation};
#[cfg(windows)]
use windows_sys::Win32::{Foundation, Security::Credentials};

/// 指定した名前で Windows 資格情報ストアへ保存する安全な境界。
#[allow(unsafe_code)]
pub fn write_generic(target: &str, value: &str) -> Result<(), String> {
    use std::ptr::null_mut;
    use Credentials::{CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC};
    let mut target: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = value.as_bytes();
    let credential = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        Comment: null_mut(),
        LastWritten: Foundation::FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        },
        CredentialBlobSize: bytes.len() as u32,
        CredentialBlob: bytes.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: null_mut(),
        TargetAlias: null_mut(),
        UserName: null_mut(),
    };
    // SAFETY: all pointers refer to live, NUL-terminated or length-delimited buffers for this call.
    let result = unsafe { CredWriteW(&raw const credential, 0) };
    if result == 0 {
        Err(format!("Windows credential write failed: {}", unsafe {
            Foundation::GetLastError()
        }))
    } else {
        Ok(())
    }
}

/// 指定した名前の Windows 資格情報ストアの値を読み出す安全な境界。
#[allow(unsafe_code)]
pub fn read_generic(target: &str) -> Result<Option<String>, String> {
    use std::ptr::null_mut;
    use Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC};
    let mut target: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let mut credential: *mut CREDENTIALW = null_mut();
    // SAFETY: target is a valid NUL-terminated UTF-16 string and credential is an out pointer.
    let result = unsafe {
        CredReadW(
            target.as_mut_ptr(),
            CRED_TYPE_GENERIC,
            0,
            &raw mut credential,
        )
    };
    if result == 0 {
        let error = unsafe { Foundation::GetLastError() };
        if error == Foundation::ERROR_NOT_FOUND {
            return Ok(None);
        }
        return Err(format!("Windows credential read failed: {error}"));
    }
    // SAFETY: a successful CredReadW returns an allocated credential; CredFree releases it once.
    let value = unsafe {
        let blob = (*credential).CredentialBlob;
        let size = (*credential).CredentialBlobSize as usize;
        // 中身の無い項目では null が返りうる。null からは長さ 0 の slice も作れない
        let bytes = if blob.is_null() || size == 0 {
            &[][..]
        } else {
            std::slice::from_raw_parts(blob, size)
        };
        let value = String::from_utf8(bytes.to_vec()).map_err(|_| "credential is not UTF-8");
        CredFree(credential.cast());
        value?
    };
    Ok(Some(value))
}

/// 指定した名前の Windows 資格情報ストアの値を削除する安全な境界。
#[allow(unsafe_code)]
pub fn delete_generic(target: &str) -> Result<(), String> {
    use Credentials::{CredDeleteW, CRED_TYPE_GENERIC};

    let mut target: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: target is a valid NUL-terminated UTF-16 string for this call.
    let result = unsafe { CredDeleteW(target.as_mut_ptr(), CRED_TYPE_GENERIC, 0) };
    if result != 0 {
        return Ok(());
    }

    let error = unsafe { Foundation::GetLastError() };
    if error == Foundation::ERROR_NOT_FOUND {
        Ok(())
    } else {
        Err(format!("Windows credential delete failed: {error}"))
    }
}

/// 拠点外鍵を Windows 資格情報ストアへ保存する安全な境界。
pub fn write_offsite_key(value: &str) -> Result<(), String> {
    write_generic("ashiato/offsite-key", value)
}

/// Windows 資格情報ストアから拠点外鍵を読み出す安全な境界。
pub fn read_offsite_key() -> Result<Option<String>, String> {
    read_generic("ashiato/offsite-key")
}

/// Windows の資格情報マネージャの代わり（`tests/credential_stand_in.rs` だけが使う。製品には入らない）。
/// 上の関数が、正しい名前・値・エラーの扱いで OS の口を呼ぶことを Linux でも見るためのもので、
/// 本物の資格情報マネージャでの読み書きは CI の Windows の job が見る。
#[cfg(not(windows))]
#[allow(
    unsafe_code,
    non_snake_case,
    dead_code,
    clippy::upper_case_acronyms // 名前は windows-sys に揃える
)]
mod stand_in {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    thread_local! {
        static STORE: RefCell<HashMap<Vec<u16>, Vec<u8>>> = RefCell::new(HashMap::new());
        static LAST_ERROR: Cell<u32> = const { Cell::new(0) };
    }

    unsafe fn name(target: *const u16) -> Vec<u16> {
        // SAFETY: the callers pass NUL-terminated names.
        unsafe {
            let mut length = 0;
            while *target.add(length) != 0 {
                length += 1;
            }
            std::slice::from_raw_parts(target, length).to_vec()
        }
    }

    pub mod Foundation {
        pub const ERROR_NOT_FOUND: u32 = 1168;
        pub struct FILETIME {
            pub dwLowDateTime: u32,
            pub dwHighDateTime: u32,
        }
        pub unsafe fn GetLastError() -> u32 {
            super::LAST_ERROR.get()
        }
    }

    pub mod Credentials {
        use super::{name, Foundation, LAST_ERROR, STORE};
        pub const CRED_TYPE_GENERIC: u32 = 1;
        pub const CRED_PERSIST_LOCAL_MACHINE: u32 = 2;
        pub struct CREDENTIALW {
            pub Flags: u32,
            pub Type: u32,
            pub TargetName: *mut u16,
            pub Comment: *mut u16,
            pub LastWritten: Foundation::FILETIME,
            pub CredentialBlobSize: u32,
            pub CredentialBlob: *mut u8,
            pub Persist: u32,
            pub AttributeCount: u32,
            pub Attributes: *mut u8,
            pub TargetAlias: *mut u16,
            pub UserName: *mut u16,
        }

        pub unsafe fn CredWriteW(credential: *const CREDENTIALW, _flags: u32) -> i32 {
            // SAFETY: the caller passes a live credential whose blob has the stated length.
            unsafe {
                let credential = &*credential;
                let blob = std::slice::from_raw_parts(
                    credential.CredentialBlob,
                    credential.CredentialBlobSize as usize,
                );
                STORE.with_borrow_mut(|store| {
                    store.insert(name(credential.TargetName), blob.to_vec())
                });
            }
            1
        }

        pub unsafe fn CredReadW(
            target: *const u16,
            _kind: u32,
            _flags: u32,
            credential: *mut *mut CREDENTIALW,
        ) -> i32 {
            // SAFETY: the caller passes a NUL-terminated name and a valid out pointer.
            unsafe {
                let Some(blob) = STORE.with_borrow(|store| store.get(&name(target)).cloned())
                else {
                    LAST_ERROR.set(Foundation::ERROR_NOT_FOUND);
                    return 0;
                };
                // 中身の無い項目は null で返す（本物が null を返す場合の代わり）
                let (blob, size) = if blob.is_empty() {
                    (std::ptr::null_mut(), 0)
                } else {
                    let blob = Box::leak(blob.into_boxed_slice());
                    (blob.as_mut_ptr(), blob.len() as u32)
                };
                *credential = Box::into_raw(Box::new(CREDENTIALW {
                    Flags: 0,
                    Type: CRED_TYPE_GENERIC,
                    TargetName: std::ptr::null_mut(),
                    Comment: std::ptr::null_mut(),
                    LastWritten: Foundation::FILETIME {
                        dwLowDateTime: 0,
                        dwHighDateTime: 0,
                    },
                    CredentialBlobSize: size,
                    CredentialBlob: blob,
                    Persist: CRED_PERSIST_LOCAL_MACHINE,
                    AttributeCount: 0,
                    Attributes: std::ptr::null_mut(),
                    TargetAlias: std::ptr::null_mut(),
                    UserName: std::ptr::null_mut(),
                }));
            }
            1
        }

        pub unsafe fn CredDeleteW(target: *const u16, _kind: u32, _flags: u32) -> i32 {
            // SAFETY: the caller passes a NUL-terminated name.
            let removed = STORE.with_borrow_mut(|store| store.remove(&unsafe { name(target) }));
            if removed.is_none() {
                LAST_ERROR.set(Foundation::ERROR_NOT_FOUND);
            }
            i32::from(removed.is_some())
        }

        pub unsafe fn CredFree(credential: *const std::ffi::c_void) {
            // SAFETY: only `CredReadW` above hands out these pointers, and each is freed once.
            unsafe {
                let credential = Box::from_raw(credential.cast_mut().cast::<CREDENTIALW>());
                if !credential.CredentialBlob.is_null() {
                    drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
                        credential.CredentialBlob,
                        credential.CredentialBlobSize as usize,
                    )));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{delete_generic, read_generic, write_generic};

    #[test]
    fn st27_cred_generic_round_trip_and_delete() {
        let suffix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock must be after UNIX epoch")
            .as_nanos();
        let target = format!("ashiato-ai/test-{suffix}");

        write_generic(&target, "st27_cred_test_value").expect("credential write succeeds");
        assert_eq!(
            read_generic(&target).expect("credential read succeeds"),
            Some("st27_cred_test_value".to_owned())
        );
        delete_generic(&target).expect("credential delete succeeds");
        assert_eq!(
            read_generic(&target).expect("missing credential is readable"),
            None
        );
        // 無い項目を消すのは成功（tasks 1.1）
        delete_generic(&target).expect("deleting a missing credential succeeds");

        // 中身の無い項目は空の値として読む（外の道具が作りうる）
        write_generic(&target, "").expect("empty credential write succeeds");
        assert_eq!(
            read_generic(&target).expect("empty credential is readable"),
            Some(String::new())
        );
        delete_generic(&target).expect("empty credential delete succeeds");
    }
}
