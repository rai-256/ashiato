// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 種類の登録簿の読み出し（ST38 / design D1・D2・D6・D14）。**画面のログインでだけ**通る。
//! 種類は番号で指し、名前は衛星向けの契約の版 1 に固まる。
//! 選び直す口（`PUT /sources/{logical_source}/kind`。D13・D19）は、断る順と行の結果を spec のとおりに持つ。

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};

use crate::access_log::{via_of, AccessEntry};
use crate::satellite_admin::{web_session_only, Refusal};
use crate::web_session::{self, Caller, PasswordCheck};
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

/// 選び直す口の読み出しの記録の口の名前（D13）。
const SOURCE_KIND_ROUTE: &str = "source-kind";
/// 種類の名前のうち、パスワードなしで選び直せる（締める向きの）もの（D19）。
const UNCLASSIFIED: &str = "unclassified";

/// 選び直す求めの本文。`password` は `unclassified` 以外へ選び直すときだけ要る。
#[derive(Deserialize, utoipa::ToSchema)]
pub struct ReassignRequest {
    pub kind: String,
    pub password: Option<String>,
}

/// パスワードを書き出さない（ログに出さない）。
impl std::fmt::Debug for ReassignRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReassignRequest")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// 400 / 403 / 409 の本文の種別。
#[derive(Debug, Clone, Copy, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReassignError {
    /// 本文が JSON の形に合わない。
    InvalidBody,
    /// 画面のパスワードと違う。
    WrongPassword,
    /// 知らない種類・欄だけの種類。
    UnknownKind,
    /// マイアクティビティの製品の論理ソースでない（無い名前も含む）。
    NotReassignable,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ReassignErrorBody {
    pub error: ReassignError,
}

fn source_kind_entry(
    headers: &HeaderMap,
    caller: Option<Caller>,
    outcome: &'static str,
    status: StatusCode,
) -> AccessEntry {
    AccessEntry::for_caller(
        caller,
        via_of(headers),
        SOURCE_KIND_ROUTE.into(),
        "PUT".into(),
        outcome,
        status.as_u16(),
    )
}

fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.trim()
                .to_ascii_lowercase()
                .starts_with("application/json")
        })
}

fn refusal_body(status: StatusCode, error: ReassignError) -> Response {
    (status, Json(ReassignErrorBody { error })).into_response()
}

type Failed = (StatusCode, String);

/// 論理ソースの種類を選び直す。`c03-myactivity-` で始まる論理ソースだけ。
/// `unclassified` へはパスワードなし、ほかへは画面のパスワードを入れ直す（照合は `web_session` の今の道）。
#[utoipa::path(put, path = "/sources/{logical_source}/kind", request_body = ReassignRequest,
    params(("logical_source" = String, Path, description = "論理ソース")),
    responses((status = 200), (status = 400, body = ReassignErrorBody),
              (status = 401), (status = 403, body = ReassignErrorBody),
              (status = 409, body = ReassignErrorBody), (status = 415),
              (status = 429), (status = 500)))]
pub async fn source_kind_put(
    State(app): State<App>,
    headers: HeaderMap,
    Path(logical_source): Path<String>,
    body: Bytes,
) -> Result<Response, Failed> {
    let caller = match crate::decided(&app, &headers).await {
        crate::Authn::Decided(caller) => caller,
        crate::Authn::LookupFailed => {
            return Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()))
        }
    };
    let Some(caller) = caller else {
        app.access
            .write(source_kind_entry(
                &headers,
                None,
                "unauthorized",
                StatusCode::UNAUTHORIZED,
            ))
            .await?;
        return Err((StatusCode::UNAUTHORIZED, "unauthorized".into()));
    };
    if caller != Caller::WebSession {
        app.access
            .write(source_kind_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::FORBIDDEN,
            ))
            .await?;
        return Err((StatusCode::FORBIDDEN, "forbidden".into()));
    }
    if !is_json(&headers) {
        app.access
            .write(source_kind_entry(
                &headers,
                Some(caller),
                "forbidden",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ))
            .await?;
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported media type".into(),
        ));
    }
    // 照合から行を書いて答えるまで、求めが取り消されても走り切る task で通す（失敗の数えを落とさない）
    tokio::spawn(reassign_checked(app, headers, caller, logical_source, body))
        .await
        .unwrap_or_else(|_| {
            tracing::error!(
                kind = "join",
                op = "source_kind.reassign",
                "選び直しの task が終わらなかった"
            );
            Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()))
        })
}

