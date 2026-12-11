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
    put_event_for(pool, testdb::user(), source, origin, sensitivity).await
}

async fn put_event_for(
    pool: &PgPool,
    user: Uuid,
    source: &str,
    origin: &str,
    sensitivity: i16,
) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, device_id, origin, event_time,
            tz_offset_min, tz_id, schema_version, sensitivity, content_hash, raw, payload)
         VALUES ($1, $2, $3, 'test', $4, '2026-10-01T00:00:00Z',
                 540, 'Asia/Tokyo', 1, $5, $6, '{\"v\":1}', '{\"v\":1}'::jsonb)",
    )
    .bind(id)
    .bind(user)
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

// ================================================================ Task 6: 履歴・畳んだ形・文字起こし・写真の原本の印

async fn set_mark(pool: &PgPool, id: Uuid) {
    sqlx::query("UPDATE core.event SET withheld_at = now(), withheld_by = 'user' WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
}

type MaybeTime = Option<chrono::DateTime<chrono::Utc>>;

// Scenario: 履歴は親の出さない印に従う
#[tokio::test]
async fn st24_view_history_follows_the_parent_mark() {
    let pool = testdb::pool().await;
    let id = put_event(&pool, "c02-window", "collected", 1).await;
    sqlx::query(&format!(
        "INSERT INTO core.event_version
           (event_id, user_id, logical_source, version_no, event_time, content_hash, raw, payload,
            collector_version, web_version, server_version, contract_version)
         SELECT id, user_id, logical_source, 1, event_time, content_hash, raw, payload,
                collector_version, web_version, server_version, contract_version
           FROM core.event WHERE id = '{id}'"
    ))
    .execute(&pool)
    .await
    .unwrap();
    let read = || async {
        sqlx::query_as::<_, (MaybeTime, Option<String>)>(
            "SELECT withheld_at, withheld_by FROM core.event_version_live WHERE event_id = $1",
        )
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    assert_eq!(read().await, (None, None), "印の前は印なし");
    set_mark(&pool, id).await;
    let (at, by) = read().await;
    assert!(at.is_some(), "親に印が付けば版も印あり");
    assert_eq!(by.as_deref(), Some("user"));
    // 版の行そのものには印の列を持たない（親の値を読むだけ）
    let own: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.columns
          WHERE table_schema = 'core' AND table_name = 'event_version'
            AND column_name LIKE 'withheld%'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(own, 0);
}

// Scenario: 畳んだ行のどれかに印があれば畳んだ形は印あり
#[tokio::test]
async fn st24_view_folded_is_marked_when_any_folded_row_is() {
    let pool = testdb::pool().await;
    let src = "c02-window".to_string();
    let user = Uuid::new_v4();
    let mk = |hash: &'static str| {
        let (pool, src) = (pool.clone(), src.clone());
        async move {
            let id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO core.event
                   (id, user_id, logical_source, device_id, origin, event_time,
                    tz_offset_min, tz_id, schema_version, sensitivity, content_hash, raw, payload,
                    external_id)
                 VALUES ($1, $2, $3, 'test', 'collected', '2026-10-01T00:00:00Z',
                         540, 'Asia/Tokyo', 1, 1, $4, '{\"v\":1}', '{\"v\":1}'::jsonb, $1::text)",
            )
            .bind(id)
            .bind(user)
            .bind(&src)
            .bind(hash)
            .execute(&pool)
            .await
            .unwrap();
            id
        }
    };
    let a = mk("same").await;
    let b = mk("same").await;
    let read = || async {
        sqlx::query_as::<_, (i64, MaybeTime)>(
            "SELECT folded_rows, withheld_at FROM core.event_folded
              WHERE user_id = $1 AND logical_source = $2",
        )
        .bind(user)
        .bind(&src)
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    assert_eq!(read().await, (2, None), "印の前は印なし");
    set_mark(&pool, a).await;
    let (n, at) = read().await;
    assert_eq!(n, 2, "畳んだ行は 1 件のまま");
    assert!(at.is_some(), "片方に印があれば畳んだ形は印あり");
    // 印の付き方も畳んだ形が持つ（1 件の印を滞在の印より先に取る。code.md R13）
    sqlx::query(
        "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span' WHERE id = $1",
    )
    .bind(b)
    .execute(&pool)
    .await
    .unwrap();
    let by: Option<String> = sqlx::query_scalar(
        "SELECT withheld_by FROM core.event_folded WHERE user_id = $1 AND logical_source = $2",
    )
    .bind(user)
    .bind(&src)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(by.as_deref(), Some("user"));
}

// Scenario: 印のある記録の文字起こしは印ありで読まれる
#[tokio::test]
async fn st24_view_text_extraction_reads_the_parent_mark() {
    let pool = testdb::pool().await;
    let id = put_event(&pool, "c01-screenshot", "collected", 1).await;
    let tid = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO core.text_extraction (id,user_id,event_id,engine,engine_version,extracted_at,text)
         SELECT $1, user_id, id, 'ocr', '1.0', now(), 'こんにちは' FROM core.event WHERE id = $2",
    )
    .bind(tid)
    .bind(id)
    .execute(&pool)
    .await
    .unwrap();
    let read = || async {
        sqlx::query_as::<_, (MaybeTime, Option<String>)>(
            "SELECT withheld_at, withheld_by FROM core.text_extraction_withheld WHERE id = $1",
        )
        .bind(tid)
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    assert_eq!(read().await, (None, None), "印の前は印なし");
    set_mark(&pool, id).await;
    let (at, by) = read().await;
    assert!(at.is_some());
    assert_eq!(by.as_deref(), Some("user"));
}

// Scenario: 同じ原本を指す 2 件の一方に印があれば原本は印あり
#[tokio::test]
async fn st24_view_media_original_is_marked_when_either_record_is() {
    let pool = testdb::pool().await;
    let user = Uuid::new_v4();
    let sha = format!("st24sha{}", Uuid::new_v4().simple());
    let mut ids = Vec::new();
    for _ in 0..2 {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, sensitivity, content_hash, raw, payload)
             VALUES ($1, $2, 'c01-image', 'test', 'collected', '2026-10-01T00:00:00Z',
                     540, 'Asia/Tokyo', 1, 1, $1::text, '{}', jsonb_build_object('sha256', $3::text))",
        )
        .bind(id)
        .bind(user)
        .bind(&sha)
        .execute(&pool)
        .await
        .unwrap();
        ids.push(id);
    }
    sqlx::query(
        "INSERT INTO core.media_original (user_id, sha256, logical_source, size_bytes)
         VALUES ($1, $2, 'c01-image', 10)",
    )
    .bind(user)
    .bind(&sha)
    .execute(&pool)
    .await
    .unwrap();
    let read = || async {
        sqlx::query_scalar::<_, MaybeTime>(
            "SELECT withheld_at FROM core.media_original_withheld WHERE user_id = $1 AND sha256 = $2",
        )
        .bind(user)
        .bind(&sha)
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    assert!(read().await.is_none(), "印の前は印なし");
    set_mark(&pool, ids[0]).await;
    assert!(read().await.is_some(), "一方に印があれば原本は印あり");
}

// ================================================================ Task 2: 1 件の印の付け外しの API

mod api {
    use super::{error_text, mark_of, put_event_for};
    use crate::feelings_ingest_tests::{self as fi, write_day};
    use crate::satellite_authn_tests::{body_string, login, random_password};
    use crate::withhold;
    use crate::{router, testdb, App};
    use axum::body::Body;
    use axum::http::{header, Method, Request, StatusCode};
    use serde_json::{json, Value};
    use tower::ServiceExt as _;
    use uuid::Uuid;

    pub(super) struct Ctx {
        pub pool: sqlx::PgPool,
        pub app: App,
        pub cookie: String,
        pub user: Uuid,
    }

    impl Ctx {
        pub async fn new() -> Self {
            let pool = testdb::pool().await;
            let password = random_password();
            let app = App::for_test(pool.clone(), fi::TOKEN).with_web_login(&password, 0);
            let cookie = login(&app, &password).await;
            Self {
                pool,
                app,
                cookie,
                user: testdb::user(),
            }
        }

        async fn send(
            &self,
            uri: &str,
            cookie: bool,
            bearer: bool,
            body: Value,
        ) -> (StatusCode, String) {
            let mut b = Request::builder()
                .method(Method::POST)
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/json");
            if cookie {
                b = b.header(
                    header::COOKIE,
                    format!("{}={}", crate::web_session::COOKIE_NAME, self.cookie),
                );
            }
            if bearer {
                b = b.header(header::AUTHORIZATION, format!("Bearer {}", fi::TOKEN));
            }
            let res = router(self.app.clone())
                .oneshot(b.body(Body::from(body.to_string())).unwrap())
                .await
                .unwrap();
            (res.status(), body_string(res).await)
        }

        /// 画面のログイン付きで印を付ける。
        pub async fn withhold(&self, id: Uuid) -> (StatusCode, String) {
            self.send("/records/withhold", true, false, json!({ "id": id }))
                .await
        }

        pub async fn withhold_as(&self, id: Uuid, user: Uuid) -> (StatusCode, String) {
            self.send(
                "/records/withhold",
                true,
                false,
                json!({ "id": id, "user_id": user }),
            )
            .await
        }

        /// 確認済みの指定を添えて外す。
        pub async fn release(&self, id: Uuid) -> (StatusCode, String) {
            self.send(
                "/records/withhold/release",
                true,
                false,
                json!({ "id": id, "confirmed": true }),
            )
            .await
        }

        pub async fn put(&self, source: &str, origin: &str) -> Uuid {
            put_event_for(&self.pool, self.user, source, origin, 1).await
        }

        pub async fn ledger(&self, id: Uuid) -> Vec<(String, String)> {
            sqlx::query_as(
                "SELECT action, mark FROM core.withhold_ledger WHERE event_id = $1 ORDER BY seq",
            )
            .bind(id)
            .fetch_all(&self.pool)
            .await
            .unwrap()
        }
    }

    pub(super) fn count(body: &str, key: &str) -> i64 {
        serde_json::from_str::<Value>(body).unwrap()[key]
            .as_i64()
            .unwrap()
    }

