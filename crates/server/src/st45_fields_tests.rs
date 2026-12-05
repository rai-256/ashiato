// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星に渡す記録から承認していない種類の欄を除く・記録の形を固定する（ST45 / design D6・D7（仮）・D13（仮）・D15（仮））。
//! 試験ごとの使い捨ての DB に記録を直に入れ、router を通して確かめる。
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use axum::http::StatusCode;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::st45_read_tests::{day_uri, ids, json_of, Sat, World};

const MAPS_URL: &str = "https://www.google.com/maps/@35.6812,139.7671,15z";

/// 論理ソースの今の種類を `kind` にする（登録簿の行のまま使う）。
async fn set_kind(w: &World, source: &str, kind: &str) {
    sqlx::query(
        "UPDATE core.source SET kind_id = (SELECT id FROM core.data_kind WHERE name = $2)
          WHERE logical_source = $1",
    )
    .bind(source)
    .bind(kind)
    .execute(&w.db.owner)
    .await
    .unwrap();
}

/// 実行時に足される論理ソース（マイアクティビティの製品）を登録簿に置く。
async fn add_source(w: &World, source: &str, kind: &str) {
    sqlx::query(
        "INSERT INTO core.source
           (logical_source, display_name, expected_gap_sec, registered_at, external_id_kind)
         VALUES ($1, $1, 21600, '2000-01-01'::date::timestamp AT TIME ZONE 'Asia/Tokyo', 'none')
         ON CONFLICT (logical_source) DO NOTHING",
    )
    .bind(source)
    .execute(&w.db.owner)
    .await
    .unwrap();
    set_kind(w, source, kind).await;
}

/// 衛星を 1 つ置き、`kinds` の読む承認を付ける。
async fn satellite(w: &World, kinds: &[&str]) -> Sat {
    let sat = w.satellite().await;
    for kind in kinds {
        w.approve(&sat, kind).await;
    }
    sat
}

/// 11-10 の 1 日を `kind` で読んだ記録の並び。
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

/// DB の記録の解析した値と内容ハッシュ。
async fn stored(w: &World, id: Uuid) -> (Value, String) {
    sqlx::query_as("SELECT payload, content_hash FROM core.event WHERE id = $1")
        .bind(id)
        .fetch_one(&w.db.owner)
        .await
        .unwrap()
}

// Scenario: 写真を承認し写真の位置を承認していない衛星には、撮影位置を除いて写真を渡す
#[tokio::test]
async fn st45_fields_photo_without_photo_location_drops_the_position() {
    let w = World::new().await;
    let sat = satellite(&w, &["photo"]).await;
    w.event(
        "c01-photo",
        "2026-11-10T09:00:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671, "width": 4000}),
    )
    .await;
    let records = read(&w, &sat, "photo").await;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["payload"], json!({"width": 4000}));
}

// Scenario: 欄を除いて渡しても、DB の記録は書き換わらない
#[tokio::test]
async fn st45_fields_stripping_does_not_rewrite_the_stored_record() {
    let w = World::new().await;
    let sat = satellite(&w, &["photo"]).await;
    let id = w
        .event(
            "c01-photo",
            "2026-11-10T09:00:00+09:00",
            json!({"lat": 35.6812, "lon": 139.7671, "width": 4000}),
        )
        .await;
    let before = stored(&w, id).await;
    assert_eq!(read(&w, &sat, "photo").await.len(), 1);
    let after = stored(&w, id).await;
    assert_eq!(keys(&after.0), BTreeSet::from(["lat", "lon", "width"]));
    assert_eq!(after, before);
}

// Scenario: 写真の位置も承認した衛星には、撮影位置を渡す
#[tokio::test]
async fn st45_fields_photo_location_approval_passes_the_position() {
    let w = World::new().await;
    let sat = satellite(&w, &["photo", "photo-location"]).await;
    w.event(
        "c01-photo",
        "2026-11-10T09:00:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671, "width": 4000}),
    )
    .await;
    let records = read(&w, &sat, "photo").await;
    assert_eq!(records.len(), 1);
    assert_eq!(
        keys(&records[0]["payload"]),
        BTreeSet::from(["lat", "lon", "width"])
    );
}

