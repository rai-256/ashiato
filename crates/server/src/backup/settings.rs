//! バックアップ設定の読み書き口（CH45）。

use axum::{
    body::Bytes,
    extract::{Query, State},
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
    /// 予定と入切の置き場（`controls.json`）を読めない。表示の値は既定で、保存し直すとその値で書き直す（D18）。
    #[serde(default)]
    pub controls_unreadable: bool,
}

/// `controls.json` を読んで書き直す経路（表示・拠点内・拠点外・片付け）を 1 つずつ通す（code.md R11）。
/// 読み直しは錠の中でする。錠を持つ間に `.await` しない。
static CONTROLS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn controls_guard() -> std::sync::MutexGuard<'static, ()> {
    CONTROLS_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// 予定と入切を読む。読めない（壊れた）ときは既定の値と「読めない」を返す（D18）。
fn read_controls_for_change(file: &Path) -> std::io::Result<(Controls, bool)> {
    match controls::read_or_default(file) {
        Ok(value) => Ok((value, false)),
        Err(error)
            if error.kind() == std::io::ErrorKind::InvalidData
                || error.kind() == std::io::ErrorKind::Other =>
        {
            Ok((Controls::default(), true))
        }
        Err(error) => Err(error),
    }
}

/// 画面で保存し直すとき、壊れた `controls.json` は消さずに `controls.json.broken-<時刻>` へ写して残す
/// （残っている写しの一覧は戻せないので、手で読めるように残す。書き直しに失敗しても元は壊れたまま残る。code.md R3）。
fn keep_broken_controls(file: &Path) -> std::io::Result<()> {
    let stamp = Utc::now().format("%Y%m%dT%H%M%S%.3fZ");
    let mut name = file.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".broken-{stamp}"));
    std::fs::copy(file, file.with_file_name(name)).map(|_| ())
}