    // Scenario: 1 件に印を付けると印と時刻が残る
    #[tokio::test]
    async fn st24_api_withhold_keeps_mark_and_time() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        let (status, body) = c.withhold(id).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(count(&body, "withheld"), 1);
        let (at, by) = mark_of(&c.pool, id).await;
        assert!(at.is_some());
        assert_eq!(by.as_deref(), Some("user"));
    }

    // Scenario: 主観の記録にも印を付けられる
    #[tokio::test]
    async fn st24_api_withhold_feeling() {
        let c = Ctx::new().await;
        let (id, r) = write_day(
            &c.app,
            c.user,
            "2026-10-07",
            "2026-10-07T21:30:05+09:00",
            fi::valence(1),
            Some("ひとこと"),
        )
        .await;
        assert!(r.accepted, "{r:?}");
        let before: Value = sqlx::query_scalar("SELECT payload FROM core.event WHERE id = $1")
            .bind(id)
            .fetch_one(&c.pool)
            .await
            .unwrap();
        let (status, body) = c.withhold(id).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(count(&body, "withheld"), 1);
        assert!(mark_of(&c.pool, id).await.0.is_some());
        let after: Value = sqlx::query_scalar("SELECT payload FROM core.event WHERE id = $1")
            .bind(id)
            .fetch_one(&c.pool)
            .await
            .unwrap();
        assert_eq!(before, after);
    }

    // Scenario: 個人属性の主張と場所の記録にも印を付けられる
    #[tokio::test]
    async fn st24_api_withhold_claim_and_place() {
        let c = Ctx::new().await;
        for source in ["s01-attribute", "s01-place"] {
            let id = c.put(source, "authored").await;
            let (status, body) = c.withhold(id).await;
            assert_eq!(status, StatusCode::OK, "{source}: {body}");
            assert_eq!(count(&body, "withheld"), 1, "{source}");
            assert!(mark_of(&c.pool, id).await.0.is_some(), "{source}");
        }
    }

    // Scenario: 二度目の印で付けた時刻は動かない
    #[tokio::test]
    async fn st24_api_second_withhold_keeps_the_time() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        c.withhold(id).await;
        let first = mark_of(&c.pool, id).await;
        let (status, body) = c.withhold(id).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(count(&body, "withheld"), 0);
        assert_eq!(mark_of(&c.pool, id).await, first);
        assert_eq!(c.ledger(id).await.len(), 1);
    }

    // Scenario: 消した記録にも印を付けられ、戻しても印が残る
    #[tokio::test]
    async fn st24_api_withhold_a_deleted_record_keeps_the_mark_after_restore() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = 'user' WHERE id = $1")
            .bind(id)
            .execute(&c.pool)
            .await
            .unwrap();
        let (status, body) = c.withhold(id).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(count(&body, "withheld"), 1);
        sqlx::query("UPDATE core.event SET deleted_at = NULL, deleted_by = NULL WHERE id = $1")
            .bind(id)
            .execute(&c.pool)
            .await
            .unwrap();
        assert!(mark_of(&c.pool, id).await.0.is_some());
    }

    // Scenario: 知らない識別子には印を付けられない
    #[tokio::test]
    async fn st24_api_unknown_id_is_not_found() {
        let c = Ctx::new().await;
        let (status, _) = c.withhold(Uuid::new_v4()).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    // Scenario: 本文ごと消した記録には印を付けられない
    #[tokio::test]
    async fn st24_api_purged_record_is_not_found() {
        let c = Ctx::new().await;
        let id = c.put("s01-stay", "derived").await;
        // 本文の消去は、同じまとまりに消去の台帳の行があるときだけ通る（ST23 の錠）
        let mut tx = c.pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO core.erasure_ledger (event_id, user_id, logical_source, scope, erased_by)
             VALUES ($1, $2, 's01-stay', 'event', 'user')",
        )
        .bind(id)
        .bind(c.user)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "UPDATE core.event SET raw = '', payload = '{}'::jsonb,
                    deleted_at = now(), deleted_by = 'user:purged' WHERE id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
        tx.commit().await.unwrap();
        let (status, _) = c.withhold(id).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let at: Option<chrono::DateTime<chrono::Utc>> =
            sqlx::query_scalar("SELECT withheld_at FROM core.event WHERE id = $1")
                .bind(id)
                .fetch_one(&c.pool)
                .await
                .unwrap();
        assert_eq!(at, None);
    }

    // Scenario: 他の利用者の記録には印を付けられない
    #[tokio::test]
    async fn st24_api_other_users_record_is_not_found() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        let (status, _) = c.withhold_as(id, testdb::user()).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(mark_of(&c.pool, id).await.0, None);
    }

    // Scenario: ログインの無い印の求めは断られる
    #[tokio::test]
    async fn st24_api_withhold_without_login_is_unauthorized() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        let (status, _) = c
            .send("/records/withhold", false, false, json!({ "id": id }))
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(mark_of(&c.pool, id).await.0, None);
    }

    // Scenario: API の合言葉では印を付けられない
    #[tokio::test]
    async fn st24_api_withhold_with_api_token_is_forbidden() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        let (status, _) = c
            .send("/records/withhold", false, true, json!({ "id": id }))
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(mark_of(&c.pool, id).await.0, None);
    }

    // Scenario: 確認済みの指定を添えると印が外れる
    #[tokio::test]
    async fn st24_api_release_with_confirmation_removes_the_mark() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        c.withhold(id).await;
        let (status, body) = c.release(id).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(count(&body, "released"), 1);
        assert_eq!(mark_of(&c.pool, id).await, (None, None));
    }

    // Scenario: 確認済みの指定の無い外す求めは断られる
    #[tokio::test]
    async fn st24_api_release_without_confirmation_is_refused() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        c.withhold(id).await;
        for body in [json!({ "id": id }), json!({ "id": id, "confirmed": false })] {
            let (status, text) = c.send("/records/withhold/release", true, false, body).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
            assert_eq!(text, "confirm_required");
        }
        assert!(mark_of(&c.pool, id).await.0.is_some());
        assert_eq!(c.ledger(id).await.len(), 1);
    }

    // Scenario: 印の無い記録を外しても何も変わらない
    #[tokio::test]
    async fn st24_api_release_of_an_unmarked_record_changes_nothing() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        let (status, body) = c.release(id).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(count(&body, "released"), 0);
        assert!(c.ledger(id).await.is_empty());
    }

    // Scenario: ログインの無い外す求めは断られる
    #[tokio::test]
    async fn st24_api_release_without_login_is_unauthorized() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        c.withhold(id).await;
        let (status, _) = c
            .send(
                "/records/withhold/release",
                false,
                false,
                json!({ "id": id, "confirmed": true }),
            )
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert!(mark_of(&c.pool, id).await.0.is_some());
    }

    // Scenario: API の合言葉では印を外せない
    #[tokio::test]
    async fn st24_api_release_with_api_token_is_forbidden() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        c.withhold(id).await;
        let (status, _) = c
            .send(
                "/records/withhold/release",
                false,
                true,
                json!({ "id": id, "confirmed": true }),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert!(mark_of(&c.pool, id).await.0.is_some());
    }

    // Scenario: 他の利用者の記録の印は外せない
    #[tokio::test]
    async fn st24_api_release_of_other_users_record_is_not_found() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        c.withhold(id).await;
        let (status, _) = c
            .send(
                "/records/withhold/release",
                true,
                false,
                json!({ "id": id, "user_id": testdb::user(), "confirmed": true }),
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(mark_of(&c.pool, id).await.0.is_some());
    }

    // Scenario: 付けると外すが台帳に残る
    #[tokio::test]
    async fn st24_api_ledger_keeps_withhold_then_release() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        c.withhold(id).await;
        c.release(id).await;
        assert_eq!(
            c.ledger(id).await,
            vec![
                ("withhold".to_owned(), "user".to_owned()),
                ("release".to_owned(), "user".to_owned())
            ]
        );
    }

    // Scenario: 台帳に書けないと印も付かない
    #[tokio::test]
    async fn st24_api_ledger_failure_leaves_no_mark() {
        let c = Ctx::new().await;
        let id = c.put("c02-window", "collected").await;
        let err = withhold::withhold_with_action(&c.pool, id, None, "not-an-action")
            .await
            .expect_err("台帳の CHECK に反する操作名で通ってはいけない");
        match err {
            withhold::WithholdError::Database(e) => {
                assert!(error_text(e).contains("withhold_ledger"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(mark_of(&c.pool, id).await, (None, None));
        assert!(c.ledger(id).await.is_empty());
    }
}

// ================================================================ Task 2: 気分の印は紐づけ先ごと

mod feeling {
    use super::api::{count, Ctx};
    use super::mark_of;
    use crate::feelings_ingest_tests::{self as fi, write_day};

    const BEFORE: &str = "2026-10-07T21:30:05+09:00";
    const AFTER: &str = "2026-10-09T08:00:00+09:00";

    async fn day(c: &Ctx, date: &str, written_at: &str) -> uuid::Uuid {
        let (id, r) = write_day(&c.app, c.user, date, written_at, fi::valence(1), None).await;
        assert!(r.accepted, "{r:?}");
        id
    }

    // Scenario: その日の気分に印を付けると前と後と書き直した答えの全部が印を持つ
    #[tokio::test]
    async fn st24_feeling_withhold_marks_every_record_of_the_day() {
        let c = Ctx::new().await;
        let a = day(&c, "2026-10-07", BEFORE).await;
        let b = day(&c, "2026-10-07", "2026-10-07T22:10:00+09:00").await;
        let last = day(&c, "2026-10-07", AFTER).await;
        let other = day(&c, "2026-10-06", "2026-10-06T21:00:00+09:00").await;
        let (status, body) = c.withhold(last).await;
        assert_eq!(status, axum::http::StatusCode::OK, "{body}");
        assert_eq!(count(&body, "withheld"), 1);
        for id in [a, b, last] {
            assert_eq!(
                mark_of(&c.pool, id).await.1.as_deref(),
                Some("user"),
                "{id}"
            );
            assert_eq!(c.ledger(id).await.len(), 1, "{id}");
        }
        assert_eq!(mark_of(&c.pool, other).await, (None, None));
    }

    // Scenario: 印のある日に後から書いた気分も印を持つ
    #[tokio::test]
    async fn st24_feeling_later_write_on_a_withheld_day_is_marked() {
        let c = Ctx::new().await;
        let first = day(&c, "2026-10-07", BEFORE).await;
        c.withhold(first).await;
        let later = day(&c, "2026-10-07", "2026-10-07T23:00:00+09:00").await;
        assert_eq!(mark_of(&c.pool, later).await.1.as_deref(), Some("user"));
        assert_eq!(
            c.ledger(later).await,
            vec![("withhold".into(), "user".into())]
        );
    }

    // Scenario: 気分の印を外すとその日の気分の全部の印が外れる
    #[tokio::test]
    async fn st24_feeling_release_clears_every_record_of_the_day() {
        let c = Ctx::new().await;
        let a = day(&c, "2026-10-07", BEFORE).await;
        let b = day(&c, "2026-10-07", AFTER).await;
        let other = day(&c, "2026-10-06", "2026-10-06T21:00:00+09:00").await;
        c.withhold(b).await;
        c.withhold(other).await;
        let other_mark = mark_of(&c.pool, other).await;
        let (status, body) = c.release(a).await;
        assert_eq!(status, axum::http::StatusCode::OK, "{body}");
        assert_eq!(count(&body, "released"), 1);
        for id in [a, b] {
            assert_eq!(mark_of(&c.pool, id).await, (None, None), "{id}");
        }
        assert_eq!(mark_of(&c.pool, other).await, other_mark);
    }

    // Scenario: 吸収された滞在の気分も、吸収先の滞在の気分と一緒に印を持ち、一緒に外れる
    // 画面は吸収された滞在 A の気分を吸収先 B の行に出す。B の行の新しい 1 件に付けると、A に書いた気分にも付き、
    // 後から B に書いた気分も継ぎ、外すと全部が外れる（design D37（仮）・code.md R21）
    #[tokio::test]
    async fn st24_feeling_absorbed_stay_feelings_share_the_mark_with_the_target() {
        use crate::feelings_read_tests::{
            absorb, put_stay_row, read_day, write_stay_feeling, A, B,
        };
        let c = Ctx::new().await;
        let (a, b) = (
            put_stay_row(&c.app, c.user, A).await,
            put_stay_row(&c.app, c.user, B).await,
        );
        let on_a = write_stay_feeling(&c.app, c.user, a, A, "2026-10-07T12:00:00+09:00", 1).await;
        absorb(&c.app, c.user, a, b).await;
        let on_b = write_stay_feeling(&c.app, c.user, b, B, "2026-10-07T15:10:00+09:00", -1).await;
        // 別の滞在の気分は巻き込まない
        let other = put_stay_row(
            &c.app,
            c.user,
            ("2026-10-07T17:00:00+09:00", "2026-10-07T18:00:00+09:00"),
        )
        .await;
        let on_other = write_stay_feeling(
            &c.app,
            c.user,
            other,
            ("2026-10-07T17:00:00+09:00", "2026-10-07T18:00:00+09:00"),
            "2026-10-07T18:10:00+09:00",
            0,
        )
        .await;
        // 前提: 2 件は B の行に出る（画面の 1 つの欄）
        let day = read_day(&c.app, c.user, "2026-10-07").await;
        let row_b = day["stays"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["stay"] == b.to_string())
            .expect("B の行");
        assert_eq!(row_b["records"].as_array().unwrap().len(), 2);

        let (status, body) = c.withhold(on_b).await;
        assert_eq!(status, axum::http::StatusCode::OK, "{body}");
        assert_eq!(count(&body, "withheld"), 1);
        assert_eq!(
            mark_of(&c.pool, on_a).await.1.as_deref(),
            Some("user"),
            "A に書いた気分"
        );
        assert_eq!(
            c.ledger(on_a).await,
            vec![("withhold".into(), "user".into())]
        );
        assert_eq!(mark_of(&c.pool, on_other).await, (None, None), "別の滞在");

        // 後から吸収先に書いた気分も継ぐ（A の気分を書き直しても同じ）
        let later = write_stay_feeling(&c.app, c.user, b, B, "2026-10-07T16:00:00+09:00", 0).await;
        assert_eq!(
            mark_of(&c.pool, later).await.1.as_deref(),
            Some("user"),
            "後から B に書いた気分"
        );
        let later_a =
            write_stay_feeling(&c.app, c.user, a, A, "2026-10-07T16:30:00+09:00", -1).await;
        assert_eq!(
            mark_of(&c.pool, later_a).await.1.as_deref(),
            Some("user"),
            "後から A に書いた気分"
        );

        // A に書いた 1 件から外しても、欄の全部が外れる
        let (status, body) = c.release(on_a).await;
        assert_eq!(status, axum::http::StatusCode::OK, "{body}");
        assert_eq!(count(&body, "released"), 1);
        for id in [on_a, on_b, later, later_a] {
            assert_eq!(mark_of(&c.pool, id).await, (None, None), "{id}");
        }
    }

    // 同じ紐づけ先の気分 2 件への付け外しが同時に来ても、錠の順が揃っていて deadlock しない（利用者の錠 → 行ロック）。
    #[tokio::test]
    async fn st24_feeling_concurrent_marks_on_one_target_do_not_deadlock() {
        let c = Ctx::new().await;
        let a = day(&c, "2026-10-07", BEFORE).await;
        let b = day(&c, "2026-10-07", AFTER).await;
        for _ in 0..8 {
            let (r1, r2, r3, r4) = tokio::join!(
                crate::withhold::withhold(&c.pool, a, None),
                crate::withhold::withhold(&c.pool, b, None),
                crate::withhold::release(&c.pool, b, None),
                crate::withhold::release(&c.pool, a, None),
            );
            for r in [r1, r2, r3, r4] {
                r.expect("deadlock せず終わる");
            }
        }
    }
}

// ================================================================ Task 3: 滞在の印はその時間の位置へ広がる

mod stay {
    use crate::deletion_tests::{put_event, put_stay, t};
    use crate::{deletion, testdb, withhold};
    use sqlx::PgPool;
    use std::collections::BTreeSet;
    use uuid::Uuid;

    const DAY: &str = "2026-10-01";

    fn at(hm: &str) -> String {
        format!("{DAY}T{hm}:00+09:00")
    }

    async fn stay_of(pool: &PgPool, user: Uuid) -> Uuid {
        put_stay(pool, user, &at("10:00"), &at("11:00")).await
    }

    /// 書庫の 1 行（区間の位置・位置の欄を持つ項目・持たない項目）。
    async fn put_raw(pool: &PgPool, user: Uuid, source: &str, time: &str, raw: &str) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, content_hash, raw, payload)
             VALUES ($1,$2,$3,'test','collected',$4,540,'Asia/Tokyo',1,$5,$6,$7::jsonb)",
        )
        .bind(id)
        .bind(user)
        .bind(source)
        .bind(t(time))
        .bind(id.to_string())
        .bind(raw)
        .bind(raw)
        .execute(pool)
        .await
        .unwrap();
        id
    }

    async fn mark(pool: &PgPool, id: Uuid) -> Option<String> {
        super::mark_of(pool, id).await.1
    }

    async fn ledger(pool: &PgPool, id: Uuid) -> Vec<(String, String)> {
        sqlx::query_as(
            "SELECT action, mark FROM core.withhold_ledger WHERE event_id = $1 ORDER BY seq",
        )
        .bind(id)
        .fetch_all(pool)
        .await
        .unwrap()
    }

    async fn marked_ids(pool: &PgPool, user: Uuid) -> BTreeSet<Uuid> {
        sqlx::query_scalar(
            "SELECT id FROM core.event WHERE user_id = $1 AND withheld_at IS NOT NULL",
        )
        .bind(user)
        .fetch_all(pool)
        .await
        .unwrap()
        .into_iter()
        .collect()
    }

    // Scenario: 滞在に印を付けるとその時間の位置も印を持つ
    #[tokio::test]
    async fn st24_stay_withhold_marks_the_locations_of_that_time() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = stay_of(&pool, user).await;
        let a = put_event(&pool, user, "c01-location", t(&at("10:00"))).await;
        let b = put_event(&pool, user, "c01-location", t(&at("10:59"))).await;
        let n = withhold::withhold(&pool, stay, None).await.unwrap();
        assert_eq!(n, 1);
        assert_eq!(mark(&pool, stay).await.as_deref(), Some("user"));
        for id in [a, b] {
            assert_eq!(mark(&pool, id).await.as_deref(), Some("user:span"));
            assert_eq!(
                ledger(&pool, id).await,
                vec![("withhold".into(), "user:span".into())]
            );
        }
        let spans: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM core.withhold_span WHERE stay_id = $1 AND released_at IS NULL",
        )
        .bind(stay)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(spans, 1);
    }

    // Scenario: 滞在の印は書庫の位置と位置の欄を持つ書庫の項目にも付く
    #[tokio::test]
    async fn st24_stay_withhold_reaches_archive_locations_and_located_items() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = stay_of(&pool, user).await;
        let visit = put_raw(
            &pool,
            user,
            "c03-timeline-visit",
            &at("10:20"),
            &format!(r#"{{"end_time":"{}"}}"#, t(&at("10:40")).to_rfc3339()),
        )
        .await;
        let located = put_raw(
            &pool,
            user,
            "c03-youtube-watch",
            &at("10:30"),
            r#"{"locationInfos":[{"name":"x"}]}"#,
        )
        .await;
        let plain = put_raw(&pool, user, "c03-youtube-watch", &at("10:31"), "{}").await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        assert_eq!(mark(&pool, visit).await.as_deref(), Some("user:span"));
        assert_eq!(mark(&pool, located).await.as_deref(), Some("user:span"));
        assert_eq!(mark(&pool, plain).await, None);
    }

    // Scenario: 滞在の印の範囲は滞在を消す範囲と同じ
    #[tokio::test]
    async fn st24_stay_withhold_scope_equals_the_erase_scope() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = stay_of(&pool, user).await;
        put_event(&pool, user, "c01-location", t(&at("10:10"))).await;
        put_event(&pool, user, "c01-location", t(&at("09:59"))).await;
        put_event(&pool, user, "c02-window", t(&at("10:15"))).await;
        put_raw(
            &pool,
            user,
            "c03-timeline-visit",
            &at("10:20"),
            &format!(r#"{{"end_time":"{}"}}"#, t(&at("10:40")).to_rfc3339()),
        )
        .await;
        put_raw(
            &pool,
            user,
            "c03-youtube-watch",
            &at("10:30"),
            r#"{"locationInfos":[1]}"#,
        )
        .await;
        put_raw(&pool, user, "c03-youtube-watch", &at("10:31"), "{}").await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        let mut marked = marked_ids(&pool, user).await;
        marked.remove(&stay);
        assert_eq!(withhold::release(&pool, stay, None).await.unwrap(), 1);
        assert!(marked_ids(&pool, user).await.is_empty());
        deletion::erase(&pool, stay, None).await.unwrap();
        let erased: BTreeSet<Uuid> = sqlx::query_scalar(
            "SELECT id FROM core.event WHERE user_id = $1 AND deleted_by = 'user:cascade'",
        )
        .bind(user)
        .fetch_all(&pool)
        .await
        .unwrap()
        .into_iter()
        .collect();
        assert_eq!(marked.len(), 3);
        assert_eq!(marked, erased);
    }

    // Scenario: 滞在の時間の外の位置には滞在の印が付かない
    #[tokio::test]
    async fn st24_stay_withhold_leaves_locations_outside_the_time() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = stay_of(&pool, user).await;
        let before = put_event(&pool, user, "c01-location", t(&at("09:59"))).await;
        let after = put_event(&pool, user, "c01-location", t(&at("11:01"))).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        assert_eq!(mark(&pool, before).await, None);
        assert_eq!(mark(&pool, after).await, None);
    }

    // Scenario: 同じ時間の PC のウィンドウの記録には滞在の印が付かない
    #[tokio::test]
    async fn st24_stay_withhold_leaves_pc_windows_of_the_same_time() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = stay_of(&pool, user).await;
        let window = put_event(&pool, user, "c02-window", t(&at("10:30"))).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        assert_eq!(mark(&pool, window).await, None);
    }

    // Scenario: 滞在の印を外すとその時間の位置の印も外れる
    #[tokio::test]
    async fn st24_stay_release_clears_the_locations_too() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = stay_of(&pool, user).await;
        let loc = put_event(&pool, user, "c01-location", t(&at("10:30"))).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        let n = withhold::release(&pool, stay, None).await.unwrap();
        assert_eq!(n, 1);
        assert_eq!(mark(&pool, stay).await, None);
        assert_eq!(mark(&pool, loc).await, None);
        assert_eq!(
            ledger(&pool, loc).await,
            vec![
                ("withhold".into(), "user:span".into()),
                ("release".into(), "user:span".into())
            ]
        );
        let released: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM core.withhold_span WHERE stay_id = $1 AND released_at IS NOT NULL",
        )
        .bind(stay)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(released, 1);
    }

    // Scenario: 1 件で付けた位置の印は滞在の印を外しても残る
    #[tokio::test]
    async fn st24_stay_release_keeps_the_mark_set_on_one_location() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = stay_of(&pool, user).await;
        let own = put_event(&pool, user, "c01-location", t(&at("10:30"))).await;
        let other = put_event(&pool, user, "c01-location", t(&at("10:31"))).await;
        withhold::withhold(&pool, own, None).await.unwrap();
        withhold::withhold(&pool, stay, None).await.unwrap();
        withhold::release(&pool, stay, None).await.unwrap();
        assert_eq!(mark(&pool, own).await.as_deref(), Some("user"));
        assert_eq!(mark(&pool, other).await, None);
    }

    // 重なる時間帯の一方を外しても、ほかの有効な時間帯に入る位置の印は残る（D18（仮））。
    #[tokio::test]
    async fn st24_stay_release_keeps_locations_inside_another_active_span() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let first = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        let second = put_stay(&pool, user, &at("10:30"), &at("11:30")).await;
        let shared = put_event(&pool, user, "c01-location", t(&at("10:45"))).await;
        let only_first = put_event(&pool, user, "c01-location", t(&at("10:10"))).await;
        withhold::withhold(&pool, first, None).await.unwrap();
        withhold::withhold(&pool, second, None).await.unwrap();
        // first は second の時間帯に重なって印を保つ（件数 0）。印を持つ滞在の時間の位置は、付ける側と同じ判定で残る
        // （同じ時刻に後から届いた位置や次の作り直しでも印が付く。code.md R41）
        assert_eq!(withhold::release(&pool, first, None).await.unwrap(), 0);
        assert_eq!(mark(&pool, first).await.as_deref(), Some("user:span"));
        assert_eq!(mark(&pool, shared).await.as_deref(), Some("user:span"));
        assert_eq!(mark(&pool, only_first).await.as_deref(), Some("user:span"));
        // second を外すと、印を持ち続ける first の時間に入る shared は残り、second だけの位置は外れる
        let only_second = put_event(&pool, user, "c01-location", t(&at("11:20"))).await;
        sqlx::query(
            "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span' WHERE id = $1",
        )
        .bind(only_second)
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(withhold::release(&pool, second, None).await.unwrap(), 1);
        assert_eq!(mark(&pool, shared).await.as_deref(), Some("user:span"));
        assert_eq!(mark(&pool, only_second).await, None);
        // first を外すと、残っていた位置も外れる
        assert_eq!(withhold::release(&pool, first, None).await.unwrap(), 1);
        assert_eq!(mark(&pool, shared).await, None);
        assert_eq!(mark(&pool, only_first).await, None);
    }
}

