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
    /// 滞在の印で付いた記録は 1 件では外せない（D17（仮））。今読める滞在の識別子を添える。
    HeldByStay(Vec<Uuid>),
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

/// 気分の紐づけ先 `(種類, 鍵の一覧)`（D30（仮））。日はその日 1 つ。滞在は、画面が同じ行に出す滞在の全部
/// （吸収をたどった先の生きている滞在と、そこへ吸収された滞在。`feelings::stay_family`。D37（仮）・code.md R21）。
/// 印の付け外しと後から書いた気分の継承が、この一覧の紐づけ先の気分を同じに扱う。
async fn feeling_keys(
    conn: &mut sqlx::PgConnection,
    user: Uuid,
    kind: &str,
    key: &str,
) -> sqlx::Result<Vec<String>> {
    match (kind, Uuid::parse_str(key)) {
        ("stay", Ok(stay)) => Ok(crate::feelings::stay_family(conn, user, stay)
            .await?
            .into_iter()
            .map(|s| s.to_string())
            .collect()),
        _ => Ok(vec![key.to_owned()]),
    }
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
    mark_locations(tx, stay.user_id, span, start, end, Some(stay_id), action).await?;
    Ok(())
}

/// 時間 `[start, end]` のその時間の位置（`stay_store::LocationScope`）のうち、まだ印の無いものに `'user:span'` を付けて
/// 台帳に積む（時間帯 `span` から付けた行）。`except` は付けない 1 件（滞在そのもの）。
async fn mark_locations(
    tx: &mut Transaction<'_, Postgres>,
    user: Uuid,
    span: Uuid,
    start: chrono::DateTime<chrono::Utc>,
    end: chrono::DateTime<chrono::Utc>,
    except: Option<Uuid>,
    action: &str,
) -> sqlx::Result<()> {
    let scope = stay_store::LocationScope::of_user(tx, user).await?;
    let within = stay_store::LocationScope::within_sql("core.event", "$2", "$3", "$4", "$5");
    let marked: Vec<(Uuid, String)> = sqlx::query_as(&format!(
        "UPDATE core.event SET withheld_at = now(), withheld_by = '{MARK_SPAN}'
          WHERE user_id = $1 AND {within} AND withheld_at IS NULL
            AND ($6::uuid IS NULL OR id <> $6)
          RETURNING id, logical_source"
    ))
    .bind(user)
    .bind(&scope.points)
    .bind(&scope.intervals)
    .bind(start)
    .bind(end)
    .bind(except)
    .fetch_all(&mut **tx)
    .await?;
    for (id, source) in marked {
        ledger_for_span(tx, id, user, &source, action, MARK_SPAN, Some(span)).await?;
    }
    Ok(())
}

/// 時間 `[start, end]` と重なる有効な時間帯のうち最も古いもの。
async fn active_span_over(
    tx: &mut Transaction<'_, Postgres>,
    user: Uuid,
    start: chrono::DateTime<chrono::Utc>,
    end: chrono::DateTime<chrono::Utc>,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM core.withhold_span
          WHERE user_id = $1 AND released_at IS NULL AND start_at <= $3 AND end_at >= $2
          ORDER BY created_at, id LIMIT 1",
    )
    .bind(user)
    .bind(start)
    .bind(end)
    .fetch_optional(&mut **tx)
    .await
}

/// 作り直しが書いた滞在（`ids`）のうち、有効な時間帯と重なるものに `'user:span'` を付け、その滞在の時間の位置にも付ける
/// （D11・D19（仮））。作り直しと同じトランザクションの中で、滞在を書いた後に呼ぶ。印のある行は触らない。
/// 統合で時間帯より広がった滞在は、広がった部分の位置にも付く（滞在の時間の全部を見る）。
pub(crate) async fn mark_rebuilt_stays(
    tx: &mut Transaction<'_, Postgres>,
    user: Uuid,
    ids: &[Uuid],
) -> sqlx::Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let rows: Vec<(Uuid, chrono::DateTime<chrono::Utc>, serde_json::Value, bool)> = sqlx::query_as(
        "SELECT id, event_time, payload, withheld_at IS NULL FROM core.event
              WHERE id = ANY($1) AND user_id = $2 ORDER BY event_time, id",
    )
    .bind(ids)
    .bind(user)
    .fetch_all(&mut **tx)
    .await?;
    for (id, time, payload, unmarked) in rows {
        let (start, end) = stay_store::span_of(time, &payload);
        let Some(span) = active_span_over(tx, user, start, end).await? else {
            continue;
        };
        if unmarked {
            sqlx::query(
                "UPDATE core.event SET withheld_at = now(), withheld_by = $2
                  WHERE id = $1 AND withheld_at IS NULL",
            )
            .bind(id)
            .bind(MARK_SPAN)
            .execute(&mut **tx)
            .await?;
            ledger_for_span(
                tx,
                id,
                user,
                crate::stay::SOURCE,
                WITHHOLD,
                MARK_SPAN,
                Some(span),
            )
            .await?;
        }
        mark_locations(tx, user, span, start, end, Some(id), WITHHOLD).await?;
    }
    Ok(())
}

