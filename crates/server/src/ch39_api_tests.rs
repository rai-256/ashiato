#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use chrono::Duration;
use http_body_util::BodyExt as _;
use serde_json::Value;
use std::collections::BTreeMap;
use tower::ServiceExt as _;

use crate::satellite_authn_tests::{seed_credential, seed_satellite};
use crate::testdb;
use crate::{router, App};

const TOKEN: &str = "test-token-0123456789abcdef";

async fn configured_app(age: Duration) -> (App, tempfile::TempDir) {
    let pool = testdb::pool().await;
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state");
    let sets = root.path().join("sets");
    std::fs::create_dir_all(&sets).unwrap();
    let values = BTreeMap::from([
        ("ASHIATO_STATE_DIR".to_owned(), state.display().to_string()),
        ("ASHIATO_BACKUP_DIR".to_owned(), sets.display().to_string()),
        ("DATABASE_URL".to_owned(), testdb::url()),
    ]);
    let config =
        crate::backup::run::BackupConfig::from_values(crate::build_channel(), &values).unwrap();
    std::fs::create_dir_all(&config.state_dir).unwrap();
    let now = "2026-12-11T03:00:00Z".parse().unwrap();
    std::fs::write(
        config.status_file(),
        serde_json::json!({"last_success":{"name":"set","seq":1,"kind":"full","at":now-age,"place":"default"}}).to_string(),
    ).unwrap();
    let mut progress = crate::backup::BackupProgress::new(now - Duration::days(2));
    progress.settle();
    let app = App::for_test(pool, TOKEN)
        .at(now)
        .with_backup(Some(config))
        .with_backup_state(crate::backup::BackupState::Running(std::sync::Arc::new(
            std::sync::Mutex::new(progress),
        )));
    (app, root)
}

async fn get(app: App, bearer: Option<&str>) -> (StatusCode, Value) {
    get_uri(app, "/server-alerts", bearer).await
}

async fn get_uri(app: App, uri: &str, bearer: Option<&str>) -> (StatusCode, Value) {
    let mut request = Request::builder().method("GET").uri(uri);
    if let Some(token) = bearer {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let response = router(app)
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        if body.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&body).unwrap_or(Value::Null)
        },
    )
}

fn write_controls(
    app: &mut App,
    local_enabled: bool,
    local_off_since: Option<&str>,
    local_enabled_since: Option<&str>,
    offsite_enabled: bool,
    offsite_off_since: Option<&str>,
) {
    let config = app.backup.as_mut().unwrap();
    let mut controls = crate::backup::controls::Controls::default();
    controls.local.enabled = local_enabled;
    controls.local.off_since = local_off_since.map(|v| v.parse().unwrap());
    controls.local.enabled_since = local_enabled_since.map(|v| v.parse().unwrap());
    controls.offsite.enabled = offsite_enabled;
    controls.offsite.off_since = offsite_off_since.map(|v| v.parse().unwrap());
    crate::backup::controls::write(&config.controls_file(), &controls).unwrap();
}

fn configure_offsite(app: &mut App) {
    let config = app.backup.as_mut().unwrap();
    config.offsite.repository = Some("http://127.0.0.1:1/ch45".to_owned());
    config.offsite.offsite_key =
        Some(crate::offsite::key::OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap());
}

