// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! ST42 衛星向けの API の契約（版を付けて公開する）。
#![allow(clippy::unwrap_used)]

use crate::access_log::{AccessEntry, AccessFuture, AccessSink};
use crate::satellite_api::SatelliteApiDoc;
use crate::satellite_api::{self, ApiVersions};
use crate::satellite_authn_tests::{
    body_string, login, random_password, seed_credential, seed_satellite,
};
use crate::satellite_routes_tests::{fill, operations_of, request, routes_in_lib};
use crate::{router, testdb, web_session, ApiDoc, App};
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use tower::ServiceExt as _;
use utoipa::OpenApi as _;

/// 衛星向けの契約を、コミットする版の一覧から作り直したもの。
fn satellite_contract() -> Value {
    let versions = ApiVersions::embedded();
    serde_json::to_value(satellite_api::contract(&versions, 1).unwrap()).unwrap()
}

/// 内部の口の契約を作り直したもの。
fn internal_contract() -> Value {
    serde_json::to_value(ApiDoc::openapi()).unwrap()
}

fn paths(document: &Value) -> Vec<&str> {
    document["paths"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

// Scenario: 衛星向けの契約は内部の口の契約と別に作られ、互いの口を持たない
#[test]
fn st42_contract_is_separate_from_internal_contract() {
    let satellite = satellite_contract();
    let internal = internal_contract();
    let internal_paths = paths(&internal);

    assert!(internal_paths.contains(&"/events"));
    assert!(
        !internal_paths
            .iter()
            .any(|path| *path == "/satellite" || path.starts_with("/satellite/")),
        "内部の口の契約に衛星向けの道がある: {internal_paths:?}"
    );
    for path in paths(&satellite) {
        assert!(
            !internal_paths.contains(&path),
            "衛星向けの契約に内部の口がある: {path}"
        );
    }
    assert!(satellite["paths"].get("/events").is_none());
    assert!(satellite["paths"]["/satellite/v1/me"]["get"].is_object());
}

// Scenario: 衛星向けの契約は Apache-2.0 を宣言し、内部の口の契約は今の式のまま
#[test]
fn st42_contract_declares_apache_and_internal_stays_agpl() {
    assert_eq!(
        satellite_contract()["info"]["license"],
        json!({"name": "Apache-2.0", "identifier": "Apache-2.0"})
    );
    assert_eq!(
        internal_contract()["info"]["license"]["identifier"],
        "AGPL-3.0-only WITH AdditionRef-ashiato-play-services"
    );
}

// Scenario: 衛星向けの契約は資格情報の渡し方を持ち、すべての口に付ける
#[test]
fn st42_contract_requires_satellite_credential_everywhere() {
    let document = satellite_contract();
    let schemes = document["components"]["securitySchemes"]
        .as_object()
        .unwrap();
    assert_eq!(schemes.len(), 1);
    let (name, scheme) = schemes.iter().next().unwrap();
    assert_eq!(scheme["type"], "http");
    assert_eq!(scheme["scheme"], "bearer");
    let description = scheme["description"].as_str().unwrap();
    assert!(
        description.contains("Authorization: Bearer ashsat_<識別子>_<乱数>"),
        "{description}"
    );

    // 文書全体に付けるので、口が自分の security を持つときはそれが同じ方式を求めることも見る
    let required = json!([{ name: [] }]);
    assert_eq!(document["security"], required);
    for (path, item) in document["paths"].as_object().unwrap() {
        for (method, operation) in item.as_object().unwrap() {
            if let Some(security) = operation.get("security") {
                assert_eq!(security, &required, "{method} {path}");
            }
            for status in ["401", "403"] {
                assert_eq!(
                    operation["responses"][status]["content"]["application/json"]["schema"],
                    json!({"$ref": "#/components/schemas/SatelliteRefusal"}),
                    "{method} {path} {status}"
                );
            }
        }
    }
    assert!(!paths(&document).is_empty());

    let refusal = &document["components"]["schemas"]["SatelliteRefusal"];
    assert_eq!(refusal["required"], json!(["error"]));
    let error = &refusal["properties"]["error"];
    assert_eq!(error["type"], "string");
    // 種別を足しても型の選べる値が増えないように、列挙にしない（D5）
    assert!(error.get("enum").is_none());
    let known = error["description"].as_str().unwrap();
    for kind in [
        "unauthorized",
        "not_satellite",
        "unsupported_version",
        "not_found",
        "method_not_allowed",
        "internal",
    ] {
        assert!(known.contains(&format!("`{kind}`")), "{kind}: {known}");
    }
}

#[test]
fn st42_contract_version_comes_from_the_version_list() {
    assert_eq!(satellite_contract()["info"]["version"], "1.3");

    let versions = ApiVersions::parse(
        r#"{"versions": [{"major": 1, "version": "1.7", "sunset": null, "notice": null}]}"#,
    )
    .unwrap();
    let document = satellite_api::contract(&versions, 1).unwrap();
    assert_eq!(document.info.version, "1.7");

    let error = satellite_api::contract(&versions, 2).err().unwrap();
    assert!(error.to_string().contains('2'), "{error}");
}

// 契約は版ごとに、その版の口だけを持つ（版 2 を足しても版 1 の契約に版 2 の口が載らない。review/code.md R14）
#[test]
fn st42_contract_holds_only_the_operations_of_its_major_version() {
    // 版 1 の口を /v2/ に写した版 2 の口を足した、全部の版の口を持つ文書
    let mut all = SatelliteApiDoc::openapi();
    let v1: Vec<_> = all
        .paths
        .paths
        .iter()
        .map(|(path, item)| {
            (
                path.replacen("/satellite/v1/", "/satellite/v2/", 1),
                item.clone(),
            )
        })
        .collect();
    assert!(!v1.is_empty());
    all.paths.paths.extend(v1);

    for major in [1, 2] {
        let prefix = format!("/satellite/v{major}/");
        let only = satellite_api::only_major(all.clone(), major);
        let document = serde_json::to_value(&only).unwrap();
        let listed = paths(&document);
        assert!(!listed.is_empty(), "{prefix} の口が無い");
        assert!(
            listed.iter().all(|path| path.starts_with(&prefix)),
            "版 {major} の契約に他の版の口: {listed:?}"
        );
    }
    // 版の一覧の版の契約も同じ（版 1 の口だけ）
    let document = satellite_contract();
    assert!(paths(&document)
        .iter()
        .all(|path| path.starts_with("/satellite/v1/")));
}

// 型も、その版の口から辿れるものだけを持つ（版 2 だけが使う型は版 1 の契約とページに載らない。review/code.md R19）
#[test]
fn st42_contract_holds_only_the_schemas_reachable_from_its_operations() {
    // 版 1 の口を /v2/ に写し、版 2 の 200 の本文を版 2 だけの型 `MeV2`（中で `MeV2Part` を指す）にした文書
    let mut all = serde_json::to_value(SatelliteApiDoc::openapi()).unwrap();
    let v1_paths = all["paths"].as_object().unwrap().clone();
    let v1_schemas: BTreeSet<String> = all["components"]["schemas"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    for (path, item) in &v1_paths {
        let mut item = item.clone();
        item["get"]["responses"]["200"]["content"]["application/json"]["schema"] =
            json!({"$ref": "#/components/schemas/MeV2"});
        all["paths"][path.replacen("/satellite/v1/", "/satellite/v2/", 1)] = item;
    }
    all["components"]["schemas"]["MeV2"] = json!({
        "type": "object",
        "properties": {"part": {"$ref": "#/components/schemas/MeV2Part"}}
    });
    all["components"]["schemas"]["MeV2Part"] = json!({"type": "string"});
    all["components"]["schemas"]["Unused"] = json!({"type": "string"});
    let all: utoipa::openapi::OpenApi = serde_json::from_value(all).unwrap();

    let schemas_of = |major| -> BTreeSet<String> {
        let document = serde_json::to_value(satellite_api::only_major(all.clone(), major)).unwrap();
        document["components"]["schemas"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    };
    // 版 1 は今の型のまま（版 2 の型も使われない型も載らない）
    assert_eq!(schemas_of(1), v1_schemas);
    // 版 2 は版 2 の型と、それが指す型を持つ。版 1 の 200 の本文だけが使う型（`SatelliteMe` など）は持たない
    let v2 = schemas_of(2);
    assert!(v2.contains("MeV2") && v2.contains("MeV2Part"), "{v2:?}");
    assert!(
        !v2.contains("Unused") && !v2.contains("SatelliteMe"),
        "{v2:?}"
    );
    assert!(
        v2.contains("SatelliteRefusal"),
        "断りの型は版 2 の口からも辿れる: {v2:?}"
    );
    // 版の一覧の版の契約は、今の型を全部持つ（版 1 の口から全部辿れる）
    let document = satellite_contract();
    let listed: BTreeSet<String> = document["components"]["schemas"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    assert_eq!(listed, v1_schemas);
}

// 応答を共有の部品（`#/components/responses/…`）にしても、その部品と、部品だけが指す型を辿って残す。
// 先の無い `$ref` は残らず、他の版の部品も載らない（review/code.md R22）
#[test]
fn st42_contract_follows_refs_through_shared_response_components() {
    // 版 1 の口を /v2/ に写し、版 2 の 200 を共有の応答 `MeV2Ok`（中で版 2 だけの型 `MeV2Body` を指す）にした文書
    let mut all = serde_json::to_value(SatelliteApiDoc::openapi()).unwrap();
    let v1_paths = all["paths"].as_object().unwrap().clone();
    for (path, item) in &v1_paths {
        let mut item = item.clone();
        item["get"]["responses"]["200"] = json!({"$ref": "#/components/responses/MeV2Ok"});
        all["paths"][path.replacen("/satellite/v1/", "/satellite/v2/", 1)] = item;
    }
    all["components"]["responses"] = json!({
        "MeV2Ok": {
            "description": "版 2 の応答",
            "content": {"application/json": {"schema": {"$ref": "#/components/schemas/MeV2Body"}}}
        },
        "UnusedOk": {"description": "どの口も指さない"}
    });
    all["components"]["schemas"]["MeV2Body"] = json!({"type": "string"});
    let all: utoipa::openapi::OpenApi = serde_json::from_value(all).unwrap();

    // 文書の中の `$ref` が全部 `components` の中に先を持つか
    fn dangling(document: &serde_json::Value) -> Vec<String> {
        fn walk(value: &serde_json::Value, found: &mut Vec<String>) {
            match value {
                serde_json::Value::Object(map) => {
                    for (key, value) in map {
                        match (key.as_str(), value.as_str()) {
                            ("$ref", Some(target)) => found.push(target.to_owned()),
                            _ => walk(value, found),
                        }
                    }
                }
                serde_json::Value::Array(items) => items.iter().for_each(|item| walk(item, found)),
                _ => {}
            }
        }
        let mut refs = Vec::new();
        walk(document, &mut refs);
        refs.into_iter()
            .filter(|target| {
                let pointer = target.trim_start_matches('#');
                document.pointer(pointer).is_none()
            })
            .collect()
    }
    let names = |document: &serde_json::Value, kind: &str| -> BTreeSet<String> {
        document["components"][kind]
            .as_object()
            .map(|parts| parts.keys().cloned().collect())
            .unwrap_or_default()
    };

    let v2 = serde_json::to_value(satellite_api::only_major(all.clone(), 2)).unwrap();
    assert_eq!(dangling(&v2), Vec::<String>::new(), "版 2 に先の無い $ref");
    assert_eq!(
        names(&v2, "responses"),
        BTreeSet::from(["MeV2Ok".to_owned()])
    );
    assert!(names(&v2, "schemas").contains("MeV2Body"), "{v2:?}");

    let v1 = serde_json::to_value(satellite_api::only_major(all.clone(), 1)).unwrap();
    assert_eq!(dangling(&v1), Vec::<String>::new(), "版 1 に先の無い $ref");
    assert!(
        names(&v1, "responses").is_empty(),
        "版 1 に版 2 の応答: {v1:?}"
    );
    assert!(
        !names(&v1, "schemas").contains("MeV2Body"),
        "版 1 に版 2 の型"
    );
}

#[test]
fn st42_contract_version_list_refuses_the_same_major_twice() {
    let error = ApiVersions::parse(
        r#"{"versions": [{"major": 1, "version": "1.0", "sunset": null, "notice": null},
                         {"major": 1, "version": "1.1", "sunset": "2027-07-10", "notice": null}]}"#,
    )
    .err()
    .unwrap();
    assert!(
        error.to_string().contains("大きい版 1 が 2 回ある"),
        "{error}"
    );
}

// 重なりの検査は読む道に寄っている。`parse` を通らない `serde_json::from_str` でも断る（review/code.md R20）
#[test]
fn st42_contract_version_list_refuses_the_same_major_twice_on_any_deserialize() {
    let error = serde_json::from_str::<ApiVersions>(
        r#"{"versions": [{"major": 1, "version": "1.0", "sunset": null, "notice": null},
                         {"major": 1, "version": "1.1", "sunset": null, "notice": null}]}"#,
    )
    .err()
    .unwrap();
    assert!(
        error.to_string().contains("大きい版 1 が 2 回ある"),
        "{error}"
    );
}

#[tokio::test]
async fn st42_contract_server_can_be_built_with_another_version_list() {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://nobody@127.0.0.1:1/none")
        .unwrap();
    let app = crate::App::new(
        pool,
        "fake-token".to_owned(),
        "fake-web-password",
        "fake-session-key",
        1,
        ashiato_build_stamp::Channel::Dev,
    );
    assert_eq!(app.satellite_versions(), &ApiVersions::embedded());

    let other = ApiVersions::parse(
        r#"{"versions": [{"major": 1, "version": "1.0", "sunset": "2027-07-10", "notice": null}]}"#,
    )
    .unwrap();
    let app = app.with_satellite_versions(other.clone());
    assert_eq!(app.satellite_versions(), &other);
    assert_eq!(
        other.versions()[0].sunset,
        chrono::NaiveDate::from_ymd_opt(2027, 7, 10)
    );
}

const TOKEN: &str = "test-token-0123456789abcdef";
const IDENTIFIER: &str = "dev.example.booklog";
const NAME: &str = "読書ログ";

fn now() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap()
}

