// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 送れていないソースの判定の材料（`outage_store::inputs` の `latest_unsent_oldest_at`）を、
//! 本物の PostgreSQL に生存信号を置いて見る（CH35 Task 3 / design D1・D4（仮））。`inputs` → `judge` の結果で確かめる。
#![allow(clippy::unwrap_used)]

use crate::outage::{judge, Reason};
use crate::outage_store::inputs;
use crate::testdb;
use chrono::{DateTime, Duration, Utc};

const SIX_HOURS: i32 = 21_600;

fn rfc(now: DateTime<Utc>, ago: Duration) -> String {
    (now - ago).to_rfc3339()
}

/// 生存信号を直に置く。`unsent` は最も古い未送信を積んだ時刻（無ければ NULL）、`received` は受け取った時刻。
async fn put_hb(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    source: &str,
    emitted: &str,
    received: &str,
    capturable: bool,
    unsent: Option<&str>,
) {
    let blockers: Vec<String> = if capturable {
        vec![]
    } else {
        vec!["permission".into()]
    };
    sqlx::query(
        "INSERT INTO core.heartbeat
           (id, user_id, logical_source, device_id, emitted_at, received_at, capturable, blockers,
            attempts, successes, content_hash, raw, unsent_records, unsent_oldest_enqueued_at)
         VALUES ($1,$2,$3,'test',$4::timestamptz,$5::timestamptz,$6,$7,1,1,$8,'{}',
                 CASE WHEN $9::timestamptz IS NULL THEN 0 ELSE 5 END,$9::timestamptz)",
    )
    .bind(uuid::Uuid::new_v4())
    .bind(user)
    .bind(source)
    .bind(emitted)
    .bind(received)
    .bind(capturable)
    .bind(&blockers)
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(unsent)
    .execute(pool)
    .await
    .unwrap();
}

/// 位置のソース（想定間隔 6 時間・収集開始済み）。最後の記録は `record_ago` 前。
async fn location(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    record_ago: Duration,
) -> String {
    let name = testdb::source(pool, "ch35-outage", SIX_HOURS).await;
    testdb::set_started_on(pool, &name, "2026-01-01").await;
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time, ingest_time,
            tz_offset_min, tz_id, schema_version, content_hash, raw, payload)
         VALUES ($1,$2,$3,'test','collected',$4::timestamptz,$4::timestamptz,
                 540,'Asia/Tokyo',1,$5,'{}','{}')",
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

async fn verdict(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    name: &str,
) -> Option<Reason> {
    let s = inputs(pool, user, now)
        .await
        .unwrap()
        .into_iter()
        .find(|s| s.logical_source == name)
        .unwrap();
    judge(&[s], now).into_iter().next().map(|o| o.reason)
}

// Scenario: 判定に使うのは最も新しい生存信号の未送信
#[tokio::test]
async fn ch35_inputs_latest_heartbeat_only() {
    let pool = testdb::pool().await;
    let (u, now) = (testdb::user(), Utc::now());
    let name = location(&pool, u, now, Duration::hours(1)).await;
    let (old, new) = (rfc(now, Duration::hours(7)), rfc(now, Duration::hours(1)));
    put_hb(
        &pool,
        u,
        &name,
        &old,
        &old,
        true,
        Some(&rfc(now, Duration::hours(20))),
    )
    .await;
    put_hb(&pool, u, &name, &new, &new, true, None).await;
    assert_eq!(verdict(&pool, u, now, &name).await, None);
}

// Scenario: 取れない状態の生存信号の未送信も判定に使う
#[tokio::test]
async fn ch35_inputs_uncapturable_heartbeat_counts() {
    let pool = testdb::pool().await;
    let (u, now) = (testdb::user(), Utc::now());
    let name = location(&pool, u, now, Duration::hours(2)).await;
    let hb = rfc(now, Duration::hours(1));
    put_hb(
        &pool,
        u,
        &name,
        &hb,
        &hb,
        false,
        Some(&rfc(now, Duration::hours(19))),
    )
    .await;
    assert_eq!(
        verdict(&pool, u, now, &name).await,
        Some(Reason::NotSending)
    );
}

// Scenario: 発信時刻がいまより後の生存信号は受け取った時刻で並べる
#[tokio::test]
async fn ch35_inputs_future_emitted_sorts_by_received() {
    let pool = testdb::pool().await;
    let (u, now) = (testdb::user(), Utc::now());
    let name = location(&pool, u, now, Duration::hours(1)).await;
    let future = rfc(now, -Duration::days(365));
    put_hb(
        &pool,
        u,
        &name,
        &future,
        &rfc(now, Duration::hours(10)),
        true,
        None,
    )
    .await;
    let hb = rfc(now, Duration::hours(2));
    put_hb(
        &pool,
        u,
        &name,
        &hb,
        &hb,
        true,
        Some(&rfc(now, Duration::hours(20))),
    )
    .await;
    assert_eq!(
        verdict(&pool, u, now, &name).await,
        Some(Reason::NotSending)
    );
}

// Scenario: 積んだ時刻が発信時刻より後なら発信時刻で数える
#[tokio::test]
async fn ch35_inputs_enqueued_after_emitted_is_clamped() {
    let pool = testdb::pool().await;
    let (u, now) = (testdb::user(), Utc::now());
    let name = location(&pool, u, now, Duration::hours(1)).await;
    let hb = rfc(now, Duration::hours(19));
    put_hb(
        &pool,
        u,
        &name,
        &hb,
        &hb,
        true,
        Some(&rfc(now, -Duration::days(365))),
    )
    .await;
    let s = inputs(&pool, u, now)
        .await
        .unwrap()
        .into_iter()
        .find(|s| s.logical_source == name)
        .unwrap();
    assert_eq!(
        s.latest_unsent_oldest_at.map(|t| t.timestamp()),
        Some((now - Duration::hours(19)).timestamp())
    );
    assert_eq!(
        verdict(&pool, u, now, &name).await,
        Some(Reason::NotSending)
    );
}
