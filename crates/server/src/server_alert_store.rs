//! サーバが判定した異常の追記専用台帳（CH39 / design D8）。

use crate::backup::alert::{BackupAlertKind, Judged};
use chrono::{DateTime, Utc};

/// 台帳の始まりの識別子と、現在の異常の数え始め。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAlert {
    pub alert_id: i64,
    pub domain: String,
    pub kind: String,
    pub since: DateTime<Utc>,
    pub last_success_at: Option<DateTime<Utc>>,
}

fn kind_name(kind: BackupAlertKind) -> (&'static str, &'static str) {
    match kind {
        BackupAlertKind::Stale => ("backup", "backup_stale"),
        BackupAlertKind::ChosenUnavailable => ("backup", "backup_chosen_unavailable"),
        BackupAlertKind::Unreadable => ("backup", "backup_unreadable"),
        BackupAlertKind::LocalOff => ("backup", "backup_off"),
        BackupAlertKind::LocalOffLong => ("backup", "backup_off_long"),
        BackupAlertKind::OffsiteOff => ("offsite", "offsite_off"),
        BackupAlertKind::OffsiteOffLong => ("offsite", "offsite_off_long"),
        BackupAlertKind::OffsiteNoSource => ("offsite", "offsite_no_source"),
    }
}

/// 判定済みのバックアップ異常を、同じ利用者の問い合わせ同士で直列化して台帳へ反映する。
/// `Pending` は判定そのものがまだ無いため、読み書きとも行わない。
pub async fn judge_and_record(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    device_id: Option<&str>,
    judged: Judged,
) -> Result<Vec<ServerAlert>, sqlx::Error> {
    judge_and_record_in_domain(pool, user, now, device_id, judged, None).await
}

pub async fn close_domain(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    device_id: Option<&str>,
    domain: &str,
) -> Result<Vec<ServerAlert>, sqlx::Error> {
    judge_and_record_in_domain(
        pool,
        user,
        now,
        device_id,
        Judged::Ready(None),
        Some(domain),
    )
    .await
}

async fn judge_and_record_in_domain(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    device_id: Option<&str>,
    judged: Judged,
    domain_override: Option<&str>,
) -> Result<Vec<ServerAlert>, sqlx::Error> {
    let Judged::Ready(alert) = judged else {
        return Ok(Vec::new());
    };
    let named = alert.map(|alert| (kind_name(alert.kind), alert));
    let domain = domain_override.unwrap_or_else(|| named.map_or("backup", |((d, _), _)| d));
    let active = named.map(|((_, kind), alert)| Active {
        kind,
        since: alert.since.unwrap_or(now),
        last_success_at: alert.last_success_at,
        reopen: Reopen::Never,
    });
    record_in_domain(pool, user, now, device_id, domain, active, false).await
}

