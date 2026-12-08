// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星に渡す、本体が導いた結果の計算（CH38 / design D7（仮）・D8（仮）・D13（仮））。
//!
//! 滞在ごとの場所と、場所ごとの最初・最後に居た日と合計の分を出す**純粋な関数**（[`derive`]。DB を持たない）と、
//! それを滞在の場所のエンドポイントへつなぐ読み出し（[`read_stay_places`]）。
//! 名前・広さ・座標の版の決め方と当て方・丸めは `places.rs` のものを使う（複製しない）。
//! 材料は本体が導いた滞在（`s01-stay`・`origin='derived'`）と場所の記録（`s01-place`）だけ（D8（仮））。

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::places::{
    assign, cluster_stays, first_day, jst_midnight, places_and_targets, stored_record_from_payload,
    summarize, StayPoint, StoredPlaceRecord,
};
use crate::satellite_read::{
    self, Answer, Filter, Gathered, LedgerRecord, RawQuery, Reader, Refusal, RequestRow,
    SatelliteCaller, Span, ROLE_USED,
};
use crate::stay_store;

/// 識別子つきの滞在 1 件。
#[derive(Debug, Clone, PartialEq)]
pub struct DerivedStay {
    pub id: Uuid,
    pub point: StayPoint,
}

/// 場所の種類（`place_kind`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceKind {
    /// 登録した場所（`registered`）
    Registered,
    /// 名前の無い所（`unnamed`）
    Unnamed,
}

impl PlaceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Registered => "registered",
            Self::Unnamed => "unnamed",
        }
    }
}

/// 滞在が当たった場所。`name` は登録した場所だけ。
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceRef {
    pub kind: PlaceKind,
    /// 登録した場所は器の識別子、名前の無い所はまとまりに最初に入った滞在の識別子（D13（仮））
    pub id: Uuid,
    pub name: Option<String>,
}

/// 滞在ごとの場所。どこにも当たらない（代表点が無い）滞在は `place` が `None`。
#[derive(Debug, Clone, PartialEq)]
pub struct StayPlace {
    pub stay_id: Uuid,
    pub place: Option<PlaceRef>,
}

