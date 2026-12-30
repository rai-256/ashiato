// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星が記録を読む門（ST45）。承認・期間とページ・欄の除去・台帳はここに集める（design D2・D26）。
//!
//! 衛星に記録を渡す経路は [`read_page`] だけ。HTTP のハンドラ（`satellite_api.rs`）はパラメータを読んで
//! 呼び、本文を組むだけで、素の記録の表を自分では読まない。

pub mod strip;

use std::collections::{BTreeSet, HashSet};

use axum::http::StatusCode;
use base64::Engine as _;
use chrono::{DateTime, SecondsFormat, SubsecRound as _, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::export;
use crate::pause;
use crate::stay_store::{self, LocationScope};
use crate::withhold;
use strip::{Candidate, FieldRow, StripInput};

/// 1 回に返す記録の上限（D5（仮））。
pub const PAGE_SIZE: usize = 1000;
/// 利用者の番号（1 人。FR-29）。読んだ記録の持ち主（承認の行の利用者）が決まる前の台帳の行に使う。
const USER_ID: Uuid = Uuid::nil();
/// 台帳のリクエストの行に残すサーバの版。
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
/// カーソルの形の版。
const CURSOR_VERSION: u32 = 1;

/// 求めた衛星と資格情報 1 本の番号。
#[derive(Debug, Clone, Copy)]
pub struct SatelliteCaller {
    pub satellite: Uuid,
    pub credential: Uuid,
}

/// クエリ文字列から読んだままのパラメータ。値の意味は [`read_page`] が確かめる。
#[derive(Debug, Default, Clone)]
pub struct RawQuery {
    /// クエリ文字列を読めなかった、または既知のパラメータが 2 つ以上ある。
    pub malformed: bool,
    pub kind: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub cursor: Option<String>,
}

impl RawQuery {
    /// 名前と値の組から作る。知らない名前は無視する（D4（仮））。
    pub fn from_pairs(pairs: Result<Vec<(String, String)>, ()>) -> Self {
        let Ok(pairs) = pairs else {
            return Self {
                malformed: true,
                ..Self::default()
            };
        };
        let mut query = Self::default();
        for (name, value) in pairs {
            let slot = match name.as_str() {
                "kind" => &mut query.kind,
                "from" => &mut query.from,
                "to" => &mut query.to,
                "cursor" => &mut query.cursor,
                _ => continue,
            };
            if slot.replace(value).is_some() {
                query.malformed = true;
            }
        }
        query
    }
}

/// 断る理由（D4（仮）の順）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    InvalidQuery,
    UnknownKind,
    FieldOnlyKind,
    NotApproved,
    InvalidCursor,
}

impl Refusal {
    /// 本文の `error` と、台帳の `result` の値。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidQuery => "invalid_query",
            Self::UnknownKind => "unknown_kind",
            Self::FieldOnlyKind => "field_only_kind",
            Self::NotApproved => "not_approved",
            Self::InvalidCursor => "invalid_cursor",
        }
    }

    pub fn status(self) -> StatusCode {
        match self {
            Self::NotApproved => StatusCode::FORBIDDEN,
            _ => StatusCode::BAD_REQUEST,
        }
    }
}

/// 記録 1 件の形（版 1 に凍る 10 個のフィールド。D6）。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct SatelliteRecord {
    /// 記録の識別子。
    pub id: Uuid,
    /// 論理ソースの名前。
    pub logical_source: String,
    /// 論理ソースの今の種類の名前（リクエストした種類）。
    pub kind: String,
    /// 出来事の時刻（秒の小数 6 桁の UTC）。
    pub event_time: String,
    /// 出来事の終わりの時刻（秒の小数 6 桁の UTC）。無ければ `null`。
    #[schema(required = true)]
    pub end_time: Option<String>,
    /// 出来事の時刻の UTC からのずれ（分）。
    pub tz_offset_min: i32,
    /// タイムゾーンの識別子。
    pub tz_id: String,
    /// 由来（`collected`・`authored`・`derived`）。
    pub origin: String,
    /// 記録が書かれた時点の版。
    pub schema_version: i32,
    /// 解析した値（承認していない種類の欄を除いたもの）。
    #[schema(value_type = Object)]
    pub payload: Value,
}

/// 返すページ。記録は 1 件ずつ 1 回だけバイト列にしたもの（台帳の表現のハッシュと同じバイト列）。
#[derive(Debug)]
pub struct Page {
    pub records: Vec<Vec<u8>>,
    pub next_cursor: Option<String>,
}

