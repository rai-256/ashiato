// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 種類を選び直す口 `PUT /sources/{logical_source}/kind`（ST38 / design D13・D14・D19・D20）。
//! 回のテンプレートの写し（`isolated()`）の上で、論理ソースを足してから選び直す。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use serde_json::Value;
use tower::ServiceExt as _;

use crate::archive::classify::KnownKind::MyActivity;
use crate::archive::myactivity::source_name;
use crate::archive_flow_tests::{myactivity, Inbox};
use crate::satellite_authn_tests::{body_string, login, random_password};
use crate::{testdb, App};

const TOKEN: &str = "test-token-0123456789abcdef";
const MAPS: &str = "c03-myactivity-maps";

#[derive(Clone, Default)]
struct CapturedLog(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for CapturedLog {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for CapturedLog {
    type Writer = Self;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// 回のテンプレートの写しの上の App・ログインの印・画面のパスワード。
async fn app_on(pool: &sqlx::PgPool) -> (App, String, String) {
    let password = random_password();
    let app = App::for_test(pool.clone(), TOKEN).with_web_login(&password, 0);
    let cookie = login(&app, &password).await;
    (app, cookie, password)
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

async fn kind_of_source(pool: &sqlx::PgPool, source: &str) -> String {
    sqlx::query_scalar(
        "SELECT k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id
          WHERE s.logical_source = $1",
    )
    .bind(source)
    .fetch_one(pool)
    .await
    .unwrap()
}

thread_local! {
    /// この試験の糸で受けた応答の見出し（名前と値）を全部つなぐ（R5。パスワードと値が見出しに出ないことを見る）。
    static SEEN_HEADERS: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

fn remember_headers(headers: &axum::http::HeaderMap) {
    SEEN_HEADERS.with(|s| {
        let mut s = s.borrow_mut();
        for (name, value) in headers {
            s.push_str(name.as_str());
            s.push_str(": ");
            s.push_str(&String::from_utf8_lossy(value.as_bytes()));
            s.push('\n');
        }
    });
}

fn seen_headers() -> String {
    SEEN_HEADERS.with(|s| s.borrow().clone())
}

fn cookie_header(cookie: &str) -> String {
    format!("{}={cookie}", crate::web_session::COOKIE_NAME)
}

async fn put_kind(
    app: &App,
    cookie: Option<&str>,
    source: &str,
    body: Value,
) -> (StatusCode, String) {
    let mut req = Request::builder()
        .method(Method::PUT)
        .uri(format!("/sources/{source}/kind"))
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, cookie_header(c));
    }
    let res = crate::router(app.clone())
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    remember_headers(res.headers());
    (res.status(), body_string(res).await)
}

async fn get_kinds(app: &App, cookie: &str) -> Value {
    let res = crate::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/kinds")
                .header(header::COOKIE, cookie_header(cookie))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    serde_json::from_str(&body_string(res).await).unwrap()
}

fn kind_value<'a>(body: &'a Value, name: &str) -> &'a Value {
    body["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["name"] == name)
        .unwrap()
}

fn error_of(body: &str) -> String {
    serde_json::from_str::<Value>(body).unwrap()["error"]
        .as_str()
        .unwrap()
        .to_owned()
}

// Scenario: パスワードを入れ直すと、未分類の製品を位置に選び直せる
#[tokio::test]
async fn st38_reassign_with_password_moves_unclassified_product_to_location() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    insert_source(&pool, MAPS, "マイアクティビティ: マップ").await;
    let (app, cookie, password) = app_on(&pool).await;
    assert_eq!(kind_of_source(&pool, MAPS).await, "unclassified");
    let (status, _) = put_kind(
        &app,
        Some(&cookie),
        MAPS,
        serde_json::json!({"kind": "location", "password": password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kind_of_source(&pool, MAPS).await, "location");
    let kinds = get_kinds(&app, &cookie).await;
    let sources = kind_value(&kinds, "location")["sources"]
        .as_array()
        .unwrap();
    assert!(sources.iter().any(|s| s["logical_source"] == MAPS));
}

// Scenario: パスワードが違えば種類は変わらない
#[tokio::test]
async fn st38_reassign_wrong_password_keeps_the_kind_and_the_login() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    insert_source(&pool, MAPS, "マイアクティビティ: マップ").await;
    let (app, cookie, _) = app_on(&pool).await;
    let (status, body) = put_kind(
        &app,
        Some(&cookie),
        MAPS,
        serde_json::json!({"kind": "location", "password": "wrong-password-0123"}),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(error_of(&body), "wrong_password");
    assert_eq!(kind_of_source(&pool, MAPS).await, "unclassified");
    // ログインは保たれる
    let res = crate::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/kinds")
                .header(header::COOKIE, cookie_header(&cookie))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

// Scenario: 未分類へ戻すのにパスワードは要らない
#[tokio::test]
async fn st38_reassign_back_to_unclassified_needs_no_password() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    insert_source(&pool, MAPS, "マイアクティビティ: マップ").await;
    let (app, cookie, password) = app_on(&pool).await;
    let (status, _) = put_kind(
        &app,
        Some(&cookie),
        MAPS,
        serde_json::json!({"kind": "location", "password": password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = put_kind(
        &app,
        Some(&cookie),
        MAPS,
        serde_json::json!({"kind": "unclassified"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kind_of_source(&pool, MAPS).await, "unclassified");
}

// Scenario: マイアクティビティでない論理ソースは選び直せない
#[tokio::test]
async fn st38_reassign_non_myactivity_source_is_not_reassignable() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    let (app, cookie, password) = app_on(&pool).await;
    let before_location = kind_of_source(&pool, "c01-location").await;
    let before_window = kind_of_source(&pool, "c02-window").await;
    for (source, kind) in [("c01-location", "unclassified"), ("c02-window", "location")] {
        let (status, body) = put_kind(
            &app,
            Some(&cookie),
            source,
            serde_json::json!({"kind": kind, "password": password}),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "{source}");
        assert_eq!(error_of(&body), "not_reassignable");
    }
    assert_eq!(kind_of_source(&pool, "c01-location").await, before_location);
    assert_eq!(kind_of_source(&pool, "c02-window").await, before_window);
}

// Scenario: 知らない種類と写真の位置には選び直せない
#[tokio::test]
async fn st38_reassign_unknown_kind_and_photo_location_are_refused() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    insert_source(&pool, MAPS, "マイアクティビティ: マップ").await;
    let (app, cookie, password) = app_on(&pool).await;
    for kind in ["sleep", "photo-location"] {
        let (status, body) = put_kind(
            &app,
            Some(&cookie),
            MAPS,
            serde_json::json!({"kind": kind, "password": password}),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{kind}");
        assert_eq!(error_of(&body), "unknown_kind");
    }
    assert_eq!(kind_of_source(&pool, MAPS).await, "unclassified");
}

/// 「マップ」の項目を持つ書庫を 1 つ置き、取り込ませる（`n` 番目。時刻を変えて別の書庫にする）。
async fn ingest_maps(inbox: &Inbox, n: usize) {
    let body = myactivity("マップ").replace(
        "2026-09-12T03:00:00Z",
        &format!("2026-09-{:02}T03:00:00Z", 12 + n),
    );
    inbox.confirm(MyActivity, body.as_bytes()).await;
    inbox.put(
        &format!("takeout-2026091{n}T000000Z-001.zip"),
        &[("Takeout/My Activity/活動.json", body.as_bytes())],
    );
}

// Scenario: 書庫を取り込み直しても、選び直した種類は戻らない
#[tokio::test]
async fn st38_reassign_survives_ingesting_the_archive_again() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    let inbox = Inbox::on("st38-reassign", pool.clone()).await;
    let name = source_name("マップ");
    ingest_maps(&inbox, 0).await;
    inbox.spawn(true);
    inbox
        .until("マップが格納されない", || async {
            inbox.events(&name).await == 1
        })
        .await;
    assert_eq!(kind_of_source(&pool, &name).await, "unclassified");
    let (app, cookie, password) = app_on(&pool).await;
    let (status, _) = put_kind(
        &app,
        Some(&cookie),
        &name,
        serde_json::json!({"kind": "location", "password": password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    ingest_maps(&inbox, 1).await;
    inbox
        .until("マップが取り込み直されない", || async {
            inbox.events(&name).await == 2
        })
        .await;
    assert_eq!(kind_of_source(&pool, &name).await, "location");
}

// Scenario: 移行を当て直しても、選び直した種類は戻らない
#[tokio::test]
async fn st38_reassign_survives_reapplying_the_migrations() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    insert_source(&pool, MAPS, "マイアクティビティ: マップ").await;
    let (app, cookie, password) = app_on(&pool).await;
    let (status, _) = put_kind(
        &app,
        Some(&cookie),
        MAPS,
        serde_json::json!({"kind": "location", "password": password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    for (label, sql) in crate::MIGRATIONS {
        sqlx::raw_sql(sql)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("{label}: {e}"));
    }
    assert_eq!(kind_of_source(&pool, MAPS).await, "location");
}

async fn source_kind_rows(pool: &sqlx::PgPool) -> Vec<(String, i16)> {
    sqlx::query_as(
        "SELECT outcome, status FROM core.access_log WHERE route = 'source-kind' ORDER BY at",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

// Scenario: 選び直しの求めは読み出しの記録に残り、パスワードは残らない
#[tokio::test]
async fn st38_reassign_requests_are_logged_without_the_password() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    insert_source(&pool, MAPS, "マイアクティビティ: マップ").await;
    let (app, cookie, password) = app_on(&pool).await;
    let wrong = format!("wrong-{}", uuid::Uuid::new_v4());
    let before = source_kind_rows(&pool).await.len();
    let captured = CapturedLog::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(captured.clone())
        .with_ansi(false)
        .without_time()
        .finish();
    let guard = tracing::subscriber::set_default(subscriber);
    let (ok, _) = put_kind(
        &app,
        Some(&cookie),
        MAPS,
        serde_json::json!({"kind": "location", "password": password}),
    )
    .await;
    let (bad, _) = put_kind(
        &app,
        Some(&cookie),
        MAPS,
        serde_json::json!({"kind": "location", "password": wrong}),
    )
    .await;
    drop(guard);
    assert_eq!((ok, bad), (StatusCode::OK, StatusCode::FORBIDDEN));
    let rows = source_kind_rows(&pool).await;
    assert_eq!(
        rows[before..],
        [("ok".to_owned(), 200), ("forbidden".to_owned(), 403)]
    );
    let dump: String =
        sqlx::query_scalar("SELECT coalesce(string_agg(a::text, ' '), '') FROM core.access_log a")
            .fetch_one(&pool)
            .await
            .unwrap();
    let log = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let headers = seen_headers();
    assert!(!headers.is_empty());
    for secret in [&password, &wrong] {
        assert!(!dump.contains(secret.as_str()));
        assert!(!log.contains(secret.as_str()));
        assert!(!headers.contains(secret.as_str()));
    }
}

// Scenario: 別の種類に選び直した製品の居た位置も、位置の種類に属する
#[tokio::test]
async fn st38_reassign_keeps_location_fields_under_location() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    insert_source(
        &pool,
        "c03-myactivity-shopping",
        "マイアクティビティ: ショッピング",
    )
    .await;
    let (app, cookie, password) = app_on(&pool).await;
    let (status, _) = put_kind(
        &app,
        Some(&cookie),
        "c03-myactivity-shopping",
        serde_json::json!({"kind": "browser-history", "password": password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let kinds = get_kinds(&app, &cookie).await;
    let history = kind_value(&kinds, "browser-history")["sources"]
        .as_array()
        .unwrap();
    assert!(history
        .iter()
        .any(|s| s["logical_source"] == "c03-myactivity-shopping"));
    let fields = kind_value(&kinds, "location")["fields"].as_array().unwrap();
    for path in ["locationInfos", "*#coords"] {
        assert!(
            fields
                .iter()
                .any(|f| f["source"] == "c03-myactivity-*" && f["path"] == path),
            "{path}"
        );
    }
}

/// 断る順（ログインの印 → 資格情報の種類 → 本文の型 → 回数の制限）の入り口の断り。
#[tokio::test]
async fn st38_reassign_refuses_without_web_login_and_with_wrong_content_type() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    insert_source(&pool, MAPS, "マイアクティビティ: マップ").await;
    let (app, cookie, password) = app_on(&pool).await;
    let body = serde_json::json!({"kind": "location", "password": password});
    let (status, _) = put_kind(&app, None, MAPS, body.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let res = crate::router(app.clone())
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(format!("/sources/{MAPS}/kind"))
                .header(header::COOKIE, cookie_header(&cookie))
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(kind_of_source(&pool, MAPS).await, "unclassified");
    assert_eq!(
        source_kind_rows(&pool).await,
        [
            ("unauthorized".to_owned(), 401),
            ("forbidden".to_owned(), 415)
        ]
    );
}

/// 選び直しは、照合から commit まで印を持つ（review/code.md R13）。
#[tokio::test]
async fn st38_reassign_holds_the_check_permit_until_commit() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    insert_source(&pool, MAPS, "マイアクティビティ: マップ").await;
    let (app, cookie, password) = app_on(&pool).await;
    let status = crate::st38_approve_tests::held_until_commit(
        &pool,
        format!("SELECT 1 FROM core.source WHERE logical_source = '{MAPS}' FOR UPDATE"),
        move || {
            tokio::spawn(crate::st38_approve_tests::post_json_status(
                app,
                cookie,
                Method::PUT,
                format!("/sources/{MAPS}/kind"),
                serde_json::json!({"kind": "location", "password": password}),
            ))
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kind_of_source(&pool, MAPS).await, "location");
}
