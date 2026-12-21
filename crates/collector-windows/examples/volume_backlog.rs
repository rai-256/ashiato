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
        // D8: 大部分は中央値、5% は 95 パーセンタイル、1 日 1 件は最大値。
        let target_bytes = if n % 1_440 == 0 {
            max_bytes
        } else if n % 20 == 0 {
            p95_bytes
        } else {
            p50_bytes
        };
        let mut title = format!("row-{n:05} ");
        while serde_json::to_string(&IngestRequest::of(
            &payload,
            user_id,
            &device_id,
            at,
            &zone,
        )?)?
        .len()
            < target_bytes
        {
            title.push('x');
            payload.title = Some(title.clone());
        }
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
    // 200 回で流しきれないときも、残りを left に出して止める（呼び手が left > 0 で落とす）
    while !outbox.is_empty() && rounds < 200 {
        rounds += 1;
        sender.flush(&mut outbox, &transport, Some(version), &mut |_| {})?;
        if transport.statuses.borrow().get(&413).copied().unwrap_or(0) > 0 {
            break;
        }
    }
    let statuses = transport.statuses.borrow();
    let refused = statuses.get(&413).copied().unwrap_or(0);
    let sent = total - outbox.len();
    writeln!(std::io::stdout(), "device={device_id} sent={sent} 413={refused} left={}", outbox.len())?;
    Ok(())
}
