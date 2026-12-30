// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 収集を、種類と時刻を選んで止める（issue #612）。
//!
//! - **正本は操作の台帳 `core.pause_op`（追記のみ）。** 止める・延ばす・再開するを、操作した時刻の順に当て直して
//!   止めている時間を出す（`replay`）。圏外の携帯の操作が後から届いても、届いた順に依らず同じ答えになる。
//!   端末の時計はずれているので、**並べる順だけは**サーバの時計に直した時刻で決める（`settle`）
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

use crate::coverage::{DAY_TZ, ROLLUP_SOURCE};
use crate::ingest::IngestRequest;
use crate::web_session::Caller;
use crate::{authorize, internal_at, stay_store, App, Writer};

/// 停止の指定が後から届いたとき、もう入っていた記録を隠す印（論理削除。本文は消さない）。
pub const HIDDEN_BY: &str = "user:pause";
/// `core.coverage_span` のうち、この部品が書いた行の印。
pub const SPAN_NOTE: &str = "pause";
/// 錠の鍵（`pg_advisory_xact_lock(鍵, 利用者)`）。
const LOCK_KEY: i32 = 0x5061_7573;
/// 停止の操作が、先に走っている操作・取り込みを待つ長さ。超えたら 503 を返し、送り直させる（携帯の 1 回の待ちの 15 秒より短く）。
const LOCK_WAIT: &str = "5s";
/// 選んだ始まりが、押すまでの間に過ぎていても「今から」とみなす幅（始まりの入力は、画面も携帯も分の刻み）。
const START_GRACE: Duration = Duration::minutes(1);

/// 端末の時計のずれを受け入れる幅。超えたら操作を受けない（古い時計の「今から止める」は、過去の記録を全部隠す）。
/// 携帯がアプリ利用の読み取りで時計のずれを諦める幅（`USAGE_CLOCK_SKEW_TOLERANCE_MS`）と同じ 1 時間。
const DEVICE_CLOCK_TOLERANCE: Duration = Duration::hours(1);

/// 端末が送ってから届くまでにかかりうる時間。収集アプリが 1 回の送信を諦めるまでの長さ（携帯は接続 15 秒 + 応答 15 秒、
/// PC は全体で 30 秒）。これより小さい時計の差は、届くのにかかった時間と見分けられない。
const TRANSIT: Duration = Duration::seconds(30);

/// この機能ができた日。これより前に「止めた」と名乗る端末は、時計が壊れている（送る時には直っていても、押した時に
/// 工場出荷の日付へ戻っていた）。受けると、過去の記録が全部隠れる。
fn feature_since() -> DateTime<Utc> {
    DateTime::from_timestamp(1_798_297_200, 0).unwrap_or(DateTime::UNIX_EPOCH) // 2026-12-27 00:00（日本）
}

type Failed = (StatusCode, String);
/// `[始まり, 終わり)`。
pub type Interval = (DateTime<Utc>, DateTime<Utc>);
/// 論理ソースと、止めた時間 `[始まり, 終わり)`。
type SourceSpan = (String, DateTime<Utc>, DateTime<Utc>);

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
    /// 操作した時刻（止める時間の端になる）。端末の操作は端末の時計の値 —— 端末の記録も同じ時計なので、直すと食い違う
    pub at: DateTime<Utc>,
    /// 操作した時刻をサーバの時計に直した値。**並べる順だけ**に使う
    pub order: DateTime<Utc>,
    /// どの時計の `at` か。0 はサーバ（画面）、端末ごとに 1 から
    pub clock: usize,
    pub action: Action,
}