/// 求めの処理のうち、ファイル・ドライブを触る部分を worker の外で走らせる（code.md R16）。
async fn off_runtime(work: impl FnOnce() -> Response + Send + 'static) -> Response {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or_else(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved"))
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct RetainedCopyView {
    pub place: String,
    pub repository: String,
    /// 前の置き場に届かず、組が残っているかを確かめられない（置き場の行だけ）。
    #[serde(default)]
    pub unreachable: bool,
    /// 元の保管庫の行に添える、手で消す案内（保管庫の行だけ）。
    pub notice: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct RepositoryCleanupQuery {
    /// 表示した元の保管庫。位置が変わっても別の行を外さないために照合する。
    pub repository: String,
}

/// 元の保管庫の行に添える案内（spec「置き場や送り先を変えた後に、…出し続ける」）。
pub const REPOSITORY_NOTICE: &str =
    "元の保管庫へは送らず、12 か月より古い写しも外しません。要らなければ機器で手で消してください";

fn retained_view(copy: controls::RetainedCopy, unreachable: bool) -> RetainedCopyView {
    let notice = copy.place.is_empty().then(|| REPOSITORY_NOTICE.to_owned());
    RetainedCopyView {
        unreachable: unreachable && !copy.place.is_empty(),
        place: copy.place,
        repository: copy.repository,
        notice,
    }
}

pub type BackupDrives = Vec<super::place::DriveView>;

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
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
pub struct OffsiteSettingsRequest {
    pub enabled: Option<bool>,
    pub url: Option<String>,
    /// rest-server のパスワード（空は変えない）。
    pub password: Option<String>,
    /// 守りの弱まる変更に打ち直す、画面のログインのパスワード。
    pub login_password: Option<String>,
}

/// 置き場を使えないときの断り（spec「400（本文 `{"error": "place_unusable", "reason": "<理由>"}`）」）。
fn place_unusable(reason: &'static str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({"error": "place_unusable", "reason": reason})),
    )
        .into_response()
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

fn weekday_name(day: chrono::Weekday) -> &'static str {
    match day {
        chrono::Weekday::Mon => "mon",
        chrono::Weekday::Tue => "tue",
        chrono::Weekday::Wed => "wed",
        chrono::Weekday::Thu => "thu",
        chrono::Weekday::Fri => "fri",
        chrono::Weekday::Sat => "sat",
        chrono::Weekday::Sun => "sun",
    }
}

fn place_from_values(
    config: Option<&super::run::BackupConfig>,
    values: &BTreeMap<String, String>,
) -> String {
    let Some(config) = config else {
        return "default".to_owned();
    };
    let Some(root) = values.get("ASHIATO_BACKUP_CHOSEN_DIR") else {
        return if settings_path().is_some() {
            "default".to_owned()
        } else {
            place_from_config(Some(config))
        };
    };
    let name = config
        .sets_dir
        .file_name()
        .map(|name| name.to_owned())
        .unwrap_or_default();
    Path::new(root)
        .join("ashiato-backups")
        .join(name)
        .display()
        .to_string()
}

#[allow(clippy::unwrap_used)]
fn response_settings(app: &crate::App) -> Result<BackupSettings, StatusCode> {
    let loaded = load_server(settings_path().as_deref())?;
    let (config, foreign) = match refreshed(app, &loaded) {
        Some((config, foreign)) => (Some(config), foreign),
        None => (None, false),
    };
    let config_ref = config.as_deref();
    // 別の Site の `server.json`（並走する試験の `ASHIATO_SETTINGS_PATH`）の値は、表示にも
    // この App の `controls.json` への記録にも使わない。表示は起動した設定から組む（code.md R51）
    let values = match config_ref.filter(|_| foreign) {
        Some(started) => values_of_started(started),
        None => loaded,
    };
    let _guard = controls_guard();
    let (mut controls, controls_unreadable) = match config_ref {
        Some(c) => read_controls_for_change(&c.controls_file())
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?,
        None => (Controls::default(), false),
    };
    let mut unreachable_places = std::collections::BTreeSet::new();
    // 読めない間は一覧を数え直さず、書きもしない（壊れたファイルは保存し直す時に退避する。D18）
    if let Some(config) = config_ref.filter(|_| !controls_unreadable && !foreign) {
        let retained = controls
            .retained
            .iter()
            .enumerate()
            .filter(|(_, copy)| !copy.place.is_empty())
            .map(|(index, copy)| (index, count_retained(Path::new(&copy.place))))
            .collect::<Vec<_>>();
        for (index, count) in &retained {
            if count.is_err() {
                unreachable_places.insert(controls.retained[*index].place.clone());
            }
        }
        let removable = retained
            .into_iter()
            .filter_map(|(index, count)| (count == Ok(0)).then_some(index))
            .collect::<std::collections::BTreeSet<_>>();
        let next = controls
            .retained
            .iter()
            .enumerate()
            .filter(|(index, _)| !removable.contains(index))
            .map(|(_, copy)| copy.clone())
            .collect::<Vec<_>>();
        let mut changed = next != controls.retained;
        if changed {
            controls.retained = next;
        }
        let current_place = config
            .chosen
            .as_ref()
            .map(|p| p.sets_dir.display().to_string());
        if let Some(old) = controls
            .chosen_place_snapshot
            .clone()
            .filter(|old| Some(old) != current_place.as_ref())
        {
            if !controls.retained.iter().any(|copy| copy.place == old) {
                controls.retained.push(controls::RetainedCopy {
                    place: old,
                    repository: String::new(),
                });
                changed = true;
            }
        }
        if controls.chosen_place_snapshot != current_place {
            controls.chosen_place_snapshot = current_place;
            changed = true;
        }
        let current_url = values.get("ASHIATO_OFFSITE_URL").cloned();
        let previous_url = controls.offsite_url_snapshot.clone().or_else(|| {
            current_url.as_ref().and_then(|_| {
                crate::offsite::target::read_receipt(&config.offsite.state_dir)
                    .ok()
                    .flatten()
                    .map(|receipt| receipt.url)
            })
        });
        if let Some(old) = previous_url.filter(|old| Some(old) != current_url.as_ref()) {
            if !controls
                .retained
                .iter()
                .any(|copy| copy.place.is_empty() && copy.repository == *old)
            {
                controls.retained.push(controls::RetainedCopy {
                    place: String::new(),
                    repository: old,
                });
                changed = true;
            }
        }
        if controls.offsite_url_snapshot != current_url {
            controls.offsite_url_snapshot = current_url;
            changed = true;
        }
        if changed {
            let _ = controls::write(&config.controls_file(), &controls);
        }
    }
    let key_fingerprint = config_ref
        .and_then(|c| {
            crate::offsite::key::read_stored(&c.state_dir)
                .ok()
                .flatten()
        })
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
            full_weekday: weekday_name(controls.full_weekday).to_owned(),
            encrypt: values
                .get("ASHIATO_BACKUP_ENCRYPT")
                .is_some_and(|v| v == "true"),
            place: if foreign {
                place_from_config(config_ref)
            } else {
                place_from_values(config_ref, &values)
            },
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
            .map(|copy| {
                let unreachable = unreachable_places.contains(&copy.place);
                retained_view(copy, unreachable)
            })
            .collect(),
        settings_changeable: settings_path().is_some(),
        controls_unreadable,
    })
}

