// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星向けの API の契約（ST42 / design D1・D2・D5・D7・D8）。内部の口の契約（[`crate::ApiDoc`]）とは別に生成する。
//!
//! 版は製品の版と別に数え、`docs/satellite-api/versions.json` から入れる。

use anyhow::Context as _;
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse as _, Response},
    Json,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi as _};

use crate::web_session::Caller;
use crate::{decided, internal_at, App, Authn};

/// 版の一覧の正本（組み立ての時に埋め込む。D8）。
const VERSIONS_JSON: &str = include_str!("../../../docs/satellite-api/versions.json");

/// 版の一覧の 1 項目。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ApiVersion {
    /// 大きい版（道の `v<大きい版>`）。
    pub major: u32,
    /// `<大きい版>.<小さい版>`。契約の `info.version`。
    pub version: String,
    /// 外す日。置いていなければ `None`。
    pub sunset: Option<NaiveDate>,
    /// 本人に知らせる画面の Requirement の名前。
    pub notice: Option<String>,
}

/// 受ける版の一覧。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ApiVersions {
    pub versions: Vec<ApiVersion>,
}

impl ApiVersions {
    /// 版の一覧の JSON を読む。
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }

    /// 組み立てに埋め込んだ一覧。読めない一覧は試験（`st42_contract_`）が落とすので、ここでは落ちない。
    #[allow(clippy::expect_used)]
    pub fn embedded() -> Self {
        Self::parse(VERSIONS_JSON).expect("docs/satellite-api/versions.json が版の一覧の形でない")
    }
}

/// 衛星向けの道（`/satellite` そのものか `/satellite/` で始まる経路）か。
/// 衛星の管理の口（`/satellites…`）は内部の口なので含まない（D5・D13）。
pub(crate) fn is_satellite_path(route: &str) -> bool {
    route
        .strip_prefix("/satellite")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// 衛星向けの道の断りの応答（`application/json` の `{"error": <種別>}`。D5）。
pub(crate) fn refusal(status: StatusCode, error: &str) -> Response {
    let body = SatelliteRefusal {
        error: error.to_owned(),
    };
    (status, Json(body)).into_response()
}

/// 衛星向けの口の断りの本文。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct SatelliteRefusal {
    /// 断りの種別。版 1 の値は `unauthorized`（401。資格情報が無いか認められない）・
    /// `not_satellite`（403。衛星の資格情報でない）・`unsupported_version`（404。受けていない版）・
    /// `not_found`（404。契約に無い道）・`method_not_allowed`（405。契約に無いメソッド）・
    /// `internal`（500。サーバの中の失敗。読み出しの記録に書けないときなど）。知らない値は状態の番号で扱う。
    pub error: String,
}

/// 確かめる口の応答。衛星自身と受ける版のほかは返さない。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct SatelliteMe {
    /// 求めた衛星自身。
    pub satellite: SatelliteIdentity,
    /// サーバが受ける衛星向けの API の版。
    pub api_versions: Vec<ServedVersion>,
}

/// 衛星の識別子と名前。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct SatelliteIdentity {
    /// 登録した識別子。
    pub id: String,
    /// 登録した名前。
    pub name: String,
}

/// サーバが受ける版の 1 つ。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ServedVersion {
    /// `<大きい版>.<小さい版>`。
    pub version: String,
    /// 外す日（`YYYY-MM-DD`）。置いていなければ `null`。
    #[schema(required = true)]
    pub sunset: Option<NaiveDate>,
}

/// 確かめる口。衛星が、資格情報を設定できたかと、サーバが受ける版を確かめる。
#[utoipa::path(get, path = "/satellite/v1/me",
    responses(
        (status = 200, description = "求めた衛星自身と、受ける版の一覧", body = SatelliteMe),
        (status = 401, description = "資格情報が無いか認められない（`unauthorized`）", body = SatelliteRefusal),
        (status = 403, description = "衛星の資格情報でない（`not_satellite`）", body = SatelliteRefusal),
    ))]
pub(crate) async fn me_get(State(app): State<App>, headers: HeaderMap) -> Response {
    // 断りは読み出しの記録の middleware が先に返す。ここは同じ判定を読んで、衛星の番号を得る
    let satellite = match decided(&app, &headers).await {
        Authn::Decided(Some(Caller::Satellite { satellite, .. })) => satellite,
        Authn::Decided(Some(_)) => return refusal(StatusCode::FORBIDDEN, "not_satellite"),
        Authn::Decided(None) => return refusal(StatusCode::UNAUTHORIZED, "unauthorized"),
        Authn::LookupFailed => return refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    let row: Result<Option<(String, String)>, sqlx::Error> = sqlx::query_as(
        "SELECT identifier, name FROM core.satellite WHERE id = $1 AND removed_at IS NULL",
    )
    .bind(satellite)
    .fetch_optional(&app.pool)
    .await;
    match row {
        Ok(Some((id, name))) => Json(SatelliteMe {
            satellite: SatelliteIdentity { id, name },
            api_versions: app
                .satellite_versions()
                .versions
                .iter()
                .map(|v| ServedVersion {
                    version: v.version.clone(),
                    sunset: v.sunset,
                })
                .collect(),
        })
        .into_response(),
        // 判定の後に外された衛星は、資格情報が認められないのと同じに扱う
        Ok(None) => refusal(StatusCode::UNAUTHORIZED, "unauthorized"),
        Err(e) => {
            internal_at("satellite_api.me", e);
            refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal")
        }
    }
}

/// 衛星の資格情報の渡し方（securitySchemes）の名前。
const CREDENTIAL_SCHEME: &str = "satellite_credential";

struct CredentialScheme;

impl Modify for CredentialScheme {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let scheme = HttpBuilder::new()
            .scheme(HttpAuthScheme::Bearer)
            .description(Some(
                "衛星の資格情報。`Authorization: Bearer ashsat_<識別子>_<乱数>` の見出しを付ける。",
            ))
            .build();
        openapi
            .components
            .get_or_insert_with(Default::default)
            .add_security_scheme(CREDENTIAL_SCHEME, SecurityScheme::Http(scheme));
    }
}

/// 衛星向けの契約。**コードから生成する**。許諾は本体と違い Apache-2.0（D2・扉 #31）。
/// `info.version` はここでは決めない。[`contract`] が版の一覧から入れる。
#[derive(Debug, utoipa::OpenApi)]
#[openapi(
    paths(me_get),
    components(schemas(SatelliteRefusal, SatelliteMe, SatelliteIdentity, ServedVersion)),
    modifiers(&CredentialScheme),
    security(("satellite_credential" = [])),
    info(
        title = "ashiato 衛星向け API",
        description = "衛星が使う口の契約。本体の収集アプリと画面のための内部の口は載せない。",
        license(name = "Apache-2.0", identifier = "Apache-2.0")
    )
)]
pub struct SatelliteApiDoc;

/// 大きい版 `major` の契約を作る。版の一覧に無い版は作らない。
pub fn contract(versions: &ApiVersions, major: u32) -> anyhow::Result<utoipa::openapi::OpenApi> {
    let version = versions
        .versions
        .iter()
        .find(|version| version.major == major)
        .with_context(|| format!("版の一覧に大きい版 {major} が無い"))?;
    let mut document = SatelliteApiDoc::openapi();
    document.info.version.clone_from(&version.version);
    Ok(document)
}