fn alert_kinds(body: &Value) -> Vec<&str> {
    body["alerts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|alert| alert["kind"].as_str().unwrap())
        .collect()
}

#[tokio::test]
// Scenario: 拠点内を切ると、取れていないの代わりに切っていることを返す
// Scenario: 拠点内を切ると、予定の時刻にも取り直しにも組を取らない
// Scenario: 切っていることの 1 件は、切った時刻を数え始めに持ち、最後に取れた時刻は空
async fn ch45_alert_endpoint_local_off_replaces_stale() {
    let (mut app, root) = configured_app(Duration::hours(60)).await;
    write_controls(
        &mut app,
        false,
        Some("2026-12-09T03:00:00Z"),
        None,
        true,
        None,
    );
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(alert_kinds(&body), vec!["backup_off"]);
    assert_eq!(body["alerts"][0]["since"], "2026-12-09T03:00:00Z");
    assert_eq!(body["alerts"][0]["last_success_at"], Value::Null);
    assert!(std::fs::read_dir(root.path().join("sets"))
        .unwrap()
        .next()
        .is_none());
}

#[tokio::test]
// Scenario: 切ってから 7 日を超えると、同じ識別子のまま種類が変わる
async fn ch45_alert_endpoint_local_off_becomes_long() {
    let (mut app, _root) = configured_app(Duration::hours(10)).await;
    write_controls(
        &mut app,
        false,
        Some("2026-12-03T03:00:00Z"),
        None,
        true,
        None,
    );
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(alert_kinds(&body), vec!["backup_off_long"]);
}

#[tokio::test]
// Scenario: 拠点外だけを切ると、領域 offsite に切っていることを返す
async fn ch45_alert_endpoint_offsite_off_is_separate() {
    let (mut app, _root) = configured_app(Duration::hours(10)).await;
    configure_offsite(&mut app);
    write_controls(
        &mut app,
        true,
        None,
        None,
        false,
        Some("2026-12-03T03:00:00Z"),
    );
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(alert_kinds(&body), vec!["offsite_off_long"]);
    assert_eq!(body["alerts"][0]["domain"], "offsite");
}

#[tokio::test]
// Scenario: 拠点内だけを切ると、拠点外に送る写しが無いことも返す
async fn ch45_alert_endpoint_local_off_has_no_offsite_source() {
    let (mut app, _root) = configured_app(Duration::hours(10)).await;
    configure_offsite(&mut app);
    write_controls(
        &mut app,
        false,
        Some("2026-12-09T03:00:00Z"),
        None,
        true,
        None,
    );
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(alert_kinds(&body), vec!["backup_off", "offsite_no_source"]);
}

#[tokio::test]
// Scenario: 拠点外が設定されていなければ、切っても領域 offsite は返さない
async fn ch45_alert_endpoint_unconfigured_offsite_is_silent() {
    let (mut app, _root) = configured_app(Duration::hours(10)).await;
    write_controls(
        &mut app,
        true,
        None,
        None,
        false,
        Some("2026-12-03T03:00:00Z"),
    );
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["alerts"]
        .as_array()
        .unwrap()
        .iter()
        .all(|a| a["domain"] != "offsite"));
}

#[tokio::test]
// Scenario: 入れ直した直後は、切っていた間のことで取れていないと判定しない
async fn ch45_alert_endpoint_reenabled_has_a_fresh_stale_floor() {
    let (mut app, _root) = configured_app(Duration::hours(60)).await;
    write_controls(
        &mut app,
        true,
        Some("2026-12-01T03:00:00Z"),
        Some("2026-12-09T02:00:00Z"),
        true,
        None,
    );
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["alerts"].as_array().unwrap().is_empty());
}

