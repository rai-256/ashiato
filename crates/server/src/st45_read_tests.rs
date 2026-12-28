// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星が記録を読むエンドポイント（`GET /satellite/v1/records`。ST45 / design D1〜D5・D8・D25・D26）。
//! 試験ごとの使い捨ての DB に、衛星・承認・論理ソース・記録を直に入れて、router を通して確かめる。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt as _;
use uuid::Uuid;

use crate::access_log::{AccessEntry, AccessFuture, AccessSink, AccessTxFuture};
use crate::satellite_authn_tests::{
    body_string, login, random_password, seed_credential, seed_satellite,
};
use crate::satellite_routes_tests::request;
use crate::{router, testdb, web_session, App};

pub(crate) const TOKEN: &str = "test-token-0123456789abcdef";
const JST: &str = "%2B09:00";

/// 衛星 1 つと、その資格情報（番号, 値）。
pub(crate) struct Sat {
    pub(crate) id: Uuid,
    pub(crate) credential: Uuid,
    pub(crate) bearer: String,
}

/// 使い捨ての DB と、アプリの役割で繋いだ `App`。
pub(crate) struct World {
    pub(crate) db: testdb::ScratchDb,
    pub(crate) app: App,
    pub(crate) password: String,
}

impl World {
    pub(crate) async fn new() -> Self {
        let db = testdb::isolated_with_app().await;
        let password = random_password();
        let app = App::for_test(db.app.clone(), TOKEN).with_web_login(&password, 0);
        Self { db, app, password }
    }

    /// 衛星を 1 つ置く。
    pub(crate) async fn satellite(&self) -> Sat {
        let (id, identifier) = seed_satellite(&self.db.owner).await;
        self.credential_of(id, &identifier).await
    }

    async fn credential_of(&self, id: Uuid, identifier: &str) -> Sat {
        let (credential, bearer) =
            seed_credential(&self.db.owner, id, identifier, chrono::Utc::now()).await;
        Sat {
            id,
            credential,
            bearer,
        }
    }

    /// 最初から登録されている AI（`ashiato.ai-external` など）の資格情報。
    pub(crate) async fn builtin(&self, identifier: &str) -> Sat {
        let id: Uuid = sqlx::query_scalar("SELECT id FROM core.satellite WHERE identifier = $1")
            .bind(identifier)
            .fetch_one(&self.db.owner)
            .await
            .unwrap();
        self.credential_of(id, identifier).await
    }

    pub(crate) async fn approve(&self, sat: &Sat, kind: &str) {
        sqlx::query(
            "INSERT INTO core.satellite_approval (id, user_id, satellite_id, kind_id, direction, granted_at)
             SELECT gen_random_uuid(), $1, $2, k.id, 'read', now() FROM core.data_kind k WHERE k.name = $3",
        )
        .bind(Uuid::nil())
        .bind(sat.id)
        .bind(kind)
        .execute(&self.db.owner)
        .await
        .unwrap();
    }

    pub(crate) async fn revoke(&self, sat: &Sat, kind: &str) {
        let n = sqlx::query(
            "UPDATE core.satellite_approval a SET revoked_at = now(), revoked_reason = 'person'
               FROM core.data_kind k
              WHERE k.id = a.kind_id AND k.name = $2 AND a.satellite_id = $1
                AND a.direction = 'read' AND a.revoked_at IS NULL",
        )
        .bind(sat.id)
        .bind(kind)
        .execute(&self.db.owner)
        .await
        .unwrap()
        .rows_affected();
        assert_eq!(n, 1);
    }

    /// 種類 `kind` の論理ソースを足す。
    pub(crate) async fn source(&self, kind: &str) -> String {
        let name = testdb::source(&self.db.owner, "st45-read", 21_600).await;
        self.set_kind(&name, kind).await;
        name
    }

    async fn set_kind(&self, source: &str, kind: &str) {
        sqlx::query(
            "UPDATE core.source SET kind_id = (SELECT id FROM core.data_kind WHERE name = $2)
              WHERE logical_source = $1",
        )
        .bind(source)
        .bind(kind)
        .execute(&self.db.owner)
        .await
        .unwrap();
    }

