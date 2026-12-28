// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! volumes.env の本物相当の件数を Outbox と Sender に直に流す runtime test。

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write as _;

use ashiato_collector_windows::config::Zone;
use ashiato_collector_windows::contract::{IngestRequest, RecordKind, WindowPayload};
use ashiato_collector_windows::outbox::Outbox;
use ashiato_collector_windows::sender::{
    read_contract_answer, ContractAnswer, HttpTransport, Reply, Sender, Transport,
};

#[derive(Debug)]
struct Counting {
    inner: HttpTransport,
    statuses: RefCell<BTreeMap<u16, usize>>,
}

impl Transport for Counting {
    fn post(&self, path: &str, body: &str, version: u32) -> anyhow::Result<Reply> {
        let reply = self.inner.post(path, body, version)?;
        *self.statuses.borrow_mut().entry(reply.status).or_default() += 1;
        let _ = body;
        Ok(reply)
    }

    fn get(&self, path: &str) -> anyhow::Result<Reply> {
        self.inner.get(path)
    }
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// 溜まりが表す日数（design D8 の 11 日 × 2）。
const BACKLOG_DAYS: usize = 22;

/// n 件目の本文の大きさ。D8: 大部分は中央値、5% は 95 パーセンタイル、1 日に 1 件は最大値。
/// 1 日の件数は溜まりの件数から出す（量を置き換えても混ぜ方が変わらない）。
fn body_bytes(n: usize, rows: usize, p50: usize, p95: usize, max: usize) -> usize {
    if n.is_multiple_of(rows.div_ceil(BACKLOG_DAYS)) {
        max
    } else if n.is_multiple_of(20) {
        p95
    } else {
        p50
    }
}

/// 記録の本文（`raw`）の長さ。統計（`stats.sh`）の 1 件の大きさは `octet_length(raw::text)` で、`core.event.raw` は
/// text（移行 202609092315_raw_text）なので、送った原文の直列化そのままの長さになる。封筒（id・時刻など）と
/// `payload` の写しは数えない（review/code.md R26）。
fn raw_text_len(payload: &WindowPayload) -> anyhow::Result<usize> {
    Ok(serde_json::to_string(payload)?.len())
}

/// 題名を埋めて、本文（`raw`。封筒や `payload` の写しは数えない）の長さを `target` にする。
/// 埋める前から `target` を超えるときはそのままにする。返り値は埋めた後の本文の長さ。
fn fill_title(payload: &mut WindowPayload, head: &str, target: usize) -> anyhow::Result<usize> {
    // 1 文字ずつ足して直列化し直すと、件数 × 大きさの回数だけ直列化し、15 KB × 14,000 件では
    // 流し始める前に何十分もかかった（2026-12-21 の 10.2 の診断）。足りない分を一度に足す
    // （'x' は JSON で 1 バイトのまま。足した後に測り直し、足りなければもう一度足す）
    let mut title = head.to_string();
    payload.title = Some(title.clone());
    let mut last = 0;
    loop {
        let len = raw_text_len(payload)?;
        if len >= target {
            return Ok(len);
        }
        anyhow::ensure!(len > last, "本文が {len} バイトから大きくならない");
        last = len;
        title.push_str(&"x".repeat(target - len));
        payload.title = Some(title.clone());
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    anyhow::ensure!(args.len() == 2, "引数は <送り先の URL> <合言葉>");
    let rows = env_usize("PC_BACKLOG_ROWS", 14_000);
    let p50_bytes = env_usize("PC_BODY_P50_BYTES", 2_000);
    let p95_bytes = env_usize("PC_BODY_P95_BYTES", p50_bytes);
    let max_bytes = env_usize("PC_BODY_MAX_BYTES", p95_bytes);
    let base_url = &args[0];
    let token = &args[1];
    let state = tempfile::TempDir::new()?;
    let device_id = format!("ch46-volume-{}", uuid::Uuid::new_v4().simple());
    let user_id = uuid::Uuid::nil();
    let zone = Zone {
        id: "Asia/Tokyo".into(),
        offset_min: 540,
    };
    let now = chrono::Utc::now();
    let mut records = Vec::with_capacity(rows);
    for n in 0..rows {
        let at = now - chrono::Duration::seconds(n as i64);
        let mut payload = WindowPayload::new(RecordKind::Foreground, at);
        payload.app_name = Some("volume-backlog".into());
        let target_bytes = body_bytes(n, rows, p50_bytes, p95_bytes, max_bytes);
        fill_title(&mut payload, &format!("row-{n:05} "), target_bytes)?;
        records.push(IngestRequest::of(&payload, user_id, &device_id, at, &zone)?);
    }
    let total = records.len();
    let mut outbox: Outbox<IngestRequest> = Outbox::open(state.path().join("outbox.jsonl"))?;
    outbox.add_many(records)?;
    let transport = Counting {
        inner: HttpTransport::new(base_url, token),
        statuses: RefCell::new(BTreeMap::new()),
    };
    let answer = read_contract_answer(&transport.get("/contract"));
    let ContractAnswer::Version(version) = answer else {
        anyhow::bail!("GET /contract の版を読めなかった: {answer:?}");
    };
    let mut sender = Sender::ingest();
    let mut rounds = 0;
    // 413 が 1 つでも返ったら、その時点で止めて結果の行を出す（判定は 413 が 0 であること。
    // 流しきるまで待つと、束が上限を超える版では 1 時間を超えても終わらない。CH46 10.2）。
    // 件数の分の回数（1 回 200 件）に余り 200 回を足しても流しきれないときは、残りを left に出して止める
    // （呼び手が left > 0 で落とす。回数を固定にすると、本物の量では流しきる前に止まる）
    let max_rounds = total.div_ceil(200) + 200;
    while !outbox.is_empty() && rounds < max_rounds {
        rounds += 1;
        sender.flush(&mut outbox, &transport, Some(version), &mut |_| {})?;
        if transport.statuses.borrow().get(&413).copied().unwrap_or(0) > 0 {
            break;
        }
    }
    let statuses = transport.statuses.borrow();
    let refused = statuses.get(&413).copied().unwrap_or(0);
    let sent = total - outbox.len();
    writeln!(
        std::io::stdout(),
        "device={device_id} sent={sent} 413={refused} left={}",
        outbox.len()
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_body_appears_once_a_day_for_any_volume() {
        // 本人の決めた「最大の途切れ 11 日の 2 倍」（Q6・design D8）。値そのものを固定する（review/code.md R10）
        assert_eq!(BACKLOG_DAYS, 11 * 2, "溜まりの日数は 11 日 × 2");
        for rows in [14_000, 160_000, 290_000] {
            let max = (0..rows)
                .filter(|&n| body_bytes(n, rows, 1, 2, 3) == 3)
                .count();
            assert_eq!(max, 22, "rows={rows}");
        }
    }

    #[test]
    fn body_size_is_the_raw_text_the_stats_count() {
        // 統計の物差し（octet_length(raw::text)）で、封筒や payload の写しを数えない（review/code.md R26）
        let at = chrono::Utc::now();
        for target in [450, 980, 15_000, 170_000] {
            let mut payload = WindowPayload::new(RecordKind::Foreground, at);
            payload.app_name = Some("volume-backlog".into());
            let len = fill_title(&mut payload, "row-00001 ", target).unwrap();
            assert_eq!(len, target, "target={target}");
            let request = IngestRequest::of(
                &payload,
                uuid::Uuid::nil(),
                "d",
                at,
                &Zone {
                    id: "Asia/Tokyo".into(),
                    offset_min: 540,
                },
            )
            .unwrap();
            assert_eq!(request.raw.len(), target, "送る raw が本文の大きさ");
            // 送る 1 件は raw と payload の 2 回と封筒を持つので本文より大きい（前の物差しはこちらを当てていた）
            let sent = serde_json::to_string(&request).unwrap().len();
            assert!(sent > 2 * target, "target={target} sent={sent}");
        }
    }
}