/// この試験だけの database に、衛星「読書ログ」と資格情報 2 本を置いたもの。
/// 識別子と名前を固定の値にするので、ほかの試験と database を分ける。
struct Booklog {
    pool: sqlx::PgPool,
    app: App,
    password: String,
    satellite: uuid::Uuid,
    /// 求めに付ける 1 本（番号, 値）。
    credential: (uuid::Uuid, String),
    /// 付けないもう 1 本（番号, 値）。
    other: (uuid::Uuid, String),
    _db: testdb::TestDb,
}

impl Booklog {
    async fn new() -> Self {
        let db = testdb::isolated().await;
        let pool = db.pool().await;
        let password = random_password();
        let app = App::for_test(pool.clone(), TOKEN)
            .with_web_login(&password, 0)
            .at(now());
        let satellite = uuid::Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.satellite (id, identifier, name, registered_at)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(satellite)
        .bind(IDENTIFIER)
        .bind(NAME)
        .bind(now())
        .execute(&pool)
        .await
        .unwrap();
        let credential = seed_credential(&pool, satellite, IDENTIFIER, now()).await;
        let other = seed_credential(&pool, satellite, IDENTIFIER, now()).await;
        Self {
            pool,
            app,
            password,
            satellite,
            credential,
            other,
            _db: db,
        }
    }

