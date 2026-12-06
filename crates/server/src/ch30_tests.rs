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

async fn head_sized(app: &App, sha: &str, user: uuid::Uuid, size: u64) -> StatusCode {
    let req = Request::builder()
        .method(Method::HEAD)
        .uri(format!(
            "/media/originals/{sha}?user_id={user}&size_bytes={size}"
        ))
        .header("authorization", format!("Bearer {TOKEN}"))
        .body(Body::empty())
        .unwrap();
    router(app.clone()).oneshot(req).await.unwrap().status()
}

// 印なし（code.md R29。断っている間に、入らない動画を端末に読ませてから `PUT` で断らない）
#[tokio::test]
async fn ch30_floor_head_with_size_refuses_a_video_that_does_not_fit() {
    let tmp = Tmp::new();
    let app = floor_app(tmp.made(), &free_of(FREE_FLOOR + GIB / 2), &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("head-sized");
    let sha = video(&app, user, &bytes, 10).await;
    assert_eq!(
        head_of(&app, &sha, user).await,
        StatusCode::NOT_FOUND,
        "大きさを示さなければ 0 として確かめる（前の端末）"
    );
    assert_eq!(
        head_sized(&app, &sha, user, GIB).await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    let low = app.media_storage_low();
    assert_eq!((low.since, low.refused), (Some(t0()), 1));
    assert_eq!(
        head_sized(&app, &sha, user, 1 << 20).await,
        StatusCode::NOT_FOUND,
        "入る大きさの写真は断っている間も送らせる"
    );
    assert!(
        app.media_storage_low().since.is_some(),
        "写真の問い合わせでは断っている状態は終わらない"
    );
}

// 印なし（code.md R29。問い合わせは本文を受けないので、使い回す空きから大きさを引かない）
#[tokio::test]
async fn ch30_floor_head_with_size_does_not_reserve_space() {
    let tmp = Tmp::new();
    let app = floor_app(tmp.made(), &free_of(FREE_FLOOR + GIB / 2), &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("head-noreserve");
    let sha = video(&app, user, &bytes, 10).await;
    for _ in 0..3 {
        assert_eq!(
            head_sized(&app, &sha, user, GIB / 3).await,
            StatusCode::NOT_FOUND
        );
    }
}

// 印なし（code.md R34。ドライブを測る同期の呼び出しの間、空きの守りの錠を握らない）
#[tokio::test]
async fn ch30_floor_measures_the_drive_outside_the_lock() {
    let tmp = Tmp::new();
    let config: Arc<std::sync::OnceLock<MediaConfig>> = Arc::default();
    let locked_while_probing: Arc<std::sync::Mutex<Vec<bool>>> = Arc::default();
    let media = MediaConfig::with_dir(tmp.made()).with_free_probe({
        let (config, seen) = (config.clone(), locked_while_probing.clone());
        move |_| {
            let locked = config.get().is_some_and(MediaConfig::floor_is_locked);
            seen.lock().unwrap().push(locked);
            Some(FREE_FLOOR + 30 * GIB)
        }
    });
    config.set(media.clone()).ok().unwrap();
    let app = App::for_test(testdb::pool().await, TOKEN)
        .with_media(media)
        .at(t0());
    let user = testdb::user();
    let bytes = unique_bytes("outside-lock");
    let sha = video(&app, user, &bytes, 10).await;
    assert_eq!(
        head_sized(&app, &sha, user, GIB).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(*locked_while_probing.lock().unwrap(), vec![false]);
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
    let free = free_of(FREE_FLOOR + GIB / 2);
    let app = floor_app(tmp.made(), &free, &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("ends");
    let sha = video(&app, user, &bytes, 10).await;
    let (code, _) = put_len(&app, &sha, user, &bytes, None).await;
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    assert!(app.media_storage_low().since.is_some());
    assert_eq!(head_of(&app, &sha, user).await, StatusCode::NOT_FOUND);
    assert!(
        app.media_storage_low().since.is_some(),
        "断った 1 GiB を引くとまだ下限を割るので、まだと返しても断っている"
    );
    free.store(FREE_FLOOR + GIB, Ordering::SeqCst);
    assert_eq!(
        head_of(&later(&app, 120), &sha, user).await,
        StatusCode::NOT_FOUND
    );
    assert!(
        app.media_storage_low().since.is_none(),
        "断った本文を引いても下限が残る確かめを通ったら、断っている状態は終わる"
    );
}

// Scenario: 空きが戻れば、原本が来なくても状態を読むときに断っている状態が終わる
#[tokio::test]
async fn ch30_floor_reading_the_state_ends_refusing_once_space_is_back() {
    let tmp = Tmp::new();
    let free = free_of(FREE_FLOOR + GIB / 2);
    let app = floor_app(tmp.made(), &free, &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("read-ends");
    let sha = video(&app, user, &bytes, 10).await;
    let (code, _) = put_len(&app, &sha, user, &bytes, None).await;
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    free.store(FREE_FLOOR + 30 * GIB, Ordering::SeqCst);
    assert!(
        later(&app, 30).media_storage_low().since.is_some(),
        "60 秒の間は前に測った空きのまま"
    );
    let low = later(&app, 120).media_storage_low();
    assert_eq!(
        low.since, None,
        "原本も問い合わせも来ないまま、読むときに終わる"
    );
    assert_eq!(low.refused, 1, "断った回数は残る");
}

// 印なし（code.md R28。spec「断り始めた時刻と、それから断った回数」）
#[tokio::test]
async fn ch30_floor_refusing_again_counts_from_the_new_start() {
    let tmp = Tmp::new();
    let free = free_of(FREE_FLOOR + GIB / 2);
    let app = floor_app(tmp.made(), &free, &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("refuse-again");
    let sha = video(&app, user, &bytes, 10).await;
    for _ in 0..2 {
        let (code, _) = put_len(&app, &sha, user, &bytes, None).await;
        assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    }
    free.store(FREE_FLOOR + 30 * GIB, Ordering::SeqCst);
    let back = later(&app, 120).media_storage_low();
    assert_eq!(
        (back.since, back.refused),
        (None, 2),
        "戻った後も前の回の数が読める"
    );
    free.store(FREE_FLOOR + GIB / 2, Ordering::SeqCst);
    let again = later(&app, 300);
    let (code, _) = put_len(&again, &sha, user, &bytes, None).await;
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    let low = again.media_storage_low();
    assert_eq!(low.since, Some(t0() + chrono::TimeDelta::seconds(300)));
    assert_eq!(
        low.refused, 1,
        "前の回の 2 回は、新しく断り始めてからの数に入らない"
    );
}

// 空きが戻っていても、断った本文を引くと下限を割るなら、読むときにも終えない（D5（仮）の「断っている」の定義のまま）
#[tokio::test]
async fn ch30_floor_reading_the_state_keeps_refusing_while_the_refused_body_does_not_fit() {
    let tmp = Tmp::new();
    let free = free_of(FREE_FLOOR + GIB / 2);
    let app = floor_app(tmp.made(), &free, &free_of(0)).await;
    let user = testdb::user();
    let bytes = unique_bytes("read-keeps");
    let sha = video(&app, user, &bytes, 10).await;
    let (code, _) = put_len(&app, &sha, user, &bytes, None).await;
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    assert!(later(&app, 120).media_storage_low().since.is_some());
}

// Scenario: 大きい動画を断った後に小さい写真を受け取っても、断っている状態は終わらない
#[tokio::test]
async fn ch30_floor_small_photo_does_not_end_refusing_a_big_video() {
    let tmp = Tmp::new();
    let root = tmp.made();
    // 空き 10.5 GiB・1 GiB の動画は断られ、小さい写真は受け取られる（code.md R9）
    let app = floor_app(root.clone(), &free_of(FREE_FLOOR + GIB / 2), &free_of(0)).await;
    let user = testdb::user();
    let captured = crate::archive_flow_tests::captured_log().clone();
    let big = GIB;
    for round in 0..3 {
        let photo = unique_bytes(&format!("flap-photo-{round}"));
        let sha = video(&app, user, &photo, 10).await;
        let (code, _) = put_len(&app, &sha, user, &photo, Some(photo.len())).await;
        assert_eq!(code, StatusCode::CREATED, "小さい本文は受け取る");
        let clip = unique_bytes(&format!("flap-video-{round}"));
        let sha = video(&app, user, &clip, 10).await;
        let (code, _) = put_len(&app, &sha, user, &clip, Some(big as usize)).await;
        assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE, "大きい本文は断る");
    }
    let low = app.media_storage_low();
    assert_eq!(
        (low.since, low.refused),
        (Some(t0()), 3),
        "断り始めは 1 回目のまま"
    );
    let log = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let lines = log
        .lines()
        .filter(|l| l.contains("ch30_floor_small_photo") && l.contains("media_storage_low"))
        .count();
    assert_eq!(lines, 1, "断り始めの 1 行だけ: {log}");
}

/// 使い回す 60 秒の間に続けて来る本文は、前に受け取ると決めた分を引いた空きで確かめる（code.md R17）。
#[tokio::test]
async fn ch30_floor_reused_measurement_subtracts_bodies_already_accepted() {
    let tmp = Tmp::new();
    let root = tmp.made();
    let user = testdb::user();
    let bodies: Vec<Vec<u8>> = ["r1", "r2", "r3"].iter().map(|t| unique_bytes(t)).collect();
    let n = bodies[0].len() as u64;
    assert!(bodies.iter().all(|b| b.len() as u64 == n));
    // 測った空きは下限 + 2.5 本ぶん。1 本目・2 本目は入り、3 本目を入れると下限を割る
    let probes = free_of(0);
    let app = floor_app(root.clone(), &free_of(FREE_FLOOR + 2 * n + n / 2), &probes).await;
    let mut codes = Vec::new();
    for (i, bytes) in bodies.iter().enumerate() {
        let sha = video(&app, user, bytes, 10).await;
        let at = later(&app, i64::try_from(i).unwrap() * 10);
        codes.push(put_len(&at, &sha, user, bytes, Some(bytes.len())).await.0);
    }
    assert_eq!(probes.load(Ordering::SeqCst), 1, "60 秒の間は測り直さない");
    assert_eq!(
        codes,
        [
            StatusCode::CREATED,
            StatusCode::CREATED,
            StatusCode::SERVICE_UNAVAILABLE
        ],
        "受け取った 2 本を引いた空きでは 3 本目が下限を割る"
    );
    assert_eq!(placed(&root).len(), 2);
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

#[allow(clippy::unwrap_used)]
mod watch {
    // 空きの記録・減り方・しきい値・レベル（CH30 D7（仮）・D8（仮））。名前の接頭辞は `ch30_watch_`。

    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use chrono::{DateTime, Days, NaiveDate, TimeZone, Utc};

    use crate::backup::run::DriveSpace;
    use crate::purge_compaction::Clock;
    use crate::storage_watch::{
        drive_name, forecast, measure_and_record, read_history, record, review, write_history,
        DayRow, DriveProbe, Forecast, History, Inputs, Level, Rate, Remaining, Role, WatchConfig,
        WatchedDrive,
    };

    const GIB: u64 = 1 << 30;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 6).unwrap()
    }

    fn ago(days: u64) -> NaiveDate {
        today().checked_sub_days(Days::new(days)).unwrap()
    }

    fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, mo, d, h, mi, s).unwrap()
    }

    fn row(day: NaiveDate, free: u64) -> DayRow {
        DayRow {
            day,
            at: utc(2026, 1, 1, 0, 0, 0),
            total: 931 * GIB,
            free,
        }
    }

    fn drive(
        name: &str,
        free: u64,
        original: bool,
        backup: bool,
        rows: Vec<DayRow>,
    ) -> WatchedDrive {
        WatchedDrive {
            name: name.to_owned(),
            total: 931 * GIB,
            free,
            original,
            backup,
            rows,
        }
    }

    /// 30 日前から毎日 `per_day`（バイト）ずつ減って今の空きになった記録つきのドライブ。
    fn falling(name: &str, free: u64, per_day: u64, original: bool, backup: bool) -> WatchedDrive {
        drive(
            name,
            free,
            original,
            backup,
            vec![row(ago(30), free + 30 * per_day)],
        )
    }

    fn run(drives: &[WatchedDrive], next_backup: u64, received: u64, refusing: bool) -> Forecast {
        forecast(&Inputs {
            today: today(),
            drives,
            next_backup_bytes: next_backup,
            received_30d_bytes: received,
            refusing,
        })
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1.0
    }

    fn threshold(
        report: &Forecast,
        drive: usize,
        role: Role,
    ) -> crate::storage_watch::ThresholdReport {
        *report.drives[drive]
            .thresholds
            .iter()
            .find(|t| t.role == role)
            .unwrap()
    }

    // --- 空きの記録 -----------------------------------------------------------

    fn probe(map: &[(&'static str, &'static str, u64, u64)]) -> DriveProbe {
        let map = map.to_vec();
        Arc::new(move |path: &Path| {
            map.iter()
                .find(|(prefix, ..)| path.starts_with(prefix))
                .map(|(_, name, total, free)| {
                    (
                        (*name).to_owned(),
                        DriveSpace {
                            total: *total,
                            free: *free,
                        },
                    )
                })
        })
    }

    fn config(
        tmp: &tempfile::TempDir,
        original: Option<&str>,
        backups: &[&str],
        probe: DriveProbe,
    ) -> WatchConfig {
        let backups: Vec<PathBuf> = backups.iter().map(PathBuf::from).collect();
        WatchConfig {
            original_dir: original.map(PathBuf::from),
            backup_dirs: Arc::new(move || backups.clone()),
            history_file: tmp.path().join("storage").join("free-history.json"),
            probe,
            next_backup: Arc::new(|db| db),
        }
    }

    fn fixed(at: DateTime<Utc>) -> Clock {
        Arc::new(move || at)
    }

    // Scenario: 起動すると空きが 1 つ測られて残る
    #[tokio::test]
    async fn ch30_watch_boot_measures_one_shared_drive() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = config(
            &tmp,
            Some("/d/originals"),
            &["/d/backups"],
            probe(&[("/d", "C:", 931 * GIB, 49 * GIB)]),
        );
        let at = utc(2026, 12, 6, 1, 0, 0);
        review(&cfg, &fixed(at), &mut None).await;
        let history = read_history(&cfg.history_file);
        assert_eq!(history.drives.len(), 1);
        let rows = &history.drives["C:"];
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].total, rows[0].free, rows[0].at),
            (931 * GIB, 49 * GIB, at)
        );
    }

    // Scenario: 時計が過去へ戻っても、それより新しい空きの記録は消えない
    #[test]
    fn ch30_watch_clock_back_keeps_newer_rows() {
        let mut history = History::default();
        history.drives.insert(
            "C:".to_owned(),
            (0..30).rev().map(|back| row(ago(back), 50 * GIB)).collect(),
        );
        let before = history.clone();
        let reset = NaiveDate::from_ymd_opt(2000, 1, 1).unwrap();
        assert!(!record(&mut history, "C:", row(reset, 40 * GIB)));
        assert!(!record(&mut history, "C:", row(ago(1), 40 * GIB)));
        assert_eq!(history, before, "戻った日の値は足さず、行も消さない");
        assert!(
            record(&mut history, "C:", row(today(), 40 * GIB)),
            "同じ日は置き換える"
        );
        assert_eq!(history.drives["C:"].len(), 30);
        assert_eq!(history.drives["C:"].last().unwrap().free, 40 * GIB);
    }

    // 印なし（code.md R34。監視から外れたドライブの行も 60 日で落ち、空になったドライブは記録から消える）
    #[test]
    fn ch30_watch_prunes_drives_that_are_no_longer_watched() {
        let mut history = History::default();
        history.drives.insert(
            "E:".to_owned(),
            vec![row(ago(70), 50 * GIB), row(ago(59), 50 * GIB)],
        );
        history
            .drives
            .insert("F:".to_owned(), vec![row(ago(61), 50 * GIB)]);
        assert!(record(&mut history, "C:", row(today(), 40 * GIB)));
        assert_eq!(history.drives["E:"], vec![row(ago(59), 50 * GIB)]);
        assert!(!history.drives.contains_key("F:"));
        assert_eq!(history.drives["C:"].len(), 1);
    }

    // 時計が戻った日は記録を書き換えず、その日は測り直さない（code.md R4）
    #[tokio::test]
    async fn ch30_watch_clock_back_does_not_rewrite_the_history() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = config(
            &tmp,
            Some("/d/o"),
            &[],
            probe(&[("/d", "C:", 931 * GIB, 49 * GIB)]),
        );
        let mut history = History::default();
        history.drives.insert(
            "C:".to_owned(),
            (0..30).rev().map(|back| row(ago(back), 50 * GIB)).collect(),
        );
        write_history(&cfg.history_file, &history).unwrap();
        let mut last = None;
        review(&cfg, &fixed(utc(2000, 1, 1, 1, 0, 0)), &mut last).await;
        assert_eq!(read_history(&cfg.history_file), history);
        assert_eq!(last, NaiveDate::from_ymd_opt(2000, 1, 1));
    }

    // 起動の時に測れるドライブがまだ無ければ、同じ日のうちに測り直す（code.md R14）
    #[tokio::test]
    async fn ch30_watch_unmeasurable_boot_measures_again_the_same_day() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let tmp = tempfile::tempdir().unwrap();
        let ready = Arc::new(AtomicBool::new(false));
        let probe: DriveProbe = {
            let ready = ready.clone();
            Arc::new(move |_: &Path| {
                ready.load(Ordering::SeqCst).then(|| {
                    (
                        "C:".to_owned(),
                        DriveSpace {
                            total: 931 * GIB,
                            free: 49 * GIB,
                        },
                    )
                })
            })
        };
        let cfg = config(&tmp, Some("/d/o"), &["/d/b"], probe);
        let mut last = None;
        review(&cfg, &fixed(utc(2026, 12, 6, 1, 0, 0)), &mut last).await;
        assert_eq!(last, None, "測れなかった日は測ったことにしない");
        assert!(read_history(&cfg.history_file).drives.is_empty());
        ready.store(true, Ordering::SeqCst);
        review(&cfg, &fixed(utc(2026, 12, 6, 1, 1, 0)), &mut last).await;
        assert_eq!(last, Some(today()));
        assert_eq!(read_history(&cfg.history_file).drives["C:"].len(), 1);
    }

    // Scenario: 原本とバックアップの置き場が別のドライブなら 2 つ測る
    #[test]
    fn ch30_watch_two_drives_when_places_differ() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = config(
            &tmp,
            Some("/c/originals"),
            &["/e/backups"],
            probe(&[
                ("/c", "C:", 500 * GIB, 200 * GIB),
                ("/e", "E:", 931 * GIB, 400 * GIB),
            ]),
        );
        measure_and_record(&cfg, utc(2026, 12, 6, 1, 0, 0)).unwrap();
        let history = read_history(&cfg.history_file);
        assert_eq!(
            history
                .drives
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["C:", "E:"]
        );
        assert!(history.drives.values().all(|rows| rows.len() == 1));
    }

    // Scenario: 同じ日に 2 度測ると後の値だけが残る
    #[test]
    fn ch30_watch_same_day_keeps_the_later_value() {
        let tmp = tempfile::tempdir().unwrap();
        let morning = config(
            &tmp,
            Some("/d/o"),
            &[],
            probe(&[("/d", "C:", 931 * GIB, 49 * GIB)]),
        );
        let evening = config(
            &tmp,
            Some("/d/o"),
            &[],
            probe(&[("/d", "C:", 931 * GIB, 48 * GIB)]),
        );
        // 日本時間の 9:00 と 21:00（同じ日）
        measure_and_record(&morning, utc(2026, 12, 6, 0, 0, 0)).unwrap();
        measure_and_record(&evening, utc(2026, 12, 6, 12, 0, 0)).unwrap();
        let rows = &read_history(&morning.history_file).drives["C:"];
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].free, 48 * GIB);
    }

    // Scenario: 60 日より前の空きの記録は消える
    #[test]
    fn ch30_watch_rows_older_than_60_days_are_dropped() {
        let mut history = History::default();
        history.drives.insert(
            "C:".to_owned(),
            (1..=61)
                .rev()
                .map(|back| row(ago(back), 50 * GIB))
                .collect(),
        );
        record(&mut history, "C:", row(today(), 49 * GIB));
        let rows = &history.drives["C:"];
        assert_eq!(rows.len(), 60);
        assert_eq!(rows.first().unwrap().day, ago(59));
        assert!(rows.iter().all(|r| r.day != ago(61)));
        assert_eq!(rows.last().unwrap().day, today());
    }

    // Scenario: 空きの記録が壊れていても S-01 は止まらない
    #[tokio::test]
    async fn ch30_watch_corrupt_history_starts_over_from_today() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = config(
            &tmp,
            Some("/d/o"),
            &[],
            probe(&[("/d", "C:", 931 * GIB, 49 * GIB)]),
        );
        std::fs::create_dir_all(cfg.history_file.parent().unwrap()).unwrap();
        std::fs::write(&cfg.history_file, b"{ not json").unwrap();
        assert_eq!(read_history(&cfg.history_file), History::default());
        review(&cfg, &fixed(utc(2026, 12, 6, 1, 0, 0)), &mut None).await;
        let history = read_history(&cfg.history_file);
        assert_eq!(history.drives["C:"].len(), 1);
        assert_eq!(history.drives["C:"][0].day, today());
    }

    #[test]
    fn ch30_watch_missing_history_is_empty() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(
            read_history(&tmp.path().join("storage").join("none.json")),
            History::default()
        );
    }

    #[test]
    fn ch30_watch_write_replaces_without_leaving_the_temporary_name() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("storage").join("free-history.json");
        let mut history = History::default();
        record(&mut history, "C:", row(today(), 49 * GIB));
        write_history(&file, &history).unwrap();
        record(&mut history, "C:", row(ago(1), 50 * GIB));
        write_history(&file, &history).unwrap();
        assert_eq!(read_history(&file), history);
        assert!(!file.with_extension("json.tmp").exists());
        // 記録の値・ファイルの名前・内容ハッシュのキーを書かない（ドライブごとの行の 4 項目だけ）
        let text = std::fs::read_to_string(&file).unwrap();
        for key in ["day", "at", "total", "free"] {
            assert!(text.contains(&format!("\"{key}\"")));
        }
    }

    // 日本時間の日の変わり目（UTC 14:59:59 までが前の日、15:00:00 から次の日）
    #[tokio::test]
    async fn ch30_watch_japan_day_boundary_measures_once_per_japan_day() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = config(
            &tmp,
            Some("/d/o"),
            &[],
            probe(&[("/d", "C:", 931 * GIB, 49 * GIB)]),
        );
        let mut last = None;
        review(&cfg, &fixed(utc(2026, 12, 6, 14, 59, 59)), &mut last).await;
        // 同じ日本時間の日のうちは測り直さない
        review(&cfg, &fixed(utc(2026, 12, 6, 0, 0, 0)), &mut last).await;
        assert_eq!(read_history(&cfg.history_file).drives["C:"].len(), 1);
        review(&cfg, &fixed(utc(2026, 12, 6, 15, 0, 0)), &mut last).await;
        let rows = read_history(&cfg.history_file).drives["C:"].clone();
        assert_eq!(
            rows.iter().map(|r| r.day.to_string()).collect::<Vec<_>>(),
            ["2026-12-06", "2026-12-07"]
        );
    }

    #[test]
    fn ch30_watch_drive_name_is_the_drive_letter() {
        assert_eq!(drive_name(Path::new("C:\\")), "C:");
        assert_eq!(drive_name(Path::new("/")), "/");
        assert_eq!(drive_name(Path::new("/mnt/d/")), "/mnt/d");
    }

    // --- 減り方と残り日数 -----------------------------------------------------

    // Scenario: 30 日分の空きの記録から減り方と残り日数が出る
    #[test]
    fn ch30_watch_rate_and_remaining_from_30_days() {
        let d = [drive(
            "C:",
            49 * GIB,
            true,
            true,
            vec![row(ago(30), 79 * GIB)],
        )];
        let report = run(&d, 5 * GIB, 0, false);
        let rate = report.drives[0].rate;
        assert!(near(rate.bytes_per_day, GIB as f64));
        assert!(!rate.estimated);
        let backup = threshold(&report, 0, Role::Backup);
        assert_eq!(backup.threshold_bytes, 25 * GIB);
        assert_eq!(backup.remaining, Remaining::Days(24));
        let original = threshold(&report, 0, Role::Original);
        assert_eq!(original.threshold_bytes, 10 * GIB);
        assert_eq!(original.remaining, Remaining::Days(39));
    }

    // Scenario: 30 日分たまっていなければ、置いた原本の量から見積もる
    #[test]
    fn ch30_watch_estimates_from_received_originals() {
        let d = [drive(
            "C:",
            100 * GIB,
            true,
            true,
            (1..=5).map(|n| row(ago(n), 100 * GIB)).collect(),
        )];
        let report = run(&d, 0, 3 * GIB, false);
        let rate = report.drives[0].rate;
        assert!(rate.estimated);
        assert!(near(rate.bytes_per_day, 0.2 * GIB as f64));
    }

    #[test]
    fn ch30_watch_estimate_is_single_when_backup_is_elsewhere() {
        let d = [drive("C:", 100 * GIB, true, false, vec![])];
        let rate = run(&d, 0, 3 * GIB, false).drives[0].rate;
        assert!(rate.estimated);
        assert!(near(rate.bytes_per_day, 0.1 * GIB as f64));
    }

    // Scenario: 29 日前までの記録しか無ければ見積もりになる
    #[test]
    fn ch30_watch_29_days_of_history_is_an_estimate() {
        let d = [drive(
            "C:",
            49 * GIB,
            true,
            true,
            vec![row(ago(29), 79 * GIB)],
        )];
        let rate: Rate = run(&d, 0, 0, false).drives[0].rate;
        assert!(rate.estimated);
    }

    #[test]
    fn ch30_watch_exactly_30_days_old_row_is_enough() {
        let d = [drive(
            "C:",
            49 * GIB,
            true,
            false,
            vec![
                row(ago(31), 100 * GIB),
                row(ago(30), 79 * GIB),
                row(ago(29), 78 * GIB),
            ],
        )];
        let rate = run(&d, 0, 0, false).drives[0].rate;
        // 30 日前の行（最も新しい古い行）を使う: (79 - 49) / 30
        assert!(!rate.estimated);
        assert!(near(rate.bytes_per_day, GIB as f64));
    }

    // Scenario: 空きが減っていなければ残り日数は出ない
    #[test]
    fn ch30_watch_not_decreasing_has_no_remaining_days() {
        let d = [drive(
            "C:",
            200 * GIB,
            true,
            true,
            vec![row(ago(30), 200 * GIB)],
        )];
        let report = run(&d, 0, 0, false);
        assert_eq!(
            threshold(&report, 0, Role::Backup).remaining,
            Remaining::NotDecreasing
        );
        assert_eq!(
            threshold(&report, 0, Role::Original).remaining,
            Remaining::NotDecreasing
        );
        assert_eq!(report.level, Level::Ok);
    }

    // --- レベル ---------------------------------------------------------------

    // Scenario: しきい値まで 30 日を切るとレベルは soon になる
    #[test]
    fn ch30_watch_level_soon_within_30_days() {
        // バックアップが止まるしきい値 20 GiB（見込み 0）の 25 GiB 上 = 空き 45 GiB。1 日 1 GiB
        let d = [falling("E:", 45 * GIB, GIB, false, true)];
        assert_eq!(run(&d, 0, 0, false).level, Level::Soon);
    }

    // Scenario: 減り方が遅くても、しきい値から上 10 GiB 以内ならレベルは soon になる
    #[test]
    fn ch30_watch_level_soon_within_10_gib_above_threshold() {
        // 1 日 0.1 GiB。しきい値の 8 GiB 上（残り 80 日）
        let d = [falling("E:", 28 * GIB, GIB / 10, false, true)];
        let report = run(&d, 0, 0, false);
        assert!(matches!(
            threshold(&report, 0, Role::Backup).remaining,
            Remaining::Days(d) if d >= 70
        ));
        assert_eq!(report.level, Level::Soon);
    }

    #[test]
    fn ch30_watch_level_boundary_exactly_10_gib_above_is_soon() {
        let flat = |free| [drive("E:", free, false, true, vec![row(ago(30), free)])];
        assert_eq!(run(&flat(30 * GIB), 0, 0, false).level, Level::Soon);
        assert_eq!(run(&flat(30 * GIB + 1), 0, 0, false).level, Level::Ok);
    }

    #[test]
    fn ch30_watch_level_boundary_exactly_30_days_is_soon() {
        // 1 日 1 GiB でしきい値の 30 GiB 上 = ちょうど 30 日
        let at = [falling("E:", 50 * GIB, GIB, false, true)];
        assert_eq!(run(&at, 0, 0, false).level, Level::Soon);
        // 1 バイト上なら 30 日を超える
        let over = [falling("E:", 50 * GIB + 1, GIB, false, true)];
        assert_eq!(run(&over, 0, 0, false).level, Level::Ok);
    }

    // Scenario: しきい値まで 30 日を超えて 10 GiB より上ならレベルは ok
    #[test]
    fn ch30_watch_level_ok_when_far_and_above_margin() {
        // 1 日 0.5 GiB。バックアップのドライブはしきい値の 20 GiB 上、原本のドライブは 35 GiB 上
        let d = [
            falling("C:", 45 * GIB, GIB / 2, true, false),
            falling("E:", 40 * GIB, GIB / 2, false, true),
        ];
        let report = run(&d, 0, 0, false);
        assert!(matches!(
            threshold(&report, 1, Role::Backup).remaining,
            Remaining::Days(40)
        ));
        assert_eq!(report.level, Level::Ok);
    }

    // Scenario: 空きがバックアップが止まるしきい値を割るとレベルは backup_stopped になる
    #[test]
    fn ch30_watch_level_backup_stopped_below_backup_threshold() {
        let d = [drive("E:", 22 * GIB, false, true, vec![])];
        let report = run(&d, 5 * GIB, 0, false);
        let backup = threshold(&report, 0, Role::Backup);
        assert_eq!(backup.threshold_bytes, 25 * GIB);
        assert!(backup.below);
        assert_eq!(backup.remaining, Remaining::Passed);
        assert_eq!(report.level, Level::BackupStopped);
    }

    // Scenario: 原本を断っているとレベルは refusing になる
    #[test]
    fn ch30_watch_level_refusing_when_originals_are_refused() {
        let d = [drive("C:", 9 * GIB, true, false, vec![])];
        assert_eq!(run(&d, 0, 0, true).level, Level::Refusing);
    }

    // Scenario: 空きが下限より上でも、大きい本文を断った後はレベルは refusing になる
    #[test]
    fn ch30_watch_level_refusing_after_a_big_body_was_refused() {
        let d = [drive("C:", 10 * GIB + GIB / 2, true, false, vec![])];
        let report = run(&d, 0, 0, true);
        assert!(!threshold(&report, 0, Role::Original).below);
        assert_eq!(report.level, Level::Refusing);
    }

    #[test]
    fn ch30_watch_level_refusing_is_heavier_than_backup_stopped() {
        let d = [
            drive("C:", 9 * GIB, true, false, vec![]),
            drive("E:", 22 * GIB, false, true, vec![]),
        ];
        assert_eq!(run(&d, 5 * GIB, 0, false).level, Level::Refusing);
    }

    // Scenario: 別のドライブのバックアップは、そのドライブのしきい値で決まる
    #[test]
    fn ch30_watch_backup_on_another_drive_uses_its_own_threshold() {
        let d = [
            drive("C:", 200 * GIB, true, false, vec![]),
            drive("E:", 22 * GIB, false, true, vec![]),
        ];
        let report = run(&d, 5 * GIB, 0, false);
        assert_eq!(report.level, Level::BackupStopped);
        assert!(!threshold(&report, 0, Role::Original).below);
        assert!(threshold(&report, 1, Role::Backup).below);
        assert_eq!(report.drives[0].thresholds.len(), 1);
    }

    // Scenario: 年あたりの増え方が目安と並んで出る
    #[test]
    fn ch30_watch_yearly_growth_is_shown_with_the_guide() {
        // 1 日 0.3 GiB（30 日で 9 GiB）
        let d = [falling("C:", 100 * GIB, GIB * 3 / 10 + 1, true, false)];
        let report = run(&d, 0, 0, false);
        assert!((report.drives[0].yearly_bytes / GIB as f64 - 109.5).abs() < 0.1);
        assert_eq!(report.yearly_guide_bytes, 100 * GIB);
    }
}

