// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 収集を種類と時刻を選んで止める（issue #612）を、router を通して本物の PostgreSQL で確かめる。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use tower::ServiceExt as _;
use uuid::Uuid;

use crate::media::MediaConfig;
use crate::pause::{kind_of, merge, overlap, replay, Action, Interval, Op, PauseKind};
use crate::{media_tests, router, testdb, App, IngestRequest, StoreOutcome};

const TOKEN: &str = "test-token-0123456789abcdef";
/// `App::for_test` の画面の合言葉。
const PASSWORD: &str = "test-web-password-0123456789";

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

/// 判定の「今」。日本の 2027-06-10 12:00。
fn noon() -> DateTime<Utc> {
    t("2027-06-10T03:00:00Z")
}

fn h(hours: i64) -> Duration {
    Duration::hours(hours)
}

struct Bench {
    app: App,
    now: DateTime<Utc>,
    user: Uuid,
    cookie: String,
}

impl Bench {
    async fn new() -> Self {
        Self::with(App::for_test(testdb::pool().await, TOKEN)).await
    }

    async fn with(app: App) -> Self {
        let cookie = testdb::web_cookie(&app, PASSWORD).await;
        Self {
            app: app.at(noon()),
            now: noon(),
            user: Uuid::new_v4(),
            cookie,
        }
    }

    /// 時計を進める。
    fn at(&self, now: DateTime<Utc>) -> Self {
        Self {
            app: self.app.clone().at(now),
            now,
            user: self.user,
            cookie: self.cookie.clone(),
        }
    }

    async fn send(&self, web: bool, method: Method, uri: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder().method(method).uri(uri);
        let req = if web {
            req.header(header::COOKIE, &self.cookie)
        } else {
            req.header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        };
        let req = req
            .header(header::CONTENT_TYPE, "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .unwrap();
        let res = router(self.app.clone()).oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        (
            status,
            serde_json::from_slice(&bytes)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned())),
        )
    }

    async fn op(&self, web: bool, op: Value) -> Value {
        let (_, body) = self.send(web, Method::POST, "/pauses", json!([op])).await;
        body[0].clone()
    }

    /// 画面から止める。止めた番号を返す。
    async fn stop(&self, kinds: &[&str], start: Option<DateTime<Utc>>, end: DateTime<Utc>) -> Uuid {
        let pause = Uuid::new_v4();
        let got = self
            .op(
                true,
                json!({"id": Uuid::new_v4(), "user_id": self.user, "pause_id": pause,
                       "action": "start", "kinds": kinds, "start_at": start, "end_at": end}),
            )
            .await;
        assert_eq!(got["accepted"], true, "{got}");
        pause
    }

    fn web_op(&self, pause: Uuid, action: &str, end: Option<DateTime<Utc>>) -> Value {
        json!({"id": Uuid::new_v4(), "user_id": self.user, "pause_id": pause, "action": action, "end_at": end})
    }

    /// 携帯から後で届く操作。
    fn phone_op(&self, pause: Uuid, action: &str, at: DateTime<Utc>) -> Value {
        json!({"id": Uuid::new_v4(), "user_id": self.user, "pause_id": pause, "action": action,
               "at": at, "sent_at": self.now, "device_id": "phone-01"})
    }

    async fn ingest(&self, item: Value) -> Value {
        let (_, body) = self
            .send(false, Method::POST, "/ingest", json!([item]))
            .await;
        body[0].clone()
    }

    fn record(&self, source: &str, at: DateTime<Utc>, payload: Value) -> Value {
        json!({"id": Uuid::new_v4(), "user_id": self.user, "logical_source": source,
               "external_id": Value::Null, "device_id": "d", "origin": "collected", "event_time": at,
               "tz_offset_min": 540, "tz_id": "Asia/Tokyo", "schema_version": 1,
               "raw": payload.to_string(), "payload": payload})
    }

    async fn location(&self, at: DateTime<Utc>) -> Value {
        self.ingest(self.record("c01-location", at, json!({"lat": 35.0, "lon": 139.0})))
            .await
    }

    /// 書庫の読み手と同じ口で 1 件入れる。
    async fn archive(&self, source: &str, at: DateTime<Utc>, payload: Value) -> StoreOutcome {
        let mut req: IngestRequest =
            serde_json::from_value(self.record(source, at, payload)).unwrap();
        req.device_id = Some("s01-c03".into());
        crate::store_one(&self.app.pool, req).await.unwrap()
    }

    /// 隠していない記録の時刻。
    async fn live(&self, source: &str) -> Vec<DateTime<Utc>> {
        sqlx::query_scalar(
            "SELECT event_time FROM core.event WHERE user_id = $1 AND logical_source = $2
                AND deleted_at IS NULL ORDER BY event_time",
        )
        .bind(self.user)
        .bind(source)
        .fetch_all(&self.app.pool)
        .await
        .unwrap()
    }

    async fn all(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM core.event WHERE user_id = $1")
            .bind(self.user)
            .fetch_one(&self.app.pool)
            .await
            .unwrap()
    }

    async fn cell(&self, source: &str, day: &str) -> Value {
        let (_, body) = self
            .send(
                true,
                Method::GET,
                &format!("/coverage?from={day}&to={day}&user_id={}", self.user),
                Value::Null,
            )
            .await;
        body.as_array()
            .unwrap()
            .iter()
            .find(|s| s["logical_source"] == source)
            .unwrap()["days"][0]
            .clone()
    }
}

fn is_paused(result: &Value) -> bool {
    result["accepted"] == true && result["error"].is_null() && result["id"].is_null()
}

fn is_stored(result: &Value) -> bool {
    result["accepted"] == true && result["id"].is_string()
}

// ------------------------------------------------------------------ 操作から時間を出す

/// 操作の組み合わせを全部作り、作りに依らない約束だけを見る（届いた順・後から延ばす・再開してから延ばす・始まる前の取り消し）。
#[test]
fn replay_keeps_its_promises_for_every_combination() {
    let at = |n: i64| noon() + h(n);
    let covered = |spans: &[Interval], n: i64| {
        let x = at(n) + Duration::minutes(30);
        spans.iter().any(|(s, e)| *s <= x && x < *e)
    };
    // 1 手: 時刻 0〜6 に「再開」か「1〜7 まで延ばす」
    let mut moves = Vec::new();
    for when in 0..7_i64 {
        moves.push((when, Action::Resume));
        for end in 1..8 {
            moves.push((when, Action::Extend { end: at(end) }));
        }
    }
    let (first, until) = (2_i64, 4_i64);
    let start = Op {
        seq: 1,
        at: at(0),
        order: at(0),
        clock: 0,
        action: Action::Start {
            start: at(first),
            end: at(until),
        },
    };
    let mut seen = 0;
    for a in &moves {
        for b in moves.iter().filter(|b| b.0 > a.0) {
            let op = |seq, m: &(i64, Action)| Op {
                seq,
                at: at(m.0),
                order: at(m.0),
                clock: 0,
                action: m.1,
            };
            let spans = replay(&[start, op(2, a), op(3, b)]);
            assert_eq!(
                spans,
                replay(&[op(2, b), op(3, a), Op { seq: 4, ..start }]),
                "届いた順で答えが変わる: {a:?} {b:?}"
            );
            assert!(
                (0..first).all(|n| !covered(&spans, n)),
                "始まりより前を止めた: {a:?} {b:?}"
            );
            // 時刻 n に何が起きているかは、n までの最後の操作だけで決まる
            for n in first..9 {
                let last = [a, b].into_iter().rfind(|m| m.0 <= n);
                let want = match last {
                    None => n < until,
                    Some((_, Action::Resume)) => false,
                    Some((w, Action::Extend { end })) if at(n) < *end => {
                        let _ = w;
                        true
                    }
                    // 延ばした先が今の終わりより前なら、短くはならない（その前の計画が続く）
                    Some(_) => covered(&spans, n),
                };
                assert_eq!(
                    covered(&spans, n),
                    want,
                    "{n} 時間目: {a:?} {b:?} {spans:?}"
                );
            }
            seen += 1;
        }
    }
    assert!(seen > 1000, "組み合わせが少ない: {seen}");
}

#[test]
fn shorter_extension_never_shortens() {
    let op = |seq, at, action| Op {
        seq,
        at,
        order: at,
        clock: 0,
        action,
    };
    let (s, e) = (noon(), noon() + h(5));
    let spans = replay(&[
        op(1, s, Action::Start { start: s, end: e }),
        op(2, s + h(1), Action::Extend { end: s + h(2) }),
    ]);
    assert_eq!(spans, vec![(s, e)]);
}

#[test]
fn merge_joins_touching_spans_and_overlap_counts_once() {
    let at = |n: i64| noon() + h(n);
    let spans = merge(vec![
        (at(3), at(5)),
        (at(0), at(2)),
        (at(2), at(3)),
        (at(7), at(8)),
    ]);
    assert_eq!(spans, vec![(at(0), at(5)), (at(7), at(8))]);
    assert_eq!(overlap(&spans, at(4), at(9)), h(2));
    assert_eq!(overlap(&spans, at(5), at(7)), h(0));
}

/// 選ぶ 5 つと、登録簿の全部の論理ソースの対応。**新しいソースが増えたら、どちらに入るかをここで決める。**
#[tokio::test]
async fn every_registered_source_is_assigned() {
    let pool = testdb::pool().await;
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.logical_source, k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let mut got = std::collections::BTreeMap::new();
    // 試験が足す名前（乱数つき）は外す
    for (source, kind) in rows.iter().filter(|(s, _)| {
        (s.starts_with("c01-")
            || s.starts_with("c02-")
            || s.starts_with("c03-")
            || s.starts_with("s01-"))
            && !s.starts_with("c03-myactivity-")
            && s.matches('-').count() <= 3
            && !s
                .chars()
                .any(|c| c.is_ascii_digit() && !s.starts_with("c0") && !s.starts_with("s0"))
    }) {
        got.insert(source.clone(), kind_of(source, kind));
    }
    use PauseKind::*;
    for (source, want) in [
        ("c01-location", Some(Location)),
        ("c03-timeline-visit", Some(Location)),
        ("c03-timeline-move", Some(Location)),
        ("c03-timeline-route", Some(Location)),
        ("c03-timeline-signal", Some(Location)),
        ("c03-legacy-location", Some(Location)),
        ("c03-legacy-visit", Some(Location)),
        ("c03-legacy-activity", Some(Location)),
        ("c01-photo", Some(Media)),
        ("c01-image", Some(Media)),
        ("c01-screenshot", Some(Media)),
        ("c01-video", Some(Media)),
        ("c01-app-usage", Some(AppUsage)),
        ("c01-app-usage-rollup", Some(AppUsage)),
        ("c02-window", Some(PcWindow)),
        ("c02-browser-history", Some(PcBrowser)),
        ("c03-chrome-history", Some(PcBrowser)),
        ("c03-youtube-watch", None),
        ("c03-youtube-search", None),
        ("c01-clock", None),
        ("c01-health-permission", None),
        ("s01-stay", None),
        ("s01-feeling", None),
        ("s01-place", None),
        ("s01-attribute", None),
        ("s01-archive-inbox", None),
    ] {
        assert_eq!(got.remove(source), Some(want), "{source}");
    }
    assert_eq!(
        kind_of("c03-myactivity-chrome", "search-watch"),
        Some(PcBrowser)
    );
    assert_eq!(
        kind_of("c03-myactivity-android", "unclassified"),
        Some(AppUsage)
    );
    assert_eq!(kind_of("c03-myactivity-search", "search-watch"), None);
}

// ------------------------------------------------------------------ 守り

/// 境目は [始まり, 終わり)。前後の記録と、選んでいない種類は残る。日本時間で指定しても同じ瞬間を見る。
// Scenario: 止めた時間の記録は再開した後にも入らない
#[tokio::test]
async fn only_the_chosen_kind_inside_the_span_is_kept_out() {
    let b = Bench::new().await;
    let (s, e) = (noon() + h(1), noon() + h(4));
    let got = b
        .op(
            true,
            json!({"id": Uuid::new_v4(), "user_id": b.user, "pause_id": Uuid::new_v4(), "action": "start",
                   "kinds": ["location"], "start_at": "2027-06-10T13:00:00+09:00", "end_at": "2027-06-10T16:00:00+09:00"}),
        )
        .await;
    assert_eq!(got["accepted"], true, "{got}");
    let us = Duration::microseconds(1);
    let later = b.at(e + h(30));
    for at in [s - us, e] {
        assert!(is_stored(&later.location(at).await), "{at}");
    }
    for at in [s, s + us, e - us] {
        assert!(is_paused(&later.location(at).await), "{at}");
    }
    assert_eq!(later.live("c01-location").await, vec![s - us, e]);
    for source in ["c02-window", "c01-app-usage"] {
        let item = later.record(source, s + h(1), json!({"kind": "foreground"}));
        assert!(is_stored(&later.ingest(item).await), "{source}");
    }
}

/// 止めた時間の記録は、何度送り直しても・再開した後でも入らず、毎回「受理」で返る（送り続けない）。
/// 稼働記録の行も、断った記録の控えも残らない。
#[tokio::test]
async fn resending_a_paused_record_is_accepted_and_never_stored() {
    let b = Bench::new().await;
    b.stop(&["location"], None, noon() + h(3)).await;
    let item = b.record("c01-location", noon() + h(1), json!({"lat": 1.0}));
    for now in [noon() + h(1), noon() + h(3), noon() + h(24 * 40)] {
        assert!(is_paused(&b.at(now).ingest(item.clone()).await), "{now}");
    }
    assert_eq!(b.all().await, 0);
    for table in ["core.coverage", "core.rejected_item"] {
        let n: i64 =
            sqlx::query_scalar(&format!("SELECT count(*) FROM {table} WHERE user_id = $1"))
                .bind(b.user)
                .fetch_one(&b.app.pool)
                .await
                .unwrap();
        assert_eq!(n, 0, "{table}");
    }
}

/// 止める前に取った記録は、止めている間に遅れて届いても入る。もう入っている記録の送り直しは重複のまま。
// Scenario: 止める前の記録は、止めている間に遅れて届いても入る
#[tokio::test]
async fn records_from_before_the_pause_still_arrive_late() {
    let b = Bench::new().await;
    let sent = b.record("c01-location", noon() - h(2), json!({"lat": 2.0}));
    assert!(is_stored(&b.ingest(sent.clone()).await));
    b.stop(&["location"], None, noon() + h(3)).await;
    let during = b.at(noon() + h(1));
    let again = during.ingest(sent).await;
    assert_eq!(
        (&again["accepted"], &again["duplicate"]),
        (&json!(true), &json!(true))
    );
    assert!(is_stored(&during.location(noon() - h(1)).await));
    assert_eq!(b.all().await, 2);
}

/// 混ざった束でも、止めた分だけが抜けて、ほかは入る。
#[tokio::test]
async fn a_mixed_batch_keeps_the_rest() {
    let b = Bench::new().await;
    b.stop(&["location"], None, noon() + h(1)).await;
    let items: Vec<Value> = [-1, 0, 1]
        .map(|n| b.record("c01-location", noon() + h(n), json!({"n": n})))
        .to_vec();
    let (code, body) = b.send(false, Method::POST, "/ingest", json!(items)).await;
    assert_eq!(code, StatusCode::OK);
    assert!(
        is_stored(&body[0]) && is_paused(&body[1]) && is_stored(&body[2]),
        "{body}"
    );
}

/// 延ばした分も入らない。途中で再開した後は入る。
#[tokio::test]
async fn extending_and_resuming_move_the_end() {
    let b = Bench::new().await;
    let pause = b.stop(&["location"], None, noon() + h(1)).await;
    let half = b.at(noon() + Duration::minutes(30));
    let got = half
        .op(true, half.web_op(pause, "extend", Some(noon() + h(5))))
        .await;
    assert_eq!(got["accepted"], true, "{got}");
    assert!(is_paused(
        &b.at(noon() + h(2)).location(noon() + h(2)).await
    ));

    let three = b.at(noon() + h(3));
    let got = three.op(true, three.web_op(pause, "resume", None)).await;
    assert_eq!(got["accepted"], true, "{got}");
    let us = Duration::microseconds(1);
    assert!(is_paused(&three.location(noon() + h(3) - us).await));
    assert!(is_stored(&three.location(noon() + h(3)).await));
    assert!(is_stored(
        &b.at(noon() + h(4)).location(noon() + h(4)).await
    ));
    // 終わった停止は、画面からは延ばせない・もう一度再開できない
    for (action, end) in [("extend", Some(noon() + h(9))), ("resume", None)] {
        let got = three.op(true, three.web_op(pause, action, end)).await;
        assert_eq!(got["error"], "already_ended", "{action}");
    }
}

/// 書庫（Google の書き出し）から入る同じ種類の分も入れない。訪問と移動は、止めた時間に一部でもかかれば入れない。
// Scenario: 止める直前に始まった移動は書庫から入らない
#[tokio::test]
async fn archive_items_of_the_paused_kind_are_kept_out() {
    let b = Bench::new().await;
    let (s, e) = (noon() + h(1), noon() + h(3));
    b.stop(&["location", "pc_browser"], Some(s), e).await;
    let end = |at: DateTime<Utc>| json!({"end_time": at.to_rfc3339()});
    let ms = |at: DateTime<Utc>| json!({"end_time": at.timestamp_millis().to_string()});
    let kept = |o: &StoreOutcome| matches!(o, StoreOutcome::Inserted(_));
    let out = |o: &StoreOutcome| matches!(o, StoreOutcome::Paused);
    // (ソース, 始まり, 中身, 入るか)
    let cases = [
        ("c03-timeline-route", s + h(1), json!({"n": 1}), false),
        ("c03-timeline-route", e, json!({"n": 2}), true),
        ("c03-timeline-visit", s - h(1), end(s), true),
        ("c03-timeline-visit", s - h(1), end(s + h(1)), false),
        ("c03-timeline-visit", s - h(9), end(e + h(9)), false),
        ("c03-timeline-move", s + h(1), end(e + h(1)), false),
        ("c03-timeline-move", e, end(e + h(1)), true),
        ("c03-legacy-visit", s - h(1), ms(s + h(1)), false),
        ("c03-legacy-visit", s - h(1), ms(s), true),
        // 終わりが読めない・始まりより前なら、始まりだけで見る
        (
            "c03-legacy-activity",
            s - h(1),
            json!({"end_time": "x"}),
            true,
        ),
        ("c03-timeline-visit", s - h(2), end(s - h(3)), true),
        ("c03-chrome-history", s, json!({"url": "a"}), false),
        ("c03-chrome-history", s - h(1), json!({"url": "b"}), true),
        ("c03-youtube-watch", s, json!({"url": "c"}), true),
    ];
    for (source, at, payload, want) in cases {
        let got = b.archive(source, at, payload.clone()).await;
        assert!(
            if want { kept(&got) } else { out(&got) },
            "{source} {at} {payload} → {got:?}"
        );
    }
}

/// 書庫の台帳は、止めていて入れなかった件数を持ち、最終日はその分では進まない。
#[tokio::test]
async fn archive_ledger_counts_paused_items() {
    let b = Bench::new().await;
    b.stop(&["location"], None, noon() + h(3)).await;
    let mut requests = Vec::new();
    let mut outcomes = Vec::new();
    for n in [-1, 1, 2] {
        let req: IngestRequest =
            serde_json::from_value(b.record("c03-timeline-route", noon() + h(n), json!({"n": n})))
                .unwrap();
        outcomes.push(crate::store_one(&b.app.pool, req.clone()).await.unwrap());
        requests.push(req);
    }
    let ledger: i64 = sqlx::query_scalar(
        "INSERT INTO core.archive_ledger (user_id, sha256, parser_version, outcome, file_name, discovered_at, finished_at)
         VALUES ($1, $2, 1, 'read', 'x.zip', now(), now()) RETURNING id",
    )
    .bind(b.user)
    .bind(format!("{:064x}", Uuid::new_v4().as_u128()))
    .fetch_one(&b.app.pool)
    .await
    .unwrap();
    let mut conn = b.app.pool.acquire().await.unwrap();
    crate::archive::worker::record_ledger_sources(&mut conn, ledger, &requests, &outcomes)
        .await
        .unwrap();
    let got: (i32, i32, i32, DateTime<Utc>) = sqlx::query_as(
        "SELECT inserted_count, paused_count, unreadable_count, max_event_at
           FROM core.archive_ledger_source WHERE ledger_id = $1",
    )
    .bind(ledger)
    .fetch_one(&mut *conn)
    .await
    .unwrap();
    assert_eq!(got, (1, 2, 0, noon() - h(1)));
    let (_, status) = b
        .send(
            true,
            Method::GET,
            &format!("/archives/status?user_id={}", b.user),
            Value::Null,
        )
        .await;
    assert_eq!(status["latest_archive"]["paused"], 2, "{status}");
}

/// 収集の具合の記録（取りこぼしの主張・時計の測定）は、本人の行動の記録ではないので残る。
#[tokio::test]
async fn upkeep_records_are_kept() {
    let b = Bench::new().await;
    b.stop(&["app_usage", "pc_window"], None, noon() + h(3))
        .await;
    for (source, kind, kept) in [
        ("c01-app-usage", "gap", true),
        ("c02-window", "clock-skew", true),
        ("c02-window", "foreground", false),
        ("c02-window", "idle", false),
    ] {
        let got = b
            .ingest(b.record(source, noon() + h(1), json!({"kind": kind})))
            .await;
        assert_eq!(is_stored(&got), kept, "{source} {kind}: {got}");
    }
}

/// アプリ利用の集計は、時刻が箱の終わり。日ごとの箱は止めた時間にかかれば入れない。
/// 週・月・年の箱は、最後に使った時刻が止めた時間の中のときだけ入れない（1 年ぶんの集計を、数時間の停止で失わない）。
#[tokio::test]
async fn usage_rollups_are_judged_by_their_box() {
    let b = Bench::new().await;
    let (s, e) = (noon() + h(1), noon() + h(3));
    b.stop(&["app_usage"], Some(s), e).await;
    let cases = [
        ("daily", s - h(12), e + h(9), s - h(2), false),
        ("daily", s - h(24), s, s - h(2), true),
        ("daily", e, e + h(24), e + h(1), true),
        ("yearly", s - h(24 * 160), e + h(1), s - h(5), true),
        ("yearly", s - h(24 * 160), e + h(1), s + h(1), false),
        ("weekly", s - h(24 * 7), s + h(1), s - h(5), true),
    ];
    for (granularity, begin, end, used, want) in cases {
        let old = t("1970-01-01T00:00:00Z");
        let payload = json!({"granularity": granularity, "package": "x", "begin": begin, "end": end,
                             "last_used": used, "last_visible": used, "last_foreground_service_used": old});
        let got = b
            .ingest(b.record("c01-app-usage-rollup", end, payload))
            .await;
        assert_eq!(
            is_stored(&got),
            want,
            "{granularity} {begin} {end} {used}: {got}"
        );
    }
}

