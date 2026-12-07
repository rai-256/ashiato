// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 取り込みの契約。**Kotlin(C-01) と Rust(C-02) の 2 実装が同じ形を送る**ので、
//! 形と冪等キーの作り方はここが単一の情報源になる（製造準備 A-1）。
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization as _;

/// 単位系の既定。収集側が省略したときにサーバが入れる（design D4）。
pub const DEFAULT_UNIT_SYSTEM: &str = "si";
/// 座標系の既定。同上。
pub const DEFAULT_CRS: &str = "EPSG:4326";

/// `/ingest` が受け取る本文の上限（バイト）。枠組みの既定に頼らず明示する（CH34 D3）。
/// 収集アプリ側の同名の定数と同じ値で、共有の材料 `docs/contracts/ingest-limits.json` が固定する。
pub const INGEST_BODY_LIMIT_BYTES: usize = 2_097_152;

/// 由来の分類。**この 3 つ以外は受け取り時に 400 で落とす**（design D5）。
pub const ORIGINS: [&str; 3] = ["collected", "authored", "derived"];

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct IngestRequest {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub logical_source: String,
    pub external_id: Option<String>,
    pub device_id: Option<String>,
    pub origin: String,
    pub event_time: chrono::DateTime<chrono::Utc>,
    pub tz_offset_min: i32,
    pub tz_id: String,
    pub schema_version: i32,
    /// 単位系。省略時は `si`（FR-28 / design D4）
    #[serde(default)]
    pub unit_system: Option<String>,
    /// 座標系。省略時は `EPSG:4326`（FR-28 / design D4）
    #[serde(default)]
    pub crs: Option<String>,
    /// 外部サービス側の更新時刻（または版）。省略できる（ST03 / 深掘り Q20）——
    /// **既存の収集側を壊さない**。届かない到着は「届いた順」で適用され、
    /// 保存済みの値を消さない。
    #[serde(default)]
    pub source_updated_at: Option<chrono::DateTime<chrono::Utc>>,
    /// 「対象ごと」の外部識別子（動画 ID など。ST03 / 深掘り Q24）。
    /// **重複の判定には使わない** —— 使うと同じ対象の 2 件目が一意違反で落ちる。
    #[serde(default)]
    pub external_ref: Option<String>,
    /// 取得元から受け取った原文。**文字列で持つ**（深掘り 第 2 回 / design D16）——
    /// JSON 型に入れると DB がキー順・重複キー・数値表記を正規化し、
    /// 「バイト単位で一致する」が成り立たなくなる。
    pub raw: String,
    pub payload: serde_json::Value,
    /// 幅のある出来事の終わりの時刻（ST41）。**3 欄は全部あるか全部無いか。**
    /// 省略できる —— 今の収集側は送らない。マイクロ秒より細かい桁は受けた直後に切り捨てる。
    #[serde(default)]
    pub end_time: Option<chrono::DateTime<chrono::Utc>>,
    /// 終わりの時刻の UTC からのずれ（分）。−1,439〜1,439
    #[serde(default)]
    pub end_tz_offset_min: Option<i32>,
    /// 終わりの時刻のタイムゾーン識別子。IANA の一覧とは照らさない
    #[serde(default)]
    pub end_tz_id: Option<String>,
    /// この記録を積んだ部品の版（ST49 / D8）。省略できる。**形は検査しない・断らない**。
    /// 収集アプリの版か画面の版かは、要求の欄ではなく資格情報で決まる（`Writer`）。
    /// 内容の鍵・原文・解析済みの内容には入れない。
    #[serde(default)]
    pub client_version: Option<String>,
    /// 溜めに積んだ時の送信契約の版（ST50）。無ければ 1
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_version: Option<i64>,
}

/// 登録簿が宣言する「外部識別子の粒度」（深掘り Q13 / Q18。`core.source.external_id_kind`）。
///
/// **宣言を欠いたソースは `Record` に倒れる**（Q16）—— 緩い側に倒すと、
/// 識別子なしで入った記録に後から識別子を足す手段が無い。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalIdKind {
    /// 記録 1 件ごとに一意な識別子を持つ。**識別子を欠く記録は受け付けない**
    Record,
    /// 「対象」ごとの識別子しか無い（動画 ID など）。重複の判定には使わない
    Subject,
    /// 外部サービス上の識別子を持たない（端末・PC からの収集）
    None,
}

