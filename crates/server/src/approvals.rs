// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星の宣言と承認の状態（ST38 / design D4・D7・D8）。
//!
//! 宣言は集まりで置き換え、差だけを行にする。行は消さない（外す・取り消すは時刻と理由を足すだけ）。
//! 今の状態は行の状態で決め、時刻は比べない（時計が戻っても取り消しが効く）。

use std::collections::{HashMap, HashSet};

use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::access_log::{via_of, AccessEntry};
use crate::web_session::{self, Caller, PasswordCheck};
use crate::{internal_at, App};

/// いまの利用者（1 人）の番号。既存の表・移行と同じ値を入れる（FR-29）。
const USER_ID: Uuid = Uuid::nil();

/// 宣言の向き。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    Read,
    Write,
}

impl Direction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
        }
    }
}

/// 宣言した種類 1 つ（種類の名前・向き・書くときの分類）の今の状態。
#[derive(Debug, Serialize, PartialEq, Eq, utoipa::ToSchema)]
pub struct KindState {
    /// 種類の名前（`GET /kinds` の名前）。
    pub kind: String,
    /// `read`（読む）か `write`（書く）。
    pub direction: String,
    /// `approved`（承認済み）・`pending`（承認待ち）・`dismissed`（本人が見送った）。
    pub state: String,
}

/// 本文を読んだだけの宣言（種類の名前はまだ登録簿と突き合わせていない）。
#[derive(Debug, PartialEq, Eq)]
pub struct Declared {
    read: Vec<String>,
    write: Vec<(String, String)>,
}

/// 宣言の断り。
#[derive(Debug, PartialEq, Eq)]
pub enum DeclareError {
    InvalidBody,
    UnknownKind,
    InvalidOrigin,
    /// 最初の 2 つの AI（宣言の行を持たない。D8）。
    Builtin,
    /// 外された衛星か、いない衛星。
    Gone,
    Db(String),
}

impl From<sqlx::Error> for DeclareError {
    fn from(e: sqlx::Error) -> Self {
        let code = e
            .as_database_error()
            .and_then(|d| d.code())
            .map(|c| c.into_owned())
            .unwrap_or_else(|| "unknown".into());
        Self::Db(code)
    }
}

/// 向きごとの項目の数の上限。種類は 17 個なので、これを超える本文は集まりとして成り立たない（重なりの走査を短く保つ）。
/// 契約（`satellite_api::DeclarationBody` の `max_items`）と同じ値（試験 `st38_declare_contract_states_what_parse_refuses` が突き合わせる）。
pub const MAX_ITEMS: usize = 64;

const ORIGINS: [&str; 3] = ["collected", "authored", "derived"];

/// 本文を形で読む。形が合わなければ `InvalidBody`。名前と分類の検査は [`replace`] が登録簿を見て行う。
pub fn parse(body: &[u8]) -> Result<Declared, DeclareError> {
    let value: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| DeclareError::InvalidBody)?;
    let object = value.as_object().ok_or(DeclareError::InvalidBody)?;
    if object.keys().any(|k| k != "read" && k != "write") {
        return Err(DeclareError::InvalidBody);
    }
    let mut read: Vec<String> = Vec::new();
    if let Some(items) = object.get("read") {
        let items = items.as_array().ok_or(DeclareError::InvalidBody)?;
        if items.len() > MAX_ITEMS {
            return Err(DeclareError::InvalidBody);
        }
        for item in items {
            let name = item.as_str().ok_or(DeclareError::InvalidBody)?;
            if !read.iter().any(|r| r == name) {
                read.push(name.to_owned());
            }
        }
    }
    let mut write: Vec<(String, String)> = Vec::new();
    if let Some(items) = object.get("write") {
        let items = items.as_array().ok_or(DeclareError::InvalidBody)?;
        if items.len() > MAX_ITEMS {
            return Err(DeclareError::InvalidBody);
        }
        for item in items {
            let entry = item.as_object().ok_or(DeclareError::InvalidBody)?;
            if entry.len() != 2 {
                return Err(DeclareError::InvalidBody);
            }
            let kind = entry
                .get("kind")
                .and_then(|v| v.as_str())
                .ok_or(DeclareError::InvalidBody)?;
            let origin = entry
                .get("origin")
                .and_then(|v| v.as_str())
                .ok_or(DeclareError::InvalidBody)?;
            match write.iter().find(|(k, _)| k == kind) {
                Some((_, o)) if o == origin => {}
                // 同じ種類の書くを違う分類で 2 回は、1 つの集まりにならない
                Some(_) => return Err(DeclareError::InvalidBody),
                None => write.push((kind.to_owned(), origin.to_owned())),
            }
        }
    }
    Ok(Declared { read, write })
}