async fn reassign_checked(
    app: App,
    headers: HeaderMap,
    caller: Caller,
    logical_source: String,
    body: Bytes,
) -> Result<Response, Failed> {
    let entry = |outcome, status| source_kind_entry(&headers, Some(caller), outcome, status);
    let Ok(req) = serde_json::from_slice::<ReassignRequest>(&body) else {
        app.access
            .write(entry("forbidden", StatusCode::BAD_REQUEST))
            .await?;
        return Ok(refusal_body(
            StatusCode::BAD_REQUEST,
            ReassignError::InvalidBody,
        ));
    };
    if req.kind != UNCLASSIFIED {
        match web_session::check_given_password(&app, body.clone()).await {
            PasswordCheck::Throttled => {
                app.access
                    .write(entry("login_throttled", StatusCode::TOO_MANY_REQUESTS))
                    .await?;
                return Err((StatusCode::TOO_MANY_REQUESTS, "too many requests".into()));
            }
            PasswordCheck::Mismatch => {
                app.access
                    .write(entry("forbidden", StatusCode::FORBIDDEN))
                    .await?;
                tokio::time::sleep(app.login.failure_delay).await;
                return Ok(refusal_body(
                    StatusCode::FORBIDDEN,
                    ReassignError::WrongPassword,
                ));
            }
            PasswordCheck::Match => {}
        }
    }
    // 照合の後の DB の失敗は、どれも `forbidden`/500 の行を残して 500 にする（web_session の R27 と同じ規律）
    macro_rules! db {
        ($e:expr) => {
            match $e {
                Ok(v) => v,
                Err(e) => {
                    return Err(refuse_db(
                        &app,
                        entry("forbidden", StatusCode::INTERNAL_SERVER_ERROR),
                        e,
                    )
                    .await)
                }
            }
        };
    }
    let mut tx = db!(app.pool.begin().await);
    let kind: Option<i16> = db!(sqlx::query_scalar(
        "SELECT id FROM core.data_kind WHERE name = $1 AND NOT field_only"
    )
    .bind(&req.kind)
    .fetch_optional(&mut *tx)
    .await);
    let Some(kind) = kind else {
        app.access
            .write(entry("forbidden", StatusCode::BAD_REQUEST))
            .await?;
        return Ok(refusal_body(
            StatusCode::BAD_REQUEST,
            ReassignError::UnknownKind,
        ));
    };
    let changed = if logical_source.starts_with(REASSIGNABLE_PREFIX) {
        db!(
            sqlx::query("UPDATE core.source SET kind_id = $2 WHERE logical_source = $1")
                .bind(&logical_source)
                .bind(kind)
                .execute(&mut *tx)
                .await
        )
        .rows_affected()
    } else {
        0
    };
    if changed == 0 {
        app.access
            .write(entry("forbidden", StatusCode::CONFLICT))
            .await?;
        return Ok(refusal_body(
            StatusCode::CONFLICT,
            ReassignError::NotReassignable,
        ));
    }
    // 行を書けなければ、変えずに 500（commit しない）
    app.access.write(entry("ok", StatusCode::OK)).await?;
    if let Err(e) = tx.commit().await {
        // `ok` の行は書いてあるので、変わっていないことを打ち消しの行で残す
        let _ = internal_at("source_kind.reassign", e);
        let _ = app
            .access
            .write(entry("forbidden", StatusCode::INTERNAL_SERVER_ERROR))
            .await;
        return Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()));
    }
    Ok(StatusCode::OK.into_response())
}

/// DB の失敗を理由つきでログに出し、`forbidden`/500 の行を書いて 500 を返す。行も書けなければその失敗を返す。
async fn refuse_db(app: &App, entry: AccessEntry, e: sqlx::Error) -> Failed {
    let failed = internal_at("source_kind.reassign", e);
    match app.access.write(entry).await {
        Ok(()) => failed,
        Err(error) => error,
    }
}