/// PC が眠っていた記録が、止めた時間に始まって後まで続くなら残す（後ろの時間の事情が消えないように）。
/// 1 日の画面は、止める直前のアプリを、止めている間ずっと使っていた事にしない。
#[tokio::test]
async fn sleep_past_the_pause_is_kept_and_usage_stops_at_the_pause() {
    // 1 日の画面は本物の「今」で切るので、過ぎた日に置く
    let noon = || t("2026-06-10T03:00:00Z");
    let b = Bench::new().await.at(noon());
    let before = json!({"kind": "foreground", "app_name": "Browser", "process_name": "b", "exe_path": "b", "title": "x"});
    assert!(is_stored(
        &b.ingest(b.record("c02-window", noon() - h(1), before))
            .await
    ));
    b.stop(&["pc_window"], None, noon() + h(3)).await;
    let later = b.at(noon() + h(9));
    let at = noon() + h(2);
    let slept = |until: DateTime<Utc>| json!({"kind": "powered-off", "at": at, "range_end": until});
    assert!(is_paused(
        &later
            .ingest(b.record("c02-window", at, slept(noon() + h(3))))
            .await
    ));
    assert!(is_stored(
        &later
            .ingest(b.record("c02-window", at, slept(noon() + h(8))))
            .await
    ));
    let (_, day) = later
        .send(
            true,
            Method::GET,
            &format!("/day?date=2026-06-10&user_id={}", b.user),
            Value::Null,
        )
        .await;
    let text = day.to_string();
    let used: i64 = day["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["summary"]["pc"]["seconds"].as_i64())
        .sum();
    assert_eq!(used, 3600, "{text}");
}

/// 外部の識別子で更新される記録（PC の履歴）: 止める前の訪問の更新は今までどおり当たり、
/// 止めた時間へ時刻が動く更新は当てずに前の版を残す。
#[tokio::test]
async fn updates_do_not_move_a_record_into_the_pause() {
    let b = Bench::new().await;
    let visit = |at: DateTime<Utc>, n: i64| {
        let mut r = b.record("c02-browser-history", at, json!({"n": n}));
        r["external_id"] = json!(format!("visit-{}", b.user));
        r
    };
    assert!(is_stored(&b.ingest(visit(noon() - h(1), 1)).await));
    b.stop(&["pc_browser"], None, noon() + h(3)).await;
    assert!(is_stored(&b.ingest(visit(noon() - h(1), 2)).await));
    assert!(is_paused(&b.ingest(visit(noon() + h(1), 3)).await));
    let got: (Value, DateTime<Utc>) =
        sqlx::query_as("SELECT payload, event_time FROM core.event WHERE user_id = $1")
            .bind(b.user)
            .fetch_one(&b.app.pool)
            .await
            .unwrap();
    assert_eq!(got, (json!({"n": 2}), noon() - h(1)));
}

/// 写真: 記録も原本もサーバに残らず、携帯は 1 回の問い合わせで送り終える。止める前に撮った写真は今までどおり。
#[tokio::test]
async fn paused_photos_leave_neither_record_nor_original() {
    let tmp = media_tests::Tmp::new();
    let b = Bench::with(media_tests::app_with(tmp.made()).await).await;
    b.stop(&["media"], None, noon() + h(3)).await;
    let files = || {
        walk(&tmp.root())
            .into_iter()
            .filter(|p| p.is_file())
            .count()
    };
    for source in ["c01-photo", "c01-screenshot", "c01-video"] {
        let bytes = media_tests::unique_bytes(source);
        let sha = media_tests::sha_of(&bytes);
        let uri = format!("/media/originals/{sha}?user_id={}", b.user);
        // 原本が記録より先に届いたとき（今までどおり「記録がまだ無い」）も、何も置かない
        assert_eq!(
            b.original(Method::PUT, &uri, &bytes).await,
            StatusCode::CONFLICT
        );
        let at = (noon() + h(1)).to_rfc3339();
        let item = media_tests::record(b.user, source, &sha, "a.jpg", &at, json!({}));
        assert!(is_paused(&b.ingest(item).await), "{source}");
        assert_eq!(b.original(Method::HEAD, &uri, &[]).await, StatusCode::OK);
        assert_eq!(b.original(Method::PUT, &uri, &bytes).await, StatusCode::OK);
        assert_eq!(files(), 0, "{source} の原本が置かれた");
        // 「送れなかった」の報告も残さない
        let missing = json!([{"id": Uuid::new_v4(), "user_id": b.user, "logical_source": source, "device_id": "d",
                              "sha256": sha, "reason": "too_large", "noticed_at": noon()}]);
        let (code, _) = b.send(false, Method::POST, "/media/missing", missing).await;
        assert_eq!(code, StatusCode::OK);
    }
    for table in ["core.event", "core.media_original", "core.media_missing"] {
        let n: i64 =
            sqlx::query_scalar(&format!("SELECT count(*) FROM {table} WHERE user_id = $1"))
                .bind(b.user)
                .fetch_one(&b.app.pool)
                .await
                .unwrap();
        assert_eq!(n, 0, "{table}");
    }
    let bytes = media_tests::unique_bytes("before");
    let sha = media_tests::sha_of(&bytes);
    let uri = format!("/media/originals/{sha}?user_id={}", b.user);
    let at = (noon() - h(1)).to_rfc3339();
    let item = media_tests::record(b.user, "c01-photo", &sha, "b.jpg", &at, json!({}));
    assert!(is_stored(&b.ingest(item).await));
    assert_eq!(
        b.original(Method::HEAD, &uri, &[]).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        b.original(Method::PUT, &uri, &bytes).await,
        StatusCode::CREATED
    );
    assert_eq!(files(), 1);
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        }
        out.push(path);
    }
    out
}

impl Bench {
    async fn original(&self, method: Method, uri: &str, bytes: &[u8]) -> StatusCode {
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
            .body(Body::from(bytes.to_vec()))
            .unwrap();
        router(self.app.clone())
            .oneshot(req)
            .await
            .unwrap()
            .status()
    }
}

/// 止める操作と取り込みが同時に走っても、止めた時間の記録が見えて残ることは無い。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ingest_and_stop_race_leaves_nothing_visible() {
    for _ in 0..8 {
        let b = std::sync::Arc::new(Bench::new().await);
        let sends: Vec<_> = (0..12)
            .map(|n| {
                let b = b.clone();
                tokio::spawn(async move { b.location(noon() + Duration::minutes(n)).await })
            })
            .collect();
        b.stop(&["location"], None, noon() + h(3)).await;
        for s in sends {
            assert_eq!(s.await.unwrap()["accepted"], true);
        }
        assert_eq!(b.live("c01-location").await, Vec::<DateTime<Utc>>::new());
    }
}

// ------------------------------------------------------------------ 携帯の操作が後から届く

/// 圏外で止めた分が後から届くと、その間にもう入っていた PC の記録を隠す（本文は残す）。前後と別の種類は動かさない。
/// 続いて「途中で再開していた」が届くと、再開した後の分は戻る。
// Scenario: 圏外の携帯で早めに再開した事が後から届く
#[tokio::test]
async fn a_late_phone_pause_hides_what_already_arrived() {
    let b = Bench::new().await;
    for n in 0..6 {
        let item = b.record(
            "c02-window",
            noon() + h(n),
            json!({"kind": "foreground", "n": n}),
        );
        assert!(is_stored(&b.ingest(item).await));
        assert!(is_stored(&b.location(noon() + h(n)).await));
    }
    let late = b.at(noon() + h(10));
    let pause = Uuid::new_v4();
    let mut start = late.phone_op(pause, "start", noon() + h(1));
    start["kinds"] = json!(["pc_window"]);
    start["end_at"] = json!(noon() + h(5));
    let got = late.op(false, start.clone()).await;
    assert_eq!(got["accepted"], true, "{got}");
    let hours = |v: &[i64]| v.iter().map(|n| noon() + h(*n)).collect::<Vec<_>>();
    assert_eq!(late.live("c02-window").await, hours(&[0, 5]));
    assert_eq!(late.live("c01-location").await.len(), 6);
    let bodies: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.event WHERE user_id = $1 AND deleted_by = 'user:pause' AND raw <> ''",
    )
    .bind(b.user)
    .fetch_one(&b.app.pool)
    .await
    .unwrap();
    assert_eq!(bodies, 4);

    // 送り直しは重複。中身が違えば断る
    let again = late.op(false, start.clone()).await;
    assert_eq!(
        (&again["accepted"], &again["duplicate"]),
        (&json!(true), &json!(true))
    );
    start["end_at"] = json!(noon() + h(6));
    assert_eq!(late.op(false, start).await["error"], "id_reused");

    let resume = late.phone_op(pause, "resume", noon() + h(3));
    assert_eq!(late.op(false, resume).await["accepted"], true);
    assert_eq!(late.live("c02-window").await, hours(&[0, 3, 4, 5]));
    let open: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM core.deletion_ledger WHERE user_id = $1 AND cause_event_id = $2 ORDER BY seq",
    )
    .bind(b.user)
    .bind(pause)
    .fetch_all(&b.app.pool)
    .await
    .unwrap();
    assert_eq!(open.iter().filter(|a| *a == "erase").count(), 4);
    assert_eq!(open.iter().filter(|a| *a == "restore").count(), 2);
}

/// 書庫の記録（訪問・位置・Chrome の履歴）と 1 日の集計も、後から届いた停止で隠れ、早い再開で戻る。
/// 稼働状況の日は、隠れた分だけでできていれば「記録あり」と言わない。
#[tokio::test]
async fn a_late_pause_hides_archive_records_and_daily_totals() {
    let b = Bench::new().await;
    sqlx::query("UPDATE core.source SET collection_started_on = least(collection_started_on, '2026-01-01') WHERE logical_source = 'c01-location'")
        .execute(&b.app.pool)
        .await
        .unwrap();
    let old = t("1970-01-01T00:00:00Z");
    let at = |n: i64| noon() + h(n);
    // 早い側は 1 時、遅い側は 4 時。0 時から 6 時まで止め、後で「3 時に再開していた」と届く
    for n in [1, 4] {
        let visit = json!({"end_time": at(n + 1).to_rfc3339()});
        b.archive("c03-timeline-visit", at(n), visit).await;
        b.archive(
            "c03-legacy-location",
            at(n),
            json!({"lat": 35.0, "lon": 139.0}),
        )
        .await;
        b.archive("c03-chrome-history", at(n), json!({"url": n.to_string()}))
            .await;
        let daily = json!({"granularity": "daily", "package": "x", "begin": at(n - 1), "end": at(n),
                           "last_used": old, "last_visible": old, "last_foreground_service_used": old});
        assert!(is_stored(
            &b.ingest(b.record("c01-app-usage-rollup", at(n), daily))
                .await
        ));
        assert!(is_stored(&b.location(at(n)).await));
    }
    let sources = [
        "c03-timeline-visit",
        "c03-legacy-location",
        "c03-chrome-history",
        "c01-app-usage-rollup",
        "c01-location",
    ];
    let late = b.at(noon() + h(24));
    let pause = Uuid::new_v4();
    let mut start = late.phone_op(pause, "start", noon());
    start["kinds"] = json!(["location", "pc_browser", "app_usage"]);
    start["end_at"] = json!(at(6));
    let resume = late.phone_op(pause, "resume", at(3));
    for (op, want, recorded) in [
        (None, vec![at(1), at(4)], true),
        (Some(start), vec![], false),
        (Some(resume), vec![at(4)], true),
    ] {
        if let Some(op) = op {
            assert_eq!(late.op(false, op).await["accepted"], true);
        }
        for source in sources {
            assert_eq!(late.live(source).await, want, "{source}");
        }
        let day = late.cell("c01-location", "2027-06-10").await;
        assert_eq!(day["state"] == "recorded", recorded, "{day}");
    }
}

/// 週・月・年の合計は、最後に使った時刻が止めた時間の中の物だけ、後から届いた停止で隠れ、早い再開で戻る。
#[tokio::test]
async fn a_late_pause_hides_totals_last_used_inside_it() {
    let b = Bench::new().await;
    let end = |n: i64| noon() + h(24) + Duration::minutes(n);
    for (n, used) in [(0, noon() - h(1)), (1, noon() + h(1)), (2, noon() + h(4))] {
        let total = json!({"granularity": "weekly", "package": "x", "begin": end(n) - h(24 * 7), "end": end(n),
                           "last_used": used, "last_visible": used, "last_foreground_service_used": used});
        let item = b.record("c01-app-usage-rollup", end(n), total);
        assert!(is_stored(&b.ingest(item).await));
    }
    let late = b.at(noon() + h(48));
    let pause = Uuid::new_v4();
    let mut start = late.phone_op(pause, "start", noon());
    start["kinds"] = json!(["app_usage"]);
    start["end_at"] = json!(noon() + h(6));
    assert_eq!(late.op(false, start).await["accepted"], true);
    assert_eq!(late.live("c01-app-usage-rollup").await, [end(0)]);
    let resume = late.phone_op(pause, "resume", noon() + h(3));
    assert_eq!(late.op(false, resume).await["accepted"], true);
    assert_eq!(late.live("c01-app-usage-rollup").await, [end(0), end(2)]);
}

/// 隠した記録は、読み出しの口（一覧・1 日の記録・滞在の時間の件数）と書き出しのどれにも出ない。前の版も出ない。
/// 早い再開が届くと、どれにもまた出る。
#[tokio::test]
async fn hidden_records_leave_every_reader_and_the_export() {
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    let stay: Uuid = sqlx::query_scalar(
        "SELECT id FROM core.event WHERE user_id = $1 AND logical_source = 's01-stay'",
    )
    .bind(b.user)
    .fetch_one(&b.app.pool)
    .await
    .unwrap();
    let mut ids = Vec::new();
    for minute in [10, 30] {
        let at = noon() + Duration::minutes(minute);
        let app = json!({"event_type": 1, "package": "p", "app_label": "a"});
        let window = json!({"kind": "foreground", "app_name": "Browser", "process_name": "b", "exe_path": "b", "title": "x"});
        for (source, payload) in [("c01-app-usage", app), ("c02-window", window)] {
            let item = b.record(source, at, payload);
            ids.push(item["id"].as_str().unwrap().to_owned());
            assert!(is_stored(&b.ingest(item).await));
        }
        // 1 回更新された訪問（前の版が 1 つある）
        let visit = |n: i64| {
            let page = json!({"kind": "visit", "at": at, "browser": "Chrome", "title": n.to_string(), "url": "https://example.com/"});
            let mut r = b.record("c02-browser-history", at, page);
            r["external_id"] = json!(format!("{minute}-{}", b.user));
            r
        };
        let first = b.ingest(visit(1)).await;
        ids.push(first["id"].as_str().unwrap().to_owned());
        assert!(is_stored(&b.ingest(visit(2)).await));
    }
    let all = ids;
    // 口ごとに、出た番号（記録・書き出しの記録・書き出しの前の版の親）と、滞在の時間の件数
    let seen = |full: Vec<String>| {
        let b = &b;
        async move {
            let get = |uri: String| async move {
                let (code, body) = b.send(true, Method::GET, &uri, Value::Null).await;
                assert_eq!(code, StatusCode::OK, "{uri}: {body}");
                body
            };
            let shown = |text: String| -> Vec<String> {
                full.iter().filter(|i| text.contains(*i)).cloned().collect()
            };
            let day = "2027-06-10";
            let events = get(format!("/events?from={day}T00:00:00Z&to={day}T12:00:00Z")).await;
            let records = get(format!("/day/records?date={day}&user_id={}", b.user)).await;
            let detail = get(format!("/stays/detail?stay_id={stay}&user_id={}", b.user)).await;
            let counts: i64 = detail["counts"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c["logical_source"] != "c01-location")
                .map(|c| c["count"].as_i64().unwrap())
                .sum();
            let (_dir, zip) = crate::export_file_tests::export_once(&b.app.pool).await;
            let lines = |name| {
                let rows = crate::export_file_tests::scan(&zip, name, "2027-06-10");
                shown(json!(rows).to_string())
            };
            (
                [
                    shown(events.to_string()),
                    shown(records.to_string()),
                    lines("events.jsonl"),
                ],
                lines("event_versions.jsonl"),
                counts,
            )
        }
    };
    let every = |v: &[String]| [v.to_vec(), v.to_vec(), v.to_vec()];
    let versions = |n: &[usize]| n.iter().map(|i| all[*i].clone()).collect::<Vec<_>>();
    assert_eq!(seen(all.clone()).await, (every(&all), versions(&[2, 5]), 6));

    let late = b.at(noon() + h(10));
    let pause = Uuid::new_v4();
    let mut start = late.phone_op(pause, "start", noon());
    start["kinds"] = json!(["app_usage", "pc_window", "pc_browser"]);
    start["end_at"] = json!(noon() + h(1));
    assert_eq!(late.op(false, start).await["accepted"], true);
    assert_eq!(seen(all.clone()).await, (every(&[]), vec![], 0));

    let resume = late.phone_op(pause, "resume", noon() + Duration::minutes(20));
    assert_eq!(late.op(false, resume).await["accepted"], true);
    let back = &all[3..];
    assert_eq!(seen(all.clone()).await, (every(back), versions(&[5]), 3));
}

/// 携帯のアプリの使用時間も、止めた所で打ち切る（止めた後の時間を、止める直前のアプリの使用にしない）。
#[tokio::test]
async fn phone_usage_stops_at_the_pause() {
    // 1 日の画面は本物の「今」で切るので、過ぎた日に置く
    let noon = t("2026-06-10T03:00:00Z");
    let b = Bench::new().await.at(noon);
    let app = json!({"event_type": 1, "package": "p", "app_label": "a"});
    let at = noon - Duration::minutes(4);
    assert!(is_stored(
        &b.ingest(b.record("c01-app-usage", at, app)).await
    ));
    let used = || async {
        let uri = format!("/day?date=2026-06-10&user_id={}", b.user);
        let (_, day) = b.send(true, Method::GET, &uri, Value::Null).await;
        let rows = day["entries"].as_array().unwrap().clone();
        rows.iter()
            .filter_map(|e| e["summary"]["phone"]["seconds"].as_i64())
            .sum::<i64>()
    };
    assert_eq!(used().await, 600);
    b.stop(&["app_usage"], None, noon + h(3)).await;
    assert_eq!(used().await, 240);
}

/// 後から届いた停止で位置を隠したら、その日の滞在も作り直る（止めた時間に居た場所が滞在に残らない）。
#[tokio::test]
async fn a_late_pause_rebuilds_stays() {
    let b = Bench::new().await;
    for n in 0..60 {
        assert!(is_stored(&b.location(noon() + Duration::minutes(n)).await));
    }
    let stays = "SELECT count(*) FROM core.event WHERE user_id = $1 AND logical_source = 's01-stay' AND deleted_at IS NULL";
    let count = || async {
        sqlx::query_scalar::<_, i64>(stays)
            .bind(b.user)
            .fetch_one(&b.app.pool)
            .await
            .unwrap()
    };
    assert_eq!(count().await, 1);
    let late = b.at(noon() + h(10));
    let mut start = late.phone_op(Uuid::new_v4(), "start", noon());
    start["kinds"] = json!(["location"]);
    start["end_at"] = json!(noon() + h(1));
    assert_eq!(late.op(false, start).await["accepted"], true);
    assert_eq!(late.live("c01-location").await.len(), 0);
    assert_eq!(count().await, 0);
}

/// 滞在の途中だけを止めると、滞在は前と後ろに分かれる。止めていなかった事が後から届くと、元の 1 つに戻る。
#[tokio::test]
async fn a_late_pause_splits_a_stay_and_an_early_resume_joins_it() {
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    let at = |n: i64| noon() + Duration::minutes(n);
    assert_eq!(b.stays().await, [(at(0), at(59))]);
    let late = b.at(noon() + h(10));
    let pause = Uuid::new_v4();
    let mut start = late.phone_op(pause, "start", at(20));
    start["kinds"] = json!(["location"]);
    start["end_at"] = json!(at(40));
    assert_eq!(late.op(false, start).await["accepted"], true);
    assert_eq!(b.stays().await, [(at(0), at(19)), (at(40), at(59))]);
    let resume = late.phone_op(pause, "resume", at(20));
    assert_eq!(late.op(false, resume).await["accepted"], true);
    assert_eq!(b.stays().await, [(at(0), at(59))]);
}

/// 滞在は、止めた時間をまたいでつながらない。止めた時間が短くて、前後の位置の間隔が「記録が無い」とみなす幅に届かなくても、
/// 隠れる位置が 1 件も無くても同じ。1 日の画面でも、止めた時間を挟む間は「記録なし」になる。
// Scenario: 短く止めても、滞在は止めた時間をまたがない
// Scenario: 短く止めた時間は移動でなく記録なしになる
#[tokio::test]
async fn stays_never_span_a_pause() {
    let sec = |n: i64| noon() + Duration::seconds(n);
    // (止め始め, 再開, 前の滞在の終わり, 後の滞在の始まり)
    let cases = [
        (sec(1200), sec(1200 + 480), sec(1140), sec(1680)), // 8 分。8 件隠れる
        (sec(1210), sec(1240), sec(1200), sec(1260)), // 30 秒。位置と位置の間で、隠れる物が無い
    ];
    for (s, e, end, begin) in cases {
        let b = Bench::new().await;
        b.hour_at_one_place().await;
        assert_eq!(b.stays().await, [(sec(0), sec(3540))]);
        let late = b.at(noon() + h(10));
        let pause = Uuid::new_v4();
        let mut start = late.phone_op(pause, "start", s);
        start["kinds"] = json!(["location"]);
        start["end_at"] = json!(e);
        assert_eq!(late.op(false, start).await["accepted"], true);
        let split = [(sec(0), end), (begin, sec(3540))];
        assert_eq!(b.stays().await, split);
        assert_eq!(b.day_kinds(end, begin).await, ["no-record"]);
        // 始まる前に取り消した事にする再開
        let resume = late.phone_op(pause, "resume", s);
        assert_eq!(late.op(false, resume).await["accepted"], true);
        assert_eq!(b.stays().await, [(sec(0), sec(3540))]);

        // 先に止めていて、その後に前後の位置が届く
        let b = Bench::new().await;
        b.stop(&["location"], Some(s), e).await;
        for n in 0..60 {
            let at = noon() + Duration::minutes(n);
            assert_eq!(is_paused(&b.location(at).await), s <= at && at < e);
        }
        assert_eq!(b.stays().await, split);
        assert_eq!(b.day_kinds(end, begin).await, ["no-record"]);
    }
}

/// 延ばした分・日付の境目・端末の進んだ時計・いま止めている間でも、滞在は止めた時間をまたがない。
#[tokio::test]
async fn stays_follow_the_edges_of_a_pause() {
    let min = |n: i64| noon() + Duration::minutes(n);
    // 延ばす。延ばした分で隠れる位置は無い
    let b = Bench::new().await;
    for n in (0..20).chain(28..60) {
        assert!(is_stored(&b.location(min(n)).await));
    }
    assert_eq!(b.stays().await, [(min(0), min(59))]);
    let late = b.at(noon() + h(10));
    let pause = Uuid::new_v4();
    let mut start = late.phone_op(pause, "start", min(20));
    start["kinds"] = json!(["location"]);
    start["end_at"] = json!(min(24));
    let mut extend = late.phone_op(pause, "extend", min(22));
    extend["end_at"] = json!(min(28));
    for op in [start, extend] {
        assert_eq!(late.op(false, op).await["accepted"], true);
        assert_eq!(b.stays().await, [(min(0), min(19)), (min(28), min(59))]);
    }

    // 日本時間の 0 時ちょうどから 5 分
    let b = Bench::new().await;
    let night = |n: i64| noon() + h(12) + Duration::minutes(n);
    for n in -30..30 {
        assert!(is_stored(&b.location(night(n)).await));
    }
    let late = b.at(noon() + h(24));
    let mut start = late.phone_op(Uuid::new_v4(), "start", night(0));
    start["kinds"] = json!(["location"]);
    start["end_at"] = json!(night(5));
    assert_eq!(late.op(false, start).await["accepted"], true);
    assert_eq!(
        b.stays().await,
        [(night(-30), night(-1)), (night(5), night(29))]
    );

    // 端末の時計がサーバより 30 分進んでいて、止めた時間も位置も「先の時刻」にある
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    let mut start = b.phone_op(Uuid::new_v4(), "start", min(20) + Duration::seconds(10));
    start["sent_at"] = json!(min(30));
    start["kinds"] = json!(["location"]);
    start["end_at"] = json!(min(20) + Duration::seconds(40));
    assert_eq!(b.op(false, start).await["accepted"], true);
    assert_eq!(b.stays().await, [(min(0), min(20)), (min(21), min(59))]);

    // いま止めている間の、今日の並びの終わり
    let b = Bench::new().await;
    for n in 0..20 {
        assert!(is_stored(&b.location(min(n)).await));
    }
    let tail = || async {
        let day = crate::stay_store::jst_date(noon());
        let view = crate::stay_store::day_view(&b.app.pool, b.user, day, min(24))
            .await
            .unwrap();
        let last = view.entries.last().unwrap().clone();
        (json!(last.kind), last.end)
    };
    assert_eq!(tail().await, (json!("stay"), min(19)));
    b.stop(&["location"], Some(min(20)), min(50)).await;
    assert_eq!(tail().await, (json!("no-record"), min(24)));
}

