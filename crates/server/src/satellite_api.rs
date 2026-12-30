// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星向けの API の契約（ST42 / design D1・D2・D5・D7・D8）。内部の口の契約（[`crate::ApiDoc`]）とは別に生成する。
//!
//! 版は製品の版と別に数え、`docs/satellite-api/versions.json` から入れる。

use anyhow::Context as _;
use axum::{
    body::Bytes,
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, Uri},
    middleware::Next,
    response::{IntoResponse as _, Response},
    Json,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi as _};

use crate::access_log::{via_of, AccessEntry, WrittenByHandler};
use crate::approvals::{self, DeclareError, KindState};
use crate::satellite_read::{self, Answer, RawQuery, RequestRow, SatelliteCaller, SatelliteRecord};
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

/// 受ける版の一覧。同じ大きい版が 2 回ある一覧は作れない（道と契約は先の項目だけを使うので、後の項目の外す日が効かない。
/// review/code.md R16）。検査は読む道（`Deserialize`）に寄せ、欄は外に出さないので、検査を通らない一覧は組み立てられない（R20）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "VersionList")]
pub struct ApiVersions {
    versions: Vec<ApiVersion>,
}

/// 検査の前の、読んだままの版の一覧。
#[derive(Deserialize)]
struct VersionList {
    versions: Vec<ApiVersion>,
}

impl TryFrom<VersionList> for ApiVersions {
    type Error = String;

    fn try_from(list: VersionList) -> Result<Self, Self::Error> {
        let mut seen = std::collections::BTreeSet::new();
        if let Some(twice) = list.versions.iter().find(|v| !seen.insert(v.major)) {
            return Err(format!("版の一覧に大きい版 {} が 2 回ある", twice.major));
        }
        Ok(Self {
            versions: list.versions,
        })
    }
}

impl ApiVersions {
    /// 版の一覧の JSON を読む。同じ大きい版が 2 回ある一覧は断る。
    pub fn parse(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json)
    }

    /// 一覧の版（書いた順）。
    pub fn versions(&self) -> &[ApiVersion] {
        &self.versions
    }

    /// 組み立てに埋め込んだ一覧。読めない一覧は試験（`st42_contract_`）が落とすので、ここでは落ちない。
    #[allow(clippy::expect_used)]
    pub fn embedded() -> Self {
        Self::parse(VERSIONS_JSON).expect("docs/satellite-api/versions.json が版の一覧の形でない")
    }

    /// `path` が指す、一覧の版。`/satellite/` の次の区切りが `v<大きい版>` と一字一句同じものだけ。
    fn of_path(&self, path: &str) -> Option<&ApiVersion> {
        let segment = path.strip_prefix("/satellite/")?.split('/').next()?;
        self.versions
            .iter()
            .find(|version| segment == format!("v{}", version.major))
    }

    /// 確かめる口と版の受け口が返す、受ける版の一覧。
    fn served(&self) -> Vec<ServedVersion> {
        self.versions
            .iter()
            .map(|v| ServedVersion {
                version: v.version.clone(),
                sunset: v.sunset,
            })
            .collect()
    }

    /// `path` が外す日を持つ版の道なら、`Sunset` の見出しの値（その日の 00:00 UTC の IMF-fixdate。D12）。
    fn sunset_header_for(&self, path: &str) -> Option<HeaderValue> {
        let date = self.of_path(path)?.sunset?;
        let value = date.format("%a, %d %b %Y 00:00:00 GMT").to_string();
        HeaderValue::from_str(&value).ok()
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
    /// `unknown_kind`（400。宣言か記録の読み出しが名指しした種類を知らない）・`invalid_origin`（400。書く宣言の分類が 3 つのどれでもない）・
    /// `invalid_body`（400。宣言の本文の形が合わない）・`builtin_satellite`（409。最初から登録されている AI は宣言できない）・
    /// `invalid_query`（400。記録の読み出しのパラメータが足りない・読めない・期間が逆）・
    /// `field_only_kind`（400。欄だけの種類は記録として読めない）・`not_approved`（403。読む承認の無い種類）・
    /// `invalid_cursor`（400。読めないか別のリクエストのカーソル）・
    /// `internal`（500。サーバの中の失敗。読み出しの記録に書けないときなど）。知らない値は状態の番号で扱う。
    pub error: String,
}

