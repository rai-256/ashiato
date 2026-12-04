// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! マイアクティビティの製品名で論理ソースの種類を入れる（ST38 / design D3）。
//! 書庫を置いて取り込ませ、回のテンプレートの写し（`isolated()`）で見る。
//! 他の試験が足す共有の DB の行に隠れない。
#![allow(clippy::unwrap_used)]

use crate::archive::classify::KnownKind::MyActivity;
use crate::archive::myactivity::source_name;
use crate::archive_flow_tests::{myactivity, Inbox};
use crate::testdb;

/// 製品を 1 つの書庫の 1 ファイルに混ぜて取り込み、（製品, 種類の名前）を返す。
/// **混ぜる**のは、YouTube だけのファイルは視聴・検索の道へ行き（見分け D2）、
/// 製品の道（`c03-myactivity-youtube`）へ入るのは混ざったファイルの YouTube の項目だけだから。
async fn kinds_after_ingesting(products: &[&str]) -> Vec<(String, String)> {
    let db = testdb::isolated().await;
    let inbox = Inbox::on("st38-myactivity", db.pool().await).await;
    let rows: Vec<String> = products
        .iter()
        .map(|product| {
            let one = myactivity(product);
            one[1..one.len() - 1].to_owned()
        })
        .collect();
    let body = format!("[{}]", rows.join(","));
    inbox.confirm(MyActivity, body.as_bytes()).await;
    inbox.put(
        "takeout-20260912T000000Z-001.zip",
        &[("Takeout/My Activity/活動.json", body.as_bytes())],
    );
    let names: Vec<String> = products.iter().map(|p| source_name(p)).collect();
    inbox.spawn(true);
    for name in &names {
        inbox
            .until(
                &format!("マイアクティビティが格納されない {name}"),
                || async { inbox.events(name).await == 1 },
            )
            .await;
    }
    let mut got = Vec::new();
    for (product, name) in products.iter().zip(&names) {
        let kind: String = sqlx::query_scalar(
            "SELECT k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id
              WHERE s.logical_source = $1",
        )
        .bind(name)
        .fetch_one(&inbox.pool)
        .await
        .unwrap();
        got.push(((*product).to_owned(), kind));
    }
    got
}

// Scenario: 書庫の検索・YouTube・Chrome の製品は検索・視聴の履歴に入る
#[tokio::test]
async fn st38_myactivity_search_youtube_chrome_products_are_search_watch() {
    let got = kinds_after_ingesting(&["検索", "YouTube", "Chrome"]).await;
    assert_eq!(got.len(), 3);
    for (product, kind) in got {
        assert_eq!(kind, "search-watch", "{product}");
    }
}

// Scenario: 書庫で初めて見た製品は未分類に入る
#[tokio::test]
async fn st38_myactivity_first_seen_products_are_unclassified() {
    let got = kinds_after_ingesting(&["マップ", "ショッピング"]).await;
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
    crate::archive::worker::ensure_myactivity_source(&pool, &name, "検索")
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
    crate::archive::worker::ensure_myactivity_source(&pool, &name, "検索")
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

/// 製品名の一覧は spec（data-sensitivity「マイアクティビティの製品は製品名で種類が決まり…」）の 5 つで、
/// 取り込み（`SEARCH_WATCH_PRODUCTS`）と移行（`satellite_kinds` の `IN (…)`）の 2 か所が同じ（R4）。
/// 片方だけを狭めても広げても落ちる。
#[test]
fn st38_myactivity_product_list_matches_spec_and_migration() {
    use crate::archive::worker::SEARCH_WATCH_PRODUCTS;
    let spec: [&str; 5] = ["YouTube", "検索", "Search", "Google 検索", "Chrome"];
    let mut ingest: Vec<&str> = SEARCH_WATCH_PRODUCTS.to_vec();
    ingest.sort_unstable();
    let mut want: Vec<&str> = spec.to_vec();
    want.sort_unstable();
    assert_eq!(ingest, want, "取り込みの一覧が spec の 5 つと違う");

    let sql = include_str!("../../../migrations/202612031200_satellite_kinds.sql");
    let line = sql
        .lines()
        .find(|l| l.contains("length('マイアクティビティ: ') + 1) IN ("))
        .expect("移行に製品名の一覧の行が無い");
    let inside = &line[line.find("IN (").unwrap() + 4..line.rfind(')').unwrap()];
    let mut migration: Vec<&str> = inside
        .split(',')
        .map(|p| p.trim().trim_matches('\''))
        .collect();
    migration.sort_unstable();
    assert_eq!(migration, want, "移行の一覧が spec の 5 つと違う");
}
