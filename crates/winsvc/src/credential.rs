//! 拠点外の鍵を Windows の資格情報ストアに読み書きする FFI の境界（ST31 design D4）。
//! `unsafe` を許すのはこのファイルだけ（`tools/check-unsafe-scope.sh` の許す場所）。

/// 指定した名前で Windows 資格情報ストアへ保存する安全な境界。
#[allow(unsafe_code)]
pub fn write_generic(target: &str, value: &str) -> Result<(), String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::Credentials::{
        CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };
    let mut target: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = value.as_bytes();
    let credential = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        Comment: null_mut(),
        LastWritten: windows_sys::Win32::Foundation::FILETIME {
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
            windows_sys::Win32::Foundation::GetLastError()
        }))
    } else {
        Ok(())
    }
}

/// 指定した名前の Windows 資格情報ストアの値を読み出す安全な境界。
#[allow(unsafe_code)]
pub fn read_generic(target: &str) -> Result<Option<String>, String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::Credentials::{
        CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC,
    };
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
        let error = unsafe { windows_sys::Win32::Foundation::GetLastError() };
        if error == windows_sys::Win32::Foundation::ERROR_NOT_FOUND {
            return Ok(None);
        }
        return Err(format!("Windows credential read failed: {error}"));
    }
    // SAFETY: a successful CredReadW returns an allocated credential; CredFree releases it once.
    let value = unsafe {
        let bytes = std::slice::from_raw_parts(
            (*credential).CredentialBlob,
            (*credential).CredentialBlobSize as usize,
        );
        let value = String::from_utf8(bytes.to_vec()).map_err(|_| "credential is not UTF-8");
        CredFree(credential.cast());
        value?
    };
    Ok(Some(value))
}

/// 指定した名前の Windows 資格情報ストアの値を削除する安全な境界。
#[allow(unsafe_code)]
pub fn delete_generic(target: &str) -> Result<(), String> {
    use windows_sys::Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC};

    let mut target: Vec<u16> = target.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: target is a valid NUL-terminated UTF-16 string for this call.
    let result = unsafe { CredDeleteW(target.as_mut_ptr(), CRED_TYPE_GENERIC, 0) };
    if result != 0 {
        return Ok(());
    }

    let error = unsafe { windows_sys::Win32::Foundation::GetLastError() };
    if error == windows_sys::Win32::Foundation::ERROR_NOT_FOUND {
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

#[cfg(all(test, windows))]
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
    }
}
