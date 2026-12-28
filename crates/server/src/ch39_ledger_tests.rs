#![allow(clippy::unwrap_used)]

use chrono::{DateTime, Utc};
use std::collections::BTreeSet;
use std::fs::File;

use zip::ZipArchive;

use crate::backup::alert::{BackupAlert, BackupAlertKind, Judged};
use crate::export_excluded_tests::World;
use crate::export_file_tests::export_once;
use crate::server_alert_store::judge_and_record;
use crate::testdb;

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn stale(since: &str) -> Judged {
    Judged::Ready(Some(BackupAlert {
        kind: BackupAlertKind::Stale,
        since: Some(at(since)),
        last_success_at: None,
    }))
}

fn unreadable() -> Judged {
    Judged::Ready(Some(BackupAlert {
        kind: BackupAlertKind::Unreadable,
        since: None,
        last_success_at: None,
    }))
}

async fn rows(
    pool: &sqlx::PgPool,
    user: uuid::Uuid,
) -> Vec<(
    String,
    Option<i64>,
    Option<String>,
    Option<DateTime<Utc>>,
    DateTime<Utc>,
    Option<String>,
)> {
    sqlx::query_as(
        "SELECT event, alert_id, kind, counted_from, judged_at, device_id
           FROM core.server_alert_ledger
          WHERE user_id = $1
          ORDER BY id",
    )
    .bind(user)
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
// Scenario: 新しく起きた異常は台帳に始まりが 1 行残る
async fn ch39_ledger_opened_once_for_repeated_judgement() {
    let pool = testdb::pool().await;
    let user = uuid::Uuid::new_v4();
    let now = at("2026-12-10T00:00:00Z");
    let first = judge_and_record(&pool, user, now, None, stale("2026-12-07T00:00:00Z"))
        .await
        .unwrap();
    let second = judge_and_record(
        &pool,
        user,
        now + chrono::TimeDelta::hours(1),
        None,
        stale("2026-12-07T00:00:00Z"),
    )
    .await
    .unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].alert_id, second[0].alert_id);
    let opened: Vec<_> = rows(&pool, user)
        .await
        .into_iter()
        .filter(|row| row.0 == "opened")
        .collect();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].2.as_deref(), Some("backup_stale"));
    assert_eq!(opened[0].3, Some(at("2026-12-07T00:00:00Z")));
    assert_eq!(opened[0].4, now);
}

#[tokio::test]
// Scenario: 状態を読めない 1 件は、その種類になったと判定した時刻を数え始めに持つ
async fn ch39_ledger_unreadable_keeps_first_judgement_time() {
    let pool = testdb::pool().await;
    let user = uuid::Uuid::new_v4();
    let first_now = at("2026-12-10T00:00:00Z");
    let first = judge_and_record(&pool, user, first_now, None, unreadable())
        .await
        .unwrap();
    let second = judge_and_record(
        &pool,
        user,
        first_now + chrono::TimeDelta::hours(1),
        None,
        unreadable(),
    )
    .await
    .unwrap();
    assert_eq!(first[0].since, first_now);
    assert_eq!(second[0].since, first_now);
}

#[tokio::test]
// Scenario: 種類が変わると台帳に 1 行残る
async fn ch39_ledger_records_kind_change() {
    let pool = testdb::pool().await;
    let user = uuid::Uuid::new_v4();
    let now = at("2026-12-10T00:00:00Z");
    judge_and_record(
        &pool,
        user,
        now,
        None,
        Judged::Ready(Some(BackupAlert {
            kind: BackupAlertKind::ChosenUnavailable,
            since: Some(now),
            last_success_at: None,
        })),
    )
    .await
    .unwrap();
    let result = judge_and_record(
        &pool,
        user,
        now + chrono::TimeDelta::hours(1),
        None,
        stale("2026-12-10T01:00:00Z"),
    )
    .await
    .unwrap();
    assert_eq!(result[0].kind, "backup_stale");
    assert_eq!(
        rows(&pool, user)
            .await
            .iter()
            .filter(|row| row.0 == "changed")
            .count(),
        1
    );
}

#[tokio::test]
// Scenario: 直ると台帳に直ったことが 1 行残る
async fn ch39_ledger_records_close() {
    let pool = testdb::pool().await;
    let user = uuid::Uuid::new_v4();
    let now = at("2026-12-10T00:00:00Z");
    judge_and_record(&pool, user, now, None, stale("2026-12-07T00:00:00Z"))
        .await
        .unwrap();
    assert!(judge_and_record(
        &pool,
        user,
        now + chrono::TimeDelta::hours(1),
        None,
        Judged::Ready(None)
    )
    .await
    .unwrap()
    .is_empty());
    assert_eq!(
        rows(&pool, user)
            .await
            .iter()
            .filter(|row| row.0 == "closed")
            .count(),
        1
    );
}

#[tokio::test]
// Scenario: 端末に初めて返した異常が台帳に残る
async fn ch39_ledger_records_first_delivery_per_device() {
    let pool = testdb::pool().await;
    let user = uuid::Uuid::new_v4();
    let now = at("2026-12-10T00:00:00Z");
    judge_and_record(&pool, user, now, Some("A"), stale("2026-12-07T00:00:00Z"))
        .await
        .unwrap();
    judge_and_record(
        &pool,
        user,
        now + chrono::TimeDelta::hours(1),
        Some("A"),
        stale("2026-12-07T00:00:00Z"),
    )
    .await
    .unwrap();
    judge_and_record(
        &pool,
        user,
        now + chrono::TimeDelta::hours(2),
        Some("B"),
        stale("2026-12-07T00:00:00Z"),
    )
    .await
    .unwrap();
    let rows = rows(&pool, user).await;
    assert_eq!(rows.iter().filter(|row| row.0 == "delivered").count(), 2);
    assert!(rows.iter().any(|row| row.5.as_deref() == Some("A")));
    assert!(rows.iter().any(|row| row.5.as_deref() == Some("B")));
}

