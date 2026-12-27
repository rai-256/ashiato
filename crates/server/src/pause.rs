// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 収集を、種類と時刻を選んで止める（issue #612）。
//!
//! - **正本は操作の台帳 `core.pause_op`（追記のみ）。** 止める・延ばす・再開するを、操作した時刻の順に当て直して
//!   止めている時間を出す（`replay`）。圏外の携帯の操作が後から届いても、届いた順に依らず同じ答えになる
//! - 出した時間は `core.coverage_span`（`kind = 'stopped'`・`note = 'pause'`）へ写す。稼働状況・途切れの判定・達成率・
//!   1 日の画面・書き出しは前からこの表を読んでいる。**取り込みの守り（`covers`）も同じ行を見る**ので、
//!   画面に「意図的な停止」と出る時間と、入れない時間がずれない
//! - 取り込みは錠を共有で、操作は排他で取る。操作が確定した後に、前の状態で判定した記録が入ることは無い
//!
//! 入れなかった記録の時刻・中身はどこにも書かない（ログに出すのはソース名だけ）。

use std::collections::{BTreeMap, BTreeSet};

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::ingest::IngestRequest;
use crate::web_session::Caller;
use crate::{authorize, internal_at, stay_store, App, Writer};

/// 停止の指定が後から届いたとき、もう入っていた記録を隠す印（論理削除。本文は消さない）。
pub const HIDDEN_BY: &str = "user:pause";
/// `core.coverage_span` のうち、この部品が書いた行の印。
pub const SPAN_NOTE: &str = "pause";
/// 錠の鍵（`pg_advisory_xact_lock(鍵, 利用者)`）。
const LOCK_KEY: i32 = 0x5061_7573;
/// 画面から送られた始まりが、入力の間に過ぎていても「今から」とみなす幅（画面の入力は分の刻み）。
const START_GRACE: Duration = Duration::minutes(1);

type Failed = (StatusCode, String);
/// `[始まり, 終わり)`。
pub type Interval = (DateTime<Utc>, DateTime<Utc>);

// ------------------------------------------------------------------ 種類

/// 止める単位（本人が選ぶ 5 つ）。
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum PauseKind {
    /// 位置
    Location,
    /// 写真・動画・スクリーンショット
    Media,
    /// 携帯のアプリ利用
    AppUsage,
    /// PC のウィンドウ
    PcWindow,
    /// PC のブラウザ履歴
    PcBrowser,
}

impl PauseKind {
    pub const ALL: [Self; 5] = [
        Self::Location,
        Self::Media,
        Self::AppUsage,
        Self::PcWindow,
        Self::PcBrowser,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Location => "location",
            Self::Media => "media",
            Self::AppUsage => "app_usage",
            Self::PcWindow => "pc_window",
            Self::PcBrowser => "pc_browser",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == text)
    }
}

/// 論理ソースがどの単位に入るか。`data_kind` は種類の登録簿の名前。
///
/// 携帯・PC・書庫（`c01-` `c02-` `c03-`）だけが対象。サーバが導く滞在や、本人が書いた記録は止まらない。
/// 書庫の Chrome の履歴は、登録簿では「検索・視聴」に入るが、中身は見たページなので PC のブラウザ履歴と一緒に止める
/// （どの端末で見たかは書庫から確かには分からない）。
pub fn kind_of(logical_source: &str, data_kind: &str) -> Option<PauseKind> {
    if !["c01-", "c02-", "c03-"]
        .iter()
        .any(|p| logical_source.starts_with(p))
    {
        return None;
    }
    match logical_source {
        "c03-chrome-history" | "c03-myactivity-chrome" => return Some(PauseKind::PcBrowser),
        "c03-myactivity-android" => return Some(PauseKind::AppUsage),
        _ => {}
    }
    match data_kind {
        "location" | "stay" => Some(PauseKind::Location),
        "photo" | "video" | "screenshot" => Some(PauseKind::Media),
        "app-usage" => Some(PauseKind::AppUsage),
        "window" => Some(PauseKind::PcWindow),
        "browser-history" => Some(PauseKind::PcBrowser),
        _ => None,
    }
}

// ------------------------------------------------------------------ 操作から時間を出す（DB に触らない）

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Start {
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    },
    Extend {
        end: DateTime<Utc>,
    },
    Resume,
}

/// 台帳の 1 行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Op {
    pub seq: i64,
    pub at: DateTime<Utc>,
    pub action: Action,
}

