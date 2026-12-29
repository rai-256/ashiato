// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 週・月・年のアプリ利用の合計と、収集を止めた時間（issue #612）。衛星の読み出しを router を通して確かめる。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use tower::ServiceExt as _;
use uuid::Uuid;

use crate::router;
use crate::satellite_authn_tests::body_string;
use crate::st45_read_tests::{ids, json_of, uri, Sat, World, TOKEN};

const ROLLUP: &str = "c01-app-usage-rollup";

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

/// 止める時間 [13:00, 16:00)（日本時間）。
fn stop() -> (DateTime<Utc>, DateTime<Utc>) {
    (t("2027-06-10T04:00:00Z"), t("2027-06-10T07:00:00Z"))
}

fn h(hours: i64) -> Duration {
    Duration::hours(hours)
}

struct Bench {
    w: World,
    sat: Sat,
}

impl Bench {
    /// 「今」は 2027-06-12。衛星は `app-usage` の読む承認を持つ。
    async fn new() -> Self {
        let mut w = World::new().await;
        w.app = w.app.clone().at(t("2027-06-12T00:00:00Z"));
        let sat = w.satellite().await;
        w.approve(&sat, "app-usage").await;
        Self { w, sat }
    }

    async fn post(&self, uri: &str, item: Value) -> Value {
        let req = Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!([item]).to_string()))
            .unwrap();
        let res = router(self.w.app.clone()).oneshot(req).await.unwrap();
        let body = body_string(res).await;
        let got = json_of(&body)[0].clone();
        assert_eq!(got["accepted"], true, "{body}");
        got
    }

    /// 携帯で `at` に押した操作が、「今」届く。
    async fn op(&self, pause: Uuid, action: &str, at: DateTime<Utc>, more: Value) {
        let mut op = json!({"id": Uuid::new_v4(), "user_id": Uuid::nil(), "pause_id": pause,
                            "action": action, "at": at, "sent_at": t("2027-06-12T00:00:00Z"), "device_id": "phone-01"});
        op.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        self.post("/pauses", op).await;
    }

    async fn pause(&self, kind: &str, (s, e): (DateTime<Utc>, DateTime<Utc>)) -> Uuid {
        let pause = Uuid::new_v4();
        self.op(pause, "start", s, json!({"kinds": [kind], "end_at": e}))
            .await;
        pause
    }

    /// 携帯が送る形の集計 1 件。最後に使った時刻は、止めた時間の外（箱の始まりの前）に置く。
    async fn total(&self, granularity: &str, begin: Value, end: DateTime<Utc>) -> String {
        let id = Uuid::new_v4();
        let old = t("1970-01-01T00:00:00Z");
        let payload = json!({"granularity": granularity, "package": id.to_string(), "begin": begin, "end": end,
                             "last_used": old, "last_visible": old, "last_foreground_service_used": old,
                             "total_foreground_ms": 1000});
        let got = self
            .post(
                "/ingest",
                json!({"id": id, "user_id": Uuid::nil(), "logical_source": ROLLUP, "external_id": null,
                       "device_id": "phone-01", "origin": "collected", "event_time": end, "tz_offset_min": 540,
                       "tz_id": "Asia/Tokyo", "schema_version": 1, "raw": payload.to_string(), "payload": payload}),
            )
            .await;
        assert_eq!(self.live(&id.to_string()).await, 1, "入っていない: {got}");
        id.to_string()
    }

    /// 本人の側で見える行の数（本文つき）。
    async fn live(&self, id: &str) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM core.event_live WHERE id::text = $1 AND raw <> ''")
            .bind(id)
            .fetch_one(&self.w.db.owner)
            .await
            .unwrap()
    }

    /// 衛星が 2027 年の `app-usage` を読む。
    async fn read(&self) -> (Vec<String>, Value) {
        let (status, body) = self
            .w
            .get(
                Some(&self.sat.bearer),
                &uri("app-usage", "2027-01-01T00:00:00Z", "2028-01-01T00:00:00Z"),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let body = json_of(&body);
        (ids(&body), body)
    }
}

// Scenario: 止めた時間と重なる週・月・年の合計は衛星に渡さず、本人の記録には残る
#[tokio::test]
async fn totals_over_a_pause_stay_out_of_the_satellite_and_stay_on_record() {
    let b = Bench::new().await;
    let (s, e) = stop();
    b.pause("app_usage", (s, e)).await;
    let mut held = Vec::new();
    for (granularity, days) in [("weekly", 3), ("monthly", 9), ("yearly", 160)] {
        held.push(
            b.total(granularity, json!(s - h(24 * days)), e + h(days))
                .await,
        );
    }
    let before = b
        .total("weekly", json!(s - h(24 * 10)), s - h(24 * 3))
        .await;
    let daily = b.total("daily", json!(e + h(8)), e + h(32)).await;

    let (got, body) = b.read().await;

    assert_eq!(got, [before, daily], "{body}");
    // 渡さなかった事も数も、応答に出ない
    assert_eq!(body["next_cursor"], Value::Null);
    assert_eq!(body.as_object().unwrap().len(), 2, "{body}");
    for id in &held {
        assert_eq!(b.live(id).await, 1);
    }
}