/// 記録 `alias` の時間が、有効な時間帯か、印を持つ今読める滞在の時間に入る条件（D29（仮））。
pub(crate) fn in_withheld_time_sql(alias: &str, with_stays: bool) -> String {
    let end = stay_store::event_end_sql(alias);
    let stays = if with_stays {
        // 滞在の終わりは `stay_end_sql` の 1 か所で読む（手で書くと定義を変えたときにずれる。code.md R24）
        format!(
            "OR EXISTS (SELECT 1 FROM core.event st
                  WHERE st.user_id = {alias}.user_id AND st.logical_source = 's01-stay'
                    AND st.origin = 'derived' AND st.deleted_at IS NULL AND st.raw <> ''
                    AND st.withheld_at IS NOT NULL
                    AND {alias}.event_time <= {stay_end}
                    AND {end} >= st.event_time)",
            stay_end = stay_end_sql("st"),
        )
    } else {
        String::new()
    };
    format!(
        "(EXISTS (SELECT 1 FROM core.withhold_span sp
                  WHERE sp.user_id = {alias}.user_id AND sp.released_at IS NULL
                    AND {alias}.event_time <= sp.end_at AND {end} >= sp.start_at) {stays})"
    )
}

/// 時間 `[from, to]` に始まる位置の記録（`sources` のうち位置を持つもの。`only` があればその 1 件だけ）のうち、
/// 有効な時間帯か印を持つ滞在の時間に入る未印のものに `'user:span'` を付けて台帳に積む（D20（仮）・D29（仮））。
/// 消した記録・本文ごと消した記録にも付ける（D22（仮））。呼び出し側のトランザクションで走る。
pub(crate) async fn mark_arrivals(
    tx: &mut Transaction<'_, Postgres>,
    user: Uuid,
    sources: &[String],
    (from, to): (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>),
    only: Option<Uuid>,
) -> sqlx::Result<()> {
    lock_user(tx, user).await?;
    let mut sources = sources.to_vec();
    // 1 件だけを見るとき（取り込みの 1 件。`sources` はその記録のソース）は、書庫の項目のソースを足さない（code.md R20）
    if only.is_none() {
        sources.extend(stay_store::item_sources(&mut **tx).await?);
    }
    let candidates: Vec<(Uuid, String, Option<Uuid>)> = sqlx::query_as(&format!(
        "SELECT e.id, e.logical_source,
                (SELECT sp.id FROM core.withhold_span sp
                  WHERE sp.user_id = e.user_id AND sp.released_at IS NULL
                    AND e.event_time <= sp.end_at AND {end} >= sp.start_at
                  ORDER BY sp.created_at, sp.id LIMIT 1)
           FROM core.event e
          WHERE e.user_id = $1 AND e.logical_source = ANY($2)
            AND e.event_time >= $3 AND e.event_time <= $4
            AND ($5::uuid IS NULL OR e.id = $5)
            AND e.withheld_at IS NULL
            AND {located}
            AND {within}",
        end = stay_store::event_end_sql("e"),
        located = stay_store::item_located_sql("e"),
        within = in_withheld_time_sql("e", true)
    ))
    .bind(user)
    .bind(&sources)
    .bind(from)
    .bind(to)
    .bind(only)
    .fetch_all(&mut **tx)
    .await?;
    for (id, source, span) in candidates {
        let done = sqlx::query(&format!(
            "UPDATE core.event SET withheld_at = now(), withheld_by = '{MARK_SPAN}'
              WHERE id = $1 AND withheld_at IS NULL"
        ))
        .bind(id)
        .execute(&mut **tx)
        .await?;
        if done.rows_affected() == 1 {
            ledger_for_span(tx, id, user, &source, WITHHOLD, MARK_SPAN, span).await?;
        }
    }
    Ok(())
}

/// 取り込み API が保存した位置の記録 1 件に、保存と同じまとまりで時間帯の印を付ける（D20（仮）・D29（仮））。
/// 位置でない記録（`located` が偽。呼ぶ側が `stay_store::is_located_arrival` で 1 回だけ求める）は何もしない（錠も取らない）。
/// 位置なら時間帯が無くても錠は取る —— 錠を取らずに「時間帯が無い」と読むと、同時に付けた滞在の印の
/// 位置の UPDATE（まだ commit していないこの行は見えない）と、この行の判定（まだ commit していない時間帯は見えない）が
/// 互いを見落とし、時間帯の中の位置が印なしで残る。応答は変えない。
pub(crate) async fn mark_ingested(
    tx: &mut Transaction<'_, Postgres>,
    stored: &crate::IngestRequest,
    located: bool,
) -> sqlx::Result<()> {
    if !located {
        return Ok(());
    }
    mark_arrivals(
        tx,
        stored.user_id,
        std::slice::from_ref(&stored.logical_source),
        (
            stored.event_time - chrono::Duration::milliseconds(1),
            stored.event_time + chrono::Duration::milliseconds(1),
        ),
        Some(stored.id),
    )
    .await
}

/// 滞在の印を外すときにやめた時間帯 1 つ（`(時間帯, 付けた滞在, 始まり, 終わり)`）。
type CutSpan = (
    Uuid,
    Uuid,
    chrono::DateTime<chrono::Utc>,
    chrono::DateTime<chrono::Utc>,
);

/// 時間 `[from, to]` の行を覆っていた、やめた時間帯（台帳に積む `span_id`）。`stay` が付けた時間帯を先に取り、
/// 無ければ行の時間と重なる最も早いもの（code.md R12）。
fn covering(
    cut: &[CutSpan],
    stay: Option<Uuid>,
    from: chrono::DateTime<chrono::Utc>,
    to: chrono::DateTime<chrono::Utc>,
) -> Option<Uuid> {
    cut.iter()
        .find(|c| stay.is_some_and(|s| c.1 == s))
        .or_else(|| cut.iter().find(|c| from <= c.3 && to >= c.2))
        .or_else(|| cut.first())
        .map(|c| c.0)
}

