// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! AI の資格情報で衛星向けの API を読む試験（ST27 / D14）。
#![allow(clippy::unwrap_used)]

use axum::http::StatusCode;
use serde_json::Value;

use crate::ch38_stay_places_tests::{ok, register, stay_north, LAT, LON};
use crate::st45_read_tests::World;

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