/// 原本の確かめの異常を台帳へ反映する（#611）。`current` は種類と数え始め。数え始めが変わったら（新しい食い違いが増えたら）、
/// 前の異常を閉じて別の異常として始める —— 端末は異常ごとに 1 回しか鳴らないので、残っている古い食い違いに新しい分が隠れない。
/// `unknown` は、まだ確かめていないので異常が無いとは言えない事（開いている異常を閉じずに返す）。
#[allow(clippy::too_many_arguments)]
pub async fn record_originals(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    device_id: Option<&str>,
    domain: &str,
    current: Option<(&'static str, DateTime<Utc>)>,
    unknown: bool,
    last_success_at: Option<DateTime<Utc>>,
) -> Result<Vec<ServerAlert>, sqlx::Error> {
    let active = current.map(|(kind, since)| Active {
        kind,
        since,
        last_success_at,
        reopen: if domain == crate::originals_check::DOMAIN_MISMATCH {
            Reopen::WhenMoved
        } else {
            Reopen::Never
        },
    });
    record_in_domain(pool, user, now, device_id, domain, active, unknown).await
}

/// 戻せるかを試す時期を台帳へ反映する（#610）。保管先か鍵を替える前から出ている知らせは閉じて、別の知らせとして始める
/// —— 端末は知らせごとに 1 回しか鳴らないので、替えた後の促しが前の促しに隠れない。
pub async fn record_restore_trial(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    device_id: Option<&str>,
    prompt: Option<crate::offsite::trial::Prompt>,
) -> Result<Vec<ServerAlert>, sqlx::Error> {
    let active = prompt.map(|prompt| Active {
        kind: "restore_trial_due",
        since: prompt.since,
        last_success_at: prompt.last_success_at,
        reopen: prompt
            .replaced_at
            .map_or(Reopen::Never, Reopen::OpenedBefore),
    });
    record_in_domain(pool, user, now, device_id, "restore_trial", active, false).await
}

/// 同じ種類の異常が続いているとき、別の異常として始め直す場合。
#[derive(Clone, Copy)]
enum Reopen {
    Never,
    /// 数え始めが変わったら。
    WhenMoved,
    /// 出ている異常の数え始めが、この時刻より前なら。
    OpenedBefore(DateTime<Utc>),
}

/// 台帳へ反映する、いまの異常 1 つ。
struct Active {
    kind: &'static str,
    since: DateTime<Utc>,
    last_success_at: Option<DateTime<Utc>>,
    reopen: Reopen,
}

async fn record_in_domain(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    device_id: Option<&str>,
    domain: &str,
    active: Option<Active>,
    unknown: bool,
) -> Result<Vec<ServerAlert>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('server_alert_ledger:' || $1::text, 0))",
    )
    .bind(user)
    .execute(&mut *tx)
    .await?;

    let mut current: Option<(i64, String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT opened.id, latest.kind, latest.counted_from
           FROM core.server_alert_ledger opened
           JOIN LATERAL (
             SELECT kind, counted_from
               FROM core.server_alert_ledger
              WHERE (id = opened.id OR alert_id = opened.id)
                AND event IN ('opened', 'changed')
              ORDER BY id DESC LIMIT 1
           ) latest ON true
          WHERE opened.user_id = $1 AND opened.event = 'opened' AND opened.domain = $2
            AND NOT EXISTS (
              SELECT 1 FROM core.server_alert_ledger closed
               WHERE closed.alert_id = opened.id AND closed.event = 'closed'
            )
          ORDER BY opened.id DESC LIMIT 1",
    )
    .bind(user)
    .bind(domain)
    .fetch_optional(&mut *tx)
    .await?;

    let ended = match (&current, &active) {
        (Some(_), None) => !unknown,
        (Some((_, _, since)), Some(active)) => match active.reopen {
            Reopen::Never => false,
            Reopen::WhenMoved => *since != active.since,
            Reopen::OpenedBefore(at) => *since < at,
        },
        (None, _) => false,
    };
    if ended {
        if let Some((id, _, _)) = current.take() {
            sqlx::query(
                "INSERT INTO core.server_alert_ledger (user_id, alert_id, event, domain, judged_at)
                 VALUES ($1, $2, 'closed', $3, $4)",
            )
            .bind(user)
            .bind(id)
            .bind(domain)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
    }

    let active = match active {
        None => match current {
            Some((id, kind, since)) => (id, kind, since, None),
            None => {
                tx.commit().await?;
                return Ok(Vec::new());
            }
        },
        Some(active) => {
            let kind = active.kind;
            let counted_from = active.since;
            let last_success_at = active.last_success_at;
            match current {
                Some((id, current_kind, current_since)) if current_kind == kind => {
                    (id, current_kind, current_since, last_success_at)
                }
                Some((id, _, _)) => {
                    sqlx::query(
                        "INSERT INTO core.server_alert_ledger
                           (user_id, alert_id, event, domain, kind, counted_from, judged_at)
                         VALUES ($1, $2, 'changed', $3, $4, $5, $6)",
                    )
                    .bind(user)
                    .bind(id)
                    .bind(domain)
                    .bind(kind)
                    .bind(counted_from)
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
                    (id, kind.to_owned(), counted_from, last_success_at)
                }
                None => {
                    let id: i64 = sqlx::query_scalar(
                        "INSERT INTO core.server_alert_ledger
                           (user_id, event, domain, kind, counted_from, judged_at)
                         VALUES ($1, 'opened', $2, $3, $4, $5)
                         RETURNING id",
                    )
                    .bind(user)
                    .bind(domain)
                    .bind(kind)
                    .bind(counted_from)
                    .bind(now)
                    .fetch_one(&mut *tx)
                    .await?;
                    (id, kind.to_owned(), counted_from, last_success_at)
                }
            }
        }
    };

    if let Some(device_id) = device_id {
        sqlx::query(
            "INSERT INTO core.server_alert_ledger
               (user_id, alert_id, event, domain, judged_at, device_id)
             VALUES ($1, $2, 'delivered', $3, $4, $5)
             ON CONFLICT (alert_id, device_id) WHERE event = 'delivered' DO NOTHING",
        )
        .bind(user)
        .bind(active.0)
        .bind(domain)
        .bind(now)
        .bind(device_id)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(vec![ServerAlert {
        alert_id: active.0,
        domain: domain.to_owned(),
        kind: active.1,
        since: active.2,
        last_success_at: active.3,
    }])
}
