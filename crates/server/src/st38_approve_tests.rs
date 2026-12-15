// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 承認・取り消し・見送るの口と、衛星の一覧の状態（ST38 / design D4・D5・D8・D13・D14・D18）。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt as _;

use crate::satellite_authn_tests::{body_string, login, random_password, seed_credential};
use crate::{testdb, App};

const TOKEN: &str = "test-token-0123456789abcdef";
const NIL: &str = "00000000-0000-0000-0000-000000000000";
const EXTERNAL: &str = "ashiato.ai-external";
const LOCAL: &str = "ashiato.ai-local";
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
}

impl Ctx {
    async fn new() -> Self {
        let db = testdb::isolated().await;
        let pool = db.pool().await;
        let password = random_password();
        let app = App::for_test(pool.clone(), TOKEN).with_web_login(&password, 0);
        let cookie = login(&app, &password).await;
        Self {
            _db: db,
            pool,
            app,
            cookie,
            password,
        }
    }

    async fn send(
        &self,
        method: Method,
        uri: &str,
        auth: (Option<&str>, Option<&str>),
        content_type: Option<&str>,
        body: Option<String>,
    ) -> (StatusCode, String) {
        let mut b = Request::builder().method(method).uri(uri);
        if let Some(c) = auth.0 {
            b = b.header(
                header::COOKIE,
                format!("{}={c}", crate::web_session::COOKIE_NAME),
            );
        }
        if let Some(t) = auth.1 {
            b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        if let Some(ct) = content_type {
            b = b.header(header::CONTENT_TYPE, ct);
        }
        let req = b.body(Body::from(body.unwrap_or_default())).unwrap();
        let res = crate::router(self.app.clone()).oneshot(req).await.unwrap();
        remember_headers(res.headers());
        (res.status(), body_string(res).await)
    }

    /// 画面のログイン付きで JSON を送る。
    async fn web(&self, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, String) {
        let json = body.is_some();
        self.send(
            method,
            uri,
            (Some(&self.cookie), None),
            json.then_some("application/json"),
            body.map(|v| v.to_string()),
        )
        .await
    }

    async fn add_satellite(&self, name: &str) -> uuid::Uuid {
        let id = uuid::Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.satellite (id, identifier, name, registered_at) VALUES ($1, $2, $3, now())",
        )
        .bind(id)
        .bind(format!("dev.t{}.sat", id.simple()))
        .bind(name)
        .execute(&self.pool)
        .await
        .unwrap();
        id
    }