/// 停止より先に消してあった滞在を戻しても、止めた時間をまたいだ形では見えない。その日を作り直せない時は、何も戻さずに断る。
#[tokio::test]
async fn a_restored_stay_does_not_span_the_pause() {
    let min = |n: i64| noon() + Duration::minutes(n);
    let good = Bench::new().await;
    // 戻した事を確定した後の作り直しは、いつも失敗する
    let b = Bench {
        app: App {
            stays: crate::StayRebuilder::from_fn(|_, _, _| {
                Box::pin(async { anyhow::bail!("確定の後の作り直しは走らない") })
            }),
            ..good.app.clone()
        },
        cookie: good.cookie.clone(),
        ..good
    };
    good.hour_at_one_place().await;
    b.erase_all().await;
    let pause = Uuid::new_v4();
    b.late(pause, "start").await;
    b.late(pause, "resume").await;
    let stay: Uuid = sqlx::query_scalar(
        "SELECT id FROM core.event WHERE user_id = $1 AND logical_source = 's01-stay' AND deleted_by = 'user'",
    )
    .bind(b.user)
    .fetch_one(&b.app.pool)
    .await
    .unwrap();
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(true));
    let body = json!({"stay_ids": [stay], "user_id": b.user});
    let (code, _) = b.send(true, Method::POST, "/stays/restore", body).await;
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(false));
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    assert!(b.stays().await.is_empty());
    assert_eq!(b.live("c01-location").await.len(), 0);

    b.restore(stay).await;
    assert_eq!(b.stays().await, [(min(0), min(19)), (min(25), min(59))]);
    assert_eq!(b.live("c01-location").await.len(), 55);
}

/// ほかの種類だけを止めた時は、滞在は分かれない。
#[tokio::test]
async fn pausing_other_kinds_does_not_split_stays() {
    let b = Bench::new().await;
    // 本人が選んで止めたのではない、端末が言う停止も、滞在を分けない（今までどおり、位置の間隔で見る）
    sqlx::query(
        "INSERT INTO core.coverage_span (id, user_id, logical_source, kind, started_at, ended_at)
         VALUES (gen_random_uuid(), $1, 'c01-location', 'stopped', $2, $3)",
    )
    .bind(b.user)
    .bind(noon() + Duration::minutes(40))
    .bind(noon() + Duration::minutes(45))
    .execute(&b.app.pool)
    .await
    .unwrap();
    b.stop(
        &["media", "app_usage", "pc_window", "pc_browser"],
        Some(noon() + Duration::minutes(20)),
        noon() + Duration::minutes(28),
    )
    .await;
    b.hour_at_one_place().await;
    assert_eq!(b.stays().await, [(noon(), noon() + Duration::minutes(59))]);
}

/// 滞在を作り直せなくても、停止は効く（作り直しの失敗で、止める操作を断らない）。止めた時間に重なる滞在は見えなくなり、
/// 後で作り直せると同じ番号で戻る。確定の後の仕事に頼らないので、直後に止まっても同じ。
// Scenario: 滞在を作り直せなくても止まり、止めた時間に重なる滞在は見えなくなる
#[tokio::test]
async fn a_late_pause_hides_stays_it_cannot_rebuild() {
    let good = Bench::new().await;
    // 操作を確定した後の作り直しは、いつも失敗する（確定の直後にサーバが止まったのと同じ）
    let b = Bench {
        app: App {
            stays: crate::StayRebuilder::from_fn(|_, _, _| {
                Box::pin(async { anyhow::bail!("確定の後の作り直しは走らない") })
            }),
            ..good.app.clone()
        },
        cookie: good.cookie.clone(),
        ..good
    };
    good.hour_at_one_place().await;
    for n in 0..60 {
        // 同じ日の、止めない時間の滞在
        let far = json!({"lat": 36.0, "lon": 139.0});
        let at = noon() + h(3) + Duration::minutes(n);
        assert!(is_stored(
            &good.ingest(good.record("c01-location", at, far)).await
        ));
    }
    let state = || async {
        let stays: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM core.event WHERE user_id = $1 AND logical_source = 's01-stay' AND deleted_at IS NULL
              ORDER BY event_time",
        )
        .bind(b.user)
        .fetch_all(&b.app.pool)
        .await
        .unwrap();
        (b.live("c01-location").await.len(), stays)
    };
    let (count, stays) = state().await;
    assert_eq!((count, stays.len()), (120, 2));
    let pause = Uuid::new_v4();
    let late = b.at(noon() + h(10));
    let mut start = late.phone_op(pause, "start", noon());
    start["kinds"] = json!(["location", "pc_window"]);
    start["end_at"] = json!(noon() + h(1));
    // 始まる前に取り消した事にする再開（隠した記録が全部戻る）
    let resume = late.phone_op(pause, "resume", noon());
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(true));
    assert_eq!(late.op(false, start).await["accepted"], true);
    assert_eq!(state().await, (60, vec![stays[1]]));
    // 操作・隠した位置・隠した滞在は、同じまとまりで書かれている（途中で止まっても、片方だけにならない）。
    // 滞在は savepoint の中で書かれて `xmin` が違うので、1 つのまとまりの中で変わらない `now()` で見る
    let together: (bool, bool) = sqlx::query_as(
        "SELECT bool_and(l.xmin::text = p.xmin::text), bool_and(l.deleted_at = s.deleted_at)
           FROM core.event l, core.event s, core.pause_op p
          WHERE l.user_id = $1 AND l.deleted_by = 'user:pause' AND s.id = $2 AND p.user_id = $1",
    )
    .bind(b.user)
    .bind(stays[0])
    .fetch_one(&b.app.pool)
    .await
    .unwrap();
    assert_eq!(together, (true, true));
    assert_eq!(late.op(false, resume).await["accepted"], true);
    assert_eq!(state().await, (120, vec![stays[1]]));
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(false));
    crate::stay_store::rebuild_all(&b.app.pool, b.user)
        .await
        .unwrap();
    assert_eq!(state().await, (120, stays));
}

/// 作り直せない時に隠すのは、止めた時間 `[始まり, 終わり)` に重なる滞在だけ。最後の位置が止め始めと同じ時刻なら隠し、
/// 最初の位置が再開と同じ時刻なら隠さない。
#[tokio::test]
async fn stays_that_only_touch_the_end_of_the_pause_are_kept() {
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    for n in 0..60 {
        assert!(is_stored(
            &b.location(noon() + h(3) + Duration::minutes(n)).await
        ));
    }
    assert_eq!(b.live("s01-stay").await, [noon(), noon() + h(3)]);
    let late = b.at(noon() + h(10));
    let mut start = late.phone_op(Uuid::new_v4(), "start", noon() + Duration::minutes(59));
    start["kinds"] = json!(["location"]);
    start["end_at"] = json!(noon() + h(3));
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(true));
    assert_eq!(late.op(false, start).await["accepted"], true);
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(false));
    assert_eq!(b.live("s01-stay").await, [noon() + h(3)]);
}

/// 位置を止めていなければ、滞在を作り直せない時も、滞在は隠れない（書庫の Chrome の履歴は、作り直しが印を付ける対象）。
#[tokio::test]
async fn a_browser_pause_keeps_stays_it_cannot_rebuild() {
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    let page = json!({"url": "https://example.com/", "title": "x"});
    b.archive("c03-chrome-history", noon() + Duration::minutes(5), page)
        .await;
    assert_eq!(b.live("c03-chrome-history").await.len(), 1);
    let late = b.at(noon() + h(10));
    let mut start = late.phone_op(Uuid::new_v4(), "start", noon());
    start["kinds"] = json!(["pc_browser"]);
    start["end_at"] = json!(noon() + h(1));
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(true));
    assert_eq!(late.op(false, start).await["accepted"], true);
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(false));
    assert_eq!(b.live("c03-chrome-history").await.len(), 0);
    assert_eq!(b.live("c01-location").await.len(), 60);
    assert_eq!(b.live("s01-stay").await.len(), 1);
}

/// 長い操作が走っている間の送り直しは、接続を握り続けずに「あとで」と答える。
#[tokio::test]
async fn a_pause_does_not_wait_forever_for_another() {
    let b = Bench::new().await;
    let pause = Uuid::new_v4();
    let mut start = b.phone_op(pause, "start", noon());
    start["kinds"] = json!(["location"]);
    start["end_at"] = json!(noon() + h(1));
    assert_eq!(b.op(false, start).await["accepted"], true);
    let mut busy = b.app.pool.begin().await.unwrap();
    crate::pause::lock_exclusive(&mut busy, b.user)
        .await
        .unwrap();
    let resume = json!([b.phone_op(pause, "resume", noon())]);
    let limit = std::time::Duration::from_secs(12);
    let sent = b.send(false, Method::POST, "/pauses", resume.clone());
    let (code, _) = tokio::time::timeout(limit, sent)
        .await
        .expect("操作が待ち続けている");
    assert_eq!(code, StatusCode::SERVICE_UNAVAILABLE);
    busy.rollback().await.unwrap();

    // 諦めるのは操作どうしの順番待ちだけ。始まった操作は、滞在の側の錠を待ってでも終える
    let mut stays = b.app.pool.begin().await.unwrap();
    crate::withhold::lock_user(&mut stays, b.user)
        .await
        .unwrap();
    let release = async {
        tokio::time::sleep(std::time::Duration::from_secs(8)).await;
        stays.rollback().await.unwrap();
    };
    let ((code, got), ()) = tokio::join!(b.send(false, Method::POST, "/pauses", resume), release);
    assert_eq!((code, &got[0]["accepted"]), (StatusCode::OK, &json!(true)));
}

/// 滞在に関わらない種類の停止は、滞在を作り直せない時も受ける。
#[tokio::test]
async fn a_pause_without_places_does_not_need_the_stays() {
    let b = Bench::new().await;
    let window = json!({"kind": "foreground", "app_name": "Browser", "process_name": "b", "exe_path": "b", "title": "x"});
    let window = b.record("c02-window", noon(), window);
    assert!(is_stored(&b.ingest(window).await));
    let late = b.at(noon() + h(10));
    let pause = Uuid::new_v4();
    let mut start = late.phone_op(pause, "start", noon());
    start["kinds"] = json!(["pc_window"]);
    start["end_at"] = json!(noon() + h(1));
    let resume = late.phone_op(pause, "resume", noon());
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(true));
    for (op, left) in [(start, 0), (resume, 1)] {
        assert_eq!(late.op(false, op).await["accepted"], true);
        assert_eq!(late.live("c02-window").await.len(), left);
        // 作り直しは、始める前に基準の行を作る。無いので、作り直しを始めてもいない
        assert_eq!(b.criteria().await, 0);
    }
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(false));
}

/// 何日も止めた時の、始まりの日でも終わりの日でもない日の滞在も、隠れて、早い再開で戻る。
#[tokio::test]
async fn a_long_pause_reaches_the_days_in_the_middle() {
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    let whole = [(noon(), noon() + Duration::minutes(59))];
    assert_eq!(b.stays().await, whole);
    let late = b.at(noon() + h(24 * 5));
    let pause = Uuid::new_v4();
    let mut start = late.phone_op(pause, "start", noon() - h(48));
    start["kinds"] = json!(["location"]);
    start["end_at"] = json!(noon() + h(48));
    assert_eq!(late.op(false, start).await["accepted"], true);
    assert!(b.stays().await.is_empty());
    let resume = late.phone_op(pause, "resume", noon() - h(48));
    assert_eq!(late.op(false, resume).await["accepted"], true);
    assert_eq!(b.stays().await, whole);
}

/// 前の基準で滞在の元だったソースを止めた時も、作り直せなければ重なる滞在を隠す（前の基準で作った滞在が残りうる）。
#[tokio::test]
async fn sources_of_older_criteria_count_as_places() {
    let b = Bench::new().await;
    for sources in [["c02-window"], ["c01-location"]] {
        sqlx::query(
            "INSERT INTO core.stay_criteria (user_id, radius_m, min_minutes, gap_minutes, sources, server_version)
             VALUES ($1, 100, 10, 10, $2, 't')",
        )
        .bind(b.user)
        .bind(sources.map(str::to_owned).to_vec())
        .execute(&b.app.pool)
        .await
        .unwrap();
    }
    b.hour_at_one_place().await;
    let window = json!({"kind": "foreground", "app_name": "Browser", "process_name": "b", "exe_path": "b", "title": "x"});
    assert!(is_stored(
        &b.ingest(b.record("c02-window", noon(), window)).await
    ));
    assert_eq!(b.live("s01-stay").await.len(), 1);
    let late = b.at(noon() + h(10));
    let mut start = late.phone_op(Uuid::new_v4(), "start", noon());
    start["kinds"] = json!(["pc_window"]);
    start["end_at"] = json!(noon() + h(1));
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(true));
    assert_eq!(late.op(false, start).await["accepted"], true);
    crate::stay_store::FAIL_REBUILD_IN.with(|f| f.set(false));
    assert_eq!(b.live("s01-stay").await.len(), 0);
}

/// 携帯の時計が 10 分進んでいても、すぐ届いたか後で届いたかで答えが変わらない。画面からの再開も効く。
#[tokio::test]
async fn a_fast_phone_clock_gives_one_answer() {
    let fast = Duration::minutes(10);
    let mut answers = Vec::new();
    for late in [false, true] {
        let b = Bench::new().await;
        let pause = Uuid::new_v4();
        for (action, at) in [("start", noon()), ("resume", noon() + Duration::minutes(5))] {
            let server = b.at(if late { noon() + h(6) } else { at });
            let mut op = server.phone_op(pause, action, at + fast);
            op["sent_at"] = json!(server.now + fast);
            if action == "start" {
                op["kinds"] = json!(["location"]);
                op["end_at"] = json!(noon() + h(3));
            }
            assert_eq!(server.op(false, op).await["accepted"], true);
        }
        let uri = format!("/pauses?user_id={}", b.user);
        let (_, got) = b.send(true, Method::GET, &uri, Value::Null).await;
        answers.push(got["kinds"][0]["spans"].clone());
    }
    assert_eq!(answers[0].as_array().unwrap().len(), 1);
    assert_eq!(answers[0], answers[1]);

    let b = Bench::new().await;
    let pause = Uuid::new_v4();
    let mut start = b.phone_op(pause, "start", noon() + fast);
    start["sent_at"] = json!(noon() + fast);
    start["kinds"] = json!(["location"]);
    start["end_at"] = json!(noon() + h(8));
    assert_eq!(b.op(false, start).await["accepted"], true);
    let one = b.at(noon() + Duration::minutes(1));
    assert_eq!(
        one.op(true, one.web_op(pause, "resume", None)).await["accepted"],
        true
    );
    assert!(is_stored(&one.location(noon() + h(1)).await));
    // 長さの無い停止の跡を残さない
    let (_, got) = b
        .send(
            true,
            Method::GET,
            &format!("/pauses?user_id={}", b.user),
            Value::Null,
        )
        .await;
    assert_eq!(got["kinds"][0]["spans"], json!([]));
}

/// 時計が大きく戻った携帯の「今から止める」で、過去の記録が全部隠れる事は無い。
#[tokio::test]
async fn a_broken_phone_clock_is_refused() {
    let b = Bench::new().await;
    assert!(is_stored(&b.location(noon() - h(24 * 30)).await));
    let mut start = b.phone_op(Uuid::new_v4(), "start", t("2020-01-01T00:00:00Z"));
    start["kinds"] = json!(["location"]);
    start["end_at"] = json!(noon() + h(3));
    start["sent_at"] = json!("2020-01-01T00:00:00Z");
    assert_eq!(b.op(false, start.clone()).await["error"], "clock_skew");
    // 送る時には時計が直っていても、押した時の時刻がありえなければ受けない
    start["sent_at"] = json!(noon());
    assert_eq!(b.op(false, start.clone()).await["error"], "clock_skew");
    start["at"] = json!(noon() + h(5));
    start["sent_at"] = json!(noon());
    assert_eq!(b.op(false, start).await["error"], "clock_skew");
    assert_eq!(b.live("c01-location").await.len(), 1);
}

/// 携帯でも、分の刻みで選んだ始まりが押すまでに過ぎた分は「今から」とみなす。
#[tokio::test]
async fn a_start_just_passed_on_the_phone_means_now() {
    let b = Bench::new().await;
    let at = noon() + Duration::seconds(20);
    let mut start = b.phone_op(Uuid::new_v4(), "start", at);
    start["kinds"] = json!(["location"]);
    start["start_at"] = json!(noon());
    start["end_at"] = json!(noon() + h(1));
    assert_eq!(b.op(false, start.clone()).await["accepted"], true);
    let again = b.op(false, start).await;
    assert_eq!(
        (&again["accepted"], &again["duplicate"]),
        (&json!(true), &json!(true))
    );
    assert!(is_stored(&b.location(at - Duration::seconds(1)).await));
    assert!(is_paused(&b.location(at).await));
}

impl Bench {
    /// 滞在の基準の行の数（作り直しを 1 度でも始めると 1 になる）。
    async fn criteria(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM core.stay_criteria WHERE user_id = $1")
            .bind(self.user)
            .fetch_one(&self.app.pool)
            .await
            .unwrap()
    }

    /// 見えている滞在の始まりと終わり。
    async fn stays(&self) -> Vec<Interval> {
        sqlx::query_as(
            "SELECT event_time, (payload->>'end')::timestamptz FROM core.event_live
              WHERE user_id = $1 AND logical_source = 's01-stay' ORDER BY event_time",
        )
        .bind(self.user)
        .fetch_all(&self.app.pool)
        .await
        .unwrap()
    }

    /// 1 日の画面で、`from` から `to` にかかる行の種類。
    async fn day_kinds(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<String> {
        let day = crate::stay_store::jst_date(from);
        let view = crate::stay_store::day_view(&self.app.pool, self.user, day, from + h(48))
            .await
            .unwrap();
        view.entries
            .iter()
            .filter(|x| x.start < to && x.end > from)
            .map(|x| json!(x.kind).as_str().unwrap().to_owned())
            .collect()
    }

    /// 1 分ごとの位置を 60 件入れる（滞在が 1 つできる）。
    async fn hour_at_one_place(&self) {
        for n in 0..60 {
            assert!(is_stored(
                &self.location(noon() + Duration::minutes(n)).await
            ));
        }
    }

    /// `noon()` の 20 分後から 30 分後までの停止を、後から届ける。再開は 25 分後。
    async fn late(&self, pause: Uuid, action: &str) {
        let late = self.at(noon() + h(10));
        let mut op = late.phone_op(
            pause,
            action,
            noon() + Duration::minutes(if action == "start" { 20 } else { 25 }),
        );
        if action == "start" {
            op["kinds"] = json!(["location"]);
            op["end_at"] = json!(noon() + Duration::minutes(30));
        }
        assert_eq!(late.op(false, op).await["accepted"], true);
    }

    async fn erase(&self, stay: Uuid) {
        let body = json!({"stay_id": stay, "user_id": self.user});
        let (code, got) = self.send(true, Method::POST, "/stays/erase", body).await;
        assert_eq!(code, StatusCode::OK, "{got}");
    }

    async fn restore(&self, stay: Uuid) {
        let body = json!({"stay_ids": [stay], "user_id": self.user});
        let (code, got) = self.send(true, Method::POST, "/stays/restore", body).await;
        assert_eq!(code, StatusCode::OK, "{got}");
    }
}

/// 滞在を消す・戻すと、後から届く停止・再開を、起こりうる全部の順で混ぜる。
/// 最後に両方とも戻っていれば全部見え、停止だけが残っていれば止めた時間の分だけが見えない。
#[tokio::test]
async fn late_pauses_and_erased_stays_undo_in_any_order() {
    // 滞在: E 消す・R 戻す / 停止: P 届く・Q 再開が届く
    for order in [
        "PQER", "PEQR", "PERQ", "EPRQ", "EPQR", "ERPQ", "PER", "EPR", "ERP",
    ] {
        let b = Bench::new().await;
        b.hour_at_one_place().await;
        let pause = Uuid::new_v4();
        for step in order.chars() {
            match step {
                // 停止で滞在が作り直ると番号が変わるので、いま見えている滞在を全部消し、同じ物を戻す
                'E' => b.erase_all().await,
                'R' => b.restore_all().await,
                'P' => b.late(pause, "start").await,
                _ => b.late(pause, "resume").await,
            }
        }
        // 停止は 20〜30 分（10 件）、早めに再開していれば 20〜25 分（5 件）
        let hidden = if order.contains('Q') { 5 } else { 10 };
        let live = b.live("c01-location").await;
        assert_eq!(live.len(), 60 - hidden, "{order}");
        let stop = noon() + Duration::minutes(20);
        let end = stop + Duration::minutes(hidden as i64);
        assert!(live.iter().all(|x| *x < stop || *x >= end), "{order}");
    }
}

impl Bench {
    async fn erase_all(&self) {
        let stays: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM core.event WHERE user_id = $1 AND logical_source = 's01-stay' AND deleted_at IS NULL",
        )
        .bind(self.user)
        .fetch_all(&self.app.pool)
        .await
        .unwrap();
        for stay in stays {
            self.erase(stay).await;
        }
    }

    async fn restore_all(&self) {
        let stays: Vec<Uuid> = sqlx::query_scalar(
            "SELECT id FROM core.event WHERE user_id = $1 AND logical_source = 's01-stay' AND deleted_by = 'user'",
        )
        .bind(self.user)
        .fetch_all(&self.app.pool)
        .await
        .unwrap();
        for stay in stays {
            self.restore(stay).await;
        }
    }
}

impl Bench {
    /// 本人が消した滞在（消していない本文のある物）を、始まりの順に。
    async fn erased_stays(&self) -> Vec<Uuid> {
        sqlx::query_scalar(
            "SELECT id FROM core.event WHERE user_id = $1 AND logical_source = 's01-stay' AND deleted_by = 'user'
                AND raw <> '' ORDER BY event_time",
        )
        .bind(self.user)
        .fetch_all(&self.app.pool)
        .await
        .unwrap()
    }

    async fn purge_preview(&self, stay: Uuid) -> Value {
        let uri = format!("/stays/purge/preview?stay_id={stay}&user_id={}", self.user);
        let (code, got) = self.send(true, Method::GET, &uri, Value::Null).await;
        assert_eq!(code, StatusCode::OK, "{got}");
        got
    }

    /// 確認で見せた件数と止めた時間を添えて、本文ごと消す。
    async fn purge_expecting(&self, stay: Uuid, shown: &Value) -> (StatusCode, Value) {
        let body = json!({"stay_id": stay, "user_id": self.user,
                          "expected": shown["counts"], "pauses": shown["pauses"],
                          "remaining": shown["remaining"]});
        self.send(true, Method::POST, "/stays/purge", body).await
    }

    /// 確認で見せた件数で本文ごと消す。確認の答えを返す。
    async fn purge(&self, stay: Uuid) -> Value {
        let preview = self.purge_preview(stay).await;
        let (code, got) = self.purge_expecting(stay, &preview).await;
        assert_eq!(code, StatusCode::OK, "{got}");
        assert_eq!(got["counts"], preview["counts"]);
        preview
    }

    /// 本文が残っている記録の時刻。
    async fn bodies(&self, source: &str) -> Vec<DateTime<Utc>> {
        sqlx::query_scalar(
            "SELECT event_time FROM core.event WHERE user_id = $1 AND logical_source = $2 AND raw <> ''
              ORDER BY event_time",
        )
        .bind(self.user)
        .bind(source)
        .fetch_all(&self.app.pool)
        .await
        .unwrap()
    }

    /// `from` から `every` 分おきに `count` 件、同じ場所の位置。
    async fn dwell(&self, from: DateTime<Utc>, every: i64, count: i64, lat: f64) {
        for n in 0..count {
            let at = from + Duration::minutes(n * every);
            let item = self.record("c01-location", at, json!({"lat": lat, "lon": 139.0}));
            let got = self.ingest(item).await;
            assert!(is_stored(&got), "{got}");
        }
    }
}

fn minute(n: i64) -> DateTime<Utc> {
    noon() + Duration::minutes(n)
}

/// 確認に出る止めた時間 1 つ。
fn stopped(
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    [locations, histories, stays]: [u32; 3],
) -> Value {
    json!({"start": start, "end": end, "locations": locations, "histories": histories, "stays": stays})
}

