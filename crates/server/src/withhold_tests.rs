// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 出さない印（ST24）の移行 `withhold_mark` を、本物の PostgreSQL に対して確かめる。
//!
//! 移行の前後を見る試験は**使い捨ての DB**（`stay_tests::fresh_db`）でだけ走らせる
//! （共有の DB に当て直すと、強い錠が並んで走る他のテストと deadlock する。`component_version_tests.rs` と同じ）。
#![allow(clippy::unwrap_used)]

use crate::testdb;
use sqlx::PgPool;
use uuid::Uuid;

fn st24_index() -> usize {
    crate::MIGRATIONS
        .iter()
        .position(|(name, _)| name.ends_with("_withhold_mark"))
        .expect("ST24 の移行が MIGRATIONS に無い")
}

/// ST24 の 1 つ前の版まで当てた使い捨ての DB。
async fn before_st24_db() -> (PgPool, impl std::future::Future<Output = ()>) {
    let (fresh, drop) = crate::stay_tests::fresh_db().await;
    for (label, sql) in &crate::MIGRATIONS[..st24_index()] {
        sqlx::raw_sql(sql)
            .execute(&fresh)
            .await
            .unwrap_or_else(|e| panic!("{label}: {e}"));
    }
    (fresh, drop)
}

async fn apply_st24(pool: &PgPool) {
    sqlx::raw_sql(crate::MIGRATIONS[st24_index()].1)
        .execute(pool)
        .await
        .unwrap();
}

