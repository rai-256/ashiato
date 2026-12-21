// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! AI を衛星として扱い、本体に AI 専用の問い合わせ口が無いことを固定する試験。
#![allow(clippy::unwrap_used)]

use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt as _;
use uuid::Uuid;

use crate::router;
use crate::satellite_routes_tests::request;
use crate::st45_read_tests::{day_uri, ids, json_of, World};

const INTERNAL_OPENAPI: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/openapi.json");
const SATELLITE_OPENAPI: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/satellite-api/v1/openapi.json"
);

type SatelliteReadRequestRow = (i64, Uuid, Uuid, String, Vec<i16>, String, i32);

// Scenario: ローカル AI は、承認された主観の記録を衛星向けの API から読める
#[tokio::test]
async fn ch48_local_ai_reads_approved_subjective_records() {
    let w = World::new().await;
    let local = w.builtin("ashiato.ai-local").await;
    let source = w.source("subjective").await;
    let first = w
        .event(&source, "2026-11-10T09:00:00+09:00", json!({"note": "一"}))
        .await;
    let second = w
        .event(&source, "2026-11-10T10:00:00+09:00", json!({"note": "二"}))
        .await;

    let (status, body) = w.day(&local, "subjective").await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        ids(&json_of(&body)),
        [first.to_string(), second.to_string()]
    );
}

// Scenario: 「出さない」の印を付けた記録は、外部 AI にも返らない
#[tokio::test]
async fn ch48_external_ai_does_not_receive_withheld_records() {
    let w = World::new().await;
    let external = w.builtin("ashiato.ai-external").await;
    let source = w.source("location").await;
    let visible = w
        .event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;
    let withheld = w
        .event(&source, "2026-11-10T10:00:00+09:00", json!({}))
        .await;
    sqlx::query(
        "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span' WHERE id = $1",
    )
    .bind(withheld)
    .execute(&w.db.owner)
    .await
    .unwrap();

    let (status, body) = w.day(&external, "location").await;

    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&json_of(&body)), [visible.to_string()]);
}

// Scenario: AI の衛星が読んだ記録は、ほかの衛星と同じ台帳に残る
#[tokio::test]
async fn ch48_local_ai_read_records_are_in_the_satellite_ledger() {
    let w = World::new().await;
    let local = w.builtin("ashiato.ai-local").await;
    let source = w.source("location").await;
    let first = w
        .event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;
    let second = w
        .event(&source, "2026-11-10T10:00:00+09:00", json!({}))
        .await;

    let requests_before: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.satellite_read_request WHERE satellite_id = $1",
    )
    .bind(local.id)
    .fetch_one(&w.db.owner)
    .await
    .unwrap();
    let records_before: i64 = sqlx::query_scalar("SELECT count(*) FROM core.satellite_read_record")
        .fetch_one(&w.db.owner)
        .await
        .unwrap();

    let (status, body) = w.day(&local, "location").await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let mut request_rows: Vec<SatelliteReadRequestRow> = sqlx::query_as(
        "SELECT seq, satellite_id, credential_id, endpoint, kinds, result, returned
           FROM core.satellite_read_request WHERE satellite_id = $1 ORDER BY seq",
    )
    .bind(local.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(request_rows.len(), 1);
    assert_eq!(requests_before + 1, request_rows.len() as i64);
    let (request_seq, satellite_id, credential_id, endpoint, kinds, result, returned) =
        request_rows.pop().unwrap();
    let location_kind: i16 =
        sqlx::query_scalar("SELECT id FROM core.data_kind WHERE name = 'location'")
            .fetch_one(&w.db.owner)
            .await
            .unwrap();
    assert_eq!(
        (
            satellite_id,
            credential_id,
            endpoint,
            kinds,
            result,
            returned
        ),
        (
            local.id,
            local.credential,
            "/satellite/v1/records".into(),
            vec![location_kind],
            "ok".into(),
            2
        ),
    );
    let record_rows: Vec<(i64, Uuid)> = sqlx::query_as(
        "SELECT c.request_seq, c.event_id
           FROM core.satellite_read_record c
           JOIN core.satellite_read_request r ON r.seq = c.request_seq
          WHERE r.satellite_id = $1 ORDER BY c.ord",
    )
    .bind(local.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(record_rows.len(), 2);
    assert_eq!(records_before + 2, record_rows.len() as i64);
    assert!(record_rows.iter().all(|(seq, _)| *seq == request_seq));
    assert_eq!(
        record_rows.iter().map(|(_, id)| *id).collect::<Vec<_>>(),
        [first, second]
    );
}

// Scenario: 内部の API の契約にも衛星向けの契約にも、MCP のエンドポイントは無い
#[test]
fn ch48_internal_and_satellite_contracts_have_no_mcp_endpoint() {
    for path in ["docs/openapi.json", "docs/satellite-api/v1/openapi.json"] {
        let file = if path == "docs/openapi.json" {
            INTERNAL_OPENAPI
        } else {
            SATELLITE_OPENAPI
        };
        let doc: Value =
            serde_json::from_str(std::fs::read_to_string(file).unwrap().as_str()).unwrap();
        let paths = doc["paths"].as_object().unwrap();
        assert!(!paths.is_empty(), "{path} の paths が空");
        assert!(
            paths
                .keys()
                .all(|p| !p.to_ascii_lowercase().contains("mcp")),
            "{path}: {paths:?}"
        );
    }
}

// Scenario: AI の資格情報で MCP の URL パスを呼んでも、記録は返らない
#[tokio::test]
async fn ch48_mcp_paths_do_not_return_records_or_create_read_records() {
    let w = World::new().await;
    let external = w.builtin("ashiato.ai-external").await;
    let source = w.source("location").await;
    let event = w
        .event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM core.satellite_read_record")
        .fetch_one(&w.db.owner)
        .await
        .unwrap();

    for (method, path) in [
        (Method::GET, "/mcp"),
        (Method::POST, "/mcp"),
        (Method::GET, "/satellite/v1/mcp"),
        (Method::POST, "/satellite/v1/mcp"),
    ] {
        let uri = format!("{path}?{}", day_uri("location").split_once('?').unwrap().1);
        let response = router(w.app.clone())
            .oneshot(request(&method, &uri, Some(&external.bearer)))
            .await
            .unwrap();
        let status = response.status();
        let body = crate::satellite_authn_tests::body_string(response).await;
        assert!(!status.is_success(), "{method} {uri}: {status}");
        assert!(!body.contains(&event.to_string()), "{method} {uri}: {body}");
    }

    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM core.satellite_read_record")
        .fetch_one(&w.db.owner)
        .await
        .unwrap();
    assert_eq!(after, before);
}

// Scenario: 衛星向けの契約に、語で探すエンドポイントは無い
#[test]
fn ch48_satellite_contract_has_no_word_search_endpoint() {
    let doc: Value =
        serde_json::from_str(std::fs::read_to_string(SATELLITE_OPENAPI).unwrap().as_str()).unwrap();
    let paths = doc["paths"].as_object().unwrap();
    assert!(!paths.is_empty());
    let forbidden = ["q", "query", "search", "text", "word"];
    for (path, item) in paths {
        assert!(!path.to_ascii_lowercase().contains("search"), "{path}");
        for operation in item.as_object().unwrap().values() {
            for parameter in operation["parameters"].as_array().into_iter().flatten() {
                let name = parameter["name"].as_str().unwrap_or_default();
                assert!(!forbidden.contains(&name), "{path}: {name}");
            }
        }
    }
}