/// 1 つの停止の操作を、操作した時刻の順に当て直して、止めている時間を出す。**届いた順には依らない。**
///
/// - 再開: その時刻で終わる。まだ始まっていなければ無くなる
/// - 延長: その時刻にまだ続いている（これから始まる）なら終わりを延ばす。もう終わっていた・再開していたなら、
///   延長した時刻から改めて止める（間の時間は止めない）
pub fn replay(ops: &[Op]) -> Vec<Interval> {
    let mut start_at = None;
    let mut out: Vec<Interval> = Vec::new();
    // 始まりの行を必ず最初に当てる（端末の時計が戻って、延長が始まりより前の時刻を名乗っても落とさない）
    let mut sorted: Vec<&Op> = ops.iter().collect();
    sorted.sort_by_key(|o| (!matches!(o.action, Action::Start { .. }), o.at, o.seq));
    for op in sorted {
        match op.action {
            Action::Start { start, end } => {
                start_at = Some(start);
                out.push((start, end));
            }
            Action::Extend { end } => {
                let Some(first) = start_at else { continue };
                match out.last_mut() {
                    Some(last) if op.at < last.1 => last.1 = last.1.max(end),
                    _ if op.at.max(first) < end => out.push((op.at.max(first), end)),
                    _ => {}
                }
            }
            Action::Resume => match out.last_mut() {
                Some(last) if op.at <= last.0 => {
                    out.pop();
                }
                Some(last) if op.at < last.1 => last.1 = op.at,
                _ => {}
            },
        }
    }
    out
}

/// 重なる・端が接する時間をつなぐ（1 日を 2 つの停止で覆う日も「丸ごと」になる）。
pub fn merge(mut spans: Vec<Interval>) -> Vec<Interval> {
    spans.sort();
    let mut out: Vec<Interval> = Vec::new();
    for (s, e) in spans {
        match out.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => out.push((s, e)),
        }
    }
    out
}

/// 途切れの判定で、`from` から `to` までのうち止めていた長さ。`spans` は重ならないこと。
pub fn overlap(spans: &[Interval], from: DateTime<Utc>, to: DateTime<Utc>) -> Duration {
    spans
        .iter()
        .map(|(s, e)| ((*e).min(to) - (*s).max(from)).max(Duration::zero()))
        .fold(Duration::zero(), |a, b| a + b)
}

fn micros(t: DateTime<Utc>) -> DateTime<Utc> {
    DateTime::from_timestamp_micros(t.timestamp_micros()).unwrap_or(t)
}

/// 記録が占める時間。**始まりの時刻で見る**（期間に入るかの本人の決定。`docs/decisions.md`）。
///
/// 例外は書庫の訪問・移動（終わりを持つ位置の記録）で、止めた時間に一部でもかかれば入れない ——
/// 止めた時間に居た場所そのものを言う記録だから。始まりだけで見ると、止める直前に始まった移動が行き先ごと入る。
fn occupied(
    logical_source: &str,
    event_time: DateTime<Utc>,
    end_time: Option<DateTime<Utc>>,
    payload: &serde_json::Value,
) -> Interval {
    let start = micros(event_time);
    let instant = start + Duration::microseconds(1);
    let end = if RANGED_LOCATION.contains(&logical_source) {
        end_time
            .or_else(|| payload.get("end_time").and_then(archive_end))
            .map_or(instant, |e| micros(e).max(instant))
    } else {
        instant
    };
    (start, end)
}

/// 終わりを持つ位置の記録（書庫の訪問と移動）。
const RANGED_LOCATION: [&str; 4] = [
    "c03-timeline-visit",
    "c03-timeline-move",
    "c03-legacy-visit",
    "c03-legacy-activity",
];

/// 書庫の終わりの時刻（RFC 3339 の文字か、移行前の書庫のミリ秒の文字）。
fn archive_end(value: &serde_json::Value) -> Option<DateTime<Utc>> {
    let text = value.as_str()?;
    DateTime::parse_from_rfc3339(text)
        .map(|t| t.to_utc())
        .ok()
        .or_else(|| {
            text.parse::<i64>()
                .ok()
                .and_then(DateTime::from_timestamp_millis)
        })
}

/// 止めていても入れる記録か。取りこぼしの主張と時計の測定は、本人の行動ではなく収集の具合の記録（`coverage` の一覧と同じ組）。
fn is_upkeep(logical_source: &str, payload: &serde_json::Value) -> bool {
    let kind = payload.get("kind").and_then(|k| k.as_str());
    crate::coverage::NON_OBSERVATION_GRID
        .iter()
        .any(|(s, k)| *s == logical_source && Some(*k) == kind)
}

// ------------------------------------------------------------------ DB

