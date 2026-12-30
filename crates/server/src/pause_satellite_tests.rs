// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 週・月・年のアプリ利用の合計と、収集を止めた時間（issue #612）。衛星の読み出しを router を通して確かめる。
#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use chrono::{DateTime, Duration, Utc};
use serde_json::{json, Value};
use tower::ServiceExt as _;
use utoipa::OpenApi as _;
use uuid::Uuid;

use crate::ch38_stay_places_tests::{bulk_stays, register};
use crate::purge_tests::{purge_now, scene_erase, scene_stay};
use crate::satellite_api::SatelliteApiDoc;
use crate::satellite_authn_tests::body_string;
use crate::satellite_routes_tests::{operations_of, request};
use crate::st45_read_tests::{ids, json_of, uri, Sat, World, TOKEN};
use crate::{router, IngestRequest, StoreOutcome};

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

/// 止めた時間の位置を滞在と一緒に本文ごと消しても、止めた間に撮った写真は衛星に渡す。
// Scenario: 日をまたぐ停止で前後の場所が違っても、間の分が消える
#[tokio::test]
async fn photos_in_a_purged_pause_still_reach_the_satellite() {
    let b = Bench::new().await;
    let at = |n: i64| stop().0 + Duration::minutes(n);
    let item = |source: &str, at: DateTime<Utc>, payload: Value| {
        json!({"id": Uuid::new_v4(), "user_id": Uuid::nil(), "logical_source": source, "external_id": null,
               "device_id": "phone-01", "origin": "collected", "event_time": at, "tz_offset_min": 540,
               "tz_id": "Asia/Tokyo", "schema_version": 1, "raw": payload.to_string(), "payload": payload})
    };
    for n in 0..60 {
        b.post(
            "/ingest",
            item("c01-location", at(n), json!({"lat": 35.0, "lon": 139.0})),
        )
        .await;
    }
    let mut photo = item("c01-photo", at(24), json!({"file_name": "a.jpg"}));
    photo["external_id"] = json!("a".repeat(64));
    photo["payload"]["sha256"] = photo["external_id"].clone();
    photo["raw"] = json!(photo["payload"].to_string());
    b.post("/ingest", photo.clone()).await;
    let kind: String = sqlx::query_scalar(
        "SELECT k.name FROM core.source s JOIN core.data_kind k ON k.id = s.kind_id WHERE s.logical_source = 'c01-photo'",
    )
    .fetch_one(&b.w.db.owner)
    .await
    .unwrap();
    b.w.approve(&b.sat, &kind).await;
    let read = || async {
        let path = uri(&kind, "2027-01-01T00:00:00Z", "2028-01-01T00:00:00Z");
        b.call(&Method::GET, &path).await["body"]["records"].clone()
    };
    let before = read().await;
    assert_eq!(before[0]["id"], photo["id"]);

    b.pause("location", (at(20), at(28))).await;
    let stay: Uuid = sqlx::query_scalar(
        "SELECT id FROM core.event_live WHERE logical_source = 's01-stay' ORDER BY event_time LIMIT 1",
    )
    .fetch_one(&b.w.db.owner)
    .await
    .unwrap();
    let cookie = crate::testdb::web_cookie(&b.w.app, &b.w.password).await;
    let web = |method: Method, uri: String, body: Value| {
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::COOKIE, &cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .unwrap();
        async {
            let res = router(b.w.app.clone()).oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::OK);
            json_of(&body_string(res).await)
        }
    };
    web(
        Method::POST,
        "/stays/erase".into(),
        json!({"stay_id": stay}),
    )
    .await;
    let shown = web(
        Method::GET,
        format!("/stays/purge/preview?stay_id={stay}"),
        Value::Null,
    )
    .await;
    assert_eq!(shown["pauses"][0]["locations"], 8);
    let ask = json!({"stay_id": stay, "expected": shown["counts"], "pauses": shown["pauses"], "remaining": shown["remaining"]});
    web(Method::POST, "/stays/purge".into(), ask).await;
    assert_eq!(read().await, before);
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
// Scenario: 気持ちの記録は、位置を止めた時間にかかる滞在の幅を渡さない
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
// Scenario: 滞在の始まりが位置を止めた時間の中なら、気持ちの記録の時刻は日の始まりになる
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
                    // 滞在に書いた物は、終わりの時刻も渡さない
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