/// 受けていない版を呼ばれたときの断りの本文（404）。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct SatelliteUnsupportedVersion {
    /// 断りの種別。`unsupported_version`。
    pub error: String,
    /// サーバが受ける衛星向けの API の版。
    pub api_versions: Vec<ServedVersion>,
}

/// 版の受け口（`/satellite`・`/satellite/`・`/satellite/{*rest}`。D11）。字面の道に当たらない衛星向けの求めが届く。
/// 受ける版の中の道は `not_found`、そうでなければ受ける版の一覧つきの `unsupported_version`。
///
/// 資格情報の判定は読み出しの記録の middleware が先に済ませている。契約の口ではない。
pub(crate) async fn unmatched(State(app): State<App>, uri: Uri) -> Response {
    let versions = app.satellite_versions();
    if versions.of_path(uri.path()).is_some() {
        return refusal(StatusCode::NOT_FOUND, "not_found");
    }
    let body = SatelliteUnsupportedVersion {
        error: "unsupported_version".to_owned(),
        api_versions: versions.served(),
    };
    (StatusCode::NOT_FOUND, Json(body)).into_response()
}

/// 契約にある道へ、契約に無いメソッドで届いた求め（D11）。
pub(crate) async fn method_not_allowed() -> Response {
    refusal(StatusCode::METHOD_NOT_ALLOWED, "method_not_allowed")
}

/// 外す日を持つ版の道の応答に、見出し `Sunset` を付ける（D11・D12）。
/// 資格情報の断りにも付くように、読み出しの記録の middleware の外側に重ねる。
pub(crate) async fn sunset_header(State(app): State<App>, req: Request, next: Next) -> Response {
    let sunset = app.satellite_versions().sunset_header_for(req.uri().path());
    let mut response = next.run(req).await;
    if let Some(value) = sunset {
        response
            .headers_mut()
            .insert(HeaderName::from_static("sunset"), value);
    }
    response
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
        (status = 404, description = "この版を受けていない（`unsupported_version`。版を外した後など）",
            body = SatelliteUnsupportedVersion),
        (status = 405, description = "契約に無いメソッド（`method_not_allowed`）", body = SatelliteRefusal),
        (status = 500, description = "サーバの中の失敗（`internal`。読み出しの記録に書けないときなど）", body = SatelliteRefusal),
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
            api_versions: app.satellite_versions().served(),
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

/// 宣言と承認の今の状態。宣言ごとに 1 項目で、記録・件数・ほかの衛星・資格情報は持たない。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct DeclarationState {
    /// 宣言した種類と向きごとの今の状態（種類の番号・向きの順）。
    pub kinds: Vec<KindState>,
}

// 契約に載る形と `approvals::parse` が断る形を揃える（ほかの欄・項目の数の上限。review/code.md R11）。
/// 宣言の本文。`read` と `write` はどちらも省ける（省くと空の集まり）。ほかの欄は断る（`invalid_body`）。
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DeclarationBody {
    /// 読む種類の名前。`unclassified` は名指しできない。64 個まで。
    #[serde(default)]
    #[schema(max_items = 64)]
    pub read: Vec<String>,
    /// 書く種類と、その分類。64 個まで。
    #[serde(default)]
    #[schema(max_items = 64)]
    pub write: Vec<DeclaredWrite>,
}

/// 書く種類 1 つの宣言。`kind` と `origin` のほかの欄は断る（`invalid_body`）。
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DeclaredWrite {
    /// 種類の名前。
    pub kind: String,
    /// 分類。`collected`（収集した）・`authored`（本人が書いた）・`derived`（導いた）のどれか。
    pub origin: String,
}

