// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! `GET /outages` の理由の欄（CH35 Task 4 / design D5（仮））と、PC・携帯の試験が読む応答の材料
//! （`tests/fixtures/outages/ch35-*.json`。D15）が実際の応答と合っていることを、router を通して本物の PostgreSQL で確かめる。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request};
use chrono::{DateTime, Duration, Utc};
use tower::ServiceExt as _;

use super::*;
use crate::testdb;

const TOKEN: &str = "test-token-0123456789abcdef";
const SIX_HOURS: i32 = 21_600;

async fn app_at(now: DateTime<Utc>) -> App {
    App::for_test(testdb::pool().await, TOKEN)
        .at(now)
        .started(now - Duration::minutes(31))
}

async fn get(app: &App, uri: &str) -> serde_json::Value {
    let req = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .body(Body::empty())
        .unwrap();
    let res = router(app.clone()).oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn uri(user: uuid::Uuid, device: &str) -> String {
    format!("/outages?user_id={user}&device_id={device}")
}

fn rfc(now: DateTime<Utc>, ago: Duration) -> String {
    (now - ago).to_rfc3339()
}

/// 試験ごとに固有の、想定間隔 6 時間・収集開始済みのソース。最後の記録は `record_ago` 前。
async fn source(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    display_name: &str,
    record_ago: Duration,
) -> String {
    let name = testdb::source(pool, "ch35-api", SIX_HOURS).await;
    testdb::set_started_on(pool, &name, "2026-01-01").await;
    sqlx::query("UPDATE core.source SET display_name = $2 WHERE logical_source = $1")
        .bind(&name)
        .bind(display_name)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time, ingest_time,
            tz_offset_min, tz_id, schema_version, content_hash, raw, payload)
         VALUES ($1,$2,$3,'test','collected',$4::timestamptz,$4::timestamptz,
                 540,'Asia/Tokyo',1,$5,'{}','{\"lat\": 35.681234}')",
    )
    .bind(uuid::Uuid::new_v4())
    .bind(user)
    .bind(&name)
    .bind(rfc(now, record_ago))
    .bind(uuid::Uuid::new_v4().to_string())
    .execute(pool)
    .await
    .unwrap();
    name
}

/// 生存信号を置く。`unsent` は最も古い未送信を積んだ時刻（無ければ未送信 0 件）。
async fn heartbeat(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    source: &str,
    at: &str,
    unsent: Option<&str>,
) {
    sqlx::query(
        "INSERT INTO core.heartbeat
           (id, user_id, logical_source, device_id, emitted_at, received_at, capturable, blockers,
            attempts, successes, content_hash, raw, unsent_records, unsent_oldest_enqueued_at)
         VALUES ($1,$2,$3,'test',$4::timestamptz,$4::timestamptz,true,'{}',1,1,$5,'{}',
                 CASE WHEN $6::timestamptz IS NULL THEN 0 ELSE 5 END,$6::timestamptz)",
    )
    .bind(uuid::Uuid::new_v4())
    .bind(user)
    .bind(source)
    .bind(at)
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(unsent)
    .execute(pool)
    .await
    .unwrap();
}

