// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星の読み出しの台帳に足した列（エンドポイント・使った種類・役割）の移行と書き込み（CH38 / design D5（仮））。
#![allow(clippy::unwrap_used)]

use axum::http::StatusCode;
use serde_json::json;

use crate::st45_read_tests::{json_of, World};
use crate::testdb;

const THIS_MIGRATION: &str = "202612081000_satellite_read_ledger_endpoint";

fn this_migration_sql() -> &'static str {
    crate::MIGRATIONS
        .iter()
        .find(|(n, _)| *n == THIS_MIGRATION)
        .unwrap()
        .1
}

// Scenario: 記録を読むエンドポイントの記録の行は returned で残る
#[tokio::test]
async fn ch38_ledger_records_endpoint_rows_are_returned() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T08:00:00+09:00", json!({"lat": 35.0}))
        .await;
    w.event(&source, "2026-11-10T09:00:00+09:00", json!({"lat": 35.1}))
        .await;

    let (status, body) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(json_of(&body)["records"].as_array().unwrap().len(), 2);

    let roles: Vec<String> = sqlx::query_scalar(
        "SELECT r.role FROM core.satellite_read_record r
           JOIN core.satellite_read_request q ON q.seq = r.request_seq
          WHERE q.satellite_id = $1 ORDER BY r.ord",
    )
    .bind(sat.id)
    .fetch_all(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(roles, ["returned", "returned"]);

    let (endpoint, kinds, kind_id): (String, Option<Vec<i16>>, Option<i16>) = sqlx::query_as(
        "SELECT endpoint, kinds, kind_id FROM core.satellite_read_request WHERE satellite_id = $1",
    )
    .bind(sat.id)
    .fetch_one(&w.db.owner)
    .await
    .unwrap();
    assert_eq!(endpoint, "/satellite/v1/records");
    assert_eq!(kinds, Some(vec![kind_id.unwrap()]));
}

// Scenario: エンドポイントの列を持つ前に書いた台帳の行は、記録を読むエンドポイントの行として読める
#[tokio::test]
async fn ch38_ledger_rows_before_the_endpoint_column_read_as_records_endpoint() {
    let (_db, pool) = testdb::scratch_migrated_before(THIS_MIGRATION).await;
    let seq: i64 = sqlx::query_scalar(
        "INSERT INTO core.satellite_read_request
           (user_id, at, satellite_id, credential_id, result, returned, server_version)
         VALUES (gen_random_uuid(), now(), gen_random_uuid(), gen_random_uuid(), 'ok', 2, 'test')
         RETURNING seq",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO core.satellite_read_record
           (request_seq, user_id, ord, event_id, content_hash, repr_sha256)
         SELECT seq, user_id, o, gen_random_uuid(), 'h', repeat('a', 64)
           FROM core.satellite_read_request, generate_series(0, 1) AS o WHERE seq = $1",
    )
    .bind(seq)
    .execute(&pool)
    .await
    .unwrap();
    let before: (String, i32) =
        sqlx::query_as("SELECT result, returned FROM core.satellite_read_request WHERE seq = $1")
            .bind(seq)
            .fetch_one(&pool)
            .await
            .unwrap();

    sqlx::raw_sql(this_migration_sql())
        .execute(&pool)
        .await
        .unwrap();

    let (endpoint, kinds): (String, Option<Vec<i16>>) =
        sqlx::query_as("SELECT endpoint, kinds FROM core.satellite_read_request WHERE seq = $1")
            .bind(seq)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(endpoint, "/satellite/v1/records");
    assert_eq!(kinds, None);
    let roles: Vec<String> = sqlx::query_scalar(
        "SELECT role FROM core.satellite_read_record WHERE request_seq = $1 ORDER BY ord",
    )
    .bind(seq)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(roles, ["returned", "returned"]);
    let after: (String, i32) =
        sqlx::query_as("SELECT result, returned FROM core.satellite_read_request WHERE seq = $1")
            .bind(seq)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(before, after);

    for stmt in [
        "UPDATE core.satellite_read_request SET returned = 9",
        "DELETE FROM core.satellite_read_request",
        "UPDATE core.satellite_read_record SET role = 'used'",
        "DELETE FROM core.satellite_read_record",
    ] {
        assert!(
            sqlx::query(stmt).execute(&pool).await.is_err(),
            "{stmt} が通った"
        );
    }
}

