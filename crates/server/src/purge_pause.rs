// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 滞在を本文ごと消す時に、止めた時間に隠れていた記録（位置と、場所の付いた書庫の Chrome の履歴）の本文も一緒に消す（issue #612）。
//!
//! 消す止めた時間は 2 通り。どちらでもない分は隠れたまま残し、残る件数を確認に出す（`remaining`）。
//! 1. **隣り合う止めた時間**（片方の滞在だけでも消す）
//! 2. **前後の滞在を両方とも本文ごと消した時の、間の止めた時間**（見える位置を挟んでいても消す）
//!
//! 滞在は止めた所で前後に分かれるので、止めた時間の位置はどの滞在の時間にも入らない。
//! 隣り合う = 滞在の端から止めた時間までに、滞在の判定に使える位置の記録が無い（続く停止も同じ決まりでたどる）。
//! 別に消した滞在の位置も「有る」と数えるので、その向こうの停止までは届かない。
//!
//! 消すのは、止めたことだけで隠れている記録。本人が別に消した記録は、同じ時間にあっても消さない。

use std::collections::BTreeSet;

use chrono::{DateTime, Duration, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::pause::{self, Interval, PauseKind};
use crate::stay_store::{self, LocationScope};

/// 止めた時間 1 つと、そこに隠れている記録の数。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PurgePause {
    /// 止めた時間の始まり
    pub start: DateTime<Utc>,
    /// 止めた時間の終わり
    pub end: DateTime<Utc>,
    /// 位置（書庫の位置を含む）
    pub locations: u32,
    /// 場所の付いた書庫の Chrome の履歴
    pub histories: u32,
    /// 隠れた滞在。2 つ以上の止めた時間にかかる物は、始めの 1 つにだけ数える
    pub stays: u32,
}

/// 止めた時間から集めた、一緒に消す分と、残る分。
#[derive(Debug)]
pub(crate) struct Beside {
    /// 後から届いた分も消す時間帯（滞在の時間と、続けて消した止めた時間）
    pub(crate) erased: Interval,
    /// 隠れた滞在を探す時間帯（`erased` と、位置を消した止めた時間）
    pub(crate) spans: Vec<Interval>,
    pub(crate) pauses: Vec<PurgePause>,
    /// 前後の次の滞在までの間で、隠れたまま残る分
    pub(crate) remaining: Vec<PurgePause>,
    /// 一緒に本文を消す記録
    pub(crate) ids: BTreeSet<Uuid>,
}

const TICK: Duration = Duration::microseconds(1);

struct Scope {
    now: DateTime<Utc>,
    user: Uuid,
    stay: Uuid,
    points: Vec<String>,
    intervals: Vec<String>,
    /// 位置の停止が止める論理ソース
    located: Vec<String>,
    /// PC のブラウザ履歴の停止が止める論理ソース。位置の範囲（`within`）に入るのは、場所の付いた書庫の項目だけ。
    /// 写真とアプリ利用の停止で隠れた物は、位置を持っていても一緒に消さない
    histories: Vec<String>,
    /// 滞在の判定に使うソースと、使う精度の上限
    base: Vec<String>,
    radius_m: f64,
    gap: Duration,
}

/// 止めたことだけで隠れていて、本文が残る記録か（`$1` は利用者）。見えている記録ではいつも偽。
///
/// 原因ごとの台帳で決める。滞在と停止の両方で消えていて滞在だけを戻した記録は、印が滞在の方のまま残る。
/// 台帳の原因によらない印（取り込み元で消えた物など）は、止めたことだけで隠れたとはみなさない。
fn only_paused() -> String {
    format!(
        "coalesce(e.deleted_by IN ('{}', 'user:cascade', '{}') AND e.raw <> '' AND NOT {} AND {}, false)",
        pause::HIDDEN_BY,
        stay_store::USER_LATE,
        pause::no_open_cause("e.id", &format!("AND {}", pause::BY_PAUSE)),
        pause::no_open_cause("e.id", &format!("AND NOT ({})", pause::BY_PAUSE))
    )
}

/// `$1` 利用者・`$2` 点のソース・`$3` 区間のソース・`$4` 〜 `$5` の時間の位置の記録。
fn within() -> String {
    format!(
        "e.user_id = $1 AND {}",
        LocationScope::within_sql("e", "$2", "$3", "$4", "$5")
    )
}

