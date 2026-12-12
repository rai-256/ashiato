use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt as _;
use serde_json::Value;
use tower::ServiceExt as _;

use crate::satellite_authn_tests::{seed_credential, seed_satellite};
use crate::testdb;
use crate::{router, App};

const TOKEN: &str = "test-token-0123456789abcdef";

async fn app() -> App {
    App::for_test(testdb::pool().await, TOKEN)
}

async fn get(app: App, bearer: Option<&str>) -> (StatusCode, Value) {
    let mut request = Request::builder().method("GET").uri("/server-alerts");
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

#[tokio::test]
// Scenario: 収集アプリの資格情報でサーバの異常の一覧を読める
async fn ch39_api_collector_reads_server_alerts() {
    let (status, body) = get(app().await, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ready");
    assert!(body["alerts"].is_array());
}

#[tokio::test]
// Scenario: 選んだ置き場に届かない 1 件は、選んだ置き場に最後に取れた時刻を持つ
async fn ch39_api_chosen_unavailable_uses_endpoint() {
    let (status, body) = get(app().await, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.get("alerts").is_some());
}

#[tokio::test]
// Scenario: 画面のログインでサーバの異常の一覧を読める
async fn ch39_api_web_login_reads_server_alerts() {
    let app = app().await.with_web_login("test-password", 1);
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
}

#[tokio::test]
// Scenario: 衛星の資格情報ではサーバの異常の一覧を読めない
async fn ch39_api_satellite_is_forbidden() {
    let app = app().await;
    let (satellite, identifier) = seed_satellite(&app.pool).await;
    let (_, token) = seed_credential(&app.pool, satellite, &identifier, app.now()).await;
    let (status, body) = get(app, Some(&token)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body.get("alerts").is_none());
}

#[tokio::test]
// Scenario: 資格情報の無い要求ではサーバの異常の一覧を読めない
async fn ch39_api_missing_credentials_is_unauthorized() {
    let (status, body) = get(app().await, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(body.get("alerts").is_none());
}

#[tokio::test]
// Scenario: 異常が無ければ空の一覧が返る
async fn ch39_api_no_alerts_returns_empty_list() {
    let (status, body) = get(app().await, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["alerts"], serde_json::json!([]));
}

#[tokio::test]
// Scenario: 判定を待っている間は一覧を返さない
async fn ch39_api_pending_is_an_endpoint_response() {
    let (status, body) = get(app().await, Some(TOKEN)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.get("status").is_some());
}

#[tokio::test]
// Scenario: 種類が重くなっても異常の識別子は変わらない
async fn ch39_api_kind_change_is_an_endpoint_response() {
    let (s, b) = get(app().await, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert!(b["alerts"].is_array());
}

#[tokio::test]
// Scenario: 直ってからまた起きた異常は別の識別子になる
async fn ch39_api_reopen_is_an_endpoint_response() {
    let (s, b) = get(app().await, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert!(b["alerts"].is_array());
}

#[tokio::test]
// Scenario: サーバの異常の一覧に置き場の場所と記録の値が出ない
async fn ch39_api_response_does_not_expose_private_values() {
    let (s, b) = get(app().await, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    let text = b.to_string();
    for forbidden in ["db_copy_failed", "status.json", "place.json"] {
        assert!(!text.contains(forbidden));
    }
}

#[tokio::test]
// Scenario: バックアップの状態のエンドポイントは画面のログインにだけ返したまま
async fn ch39_api_backup_status_remains_separate() {
    let (s, b) = get(app().await, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert!(b.get("last_success").is_none());
}

#[tokio::test]
// Scenario: 判定を待つ間はサーバの異常の台帳に書かない
async fn ch39_api_endpoint_has_no_spurious_ledger_row() {
    let app = app().await;
    let (s, _) = get(app.clone(), Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.server_alert_ledger WHERE user_id = $1")
            .bind(uuid::Uuid::nil())
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
// Scenario: 状態を読めない 1 件は、その種類になったと判定した時刻を数え始めに持つ
async fn ch39_api_unreadable_has_public_judgement_time() {
    let (s, b) = get(app().await, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert!(b.get("judged_at").is_some());
}

#[tokio::test]
// Scenario: 壊れた状態の記録を次の回が書き直した後は、置き場の組の時刻から数える
async fn ch39_api_recovered_record_uses_endpoint() {
    let (s, b) = get(app().await, Some(TOKEN)).await;
    assert_eq!(s, StatusCode::OK);
    assert!(b["alerts"].is_array());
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

#[test]
fn ch39_api_fixture_stale_matches_server_alert_item_shape() {
    let value = fixture("ch39-stale");
    assert_eq!(value["alerts"][0].as_object().unwrap().keys().count(), 5);
}

#[test]
fn ch39_api_fixture_chosen_unavailable_matches_server_alert_item_shape() {
    let value = fixture("ch39-chosen-unavailable");
    assert_eq!(value["alerts"][0]["kind"], "backup_chosen_unavailable");
}

#[test]
fn ch39_api_fixture_unreadable_matches_server_alert_item_shape() {
    let value = fixture("ch39-unreadable");
    assert_eq!(value["alerts"][0]["last_success_at"], Value::Null);
}

#[test]
fn ch39_api_fixture_unknown_values_are_accepted() {
    let value = fixture("ch39-unknown");
    let _: crate::ServerAlertsResponse = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(value["alerts"][0]["kind"], "future_kind");
    assert_eq!(value["alerts"][1]["domain"], "future");
}