/// 表の列と制約の形（行の値は入れない）。
async fn shape(pool: &sqlx::PgPool) -> (Vec<String>, Vec<String>) {
    let cols = sqlx::query_scalar(
        "SELECT table_name || '.' || column_name || ':' || data_type || ':' || is_nullable
                || ':' || coalesce(column_default, '')
           FROM information_schema.columns
          WHERE table_schema = 'core' AND table_name IN ('satellite_read_request', 'satellite_read_record')
          ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let cons = sqlx::query_scalar(
        "SELECT conrelid::regclass::text || '.' || conname || ':' || pg_get_constraintdef(oid)
           FROM pg_constraint
          WHERE conrelid IN ('core.satellite_read_request'::regclass, 'core.satellite_read_record'::regclass)
          ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    (cols, cons)
}

#[tokio::test]
async fn ch38_ledger_migration_is_idempotent() {
    let (_db, pool) = testdb::scratch_migrated_before(THIS_MIGRATION).await;
    sqlx::raw_sql(this_migration_sql())
        .execute(&pool)
        .await
        .unwrap();
    let once = shape(&pool).await;
    sqlx::raw_sql(this_migration_sql())
        .execute(&pool)
        .await
        .unwrap();
    let twice = shape(&pool).await;
    assert_eq!(once, twice);
    assert!(once
        .0
        .iter()
        .any(|c| c.contains("satellite_read_request.endpoint:")));
    assert!(once
        .1
        .iter()
        .any(|c| c.contains("satellite_read_record_role_check")));
}

/// 拒んだ文の制約の名前。通ったら `None`。
async fn violated(pool: &sqlx::PgPool, sql: &str, sat: uuid::Uuid, value: &str) -> Option<String> {
    match sqlx::query(sql).bind(sat).bind(value).execute(pool).await {
        Ok(_) => None,
        Err(e) => Some(
            e.as_database_error()
                .and_then(|d| d.constraint())
                .unwrap_or("（制約でない誤り）")
                .to_owned(),
        ),
    }
}

// エンドポイントは 3 つの道だけ、役割は returned・used だけを台帳に書ける（追記のみの台帳に誤った値を残さない。review/code.md R2）
#[tokio::test]
async fn ch38_ledger_endpoint_and_role_accept_only_the_known_values() {
    let w = World::new().await;
    let sat = w.satellite().await;
    w.approve(&sat, "location").await;
    let source = w.source("location").await;
    w.event(&source, "2026-11-10T08:00:00+09:00", json!({"lat": 35.0}))
        .await;
    let (status, body) = w.day(&sat, "location").await;
    assert_eq!(status, StatusCode::OK, "{body}");

    // 書いた行を写し、エンドポイントだけを変えて足す
    let copy_request = "INSERT INTO core.satellite_read_request
           (user_id, at, satellite_id, credential_id, kind_id, period_from, period_to,
            after_time, after_id, result, returned, server_version, endpoint, kinds)
         SELECT user_id, at, satellite_id, credential_id, kind_id, period_from, period_to,
                after_time, after_id, result, returned, server_version, $2, kinds
           FROM core.satellite_read_request WHERE satellite_id = $1 ORDER BY seq LIMIT 1";
    for ok in [
        "/satellite/v1/records",
        "/satellite/v1/stay-places",
        "/satellite/v1/place-periods",
    ] {
        assert_eq!(
            violated(&w.db.owner, copy_request, sat.id, ok).await,
            None,
            "{ok}"
        );
    }
    for bad in ["/satellite/v1/other", "", "/satellite/v1/records/"] {
        assert_eq!(
            violated(&w.db.owner, copy_request, sat.id, bad)
                .await
                .as_deref(),
            Some("satellite_read_request_endpoint_check"),
            "{bad}"
        );
    }

    // 記録の行を写し、役割だけを変えて足す（順はそのリクエストの最後の次）
    let copy_record = "INSERT INTO core.satellite_read_record
           (request_seq, user_id, ord, event_id, content_hash, repr_sha256, removed, role)
         SELECT r.request_seq, r.user_id,
                (SELECT max(x.ord) + 1 FROM core.satellite_read_record x
                  WHERE x.request_seq = r.request_seq), r.event_id,
                r.content_hash, r.repr_sha256, r.removed, $2
           FROM core.satellite_read_record r
           JOIN core.satellite_read_request q ON q.seq = r.request_seq
          WHERE q.satellite_id = $1 ORDER BY r.request_seq, r.ord LIMIT 1";
    for ok in ["returned", "used"] {
        assert_eq!(
            violated(&w.db.owner, copy_record, sat.id, ok).await,
            None,
            "{ok}"
        );
    }
    for bad in ["other", "", "USED"] {
        assert_eq!(
            violated(&w.db.owner, copy_record, sat.id, bad)
                .await
                .as_deref(),
            Some("satellite_read_record_role_check"),
            "{bad}"
        );
    }
}