impl Page {
    /// 200 の本文。記録のバイト列は整形し直さずそのまま埋める。
    pub fn body(&self) -> Vec<u8> {
        let mut out = br#"{"records":["#.to_vec();
        for (i, record) in self.records.iter().enumerate() {
            if i > 0 {
                out.push(b',');
            }
            out.extend_from_slice(record);
        }
        out.extend_from_slice(br#"],"next_cursor":"#);
        match &self.next_cursor {
            // base64url の文字だけなので、引用符でくるむだけでよい
            Some(cursor) => out.extend_from_slice(format!("\"{cursor}\"").as_bytes()),
            None => out.extend_from_slice(b"null"),
        }
        out.push(b'}');
        out
    }
}

/// [`read_page`] の答え。
#[derive(Debug)]
pub enum Answer {
    Page(Page),
    /// 組み終えた本文（導いた結果のエンドポイント。CH38）。
    Json(Vec<u8>),
    Refused(Refusal),
}

impl Answer {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::Page(_) | Self::Json(_) => StatusCode::OK,
            Self::Refused(r) => r.status(),
        }
    }
}

/// 台帳のリクエストの行に残す、リクエストの材料。読めたものだけが入る。
///
/// 呼び出し側が持ち、[`read_page`] が読めたものから埋める。途中で落ちても、読めていたものは
/// [`record_internal`] の `internal` の行に残る（review/code.md R2）。
#[derive(Debug, Default, Clone)]
pub struct RequestRow {
    /// 読んだ記録の持ち主（承認の行の利用者）。承認を引く前に断ったときは空で、行には [`USER_ID`] が入る（review/code.md R9）。
    pub(crate) user: Option<Uuid>,
    pub(crate) kind_id: Option<i16>,
    pub(crate) from: Option<DateTime<Utc>>,
    pub(crate) to: Option<DateTime<Utc>>,
    pub(crate) after: Option<(DateTime<Utc>, Uuid)>,
    /// 読んだエンドポイントの道。`None` は記録を読むエンドポイント（CH38 D5（仮））。衛星の口は口に入る前に `satellite_api::request_row` が入れ、口の中では入れ直さない（review/code.md R10・R15）。
    pub(crate) endpoint: Option<&'static str>,
    /// リクエストが参照した種類の番号（計算に使ったかどうかに依らない）。`None` は `kind_id` から作る（記録を読むエンドポイント）。
    pub(crate) kinds: Option<Vec<i16>>,
}

/// 台帳のリクエストの行を足して、書いた順の番号を返す。
pub(crate) async fn insert_request(
    conn: &mut PgConnection,
    caller: SatelliteCaller,
    now: DateTime<Utc>,
    row: &RequestRow,
    result: &str,
    returned: usize,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO core.satellite_read_request
           (user_id, at, satellite_id, credential_id, kind_id, period_from, period_to,
            after_time, after_id, result, returned, server_version, endpoint, kinds)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                 $14, $13)
         RETURNING seq",
    )
    .bind(row.user.unwrap_or(USER_ID))
    .bind(now)
    .bind(caller.satellite)
    .bind(caller.credential)
    .bind(row.kind_id)
    .bind(row.from)
    .bind(row.to)
    .bind(row.after.map(|(t, _)| t))
    .bind(row.after.map(|(_, id)| id))
    .bind(result)
    .bind(i32::try_from(returned).unwrap_or(i32::MAX))
    .bind(SERVER_VERSION)
    // このリクエストが参照した種類の番号（記録を読むエンドポイントはリクエストした種類 1 つ、導いた結果の 2 つの口は
    // `stay` と `place` の 2 つ。断った行でも同じ）。種類が読めなければ空の配列（NULL にしない: 新しく書く行は明示する）
    .bind(
        row.kinds
            .clone()
            .unwrap_or_else(|| row.kind_id.map_or_else(Vec::new, |k| vec![k])),
    )
    // 既定は記録を読むエンドポイント。道の正本は `satellite_api::RECORDS_ROUTE` だけ（review/code.md R15）
    .bind(row.endpoint.unwrap_or(crate::satellite_api::RECORDS_ROUTE))
    .fetch_one(conn)
    .await
}

/// どこかで落ちたときの書き直し。記録の行を持たない結果 `internal` のリクエストの行を、
/// 読み出しの記録とは別のトランザクションで足す（D8（仮））。`row` は落ちるまでに読めたリクエストの材料
/// （種類・期間・カーソルの位置。review/code.md R2）。
pub async fn record_internal(
    pool: &PgPool,
    caller: SatelliteCaller,
    now: DateTime<Utc>,
    row: &RequestRow,
) -> Result<(), sqlx::Error> {
    let mut conn = pool.acquire().await?;
    insert_request(&mut conn, caller, now, row, "internal", 0)
        .await
        .map(|_| ())
}