/// 衛星 `satellite` の宣言を `declared` の集まりに置き換え、置き換えた後の状態を返す（D7）。
/// 衛星の行を `FOR UPDATE` で押さえ、同じまとまりで書く。落ちたら何も変えない。
pub async fn replace(
    pool: &PgPool,
    satellite: Uuid,
    declared: &Declared,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Vec<KindState>, DeclareError> {
    let mut tx = pool.begin().await?;
    let row: Option<(bool, Option<chrono::DateTime<chrono::Utc>>)> =
        sqlx::query_as("SELECT builtin, removed_at FROM core.satellite WHERE id = $1 FOR UPDATE")
            .bind(satellite)
            .fetch_optional(&mut *tx)
            .await?;
    match row {
        None | Some((_, Some(_))) => return Err(DeclareError::Gone),
        Some((true, _)) => return Err(DeclareError::Builtin),
        Some((false, None)) => {}
    }

    // 名前は登録簿から。宣言が名指しできるのは `unclassified` を除く本体の種類
    let known: Vec<(i16, String)> =
        sqlx::query_as("SELECT id, name FROM core.data_kind WHERE name <> 'unclassified'")
            .fetch_all(&mut *tx)
            .await?;
    let id_of = |name: &str| known.iter().find(|(_, n)| n == name).map(|(id, _)| *id);
    let mut wanted: Vec<(i16, Direction, Option<String>)> = Vec::new();
    for name in &declared.read {
        wanted.push((
            id_of(name).ok_or(DeclareError::UnknownKind)?,
            Direction::Read,
            None,
        ));
    }
    let mut writes = Vec::new();
    for (name, origin) in &declared.write {
        writes.push((id_of(name).ok_or(DeclareError::UnknownKind)?, origin));
    }
    for (id, origin) in writes {
        if !ORIGINS.contains(&origin.as_str()) {
            return Err(DeclareError::InvalidOrigin);
        }
        wanted.push((id, Direction::Write, Some(origin.clone())));
    }

    // 外す（本文に無い・書く分類が違う）。その種類と向きの生きた承認も取り消す
    let live: Vec<(Uuid, i16, String, Option<String>)> = sqlx::query_as(
        "SELECT id, kind_id, direction, origin FROM core.satellite_declaration
          WHERE satellite_id = $1 AND withdrawn_at IS NULL",
    )
    .bind(satellite)
    .fetch_all(&mut *tx)
    .await?;
    let same = |w: &(i16, Direction, Option<String>), l: &(Uuid, i16, String, Option<String>)| {
        w.0 == l.1 && w.1.as_str() == l.2 && w.2 == l.3
    };
    for l in &live {
        if wanted.iter().any(|w| same(w, l)) {
            continue;
        }
        sqlx::query(
            "UPDATE core.satellite_declaration SET withdrawn_at = $2, withdrawn_reason = 'undeclared'
              WHERE id = $1",
        )
        .bind(l.0)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE core.satellite_approval SET revoked_at = $4, revoked_reason = 'undeclared'
              WHERE satellite_id = $1 AND kind_id = $2 AND direction = $3 AND revoked_at IS NULL",
        )
        .bind(satellite)
        .bind(l.1)
        .bind(&l.2)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    // 足す（本文にあって生きた宣言に無い）。承認待ちで始まる
    for w in &wanted {
        if live.iter().any(|l| same(w, l)) {
            continue;
        }
        sqlx::query(
            "INSERT INTO core.satellite_declaration
               (id, user_id, satellite_id, kind_id, direction, origin, declared_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(Uuid::new_v4())
        .bind(USER_ID)
        .bind(satellite)
        .bind(w.0)
        .bind(w.1.as_str())
        .bind(&w.2)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    }
    let states = states_in(&mut tx, satellite).await?;
    tx.commit().await?;
    Ok(states)
}

/// 衛星 `satellite` の生きた宣言ごとの状態（種類の番号・向きの順）。
/// 生きた承認がある → `approved` / 無く、見送りの印がある → `dismissed` / どちらも無い → `pending`（D4）。
pub async fn states(pool: &PgPool, satellite: Uuid) -> Result<Vec<KindState>, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    states_in(&mut conn, satellite).await
}

async fn states_in(
    conn: &mut sqlx::PgConnection,
    satellite: Uuid,
) -> Result<Vec<KindState>, sqlx::Error> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT k.name, d.direction,
                CASE WHEN EXISTS (SELECT 1 FROM core.satellite_approval a
                                   WHERE a.satellite_id = d.satellite_id AND a.kind_id = d.kind_id
                                     AND a.direction = d.direction AND a.revoked_at IS NULL)
                     THEN 'approved'
                     WHEN d.dismissed_at IS NOT NULL THEN 'dismissed'
                     ELSE 'pending' END
           FROM core.satellite_declaration d JOIN core.data_kind k ON k.id = d.kind_id
          WHERE d.satellite_id = $1 AND d.withdrawn_at IS NULL
          ORDER BY k.id, d.direction",
    )
    .bind(satellite)
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(kind, direction, state)| KindState {
            kind,
            direction,
            state,
        })
        .collect())
}