/// 消す滞在（`$6`）と一緒に消えた記録か。
const OWN: &str = "EXISTS (SELECT 1 FROM core.deletion_ledger d
      WHERE d.event_id = e.id AND d.cause_event_id = $6 AND d.action = 'erase'
        AND d.seq = (SELECT max(l.seq) FROM core.deletion_ledger l
                      WHERE l.event_id = d.event_id AND l.cause_event_id = d.cause_event_id))";

impl Scope {
    /// `[from, to]` に、滞在の判定に使える位置の記録があるか（消した物も数える。止めたことだけで隠れた物は数えない）。
    /// 滞在の途切れの長さ以上に空いている時は、書庫の位置も数える（端末の位置が無いだけで、別の場所に居た事が分かる）。
    async fn between(
        &self,
        conn: &mut PgConnection,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> sqlx::Result<bool> {
        let mut sources = self.base.clone();
        if to - from >= self.gap {
            sources.extend(self.points.iter().chain(&self.intervals).cloned());
        }
        sqlx::query_scalar(&format!(
            "SELECT EXISTS (SELECT 1 FROM core.event e
              WHERE {within} AND e.logical_source = ANY($7) AND NOT {only_paused} AND NOT {OWN}
                AND (e.raw = '' OR NOT e.logical_source = ANY($9) OR
                     (jsonb_typeof(e.payload->'lat') = 'number' AND jsonb_typeof(e.payload->'lon') = 'number'
                      AND CASE WHEN jsonb_typeof(e.payload->'acc_m') = 'number'
                               THEN (e.payload->>'acc_m')::float8 <= $8 ELSE true END)))",
            within = within(),
            only_paused = only_paused(),
        ))
        .bind(self.user)
        .bind(&self.points)
        .bind(&self.intervals)
        .bind(from)
        .bind(to)
        .bind(self.stay)
        .bind(&sources)
        .bind(self.radius_m)
        .bind(&self.base)
        .fetch_one(conn)
        .await
    }

    /// `[from, to]` の、一緒には消さない位置の記録の、いちばん早い始まりと、いちばん遅い終わり。
    async fn others(
        &self,
        conn: &mut PgConnection,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> sqlx::Result<Option<Interval>> {
        let (first, last): (Option<DateTime<Utc>>, Option<DateTime<Utc>>) =
            sqlx::query_as(&format!(
                "SELECT min(e.event_time), max({end}) FROM core.event e
                  WHERE {within} AND e.raw <> '' AND NOT {only_paused} AND NOT {OWN}",
                end = stay_store::event_end_sql("e"),
                within = within(),
                only_paused = only_paused(),
            ))
            .bind(self.user)
            .bind(&self.points)
            .bind(&self.intervals)
            .bind(from)
            .bind(to)
            .bind(self.stay)
            .fetch_one(conn)
            .await?;
        Ok(first.zip(last))
    }

    /// 止めた時間に隠れている `sources` の記録。
    async fn hidden(
        &self,
        conn: &mut PgConnection,
        (from, to): Interval,
        sources: &[&[String]],
    ) -> sqlx::Result<Vec<Hidden>> {
        sqlx::query_as(&format!(
            "SELECT e.id, {end} AS end_at, e.logical_source = ANY($7) AS history FROM core.event e
              WHERE {within} AND e.logical_source = ANY($6) AND {only_paused} ORDER BY e.id",
            end = stay_store::event_end_sql("e"),
            within = within(),
            only_paused = only_paused(),
        ))
        .bind(self.user)
        .bind(&self.points)
        .bind(&self.intervals)
        .bind(from)
        .bind(to)
        .bind(sources.concat())
        .bind(&self.histories)
        .fetch_all(conn)
        .await
    }

    /// 前（`before`）か後ろの、次の滞在。一覧に出ている物と、本人が消した物だけを見る（作り直しが隠した物は数えない）。
    /// 返すのは、こちら側の端と、もう本文ごと消してあるか。重なっていれば、間は無い。
    async fn neighbor(
        &self,
        conn: &mut PgConnection,
        (start, end): Interval,
        before: bool,
    ) -> sqlx::Result<Option<(DateTime<Utc>, bool)>> {
        let (edge, side) = if before {
            ("end_at", "start_at < $3 ORDER BY end_at DESC")
        } else {
            ("start_at", "end_at > $4 ORDER BY start_at")
        };
        // 消した時間を台帳の範囲で読めない滞在（`operation_id` が無い）は、消した相手とみなさない
        sqlx::query_as(&format!(
            "SELECT {edge}, purged FROM (
                SELECT e.id, e.event_time AS start_at, {end} AS end_at, false AS purged FROM core.event e
                 WHERE e.user_id = $1 AND e.logical_source = 's01-stay' AND e.origin = 'derived'
                   AND e.deleted_at IS NULL
                UNION ALL
                SELECT v.id, v.start_at, v.end_at, v.purged AND v.operation_id IS NOT NULL
                  FROM core.stay_erased_purge v WHERE v.user_id = $1 AND v.deleted_by = 'user') s
              WHERE s.id <> $2 AND $3::timestamptz <= $4::timestamptz AND s.{side}, purged LIMIT 1",
            end = stay_store::event_end_sql("e"),
        ))
        .bind(self.user)
        .bind(self.stay)
        .bind(start)
        .bind(end)
        .fetch_optional(conn)
        .await
    }