/// 時間 `[start, end]` に入る滞在以外の `'user:span'` の印を外して台帳に積む（`cut` はやめた時間帯）。
/// ほかの有効な時間帯か、印を持つ今読める滞在の時間に入る行は外さない —— 付ける側（`mark_arrivals`・`kept_by_span`）と
/// 同じ判定（`in_withheld_time_sql(.., true)`。D29（仮））。時間帯だけで見ると、統合で時間帯より広がった印のある滞在の
/// 時間の位置が外れ、同じ時刻に後から届いた位置や次の作り直しでは印が付く（code.md R41）。
/// 外す滞在そのものの印を片付けた後に呼ぶ（外れた滞在の時間は残す理由に数えない）。
///
/// 範囲は**今の基準から組み直さない**（code.md R9）: 付けた時の基準のソースが今の基準から外れていても、
/// 時間帯の印は時間帯に従って外れる。印は `mark_locations` / `mark_arrivals` と同じ「行の時間が時間帯と重なる」で見る。
/// 台帳の `span_id` は行ごとに、その行を覆っていたやめた時間帯（code.md R12）。1 回だけ呼ぶ。
async fn free_locations(
    tx: &mut Transaction<'_, Postgres>,
    user: Uuid,
    cut: &[CutSpan],
    start: chrono::DateTime<chrono::Utc>,
    end: chrono::DateTime<chrono::Utc>,
) -> sqlx::Result<()> {
    let row_end = stay_store::event_end_sql("e");
    let freed: Vec<(
        Uuid,
        String,
        chrono::DateTime<chrono::Utc>,
        chrono::DateTime<chrono::Utc>,
    )> = sqlx::query_as(&format!(
        "UPDATE core.event e SET withheld_at = NULL, withheld_by = NULL
          WHERE e.user_id = $1 AND e.logical_source <> '{stay}' AND e.withheld_by = '{MARK_SPAN}'
            AND e.event_time <= $3 AND {row_end} >= $2
            AND NOT {kept}
          RETURNING e.id, e.logical_source, e.event_time, {row_end}",
        stay = crate::stay::SOURCE,
        kept = in_withheld_time_sql("e", true),
    ))
    .bind(user)
    .bind(start)
    .bind(end)
    .fetch_all(&mut **tx)
    .await?;
    for (id, source, from, to) in freed {
        let span = covering(cut, None, from, to);
        ledger_for_span(tx, id, user, &source, RELEASE, MARK_SPAN, span).await?;
    }
    Ok(())
}

/// 滞在の終わりの SQL 式（`stay_store::span_of` と同じ読み方）。
fn stay_end_sql(alias: &str) -> String {
    format!(
        "GREATEST({a}.event_time, COALESCE(core.try_timestamptz({a}.payload->>'end'), {a}.event_time))",
        a = alias
    )
}