/// 操作を、押した順に並べる（始まりの行は必ず最初）。
///
/// 別の時計どうしは、サーバの時計に直した時刻で比べる（時計の遅れた携帯の再開を、その前の画面の延長より前と取り違えない）。
/// 直した値には、端末が送ってから届くまでの時間も混じる。`TRANSIT` までの差は時計のずれと見分けられないので、
/// - `at` との差が `TRANSIT` 以内なら、時計は合っているとみなして `at` のまま並べる
/// - 同じ端末で、ずれの差が `TRANSIT` 以内の操作どうしは、同じ時計で押したとみなして `at` の順を守る
///   （それより違えば、間に時計が直っている。`at` では比べられないので、直した時刻で比べる）
fn settle(ops: &[Op]) -> Vec<Op> {
    let skew = |o: &Op| o.order - o.at;
    let pressed = |o: &Op| {
        if o.clock != 0 && skew(o).abs() <= TRANSIT {
            o.at
        } else {
            o.order
        }
    };
    let mut sorted: Vec<Op> = ops
        .iter()
        .map(|o| Op {
            order: ops
                .iter()
                .filter(|l| {
                    o.clock != 0
                        && l.clock == o.clock
                        && l.at > o.at
                        && (skew(l) - skew(o)).abs() <= TRANSIT
                })
                .map(pressed)
                .fold(pressed(o), DateTime::min),
            ..*o
        })
        .collect();
    // 同じ時刻なら画面の操作が後（画面は、もう届いている操作を見た後に押している）
    sorted.sort_by_key(|o| {
        let web = o.clock == 0;
        let within = if web { DateTime::UNIX_EPOCH } else { o.at };
        (
            !matches!(o.action, Action::Start { .. }),
            o.order,
            web,
            within,
            o.seq,
        )
    });
    sorted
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
    for op in settle(ops) {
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

// ------------------------------------------------------------------ DB

/// 停止の操作を持つ利用者の全部の錠を取る。**`core.source` の行を書き換える前に呼ぶ**（取り込みは、停止の錠 → `core.source` の行の順で取る）。
pub(crate) async fn lock_all(conn: &mut PgConnection) -> sqlx::Result<()> {
    let users: Vec<Uuid> =
        sqlx::query_scalar("SELECT DISTINCT user_id FROM core.pause_op ORDER BY user_id")
            .fetch_all(&mut *conn)
            .await?;
    for user in users {
        lock_exclusive(conn, user).await?;
    }
    Ok(())
}

pub(crate) async fn lock_exclusive(conn: &mut PgConnection, user: Uuid) -> sqlx::Result<()> {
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
    if req.origin != "collected" {
        return Ok(false);
    }
    // 錠を取った後の文でないと、待っている間に確定した操作が見えない（READ COMMITTED の見え方は文ごと）
    sqlx::query("SELECT pg_advisory_xact_lock_shared($1, hashtext($2::text))")
        .bind(LOCK_KEY)
        .bind(req.user_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query_scalar(
        // 過ぎた停止は貯まり続けるので、先に外枠で絞る（1 件ごとに全部の停止へ関数を当てない）
        "SELECT EXISTS (SELECT 1 FROM core.pause_box($2, $4, $5, $6) b
                          JOIN core.coverage_span c ON c.started_at < b.hi AND c.ended_at > b.lo
                         WHERE c.user_id = $1 AND c.logical_source = $2 AND c.kind = 'stopped' AND c.note = $3
                           AND core.pause_hits($2, $4, $5, $6, c.started_at, c.ended_at))",
    )
    .bind(req.user_id)
    .bind(&req.logical_source)
    .bind(SPAN_NOTE)
    .bind(micros(req.event_time))
    .bind(req.end_time.map(micros))
    .bind(&req.payload)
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

/// `{row}`（`user_id` と `sha256` を持つ行）が、止めた時間なので入れなかったか隠した写真・動画の物か。[`original_was_skipped`] と同じ判定。
pub(crate) fn skipped_original_sql(row: &str) -> String {
    format!(
        "(EXISTS (SELECT 1 FROM core.pause_skipped_original p
                   WHERE p.user_id = {row}.user_id AND p.sha256 = {row}.sha256)
          AND NOT EXISTS (SELECT 1 FROM core.event x
                           WHERE x.user_id = {row}.user_id AND x.external_id = {row}.sha256
                             AND x.deleted_at IS NULL AND x.logical_source IN ({sources})))",
        sources = crate::media::ORIGINAL_SOURCES
            .map(|s| format!("'{s}'"))
            .join(", ")
    )
}

/// 記録 `{e}`（`core.event` の別名）が、止めた時間なので見えない物か。答えに数えない分の判定で、どの読み出しも同じ式を使う。
/// 停止で隠した記録と、本人が先に消していて、止めた時間の中にある記録。見えている記録では、いつも偽。
///
/// 1 件ごとに全部の停止と比べると、消した記録と停止が多い時に遅い。始まりと終わりで決まる物のほかは、出来事の時刻の直前に
/// 始まった停止 1 つだけを索引で引く（同じソースの停止は重ならない。`merge` でつないである）。
pub(crate) fn taken_out_sql(e: &str) -> String {
    let spans = format!(
        "SELECT ps.started_at, ps.ended_at FROM core.coverage_span ps
          WHERE ps.user_id = {e}.user_id AND ps.logical_source = {e}.logical_source
            AND ps.kind = 'stopped' AND ps.note = '{SPAN_NOTE}'"
    );
    let hits = format!(
        "core.pause_hits({e}.logical_source, {e}.event_time, {e}.end_time, {e}.payload, x.started_at, x.ended_at)"
    );
    format!(
        "coalesce({e}.deleted_by = '{HIDDEN_BY}' OR ({e}.deleted_at IS NOT NULL AND
           CASE WHEN {e}.logical_source IN ('c03-timeline-visit', 'c03-timeline-move', 'c03-legacy-visit',
                                            'c03-legacy-activity', 'c01-app-usage-rollup')
                THEN EXISTS (SELECT 1 FROM ({spans}) x WHERE {hits})
                ELSE EXISTS (SELECT 1 FROM ({spans} AND ps.started_at <= {e}.event_time
                                             ORDER BY ps.started_at DESC LIMIT 1) x WHERE {hits}) END), false)"
    )
}