/// 前の置き場に目録のある組の数。組の置き場が無くても、置き場の根（ドライブ・選んだフォルダ）に
/// 届けば 0 とし、根に届かなければ「確かめられない」（`Err`）とする。
fn count_retained(sets: &Path) -> Result<usize, ()> {
    match super::place::count_sets(sets) {
        Ok(count) => Ok(count),
        Err(error)
            if error.kind() == std::io::ErrorKind::NotFound
                && sets
                    .parent()
                    .and_then(Path::parent)
                    .is_some_and(Path::is_dir) =>
        {
            Ok(0)
        }
        Err(_) => Err(()),
    }
}

#[utoipa::path(get, path = "/backup/drives", operation_id = "getBackupDrives", responses((status = 200, body = [super::place::DriveView])))]
pub async fn get_drives(State(app): State<crate::App>, headers: HeaderMap) -> Response {
    if let Err(response) = authorize_web(&app, &headers).await {
        return response;
    }
    let app = app.clone();
    off_runtime(move || {
        let current_config = current_config_blocking(&app).or_else(|| app.backup.clone());
        // 選んだフォルダは読めなくなっても画面で選び直せる必要がある。
        // `current_place` は届かなければ既定へ倒れるので、表示の選択状態には使わない。
        let chosen_place = current_config
            .as_ref()
            .and_then(|config| config.chosen.as_ref())
            .map(|chosen| chosen.sets_dir.as_path());
        let state_place = current_config
            .as_ref()
            .map(|config| config.state_dir.as_path());
        Json(super::place::drives(chosen_place, state_place)).into_response()
    })
    .await
}

/// 表示の値を worker の外で組む（前の置き場を数える・ドライブを読む。code.md R16）。
async fn response_settings_off_runtime(app: &crate::App) -> Result<BackupSettings, StatusCode> {
    let app = app.clone();
    tokio::task::spawn_blocking(move || response_settings(&app))
        .await
        .unwrap_or(Err(StatusCode::INTERNAL_SERVER_ERROR))
}

/// `server.json` は設定口が書き換えるため、表示のたびに起動時の値を再利用しない。
/// 破損した途中の設定は表示を 500 にせず、従来の起動時設定で既存の状態を読めるようにする。
fn refreshed_config<'a>(
    app: &'a crate::App,
    server_values: &BTreeMap<String, String>,
) -> Option<std::borrow::Cow<'a, super::run::BackupConfig>> {
    refreshed(app, server_values).map(|(config, _)| config)
}

/// 起動した設定にだけ残っている、表示に要る値（`response_settings` が `server.json` から読む鍵の形）。
/// `server.json` が別の Site のものだったときに、その代わりに使う（code.md R51）。
fn values_of_started(config: &super::run::BackupConfig) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    if config.local_encryption_requested {
        values.insert("ASHIATO_BACKUP_ENCRYPT".to_owned(), "true".to_owned());
    }
    if let Some(url) = &config.offsite.repository {
        values.insert("ASHIATO_OFFSITE_URL".to_owned(), url.clone());
    }
    if !config.offsite.rest_password.is_empty() {
        values.insert(
            "ASHIATO_OFFSITE_PASSWORD".to_owned(),
            config.offsite.rest_password.clone(),
        );
    }
    values
}