    /// 記録を 1 件置く。`time` は RFC 3339。
    pub(crate) async fn event(&self, source: &str, time: &str, payload: Value) -> Uuid {
        self.event_with(source, time, None, payload, &Uuid::new_v4().to_string())
            .await
    }

    pub(crate) async fn event_with(
        &self,
        source: &str,
        time: &str,
        end: Option<&str>,
        payload: Value,
        content_hash: &str,
    ) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time, end_time,
                tz_offset_min, tz_id, end_tz_offset_min, end_tz_id,
                schema_version, content_hash, raw, payload)
             VALUES ($1, $2, $3, 'dev', 'collected', $4::timestamptz, $5::timestamptz,
                     540, 'Asia/Tokyo',
                     CASE WHEN $5::timestamptz IS NULL THEN NULL ELSE 540 END,
                     CASE WHEN $5::timestamptz IS NULL THEN NULL ELSE 'Asia/Tokyo' END,
                     1, $6, '{}', $7)",
        )
        .bind(id)
        .bind(Uuid::nil())
        .bind(source)
        .bind(time)
        .bind(end)
        .bind(content_hash)
        .bind(payload)
        .execute(&self.db.owner)
        .await
        .unwrap();
        id
    }

    /// 記録を `count` 件、`start` から 1 秒おきに置く。
    pub(crate) async fn events(&self, source: &str, start: &str, count: i32) {
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, content_hash, raw, payload)
             SELECT gen_random_uuid(), $1, $2, 'dev', 'collected',
                    $3::timestamptz + i * interval '1 second',
                    540, 'Asia/Tokyo', 1, gen_random_uuid()::text, '{}', '{}'::jsonb
               FROM generate_series(0, $4 - 1) AS i",
        )
        .bind(Uuid::nil())
        .bind(source)
        .bind(start)
        .bind(count)
        .execute(&self.db.owner)
        .await
        .unwrap();
    }

    pub(crate) async fn get(&self, bearer: Option<&str>, uri: &str) -> (StatusCode, String) {
        self.get_with(&self.app, bearer, uri).await
    }

    pub(crate) async fn get_with(
        &self,
        app: &App,
        bearer: Option<&str>,
        uri: &str,
    ) -> (StatusCode, String) {
        let res = router(app.clone())
            .oneshot(request(&Method::GET, uri, bearer))
            .await
            .unwrap();
        (res.status(), body_string(res).await)
    }

    /// 11-10 の 1 日（日本時間）を `kind` で読む。
    pub(crate) async fn day(&self, sat: &Sat, kind: &str) -> (StatusCode, String) {
        self.get(Some(&sat.bearer), &day_uri(kind)).await
    }

    async fn request_results(&self, sat: &Sat) -> Vec<(String, i32)> {
        sqlx::query_as(
            "SELECT result, returned FROM core.satellite_read_request
              WHERE satellite_id = $1 ORDER BY seq",
        )
        .bind(sat.id)
        .fetch_all(&self.db.owner)
        .await
        .unwrap()
    }
}

pub(crate) fn uri(kind: &str, from: &str, to: &str) -> String {
    format!("/satellite/v1/records?kind={kind}&from={from}&to={to}")
}

/// 2026-11-10 の 1 日（日本時間）。
pub(crate) fn day_uri(kind: &str) -> String {
    uri(
        kind,
        &format!("2026-11-10T00:00:00{JST}"),
        &format!("2026-11-11T00:00:00{JST}"),
    )
}

pub(crate) fn json_of(body: &str) -> Value {
    serde_json::from_str(body).unwrap()
}

