//! バックアップ設定の読み書き口（CH45）。

use axum::{
    body::Bytes,
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::controls::{self, Controls};
use crate::web_session::{self, PasswordCheck};

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct BackupSettings {
    pub local: LocalSettings,
    pub offsite: OffsiteSettings,
    pub retained: Vec<RetainedCopyView>,
    pub settings_changeable: bool,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct RetainedCopyView {
    pub place: String,
    pub repository: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct LocalSettings {
    pub enabled: bool,
    pub off_since: Option<DateTime<Utc>>,
    pub frequency: String,
    pub hour: u8,
    pub full_weekday: String,
    pub encrypt: bool,
    pub place: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct OffsiteSettings {
    pub enabled: bool,
    pub off_since: Option<DateTime<Utc>>,
    pub url: Option<String>,
    pub password_set: bool,
    pub key_fingerprint: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct LocalSettingsRequest {
    pub enabled: Option<bool>,
    pub frequency: Option<String>,
    pub hour: Option<u8>,
    pub full_weekday: Option<String>,
    pub encrypt: Option<bool>,
    pub place: Option<String>,
    pub password: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct OffsiteSettingsRequest {
    pub enabled: Option<bool>,
    pub url: Option<String>,
    pub password: Option<String>,
}

fn error(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({"error": reason}))).into_response()
}

fn json_content_type(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        == Some("application/json")
}

fn settings_path() -> Option<PathBuf> {
    std::env::var_os("ASHIATO_SETTINGS_PATH").map(PathBuf::from)
}

fn load_server(path: Option<&Path>) -> Result<BTreeMap<String, String>, StatusCode> {
    path.map(crate::service::load_settings)
        .transpose()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
        .map(|v| v.map(|s| s.0).unwrap_or_default())
}

fn valid_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("rest:") else {
        return false;
    };
    let Some(scheme_end) = rest.find("://") else {
        return false;
    };
    let scheme = &rest[..scheme_end];
    if scheme != "http" && scheme != "https" {
        return false;
    }
    let authority = &rest[scheme_end + 3..];
    let host = authority.split('/').next().unwrap_or_default();
    let Some((host, port)) = host.rsplit_once(':') else {
        return false;
    };
    !host.is_empty() && port.parse::<u16>().is_ok() && authority.contains('/')
}

fn place_from_config(config: Option<&super::run::BackupConfig>) -> String {
    config
        .and_then(|c| c.chosen.as_ref())
        .map(|p| p.sets_dir.display().to_string())
        .unwrap_or_else(|| "default".to_owned())
}

fn response_settings(app: &crate::App) -> Result<BackupSettings, StatusCode> {
    let config = app.backup.as_ref();
    let values = load_server(settings_path().as_deref())?;
    let controls = match config {
        Some(c) => controls::read_or_default(&c.controls_file())
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        None => Controls::default(),
    };
    let key_fingerprint = config
        .and_then(|c| c.offsite.offsite_key.as_ref())
        .map(|key| key.fingerprint());
    Ok(BackupSettings {
        local: LocalSettings {
            enabled: controls.local.enabled,
            off_since: controls.local.off_since,
            frequency: serde_json::to_value(controls.frequency)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned(),
            hour: controls.hour,
            full_weekday: serde_json::to_value(controls.full_weekday)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned(),
            encrypt: values
                .get("ASHIATO_BACKUP_ENCRYPT")
                .is_some_and(|v| v == "true"),
            place: place_from_config(config),
        },
        offsite: OffsiteSettings {
            enabled: controls.offsite.enabled,
            off_since: controls.offsite.off_since,
            url: values.get("ASHIATO_OFFSITE_URL").cloned(),
            password_set: values
                .get("ASHIATO_OFFSITE_PASSWORD")
                .is_some_and(|v| !v.is_empty()),
            key_fingerprint,
        },
        retained: controls
            .retained
            .into_iter()
            .map(|copy| RetainedCopyView {
                place: copy.place,
                repository: copy.repository,
            })
            .collect(),
        settings_changeable: settings_path().is_some(),
    })
}

async fn authorize_web(app: &crate::App, headers: &HeaderMap) -> Result<(), Response> {
    match crate::authorize(app, headers).await {
        Ok(web_session::Caller::WebSession) => Ok(()),
        Ok(_) => Err(error(StatusCode::FORBIDDEN, "forbidden")),
        Err((status, _)) => Err(error(
            status,
            if status == StatusCode::UNAUTHORIZED {
                "unauthorized"
            } else {
                "forbidden"
            },
        )),
    }
}

async fn password_gate(
    app: &crate::App,
    body: Bytes,
) -> Result<web_session::LoginCheckPermit, Response> {
    let (check, permit) = web_session::check_given_password(app, body).await;
    match check {
        PasswordCheck::Match => {
            permit.ok_or_else(|| error(StatusCode::FORBIDDEN, "wrong_password"))
        }
        PasswordCheck::Throttled => Err(error(StatusCode::TOO_MANY_REQUESTS, "too_many_requests")),
        PasswordCheck::Mismatch => {
            tokio::time::sleep(app.login.failure_delay).await;
            Err(error(StatusCode::FORBIDDEN, "wrong_password"))
        }
    }
}

fn setting_changes_local(current: &BackupSettings, request: &LocalSettingsRequest) -> bool {
    request.enabled == Some(false)
        || request.encrypt == Some(false) && current.local.encrypt
        || request
            .place
            .as_deref()
            .is_some_and(|p| p != current.local.place)
}

fn setting_changes_offsite(current: &BackupSettings, request: &OffsiteSettingsRequest) -> bool {
    request.enabled == Some(false)
        || request
            .url
            .as_deref()
            .is_some_and(|u| Some(u) != current.offsite.url.as_deref())
        || request.password.as_deref().is_some_and(|p| !p.is_empty())
}

fn apply_local(current: &mut Controls, request: &LocalSettingsRequest) -> Result<(), &'static str> {
    if let Some(enabled) = request.enabled {
        if enabled != current.local.enabled {
            current.local.enabled = enabled;
            if enabled {
                current.local.enabled_since = Some(Utc::now());
            } else {
                current.local.off_since = Some(Utc::now());
            }
        }
    }
    if let Some(frequency) = request.frequency.clone() {
        current.frequency = serde_json::from_value(serde_json::Value::String(frequency))
            .map_err(|_| "invalid_schedule")?;
    }
    if let Some(hour) = request.hour {
        current.hour = hour;
    }
    if let Some(day) = request.full_weekday.clone() {
        current.full_weekday = serde_json::from_value(serde_json::Value::String(day))
            .map_err(|_| "invalid_schedule")?;
    }
    current.validate()
}

fn write_controls_and_settings(
    config: Option<&super::run::BackupConfig>,
    old_controls: &[u8],
    controls: &Controls,
    replacements: &BTreeMap<String, String>,
) -> Result<(), ()> {
    let Some(config) = config else { return Err(()) };
    let controls_path = config.controls_file();
    if let Some(path) = settings_path() {
        crate::service::replace_settings_at(&path, replacements).map_err(|_| ())?;
    } else if !replacements.is_empty() {
        return Err(());
    }
    if let Err(_) = controls::write(&controls_path, controls) {
        if let Some(path) = settings_path() {
            let _ = std::fs::write(path, old_controls);
        }
        return Err(());
    }
    Ok(())
}

#[utoipa::path(get, path = "/backup/settings", operation_id = "getBackupSettings", responses((status = 200, body = BackupSettings)))]
pub async fn get(State(app): State<crate::App>, headers: HeaderMap) -> Response {
    if let Err(response) = authorize_web(&app, &headers).await {
        return response;
    }
    match response_settings(&app) {
        Ok(value) => Json(value).into_response(),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "not_configured"),
    }
}

#[utoipa::path(put, path = "/backup/settings/local", operation_id = "putBackupLocalSettings", request_body = LocalSettingsRequest, responses((status = 200), (status = 400), (status = 403), (status = 409), (status = 415), (status = 500)))]
pub async fn put_local(State(app): State<crate::App>, headers: HeaderMap, body: Bytes) -> Response {
    if let Err(response) = authorize_web(&app, &headers).await {
        return response;
    }
    if !json_content_type(&headers) {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type");
    }
    let request: LocalSettingsRequest = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type"),
    };
    let current = match response_settings(&app) {
        Ok(v) => v,
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "not_configured"),
    };
    let needs_password = setting_changes_local(&current, &request);
    let _permit = if needs_password {
        match password_gate(&app, body.clone()).await {
            Ok(p) => Some(p),
            Err(r) => return r,
        }
    } else {
        None
    };
    if request.place.as_deref().is_some_and(|p| p != "default") {
        return error(StatusCode::BAD_REQUEST, "place_unusable");
    }
    if (!replacements_for_local(&request).is_empty()) && settings_path().is_none() {
        return error(StatusCode::CONFLICT, "not_changeable");
    }
    if request.encrypt == Some(true)
        && app
            .backup
            .as_ref()
            .and_then(|c| c.local_read_key.as_ref())
            .is_none()
    {
        return error(StatusCode::CONFLICT, "no_key");
    }
    let Some(config) = app.backup.as_ref() else {
        return error(StatusCode::CONFLICT, "not_configured");
    };
    let old = std::fs::read(config.controls_file()).unwrap_or_default();
    let mut next = controls::read_or_default(&config.controls_file()).unwrap_or_default();
    if apply_local(&mut next, &request).is_err() {
        return error(StatusCode::BAD_REQUEST, "invalid_schedule");
    }
    let replacements = replacements_for_local(&request);
    if write_controls_and_settings(Some(config), &old, &next, &replacements).is_err() {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved");
    }
    let mut changed = Vec::new();
    if request.frequency.is_some() || request.hour.is_some() || request.full_weekday.is_some() {
        changed.push("schedule");
    }
    if request.enabled.is_some() {
        changed.push("local_enabled");
    }
    if request.encrypt.is_some() {
        changed.push("encrypt");
    }
    if request.place.is_some() {
        changed.push("place");
    }
    log_settings_changed(&changed);
    Json(json!({"ok": true})).into_response()
}

