// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 滞在の場所のエンドポイント `GET /satellite/v1/stay-places`（CH38 / design D1・D4・D11（仮）・D12（仮）・D13（仮）・D14（仮））。
#![allow(clippy::unwrap_used)]

use std::collections::HashSet;

use axum::http::StatusCode;
use chrono::NaiveDate;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::places::parse_place_record;
use crate::st45_erased_tests::stay as erased_stay;
use crate::st45_read_tests::{json_of, Sat, World};

pub(crate) const NONCE: &str = "abcdefghijklmnopqrstuv";
pub(crate) const LAT: f64 = 35.681236;
pub(crate) const LON: f64 = 139.767125;
/// 北へ 1 m ぶんの緯度（`places_tests` と同じ近似）
pub(crate) const DEG_PER_M: f64 = 1.0 / 111_320.0;
pub(crate) const JST: &str = "%2B09:00";

pub(crate) fn north(m: f64) -> f64 {
    LAT + m * DEG_PER_M
}

pub(crate) async fn approved(w: &World, kinds: &[&str]) -> Sat {
    let sat = w.satellite().await;
    for kind in kinds {
        w.approve(&sat, kind).await;
    }
    sat
}

pub(crate) async fn both(w: &World) -> Sat {
    approved(w, &["stay", "place"]).await
}

/// 場所の器を作る。作った順が「先に登録した場所」の順。
pub(crate) async fn new_place(w: &World) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO core.place (id, user_id) VALUES ($1, $2)")
        .bind(id)
        .bind(Uuid::nil())
        .execute(&w.db.owner)
        .await
        .unwrap();
    id
}

/// 場所の記録を 1 件置く。`at` は書いた日時、`ingested` は取り込みの順（秒）。
pub(crate) async fn place_record(
    w: &World,
    place: Uuid,
    extra: Value,
    at: &str,
    ingested: i64,
) -> Uuid {
    let id = Uuid::new_v4();
    let mut raw = json!({ "record": id, "place": place, "nonce": NONCE });
    for (k, v) in extra.as_object().unwrap() {
        raw[k] = v.clone();
    }
    let parsed = parse_place_record(&raw.to_string(), id).unwrap();
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
            schema_version, content_hash, raw, payload, ingest_time)
         VALUES ($1, $2, 's01-place', 'server', 'derived', $3::timestamptz, 540, 'Asia/Tokyo',
                 1, $4, $5, $6, '2026-10-01T00:00:00Z'::timestamptz + $7 * interval '1 second')",
    )
    .bind(id)
    .bind(Uuid::nil())
    .bind(at)
    .bind(Uuid::new_v4().to_string())
    .bind(raw.to_string())
    .bind(&parsed.payload)
    .bind(ingested as f64)
    .execute(&w.db.owner)
    .await
    .unwrap();
    id
}

/// 名前と座標を持つ登録した場所を作る。
pub(crate) async fn register(w: &World, name: &str, lat: f64, lon: f64) -> Uuid {
    let place = new_place(w).await;
    place_record(
        w,
        place,
        json!({"field": "name", "name": name}),
        "2026-10-01T09:00:00+09:00",
        1,
    )
    .await;
    place_record(
        w,
        place,
        json!({"field": "coord", "lat": lat, "lon": lon, "change": "first",
               "valid_from": null, "supersedes": null}),
        "2026-10-01T09:00:01+09:00",
        2,
    )
    .await;
    place
}

async fn radius(w: &World, place: Uuid, m: i64) {
    place_record(
        w,
        place,
        json!({"field": "radius", "radius_m": m}),
        "2026-10-01T09:00:02+09:00",
        3,
    )
    .await;
}

/// 本体が導いた滞在を 1 件置く（`end` は 1 時間後）。代表点は `at` の緯度経度。
pub(crate) async fn stay_at(w: &World, start: &str, point: Option<(f64, f64)>) -> Uuid {
    let end = (chrono::DateTime::parse_from_rfc3339(start).unwrap() + chrono::Duration::hours(1))
        .to_rfc3339();
    stay_span(w, start, &end, point).await
}

pub(crate) async fn stay_span(
    w: &World,
    start: &str,
    end: &str,
    point: Option<(f64, f64)>,
) -> Uuid {
    stay_span_from(w, "derived", start, end, point).await
}

