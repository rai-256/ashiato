// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星の宣言の口 `PUT/GET /satellite/v1/declaration`（ST38 / design D4・D7・D8・D15）。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt as _;

use crate::satellite_authn_tests::{body_string, login, random_password, seed_credential};
use crate::{testdb, App};

const TOKEN: &str = "test-token-0123456789abcdef";
const NIL: &str = "00000000-0000-0000-0000-000000000000";

fn now() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

/// 試験ごとに隔離した database に、衛星 1 つ（資格情報つき）を置いたもの。
struct Ctx {
    _db: testdb::TestDb,
    pool: sqlx::PgPool,
    app: App,
    password: String,
    satellite: uuid::Uuid,
    credential: String,
}

impl Ctx {
    async fn new(name: &str) -> Self {
        let db = testdb::isolated().await;
        let pool = db.pool().await;
        let password = random_password();
        let app = App::for_test(pool.clone(), TOKEN)
            .with_web_login(&password, 0)
            .at(now());
        let (satellite, credential) = Self::add(&pool, name).await;
        Self {
            _db: db,
            pool,
            app,
            password,
            satellite,
            credential,
        }
    }

    async fn add(pool: &sqlx::PgPool, name: &str) -> (uuid::Uuid, String) {
        let id = uuid::Uuid::new_v4();
        let identifier = format!("dev.t{}.sat", id.simple());
        sqlx::query(
            "INSERT INTO core.satellite (id, identifier, name, registered_at) VALUES ($1, $2, $3, $4)",
        )
        .bind(id)
        .bind(&identifier)
        .bind(name)
        .bind(now())
        .execute(pool)
        .await
        .unwrap();
        let (_, value) = seed_credential(pool, id, &identifier, now()).await;
        (id, value)
    }

    async fn call(
        &self,
        method: Method,
        bearer: Option<&str>,
        cookie: Option<&str>,
        body: Option<String>,
    ) -> (StatusCode, String) {
        let mut b = Request::builder()
            .method(method)
            .uri("/satellite/v1/declaration");
        if let Some(v) = bearer {
            b = b.header(header::AUTHORIZATION, format!("Bearer {v}"));
        }
        if let Some(c) = cookie {
            b = b.header(
                header::COOKIE,
                format!("{}={c}", crate::web_session::COOKIE_NAME),
            );
        }
        let req = match body {
            Some(text) => b
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(text))
                .unwrap(),
            None => b.body(Body::empty()).unwrap(),
        };
        let res = crate::router(self.app.clone()).oneshot(req).await.unwrap();
        (res.status(), body_string(res).await)
    }

    async fn put_raw(&self, bearer: &str, body: &str) -> (StatusCode, String) {
        self.call(Method::PUT, Some(bearer), None, Some(body.to_owned()))
            .await
    }

    async fn put(&self, body: Value) -> (StatusCode, String) {
        self.put_raw(&self.credential, &body.to_string()).await
    }

    async fn get(&self) -> (StatusCode, String) {
        self.call(Method::GET, Some(&self.credential), None, None)
            .await
    }

    /// 本人が承認した（承認の口は別の Task。ここは行を直に入れる）。
    async fn approve(&self, satellite: uuid::Uuid, kind: &str, direction: &str) {
        sqlx::query(
            "INSERT INTO core.satellite_approval (id, user_id, satellite_id, kind_id, direction, granted_at)
             SELECT gen_random_uuid(), $1::uuid, $2, k.id, $4, now() FROM core.data_kind k WHERE k.name = $3",
        )
        .bind(NIL)
        .bind(satellite)
        .bind(kind)
        .bind(direction)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn dismiss(&self, kind: &str, direction: &str) {
        let done = sqlx::query(
            "UPDATE core.satellite_declaration d SET dismissed_at = now()
               FROM core.data_kind k
              WHERE k.id = d.kind_id AND k.name = $2 AND d.direction = $3
                AND d.satellite_id = $1 AND d.withdrawn_at IS NULL",
        )
        .bind(self.satellite)
        .bind(kind)
        .bind(direction)
        .execute(&self.pool)
        .await
        .unwrap();
        assert_eq!(done.rows_affected(), 1);
    }

    async fn counts(&self) -> (i64, i64) {
        let declarations = sqlx::query_scalar(
            "SELECT count(*) FROM core.satellite_declaration WHERE satellite_id = $1",
        )
        .bind(self.satellite)
        .fetch_one(&self.pool)
        .await
        .unwrap();
        let approvals = sqlx::query_scalar(
            "SELECT count(*) FROM core.satellite_approval WHERE satellite_id = $1",
        )
        .bind(self.satellite)
        .fetch_one(&self.pool)
        .await
        .unwrap();
        (declarations, approvals)
    }

    /// 全衛星の宣言と承認の行を文字列にした写し（変わっていないことを見る）。
    async fn snapshot(&self) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT t FROM (SELECT d::text AS t FROM core.satellite_declaration d
              UNION ALL SELECT a::text FROM core.satellite_approval a) x ORDER BY t",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }
}

