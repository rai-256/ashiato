// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! CH30（動画の原本も自宅の置き場に保存し、量を監視する）のサーバ側を、本物の PostgreSQL と一時の置き場に対して確かめる。
#![allow(clippy::unwrap_used)]

use axum::http::StatusCode;

use crate::media_missing_tests::{post, report};
use crate::media_summary_tests::{get, source};
use crate::media_tests::{app_with, put, record, sha_of, store, unique_bytes, Tmp};
use crate::{testdb, App};

const TAKEN: &str = "2026-12-06T01:15:00Z";

/// 動画の記録 1 件（大きさつき）を格納して内容ハッシュを返す。
async fn video(app: &App, user: uuid::Uuid, bytes: &[u8], size: i64) -> String {
    let sha = sha_of(bytes);
    store(
        app,
        vec![record(
            user,
            "c01-video",
            &sha,
            "v.mp4",
            TAKEN,
            serde_json::json!({ "size_bytes": size }),
        )],
    )
    .await;
    sha
}

fn missing_report(user: uuid::Uuid, sha: &str, reason: &str) -> serde_json::Value {
    let mut r = report(user, sha, reason);
    r["logical_source"] = serde_json::json!("c01-video");
    r
}

async fn missing_rows(app: &App, user: uuid::Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.media_missing WHERE user_id = $1")
        .bind(user)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

// Scenario: 動画の置いた原本と待っている原本の件数が読める
#[tokio::test]
async fn ch30_video_stored_and_waiting_are_counted() {
    let tmp = Tmp::new();
    let app = app_with(tmp.made()).await;
    let user = testdb::user();
    let small = unique_bytes("small");
    let stored = video(&app, user, &small, 47_000_000).await;
    video(&app, user, &unique_bytes("big"), 163_000_000).await;
    assert_eq!(
        put(&app, &stored, user, &small).await.0,
        StatusCode::CREATED
    );
    let (_, body) = get(&app, user, true).await;
    let v = source(&body, "c01-video");
    assert_eq!(v["records"], 2);
    assert_eq!(v["originals_stored"]["count"], 1);
    assert_eq!(
        v["originals_stored"]["bytes"],
        i64::try_from(small.len()).unwrap()
    );
    assert_eq!(v["originals_waiting"], 1);
}

// Scenario: 欠けにした後で届いた原本は、欠けに数えない
#[tokio::test]
async fn ch30_video_missing_then_arrived_is_not_counted_as_missing() {
    let tmp = Tmp::new();
    let app = app_with(tmp.made()).await;
    let user = testdb::user();
    let bytes = unique_bytes("late");
    let sha = video(&app, user, &bytes, 2_000_000_000).await;
    let (code, res) = post(&app, missing_report(user, &sha, "too_large"), true).await;
    assert_eq!(code, StatusCode::OK);
    assert!(res[0].accepted);
    let (_, body) = get(&app, user, true).await;
    let v = source(&body, "c01-video");
    assert_eq!(v["missing"][0]["reason"], "too_large");
    assert_eq!(v["missing"][0]["count"], 1);
    assert_eq!(v["originals_waiting"], 0);

    assert_eq!(put(&app, &sha, user, &bytes).await.0, StatusCode::CREATED);
    let (_, body) = get(&app, user, true).await;
    let v = source(&body, "c01-video");
    assert_eq!(v["missing"].as_array().unwrap().len(), 0);
    assert_eq!(v["originals_stored"]["count"], 1);
    assert_eq!(missing_rows(&app, user).await, 1);
}

async fn accepts_video_missing(reason: &str) {
    let tmp = Tmp::new();
    let app = app_with(tmp.made()).await;
    let user = testdb::user();
    let sha = video(&app, user, &unique_bytes(reason), 10).await;
    let (code, res) = post(&app, missing_report(user, &sha, reason), true).await;
    assert_eq!(code, StatusCode::OK);
    assert!(res[0].accepted && !res[0].duplicate);
    assert_eq!(missing_rows(&app, user).await, 1);
}

#[tokio::test]
async fn ch30_video_missing_vanished_is_accepted() {
    accepts_video_missing("vanished").await;
}

#[tokio::test]
async fn ch30_video_missing_too_large_is_accepted() {
    accepts_video_missing("too_large").await;
}