impl ExternalIdKind {
    /// 登録簿の値から読む。**知らない値は `Record`（＝断る側）へ倒す**（Q16）。
    /// 列には `CHECK` が掛かっているので通常は起きないが、倒す向きをここでも固定する。
    pub fn from_registry(value: &str) -> Self {
        match value {
            "subject" => Self::Subject,
            "none" => Self::None,
            _ => Self::Record,
        }
    }

    /// この粒度のソースで、外部識別子を重複の判定に使うか。
    ///
    /// **`Subject` と `None` では使わない**（Q13 / Q24）—— 対象ごとの識別子を
    /// 判定に使うと、同じ対象についての 2 件目が一意違反で落ちる（実測 R42）。
    pub fn deduplicates_by_external_id(self) -> bool {
        self == Self::Record
    }
}

/// 削除済みの内容が別の外部識別子で戻るのを塞ぐ判定を撃つか（深掘り Q19 / design D9）。
///
/// **外部識別子で畳む記録のときだけ撃つ。** 畳まない記録は `event_dedup_hash` が
/// 削除済みの行も含めて弾くので、追加の問い合わせは要らない（実測）。
pub fn needs_deleted_check(kind: ExternalIdKind, external_id: Option<&str>) -> bool {
    kind.deduplicates_by_external_id() && external_id.is_some()
}

/// 受け取り時に断る理由。**アプリ層で閉じる** —— DB の制約に任せると 500 になり、
/// 呼び出し側から「自分の要求が悪い」と分からない（design D5）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Invalid {
    /// 由来の分類が列挙のどれでもない
    Origin,
    /// 原文が空、または DB に格納できないバイトを含む
    Raw,
    /// 「収集した」記録なのに端末識別子が無い
    DeviceId,
    /// 外部サービス上の識別子が空文字（ST03 / R12）
    ExternalId,
    /// 終わりの 3 欄が一部だけ・ずれが範囲の外・タイムゾーン識別子が空か U+0000 を含む（ST41 / D2）
    EndTime,
}

/// 「人が書いた記録」（主張・主観・場所）の共通の規則に当たったもの（CH01 / design D7）。
/// 理由の種別への写しは種類ごと（呼び出し側）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthoredBreach {
    /// 由来が「本人が書いた」でない、または端末識別子を持つ
    NotAuthored,
    /// 外部サービス上の識別子を持つ
    HasExternalId,
    /// 地域のずれが範囲の外（±1,439 分。`FixedOffset` の上限）
    OffsetOutOfRange,
}

impl IngestRequest {
    /// 「人が書いた記録」の規則を、**由来と端末 → 外部識別子 → 地域のずれ**の順で見て、最初に当たったものを返す。
    ///
    /// 地域のずれの範囲は、`core.event.tz_offset_min` に CHECK が無く `validate` も見ないため、ここで断る
    /// （範囲外は受理された顔で格納され、読み出しから消える）。
    /// 主観は地域を `Asia/Tokyo` の +9:00 に限り、形と一緒に**先に**見る（`subjective-log` の表の順と地域の決定）ので、
    /// この関数の地域のずれは主観では当たらない。
    pub fn authored_breach(&self) -> Option<AuthoredBreach> {
        if self.origin != "authored" || self.device_id.is_some() {
            return Some(AuthoredBreach::NotAuthored);
        }
        if self.external_id.is_some() || self.external_ref.is_some() {
            return Some(AuthoredBreach::HasExternalId);
        }
        if !(-1439..=1439).contains(&self.tz_offset_min) {
            return Some(AuthoredBreach::OffsetOutOfRange);
        }
        None
    }

    /// 格納する部品の版。空の文字列は「不明」（`None`）、U+0000 は格納できない（22021）ので取り除く。
    /// 前後の空白は除かない・長さは切り詰めない（D8）。
    pub fn component_version(&self) -> Option<String> {
        normalize_component_version(self.client_version.as_deref())
    }

