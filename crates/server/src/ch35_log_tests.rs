// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 1 時間ごとの件数の行と、本文の上限で断った要求の行（CH35 Task 5 / design D10（仮））。
//! 行は tracing の購読者で捕まえて読む。時間は `tokio::time::pause` で進める（壁時計は読まない）。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use tower::ServiceExt as _;

use super::*;
use crate::api_tests::{ev, hb};
use crate::drops_tests::report;
use crate::ingest_tally::{spawn_hourly, IngestTally, TALLY_PERIOD};
use crate::testdb;

const TOKEN: &str = "test-token-0123456789abcdef";

#[derive(Clone, Default)]
struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Captured {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }

    /// 種別が `kind` の行だけ。
    fn lines_of(&self, kind: &str) -> Vec<String> {
        let want = format!("kind=\"{kind}\"");
        self.text()
            .lines()
            .filter(|l| l.contains(&want))
            .map(str::to_owned)
            .collect()
    }
}

/// この試験のスレッドだけで行を捕まえる（`guard` を落とすまで）。
fn capture() -> (Captured, tracing::subscriber::DefaultGuard) {
    let captured = Captured::default();
    let sink = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || sink.clone())
        .with_ansi(false)
        .without_time()
        .finish();
    (captured, tracing::subscriber::set_default(subscriber))
}

async fn send(app: &App, uri: &str, body: serde_json::Value) -> StatusCode {
    let req = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    router(app.clone()).oneshot(req).await.unwrap().status()
}

/// 1 時間ぶん時計を進め、仕事が行を書く機会を渡す。
async fn one_hour_passes() {
    tokio::time::advance(TALLY_PERIOD + std::time::Duration::from_secs(1)).await;
    for _ in 0..5 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn ch35_log_hourly_row_is_written_even_without_requests() {
    // Scenario: 要求が無い 1 時間も件数の行が書かれる
    let (captured, _guard) = capture();
    tokio::time::pause();
    let _job = spawn_hourly(IngestTally::default());
    // 起動から 1 時間たつまでは書かない
    tokio::time::advance(TALLY_PERIOD.saturating_sub(std::time::Duration::from_secs(1))).await;
    tokio::task::yield_now().await;
    assert!(captured.lines_of("ingest_hourly").is_empty());

    one_hour_passes().await;
    let rows = captured.lines_of("ingest_hourly");
    assert_eq!(rows.len(), 1, "{rows:?}");
    for f in [
        "records_accepted=0",
        "heartbeats_accepted=0",
        "drops_accepted=0",
        "body_too_large=0",
    ] {
        assert!(rows[0].contains(f), "{f} が無い: {}", rows[0]);
    }
}

#[tokio::test]
async fn ch35_log_hourly_row_shows_accepted_counts() {
    // Scenario: 受け付けた件数が 1 時間の行に出る
    let app = App::for_test(testdb::pool().await, TOKEN);
    let user = testdb::user();
    let source = testdb::source(&app.pool, "ch35log", 21_600).await;
    let events = serde_json::json!([
        ev(
            &source,
            user,
            "2026-03-01T01:00:00Z",
            "Asia/Tokyo",
            r#"{"a":1}"#
        ),
        ev(
            &source,
            user,
            "2026-03-01T01:01:00Z",
            "Asia/Tokyo",
            r#"{"a":2}"#
        ),
        ev(
            &source,
            user,
            "2026-03-01T01:02:00Z",
            "Asia/Tokyo",
            r#"{"a":3}"#
        ),
    ]);
    assert_eq!(send(&app, "/ingest", events).await, StatusCode::OK);
    let beats = serde_json::json!([
        hb(&source, user, "2026-03-01T01:00:00Z"),
        hb(&source, user, "2026-03-01T01:05:00Z"),
    ]);
    assert_eq!(send(&app, "/heartbeat", beats).await, StatusCode::OK);
    // 破棄の報告は受け付けた 1 件だけを数える（登録簿に無いソースは断る。review/code.md R23）
    let drops = serde_json::json!([
        report(&source, user, "2026-03-01", &[(1, 60)]),
        report("no-such-source", user, "2026-03-01", &[(1, 60)]),
    ]);
    assert_eq!(send(&app, "/drops", drops).await, StatusCode::OK);

    // DB を使う要求のあとで時計を止める（止めた時計では接続の待ちが進んでしまう）
    let (captured, _guard) = capture();
    tokio::time::pause();
    let _job = spawn_hourly(app.tally.clone());
    one_hour_passes().await;
    let rows = captured.lines_of("ingest_hourly");
    assert_eq!(rows.len(), 1, "{rows:?}");
    for f in [
        "records_accepted=3",
        "heartbeats_accepted=2",
        "drops_accepted=1",
    ] {
        assert!(rows[0].contains(f), "{f} が無い: {}", rows[0]);
    }

    // 行を書いたあとは 0 に戻る
    one_hour_passes().await;
    let rows = captured.lines_of("ingest_hourly");
    assert_eq!(rows.len(), 2);
    assert!(
        rows[1].contains("records_accepted=0")
            && rows[1].contains("heartbeats_accepted=0")
            && rows[1].contains("drops_accepted=0")
    );
}

const THREE_MB: usize = 3 * 1024 * 1024;
const MARKER: &str = "ch35-secret-marker-7f3a";

/// 上限を超える 3 MB の本文の記録の要求を、資格情報つきで `/ingest` に送る。返すのは (答え, 送った大きさ)。
async fn send_oversize(app: &App, source: &str) -> (StatusCode, usize) {
    let filler = MARKER.repeat(THREE_MB / MARKER.len() + 1);
    let body = serde_json::json!([ev(
        source,
        testdb::user(),
        "2026-03-01T01:00:00Z",
        "Asia/Tokyo",
        &filler
    )])
    .to_string();
    let len = body.len();
    assert!(len > ingest::INGEST_BODY_LIMIT_BYTES);
    let req = Request::builder()
        .method(Method::POST)
        .uri("/ingest")
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CONTENT_LENGTH, len)
        .body(Body::from(body))
        .unwrap();
    (
        router(app.clone()).oneshot(req).await.unwrap().status(),
        len,
    )
}

