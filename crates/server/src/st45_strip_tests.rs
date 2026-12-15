// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星に渡す欄の除去（ST45 / design D14（仮）・D15（仮）・D24（仮））。座標の形は DB の SQL で当てる。
#![allow(clippy::unwrap_used)]

use std::collections::{BTreeSet, HashSet};

use serde_json::{json, Value};

use crate::export;
use crate::satellite_read::strip::{
    candidates, coord_hits_sql, is_coord_name, strip, FieldRow, StripInput, Stripped,
};
use crate::testdb;

fn approved(kinds: &[&str]) -> HashSet<String> {
    kinds.iter().map(|k| k.to_string()).collect()
}

fn row(path: &str, kind: &str) -> FieldRow {
    FieldRow {
        path: path.to_string(),
        kind: kind.to_string(),
    }
}

/// 座標の形を持つ文字列の番号を、書き出しの `coord_in_raw_sql` を当てる 1 回の照会で引く。
async fn hits(pool: &sqlx::PgPool, value: &Value) -> BTreeSet<usize> {
    let texts: Vec<String> = candidates(value).into_iter().map(|c| c.text).collect();
    let ords: Vec<i64> = sqlx::query_scalar(&coord_hits_sql())
        .bind(&texts)
        .fetch_all(pool)
        .await
        .unwrap();
    ords.into_iter().map(|o| (o - 1) as usize).collect()
}

struct Case<'a> {
    source: &'a str,
    kind: &'a str,
    approved: &'a [&'a str],
    rows: &'a [FieldRow],
    erased: bool,
}

impl<'a> Case<'a> {
    fn new(source: &'a str, kind: &'a str) -> Self {
        Self {
            source,
            kind,
            approved: &[],
            rows: &[],
            erased: false,
        }
    }
}

async fn run(pool: &sqlx::PgPool, case: &Case<'_>, value: Value) -> Stripped {
    let hit = hits(pool, &value).await;
    let ap = approved(case.approved);
    strip(
        &StripInput {
            logical_source: case.source,
            source_kind: case.kind,
            approved: &ap,
            field_rows: case.rows,
            erased_stay: case.erased,
        },
        value,
        &hit,
    )
}

fn reasons(s: &Stripped) -> Vec<(String, String)> {
    s.removed
        .iter()
        .map(|r| (r.pointer.clone(), r.reason.clone()))
        .collect()
}

fn rp(p: &str, r: &str) -> (String, String) {
    (p.to_string(), r.to_string())
}

#[tokio::test]
async fn st45_strip_coord_names_agree_with_export_sql() {
    let pool = testdb::pool().await;
    let names = [
        "Lat",
        "LONGITUDE",
        "lngE7",
        "latitude_deg",
        "plate",
        "lat",
        "lon",
        "latE7",
        "lonE7",
        "Lng",
        "latitude",
        "longitudee7",
        "e7",
        "late77",
        "lat ",
        "xlat",
        "elat",
        "",
    ];
    for name in names {
        let doc = json!({ name: 1 });
        let sql = format!("SELECT {}", export::coord_in_payload_sql("$1::text::jsonb"));
        let in_db: bool = sqlx::query_scalar(&sql)
            .bind(doc.to_string())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(is_coord_name(name), in_db, "名前 {name:?}");
    }
}

#[tokio::test]
async fn st45_strip_coordinate_shapes_remove_the_field_but_non_shapes_stay() {
    let pool = testdb::pool().await;
    let shapes = [
        "35.6812, 139.7671",
        "https://www.google.com/maps/place/x/data=!3d35.6812!4d139.7671",
        "https://maps.example/x!2d139.7671!3d35.6812",
        "35°40'52\"N 139°46'01\"E",
        "https://example.com/?lat=35.68&lon=139.76",
        "MQ7X+2V 千代田区",
        "https://www.google.com/maps?q=35.68%2C139.76",
    ];
    for shape in shapes {
        let case = Case::new("c02-window", "window");
        let s = run(&pool, &case, json!({"title": shape, "keep": "報告書"})).await;
        assert_eq!(s.value, json!({"keep": "報告書"}), "{shape}");
        assert_eq!(reasons(&s), vec![rp("/title", "no-location")], "{shape}");
    }
    let keep = json!({"v": "v=1.2.3", "t": "2026-12-04 10:00", "splits": [5, 12], "n": 3});
    let case = Case::new("c02-window", "window");
    let s = run(&pool, &case, keep.clone()).await;
    assert_eq!(s.value, keep);
    assert!(s.removed.is_empty());
}