    /// 読み出しの記録の全行（全列を文字列にしたもの）。
    async fn log_texts(&self) -> Vec<String> {
        sqlx::query_scalar("SELECT a::text FROM core.access_log a")
            .fetch_all(&self.pool)
            .await
            .unwrap()
    }

    /// 衛星向けの道の行（資格情報の種類・口の名前・method・結果・状態・衛星と 1 本の番号）。
    async fn me_rows(&self) -> Vec<LogRow> {
        sqlx::query_as(
            "SELECT credential, route, method, outcome, status, satellite_id, satellite_credential_id
               FROM core.access_log WHERE route = '/satellite/v1/me' ORDER BY at",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }
}

type LogRow = (
    String,
    String,
    String,
    String,
    i16,
    Option<uuid::Uuid>,
    Option<uuid::Uuid>,
);

/// 応答の状態・`Content-Type`・`Sunset` の見出し・本文。
struct Answer {
    status: StatusCode,
    content_type: String,
    sunset: Option<String>,
    body: String,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap()
    }

    /// 衛星向けの道の断り（JSON の `{"error": <種別>}` だけ）。
    fn assert_refusal(&self, status: StatusCode, kind: &str) {
        assert_eq!(self.status, status, "{}", self.body);
        assert_eq!(self.content_type, "application/json");
        assert_eq!(self.json(), json!({ "error": kind }));
    }
}

async fn get(app: &App, uri: &str, bearer: Option<&str>, cookie: Option<&str>) -> Answer {
    send(app, Method::GET, uri, bearer, cookie).await
}

async fn send(
    app: &App,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    cookie: Option<&str>,
) -> Answer {
    let mut request = Request::builder().method(method).uri(uri);
    if let Some(value) = bearer {
        request = request.header(header::AUTHORIZATION, format!("Bearer {value}"));
    }
    if let Some(value) = cookie {
        request = request.header(
            header::COOKIE,
            format!("{}={value}", web_session::COOKIE_NAME),
        );
    }
    let response = router(app.clone())
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let sunset = response
        .headers()
        .get("sunset")
        .map(|v| v.to_str().unwrap().to_owned());
    Answer {
        status,
        content_type,
        sunset,
        body: body_string(response).await,
    }
}

async fn me(app: &App, bearer: Option<&str>) -> Answer {
    get(app, "/satellite/v1/me", bearer, None).await
}

// Scenario: 確かめる口は、衛星の識別子・名前と受ける版の一覧を返す
// Scenario: 今の木では、どの版も外す日を持たず、外す変更も無い
// （THEN の「版の一覧は版 1.2 の 1 項目だけで、外す日は null」は、埋め込んだ今の一覧をここで固定する。
//   終了コード 0 は tools/check-satellite-contract.sh の本番。review/code.md R4）
#[tokio::test]
async fn st42_me_returns_identity_and_served_versions() {
    let booklog = Booklog::new().await;

    let answer = me(&booklog.app, Some(&booklog.credential.1)).await;

    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.content_type, "application/json");
    assert_eq!(
        answer.json(),
        json!({
            "satellite": {"id": "dev.example.booklog", "name": "読書ログ"},
            "api_versions": [{"version": "1.3", "sunset": null}],
        })
    );
}

