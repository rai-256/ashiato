// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星に返さない記録（印・重複の行の印・消した・書庫の印付けの隙間。ST45 / design D11（仮）・D12（仮））。
//! 印は列を直に書いて置く（印付けの経路を通さない）。書庫の格納の後の印付けがまだ走っていない状態は、
//! 記録を直に入れて印の列を空のまま置く。
#![allow(clippy::unwrap_used)]

use axum::http::StatusCode;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::st45_read_tests::{day_uri, ids, json_of, World};

/// 印を付ける（`withheld_at` と `withheld_by` は対）。
async fn mark(w: &World, id: Uuid) {
    sqlx::query(
        "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span' WHERE id = $1",
    )
    .bind(id)
    .execute(&w.db.owner)
    .await
    .unwrap();
}

/// 有効な印の時間帯（滞在の印）を置く。
async fn span(w: &World, start: &str, end: &str) {
    sqlx::query(
        "INSERT INTO core.withhold_span (user_id, stay_id, start_at, end_at)
         VALUES ($1, $2, $3::timestamptz, $4::timestamptz)",
    )
    .bind(Uuid::nil())
    .bind(Uuid::new_v4())
    .bind(start)
    .bind(end)
    .execute(&w.db.owner)
    .await
    .unwrap();
}

/// 本人が消した滞在を置く。
async fn erased_stay(w: &World, start: &str, end: &str) {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
            schema_version, content_hash, raw, payload)
         VALUES ($1, $2, 's01-stay', 'server', 'derived', $3::timestamptz, 540, 'Asia/Tokyo',
                 1, $4, '{}', $5)",
    )
    .bind(id)
    .bind(Uuid::nil())
    .bind(start)
    .bind(Uuid::new_v4().to_string())
    .bind(json!({"end": end, "lat": 35.0, "lon": 139.0}))
    .execute(&w.db.owner)
    .await
    .unwrap();
    sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = 'user' WHERE id = $1")
        .bind(id)
        .execute(&w.db.owner)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO core.deletion_ledger (event_id, user_id, logical_source, action, cause_event_id, mark)
         VALUES ($1, $2, 's01-stay', 'erase', $1, 'user')",
    )
    .bind(id)
    .bind(Uuid::nil())
    .execute(&w.db.owner)
    .await
    .unwrap();
}

async fn read(w: &World, kind: &str, bearer: &str) -> Value {
    let (status, body) = w.get(Some(bearer), &day_uri(kind)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    json_of(&body)
}

// Scenario: 印のある記録は、承認があっても返らず、何も知らされない
#[tokio::test]
async fn st45_withhold_marked_record_is_not_returned_and_not_announced() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let src = w.source("location").await;
    let a = w.event(&src, "2026-11-10T08:00:00+09:00", json!({})).await;
    let b = w.event(&src, "2026-11-10T09:00:00+09:00", json!({})).await;
    let c = w.event(&src, "2026-11-10T10:00:00+09:00", json!({})).await;
    mark(&w, b).await;
    let body = read(&w, "location", &sat.bearer).await;
    assert_eq!(ids(&body), vec![a.to_string(), c.to_string()]);
    assert!(body["next_cursor"].is_null());
    let keys: Vec<&String> = body.as_object().unwrap().keys().collect();
    assert_eq!(keys.len(), 2, "records と next_cursor だけ: {keys:?}");
}

// Scenario: 重複の行のうち消した行だけが印を持つ記録も返らない
#[tokio::test]
async fn st45_withhold_duplicate_visit_whose_deleted_row_is_marked_is_not_returned() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "browser-history").await;
    let src = "c02-browser-history";
    sqlx::query("UPDATE core.source SET kind_id = (SELECT id FROM core.data_kind WHERE name = 'browser-history') WHERE logical_source = $1")
        .bind(src)
        .execute(&w.db.owner)
        .await
        .unwrap();
    let visit = json!({"kind": "visit", "url": "https://example.test/x"});
    let keep = w
        .event_with(
            src,
            "2026-11-10T09:00:00+09:00",
            None,
            visit.clone(),
            "h-keep",
        )
        .await;
    let gone = w
        .event_with(src, "2026-11-10T09:00:00+09:00", None, visit, "h-gone")
        .await;
    sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = 'user' WHERE id = $1")
        .bind(gone)
        .execute(&w.db.owner)
        .await
        .unwrap();
    mark(&w, gone).await;
    let body = read(&w, "browser-history", &sat.bearer).await;
    assert!(!ids(&body).contains(&keep.to_string()), "{body}");
    assert!(ids(&body).is_empty());
}

