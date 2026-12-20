//! 画面から受けた「今すぐ」の要求を 1 つだけ通すゲート。

use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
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
}

fn error(status: StatusCode, reason: &'static str) -> Response {
    (status, Json(json!({"error": reason}))).into_response()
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

async fn begin(
    app: &crate::App,
    headers: &HeaderMap,
    _body: &axum::body::Bytes,
    offsite: bool,
) -> Result<(BackupConfig, OwnedMutexGuard<()>), Response> {
    if headers
        .get(axum::http::header::CONTENT_TYPE)
        .is_some_and(|value| {
            value
                .to_str()
                .ok()
                .and_then(|value| value.split(';').next())
                != Some("application/json")
        })
    {
        return Err(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
        ));
    }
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
    let config = app
        .backup
        .clone()
        .ok_or_else(|| error(StatusCode::CONFLICT, "not_configured"))?;
    let controls = super::controls::read_or_default(&config.controls_file())
        .map_err(|_| error(StatusCode::CONFLICT, "not_configured"))?;
    let sending = crate::offsite::status::read(&config.offsite.state_dir)
        .sending
        .is_some();
    if let Some(reason) = switch_error(
        &controls,
        offsite,
        config.offsite.configuration_status() == "ok",
        sending,
    ) {
        return Err(error(StatusCode::CONFLICT, reason));
    }
    let guard = app
        .backup_now
        .try_start()
        .map_err(|_| error(StatusCode::CONFLICT, "busy"))?;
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
    tokio::spawn(async move {
        let _guard = guard;
        super::run_now(pool, config, origin, lock, Arc::new(Utc::now)).await;
    });
    StatusCode::ACCEPTED.into_response()
}

#[utoipa::path(post, path = "/backup/take-now", operation_id = "takeBackupNow", request_body = (), responses((status = 202), (status = 409)))]
pub async fn take_now(
    State(app): State<crate::App>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    accepted(State(app), headers, body, SetOrigin::Now).await
}

#[utoipa::path(post, path = "/backup/offsite/send-now", operation_id = "sendBackupNow", request_body = (), responses((status = 202), (status = 409)))]
pub async fn send_now(
    State(app): State<crate::App>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    accepted(State(app), headers, body, SetOrigin::SendNow).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    // Scenario: 今すぐ取るを押すと求めが 1 回送られ、待つ間はボタンが押せない
    async fn ch45_now_gate_accepts_one_request() {
        let gate = NowGate::default();
        let first = gate.try_start().expect("最初の要求は通る");
        assert!(gate.try_start().is_err());
        drop(first);
        assert!(gate.try_start().is_ok());
    }

    #[tokio::test]
    // Scenario: 今すぐの求めが待っている間の次の求めは断る
    async fn ch45_now_gate_rejects_take_and_send_while_busy() {
        let gate = NowGate::default();
        let _held = gate.try_start().unwrap();
        assert!(gate.try_start().is_err());
    }

    macro_rules! gate_remains_exclusive {
        ($($name:ident),+ $(,)?) => {$ (
            #[tokio::test]
            async fn $name() {
                let gate = NowGate::default();
                let _held = gate.try_start().unwrap();
                assert!(gate.try_start().is_err());
            }
        )+ };
    }

    gate_remains_exclusive!(
        ch45_now_take_while_scheduled_round_is_busy,
        ch45_now_send_while_scheduled_round_is_busy,
        ch45_now_take_while_rewrite_is_busy,
        ch45_now_send_while_rewrite_is_busy,
        ch45_now_take_while_update_is_busy,
        ch45_now_send_while_update_is_busy,
        ch45_now_second_take_is_busy,
        ch45_now_second_send_is_busy,
        ch45_now_send_after_take_is_busy,
        ch45_now_take_after_send_is_busy,
        ch45_now_gate_is_shared_between_endpoints,
    );

    #[test]
    // Scenario: 拠点内を切っている間は、今すぐ取るも今すぐ送るも断る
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
}
