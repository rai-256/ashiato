// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 止める時間（issue #612）を、組み立てた `Runtime` で確かめる。
use super::*;
use std::cell::Cell;

type Spans = Vec<(i64, i64)>;

/// `GET /pauses` を持つサーバ。圏外と前の版（404）を再現する。時刻は `t(0)` からの秒。
#[derive(Debug, Default)]
struct PauseServer {
    inner: AcceptAll,
    now: Cell<i64>,
    down: Cell<bool>,
    old: Cell<bool>,
    spans: RefCell<Spans>,
    /// PC が最後に受け取った答え
    known: RefCell<Spans>,
    paths: RefCell<Vec<String>>,
    /// `GET /contract` が名乗る系統
    channel: Cell<Option<&'static str>>,
    /// `GET /pauses` にだけ「何も止めていない」と答える（取り込みの側と食い違う）
    hides: Cell<bool>,
    /// 実際に入れた履歴の訪問の番号。**止めた時間の訪問は、本物と同じに `accepted: true, id: null` と答えて入れない**
    stored_visits: RefCell<Vec<i64>>,
}

impl Transport for PauseServer {
    fn get(&self, path: &str) -> anyhow::Result<Reply> {
        anyhow::ensure!(!self.down.get(), "到達できない");
        self.paths.borrow_mut().push(path.into());
        if !path.starts_with("/pauses") {
            let mut reply = self.inner.get(path)?;
            if let Some(channel) = self.channel.get() {
                reply
                    .headers
                    .insert("Ashiato-Channel".into(), channel.into());
            }
            return Ok(reply);
        }
        if self.old.get() {
            return Ok(Reply {
                status: 404,
                body: String::new(),
                headers: Default::default(),
            });
        }
        *self.known.borrow_mut() = self.spans.borrow().clone();
        let spans: Vec<_> = self
            .spans
            .borrow()
            .iter()
            .filter(|_| !self.hides.get())
            .map(|(s, e)| serde_json::json!({"start_at": t(*s), "end_at": t(*e)}))
            .collect();
        Ok(Reply {
            status: 200,
            body: serde_json::json!({"now": t(self.now.get()), "kinds": [
                {"kind": "pc_window", "spans": spans}, {"kind": "pc_browser", "spans": spans}],
                "open": []})
            .to_string(),
            headers: Default::default(),
        })
    }

    fn post(&self, path: &str, body: &str, version: u32) -> anyhow::Result<Reply> {
        anyhow::ensure!(!self.down.get(), "到達できない");
        self.paths.borrow_mut().push(path.into());
        let mut reply = self.inner.post(path, body, version)?;
        if path == "/ingest" {
            let records: Vec<serde_json::Value> = serde_json::from_str(body)?;
            let mut results: Vec<serde_json::Value> = serde_json::from_str(&reply.body)?;
            for (record, result) in records.iter().zip(&mut results) {
                if record["payload"]["kind"] != "visit" {
                    continue;
                }
                if inside(&self.spans.borrow(), secs(&record["event_time"])) {
                    result["id"] = serde_json::Value::Null;
                } else {
                    let id = record["payload"]["visit_id"].as_i64().unwrap();
                    self.stored_visits.borrow_mut().push(id);
                }
            }
            reply.body = serde_json::to_string(&results)?;
        }
        Ok(reply)
    }
}

/// 読んだ回数を数える OS。
#[derive(Debug)]
struct Counting {
    inner: FakeSource,
    reads: usize,
}

impl Source for Counting {
    fn observe(&mut self, at: DateTime<Utc>) -> Observation {
        self.reads += 1;
        self.inner.observe(at)
    }
    fn boot_time(&self) -> Option<DateTime<Utc>> {
        None
    }
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n) as i64
    }
}

fn secs(v: &serde_json::Value) -> i64 {
    (DateTime::parse_from_rfc3339(v.as_str().unwrap())
        .unwrap()
        .with_timezone(&Utc)
        - t(0))
    .num_seconds()
}

fn inside(spans: &Spans, at: i64) -> bool {
    spans.iter().any(|(s, e)| *s <= at && at < *e)
}