// ------------------------------------------------------------------ 衛星が呼べる口の全部

impl Bench {
    /// 全部の種類を承認し、続きのページが要る数の見える記録を、止める日と離れた日に置く。
    async fn with_every_kind() -> Self {
        let b = Self::new().await;
        for kind in b.kinds().await {
            if kind != "app-usage" {
                b.w.approve(&b.sat, &kind).await;
            }
        }
        register(&b.w, "場所", 35.0, 139.0).await;
        b.w.events("c01-location", "2027-06-01T00:00:00Z", 1001)
            .await;
        bulk_stays(&b.w, "2027-06-02T00:00:00Z", 1001).await;
        b
    }

    async fn kinds(&self) -> Vec<String> {
        sqlx::query_scalar("SELECT name FROM core.data_kind ORDER BY id")
            .fetch_all(&self.w.db.owner)
            .await
            .unwrap()
    }

    async fn call(&self, method: &Method, path: &str) -> Value {
        let req = request(method, path, Some(&self.sat.bearer));
        let res = router(self.w.app.clone()).oneshot(req).await.unwrap();
        let status = res.status().as_u16();
        let body = body_string(res).await;
        json!({"status": status, "body": serde_json::from_str::<Value>(&body).unwrap_or(json!(body))})
    }

    /// 続きのページを最後まで読む。
    async fn pages(&self, path: String) -> Vec<Value> {
        let mut got = vec![self.call(&Method::GET, &path).await];
        while let Some(cursor) = got.last().unwrap()["body"]["next_cursor"].as_str() {
            let next = format!("{path}&cursor={cursor}");
            got.push(self.call(&Method::GET, &next).await);
        }
        got
    }

    /// 衛星が呼べる口の全部の答え。期間を取る口は、年の全部と、`day`（日本時間）の 1 日で読む。
    async fn every_answer(&self, day: &str) -> Vec<(String, Vec<Value>)> {
        let start = t(&format!("{day}T00:00:00+09:00"));
        let z = |x: DateTime<Utc>| x.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        let spans = [
            (z(t("2027-01-01T00:00:00Z")), z(t("2028-01-01T00:00:00Z"))),
            (z(start), z(start + h(24))),
        ];
        let mut out = Vec::new();
        for (method, path) in operations_of(&SatelliteApiDoc::openapi()) {
            let mut calls = Vec::new();
            match path.as_str() {
                "/satellite/v1/records" => {
                    for kind in self.kinds().await {
                        for (from, to) in &spans {
                            calls.push(uri(&kind, from, to));
                        }
                    }
                }
                "/satellite/v1/stay-places" => {
                    for (from, to) in &spans {
                        calls.push(format!("{path}?from={from}&to={to}"));
                    }
                }
                "/satellite/v1/me"
                | "/satellite/v1/declaration"
                | "/satellite/v1/place-periods" => {
                    calls.push(path);
                }
                other => panic!("衛星の口 {other} が増えた。ここでも読む"),
            }
            for call in calls {
                let got = if method == Method::GET {
                    self.pages(call.clone()).await
                } else {
                    vec![self.call(&method, &call).await]
                };
                out.push((format!("{method} {call}"), got));
            }
        }
        // 契約の外の道と、資格情報の要らない口。ほかの口は衛星を 403 で断る（`satellite_routes_tests`）
        for path in ["/satellite/v1/x", "/healthz"] {
            out.push((path.to_owned(), self.pages(path.to_owned()).await));
        }
        out
    }

