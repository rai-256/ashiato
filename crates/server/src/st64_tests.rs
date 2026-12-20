#![allow(clippy::unwrap_used)]

use crate::rejected_item::track;
use crate::testdb;
use crate::{ingest, last_received_report, App, IngestResult};
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::Json;
use tower::ServiceExt as _;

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
    last_received_report(&app.pool, "2026-12-15T10:00:00Z".parse().unwrap())
        .await
        .unwrap()
        .into_iter()
        .filter(|row| row["kind"] == "status")
        .map(|row| {
            (
                row["user_id"].as_str().unwrap().parse().unwrap(),
                row["device_id"].as_str().unwrap().to_owned(),
                match row["status"].as_str().unwrap() {
                    "追いついた" => "追いついた",
                    "まだ" => "まだ",
                    "まだ（断った記録が残っている）" => {
                        "まだ（断った記録が残っている）"
                    }
                    "判定できない" => "判定できない",
                    other => panic!("unexpected status: {other}"),
                },
            )
        })
        .collect()
}

async fn report_for(app: &App, user: uuid::Uuid) -> Vec<serde_json::Value> {
    last_received_report(&app.pool, "2026-12-15T10:00:00Z".parse().unwrap())
        .await
        .unwrap()
        .into_iter()
        .filter(|row| row["user_id"] == user.to_string())
        .collect()
}

async fn reject_media_missing(app: &App, user: uuid::Uuid, device: &str) {
    let body = serde_json::json!([{
        "id": uuid::Uuid::new_v4(), "user_id": user,
        "logical_source": "c01-photo", "device_id": device,
        "sha256": "not-a-sha256", "reason": "invalid-reason",
        "noticed_at": "2026-12-15T08:00:00Z"
    }]);
    let request = Request::builder()
        .method(Method::POST)
        .uri("/media/missing")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {TOKEN}"))
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = crate::router(app.clone()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

fn single<'a>(
    rows: &'a [serde_json::Value],
    kind: &str,
    device: Option<&str>,
) -> &'a serde_json::Value {
    let found: Vec<_> = rows
        .iter()
        .filter(|row| row["kind"] == kind && device.is_none_or(|d| row["device_id"] == d))
        .collect();
    assert_eq!(found.len(), 1, "{kind} の行が 1 つでない: {rows:?}");
    found[0]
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
    let expected_received: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(
        "SELECT max(ingest_time) FROM core.event WHERE user_id=$1 AND device_id=$2 AND logical_source='c01-location'",
    )
    .bind(user)
    .bind("phone-a")
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let report = last_received_report(&app.pool, "2026-12-15T10:00:00Z".parse().unwrap())
        .await
        .unwrap();
    let record = report
        .iter()
        .find(|row| {
            row["kind"] == "record"
                && row["user_id"] == user.to_string()
                && row["device_id"] == "phone-a"
                && row["logical_source"] == "c01-location"
        })
        .unwrap();
    let actual_received: chrono::DateTime<chrono::Utc> = record["last_received_at"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(actual_received, expected_received);
    let actual_created: chrono::DateTime<chrono::Utc> =
        record["last_created_at"].as_str().unwrap().parse().unwrap();
    let expected_created: chrono::DateTime<chrono::Utc> = "2026-12-15T09:57:00Z".parse().unwrap();
    assert_eq!(actual_created, expected_created);
    assert_eq!(
        report
            .iter()
            .filter(|row| row["kind"] == "status" && row["user_id"] == user.to_string())
            .count(),
        1
    );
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
    let heartbeat_source = testdb::source_of_kind(&app.pool, "st64-heartbeat", "none").await;
    let (status, _) = crate::heartbeat_post(
        State(app.clone()),
        auth(),
        Json(serde_json::json!([{
            "id": uuid::Uuid::new_v4(), "user_id": user,
            "logical_source": heartbeat_source, "device_id": "phone-a",
            "emitted_at": "2026-12-15T09:59:00Z", "capturable": true,
            "attempts": 1, "successes": 1, "raw": "{}"
        }])),
    )
    .await
    .unwrap();
    assert_eq!(status, StatusCode::OK);
    let rows = report_for(&app, user).await;
    assert!(rows.iter().any(|row| row["kind"] == "record"));
    assert!(rows.iter().any(|row| row["kind"] == "heartbeat"));
    assert_eq!(rows.iter().filter(|row| row["kind"] == "status").count(), 1);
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

// Scenario: 位置の最も新しい記録が 10 分 1 秒前なら、まだ
#[tokio::test]
async fn st64_last_received_ten_minutes_one_second_not_caught_up() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:49:59Z").await;
    assert_eq!(status_for(&statuses(&app).await, u, "phone-a"), "まだ");
    // 分の切り捨てで比べると 10 分 59 秒前まで追いついたになる（review/code.md R1）
    let v = uuid::Uuid::new_v4();
    location(&app, v, "phone-a", "2026-12-15T09:49:01Z").await;
    assert_eq!(status_for(&statuses(&app).await, v, "phone-a"), "まだ");
}

// Scenario: 今より 1 分を越えて先に作られた位置の記録しか無ければ、判定できない
#[tokio::test]
async fn st64_last_received_only_future_created_cannot_judge() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2027-06-01T00:00:00Z").await;
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "判定できない"
    );
    // 1 分 1 秒先（1 分を越えて先）
    let v = uuid::Uuid::new_v4();
    location(&app, v, "phone-a", "2026-12-15T10:01:01Z").await;
    assert_eq!(
        status_for(&statuses(&app).await, v, "phone-a"),
        "判定できない"
    );
}