// Scenario: 位置を承認していない衛星には、PC の閲覧の URL と題名の座標を欄ごと除く
#[tokio::test]
async fn st45_fields_pc_browsing_url_and_title_with_coordinates_are_dropped() {
    let w = World::new().await;
    let sat = satellite(&w, &["browser-history"]).await;
    let src = "c02-browser-history";
    w.event(
        src,
        "2026-11-10T09:00:00+09:00",
        json!({"url": MAPS_URL, "title": "地図"}),
    )
    .await;
    w.event(
        src,
        "2026-11-10T10:00:00+09:00",
        json!({"url": "https://example.test/map", "title": "35°40'52\"N 139°46'01\"E - Google マップ"}),
    )
    .await;
    w.event(
        src,
        "2026-11-10T11:00:00+09:00",
        json!({"url": "https://example.test/", "title": "表紙"}),
    )
    .await;
    let records = read(&w, &sat, "browser-history").await;
    assert_eq!(records.len(), 3);
    assert_eq!(keys(&records[0]["payload"]), BTreeSet::from(["title"]));
    assert_eq!(keys(&records[1]["payload"]), BTreeSet::from(["url"]));
    assert_eq!(
        keys(&records[2]["payload"]),
        BTreeSet::from(["title", "url"])
    );
}

// Scenario: 位置を承認していない衛星には、ウィンドウの題名と URL・ひとことの座標を欄ごと除く
#[tokio::test]
async fn st45_fields_window_title_url_and_note_with_coordinates_are_dropped() {
    let w = World::new().await;
    let sat = satellite(&w, &["window", "subjective"]).await;
    w.event(
        "c02-window",
        "2026-11-10T09:00:00+09:00",
        json!({"app": "memo", "title": "35.6812, 139.7671"}),
    )
    .await;
    w.event(
        "c02-window",
        "2026-11-10T10:00:00+09:00",
        json!({"app": "browser", "url": "https://example.test/?ll=35.6812%2C139.7671"}),
    )
    .await;
    w.event(
        "s01-feeling",
        "2026-11-10T11:00:00+09:00",
        json!({"note": "ここ 35.6812,139.7671", "scale": 4}),
    )
    .await;
    let windows = read(&w, &sat, "window").await;
    assert_eq!(windows.len(), 2);
    assert_eq!(keys(&windows[0]["payload"]), BTreeSet::from(["app"]));
    assert_eq!(keys(&windows[1]["payload"]), BTreeSet::from(["app"]));
    let feelings = read(&w, &sat, "subjective").await;
    assert_eq!(feelings.len(), 1);
    assert_eq!(keys(&feelings[0]["payload"]), BTreeSet::from(["scale"]));
}

// Scenario: 原文には無く解析した値の文字列にだけある座標も除く
#[tokio::test]
async fn st45_fields_a_coordinate_only_in_the_parsed_string_is_dropped() {
    let w = World::new().await;
    let sat = satellite(&w, &["browser-history"]).await;
    // 原文は座標を持たない（`World::event` の原文は `{}`）
    w.event(
        "c02-browser-history",
        "2026-11-10T09:00:00+09:00",
        json!({"url": "https://example.test/place/data=!3d35.6812!4d139.7671"}),
    )
    .await;
    let records = read(&w, &sat, "browser-history").await;
    assert_eq!(records.len(), 1);
    assert!(keys(&records[0]["payload"]).is_empty(), "{records:?}");
}

// Scenario: 位置を承認していない衛星には、欄の表に無い座標の名前の欄もどの深さでも除く
#[tokio::test]
async fn st45_fields_coordinate_named_keys_are_dropped_at_any_depth() {
    let w = World::new().await;
    let sat = satellite(&w, &["health"]).await;
    let src = w.source("health").await;
    w.event(
        &src,
        "2026-11-10T09:00:00+09:00",
        json!({
            "steps": 1200,
            "where": {"Latitude": 35.6812, "lngE7": 1397671000i64},
            "route": [35.6812, 139.7671],
            "splits": [5, 12]
        }),
    )
    .await;
    let records = read(&w, &sat, "health").await;
    assert_eq!(
        records[0]["payload"],
        json!({"steps": 1200, "where": {}, "splits": [5, 12]})
    );
}

