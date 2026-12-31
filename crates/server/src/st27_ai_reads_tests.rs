// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! AI の資格情報で衛星向けの API を読む試験（ST27 / D14）。
#![allow(clippy::unwrap_used)]

use axum::http::{header, Method, StatusCode};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use serde_json::{json, Value};
use tower::ServiceExt as _;
use uuid::Uuid;

use crate::ch38_stay_places_tests::{ok, register, stay_north, LAT, LON};
use crate::satellite_authn_tests::{body_string, login};
use crate::satellite_routes_tests::request;
use crate::st45_read_tests::{ids, uri, World};

const DAY: &str = "2026-11-05T00:00:00%2B09:00";
const NEXT_DAY: &str = "2026-11-06T00:00:00%2B09:00";

fn stay_places_uri() -> String {
    format!("/satellite/v1/stay-places?from={DAY}&to={NEXT_DAY}")
}

// Scenario: AI の資格情報で、自分が誰かを確かめるエンドポイントを読める
#[tokio::test]
async fn st27_ai_reads_me_with_external_and_local_credentials() {
    let w = World::new().await;
    let external = w.builtin("ashiato.ai-external").await;
    let local = w.builtin("ashiato.ai-local").await;

    for (sat, expected) in [
        (external, "ashiato.ai-external"),
        (local, "ashiato.ai-local"),
    ] {
        let (status, body) = w.get(Some(&sat.bearer), "/satellite/v1/me").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(body["satellite"]["id"], expected);
    }
}

// Scenario: AI の資格情報で、導いた結果のエンドポイントを読める
#[tokio::test]
async fn st27_ai_reads_derived_result_endpoints() {
    let w = World::new().await;
    let external = w.builtin("ashiato.ai-external").await;
    let cafe = register(&w, "カフェ", LAT, LON).await;
    stay_north(&w, "2026-11-05T09:00:00+09:00", 0.0).await;

    let stays = ok(&w, &external, &stay_places_uri()).await;
    assert_eq!(stays["stays"][0]["place_name"], "カフェ");

    let periods = ok(&w, &external, "/satellite/v1/place-periods").await;
    assert_eq!(periods["places"][0]["place_id"], cafe.to_string());
    assert_eq!(periods["places"][0]["first_day"], "2026-11-05");
}

// Scenario: AI の資格情報で導いた結果を読むと、台帳にエンドポイントごとの行が残る
#[tokio::test]
async fn st27_ai_reads_derived_result_endpoints_are_logged_separately() {
    let w = World::new().await;
    let external = w.builtin("ashiato.ai-external").await;
    register(&w, "カフェ", LAT, LON).await;
    stay_north(&w, "2026-11-05T09:00:00+09:00", 0.0).await;

    ok(&w, &external, &stay_places_uri()).await;
    ok(&w, &external, "/satellite/v1/place-periods").await;

    let endpoints: Vec<String> = sqlx::query_scalar(
        "SELECT endpoint FROM core.satellite_read_request
          WHERE satellite_id = $1 ORDER BY seq",
    )
    .bind(external.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(
        endpoints,
        [
            "/satellite/v1/stay-places".to_owned(),
            "/satellite/v1/place-periods".to_owned()
        ]
    );
}

// Scenario: 衛星の資格情報では、揃っているかのエンドポイントは通らない
#[tokio::test]
async fn st27_ai_reads_question_set_is_forbidden() {
    let w = World::new().await;

    for identifier in ["ashiato.ai-external", "ashiato.ai-local"] {
        let sat = w.builtin(identifier).await;
        let (status, body) = w.get(Some(&sat.bearer), "/question-set").await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{identifier}: {body}");
        assert_eq!(body, "forbidden", "{identifier}");
    }
}

/// 画面のログインで、内部の API を時刻 `now` に呼ぶ。
async fn as_web(
    w: &World,
    now: DateTime<Utc>,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> Value {
    let cookie = login(&w.app, &w.password).await;
    let mut req = request(&method, uri, None);
    req.headers_mut().insert(
        header::COOKIE,
        format!("{}={cookie}", crate::web_session::COOKIE_NAME)
            .parse()
            .unwrap(),
    );
    if let Some(body) = body {
        req.headers_mut()
            .insert(header::CONTENT_TYPE, "application/json".parse().unwrap());
        *req.body_mut() = body.to_string().into();
    }
    let res = crate::router(w.app.clone().at(now))
        .oneshot(req)
        .await
        .unwrap();
    let status = res.status();
    let body = body_string(res).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    serde_json::from_str(&body).unwrap()
}

/// `GET /question-set` で、位置が集まっていると出るか。
async fn location_collected(w: &World) -> bool {
    let body = as_web(w, Utc::now(), Method::GET, "/question-set", None).await;
    body["questions"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|q| q["kinds"].as_array().unwrap())
        .find(|k| k["kind"] == "location")
        .unwrap()["collected"]
        .as_bool()
        .unwrap()
}

// 収集を止めた事が後から伝わって隠した記録は、AI に渡さず、揃っているかの判定にも数えない（issue #612 との組み合わせ）。
// 止めない事になって戻れば、また渡る
#[tokio::test]
async fn st27_ai_reads_skip_records_hidden_by_a_pause() {
    let w = World::new().await;
    let sats = [
        w.builtin("ashiato.ai-external").await,
        w.builtin("ashiato.ai-local").await,
    ];
    let start = Utc::now() - Duration::days(2);
    let at =
        |hours: i64| (start + Duration::hours(hours)).to_rfc3339_opts(SecondsFormat::Millis, true);
    let event = w
        .event("c01-location", &at(1), json!({"lat": LAT, "lon": LON}))
        .await;
    let period = uri("location", &at(-1), &at(4));
    let op = |pause: Uuid, action: &str, kinds: Value, end: Value| {
        json!([{"id": Uuid::new_v4(), "user_id": Uuid::nil(), "pause_id": pause,
                "action": action, "kinds": kinds, "end_at": end}])
    };
    let pause = Uuid::new_v4();

    for (step, now, body, visible) in [
        ("止める前", start, None, true),
        (
            "止めた後",
            start,
            Some(op(pause, "start", json!(["location"]), json!(at(3)))),
            false,
        ),
        (
            "記録より前に再開した後",
            start + Duration::minutes(30),
            Some(op(pause, "resume", json!([]), Value::Null)),
            true,
        ),
    ] {
        if let Some(body) = body {
            let result = as_web(&w, now, Method::POST, "/pauses", Some(body)).await;
            assert_eq!(result[0]["accepted"], true, "{step}: {result}");
        }
        let want = if visible {
            vec![event.to_string()]
        } else {
            vec![]
        };
        for sat in &sats {
            assert_eq!(ids(&ok(&w, sat, &period).await), want, "{step}");
        }
        assert_eq!(location_collected(&w).await, visible, "{step}");
    }
}
