//! 本体の `GET /question-set`（ST27 / D11（仮））。
#![allow(clippy::unwrap_used)]

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use chrono::{Duration, Utc};
use http_body_util::BodyExt as _;
use serde_json::{json, Value};
use tower::ServiceExt as _;
use uuid::Uuid;

use crate::{
    satellite_authn_tests::{login, seed_credential, seed_satellite},
    testdb, App,
};

const API_TOKEN: &str = "test-token-0123456789abcdef";

struct Ctx {
    _db: testdb::TestDb,
    pool: sqlx::PgPool,
    app: App,
    cookie: String,
}

impl Ctx {
    async fn new() -> Self {
        let db = testdb::isolated().await;
        let pool = db.pool().await;
        let app = App::for_test(pool.clone(), API_TOKEN);
        let cookie = login(&app, app.web_password_for_test()).await;
        Self {
            _db: db,
            pool,
            app,
            cookie,
        }
    }

    async fn get(&self, headers: &[(&str, &str)]) -> (StatusCode, Value) {
        let mut request = Request::builder().method(Method::GET).uri("/question-set");
        request = request.header(
            header::COOKIE,
            format!("{}={}", crate::web_session::COOKIE_NAME, self.cookie),
        );
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let response = crate::router(self.app.clone())
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&body)
                .unwrap_or_else(|_| json!(String::from_utf8_lossy(&body).to_string())),
        )
    }

    async fn source(&self, prefix: &str, kind: &str) -> String {
        let source = testdb::source(&self.pool, prefix, 21_600).await;
        sqlx::query("UPDATE core.source SET kind_id = (SELECT id FROM core.data_kind WHERE name = $2) WHERE logical_source = $1")
            .bind(&source).bind(kind).execute(&self.pool).await.unwrap();
        source
    }

    async fn event(&self, source: &str, at: chrono::DateTime<Utc>) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.event (id,user_id,logical_source,origin,event_time,tz_offset_min,tz_id,schema_version,content_hash,raw,payload) VALUES ($1,$2,$3,'collected',$4,0,'UTC',1,$5,'{}','{}')")
            .bind(id).bind(Uuid::nil()).bind(source).bind(at).bind(id.to_string()).execute(&self.pool).await.unwrap();
        id
    }
}