/// 読み出しのトランザクションを始める。承認と記録の読み出しを同じ見え方で行う（D3）。
pub async fn begin(pool: &PgPool) -> Result<Transaction<'static, Postgres>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

fn micros(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Micros, true)
}

/// オフセットを持つ RFC 3339 の時刻だけを受ける（D4（仮））。秒の小数は書かれたまま（切らない）。
fn parse_exact(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

/// 秒の小数をマイクロ秒（DB の `timestamptz` とカーソルの時刻の細かさ）へ**切り上げる**。
/// 記録の時刻 `e` はマイクロ秒で持つので、`e >= t ⇔ e >= ceil(t)`・`e < t ⇔ e < ceil(t)` が成り立ち、
/// 「from 以上 to 未満」の期間が変わらない（切り捨てると期間の外の記録が入り、入るべき記録が落ちる。review/code.md R19）。
/// 7 桁以上の `from`・`to` でも、カーソルはこの値で一致を見る（review/code.md R7）。
fn ceil_micros(t: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let cut = t.trunc_subsecs(6);
    if cut == t {
        Some(t)
    } else {
        cut.checked_add_signed(chrono::TimeDelta::microseconds(1))
    }
}

/// [`parse_exact`] の後に [`ceil_micros`]。
fn parse_time(text: &str) -> Option<DateTime<Utc>> {
    parse_exact(text).and_then(ceil_micros)
}

#[derive(Serialize, Deserialize)]
struct CursorBody {
    v: u32,
    kind: String,
    from: String,
    to: String,
    after: (String, String),
}

pub(crate) fn encode_cursor(
    kind: &str,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    after: (DateTime<Utc>, Uuid),
) -> String {
    let body = CursorBody {
        v: CURSOR_VERSION,
        kind: kind.to_owned(),
        from: micros(from),
        to: micros(to),
        after: (micros(after.0), after.1.to_string()),
    };
    // 文字列だけの構造体なので、JSON にするのは失敗しない
    let json = serde_json::to_vec(&body).unwrap_or_default();
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(json)
}

/// カーソルを読む。読めない・版が違う・`kind`・`from`・`to` がリクエストと違うものは `None`。
pub(crate) fn decode_cursor(
    text: &str,
    kind: &str,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Option<(DateTime<Utc>, Uuid)> {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(text)
        .ok()?;
    let body: CursorBody = serde_json::from_slice(&bytes).ok()?;
    if body.v != CURSOR_VERSION
        || body.kind != kind
        || parse_time(&body.from)? != from
        || parse_time(&body.to)? != to
    {
        return None;
    }
    Some((parse_time(&body.after.0)?, body.after.1.parse().ok()?))
}

/// 断りを台帳に書いて返す。
pub(crate) async fn refuse(
    conn: &mut PgConnection,
    caller: SatelliteCaller,
    now: DateTime<Utc>,
    row: &RequestRow,
    refusal: Refusal,
) -> Result<Answer, sqlx::Error> {
    insert_request(conn, caller, now, row, refusal.as_str(), 0).await?;
    Ok(Answer::Refused(refusal))
}

/// `from`・`to` を読む。どちらかが無い・読めない・`from` が `to` より前でないときは `None`。
pub(crate) fn read_period(query: &RawQuery) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    if query.malformed {
        return None;
    }
    // 順序は書かれたままの値で見る（同じマイクロ秒の中の from < to を断らない。review/code.md R19）
    parse_exact(query.from.as_deref()?)
        .zip(parse_exact(query.to.as_deref()?))
        .filter(|(f, t)| f < t)
        .and_then(|(f, t)| ceil_micros(f).zip(ceil_micros(t)))
}

/// 断る前に、読めた時刻だけをリクエストの行へ写す。
pub(crate) fn note_times(query: &RawQuery, row: &mut RequestRow) {
    if !query.malformed {
        row.from = query.from.as_deref().and_then(parse_time);
        row.to = query.to.as_deref().and_then(parse_time);
    }
}

/// 承認・期間・ページ・欄の除去を通した記録を 1 ページ返し、台帳のリクエストの行と記録の行を足す（D2・D3・D5（仮））。
///
/// `conn` は [`begin`] のトランザクション。呼び出し側が読み出しの記録の行を足してから commit する（D8（仮））。
/// 断りの場合も台帳のリクエストの行を足す。`row` は空で渡し、読めたリクエストの材料がここに入る
/// （落ちたときに呼び出し側が [`record_internal`] へ渡す）。
pub async fn read_page(
    conn: &mut PgConnection,
    caller: SatelliteCaller,
    query: &RawQuery,
    now: DateTime<Utc>,
    row: &mut RequestRow,
) -> Result<Answer, sqlx::Error> {
    // 1. パラメータ（invalid_query）
    let period = match (&query.kind, &query.from, &query.to) {
        (Some(kind), Some(_), Some(_)) if !kind.is_empty() => read_period(query),
        _ => None,
    };
    let (Some(kind_name), Some((from, to))) = (query.kind.as_deref(), period) else {
        // 読めた時刻だけ台帳に残す
        note_times(query, row);
        return refuse(conn, caller, now, row, Refusal::InvalidQuery).await;
    };
    row.from = Some(from);
    row.to = Some(to);

    // 2. 種類の名前（unknown_kind・field_only_kind。承認より先）
    let Some((kind_id, field_only)) = lookup_kind(conn, kind_name).await? else {
        return refuse(conn, caller, now, row, Refusal::UnknownKind).await;
    };
    row.kind_id = Some(kind_id);
    if field_only {
        return refuse(conn, caller, now, row, Refusal::FieldOnlyKind).await;
    }

    // 3. 承認（not_approved）。有効な読む承認の行で決める（D3）
    let approvals = load_approvals(conn, caller).await?;
    let Some(user) = approvals.user_of(kind_name) else {
        return refuse(conn, caller, now, row, Refusal::NotApproved).await;
    };
    row.user = Some(user);

    // 4. カーソル（invalid_cursor）
    if let Some(text) = &query.cursor {
        let Some(after) = decode_cursor(text, kind_name, from, to) else {
            return refuse(conn, caller, now, row, Refusal::InvalidCursor).await;
        };
        row.after = Some(after);
    }

    // 5・6. 記録を集める（ページで区切る。1 件多く取って次のページの有無を知る）
    let reader = Reader {
        kind_id,
        kind_name,
        user,
        approved: &approvals.kinds,
    };
    let span = Span {
        from: Some(from),
        to: Some(to),
        after: row.after,
        ..Span::default()
    };
    let gathered = gather(conn, &reader, &span, &Filter::default(), Some(PAGE_SIZE)).await?;
    let next_cursor = match (gathered.has_next, gathered.items.last()) {
        (true, Some(last)) => Some(encode_cursor(
            kind_name,
            from,
            to,
            (last.event_time, last.ledger.event_id),
        )),
        _ => None,
    };
    let (records, ledger): (Vec<Vec<u8>>, Vec<LedgerRecord>) = gathered
        .items
        .into_iter()
        .map(|g| (g.bytes, g.ledger))
        .unzip();

    // 7. 台帳（リクエストの行と記録の行）
    let seq = insert_request(conn, caller, now, row, "ok", records.len()).await?;
    insert_records(conn, seq, user, &ledger, ROLE_RETURNED).await?;

    Ok(Answer::Page(Page {
        records,
        next_cursor,
    }))
}

/// 台帳の記録の行の役割: 衛星に返した記録。
pub const ROLE_RETURNED: &str = "returned";
/// 台帳の記録の行の役割: 返さず、導いた結果の計算の材料にした記録（CH38 D3（仮））。
pub const ROLE_USED: &str = "used";

/// 種類の名前から（番号, 欄だけの種類か）を引く。
pub async fn lookup_kind(
    conn: &mut PgConnection,
    name: &str,
) -> Result<Option<(i16, bool)>, sqlx::Error> {
    sqlx::query_as("SELECT id, field_only FROM core.data_kind WHERE name = $1")
        .bind(name)
        .fetch_optional(conn)
        .await
}

/// 衛星の有効な読む承認。
#[derive(Debug)]
pub struct Approvals {
    /// （種類の名前, 承認した利用者）。
    rows: Vec<(String, Uuid)>,
    /// 承認した種類の名前（欄の除去に渡す）。
    pub kinds: HashSet<String>,
}

impl Approvals {
    /// 種類 `kind` を承認した利用者。承認が無ければ `None`。
    pub fn user_of(&self, kind: &str) -> Option<Uuid> {
        self.rows
            .iter()
            .find(|(name, _)| name == kind)
            .map(|(_, user)| *user)
    }
}

/// 有効な読む承認の行を引く（承認の照会はここだけ。D3）。
pub async fn load_approvals(
    conn: &mut PgConnection,
    caller: SatelliteCaller,
) -> Result<Approvals, sqlx::Error> {
    let rows: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT k.name, a.user_id
           FROM core.satellite_approval a JOIN core.data_kind k ON k.id = a.kind_id
          WHERE a.satellite_id = $1 AND a.direction = 'read' AND a.revoked_at IS NULL",
    )
    .bind(caller.satellite)
    .fetch_all(conn)
    .await?;
    let kinds = rows.iter().map(|(name, _)| name.clone()).collect();
    Ok(Approvals { rows, kinds })
}

