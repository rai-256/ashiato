// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 全記録の書き出しの骨組み（ST33 / design D2 / D3 / D8 / D9）。
//!
//! 本体は「分類 → 列の突き合わせ → 写し（除く範囲を当てた表ごとの JSON Lines・説明書・目録）を
//! 合言葉で暗号化した zip として `.partial-….zip` に書く → `rename`」。台帳と前のファイルの片付けは `job`。
//! 試験が段ごとに失敗を差し込む口（`Hooks`）はここで持つ。
//!
//! 分類の正本は `CATALOG` の 1 つ。説明書の列の意味もここから引く（2 か所で持たない）。
//! 記録の値・合言葉・置き場のフルパスは、エラーの文言にもログにも載せない。

use std::collections::BTreeSet;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use std::time::Duration;

use zeroize::Zeroizing;

mod bloom;
mod doc;
mod dump;
mod excluded;
mod job;
mod ledger;
mod summary;

pub use bloom::Bloom;
pub use doc::*;
pub use dump::{format_time, Dumped};
pub use excluded::*;
pub use job::*;
pub use ledger::*;
pub use summary::*;

/// 合言葉の下限（Unicode の符号位置。C23。上げるのはよいが、下げるのは本人に返す）。
pub const MIN_PASSPHRASE_CHARS: usize = 12;

/// 合言葉。本体の引数にだけ渡し、どこにも置かない。`Debug` では伏せ、捨てるとき上書きする（Q9）。
pub struct Passphrase(Zeroizing<String>);

impl Passphrase {
    pub fn new(phrase: String) -> Self {
        Self(Zeroizing::new(phrase))
    }

    /// 既に `Zeroizing` に包んだ合言葉を受ける（口が本体から直に読んだもの。写しを作らない）。
    pub fn from_zeroizing(phrase: Zeroizing<String>) -> Self {
        Self(phrase)
    }

    /// 暗号化に渡すときだけ読む。
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Passphrase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Passphrase(..)")
    }
}

/// 失敗の種別。応答の `last_failure.kind`（design の GET /export）にそのまま出る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailKind {
    /// 分類の無い表・列がある（D8）。
    UnclassifiedTable,
    /// 読み出しに欠けた列がある（D9）。
    MissingColumn,
    Io,
    Db,
    /// 遅れて届いた位置の印を付ける段（D6）で失敗した。
    LateMark,
}

impl FailKind {
    pub const ALL: [Self; 5] = [
        Self::UnclassifiedTable,
        Self::MissingColumn,
        Self::Io,
        Self::Db,
        Self::LateMark,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnclassifiedTable => "unclassified_table",
            Self::MissingColumn => "missing_column",
            Self::Io => "io",
            Self::Db => "db",
            Self::LateMark => "late_mark",
        }
    }

    /// 台帳の `reason`（`ExportError` の `Display` = `<種別>: <理由>`）から種別を戻す。
    /// 書く側（`ledger::insert_failed` が `ExportError` から作る）と同じ形だけを読み、種別で始まらなければ `None`。
    pub fn of_reason(reason: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| {
            reason
                .strip_prefix(k.as_str())
                .is_some_and(|rest| rest.starts_with(':'))
        })
    }
}

/// 書き出しの失敗。`reason` は表・列・段の名前だけで、記録の値を含まない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportError {
    pub kind: FailKind,
    pub reason: String,
}

impl ExportError {
    pub fn new(kind: FailKind, reason: impl Into<String>) -> Self {
        Self {
            kind,
            reason: reason.into(),
        }
    }

    fn io(what: &str, e: &std::io::Error) -> Self {
        // パスを含む `Display` ではなく種別だけを書く（置き場のフルパスを出さない）。
        Self::new(FailKind::Io, format!("{what}: {:?}", e.kind()))
    }
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.kind.as_str(), self.reason)
    }
}

impl std::error::Error for ExportError {}

// ---------------------------------------------------------------------------
// 置き場の決め方（D3）
// ---------------------------------------------------------------------------

/// 置き場を決める。環境は引数で受ける（純関数）。
/// `ASHIATO_EXPORT_DIR` → `LOCALAPPDATA\ashiato\export` → `XDG_DATA_HOME/ashiato/export` → `HOME/.local/share/ashiato/export`。
/// 空の値は無いものとして扱う。どれも無ければ `None`。**ドキュメント・デスクトップの下を既定にしない**（C16）。
pub fn export_dir(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let get = |k: &str| env(k).filter(|v| !v.is_empty());
    if let Some(dir) = get("ASHIATO_EXPORT_DIR") {
        return Some(PathBuf::from(dir));
    }
    let app = |base: PathBuf| base.join("ashiato").join("export");
    if let Some(local) = get("LOCALAPPDATA") {
        return Some(app(PathBuf::from(local)));
    }
    if let Some(xdg) = get("XDG_DATA_HOME") {
        return Some(app(PathBuf::from(xdg)));
    }
    get("HOME").map(|home| app(PathBuf::from(home).join(".local").join("share")))
}

// ---------------------------------------------------------------------------
// 分類（D8）
// ---------------------------------------------------------------------------

/// 表の分類。
#[derive(Debug)]
pub enum Class {
    /// 書き出す表。`view` は読む元（`core.` の下の名前）、`excluded_columns` は出さない列、
    /// `columns` は出す列とその意味（説明書の列の説明になる）。
    Include {
        file: &'static str,
        view: &'static str,
        excluded_columns: &'static [&'static str],
        columns: &'static [(&'static str, &'static str)],
    },
    /// 書き出さない表。理由は説明書の「入らないもの」に使える文。
    Exclude { reason: &'static str },
}