/// 求めた衛星の番号。断りは読み出しの記録の middleware が先に返すので、ここは同じ判定を読む。
async fn caller_satellite(
    app: &App,
    headers: &HeaderMap,
) -> Result<uuid::Uuid, (StatusCode, &'static str)> {
    match decided(app, headers).await {
        Authn::Decided(Some(Caller::Satellite { satellite, .. })) => Ok(satellite),
        Authn::Decided(Some(_)) => Err((StatusCode::FORBIDDEN, "not_satellite")),
        Authn::Decided(None) => Err((StatusCode::UNAUTHORIZED, "unauthorized")),
        Authn::LookupFailed => Err((StatusCode::INTERNAL_SERVER_ERROR, "internal")),
    }
}

fn declaration_response(states: Vec<KindState>) -> Response {
    Json(DeclarationState { kinds: states }).into_response()
}

/// 宣言の口。衛星が、読む種類と書く種類（書く種類は分類つき）の集まりを送り、今の宣言をそれに置き換える。
/// 前と同じ宣言は何も変えない。宣言が増えた種類は承認待ちになり、本人が画面で承認する。
#[utoipa::path(put, path = "/satellite/v1/declaration",
    request_body = DeclarationBody,
    responses(
        (status = 200, description = "置き換えた後の宣言ごとの状態", body = DeclarationState),
        (status = 400, description = "知らない種類・未分類（`unknown_kind`）、分類が 3 つのどれでもない（`invalid_origin`）、形の合わない本文（`invalid_body`）。宣言は変わらない", body = SatelliteRefusal),
        (status = 401, description = "資格情報が無いか認められない（`unauthorized`）", body = SatelliteRefusal),
        (status = 403, description = "衛星の資格情報でない（`not_satellite`）", body = SatelliteRefusal),
        (status = 404, description = "この版を受けていない（`unsupported_version`）", body = SatelliteUnsupportedVersion),
        (status = 405, description = "契約に無いメソッド（`method_not_allowed`）", body = SatelliteRefusal),
        (status = 409, description = "最初から登録されている AI の資格情報（`builtin_satellite`）", body = SatelliteRefusal),
        (status = 500, description = "サーバの中の失敗（`internal`）", body = SatelliteRefusal),
    ))]
pub(crate) async fn declaration_put(
    State(app): State<App>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let satellite = match caller_satellite(&app, &headers).await {
        Ok(satellite) => satellite,
        Err((status, error)) => return refusal(status, error),
    };
    let declared = match approvals::parse(&body) {
        Ok(declared) => declared,
        Err(e) => return declare_refusal(e),
    };
    match approvals::replace(&app.pool, satellite, &declared, app.now()).await {
        Ok(states) => declaration_response(states),
        Err(e) => declare_refusal(e),
    }
}

fn declare_refusal(e: DeclareError) -> Response {
    match e {
        DeclareError::InvalidBody => refusal(StatusCode::BAD_REQUEST, "invalid_body"),
        DeclareError::UnknownKind => refusal(StatusCode::BAD_REQUEST, "unknown_kind"),
        DeclareError::InvalidOrigin => refusal(StatusCode::BAD_REQUEST, "invalid_origin"),
        DeclareError::Builtin => refusal(StatusCode::CONFLICT, "builtin_satellite"),
        // 判定の後に外された衛星は、資格情報が認められないのと同じに扱う
        DeclareError::Gone => refusal(StatusCode::UNAUTHORIZED, "unauthorized"),
        DeclareError::Db(sqlstate) => {
            tracing::error!(kind = "db", op = "satellite_api.declaration", sqlstate = %sqlstate, "データベース操作に失敗");
            refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal")
        }
    }
}