/// 場所ごとの期間（`YYYY-MM-DD` は `Asia/Tokyo` の日）。
#[derive(Debug, Clone, PartialEq)]
pub struct PlacePeriod {
    pub place: PlaceRef,
    pub first_day: String,
    pub last_day: String,
    pub minutes: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Derived {
    /// 始まりの時刻 → 識別子の順
    pub stays: Vec<StayPlace>,
    /// 登録した場所（作った順）→ 名前の無い所（まとまりを作った順）。居たことのある場所だけ
    pub periods: Vec<PlacePeriod>,
}

/// 滞在ごとの場所と、場所ごとの期間を計算する。
///
/// `places` は器の識別子を作った順（`core.place` の `seq`）で、`records` は使える場所の記録の全部。
/// 名前か座標の記録が無い器は的にしない。登録した場所に当たらなかった代表点のある滞在は、
/// 本体の画面と同じまとめ方で名前の無い所にする（D13（仮））。
pub fn derive(
    places: &[Uuid],
    records: &[StoredPlaceRecord],
    stays: &[DerivedStay],
    today: NaiveDate,
) -> Derived {
    let mut sorted: Vec<&DerivedStay> = stays.iter().collect();
    sorted.sort_by_key(|s| (s.point.start, s.id));
    let points: Vec<StayPoint> = sorted.iter().map(|s| s.point.clone()).collect();

    let (out, targets) = places_and_targets(places, records, jst_midnight(today));
    let assigned = assign(&points, &targets);

    let mut refs: Vec<Option<PlaceRef>> = vec![None; points.len()];
    let mut periods: Vec<PlacePeriod> = Vec::new();

    let names: HashMap<Uuid, &str> = out.iter().map(|p| (p.id, p.name.as_str())).collect();
    for t in &targets {
        let hit: Vec<&StayPoint> = points
            .iter()
            .zip(&assigned)
            .filter(|(_, a)| **a == Some(t.id))
            .map(|(p, _)| p)
            .collect();
        let place = PlaceRef {
            kind: PlaceKind::Registered,
            id: t.id,
            name: names.get(&t.id).map(|n| (*n).to_string()),
        };
        for (r, a) in refs.iter_mut().zip(&assigned) {
            if *a == Some(t.id) {
                *r = Some(place.clone());
            }
        }
        if let Some(period) = period_of(place, &hit) {
            periods.push(period);
        }
    }

    // 登録した場所に当たらなかった滞在だけをまとめる（`candidates_view` と同じ）
    let rest: Vec<usize> = (0..points.len())
        .filter(|i| assigned[*i].is_none())
        .collect();
    let rest_points: Vec<StayPoint> = rest.iter().map(|i| points[*i].clone()).collect();
    let (clusters, of_stay) = cluster_stays(&rest_points);
    let unnamed: Vec<PlaceRef> = clusters
        .iter()
        .map(|c| PlaceRef {
            kind: PlaceKind::Unnamed,
            id: sorted[rest[c.first]].id,
            name: None,
        })
        .collect();
    for (pos, cluster) in of_stay.iter().enumerate() {
        if let Some(n) = cluster {
            refs[rest[pos]] = Some(unnamed[*n].clone());
        }
    }
    for (c, place) in clusters.iter().zip(unnamed) {
        if let Some(period) = period_of(place, &c.stays) {
            periods.push(period);
        }
    }

    Derived {
        stays: sorted
            .iter()
            .zip(refs)
            .map(|(s, place)| StayPlace {
                stay_id: s.id,
                place,
            })
            .collect(),
        periods,
    }
}

fn period_of(place: PlaceRef, hit: &[&StayPoint]) -> Option<PlacePeriod> {
    let summary = summarize(hit);
    Some(PlacePeriod {
        place,
        first_day: first_day(hit)?,
        last_day: summary.last_day?,
        minutes: summary.minutes,
    })
}

// ------------------------------------------------------------------ 滞在の場所のエンドポイント

/// 滞在の場所のエンドポイントの道（台帳の `endpoint`）。
pub const STAY_PLACES_ROUTE: &str = "/satellite/v1/stay-places";
/// 滞在の場所のカーソルの `kind` の欄。本体の種類の名前に無い値にして、記録を読むエンドポイントと混ぜない（D11（仮））。
const STAY_PLACES_CURSOR_KIND: &str = "@stay-places";
const STAY_SOURCE: &str = "s01-stay";
const PLACE_SOURCE: &str = "s01-place";

/// 滞在の場所の本文の滞在 1 件。
#[derive(Debug, Serialize)]
struct StayPlaceOut<'a> {
    stay_id: Uuid,
    place_kind: Option<&'static str>,
    place_id: Option<Uuid>,
    place_name: Option<&'a str>,
}

/// 滞在の場所のレスポンスの本文を組む。`next_cursor` が無ければ `null`。
/// バイト列にできなければ空の本文で返さず、誤りとして `internal` の経路に乗せる（ST45 の R18 と同じ。review/code.md R8）。
fn stay_places_body(
    stays: &[StayPlace],
    next_cursor: Option<&str>,
) -> Result<Vec<u8>, sqlx::Error> {
    let out: Vec<StayPlaceOut<'_>> = stays
        .iter()
        .map(|s| StayPlaceOut {
            stay_id: s.stay_id,
            place_kind: s.place.as_ref().map(|p| p.kind.as_str()),
            place_id: s.place.as_ref().map(|p| p.id),
            place_name: s.place.as_ref().and_then(|p| p.name.as_deref()),
        })
        .collect();
    serde_json::to_vec(&serde_json::json!({ "stays": out, "next_cursor": next_cursor }))
        .map_err(|e| sqlx::Error::Encode(Box::new(e)))
}

/// 集めた滞在の記録から、計算に渡す滞在を作る。
fn derived_stay(g: &Gathered) -> DerivedStay {
    let payload = &g.record.payload;
    let (start, end) = stay_store::span_of(g.event_time, payload);
    DerivedStay {
        id: g.record.id,
        point: StayPoint {
            start,
            end,
            lat: payload.get("lat").and_then(serde_json::Value::as_f64),
            lon: payload.get("lon").and_then(serde_json::Value::as_f64),
        },
    }
}

