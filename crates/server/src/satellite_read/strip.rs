// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星に渡す解析した値から欄を除く関数（ST45 / design D14（仮）・D15（仮）・D24（仮））。
//!
//! DB に触らない。座標の形の判定だけは SQL（書き出しの `export::coord_in_raw_sql`）が正本なので、
//! 呼び出し側が [`candidates`] の文字列を [`coord_hits_sql`] に当て、当たった番号を [`strip`] に渡す。
//! 照会は呼び出し側が、記録を読むのと同じトランザクションで投げる。

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::{Map, Value};

use crate::export;

/// 位置が中身の種類（D15（仮））。この種類の論理ソースには、位置を承認していなくても 2 つ目の規則を当てない。
const POSITION_KINDS: [&str; 3] = ["location", "stay", "place"];
/// 位置の読む承認の種類の名前。
const LOCATION_KIND: &str = "location";
/// 欄の表で「座標を見つけた文字列の欄」を指す path。
const COORDS_PATH: &str = "*#coords";

/// 除いた理由（台帳の記録の行に残す。D18（仮））。
pub const ERASED_STAY: &str = "erased-stay";
pub const NO_LOCATION: &str = "no-location";

/// 欄の表の、解析した値（`part = parsed`）の 1 行。呼び出し側が論理ソースの `source_pattern` で絞って渡す。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldRow {
    /// 欄の場所。オブジェクトのキーを `.` でつないだもの、または `*#coords`。
    pub path: String,
    /// 欄の属する種類の名前。
    pub kind: String,
}

/// 除く判断の材料。
#[derive(Debug)]
pub struct StripInput<'a> {
    pub logical_source: &'a str,
    /// 論理ソースの今の種類の名前。
    pub source_kind: &'a str,
    /// 衛星が読む承認を持つ種類の名前の集まり。
    pub approved: &'a HashSet<String>,
    pub field_rows: &'a [FieldRow],
    /// 記録が、本人が消した滞在の時間に入るか。
    pub erased_stay: bool,
}

/// 除いた欄。`pointer` は JSON Pointer（値全体を `{}` にしたときは空の文字列）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    pub pointer: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stripped {
    pub value: Value,
    pub removed: Vec<Removed>,
}

/// 座標の形を当てる文字列 1 つ。`owner` は、それを持つ欄（一番近いオブジェクトのキー。無ければ空）の JSON Pointer。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub owner: String,
    pub text: String,
}

/// 座標の形を持つ文字列の番号（[`candidates`] の並びの 0 始まり）を引く照会。`$1` が `text[]`、結果は `ord`（1 始まり）。
pub fn coord_hits_sql() -> String {
    format!(
        "SELECT s.ord::int8 FROM unnest($1::text[]) WITH ORDINALITY AS s(t, ord) WHERE {}",
        export::coord_in_raw_sql("s.t")
    )
}

/// 座標の名前か（`lat`・`lon`・`lng`・`latitude`・`longitude` と、その後ろに `e7`。大文字小文字を問わない）。
/// 書き出しの `coord_in_payload_sql` と同じ集合（試験が DB と突き合わせる）。
pub fn is_coord_name(key: &str) -> bool {
    let lower = key.to_lowercase();
    let base = lower.strip_suffix("e7").unwrap_or(&lower);
    matches!(base, "lat" | "lon" | "lng" | "latitude" | "longitude")
}

fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

fn child(pointer: &str, key: &str) -> String {
    format!("{pointer}/{}", escape(key))
}

/// 値の文字列と、数値だけの配列（`,` でつないだ文字列）を、深さ優先の決まった順で集める。
pub fn candidates(value: &Value) -> Vec<Candidate> {
    let mut out = Vec::new();
    collect(value, "", "", &mut out);
    out
}

/// `path` は値の場所、`owner` はその値を持つ欄（一番近いオブジェクトのキー）の場所。配列の要素は持ち主が変わらない。
fn collect(value: &Value, path: &str, owner: &str, out: &mut Vec<Candidate>) {
    match value {
        Value::String(s) => out.push(Candidate {
            owner: owner.to_string(),
            text: s.clone(),
        }),
        Value::Array(items) => {
            if !items.is_empty() && items.iter().all(Value::is_number) {
                let text = items
                    .iter()
                    .map(Value::to_string)
                    .collect::<Vec<_>>()
                    .join(",");
                out.push(Candidate {
                    owner: owner.to_string(),
                    text,
                });
            }
            for (i, item) in items.iter().enumerate() {
                collect(item, &format!("{path}/{i}"), owner, out);
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                let p = child(path, k);
                collect(v, &p, &p, out);
            }
        }
        _ => {}
    }
}