/// 状態を読む口。今の宣言と、本人の承認・見送りの状態を返す。
#[utoipa::path(get, path = "/satellite/v1/declaration",
    responses(
        (status = 200, description = "宣言ごとの今の状態", body = DeclarationState),
        (status = 401, description = "資格情報が無いか認められない（`unauthorized`）", body = SatelliteRefusal),
        (status = 403, description = "衛星の資格情報でない（`not_satellite`）", body = SatelliteRefusal),
        (status = 404, description = "この版を受けていない（`unsupported_version`）", body = SatelliteUnsupportedVersion),
        (status = 405, description = "契約に無いメソッド（`method_not_allowed`）", body = SatelliteRefusal),
        (status = 500, description = "サーバの中の失敗（`internal`）", body = SatelliteRefusal),
    ))]
pub(crate) async fn declaration_get(State(app): State<App>, headers: HeaderMap) -> Response {
    let satellite = match caller_satellite(&app, &headers).await {
        Ok(satellite) => satellite,
        Err((status, error)) => return refusal(status, error),
    };
    match approvals::states(&app.pool, satellite).await {
        Ok(states) => declaration_response(states),
        Err(e) => {
            internal_at("satellite_api.declaration", e);
            refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal")
        }
    }
}

/// 記録を読む口の道（読み出しの記録の行はハンドラが書く。`access_log::WrittenByHandler`）。
pub(crate) const RECORDS_ROUTE: &str = "/satellite/v1/records";

/// 記録を読む口の 200 の本文。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct RecordsPage {
    /// 出来事の時刻と記録の識別子の順。1 回に 1,000 件まで。
    pub records: Vec<SatelliteRecord>,
    /// 次のページがあるときの不透明な文字列。同じ `kind`・`from`・`to` に添えて次を読む。無ければ `null`。
    #[schema(required = true)]
    pub next_cursor: Option<String>,
}

/// 記録を読む口。承認した種類の記録を、出来事の時刻が `from` 以上 `to` 未満の期間で、1 回に 1,000 件まで返す。
/// 返した記録は台帳に残る。
///
/// 記録が無い事は、出来事や利用が無かった事を意味しない。返さなかった記録があっても、その事は知らせない。
#[utoipa::path(get, path = "/satellite/v1/records",
    params(
        ("kind" = String, Query, description = "種類の名前（1 回に 1 つ）"),
        ("from" = String, Query, description = "期間の始まり（含む）。オフセットを持つ RFC 3339。\
クエリ文字列では URL エンコードする（`+09:00` の `+` は `%2B09:00`。符号化しない `+` は空白と読まれ `invalid_query` になる。`Z` なら符号化は要らない）"),
        ("to" = String, Query, description = "期間の終わり（含まない）。オフセットを持つ RFC 3339。`from` と同じく URL エンコードする"),
        ("cursor" = Option<String>, Query, description = "前のレスポンスの `next_cursor`（不透明な文字列）"),
    ),
    responses(
        (status = 200, description = "記録（出来事の時刻と識別子の順）と次のページのカーソル", body = RecordsPage),
        (status = 400, description = "パラメータが足りない・読めない・期間が逆（`invalid_query`）、知らない種類（`unknown_kind`）、\
欄だけの種類（`field_only_kind`）、読めないか別のリクエストのカーソル（`invalid_cursor`）", body = SatelliteRefusal),
        (status = 401, description = "資格情報が無いか認められない（`unauthorized`）", body = SatelliteRefusal),
        (status = 403, description = "衛星の資格情報でない（`not_satellite`）か、読む承認の無い種類（`not_approved`）", body = SatelliteRefusal),
        (status = 404, description = "この版を受けていない（`unsupported_version`）", body = SatelliteUnsupportedVersion),
        (status = 405, description = "契約に無いメソッド（`method_not_allowed`）", body = SatelliteRefusal),
        (status = 500, description = "サーバの中の失敗（`internal`。台帳か読み出しの記録に書けないときなど）。記録は返さない", body = SatelliteRefusal),
    ))]
pub(crate) async fn records_get(
    State(app): State<App>,
    method: axum::http::Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    read_endpoint(&app, method, uri, &headers, Read::Records).await
}