/// 停止・早めの再開・圏外・再起動・スリープ・離席・窓の切り替えを乱数で混ぜ、見回りごとに次を確かめる。
///
/// - 止めていると知っている間は、窓を 1 回も読まない。知っている停止の時間の記録を溜めない
/// - 眠っていた記録は、本当に止めていた時間に収まる時だけ消える（早めの再開をまだ知らないだけなら残る）
/// - 止めていない間は必ず読み、いま前にある窓の記録が、最後の再開より後に在る（再開した時の 1 件も、記録を失わない事も）
// Scenario: 止めた時間の窓は積まれず、再開した時に前の窓が 1 件積まれる
#[test]
fn pause_window_random_timelines() {
    let mut resumed_without_switch = 0;
    let mut slept = 0;
    for seed in 1..=60_u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let (cfg, _tmp) = cfg();
        let server = PauseServer::default();
        let reference = FixedReference::new(t(0));
        let mut src = Counting {
            inner: FakeSource::new("app0"),
            reads: 0,
        };
        let engine = || Engine::new(Exclusions::default());
        let mut rt = runtime(&cfg, engine(), &server, &reference);
        rt.start_at(&src, t(0), t(0));
        let mut now = 0;
        // (時刻, 記録) を、サーバが受けた分と手元の分の両方から集める
        let all = |rt: &Runtime, server: &PauseServer| -> Vec<serde_json::Value> {
            sent(&server.inner, "/ingest")
                .into_iter()
                .chain(
                    rt.events
                        .snapshot()
                        .iter()
                        .map(|r| serde_json::to_value(r).unwrap()),
                )
                .filter(|r| r["payload"]["kind"] != "clock-skew")
                .collect()
        };
        let mut first = true;
        let mut last_tick = None;
        for step in 0..60 {
            now += [1, 7, 60, 90, 299, 300, 301, 700][rng.below(8) as usize];
            server.now.set(now);
            match rng.below(12) {
                0 | 1 => {
                    let s = now + rng.below(3) * 200;
                    let e = s + 1 + rng.below(1500);
                    let mut v = server.spans.borrow_mut();
                    // 重なりはサーバがつなぐので、離れた分だけを足す
                    if v.iter().all(|(a, b)| e < *a || *b < s) {
                        v.push((s, e));
                        v.sort_unstable();
                    }
                }
                2 => {
                    // 早めの再開・予定の取り消し
                    let mut v = server.spans.borrow_mut();
                    if let Some(last) = v.pop() {
                        if last.1 <= now {
                            v.push(last);
                        } else if last.0 < now {
                            v.push((last.0, now));
                        }
                    }
                }
                3 => server.down.set(rng.below(2) == 0),
                4 => {
                    if rng.below(2) == 0 {
                        rt.stop_at(t(now));
                    }
                    drop(rt);
                    rt = runtime(&cfg, engine(), &server, &reference);
                    rt.start_at(&src, t(now), t(now));
                    first = true;
                    last_tick = None;
                }
                5 | 6 => src.inner.app = format!("app{}", rng.below(3)),
                7 => src.inner.idle_sec = Some(rng.below(2) * (300 + rng.below(3000))),
                _ => {}
            }
            // 起動した直後と、眠りから覚めた見回りは、読む前に聞く
            let woke = last_tick.is_some_and(|from| now - from >= SUSPEND_GAP_SEC);
            let known = if (first || woke) && !server.down.get() {
                server.spans.borrow().clone()
            } else {
                server.known.borrow().clone()
            };
            first = false;
            let reads = src.reads;
            rt.tick_at(&mut src, t(now), t(now));
            let ctx = format!("seed={seed} step={step} now={now} known={known:?}");
            if let Some(from) = last_tick.filter(|from| now - from >= SUSPEND_GAP_SEC) {
                let truth = server.spans.borrow();
                let stopped = truth.iter().any(|(s, e)| *s <= from && now <= *e);
                let kept = all(&rt, &server).iter().any(|r| {
                    r["payload"]["transition"] == "leave"
                        && r["payload"]["reason"] == "suspended"
                        && secs(&r["event_time"]) == from
                });
                assert!(kept || stopped, "眠っていた記録を失った: {ctx}");
                slept += usize::from(kept && inside(&known, from));
            }
            last_tick = Some(now);
            if inside(&known, now) {
                assert_eq!(src.reads, reads, "止めている間に読んだ: {ctx}");
            } else {
                assert_eq!(src.reads, reads + 1, "止めていないのに読まない: {ctx}");
                let records = all(&rt, &server);
                let resumed = known
                    .iter()
                    .map(|(_, e)| *e)
                    .filter(|e| *e <= now)
                    .max()
                    .unwrap_or(i64::MIN);
                let last = records
                    .iter()
                    .filter(|r| r["payload"]["kind"] == "foreground")
                    .max_by_key(|r| secs(&r["event_time"]))
                    .unwrap_or_else(|| panic!("窓の記録が無い: {ctx}"));
                assert_eq!(
                    last["payload"]["app_name"], src.inner.app,
                    "前の窓が記録と違う: {ctx}"
                );
                assert!(
                    secs(&last["event_time"]) >= resumed,
                    "再開した時の 1 件が無い: {ctx}"
                );
                if resumed > 0 && secs(&last["event_time"]) >= resumed {
                    resumed_without_switch += 1;
                }
            }
            // この見回りで積まれた記録に、知っている停止の時間の物が無い
            for r in all(&rt, &server) {
                let at = secs(&r["event_time"]);
                let until = r["payload"]["range_end"]
                    .as_str()
                    .map(|_| secs(&r["payload"]["range_end"]));
                let hit = known
                    .iter()
                    .any(|(s, e)| *s <= at && at < *e && until.is_none_or(|u| u <= *e));
                let fresh = at >= now;
                assert!(!(hit && fresh), "止めた時間の記録を積んだ: {ctx} {r}");
            }
        }
    }
    assert!(resumed_without_switch > 200);
    assert!(slept > 20, "{slept}");
}

/// 止め始めで離席と除外の数えを閉じ、再開した後の離席は再開の時刻から始まる。
#[test]
fn pause_closes_open_away_at_the_boundary() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    server.spans.borrow_mut().push((1000, 2000));
    let reference = FixedReference::new(t(0));
    let mut rt = runtime(
        &cfg,
        Engine::new(Exclusions::default()),
        &server,
        &reference,
    );
    let mut src = FakeSource::new("editor");
    rt.start_at(&src, t(0), t(0));
    for sec in (0..=2600).step_by(10) {
        src.idle_sec = Some((sec - 500).max(0));
        rt.tick_at(&mut src, t(sec), t(sec));
    }
    src.idle_sec = Some(0);
    rt.tick_at(&mut src, t(2610), t(2610));
    rt.send_at(t(2610));
    let idle: Vec<_> = of_kind(&server.inner, "idle")
        .iter()
        .map(|r| {
            (
                r["payload"]["transition"].as_str().unwrap().to_string(),
                secs(&r["event_time"]),
                r["payload"]["range_end"]
                    .as_str()
                    .map(|_| secs(&r["payload"]["range_end"])),
            )
        })
        .collect();
    assert_eq!(
        idle,
        vec![
            ("enter".to_string(), 500, None),
            ("leave".to_string(), 500, Some(1000)),
            ("enter".to_string(), 2000, None),
            ("leave".to_string(), 2000, Some(2610)),
        ]
    );
}

/// 止めている間の生存信号は、今の許可のまま・試行 0。時計のずれの測定と、異常の問い合わせの契機も続く。
// Scenario: PC のウィンドウを止めている間も、生存信号と時計の測定は届く
#[test]
fn pause_keeps_heartbeat_and_clock_records() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    server.spans.borrow_mut().push((0, 200_000));
    let reference = FixedReference::new(t(0));
    let reader = FakeReader::new(vec![read_visit(1, "a")]);
    let mut rt = HistoryRuntime(
        runtime(
            &cfg,
            Engine::new(Exclusions::default()),
            &server,
            &reference,
        )
        .with_history(reader.clone()),
    );
    let mut src = Counting {
        inner: FakeSource::new("editor"),
        reads: 0,
    };
    rt.start_at(&src, t(0), t(0));
    for sec in (0..=100_000).step_by(100) {
        rt.tick_at(&mut src, t(sec), t(sec));
    }
    assert_eq!(src.reads, 0);
    assert_eq!(reader.reads(), 0, "止めている間に履歴を読んだ");
    assert!(!rt.history.as_ref().unwrap().is_probing());
    let beats = sent(&server.inner, "/heartbeat");
    for (source, want) in [("c02-window", 4), ("c02-browser-history", 2)] {
        let of: Vec<_> = beats
            .iter()
            .filter(|b| b["logical_source"] == source)
            .collect();
        assert!(of.len() >= want, "{source} の信号が {} 件", of.len());
        for b in of {
            assert_eq!(b["capturable"], true, "{b}");
            assert_eq!(b["blockers"], serde_json::json!([]), "{b}");
            assert_eq!((&b["attempts"], &b["successes"]), (&0.into(), &0.into()));
        }
    }
    assert!(of_kind(&server.inner, "foreground").is_empty());
    assert!(of_kind(&server.inner, "clock-skew").len() >= 4);
    // 送る契機ごとに、記録より先に聞く
    let paths = server.paths.borrow();
    let ask = paths.iter().position(|p| p.starts_with("/pauses")).unwrap();
    let post = paths.iter().position(|p| p == "/ingest").unwrap();
    assert!(ask < post, "{paths:?}");
    assert!(paths[ask].ends_with(&format!("user_id={}", cfg.user_id)));
}