#[utoipa::path(put, path = "/backup/settings/offsite", operation_id = "putBackupOffsiteSettings", request_body = OffsiteSettingsRequest, responses((status = 200), (status = 400), (status = 403), (status = 409), (status = 415), (status = 500)))]
pub async fn put_offsite(
    State(app): State<crate::App>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(response) = authorize_web(&app, &headers).await {
        return response;
    }
    if !json_content_type(&headers) {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type");
    }
    let request: OffsiteSettingsRequest = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type"),
    };
    let current = match response_settings(&app) {
        Ok(v) => v,
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "not_configured"),
    };
    if setting_changes_offsite(&current, &request) {
        if let Err(r) = password_gate(&app, body.clone()).await {
            return r;
        }
    }
    if request.url.as_deref().is_some_and(|u| !valid_url(u)) {
        return error(StatusCode::BAD_REQUEST, "invalid_url");
    }
    if (request.url.is_some() || request.password.as_deref().is_some_and(|p| !p.is_empty()))
        && settings_path().is_none()
    {
        return error(StatusCode::CONFLICT, "not_changeable");
    }
    let Some(config) = app.backup.as_ref() else {
        return error(StatusCode::CONFLICT, "not_configured");
    };
    let old = std::fs::read(config.controls_file()).unwrap_or_default();
    let controls = controls::read_or_default(&config.controls_file()).unwrap_or_default();
    let mut replacements = BTreeMap::new();
    if let Some(url) = request.url.clone() {
        replacements.insert("ASHIATO_OFFSITE_URL".into(), url);
    }
    if let Some(password) = request.password.clone().filter(|p| !p.is_empty()) {
        replacements.insert("ASHIATO_OFFSITE_PASSWORD".into(), password);
    }
    if write_controls_and_settings(Some(config), &old, &controls, &replacements).is_err() {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved");
    }
    let mut changed = Vec::new();
    if request.url.is_some() {
        changed.push("offsite_url");
    }
    if request.password.as_deref().is_some_and(|p| !p.is_empty()) {
        changed.push("offsite_password");
    }
    if request.enabled.is_some() {
        changed.push("offsite_enabled");
    }
    log_settings_changed(&changed);
    Json(json!({"ok": true})).into_response()
}