// ------------------------------------------------------------------ 空きの読み出し（Task 5）

mod storage_api {
    // `GET /media/storage`（CH30 D11（仮））。名前の接頭辞は `ch30_storage_api_`。

    use std::path::Path;
    use std::sync::Arc;

    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode};
    use chrono::{Days, TimeZone, Utc};
    use tower::ServiceExt as _;

    use super::{free_of, put_len, t0, video, GIB, TOKEN};
    use crate::backup::plan::japan_date;
    use crate::backup::run::DriveSpace;
    use crate::media::{MediaConfig, FREE_FLOOR};
    use crate::media_tests::{app_with, sha_of, unique_bytes, Tmp};
    use crate::satellite_authn_tests::{seed_credential, seed_satellite};
    use crate::storage_watch::{write_history, DayRow, History, WatchConfig};
    use crate::{router, testdb, App};

    /// 置き場 `D:\ashiato-media`・バックアップ `D:\ashiato-backups` が同じドライブ `name` にある設定。
    fn watch(tmp: &tempfile::TempDir, name: &'static str, total: u64, free: u64) -> WatchConfig {
        WatchConfig {
            original_dir: Some(r"D:\ashiato-media".into()),
            backup_dirs: Arc::new(|| vec![r"D:\ashiato-backups".into()]),
            history_file: tmp.path().join("storage").join("free-history.json"),
            probe: Arc::new(move |_: &Path| Some((name.to_owned(), DriveSpace { total, free }))),
            next_backup: Arc::new(|db| db),
        }
    }

    async fn app(tmp: &tempfile::TempDir, watch: Option<WatchConfig>) -> App {
        let root = tmp.path().join("media");
        std::fs::create_dir_all(&root).unwrap();
        app_with(root).await.at(t0()).with_storage_watch(watch)
    }

    enum Auth {
        None,
        Web,
        Bearer(String),
    }

    async fn get(
        app: &App,
        user: uuid::Uuid,
        auth: Auth,
    ) -> (StatusCode, serde_json::Value, String) {
        let mut b = Request::builder()
            .method(Method::GET)
            .uri(format!("/media/storage?user_id={user}"));
        match auth {
            Auth::None => {}
            Auth::Web => {
                b = b.header(
                    "cookie",
                    testdb::web_cookie(app, app.web_password_for_test()).await,
                );
            }
            Auth::Bearer(token) => b = b.header("authorization", format!("Bearer {token}")),
        }
        let res = router(app.clone())
            .oneshot(b.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
            text,
        )
    }

    /// 30 日前の行を足す（空きは今より `fell` 多かった）。
    fn history_30_days_ago(config: &WatchConfig, name: &str, total: u64, free: u64) {
        let day = japan_date(t0()).checked_sub_days(Days::new(30)).unwrap();
        let mut history = History::default();
        history.drives.insert(
            name.to_owned(),
            vec![DayRow {
                day,
                at: Utc.with_ymd_and_hms(2026, 11, 6, 0, 0, 0).unwrap(),
                total,
                free,
            }],
        );
        write_history(&config.history_file, &history).unwrap();
    }

    fn missing(user: uuid::Uuid, sha: &str, reason: &str) -> serde_json::Value {
        let mut r = crate::media_missing_tests::report(user, sha, reason);
        r["logical_source"] = serde_json::json!("c01-video");
        r
    }

    // Scenario: 監視するドライブごとに空きと見込みとレベルが読める
    #[tokio::test]
    async fn ch30_storage_api_reads_drive_free_forecast_and_level() {
        let tmp = tempfile::tempdir().unwrap();
        let config = watch(&tmp, "C:", 931 * GIB, 49 * GIB);
        history_30_days_ago(&config, "C:", 931 * GIB, 79 * GIB);
        let app = app(&tmp, Some(config)).await;
        let (code, body, text) = get(&app, testdb::user(), Auth::Web).await;
        assert_eq!(code, StatusCode::OK, "{text}");
        let drives = body["drives"].as_array().unwrap();
        assert_eq!(drives.len(), 1);
        let c = &drives[0];
        assert_eq!(c["name"], "C:");
        assert_eq!(c["roles"], serde_json::json!(["original", "backup"]));
        assert_eq!(c["total_bytes"], 931 * GIB);
        assert_eq!(c["free_bytes"], 49 * GIB);
        assert_eq!(c["estimated"], false);
        assert!((c["daily_bytes"].as_f64().unwrap() - GIB as f64).abs() < 1.0);
        let lines = c["lines"].as_array().unwrap();
        assert_eq!(lines.len(), 2);
        // 断る下限 10 GiB まで (49-10)/1 = 39 日。バックアップは 20 GiB と次の組の見込みの分だけ早い
        assert_eq!(lines[0]["kind"], "original");
        assert_eq!(lines[0]["bytes"], FREE_FLOOR);
        assert_eq!(lines[0]["days_left"], 39);
        assert_eq!(lines[1]["kind"], "backup");
        assert!(lines[1]["bytes"].as_u64().unwrap() >= 20 * GIB);
        assert_eq!(lines[1]["days_left"], 28);
        assert_eq!(body["level"], "soon");
        assert_eq!(body["yearly_guide_bytes"], 100 * GIB);
        assert!(body["refusing"].is_null());
        assert!(body["sources"].as_array().unwrap().len() >= 2);
    }

    // Scenario: 断っている間は、断り始めた時刻と回数が読める
    #[tokio::test]
    async fn ch30_storage_api_reads_when_and_how_often_refusing() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Tmp::new();
        let user = testdb::user();
        let bytes = unique_bytes("low");
        let media = MediaConfig::with_dir(root.made()).with_free_probe({
            let free = free_of(FREE_FLOOR - 1);
            move |_| Some(free.load(std::sync::atomic::Ordering::SeqCst))
        });
        let app = App::for_test(testdb::pool().await, TOKEN)
            .with_media(media)
            .with_storage_watch(Some(watch(&tmp, "D:", 931 * GIB, 5 * GIB)))
            .at(t0());
        let sha = video(&app, user, &bytes, 10).await;
        for _ in 0..2 {
            let (code, _) = put_len(&app, &sha, user, &bytes, Some(bytes.len())).await;
            assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
        }
        let (code, body, text) = get(&app, user, Auth::Web).await;
        assert_eq!(code, StatusCode::OK, "{text}");
        assert_eq!(body["refusing"]["count"], 2);
        assert_eq!(body["refusing"]["since"], "2026-12-06T03:00:00Z");
        assert_eq!(body["level"], "refusing");
    }

    // Scenario: 1 GiB を超えて送れない動画の一覧が読める
    #[tokio::test]
    async fn ch30_storage_api_lists_videos_too_large_to_send() {
        let tmp = tempfile::tempdir().unwrap();
        let app = app(&tmp, None).await;
        let user = testdb::user();
        let size = 1_503_238_554_i64; // 1.4 GiB
        let sha = sha_of(&unique_bytes("big"));
        crate::media_tests::store(
            &app,
            vec![crate::media_tests::record(
                user,
                "c01-video",
                &sha,
                "v.mp4",
                "2026-11-03T18:20:00+09:00",
                serde_json::json!({ "size_bytes": size, "duration_ms": 720_000 }),
            )],
        )
        .await;
        let (_, results) = crate::media_missing_tests::post(
            &app,
            serde_json::json!([missing(user, &sha, "too_large")]),
            true,
        )
        .await;
        assert!(results[0].accepted);
        let (code, body, text) = get(&app, user, Auth::Web).await;
        assert_eq!(code, StatusCode::OK, "{text}");
        assert_eq!(body["too_large_videos"]["count"], 1);
        let item = &body["too_large_videos"]["items"][0];
        assert_eq!(item["captured_at"], "2026-11-03T09:20:00Z");
        assert_eq!(item["size_bytes"], size);
        assert_eq!(item["duration_ms"], 720_000);
    }

    // Scenario: 後で届いた大きい動画は、送れない一覧から外れる
    #[tokio::test]
    async fn ch30_storage_api_drops_a_large_video_that_arrived_later() {
        let tmp = tempfile::tempdir().unwrap();
        let app = app(&tmp, None).await;
        let user = testdb::user();
        let bytes = unique_bytes("later");
        let sha = video(&app, user, &bytes, 2_000_000_000).await;
        crate::media_missing_tests::post(
            &app,
            serde_json::json!([missing(user, &sha, "too_large")]),
            true,
        )
        .await;
        let (_, before, _) = get(&app, user, Auth::Web).await;
        assert_eq!(before["too_large_videos"]["count"], 1);
        let (code, _) = crate::media_tests::put(&app, &sha, user, &bytes).await;
        assert_eq!(code, StatusCode::CREATED);
        let (_, after, text) = get(&app, user, Auth::Web).await;
        assert_eq!(after["too_large_videos"]["count"], 0, "{text}");
        assert_eq!(after["too_large_videos"]["items"], serde_json::json!([]));
    }

    // Scenario: GET /media/storage に記録の値と置き場の場所が出ない
    #[tokio::test]
    async fn ch30_storage_api_does_not_leak_record_values_or_the_place() {
        let tmp = tempfile::tempdir().unwrap();
        let app = app(&tmp, Some(watch(&tmp, "D:", 931 * GIB, 400 * GIB))).await;
        let user = testdb::user();
        let sha = sha_of(&unique_bytes("secret"));
        crate::media_tests::store(
            &app,
            vec![crate::media_tests::record(
                user,
                "c01-video",
                &sha,
                "secret-name.mp4",
                "2026-11-03T18:20:00+09:00",
                serde_json::json!({
                    "size_bytes": 2_000_000_000_i64, "duration_ms": 1000,
                    "lat": 35.6812, "lon": 139.7671, "uri": "content://media/secret-uri",
                }),
            )],
        )
        .await;
        crate::media_missing_tests::post(
            &app,
            serde_json::json!([missing(user, &sha, "too_large")]),
            true,
        )
        .await;
        let (code, body, text) = get(&app, user, Auth::Web).await;
        assert_eq!(code, StatusCode::OK, "{text}");
        assert_eq!(body["too_large_videos"]["count"], 1);
        for leak in [
            "ashiato-media",
            "ashiato-backups",
            r"D:\\",
            &sha,
            "secret-name",
            "secret-uri",
            "35.68",
            "139.76",
            "lat",
            "lon",
        ] {
            assert!(!text.contains(leak), "{leak} が応答に出た: {text}");
        }
        assert_eq!(body["drives"][0]["name"], "D:");
    }

    // Scenario: 資格情報の無い GET /media/storage は断られる
    #[tokio::test]
    async fn ch30_storage_api_refuses_without_credentials() {
        let tmp = tempfile::tempdir().unwrap();
        let app = app(&tmp, Some(watch(&tmp, "D:", 931 * GIB, 400 * GIB))).await;
        let (code, body, text) = get(&app, testdb::user(), Auth::None).await;
        assert_eq!(code, StatusCode::UNAUTHORIZED);
        assert!(
            body["drives"].is_null() && !text.contains("free_bytes"),
            "{text}"
        );
        // 収集アプリの資格情報では読める
        let (code, _, _) = get(&app, testdb::user(), Auth::Bearer(TOKEN.into())).await;
        assert_eq!(code, StatusCode::OK);
    }

    // Scenario: 衛星の資格情報では空きを読めない
    #[tokio::test]
    async fn ch30_storage_api_refuses_satellite_credentials() {
        let tmp = tempfile::tempdir().unwrap();
        let app = app(&tmp, Some(watch(&tmp, "D:", 931 * GIB, 400 * GIB))).await;
        let (satellite, identifier) = seed_satellite(&app.pool).await;
        let (_, value) = seed_credential(&app.pool, satellite, &identifier, Utc::now()).await;
        let (code, body, text) = get(&app, testdb::user(), Auth::Bearer(value)).await;
        assert_eq!(code, StatusCode::FORBIDDEN);
        assert!(
            body["drives"].is_null() && !text.contains("free_bytes"),
            "{text}"
        );
    }

    // 1 日未満で割る見込みのしきい値は、もう割ったと読める 0 にしない（code.md R11）
    #[tokio::test]
    async fn ch30_storage_api_less_than_a_day_left_is_not_zero() {
        let tmp = tempfile::tempdir().unwrap();
        // 原本の下限 10 GiB の 0.5 GiB 上・1 日 1 GiB 減る。バックアップのしきい値（20 GiB 以上）はもう割っている
        let free = FREE_FLOOR + GIB / 2;
        let config = watch(&tmp, "C:", 931 * GIB, free);
        history_30_days_ago(&config, "C:", 931 * GIB, free + 30 * GIB);
        let app = app(&tmp, Some(config)).await;
        let (code, body, text) = get(&app, testdb::user(), Auth::Web).await;
        assert_eq!(code, StatusCode::OK, "{text}");
        let lines = &body["drives"][0]["lines"];
        assert_eq!(lines[0]["kind"], "original");
        assert_eq!(lines[0]["days_left"], 1, "まだ割っていない: {text}");
        assert_eq!(lines[1]["kind"], "backup");
        assert_eq!(lines[1]["days_left"], 0, "もう割っている: {text}");
    }

    // バックアップが止まるしきい値は、次に取る組の見込み（前の完全の組に無い原本を含む）で決まる（code.md R1・R8）
    #[tokio::test]
    async fn ch30_storage_api_backup_threshold_counts_the_next_full_set() {
        let tmp = tempfile::tempdir().unwrap();
        // E: のバックアップの置き場。空き 40 GiB・前の完全の組に無い原本 30 GiB
        let config = WatchConfig {
            original_dir: None,
            backup_dirs: Arc::new(|| vec![r"E:\ashiato-backups".into()]),
            history_file: tmp.path().join("storage").join("free-history.json"),
            probe: Arc::new(|_: &Path| {
                Some((
                    "E:".to_owned(),
                    DriveSpace {
                        total: 931 * GIB,
                        free: 40 * GIB,
                    },
                ))
            }),
            next_backup: Arc::new(|db| db + 30 * GIB),
        };
        let app = app(&tmp, Some(config)).await;
        let (code, body, text) = get(&app, testdb::user(), Auth::Web).await;
        assert_eq!(code, StatusCode::OK, "{text}");
        let line = &body["drives"][0]["lines"][0];
        assert_eq!(line["kind"], "backup");
        assert!(line["bytes"].as_u64().unwrap() >= 50 * GIB, "{text}");
        assert_eq!(body["level"], "backup_stopped", "{text}");
    }

    // Scenario: 収集アプリの資格情報では、送れない動画の件数だけが読める
    // （撮影日時・大きさ・長さとソースごとの量は返さない。code.md R7・D18（仮））
    #[tokio::test]
    async fn ch30_storage_api_collector_token_reads_counts_without_items_or_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let app = app(&tmp, Some(watch(&tmp, "D:", 931 * GIB, 400 * GIB))).await;
        let user = testdb::user();
        let sha = sha_of(&unique_bytes("big-token"));
        crate::media_tests::store(
            &app,
            vec![crate::media_tests::record(
                user,
                "c01-video",
                &sha,
                "v.mp4",
                "2026-11-03T18:20:00+09:00",
                serde_json::json!({ "size_bytes": 1_503_238_554_i64, "duration_ms": 720_000 }),
            )],
        )
        .await;
        let (code, _) = crate::media_missing_tests::post(
            &app,
            serde_json::json!([missing(user, &sha, "too_large")]),
            true,
        )
        .await;
        assert_eq!(code, StatusCode::OK);
        let (code, body, text) = get(&app, user, Auth::Bearer(TOKEN.into())).await;
        assert_eq!(code, StatusCode::OK, "{text}");
        assert_eq!(body["too_large_videos"]["count"], 1, "{text}");
        assert_eq!(
            body["too_large_videos"]["items"],
            serde_json::json!([]),
            "{text}"
        );
        assert_eq!(body["sources"], serde_json::json!([]), "{text}");
        assert!(
            !text.contains("2026-11-03") && !text.contains("720000"),
            "{text}"
        );
        assert!(body["level"].is_string() && body["drives"][0]["free_bytes"].is_u64());
        // 画面のログインでは一覧とソースごとの量が読める
        let (_, body, text) = get(&app, user, Auth::Web).await;
        assert_eq!(
            body["too_large_videos"]["items"].as_array().unwrap().len(),
            1,
            "{text}"
        );
        assert!(!body["sources"].as_array().unwrap().is_empty(), "{text}");
    }

    // 減り方の見積もりは、撮影日時が 30 日より前の原本（過去ぶんの流し込み）を数えない（code.md R12）
    #[tokio::test]
    async fn ch30_storage_api_estimate_skips_backfilled_originals() {
        let tmp = tempfile::tempdir().unwrap();
        let root = Tmp::new();
        let user = testdb::user();
        let app = App::for_test(testdb::pool().await, TOKEN)
            .with_media(MediaConfig::with_dir(root.made()))
            .with_storage_watch(Some(watch(&tmp, "D:", 931 * GIB, 400 * GIB)))
            .at(t0());
        // 新しく撮った動画（撮影日時は t0 の 2 時間前）
        let recent = unique_bytes("recent-clip");
        let sha = video(&app, user, &recent, 10).await;
        let (code, _) = put_len(&app, &sha, user, &recent, Some(recent.len())).await;
        assert_eq!(code, StatusCode::CREATED);
        // 過去ぶんの動画（1 年前に撮った）。今日届いても、これからの減り方には数えない
        let old = unique_bytes("backfilled-clip-with-a-much-longer-body-than-the-recent-one");
        let old_sha = sha_of(&old);
        crate::media_tests::store(
            &app,
            vec![crate::media_tests::record(
                user,
                "c01-video",
                &old_sha,
                "old.mp4",
                "2025-12-01T10:00:00+09:00",
                serde_json::json!({ "size_bytes": old.len() }),
            )],
        )
        .await;
        let (code, _) = put_len(&app, &old_sha, user, &old, Some(old.len())).await;
        assert_eq!(code, StatusCode::CREATED);
        // 新しく撮ったが記録を消した動画。原本は置き場に残るが、これからの減り方には数えない（code.md R22）
        let erased = unique_bytes("erased-clip-with-a-body-that-is-longer-than-the-recent");
        let erased_sha = video(&app, user, &erased, 10).await;
        let (code, _) = put_len(&app, &erased_sha, user, &erased, Some(erased.len())).await;
        assert_eq!(code, StatusCode::CREATED);
        sqlx::query(
            "UPDATE core.event SET deleted_at = now(), deleted_by = 'test'
              WHERE user_id = $1 AND payload->>'sha256' = $2",
        )
        .bind(user)
        .bind(&erased_sha)
        .execute(&app.pool)
        .await
        .unwrap();
        let (code, body, text) = get(&app, user, Auth::Web).await;
        assert_eq!(code, StatusCode::OK, "{text}");
        let drive = &body["drives"][0];
        assert_eq!(drive["estimated"], true);
        // 同じドライブに原本とバックアップがあるので 2 倍
        let expected = 2.0 * recent.len() as f64 / 30.0;
        assert!(
            (drive["daily_bytes"].as_f64().unwrap() - expected).abs() < 1e-6,
            "{text}"
        );
    }

    /// D11（仮）の反転条件（携帯の問い合わせが 1 秒を超えたら、携帯向けにレベルだけを返す口を分ける）を、
    /// 1 年分の量を入れた DB で 1 回測る（code.md R37）。量は位置 60 秒ごと 1 年（525,600 行）・写真 1 日 30 枚と
    /// 動画 1 日 3 本の 1 年分の記録と原本・大きすぎて送れない動画 50 本の欠け。呼び手（携帯の資格情報と画面）ごとに
    /// 5 回ずつ呼んで最も遅い値を出す。行は書き換えも消しもできない表に入るので、回ごとの試験の DB を汚す ——
    /// ふだんの試験とは走らせない。手で `cargo test -p ashiato-server ch30_storage_volume -- --ignored --nocapture`
    #[tokio::test]
    #[allow(clippy::print_stdout)] // 測った時間を出す口
    #[ignore = "1 年分の量を入れて時間を測る（code.md R37）。手で --ignored で走らせる"]
    async fn ch30_storage_volume_answers_within_a_second() {
        let tmp = tempfile::tempdir().unwrap();
        let config = watch(&tmp, "C:", 931 * GIB, 400 * GIB);
        let app = app(&tmp, Some(config)).await;
        let user = uuid::Uuid::new_v4();
        let start = t0() - chrono::TimeDelta::days(365);
        let inserted = std::time::Instant::now();
        // 位置・写真・動画の記録（取り込みの口を通さず、記録の形だけ同じにして入れる）
        sqlx::query(
            "INSERT INTO core.event (id, user_id, logical_source, origin, event_time, tz_offset_min, tz_id,
                                     schema_version, content_hash, raw, payload)
             SELECT gen_random_uuid(), $1, 'c01-location', 'collected', $2 + i * interval '1 minute', 540,
                    'Asia/Tokyo', 1, md5($1::text || 'loc' || i), '{\"lat\":35.68,\"lon\":139.76,\"acc_m\":8}',
                    jsonb_build_object('lat', 35.68, 'lon', 139.76, 'acc_m', 8)
               FROM generate_series(0, 525599) AS i",
        )
        .bind(user)
        .bind(start)
        .execute(&app.pool)
        .await
        .unwrap();
        for (source, per_day, size) in [
            ("c01-photo", 30_i64, 4_000_000_i64),
            ("c01-video", 3, 300_000_000),
        ] {
            sqlx::query(
                "INSERT INTO core.event (id, user_id, logical_source, external_id, device_id, origin, event_time,
                                         tz_offset_min, tz_id, schema_version, content_hash, raw, payload)
                 SELECT gen_random_uuid(), $1, $3, md5($1::text || $3 || i), 'phone-01', 'collected',
                        $2 + i * (interval '1 day' / $4), 540, 'Asia/Tokyo', 1, md5($1::text || $3 || i),
                        md5($1::text || $3 || i),
                        jsonb_build_object('kind', 'media', 'sha256', md5($1::text || $3 || i), 'media_id', i,
                                           'display_name', 'x', 'size_bytes', $5, 'duration_ms', 60000)
                   FROM generate_series(0, 365 * $4 - 1) AS i",
            )
            .bind(user)
            .bind(start)
            .bind(source)
            .bind(per_day)
            .bind(size)
            .execute(&app.pool)
            .await
            .unwrap();
            // 原本は撮って 1 時間後に届いた（動画の最後の 50 本は大きすぎて送れない）
            sqlx::query(
                "INSERT INTO core.media_original (user_id, sha256, logical_source, size_bytes, received_at)
                 SELECT $1, md5($1::text || $3 || i), $3, $5, $2 + i * (interval '1 day' / $4) + interval '1 hour'
                   FROM generate_series(0, 365 * $4 - 1 - CASE WHEN $3 = 'c01-video' THEN 50 ELSE 0 END) AS i",
            )
            .bind(user)
            .bind(start)
            .bind(source)
            .bind(per_day)
            .bind(size)
            .execute(&app.pool)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO core.media_missing (id, user_id, device_id, logical_source, sha256, reason, noticed_at)
             SELECT gen_random_uuid(), $1, 'phone-01', 'c01-video', md5($1::text || 'c01-video' || i), 'too_large', $2
               FROM generate_series(365 * 3 - 50, 365 * 3 - 1) AS i",
        )
        .bind(user)
        .bind(t0())
        .execute(&app.pool)
        .await
        .unwrap();
        sqlx::raw_sql(
            "ANALYZE core.event; ANALYZE core.media_original; ANALYZE core.media_missing",
        )
        .execute(&app.pool)
        .await
        .unwrap();
        println!("ch30_storage_volume: 入れた時間 {:?}", inserted.elapsed());

        for (who, auth) in [("携帯", true), ("画面", false)] {
            let mut slowest = std::time::Duration::ZERO;
            for _ in 0..5 {
                let began = std::time::Instant::now();
                let (code, body, text) = get(
                    &app,
                    user,
                    if auth {
                        Auth::Bearer(TOKEN.to_owned())
                    } else {
                        Auth::Web
                    },
                )
                .await;
                let took = began.elapsed();
                assert_eq!(code, StatusCode::OK, "{text}");
                assert_eq!(body["too_large_videos"]["count"], 50, "{text}");
                slowest = slowest.max(took);
            }
            println!(
                "ch30_storage_volume: {who} の GET /media/storage 5 回の最も遅い値 {slowest:?}"
            );
            assert!(
                slowest < std::time::Duration::from_secs(1),
                "{who}の応答が D11（仮）の反転条件 1 秒を超えた: {slowest:?}"
            );
        }
    }
}