pub(crate) fn ids(body: &Value) -> Vec<String> {
    body["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_owned())
        .collect()
}

fn error_of(body: &str) -> Value {
    json_of(body)
}

// Scenario: 承認した種類の記録が、出来事の時刻の順に返る
#[tokio::test]
async fn st45_read_returns_approved_kind_in_event_time_order() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    let nine = w
        .event(&source, "2026-11-10T09:00:00+09:00", json!({"lat": 35.0}))
        .await;
    let eight = w
        .event(&source, "2026-11-10T08:00:00+09:00", json!({"lat": 35.1}))
        .await;
    let ten = w
        .event(&source, "2026-11-10T10:00:00+09:00", json!({"lat": 35.2}))
        .await;

    let (status, body) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let body = json_of(&body);
    assert_eq!(ids(&body), [eight, nine, ten].map(|i| i.to_string()));
    assert_eq!(body["next_cursor"], Value::Null);
    let mut keys: Vec<&str> = body
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["next_cursor", "records"]);
    let first = &body["records"][0];
    let mut fields: Vec<&str> = first
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "end_time",
            "event_time",
            "id",
            "kind",
            "logical_source",
            "origin",
            "payload",
            "schema_version",
            "tz_id",
            "tz_offset_min"
        ]
    );
    assert_eq!(first["event_time"], "2026-11-09T23:00:00.000000Z");
    assert_eq!(first["kind"], "location");
    assert_eq!(first["logical_source"], source.as_str());
}

// Scenario: 同じ時刻の記録は識別子の順に返る
#[tokio::test]
async fn st45_read_same_time_records_are_ordered_by_id() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    let mut expected = Vec::new();
    for _ in 0..3 {
        expected.push(
            w.event(&source, "2026-11-10T09:00:00+09:00", json!({}))
                .await
                .to_string(),
        );
    }
    expected.sort();

    let (status, body) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&json_of(&body)), expected);
}

// Scenario: 前の日に始まり境目をまたぐ滞在は、次の日だけの期間に返らない
#[tokio::test]
async fn st45_read_stay_crossing_midnight_belongs_to_the_day_it_starts() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "stay").await;
    let source = w.source("stay").await;
    let stay = w
        .event_with(
            &source,
            "2026-11-10T23:00:00+09:00",
            Some("2026-11-11T01:00:00+09:00"),
            json!({"name": "宿"}),
            "h",
        )
        .await;

    let next_day = uri(
        "stay",
        &format!("2026-11-11T00:00:00{JST}"),
        &format!("2026-11-12T00:00:00{JST}"),
    );
    let (status, body) = w.get(Some(&sat.bearer), &next_day).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(ids(&json_of(&body)).is_empty(), "{body}");

    let (status, body) = w.day(&sat, "stay").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let body = json_of(&body);
    assert_eq!(ids(&body), [stay.to_string()]);
    assert_eq!(
        body["records"][0]["end_time"],
        "2026-11-10T16:00:00.000000Z"
    );
}

// Scenario: 続けて読む 2 つの期間で同じ記録は 2 回返らない
#[tokio::test]
async fn st45_read_adjacent_periods_do_not_return_a_record_twice() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    let a = w
        .event(&source, "2026-11-10T23:59:59.999+09:00", json!({}))
        .await;
    let b = w
        .event(&source, "2026-11-11T00:00:00+09:00", json!({}))
        .await;
    let c = w
        .event(&source, "2026-11-11T00:00:00.001+09:00", json!({}))
        .await;

    let first = uri(
        "location",
        &format!("2026-11-10T00:00:00{JST}"),
        &format!("2026-11-11T00:00:00{JST}"),
    );
    let second = uri(
        "location",
        &format!("2026-11-11T00:00:00{JST}"),
        &format!("2026-11-12T00:00:00{JST}"),
    );
    let (_, one) = w.get(Some(&sat.bearer), &first).await;
    let (_, two) = w.get(Some(&sat.bearer), &second).await;
    assert_eq!(ids(&json_of(&one)), [a.to_string()]);
    assert_eq!(ids(&json_of(&two)), [b.to_string(), c.to_string()]);
}