// Scenario: 時計の進む前の古い位置と、今より 1 分を越えて先に作られた位置の両方があれば、判定は まだ で、位置の行の今からの分は 先
// 本人の携帯は時計が進む前の履歴を持つので、`判定できない` でなくこの形になる（review/code.md R44。手順書の §4 の 4）
#[tokio::test]
async fn st64_last_received_old_and_future_positions_not_caught_up_and_saki() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:30:00Z").await;
    location(&app, u, "phone-a", "2027-06-01T00:00:00Z").await;
    assert_eq!(status_for(&statuses(&app).await, u, "phone-a"), "まだ");
    let rows = report_for(&app, u).await;
    let record = rows
        .iter()
        .find(|row| row["kind"] == "record" && row["logical_source"] == "c01-location")
        .unwrap_or_else(|| panic!("位置の行が無い: {rows:?}"));
    assert_eq!(record["minutes_ago"], "先");
}

// Scenario: 今より 1 分を越えて先に作られた位置の記録があっても、時計を直した後に届いた位置で追いついた
#[tokio::test]
async fn st64_last_received_catches_up_after_clock_fixed() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    // 届いた時刻（`core.event.ingest_time`）は取り込みの後に書き換えられないので、
    // 試験の中で値を固定して直に入れる（半年先の記録は 30 分前、直した後の位置は 2 分前）
    for (created, received) in [
        ("2027-06-01T00:00:00Z", "2026-12-15T09:30:00Z"),
        ("2026-12-15T09:57:00Z", "2026-12-15T09:58:00Z"),
    ] {
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
                schema_version, content_hash, raw, payload, ingest_time)
             VALUES (gen_random_uuid(), $1, 'c01-location', 'phone-a', 'collected', $2::timestamptz,
                     540, 'Asia/Tokyo', 1, md5($2 || $1::text), '{\"location\":true}', '{}'::jsonb,
                     $3::timestamptz)",
        )
        .bind(u)
        .bind(created)
        .bind(received)
        .execute(&app.pool)
        .await
        .unwrap();
    }
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "追いついた"
    );
}

// Scenario: 作られた時刻が今より 1 分先までの位置の記録は、判定に使う
#[tokio::test]
async fn st64_last_received_one_minute_ahead_is_used() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T10:01:00Z").await;
    assert_eq!(
        status_for(&statuses(&app).await, u, "phone-a"),
        "追いついた"
    );
}

// Scenario: 今より 1 分を越えて先に作られた記録の今からの分は、先と出す
#[tokio::test]
async fn st64_last_received_far_future_minutes_ago_is_saki() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T10:01:01Z").await;
    let rows = report_for(&app, u).await;
    assert_eq!(
        single(&rows, "record", Some("phone-a"))["minutes_ago"],
        "先"
    );
}

// Scenario: 作られた時刻が今より 1 分先までの記録の今からの分は、0 と出す
#[tokio::test]
async fn st64_last_received_within_one_minute_ahead_minutes_ago_is_zero() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T10:00:30Z").await;
    let rows = report_for(&app, u).await;
    let minutes = &single(&rows, "record", Some("phone-a"))["minutes_ago"];
    assert!(minutes.is_number());
    assert_eq!(minutes, 0);
}