/// 前のサーバ（404）では、今までどおり集めて送る。
// Scenario: 停止を知らないサーバでも、PC の収集と送信は続く
#[test]
fn pause_old_server_changes_nothing() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    server.old.set(true);
    let reference = FixedReference::new(t(0));
    let mut rt = runtime(
        &cfg,
        Engine::new(Exclusions::default()),
        &server,
        &reference,
    );
    let mut src = FakeSource::new("editor");
    rt.start_at(&src, t(0), t(0));
    run(&mut rt, &mut src, 0, 600, 100);
    assert_eq!(of_kind(&server.inner, "foreground").len(), 1);
}

/// 履歴は、再開した後の読みでも止めた時間の訪問を積まない。早めの再開を後から知ったら、契機を待たずに読み直して拾う。
/// 飛ばした訪問は「消えた」にも「除外した」にもならない。
// Scenario: 止めた時間の訪問は再開した後にも積まれず、早めに再開した分は拾う
#[test]
fn pause_history_skips_and_rereads_after_early_resume() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    server.spans.borrow_mut().push((1000, 5000));
    let reference = FixedReference::new(t(0));
    let visit = |id: i64, sec: i64| {
        let mut v = read_visit(id, "a");
        v.at = t(sec);
        v
    };
    let reader = FakeReader::new(vec![
        visit(1, 999),
        visit(2, 1000),
        visit(3, 3000),
        visit(4, 4999),
        visit(5, 5000),
    ]);
    let mut rt = HistoryRuntime(
        runtime(
            &cfg,
            Engine::new(Exclusions::default()),
            &server,
            &reference,
        )
        .with_history(reader.clone()),
    );
    let mut src = FakeSource::new("editor");
    rt.start_at(&src, t(1500), t(1500));
    run(&mut rt, &mut src, 1500, 4999, 100);
    assert_eq!(reader.reads(), 0);
    tick_until_read(&mut rt, &mut src, &reader, 5000);
    rt.send();
    let ids = |server: &PauseServer| {
        let mut v: Vec<i64> = sent(&server.inner, "/ingest")
            .iter()
            .filter(|r| r["logical_source"] == "c02-browser-history")
            .map(|r| {
                assert_eq!(r["payload"]["kind"], "visit", "{r}");
                r["payload"]["visit_id"].as_i64().unwrap()
            })
            .collect();
        v.sort_unstable();
        v
    };
    assert_eq!(ids(&server), vec![1, 5]);

    // 本当は 2500 に画面で再開していた
    *server.spans.borrow_mut() = vec![(1000, 2500)];
    rt.send_at(t(8000));
    tick_until_read_again(&mut rt, &mut src, &reader, 8000);
    rt.send();
    assert_eq!(ids(&server), vec![1, 3, 4, 5]);
    assert_eq!(reader.reads(), 2, "読み直しは 1 回だけ");
}

/// 圏外の PC が停止を知らずに読んだ訪問は、つながった時にサーバが入れない。もっと早く再開していたと後から分かったら、
/// その分を送り直す。PC が長いほうの停止を一度も聞いていない場合（`heard` = 偽）も、間に起動し直した場合も同じ。
// Scenario: 停止を知らずに送って入らなかった訪問は、早めの再開が分かったら送り直される
#[test]
fn pause_history_not_stored_is_sent_again_after_early_resume() {
    for (heard, restart) in [(true, false), (true, true), (false, false), (false, true)] {
        let (cfg, _tmp) = cfg();
        let server = PauseServer::default();
        server.down.set(true);
        *server.spans.borrow_mut() = vec![(1000, 5000)];
        let reference = FixedReference::new(t(0));
        let visits = [(1, 999), (2, 1500), (3, 3000), (4, 6000)].map(|(id, sec)| {
            let mut v = read_visit(id, "a");
            v.at = t(sec);
            v
        });
        let reader = FakeReader::new(visits.to_vec());
        let start = || {
            let engine = Engine::new(Exclusions::default());
            HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()))
        };
        let mut src = FakeSource::new("editor");
        let mut rt = start();
        rt.start_at(&src, t(7000), t(7000));
        tick_until_read(&mut rt, &mut src, &reader, 7000);

        // つながった。サーバはまだ 5000 まで止めていたと思っている
        server.down.set(false);
        server.old.set(!heard);
        rt.send_at(t(9000));
        assert_eq!(*server.stored_visits.borrow(), vec![1, 4]);
        assert!(
            history_records(&server.inner).len() == 4
                && rt
                    .events
                    .snapshot()
                    .iter()
                    .all(|r| { r.logical_source != "c02-browser-history" })
        );
        if restart {
            drop(rt);
            rt = start();
            rt.start_at(&src, t(9001), t(9001));
        }

        // 本当は 2500 に再開していた
        server.old.set(false);
        *server.spans.borrow_mut() = vec![(1000, 2500)];
        rt.send_at(t(9100));
        tick_until_read_again(&mut rt, &mut src, &reader, 9100);
        rt.send();
        assert_eq!(
            *server.stored_visits.borrow(),
            vec![1, 4, 3],
            "heard={heard} restart={restart}"
        );
        // 止めた時間の訪問は、読み直しても積まない。「消えた」にもしない
        assert_eq!(history_records(&server.inner).len(), 5);
        rt.send_at(t(20_000));
        run(&mut rt, &mut src, 20_000, 21_000, 100);
        assert_eq!(reader.reads(), 2, "読み直しは 1 回だけ");
    }
}

/// サーバの答えどうしが食い違ったままでも、読み直しを送る契機ごとに繰り返さない。
#[test]
fn pause_history_not_stored_rereads_at_most_hourly() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    *server.spans.borrow_mut() = vec![(1000, 5000)];
    server.hides.set(true);
    let reference = FixedReference::new(t(0));
    let mut v = read_visit(1, "a");
    v.at = t(3000);
    let reader = FakeReader::new(vec![v]);
    let engine = Engine::new(Exclusions::default());
    let mut rt =
        HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()));
    let mut src = FakeSource::new("editor");
    rt.start_at(&src, t(7000), t(7000));
    tick_until_read(&mut rt, &mut src, &reader, 7000);
    for sec in (9000..9000 + 7200).step_by(100) {
        rt.tick_at(&mut src, t(sec), t(sec));
        rt.send_at(t(sec));
        tick_until_history_idle(&mut rt, &mut src, sec);
    }
    let reads = reader.reads();
    assert!((2..=4).contains(&reads), "2 時間に {reads} 回");
    assert!(server.stored_visits.borrow().is_empty());
}