/// 論理ソース `s01-stay` の滞在を、由来 `origin` で置く（由来が `derived` でない滞在は 2 つの口の材料に入らない）。
pub(crate) async fn stay_span_from(
    w: &World,
    origin: &str,
    start: &str,
    end: &str,
    point: Option<(f64, f64)>,
) -> Uuid {
    let mut payload = json!({ "end": end });
    if let Some((lat, lon)) = point {
        payload["lat"] = json!(lat);
        payload["lon"] = json!(lon);
    }
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time, end_time, tz_offset_min,
            tz_id, end_tz_offset_min, end_tz_id, schema_version, content_hash, raw, payload)
         VALUES ($1, $2, 's01-stay', 'server', $7, $3::timestamptz, $4::timestamptz, 540,
                 'Asia/Tokyo', 540, 'Asia/Tokyo', 1, $5, '{}', $6)",
    )
    .bind(id)
    .bind(Uuid::nil())
    .bind(start)
    .bind(end)
    .bind(Uuid::new_v4().to_string())
    .bind(payload)
    .bind(origin)
    .execute(&w.db.owner)
    .await
    .unwrap();
    id
}

pub(crate) async fn stay_north(w: &World, start: &str, m: f64) -> Uuid {
    stay_at(w, start, Some((north(m), LON))).await
}

fn period(from: &str, to: &str) -> String {
    format!("/satellite/v1/stay-places?from={from}{JST}&to={to}{JST}")
}

async fn read(w: &World, sat: &Sat, uri: &str) -> (StatusCode, Value) {
    let (status, body) = w.get(Some(&sat.bearer), uri).await;
    (status, json_of(&body))
}