// Scenario: 位置の最も新しい記録が 10 分以内に作られていても、届いてから 10 分を越えていれば、まだ
#[tokio::test]
async fn st64_last_received_stale_arrival_not_caught_up() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    // 時計が 15 分進んだ端末が 1 件送って、送るのをやめた（届いた時刻は本物の時計）
    let real = chrono::Utc::now();
    let created = real + chrono::Duration::minutes(15);
    location(&app, u, "phone-a", &created.to_rfc3339()).await;
    let later = real + chrono::Duration::minutes(20);
    let status = last_received_report(&app.pool, later)
        .await
        .unwrap()
        .into_iter()
        .find(|row| {
            row["kind"] == "status"
                && row["user_id"] == u.to_string()
                && row["device_id"] == "phone-a"
        })
        .unwrap();
    assert_eq!(status["status"], "まだ");
    // 届いた時刻の条件だけを変えた対（作られた時刻はどちらも 5 分前）
    let now: chrono::DateTime<chrono::Utc> = "2026-12-15T10:00:00Z".parse().unwrap();
    let five = now - chrono::Duration::minutes(5);
    assert_eq!(
        crate::last_received_position_status(now, five, five),
        "追いついた"
    );
    assert_eq!(
        crate::last_received_position_status(now, five, now - chrono::Duration::seconds(601)),
        "まだ"
    );
    assert_eq!(
        crate::last_received_position_status(now, five, now - chrono::Duration::minutes(10)),
        "追いついた"
    );
}

async fn blocked_at(
    app: &App,
    user: uuid::Uuid,
    device: Option<&str>,
    endpoint: &str,
    reason: &str,
    created_at: &str,
) {
    let mut item = serde_json::json!({"user_id":user,"id":uuid::Uuid::new_v4(),"device_id":device,"logical_source":"c01-location","raw":"{}"});
    // 端末が作った時刻は、エンドポイントごとの欄で届く
    let field = match endpoint {
        "ingest" => "event_time",
        "heartbeat" => "emitted_at",
        "drops" => "created_at",
        "media_missing" => "noticed_at",
        other => panic!("未知のエンドポイント {other}"),
    };
    item[field] = serde_json::json!(created_at);
    track(&app.pool, endpoint, &item, false, Some(reason))
        .await
        .unwrap();
}