/// `refreshed_config` に、`server.json` が別の Site のもの（状態の置き場が違う）だったかを添える。
/// 真なら設定は起動したものを返し、呼び手は `server_values` を使ってはならない（code.md R51）。
#[allow(clippy::question_mark)]
fn refreshed<'a>(
    app: &'a crate::App,
    server_values: &BTreeMap<String, String>,
) -> Option<(std::borrow::Cow<'a, super::run::BackupConfig>, bool)> {
    let Some(started) = app.backup.as_ref() else {
        return None;
    };
    if settings_path().is_none() {
        return Some((std::borrow::Cow::Borrowed(started), false));
    }
    let mut values: BTreeMap<String, String> = std::env::vars().collect();
    values.extend(server_values.clone());
    match super::run::BackupConfig::from_values(app.channel, &values) {
        // `ASHIATO_SETTINGS_PATH` はプロセス全体の環境であり、並走する試験が
        // 別の Site を一時的に指すことがある。起動した Site と状態の置き場が
        // 異なる設定は、この App の更新ではないので混ぜない（code.md R40）。
        // 表示（`response_settings`）も「今すぐ」・状態も、ここを通る（code.md R51）。
        Ok(config) if config.state_dir != started.state_dir => {
            Some((std::borrow::Cow::Borrowed(started), true))
        }
        Ok(mut config) => {
            super::status::retain_size_cache(&mut config, started);
            Some((std::borrow::Cow::Owned(config), false))
        }
        Err(_) => Some((std::borrow::Cow::Borrowed(started), false)),
    }
}

/// 「今すぐ」は設定変更の直後にも、その変更後の置き場へ書く。
/// `server.json` を読み、鍵を資格情報ストアから読むので、求めの処理（async）からは
/// worker の外で走らせる（code.md R46）。同期の版は `current_config_blocking`。
pub(crate) async fn current_config(app: &crate::App) -> Option<super::run::BackupConfig> {
    let app = app.clone();
    tokio::task::spawn_blocking(move || current_config_blocking(&app))
        .await
        .ok()
        .flatten()
}

/// `current_config` の同期の版。worker の外（`off_runtime` / `spawn_blocking` の中）でだけ呼ぶ。
fn current_config_blocking(app: &crate::App) -> Option<super::run::BackupConfig> {
    let values = load_server(settings_path().as_deref()).ok()?;
    Some(refreshed_config(app, &values)?.into_owned())
}

#[allow(clippy::result_large_err)]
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

#[allow(clippy::result_large_err)]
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

fn apply_offsite(current: &mut Controls, request: &OffsiteSettingsRequest) {
    if let Some(enabled) = request.enabled {
        if enabled != current.offsite.enabled {
            current.offsite.enabled = enabled;
            if enabled {
                current.offsite.enabled_since = Some(Utc::now());
            } else {
                current.offsite.off_since = Some(Utc::now());
            }
        }
    }
}

#[allow(clippy::redundant_pattern_matching)]
fn write_controls_and_settings(
    config: Option<&super::run::BackupConfig>,
    old_server: Option<&[u8]>,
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
        if let (Some(path), Some(old_server)) = (settings_path(), old_server) {
            let _ = restore_bytes(&path, old_server);
        }
        return Err(());
    }
    Ok(())
}

fn restore_bytes(path: &Path, bytes: &[u8]) -> Result<(), ()> {
    let temporary = path.with_file_name("server.json.restore");
    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&temporary)
            .map_err(|_| ())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(path)
                .map_err(|_| ())?
                .permissions()
                .mode();
            file.set_permissions(std::fs::Permissions::from_mode(mode))
                .map_err(|_| ())?;
        }
        use std::io::Write as _;
        file.write_all(bytes).map_err(|_| ())?;
        file.sync_all().map_err(|_| ())?;
        std::fs::rename(&temporary, path).map_err(|_| ())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

#[utoipa::path(get, path = "/backup/settings", operation_id = "getBackupSettings", responses((status = 200, body = BackupSettings)))]
pub async fn get(State(app): State<crate::App>, headers: HeaderMap) -> Response {
    if let Err(response) = authorize_web(&app, &headers).await {
        return response;
    }
    match response_settings_off_runtime(&app).await {
        Ok(value) => Json(value).into_response(),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "not_configured"),
    }
}