/// 記録 1 件（印の列を持たない形で置く。移行の前後どちらでも通る）。
async fn put_event(pool: &PgPool, source: &str, origin: &str, sensitivity: i16) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time,
            tz_offset_min, tz_id, schema_version, sensitivity, content_hash, raw, payload)
         VALUES ($1, $2, $3, 'test', $4, '2026-10-01T00:00:00Z',
                 540, 'Asia/Tokyo', 1, $5, $6, '{\"v\":1}', '{\"v\":1}'::jsonb)",
    )
    .bind(id)
    .bind(testdb::user())
    .bind(source)
    .bind(origin)
    .bind(sensitivity)
    .bind(id.to_string())
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn mark_of(
    pool: &PgPool,
    id: Uuid,
) -> (Option<chrono::DateTime<chrono::Utc>>, Option<String>) {
    sqlx::query_as("SELECT withheld_at, withheld_by FROM core.event_live WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn sensitivity_of(pool: &PgPool, id: Uuid) -> i16 {
    sqlx::query_scalar("SELECT sensitivity FROM core.event WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

fn error_text(e: sqlx::Error) -> String {
    e.as_database_error()
        .map_or_else(|| e.to_string(), |d| d.message().to_string())
}

// Scenario: 移行の前からある記録は印なしで読まれる
#[tokio::test]
async fn st24_migration_pre_existing_rows_read_without_mark() {
    let (pool, close) = before_st24_db().await;
    let rows = [
        (put_event(&pool, "c02-window", "collected", 1).await, 1_i16),
        (put_event(&pool, "s01-feeling", "authored", 2).await, 2),
        (put_event(&pool, "s01-attribute", "authored", 2).await, 2),
        (put_event(&pool, "s01-place", "authored", 3).await, 3),
    ];
    apply_st24(&pool).await;
    for (id, sensitivity) in rows {
        assert_eq!(mark_of(&pool, id).await, (None, None), "{id}");
        assert_eq!(sensitivity_of(&pool, id).await, sensitivity, "{id}");
    }
    let folded: Vec<Option<chrono::DateTime<chrono::Utc>>> =
        sqlx::query_scalar("SELECT withheld_at FROM core.event_folded")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(!folded.is_empty() && folded.iter().all(Option::is_none));
    close.await;
}

// Scenario: 感度が最も厳しい記録も印なしで読まれる
#[tokio::test]
async fn st24_migration_strictest_sensitivity_has_no_mark() {
    let pool = testdb::pool().await;
    let id = put_event(&pool, "c02-window", "collected", 3).await;
    assert_eq!(mark_of(&pool, id).await, (None, None));
    assert_eq!(sensitivity_of(&pool, id).await, 3);
}

// Scenario: 新しく入る記録の既定の感度は変わらない
#[tokio::test]
async fn st24_migration_new_records_keep_the_default_sensitivity() {
    use crate::feelings_ingest_tests::{app, send, write_day};

    let app = app().await;
    let user = testdb::user();
    let source = testdb::source(&app.pool, "st24-window", 21_600).await;
    // PC のウィンドウの記録（取り込み口を通す）
    let mut window = crate::api_tests::ev(&source, user, "2026-10-01T00:00:00Z", "Asia/Tokyo", "w");
    window["origin"] = "collected".into();
    let window_id: Uuid = window["id"].as_str().unwrap().parse().unwrap();
    let res = send(&app, window).await;
    assert!(res.accepted, "{res:?}");
    // 主観の記録（その日の気分）
    let (feeling_id, res) = write_day(
        &app,
        user,
        "2026-10-01",
        "2026-10-01T21:30:05+09:00",
        crate::feelings_ingest_tests::valence(2),
        None,
    )
    .await;
    assert!(res.accepted, "{res:?}");
    for (id, want) in [
        (window_id, crate::DEFAULT_SENSITIVITY),
        (feeling_id, crate::feelings::DEFAULT_SENSITIVITY),
    ] {
        assert_eq!(i32::from(sensitivity_of(&app.pool, id).await), want, "{id}");
        assert_eq!(mark_of(&app.pool, id).await, (None, None), "{id}");
    }
    assert_eq!(crate::DEFAULT_SENSITIVITY, 1);
    assert_eq!(crate::feelings::DEFAULT_SENSITIVITY, 2);
}

async fn put_ledger_row(pool: &PgPool) -> Uuid {
    let event = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO core.withhold_ledger (event_id, user_id, logical_source, action, mark)
         VALUES ($1, $2, 'c02-window', 'withhold', 'user')",
    )
    .bind(event)
    .bind(testdb::user())
    .execute(pool)
    .await
    .unwrap();
    event
}

// Scenario: 出さない印の台帳の行は書き換えられない
#[tokio::test]
async fn st24_migration_ledger_rows_cannot_be_rewritten() {
    let pool = testdb::pool().await;
    let event = put_ledger_row(&pool).await;
    for stmt in [
        "UPDATE core.withhold_ledger SET action = 'release' WHERE event_id = $1",
        "UPDATE core.withhold_ledger SET at = now() WHERE event_id = $1",
    ] {
        let err = sqlx::query(stmt)
            .bind(event)
            .execute(&pool)
            .await
            .unwrap_err();
        assert!(error_text(err).contains("出さない印の台帳"), "{stmt}");
    }
    let action: String =
        sqlx::query_scalar("SELECT action FROM core.withhold_ledger WHERE event_id = $1")
            .bind(event)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(action, "withhold");
}

// Scenario: 出さない印の台帳の行は消せず、表も切り詰められない
#[tokio::test]
async fn st24_migration_ledger_rows_cannot_be_deleted_or_truncated() {
    let pool = testdb::pool().await;
    let event = put_ledger_row(&pool).await;
    let err = sqlx::query("DELETE FROM core.withhold_ledger WHERE event_id = $1")
        .bind(event)
        .execute(&pool)
        .await
        .unwrap_err();
    assert!(error_text(err).contains("出さない印の台帳"));
    // 切り詰めは強い錠を取る。全体の試験の最中は他の試験の長い読み出しと錠を取り合うので、錠が取れなければ文トリガの確かめで代える
    let (fresh, close) = crate::stay_tests::fresh_db().await;
    for (label, sql) in crate::MIGRATIONS {
        sqlx::raw_sql(sql)
            .execute(&fresh)
            .await
            .unwrap_or_else(|e| panic!("{label}: {e}"));
    }
    put_ledger_row(&fresh).await;
    let err = sqlx::query("TRUNCATE core.withhold_ledger")
        .execute(&fresh)
        .await
        .unwrap_err();
    assert!(error_text(err).contains("出さない印の台帳"));
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM core.withhold_ledger")
        .fetch_one(&fresh)
        .await
        .unwrap();
    assert_eq!(rows, 1, "行は残っている");
    close.await;
    let kept: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core.withhold_ledger WHERE event_id = $1")
            .bind(event)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(kept, 1, "行は残っている");
}

#[tokio::test]
async fn st24_migration_applies_every_version_twice() {
    let (fresh, close) = crate::stay_tests::fresh_db().await;
    for _ in 0..2 {
        for (label, sql) in crate::MIGRATIONS {
            sqlx::raw_sql(sql)
                .execute(&fresh)
                .await
                .unwrap_or_else(|e| panic!("{label}: {e}"));
        }
    }
    close.await;
}

#[tokio::test]
async fn st24_migration_down_restores_the_previous_shape() {
    let (fresh, close) = crate::stay_tests::fresh_db().await;
    for (label, sql) in crate::MIGRATIONS {
        sqlx::raw_sql(sql)
            .execute(&fresh)
            .await
            .unwrap_or_else(|e| panic!("{label}: {e}"));
    }
    let down = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../migrations/202612030900_withhold_mark.down.sql"),
    )
    .unwrap();
    sqlx::raw_sql(&down).execute(&fresh).await.unwrap();
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM information_schema.columns
                  WHERE table_schema = 'core' AND column_name IN ('withheld_at', 'withheld_by'))
              + (SELECT count(*) FROM information_schema.tables
                  WHERE table_schema = 'core' AND table_name IN ('withhold_ledger', 'withhold_span'))
              + (SELECT count(*) FROM information_schema.views
                  WHERE table_schema = 'core' AND table_name IN ('text_extraction_withheld', 'media_original_withheld'))",
    )
    .fetch_one(&fresh)
    .await
    .unwrap();
    assert_eq!(left, 0, "印の列・表・ビューが残っている");
    // 前の形のビューが読め、前の版（契約の版）の列は残っている
    sqlx::query("SELECT contract_version FROM core.event_version_live")
        .fetch_all(&fresh)
        .await
        .unwrap();
    sqlx::query("SELECT external_ids FROM core.event_folded")
        .fetch_all(&fresh)
        .await
        .unwrap();
    // もう一度当てられる
    apply_st24(&fresh).await;
    close.await;
}