/// `taken_out_sql` と同じ答えの式。止めた時間が 1 つも無い利用者（NULL なら全員）では、隠した印だけを見る短い式にする
/// （`core.pause_hits` を含む問い合わせは並列に走らないので、何十万件も数える稼働状況が遅くなる）。
pub(crate) async fn taken_out_sql_for(
    pool: &sqlx::PgPool,
    user: Option<Uuid>,
    e: &str,
) -> sqlx::Result<String> {
    let paused: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core.coverage_span
                         WHERE ($1::uuid IS NULL OR user_id = $1) AND kind = 'stopped' AND note = $2)",
    )
    .bind(user)
    .bind(SPAN_NOTE)
    .fetch_one(pool)
    .await?;
    Ok(if paused {
        taken_out_sql(e)
    } else {
        format!("coalesce({e}.deleted_by = '{HIDDEN_BY}', false)")
    })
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
    DateTime<Utc>,
    Option<String>,
);

async fn load(db: impl sqlx::PgExecutor<'_>, user: Uuid) -> sqlx::Result<BTreeMap<Uuid, Pause>> {
    let rows: Vec<OpRow> = sqlx::query_as(
        "SELECT seq, pause_id, action, kinds, start_at, end_at, acted_at, order_at, device_id
           FROM core.pause_op WHERE user_id = $1 ORDER BY seq",
    )
    .bind(user)
    .fetch_all(db)
    .await?;
    let mut grouped: BTreeMap<Uuid, (BTreeSet<PauseKind>, Vec<Op>)> = BTreeMap::new();
    let mut clocks: BTreeMap<String, usize> = BTreeMap::new();
    for (seq, pause_id, action, kinds, start, end, at, order, device) in rows {
        let clock = device.map_or(0, |d| {
            let next = clocks.len() + 1;
            *clocks.entry(d).or_insert(next)
        });
        let entry = grouped.entry(pause_id).or_default();
        entry
            .0
            .extend(kinds.iter().filter_map(|k| PauseKind::parse(k)));
        let action = match (action.as_str(), start, end) {
            ("start", Some(start), Some(end)) => Action::Start { start, end },
            ("extend", _, Some(end)) => Action::Extend { end },
            _ => Action::Resume,
        };
        entry.1.push(Op {
            seq,
            at,
            order,
            clock,
            action,
        });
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

/// 台帳から出した時間を `core.coverage_span` へ写す（違う行だけを足し引きする）。足した行と消した行を返す。
/// **排他の錠を持って呼ぶ。**
async fn sync_spans(
    conn: &mut PgConnection,
    user: Uuid,
) -> sqlx::Result<(Vec<SourceSpan>, Vec<SourceSpan>)> {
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
    let mut gone = Vec::new();
    for (id, source, s, e) in have {
        let span = (source, s, e);
        if !wanted.remove(&span) {
            stale.push(id);
            gone.push(span);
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
    Ok((wanted.into_iter().collect(), gone))
}

/// 位置の停止が止める論理ソース。
pub(crate) async fn location_sources(conn: &mut PgConnection) -> sqlx::Result<Vec<String>> {
    sources_of(conn, PauseKind::Location).await
}

/// 種類 `wanted` の停止が止める論理ソース。
pub(crate) async fn sources_of(
    conn: &mut PgConnection,
    wanted: PauseKind,
) -> sqlx::Result<Vec<String>> {
    let sources: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.logical_source, k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id",
    )
    .fetch_all(conn)
    .await?;
    Ok(sources
        .into_iter()
        .filter(|(source, kind)| kind_of(source, kind) == Some(wanted))
        .map(|(source, _)| source)
        .collect())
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

/// 原因（消した滞在・停止）ごとの最後の行が `erase` のまま = その原因でまだ消えている。`{d}` は台帳の別名。
const OPEN_CAUSE: &str =
    "d.action = 'erase' AND d.seq = (SELECT max(l.seq) FROM core.deletion_ledger l
      WHERE l.event_id = d.event_id AND l.cause_event_id = d.cause_event_id)";
/// 記録 `{event}` に、まだ開いている原因が無いか。
///
/// **`NOT EXISTS` で書かない。** 結合に組み替えられ、台帳をまとめて書いた直後（統計がまだ無い）は件数の 2 乗の総当たりになる
/// （3 万件で 60 秒を超えた）。`DISTINCT ON` を持つ問い合わせの値は組み替えられず、1 件ごとに索引で引く。
pub(crate) fn no_open_cause(event: &str, only: &str) -> String {
    format!(
        "(SELECT count(*) FROM (
             SELECT DISTINCT ON (d.cause_event_id) d.action FROM core.deletion_ledger d
              WHERE d.event_id = {event} {only} ORDER BY d.cause_event_id, d.seq DESC) latest
           WHERE latest.action = 'erase') = 0"
    )
}
/// 停止を原因とする行か（`$1` は利用者）。
pub(crate) const BY_PAUSE: &str =
    "d.cause_event_id IN (SELECT pause_id FROM core.pause_op WHERE user_id = $1 AND action = 'start')";

/// 停止の指定が後から届いた分: もう入っていた記録を隠し、止めないことになった記録を戻す。
/// **本文は消さない**（戻せる側に倒す）。滞在を作り直す日（滞在に関わるソースが変わった日だけ）を返す。
///
/// 1 件が消えているかは、滞在を消す操作と同じく**原因ごとの台帳**で決める。先に滞在の方で消えていた記録にも停止を原因とする行を足し、
/// 停止の側を外しても別の原因が残っていれば消えたままにする（どちらの順に戻しても、片方だけで見えるようにはならない）。
async fn reconcile(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Uuid,
    pause_id: Uuid,
    added: &[(String, DateTime<Utc>, DateTime<Utc>)],
) -> sqlx::Result<(i64, i64, BTreeSet<NaiveDate>)> {
    // 錠の順は「停止 → 滞在 → 印 → 記録の行」（取り込み・作り直し・印の付け外しと同じ向き）
    sqlx::query("SELECT pg_advisory_xact_lock($1, hashtext($2::text))")
        .bind(stay_store::LOCK_KEY)
        .bind(user)
        .execute(&mut **tx)
        .await?;
    crate::withhold::lock_user(tx, user).await?;

    let located = stay_store::rebuild_sources(tx, user).await?;
    let untouched = no_open_cause("e.id", &format!("AND {BY_PAUSE}"));
    let free = no_open_cause("x.id", "");
    let mut days = BTreeSet::new();
    let mut hidden = 0;
    for (source, s, e) in added {
        // 当たるかは `core.pause_hits` が決める。ここは索引で引くための粗い絞り込み（当たりうる行を落とさない）
        let near = match source.as_str() {
            "c03-timeline-visit"
            | "c03-timeline-move"
            | "c03-legacy-visit"
            | "c03-legacy-activity" => "e.event_time < $4",
            "c01-app-usage-rollup" => "e.event_time > $3",
            _ => "e.event_time >= $3 AND e.event_time < $4",
        };
        let rows: Vec<(NaiveDate, bool, i64)> = sqlx::query_as(&format!(
            "WITH hit AS MATERIALIZED (
                 SELECT e.id, e.event_time, e.external_id, e.deleted_at, e.deleted_by
                   FROM core.event e
                  WHERE e.user_id = $1 AND e.logical_source = $2 AND e.origin = 'collected' AND e.raw <> ''
                    AND {near}
                    AND core.pause_hits(e.logical_source, e.event_time, e.end_time, e.payload, $3, $4)
                    AND {untouched}
                  ORDER BY e.id FOR UPDATE),
             upd AS (
                 UPDATE core.event x SET deleted_at = now(), deleted_by = '{HIDDEN_BY}'
                   FROM hit WHERE x.id = hit.id AND hit.deleted_at IS NULL),
             led AS (
                 INSERT INTO core.deletion_ledger
                   (event_id, user_id, logical_source, action, cause_event_id, mark, server_version)
                 SELECT id, $1, $2, 'erase', $5, coalesce(deleted_by, '{HIDDEN_BY}'), $6 FROM hit),
             org AS (
                 INSERT INTO core.pause_skipped_original (user_id, sha256)
                 SELECT $1, external_id FROM hit WHERE $2 = ANY($7) AND external_id IS NOT NULL
                 ON CONFLICT DO NOTHING)
             SELECT (event_time AT TIME ZONE '{DAY_TZ}')::date, deleted_at IS NULL, count(*)
               FROM hit GROUP BY 1, 2"
        ))
        .bind(user)
        .bind(source)
        .bind(s)
        .bind(e)
        .bind(pause_id)
        .bind(crate::BUILD_STAMP)
        .bind(&crate::media::ORIGINAL_SOURCES[..])
        .fetch_all(&mut **tx)
        .await?;
        for (day, was_visible, n) in rows {
            if located.contains(source) {
                days.insert(day);
            }
            hidden += if was_visible { n } else { 0 };
        }
    }
    // 文を 2 つに分ける: 先に停止を原因とする行を閉じ、次の文で「開いた原因が残っていない記録」を戻す。
    // 1 つの文にすると、閉じた分がまだ見えないので突き合わせが要り、件数の 2 乗で遅くなる
    let closed: Vec<Uuid> = sqlx::query_scalar(&format!(
        "WITH latest AS MATERIALIZED (
             SELECT DISTINCT ON (d.event_id, d.cause_event_id) d.event_id, d.cause_event_id, d.action, d.mark
               FROM core.deletion_ledger d WHERE {BY_PAUSE}
              ORDER BY d.event_id, d.cause_event_id, d.seq DESC)
         INSERT INTO core.deletion_ledger
           (event_id, user_id, logical_source, action, cause_event_id, mark, server_version)
         SELECT e.id, $1, e.logical_source, 'restore', l.cause_event_id, l.mark, $3
           FROM latest l
          -- OFFSET 0: 結合に組み替えさせず、1 件ごとに主キーで引く（上の `no_open_cause` と同じ理由）。
          -- 利用者は外で見る。中に書くと、統計が古い時に利用者の索引が選ばれ、1 件ごとに全部の記録を読む（13 万件で 5 分を超えた）
          CROSS JOIN LATERAL (SELECT id, user_id, logical_source, event_time, end_time, payload, raw FROM core.event
                               WHERE id = l.event_id OFFSET 0) e
          WHERE l.action = 'erase' AND e.user_id = $1 AND e.raw <> ''
            AND NOT EXISTS (SELECT 1 FROM core.coverage_span s
                             WHERE s.user_id = $1 AND s.logical_source = e.logical_source
                               AND s.kind = 'stopped' AND s.note = $2
                               AND core.pause_hits(e.logical_source, e.event_time, e.end_time, e.payload,
                                                   s.started_at, s.ended_at))
         RETURNING event_id"
    ))
    .bind(user)
    .bind(SPAN_NOTE)
    .bind(crate::BUILD_STAMP)
    .fetch_all(&mut **tx)
    .await?;
    let back: Vec<(NaiveDate, bool, i64)> = sqlx::query_as(&format!(
        "WITH upd AS (
             UPDATE core.event x SET deleted_at = NULL, deleted_by = NULL
              WHERE x.id = ANY($1) AND x.deleted_at IS NOT NULL
                AND {free}
             RETURNING x.event_time, x.logical_source)
         SELECT (event_time AT TIME ZONE '{DAY_TZ}')::date, logical_source = ANY($2), count(*)
           FROM upd GROUP BY 1, 2"
    ))
    .bind(&closed)
    .bind(&located)
    .fetch_all(&mut **tx)
    .await?;
    let restored = back.iter().map(|(_, _, n)| n).sum();
    days.extend(
        back.into_iter()
            .filter_map(|(day, located, _)| located.then_some(day)),
    );
    Ok((hidden, restored, days))
}