    async fn declare(&self, sat: uuid::Uuid, kind: &str, direction: &str) {
        let origin = (direction == "write").then_some("collected");
        sqlx::query(
            "INSERT INTO core.satellite_declaration
               (id, user_id, satellite_id, kind_id, direction, origin, declared_at)
             SELECT gen_random_uuid(), $1::uuid, $2, k.id, $4, $5, now()
               FROM core.data_kind k WHERE k.name = $3",
        )
        .bind(NIL)
        .bind(sat)
        .bind(kind)
        .bind(direction)
        .bind(origin)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    /// 承認の行を直に入れる（口を通さない前提づくり）。
    async fn grant(&self, sat: uuid::Uuid, kind: &str, direction: &str) {
        sqlx::query(
            "INSERT INTO core.satellite_approval (id, user_id, satellite_id, kind_id, direction, granted_at)
             SELECT gen_random_uuid(), $1::uuid, $2, k.id, $4, now() FROM core.data_kind k WHERE k.name = $3",
        )
        .bind(NIL)
        .bind(sat)
        .bind(kind)
        .bind(direction)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn approve_with(
        &self,
        sat: uuid::Uuid,
        kind: &str,
        direction: &str,
        password: &str,
    ) -> (StatusCode, String) {
        self.web(
            Method::POST,
            &format!("/satellites/{sat}/approvals"),
            Some(json!({"kind": kind, "direction": direction, "password": password})),
        )
        .await
    }

    async fn approve(&self, sat: uuid::Uuid, kind: &str, direction: &str) -> (StatusCode, String) {
        self.approve_with(sat, kind, direction, &self.password.clone())
            .await
    }

    async fn revoke(&self, sat: uuid::Uuid, kind: &str, direction: &str) -> (StatusCode, String) {
        self.web(
            Method::DELETE,
            &format!("/satellites/{sat}/approvals/{kind}/{direction}"),
            None,
        )
        .await
    }

    async fn dismiss(&self, sat: uuid::Uuid, kind: &str, direction: &str) -> (StatusCode, String) {
        self.web(
            Method::POST,
            &format!("/satellites/{sat}/declarations/{kind}/{direction}/dismiss"),
            None,
        )
        .await
    }

    async fn list(&self) -> Value {
        let (status, body) = self.web(Method::GET, "/satellites", None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_str(&body).unwrap()
    }

    /// 衛星の一覧の、ある衛星のある種類・向きの状態。
    async fn state(&self, identifier_or_id: &str, kind: &str, direction: &str) -> Option<String> {
        let list = self.list().await;
        let sat = list["satellites"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["identifier"] == identifier_or_id || s["id"] == identifier_or_id)
            .unwrap();
        sat["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["kind"] == kind && k["direction"] == direction)
            .map(|k| k["state"].as_str().unwrap().to_owned())
    }

    async fn state_of(&self, sat: uuid::Uuid, kind: &str, direction: &str) -> Option<String> {
        self.state(&sat.to_string(), kind, direction).await
    }

    async fn live_approvals(&self, sat: uuid::Uuid) -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM core.satellite_approval WHERE satellite_id = $1 AND revoked_at IS NULL",
        )
        .bind(sat)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn rows(&self, route: &str) -> Vec<(String, i16)> {
        sqlx::query_as("SELECT outcome, status FROM core.access_log WHERE route = $1 ORDER BY at")
            .bind(route)
            .fetch_all(&self.pool)
            .await
            .unwrap()
    }

    async fn builtin(&self, identifier: &str) -> uuid::Uuid {
        sqlx::query_scalar("SELECT id FROM core.satellite WHERE identifier = $1")
            .bind(identifier)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn failed_login(&self) {
        let (status, _) = self
            .send(
                Method::POST,
                "/session",
                (None, None),
                Some("application/json"),
                Some(json!({"password": "wrong-login-0123"}).to_string()),
            )
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
}

fn error_of(body: &str) -> String {
    serde_json::from_str::<Value>(body).unwrap()["error"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn approved_kinds(list: &Value, identifier: &str) -> Vec<String> {
    let sat = list["satellites"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["identifier"] == identifier)
        .unwrap();
    let mut kinds: Vec<String> = sat["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|k| k["state"] == "approved" && k["direction"] == "read")
        .map(|k| k["kind"].as_str().unwrap().to_owned())
        .collect();
    kinds.sort();
    kinds
}

fn sorted(names: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = names.iter().map(|s| (*s).to_owned()).collect();
    v.sort();
    v
}

const EXTERNAL_FIRST: [&str; 8] = [
    "location",
    "stay",
    "place",
    "app-usage",
    "window",
    "browser-history",
    "health",
    "operation",
];
const LOCAL_FIRST: [&str; 15] = [
    "location",
    "stay",
    "place",
    "app-usage",
    "window",
    "browser-history",
    "health",
    "search-watch",
    "operation",
    "photo",
    "video",
    "photo-location",
    "screenshot",
    "subjective",
    "attribute",
];

// Scenario: 移行の後、2 つの AI の承認は最初の表のとおり
#[tokio::test]
async fn st38_approve_initial_table_after_migration() {
    let c = Ctx::new().await;
    let list = c.list().await;
    assert_eq!(approved_kinds(&list, EXTERNAL), sorted(&EXTERNAL_FIRST));
    assert_eq!(approved_kinds(&list, LOCAL), sorted(&LOCAL_FIRST));
    // 最初の 2 つの AI は、unclassified を除く 16 種類の読むを並べる（D8）
    for identifier in [EXTERNAL, LOCAL] {
        let sat = list["satellites"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["identifier"] == identifier)
            .unwrap();
        assert_eq!(sat["kinds"].as_array().unwrap().len(), 16);
        assert!(sat["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .all(|k| k["direction"] == "read" && k["kind"] != "unclassified"));
        assert_eq!(sat["declared"], false);
    }
    assert_eq!(
        c.state(EXTERNAL, "search-watch", "read").await.as_deref(),
        Some("not_approved")
    );
    let writes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.satellite_approval a JOIN core.satellite s ON s.id = a.satellite_id
          WHERE s.builtin AND a.direction = 'write'",
    )
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(writes, 0);
}

// Scenario: 取り消した最初の承認は、移行を当て直しても戻らない
#[tokio::test]
async fn st38_approve_revoked_first_approval_stays_revoked_after_reapplying() {
    let c = Ctx::new().await;
    let external = c.builtin(EXTERNAL).await;
    assert_eq!(
        c.revoke(external, "location", "read").await.0,
        StatusCode::OK
    );
    for (label, sql) in crate::MIGRATIONS {
        sqlx::raw_sql(sql)
            .execute(&c.pool)
            .await
            .unwrap_or_else(|e| panic!("{label}: {e}"));
    }
    assert_eq!(
        c.state(EXTERNAL, "location", "read").await.as_deref(),
        Some("not_approved")
    );
    let mut rest: Vec<&str> = EXTERNAL_FIRST.to_vec();
    rest.retain(|k| *k != "location");
    assert_eq!(approved_kinds(&c.list().await, EXTERNAL), sorted(&rest));
}

// Scenario: 移行の後、衛星の承認待ちの件数は 0
#[tokio::test]
async fn st38_approve_no_pending_after_migration() {
    let c = Ctx::new().await;
    let list = c.list().await;
    assert_eq!(list["pending_total"], 0);
    assert_eq!(
        c.state(EXTERNAL, "search-watch", "read").await.as_deref(),
        Some("not_approved")
    );
    assert_eq!(
        c.state(EXTERNAL, "person", "read").await.as_deref(),
        Some("not_approved")
    );
}

// Scenario: 外部 AI の承認を取り消すと、承認していない状態になり、承認待ちは増えない
#[tokio::test]
async fn st38_approve_revoking_an_ai_approval_is_not_approved_and_not_pending() {
    let c = Ctx::new().await;
    let external = c.builtin(EXTERNAL).await;
    let (status, _) = c.revoke(external, "location", "read").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        c.state(EXTERNAL, "location", "read").await.as_deref(),
        Some("not_approved")
    );
    assert_eq!(c.list().await["pending_total"], 0);
}

// Scenario: 外部 AI に検索・視聴の履歴を後から承認できる
#[tokio::test]
async fn st38_approve_search_watch_can_be_approved_for_the_external_ai_later() {
    let c = Ctx::new().await;
    let external = c.builtin(EXTERNAL).await;
    let (status, body) = c.approve(external, "search-watch", "read").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        c.state(EXTERNAL, "search-watch", "read").await.as_deref(),
        Some("approved")
    );
}

// Scenario: パスワードを入れ直すと、宣言された種類を承認できる
#[tokio::test]
async fn st38_approve_declared_kind_is_approved_with_the_password() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    assert_eq!(
        c.state_of(sat, "location", "read").await.as_deref(),
        Some("pending")
    );
    let (status, body) = c.approve(sat, "location", "read").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        c.state_of(sat, "location", "read").await.as_deref(),
        Some("approved")
    );
    assert_eq!(c.list().await["pending_total"], 0);
}

// Scenario: パスワードが違えば承認されない
#[tokio::test]
async fn st38_approve_wrong_password_approves_nothing() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    let (status, body) = c
        .approve_with(sat, "location", "read", "wrong-password-0123")
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(error_of(&body), "wrong_password");
    assert_eq!(c.live_approvals(sat).await, 0);
    assert_eq!(
        c.state_of(sat, "location", "read").await.as_deref(),
        Some("pending")
    );
    // ログインは保たれる（一覧が読めた）
}

// Scenario: 失敗が回数の制限を超えると、正しいパスワードでも承認できない
#[tokio::test]
async fn st38_approve_throttled_failures_block_the_right_password() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    c.failed_login().await;
    // 制限は 10 回。ログインの口で 1 回済んだので、承認の口で 9 回
    for _ in 0..9 {
        let (status, _) = c
            .approve_with(sat, "location", "read", "wrong-password-0123")
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (status, _) = c.approve(sat, "location", "read").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(c.live_approvals(sat).await, 0);
}

// Scenario: 宣言していない種類と未分類は承認できない
#[tokio::test]
async fn st38_approve_undeclared_and_unclassified_are_refused() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    for (kind, direction, error) in [
        ("app-usage", "read", "not_declared"),
        ("location", "write", "not_declared"),
        ("unclassified", "read", "unclassified"),
    ] {
        let (status, body) = c.approve(sat, kind, direction).await;
        assert_eq!(status, StatusCode::CONFLICT, "{kind} {direction}");
        assert_eq!(error_of(&body), error);
    }
    assert_eq!(c.live_approvals(sat).await, 0);
}

// Scenario: 書く種類もパスワードを入れ直して承認する
#[tokio::test]
async fn st38_approve_write_kind_needs_the_password_too() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("睡眠").await;
    c.declare(sat, "health", "write").await;
    let (status, body) = c
        .web(
            Method::POST,
            &format!("/satellites/{sat}/approvals"),
            Some(json!({"kind": "health", "direction": "write"})),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(error_of(&body), "wrong_password");
    let (status, _) = c.approve(sat, "health", "write").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        c.state_of(sat, "health", "write").await.as_deref(),
        Some("approved")
    );
}

// Scenario: 取り消しにパスワードは要らない
#[tokio::test]
async fn st38_approve_revoking_needs_no_password() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    c.grant(sat, "location", "read").await;
    let (status, body) = c.revoke(sat, "location", "read").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(c.live_approvals(sat).await, 0);
    assert_ne!(
        c.state_of(sat, "location", "read").await.as_deref(),
        Some("approved")
    );
}

// Scenario: API の合言葉と衛星の資格情報では承認できない
#[tokio::test]
async fn st38_approve_api_token_and_satellite_credential_are_refused() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    let identifier: String =
        sqlx::query_scalar("SELECT identifier FROM core.satellite WHERE id = $1")
            .bind(sat)
            .fetch_one(&c.pool)
            .await
            .unwrap();
    let (_, value) = seed_credential(&c.pool, sat, &identifier, chrono::Utc::now()).await;
    let body = json!({"kind": "location", "direction": "read", "password": c.password}).to_string();
    for bearer in [TOKEN, value.as_str()] {
        let (status, _) = c
            .send(
                Method::POST,
                &format!("/satellites/{sat}/approvals"),
                (None, Some(bearer)),
                Some("application/json"),
                Some(body.clone()),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    assert_eq!(c.live_approvals(sat).await, 0);
}

// Scenario: ログインの印の無い求めと、JSON でない本文は承認の口を通らない
#[tokio::test]
async fn st38_approve_needs_login_and_a_json_body() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    let body = json!({"kind": "location", "direction": "read", "password": c.password}).to_string();
    let uri = format!("/satellites/{sat}/approvals");
    let (first, _) = c
        .send(
            Method::POST,
            &uri,
            (None, None),
            Some("application/json"),
            Some(body.clone()),
        )
        .await;
    let (second, _) = c
        .send(
            Method::POST,
            &uri,
            (Some(&c.cookie), None),
            Some("text/plain"),
            Some(body),
        )
        .await;
    assert_eq!(first, StatusCode::UNAUTHORIZED);
    assert_eq!(second, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(c.live_approvals(sat).await, 0);
}

// Scenario: 外した衛星には承認できない
#[tokio::test]
async fn st38_approve_removed_satellite_cannot_be_approved() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    let (status, _) = c
        .web(Method::DELETE, &format!("/satellites/{sat}"), None)
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, body) = c.approve(sat, "location", "read").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error_of(&body), "removed");
    assert_eq!(c.live_approvals(sat).await, 0);
}

