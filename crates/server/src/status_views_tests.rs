// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 本番の様子だけを見せる集計の view（issue #620。移行 202612271200_status_views）。
//! 役割そのものの権限（記録の表・書き込みが断られる）は、本物の Windows で `tools/release/install-check.sh` が見る。
#![allow(clippy::unwrap_used)]

use crate::testdb;

/// Scenario: 様子を見る view は、件数・日時・種別の欄だけを出す
///
/// 欄を足すと、読むだけの役割に見える物が増える。増やすのは本人に聞く（`docs/running.md`「本番の様子を見る」）。
#[tokio::test]
async fn status_views_expose_only_counts_times_and_kinds() {
    let pool = testdb::pool().await;
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT table_name || '.' || column_name FROM information_schema.columns
          WHERE table_schema = 'status' ORDER BY table_name, ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        columns,
        [
            "archive.parser_version",
            "archive.outcome",
            "archive.archives",
            "archive.last_at",
            "archive_pending.files",
            "archive_pending.archives",
            "archive_scan.last_at",
            "archive_scan.attempts",
            "archive_scan.successes",
            "db_size.mib",
            "heartbeat.source",
            "heartbeat.last_at",
            "heartbeat.not_capturable",
            "outage.source",
            "outage.kind",
            "outage.notices",
            "outage.last_at",
            "source_arrival.source",
            "source_arrival.last_at",
            "source_arrival.events_7d",
            "version_history.seq",
            "version_history.at",
            "version_history.to_version",
            "version_history.outcome",
        ]
    );
}

/// Scenario: 名指しの権限を持たない役割に読めるのは、様子を見る view だけ
#[tokio::test]
async fn status_views_are_the_only_relations_public_can_read() {
    let pool = testdb::pool().await;
    let open: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT n.nspname::text FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
          WHERE c.relkind IN ('r','p','v','m','f')
            AND n.nspname NOT IN ('pg_catalog', 'information_schema', 'pg_toast') AND n.nspname !~ '^pg_temp'
            AND (has_table_privilege('public', c.oid, 'SELECT')
                 OR has_any_column_privilege('public', c.oid, 'SELECT'))",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(open, ["status"]);
    let writable: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
          WHERE n.nspname IN ('core', 'status', 'migration_ledger') AND c.relkind IN ('r','p','v')
            AND has_table_privilege('public', c.oid, 'INSERT, UPDATE, DELETE, TRUNCATE')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(writable, 0);
    let core: bool = sqlx::query_scalar("SELECT has_schema_privilege('public', 'core', 'USAGE')")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!core);
}

/// ソースごとの件数と最後に届いた時刻を出す。
#[tokio::test]
async fn status_source_arrival_counts_the_last_seven_days() {
    let pool = testdb::pool().await;
    let source = testdb::source(&pool, "status-view", 21_600).await;
    let user = uuid::Uuid::nil();
    testdb::put_event(&pool, user, &source, "2026-01-02T03:04:05Z").await;
    testdb::put_event(&pool, user, &source, "2026-01-02T03:05:05Z").await;
    let (count, minutes_only): (i64, bool) = sqlx::query_as(
        "SELECT events_7d, last_at ~ '^\\d{4}-\\d\\d-\\d\\d \\d\\d:\\d\\d$' FROM status.source_arrival WHERE source = $1",
    )
    .bind(&source)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 2);
    assert!(minutes_only);
}