#[tokio::test]
// Scenario: 入れ直すと、切っていることの異常は直ったとして台帳に残る
async fn ch45_alert_endpoint_reenable_closes_the_alert() {
    let (mut app, _root) = configured_app(Duration::hours(10)).await;
    let pool = app.pool.clone();
    let user = uuid::Uuid::new_v4();
    write_controls(
        &mut app,
        false,
        Some("2026-12-09T03:00:00Z"),
        None,
        true,
        None,
    );
    let uri = format!("/server-alerts?user_id={user}");
    let (status, first) = get_uri(app.clone(), &uri, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first["alerts"][0]["kind"], "backup_off");
    write_controls(
        &mut app,
        true,
        None,
        Some("2026-12-11T02:00:00Z"),
        true,
        None,
    );
    let (status, closed) = get_uri(app, &uri, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(closed["alerts"].as_array().unwrap().is_empty());
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM core.server_alert_ledger WHERE user_id = $1 AND event = 'closed' AND domain = 'backup'")
        .bind(user)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
// Scenario: 予定と入切のファイルが読めなければ、取らずに状態を読めないと返す
// Scenario: 予定と入切の置き場が読めなければ、状態を読めないと判定する
async fn ch45_alert_endpoint_unreadable_controls_is_reported() {
    let (app, root) = configured_app(Duration::hours(60)).await;
    let config = app.backup.as_ref().unwrap();
    std::fs::write(config.controls_file(), b"{").unwrap();
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(alert_kinds(&body), vec!["backup_unreadable"]);
    assert_eq!(body["alerts"][0]["domain"], "backup");
    assert!(std::fs::read_dir(root.path().join("sets"))
        .unwrap()
        .next()
        .is_none());
}

#[tokio::test]
// Scenario: 開発用にバックアップを切っていれば、画面の入切に依らず何も返さない
async fn ch45_alert_endpoint_backup_off_is_silent() {
    let (mut app, _root) = configured_app(Duration::hours(60)).await;
    write_controls(
        &mut app,
        false,
        Some("2026-12-01T03:00:00Z"),
        None,
        true,
        None,
    );
    let app = app.with_backup_state(crate::backup::BackupState::Off);
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["alerts"].as_array().unwrap().is_empty());
}

#[tokio::test]
// Scenario: 開発用にバックアップを切っていれば何も返さない
async fn ch39_api_backup_off_server_is_judged_without_backup_alerts() {
    let pool = testdb::pool().await;
    let root = tempfile::tempdir().unwrap();
    let sets = root.path().join("sets");
    std::fs::create_dir_all(&sets).unwrap();
    let values = BTreeMap::from([
        ("ASHIATO_BACKUP".to_owned(), "off".to_owned()),
        (
            "ASHIATO_STATE_DIR".to_owned(),
            root.path().join("state").display().to_string(),
        ),
        ("ASHIATO_BACKUP_DIR".to_owned(), sets.display().to_string()),
        ("DATABASE_URL".to_owned(), testdb::url()),
    ]);
    let booted: chrono::DateTime<chrono::Utc> = "2026-12-08T03:00:00Z".parse().unwrap();
    // `main` と同じく、設定から予定の仕事を起こす（`ASHIATO_BACKUP=off` なので起こさない）
    let started = crate::backup::start(
        pool.clone(),
        crate::build_channel(),
        &values,
        crate::purge_compaction::MaintenanceLock::default(),
        std::sync::Arc::new(move || booted),
    );
    let state = started.into_state();
    assert!(matches!(state, crate::backup::BackupState::Off));
    let config =
        crate::backup::run::BackupConfig::from_values(crate::build_channel(), &values).unwrap();
    // 最後に取れた組は起きる 5 日前（入れていれば取れていないと判定する古さ）
    std::fs::create_dir_all(&config.state_dir).unwrap();
    std::fs::write(
        config.status_file(),
        serde_json::json!({"last_success":{"name":"set","seq":1,"kind":"full","at":booted - Duration::days(5),"place":"default"}}).to_string(),
    )
    .unwrap();
    let app = App::for_test(pool, TOKEN)
        .at(booted + Duration::days(3))
        .with_backup(Some(config))
        .with_backup_state(state);
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ready");
    assert!(
        body["alerts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|alert| alert["domain"] != "backup"),
        "{body}"
    );
}

#[tokio::test]
// Scenario: 収集アプリの資格情報でサーバの異常の一覧を読める
async fn ch39_api_collector_reads_server_alerts() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ready");
    assert_eq!(body["alerts"][0]["domain"], "backup");
    assert_eq!(body["alerts"][0]["kind"], "backup_stale");
    assert_eq!(body["alerts"][0]["last_success_at"], "2026-12-08T15:00:00Z");
}

#[tokio::test]
// Scenario: 選んだ置き場に届かない 1 件は、選んだ置き場に最後に取れた時刻を持つ
async fn ch39_api_chosen_unavailable_uses_endpoint() {
    let (mut app, root) = configured_app(Duration::hours(10)).await;
    let chosen_root = root.path().join("chosen");
    let chosen_sets = chosen_root.join("ashiato-backups/sets");
    std::fs::create_dir_all(&chosen_sets).unwrap();
    let config = app.backup.as_mut().unwrap();
    config.chosen = Some(crate::backup::run::ChosenPlace::for_test(
        chosen_sets,
        "chosen",
    ));
    std::fs::write(
        config.status_file(),
        serde_json::json!({
            "last_success":{"name":"set","seq":1,"kind":"full","at":"2026-12-10T17:00:00Z","place":"default"},
            "place_success":{"chosen":{"name":"set","seq":1,"kind":"full","at":"2026-12-08T15:00:00Z","place":"chosen"}}
        }).to_string(),
    ).unwrap();
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["alerts"].as_array().unwrap().len(), 1);
    assert_eq!(body["alerts"][0]["kind"], "backup_chosen_unavailable");
    assert_eq!(body["alerts"][0]["last_success_at"], "2026-12-08T15:00:00Z");
}