// Scenario: 1,000 件を超える期間はカーソルで読み、次のページのあるレスポンスは 1,000 件ちょうど
#[tokio::test]
async fn st45_read_pages_of_exactly_1000_with_a_cursor() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.events(&source, "2026-11-10T00:00:00+09:00", 2345).await;

    let base = day_uri("location");
    let mut cursor: Option<String> = None;
    let mut sizes = Vec::new();
    let mut all = Vec::new();
    let mut times = Vec::new();
    loop {
        let uri = match &cursor {
            Some(c) => format!("{base}&cursor={c}"),
            None => base.clone(),
        };
        let (status, body) = w.get(Some(&sat.bearer), &uri).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let body = json_of(&body);
        sizes.push(body["records"].as_array().unwrap().len());
        all.extend(ids(&body));
        times.extend(
            body["records"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r["event_time"].as_str().unwrap().to_owned()),
        );
        match body["next_cursor"].as_str() {
            Some(next) => cursor = Some(next.to_owned()),
            None => break,
        }
        assert!(sizes.len() < 10, "終わらない");
    }
    assert_eq!(sizes, [1000, 1000, 345]);
    assert_eq!(all.len(), 2345);
    let unique: std::collections::BTreeSet<_> = all.iter().collect();
    assert_eq!(unique.len(), 2345, "同じ識別子が 2 回返った");
    assert!(
        times.windows(2).all(|w| w[0] <= w[1]),
        "出来事の時刻の順でない"
    );
}

// Scenario: ページの区切りの直前で承認を取り消すと、カーソルを付けたリクエストは拒否される
#[tokio::test]
async fn st45_read_revoking_between_pages_refuses_the_cursor() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.events(&source, "2026-11-10T00:00:00+09:00", 1500).await;

    let (_, body) = w.day(&sat, "location").await;
    let cursor = json_of(&body)["next_cursor"].as_str().unwrap().to_owned();
    w.revoke(&sat, "location").await;
    let (status, body) = w
        .get(
            Some(&sat.bearer),
            &format!("{}&cursor={cursor}", day_uri("location")),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(error_of(&body), json!({"error": "not_approved"}));
}

// Scenario: パラメータが足りない・期間が逆のリクエストは invalid_query で拒否される
#[tokio::test]
async fn st45_read_bad_parameters_are_invalid_query() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;

    let from = "2026-11-10T00:00:00Z";
    let to = "2026-11-11T00:00:00Z";
    for uri in [
        format!("/satellite/v1/records?kind=location&from={from}"),
        format!("/satellite/v1/records?kind=location&from=2026-11-10T00:00:00&to={to}"),
        uri("location", from, from),
        uri("location", to, from),
        format!("/satellite/v1/records?from={from}&to={to}"),
        format!("/satellite/v1/records?kind=location&kind=stay&from={from}&to={to}"),
    ] {
        let (status, body) = w.get(Some(&sat.bearer), &uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}: {body}");
        assert_eq!(body, r#"{"error":"invalid_query"}"#, "{uri}");
    }
}

// Scenario: 知らない種類と欄だけの種類は承認より先に拒否される
#[tokio::test]
async fn st45_read_unknown_and_field_only_kinds_are_refused_before_approval() {
    let w = World::new().await;
    let sat = w.satellite().await;
    let (status, body) = w.day(&sat, "wellness").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error_of(&body), json!({"error": "unknown_kind"}));
    let (status, body) = w.day(&sat, "photo-location").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error_of(&body), json!({"error": "field_only_kind"}));
}