#[tokio::test]
async fn st45_strip_numeric_pair_array_is_removed_with_its_key() {
    let pool = testdb::pool().await;
    let case = Case::new("s01-feeling", "subjective");
    let s = run(&pool, &case, json!({"route": [35.6812, 139.7671], "n": 1})).await;
    assert_eq!(s.value, json!({"n": 1}));
    assert_eq!(reasons(&s), vec![rp("/route", "no-location")]);
}

#[tokio::test]
async fn st45_strip_nested_names_arrays_and_outermost_values() {
    let pool = testdb::pool().await;
    let case = Case::new("c01-health", "health");
    let v = json!({"steps": 1200,
        "where": {"Latitude": 35.6812, "lngE7": 1397671000},
        "route": [35.6812, 139.7671], "splits": [5, 12]});
    let s = run(&pool, &case, v).await;
    assert_eq!(
        s.value,
        json!({"steps": 1200, "where": {}, "splits": [5, 12]})
    );
    assert_eq!(
        reasons(&s),
        vec![
            rp("/route", "no-location"),
            rp("/where/Latitude", "no-location"),
            rp("/where/lngE7", "no-location"),
        ]
    );

    let case = Case::new("c02-browser-history", "browser-history");
    let v = json!({"url": "https://example.test/a",
        "redirects": ["https://example.test/b", "https://maps.example/?q=35.6812,139.7671"],
        "pages": [{"title": "地図", "url": "https://maps.example/@35.6812,139.7671"},
                  {"title": "表紙"}]});
    let s = run(&pool, &case, v).await;
    assert_eq!(
        s.value,
        json!({"url": "https://example.test/a",
               "pages": [{"title": "地図"}, {"title": "表紙"}]})
    );
    assert_eq!(
        reasons(&s),
        vec![
            rp("/pages/0/url", "no-location"),
            rp("/redirects", "no-location")
        ]
    );

    // 一番外側が文字列・配列のときは値全体を `{}` にする（場所は空の文字列）
    for outer in [json!("35.6812, 139.7671"), json!(["a", "35.6812,139.7671"])] {
        let s = run(&pool, &case, outer).await;
        assert_eq!(s.value, json!({}));
        assert_eq!(reasons(&s), vec![rp("", "no-location")]);
    }
    // 座標の形が無ければ外側の文字列もそのまま
    let s = run(&pool, &case, json!("ただの文")).await;
    assert_eq!(s.value, json!("ただの文"));
}

#[tokio::test]
async fn st45_strip_empty_object_left_and_approved_location_keeps_fields() {
    let pool = testdb::pool().await;
    let case = Case::new("c01-health", "health");
    let s = run(&pool, &case, json!({"where": {"lat": 1}})).await;
    assert_eq!(s.value, json!({"where": {}}));

    let mut ok = Case::new("c02-browser-history", "browser-history");
    ok.approved = &["location", "browser-history"];
    let v = json!({"url": "https://maps.example/@35.6812,139.7671", "lat": 35.6});
    let s = run(&pool, &ok, v.clone()).await;
    assert_eq!(s.value, v);
    assert!(s.removed.is_empty());
}

#[tokio::test]
async fn st45_strip_position_kinds_keep_coordinates() {
    let pool = testdb::pool().await;
    for (source, kind) in [
        ("s01-stay", "stay"),
        ("s01-place", "place"),
        ("c01-location", "location"),
    ] {
        let case = Case::new(source, kind);
        let v = json!({"lat": 35.6, "lon": 139.7, "note": "35.6812,139.7671"});
        let s = run(&pool, &case, v.clone()).await;
        assert_eq!(s.value, v, "{source}");
    }
}

