// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 読み出しの記録（`core.access_log`。ST28 / design D8 / C5）。
//! 残すのは 経路・資格情報の種類・route の型・method・結果・status だけ。
//! **クエリ文字列・path の値・合言葉・印・本文は入れない**（spec「中身も合言葉も残らない」）。

use std::sync::Arc;

use axum::{
    extract::{MatchedPath, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse as _, Response},
};

use uuid::Uuid;

use crate::satellite_api::{is_satellite_path, refusal};
use crate::web_session::Caller;
use crate::{
    collector_scope::collector_allows, credential_present, decided, internal_at, App, Authn,
};

/// 記録の経路（D8）。`x-forwarded-for` があれば網越し（`tailscale serve` が付ける）。
/// **同じ PC のプロセスは偽れる**（spec の注記）。
pub fn via_of(headers: &HeaderMap) -> &'static str {
    if headers.contains_key("x-forwarded-for") {
        "forwarded"
    } else {
        "direct"
    }
}

/// 読み出しの記録の 1 行。値はどれも固定の語彙か route の型で、利用者のデータを含まない。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessEntry {
    /// `direct` | `forwarded`
    pub via: &'static str,
    /// `web_session` | `api_token` | `satellite` | `none`
    pub credential: &'static str,
    /// axum の `MatchedPath`（`/stays`）。値の入った path は入れない。
    pub route: String,
    pub method: String,
    /// `ok` | `unauthorized` | `forbidden` | `login_ok` | `login_failed` | `login_throttled` | `logout`
    pub outcome: &'static str,
    pub status: u16,
    /// 衛星と資格情報 1 本の番号（uuid。識別子の文字列ではない。D4）。
    /// **`Caller::Satellite` からだけ埋まる**（DB の CHECK と同じ約束。`for_caller` で作る）。
    pub satellite: Option<(Uuid, Uuid)>,
}

impl AccessEntry {
    /// 判定から行を作る。`None` は資格情報が認められなかった求め（`none`）。
    pub fn for_caller(
        caller: Option<Caller>,
        via: &'static str,
        route: String,
        method: String,
        outcome: &'static str,
        status: u16,
    ) -> Self {
        Self {
            via,
            credential: caller.map_or("none", Caller::as_str),
            route,
            method,
            outcome,
            status,
            satellite: match caller {
                Some(Caller::Satellite {
                    satellite,
                    credential,
                }) => Some((satellite, credential)),
                _ => None,
            },
        }
    }
}

/// 書く口が返す future。
pub type AccessFuture =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), sqlx::Error>> + Send>>;

/// 渡された接続（トランザクション）に書く口が返す future。
pub type AccessTxFuture<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), sqlx::Error>> + Send + 'a>>;

/// 記録を返す口（`/satellite/v1/records`・`/satellite/v1/stay-places`・`/satellite/v1/place-periods`。CH38）のハンドラが、行を自分で書いたしるし。応答の拡張に付く。
/// 付いた応答には middleware が行を足さない（ハンドラが記録の行と同じトランザクションで書く。ST45 D8（仮））。
#[derive(Clone, Copy, Debug)]
pub(crate) struct WrittenByHandler;

/// 1 行を、渡された接続に書く（本物の書き方）。
async fn insert_entry(conn: &mut sqlx::PgConnection, e: AccessEntry) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO core.access_log
           (via, credential, route, method, outcome, status, satellite_id, satellite_credential_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(e.via)
    .bind(e.credential)
    .bind(e.route)
    .bind(e.method)
    .bind(e.outcome)
    .bind(i16::try_from(e.status).unwrap_or(0))
    .bind(e.satellite.map(|(s, _)| s))
    .bind(e.satellite.map(|(_, c)| c))
    .execute(conn)
    .await
    .map(|_| ())
}

/// 読み出しの記録を書く口（design D8）。
///
/// **差し替えられる形にしてある** —— 書けないときに記録を返さないことを、表の権限を剥がさずに
/// 確かめるため（剥がすと並走する試験を壊す）。
pub trait AccessSink: Send + Sync {
    fn record(&self, entry: AccessEntry) -> AccessFuture;