// ------------------------------------------------------------------ 衛星の一覧の状態（D8・D14）

/// 衛星の一覧に載せる、種類ごと・向きごとの状態。
#[derive(Debug, Serialize, PartialEq, Eq, utoipa::ToSchema)]
pub struct KindStatus {
    /// 種類の名前（`GET /kinds` の名前）。
    pub kind: String,
    /// `read`（読む）か `write`（書く）。
    pub direction: String,
    /// `approved`（承認済み）・`pending`（承認待ち）・`dismissed`（見送り）・
    /// `not_approved`（承認していない。最初の 2 つの AI だけ。D8）。
    pub state: String,
    /// 書く向きの分類（`collected` / `authored` / `derived`）。読む向きには無い。
    pub origin: Option<String>,
}

/// 衛星ごとの種類の状態と、宣言の行を 1 つでも持ったか。
#[derive(Debug, Default)]
pub struct SatelliteKinds {
    pub kinds: Vec<KindStatus>,
    pub declared: bool,
}

/// すべての衛星の種類の状態と、承認待ちの件数（外した衛星は数えない）。
/// 最初の 2 つの AI は宣言の行を持たず、`unclassified` を除く全種類を読むと宣言したものとみなす（D8）。
pub async fn overview(pool: &PgPool) -> Result<(i64, HashMap<Uuid, SatelliteKinds>), sqlx::Error> {
    let mut by: HashMap<Uuid, SatelliteKinds> = HashMap::new();
    let declared_rows: Vec<(Uuid, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT d.satellite_id, k.name, d.direction, d.origin,
                CASE WHEN EXISTS (SELECT 1 FROM core.satellite_approval a
                                   WHERE a.satellite_id = d.satellite_id AND a.kind_id = d.kind_id
                                     AND a.direction = d.direction AND a.revoked_at IS NULL)
                     THEN 'approved'
                     WHEN d.dismissed_at IS NOT NULL THEN 'dismissed'
                     ELSE 'pending' END
           FROM core.satellite_declaration d JOIN core.data_kind k ON k.id = d.kind_id
          WHERE d.withdrawn_at IS NULL
          ORDER BY d.satellite_id, k.id, d.direction",
    )
    .fetch_all(pool)
    .await?;
    for (satellite, kind, direction, origin, state) in declared_rows {
        by.entry(satellite).or_default().kinds.push(KindStatus {
            kind,
            direction,
            state,
            origin,
        });
    }
    let ever: Vec<(Uuid,)> =
        sqlx::query_as("SELECT DISTINCT satellite_id FROM core.satellite_declaration")
            .fetch_all(pool)
            .await?;
    let ever: HashSet<Uuid> = ever.into_iter().map(|(id,)| id).collect();
    for id in &ever {
        by.entry(*id).or_default().declared = true;
    }
    let builtin_rows: Vec<(Uuid, String, bool)> = sqlx::query_as(
        "SELECT s.id, k.name,
                EXISTS (SELECT 1 FROM core.satellite_approval a
                         WHERE a.satellite_id = s.id AND a.kind_id = k.id
                           AND a.direction = 'read' AND a.revoked_at IS NULL)
           FROM core.satellite s CROSS JOIN core.data_kind k
          WHERE s.builtin AND k.name <> 'unclassified'
          ORDER BY s.id, k.id",
    )
    .fetch_all(pool)
    .await?;
    for (satellite, kind, approved) in builtin_rows {
        by.entry(satellite).or_default().kinds.push(KindStatus {
            kind,
            direction: "read".into(),
            state: if approved { "approved" } else { "not_approved" }.into(),
            origin: None,
        });
    }
    let pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.satellite_declaration d
           JOIN core.satellite s ON s.id = d.satellite_id
          WHERE d.withdrawn_at IS NULL AND d.dismissed_at IS NULL AND s.removed_at IS NULL
            AND NOT EXISTS (SELECT 1 FROM core.satellite_approval a
                             WHERE a.satellite_id = d.satellite_id AND a.kind_id = d.kind_id
                               AND a.direction = d.direction AND a.revoked_at IS NULL)",
    )
    .fetch_one(pool)
    .await?;
    Ok((pending, by))
}