    /// 書庫の項目を 1 件入れる。
    async fn archived(
        &self,
        source: &str,
        at: DateTime<Utc>,
        payload: Value,
    ) -> (IngestRequest, StoreOutcome) {
        let req: IngestRequest = serde_json::from_value(
            json!({"id": Uuid::new_v4(), "user_id": Uuid::nil(), "logical_source": source, "external_id": null,
                   "device_id": "s01-c03", "origin": "collected", "event_time": at, "tz_offset_min": 540,
                   "tz_id": "Asia/Tokyo", "schema_version": 1, "raw": payload.to_string(), "payload": payload}),
        )
        .unwrap();
        let outcome = crate::store_one(&self.w.app.pool, req.clone())
            .await
            .unwrap();
        (req, outcome)
    }

    /// 停止で見えなくした記録の数。
    async fn hidden(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM core.event WHERE deleted_by = 'user:pause'")
            .fetch_one(&self.w.db.owner)
            .await
            .unwrap()
    }
}

/// 口の全部が答えていて、続きのページも読んでいる。
fn assert_reads(answers: &[(String, Vec<Value>)]) {
    for (call, pages) in answers {
        let want = match call.as_str() {
            "/satellite/v1/x" => 404,
            // 欄だけの種類は、種類として読めない
            c if c.contains("kind=photo-location&") => 400,
            _ => 200,
        };
        assert_eq!(pages[0]["status"], want, "{call}: {}", pages[0]);
    }
    let paged = answers.iter().filter(|(_, pages)| pages.len() > 1);
    assert_eq!(paged.count(), 3, "続きのページを読んでいない");
}

const DAY: &str = "2027-06-10";

/// 同じ項目を持つ書庫を 2 つ読んだ後に停止が届いても、衛星が呼べるどの口の答えも、初めから無かった時と同じ。
#[tokio::test]
async fn nothing_from_two_archives_reaches_the_satellite_after_a_pause() {
    let b = Bench::with_every_kind().await;
    let never = b.every_answer(DAY).await;
    assert_reads(&never);

    let (s, e) = stop();
    for name in ["a", "b"] {
        let started: DateTime<Utc> = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(&b.w.db.owner)
            .await
            .unwrap();
        let mut requests = Vec::new();
        let mut outcomes = Vec::new();
        for n in 1..=2 {
            for source in ["c03-timeline-route", "c03-chrome-history"] {
                let body = json!({"n": n, "lat": 35.0, "lon": 139.0});
                let (request, outcome) = b.archived(source, s + h(n), body).await;
                requests.push(request);
                outcomes.push(outcome);
            }
        }
        let ledger: i64 = sqlx::query_scalar(
            "INSERT INTO core.archive_ledger (user_id, sha256, parser_version, outcome, started_at)
             VALUES ($1, repeat($2, 64), '1', 'read', $3) RETURNING id",
        )
        .bind(Uuid::nil())
        .bind(name)
        .bind(started)
        .fetch_one(&b.w.db.owner)
        .await
        .unwrap();
        let mut conn = b.w.db.owner.acquire().await.unwrap();
        crate::archive::worker::record_ledger_sources(&mut conn, ledger, &requests, &outcomes)
            .await
            .unwrap();
    }
    assert_ne!(b.every_answer(DAY).await, never);

    b.pause("location", (s, e)).await;
    b.pause("pc_browser", (s, e)).await;
    assert_eq!(b.hidden().await, 4);
    assert_eq!(b.every_answer(DAY).await, never);
}

/// 本人が本文ごと消した書庫の訪問と移動に、後から停止がかかっても、衛星が呼べるどの口の答えも、初めから無かった時と同じ。
#[tokio::test]
async fn nothing_from_erased_archive_records_reaches_the_satellite_after_a_pause() {
    let b = Bench::with_every_kind().await;
    let never = b.every_answer(DAY).await;
    assert_reads(&never);

    let (s, e) = stop();
    // どれも停止より前に始まり、停止の中で終わる
    let (from, to) = (s - h(1), s + h(1));
    for source in ["c03-timeline-visit", "c03-timeline-move"] {
        b.archived(
            source,
            from,
            json!({"end_time": to, "lat": 35.0, "lon": 139.0}),
        )
        .await;
    }
    let owner = &b.w.db.owner;
    let stay = scene_stay(owner, Uuid::nil(), &from.to_rfc3339(), &to.to_rfc3339()).await;
    assert_ne!(b.every_answer(DAY).await, never);
    scene_erase(owner, stay).await;
    purge_now(owner, stay).await;
    let emptied: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.event WHERE raw = '' AND logical_source LIKE 'c03-timeline-%'",
    )
    .fetch_one(owner)
    .await
    .unwrap();
    assert_eq!(emptied, 2);
    assert_eq!(b.every_answer(DAY).await, never);

    b.pause("location", (s, e)).await;
    assert_eq!(b.every_answer(DAY).await, never);
}