const EVENT_COLUMNS: &[(&str, &str)] = &[
    ("id", "記録の識別子（収集側で振る）"),
    ("user_id", "利用者の識別子"),
    ("logical_source", "記録のソースの名前"),
    ("external_id", "外部サービス上の識別子"),
    ("device_id", "記録した端末"),
    ("origin", "由来（収集・取り込みなど）"),
    ("event_time", "出来事が起きた時刻（UTC）"),
    ("ingest_time", "このシステムに入った時刻（UTC）"),
    ("tz_offset_min", "出来事の時点の UTC からのずれ（分）"),
    ("tz_id", "出来事の時点のタイムゾーン識別子"),
    (
        "end_time",
        "出来事の終わりの時刻（UTC。幅のない出来事は空）",
    ),
    ("end_tz_offset_min", "終わりの時点の UTC からのずれ（分）"),
    ("end_tz_id", "終わりの時点のタイムゾーン識別子"),
    ("schema_version", "書かれた時点の記録の形の版"),
    (
        "collector_version",
        "今の中身を作った収集アプリの組み立ての印（収集アプリの申告。S-01 は確かめていない）",
    ),
    (
        "web_version",
        "今の中身を組んだ画面の組み立ての印（画面の申告。S-01 は確かめていない）",
    ),
    (
        "server_version",
        "今の中身を D-01 に書いた S-01 の組み立ての印（S-01 が自分で入れた）",
    ),
    (
        "contract_version",
        "収集アプリが記録を積んだ時の送信契約の版（スキーマ版とは別の番号。収集アプリ以外が書いた記録は空）",
    ),
    (
        "withheld_at",
        "どの衛星にも出さない印を付けた時刻（UTC。印が無ければ空）",
    ),
    (
        "withheld_by",
        "印の付き方（user: 1 件で付けた / user:span: 滞在の印で付いた。印が無ければ空）",
    ),
    ("unit_system", "単位系"),
    ("crs", "座標系"),
    ("sensitivity", "感度（大きいほど厳しい）"),
    ("content_hash", "内容のハッシュ（同じ内容の判定）"),
    ("raw", "収集側から届いた原文（逐語の文字列）"),
    ("payload", "解析済みの内容"),
    ("deleted_at", "論理削除の時刻"),
    ("deleted_by", "論理削除を行った主体"),
    ("source_updated_at", "元のサービスでの更新時刻（UTC）"),
    ("external_ref", "外部サービス上の参照"),
];

const EVENT_VERSION_COLUMNS: &[(&str, &str)] = &[
    ("id", "前の版の識別子"),
    ("event_id", "元の記録の識別子"),
    ("user_id", "利用者の識別子"),
    ("logical_source", "記録のソースの名前"),
    ("version_no", "版の番号"),
    ("event_time", "出来事が起きた時刻（UTC）"),
    ("content_hash", "内容のハッシュ"),
    ("raw", "その版の原文（逐語の文字列）"),
    ("payload", "その版の解析済みの内容"),
    ("source_updated_at", "元のサービスでの更新時刻（UTC）"),
    ("external_ref", "外部サービス上の参照"),
    ("superseded_at", "次の版に置き換わった時刻（UTC）"),
    ("tz_offset_min", "出来事の時点の UTC からのずれ（分）"),
    ("tz_id", "出来事の時点のタイムゾーン識別子"),
    (
        "end_time",
        "出来事の終わりの時刻（UTC。幅のない出来事は空）",
    ),
    ("end_tz_offset_min", "終わりの時点の UTC からのずれ（分）"),
    ("end_tz_id", "終わりの時点のタイムゾーン識別子"),
    ("schema_version", "書かれた時点の記録の形の版"),
    (
        "collector_version",
        "その版の中身を作った収集アプリの組み立ての印（収集アプリの申告。S-01 は確かめていない）",
    ),
    (
        "web_version",
        "その版の中身を組んだ画面の組み立ての印（画面の申告。S-01 は確かめていない）",
    ),
    (
        "server_version",
        "その版の中身を D-01 に書いた S-01 の組み立ての印（S-01 が自分で入れた）",
    ),
    (
        "contract_version",
        "収集アプリが記録を積んだ時の送信契約の版（スキーマ版とは別の番号。収集アプリ以外が書いた記録は空）",
    ),
    ("unit_system", "単位系"),
    ("crs", "座標系"),
];

/// 論理ソースの列は読み出し `core.source_export`（移行 `202612031300_source_export_view`）が名指しで出す。
/// ここに列を足すときは、その読み出しを作り直す版も足す（無ければ `missing_view_columns` が落とす。R9）。
const SOURCE_COLUMNS: &[(&str, &str)] = &[
    ("logical_source", "ソースの名前"),
    ("display_name", "表示名"),
    ("expected_gap_sec", "想定される最大の無通信間隔（秒）"),
    ("registered_at", "登録した時刻（UTC）"),
    ("user_id", "利用者の識別子"),
    ("collection_started_on", "収集を始めた日"),
    ("retired_on", "収集をやめた日"),
    ("succeeds", "引き継ぎ元のソース"),
    ("kind_id", "ソースが属する種類の番号（種類の表の番号）"),
    ("kind", "ソースが属する種類の名前"),
    ("external_id_kind", "外部の識別子の種類"),
    ("outage_target", "収集の途切れを判定する対象か"),
    (
        "alert_after_days",
        "途切れを知らせるまでの日数（空なら想定される最大の無通信間隔の 3 倍）",
    ),
    ("started_on_from", "収集を始めた日を借りる先のソース"),
    ("acquisition", "取り方（端末・PC・書庫・サーバ・定期取得）"),
    ("fetch_trigger", "取得の契機"),
    (
        "fetch_interval_sec",
        "取得の間隔（秒。契機が間隔ごとのときだけ）",
    ),
    (
        "started_on_basis",
        "収集を始めた日を何から決めるか（record: 記録 / heartbeat: 生存信号）",
    ),
];

const ATTRIBUTE_KIND_COLUMNS: &[(&str, &str)] = &[
    ("id", "属性の種類の識別子"),
    ("seq", "作った順の番号"),
    ("user_id", "利用者の識別子"),
    ("created_at", "作った時刻（UTC）"),
];

/// 場所の器（ST21）。座標も名前も持たない —— 場所の名前と座標は場所の記録（`events.jsonl` の `s01-place`）にある。
const PLACE_COLUMNS: &[(&str, &str)] = &[
    ("id", "場所の識別子（場所の記録が指す）"),
    ("seq", "作った順の番号"),
    ("user_id", "利用者の識別子"),
    ("created_at", "作った時刻（UTC）"),
];

/// 主観の記録の紐づけ先の種類の登録簿（ST17）。主観の記録そのものは `events.jsonl` の `s01-feeling` にある。
const FEELING_TARGET_KIND_COLUMNS: &[(&str, &str)] = &[
    ("kind", "紐づけ先の種類の名前（主観の記録の `target.kind`）"),
    ("label", "表示名"),
    ("created_at", "登録した時刻（UTC）"),
];