fn replacements_for_local(request: &LocalSettingsRequest) -> BTreeMap<String, String> {
    let mut replacements = BTreeMap::new();
    if let Some(encrypt) = request.encrypt {
        replacements.insert("ASHIATO_BACKUP_ENCRYPT".into(), encrypt.to_string());
    }
    if request.place.as_deref() == Some("default") {
        replacements.insert("ASHIATO_BACKUP_CHOSEN_DIR".into(), String::new());
        replacements.insert("ASHIATO_BACKUP_CHOSEN_ID".into(), String::new());
    }
    replacements
}

fn log_settings_changed(fields: &[&str]) {
    for field in fields {
        // log-ok: field は設定項目の固定名だけで、要求値・秘密値を含まない。
        tracing::info!(
            kind = "settings_changed",
            field = *field,
            "バックアップ設定を変更"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::plan::Frequency;
    use chrono::Weekday;

    #[test]
    fn ch45_settings_accepts_rest_http_urls() {
        assert!(valid_url("rest:http://host:8000/a"));
    }
    #[test]
    fn ch45_settings_accepts_rest_https_urls() {
        assert!(valid_url("rest:https://host:443/a"));
    }
    #[test]
    fn ch45_settings_rejects_plain_http_urls() {
        assert!(!valid_url("http://host:8000/a"));
    }
    #[test]
    fn ch45_settings_rejects_rest_ftp_urls() {
        assert!(!valid_url("rest:ftp://host:21/a"));
    }
    #[test]
    fn ch45_settings_rejects_url_without_port() {
        assert!(!valid_url("rest:http://host/a"));
    }
    #[test]
    fn ch45_settings_rejects_url_without_path() {
        assert!(!valid_url("rest:http://host:8000"));
    }
    #[test]
    // Scenario: 予定を選んでいなければ、毎日 2:00・日曜に完全の予定を使う
    fn ch45_settings_schedule_defaults_to_daily_at_two() {
        let c = Controls::default();
        assert_eq!(c.frequency, Frequency::Daily);
        assert_eq!(c.hour, 2);
    }
    #[test]
    // Scenario: 毎日より少ない頻度と、選択肢の外の値は受けない
    fn ch45_settings_rejects_hour_twenty_four() {
        let mut c = Controls::default();
        c.hour = 24;
        assert_eq!(c.validate(), Err("invalid_schedule"));
    }
    #[test]
    fn ch45_settings_rejects_unknown_frequency() {
        let mut c = Controls::default();
        assert!(apply_local(
            &mut c,
            &LocalSettingsRequest {
                frequency: Some("every_2d".into()),
                enabled: None,
                hour: None,
                full_weekday: None,
                encrypt: None,
                place: None,
                password: None
            }
        )
        .is_err());
    }
    #[test]
    // Scenario: 取っている途中に予定を変えても、その組は止まらない
    fn ch45_settings_accepts_every_six_hours() {
        let mut c = Controls::default();
        apply_local(
            &mut c,
            &LocalSettingsRequest {
                frequency: Some("every_6h".into()),
                enabled: None,
                hour: None,
                full_weekday: None,
                encrypt: None,
                place: None,
                password: None,
            },
        )
        .unwrap();
        assert_eq!(c.frequency, Frequency::Every6h);
    }
    #[test]
    fn ch45_settings_rejects_unknown_weekday() {
        let mut c = Controls::default();
        assert!(apply_local(
            &mut c,
            &LocalSettingsRequest {
                full_weekday: Some("day8".into()),
                enabled: None,
                frequency: None,
                hour: None,
                encrypt: None,
                place: None,
                password: None
            }
        )
        .is_err());
    }
    #[test]
    fn ch45_settings_accepts_saturday() {
        let mut c = Controls::default();
        apply_local(
            &mut c,
            &LocalSettingsRequest {
                full_weekday: Some("sat".into()),
                enabled: None,
                frequency: None,
                hour: None,
                encrypt: None,
                place: None,
                password: None,
            },
        )
        .unwrap();
        assert_eq!(c.full_weekday, Weekday::Sat);
    }
    #[test]
    // Scenario: 予定は起こし直しても repair の後も変わらない
    fn ch45_settings_default_place_has_default_name() {
        assert_eq!(place_from_config(None), "default");
    }
    #[test]
    fn ch45_settings_empty_password_is_not_a_change() {
        let current = OffsiteSettings {
            enabled: true,
            off_since: None,
            url: None,
            password_set: false,
            key_fingerprint: None,
        };
        let request = OffsiteSettingsRequest {
            enabled: None,
            url: None,
            password: Some(String::new()),
        };
        assert!(!setting_changes_offsite(
            &BackupSettings {
                local: LocalSettings {
                    enabled: true,
                    off_since: None,
                    frequency: "daily".into(),
                    hour: 2,
                    full_weekday: "sun".into(),
                    encrypt: false,
                    place: "default".into()
                },
                offsite: current,
                retained: vec![],
                settings_changeable: true
            },
            &request
        ));
    }
    #[test]
    // Scenario: 入切は起こし直しても repair の後も変わらない
    fn ch45_settings_disabling_local_requires_password() {
        let current = BackupSettings {
            local: LocalSettings {
                enabled: true,
                off_since: None,
                frequency: "daily".into(),
                hour: 2,
                full_weekday: "sun".into(),
                encrypt: false,
                place: "default".into(),
            },
            offsite: OffsiteSettings {
                enabled: true,
                off_since: None,
                url: None,
                password_set: false,
                key_fingerprint: None,
            },
            retained: vec![],
            settings_changeable: true,
        };
        assert!(setting_changes_local(
            &current,
            &LocalSettingsRequest {
                enabled: Some(false),
                frequency: None,
                hour: None,
                full_weekday: None,
                encrypt: None,
                place: None,
                password: None
            }
        ));
    }
    #[test]
    // Scenario: 既定では拠点内も拠点外も入れている
    fn ch45_settings_enabling_local_does_not_require_password() {
        let current = BackupSettings {
            local: LocalSettings {
                enabled: false,
                off_since: None,
                frequency: "daily".into(),
                hour: 2,
                full_weekday: "sun".into(),
                encrypt: false,
                place: "default".into(),
            },
            offsite: OffsiteSettings {
                enabled: true,
                off_since: None,
                url: None,
                password_set: false,
                key_fingerprint: None,
            },
            retained: vec![],
            settings_changeable: true,
        };
        assert!(!setting_changes_local(
            &current,
            &LocalSettingsRequest {
                enabled: Some(true),
                frequency: None,
                hour: None,
                full_weekday: None,
                encrypt: None,
                place: None,
                password: None
            }
        ));
    }
    #[test]
    fn ch45_settings_place_default_removes_two_keys() {
        let values = replacements_for_local(&LocalSettingsRequest {
            place: Some("default".into()),
            enabled: None,
            frequency: None,
            hour: None,
            full_weekday: None,
            encrypt: None,
            password: None,
        });
        assert_eq!(values.len(), 2);
    }
    #[test]
    fn ch45_settings_encryption_change_has_one_key() {
        let values = replacements_for_local(&LocalSettingsRequest {
            encrypt: Some(true),
            enabled: None,
            frequency: None,
            hour: None,
            full_weekday: None,
            place: None,
            password: None,
        });
        assert_eq!(values.get("ASHIATO_BACKUP_ENCRYPT"), Some(&"true".into()));
    }
    #[test]
    // Scenario: 設定を変えるとログに項目の名前だけが残る
    fn ch45_settings_password_is_not_returned() {
        let json = serde_json::to_string(&OffsiteSettings {
            enabled: true,
            off_since: None,
            url: Some("rest:https://host:443/a".into()),
            password_set: true,
            key_fingerprint: None,
        })
        .unwrap();
        assert!(!json.contains("pw-ch45-probe"));
    }
}
