// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 成功条件 2 の 10 問ごとの収集状況（ST27 / D11（仮））。

use std::collections::HashMap;

use axum::{extract::State, http::StatusCode, response::IntoResponse, Json};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{internal_at, App};

pub const WINDOW_DAYS: i64 = 365;

const QUESTIONS: &[(&str, &[&str])] = &[
    ("QS-1", &["stay", "place", "subjective"]),
    ("QS-2", &["subjective", "stay", "app-usage", "person"]),
    ("QS-3", &["stay", "place", "subjective"]),
    ("QS-4", &["stay", "place", "subjective", "photo"]),
    ("QS-5", &["subjective", "stay"]),
    ("QS-6", &["person", "subjective"]),
    (
        "QS-7",
        &["app-usage", "window", "browser-history", "subjective"],
    ),
    (
        "QS-8",
        &[
            "location",
            "stay",
            "app-usage",
            "window",
            "browser-history",
            "subjective",
        ],
    ),
    ("QS-9", &["health", "subjective"]),
    (
        "QS-10",
        &["app-usage", "browser-history", "stay", "subjective"],
    ),
];

#[derive(Debug, Serialize, ToSchema)]
pub struct QuestionSet {
    pub window_days: i64,
    pub questions: Vec<Question>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Question {
    pub id: &'static str,
    pub kinds: Vec<QuestionKind>,
    pub complete: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct QuestionKind {
    pub kind: &'static str,
    pub collected: bool,
    pub approved: Approval,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Approval {
    pub external_ai: bool,
    pub local_ai: bool,
}

struct KindState {
    collected: bool,
    external_ai: bool,
    local_ai: bool,
}

async fn kind_state(pool: &sqlx::PgPool, kind: &str) -> Result<KindState, sqlx::Error> {
    sqlx::query_as::<_, (bool, bool, bool)>(
        "SELECT
           EXISTS (
             SELECT 1
               FROM core.event e
               JOIN core.source s ON s.logical_source = e.logical_source
              WHERE s.kind_id = (SELECT id FROM core.data_kind WHERE name = $1)
                AND e.user_id = '00000000-0000-0000-0000-000000000000'
                AND e.deleted_at IS NULL
                AND ($1 = 'place' OR e.event_time >= now() - $2::bigint * interval '1 day')
           ),
           EXISTS (
             SELECT 1
               FROM core.satellite_approval a
               JOIN core.data_kind k ON k.id = a.kind_id
               JOIN core.satellite s ON s.id = a.satellite_id
              WHERE k.name = $1 AND s.identifier = 'ashiato.ai-external'
                AND s.removed_at IS NULL AND a.direction = 'read' AND a.revoked_at IS NULL
           ),
           EXISTS (
             SELECT 1
               FROM core.satellite_approval a
               JOIN core.data_kind k ON k.id = a.kind_id
               JOIN core.satellite s ON s.id = a.satellite_id
              WHERE k.name = $1 AND s.identifier = 'ashiato.ai-local'
                AND s.removed_at IS NULL AND a.direction = 'read' AND a.revoked_at IS NULL
           )",
    )
    .bind(kind)
    .bind(WINDOW_DAYS)
    .fetch_one(pool)
    .await
    .map(|(collected, external_ai, local_ai)| KindState {
        collected,
        external_ai,
        local_ai,
    })
}

/// 画面のログインの印だけで読む本体内部の判定（衛星向けの契約には載せない）。
#[utoipa::path(get, path = "/question-set", operation_id = "question_set_get",
    responses((status = 200, body = QuestionSet), (status = 401), (status = 500)))]
pub async fn get(State(app): State<App>) -> impl IntoResponse {
    let mut states = HashMap::new();
    for kind in QUESTIONS
        .iter()
        .flat_map(|(_, kinds)| kinds.iter())
        .copied()
    {
        if !states.contains_key(kind) {
            match kind_state(&app.pool, kind).await {
                Ok(state) => {
                    states.insert(kind, state);
                }
                Err(error) => return internal_at("question_set.read", error).into_response(),
            }
        }
    }

    let questions = QUESTIONS
        .iter()
        .map(|(id, kinds)| {
            let kinds = kinds
                .iter()
                .map(|kind| {
                    let state = &states[*kind];
                    QuestionKind {
                        kind,
                        collected: state.collected,
                        approved: Approval {
                            external_ai: state.external_ai,
                            local_ai: state.local_ai,
                        },
                    }
                })
                .collect::<Vec<_>>();
            Question {
                id,
                complete: kinds.iter().all(|kind| kind.collected),
                kinds,
            }
        })
        .collect();

    (
        StatusCode::OK,
        Json(QuestionSet {
            window_days: WINDOW_DAYS,
            questions,
        }),
    )
        .into_response()
}
