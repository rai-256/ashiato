// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星に渡す、本体が導いた結果の計算（CH38 / design D7（仮）・D8（仮）・D13（仮））。
//!
//! 滞在ごとの場所と、場所ごとの最初・最後に居た日と合計の分を出す**純粋な関数**（DB を持たない）。
//! 名前・広さ・座標の版の決め方と当て方・丸めは `places.rs` のものを使う（複製しない）。
//! 材料は本体が導いた滞在（`s01-stay`・`origin='derived'`）と場所の記録（`s01-place`）だけ（D8（仮））。

use std::collections::HashMap;

use chrono::NaiveDate;
use uuid::Uuid;

use crate::places::{
    assign, cluster_stays, first_day, jst_midnight, places_and_targets, summarize, StayPoint,
    StoredPlaceRecord,
};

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