// ------------------------------------------------------------------ 承認・取り消し・見送るの口（D4・D13・D14・D18）

/// 承認・取り消し・見送るの読み出しの記録の口の名前（D13）。
const ROUTE: &str = "satellite-approval";

/// 断りの本文の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalError {
    /// 画面のパスワードと違う・無い。
    WrongPassword,
    /// 衛星がその向きで宣言していない種類。
    NotDeclared,
    /// `unclassified` は承認できない。
    Unclassified,
    /// 外した衛星。
    Removed,
    /// 知らない種類の名前。
    UnknownKind,
    /// 本文の形・向きの値が合わない。
    InvalidBody,
    /// 最初の 2 つの AI には宣言が無いので、見送れない。
    BuiltinSatellite,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ApprovalErrorBody {
    pub error: ApprovalError,
}

/// 承認の求めの本文。`password` は今の画面のパスワード（無いか違えば 403）。
#[derive(Deserialize, utoipa::ToSchema)]
pub struct ApprovalRequest {
    /// 種類の名前。
    pub kind: String,
    /// `read` か `write`。
    pub direction: String,
    pub password: Option<String>,
}

/// パスワードを書き出さない（ログに出さない）。
impl std::fmt::Debug for ApprovalRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApprovalRequest")
            .field("kind", &self.kind)
            .field("direction", &self.direction)
            .finish_non_exhaustive()
    }
}

type Failed = (StatusCode, String);
type Tx = sqlx::Transaction<'static, sqlx::Postgres>;