#[tokio::test]
// Scenario: 画面のログインでサーバの異常の一覧を読める
async fn ch39_api_web_login_reads_server_alerts() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    let app = app.with_web_login("test-password", 1);
    let response = router(app.clone())
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/session")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({"password":"test-password"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let cookie = response.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let request = Request::builder()
        .method("GET")
        .uri("/server-alerts")
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    let response = router(app).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["status"], "ready");
    assert!(body["alerts"].is_array());
}

#[tokio::test]
// Scenario: 衛星の資格情報ではサーバの異常の一覧を読めない
async fn ch39_api_satellite_is_forbidden() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    let (satellite, identifier) = seed_satellite(&app.pool).await;
    let (_, token) = seed_credential(&app.pool, satellite, &identifier, app.now()).await;
    let (status, body) = get(app, Some(&token)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body.get("alerts").is_none());
}

#[tokio::test]
// Scenario: 資格情報の無い要求ではサーバの異常の一覧を読めない
async fn ch39_api_missing_credentials_is_unauthorized() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    let (status, body) = get(app, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body.get("alerts").is_none());
}

#[tokio::test]
// Scenario: 異常が無ければ空の一覧が返る
async fn ch39_api_no_alerts_returns_empty_list() {
    let (app, _root) = configured_app(Duration::hours(3)).await;
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["alerts"], serde_json::json!([]));
}

#[tokio::test]
// Scenario: 判定を待っている間は一覧を返さない
async fn ch39_api_pending_is_an_endpoint_response() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    if let crate::backup::BackupState::Running(progress) = &app.backup_state {
        let mut progress = progress.lock().unwrap();
        progress.boot_settled = false;
        progress.booted_at = "2026-12-11T02:55:00Z".parse().unwrap();
    }
    let (status, body) = get(app, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "pending");
    assert!(body.get("alerts").is_none());
}

