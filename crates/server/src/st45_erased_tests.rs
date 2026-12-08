// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 本人が消した滞在の時間に入る記録から座標を除く（ST45 / design D16（仮）・D17（仮）・D24（仮））。
//! 幅の計算は書き出しのもの（`export::excluded_sql_scoped`）を使い回す。滞在は列を直に書いて消した状態に置く。
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use axum::http::StatusCode;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::st45_read_tests::{json_of, Sat, World};

/// 滞在を 1 つ置き、`deleted_by` で消す。置いた滞在の識別子を返す。
pub(crate) async fn stay(w: &World, start: &str, end: &str, deleted_by: &str) -> Uuid {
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
    sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = $2 WHERE id = $1")
        .bind(id)
        .bind(deleted_by)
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
    id
}

/// 本人が 10:00 から 11:00 の滞在を消した。
pub(crate) async fn erased_ten_to_eleven(w: &World) -> Uuid {
    stay(
        w,
        "2026-11-10T10:00:00+09:00",
        "2026-11-10T11:00:00+09:00",
        "user",
    )
    .await
}

async fn satellite(w: &World, kinds: &[&str]) -> Sat {
    let sat = w.satellite().await;
    for kind in kinds {
        w.approve(&sat, kind).await;
    }
    sat
}

async fn read(w: &World, sat: &Sat, kind: &str) -> Vec<Value> {
    let (status, body) = w.day(sat, kind).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    json_of(&body)["records"].as_array().unwrap().clone()
}