/// 停止で隠した記録に、止めた時間の**外**へ動く更新が届いた: 停止を原因とする行を閉じ、ほかの原因が無ければ見えるように戻す。
/// 戻したら真（続けて今までどおりの更新を当てる）。印の錠を取った後に呼ぶ。
pub(crate) async fn release_moved(
    conn: &mut PgConnection,
    user: Uuid,
    event: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query(&format!(
        "INSERT INTO core.deletion_ledger
           (event_id, user_id, logical_source, action, cause_event_id, mark, server_version)
         SELECT d.event_id, d.user_id, d.logical_source, 'restore', d.cause_event_id, d.mark, $3
           FROM core.deletion_ledger d WHERE d.event_id = $2 AND {BY_PAUSE} AND {OPEN_CAUSE}"
    ))
    .bind(user)
    .bind(event)
    .bind(crate::BUILD_STAMP)
    .execute(&mut *conn)
    .await?;
    sqlx::query(&format!(
        "UPDATE core.event e SET deleted_at = NULL, deleted_by = NULL
          WHERE e.id = $1 AND e.deleted_by = '{HIDDEN_BY}' AND {}",
        no_open_cause("e.id", "")
    ))
    .bind(event)
    .execute(conn)
    .await
    .map(|r| r.rows_affected() > 0)
}

