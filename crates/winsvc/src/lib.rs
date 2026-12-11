#![cfg(windows)]
#![deny(unsafe_op_in_unsafe_fn)]
//! Windows サービス入口だけを隔離する crate。サーバ本体の lint 境界を越えない。

use std::ffi::OsString;
use std::sync::{Arc, OnceLock};
use windows_service::service::{ServiceAccess, ServiceControl};
use windows_service::service::{
    ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_dispatcher;
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

windows_service::define_windows_service!(ffi_service_main, service_main);
static RUN: OnceLock<fn() -> u32> = OnceLock::new();
static STOP: OnceLock<fn()> = OnceLock::new();
static SERVICE_NAME: OnceLock<&'static str> = OnceLock::new();

fn service_main(_arguments: Vec<OsString>) {
    let status_for_handler: Arc<OnceLock<service_control_handler::ServiceStatusHandle>> =
        Arc::new(OnceLock::new());
    let status_for_callback = Arc::clone(&status_for_handler);
    let Ok(status_handle) = service_control_handler::register(
        SERVICE_NAME.get().copied().unwrap_or("ashiato-server"),
        move |control| match control {
            // OS の終わり・再起動（Windows Update など）でも止める処理を通す。PRESHUTDOWN を受けると、
            // SCM は OS を止める前に知らせて待つ（書き出しを止めて書きかけを片付ける時間を取る。review R53）
            ServiceControl::Stop | ServiceControl::Preshutdown | ServiceControl::Shutdown => {
                if let Some(status_handle) = status_for_callback.get() {
                    let _ = status_handle.set_service_status(ServiceStatus {
                        service_type: ServiceType::OWN_PROCESS,
                        current_state: ServiceState::StopPending,
                        controls_accepted: ServiceControlAccept::empty(),
                        exit_code: ServiceExitCode::Win32(0),
                        checkpoint: 1,
                        wait_hint: std::time::Duration::from_secs(120),
                        process_id: None,
                    });
                }
                if let Some(stop) = STOP.get() {
                    stop();
                }
                ServiceControlHandlerResult::NoError
            }
            // 問い合わせには誤りでなく「受けた」を返す（いまの状態は SCM が持っている）
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        },
    ) else {
        return;
    };
    let _ = status_for_handler.set(status_handle);
    let _ = status_handle.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: ServiceState::StartPending,
        controls_accepted: ServiceControlAccept::empty(),
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 1,
        wait_hint: std::time::Duration::from_secs(120),
        process_id: None,
    });
    let _ = status_handle.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: ServiceState::Running,
        controls_accepted: accepted_controls(),
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: std::time::Duration::default(),
        process_id: None,
    });
    let exit_code = RUN.get().map_or(0, |run| run());
    let _ = status_handle.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: ServiceState::Stopped,
        controls_accepted: ServiceControlAccept::empty(),
        exit_code: ServiceExitCode::Win32(exit_code),
        checkpoint: 0,
        wait_hint: std::time::Duration::default(),
        process_id: None,
    });
}

/// 動いている間に受ける制御。止める・OS の終わりの前・OS の終わり（review R53）。
pub fn accepted_controls() -> ServiceControlAccept {
    ServiceControlAccept::STOP | ServiceControlAccept::PRESHUTDOWN | ServiceControlAccept::SHUTDOWN
}

/// Windows のサービス制御マネージャから入口を起こす。
pub fn dispatch(run: fn() -> u32, stop: fn()) -> windows_service::Result<()> {
    dispatch_named("ashiato-server", run, stop)
}

/// 指定した Windows サービス名で入口を起こす。
pub fn dispatch_named(
    name: &'static str,
    run: fn() -> u32,
    stop: fn(),
) -> windows_service::Result<()> {
    let _ = SERVICE_NAME.set(name);
    let _ = RUN.set(run);
    let _ = STOP.set(stop);
    service_dispatcher::start(name, ffi_service_main)
}

/// DB のサービスの状態を読み、停止なら開始できるハンドルを返す（D35）。
pub fn query_db_service_state(service_name: &str) -> Result<u32, String> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .map_err(|error| error.to_string())?;
    let service = manager
        .open_service(
            service_name,
            ServiceAccess::QUERY_STATUS | ServiceAccess::START,
        )
        .map_err(|error| error.to_string())?;
    service
        .query_status()
        .map(|status| status.current_state as u32)
        .map_err(|error| error.to_string())
}

pub fn start_db_service(service_name: &str) -> Result<(), String> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .map_err(|error| error.to_string())?;
    let service = manager
        .open_service(
            service_name,
            ServiceAccess::QUERY_STATUS | ServiceAccess::START,
        )
        .map_err(|error| error.to_string())?;
    service
        .start::<&std::ffi::OsStr>(&[])
        .map_err(|error| error.to_string())
}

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