    /// 収集側が省略した単位系を既定で埋めた値を返す。
    pub fn unit_system_or_default(&self) -> &str {
        self.unit_system.as_deref().unwrap_or(DEFAULT_UNIT_SYSTEM)
    }

    /// 収集側が省略した座標系を既定で埋めた値を返す。
    pub fn crs_or_default(&self) -> &str {
        self.crs.as_deref().unwrap_or(DEFAULT_CRS)
    }

    /// 由来の分類が列挙のどれかであることを保証する。
    pub fn origin_is_known(&self) -> bool {
        ORIGINS.contains(&self.origin.as_str())
    }

    /// 格納の前に断るものを 1 か所で見る。
    ///
    /// **DB へ届かせてはいけない値がある。** PostgreSQL の `text` は U+0000 を格納できず
    /// （SQLSTATE 22021）、届くと `ingest_one` が `Err` を返してまとめ送り全体が 500 になる。
    /// 収集側は本文を読めず 1 件も取り除けないので、**その 1 件が後続を永久に止める**。
    ///
    /// 空の原文も断る。冪等キーは `logical_source` + `event_time` + `raw` だけから作るので、
    /// 原文が空だと**同じ時刻の別々の記録が 1 行に畳まれ**、収集側には
    /// `duplicate: true`（＝受理）として返る —— 記録が正常応答の顔をして消える。
    pub fn validate(&self) -> Result<(), Invalid> {
        if !self.origin_is_known() {
            return Err(Invalid::Origin);
        }
        if self.raw.is_empty() || self.raw.contains('\0') {
            return Err(Invalid::Raw);
        }
        // 「収集した」記録は spec が端末識別子を要求する（「どの端末が生成したか」）。
        // 本人が書いた記録・派生させた記録に端末は無いので、そこは求めない。
        if self.origin == "collected" && self.device_id.as_deref().unwrap_or_default().is_empty() {
            return Err(Invalid::DeviceId);
        }
        // **空文字の外部識別子を格納の前に断る**（ST03 / R12）。
        // ST01 が `device_id` の空文字で踏んだのと同型 —— 空文字は NULL ではないので
        // `event_dedup_ext`（`WHERE external_id IS NOT NULL`）に載り、
        // **2 件目で一意違反になってまとめ送り全体が 500 になる**。
        // 収集側は本文を読めず 1 件も取り除けないので、その 1 件が後続を永久に止める。
        if self.external_id.as_deref().is_some_and(str::is_empty) {
            return Err(Invalid::ExternalId);
        }
        // 対象の識別子も同じ（空文字は「無い」であって「空という値」ではない）
        if self.external_ref.as_deref().is_some_and(str::is_empty) {
            return Err(Invalid::ExternalId);
        }
        self.validate_end()
    }

    /// 終わりの 3 欄の検査（ST41 / D2）。TZ の名前は IANA の一覧と照らさない
    /// （知らない名前の記録を断ると失う側に倒れる）。
    fn validate_end(&self) -> Result<(), Invalid> {
        match (
            self.end_time,
            self.end_tz_offset_min,
            self.end_tz_id.as_deref(),
        ) {
            (None, None, None) => Ok(()),
            // `chrono::FixedOffset` の上限。外れると読み出しで時刻に直せない
            (Some(_), Some(off), Some(tz))
                if (-1_439..=1_439).contains(&off) && !tz.is_empty() && !tz.contains('\0') =>
            {
                Ok(())
            }
            _ => Err(Invalid::EndTime),
        }
    }

    /// 終わりの時刻をマイクロ秒に切り捨てる（DB の `timestamptz` の精度。D7）。
    /// 比べる値と格納する値を 1 つにするため、受けた直後に置き換える。
    pub fn truncate_end_to_micros(&mut self) {
        self.end_time = self
            .end_time
            .map(|t| chrono::DateTime::from_timestamp_micros(t.timestamp_micros()).unwrap_or(t));
    }
}