/// 滞在を本文ごと消すと、停止でも隠れていた位置の本文も消える（消す → 停止が届く → 戻す → もう一度消す の後でも）。
#[tokio::test]
async fn purging_a_stay_reaches_locations_hidden_by_a_pause() {
    for again in [false, true] {
        let b = Bench::new().await;
        b.hour_at_one_place().await;
        b.erase_all().await;
        // 5 分の停止
        let pause = Uuid::new_v4();
        b.late(pause, "start").await;
        b.late(pause, "resume").await;
        if again {
            b.restore_all().await;
            b.erase_all().await;
        }
        for stay in b.erased_stays().await {
            b.at(noon() + h(10)).purge(stay).await;
        }
        assert_eq!(b.bodies("c01-location").await.len(), 0, "{again}");
        assert_eq!(b.live("c01-location").await.len(), 0);
    }
}

/// 止めた所で分かれた滞在の、前だけ・後だけを本文ごと消しても、間の位置の本文は全部消える。もう片方の滞在は残る。
/// 確認には、止めた時間と件数が出る。その件数は消える件数に入っている。
// Scenario: 止めた時間の前後の片方だけを消しても、間の位置の本文が消える
#[tokio::test]
async fn purging_either_side_takes_the_paused_middle() {
    for second in [false, true] {
        let b = Bench::new().await;
        b.hour_at_one_place().await;
        let pause = Uuid::new_v4();
        b.late(pause, "start").await;
        b.late(pause, "resume").await;
        assert_eq!(b.stays().await.len(), 2);
        let (from, to) = if second { (25, 60) } else { (0, 20) };
        let stay: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.event_live WHERE user_id = $1 AND logical_source = 's01-stay' AND event_time = $2",
        )
        .bind(b.user)
        .bind(minute(from))
        .fetch_one(&b.app.pool)
        .await
        .unwrap();
        b.erase(stay).await;
        let preview = b.at(noon() + h(10)).purge(stay).await;
        assert_eq!(
            preview["pauses"],
            json!([stopped(minute(20), minute(25), [5, 0, 0])])
        );
        assert_eq!(preview["counts"]["locations"], to - from + 5);
        assert_eq!(preview["counts"]["stays"], 1);
        // もう片方の滞在の分だけが、見えるまま残る
        let rest: Vec<_> = if second { 0..20 } else { 25..60 }.map(minute).collect();
        assert_eq!(b.bodies("c01-location").await, rest, "{second}");
        assert_eq!(b.live("c01-location").await, rest);
        assert_eq!(b.stays().await.len(), 1);

        // 早い再開の後に新しく届いた位置は、間でも、もう片方の滞在の時間でも残る。消した分は出ない
        let late = b.at(noon() + h(10));
        late.late_resume(pause, minute(21)).await;
        let between = minute(23) + Duration::seconds(30);
        let other = if second { minute(5) } else { minute(50) } + Duration::seconds(30);
        let mut rest = rest;
        for at in [between, other] {
            assert!(is_stored(&late.location(at).await));
            rest.push(at);
        }
        rest.sort();
        let place = json!({"lat": 35.0, "lon": 139.0});
        late.archive("c03-legacy-location", minute(24), place).await;
        crate::stay_store::mark_late_for_user(&b.app.pool, b.user)
            .await
            .unwrap();
        assert_eq!(b.live("c03-legacy-location").await, [minute(24)]);
        // その日を作り直しても変わらない（止めた時間の終わりちょうどの位置も、もう片方の滞在の分）
        crate::stay_store::rebuild_day(&b.app.pool, b.user, crate::stay_store::jst_date(noon()))
            .await
            .unwrap();
        assert_eq!(b.bodies("c01-location").await, rest, "{second}");
        assert_eq!(b.live("c01-location").await, rest);
    }
}

/// 前後を両方とも本文ごと消した後に、早い再開が後から届いても、消した間の位置は見えるようにならない。その後に新しく届いた位置は残る。
// Scenario: 前後を本文ごと消した後に早い再開が届いても、間の位置は出ない
// Scenario: 止めた時間の分を一緒に消しても、1 日の並びの行は滞在の時間のまま
#[tokio::test]
async fn an_early_resume_after_purging_both_sides_shows_nothing() {
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    let pause = Uuid::new_v4();
    b.late(pause, "start").await; // 20〜30 分
    b.erase_all().await;
    let stays = b.erased_stays().await;
    assert_eq!(stays.len(), 2);
    let first = b.at(noon() + h(10)).purge(stays[0]).await;
    let second = b.at(noon() + h(10)).purge(stays[1]).await;
    assert_eq!(first["pauses"][0]["locations"], 10);
    // 先に消した方が間を消しているので、後の方では数えない
    assert_eq!(second["pauses"], json!([]));

    let late = b.at(noon() + h(10));
    late.late_resume(pause, minute(22)).await;
    let new = minute(27) + Duration::seconds(30);
    assert!(is_stored(&late.location(new).await));
    crate::stay_store::rebuild_day(&b.app.pool, b.user, crate::stay_store::jst_date(noon()))
        .await
        .unwrap();
    assert_eq!(b.live("c01-location").await, [new]);
    assert_eq!(b.bodies("c01-location").await, [new]);
    assert_eq!(b.stays().await.len(), 0);
    let day = crate::stay_store::jst_date(noon());
    let view = crate::stay_store::day_view(&b.app.pool, b.user, day, noon() + h(48))
        .await
        .unwrap();
    let rows: Vec<_> = view
        .entries
        .iter()
        .filter(|e| e.purged)
        .map(|e| (e.start, e.end))
        .collect();
    // 行の時間は滞在の時間のまま。止めた時間を「本文ごと消した」と言わない
    assert_eq!(rows, [(minute(0), minute(19)), (minute(30), minute(59))]);
}

/// 隣の滞在を本文ごと消した後に、早い再開と新しい位置が届くと、消した分は（同じ記録が送り直されても）出ず、新しい位置は本文ごと残る。
/// 停止の終わりより後に、先に何が届いていても同じ。
// Scenario: 隣り合う停止でも、消した後に早い再開と新しい記録が届けば、消した分は出ず、新しい記録は残る
// Scenario: 停止の後の位置が先に届いていても、消した後に新しく届いた記録は残る
#[tokio::test]
async fn purging_an_adjacent_pause_keeps_what_arrives_later() {
    for (stop, located) in [(25, false), (20, true)] {
        let b = Bench::new().await;
        b.dwell(noon(), 1, stop, 35.0).await;
        let hidden: Vec<Value> = (stop..stop + 3)
            .map(|n| {
                b.record(
                    "c01-location",
                    minute(n),
                    json!({"lat": 35.0, "lon": 139.0}),
                )
            })
            .collect();
        for item in &hidden {
            assert!(is_stored(&b.ingest(item.clone()).await));
        }
        if located {
            b.location(minute(100)).await;
        } else {
            b.chrome(minute(100), "after", false).await;
        }
        let late = b.at(noon() + h(10));
        let pause = late.late_stop("location", minute(stop), minute(80)).await;
        b.erase_all().await;
        let got = late.purge(b.erased_at(noon()).await).await;
        assert_eq!(
            got["pauses"],
            json!([stopped(minute(stop), minute(80), [3, 0, 0])])
        );

        // 早い再開が届くまでは、止めた時間の記録は入らない
        let new = [40, 50, 60].map(minute);
        assert!(!is_stored(&late.location(new[0]).await));
        // 止めていない種類の記録は、場所が付いていても入り、残る
        let item = json!({"title": "x", "locationInfos": [{"name": "n"}]});
        late.archive_and_mark(&[("c03-chrome-history", minute(43), item.clone())])
            .await;
        assert!(b.live("c03-chrome-history").await.contains(&minute(43)));
        late.late_resume(pause, minute(stop + 3)).await;
        for at in new {
            assert!(is_stored(&late.location(at).await));
        }
        for item in &hidden {
            late.ingest(item.clone()).await;
            let mut again = item.clone();
            again["id"] = json!(Uuid::new_v4());
            late.ingest(again).await;
        }
        let mut want = new.to_vec();
        want.extend(located.then_some(minute(100)));
        // 書庫から届く分も同じ。滞在そのものの時間の分だけは、今までどおり消える
        let place = json!({"lat": 35.0, "lon": 139.0});
        late.archive_and_mark(&[
            ("c03-legacy-location", minute(10), place.clone()),
            ("c03-legacy-location", minute(41), place),
            ("c03-chrome-history", minute(11), item.clone()),
            ("c03-chrome-history", minute(42), item),
        ])
        .await;
        let mut read = vec![minute(42), minute(43)];
        read.extend((!located).then_some(minute(100)));
        for _ in 0..2 {
            assert_eq!(b.live("c01-location").await, want, "{stop}");
            assert_eq!(b.bodies("c01-location").await, want, "{stop}");
            assert_eq!(b.live("c03-legacy-location").await, [minute(41)]);
            assert_eq!(b.bodies("c03-legacy-location").await, [minute(41)]);
            assert_eq!(b.live("c03-chrome-history").await, read);
            assert_eq!(b.bodies("c03-chrome-history").await, read);
            crate::stay_store::mark_late_for_user(&b.app.pool, b.user)
                .await
                .unwrap();
            let day = crate::stay_store::jst_date(noon());
            crate::stay_store::rebuild_day(&b.app.pool, b.user, day)
                .await
                .unwrap();
        }
    }
}

/// 記録 1 件の、比べるための写し。
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
struct Copy {
    id: Uuid,
    logical_source: String,
    event_time: DateTime<Utc>,
    raw: String,
    live: bool,
    by_pause: bool,
    versions: Vec<String>,
}

impl Copy {
    /// 本文と時刻と前の版。
    fn body(&self) -> (DateTime<Utc>, &str, &[String]) {
        (self.event_time, &self.raw, &self.versions)
    }
}

impl Bench {
    /// 書庫の読み手と同じに、格納してから、後から届いた分の印付けと消去までする。
    async fn archive_and_mark(&self, items: &[(&str, DateTime<Utc>, Value)]) {
        let mut rows: Vec<IngestRequest> = Vec::new();
        for (source, at, payload) in items {
            self.archive(source, *at, payload.clone()).await;
            rows.push(serde_json::from_value(self.record(source, *at, payload.clone())).unwrap());
        }
        crate::stay_store::mark_archive_arrivals(&self.app.pool, self.user, &rows, &[])
            .await
            .unwrap();
    }

    /// まとめて送る。
    async fn ingest_all(&self, items: &[Value]) -> Vec<Value> {
        let (_, got) = self
            .send(false, Method::POST, "/ingest", json!(items))
            .await;
        got.as_array().unwrap().clone()
    }

    /// 一覧に出ている滞在のうち、`at` に始まる物。
    async fn stay_at(&self, at: DateTime<Utc>) -> Option<Uuid> {
        sqlx::query_scalar(
            "SELECT id FROM core.event_live WHERE user_id = $1 AND logical_source = 's01-stay' AND event_time = $2",
        )
        .bind(self.user)
        .bind(at)
        .fetch_optional(&self.app.pool)
        .await
        .unwrap()
    }

    /// この利用者の全部の記録。
    async fn copies(&self) -> std::collections::BTreeMap<Uuid, Copy> {
        let rows: Vec<Copy> = sqlx::query_as(
            "SELECT e.id, e.logical_source, e.event_time, e.raw, e.deleted_at IS NULL AS live,
                    coalesce(e.deleted_by = 'user:pause', false) AS by_pause,
                    ARRAY(SELECT v.raw FROM core.event_version v WHERE v.event_id = e.id ORDER BY v.version_no) AS versions
               FROM core.event e WHERE e.user_id = $1",
        )
        .bind(self.user)
        .fetch_all(&self.app.pool)
        .await
        .unwrap();
        rows.into_iter().map(|r| (r.id, r)).collect()
    }
}

/// 種を固定した乱数で場面を 80 通り作り、本文ごと消す時の約束だけを見る。
/// - 消えるのは、消す滞在の時間の位置と、停止で隠れていた位置・場所の付いた履歴（と、隠れた滞在）だけ。ほかの記録は本文も時刻も前の版も同じ
/// - 確認の件数と、本文が消えた数が同じ
/// - 消した記録は、早い再開や送り直しの後も出ない。新しく届いた位置の本文が消えるのは、消した滞在そのものの時間の中だけ
#[tokio::test]
async fn purging_keeps_its_promises_in_random_scenes() {
    let mut seen = [0; 5];
    for first in (0..80).step_by(8) {
        let scenes = tokio::task::LocalSet::new();
        let running: Vec<_> = (first..first + 8)
            .map(|scene| scenes.spawn_local(random_scene(scene)))
            .collect();
        scenes.await;
        for scene in running {
            for (all, n) in seen.iter_mut().zip(scene.await.unwrap()) {
                *all += n;
            }
        }
    }
    // 見たい場面が本当に混ざったか
    assert!(seen.iter().all(|n| *n > 10), "{seen:?}");
}

/// 場面 1 つ。止めた時間の分が消えた・新しい記録が残った・新しい位置の本文が消えた・重なる滞在・接する滞在の数を返す。
async fn random_scene(scene: u64) -> [usize; 5] {
    use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
    let mut rng = StdRng::seed_from_u64(scene);
    let mut seen = [0; 5];
    let b = Bench::new().await;
    let late = b.at(noon() + h(10));
    let other = Bench {
        user: Uuid::new_v4(),
        ..b.at(noon() + h(10))
    };

    // 位置: 所々で途切れ、場所が変わる
    let (mut items, mut n, mut lat) = (Vec::new(), 0, 35.0);
    while n < 200 {
        let place = json!({"lat": lat, "lon": 139.0});
        items.push(b.record("c01-location", minute(n), place));
        n += if rng.gen_bool(0.05) {
            15
        } else {
            rng.gen_range(2..5)
        };
        if rng.gen_bool(0.06) {
            lat += 0.5;
        }
    }
    for who in [&b, &other] {
        let mut batch = items[..if who.user == b.user { items.len() } else { 15 }].to_vec();
        for item in &mut batch {
            item["user_id"] = json!(who.user);
            if who.user != b.user {
                item["id"] = json!(Uuid::new_v4());
            }
        }
        assert!(who.ingest_all(&batch).await.iter().all(is_stored));
        who.photo(minute(rng.gen_range(0..200)), "a.jpg").await;
        for (located, second) in [(true, 10), (true, 11), (false, 12)] {
            let at = minute(rng.gen_range(0..200)) + Duration::seconds(second);
            who.chrome(at, "x", located).await;
            who.older_version("c03-chrome-history", at).await;
        }
    }
    let place = json!({"lat": 35.0, "lon": 139.0});
    for second in 20..23 {
        let at = minute(rng.gen_range(0..200)) + Duration::seconds(second);
        late.archive("c03-legacy-location", at, place.clone()).await;
    }
    let versioned = rng.gen_range(0..items.len());
    let at = serde_json::from_value(items[versioned]["event_time"].clone()).unwrap();
    b.older_version("c01-location", at).await;
    // 別に消した記録
    let from = rng.gen_range(0..190);
    b.erased_by_owner("c01-location", minute(from), minute(from + 4))
        .await;
    let apart: Vec<Uuid> = (b.copies().await.into_values())
        .filter(|r| !r.live)
        .map(|r| r.id)
        .collect();

    // 停止
    let mut pauses = Vec::new();
    for _ in 0..rng.gen_range(1..4) {
        let start = rng.gen_range(5..170);
        let end = start + rng.gen_range(2..60);
        let pause = late.late_stop("location", minute(start), minute(end)).await;
        pauses.push((pause, start, end));
        if rng.gen_bool(0.5) {
            late.late_stop("pc_browser", minute(start), minute(end))
                .await;
        }
    }
    other
        .late_stop("location", minute(pauses[0].1), minute(pauses[0].2))
        .await;
    let day = crate::stay_store::jst_date(noon());
    for who in [&b, &other] {
        crate::stay_store::rebuild_day(&b.app.pool, who.user, day)
            .await
            .unwrap();
    }

    // 消す滞在。所々で、時間が重なる滞在か、端で接する滞在も消す（消す度に作り直しが走るので、足したらすぐに消す）
    let theirs = other.copies().await;
    let mut erased: Vec<(Uuid, DateTime<Utc>, DateTime<Utc>)> = Vec::new();
    for (start, end) in b.stays().await {
        if !rng.gen_bool(0.85) {
            continue;
        }
        // 前の滞在に足した滞在で隠れた物は飛ばす
        let Some(stay) = b.stay_at(start).await else {
            continue;
        };
        b.erase(stay).await;
        erased.push((stay, start, end));
        if rng.gen_bool(0.4) {
            let back = [0, 5][rng.gen_range(0..2)];
            let from = end - Duration::minutes(back);
            let to = end + Duration::minutes(rng.gen_range(5..15));
            let stay = crate::purge_tests::scene_stay(
                &b.app.pool,
                b.user,
                &from.to_rfc3339(),
                &to.to_rfc3339(),
            )
            .await;
            b.erase(stay).await;
            erased.push((stay, from, to));
            seen[if back > 0 { 3 } else { 4 }] += 1;
        }
    }
    erased.shuffle(&mut rng);
    let (mut purged, mut gone) = (Vec::new(), Vec::new());
    for stay in &erased {
        if !rng.gen_bool(0.75) {
            continue;
        }
        let before = b.copies().await;
        let shown = late.purge(stay.0).await;
        purged.push((stay.1, stay.2));
        let after = b.copies().await;
        let (mut records, mut versions) = (0, 0);
        for (id, old) in &before {
            let new = &after[id];
            if old.body() == new.body() {
                continue;
            }
            assert_eq!(
                (new.raw.as_str(), new.live),
                ("", false),
                "{scene}: {old:?}"
            );
            assert!(!old.raw.is_empty(), "{scene}: {old:?}");
            let own = old.event_time >= stay.1 && old.event_time <= stay.2;
            // 別に消した記録でも、消した滞在そのものの時間の中なら、その滞在の分になっている
            assert!(own || !apart.contains(id), "{scene}: {old:?}");
            let may = match old.logical_source.as_str() {
                "c01-location" | "c03-legacy-location" => own || old.by_pause,
                "c03-chrome-history" => old.raw.contains("locationInfos") && (own || old.by_pause),
                source => source == "s01-stay",
            };
            assert!(may && !old.live, "{scene}: {old:?}");
            seen[0] += usize::from(!own && old.logical_source == "c01-location");
            records += 1;
            versions += old.versions.iter().filter(|v| !v.is_empty()).count();
            gone.push(*id);
        }
        let counts = &shown["counts"];
        let sum: u64 = ["stays", "locations", "archive_locations", "archive_items"]
            .iter()
            .map(|k| counts[*k].as_u64().unwrap())
            .sum();
        assert_eq!(
            (sum, counts["versions"].as_u64().unwrap()),
            (records, versions as u64),
            "{scene}: {shown}"
        );
    }

    // 早い再開・消した記録の送り直し・新しい記録
    let before = b.copies().await;
    for (pause, start, end) in &mut pauses {
        if rng.gen_bool(0.7) {
            *end = rng.gen_range(*start..*end);
            late.late_resume(*pause, minute(*end)).await;
        }
    }
    let mut again = Vec::new();
    for item in &items {
        let id: Uuid = serde_json::from_value(item["id"].clone()).unwrap();
        if gone.contains(&id) {
            again.push(item.clone());
            again.push(item.clone());
            again.last_mut().unwrap()["id"] = json!(Uuid::new_v4());
        }
    }
    late.ingest_all(&again).await;
    let inside = |spans: &[Interval], at| spans.iter().any(|(s, e)| *s <= at && at <= *e);
    let hidden: Vec<Interval> = erased.iter().map(|x| (x.1, x.2)).collect();
    let (mut new, mut sent, mut read) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..24 {
        let n = rng.gen_range(0..210);
        let at = minute(n) + Duration::seconds(30 + i);
        let paused = pauses.iter().any(|(_, s, e)| *s <= n && n < *e);
        if i % 4 == 0 {
            read.push(("c03-legacy-location", at, place.clone()));
        } else {
            sent.push((b.record("c01-location", at, place.clone()), paused));
        }
        if !paused {
            new.push(at);
        }
    }
    let (batch, paused): (Vec<Value>, Vec<bool>) = sent.into_iter().unzip();
    for (got, paused) in late.ingest_all(&batch).await.iter().zip(paused) {
        assert_eq!(is_stored(got), !paused, "{scene}: {got}");
    }
    late.archive_and_mark(&read).await;
    for rebuilt in [false, true] {
        crate::stay_store::mark_late_for_user(&b.app.pool, b.user)
            .await
            .unwrap();
        if rebuilt {
            crate::stay_store::rebuild_day(&b.app.pool, b.user, day)
                .await
                .unwrap();
        }
        let after = b.copies().await;
        for (id, old) in &before {
            let now = &after[id];
            if gone.contains(id) {
                assert_eq!(
                    (now.raw.as_str(), now.live),
                    ("", false),
                    "{scene}: {old:?}"
                );
            } else if old.logical_source != "s01-stay" {
                assert_eq!(now.body(), old.body(), "{scene}");
                assert!(now.live || !old.live, "{scene}: {old:?}");
            }
        }
        let added: Vec<&Copy> = (after.values())
            .filter(|r| !before.contains_key(&r.id) && r.logical_source != "s01-stay")
            .collect();
        for r in &added {
            let at = r.event_time;
            assert!(new.contains(&at), "{scene}: 消した記録が増えた {r:?}");
            assert_eq!(r.live, !inside(&hidden, at), "{scene}: {r:?} {hidden:?}");
            let gone = inside(&purged, at);
            assert_eq!(r.raw.is_empty(), gone, "{scene}: {r:?}");
            seen[if gone { 2 } else { 1 }] += 1;
        }
        assert_eq!(added.len(), new.len(), "{scene}");
    }
    assert_eq!(other.copies().await, theirs, "{scene}");
    seen
}

/// 日をまたぐ長い停止で、前後の場所が違っても、間の位置は全部消える。止めた時間に丸ごと入って隠れた滞在も、
/// 書庫の位置と、停止で隠れた場所の付いた書庫の Chrome の履歴も同じ。写真とアプリ利用、本人が別に消した記録は消さない。
// Scenario: 日をまたぐ停止で前後の場所が違っても、間の分が消える
#[tokio::test]
async fn purging_reaches_across_a_long_pause_between_two_places() {
    let b = Bench::new().await;
    let late = b.at(noon() + h(80));
    late.dwell(noon(), 1, 30, 35.0).await;
    // 間: 2 日目に別の場所の滞在（31 件）、その前後に 1 件ずつ
    late.dwell(noon() + h(24), 1, 31, 36.0).await;
    late.location(noon() + h(5)).await;
    late.location(noon() + h(47)).await;
    late.dwell(noon() + h(48), 1, 30, 37.0).await;
    let place = json!({"lat": 36.0, "lon": 139.0});
    late.archive("c03-legacy-location", noon() + h(20), place.clone())
        .await;
    late.photo(noon() + h(20), "a.jpg").await;
    let usage = late.record(
        "c01-app-usage",
        noon() + h(20),
        json!({"kind": "foreground"}),
    );
    assert!(is_stored(&late.ingest(usage).await));
    late.archive(
        "c03-timeline-visit",
        noon() + h(19),
        json!({"end_time": noon() + h(21), "lat": 36.0, "lon": 139.0}),
    )
    .await;
    // 本人が別に消した 1 件
    late.location(noon() + h(40)).await;
    late.erased_by_owner("c01-location", noon() + h(40), noon() + h(40))
        .await;
    // PC のブラウザの停止で隠れた、場所の付いた書庫の項目
    let item = json!({"title": "x", "locationInfos": [{"name": "n"}]});
    late.archive("c03-chrome-history", noon() + h(21), item)
        .await;
    late.late_stop("pc_browser", noon() + h(20), noon() + h(22))
        .await;
    let kept_photo = b.bodies("c01-photo").await;
    let kept_usage = b.bodies("c01-app-usage").await;
    assert_eq!((kept_photo.len(), kept_usage.len()), (1, 1));
    late.late_stop("location", minute(30), noon() + h(48)).await;
    assert_eq!(b.stays().await.len(), 2);

    b.erase_all().await;
    let stays = b.erased_stays().await;
    let preview = late.purge(stays[0]).await;
    assert_eq!(
        preview["pauses"],
        json!([stopped(minute(30), noon() + h(48), [35, 1, 1])])
    );
    assert_eq!(
        preview["counts"],
        json!({"stays": 2, "locations": 63, "archive_locations": 2, "archive_items": 1, "versions": preview["counts"]["versions"]})
    );
    let mut rest = vec![noon() + h(40)];
    rest.extend((0..30).map(|n| noon() + h(48) + Duration::minutes(n)));
    assert_eq!(b.bodies("c01-location").await, rest);
    assert_eq!(b.bodies("c03-legacy-location").await.len(), 0);
    assert_eq!(b.bodies("c03-timeline-visit").await.len(), 0);
    assert_eq!(b.bodies("c01-photo").await, kept_photo);
    assert_eq!(b.bodies("c01-app-usage").await, kept_usage);
    // 本文の残る滞在は、消しただけの後ろの滞在だけ
    assert_eq!(b.bodies("s01-stay").await, [noon() + h(48)]);
    assert_eq!(b.bodies("c03-chrome-history").await.len(), 0);
    // 止めた間に見えていた記録は、書き出しと衛星から除く時間に入らない
    let x = crate::export::excluded_sql("now()");
    let excluded: Vec<String> = sqlx::query_scalar(&format!(
        "WITH {} SELECT e.logical_source FROM {} x JOIN core.event e ON e.id = x.id WHERE e.user_id = $1",
        x.ctes(),
        crate::export::EXCLUDED_EVENT
    ))
    .bind(b.user)
    .fetch_all(&b.app.pool)
    .await
    .unwrap();
    assert_eq!(excluded, Vec::<String>::new());
}