    /// `at` から今までに、位置の記録が 1 件でも届いているか（止めた時間がもう過ぎたことの印）。
    /// 今より先の時刻の記録（端末の時計が進んでいた物）は印にしない。
    async fn any_after(&self, conn: &mut PgConnection, at: DateTime<Utc>) -> sqlx::Result<bool> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM core.event e
              WHERE e.user_id = $1 AND e.logical_source = ANY($2) AND e.event_time >= $3
                AND e.event_time <= $4)",
        )
        .bind(self.user)
        .bind(&self.points)
        .bind(at)
        .bind(self.now)
        .fetch_one(conn)
        .await
    }
}

#[derive(sqlx::FromRow)]
struct Hidden {
    id: Uuid,
    end_at: DateTime<Utc>,
    history: bool,
}

/// `sources` を本人が止めた時間。
async fn stopped(
    conn: &mut PgConnection,
    user: Uuid,
    sources: &[String],
) -> sqlx::Result<Vec<Interval>> {
    Ok(pause::merge(
        sqlx::query_as(
            "SELECT DISTINCT started_at, ended_at FROM core.coverage_span
              WHERE user_id = $1 AND kind = 'stopped' AND note = $2 AND logical_source = ANY($3)",
        )
        .bind(user)
        .bind(pause::SPAN_NOTE)
        .bind(sources)
        .fetch_all(conn)
        .await?,
    ))
}