/// 照合の後の断り。
enum Refused {
    Body(StatusCode, ApprovalError),
    NotFound,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for Refused {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

fn entry_of(
    headers: &HeaderMap,
    method: &'static str,
    caller: Option<Caller>,
    outcome: &'static str,
    status: StatusCode,
) -> AccessEntry {
    AccessEntry::for_caller(
        caller,
        via_of(headers),
        ROUTE.into(),
        method.into(),
        outcome,
        status.as_u16(),
    )
}

fn error_body(status: StatusCode, error: ApprovalError) -> Response {
    (status, Json(ApprovalErrorBody { error })).into_response()
}

fn parse_direction(raw: &str) -> Option<Direction> {
    match raw {
        "read" => Some(Direction::Read),
        "write" => Some(Direction::Write),
        _ => None,
    }
}

/// 衛星の行を押さえる。いなければ 404。
async fn lock_satellite(tx: &mut Tx, id: Uuid) -> Result<(bool, bool), Refused> {
    let row: Option<(bool, bool)> = sqlx::query_as(
        "SELECT builtin, removed_at IS NOT NULL FROM core.satellite WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    row.ok_or(Refused::NotFound)
}

async fn kind_id(tx: &mut Tx, name: &str) -> Result<i16, Refused> {
    let id: Option<i16> = sqlx::query_scalar("SELECT id FROM core.data_kind WHERE name = $1")
        .bind(name)
        .fetch_optional(&mut **tx)
        .await?;
    id.ok_or(Refused::Body(
        StatusCode::BAD_REQUEST,
        ApprovalError::UnknownKind,
    ))
}

/// 断りの行（実際に返す状態）を書いてから断りを返す。行を書けなければ 500。
async fn refuse(
    app: &App,
    entry: impl Fn(&'static str, StatusCode) -> AccessEntry,
    refused: Refused,
    op: &'static str,
) -> Result<Response, Failed> {
    let (status, response, failed) = match refused {
        Refused::Body(status, error) => (status, Some(error_body(status, error)), None),
        Refused::NotFound => (
            StatusCode::NOT_FOUND,
            Some(StatusCode::NOT_FOUND.into_response()),
            None,
        ),
        Refused::Db(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            None,
            Some(internal_at(op, e)),
        ),
    };
    app.access.write(entry("forbidden", status)).await?;
    match (response, failed) {
        (Some(r), _) => Ok(r),
        (None, Some(f)) => Err(f),
        (None, None) => Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())),
    }
}

/// 変えた内容を commit する。行を書けなければ変えずに 500、commit が落ちたら打ち消しの行を残す。
async fn conclude(
    app: &App,
    entry: impl Fn(&'static str, StatusCode) -> AccessEntry,
    done: Result<Tx, Refused>,
    op: &'static str,
) -> Result<Response, Failed> {
    let tx = match done {
        Ok(tx) => tx,
        Err(refused) => return refuse(app, entry, refused, op).await,
    };
    app.access.write(entry("ok", StatusCode::OK)).await?;
    if let Err(e) = tx.commit().await {
        let failed = internal_at(op, e);
        let _ = app
            .access
            .write(entry("forbidden", StatusCode::INTERNAL_SERVER_ERROR))
            .await;
        return Err(failed);
    }
    Ok(StatusCode::OK.into_response())
}

/// 承認する。パスワードを入れ直した求めだけ。
#[utoipa::path(post, path = "/satellites/{id}/approvals", request_body = ApprovalRequest,
    params(("id" = Uuid, Path, description = "衛星の番号")),
    responses((status = 200), (status = 400, body = ApprovalErrorBody), (status = 401),
              (status = 403, body = ApprovalErrorBody), (status = 404),
              (status = 409, body = ApprovalErrorBody), (status = 415), (status = 429),
              (status = 500)))]
pub async fn approvals_post(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: Bytes,
) -> Result<Response, Failed> {
    // 断る順: ログインの印 401 → API の合言葉・衛星 403 → JSON でない 415 → 回数の制限 429
    // → パスワードが違う 403 → 本文 400 → 衛星と種類 404・409。どの断りも行を 1 つ残す。
    let caller = web_session::gate_json_web_session(&app, &headers, |caller, outcome, status| {
        entry_of(&headers, "POST", caller, outcome, status)
    })
    .await?;
    web_session::run_through(
        "satellite_approval.approve",
        approve_checked(app, headers, caller, id, body),
    )
    .await?
}

async fn approve_checked(
    app: App,
    headers: HeaderMap,
    caller: Caller,
    id: Uuid,
    body: Bytes,
) -> Result<Response, Failed> {
    let entry = |outcome, status| entry_of(&headers, "POST", Some(caller), outcome, status);
    // 照合が通ったら、印を commit（`conclude`）の後まで持つ（review/code.md R13）
    let (check, _held) = web_session::check_given_password(&app, body.clone()).await;
    match check {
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
            return Ok(error_body(
                StatusCode::FORBIDDEN,
                ApprovalError::WrongPassword,
            ));
        }
        PasswordCheck::Match => {}
    }
    let done = approve_in_tx(&app, id, &body).await;
    conclude(&app, entry, done, "satellite_approval.approve").await
}

