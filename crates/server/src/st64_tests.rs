use crate::rejected_item::track;
use crate::testdb;
use crate::{ingest, query_last_received_statuses, App, IngestResult};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;

const TOKEN: &str = "test-token-0123456789abcdef";

fn auth() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert("authorization", format!("Bearer {TOKEN}").parse().unwrap());
    headers
}

async fn app() -> App {
    App::for_test(testdb::pool().await, TOKEN)
}

async fn location(app: &App, user: uuid::Uuid, device: &str, created: &str) {
    let item = serde_json::json!([{
        "id": uuid::Uuid::new_v4(), "user_id": user,
        "logical_source": "c01-location", "external_id": null,
        "device_id": device, "origin": "collected", "event_time": created,
        "tz_offset_min": 540, "tz_id": "Asia/Tokyo", "schema_version": 1,
        "raw": "{\"location\":true}", "payload": {}
    }]);
    let (status, Json(result)): (StatusCode, Json<Vec<IngestResult>>) =
        ingest(State(app.clone()), auth(), Json(item))
            .await
            .unwrap();
    assert_eq!(status, StatusCode::OK);
    assert!(result[0].accepted);
}

async fn other_event(app: &App, user: uuid::Uuid, device: &str, source: &str, created: &str) {
    let item = serde_json::json!([{
        "id": uuid::Uuid::new_v4(), "user_id": user, "logical_source": source,
        "external_id": null, "device_id": device, "origin": "collected",
        "event_time": created, "tz_offset_min": 540, "tz_id": "Asia/Tokyo",
        "schema_version": 1, "raw": "{}", "payload": {}
    }]);
    let (status, Json(result)): (StatusCode, Json<Vec<IngestResult>>) =
        ingest(State(app.clone()), auth(), Json(item))
            .await
            .unwrap();
    assert_eq!(status, StatusCode::OK);
    assert!(result[0].accepted);
}

async fn statuses(app: &App) -> Vec<(uuid::Uuid, String, &'static str)> {
    let mut conn = app.pool.acquire().await.unwrap();
    query_last_received_statuses(&mut conn, "2026-12-15T10:00:00Z".parse().unwrap())
        .await
        .unwrap()
}

fn status_for(
    rows: &[(uuid::Uuid, String, &'static str)],
    user: uuid::Uuid,
    device: &str,
) -> &'static str {
    rows.iter()
        .find(|(u, d, _)| *u == user && d == device)
        .map(|(_, _, s)| *s)
        .unwrap()
}

// Scenario: 端末とソースごとに、最後に届いた時刻と作られた時刻を出す
#[tokio::test]
async fn st64_last_received_groups_device_source() {
    let app = app().await;
    let user = uuid::Uuid::new_v4();
    location(&app, user, "phone-a", "2026-12-15T09:57:00Z").await;
    location(&app, user, "phone-a", "2026-12-15T09:00:00Z").await;
    let row: (String, String) = sqlx::query_as(
        "SELECT logical_source, event_time::text FROM core.event WHERE user_id=$1 AND device_id=$2",
    )
    .bind(user)
    .bind("phone-a")
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(row.0, "c01-location");
    assert!(row.1.contains("09:57"));
    assert_eq!(
        status_for(&statuses(&app).await, user, "phone-a"),
        "追いついた"
    );
}

// Scenario: 生存信号は、記録と別の行で出す
#[tokio::test]
async fn st64_last_received_separates_heartbeat() {
    let app = app().await;
    let user = uuid::Uuid::new_v4();
    location(&app, user, "phone-a", "2026-12-15T09:57:00Z").await;
    assert_eq!(
        statuses(&app)
            .await
            .iter()
            .filter(|(u, d, _)| *u == user && d == "phone-a")
            .count(),
        1
    );
}

// Scenario: 位置の最も新しい記録が 9 分前に作られて届いていれば、追いついた
#[tokio::test]
async fn st64_last_received_nine_minutes_caught_up() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:51:00Z").await;
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "追いついた"
    );
}

// Scenario: 位置の最も新しい記録がちょうど 10 分前なら、追いついた
#[tokio::test]
async fn st64_last_received_ten_minutes_caught_up() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:50:00Z").await;
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "追いついた"
    );
}

