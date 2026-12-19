//! 拠点外の鍵を Windows の資格情報ストアに読み書きする FFI の境界（ST31 design D4）。
//! `unsafe` を許すのはこのファイルだけ（`tools/check-unsafe-scope.sh` の許す場所）。

/// 拠点外鍵を Windows 資格情報ストアへ保存する安全な境界。
#[allow(unsafe_code)]
pub fn write_offsite_key(value: &str) -> Result<(), String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::Credentials::{
        CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };
    let mut target: Vec<u16> = "ashiato/offsite-key"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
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

/// Windows 資格情報ストアから拠点外鍵を読み出す安全な境界。
#[allow(unsafe_code)]
pub fn read_offsite_key() -> Result<Option<String>, String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::Credentials::{
        CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC,
    };
    let mut target: Vec<u16> = "ashiato/offsite-key"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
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
