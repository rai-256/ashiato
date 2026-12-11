// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星が読んだ記録の台帳（リクエストの行・記録の行）に残るものと、書けないときの 500（ST45 / design D8（仮）・D18（仮））。
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use axum::http::{Method, StatusCode};
use axum::{body::Body, http::header, http::Request};
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};
use tower::ServiceExt as _;
use uuid::Uuid;

use crate::satellite_authn_tests::{body_string, login, seed_credential};
use crate::satellite_routes_tests::{fill, operations_of};
use crate::st45_erased_tests::erased_ten_to_eleven;
use crate::st45_read_tests::{day_uri, json_of, uri, Sat, World};
use crate::{router, web_session, ApiDoc};
use utoipa::OpenApi as _;

type Request1 = (
    i64,
    String,
    Option<String>,
    Option<Uuid>,
    Option<Uuid>,
    i32,
    String,
);

async fn requests(w: &World, sat: &Sat) -> Vec<Request1> {
    sqlx::query_as(
        "SELECT r.seq, r.result, k.name, r.satellite_id, r.credential_id, r.returned, r.server_version
           FROM core.satellite_read_request r LEFT JOIN core.data_kind k ON k.id = r.kind_id
          WHERE r.satellite_id = $1 ORDER BY r.seq",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap()
}

/// 台帳の記録の行（ord 順）: 識別子・内容ハッシュ・表現のハッシュ・除いた欄の一覧。
async fn ledger_records(w: &World, seq: i64) -> Vec<(Uuid, String, String, Value)> {
    sqlx::query_as(
        "SELECT event_id, content_hash, repr_sha256, removed
           FROM core.satellite_read_record WHERE request_seq = $1 ORDER BY ord",
    )
    .bind(seq)
    .fetch_all(&w.db.owner)
    .await
    .unwrap()
}

async fn satellite(w: &World, kinds: &[&str]) -> Sat {
    let sat = w.satellite().await;
    for kind in kinds {
        w.approve(&sat, kind).await;
    }
    sat
}

/// 台帳の記録の行の表に書けない状態（試験の材料。使い捨ての DB だけに置く）。
async fn make_record_table_unwritable(w: &World) {
    sqlx::raw_sql(
        "CREATE FUNCTION core.st45_audit_refuse() RETURNS trigger LANGUAGE plpgsql AS
           $$ BEGIN RAISE EXCEPTION 'st45 audit: 書けない'; END $$;
         CREATE TRIGGER st45_audit_refuse BEFORE INSERT ON core.satellite_read_record
           FOR EACH ROW EXECUTE FUNCTION core.st45_audit_refuse();",
    )
    .execute(&w.db.owner)
    .await
    .unwrap();
}

// Scenario: 読んだ記録が、時刻・衛星・資格情報の 1 本・種類・期間つきで台帳に残る
#[tokio::test]
async fn st45_audit_read_leaves_time_satellite_credential_kind_and_period() {
    let w = World::new().await;
    let sat = satellite(&w, &["location"]).await;
    let ident: String = sqlx::query_scalar("SELECT identifier FROM core.satellite WHERE id = $1")
        .bind(sat.id)
        .fetch_one(&w.db.owner)
        .await
        .unwrap();
    let (second, bearer) = seed_credential(&w.db.owner, sat.id, &ident, chrono::Utc::now()).await;
    let source = w.source("location").await;
    let mut want = Vec::new();
    for hour in ["09", "10", "11"] {
        let id = w
            .event(
                &source,
                &format!("2026-11-10T{hour}:00:00+09:00"),
                json!({"lat": 35.0}),
            )
            .await;
        want.push(id);
    }
    // 先に別の読みで「前の行」を作る
    let (status, _) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK);
    let before = chrono::Utc::now();
    let (status, _) = w.get(Some(&bearer), &day_uri("location")).await;
    assert_eq!(status, StatusCode::OK);

    let rows = requests(&w, &sat).await;
    assert_eq!(rows.len(), 2);
    let (first, last) = (&rows[0], &rows[1]);
    assert!(last.0 > first.0, "書いた順の番号が増えていない");
    assert_eq!(last.1, "ok");
    assert_eq!(last.2.as_deref(), Some("location"));
    assert_eq!(last.3, Some(sat.id));
    assert_eq!(last.4, Some(second));
    assert_ne!(last.4, Some(sat.credential));
    assert_eq!(last.5, 3);
    assert_eq!(last.6, env!("CARGO_PKG_VERSION"));
    let (at, from, to): (chrono::DateTime<chrono::Utc>, _, _) = sqlx::query_as(
        "SELECT at, period_from, period_to FROM core.satellite_read_request WHERE seq = $1",
    )
    .bind(last.0)
    .fetch_one(&w.db.owner)
    .await
    .unwrap();
    assert!(
        (at - before).num_seconds().abs() < 60,
        "時刻が今でない: {at}"
    );
    let day: (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>) = (
        "2026-11-09T15:00:00Z".parse().unwrap(),
        "2026-11-10T15:00:00Z".parse().unwrap(),
    );
    assert_eq!((from, to), (day.0, day.1));
    let records = ledger_records(&w, last.0).await;
    let got: Vec<Uuid> = records.iter().map(|r| r.0).collect();
    assert_eq!(got, want);
    for (id, hash, repr, removed) in &records {
        let stored: String =
            sqlx::query_scalar("SELECT content_hash FROM core.event WHERE id = $1")
                .bind(id)
                .fetch_one(&w.db.owner)
                .await
                .unwrap();
        assert_eq!(hash, &stored);
        assert_eq!(repr.len(), 64);
        assert_eq!(removed, &json!([]));
    }
}