async fn lock_exclusive(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2::text))")
        .bind(LOCK_KEY)
        .bind(user)
        .execute(conn)
        .await
        .map(|_| ())
}

/// 収集した 1 件が、止めた時間のものか。**記録を入れるのと同じトランザクションで、ほかの錠より先に呼ぶ。**
/// 共有の錠を commit まで持つので、判定と格納の間に停止の操作が割り込まない。
pub(crate) async fn covers(conn: &mut PgConnection, req: &IngestRequest) -> sqlx::Result<bool> {
    if req.origin != "collected" || is_upkeep(&req.logical_source, &req.payload) {
        return Ok(false);
    }
    // 錠を取った後の文でないと、待っている間に確定した操作が見えない（READ COMMITTED の見え方は文ごと）
    sqlx::query("SELECT pg_advisory_xact_lock_shared($1, hashtext($2::text))")
        .bind(LOCK_KEY)
        .bind(req.user_id)
        .execute(&mut *conn)
        .await?;
    let (start, end) = occupied(
        &req.logical_source,
        req.event_time,
        req.end_time,
        &req.payload,
    );
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core.coverage_span
                         WHERE user_id = $1 AND logical_source = $2 AND kind = 'stopped' AND note = $3
                           AND started_at < $5 AND ended_at > $4)",
    )
    .bind(req.user_id)
    .bind(&req.logical_source)
    .bind(SPAN_NOTE)
    .bind(start)
    .bind(end)
    .fetch_one(conn)
    .await
}

/// 入れなかった写真・動画の内容ハッシュを控える。携帯が原本を送り続けないため（`media` が読む）。
pub(crate) async fn remember_original(
    conn: &mut PgConnection,
    req: &IngestRequest,
) -> sqlx::Result<()> {
    if !crate::media::ORIGINAL_SOURCES.contains(&req.logical_source.as_str()) {
        return Ok(());
    }
    let Some(sha256) = req.payload.get("sha256").and_then(|v| v.as_str()) else {
        return Ok(());
    };
    if sha256.contains('\0') {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO core.pause_skipped_original (user_id, sha256) VALUES ($1, $2)
         ON CONFLICT DO NOTHING",
    )
    .bind(req.user_id)
    .bind(sha256)
    .execute(conn)
    .await
    .map(|_| ())
}

/// その原本の記録を、止めた時間だったので入れなかったか。生きている記録があれば（別の時刻で入り直した）偽。
pub(crate) async fn original_was_skipped(
    db: impl sqlx::PgExecutor<'_>,
    user: Uuid,
    sha256: &str,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core.pause_skipped_original WHERE user_id = $1 AND sha256 = $2)
            AND NOT EXISTS (SELECT 1 FROM core.event
                             WHERE user_id = $1 AND external_id = $2 AND deleted_at IS NULL
                               AND logical_source = ANY($3))",
    )
    .bind(user)
    .bind(sha256)
    .bind(&crate::media::ORIGINAL_SOURCES[..])
    .fetch_one(db)
    .await
}

/// 台帳から読んだ停止 1 つ。
#[derive(Debug, Clone)]
struct Pause {
    kinds: BTreeSet<PauseKind>,
    spans: Vec<Interval>,
}

type OpRow = (
    i64,
    Uuid,
    String,
    Vec<String>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    DateTime<Utc>,
);

async fn load(db: impl sqlx::PgExecutor<'_>, user: Uuid) -> sqlx::Result<BTreeMap<Uuid, Pause>> {
    let rows: Vec<OpRow> = sqlx::query_as(
        "SELECT seq, pause_id, action, kinds, start_at, end_at, acted_at
           FROM core.pause_op WHERE user_id = $1 ORDER BY seq",
    )
    .bind(user)
    .fetch_all(db)
    .await?;
    let mut grouped: BTreeMap<Uuid, (BTreeSet<PauseKind>, Vec<Op>)> = BTreeMap::new();
    for (seq, pause_id, action, kinds, start, end, at) in rows {
        let entry = grouped.entry(pause_id).or_default();
        entry
            .0
            .extend(kinds.iter().filter_map(|k| PauseKind::parse(k)));
        let action = match (action.as_str(), start, end) {
            ("start", Some(start), Some(end)) => Action::Start { start, end },
            ("extend", _, Some(end)) => Action::Extend { end },
            _ => Action::Resume,
        };
        entry.1.push(Op { seq, at, action });
    }
    Ok(grouped
        .into_iter()
        .map(|(id, (kinds, ops))| {
            let spans = replay(&ops);
            (id, Pause { kinds, spans })
        })
        .collect())
}