#[allow(clippy::unwrap_used)]
mod wiring {
    // 本番の組み立て（`run_inner` が呼ぶ `storage_watch::config`）を、本番と同じ設定の形から組んで確かめる（code.md R3・R10・R1）。

    use std::collections::BTreeMap;
    use std::path::Path;

    use ashiato_build_stamp::Channel;

    use crate::backup::run::{next_set_estimate, BackupConfig};
    use crate::storage_watch;

    fn settings(root: &Path) -> BTreeMap<String, String> {
        [
            (
                "ASHIATO_STATE_DIR",
                root.join("state").display().to_string(),
            ),
            (
                "ASHIATO_MEDIA_DIR",
                root.join("media").display().to_string(),
            ),
            (
                "DATABASE_URL",
                "postgres://ashiato_app:x@127.0.0.1:5432/ashiato".to_owned(),
            ),
        ]
        .map(|(k, v)| (k.to_owned(), v))
        .into_iter()
        .collect()
    }

    fn backup(root: &Path, channel: Channel, extra: &[(&str, String)]) -> BackupConfig {
        let mut values = settings(root);
        values.extend(extra.iter().map(|(k, v)| ((*k).to_owned(), v.clone())));
        BackupConfig::from_values(channel, &values).unwrap()
    }

    // Scenario: 起動すると空きが 1 つ測られて残る
    #[test]
    fn ch30_wiring_config_watches_the_media_place_and_the_backup_place() {
        let tmp = tempfile::tempdir().unwrap();
        let media = tmp.path().join("media");
        let config = backup(tmp.path(), Channel::Official, &[]);
        let watch = storage_watch::config(Some(media.clone()), Some(&config), false).unwrap();
        assert_eq!(watch.original_dir, Some(media));
        assert_eq!((watch.backup_dirs)(), vec![config.sets_dir.clone()]);
        assert_eq!(
            watch.history_file,
            tmp.path()
                .join("state")
                .join("storage")
                .join("free-history.json")
        );
    }