// ================================================================ Task 4: 作り直し・後から届いた記録・書庫・重なる時間帯・時間帯の中の 1 件

mod span {
    use crate::deletion_tests::{put_event, put_stay, t};
    use crate::purge_late_tests::{location, send_one};
    use crate::stay::fixture::offset;
    use crate::withhold::WithholdError;
    use crate::{deletion, stay_store, testdb, withhold, App};
    use chrono::Duration;
    use sqlx::PgPool;
    use uuid::Uuid;

    const DAY: &str = "2026-10-01";
    const TOKEN: &str = "test-token-0123456789abcdef";

    fn at(hm: &str) -> String {
        format!("{DAY}T{hm}:00+09:00")
    }

    /// 取り込みの後の作り直しを走らせない app（この試験の外の振る舞い）。
    async fn quiet() -> App {
        crate::purge_late_tests::app().await
    }

    /// `start` から 1 分ごとに `minutes + 1` 件、同じ場所の位置を置く（取り込み口を通さない）。
    async fn dwell(pool: &PgPool, user: Uuid, start: &str, minutes: i64) {
        let t0 = t(&at(start));
        let (lat, lon) = offset(0.0, 0.0);
        let raw = format!(r#"{{"lat":{lat},"lon":{lon},"acc_m":10}}"#);
        let times: Vec<_> = (0..=minutes).map(|i| t0 + Duration::minutes(i)).collect();
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, content_hash, raw, payload)
             SELECT gen_random_uuid(), $1, 'c01-location', 'test', 'collected', t,
                    540, 'Asia/Tokyo', 1, gen_random_uuid()::text, $2, $2::jsonb
               FROM unnest($3::timestamptz[]) AS u(t)",
        )
        .bind(user)
        .bind(raw)
        .bind(&times)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn gap(pool: &PgPool, user: Uuid, minutes: i32) {
        stay_store::set_criteria(pool, user, None, None, Some(minutes))
            .await
            .unwrap();
    }

    async fn rebuild(pool: &PgPool, user: Uuid) {
        stay_store::rebuild_day(pool, user, testdb::date(DAY))
            .await
            .unwrap();
    }

    /// 読み出しに出ている滞在の (識別子, 始まり, 終わり)。
    async fn live(
        pool: &PgPool,
        user: Uuid,
    ) -> Vec<(
        Uuid,
        chrono::DateTime<chrono::Utc>,
        chrono::DateTime<chrono::Utc>,
    )> {
        let rows: Vec<(Uuid, chrono::DateTime<chrono::Utc>, serde_json::Value)> = sqlx::query_as(
            "SELECT id, event_time, payload FROM core.event_live
              WHERE user_id = $1 AND logical_source = 's01-stay' AND origin = 'derived'
              ORDER BY event_time, id",
        )
        .bind(user)
        .fetch_all(pool)
        .await
        .unwrap();
        rows.into_iter()
            .map(|(id, time, payload)| {
                let (s, e) = stay_store::span_of(time, &payload);
                (id, s, e)
            })
            .collect()
    }

    async fn mark(pool: &PgPool, id: Uuid) -> Option<String> {
        sqlx::query_scalar("SELECT withheld_by FROM core.event WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn location_at(pool: &PgPool, user: Uuid, hm: &str) -> Uuid {
        sqlx::query_scalar(
            "SELECT id FROM core.event
              WHERE user_id = $1 AND logical_source = 'c01-location' AND event_time = $2",
        )
        .bind(user)
        .bind(t(&at(hm)))
        .fetch_one(pool)
        .await
        .unwrap()
    }

    async fn ledger(pool: &PgPool, id: Uuid) -> Vec<(String, String)> {
        sqlx::query_as(
            "SELECT action, mark FROM core.withhold_ledger WHERE event_id = $1 ORDER BY seq",
        )
        .bind(id)
        .fetch_all(pool)
        .await
        .unwrap()
    }

    async fn active_spans(
        pool: &PgPool,
        user: Uuid,
    ) -> Vec<(chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>)> {
        sqlx::query_as(
            "SELECT start_at, end_at FROM core.withhold_span
              WHERE user_id = $1 AND released_at IS NULL ORDER BY start_at",
        )
        .bind(user)
        .fetch_all(pool)
        .await
        .unwrap()
    }

    /// 10:00〜11:00 と 11:20〜12:00 の 2 つの滞在（基準の隙間 10 分では別々）を作り直しで出し、A に印を付ける。
    async fn two_stays_with_a_marked(pool: &PgPool, user: Uuid) -> Uuid {
        gap(pool, user, 10).await;
        dwell(pool, user, "10:00", 60).await;
        dwell(pool, user, "11:20", 40).await;
        rebuild(pool, user).await;
        let stays = live(pool, user).await;
        assert_eq!(stays.len(), 2, "{stays:?}");
        withhold::withhold(pool, stays[0].0, None).await.unwrap();
        stays[0].0
    }

    /// 隙間の基準を 30 分に広げて作り直す（2 つの滞在が 1 つに統合される）。
    async fn merge(pool: &PgPool, user: Uuid) {
        gap(pool, user, 30).await;
        rebuild(pool, user).await;
    }

    async fn marked_stay_count(pool: &PgPool, user: Uuid) -> usize {
        let mut n = 0;
        for (id, ..) in live(pool, user).await {
            n += usize::from(mark(pool, id).await.is_some());
        }
        n
    }

    // Scenario: 統合で吸収された滞在の印は統合後の滞在に残る
    #[tokio::test]
    async fn st24_span_merged_stay_keeps_the_absorbed_mark() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        two_stays_with_a_marked(&pool, user).await;
        merge(&pool, user).await;
        let stays = live(&pool, user).await;
        assert_eq!(stays.len(), 1, "{stays:?}");
        assert_eq!(stays[0].1, t(&at("10:00")));
        assert_eq!(stays[0].2, t(&at("12:00")));
        assert!(mark(&pool, stays[0].0).await.is_some());
    }

    // Scenario: 統合で広がった部分の位置も印を持つ
    #[tokio::test]
    async fn st24_span_merge_marks_the_locations_of_the_widened_part() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        two_stays_with_a_marked(&pool, user).await;
        let widened = location_at(&pool, user, "11:30").await;
        assert_eq!(mark(&pool, widened).await, None);
        merge(&pool, user).await;
        assert_eq!(mark(&pool, widened).await.as_deref(), Some("user:span"));
        assert_eq!(
            ledger(&pool, widened).await,
            vec![("withhold".into(), "user:span".into())]
        );
        assert_eq!(
            mark(&pool, location_at(&pool, user, "10:30").await)
                .await
                .as_deref(),
            Some("user:span")
        );
    }

    // Scenario: 統合で広がった部分に後から届いた位置は印を持って入る
    #[tokio::test]
    async fn st24_span_arrival_in_the_widened_part_is_marked() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        two_stays_with_a_marked(&pool, user).await;
        merge(&pool, user).await;
        let app = quiet().await;
        // 元の時間帯（10:00〜11:00）の外、統合で広がった 11:10
        let res = send_one(
            &App {
                pool: pool.clone(),
                ..app
            },
            location(user, "11:10", 35.9),
        )
        .await;
        assert!(res.accepted);
        assert_eq!(
            mark(&pool, res.id.unwrap()).await.as_deref(),
            Some("user:span")
        );
    }

    // Scenario: 統合で広がった部分の位置の 1 件の印を外しても、滞在の印は残る
    #[tokio::test]
    async fn st24_span_releasing_a_user_mark_in_the_widened_part_keeps_the_stay_mark() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        two_stays_with_a_marked(&pool, user).await;
        merge(&pool, user).await;
        let widened = location_at(&pool, user, "11:30").await;
        assert_eq!(mark(&pool, widened).await.as_deref(), Some("user:span"));
        assert_eq!(withhold::withhold(&pool, widened, None).await.unwrap(), 0);
        assert_eq!(mark(&pool, widened).await.as_deref(), Some("user"));
        assert_eq!(withhold::release(&pool, widened, None).await.unwrap(), 0);
        assert_eq!(mark(&pool, widened).await.as_deref(), Some("user:span"));
        // 同じ時刻に後から届いた位置と同じ扱い
        let res = send_one(
            &App {
                pool: pool.clone(),
                ..quiet().await
            },
            location(user, "11:30", 35.9),
        )
        .await;
        assert_eq!(
            mark(&pool, res.id.unwrap()).await.as_deref(),
            Some("user:span")
        );
    }

    // Scenario: 作り直しで割れた滞在はどちらも印を持つ
    #[tokio::test]
    async fn st24_span_split_stays_both_keep_the_mark() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        gap(&pool, user, 30).await;
        dwell(&pool, user, "10:00", 60).await;
        dwell(&pool, user, "11:20", 40).await;
        rebuild(&pool, user).await;
        let merged = live(&pool, user).await;
        assert_eq!(merged.len(), 1);
        withhold::withhold(&pool, merged[0].0, None).await.unwrap();
        gap(&pool, user, 10).await;
        rebuild(&pool, user).await;
        let halves = live(&pool, user).await;
        assert_eq!(halves.len(), 2, "{halves:?}");
        for (id, ..) in &halves {
            assert!(mark(&pool, *id).await.is_some(), "{id}");
        }
        for hm in ["10:30", "11:30"] {
            assert!(mark(&pool, location_at(&pool, user, hm).await)
                .await
                .is_some());
        }
    }

    // Scenario: 印の時間帯に後から届いた位置は印を持って入る
    #[tokio::test]
    async fn st24_span_arrival_inside_the_span_is_marked() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        let app = App {
            pool: pool.clone(),
            ..quiet().await
        };
        let res = send_one(&app, location(user, "10:30", 35.9)).await;
        assert!(res.accepted);
        let id = res.id.unwrap();
        assert_eq!(mark(&pool, id).await.as_deref(), Some("user:span"));
        assert_eq!(
            ledger(&pool, id).await,
            vec![("withhold".into(), "user:span".into())]
        );
    }

    // Scenario: 印の時間帯の外に届いた位置は印を持たない
    #[tokio::test]
    async fn st24_span_arrival_outside_the_span_is_not_marked() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        let app = App {
            pool: pool.clone(),
            ..quiet().await
        };
        let res = send_one(&app, location(user, "12:30", 35.9)).await;
        assert!(res.accepted);
        assert_eq!(mark(&pool, res.id.unwrap()).await, None);
    }

    // Scenario: 印の時間帯に書庫から入った位置は印を持つ
    #[tokio::test]
    async fn st24_span_archive_arrival_inside_the_span_is_marked() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        let raw = format!(r#"{{"end_time":"{}"}}"#, t(&at("10:40")).to_rfc3339());
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, content_hash, raw, payload)
             VALUES ($1,$2,'c03-timeline-visit','test','collected',$3,540,'Asia/Tokyo',1,$4,$5,$5::jsonb)",
        )
        .bind(id)
        .bind(user)
        .bind(t(&at("10:20")))
        .bind(id.to_string())
        .bind(&raw)
        .execute(&pool)
        .await
        .unwrap();
        let stored: crate::IngestRequest = serde_json::from_value(serde_json::json!({
            "id": id, "user_id": user, "logical_source": "c03-timeline-visit",
            "external_id": null, "device_id": "test", "origin": "collected",
            "event_time": at("10:20"), "tz_offset_min": 540, "tz_id": "Asia/Tokyo",
            "schema_version": 1, "raw": raw, "payload": {},
        }))
        .unwrap();
        stay_store::mark_archive_arrivals(&pool, user, &[stored], &[])
            .await
            .unwrap();
        assert_eq!(mark(&pool, id).await.as_deref(), Some("user:span"));
    }

    /// 書庫の格納（`store_one`）は 1 件ごとに基準を読まず印も付けない。印は格納の直後の見回りがまとめて付ける（R20）
    #[tokio::test]
    async fn st24_span_archive_store_leaves_marking_to_the_sweep() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        let raw = format!(r#"{{"end_time":"{}"}}"#, t(&at("10:40")).to_rfc3339());
        let stored: crate::IngestRequest = serde_json::from_value(serde_json::json!({
            "id": Uuid::new_v4(), "user_id": user, "logical_source": "c03-timeline-visit",
            "external_id": null, "device_id": "test", "origin": "collected",
            "event_time": at("10:20"), "tz_offset_min": 540, "tz_id": "Asia/Tokyo",
            "schema_version": 1, "raw": raw, "payload": {},
        }))
        .unwrap();
        let id = match crate::store_one(&pool, stored.clone()).await.unwrap() {
            crate::StoreOutcome::Inserted(id) => id,
            other => panic!("格納されない: {other:?}"),
        };
        assert_eq!(mark(&pool, id).await, None, "格納の 1 件では付けない");
        stay_store::mark_archive_arrivals(&pool, user, &[stored], &[])
            .await
            .unwrap();
        assert_eq!(mark(&pool, id).await.as_deref(), Some("user:span"));
    }

    // Scenario: 消した滞在に印を付けて戻すと、その時間の位置も印を持つ
    #[tokio::test]
    async fn st24_span_marking_an_erased_stay_then_restoring_keeps_the_marks() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        let loc = put_event(&pool, user, "c01-location", t(&at("10:30"))).await;
        deletion::erase(&pool, stay, None).await.unwrap();
        withhold::withhold(&pool, stay, None).await.unwrap();
        deletion::restore(&pool, &[stay], None).await.unwrap();
        assert_eq!(mark(&pool, stay).await.as_deref(), Some("user"));
        assert_eq!(mark(&pool, loc).await.as_deref(), Some("user:span"));
        let visible: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM core.event_live WHERE id = $1)")
                .bind(loc)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(visible, "戻した位置が読み出しに出ていない");
    }

    // Scenario: 作り直しが失敗しても後から届いた位置は印を持つ
    #[tokio::test]
    async fn st24_span_arrival_is_marked_even_when_the_rebuild_fails() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        let app = App {
            stays: crate::StayRebuilder::from_fn(|_, _, _| {
                Box::pin(async { Err(anyhow::anyhow!("作り直しの失敗")) })
            }),
            ..App::for_test(pool.clone(), TOKEN)
        };
        let res = send_one(&app, location(user, "10:30", 35.9)).await;
        assert!(res.accepted);
        assert_eq!(
            mark(&pool, res.id.unwrap()).await.as_deref(),
            Some("user:span")
        );
    }

    // Scenario: 滞在の印を外した後に届いた位置は印を持たない
    #[tokio::test]
    async fn st24_span_arrival_after_release_is_not_marked() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        withhold::release(&pool, stay, None).await.unwrap();
        assert!(active_spans(&pool, user).await.is_empty());
        let app = App {
            pool: pool.clone(),
            ..quiet().await
        };
        let res = send_one(&app, location(user, "10:30", 35.9)).await;
        assert_eq!(mark(&pool, res.id.unwrap()).await, None);
    }

    // Scenario: 重なる 2 つの時間帯の一方を外しても、もう一方の中の位置は印を持つ
    #[tokio::test]
    async fn st24_span_overlapping_spans_keep_the_other_after_one_is_released() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let first = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        let second = put_stay(&pool, user, &at("10:30"), &at("11:30")).await;
        let shared = put_event(&pool, user, "c01-location", t(&at("10:45"))).await;
        withhold::withhold(&pool, first, None).await.unwrap();
        withhold::withhold(&pool, second, None).await.unwrap();
        withhold::release(&pool, first, None).await.unwrap();
        assert_eq!(mark(&pool, shared).await.as_deref(), Some("user:span"));
        let app = App {
            pool: pool.clone(),
            ..quiet().await
        };
        let res = send_one(&app, location(user, "10:50", 35.9)).await;
        assert_eq!(
            mark(&pool, res.id.unwrap()).await.as_deref(),
            Some("user:span")
        );
        let outside = send_one(&app, location(user, "11:50", 35.8)).await;
        assert_eq!(mark(&pool, outside.id.unwrap()).await, None);
    }

    // Scenario: 滞在の印で付いた位置は 1 件では外せない
    #[tokio::test]
    async fn st24_span_a_location_marked_by_the_stay_cannot_be_released_alone() {
        // 画面のログインで口を通す（求めは 409 で断られる。code.md R1）
        let c = super::api::Ctx::new().await;
        let (pool, user) = (c.pool.clone(), c.user);
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        let loc = put_event(&pool, user, "c01-location", t(&at("10:30"))).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        match withhold::release(&pool, loc, None).await {
            Err(WithholdError::HeldByStay(stays)) => assert_eq!(stays, vec![stay]),
            other => panic!("409 になるはず: {other:?}"),
        }
        let (status, body) = c.release(loc).await;
        assert_eq!(status, axum::http::StatusCode::CONFLICT, "{body}");
        let body: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(body["reason"], "withheld_by_stay");
        assert_eq!(body["stays"], serde_json::json!([stay.to_string()]));
        assert_eq!(mark(&pool, loc).await.as_deref(), Some("user:span"));
        assert_eq!(ledger(&pool, loc).await.len(), 1, "台帳に何も足さない");
    }

    // Scenario: 1 件で付けた印を外しても、時間帯の中なら印は残る
    #[tokio::test]
    async fn st24_span_releasing_the_one_mark_inside_a_span_keeps_the_mark() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        let loc = put_event(&pool, user, "c01-location", t(&at("10:30"))).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        withhold::withhold(&pool, loc, None).await.unwrap();
        assert_eq!(mark(&pool, loc).await.as_deref(), Some("user"));
        let released = withhold::release(&pool, loc, None).await.unwrap();
        assert_eq!(released, 0);
        assert_eq!(mark(&pool, loc).await.as_deref(), Some("user:span"));
        assert_eq!(
            ledger(&pool, loc).await,
            vec![
                ("withhold".into(), "user:span".into()),
                ("withhold".into(), "user".into()),
                ("release".into(), "user".into()),
            ]
        );
    }

    // Scenario: 滞在の印の範囲に入らない記録は、時間帯の中でも 1 件で外せる
    #[tokio::test]
    async fn st24_span_a_record_outside_the_stay_scope_can_be_released_alone() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        let window = put_event(&pool, user, "c02-window", t(&at("10:30"))).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        withhold::withhold(&pool, window, None).await.unwrap();
        let released = withhold::release(&pool, window, None).await.unwrap();
        assert_eq!(released, 1);
        assert_eq!(mark(&pool, window).await, None);
    }

    // Scenario: 統合された滞在から外すと時間帯ごと印が外れる
    #[tokio::test]
    async fn st24_span_releasing_the_merged_stay_clears_the_whole_span() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        two_stays_with_a_marked(&pool, user).await;
        merge(&pool, user).await;
        let merged = live(&pool, user).await;
        assert_eq!(merged.len(), 1);
        let released = withhold::release(&pool, merged[0].0, None).await.unwrap();
        assert_eq!(released, 1);
        assert_eq!(mark(&pool, merged[0].0).await, None);
        assert!(active_spans(&pool, user).await.is_empty());
        for hm in ["10:30", "11:30"] {
            assert_eq!(
                mark(&pool, location_at(&pool, user, hm).await).await,
                None,
                "{hm}"
            );
        }
        // 吸収された滞在の行にも印は残らない
        let left: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM core.event
              WHERE user_id = $1 AND logical_source = 's01-stay' AND withheld_at IS NOT NULL",
        )
        .bind(user)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(left, 0);
    }

    // Scenario: 割れた滞在の片方から外しても、もう片方は印を持つ
    #[tokio::test]
    async fn st24_span_releasing_one_half_of_a_split_keeps_the_other() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        gap(&pool, user, 30).await;
        dwell(&pool, user, "10:00", 60).await;
        dwell(&pool, user, "11:20", 40).await;
        rebuild(&pool, user).await;
        withhold::withhold(&pool, live(&pool, user).await[0].0, None)
            .await
            .unwrap();
        gap(&pool, user, 10).await;
        rebuild(&pool, user).await;
        let halves = live(&pool, user).await;
        assert_eq!(halves.len(), 2);
        let released = withhold::release(&pool, halves[0].0, None).await.unwrap();
        assert_eq!(released, 1);
        assert_eq!(mark(&pool, halves[0].0).await, None);
        assert!(mark(&pool, halves[1].0).await.is_some());
        assert_eq!(marked_stay_count(&pool, user).await, 1);
        assert_eq!(
            mark(&pool, location_at(&pool, user, "10:30").await).await,
            None
        );
        assert_eq!(
            mark(&pool, location_at(&pool, user, "11:30").await)
                .await
                .as_deref(),
            Some("user:span")
        );
        assert_eq!(
            active_spans(&pool, user).await.len(),
            1,
            "残りの部分は新しい時間帯の行"
        );
    }

    // Scenario: 滞在の印の後に 1 件で付けた位置の印は、滞在の印を外しても残る
    #[tokio::test]
    async fn st24_span_the_one_mark_set_after_the_stay_survives_its_release() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        let loc = put_event(&pool, user, "c01-location", t(&at("10:30"))).await;
        let other = put_event(&pool, user, "c01-location", t(&at("10:31"))).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        withhold::withhold(&pool, loc, None).await.unwrap();
        withhold::release(&pool, stay, None).await.unwrap();
        assert_eq!(mark(&pool, loc).await.as_deref(), Some("user"));
        assert_eq!(mark(&pool, other).await, None);
    }
}