#[tokio::test]
async fn ch35_log_body_refusal_is_logged_with_route_and_size() {
    // Scenario: 本文の上限で断った要求が経路と大きさで残る
    let app = App::for_test(testdb::pool().await, TOKEN);
    let source = testdb::source(&app.pool, "ch35big", 21_600).await;
    let (captured, _guard) = capture();
    let (status, len) = send_oversize(&app, &source).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let rows = captured.lines_of("body_too_large");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("matched_route=\"/ingest\""), "{}", rows[0]);
    assert!(
        rows[0].contains(&format!("body_content_length={len}")),
        "{}",
        rows[0]
    );
    // 1 時間の行にも数えられる
    assert_eq!(app.tally.take().body_too_large, 1);
}

#[tokio::test]
async fn ch35_log_body_refusal_log_has_no_body_or_credential() {
    // Scenario: 本文の上限で断った要求のログに本文も資格情報も含まれない
    let app = App::for_test(testdb::pool().await, TOKEN);
    let source = testdb::source(&app.pool, "ch35priv", 21_600).await;
    let (captured, _guard) = capture();
    let (status, _) = send_oversize(&app, &source).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let all = captured.text();
    assert!(!all.is_empty());
    assert!(!all.contains(MARKER), "本文の文字の並びがログにある");
    assert!(!all.contains(TOKEN), "資格情報がログにある");
}

#[tokio::test]
async fn ch35_log_body_oversize_ingest_is_still_413_and_stores_nothing() {
    // Scenario: 本文の上限を超えた記録の要求は今までどおり 413 で断られる
    let app = App::for_test(testdb::pool().await, TOKEN);
    let source = testdb::source(&app.pool, "ch35413", 21_600).await;
    let (status, _) = send_oversize(&app, &source).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM core.event WHERE logical_source = $1")
        .bind(&source)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
}