    #[test]
    fn ch30_wiring_dev_channel_keeps_its_own_history_file() {
        let tmp = tempfile::tempdir().unwrap();
        let config = backup(tmp.path(), Channel::Dev, &[]);
        let watch = storage_watch::config(None, Some(&config), false).unwrap();
        assert_eq!(
            watch.history_file,
            tmp.path()
                .join("state")
                .join("storage")
                .join("free-history-dev.json")
        );
    }

    #[test]
    fn ch30_wiring_backup_off_drops_the_backup_drive() {
        let tmp = tempfile::tempdir().unwrap();
        let config = backup(tmp.path(), Channel::Official, &[]);
        let watch =
            storage_watch::config(Some(tmp.path().join("media")), Some(&config), true).unwrap();
        assert!((watch.backup_dirs)().is_empty());
        assert_eq!((watch.next_backup)(7), 7);
    }

    #[test]
    fn ch30_wiring_no_state_place_does_not_watch() {
        assert!(storage_watch::config(None, None, false).is_none());
    }

    // 印なし（code.md R30。バックアップの設定だけの誤りで原本のドライブの監視を止めない）
    #[test]
    fn ch30_wiring_a_bad_backup_setting_still_watches_the_media_drive() {
        let tmp = tempfile::tempdir().unwrap();
        let media = tmp.path().join("media");
        let mut values = settings(tmp.path());
        values.insert("ASHIATO_BACKUP_DIR".to_owned(), "relative/sets".to_owned());
        let backup = BackupConfig::from_values(Channel::Official, &values);
        assert!(backup.is_err(), "相対の置き場はバックアップの設定の誤り");
        let watch =
            storage_watch::from_settings(Channel::Official, &values, Some(media.clone()), &backup)
                .unwrap();
        assert_eq!(watch.original_dir, Some(media));
        assert!((watch.backup_dirs)().is_empty());
        assert_eq!(
            watch.history_file,
            tmp.path()
                .join("state")
                .join("storage")
                .join("free-history.json")
        );
    }

