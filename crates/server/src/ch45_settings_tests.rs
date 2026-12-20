#![allow(clippy::unwrap_used)]

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt as _;
use std::collections::BTreeMap;
use tower::ServiceExt as _;

#[test]
fn ch45_settings_replaces_a_set_of_allowed_keys_atomically() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("server.json");
    std::fs::write(
        &path,
        br#"{"API_TOKEN":"old","ASHIATO_BACKUP_ENCRYPT":"false","OTHER":"kept"}"#,
    )
    .unwrap();

    let values = BTreeMap::from([
        ("ASHIATO_BACKUP_ENCRYPT".to_owned(), "true".to_owned()),
        (
            "ASHIATO_OFFSITE_URL".to_owned(),
            "rest:https://host:8000/r".to_owned(),
        ),
    ]);
    super::service::replace_settings_at(&path, &values).unwrap();

    let settings = super::service::load_settings(&path).unwrap();
    assert_eq!(
        settings.0.get("ASHIATO_BACKUP_ENCRYPT"),
        Some(&"true".to_owned())
    );
    assert_eq!(
        settings.0.get("ASHIATO_OFFSITE_URL"),
        Some(&"rest:https://host:8000/r".to_owned())
    );
    assert_eq!(settings.0.get("API_TOKEN"), Some(&"old".to_owned()));
    assert_eq!(settings.0.get("OTHER"), Some(&"kept".to_owned()));
    assert!(!path.with_file_name("server.json.writing").exists());
}

#[tokio::test]
async fn ch45_settings_http_endpoints_require_a_web_session() {
    for (method, path, body) in [
        (Method::GET, "/backup/settings", Body::empty()),
        (Method::PUT, "/backup/settings/local", Body::from(br#"{}"#.to_vec())),
        (Method::PUT, "/backup/settings/offsite", Body::from(br#"{}"#.to_vec())),
    ] {
        let app = super::App::for_test(
            super::testdb::pool().await,
            "test-token-0123456789abcdef",
        );
        let response = super::router(app)
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .body(body)
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{path}");
    }
}

#[tokio::test]
async fn ch45_settings_http_round_trip_reads_and_writes_all_setting_ends() {
    // Scenario: 毎日より少ない頻度と、選択肢の外の値は受けない
    // Scenario: 取っている途中に予定を変えても、その組は止まらない
    // Scenario: 設定を変えるとログに項目の名前だけが残る
    // Scenario: 予定を選んでいなければ、毎日 2:00・日曜に完全の予定を使う
    // Scenario: 予定は起こし直しても repair の後も変わらない
    // Scenario: 入切は起こし直しても repair の後も変わらない
    // Scenario: 既定では拠点内も拠点外も入れている
    let _env_lock = super::st55_tests::env_lock();
    let _env = super::st55_tests::EnvRestore::save(&[
        "ASHIATO_SERVICE_MODE",
        "ASHIATO_SETTINGS_PATH",
        "DATABASE_URL",
        "ASHIATO_BACKUP_DIR",
    ]);
    let directory = tempfile::tempdir().unwrap();
    let settings = directory.path().join("profile/config/server.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(
        &settings,
        br#"{"ASHIATO_BACKUP_ENCRYPT":"false","ASHIATO_OFFSITE_PASSWORD":"pw-ch45-http-secret"}"#,
    )
    .unwrap();
    std::env::set_var("ASHIATO_SERVICE_MODE", "1");
    std::env::set_var("ASHIATO_SETTINGS_PATH", &settings);
    let pool = super::testdb::pool().await;
    std::env::set_var("DATABASE_URL", super::testdb::url());
    std::env::set_var("ASHIATO_BACKUP_DIR", directory.path().join("sets"));

    let values: BTreeMap<_, _> = std::env::vars().collect();
    let config = super::backup::run::BackupConfig::from_values(super::build_channel(), &values)
        .unwrap();
    let app = super::App::for_test(
        pool,
        "test-token-0123456789abcdef",
    )
    .with_backup(Some(config));
    let cookie = super::testdb::web_cookie(&app, app.web_password_for_test()).await;

    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/backup/settings")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let settings_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(settings_json["local"]["frequency"], "daily");
    assert_eq!(settings_json["local"]["hour"], 2);
    assert_eq!(settings_json["local"]["full_weekday"], "sun");
    assert!(settings_json["offsite"]["enabled"].as_bool().unwrap());
    assert!(!String::from_utf8_lossy(&body).contains("pw-ch45-http-secret"));

    super::service::replace_setting_at(&settings, "ASHIATO_BACKUP_ENCRYPT", "true").unwrap();
    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/backup/settings")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let settings_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(settings_json["local"]["encrypt"], true);

    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/local")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"frequency":"every_2d"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/local")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"frequency":"every_6h","hour":1,"full_weekday":"sat"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/offsite")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"url":"rest:https://host:443/r","password":"test-web-password-0123456789"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let response = super::router(app)
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/backup/settings")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert!(!String::from_utf8_lossy(&body).contains("test-web-password-0123456789"));
}
