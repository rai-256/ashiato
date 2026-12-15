// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星が読んだ台帳が全記録の書き出しに入る（ST45 / design D20）。
//! 書き出しは全利用者を 1 つのファイルに書くので、確かめるのは**この試験の衛星の行だけ**。
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use serde_json::Value;
use uuid::Uuid;

use crate::export_file_tests::{export_once, scan, text};
use crate::testdb;

async fn read_request(pool: &sqlx::PgPool, sat: Uuid, result: &str, returned: i32) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO core.satellite_read_request
           (user_id, at, satellite_id, credential_id, result, returned, server_version)
         VALUES ($1, now(), $2, $3, $4, $5, 'test') RETURNING seq",
    )
    .bind(Uuid::nil())
    .bind(sat)
    .bind(Uuid::new_v4())
    .bind(result)
    .bind(returned)
    .fetch_one(pool)
    .await
    .unwrap()
}

// Scenario: 書き出しに 2 つの台帳のファイルが全列で入る
#[tokio::test]
async fn st45_export_includes_both_ledger_files_with_all_columns() {
    // db-ok: 書き出しは共有の DB の全行を読む。この試験は自分の衛星の行だけを確かめる
    let pool = testdb::pool().await;
    let sat = Uuid::new_v4();
    let ok = read_request(&pool, sat, "ok", 2).await;
    for ord in 0..2 {
        sqlx::query(
            "INSERT INTO core.satellite_read_record
               (request_seq, user_id, ord, event_id, content_hash, repr_sha256, removed)
             VALUES ($1, $2, $3, gen_random_uuid(), 'h', repeat('a', 64), '[]'::jsonb)",
        )
        .bind(ok)
        .bind(Uuid::nil())
        .bind(ord)
        .execute(&pool)
        .await
        .unwrap();
    }
    let denied = read_request(&pool, sat, "not_approved", 0).await;

    let (_tmp, path) = export_once(&pool).await;

    let sat_id = sat.to_string();
    let requests: Vec<Value> = scan(&path, "satellite_read_requests.jsonl", &sat_id);
    assert_eq!(requests.len(), 2, "リクエストの行: {requests:?}");
    let seqs: BTreeSet<i64> = requests
        .iter()
        .map(|r| r["seq"].as_i64().unwrap())
        .collect();
    assert_eq!(seqs, BTreeSet::from([ok, denied]));
    let records: Vec<Value> = scan(&path, "satellite_read_records.jsonl", "")
        .into_iter()
        .filter(|r| r["request_seq"].as_i64() == Some(ok))
        .collect();
    assert_eq!(records.len(), 2, "記録の行: {records:?}");

    // 行の欄は台帳の表の列とちょうど一致する
    for (table, rows) in [
        ("satellite_read_request", &requests),
        ("satellite_read_record", &records),
    ] {
        let mut cols: Vec<String> = sqlx::query_scalar(
            "SELECT column_name::text FROM information_schema.columns
              WHERE table_schema = 'core' AND table_name = $1",
        )
        .bind(table)
        .fetch_all(&pool)
        .await
        .unwrap();
        cols.sort();
        let mut keys: Vec<String> = rows[0].as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, cols, "{table} の欄が表の列と一致しない");
    }

    // 説明書の「入るもの」に 2 つのファイルの名前がある
    let readme = text(&path, "README.txt");
    for name in [
        "satellite_read_requests.jsonl",
        "satellite_read_records.jsonl",
    ] {
        assert!(readme.contains(name), "説明書に {name} が無い");
    }
}
