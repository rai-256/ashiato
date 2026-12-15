// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 読み出しの関数 [`satellite_read::gather`] の 2 つの呼び方（ページで区切る・区切らない／上限まで最初から）が、
//! 記録を読むエンドポイントと同じ記録を同じバイト列で集めること（CH38 / design D3（仮）・D6（仮）・D14（仮））。
#![allow(clippy::unwrap_used)]

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::satellite_read::{self, Filter, Gathered, Reader, SatelliteCaller, Span};
use crate::st45_erased_tests::erased_ten_to_eleven;
use crate::st45_read_tests::{day_uri, json_of, Sat, World};

fn at(text: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text)
        .unwrap()
        .with_timezone(&Utc)
}

/// 本体の記録を 1 件、由来つきで置く。
async fn put(w: &World, source: &str, origin: &str, time: &str, id: Option<Uuid>) -> Uuid {
    let id = id.unwrap_or_else(Uuid::new_v4);
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
            schema_version, content_hash, raw, payload)
         VALUES ($1, $2, $3, 'server', $4, $5::timestamptz, 540, 'Asia/Tokyo',
                 1, $6, '{}', $7)",
    )
    .bind(id)
    .bind(Uuid::nil())
    .bind(source)
    .bind(origin)
    .bind(time)
    .bind(Uuid::new_v4().to_string())
    .bind(json!({"lat": 35.0, "lon": 139.0, "name": "x"}))
    .execute(&w.db.owner)
    .await
    .unwrap();
    id
}

async fn approved(w: &World, kinds: &[&str]) -> Sat {
    let sat = w.satellite().await;
    for kind in kinds {
        w.approve(&sat, kind).await;
    }
    sat
}

/// `gather` を呼ぶ（承認は本物の照会）。
async fn collect(
    w: &World,
    sat: &Sat,
    kind: &str,
    span: &Span,
    filter: &Filter<'_>,
) -> Vec<Gathered> {
    let caller = SatelliteCaller {
        satellite: sat.id,
        credential: sat.credential,
    };
    let mut tx = satellite_read::begin(&w.db.app).await.unwrap();
    let approvals = satellite_read::load_approvals(&mut tx, caller)
        .await
        .unwrap();
    let (kind_id, _) = satellite_read::lookup_kind(&mut tx, kind)
        .await
        .unwrap()
        .unwrap();
    let reader = Reader {
        kind_id,
        kind_name: kind,
        user: approvals.user_of(kind).unwrap(),
        approved: &approvals.kinds,
    };
    let got = satellite_read::gather(&mut tx, &reader, span, filter, None)
        .await
        .unwrap();
    assert!(!got.has_next);
    got.items
}