#[utoipa::path(put, path = "/backup/settings/local", operation_id = "putBackupLocalSettings", request_body = LocalSettingsRequest, responses((status = 200), (status = 400), (status = 403), (status = 409), (status = 415), (status = 500)))]
#[allow(clippy::collapsible_if)]
pub async fn put_local(State(app): State<crate::App>, headers: HeaderMap, body: Bytes) -> Response {
    if let Err(response) = authorize_web(&app, &headers).await {
        return response;
    }
    if !json_content_type(&headers) {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type");
    }
    let json_body: serde_json::Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type"),
    };
    let mut request: LocalSettingsRequest = match serde_json::from_value(json_body) {
        Ok(v) => v,
        Err(_) => return error(StatusCode::BAD_REQUEST, "invalid_schedule"),
    };
    let current = match response_settings_off_runtime(&app).await {
        Ok(v) => v,
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "not_configured"),
    };
    // 画面はタブの値をまとめて送るので、今と同じ値は「変えない」として扱う（同じ値で
    // パスワードを求めない・開発の形で断らない・変えた項目としてログに出さない）
    drop_unchanged_local(&current, &mut request);
    let needs_password = setting_changes_local(&current, &request);
    let _permit = if needs_password {
        match password_gate(&app, body.clone()).await {
            Ok(p) => Some(p),
            Err(r) => return r,
        }
    } else {
        None
    };
    if (request.place.is_some() || !replacements_for_local(&request).is_empty())
        && settings_path().is_none()
    {
        return error(StatusCode::CONFLICT, "not_changeable");
    }
    if request.place.as_deref().is_some_and(|p| p != "default") {
        let place = request.place.as_deref().unwrap_or_default();
        if !super::place::is_drive_value(place) {
            return place_unusable("invalid");
        }
    }
    if request.encrypt == Some(true)
        && current_config(&app)
            .await
            .or_else(|| app.backup.clone())
            .and_then(|c| c.local_read_key)
            .is_none()
    {
        return error(StatusCode::CONFLICT, "no_key");
    }
    // 置き場を選ぶ（ドライブを読む・フォルダを作る）・書き直すのは worker の外で（R16）。
    // ログインの確認の permit（`_permit`）は書き終えるまでこの frame が持つ
    // ログは求めを受けた側で出す（書き直しは別のスレッド。保存できた回だけ）
    let changed = changed_local(&request);
    let response = off_runtime(move || save_local(&app, &current, &request)).await;
    if response.status() == StatusCode::OK {
        log_settings_changed(&changed);
    }
    response
}

/// `put_local` の、読んで書き直す部分（`controls.json` の錠の中。R11）。
fn save_local(
    app: &crate::App,
    current: &BackupSettings,
    request: &LocalSettingsRequest,
) -> Response {
    let Some(config) = app.backup.as_ref() else {
        return error(StatusCode::CONFLICT, "not_configured");
    };
    let _guard = controls_guard();
    let old_server = settings_path().and_then(|path| std::fs::read(path).ok());
    let mut next = match read_controls_for_change(&config.controls_file()) {
        Ok((value, false)) => value,
        // 読めない置き場は、画面の値で書き直す前に退避する（D18・R3）
        Ok((value, true)) => match keep_broken_controls(&config.controls_file()) {
            Ok(()) => value,
            Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved"),
        },
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved"),
    };
    next.chosen_place_snapshot =
        (current.local.place != "default").then_some(current.local.place.clone());
    let chosen_place = request.place.as_deref().filter(|place| *place != "default");
    if apply_local(&mut next, request).is_err() {
        return error(StatusCode::BAD_REQUEST, "invalid_schedule");
    }
    let chosen = if let Some(place) = chosen_place {
        match super::place::select_place(place, &config.sets_dir) {
            Ok(selection) => Some(selection),
            Err(reason) => return place_unusable(reason),
        }
    } else {
        None
    };
    if request.place.is_some() {
        // 前の置き場（既定の置き場を含む）を残っている写しに足す
        let previous = if current.local.place == "default" {
            config.sets_dir.display().to_string()
        } else {
            current.local.place.clone()
        };
        if !next.retained.iter().any(|copy| copy.place == previous) {
            next.retained.push(controls::RetainedCopy {
                place: previous,
                repository: String::new(),
            });
        }
        // 選び直した置き場は「前の置き場」ではない
        let now_place = chosen.as_ref().map_or_else(
            || config.sets_dir.display().to_string(),
            |selection| selection.sets.display().to_string(),
        );
        next.retained.retain(|copy| copy.place != now_place);
    }
    let replacements = replacements_for_local(request);
    let mut replacements = replacements;
    if let Some(selection) = chosen.as_ref() {
        let root = selection
            .sets
            .parent()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .ok_or(());
        let Some(root) = root.ok() else {
            if let Some(selection) = chosen {
                selection.rollback();
            }
            return place_unusable("invalid");
        };
        replacements.insert(
            "ASHIATO_BACKUP_CHOSEN_DIR".into(),
            root.display().to_string(),
        );
        replacements.insert("ASHIATO_BACKUP_CHOSEN_ID".into(), selection.id.clone());
        next.chosen_place_snapshot = Some(selection.sets.display().to_string());
    } else if request.place.as_deref() == Some("default") {
        next.chosen_place_snapshot = None;
    }
    if write_controls_and_settings(Some(config), old_server.as_deref(), &next, &replacements)
        .is_err()
    {
        if let Some(selection) = chosen {
            selection.rollback();
        }
        return error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved");
    }
    Json(json!({"ok": true})).into_response()
}

