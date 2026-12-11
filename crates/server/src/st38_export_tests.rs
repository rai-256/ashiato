// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 種類・欄の種類・宣言・承認が全記録の書き出しに入る（ST38 / design D11）。
//! 書き出しは全利用者を 1 つのファイルに書くので、確かめるのは**この試験の衛星の行だけ**。
#![allow(clippy::unwrap_used)]

use serde_json::Value;
use uuid::Uuid;

use crate::export_file_tests::{export_once, scan};
use crate::testdb;

const NIL: Uuid = Uuid::nil();

// Scenario: 種類と承認は全記録の書き出しに入る
#[tokio::test]
async fn st38_export_includes_kinds_fields_declarations_and_approvals() {
    // db-ok: 書き出しは共有の DB の全行を読む。この試験は自分の衛星の行だけを確かめる
    let pool = testdb::pool().await;
    let tag = &Uuid::new_v4().simple().to_string()[..8];
    let sat = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO core.satellite (id, identifier, name, registered_at) VALUES ($1, $2, $3, now())",
    )
    .bind(sat)
    .bind(format!("dev.t{tag}.trip"))
    .bind("旅行メモ")
    .execute(&pool)
    .await
    .unwrap();
    for table in ["satellite_declaration", "satellite_approval"] {
        let time_col = if table == "satellite_declaration" {
            "declared_at"
        } else {
            "granted_at"
        };
        sqlx::query(&format!(
            "INSERT INTO core.{table} (id, user_id, satellite_id, kind_id, direction, {time_col})
             SELECT gen_random_uuid(), $1, $2, k.id, 'read', now() FROM core.data_kind k WHERE k.name = 'location'"
        ))
        .bind(NIL)
        .bind(sat)
        .execute(&pool)
        .await
        .unwrap();
    }
    let location: i16 = sqlx::query_scalar("SELECT id FROM core.data_kind WHERE name = 'location'")
        .fetch_one(&pool)
        .await
        .unwrap();

    let (_tmp, path) = export_once(&pool).await;

    let kinds = scan(&path, "kinds.jsonl", "");
    assert_eq!(kinds.len(), 17, "種類は 17 行: {kinds:?}");
    assert!(kinds
        .iter()
        .any(|k| k["name"] == "location" && k["id"] == i64::from(location)));
    assert!(
        !scan(&path, "kind_fields.jsonl", "").is_empty(),
        "欄の種類の行が無い"
    );

    let sat_id = sat.to_string();
    let decls: Vec<Value> = scan(&path, "satellite_declarations.jsonl", &sat_id);
    assert_eq!(decls.len(), 1, "宣言の行: {decls:?}");
    assert_eq!(decls[0]["kind_id"], i64::from(location));
    assert_eq!(decls[0]["direction"], "read");
    let approvals: Vec<Value> = scan(&path, "satellite_approvals.jsonl", &sat_id);
    assert_eq!(approvals.len(), 1, "承認の行: {approvals:?}");
    assert_eq!(approvals[0]["kind_id"], i64::from(location));
    assert_eq!(approvals[0]["direction"], "read");
    assert!(approvals[0]["revoked_at"].is_null());

    // 論理ソースのファイルの各行が種類を持つ
    let sources = scan(&path, "sources.jsonl", "");
    assert!(!sources.is_empty());
    assert!(
        sources
            .iter()
            .all(|r| r["kind_id"].is_i64() && r["kind"].is_string()),
        "種類の無い論理ソースの行がある"
    );
    // 「承認の印」は書き出さない
    assert!(!crate::export::CATALOG
        .iter()
        .any(|(t, c)| *t == "initial_approval_applied"
            && matches!(c, crate::export::Class::Include { .. })));
}