// ================================================================ Task 5: 錠が印を通す・消す / 戻す / 本文ごと消すで印が変わらない

mod lock {
    use super::{error_text, mark_of, put_event_for};
    use crate::purge_tests::{purge_now, scene_basic, scene_erase};
    use crate::{deletion, testdb};
    use sqlx::PgPool;
    use uuid::Uuid;

    async fn set_mark(pool: &PgPool, id: Uuid) -> sqlx::Result<()> {
        sqlx::query("UPDATE core.event SET withheld_at = now(), withheld_by = 'user' WHERE id = $1")
            .bind(id)
            .execute(pool)
            .await
            .map(|_| ())
    }

    async fn clear_mark(pool: &PgPool, id: Uuid) -> sqlx::Result<()> {
        sqlx::query("UPDATE core.event SET withheld_at = NULL, withheld_by = NULL WHERE id = $1")
            .bind(id)
            .execute(pool)
            .await
            .map(|_| ())
    }

    async fn event_time_of(pool: &PgPool, id: Uuid) -> chrono::DateTime<chrono::Utc> {
        sqlx::query_scalar("SELECT event_time FROM core.event WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    /// 印を付け外しできて、凍結した列（出来事の時刻）は引き続き拒まれ、印の付け外しで列が動かない。
    async fn assert_lock_passes_mark(source: &str, origin: &str) -> Uuid {
        let pool = testdb::pool().await;
        let id = put_event_for(&pool, testdb::user(), source, origin, 1).await;
        let time = event_time_of(&pool, id).await;
        set_mark(&pool, id)
            .await
            .unwrap_or_else(|e| panic!("{source}: 印を付けられない: {e}"));
        assert!(mark_of(&pool, id).await.0.is_some(), "{source}");
        assert_eq!(event_time_of(&pool, id).await, time, "{source}");
        clear_mark(&pool, id)
            .await
            .unwrap_or_else(|e| panic!("{source}: 印を外せない: {e}"));
        assert_eq!(mark_of(&pool, id).await, (None, None), "{source}");
        assert_eq!(event_time_of(&pool, id).await, time, "{source}");
        // 凍結した列は引き続き拒まれる
        let frozen = sqlx::query(
            "UPDATE core.event SET event_time = event_time + interval '1 hour' WHERE id = $1",
        )
        .bind(id)
        .execute(&pool)
        .await;
        if origin == "collected" {
            // 収集した記録は履歴なしの内容の書き換えが門で拒まれる（commit で落ちる）
            assert!(frozen.is_err(), "{source}: 凍結した列が書き換わった");
        } else {
            let msg = error_text(frozen.expect_err("凍結した列が書き換わった"));
            assert!(msg.contains("書き換えられない"), "{source}: {msg}");
        }
        assert_eq!(event_time_of(&pool, id).await, time, "{source}");
        id
    }

    // Scenario: 主観の記録に出さない印を付け外しできる
    #[tokio::test]
    async fn st24_lock_feeling_mark_passes() {
        assert_lock_passes_mark("s01-feeling", "authored").await;
    }

    // Scenario: 主張に出さない印を付け外しできる
    #[tokio::test]
    async fn st24_lock_claim_mark_passes() {
        assert_lock_passes_mark("s01-attribute", "authored").await;
    }

    // Scenario: 場所の記録に出さない印を付け外しできる
    #[tokio::test]
    async fn st24_lock_place_mark_passes() {
        assert_lock_passes_mark("s01-place", "authored").await;
    }

    // Scenario: 収集した記録の出さない印は履歴なしで付け外しできる
    #[tokio::test]
    async fn st24_lock_collected_mark_passes_without_history() {
        let pool = testdb::pool().await;
        let id = assert_lock_passes_mark("c02-window", "collected").await;
        let versions: i64 =
            sqlx::query_scalar("SELECT count(*) FROM core.event_version WHERE event_id = $1")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(versions, 0, "印の付け外しで履歴に行が増えた");
    }

    async fn marked_with_time(
        pool: &PgPool,
        ids: &[Uuid],
    ) -> Vec<(Option<chrono::DateTime<chrono::Utc>>, Option<String>)> {
        let mut out = Vec::new();
        for id in ids {
            out.push(
                sqlx::query_as("SELECT withheld_at, withheld_by FROM core.event WHERE id = $1")
                    .bind(id)
                    .fetch_one(pool)
                    .await
                    .unwrap(),
            );
        }
        out
    }

    // Scenario: 印のある滞在を消して戻しても印は残る
    #[tokio::test]
    async fn st24_lock_erase_and_restore_keep_the_mark() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let (stay, locations) = scene_basic(&pool, user).await;
        crate::withhold::withhold(&pool, stay, None).await.unwrap();
        let mut ids = vec![stay];
        ids.extend(locations);
        let before = marked_with_time(&pool, &ids).await;
        assert!(before.iter().all(|(at, by)| at.is_some() && by.is_some()));

        scene_erase(&pool, stay).await;
        assert_eq!(
            marked_with_time(&pool, &ids).await,
            before,
            "消して印が変わった"
        );

        deletion::restore(&pool, &[stay], None).await.unwrap();
        assert_eq!(
            marked_with_time(&pool, &ids).await,
            before,
            "戻して印が変わった"
        );
        let live: i64 =
            sqlx::query_scalar("SELECT count(*) FROM core.event_live WHERE id = ANY($1)")
                .bind(&ids)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(live as usize, ids.len(), "戻っていない");
    }

    // Scenario: 本文ごと消しても印の列は残る
    #[tokio::test]
    async fn st24_lock_purge_keeps_the_mark_columns() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let (stay, locations) = scene_basic(&pool, user).await;
        crate::withhold::withhold(&pool, stay, None).await.unwrap();
        let mut ids = vec![stay];
        ids.extend(locations);
        let before = marked_with_time(&pool, &ids).await;

        scene_erase(&pool, stay).await;
        purge_now(&pool, stay).await;

        let raws: Vec<String> = sqlx::query_scalar("SELECT raw FROM core.event WHERE id = ANY($1)")
            .bind(&ids)
            .fetch_all(&pool)
            .await
            .unwrap();
        assert!(raws.iter().all(String::is_empty), "本文が消えていない");
        assert_eq!(
            marked_with_time(&pool, &ids).await,
            before,
            "本文ごと消して印の列が変わった"
        );
    }
}

// ================================================================ Task 7: 本人の読み出しと書き出し

mod read {
    use super::api::Ctx;
    use crate::day_records::{read_day, DayRecord, Norm};
    use crate::export_excluded_tests::World;
    use crate::export_file_tests::{export_once, scan, text};
    use crate::{stay_store, withhold};
    use serde_json::{json, Value};
    use uuid::Uuid;

    fn far_future() -> chrono::DateTime<chrono::Utc> {
        "2100-01-01T00:00:00Z".parse().unwrap()
    }

    fn foreground(at: &str) -> Value {
        json!({"kind": "foreground", "at": at, "app_name": "Code", "process_name": "x.exe", "title": "題名"})
    }

    async fn put_window(w: &World, hhmm: &str) -> Uuid {
        let at = w.at(hhmm);
        let p = foreground(&at);
        w.put("c02-window", &at, p.clone(), &p.to_string()).await
    }

    async fn records(w: &World) -> Vec<DayRecord> {
        read_day(&w.pool, w.user, w.day, far_future())
            .await
            .unwrap()
            .into_iter()
            .filter(Norm::is_listed)
            .map(DayRecord::from)
            .collect()
    }

    fn of(rs: &[DayRecord], id: Uuid) -> &DayRecord {
        rs.iter()
            .find(|r| r.id == id)
            .unwrap_or_else(|| panic!("読み出しに無い: {id}"))
    }

    // Scenario: 印のある記録も 1 日の記録に出る
    #[tokio::test]
    async fn st24_read_marked_record_is_in_the_day_records() {
        let w = World::new().await;
        let marked = put_window(&w, "10:00").await;
        let plain = put_window(&w, "10:05").await;
        withhold::withhold(&w.pool, marked, None).await.unwrap();
        let rs = records(&w).await;
        assert!(of(&rs, marked).withheld);
        assert_eq!(of(&rs, marked).withheld_by.as_deref(), Some("user"));
        assert!(!of(&rs, plain).withheld);
        assert_eq!(of(&rs, plain).withheld_by, None);
        let json = serde_json::to_value(of(&rs, plain)).unwrap();
        assert_eq!(json["withheld"], false);
        assert_eq!(json["withheld_by"], Value::Null);
    }

    // Scenario: 印のある滞在も 1 日の並びに出る
    #[tokio::test]
    async fn st24_read_marked_stay_is_in_the_day_view() {
        let w = World::new().await;
        let marked = w.stay(&w.at("10:00"), &w.at("11:00")).await;
        let plain = w.stay(&w.at("12:00"), &w.at("13:00")).await;
        withhold::withhold(&w.pool, marked, None).await.unwrap();
        let view = stay_store::day_view(&w.pool, w.user, w.day, far_future())
            .await
            .unwrap();
        let stay = |id: Uuid| {
            view.entries
                .iter()
                .find(|e| e.id == Some(id))
                .unwrap_or_else(|| panic!("並びに無い: {id}"))
        };
        assert_eq!(stay(marked).kind, stay_store::EntryKind::Stay);
        assert!(stay(marked).withheld);
        assert_eq!(stay(marked).withheld_by.as_deref(), Some("user"));
        assert!(!stay(plain).withheld);
        assert_eq!(stay(plain).withheld_by, None);
    }

