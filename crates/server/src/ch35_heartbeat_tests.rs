// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 生存信号の原文から未送信の件数と最も古い積んだ時刻を読んで行に残す（CH35 / design D2・D3（仮））。
//! 受け口（`POST /heartbeat`）を router 越しに叩き、行を直に読む。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use chrono::{DateTime, Utc};
use tower::ServiceExt as _;

use super::*;
use crate::export::{Class, CATALOG};
use crate::testdb;

const TOKEN: &str = "test-token-0123456789abcdef";

fn at(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().to_utc()
}

/// 生存信号 1 件を送る。`raw` は原文、`extra` は最上位に足す欄。返すのは (status, id)。
async fn post_hb(
    app: &App,
    source: &str,
    emitted: &str,
    raw: &str,
    extra: Option<(&str, serde_json::Value)>,
) -> (StatusCode, uuid::Uuid) {
    let id = uuid::Uuid::new_v4();
    let mut body = serde_json::json!({
        "id": id, "user_id": testdb::user(), "logical_source": source,
        "device_id": "test-dev", "emitted_at": emitted, "capturable": true,
        "blockers": [], "attempts": 6, "successes": 6, "raw": raw,
    });
    if let Some((k, v)) = extra {
        body[k] = v;
    }
    let req = Request::builder()
        .method(Method::POST)
        .uri("/heartbeat")
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::Value::Array(vec![body]).to_string()))
        .unwrap();
    let res = router(app.clone()).oneshot(req).await.unwrap();
    (res.status(), id)
}

