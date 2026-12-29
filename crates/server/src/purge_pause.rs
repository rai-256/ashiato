// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 滞在を本文ごと消す時に、**隣り合う止めた時間**に隠れていた位置の本文も一緒に消す（issue #612）。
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

use crate::pause::{self, Interval};
use crate::stay_store::{self, LocationScope};

/// 一緒に消す止めた時間 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, utoipa::ToSchema)]
pub struct PurgePause {
    /// 止めた時間の始まり
    pub start: DateTime<Utc>,
    /// 止めた時間の終わり
    pub end: DateTime<Utc>,
    /// この時間に隠れていて、一緒に本文が消える記録の数（`counts` に入っている）
    pub records: u32,
}

/// 隣り合う止めた時間から集めた、一緒に消す分。
#[derive(Debug)]
pub(crate) struct Beside {
    /// 後から届いた分も消す時間帯（滞在の時間と、続けて消した止めた時間）
    pub(crate) erased: Interval,
    /// 隠れた滞在を探す時間帯（`erased` と、記録を消した止めた時間）
    pub(crate) spans: Vec<Interval>,
    pub(crate) pauses: Vec<PurgePause>,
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
    /// 位置の停止が止める論理ソース。ほかの種類の停止で隠れた物は、位置を持っていても一緒に消さない
    paused: Vec<String>,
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

    /// 止めた時間に隠れている記録と、そのいちばん遅い時刻。
    async fn hidden(
        &self,
        conn: &mut PgConnection,
        (from, to): Interval,
    ) -> sqlx::Result<Vec<(Uuid, DateTime<Utc>)>> {
        sqlx::query_as(&format!(
            "SELECT e.id, {end} FROM core.event e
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
        .bind(&self.paused)
        .fetch_all(conn)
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

/// 滞在 `[start, end]` と隣り合う止めた時間に隠れていた位置を集める。**書かない。**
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
        ids: BTreeSet::new(),
    };
    let criteria = stay_store::current_criteria(&mut *conn, user)
        .await?
        .unwrap_or_else(crate::stay::Criteria::default_values);
    let stopped = pause::merge(
        sqlx::query_as(
            "SELECT DISTINCT started_at, ended_at FROM core.coverage_span
              WHERE user_id = $1 AND kind = 'stopped' AND note = $2 AND logical_source = ANY($3)",
        )
        .bind(user)
        .bind(pause::SPAN_NOTE)
        .bind(&criteria.sources)
        .fetch_all(&mut *conn)
        .await?,
    );
    let LocationScope { points, intervals } = LocationScope::of_user(&mut *conn, user).await?;
    let gap = Duration::minutes(i64::from(criteria.gap_minutes));
    let scope = Scope {
        now,
        user,
        stay,
        points,
        intervals,
        paused: pause::location_sources(&mut *conn).await?,
        gap,
        base: criteria.sources,
        radius_m: f64::from(criteria.radius_m),
    };

    // 後ろへ。`reach` は、後から届いた分も消す時間帯を、まだ続けて延ばせるか
    let (mut at, mut reach) = (end, true);
    for (s, u) in stopped.iter().copied().filter(|(_, u)| *u > end) {
        if s > at && scope.between(conn, at, s).await? {
            break;
        }
        let rows = scope.hidden(conn, (s, u)).await?;
        // まだ終わっていないかもしれない停止は、隠れている記録のある所まで（これから届く分を先に消さない）
        // 今より先の時刻の記録は、消すが、時間を延ばす根拠にしない
        let upto = if scope.any_after(conn, u).await? {
            Some(u - TICK)
        } else {
            rows.iter()
                .map(|(_, t)| (*t).min(u - TICK))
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
        out.take((s, u), upto.unwrap_or(s), rows);
        at = u;
    }

    // 前へ
    let (mut at, mut reach) = (start, true);
    for (s, u) in stopped.iter().copied().rev().filter(|(s, _)| *s < start) {
        if u < at && scope.between(conn, u, at).await? {
            break;
        }
        let rows = scope.hidden(conn, (s, u)).await?;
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
        out.take((s, u), u - TICK, rows);
        at = s;
    }
    out.pauses.sort_by_key(|p| p.start);
    out.spans.push(out.erased);
    Ok(out)
}

impl Beside {
    fn take(
        &mut self,
        (start, end): Interval,
        upto: DateTime<Utc>,
        rows: Vec<(Uuid, DateTime<Utc>)>,
    ) {
        let before = self.ids.len();
        self.ids.extend(rows.into_iter().map(|(id, _)| id));
        let records = u32::try_from(self.ids.len() - before).unwrap_or(u32::MAX);
        if records > 0 {
            self.spans.push((start, upto));
            self.pauses.push(PurgePause {
                start,
                end,
                records,
            });
        }
    }
}
