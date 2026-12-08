// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 導いた結果のエンドポイントの承認・印・経路・台帳・読み出しの記録（CH38 / design D2（仮）・D3（仮）・D4・D5（仮））。
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use axum::http::{Method, StatusCode};
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};
use tower::ServiceExt as _;
use uuid::Uuid;

use crate::access_log::{AccessEntry, AccessFuture, AccessSink, AccessTxFuture};
use crate::ch38_stay_places_tests::{
    approved, both, bulk_stays, new_place, north, ok, place_record, register, stay_at, stay_north,
    stays_of, LAT, LON,
};
use crate::router;
use crate::st45_audit_tests::nth_record_bytes;
use crate::st45_read_tests::{json_of, uri, Sat, World, TOKEN};

const STAY_PLACES: &str = "/satellite/v1/stay-places";
const PLACE_PERIODS: &str = "/satellite/v1/place-periods";
const JST: &str = "%2B09:00";

fn span(from: &str, to: &str) -> String {
    format!("{STAY_PLACES}?from={from}T00:00:00{JST}&to={to}T00:00:00{JST}")
}

/// 「出さない」の印を付ける。
async fn withhold(w: &World, id: Uuid) {
    sqlx::query(
        "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span' WHERE id = $1",
    )
    .bind(id)
    .execute(&w.db.owner)
    .await
    .unwrap();
}

/// 本人が消した滞在にする（列を直に書く）。
async fn erase(w: &World, id: Uuid) {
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

async fn get_json(w: &World, sat: &Sat, uri: &str) -> (StatusCode, String) {
    w.get(Some(&sat.bearer), uri).await
}

/// 場所のうち「名前の記録」と「座標の記録」を別々に置く。名前の記録の書いた時刻は `name_at`。
async fn place_with_name_at(w: &World, name: &str, name_at: &str) -> (Uuid, Uuid) {
    let place = new_place(w).await;
    place_record(
        w,
        place,
        json!({"field": "coord", "lat": LAT, "lon": LON, "change": "first",
               "valid_from": null, "supersedes": null}),
        "2026-10-01T09:00:00+09:00",
        1,
    )
    .await;
    let name_record =
        place_record(w, place, json!({"field": "name", "name": name}), name_at, 2).await;
    (place, name_record)
}

#[derive(Debug, PartialEq)]
struct RequestRow {
    endpoint: String,
    kind: Option<i16>,
    kinds: Option<Vec<i16>>,
    result: String,
    returned: i32,
}

type RequestTuple = (String, Option<i16>, Option<Vec<i16>>, String, i32);

async fn requests(w: &World, sat: &Sat) -> Vec<RequestRow> {
    let rows: Vec<RequestTuple> = sqlx::query_as(
        "SELECT endpoint, kind_id, kinds, result, returned FROM core.satellite_read_request
          WHERE satellite_id = $1 ORDER BY seq",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    rows.into_iter()
        .map(|(endpoint, kind, kinds, result, returned)| RequestRow {
            endpoint,
            kind,
            kinds,
            result,
            returned,
        })
        .collect()
}

async fn record_rows(w: &World) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.satellite_read_record")
        .fetch_one(&w.db.owner)
        .await
        .unwrap()
}

async fn kind_ids(w: &World, names: &[&str]) -> Vec<i16> {
    let mut ids = Vec::new();
    for n in names {
        ids.push(
            sqlx::query_scalar("SELECT id FROM core.data_kind WHERE name = $1")
                .bind(n)
                .fetch_one(&w.db.owner)
                .await
                .unwrap(),
        );
    }
    ids
}

/// 台帳の記録の行の表に書けない状態（試験の材料。使い捨ての DB だけに置く）。
async fn make_record_table_unwritable(w: &World) {
    sqlx::raw_sql(
        "CREATE FUNCTION core.ch38_audit_refuse() RETURNS trigger LANGUAGE plpgsql AS
           $$ BEGIN RAISE EXCEPTION 'ch38 audit: 書けない'; END $$;
         CREATE TRIGGER ch38_audit_refuse BEFORE INSERT ON core.satellite_read_record
           FOR EACH ROW EXECUTE FUNCTION core.ch38_audit_refuse();",
    )
    .execute(&w.db.owner)
    .await
    .unwrap();
}

/// どの行も書けない読み出しの記録（試験の材料）。
struct Unwritable;

impl AccessSink for Unwritable {
    fn record(&self, _: AccessEntry) -> AccessFuture {
        Box::pin(async { Err(sqlx::Error::PoolClosed) })
    }

    fn record_in_tx<'a>(
        &'a self,
        _: &'a mut sqlx::PgConnection,
        _: AccessEntry,
    ) -> AccessTxFuture<'a> {
        Box::pin(async { Err(sqlx::Error::PoolClosed) })
    }
}