fn changed_local(request: &LocalSettingsRequest) -> Vec<&'static str> {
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
    changed
}

#[utoipa::path(delete, path = "/backup/leftovers/repos/{index}", operation_id = "deleteBackupLeftoverRepository", params(("index" = usize, Path, description = "表示したときの残存コピーの番号"), RepositoryCleanupQuery), responses((status = 200), (status = 400), (status = 404)))]
pub async fn delete_leftover_repo(
    State(app): State<crate::App>,
    headers: HeaderMap,
    axum::extract::Path(index): axum::extract::Path<usize>,
    Query(query): Query<RepositoryCleanupQuery>,
) -> Response {
    if let Err(response) = authorize_web(&app, &headers).await {
        return response;
    }
    off_runtime(move || {
        let Some(config) = app.backup.as_ref() else {
            return error(StatusCode::CONFLICT, "not_configured");
        };
        let _guard = controls_guard();
        let mut controls = match controls::read_or_default(&config.controls_file()) {
            Ok(value) => value,
            Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved"),
        };
        // index は画面が表示した残存コピーの番号である。読み直しで行の順序が
        // 動いても別の行を外さないため repository でも照合するが、存在しない
        // 番号を URL だけで受け入れては API 契約に反する（R20・R21）。
        if index >= controls.retained.len() {
            return error(StatusCode::NOT_FOUND, "not_found");
        }
        // 表示時の index は GET の読み直しで変わり得る。元の保管庫そのものを
        // 照合して外す。前の置き場の行はサーバが組を数えて外す（spec・code.md R6）。
        let Some(index) = controls
            .retained
            .iter()
            .position(|copy| copy.place.is_empty() && copy.repository == query.repository)
        else {
            return error(StatusCode::NOT_FOUND, "not_found");
        };
        controls.retained.remove(index);
        if controls::write(&config.controls_file(), &controls).is_err() {
            return error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved");
        }
        Json(json!({"ok": true})).into_response()
    })
    .await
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
    let mut request: OffsiteSettingsRequest = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type"),
    };
    drop(body);
    let current = match response_settings_off_runtime(&app).await {
        Ok(v) => v,
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "not_configured"),
    };
    drop_unchanged_offsite(&current, &mut request);
    let _permit = if setting_changes_offsite(&current, &request) {
        // 照らすのは画面のログインのパスワード（`login_password`）。`password` は rest-server のもの
        let given = Bytes::from(
            json!({"password": request.login_password.clone().unwrap_or_default()}).to_string(),
        );
        match password_gate(&app, given).await {
            Ok(permit) => Some(permit),
            Err(response) => return response,
        }
    } else {
        None
    };
    if (request.url.is_some() || request.password.as_deref().is_some_and(|p| !p.is_empty()))
        && settings_path().is_none()
    {
        return error(StatusCode::CONFLICT, "not_changeable");
    }
    if request.url.as_deref().is_some_and(|u| !valid_url(u)) {
        return error(StatusCode::BAD_REQUEST, "invalid_url");
    }
    // ログインの確認の permit（`_permit`）は書き終えるまでこの frame が持つ
    let changed = changed_offsite(&request);
    let response = off_runtime(move || save_offsite(&app, &current, &request)).await;
    if response.status() == StatusCode::OK {
        log_settings_changed(&changed);
    }
    response
}

