// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 場所ごとの期間のエンドポイント `GET /satellite/v1/place-periods`（CH38 / design D1・D4・D8（仮）・D10（仮）・D13（仮））。
#![allow(clippy::unwrap_used)]

use axum::http::StatusCode;
use chrono::NaiveDate;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::ch38_stay_places_tests::{
    approve_as, approved, both, bulk_stays, keys, ledger_rows, north, ok, register, stay_at,
    stay_north, stay_span, stay_span_from, stays_of, LAT, LON,
};
use crate::st45_read_tests::{json_of, World};

const URI: &str = "/satellite/v1/place-periods";

fn places_of(body: &Value) -> &Vec<Value> {
    body["places"].as_array().unwrap()
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
}

// Scenario: 場所ごとに、最初と最後に居た日と合計の分が返る
#[tokio::test]
async fn ch38_place_periods_each_place_gets_first_and_last_day_and_minutes() {
    let w = World::new().await;
    let sat = both(&w).await;
    let cafe = register(&w, "カフェ", LAT, LON).await;
    let station = register(&w, "駅", north(1000.0), LON).await;
    let at = |m: f64| Some((north(m), LON));
    stay_span(
        &w,
        "2026-04-01T10:00:00+09:00",
        "2026-04-01T11:00:00+09:00",
        at(0.0),
    )
    .await;
    stay_span(
        &w,
        "2026-06-10T14:00:00+09:00",
        "2026-06-10T14:30:00+09:00",
        at(0.0),
    )
    .await;
    stay_span(
        &w,
        "2026-05-03T08:00:00+09:00",
        "2026-05-03T08:20:00+09:00",
        at(1000.0),
    )
    .await;
    let early = stay_span(
        &w,
        "2026-03-20T09:00:00+09:00",
        "2026-03-20T09:45:00+09:00",
        at(5000.0),
    )
    .await;

    let body = ok(&w, &sat, URI).await;

    assert_eq!(keys(&body), ["places", "since"]);
    assert_eq!(
        body,
        json!({"since": "2026-03-20", "places": [
            {"place_kind": "unnamed", "place_id": early, "place_name": null,
             "first_day": "2026-03-20", "last_day": "2026-03-20", "minutes": 45},
            {"place_kind": "registered", "place_id": cafe, "place_name": "カフェ",
             "first_day": "2026-04-01", "last_day": "2026-06-10", "minutes": 90},
            {"place_kind": "registered", "place_id": station, "place_name": "駅",
             "first_day": "2026-05-03", "last_day": "2026-05-03", "minutes": 20},
        ]})
    );
}

// Scenario: 日をまたぐ滞在は、始まりの日を最初に居た日に、終わりの日を最後に居た日に数える
#[tokio::test]
async fn ch38_place_periods_a_stay_across_midnight_spans_its_start_day_and_end_day() {
    let w = World::new().await;
    let sat = both(&w).await;
    let home = register(&w, "実家", LAT, LON).await;
    stay_span(
        &w,
        "2026-11-10T23:00:00+09:00",
        "2026-11-11T01:00:00+09:00",
        Some((LAT, LON)),
    )
    .await;

    let body = ok(&w, &sat, URI).await;

    assert_eq!(places_of(&body).len(), 1);
    assert_eq!(places_of(&body)[0]["place_id"], home.to_string());
    assert_eq!(places_of(&body)[0]["first_day"], "2026-11-10");
    assert_eq!(places_of(&body)[0]["last_day"], "2026-11-11");
    assert_eq!(places_of(&body)[0]["minutes"], 120);
}

// Scenario: 当たった滞在の無い場所は返らない
#[tokio::test]
async fn ch38_place_periods_a_place_without_a_stay_is_not_returned() {
    let w = World::new().await;
    let sat = both(&w).await;
    let cafe = register(&w, "カフェ", LAT, LON).await;
    let library = register(&w, "図書館", north(3000.0), LON).await;
    stay_at(&w, "2026-04-01T10:00:00+09:00", Some((LAT, LON))).await;

    let body = ok(&w, &sat, URI).await;

    assert_eq!(places_of(&body).len(), 1);
    assert_eq!(places_of(&body)[0]["place_id"], cafe.to_string());
    assert!(!body.to_string().contains(&library.to_string()));
}

// Scenario: 滞在が無ければ since は null で places は空
#[tokio::test]
async fn ch38_place_periods_without_stays_since_is_null_and_places_are_empty() {
    let w = World::new().await;
    let sat = both(&w).await;
    register(&w, "図書館", LAT, LON).await;

    let body = ok(&w, &sat, URI).await;

    assert_eq!(body, json!({"since": null, "places": []}));
}