    // Scenario: 印のある気分も読み出しに出る
    #[tokio::test]
    async fn st24_read_marked_feeling_is_in_the_feelings() {
        use crate::feelings_ingest_tests::{self as fi, write_day};
        let c = Ctx::new().await;
        let date = "2026-10-07";
        let (marked, _) = write_day(
            &c.app,
            c.user,
            date,
            "2026-10-07T21:30:05+09:00",
            fi::valence(1),
            None,
        )
        .await;
        c.withhold(marked).await;
        let day = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
        let res = crate::feelings::load_response(&c.pool, c.user, day, day, far_future())
            .await
            .unwrap();
        let rec = res.days[0]
            .day
            .records
            .iter()
            .find(|r| r.id == marked)
            .expect("印のある気分が読み出しに無い");
        assert!(rec.withheld);
        assert_eq!(rec.withheld_by.as_deref(), Some("user"));
        let latest = res.days[0].day.latest.before.as_ref().expect("前の答え");
        assert!(latest.withheld, "最新の答えにも印が出る");
    }

    // Scenario: 滞在の印で付いた記録は、読み出しで付き方が分かる
    #[tokio::test]
    async fn st24_read_stay_mark_is_told_from_a_single_mark() {
        let w = World::new().await;
        let stay = w.stay(&w.at("10:00"), &w.at("11:00")).await;
        let single = put_window(&w, "10:40").await;
        withhold::withhold(&w.pool, single, None).await.unwrap();
        let at = w.at("10:30");
        let raw = r#"{"title":"x","locationInfos":[{"name":"x"}]}"#;
        let archive = w
            .put(
                "c03-youtube-watch",
                &at,
                serde_json::from_str(raw).unwrap(),
                raw,
            )
            .await;
        withhold::withhold(&w.pool, stay, None).await.unwrap();
        let rs = records(&w).await;
        assert_eq!(of(&rs, archive).withheld_by.as_deref(), Some("user:span"));
        assert!(of(&rs, archive).withheld);
        assert_eq!(of(&rs, single).withheld_by.as_deref(), Some("user"));
        let detail = sqlx::query_scalar::<_, Option<String>>(
            "SELECT withheld_by FROM core.event_live WHERE id = $1",
        )
        .bind(stay)
        .fetch_one(&w.pool)
        .await
        .unwrap();
        assert_eq!(detail.as_deref(), Some("user"));
    }

    // Scenario: 印のある記録も書き出しに出て、印の列を持つ
    #[tokio::test]
    async fn st24_read_export_keeps_marked_records_with_the_mark_columns() {
        let w = World::new().await;
        let marked = put_window(&w, "10:00").await;
        let plain = put_window(&w, "10:05").await;
        withhold::withhold(&w.pool, marked, None).await.unwrap();
        let (_dir, path) = export_once(&w.pool).await;
        let row = |id: Uuid| scan(&path, "events.jsonl", &id.to_string()).remove(0);
        let (m, p) = (row(marked), row(plain));
        assert!(
            m["withheld_at"].as_str().is_some_and(|s| !s.is_empty()),
            "{m}"
        );
        assert_eq!(m["withheld_by"], "user");
        assert_eq!(p["withheld_at"], Value::Null, "{p}");
        assert_eq!(p["withheld_by"], Value::Null);
    }

    // Scenario: 印の台帳は書き出しに入らない
    #[tokio::test]
    async fn st24_read_export_leaves_out_the_ledger_and_the_spans() {
        let w = World::new().await;
        let stay = w.stay(&w.at("10:00"), &w.at("11:00")).await;
        let id = put_window(&w, "10:30").await;
        withhold::withhold(&w.pool, stay, None).await.unwrap();
        withhold::release(&w.pool, stay, None).await.unwrap();
        withhold::withhold(&w.pool, id, None).await.unwrap();
        let (_dir, path) = export_once(&w.pool).await;
        let manifest: Value = serde_json::from_str(&text(&path, "manifest.json")).unwrap();
        for f in manifest["files"].as_array().unwrap() {
            let name = f["name"].as_str().unwrap();
            assert!(!name.contains("withhold"), "{name}");
        }
        let readme = text(&path, "README.txt");
        let listed: Vec<&str> = manifest["not_included"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        for table in ["withhold_ledger", "withhold_span"] {
            assert!(
                listed.iter().any(|l| l.contains(table)),
                "目録に無い: {table}"
            );
            assert!(readme.contains(table), "説明書に無い: {table}");
        }
    }
}

// ================================================================ 処置（settle。code.md R7・R9・R10・R12）

mod settle {
    use crate::deletion_tests::{put_event, put_stay, t};
    use crate::{deletion, testdb, withhold};
    use sqlx::PgPool;
    use uuid::Uuid;

    const DAY: &str = "2026-10-01";

    fn at(hm: &str) -> String {
        format!("{DAY}T{hm}:00+09:00")
    }

    async fn mark(pool: &PgPool, id: Uuid) -> Option<String> {
        sqlx::query_scalar("SELECT withheld_by FROM core.event WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    /// ブラウザの訪問 1 件（端末と内容ハッシュを分けて置ける）。
    async fn visit(pool: &PgPool, user: Uuid, device: &str, hash: &str, url: &str) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, content_hash, raw, payload, external_id)
             VALUES ($1, $2, 'c02-browser-history', $3, 'collected', $4,
                     540, 'Asia/Tokyo', 1, $5, $6, $6::jsonb, $1::text)",
        )
        .bind(id)
        .bind(user)
        .bind(device)
        .bind(t(&at("10:10")))
        .bind(hash)
        .bind(format!(r#"{{"kind":"visit","url":"{url}","title":"t"}}"#))
        .execute(pool)
        .await
        .unwrap();
        id
    }

    // Scenario: 同じ訪問の一方に印を付けると畳んだ仲間の全部が印を持ち、外すと全部が外れる
    /// 2 台の PC から届いた同じ訪問は 1 件に畳まれる。代表に付けると、畳んだ行の全部に付く（R7）
    #[tokio::test]
    async fn st24_settle_withhold_marks_every_folded_row() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let a = visit(
            &pool,
            user,
            "pc-a",
            &Uuid::new_v4().to_string(),
            "https://example.com/x",
        )
        .await;
        let b = visit(
            &pool,
            user,
            "pc-b",
            &Uuid::new_v4().to_string(),
            "https://example.com/x",
        )
        .await;
        // 同じ内容ハッシュの 2 行は訪問でない種類にする（訪問だと「同じ訪問」の畳み方でも付き、
        // 内容ハッシュの畳み方を外しても緑のまま。code.md R37）。時刻・URL を分けた 2 つの訪問は同じ訪問にならない
        let c = same_hash_record(&pool, user, "pc-a").await;
        let d = same_hash_twin(&pool, user, c, "pc-b").await;
        let other = visit(
            &pool,
            user,
            "pc-b",
            &Uuid::new_v4().to_string(),
            "https://example.com/z",
        )
        .await;
        assert_eq!(withhold::withhold(&pool, a, None).await.unwrap(), 1);
        assert_eq!(mark(&pool, a).await.as_deref(), Some("user"));
        assert_eq!(
            mark(&pool, b).await.as_deref(),
            Some("user"),
            "同じ訪問の別の PC の行"
        );
        withhold::withhold(&pool, c, None).await.unwrap();
        assert_eq!(
            mark(&pool, d).await.as_deref(),
            Some("user"),
            "同じ内容ハッシュの行"
        );
        assert_eq!(mark(&pool, other).await, None, "別の訪問には付かない");
        let ledger_of = |id: Uuid| {
            let pool = pool.clone();
            async move {
                sqlx::query_as::<_, (String, String)>(
                    "SELECT action, mark FROM core.withhold_ledger WHERE event_id = $1 ORDER BY seq",
                )
                .bind(id)
                .fetch_all(&pool)
                .await
                .unwrap()
            }
        };
        assert_eq!(
            ledger_of(d).await,
            vec![("withhold".to_string(), "user".to_string())],
            "同じ内容ハッシュの行の台帳"
        );
        // 外すと畳んだ行の全部が外れ、件数は 1
        assert_eq!(withhold::release(&pool, a, None).await.unwrap(), 1);
        assert_eq!(mark(&pool, a).await, None);
        assert_eq!(mark(&pool, b).await, None);
        // 同じ内容ハッシュのもう一方から外しても、両方が外れ件数は 1
        assert_eq!(withhold::release(&pool, d, None).await.unwrap(), 1);
        assert_eq!(mark(&pool, c).await, None);
        assert_eq!(mark(&pool, d).await, None);
    }