// Scenario: 見送った種類と取り消した種類も、後から承認できる
#[tokio::test]
async fn st38_approve_dismissed_and_revoked_kinds_can_be_approved_later() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "stay", "read").await;
    c.declare(sat, "location", "read").await;
    c.grant(sat, "location", "read").await;
    assert_eq!(c.dismiss(sat, "stay", "read").await.0, StatusCode::OK);
    assert_eq!(c.revoke(sat, "location", "read").await.0, StatusCode::OK);
    assert_eq!(
        c.state_of(sat, "stay", "read").await.as_deref(),
        Some("dismissed")
    );
    // 取り消した種類は見送りと同じに扱う（D18）。承認待ちに戻さない
    assert_eq!(
        c.state_of(sat, "location", "read").await.as_deref(),
        Some("dismissed")
    );
    assert_eq!(c.approve(sat, "stay", "read").await.0, StatusCode::OK);
    assert_eq!(c.approve(sat, "location", "read").await.0, StatusCode::OK);
    assert_eq!(
        c.state_of(sat, "stay", "read").await.as_deref(),
        Some("approved")
    );
    assert_eq!(
        c.state_of(sat, "location", "read").await.as_deref(),
        Some("approved")
    );
}

// Scenario: 発行の口で回数の制限まで失敗すると、承認の口と選び直しの口も断る
#[tokio::test]
async fn st38_approve_failures_at_the_issue_route_throttle_approval_and_reassign() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    insert_maps(&c.pool).await;
    for _ in 0..10 {
        let (status, _) = c
            .web(
                Method::POST,
                &format!("/satellites/{sat}/credentials"),
                Some(json!({"label": "携帯", "password": "wrong-password-0123"})),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (approve, _) = c.approve(sat, "location", "read").await;
    let (reassign, _) = c
        .web(
            Method::PUT,
            &format!("/sources/{MAPS}/kind"),
            Some(json!({"kind": "location", "password": c.password})),
        )
        .await;
    assert_eq!(approve, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(reassign, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(c.live_approvals(sat).await, 0);
    assert_eq!(kind_of_maps(&c.pool).await, "unclassified");
}

async fn insert_maps(pool: &sqlx::PgPool) {
    sqlx::query(
        "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
         VALUES ($1, 'マップ', 86400, 'none')",
    )
    .bind(MAPS)
    .execute(pool)
    .await
    .unwrap();
}

async fn kind_of_maps(pool: &sqlx::PgPool) -> String {
    sqlx::query_scalar(
        "SELECT k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id
          WHERE s.logical_source = $1",
    )
    .bind(MAPS)
    .fetch_one(pool)
    .await
    .unwrap()
}

// Scenario: 承認の求めは読み出しの記録に残り、パスワードは残らない
#[tokio::test]
async fn st38_approve_requests_are_logged_without_the_password() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    let wrong = format!("wrong-{}", uuid::Uuid::new_v4());
    let before = c.rows("satellite-approval").await.len();
    let captured = CapturedLog::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(captured.clone())
        .with_ansi(false)
        .without_time()
        .finish();
    let guard = tracing::subscriber::set_default(subscriber);
    let (ok, _) = c.approve(sat, "location", "read").await;
    let (bad, _) = c.approve_with(sat, "location", "read", &wrong).await;
    drop(guard);
    assert_eq!((ok, bad), (StatusCode::OK, StatusCode::FORBIDDEN));
    assert_eq!(
        c.rows("satellite-approval").await[before..],
        [("ok".to_owned(), 200), ("forbidden".to_owned(), 403)]
    );
    let dump: String =
        sqlx::query_scalar("SELECT coalesce(string_agg(a::text, ' '), '') FROM core.access_log a")
            .fetch_one(&c.pool)
            .await
            .unwrap();
    let log = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let headers = seen_headers();
    assert!(!headers.is_empty());
    for secret in [&c.password, &wrong] {
        assert!(!dump.contains(secret.as_str()));
        assert!(!log.contains(secret.as_str()));
        assert!(!headers.contains(secret.as_str()));
    }
}

// Scenario: 取り消しと見送るの求めも読み出しの記録に残る
#[tokio::test]
async fn st38_approve_revoke_and_dismiss_are_logged() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    c.grant(sat, "location", "read").await;
    c.declare(sat, "stay", "read").await;
    let before = c.rows("satellite-approval").await.len();
    assert_eq!(c.revoke(sat, "location", "read").await.0, StatusCode::OK);
    assert_eq!(c.dismiss(sat, "stay", "read").await.0, StatusCode::OK);
    assert_eq!(
        c.rows("satellite-approval").await[before..],
        [("ok".to_owned(), 200), ("ok".to_owned(), 200)]
    );
}

// Scenario: 承認・発行・選び直しの求めの行の結果は、返した状態のとおりに残る
#[tokio::test]
async fn st38_approve_log_rows_carry_the_returned_status() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    insert_maps(&c.pool).await;
    let wrong = "wrong-password-0123";
    let routes = [
        "satellite-approval",
        "satellite-credential-issue",
        "source-kind",
    ];
    let before: Vec<usize> = {
        let mut v = Vec::new();
        for r in routes {
            v.push(c.rows(r).await.len());
        }
        v
    };
    let approve_uri = format!("/satellites/{sat}/approvals");
    let issue_uri = format!("/satellites/{sat}/credentials");
    let kind_uri = format!("/sources/{MAPS}/kind");
    type Body = fn(&str) -> Value;
    let calls: [(Method, String, Body); 3] = [
        (
            Method::POST,
            approve_uri,
            |p| json!({"kind": "location", "direction": "read", "password": p}),
        ),
        (
            Method::POST,
            issue_uri,
            |p| json!({"label": "携帯", "password": p}),
        ),
        (
            Method::PUT,
            kind_uri,
            |p| json!({"kind": "location", "password": p}),
        ),
    ];
    for (method, uri, body) in &calls {
        let (ok, _) = c.web(method.clone(), uri, Some(body(&c.password))).await;
        assert!(ok.is_success(), "{uri}");
        let (bad, _) = c.web(method.clone(), uri, Some(body(wrong))).await;
        assert_eq!(bad, StatusCode::FORBIDDEN);
        let (anon, _) = c
            .send(
                method.clone(),
                uri,
                (None, None),
                Some("application/json"),
                Some(body(&c.password).to_string()),
            )
            .await;
        assert_eq!(anon, StatusCode::UNAUTHORIZED);
    }
    for (i, route) in routes.iter().enumerate() {
        let ok_status = if *route == "satellite-credential-issue" {
            201
        } else {
            200
        };
        assert_eq!(
            c.rows(route).await[before[i]..],
            [
                ("ok".to_owned(), ok_status),
                ("forbidden".to_owned(), 403),
                ("unauthorized".to_owned(), 401)
            ],
            "{route}"
        );
    }
}

