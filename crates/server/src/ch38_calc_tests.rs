// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 解析した値から場所の記録を組み、最初に居た日と名前の無い所を計算する（CH38 / design D7（仮）・D8（仮）・D13（仮））。
//! 計算は純粋な関数なので DB を使わない。
#![allow(clippy::unwrap_used)]

use chrono::{DateTime, NaiveDate, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::places::{
    candidates_view, parse_place_record, stored_record_from_payload, view_with_stays, StayPoint,
    StoredPlaceRecord,
};
use crate::satellite_derived::{derive, DerivedStay, PlaceKind};

const NONCE: &str = "abcdefghijklmnopqrstuv";
const TOKYO_LAT: f64 = 35.681236;
const TOKYO_LON: f64 = 139.767125;

fn t(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
}

fn today() -> NaiveDate {
    "2026-12-01".parse().unwrap()
}

/// 原文から読んだ記録と、その解析した値から組んだ記録の組。
fn stored(extra: serde_json::Value, place: Uuid, at: &str, ingested: i64) -> StoredPlaceRecord {
    let id = Uuid::new_v4();
    let mut raw = json!({ "record": id, "place": place, "nonce": NONCE });
    for (k, v) in extra.as_object().unwrap() {
        raw[k] = v.clone();
    }
    let parsed = parse_place_record(&raw.to_string(), id).unwrap();
    let written = DateTime::parse_from_rfc3339(at).unwrap();
    let ingest = t("2026-10-01T00:00:00Z") + chrono::Duration::seconds(ingested);
    let rebuilt = stored_record_from_payload(
        id,
        &parsed.payload,
        written.with_timezone(&Utc),
        written.offset().local_minus_utc() / 60,
        ingest,
    )
    .unwrap();
    assert_eq!(rebuilt.record, parsed);
    assert_eq!(rebuilt.written_at, written);
    assert_eq!(rebuilt.ingested_at, ingest);
    rebuilt
}

fn name(place: Uuid, n: &str, at: &str, ingested: i64) -> StoredPlaceRecord {
    stored(json!({"field": "name", "name": n}), place, at, ingested)
}

fn coord(place: Uuid, lat: f64, at: &str, ingested: i64) -> StoredPlaceRecord {
    stored(
        json!({"field": "coord", "lat": lat, "lon": TOKYO_LON, "change": "first",
               "valid_from": null, "supersedes": null}),
        place,
        at,
        ingested,
    )
}

fn moved(place: Uuid, lat: f64, date: &str, at: &str, ingested: i64) -> StoredPlaceRecord {
    stored(
        json!({"field": "coord", "lat": lat, "lon": TOKYO_LON, "change": "move",
               "valid_from": {"precision": "day", "date": date}, "supersedes": null}),
        place,
        at,
        ingested,
    )
}

fn stay(start: &str, end: &str, lat: f64) -> DerivedStay {
    DerivedStay {
        id: Uuid::new_v4(),
        point: StayPoint {
            start: t(start),
            end: t(end),
            lat: Some(lat),
            lon: Some(TOKYO_LON),
        },
    }
}

fn points(stays: &[DerivedStay]) -> Vec<StayPoint> {
    let mut s: Vec<&DerivedStay> = stays.iter().collect();
    s.sort_by_key(|s| (s.point.start, s.id));
    s.into_iter().map(|s| s.point.clone()).collect()
}

fn registered(place: Uuid, n: &str) -> Vec<StoredPlaceRecord> {
    vec![
        name(place, n, "2026-10-01T09:00:00+09:00", 1),
        coord(place, TOKYO_LAT, "2026-10-01T09:00:01+09:00", 2),
    ]
}

// 場所の記録の原文と、その解析した値から組んだ記録が同じ（`stored` が毎回確かめる）
#[test]
fn ch38_calc_rebuilt_record_equals_parsed_original_for_every_field() {
    let place = Uuid::new_v4();
    let all = [
        name(place, "自宅", "2026-10-01T09:00:00+09:00", 1),
        coord(place, TOKYO_LAT, "2026-10-01T09:00:01+09:00", 2),
        moved(place, 35.7, "2026-11-01", "2026-11-02T09:00:00+09:00", 3),
        stored(
            json!({"field": "radius", "radius_m": 250}),
            place,
            "2026-10-01T09:00:02+09:00",
            4,
        ),
        stored(
            json!({"field": "note", "note": "実家"}),
            place,
            "2026-10-01T09:00:03+09:00",
            5,
        ),
    ];
    assert_eq!(all.len(), 5);
    // 乱数は組んだ記録の解析した値に残らない
    assert!(all.iter().all(|r| r.record.payload.get("nonce").is_none()));
}

#[test]
fn ch38_calc_empty_payload_is_dropped_and_unnamed_place_is_not_a_target() {
    let id = Uuid::new_v4();
    let now = t("2026-10-01T00:00:00Z");
    assert!(stored_record_from_payload(id, &json!({}), now, 540, now).is_none());
    assert!(stored_record_from_payload(id, &json!("x"), now, 540, now).is_none());

    // 座標だけで名前の無い器、名前だけで座標の無い器は的にならず、滞在は名前の無い所になる
    let only_coord = Uuid::new_v4();
    let only_name = Uuid::new_v4();
    let records = vec![
        coord(only_coord, TOKYO_LAT, "2026-10-01T09:00:00+09:00", 1),
        name(only_name, "名前だけ", "2026-10-01T09:00:00+09:00", 2),
    ];
    let stays = vec![stay(
        "2026-11-10T01:00:00Z",
        "2026-11-10T02:00:00Z",
        TOKYO_LAT,
    )];
    let d = derive(&[only_coord, only_name], &records, &stays, today());
    assert_eq!(d.stays[0].place.as_ref().unwrap().kind, PlaceKind::Unnamed);
    assert!(d.periods.iter().all(|p| p.place.kind == PlaceKind::Unnamed));
}

#[test]
fn ch38_calc_dropped_last_coord_keeps_previous_version_and_dropped_last_name_keeps_previous() {
    let place = Uuid::new_v4();
    let base = registered(place, "最初の名前");
    // 11-05 に移る座標（遠い所）の記録がある場合と、無い場合
    let mut with_move = base.clone();
    with_move.push(moved(
        place,
        36.5,
        "2026-11-05",
        "2026-11-06T09:00:00+09:00",
        3,
    ));
    let near = vec![stay(
        "2026-11-10T01:00:00Z",
        "2026-11-10T02:00:00Z",
        TOKYO_LAT,
    )];
    let far = vec![stay("2026-11-10T01:00:00Z", "2026-11-10T02:00:00Z", 36.5)];

    let on = |records: &[StoredPlaceRecord], s: &[DerivedStay]| {
        derive(&[place], records, s, today()).stays[0]
            .place
            .clone()
            .unwrap()
            .kind
    };
    assert_eq!(on(&with_move, &far), PlaceKind::Registered);
    assert_eq!(on(&with_move, &near), PlaceKind::Unnamed);
    // 最後の座標の記録が落ちると、前の版が今まで続く
    assert_eq!(on(&base, &near), PlaceKind::Registered);
    assert_eq!(on(&base, &far), PlaceKind::Unnamed);

    // 最後の名前の記録が落ちると前の名前になる
    let mut renamed = base.clone();
    renamed.push(name(place, "次の名前", "2026-10-20T09:00:00+09:00", 4));
    let nm = |records: &[StoredPlaceRecord]| {
        derive(&[place], records, &near, today()).stays[0]
            .place
            .clone()
            .unwrap()
            .name
            .unwrap()
    };
    assert_eq!(nm(&renamed), "次の名前");
    assert_eq!(nm(&base), "最初の名前");
}

#[test]
fn ch38_calc_first_day_is_start_day_and_last_day_is_end_day_across_midnight() {
    let place = Uuid::new_v4();
    let records = registered(place, "職場");
    // JST の 11-10 23:00 から 11-11 02:00（UTC では 14:00〜17:00）
    let stays = vec![
        stay("2026-11-10T14:00:00Z", "2026-11-10T17:00:00Z", TOKYO_LAT),
        stay("2026-11-20T01:00:00Z", "2026-11-20T01:30:00Z", TOKYO_LAT),
    ];
    let p = &derive(&[place], &records, &stays, today()).periods[0];
    assert_eq!(p.first_day, "2026-11-10");
    assert_eq!(p.last_day, "2026-11-20");
    let one = &derive(&[place], &records, &stays[..1], today()).periods[0];
    assert_eq!(
        (one.first_day.as_str(), one.last_day.as_str()),
        ("2026-11-10", "2026-11-11")
    );
    assert_eq!(one.minutes, 180);
}

#[test]
fn ch38_calc_totals_and_last_day_match_view_with_stays() {
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    let mut records = registered(a, "A");
    records.extend([
        name(b, "B", "2026-10-01T09:00:00+09:00", 3),
        coord(b, 36.0, "2026-10-01T09:00:01+09:00", 4),
    ]);
    let stays = vec![
        stay("2026-11-10T01:00:00Z", "2026-11-10T02:40:30Z", TOKYO_LAT),
        stay("2026-11-12T14:30:00Z", "2026-11-12T16:00:00Z", TOKYO_LAT),
        stay("2026-11-15T01:00:00Z", "2026-11-15T01:20:00Z", 36.0),
    ];
    let view = view_with_stays(&[a, b], &records, &points(&stays), today());
    let d = derive(&[a, b], &records, &stays, today());
    assert_eq!(d.periods.len(), 2);
    for p in &d.periods {
        let shown = view.places.iter().find(|v| v.id == p.place.id).unwrap();
        assert_eq!(p.minutes, shown.stays.minutes);
        assert_eq!(Some(p.last_day.clone()), shown.stays.last_day);
        assert_eq!(Some(p.place.kind), Some(PlaceKind::Registered));
    }
}

#[test]
fn ch38_calc_unnamed_clusters_match_candidates_view() {
    let a = Uuid::new_v4();
    let records = registered(a, "A");
    let stays = vec![
        stay("2026-11-10T01:00:00Z", "2026-11-10T02:00:00Z", TOKYO_LAT),
        stay("2026-11-11T01:00:00Z", "2026-11-11T01:30:00Z", 36.0),
        stay("2026-11-12T01:00:00Z", "2026-11-12T01:45:00Z", 36.0003),
        stay("2026-11-14T14:30:00Z", "2026-11-14T16:00:00Z", 37.0),
    ];
    let view = candidates_view(&[a], &records, &points(&stays), today());
    let d = derive(&[a], &records, &stays, today());
    let unnamed: Vec<_> = d
        .periods
        .iter()
        .filter(|p| p.place.kind == PlaceKind::Unnamed)
        .collect();
    assert_eq!(unnamed.len(), view.candidates.len());
    assert_eq!(unnamed.len(), 2);
    for p in unnamed {
        let c = view
            .candidates
            .iter()
            .find(|c| c.stays.first_day == p.first_day && c.stays.last_day == p.last_day)
            .unwrap();
        assert_eq!(c.stays.minutes, p.minutes);
        assert!(p.place.name.is_none());
    }
}

#[test]
fn ch38_calc_unnamed_id_is_the_first_stay_of_the_cluster() {
    let stays = vec![
        stay("2026-11-11T01:00:00Z", "2026-11-11T01:30:00Z", 36.0),
        stay("2026-11-10T01:00:00Z", "2026-11-10T02:00:00Z", 36.0002),
        stay("2026-11-12T01:00:00Z", "2026-11-12T01:45:00Z", 37.0),
    ];
    let d = derive(&[], &[], &stays, today());
    // 始まりの時刻の順で最初に入った滞在（11-10）の識別子
    let first = stays[1].id;
    assert_eq!(d.periods.len(), 2);
    assert_eq!(d.periods[0].place.id, first);
    assert_eq!(d.periods[1].place.id, stays[2].id);
    assert_eq!(
        d.stays.iter().filter(|s| s.stay_id == stays[0].id).count(),
        1
    );
    for s in d.stays.iter().filter(|s| s.stay_id != stays[2].id) {
        assert_eq!(s.place.as_ref().unwrap().id, first);
    }
}

#[test]
fn ch38_calc_later_stay_does_not_change_earlier_ids() {
    let mut stays = vec![
        stay("2026-11-10T01:00:00Z", "2026-11-10T02:00:00Z", 36.0),
        stay("2026-11-11T01:00:00Z", "2026-11-11T02:00:00Z", 37.0),
    ];
    let before = derive(&[], &[], &stays, today());
    // 後に始まる滞在を、既存のまとまりの近くと遠くに足す
    stays.push(stay(
        "2026-11-20T01:00:00Z",
        "2026-11-20T02:00:00Z",
        36.0001,
    ));
    stays.push(stay("2026-11-21T01:00:00Z", "2026-11-21T02:00:00Z", 38.0));
    let after = derive(&[], &[], &stays, today());
    for s in &before.stays {
        let now = after.stays.iter().find(|a| a.stay_id == s.stay_id).unwrap();
        assert_eq!(now.place.as_ref().unwrap().id, s.place.as_ref().unwrap().id);
    }
    assert_eq!(after.periods.len(), 3);
}