/// ブラウザが訪問を消すほど長く止める時は、止め始めに 1 回だけ読み、直前の訪問を拾う。止めた時間の訪問は積まない。
/// 短い停止では読まない。後から長く延びた時も、延びたと分かった時に読む。
// Scenario: 90 日を超えて止めても、止める直前の訪問が残る
#[test]
fn pause_history_reads_once_before_a_long_pause() {
    const DAY: i64 = 86_400;
    for (first, later, want) in [(91, 91, 2), (60, 60, 2), (59, 59, 1), (2, 2, 1), (2, 91, 2)] {
        let (cfg, _tmp) = cfg();
        let server = PauseServer::default();
        let reference = FixedReference::new(t(0));
        let visit = |id: i64, sec: i64| {
            let mut v = read_visit(id, "a");
            v.at = t(sec);
            v
        };
        let reader = FakeReader::new(vec![visit(1, 0)]);
        let engine = Engine::new(Exclusions::default());
        let mut rt =
            HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()));
        let mut src = FakeSource::new("editor");
        rt.start_at(&src, t(100), t(100));
        tick_until_read(&mut rt, &mut src, &reader, 100);
        // 読んだ後に 1 件、止めた後に 1 件
        *reader.visits.lock().unwrap() = vec![visit(1, 0), visit(2, 4000), visit(3, 6000)];
        for (days, from) in [(first, 5000), (later, 7000)] {
            *server.spans.borrow_mut() = vec![(5000, 5000 + days * DAY)];
            rt.send_at(t(from));
            for sec in (from..from + 1000).step_by(100) {
                rt.tick_at(&mut src, t(sec), t(sec));
                tick_until_history_idle(&mut rt, &mut src, sec);
            }
        }
        assert_eq!(reader.reads(), want, "{first} 日 → {later} 日");
        rt.send_at(t(8000));
        let stored = server.stored_visits.borrow().clone();
        assert_eq!(stored, if want == 2 { vec![1, 2] } else { vec![1] });
    }
}

/// 止め始めの読みは「消えた」を積まない（再開した後の取得が今の時刻で積む）。除外した件数は、止める直前の時刻で積む。
#[test]
fn pause_history_last_read_leaves_other_records_for_after_the_resume() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    let reference = FixedReference::new(t(0));
    let visit = |id: i64, sec: i64, url: &str| {
        let mut v = read_visit(id, "a");
        v.at = t(sec);
        v.url = Some(url.into());
        v
    };
    let open = "https://example.test/a";
    let hidden = "https://secret.test/b";
    let reader = FakeReader::new([1, 2, 3].map(|id| visit(id, id, open)).to_vec());
    let engine = Engine::new(Exclusions::default());
    let mut rt =
        HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()));
    let mut src = FakeSource::new("editor");
    rt.start_at(&src, t(100), t(100));
    tick_until_read(&mut rt, &mut src, &reader, 100);
    rt.send_at(t(200));
    // 2 番が消え、除外する訪問 4 番と、ふつうの 5 番が増えた後に、長く止める
    write_rules(&cfg, r#"[{"match":"url-contains","value":"secret.test"}]"#);
    let left = [
        (1, 1, open),
        (3, 3, open),
        (4, 4000, hidden),
        (5, 4100, open),
    ];
    *reader.visits.lock().unwrap() = left.map(|(id, at, url)| visit(id, at, url)).to_vec();
    *server.spans.borrow_mut() = vec![(5000, 5000 + 91 * 86_400)];
    rt.send_at(t(5000));
    tick_until_read_again(&mut rt, &mut src, &reader, 5000);
    let kinds = |rt: &HistoryRuntime<'_>| {
        let mut all: Vec<String> = rt
            .events
            .snapshot()
            .iter()
            .filter(|r| r.logical_source == crate::heartbeat::HISTORY_LOGICAL_SOURCE)
            .map(|r| r.payload["kind"].as_str().unwrap_or("visit").to_owned())
            .collect();
        all.sort();
        all
    };
    assert_eq!(kinds(&rt), ["excluded", "visit"]);
    let excluded = rt.events.snapshot().iter().find_map(|r| {
        (r.payload["kind"] == "excluded")
            .then(|| secs(&serde_json::to_value(&r.event_time).unwrap()))
    });
    assert_eq!(excluded, Some(4999), "除外した件数は止める直前の時刻");
    rt.send_at(t(6000));
    // 早めに再開した
    *server.spans.borrow_mut() = vec![(5000, 7000)];
    rt.send_at(t(8000));
    // 除外した訪問が URL を失っても、訪問としては出ない（識別子が変わるので、除外の件数にもう一度数える）
    reader
        .visits
        .lock()
        .unwrap()
        .iter_mut()
        .filter(|v| v.id == 4)
        .for_each(|v| v.url = None);
    tick_until_read_again(&mut rt, &mut src, &reader, 100_000);
    assert_eq!(kinds(&rt), ["excluded", "vanished"]);
}

/// 長い停止の間に、その前の停止がもっと早く再開していたと分かったら、止めている間でももう一度読む
/// （待つと、再開する前にブラウザが消す）。その読みが失敗しても試し直す。短い停止なら、再開を待つ。
// Scenario: 長く止めている間に、前の停止の早めの再開が分かったら、消える前に拾う
#[test]
fn pause_history_reads_again_when_an_earlier_pause_turns_out_shorter() {
    const DAY: i64 = 86_400;
    for (days, want) in [(91, vec![1, 2]), (2, vec![1])] {
        let (cfg, _tmp) = cfg();
        let server = PauseServer::default();
        let reference = FixedReference::new(t(0));
        let visit = |id: i64, sec: i64| {
            let mut v = read_visit(id, "a");
            v.at = t(sec);
            v
        };
        let reader = FakeReader::new(vec![visit(1, 0)]);
        let engine = Engine::new(Exclusions::default());
        let mut rt =
            HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()));
        let mut src = FakeSource::new("editor");
        rt.start_at(&src, t(100), t(100));
        tick_until_read(&mut rt, &mut src, &reader, 100);
        *reader.visits.lock().unwrap() = vec![visit(1, 0), visit(2, 7000)];
        let later = (10_000, 10_000 + days * DAY);
        let mut run = |spans: Vec<(i64, i64)>, from: i64| {
            *server.spans.borrow_mut() = spans;
            rt.send_at(t(from));
            for sec in (from..from + 900).step_by(100) {
                rt.tick_at(&mut src, t(sec), t(sec));
                tick_until_history_idle(&mut rt, &mut src, sec);
                *reader.profile.lock().unwrap() = ProfileState::Readable;
            }
            rt.send_at(t(from + 900));
            server.stored_visits.borrow().clone()
        };
        assert_eq!(run(vec![(5000, 9000)], 5000), [1]);
        assert_eq!(run(vec![(5000, 9000), later], 10_000), [1]);
        *reader.profile.lock().unwrap() = ProfileState::Unreadable;
        assert_eq!(run(vec![(5000, 6000), later], 20_000), want, "{days} 日");
        let reads = reader.reads();
        run(vec![(5000, 6000), later], 30_000);
        assert_eq!(reader.reads(), reads, "読めたら、もう読まない");
    }
}