/// 主観の記録を促す通知の時刻（ST17）。追記のみで、利用者ごとに `id` が最大の行がいまの時刻。
const FEELING_REMINDER_COLUMNS: &[(&str, &str)] = &[
    ("id", "通知の時刻の識別子（大きいほど新しい）"),
    ("user_id", "利用者の識別子"),
    ("at", "通知を出す時刻（時:分:秒。日付と時差は持たない）"),
    ("created_at", "決めた時刻（UTC）"),
    (
        "server_version",
        "今の中身を D-01 に書いた S-01 の組み立ての印（S-01 が自分で入れた）",
    ),
];

const ATTRIBUTE_KIND_NAME_COLUMNS: &[(&str, &str)] = &[
    ("id", "名前の識別子"),
    ("kind_id", "属性の種類の識別子"),
    ("user_id", "利用者の識別子"),
    ("name", "属性の名前"),
    ("created_at", "付けた時刻（UTC）"),
    (
        "server_version",
        "今の中身を D-01 に書いた S-01 の組み立ての印（S-01 が自分で入れた）",
    ),
];

const STAY_CRITERIA_COLUMNS: &[(&str, &str)] = &[
    ("id", "滞在の基準の識別子"),
    ("user_id", "利用者の識別子"),
    ("radius_m", "同じ場所とみなす半径（m）"),
    ("min_minutes", "滞在とみなす最短の時間（分）"),
    ("gap_minutes", "同じ滞在とつなぐ最大の空き（分）"),
    ("sources", "滞在の材料にするソース"),
    ("created_at", "基準を決めた時刻（UTC）"),
    (
        "server_version",
        "今の中身を D-01 に書いた S-01 の組み立ての印（S-01 が自分で入れた）",
    ),
];

const HEARTBEAT_COLUMNS: &[(&str, &str)] = &[
    ("id", "稼働の信号の識別子"),
    ("user_id", "利用者の識別子"),
    ("logical_source", "ソースの名前"),
    ("device_id", "信号を出した端末"),
    ("emitted_at", "収集側が信号を作った時刻（UTC）"),
    ("received_at", "受け取った時刻（UTC）"),
    ("capturable", "取得できる状態だったか"),
    ("blockers", "満たされていなかったもの"),
    (
        "network",
        "送る契機の時点で接続があったか（空なら分からない）",
    ),
    (
        "collector_version",
        "信号を積んだ時に動いていた収集アプリの申告（空なら申告なし）",
    ),
    (
        "unsent_records",
        "そのソースの未送信の記録の件数（空なら分からない。0 は未送信なし）",
    ),
    (
        "unsent_oldest_enqueued_at",
        "未送信の記録のうち積んだ時刻が分かるものの最も古い積んだ時刻（UTC。空なら無い、または分からない）",
    ),
];

const UPDATE_HISTORY_COLUMNS: &[(&str, &str)] = &[
    ("seq", "書いた順の番号（時計は戻りうるので、並びはこれで決める）"),
    ("at", "行を書いた時刻（UTC）"),
    ("component", "版が変わった部品（S-01）"),
    ("via", "書いた経路（migrate: 移行の道具 / startup: 起動）"),
    ("from_version", "前の版（空なら記録の始まり）"),
    ("to_version", "今の版"),
    (
        "outcome",
        "移行の結果（attempted: 試み / applied: 当てた / nothing_to_apply: 当てる版無し / failed: 落ちた / backup_failed: 退避の失敗）",
    ),
    ("applied_versions", "当てた移行の版の名前"),
    ("failed_version", "落ちた移行の版の名前（落ちていなければ空）"),
    ("sqlstate", "落ちた理由の SQLSTATE（落ちていなければ空）"),
];

/// 更新の履歴のファイルの名前（ST51）。目録の分類・説明書の説明・並べ方はこの定数で引く（名前を 1 か所で持つ）。
pub const UPDATE_HISTORY_FILE: &str = "update_history.jsonl";
/// 収集アプリの版の変化のファイルの名前（ST51）。同上。
pub const COLLECTOR_VERSION_CHANGES_FILE: &str = "collector_version_changes.jsonl";

/// 表ではない読み口のファイル（ビュー）。表の分類の走査（`CATALOG`）には載らず、写しの取引の中で読む（ST51 / D11）。
#[derive(Debug)]
pub struct ViewFile {
    pub file: &'static str,
    pub view: &'static str,
    pub columns: &'static [(&'static str, &'static str)],
}

pub const VIEW_FILES: &[ViewFile] = &[ViewFile {
    file: COLLECTOR_VERSION_CHANGES_FILE,
    view: "collector_version_change",
    columns: COLLECTOR_VERSION_CHANGE_COLUMNS,
}];

const COLLECTOR_VERSION_CHANGE_COLUMNS: &[(&str, &str)] = &[
    ("user_id", "利用者の識別子"),
    ("device_id", "信号を出した端末（空なら端末の無い信号）"),
    ("component", "収集アプリの部品（C-01: 携帯 / C-02: PC）"),
    ("from_version", "前の版"),
    ("to_version", "今の版"),
    ("emitted_at", "版が変わった信号を収集側が作った時刻（UTC）"),
    ("received_at", "その信号を受け取った時刻（UTC）"),
    ("logical_source", "その信号のソースの名前"),
];

const COVERAGE_SPAN_COLUMNS: &[(&str, &str)] = &[
    ("id", "区間の識別子"),
    ("user_id", "利用者の識別子"),
    ("logical_source", "ソースの名前"),
    ("kind", "区間の種類"),
    ("started_at", "始まりの時刻（UTC）"),
    ("ended_at", "終わりの時刻（UTC。空なら続いている）"),
    ("event_count", "破棄した件数"),
    ("note", "注記"),
];

const DROP_REPORT_COLUMNS: &[(&str, &str)] = &[
    ("id", "破棄の報告の識別子"),
    ("user_id", "利用者の識別子"),
    ("logical_source", "ソースの名前"),
    ("device_id", "捨てた端末"),
    ("reason", "捨てた理由"),
    ("range_start", "捨てた記録の最初の時刻（UTC）"),
    ("range_end", "捨てた記録の終わりの時刻（UTC。含まない）"),
    ("count", "捨てた件数"),
    ("created_at", "端末が報告を作った時刻（UTC）"),
    ("received_at", "受け取った時刻（UTC）"),
    ("content_hash", "内容のハッシュ"),
    ("raw", "報告の原文（逐語の文字列）"),
    (
        "collector_version",
        "今の中身を作った収集アプリの組み立ての印（収集アプリの申告。S-01 は確かめていない）",
    ),
    (
        "server_version",
        "今の中身を D-01 に書いた S-01 の組み立ての印（S-01 が自分で入れた）",
    ),
];

