// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 種類の登録簿・論理ソースの種類・欄の表・最初の承認の移行と `GET /kinds`（ST38 / design D1・D2・D5・D6・D14・D20）。
//! 数えて比べる試験は、他の試験が論理ソースを足す共有の DB でなく、回のテンプレートの写し（`isolated()`）で行う。
//! 期待の表は spec の表を試験に書き写したもの（移行の中身を読んで作らない）。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use serde_json::Value;
use sqlx::Row;
use std::collections::BTreeSet;
use tower::ServiceExt as _;

use crate::satellite_authn_tests::{body_string, login, random_password};
use crate::{testdb, App};

const TOKEN: &str = "test-token-0123456789abcdef";
const THIS_MIGRATION: &str = "202612031200_satellite_kinds";
const EXTERNAL_AI: &str = "ashiato.ai-external";
const LOCAL_AI: &str = "ashiato.ai-local";

/// spec の 17 の種類（番号の順）: 名前・表示名。
const KINDS: [(&str, &str); 17] = [
    ("location", "位置"),
    ("stay", "滞在"),
    ("place", "場所"),
    ("app-usage", "アプリ利用"),
    ("window", "ウィンドウ（題名）"),
    ("browser-history", "ブラウザ履歴（URL）"),
    ("health", "健康"),
    ("search-watch", "検索・視聴の履歴"),
    ("operation", "稼働状況"),
    ("photo", "写真"),
    ("video", "動画"),
    ("photo-location", "写真の位置"),
    ("screenshot", "スクリーンショット"),
    ("subjective", "主観"),
    ("attribute", "個人属性"),
    ("person", "人物"),
    ("unclassified", "未分類"),
];

/// spec の表: 種類 → 移行が入れる論理ソース（27 本）。
const SOURCE_KINDS: [(&str, &[&str]); 13] = [
    (
        "location",
        &[
            "c01-location",
            "c03-timeline-move",
            "c03-timeline-route",
            "c03-timeline-signal",
            "c03-legacy-location",
            "c03-legacy-activity",
        ],
    ),
    (
        "stay",
        &["s01-stay", "c03-timeline-visit", "c03-legacy-visit"],
    ),
    ("place", &["s01-place"]),
    ("app-usage", &["c01-app-usage", "c01-app-usage-rollup"]),
    ("window", &["c02-window"]),
    ("browser-history", &["c02-browser-history"]),
    (
        "search-watch",
        &[
            "c03-youtube-watch",
            "c03-youtube-search",
            "c03-chrome-history",
            "c03-myactivity-youtube",
        ],
    ),
    (
        "operation",
        &["c01-clock", "c01-health-permission", "s01-archive-inbox"],
    ),
    ("photo", &["c01-photo", "c01-image"]),
    ("video", &["c01-video"]),
    ("screenshot", &["c01-screenshot"]),
    ("subjective", &["s01-feeling"]),
    ("attribute", &["s01-attribute"]),
];

/// spec の欄の表の `photo-location` の 23 行（論理ソースの名前の形・part・path）。
fn photo_location_fields() -> BTreeSet<(String, String, String)> {
    let mut rows = BTreeSet::new();
    for source in ["c01-photo", "c01-image", "c01-screenshot"] {
        for (part, path) in [
            ("parsed", "lat"),
            ("parsed", "lon"),
            ("raw", "exif.GPS*"),
            ("raw", "exif.Xmp"),
            ("raw", "store.latitude"),
            ("raw", "store.longitude"),
        ] {
            rows.insert((source.to_owned(), part.to_owned(), path.to_owned()));
        }
    }
    for (part, path) in [
        ("parsed", "lat"),
        ("parsed", "lon"),
        ("raw", "container.LOCATION"),
        ("raw", "store.latitude"),
        ("raw", "store.longitude"),
    ] {
        rows.insert(("c01-video".to_owned(), part.to_owned(), path.to_owned()));
    }
    rows
}