/// 冪等キー。**原文と出来事の時刻とソースだけから作る** ——
/// 収集側が採番した id を混ぜると、再送のたびに別物になって重複が入る。
///
/// SHA-256 を使う（design D1）。`DefaultHasher` は std が版をまたぐ安定性を
/// 保証しておらず、**コンパイラを上げた日に全件が重複として二重に入る**。
///
/// 各項目は長さを前置してから混ぜる。前置しないと
/// `("ab", "c")` と `("a", "bc")` が同じ鍵になる。
///
/// **原文は受け取った文字列そのものを混ぜる**（design D16）—— 構造として解釈し直すと、
/// 保存する値（文字列）と鍵の入力（正規化された構造）がずれる。
/// 同じ内容でも表記が違えば別の鍵になるが、収集側の直列化は決まった形なので実害は無い。
pub fn content_hash(req: &IngestRequest) -> String {
    content_hash_of(&req.logical_source, req.event_time, &req.raw)
}

/// `content_hash` と同じ鍵を、要求の形を経ずに作る。
///
/// **サーバが自分で作る記録（滞在。ST16 / design D1）も同じ作り方で鍵を持つ** ——
/// 作り方が 2 つに割れると、同じ内容の行に別の鍵が立つ。
pub fn content_hash_of(
    logical_source: &str,
    event_time: chrono::DateTime<chrono::Utc>,
    raw: &str,
) -> String {
    use sha2::{Digest as _, Sha256};
    let mut h = Sha256::new();
    let mut field = |bytes: &[u8]| {
        h.update((bytes.len() as u64).to_be_bytes());
        h.update(bytes);
    };
    field(logical_source.as_bytes());
    field(&event_time.timestamp_micros().to_be_bytes());
    field(raw.as_bytes());
    format!("{:x}", h.finalize())
}