// Scenario: 同じ内容ハッシュの行の一方に印があれば、もう一方も返らない
#[tokio::test]
async fn st45_withhold_same_hash_row_of_a_marked_row_is_not_returned() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let src = w.source("location").await;
    let a = w
        .event_with(&src, "2026-11-10T09:00:00+09:00", None, json!({}), "same")
        .await;
    // 同じ内容ハッシュの行が並ぶのは、外部の識別子を持つ行が混じるとき（一意索引は持たない行だけにかかる）
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
            schema_version, content_hash, external_id, raw, payload)
         VALUES (gen_random_uuid(), $1, $2, 'dev', 'collected', '2026-11-10T09:00:00+09:00', 540,
                 'Asia/Tokyo', 1, 'same', 'ext', '{}', '{}')",
    )
    .bind(Uuid::nil())
    .bind(&src)
    .execute(&w.db.owner)
    .await
    .unwrap();
    mark(&w, a).await;
    let body = read(&w, "location", &sat.bearer).await;
    assert!(ids(&body).is_empty(), "{body}");
}

// Scenario: 印の時間帯に入る書庫の位置は、印がまだ付いていなくても返らない
#[tokio::test]
async fn st45_withhold_archive_location_in_a_marked_span_is_not_returned() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    span(&w, "2026-11-10T10:00:00+09:00", "2026-11-10T11:00:00+09:00").await;
    let inside = w
        .event(
            "c03-timeline-signal",
            "2026-11-10T10:30:00+09:00",
            json!({}),
        )
        .await;
    let other = w
        .event(
            "c03-timeline-signal",
            "2026-11-10T14:00:00+09:00",
            json!({}),
        )
        .await;
    let body = read(&w, "location", &sat.bearer).await;
    assert_eq!(ids(&body), vec![other.to_string()], "{inside}");
}

// Scenario: 消した滞在の時間に入る書庫の位置は、削除の印がまだ付いていなくても返らない
#[tokio::test]
async fn st45_withhold_archive_location_in_an_erased_stay_is_not_returned() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    erased_stay(&w, "2026-11-10T10:00:00+09:00", "2026-11-10T11:00:00+09:00").await;
    let _inside = w
        .event(
            "c03-timeline-signal",
            "2026-11-10T10:30:00+09:00",
            json!({}),
        )
        .await;
    let other = w
        .event(
            "c03-timeline-signal",
            "2026-11-10T14:00:00+09:00",
            json!({}),
        )
        .await;
    let body = read(&w, "location", &sat.bearer).await;
    assert_eq!(ids(&body), vec![other.to_string()]);
}

// Scenario: 消した記録と本文ごと消した記録は返らない
#[tokio::test]
async fn st45_withhold_deleted_and_purged_records_are_not_returned() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "window").await;
    let src = w.source("window").await;
    let keep = w.event(&src, "2026-11-10T08:00:00+09:00", json!({})).await;
    let deleted = w.event(&src, "2026-11-10T09:00:00+09:00", json!({})).await;
    let purged = w.event(&src, "2026-11-10T10:00:00+09:00", json!({})).await;
    sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = 'user' WHERE id = $1")
        .bind(deleted)
        .execute(&w.db.owner)
        .await
        .unwrap();
    // 本文ごと消す（原文を空にする）。門を通さず直に置く
    let mut tx = w.db.owner.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO core.erasure_ledger (event_id, user_id, logical_source, scope, erased_by)
         SELECT id, user_id, logical_source, 'event', 'test' FROM core.event WHERE id = $1",
    )
    .bind(purged)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("UPDATE core.event SET raw = '', payload = '{}'::jsonb WHERE id = $1")
        .bind(purged)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let body = read(&w, "window", &sat.bearer).await;
    assert_eq!(ids(&body), vec![keep.to_string()]);
}

// Scenario: 印のある記録が続く期間でも、記録の無いレスポンスにカーソルは付かない
#[tokio::test]
async fn st45_withhold_marked_run_does_not_leave_a_cursor_on_an_empty_page() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let src = w.source("location").await;
    w.events(&src, "2026-11-10T00:00:00+09:00", 1500).await;
    sqlx::query(
        "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span'
          WHERE id IN (SELECT id FROM core.event WHERE logical_source = $1
                        ORDER BY event_time LIMIT 1200)",
    )
    .bind(&src)
    .execute(&w.db.owner)
    .await
    .unwrap();
    let body = read(&w, "location", &sat.bearer).await;
    assert_eq!(body["records"].as_array().unwrap().len(), 300);
    assert!(body["next_cursor"].is_null());
}