/// 前の停止の早い再開を知って、読み直しが済む前に起動し直しても、長い停止の間に読み直す。
// Scenario: 長く止めている間に、前の停止の早めの再開が分かったら、消える前に拾う
#[test]
fn pause_history_remembers_the_reread_across_a_restart() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    let reference = FixedReference::new(t(0));
    let visit = |id: i64, sec: i64| {
        let mut v = read_visit(id, "a");
        v.at = t(sec);
        v
    };
    let reader = FakeReader::new(vec![visit(1, 0)]);
    let mut src = FakeSource::new("editor");
    let start = |src: &FakeSource, at: i64| {
        let engine = Engine::new(Exclusions::default());
        let made = runtime(&cfg, engine, &server, &reference).with_history(reader.clone());
        let mut rt = HistoryRuntime(made);
        rt.start_at(src, t(at), t(at));
        rt
    };
    let mut rt = start(&src, 100);
    tick_until_read(&mut rt, &mut src, &reader, 100);
    *reader.visits.lock().unwrap() = vec![visit(1, 0), visit(2, 7000)];
    let long = (10_000, 10_000 + 91 * 86_400);
    let mut run = |rt: &mut HistoryRuntime<'_>, from: i64| {
        for sec in (from..from + 900).step_by(100) {
            rt.tick_at(&mut src, t(sec), t(sec));
            tick_until_history_idle(rt, &mut src, sec);
        }
        rt.send_at(t(from + 900));
        server.stored_visits.borrow().clone()
    };
    *server.spans.borrow_mut() = vec![(5000, 9000), long];
    rt.send_at(t(10_000));
    assert_eq!(run(&mut rt, 10_000), [1]);
    *server.spans.borrow_mut() = vec![(5000, 6000), long];
    *reader.profile.lock().unwrap() = ProfileState::Unreadable;
    rt.send_at(t(20_000));
    assert_eq!(run(&mut rt, 20_000), [1]);
    drop(rt);
    *reader.profile.lock().unwrap() = ProfileState::Readable;
    let mut rt = start(&FakeSource::new("editor"), 30_000);
    assert_eq!(run(&mut rt, 30_000), [1, 2]);
    drop(rt);
    // 読めたら忘れる
    let reads = reader.reads();
    let mut rt = start(&FakeSource::new("editor"), 40_000);
    run(&mut rt, 40_000);
    assert_eq!(reader.reads(), reads);
}

/// 入らなかった訪問を控えられない間は、未送信から取り除かない。
#[test]
fn pause_history_keeps_the_record_until_it_is_noted() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    server.old.set(true);
    *server.spans.borrow_mut() = vec![(1000, 5000)];
    let reference = FixedReference::new(t(0));
    let mut v = read_visit(1, "a");
    v.at = t(3000);
    let reader = FakeReader::new(vec![v]);
    let engine = Engine::new(Exclusions::default());
    let mut rt =
        HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()));
    let mut src = FakeSource::new("editor");
    rt.start_at(&src, t(7000), t(7000));
    tick_until_read(&mut rt, &mut src, &reader, 7000);
    let held = |rt: &HistoryRuntime<'_>| {
        let all = rt.events.snapshot();
        all.iter().filter(|r| r.payload["kind"] == "visit").count()
    };
    let file = cfg.state_dir.join("browser-history/not_stored.json");
    std::fs::create_dir_all(file.join("x")).unwrap();
    rt.0.send_at(t(9000));
    assert_eq!(held(&rt), 1);
    std::fs::remove_dir_all(&file).unwrap();
    rt.send_at(t(9100));
    assert_eq!(held(&rt), 0);
}

/// 止めている間にウィンドウを替えたら、再開した時の記録は、替えた後の窓の 1 件だけ。
// Scenario: 止めた時間の窓は積まれず、再開した時に前の窓が 1 件積まれる
#[test]
fn pause_window_resumes_with_exactly_one_record() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    server.spans.borrow_mut().push((1000, 2000));
    let reference = FixedReference::new(t(0));
    let engine = Engine::new(Exclusions::default());
    let mut rt = runtime(&cfg, engine, &server, &reference);
    let mut src = FakeSource::new("before");
    rt.start_at(&src, t(0), t(0));
    for sec in (0..=2600).step_by(10) {
        if sec == 1500 {
            src.app = "after".into();
        }
        rt.tick_at(&mut src, t(sec), t(sec));
    }
    rt.send_at(t(2610));
    let seen: Vec<_> = of_kind(&server.inner, "foreground")
        .iter()
        .map(|r| {
            let app = r["payload"]["app_name"].as_str().unwrap().to_owned();
            (app, secs(&r["event_time"]))
        })
        .collect();
    assert_eq!(seen, [("before".to_owned(), 0), ("after".to_owned(), 2000)]);
}

/// プロファイルごと消えていても、止め始めの読みでは何も積まず、再開した後の取得が「消えた」にする。
#[test]
fn pause_history_last_read_leaves_a_gone_profile_for_after_the_resume() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    let reference = FixedReference::new(t(0));
    let reader = FakeReader::new(vec![read_visit(1, "a")]);
    let engine = Engine::new(Exclusions::default());
    let mut rt =
        HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()));
    let mut src = FakeSource::new("editor");
    rt.start_at(&src, t(100), t(100));
    tick_until_read(&mut rt, &mut src, &reader, 100);
    rt.send_at(t(200));
    let queued = |rt: &HistoryRuntime<'_>| {
        let all = rt.events.snapshot();
        all.iter()
            .filter(|r| r.payload["kind"] == "vanished")
            .count()
    };
    *reader.profile.lock().unwrap() = ProfileState::Gone;
    *server.spans.borrow_mut() = vec![(5000, 5000 + 91 * 86_400)];
    rt.send_at(t(5000));
    tick_until_read_again(&mut rt, &mut src, &reader, 5000);
    assert_eq!(queued(&rt), 0);
    *server.spans.borrow_mut() = vec![(5000, 7000)];
    rt.send_at(t(8000));
    tick_until_read_again(&mut rt, &mut src, &reader, 100_000);
    assert_eq!(queued(&rt), 1);
}