    /// 外部識別子で畳む種類のソースの前景の記録 1 件（訪問ではない）。
    async fn same_hash_record(pool: &PgPool, user: Uuid, device: &str) -> Uuid {
        sqlx::query(
            "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
             VALUES ('x-st24-record', 'ST24 試験の記録', 86400, 'record') ON CONFLICT (logical_source) DO NOTHING",
        )
        .execute(pool)
        .await
        .unwrap();
        let id = Uuid::new_v4();
        let raw = format!(
            r#"{{"kind":"focus","app":"editor","title":"{}"}}"#,
            Uuid::new_v4()
        );
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, content_hash, raw, payload, external_id)
             VALUES ($1, $2, 'x-st24-record', $3, 'collected', $4,
                     540, 'Asia/Tokyo', 1, $5, $6, $6::jsonb, $1::text)",
        )
        .bind(id)
        .bind(user)
        .bind(device)
        .bind(t(&at("10:10")))
        .bind(Uuid::new_v4().to_string())
        .bind(raw)
        .execute(pool)
        .await
        .unwrap();
        id
    }

    /// `of` と同じ内容ハッシュ・別の外部識別子の行。
    async fn same_hash_twin(pool: &PgPool, user: Uuid, of: Uuid, device: &str) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, content_hash, raw, payload, external_id)
             SELECT $1, $2, logical_source, $3, origin, event_time, tz_offset_min, tz_id,
                    schema_version, content_hash, raw, payload, $1::text
               FROM core.event WHERE id = $4",
        )
        .bind(id)
        .bind(user)
        .bind(device)
        .bind(of)
        .execute(pool)
        .await
        .unwrap();
        id
    }

    // Scenario: 印のある訪問と同じ訪問が後から届くと印を持つ
    /// 印を付けた訪問と同じ訪問（時刻と URL が同じ）がもう 1 台の PC から後で届くと、保存と同じまとまりで印を継ぐ
    /// （design D38・Q6・code.md R22）。URL が違う訪問は継がない
    #[tokio::test]
    async fn st24_settle_folded_visit_arriving_later_inherits_the_mark() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let a = visit(
            &pool,
            user,
            "pc-a",
            &Uuid::new_v4().to_string(),
            "https://example.com/x",
        )
        .await;
        withhold::withhold(&pool, a, None).await.unwrap();
        let app = crate::App {
            pool: pool.clone(),
            ..crate::purge_late_tests::app().await
        };
        let send = |url: &'static str| {
            let app = app.clone();
            async move {
                let p = serde_json::json!({"kind": "visit", "url": url, "title": "t"});
                let item = serde_json::json!({
                    "id": Uuid::new_v4(),
                    "user_id": user,
                    "logical_source": "c02-browser-history",
                    "external_id": Uuid::new_v4().to_string(),
                    "device_id": "pc-b",
                    "origin": "collected",
                    "event_time": at("10:10"),
                    "tz_offset_min": 540,
                    "tz_id": "Asia/Tokyo",
                    "schema_version": 1,
                    "raw": p.to_string(),
                    "payload": p,
                });
                let res = crate::purge_late_tests::send_one(&app, item).await;
                assert!(res.accepted, "{:?}", res.error);
                res.id.unwrap()
            }
        };
        let b = send("https://example.com/x").await;
        assert_eq!(
            mark(&pool, b).await.as_deref(),
            Some("user"),
            "後から届いた同じ訪問"
        );
        let ledger: Vec<(String, String)> = sqlx::query_as(
            "SELECT action, mark FROM core.withhold_ledger WHERE event_id = $1 ORDER BY seq",
        )
        .bind(b)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(ledger, vec![("withhold".into(), "user".into())]);
        let other = send("https://example.com/y").await;
        assert_eq!(mark(&pool, other).await, None, "別の訪問は継がない");
        // 外すと両方が外れる（件数 1）
        assert_eq!(withhold::release(&pool, b, None).await.unwrap(), 1);
        assert_eq!(mark(&pool, a).await, None);
        assert_eq!(mark(&pool, b).await, None);
    }

    // Scenario: 書庫から入った同じ訪問は格納の後の見回りで印を持つ
    /// 書庫の格納（`Settle::Later`）は 1 件ごとに印の錠を取らず、畳んだ仲間の印も継がない。格納の直後の
    /// 書庫の見回り（`mark_archive_arrivals`）が、格納の結果の DB の行でまとめて継ぐ（design D38・Q6・code.md R20・R28）。
    /// 見回りが落ちて書庫を読み直すと、要求の識別子は作り直され、格納は重複（既存の行）を返す —— それでも継ぐ
    #[tokio::test]
    async fn st24_settle_archive_store_inherits_fold_mark_in_the_sweep_without_per_row_lock() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let a = visit(
            &pool,
            user,
            "pc-a",
            &Uuid::new_v4().to_string(),
            "https://example.com/x",
        )
        .await;
        withhold::withhold(&pool, a, None).await.unwrap();
        let (ext_same, ext_other) = (Uuid::new_v4().to_string(), Uuid::new_v4().to_string());
        // 書庫の読みと同じく、読むたびに要求の識別子を作り直す
        let read = || -> Vec<crate::IngestRequest> {
            [
                ("https://example.com/x", &ext_same),
                ("https://example.com/y", &ext_other),
            ]
            .into_iter()
            .map(|(url, ext)| {
                let p = serde_json::json!({"kind": "visit", "url": url, "title": "t"});
                serde_json::from_value(serde_json::json!({
                    "id": Uuid::new_v4(),
                    "user_id": user,
                    "logical_source": "c02-browser-history",
                    "external_id": ext,
                    "device_id": "pc-b",
                    "origin": "collected",
                    "event_time": at("10:10"),
                    "tz_offset_min": 540,
                    "tz_id": "Asia/Tokyo",
                    "schema_version": 1,
                    "raw": p.to_string(),
                    "payload": p,
                }))
                .unwrap()
            })
            .collect()
        };
        let store = |requests: Vec<crate::IngestRequest>| {
            let pool = pool.clone();
            async move {
                let mut rows = Vec::new();
                for r in requests {
                    let outcome = tokio::time::timeout(
                        std::time::Duration::from_secs(5),
                        crate::store_one(&pool, r),
                    )
                    .await
                    .expect("書庫の格納が印の錠を待った")
                    .unwrap();
                    rows.push(outcome);
                }
                rows
            }
        };
        // 印の錠を握ったままでも、書庫の格納は待たずに返る（1 件ごとに錠を取らない）
        let mut holder = pool.begin().await.unwrap();
        withhold::lock_user(&mut holder, user).await.unwrap();
        let first = read();
        let outcomes = store(first.clone()).await;
        assert!(
            outcomes
                .iter()
                .all(|o| matches!(o, crate::StoreOutcome::Inserted(_))),
            "{outcomes:?}"
        );
        let (same, other) = (first[0].id, first[1].id);
        assert_eq!(mark(&pool, same).await, None, "格納では継がない");
        // 見回りが落ちた（呼ばれなかった）として書庫を読み直す: 要求の識別子は変わり、格納は既存の行を返す
        let again = read();
        assert_ne!(again[0].id, same);
        let outcomes = store(again.clone()).await;
        let rows: Vec<Uuid> = outcomes
            .iter()
            .filter_map(crate::StoreOutcome::row_id)
            .collect();
        assert!(
            outcomes
                .iter()
                .all(|o| matches!(o, crate::StoreOutcome::Duplicate(_))),
            "{outcomes:?}"
        );
        assert_eq!(rows, vec![same, other]);
        // 見回りは印の錠を 1 回取る（握っている間は待つ）
        let sweep = tokio::spawn({
            let (pool, again, rows) = (pool.clone(), again.clone(), rows.clone());
            async move { crate::stay_store::mark_archive_arrivals(&pool, user, &again, &rows).await }
        });
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        assert!(!sweep.is_finished(), "見回りは印の錠を待つ");
        holder.commit().await.unwrap();
        sweep.await.unwrap().unwrap();
        assert_eq!(
            mark(&pool, same).await.as_deref(),
            Some("user"),
            "同じ訪問は継ぐ（読み直しでも）"
        );
        assert_eq!(mark(&pool, other).await, None, "別の訪問は継がない");
        let ledger: Vec<(String, String)> = sqlx::query_as(
            "SELECT action, mark FROM core.withhold_ledger WHERE event_id = $1 ORDER BY seq",
        )
        .bind(same)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(ledger, vec![("withhold".into(), "user".into())]);
        // 見回りをもう一度呼んでも台帳は増えない
        crate::stay_store::mark_archive_arrivals(&pool, user, &again, &rows)
            .await
            .unwrap();
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM core.withhold_ledger WHERE event_id = $1")
                .bind(same)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(count, 1);
    }

    // Scenario: 印のある記録と同じ内容ハッシュの行が後から届くと印を持つ
    /// 閲覧の訪問でない記録（外部識別子で畳む種類のソースの前景の窓）に 1 件で付けた印は、外部識別子が違い内容ハッシュが同じ行が
    /// 取り込み API（保存の直後）と書庫の格納（格納の後の見回り）で後から届いたとき、どちらにも継がれる。
    /// 閲覧の訪問ではないので「同じ訪問」の畳み方では通らず、内容ハッシュの畳み方だけで通る。後着の 2 行は端末を分ける（D38・Q6）
    #[tokio::test]
    async fn st24_settle_same_hash_row_arriving_later_inherits_the_mark_on_both_paths() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        // 外部識別子で畳む種類のソース（'none' のソースは外部識別子を捨て、同じ内容ハッシュは重複で弾かれる）
        const SRC: &str = "x-st24-record";
        sqlx::query(
            "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
             VALUES ($1, 'ST24 試験の記録', 86400, 'record') ON CONFLICT (logical_source) DO NOTHING",
        )
        .bind(SRC)
        .execute(&pool)
        .await
        .unwrap();
        let raw = format!(
            r#"{{"kind":"focus","app":"editor","title":"{}"}}"#,
            Uuid::new_v4()
        );
        let when = t(&at("10:10"));
        let hash = crate::ingest::content_hash_of(SRC, when, &raw);
        let first = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, content_hash, raw, payload, external_id)
             VALUES ($1, $2, 'x-st24-record', 'pc-a', 'collected', $3,
                     540, 'Asia/Tokyo', 1, $4, $5, $5::jsonb, $1::text)",
        )
        .bind(first)
        .bind(user)
        .bind(when)
        .bind(&hash)
        .bind(&raw)
        .execute(&pool)
        .await
        .unwrap();
        withhold::withhold(&pool, first, None).await.unwrap();
        let item = |device: &str| {
            serde_json::json!({
                "id": Uuid::new_v4(),
                "user_id": user,
                "logical_source": SRC,
                "external_id": Uuid::new_v4().to_string(),
                "device_id": device,
                "origin": "collected",
                "event_time": at("10:10"),
                "tz_offset_min": 540,
                "tz_id": "Asia/Tokyo",
                "schema_version": 1,
                "raw": raw,
                "payload": serde_json::from_str::<serde_json::Value>(&raw).unwrap(),
            })
        };
        let ledger_of = |id: Uuid| {
            let pool = pool.clone();
            async move {
                sqlx::query_as::<_, (String, String)>(
                    "SELECT action, mark FROM core.withhold_ledger WHERE event_id = $1 ORDER BY seq",
                )
                .bind(id)
                .fetch_all(&pool)
                .await
                .unwrap()
            }
        };
        // 取り込み API: 保存の直後から印を持つ
        let app = crate::App {
            pool: pool.clone(),
            ..crate::purge_late_tests::app().await
        };
        let res = crate::purge_late_tests::send_one(&app, item("pc-b")).await;
        assert!(res.accepted, "{:?}", res.error);
        let api_row = res.id.unwrap();
        assert_eq!(
            mark(&pool, api_row).await.as_deref(),
            Some("user"),
            "取り込み API の行は保存の直後に印を持つ"
        );
        // 書庫の格納: 格納の直後は印なし、見回りの後に印を持つ
        let request: crate::IngestRequest = serde_json::from_value(item("pc-c")).unwrap();
        let outcome = crate::store_one(&pool, request.clone()).await.unwrap();
        assert!(
            matches!(outcome, crate::StoreOutcome::Inserted(_)),
            "{outcome:?}"
        );
        let archive_row = outcome.row_id().unwrap();
        assert_eq!(
            mark(&pool, archive_row).await,
            None,
            "書庫の行は格納の直後は印なし"
        );
        crate::stay_store::mark_archive_arrivals(&pool, user, &[request], &[archive_row])
            .await
            .unwrap();
        assert_eq!(
            mark(&pool, archive_row).await.as_deref(),
            Some("user"),
            "書庫の行は見回りの後に印を持つ"
        );
        // 後着の 2 行が最初の行と同じ内容ハッシュで保存されたこと（継いだ理由が内容ハッシュの畳み方であることの前提。code.md R49）
        let hashes: Vec<String> =
            sqlx::query_scalar("SELECT DISTINCT content_hash FROM core.event WHERE id = ANY($1)")
                .bind(vec![first, api_row, archive_row])
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(
            hashes,
            vec![hash.clone()],
            "3 行は同じ内容ハッシュで保存される"
        );
        // 台帳の「付ける」の行はそれぞれ 1 つ
        assert_eq!(
            ledger_of(api_row).await,
            vec![("withhold".to_string(), "user".to_string())],
            "取り込み API の行の台帳"
        );
        assert_eq!(
            ledger_of(archive_row).await,
            vec![("withhold".to_string(), "user".to_string())],
            "書庫の行の台帳"
        );
    }

    // Scenario: 時間帯の印だけを持つ後着の仲間は 1 件の印へ上がる
    /// 後から届いた仲間の行が先に時間帯の印（`user:span`）を持っていても、継ぐときに 1 件の印（`user`）へ上げる。
    /// 1 件ずつ保存する取り込みの継承（`inherit_fold_mark`）と書庫の見回りの継承（`inherit_fold_marks`）の両方（code.md R32）
    #[tokio::test]
    async fn st24_settle_fold_inheritance_upgrades_a_span_mark_to_user() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let url = "https://example.com/x";
        let a = visit(&pool, user, "pc-a", &Uuid::new_v4().to_string(), url).await;
        withhold::withhold(&pool, a, None).await.unwrap();
        let b = visit(&pool, user, "pc-b", &Uuid::new_v4().to_string(), url).await;
        let c = visit(&pool, user, "pc-c", &Uuid::new_v4().to_string(), url).await;
        let span_at: chrono::DateTime<chrono::Utc> = "2026-01-01T00:00:00Z".parse().unwrap();
        for id in [b, c] {
            sqlx::query(
                "UPDATE core.event SET withheld_at = $2, withheld_by = 'user:span' WHERE id = $1",
            )
            .bind(id)
            .bind(span_at)
            .execute(&pool)
            .await
            .unwrap();
        }
        // 1 件ずつ保存する取り込みの継承
        let p = serde_json::json!({"kind": "visit", "url": url, "title": "t"});
        let stored: crate::IngestRequest = serde_json::from_value(serde_json::json!({
            "id": b,
            "user_id": user,
            "logical_source": "c02-browser-history",
            "external_id": Uuid::new_v4().to_string(),
            "device_id": "pc-b",
            "origin": "collected",
            "event_time": at("10:10"),
            "tz_offset_min": 540,
            "tz_id": "Asia/Tokyo",
            "schema_version": 1,
            "raw": p.to_string(),
            "payload": p,
        }))
        .unwrap();
        let mut tx = pool.begin().await.unwrap();
        assert!(withhold::inherit_fold_mark(&mut tx, &stored).await.unwrap());
        tx.commit().await.unwrap();
        // 書庫の見回りの継承（位置の無い書庫の枝）
        crate::stay_store::mark_archive_arrivals(&pool, user, &[], &[c])
            .await
            .unwrap();
        for id in [b, c] {
            let (at_, by): (Option<chrono::DateTime<chrono::Utc>>, Option<String>) =
                sqlx::query_as("SELECT withheld_at, withheld_by FROM core.event WHERE id = $1")
                    .bind(id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            assert_eq!(by.as_deref(), Some("user"), "時間帯の印は 1 件の印へ上がる");
            assert_eq!(at_, Some(span_at), "付けた時刻は動かさない（D21）");
            let ledger: Vec<(String, String)> = sqlx::query_as(
                "SELECT action, mark FROM core.withhold_ledger WHERE event_id = $1 ORDER BY seq",
            )
            .bind(id)
            .fetch_all(&pool)
            .await
            .unwrap();
            assert_eq!(ledger, vec![("withhold".into(), "user".into())]);
        }
        // 外すと仲間の全部が外れる（上げていなければ時間帯の印の行だけが残る食い違い）
        withhold::release(&pool, a, None).await.unwrap();
        for id in [a, b, c] {
            assert_eq!(mark(&pool, id).await, None);
        }
    }

    /// 位置の無い書庫の見回りは、継ぐ行が無ければ印の錠を取らない（code.md R33）
    #[tokio::test]
    async fn st24_settle_archive_sweep_without_rows_takes_no_mark_lock() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let p = serde_json::json!({"kind": "visit", "url": "https://example.com/x", "title": "t"});
        let stored: crate::IngestRequest = serde_json::from_value(serde_json::json!({
            "id": Uuid::new_v4(),
            "user_id": user,
            "logical_source": "c02-browser-history",
            "external_id": Uuid::new_v4().to_string(),
            "device_id": "pc-b",
            "origin": "collected",
            "event_time": at("10:10"),
            "tz_offset_min": 540,
            "tz_id": "Asia/Tokyo",
            "schema_version": 1,
            "raw": p.to_string(),
            "payload": p,
        }))
        .unwrap();
        let mut holder = pool.begin().await.unwrap();
        withhold::lock_user(&mut holder, user).await.unwrap();
        tokio::time::timeout(
            std::time::Duration::from_secs(5),
            crate::stay_store::mark_archive_arrivals(&pool, user, &[stored], &[]),
        )
        .await
        .expect("継ぐ行が無いのに印の錠を待った")
        .unwrap();
        holder.rollback().await.unwrap();
    }

    /// 畳んだほかの行にだけ 1 件の印があっても、代表から外せる（R7 の逆の向き）
    #[tokio::test]
    async fn st24_settle_release_clears_a_mark_held_by_another_folded_row() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let a = visit(
            &pool,
            user,
            "pc-a",
            &Uuid::new_v4().to_string(),
            "https://example.com/x",
        )
        .await;
        let b = visit(
            &pool,
            user,
            "pc-b",
            &Uuid::new_v4().to_string(),
            "https://example.com/x",
        )
        .await;
        withhold::withhold(&pool, b, None).await.unwrap();
        sqlx::query("UPDATE core.event SET withheld_at = NULL, withheld_by = NULL WHERE id = $1")
            .bind(a)
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(withhold::release(&pool, a, None).await.unwrap(), 1);
        assert_eq!(mark(&pool, b).await, None);
        let released: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM core.withhold_ledger WHERE event_id = $1 AND action = 'release'",
        )
        .bind(b)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(released, 1, "外した行の台帳");
    }

    /// 付けた時の基準のソースが今の範囲に無くても、滞在を外せば時間帯の印は外れる（R9）
    #[tokio::test]
    async fn st24_settle_release_frees_span_marks_outside_the_current_scope() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        // 前の基準で付いた時間帯の印（今の基準の位置のソースではない記録）
        let old = put_event(&pool, user, "c02-window", t(&at("10:30"))).await;
        sqlx::query(
            "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span' WHERE id = $1",
        )
        .bind(old)
        .execute(&pool)
        .await
        .unwrap();
        withhold::release(&pool, stay, None).await.unwrap();
        assert_eq!(mark(&pool, old).await, None, "時間帯の印が残らない");
    }

    /// 2 つの時間帯を一度にやめたとき、台帳は行ごとに覆っていた時間帯を持つ（R12）
    #[tokio::test]
    async fn st24_settle_release_ledger_names_the_covering_span() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let a = put_stay(&pool, user, &at("10:00"), &at("10:45")).await;
        let b = put_stay(&pool, user, &at("10:35"), &at("11:20")).await;
        let s = put_stay(&pool, user, &at("10:30"), &at("10:50")).await;
        let only_a = put_event(&pool, user, "c01-location", t(&at("10:32"))).await;
        let only_b = put_event(&pool, user, "c01-location", t(&at("10:48"))).await;
        withhold::withhold(&pool, a, None).await.unwrap();
        withhold::withhold(&pool, b, None).await.unwrap();
        sqlx::query(
            "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span' WHERE id = $1",
        )
        .bind(s)
        .execute(&pool)
        .await
        .unwrap();
        // a と b は統合で s に吸収された（読み出しに出ない）。今読める滞在として 1 件の印を持つ滞在の時間帯は、
        // 'user:span' の滞在を外しても残る（code.md R40）ので、ここでは吸収された形にする
        sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = $2 WHERE id = ANY($1)")
            .bind(vec![a, b])
            .bind(crate::stay_store::ABSORBED)
            .execute(&pool)
            .await
            .unwrap();
        let span_of = |stay: Uuid| {
            let pool = pool.clone();
            async move {
                sqlx::query_scalar::<_, Uuid>(
                    "SELECT id FROM core.withhold_span WHERE stay_id = $1 ORDER BY created_at, id LIMIT 1",
                )
                .bind(stay)
                .fetch_one(&pool)
                .await
                .unwrap()
            }
        };
        let (pa, pb) = (span_of(a).await, span_of(b).await);
        withhold::release(&pool, s, None).await.unwrap();
        assert_eq!(mark(&pool, only_a).await, None);
        assert_eq!(mark(&pool, only_b).await, None);
        let released_by = |id: Uuid| {
            let pool = pool.clone();
            async move {
                sqlx::query_scalar::<_, Option<Uuid>>(
                    "SELECT span_id FROM core.withhold_ledger WHERE event_id = $1 AND action = 'release'",
                )
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap()
            }
        };
        assert_eq!(released_by(only_a).await, Some(pa));
        assert_eq!(released_by(only_b).await, Some(pb));
    }

    /// 滞在を消す・本文ごと消すは、印の錠を取ってから行を書く（印の付け外しと錠の順をそろえる。R10）
    #[tokio::test]
    async fn st24_settle_erase_and_purge_wait_for_the_withhold_lock() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let erased = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        let purged = put_stay(&pool, user, &at("13:00"), &at("14:00")).await;
        // 本文ごと消すのは、先に消した滞在
        deletion::erase(&pool, purged, None).await.unwrap();
        let counts = crate::purge_tests::scope_counts(&pool, purged).await;
        let mut holder = pool.begin().await.unwrap();
        withhold::lock_user(&mut holder, user).await.unwrap();
        let erase = tokio::spawn({
            let pool = pool.clone();
            async move { deletion::erase(&pool, erased, None).await.map(|_| ()) }
        });
        let purge = tokio::spawn({
            let pool = pool.clone();
            async move {
                deletion::purge(&pool, purged, None, counts)
                    .await
                    .map(|_| ())
            }
        });
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        assert!(!erase.is_finished(), "消すは印の錠を待つ");
        assert!(!purge.is_finished(), "本文ごと消すは印の錠を待つ");
        holder.commit().await.unwrap();
        assert!(erase.await.unwrap().is_ok());
        assert!(purge.await.unwrap().is_ok());
    }

    /// 畳んで 1 件に見える記録の代表に印が無く、同じ記録のほかの行が滞在の印だけを持つとき、外す求めは 409 で
    /// 滞在を返す（読み出しは畳んだ行を滞在の印と出す。黙って件数 0 を返さない。R19）
    #[tokio::test]
    async fn st24_settle_release_on_a_fold_held_only_by_a_companion_is_refused() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        // 同じ内容の鍵の位置 2 行（外部識別子を持つ行は一意索引に当たらない）
        let hash = Uuid::new_v4().to_string();
        let mut rows = Vec::new();
        for _ in 0..2 {
            let id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO core.event
                   (id, user_id, logical_source, device_id, origin, event_time,
                    tz_offset_min, tz_id, schema_version, content_hash, raw, payload, external_id)
                 VALUES ($1, $2, 'c01-location', 'test', 'collected', $3,
                         540, 'Asia/Tokyo', 1, $4, $5, $5::jsonb, $1::text)",
            )
            .bind(id)
            .bind(user)
            .bind(t(&at("10:30")))
            .bind(&hash)
            .bind(r#"{"lat":35.0,"lon":139.0,"acc_m":10}"#)
            .execute(&pool)
            .await
            .unwrap();
            rows.push(id);
        }
        let (rep, other) = (rows[0], rows[1]);
        withhold::withhold(&pool, stay, None).await.unwrap();
        assert_eq!(mark(&pool, other).await.as_deref(), Some("user:span"));
        // 代表の行だけ印が無い（消して戻した行など）
        sqlx::query("UPDATE core.event SET withheld_at = NULL, withheld_by = NULL WHERE id = $1")
            .bind(rep)
            .execute(&pool)
            .await
            .unwrap();
        match withhold::release(&pool, rep, None).await {
            Err(withhold::WithholdError::HeldByStay(stays)) => assert_eq!(stays, vec![stay]),
            other => panic!("409 withheld_by_stay ではない: {other:?}"),
        }
        assert_eq!(mark(&pool, other).await.as_deref(), Some("user:span"));
    }

    /// 書庫の見回り（`mark_archive_arrivals`）は、後着の印で位置の行を書く前に印の錠を取る（錠の順は
    /// 「滞在の錠 → 印の錠 → 行ロック」。逆だと、印の錠を持って位置の行を書く滞在の印と互いに待ち合う。R16）
    #[tokio::test]
    async fn st24_settle_archive_sweep_takes_the_withhold_lock_before_rows() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        deletion::erase(&pool, stay, None).await.unwrap();
        // 消した滞在の時間に書庫から届いた位置（見回りが後着の印を付ける行）
        let raw = format!(r#"{{"end_time":"{}"}}"#, t(&at("10:40")).to_rfc3339());
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, content_hash, raw, payload)
             VALUES ($1,$2,'c03-timeline-visit','test','collected',$3,540,'Asia/Tokyo',1,$4,$5,$5::jsonb)",
        )
        .bind(id)
        .bind(user)
        .bind(t(&at("10:20")))
        .bind(id.to_string())
        .bind(&raw)
        .execute(&pool)
        .await
        .unwrap();
        let stored: crate::IngestRequest = serde_json::from_value(serde_json::json!({
            "id": id, "user_id": user, "logical_source": "c03-timeline-visit",
            "external_id": null, "device_id": "test", "origin": "collected",
            "event_time": at("10:20"), "tz_offset_min": 540, "tz_id": "Asia/Tokyo",
            "schema_version": 1, "raw": raw, "payload": {},
        }))
        .unwrap();
        // 滞在の印の側: 印の錠を持つ
        let mut holder = pool.begin().await.unwrap();
        withhold::lock_user(&mut holder, user).await.unwrap();
        let sweep = tokio::spawn({
            let pool = pool.clone();
            async move { crate::stay_store::mark_archive_arrivals(&pool, user, &[stored], &[]).await }
        });
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        assert!(!sweep.is_finished(), "見回りは印の錠を待つ");
        // 見回りはまだ位置の行を書いていない（行ロックを持っていない）
        let free = sqlx::query("SELECT id FROM core.event WHERE id = $1 FOR UPDATE NOWAIT")
            .bind(id)
            .fetch_one(&mut *holder)
            .await;
        assert!(
            free.is_ok(),
            "見回りが印の錠より先に位置の行を書いた: {free:?}"
        );
        holder.commit().await.unwrap();
        sweep.await.unwrap().unwrap();
        let late: Option<String> =
            sqlx::query_scalar("SELECT deleted_by FROM core.event WHERE id = $1")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(late.as_deref(), Some(crate::stay_store::USER_LATE));
    }
}