fn keys(payload: &Value) -> BTreeSet<&str> {
    payload
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

fn record_of(records: &[Value], id: Uuid) -> &Value {
    records
        .iter()
        .find(|r| r["id"] == id.to_string().as_str())
        .unwrap_or_else(|| panic!("{id} が返っていない: {records:?}"))
}

// Scenario: 消した滞在の時間の動画とスクリーンショットは、写真の位置の承認があっても中身を渡さない
#[tokio::test]
async fn st45_erased_video_and_screenshot_in_the_erased_time_pass_no_content() {
    let w = World::new().await;
    let sat = satellite(&w, &["video", "screenshot", "photo-location", "location"]).await;
    erased_ten_to_eleven(&w).await;
    w.event(
        "c01-video",
        "2026-11-10T10:20:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671, "duration_ms": 1000}),
    )
    .await;
    w.event(
        "c01-screenshot",
        "2026-11-10T10:40:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671}),
    )
    .await;
    for kind in ["video", "screenshot"] {
        let records = read(&w, &sat, kind).await;
        assert_eq!(records.len(), 1, "{kind}");
        assert_eq!(records[0]["payload"], json!({}), "{kind}");
    }
}

// Scenario: 消した時間の前に始まり、長さで重なる動画の中身も渡さない
#[tokio::test]
async fn st45_erased_video_starting_before_and_overlapping_by_length_passes_no_content() {
    let w = World::new().await;
    let sat = satellite(&w, &["video", "photo-location", "location"]).await;
    erased_ten_to_eleven(&w).await;
    let video = w
        .event(
            "c01-video",
            "2026-11-10T09:58:00+09:00",
            json!({"lat": 35.6812, "lon": 139.7671, "duration_ms": 300_000}),
        )
        .await;
    // 長さが 1 分なら 10:00 に届かないので、座標は承認のとおり渡る
    let short = w
        .event(
            "c01-video",
            "2026-11-10T09:30:00+09:00",
            json!({"lat": 35.6812, "lon": 139.7671, "duration_ms": 60_000}),
        )
        .await;
    let records = read(&w, &sat, "video").await;
    assert_eq!(record_of(&records, video)["payload"], json!({}));
    assert_eq!(
        keys(&record_of(&records, short)["payload"]),
        BTreeSet::from(["duration_ms", "lat", "lon"])
    );
}

// Scenario: 消した時間の前に始まり重なるウィンドウの題名も除く
#[tokio::test]
async fn st45_erased_window_starting_before_and_overlapping_loses_its_title() {
    let w = World::new().await;
    let sat = satellite(&w, &["window", "location"]).await;
    erased_ten_to_eleven(&w).await;
    let before = w
        .event(
            "c02-window",
            "2026-11-10T09:50:00+09:00",
            json!({"app": "browser", "title": "35.6812, 139.7671 - Google マップ"}),
        )
        .await;
    w.event(
        "c02-window",
        "2026-11-10T10:20:00+09:00",
        json!({"app": "memo"}),
    )
    .await;
    let records = read(&w, &sat, "window").await;
    assert_eq!(records.len(), 2);
    assert_eq!(
        keys(&record_of(&records, before)["payload"]),
        BTreeSet::from(["app"])
    );
}

// ページの最後の記録の幅は、ページの外の次の記録で決まる
#[tokio::test]
async fn st45_erased_width_of_the_last_record_of_a_page_comes_from_the_next_record_outside_it() {
    let w = World::new().await;
    let sat = satellite(&w, &["window", "location"]).await;
    erased_ten_to_eleven(&w).await;
    // 08:00 から 1 秒おきに 999 件、ページの最後が 09:50（座標の題名）、ページの外の次が 09:55
    // （消した時間 10:00〜11:00 の手前で終わる。次の記録をページの中だけで探すと幅が今まで伸びて除かれてしまう）
    w.events("c02-window", "2026-11-10T08:00:00+09:00", 999)
        .await;
    let last = w
        .event(
            "c02-window",
            "2026-11-10T09:50:00+09:00",
            json!({"app": "browser", "title": "35.6812, 139.7671 - Google マップ"}),
        )
        .await;
    w.event(
        "c02-window",
        "2026-11-10T09:55:00+09:00",
        json!({"app": "memo"}),
    )
    .await;
    let (status, body) = w.day(&sat, "window").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let body = json_of(&body);
    let records = body["records"].as_array().unwrap();
    assert_eq!(records.len(), 1000);
    assert!(body["next_cursor"].is_string(), "次のページがあるはず");
    let record = record_of(records, last);
    assert_eq!(keys(&record["payload"]), BTreeSet::from(["app", "title"]));
}

// Scenario: 消した滞在の時間の PC の閲覧と主観は座標の欄を除き、場所は中身を渡さない
#[tokio::test]
async fn st45_erased_browsing_and_subjective_lose_coordinate_fields_and_place_passes_no_content() {
    let w = World::new().await;
    let sat = satellite(&w, &["browser-history", "subjective", "place", "location"]).await;
    erased_ten_to_eleven(&w).await;
    let browse = w
        .event(
            "c02-browser-history",
            "2026-11-10T10:30:00+09:00",
            json!({"kind": "visit", "url": "https://example.test/?ll=35.6812%2C139.7671", "domain": "example.test"}),
        )
        .await;
    let feeling = w
        .event(
            "s01-feeling",
            "2026-11-10T10:45:00+09:00",
            json!({"note": "ここ 35.6812,139.7671", "scale": 4}),
        )
        .await;
    let place = w
        .event(
            "s01-place",
            "2026-11-10T10:50:00+09:00",
            json!({"lat": 35.6812, "lon": 139.7671, "name": "自宅"}),
        )
        .await;
    let browse_records = read(&w, &sat, "browser-history").await;
    let payload = &record_of(&browse_records, browse)["payload"];
    assert!(payload.get("url").is_none(), "{payload}");
    assert!(payload.get("domain").is_some(), "{payload}");
    let feeling_records = read(&w, &sat, "subjective").await;
    assert_eq!(
        record_of(&feeling_records, feeling)["payload"],
        json!({"scale": 4})
    );
    let place_records = read(&w, &sat, "place").await;
    assert_eq!(record_of(&place_records, place)["payload"], json!({}));
}

// Scenario: 消した滞在の時間でも、緯度経度を持たない論理ソースの座標の無い欄はそのまま渡す
#[tokio::test]
async fn st45_erased_a_source_without_coordinates_keeps_its_fields_without_coordinates() {
    let w = World::new().await;
    let sat = satellite(&w, &["window"]).await;
    erased_ten_to_eleven(&w).await;
    w.event(
        "c02-window",
        "2026-11-10T10:30:00+09:00",
        json!({"app": "word", "title": "報告書.docx - Word"}),
    )
    .await;
    let records = read(&w, &sat, "window").await;
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0]["payload"],
        json!({"app": "word", "title": "報告書.docx - Word"})
    );
}

// Scenario: 登録簿のどの論理ソースからも、消した滞在の時間の座標は渡らない
#[tokio::test]
async fn st45_erased_no_registered_source_passes_coordinates_from_the_erased_time() {
    let w = World::new().await;
    erased_ten_to_eleven(&w).await;
    // 登録簿の全論理ソースを DB から読む（名前を手で並べない）
    let sources: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.logical_source, k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id
          WHERE k.name <> 'unclassified' AND NOT k.field_only
          ORDER BY s.logical_source",
    )
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert!(sources.len() >= 20, "{sources:?}");
    let kinds: Vec<String> =
        sqlx::query_scalar("SELECT name FROM core.data_kind WHERE name <> 'unclassified'")
            .fetch_all(&w.db.owner)
            .await
            .unwrap();
    let sat = w.satellite().await;
    for kind in &kinds {
        w.approve(&sat, kind).await;
    }
    for (source, _) in &sources {
        w.event(
            source,
            "2026-11-10T10:30:00+09:00",
            json!({
                "lat": 35.6812, "lon": 139.7671, "note": "35.6812,139.7671",
                "position": [35.6812, 139.7671]
            }),
        )
        .await;
    }
    let distinct: BTreeSet<&str> = sources.iter().map(|(_, k)| k.as_str()).collect();
    let mut seen_sources = BTreeSet::new();
    for kind in distinct {
        for record in read(&w, &sat, kind).await {
            let body = record["payload"].to_string();
            let source = record["logical_source"].as_str().unwrap();
            assert!(!body.contains("35.6812"), "{source} ({kind}): {body}");
            for key in ["lat", "lon", "note", "position"] {
                assert!(
                    record["payload"].get(key).is_none(),
                    "{source} ({kind}): {key}"
                );
            }
            seen_sources.insert(source.to_owned());
        }
    }
    // 返らなかった論理ソースは、消した滞在の位置と時間に入る位置の記録として門が丸ごと除くもの（座標は渡らない側）
    assert!(seen_sources.len() >= 15, "{seen_sources:?}");
}