/// 滞在の場所のエンドポイントの 200 の本文。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct StayPlacesPage {
    /// 始まりの時刻と識別子の順。1 回に 1,000 件まで。
    pub stays: Vec<StayPlaceItem>,
    /// 次のページがあるときの不透明な文字列。同じ `from`・`to` に添えて次を読む。無ければ `null`。
    #[schema(required = true)]
    pub next_cursor: Option<String>,
}

/// 滞在 1 件が当たった場所。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct StayPlaceItem {
    /// 滞在の記録の識別子（`GET /satellite/v1/records?kind=stay` の `id`）
    pub stay_id: uuid::Uuid,
    /// `registered`（登録した場所）・`unnamed`（名前の無い所）。代表点を持たない滞在は `null`
    #[schema(required = true)]
    pub place_kind: Option<String>,
    /// 場所の識別子。`unnamed` ではまとまりに最初に入った滞在の識別子
    #[schema(required = true)]
    pub place_id: Option<uuid::Uuid>,
    /// 登録した場所の名前。名前の無い所と代表点を持たない滞在は `null`
    #[schema(required = true)]
    pub place_name: Option<String>,
}

/// 滞在の場所のエンドポイント。承認した（`stay` と `place` の両方）衛星に、期間の滞在ごとに、当たった登録した場所か名前の無い所を返す。
/// 登録した場所に当たらない滞在は名前の無い所（`place_kind` `unnamed`。識別子はまとまりに最初に入った滞在の識別子で、
/// 前に始まる滞在や登録した場所が変わったとき・本体が滞在を作り直したときに変わりうる）。
/// 日は日本時間。カーソルは不透明な文字列。使った記録は台帳に残る。
#[utoipa::path(get, path = "/satellite/v1/stay-places",
    params(
        ("from" = String, Query, description = "期間の始まり（含む）。オフセットを持つ RFC 3339。\
クエリ文字列では URL エンコードする（`+09:00` の `+` は `%2B09:00`。符号化しない `+` は空白と読まれ `invalid_query` になる。`Z` なら符号化は要らない）"),
        ("to" = String, Query, description = "期間の終わり（含まない）。オフセットを持つ RFC 3339。`from` と同じく URL エンコードする"),
        ("cursor" = Option<String>, Query, description = "前のレスポンスの `next_cursor`（不透明な文字列）。このエンドポイントのものだけ"),
    ),
    responses(
        (status = 200, description = "滞在ごとの場所（始まりの時刻と識別子の順）と次のページのカーソル", body = StayPlacesPage),
        (status = 400, description = "パラメータが足りない・読めない・期間が逆（`invalid_query`）、読めないか別のリクエストのカーソル（`invalid_cursor`）", body = SatelliteRefusal),
        (status = 401, description = "資格情報が無いか認められない（`unauthorized`）", body = SatelliteRefusal),
        (status = 403, description = "衛星の資格情報でない（`not_satellite`）か、`stay` と `place` のどちらかの読む承認が無い（`not_approved`）", body = SatelliteRefusal),
        (status = 404, description = "この版を受けていない（`unsupported_version`）", body = SatelliteUnsupportedVersion),
        (status = 405, description = "契約に無いメソッド（`method_not_allowed`）", body = SatelliteRefusal),
        (status = 500, description = "サーバの中の失敗（`internal`。台帳か読み出しの記録に書けないときなど）。場所も滞在も返さない", body = SatelliteRefusal),
    ))]
pub(crate) async fn stay_places_get(
    State(app): State<App>,
    method: axum::http::Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    read_endpoint(&app, method, uri, &headers, Read::StayPlaces).await
}

/// 場所ごとの期間のエンドポイントの 200 の本文。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct PlacePeriodsBody {
    /// 材料の滞在の一番早い始まりの日（日本時間の `YYYY-MM-DD`）。滞在が無ければ `null`
    #[schema(required = true)]
    pub since: Option<String>,
    /// 最初に居た日の古い順、同じなら `place_id` の順。ページで区切らない
    pub places: Vec<PlacePeriodItem>,
}