// ================================================================ Task 11: 離席の記録の印を対にそろえる（D35（仮））

mod away_pair {
    use crate::day_records::{read_day, DayRecord, Norm};
    use crate::export_excluded_tests::World;
    use crate::{withhold, App};
    use serde_json::{json, Value};
    use sqlx::PgPool;
    use uuid::Uuid;

    fn far_future() -> chrono::DateTime<chrono::Utc> {
        "2100-01-01T00:00:00Z".parse().unwrap()
    }

    /// 離席した記録を置く。
    async fn enter(w: &World, from: &str) -> Uuid {
        let at = w.at(from);
        let p = json!({"kind": "idle", "transition": "enter", "at": at});
        w.put("c02-window", &at, p.clone(), &p.to_string()).await
    }

    /// 端末 `device` の離席した記録を置く（code.md R15）。
    async fn enter_on(w: &World, device: &str, from: &str) -> Uuid {
        let at = w.at(from);
        let p = json!({"kind": "idle", "transition": "enter", "at": at});
        w.put_as(w.user, "c02-window", device, &at, p.clone(), &p.to_string())
            .await
    }

    /// 端末 `device` の戻った記録を置く（code.md R15）。
    async fn leave_on(w: &World, device: &str, from: &str, to: &str) -> Uuid {
        let at = w.at(from);
        let p = json!({"kind": "idle", "transition": "leave", "at": at, "range_end": w.at(to)});
        w.put_as(w.user, "c02-window", device, &at, p.clone(), &p.to_string())
            .await
    }

    /// 戻った記録を置く。記録の時刻は離席の始まり、区間の終わりが戻った時刻。
    async fn leave(w: &World, from: &str, to: &str) -> Uuid {
        let at = w.at(from);
        let p = json!({"kind": "idle", "transition": "leave", "at": at, "range_end": w.at(to)});
        w.put("c02-window", &at, p.clone(), &p.to_string()).await
    }

    async fn mark(pool: &PgPool, id: Uuid) -> Option<String> {
        sqlx::query_scalar("SELECT withheld_by FROM core.event WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn ledger(pool: &PgPool, id: Uuid) -> Vec<(String, String)> {
        sqlx::query_as(
            "SELECT action, mark FROM core.withhold_ledger WHERE event_id = $1 ORDER BY seq",
        )
        .bind(id)
        .fetch_all(pool)
        .await
        .unwrap()
    }

    async fn app_on(pool: &PgPool) -> App {
        App {
            pool: pool.clone(),
            ..crate::purge_late_tests::app().await
        }
    }

    async fn day_records(w: &World) -> Vec<DayRecord> {
        read_day(&w.pool, w.user, w.day, far_future())
            .await
            .unwrap()
            .into_iter()
            .filter(Norm::is_listed)
            .map(DayRecord::from)
            .collect()
    }

    // Scenario: 戻った後の離席の行に印を付けると、離席した記録にも印が付く
    #[tokio::test]
    async fn st24_away_pair_marking_the_leave_marks_the_enter_too() {
        let w = World::new().await;
        let e = enter(&w, "10:00").await;
        let l = leave(&w, "10:00", "10:30").await;
        let other = leave(&w, "12:00", "12:10").await;
        assert_eq!(withhold::withhold(&w.pool, l, None).await.unwrap(), 1);
        assert_eq!(mark(&w.pool, l).await.as_deref(), Some("user"));
        assert_eq!(mark(&w.pool, e).await.as_deref(), Some("user"));
        assert_eq!(mark(&w.pool, other).await, None, "別の離席には付かない");
        // 台帳は記録ごとに 1 行
        assert_eq!(
            ledger(&w.pool, e).await,
            vec![("withhold".into(), "user".into())]
        );
        assert_eq!(
            ledger(&w.pool, l).await,
            vec![("withhold".into(), "user".into())]
        );
        // 読み出しは離席の行を作る 1 件の印をそのまま返す
        let rs = day_records(&w).await;
        let away = rs.iter().find(|r| r.id == l).expect("離席の行");
        assert!(away.withheld);
        assert_eq!(away.withheld_by.as_deref(), Some("user"));
        assert_eq!(withhold::withhold(&w.pool, e, None).await.unwrap(), 0);
    }

    // Scenario: 離席の間に付けた印は、後から届いた戻った記録にも付く
    #[tokio::test]
    async fn st24_away_pair_a_leave_arriving_later_inherits_the_mark() {
        let w = World::new().await;
        let e = enter(&w, "10:00").await;
        assert_eq!(withhold::withhold(&w.pool, e, None).await.unwrap(), 1);
        let app = app_on(&w.pool).await;
        let at = w.at("10:00");
        let p =
            json!({"kind": "idle", "transition": "leave", "at": at, "range_end": w.at("10:30")});
        let item = json!({
            "id": Uuid::new_v4(),
            "user_id": w.user,
            "logical_source": "c02-window",
            "external_id": null,
            "device_id": "pc",
            "origin": "collected",
            "event_time": at,
            "tz_offset_min": 540,
            "tz_id": "Asia/Tokyo",
            "schema_version": 1,
            "raw": p.to_string(),
            "payload": p,
        });
        let res = crate::purge_late_tests::send_one(&app, item).await;
        assert!(res.accepted);
        let l = res.id.unwrap();
        assert_eq!(mark(&w.pool, l).await.as_deref(), Some("user"));
        assert_eq!(
            ledger(&w.pool, l).await,
            vec![("withhold".into(), "user".into())]
        );
        let rs = day_records(&w).await;
        let away = rs.iter().find(|r| r.id == l).expect("離席の行");
        assert!(away.withheld);
        let json: Value = serde_json::to_value(away).unwrap();
        assert_eq!(json["withheld_by"], "user");
    }

    // Scenario: 離席の記録の印を外すと、対の両方の印が外れる
    #[tokio::test]
    async fn st24_away_pair_releasing_clears_both() {
        let w = World::new().await;
        let e = enter(&w, "10:00").await;
        let l = leave(&w, "10:00", "10:30").await;
        withhold::withhold(&w.pool, l, None).await.unwrap();
        assert_eq!(withhold::release(&w.pool, l, None).await.unwrap(), 1);
        assert_eq!(mark(&w.pool, l).await, None);
        assert_eq!(mark(&w.pool, e).await, None);
        let last = |id: Uuid| {
            let pool = w.pool.clone();
            async move { ledger(&pool, id).await.pop().unwrap() }
        };
        assert_eq!(last(l).await, ("release".into(), "user".into()));
        assert_eq!(last(e).await, ("release".into(), "user".into()));
    }

    // Scenario: 別の端末の同じ時刻の離席の記録は、対として扱わない
    #[tokio::test]
    async fn st24_away_pair_is_limited_to_the_same_device() {
        let w = World::new().await;
        // 2 台の PC が同じ時刻に離席して戻った
        let e1 = enter_on(&w, "pc", "10:00").await;
        let l1 = leave_on(&w, "pc", "10:00", "10:30").await;
        let e2 = enter_on(&w, "pc2", "10:00").await;
        let l2 = leave_on(&w, "pc2", "10:00", "10:20").await;
        // (a) 一方の端末の対に付けても、もう一方の端末の記録には付かない
        assert_eq!(withhold::withhold(&w.pool, l1, None).await.unwrap(), 1);
        assert_eq!(mark(&w.pool, e1).await.as_deref(), Some("user"));
        assert_eq!(mark(&w.pool, e2).await, None, "別の端末の離席した記録");
        assert_eq!(mark(&w.pool, l2).await, None, "別の端末の戻った記録");
        // (b) 両方に付けてから一方を外しても、もう一方は `user` のまま
        assert_eq!(withhold::withhold(&w.pool, l2, None).await.unwrap(), 1);
        assert_eq!(withhold::release(&w.pool, l1, None).await.unwrap(), 1);
        assert_eq!(mark(&w.pool, l1).await, None);
        assert_eq!(mark(&w.pool, e1).await, None);
        assert_eq!(mark(&w.pool, l2).await.as_deref(), Some("user"));
        assert_eq!(mark(&w.pool, e2).await.as_deref(), Some("user"));

        // (c) 別の端末の印のある離席した記録と同じ時刻の戻った記録が届いても、印を持たない
        let e3 = enter_on(&w, "pc", "15:00").await;
        assert_eq!(withhold::withhold(&w.pool, e3, None).await.unwrap(), 1);
        let app = app_on(&w.pool).await;
        let at = w.at("15:00");
        let p =
            json!({"kind": "idle", "transition": "leave", "at": at, "range_end": w.at("15:30")});
        let item = json!({
            "id": Uuid::new_v4(),
            "user_id": w.user,
            "logical_source": "c02-window",
            "external_id": null,
            "device_id": "pc2",
            "origin": "collected",
            "event_time": at,
            "tz_offset_min": 540,
            "tz_id": "Asia/Tokyo",
            "schema_version": 1,
            "raw": p.to_string(),
            "payload": p,
        });
        let res = crate::purge_late_tests::send_one(&app, item).await;
        assert!(res.accepted);
        let l3 = res.id.unwrap();
        assert_eq!(mark(&w.pool, l3).await, None, "別の端末の対の印は継がない");
        assert!(ledger(&w.pool, l3).await.is_empty());
    }
}

// ================================================================ 処置（settle。code.md R40〜R44）

mod resettle {
    use crate::deletion_tests::{put_event, put_stay, t};
    use crate::export_excluded_tests::World;
    use crate::{testdb, withhold};
    use sqlx::PgPool;
    use uuid::Uuid;

    const DAY: &str = "2026-10-01";
    /// 外部識別子で畳む種類のソース（同じ内容ハッシュの行が別の行として並べる）
    const SRC: &str = "x-st24-record";

    fn at(hm: &str) -> String {
        format!("{DAY}T{hm}:00+09:00")
    }

    async fn mark(pool: &PgPool, id: Uuid) -> Option<String> {
        sqlx::query_scalar("SELECT withheld_by FROM core.event WHERE id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    async fn ledger(pool: &PgPool, id: Uuid) -> Vec<(String, String)> {
        sqlx::query_as(
            "SELECT action, mark FROM core.withhold_ledger WHERE event_id = $1 ORDER BY seq",
        )
        .bind(id)
        .fetch_all(pool)
        .await
        .unwrap()
    }

    async fn set_span_mark(pool: &PgPool, id: Uuid) {
        sqlx::query(
            "UPDATE core.event SET withheld_at = now(), withheld_by = 'user:span' WHERE id = $1",
        )
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    }

    async fn active_spans_of(pool: &PgPool, stay: Uuid) -> Vec<(String, String)> {
        let rows: Vec<(chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>)> =
            sqlx::query_as(
                "SELECT start_at, end_at FROM core.withhold_span
                  WHERE stay_id = $1 AND released_at IS NULL ORDER BY start_at",
            )
            .bind(stay)
            .fetch_all(pool)
            .await
            .unwrap();
        rows.into_iter()
            .map(|(s, e)| (s.to_rfc3339(), e.to_rfc3339()))
            .collect()
    }

    // R40: 'user:span' の滞在を外しても、今読める滞在として 1 件の印を持つ別の滞在の時間帯はやめない
    #[tokio::test]
    async fn st24_settle_releasing_a_span_stay_keeps_another_stays_own_span() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let b = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        let a = put_stay(&pool, user, &at("10:30"), &at("11:30")).await;
        let held = put_event(&pool, user, "c01-location", t(&at("10:45"))).await;
        withhold::withhold(&pool, b, None).await.unwrap();
        // a は作り直しで b の時間帯から 'user:span' を受けた（mark_rebuilt_stays と同じ形）
        set_span_mark(&pool, a).await;
        assert_eq!(mark(&pool, held).await.as_deref(), Some("user:span"));
        let before = active_spans_of(&pool, b).await;
        assert_eq!(before.len(), 1);

        assert_eq!(withhold::release(&pool, a, None).await.unwrap(), 0);
        assert_eq!(
            active_spans_of(&pool, b).await,
            before,
            "b が付けた時間帯が a の時間の分だけ切られた"
        );
        assert_eq!(
            mark(&pool, held).await.as_deref(),
            Some("user:span"),
            "b が出さないとした時間の位置の印が外れた"
        );
        assert_eq!(mark(&pool, b).await.as_deref(), Some("user"));
        assert_eq!(mark(&pool, a).await.as_deref(), Some("user:span"));
    }

    // R41: 滞在を外すとき、印を持つ今読める滞在の時間に入る位置は印を保つ（付ける側と同じ判定）
    #[tokio::test]
    async fn st24_settle_release_keeps_locations_inside_a_marked_stays_time() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        // c は統合で時間帯より広がった滞在（時間帯を持たずに 'user:span'）
        let c = put_stay(&pool, user, &at("10:00"), &at("12:00")).await;
        set_span_mark(&pool, c).await;
        let d = put_stay(&pool, user, &at("11:00"), &at("11:45")).await;
        let inside_c = put_event(&pool, user, "c01-location", t(&at("11:30"))).await;
        withhold::withhold(&pool, d, None).await.unwrap();
        assert_eq!(mark(&pool, inside_c).await.as_deref(), Some("user:span"));

        assert_eq!(withhold::release(&pool, d, None).await.unwrap(), 1);
        assert_eq!(
            mark(&pool, inside_c).await.as_deref(),
            Some("user:span"),
            "印を持つ滞在 c の時間の位置の印が外れた"
        );
        // 同じ時刻に後から届いた位置にも印が付く（外す側と付ける側が同じ判定）
        let late = put_event(&pool, user, "c01-location", t(&at("11:31"))).await;
        let mut tx = pool.begin().await.unwrap();
        withhold::mark_arrivals(
            &mut tx,
            user,
            &["c01-location".to_string()],
            (t(&at("11:31")), t(&at("11:31"))),
            Some(late),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(mark(&pool, late).await.as_deref(), Some("user:span"));
    }