/// 停止の前から読めないプロファイルが残っていても、まだ 1 度も読み切れていなくても、読めるほうの直前の訪問を拾う。
#[test]
fn pause_history_last_read_despite_an_unreadable_profile() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    let reference = FixedReference::new(t(0));
    let visit = |id: i64, sec: i64| {
        let mut v = read_visit(id, "a");
        v.at = t(sec);
        v
    };
    let reader = FakeReader::new(vec![]);
    *reader.profile.lock().unwrap() = ProfileState::Unreadable;
    let work = |visits| (Browser::Edge, "Work".to_owned(), visits);
    *reader.others.lock().unwrap() = vec![work(vec![visit(1, 0)])];
    let engine = Engine::new(Exclusions::default());
    let mut rt =
        HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()));
    let mut src = FakeSource::new("editor");
    rt.start_at(&src, t(100), t(100));
    for sec in (100..80_000).step_by(100) {
        rt.tick_at(&mut src, t(sec), t(sec));
        tick_until_history_idle(&mut rt, &mut src, sec);
    }
    assert!(reader.reads() > 10);
    *reader.others.lock().unwrap() = vec![work(vec![visit(1, 0), visit(2, 79_950)])];
    *server.spans.borrow_mut() = vec![(80_000, 80_000 + 91 * 86_400)];
    rt.send_at(t(80_000));
    for sec in (80_000..81_000).step_by(100) {
        rt.tick_at(&mut src, t(sec), t(sec));
        tick_until_history_idle(&mut rt, &mut src, sec);
    }
    rt.send_at(t(81_000));
    assert_eq!(*server.stored_visits.borrow(), vec![1, 2]);
}

/// 控えが壊れていて読めないプロファイルもある時、読めるほうを送り直すのは 1 回だけ。読めなかったほうは、読めた時に送り直す。
#[test]
fn pause_history_broken_not_stored_resends_each_profile_once() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    let reference = FixedReference::new(t(0));
    let reader = FakeReader::new(vec![read_visit(1, "a")]);
    let work = (Browser::Edge, "Work".to_owned(), vec![read_visit(2, "b")]);
    *reader.others.lock().unwrap() = vec![work];
    let mut src = FakeSource::new("editor");
    let start = || {
        let engine = Engine::new(Exclusions::default());
        HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()))
    };
    let mut rt = start();
    rt.start_at(&src, t(100), t(100));
    tick_until_read(&mut rt, &mut src, &reader, 100);
    rt.send_at(t(3000));
    drop(rt);
    let file = cfg.state_dir.join("browser-history/not_stored.json");
    std::fs::write(&file, b"{broken").unwrap();
    *reader.profile.lock().unwrap() = ProfileState::Unreadable;
    let mut rt = start();
    rt.start_at(&src, t(100_000), t(100_000));
    let mut run = |from: i64| {
        for sec in (from..from + 20_000).step_by(100) {
            rt.tick_at(&mut src, t(sec), t(sec));
            tick_until_history_idle(&mut rt, &mut src, sec);
        }
        rt.send_at(t(from + 20_000));
        server.stored_visits.borrow().clone()
    };
    assert_eq!(run(100_000), [1, 2, 2]);
    *reader.profile.lock().unwrap() = ProfileState::Readable;
    assert_eq!(run(120_000), [1, 2, 2, 1]);
}

/// 読めないプロファイルが残っても、止めている間ずっと読み続けない。
#[test]
fn pause_history_last_read_gives_up() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    let reference = FixedReference::new(t(0));
    let reader = FakeReader::new(vec![]);
    let engine = Engine::new(Exclusions::default());
    let mut rt =
        HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()));
    let mut src = FakeSource::new("editor");
    rt.start_at(&src, t(100), t(100));
    tick_until_read(&mut rt, &mut src, &reader, 100);
    *reader.profile.lock().unwrap() = ProfileState::Unreadable;
    *server.spans.borrow_mut() = vec![(200, 400), (5000, 5000 + 91 * 86_400)];
    rt.send_at(t(5000));
    for sec in (5000..5000 + 172_800).step_by(100) {
        rt.tick_at(&mut src, t(sec), t(sec));
        tick_until_history_idle(&mut rt, &mut src, sec);
    }
    assert_eq!(reader.reads(), 1 + 10);
    // 前の停止が早く終わっていたと分かれば、諦めた後でも読む
    *server.spans.borrow_mut() = vec![(200, 300), (5000, 5000 + 91 * 86_400)];
    rt.send_at(t(200_000));
    rt.tick_at(&mut src, t(200_000), t(200_000));
    tick_until_history_idle(&mut rt, &mut src, 200_000);
    assert_eq!(reader.reads(), 1 + 10 + 1);
}

/// 入らなかった訪問の控えが壊れたら、どれが入らなかったか分からないので、1 回だけ全部を送り直す。
#[test]
fn pause_history_broken_not_stored_resends_everything_once() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    server.old.set(true);
    *server.spans.borrow_mut() = vec![(1000, 5000)];
    let reference = FixedReference::new(t(0));
    let visits = [(1, 999), (2, 3000)].map(|(id, sec)| {
        let mut v = read_visit(id, "a");
        v.at = t(sec);
        v
    });
    let reader = FakeReader::new(visits.to_vec());
    let mut src = FakeSource::new("editor");
    let start = || {
        let engine = Engine::new(Exclusions::default());
        HistoryRuntime(runtime(&cfg, engine, &server, &reference).with_history(reader.clone()))
    };
    let mut rt = start();
    rt.start_at(&src, t(7000), t(7000));
    tick_until_read(&mut rt, &mut src, &reader, 7000);
    rt.send_at(t(9000));
    assert_eq!(*server.stored_visits.borrow(), vec![1]);
    drop(rt);
    let file = cfg.state_dir.join("browser-history/not_stored.json");
    std::fs::write(&file, b"{broken").unwrap();
    server.spans.borrow_mut().clear();
    let mut rt = start();
    rt.start_at(&src, t(10_000), t(10_000));
    let mut day = |from: i64| {
        tick_until_read_again(&mut rt, &mut src, &reader, from);
        rt.send_at(t(from + 3000));
        server.stored_visits.borrow().clone()
    };
    assert_eq!(day(100_000), vec![1, 1, 2]);
    assert_eq!(day(200_000), vec![1, 1, 2], "毎日は送り直さない");
}