// Scenario: 配列の中の文字列に座標があれば、その配列を持つキーごと除く
#[tokio::test]
async fn st45_fields_an_array_with_a_coordinate_string_is_dropped_with_its_key() {
    let w = World::new().await;
    let sat = satellite(&w, &["browser-history"]).await;
    w.event(
        "c02-browser-history",
        "2026-11-10T09:00:00+09:00",
        json!({
            "url": "https://example.test/a",
            "redirects": ["https://example.test/b", "https://maps.example/?q=35.6812,139.7671"],
            "pages": [
                {"title": "地図", "url": "https://maps.example/@35.6812,139.7671"},
                {"title": "表紙"}
            ]
        }),
    )
    .await;
    let records = read(&w, &sat, "browser-history").await;
    assert_eq!(
        records[0]["payload"],
        json!({"url": "https://example.test/a", "pages": [{"title": "地図"}, {"title": "表紙"}]})
    );
}

// Scenario: 書庫の閲覧の URL の座標も、位置を承認していない衛星には欄ごと除く
#[tokio::test]
async fn st45_fields_archive_browsing_url_with_coordinates_is_dropped() {
    let w = World::new().await;
    let sat = satellite(&w, &["search-watch"]).await;
    let src = "c03-myactivity-st45fields";
    add_source(&w, src, "search-watch").await;
    w.event(
        src,
        "2026-11-10T09:00:00+09:00",
        json!({"url": MAPS_URL, "title": "見た動画"}),
    )
    .await;
    let records = read(&w, &sat, "search-watch").await;
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["payload"], json!({"title": "見た動画"}));
}

// Scenario: 位置を承認した衛星には、文字列の欄の座標も座標の名前の欄も渡す
#[tokio::test]
async fn st45_fields_location_approval_passes_string_and_named_coordinates() {
    let w = World::new().await;
    let sat = satellite(&w, &["location", "browser-history"]).await;
    w.event(
        "c02-browser-history",
        "2026-11-10T09:00:00+09:00",
        json!({"url": MAPS_URL, "lat": 35.6812}),
    )
    .await;
    let records = read(&w, &sat, "browser-history").await;
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0]["payload"],
        json!({"url": MAPS_URL, "lat": 35.6812})
    );
}

// Scenario: 位置・滞在・場所の種類の記録は、その種類の承認で座標ごと渡す
#[tokio::test]
async fn st45_fields_stay_and_place_pass_coordinates_with_their_own_approval() {
    let w = World::new().await;
    let sat = satellite(&w, &["stay", "place"]).await;
    let coords = json!({"lat": 35.6812, "lon": 139.7671});
    w.event("s01-stay", "2026-11-10T09:00:00+09:00", coords.clone())
        .await;
    w.event("s01-place", "2026-11-10T10:00:00+09:00", coords.clone())
        .await;
    for kind in ["stay", "place"] {
        let records = read(&w, &sat, kind).await;
        assert_eq!(records.len(), 1, "{kind}");
        assert_eq!(records[0]["payload"], coords, "{kind}");
    }
}

// Scenario: 登録簿のどの論理ソースも、位置が中身の種類か除く側のどちらかで扱われる
#[tokio::test]
async fn st45_fields_every_registered_source_is_either_position_content_or_stripped() {
    let w = World::new().await;
    // 登録簿の全論理ソースを DB から読む（名前を手で並べない）
    let sources: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.logical_source, k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id
          WHERE k.name NOT IN ('location', 'unclassified') AND NOT k.field_only
          ORDER BY s.logical_source",
    )
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert!(sources.len() >= 20, "{sources:?}");
    let kinds: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM core.data_kind WHERE name NOT IN ('location', 'unclassified')",
    )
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
            "2026-11-10T09:00:00+09:00",
            json!({"lat": 35.6812, "note": "35.6812,139.7671"}),
        )
        .await;
    }
    let distinct: BTreeSet<&str> = sources.iter().map(|(_, k)| k.as_str()).collect();
    let mut seen = 0;
    for kind in distinct {
        for record in read(&w, &sat, kind).await {
            let source = record["logical_source"].as_str().unwrap();
            let payload = keys(&record["payload"]);
            let expected: BTreeSet<&str> = if matches!(kind, "stay" | "place") {
                BTreeSet::from(["lat", "note"])
            } else if matches!(
                source,
                "c01-photo" | "c01-image" | "c01-screenshot" | "c01-video"
            ) {
                BTreeSet::from(["lat"])
            } else {
                BTreeSet::new()
            };
            assert_eq!(payload, expected, "{source} ({kind})");
            seen += 1;
        }
    }
    assert_eq!(seen, sources.len());
}