#[tokio::test]
async fn st38_approve_dismiss_refuses_what_has_no_declaration() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    let external = c.builtin(EXTERNAL).await;
    let (status, body) = c.dismiss(external, "location", "read").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error_of(&body), "builtin_satellite");
    let (status, body) = c.dismiss(sat, "stay", "read").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error_of(&body), "not_declared");
    let (status, body) = c.dismiss(sat, "nonsense", "read").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error_of(&body), "unknown_kind");
    let (status, _) = c.dismiss(uuid::Uuid::new_v4(), "stay", "read").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, body) = c.dismiss(sat, "location", "sideways").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error_of(&body), "invalid_body");
}

/// 画面のログイン付きで JSON を送り、状態だけを返す（`tokio::spawn` に渡せるよう、借りを持たない）。
pub(crate) async fn post_json_status(
    app: App,
    cookie: String,
    method: Method,
    uri: String,
    body: Value,
) -> StatusCode {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(
            header::COOKIE,
            format!("{}={cookie}", crate::web_session::COOKIE_NAME),
        )
        .body(Body::from(body.to_string()))
        .unwrap();
    crate::router(app).oneshot(req).await.unwrap().status()
}

/// パスワードを照合した求めを、書き込みの手前の行の錠（`lock_sql`）で止め、その間は 1 つずつの印
/// （画面のパスワードの差し替えも取るもの）が取れないことを見る。錠を放した後に求めの状態を返す（review/code.md R13）。
/// 印が照合の直後に放されると、差し替えが照合と commit の間に終わり、古いパスワードの求めが commit される。
pub(crate) async fn held_until_commit(
    pool: &sqlx::PgPool,
    lock_sql: String,
    start: impl FnOnce() -> tokio::task::JoinHandle<StatusCode>,
) -> StatusCode {
    use sqlx::{ConnectOptions as _, Connection as _};
    // 錠と見張りは pool の外の接続で持つ（試験の pool は小さく、求めの側の接続を奪わない）
    let mut locker = pool.connect_options().connect().await.unwrap();
    let mut watcher = pool.connect_options().connect().await.unwrap();
    let mut lock = locker.begin().await.unwrap();
    sqlx::query(&lock_sql).execute(&mut *lock).await.unwrap();
    let request = start();
    // 求めが行の錠を待つまで待つ（照合はその前に済んでいる）。DB は試験ごとの写しなので、待つのはこの求めだけ
    let mut tries = 0;
    loop {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity
              WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(&mut watcher)
        .await
        .unwrap();
        if waiting > 0 {
            break;
        }
        tries += 1;
        assert!(
            tries < 400,
            "求めが行の錠を待たない（照合で断られたか、錠の手前で終わった）"
        );
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let during = tokio::time::timeout(
        std::time::Duration::from_millis(300),
        crate::web_session::hold_login_check_for_test(),
    )
    .await;
    assert!(
        during.is_err(),
        "照合の後、commit の前に印が放された（パスワードの差し替えが割り込める）"
    );
    lock.rollback().await.unwrap();
    let status = request.await.unwrap();
    let after = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        crate::web_session::hold_login_check_for_test(),
    )
    .await;
    assert!(after.is_ok(), "commit の後も印が放されない");
    status
}