    // R42: 縮んだ滞在を外したとき、今の時間の外に残る自分の時間帯は残す（D39（仮）。厳しい側）
    #[tokio::test]
    async fn st24_settle_release_of_a_shrunk_stay_keeps_the_part_outside_strictly() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let x = put_stay(&pool, user, &at("10:00"), &at("12:00")).await;
        let outside = put_event(&pool, user, "c01-location", t(&at("11:30"))).await;
        let inside = put_event(&pool, user, "c01-location", t(&at("10:30"))).await;
        withhold::withhold(&pool, x, None).await.unwrap();
        // 作り直しで同じ識別子のまま 10:00〜11:00 に縮んだ
        let shrunk = serde_json::json!({
            "start": t(&at("10:00")).to_rfc3339(),
            "end": t(&at("11:00")).to_rfc3339(),
            "lat": 35.68,
            "lon": 139.76,
        });
        let mut tx = pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO core.event_version
               (id, event_id, user_id, logical_source, version_no, event_time, content_hash, raw, payload)
             SELECT gen_random_uuid(), e.id, e.user_id, e.logical_source, 1, e.event_time,
                    e.content_hash, e.raw, e.payload
               FROM core.event e WHERE e.id = $1",
        )
        .bind(x)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query("UPDATE core.event SET payload = $2, raw = $2::text WHERE id = $1")
            .bind(x)
            .bind(&shrunk)
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();

        assert_eq!(withhold::release(&pool, x, None).await.unwrap(), 1);
        assert_eq!(mark(&pool, inside).await, None, "今の時間の位置は外れる");
        assert_eq!(
            mark(&pool, outside).await.as_deref(),
            Some("user:span"),
            "縮んだ外の時間の位置は厳しい側で残る（外へ出るものは増えない）"
        );
        let left = active_spans_of(&pool, x).await;
        assert_eq!(left.len(), 1, "{left:?}");
        // 1 件では外せず、指す滞在も無い（D17（仮）の「残るもの」と同じ型）
        match withhold::release(&pool, outside, None).await {
            Err(withhold::WithholdError::HeldByStay(stays)) => assert!(stays.is_empty()),
            other => panic!("409 でない: {other:?}"),
        }
    }

    async fn record_source(pool: &PgPool) {
        sqlx::query(
            "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
             VALUES ($1, 'ST24 試験の記録', 86400, 'record') ON CONFLICT (logical_source) DO NOTHING",
        )
        .bind(SRC)
        .execute(pool)
        .await
        .unwrap();
    }

    fn raw_of(title: &str) -> String {
        format!(r#"{{"kind":"focus","app":"editor","title":"{title}"}}"#)
    }

    /// 外部識別子を持つ記録 1 件を直に置く（内容ハッシュは取り込みと同じ作り方）。
    async fn put_record(pool: &PgPool, user: Uuid, raw: &str) -> Uuid {
        let id = Uuid::new_v4();
        let when = t(&at("10:10"));
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time,
                tz_offset_min, tz_id, schema_version, content_hash, raw, payload, external_id)
             VALUES ($1, $2, $3, 'pc-a', 'collected', $4,
                     540, 'Asia/Tokyo', 1, $5, $6, $6::jsonb, $1::text)",
        )
        .bind(id)
        .bind(user)
        .bind(SRC)
        .bind(when)
        .bind(crate::ingest::content_hash_of(SRC, when, raw))
        .bind(raw)
        .execute(pool)
        .await
        .unwrap();
        id
    }

    fn item(user: Uuid, external: &str, raw: &str, updated: &str) -> serde_json::Value {
        serde_json::json!({
            "id": Uuid::new_v4(),
            "user_id": user,
            "logical_source": SRC,
            "external_id": external,
            "device_id": "pc-b",
            "origin": "collected",
            "event_time": at("10:10"),
            "tz_offset_min": 540,
            "tz_id": "Asia/Tokyo",
            "schema_version": 1,
            "source_updated_at": updated,
            "raw": raw,
            "payload": serde_json::from_str::<serde_json::Value>(raw).unwrap(),
        })
    }

    async fn backend_pid(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>) -> i32 {
        sqlx::query_scalar("SELECT pg_backend_pid()")
            .fetch_one(&mut **tx)
            .await
            .unwrap()
    }

    /// 別の接続が `holder` の持つ錠（行ロック・advisory lock のどちらでも）を待つまで待つ。上限を超えたら落とす（code.md R52）。
    /// sleep の長さに頼ると、遅い環境では相手が錠まで進む前に確かめが走り、何も確かめずに通る。
    /// 見張りは別のプールで繋ぐ（試験のプールは holder と取り込みで埋まっている）。
    async fn wait_blocked_by(holder: i32) {
        let pool = testdb::pool().await;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let blocked: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_stat_activity
                                 WHERE $1 = ANY (pg_blocking_pids(pid)))",
            )
            .bind(holder)
            .fetch_one(&pool)
            .await
            .unwrap();
            if blocked {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "30 秒待っても holder（pid {holder}）の錠を待つ接続が現れない"
            );
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }

    async fn quiet(pool: &PgPool) -> crate::App {
        crate::App {
            pool: pool.clone(),
            ..crate::purge_late_tests::app().await
        }
    }

    // R43: 外部識別子の更新で内容ハッシュが印のある仲間に入った行は、保存と同じまとまりで印を持つ
    #[tokio::test]
    async fn st24_settle_update_into_a_marked_fold_inherits_the_mark() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        record_source(&pool).await;
        let marked_raw = raw_of(&Uuid::new_v4().to_string());
        let marked = put_record(&pool, user, &marked_raw).await;
        withhold::withhold(&pool, marked, None).await.unwrap();
        let app = quiet(&pool).await;
        let external = Uuid::new_v4().to_string();
        let first = crate::purge_late_tests::send_one(
            &app,
            item(user, &external, &raw_of("別の題"), "2026-10-01T01:00:00Z"),
        )
        .await;
        assert!(first.accepted, "{:?}", first.error);
        let row = first.id.unwrap();
        assert_eq!(mark(&pool, row).await, None);
        // 同じ外部識別子の新しい版が、印のある記録と同じ内容で届く
        let update = crate::purge_late_tests::send_one(
            &app,
            item(user, &external, &marked_raw, "2026-10-01T02:00:00Z"),
        )
        .await;
        assert!(update.accepted, "{:?}", update.error);
        assert_eq!(update.id, Some(row), "更新は同じ行に当たる");
        assert_eq!(
            mark(&pool, row).await.as_deref(),
            Some("user"),
            "更新で印のある仲間に入った行が印なしで残った"
        );
        assert_eq!(
            ledger(&pool, row).await,
            vec![("withhold".into(), "user".into())]
        );
    }

    // R46: 外部識別子の更新は、既存の行を書き換える（行ロックを持つ）前に印の錠を取る。印の付け外しと同じ順
    // （印の錠 → 行ロック）なので、同じ行の付け外しと同時に走っても deadlock しない
    #[tokio::test]
    async fn st24_settle_update_takes_the_withhold_lock_before_the_row_lock() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        record_source(&pool).await;
        let app = quiet(&pool).await;
        let external = Uuid::new_v4().to_string();
        let first = crate::purge_late_tests::send_one(
            &app,
            item(
                user,
                &external,
                &raw_of("錠の順の前"),
                "2026-10-01T01:00:00Z",
            ),
        )
        .await;
        assert!(first.accepted, "{:?}", first.error);
        let row = first.id.unwrap();
        // 印の付け外しの側: 印の錠を持つ
        let mut holder = pool.begin().await.unwrap();
        let holder_pid = backend_pid(&mut holder).await;
        withhold::lock_user(&mut holder, user).await.unwrap();
        let update = tokio::spawn({
            let app = app.clone();
            let next = item(
                user,
                &external,
                &raw_of("錠の順の後"),
                "2026-10-01T02:00:00Z",
            );
            async move { crate::purge_late_tests::send_one(&app, next).await }
        });
        // 更新が印の付け外しの側（holder）の錠を待つまで待つ（code.md R52。sleep で済ませると、遅い環境では更新が錠まで
        // 進む前に下の確かめが走り、壊れていても通る）
        wait_blocked_by(holder_pid).await;
        assert!(!update.is_finished(), "更新は印の錠を待つ");
        // 更新はまだ既存の行を書き換えていない（行ロックを持っていない）。付け外しの側はこの後に行を取れる
        let free = sqlx::query("SELECT id FROM core.event WHERE id = $1 FOR UPDATE NOWAIT")
            .bind(row)
            .fetch_one(&mut *holder)
            .await;
        assert!(
            free.is_ok(),
            "更新が印の錠より先に既存の行を書き換えた: {free:?}"
        );
        holder.commit().await.unwrap();
        let res = update.await.unwrap();
        assert!(res.accepted, "{:?}", res.error);
        assert_eq!(res.id, Some(row), "更新は同じ行に当たる");
    }

    // R51: 外部識別子の更新は、稼働記録（`core.coverage`）の行を印の錠より前に書く。新しく入る行の取り込みと同じ順
    // （稼働記録の行 → 印の錠）なので、同じ利用者・同じソース・同じ日の新しい行の取り込みと同時に走っても deadlock しない
    #[tokio::test]
    async fn st24_settle_update_writes_coverage_before_the_withhold_lock() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        record_source(&pool).await;
        let app = quiet(&pool).await;
        let external = Uuid::new_v4().to_string();
        let first = crate::purge_late_tests::send_one(
            &app,
            item(
                user,
                &external,
                &raw_of("稼働記録の順の前"),
                "2026-10-01T01:00:00Z",
            ),
        )
        .await;
        assert!(first.accepted, "{:?}", first.error);
        let row = first.id.unwrap();
        // 新しい行の取り込みの側を模す: 同じ日の稼働記録の行を upsert で持ち、この後で印の錠を取る
        let mut holder = pool.begin().await.unwrap();
        let holder_pid = backend_pid(&mut holder).await;
        let touched = sqlx::query(
            "UPDATE core.coverage SET event_count = event_count
              WHERE user_id = $1 AND logical_source = $2",
        )
        .bind(user)
        .bind(SRC)
        .execute(&mut *holder)
        .await
        .unwrap();
        assert_eq!(
            touched.rows_affected(),
            1,
            "最初の取り込みがその日の稼働記録の行を作る"
        );
        let update = tokio::spawn({
            let app = app.clone();
            let next = item(
                user,
                &external,
                &raw_of("稼働記録の順の後"),
                "2026-10-01T02:00:00Z",
            );
            async move { crate::purge_late_tests::send_one(&app, next).await }
        });
        wait_blocked_by(holder_pid).await;
        // 更新はまだ印の錠を取っていない。新しい行の側はこの後に印の錠を取れる（逆の順なら互いに待って片方が落ちる）
        let locked = withhold::lock_user(&mut holder, user).await;
        assert!(locked.is_ok(), "新しい行の側が印の錠で落ちた: {locked:?}");
        holder.commit().await.unwrap();
        let res = update.await.unwrap();
        assert!(res.accepted, "更新の取り込みが落ちた: {:?}", res.error);
        assert_eq!(res.id, Some(row), "更新は同じ行に当たる");
    }

    // R43: 1 件の印を持つ行が更新で印の無い仲間に入ったら、仲間にも付ける（読み出しは畳んだ行を「出さない」と出す）
    #[tokio::test]
    async fn st24_settle_update_of_a_marked_row_into_a_fold_marks_the_companions() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        record_source(&pool).await;
        let plain_raw = raw_of(&Uuid::new_v4().to_string());
        let plain = put_record(&pool, user, &plain_raw).await;
        let app = quiet(&pool).await;
        let external = Uuid::new_v4().to_string();
        let first = crate::purge_late_tests::send_one(
            &app,
            item(user, &external, &raw_of("別の題 2"), "2026-10-01T01:00:00Z"),
        )
        .await;
        let row = first.id.unwrap();
        withhold::withhold(&pool, row, None).await.unwrap();
        assert_eq!(mark(&pool, plain).await, None);
        let update = crate::purge_late_tests::send_one(
            &app,
            item(user, &external, &plain_raw, "2026-10-01T02:00:00Z"),
        )
        .await;
        assert_eq!(update.id, Some(row));
        assert_eq!(mark(&pool, plain).await.as_deref(), Some("user"));
        assert_eq!(
            ledger(&pool, plain).await,
            vec![("withhold".into(), "user".into())]
        );
    }

    // R43: 更新で時刻が有効な時間帯へ移った位置は、書き換えた後の行で印を見直す
    #[tokio::test]
    async fn st24_settle_update_moving_a_location_into_a_span_marks_it() {
        let pool = testdb::pool().await;
        let user = testdb::user();
        let stay = put_stay(&pool, user, &at("10:00"), &at("11:00")).await;
        let moved = put_event(&pool, user, "c01-location", t(&at("09:00"))).await;
        withhold::withhold(&pool, stay, None).await.unwrap();
        assert_eq!(mark(&pool, moved).await, None);
        let mut tx = pool.begin().await.unwrap();
        sqlx::query(
            "INSERT INTO core.event_version
               (id, event_id, user_id, logical_source, version_no, event_time, content_hash, raw, payload)
             SELECT gen_random_uuid(), e.id, e.user_id, e.logical_source, 1, e.event_time,
                    e.content_hash, e.raw, e.payload
               FROM core.event e WHERE e.id = $1",
        )
        .bind(moved)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query("UPDATE core.event SET event_time = $2 WHERE id = $1")
            .bind(moved)
            .bind(t(&at("10:30")))
            .execute(&mut *tx)
            .await
            .unwrap();
        let (raw, payload): (String, serde_json::Value) =
            sqlx::query_as("SELECT raw, payload FROM core.event WHERE id = $1")
                .bind(moved)
                .fetch_one(&mut *tx)
                .await
                .unwrap();
        let updated: crate::IngestRequest = serde_json::from_value(serde_json::json!({
            "id": moved,
            "user_id": user,
            "logical_source": "c01-location",
            "external_id": "ext-moved",
            "device_id": "test",
            "origin": "collected",
            "event_time": at("10:30"),
            "tz_offset_min": 540,
            "tz_id": "Asia/Tokyo",
            "schema_version": 1,
            "raw": raw,
            "payload": payload,
        }))
        .unwrap();
        withhold::recheck_updated(&mut tx, &updated).await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(mark(&pool, moved).await.as_deref(), Some("user:span"));
    }

    // R44: 1 日の並びの印は、印の API が一緒に扱う行（消した仲間を含む）と同じ集まりから読む
    #[tokio::test]
    async fn st24_settle_day_records_read_the_mark_from_the_whole_fold() {
        let w = World::new().await;
        let at_ = w.at("10:00");
        let p = serde_json::json!({"kind": "foreground", "at": at_, "app_name": "Code", "process_name": "x.exe", "title": "題名"});
        let live = w.put("c02-window", &at_, p.clone(), &p.to_string()).await;
        // 同じ内容ハッシュの、消した行（1 件の印を持つ）
        let gone = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.event
               (id, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
                schema_version, content_hash, raw, payload, external_id, withheld_at, withheld_by)
             SELECT $1, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
                    schema_version, content_hash, raw, payload, $1::text, now(), 'user'
               FROM core.event WHERE id = $2",
        )
        .bind(gone)
        .bind(live)
        .execute(&w.pool)
        .await
        .unwrap();
        sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = 'test' WHERE id = $1")
            .bind(gone)
            .execute(&w.pool)
            .await
            .unwrap();
        let far: chrono::DateTime<chrono::Utc> = "2100-01-01T00:00:00Z".parse().unwrap();
        let rs: Vec<crate::day_records::DayRecord> =
            crate::day_records::read_day(&w.pool, w.user, w.day, far)
                .await
                .unwrap()
                .into_iter()
                .filter(crate::day_records::Norm::is_listed)
                .map(crate::day_records::DayRecord::from)
                .collect();
        let shown = rs.iter().find(|r| r.id == live).expect("読み出しに無い");
        assert!(shown.withheld, "消した仲間の印が読み出しに出ていない");
        assert_eq!(shown.withheld_by.as_deref(), Some("user"));
        // API も同じ集まりを扱う: 外すと消した仲間の印も外れ、件数 1
        assert_eq!(withhold::release(&w.pool, live, None).await.unwrap(), 1);
        assert_eq!(mark(&w.pool, gone).await, None);
    }
}