// Scenario: 停止が後から届けば次の読み出しから渡さず、早い再開が届けば渡す
#[tokio::test]
async fn a_late_pause_withholds_the_total_and_an_early_resume_returns_it() {
    let b = Bench::new().await;
    let (s, e) = stop();
    let total = b.total("weekly", json!(s + h(1)), s + h(2)).await;
    assert_eq!(b.read().await.0, std::slice::from_ref(&total));

    let pause = b.pause("app_usage", (s, e)).await;
    assert!(b.read().await.0.is_empty());
    assert_eq!(b.live(&total).await, 1);

    // 合計の始まりより前に再開していた事が、後から届く
    b.op(pause, "resume", s + Duration::minutes(30), json!({}))
        .await;
    assert_eq!(b.read().await.0, [total]);
}

/// 後から届いた停止で隠した記録は、次の読み出しから衛星に渡らない。早い再開が届けばまた渡る。
#[tokio::test]
async fn hidden_records_leave_the_satellite() {
    let b = Bench::new().await;
    let (s, e) = stop();
    let mut sent = Vec::new();
    for at in [s - h(1), s + h(1), s + h(2)] {
        let id = Uuid::new_v4();
        let payload = json!({"event_type": 1, "package": "p", "app_label": "a"});
        let item = json!({"id": id, "user_id": Uuid::nil(), "logical_source": "c01-app-usage", "external_id": null,
                          "device_id": "phone-01", "origin": "collected", "event_time": at, "tz_offset_min": 540,
                          "tz_id": "Asia/Tokyo", "schema_version": 1, "raw": payload.to_string(), "payload": payload});
        b.post("/ingest", item).await;
        sent.push(id.to_string());
    }
    assert_eq!(b.read().await.0, sent);

    let pause = b.pause("app_usage", (s, e)).await;
    let (got, body) = b.read().await;
    assert_eq!(got, [sent[0].clone()], "{body}");
    // 隠した事も数も、応答に出ない
    assert_eq!(body.as_object().unwrap().len(), 2, "{body}");

    b.op(pause, "resume", s + h(2), json!({})).await;
    assert_eq!(b.read().await.0, [sent[0].clone(), sent[2].clone()]);
}