/// 確認の後に、間に隠れた位置の数が変わったら断って、何も消さない。数え直した件数で消せる。
#[tokio::test]
async fn purging_is_refused_when_the_paused_middle_changed() {
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    let pause = Uuid::new_v4();
    b.late(pause, "start").await; // 20〜30 分
    let first: Uuid = sqlx::query_scalar(
        "SELECT id FROM core.event_live WHERE user_id = $1 AND logical_source = 's01-stay' AND event_time = $2",
    )
    .bind(b.user)
    .bind(noon())
    .fetch_one(&b.app.pool)
    .await
    .unwrap();
    b.erase(first).await;
    let before = b.at(noon() + h(10)).purge_preview(first).await;
    assert_eq!(before["pauses"][0]["locations"], 10);
    b.late(pause, "resume").await; // 25 分で再開。5 件が見えるように戻る
    let (code, got) = b.at(noon() + h(10)).purge_expecting(first, &before).await;
    assert_eq!(
        (code, &got["reason"]),
        (StatusCode::CONFLICT, &json!("counts_changed"))
    );
    assert_eq!(b.bodies("c01-location").await.len(), 60);
    let now = b.at(noon() + h(10)).purge(first).await;
    assert_eq!(got["counts"], now["counts"]);
    assert_eq!(now["pauses"][0]["locations"], 5);
    assert_eq!(b.bodies("c01-location").await.len(), 35);
}

/// 確認の後に止めた時間が延びたら、消える件数が同じでも断る。
// Scenario: 確認の後に止めた時間が延びたら、件数が同じでも断る
#[tokio::test]
async fn purging_is_refused_when_the_pause_grew() {
    let b = Bench::new().await;
    b.dwell(noon(), 1, 20, 35.0).await;
    b.location(minute(40)).await;
    let late = b.at(noon() + h(10));
    late.late_stop("location", minute(15), minute(20)).await;
    b.erase_all().await;
    let stay = b.erased_stays().await[0];
    let before = late.purge_preview(stay).await;
    late.late_stop("location", minute(20), minute(30)).await;
    let (code, got) = late.purge_expecting(stay, &before).await;
    assert_eq!(
        (code, &got["counts"]),
        (StatusCode::CONFLICT, &before["counts"])
    );
    assert_eq!(b.bodies("c01-location").await.len(), 21);
    let now = late.purge(stay).await;
    assert_eq!(
        now["pauses"],
        json!([stopped(minute(15), minute(30), [5, 0, 0])])
    );
}

/// 起動時の手当ては、止めた時間だけに重なる隠れた滞在の本文を消さない（消した時間帯は滞在の時間のまま）。
#[tokio::test]
async fn purging_does_not_widen_the_startup_remedy() {
    use crate::purge_tests::{kept, scene_mark_rebuild, scene_stay};
    let b = Bench::new().await;
    b.dwell(noon(), 1, 20, 35.0).await;
    b.location(minute(40)).await;
    let late = b.at(noon() + h(10));
    late.late_stop("location", minute(15), minute(30)).await;
    b.erase_all().await;
    late.purge(b.erased_stays().await[0]).await;
    for (from, to, left) in [(20, 28, true), (10, 28, false)] {
        let (from, to) = (minute(from).to_rfc3339(), minute(to).to_rfc3339());
        let stay = scene_stay(&b.app.pool, b.user, &from, &to).await;
        scene_mark_rebuild(&b.app.pool, stay, "rebuild:absorbed").await;
        crate::deletion::purge_hidden_overlap_remedy_for_user(&b.app.pool, b.user, "event").await;
        assert_eq!(kept(&b.app.pool, stay).await, left);
    }
}

/// 端末の位置が途切れている間に書庫の位置が見えていれば、その向こうの停止までは消さない。
/// 途切れとみなさない短い間なら、書庫の位置があっても隣り合う。
#[tokio::test]
async fn purging_stops_at_an_archived_position_in_a_gap() {
    for (at, stop, taken) in [(22, 25, true), (25, 28, true), (25, 40, false)] {
        let b = Bench::new().await;
        b.dwell(noon(), 1, 20, 35.0).await;
        b.dwell(minute(stop), 1, 5, 35.0).await;
        let late = b.at(noon() + h(10));
        let place = json!({"source": "WIFI"});
        late.archive("c03-legacy-location", minute(at), place).await;
        late.late_stop("location", minute(stop), minute(stop + 5))
            .await;
        b.erase_all().await;
        let preview = late.purge(b.erased_stays().await[0]).await;
        assert_eq!(
            preview["counts"]["locations"],
            if taken { 25 } else { 20 },
            "{at}"
        );
        assert_eq!(b.live("c03-legacy-location").await, [minute(at)]);
    }
}

/// 間に見える位置があれば、その向こうの停止までは消さない。滞在に使えない粗い位置は、間に数えない。
/// どちらでも、見えている位置は消えない。
// Scenario: 片方の滞在だけを消したときは、見える位置の向こうの停止には届かない
#[tokio::test]
async fn purging_stops_at_a_position_between() {
    for (acc, hidden_left, before) in [
        (10, 5, false),
        (5_000, 0, false),
        (10, 5, true),
        (5_000, 0, true),
    ] {
        let b = Bench::new().await;
        // 滞在・間の位置・停止の順か、その逆
        let (stay, between, stop) = if before { (20, 17, 10) } else { (0, 22, 25) };
        b.dwell(minute(stay), 1, 20, 35.0).await;
        let between = minute(between);
        let item = json!({"lat": 35.5, "lon": 139.0, "acc_m": acc});
        assert!(is_stored(
            &b.ingest(b.record("c01-location", between, item)).await
        ));
        b.dwell(minute(stop), 1, 5, 35.0).await;
        let late = b.at(noon() + h(10));
        late.late_stop("location", minute(stop), minute(stop + 5))
            .await;
        b.erase_all().await;
        let preview = late.purge(b.erased_stays().await[0]).await;
        assert_eq!(preview["counts"]["locations"], 25 - hidden_left);
        // 届かなかった分は、残る件数に出る。先に滞在が無くても数える
        let there = json!([stopped(minute(stop), minute(stop + 5), [5, 0, 0])]);
        let (taken, left) = if hidden_left == 0 {
            (there, json!([]))
        } else {
            (json!([]), there)
        };
        assert_eq!((&preview["pauses"], &preview["remaining"]), (&taken, &left));
        assert_eq!(
            b.bodies("c01-location").await.len(),
            1 + hidden_left as usize
        );
        crate::stay_store::rebuild_day(&b.app.pool, b.user, crate::stay_store::jst_date(noon()))
            .await
            .unwrap();
        assert_eq!(b.live("c01-location").await, [between], "{acc} {before}");
    }
}

/// 別に消した滞在の向こうの停止までは消さない。
#[tokio::test]
async fn purging_does_not_pass_another_erased_stay() {
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    let late = b.at(noon() + h(10));
    late.late_stop("location", minute(15), minute(18)).await;
    late.late_stop("location", minute(40), minute(45)).await;
    b.erase_all().await;
    let stays = b.erased_stays().await;
    assert_eq!(stays.len(), 3);
    let preview = late.purge(stays[0]).await;
    assert_eq!(preview["counts"]["locations"], 15 + 3);
    assert_eq!(b.bodies("c01-location").await.len(), 60 - 18);
    // 真ん中の滞在は、残っている後ろの停止だけを一緒に消す
    let preview = late.purge(stays[1]).await;
    assert_eq!(
        preview["pauses"],
        json!([stopped(minute(40), minute(45), [5, 0, 0])])
    );
    assert_eq!(b.bodies("c01-location").await.len(), 15);

    // 間の滞在が、もう本文ごと消してあっても同じ
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    let late = b.at(noon() + h(10));
    late.late_stop("location", minute(15), minute(18)).await;
    late.late_stop("location", minute(40), minute(41)).await;
    b.erase_all().await;
    let stays = b.erased_stays().await;
    late.purge(stays[1]).await;
    late.late_stop("location", minute(41), minute(45)).await;
    b.restore(stays[2]).await;
    let preview = late.purge(stays[0]).await;
    assert_eq!(preview["pauses"], json!([]));
    assert_eq!(
        b.bodies("c01-location").await,
        (41..60).map(minute).collect::<Vec<_>>()
    );
}

/// 滞在から離れた停止でも、間に位置が無ければ隠れていた分は消す。ただし、間の時間に後から届く位置は消さない。
#[tokio::test]
async fn purging_a_distant_pause_keeps_what_arrives_between() {
    for before in [false, true] {
        let b = Bench::new().await;
        // 滞在は 60〜80 分。停止は、その 20 分前までか、30 分後から
        let stop = if before { 25 } else { 110 };
        b.dwell(minute(60), 1, 20, 35.0).await;
        // 止めた時間に丸ごと入って隠れる滞在
        b.dwell(minute(stop), 1, 15, 35.0).await;
        b.location(noon() + h(5)).await;
        let late = b.at(noon() + h(10));
        late.late_stop("location", minute(stop), minute(stop + 15))
            .await;
        b.erase_all().await;
        let preview = late.purge(b.erased_stays().await[0]).await;
        assert_eq!(preview["pauses"][0]["locations"], 15);
        assert_eq!(preview["counts"]["stays"], 2);
        assert_eq!(b.bodies("s01-stay").await.len(), 0);
        let between = minute(if before { 50 } else { 95 });
        assert!(is_stored(&late.location(between).await));
        assert_eq!(b.live("c01-location").await, [between, noon() + h(5)]);
        assert_eq!(b.bodies("c01-location").await.len(), 2);
    }
}

/// まだ終わっていない停止でも、隠れている位置は消し、早い再開の後に届く位置は、消さずに入る。
// Scenario: まだ終わっていない停止の後の位置は残る
#[tokio::test]
async fn purging_beside_an_open_pause_leaves_later_records() {
    let b = Bench::new().await;
    b.dwell(noon(), 1, 40, 35.0).await;
    let late = b.at(minute(40));
    // 時計の進んだ端末の記録は、止めた時間の中なら消し、外なら残す
    late.location(noon() + h(30)).await;
    late.location(noon() + h(5)).await;
    let pause = late.late_stop("location", minute(20), noon() + h(9)).await;
    b.erase_all().await;
    late.purge(b.erased_stays().await[0]).await;
    assert_eq!(b.bodies("c01-location").await, [noon() + h(30)]);
    let later = b.at(noon() + h(2));
    later.late_resume(pause, minute(45)).await;
    assert!(is_stored(&later.location(minute(50)).await));
    assert_eq!(b.live("c01-location").await, [minute(50), noon() + h(30)]);
}

/// 止めた時間に、今より先の時刻の記録だけが隠れている時も、その記録と、それでできた滞在は消す。
#[tokio::test]
async fn purging_takes_a_future_record_hidden_alone() {
    let b = Bench::new().await;
    b.dwell(noon(), 1, 20, 35.0).await;
    let late = b.at(minute(25));
    late.dwell(noon() + h(5), 1, 20, 35.0).await;
    late.late_stop("location", minute(20), noon() + h(9)).await;
    b.erase_all().await;
    let preview = late.purge(b.erased_stays().await[0]).await;
    assert_eq!(preview["pauses"][0]["locations"], 20);
    assert_eq!(b.bodies("c01-location").await.len(), 0);
    // その記録だけでできた滞在も同じ
    assert_eq!(b.bodies("s01-stay").await.len(), 0);
}

impl Bench {
    /// 位置 1 件。滞在になる所から離れた、移動の途中。
    async fn walk(&self, at: DateTime<Utc>) {
        self.dwell(at, 1, 1, 35.5).await;
    }

    async fn photo(&self, at: DateTime<Utc>, name: &str) {
        let sha = media_tests::sha_of(at.to_string().as_bytes());
        let at = at.to_rfc3339();
        let place = json!({"lat": 36.0, "lon": 139.0});
        let item = media_tests::record(self.user, "c01-photo", &sha, name, &at, place);
        let got = self.ingest(item).await;
        assert!(is_stored(&got), "{got}");
    }

    /// `at` の記録に、本文の違う前の版を 1 つ積む。
    async fn older_version(&self, source: &str, at: DateTime<Utc>) {
        sqlx::query(
            "INSERT INTO core.event_version
               (event_id, user_id, logical_source, version_no, event_time, content_hash, raw, payload)
             SELECT id, user_id, logical_source, 1, event_time, content_hash, 'older' || raw, payload
               FROM core.event WHERE user_id = $1 AND logical_source = $2 AND event_time = $3",
        )
        .bind(self.user)
        .bind(source)
        .bind(at)
        .execute(&self.app.pool)
        .await
        .unwrap();
    }

    /// 書庫の Chrome の履歴。
    async fn chrome(&self, at: DateTime<Utc>, title: &str, located: bool) {
        let mut item = json!({"title": title, "url": "https://example.com/"});
        if located {
            item["locationInfos"] = json!([{"name": "n"}]);
        }
        self.archive("c03-chrome-history", at, item).await;
    }

    /// 12:00〜12:29 と 13:20〜13:49 の滞在の間に、12:35 と 13:15 の移動の位置と、12:40〜13:10 の位置 30 件。
    async fn two_places(&self) {
        self.dwell(noon(), 1, 30, 35.0).await;
        self.walk(minute(35)).await;
        self.dwell(minute(40), 1, 30, 36.0).await;
        self.walk(minute(75)).await;
        self.dwell(minute(80), 1, 30, 37.0).await;
    }

    /// 消した滞在のうち、`at` に始まる物。
    async fn erased_at(&self, at: DateTime<Utc>) -> Uuid {
        sqlx::query_scalar(
            "SELECT id FROM core.event WHERE user_id = $1 AND logical_source = 's01-stay' AND deleted_by = 'user'
                AND event_time = $2",
        )
        .bind(self.user)
        .bind(at)
        .fetch_one(&self.app.pool)
        .await
        .unwrap()
    }

    /// `from` から `to` までの記録の、本文・時刻・削除の印・前の版。
    async fn rows(&self, source: &str, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT e.logical_source || jsonb_build_array(e.id, e.event_time, e.raw, e.payload, e.deleted_at, e.deleted_by,
                      (SELECT jsonb_agg(jsonb_build_array(v.version_no, v.event_time, v.raw, v.payload) ORDER BY v.version_no)
                         FROM core.event_version v WHERE v.event_id = e.id))::text
               FROM core.event e WHERE e.user_id = $1 AND e.logical_source = $2 AND e.event_time BETWEEN $3 AND $4
              ORDER BY e.event_time, e.id",
        )
        .bind(self.user)
        .bind(source)
        .bind(from)
        .bind(to)
        .fetch_all(&self.app.pool)
        .await
        .unwrap()
    }
}

/// 見える位置を挟んだ停止は、片方の滞在だけを本文ごと消しても残り、残る件数が確認に出る。
/// もう片方も本文ごと消すと、その確認に出て、一緒に消える。どちらを先に消しても同じ。見えている移動の位置は消えない。
// Scenario: 片方の滞在だけを消したときは、見える位置の向こうの停止には届かない
// Scenario: 前後の滞在を両方とも消すと、見える位置を挟んだ停止の分も消える
#[tokio::test]
async fn purging_both_sides_takes_the_middle_past_visible_positions() {
    for order in [[0, 80], [80, 0]] {
        let b = Bench::new().await;
        b.two_places().await;
        let late = b.at(noon() + h(10));
        late.late_stop("location", minute(40), minute(70)).await;
        assert_eq!(
            b.stays().await,
            [(minute(0), minute(29)), (minute(80), minute(109))]
        );
        let walked = [
            b.rows("c01-location", minute(35), minute(35)).await,
            b.rows("c01-location", minute(75), minute(75)).await,
        ];
        b.erase_all().await;
        let middle = json!([stopped(minute(40), minute(70), [30, 0, 1])]);

        let first = late.purge(b.erased_at(minute(order[0])).await).await;
        assert_eq!(
            (&first["pauses"], &first["remaining"]),
            (&json!([]), &middle)
        );
        assert_eq!(first["counts"]["locations"], 30);
        assert_eq!(first["counts"]["stays"], 1);
        assert_eq!(b.bodies("c01-location").await.len(), 62);

        let second = late.purge(b.erased_at(minute(order[1])).await).await;
        assert_eq!(
            (&second["pauses"], &second["remaining"]),
            (&middle, &json!([]))
        );
        assert_eq!(second["counts"]["locations"], 60);
        assert_eq!(second["counts"]["stays"], 2);
        assert_eq!(b.bodies("c01-location").await, [minute(35), minute(75)]);
        assert_eq!(b.live("c01-location").await, [minute(35), minute(75)]);
        assert_eq!(b.bodies("s01-stay").await.len(), 0);
        let after = [
            b.rows("c01-location", minute(35), minute(35)).await,
            b.rows("c01-location", minute(75), minute(75)).await,
        ];
        assert_eq!(after, walked);
    }
}

/// 間に別の滞在があれば、それが一覧に出ていても、消しただけでも、間の停止の分は残る。それも本文ごと消すと、両側が消える。
// Scenario: 間に別の滞在があれば、前後を消しても間の停止の分は残る
#[tokio::test]
async fn purging_both_sides_stops_at_a_stay_between() {
    for erased in [false, true] {
        let b = Bench::new().await;
        for n in [0, 60, 120] {
            b.dwell(minute(n), 1, 20, 35.0).await;
        }
        for n in [40, 100] {
            b.walk(minute(n - 10)).await;
            b.dwell(minute(n), 1, 10, 36.0).await;
            b.walk(minute(n + 15)).await;
        }
        let late = b.at(noon() + h(10));
        for n in [40, 100] {
            late.late_stop("location", minute(n), minute(n + 10)).await;
        }
        assert_eq!(b.stays().await.len(), 3);
        b.erase_all().await;
        let [first, between, last] = [0, 60, 120].map(minute);
        let ids = [
            b.erased_at(first).await,
            b.erased_at(between).await,
            b.erased_at(last).await,
        ];
        if !erased {
            b.restore(ids[1]).await;
        }
        let left = |n| stopped(minute(n), minute(n + 10), [10, 0, 0]);
        let shown = [late.purge(ids[0]).await, late.purge(ids[2]).await];
        for (got, n) in shown.iter().zip([40, 100]) {
            assert_eq!(
                (&got["pauses"], &got["remaining"]),
                (&json!([]), &json!([left(n)]))
            );
        }
        // 間の滞在の 20 件・移動の 4 件・止めた時間の 20 件
        assert_eq!(b.bodies("c01-location").await.len(), 44, "{erased}");
        if !erased {
            b.erase(ids[1]).await;
        }
        let got = late.purge(ids[1]).await;
        assert_eq!(got["pauses"], json!([left(40), left(100)]));
        assert_eq!(
            b.bodies("c01-location").await,
            [30, 55, 90, 115].map(minute),
            "{erased}"
        );
    }
}

/// 間の停止が 2 つでも、日をまたいでも、前後を両方とも本文ごと消せば全部消える。
// Scenario: 間に停止が 2 つあっても、日をまたいでも、前後を両方消せば全部消える
#[tokio::test]
async fn purging_both_sides_takes_every_pause_between_across_days() {
    let b = Bench::new().await;
    let late = b.at(noon() + h(80));
    late.dwell(noon(), 1, 20, 35.0).await;
    late.dwell(noon() + h(48), 1, 20, 37.0).await;
    let walks = [noon() + h(1), noon() + h(20), noon() + h(47)];
    for at in walks {
        late.walk(at).await;
    }
    let stops = [noon() + h(5), noon() + h(29)];
    for at in stops {
        late.dwell(at, 1, 5, 36.0).await;
        late.late_stop("location", at, at + h(1)).await;
    }
    b.erase_all().await;
    let both = json!(stops.map(|at| stopped(at, at + h(1), [5, 0, 0])));
    let first = late.purge(b.erased_at(noon()).await).await;
    assert_eq!((&first["pauses"], &first["remaining"]), (&json!([]), &both));
    let second = late.purge(b.erased_at(noon() + h(48)).await).await;
    assert_eq!(second["pauses"], both);
    assert_eq!(b.bodies("c01-location").await, walks);
    assert_eq!(b.live("c01-location").await, walks);
}

/// 消した滞在を戻していれば、もう片方を本文ごと消しても、間の停止の分は残る。
// Scenario: 片方を戻していれば、もう片方を消しても間の停止の分は残る
#[tokio::test]
async fn purging_one_side_after_restoring_the_other_keeps_the_middle() {
    let b = Bench::new().await;
    b.two_places().await;
    let late = b.at(noon() + h(10));
    late.late_stop("location", minute(40), minute(70)).await;
    b.erase_all().await;
    let first = b.erased_at(minute(0)).await;
    b.restore(first).await;
    let got = late.purge(b.erased_at(minute(80)).await).await;
    let middle = json!([stopped(minute(40), minute(70), [30, 0, 1])]);
    assert_eq!((&got["pauses"], &got["remaining"]), (&json!([]), &middle));
    assert_eq!(b.bodies("c01-location").await.len(), 62);
    assert_eq!(b.stays().await, [(minute(0), minute(29))]);
}

/// 位置とブラウザ履歴を両方止めた時間の、場所の付いた書庫の履歴は、隣の滞在と一緒に前の版まで消える。付いていない物は残る。
/// 早い再開が届いても、消した分は出ない。
// Scenario: 位置とブラウザ履歴を止めた時間の、場所の付いた Chrome の履歴も一緒に消える
#[tokio::test]
async fn purging_takes_hidden_histories_with_a_place() {
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    b.chrome(minute(22), "two", true).await;
    b.older_version("c03-chrome-history", minute(22)).await;
    b.chrome(minute(27), "three", true).await;
    b.chrome(minute(28), "four", false).await;
    let late = b.at(noon() + h(10));
    let pause = Uuid::new_v4();
    let mut op = late.phone_op(pause, "start", minute(20));
    op["kinds"] = json!(["location", "pc_browser"]);
    op["end_at"] = json!(minute(30));
    assert_eq!(late.op(false, op).await["accepted"], true);
    assert!(b.live("c03-chrome-history").await.is_empty());
    let plain = b.rows("c03-chrome-history", minute(28), minute(28)).await;
    b.erase_all().await;
    let got = late.purge(b.erased_at(minute(0)).await).await;
    assert_eq!(
        got["pauses"],
        json!([stopped(minute(20), minute(30), [10, 2, 0])])
    );
    assert_eq!(got["remaining"], json!([]));
    assert_eq!(got["counts"]["archive_items"], 2);
    assert_eq!(b.bodies("c03-chrome-history").await, [minute(28)]);
    let versions: Vec<String> = sqlx::query_scalar(
        "SELECT raw || payload::text FROM core.event_version WHERE user_id = $1 AND logical_source = 'c03-chrome-history'",
    )
    .bind(b.user)
    .fetch_all(&b.app.pool)
    .await
    .unwrap();
    assert_eq!(versions, ["{}"]);
    assert_eq!(
        b.rows("c03-chrome-history", minute(28), minute(28)).await,
        plain
    );
    late.late_resume(pause, minute(20)).await;
    assert_eq!(b.live("c03-chrome-history").await, [minute(28)]);
}