/// 承認は、照合から commit まで印を持つ（古いパスワードの承認が、差し替えの後に commit されない。review/code.md R13）。
#[tokio::test]
async fn st38_approve_holds_the_check_permit_until_commit() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    c.declare(sat, "location", "read").await;
    let (app, cookie, password) = (c.app.clone(), c.cookie.clone(), c.password.clone());
    let status = held_until_commit(
        &c.pool,
        format!("SELECT 1 FROM core.satellite WHERE id = '{sat}' FOR UPDATE"),
        move || {
            tokio::spawn(post_json_status(
                app,
                cookie,
                Method::POST,
                format!("/satellites/{sat}/approvals"),
                json!({"kind": "location", "direction": "read", "password": password}),
            ))
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

/// 判定の照会が DB で落ちた（`LookupFailed`）求めも、500 の行を残す。承認の口は読み出しの記録の middleware を
/// 通らないので、前段が書かなければ行が 1 つも残らない（review/code.md R12）。
#[tokio::test]
async fn st38_approve_lookup_failure_leaves_a_row() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    let before = c.rows("satellite-approval").await.len();
    let mut headers = axum::http::HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, "application/json".parse().unwrap());
    let refused = crate::AUTHN
        .scope(
            crate::Authn::LookupFailed,
            crate::approvals::approvals_post(
                axum::extract::State(c.app.clone()),
                headers,
                axum::extract::Path(sat),
                axum::body::Bytes::from(
                    json!({"kind": "location", "direction": "read", "password": c.password})
                        .to_string(),
                ),
            ),
        )
        .await;
    assert_eq!(
        refused.err().map(|(s, _)| s),
        Some(StatusCode::INTERNAL_SERVER_ERROR)
    );
    assert_eq!(
        c.rows("satellite-approval").await[before..],
        [("forbidden".to_owned(), 500)]
    );
}