async fn approve_in_tx(app: &App, id: Uuid, body: &[u8]) -> Result<Tx, Refused> {
    let invalid = || Refused::Body(StatusCode::BAD_REQUEST, ApprovalError::InvalidBody);
    let req: ApprovalRequest = serde_json::from_slice(body).map_err(|_| invalid())?;
    let direction = parse_direction(&req.direction).ok_or_else(invalid)?;
    let mut tx = app.pool.begin().await?;
    let (builtin, removed) = lock_satellite(&mut tx, id).await?;
    if removed {
        return Err(Refused::Body(StatusCode::CONFLICT, ApprovalError::Removed));
    }
    let kind = kind_id(&mut tx, &req.kind).await?;
    if req.kind == "unclassified" {
        return Err(Refused::Body(
            StatusCode::CONFLICT,
            ApprovalError::Unclassified,
        ));
    }
    // 最初の 2 つの AI は、`unclassified` を除く全種類を読むと宣言したものとみなす（D8）
    let declared = if builtin {
        direction == Direction::Read
    } else {
        let found: Option<(i32,)> = sqlx::query_as(
            "SELECT 1 FROM core.satellite_declaration
              WHERE satellite_id = $1 AND kind_id = $2 AND direction = $3 AND withdrawn_at IS NULL",
        )
        .bind(id)
        .bind(kind)
        .bind(direction.as_str())
        .fetch_optional(&mut *tx)
        .await?;
        found.is_some()
    };
    if !declared {
        return Err(Refused::Body(
            StatusCode::CONFLICT,
            ApprovalError::NotDeclared,
        ));
    }
    // 生きた承認があれば、そのまま（2 重に入れない）
    sqlx::query(
        "INSERT INTO core.satellite_approval (id, user_id, satellite_id, kind_id, direction, granted_at)
         SELECT $1, $2, $3, $4, $5, $6
          WHERE NOT EXISTS (SELECT 1 FROM core.satellite_approval
                             WHERE satellite_id = $3 AND kind_id = $4 AND direction = $5
                               AND revoked_at IS NULL)",
    )
    .bind(Uuid::new_v4())
    .bind(USER_ID)
    .bind(id)
    .bind(kind)
    .bind(direction.as_str())
    .bind(app.now())
    .execute(&mut *tx)
    .await?;
    Ok(tx)
}

/// 承認を取り消す。パスワードは要らない。同じ種類と向きの生きた宣言は見送りにする（D18）。
#[utoipa::path(delete, path = "/satellites/{id}/approvals/{kind}/{direction}",
    params(("id" = Uuid, Path, description = "衛星の番号"),
           ("kind" = String, Path, description = "種類の名前"),
           ("direction" = String, Path, description = "`read` か `write`")),
    responses((status = 200), (status = 400, body = ApprovalErrorBody), (status = 401),
              (status = 403), (status = 404), (status = 500)))]
pub async fn approvals_delete(
    State(app): State<App>,
    headers: HeaderMap,
    Path((id, kind, direction)): Path<(Uuid, String, String)>,
) -> Result<Response, Failed> {
    let caller = web_session::gate_web_session(&app, &headers, &|caller, outcome, status| {
        entry_of(&headers, "DELETE", caller, outcome, status)
    })
    .await?;
    let entry = |outcome, status| entry_of(&headers, "DELETE", Some(caller), outcome, status);
    let done = revoke_in_tx(&app, id, &kind, &direction).await;
    conclude(&app, entry, done, "satellite_approval.revoke").await
}