/// 版の一覧はサーバが持つものをそのまま返す。外す日は `YYYY-MM-DD`（D6）。知らせの画面の名前は返さない。
#[tokio::test]
async fn st42_me_lists_the_versions_the_server_holds() {
    let booklog = Booklog::new().await;
    let versions = ApiVersions::parse(
        r#"{"versions": [
            {"major": 1, "version": "1.4", "sunset": "2027-07-10", "notice": "偽の知らせ"},
            {"major": 2, "version": "2.0", "sunset": null, "notice": null}
        ]}"#,
    )
    .unwrap();
    let app = booklog.app.clone().with_satellite_versions(versions);

    let answer = me(&app, Some(&booklog.credential.1)).await;

    assert_eq!(
        answer.json()["api_versions"],
        json!([
            {"version": "1.4", "sunset": "2027-07-10"},
            {"version": "2.0", "sunset": null},
        ])
    );
}

// Scenario: 取り消した資格情報か外した衛星の資格情報で確かめる口を呼ぶと 401 になる
#[tokio::test]
async fn st42_me_revoked_credential_or_removed_satellite_is_unauthorized() {
    let booklog = Booklog::new().await;
    sqlx::query("UPDATE core.satellite_credential SET revoked_at = $2 WHERE id = $1")
        .bind(booklog.credential.0)
        .bind(now())
        .execute(&booklog.pool)
        .await
        .unwrap();

    let revoked = me(&booklog.app, Some(&booklog.credential.1)).await;
    // もう 1 本は取り消さずに、衛星を外す
    sqlx::query("UPDATE core.satellite SET removed_at = $2 WHERE id = $1")
        .bind(booklog.satellite)
        .bind(now())
        .execute(&booklog.pool)
        .await
        .unwrap();
    let removed = me(&booklog.app, Some(&booklog.other.1)).await;

    for answer in [revoked, removed] {
        answer.assert_refusal(StatusCode::UNAUTHORIZED, "unauthorized");
        assert!(!answer.body.contains(IDENTIFIER) && !answer.body.contains(NAME));
    }
}