/// 停止で見えなくした記録が、後の更新で止めた時間の外の日へ動いたら、衛星に渡るのは動いた後の 1 件だけ。元の日と時刻はどの口にも無い。
#[tokio::test]
async fn only_the_moved_record_reaches_the_satellite_after_a_pause() {
    let b = Bench::with_every_kind().await;
    let never = b.every_answer(DAY).await;
    assert_reads(&never);

    let (s, e) = stop();
    let first = s + h(1);
    let moved = s + h(24);
    let visit = |at: DateTime<Utc>| {
        let payload =
            json!({"kind": "visit", "at": at, "url": "https://example.com/", "title": "x"});
        json!({"id": Uuid::new_v4(), "user_id": Uuid::nil(), "logical_source": "c02-browser-history",
               "external_id": "moved", "device_id": "pc-01", "origin": "collected", "event_time": at,
               "tz_offset_min": 540, "tz_id": "Asia/Tokyo", "schema_version": 1,
               "raw": payload.to_string(), "payload": payload})
    };
    b.post("/ingest", visit(first)).await;
    assert_ne!(b.every_answer(DAY).await, never);
    b.pause("pc_browser", (s, e)).await;
    assert_eq!(b.hidden().await, 1);
    assert_eq!(b.every_answer(DAY).await, never);

    b.post("/ingest", visit(moved)).await;
    let mut now = b.every_answer(DAY).await;
    let mut shown = Vec::new();
    for (call, pages) in &mut now {
        if call.contains("kind=browser-history&") {
            shown.append(pages[0]["body"]["records"].as_array_mut().unwrap());
        }
    }
    // 年の全部で読んだ時の 1 件だけ。元の日で読んでも出ない
    assert_eq!(shown.len(), 1);
    assert_eq!(t(shown[0]["event_time"].as_str().unwrap()), moved);
    for old in [DAY, &first.timestamp().to_string()] {
        assert!(!shown[0].to_string().contains(old), "{}", shown[0]);
    }
    // その 1 件のほかは、初めから無かった時と同じ
    assert_eq!(now, never);
}

/// もう届かないと決めた書庫のソースの、最後の記録が停止で見えなくなっても、衛星が呼べるどの口の答えも、初めから無かった時と同じ。
#[tokio::test]
async fn nothing_from_a_retired_source_reaches_the_satellite_after_a_pause() {
    let b = Bench::with_every_kind().await;
    let never = b.every_answer(DAY).await;
    assert_reads(&never);

    let (s, e) = stop();
    let last = s + h(1);
    let end = last.timestamp_millis().to_string();
    let place = json!({"lat": 35.0, "lon": 139.0});
    b.archived("c03-legacy-location", last, place).await;
    for source in ["c03-legacy-visit", "c03-legacy-activity"] {
        b.archived(source, last, json!({"end_time": end})).await;
    }
    crate::archive::worker::retire_legacy_sources(&b.w.db.owner, last)
        .await
        .unwrap();
    let retired: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM core.source WHERE logical_source LIKE 'c03-legacy-%' AND retired_on = '2027-06-11'",
    )
    .fetch_one(&b.w.db.owner)
    .await
    .unwrap();
    assert_eq!(retired, 3);
    assert_ne!(b.every_answer(DAY).await, never);

    b.pause("location", (s, e)).await;
    assert_eq!(b.hidden().await, 3);
    assert_eq!(b.every_answer(DAY).await, never);
}