/// JSON に含まれる文字列を再帰的に Unicode NFC へ揃えた値を返す。
///
/// **`payload` にだけ使う。`raw` には決して使わない**（design D2 / FR-18）——
/// 原文のバイト列は一度変換すると二度と戻らない。
/// オブジェクトのキーも対象にする。検索・照合はキーにも当たるため。
pub fn to_nfc(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::String(s) => serde_json::Value::String(s.nfc().collect()),
        serde_json::Value::Array(a) => serde_json::Value::Array(a.iter().map(to_nfc).collect()),
        serde_json::Value::Object(o) => serde_json::Value::Object(
            o.iter()
                .map(|(k, v)| (k.nfc().collect::<String>(), to_nfc(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// 要求の部品の版を格納する値にする（D8）。空の文字列は「不明」（`None`）、U+0000 は取り除く。
pub(crate) fn normalize_component_version(version: Option<&str>) -> Option<String> {
    let version = version?.replace('\0', "");
    (!version.is_empty()).then_some(version)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn req(id: uuid::Uuid, raw: &str) -> IngestRequest {
        IngestRequest {
            contract_version: None,
            id,
            user_id: uuid::Uuid::nil(),
            logical_source: "test".into(),
            external_id: None,
            device_id: Some("device-1".into()),
            origin: "collected".into(),
            event_time: chrono::DateTime::from_timestamp(1_757_000_000, 0).unwrap(),
            tz_offset_min: 540,
            tz_id: "Asia/Tokyo".into(),
            schema_version: 1,
            unit_system: None,
            crs: None,
            source_updated_at: None,
            external_ref: None,
            raw: format!(r#"{{"v":"{raw}"}}"#),
            payload: serde_json::json!({}),
            end_time: None,
            end_tz_offset_min: None,
            end_tz_id: None,
            client_version: None,
        }
    }

    #[test]
    /// 同じ原文なら、収集側が採番した id が違っても同じ鍵になる
    fn same_raw_same_hash() {
        let a = content_hash(&req(uuid::Uuid::new_v4(), "x"));
        let b = content_hash(&req(uuid::Uuid::new_v4(), "x"));
        assert_eq!(a, b, "再送で重複が入る");
    }

    #[test]
    /// 原文が違えば別の鍵になる
    fn different_raw_different_hash() {
        let a = content_hash(&req(uuid::Uuid::nil(), "x"));
        let b = content_hash(&req(uuid::Uuid::nil(), "y"));
        assert_ne!(a, b);
    }

    #[test]
    /// **鍵が固定値である。** 既知の入力に対する期待値を直書きする ——
    /// これが無いと、鍵の作り方が変わって保存済みが全部ずれても誰も気付かない（tasks 1.3）。
    ///
    /// 期待値はこの実装の出力を写したものではなく、**別実装で独立に算出した**:
    /// ```text
    /// python3 -c 'import hashlib,struct
    /// h=hashlib.sha256()
    /// f=lambda b:(h.update(struct.pack(">Q",len(b))),h.update(b))
    /// f(b"test"); f(struct.pack(">q",1757000000*1000000)); f(b"{\"v\":\"x\"}")
    /// print(h.hexdigest())'
    /// ```
    /// 他言語から同じ鍵を再現できることの確認も兼ねる（design D1 のリスク欄）。
    fn hash_is_pinned() {
        assert_eq!(
            content_hash(&req(uuid::Uuid::nil(), "x")),
            "39d0ebc5c3c1d17a5deec93e03e60c3be02e5ddd741a2d5575b789c16ee15df1",
            "冪等キーの作り方が変わっている。保存済みの記録が全部ずれる"
        );
    }

    #[test]
    // Scenario: 部品の版を足しても内容の鍵は変わらない
    fn st49_hash_ignores_client_version() {
        let pinned = "39d0ebc5c3c1d17a5deec93e03e60c3be02e5ddd741a2d5575b789c16ee15df1";
        let mut with_version = req(uuid::Uuid::nil(), "x");
        with_version.client_version = Some("0.1.0+0123456789abcdef0123456789abcdef01234567".into());
        assert_eq!(
            content_hash(&with_version),
            content_hash(&req(uuid::Uuid::nil(), "x"))
        );
        assert_eq!(
            content_hash(&with_version),
            pinned,
            "部品の版が鍵に混ざった"
        );
    }

    #[test]
    // Scenario: 終わりつきの記録の内容ハッシュは、終わりを持たない同じ記録と同じ値になる
    fn st41_hash_with_end_is_pinned() {
        let pinned = "39d0ebc5c3c1d17a5deec93e03e60c3be02e5ddd741a2d5575b789c16ee15df1";
        let plain = req(uuid::Uuid::nil(), "x");
        assert_eq!(content_hash(&plain), pinned);
        // 終わりが 1 時間後のものと、始まりと同じもの（長さ 0）
        for end in [1_757_000_000 + 3_600, 1_757_000_000] {
            let mut with_end = req(uuid::Uuid::nil(), "x");
            with_end.end_time = chrono::DateTime::from_timestamp(end, 0);
            with_end.end_tz_offset_min = Some(540);
            with_end.end_tz_id = Some("Asia/Tokyo".into());
            assert_eq!(
                content_hash(&with_end),
                pinned,
                "終わりが鍵に混ざった: {end}"
            );
        }
    }

    #[test]
    /// 項目の境目が曖昧でない —— ソース名と原文の切れ目がずれても別の鍵になる
    fn field_boundaries_are_unambiguous() {
        let mut a = req(uuid::Uuid::nil(), "x");
        a.logical_source = "ab".into();
        let mut b = req(uuid::Uuid::nil(), "x");
        b.logical_source = "a".into();
        assert_ne!(content_hash(&a), content_hash(&b));
    }

    #[test]
    /// NFD の濁点が NFC になる（tasks 2.1）
    fn nfc_composes_dakuten() {
        // "が" を NFD（か + 濁点）で書いたもの
        let nfd = "\u{304B}\u{3099}";
        let out = to_nfc(&serde_json::json!({ "k": nfd }));
        assert_eq!(out["k"], serde_json::json!("\u{304C}"));
    }

    #[test]
    /// 入れ子の配列・オブジェクトとキーまで届く
    fn nfc_reaches_nested_and_keys() {
        let nfd = "\u{304B}\u{3099}";
        let out = to_nfc(&serde_json::json!({ nfd: [{ "inner": nfd }] }));
        assert_eq!(out["\u{304C}"][0]["inner"], serde_json::json!("\u{304C}"));
    }

    #[test]
    /// 文字列以外は素通しする
    fn nfc_leaves_non_strings() {
        let v = serde_json::json!({ "n": 1.5, "b": true, "z": null });
        assert_eq!(to_nfc(&v), v);
    }

    #[test]
    /// 単位系と座標系は省略できて、既定が入る（tasks 2.3）
    fn units_default_when_absent() {
        let r = req(uuid::Uuid::nil(), "x");
        assert_eq!(r.unit_system_or_default(), "si");
        assert_eq!(r.crs_or_default(), "EPSG:4326");
    }

    #[test]
    /// 指定した座標系はそのまま使われる（tasks 2.4）
    fn crs_is_taken_as_given() {
        let mut r = req(uuid::Uuid::nil(), "x");
        r.crs = Some("EPSG:6668".into());
        assert_eq!(r.crs_or_default(), "EPSG:6668");
    }

    #[test]
    /// 単位系と座標系を省いた JSON がそのまま解釈できる（既存の収集側を壊さない）
    fn units_are_optional_in_json() {
        let json = serde_json::json!({
            "id": uuid::Uuid::nil(), "user_id": uuid::Uuid::nil(),
            "logical_source": "test", "external_id": null, "device_id": null,
            "origin": "collected", "event_time": "2026-09-08T02:00:00Z",
            "tz_offset_min": 540, "tz_id": "Asia/Tokyo", "schema_version": 1,
            "raw": "{}", "payload": {}
        });
        let r: IngestRequest = serde_json::from_value(json).unwrap();
        assert_eq!(r.unit_system_or_default(), "si");
    }

    #[test]
    /// **ST03 が足した 2 欄は省略できる**（tasks 2.2）—— 既存の収集側を壊さない。
    /// 送れば解釈される。
    fn optional_new_fields_parse() {
        let base = serde_json::json!({
            "id": uuid::Uuid::nil(), "user_id": uuid::Uuid::nil(),
            "logical_source": "test", "external_id": null, "device_id": "d",
            "origin": "collected", "event_time": "2026-09-08T02:00:00Z",
            "tz_offset_min": 540, "tz_id": "Asia/Tokyo", "schema_version": 1,
            "raw": "{}", "payload": {}
        });
        let absent: IngestRequest = serde_json::from_value(base.clone()).unwrap();
        assert_eq!(absent.source_updated_at, None);
        assert_eq!(absent.external_ref, None);

        let mut given = base;
        given["source_updated_at"] = serde_json::json!("2026-05-02T00:00:00Z");
        given["external_ref"] = serde_json::json!("video-42");
        let parsed: IngestRequest = serde_json::from_value(given).unwrap();
        assert!(parsed.source_updated_at.is_some());
        assert_eq!(parsed.external_ref.as_deref(), Some("video-42"));
    }

    #[test]
    /// **空文字の識別子を格納の前に断る**（ST03 / R12）。空文字は NULL ではないので
    /// 部分索引 `event_dedup_ext` に載り、**2 件目で一意違反になって
    /// まとめ送り全体が 500 になる** —— ST01 が `device_id` で踏んだのと同型。
    fn empty_external_id_is_rejected() {
        let mut r = req(uuid::Uuid::nil(), "x");
        r.external_id = Some(String::new());
        assert_eq!(r.validate(), Err(Invalid::ExternalId), "空文字が通っている");
        r.external_id = Some("ext-1".into());
        assert_eq!(r.validate(), Ok(()));

        r.external_ref = Some(String::new());
        assert_eq!(
            r.validate(),
            Err(Invalid::ExternalId),
            "対象の識別子の空文字が通っている"
        );
    }

    #[test]
    /// 終わりの 3 欄の境界（ST41 / D2）: ±1,439 は通り ±1,440 は断る・空と U+0000 と一部だけは断る
    fn st41_ingest_validate_end_boundaries() {
        let mut r = req(uuid::Uuid::nil(), "x");
        let t = r.event_time;
        let end = |r: &mut IngestRequest, off: i32, tz: &str| {
            r.end_time = Some(t);
            r.end_tz_offset_min = Some(off);
            r.end_tz_id = Some(tz.into());
        };
        assert_eq!(r.validate(), Ok(()), "終わり無しは通る");
        for off in [1_439, -1_439, 0] {
            end(&mut r, off, "Mars/Olympus_Mons");
            assert_eq!(r.validate(), Ok(()), "{off}");
        }
        for off in [1_440, -1_440, i32::MAX, i32::MIN] {
            end(&mut r, off, "Asia/Tokyo");
            assert_eq!(r.validate(), Err(Invalid::EndTime), "{off}");
        }
        for tz in ["", "a\0b", "\0"] {
            end(&mut r, 540, tz);
            assert_eq!(r.validate(), Err(Invalid::EndTime), "{tz:?}");
        }
        end(&mut r, 540, "Asia/Tokyo");
        r.end_time = None;
        assert_eq!(r.validate(), Err(Invalid::EndTime), "時刻だけ欠ける");
        end(&mut r, 540, "Asia/Tokyo");
        r.end_tz_offset_min = None;
        assert_eq!(r.validate(), Err(Invalid::EndTime), "ずれだけ欠ける");
        end(&mut r, 540, "Asia/Tokyo");
        r.end_tz_id = None;
        assert_eq!(r.validate(), Err(Invalid::EndTime), "識別子だけ欠ける");
        r.end_time = Some(t);
        r.end_tz_offset_min = None;
        assert_eq!(r.validate(), Err(Invalid::EndTime), "時刻だけある");
    }

    #[test]
    /// **宣言を欠いたソースは断る側へ倒れる**（深掘り Q16 / Q18）。
    /// 列の `CHECK` が通常は守るが、倒す向きをコード側でも固定する。
    fn unknown_registry_value_falls_back_to_record() {
        assert_eq!(
            ExternalIdKind::from_registry("record"),
            ExternalIdKind::Record
        );
        assert_eq!(
            ExternalIdKind::from_registry("subject"),
            ExternalIdKind::Subject
        );
        assert_eq!(ExternalIdKind::from_registry("none"), ExternalIdKind::None);
        for odd in ["", "RECORD", "unknown"] {
            assert_eq!(
                ExternalIdKind::from_registry(odd),
                ExternalIdKind::Record,
                "{odd} が緩い側へ倒れている"
            );
        }
        assert!(ExternalIdKind::Record.deduplicates_by_external_id());
        assert!(!ExternalIdKind::Subject.deduplicates_by_external_id());
        assert!(!ExternalIdKind::None.deduplicates_by_external_id());
    }

    #[test]
    /// **原文は文字列でなければ受け取らない**（design D16 / tasks 9.2）——
    /// JSON の値として受けると、直列化のたびに並びと表記が正規化されて
    /// 「受け取ったまま」が成り立たなくなる。
    fn raw_must_be_a_string() {
        let mut json = serde_json::json!({
            "id": uuid::Uuid::nil(), "user_id": uuid::Uuid::nil(),
            "logical_source": "test", "external_id": null, "device_id": null,
            "origin": "collected", "event_time": "2026-09-08T02:00:00Z",
            "tz_offset_min": 540, "tz_id": "Asia/Tokyo", "schema_version": 1,
            "raw": "{}", "payload": {}
        });
        assert!(serde_json::from_value::<IngestRequest>(json.clone()).is_ok());
        json["raw"] = serde_json::json!({ "lat": 1 });
        assert!(
            serde_json::from_value::<IngestRequest>(json).is_err(),
            "オブジェクトの原文が通ってしまう（受け取った表記が失われる）"
        );
    }

    #[test]
    /// **鍵は原文の「文字列」に従い、構造には従わない**（design D16 / tasks 9.2）。
    ///
    /// これが逆向き（構造に従う）だと、保存する値（受け取った文字列）と
    /// 鍵の入力（正規化された構造）がずれ、**同じ行に別の鍵が立ちうる**。
    ///
    /// 期待値は実装の出力を写したものではなく、別実装で独立に算出した:
    /// ```text
    /// python3 -c 'import hashlib,struct
    /// h=hashlib.sha256()
    /// f=lambda b:(h.update(struct.pack(">Q",len(b))),h.update(b))
    /// f(b"test"); f(struct.pack(">q",1757000000*1000000)); f(b"{ \"v\" : \"x\" }")
    /// print(h.hexdigest())'
    /// ```
    fn hash_follows_text_not_structure() {
        let mut spaced = req(uuid::Uuid::nil(), "x");
        spaced.raw = r#"{ "v" : "x" }"#.into();
        assert_eq!(
            content_hash(&spaced),
            "738cb0caac2d95b8463218c2b3f40f3a857d308a73b03c2ef7421a141315accf",
            "原文を構造として解釈し直している（保存する値と鍵の入力がずれる）"
        );
        assert_ne!(
            content_hash(&spaced),
            content_hash(&req(uuid::Uuid::nil(), "x")),
            "表記の違う原文が同じ鍵になっている"
        );
    }

    #[test]
    /// 列挙にない由来は弾ける（tasks 2.5）。**3 分類すべてを通す** ——
    /// `collected` だけ見ていると `ORIGINS` を縮めても気付かない（review R19）
    fn origin_enum_is_closed() {
        let mut r = req(uuid::Uuid::nil(), "x");
        for known in ["collected", "authored", "derived"] {
            r.origin = known.into();
            assert!(r.origin_is_known(), "{known} が弾かれている");
        }
        for unknown in ["guessed", "Collected", "", "collected "] {
            r.origin = unknown.into();
            assert!(!r.origin_is_known(), "{unknown} が通っている");
        }
    }

    #[test]
    /// **DB へ届かせてはいけない原文を、格納の前に断る**（review R11 / R18）。
    ///
    /// PostgreSQL の `text` は U+0000 を格納できない。届くとまとめ送り全体が 500 になり、
    /// 収集側は本文を読めず 1 件も取り除けない —— **その 1 件が後続を永久に止める**。
    fn raw_that_cannot_be_stored_is_rejected() {
        let mut r = req(uuid::Uuid::nil(), "x");
        assert_eq!(r.validate(), Ok(()));

        r.raw = "{\"v\":\"\0\"}".into();
        assert_eq!(
            r.validate(),
            Err(Invalid::Raw),
            "NUL を含む原文が通っている"
        );

        r.raw = String::new();
        assert_eq!(r.validate(), Err(Invalid::Raw), "空の原文が通っている");
    }

    #[test]
    /// **空の原文は冪等キーを潰す。** 断らないと、同じ時刻の別々の記録が 1 行に畳まれ、
    /// 収集側には `duplicate: true`（＝受理）として返る —— 記録が正常応答の顔をして消える
    fn empty_raw_would_collapse_distinct_records() {
        let mut a = req(uuid::Uuid::nil(), "x");
        let mut b = req(uuid::Uuid::nil(), "y");
        a.raw = String::new();
        b.raw = String::new();
        assert_eq!(content_hash(&a), content_hash(&b), "前提が変わっている");
        assert_eq!(a.validate(), Err(Invalid::Raw), "だから断らねばならない");
    }

    #[test]
    /// 「収集した」記録には端末識別子が要る（spec「どの端末が生成したか」/ review R3）。
    /// **本人が書いた記録・派生させた記録には求めない** —— そこに端末は無い
    fn collected_records_require_a_device() {
        let mut r = req(uuid::Uuid::nil(), "x");
        r.device_id = None;
        assert_eq!(r.validate(), Err(Invalid::DeviceId));
        r.device_id = Some(String::new());
        assert_eq!(r.validate(), Err(Invalid::DeviceId), "空文字が通っている");

        for other in ["authored", "derived"] {
            r.origin = other.into();
            assert_eq!(r.validate(), Ok(()), "{other} に端末を求めている");
        }
    }

    #[test]
    /// 終わりの時刻はマイクロ秒に切り捨てる（DB の精度。比べる値と入れる値を 1 つにする。D7 / review/code.md R9）
    fn st41_ingest_truncate_end_to_micros() {
        let mut r = req(uuid::Uuid::nil(), "x");
        r.end_time = chrono::DateTime::from_timestamp(1_757_003_600, 123_456_789);
        r.truncate_end_to_micros();
        assert_eq!(
            r.end_time,
            chrono::DateTime::from_timestamp(1_757_003_600, 123_456_000),
            "ns の端数が残った（切り上げも誤り）"
        );

        // µs ちょうどの値は変わらない
        r.truncate_end_to_micros();
        assert_eq!(
            r.end_time,
            chrono::DateTime::from_timestamp(1_757_003_600, 123_456_000)
        );

        r.end_time = None;
        r.truncate_end_to_micros();
        assert_eq!(r.end_time, None);
    }
}