/// レスポンスの `{"records":[…],"next_cursor":…}` から、記録のバイト列を 1 件ずつ切り出す。
fn slices_of(body: &str, expected: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let bytes = body.as_bytes();
    let head = br#"{"records":["#;
    assert!(bytes.starts_with(head));
    let mut pos = head.len();
    let mut out = Vec::new();
    for (i, want) in expected.iter().enumerate() {
        if i > 0 {
            assert_eq!(bytes[pos], b',');
            pos += 1;
        }
        out.push(bytes[pos..pos + want.len()].to_vec());
        pos += want.len();
    }
    assert!(bytes[pos..].starts_with(br#"],"next_cursor":"#));
    out
}

async fn same_as_endpoint(w: &World, sat: &Sat, kind: &str) -> usize {
    let (status, body) = w.get(Some(&sat.bearer), &day_uri(kind)).await;
    assert_eq!(status, axum::http::StatusCode::OK, "{body}");
    let n = json_of(&body)["records"].as_array().unwrap().len();
    let span = Span {
        from: Some(at("2026-11-09T15:00:00Z")),
        to: Some(at("2026-11-10T15:00:00Z")),
        ..Span::default()
    };
    let got = collect(w, sat, kind, &span, &Filter::default()).await;
    assert_eq!(got.len(), n, "{kind}");
    let gathered: Vec<Vec<u8>> = got.iter().map(|g| g.bytes.clone()).collect();
    assert_eq!(slices_of(&body, &gathered), gathered, "{kind}");
    // 台帳へ書くハッシュも同じバイト列から作る（D6（仮））
    for g in &got {
        assert_eq!(g.ledger.repr_sha256.len(), 64);
        assert_eq!(g.ledger.event_id, g.record.id);
    }
    n
}

#[tokio::test]
async fn ch38_gate_unpaged_gather_matches_the_records_endpoint_byte_for_byte() {
    let w = World::new().await;
    let sat = approved(&w, &["stay", "place"]).await;
    // 読める記録
    put(&w, "s01-stay", "derived", "2026-11-10T08:00:00+09:00", None).await;
    put(&w, "s01-stay", "derived", "2026-11-10T09:00:00+09:00", None).await;
    put(
        &w,
        "s01-place",
        "derived",
        "2026-11-10T08:30:00+09:00",
        None,
    )
    .await;
    put(
        &w,
        "s01-place",
        "derived",
        "2026-11-10T09:30:00+09:00",
        None,
    )
    .await;
    // 「出さない」の印のある記録
    let marked = put(&w, "s01-stay", "derived", "2026-11-10T08:15:00+09:00", None).await;
    sqlx::query(
        "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span' WHERE id = $1",
    )
    .bind(marked)
    .execute(&w.db.owner)
    .await
    .unwrap();
    // 消した滞在の時間（10:00〜11:00）の場所の記録
    erased_ten_to_eleven(&w).await;
    put(
        &w,
        "s01-place",
        "derived",
        "2026-11-10T10:30:00+09:00",
        None,
    )
    .await;

    assert_eq!(same_as_endpoint(&w, &sat, "stay").await, 2);
    assert_eq!(same_as_endpoint(&w, &sat, "place").await, 3);
}

#[tokio::test]
async fn ch38_gate_logical_source_and_origin_filters_drop_other_records() {
    let w = World::new().await;
    let sat = approved(&w, &["stay", "place"]).await;
    let derived = put(&w, "s01-stay", "derived", "2026-11-10T08:00:00+09:00", None).await;
    // 書庫の訪問（由来が違う滞在の記録）
    put(
        &w,
        "s01-stay",
        "collected",
        "2026-11-10T09:00:00+09:00",
        None,
    )
    .await;
    let place = put(
        &w,
        "s01-place",
        "derived",
        "2026-11-10T08:30:00+09:00",
        None,
    )
    .await;
    // ほかの論理ソースの place の記録
    let other = w.source("place").await;
    w.event(&other, "2026-11-10T09:30:00+09:00", json!({"name": "o"}))
        .await;

    let span = Span::default();
    let stays = collect(
        &w,
        &sat,
        "stay",
        &span,
        &Filter {
            logical_source: Some("s01-stay"),
            origin: Some("derived"),
        },
    )
    .await;
    assert_eq!(
        stays.iter().map(|g| g.record.id).collect::<Vec<_>>(),
        [derived]
    );
    let places = collect(
        &w,
        &sat,
        "place",
        &span,
        &Filter {
            logical_source: Some("s01-place"),
            origin: None,
        },
    )
    .await;
    assert_eq!(
        places.iter().map(|g| g.record.id).collect::<Vec<_>>(),
        [place]
    );
    // 絞らなければ全部入る
    assert_eq!(
        collect(&w, &sat, "place", &span, &Filter::default())
            .await
            .len(),
        2
    );
}

#[tokio::test]
async fn ch38_gate_upper_bound_pair_excludes_a_later_id_with_the_same_start() {
    let w = World::new().await;
    let sat = approved(&w, &["stay"]).await;
    let same = "2026-11-10T09:00:00+09:00";
    let low = Uuid::from_u128(1);
    let mid = Uuid::from_u128(2);
    let high = Uuid::from_u128(3);
    let before = put(&w, "s01-stay", "derived", "2026-11-01T09:00:00+09:00", None).await;
    put(&w, "s01-stay", "derived", same, Some(high)).await;
    put(&w, "s01-stay", "derived", same, Some(low)).await;
    put(&w, "s01-stay", "derived", same, Some(mid)).await;
    put(&w, "s01-stay", "derived", "2026-11-12T09:00:00+09:00", None).await;

    let span = Span {
        upto: Some((at("2026-11-10T00:00:00Z"), mid)),
        ..Span::default()
    };
    let got = collect(&w, &sat, "stay", &span, &Filter::default()).await;
    let ids: Vec<Uuid> = got.iter().map(|g| g.record.id).collect();
    // 最初から（from より前も）・上限の組は含み・同じ始まりで識別子が後（high）は入らない
    assert_eq!(ids, [before, low, mid]);
    let unique: HashSet<Uuid> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len());
}