/// 滞在の印を外す（D17（仮）・D18（仮））。外す時間は、その滞在の今の時間 `[start, end]`。
///
/// - 時間帯のうち `[start, end]` に入る部分だけをやめ、外に残る部分は新しい時間帯の行にする。やめる時間帯は、
///   `'user'` の滞在なら自分が付けたもの（`stay_id`）、`'user:span'` の滞在（作り直しで割れた・統合された）なら重なるもの
///   のうち、付けた滞在が今読める滞在として 1 件の印（`'user'`）を持ち続けているもの以外の全部（code.md R40）。
///   ほかの滞在が付けた時間帯は、この滞在の時間の分も残す（本人が指していない時間の印は外さない。扉 #15）。
/// - 外に残る部分は、それに重なる今読める滞在が無くても残す（D39（仮）。厳しい側）。滞在が作り直しで縮んだ後に外すと、
///   縮んだ外の時間の位置は `'user:span'` のまま残り、1 件では外せない（409 の `stays` が空）。外へ出るものは増えない
///   （code.md R42。D17（仮）の「残るもの」と同じ型）。
/// - その時間の位置の印と、吸収された滞在の行（読み出しに出ない）の印は、ほかの有効な時間帯に入らないものを外す。
///   残すと、基準が戻ったときに元の滞在が印つきで戻る。
/// - この滞在がほかの有効な時間帯に重なって残るときは `'user:span'` に移して印を保つ（件数 0）。外れたら 1。
async fn release_stay(
    tx: &mut Transaction<'_, Postgres>,
    stay: &Target,
    id: Uuid,
) -> sqlx::Result<u64> {
    let user = stay.user_id;
    let own_mark = stay.withheld_by.as_deref() == Some(MARK_USER);
    let (start, end) = stay_store::span_of(stay.event_time, &stay.payload);
    let cut: Vec<CutSpan> = sqlx::query_as(
        "UPDATE core.withhold_span SET released_at = now()
          WHERE user_id = $1 AND released_at IS NULL AND start_at <= $3 AND end_at >= $2
            AND (($4 AND stay_id = $5)
              OR (NOT $4 AND NOT EXISTS (
                    SELECT 1 FROM core.event o
                     WHERE o.id = withhold_span.stay_id AND o.id <> $5 AND o.user_id = $1
                       AND o.logical_source = $6 AND o.origin = 'derived'
                       AND o.deleted_at IS NULL AND o.raw <> '' AND o.withheld_by = $7)))
          RETURNING id, stay_id, start_at, end_at",
    )
    .bind(user)
    .bind(start)
    .bind(end)
    .bind(own_mark)
    .bind(id)
    .bind(crate::stay::SOURCE)
    .bind(MARK_USER)
    .fetch_all(&mut **tx)
    .await?;
    // DB の時刻はマイクロ秒なので、滞在の外に残る部分は 1 マイクロ秒だけ離す
    let eps = chrono::Duration::microseconds(1);
    for (_, stay_id, s, e) in &cut {
        for (from, to) in [(*s, start - eps), (end + eps, *e)] {
            if from <= to {
                sqlx::query(
                    "INSERT INTO core.withhold_span (user_id, stay_id, start_at, end_at)
                     VALUES ($1,$2,$3,$4)",
                )
                .bind(user)
                .bind(stay_id)
                .bind(from)
                .bind(to)
                .execute(&mut **tx)
                .await?;
            }
        }
    }
    let alive = format!(
        "NOT EXISTS (SELECT 1 FROM core.withhold_span sp
                      WHERE sp.user_id = $1 AND sp.released_at IS NULL
                        AND st.event_time <= sp.end_at AND {} >= sp.start_at)",
        stay_end_sql("st")
    );
    #[allow(clippy::type_complexity)]
    let freed: Vec<(
        Uuid,
        String,
        String,
        chrono::DateTime<chrono::Utc>,
        chrono::DateTime<chrono::Utc>,
    )> = sqlx::query_as(&format!(
        "WITH hit AS (
           SELECT st.id, st.logical_source, st.withheld_by, st.event_time, {end} AS end_at
             FROM core.event st
            WHERE st.user_id = $1 AND st.logical_source = '{stay}' AND st.origin = 'derived'
              AND st.withheld_by IN ('{MARK_USER}', '{MARK_SPAN}')
              AND (st.id = $2
                   OR (st.deleted_by = '{absorbed}' AND st.event_time >= $3 AND {end} <= $4))
              AND {alive}
            FOR UPDATE)
         UPDATE core.event e SET withheld_at = NULL, withheld_by = NULL
           FROM hit WHERE e.id = hit.id
         RETURNING e.id, hit.logical_source, hit.withheld_by, hit.event_time, hit.end_at",
        stay = crate::stay::SOURCE,
        absorbed = stay_store::ABSORBED,
        end = stay_end_sql("st"),
    ))
    .bind(user)
    .bind(id)
    .bind(start)
    .bind(end)
    .fetch_all(&mut **tx)
    .await?;
    let mut released = 0;
    for (freed_id, source, mark, from, to) in freed {
        let mark = if mark == MARK_USER {
            MARK_USER
        } else {
            MARK_SPAN
        };
        let span = covering(&cut, Some(freed_id), from, to);
        ledger_for_span(tx, freed_id, user, &source, RELEASE, mark, span).await?;
        released += u64::from(freed_id == id);
    }
    // 位置の印は、この滞在（と吸収された滞在）の印を片付けた後に外す（印を持ち続ける滞在の時間は残す。code.md R41）
    free_locations(tx, user, &cut, start, end).await?;
    if released == 0 && own_mark {
        // ほかの有効な時間帯に重なって残る。1 件の印は外れるが、時間帯の印で保つ
        sqlx::query("UPDATE core.event SET withheld_by = $2 WHERE id = $1")
            .bind(id)
            .bind(MARK_SPAN)
            .execute(&mut **tx)
            .await?;
        ledger_for_span(
            tx,
            id,
            user,
            &stay.logical_source,
            RELEASE,
            MARK_USER,
            covering(&cut, Some(id), start, end),
        )
        .await?;
    }
    Ok(released)
}

/// 滞在以外の `'user:span'` の記録を 1 件では外せない。今読める滞在のうち、その記録に重なる有効な時間帯と
/// 時間が重なるものの識別子（D17（仮）。無ければ空）。
async fn stays_holding(tx: &mut Transaction<'_, Postgres>, id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(&format!(
        "SELECT st.id FROM core.event r, core.event st
          WHERE r.id = $1
            AND st.user_id = r.user_id AND st.logical_source = '{stay}' AND st.origin = 'derived'
            AND st.deleted_at IS NULL AND st.raw <> ''
            AND EXISTS (SELECT 1 FROM core.withhold_span sp
                         WHERE sp.user_id = r.user_id AND sp.released_at IS NULL
                           AND r.event_time <= sp.end_at AND {rend} >= sp.start_at
                           AND st.event_time <= sp.end_at AND {send} >= sp.start_at)
          ORDER BY st.event_time, st.id",
        stay = crate::stay::SOURCE,
        rend = stay_store::event_end_sql("r"),
        send = stay_end_sql("st"),
    ))
    .bind(id)
    .fetch_all(&mut **tx)
    .await
}

/// 1 件で付けた印の位置の記録が、滞在の印の範囲に入る種類で、有効な時間帯か印を持つ今読める滞在の時間に入っているか（D17（仮））。
/// 時間の判定は後から届いた記録（`mark_arrivals`）と同じ —— 時間帯だけで見ると、統合で広がった部分の位置は外すと印が消え、
/// 同じ時刻に後から届いた位置や次の作り直しでは印が付く（code.md R18）。
async fn kept_by_span(tx: &mut Transaction<'_, Postgres>, id: Uuid) -> sqlx::Result<bool> {
    let user: Uuid = sqlx::query_scalar("SELECT user_id FROM core.event WHERE id = $1")
        .bind(id)
        .fetch_one(&mut **tx)
        .await?;
    let scope = stay_store::LocationScope::of_user(tx, user).await?;
    sqlx::query_scalar(&format!(
        "SELECT EXISTS (
           SELECT 1 FROM core.event e
            WHERE e.id = $1 AND (e.logical_source = ANY($2) OR e.logical_source = ANY($3))
              AND {located} AND {within})",
        located = stay_store::item_located_sql("e"),
        within = in_withheld_time_sql("e", true),
    ))
    .bind(id)
    .bind(&scope.points)
    .bind(&scope.intervals)
    .fetch_one(&mut **tx)
    .await
}