// Scenario: 読む承認の無い種類は not_approved で拒否され、件数も返らない
#[tokio::test]
async fn st45_read_unapproved_kind_is_refused_without_a_count() {
    let w = World::new().await;
    let sat = w.satellite().await;
    let source = w.source("location").await;
    for i in 0..5 {
        w.event(&source, &format!("2026-11-10T0{i}:00:00+09:00"), json!({}))
            .await;
    }
    for kind in ["location", "unclassified"] {
        let (status, body) = w.day(&sat, kind).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{kind}");
        assert_eq!(body, r#"{"error":"not_approved"}"#, "{kind}");
    }
}

// Scenario: 別のリクエストのカーソルを渡すと invalid_cursor で拒否される
#[tokio::test]
async fn st45_read_cursor_of_another_request_is_invalid_cursor() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    w.approve(&sat, "stay").await;
    let source = w.source("location").await;
    w.events(&source, "2026-11-10T00:00:00+09:00", 1001).await;

    let (_, body) = w.day(&sat, "location").await;
    let cursor = json_of(&body)["next_cursor"].as_str().unwrap().to_owned();
    for uri in [
        format!("{}&cursor={cursor}", day_uri("stay")),
        format!("{}&cursor=abc", day_uri("location")),
        format!("{}&cursor=", day_uri("location")),
    ] {
        let (status, body) = w.get(Some(&sat.bearer), &uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(error_of(&body), json!({"error": "invalid_cursor"}), "{uri}");
    }
}

// Scenario: 知らない名前のクエリパラメータは無視される
#[tokio::test]
async fn st45_read_unknown_query_parameters_are_ignored() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T09:00:00+09:00", json!({"lat": 1.0}))
        .await;
    w.event(&source, "2026-11-10T10:00:00+09:00", json!({"lat": 2.0}))
        .await;

    let (status, body) = w
        .get(
            Some(&sat.bearer),
            &format!("{}&limit=1&fields=id", day_uri("location")),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let body = json_of(&body);
    let records = body["records"].as_array().unwrap();
    assert_eq!(records.len(), 2);
    for record in records {
        assert!(record.as_object().unwrap().len() > 1, "{record}");
    }
}

// Scenario: 印の無い重複の行は、まとめずにどちらも返る
#[tokio::test]
async fn st45_read_unmarked_duplicate_rows_are_both_returned() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "browser-history").await;
    let source = w.source("browser-history").await;
    let visit = json!({"url": "https://example.test/a"});
    let one = w
        .event_with(
            &source,
            "2026-11-10T09:00:00+09:00",
            None,
            visit.clone(),
            "pc-1",
        )
        .await;
    let two = w
        .event_with(&source, "2026-11-10T09:00:00+09:00", None, visit, "pc-2")
        .await;

    let (status, body) = w.day(&sat, "browser-history").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut got = ids(&json_of(&body));
    got.sort();
    let mut want = vec![one.to_string(), two.to_string()];
    want.sort();
    assert_eq!(got, want);
}

// Scenario: 衛星でない資格情報では記録を読むエンドポイントは通らない
#[tokio::test]
async fn st45_read_non_satellite_credentials_do_not_pass() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T09:00:00Z", json!({})).await;
    let uri = uri("location", "2026-11-10T00:00:00Z", "2026-11-11T00:00:00Z");

    let (status, body) = w.get(Some(TOKEN), &uri).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body, r#"{"error":"not_satellite"}"#);

    let cookie = login(&w.app, &w.password).await;
    let res = router(w.app.clone())
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(&uri)
                .header(
                    header::COOKIE,
                    format!("{}={cookie}", web_session::COOKIE_NAME),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_string(res).await, r#"{"error":"not_satellite"}"#);

    let (status, body) = w.get(None, &uri).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body, r#"{"error":"unauthorized"}"#);
}

// Scenario: 承認した種類の記録だけが返り、承認していない種類は返らない
#[tokio::test]
async fn st45_read_only_approved_kind_records_are_returned() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let location = w.source("location").await;
    let stay = w.source("stay").await;
    let point = w
        .event(&location, "2026-11-10T09:00:00+09:00", json!({}))
        .await;
    let visit = w.event(&stay, "2026-11-10T09:00:00+09:00", json!({})).await;

    let (status, body) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids(&json_of(&body)), [point.to_string()]);
    let (status, body) = w.day(&sat, "stay").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(error_of(&body), json!({"error": "not_approved"}));
    assert!(!body.contains(&visit.to_string()));
}

// Scenario: 承認を取り消すと、次のリクエストから返らない
#[tokio::test]
async fn st45_read_revoked_approval_stops_the_next_request() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;

    let (status, _) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK);
    w.revoke(&sat, "location").await;
    let (status, body) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(error_of(&body), json!({"error": "not_approved"}));
}

// Scenario: 種類を選び直した製品の記録は、選び直した後の種類の承認で返る
#[tokio::test]
async fn st45_read_reassigned_product_follows_its_new_kind() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "browser-history").await;
    let shopping = w.source("search-watch").await;
    let a = w
        .event(&shopping, "2026-11-10T09:00:00+09:00", json!({}))
        .await;
    let b = w
        .event(&shopping, "2026-11-10T10:00:00+09:00", json!({}))
        .await;

    let (status, body) = w.day(&sat, "browser-history").await;
    assert_eq!(status, StatusCode::OK);
    assert!(ids(&json_of(&body)).is_empty());
    w.set_kind(&shopping, "browser-history").await;
    let (_, body) = w.day(&sat, "browser-history").await;
    assert_eq!(ids(&json_of(&body)), [a.to_string(), b.to_string()]);
}