// Scenario: 資格情報の無い求めは、衛星向けの口で種別つきの 401 になる
#[tokio::test]
async fn st42_me_without_credential_is_unauthorized_with_kind() {
    let booklog = Booklog::new().await;

    me(&booklog.app, None)
        .await
        .assert_refusal(StatusCode::UNAUTHORIZED, "unauthorized");

    assert_eq!(
        booklog.me_rows().await,
        vec![(
            "none".into(),
            "/satellite/v1/me".into(),
            "GET".into(),
            "unauthorized".into(),
            401,
            None,
            None,
        )]
    );
}

// Scenario: API の合言葉と画面のログインでは、衛星向けの口は通らない
#[tokio::test]
async fn st42_me_api_token_and_web_session_are_not_satellites() {
    let booklog = Booklog::new().await;
    let cookie = login(&booklog.app, &booklog.password).await;

    let token = me(&booklog.app, Some(TOKEN)).await;
    let web = get(&booklog.app, "/satellite/v1/me", None, Some(&cookie)).await;

    for answer in [token, web] {
        answer.assert_refusal(StatusCode::FORBIDDEN, "not_satellite");
        assert!(!answer.body.contains(IDENTIFIER) && !answer.body.contains(NAME));
    }
}

// Scenario: 衛星の管理の口は衛星向けの道に数えない
#[tokio::test]
async fn st42_me_satellite_admin_routes_are_not_satellite_paths() {
    let booklog = Booklog::new().await;
    let cookie = login(&booklog.app, &booklog.password).await;

    let web = get(&booklog.app, "/satellites", None, Some(&cookie)).await;
    let satellite = get(
        &booklog.app,
        "/satellites",
        Some(&booklog.credential.1),
        None,
    )
    .await;

    assert_eq!(web.status, StatusCode::OK);
    assert!(web.json()["satellites"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["identifier"] == IDENTIFIER));
    assert_eq!(satellite.status, StatusCode::FORBIDDEN);
    assert_eq!(satellite.body, "forbidden");
}

// Scenario: 確かめる口を呼ぶと、衛星と 1 本の番号つきで ok の行が残る
#[tokio::test]
async fn st42_me_call_leaves_one_ok_row_with_numbers() {
    let booklog = Booklog::new().await;
    assert_eq!(booklog.log_texts().await.len(), 0);

    me(&booklog.app, Some(&booklog.credential.1)).await;

    assert_eq!(
        booklog.me_rows().await,
        vec![(
            "satellite".into(),
            "/satellite/v1/me".into(),
            "GET".into(),
            "ok".into(),
            200,
            Some(booklog.satellite),
            Some(booklog.credential.0),
        )]
    );
    let texts = booklog.log_texts().await;
    assert_eq!(texts.len(), 1);
    for secret in [IDENTIFIER, &booklog.credential.1, &booklog.other.1] {
        assert!(
            !texts[0].contains(secret),
            "行に識別子か資格情報の値が残っている"
        );
    }
}

// Scenario: 衛星でない資格情報で衛星向けの口を呼ぶと、forbidden・403 の行が残る
#[tokio::test]
async fn st42_me_non_satellite_call_leaves_a_forbidden_row() {
    let booklog = Booklog::new().await;

    me(&booklog.app, Some(TOKEN)).await;

    assert_eq!(
        booklog.me_rows().await,
        vec![(
            "api_token".into(),
            "/satellite/v1/me".into(),
            "GET".into(),
            "forbidden".into(),
            403,
            None,
            None,
        )]
    );
}

/// 読み出しの記録に行を書けない書く口（`access_log_tests` と同じ作り）。
struct FailingSink;

impl AccessSink for FailingSink {
    fn record(&self, _: AccessEntry) -> AccessFuture {
        Box::pin(async { Err(sqlx::Error::PoolClosed) })
    }
}

