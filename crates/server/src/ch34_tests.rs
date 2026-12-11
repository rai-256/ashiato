// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! CH34: `/ingest` の本文の上限を明示し、ちょうどは通り +1 バイトは 413 になることを確かめる。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use tower::ServiceExt as _;

use super::*;
use crate::contract_version::{CONTRACT_HEADER, CONTRACT_VERSION};
use crate::ingest::INGEST_BODY_LIMIT_BYTES;
use crate::testdb;

const TOKEN: &str = "test-token-0123456789abcdef";

/// 資格情報と受け付ける版の見出しを付けて `/ingest` へ `len` バイトの本文を送る。
async fn post_bytes(app: &App, len: usize) -> StatusCode {
    let req = Request::builder()
        .method(Method::POST)
        .uri("/ingest")
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .header(CONTRACT_HEADER, CONTRACT_VERSION.to_string())
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(vec![b' '; len]))
        .unwrap();
    router(app.clone()).oneshot(req).await.unwrap().status()
}

async fn event_rows(app: &App) -> i64 {
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM core.event")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    n
}

#[tokio::test]
async fn ch34_body_at_limit_is_not_refused_for_size() {
    // Scenario: 上限ちょうどの本文は、大きさを理由に拒否されない
    let app = App::for_test(testdb::pool().await, TOKEN);
    let status = post_bytes(&app, INGEST_BODY_LIMIT_BYTES).await;
    assert_ne!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn ch34_body_over_limit_is_413_and_stores_nothing() {
    // Scenario: 上限を 1 バイト超える本文は 413 になる
    // 行数は回の database の全体を数えるので、並んで走る試験の書き込みと混ざらないよう、この試験だけの写しで見る。
    let db = testdb::isolated().await;
    let app = App::for_test(db.pool().await, TOKEN);
    let before = event_rows(&app).await;
    let status = post_bytes(&app, INGEST_BODY_LIMIT_BYTES + 1).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(event_rows(&app).await, before);
}

#[test]
fn ch34_limit_constant_matches_shared_material() {
    let material: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/contracts/ingest-limits.json")).unwrap();
    assert_eq!(
        material["ingest_body_limit_bytes"].as_u64().unwrap(),
        INGEST_BODY_LIMIT_BYTES as u64
    );
}

/// 生成する API の契約に、`/ingest` の 413 が載っている（収集アプリは 413 を決まった応答として扱う。review/code.md R27）。
#[test]
fn ch34_openapi_lists_413_for_ingest() {
    use utoipa::OpenApi as _;
    let doc = serde_json::to_value(crate::ApiDoc::openapi()).unwrap();
    assert!(
        doc["paths"]["/ingest"]["post"]["responses"]["413"].is_object(),
        "{}",
        doc["paths"]["/ingest"]["post"]["responses"]
    );
}
