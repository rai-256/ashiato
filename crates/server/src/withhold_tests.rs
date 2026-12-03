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
            other @ withhold::WithholdError::NotFound => panic!("{other:?}"),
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
        withhold::release(&pool, first, None).await.unwrap();
        assert_eq!(mark(&pool, shared).await.as_deref(), Some("user:span"));
        assert_eq!(mark(&pool, only_first).await, None);
    }
}