/// 場所 1 件の期間。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct PlacePeriodItem {
    /// `registered`（登録した場所）・`unnamed`（名前の無い所）
    pub place_kind: String,
    /// 場所の識別子。`unnamed` ではまとまりに最初に入った滞在の識別子
    pub place_id: uuid::Uuid,
    /// 登録した場所の名前。名前の無い所は `null`
    #[schema(required = true)]
    pub place_name: Option<String>,
    /// 最初に居た日。滞在の始まりの日（日本時間の `YYYY-MM-DD`）。書庫の訪問は数えない
    pub first_day: String,
    /// 最後に居た日。滞在の終わりの日（日本時間の `YYYY-MM-DD`）
    pub last_day: String,
    /// 合計の分
    pub minutes: i64,
}

/// 場所ごとの期間のエンドポイント。承認した（`stay` と `place` の両方）衛星に、全期間の場所ごとの最初と最後に居た日と合計の分を返す。
/// 場所ごとの期間はページで区切らない（パラメータも取らない）。最初に居た日に書庫の訪問を数えない。
/// 名前の無い所も `place_kind` `unnamed` で入る（識別子は滞在の場所と同じで、変わりうる）。使った記録は台帳に残る。
#[utoipa::path(get, path = "/satellite/v1/place-periods",
    responses(
        (status = 200, description = "場所ごとの期間（最初に居た日の古い順、同じなら `place_id` の順）と、材料の滞在の一番早い始まりの日", body = PlacePeriodsBody),
        (status = 401, description = "資格情報が無いか認められない（`unauthorized`）", body = SatelliteRefusal),
        (status = 403, description = "衛星の資格情報でない（`not_satellite`）か、`stay` と `place` のどちらかの読む承認が無い（`not_approved`）", body = SatelliteRefusal),
        (status = 404, description = "この版を受けていない（`unsupported_version`）", body = SatelliteUnsupportedVersion),
        (status = 405, description = "契約に無いメソッド（`method_not_allowed`）", body = SatelliteRefusal),
        (status = 500, description = "サーバの中の失敗（`internal`。台帳か読み出しの記録に書けないときなど）。場所も滞在も返さない", body = SatelliteRefusal),
    ))]
pub(crate) async fn place_periods_get(
    State(app): State<App>,
    method: axum::http::Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response {
    read_endpoint(&app, method, uri, &headers, Read::PlacePeriods).await
}

/// 読み出しのエンドポイントの種類。
#[derive(Debug, Clone, Copy)]
pub(crate) enum Read {
    Records,
    StayPlaces,
    PlacePeriods,
}

impl Read {
    fn route(self) -> &'static str {
        match self {
            Self::Records => RECORDS_ROUTE,
            Self::StayPlaces => crate::satellite_derived::STAY_PLACES_ROUTE,
            Self::PlacePeriods => crate::satellite_derived::PLACE_PERIODS_ROUTE,
        }
    }
}

/// 口に入る前の台帳のリクエストの行。`endpoint` は始めから読んだ口にする —— `serve` の `begin` で落ちても、
/// `internal` の行が既定の記録を読む口にならない（review/code.md R10）。
pub(crate) fn request_row(read: Read) -> RequestRow {
    RequestRow {
        endpoint: Some(read.route()),
        ..RequestRow::default()
    }
}

