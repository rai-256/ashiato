// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星の読み出しの台帳の置き場・錠・当て直し・付与を、本物の PostgreSQL で確かめる（ST45 / design D18）。
#![allow(clippy::unwrap_used)]

use crate::testdb;

const REQ: &str = "INSERT INTO core.satellite_read_request
    (user_id, at, satellite_id, credential_id, result, returned, server_version)
  VALUES ($1, now(), $2, $3, 'ok', 1, 'test') RETURNING seq";

async fn put_one(pool: &sqlx::PgPool) -> i64 {
    let seq: i64 = sqlx::query_scalar(REQ)
        .bind(uuid::Uuid::new_v4())
        .bind(uuid::Uuid::new_v4())
        .bind(uuid::Uuid::new_v4())
        .fetch_one(pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO core.satellite_read_record
           (request_seq, user_id, ord, event_id, content_hash, repr_sha256)
         SELECT seq, user_id, 0, gen_random_uuid(), 'h', repeat('a', 64)
           FROM core.satellite_read_request WHERE seq = $1",
    )
    .bind(seq)
    .execute(pool)
    .await
    .unwrap();
    seq
}

/// Scenario: 台帳の行は更新も削除もできない
#[tokio::test]
async fn st45_ledger_rows_cannot_be_rewritten() {
    let owner = testdb::pool().await;
    let app = testdb::app_pool().await;
    let seq = put_one(&owner).await;
    for pool in [&owner, &app] {
        for stmt in [
            "UPDATE core.satellite_read_request SET returned = 9",
            "DELETE FROM core.satellite_read_request",
            "TRUNCATE core.satellite_read_request",
            "UPDATE core.satellite_read_record SET ord = 9",
            "DELETE FROM core.satellite_read_record",
            "TRUNCATE core.satellite_read_record",
        ] {
            let r = sqlx::query(stmt).execute(pool).await;
            assert!(r.is_err(), "{stmt} が通った");
        }
    }
    // 所有者の拒否は錠の名指し、アプリの役割の拒否は権限（TRUNCATE は付与が無い）
    let err = sqlx::query("UPDATE core.satellite_read_request SET returned = 9")
        .execute(&owner)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("衛星の読み出しの台帳"), "{err}");
    let err = sqlx::query("DELETE FROM core.satellite_read_record")
        .execute(&app)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("permission denied"), "{err}");
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.satellite_read_record WHERE request_seq = $1 AND ord = 0",
    )
    .bind(seq)
    .fetch_one(&owner)
    .await
    .unwrap();
    assert_eq!(n, 1, "拒まれたのに行が変わっている");
    let returned: i32 =
        sqlx::query_scalar("SELECT returned FROM core.satellite_read_request WHERE seq = $1")
            .bind(seq)
            .fetch_one(&owner)
            .await
            .unwrap();
    assert_eq!(returned, 1);
}

#[tokio::test]
async fn st45_ledger_app_role_can_append_and_read_only() {
    let app = testdb::app_pool().await;
    let seq = put_one(&app).await;
    let n: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.satellite_read_request WHERE seq = $1")
            .bind(seq)
            .fetch_one(&app)
            .await
            .unwrap();
    assert_eq!(n, 1);
}

async fn shape(pool: &sqlx::PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT x FROM (
           SELECT 'col ' || table_name || '.' || column_name || ' ' || data_type || ' ' || is_nullable AS x
             FROM information_schema.columns
            WHERE table_schema = 'core' AND table_name LIKE 'satellite_read_%'
           UNION ALL
           SELECT 'con ' || conrelid::regclass::text || ' ' || conname || ' ' || pg_get_constraintdef(oid)
             FROM pg_constraint WHERE conrelid::regclass::text LIKE 'core.satellite_read_%'
           UNION ALL
           SELECT 'trg ' || tgrelid::regclass::text || ' ' || tgname
             FROM pg_trigger WHERE NOT tgisinternal AND tgrelid::regclass::text LIKE 'core.satellite_read_%'
         ) s ORDER BY x",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn st45_ledger_migration_applies_twice() {
    // 試験だけの database で当て直す。回の共有 DB でトリガを付け直すと、台帳に書く試験と deadlock する（review/code.md R4）
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    let (name, sql) = crate::MIGRATIONS
        .iter()
        .find(|(n, _)| n.ends_with("_satellite_read_ledger"))
        .unwrap();
    let before = shape(&pool).await;
    assert!(before.len() > 20, "台帳の表が無い: {before:?}");
    for _ in 0..2 {
        sqlx::raw_sql(sql)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    assert_eq!(shape(&pool).await, before);
}