#[derive(Default)]
struct Unit {
    /// 座標の名前のキー、または座標を見つけた文字列の欄。
    coord: bool,
    /// 座標を見つけた文字列の欄。
    hit: bool,
}

fn is_prefix(row_pointer: &str, pointer: &str) -> bool {
    pointer == row_pointer || pointer.starts_with(&format!("{row_pointer}/"))
}

fn row_pointer(path: &str) -> String {
    path.split('.').fold(String::new(), |p, k| child(&p, k))
}

fn is_no_coord_source(source: &str) -> bool {
    export::listed(&export::NO_COORD_SOURCES, source)
}

/// 解析した値から欄を除く。`coord_hits` は [`candidates`] の並びのうち、座標の形を持つものの番号（0 始まり）。
pub fn strip(input: &StripInput, value: Value, coord_hits: &BTreeSet<usize>) -> Stripped {
    if input.erased_stay && !is_no_coord_source(input.logical_source) {
        return Stripped {
            value: Value::Object(Map::new()),
            removed: vec![Removed {
                pointer: String::new(),
                reason: ERASED_STAY.to_string(),
            }],
        };
    }

    let mut units: BTreeMap<String, Unit> = BTreeMap::new();
    collect_name_keys(&value, "", &mut units);
    for (i, c) in candidates(&value).iter().enumerate() {
        if coord_hits.contains(&i) {
            let u = units.entry(c.owner.clone()).or_default();
            u.coord = true;
            u.hit = true;
        }
    }
    let rows: Vec<(String, &FieldRow)> = input
        .field_rows
        .iter()
        .filter(|r| r.path != COORDS_PATH)
        .map(|r| (row_pointer(&r.path), r))
        .filter(|(p, _)| value.pointer(p).is_some())
        .collect();
    for (p, _) in &rows {
        units.entry(p.clone()).or_default();
    }
    let coords_row = input.field_rows.iter().find(|r| r.path == COORDS_PATH);
    let second_rule =
        !POSITION_KINDS.contains(&input.source_kind) && !input.approved.contains(LOCATION_KIND);

    let mut removed: Vec<Removed> = Vec::new();
    for (pointer, unit) in &units {
        // 欄の表のうち、この欄を決める行（表に当たる欄は表の種類で決める）。
        let mut covering: Vec<&FieldRow> = rows
            .iter()
            .filter(|(p, _)| is_prefix(p, pointer))
            .map(|(_, r)| *r)
            .collect();
        if unit.hit {
            covering.extend(coords_row);
        }
        let reason = if input.erased_stay && unit.coord {
            Some(ERASED_STAY.to_string())
        } else if let Some(r) = covering.iter().find(|r| !input.approved.contains(&r.kind)) {
            Some(format!("kind:{}", r.kind))
        } else if unit.coord && covering.is_empty() && second_rule {
            Some(NO_LOCATION.to_string())
        } else {
            None
        };
        if let Some(reason) = reason {
            removed.push(Removed {
                pointer: pointer.clone(),
                reason,
            });
        }
    }
    // 除く欄の中にある欄は、外側の欄で足りる。
    let outer: Vec<Removed> = removed
        .iter()
        .filter(|r| {
            !removed
                .iter()
                .any(|o| o.pointer != r.pointer && is_prefix(&o.pointer, &r.pointer))
        })
        .cloned()
        .collect();

    let mut value = value;
    for r in &outer {
        remove_at(&mut value, &r.pointer);
    }
    Stripped {
        value,
        removed: outer,
    }
}

fn collect_name_keys(value: &Value, pointer: &str, units: &mut BTreeMap<String, Unit>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let p = child(pointer, k);
                if is_coord_name(k) {
                    units.entry(p.clone()).or_default().coord = true;
                }
                collect_name_keys(v, &p, units);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                collect_name_keys(v, &format!("{pointer}/{i}"), units);
            }
        }
        _ => {}
    }
}

fn remove_at(value: &mut Value, pointer: &str) {
    let Some((parent, key)) = pointer.rsplit_once('/') else {
        *value = Value::Object(Map::new());
        return;
    };
    let key = key.replace("~1", "/").replace("~0", "~");
    if let Some(Value::Object(map)) = value.pointer_mut(parent) {
        map.remove(&key);
    }
}
