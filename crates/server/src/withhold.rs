// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 記録ごとの「どの衛星にも出さない」の印の付け外し（ST24 / design D2・D6・D7・D16（仮）・D21（仮）・D22（仮）・D30（仮））。
//!
//! 今の状態は `core.event` の `withheld_at` / `withheld_by`、経緯は追記のみの `core.withhold_ledger`。
//! 印の列と台帳の行は 1 つのトランザクションで書く。4 段階の感度（`sensitivity`）は見ない・変えない（D1）。
//! 滞在に付けると、その時間帯（`core.withhold_span`）の位置にも `'user:span'` の印が付く（D13・D28（仮））。作り直し・後から届いた記録の印は後続の Task が持つ。

use axum::{extract::State, http::HeaderMap, http::StatusCode, Json};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::{authorize, internal_at, stay_store, web_session::Caller, App};

/// 印の付け外しの同じ利用者の中での直列化に使う錠の鍵（`pg_advisory_xact_lock(鍵, 利用者)`）。
/// 気分の記録は紐づけ先の全部に付け外しするので、同じ利用者の書き込みと取り合わせない。
const LOCK_KEY: i32 = 0x5732_4001;

/// 台帳の「付ける」「外す」。
const WITHHOLD: &str = "withhold";
const RELEASE: &str = "release";
/// 1 件で付けた印。
const MARK_USER: &str = "user";
const MARK_SPAN: &str = "user:span";