async fn read_endpoint(
    app: &App,
    method: axum::http::Method,
    uri: Uri,
    headers: &HeaderMap,
    read: Read,
) -> Response {
    let app = app.clone();
    let headers = headers.clone();
    let (satellite, credential) = match decided(&app, &headers).await {
        Authn::Decided(Some(Caller::Satellite {
            satellite,
            credential,
        })) => (satellite, credential),
        Authn::Decided(Some(_)) => return refusal(StatusCode::FORBIDDEN, "not_satellite"),
        Authn::Decided(None) => return refusal(StatusCode::UNAUTHORIZED, "unauthorized"),
        Authn::LookupFailed => return refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    let caller = SatelliteCaller {
        satellite,
        credential,
    };
    let query = RawQuery::from_pairs(
        axum::extract::Query::<Vec<(String, String)>>::try_from_uri(&uri)
            .map(|q| q.0)
            .map_err(|_| ()),
    );
    let entry = |status: StatusCode| {
        AccessEntry::for_caller(
            Some(Caller::Satellite {
                satellite,
                credential,
            }),
            via_of(&headers),
            read.route().to_owned(),
            method.as_str().to_owned(),
            crate::access_log::satellite_outcome(status),
            status.as_u16(),
        )
    };

    // 台帳・読み出しの記録・commit のどれかが落ちたら、トランザクションを捨てて記録を返さない
    let mut row = request_row(read);
    let mut response = match serve(&app, caller, read, &query, &entry, &mut row).await {
        Ok(response) => response,
        Err(e) => {
            internal_at("satellite_api.read", e);
            // リクエストの行と読み出しの記録の行は、それぞれ別のトランザクションで書き直す。書けなくても返す。
            // リクエストの行には、落ちるまでに読めた種類・期間・カーソルの位置を残す（review/code.md R2）
            if let Err(e) =
                satellite_read::record_internal(&app.pool, caller, app.now(), &row).await
            {
                internal_at("satellite_api.read.ledger", e);
            }
            if app
                .access
                .write(entry(StatusCode::INTERNAL_SERVER_ERROR))
                .await
                .is_err()
            {
                tracing::error!(
                    kind = "access_log",
                    "衛星が読む口の読み出しの記録を書き直せない"
                );
            }
            refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal")
        }
    };
    // 行はここまでに書いた（書けなかったときも、書き直した）。middleware は足さない
    response.extensions_mut().insert(WrittenByHandler);
    response
}

/// 1 つのトランザクションで、読み出し・台帳・読み出しの記録の行を書き、commit が通ってから応答を組む。
async fn serve(
    app: &App,
    caller: SatelliteCaller,
    read: Read,
    query: &RawQuery,
    entry: &(dyn Fn(StatusCode) -> AccessEntry + Sync),
    row: &mut RequestRow,
) -> Result<Response, sqlx::Error> {
    let mut tx = satellite_read::begin(&app.pool).await?;
    let answer = match read {
        Read::Records => satellite_read::read_page(&mut tx, caller, query, app.now(), row).await?,
        Read::StayPlaces => {
            crate::satellite_derived::read_stay_places(&mut tx, caller, query, app.now(), row)
                .await?
        }
        Read::PlacePeriods => {
            crate::satellite_derived::read_place_periods(&mut tx, caller, app.now(), row).await?
        }
    };
    app.access
        .write_in_tx(&mut tx, entry(answer.status()))
        .await?;
    tx.commit().await?;
    Ok(match answer {
        Answer::Page(page) => (
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "application/json")],
            page.body(),
        )
            .into_response(),
        Answer::Json(body) => (
            StatusCode::OK,
            [(axum::http::header::CONTENT_TYPE, "application/json")],
            body,
        )
            .into_response(),
        Answer::Refused(r) => refusal(r.status(), r.as_str()),
    })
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
    paths(me_get, declaration_put, declaration_get, records_get, stay_places_get, place_periods_get),
    components(schemas(
        SatelliteRefusal,
        SatelliteUnsupportedVersion,
        SatelliteMe,
        SatelliteIdentity,
        ServedVersion,
        DeclarationState,
        DeclarationBody,
        DeclaredWrite,
        KindState,
        RecordsPage,
        SatelliteRecord,
        StayPlacesPage,
        StayPlaceItem,
        PlacePeriodsBody,
        PlacePeriodItem
    )),
    modifiers(&CredentialScheme),
    security(("satellite_credential" = [])),
    info(
        title = "ashiato 衛星向け API",
        description = "衛星が使う口の契約。本体の収集アプリと画面のための内部の口は載せない。\n\n\
断りの本文は `{\"error\": <種別>}`。資格情報の判定は版と道の判定より先で、資格情報が無いか認められない求めはどの道でも 401 `unauthorized`、衛星でない資格情報は 403 `not_satellite`。\
受けていない版の道（`/satellite` そのものを含む）は 404 `unsupported_version` で、受ける版の一覧 `api_versions` が付く。\
受ける版の中の契約に無い道は 404 `not_found`、契約にある道への契約に無いメソッドは 405 `method_not_allowed`。\n\n\
外す日を置いた版の道の応答には、断りを含めて見出し `Sunset`（外す日の 00:00 UTC。例 `Sat, 10 Jul 2027 00:00:00 GMT`。RFC 8594）が付く。外す日を置いていない版の応答には付かない。",
        license(name = "Apache-2.0", identifier = "Apache-2.0")
    )
)]
pub struct SatelliteApiDoc;