/// 位置だけを止めた時間の履歴は隠れていないので、場所が付いていても、前後を両方とも消しても残る。
// Scenario: 位置だけを止めた時間の履歴は、見えたまま残る
#[tokio::test]
async fn purging_keeps_visible_histories() {
    let b = Bench::new().await;
    b.hour_at_one_place().await;
    b.chrome(minute(25), "two", true).await;
    b.older_version("c03-chrome-history", minute(25)).await;
    let before = b.rows("c03-chrome-history", minute(25), minute(25)).await;
    let late = b.at(noon() + h(10));
    late.late_stop("location", minute(20), minute(30)).await;
    b.erase_all().await;
    let stays = b.erased_stays().await;
    assert_eq!(stays.len(), 2);
    for (stay, taken) in stays.into_iter().zip([true, false]) {
        let got = late.purge(stay).await;
        assert_eq!(got["counts"]["archive_items"], 0);
        let middle = json!([stopped(minute(20), minute(30), [10, 0, 0])]);
        let want = if taken { middle } else { json!([]) };
        assert_eq!((&got["pauses"], &got["remaining"]), (&want, &json!([])));
    }
    assert_eq!(b.live("c03-chrome-history").await, [minute(25)]);
    assert_eq!(
        b.rows("c03-chrome-history", minute(25), minute(25)).await,
        before
    );
    assert_eq!(b.bodies("c01-location").await.len(), 0);
}

/// ブラウザ履歴だけを止めた時間の、場所の付いた履歴は、前後の滞在を両方とも消した時だけ消える。
/// 滞在の時間まで続く停止なら、滞在の間の分だけを数える（滞在の時間の分は、その滞在と一緒に消える）。
// Scenario: ブラウザ履歴だけを止めた時間の場所の付いた履歴は、前後を両方消したときだけ消える
#[tokio::test]
async fn purging_both_sides_takes_histories_of_a_browser_pause() {
    for (from, to) in [(40, 70), (10, 70)] {
        let b = Bench::new().await;
        b.dwell(noon(), 1, 30, 35.0).await;
        let walks = [35, 50, 75].map(minute);
        for at in walks {
            b.walk(at).await;
        }
        b.dwell(minute(80), 1, 30, 37.0).await;
        b.chrome(minute(15), "x", true).await;
        b.chrome(minute(45), "one", true).await;
        b.chrome(minute(46), "two", false).await;
        let late = b.at(noon() + h(10));
        late.late_stop("pc_browser", minute(from), minute(to)).await;
        b.erase_all().await;
        let middle = json!([stopped(minute(from.max(29)), minute(to), [0, 1, 0])]);
        let first = late.purge(b.erased_at(minute(0)).await).await;
        assert_eq!(
            (&first["pauses"], &first["remaining"]),
            (&json!([]), &middle)
        );
        assert_eq!(first["counts"]["archive_items"], 1);
        assert_eq!(
            b.bodies("c03-chrome-history").await,
            [minute(45), minute(46)]
        );
        let second = late.purge(b.erased_at(minute(80)).await).await;
        assert_eq!(
            (&second["pauses"], &second["remaining"]),
            (&middle, &json!([]))
        );
        assert_eq!(b.bodies("c03-chrome-history").await, [minute(46)]);
        assert_eq!(b.live("c01-location").await, walks);
        assert_eq!(b.bodies("c01-location").await, walks);
    }
}

/// 位置とブラウザ履歴の停止がずれて重なっていても、記録は 1 度だけ数える。履歴は、位置の停止にかかる分をそちらに数える。
#[tokio::test]
async fn purging_counts_each_record_once_when_pauses_overlap() {
    let b = Bench::new().await;
    b.dwell(noon(), 1, 30, 35.0).await;
    b.walk(minute(35)).await;
    b.dwell(minute(40), 1, 20, 36.0).await;
    b.walk(minute(75)).await;
    b.dwell(minute(80), 1, 30, 37.0).await;
    for n in [45, 55, 65] {
        b.chrome(minute(n), "x", true).await;
    }
    let late = b.at(noon() + h(10));
    late.late_stop("location", minute(40), minute(60)).await;
    late.late_stop("pc_browser", minute(50), minute(70)).await;
    b.erase_all().await;
    let middle = json!([
        stopped(minute(40), minute(60), [20, 1, 1]),
        stopped(minute(50), minute(70), [0, 1, 0])
    ]);
    let first = late.purge(b.erased_at(minute(0)).await).await;
    assert_eq!(first["remaining"], middle);
    let second = late.purge(b.erased_at(minute(80)).await).await;
    assert_eq!(second["pauses"], middle);
    assert_eq!(second["counts"]["archive_items"], 2);
    assert_eq!(b.bodies("c03-chrome-history").await, [minute(45)]);
}

/// 前後を両方とも本文ごと消しても、間の写真（見えている物・写真の停止で隠れた物）・アプリ利用・本人が別に消した位置は、
/// 本文・時刻・前の版・削除の印のどれも変わらない。
// Scenario: 前後を両方消しても、間の写真・アプリ利用・別に消した記録は残る
#[tokio::test]
async fn purging_both_sides_keeps_everything_else_between() {
    let b = Bench::new().await;
    b.two_places().await;
    b.photo(minute(45), "a.jpg").await;
    b.older_version("c01-photo", minute(45)).await;
    b.photo(minute(52), "c.jpg").await;
    let usage = b.record("c01-app-usage", minute(45), json!({"kind": "foreground"}));
    assert!(is_stored(&b.ingest(usage).await));
    b.erased_by_owner("c01-location", minute(55), minute(55))
        .await;
    // アプリ利用の停止で隠れた書庫の項目は、場所が付いていても一緒に消さない
    sqlx::query(
        "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind)
         VALUES ('c03-myactivity-android', 'c03-myactivity-android', 86400, 'none') ON CONFLICT DO NOTHING",
    )
    .execute(&b.app.pool)
    .await
    .unwrap();
    let place = json!({"title": "x", "locationInfos": [{"name": "n"}]});
    b.archive("c03-myactivity-android", minute(52), place).await;
    let late = b.at(noon() + h(10));
    late.late_stop("app_usage", minute(50), minute(54)).await;
    late.late_stop("media", minute(50), minute(54)).await;
    late.late_stop("location", minute(40), minute(70)).await;
    let others = || async {
        let mut rows = b.rows("c01-photo", minute(40), minute(70)).await;
        rows.extend(b.rows("c01-app-usage", minute(40), minute(70)).await);
        rows.extend(b.rows("c01-location", minute(55), minute(55)).await);
        rows.extend(
            b.rows("c03-myactivity-android", minute(52), minute(52))
                .await,
        );
        rows
    };
    let before = others().await;
    assert_eq!(before.len(), 5);
    assert!(b.live("c03-myactivity-android").await.is_empty());
    assert!(before[0].contains("older"));
    assert_eq!(b.live("c01-photo").await, [minute(45)]);
    b.erase_all().await;
    for at in [0, 80] {
        late.purge(b.erased_at(minute(at)).await).await;
    }
    assert_eq!(others().await, before);
    assert_eq!(b.bodies("c01-location").await, [35, 55, 75].map(minute));
}

/// 前後を両方とも消した後に早い再開が届いても、消した分は出ない。見える位置を挟んだ停止へ新しく届いた位置は、消さずに入る。
// Scenario: 前後を両方消した後に早い再開が届いても、消した分は出ず、後から届いた分は残る
#[tokio::test]
async fn an_early_resume_after_purging_past_visible_positions_shows_only_new_records() {
    let b = Bench::new().await;
    b.two_places().await;
    let late = b.at(noon() + h(10));
    let pause = late.late_stop("location", minute(40), minute(70)).await;
    b.erase_all().await;
    for at in [0, 80] {
        late.purge(b.erased_at(minute(at)).await).await;
    }
    late.late_resume(pause, minute(50)).await;
    let new = minute(60) + Duration::seconds(30);
    assert!(is_stored(&late.location(new).await));
    crate::stay_store::rebuild_day(&b.app.pool, b.user, crate::stay_store::jst_date(noon()))
        .await
        .unwrap();
    let left = [minute(35), new, minute(75)];
    assert_eq!(b.live("c01-location").await, left);
    assert_eq!(b.bodies("c01-location").await, left);
    assert!(b.stays().await.is_empty());
}

/// 確認の後に、一緒に消える履歴か、隠れたまま残る件数が変わったら、断って何も消さない。
// Scenario: 確認の後に、消える履歴か残る件数が変わったら断る
#[tokio::test]
async fn purging_is_refused_when_histories_or_the_rest_changed() {
    let b = Bench::new().await;
    b.two_places().await;
    b.chrome(minute(45), "one", true).await;
    let late = b.at(noon() + h(10));
    let pause = late.late_stop("location", minute(40), minute(70)).await;
    late.late_stop("pc_browser", minute(40), minute(50)).await;
    b.erase_all().await;
    let first = b.erased_at(minute(0)).await;
    let refused = |stay: Uuid, shown: Value| {
        let (late, b) = (&late, &b);
        async move {
            let before = (
                b.bodies("c01-location").await,
                b.bodies("c03-chrome-history").await,
            );
            let (code, got) = late.purge_expecting(stay, &shown).await;
            assert_eq!(
                (code, &got["reason"]),
                (StatusCode::CONFLICT, &json!("counts_changed"))
            );
            let after = (
                b.bodies("c01-location").await,
                b.bodies("c03-chrome-history").await,
            );
            assert_eq!(after, before);
        }
    };
    // 残る位置が 1 件減る（13:09 に再開していた）。消える件数は変わらない
    let shown = late.purge_preview(first).await;
    assert_eq!(
        shown["remaining"],
        json!([stopped(minute(40), minute(70), [30, 1, 1])])
    );
    late.late_resume(pause, minute(69)).await;
    assert_eq!(late.purge_preview(first).await["counts"], shown["counts"]);
    refused(first, shown).await;
    late.purge(first).await;
    // 一緒に消える履歴が 1 件増える（ブラウザの停止が延びていた）
    b.chrome(minute(55), "two", true).await;
    let last = b.erased_at(minute(80)).await;
    let shown = late.purge_preview(last).await;
    assert_eq!(shown["counts"]["archive_items"], 1);
    late.late_stop("pc_browser", minute(50), minute(60)).await;
    refused(last, shown).await;
    assert_eq!(late.purge(last).await["counts"]["archive_items"], 2);
}

/// 多くの記録を隠す・戻すのも、過ぎた停止が多い時の取り込みも、数に比例を超えて遅くならない。
/// 時間でなく「終わるか」と中身で見る（1 件ごとの突き合わせに戻ると、試験の問い合わせの上限で落ちる）。
#[tokio::test]
async fn hiding_and_restoring_many_records_finishes() {
    const RECORDS: i64 = 30_000;
    let db = testdb::isolated().await;
    let b = Bench::with(App::for_test(db.pool().await, TOKEN)).await;
    sqlx::query(
        "INSERT INTO core.event (id, user_id, logical_source, device_id, origin, event_time, tz_offset_min, tz_id,
                                 schema_version, content_hash, raw, payload)
         SELECT gen_random_uuid(), $1, 'c02-window', 'd', 'collected', $2 + i * interval '1 second', 540, 'Asia/Tokyo',
                1, i::text, '{}', '{\"kind\":\"foreground\"}' FROM generate_series(1, $3) i",
    )
    .bind(b.user)
    .bind(noon())
    .bind(RECORDS)
    .execute(&b.app.pool)
    .await
    .unwrap();
    let late = b.at(noon() + h(10));
    let pause = Uuid::new_v4();
    let mut start = late.phone_op(pause, "start", noon());
    start["kinds"] = json!(["pc_window"]);
    start["end_at"] = json!(noon() + h(9));
    let clock = std::time::Instant::now();
    assert_eq!(late.op(false, start).await["accepted"], true);
    let hide = clock.elapsed();
    assert_eq!(late.live("c02-window").await.len(), 0);
    let clock = std::time::Instant::now();
    assert_eq!(
        late.op(false, late.phone_op(pause, "resume", noon())).await["accepted"],
        true
    );
    let restore = clock.elapsed();
    assert_eq!(late.live("c02-window").await.len() as i64, RECORDS);
    // 10 年ぶんの毎日の停止の後の、取り込みの判定 100 件
    sqlx::query(
        "INSERT INTO core.coverage_span (id, user_id, logical_source, kind, started_at, ended_at, note)
         SELECT gen_random_uuid(), $1, 'c02-window', 'stopped', $2 - i * interval '1 day',
                $2 - i * interval '1 day' + interval '8 hours', 'pause' FROM generate_series(1, 3650) i",
    )
    .bind(b.user)
    .bind(noon())
    .execute(&b.app.pool)
    .await
    .unwrap();
    let req: IngestRequest = serde_json::from_value(b.record(
        "c02-window",
        noon() + h(1),
        json!({"kind": "foreground"}),
    ))
    .unwrap();
    let clock = std::time::Instant::now();
    let mut tx = b.app.pool.begin().await.unwrap();
    for _ in 0..100 {
        assert!(!crate::pause::covers(&mut tx, &req).await.unwrap());
    }
    eprintln!(
        "{RECORDS} 件: 隠す {hide:?} 戻す {restore:?} / 判定 100 件 {:?}",
        clock.elapsed()
    );
}

/// 当たる停止は必ず外枠に重なる（外枠で絞っても、当たりを落とさない）。
#[tokio::test]
async fn the_box_never_misses_a_hit() {
    let pool = testdb::pool().await;
    let missed: i64 = sqlx::query_scalar(
        "WITH g AS (SELECT $1::timestamptz + n * interval '1 hour' AS t FROM generate_series(0, 6) n),
              r AS (SELECT src, a.t AS at,
                           jsonb_build_object('begin', x.t, 'end_time', x.t, 'range_end', x.t, 'granularity', gran,
                                              'last_used', y.t, 'last_visible', '1970-01-01T00:00:00Z') AS body
                      FROM g a, g x, g y,
                           unnest(ARRAY['c03-timeline-visit','c01-app-usage-rollup','c02-window','c01-location']) src,
                           unnest(ARRAY['daily','yearly']) gran)
         SELECT count(*) FROM r CROSS JOIN LATERAL core.pause_box(src, at, NULL, body) b, g s, g e
          WHERE s.t < e.t AND core.pause_hits(src, at, NULL, body, s.t, e.t) AND NOT (s.t < b.hi AND e.t > b.lo)",
    )
    .bind(noon())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(missed, 0);
}

/// 隠した記録に、止めた時間の外へ動く更新が届いたら、更新を当てて見えるようにする（受理と答えて捨てない）。
#[tokio::test]
async fn an_update_out_of_the_pause_brings_the_record_back() {
    let b = Bench::new().await;
    let visit = |at: DateTime<Utc>, n: i64| {
        let mut r = b.record("c02-browser-history", at, json!({"n": n}));
        r["external_id"] = json!(format!("moved-{}", b.user));
        r
    };
    assert!(is_stored(&b.ingest(visit(noon() + h(2), 1)).await));
    let late = b.at(noon() + h(10));
    let mut start = late.phone_op(Uuid::new_v4(), "start", noon() + h(1));
    start["kinds"] = json!(["pc_browser"]);
    start["end_at"] = json!(noon() + h(3));
    assert_eq!(late.op(false, start).await["accepted"], true);
    assert!(late.live("c02-browser-history").await.is_empty());
    assert!(is_stored(&late.ingest(visit(noon() + h(4), 2)).await));
    assert_eq!(late.live("c02-browser-history").await, vec![noon() + h(4)]);
}

// ------------------------------------------------------------------ 口

#[tokio::test]
async fn bad_operations_are_refused_with_a_reason() {
    let b = Bench::new().await;
    let base = json!({"id": Uuid::new_v4(), "user_id": b.user, "pause_id": Uuid::new_v4(), "action": "start",
                      "kinds": ["location"], "end_at": noon() + h(1)});
    let with = |k: &str, v: Value| {
        let mut x = base.clone();
        x[k] = v;
        x
    };
    for (web, op, want) in [
        (true, with("kinds", json!([])), "invalid_kinds"),
        (
            true,
            with("kinds", json!(["location", "sleep"])),
            "invalid_kinds",
        ),
        (true, with("end_at", Value::Null), "invalid_range"),
        (true, with("end_at", json!(noon())), "invalid_range"),
        (true, with("start_at", json!(noon() - h(1))), "past_start"),
        (true, with("action", json!("stop")), "malformed"),
        (true, with("end_at", json!("明日")), "malformed"),
        (true, with("action", json!("resume")), "malformed"),
        (
            true,
            b.web_op(Uuid::new_v4(), "resume", None),
            "unknown_pause",
        ),
        (false, base.clone(), "missing_device"),
        (false, with("note", json!("x")), "unknown_field"),
    ] {
        let got = b.op(web, op.clone()).await;
        assert_eq!(
            (&got["accepted"], &got["error"]),
            (&json!(false), &json!(want)),
            "{op}"
        );
    }
    let mut early = b.phone_op(Uuid::new_v4(), "start", noon() - h(1));
    early["kinds"] = json!(["location"]);
    early["start_at"] = json!(noon() - h(5));
    early["end_at"] = json!(noon() + h(1));
    assert_eq!(b.op(false, early).await["error"], "past_start");
    // 別の利用者の停止には触れない
    let pause = b.stop(&["location"], None, noon() + h(1)).await;
    let mut other = b.web_op(pause, "resume", None);
    other["user_id"] = json!(Uuid::new_v4());
    assert_eq!(b.op(true, other).await["error"], "unknown_pause");
    let shorter = b.web_op(pause, "extend", Some(noon() + Duration::minutes(30)));
    assert_eq!(b.op(true, shorter).await["error"], "not_later");
}

