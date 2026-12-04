// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 宣言の増減と承認待ち・衛星を外すと取り消す・行の持ち方（ST38 / design D4・D18・D21）。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt as _;

use crate::satellite_authn_tests::{body_string, login, random_password, seed_credential};
use crate::{testdb, App};

const TOKEN: &str = "test-token-0123456789abcdef";

fn at(rfc3339: &str) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(rfc3339)
        .unwrap()
        .with_timezone(&chrono::Utc)
}

struct Ctx {
    _db: testdb::TestDb,
    pool: sqlx::PgPool,
    app: App,
    cookie: String,
    password: String,
    satellite: uuid::Uuid,
    identifier: String,
    credential: String,
}

impl Ctx {
    async fn new() -> Self {
        let db = testdb::isolated().await;
        let pool = db.pool().await;
        let password = random_password();
        let app = App::for_test(pool.clone(), TOKEN)
            .with_web_login(&password, 0)
            .at(at("2026-12-02T12:00:00Z"));
        let cookie = login(&app, &password).await;
        let mut c = Self {
            _db: db,
            pool,
            app,
            cookie,
            password,
            satellite: uuid::Uuid::nil(),
            identifier: "dev.example.trip".to_owned(),
            credential: String::new(),
        };
        c.register().await;
        c
    }

    /// 画面のログインで「旅行メモ」を登録し、資格情報を 1 つ置く（外した後の登録し直しにも使う）。
    async fn register(&mut self) {
        let (status, body) = self
            .web(
                Method::POST,
                "/satellites",
                Some(json!({"identifier": self.identifier, "name": "旅行メモ"})),
            )
            .await;
        assert!(
            status == StatusCode::CREATED || status == StatusCode::OK,
            "{body}"
        );
        let v: Value = serde_json::from_str(&body).unwrap();
        self.satellite = v["id"].as_str().unwrap().parse().unwrap();
        let (_, value) =
            seed_credential(&self.pool, self.satellite, &self.identifier, self.app.now()).await;
        self.credential = value;
    }

    /// 時計を進める・戻す。
    fn set_time(&mut self, t: &str) {
        self.app = self.app.clone().at(at(t));
    }