/// 大きい版 `major` の契約を作る。版の一覧に無い版は作らない。
pub fn contract(versions: &ApiVersions, major: u32) -> anyhow::Result<utoipa::openapi::OpenApi> {
    let version = versions
        .versions()
        .iter()
        .find(|version| version.major == major)
        .with_context(|| format!("版の一覧に大きい版 {major} が無い"))?;
    let mut document = only_major(SatelliteApiDoc::openapi(), major);
    document.info.version.clone_from(&version.version);
    Ok(document)
}

/// 全部の版の口を持つ文書 `document` を、大きい版 `major` の口（`/satellite/v<major>/…`）だけに絞る。
/// 版 2 の口を足しても、版 1 の契約に版 2 の口は載らない（review/code.md R14）。部品（`components` の型と応答）も、残した口から
/// `$ref` で辿れるものだけを残す。版 2 だけが使う型は版 1 の契約とページに載らない（R19）。応答などの部品を経由して指す型も辿る
/// ので、口の応答を共有の部品にしても、その部品だけが指す型が落ちて先の無い `$ref` が残ることはない（R22）。
pub(crate) fn only_major(
    mut document: utoipa::openapi::OpenApi,
    major: u32,
) -> utoipa::openapi::OpenApi {
    let prefix = format!("/satellite/v{major}/");
    document
        .paths
        .paths
        .retain(|path, _| path.starts_with(&prefix));
    if let Some(components) = document.components.as_mut() {
        let reachable = reachable_components(&document.paths, components);
        components
            .schemas
            .retain(|name, _| reachable.contains(&format!("schemas/{name}")));
        components
            .responses
            .retain(|name, _| reachable.contains(&format!("responses/{name}")));
    }
    document
}

/// 口 `paths` から `$ref`（`#/components/<種類>/<名前>`）で辿れる部品の `<種類>/<名前>`。部品の中の `$ref` も、種類を問わず辿る。
/// 契約の部品は文字列の鍵の map と値だけなので、JSON に直すのは失敗しない。
#[allow(clippy::expect_used)]
fn reachable_components(
    paths: &utoipa::openapi::Paths,
    components: &utoipa::openapi::Components,
) -> std::collections::BTreeSet<String> {
    const PREFIX: &str = "#/components/";
    fn refs(value: &serde_json::Value, found: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, value) in map {
                    match (key.as_str(), value.as_str()) {
                        ("$ref", Some(target)) => {
                            if let Some(name) = target.strip_prefix(PREFIX) {
                                found.push(name.to_owned());
                            }
                        }
                        _ => refs(value, found),
                    }
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|item| refs(item, found)),
            _ => {}
        }
    }
    let all = serde_json::to_value(components).expect("契約の部品を JSON に直せない");
    let mut pending = Vec::new();
    refs(
        &serde_json::to_value(paths).expect("契約の口を JSON に直せない"),
        &mut pending,
    );
    let mut reachable = std::collections::BTreeSet::new();
    while let Some(name) = pending.pop() {
        if !reachable.insert(name.clone()) {
            continue;
        }
        if let Some((kind, key)) = name.split_once('/') {
            if let Some(part) = all.get(kind).and_then(|parts| parts.get(key)) {
                refs(part, &mut pending);
            }
        }
    }
    reachable
}
