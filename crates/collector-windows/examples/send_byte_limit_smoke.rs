// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! `tools/smoke.sh` 用の台本（CH34）。引数は `<送り先の URL> <合言葉>`。
//!
//! 一時の置き場に PC の未送信を 2.5 MB ぶん積む。340 KB 前後の「消えた」記録 7 件（1000 件ずつ。前の版が積んだ形）と、
//! 1 KB 前後の前景の窓の記録。本物の `HttpTransport` と `Sender::ingest()` で、`GET /contract` の版を確かめてから
//! 未送信が空になるまで（上限 100 回）送る。413 が 1 度でもある・空にならないときは rc=1。
//! 標準出力には `<端末識別子> <積んだ件数>` を 1 行だけ出す。
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write as _;

use ashiato_collector_windows::config::Zone;
use ashiato_collector_windows::contract::{IngestRequest, RecordKind, WindowPayload};
use ashiato_collector_windows::history::contract::Visit;
use ashiato_collector_windows::history::fetch::VanishedVisit;
use ashiato_collector_windows::history::locate::Browser;
use ashiato_collector_windows::outbox::Outbox;
use ashiato_collector_windows::sender::{
    read_contract_answer, ContractAnswer, HttpTransport, Reply, Sender, Transport,
};

const TARGET_BYTES: usize = 2_500_000;
const VANISHED_RECORDS: usize = 7;
const VANISHED_PER_OLD_RECORD: usize = 1000;
const MAX_ROUNDS: usize = 100;

/// 要求ごとの状態符号を数える。
#[derive(Debug)]
struct Counting {
    inner: HttpTransport,
    statuses: RefCell<BTreeMap<u16, usize>>,
}

impl Transport for Counting {
    fn post(&self, path: &str, body: &str, contract_version: u32) -> anyhow::Result<Reply> {
        let reply = self.inner.post(path, body, contract_version)?;
        *self.statuses.borrow_mut().entry(reply.status).or_default() += 1;
        Ok(reply)
    }

    fn get(&self, path: &str) -> anyhow::Result<Reply> {
        self.inner.get(path)
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    anyhow::ensure!(args.len() == 2, "引数は <送り先の URL> <合言葉>");
    let (base_url, token) = (&args[0], &args[1]);

    let state = tempfile::TempDir::new()?;
    let device_id = format!("ch34-smoke-{}", uuid::Uuid::new_v4().simple());
    let user_id = uuid::Uuid::nil();
    let zone = Zone {
        id: "Asia/Tokyo".into(),
        offset_min: 540,
    };
    let mut outbox: Outbox<IngestRequest> = Outbox::open(state.path().join("outbox.jsonl"))?;

    let now = chrono::Utc::now();
    let mut rows: Vec<IngestRequest> = Vec::new();
    let mut bytes = 0usize;
    for r in 0..VANISHED_RECORDS {
        let items: Vec<VanishedVisit> = (0..VANISHED_PER_OLD_RECORD)
            .map(|i| VanishedVisit {
                external_id: format!("v1:visit:{:064x}", r * VANISHED_PER_OLD_RECORD + i),
                age_days: 91,
                foreign: false,
                table_recreated: false,
                profile_gone: false,
            })
            .collect();
        let visit = Visit::vanished(Browser::Chrome, "Default", now, items)?;
        rows.push(IngestRequest::of_visit(
            &visit, user_id, &device_id, now, &zone,
        )?);
    }
    bytes += rows
        .iter()
        .map(|r| serde_json::to_string(r).map(|s| s.len()))
        .sum::<Result<usize, _>>()?;
    let mut n = 0i64;
    while bytes < TARGET_BYTES {
        let at = now - chrono::Duration::seconds(n + 1);
        let mut p = WindowPayload::new(RecordKind::Foreground, at);
        p.app_name = Some("smoke".into());
        p.title = Some(format!("{n:06} {}", "題".repeat(300)));
        let row = IngestRequest::of(&p, user_id, &device_id, at, &zone)?;
        bytes += serde_json::to_string(&row)?.len();
        rows.push(row);
        n += 1;
    }
    let total = rows.len();
    outbox.add_many(rows)?;

    let transport = Counting {
        inner: HttpTransport::new(base_url, token),
        statuses: RefCell::new(BTreeMap::new()),
    };
    let answer = read_contract_answer(&transport.get("/contract"));
    let ContractAnswer::Version(accepted) = answer else {
        anyhow::bail!("GET /contract の版を読めなかった: {answer:?}");
    };
    let mut sender = Sender::ingest();
    let mut rounds = 0;
    while !outbox.is_empty() && rounds < MAX_ROUNDS {
        rounds += 1;
        sender.flush(&mut outbox, &transport, Some(accepted), &mut |_| {})?;
    }
    let statuses = transport.statuses.borrow().clone();
    writeln!(
        std::io::stderr(),
        "bytes={bytes} rounds={rounds} statuses={statuses:?} left={}",
        outbox.len()
    )?;
    anyhow::ensure!(!statuses.contains_key(&413), "413 が返った: {statuses:?}");
    anyhow::ensure!(
        outbox.is_empty(),
        "未送信が空にならなかった: {}",
        outbox.len()
    );
    writeln!(std::io::stdout(), "{device_id} {total}")?;
    Ok(())
}