/// 滞在 `[start, end]` の前後の止めた時間に隠れていた記録を集める。**書かない。**
pub(crate) async fn beside(
    conn: &mut PgConnection,
    user: Uuid,
    stay: Uuid,
    (start, end): Interval,
    now: DateTime<Utc>,
) -> sqlx::Result<Beside> {
    let mut out = Beside {
        erased: (start, end),
        spans: Vec::new(),
        pauses: Vec::new(),
        remaining: Vec::new(),
        ids: BTreeSet::new(),
    };
    let criteria = stay_store::current_criteria(&mut *conn, user)
        .await?
        .unwrap_or_else(crate::stay::Criteria::default_values);
    let located = stopped(conn, user, &criteria.sources).await?;
    let LocationScope { points, intervals } = LocationScope::of_user(&mut *conn, user).await?;
    let gap = Duration::minutes(i64::from(criteria.gap_minutes));
    let scope = Scope {
        now,
        user,
        stay,
        points,
        intervals,
        located: pause::sources_of(&mut *conn, PauseKind::Location).await?,
        histories: pause::sources_of(&mut *conn, PauseKind::PcBrowser).await?,
        gap,
        base: criteria.sources,
        radius_m: f64::from(criteria.radius_m),
    };

    // 後ろへ。`reach` は、後から届いた分も消す時間帯を、まだ続けて延ばせるか
    let (mut at, mut reach) = (end, true);
    let both = [&scope.located[..], &scope.histories[..]];
    for (s, u) in located.iter().copied().filter(|(_, u)| *u > end) {
        if s > at && scope.between(conn, at, s).await? {
            break;
        }
        let rows = scope.hidden(conn, (s, u), &both).await?;
        // まだ終わっていないかもしれない停止は、隠れている記録のある所まで（これから届く分を先に消さない）
        // 今より先の時刻の記録は、消すが、時間を延ばす根拠にしない
        let upto = if scope.any_after(conn, u).await? {
            Some(u - TICK)
        } else {
            rows.iter()
                .filter(|r| !r.history)
                .map(|r| r.end_at.min(u - TICK))
                .filter(|t| *t <= now)
                .max()
        };
        if let Some(upto) = upto {
            reach &= s - at < gap;
            if reach {
                let to = match scope.others(conn, at, upto).await? {
                    Some((first, _)) => {
                        reach = false;
                        upto.min(first - TICK)
                    }
                    None => upto,
                };
                if to >= s {
                    out.erased.1 = out.erased.1.max(to);
                }
            }
        }
        out.take((s, u), rows);
        at = u;
    }

    // 前へ
    let (mut at, mut reach) = (start, true);
    for (s, u) in located.iter().copied().rev().filter(|(s, _)| *s < start) {
        if u < at && scope.between(conn, u, at).await? {
            break;
        }
        let rows = scope.hidden(conn, (s, u), &both).await?;
        reach &= at - u < gap;
        if reach {
            let from = match scope.others(conn, s, at).await? {
                Some((_, last)) => {
                    reach = false;
                    s.max(last + TICK)
                }
                None => s,
            };
            if from < u {
                out.erased.0 = out.erased.0.min(from);
            }
        }
        out.take((s, u), rows);
        at = s;
    }
    // 前と後ろの、次の滞在までの間。相手がもう本文ごと消してあれば一緒に消し、そうでなければ残る分として数える。
    // 新しく届く記録まで消す時間（`erased`）は広げない
    let browsing = stopped(conn, user, &scope.histories).await?;
    let mut kept = BTreeSet::new();
    for before in [true, false] {
        let next = scope.neighbor(conn, (start, end), before).await?;
        let purged = next.is_some_and(|(_, purged)| purged);
        let edge = next.map(|(at, _)| at);
        let (from, to) = if before {
            (edge, Some(start))
        } else {
            (Some(end), edge)
        };
        // 位置の停止を先に見る（ブラウザの停止と重なる時間の履歴は、位置の停止の方に数える）
        let windows = [(&located, &both[..]), (&browsing, &both[1..])];
        for (spans, sources) in windows {
            for (s, u) in spans.iter().copied() {
                let clipped = (from.map_or(s, |x| x.max(s)), to.map_or(u, |x| x.min(u)));
                if clipped.0 >= clipped.1 {
                    continue;
                }
                let rows = scope.hidden(conn, clipped, sources).await?;
                if purged {
                    out.take(clipped, rows);
                } else {
                    out.leave(clipped, rows, &mut kept);
                }
            }
        }
    }
    out.pauses.sort_by_key(|p| (p.start, p.end));
    out.remaining.sort_by_key(|p| (p.start, p.end));
    out.spans.push(out.erased);
    Ok(out)
}

/// `rows` のうち `seen` にまだ無い物を足して、止めた時間 1 つ分の数にする。無ければ `None`。
fn tally(
    (start, end): Interval,
    rows: Vec<Hidden>,
    seen: &mut BTreeSet<Uuid>,
) -> Option<PurgePause> {
    let mut pause = PurgePause {
        start,
        end,
        locations: 0,
        histories: 0,
        stays: 0,
    };
    for row in rows {
        if seen.insert(row.id) {
            if row.history {
                pause.histories += 1;
            } else {
                pause.locations += 1;
            }
        }
    }
    (pause.locations + pause.histories > 0).then_some(pause)
}

/// 隠れた滞在 1 件を、かかっている始めの止めた時間に数える。滞在を隠すのは位置の停止だけ。
pub(crate) fn count_stay(pauses: &mut [PurgePause], (start, end): Interval) {
    if let Some(p) = pauses
        .iter_mut()
        .find(|p| p.locations > 0 && start < p.end && p.start < end)
    {
        p.stays += 1;
    }
}

impl Beside {
    fn take(&mut self, span: Interval, rows: Vec<Hidden>) {
        let Some(pause) = tally(span, rows, &mut self.ids) else {
            return;
        };
        // 隠れた滞在は、位置の停止の分だけを探す
        if pause.locations > 0 {
            self.spans.push(span);
        }
        self.pauses.push(pause);
    }

    /// 隠れたまま残る分。もう一緒に消すと決めた記録は数えない。
    fn leave(&mut self, span: Interval, mut rows: Vec<Hidden>, seen: &mut BTreeSet<Uuid>) {
        rows.retain(|r| !self.ids.contains(&r.id));
        self.remaining.extend(tally(span, rows, seen));
    }
}