#[tokio::test]
// Scenario: 種類が重くなっても異常の識別子は変わらない
async fn ch39_api_kind_change_is_an_endpoint_response() {
    let (mut app, root) = configured_app(Duration::hours(10)).await;
    let user = uuid::Uuid::new_v4();
    let chosen_sets = root.path().join("chosen/ashiato-backups/sets");
    std::fs::create_dir_all(&chosen_sets).unwrap();
    let config = app.backup.as_mut().unwrap();
    config.chosen = Some(crate::backup::run::ChosenPlace::for_test(
        chosen_sets,
        "chosen",
    ));
    std::fs::write(config.status_file(), serde_json::json!({
        "last_success":{"name":"set","seq":1,"kind":"full","at":"2026-12-10T17:00:00Z","place":"default"},
        "place_success":{"chosen":{"name":"set","seq":1,"kind":"full","at":"2026-12-08T15:00:00Z","place":"chosen"}}
    }).to_string()).unwrap();
    let uri = format!("/server-alerts?user_id={user}");
    let (s, first) = get_uri(app.clone(), &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(first["alerts"][0]["kind"], "backup_chosen_unavailable");
    let id = first["alerts"][0]["alert_id"].clone();
    std::fs::write(app.backup.as_ref().unwrap().status_file(), serde_json::json!({
        "last_success":{"name":"set","seq":1,"kind":"full","at":"2026-12-08T15:00:00Z","place":"default"}
    }).to_string()).unwrap();
    let (s, second) = get_uri(app, &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(second["alerts"][0]["kind"], "backup_stale");
    assert_eq!(second["alerts"][0]["alert_id"], id);
}

#[tokio::test]
// Scenario: 入れ直すと、切っていることの異常は直ったとして台帳に残る
// Scenario: 直ってからまた起きた異常は別の識別子になる
async fn ch39_api_reopen_is_an_endpoint_response() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    let user = uuid::Uuid::new_v4();
    let uri = format!("/server-alerts?user_id={user}");
    let (s, first) = get_uri(app.clone(), &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    let first_id = first["alerts"][0]["alert_id"].clone();
    std::fs::write(app.backup.as_ref().unwrap().status_file(), serde_json::json!({
        "last_success":{"name":"set","seq":2,"kind":"full","at":"2026-12-11T02:00:00Z","place":"default"}
    }).to_string()).unwrap();
    let (s, closed) = get_uri(app.clone(), &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(closed["alerts"], serde_json::json!([]));
    std::fs::write(app.backup.as_ref().unwrap().status_file(), serde_json::json!({
        "last_success":{"name":"set","seq":2,"kind":"full","at":"2026-12-08T15:00:00Z","place":"default"}
    }).to_string()).unwrap();
    let (s, reopened) = get_uri(app, &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_ne!(reopened["alerts"][0]["alert_id"], first_id);
}

#[tokio::test]
// Scenario: サーバの異常の一覧に置き場の場所と記録の値が出ない
async fn ch39_api_response_does_not_expose_private_values() {
    let (mut app, root) = configured_app(Duration::hours(60)).await;
    let chosen_sets = root.path().join("E:\\keep/ashiato-backups/sets");
    std::fs::create_dir_all(&chosen_sets).unwrap();
    app.backup.as_mut().unwrap().chosen = Some(crate::backup::run::ChosenPlace::for_test(
        chosen_sets,
        "chosen",
    ));
    std::fs::write(
        app.backup.as_ref().unwrap().status_file(),
        serde_json::json!({
            "last_success":{"name":"set","seq":1,"kind":"full","at":"2026-12-08T15:00:00Z","place":"default"},
            "last_failure":{"at":"2026-12-10T15:00:00Z","reason":"db_copy_failed"},
            "media":{"title":"secret title","lat":35.0,"lon":139.0}
        })
        .to_string(),
    )
    .unwrap();
    let (s, b) = get(app, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["status"], "ready");
    assert!(b["alerts"].is_array());
    fn assert_no_forbidden_strings(value: &Value, forbidden: &[&str]) {
        match value {
            Value::String(value) => {
                for forbidden in forbidden {
                    assert!(!value.contains(forbidden));
                }
            }
            Value::Array(values) => {
                for value in values {
                    assert_no_forbidden_strings(value, forbidden);
                }
            }
            Value::Object(values) => {
                for (key, value) in values {
                    for forbidden in forbidden {
                        assert!(!key.contains(forbidden), "key {key} contains {forbidden}");
                    }
                    assert_no_forbidden_strings(value, forbidden);
                }
            }
            Value::Number(number) => {
                let number = number.to_string();
                for forbidden in forbidden {
                    assert!(
                        !number.contains(forbidden),
                        "number {number} contains {forbidden}"
                    );
                }
            }
            Value::Null | Value::Bool(_) => {}
        }
    }

    assert_no_forbidden_strings(
        &b,
        &[
            "E:\\keep",
            "db_copy_failed",
            "secret title",
            "35.0",
            "139.0",
        ],
    );
}

#[tokio::test]
// Scenario: バックアップの状態のエンドポイントは画面のログインにだけ返したまま
async fn ch39_api_backup_status_remains_separate() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    let response = router(app)
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/backup-status")
                .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
// Scenario: 判定を待つ間はサーバの異常の台帳に書かない
async fn ch39_api_endpoint_has_no_spurious_ledger_row() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    if let crate::backup::BackupState::Running(progress) = &app.backup_state {
        let mut progress = progress.lock().unwrap();
        progress.boot_settled = false;
        progress.booted_at = "2026-12-11T02:55:00Z".parse().unwrap();
    }
    let user = uuid::Uuid::new_v4();
    let (s, _) = get_uri(
        app.clone(),
        &format!("/server-alerts?user_id={user}"),
        Some(TOKEN),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.server_alert_ledger WHERE user_id = $1")
            .bind(user)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
// Scenario: 状態を読めない 1 件は、その種類になったと判定した時刻を数え始めに持つ
async fn ch39_api_unreadable_has_public_judgement_time() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    std::fs::write(app.backup.as_ref().unwrap().status_file(), b"{broken").unwrap();
    let user = uuid::Uuid::new_v4();
    let uri = format!("/server-alerts?user_id={user}&device_id=ch39-unreadable");
    let (s, b) = get_uri(app.clone(), &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["alerts"][0]["kind"], "backup_unreadable");
    assert_eq!(b["alerts"][0]["last_success_at"], Value::Null);
    let since = b["alerts"][0]["since"].clone();
    assert_eq!(since, "2026-12-11T03:00:00Z");
    let (s, again) = get_uri(app, &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(again["alerts"][0]["since"], since);
}

#[tokio::test]
// Scenario: 状態を読めない 1 件は、その種類になったと判定した時刻を数え始めに持つ
async fn ch39_api_unconfigured_keeps_public_judgement_time() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    let booted_at = "2026-12-11T00:55:00Z".parse().unwrap();
    let first_now = booted_at + Duration::hours(2) + Duration::minutes(5);
    let app = app.with_backup_state(crate::backup::BackupState::Unconfigured { booted_at });
    let user = uuid::Uuid::new_v4();
    let uri = format!("/server-alerts?user_id={user}&device_id=ch39-unconfigured");
    let (s, first) = get_uri(app.clone().at(first_now), &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(first["alerts"][0]["kind"], "backup_unreadable");
    assert_eq!(first["alerts"][0]["last_success_at"], Value::Null);
    assert_eq!(
        first["alerts"][0]["since"],
        first_now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    );

    let (s, second) = get_uri(app.at(first_now + Duration::hours(1)), &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(second["alerts"][0]["since"], first["alerts"][0]["since"]);
}

#[tokio::test]
// Scenario: 壊れた状態の記録を次の回が書き直した後は、置き場の組の時刻から数える
async fn ch39_api_recovered_record_uses_endpoint() {
    let (app, root) = configured_app(Duration::hours(60)).await;
    let user = uuid::Uuid::new_v4();
    let uri = format!("/server-alerts?user_id={user}&device_id=ch39-recovered");
    std::fs::write(app.backup.as_ref().unwrap().status_file(), b"{broken").unwrap();
    let (s, unreadable) = get_uri(app.clone(), &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(unreadable["alerts"][0]["kind"], "backup_unreadable");
    let manifest_dir = root.path().join("sets/20261208T150000Z-full");
    std::fs::create_dir_all(&manifest_dir).unwrap();
    std::fs::write(
        manifest_dir.join("manifest.json"),
        serde_json::json!({
            "kind":"full", "seq":1, "depends_on":null,
            "taken_at":"2026-12-08T15:00:00.789Z", "db_manifest_sha256":"ignored",
            "place":"default",
            "media":{"files":[],"added":[],"removed":[]},
            "archive_copy":{"files":[],"added":[],"removed":[]},
            "skipped_links":0
        })
        .to_string(),
    )
    .unwrap();
    let newer_manifest_dir = root.path().join("sets/20261209T150000Z-full");
    std::fs::create_dir_all(&newer_manifest_dir).unwrap();
    std::fs::write(newer_manifest_dir.join("manifest.json"), b"{broken").unwrap();
    let other_mark_manifest_dir = root.path().join("sets/20261210T150000Z-full");
    std::fs::create_dir_all(&other_mark_manifest_dir).unwrap();
    std::fs::write(
        other_mark_manifest_dir.join("manifest.json"),
        serde_json::json!({
            "kind":"full", "seq":3, "depends_on":null,
            "taken_at":"2026-12-10T15:00:00.123Z", "db_manifest_sha256":"ignored",
            "place":"another-place",
            "media":{"files":[],"added":[],"removed":[]},
            "archive_copy":{"files":[],"added":[],"removed":[]},
            "skipped_links":0
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        app.backup.as_ref().unwrap().status_file(),
        serde_json::json!({
            "first_attempt":"2026-12-11T02:59:00Z"
        })
        .to_string(),
    )
    .unwrap();
    let (s, recovered) = get_uri(app, &uri, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(recovered["alerts"][0]["kind"], "backup_stale");
    assert_eq!(recovered["alerts"][0]["since"], "2026-12-08T15:00:00.789Z");
    assert_eq!(
        recovered["alerts"][0]["last_success_at"],
        "2026-12-08T15:00:00.789Z"
    );
}

fn fixture(name: &str) -> Value {
    let path = format!(
        "{}/tests/fixtures/server-alerts/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn ch39_api_fixture_contracts_are_deserializable() {
    for name in [
        "ch39-stale",
        "ch39-stale-never",
        "ch39-chosen-unavailable",
        "ch39-unreadable",
    ] {
        let _: crate::ServerAlertsResponse = serde_json::from_value(fixture(name)).unwrap();
    }
}

fn public_shape(value: &Value) -> Value {
    fn normalize(key: Option<&str>, value: &Value) -> Value {
        if matches!(key, Some("alert_id" | "since" | "judged_at")) {
            return Value::String("<dynamic>".to_owned());
        }
        if key == Some("last_success_at") && !value.is_null() {
            return Value::String("<dynamic>".to_owned());
        }
        match value {
            Value::Object(object) => Value::Object(
                object
                    .iter()
                    .map(|(key, value)| (key.clone(), normalize(Some(key), value)))
                    .collect(),
            ),
            Value::Array(array) => {
                Value::Array(array.iter().map(|value| normalize(None, value)).collect())
            }
            _ => value.clone(),
        }
    }
    normalize(None, value)
}

async fn fixture_response(app: App, name: &str) -> (Value, Value) {
    let user = uuid::Uuid::new_v4();
    let uri = format!("/server-alerts?user_id={user}&device_id=ch39-fixture");
    let (status, actual) = get_uri(app, &uri, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK, "fixture {name}");
    (fixture(name), actual)
}

#[tokio::test]
async fn ch39_api_fixture_stale_matches_server_alert_item_shape() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    let (expected, actual) = fixture_response(app, "ch39-stale").await;
    assert_eq!(public_shape(&expected), public_shape(&actual));
}

#[tokio::test]
async fn ch39_api_fixture_stale_never_matches_server_alert_item_shape() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    std::fs::write(
        app.backup.as_ref().unwrap().status_file(),
        serde_json::json!({
            "first_attempt":"2026-12-08T15:00:00Z"
        })
        .to_string(),
    )
    .unwrap();
    let (expected, actual) = fixture_response(app, "ch39-stale-never").await;
    assert_eq!(public_shape(&expected), public_shape(&actual));
}

#[tokio::test]
async fn ch39_api_fixture_chosen_unavailable_matches_server_alert_item_shape() {
    let (mut app, root) = configured_app(Duration::hours(60)).await;
    let chosen_root = root.path().join("chosen");
    let chosen_sets = chosen_root.join("ashiato-backups/sets");
    std::fs::create_dir_all(&chosen_sets).unwrap();
    let config = app.backup.as_mut().unwrap();
    config.chosen = Some(crate::backup::run::ChosenPlace::for_test(
        chosen_sets,
        "chosen",
    ));
    std::fs::write(
        config.status_file(),
        serde_json::json!({
            "place_success": {"chosen": {"name":"set","seq":1,"kind":"full","at":"2026-12-08T15:00:00Z","place":"chosen"}}
        }).to_string(),
    ).unwrap();
    let (value, actual) = fixture_response(app, "ch39-chosen-unavailable").await;
    assert_eq!(public_shape(&value), public_shape(&actual));
}

#[tokio::test]
async fn ch39_api_fixture_unreadable_matches_server_alert_item_shape() {
    let (app, _root) = configured_app(Duration::hours(60)).await;
    std::fs::write(app.backup.as_ref().unwrap().status_file(), b"{broken").unwrap();
    let (value, actual) = fixture_response(app, "ch39-unreadable").await;
    assert_eq!(public_shape(&value), public_shape(&actual));
}

#[test]
fn ch39_api_fixture_unknown_values_are_accepted() {
    let value = fixture("ch39-unknown");
    let _: crate::ServerAlertsResponse = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(value["alerts"][0]["kind"], "future_kind");
    assert_eq!(value["alerts"][1]["domain"], "future");
}