/// 集めた場所の記録から、場所の記録を組む。読めないもの（`{}`・欄の除去で崩れたもの）は落とす。
fn stored_place_record(g: &Gathered) -> Option<StoredPlaceRecord> {
    stored_record_from_payload(
        g.record.id,
        &g.record.payload,
        g.event_time,
        g.record.tz_offset_min,
        g.ingest_time,
    )
}

/// `stay` と `place` の両方を承認した呼び出し元の、種類・利用者・承認の一覧。
struct Approved {
    stay_kind: i16,
    place_kind: i16,
    stay_user: Uuid,
    place_user: Uuid,
    approvals: satellite_read::Approvals,
}

/// 2 つの口が参照する種類（`stay` と `place`）の番号を引き、台帳の行に記す。どの答え（断った行も）より先に呼ぶので、
/// 導いた結果の口の行の `kinds` はいつも 2 つになる（review/code.md R7）。
async fn note_kinds(
    conn: &mut PgConnection,
    row: &mut RequestRow,
) -> Result<(i16, i16), sqlx::Error> {
    let (Some((stay_kind, _)), Some((place_kind, _))) = (
        satellite_read::lookup_kind(conn, "stay").await?,
        satellite_read::lookup_kind(conn, "place").await?,
    ) else {
        return Err(sqlx::Error::RowNotFound);
    };
    row.kinds = Some(vec![stay_kind, place_kind]);
    Ok((stay_kind, place_kind))
}

/// 2 つの口が共有する承認の前置き。どちらかの承認が無いか、2 つの承認の利用者が違えば
/// `not_approved` の答え（`Err`）を返す（ある利用者の滞在を別の利用者の場所に当てない。review/code.md R3）。
async fn approve_both(
    conn: &mut PgConnection,
    caller: SatelliteCaller,
    now: DateTime<Utc>,
    row: &mut RequestRow,
    (stay_kind, place_kind): (i16, i16),
) -> Result<Result<Approved, Answer>, sqlx::Error> {
    let approvals = satellite_read::load_approvals(conn, caller).await?;
    let Some((stay_user, place_user)) = approvals
        .user_of("stay")
        .zip(approvals.user_of("place"))
        .filter(|(stay, place)| stay == place)
    else {
        return Ok(Err(satellite_read::refuse(
            conn,
            caller,
            now,
            row,
            Refusal::NotApproved,
        )
        .await?));
    };
    row.user = Some(stay_user);
    Ok(Ok(Approved {
        stay_kind,
        place_kind,
        stay_user,
        place_user,
        approvals,
    }))
}

/// 場所の材料。場所の記録（台帳の行になる）・`core.place` の id・保存した場所の記録。
struct PlaceMaterials {
    gathered: satellite_read::GatheredSet,
    ids: Vec<Uuid>,
    records: Vec<StoredPlaceRecord>,
}

/// 2 つの口が共有する、場所の材料の集め方（D13（仮）の識別子の一致はここで保つ）。
async fn gather_places(
    conn: &mut PgConnection,
    approved: &Approved,
) -> Result<PlaceMaterials, sqlx::Error> {
    let gathered = satellite_read::gather(
        conn,
        &Reader {
            kind_id: approved.place_kind,
            kind_name: "place",
            user: approved.place_user,
            approved: &approved.approvals.kinds,
        },
        &Span::default(),
        &Filter {
            logical_source: Some(PLACE_SOURCE),
            origin: None,
        },
        None,
    )
    .await?;
    let ids: Vec<(Uuid,)> =
        sqlx::query_as("SELECT id FROM core.place WHERE user_id = $1 ORDER BY seq")
            .bind(approved.place_user)
            .fetch_all(&mut *conn)
            .await?;
    let records = gathered
        .items
        .iter()
        .filter_map(stored_place_record)
        .collect();
    Ok(PlaceMaterials {
        gathered,
        ids: ids.into_iter().map(|(id,)| id).collect(),
        records,
    })
}