// Scenario: 記録のある種類と無い種類で、問いごとに揃っているかが返る
#[tokio::test]
async fn st27_question_set_collected_kinds_are_reported() {
    let c = Ctx::new().await;
    for (prefix, kind) in [
        ("stay", "stay"),
        ("place", "place"),
        ("feeling", "subjective"),
    ] {
        let source = c.source(prefix, kind).await;
        c.event(&source, Utc::now()).await;
    }
    let (status, body) = c.get(&[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["window_days"], 365);
    assert_eq!(body["questions"][0]["complete"], true);
    assert_eq!(body["questions"][3]["complete"], false);
    assert_eq!(body["questions"][3]["kinds"][3]["collected"], false);
}

// Scenario: 365 日より前の記録と消した記録は、揃っているに数えない
#[tokio::test]
async fn st27_question_set_ignores_old_and_deleted_events() {
    let c = Ctx::new().await;
    let health = c.source("health", "health").await;
    c.event(&health, Utc::now() - Duration::days(400)).await;
    let person = c.source("person", "person").await;
    let deleted = c.event(&person, Utc::now() - Duration::days(10)).await;
    sqlx::query("UPDATE core.event SET deleted_at = now() WHERE id = $1")
        .bind(deleted)
        .execute(&c.pool)
        .await
        .unwrap();
    let (_, body) = c.get(&[]).await;
    assert_eq!(body["questions"][8]["kinds"][0]["collected"], false);
    assert_eq!(body["questions"][5]["kinds"][0]["collected"], false);
}

// Scenario: AI ごとの承認が種類ごとに返る
#[tokio::test]
async fn st27_question_set_reports_external_and_local_approval() {
    let c = Ctx::new().await;
    let (satellite, identifier) = seed_satellite(&c.pool).await;
    let (credential, _) = seed_credential(&c.pool, satellite, &identifier, Utc::now()).await;
    for (kind, sat) in [("stay", satellite), ("subjective", satellite)] {
        sqlx::query("INSERT INTO core.satellite_approval (id,user_id,satellite_id,kind_id,direction,granted_at,initial) SELECT $1,$2,$3,id,'read',now(),false FROM core.data_kind WHERE name=$4")
            .bind(Uuid::new_v4()).bind(Uuid::nil()).bind(sat).bind(kind).execute(&c.pool).await.unwrap();
    }
    let (_, body) = c.get(&[]).await;
    assert_eq!(body["questions"][0]["kinds"][0]["kind"], "stay");
    assert_eq!(
        body["questions"][0]["kinds"][0]["approved"]["external_ai"],
        true
    );
    assert_eq!(
        body["questions"][0]["kinds"][0]["approved"]["local_ai"],
        true
    );
    assert_eq!(body["questions"][0]["kinds"][2]["kind"], "subjective");
    assert_eq!(
        body["questions"][0]["kinds"][2]["approved"]["external_ai"],
        false
    );
    assert_eq!(
        body["questions"][0]["kinds"][2]["approved"]["local_ai"],
        true
    );
    let _ = credential;
}

// Scenario: 本文に件数と時刻を持たない
#[tokio::test]
async fn st27_question_set_body_has_no_counts_or_timestamps() {
    let c = Ctx::new().await;
    let source = c.source("stay-count", "stay").await;
    for _ in 0..7 {
        c.event(&source, Utc::now()).await;
    }
    let (_, body) = c.get(&[]).await;
    let text = body.to_string();
    assert!(!text.contains("2026-") && !text.contains("\"7\""));
}

// Scenario: 衛星の資格情報では、揃っているかのエンドポイントは通らない
#[tokio::test]
async fn st27_question_set_rejects_satellite_credential() {
    let c = Ctx::new().await;
    let (satellite, identifier) = seed_satellite(&c.pool).await;
    let (_, credential) = seed_credential(&c.pool, satellite, &identifier, Utc::now()).await;
    let (status, body) = c
        .get(&[("authorization", &format!("Bearer {credential}"))])
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(!body.to_string().contains("QS-"));
}

// Scenario: ログインの印の無いリクエストと API キーでは、揃っているかのエンドポイントは通らない
#[tokio::test]
async fn st27_question_set_rejects_missing_cookie_and_api_key() {
    let c = Ctx::new().await;
    let response = crate::router(c.app.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/question-set")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let (status, body) = c
        .get(&[("authorization", &format!("Bearer {API_TOKEN}"))])
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(!body.to_string().contains("QS-"));
}

// Scenario: 揃っているかのエンドポイントを読むと、読み出しの記録に残る
#[tokio::test]
async fn st27_question_set_is_recorded_in_access_log() {
    let c = Ctx::new().await;
    let before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.access_log WHERE route='/question-set'")
            .fetch_one(&c.pool)
            .await
            .unwrap();
    assert_eq!(c.get(&[]).await.0, StatusCode::OK);
    let after: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.access_log WHERE route='/question-set'")
            .fetch_one(&c.pool)
            .await
            .unwrap();
    assert_eq!(after, before + 1);
}

#[tokio::test]
async fn st27_question_set_has_ten_questions() {
    let c = Ctx::new().await;
    let (_, body) = c.get(&[]).await;
    assert_eq!(body["questions"].as_array().unwrap().len(), 10);
}

#[tokio::test]
async fn st27_question_set_uses_spec_question_ids() {
    let c = Ctx::new().await;
    let (_, body) = c.get(&[]).await;
    let ids: Vec<_> = body["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, (1..=10).map(|i| format!("QS-{i}")).collect::<Vec<_>>());
}

#[tokio::test]
async fn st27_question_set_reassignment_follows_current_source_kind() {
    let c = Ctx::new().await;
    let source = c.source("reassign", "stay").await;
    c.event(&source, Utc::now()).await;
    sqlx::query("UPDATE core.source SET kind_id=(SELECT id FROM core.data_kind WHERE name='photo') WHERE logical_source=$1").bind(&source).execute(&c.pool).await.unwrap();
    let (_, body) = c.get(&[]).await;
    assert_eq!(body["questions"][3]["kinds"][3]["collected"], true);
    assert_eq!(body["questions"][0]["kinds"][0]["collected"], false);
}

#[tokio::test]
async fn st27_question_set_revoked_approval_is_false() {
    let c = Ctx::new().await;
    sqlx::query(
        "UPDATE core.satellite_approval a SET revoked_at=now(), revoked_reason='person'
           FROM core.satellite s, core.data_kind k
          WHERE a.satellite_id=s.id AND a.kind_id=k.id
            AND s.identifier='ashiato.ai-local' AND k.name='stay'
            AND a.direction='read' AND a.revoked_at IS NULL",
    )
    .execute(&c.pool)
    .await
    .unwrap();
    let (_, body) = c.get(&[]).await;
    assert_eq!(
        body["questions"][0]["kinds"][0]["approved"]["local_ai"],
        false
    );
}
