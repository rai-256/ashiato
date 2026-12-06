// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! CH30（動画の原本も自宅の置き場に保存し、量を監視する）のサーバ側を、本物の PostgreSQL と一時の置き場に対して確かめる。
#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use tower::ServiceExt as _;

use crate::media::{MediaConfig, FREE_FLOOR};
use crate::media_missing_tests::{post, report};
use crate::media_summary_tests::{get, source};
use crate::media_tests::{app_with, placed, put, record, sha_of, store, unique_bytes, Tmp};
use crate::{router, testdb, App};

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

// ------------------------------------------------------------------ 空きの下限（Task 2）

const GIB: u64 = 1 << 30;
const TOKEN: &str = "test-token-0123456789abcdef";

fn t0() -> chrono::DateTime<chrono::Utc> {
    "2026-12-06T03:00:00Z".parse().unwrap()
}

/// 空きを差し込んだアプリ（空きは `free` の中身。測った回数は `probes`）。時計は `t0` に止める。
async fn floor_app(
    root: std::path::PathBuf,
    free: &Arc<AtomicU64>,
    probes: &Arc<AtomicU64>,
) -> App {
    let (free, probes) = (free.clone(), probes.clone());
    let media = MediaConfig::with_dir(root).with_free_probe(move |_| {
        probes.fetch_add(1, Ordering::SeqCst);
        Some(free.load(Ordering::SeqCst))
    });
    App::for_test(testdb::pool().await, TOKEN)
        .with_media(media)
        .at(t0())
}

fn free_of(bytes: u64) -> Arc<AtomicU64> {
    Arc::new(AtomicU64::new(bytes))
}

fn later(app: &App, secs: i64) -> App {
    app.clone().at(t0() + chrono::TimeDelta::seconds(secs))
}

async fn put_len(
    app: &App,
    sha: &str,
    user: uuid::Uuid,
    bytes: &[u8],
    declared: Option<usize>,
) -> (StatusCode, String) {
    let mut b = Request::builder()
        .method(Method::PUT)
        .uri(format!("/media/originals/{sha}?user_id={user}"))
        .header("authorization", format!("Bearer {TOKEN}"));
    if let Some(n) = declared {
        b = b.header(header::CONTENT_LENGTH, n);
    }
    let res = router(app.clone())
        .oneshot(b.body(Body::from(bytes.to_vec())).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let body = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&body).into_owned())
}

async fn head_of(app: &App, sha: &str, user: uuid::Uuid) -> StatusCode {
    crate::media_tests::head(app, sha, user).await
}

fn entries(dir: &std::path::Path) -> usize {
    std::fs::read_dir(dir).map_or(0, Iterator::count)
}

// Scenario: 空きが下限を割ると、原本の本文を書かずに送り直せる失敗を返す
#[tokio::test]
async fn ch30_floor_put_refuses_without_writing() {
    let tmp = Tmp::new();
    let root = tmp.made();
    let user = testdb::user();
    let bytes = unique_bytes("low");
    let app = floor_app(
        root.clone(),
        &free_of(FREE_FLOOR + bytes.len() as u64 - 1),
        &free_of(0),
    )
    .await;
    let sha = video(&app, user, &bytes, 10).await;
    let (code, body) = put_len(&app, &sha, user, &bytes, Some(bytes.len())).await;
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("storage_low"), "{body}");
    assert_eq!(entries(&root), 0, "`.incoming` にも何も作らない");
    let low = app.media_storage_low();
    assert_eq!((low.since, low.refused), (Some(t0()), 1));
}