/// レスポンスの本文のバイト列から `records` の n 件目の値に当たる部分を切り出す。
pub(crate) fn nth_record_bytes(body: &[u8], n: usize) -> &[u8] {
    let mut at = br#"{"records":["#.len();
    for i in 0.. {
        let mut stream =
            serde_json::Deserializer::from_slice(&body[at..]).into_iter::<serde::de::IgnoredAny>();
        stream.next().unwrap().unwrap();
        let end = at + stream.byte_offset();
        if i == n {
            return &body[at..end];
        }
        assert_eq!(body[end], b',');
        at = end + 1;
    }
    unreachable!()
}

// Scenario: 表現のハッシュは、レスポンスから切り出した記録のバイト列の SHA-256 と一致する
#[tokio::test]
async fn st45_audit_repr_hash_is_sha256_of_the_cut_record_bytes() {
    let w = World::new().await;
    let sat = satellite(&w, &["photo"]).await;
    w.event(
        "c01-photo",
        "2026-11-10T09:00:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671, "width": 4000}),
    )
    .await;
    w.event(
        "c01-photo",
        "2026-11-10T10:00:00+09:00",
        json!({"lat": 35.0, "lon": 139.0, "width": 10}),
    )
    .await;
    let res = router(w.app.clone())
        .oneshot(crate::satellite_routes_tests::request(
            &Method::GET,
            &day_uri("photo"),
            Some(&sat.bearer),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    let seq = requests(&w, &sat).await[0].0;
    let ledger = ledger_records(&w, seq).await;
    assert_eq!(ledger.len(), 2);
    for (n, row) in ledger.iter().enumerate() {
        let cut = nth_record_bytes(&body, n);
        let hex = Sha256::digest(cut)
            .iter()
            .fold(String::new(), |mut acc, b| {
                use std::fmt::Write as _;
                let _ = write!(acc, "{b:02x}");
                acc
            });
        assert_eq!(row.2, hex, "{n} 件目");
    }
}

// Scenario: 除いた欄の一覧は、場所と理由を持つ
#[tokio::test]
async fn st45_audit_removed_list_has_place_and_reason() {
    let w = World::new().await;
    let sat = satellite(&w, &["photo"]).await;
    erased_ten_to_eleven(&w).await;
    w.event(
        "c01-photo",
        "2026-11-10T09:00:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671, "caption": "35.6812,139.7671"}),
    )
    .await;
    w.event(
        "c01-photo",
        "2026-11-10T10:30:00+09:00",
        json!({"lat": 35.6812, "lon": 139.7671, "caption": "ひとこと"}),
    )
    .await;
    let (status, body) = w.day(&sat, "photo").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let seq = requests(&w, &sat).await[0].0;
    let ledger = ledger_records(&w, seq).await;
    assert_eq!(ledger.len(), 2);
    let pairs = |v: &Value| -> BTreeSet<(String, String)> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["path"].as_str().unwrap().to_owned(),
                    e["reason"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let owned = |a: &[(&str, &str)]| -> BTreeSet<(String, String)> {
        a.iter()
            .map(|(p, r)| ((*p).to_owned(), (*r).to_owned()))
            .collect()
    };
    assert_eq!(
        pairs(&ledger[0].3),
        owned(&[
            ("/lat", "kind:photo-location"),
            ("/lon", "kind:photo-location"),
            ("/caption", "no-location"),
        ])
    );
    assert_eq!(pairs(&ledger[1].3), owned(&[("", "erased-stay")]));
}

// Scenario: カーソルを付けたリクエストは、カーソルの位置を台帳に残す
#[tokio::test]
async fn st45_audit_cursor_position_is_kept() {
    let w = World::new().await;
    let sat = satellite(&w, &["location"]).await;
    let source = w.source("location").await;
    w.events(&source, "2026-11-10T00:00:00+09:00", 1500).await;
    let (status, body) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK);
    let first = json_of(&body);
    let cursor = first["next_cursor"].as_str().unwrap().to_owned();
    let last = first["records"].as_array().unwrap().last().unwrap().clone();
    let (status, _) = w
        .get(
            Some(&sat.bearer),
            &format!("{}&cursor={cursor}", day_uri("location")),
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let rows: Vec<(Option<chrono::DateTime<chrono::Utc>>, Option<Uuid>)> = sqlx::query_as(
        "SELECT after_time, after_id FROM core.satellite_read_request
          WHERE satellite_id = $1 ORDER BY seq",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(rows[0], (None, None));
    let want_time: chrono::DateTime<chrono::Utc> =
        last["event_time"].as_str().unwrap().parse().unwrap();
    let want_id: Uuid = last["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(rows[1], (Some(want_time), Some(want_id)));
}

// Scenario: 拒否したリクエストと 0 件のリクエストも、リクエストした種類と期間つきで残る
#[tokio::test]
async fn st45_audit_refused_and_empty_requests_keep_kind_and_period() {
    let w = World::new().await;
    let sat = satellite(&w, &["location"]).await;
    let (a, _) = w.day(&sat, "stay").await;
    let (b, _) = w.day(&sat, "location").await;
    let (c, _) = w.day(&sat, "wellness").await;
    assert_eq!(
        [a, b, c],
        [
            StatusCode::FORBIDDEN,
            StatusCode::OK,
            StatusCode::BAD_REQUEST
        ]
    );
    let rows = requests(&w, &sat).await;
    let view: Vec<_> = rows
        .iter()
        .map(|r| (r.1.as_str(), r.2.as_deref(), r.5))
        .collect();
    assert_eq!(
        view,
        [
            ("not_approved", Some("stay"), 0),
            ("ok", Some("location"), 0),
            ("unknown_kind", None, 0)
        ]
    );
    let periods: Vec<(Option<chrono::DateTime<chrono::Utc>>,)> = sqlx::query_as(
        "SELECT period_from FROM core.satellite_read_request WHERE satellite_id = $1 ORDER BY seq",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert!(periods.iter().all(|p| p.0.is_some()), "{periods:?}");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM core.satellite_read_record")
        .fetch_one(&w.db.owner)
        .await
        .unwrap();
    assert_eq!(n, 0);
    assert_no_text(&w, "wellness").await;
}

/// 台帳の 2 つの表の全列に `needle` が無い。
async fn assert_no_text(w: &World, needle: &str) {
    let texts: Vec<String> = sqlx::query_scalar(
        "SELECT r::text FROM core.satellite_read_request r
         UNION ALL SELECT r::text FROM core.satellite_read_record r",
    )
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    for t in texts {
        assert!(!t.contains(needle), "{needle}: {t}");
    }
}

// Scenario: 引数の誤りで拒否したリクエストも、結果の種別つきで残る
#[tokio::test]
async fn st45_audit_malformed_requests_keep_the_result_kind() {
    let w = World::new().await;
    let sat = satellite(&w, &["location"]).await;
    let from = "2026-11-10T00:00:00%2B09:00";
    for u in [
        format!("/satellite/v1/records?kind=location&from={from}"),
        uri("photo-location", from, "2026-11-11T00:00:00%2B09:00"),
        format!("{}&cursor=zzcursor", day_uri("location")),
    ] {
        let (status, _) = w.get(Some(&sat.bearer), &u).await;
        assert!(status.is_client_error(), "{u}");
    }
    let rows = requests(&w, &sat).await;
    let results: Vec<_> = rows.iter().map(|r| (r.1.as_str(), r.5)).collect();
    assert_eq!(
        results,
        [
            ("invalid_query", 0),
            ("field_only_kind", 0),
            ("invalid_cursor", 0)
        ]
    );
    let after: Vec<(Option<chrono::DateTime<chrono::Utc>>,)> = sqlx::query_as(
        "SELECT after_time FROM core.satellite_read_request WHERE satellite_id = $1 ORDER BY seq",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(after[2].0, None);
    assert_no_text(&w, "zzcursor").await;
}

// Scenario: 台帳に書けないときは、記録を返さず 500 を返す
#[tokio::test]
async fn st45_audit_unwritable_ledger_returns_500_without_records() {
    let w = World::new().await;
    let sat = satellite(&w, &["location"]).await;
    let source = w.source("location").await;
    let id = w
        .event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;
    make_record_table_unwritable(&w).await;
    let (status, body) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body, r#"{"error":"internal"}"#);
    assert!(!body.contains(&id.to_string()) && !body.contains("records"));
}

// Scenario: 台帳に書けずに 500 を返したリクエストは、結果 internal の 1 行だけが残る
#[tokio::test]
async fn st45_audit_unwritable_ledger_leaves_one_internal_row() {
    let w = World::new().await;
    let sat = satellite(&w, &["location"]).await;
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;
    make_record_table_unwritable(&w).await;
    let (status, _) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let rows = requests(&w, &sat).await;
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].1.as_str(), rows[0].5), ("internal", 0));
    // 落ちるまでに読めていた種類と期間は、internal の行にも残る（review/code.md R2）
    assert_eq!(rows[0].2.as_deref(), Some("location"));
    let period: (
        Option<chrono::DateTime<chrono::Utc>>,
        Option<chrono::DateTime<chrono::Utc>>,
    ) = sqlx::query_as(
        "SELECT period_from, period_to FROM core.satellite_read_request WHERE seq = $1",
    )
    .bind(rows[0].0)
    .fetch_one(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(
        period,
        (
            Some("2026-11-09T15:00:00Z".parse().unwrap()),
            Some("2026-11-10T15:00:00Z".parse().unwrap())
        )
    );
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM core.satellite_read_record")
        .fetch_one(&w.db.owner)
        .await
        .unwrap();
    assert_eq!(n, 0);
    // 読み出しの記録には状態 500 の行が別に残る（D8（仮））
    let status: i16 = sqlx::query_scalar(
        "SELECT status FROM core.access_log WHERE satellite_id = $1 AND route = '/satellite/v1/records'",
    )
    .bind(sat.id)
    .fetch_one(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(status, 500);
}

// Scenario: 台帳は記録の読み出しにも衛星にも出ない
#[tokio::test]
async fn st45_audit_ledger_does_not_appear_in_reads_or_to_satellites() {
    let w = World::new().await;
    let sat = satellite(&w, &["photo"]).await;
    let event_id = w
        .event(
            "c01-photo",
            "2026-11-10T09:00:00+09:00",
            json!({"caption": "35.6812,139.7671"}),
        )
        .await;
    let (status, _) = w.day(&sat, "photo").await;
    assert_eq!(status, StatusCode::OK);
    let seq = requests(&w, &sat).await[0].0;
    let ledger = ledger_records(&w, seq).await;
    let repr = ledger[0].2.clone();
    assert!(ledger[0].3.to_string().contains("no-location"));

    let cookie = login(&w.app, &w.password).await;
    let range = "from=2026-11-10T00:00:00%2B09:00&to=2026-11-11T00:00:00%2B09:00&date=2026-11-10";
    let mut bodies = Vec::new();
    for (method, path) in operations_of(&ApiDoc::openapi()) {
        if method != Method::GET {
            continue;
        }
        let u = format!("{}?{range}", fill(&path));
        let res = router(w.app.clone())
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(&u)
                    .header(
                        header::COOKIE,
                        format!("{}={cookie}", web_session::COOKIE_NAME),
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = res.status();
        bodies.push((u, status, body_string(res).await));
    }
    assert!(!bodies.is_empty());
    // 試験が空振りでない証拠: 画面の cookie が効き（401 でない）、記録を返す読み出しが 200 で本文に記録の id を含む
    assert!(
        bodies
            .iter()
            .all(|(_, s, _)| *s != StatusCode::UNAUTHORIZED),
        "cookie が効いていない: {:?}",
        bodies.iter().map(|(u, s, _)| (u, s)).collect::<Vec<_>>()
    );
    let id_text = event_id.to_string();
    assert!(
        bodies
            .iter()
            .any(|(_, s, b)| s.is_success() && b.contains(&id_text)),
        "記録を返す読み出しが 200 で記録の id を返していない"
    );
    for kind in ["photo"] {
        let (_, body) = w.day(&sat, kind).await;
        bodies.push((kind.to_owned(), StatusCode::OK, body));
    }
    for (u, _, body) in &bodies {
        assert!(!body.contains(&repr), "{u} に表現のハッシュ");
        assert!(!body.contains("no-location"), "{u} に除いた理由");
    }
}

// Scenario: 台帳には衛星の識別子の文字列も資格情報の値も残らない
#[tokio::test]
async fn st45_audit_ledger_keeps_no_identifier_credential_or_payload() {
    let w = World::new().await;
    let sat = satellite(&w, &["location"]).await;
    let ident: String = sqlx::query_scalar("SELECT identifier FROM core.satellite WHERE id = $1")
        .bind(sat.id)
        .fetch_one(&w.db.owner)
        .await
        .unwrap();
    let source = w.source("location").await;
    w.event(
        &source,
        "2026-11-10T09:00:00+09:00",
        json!({"memo": "ひみつの文字列"}),
    )
    .await;
    let (status, _) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        sat.bearer.contains(&ident),
        "試験の前提: 資格情報の値は識別子を含む"
    );
    assert_no_text(&w, &ident).await;
    assert_no_text(&w, &sat.bearer).await;
    assert_no_text(&w, "ひみつの文字列").await;
}

// Scenario: キーの中の座標で除いた欄は、台帳にキーの名前を残さない
#[tokio::test]
async fn st45_audit_key_coordinates_leave_no_key_name_in_ledger() {
    let w = World::new().await;
    let sat = satellite(&w, &["browser-history"]).await;
    let source = w.source("browser-history").await;
    w.event(
        &source,
        "2026-11-10T09:00:00+09:00",
        json!({"title": "t", "visits": {"35.6812,139.7671": 3, "34.7025,135.4959": 1}}),
    )
    .await;
    w.event(
        &source,
        "2026-11-10T10:00:00+09:00",
        json!({"35.6812,139.7671": 2}),
    )
    .await;
    let (status, body) = w.day(&sat, "browser-history").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let seq = requests(&w, &sat).await[0].0;
    let ledger = ledger_records(&w, seq).await;
    assert_eq!(ledger.len(), 2);
    assert_eq!(
        ledger[0].3,
        json!([
            {"path": "/visits", "key": true, "reason": "no-location"},
            {"path": "/visits", "key": true, "reason": "no-location"},
        ])
    );
    assert_eq!(
        ledger[1].3,
        json!([{"path": "", "key": true, "reason": "no-location"}])
    );
    assert_no_text(&w, "35.6812").await;
    assert_no_text(&w, "34.7025").await;
}