/// [`gather`] が読む種類。承認の後に作る。
#[derive(Debug)]
pub struct Reader<'a> {
    pub kind_id: i16,
    pub kind_name: &'a str,
    pub user: Uuid,
    pub approved: &'a HashSet<String>,
}

/// 集める範囲。`None` は縛らない。
///
/// - 記録を読むエンドポイント: `from`・`to` と、ページの続き `after`（含まない）
/// - 滞在の場所の材料（D14（仮））: `from`・`to` を縛らず、`upto`（始まりの時刻と識別子の組。含む）までを最初から
#[derive(Debug, Default, Clone, Copy)]
pub struct Span {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub after: Option<(DateTime<Utc>, Uuid)>,
    pub upto: Option<(DateTime<Utc>, Uuid)>,
}

/// 論理ソースと由来の絞り込み。`None` は絞らない（滞在は `s01-stay`・`derived`、場所は `s01-place`）。
#[derive(Debug, Default, Clone, Copy)]
pub struct Filter<'a> {
    pub logical_source: Option<&'a str>,
    pub origin: Option<&'a str>,
}

/// 集めた記録 1 件。バイト列は記録を読むエンドポイントが返すものと同じ（D6（仮））。
#[derive(Debug)]
pub struct Gathered {
    pub event_time: DateTime<Utc>,
    /// 本体に入った時刻（場所の記録の「書いた順」に使う）。
    pub ingest_time: DateTime<Utc>,
    /// 承認していない欄を除いた後の記録（版 1 の形）。
    pub record: SatelliteRecord,
    /// `record` を 1 回だけバイト列にしたもの。
    pub bytes: Vec<u8>,
    pub ledger: LedgerRecord,
}