// Scenario: 読み出しの記録に書けないときは、確かめる口は 500 で衛星の情報を返さない
#[tokio::test]
async fn st42_me_unwritable_access_log_returns_500_without_satellite_info() {
    let booklog = Booklog::new().await;
    let app = booklog.app.clone().with_access_sink(FailingSink);

    // 通る求めも断る求めも、行が欠けた応答は返さない
    for bearer in [Some(booklog.credential.1.as_str()), Some(TOKEN), None] {
        let answer = me(&app, bearer).await;
        answer.assert_refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal");
        for leaked in [IDENTIFIER, NAME, "api_versions", "1.3"] {
            assert!(!answer.body.contains(leaked), "{leaked}: {}", answer.body);
        }
    }
}

/// 確かめる口が中で失敗して 500 を返しても、行は結果 `ok`（認可の結果）・状態 500 で残る（D13。review/code.md R2・R5）。
#[test]
fn st42_me_handler_failure_is_recorded_as_passed_with_its_status() {
    use crate::access_log::satellite_outcome;
    // 通した求めは、ハンドラが何を返しても結果 ok（認可の結果）。返した状態は状態の列が持つ
    for status in [
        StatusCode::OK,
        StatusCode::INTERNAL_SERVER_ERROR,
        StatusCode::SERVICE_UNAVAILABLE,
    ] {
        assert_eq!(satellite_outcome(status), "ok", "{status}");
    }
    assert_eq!(satellite_outcome(StatusCode::UNAUTHORIZED), "unauthorized");
    for status in [
        StatusCode::FORBIDDEN,
        StatusCode::NOT_FOUND,
        StatusCode::METHOD_NOT_ALLOWED,
    ] {
        assert_eq!(satellite_outcome(status), "forbidden", "{status}");
    }
}

/// 資格情報の照会そのものが失敗したときも、衛星向けの道の断りは種別つきの JSON（D5）。
#[tokio::test]
async fn st42_me_failed_credential_lookup_is_internal_json() {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(200))
        .connect_lazy("postgres://nobody@127.0.0.1:1/none")
        .unwrap();
    let app = App::for_test(pool, TOKEN);

    me(&app, Some("ashsat_dev.example.booklog_fake"))
        .await
        .assert_refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal");
}

#[test]
fn st42_me_satellite_paths_exclude_the_admin_routes() {
    for route in [
        "/satellite",
        "/satellite/",
        "/satellite/v1/me",
        "/satellite/{*rest}",
    ] {
        assert!(satellite_api::is_satellite_path(route), "{route}");
    }
    for route in [
        "/satellites",
        "/satellites/{id}",
        "/satellitex",
        "/events",
        "",
    ] {
        assert!(!satellite_api::is_satellite_path(route), "{route}");
    }
}

/// 今の版の一覧（版 `1.3`・外す日なし）が応答に載る形。
fn current_versions() -> Value {
    json!([{"version": "1.3", "sunset": null}])
}

const SUNSET: &str = "Sat, 10 Jul 2027 00:00:00 GMT";

/// 版 1 に外す日 `2027-07-10` を持たせた版の一覧で組んだサーバ（試しの材料）。
fn with_sunset(app: &App) -> App {
    let versions = ApiVersions::parse(
        r#"{"versions": [{"major": 1, "version": "1.0", "sunset": "2027-07-10", "notice": null}]}"#,
    )
    .unwrap();
    app.clone().with_satellite_versions(versions)
}

// Scenario: 版の一覧に無い版の道は、版の一覧つきの 404 になる
#[tokio::test]
async fn st42_version_unlisted_version_is_404_with_the_version_list() {
    let booklog = Booklog::new().await;
    let value = booklog.credential.1.as_str();

    let answer = get(&booklog.app, "/satellite/v9/me", Some(value), None).await;

    assert_eq!(answer.status, StatusCode::NOT_FOUND, "{}", answer.body);
    assert_eq!(answer.content_type, "application/json");
    assert_eq!(
        answer.json(),
        json!({"error": "unsupported_version", "api_versions": current_versions()})
    );
    // 版の名前は一字一句。数として同じでも一覧に無い道は受けない
    for uri in ["/satellite/v01/me", "/satellite/1/me", "/satellite//v1/me"] {
        let answer = get(&booklog.app, uri, Some(value), None).await;
        assert_eq!(answer.status, StatusCode::NOT_FOUND, "{uri}");
        assert_eq!(answer.json()["error"], "unsupported_version", "{uri}");
    }
}

// Scenario: 版の後ろに道の無い求めも、版の一覧つきの 404 になる
#[tokio::test]
async fn st42_version_requests_without_a_path_are_404_with_the_version_list() {
    let booklog = Booklog::new().await;

    for uri in ["/satellite/v9", "/satellite", "/satellite/"] {
        let answer = get(&booklog.app, uri, Some(&booklog.credential.1), None).await;

        assert_eq!(
            answer.status,
            StatusCode::NOT_FOUND,
            "{uri}: {}",
            answer.body
        );
        assert_eq!(
            answer.json(),
            json!({"error": "unsupported_version", "api_versions": current_versions()}),
            "{uri}"
        );
    }
}