/// 衛星の登録簿（ST29）。外した衛星の行も出す（行は消さない）。資格情報の表は出さない。
const SATELLITE_COLUMNS: &[(&str, &str)] = &[
    ("id", "衛星の番号（uuid）"),
    ("identifier", "衛星の識別子の文字列（逆ドメイン形）"),
    ("name", "衛星の名前"),
    ("builtin", "最初から登録されている衛星か"),
    ("registered_at", "登録した時刻（UTC）"),
    ("removed_at", "外した時刻（UTC。空なら外していない）"),
];

/// 種類の登録簿（ST38）。論理ソースの `kind_id` はこの `id` を指す。
const DATA_KIND_COLUMNS: &[(&str, &str)] = &[
    ("id", "種類の番号（論理ソースの種類の列・宣言・承認が指す）"),
    ("name", "種類の名前（衛星向けの契約の版 1 に固まる）"),
    ("display_name", "表示名"),
    (
        "field_only",
        "欄だけの種類か（論理ソースの種類にはできない。写真の位置など）",
    ),
    (
        "user_id",
        "利用者の識別子（本人が足した種類も、最初からある種類も今の利用者の値）",
    ),
    ("created_at", "登録した時刻（UTC）"),
];

/// 種類をまたぐ欄の表（ST38）。ある論理ソースのこの欄は、この種類（欄の種類）としても数える。
const KIND_FIELD_COLUMNS: &[(&str, &str)] = &[
    ("id", "欄の識別子"),
    ("user_id", "利用者の識別子"),
    (
        "source_pattern",
        "論理ソースの名前の型（末尾の * で前方一致）",
    ),
    ("part", "欄がある側（parsed: 解析済みの内容 / raw: 原文）"),
    ("path", "欄の位置（入れ子は . でつなぐ）"),
    ("field_kind_id", "欄の種類の番号（種類の表の番号）"),
];

/// 衛星の宣言（ST38）。追記のみで、行は消えない。生きた宣言は `withdrawn_at` が空の行。
const SATELLITE_DECLARATION_COLUMNS: &[(&str, &str)] = &[
    ("id", "宣言の識別子"),
    ("user_id", "利用者の識別子"),
    ("satellite_id", "宣言した衛星の番号"),
    ("kind_id", "宣言した種類の番号（種類の表の番号）"),
    ("direction", "向き（read: 読む / write: 書く）"),
    (
        "origin",
        "書くときの由来（collected / authored / derived。読むときは空）",
    ),
    ("declared_at", "宣言した時刻（UTC）"),
    ("withdrawn_at", "宣言をやめた時刻（UTC。空なら生きている）"),
    (
        "withdrawn_reason",
        "やめた理由（undeclared: 宣言から消えた / removed: 衛星を外した）",
    ),
    (
        "dismissed_at",
        "承認待ちを見送った時刻（UTC。空なら見送っていない）",
    ),
];

/// 衛星が読んだ記録の台帳のリクエストの行（ST45 / design D18（仮）・D20）。追記のみで、1 リクエスト 1 行。
const SATELLITE_READ_REQUEST_COLUMNS: &[(&str, &str)] = &[
    ("seq", "書いた順の番号"),
    ("user_id", "利用者の識別子"),
    ("at", "リクエストを受けた時刻（UTC）"),
    ("satellite_id", "読んだ衛星の番号"),
    ("credential_id", "使った資格情報の番号"),
    ("kind_id", "リクエストした種類の番号（種類の名前に当たったときだけ）"),
    ("period_from", "期間の始まり（UTC。読めたときだけ）"),
    ("period_to", "期間の終わり（UTC。読めたときだけ）"),
    ("after_time", "カーソルの位置の出来事の時刻（UTC。読めたときだけ）"),
    ("after_id", "カーソルの位置の記録の識別子（読めたときだけ）"),
    (
        "result",
        "結果（ok・invalid_query・unknown_kind・field_only_kind・not_approved・invalid_cursor・internal）",
    ),
    ("returned", "返した件数（記録を読むエンドポイントは記録の数、滞在の場所は滞在の数、場所ごとの期間は場所の数）"),
    ("server_version", "サーバの版"),
    (
        "endpoint",
        "読んだエンドポイント（/satellite/v1/records・/satellite/v1/stay-places・/satellite/v1/place-periods）",
    ),
    (
        "kinds",
        "このリクエストが参照した種類の番号の一覧（記録を読むエンドポイントはリクエストした種類、導いた結果のエンドポイントは stay と place。断った行も同じで、記録を使ったかは記録の行の role で見る。空なら種類が読めなかった。記録を読むエンドポイントの古い行は値なしで、kind_id と同じ）",
    ),
];

/// 衛星が読んだ記録の台帳の記録の行（ST45 / design D18（仮）・D20、CH38 の role）。追記のみで、返したか計算に使った記録 1 件につき 1 行。
const SATELLITE_READ_RECORD_COLUMNS: &[(&str, &str)] = &[
    ("request_seq", "リクエストの行の番号"),
    ("user_id", "利用者の識別子"),
    (
        "ord",
        "リクエストの中の順（returned の行はレスポンスの中の順、used の行は計算に使った記録を集めた順）",
    ),
    ("event_id", "返したか計算に使った記録の識別子"),
    ("content_hash", "返したか計算に使った記録の内容ハッシュ"),
    (
        "repr_sha256",
        "記録の表現のバイト列の SHA-256（16 進。returned の行は返したバイト列、used の行は計算に使った記録を同じ形でバイト列にしたもの）",
    ),
    ("removed", "除いた欄の一覧（場所と理由）"),
    (
        "role",
        "役割（returned: 返した記録 / used: 計算に使った記録）",
    ),
];

/// 衛星の承認（ST38）。追記のみで、行は消えない。生きた承認は `revoked_at` が空の行。
const SATELLITE_APPROVAL_COLUMNS: &[(&str, &str)] = &[
    ("id", "承認の識別子"),
    ("user_id", "利用者の識別子"),
    ("satellite_id", "承認した衛星の番号"),
    ("kind_id", "承認した種類の番号（種類の表の番号）"),
    ("direction", "向き（read: 読む / write: 書く）"),
    ("granted_at", "承認した時刻（UTC）"),
    ("initial", "最初の承認（移行が入れたもの）か"),
    ("revoked_at", "取り消した時刻（UTC。空なら生きている）"),
    (
        "revoked_reason",
        "取り消した理由（person: 本人 / undeclared: 宣言から消えた / removed: 衛星を外した）",
    ),
];