fn by_kind(pauses: &BTreeMap<Uuid, Pause>) -> BTreeMap<PauseKind, Vec<Interval>> {
    PauseKind::ALL
        .into_iter()
        .map(|kind| {
            let spans = pauses
                .values()
                .filter(|p| p.kinds.contains(&kind))
                .flat_map(|p| p.spans.iter().copied())
                .collect();
            (kind, merge(spans))
        })
        .collect()
}

/// 台帳から出した時間を `core.coverage_span` へ写す（違う行だけを足し引きする）。足した行を返す。
/// **排他の錠を持って呼ぶ。**
async fn sync_spans(
    conn: &mut PgConnection,
    user: Uuid,
) -> sqlx::Result<Vec<(String, DateTime<Utc>, DateTime<Utc>)>> {
    let kinds = by_kind(&load(&mut *conn, user).await?);
    let sources: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.logical_source, k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id",
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut wanted = BTreeSet::new();
    for (source, data_kind) in sources {
        let spans = kind_of(&source, &data_kind).and_then(|k| kinds.get(&k));
        for (s, e) in spans.into_iter().flatten() {
            wanted.insert((source.clone(), *s, *e));
        }
    }
    let have: Vec<(Uuid, String, DateTime<Utc>, DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, logical_source, started_at, ended_at FROM core.coverage_span
          WHERE user_id = $1 AND kind = 'stopped' AND note = $2",
    )
    .bind(user)
    .bind(SPAN_NOTE)
    .fetch_all(&mut *conn)
    .await?;
    let mut stale = Vec::new();
    for (id, source, s, e) in have {
        if !wanted.remove(&(source, s, e)) {
            stale.push(id);
        }
    }
    sqlx::query("DELETE FROM core.coverage_span WHERE id = ANY($1)")
        .bind(&stale)
        .execute(&mut *conn)
        .await?;
    for (source, s, e) in &wanted {
        sqlx::query(
            "INSERT INTO core.coverage_span (id, user_id, logical_source, kind, started_at, ended_at, note)
             VALUES ($1, $2, $3, 'stopped', $4, $5, $6)",
        )
        .bind(Uuid::new_v4())
        .bind(user)
        .bind(source)
        .bind(s)
        .bind(e)
        .bind(SPAN_NOTE)
        .execute(&mut *conn)
        .await?;
    }
    Ok(wanted.into_iter().collect())
}

/// 論理ソースが増えた・種類が選び直された後に、止めている時間の写しを合わせる。
/// 前から入っている記録は隠さない（種類の選び直しは、記録を隠す操作ではない）。
pub(crate) async fn resync_all(conn: &mut PgConnection) -> sqlx::Result<()> {
    let users: Vec<Uuid> =
        sqlx::query_scalar("SELECT DISTINCT user_id FROM core.pause_op ORDER BY user_id")
            .fetch_all(&mut *conn)
            .await?;
    for user in users {
        lock_exclusive(conn, user).await?;
        sync_spans(conn, user).await?;
    }
    Ok(())
}

/// 書庫の訪問・移動の終わり（`archive_end` と同じ読み方を SQL で）。無い・読めないときは始まりの直後。
fn range_end_sql() -> String {
    let ranged = RANGED_LOCATION.map(|s| format!("'{s}'")).join(", ");
    format!(
        "greatest(e.event_time + interval '1 microsecond',
    CASE WHEN e.logical_source IN ({ranged})
         THEN coalesce(e.end_time,
                       CASE WHEN e.payload->>'end_time' ~ '^[0-9]{{1,15}}$'
                            THEN to_timestamp((e.payload->>'end_time')::bigint / 1000.0)
                            ELSE core.try_timestamptz(e.payload->>'end_time') END) END)"
    )
}