// ------------------------------------------------------------------ 口

/// 週・月・年のアプリ利用の合計 `{e}`（`core.event` の別名）が、止めた時間と重なるか。衛星の読み出しが使う。
///
/// 合計は `[begin, event_time)` で見る（携帯は `event_time` に箱の終わりを書く）。止めた時間も終わりを含まないので、端で触れるだけなら重ならない。
/// 始まりを読めない（終わりより後の値を含む）合計は、どこまで重なるか分からないので、終わりより前に止めた時間があれば重なるとみなす。粒度を読めない物も合計とみなす。
pub(crate) fn total_over_pause_sql(e: &str) -> String {
    format!(
        "({e}.logical_source = '{ROLLUP_SOURCE}'
          AND {e}.payload->>'granularity' IS DISTINCT FROM 'daily'
          AND EXISTS (SELECT 1 FROM core.coverage_span ps
                       WHERE ps.user_id = {e}.user_id AND ps.logical_source = {e}.logical_source
                         AND ps.kind = 'stopped' AND ps.note = '{SPAN_NOTE}'
                         AND ps.started_at < {e}.event_time
                         AND ps.ended_at > CASE WHEN core.try_timestamptz({e}.payload->>'begin') <= {e}.event_time
                                                THEN core.try_timestamptz({e}.payload->>'begin') ELSE '-infinity' END))"
    )
}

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
    /// 端末がこの操作を送る時の、`at` と同じ時計の時刻。収集アプリは必ず書く（送り直しのたびに書き直す）。時計のずれを見る
    #[serde(default)]
    pub sent_at: Option<DateTime<Utc>>,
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
    /// 端末の操作に、操作した時刻・送った時刻・端末の識別子のどれかが無い
    MissingDevice,
    /// 端末の時計が、サーバの時計と 1 時間を超えてずれている。または、操作した時刻がありえない
    ClockSkew,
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
    /// 操作した時刻。**端末の値は丸めない** —— 丸めると、すぐ届いたか後で届いたかで答えが変わる
    at: DateTime<Utc>,
    /// 操作した時刻をサーバの時計に直した値（並べる順）
    order: DateTime<Utc>,
}