/// `fold_group` の 1 つ目の畳み方: `{o}` が `{r}` と同じ `content_hash` の別の行（滞在は畳まない）。
pub(crate) fn folded_by_hash_sql(r: &str, o: &str) -> String {
    format!(
        "{o}.user_id = {r}.user_id AND {o}.logical_source = {r}.logical_source AND {o}.id <> {r}.id
         AND {r}.logical_source <> '{stay}' AND {o}.content_hash = {r}.content_hash",
        stay = crate::stay::SOURCE,
    )
}

/// `fold_group` の 2 つ目の畳み方: `{o}` が `{r}` と同じ訪問（2 台の PC から届いた、時刻と URL が同じ訪問）の別の行。
pub(crate) fn folded_visit_sql(r: &str, o: &str) -> String {
    format!(
        "{o}.user_id = {r}.user_id AND {o}.logical_source = {r}.logical_source AND {o}.id <> {r}.id
         AND {r}.logical_source = 'c02-browser-history'
         AND {r}.payload->>'kind' = 'visit' AND {o}.payload->>'kind' = 'visit'
         AND {o}.event_time = {r}.event_time
         AND COALESCE({r}.payload->>'url', '') <> '' AND {o}.payload->>'url' = {r}.payload->>'url'"
    )
}

/// 画面が 1 件に畳んで出す、同じ記録のほかの行（`(識別子, 印の付き方)`。行ロックを取る）（code.md R7）。
///
/// 畳み方は `day_records` の読み出しと同じ 2 つ: 同じ `content_hash` の行（`day_records::fetch_sql`・`core.event_folded`）と、
/// 2 台の PC から届いた同じ訪問（`fold_visits`。時刻と URL が同じ）。代表の行だけに付け外しすると、
/// 畳んだほかの行は印なしで残る（画面は印ありと出す）・ほかの行の印を外せない。消した行も含める（戻したときに印を持つ）。
/// 滞在は畳まない（作り直しが持つ）。
async fn fold_group(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> sqlx::Result<Vec<(Uuid, Option<String>)>> {
    let ids: Vec<Uuid> = sqlx::query_scalar(&format!(
        "SELECT o.id FROM core.event r JOIN core.event o ON {same_hash}
          WHERE r.id = $1
         UNION
         SELECT o.id FROM core.event r JOIN core.event o ON {same_visit}
          WHERE r.id = $1",
        same_hash = folded_by_hash_sql("r", "o"),
        same_visit = folded_visit_sql("r", "o"),
    ))
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    sqlx::query_as(
        "SELECT id, withheld_by FROM core.event WHERE id = ANY($1) ORDER BY id FOR UPDATE",
    )
    .bind(&ids)
    .fetch_all(&mut **tx)
    .await
}

/// 離席の記録（`c02-window` の `kind = 'idle'`。`transition` が `enter` / `leave`）の対の行（`(識別子, 印の付き方)`。行ロックを取る）
/// （D35（仮））。同じ利用者・同じ端末・同じ時刻で `transition` が逆のもの。離席でなければ・対が無ければ空。
/// 1 日の画面の離席の行は戻った後は「戻った」、離席の間は「離席した」から作るので、付け外しは対にそろえる。
async fn idle_pair(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> sqlx::Result<Vec<(Uuid, Option<String>)>> {
    sqlx::query_as(
        "SELECT o.id, o.withheld_by FROM core.event r JOIN core.event o
            ON o.user_id = r.user_id AND o.logical_source = r.logical_source
           AND o.device_id IS NOT DISTINCT FROM r.device_id
           AND o.event_time = r.event_time AND o.id <> r.id
          WHERE r.id = $1 AND r.logical_source = 'c02-window'
            AND r.payload->>'kind' = 'idle' AND o.payload->>'kind' = 'idle'
            AND r.payload->>'transition' IN ('enter','leave')
            AND o.payload->>'transition' IN ('enter','leave')
            AND o.payload->>'transition' <> r.payload->>'transition'
          ORDER BY o.id FOR UPDATE OF o",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await
}

/// 指定した 1 件と一緒に付け外しする、ほかの行: 畳んで 1 件に見える同じ記録（`fold_group`）と、離席の対（`idle_pair`）。
async fn companions(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> sqlx::Result<Vec<(Uuid, Option<String>)>> {
    let mut rows = fold_group(tx, id).await?;
    for pair in idle_pair(tx, id).await? {
        if !rows.iter().any(|(i, _)| *i == pair.0) {
            rows.push(pair);
        }
    }
    Ok(rows)
}

/// 1 行に 1 件の印を付けて台帳に積む。印の無い行は付けて true、時間帯の印の行は 1 件の印を重ねる（D21。付けた時刻は動かさない）。
async fn put_user_mark(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    user: Uuid,
    source: &str,
    current: Option<&str>,
    action: &str,
) -> sqlx::Result<bool> {
    let sql = match current {
        None => "UPDATE core.event SET withheld_at = now(), withheld_by = $2 WHERE id = $1",
        Some(MARK_SPAN) => "UPDATE core.event SET withheld_by = $2 WHERE id = $1",
        Some(_) => return Ok(false),
    };
    sqlx::query(sql)
        .bind(id)
        .bind(MARK_USER)
        .execute(&mut **tx)
        .await?;
    ledger(tx, id, user, source, action, MARK_USER).await?;
    Ok(current.is_none())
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
    let current = row.withheld_by.as_deref();
    let own = u64::from(
        put_user_mark(
            &mut tx,
            id,
            row.user_id,
            &row.logical_source,
            current,
            action,
        )
        .await?,
    );
    if row.logical_source == crate::stay::SOURCE {
        // 滞在なら、その時間を新しい時間帯として持つ
        if matches!(current, None | Some(MARK_SPAN)) {
            spread_to_span(&mut tx, &row, id, action).await?;
        }
    } else {
        // 畳んで 1 件に見える同じ記録のほかの行にも付ける（code.md R7）。件数は指定した 1 件だけ
        for (other, mark) in companions(&mut tx, id).await? {
            put_user_mark(
                &mut tx,
                other,
                row.user_id,
                &row.logical_source,
                mark.as_deref(),
                action,
            )
            .await?;
        }
    }
    // 気分は同じ紐づけ先の全部に付ける（D30（仮））。件数は指定した 1 件だけ。
    if let Some(key) = feeling_target(&row.logical_source, &row.payload) {
        let keys = feeling_keys(&mut tx, row.user_id, &key.0, &key.1).await?;
        let rest: Vec<(Uuid,)> = sqlx::query_as(
            "UPDATE core.event SET withheld_at = now(), withheld_by = $5
              WHERE user_id = $1 AND logical_source = $2 AND id <> $6
                AND payload->'target'->>'kind' = $3
                AND COALESCE(payload->'target'->>'date', payload->'target'->>'stay') = ANY($4)
                AND withheld_at IS NULL
              RETURNING id",
        )
        .bind(row.user_id)
        .bind(&row.logical_source)
        .bind(&key.0)
        .bind(&keys)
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

/// 印を外す（確認済みの指定は口で見る）。応答の件数は印が外れた 1 件だけを数える。
///
/// - `'user'`: 外す。ただし滞在の印の範囲に入る種類で有効な時間帯に入っていれば `'user:span'` へ移して印を保つ（件数 0。D17（仮））。
///   滞在なら、その滞在の時間帯をやめる（ほかの有効な時間帯に重なれば `'user:span'` で残る）。
/// - `'user:span'`: 滞在なら時間帯のうちその滞在の時間に入る部分だけをやめる。滞在以外は外せない（`HeldByStay`）。
/// - 滞在以外は、画面が 1 件に畳んで出す同じ記録の行（`fold_group`）も同じに扱う（code.md R7）。
pub async fn release(
    pool: &PgPool,
    id: Uuid,
    requested_user: Option<Uuid>,
) -> Result<u64, WithholdError> {
    let mut tx = pool.begin().await?;
    let row = target_row(&mut tx, id, requested_user).await?;
    let is_stay = row.logical_source == crate::stay::SOURCE;
    if is_stay && row.withheld_by.is_some() {
        let released = release_stay(&mut tx, &row, id).await?;
        tx.commit().await?;
        return Ok(released);
    }
    // 畳んで 1 件に見える同じ記録の行（指定した行が先頭）。どれかに 1 件の印があれば、その全部を外す（code.md R7）
    let mut group = vec![(id, row.withheld_by.clone())];
    if !is_stay {
        group.extend(companions(&mut tx, id).await?);
    }
    let own_marked: Vec<Uuid> = group
        .iter()
        .filter(|(_, m)| m.as_deref() == Some(MARK_USER))
        .map(|(i, _)| *i)
        .collect();
    // 1 件で付けた印が 1 つも無く、畳んだ行のどれかが滞在の印を持つ（読み出しは畳んだ行を滞在の印と出す）なら 409。
    // 代表の行の印だけで見ると、代表に印が無くほかの行だけが滞在の印のとき、黙って件数 0 を返す（code.md R19）
    let held = group
        .iter()
        .find(|(_, m)| m.as_deref() == Some(MARK_SPAN))
        .map(|(i, _)| *i);
    if let (true, Some(held)) = (own_marked.is_empty(), held) {
        // 戻り値で捨てるので tx は commit されない（何も書いていない）
        return Err(WithholdError::HeldByStay(
            stays_holding(&mut tx, held).await?,
        ));
    }
    // 外した後も印が残る行があるか（滞在の印のままの行・滞在の印へ移した行）
    let mut kept = group.iter().any(|(_, m)| m.as_deref() == Some(MARK_SPAN));
    let mut ids: Vec<Uuid> = Vec::new();
    for member in own_marked {
        if kept_by_span(&mut tx, member).await? {
            sqlx::query("UPDATE core.event SET withheld_by = $2 WHERE id = $1")
                .bind(member)
                .bind(MARK_SPAN)
                .execute(&mut *tx)
                .await?;
            ledger(
                &mut tx,
                member,
                row.user_id,
                &row.logical_source,
                RELEASE,
                MARK_USER,
            )
            .await?;
            kept = true;
        } else {
            ids.push(member);
        }
    }
    // 件数は、指定した 1 件（畳んだ同じ記録の行を含む）の印が外れたときだけ 1
    let own = u64::from(!ids.is_empty() && !kept);
    if let Some(key) = feeling_target(&row.logical_source, &row.payload) {
        let keys = feeling_keys(&mut tx, row.user_id, &key.0, &key.1).await?;
        let rest: Vec<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM core.event
              WHERE user_id = $1 AND logical_source = $2 AND id <> $5
                AND payload->'target'->>'kind' = $3
                AND COALESCE(payload->'target'->>'date', payload->'target'->>'stay') = ANY($4)
                AND withheld_by = 'user'",
        )
        .bind(row.user_id)
        .bind(&row.logical_source)
        .bind(&key.0)
        .bind(&keys)
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
        ids.extend(rest.into_iter().map(|(i,)| i));
    }
    ids.sort();
    ids.dedup();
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
    }
    tx.commit().await?;
    Ok(own)
}

/// 気分の書き込み（取り込み口）が保存と同じまとまりで呼ぶ。同じ紐づけ先に 1 件で付けた印の記録があれば、
/// 新しい記録にも印を付けて台帳に積む（D30（仮））。滞在の紐づけ先は同じ行に出る滞在の全部（`feeling_keys`。D37（仮））。付けたら true。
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
    let keys = feeling_keys(tx, user, kind, &key).await?;
    let marked = sqlx::query(
        "UPDATE core.event SET withheld_at = now(), withheld_by = $5
          WHERE id = $6
            AND EXISTS (
              SELECT 1 FROM core.event o
               WHERE o.user_id = $1 AND o.logical_source = $2 AND o.id <> $6
                 AND o.payload->'target'->>'kind' = $3
                 AND COALESCE(o.payload->'target'->>'date', o.payload->'target'->>'stay') = ANY($4)
                 AND o.withheld_by = 'user')",
    )
    .bind(user)
    .bind(crate::feelings::SOURCE)
    .bind(kind)
    .bind(&keys)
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

/// 離席の記録の書き込み（取り込み口）が保存と同じまとまりで呼ぶ。対の記録（同じ端末・同じ時刻で `transition` が逆）に
/// 1 件で付けた印があれば、新しい記録にも印を付けて台帳に積む（D35（仮））。付けたら true。離席の記録でなければ何もしない（錠も取らない）。
pub(crate) async fn inherit_idle_pair_mark(
    tx: &mut Transaction<'_, Postgres>,
    stored: &crate::IngestRequest,
) -> sqlx::Result<bool> {
    let p = &stored.payload;
    if stored.logical_source != "c02-window"
        || p.get("kind").and_then(|v| v.as_str()) != Some("idle")
        || !matches!(
            p.get("transition").and_then(|v| v.as_str()),
            Some("enter" | "leave")
        )
    {
        return Ok(false);
    }
    lock_user(tx, stored.user_id).await?;
    let marked = sqlx::query(
        "UPDATE core.event n SET withheld_at = now(), withheld_by = $2
          WHERE n.id = $1 AND n.withheld_at IS NULL
            AND EXISTS (
              SELECT 1 FROM core.event o
               WHERE o.user_id = n.user_id AND o.logical_source = n.logical_source
                 AND o.device_id IS NOT DISTINCT FROM n.device_id
                 AND o.event_time = n.event_time AND o.id <> n.id
                 AND o.payload->>'kind' = 'idle'
                 AND o.payload->>'transition' IN ('enter','leave')
                 AND o.payload->>'transition' <> n.payload->>'transition'
                 AND o.withheld_by = 'user')",
    )
    .bind(stored.id)
    .bind(MARK_USER)
    .execute(&mut **tx)
    .await?
    .rows_affected()
        > 0;
    if marked {
        ledger(
            tx,
            stored.id,
            stored.user_id,
            &stored.logical_source,
            WITHHOLD,
            MARK_USER,
        )
        .await?;
    }
    Ok(marked)
}

/// 取り込み口が保存と同じまとまりで呼ぶ。画面が 1 件に畳んで出す同じ記録のほかの行（`fold_group`。同じ `content_hash`・
/// 2 台の PC から届いた同じ訪問）に 1 件で付けた印があれば、後から届いた新しい行にも印を付けて台帳に積む（D38・Q6。code.md R22）。
/// 付けたら true。滞在は畳まないので何もしない（錠も取らない）。離席の対を継ぐ `inherit_idle_pair_mark` と同じ形。
///
/// **1 件ずつ保存する取り込み（`Settle::InTx`）だけが呼ぶ。** 書庫の格納（`Settle::Later`）は 1 件ごとに錠を取らず、
/// 格納の直後の書庫の見回り（`mark_archive_arrivals`）が `inherit_fold_marks` でまとめて継ぐ（code.md R20・R28）。
pub(crate) async fn inherit_fold_mark(
    tx: &mut Transaction<'_, Postgres>,
    stored: &crate::IngestRequest,
) -> sqlx::Result<bool> {
    if stored.logical_source == crate::stay::SOURCE {
        return Ok(false);
    }
    lock_user(tx, stored.user_id).await?;
    let group = fold_group(tx, stored.id).await?;
    if !group.iter().any(|(_, m)| m.as_deref() == Some(MARK_USER)) {
        return Ok(false);
    }
    // 時間帯の印（`user:span`）だけの行は 1 件の印へ上げる（付けるときの `put_user_mark` と同じ。D21。付けた時刻は動かさない）。
    // 上げないと、時間帯の印を外したときにこの行だけが外れ、仲間は `user` のまま残る（code.md R32）
    let marked = sqlx::query(
        "UPDATE core.event SET withheld_at = COALESCE(withheld_at, now()), withheld_by = $2
          WHERE id = $1 AND (withheld_at IS NULL OR withheld_by = $3)",
    )
    .bind(stored.id)
    .bind(MARK_USER)
    .bind(MARK_SPAN)
    .execute(&mut **tx)
    .await?
    .rows_affected()
        > 0;
    if marked {
        ledger(
            tx,
            stored.id,
            stored.user_id,
            &stored.logical_source,
            WITHHOLD,
            MARK_USER,
        )
        .await?;
    }
    Ok(marked)
}

/// 取り込み口が、外部識別子の一致で既存の行を書き換えた（`Update::Applied`）ときに、保存と同じまとまりで呼ぶ（code.md R43）。
/// `updated` は書き換えた後の行（識別子と、時刻・本文・payload・終わりは書き換えた後の DB の行から読んだ値。code.md R50）。
/// 呼ぶ側は、既存の行を書き換える前に印の錠（`lock_user`）を取っておくこと（錠の順。code.md R46）。ここでの取り直しは素通りする。新しく入った行と同じ判定で印を見直す:
/// 時刻が有効な時間帯か印を持つ滞在の時間へ移った位置（D20（仮）・D29（仮））、離席の対（D35（仮））、
/// 内容ハッシュが変わって入った畳む仲間の 1 件の印（D38）。加えて、この行が 1 件の印を持ったまま印の無い仲間に
/// 入ったら仲間にも付ける（読み出しは畳んだ行を「出さない」と出すので、仲間が印なしで残ると R7 の食い違いになる）。
/// 印を足すだけで外さない（時間帯の外へ移った行の印は残る。厳しい側）。1 件ずつ保存する取り込み（`Settle::InTx`）だけが呼ぶ
/// —— 書庫の格納は見回り（`mark_archive_arrivals`）が時間帯の範囲と格納の結果の行で拾う。
pub(crate) async fn recheck_updated(
    tx: &mut Transaction<'_, Postgres>,
    updated: &crate::IngestRequest,
) -> sqlx::Result<()> {
    let located = stay_store::is_located_arrival(tx, updated).await?;
    mark_ingested(tx, updated, located).await?;
    inherit_idle_pair_mark(tx, updated).await?;
    inherit_fold_mark(tx, updated).await?;
    if updated.logical_source == crate::stay::SOURCE {
        return Ok(());
    }
    let own: Option<String> =
        sqlx::query_scalar("SELECT withheld_by FROM core.event WHERE id = $1")
            .bind(updated.id)
            .fetch_one(&mut **tx)
            .await?;
    if own.as_deref() == Some(MARK_USER) {
        for (other, mark) in fold_group(tx, updated.id).await? {
            put_user_mark(
                tx,
                other,
                updated.user_id,
                &updated.logical_source,
                mark.as_deref(),
                WITHHOLD,
            )
            .await?;
        }
    }
    Ok(())
}

/// 書庫の見回り（`stay_store::mark_archive_arrivals`）が、格納を commit した後に 1 つのまとまりで呼ぶ。
/// `rows`（格納の結果が返した DB の行。入れた行も重複だった既存の行も）のうち、畳んで 1 件に見える仲間の行
/// （`fold_group` と同じ 2 つの畳み方）に 1 件で付けた印がある行に印を付けて台帳に積む（D38・Q6 の書庫の置き場。
/// code.md R28）。付けた件数を返す。滞在は畳まないので外れる。時間帯の印（`user:span`）だけの行は 1 件の印へ上げる（code.md R32）。
///
/// 呼ぶ側が印の錠（`lock_user`）を持っていること。格納は commit 済みなので、この後に仲間へ印を付ける求めは
/// その畳み方でこの行も見て付ける —— 錠は付け外しの求めと同じ時に読み書きしないためだけに要る。
pub(crate) async fn inherit_fold_marks(
    tx: &mut Transaction<'_, Postgres>,
    user: Uuid,
    rows: &[Uuid],
) -> sqlx::Result<u64> {
    if rows.is_empty() {
        return Ok(0);
    }
    let marked: Vec<(Uuid, String)> = sqlx::query_as(&format!(
        "UPDATE core.event n SET withheld_at = COALESCE(n.withheld_at, now()), withheld_by = $3
          WHERE n.id = ANY($2) AND n.user_id = $1 AND (n.withheld_at IS NULL OR n.withheld_by = $4)
            AND (EXISTS (SELECT 1 FROM core.event o WHERE {same_hash} AND o.withheld_by = $3)
              OR EXISTS (SELECT 1 FROM core.event o WHERE {same_visit} AND o.withheld_by = $3))
          RETURNING n.id, n.logical_source",
        same_hash = folded_by_hash_sql("n", "o"),
        same_visit = folded_visit_sql("n", "o"),
    ))
    .bind(user)
    .bind(rows)
    .bind(MARK_USER)
    .bind(MARK_SPAN)
    .fetch_all(&mut **tx)
    .await?;
    for (id, source) in &marked {
        ledger(tx, *id, user, source, WITHHOLD, MARK_USER).await?;
    }
    Ok(marked.len() as u64)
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
        WithholdError::HeldByStay(_) => (StatusCode::CONFLICT, "withheld_by_stay".into()),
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

/// 外す求めの 409 の本文（`stays`: 今読める滞在の識別子。D17（仮））。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct WithheldByStay {
    reason: &'static str,
    stays: Vec<Uuid>,
}

/// 記録 1 件の「衛星に出さない」の印を外す。確認済みの指定（`confirmed: true`）が要る。
#[utoipa::path(post, path = "/records/withhold/release", request_body = ReleaseRequest,
    responses((status = 200, body = ReleaseResponse), (status = 400), (status = 401), (status = 403),
              (status = 404), (status = 409, body = WithheldByStay)))]
pub async fn release_post(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<ReleaseRequest>,
) -> axum::response::Response {
    // `Result<_, Response>` にしない（`Err` が大きく clippy の `result_large_err` に当たる）。
    use axum::response::IntoResponse;
    if let Err(denied) = web_session_only(&app, &headers).await {
        return denied.into_response();
    }
    if !req.confirmed {
        return (StatusCode::BAD_REQUEST, "confirm_required").into_response();
    }
    match release(&app.pool, req.id, req.user_id).await {
        Ok(released) => Json(ReleaseResponse { released }).into_response(),
        Err(WithholdError::HeldByStay(stays)) => (
            StatusCode::CONFLICT,
            Json(WithheldByStay {
                reason: "withheld_by_stay",
                stays,
            }),
        )
            .into_response(),
        Err(e) => refusal(e, "records.withhold_release").into_response(),
    }
}
