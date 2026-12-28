#![allow(clippy::unwrap_used)]

use crate::rejected_item::{track, PERMANENT_ERRORS};
use crate::App;
use axum::body::Body;
use axum::http::header;
use axum::http::StatusCode;
use axum::http::{Method, Request};
use serde_json::json;
use tower::ServiceExt as _;

/// 控えの行: エンドポイント・端末・送った id・端末が作った時刻・理由・回数
type RejectedRow = (
    String,
    Option<String>,
    Option<uuid::Uuid>,
    Option<chrono::DateTime<chrono::Utc>>,
    String,
    i64,
);
/// 控えの行: 論理ソース・端末・端末が作った時刻・理由
type KeptRow = (
    String,
    Option<String>,
    Option<chrono::DateTime<chrono::Utc>>,
    Option<String>,
);

fn item(user: uuid::Uuid, id: &str) -> serde_json::Value {
    json!({"user_id":user,"id":id,"device_id":"device-a","logical_source":"c01-location","raw":"{\"v\":1}","created_at":"2026-12-14T01:00:00Z"})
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

async fn post_ingest(app: &App, body: serde_json::Value) -> (StatusCode, Vec<serde_json::Value>) {
    post_results(app, "/ingest", body).await
}

async fn post_endpoint(app: &App, endpoint: &str, body: serde_json::Value) -> StatusCode {
    let path = if endpoint == "media_missing" {
        "media/missing"
    } else {
        endpoint
    };
    let request = Request::builder()
        .method(Method::POST)
        .uri(format!("/{path}"))
        .header("content-type", "application/json")
        .header("authorization", "Bearer test-token-0123456789abcdef")
        .body(Body::from(body.to_string()))
        .unwrap();
    crate::router(app.clone())
        .oneshot(request)
        .await
        .unwrap()
        .status()
}

async fn install_rejected_item_failure(pool: &sqlx::PgPool, operation: &str) -> String {
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    let function = format!("st64_rejected_fail_{suffix}");
    let trigger = format!("st64_rejected_trigger_{suffix}");
    sqlx::query(&format!(
        "CREATE FUNCTION {function}() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'st64 injected {operation} failure'; END; $$"
    ))
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(&format!(
        "CREATE TRIGGER {trigger} BEFORE {operation} ON core.rejected_item FOR EACH ROW EXECUTE FUNCTION {function}()"
    ))
    .execute(pool)
    .await
    .unwrap();
    format!("{trigger}:{function}")
}

async fn remove_rejected_item_failure(pool: &sqlx::PgPool, names: &str) {
    let (trigger, function) = names.split_once(':').unwrap();
    sqlx::query(&format!("DROP TRIGGER {trigger} ON core.rejected_item"))
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(&format!("DROP FUNCTION {function}()"))
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
// Scenario: 携帯が残す理由で拒否した記録を控える
async fn st64_rejected_keeps_transient_record() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let id = uuid::Uuid::new_v4();
    let mut x = ingest_item(u, id, "unknown-source");
    x["device_id"] = json!("phone-a");
    x["event_time"] = json!("2026-06-01T02:00:00Z");
    let (status, results) = post_ingest(&app, json!([x])).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["accepted"], json!(false));
    assert_eq!(results[0]["error"], json!("unknown_source"));
    // 控えの行の中身: エンドポイント・端末・送った id・記録の出来事の時刻・理由
    let rows: Vec<RejectedRow> = sqlx::query_as(
        "SELECT endpoint, device_id, sent_id, device_created_at, reason, rejection_count
           FROM core.rejected_item WHERE user_id=$1",
    )
    .bind(u)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        rows,
        vec![(
            "ingest".to_owned(),
            Some("phone-a".to_owned()),
            Some(id),
            Some("2026-06-01T02:00:00Z".parse().unwrap()),
            "unknown_source".to_owned(),
            1,
        )]
    );
    // 記録の中身は残らない: 控えの表に中身を持つ列が無く、記録の表にも入らない
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns
          WHERE table_schema='core' AND table_name='rejected_item' ORDER BY column_name",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert!(
        !columns
            .iter()
            .any(|c| ["raw", "payload", "body", "content"].contains(&c.as_str())),
        "控えの表が中身の列を持つ: {columns:?}"
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.event WHERE user_id=$1")
            .bind(u)
            .fetch_one(&app.pool)
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
// Scenario: 携帯が捨てる理由で拒否した記録は控えない
async fn st64_rejected_ignores_permanent_reason() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let (status, results) = post_ingest(&app, json!([{"user_id":u,"id":"not-a-uuid"}])).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!results[0]["accepted"].as_bool().unwrap());
    assert_eq!(count(&app.pool, u, "ingest").await, 0);
}