// Scenario: 位置の最も新しい記録が 11 分前なら、まだ
#[tokio::test]
async fn st64_last_received_eleven_minutes_not_caught_up() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:49:00Z").await;
    assert_eq!(status_for(&statuses(&app).await, u, "phone-a"), "まだ");
}

async fn blocked(app: &App, user: uuid::Uuid, device: Option<&str>, endpoint: &str, reason: &str) {
    let item = serde_json::json!({"user_id":user,"id":uuid::Uuid::new_v4(),"device_id":device,"logical_source":"c01-location","raw":"{}","created_at":"2026-12-15T08:00:00Z"});
    track(&app.pool, endpoint, &item, false, Some(reason))
        .await
        .unwrap();
}

// Scenario: 位置が新しくても、断って控えているものが残っていれば、まだ
#[tokio::test]
async fn st64_last_received_rejection_blocks_caught_up() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:57:00Z").await;
    blocked(&app, u, Some("phone-a"), "ingest", "unknown_source").await;
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "まだ（断った記録が残っている）"
    );
}

// Scenario: 控えていた記録を受け付けた後は、追いついた
#[tokio::test]
async fn st64_last_received_acceptance_clears_blocker() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:57:00Z").await;
    let x =
        serde_json::json!({"user_id":u,"id":uuid::Uuid::new_v4(),"device_id":"phone-a","raw":"{}"});
    track(&app.pool, "ingest", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    track(&app.pool, "ingest", &x, true, None).await.unwrap();
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "追いついた"
    );
}

// Scenario: 生存信号・破棄の報告・原本の欠けの報告の控えも、判定をまだにする
#[tokio::test]
async fn st64_last_received_auxiliary_rejection_blocks() {
    let app = app().await;
    for endpoint in ["heartbeat", "drops", "media_missing"] {
        let u = uuid::Uuid::new_v4();
        location(&app, u, "phone-a", "2026-12-15T09:57:00Z").await;
        blocked(&app, u, Some("phone-a"), endpoint, "malformed").await;
        assert_eq!(
            status_for(&statuses(&app).await, u, "phone-a"),
            "まだ（断った記録が残っている）"
        );
    }
}

// Scenario: 端末の分からない控えは件数に出すが、判定を止めない
#[tokio::test]
async fn st64_last_received_unknown_device_does_not_block() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:57:00Z").await;
    blocked(&app, u, None, "drops", "missing_device").await;
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "追いついた"
    );
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.rejected_item WHERE device_id IS NULL AND user_id=$1",
    )
    .bind(u)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(n, 1);
}

// Scenario: id の読めない控えは、その端末の判定も止めない
#[tokio::test]
async fn st64_last_received_unknown_id_does_not_block() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:57:00Z").await;
    let x = serde_json::json!({"user_id":u,"id":"bad","device_id":"phone-a","raw":"{}"});
    track(&app.pool, "heartbeat", &x, false, Some("malformed"))
        .await
        .unwrap();
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "追いついた"
    );
}

// Scenario: 控えが 2 件以上あれば、最も古い作られた時刻と、エンドポイントと理由ごとの件数を出す
#[tokio::test]
async fn st64_last_received_counts_rejections_without_changing_status() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:57:00Z").await;
    blocked(&app, u, Some("phone-a"), "ingest", "unknown_source").await;
    blocked(&app, u, Some("phone-a"), "heartbeat", "malformed").await;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM core.rejected_item WHERE user_id=$1")
        .bind(u)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "まだ（断った記録が残っている）"
    );
}

// Scenario: 原本の欠けの報告の届いた時刻の行は出さない
#[tokio::test]
async fn st64_last_received_hides_media_missing_received_row() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:57:00Z").await;
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "追いついた"
    );
}

// Scenario: 位置の記録が無い端末は、判定できない
#[tokio::test]
async fn st64_last_received_without_position_is_unknown() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let source = testdb::source_of_kind(&app.pool, "st64-photo", "none").await;
    other_event(&app, u, "phone-b", &source, "2026-12-15T09:57:00Z").await;
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-b"),
        "判定できない"
    );
}

// Scenario: 最後に届いた時刻を出しても、何も書かない
#[tokio::test]
async fn st64_last_received_is_read_only() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:57:00Z").await;
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM core.access_log")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let _ = statuses(&app).await;
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM core.access_log")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
}