#[derive(Debug)]
pub enum WithholdError {
    /// 識別子が無い・他の利用者の記録・本文ごと消した記録。
    NotFound,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for WithholdError {
    fn from(value: sqlx::Error) -> Self {
        Self::Database(value)
    }
}

#[derive(sqlx::FromRow)]
struct Target {
    user_id: Uuid,
    logical_source: String,
    withheld_by: Option<String>,
    event_time: chrono::DateTime<chrono::Utc>,
    payload: serde_json::Value,
}

/// 気分の記録の紐づけ先の鍵（`(種類, 日付か滞在の識別子)`）。気分でない記録・本文ごと消した気分は `None`。
fn feeling_target(source: &str, payload: &serde_json::Value) -> Option<(String, String)> {
    if source != crate::feelings::SOURCE {
        return None;
    }
    let t = payload.get("target")?;
    let kind = t.get("kind")?.as_str()?;
    let key = match kind {
        "day" => t.get("date")?.as_str()?,
        "stay" => t.get("stay")?.as_str()?,
        _ => return None,
    };
    Some((kind.to_owned(), key.to_owned()))
}

/// 利用者ごとの錠（トランザクションの終わりまで）。**行ロックより先に取る**（逆順だと同じ紐づけ先の付け外しどうしが deadlock する）。
pub(crate) async fn lock_user(tx: &mut Transaction<'_, Postgres>, user: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2::text))")
        .bind(LOCK_KEY)
        .bind(user)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// 行を読んで印の付け外しの対象にする。本文ごと消した記録（`raw = ''` で消去の台帳に記録の行がある）は無いものとして扱う。
async fn target_row(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    requested_user: Option<Uuid>,
) -> Result<Target, WithholdError> {
    const READ: &str = "SELECT e.user_id, e.logical_source, e.withheld_by, e.event_time, e.payload
           FROM core.event e
          WHERE e.id = $1
            AND NOT (e.raw = '' AND EXISTS (
                  SELECT 1 FROM core.erasure_ledger l WHERE l.event_id = e.id AND l.scope = 'event'))";
    // 錠の順は「利用者の錠 → 行ロック」。まず錠なしで持ち主を読み、錠を取ってから行ロックで読み直す。
    let first: Option<Target> = sqlx::query_as(READ)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
    let Some(first) = first else {
        return Err(WithholdError::NotFound);
    };
    lock_user(tx, first.user_id).await?;
    let row: Option<Target> = sqlx::query_as(&format!("{READ} FOR UPDATE"))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?;
    match row {
        Some(r) if requested_user.is_none_or(|u| u == r.user_id) => Ok(r),
        _ => Err(WithholdError::NotFound),
    }
}

async fn ledger(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    user: Uuid,
    source: &str,
    action: &str,
    mark: &str,
) -> sqlx::Result<()> {
    ledger_for_span(tx, id, user, source, action, mark, None).await
}

/// 滞在の時間帯から付けた・外した行には、時間帯の識別子も台帳に残す。
async fn ledger_for_span(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    user: Uuid,
    source: &str,
    action: &str,
    mark: &str,
    span: Option<Uuid>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO core.withhold_ledger
           (event_id, user_id, logical_source, action, mark, span_id, server_version)
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(id)
    .bind(user)
    .bind(source)
    .bind(action)
    .bind(mark)
    .bind(span)
    .bind(crate::BUILD_STAMP)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// 滞在を指したときの時間帯の印。滞在の時間を「印の時間帯」として持ち、その時間の位置（滞在を消す範囲と同じ。
/// `stay_store::LocationScope`。D13・D28（仮））に `'user:span'` の印を付けて台帳に積む。
/// すでに印のある行（1 件で付けた印・ほかの時間帯の印）は触らない。
async fn spread_to_span(
    tx: &mut Transaction<'_, Postgres>,
    stay: &Target,
    stay_id: Uuid,
    action: &str,
) -> sqlx::Result<()> {
    let (start, end) = stay_store::span_of(stay.event_time, &stay.payload);
    let span: Uuid = sqlx::query_scalar(
        "INSERT INTO core.withhold_span (user_id, stay_id, start_at, end_at)
         VALUES ($1,$2,$3,$4) RETURNING id",
    )
    .bind(stay.user_id)
    .bind(stay_id)
    .bind(start)
    .bind(end)
    .fetch_one(&mut **tx)
    .await?;
    let scope = stay_store::LocationScope::of_user(tx, stay.user_id).await?;
    let within = stay_store::LocationScope::within_sql("core.event", "$2", "$3", "$4", "$5");
    let marked: Vec<(Uuid, String)> = sqlx::query_as(&format!(
        "UPDATE core.event SET withheld_at = now(), withheld_by = '{MARK_SPAN}'
          WHERE user_id = $1 AND {within} AND withheld_at IS NULL AND id <> $6
          RETURNING id, logical_source"
    ))
    .bind(stay.user_id)
    .bind(&scope.points)
    .bind(&scope.intervals)
    .bind(start)
    .bind(end)
    .bind(stay_id)
    .fetch_all(&mut **tx)
    .await?;
    for (id, source) in marked {
        ledger_for_span(tx, id, stay.user_id, &source, action, MARK_SPAN, Some(span)).await?;
    }
    Ok(())
}

/// 滞在の印を外すとき、その滞在の有効な時間帯を外し、その時間帯から付いた位置の印を外す。
/// ほかの有効な時間帯にも入る行と、1 件で付けた行（`'user'`）は外さない（D18（仮））。
async fn release_spans(
    tx: &mut Transaction<'_, Postgres>,
    user: Uuid,
    stay_id: Uuid,
) -> sqlx::Result<()> {
    let spans: Vec<(
        Uuid,
        chrono::DateTime<chrono::Utc>,
        chrono::DateTime<chrono::Utc>,
    )> = sqlx::query_as(
        "UPDATE core.withhold_span SET released_at = now()
              WHERE user_id = $1 AND stay_id = $2 AND released_at IS NULL
              RETURNING id, start_at, end_at",
    )
    .bind(user)
    .bind(stay_id)
    .fetch_all(&mut **tx)
    .await?;
    if spans.is_empty() {
        return Ok(());
    }
    let scope = stay_store::LocationScope::of_user(tx, user).await?;
    let in_span = stay_store::LocationScope::within_sql("core.event", "$2", "$3", "$4", "$5");
    let in_other =
        stay_store::LocationScope::within_sql("core.event", "$2", "$3", "s.start_at", "s.end_at");
    for (span, start, end) in spans {
        let freed: Vec<(Uuid, String)> = sqlx::query_as(&format!(
            "UPDATE core.event SET withheld_at = NULL, withheld_by = NULL
              WHERE user_id = $1 AND {in_span} AND withheld_by = '{MARK_SPAN}'
                AND NOT EXISTS (
                  SELECT 1 FROM core.withhold_span s
                   WHERE s.user_id = $1 AND s.released_at IS NULL AND {in_other})
              RETURNING id, logical_source"
        ))
        .bind(user)
        .bind(&scope.points)
        .bind(&scope.intervals)
        .bind(start)
        .bind(end)
        .fetch_all(&mut **tx)
        .await?;
        for (id, source) in freed {
            ledger_for_span(tx, id, user, &source, RELEASE, MARK_SPAN, Some(span)).await?;
        }
    }
    Ok(())
}

/// 印を付ける。応答の件数は指定した 1 件だけを数える（気分の紐づけ先の残りは数えない）。
pub async fn withhold(
    pool: &PgPool,
    id: Uuid,
    requested_user: Option<Uuid>,
) -> Result<u64, WithholdError> {
    withhold_with_action(pool, id, requested_user, WITHHOLD).await
}

/// 台帳の操作名を差し替えられる入口（「台帳に書けないと印も付かない」を試験が壊れた値で確かめる。`deletion::erase_with_action` と同じ形）。
pub(crate) async fn withhold_with_action(
    pool: &PgPool,
    id: Uuid,
    requested_user: Option<Uuid>,
    action: &str,
) -> Result<u64, WithholdError> {
    let mut tx = pool.begin().await?;
    let row = target_row(&mut tx, id, requested_user).await?;
    let mut own = 0;
    match row.withheld_by.as_deref() {
        None => {
            sqlx::query(
                "UPDATE core.event SET withheld_at = now(), withheld_by = $2 WHERE id = $1",
            )
            .bind(id)
            .bind(MARK_USER)
            .execute(&mut *tx)
            .await?;
            ledger(
                &mut tx,
                id,
                row.user_id,
                &row.logical_source,
                action,
                MARK_USER,
            )
            .await?;
            own = 1;
            if row.logical_source == "s01-stay" {
                spread_to_span(&mut tx, &row, id, action).await?;
            }
        }
        // 時間帯の印に 1 件の印を重ねる（D21）。付けた時刻は動かさない。滞在なら、その時間を新しい時間帯として持つ。
        Some(MARK_SPAN) => {
            sqlx::query("UPDATE core.event SET withheld_by = $2 WHERE id = $1")
                .bind(id)
                .bind(MARK_USER)
                .execute(&mut *tx)
                .await?;
            ledger(
                &mut tx,
                id,
                row.user_id,
                &row.logical_source,
                action,
                MARK_USER,
            )
            .await?;
            if row.logical_source == "s01-stay" {
                spread_to_span(&mut tx, &row, id, action).await?;
            }
        }
        Some(_) => {}
    }
    // 気分は同じ紐づけ先の全部に付ける（D30（仮））。件数は指定した 1 件だけ。
    if let Some(key) = feeling_target(&row.logical_source, &row.payload) {
        let rest: Vec<(Uuid,)> = sqlx::query_as(
            "UPDATE core.event SET withheld_at = now(), withheld_by = $5
              WHERE user_id = $1 AND logical_source = $2 AND id <> $6
                AND payload->'target'->>'kind' = $3
                AND COALESCE(payload->'target'->>'date', payload->'target'->>'stay') = $4
                AND withheld_at IS NULL
              RETURNING id",
        )
        .bind(row.user_id)
        .bind(&row.logical_source)
        .bind(&key.0)
        .bind(&key.1)
        .bind(MARK_USER)
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        for (other,) in rest {
            ledger(
                &mut tx,
                other,
                row.user_id,
                &row.logical_source,
                action,
                MARK_USER,
            )
            .await?;
        }
    }
    tx.commit().await?;
    Ok(own)
}

/// 印を外す（確認済みの指定は口で見る）。1 件で付けた印だけを外し、滞在の時間帯で付いた印は触らない。
pub async fn release(
    pool: &PgPool,
    id: Uuid,
    requested_user: Option<Uuid>,
) -> Result<u64, WithholdError> {
    let mut tx = pool.begin().await?;
    let row = target_row(&mut tx, id, requested_user).await?;
    let mut ids: Vec<Uuid> = Vec::new();
    if row.withheld_by.as_deref() == Some(MARK_USER) {
        ids.push(id);
    }
    if let Some(key) = feeling_target(&row.logical_source, &row.payload) {
        let rest: Vec<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM core.event
              WHERE user_id = $1 AND logical_source = $2 AND id <> $5
                AND payload->'target'->>'kind' = $3
                AND COALESCE(payload->'target'->>'date', payload->'target'->>'stay') = $4
                AND withheld_by = 'user'",
        )
        .bind(row.user_id)
        .bind(&row.logical_source)
        .bind(&key.0)
        .bind(&key.1)
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        ids.extend(rest.into_iter().map(|(i,)| i));
    }
    if !ids.is_empty() {
        sqlx::query(
            "UPDATE core.event SET withheld_at = NULL, withheld_by = NULL WHERE id = ANY($1)",
        )
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
        for i in &ids {
            ledger(
                &mut tx,
                *i,
                row.user_id,
                &row.logical_source,
                RELEASE,
                MARK_USER,
            )
            .await?;
        }
        if row.logical_source == "s01-stay" && row.withheld_by.as_deref() == Some(MARK_USER) {
            release_spans(&mut tx, row.user_id, id).await?;
        }
    }
    tx.commit().await?;
    Ok(u64::from(row.withheld_by.as_deref() == Some(MARK_USER)))
}

/// 気分の書き込み（取り込み口）が保存と同じまとまりで呼ぶ。同じ紐づけ先に 1 件で付けた印の記録があれば、
/// 新しい記録にも印を付けて台帳に積む（D30（仮））。付けたら true。
pub(crate) async fn inherit_feeling_mark(
    tx: &mut Transaction<'_, Postgres>,
    user: Uuid,
    id: Uuid,
    target: &crate::feelings::Target,
) -> sqlx::Result<bool> {
    let (kind, key) = match target {
        crate::feelings::Target::Day { date } => ("day", date.to_string()),
        crate::feelings::Target::Stay { stay, .. } => ("stay", stay.to_string()),
    };
    lock_user(tx, user).await?;
    let marked = sqlx::query(
        "UPDATE core.event SET withheld_at = now(), withheld_by = $5
          WHERE id = $6
            AND EXISTS (
              SELECT 1 FROM core.event o
               WHERE o.user_id = $1 AND o.logical_source = $2 AND o.id <> $6
                 AND o.payload->'target'->>'kind' = $3
                 AND COALESCE(o.payload->'target'->>'date', o.payload->'target'->>'stay') = $4
                 AND o.withheld_by = 'user')",
    )
    .bind(user)
    .bind(crate::feelings::SOURCE)
    .bind(kind)
    .bind(key)
    .bind(MARK_USER)
    .bind(id)
    .execute(&mut **tx)
    .await?
    .rows_affected()
        > 0;
    if marked {
        ledger(tx, id, user, crate::feelings::SOURCE, WITHHOLD, MARK_USER).await?;
    }
    Ok(marked)
}

// ------------------------------------------------------------------ API

/// `POST /records/withhold` の本文。利用者は記録の行から決め、添えられた値は照合だけに使う。
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WithholdRequest {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct WithholdResponse {
    withheld: u64,
}

/// `POST /records/withhold/release` の本文。`confirmed: true` が無ければ 400 `confirm_required`。
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReleaseRequest {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    #[serde(default)]
    pub confirmed: bool,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ReleaseResponse {
    released: u64,
}

/// 画面のログインだけを通す（D6）。API の合言葉は 403、無ければ 401、衛星の資格情報は `authorize` が 403。
async fn web_session_only(app: &App, headers: &HeaderMap) -> Result<(), (StatusCode, String)> {
    match authorize(app, headers).await? {
        Caller::WebSession => Ok(()),
        _ => Err((StatusCode::FORBIDDEN, "forbidden".into())),
    }
}

fn refusal(e: WithholdError, at: &'static str) -> (StatusCode, String) {
    match e {
        WithholdError::NotFound => (StatusCode::NOT_FOUND, "record_not_found".into()),
        WithholdError::Database(e) => internal_at(at, e),
    }
}

/// 記録 1 件に「衛星に出さない」の印を付ける。
#[utoipa::path(post, path = "/records/withhold", request_body = WithholdRequest,
    responses((status = 200, body = WithholdResponse), (status = 401), (status = 403), (status = 404)))]
pub async fn withhold_post(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<WithholdRequest>,
) -> Result<Json<WithholdResponse>, (StatusCode, String)> {
    web_session_only(&app, &headers).await?;
    let withheld = withhold(&app.pool, req.id, req.user_id)
        .await
        .map_err(|e| refusal(e, "records.withhold"))?;
    Ok(Json(WithholdResponse { withheld }))
}

/// 記録 1 件の「衛星に出さない」の印を外す。確認済みの指定（`confirmed: true`）が要る。
#[utoipa::path(post, path = "/records/withhold/release", request_body = ReleaseRequest,
    responses((status = 200, body = ReleaseResponse), (status = 400), (status = 401), (status = 403), (status = 404)))]
pub async fn release_post(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<ReleaseRequest>,
) -> Result<Json<ReleaseResponse>, (StatusCode, String)> {
    web_session_only(&app, &headers).await?;
    if !req.confirmed {
        return Err((StatusCode::BAD_REQUEST, "confirm_required".into()));
    }
    let released = release(&app.pool, req.id, req.user_id)
        .await
        .map_err(|e| refusal(e, "records.withhold_release"))?;
    Ok(Json(ReleaseResponse { released }))
}