// Scenario: 導いた結果は、材料の種類の片方だけの承認では返らない
#[tokio::test]
async fn ch38_audit_one_approval_alone_returns_nothing() {
    let w = World::new().await;
    let cafe = register(&w, "カフェ", LAT, LON).await;
    let stay = stay_at(&w, "2026-11-10T09:00:00+09:00", Some((LAT, LON))).await;
    for kinds in [&["stay"][..], &["place"][..]] {
        let sat = approved(&w, kinds).await;
        for u in [span("2026-11-10", "2026-11-11"), PLACE_PERIODS.to_owned()] {
            let (status, body) = get_json(&w, &sat, &u).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{kinds:?} {u}");
            assert_eq!(json_of(&body), json!({"error": "not_approved"}));
            for secret in [cafe.to_string(), stay.to_string(), "カフェ".to_owned()] {
                assert!(!body.contains(&secret));
            }
        }
    }
}

// Scenario: 「出さない」の印のある滞在は、導いた結果の計算に入らない
#[tokio::test]
async fn ch38_audit_a_withheld_stay_is_not_in_the_calculation() {
    let w = World::new().await;
    let sat = both(&w).await;
    register(&w, "カフェ", LAT, LON).await;
    let hidden = stay_at(&w, "2026-11-02T10:00:00+09:00", Some((LAT, LON))).await;
    let shown = stay_at(&w, "2026-11-05T10:00:00+09:00", Some((LAT, LON))).await;
    withhold(&w, hidden).await;

    let stays = ok(&w, &sat, &span("2026-11-01", "2026-11-08")).await;
    let periods = ok(&w, &sat, PLACE_PERIODS).await;

    assert_eq!(stays_of(&stays).len(), 1);
    assert_eq!(stays_of(&stays)[0]["stay_id"], shown.to_string());
    assert!(!stays.to_string().contains(&hidden.to_string()));
    let places = periods["places"].as_array().unwrap();
    assert_eq!(places.len(), 1);
    assert_eq!(places[0]["first_day"], "2026-11-05");
    assert_eq!(places[0]["last_day"], "2026-11-05");
    assert_eq!(places[0]["minutes"], 60);
    assert_eq!(periods["since"], "2026-11-05");
}