fn item_of(body: &serde_json::Value, source: &str) -> Option<serde_json::Value> {
    body["outages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["logical_source"] == source)
        .cloned()
}

async fn ledger_count(pool: &sqlx::PgPool, user: uuid::Uuid, source: &str, kind: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM core.outage_ledger
          WHERE user_id = $1 AND logical_source = $2 AND kind = $3",
    )
    .bind(user)
    .bind(source)
    .bind(kind)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// 1 時間前に生存信号が届き、最も古い未送信を 4 日前に積んだ状態（送れていない）。
async fn not_sending(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    display_name: &str,
) -> String {
    let name = source(pool, user, now, display_name, Duration::hours(1)).await;
    heartbeat(
        pool,
        user,
        &name,
        &rfc(now, Duration::hours(1)),
        Some(&rfc(now, Duration::days(4))),
    )
    .await;
    name
}

fn unix(v: &serde_json::Value) -> i64 {
    v.as_str()
        .unwrap()
        .parse::<DateTime<Utc>>()
        .unwrap()
        .timestamp()
}

// Scenario: 送れていないソースは理由 not_sending と最も古い未送信の時刻で返る
#[tokio::test]
async fn ch35_api_not_sending_reason_and_oldest_unsent() {
    let (now, pool, user) = (Utc::now(), testdb::pool().await, testdb::user());
    let name = not_sending(&pool, user, now, "ウィンドウ").await;
    let body = get(&app_at(now).await, &uri(user, "dev-a")).await;
    let o = item_of(&body, &name).expect("送れていないソースが返らない");
    assert_eq!(o["reason"], "not_sending");
    assert_eq!(
        unix(&o["last_alive_at"]),
        (now - Duration::days(4)).timestamp()
    );
}

// Scenario: 理由の欄を足しても応答に記録の中身が含まれない
#[tokio::test]
async fn ch35_api_reason_adds_no_record_content() {
    let (now, pool, user) = (Utc::now(), testdb::pool().await, testdb::user());
    let name = not_sending(&pool, user, now, "ウィンドウ").await;
    let body = get(&app_at(now).await, &uri(user, "dev-a")).await;
    let o = item_of(&body, &name).unwrap();
    let mut keys: Vec<&String> = o.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "display_name",
            "episode_id",
            "last_alive_at",
            "logical_source",
            "reason"
        ]
    );
    let text = o.to_string();
    for needle in [
        "unsent",
        "35.681234",
        "lat",
        "payload",
        "raw",
        "url",
        "title",
    ] {
        assert!(!text.contains(needle), "{needle} が含まれる: {text}");
    }
}

// Scenario: 送れていない状態から止まっても同じ識別子が返る
#[tokio::test]
async fn ch35_api_not_sending_then_stopped_keeps_episode() {
    let (now, pool, user) = (Utc::now(), testdb::pool().await, testdb::user());
    let name = not_sending(&pool, user, now, "ウィンドウ").await;
    let first = get(&app_at(now).await, &uri(user, "dev-a")).await;
    let a = item_of(&first, &name).unwrap();
    assert_eq!(a["reason"], "not_sending");
    // 生存信号も届かないまま 20 時間たつ（最後の生存信号から 18 時間を超える）
    let later = now + Duration::hours(20);
    let second = get(&app_at(later).await, &uri(user, "dev-a")).await;
    let b = item_of(&second, &name).unwrap();
    assert_eq!(b["reason"], "stopped");
    assert_eq!(a["episode_id"], b["episode_id"]);
    assert_eq!(ledger_count(&pool, user, &name, "opened").await, 1);
}

// Scenario: 送れるようになると戻りが台帳に残る
#[tokio::test]
async fn ch35_api_recovers_when_unsent_cleared() {
    let (now, pool, user) = (Utc::now(), testdb::pool().await, testdb::user());
    let name = not_sending(&pool, user, now, "ウィンドウ").await;
    let app = app_at(now).await;
    let first = get(&app, &uri(user, "dev-a")).await;
    assert!(item_of(&first, &name).is_some());
    heartbeat(&pool, user, &name, &rfc(now, Duration::minutes(1)), None).await;
    let second = get(&app, &uri(user, "dev-a")).await;
    assert!(item_of(&second, &name).is_none(), "戻ったのに返っている");
    assert_eq!(ledger_count(&pool, user, &name, "closed").await, 1);
}

// Scenario: 送れていないで始まった途切れの台帳の行は最も古い未送信の時刻を持つ
#[tokio::test]
async fn ch35_api_opened_row_carries_oldest_unsent() {
    let (now, pool, user) = (Utc::now(), testdb::pool().await, testdb::user());
    let name = not_sending(&pool, user, now, "ウィンドウ").await;
    get(&app_at(now).await, &uri(user, "dev-a")).await;
    assert_eq!(ledger_count(&pool, user, &name, "opened").await, 1);
    let alive: DateTime<Utc> = sqlx::query_scalar(
        "SELECT last_alive_at FROM core.outage_ledger
          WHERE user_id = $1 AND logical_source = $2 AND kind = 'opened'",
    )
    .bind(user)
    .bind(&name)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(alive.timestamp(), (now - Duration::days(4)).timestamp());
}