// Scenario: 記録は決まったフィールドだけを持つ
#[tokio::test]
async fn st45_fields_a_record_has_only_the_fixed_fields() {
    let w = World::new().await;
    let sat = satellite(&w, &["location"]).await;
    let src = w.source("location").await;
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
            schema_version, content_hash, raw, payload)
         VALUES (gen_random_uuid(), $1, $2, 'phone-1', 'collected', '2026-11-10T09:00:00+09:00', 540,
                 'Asia/Tokyo', 1, 'hash-st45-fields-0001', 'RAW-ORIGINAL-TEXT', '{\"lat\": 1.5}')",
    )
    .bind(Uuid::nil())
    .bind(&src)
    .execute(&w.db.owner)
    .await
    .unwrap();
    let (status, body) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let parsed = json_of(&body);
    let record = &parsed["records"][0];
    assert_eq!(
        keys(record),
        BTreeSet::from([
            "id",
            "logical_source",
            "kind",
            "event_time",
            "end_time",
            "tz_offset_min",
            "tz_id",
            "origin",
            "schema_version",
            "payload"
        ])
    );
    assert_eq!(record["kind"], "location");
    assert_eq!(record["event_time"], "2026-11-10T00:00:00.000000Z");
    assert!(record["end_time"].is_null());
    assert_eq!(record["tz_offset_min"], 540);
    assert_eq!(record["tz_id"], "Asia/Tokyo");
    for secret in ["phone-1", "RAW-ORIGINAL-TEXT", "hash-st45-fields-0001"] {
        assert!(!body.contains(secret), "{secret} が本文にある: {body}");
    }
}

// Scenario: 終わりの時刻を持つ記録は end_time を返す
#[tokio::test]
async fn st45_fields_a_record_with_an_end_time_returns_it() {
    let w = World::new().await;
    let sat = satellite(&w, &["stay"]).await;
    let src = w.source("stay").await;
    w.event_with(
        &src,
        "2026-11-10T10:00:00+09:00",
        Some("2026-11-10T11:30:00+09:00"),
        json!({}),
        "h-stay",
    )
    .await;
    let records = read(&w, &sat, "stay").await;
    assert_eq!(records[0]["event_time"], "2026-11-10T01:00:00.000000Z");
    assert_eq!(records[0]["end_time"], "2026-11-10T02:30:00.000000Z");
}

// Scenario: 続いた時間のキーだけを持つ記録の end_time は null
#[tokio::test]
async fn st45_fields_a_duration_key_alone_leaves_end_time_null() {
    let w = World::new().await;
    let sat = satellite(&w, &["video"]).await;
    w.event(
        "c01-video",
        "2026-11-10T09:00:00+09:00",
        json!({"duration_ms": 300000}),
    )
    .await;
    let records = read(&w, &sat, "video").await;
    assert!(records[0]["end_time"].is_null());
    assert_eq!(records[0]["payload"], json!({"duration_ms": 300000}));
}

// Scenario: 欄を除いた記録に、除いたことは添えられない
#[tokio::test]
async fn st45_fields_a_stripped_record_carries_no_sign_of_the_removal() {
    let w = World::new().await;
    let sat = satellite(&w, &["photo"]).await;
    w.event(
        "c01-photo",
        "2026-11-10T09:00:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671, "width": 4000}),
    )
    .await;
    let (status, body) = w.get(Some(&sat.bearer), &day_uri("photo")).await;
    assert_eq!(status, StatusCode::OK);
    let parsed = json_of(&body);
    assert_eq!(keys(&parsed), BTreeSet::from(["next_cursor", "records"]));
    let payload = &parsed["records"][0]["payload"];
    assert!(payload.get("lat").is_none() && payload.get("lon").is_none());
    assert_eq!(keys(&parsed["records"][0]).len(), 10);
    for word in ["lat", "lon", "removed", "stripped", "photo-location"] {
        assert!(!body.contains(word), "{word} が本文にある: {body}");
    }
}