    async fn send(
        &self,
        method: Method,
        uri: &str,
        cookie: Option<&str>,
        bearer: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, String) {
        let mut b = Request::builder().method(method).uri(uri);
        if let Some(c) = cookie {
            b = b.header(
                header::COOKIE,
                format!("{}={c}", crate::web_session::COOKIE_NAME),
            );
        }
        if let Some(t) = bearer {
            b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let req = match body {
            Some(v) => b
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => b.body(Body::empty()).unwrap(),
        };
        let res = crate::router(self.app.clone()).oneshot(req).await.unwrap();
        (res.status(), body_string(res).await)
    }

    async fn web(&self, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, String) {
        self.send(method, uri, Some(&self.cookie), None, body).await
    }

    /// 衛星が自分の資格情報で、読む種類と書く種類（`collected`）を宣言し直す。
    async fn declare(&self, read: &[&str]) {
        let (status, body) = self
            .send(
                Method::PUT,
                "/satellite/v1/declaration",
                None,
                Some(&self.credential),
                Some(json!({"read": read})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    async fn approve(&self, kind: &str) {
        let (status, body) = self
            .web(
                Method::POST,
                &format!("/satellites/{}/approvals", self.satellite),
                Some(json!({"kind": kind, "direction": "read", "password": self.password})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
    }

    async fn revoke(&self, kind: &str) {
        let (status, body) = self
            .web(
                Method::DELETE,
                &format!("/satellites/{}/approvals/{kind}/read", self.satellite),
                None,
            )
            .await;
        assert!(status.is_success(), "{status} {body}");
    }

    async fn dismiss(&self, kind: &str) {
        let (status, body) = self
            .web(
                Method::POST,
                &format!(
                    "/satellites/{}/declarations/{kind}/read/dismiss",
                    self.satellite
                ),
                None,
            )
            .await;
        assert!(status.is_success(), "{status} {body}");
    }

    async fn list(&self) -> Value {
        let (status, body) = self.web(Method::GET, "/satellites", None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_str(&body).unwrap()
    }

    /// 衛星の一覧の、「旅行メモ」の読む種類の状態。宣言に無ければ `None`。
    async fn state(&self, kind: &str) -> Option<String> {
        let list = self.list().await;
        list["satellites"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == self.satellite.to_string())
            .unwrap()["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["kind"] == kind && k["direction"] == "read")
            .map(|k| k["state"].as_str().unwrap().to_owned())
    }

    async fn pending_total(&self) -> i64 {
        self.list().await["pending_total"].as_i64().unwrap()
    }
}

// Scenario: 宣言を増やすと、増えた種類だけが承認待ちになる
#[tokio::test]
async fn st38_pending_only_added_kinds_become_pending() {
    let c = Ctx::new().await;
    c.declare(&["location"]).await;
    c.approve("location").await;
    c.declare(&["location", "stay"]).await;
    assert_eq!(c.state("location").await.as_deref(), Some("approved"));
    assert_eq!(c.state("stay").await.as_deref(), Some("pending"));
    assert_eq!(c.pending_total().await, 1);
}

// Scenario: 宣言から外した種類の承認は取り消され、もう一度宣言すると承認待ちから
#[tokio::test]
async fn st38_pending_undeclared_kind_loses_approval_and_restarts_pending() {
    let c = Ctx::new().await;
    c.declare(&["location", "stay"]).await;
    c.approve("location").await;
    c.approve("stay").await;
    c.declare(&["location"]).await;
    assert_eq!(c.state("stay").await, None);
    assert_eq!(c.state("location").await.as_deref(), Some("approved"));
    c.declare(&["location", "stay"]).await;
    assert_eq!(c.state("stay").await.as_deref(), Some("pending"));
    assert_eq!(c.state("location").await.as_deref(), Some("approved"));
}

// Scenario: 見送った種類は承認待ちから外れる
#[tokio::test]
async fn st38_pending_dismissed_kind_leaves_pending() {
    let c = Ctx::new().await;
    c.declare(&["stay"]).await;
    assert_eq!(c.state("stay").await.as_deref(), Some("pending"));
    c.dismiss("stay").await;
    c.declare(&["stay"]).await;
    assert_eq!(c.state("stay").await.as_deref(), Some("dismissed"));
    assert_eq!(c.pending_total().await, 0);
}

// Scenario: 取り消した種類は承認待ちに戻らない
#[tokio::test]
async fn st38_pending_revoked_kind_does_not_return_to_pending() {
    let c = Ctx::new().await;
    c.declare(&["location"]).await;
    c.approve("location").await;
    let before = c.pending_total().await;
    c.revoke("location").await;
    c.declare(&["location"]).await;
    assert_eq!(c.state("location").await.as_deref(), Some("dismissed"));
    assert_eq!(c.pending_total().await, before);
}

// Scenario: 見送った種類は、宣言から外されてもう一度宣言されると承認待ちに戻る
#[tokio::test]
async fn st38_pending_dismissed_kind_returns_after_undeclare_and_redeclare() {
    let c = Ctx::new().await;
    c.declare(&["location", "stay"]).await;
    c.dismiss("stay").await;
    c.declare(&["location"]).await;
    c.declare(&["location", "stay"]).await;
    assert_eq!(c.state("stay").await.as_deref(), Some("pending"));
    assert_eq!(c.pending_total().await, 2);
}

// Scenario: 衛星を外すと承認が取り消され、登録し直すと何も承認していない
#[tokio::test]
async fn st38_pending_removing_satellite_revokes_and_reregistering_is_clean() {
    let mut c = Ctx::new().await;
    c.declare(&["location"]).await;
    c.approve("location").await;
    let (status, body) = c
        .web(
            Method::DELETE,
            &format!("/satellites/{}", c.satellite),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    let reasons: Vec<(Option<String>,)> = sqlx::query_as(
        "SELECT revoked_reason FROM core.satellite_approval WHERE satellite_id = $1",
    )
    .bind(c.satellite)
    .fetch_all(&c.pool)
    .await
    .unwrap();
    assert_eq!(reasons, vec![(Some("removed".to_owned()),)]);
    let withdrawn: Vec<(Option<String>,)> = sqlx::query_as(
        "SELECT withdrawn_reason FROM core.satellite_declaration WHERE satellite_id = $1",
    )
    .bind(c.satellite)
    .fetch_all(&c.pool)
    .await
    .unwrap();
    assert_eq!(withdrawn, vec![(Some("removed".to_owned()),)]);

    c.register().await;
    assert_eq!(c.state("location").await, None);
    assert_eq!(c.pending_total().await, 0);
    let live: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM core.satellite_approval WHERE satellite_id = $1 AND revoked_at IS NULL)
              + (SELECT count(*) FROM core.satellite_declaration WHERE satellite_id = $1 AND withdrawn_at IS NULL)",
    )
    .bind(c.satellite)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(live, 0);
}

// Scenario: 時計が戻った後の取り消しも効く
#[tokio::test]
async fn st38_pending_revoke_works_after_clock_goes_back() {
    let mut c = Ctx::new().await;
    c.declare(&["location"]).await;
    c.approve("location").await;
    c.set_time("2026-12-02T11:00:00Z");
    c.revoke("location").await;
    assert_ne!(c.state("location").await.as_deref(), Some("approved"));
    // 取り消しの時刻が承認の時刻より前の行になっていて、それでも取り消しとして効いている（review/code.md R22 (c)）
    let (granted, revoked): (
        chrono::DateTime<chrono::Utc>,
        Option<chrono::DateTime<chrono::Utc>>,
    ) = sqlx::query_as(
        "SELECT a.granted_at, a.revoked_at FROM core.satellite_approval a
           JOIN core.data_kind k ON k.id = a.kind_id
          WHERE a.satellite_id = $1 AND k.name = 'location' AND a.direction = 'read'",
    )
    .bind(c.satellite)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(granted, at("2026-12-02T12:00:00Z"));
    assert_eq!(revoked, Some(at("2026-12-02T11:00:00Z")));
}

// Scenario: 種類の表示名を変えても、宣言と承認は同じ種類を指したまま
#[tokio::test]
async fn st38_pending_renaming_display_name_keeps_declaration_and_approval() {
    let c = Ctx::new().await;
    c.declare(&["health"]).await;
    c.approve("health").await;
    sqlx::query("UPDATE core.data_kind SET display_name = '健康データ' WHERE name = 'health'")
        .execute(&c.pool)
        .await
        .unwrap();
    assert_eq!(c.state("health").await.as_deref(), Some("approved"));
    let (status, body) = c.web(Method::GET, "/kinds", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let v: Value = serde_json::from_str(&body).unwrap();
    let health = v["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["name"] == "health")
        .unwrap();
    assert_eq!(health["display_name"], "健康データ");
}

// Scenario: 取り消しと見送るは行に時刻と理由を付けるだけで、行は利用者識別子を持つ
#[tokio::test]
async fn st38_pending_revoke_and_dismiss_only_stamp_rows() {
    let c = Ctx::new().await;
    c.declare(&["location", "stay"]).await;
    c.approve("location").await;
    let counts = |c: &Ctx| {
        let pool = c.pool.clone();
        async move {
            sqlx::query_as::<_, (i64, i64)>(
                "SELECT (SELECT count(*) FROM core.satellite_declaration),
                        (SELECT count(*) FROM core.satellite_approval)",
            )
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let before = counts(&c).await;
    c.revoke("location").await;
    c.dismiss("stay").await;
    assert_eq!(counts(&c).await, before);

    let revoked: (bool, Option<String>, bool) = sqlx::query_as(
        "SELECT revoked_at IS NOT NULL, revoked_reason, a.user_id IS NOT NULL
           FROM core.satellite_approval a JOIN core.data_kind k ON k.id = a.kind_id
          WHERE a.satellite_id = $1 AND k.name = 'location'",
    )
    .bind(c.satellite)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(revoked, (true, Some("person".to_owned()), true));
    let dismissed: (bool, bool) = sqlx::query_as(
        "SELECT dismissed_at IS NOT NULL, d.user_id IS NOT NULL
           FROM core.satellite_declaration d JOIN core.data_kind k ON k.id = d.kind_id
          WHERE d.satellite_id = $1 AND k.name = 'stay'",
    )
    .bind(c.satellite)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(dismissed, (true, true));
    let none_without_user: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM core.satellite_declaration WHERE user_id IS NULL)
              + (SELECT count(*) FROM core.satellite_approval WHERE user_id IS NULL)
              + (SELECT count(*) FROM core.data_kind WHERE user_id IS NULL)
              + (SELECT count(*) FROM core.kind_field WHERE user_id IS NULL)",
    )
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(none_without_user, 0);
}