    #[test]
    fn ch30_wiring_from_settings_matches_the_backup_place_when_it_reads() {
        let tmp = tempfile::tempdir().unwrap();
        let values = settings(tmp.path());
        let backup = BackupConfig::from_values(Channel::Dev, &values);
        let watch = storage_watch::from_settings(Channel::Dev, &values, None, &backup).unwrap();
        assert_eq!(
            Some(watch.history_file),
            storage_watch::history_file(backup.as_ref().unwrap())
        );
        assert_eq!(
            (watch.backup_dirs)(),
            vec![backup.as_ref().unwrap().sets_dir.clone()]
        );
    }

    #[test]
    fn ch30_wiring_a_relative_state_place_does_not_watch() {
        let tmp = tempfile::tempdir().unwrap();
        let mut values = settings(tmp.path());
        values.insert("ASHIATO_STATE_DIR".to_owned(), "relative/state".to_owned());
        let backup = BackupConfig::from_values(Channel::Official, &values);
        assert!(storage_watch::from_settings(Channel::Official, &values, None, &backup).is_none());
    }

    // 選んだ置き場が読めれば、バックアップの役はそこだけに付く（既定の置き場のドライブには付けない。code.md R10）
    #[test]
    fn ch30_wiring_readable_chosen_place_is_the_only_backup_drive() {
        let tmp = tempfile::tempdir().unwrap();
        let external = tmp.path().join("external");
        let config = backup(
            tmp.path(),
            Channel::Official,
            &[
                ("ASHIATO_BACKUP_CHOSEN_DIR", external.display().to_string()),
                ("ASHIATO_BACKUP_CHOSEN_ID", "chosen-1".to_owned()),
            ],
        );
        let sets = external.join("ashiato-backups").join("sets");
        let watch = storage_watch::config(None, Some(&config), false).unwrap();
        assert_eq!(
            (watch.backup_dirs)(),
            vec![config.sets_dir.clone()],
            "選んだ置き場がまだ読めなければ既定の置き場"
        );
        std::fs::create_dir_all(&sets).unwrap();
        std::fs::write(sets.join("place.json"), br#"{"id":"chosen-1"}"#).unwrap();
        assert_eq!((watch.backup_dirs)(), vec![sets]);
    }

    // 次に取る組の見込みは、バックアップ本体と同じく前の完全の組に無い原本を数える（code.md R1・R8）
    #[test]
    fn ch30_wiring_next_backup_counts_originals_not_yet_in_a_full_set() {
        let tmp = tempfile::tempdir().unwrap();
        let media = tmp.path().join("media");
        std::fs::create_dir_all(media.join("2026").join("12")).unwrap();
        std::fs::write(
            media.join("2026").join("12").join("a.mp4"),
            vec![0_u8; 3000],
        )
        .unwrap();
        let config = backup(tmp.path(), Channel::Official, &[]);
        assert_eq!(
            next_set_estimate(&config, &config.current_place(), 500),
            3500
        );
        let watch = storage_watch::config(Some(media), Some(&config), false).unwrap();
        assert_eq!((watch.next_backup)(500), 3500);
    }

    /// 置き場 `sets` に目録だけの組を 1 つ置く（`media` は目録に載せる原本の相対の場所と大きさ）。
    fn put_set(
        sets: &Path,
        name: &str,
        kind: &str,
        seq: u64,
        media: &[(&str, u64)],
    ) -> std::path::PathBuf {
        let dir = sets.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let files: Vec<_> = media
            .iter()
            .map(|(path, size)| serde_json::json!({ "path": path, "size": size, "sha256": "00" }))
            .collect();
        let manifest = serde_json::json!({
            "kind": kind,
            "seq": seq,
            "depends_on": null,
            "taken_at": "2026-12-01T03:00:00Z",
            "db_manifest_sha256": "00",
            "place": "default",
            "media": { "files": files, "added": [], "removed": [] },
            "archive_copy": { "files": [], "added": [], "removed": [] },
            "skipped_links": 0,
        });
        std::fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
        dir
    }

    fn media_with(root: &Path, files: &[(&str, usize)]) -> std::path::PathBuf {
        let media = root.join("media");
        for (path, size) in files {
            let file = media.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, vec![0_u8; *size]).unwrap();
        }
        media
    }