#[tokio::test]
async fn st45_strip_field_table_rows_decide_by_their_kind() {
    let pool = testdb::pool().await;
    let rows = [row("lat", "photo-location"), row("lon", "photo-location")];
    let v = json!({"lat": 35.6, "lon": 139.7, "width": 100});

    // 写真だけ承認: 表の欄は photo-location の承認がなく、除かれる（理由は表の種類）
    let mut c = Case::new("c01-photo", "photo");
    c.approved = &["photo"];
    c.rows = &rows;
    let s = run(&pool, &c, v.clone()).await;
    assert_eq!(s.value, json!({"width": 100}));
    assert_eq!(
        reasons(&s),
        vec![
            rp("/lat", "kind:photo-location"),
            rp("/lon", "kind:photo-location")
        ]
    );

    // photo-location を承認し location を承認していない: 位置の承認でなく写真の位置の承認で決まる
    c.approved = &["photo", "photo-location"];
    let s = run(&pool, &c, v.clone()).await;
    assert_eq!(s.value, v);

    // location だけ承認して photo-location が無ければ、除く
    c.approved = &["photo", "location"];
    let s = run(&pool, &c, v.clone()).await;
    assert_eq!(s.value, json!({"width": 100}));

    // `*#coords` は座標を見つけた文字列の欄を、表の種類の承認で決める
    let coords = [row("*#coords", "location")];
    let mut c = Case::new("c03-myactivity-search", "search-watch");
    c.approved = &["search-watch"];
    c.rows = &coords;
    let v = json!({"url": "https://maps.example/@35.6812,139.7671", "title": "地図"});
    let s = run(&pool, &c, v.clone()).await;
    assert_eq!(s.value, json!({"title": "地図"}));
    assert_eq!(reasons(&s), vec![rp("/url", "kind:location")]);
    c.approved = &["search-watch", "location"];
    let s = run(&pool, &c, v.clone()).await;
    assert_eq!(s.value, v);
}

#[tokio::test]
async fn st45_strip_erased_stay_blanks_or_strips_by_no_coord_sources() {
    let pool = testdb::pool().await;
    // NO_COORD_SOURCES に無い論理ソースは、承認を問わず `{}`
    for (source, kind) in [
        ("c01-video", "video"),
        ("s01-place", "place"),
        ("x-new-source", "unclassified"),
    ] {
        let mut c = Case::new(source, kind);
        c.approved = &["video", "photo-location", "location", "place"];
        c.erased = true;
        let s = run(&pool, &c, json!({"duration_ms": 300000, "lat": 1})).await;
        assert_eq!(s.value, json!({}), "{source}");
        assert_eq!(reasons(&s), vec![rp("", "erased-stay")], "{source}");
    }
    // NO_COORD_SOURCES にある論理ソースは、座標の欄だけを欄ごと除く
    let mut c = Case::new("c02-window", "window");
    c.approved = &["window", "location"];
    c.erased = true;
    let s = run(
        &pool,
        &c,
        json!({"title": "35.6812, 139.7671 - Google マップ", "pos": [35.6812, 139.7671], "app": "x"}),
    )
    .await;
    assert_eq!(s.value, json!({"app": "x"}));
    assert_eq!(
        reasons(&s),
        vec![rp("/pos", "erased-stay"), rp("/title", "erased-stay")]
    );
    let s = run(&pool, &c, json!({"title": "報告書.docx - Word"})).await;
    assert_eq!(s.value, json!({"title": "報告書.docx - Word"}));
}

#[tokio::test]
async fn st45_strip_reason_order_erased_stay_then_kind_then_no_location() {
    let pool = testdb::pool().await;
    let rows = [row("lat", "photo-location")];
    // 消した時間の `NO_COORD_SOURCES` のソース: erased-stay が先
    let mut c = Case::new("c02-window", "window");
    c.rows = &rows;
    c.erased = true;
    let s = run(&pool, &c, json!({"lat": 1})).await;
    assert_eq!(reasons(&s), vec![rp("/lat", "erased-stay")]);
    // 表の種類（承認なし）と位置の規則が両方当たる欄は kind: が先（表に当たる欄は 2 つ目の規則を当てない）
    c.erased = false;
    let s = run(&pool, &c, json!({"lat": 1, "Lon": 2})).await;
    assert_eq!(
        reasons(&s),
        vec![rp("/Lon", "no-location"), rp("/lat", "kind:photo-location")]
    );
    // 外側の欄を除くなら、中の欄は外側の理由 1 つにまとまる
    let c2 = Case::new("c02-window", "window");
    let s = run(&pool, &c2, json!({"a": [{"lat": 1}, "35.6812,139.7671"]})).await;
    assert_eq!(reasons(&s), vec![rp("/a", "no-location")]);
    assert_eq!(s.value, json!({}));
}

#[tokio::test]
async fn st45_strip_pointer_escapes_keys() {
    let pool = testdb::pool().await;
    let c = Case::new("c02-window", "window");
    let s = run(&pool, &c, json!({"a/b~c": "35.6812,139.7671", "k": 1})).await;
    assert_eq!(s.value, json!({"k": 1}));
    assert_eq!(reasons(&s), vec![rp("/a~1b~0c", "no-location")]);
}