/// 滞在の場所を 1 ページ返し、台帳のリクエストの行と、計算の材料にした記録の行（`used`）を足す（D4・D11（仮）・D12（仮）・D14（仮））。
///
/// エラーの順は `invalid_query` → `not_approved` → `invalid_cursor`。`conn` は [`satellite_read::begin`] の
/// トランザクションで、読み出しの記録の行と commit は呼び出し側が行う。
pub async fn read_stay_places(
    conn: &mut PgConnection,
    caller: SatelliteCaller,
    query: &RawQuery,
    now: DateTime<Utc>,
    row: &mut RequestRow,
) -> Result<Answer, sqlx::Error> {
    row.endpoint = Some(STAY_PLACES_ROUTE);
    let kinds = note_kinds(conn, row).await?;

    // 1. パラメータ（invalid_query）
    let Some((from, to)) = satellite_read::read_period(query) else {
        satellite_read::note_times(query, row);
        return satellite_read::refuse(conn, caller, now, row, Refusal::InvalidQuery).await;
    };
    row.from = Some(from);
    row.to = Some(to);

    // 2. 承認（not_approved）。`stay` と `place` の両方
    let approved = match approve_both(conn, caller, now, row, kinds).await? {
        Ok(approved) => approved,
        Err(refused) => return Ok(refused),
    };
    let Approved {
        stay_kind,
        stay_user,
        ref approvals,
        ..
    } = approved;

    // 3. カーソル（invalid_cursor）
    if let Some(text) = &query.cursor {
        let Some(after) = satellite_read::decode_cursor(text, STAY_PLACES_CURSOR_KIND, from, to)
        else {
            return satellite_read::refuse(conn, caller, now, row, Refusal::InvalidCursor).await;
        };
        row.after = Some(after);
    }

    // 4. そのページの滞在（記録を読むエンドポイントと同じ範囲・並び・件数）
    let stay_filter = Filter {
        logical_source: Some(STAY_SOURCE),
        origin: Some("derived"),
    };
    let stay_reader = Reader {
        kind_id: stay_kind,
        kind_name: "stay",
        user: stay_user,
        approved: &approvals.kinds,
    };
    let page = satellite_read::gather(
        conn,
        &stay_reader,
        &Span {
            from: Some(from),
            to: Some(to),
            after: row.after,
            ..Span::default()
        },
        &stay_filter,
        Some(satellite_read::PAGE_SIZE),
    )
    .await?;
    let next_cursor = match (page.has_next, page.items.last()) {
        (true, Some(last)) => Some(satellite_read::encode_cursor(
            STAY_PLACES_CURSOR_KIND,
            from,
            to,
            (last.event_time, last.record.id),
        )),
        _ => None,
    };
    let page_ids: HashSet<Uuid> = page.items.iter().map(|g| g.record.id).collect();

    // 5. 計算の材料: そのページの最後の滞在までの全部（`from` より前を含む）と、場所の記録の全部
    let mut stays: Vec<StayPlace> = Vec::new();
    let mut ledger: Vec<LedgerRecord> = Vec::new();
    if let Some(last) = page.items.last() {
        let upto = (last.event_time, last.record.id);
        let materials = satellite_read::gather(
            conn,
            &stay_reader,
            &Span {
                upto: Some(upto),
                ..Span::default()
            },
            &stay_filter,
            None,
        )
        .await?;
        let places = gather_places(conn, &approved).await?;
        let derived_stays: Vec<DerivedStay> = materials.items.iter().map(derived_stay).collect();
        let derived = derive(
            &places.ids,
            &places.records,
            &derived_stays,
            stay_store::jst_date(now),
        );
        stays = derived
            .stays
            .into_iter()
            .filter(|s| page_ids.contains(&s.stay_id))
            .collect();
        ledger.extend(materials.items.into_iter().map(|g| g.ledger));
        ledger.extend(places.gathered.items.into_iter().map(|g| g.ledger));
    }

    // 6. 台帳（リクエストの行と、使った記録の行）。返した件数は滞在の数
    let seq = satellite_read::insert_request(conn, caller, now, row, "ok", stays.len()).await?;
    satellite_read::insert_records(conn, seq, stay_user, &ledger, ROLE_USED).await?;

    Ok(Answer::Json(stay_places_body(
        &stays,
        next_cursor.as_deref(),
    )?))
}