async fn credential_count(pool: &sqlx::PgPool, sat: uuid::Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM core.satellite_credential WHERE satellite_id = $1")
        .bind(sat)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// 発行の口と選び直しの口も、API の合言葉と衛星の資格情報を 403 で断る（review/code.md R22 (a)）。
#[tokio::test]
async fn st38_issue_and_reassign_refuse_api_token_and_satellite_credential() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    insert_maps(&c.pool).await;
    let identifier: String =
        sqlx::query_scalar("SELECT identifier FROM core.satellite WHERE id = $1")
            .bind(sat)
            .fetch_one(&c.pool)
            .await
            .unwrap();
    let (_, value) = seed_credential(&c.pool, sat, &identifier, chrono::Utc::now()).await;
    let issue = json!({"label": "携帯", "password": c.password}).to_string();
    let reassign = json!({"kind": "location", "password": c.password}).to_string();
    for bearer in [TOKEN, value.as_str()] {
        let (status, _) = c
            .send(
                Method::POST,
                &format!("/satellites/{sat}/credentials"),
                (None, Some(bearer)),
                Some("application/json"),
                Some(issue.clone()),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "発行の口");
        let (status, _) = c
            .send(
                Method::PUT,
                &format!("/sources/{MAPS}/kind"),
                (None, Some(bearer)),
                Some("application/json"),
                Some(reassign.clone()),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "選び直しの口");
    }
    // 種まきした 1 本のほかに発行されておらず、種類も変わらない
    assert_eq!(credential_count(&c.pool, sat).await, 1);
    assert_eq!(kind_of_maps(&c.pool).await, "unclassified");
}