// ---- 組で確かめる材料（D15） ----

/// 比べるとき、試験ごとに変わる識別子・時刻・論理ソース名を同じ値に置き換える（鍵・理由・表示名は残す）。
fn strip(mut body: serde_json::Value) -> serde_json::Value {
    body["judged_at"] = "<judged_at>".into();
    for o in body["outages"].as_array_mut().unwrap() {
        let m = o.as_object_mut().unwrap();
        m.insert("episode_id".into(), "<episode_id>".into());
        m.insert("last_alive_at".into(), "<last_alive_at>".into());
        m.insert("logical_source".into(), "<logical_source>".into());
    }
    body
}

/// 実際の応答のうち、この試験のソースの 1 件だけを残す（他の試験のソースを含まない）。
fn only(body: &serde_json::Value, source: &str) -> serde_json::Value {
    let o = item_of(body, source).expect("途切れが返らない");
    serde_json::json!({ "status": body["status"], "judged_at": body["judged_at"], "outages": [o] })
}

/// 材料は応答そのものの形（数値の識別子・RFC3339 の時刻・judged_at・実際の論理ソース名）で、受け取る側の型で読める。
fn fixture(text: &str) -> serde_json::Value {
    let v: serde_json::Value = serde_json::from_str(text).unwrap();
    assert!(v["judged_at"]
        .as_str()
        .unwrap()
        .parse::<DateTime<Utc>>()
        .is_ok());
    let o = &v["outages"][0];
    assert!(o["episode_id"].is_i64());
    assert!(o["last_alive_at"]
        .as_str()
        .unwrap()
        .parse::<DateTime<Utc>>()
        .is_ok());
    v
}

/// 携帯と PC の端末識別子を添えて問い合わせる（収集アプリは必ず付ける）。
async fn both_devices(
    now: DateTime<Utc>,
    user: uuid::Uuid,
    source: &str,
) -> (serde_json::Value, serde_json::Value) {
    let app = app_at(now).await;
    let phone = get(&app, &uri(user, "ch35-phone")).await;
    let pc = get(&app, &uri(user, "ch35-pc")).await;
    (strip(only(&phone, source)), strip(only(&pc, source)))
}

// 材料（D15）: 同じ形を PC と携帯の試験が読む
#[tokio::test]
async fn ch35_api_fixture_pc_not_sending() {
    let (now, pool, user) = (Utc::now(), testdb::pool().await, testdb::user());
    let name = not_sending(&pool, user, now, "PC のウィンドウ").await;
    let (phone, pc) = both_devices(now, user, &name).await;
    let want = strip(fixture(include_str!(
        "../tests/fixtures/outages/ch35-pc-not-sending.json"
    )));
    assert_eq!(phone, want);
    assert_eq!(pc, want);
}

// 材料（D15）: 同じ形を PC と携帯の試験が読む
#[tokio::test]
async fn ch35_api_fixture_pc_stopped() {
    let (now, pool, user) = (Utc::now(), testdb::pool().await, testdb::user());
    // 記録も生存信号も 18 時間を超えて来ない
    let name = source(&pool, user, now, "PC のウィンドウ", Duration::days(2)).await;
    let (phone, pc) = both_devices(now, user, &name).await;
    let want = strip(fixture(include_str!(
        "../tests/fixtures/outages/ch35-pc-stopped.json"
    )));
    assert_eq!(phone, want);
    assert_eq!(pc, want);
}

// 材料（D15）: 同じ形を PC と携帯の試験が読む
#[tokio::test]
async fn ch35_api_fixture_phone_not_sending() {
    let (now, pool, user) = (Utc::now(), testdb::pool().await, testdb::user());
    let name = not_sending(&pool, user, now, "携帯端末の位置").await;
    let (phone, pc) = both_devices(now, user, &name).await;
    let want = strip(fixture(include_str!(
        "../tests/fixtures/outages/ch35-phone-not-sending.json"
    )));
    assert_eq!(phone, want);
    assert_eq!(pc, want);
}