/// 衛星に渡す滞在も、短く止めた時間をまたがない。
#[tokio::test]
async fn stays_given_to_the_satellite_never_span_a_pause() {
    let b = Bench::new().await;
    b.w.approve(&b.sat, "stay").await;
    let at = |n: i64| stop().0 + Duration::minutes(n);
    for n in 0..60 {
        let payload = json!({"lat": 35.0, "lon": 139.0});
        let item = json!({"id": Uuid::new_v4(), "user_id": Uuid::nil(), "logical_source": "c01-location", "external_id": null,
                          "device_id": "phone-01", "origin": "collected", "event_time": at(n), "tz_offset_min": 540,
                          "tz_id": "Asia/Tokyo", "schema_version": 1, "raw": payload.to_string(), "payload": payload});
        b.post("/ingest", item).await;
    }
    let read = || async {
        let path = uri("stay", "2027-01-01T00:00:00Z", "2028-01-01T00:00:00Z");
        let (status, body) = b.w.get(Some(&b.sat.bearer), &path).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let rows = json_of(&body)["records"].as_array().unwrap().clone();
        rows.iter()
            .map(|r| {
                (
                    t(r["event_time"].as_str().unwrap()),
                    t(r["payload"]["end"].as_str().unwrap()),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(read().await, [(at(0), at(59))]);
    b.pause("location", (at(20), at(28))).await;
    assert_eq!(read().await, [(at(0), at(19)), (at(28), at(59))]);
}

/// まだ終わっていない停止と、延ばした分も、重なれば渡さない。先の予定だけなら渡す。
#[tokio::test]
async fn open_and_extended_pauses_count_too() {
    let b = Bench::new().await;
    let now = t("2027-06-12T00:00:00Z");
    let pause = b.pause("app_usage", (now - h(2), now - h(1))).await;
    b.pause("app_usage", (now, now + h(24))).await;
    let total = b.total("weekly", json!(now - h(1)), now).await;
    assert_eq!(b.read().await.0, [total]);

    b.op(pause, "extend", now - h(2), json!({"end_at": now + h(1)}))
        .await;
    assert!(b.read().await.0.is_empty());
}

/// 止めた時間は始まりを含み終わりを含まない。端で触れるだけの合計は渡し、1 ミリ秒でも重なれば渡さない。
#[tokio::test]
async fn totals_that_only_touch_the_pause_are_returned() {
    let b = Bench::new().await;
    let (s, e) = stop();
    b.pause("app_usage", (s, e)).await;
    let ms = Duration::milliseconds(1);
    let until_start = b.total("weekly", json!(s - h(24)), s).await;
    b.total("weekly", json!(s - h(24)), s + ms).await;
    let from_end = b.total("weekly", json!(e), e + h(24)).await;
    b.total("weekly", json!(e - ms), e + h(24) + ms).await;

    assert_eq!(b.read().await.0, [until_start, from_end]);
}

/// ほかの種類だけを止めた時は渡す。
#[tokio::test]
async fn pausing_other_kinds_does_not_withhold_totals() {
    let b = Bench::new().await;
    let (s, e) = stop();
    for kind in ["location", "media", "pc_window", "pc_browser"] {
        b.pause(kind, (s, e)).await;
    }
    let total = b.total("yearly", json!(s - h(24)), e + h(24)).await;

    assert_eq!(b.read().await.0, [total]);
}

/// 始まりを読めない（終わりより後の値を含む）合計は、どこまで重なるか分からないので、終わりより前に止めた時間があれば渡さない。
#[tokio::test]
async fn a_total_without_a_readable_begin_is_withheld_after_a_pause() {
    let b = Bench::new().await;
    let (s, e) = stop();
    b.pause("app_usage", (s, e)).await;
    let before = b.total("monthly", json!("?"), s - h(1)).await;
    b.total("monthly", json!("?"), e + h(1)).await;
    b.total("monthly", Value::Null, e + h(2)).await;
    b.total("monthly", json!("infinity"), e + h(2)).await;
    b.total("monthly", json!(e + h(3)), e + h(2)).await;
    b.w.events(ROLLUP, "2027-06-10T08:00:00Z", 1).await; // 粒度も始まりも無い

    assert_eq!(b.read().await.0, [before]);
}

/// 渡さない合計はページで区切る前に除く（続きの有無から、渡さない物がある事が分からない）。
#[tokio::test]
async fn withheld_totals_do_not_open_another_page() {
    let b = Bench::new().await;
    let (s, e) = stop();
    b.pause("app_usage", (s, e)).await;
    b.w.events(ROLLUP, "2027-06-01T00:00:00Z", 1000).await;
    b.total("yearly", json!(s - h(24)), e + h(24)).await;

    let (got, body) = b.read().await;
    assert_eq!(got.len(), 1000);
    assert_eq!(body["next_cursor"], Value::Null);
}

/// 気持ちの記録が写し取った滞在の幅は、位置を止めた時間にかかれば衛星に渡さない。中身と、どの滞在かは渡す。早い再開が届けば幅も渡す。
#[tokio::test]
async fn feelings_do_not_tell_the_stay_span_over_a_pause() {
    use crate::feelings_ingest_tests::{item, nonce_for, valence};
    let b = Bench::new().await;
    b.w.approve(&b.sat, "subjective").await;
    let at = |n: i64| stop().0 + Duration::minutes(n);
    for n in 0..60 {
        let payload = json!({"lat": 35.0, "lon": 139.0});
        let point = json!({"id": Uuid::new_v4(), "user_id": Uuid::nil(), "logical_source": "c01-location", "external_id": null,
                           "device_id": "phone-01", "origin": "collected", "event_time": at(n), "tz_offset_min": 540,
                           "tz_id": "Asia/Tokyo", "schema_version": 1, "raw": payload.to_string(), "payload": payload});
        b.post("/ingest", point).await;
    }
    let stay: Uuid = sqlx::query_scalar(
        "SELECT id FROM core.event WHERE logical_source = 's01-stay' AND deleted_at IS NULL",
    )
    .fetch_one(&b.w.db.owner)
    .await
    .unwrap();
    let id = Uuid::new_v4();
    let span = json!({"kind": "stay", "stay": stay, "start": at(0), "end": at(59)});
    let raw = json!({"feeling": id, "nonce": nonce_for(id), "target": span,
                     "written_at": "2027-06-11T09:00:00+09:00", "written_tz": "Asia/Tokyo",
                     "scales": valence(1), "note": "n"})
    .to_string();
    b.post(
        "/ingest",
        item(id, Uuid::nil(), &at(0).to_rfc3339(), &raw, json!({})),
    )
    .await;
    let read = || async {
        let path = uri("subjective", "2027-01-01T00:00:00Z", "2028-01-01T00:00:00Z");
        let (status, body) = b.w.get(Some(&b.sat.bearer), &path).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let row = json_of(&body)["records"][0].clone();
        assert_eq!(t(row["event_time"].as_str().unwrap()), at(0));
        let payload = row["payload"].clone();
        assert_eq!(payload["note"], "n");
        payload["target"].clone()
    };
    let bare = json!({"kind": "stay", "stay": stay});
    b.pause("media", (at(20), at(28))).await;
    assert_eq!(read().await, span);
    let pause = b.pause("location", (at(20), at(28))).await;
    assert_eq!(read().await, bare);
    b.op(pause, "resume", at(20), json!({})).await;
    assert_eq!(read().await, span);
    // 端: 滞在の最後の時刻から止めれば、かかる。最初の時刻に再開したのなら、かからない
    b.pause("location", (at(-9), at(0))).await;
    assert_eq!(read().await, span);
    b.pause("location", (at(59), at(70))).await;
    assert_eq!(read().await, bare);
}

/// 滞在に書いた気持ちの時刻は滞在の始まりの写しなので、始まりが位置を止めた時間の中なら、日の始まりに丸めて渡す。
/// 期間を狭めて読んでも、続きのページでも、元の時刻は分からない。
#[tokio::test]
async fn feelings_do_not_tell_when_a_paused_stay_began() {
    let b = Bench::new().await;
    b.w.approve(&b.sat, "subjective").await;
    let (s, e) = stop();
    // 1 ページに収まらない数を、止めた時間の中と、再開した時刻ちょうどに置く
    sqlx::query(
        "INSERT INTO core.event
           (id, user_id, logical_source, origin, event_time, tz_offset_min, tz_id, end_time, end_tz_offset_min, end_tz_id,
            schema_version, content_hash, raw, payload)
         SELECT gen_random_uuid(), $1, 's01-feeling', 'authored', x.at, 540, 'Asia/Tokyo', x.at, 540, 'Asia/Tokyo', 1, gen_random_uuid()::text, '{}',
                jsonb_build_object('note', x.note, 'target', CASE x.kind WHEN 'day' THEN jsonb_build_object('kind', x.kind)
                    ELSE jsonb_build_object('kind', x.kind, 'start', x.at, 'end', x.at) END)
           FROM (SELECT $2 + n * interval '1 second' AS at, 'in' AS note, 'stay' AS kind FROM generate_series(0, 1000) n
                 UNION ALL VALUES ($3, 'out', 'stay'), ($2 + interval '1 hour', 'other', 'day')) x",
    )
    .bind(Uuid::nil())
    .bind(s)
    .bind(e)
    .execute(&b.w.db.owner)
    .await
    .unwrap();
    let read = |from: DateTime<Utc>, to: DateTime<Utc>, cursor: Option<String>| {
        let z = |x: DateTime<Utc>| x.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let more = cursor.map_or(String::new(), |c| format!("&cursor={c}"));
        let path = format!("{}{more}", uri("subjective", &z(from), &z(to)));
        let b = &b;
        async move {
            let (status, body) = b.w.get(Some(&b.sat.bearer), &path).await;
            assert_eq!(status, StatusCode::OK, "{body}");
            let body = json_of(&body);
            let rows: Vec<(String, DateTime<Utc>, String)> = body["records"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    // 終わりの時刻も、止めた時間の中の物は渡さない
                    let at = t(r["event_time"].as_str().unwrap());
                    if at == t("2027-06-09T15:00:00Z") {
                        assert_eq!(r["end_time"], json!(null));
                    } else {
                        assert!(r["end_time"].is_string());
                    }
                    (
                        r["payload"]["note"].as_str().unwrap().to_owned(),
                        at,
                        r["id"].as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            (rows, body["next_cursor"].as_str().map(str::to_owned))
        }
    };
    let day = t("2027-06-09T15:00:00Z");
    assert_eq!(read(s, e + h(1), None).await.0.len(), 1000);
    b.pause("location", (s, e)).await;

    let (first, cursor) = read(day, day + h(24), None).await;
    let (rest, end) = read(day, day + h(24), cursor).await;
    assert_eq!((first.len(), rest.len(), end), (1000, 3, None));
    let all: Vec<_> = first.into_iter().chain(rest).collect();
    let ids: std::collections::BTreeSet<_> = all.iter().map(|r| &r.2).collect();
    assert_eq!(ids.len(), 1003);
    for (note, at, _) in &all {
        let want = match note.as_str() {
            "in" => day,
            "out" => e,
            _ => s + h(1),
        };
        assert_eq!(*at, want, "{note}");
    }
    // 期間は丸めた時刻で当たる
    let names = |rows: Vec<(String, DateTime<Utc>, String)>| {
        rows.into_iter().map(|r| r.0).collect::<Vec<_>>()
    };
    assert_eq!(names(read(s, e + h(1), None).await.0), ["other", "out"]);
    assert_eq!(read(day, day + h(1), None).await.0.len(), 1000);
    assert!(read(day - h(24), day, None).await.0.is_empty());
}