    /// 渡されたトランザクションに 1 行書く。記録を返す口が、記録の行と同じトランザクションで書くのに使う
    /// （ST45 D8（仮））。**既定は [`AccessSink::record`] へ回す** —— `record` だけを差し替えた試験の偽の口
    /// （書けない口・書いた行を集める口）が、記録を返す口でも同じに効く（review/code.md R13）。
    /// 本物（[`PgAccessSink`]）は渡されたトランザクションに書くよう差し替える。
    ///
    /// **既定は渡されたトランザクションの外（`record` の接続）に書く。** 本物の口を包む口（届いた行を
    /// 手元にも残す口など）は、`record` だけでなくこれも中の口の `record_in_tx` へ回すこと
    /// —— 回さないと、記録を返す口の読み出しの記録が台帳と別に commit され、台帳が巻き戻っても 200 の行が残る
    /// （D8（仮）の「同じトランザクション」が崩れる。review/code.md R20）。
    fn record_in_tx<'a>(
        &'a self,
        _conn: &'a mut sqlx::PgConnection,
        entry: AccessEntry,
    ) -> AccessTxFuture<'a> {
        self.record(entry)
    }
}

/// 本物。`core.access_log` へ 1 行足す。
#[derive(Debug)]
pub struct PgAccessSink(pub sqlx::PgPool);

impl AccessSink for PgAccessSink {
    fn record(&self, e: AccessEntry) -> AccessFuture {
        let pool = self.0.clone();
        Box::pin(async move {
            let mut conn = pool.acquire().await?;
            insert_entry(&mut conn, e).await
        })
    }

    fn record_in_tx<'a>(
        &'a self,
        conn: &'a mut sqlx::PgConnection,
        entry: AccessEntry,
    ) -> AccessTxFuture<'a> {
        Box::pin(insert_entry(conn, entry))
    }
}

/// `App` が持つ書く口。
#[derive(Clone)]
pub struct AccessLog(Arc<dyn AccessSink>);

impl AccessLog {
    pub fn new(sink: impl AccessSink + 'static) -> Self {
        Self(Arc::new(sink))
    }

    /// 1 行書く。失敗は SQLSTATE 等の操作名だけをログに出し、呼び出し側が 500 にする。
    pub(crate) async fn write(&self, entry: AccessEntry) -> Result<(), (StatusCode, String)> {
        self.0
            .record(entry)
            .await
            .map_err(|e| internal_at("access_log.insert", e))
    }
}

impl AccessLog {
    /// 渡されたトランザクションに 1 行書く。失敗は呼び出し側が 500 にし、トランザクションを捨てる。
    pub(crate) async fn write_in_tx(
        &self,
        conn: &mut sqlx::PgConnection,
        entry: AccessEntry,
    ) -> Result<(), sqlx::Error> {
        self.0.record_in_tx(conn, entry).await
    }
}

impl std::fmt::Debug for AccessLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AccessLog")
    }
}

/// 取り込みの口。**資格情報が認められたときは書かない**（spec）。断られたときは書く。
fn is_ingest(route: &str) -> bool {
    matches!(route, "/ingest" | "/heartbeat" | "/drops")
}

/// middleware の内部の口の判定。行の `outcome` と応答の両方をこれから決める。
#[derive(Clone, Copy)]
enum Verdict {
    /// ハンドラへ渡す
    Pass,
    /// 403（一覧の外の API の合言葉・衛星）
    Forbidden,
    /// 401（資格情報が認められなかった）
    Unauthorized,
}

/// 資格情報が認められなかった求めのログ。値は出さない。
fn warn_unauthorized(app: &App, headers: &HeaderMap) {
    tracing::warn!(
        kind = "unauthorized",
        credential_present = credential_present(headers, app.channel),
        "資格情報が一致しない"
    );
}

/// 衛星向けの道（ST42 D5・D13）。通すのは衛星の資格情報だけで、断りは種別つきの JSON。
///
/// 行は**ハンドラの後に**、返す状態で書く。書けなければ作った応答を捨てて 500。
/// 記録を返さない口は DB を変えないので、後で書いても行の無い読み出しは生まれない。
/// 記録を返す口（`/satellite/v1/records`・`/satellite/v1/stay-places`・`/satellite/v1/place-periods`）はハンドラが記録の行と同じトランザクションで書き（`WrittenByHandler`）、
/// ここでは足さない（ST45 D8（仮））。
async fn satellite_request(
    app: App,
    caller: Option<Caller>,
    route: String,
    req: Request,
    next: Next,
) -> Response {
    let via = via_of(req.headers());
    let method = req.method().as_str().to_owned();
    let response = match caller {
        Some(Caller::Satellite { .. }) => next.run(req).await,
        Some(Caller::ApiToken | Caller::WebSession) => {
            refusal(StatusCode::FORBIDDEN, "not_satellite")
        }
        None => {
            warn_unauthorized(&app, req.headers());
            refusal(StatusCode::UNAUTHORIZED, "unauthorized")
        }
    };
    if response.extensions().get::<WrittenByHandler>().is_some() {
        return response;
    }
    let status = response.status();
    let outcome = satellite_outcome(status);
    let entry = AccessEntry::for_caller(caller, via, route, method, outcome, status.as_u16());
    if app.access.write(entry).await.is_err() {
        return refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal");
    }
    response
}