/// 停止の指定が後から届いた分: もう入っていた記録を隠し、止めないことになった記録を戻す。
/// **本文は消さない**（戻せる側に倒す）。滞在を作り直す日を返す。
async fn reconcile(
    conn: &mut PgConnection,
    user: Uuid,
    pause_id: Uuid,
    added: &[(String, DateTime<Utc>, DateTime<Utc>)],
) -> sqlx::Result<(u64, u64, BTreeSet<NaiveDate>)> {
    let upkeep = crate::coverage::NON_OBSERVATION_GRID
        .iter()
        .map(|(s, k)| format!("('{s}', '{k}')"))
        .collect::<Vec<_>>()
        .join(", ");
    let range_end = range_end_sql();
    let mut days = BTreeSet::new();
    let mut hidden = 0;
    for (source, s, e) in added {
        // 始まりの時刻だけで決まるソースは、止めた時間の行だけを索引で引く（終わりを持つ書庫の位置だけは前から見る）
        let from = if RANGED_LOCATION.contains(&source.as_str()) {
            ""
        } else {
            "AND e.event_time >= $3"
        };
        let rows: Vec<(Uuid, DateTime<Utc>, Option<String>)> = sqlx::query_as(&format!(
            "UPDATE core.event e SET deleted_at = now(), deleted_by = '{HIDDEN_BY}'
              WHERE e.user_id = $1 AND e.logical_source = $2 AND e.origin = 'collected'
                AND e.deleted_at IS NULL
                AND e.event_time < $4 AND {range_end} > $3 {from}
                AND NOT ((e.logical_source, coalesce(e.payload->>'kind', '')) IN ({upkeep}))
              RETURNING e.id, e.event_time, e.external_id"
        ))
        .bind(user)
        .bind(source)
        .bind(s)
        .bind(e)
        .fetch_all(&mut *conn)
        .await?;
        for (id, at, external_id) in rows {
            hidden += 1;
            days.insert(stay_store::jst_date(at));
            ledger(conn, id, user, source, "erase", pause_id).await?;
            if let Some(sha) =
                external_id.filter(|_| crate::media::ORIGINAL_SOURCES.contains(&source.as_str()))
            {
                sqlx::query(
                    "INSERT INTO core.pause_skipped_original (user_id, sha256) VALUES ($1, $2)
                     ON CONFLICT DO NOTHING",
                )
                .bind(user)
                .bind(sha)
                .execute(&mut *conn)
                .await?;
            }
        }
    }
    let back: Vec<(Uuid, String, DateTime<Utc>)> = sqlx::query_as(&format!(
        "UPDATE core.event e SET deleted_at = NULL, deleted_by = NULL
          WHERE e.user_id = $1 AND e.deleted_by = '{HIDDEN_BY}' AND e.raw <> ''
            AND NOT EXISTS (SELECT 1 FROM core.coverage_span s
                             WHERE s.user_id = $1 AND s.logical_source = e.logical_source
                               AND s.kind = 'stopped' AND s.note = $2
                               AND e.event_time < s.ended_at AND {range_end} > s.started_at)
          RETURNING e.id, e.logical_source, e.event_time"
    ))
    .bind(user)
    .bind(SPAN_NOTE)
    .fetch_all(&mut *conn)
    .await?;
    let restored = back.len() as u64;
    for (id, source, at) in back {
        days.insert(stay_store::jst_date(at));
        // 隠した時の原因（どの停止か）を指して戻す。台帳を原因ごとに読む側が、消えたままと数えないように
        let cause: Option<Uuid> = sqlx::query_scalar(
            "SELECT cause_event_id FROM core.deletion_ledger
              WHERE event_id = $1 AND action = 'erase' AND mark = $2 ORDER BY seq DESC LIMIT 1",
        )
        .bind(id)
        .bind(HIDDEN_BY)
        .fetch_optional(&mut *conn)
        .await?;
        ledger(
            conn,
            id,
            user,
            &source,
            "restore",
            cause.unwrap_or(pause_id),
        )
        .await?;
    }
    Ok((hidden, restored, days))
}

async fn ledger(
    conn: &mut PgConnection,
    event: Uuid,
    user: Uuid,
    source: &str,
    action: &str,
    cause: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO core.deletion_ledger (event_id, user_id, logical_source, action, cause_event_id, mark)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(event)
    .bind(user)
    .bind(source)
    .bind(action)
    .bind(cause)
    .bind(HIDDEN_BY)
    .execute(conn)
    .await
    .map(|_| ())
}

// ------------------------------------------------------------------ 口

/// 止める・延ばす・再開する操作 1 回。形と使い方は `docs/collector-contract.md` の「止める時間」。
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct PauseOpRequest {
    /// 操作 1 回の識別子。送り直しても同じ値にする
    pub id: Uuid,
    pub user_id: Uuid,
    /// どの停止への操作か。`start` で新しく振り、`extend` と `resume` は同じ値を指す
    pub pause_id: Uuid,
    /// `start` / `extend` / `resume`
    pub action: String,
    /// 止める種類（`start` だけ）: `location` / `media` / `app_usage` / `pc_window` / `pc_browser`
    #[serde(default)]
    pub kinds: Vec<String>,
    /// 止め始める時刻（`start` だけ）。省くと操作した時刻
    #[serde(default)]
    pub start_at: Option<DateTime<Utc>>,
    /// 自動で再開する時刻（`start` と `extend`）。必ず要る
    #[serde(default)]
    pub end_at: Option<DateTime<Utc>>,
    /// 端末で操作した時刻。収集アプリは必ず書く。画面のログインでは読まない（サーバの時計を使う）
    #[serde(default)]
    pub at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub device_id: Option<String>,
    /// 溜めに積んだ時の送信契約の版（無ければ 1）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_version: Option<i64>,
}