async fn unsent_of(app: &App, id: uuid::Uuid) -> (Option<i32>, Option<DateTime<Utc>>) {
    sqlx::query_as(
        "SELECT unsent_records, unsent_oldest_enqueued_at FROM core.heartbeat WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

/// 受け付けられて、行の 2 つの値が `want` と一致することを見る。
async fn accepted_with(raw: &str, tag: &str, want: (Option<i32>, Option<DateTime<Utc>>)) {
    let app = App::for_test(testdb::pool().await, TOKEN);
    let source = testdb::source(&app.pool, tag, 21_600).await;
    let (status, id) = post_hb(&app, &source, "2026-12-01T04:00:00Z", raw, None).await;
    assert_eq!(status, StatusCode::OK, "{raw}");
    assert_eq!(unsent_of(&app, id).await, want, "{raw}");
}

// Scenario: 原文に載った未送信の件数と時刻が生存信号の行に残る
#[tokio::test]
async fn ch35_hb_count_and_time_are_kept() {
    accepted_with(
        r#"{"unsent_records":12,"unsent_oldest_enqueued_at":"2026-12-01T03:00:00Z"}"#,
        "ch35-hb-kept",
        (Some(12), Some(at("2026-12-01T03:00:00Z"))),
    )
    .await;
}

// Scenario: 未送信を持たない原文の生存信号は「分からない」で残る
#[tokio::test]
async fn ch35_hb_raw_without_unsent_is_unknown() {
    accepted_with(r#"{"alive":true}"#, "ch35-hb-none", (None, None)).await;
}

// Scenario: 読めない未送信の値でも生存信号は断られない
#[tokio::test]
async fn ch35_hb_unreadable_values_are_unknown_not_refused() {
    accepted_with(
        r#"{"unsent_records":-3,"unsent_oldest_enqueued_at":"yesterday-ish"}"#,
        "ch35-hb-bad",
        (None, None),
    )
    .await;
    // 型違い（文字列の件数・時刻でない型）も同じ
    accepted_with(
        r#"{"unsent_records":"12","unsent_oldest_enqueued_at":5}"#,
        "ch35-hb-badtype",
        (None, None),
    )
    .await;
}

// Scenario: JSON でない原文の生存信号も断られない
#[tokio::test]
async fn ch35_hb_non_json_raw_is_unknown_not_refused() {
    accepted_with("not json at all", "ch35-hb-nonjson", (None, None)).await;
    // オブジェクトでない JSON も同じ
    accepted_with("[1,2,3]", "ch35-hb-array", (None, None)).await;
}

// Scenario: 未送信が 0 件なら最も古い時刻は無い
#[tokio::test]
async fn ch35_hb_zero_count_has_no_oldest_time() {
    accepted_with(r#"{"unsent_records":0}"#, "ch35-hb-zero", (Some(0), None)).await;
    // 0 件なのに時刻が付いていても、時刻は無いとして残す
    accepted_with(
        r#"{"unsent_records":0,"unsent_oldest_enqueued_at":"2026-12-01T03:00:00Z"}"#,
        "ch35-hb-zero-time",
        (Some(0), None),
    )
    .await;
}

// Scenario: 未送信の値を最上位の欄に置いた生存信号は断られる
#[tokio::test]
async fn ch35_hb_top_level_unsent_field_is_refused() {
    let app = App::for_test(testdb::pool().await, TOKEN);
    let source = testdb::source(&app.pool, "ch35-hb-top", 21_600).await;
    let (status, id) = post_hb(
        &app,
        &source,
        "2026-12-01T04:00:00Z",
        r#"{"alive":true}"#,
        Some(("unsent_records", serde_json::json!(3))),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM core.heartbeat WHERE id = $1")
        .bind(id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(n, 0, "知らない欄として断られ、行は残らない");
}

// Scenario: 件数が読めて時刻が読めなければ件数だけが残る
#[tokio::test]
async fn ch35_hb_count_survives_unreadable_time() {
    accepted_with(
        r#"{"unsent_records":5,"unsent_oldest_enqueued_at":"not a time"}"#,
        "ch35-hb-count-only",
        (Some(5), None),
    )
    .await;
}

// Scenario: 原文の未送信だけが違う 2 件の生存信号は 2 行になる
#[tokio::test]
async fn ch35_hb_raw_differing_only_in_unsent_makes_two_rows() {
    let app = App::for_test(testdb::pool().await, TOKEN);
    let source = testdb::source(&app.pool, "ch35-hb-two", 21_600).await;
    for n in [3, 4] {
        let raw = format!(r#"{{"unsent_records":{n}}}"#);
        let (status, _) = post_hb(&app, &source, "2026-12-01T04:00:00Z", &raw, None).await;
        assert_eq!(status, StatusCode::OK);
    }
    let rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.heartbeat WHERE logical_source = $1")
            .bind(&source)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(rows, 2);
}

/// 読む関数の境界（純粋）。
#[test]
fn ch35_hb_unsent_from_raw_edges() {
    use crate::heartbeat::unsent_from_raw as f;
    assert_eq!(f(""), (None, None));
    // 時刻だけ読めるなら時刻だけ残る（件数は分からない）
    assert_eq!(
        f(r#"{"unsent_oldest_enqueued_at":"2026-12-01T03:00:00+09:00"}"#),
        (None, Some(at("2026-11-30T18:00:00Z")))
    );
    // i32 に収まらない件数は分からない
    assert_eq!(f(r#"{"unsent_records":99999999999}"#), (None, None));
    // 小数は件数ではない
    assert_eq!(f(r#"{"unsent_records":1.5}"#), (None, None));
}

// Scenario: 書き出しの生存信号は未送信の 2 つの列を説明つきで持つ
#[test]
fn ch35_export_heartbeat_has_unsent_columns_with_descriptions() {
    let columns = CATALOG
        .iter()
        .find_map(|(_, c)| match c {
            Class::Include {
                file: "heartbeats.jsonl",
                columns,
                ..
            } => Some(*columns),
            _ => None,
        })
        .unwrap();
    for name in ["unsent_records", "unsent_oldest_enqueued_at"] {
        let (_, desc) = columns
            .iter()
            .find(|(c, _)| *c == name)
            .unwrap_or_else(|| panic!("{name} の列が書き出しに無い"));
        assert!(!desc.trim().is_empty(), "{name} の説明が空");
    }
}
