// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 受け口が受け付けた件数の 1 時間ごとのログと、本文の上限で断った要求のログ（CH35 / design D10（仮））。
//!
//! 記録・生存信号・破棄の報告のどれも届かない時間があっても、サーバが生きていて数えていることが
//! ログで分かるようにする。ログだけの値で、記録ではない（サーバが落ちるとその 1 時間の件数は失われる）。
//! 出すのは件数・経路の型・本文の大きさだけ。本文も資格情報も値を含む経路も出さない（製造準備 A-2）。

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{MatchedPath, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::Response;

/// 件数の行を書く間隔。
pub(crate) const TALLY_PERIOD: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Default)]
struct Counts {
    records: AtomicU64,
    heartbeats: AtomicU64,
    drops: AtomicU64,
    body_too_large: AtomicU64,
}

/// 受け口が受け付けた件数の箱。複製は同じ箱を指す。
#[derive(Clone, Debug, Default)]
pub(crate) struct IngestTally(Arc<Counts>);

/// 箱を空にして取り出した 1 時間ぶんの件数。
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub records: u64,
    pub heartbeats: u64,
    pub drops: u64,
    pub body_too_large: u64,
}

impl IngestTally {
    pub(crate) fn add_records(&self, n: usize) {
        self.0.records.fetch_add(n as u64, Ordering::Relaxed);
    }

    pub(crate) fn add_heartbeats(&self, n: usize) {
        self.0.heartbeats.fetch_add(n as u64, Ordering::Relaxed);
    }

    pub(crate) fn add_drops(&self, n: usize) {
        self.0.drops.fetch_add(n as u64, Ordering::Relaxed);
    }

    fn add_body_too_large(&self) {
        self.0.body_too_large.fetch_add(1, Ordering::Relaxed);
    }

    /// 4 つの件数を取り出して 0 に戻す。
    pub(crate) fn take(&self) -> Snapshot {
        Snapshot {
            records: self.0.records.swap(0, Ordering::Relaxed),
            heartbeats: self.0.heartbeats.swap(0, Ordering::Relaxed),
            drops: self.0.drops.swap(0, Ordering::Relaxed),
            body_too_large: self.0.body_too_large.swap(0, Ordering::Relaxed),
        }
    }
}

/// 1 時間ごとの仕事の持ち手。drop すると仕事が止まる。
pub(crate) struct HourlyJob(tokio::task::JoinHandle<()>);

impl Drop for HourlyJob {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// 1 時間ごとに件数の行を書いて箱を 0 に戻す仕事を起こす。最初の行は起こしてから 1 時間後。
pub(crate) fn spawn_hourly(tally: IngestTally) -> HourlyJob {
    // 起点は起こした時点で決める（仕事の最初の実行を待たない）
    let first = tokio::time::Instant::now() + TALLY_PERIOD;
    HourlyJob(tokio::spawn(async move {
        let mut tick = tokio::time::interval_at(first, TALLY_PERIOD);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            let s = tally.take();
            tracing::info!(
                kind = "ingest_hourly",
                records_accepted = s.records,
                heartbeats_accepted = s.heartbeats,
                drops_accepted = s.drops,
                body_too_large = s.body_too_large,
                "1 時間に受け付けた件数"
            );
        }
    }))
}

/// 答えが 413 のとき、経路の型（`MatchedPath`）と `Content-Length` だけをログに書き、件数に 1 足す。
/// 上限の値も答えも変えない。本文・ヘッダの値・経路に入る値は読まない。
pub(crate) async fn log_body_too_large(
    State(tally): State<IngestTally>,
    req: Request,
    next: Next,
) -> Response {
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map(|m| m.as_str().to_owned());
    // 数として読めたときだけ出す（読めない文字列をそのままログに通さない）
    let length = req
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let res = next.run(req).await;
    if res.status() == StatusCode::PAYLOAD_TOO_LARGE {
        tally.add_body_too_large();
        let route = route.as_deref().unwrap_or("unknown");
        match length {
            Some(n) => tracing::info!(
                kind = "body_too_large",
                matched_route = route,
                body_content_length = n,
                "本文の上限で断った"
            ),
            None => tracing::info!(
                kind = "body_too_large",
                matched_route = route,
                body_content_length = "unknown",
                "本文の上限で断った"
            ),
        }
    }
    res
}