// Scenario: 空きが下限を割ると、受け取り済みかの問い合わせで断る
#[tokio::test]
async fn ch30_floor_head_refuses_unreceived() {
    let tmp = Tmp::new();
    let app = floor_app(tmp.made(), &free_of(FREE_FLOOR - 1), &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("headlow");
    let sha = video(&app, user, &bytes, 10).await;
    assert_eq!(
        head_of(&app, &sha, user).await,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

// Scenario: 空きが下限を割っても、受け取り済みの原本の問い合わせには済みと返す
#[tokio::test]
async fn ch30_floor_head_answers_received_even_when_low() {
    let tmp = Tmp::new();
    let free = free_of(FREE_FLOOR + 5 * GIB);
    let app = floor_app(tmp.made(), &free, &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("kept");
    let sha = video(&app, user, &bytes, 10).await;
    assert_eq!(put(&app, &sha, user, &bytes).await.0, StatusCode::CREATED);
    free.store(GIB, Ordering::SeqCst);
    let low = later(&app, 120);
    assert_eq!(head_of(&low, &sha, user).await, StatusCode::OK);
}

// Scenario: 空きが下限を割っても、記録と生存信号は受け取られる
#[tokio::test]
async fn ch30_floor_records_heartbeats_and_missing_reports_still_accepted() {
    let tmp = Tmp::new();
    let app = floor_app(tmp.made(), &free_of(GIB), &free_of(0)).await;
    let user = testdb::user();
    let sha = video(&app, user, &unique_bytes("rec"), 10).await;
    let gone = video(&app, user, &unique_bytes("gone"), 10).await;
    assert_eq!(
        head_of(&app, &sha, user).await,
        StatusCode::SERVICE_UNAVAILABLE,
        "GIVEN: 原本を空き不足で断っている"
    );
    assert!(app.media_storage_low().since.is_some());
    let (code, res) = post(&app, missing_report(user, &gone, "vanished"), true).await;
    assert_eq!((code, res[0].accepted), (StatusCode::OK, true));
    let source = testdb::source(&app.pool, "ch30-floor-hb", 21_600).await;
    let hb = serde_json::json!([{
        "id": uuid::Uuid::new_v4(), "user_id": user, "logical_source": source,
        "device_id": "test-dev", "emitted_at": "2026-05-01T00:00:00Z", "capturable": true,
        "blockers": [], "attempts": 6, "successes": 6,
        "raw": format!(r#"{{"n":"{}"}}"#, uuid::Uuid::new_v4()),
    }]);
    let res = router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/heartbeat")
                .header("authorization", format!("Bearer {TOKEN}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(hb.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(missing_rows(&app, user).await, 1);
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM core.event WHERE external_id = $1")
        .bind(&sha)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(stored, 1);
}

// Scenario: 空きが下限より上なら、原本は受け取られる
#[tokio::test]
async fn ch30_floor_above_floor_receives() {
    let tmp = Tmp::new();
    let root = tmp.made();
    let app = floor_app(root.clone(), &free_of(FREE_FLOOR + 2 * GIB), &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("ok");
    let sha = video(&app, user, &bytes, 10).await;
    assert_eq!(head_of(&app, &sha, user).await, StatusCode::NOT_FOUND);
    let (code, _) = put_len(&app, &sha, user, &bytes, Some(bytes.len())).await;
    assert_eq!(code, StatusCode::CREATED);
    assert_eq!(placed(&root).len(), 1);
}

// Scenario: 断り始めと戻りがログに 1 行ずつ残り、断った回数が読める
#[tokio::test]
async fn ch30_floor_logs_start_and_return_once_and_counts() {
    let tmp = Tmp::new();
    let root = tmp.made();
    let free = free_of(FREE_FLOOR - GIB);
    let app = floor_app(root.clone(), &free, &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("logged");
    let sha = video(&app, user, &bytes, 10).await;
    // 受け手はプロセス全体（他の試験の糸のログも流れ込むので、この試験の糸の名前の行だけを選ぶ）
    let captured = crate::archive_flow_tests::captured_log().clone();
    for _ in 0..3 {
        let (code, _) = put_len(&app, &sha, user, &bytes, Some(bytes.len())).await;
        assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    }
    let low = app.media_storage_low();
    assert_eq!((low.since, low.refused), (Some(t0()), 3));
    free.store(FREE_FLOOR + 3 * GIB, Ordering::SeqCst);
    let back = later(&app, 120);
    let (code, _) = put_len(&back, &sha, user, &bytes, Some(bytes.len())).await;
    assert_eq!(code, StatusCode::CREATED);
    let log = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("ch30_floor_logs_start") && l.contains("media_storage_low"))
        .collect();
    assert_eq!(lines.len(), 2, "{log}");
    assert!(
        lines[0].contains("断り始め") && lines[1].contains("戻った"),
        "{log}"
    );
    let after = app.media_storage_low();
    assert_eq!((after.since, after.refused), (None, 3));
    let shown = root.to_string_lossy().into_owned();
    assert!(!log.contains(&shown) && !log.contains(&sha), "{log}");
}

// Scenario: 大きさが示されない本文は 1 GiB とみなして空きを確かめる
#[tokio::test]
async fn ch30_floor_unsized_body_counts_as_one_gib() {
    let tmp = Tmp::new();
    let root = tmp.made();
    let app = floor_app(root.clone(), &free_of(FREE_FLOOR + GIB / 2), &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("unsized");
    let sha = video(&app, user, &bytes, 10).await;
    let (code, body) = put_len(&app, &sha, user, &bytes, None).await;
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(entries(&root), 0);
    let (code, _) = put_len(&app, &sha, user, &bytes, Some(bytes.len())).await;
    assert_eq!(code, StatusCode::CREATED, "大きさが示されれば足りる");
}

// Scenario: 増え方が年の目安を越えていても、空きが下限より上なら原本は受け取られる
#[tokio::test]
async fn ch30_floor_receives_above_floor_however_fast_it_grows() {
    let tmp = Tmp::new();
    let root = tmp.made();
    let app = floor_app(root.clone(), &free_of(FREE_FLOOR + 3 * GIB), &free_of(0)).await;
    let user = testdb::user();
    for tag in ["g1", "g2", "g3"] {
        let bytes = unique_bytes(tag);
        let sha = video(&app, user, &bytes, 2_000_000_000).await;
        let (code, _) = put_len(&app, &sha, user, &bytes, Some(bytes.len())).await;
        assert_eq!(code, StatusCode::CREATED);
    }
    assert_eq!(placed(&root).len(), 3);
}

#[tokio::test]
async fn ch30_floor_boundary_is_exactly_ten_gib() {
    let tmp = Tmp::new();
    let free = free_of(FREE_FLOOR);
    let app = floor_app(tmp.made(), &free, &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("edge");
    let sha = video(&app, user, &bytes, 10).await;
    let n = bytes.len() as u64;
    assert_eq!(
        head_of(&app, &sha, user).await,
        StatusCode::NOT_FOUND,
        "10 GiB ちょうどは断らない"
    );
    free.store(FREE_FLOOR - 1, Ordering::SeqCst);
    assert_eq!(
        head_of(&later(&app, 120), &sha, user).await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    free.store(FREE_FLOOR + n - 1, Ordering::SeqCst);
    let (code, _) = put_len(&later(&app, 240), &sha, user, &bytes, Some(bytes.len())).await;
    assert_eq!(
        code,
        StatusCode::SERVICE_UNAVAILABLE,
        "引いた残りが 1 バイト足りない"
    );
    free.store(FREE_FLOOR + n, Ordering::SeqCst);
    let (code, _) = put_len(&later(&app, 360), &sha, user, &bytes, Some(bytes.len())).await;
    assert_eq!(code, StatusCode::CREATED, "引いた残りがちょうど 10 GiB");
}

#[tokio::test]
async fn ch30_floor_head_not_yet_ends_refusing() {
    let tmp = Tmp::new();
    let app = floor_app(tmp.made(), &free_of(FREE_FLOOR + GIB / 2), &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("ends");
    let sha = video(&app, user, &bytes, 10).await;
    let (code, _) = put_len(&app, &sha, user, &bytes, None).await;
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    assert!(app.media_storage_low().since.is_some());
    assert_eq!(head_of(&app, &sha, user).await, StatusCode::NOT_FOUND);
    assert!(
        app.media_storage_low().since.is_none(),
        "まだと返したら断っている状態は終わる"
    );
}

#[tokio::test]
async fn ch30_floor_reuses_measurement_for_sixty_seconds() {
    let tmp = Tmp::new();
    let probes = free_of(0);
    let app = floor_app(tmp.made(), &free_of(FREE_FLOOR + GIB), &probes).await;
    let user = testdb::user();
    let sha = video(&app, user, &unique_bytes("reuse"), 10).await;
    head_of(&app, &sha, user).await;
    head_of(&later(&app, 59), &sha, user).await;
    assert_eq!(probes.load(Ordering::SeqCst), 1);
    head_of(&later(&app, 60), &sha, user).await;
    assert_eq!(probes.load(Ordering::SeqCst), 2);
}