// Scenario: 受ける版の中の、契約に無い道は not_found になる
#[tokio::test]
async fn st42_version_unknown_path_in_a_served_version_is_not_found() {
    let booklog = Booklog::new().await;

    for uri in [
        "/satellite/v1/nothing-here",
        "/satellite/v1",
        "/satellite/v1/",
        "/satellite/v1/me/",
    ] {
        get(&booklog.app, uri, Some(&booklog.credential.1), None)
            .await
            .assert_refusal(StatusCode::NOT_FOUND, "not_found");
    }
}

// Scenario: 契約にある道へ違うメソッドで送ると、種別つきの 405 になる
#[tokio::test]
async fn st42_version_wrong_method_is_405_with_kind() {
    let booklog = Booklog::new().await;

    send(
        &booklog.app,
        Method::POST,
        "/satellite/v1/me",
        Some(&booklog.credential.1),
        None,
    )
    .await
    .assert_refusal(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed");

    assert_eq!(
        booklog.me_rows().await,
        vec![(
            "satellite".into(),
            "/satellite/v1/me".into(),
            "POST".into(),
            "forbidden".into(),
            405,
            Some(booklog.satellite),
            Some(booklog.credential.0),
        )]
    );
}

// Scenario: 資格情報の無い求めは、版の一覧に無い版の道でも 401 になる
#[tokio::test]
async fn st42_version_credential_is_checked_before_the_version() {
    let booklog = Booklog::new().await;

    for uri in ["/satellite/v9/me", "/satellite", "/satellite/v1/nothing"] {
        get(&booklog.app, uri, None, None)
            .await
            .assert_refusal(StatusCode::UNAUTHORIZED, "unauthorized");
        get(&booklog.app, uri, Some(TOKEN), None)
            .await
            .assert_refusal(StatusCode::FORBIDDEN, "not_satellite");
    }
}

// Scenario: 外す日を持つ版の応答には Sunset の見出しが付く
#[tokio::test]
async fn st42_version_with_sunset_adds_the_header() {
    let booklog = Booklog::new().await;
    let app = with_sunset(&booklog.app);

    // `/api` を付けた基点で呼んでも、剥がした後の道で同じに扱う
    for uri in ["/satellite/v1/me", "/api/satellite/v1/me"] {
        let answer = get(&app, uri, Some(&booklog.credential.1), None).await;

        assert_eq!(answer.status, StatusCode::OK, "{uri}: {}", answer.body);
        assert_eq!(answer.sunset.as_deref(), Some(SUNSET), "{uri}");
        assert_eq!(answer.json()["api_versions"][0]["sunset"], "2027-07-10");
    }
}

// Scenario: 外す日を持つ版の道では、資格情報の断りにも Sunset の見出しが付く
#[tokio::test]
async fn st42_version_with_sunset_adds_the_header_to_refusals() {
    let booklog = Booklog::new().await;
    let app = with_sunset(&booklog.app);
    let value = Some(booklog.credential.1.as_str());

    let unauthorized = me(&app, None).await;
    assert_eq!(unauthorized.status, StatusCode::UNAUTHORIZED);
    assert_eq!(unauthorized.sunset.as_deref(), Some(SUNSET));

    for (method, uri, bearer, status) in [
        (Method::GET, "/satellite/v1/me", Some(TOKEN), 403),
        (Method::GET, "/satellite/v1/nothing", value, 404),
        // 版の後ろに道の無い求めも、受ける版の道（`not_found`）
        (Method::GET, "/satellite/v1", value, 404),
        (Method::POST, "/satellite/v1/me", value, 405),
    ] {
        let answer = send(&app, method, uri, bearer, None).await;
        assert_eq!(answer.status.as_u16(), status, "{uri}");
        assert_eq!(answer.sunset.as_deref(), Some(SUNSET), "{status} {uri}");
    }
    let unwritable = app.clone().with_access_sink(FailingSink);
    let internal = me(&unwritable, value).await;
    assert_eq!(internal.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(internal.sunset.as_deref(), Some(SUNSET));
}

// Scenario: 外す日を持たない版の応答には Sunset の見出しが付かない
#[tokio::test]
async fn st42_version_without_sunset_has_no_header() {
    let booklog = Booklog::new().await;

    let answer = me(&booklog.app, Some(&booklog.credential.1)).await;

    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.sunset, None);
    // 版 1 の外す日は、版 1 の道のほかには付かない
    let app = with_sunset(&booklog.app);
    for uri in [
        "/satellite",
        "/satellite/v9/me",
        "/satellite/v10/me",
        "/satellites",
        "/healthz",
    ] {
        let answer = get(&app, uri, Some(&booklog.credential.1), None).await;
        assert_eq!(answer.sunset, None, "{uri}");
    }
}

// Scenario: 無い版の道への求めは、届いた道の文字列を残さずに 1 行残る
#[tokio::test]
async fn st42_version_unlisted_request_leaves_one_row_without_the_path() {
    let booklog = Booklog::new().await;
    assert_eq!(booklog.log_texts().await.len(), 0);

    get(
        &booklog.app,
        "/satellite/v9/abc-secret-path",
        Some(&booklog.credential.1),
        None,
    )
    .await;

    let rows: Vec<(String, String, i16)> =
        sqlx::query_as("SELECT route, outcome, status FROM core.access_log")
            .fetch_all(&booklog.pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![("/satellite/{*rest}".into(), "forbidden".into(), 404)]
    );
    let text = &booklog.log_texts().await[0];
    for leaked in ["v9", "abc-secret-path"] {
        assert!(!text.contains(leaked), "{leaked}: {text}");
    }
}

/// 断りの種別と `Sunset` は版 1 の衛星が受け取るので、版 1 の契約に書く。受け口は契約の口にしない（D11）。
#[test]
fn st42_version_contract_describes_refusals_and_sunset() {
    let document = satellite_contract();

    // 版 1.1 で宣言の口（ST38 D15）、版 1.2 で記録を読む口（ST45）、版 1.3 で滞在の場所の口と場所ごとの期間の口（CH38）が加わった
    assert_eq!(
        paths(&document),
        vec![
            "/satellite/v1/declaration",
            "/satellite/v1/me",
            "/satellite/v1/place-periods",
            "/satellite/v1/records",
            "/satellite/v1/stay-places"
        ]
    );
    let responses = &document["paths"]["/satellite/v1/me"]["get"]["responses"];
    for (status, schema) in [
        ("404", "SatelliteUnsupportedVersion"),
        ("405", "SatelliteRefusal"),
    ] {
        assert_eq!(
            responses[status]["content"]["application/json"]["schema"],
            json!({"$ref": format!("#/components/schemas/{schema}")}),
            "{status}"
        );
    }
    assert_eq!(
        document["components"]["schemas"]["SatelliteUnsupportedVersion"]["required"],
        json!(["error", "api_versions"])
    );
    let description = document["info"]["description"].as_str().unwrap();
    for word in [
        "`unsupported_version`",
        "`not_found`",
        "`method_not_allowed`",
        "`Sunset`",
    ] {
        assert!(description.contains(word), "{word}: {description}");
    }
}

// Scenario: サーバの経路は、2 つの契約の口と生存確認と版の受け口を合わせたものにちょうど一致する
#[test]
fn st42_routes_match_both_contracts_health_and_version_catchers() {
    // 衛星向けの側は、版の一覧の版ごとの契約の和（一覧に無い版の口がサーバにあれば、lib.rs だけにある道として落ちる。R14）
    let versions = ApiVersions::embedded();
    let mut documents = vec![ApiDoc::openapi()];
    for version in versions.versions() {
        documents.push(satellite_api::contract(&versions, version.major).unwrap());
    }
    let mut expected: BTreeSet<String> = documents
        .iter()
        .flat_map(operations_of)
        .map(|(_, path)| path)
        .collect();
    // 契約に載せない生存確認と、版の受け口（D11）
    for path in [
        "/healthz",
        "/satellite",
        "/satellite/",
        "/satellite/{*rest}",
    ] {
        expected.insert(path.to_owned());
    }
    let mut in_lib = routes_in_lib();
    in_lib.remove("/selftest/panic"); // 既定の構成に無い（環境変数で開けたときだけ生える）

    let only_lib: Vec<_> = in_lib.difference(&expected).collect();
    let only_expected: Vec<_> = expected.difference(&in_lib).collect();
    assert!(
        only_lib.is_empty() && only_expected.is_empty(),
        "lib.rs だけにある path: {only_lib:?} / 契約と受け口だけにある path: {only_expected:?}"
    );
}

// Scenario: 版の一覧にある版の口は、サーバの経路にある
#[tokio::test]
async fn st42_routes_serve_every_operation_of_listed_versions() {
    let pool = testdb::pool().await;
    let app = App::for_test(pool.clone(), TOKEN).at(now());
    let (satellite, identifier) = seed_satellite(&pool).await;
    let (_, value) = seed_credential(&pool, satellite, &identifier, now()).await;
    let versions = ApiVersions::embedded();
    assert!(!versions.versions().is_empty());

    for version in versions.versions() {
        let contract = satellite_api::contract(&versions, version.major).unwrap();
        let document = serde_json::to_value(&contract).unwrap();
        let prefix = format!("/satellite/v{}/", version.major);
        let operations = operations_of(&contract);
        assert!(!operations.is_empty(), "{prefix} の口が契約に無い");
        // 版の契約は、その版の口だけを持つ（R14）
        for (method, path) in &operations {
            assert!(
                path.starts_with(&prefix),
                "{prefix} の契約に {method} {path}"
            );
        }

        for (method, path) in operations {
            let status = router(app.clone())
                .oneshot(request(&method, &fill(&path), Some(&value)))
                .await
                .unwrap()
                .status();

            assert!(
                status != StatusCode::NOT_FOUND && status != StatusCode::METHOD_NOT_ALLOWED,
                "{method} {path}: {status}"
            );
            let listed = &document["paths"][&path][method.as_str().to_lowercase()]["responses"];
            assert!(
                listed.get(status.as_str()).is_some(),
                "{method} {path}: 契約に無い状態 {status}"
            );
        }
    }
}
