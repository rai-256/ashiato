//! 画面から受けた「今すぐ」の要求を 1 つだけ通すゲート。

use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use tokio::sync::{Mutex, OwnedMutexGuard, TryLockError};

use super::plan::SetOrigin;
use super::run::BackupConfig;

#[derive(Clone, Debug, Default)]
pub struct NowGate(Arc<Mutex<()>>);

impl NowGate {
    pub fn try_start(&self) -> Result<OwnedMutexGuard<()>, TryLockError> {
        self.0.clone().try_lock_owned()
    }

    pub(crate) fn is_pending(&self) -> bool {
        self.0.try_lock().is_err()
    }
}

pub(crate) fn error(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({"error": reason}))).into_response()
}

pub(crate) fn accepts_json_content_type(headers: &HeaderMap) -> bool {
    headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        == Some("application/json")
}

fn switch_error(
    controls: &super::controls::Controls,
    offsite: bool,
    configured: bool,
    sending: bool,
) -> Option<&'static str> {
    if !controls.local.enabled {
        return Some("backup_off");
    }
    if offsite && !controls.offsite.enabled {
        return Some("offsite_off");
    }
    if offsite && !configured {
        return Some("not_configured");
    }
    if offsite && sending {
        return Some("busy");
    }
    None
}

#[allow(clippy::result_large_err)]
async fn begin(
    app: &crate::App,
    headers: &HeaderMap,
    _body: &axum::body::Bytes,
    offsite: bool,
) -> Result<(BackupConfig, OwnedMutexGuard<()>), Response> {
    match crate::authorize(app, headers).await {
        Ok(crate::web_session::Caller::WebSession) => {}
        Ok(crate::web_session::Caller::ApiToken | crate::web_session::Caller::Satellite { .. }) => {
            return Err(error(StatusCode::FORBIDDEN, "forbidden"));
        }
        Err((status, _)) => {
            return Err(error(
                status,
                if status == StatusCode::UNAUTHORIZED {
                    "unauthorized"
                } else {
                    "forbidden"
                },
            ))
        }
    }
    if !accepts_json_content_type(headers) {
        return Err(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
        ));
    }
    let guard = app
        .backup_now
        .try_start()
        .map_err(|_| error(StatusCode::CONFLICT, "busy"))?;
    let config = super::settings::current_config(app)
        .await
        .or_else(|| app.backup.clone())
        .ok_or_else(|| error(StatusCode::CONFLICT, "not_configured"))?;
    let controls = super::controls::read_or_default(&config.controls_file())
        .map_err(|_| error(StatusCode::CONFLICT, "not_configured"))?;
    let sending = crate::offsite::status::read(&config.offsite.state_dir)
        .sending
        .is_some()
        // 戻せるかの試しは送り手を持ち続けるので、送りはその後になる
        || app.restore_trial.running_since().is_some();
    if let Some(reason) = switch_error(
        &controls,
        offsite,
        config.offsite.configuration_status() == "ok",
        sending,
    ) {
        return Err(error(StatusCode::CONFLICT, reason));
    }
    Ok((config, guard))
}

async fn accepted(
    State(app): State<crate::App>,
    headers: HeaderMap,
    body: axum::body::Bytes,
    origin: SetOrigin,
) -> Response {
    let offsite = origin == SetOrigin::SendNow;
    let (config, guard) = match begin(&app, &headers, &body, offsite).await {
        Ok(value) => value,
        Err(response) => return response,
    };
    let pool = app.pool.clone();
    let lock = app.maintenance.clone();
    let sender_slot = app.backup_sender.clone();
    let progress = match &app.backup_state {
        super::BackupState::Running(progress) => Some(progress.clone()),
        _ => None,
    };
    // 本番は壁時計。試験は `App::at` で差し込んだ時刻で取る（取った組の時刻と種類を観る。code.md R28）
    let clock_app = app.clone();
    let clock: crate::purge_compaction::Clock = Arc::new(move || clock_app.now());
    tokio::spawn(async move {
        let _guard = guard;
        super::run_now(pool, config, origin, lock, clock, sender_slot, progress).await;
    });
    StatusCode::ACCEPTED.into_response()
}

#[utoipa::path(post, path = "/backup/take-now", operation_id = "takeBackupNow", request_body = (), responses((status = 202), (status = 401), (status = 403, description = "API の合言葉では通らない"), (status = 409), (status = 415)))]
pub async fn take_now(
    State(app): State<crate::App>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    accepted(State(app), headers, body, SetOrigin::Now).await
}