#[tokio::test]
// Scenario: 生存信号・破棄の報告・原本の欠けの報告は、どの理由で拒否しても控える
async fn st64_rejected_keeps_auxiliary_rejection() {
    let app = app().await;
    for (n, e) in ["heartbeat", "drops", "media_missing"]
        .into_iter()
        .enumerate()
    {
        let u = uuid::Uuid::new_v4();
        let id = format!("00000000-0000-0000-0000-{n:012}");
        assert_eq!(
            post_endpoint(&app, e, json!([{"user_id":u,"id":id}])).await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(count(&app.pool, u, e).await, 1);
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
    // GIVEN: 記録 1 件を理由 unknown_source で控えている
    let (status, first) = post_ingest(&app, json!([bad])).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(first[0]["error"], json!("unknown_source"));
    assert_eq!(count(&app.pool, u, "ingest").await, 1);
    // WHEN: 論理ソースを登録簿に足した後で、同じ id の記録をもう一度送る
    let (status, second) = post_ingest(&app, json!([good])).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second[0]["accepted"], json!(true));
    assert_eq!(second[0]["duplicate"], json!(false));
    // THEN: その控えの行は消える
    assert_eq!(count(&app.pool, u, "ingest").await, 0);
}

async fn post_results(
    app: &App,
    path: &str,
    body: serde_json::Value,
) -> (StatusCode, Vec<serde_json::Value>) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(path)
        .header("content-type", "application/json")
        .header("authorization", "Bearer test-token-0123456789abcdef")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = crate::router(app.clone()).oneshot(request).await.unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    (status, serde_json::from_slice(&body).unwrap_or_default())
}

#[tokio::test]
// Scenario: 重複として受け付けたときも、控えを消す
async fn st64_rejected_duplicate_heartbeat_deletes_record() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let source = crate::testdb::source(&app.pool, "st64-hb-dup", 21_600).await;
    let hb = json!({
        "id": uuid::Uuid::new_v4(), "user_id": u, "logical_source": source,
        "device_id": "phone-a", "emitted_at": "2026-06-01T02:00:00Z", "capturable": true,
        "blockers": [], "attempts": 6, "successes": 6, "raw": "{\"alive\":true}",
    });
    // GIVEN: 生存信号 1 件が格納済み
    let (status, first) = post_results(&app, "/heartbeat", json!([hb.clone()])).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first[0]["accepted"], json!(true));
    assert_eq!(first[0]["duplicate"], json!(false));
    // GIVEN: 同じ id の生存信号の控えが残っている
    track(&app.pool, "heartbeat", &hb, false, Some("malformed"))
        .await
        .unwrap();
    assert_eq!(count(&app.pool, u, "heartbeat").await, 1);
    // WHEN: 同じ生存信号をもう一度送り、重複として受け付けられる
    let (status, second) = post_results(&app, "/heartbeat", json!([hb])).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second[0]["accepted"], json!(true));
    assert_eq!(second[0]["duplicate"], json!(true));
    // THEN: その控えの行は消える
    assert_eq!(count(&app.pool, u, "heartbeat").await, 0);
}

#[tokio::test]
// Scenario: 重複として受け付けたときも、控えを消す
async fn st64_rejected_duplicate_acceptance_deletes_record() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let id = uuid::Uuid::new_v4();
    let source = crate::testdb::source_of_kind(&app.pool, "st64-ingest-dup", "none").await;
    let good = ingest_item(u, id, &source);
    // GIVEN: 記録 1 件が格納済み
    let (status, first) = post_ingest(&app, json!([good.clone()])).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first[0]["accepted"], json!(true));
    assert_eq!(first[0]["duplicate"], json!(false));
    // GIVEN: 同じ id の記録の控えが残っている
    track(&app.pool, "ingest", &good, false, Some("unknown_source"))
        .await
        .unwrap();
    assert_eq!(count(&app.pool, u, "ingest").await, 1);
    // WHEN: 同じ記録をもう一度送り、重複として受け付けられる
    let (status, second) = post_ingest(&app, json!([good])).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second[0]["accepted"], json!(true));
    assert_eq!(second[0]["duplicate"], json!(true));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.event WHERE user_id=$1 AND id=$2")
            .bind(u)
            .bind(id)
            .fetch_one(&app.pool)
            .await
            .unwrap(),
        1
    );
    // THEN: その控えの行は消える
    assert_eq!(count(&app.pool, u, "ingest").await, 0);
}