/// 本文ごと消した滞在（`202610240500_record_purge.sql` の錠の下）に印の列を書ける（D22（仮））。
#[tokio::test]
async fn st24_migration_mark_is_writable_on_a_purged_stay() {
    let pool = testdb::pool().await;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time,
            tz_offset_min, tz_id, schema_version, content_hash, raw, payload,
            deleted_at, deleted_by)
         VALUES ($1, $2, 's01-stay', 'test', 'derived', '2026-10-01T00:00:00Z',
                 540, 'Asia/Tokyo', 1, $3, '', '{}'::jsonb, now(), 'user:purged')",
    )
    .bind(id)
    .bind(testdb::user())
    .bind(id.to_string())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span' WHERE id = $1",
    )
    .bind(id)
    .execute(&pool)
    .await
    .expect("本文ごと消した滞在へ印の列を書けない（D22 の反転条件）");
    let by: Option<String> = sqlx::query_scalar("SELECT withheld_by FROM core.event WHERE id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(by.as_deref(), Some("user:span"));
}

#[tokio::test]
async fn st24_migration_mark_columns_are_a_pair_with_known_values() {
    let pool = testdb::pool().await;
    let id = put_event(&pool, "c02-window", "collected", 1).await;
    for set in [
        "withheld_at = now()",
        "withheld_by = 'user'",
        "withheld_at = now(), withheld_by = 'other'",
    ] {
        let err = sqlx::query(&format!("UPDATE core.event SET {set} WHERE id = $1"))
            .bind(id)
            .execute(&pool)
            .await
            .unwrap_err();
        assert!(error_text(err).contains("event_withheld_pair"), "{set}");
    }
    sqlx::query("UPDATE core.event SET withheld_at = now(), withheld_by = 'user' WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let (at, by) = mark_of(&pool, id).await;
    assert!(at.is_some());
    assert_eq!(by.as_deref(), Some("user"));
    // 感度は印と無関係に残る
    assert_eq!(sensitivity_of(&pool, id).await, 1);
}

#[tokio::test]
async fn st24_migration_span_only_accepts_release() {
    let pool = testdb::pool().await;
    let span = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO core.withhold_span (id, user_id, stay_id, start_at, end_at)
         VALUES ($1, $2, $3, '2026-10-01T00:00:00Z', '2026-10-01T01:00:00Z')",
    )
    .bind(span)
    .bind(testdb::user())
    .bind(Uuid::new_v4())
    .execute(&pool)
    .await
    .unwrap();
    for stmt in [
        "UPDATE core.withhold_span SET end_at = end_at + interval '1 hour' WHERE id = $1",
        "UPDATE core.withhold_span SET created_at = now() WHERE id = $1",
        "DELETE FROM core.withhold_span WHERE id = $1",
    ] {
        let err = sqlx::query(stmt)
            .bind(span)
            .execute(&pool)
            .await
            .unwrap_err();
        assert!(error_text(err).contains("印の時間帯"), "{stmt}");
    }
    sqlx::query("UPDATE core.withhold_span SET released_at = now() WHERE id = $1")
        .bind(span)
        .execute(&pool)
        .await
        .unwrap();
    for stmt in [
        "UPDATE core.withhold_span SET released_at = now() WHERE id = $1",
        "UPDATE core.withhold_span SET released_at = NULL WHERE id = $1",
    ] {
        let err = sqlx::query(stmt)
            .bind(span)
            .execute(&pool)
            .await
            .unwrap_err();
        assert!(error_text(err).contains("印の時間帯"), "{stmt}");
    }
}

#[tokio::test]
async fn st24_migration_views_read_the_parent_mark() {
    let pool = testdb::pool().await;
    let id = put_event(&pool, "c02-window", "collected", 1).await;
    sqlx::query("UPDATE core.event SET withheld_at = now(), withheld_by = 'user' WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    let live: (Option<String>,) =
        sqlx::query_as("SELECT withheld_by FROM core.event_live WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(live.0.as_deref(), Some("user"));
    let folded: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT withheld_at FROM core.event_folded WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(folded.is_some());
}