/// [`gather`] の答え。
#[derive(Debug)]
pub struct GatheredSet {
    pub items: Vec<Gathered>,
    /// `limit` を超える記録が残っていたか。
    pub has_next: bool,
}

/// 承認・印・消した記録・消した滞在の時間・止めた時間と重なる合計・欄の除去を当てた後の記録を、`event_time, id` の順に集める。
/// 衛星に記録とその導いた結果の材料を渡す経路はここだけ（D3（仮））。台帳は書かない（呼び出し側が役割を決めて書く）。
/// `limit` があれば 1 件多く取って `has_next` を決め、`limit` 件に切る。
pub async fn gather(
    conn: &mut PgConnection,
    reader: &Reader<'_>,
    span: &Span,
    filter: &Filter<'_>,
    limit: Option<usize>,
) -> Result<GatheredSet, sqlx::Error> {
    // 返さない記録は、ページで区切る前に除く（D11（仮）・D12（仮））。
    let scope = LocationScope::of_user(&mut *conn, reader.user).await?;
    // 滞在に書いた気持ちの時刻は、滞在の始まりの写し。始まりが位置を止めた時間の中なら、日の始まり（日に書いた気持ちと同じ）に丸める。
    // 絞り込み・並び・続きの位置も丸めた時刻でそろえる（元の時刻で絞ると、期間を狭めて読めば分かる）
    let feelings: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core.source WHERE logical_source = $1 AND kind_id = $2)",
    )
    .bind(crate::feelings::SOURCE)
    .bind(reader.kind_id)
    .fetch_one(&mut *conn)
    .await?;
    let place_sources = if feelings {
        stay_store::location_sources(conn, reader.user).await?
    } else {
        Vec::new()
    };
    let at = if feelings {
        format!(
            "(CASE WHEN e.logical_source = '{source}' AND e.payload #>> '{{target,kind}}' = 'stay' AND EXISTS (
                     SELECT 1 FROM core.coverage_span c
                      WHERE c.user_id = $15 AND c.logical_source = ANY($14) AND c.kind = 'stopped'
                        AND c.note = '{note}' AND c.started_at <= e.event_time AND c.ended_at > e.event_time)
                   THEN date_trunc('day', e.event_time AT TIME ZONE '{tz}') AT TIME ZONE '{tz}'
                   ELSE e.event_time END)",
            source = crate::feelings::SOURCE,
            note = pause::SPAN_NOTE,
            tz = crate::coverage::DAY_TZ,
        )
    } else {
        "e.event_time".to_owned()
    };
    let fetch = limit.map(|n| i64::try_from(n + 1).unwrap_or(i64::MAX));
    let mut events: Vec<EventRow> = sqlx::query_as(&format!(
        "SELECT e.id, e.logical_source, e.origin, {at} AS event_time, e.end_time, e.tz_offset_min,
                e.tz_id, e.schema_version, e.content_hash, e.payload, e.ingest_time
           FROM core.event_live e JOIN core.source s ON s.logical_source = e.logical_source
          WHERE s.kind_id = $1
            AND e.raw <> '' AND e.withheld_at IS NULL
            AND NOT EXISTS (SELECT 1 FROM core.event o
                             WHERE o.withheld_at IS NOT NULL AND ({same_hash}))
            AND NOT EXISTS (SELECT 1 FROM core.event o
                             WHERE o.withheld_at IS NOT NULL AND ({same_visit}))
            AND NOT ((e.logical_source = ANY($7) OR e.logical_source = ANY($8))
                     AND {item_located} AND {in_withheld})
            AND NOT EXISTS (SELECT 1 FROM core.stay_erased s
                             WHERE s.user_id = e.user_id AND {erased} AND {within})
            AND NOT {over_pause}
            AND ($2::timestamptz IS NULL OR {at} >= $2)
            AND ($3::timestamptz IS NULL OR {at} < $3)
            AND ($4::timestamptz IS NULL OR ({at}, e.id) > ($4::timestamptz, $5::uuid))
            AND ($10::timestamptz IS NULL OR ({at}, e.id) <= ($10::timestamptz, $11::uuid))
            AND ($12::text IS NULL OR e.logical_source = $12)
            AND ($13::text IS NULL OR e.origin = $13)
            AND ($14::text[] IS NOT NULL AND $15::uuid IS NOT NULL)
          ORDER BY {at}, e.id
          LIMIT $6",
        same_hash = withhold::folded_by_hash_sql("e", "o"),
        same_visit = withhold::folded_visit_sql("e", "o"),
        item_located = stay_store::item_located_sql("e"),
        in_withheld = withhold::in_withheld_time_sql("e", true),
        erased = stay_store::user_erased_stay_sql("s", 9),
        within = LocationScope::within_sql("e", "$7", "$8", "s.start_at", "s.end_at"),
        over_pause = pause::total_over_pause_sql("e"),
    ))
    .bind(reader.kind_id)
    .bind(span.from)
    .bind(span.to)
    .bind(span.after.map(|(t, _)| t))
    .bind(span.after.map(|(_, id)| id))
    .bind(fetch)
    .bind(&scope.points)
    .bind(&scope.intervals)
    .bind(format!("{}%", stay_store::REBUILD_PREFIX))
    .bind(span.upto.map(|(t, _)| t))
    .bind(span.upto.map(|(_, id)| id))
    .bind(filter.logical_source)
    .bind(filter.origin)
    .bind(&place_sources)
    .bind(reader.user)
    .fetch_all(&mut *conn)
    .await?;
    let has_next = limit.is_some_and(|n| events.len() > n);
    if let Some(n) = limit {
        events.truncate(n);
    }

    // 欄の除去（座標の形は SQL の 1 回の照会で当てる。D14（仮））。
    // 除いた後の残りに書き出しと同じ判定をもう一度当て、当たった記録は値全体を `{}` にする（D29（仮））
    let field_rows = load_field_rows(conn).await?;
    let hits = coord_hits(conn, &events).await?;
    let in_erased_stay = in_erased_stay(conn, &events).await?;
    let over_stops = feelings_over_stops(conn, reader.user, &events).await?;
    let mut stripped_all = Vec::with_capacity(events.len());
    let mut residuals: Vec<(usize, String)> = Vec::new();
    for (i, (event, hit)) in events.iter_mut().zip(hits).enumerate() {
        let rows: Vec<FieldRow> = field_rows
            .iter()
            .filter(|(pattern, _)| export::listed(&[pattern.as_str()], &event.logical_source))
            .map(|(_, r)| r.clone())
            .collect();
        let input = StripInput {
            logical_source: &event.logical_source,
            source_kind: reader.kind_name,
            approved: reader.approved,
            field_rows: &rows,
            erased_stay: in_erased_stay.contains(&event.id),
        };
        let mut stripped = strip::strip(&input, std::mem::take(&mut event.payload), &hit);
        if over_stops.contains(&event.id) {
            event.end_time = None;
            strip::drop_stay_span(&mut stripped);
        }
        if let Some(text) = strip::residual(&input, &stripped.value) {
            residuals.push((i, text));
        }
        stripped_all.push((stripped, input.erased_stay));
    }
    for i in residual_hits(conn, &residuals).await? {
        let (stripped, erased) = &mut stripped_all[i];
        *stripped = strip::blank(*erased);
    }
    let mut items = Vec::with_capacity(events.len());
    for (event, (stripped, _)) in events.into_iter().zip(stripped_all) {
        let record = SatelliteRecord {
            id: event.id,
            logical_source: event.logical_source,
            kind: reader.kind_name.to_owned(),
            event_time: micros(event.event_time),
            end_time: event.end_time.map(micros),
            tz_offset_min: event.tz_offset_min,
            tz_id: event.tz_id,
            origin: event.origin,
            schema_version: event.schema_version,
            payload: stripped.value,
        };
        // 1 回だけバイト列にし、そのバイト列を返す本文にも台帳のハッシュにも使う（D6）
        // バイト列にできなければ空列で返さず、誤りとして `internal` の経路に乗せる（review/code.md R18）
        let bytes = serde_json::to_vec(&record).map_err(|e| sqlx::Error::Encode(Box::new(e)))?;
        let removed: Vec<Value> = stripped
            .removed
            .iter()
            .map(|r| {
                if r.key {
                    serde_json::json!({"path": r.ledger_path(), "key": true, "reason": r.reason})
                } else {
                    serde_json::json!({"path": r.pointer, "reason": r.reason})
                }
            })
            .collect();
        let ledger = LedgerRecord {
            event_id: record.id,
            content_hash: event.content_hash,
            repr_sha256: hex(&Sha256::digest(&bytes)),
            removed: Value::Array(removed).to_string(),
        };
        items.push(Gathered {
            event_time: event.event_time,
            ingest_time: event.ingest_time,
            record,
            bytes,
            ledger,
        });
    }
    Ok(GatheredSet { items, has_next })
}