#[tokio::test]
// Scenario: 同じ 1 件をまた拒否しても、控えは 1 行のまま
async fn st64_rejected_duplicate_has_one_row() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let x = ingest_item(
        u,
        "00000000-0000-0000-0000-000000000004".parse().unwrap(),
        "unknown-source",
    );
    for _ in 0..2 {
        assert_eq!(
            post_ingest(&app, json!([x.clone()])).await.0,
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(count(&app.pool, u, "ingest").await, 1);
    let n: i64 =
        sqlx::query_scalar("SELECT rejection_count FROM core.rejected_item WHERE user_id=$1")
            .bind(u)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(n, 2);
}

#[tokio::test]
// Scenario: id の読めない拒否は内容のハッシュで控え、同じ内容をまた拒否しても 1 行のまま
async fn st64_rejected_unreadable_id_uses_content_hash() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let mut x = item(u, "not-a-uuid");
    x["raw"] = json!("same raw");
    post_ingest(&app, json!([x.clone()])).await;
    x["id"] = json!("also-not-a-uuid");
    post_ingest(&app, json!([x.clone()])).await;
    assert_eq!(count(&app.pool, u, "ingest").await, 2);
    x["id"] = json!("not-a-uuid");
    post_ingest(&app, json!([x])).await;
    assert_eq!(count(&app.pool, u, "ingest").await, 2);
}

#[tokio::test]
// Scenario: 端末の識別子の無い拒否は、端末の空の控えになる
async fn st64_rejected_missing_device_is_null() {
    let app = app().await;
    let u = uuid::Uuid::new_v4();
    let mut x = item(u, "00000000-0000-0000-0000-000000000005");
    x["device_id"] = json!(null);
    post_ingest(&app, json!([x])).await;
    let d: Option<String> =
        sqlx::query_scalar("SELECT device_id FROM core.rejected_item WHERE user_id=$1")
            .bind(u)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(d, None);
}

#[tokio::test]
// Scenario: 破棄の報告を受け付けても、記録の控えは消さない
async fn st64_rejected_drop_acceptance_does_not_delete_ingest() {
    let db = crate::testdb::isolated_with_app().await;
    let app = App::for_test(db.app.clone(), "test-token-0123456789abcdef");
    let u = uuid::Uuid::new_v4();
    // GIVEN: phone-a の c01-location の 6/1 02:00 の記録を unknown_field で控えている
    let mut x = ingest_item(
        u,
        "00000000-0000-0000-0000-000000000006".parse().unwrap(),
        "c01-location",
    );
    x["device_id"] = json!("phone-a");
    x["event_time"] = json!("2026-06-01T02:00:00Z");
    track(&app.pool, "ingest", &x, false, Some("unknown_field"))
        .await
        .unwrap();
    assert_eq!(count(&app.pool, u, "ingest").await, 1);
    // WHEN: 同じ端末・同じ論理ソース・範囲 01:00〜04:00（控えの時刻を含む）の破棄の報告を受け付ける
    let report = json!([{
        "id": uuid::Uuid::new_v4(), "user_id": u, "logical_source": "c01-location",
        "device_id": "phone-a", "reason": "age",
        "created_at": "2026-06-01T05:00:00Z", "count": 1,
        "range_start": "2026-06-01T01:00:00Z", "range_end": "2026-06-01T04:00:00Z",
        "hourly": [{"hour": "2026-06-01T02:00:00Z", "count": 1}], "raw": "drop-report"
    }]);
    assert_eq!(post_endpoint(&app, "drops", report).await, StatusCode::OK);
    // THEN: 6/1 02:00 の控えは残る
    let kept: Vec<KeptRow> = sqlx::query_as(
        "SELECT logical_source, device_id, device_created_at, reason
           FROM core.rejected_item WHERE user_id=$1 AND endpoint='ingest'",
    )
    .bind(u)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(
        kept,
        vec![(
            "c01-location".to_owned(),
            Some("phone-a".to_owned()),
            Some("2026-06-01T02:00:00Z".parse().unwrap()),
            Some("unknown_field".to_owned())
        )]
    );
    assert_eq!(count(&app.pool, u, "drops").await, 0);
}