/// 収集アプリと画面が同じ答えを読む。過ぎた時間も返る（後からさかのぼって読む時に飛ばすため）。
#[tokio::test]
async fn the_answer_lists_past_current_and_coming_spans() {
    let b = Bench::new().await;
    b.stop(&["location", "media"], None, noon() + h(1)).await;
    let coming = b
        .stop(&["location"], Some(noon() + h(9)), noon() + h(12))
        .await;
    let later = b.at(noon() + h(2));
    let uri = format!("/pauses?user_id={}", b.user);
    for web in [true, false] {
        let (code, got) = later.send(web, Method::GET, &uri, Value::Null).await;
        assert_eq!(code, StatusCode::OK);
        let names: Vec<&str> = got["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k["kind"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            ["location", "media", "app_usage", "pc_window", "pc_browser"]
        );
        assert_eq!(got["kinds"][0]["spans"].as_array().unwrap().len(), 2);
        assert_eq!(got["kinds"][1]["spans"].as_array().unwrap().len(), 1);
        assert_eq!(got["kinds"][2]["spans"], json!([]));
        assert_eq!(got["open"].as_array().unwrap().len(), 1);
        assert_eq!(got["open"][0]["pause_id"], json!(coming));
        assert_eq!(got["open"][0]["state"], "scheduled");
    }
    let since = (noon() + h(1)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let (_, got) = later
        .send(
            false,
            Method::GET,
            &format!("{uri}&since={since}"),
            Value::Null,
        )
        .await;
    assert_eq!(got["kinds"][0]["spans"].as_array().unwrap().len(), 1);
}

// ------------------------------------------------------------------ 途切れの知らせと稼働状況

impl Bench {
    async fn silent(&self, source: &str, now: DateTime<Utc>) -> bool {
        let mut conn = self.app.pool.acquire().await.unwrap();
        let mut found = crate::outage_store::inputs(&mut conn, self.user, now)
            .await
            .unwrap();
        found.retain(|s| s.logical_source == source);
        // 登録簿の行は試験どうしで共有なので、利用者の材料だけを残して開始日と対象の印を決める
        for s in &mut found {
            s.collection_started_on = Some("2026-01-01".parse().unwrap());
            s.target = true;
            s.retired_on = None;
            s.expected_gap_sec = 21_600;
        }
        crate::outage::judge(&found, now).is_empty()
    }
}

/// 止めている間は鳴らず、終わった後は「止めていなかった時間」だけで数える（想定間隔 6 時間 × 3 = 18 時間）。
// Scenario: 止めていた時間は経過に数えない
// Scenario: 毎晩止めていても、壊れた収集アプリの途切れは隠れない
#[tokio::test]
async fn paused_time_never_rings_but_does_not_hide_a_dead_collector() {
    let b = Bench::new().await;
    assert!(is_stored(&b.location(noon() - h(1)).await));
    b.stop(&["location"], None, noon() + h(72)).await;
    assert!(b.silent("c01-location", noon() + h(71)).await);
    // 止める前の 1 時間と、終わった後の 17 時間でちょうど 18 時間
    assert!(b.silent("c01-location", noon() + h(72 + 17)).await);
    assert!(
        !b.silent("c01-location", noon() + h(72 + 17) + Duration::minutes(1))
            .await
    );

    // 毎晩 8 時間止める人の、最初の日に壊れた収集アプリ: 停止の終わりから数え直さないので、2 日目には鳴る
    let n = Bench::new().await;
    assert!(is_stored(&n.location(noon() - h(1)).await));
    for day in 0..4 {
        n.stop(
            &["location"],
            Some(noon() + h(24 * day + 10)),
            noon() + h(24 * day + 18),
        )
        .await;
    }
    assert!(!n.silent("c01-location", noon() + h(24 + 9)).await);
}

/// 止める前から途切れていた分は、毎晩止めても同じ途切れのまま（止めるたびに閉じて開き直すと、毎朝鳴る）。
#[tokio::test]
async fn an_open_outage_keeps_its_identity_across_nightly_pauses() {
    let b = Bench::new().await;
    // 登録簿は共有なので、判定に要る欄は既にある `c01-location` の行をそのまま使う
    sqlx::query("UPDATE core.source SET collection_started_on = least(collection_started_on, '2026-01-01') WHERE logical_source = 'c01-location'")
        .execute(&b.app.pool)
        .await
        .unwrap();
    assert!(is_stored(&b.location(noon() - h(48)).await));
    for day in 0..3 {
        b.stop(
            &["location"],
            Some(noon() + h(24 * day + 10)),
            noon() + h(24 * day + 18),
        )
        .await;
    }
    let mut ids = std::collections::BTreeSet::new();
    for hour in 0..72 {
        let found = crate::outage_store::judge_and_record(
            &b.app.pool,
            b.user,
            noon() + h(hour),
            Some("phone"),
        )
        .await
        .unwrap();
        ids.insert(
            found
                .iter()
                .find(|e| e.outage.logical_source == "c01-location")
                .unwrap()
                .episode_id,
        );
    }
    assert_eq!(ids.len(), 1);
}

/// `core.pause_hits` の例外と、稼働状況で「観測でない」とする記録の一覧が同じである。
#[tokio::test]
async fn upkeep_list_matches_the_database_rule() {
    let pool = testdb::pool().await;
    for (source, kind) in crate::coverage::NON_OBSERVATION_GRID {
        let hits: bool = sqlx::query_scalar(
            "SELECT core.pause_hits($1, $2, NULL, $3, $2 - interval '1 hour', $2 + interval '1 hour')",
        )
        .bind(source)
        .bind(noon())
        .bind(json!({"kind": kind}))
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(!hits, "{source} {kind}");
    }
}

/// 書庫の「2 か月に 1 回」の知らせは、短い停止で延びない。止めている間は鳴らない。
// Scenario: 短い停止は書庫の知らせを延ばさない
#[tokio::test]
async fn a_short_pause_does_not_postpone_the_archive_reminder() {
    let b = Bench::new().await;
    let read = b
        .archive("c03-timeline-route", noon() - h(1), json!({}))
        .await;
    assert!(matches!(read, StoreOutcome::Inserted(_)));
    // 台帳が無いので、記録の届いた時刻（今の本物の時計）から数える
    let arrived: DateTime<Utc> =
        sqlx::query_scalar("SELECT ingest_time FROM core.event WHERE user_id = $1")
            .bind(b.user)
            .fetch_one(&b.app.pool)
            .await
            .unwrap();
    let days: i32 = sqlx::query_scalar(
        "SELECT alert_after_days FROM core.source WHERE logical_source = 'c03-timeline-route'",
    )
    .fetch_one(&b.app.pool)
    .await
    .unwrap();
    let due = arrived + Duration::days(i64::from(days));
    let near = b.at(due - h(2));
    near.stop(&["location"], None, due - h(1)).await;
    assert!(
        b.silent("c03-timeline-route", due + Duration::minutes(59))
            .await
    );
    assert!(
        !b.silent("c03-timeline-route", due + Duration::minutes(61))
            .await
    );
}

/// 数時間の停止は時刻つきで出て、その日の状態は残りの時間の記録で決まる。1 日を丸ごと覆えば「意図的な停止」。
/// 日をまたぐ停止は日ごとに切り、続けて止めた 2 つの停止は 1 つとみなす。
#[tokio::test]
async fn coverage_shows_partial_and_full_stops() {
    let b = Bench::new().await;
    sqlx::query("UPDATE core.source SET collection_started_on = least(collection_started_on, '2026-01-01') WHERE logical_source = 'c01-location'")
        .execute(&b.app.pool)
        .await
        .unwrap();
    assert!(is_stored(&b.location(noon()).await));
    // 6/10 22:30:30 〜 6/12 0:00（日本時間）を、途中でつないだ 2 つの停止で覆う
    let from = t("2027-06-10T13:30:30Z");
    let mid = t("2027-06-11T03:00:00Z");
    b.stop(&["location"], Some(from), mid).await;
    b.stop(&["location"], Some(mid), t("2027-06-11T15:00:00Z"))
        .await;
    let first = b.cell("c01-location", "2027-06-10").await;
    assert_eq!(first["state"], "recorded");
    assert_eq!(
        first["stopped_ranges"],
        json!([{"from": "22:30", "to": "24:00"}])
    );
    let full = b.cell("c01-location", "2027-06-11").await;
    assert_eq!(full["state"], "stopped");
    assert_eq!(
        full["stopped_ranges"],
        json!([{"from": "00:00", "to": "24:00"}])
    );
    assert_eq!(
        b.cell("c01-location", "2027-06-12").await["stopped_ranges"],
        json!([])
    );
    assert_eq!(
        b.cell("c02-window", "2027-06-11").await["stopped_ranges"],
        json!([])
    );
}

// ------------------------------------------------------------------ 端末の時計のずれ

impl Bench {
    /// 時計が `skew` ずれた携帯が、本当の時刻 `acted` に押し、`self.now` に届いた操作。
    fn skewed(
        &self,
        device: &str,
        pause: Uuid,
        action: &str,
        acted: DateTime<Utc>,
        skew: Duration,
    ) -> Value {
        let mut op = self.phone_op(pause, action, acted + skew);
        op["sent_at"] = json!(self.now + skew);
        op["device_id"] = json!(device);
        op
    }

    async fn location_spans(&self) -> Value {
        let uri = format!("/pauses?user_id={}", self.user);
        let (_, got) = self.send(true, Method::GET, &uri, Value::Null).await;
        got["kinds"][0]["spans"].clone()
    }
}

/// 画面で延ばした後に、時計が 15 分遅い携帯で再開する。すぐ届いても、圏外で後から届いても、送り直しても、再開が効く。
// Scenario: 画面で延ばした後の、時計の遅れた携帯からの再開が効く
#[tokio::test]
async fn a_slow_phone_can_resume_after_a_web_extension() {
    for skew in [-15_i64, -50, 0, 15, 50] {
        for late in [false, true] {
            let b = Bench::new().await;
            let pause = b.stop(&["location"], None, noon() + h(3)).await;
            let web = b.at(noon() + h(2));
            let longer = web.web_op(pause, "extend", Some(noon() + h(8)));
            assert_eq!(web.op(true, longer).await["accepted"], true);
            let pressed = noon() + h(2) + Duration::minutes(5);
            let there = b.at(if late { noon() + h(6) } else { pressed });
            let skew = Duration::minutes(skew);
            let mut resume = there.skewed("phone-01", pause, "resume", pressed, skew);
            assert_eq!(there.op(false, resume.clone()).await["accepted"], true);
            assert!(
                is_stored(&there.location(noon() + h(4)).await),
                "再開が効いていない: ずれ {skew}・後から届く {late}"
            );
            let spans = there.location_spans().await;
            resume["sent_at"] = json!(there.now + skew + Duration::minutes(3));
            let again = b.at(there.now + Duration::minutes(3));
            assert_eq!(again.op(false, resume).await["duplicate"], true);
            assert_eq!(again.location_spans().await, spans);
        }
    }
}

/// 画面と、時計のずれた 2 台の携帯の操作を、全部の順と組み合わせで当てる。作りに依らない約束だけを見る:
/// 届いた順（`seq`）に依らない・届くのにかかった時間で同じ端末の操作が入れ替わらない・最後に押したのが再開なら、その後は止めない。
#[test]
fn skewed_clocks_keep_the_order_of_presses() {
    let at = |n: i64| noon() + Duration::minutes(n);
    let start = Op {
        seq: 9,
        at: at(0),
        order: at(0),
        clock: 0,
        action: Action::Start {
            start: at(0),
            end: at(600),
        },
    };
    let mut seen = 0;
    let acts = [Action::Resume, Action::Extend { end: at(900) }];
    // 3 手を 5 分おきに押す。どの時計・どの操作・どれだけずれているか・届くのに何分かかるかを全部
    for skews in [[0, 0], [-15, 0], [-50, 20], [15, -30], [50, 50]] {
        for code in 0..27 * 8 * 8 {
            let digit = |base: usize, n: u32, of: usize| of / base.pow(n) % base;
            let (clocks, picks, slow) = (code % 27, code / 27 % 8, code / (27 * 8));
            // `gap` 秒おきに押し、届くのに `delay` 秒かかる物がある
            let build = |gap: i64, delay: i64| -> Vec<Op> {
                (0..3_u32)
                    .map(|n| {
                        let pressed = at(60) + Duration::seconds(gap * i64::from(n));
                        let clock = digit(3, n, clocks);
                        let skew = if clock == 0 { 0 } else { skews[clock - 1] };
                        let late = if clock == 0 {
                            0
                        } else {
                            delay * digit(2, n, slow) as i64
                        };
                        Op {
                            seq: i64::from(n) + 10,
                            at: pressed + Duration::minutes(skew),
                            order: pressed + Duration::seconds(late),
                            clock,
                            action: acts[digit(2, n, picks)],
                        }
                    })
                    .collect()
            };
            let answer = |ops: &[Op], seqs: [i64; 3]| {
                let mut all = vec![start];
                all.extend(ops.iter().zip(seqs).map(|(o, seq)| Op { seq, ..*o }));
                replay(&all)
            };
            let ops = build(300, 0);
            let want = answer(&ops, [10, 11, 12]);
            for seqs in [[12, 11, 10], [11, 12, 10], [1, 3, 2]] {
                assert_eq!(answer(&ops, seqs), want, "届いた順で変わる: {ops:?}");
            }
            // 最後に押した操作だけで、その後（ずれの幅より後）が決まる
            let after = at(400);
            assert_eq!(
                want.iter().any(|(s, e)| *s <= after && after < *e),
                ops[2].action != Action::Resume,
                "最後に押した操作が効いていない: {ops:?} {want:?}"
            );
            // 1 台だけなら、5 秒おきに押して届くのに 25 秒かかった操作があっても入れ替わらない。
            // 時計の合った端末なら、画面の操作が混ざっても同じ
            let alone = (0..3).all(|n| digit(3, n, clocks) == 1);
            let exact = (0..3).all(|n| digit(3, n, clocks) != 2) && skews[0] == 0;
            if alone || exact {
                let ops = build(5, 25);
                let got = answer(&ops, [10, 11, 12]);
                assert_eq!(answer(&ops, [12, 11, 10]), got);
                assert_eq!(
                    got.iter().any(|(s, e)| *s <= after && after < *e),
                    ops[2].action != Action::Resume,
                    "届くのにかかった時間で入れ替わった: {ops:?} {got:?}"
                );
            }
            seen += 1;
        }
    }
    assert!(seen > 1000, "組み合わせが少ない: {seen}");
}

/// 時計の遅れた携帯で、画面で再開した後に改めて延ばす（止める側の操作も、受理したのに効かない事が無い）。
#[tokio::test]
async fn a_slow_phone_can_stop_again_after_a_web_resume() {
    let b = Bench::new().await;
    let pause = b.stop(&["location"], None, noon() + h(3)).await;
    let web = b.at(noon() + h(1));
    let resume = web.web_op(pause, "resume", None);
    assert_eq!(web.op(true, resume).await["accepted"], true);
    let pressed = noon() + h(1) + Duration::minutes(5);
    let there = b.at(pressed);
    let mut extend = there.skewed("phone-01", pause, "extend", pressed, Duration::minutes(-15));
    extend["end_at"] = json!(noon() + h(6));
    assert_eq!(there.op(false, extend).await["accepted"], true);
    assert!(is_paused(&there.location(noon() + h(4)).await));
}

/// 同じ端末の「延ばす → 再開」が、片方だけ届くのに時間がかかっても、入れ替わらない。2 台の端末のずれは別々に見る。
#[tokio::test]
async fn transit_time_does_not_swap_presses() {
    for first_arrives_last in [false, true] {
        let b = Bench::new().await;
        let pause = b.stop(&["location"], None, noon() + h(3)).await;
        let there = b.at(noon() + h(1));
        let (fast, slow) = (Duration::minutes(20), Duration::minutes(-40));
        let mut extend = there.skewed("phone-01", pause, "extend", noon() + h(1), fast);
        extend["end_at"] = json!(noon() + h(8));
        let resumed = noon() + h(1) + Duration::seconds(5);
        // 延ばす操作は、送ってから 25 秒かかって届く
        let arrive = |op: Value, secs: i64| {
            let b = b.at(noon() + h(1) + Duration::seconds(secs));
            async move { assert_eq!(b.op(false, op).await["accepted"], true) }
        };
        let resume = b
            .at(resumed)
            .skewed("phone-01", pause, "resume", resumed, fast);
        if first_arrives_last {
            arrive(resume, 5).await;
            arrive(extend, 25).await;
        } else {
            arrive(extend, 25).await;
            arrive(resume, 30).await;
        }
        assert!(is_stored(&there.location(noon() + h(4)).await));
        // もう 1 台の、時計の遅れた端末が延ばし直す
        let again = noon() + h(1) + Duration::minutes(10);
        let mut other = b.at(again).skewed("phone-02", pause, "extend", again, slow);
        other["end_at"] = json!(noon() + h(8));
        arrive(other, 600).await;
        assert!(is_paused(&there.location(noon() + h(5)).await));
    }
}

/// 止めた時間に保存した写真と同じ中身を、再開した後に保存し直したら、新しい記録の原本は受け取る（記録が先に届いていれば）。
#[tokio::test]
async fn the_same_photo_saved_after_the_pause_keeps_its_original() {
    let tmp = media_tests::Tmp::new();
    let b = Bench::with(media_tests::app_with(tmp.made()).await).await;
    b.stop(&["media"], None, noon() + h(3)).await;
    let bytes = media_tests::unique_bytes("again");
    let sha = media_tests::sha_of(&bytes);
    let uri = format!("/media/originals/{sha}?user_id={}", b.user);
    let saved = |at: DateTime<Utc>| {
        media_tests::record(
            b.user,
            "c01-photo",
            &sha,
            "a.jpg",
            &at.to_rfc3339(),
            json!({}),
        )
    };
    assert!(is_paused(&b.ingest(saved(noon() + h(1))).await));
    assert!(is_stored(&b.ingest(saved(noon() + h(4))).await));
    assert_eq!(
        b.original(Method::HEAD, &uri, &[]).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        b.original(Method::PUT, &uri, &bytes).await,
        StatusCode::CREATED
    );
}

/// 時計の合った携帯で押した操作が届くまでの間に、画面で逆の操作をした。後に押した画面の方が効く。
#[tokio::test]
async fn a_web_press_during_transit_wins() {
    for (phone, web) in [("extend", "resume"), ("resume", "extend")] {
        let b = Bench::new().await;
        let pause = b.stop(&["location"], None, noon() + h(3)).await;
        let end = |action: &str| (action == "extend").then(|| noon() + h(8));
        let pressed = noon() + h(1);
        let mut late = b.phone_op(pause, phone, pressed);
        late["sent_at"] = json!(pressed);
        late["end_at"] = json!(end(phone));
        let screen = b.at(pressed + Duration::seconds(10));
        let op = screen.web_op(pause, web, end(web));
        assert_eq!(screen.op(true, op).await["accepted"], true);
        let there = b.at(pressed + Duration::seconds(25));
        assert_eq!(there.op(false, late).await["accepted"], true);
        let got = there.location(noon() + h(5)).await;
        assert_eq!(is_paused(&got), web == "extend", "{phone} の後の {web}");
    }
}

/// 進んでいた（遅れていた）携帯の時計が途中で直っても、後に押した再開が効く。
#[tokio::test]
async fn a_clock_fixed_between_presses_keeps_their_order() {
    for skew in [-30_i64, -3, 3, 30] {
        for web_extends in [false, true] {
            let b = Bench::new().await;
            let pause = Uuid::new_v4();
            let mut start = b.skewed("phone-01", pause, "start", noon(), Duration::minutes(skew));
            start["kinds"] = json!(["location"]);
            start["end_at"] = json!(noon() + h(3));
            assert_eq!(b.op(false, start).await["accepted"], true);
            let first = b.at(noon() + Duration::minutes(5));
            let mut extend = if web_extends {
                first.web_op(pause, "extend", None)
            } else {
                first.skewed(
                    "phone-01",
                    pause,
                    "extend",
                    first.now,
                    Duration::minutes(skew),
                )
            };
            extend["end_at"] = json!(noon() + h(8));
            assert_eq!(first.op(web_extends, extend).await["accepted"], true);
            let fixed = b.at(noon() + Duration::minutes(7));
            let resume = fixed.phone_op(pause, "resume", fixed.now);
            assert_eq!(fixed.op(false, resume).await["accepted"], true);
            assert!(
                is_stored(&fixed.location(noon() + h(5)).await),
                "ずれ {skew} 分・画面で延長 {web_extends}"
            );
        }
    }
}

/// 後から届いた停止で隠した時（本人が先に消していた時も）と、先に止めて入れなかった時で、画面の答えが同じになる（隠した記録の時刻・日・件数が、ほかの答えに残らない）。
// Scenario: 後から見えなくした記録は、初めから入れなかった時と同じ答えになる
#[tokio::test]
async fn a_hidden_record_answers_like_one_never_taken() {
    let noon = t("2026-06-10T03:00:00Z");
    let kinds = ["location", "media", "app_usage", "pc_window", "pc_browser"];
    let mut got = Vec::new();
    for (hide, erased) in [(true, false), (true, true), (false, false)] {
        let tmp = media_tests::Tmp::new();
        // 収集を始めた日は登録簿に 1 つなので、並んで走る試験に動かされないよう、専用の database で見る
        let db = testdb::isolated().await;
        let media = MediaConfig::with_dir(tmp.made()).with_free_probe(|_| Some(1 << 40));
        let app = App::for_test(db.pool().await, TOKEN).with_media(media);
        let mut b = Bench::with(app).await;
        b.app = b.app.with_warmup(std::time::Duration::ZERO);
        let later = b.at(noon + h(24 * 5));
        if !hide {
            b.at(noon).stop(&kinds, None, noon + h(48)).await;
        }
        for (n, at) in [noon - h(1), noon + h(1), noon + h(45)]
            .into_iter()
            .enumerate()
        {
            later.location(at).await;
            let visit = json!({"url": "https://example.com/", "title": "x"});
            let mut visit = b.record("c02-browser-history", at, visit);
            visit["external_id"] = json!(Uuid::new_v4());
            assert_eq!(later.ingest(visit).await["accepted"], true);
            let used = json!({"event_type": 1, "package": "p", "app_label": "a"});
            later.ingest(b.record("c01-app-usage", at, used)).await;
            let bytes = media_tests::unique_bytes("x");
            let sha = media_tests::sha_of(&bytes);
            let photo = media_tests::record(
                b.user,
                "c01-photo",
                &sha,
                "a.jpg",
                &at.to_rfc3339(),
                json!({}),
            );
            later.ingest(photo).await;
            if n == 2 {
                let missing = json!([{"id": Uuid::new_v4(), "user_id": b.user, "logical_source": "c01-photo", "device_id": "d",
                                      "sha256": sha, "reason": "vanished", "noticed_at": noon}]);
                later
                    .send(false, Method::POST, "/media/missing", missing)
                    .await;
            } else {
                let uri = format!("/media/originals/{sha}?user_id={}", b.user);
                later.original(Method::PUT, &uri, &bytes).await;
            }
        }
        if hide {
            let summary = later.view("/media/summary?x=1").await;
            assert_eq!(summary["sources"][0]["originals_stored"]["count"], 2);
            assert_eq!(summary["sources"][0]["missing"][0]["count"], 1);
            if erased {
                for source in ["c01-location", "c01-app-usage", "c02-browser-history"] {
                    b.erased_by_owner(source, noon, noon + h(47)).await;
                }
            }
            b.at(noon).stop(&kinds, None, noon + h(48)).await;
        }
        let mut all = Vec::new();
        for path in [
            "/coverage?from=2026-06-09&to=2026-06-15",
            "/outages?x=1",
            "/media/summary?x=1",
            "/day?date=2026-06-10",
            "/day?date=2026-06-11",
            "/day?date=2026-06-12",
        ] {
            let mut body = later.view(path).await;
            for o in body
                .get_mut("outages")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                o.as_object_mut().unwrap().remove("episode_id");
            }
            all.push((path, body));
        }
        got.push(all);
    }
    for hidden in &got[..2] {
        for (hidden, never) in hidden.iter().zip(&got[2]) {
            assert_eq!(hidden, never);
        }
    }
    let outages = got[0][1].1["outages"].as_array().unwrap();
    let place = outages
        .iter()
        .find(|o| o["logical_source"] == "c01-location");
    assert_eq!(place.unwrap()["last_alive_at"], json!(noon - h(1)));
    let photos = &got[0][2].1["sources"][0];
    assert_eq!(photos["originals_stored"]["count"], 1);
    assert_eq!(photos["missing"], json!([]));
}

/// 除外の帯は、収集を止めた所で終わる。止めた時間に入っても、記録が持つ終わりまでは出す。
// Scenario: 除外の行は収集を止めた所で終わる
#[tokio::test]
async fn the_excluded_band_ends_at_the_pause() {
    let noon = t("2026-06-10T03:00:00Z");
    let min = |n: i64| noon + Duration::minutes(n);
    // 3 つ目: 止めた時間をまたいで続いた除外は、再開した後も次の記録まで続く
    let end_of_day = t("2026-06-10T15:00:00Z");
    for (from, until, want) in [(-10, -5, min(0)), (-10, 20, min(20)), (30, 200, end_of_day)] {
        let b = Bench::new().await;
        let later = b.at(noon + h(24 * 2));
        let body = json!({"kind": "excluded", "at": min(from), "range_end": min(until), "excluded_count": 1});
        assert!(is_stored(
            &later.ingest(b.record("c02-window", min(from), body)).await
        ));
        b.at(noon).stop(&["pc_window"], None, noon + h(3)).await;
        let day = later.view("/day?date=2026-06-10").await;
        let gaps = day["gaps"].as_array().unwrap();
        assert_eq!(gaps.len(), 1, "{day}");
        assert_eq!(gaps[0]["start"], json!(min(from)));
        assert_eq!(gaps[0]["end"], json!(want));
        if want < end_of_day {
            let next = later.view("/day?date=2026-06-11").await;
            assert_eq!(next["gaps"], json!([]));
        }
    }
}

impl Bench {
    async fn view(&self, path: &str) -> Value {
        let uri = format!("{path}&user_id={}", self.user);
        let (code, body) = self.send(true, Method::GET, &uri, Value::Null).await;
        assert_eq!(code, StatusCode::OK, "{path}: {body}");
        body
    }
}

/// 書庫の最終日は、後から届いた停止で隠した記録の日を答えない。早い再開で戻れば、また答える。
#[tokio::test]
async fn the_last_day_of_an_archive_skips_hidden_records() {
    // 停止で見えなくした記録でも、本人が先に消していた記録でも同じ
    for erased in [false, true] {
        last_day_of_an_archive(erased).await;
    }
}

async fn last_day_of_an_archive(erased: bool) {
    let b = Bench::new().await;
    let source = "c03-chrome-history";
    let at = [noon() - h(48), noon() + h(1), noon() + h(24)];
    let mut requests = Vec::new();
    let mut outcomes = Vec::new();
    for (n, at) in at.into_iter().enumerate() {
        let item = b.record(source, at, json!({"url": n.to_string()}));
        requests.push(serde_json::from_value::<IngestRequest>(item.clone()).unwrap());
        outcomes.push(b.archive(source, at, json!({"url": n.to_string()})).await);
    }
    // 1 冊目は 6/8 まで、後で作られた 2 冊目は残りを運ぶ
    let made = [noon(), noon() + h(48)];
    let mut conn = b.app.pool.acquire().await.unwrap();
    for (made, part) in made.into_iter().zip([0..1, 1..3]) {
        let ledger: i64 = sqlx::query_scalar(
            "INSERT INTO core.archive_ledger (user_id, sha256, parser_version, created_at, outcome)
             VALUES ($1, $2, '1', $3, 'read') RETURNING id",
        )
        .bind(b.user)
        .bind(media_tests::sha_of(made.to_string().as_bytes()))
        .bind(made)
        .fetch_one(&mut *conn)
        .await
        .unwrap();
        let (requests, outcomes) = (&requests[part.clone()], &outcomes[part]);
        crate::archive::worker::record_ledger_sources(&mut conn, ledger, requests, outcomes)
            .await
            .unwrap();
    }
    drop(conn);
    if erased {
        b.erased_by_owner(source, noon(), noon() + h(24)).await;
    }
    let late = b.at(noon() + h(72));
    let last = || async {
        let status = late.view("/archives/status?x=1").await;
        let sources = status["sources"].as_array().unwrap();
        let row = sources.iter().find(|s| s["logical_source"] == source);
        let row = row.unwrap();
        (
            row["last_event_on"].clone(),
            row["last_archive_created_at"].clone(),
        )
    };
    assert_eq!(last().await, (json!("2027-06-11"), json!(made[1])));
    let pause = Uuid::new_v4();
    let mut start = late.phone_op(pause, "start", noon());
    start["kinds"] = json!(["pc_browser"]);
    start["end_at"] = json!(noon() + h(30));
    assert_eq!(late.op(false, start).await["accepted"], true);
    assert_eq!(last().await, (json!("2027-06-08"), json!(made[0])));
    let resume = late.phone_op(pause, "resume", noon() + h(12));
    assert_eq!(late.op(false, resume).await["accepted"], true);
    assert_eq!(last().await, (json!("2027-06-11"), json!(made[1])));
}

impl Bench {
    /// 本人が `from` から `to` まで（両端を含む）の記録を消していた事にする（滞在を消した時の、位置の行と同じ形）。
    async fn erased_by_owner(&self, source: &str, from: DateTime<Utc>, to: DateTime<Utc>) {
        sqlx::query(
            "WITH gone AS (
                 UPDATE core.event SET deleted_at = now(), deleted_by = 'user:cascade'
                  WHERE user_id = $1 AND logical_source = $2 AND event_time BETWEEN $3 AND $4
                 RETURNING id)
             INSERT INTO core.deletion_ledger (event_id, user_id, logical_source, action, cause_event_id, mark)
             SELECT id, $1, $2, 'erase', $5, 'user:cascade' FROM gone",
        )
        .bind(self.user)
        .bind(source)
        .bind(from)
        .bind(to)
        .bind(Uuid::new_v4())
        .execute(&self.app.pool)
        .await
        .unwrap();
    }

    /// 後から届く停止。返した番号で再開も届けられる。
    async fn late_stop(&self, kind: &str, from: DateTime<Utc>, to: DateTime<Utc>) -> Uuid {
        let pause = Uuid::new_v4();
        let mut op = self.phone_op(pause, "start", from);
        op["kinds"] = json!([kind]);
        op["end_at"] = json!(to);
        assert_eq!(self.op(false, op).await["accepted"], true);
        pause
    }

    async fn late_resume(&self, pause: Uuid, at: DateTime<Utc>) {
        let op = self.phone_op(pause, "resume", at);
        assert_eq!(self.op(false, op).await["accepted"], true);
    }
}

