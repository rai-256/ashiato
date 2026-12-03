// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 資格情報の発行にパスワードを求める（ST38 / design D13。ST29 の口 `POST /satellites/{id}/credentials`）。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt as _;

use crate::satellite_authn_tests::{body_string, login, random_password};
use crate::{testdb, App};

const TOKEN: &str = "test-token-0123456789abcdef";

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

struct Ctx {
    /// 回の写しを試験の終わりまで持つ（落とすと DB が消える）。
    _db: testdb::TestDb,
    pool: sqlx::PgPool,
    app: App,
    cookie: String,
    password: String,
    satellite: uuid::Uuid,
}

impl Ctx {
    async fn new() -> Self {
        let db = testdb::isolated().await;
        let pool = db.pool().await;
        let password = random_password();
        let app = App::for_test(pool.clone(), TOKEN).with_web_login(&password, 0);
        let cookie = login(&app, &password).await;
        let res = crate::router(app.clone())
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/satellites")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(
                        header::COOKIE,
                        format!("{}={cookie}", crate::web_session::COOKIE_NAME),
                    )
                    .body(Body::from(
                        json!({"name": "読書ログ", "identifier": "dev.st38.booklog"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
        let v: Value = serde_json::from_str(&body_string(res).await).unwrap();
        let satellite = v["id"].as_str().unwrap().parse().unwrap();
        Self {
            _db: db,
            pool,
            app,
            cookie,
            password,
            satellite,
        }
    }

    async fn issue(&self, content_type: &str, body: String) -> (StatusCode, String) {
        let res = crate::router(self.app.clone())
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/satellites/{}/credentials", self.satellite))
                    .header(header::CONTENT_TYPE, content_type)
                    .header(
                        header::COOKIE,
                        format!("{}={}", crate::web_session::COOKIE_NAME, self.cookie),
                    )
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        remember_headers(res.headers());
        (res.status(), body_string(res).await)
    }

    async fn issue_json(&self, body: Value) -> (StatusCode, String) {
        self.issue("application/json", body.to_string()).await
    }

    async fn credentials(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM core.satellite_credential WHERE satellite_id = $1")
            .bind(self.satellite)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    /// ログインが保たれている（画面のログインで一覧が読める）。
    async fn still_logged_in(&self) -> bool {
        let res = crate::router(self.app.clone())
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/satellites")
                    .header(
                        header::COOKIE,
                        format!("{}={}", crate::web_session::COOKIE_NAME, self.cookie),
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        res.status() == StatusCode::OK
    }
}

fn error_of(body: &str) -> String {
    serde_json::from_str::<Value>(body).unwrap()["error"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn issue_rows(pool: &sqlx::PgPool) -> Vec<(String, i16)> {
    sqlx::query_as(
        "SELECT outcome, status FROM core.access_log
          WHERE route = 'satellite-credential-issue' ORDER BY at",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

// Scenario: パスワードが違えば資格情報は発行されない
#[tokio::test]
async fn st38_issue_wrong_or_missing_password_issues_nothing() {
    let c = Ctx::new().await;
    for body in [
        json!({"label": "携帯", "password": "wrong-password-0123"}),
        json!({"label": "携帯"}),
    ] {
        let (status, text) = c.issue_json(body).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(error_of(&text), "wrong_password");
        assert!(!text.contains("ashsat_"));
    }
    assert_eq!(c.credentials().await, 0);
    assert!(c.still_logged_in().await);
    let (status, _) = c
        .issue_json(json!({"label": "携帯", "password": c.password}))
        .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "正しいパスワードなら発行される"
    );
}

// Scenario: 失敗が回数の制限を超えると、正しいパスワードでも発行されない
#[tokio::test]
async fn st38_issue_throttled_failures_block_the_right_password() {
    let c = Ctx::new().await;
    // ログインの口で 1 回
    let res = crate::router(c.app.clone())
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/session")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"password": "wrong-login-0123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    // 発行の口で制限まで（制限は 10 回。1 回は済んだので 9 回）
    for _ in 0..9 {
        let (status, _) = c
            .issue_json(json!({"label": "携帯", "password": "wrong-password-0123"}))
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (status, text) = c
        .issue_json(json!({"label": "携帯", "password": c.password}))
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert!(!text.contains("ashsat_"));
    assert_eq!(c.credentials().await, 0);
}

// Scenario: 発行の求めは読み出しの記録に残り、パスワードと値は残らない
#[tokio::test]
async fn st38_issue_requests_are_logged_without_password_or_value() {
    let c = Ctx::new().await;
    let wrong = format!("wrong-{}", uuid::Uuid::new_v4());
    let before = issue_rows(&c.pool).await.len();
    let captured = CapturedLog::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(captured.clone())
        .with_ansi(false)
        .without_time()
        .finish();
    let guard = tracing::subscriber::set_default(subscriber);
    let (ok, issued) = c
        .issue_json(json!({"label": "携帯", "password": c.password}))
        .await;
    let (bad, _) = c
        .issue_json(json!({"label": "携帯", "password": wrong}))
        .await;
    drop(guard);
    assert_eq!((ok, bad), (StatusCode::CREATED, StatusCode::FORBIDDEN));
    assert_eq!(
        issue_rows(&c.pool).await[before..],
        [("ok".to_owned(), 201), ("forbidden".to_owned(), 403)]
    );
    let value = serde_json::from_str::<Value>(&issued).unwrap()["value"]
        .as_str()
        .unwrap()
        .to_owned();
    let dump: String =
        sqlx::query_scalar("SELECT coalesce(string_agg(a::text, ' '), '') FROM core.access_log a")
            .fetch_one(&c.pool)
            .await
            .unwrap();
    let log = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let headers = seen_headers();
    assert!(!headers.is_empty());
    for secret in [&c.password, &wrong, &value] {
        assert!(!dump.contains(secret.as_str()));
        assert!(!log.contains(secret.as_str()));
        assert!(!headers.contains(secret.as_str()));
    }
}

// Scenario: 発行の口は JSON でない本文を断る
#[tokio::test]
async fn st38_issue_refuses_a_body_that_is_not_json() {
    let c = Ctx::new().await;
    let (status, text) = c
        .issue(
            "text/plain",
            json!({"label": "携帯", "password": c.password}).to_string(),
        )
        .await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert!(!text.contains("ashsat_"));
    assert_eq!(c.credentials().await, 0);
}

/// 発行は、照合から commit まで印を持つ（review/code.md R13）。
#[tokio::test]
async fn st38_issue_holds_the_check_permit_until_commit() {
    let c = Ctx::new().await;
    let (app, cookie, password, sat) = (
        c.app.clone(),
        c.cookie.clone(),
        c.password.clone(),
        c.satellite,
    );
    let status = crate::st38_approve_tests::held_until_commit(
        &c.pool,
        format!("SELECT 1 FROM core.satellite WHERE id = '{sat}' FOR UPDATE"),
        move || {
            tokio::spawn(crate::st38_approve_tests::post_json_status(
                app,
                cookie,
                Method::POST,
                format!("/satellites/{sat}/credentials"),
                json!({"label": "携帯", "password": password}),
            ))
        },
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}