/// spec の欄の表の `location` の 9 行。
fn location_fields() -> BTreeSet<(String, String, String)> {
    let mut rows = BTreeSet::new();
    for source in ["c03-myactivity-*", "c03-youtube-*", "c03-chrome-history"] {
        for (part, path) in [
            ("raw", "locationInfos"),
            ("raw", "*#coords"),
            ("parsed", "*#coords"),
        ] {
            rows.insert((source.to_owned(), part.to_owned(), path.to_owned()));
        }
    }
    rows
}

/// 回のテンプレートの写しの上で、画面のログインを済ませた App。
async fn app_on(pool: &sqlx::PgPool) -> (App, String) {
    let password = random_password();
    let app = App::for_test(pool.clone(), TOKEN).with_web_login(&password, 0);
    let cookie = login(&app, &password).await;
    (app, cookie)
}

async fn get_kinds(app: &App, cookie: &str) -> Value {
    let res = crate::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/kinds")
                .header(
                    header::COOKIE,
                    format!("{}={cookie}", crate::web_session::COOKIE_NAME),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    serde_json::from_str(&body_string(res).await).unwrap()
}

fn kind_of<'a>(body: &'a Value, name: &str) -> &'a Value {
    body["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["name"] == name)
        .unwrap_or_else(|| panic!("種類 {name} が無い"))
}