const DROP_REPORT_HOUR_COLUMNS: &[(&str, &str)] = &[
    ("report_id", "破棄の報告の識別子"),
    ("hour", "時（UTC）"),
    ("count", "その時に捨てた件数"),
];

/// 書き出しの分類の正本（D8）。core の**すべての表**を `Include` か `Exclude` に分ける。
/// 後から表や列を足す Story は、ここに足さないと書き出しのテストが落ちる（黙って入る・落ちるを止める）。
pub const CATALOG: &[(&str, Class)] = &[
    (
        "event",
        Class::Include {
            file: "events.jsonl",
            view: "event_live",
            excluded_columns: &[],
            columns: EVENT_COLUMNS,
        },
    ),
    (
        "event_version",
        Class::Include {
            file: "event_versions.jsonl",
            view: "event_version_live",
            excluded_columns: &["txid"],
            columns: EVENT_VERSION_COLUMNS,
        },
    ),
    (
        "source",
        Class::Include {
            file: "sources.jsonl",
            view: "source_export",
            excluded_columns: &[],
            columns: SOURCE_COLUMNS,
        },
    ),
    (
        "attribute_kind",
        Class::Include {
            file: "attribute_kinds.jsonl",
            view: "attribute_kind",
            excluded_columns: &[],
            columns: ATTRIBUTE_KIND_COLUMNS,
        },
    ),
    (
        "attribute_kind_name",
        Class::Include {
            file: "attribute_kind_names.jsonl",
            view: "attribute_kind_name",
            excluded_columns: &[],
            columns: ATTRIBUTE_KIND_NAME_COLUMNS,
        },
    ),
    (
        "place",
        Class::Include {
            file: "places.jsonl",
            view: "place",
            excluded_columns: &[],
            columns: PLACE_COLUMNS,
        },
    ),
    (
        "feeling_target_kind",
        Class::Include {
            file: "feeling_target_kinds.jsonl",
            view: "feeling_target_kind",
            excluded_columns: &[],
            columns: FEELING_TARGET_KIND_COLUMNS,
        },
    ),
    (
        "feeling_reminder",
        Class::Include {
            file: "feeling_reminders.jsonl",
            view: "feeling_reminder",
            excluded_columns: &[],
            columns: FEELING_REMINDER_COLUMNS,
        },
    ),
    (
        "stay_criteria",
        Class::Include {
            file: "stay_criteria.jsonl",
            view: "stay_criteria",
            excluded_columns: &[],
            columns: STAY_CRITERIA_COLUMNS,
        },
    ),
    (
        "heartbeat",
        Class::Include {
            file: "heartbeats.jsonl",
            view: "heartbeat",
            excluded_columns: &["attempts", "successes", "raw", "content_hash"],
            columns: HEARTBEAT_COLUMNS,
        },
    ),
    (
        "coverage_span",
        Class::Include {
            file: "coverage_spans.jsonl",
            view: "coverage_span",
            excluded_columns: &[],
            columns: COVERAGE_SPAN_COLUMNS,
        },
    ),
    (
        "drop_report",
        Class::Include {
            file: "drop_reports.jsonl",
            view: "drop_report",
            excluded_columns: &[],
            columns: DROP_REPORT_COLUMNS,
        },
    ),
    (
        "drop_report_hour",
        Class::Include {
            file: "drop_report_hours.jsonl",
            view: "drop_report_hour",
            excluded_columns: &[],
            columns: DROP_REPORT_HOUR_COLUMNS,
        },
    ),
    (
        "satellite",
        Class::Include {
            file: "satellites.jsonl",
            view: "satellite",
            excluded_columns: &[],
            columns: SATELLITE_COLUMNS,
        },
    ),
    (
        "update_history",
        Class::Include {
            file: UPDATE_HISTORY_FILE,
            view: "update_history",
            excluded_columns: &[],
            columns: UPDATE_HISTORY_COLUMNS,
        },
    ),
    (
        "data_kind",
        Class::Include {
            file: "kinds.jsonl",
            view: "data_kind",
            excluded_columns: &[],
            columns: DATA_KIND_COLUMNS,
        },
    ),
    (
        "kind_field",
        Class::Include {
            file: "kind_fields.jsonl",
            view: "kind_field",
            excluded_columns: &[],
            columns: KIND_FIELD_COLUMNS,
        },
    ),
    (
        "satellite_declaration",
        Class::Include {
            file: "satellite_declarations.jsonl",
            view: "satellite_declaration",
            excluded_columns: &[],
            columns: SATELLITE_DECLARATION_COLUMNS,
        },
    ),
    (
        "satellite_approval",
        Class::Include {
            file: "satellite_approvals.jsonl",
            view: "satellite_approval",
            excluded_columns: &[],
            columns: SATELLITE_APPROVAL_COLUMNS,
        },
    ),
    (
        "satellite_read_request",
        Class::Include {
            file: "satellite_read_requests.jsonl",
            view: "satellite_read_request",
            excluded_columns: &[],
            columns: SATELLITE_READ_REQUEST_COLUMNS,
        },
    ),
    (
        "satellite_read_record",
        Class::Include {
            file: "satellite_read_records.jsonl",
            view: "satellite_read_record",
            excluded_columns: &[],
            columns: SATELLITE_READ_RECORD_COLUMNS,
        },
    ),
    (
        "initial_approval_applied",
        Class::Exclude {
            reason: "最初の承認を入れた印（内部の記録）",
        },
    ),
    (
        "satellite_credential",
        Class::Exclude {
            reason: "衛星の資格情報（値のハッシュ）",
        },
    ),
    (
        "coverage",
        Class::Exclude {
            reason: "稼働状況の導出（削除済みの記録も数えているため）",
        },
    ),
    (
        "outage_ledger",
        Class::Exclude {
            reason: "収集の途切れの判定と通知の台帳（稼働の信号からの導出）",
        },
    ),
    (
        "server_alert_ledger",
        Class::Exclude {
            reason: "サーバの異常の台帳（導出と届けたことの事実。途切れの台帳と同じ扱い）",
        },
    ),
    (
        "withhold_ledger",
        Class::Exclude {
            reason: "出さない印の台帳（印の付け外しの経緯。内部の記録）",
        },
    ),
    (
        "withhold_span",
        Class::Exclude {
            reason: "出さない印の台帳（滞在の印の時間帯。内部の記録）",
        },
    ),
    (
        "erasure_ledger",
        Class::Exclude {
            reason: "消したことの台帳（痕跡を残さない）",
        },
    ),
    (
        "deletion_ledger",
        Class::Exclude {
            reason: "消したことの台帳（痕跡を残さない）",
        },
    ),
    (
        "erasure_operation",
        Class::Exclude {
            reason: "消したことの台帳（痕跡を残さない）",
        },
    ),
    (
        "erasure_span",
        Class::Exclude {
            reason: "消したことの台帳（痕跡を残さない）",
        },
    ),
    (
        "purge_compaction",
        Class::Exclude {
            reason: "書き直しの運用の記録（記録の値を持たない）",
        },
    ),
    (
        "export_ledger",
        Class::Exclude {
            reason: "書き出しの台帳（内部の記録）",
        },
    ),
    (
        "media_original",
        Class::Exclude {
            reason: "画像の原本の受け取りの台帳（原本のファイルは書き出しに入らない。ST09）",
        },
    ),
    (
        "media_missing",
        Class::Exclude {
            reason: "原本の欠けの台帳（内部の記録。ST09）",
        },
    ),
    (
        "rejected_item",
        Class::Exclude {
            reason: "受け付けると消える拒否の一時の控え",
        },
    ),
    (
        "pause_op",
        Class::Exclude {
            reason: "収集を止める操作の経緯（止めた時間そのものは coverage_spans.jsonl に入る）",
        },
    ),
    (
        "pause_skipped_original",
        Class::Exclude {
            reason: "止めた時間の原本を送り続けさせないための控え（内部の記録）",
        },
    ),
    (
        "text_extraction",
        Class::Exclude {
            reason: "文字抽出の結果の表（ST35 が書き出しの形を決めるまで入れない。ST09）",
        },
    ),
    (
        "access_log",
        Class::Exclude {
            reason: "読み出しの記録（内部の記録）",
        },
    ),
    (
        "web_session",
        Class::Exclude {
            reason: "画面のログインの状態（内部の記録）",
        },
    ),
    (
        "stay_absorbed",
        Class::Exclude {
            reason: "滞在の導出の内部の表",
        },
    ),
    ("archive_ledger", ARCHIVE_INTERNAL),
    ("archive_ledger_source", ARCHIVE_INTERNAL),
    ("archive_file", ARCHIVE_INTERNAL),
    ("archive_shape_confirmation", ARCHIVE_INTERNAL),
    ("archive_sighting", ARCHIVE_INTERNAL),
    ("archive_scan_counter", ARCHIVE_INTERNAL),
    ("archive_pending_shape", ARCHIVE_INTERNAL),
    ("archive_reread_failure", ARCHIVE_INTERNAL),
];