/// 止めている間に落ちて起動し直した PC は、止めた時間に収まる「電源が切れていた」を積まない。停止をはみ出す分は積む。
#[test]
fn pause_drops_power_off_inside_the_pause() {
    for (back, want) in [(3000, 0), (9000, 1)] {
        let (cfg, _tmp) = cfg();
        let server = PauseServer::default();
        server.spans.borrow_mut().push((1000, 5000));
        let reference = FixedReference::new(t(0));
        let mut src = FakeSource::new("editor");
        let engine = || Engine::new(Exclusions::default());
        let mut rt = runtime(&cfg, engine(), &server, &reference);
        rt.start_at(&src, t(900), t(900));
        run(&mut rt, &mut src, 900, 2000, 100);
        drop(rt);
        let mut rt = runtime(&cfg, engine(), &server, &reference);
        rt.start_at(&src, t(back), t(back));
        rt.tick_at(&mut src, t(back), t(back));
        rt.send_at(t(back));
        assert_eq!(of_kind(&server.inner, "powered-off").len(), want, "{back}");
    }
}

/// 早めに再開されていた事を知る前に、電源断と睡眠の記録を捨てない。聞けない間は積んで、サーバに決めさせる。
#[test]
fn pause_early_resume_unknown_keeps_power_off_and_sleep() {
    for (sleep, down) in [(false, false), (false, true), (true, false), (true, true)] {
        let (cfg, _tmp) = cfg();
        let server = PauseServer::default();
        server.spans.borrow_mut().push((1000, 50_000));
        let reference = FixedReference::new(t(0));
        let mut src = FakeSource::new("editor");
        let engine = || Engine::new(Exclusions::default());
        let mut rt = runtime(&cfg, engine(), &server, &reference);
        rt.start_at(&src, t(900), t(900));
        run(&mut rt, &mut src, 900, 2000, 100);
        *server.spans.borrow_mut() = vec![(1000, 3000)];
        server.down.set(down);
        if !sleep {
            drop(rt);
            rt = runtime(&cfg, engine(), &server, &reference);
            rt.start_at(&src, t(9000), t(9000));
        }
        rt.tick_at(&mut src, t(9000), t(9000));
        server.down.set(false);
        rt.send_at(t(9010));
        let of = |kind: &str| of_kind(&server.inner, kind);
        let kept = if sleep {
            of("idle")
                .iter()
                .any(|r| r["payload"]["reason"] == "suspended" && secs(&r["event_time"]) == 2000)
        } else {
            of("powered-off").len() == 1
        };
        assert!(kept, "sleep={sleep} down={down}");
    }
}

/// 終わった後に知った停止では、前から続いていた窓・ロック・除外を、終わりの時刻から開き直す。
#[test]
fn pause_learned_late_reopens_at_the_end() {
    for locked in [true, false] {
        let (cfg, _tmp) = cfg();
        let server = PauseServer::default();
        let reference = FixedReference::new(t(0));
        let mut src = FakeSource::new("editor");
        let engine = Engine::new(Exclusions::default());
        let mut rt = runtime(&cfg, engine, &server, &reference);
        rt.start_at(&src, t(0), t(0));
        run(&mut rt, &mut src, 0, 400, 100);
        server.down.set(true);
        *server.spans.borrow_mut() = vec![(1000, 2000), (3000, 4000)];
        src.locked = locked;
        run(&mut rt, &mut src, 500, 8900, 100);
        server.down.set(false);
        run(&mut rt, &mut src, 9000, 9900, 100);
        src.locked = false;
        run(&mut rt, &mut src, 10_000, 10_600, 100);
        let times = |kind: &str| -> Vec<_> {
            of_kind(&server.inner, kind)
                .iter()
                .filter(|r| r["payload"]["reason"] != "suspended")
                .map(|r| {
                    let until = &r["payload"]["range_end"];
                    (secs(&r["event_time"]), until.as_str().map(|_| secs(until)))
                })
                .collect()
        };
        assert_eq!(
            times("foreground"),
            vec![(0, None), (2000, None), (4000, None)],
            "locked={locked}"
        );
        let want = vec![
            (500, None),
            (500, Some(1000)),
            (2000, None),
            (2000, Some(3000)),
            (4000, None),
            (4000, Some(10_000)),
        ];
        assert_eq!(times("idle"), if locked { want } else { vec![] });
    }
}

/// 再開の時刻に 1 ミリ秒より細かい端数があっても、離席の「入り」を失わない。止めていた間の入力の様子も載せない。
#[test]
fn pause_end_with_microseconds_keeps_the_enter_record() {
    for locked in [true, false] {
        let (cfg, _tmp) = cfg();
        let server = PauseServer::default();
        server.old.set(true);
        let reference = FixedReference::new(t(0));
        let mut src = FakeSource::new("editor");
        let engine = Engine::new(Exclusions::default());
        let mut rt = runtime(&cfg, engine, &server, &reference);
        rt.start_at(&src, t(0), t(0));
        let end = t(2000) + Duration::microseconds(456);
        let spans = serde_json::json!([{"start_at": t(1000), "end_at": end}]);
        let answer = serde_json::json!({"now": t(0), "kinds": [
            {"kind": "pc_window", "spans": spans}, {"kind": "pc_browser", "spans": spans}]});
        let (_, saved) = rt.pauses.apply(&answer.to_string(), t(0)).unwrap();
        saved.unwrap();
        for sec in (0..=2600).step_by(10) {
            src.idle_sec = Some((sec - 1100).max(0));
            src.locked = locked && sec >= 1500;
            rt.tick_at(&mut src, t(sec), t(sec));
        }
        rt.send_at(t(2600));
        let idle = of_kind(&server.inner, "idle");
        assert_eq!(idle.len(), 1, "{idle:?}");
        assert_eq!(idle[0]["payload"]["transition"], "enter");
        let since = idle[0]["payload"]["idle_ms"].as_i64().unwrap();
        assert!(since <= 600_000, "止めていた間の経過が載った: {since}");
    }
}

/// 止め始めで、除外の数えと、滞留を満たした題名を残す。
#[test]
fn pause_keeps_what_happened_before_the_start() {
    let span = pause::Span {
        start_at: t(100),
        end_at: t(200),
    };
    let mut engine = Engine::new(Exclusions::default());
    let mut src = FakeSource::new("editor");
    engine.observe(src.observe(t(0)));
    src.title = "二つめの題名".into();
    engine.observe(src.observe(t(50)));
    let kept = engine.pause(span);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].kind, crate::contract::RecordKind::Foreground);

    let mut engine = Engine::new(Exclusions {
        rules: vec![Rule::ProcessName {
            value: "vault.exe".into(),
        }],
    });
    engine.observe(FakeSource::new("vault").observe(t(0)));
    let kept = engine.pause(span);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(kept[0].kind, crate::contract::RecordKind::Excluded);
    assert_eq!(kept[0].range_end, Some(crate::contract::rfc3339(t(100))));
}