// Scenario: 外部 AI は最初の承認に無い種類を読めない
#[tokio::test]
async fn st45_read_external_ai_cannot_read_kinds_outside_its_first_approval() {
    let w = World::new().await;
    let external = w.builtin("ashiato.ai-external").await;
    let watch = w.source("search-watch").await;
    let feeling = w.source("subjective").await;
    w.event(&watch, "2026-11-10T09:00:00+09:00", json!({}))
        .await;
    w.event(
        &feeling,
        "2026-11-10T09:00:00+09:00",
        json!({"note": "ひとこと"}),
    )
    .await;

    for kind in ["search-watch", "subjective"] {
        let (status, body) = w.day(&external, kind).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{kind}");
        assert_eq!(error_of(&body), json!({"error": "not_approved"}), "{kind}");
    }
}

// Scenario: 衛星の資格情報では主観の内部の API は通らない
#[tokio::test]
async fn st45_read_satellite_credential_cannot_reach_internal_subjective_api() {
    let w = World::new().await;
    let local = w.builtin("ashiato.ai-local").await;
    let feeling = w.source("subjective").await;
    w.event(
        &feeling,
        "2026-11-10T09:00:00+09:00",
        json!({"note": "ひとこと"}),
    )
    .await;

    for path in [
        "/feelings?from=2026-11-10T00:00:00Z&to=2026-11-11T00:00:00Z",
        "/feelings/reminder",
    ] {
        let (status, body) = w.get(Some(&local.bearer), path).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(body, "forbidden", "{path}");
        assert!(!body.contains("ひとこと"));
    }
}

// Scenario: 記録を読むエンドポイントへのリクエストは、返したステータスのとおりに 1 リクエスト 1 行で残る
#[tokio::test]
async fn st45_read_each_request_leaves_one_access_row_with_its_status() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;

    w.day(&sat, "location").await;
    w.day(&sat, "stay").await;
    w.get(
        Some(&sat.bearer),
        &format!("/satellite/v1/records?kind=location&from=2026-11-10T00:00:00{JST}"),
    )
    .await;

    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, String, i16, Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT route, method, outcome, status, satellite_id, satellite_credential_id
           FROM core.access_log WHERE route = '/satellite/v1/records' ORDER BY at",
    )
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    let got: Vec<(&str, i16)> = rows.iter().map(|r| (r.2.as_str(), r.3)).collect();
    assert_eq!(got, [("ok", 200), ("forbidden", 403), ("ok", 400)]);
    for row in &rows {
        assert_eq!(row.1, "GET");
        assert_eq!(row.4, Some(sat.id));
        assert_eq!(row.5, Some(sat.credential));
    }
    let texts: Vec<String> = sqlx::query_scalar(
        "SELECT a::text FROM core.access_log a WHERE route = '/satellite/v1/records'",
    )
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    for text in texts {
        for leaked in ["location", "stay", "2026-11", "cursor"] {
            assert!(!text.contains(leaked), "{leaked}: {text}");
        }
    }
    // 台帳のリクエストの行も 1 リクエスト 1 行
    let results = w.request_results(&sat).await;
    assert_eq!(
        results,
        [
            ("ok".to_owned(), 1),
            ("not_approved".to_owned(), 0),
            ("invalid_query".to_owned(), 0)
        ]
    );
}

/// どの行も書けない読み出しの記録（試験の材料）。
struct Unwritable;

impl AccessSink for Unwritable {
    fn record(&self, _: AccessEntry) -> AccessFuture {
        Box::pin(async { Err(sqlx::Error::PoolClosed) })
    }

    fn record_in_tx<'a>(
        &'a self,
        _: &'a mut sqlx::PgConnection,
        _: AccessEntry,
    ) -> AccessTxFuture<'a> {
        Box::pin(async { Err(sqlx::Error::PoolClosed) })
    }
}

