// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! マイアクティビティの製品名で論理ソースの種類を入れる（ST38 / design D3）。
//! 回のテンプレートの写し（`isolated()`）で行い、他の試験が足す共有の DB の行に隠れない。
#![allow(clippy::unwrap_used)]

use crate::archive::{myactivity::source_name, worker::ensure_myactivity_source};
use crate::testdb;

/// 製品ごとに論理ソースを足し、（製品, 種類の名前）を返す。
async fn kinds_after_registering(products: &[&str]) -> Vec<(String, String)> {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    let mut got = Vec::new();
    for product in products {
        let name = source_name(product);
        ensure_myactivity_source(&pool, &name, product)
            .await
            .unwrap();
        let kind: String = sqlx::query_scalar(
            "SELECT k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id
              WHERE s.logical_source = $1",
        )
        .bind(&name)
        .fetch_one(&pool)
        .await
        .unwrap();
        got.push(((*product).to_owned(), kind));
    }
    got
}

// Scenario: 書庫の検索・YouTube・Chrome の製品は検索・視聴の履歴に入る
#[tokio::test]
async fn st38_myactivity_search_youtube_chrome_products_are_search_watch() {
    let got = kinds_after_registering(&["検索", "YouTube", "Chrome"]).await;
    assert_eq!(got.len(), 3);
    for (product, kind) in got {
        assert_eq!(kind, "search-watch", "{product}");
    }
}

// Scenario: 書庫で初めて見た製品は未分類に入る
#[tokio::test]
async fn st38_myactivity_first_seen_products_are_unclassified() {
    let got = kinds_after_registering(&["マップ", "ショッピング"]).await;
    assert_eq!(got.len(), 2);
    for (product, kind) in got {
        assert_eq!(kind, "unclassified", "{product}");
    }
}

/// 既にある行（本人が選び直したもの）は、取り込みで戻さない。
#[tokio::test]
async fn st38_myactivity_existing_row_keeps_its_kind() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    let name = source_name("検索");
    ensure_myactivity_source(&pool, &name, "検索")
        .await
        .unwrap();
    sqlx::query(
        "UPDATE core.source SET kind_id = (SELECT id FROM core.data_kind WHERE name = 'location')
          WHERE logical_source = $1",
    )
    .bind(&name)
    .execute(&pool)
    .await
    .unwrap();
    ensure_myactivity_source(&pool, &name, "検索")
        .await
        .unwrap();
    let kind: String = sqlx::query_scalar(
        "SELECT k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id
          WHERE s.logical_source = $1",
    )
    .bind(&name)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(kind, "location");
}