/// 衛星向けの道の行の結果（ST42 D13）。結果の列は**認可の結果**で、ハンドラの成否ではない（内部の口と同じ。
/// 内部の口の行はハンドラの前に `ok` で書く）。401 は `unauthorized`、断りの 403・404・405 は `forbidden`、
/// それ以外（ハンドラまで通した求め。ハンドラが 500 を返したものを含む）は `ok` で、何を返したかは状態の列が持つ。
/// 5xx を結果の語で分けるなら CHECK に語を足す移行が要る（D13 の反転条件。review/code.md R2・R5）。
pub(crate) fn satellite_outcome(status: StatusCode) -> &'static str {
    match status {
        StatusCode::UNAUTHORIZED => "unauthorized",
        StatusCode::FORBIDDEN | StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED => {
            "forbidden"
        }
        _ => "ok",
    }
}

/// 1 求め 1 行を**ハンドラの前**に書く。書けなければハンドラを呼ばずに 500（D8）。
/// `/healthz` と `/session`（ハンドラが判定の場で自分で書く）はここを通らない。
/// 衛星向けの道は [`satellite_request`] が扱う。
pub async fn middleware(State(app): State<App>, req: Request, next: Next) -> Response {
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map(|m| m.as_str().to_owned())
        .unwrap_or_default();
    if matches!(
        route.as_str(),
        "/healthz"
            | "/session"
            | "/collector-setup"
            | "/web-password"
            | "/collector-token"
            | "/sources/{logical_source}/kind"
            | "/satellites/{id}/credentials"
            | "/satellites/{id}/approvals"
            | "/satellites/{id}/approvals/{kind}/{direction}"
            | "/satellites/{id}/declarations/{kind}/{direction}/dismiss"
    ) {
        return next.run(req).await;
    }
    // 判定は外側の層が 1 回だけ下したもの（final review R3）。ハンドラも同じ判定を読む
    let caller = match decided(&app, req.headers()).await {
        Authn::Decided(c) => c,
        Authn::LookupFailed if is_satellite_path(&route) => {
            return refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal")
        }
        Authn::LookupFailed => {
            return (StatusCode::INTERNAL_SERVER_ERROR, "internal error").into_response()
        }
    };
    if is_satellite_path(&route) {
        return satellite_request(app, caller, route, req, next).await;
    }
    let method = req.method().as_str().to_owned();
    // 1 つ目の判定の結果を持ち回り、2 つ目で読み直さない（ST44 final review R4）
    let verdict = match caller {
        Some(Caller::ApiToken) if !collector_allows(req.method(), &route) => Verdict::Forbidden,
        Some(Caller::ApiToken | Caller::WebSession) if is_ingest(&route) => {
            return next.run(req).await;
        }
        // 衛星の資格情報は内部の口を通らない（D8）。ハンドラを呼ばない（取り込みの本文も読まない）
        Some(Caller::Satellite { .. }) => Verdict::Forbidden,
        Some(Caller::ApiToken | Caller::WebSession) => Verdict::Pass,
        None => Verdict::Unauthorized,
    };
    let (outcome, status) = match verdict {
        Verdict::Pass => ("ok", 200),
        Verdict::Forbidden => ("forbidden", 403),
        Verdict::Unauthorized => ("unauthorized", 401),
    };
    let entry = AccessEntry::for_caller(
        caller,
        via_of(req.headers()),
        route,
        method,
        outcome,
        status,
    );
    if let Err(e) = app.access.write(entry).await {
        return e.into_response();
    }
    match verdict {
        Verdict::Pass => {}
        Verdict::Forbidden => return (StatusCode::FORBIDDEN, "forbidden").into_response(),
        Verdict::Unauthorized => {
            warn_unauthorized(&app, req.headers());
            return (StatusCode::UNAUTHORIZED, "unauthorized").into_response();
        }
    }
    next.run(req).await
}