/// 系統の違うサーバ（開発用など）の停止には従わない。
#[test]
fn pause_other_channel_is_ignored() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    server.channel.set(Some("dev"));
    server.spans.borrow_mut().push((0, 90_000));
    let reference = FixedReference::new(t(0));
    let mut src = Counting {
        inner: FakeSource::new("editor"),
        reads: 0,
    };
    let engine = Engine::new(Exclusions::default());
    let mut rt = runtime(&cfg, engine, &server, &reference);
    rt.start_at(&src, t(0), t(0));
    for sec in (0..1000).step_by(100) {
        rt.tick_at(&mut src, t(sec), t(sec));
    }
    assert_eq!(src.reads, 10);
    assert!(server
        .paths
        .borrow()
        .iter()
        .all(|p| !p.starts_with("/pauses")));
}

/// 送り先が変わったら、系統を確かめ直してから聞く。変わっていなければ聞き直さない。
#[test]
fn pause_checks_the_channel_again_after_the_destination_changed() {
    for changed in [true, false] {
        let (mut cfg, _tmp) = cfg();
        let server = PauseServer::default();
        let reference = FixedReference::new(t(0));
        let mut src = FakeSource::new("editor");
        let engine = Engine::new(Exclusions::default());
        let mut rt = runtime(&cfg, engine, &server, &reference);
        rt.start_at(&src, t(0), t(0));
        rt.tick_at(&mut src, t(0), t(0));
        server.channel.set(Some("dev"));
        server.spans.borrow_mut().push((0, 90_000));
        if changed {
            cfg.base_url = "https://b.example".into();
        }
        rt.reload_config(&cfg).unwrap();
        rt.destination_enabled = true;
        server.paths.borrow_mut().clear();
        // 眠りから覚めた見回りは、送る契機より先に聞く
        rt.tick_at(&mut src, t(200), t(200));
        let paths = server.paths.borrow();
        let asked = paths.iter().position(|p| p.starts_with("/pauses"));
        assert_eq!(asked.is_none(), changed, "{paths:?}");
        assert_eq!(rt.pauses.active(pause::WINDOW, t(200)).is_none(), changed);
    }
}

/// つながらない時の起動は、停止が無ければ問い合わせて待たない。
#[test]
fn pause_start_does_not_ask_without_a_known_pause() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    let reference = FixedReference::new(t(0));
    let src = FakeSource::new("editor");
    let mut rt = runtime(
        &cfg,
        Engine::new(Exclusions::default()),
        &server,
        &reference,
    );
    rt.start_at(&src, t(0), t(0));
    assert!(server.paths.borrow().is_empty());
}

/// 眠っている間に終わった停止では、窓を、眠っている最中ではなく起きた時刻から開き直す。
#[test]
fn pause_ended_while_asleep_reopens_at_wake() {
    for learned_at_wake in [true, false] {
        let (cfg, _tmp) = cfg();
        let server = PauseServer::default();
        let reference = FixedReference::new(t(0));
        let mut src = FakeSource::new("editor");
        let engine = Engine::new(Exclusions::default());
        let mut rt = runtime(&cfg, engine, &server, &reference);
        rt.start_at(&src, t(0), t(0));
        run(&mut rt, &mut src, 0, 1000, 100);
        server.spans.borrow_mut().push((3000, 5000));
        server.down.set(!learned_at_wake);
        run(&mut rt, &mut src, 9000, 9500, 100);
        server.down.set(false);
        run(&mut rt, &mut src, 9600, 10_500, 100);
        let times: Vec<_> = of_kind(&server.inner, "foreground")
            .iter()
            .map(|r| secs(&r["event_time"]))
            .collect();
        assert_eq!(times, vec![0, 9000], "{learned_at_wake}");
    }
}

/// 終わった後に知った停止は、除外と、滞留を待っていた題名も開き直す。再開した後に始まった窓には触らない。
#[test]
fn pause_ended_reopens_only_what_was_there() {
    let span = pause::Span {
        start_at: t(100),
        end_at: t(200),
    };
    let rules = vec![Rule::ProcessName {
        value: "vault.exe".into(),
    }];
    let mut engine = Engine::new(Exclusions { rules });
    engine.observe(FakeSource::new("vault").observe(t(0)));
    assert_eq!(engine.pause_ended(span).len(), 1);
    let left = engine.observe(FakeSource::new("editor").observe(t(300)));
    let excluded = left.iter().find(|p| p.excluded_count.is_some()).unwrap();
    assert_eq!(excluded.at, crate::contract::rfc3339(t(200)));

    let mut engine = Engine::new(Exclusions::default());
    let mut src = FakeSource::new("editor");
    engine.observe(src.observe(t(0)));
    src.title = "二つめの題名".into();
    engine.observe(src.observe(t(99)));
    let opened = engine.pause_ended(span);
    assert_eq!(opened.len(), 1, "{opened:?}");
    assert_eq!(opened[0].title.as_deref(), Some("二つめの題名"));
    assert_eq!(opened[0].at, crate::contract::rfc3339(t(200)));

    let mut engine = Engine::new(Exclusions::default());
    engine.observe(FakeSource::new("editor").observe(t(250)));
    assert!(engine.pause_ended(span).is_empty());
    assert!(engine
        .observe(FakeSource::new("editor").observe(t(300)))
        .is_empty());
}

/// 時計が進んでまた戻った時、その間を眠りと取り違えて、先の時刻の記録を付けない。
#[test]
fn pause_clock_jump_is_not_a_sleep() {
    let (cfg, _tmp) = cfg();
    let server = PauseServer::default();
    let reference = FixedReference::new(t(0));
    let mut src = FakeSource::new("editor");
    let engine = Engine::new(Exclusions::default());
    let mut rt = runtime(&cfg, engine, &server, &reference);
    rt.start_at(&src, t(0), t(0));
    run(&mut rt, &mut src, 0, 1000, 100);
    rt.tick_at(&mut src, t(9000), t(1001));
    server.down.set(true);
    run(&mut rt, &mut src, 1002, 2402, 100);
    server.spans.borrow_mut().push((1500, 2000));
    server.down.set(false);
    run(&mut rt, &mut src, 2500, 3400, 100);
    let times: Vec<_> = of_kind(&server.inner, "foreground")
        .iter()
        .map(|r| secs(&r["event_time"]))
        .collect();
    assert_eq!(times, vec![0, 2000]);
}