// Scenario: 消した滞在の時間の外の写真は、承認どおりに撮影位置を渡す
#[tokio::test]
async fn st45_erased_a_photo_outside_the_erased_time_passes_its_position() {
    let w = World::new().await;
    let sat = satellite(&w, &["photo", "photo-location"]).await;
    erased_ten_to_eleven(&w).await;
    w.event(
        "c01-photo",
        "2026-11-10T12:00:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671}),
    )
    .await;
    let records = read(&w, &sat, "photo").await;
    assert_eq!(records.len(), 1);
    assert_eq!(keys(&records[0]["payload"]), BTreeSet::from(["lat", "lon"]));
}

// Scenario: 消した滞在を戻すと、次のリクエストから座標を渡す
#[tokio::test]
async fn st45_erased_restoring_the_stay_gives_coordinates_from_the_next_request() {
    let w = World::new().await;
    let sat = satellite(&w, &["photo", "photo-location"]).await;
    let stay = erased_ten_to_eleven(&w).await;
    w.event(
        "c01-photo",
        "2026-11-10T10:20:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671}),
    )
    .await;
    let first = read(&w, &sat, "photo").await;
    assert_eq!(first[0]["payload"], json!({}));
    sqlx::query("UPDATE core.event SET deleted_at = NULL, deleted_by = NULL WHERE id = $1")
        .bind(stay)
        .execute(&w.db.owner)
        .await
        .unwrap();
    let second = read(&w, &sat, "photo").await;
    assert_eq!(keys(&second[0]["payload"]), BTreeSet::from(["lat", "lon"]));
}

// Scenario: 作り直しで消えた滞在の時間では、座標を除かない
#[tokio::test]
async fn st45_erased_a_stay_removed_by_a_rebuild_does_not_count_as_erased() {
    let w = World::new().await;
    let sat = satellite(&w, &["photo", "photo-location"]).await;
    stay(
        &w,
        "2026-11-10T10:00:00+09:00",
        "2026-11-10T11:00:00+09:00",
        &format!("{}test", crate::stay_store::REBUILD_PREFIX),
    )
    .await;
    w.event(
        "c01-photo",
        "2026-11-10T10:20:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671}),
    )
    .await;
    let records = read(&w, &sat, "photo").await;
    assert_eq!(keys(&records[0]["payload"]), BTreeSet::from(["lat", "lon"]));
}

// Scenario: 消した滞在の時間には、緯度経度を持たない論理ソースの記録からも、キー・混ざった配列・前置きの名前の座標が渡らない
#[tokio::test]
async fn st45_erased_hidden_coordinate_shapes_do_not_reach_satellites() {
    let w = World::new().await;
    let sat = satellite(&w, &["browser-history", "location"]).await;
    erased_ten_to_eleven(&w).await;
    let shapes = crate::st45_fields_tests::hidden_coordinate_shapes();
    let mut expected = std::collections::BTreeMap::new();
    for (i, (payload, want)) in shapes.into_iter().enumerate() {
        let id = w
            .event(
                "c02-browser-history",
                &format!("2026-11-10T10:1{i}:00+09:00"),
                payload,
            )
            .await;
        expected.insert(id.to_string(), want);
    }
    let (status, body) = w.day(&sat, "browser-history").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(!body.contains("35.6812"), "{body}");
    let records = json_of(&body)["records"].as_array().unwrap().clone();
    assert_eq!(records.len(), expected.len());
    for r in &records {
        assert_eq!(
            &r["payload"],
            &expected[r["id"].as_str().unwrap()],
            "{}",
            r["id"]
        );
    }
    let removed: Vec<Value> =
        sqlx::query_scalar("SELECT removed FROM core.satellite_read_record ORDER BY ord")
            .fetch_all(&w.db.owner)
            .await
            .unwrap();
    assert_eq!(removed[1], json!([{"path": "", "reason": "erased-stay"}]));
    assert_eq!(
        removed[0],
        json!([{"path": "/visits", "key": true, "reason": "erased-stay"}])
    );
}