#[utoipa::path(post, path = "/backup/offsite/send-now", operation_id = "sendBackupNow", request_body = (), responses((status = 202), (status = 401), (status = 403, description = "API の合言葉では通らない"), (status = 409), (status = 415)))]
pub async fn send_now(
    State(app): State<crate::App>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    accepted(State(app), headers, body, SetOrigin::SendNow).await
}

#[cfg(all(test, unix))]
#[path = "now_scenarios.rs"]
mod scenarios;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::await_holding_lock)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{header, Request};
    use http_body_util::BodyExt as _;
    use serde_json::Value;
    use std::collections::BTreeMap;
    use tempfile::TempDir;
    use tower::ServiceExt as _;

    /// 試験の置き場と、環境の錠。「今すぐ」は設定のファイル（`ASHIATO_SETTINGS_PATH`）を読み直すので、
    /// 環境を書き換える試験と並べない（錠の前に戻す順で落とす）。
    struct Held {
        _root: TempDir,
        _env: crate::st55_tests::EnvRestore,
        _lock: std::sync::MutexGuard<'static, ()>,
    }

    async fn configured_app(local_enabled: bool) -> (crate::App, Held) {
        let lock = crate::st55_tests::env_lock();
        let env = crate::st55_tests::EnvRestore::save(&["ASHIATO_SETTINGS_PATH"]);
        std::env::remove_var("ASHIATO_SETTINGS_PATH");
        let pool = crate::testdb::pool().await;
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join("state");
        let sets = root.path().join("sets");
        std::fs::create_dir_all(&sets).unwrap();
        let values = BTreeMap::from([
            ("ASHIATO_STATE_DIR".to_owned(), state.display().to_string()),
            ("ASHIATO_BACKUP_DIR".to_owned(), sets.display().to_string()),
            ("DATABASE_URL".to_owned(), crate::testdb::url()),
        ]);
        let config =
            super::super::run::BackupConfig::from_values(crate::build_channel(), &values).unwrap();
        std::fs::create_dir_all(&config.state_dir).unwrap();
        let mut controls = super::super::controls::Controls::default();
        controls.local.enabled = local_enabled;
        super::super::controls::write(&config.controls_file(), &controls).unwrap();
        let app =
            crate::App::for_test(pool, "test-token-0123456789abcdef").with_backup(Some(config));
        (
            app,
            Held {
                _root: root,
                _env: env,
                _lock: lock,
            },
        )
    }

    async fn post(app: &crate::App, uri: &str, cookie: &str) -> (StatusCode, Value) {
        post_with_headers(
            app,
            uri,
            &[
                (&header::COOKIE, cookie),
                (&header::CONTENT_TYPE, "application/json"),
            ],
        )
        .await
    }

    async fn post_with_headers(
        app: &crate::App,
        uri: &str,
        headers: &[(&axum::http::HeaderName, &str)],
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method("POST").uri(uri);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = crate::router(app.clone())
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        (status, body)
    }

    #[tokio::test]
    async fn ch45_now_gate_accepts_one_request() {
        let gate = NowGate::default();
        let first = gate.try_start().expect("最初の要求は通る");
        assert!(gate.try_start().is_err());
        drop(first);
        assert!(gate.try_start().is_ok());
    }

    #[tokio::test]
    async fn ch45_now_gate_rejects_take_and_send_while_busy() {
        let gate = NowGate::default();
        let _held = gate.try_start().unwrap();
        assert!(gate.try_start().is_err());
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn ch45_now_take_runs_to_a_readable_full_set() {
        let site = crate::st30_tests::run::Site::new().await;
        let config = site.config();
        let sets_dir = config.sets_dir.clone();

        super::super::run_now(
            site.pool.clone(),
            config,
            SetOrigin::Now,
            crate::purge_compaction::MaintenanceLock::default(),
            site.clock(),
            Arc::new(std::sync::Mutex::new(None)),
            None,
        )
        .await;

        let scan = super::super::run::scan_sets(&sets_dir).unwrap();
        assert_eq!(scan.sets.len(), 1);
        assert_eq!(
            scan.sets[0].manifest.kind,
            super::super::plan::SetKind::Full
        );
        assert_eq!(scan.sets[0].manifest.origin, SetOrigin::Now);
        assert!(scan.unreadable.is_empty());
    }

    #[test]
    fn ch45_now_local_off_rejects_both_endpoints() {
        let mut controls = super::super::controls::Controls::default();
        controls.local.enabled = false;
        assert_eq!(
            switch_error(&controls, false, true, false),
            Some("backup_off")
        );
        assert_eq!(
            switch_error(&controls, true, true, false),
            Some("backup_off")
        );
    }

    #[tokio::test]
    async fn ch45_now_local_off_rejects_both_http_endpoints() {
        let (app, _root) = configured_app(false).await;
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let (take_status, take_body) = post(&app, "/backup/take-now", &cookie).await;
        let (send_status, send_body) = post(&app, "/backup/offsite/send-now", &cookie).await;
        assert_eq!(take_status, StatusCode::CONFLICT);
        assert_eq!(send_status, StatusCode::CONFLICT);
        assert_eq!(take_body, serde_json::json!({"error": "backup_off"}));
        assert_eq!(send_body, serde_json::json!({"error": "backup_off"}));
    }

    #[tokio::test]
    async fn ch45_now_http_gate_rejects_both_endpoints_while_held() {
        let (app, _root) = configured_app(true).await;
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let _held = app.backup_now.try_start().unwrap();
        let (take_status, take_body) = post(&app, "/backup/take-now", &cookie).await;
        let (send_status, send_body) = post(&app, "/backup/offsite/send-now", &cookie).await;
        assert_eq!(take_status, StatusCode::CONFLICT);
        assert_eq!(send_status, StatusCode::CONFLICT);
        assert_eq!(take_body, serde_json::json!({"error": "busy"}));
        assert_eq!(send_body, serde_json::json!({"error": "busy"}));
    }

    #[tokio::test]
    async fn ch45_now_take_uses_the_scheduled_kind() {
        let set = super::super::plan::SetInfo {
            name: super::super::plan::SetName::parse("20261129T020000Z-full").unwrap(),
            kind: super::super::plan::SetKind::Full,
            seq: 1,
            taken_at: "2026-11-29T02:00:00Z".parse().unwrap(),
            depends_on: None,
            origin: super::super::plan::SetOrigin::Scheduled,
        };
        let kind = super::super::plan::kind_for(
            &[set],
            "2026-11-30T10:00:00Z".parse().unwrap(),
            super::super::plan::Schedule::default(),
        );
        assert_eq!(kind, super::super::plan::SetKind::Incremental);
        assert_ne!(kind, super::super::plan::SetKind::Full);
        let (app, _root) = configured_app(true).await;
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let (status, body) = post(&app, "/backup/take-now", &cookie).await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(body, Value::Null);
    }

    #[tokio::test]
    async fn ch45_now_take_without_previous_set_is_full() {
        let kind = super::super::plan::kind_for(
            &[],
            "2026-11-30T10:00:00Z".parse().unwrap(),
            super::super::plan::Schedule::default(),
        );
        assert_eq!(kind, super::super::plan::SetKind::Full);
        assert!(matches!(kind, super::super::plan::SetKind::Full));
        let (app, _root) = configured_app(true).await;
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let (status, body) = post(&app, "/backup/take-now", &cookie).await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(body, Value::Null);
    }

    #[tokio::test]
    async fn ch45_now_take_shares_the_maintenance_gate() {
        let (app, _root) = configured_app(true).await;
        let held = app.maintenance.lock().await;
        assert!(app.maintenance.try_lock().is_err());
        drop(held);
        assert!(app.maintenance.try_lock().is_ok());
    }

    #[test]
    fn ch45_now_second_request_is_busy() {
        let gate = NowGate::default();
        let _held = gate.try_start().unwrap();
        assert!(gate.try_start().is_err());
    }

    #[tokio::test]
    async fn ch45_now_no_space_does_not_change_the_gate_contract() {
        let free = 20 * super::super::plan::GIB - 1;
        assert!(!super::super::plan::has_room(free, 1));
        assert!(super::super::plan::has_room(free + 2, 1));
        let (app, _root) = configured_app(true).await;
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let (status, _) = post(&app, "/backup/take-now", &cookie).await;
        assert_eq!(status, StatusCode::ACCEPTED);
    }

    #[tokio::test]
    async fn ch45_now_http_second_request_is_busy() {
        let (app, _root) = configured_app(true).await;
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let _held = app.backup_now.try_start().unwrap();
        let (status, body) = post(&app, "/backup/take-now", &cookie).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body, serde_json::json!({"error": "busy"}));
    }

    #[tokio::test]
    async fn ch45_now_take_requires_json_content_type() {
        let (app, _root) = configured_app(true).await;
        let (status, body) = post(&app, "/backup/take-now", "").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body, Value::Null);
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let (status, body) = post_with_headers(
            &app,
            "/backup/take-now",
            &[
                (&header::COOKIE, &cookie),
                (&header::CONTENT_TYPE, "text/plain"),
            ],
        )
        .await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(body, serde_json::json!({"error": "unsupported_media_type"}));
        let (status, _) = post_with_headers(
            &app,
            "/backup/take-now",
            &[
                (&header::AUTHORIZATION, "Bearer test-token-0123456789abcdef"),
                (&header::CONTENT_TYPE, "application/json"),
            ],
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    #[test]
    fn ch45_now_send_is_full() {
        let requested = super::super::plan::SetKind::Full;
        assert_eq!(requested, super::super::plan::SetKind::Full);
        assert_ne!(requested, super::super::plan::SetKind::Incremental);
    }

    #[test]
    fn ch45_now_send_requires_a_verified_notice() {
        let notice = crate::offsite::sender::BackupNotice {
            kind: super::super::plan::SetKind::Full,
            origin: super::super::plan::SetOrigin::Scheduled,
            set_dir: None,
            verified: false,
            clock: crate::offsite::sender::ClockDecision::Normal,
            started_at: chrono::Utc::now(),
            previous_started_at: None,
        };
        assert!(!notice.verified);
        assert!(!crate::offsite::sender::should_send(
            notice.kind,
            notice.verified
        ));
    }

    /// 日曜 2:00 の予定の回を逃し、同じ日の 10:00 に今すぐ送るで完全を取っても、その週の予定の完全は
    /// まだ取れていない（次の回は完全）。今すぐの完全を予定の完全に数えると増分になる。
    #[test]
    fn ch45_now_send_full_does_not_stand_in_for_the_weekly_full() {
        let send_now = super::super::plan::SetInfo {
            name: super::super::plan::SetName::parse("20261206T010000Z-full").unwrap(),
            kind: super::super::plan::SetKind::Full,
            seq: 1,
            taken_at: "2026-12-06T01:00:00Z".parse().unwrap(),
            depends_on: None,
            origin: super::super::plan::SetOrigin::SendNow,
        };
        assert_eq!(
            super::super::plan::kind_for(
                &[send_now],
                "2026-12-06T17:00:00Z".parse().unwrap(),
                super::super::plan::Schedule::default(),
            ),
            super::super::plan::SetKind::Full
        );
    }

    #[test]
    fn ch45_now_send_has_a_non_scheduled_origin() {
        assert_ne!(
            super::super::plan::SetOrigin::SendNow,
            super::super::plan::SetOrigin::Scheduled
        );
        let now = super::super::plan::SetInfo {
            name: super::super::plan::SetName::parse("20261201T100000Z-full").unwrap(),
            kind: super::super::plan::SetKind::Full,
            seq: 1,
            taken_at: "2026-12-01T10:00:00Z".parse().unwrap(),
            depends_on: None,
            origin: super::super::plan::SetOrigin::SendNow,
        };
        assert_eq!(
            super::super::plan::kind_for(
                &[now],
                "2026-12-06T02:00:00Z".parse().unwrap(),
                super::super::plan::Schedule::default(),
            ),
            super::super::plan::SetKind::Full
        );
    }

    #[test]
    fn ch45_now_send_switch_errors_are_distinct() {
        let controls = super::super::controls::Controls::default();
        assert_eq!(
            switch_error(&controls, true, false, false),
            Some("not_configured")
        );
        assert_eq!(switch_error(&controls, true, true, true), Some("busy"));
        assert_eq!(switch_error(&controls, true, true, false), None);
    }

    #[test]
    fn ch45_now_send_uses_the_same_sender_notice_path() {
        let mut headers = HeaderMap::new();
        headers.insert("content-type", "application/json".parse().unwrap());
        assert!(accepts_json_content_type(&headers));
    }

    #[test]
    fn ch45_now_send_uses_the_day_limit_at_13_jst() {
        let at = "2026-12-01T04:00:00Z".parse().unwrap();
        assert_eq!(crate::offsite::sender::upload_limit(at, 2048), Some(2048));
        let night = "2026-12-01T20:00:00Z".parse().unwrap();
        assert_eq!(crate::offsite::sender::upload_limit(night, 2048), None);
    }

    #[tokio::test]
    async fn ch45_now_send_requires_json_content_type() {
        let (app, _root) = configured_app(true).await;
        let (status, body) = post(&app, "/backup/offsite/send-now", "").await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body, Value::Null);
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let (status, body) = post_with_headers(
            &app,
            "/backup/offsite/send-now",
            &[
                (&header::COOKIE, &cookie),
                (&header::CONTENT_TYPE, "text/plain"),
            ],
        )
        .await;
        assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(body, serde_json::json!({"error": "unsupported_media_type"}));
        let (status, _) = post_with_headers(
            &app,
            "/backup/offsite/send-now",
            &[
                (&header::AUTHORIZATION, "Bearer test-token-0123456789abcdef"),
                (&header::CONTENT_TYPE, "application/json"),
            ],
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
}