/// 書庫の取り込みの内部の表。書庫から入れた記録は `event` にあり、写しのファイルは DB の外にある（C6）。
const ARCHIVE_INTERNAL: Class = Class::Exclude {
    reason: "書庫の取り込みの内部の表（入れた記録は event にある）",
};

/// 表の分類を引く。
pub fn class_of(table: &str) -> Option<&'static Class> {
    CATALOG.iter().find(|(n, _)| *n == table).map(|(_, c)| c)
}

// ---------------------------------------------------------------------------
// 一覧（information_schema）と突き合わせ（D8 / D9）
// ---------------------------------------------------------------------------

/// `core` の表と列の一覧。分類の段に渡す差し替え口の対象。
/// `columns` は表とビューの両方の `(名前, 列)`（ビューの列は D9 の突き合わせに使う）。
#[derive(Debug, Clone, Default)]
pub struct Inventory {
    /// BASE TABLE の名前。
    pub tables: Vec<String>,
    pub columns: Vec<(String, String)>,
}

/// 分類の無いもの。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unclassified {
    Table(String),
    Column { table: String, column: String },
}

impl std::fmt::Display for Unclassified {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Table(t) => write!(f, "表 {t}"),
            Self::Column { table, column } => write!(f, "列 {table}.{column}"),
        }
    }
}

/// `core` の表と列を読む。分類と突き合わせの両方が同じ一覧を使う（同じトランザクションで読む）。
pub async fn read_inventory(pool: &sqlx::PgPool) -> Result<Inventory, ExportError> {
    let mut conn = pool
        .acquire()
        .await
        .map_err(|e| ExportError::new(FailKind::Db, format!("一覧を読めない: {e}")))?;
    read_inventory_in(&mut conn).await
}