// Scenario: 最後に居た日と合計の分は、本体の場所の画面と同じ値になる
#[tokio::test]
async fn ch38_place_periods_last_day_and_minutes_match_the_places_screen() {
    let w = World::new().await;
    let sat = both(&w).await;
    let places = [
        register(&w, "A", LAT, LON).await,
        register(&w, "B", north(1000.0), LON).await,
        register(&w, "C", north(2000.0), LON).await,
    ];
    // 3 つのどれかに当たる滞在 20 件。5 件おきに日をまたぐ
    for i in 0..20_i64 {
        let m = [0.0, 1000.0, 2000.0][usize::try_from(i % 3).unwrap()] + 20.0;
        let day = 1 + i;
        let (start, end) = if i % 5 == 0 {
            (
                format!("2026-11-{day:02}T23:20:00+09:00"),
                format!("2026-11-{:02}T00:40:00+09:00", day + 1),
            )
        } else {
            (
                format!("2026-11-{day:02}T09:00:00+09:00"),
                format!("2026-11-{day:02}T09:{:02}:00+09:00", 10 + i),
            )
        };
        stay_span(&w, &start, &end, Some((north(m), LON))).await;
    }

    let body = ok(&w, &sat, URI).await;
    let view = crate::places::places_view(&w.db.app, Uuid::nil(), today())
        .await
        .unwrap();

    assert_eq!(places_of(&body).len(), 3);
    for place in places {
        let got = places_of(&body)
            .iter()
            .find(|p| p["place_id"] == place.to_string())
            .unwrap();
        let screen = view.places.iter().find(|p| p.id == place).unwrap();
        assert_eq!(got["last_day"], screen.stays.last_day.clone().unwrap());
        assert_eq!(got["minutes"], screen.stays.minutes);
        assert!(screen.stays.minutes > 0);
    }
}

// Scenario: 書庫の訪問は最初に居た日にも比べた期間の始まりにも数えない
#[tokio::test]
async fn ch38_place_periods_an_archive_visit_counts_for_neither_first_day_nor_since() {
    let w = World::new().await;
    let sat = both(&w).await;
    register(&w, "カフェ", LAT, LON).await;
    w.event_with(
        "c03-timeline-visit",
        "2024-05-01T09:30:00+09:00",
        Some("2024-05-01T10:00:00+09:00"),
        json!({"lat": LAT, "lon": LON}),
        &Uuid::new_v4().to_string(),
    )
    .await;
    stay_at(&w, "2026-04-01T10:00:00+09:00", Some((LAT, LON))).await;

    let body = ok(&w, &sat, URI).await;

    assert_eq!(body["since"], "2026-04-01");
    assert_eq!(places_of(&body)[0]["first_day"], "2026-04-01");
    assert!(!body.to_string().contains("2024-05-01"));
}

