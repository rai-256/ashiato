// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星向けの API の契約（ST42 / design D1・D2・D5・D7・D8）。内部の口の契約（[`crate::ApiDoc`]）とは別に生成する。
//!
//! 版は製品の版と別に数え、`docs/satellite-api/versions.json` から入れる。

use anyhow::Context as _;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi as _};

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

/// 衛星向けの口の断りの本文（D5）。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct SatelliteRefusal {
    /// 断りの種別。版 1 の値は `unauthorized`（401。資格情報が無いか認められない）・
    /// `not_satellite`（403。衛星の資格情報でない）・`unsupported_version`（404。受けていない版）・
    /// `not_found`（404。契約に無い道）・`method_not_allowed`（405。契約に無いメソッド）・
    /// `internal`（500。サーバの中の失敗。読み出しの記録に書けないときなど）。知らない値は状態の番号で扱う。
    pub error: String,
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
    components(schemas(SatelliteRefusal)),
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