/// 渡された接続（写しのトランザクションなど）で読む。
async fn read_inventory_in(conn: &mut sqlx::PgConnection) -> Result<Inventory, ExportError> {
    let db = |e: sqlx::Error| ExportError::new(FailKind::Db, format!("一覧を読めない: {e}"));
    let tables: Vec<(String,)> = sqlx::query_as(
        "SELECT table_name::text FROM information_schema.tables
          WHERE table_schema = 'core' AND table_type = 'BASE TABLE'
          ORDER BY table_name",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    let columns: Vec<(String, String)> = sqlx::query_as(
        "SELECT table_name::text, column_name::text FROM information_schema.columns
          WHERE table_schema = 'core'
          ORDER BY table_name, ordinal_position",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(db)?;
    Ok(Inventory {
        tables: tables.into_iter().map(|(t,)| t).collect(),
        columns,
    })
}

/// 分類の無い表と、`Include` の表で出すとも出さないとも決まっていない列を返す。
pub fn unclassified(inv: &Inventory) -> Vec<Unclassified> {
    let mut out: Vec<Unclassified> = inv
        .tables
        .iter()
        .filter(|t| class_of(t).is_none())
        .map(|t| Unclassified::Table(t.clone()))
        .collect();
    for (table, column) in &inv.columns {
        if let Some(Class::Include {
            excluded_columns,
            columns,
            ..
        }) = class_of(table)
        {
            let known = columns.iter().any(|(n, _)| n == column)
                || excluded_columns.contains(&column.as_str());
            if !known {
                out.push(Unclassified::Column {
                    table: table.clone(),
                    column: column.clone(),
                });
            }
        }
    }
    out
}

/// 出すと決めた列のうち、読み出し（`view`）に無いもの `(view, column)`（D9）。
pub fn missing_view_columns(inv: &Inventory) -> Vec<(String, String)> {
    let have: BTreeSet<(&str, &str)> = inv
        .columns
        .iter()
        .map(|(t, c)| (t.as_str(), c.as_str()))
        .collect();
    let mut out = Vec::new();
    let views = CATALOG
        .iter()
        .filter_map(|(_, c)| match c {
            Class::Include { view, columns, .. } => Some((*view, *columns)),
            Class::Exclude { .. } => None,
        })
        .chain(VIEW_FILES.iter().map(|v| (v.view, v.columns)));
    for (view, columns) in views {
        for (name, _) in columns {
            if !have.contains(&(view, *name)) {
                out.push((view.to_string(), (*name).to_string()));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 設定と差し替え口（D2）
// ---------------------------------------------------------------------------

/// 本体の段。後の Task が段を足す。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// 台帳の始まりの行を書く（D10。`POST /export` の求めの中。R22）。
    Start,
    /// 表と列の分類（D8）。
    Catalog,
    /// 列の突き合わせ（D9）。
    Columns,
    /// zip を作って `rename` する。
    Write,
    /// zip の項目（ファイル）を 1 つ書き始める。項目ごとに `fail` だけを呼ぶ（`around` は呼ばない）。
    /// 写しを流している途中（`.partial-…` に書きかけ）の失敗を差し込むのに使う。
    Item,
    /// 書き終えたファイルの大きさと SHA-256 を取る（台帳の終わりの行の `bytes` / `digest`。D16）。
    Measure,
    /// 遅れて届いた位置の印（D6）。写しの前。
    LateMark,
    /// 台帳の終わりの行を書く（D10）。
    Finish,
    /// 前の書き出しのファイルを消す（D16）。
    DeletePrevious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Before,
    After,
}

/// 段の前後で呼ぶ関数が返す future。
pub type HookFuture = Pin<Box<dyn Future<Output = ()> + Send>>;

type InventoryHook = Arc<dyn Fn(&mut Inventory) + Send + Sync>;
type AroundHook = Arc<dyn Fn(Stage, Phase) -> HookFuture + Send + Sync>;
type FailHook = Arc<dyn Fn(Stage) -> Option<ExportError> + Send + Sync>;
type FileHook = Arc<dyn Fn(&'static str) -> HookFuture + Send + Sync>;
type HaltHook = Arc<dyn Fn(Stage) -> bool + Send + Sync>;

/// 段ごとの差し替え口（`StayRebuilder::from_fn` と同じ考え方）。
/// 表の権限を剥がす・名前を変えるやり方で失敗させない（共有の開発 DB を壊すため）。
#[derive(Clone)]
pub struct Hooks {
    inventory: InventoryHook,
    around: AroundHook,
    fail: FailHook,
    before_file: FileHook,
    halt: HaltHook,
}

impl Hooks {
    /// 何もしない（本番）。
    pub fn none() -> Self {
        Self {
            inventory: Arc::new(|_| {}),
            around: Arc::new(|_, _| Box::pin(async {})),
            fail: Arc::new(|_| None),
            before_file: Arc::new(|_| Box::pin(async {})),
            halt: Arc::new(|_| false),
        }
    }

    /// 分類の段に渡す表と列の一覧を書き換える。
    #[must_use]
    pub fn with_inventory(self, f: impl Fn(&mut Inventory) + Send + Sync + 'static) -> Self {
        Self {
            inventory: Arc::new(f),
            ..self
        }
    }

    /// 段の前後で呼ぶ。
    #[must_use]
    pub fn with_around(
        self,
        f: impl Fn(Stage, Phase) -> HookFuture + Send + Sync + 'static,
    ) -> Self {
        Self {
            around: Arc::new(f),
            ..self
        }
    }

    /// 段の前に失敗を差し込む。
    #[must_use]
    pub fn with_fail(
        self,
        f: impl Fn(Stage) -> Option<ExportError> + Send + Sync + 'static,
    ) -> Self {
        Self {
            fail: Arc::new(f),
            ..self
        }
    }
}

impl Hooks {
    /// 写しを読み始めた後、zip の項目（ファイル）を 1 つ書き始める前に呼ぶ。引数はその項目の名前。
    /// 「書く途中」で止める・記録を取り込む・滞在を消すのに使う。
    #[must_use]
    pub fn with_before_file(
        self,
        f: impl Fn(&'static str) -> HookFuture + Send + Sync + 'static,
    ) -> Self {
        Self {
            before_file: Arc::new(f),
            ..self
        }
    }
}

impl Hooks {
    /// その段の前でサーバが止まった状態を作る（台帳に何も書かずに本体を打ち切る）。
    /// 台帳の終わりの行を書く前に止まった書き出しを、新しい `App` で読むために使う。
    #[must_use]
    pub fn with_halt(self, f: impl Fn(Stage) -> bool + Send + Sync + 'static) -> Self {
        Self {
            halt: Arc::new(f),
            ..self
        }
    }
}

impl std::fmt::Debug for Hooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hooks")
    }
}

/// 本体が受ける設定。
#[derive(Debug, Clone)]
pub struct ExportConfig {
    /// 置き場。決まらなければ `None`（書き出しを押したときに `io` で失敗する。起動は止めない）。
    pub dir: Option<PathBuf>,
    /// 自己試験の遅延。zip の中のファイル 1 つを書くごとに待つ（e2e が「書き出し中」を観測するため）。
    pub delay: Duration,
    pub hooks: Hooks,
    /// 進み具合（書く行の数と書いた行の数）。本体が更新し、読む側が持つ。
    pub progress: Arc<Progress>,
}

/// 進み具合。`total` は写しの時点で数えた書く行の数（D4）、`written` は書いた行の数。
#[derive(Debug, Default)]
pub struct Progress {
    pub total: AtomicU64,
    pub written: AtomicU64,
}

impl ExportConfig {
    /// 環境から組む（`ASHIATO_EXPORT_DIR` ほか・`ASHIATO_EXPORT_SELFTEST_DELAY_MS`）。
    pub fn from_env() -> Self {
        let delay_ms = std::env::var("ASHIATO_EXPORT_SELFTEST_DELAY_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(0);
        Self {
            dir: export_dir(|k| std::env::var(k).ok()),
            delay: Duration::from_millis(delay_ms),
            hooks: Hooks::none(),
            progress: Arc::default(),
        }
    }

    /// 置き場を指す（試験・差し替え）。
    pub fn with_dir(dir: PathBuf) -> Self {
        Self {
            dir: Some(dir),
            delay: Duration::ZERO,
            hooks: Hooks::none(),
            progress: Arc::default(),
        }
    }

    /// 置き場が決まらない設定。
    pub fn without_dir() -> Self {
        Self {
            dir: None,
            delay: Duration::ZERO,
            hooks: Hooks::none(),
            progress: Arc::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// 本体
// ---------------------------------------------------------------------------

/// 段を 1 つ走らせる。前に呼ぶ関数 → 失敗の差し込み → 本体 → 後に呼ぶ関数。
async fn stage<T>(
    cfg: &ExportConfig,
    s: Stage,
    body: impl Future<Output = Result<T, ExportError>>,
) -> Result<T, ExportError> {
    (cfg.hooks.around)(s, Phase::Before).await;
    if let Some(e) = (cfg.hooks.fail)(s) {
        return Err(e);
    }
    let v = body.await?;
    (cfg.hooks.around)(s, Phase::After).await;
    Ok(v)
}

/// 書き終えた書き出し。
#[derive(Debug, Clone)]
pub struct Written {
    /// 書き終えたファイル（置き場の下の絶対のパス）。
    pub file: PathBuf,
    pub export_id: uuid::Uuid,
    pub dumped: Dumped,
}

/// 書き出しの本体。成功すれば書き終えたファイルの絶対のパスを返す。
pub async fn run(
    pool: &sqlx::PgPool,
    cfg: &ExportConfig,
    passphrase: Passphrase,
) -> Result<PathBuf, ExportError> {
    run_as(pool, cfg, passphrase, uuid::Uuid::new_v4())
        .await
        .map(|w| w.file)
}

/// 書き出しの識別子を呼び出し側が決める本体（注記 `ashiato-export <export_id>` になる）。
///
/// 分類 → 列の突き合わせ → 写しを zip に暗号化して流す → `rename`。合言葉は項目の暗号化にだけ使う。
/// 失敗したら `.partial-…` を残さない。
pub async fn run_as(
    pool: &sqlx::PgPool,
    cfg: &ExportConfig,
    passphrase: Passphrase,
    export_id: uuid::Uuid,
) -> Result<Written, ExportError> {
    run_named(pool, cfg, passphrase, export_id, &name_stamp()).await
}

/// 名前の日時（`YYYYMMDD-HHMMSS`。Asia/Tokyo）。Asia/Tokyo は夏時間の無い +09:00 なので、9 時間足して字面を取れば足りる。
pub(crate) fn name_stamp() -> String {
    (chrono::Utc::now() + chrono::Duration::hours(9))
        .format("%Y%m%d-%H%M%S")
        .to_string()
}

/// 名前の日時を呼び出し側が決める本体（台帳の始まりの行に書いた名前と、書き出すファイルの名前を揃えるため）。
pub(crate) async fn run_named(
    pool: &sqlx::PgPool,
    cfg: &ExportConfig,
    passphrase: Passphrase,
    export_id: uuid::Uuid,
    stamp: &str,
) -> Result<Written, ExportError> {
    // 分類・列の突き合わせ・写しは同じトランザクションの中で行う（D4 / D9）。
    let mut tx = dump::begin(pool).await?;
    let inv = stage(cfg, Stage::Catalog, async {
        let mut inv = read_inventory_in(&mut tx).await?;
        (cfg.hooks.inventory)(&mut inv);
        let bad = unclassified(&inv);
        if bad.is_empty() {
            Ok(inv)
        } else {
            let names: Vec<String> = bad.iter().map(ToString::to_string).collect();
            Err(ExportError::new(
                FailKind::UnclassifiedTable,
                format!("分類の無いもの: {}", names.join(", ")),
            ))
        }
    })
    .await?;

    stage(cfg, Stage::Columns, async {
        let missing = missing_view_columns(&inv);
        if missing.is_empty() {
            Ok(())
        } else {
            let names: Vec<String> = missing.iter().map(|(v, c)| format!("{v}.{c}")).collect();
            Err(ExportError::new(
                FailKind::MissingColumn,
                format!("読み出しに無い列: {}", names.join(", ")),
            ))
        }
    })
    .await?;

    stage(cfg, Stage::Write, async {
        let dir = cfg
            .dir
            .as_deref()
            .ok_or_else(|| ExportError::new(FailKind::Io, "置き場が決まらない"))?;
        write_zip(tx, cfg, &passphrase, export_id, dir, stamp).await
    })
    .await
}

/// 書きかけの書き出しの名前の頭。停止のときの片付け（`service::cleanup_partial_files`）もこれで見分ける。
pub(crate) const PARTIAL_PREFIX: &str = ".partial-ashiato-export-";

/// 置き場を（無ければ 0700 で）作り、`.partial-….zip`（0600）に書いて閉じ、本来の名前へ `rename` する。
/// `.` で始まる名前は書き終えるまで。失敗したら消す。
async fn write_zip(
    tx: dump::Tx,
    cfg: &ExportConfig,
    passphrase: &Passphrase,
    export_id: uuid::Uuid,
    dir: &Path,
    stamp: &str,
) -> Result<Written, ExportError> {
    ensure_dir(dir)?;
    let partial = dir.join(format!(
        "{PARTIAL_PREFIX}{stamp}-{}.zip",
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    ));
    let file = create_private_file(&partial)?;
    let result = async {
        let (file, dumped) = dump::dump(tx, cfg, passphrase, &export_id.to_string(), file).await?;
        file.sync_all()
            .map_err(|e| ExportError::io("同期できない", &e))?;
        drop(file);
        // rename は同じ名前を置き換えるので、直前に空きを確かめ直す。
        let target = free_name(dir, stamp);
        std::fs::rename(&partial, &target)
            .map_err(|e| ExportError::io("名前を付けられない", &e))?;
        Ok(Written {
            file: target,
            export_id,
            dumped,
        })
    }
    .await;
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

/// まだ無い名前（`ashiato-export-<stamp>.zip`、あれば `-2`, `-3` …）。
pub fn free_name(dir: &Path, stamp: &str) -> PathBuf {
    let first = dir.join(format!("ashiato-export-{stamp}.zip"));
    if !first.exists() {
        return first;
    }
    let mut n = 2u32;
    loop {
        let p = dir.join(format!("ashiato-export-{stamp}-{n}.zip"));
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

/// 置き場が無ければ作る（Unix は 0700）。既にあるものの権限は変えない（本人の持ち物）。
fn ensure_dir(dir: &Path) -> Result<(), ExportError> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(dir)
        .map_err(|e| ExportError::io("置き場を作れない", &e))
}

/// 持ち主だけが読み書きできる新しいファイルを作る（Unix は 0600）。
fn create_private_file(path: &Path) -> Result<std::fs::File, ExportError> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path)
        .map_err(|e| ExportError::io("ファイルを作れない", &e))
}
