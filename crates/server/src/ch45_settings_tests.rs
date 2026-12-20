#![allow(clippy::unwrap_used)]

use axum::{
    body::Body,
    http::{Method, Request, StatusCode},
};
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