async fn blocked(app: &App, user: uuid::Uuid, device: Option<&str>, endpoint: &str, reason: &str) {
    blocked_at(app, user, device, endpoint, reason, "2026-12-15T08:00:00Z").await;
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
    let bad = serde_json::json!([{
        "user_id":u, "id":x["id"], "logical_source":"unknown-source",
        "external_id":null, "device_id":"phone-a", "origin":"collected",
        "event_time":"2026-12-15T08:00:00Z", "tz_offset_min":540,
        "tz_id":"Asia/Tokyo", "schema_version":1, "raw":"{}", "payload":{}
    }]);
    let good = serde_json::json!([{
        "user_id":u, "id":x["id"], "logical_source":testdb::source_of_kind(&app.pool, "st64-accept-blocker", "none").await,
        "external_id":null, "device_id":"phone-a", "origin":"collected",
        "event_time":"2026-12-15T09:57:00Z", "tz_offset_min":540,
        "tz_id":"Asia/Tokyo", "schema_version":1, "raw":"{}", "payload":{}
    }]);
    let (_, Json(rejected)): (StatusCode, Json<Vec<IngestResult>>) =
        ingest(State(app.clone()), auth(), Json(bad)).await.unwrap();
    assert!(!rejected[0].accepted);
    let (_, Json(accepted)): (StatusCode, Json<Vec<IngestResult>>) =
        ingest(State(app.clone()), auth(), Json(good))
            .await
            .unwrap();
    assert!(accepted[0].accepted);
    assert_eq!(
        report_for(&app, u)
            .await
            .iter()
            .filter(|row| row["kind"] == "rejected")
            .count(),
        0
    );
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
        if endpoint == "media_missing" {
            reject_media_missing(&app, u, "phone-a").await;
        } else {
            blocked(&app, u, Some("phone-a"), endpoint, "malformed").await;
        }
        let rows = report_for(&app, u).await;
        assert!(rows
            .iter()
            .any(|row| { row["kind"] == "rejected" && row["endpoint"] == endpoint }));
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
    let rows = report_for(&app, u).await;
    assert_eq!(single(&rows, "判定に入れない控え", None)["count"], 1);
    assert_eq!(single(&rows, "rejected_total", Some("phone-a"))["count"], 0);
    assert!(!rows.iter().any(|row| row["kind"] == "rejected"));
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
    let rows = report_for(&app, u).await;
    assert_eq!(single(&rows, "判定に入れない控え", None)["count"], 1);
    assert_eq!(single(&rows, "rejected_total", Some("phone-a"))["count"], 0);
    assert!(!rows.iter().any(|row| row["kind"] == "rejected"));
    assert_eq!(rows.iter().filter(|row| row["kind"] == "status").count(), 1);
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
    blocked_at(
        &app,
        u,
        Some("phone-a"),
        "ingest",
        "unknown_source",
        "2026-12-10T10:00:00Z",
    )
    .await;
    blocked_at(
        &app,
        u,
        Some("phone-a"),
        "ingest",
        "unknown_source",
        "2026-11-25T10:00:00Z",
    )
    .await;
    blocked_at(
        &app,
        u,
        Some("phone-a"),
        "heartbeat",
        "malformed",
        "2026-12-15T09:00:00Z",
    )
    .await;
    let report = last_received_report(&app.pool, "2026-12-15T10:00:00Z".parse().unwrap())
        .await
        .unwrap();
    let rejected: Vec<_> = report
        .iter()
        .filter(|row| {
            row["kind"] == "rejected"
                && row["device_id"] == "phone-a"
                && row["user_id"] == u.to_string()
        })
        .collect();
    let breakdown: std::collections::BTreeSet<(String, String, i64)> = rejected
        .iter()
        .map(|row| {
            (
                row["endpoint"].as_str().unwrap().to_owned(),
                row["reason"].as_str().unwrap().to_owned(),
                row["count"].as_i64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        breakdown,
        [
            ("heartbeat".to_owned(), "malformed".to_owned(), 1),
            ("ingest".to_owned(), "unknown_source".to_owned(), 2),
        ]
        .into_iter()
        .collect()
    );
    let mine: Vec<serde_json::Value> = report
        .iter()
        .filter(|row| row["user_id"] == u.to_string())
        .cloned()
        .collect();
    let total = single(&mine, "rejected_total", Some("phone-a"));
    assert_eq!(total["count"], 3);
    let oldest: chrono::DateTime<chrono::Utc> = total["oldest_created_at"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    // 今（12/15 10:00）から 20 日前
    assert_eq!(
        oldest,
        "2026-11-25T10:00:00Z"
            .parse::<chrono::DateTime<chrono::Utc>>()
            .unwrap()
    );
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
    // GIVEN: 受け付け済みの原本の欠けの報告
    let mut missing =
        crate::media_missing_tests::report(u, &crate::media_missing_tests::sha(), "vanished");
    missing["device_id"] = serde_json::json!("phone-a");
    missing["noticed_at"] = serde_json::json!("2026-12-15T09:59:00Z");
    let (status, results) =
        crate::media_missing_tests::post(&app, serde_json::json!([missing]), true).await;
    assert_eq!(status, StatusCode::OK);
    assert!(results[0].accepted);
    let stored: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.media_missing WHERE user_id=$1")
            .bind(u)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(stored, 1);
    let rows = report_for(&app, u).await;
    // THEN: 出るのは位置の記録の行・控えの件数の行・判定の行だけ（欠けの報告の時刻の行は無い）
    let kinds: Vec<&str> = rows
        .iter()
        .map(|row| row["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        vec!["record", "rejected_total", "status"],
        "{rows:?}"
    );
    assert_eq!(
        single(&rows, "record", Some("phone-a"))["logical_source"],
        "c01-location"
    );
    assert!(!rows
        .iter()
        .any(|row| row.to_string().contains("2026-12-15T09:59:00")));
    // 判定は位置の時刻で決まる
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
    let db = testdb::isolated_with_app().await;
    let app = App::for_test(db.app.clone(), TOKEN);
    let u = uuid::Uuid::new_v4();
    location(&app, u, "phone-a", "2026-12-15T09:57:00Z").await;
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM core.access_log")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let event_before: i64 = sqlx::query_scalar("SELECT count(*) FROM core.event WHERE user_id=$1")
        .bind(u)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let rejected_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.rejected_item WHERE user_id=$1")
            .bind(u)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let report = last_received_report(&app.pool, "2026-12-15T10:00:00Z".parse().unwrap())
        .await
        .unwrap();
    assert!(report.iter().any(|row| row["kind"] == "record"));
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM core.access_log")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
    assert_eq!(
        event_before,
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.event WHERE user_id=$1")
            .bind(u)
            .fetch_one(&app.pool)
            .await
            .unwrap()
    );
    assert_eq!(
        rejected_before,
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.rejected_item WHERE user_id=$1")
            .bind(u)
            .fetch_one(&app.pool)
            .await
            .unwrap()
    );
}