// ------------------------------------------------------------------ 場所ごとの期間のエンドポイント

/// 場所ごとの期間のエンドポイントの道（台帳の `endpoint`）。
pub const PLACE_PERIODS_ROUTE: &str = "/satellite/v1/place-periods";

/// 場所ごとの期間の本文の場所 1 件。
#[derive(Debug, Serialize)]
struct PlacePeriodOut<'a> {
    place_kind: &'static str,
    place_id: Uuid,
    place_name: Option<&'a str>,
    first_day: &'a str,
    last_day: &'a str,
    minutes: i64,
}

/// 並びは最初に居た日の古い順、同じなら `place_id` の順（D10（仮））。
fn sort_periods(periods: &mut [PlacePeriod]) {
    periods.sort_by(|a, b| {
        (a.first_day.as_str(), a.place.id).cmp(&(b.first_day.as_str(), b.place.id))
    });
}

/// 場所ごとの期間のレスポンスの本文を組む。バイト列にできなければ `internal` の経路に乗せる（review/code.md R8）。
fn place_periods_body(
    since: Option<&str>,
    periods: &[PlacePeriod],
) -> Result<Vec<u8>, sqlx::Error> {
    let out: Vec<PlacePeriodOut<'_>> = periods
        .iter()
        .map(|p| PlacePeriodOut {
            place_kind: p.place.kind.as_str(),
            place_id: p.place.id,
            place_name: p.place.name.as_deref(),
            first_day: &p.first_day,
            last_day: &p.last_day,
            minutes: p.minutes,
        })
        .collect();
    serde_json::to_vec(&serde_json::json!({ "since": since, "places": out }))
        .map_err(|e| sqlx::Error::Encode(Box::new(e)))
}

/// 場所ごとの期間を全期間ぶん 1 回で返し、台帳のリクエストの行と、計算の材料にした記録の行（`used`）を足す
/// （D1・D4・D8（仮）・D10（仮）・D13（仮））。
///
/// 承認は `stay` と `place` の両方（どちらかが無ければ `not_approved`）。パラメータは取らない。
/// `conn` は [`satellite_read::begin`] のトランザクションで、読み出しの記録の行と commit は呼び出し側が行う。
pub async fn read_place_periods(
    conn: &mut PgConnection,
    caller: SatelliteCaller,
    now: DateTime<Utc>,
    row: &mut RequestRow,
) -> Result<Answer, sqlx::Error> {
    row.endpoint = Some(PLACE_PERIODS_ROUTE);
    let kinds = note_kinds(conn, row).await?;

    let approved = match approve_both(conn, caller, now, row, kinds).await? {
        Ok(approved) => approved,
        Err(refused) => return Ok(refused),
    };
    let stays = satellite_read::gather(
        conn,
        &Reader {
            kind_id: approved.stay_kind,
            kind_name: "stay",
            user: approved.stay_user,
            approved: &approved.approvals.kinds,
        },
        &Span::default(),
        &Filter {
            logical_source: Some(STAY_SOURCE),
            origin: Some("derived"),
        },
        None,
    )
    .await?;
    let places = gather_places(conn, &approved).await?;
    let derived_stays: Vec<DerivedStay> = stays.items.iter().map(derived_stay).collect();
    let points: Vec<&StayPoint> = derived_stays.iter().map(|s| &s.point).collect();
    let since = first_day(&points);
    let mut periods = derive(
        &places.ids,
        &places.records,
        &derived_stays,
        stay_store::jst_date(now),
    )
    .periods;
    sort_periods(&mut periods);

    let mut ledger: Vec<LedgerRecord> = Vec::new();
    ledger.extend(stays.items.into_iter().map(|g| g.ledger));
    ledger.extend(places.gathered.items.into_iter().map(|g| g.ledger));
    let seq = satellite_read::insert_request(conn, caller, now, row, "ok", periods.len()).await?;
    satellite_read::insert_records(conn, seq, approved.stay_user, &ledger, ROLE_USED).await?;

    Ok(Answer::Json(place_periods_body(
        since.as_deref(),
        &periods,
    )?))
}
