#![allow(clippy::await_holding_lock, clippy::unwrap_used)]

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
        (
            Method::PUT,
            "/backup/settings/local",
            Body::from(br#"{}"#.to_vec()),
        ),
        (
            Method::PUT,
            "/backup/settings/offsite",
            Body::from(br#"{}"#.to_vec()),
        ),
    ] {
        let app = super::App::for_test(super::testdb::pool().await, "test-token-0123456789abcdef");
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
    // Scenario: 予定だけを変える保存は、パスワードを求めない
    // Scenario: 切る保存は、今のパスワードが合うときだけ効く
    // Scenario: 切ると予定の変更を一緒に送って、パスワードが違えばどちらも変わらない
    // Scenario: 暗号化を切る・置き場を変える・送り先を変える保存は、パスワードを求める
    // Scenario: 鍵が無ければ暗号化を入れられない
    // Scenario: 形の違う保管先の URL は受けない
    // Scenario: 画面で送り先を変えると、設定のファイルは保管先の項目だけが変わる
    // Scenario: 予定を選んでいなければ、毎日 2:00・日曜に完全の予定を使う
    // Scenario: 既定では拠点内も拠点外も入れている
    let _env_lock = super::st55_tests::env_lock();
    let _env = super::st55_tests::EnvRestore::save(&[
        "ASHIATO_SERVICE_MODE",
        "ASHIATO_SETTINGS_PATH",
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
    std::env::set_var("ASHIATO_BACKUP_DIR", directory.path().join("sets"));

    let mut values: BTreeMap<_, _> = std::env::vars().collect();
    // 環境は書き換えない（並んで走る試験の、アプリの役割の接続が所有者になる）
    values.insert("DATABASE_URL".to_owned(), super::testdb::url());
    let config =
        super::backup::run::BackupConfig::from_values(super::build_channel(), &values).unwrap();
    let app = super::App::for_test(pool, "test-token-0123456789abcdef").with_backup(Some(config));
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

    let reloaded =
        super::backup::reload_config_from_settings(app.backup.as_ref().unwrap()).unwrap();
    assert!(reloaded.local_encryption_requested);

    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/local")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"frequency":"every_12h","hour":3}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/local")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"enabled":false}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/local")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"enabled":false,"password":"wrong-password"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    let password = app.web_password_for_test().to_owned();
    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/local")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!(
                    r#"{{"enabled":false,"password":"{password}"}}"#
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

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
    assert_eq!(settings_json["local"]["enabled"], false);

    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/local")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"enabled":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/local")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"enabled":false,"hour":5,"password":"wrong-password"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    super::service::replace_setting_at(&settings, "ASHIATO_BACKUP_ENCRYPT", "true").unwrap();
    for body in [r#"{"encrypt":false}"#, r#"{"place":"other-place"}"#] {
        let response = super::router(app.clone())
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/backup/settings/local")
                    .header(header::COOKIE, &cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    // 鍵が無いまま、切っている暗号化を入れる（同じ値は「変えない」なので、切ってから送る）
    super::service::replace_setting_at(&settings, "ASHIATO_BACKUP_ENCRYPT", "false").unwrap();
    let before_no_key = std::fs::read(&settings).unwrap();
    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/local")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"encrypt":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(std::fs::read(&settings).unwrap(), before_no_key);

    for (body, status) in [
        (
            r#"{"url":"rest:https://new-host:443/r"}"#.to_owned(),
            StatusCode::FORBIDDEN,
        ),
        (
            r#"{"password":"new-rest-password"}"#.to_owned(),
            StatusCode::FORBIDDEN,
        ),
        (
            format!(r#"{{"url":"http://backup.example/","login_password":"{password}"}}"#),
            StatusCode::BAD_REQUEST,
        ),
        (
            format!(r#"{{"url":"rest:ftp://x/","login_password":"{password}"}}"#),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let response = super::router(app.clone())
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/backup/settings/offsite")
                    .header(header::COOKIE, &cookie)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), status);
    }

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

    let before_offsite = super::service::load_settings(&settings).unwrap().0;
    let response = super::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/backup/settings/offsite")
                .header(header::COOKIE, &cookie)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(format!(
                    r#"{{"url":"rest:https://host:443/r","password":"new-rest-password","login_password":"{password}"}}"#
                )))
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
    let settings_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(settings_json["offsite"]["url"], "rest:https://host:443/r");
    assert!(!String::from_utf8_lossy(&body).contains("test-web-password-0123456789"));
    let after_offsite = super::service::load_settings(&settings).unwrap().0;
    for (key, value) in &before_offsite {
        if key != "ASHIATO_OFFSITE_URL" && key != "ASHIATO_OFFSITE_PASSWORD" {
            assert_eq!(after_offsite.get(key), Some(value));
        }
    }
}