/// 本人が先に消していた記録も、止めた時間の中なら、稼働状況・途切れ・ブラウザの届いた時刻に数えない。
/// 止めた時間の外の分は、今までどおり数える。早い再開が届けばまた数えるが、記録は消えたまま。
#[tokio::test]
async fn records_erased_before_a_late_pause_are_not_counted() {
    let mut b = Bench::new().await;
    b.app = b.app.with_warmup(std::time::Duration::ZERO);
    let (first, last) = (noon(), noon() + h(30));
    for source in ["c01-location", "c02-browser-history"] {
        for at in [first, last] {
            let body =
                json!({"lat": 35.0, "lon": 139.0, "url": "https://example.com/", "title": "x"});
            let mut item = b.record(source, at, body);
            if source == "c02-browser-history" {
                item["external_id"] = json!(Uuid::new_v4());
            }
            let got = b.ingest(item).await;
            assert!(is_stored(&got), "{got}");
        }
        b.erased_by_owner(source, first, last).await;
    }
    let late = b.at(noon() + h(24 * 5));
    let read = || async {
        let days = late.view("/coverage?from=2027-06-10&to=2027-06-11").await;
        let place = |v: &Value| {
            let all = v.as_array().unwrap();
            let got = all.iter().find(|s| s["logical_source"] == "c01-location");
            got.unwrap().clone()
        };
        let days = place(&days)["days"].clone();
        let outages = place(&late.view("/outages?x=1").await["outages"]);
        let through: Option<DateTime<Utc>> = sqlx::query_scalar(&crate::day::browser_through_sql())
            .bind(late.user)
            .bind("c02-browser-history")
            .fetch_one(&late.app.pool)
            .await
            .unwrap();
        let arrived: Vec<DateTime<Utc>> = sqlx::query_scalar(
            "SELECT ingest_time FROM core.event WHERE user_id = $1 AND logical_source = 'c02-browser-history' ORDER BY event_time",
        )
        .bind(late.user)
        .fetch_all(&late.app.pool)
        .await
        .unwrap();
        (
            days[0]["event_count"].clone(),
            days[1]["event_count"].clone(),
            t(outages["last_alive_at"].as_str().unwrap()),
            arrived.iter().position(|a| Some(*a) == through),
        )
    };
    let before = (json!(1), json!(1), last, Some(1));
    assert_eq!(read().await, before);
    let mut pauses = Vec::new();
    for kind in ["location", "pc_browser"] {
        pauses.push(late.late_stop(kind, noon() + h(24), noon() + h(48)).await);
    }
    assert_eq!(read().await, (json!(1), json!(0), first, Some(0)));
    for pause in pauses {
        late.late_resume(pause, noon() + h(25)).await;
    }
    assert_eq!(read().await, before);
    for source in ["c01-location", "c02-browser-history"] {
        assert!(late.live(source).await.is_empty());
    }
}

/// 収集を始めた日は、後から届いた停止で見えなくした記録の日を答えない。早い再開で戻れば、また答える。
/// 停止と無関係に消した記録では動かない。
// Scenario: 収集を始めた日の記録を後から見えなくすると、次の記録の日から始まる
#[tokio::test]
async fn the_first_day_of_collection_skips_hidden_records() {
    // 始めた日は登録簿に 1 つなので、専用の database で見る
    let db = testdb::isolated().await;
    let mut b = Bench::with(App::for_test(db.pool().await, TOKEN)).await;
    b.app = b.app.with_warmup(std::time::Duration::ZERO);
    let late = b.at(noon() + h(24 * 9));
    for source in ["c01-location", "c02-browser-history"] {
        for day in [1, 3] {
            let body =
                json!({"lat": 35.0, "lon": 139.0, "url": "https://example.com/", "title": "x"});
            let mut item = b.record(source, noon() + h(24 * day), body);
            if source == "c02-browser-history" {
                item["external_id"] = json!(Uuid::new_v4());
            }
            assert!(is_stored(&late.ingest(item).await));
        }
    }
    let read = |source: &'static str| {
        let late = &late;
        async move {
            let body = late.view("/coverage?from=2027-06-10&to=2027-06-14").await;
            let all = body.as_array().unwrap();
            let row = all.iter().find(|s| s["logical_source"] == source).unwrap();
            let states: Vec<String> = row["days"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d["state"].as_str().unwrap().to_owned())
                .collect();
            (row["collection_started_on"].clone(), states)
        }
    };
    let place = "c01-location";
    let before = read(place).await;
    assert_eq!(before.0, "2027-06-11");
    // 停止と無関係に消しても動かない
    b.erased_by_owner(place, noon(), noon() + h(24)).await;
    assert_eq!(read(place).await.0, "2027-06-11");

    let pause = late
        .late_stop("location", noon() + h(12), noon() + h(36))
        .await;
    let (day, states) = read(place).await;
    assert_eq!(day, "2027-06-13");
    assert_eq!(
        states[0..3],
        ["before_start", "before_start", "before_start"]
    );
    late.late_resume(pause, noon() + h(13)).await;
    assert_eq!(read(place).await, before);

    // 始めた日に取得の信号があれば、その日のまま（信号は停止で消えない）
    let pause = late
        .late_stop("location", noon() + h(12), noon() + h(36))
        .await;
    // ただし、登録より前の信号は数えない
    testdb::put_heartbeat(
        &b.app.pool,
        b.user,
        place,
        "2027-06-11T12:00:00+09:00",
        true,
    )
    .await;
    for (registered, day) in [(noon() + h(24 * 2), "2027-06-13"), (noon(), "2027-06-11")] {
        sqlx::query("UPDATE core.source SET registered_at = $1")
            .bind(registered)
            .execute(&b.app.pool)
            .await
            .unwrap();
        assert_eq!(read(place).await.0, day);
    }
    late.late_resume(pause, noon() + h(13)).await;

    // 1 日の画面と途切れの判定も同じ日を使う
    let browser = "c02-browser-history";
    let through = || async { late.view("/day?date=2027-06-12").await["browser_through"].clone() };
    assert!(through().await.is_string());
    late.late_stop("pc_browser", noon() + h(12), noon() + h(36))
        .await;
    assert_eq!(read(browser).await.0, "2027-06-13");
    assert_eq!(through().await, Value::Null);
    late.late_stop("pc_browser", noon() + h(36), noon() + h(96))
        .await;
    assert_eq!(read(browser).await.0, Value::Null);
    let mut conn = b.app.pool.acquire().await.unwrap();
    let inputs = crate::outage_store::inputs(&mut conn, b.user, late.now)
        .await
        .unwrap();
    let input = inputs.iter().find(|i| i.logical_source == browser).unwrap();
    assert_eq!(input.collection_started_on, None);
}

impl Bench {
    /// 書庫の 1 項目。原文は、どの版で読んでも同じ。
    fn archive_item(&self, n: i64, version: &str) -> Value {
        let sha = media_tests::sha_of(self.user.as_bytes());
        let body = json!({"url": n.to_string(), "archive_sha256": sha, "parser_version": version});
        let mut item = self.record("c03-chrome-history", noon() + h(n), body);
        item["raw"] = json!(n.to_string());
        item
    }

    async fn read_archive_items(
        &self,
        ns: impl IntoIterator<Item = i64>,
        version: &str,
    ) -> Vec<(IngestRequest, StoreOutcome)> {
        let mut got = Vec::new();
        for n in ns {
            let req: IngestRequest = serde_json::from_value(self.archive_item(n, version)).unwrap();
            let outcome = crate::store_one(&self.app.pool, req.clone()).await.unwrap();
            got.push((req, outcome));
        }
        got
    }

    async fn db_clock(&self) -> DateTime<Utc> {
        sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(&self.app.pool)
            .await
            .unwrap()
    }

    /// 読み終えた書庫の台帳。`started` は読み始めの時刻（前からの行には無い）。
    async fn finish_archive(
        &self,
        version: &str,
        started: Option<DateTime<Utc>>,
        got: Vec<(IngestRequest, StoreOutcome)>,
    ) {
        let ledger: i64 = sqlx::query_scalar(
            "INSERT INTO core.archive_ledger (user_id, sha256, parser_version, outcome, started_at) VALUES ($1, $2, $3, 'read', $4) RETURNING id",
        )
        .bind(self.user)
        .bind(media_tests::sha_of(self.user.as_bytes()))
        .bind(version)
        .bind(started)
        .fetch_one(&self.app.pool)
        .await
        .unwrap();
        let (requests, outcomes): (Vec<_>, Vec<_>) = got.into_iter().unzip();
        let mut conn = self.app.pool.acquire().await.unwrap();
        crate::archive::worker::record_ledger_sources(&mut conn, ledger, &requests, &outcomes)
            .await
            .unwrap();
    }

    /// 直近に置いた書庫の（入った・既にあった・止めていた時間）の件数。
    async fn latest_archive(&self) -> (i64, i64, i64) {
        let body = self.view("/archives/status?x=1").await["latest_archive"].clone();
        let n = |k: &str| body[k].as_i64().unwrap();
        (n("inserted"), n("duplicate"), n("paused"))
    }
}

/// 直近に置いた書庫の件数は、後から見えなくした記録を「入った」でも「重複」でもなく「止めていた時間」に数える。
#[tokio::test]
async fn the_latest_archive_counts_hidden_records_as_paused() {
    // 読み始めの時刻がある行と、無い行（前からの行）
    for known in [true, false] {
        let b = Bench::new().await;
        let source = "c03-chrome-history";
        let late = b.at(noon() + h(72));
        let start = || async {
            if known {
                Some(b.db_clock().await)
            } else {
                None
            }
        };
        // どちらかの形で答えが違う所は、(ある, 無い) で書く
        let either = |with, without| if known { with } else { without };
        // 前の読みが途中で落ちて、1 件だけ先に入っていた
        b.ingest(b.archive_item(1, "1")).await;
        let started = start().await;
        let got = b.read_archive_items(0..5, "1").await;
        b.finish_archive("1", started, got).await;
        assert_eq!(late.latest_archive().await, (4, 1, 0));
        // 別の書庫の記録は数えない
        let other = json!({"url": "other", "archive_sha256": "x", "parser_version": "1"});
        b.ingest(b.record(source, noon() + h(2), other)).await;
        if known {
            // 台帳を書く前に消えていた分（本人が消していた滞在に入った）も、入った件数から移す
            b.erased_by_owner(source, noon() + h(3), noon() + h(3))
                .await;
            sqlx::query("UPDATE core.event SET deleted_at = ingest_time WHERE user_id = $1 AND event_time = $2")
                .bind(b.user)
                .bind(noon() + h(3))
                .execute(&b.app.pool)
                .await
                .unwrap();
            assert_eq!(late.latest_archive().await, (4, 1, 0));
        }
        let pause = late
            .late_stop("pc_browser", noon() + h(1), noon() + h(4))
            .await;
        // 読み始めの時刻が無いと、先に入っていた 1 件を見分けられず、「入った」から先に引く
        assert_eq!(late.latest_archive().await, either((2, 0, 3), (1, 1, 3)));
        late.late_resume(pause, noon() + h(2)).await;
        let resumed = either((4, 0, 1), (3, 1, 1));
        assert_eq!(late.latest_archive().await, resumed);
        // 全部が見えなくなれば、「重複」からも引く
        let all = late
            .late_stop("pc_browser", noon() - h(1), noon() + h(5))
            .await;
        assert_eq!(late.latest_archive().await, (0, 0, 5));
        late.late_resume(all, noon() - Duration::minutes(30)).await;
        assert_eq!(late.latest_archive().await, resumed);
        // ほかの利用者が同じ書庫を置いていても、その記録は数えない
        sqlx::query(
            "INSERT INTO core.event (id, user_id, logical_source, origin, event_time, tz_offset_min, tz_id, schema_version,
                                     content_hash, raw, payload, deleted_at, deleted_by)
             SELECT gen_random_uuid(), $2, logical_source, origin, event_time, tz_offset_min, tz_id, schema_version,
                    content_hash, raw, payload, now(), 'user:pause' FROM core.event WHERE user_id = $1",
        )
        .bind(b.user)
        .bind(Uuid::new_v4())
        .execute(&b.app.pool)
        .await
        .unwrap();
        assert_eq!(late.latest_archive().await, resumed);
        // 新しい版が読まなくなった項目
        b.ingest(b.archive_item(9, "1")).await;

        // 新しい版で読み直した時: 前の版で入った分は「重複」、新しく入った分は「入った」
        let started = start().await;
        let got = b.read_archive_items(0..7, "2").await;
        b.finish_archive("2", started, got).await;
        // 本人が消していた 1 件は、どちらにも数えない
        assert_eq!(late.latest_archive().await, either((2, 3, 1), (2, 4, 1)));
        late.late_stop("pc_browser", noon() + h(3), noon() + h(6))
            .await;
        assert_eq!(late.latest_archive().await, either((1, 2, 3), (1, 2, 4)));
        // 読まなかった項目まで見えなくなっても、件数は 0 より小さくならない
        late.late_stop("pc_browser", noon(), noon() + h(10)).await;
        assert_eq!(late.latest_archive().await, either((0, 0, 6), (0, 0, 7)));
    }
}

/// 読みが途中で落ち、読み直す前に停止が届いた時、その分は読み直しで「止めていた時間」に数えてある。もう一度は数えない。
#[tokio::test]
async fn records_hidden_before_a_reread_are_counted_once() {
    // 読み始めの時刻が無い行（前からの行）でも、台帳の件数より悪くしない
    for known in [true, false] {
        let b = Bench::new().await;
        let late = b.at(noon() + h(72));
        b.read_archive_items(0..5, "1").await;
        late.late_stop("pc_browser", noon(), noon() + h(3)).await;
        b.erased_by_owner("c03-chrome-history", noon() + h(4), noon() + h(4))
            .await;
        let started = if known {
            Some(b.db_clock().await)
        } else {
            None
        };
        let got = b.read_archive_items(0..10, "1").await;
        b.finish_archive("1", started, got).await;
        assert_eq!(late.latest_archive().await, (5, 1, 3), "{known}");
        // 本人が消していた 4 時の分は、初めから数えていないので移さない
        late.late_stop("pc_browser", noon() + h(4), noon() + h(6))
            .await;
        assert_eq!(late.latest_archive().await, (4, 1, 4), "{known}");
    }
}

/// 新しい版で読み直している途中に停止が届いた時、もう数えた分だけを「止めていた時間」へ移す。
#[tokio::test]
async fn a_pause_in_the_middle_of_a_reread_moves_what_was_counted() {
    for known in [true, false] {
        let b = Bench::new().await;
        let late = b.at(noon() + h(72));
        let got = b.read_archive_items([0, 1, 2, 3, 5], "1").await;
        b.finish_archive("1", None, got).await;
        let started = if known {
            Some(b.db_clock().await)
        } else {
            None
        };
        let mut got = b.read_archive_items([0, 1, 2, 4], "2").await;
        let pause = late
            .late_stop("pc_browser", noon() - h(1), noon() + h(5))
            .await;
        got.extend(b.read_archive_items([3, 5, 6, 7], "2").await);
        b.finish_archive("2", started, got).await;
        // 読み始めの時刻が無い行は、台帳の件数のまま
        let counted = (3, 4, 1);
        let want = if known { (2, 1, 5) } else { counted };
        assert_eq!(late.latest_archive().await, want);
        late.late_resume(pause, noon() - Duration::minutes(30))
            .await;
        assert_eq!(late.latest_archive().await, counted);
    }
}

/// 答えに数えない分の判定は、本人が先に消していた記録を、停止の規則（`core.pause_hits`）を全部の停止に当てた時と同じに分ける。
/// 見えている記録には当たらない。
#[tokio::test]
async fn erased_records_are_judged_by_the_pause_rule() {
    let b = Bench::new().await;
    let min = |n: i64| noon() + Duration::minutes(n);
    // PC のウィンドウは 1 回だけ止める（ほかの種類の停止と取り違えない事も見る）
    b.stop(
        &["location", "app_usage", "pc_window"],
        Some(min(60)),
        min(120),
    )
    .await;
    b.stop(&["location", "app_usage"], Some(min(180)), min(240))
        .await;
    sqlx::query(
        "INSERT INTO core.event (id, user_id, logical_source, origin, event_time, tz_offset_min, tz_id, schema_version,
                                 content_hash, raw, payload, deleted_at, deleted_by)
         SELECT gen_random_uuid(), $1, s.name, 'collected', $2 + n * interval '15 minutes', 540, 'Asia/Tokyo', 1,
                gen_random_uuid()::text, 'x',
                CASE s.name WHEN 'c01-app-usage-rollup' THEN jsonb_build_object('begin', $2 + (n - 3) * interval '15 minutes')
                            WHEN 'c03-timeline-visit' THEN jsonb_build_object('end_time', $2 + (n + 3) * interval '15 minutes')
                            WHEN 'c02-window' THEN jsonb_build_object('range_end', $2 + (n + 3) * interval '15 minutes')
                            ELSE '{}' END,
                CASE WHEN erased THEN now() END, CASE WHEN erased THEN 'user:cascade' END
           FROM generate_series(0, 20) n, (VALUES (true), (false)) v(erased),
                (VALUES ('c01-location'), ('c01-app-usage-rollup'), ('c03-timeline-visit'), ('c02-window')) s(name)",
    )
    .bind(b.user)
    .bind(noon())
    .execute(&b.app.pool)
    .await
    .unwrap();
    let rows: Vec<(String, i64, i64, i64)> = sqlx::query_as(&format!(
        "SELECT logical_source, count(*) FILTER (WHERE got), count(*) FILTER (WHERE got <> (rule AND erased)),
                count(*) FILTER (WHERE erased)
           FROM (SELECT e.logical_source, {} AS got, e.deleted_at IS NOT NULL AS erased,
                        EXISTS (SELECT 1 FROM core.coverage_span s
                                 WHERE s.user_id = e.user_id AND s.logical_source = e.logical_source AND s.note = 'pause'
                                   AND core.pause_hits(e.logical_source, e.event_time, e.end_time, e.payload,
                                                       s.started_at, s.ended_at)) AS rule
                   FROM core.event e WHERE e.user_id = $1) r
          GROUP BY 1 ORDER BY 1",
        crate::pause::taken_out_sql("e")
    ))
    .bind(b.user)
    .fetch_all(&b.app.pool)
    .await
    .unwrap();
    assert_eq!(rows.len(), 4);
    for (source, hit, wrong, erased) in rows {
        assert!(0 < hit && hit < erased, "{source}: {hit}");
        assert_eq!(wrong, 0, "{source}");
    }
}

/// 今より先の時刻を持つ記録は、届いた時刻が途切れの「最後の記録」になる。止めた時間の中なら、消した印が誰の物でもこれに数えない。
#[tokio::test]
async fn a_future_record_inside_a_pause_is_not_the_last_record() {
    let db = testdb::isolated().await;
    let mut b = Bench::with(App::for_test(db.pool().await, TOKEN)).await;
    testdb::set_started_on(&b.app.pool, "c01-location", "2026-06-01").await;
    b.app = b.app.with_warmup(std::time::Duration::ZERO);
    // 届いた時刻（本物の今）より前の時計で見る
    let now = t("2026-06-10T03:00:00Z");
    let late = b.at(now);
    testdb::put_event(
        &b.app.pool,
        b.user,
        "c01-location",
        "2026-06-01T12:00:00+09:00",
    )
    .await;
    let last = || async {
        let body = late.view("/outages?x=1").await;
        let all = body["outages"].as_array().unwrap();
        let row = all.iter().find(|o| o["logical_source"] == "c01-location");
        row.map(|o| o["last_alive_at"].clone())
    };
    let before = Some(json!("2026-06-01T03:00:00Z"));
    assert_eq!(last().await, before);
    testdb::put_event(
        &b.app.pool,
        b.user,
        "c01-location",
        "2026-06-12T12:00:00+09:00",
    )
    .await;
    assert_ne!(last().await, before);
    testdb::put_span(
        &b.app.pool,
        b.user,
        "c01-location",
        "stopped",
        "2026-06-12T00:00:00+09:00",
        Some("2026-06-13T00:00:00+09:00"),
    )
    .await;
    sqlx::query("UPDATE core.coverage_span SET note = 'pause' WHERE user_id = $1")
        .bind(b.user)
        .execute(&b.app.pool)
        .await
        .unwrap();
    for by in ["user:pause", "user:cascade"] {
        sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = $2 WHERE user_id = $1 AND event_time > $3")
            .bind(b.user)
            .bind(by)
            .bind(now)
            .execute(&b.app.pool)
            .await
            .unwrap();
        assert_eq!(last().await, before, "{by}");
    }
}

/// 停止で隠した印のある記録は、写しの停止が見つからなくても数えない。本人が消しただけの記録は、停止が無ければ数える。
#[tokio::test]
async fn the_mark_of_a_pause_is_enough() {
    let b = Bench::new().await;
    for (at, by) in [
        ("2027-06-10T12:00:00+09:00", "user:pause"),
        ("2027-06-10T13:00:00+09:00", "user:cascade"),
    ] {
        testdb::put_event(&b.app.pool, b.user, "c01-location", at).await;
        sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = $2 WHERE user_id = $1 AND deleted_at IS NULL")
            .bind(b.user)
            .bind(by)
            .execute(&b.app.pool)
            .await
            .unwrap();
    }
    let short = crate::pause::taken_out_sql_for(&b.app.pool, Some(b.user), "e")
        .await
        .unwrap();
    for sql in [crate::pause::taken_out_sql("e"), short] {
        let out: Vec<bool> = sqlx::query_scalar(&format!(
            "SELECT {sql} FROM core.event e WHERE e.user_id = $1 ORDER BY e.event_time"
        ))
        .bind(b.user)
        .fetch_all(&b.app.pool)
        .await
        .unwrap();
        assert_eq!(out, [true, false], "{sql}");
    }
}

/// 収集を始めた日は、自分の記録と生存信号だけで見直す。記録の日を始まりにしないソース（写真・アプリ利用の集計）は動かさない。
#[tokio::test]
async fn the_first_day_is_judged_by_own_records_and_only_where_records_decide() {
    let db = testdb::isolated().await;
    let pool = db.pool().await;
    let (me, other) = (Uuid::new_v4(), Uuid::new_v4());
    sqlx::query("UPDATE core.source SET registered_at = '2027-06-01T00:00:00+09:00'")
        .execute(&pool)
        .await
        .unwrap();
    let sources = ["c01-location", "c01-photo", "c01-app-usage-rollup"];
    for source in sources {
        testdb::put_event(&pool, me, source, "2027-06-11T12:00:00+09:00").await;
        sqlx::query("UPDATE core.event SET deleted_at = now(), deleted_by = 'user:pause' WHERE deleted_at IS NULL")
            .execute(&pool)
            .await
            .unwrap();
    }
    for source in sources {
        testdb::put_event(&pool, me, source, "2027-06-14T12:00:00+09:00").await;
        testdb::set_started_on(&pool, source, "2027-06-11").await;
    }
    let first = |source: &'static str, user: Option<Uuid>| {
        let pool = &pool;
        async move {
            let sql = format!(
                "SELECT {}::text FROM core.source s WHERE s.logical_source = $2",
                crate::coverage::started_on_sql("s", "$1")
            );
            let day: Option<String> = sqlx::query_scalar(&sql)
                .bind(user)
                .bind(source)
                .fetch_one(pool)
                .await
                .unwrap();
            day.unwrap()
        }
    };
    let place = "c01-location";
    assert_eq!(first(place, Some(me)).await, "2027-06-14");
    testdb::put_event(&pool, other, place, "2027-06-13T12:00:00+09:00").await;
    assert_eq!(first(place, Some(me)).await, "2027-06-14");
    assert_eq!(first(place, None).await, "2027-06-13");
    testdb::put_heartbeat(&pool, other, place, "2027-06-12T12:00:00+09:00", true).await;
    assert_eq!(first(place, Some(me)).await, "2027-06-14");
    assert_eq!(first(place, None).await, "2027-06-12");
    for source in ["c01-photo", "c01-app-usage-rollup"] {
        assert_eq!(first(source, Some(me)).await, "2027-06-11", "{source}");
    }
}