    // 前の完全の組の目録に同じ場所と大きさで載っている原本は、次の組の見込みに入らない（バックアップ本体の
    // `unshared_bytes` と同じ。code.md R16）
    #[test]
    fn ch30_wiring_next_backup_skips_originals_already_in_the_last_full_set() {
        let tmp = tempfile::tempdir().unwrap();
        let media = media_with(
            tmp.path(),
            &[("2026/12/a.mp4", 3000), ("2026/12/b.mp4", 1000)],
        );
        let config = backup(tmp.path(), Channel::Official, &[]);
        put_set(
            &config.current_place().dir,
            "20261201T030000Z-full",
            "full",
            1,
            &[("2026/12/a.mp4", 3000)],
        );
        assert_eq!(
            next_set_estimate(&config, &config.current_place(), 500),
            1500,
            "DB 500 + 目録に無い b.mp4 の 1000"
        );
        let watch = storage_watch::config(Some(media), Some(&config), false).unwrap();
        assert_eq!((watch.next_backup)(500), 1500);
    }

    // 前の増分の組があれば、増分の見込み（前の増分の 2 倍）が完全の見込みより大きいときはそれを使う（code.md R16）
    #[test]
    fn ch30_wiring_next_backup_uses_twice_the_previous_incremental() {
        let tmp = tempfile::tempdir().unwrap();
        let media = media_with(tmp.path(), &[("2026/12/a.mp4", 3000)]);
        let config = backup(tmp.path(), Channel::Official, &[]);
        let sets = config.current_place().dir;
        put_set(
            &sets,
            "20261201T030000Z-full",
            "full",
            1,
            &[("2026/12/a.mp4", 3000)],
        );
        let incr = put_set(
            &sets,
            "20261202T030000Z-incr",
            "incremental",
            2,
            &[("2026/12/a.mp4", 3000)],
        );
        std::fs::create_dir_all(incr.join("media")).unwrap();
        std::fs::write(incr.join("media").join("v.mp4"), vec![0_u8; 5000]).unwrap();
        let incr_bytes = 5000 + std::fs::metadata(incr.join("manifest.json")).unwrap().len();
        assert_eq!(
            next_set_estimate(&config, &config.current_place(), 500),
            2 * incr_bytes,
            "完全の見込みは DB 500 だけ・増分は前の増分の 2 倍"
        );
        let watch = storage_watch::config(Some(media), Some(&config), false).unwrap();
        assert_eq!((watch.next_backup)(500), 2 * incr_bytes);
    }

    // 置き場を歩いて読む部分は使い回し、DB の大きさだけは毎回の値で足す（code.md R21）
    #[test]
    fn ch30_wiring_next_backup_reuses_the_walk_but_not_the_database_size() {
        let tmp = tempfile::tempdir().unwrap();
        let media = media_with(tmp.path(), &[("2026/12/a.mp4", 3000)]);
        let config = backup(tmp.path(), Channel::Official, &[]);
        let watch = storage_watch::config(Some(media.clone()), Some(&config), false).unwrap();
        assert_eq!((watch.next_backup)(500), 3500);
        std::fs::write(
            media.join("2026").join("12").join("b.mp4"),
            vec![0_u8; 1000],
        )
        .unwrap();
        assert_eq!(
            (watch.next_backup)(600),
            3600,
            "使い回す間は置き場を歩き直さない（b.mp4 はまだ数えない）が、DB は今の大きさ"
        );
        assert_eq!(
            next_set_estimate(&config, &config.current_place(), 600),
            4600,
            "歩き直せば b.mp4 も入る"
        );
    }
}
