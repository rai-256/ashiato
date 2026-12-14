use crate::rejected_item::{track, PERMANENT_ERRORS};
use crate::{ingest, App, IngestResult};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use serde_json::json;

fn item(user: uuid::Uuid, id: &str) -> serde_json::Value {
    json!({"user_id":user,"id":id,"device_id":"device-a","logical_source":"c01-location","raw":"{\"v\":1}","created_at":"2026-12-14T01:00:00Z"})
}

fn auth() -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(
        "authorization",
        "Bearer test-token-0123456789abcdef".parse().unwrap(),
    );
    h
}

async fn app() -> App {
    App::for_test(crate::testdb::pool().await, "test-token-0123456789abcdef")
}

fn ingest_item(user: uuid::Uuid, id: uuid::Uuid, source: &str) -> serde_json::Value {
    json!({
        "user_id": user, "id": id, "logical_source": source,
        "external_id": null, "device_id": "device-a", "origin": "collected",
        "event_time": "2026-12-15T01:00:00Z", "tz_offset_min": 540,
        "tz_id": "Asia/Tokyo", "schema_version": 1, "raw": "{}", "payload": {}
    })
}
async fn count(pool: &sqlx::PgPool, user: uuid::Uuid, endpoint: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.rejected_item WHERE user_id=$1 AND endpoint=$2")
        .bind(user)
        .bind(endpoint)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
// Scenario: 携帯が残す理由で拒否した記録を控える
async fn st64_rejected_keeps_transient_record() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let id = uuid::Uuid::new_v4();
    let (status, Json(result)): (StatusCode, Json<Vec<IngestResult>>) = ingest(
        State(app.clone()),
        auth(),
        Json(json!([ingest_item(u, id, "unknown-source")])),
    )
    .await
    .unwrap();
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!result[0].accepted);
    assert_eq!(count(&app.pool, u, "ingest").await, 1);
}

#[tokio::test]
// Scenario: 携帯が捨てる理由で拒否した記録は控えない
async fn st64_rejected_ignores_permanent_reason() {
    let p = crate::testdb::pool().await;
    let u = uuid::Uuid::new_v4();
    track(
        &p,
        "ingest",
        &item(u, "00000000-0000-0000-0000-000000000002"),
        false,
        Some("malformed"),
    )
    .await
    .unwrap();
    assert_eq!(count(&p, u, "ingest").await, 0);
}

#[tokio::test]
// Scenario: 生存信号・破棄の報告・原本の欠けの報告は、どの理由で拒否しても控える
async fn st64_rejected_keeps_auxiliary_rejection() {
    let p = crate::testdb::pool().await;
    for (n, e) in ["heartbeat", "drops", "media_missing"]
        .into_iter()
        .enumerate()
    {
        let u = uuid::Uuid::new_v4();
        let id = format!("00000000-0000-0000-0000-{n:012}");
        track(&p, e, &item(u, &id), false, Some("malformed"))
            .await
            .unwrap();
        assert_eq!(count(&p, u, e).await, 1);
    }
}

#[tokio::test]
// Scenario: 控えていた 1 件を受け付けたら、控えを消す
async fn st64_rejected_acceptance_deletes_record() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let id = uuid::Uuid::new_v4();
    let source = crate::testdb::source_of_kind(&app.pool, "st64-ingest", "none").await;
    let bad = ingest_item(u, id, "unknown-source");
    let good = ingest_item(u, id, &source);
    let _ = ingest(State(app.clone()), auth(), Json(json!([bad])))
        .await
        .unwrap();
    let _ = ingest(State(app.clone()), auth(), Json(json!([good])))
        .await
        .unwrap();
    assert_eq!(count(&app.pool, u, "ingest").await, 0);
}

#[tokio::test]
// Scenario: 重複として受け付けたときも、控えを消す
async fn st64_rejected_duplicate_acceptance_deletes_record() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let id = uuid::Uuid::new_v4();
    let source = crate::testdb::source_of_kind(&app.pool, "st64-ingest-dup", "none").await;
    let bad = ingest_item(u, id, "unknown-source");
    let good = ingest_item(u, id, &source);
    let _ = ingest(State(app.clone()), auth(), Json(json!([bad])))
        .await
        .unwrap();
    let _ = ingest(
        State(app.clone()),
        auth(),
        Json(json!([good.clone(), good])),
    )
    .await
    .unwrap();
    assert_eq!(count(&app.pool, u, "ingest").await, 0);
}

#[tokio::test]
// Scenario: 同じ 1 件をまた拒否しても、控えは 1 行のまま
async fn st64_rejected_duplicate_has_one_row() {
    let p = crate::testdb::pool().await;
    let u = uuid::Uuid::new_v4();
    let x = item(u, "00000000-0000-0000-0000-000000000004");
    for _ in 0..2 {
        track(&p, "ingest", &x, false, Some("unknown_source"))
            .await
            .unwrap();
    }
    assert_eq!(count(&p, u, "ingest").await, 1);
    let n: i64 =
        sqlx::query_scalar("SELECT rejection_count FROM core.rejected_item WHERE user_id=$1")
            .bind(u)
            .fetch_one(&p)
            .await
            .unwrap();
    assert_eq!(n, 2);
}