fn fields_of(kind: &Value) -> BTreeSet<(String, String, String)> {
    kind["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f["source"].as_str().unwrap().to_owned(),
                f["part"].as_str().unwrap().to_owned(),
                f["path"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

async fn kind_name_of_source(pool: &sqlx::PgPool, source: &str) -> String {
    sqlx::query_scalar(
        "SELECT k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id WHERE s.logical_source = $1",
    )
    .bind(source)
    .fetch_one(pool)
    .await
    .unwrap()
}

/// 全部の版を、`times` 回ぶん素の `raw_sql` で当てる（移行は当て直しても壊れない形）。
async fn apply_all(pool: &sqlx::PgPool, times: usize) {
    for _ in 0..times {
        for (label, sql) in crate::MIGRATIONS {
            sqlx::raw_sql(sql)
                .execute(pool)
                .await
                .unwrap_or_else(|e| panic!("{label}: {e}"));
        }
    }
}

fn this_migration_sql() -> &'static str {
    crate::MIGRATIONS
        .iter()
        .find(|(n, _)| *n == THIS_MIGRATION)
        .unwrap()
        .1
}

/// DB の誤りの SQLSTATE（DB の誤りでなければ None）。
fn sqlstate(err: &sqlx::Error) -> Option<String> {
    err.as_database_error()
        .and_then(|e| e.code())
        .map(|c| c.into_owned())
}

async fn insert_source(pool: &sqlx::PgPool, logical_source: &str, display_name: &str) {
    sqlx::query(
        "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
         VALUES ($1, $2, 86400, 'none')",
    )
    .bind(logical_source)
    .bind(display_name)
    .execute(pool)
    .await
    .unwrap();
}

// Scenario: 移行の後、17 の種類が名前と表示名で並ぶ
#[tokio::test]
async fn st38_registry_seventeen_kinds_by_name_and_display_name() {
    let db = testdb::isolated().await;
    let (app, cookie) = app_on(&db.pool().await).await;
    let body = get_kinds(&app, &cookie).await;
    let got: Vec<(String, String)> = body["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| {
            (
                k["name"].as_str().unwrap().to_owned(),
                k["display_name"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let want: Vec<(String, String)> = KINDS
        .iter()
        .map(|(n, d)| ((*n).to_owned(), (*d).to_owned()))
        .collect();
    assert_eq!(got, want);
    assert!(got.iter().all(|(n, _)| !n.contains(':')));
}

// Scenario: 本体の種類の名前は変えられない
#[tokio::test]
async fn st38_registry_builtin_kind_name_cannot_change() {
    let db = testdb::isolated_with_app().await;
    // アプリの接続は種類の表を書けない（権限）。所有者の接続も門（トリガ）で断られる
    // 42501 は権限が無い、P0001 は門の RAISE（review/code.md R22 (b)。どの DB の誤りでも通る形にしない）
    for (pool, code) in [(&db.app, "42501"), (&db.owner, "P0001")] {
        let err = sqlx::query("UPDATE core.data_kind SET name = 'wellness' WHERE name = 'health'")
            .execute(pool)
            .await
            .unwrap_err();
        assert_eq!(sqlstate(&err).as_deref(), Some(code), "{err}");
    }
    let (app, cookie) = app_on(&db.owner).await;
    let body = get_kinds(&app, &cookie).await;
    let names: Vec<&str> = body["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"health"));
    assert!(!names.contains(&"wellness"));
    // 表示名は変えられる
    sqlx::query("UPDATE core.data_kind SET display_name = '健康データ' WHERE name = 'health'")
        .execute(&db.owner)
        .await
        .unwrap();
}

// Scenario: 移行の後、すべての論理ソースが表のとおりの種類を持つ
#[tokio::test]
async fn st38_registry_every_source_has_its_table_kind() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    let got: BTreeSet<(String, String)> = sqlx::query(
        "SELECT s.logical_source, k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap()
    .iter()
    .map(|r| (r.get(0), r.get(1)))
    .collect();
    let want: BTreeSet<(String, String)> = SOURCE_KINDS
        .iter()
        .flat_map(|(k, ss)| ss.iter().map(move |s| ((*s).to_owned(), (*k).to_owned())))
        .collect();
    assert_eq!(want.len(), 27);
    assert_eq!(got, want);
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM core.source")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, 27);
}

// Scenario: 種類を指さずに足した論理ソースは未分類に入る
#[tokio::test]
async fn st38_registry_source_without_kind_goes_to_unclassified() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    insert_source(&pool, "c09-new-thing", "新しいもの").await;
    assert_eq!(
        kind_name_of_source(&pool, "c09-new-thing").await,
        "unclassified"
    );
    // 欄だけの種類は論理ソースの種類にできない
    let err = sqlx::query(
        "UPDATE core.source SET kind_id = (SELECT id FROM core.data_kind WHERE name = 'photo-location')
          WHERE logical_source = 'c09-new-thing'",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(&err).as_deref(), Some("P0001"), "{err}");
    assert!(err.to_string().contains("欄だけの種類"), "{err}");
    assert_eq!(
        kind_name_of_source(&pool, "c09-new-thing").await,
        "unclassified"
    );
}

// Scenario: 種類を空にした論理ソースの行は作れない
#[tokio::test]
async fn st38_registry_source_kind_cannot_be_emptied() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    let err =
        sqlx::query("UPDATE core.source SET kind_id = NULL WHERE logical_source = 'c01-location'")
            .execute(&pool)
            .await
            .unwrap_err();
    // 23502 は NOT NULL の違反
    assert_eq!(sqlstate(&err).as_deref(), Some("23502"), "{err}");
    assert_eq!(kind_name_of_source(&pool, "c01-location").await, "location");
}

// Scenario: 移行の前からある製品の行は、製品名で種類が入る
#[tokio::test]
async fn st38_registry_preexisting_product_rows_get_kind_by_product_name() {
    let (_db, pool) = testdb::scratch_migrated_before(THIS_MIGRATION).await;
    // 書庫の取り込みが足した形（`ensure_myactivity_source`）: 種類の列はまだ無い
    for (name, display) in [
        ("c03-myactivity-map", "マイアクティビティ: マップ"),
        ("c03-myactivity-search", "マイアクティビティ: 検索"),
    ] {
        sqlx::query(
            "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
             VALUES ($1, $2, 5184000, 'none')",
        )
        .bind(name)
        .bind(display)
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::raw_sql(this_migration_sql())
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        kind_name_of_source(&pool, "c03-myactivity-map").await,
        "unclassified"
    );
    assert_eq!(
        kind_name_of_source(&pool, "c03-myactivity-search").await,
        "search-watch"
    );
}

// Scenario: 移行の前からある表に無い論理ソースは未分類に入り、サーバは起動する
#[tokio::test]
async fn st38_registry_preexisting_unknown_source_is_unclassified_and_server_starts() {
    let (_db, pool) = testdb::scratch_migrated_before(THIS_MIGRATION).await;
    sqlx::query(
        "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
         VALUES ('c09-early', '早く入ったもの', 86400, 'none')",
    )
    .execute(&pool)
    .await
    .unwrap();
    // 空の行を埋めてから必須にするので、移行は落ちない（落ちるとサーバが起動しない）
    sqlx::raw_sql(this_migration_sql())
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        kind_name_of_source(&pool, "c09-early").await,
        "unclassified"
    );
    // 起動の入口（所有者が全版を当てる `migrate`）も通る
    crate::migrate(&pool).await.unwrap();
    assert_eq!(
        kind_name_of_source(&pool, "c09-early").await,
        "unclassified"
    );
}

// Scenario: 写真の撮影位置は写真の位置の種類に属する
#[tokio::test]
async fn st38_registry_photo_location_fields_belong_to_photo_location() {
    let db = testdb::isolated().await;
    let (app, cookie) = app_on(&db.pool().await).await;
    let body = get_kinds(&app, &cookie).await;
    let kind = kind_of(&body, "photo-location");
    let fields = fields_of(kind);
    assert_eq!(fields.len(), 23);
    assert_eq!(fields, photo_location_fields());
    assert_eq!(kind["sources"].as_array().unwrap().len(), 0);
    assert_eq!(kind["field_only"], true);
}

// Scenario: 検索・視聴の履歴の居た位置と URL の座標は位置の種類に属する
#[tokio::test]
async fn st38_registry_search_watch_locations_and_url_coords_belong_to_location() {
    let db = testdb::isolated().await;
    let (app, cookie) = app_on(&db.pool().await).await;
    let body = get_kinds(&app, &cookie).await;
    let fields = fields_of(kind_of(&body, "location"));
    assert_eq!(fields.len(), 9);
    assert_eq!(fields, location_fields());
}

// Scenario: 移行を 2 回当てても欄の表の行の数は同じ
#[tokio::test]
async fn st38_registry_applying_twice_keeps_field_table_row_count() {
    let db = testdb::scratch().await;
    let pool = db.pool().await;
    apply_all(&pool, 2).await;
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM core.kind_field")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 32);
}

// Scenario: 移行を当て直しても最初の承認は増えない
#[tokio::test]
async fn st38_registry_applying_twice_keeps_initial_approvals() {
    let db = testdb::scratch().await;
    let pool = db.pool().await;
    apply_all(&pool, 2).await;
    let count = |identifier: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM core.satellite_approval a JOIN core.satellite s ON s.id = a.satellite_id
                  WHERE s.identifier = $1 AND a.direction = 'read' AND a.initial AND a.revoked_at IS NULL",
            )
            .bind(identifier)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM core.satellite_approval")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(total, 23);
    assert_eq!(count(EXTERNAL_AI).await, 8);
    assert_eq!(count(LOCAL_AI).await, 15);
    // 外部 AI に検索・視聴の履歴・人物・未分類は入れない
    let withheld: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.satellite_approval a
           JOIN core.satellite s ON s.id = a.satellite_id JOIN core.data_kind k ON k.id = a.kind_id
          WHERE s.identifier = $1 AND k.name IN ('search-watch', 'person', 'unclassified')",
    )
    .bind(EXTERNAL_AI)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(withheld, 0);
}