/// 発行の口の形の合わない本文は（パスワードの照合の後で）、ほかの口と同じ `invalid_body` で断る（review/code.md R21 (a)）。
#[tokio::test]
async fn st38_issue_malformed_body_is_invalid_body() {
    let c = Ctx::new().await;
    let sat = c.add_satellite("旅行メモ").await;
    let (status, body) = c
        .send(
            Method::POST,
            &format!("/satellites/{sat}/credentials"),
            (Some(&c.cookie), None),
            Some("application/json"),
            Some(json!({"label": 1, "password": c.password}).to_string()),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error_of(&body), "invalid_body");
    assert_eq!(credential_count(&c.pool, sat).await, 0);
}

/// 選び直しの口の形の合わない本文は、回数の制限とパスワードの照合の後で断る（spec の断る順。review/code.md R21 (c)）。
#[tokio::test]
async fn st38_reassign_malformed_body_is_refused_after_throttle_and_password() {
    let c = Ctx::new().await;
    insert_maps(&c.pool).await;
    let uri = format!("/sources/{MAPS}/kind");
    let malformed = |password: &str| json!({"kind": 1, "password": password});
    // 正しいパスワードなら 400 `invalid_body`
    let (status, body) = c.web(Method::PUT, &uri, Some(malformed(&c.password))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error_of(&body), "invalid_body");
    // 違うパスワードなら 403 `wrong_password`（本文の形より先）
    let (status, body) = c
        .web(Method::PUT, &uri, Some(malformed("wrong-password-0123")))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(error_of(&body), "wrong_password");
    // 制限に届いたら、正しいパスワードの壊れた本文も 429（本文の形より先）
    for _ in 0..9 {
        c.web(Method::PUT, &uri, Some(malformed("wrong-password-0123")))
            .await;
    }
    let (status, _) = c.web(Method::PUT, &uri, Some(malformed(&c.password))).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(kind_of_maps(&c.pool).await, "unclassified");
}