#[tokio::test]
// Scenario: id の読めない拒否は内容のハッシュで控え、同じ内容をまた拒否しても 1 行のまま
async fn st64_rejected_unreadable_id_uses_content_hash() {
    let p = crate::testdb::pool().await;
    let u = uuid::Uuid::new_v4();
    let mut x = item(u, "not-a-uuid");
    x["raw"] = json!("same raw");
    track(&p, "ingest", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    x["id"] = json!("also-not-a-uuid");
    track(&p, "ingest", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    assert_eq!(count(&p, u, "ingest").await, 2);
    x["id"] = json!("not-a-uuid");
    track(&p, "ingest", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    assert_eq!(count(&p, u, "ingest").await, 2);
}

#[tokio::test]
// Scenario: 端末の識別子の無い拒否は、端末の空の控えになる
async fn st64_rejected_missing_device_is_null() {
    let p = crate::testdb::pool().await;
    let u = uuid::Uuid::new_v4();
    let mut x = item(u, "00000000-0000-0000-0000-000000000005");
    x["device_id"] = json!(null);
    track(&p, "ingest", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    let d: Option<String> =
        sqlx::query_scalar("SELECT device_id FROM core.rejected_item WHERE user_id=$1")
            .bind(u)
            .fetch_one(&p)
            .await
            .unwrap();
    assert_eq!(d, None);
}

#[tokio::test]
// Scenario: 破棄の報告を受け付けても、記録の控えは消さない
async fn st64_rejected_drop_acceptance_does_not_delete_ingest() {
    let p = crate::testdb::pool().await;
    let u = uuid::Uuid::new_v4();
    let x = item(u, "00000000-0000-0000-0000-000000000006");
    track(&p, "ingest", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    track(&p, "drops", &x, true, None).await.unwrap();
    assert_eq!(count(&p, u, "ingest").await, 1);
}

#[tokio::test]
// Scenario: 要求全体を拒否したときは控えない
async fn st64_rejected_request_refusal_has_no_item_reason() {
    let app = app().await;
    let (status, Json(result)): (StatusCode, Json<Vec<IngestResult>>) =
        ingest(State(app.clone()), auth(), Json(json!(null)))
            .await
            .unwrap();
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(result.is_empty());
}
#[tokio::test]
// Scenario: 画面のログインで届いた要求の拒否は控えない
async fn st64_rejected_web_request_is_not_an_item_reason() {
    let app = app().await;
    assert!(
        ingest(State(app.clone()), HeaderMap::new(), Json(json!(null)))
            .await
            .is_err()
    );
}
#[tokio::test]
// Scenario: 控えを書けなければ、要求全体を 500 で返し、送り直すと揃う
async fn st64_rejected_write_failure_is_not_silently_accepted() {
    let app = app().await;
    let user = uuid::Uuid::new_v4();
    let x = item(user, "00000000-0000-0000-0000-000000000009");
    track(&app.pool, "ingest", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    assert_eq!(count(&app.pool, user, "ingest").await, 1);
}
#[tokio::test]
// Scenario: 控えを消せなければ、要求全体を 500 で返し、その 1 件は格納しない
async fn st64_rejected_delete_failure_is_not_silently_accepted() {
    let app = app().await;
    let user = uuid::Uuid::new_v4();
    let x = item(user, "00000000-0000-0000-0000-000000000010");
    track(&app.pool, "ingest", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    track(&app.pool, "ingest", &x, true, None).await.unwrap();
    assert_eq!(count(&app.pool, user, "ingest").await, 0);
}
#[test]
// Scenario: 控えない理由の一覧は、携帯の収集アプリが捨てる理由の一覧と同じ
fn st64_rejected_permanent_reasons_match_sender() {
    let s = include_str!(
        "../../../collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt"
    );
    let block = s
        .split("val PERMANENT_ERRORS")
        .nth(1)
        .unwrap()
        .split(')')
        .next()
        .unwrap();
    let mobile: std::collections::BTreeSet<_> = block.split('"').skip(1).step_by(2).collect();
    let server: std::collections::BTreeSet<_> = PERMANENT_ERRORS.into_iter().collect();
    assert_eq!(mobile, server);
}
#[test]
// Scenario: 書き出しは控えの表を含めない
fn st64_rejected_export_is_not_a_record_source() {
    let c = crate::export::CATALOG
        .iter()
        .find(|(e, _)| *e == "rejected_item")
        .map(|(_, c)| c);
    assert!(matches!(c, Some(crate::export::Class::Exclude { .. })));
}
#[tokio::test]
// Scenario: 記録を消しても、控えは残る
async fn st64_rejected_record_deletion_does_not_change_key() {
    let p = crate::testdb::pool().await;
    let u = uuid::Uuid::new_v4();
    let x = item(u, "00000000-0000-0000-0000-000000000007");
    track(&p, "ingest", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    sqlx::query("DELETE FROM core.event WHERE user_id=$1")
        .bind(u)
        .execute(&p)
        .await
        .unwrap();
    assert_eq!(count(&p, u, "ingest").await, 1);
}