/// `received` は求めが届いた時刻。まとめて届いた操作の間で、処理にかかった時間を時計のずれと取り違えない。
fn check(
    req: &PauseOpRequest,
    via: Writer,
    now: DateTime<Utc>,
    received: DateTime<Utc>,
) -> Result<Checked, PauseError> {
    let device = via == Writer::Collector;
    let (claimed, order) = if device {
        if req
            .device_id
            .as_deref()
            .is_none_or(|d| d.trim().is_empty() || d.contains('\0'))
        {
            return Err(PauseError::MissingDevice);
        }
        let sent = req.sent_at.ok_or(PauseError::MissingDevice)?;
        let at = micros(req.at.ok_or(PauseError::MissingDevice)?);
        if (sent - now).abs() > DEVICE_CLOCK_TOLERANCE
            || at > sent + START_GRACE
            || at < feature_since()
        {
            return Err(PauseError::ClockSkew);
        }
        (at, micros(at + (received - sent)))
    } else {
        (now, now)
    };
    let end = req.end_at.map(micros);
    let mut out = Checked {
        kinds: Vec::new(),
        start: None,
        end: None,
        at: claimed,
        order,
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
                if claimed - start > START_GRACE {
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

async fn op_one(
    app: &App,
    req: &PauseOpRequest,
    via: Writer,
    received: DateTime<Utc>,
) -> Result<PauseOpResult, Failed> {
    let now = micros(app.now());
    let db = |e| internal_at("pause.op", e);
    let mut tx = app.pool.begin().await.map_err(db)?;
    // 長い操作が走っている間の送り直しは、接続を握って待ち続けずに諦める（待ちが重なると、画面の読み出しまで接続が取れない）
    sqlx::query("SELECT set_config('lock_timeout', $1, true)")
        .bind(LOCK_WAIT)
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    lock_exclusive(&mut tx, req.user_id).await.map_err(|e| {
        match e.as_database_error().and_then(|d| d.code()) {
            Some(code) if code == "55P03" => {
                (StatusCode::SERVICE_UNAVAILABLE, "pause_busy".to_owned())
            }
            _ => db(e),
        }
    })?;
    sqlx::query("SELECT set_config('lock_timeout', '0', true)")
        .execute(&mut *tx)
        .await
        .map_err(db)?;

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
            && (via == Writer::Web
                || req.start_at.is_none()
                || start == req.start_at.map(micros).max(req.at.map(micros)))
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

    let mut checked = match check(req, via, now, received) {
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
        // 画面の操作は、もう届いている操作を見た後の物。どれよりも後に並べる
        let latest: Option<DateTime<Utc>> =
            sqlx::query_scalar(
                "SELECT max(CASE WHEN via = 'collector' AND abs(extract(epoch FROM order_at - acted_at)) <= $2
                                 THEN greatest(acted_at, order_at) ELSE order_at END)
                   FROM core.pause_op WHERE pause_id = $1",
            )
                .bind(req.pause_id)
                .bind(TRANSIT.num_seconds())
                .fetch_one(&mut *tx)
                .await
                .map_err(db)?;
        if let Some(latest) = latest.filter(|l| *l > checked.order) {
            checked.order = latest; // 同じ時刻なら画面の操作が後になる（`settle`）
        }
    }

    sqlx::query(
        "INSERT INTO core.pause_op
           (id, user_id, pause_id, action, kinds, start_at, end_at, acted_at, device_at, via, device_id, received_at, order_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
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
    .bind(checked.order)
    .execute(&mut *tx)
    .await
    .map_err(db)?;
    let (added, gone) = sync_spans(&mut tx, req.user_id).await.map_err(db)?;
    let (hidden, restored, mut days) = reconcile(&mut tx, req.user_id, req.pause_id, &added)
        .await
        .map_err(db)?;
    // 滞在は止めた時間の所で分かれるので、位置の記録が 1 件も動かなくても、止めた時間の端が変わった日は作り直す
    let places = stay_store::location_sources(&mut tx, req.user_id)
        .await
        .map_err(db)?;
    days.extend(
        added
            .iter()
            .chain(&gone)
            .filter(|(source, _, _)| places.contains(source))
            .flat_map(|(_, s, e)| [*s, *e])
            // 端末の時計が進んでいる分までは、先の時刻も見る（ずれの分だけ先の位置が、もう届いている）
            .filter(|edge| *edge <= now + DEVICE_CLOCK_TOLERANCE)
            .map(stay_store::jst_date),
    );
    // 隠した・戻した位置の日の滞在も、**同じまとまりの中で**作り直す。確定の後に回すと、直後に止まった時に、記録と滞在が
    // 食い違ったまま、送り直しは「もう受けた」になって直らない
    let started = std::time::Instant::now();
    let rebuilt = days.len();
    for day in days {
        stay_store::rebuild_paused_day(&mut tx, req.user_id, day)
            .await
            .map_err(|e| match e.downcast::<sqlx::Error>() {
                Ok(e) => db(e),
                Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()),
            })?;
    }
    tx.commit().await.map_err(db)?;
    if rebuilt > 0 {
        tracing::info!(
            kind = "stay.rebuild",
            op = "pause",
            days = rebuilt,
            took_ms = started.elapsed().as_millis() as u64,
            "停止の操作で滞在を作り直した"
        );
    }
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
              (status = 401), (status = 426), (status = 503)))]
pub async fn pauses_post(
    State(app): State<App>,
    headers: HeaderMap,
    body: Result<Json<serde_json::Value>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<Vec<PauseOpResult>>), crate::contract_version::Refusal> {
    let received = app.now();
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
                // 携帯が待ちきれずに切っても最後まで走らせる（巻き戻ると、送り直しがまた同じ所で切れて、いつまでも伝わらない）
                Ok(req) => {
                    let app = app.clone();
                    crate::web_session::run_through("pause.op", async move {
                        op_one(&app, &req, via, received).await
                    })
                    .await??
                }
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