// Scenario: 原文には名前があっても、衛星に中身を返さない場所の記録の名前は渡らない
#[tokio::test]
async fn ch38_audit_an_unreadable_name_record_is_not_passed_on() {
    let w = World::new().await;
    let sat = both(&w).await;
    let (place, name_record) = place_with_name_at(&w, "カフェ", "2026-11-15T10:00:00+09:00").await;
    // 名前の記録を書く前の日の滞在
    let stay = stay_at(&w, "2026-11-10T09:00:00+09:00", Some((LAT, LON))).await;
    // 名前の記録を書いた後の時間の滞在を、本人が消した
    let gone = stay_at(&w, "2026-11-15T10:01:00+09:00", Some((LAT, LON))).await;
    erase(&w, gone).await;

    // 前提: 名前の記録は記録を読むエンドポイントで `{}` で返る
    let (status, body) = get_json(
        &w,
        &sat,
        &uri(
            "place",
            &format!("2026-11-15T00:00:00{JST}"),
            &format!("2026-11-16T00:00:00{JST}"),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let record = json_of(&body)["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == name_record.to_string())
        .unwrap()
        .clone();
    assert_eq!(record["payload"], json!({}));

    let periods = ok(&w, &sat, PLACE_PERIODS).await.to_string();
    let stays = ok(&w, &sat, &span("2026-11-10", "2026-11-11")).await;

    assert!(!periods.contains(&place.to_string()), "{periods}");
    assert!(!periods.contains("カフェ"), "{periods}");
    assert_eq!(stays_of(&stays).len(), 1);
    assert_eq!(stays_of(&stays)[0]["stay_id"], stay.to_string());
    assert_eq!(stays_of(&stays)[0]["place_kind"], "unnamed");
    assert_eq!(stays_of(&stays)[0]["place_name"], Value::Null);
}

// Scenario: 名前の記録に「出さない」の印がある場所は、その名前で返らない
#[tokio::test]
async fn ch38_audit_a_withheld_name_record_does_not_name_the_place() {
    let w = World::new().await;
    let sat = both(&w).await;
    let (place, name_record) = place_with_name_at(&w, "病院", "2026-10-01T09:00:01+09:00").await;
    withhold(&w, name_record).await;
    let stay = stay_at(&w, "2026-11-10T09:00:00+09:00", Some((LAT, LON))).await;

    let stays = ok(&w, &sat, &span("2026-11-10", "2026-11-11")).await;
    let periods = ok(&w, &sat, PLACE_PERIODS).await.to_string();

    assert_eq!(stays_of(&stays).len(), 1);
    assert_eq!(stays_of(&stays)[0]["place_kind"], "unnamed");
    assert_eq!(stays_of(&stays)[0]["place_id"], stay.to_string());
    assert_eq!(stays_of(&stays)[0]["place_name"], Value::Null);
    assert!(!periods.contains(&place.to_string()), "{periods}");
    assert!(!periods.contains("病院"), "{periods}");
}

// Scenario: 本人が消した滞在は、導いた結果の計算に入らない
#[tokio::test]
async fn ch38_audit_an_erased_stay_is_not_in_the_calculation() {
    let w = World::new().await;
    let sat = both(&w).await;
    register(&w, "カフェ", LAT, LON).await;
    let gone = stay_at(&w, "2026-04-01T10:00:00+09:00", Some((LAT, LON))).await;
    let kept = stay_at(&w, "2026-04-08T10:00:00+09:00", Some((LAT, LON))).await;
    erase(&w, gone).await;

    let stays = ok(&w, &sat, &span("2026-04-01", "2026-04-09")).await;
    let periods = ok(&w, &sat, PLACE_PERIODS).await;

    assert_eq!(stays_of(&stays).len(), 1);
    assert_eq!(stays_of(&stays)[0]["stay_id"], kept.to_string());
    assert_eq!(periods["places"][0]["first_day"], "2026-04-08");
    assert_eq!(periods["since"], "2026-04-08");
}

// Scenario: 導いた結果のエンドポイントは、衛星でない資格情報では通らない
#[tokio::test]
async fn ch38_audit_non_satellite_credentials_do_not_pass() {
    let w = World::new().await;
    let cafe = register(&w, "カフェ", LAT, LON).await;
    stay_at(&w, "2026-11-10T09:00:00+09:00", Some((LAT, LON))).await;

    let (status, body) = w.get(Some(TOKEN), PLACE_PERIODS).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body, r#"{"error":"not_satellite"}"#);
    let (status, body2) = w.get(None, PLACE_PERIODS).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body2, r#"{"error":"unauthorized"}"#);
    for b in [body, body2] {
        assert!(!b.contains(&cafe.to_string()) && !b.contains("カフェ"));
    }
}

// Scenario: 導いた結果のリクエストは、エンドポイントと使った種類つきで台帳に残る
#[tokio::test]
async fn ch38_audit_the_request_row_keeps_endpoint_and_used_kinds() {
    let w = World::new().await;
    let sat = approved(&w, &["stay", "place", "location"]).await;
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T08:00:00+09:00", json!({"lat": 35.0}))
        .await;
    register(&w, "カフェ", LAT, LON).await;
    register(&w, "駅", north(1000.0), LON).await;
    stay_north(&w, "2026-11-10T09:00:00+09:00", 0.0).await;
    stay_north(&w, "2026-11-11T09:00:00+09:00", 0.0).await;
    let (status, _) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK);

    ok(&w, &sat, PLACE_PERIODS).await;

    let rows = requests(&w, &sat).await;
    let loc = kind_ids(&w, &["location"]).await[0];
    let both_kinds = kind_ids(&w, &["stay", "place"]).await;
    assert_eq!(
        rows,
        [
            RequestRow {
                endpoint: "/satellite/v1/records".into(),
                kind: Some(loc),
                kinds: Some(vec![loc]),
                result: "ok".into(),
                returned: 1,
            },
            RequestRow {
                endpoint: PLACE_PERIODS.into(),
                kind: None,
                kinds: Some(both_kinds),
                result: "ok".into(),
                returned: 1,
            },
        ]
    );
}

// Scenario: 導いた結果の計算に使った記録は、当たらなかったものも含めて全部 used の行で残る
#[tokio::test]
async fn ch38_audit_every_used_record_is_kept_with_the_hash_of_the_records_endpoint() {
    let w = World::new().await;
    let sat = both(&w).await;
    register(&w, "カフェ", LAT, LON).await;
    stay_at(&w, "2026-11-10T09:00:00+09:00", Some((LAT, LON))).await;
    stay_at(&w, "2026-11-11T09:00:00+09:00", Some((LAT, LON))).await;
    stay_north(&w, "2026-11-12T09:00:00+09:00", 5000.0).await;

    ok(&w, &sat, PLACE_PERIODS).await;

    let ledger: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT r.event_id, r.role, r.repr_sha256 FROM core.satellite_read_record r
           JOIN core.satellite_read_request q ON q.seq = r.request_seq
          WHERE q.satellite_id = $1 AND q.endpoint = $2",
    )
    .bind(sat.id)
    .bind(PLACE_PERIODS)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(ledger.len(), 5);
    assert!(ledger.iter().all(|r| r.1 == "used"));

    // 同じときに記録を読むエンドポイントで読んだ各記録のバイト列の SHA-256
    let mut want: BTreeMap<Uuid, String> = BTreeMap::new();
    for kind in ["stay", "place"] {
        let u = uri(
            kind,
            &format!("2026-01-01T00:00:00{JST}"),
            &format!("2026-12-01T00:00:00{JST}"),
        );
        let res = router(w.app.clone())
            .oneshot(crate::satellite_routes_tests::request(
                &Method::GET,
                &u,
                Some(&sat.bearer),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{kind}");
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let ids: Vec<Uuid> = json_of(std::str::from_utf8(&body).unwrap())["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_str().unwrap().parse().unwrap())
            .collect();
        for (n, id) in ids.iter().enumerate() {
            let hex = Sha256::digest(nth_record_bytes(&body, n)).iter().fold(
                String::new(),
                |mut acc, b| {
                    use std::fmt::Write as _;
                    let _ = write!(acc, "{b:02x}");
                    acc
                },
            );
            want.insert(*id, hex);
        }
    }
    assert_eq!(want.len(), 5);
    let got: BTreeMap<Uuid, String> = ledger.into_iter().map(|r| (r.0, r.2)).collect();
    assert_eq!(got, want);
}

// Scenario: 導いた結果のリクエストを拒否したときは、記録の行を残さない
#[tokio::test]
async fn ch38_audit_a_refused_request_leaves_no_record_row() {
    let w = World::new().await;
    let sat = approved(&w, &["stay"]).await;
    register(&w, "カフェ", LAT, LON).await;
    stay_at(&w, "2026-11-10T09:00:00+09:00", Some((LAT, LON))).await;

    let (status, _) = get_json(&w, &sat, PLACE_PERIODS).await;

    assert_eq!(status, StatusCode::FORBIDDEN);
    let rows = requests(&w, &sat).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].endpoint, PLACE_PERIODS);
    assert_eq!(
        (rows[0].result.as_str(), rows[0].returned),
        ("not_approved", 0)
    );
    assert_eq!(record_rows(&w).await, 0);
}

// Scenario: 導いた結果のリクエストで台帳に書けないときは、場所も滞在も返さず internal の 1 行だけが残る
#[tokio::test]
async fn ch38_audit_an_unwritable_ledger_returns_500_and_leaves_one_internal_row_each() {
    let w = World::new().await;
    let sat = both(&w).await;
    let cafe = register(&w, "カフェ", LAT, LON).await;
    let stay = stay_at(&w, "2026-11-10T09:00:00+09:00", Some((LAT, LON))).await;
    make_record_table_unwritable(&w).await;

    let (s1, b1) = get_json(&w, &sat, PLACE_PERIODS).await;
    let (s2, b2) = get_json(&w, &sat, &span("2026-11-10", "2026-11-11")).await;

    for (s, b) in [(s1, b1), (s2, b2)] {
        assert_eq!(s, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(b, r#"{"error":"internal"}"#);
        for secret in [cafe.to_string(), stay.to_string(), "カフェ".to_owned()] {
            assert!(!b.contains(&secret));
        }
    }
    assert_eq!(record_rows(&w).await, 0);
    let rows: Vec<(String, String, i32)> = requests(&w, &sat)
        .await
        .into_iter()
        .map(|r| (r.endpoint, r.result, r.returned))
        .collect();
    assert_eq!(
        rows,
        [
            (PLACE_PERIODS.to_owned(), "internal".to_owned(), 0),
            (STAY_PLACES.to_owned(), "internal".to_owned(), 0),
        ]
    );
}

// Scenario: 導いた結果のエンドポイントへのリクエストも、口の名前つきで 1 リクエスト 1 行残る
#[tokio::test]
async fn ch38_audit_each_derived_request_leaves_one_access_row_with_its_route() {
    let w = World::new().await;
    let sat = both(&w).await;
    register(&w, "カフェ", LAT, LON).await;
    stay_at(&w, "2026-11-10T09:00:00+09:00", Some((LAT, LON))).await;

    ok(&w, &sat, &span("2026-11-10", "2026-11-11")).await;
    ok(&w, &sat, PLACE_PERIODS).await;

    for route in [STAY_PLACES, PLACE_PERIODS] {
        let rows: Vec<(String, i16)> = sqlx::query_as(
            "SELECT outcome, status FROM core.access_log WHERE satellite_id = $1 AND route = $2",
        )
        .bind(sat.id)
        .bind(route)
        .fetch_all(&w.db.owner)
        .await
        .unwrap();
        assert_eq!(rows, [("ok".to_owned(), 200)], "{route}");
    }
    let texts: Vec<String> =
        sqlx::query_scalar("SELECT a::text FROM core.access_log a WHERE satellite_id = $1")
            .bind(sat.id)
            .fetch_all(&w.db.owner)
            .await
            .unwrap();
    for t in texts {
        assert!(!t.contains("2026-11-1") && !t.contains("カフェ"), "{t}");
    }
}

#[tokio::test]
async fn ch38_audit_an_unwritable_access_log_returns_500_and_leaves_an_internal_row() {
    let w = World::new().await;
    let sat = both(&w).await;
    let cafe = register(&w, "カフェ", LAT, LON).await;
    let stay = stay_at(&w, "2026-11-10T09:00:00+09:00", Some((LAT, LON))).await;
    let app = w.app.clone().with_access_sink(Unwritable);

    for u in [span("2026-11-10", "2026-11-11"), PLACE_PERIODS.to_owned()] {
        let (status, body) = w.get_with(&app, Some(&sat.bearer), &u).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{u}");
        assert_eq!(body, r#"{"error":"internal"}"#);
        for secret in [cafe.to_string(), stay.to_string(), "カフェ".to_owned()] {
            assert!(!body.contains(&secret));
        }
    }
    let rows: Vec<(String, String, i32)> = requests(&w, &sat)
        .await
        .into_iter()
        .map(|r| (r.endpoint, r.result, r.returned))
        .collect();
    assert_eq!(
        rows,
        [
            (STAY_PLACES.to_owned(), "internal".to_owned(), 0),
            (PLACE_PERIODS.to_owned(), "internal".to_owned(), 0),
        ]
    );
    assert_eq!(record_rows(&w).await, 0);
}

#[tokio::test]
async fn ch38_audit_a_stay_places_page_uses_stays_up_to_its_last_stay_and_readable_place_records() {
    let w = World::new().await;
    let sat = both(&w).await;
    register(&w, "カフェ", LAT, LON).await;
    // 期間の前の読める滞在 1 件と、印のある滞在 1 件（数えない）
    stay_at(&w, "2026-11-01T09:00:00+09:00", Some((LAT, LON))).await;
    let hidden = stay_at(&w, "2026-11-02T09:00:00+09:00", Some((LAT, LON))).await;
    withhold(&w, hidden).await;
    bulk_stays(&w, "2026-11-10T00:00:00+09:00", 1200).await;

    let base = span("2026-11-10", "2026-11-11");
    let first = ok(&w, &sat, &base).await;
    let cursor = first["next_cursor"].as_str().unwrap().to_owned();
    ok(&w, &sat, &format!("{base}&cursor={cursor}")).await;

    let used: Vec<(i64,)> = sqlx::query_as(
        "SELECT count(r.*) FROM core.satellite_read_request q
           LEFT JOIN core.satellite_read_record r ON r.request_seq = q.seq AND r.role = 'used'
          WHERE q.satellite_id = $1 GROUP BY q.seq ORDER BY q.seq",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    // 1 ページ目: 期間の前の 1 + そのページの 1000 + 場所の記録 2。2 ページ目: 1 + 1200 + 2
    assert_eq!(used, [(1003,), (1203,)]);
}

#[tokio::test]
async fn ch38_audit_a_revoked_approval_stops_a_cursor_request() {
    let w = World::new().await;
    let sat = both(&w).await;
    bulk_stays(&w, "2026-11-10T00:00:00+09:00", 1200).await;
    let base = span("2026-11-10", "2026-11-11");
    let first = ok(&w, &sat, &base).await;
    let cursor = first["next_cursor"].as_str().unwrap().to_owned();

    w.revoke(&sat, "place").await;
    let (status, body) = get_json(&w, &sat, &format!("{base}&cursor={cursor}")).await;

    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json_of(&body), json!({"error": "not_approved"}));
}

#[tokio::test]
async fn ch38_audit_internal_apis_still_refuse_a_satellite_credential() {
    let w = World::new().await;
    let sat = both(&w).await;
    for u in ["/places", "/places/candidates"] {
        let (status, body) = get_json(&w, &sat, u).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{u}");
        assert_eq!(body, "forbidden", "{u}");
    }
}

// `serve` の `begin` で落ちたときの `internal` の行は、口に入る前の行のまま書かれる。その行の `endpoint` が
// 既定の記録を読む口でなく、読んだ口になる（review/code.md R10）。`begin` そのものは試験で落とせないので、
// `read_endpoint` が `begin` の前に作る行（`request_row`）を、落ちたときと同じ `record_internal` で書いて確かめる
// `read_endpoint` が `request_row` を通ることは、口の中で `endpoint` を入れ直さなくなったので、導いた結果の口の行の
// `endpoint` を見る試験（`ch38_audit_the_request_row_keeps_endpoint_and_used_kinds` など）が固定する（review/code.md R14）
#[tokio::test]
async fn ch38_audit_an_internal_row_before_the_endpoint_runs_keeps_the_route() {
    use crate::satellite_api::{request_row, Read};
    use crate::satellite_read::{record_internal, SatelliteCaller};

    let w = World::new().await;
    let sat = both(&w).await;
    let caller = SatelliteCaller {
        satellite: sat.id,
        credential: sat.credential,
    };
    for read in [Read::StayPlaces, Read::PlacePeriods, Read::Records] {
        record_internal(&w.db.app, caller, chrono::Utc::now(), &request_row(read))
            .await
            .unwrap();
    }
    let rows: Vec<(String, String)> = requests(&w, &sat)
        .await
        .into_iter()
        .map(|r| (r.endpoint, r.result))
        .collect();
    assert_eq!(
        rows,
        [
            (STAY_PLACES.to_owned(), "internal".to_owned()),
            (PLACE_PERIODS.to_owned(), "internal".to_owned()),
            ("/satellite/v1/records".to_owned(), "internal".to_owned()),
        ]
    );
}

// 導いた結果の口で期間の誤り（`invalid_query`）で断った行も、参照した種類は stay と place の 2 つ（review/code.md R7）。
// 書き出しの説明「導いた結果のエンドポイントは stay と place。断った行も同じ」と同じ形で残る
#[tokio::test]
async fn ch38_audit_a_derived_request_refused_for_its_query_still_notes_both_kinds() {
    let w = World::new().await;
    let sat = both(&w).await;
    let (s, b) = get_json(&w, &sat, &format!("{STAY_PLACES}?from=x&to=y")).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    assert_eq!(b, r#"{"error":"invalid_query"}"#);

    let mut kinds: Vec<i16> = Vec::new();
    for name in ["stay", "place"] {
        kinds.push(
            sqlx::query_scalar("SELECT id FROM core.data_kind WHERE name = $1")
                .bind(name)
                .fetch_one(&w.db.owner)
                .await
                .unwrap(),
        );
    }
    let rows: Vec<(String, Option<Vec<i16>>, String)> = requests(&w, &sat)
        .await
        .into_iter()
        .map(|r| (r.endpoint, r.kinds, r.result))
        .collect();
    assert_eq!(
        rows,
        [(
            STAY_PLACES.to_owned(),
            Some(kinds),
            "invalid_query".to_owned()
        )]
    );
}