// Scenario: 読み出しの記録に書けないときは、記録を読むエンドポイントは記録を返さず、台帳に結果 internal の行が残る
#[tokio::test]
async fn st45_read_unwritable_access_log_returns_no_records_and_leaves_an_internal_row() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    let id = w
        .event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;

    let app = w.app.clone().with_access_sink(Unwritable);
    let (status, body) = w
        .get_with(&app, Some(&sat.bearer), &day_uri("location"))
        .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body, r#"{"error":"internal"}"#);
    assert!(!body.contains(&id.to_string()));
    assert_eq!(w.request_results(&sat).await, [("internal".to_owned(), 0)]);
    let records: i64 = sqlx::query_scalar("SELECT count(*) FROM core.satellite_read_record")
        .fetch_one(&w.db.owner)
        .await
        .unwrap();
    assert_eq!(records, 0, "返さなかった記録の行が残った");
}

/// D26: 衛星向けのハンドラは素の記録の表も台帳も自分では読まない。読む経路は `read_page` だけ。
#[test]
fn st45_read_handler_source_never_touches_the_raw_event_table() {
    let source = include_str!("satellite_api.rs");
    for banned in ["core.event", "core.satellite_read_"] {
        assert!(
            !source.contains(banned),
            "satellite_api.rs に {banned} がある。記録を渡す経路は read_page だけ（design D26）"
        );
    }
    assert!(source.contains("satellite_read::read_page"));
}

/// 本文は記録のバイト列を整形し直さずに埋める。本文から切り出したバイト列の SHA-256 が、
/// 台帳に書くハッシュの元（`Page::records`）と同じになる（D6）。
#[test]
fn st45_read_body_embeds_record_bytes_verbatim() {
    use sha2::{Digest as _, Sha256};
    // 整形し直されると変わる形（空白・キーの並び）をわざと使う
    let first = br#"{"z": 1,  "a":[1, 2]}"#.to_vec();
    let second = br#"{"id":"x"}"#.to_vec();
    let page = crate::satellite_read::Page {
        records: vec![first.clone(), second.clone()],
        next_cursor: Some("abc_-".into()),
    };
    let body = page.body();
    let text = std::str::from_utf8(&body).unwrap();
    let v: Value = serde_json::from_str(text).unwrap();
    assert_eq!(v["next_cursor"], "abc_-");
    let head = br#"{"records":["#.len();
    assert_eq!(&body[head..head + first.len()], first.as_slice());
    let second_at = head + first.len() + 1;
    let cut = &body[second_at..second_at + second.len()];
    assert_eq!(cut, second.as_slice());
    assert_eq!(Sha256::digest(cut), Sha256::digest(&second));
}