/// 操作を断った理由。受け取った値は載せない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PauseError {
    /// 形が読めない・知らない操作
    Malformed,
    /// 種類が無い・知らない種類
    InvalidKinds,
    /// 終わりが無い・終わりが始まりより後でない
    InvalidRange,
    /// 始まりが、操作した時刻より前（過ぎた時間はさかのぼって止められない）
    PastStart,
    /// 端末の操作に、操作した時刻か端末の識別子が無い
    MissingDevice,
    /// その停止が無い
    UnknownPause,
    /// もう終わっている（画面からだけ。収集アプリの操作は、遅れて届くので断らない）
    AlreadyEnded,
    /// 延ばす先が、今の終わりより後でない（画面からだけ）
    NotLater,
    /// 同じ識別子で中身の違う操作が既にある
    IdReused,
    /// S-01 が知らない最上位の欄を持つ
    UnknownField,
    /// 1 件の `contract_version` が S-01 の版より新しいか、正の整数でない
    ContractUnsupported,
}

/// 送った 1 件ごとの結果（送った順）。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct PauseOpResult {
    pub id: Option<Uuid>,
    pub duplicate: bool,
    /// 真なら、この操作はもう送らなくてよい
    pub accepted: bool,
    pub error: Option<PauseError>,
}

fn refused(id: Option<Uuid>, error: PauseError) -> PauseOpResult {
    PauseOpResult {
        id,
        duplicate: false,
        accepted: false,
        error: Some(error),
    }
}

/// 形を確かめ終えた操作。
struct Checked {
    kinds: Vec<&'static str>,
    start: Option<DateTime<Utc>>,
    end: Option<DateTime<Utc>>,
    /// 並べる時刻（未来を名乗る端末の時計は、受けた時刻に切る。切らないと、後の画面の再開が効かない）
    at: DateTime<Utc>,
}

fn check(req: &PauseOpRequest, via: Writer, now: DateTime<Utc>) -> Result<Checked, PauseError> {
    let device = via == Writer::Collector;
    let claimed = if device {
        if req
            .device_id
            .as_deref()
            .is_none_or(|d| d.trim().is_empty() || d.contains('\0'))
        {
            return Err(PauseError::MissingDevice);
        }
        micros(req.at.ok_or(PauseError::MissingDevice)?)
    } else {
        now
    };
    let end = req.end_at.map(micros);
    let mut out = Checked {
        kinds: Vec::new(),
        start: None,
        end: None,
        at: claimed.min(now),
    };
    match req.action.as_str() {
        "start" => {
            let kinds: Option<BTreeSet<PauseKind>> =
                req.kinds.iter().map(|k| PauseKind::parse(k)).collect();
            out.kinds = kinds
                .filter(|k| !k.is_empty())
                .ok_or(PauseError::InvalidKinds)?
                .into_iter()
                .map(PauseKind::as_str)
                .collect();
            let mut start = req.start_at.map_or(claimed, micros);
            if start < claimed {
                if device || claimed - start > START_GRACE {
                    return Err(PauseError::PastStart);
                }
                start = claimed;
            }
            out.start = Some(start);
            out.end = Some(end.filter(|e| *e > start).ok_or(PauseError::InvalidRange)?);
        }
        "extend" if req.kinds.is_empty() && req.start_at.is_none() => {
            out.end = Some(end.ok_or(PauseError::InvalidRange)?);
        }
        "resume" if req.kinds.is_empty() && req.start_at.is_none() && end.is_none() => {}
        _ => return Err(PauseError::Malformed),
    }
    Ok(out)
}