#[derive(sqlx::FromRow)]
struct EventRow {
    id: Uuid,
    logical_source: String,
    origin: String,
    event_time: DateTime<Utc>,
    end_time: Option<DateTime<Utc>>,
    tz_offset_min: i32,
    tz_id: String,
    schema_version: i32,
    content_hash: String,
    payload: Value,
    ingest_time: DateTime<Utc>,
}

#[derive(Debug)]
pub struct LedgerRecord {
    pub event_id: Uuid,
    pub content_hash: String,
    pub repr_sha256: String,
    /// `[{"path": …, "reason": …}]` の JSON 文字列。
    pub removed: String,
}

/// 欄の表の、解析した値の行（`source_pattern` と、欄の属する種類の名前つき）。
async fn load_field_rows(conn: &mut PgConnection) -> Result<Vec<(String, FieldRow)>, sqlx::Error> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT f.source_pattern, f.path, k.name
           FROM core.kind_field f JOIN core.data_kind k ON k.id = f.field_kind_id
          WHERE f.part = 'parsed'
          ORDER BY f.id",
    )
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(pattern, path, kind)| (pattern, FieldRow { path, kind }))
        .collect())
}

/// ページの記録のうち、時刻の幅が本人の消した滞在の時間と重なるものの識別子（D16（仮）・D17（仮））。
/// 書き出しの幅の計算を、座標の有無で絞らず、ページの識別子だけに絞って使う。
/// 次の記録はページの外も見る（幅はページの境目で変わらない）。作り直しで消えた滞在は消した時間に数えない。
async fn in_erased_stay(
    conn: &mut PgConnection,
    events: &[EventRow],
) -> Result<HashSet<Uuid>, sqlx::Error> {
    if events.is_empty() {
        return Ok(HashSet::new());
    }
    let ids: Vec<Uuid> = events.iter().map(|e| e.id).collect();
    let x = export::excluded_sql_scoped(
        "transaction_timestamp()",
        &export::ExcludedScope {
            coordinates_only: false,
            event_ids: Some("$1::uuid[]"),
        },
    );
    let found: Vec<Uuid> = sqlx::query_scalar(&format!(
        "WITH {} SELECT id FROM {}",
        x.ctes(),
        export::EXCLUDED_EVENT
    ))
    .bind(&ids)
    .fetch_all(conn)
    .await?;
    Ok(found.into_iter().collect())
}