// Scenario: 場所ごとの期間は最初に居た日の順に並ぶ
#[tokio::test]
async fn ch38_place_periods_are_ordered_by_first_day() {
    let w = World::new().await;
    let sat = both(&w).await;
    let station = register(&w, "駅", LAT, LON).await;
    let cafe = register(&w, "カフェ", north(1000.0), LON).await;
    let books = register(&w, "本屋", north(2000.0), LON).await;
    stay_at(&w, "2026-05-03T09:00:00+09:00", Some((LAT, LON))).await;
    stay_at(&w, "2026-08-03T09:00:00+09:00", Some((LAT, LON))).await;
    stay_at(&w, "2026-04-01T09:00:00+09:00", Some((north(1000.0), LON))).await;
    stay_at(&w, "2026-06-01T09:00:00+09:00", Some((north(2000.0), LON))).await;

    let body = ok(&w, &sat, URI).await;

    let ids: Vec<&str> = places_of(&body)
        .iter()
        .map(|p| p["place_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [cafe, station, books].map(|u| u.to_string()));
}

// 最初に居た日が同じなら `place_id` の順（D10（仮）の 2 つ目の鍵。review/code.md R12）。
// 登録した場所 2 つと名前の無い所 1 つが、どれも同じ日に始まる
#[tokio::test]
async fn ch38_place_periods_on_the_same_first_day_are_ordered_by_place_id() {
    let w = World::new().await;
    let sat = both(&w).await;
    let station = register(&w, "駅", LAT, LON).await;
    let cafe = register(&w, "カフェ", north(1000.0), LON).await;
    stay_at(&w, "2026-05-03T09:00:00+09:00", Some((LAT, LON))).await;
    stay_at(&w, "2026-05-03T13:00:00+09:00", Some((north(1000.0), LON))).await;
    let unnamed = stay_at(&w, "2026-05-03T18:00:00+09:00", Some((north(5000.0), LON))).await;

    let body = ok(&w, &sat, URI).await;

    let got: Vec<(&str, &str)> = places_of(&body)
        .iter()
        .map(|p| {
            (
                p["first_day"].as_str().unwrap(),
                p["place_id"].as_str().unwrap(),
            )
        })
        .collect();
    let mut ids = [station, cafe, unnamed];
    ids.sort();
    let want: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    assert_eq!(
        got,
        want.iter()
            .map(|id| ("2026-05-03", id.as_str()))
            .collect::<Vec<_>>()
    );
}

// 上の試験の `place_id` は毎回の乱数なので、`sort_periods` を `first_day` だけの安定ソートに壊しても、乱数の順が
// 入力の順と一致する回は通る（review/code.md R13）。決まった識別子で、入力の順を期待の順の逆にして固定する
#[test]
fn ch38_place_periods_sort_breaks_a_tie_on_the_first_day_by_place_id() {
    use crate::satellite_derived::{sort_periods, PlaceKind, PlacePeriod, PlaceRef};

    let id = |n: u128| Uuid::from_u128(n);
    let period = |n: u128, kind: PlaceKind, first_day: &str| PlacePeriod {
        place: PlaceRef {
            kind,
            id: id(n),
            name: None,
        },
        first_day: first_day.to_owned(),
        last_day: first_day.to_owned(),
        minutes: 60,
    };
    // `derive` が出す順（登録した場所 → 名前の無い所）で、同じ日の中は識別子の大きい順に並べておく
    let mut periods = vec![
        period(3, PlaceKind::Registered, "2026-05-03"),
        period(2, PlaceKind::Registered, "2026-05-03"),
        period(9, PlaceKind::Registered, "2026-06-01"),
        period(1, PlaceKind::Unnamed, "2026-05-03"),
        period(5, PlaceKind::Unnamed, "2026-04-01"),
    ];

    sort_periods(&mut periods);

    let got: Vec<(&str, Uuid)> = periods
        .iter()
        .map(|p| (p.first_day.as_str(), p.place.id))
        .collect();
    assert_eq!(
        got,
        [
            ("2026-04-01", id(5)),
            ("2026-05-03", id(1)),
            ("2026-05-03", id(2)),
            ("2026-05-03", id(3)),
            ("2026-06-01", id(9)),
        ]
    );
}

// Scenario: 名前の無い所のまとまりは、本体の画面の名前の無いよく居た所と同じになる
#[tokio::test]
async fn ch38_place_periods_unnamed_places_match_the_screen_candidates() {
    let w = World::new().await;
    let sat = both(&w).await;
    register(&w, "A", LAT, LON).await;
    register(&w, "B", north(1000.0), LON).await;
    // 登録した場所に当たる滞在と、あちこちに散らばる当たらない滞在、合わせて 30 件
    for i in 0..30_i64 {
        let m = match i % 6 {
            0 => 10.0,
            1 => 1010.0,
            2 | 3 => 4000.0 + 30.0 * (i % 3) as f64,
            4 => 8000.0,
            _ => 8000.0 + 400.0 * i as f64,
        };
        let start = format!(
            "2026-11-{:02}T{:02}:00:00+09:00",
            1 + i / 2,
            6 + (i % 2) * 4
        );
        stay_north(&w, &start, m).await;
    }

    let body = ok(&w, &sat, URI).await;
    let screen = crate::places::candidates_of(&w.db.app, Uuid::nil(), today())
        .await
        .unwrap();

    let mut got: Vec<(String, String, i64)> = places_of(&body)
        .iter()
        .filter(|p| p["place_kind"] == "unnamed")
        .map(|p| {
            (
                p["first_day"].as_str().unwrap().to_owned(),
                p["last_day"].as_str().unwrap().to_owned(),
                p["minutes"].as_i64().unwrap(),
            )
        })
        .collect();
    let mut want: Vec<(String, String, i64)> = screen
        .candidates
        .iter()
        .map(|c| {
            (
                c.stays.first_day.clone(),
                c.stays.last_day.clone(),
                c.stays.minutes,
            )
        })
        .collect();
    got.sort();
    want.sort();
    assert!(want.len() >= 3);
    assert_eq!(got, want);
}

// Scenario: 名前の無い所の識別子は、ページをまたいでも場所ごとの期間とも同じになる
#[tokio::test]
async fn ch38_place_periods_the_unnamed_id_is_the_same_across_pages_and_periods() {
    let w = World::new().await;
    let sat = both(&w).await;
    bulk_stays(&w, "2026-11-10T00:00:00+09:00", 1200).await;
    let (first,): (Uuid,) = sqlx::query_as(
        "SELECT id FROM core.event WHERE logical_source = 's01-stay' ORDER BY event_time, id LIMIT 1",
    )
    .fetch_one(&w.db.owner)
    .await
    .unwrap();

    let base =
        "/satellite/v1/stay-places?from=2026-11-10T00:00:00%2B09:00&to=2026-11-11T00:00:00%2B09:00";
    let mut ids: Vec<String> = Vec::new();
    let mut uri = base.to_owned();
    loop {
        let page = ok(&w, &sat, &uri).await;
        ids.extend(stays_of(&page).iter().map(|s| {
            assert_eq!(s["place_kind"], "unnamed");
            s["place_id"].as_str().unwrap().to_owned()
        }));
        match page["next_cursor"].as_str() {
            Some(c) => uri = format!("{base}&cursor={c}"),
            None => break,
        }
    }
    let body = ok(&w, &sat, URI).await;

    assert_eq!(ids.len(), 1200);
    assert!(ids.iter().all(|id| *id == first.to_string()));
    assert_eq!(places_of(&body).len(), 1);
    assert_eq!(places_of(&body)[0]["place_kind"], "unnamed");
    assert_eq!(places_of(&body)[0]["place_id"], first.to_string());
}

// 台帳のリクエストの行と、材料にした記録の行（used）
#[tokio::test]
async fn ch38_place_periods_the_ledger_keeps_the_request_and_every_used_record() {
    let w = World::new().await;
    let sat = both(&w).await;
    let a = stay_north(&w, "2026-11-01T09:00:00+09:00", 0.0).await;
    let b = stay_north(&w, "2026-11-10T09:00:00+09:00", 5000.0).await;

    let body = ok(&w, &sat, URI).await;

    assert_eq!(places_of(&body).len(), 2);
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
    let (endpoint, returned, kinds, from, cursor): (
        String,
        i32,
        Vec<i16>,
        Option<String>,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT endpoint, returned, kinds, period_from::text, after_id::text
               FROM core.satellite_read_request WHERE satellite_id = $1",
    )
    .bind(sat.id)
    .fetch_one(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(
        (endpoint.as_str(), returned, kinds.len(), from, cursor),
        ("/satellite/v1/place-periods", 2, 2, None, None)
    );
}

#[tokio::test]
async fn ch38_place_periods_need_both_approvals() {
    let w = World::new().await;
    for kinds in [&["stay"][..], &["place"][..]] {
        let sat = approved(&w, kinds).await;
        let (status, body) = w.get(Some(&sat.bearer), URI).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(json_of(&body), json!({"error": "not_approved"}));
    }
}

// 由来が `derived` でない `s01-stay` は、最初に居た日・合計の分・`since`・台帳のどれにも効かない（review/code.md R1）。
// 入っていれば、`since` とカフェの最初に居た日が 3 月 1 日になり、合計の分が 120 になる
#[tokio::test]
async fn ch38_place_periods_a_stay_of_another_origin_is_not_in_the_calculation() {
    let w = World::new().await;
    let sat = both(&w).await;
    let cafe = register(&w, "カフェ", LAT, LON).await;
    let other = stay_span_from(
        &w,
        "collected",
        "2026-03-01T10:00:00+09:00",
        "2026-03-01T11:00:00+09:00",
        Some((LAT, LON)),
    )
    .await;
    let mine = stay_span(
        &w,
        "2026-04-01T10:00:00+09:00",
        "2026-04-01T11:00:00+09:00",
        Some((LAT, LON)),
    )
    .await;

    let body = ok(&w, &sat, URI).await;

    assert_eq!(
        body,
        json!({"since": "2026-04-01", "places": [
            {"place_kind": "registered", "place_id": cafe, "place_name": "カフェ",
             "first_day": "2026-04-01", "last_day": "2026-04-01", "minutes": 60},
        ]})
    );
    let stays_used: Vec<Uuid> = ledger_rows(&w, &sat)
        .await
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| *id == mine || *id == other)
        .collect();
    assert_eq!(stays_used, [mine]);
}

// stay と place の承認の利用者が違う衛星には断る（review/code.md R3）
#[tokio::test]
async fn ch38_place_periods_approvals_from_different_users_are_refused() {
    let w = World::new().await;
    let sat = approved(&w, &["stay"]).await;
    approve_as(&w, &sat, "place", Uuid::new_v4()).await;
    register(&w, "カフェ", LAT, LON).await;
    stay_north(&w, "2026-04-01T10:00:00+09:00", 0.0).await;

    let (status, body) = w.get(Some(&sat.bearer), URI).await;

    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json_of(&body), json!({"error": "not_approved"}));
    assert!(ledger_rows(&w, &sat).await.is_empty());
}