fn kinds_of(text: &str) -> Vec<(String, String, String)> {
    let v: Value = serde_json::from_str(text).unwrap();
    assert_eq!(
        v.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["kinds"],
        "応答の頭は kinds だけ: {text}"
    );
    let mut out: Vec<_> = v["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| {
            assert_eq!(k.as_object().unwrap().len(), 3, "{k}");
            (
                k["kind"].as_str().unwrap().to_owned(),
                k["direction"].as_str().unwrap().to_owned(),
                k["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    out.sort();
    out
}

fn t(kind: &str, direction: &str, state: &str) -> (String, String, String) {
    (kind.to_owned(), direction.to_owned(), state.to_owned())
}

fn error_of(text: &str) -> String {
    serde_json::from_str::<Value>(text).unwrap()["error"]
        .as_str()
        .unwrap()
        .to_owned()
}

// Scenario: 宣言を送ると、宣言した種類が承認待ちで返る
#[tokio::test]
async fn st38_declare_put_returns_declared_kinds_pending() {
    let c = Ctx::new("旅行メモ").await;
    let (status, text) = c
        .put(json!({"read": ["location", "stay"], "write": [{"kind": "place", "origin": "authored"}]}))
        .await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert_eq!(
        kinds_of(&text),
        vec![
            t("location", "read", "pending"),
            t("place", "write", "pending"),
            t("stay", "read", "pending"),
        ]
    );
}

// Scenario: 状態を読む口は今の宣言と承認を返す
#[tokio::test]
async fn st38_declare_get_returns_current_declaration_and_approval() {
    let c = Ctx::new("旅行メモ").await;
    let (status, _) = c.put(json!({"read": ["location", "stay"]})).await;
    assert_eq!(status, StatusCode::OK);
    c.approve(c.satellite, "location", "read").await;
    c.dismiss("stay", "read").await;

    let (status, text) = c.get().await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert_eq!(
        kinds_of(&text),
        vec![
            t("location", "read", "approved"),
            t("stay", "read", "dismissed")
        ]
    );
}

// Scenario: 知らない種類・未分類・形の合わない本文は断られ、宣言は変わらない
#[tokio::test]
async fn st38_declare_rejects_bad_bodies_and_keeps_the_declaration() {
    let c = Ctx::new("旅行メモ").await;
    assert_eq!(c.put(json!({"read": ["location"]})).await.0, StatusCode::OK);
    let before = c.snapshot().await;

    let cases = [
        (json!({"read": ["sleep"]}).to_string(), "unknown_kind"),
        (json!({"read": ["unclassified"]}).to_string(), "unknown_kind"),
        (
            json!({"read": ["location"], "write": [{"kind": "health", "origin": "copied"}]})
                .to_string(),
            "invalid_origin",
        ),
        (json!({"read": "location"}).to_string(), "invalid_body"),
        ("[1]".to_owned(), "invalid_body"),
        ("not json".to_owned(), "invalid_body"),
        (json!({"read": [1]}).to_string(), "invalid_body"),
        (json!({"read": [], "extra": 1}).to_string(), "invalid_body"),
        (json!({"read": vec!["location"; 65]}).to_string(), "invalid_body"),
        (json!({"write": [{"kind": "health"}]}).to_string(), "invalid_body"),
        (
            json!({"write": [{"kind": "health", "origin": "collected"}, {"kind": "health", "origin": "authored"}]})
                .to_string(),
            "invalid_body",
        ),
    ];
    for (body, error) in cases {
        let (status, text) = c.put_raw(&c.credential, &body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}: {text}");
        assert_eq!(error_of(&text), error, "{body}");
    }
    assert_eq!(c.snapshot().await, before);
    let (_, text) = c.get().await;
    assert_eq!(kinds_of(&text), vec![t("location", "read", "pending")]);
}

// Scenario: 同じ宣言を何度送っても、宣言と承認の行は増えない
#[tokio::test]
async fn st38_declare_same_declaration_changes_nothing() {
    let c = Ctx::new("旅行メモ").await;
    let body = json!({"read": ["location"]});
    assert_eq!(c.put(body.clone()).await.0, StatusCode::OK);
    c.approve(c.satellite, "location", "read").await;
    let before = (c.counts().await, c.snapshot().await);

    for _ in 0..3 {
        let (status, text) = c.put(body.clone()).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(kinds_of(&text), vec![t("location", "read", "approved")]);
    }
    assert_eq!((c.counts().await, c.snapshot().await), before);
    assert_eq!(before.0, (1, 1));
}

// 本文から外した種類は、宣言を外し、承認を取り消す（見送りの印も宣言ごと消える）。他の衛星は変えない
#[tokio::test]
async fn st38_declare_dropping_a_kind_withdraws_it_and_revokes_its_approval() {
    let c = Ctx::new("旅行メモ").await;
    let (other, _) = Ctx::add(&c.pool, "別の衛星").await;
    assert_eq!(
        c.put(json!({"read": ["location", "stay"]})).await.0,
        StatusCode::OK
    );
    c.approve(c.satellite, "location", "read").await;
    c.approve(other, "location", "read").await;

    let (status, text) = c.put(json!({"read": ["stay"]})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kinds_of(&text), vec![t("stay", "read", "pending")]);

    let rows: Vec<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT d.withdrawn_reason, NULL::text FROM core.satellite_declaration d
           JOIN core.data_kind k ON k.id = d.kind_id
          WHERE d.satellite_id = $1 AND k.name = 'location'",
    )
    .bind(c.satellite)
    .fetch_all(&c.pool)
    .await
    .unwrap();
    assert_eq!(rows, vec![(Some("undeclared".to_owned()), None)]);
    let reason: Option<String> = sqlx::query_scalar(
        "SELECT revoked_reason FROM core.satellite_approval WHERE satellite_id = $1",
    )
    .bind(c.satellite)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(reason.as_deref(), Some("undeclared"));
    let live_other: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.satellite_approval WHERE satellite_id = $1 AND revoked_at IS NULL",
    )
    .bind(other)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(live_other, 1);

    // 宣言し直すと承認待ちから（前の承認は戻らない）
    let (_, text) = c.put(json!({"read": ["location", "stay"]})).await;
    assert_eq!(
        kinds_of(&text),
        vec![
            t("location", "read", "pending"),
            t("stay", "read", "pending")
        ]
    );
}

// Scenario: 書く種類の分類だけを変えると、書く承認は承認待ちに戻る
#[tokio::test]
async fn st38_declare_changing_only_the_origin_returns_the_write_to_pending() {
    let c = Ctx::new("睡眠").await;
    let (status, _) = c
        .put(json!({"write": [{"kind": "health", "origin": "collected"}]}))
        .await;
    assert_eq!(status, StatusCode::OK);
    c.approve(c.satellite, "health", "write").await;
    let (_, text) = c.get().await;
    assert_eq!(kinds_of(&text), vec![t("health", "write", "approved")]);

    let (status, text) = c
        .put(json!({"write": [{"kind": "health", "origin": "authored"}]}))
        .await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert_eq!(kinds_of(&text), vec![t("health", "write", "pending")]);

    // 衛星の一覧（画面の口）でも「睡眠」の `health` の書くは承認されていない（review/code.md R22 (d)。行の数でなく一覧で見る）
    let cookie = login(&c.app, &c.password).await;
    let res = crate::router(c.app.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/satellites")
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
    let list: Value = serde_json::from_str(&body_string(res).await).unwrap();
    let sleep = list["satellites"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == c.satellite.to_string())
        .unwrap();
    let health: Vec<&str> = sleep["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|k| k["kind"] == "health" && k["direction"] == "write")
        .map(|k| k["state"].as_str().unwrap())
        .collect();
    assert_eq!(health, vec!["pending"]);
}

// Scenario: 最初の AI の資格情報では宣言できない
#[tokio::test]
async fn st38_declare_builtin_ai_cannot_declare() {
    let c = Ctx::new("旅行メモ").await;
    let ai: uuid::Uuid = sqlx::query_scalar(
        "SELECT id FROM core.satellite WHERE identifier = 'ashiato.ai-external'",
    )
    .fetch_one(&c.pool)
    .await
    .unwrap();
    let (_, value) = seed_credential(&c.pool, ai, "ashiato.ai-external", now()).await;
    let before = c.snapshot().await;

    let (status, text) = c.put_raw(&value, r#"{"read": ["location"]}"#).await;
    assert_eq!(status, StatusCode::CONFLICT, "{text}");
    assert_eq!(error_of(&text), "builtin_satellite");
    assert_eq!(c.snapshot().await, before);
    let live: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.satellite_approval WHERE satellite_id = $1 AND revoked_at IS NULL",
    )
    .bind(ai)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    assert_eq!(live, 8, "外部 AI の最初の承認は 8 つのまま");
}

// Scenario: 資格情報の無い求めと、衛星でない資格情報は宣言の口を通らない
#[tokio::test]
async fn st38_declare_refuses_missing_and_non_satellite_credentials() {
    let c = Ctx::new("旅行メモ").await;
    assert_eq!(c.put(json!({"read": ["location"]})).await.0, StatusCode::OK);
    let before = c.snapshot().await;
    let cookie = login(&c.app, &c.password).await;
    let body = || Some(json!({"read": ["stay"]}).to_string());

    for method in [Method::PUT, Method::GET] {
        let (status, text) = c.call(method.clone(), None, None, body()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method}");
        assert_eq!(error_of(&text), "unauthorized");
        let (status, text) = c.call(method.clone(), Some(TOKEN), None, body()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method}");
        assert_eq!(error_of(&text), "not_satellite");
        let (status, text) = c.call(method.clone(), None, Some(&cookie), body()).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{method} 画面のログインの印");
        assert_eq!(error_of(&text), "not_satellite");
    }
    assert_eq!(c.snapshot().await, before);
}

// Scenario: 衛星向けの契約は宣言の口を載せ、版は 1.2
#[test]
fn st38_declare_contract_carries_the_declaration_routes_at_1_2() {
    let versions = crate::satellite_api::ApiVersions::embedded();
    let doc = serde_json::to_value(crate::satellite_api::contract(&versions, 1).unwrap()).unwrap();
    assert_eq!(doc["info"]["version"], "1.3");
    let item = &doc["paths"]["/satellite/v1/declaration"];
    assert!(item["put"].is_object() && item["get"].is_object(), "{item}");
    // /me の応答の欄は前と同じ
    let me = &doc["components"]["schemas"]["SatelliteMe"];
    let mut props: Vec<_> = me["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    props.sort();
    assert_eq!(props, ["api_versions", "satellite"]);
    let json_text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/satellite-api/v1/openapi.json"
    ))
    .unwrap();
    assert!(json_text.contains("/satellite/v1/declaration"));
}

/// 契約は、`parse` が `invalid_body` で断る形（ほかの欄・65 個以上の項目）を載せる（review/code.md R11）。
/// 契約を読んで作った衛星が、契約の上では通るはずの本文で断られないように。
#[test]
fn st38_declare_contract_states_what_parse_refuses() {
    let versions = crate::satellite_api::ApiVersions::embedded();
    let doc = serde_json::to_value(crate::satellite_api::contract(&versions, 1).unwrap()).unwrap();
    let schemas = &doc["components"]["schemas"];
    let body = &schemas["DeclarationBody"];
    let write = &schemas["DeclaredWrite"];
    assert_eq!(body["additionalProperties"], false, "{body}");
    assert_eq!(write["additionalProperties"], false, "{write}");
    for key in ["read", "write"] {
        assert_eq!(
            body["properties"][key]["maxItems"],
            crate::approvals::MAX_ITEMS,
            "{key}"
        );
    }
    // 契約が断る形は、parse も断る（上限ちょうどは通り、1 つ超えると断る）
    let many = |n: usize| -> Vec<String> { (0..n).map(|i| format!("k{i}")).collect() };
    assert!(crate::approvals::parse(
        serde_json::json!({"read": many(crate::approvals::MAX_ITEMS)})
            .to_string()
            .as_bytes()
    )
    .is_ok());
    for bad in [
        serde_json::json!({"read": many(crate::approvals::MAX_ITEMS + 1)}),
        serde_json::json!({"read": ["location"], "note": "v2"}),
        serde_json::json!({"write": [{"kind": "health", "origin": "derived", "comment": "x"}]}),
    ] {
        assert!(
            crate::approvals::parse(bad.to_string().as_bytes()).is_err(),
            "{bad}"
        );
    }
}