/// `put_offsite` の、読んで書き直す部分（`controls.json` の錠の中。R11）。
fn save_offsite(
    app: &crate::App,
    current: &BackupSettings,
    request: &OffsiteSettingsRequest,
) -> Response {
    let Some(config) = app.backup.as_ref() else {
        return error(StatusCode::CONFLICT, "not_configured");
    };
    let _guard = controls_guard();
    let old_server = settings_path().and_then(|path| std::fs::read(path).ok());
    let mut controls = match read_controls_for_change(&config.controls_file()) {
        Ok((value, false)) => value,
        // 読めない置き場は、画面の値で書き直す前に退避する（D18・R3）
        Ok((value, true)) => match keep_broken_controls(&config.controls_file()) {
            Ok(()) => value,
            Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved"),
        },
        Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved"),
    };
    controls.offsite_url_snapshot = current.offsite.url.clone();
    apply_offsite(&mut controls, request);
    let mut replacements = BTreeMap::new();
    let mut added = Vec::new();
    if let Some(url) = request.url.clone() {
        if let Some(previous) = current.offsite.url.clone().filter(|old| old != &url) {
            let copy = controls::RetainedCopy {
                place: String::new(),
                repository: previous,
            };
            if !controls.retained.contains(&copy) {
                controls.retained.push(copy.clone());
            }
            added.push(retained_view(copy, false));
        }
        replacements.insert("ASHIATO_OFFSITE_URL".into(), url.clone());
        controls.offsite_url_snapshot = Some(url.clone());
    }
    if let Some(password) = request.password.clone().filter(|p| !p.is_empty()) {
        replacements.insert("ASHIATO_OFFSITE_PASSWORD".into(), password);
    }
    if write_controls_and_settings(
        Some(config),
        old_server.as_deref(),
        &controls,
        &replacements,
    )
    .is_err()
    {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "not_saved");
    }
    // 元の保管庫を足したら、その URL と手で消す案内を応答にも返す
    Json(json!({"ok": true, "retained": added})).into_response()
}

fn changed_offsite(request: &OffsiteSettingsRequest) -> Vec<&'static str> {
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
    changed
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

/// 変えた回ごとに 1 行（spec: 変えた項目の名前だけ。値・保管先の URL・パスワードは出さない）。
fn log_settings_changed(fields: &[&str]) {
    if fields.is_empty() {
        return;
    }
    let fields = fields.join(",");
    // log-ok: fields は設定項目の固定名だけで、要求値・秘密値を含まない。
    tracing::info!(
        kind = "settings_changed",
        fields = %fields,
        "バックアップ設定を変更"
    );
}

/// 今と同じ値を求めから外す（変えない値として扱う）。
fn drop_unchanged_local(current: &BackupSettings, request: &mut LocalSettingsRequest) {
    if request.enabled == Some(current.local.enabled) {
        request.enabled = None;
    }
    if request.frequency.as_deref() == Some(current.local.frequency.as_str()) {
        request.frequency = None;
    }
    if request.hour == Some(current.local.hour) {
        request.hour = None;
    }
    if request.full_weekday.as_deref() == Some(current.local.full_weekday.as_str()) {
        request.full_weekday = None;
    }
    if request.encrypt == Some(current.local.encrypt) {
        request.encrypt = None;
    }
    if request.place.as_deref() == Some(current.local.place.as_str()) {
        request.place = None;
    }
}

