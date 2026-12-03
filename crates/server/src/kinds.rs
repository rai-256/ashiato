// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 種類の登録簿の読み出し（ST38 / design D1・D2・D6・D14）。**画面のログインでだけ**通る。
//! 種類は番号で指し、名前は衛星向けの契約の版 1 に固まる。ここは読むだけ（選び直しの口は別の Task）。

use axum::{extract::State, Json};
use serde::Serialize;

use crate::satellite_admin::{web_session_only, Refusal};
use crate::{internal_at, App};

/// 種類に属する論理ソース 1 本。`reassignable` はマイアクティビティの製品だけが真（D2）。
#[derive(Debug, Serialize, PartialEq, Eq, utoipa::ToSchema)]
pub struct KindSource {
    pub logical_source: String,
    pub display_name: String,
    pub reassignable: bool,
}

/// 種類に属する欄 1 つ（欄の表の行）。`source` は論理ソースの名前の形（`*` で終わる前置きもある。D20）。
#[derive(Debug, Serialize, PartialEq, Eq, utoipa::ToSchema)]
pub struct KindField {
    pub source: String,
    pub part: String,
    pub path: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct KindOut {
    pub name: String,
    pub display_name: String,
    pub field_only: bool,
    pub sources: Vec<KindSource>,
    pub fields: Vec<KindField>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct KindsOut {
    pub kinds: Vec<KindOut>,
}

/// マイアクティビティの製品の論理ソースだけが、本人が種類を選び直せる（D2）。
pub(crate) const REASSIGNABLE_PREFIX: &str = "c03-myactivity-";

/// 種類の一覧（番号の順）。論理ソースは名前の順、欄は欄の表の番号の順。
pub async fn load(pool: &sqlx::PgPool) -> Result<Vec<KindOut>, sqlx::Error> {
    let kinds: Vec<(i16, String, String, bool)> =
        sqlx::query_as("SELECT id, name, display_name, field_only FROM core.data_kind ORDER BY id")
            .fetch_all(pool)
            .await?;
    let sources: Vec<(i16, String, String)> = sqlx::query_as(
        "SELECT kind_id, logical_source, display_name FROM core.source ORDER BY logical_source",
    )
    .fetch_all(pool)
    .await?;
    let fields: Vec<(i16, String, String, String)> = sqlx::query_as(
        "SELECT field_kind_id, source_pattern, part, path FROM core.kind_field ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    Ok(kinds
        .into_iter()
        .map(|(id, name, display_name, field_only)| KindOut {
            name,
            display_name,
            field_only,
            sources: sources
                .iter()
                .filter(|s| s.0 == id)
                .map(|s| KindSource {
                    reassignable: s.1.starts_with(REASSIGNABLE_PREFIX),
                    logical_source: s.1.clone(),
                    display_name: s.2.clone(),
                })
                .collect(),
            fields: fields
                .iter()
                .filter(|f| f.0 == id)
                .map(|f| KindField {
                    source: f.1.clone(),
                    part: f.2.clone(),
                    path: f.3.clone(),
                })
                .collect(),
        })
        .collect())
}

/// 種類の登録簿（種類・属する論理ソース・属する欄）。
#[utoipa::path(get, path = "/kinds",
    responses((status = 200, body = KindsOut), (status = 401), (status = 403), (status = 500)))]
pub async fn kinds_get(
    State(app): State<App>,
    headers: axum::http::HeaderMap,
) -> Result<Json<KindsOut>, Refusal> {
    web_session_only(&app, &headers).await?;
    let kinds = load(&app.pool).await.map_err(|e| {
        let (s, b) = internal_at("kinds.list", e);
        Refusal::Internal(s, b)
    })?;
    Ok(Json(KindsOut { kinds }))
}