async fn revoke_in_tx(app: &App, id: Uuid, kind: &str, direction: &str) -> Result<Tx, Refused> {
    let direction = parse_direction(direction).ok_or(Refused::Body(
        StatusCode::BAD_REQUEST,
        ApprovalError::InvalidBody,
    ))?;
    let mut tx = app.pool.begin().await?;
    lock_satellite(&mut tx, id).await?;
    let kind = kind_id(&mut tx, kind).await?;
    let now = app.now();
    let revoked = sqlx::query(
        "UPDATE core.satellite_approval SET revoked_at = $4, revoked_reason = 'person'
          WHERE satellite_id = $1 AND kind_id = $2 AND direction = $3 AND revoked_at IS NULL",
    )
    .bind(id)
    .bind(kind)
    .bind(direction.as_str())
    .bind(now)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if revoked > 0 {
        dismiss_declaration(&mut tx, id, kind, direction, now).await?;
    }
    Ok(tx)
}

async fn dismiss_declaration(
    tx: &mut Tx,
    satellite: Uuid,
    kind: i16,
    direction: Direction,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query(
        "UPDATE core.satellite_declaration SET dismissed_at = $4
          WHERE satellite_id = $1 AND kind_id = $2 AND direction = $3
            AND withdrawn_at IS NULL AND dismissed_at IS NULL",
    )
    .bind(satellite)
    .bind(kind)
    .bind(direction.as_str())
    .bind(now)
    .execute(&mut **tx)
    .await?
    .rows_affected())
}

/// 見送る。承認しないまま承認待ちから外す。宣言から外されてもう一度宣言されるまで戻らない。
#[utoipa::path(post, path = "/satellites/{id}/declarations/{kind}/{direction}/dismiss",
    params(("id" = Uuid, Path, description = "衛星の番号"),
           ("kind" = String, Path, description = "種類の名前"),
           ("direction" = String, Path, description = "`read` か `write`")),
    responses((status = 200), (status = 400, body = ApprovalErrorBody), (status = 401),
              (status = 403), (status = 404), (status = 409, body = ApprovalErrorBody),
              (status = 500)))]
pub async fn dismiss_post(
    State(app): State<App>,
    headers: HeaderMap,
    Path((id, kind, direction)): Path<(Uuid, String, String)>,
) -> Result<Response, Failed> {
    let caller = web_session::gate_web_session(&app, &headers, &|caller, outcome, status| {
        entry_of(&headers, "POST", caller, outcome, status)
    })
    .await?;
    let entry = |outcome, status| entry_of(&headers, "POST", Some(caller), outcome, status);
    let done = dismiss_in_tx(&app, id, &kind, &direction).await;
    conclude(&app, entry, done, "satellite_approval.dismiss").await
}

async fn dismiss_in_tx(app: &App, id: Uuid, kind: &str, direction: &str) -> Result<Tx, Refused> {
    let direction = parse_direction(direction).ok_or(Refused::Body(
        StatusCode::BAD_REQUEST,
        ApprovalError::InvalidBody,
    ))?;
    let mut tx = app.pool.begin().await?;
    let (builtin, removed) = lock_satellite(&mut tx, id).await?;
    if removed {
        return Err(Refused::Body(StatusCode::CONFLICT, ApprovalError::Removed));
    }
    if builtin {
        return Err(Refused::Body(
            StatusCode::CONFLICT,
            ApprovalError::BuiltinSatellite,
        ));
    }
    let kind = kind_id(&mut tx, kind).await?;
    let live: Option<(i32,)> = sqlx::query_as(
        "SELECT 1 FROM core.satellite_declaration
          WHERE satellite_id = $1 AND kind_id = $2 AND direction = $3 AND withdrawn_at IS NULL",
    )
    .bind(id)
    .bind(kind)
    .bind(direction.as_str())
    .fetch_optional(&mut *tx)
    .await?;
    if live.is_none() {
        return Err(Refused::Body(
            StatusCode::CONFLICT,
            ApprovalError::NotDeclared,
        ));
    }
    dismiss_declaration(&mut tx, id, kind, direction, app.now()).await?;
    Ok(tx)
}