#[tokio::test]
// Scenario: 要求全体を拒否したときは控えない
async fn st64_rejected_request_refusal_has_no_item_reason() {
    let db = crate::testdb::isolated_with_app().await;
    let app = App::for_test(db.app.clone(), "test-token-0123456789abcdef");
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM core.rejected_item")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let u = uuid::Uuid::new_v4();
    // 拒否されるはずの 1 件（API キーで 1 件として届けば控えになる形）
    let rejectable = json!([ingest_item(u, uuid::Uuid::new_v4(), "unknown-source")]);
    for path in ["/ingest", "/heartbeat", "/drops", "/media/missing"] {
        let send = |body: String, token: &str, extra: Option<(&'static str, &'static str)>| {
            let mut b = Request::builder()
                .method(Method::POST)
                .uri(path)
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {token}"));
            if let Some((k, v)) = extra {
                b = b.header(k, v);
            }
            let request = b.body(Body::from(body)).unwrap();
            let app = app.clone();
            async move { crate::router(app).oneshot(request).await.unwrap().status() }
        };
        let token = "test-token-0123456789abcdef";
        // 送信契約の版 2（知らない版）→ 426
        assert_eq!(
            send(
                rejectable.to_string(),
                token,
                Some(("Ashiato-Contract-Version", "2"))
            )
            .await,
            StatusCode::UPGRADE_REQUIRED,
            "{path}"
        );
        // API キーが合わない → 401
        assert_eq!(
            send(rejectable.to_string(), "wrong-token-0123456789abcdef", None).await,
            StatusCode::UNAUTHORIZED,
            "{path}"
        );
        // 本文が JSON の文字列・空の配列 → 400
        assert_eq!(
            send(json!("text").to_string(), token, None).await,
            StatusCode::BAD_REQUEST,
            "{path}"
        );
        assert_eq!(
            send(json!([]).to_string(), token, None).await,
            StatusCode::BAD_REQUEST,
            "{path}"
        );
    }
    // 大きさの上限を超える要求 → 413
    let mut big = ingest_item(u, uuid::Uuid::new_v4(), "unknown-source");
    big["raw"] = json!("x".repeat(crate::ingest::INGEST_BODY_LIMIT_BYTES + 1));
    let request = Request::builder()
        .method(Method::POST)
        .uri("/ingest")
        .header("content-type", "application/json")
        .header("authorization", "Bearer test-token-0123456789abcdef")
        .body(Body::from(json!([big]).to_string()))
        .unwrap();
    assert_eq!(
        crate::router(app.clone())
            .oneshot(request)
            .await
            .unwrap()
            .status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM core.rejected_item")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
}
#[tokio::test]
// Scenario: 画面のログインで届いた要求の拒否は控えない
async fn st64_rejected_web_request_is_not_an_item_reason() {
    let db = crate::testdb::isolated_with_app().await;
    let app = App::for_test(db.app.clone(), "test-token-0123456789abcdef");
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM core.rejected_item")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let u = uuid::Uuid::new_v4();
    let password = "st64-web-password-012345";
    let app = app.with_web_login(password, 0);
    let login = crate::satellite_authn_tests::login(&app, password).await;
    let request = Request::builder()
        .method(Method::POST)
        .uri("/ingest")
        .header("content-type", "application/json")
        .header(
            header::COOKIE,
            format!("{}={login}", crate::web_session::COOKIE_NAME),
        )
        .body(Body::from(
            json!([ingest_item(u, uuid::Uuid::new_v4(), "unknown-source")]).to_string(),
        ))
        .unwrap();
    let response = crate::router(app.clone()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = axum::body::to_bytes(response.into_body(), 1 << 20)
        .await
        .unwrap();
    let results: Vec<serde_json::Value> = serde_json::from_slice(&body).unwrap();
    // API キーで送れば控えになる理由（unknown_source）で拒否されたことを確かめてから、控えが無いことを見る
    assert_eq!(results[0]["accepted"], false);
    assert_eq!(results[0]["error"], "unknown_source");
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM core.rejected_item")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
}
#[tokio::test]
// Scenario: 控えを書けなければ、要求全体を 500 で返し、送り直すと揃う
async fn st64_rejected_write_failure_is_not_silently_accepted() {
    let db = crate::testdb::isolated_with_app().await;
    let app = App::for_test(db.app.clone(), "test-token-0123456789abcdef");
    let user = uuid::Uuid::new_v4();
    let source = crate::testdb::source_of_kind(&app.pool, "st64-write-failure", "none").await;
    let good_id = uuid::Uuid::new_v4();
    let body = json!([
        ingest_item(user, good_id, &source),
        ingest_item(user, uuid::Uuid::new_v4(), "unknown-source")
    ]);
    let trigger = install_rejected_item_failure(&db.owner, "INSERT").await;
    let (status, _) = post_ingest(&app, body.clone()).await;
    remove_rejected_item_failure(&db.owner, &trigger).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(count(&app.pool, user, "ingest").await, 0);
    // 同じ要求を送り直す
    let (retry_status, results) = post_ingest(&app, body).await;
    assert_eq!(retry_status, StatusCode::OK);
    assert_eq!(results[0]["accepted"], true);
    assert_eq!(results[1]["accepted"], false);
    assert_eq!(results[1]["error"], "unknown_source");
    assert_eq!(count(&app.pool, user, "ingest").await, 1);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.event WHERE user_id=$1 AND id=$2")
            .bind(user)
            .bind(good_id)
            .fetch_one(&app.pool)
            .await
            .unwrap(),
        1
    );
}
#[tokio::test]
// Scenario: 控えを消せなければ、要求全体を 500 で返し、その 1 件は格納しない
async fn st64_rejected_delete_failure_is_not_silently_accepted() {
    let db = crate::testdb::isolated_with_app().await;
    let app = App::for_test(db.app.clone(), "test-token-0123456789abcdef");
    let user = uuid::Uuid::new_v4();
    let x = item(user, "00000000-0000-0000-0000-000000000010");
    track(&app.pool, "ingest", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    let trigger = install_rejected_item_failure(&db.owner, "DELETE").await;
    let source = crate::testdb::source_of_kind(&app.pool, "st64-delete-failure", "none").await;
    let good = ingest_item(user, x["id"].as_str().unwrap().parse().unwrap(), &source);
    let (status, _) = post_ingest(&app, json!([good.clone()])).await;
    remove_rejected_item_failure(&db.owner, &trigger).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(count(&app.pool, user, "ingest").await, 1);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.event WHERE user_id=$1 AND id=$2")
            .bind(user)
            .bind(x["id"].as_str().unwrap().parse::<uuid::Uuid>().unwrap())
            .fetch_one(&app.pool)
            .await
            .unwrap(),
        0
    );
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
    let pool = crate::testdb::pool().await;
    let app = App::for_test(pool.clone(), "test-token-0123456789abcdef");
    let u = uuid::Uuid::new_v4();
    // GIVEN: phone-a の記録 1 件を unknown_source で控え、phone-a の別の記録（位置）が格納済み
    let mut rejected = ingest_item(u, uuid::Uuid::new_v4(), "unknown-source");
    rejected["device_id"] = json!("phone-a");
    let (_, results) = post_ingest(&app, json!([rejected])).await;
    assert_eq!(results[0]["error"], "unknown_source");
    assert_eq!(count(&app.pool, u, "ingest").await, 1);
    let mut stored = ingest_item(u, uuid::Uuid::new_v4(), "c01-location");
    stored["device_id"] = json!("phone-a");
    stored["event_time"] = json!("2026-12-15T01:30:00Z");
    stored["raw"] = json!(r#"{"lat":35.68,"lon":139.76,"acc_m":10}"#);
    stored["payload"] = json!({"lat":35.68,"lon":139.76,"acc_m":10});
    let (status, results) = post_ingest(&app, json!([stored.clone()])).await;
    assert_eq!(status, StatusCode::OK, "{results:?}");
    let stored_id: uuid::Uuid = stored["id"].as_str().unwrap().parse().unwrap();
    // WHEN: 本人がその期間の記録を消す（滞在を消して、本文ごと消す）
    let stay =
        crate::purge_tests::scene_stay(&pool, u, "2026-12-15T01:00:00Z", "2026-12-15T02:00:00Z")
            .await;
    crate::deletion::erase(&pool, stay, None).await.unwrap();
    crate::purge_tests::purge_now(&pool, stay).await;
    assert!(
        crate::purge_tests::emptied(&pool, stored_id).await,
        "消す操作が位置の記録まで届いていない"
    );
    // THEN: 控えの行は残る
    assert_eq!(count(&app.pool, u, "ingest").await, 1);
}

#[tokio::test]
// 端末の値に NUL があっても控えを書けて、束の全体を 500 にしない（review/code.md R37）。
// 正しい 1 件は受け付け、NUL を持つ 1 件は今までどおり 1 件の拒否として返り、控えは U+FFFD に置き換えて残る
async fn st64_rejected_nul_in_device_values_does_not_fail_the_batch() {
    let app = app().await;
    let user = uuid::Uuid::new_v4();
    let source = crate::testdb::source_of_kind(&app.pool, "st64-nul-source", "none").await;
    let good_id = uuid::Uuid::new_v4();
    let mut bad_source = ingest_item(user, uuid::Uuid::new_v4(), "unknown\u{0}source");
    bad_source["device_id"] = json!("phone-a");
    let mut bad_device = ingest_item(user, uuid::Uuid::new_v4(), "unknown-source");
    bad_device["device_id"] = json!("phone\u{0}a");
    let (status, results) = post_ingest(
        &app,
        json!([ingest_item(user, good_id, &source), bad_source, bad_device]),
    )
    .await;
    assert_ne!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(results.len(), 3);
    assert_eq!(results[0]["accepted"], true);
    assert_eq!(results[1]["accepted"], false);
    assert_eq!(results[2]["accepted"], false);
    let mut rows: Vec<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT logical_source, device_id FROM core.rejected_item WHERE user_id=$1 AND endpoint='ingest'",
    )
    .bind(user)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    rows.sort();
    assert_eq!(
        rows,
        vec![
            (
                Some("unknown-source".to_owned()),
                Some("phone\u{FFFD}a".to_owned())
            ),
            (
                Some("unknown\u{FFFD}source".to_owned()),
                Some("phone-a".to_owned())
            ),
        ]
    );
    // 生存信号の拒否（どの理由でも控える）でも同じ
    let heartbeat = json!([{"user_id": user, "id": "00000000-0000-0000-0000-000000000037", "device_id": "pc\u{0}b"}]);
    assert_ne!(
        post_endpoint(&app, "heartbeat", heartbeat).await,
        StatusCode::INTERNAL_SERVER_ERROR
    );
    assert_eq!(count(&app.pool, user, "heartbeat").await, 1);
}

#[tokio::test]
// 恒久でない理由で控えた記録が、後で携帯の捨てる理由で拒否されたら、控えを消す（review/code.md R42）。
// 携帯はその記録を捨てて送り直さないので、残すと端末が `まだ（断った記録が残っている）` のままになる
async fn st64_rejected_permanent_rejection_clears_earlier_record() {
    let app = app().await;
    for reason in PERMANENT_ERRORS {
        let user = uuid::Uuid::new_v4();
        let x = item(user, &uuid::Uuid::new_v4().to_string());
        track(&app.pool, "ingest", &x, false, Some("unknown_source"))
            .await
            .unwrap();
        assert_eq!(count(&app.pool, user, "ingest").await, 1);
        track(&app.pool, "ingest", &x, false, Some(reason))
            .await
            .unwrap();
        assert_eq!(count(&app.pool, user, "ingest").await, 0, "{reason}");
    }
    // 生存信号は携帯が捨てないので、同じ理由の名前でも控えを残す
    let user = uuid::Uuid::new_v4();
    let x = item(user, &uuid::Uuid::new_v4().to_string());
    track(&app.pool, "heartbeat", &x, false, Some("unknown_source"))
        .await
        .unwrap();
    track(&app.pool, "heartbeat", &x, false, Some("malformed"))
        .await
        .unwrap();
    assert_eq!(count(&app.pool, user, "heartbeat").await, 1);
}