/// 画面からの延長と再開は、今の状態を見て断る（押した人にすぐ伝える）。
fn check_state(
    pause: &Pause,
    action: &str,
    end: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Result<(), PauseError> {
    let Some(last) = pause.spans.last().filter(|s| s.1 > now) else {
        return Err(PauseError::AlreadyEnded);
    };
    if action == "extend" && end.is_none_or(|e| e <= last.1) {
        return Err(PauseError::NotLater);
    }
    Ok(())
}

type StoredOp = (
    Uuid,
    Uuid,
    String,
    Vec<String>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
    Option<DateTime<Utc>>,
);

async fn op_one(app: &App, req: &PauseOpRequest, via: Writer) -> Result<PauseOpResult, Failed> {
    let now = micros(app.now());
    let db = |e| internal_at("pause.op", e);
    let mut tx = app.pool.begin().await.map_err(db)?;
    lock_exclusive(&mut tx, req.user_id).await.map_err(db)?;

    // **送り直しは、時計と今の状態を見る前に答える**（終わった後に届いた再送を断らない）
    let stored: Option<StoredOp> = sqlx::query_as(
        "SELECT user_id, pause_id, action, kinds, start_at, end_at, device_at
           FROM core.pause_op WHERE id = $1",
    )
    .bind(req.id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    if let Some((user, pause_id, action, kinds, start, end, device_at)) = stored {
        let sent: BTreeSet<&str> = req.kinds.iter().map(String::as_str).collect();
        let same = user == req.user_id
            && pause_id == req.pause_id
            && action == req.action
            && kinds.iter().map(String::as_str).collect::<BTreeSet<_>>() == sent
            && end == req.end_at.map(micros)
            && (req.start_at.is_none() || via == Writer::Web || start == req.start_at.map(micros))
            && (via == Writer::Web || device_at == req.at.map(micros));
        return Ok(if same {
            PauseOpResult {
                id: Some(req.id),
                duplicate: true,
                accepted: true,
                error: None,
            }
        } else {
            refused(Some(req.id), PauseError::IdReused)
        });
    }

    let checked = match check(req, via, now) {
        Ok(c) => c,
        Err(error) => return Ok(refused(Some(req.id), error)),
    };
    // 別の利用者の停止も「無い」と答える。同じ番号で 2 度は始められない
    let owner: Option<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM core.pause_op WHERE pause_id = $1 AND action = 'start'",
    )
    .bind(req.pause_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    let known = owner == Some(req.user_id);
    if req.action == "start" {
        if owner.is_some() {
            return Ok(refused(Some(req.id), PauseError::IdReused));
        }
    } else if !known {
        return Ok(refused(Some(req.id), PauseError::UnknownPause));
    } else if via != Writer::Collector {
        let pauses = load(&mut *tx, req.user_id).await.map_err(db)?;
        let state = pauses
            .get(&req.pause_id)
            .ok_or(PauseError::UnknownPause)
            .and_then(|p| check_state(p, &req.action, checked.end, now));
        if let Err(error) = state {
            return Ok(refused(Some(req.id), error));
        }
    }

    sqlx::query(
        "INSERT INTO core.pause_op
           (id, user_id, pause_id, action, kinds, start_at, end_at, acted_at, device_at, via, device_id, received_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
    )
    .bind(req.id)
    .bind(req.user_id)
    .bind(req.pause_id)
    .bind(&req.action)
    .bind(&checked.kinds)
    .bind(checked.start)
    .bind(checked.end)
    .bind(checked.at)
    .bind(req.at.map(micros).filter(|_| via == Writer::Collector))
    .bind(if via == Writer::Collector { "collector" } else { "web" })
    .bind(req.device_id.as_deref().filter(|_| via == Writer::Collector))
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    let added = sync_spans(&mut tx, req.user_id).await.map_err(db)?;
    let (hidden, restored, days) = reconcile(&mut tx, req.user_id, req.pause_id, &added)
        .await
        .map_err(db)?;
    tx.commit().await.map_err(db)?;
    // 件数だけを出す（時刻も止めた種類も出さない）
    tracing::info!(
        kind = "pause_op",
        count = hidden,
        "停止の操作を受けた（後から隠した件数）"
    );
    if restored > 0 {
        tracing::info!(
            kind = "pause_restored",
            count = restored,
            "隠した記録を戻した"
        );
    }

    // 隠した・戻した位置の日の滞在を作り直す。失敗しても操作は確定している（位置が次に届いた日に作り直る）
    for day in days {
        if let Err(e) = (app.stays.0)(app.pool.clone(), req.user_id, day).await {
            tracing::error!(
                kind = "stay.rebuild",
                op = "pause",
                failure = %stay_store::failure_kind(&e),
                "停止の操作の後の滞在の作り直しに失敗"
            );
        }
    }
    Ok(PauseOpResult {
        id: Some(req.id),
        duplicate: false,
        accepted: true,
        error: None,
    })
}

/// 1 件が知る欄。起動時に `router` が組ませる。
pub(crate) static PAUSE_FIELDS: crate::contract_version::KnownFields =
    crate::contract_version::KnownFields::of::<PauseOpRequest>();

/// 止める・延ばす・再開する。配列でも 1 件でも受け、1 件ごとの結果を返す。400 は「1 件も受け付けなかった」。
#[utoipa::path(post, path = "/pauses", request_body = Vec<PauseOpRequest>,
    responses((status = 200, body = Vec<PauseOpResult>), (status = 400, body = Vec<PauseOpResult>),
              (status = 401), (status = 426)))]
pub async fn pauses_post(
    State(app): State<App>,
    headers: HeaderMap,
    body: Result<Json<serde_json::Value>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<Vec<PauseOpResult>>), crate::contract_version::Refusal> {
    let caller = crate::contract_version::authorize_versioned(&app, &headers).await?;
    let Json(body) = body?;
    // 画面でも収集アプリでもない資格情報（衛星）は、読み出しの記録の層が先に断っている
    let via = match caller {
        Caller::ApiToken => Writer::Collector,
        _ => Writer::Web,
    };
    let items = match body {
        serde_json::Value::Array(a) => a,
        obj @ serde_json::Value::Object(_) => vec![obj],
        _ => Vec::new(),
    };
    let gate = crate::contract_version::ItemGate::new(&app, &caller, &PAUSE_FIELDS);
    let mut results = Vec::with_capacity(items.len());
    for item in &items {
        let sent_id = crate::contract_version::sent_id(item);
        results.push(match gate.check(item) {
            Some(crate::contract_version::ItemRefusal::UnknownField) => {
                refused(sent_id, PauseError::UnknownField)
            }
            Some(crate::contract_version::ItemRefusal::ContractUnsupported) => {
                refused(sent_id, PauseError::ContractUnsupported)
            }
            None => match serde_json::from_value::<PauseOpRequest>(item.clone()) {
                Ok(req) => op_one(&app, &req, via).await?,
                Err(_) => refused(sent_id, PauseError::Malformed),
            },
        });
    }
    let code = if results.iter().any(|r| r.accepted) {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    Ok((code, Json(results)))
}

/// 止めている時間 `[start_at, end_at)`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct PausedSpan {
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
}

/// 種類ごとの止めている時間（過ぎた分・今・これから。重なりはつないである）。収集アプリはここに従う。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct KindPauses {
    pub kind: PauseKind,
    pub spans: Vec<PausedSpan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PauseState {
    /// 止めている
    Active,
    /// これから止める
    Scheduled,
}

/// 終わっていない停止 1 つ（延ばす・再開する相手）。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct OpenPause {
    pub pause_id: Uuid,
    pub kinds: Vec<PauseKind>,
    pub state: PauseState,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct PausesResponse {
    /// サーバの今の時刻（端末は自分の時計とのずれをここで知る）
    pub now: DateTime<Utc>,
    pub kinds: Vec<KindPauses>,
    pub open: Vec<OpenPause>,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct PausesQuery {
    /// 利用者。省略すると既定の利用者（ほかの読み出しと同じ）
    user_id: Option<Uuid>,
    /// この時刻より後に終わる時間だけを返す。省略すると全部
    since: Option<DateTime<Utc>>,
}

/// 止めている時間を種類ごとに返す。収集アプリと画面の両方が読む。
#[utoipa::path(get, path = "/pauses", params(PausesQuery),
    responses((status = 200, body = PausesResponse), (status = 401)))]