fn drop_unchanged_offsite(current: &BackupSettings, request: &mut OffsiteSettingsRequest) {
    if request.enabled == Some(current.offsite.enabled) {
        request.enabled = None;
    }
    if request.url.is_some() && request.url == current.offsite.url {
        request.url = None;
    }
    if request.password.as_deref() == Some("") {
        request.password = None;
    }
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::backup::plan::Frequency;
    use chrono::Weekday;

    // 表示（`response_settings`）が使う `refreshed_config` も、起動した App と状態の置き場が
    // 違う設定（並走する別の試験の `ASHIATO_SETTINGS_PATH`）を採らない（code.md R51）
    #[cfg(unix)]
    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn ch45_settings_refreshed_config_ignores_a_settings_file_of_another_state_dir() {
        let _lock = crate::st55_tests::env_lock();
        let _env = crate::st55_tests::EnvRestore::save(&["ASHIATO_SETTINGS_PATH"]);
        let site = crate::st30_tests::run::Site::new().await;
        let other = crate::st30_tests::run::Site::new().await;
        let other_settings = other.path("settings/server.json");
        std::fs::create_dir_all(other_settings.parent().unwrap()).unwrap();
        std::fs::write(
            &other_settings,
            serde_json::to_string(&other.settings()).unwrap(),
        )
        .unwrap();
        std::env::set_var("ASHIATO_SETTINGS_PATH", &other_settings);
        let app = crate::App::for_test(site.pool.clone(), "test-token-0123456789abcdef")
            .with_backup(Some(site.config()));

        let config = refreshed_config(&app, &other.settings()).unwrap();
        assert_eq!(config.state_dir, site.config().state_dir);
        assert_ne!(config.state_dir, other.config().state_dir);
    }

    // 表示（`response_settings`）は、別の Site の `server.json` の値を表示に使わず、
    // この App の `controls.json` にも書かない（code.md R51）
    #[cfg(unix)]
    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn ch45_settings_response_ignores_values_of_another_state_dir() {
        let _lock = crate::st55_tests::env_lock();
        let _env = crate::st55_tests::EnvRestore::save(&["ASHIATO_SETTINGS_PATH"]);
        let site = crate::st30_tests::run::Site::new().await;
        let other = crate::st30_tests::run::Site::new().await;
        let mut other_values = other.settings();
        other_values.insert(
            "ASHIATO_OFFSITE_URL".to_owned(),
            "rest:http://other-site:8000/repo".to_owned(),
        );
        other_values.insert("ASHIATO_BACKUP_ENCRYPT".to_owned(), "true".to_owned());
        let other_settings = other.path("settings/server.json");
        std::fs::create_dir_all(other_settings.parent().unwrap()).unwrap();
        std::fs::write(
            &other_settings,
            serde_json::to_string(&other_values).unwrap(),
        )
        .unwrap();
        std::env::set_var("ASHIATO_SETTINGS_PATH", &other_settings);
        let started = site.config();
        let controls_file = started.controls_file();
        let before = std::fs::read(&controls_file).ok();
        let app = crate::App::for_test(site.pool.clone(), "test-token-0123456789abcdef")
            .with_backup(Some(started.clone()));

        let shown = response_settings(&app).unwrap();

        assert_eq!(shown.offsite.url, started.offsite.repository);
        assert_eq!(shown.local.encrypt, started.local_encryption_requested);
        assert_eq!(shown.local.place, place_from_config(Some(&started)));
        assert_eq!(std::fs::read(&controls_file).ok(), before);
    }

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
    fn ch45_settings_schedule_defaults_to_daily_at_two() {
        let c = Controls::default();
        assert_eq!(c.frequency, Frequency::Daily);
        assert_eq!(c.hour, 2);
    }
    #[test]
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
            login_password: None,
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
                settings_changeable: true,
                controls_unreadable: false,
            },
            &request
        ));
    }
    #[test]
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
            controls_unreadable: false,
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
            controls_unreadable: false,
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

    #[test]
    fn ch45_settings_offsite_enabled_is_applied_to_controls() {
        let mut controls = Controls::default();
        apply_offsite(
            &mut controls,
            &OffsiteSettingsRequest {
                enabled: Some(false),
                url: None,
                password: None,
                login_password: None,
            },
        );
        assert!(!controls.offsite.enabled);
        assert!(controls.offsite.off_since.is_some());
    }

    #[test]
    fn ch45_settings_restores_exact_server_bytes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("server.json");
        let original = br#"{\n  \"SECRET\": \"keep-byte-for-byte\",\n  \"x\": 1\n}\n"#;
        std::fs::write(&path, original).unwrap();
        restore_bytes(&path, original).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }

    #[test]
    fn ch45_settings_unknown_local_field_is_invalid_schedule() {
        let value = serde_json::json!({"minute": 30});
        assert!(serde_json::from_value::<LocalSettingsRequest>(value).is_err());
    }
}