pub(crate) async fn ok(w: &World, sat: &Sat, uri: &str) -> Value {
    let (status, body) = read(w, sat, uri).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

pub(crate) fn stays_of(body: &Value) -> &Vec<Value> {
    body["stays"].as_array().unwrap()
}

pub(crate) fn keys(v: &Value) -> Vec<&str> {
    let mut k: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    k.sort_unstable();
    k
}

const DAY: (&str, &str) = ("2026-11-10T00:00:00", "2026-11-11T00:00:00");

fn day_uri() -> String {
    period(DAY.0, DAY.1)
}

// Scenario: 滞在ごとに、当たった登録した場所の識別子と名前が返る
#[tokio::test]
async fn ch38_stay_places_each_stay_gets_the_registered_place_id_and_name() {
    let w = World::new().await;
    let sat = both(&w).await;
    let cafe = register(&w, "カフェ", LAT, LON).await;
    let near = stay_north(&w, "2026-11-10T09:00:00+09:00", 30.0).await;
    let far = stay_north(&w, "2026-11-10T13:00:00+09:00", 2000.0).await;

    let body = ok(&w, &sat, &day_uri()).await;

    assert_eq!(keys(&body), ["next_cursor", "stays"]);
    assert_eq!(body["next_cursor"], Value::Null);
    let stays = stays_of(&body);
    assert_eq!(stays.len(), 2);
    assert_eq!(
        stays[0],
        json!({"stay_id": near, "place_kind": "registered", "place_id": cafe, "place_name": "カフェ"})
    );
    assert_eq!(
        stays[1],
        json!({"stay_id": far, "place_kind": "unnamed", "place_id": far, "place_name": null})
    );
}

// Scenario: 2 つの場所の広さに入る滞在は近い方に当たり、同じ距離なら先に登録した場所に当たる
#[tokio::test]
async fn ch38_stay_places_nearer_place_wins_and_ties_go_to_the_first_registered() {
    let w = World::new().await;
    let sat = both(&w).await;
    // 経度の差を 2^-10 度（約 88 m。2 進で正確）にして、真ん中の滞在から 2 つの場所までの距離を同じにする
    let half = 0.000_976_562_5;
    let lon = 139.75;
    let station = register(&w, "駅", LAT, lon - half).await;
    let books = register(&w, "本屋", LAT, lon + half).await;
    radius(&w, station, 200).await;
    radius(&w, books, 200).await;
    // 駅に近い滞在（駅から約 36 m・本屋から約 140 m）と、どちらからも同じ距離の滞在
    let nearer = stay_at(
        &w,
        "2026-11-10T09:00:00+09:00",
        Some((LAT, lon - half + 0.0004)),
    )
    .await;
    let tie = stay_at(&w, "2026-11-10T10:00:00+09:00", Some((LAT, lon))).await;

    let body = ok(&w, &sat, &day_uri()).await;

    let stays = stays_of(&body);
    assert_eq!(stays[0]["stay_id"], nearer.to_string());
    assert_eq!(stays[0]["place_id"], station.to_string());
    assert_eq!(stays[1]["stay_id"], tie.to_string());
    assert_eq!(stays[1]["place_id"], station.to_string());
    assert_eq!(stays[1]["place_kind"], "registered");
    let _ = books;
}

// Scenario: 座標を変えた場所には、滞在の始まりの時刻の座標で当てる
#[tokio::test]
async fn ch38_stay_places_a_moved_place_is_matched_by_the_coordinate_at_the_stay_start() {
    let w = World::new().await;
    let sat = both(&w).await;
    let office = register(&w, "事務所", LAT, LON).await;
    place_record(
        &w,
        office,
        json!({"field": "coord", "lat": north(3000.0), "lon": LON, "change": "move",
               "valid_from": {"precision": "day", "date": "2026-11-15"}, "supersedes": null}),
        "2026-11-15T09:00:00+09:00",
        3,
    )
    .await;
    let before = stay_north(&w, "2026-11-10T09:00:00+09:00", 0.0).await;
    let after = stay_north(&w, "2026-11-20T09:00:00+09:00", 3000.0).await;

    let body = ok(
        &w,
        &sat,
        &period("2026-11-01T00:00:00", "2026-12-01T00:00:00"),
    )
    .await;

    let stays = stays_of(&body);
    assert_eq!(stays.len(), 2);
    for (stay, id) in stays.iter().zip([before, after]) {
        assert_eq!(stay["stay_id"], id.to_string());
        assert_eq!(stay["place_kind"], "registered");
        assert_eq!(stay["place_id"], office.to_string());
        assert_eq!(stay["place_name"], "事務所");
    }
}

// Scenario: 同じ材料で、本体の場所の画面と同じ場所に当たる
#[tokio::test]
async fn ch38_stay_places_match_the_places_screen_for_the_same_material() {
    let w = World::new().await;
    let sat = both(&w).await;
    let a = register(&w, "A", LAT, LON).await;
    let b = register(&w, "B", north(1000.0), LON).await;
    let c = register(&w, "C", north(2000.0), LON).await;
    // 3 つの場所のどれかに当たる滞在 14 件と、どこにも当たらない滞在 6 件
    for i in 0..20_i64 {
        let m = match i % 5 {
            0 => 20.0,
            1 => 1000.0 + 30.0,
            2 => 2000.0 - 40.0,
            3 => 20.0,
            _ => 5000.0 + 500.0 * i as f64,
        };
        let start = format!("2026-11-10T{:02}:{:02}:00+09:00", 6 + i / 2, (i % 2) * 30);
        stay_north(&w, &start, m).await;
    }

    let body = ok(&w, &sat, &day_uri()).await;
    let records = json_of(&w.day(&sat, "stay").await.1);
    let by_id: std::collections::HashMap<String, &Value> = records["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["id"].as_str().unwrap().to_owned(), r))
        .collect();
    let view = crate::places::places_view(
        &w.db.app,
        Uuid::nil(),
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(stays_of(&body).len(), 20);
    for place in [a, b, c] {
        let hit: Vec<&Value> = stays_of(&body)
            .iter()
            .filter(|s| s["place_kind"] == "registered" && s["place_id"] == place.to_string())
            .collect();
        let seconds: i64 = hit
            .iter()
            .map(|s| {
                let r = by_id[s["stay_id"].as_str().unwrap()];
                let start = chrono::DateTime::parse_from_rfc3339(r["event_time"].as_str().unwrap())
                    .unwrap();
                let end =
                    chrono::DateTime::parse_from_rfc3339(r["payload"]["end"].as_str().unwrap())
                        .unwrap();
                (end - start).num_seconds()
            })
            .sum();
        let screen = view.places.iter().find(|p| p.id == place).unwrap();
        assert_eq!(i64::try_from(hit.len()).unwrap(), screen.stays.count);
        assert_eq!((seconds + 30) / 60, screen.stays.minutes);
        assert!(screen.stays.count > 0);
    }
}

// Scenario: 代表点を持たない滞在は、どの場所にも当たらない
#[tokio::test]
async fn ch38_stay_places_a_stay_without_a_point_matches_no_place() {
    let w = World::new().await;
    let sat = both(&w).await;
    register(&w, "カフェ", LAT, LON).await;
    let id = stay_at(&w, "2026-11-10T09:00:00+09:00", None).await;

    let body = ok(&w, &sat, &day_uri()).await;

    assert_eq!(
        stays_of(&body)[0],
        json!({"stay_id": id, "place_kind": null, "place_id": null, "place_name": null})
    );
}

// Scenario: 書庫の訪問は、滞在の場所の結果に出ない
#[tokio::test]
async fn ch38_stay_places_an_archive_visit_does_not_appear() {
    let w = World::new().await;
    let sat = both(&w).await;
    register(&w, "カフェ", LAT, LON).await;
    let own = stay_north(&w, "2026-11-10T09:00:00+09:00", 10.0).await;
    let visit = w
        .event_with(
            "c03-timeline-visit",
            "2026-11-10T09:30:00+09:00",
            Some("2026-11-10T10:00:00+09:00"),
            json!({"lat": LAT, "lon": LON}),
            &Uuid::new_v4().to_string(),
        )
        .await;

    let body = ok(&w, &sat, &day_uri()).await;

    let ids: Vec<&str> = stays_of(&body)
        .iter()
        .map(|s| s["stay_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [own.to_string()]);
    assert!(!body.to_string().contains(&visit.to_string()));
}

// Scenario: 最後に書いた座標や名前の記録が読めないときは、読める中で最後の記録で当てる
#[tokio::test]
async fn ch38_stay_places_unreadable_last_records_fall_back_to_the_last_readable_ones() {
    let w = World::new().await;
    let sat = both(&w).await;
    let office = register(&w, "事務所", LAT, LON).await;
    // 11-01 の記録 2 件のほかに、11-15 の 10:00 に新しい座標・10:05 に新しい名前
    place_record(
        &w,
        office,
        json!({"field": "coord", "lat": north(3000.0), "lon": LON, "change": "move",
               "valid_from": {"precision": "day", "date": "2026-11-15"}, "supersedes": null}),
        "2026-11-15T10:00:00+09:00",
        3,
    )
    .await;
    place_record(
        &w,
        office,
        json!({"field": "name", "name": "新事務所"}),
        "2026-11-15T10:05:00+09:00",
        4,
    )
    .await;
    // 本人が 11-15 の 10:01〜10:30 の滞在を消した
    erased_stay(
        &w,
        "2026-11-15T10:01:00+09:00",
        "2026-11-15T10:30:00+09:00",
        "user",
    )
    .await;
    let old = stay_north(&w, "2026-11-20T09:00:00+09:00", 0.0).await;
    let new = stay_north(&w, "2026-11-21T09:00:00+09:00", 3000.0).await;

    let body = ok(
        &w,
        &sat,
        &period("2026-11-16T00:00:00", "2026-12-01T00:00:00"),
    )
    .await;

    let stays = stays_of(&body);
    assert_eq!(stays.len(), 2);
    assert_eq!(stays[0]["stay_id"], old.to_string());
    assert_eq!(stays[0]["place_id"], office.to_string());
    assert_eq!(stays[0]["place_name"], "事務所");
    assert_eq!(stays[1]["stay_id"], new.to_string());
    assert_eq!(stays[1]["place_kind"], "unnamed");
    assert_eq!(stays[1]["place_name"], Value::Null);
}

// Scenario: 前の日に始まり境目をまたぐ滞在は、始まりの日の期間にだけ返る
#[tokio::test]
async fn ch38_stay_places_a_stay_across_midnight_belongs_to_the_day_it_started() {
    let w = World::new().await;
    let sat = both(&w).await;
    let id = stay_span(
        &w,
        "2026-11-10T23:00:00+09:00",
        "2026-11-11T01:00:00+09:00",
        Some((LAT, LON)),
    )
    .await;

    let next = ok(
        &w,
        &sat,
        &period("2026-11-11T00:00:00", "2026-11-12T00:00:00"),
    )
    .await;
    let first = ok(
        &w,
        &sat,
        &period("2026-11-10T00:00:00", "2026-11-11T00:00:00"),
    )
    .await;

    assert!(stays_of(&next).is_empty());
    assert_eq!(stays_of(&first)[0]["stay_id"], id.to_string());
}

/// 滞在を `count` 件、30 秒おきに置く。
pub(crate) async fn bulk_stays(w: &World, start: &str, count: i32) {
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
            schema_version, content_hash, raw, payload)
         SELECT gen_random_uuid(), $1, 's01-stay', 'server', 'derived',
                $2::timestamptz + i * interval '30 seconds', 540, 'Asia/Tokyo', 1,
                gen_random_uuid()::text, '{}',
                jsonb_build_object('lat', 35.0, 'lon', 139.0)
           FROM generate_series(0, $3 - 1) AS i",
    )
    .bind(Uuid::nil())
    .bind(start)
    .bind(count)
    .execute(&w.db.owner)
    .await
    .unwrap();
}

// Scenario: 1,000 件を超える期間はカーソルで読める
#[tokio::test]
async fn ch38_stay_places_a_period_over_one_thousand_is_read_with_the_cursor() {
    let w = World::new().await;
    let sat = both(&w).await;
    bulk_stays(&w, "2026-11-10T00:00:00+09:00", 1200).await;

    let first = ok(&w, &sat, &day_uri()).await;
    assert_eq!(stays_of(&first).len(), 1000);
    let cursor = first["next_cursor"].as_str().unwrap().to_owned();
    let second = ok(&w, &sat, &format!("{}&cursor={cursor}", day_uri())).await;

    assert_eq!(stays_of(&second).len(), 200);
    assert_eq!(second["next_cursor"], Value::Null);
    let ids: HashSet<&str> = stays_of(&first)
        .iter()
        .chain(stays_of(&second))
        .map(|s| s["stay_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.len(), 1200);
}

// Scenario: 滞在の場所のパラメータの誤りとカーソルの誤りは拒否される
#[tokio::test]
async fn ch38_stay_places_bad_parameters_and_bad_cursors_are_refused() {
    let w = World::new().await;
    let sat = both(&w).await;
    bulk_stays(&w, "2026-11-10T00:00:00+09:00", 1001).await;
    let records = format!(
        "/satellite/v1/records?kind=stay&from=2026-11-10T00:00:00{JST}&to=2026-11-11T00:00:00{JST}"
    );
    let from_records = json_of(&w.get(Some(&sat.bearer), &records).await.1)["next_cursor"]
        .as_str()
        .unwrap()
        .to_owned();
    let own = ok(&w, &sat, &day_uri()).await["next_cursor"]
        .as_str()
        .unwrap()
        .to_owned();

    let refused = |status: StatusCode, body: &Value, error: &str| {
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(body, &json!({"error": error}));
    };
    let (s, b) = read(
        &w,
        &sat,
        &format!("/satellite/v1/stay-places?from=2026-11-10T00:00:00{JST}"),
    )
    .await;
    refused(s, &b, "invalid_query");
    let (s, b) = read(
        &w,
        &sat,
        &format!(
            "/satellite/v1/stay-places?from=2026-11-10T00:00:00{JST}&to=2026-11-10T00:00:00{JST}"
        ),
    )
    .await;
    refused(s, &b, "invalid_query");
    let (s, b) = read(&w, &sat, &format!("{}&cursor={from_records}", day_uri())).await;
    refused(s, &b, "invalid_cursor");
    let (s, b) = read(&w, &sat, &format!("{}&cursor=abc", day_uri())).await;
    refused(s, &b, "invalid_cursor");
    let (s, b) = read(&w, &sat, &format!("{records}&cursor={own}")).await;
    refused(s, &b, "invalid_cursor");
}

// 承認が片方でも欠ければ、期間の誤りより後・カーソルの誤りより先に断る（エラーの順。D4）
#[tokio::test]
async fn ch38_stay_places_both_approvals_are_needed_and_the_error_order_holds() {
    let w = World::new().await;
    for kinds in [&["stay"][..], &["place"][..], &[][..]] {
        let sat = approved(&w, kinds).await;
        let (s, b) = read(&w, &sat, &day_uri()).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{kinds:?}");
        assert_eq!(b, json!({"error": "not_approved"}));
        // カーソルが壊れていても、承認が先
        let (s, b) = read(&w, &sat, &format!("{}&cursor=abc", day_uri())).await;
        assert_eq!(
            (s, b),
            (StatusCode::FORBIDDEN, json!({"error": "not_approved"}))
        );
        // 期間の誤りは承認より先
        let (s, b) = read(&w, &sat, "/satellite/v1/stay-places?from=x&to=y").await;
        assert_eq!(
            (s, b),
            (StatusCode::BAD_REQUEST, json!({"error": "invalid_query"}))
        );
    }
}

// Scenario: 名前の無い所は、まとまりに最初に入った滞在の識別子で返る
#[tokio::test]
async fn ch38_stay_places_an_unnamed_place_is_named_by_the_first_stay_of_its_cluster() {
    let w = World::new().await;
    let sat = both(&w).await;
    let a = stay_north(&w, "2026-11-10T09:00:00+09:00", 0.0).await;
    let b = stay_north(&w, "2026-11-11T09:00:00+09:00", 20.0).await;
    let c = stay_north(&w, "2026-11-12T09:00:00+09:00", 2000.0).await;

    let body = ok(
        &w,
        &sat,
        &period("2026-11-10T00:00:00", "2026-11-13T00:00:00"),
    )
    .await;

    let stays = stays_of(&body);
    for s in stays {
        assert_eq!(s["place_kind"], "unnamed");
        assert_eq!(s["place_name"], Value::Null);
    }
    assert_eq!(stays[0]["place_id"], a.to_string());
    assert_eq!(stays[1]["stay_id"], b.to_string());
    assert_eq!(stays[1]["place_id"], a.to_string());
    assert_eq!(stays[2]["place_id"], c.to_string());
}

// Scenario: 登録した場所に当たった滞在は、名前の無い所のまとまりに入らない
#[tokio::test]
async fn ch38_stay_places_a_stay_that_hit_a_registered_place_does_not_join_an_unnamed_cluster() {
    let w = World::new().await;
    let sat = both(&w).await;
    let cafe = register(&w, "カフェ", LAT, LON).await;
    let a = stay_north(&w, "2026-11-10T09:00:00+09:00", 90.0).await;
    let b = stay_north(&w, "2026-11-11T09:00:00+09:00", 160.0).await;

    let body = ok(
        &w,
        &sat,
        &period("2026-11-10T00:00:00", "2026-11-12T00:00:00"),
    )
    .await;

    let stays = stays_of(&body);
    assert_eq!(stays[0]["stay_id"], a.to_string());
    assert_eq!(stays[0]["place_kind"], "registered");
    assert_eq!(stays[0]["place_id"], cafe.to_string());
    assert_eq!(stays[1]["place_kind"], "unnamed");
    assert_eq!(stays[1]["place_id"], b.to_string());
}

// Scenario: 前に始まる滞在を消すと、名前の無い所の識別子が変わる
#[tokio::test]
async fn ch38_stay_places_deleting_an_earlier_stay_changes_the_unnamed_id() {
    let w = World::new().await;
    let sat = both(&w).await;
    let a = stay_north(&w, "2026-11-10T09:00:00+09:00", 0.0).await;
    let b = stay_north(&w, "2026-11-11T09:00:00+09:00", 20.0).await;
    let uri = period("2026-11-11T00:00:00", "2026-11-12T00:00:00");
    assert_eq!(
        stays_of(&ok(&w, &sat, &uri).await)[0]["place_id"],
        a.to_string()
    );

    sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = 'user' WHERE id = $1")
        .bind(a)
        .execute(&w.db.owner)
        .await
        .unwrap();
    let body = ok(&w, &sat, &uri).await;

    assert_eq!(stays_of(&body)[0]["stay_id"], b.to_string());
    assert_eq!(stays_of(&body)[0]["place_kind"], "unnamed");
    assert_eq!(stays_of(&body)[0]["place_id"], b.to_string());
}

// Scenario: 名前の無い所を決めるために、期間より前に始まる滞在も計算の材料として台帳に残る
#[tokio::test]
async fn ch38_stay_places_stays_before_the_period_are_kept_in_the_ledger_as_used() {
    let w = World::new().await;
    let sat = both(&w).await;
    let a = stay_north(&w, "2026-11-01T09:00:00+09:00", 0.0).await;
    let b = stay_north(&w, "2026-11-10T09:00:00+09:00", 20.0).await;

    let body = ok(
        &w,
        &sat,
        &period("2026-11-10T00:00:00", "2026-11-11T00:00:00"),
    )
    .await;

    assert_eq!(stays_of(&body).len(), 1);
    assert_eq!(stays_of(&body)[0]["stay_id"], b.to_string());
    assert_eq!(stays_of(&body)[0]["place_id"], a.to_string());
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT r.event_id, r.role FROM core.satellite_read_record r
           JOIN core.satellite_read_request q ON q.seq = r.request_seq
          WHERE q.satellite_id = $1 ORDER BY r.ord",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(rows, [(a, "used".to_owned()), (b, "used".to_owned())]);
    let (endpoint, returned, kinds): (String, i32, Vec<i16>) = sqlx::query_as(
        "SELECT endpoint, returned, kinds FROM core.satellite_read_request WHERE satellite_id = $1",
    )
    .bind(sat.id)
    .fetch_one(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(
        (endpoint.as_str(), returned, kinds.len()),
        ("/satellite/v1/stay-places", 1, 2)
    );
}

/// 衛星 `sat` のリクエストの、台帳の記録の行の記録の識別子と役割（書いた順）。
pub(crate) async fn ledger_rows(w: &World, sat: &Sat) -> Vec<(Uuid, String)> {
    sqlx::query_as(
        "SELECT r.event_id, r.role FROM core.satellite_read_record r
           JOIN core.satellite_read_request q ON q.seq = r.request_seq
          WHERE q.satellite_id = $1 ORDER BY r.request_seq, r.ord",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap()
}

// 由来が `derived` でない `s01-stay` は、口の計算にも台帳にも入らない（review/code.md R1）。
// 入っていれば、期間の中の 1 件が `stays` に出て、期間より前の 1 件が b の名前の無い所の識別子になる
#[tokio::test]
async fn ch38_stay_places_a_stay_of_another_origin_is_not_in_the_calculation() {
    let w = World::new().await;
    let sat = both(&w).await;
    let earlier = stay_span_from(
        &w,
        "collected",
        "2026-11-01T09:00:00+09:00",
        "2026-11-01T10:00:00+09:00",
        Some((north(0.0), LON)),
    )
    .await;
    let inside = stay_span_from(
        &w,
        "collected",
        "2026-11-10T08:00:00+09:00",
        "2026-11-10T08:30:00+09:00",
        Some((north(10.0), LON)),
    )
    .await;
    let b = stay_north(&w, "2026-11-10T09:00:00+09:00", 20.0).await;

    let body = ok(&w, &sat, &day_uri()).await;

    let stays = stays_of(&body);
    assert_eq!(stays.len(), 1, "{body}");
    assert_eq!(stays[0]["stay_id"], b.to_string());
    assert_eq!(stays[0]["place_kind"], "unnamed");
    assert_eq!(stays[0]["place_id"], b.to_string());
    let rows = ledger_rows(&w, &sat).await;
    assert_eq!(rows, [(b, "used".to_owned())]);
    let ids: HashSet<Uuid> = rows.iter().map(|(id, _)| *id).collect();
    assert!(!ids.contains(&earlier) && !ids.contains(&inside));
}

// stay と place の承認の利用者が違う衛星には、ある利用者の滞在を別の利用者の場所に当てずに断る（review/code.md R3）
#[tokio::test]
async fn ch38_stay_places_approvals_from_different_users_are_refused() {
    let w = World::new().await;
    let sat = approved(&w, &["stay"]).await;
    approve_as(&w, &sat, "place", Uuid::new_v4()).await;
    register(&w, "カフェ", LAT, LON).await;
    stay_north(&w, "2026-11-10T09:00:00+09:00", 0.0).await;

    let (s, b) = read(&w, &sat, &day_uri()).await;

    assert_eq!(
        (s, b),
        (StatusCode::FORBIDDEN, json!({"error": "not_approved"}))
    );
    assert!(ledger_rows(&w, &sat).await.is_empty());
}

/// 読む承認を、利用者 `user` の承認として置く（承認の口は 1 人の利用者でしか書かない）。
pub(crate) async fn approve_as(w: &World, sat: &Sat, kind: &str, user: Uuid) {
    sqlx::query(
        "INSERT INTO core.satellite_approval (id, user_id, satellite_id, kind_id, direction, granted_at)
         SELECT gen_random_uuid(), $1, $2, k.id, 'read', now() FROM core.data_kind k WHERE k.name = $3",
    )
    .bind(user)
    .bind(sat.id)
    .bind(kind)
    .execute(&w.db.owner)
    .await
    .unwrap();
}