// Scenario: 前の版・文字起こし・原本は記録を読むエンドポイントで返らない
#[tokio::test]
async fn st45_fields_versions_transcripts_and_originals_are_not_returned() {
    let w = World::new().await;
    let sat = satellite(&w, &["screenshot", "photo"]).await;
    let shot = w
        .event(
            "c01-screenshot",
            "2026-11-10T09:00:00+09:00",
            json!({"w": 1}),
        )
        .await;
    let photo = w
        .event(
            "c01-photo",
            "2026-11-10T10:00:00+09:00",
            json!({"width": 4000}),
        )
        .await;
    sqlx::query(
        "INSERT INTO core.text_extraction (id, user_id, event_id, engine, engine_version, extracted_at, text)
         VALUES (gen_random_uuid(), $1, $2, 'ocr', '1', now(), 'TRANSCRIPT-BODY-77')",
    )
    .bind(Uuid::nil())
    .bind(shot)
    .execute(&w.db.owner)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO core.event_version
           (event_id, user_id, logical_source, version_no, event_time, content_hash, raw, payload)
         VALUES ($1, $2, 'c01-photo', 1, '2026-11-10T10:00:00+09:00', 'old-hash', 'OLD-RAW',
                 '{\"old_marker\": \"PREV-VALUE-42\"}')",
    )
    .bind(photo)
    .bind(Uuid::nil())
    .execute(&w.db.owner)
    .await
    .unwrap();
    let mut returned = Vec::new();
    let mut text = String::new();
    for kind in ["screenshot", "photo"] {
        let (status, body) = w.day(&sat, kind).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        returned.extend(ids(&json_of(&body)));
        text.push_str(&body);
    }
    assert_eq!(returned, vec![shot.to_string(), photo.to_string()]);
    for secret in ["TRANSCRIPT-BODY-77", "PREV-VALUE-42", "OLD-RAW", "old-hash"] {
        assert!(!text.contains(secret), "{secret} が本文にある");
    }
}

/// 欄ごとの判定（値の文字列・数値だけの配列・座標の名前）が拾わない座標の書き方と、渡す値（review/code.md R1・R5）。
/// 書き出しはどれも座標ありと読む。キーの座標はそのキーの欄だけを除き、ほかは値全体を `{}` にする（D27（仮）・D29（仮））。
/// 最後の 1 つは座標の無い対照で、そのまま渡る。
pub(crate) fn hidden_coordinate_shapes() -> Vec<(Value, Value)> {
    vec![
        (
            json!({"title": "t", "visits": {"35.6812,139.7671": 3}}),
            json!({"title": "t", "visits": {}}),
        ),
        (
            json!({"title": "t", "pt": ["here", 35.6812, 139.7671]}),
            json!({}),
        ),
        (
            json!({"title": "t", "pt": [35.6812, 139.7671, null]}),
            json!({}),
        ),
        (
            json!({"title": "t", "start_lat": 35.6812, "start_lng": 139.7671}),
            json!({}),
        ),
        (
            json!({"title": "t", "n": [1.5, 2]}),
            json!({"title": "t", "n": [1.5, 2]}),
        ),
    ]
}

// Scenario: 位置を承認していない衛星には、キー・混ざった配列・前置きの名前の座標も渡らない
#[tokio::test]
async fn st45_fields_hidden_coordinate_shapes_do_not_reach_a_satellite_without_location() {
    let w = World::new().await;
    let sat = satellite(&w, &["browser-history"]).await;
    let shapes = hidden_coordinate_shapes();
    let mut expected = std::collections::BTreeMap::new();
    for (i, (payload, want)) in shapes.into_iter().enumerate() {
        let id = w
            .event(
                "c02-browser-history",
                &format!("2026-11-10T09:0{i}:00+09:00"),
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
    // 値全体を空にした記録は、台帳に場所が空の文字列・理由 no-location で残る
    let removed: Vec<Value> =
        sqlx::query_scalar("SELECT removed FROM core.satellite_read_record ORDER BY ord")
            .fetch_all(&w.db.owner)
            .await
            .unwrap();
    assert_eq!(removed[1], json!([{"path": "", "reason": "no-location"}]));
    assert_eq!(
        removed[0],
        json!([{"path": "/visits/35.6812,139.7671", "reason": "no-location"}])
    );
    assert_eq!(removed[4], json!([]));
}