/// ページの気持ちの記録のうち、書いた時の滞在が、位置を止めた時間にかかるものの識別子。
async fn feelings_over_stops(
    conn: &mut PgConnection,
    user: Uuid,
    events: &[EventRow],
) -> Result<HashSet<Uuid>, sqlx::Error> {
    let ids: Vec<Uuid> = events
        .iter()
        .filter(|e| e.logical_source == crate::feelings::SOURCE)
        .map(|e| e.id)
        .collect();
    if ids.is_empty() {
        return Ok(HashSet::new());
    }
    let sources = stay_store::location_sources(conn, user).await?;
    let found: Vec<Uuid> = sqlx::query_scalar(
        "SELECT e.id FROM core.event e
          WHERE e.id = ANY($1) AND EXISTS (
                SELECT 1 FROM core.coverage_span c
                 WHERE c.user_id = $2 AND c.logical_source = ANY($3) AND c.kind = 'stopped' AND c.note = $4
                   AND c.started_at <= core.try_timestamptz(e.payload #>> '{target,end}')
                   AND c.ended_at > core.try_timestamptz(e.payload #>> '{target,start}'))",
    )
    .bind(&ids)
    .bind(user)
    .bind(&sources)
    .bind(pause::SPAN_NOTE)
    .fetch_all(conn)
    .await?;
    Ok(found.into_iter().collect())
}

/// 記録ごとに、座標の形を持つ文字列の番号（`strip::candidates` の並びの 0 始まり）を引く。
/// ページの全部の文字列を 1 回の照会にまとめる。
async fn coord_hits(
    conn: &mut PgConnection,
    events: &[EventRow],
) -> Result<Vec<BTreeSet<usize>>, sqlx::Error> {
    let candidates: Vec<Vec<Candidate>> = events
        .iter()
        .map(|e| strip::candidates(&e.payload))
        .collect();
    let texts: Vec<String> = candidates
        .iter()
        .flatten()
        .map(|c| c.text.clone())
        .collect();
    let found: HashSet<usize> = if texts.is_empty() {
        HashSet::new()
    } else {
        sqlx::query_scalar::<_, i64>(&strip::coord_hits_sql())
            .bind(&texts)
            .fetch_all(conn)
            .await?
            .into_iter()
            .filter_map(|ord| usize::try_from(ord - 1).ok())
            .collect()
    };
    let mut base = 0;
    Ok(candidates
        .iter()
        .map(|c| {
            let hit = (0..c.len())
                .filter(|i| found.contains(&(base + i)))
                .collect();
            base += c.len();
            hit
        })
        .collect())
}

/// [`strip::residual`] の文字列のうち、書き出しが座標ありと読むものの番号（ページの中の記録の番号）を、1 回の照会で引く。
async fn residual_hits(
    conn: &mut PgConnection,
    residuals: &[(usize, String)],
) -> Result<Vec<usize>, sqlx::Error> {
    if residuals.is_empty() {
        return Ok(Vec::new());
    }
    let texts: Vec<&str> = residuals.iter().map(|(_, t)| t.as_str()).collect();
    let found: Vec<i64> = sqlx::query_scalar(&strip::residual_hits_sql())
        .bind(&texts)
        .fetch_all(conn)
        .await?;
    Ok(found
        .into_iter()
        .filter_map(|ord| usize::try_from(ord - 1).ok())
        .filter_map(|k| residuals.get(k).map(|(i, _)| *i))
        .collect())
}

/// 台帳の記録の行を足す。`role` は [`ROLE_RETURNED`] か [`ROLE_USED`]。`ord` は `ledger` の並びの通し番号。
pub async fn insert_records(
    conn: &mut PgConnection,
    seq: i64,
    user: Uuid,
    ledger: &[LedgerRecord],
    role: &str,
) -> Result<(), sqlx::Error> {
    if ledger.is_empty() {
        return Ok(());
    }
    let ords: Vec<i32> = (0..ledger.len())
        .map(|i| i32::try_from(i).unwrap_or(i32::MAX))
        .collect();
    let ids: Vec<Uuid> = ledger.iter().map(|r| r.event_id).collect();
    let hashes: Vec<&str> = ledger.iter().map(|r| r.content_hash.as_str()).collect();
    let reprs: Vec<&str> = ledger.iter().map(|r| r.repr_sha256.as_str()).collect();
    let removed: Vec<&str> = ledger.iter().map(|r| r.removed.as_str()).collect();
    sqlx::query(
        "INSERT INTO core.satellite_read_record
           (request_seq, user_id, ord, event_id, content_hash, repr_sha256, removed, role)
         SELECT $1, $2, t.ord, t.event_id, t.content_hash, t.repr_sha256, t.removed::jsonb, $8
           FROM unnest($3::int[], $4::uuid[], $5::text[], $6::text[], $7::text[])
                AS t(ord, event_id, content_hash, repr_sha256, removed)",
    )
    .bind(seq)
    .bind(user)
    .bind(&ords)
    .bind(&ids)
    .bind(&hashes)
    .bind(&reprs)
    .bind(&removed)
    .bind(role)
    .execute(conn)
    .await
    .map(|_| ())
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}