/// 秒の小数が 7 桁以上の `from`・`to` でも、次のページのカーソルが同じリクエストに一致する（review/code.md R7）。
#[tokio::test]
async fn st45_read_cursor_matches_from_and_to_with_more_than_six_fractional_digits() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.events(&source, "2026-11-10T00:00:01+09:00", 1001).await;

    let base = uri(
        "location",
        &format!("2026-11-10T00:00:00.0000001{JST}"),
        &format!("2026-11-11T00:00:00.123456789{JST}"),
    );
    let (status, body) = w.get(Some(&sat.bearer), &base).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let first = json_of(&body);
    assert_eq!(first["records"].as_array().unwrap().len(), 1000);
    let cursor = first["next_cursor"].as_str().unwrap().to_owned();
    let (status, body) = w
        .get(Some(&sat.bearer), &format!("{base}&cursor={cursor}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(json_of(&body)["records"].as_array().unwrap().len(), 1);
}

/// 秒の小数が 7 桁以上の `from`・`to` でも、期間は「from 以上 to 未満」のまま（マイクロ秒へ切り捨てて
/// 期間の外の記録を返したり、順序の正しい期間を断ったりしない。review/code.md R19）。
#[tokio::test]
async fn st45_read_period_with_more_than_six_fractional_digits_stays_half_open() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    let id = w
        .event(&source, "2026-11-10T09:00:00.000000+09:00", json!({}))
        .await;
    let at = |frac: &str| format!("2026-11-10T09:00:00.{frac}{JST}");

    // to は記録より 0.5µs 後 → 記録は to 未満なので返る（切り捨てると to = 記録の時刻になり落ちる）
    let (status, body) = w
        .get(
            Some(&sat.bearer),
            &uri(
                "location",
                &format!("2026-11-10T00:00:00{JST}"),
                &at("0000005"),
            ),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(ids(&json_of(&body)), [id.to_string()]);

    // from は記録より 0.5µs 後 → 記録は from より前なので返らない（切り捨てると from = 記録の時刻になり返る）
    let (status, body) = w
        .get(
            Some(&sat.bearer),
            &uri(
                "location",
                &at("0000005"),
                &format!("2026-11-11T00:00:00{JST}"),
            ),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(ids(&json_of(&body)).is_empty(), "{body}");

    // 同じマイクロ秒の中で from < to → 順序は正しいので断らない（その間に記録は無い）
    let (status, body) = w
        .get(
            Some(&sat.bearer),
            &uri("location", &at("0000001"), &at("0000009")),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(ids(&json_of(&body)).is_empty(), "{body}");
}

/// HEAD は GET のハンドラへ回らず 405 で断られ、台帳に行を残さない（本文を送らない読みを、返したと残さない。review/code.md R8）。
#[tokio::test]
async fn st45_read_head_is_refused_and_leaves_no_ledger_row() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;

    let res = router(w.app.clone())
        .oneshot(request(
            &Method::HEAD,
            &day_uri("location"),
            Some(&sat.bearer),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert!(w.request_results(&sat).await.is_empty());
    let records: i64 = sqlx::query_scalar("SELECT count(*) FROM core.satellite_read_record")
        .fetch_one(&w.db.owner)
        .await
        .unwrap();
    assert_eq!(records, 0);
    // 断りは middleware が読み出しの記録に残す（ほかの契約に無いメソッドと同じ）
    let rows: Vec<(String, i16)> = sqlx::query_as(
        "SELECT method, status FROM core.access_log
          WHERE satellite_id = $1 AND route = '/satellite/v1/records'",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(rows, [("HEAD".to_owned(), 405)]);
}

/// 台帳の行の利用者は、読んだ記録の持ち主（承認の行の利用者）。承認を引く前の断りは 1 人の利用者の番号（review/code.md R9）。
#[tokio::test]
async fn st45_read_ledger_rows_carry_the_user_of_the_approval() {
    let w = World::new().await;
    let sat = w.satellite().await;
    let owner = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO core.satellite_approval (id, user_id, satellite_id, kind_id, direction, granted_at)
         SELECT gen_random_uuid(), $1, $2, k.id, 'read', now() FROM core.data_kind k WHERE k.name = 'location'",
    )
    .bind(owner)
    .bind(sat.id)
    .execute(&w.db.owner)
    .await
    .unwrap();
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;

    let (status, body) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, _) = w.day(&sat, "no-such-kind").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let requests: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT result, user_id FROM core.satellite_read_request WHERE satellite_id = $1 ORDER BY seq",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(
        requests,
        [
            ("ok".to_owned(), owner),
            ("unknown_kind".to_owned(), Uuid::nil())
        ]
    );
    let records: Vec<Uuid> = sqlx::query_scalar(
        "SELECT c.user_id FROM core.satellite_read_record c
           JOIN core.satellite_read_request r ON r.seq = c.request_seq
          WHERE r.satellite_id = $1",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(records, [owner]);
}

/// `record` だけを差し替えた偽の書く口（書けない）。`record_in_tx` は既定のまま。
struct RecordOnlyFailing;

impl AccessSink for RecordOnlyFailing {
    fn record(&self, _: AccessEntry) -> AccessFuture {
        Box::pin(async { Err(sqlx::Error::PoolClosed) })
    }
}

/// `record` だけを差し替えた書く口も、記録を返す口で効く（既定の `record_in_tx` が `record` へ回る。review/code.md R13）。
#[tokio::test]
async fn st45_read_sink_overriding_only_record_also_governs_the_records_route() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    let id = w
        .event(&source, "2026-11-10T09:00:00+09:00", json!({}))
        .await;

    let app = w.app.clone().with_access_sink(RecordOnlyFailing);
    let (status, body) = w
        .get_with(&app, Some(&sat.bearer), &day_uri("location"))
        .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(!body.contains(&id.to_string()));
    assert_eq!(w.request_results(&sat).await, [("internal".to_owned(), 0)]);
}