pub async fn pauses_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<PausesQuery>,
) -> Result<Json<PausesResponse>, Failed> {
    authorize(&app, &headers).await?;
    let now = app.now();
    let pauses = load(&app.pool, q.user_id.unwrap_or_default())
        .await
        .map_err(|e| internal_at("pauses.read", e))?;
    let kinds = by_kind(&pauses)
        .into_iter()
        .map(|(kind, spans)| KindPauses {
            kind,
            spans: spans
                .into_iter()
                .filter(|(_, e)| q.since.is_none_or(|since| *e > since))
                .map(|(start_at, end_at)| PausedSpan { start_at, end_at })
                .collect(),
        })
        .collect();
    let mut open: Vec<OpenPause> = pauses
        .into_iter()
        .filter_map(|(pause_id, p)| {
            let (start_at, end_at) = *p.spans.last().filter(|s| s.1 > now)?;
            Some(OpenPause {
                pause_id,
                kinds: p.kinds.into_iter().collect(),
                state: if start_at <= now {
                    PauseState::Active
                } else {
                    PauseState::Scheduled
                },
                start_at,
                end_at,
            })
        })
        .collect();
    open.sort_by_key(|p| (p.start_at, p.end_at, p.pause_id));
    Ok(Json(PausesResponse { now, kinds, open }))
}