#[tokio::test]
// Scenario: 種類が変わっても届けた行は増えない
async fn ch39_ledger_does_not_redeliver_after_kind_change() {
    let pool = testdb::pool().await;
    let user = uuid::Uuid::new_v4();
    let now = at("2026-12-10T00:00:00Z");
    judge_and_record(
        &pool,
        user,
        now,
        Some("A"),
        Judged::Ready(Some(BackupAlert {
            kind: BackupAlertKind::ChosenUnavailable,
            since: Some(now),
            last_success_at: None,
        })),
    )
    .await
    .unwrap();
    judge_and_record(
        &pool,
        user,
        now + chrono::TimeDelta::hours(1),
        Some("A"),
        stale("2026-12-10T01:00:00Z"),
    )
    .await
    .unwrap();
    assert_eq!(
        rows(&pool, user)
            .await
            .iter()
            .filter(|row| row.0 == "delivered")
            .count(),
        1
    );
}

#[tokio::test]
// Scenario: 端末識別子の無い問い合わせはサーバの異常を届けたことを残さない
async fn ch39_ledger_does_not_record_delivery_without_device() {
    let pool = testdb::pool().await;
    let user = uuid::Uuid::new_v4();
    judge_and_record(
        &pool,
        user,
        at("2026-12-10T00:00:00Z"),
        None,
        stale("2026-12-07T00:00:00Z"),
    )
    .await
    .unwrap();
    assert!(rows(&pool, user)
        .await
        .iter()
        .all(|row| row.0 != "delivered"));
}

#[tokio::test]
// Scenario: サーバの異常の台帳の行は書き換えられない
async fn ch39_ledger_is_append_only() {
    let pool = testdb::pool().await;
    let user = uuid::Uuid::new_v4();
    judge_and_record(
        &pool,
        user,
        at("2026-12-10T00:00:00Z"),
        None,
        stale("2026-12-07T00:00:00Z"),
    )
    .await
    .unwrap();
    // 形の制約（`server_alert_ledger_shape`）に触れない値だけを変える UPDATE で撃ち、拒んだのがトリガ
    // （文言「追記のみ」）であることまで見る（review/code.md R6）。トリガが無くても他の試験の行を壊さないよう、
    // 1 文ずつ取引の中で撃って戻す
    for statement in [
        "UPDATE core.server_alert_ledger SET judged_at = judged_at - interval '1 day' WHERE user_id = $1",
        "DELETE FROM core.server_alert_ledger WHERE user_id = $1",
        "TRUNCATE core.server_alert_ledger",
    ] {
        let mut tx = pool.begin().await.unwrap();
        let mut query = sqlx::query(statement);
        if statement.contains("$1") {
            query = query.bind(user);
        }
        let error = query
            .execute(&mut *tx)
            .await
            .expect_err(statement)
            .as_database_error()
            .map(|e| e.message().to_owned())
            .unwrap_or_default();
        tx.rollback().await.unwrap();
        assert!(
            error.contains("追記のみ"),
            "{statement} はトリガで拒まれる: {error}"
        );
    }
    let kept: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.server_alert_ledger WHERE user_id = $1")
            .bind(user)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(kept, 1);
}

#[tokio::test]
// Scenario: サーバの異常の台帳に記録の値と置き場の場所が載らない
async fn ch39_ledger_has_only_non_sensitive_columns() {
    let pool = testdb::pool().await;
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name FROM information_schema.columns
          WHERE table_schema = 'core' AND table_name = 'server_alert_ledger'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(columns.iter().any(|column| column == "user_id"));
    for forbidden in [
        "record",
        "raw",
        "coordinate",
        "path",
        "place",
        "failure_kind",
    ] {
        assert!(
            !columns.iter().any(|column| column == forbidden),
            "unexpected column {forbidden}"
        );
    }
}

#[tokio::test]
async fn ch39_ledger_pending_does_not_write() {
    let pool = testdb::pool().await;
    let user = uuid::Uuid::new_v4();
    judge_and_record(
        &pool,
        user,
        at("2026-12-10T00:00:00Z"),
        None,
        Judged::Pending,
    )
    .await
    .unwrap();
    assert!(rows(&pool, user).await.is_empty());
}

// Scenario: サーバの異常の台帳は書き出しに入らない
#[tokio::test]
async fn ch39_export_excludes_server_alert_ledger() {
    let w = World::new().await;
    sqlx::query(
        "INSERT INTO core.server_alert_ledger
           (user_id, event, domain, kind, counted_from, judged_at)
         VALUES ($1, 'opened', 'backup', 'backup_stale', $2::timestamptz, $2::timestamptz)",
    )
    .bind(w.user)
    .bind(w.at("00:00"))
    .execute(&w.pool)
    .await
    .unwrap();

    let (_tmp, path) = export_once(&w.pool).await;
    let zip = ZipArchive::new(File::open(path).unwrap()).unwrap();
    let names: BTreeSet<String> = zip
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    assert!(!names.contains("server_alert_ledger.jsonl"));
}
