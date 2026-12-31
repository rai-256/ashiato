// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! S-01 バックエンド。書き込みは 1 本の取り込み口に集約する（製造準備 A-1）。
//!
//! 冪等の判定（FR-22）・原文の保存（FR-18）・稼働記録の更新（FR-33）は
//! この 1 か所を必ず通る。Kotlin と Rust の 2 実装が同じ口を叩くため、
//! 不変条件をサーバ側に置かないと守れない。
use anyhow::Context as _;
use ashiato_build_stamp::{channel, Channel};
use axum::response::IntoResponse as _;
use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    routing::{any, delete, get, post, put},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::postgres::PgPoolOptions;
use sqlx::Connection as _;
use std::io::Write as _;
use tower_http::set_header::SetResponseHeaderLayer;

/// この S-01 の組み立ての印 `<版番号>+<commit>[.dirty][.debug]`（ST49 / design D5）。
pub const BUILD_STAMP: &str = env!("ASHIATO_BUILD_STAMP");

/// 読み出しの記録（ST28 / design D8）。
pub mod access_log;
#[cfg(test)]
mod access_log_tests;
/// 読み出しの記録の移行と錠（ST28 / design D8 / D9）。
#[cfg(test)]
mod access_migration_tests;
#[cfg(test)]
mod api_tests;
/// アプリの役割の権限（ST28 / design D4）。
#[cfg(test)]
mod app_role_tests;
/// 衛星の宣言と承認の状態（ST38 / design D4・D7・D8）。
pub mod approvals;
pub mod archive;
#[cfg(test)]
mod archive_flow_tests;
#[cfg(test)]
mod archive_scan_interval_tests;
#[cfg(test)]
mod archive_tests;
/// 個人属性の主張の解釈と「いまの値」の導き方（ST19 / FR-44 / FR-45）。DB に触らない。
pub mod attributes;
/// 属性の種類の台帳と、個人属性の読み出し（ST19 / design D7 / D8）。
pub mod attributes_store;
/// 主張の格納・読み出し・錠を、本物の DB で見る（ST19）。
#[cfg(test)]
mod attributes_tests;
/// 取り込みの「人が書いた記録」の規則の拒み方（CH01 / Task 4）。
#[cfg(test)]
mod authored_rule_tests;
/// 拠点内の毎日と毎週のバックアップ（ST30）。
pub mod backup;
#[cfg(test)]
mod ch30_tests;
#[cfg(test)]
mod ch34_tests;
/// 生存信号の原文から未送信を読んで行に残す（CH35 / design D2・D3（仮））。
#[cfg(test)]
mod ch35_heartbeat_tests;
/// 1 時間ごとの件数の行と、本文の上限で断った要求の行（CH35 Task 5 / design D10（仮））。
#[cfg(test)]
mod ch35_log_tests;
/// `GET /outages` の理由の欄と、PC・携帯の試験が読む材料との一致（CH35 Task 4 / design D5（仮）・D15）。
#[cfg(test)]
mod ch35_outage_api_tests;
/// 送れていないソースの判定の材料の SQL を本物の DB で見る（CH35 Task 3 / design D4（仮））。
#[cfg(test)]
mod ch35_outage_tests;
#[cfg(test)]
mod ch38_audit_tests;
#[cfg(test)]
mod ch38_calc_tests;
#[cfg(test)]
mod ch38_gate_tests;
/// CH38: 台帳の列（エンドポイント・参照した種類・役割）の移行と書き込み（design D5（仮））。
#[cfg(test)]
mod ch38_ledger_tests;
#[cfg(test)]
mod ch38_place_periods_tests;
#[cfg(test)]
mod ch38_stay_places_tests;
#[cfg(test)]
mod ch39_api_tests;
#[cfg(test)]
mod ch39_backup_tests;
#[cfg(test)]
mod ch39_ledger_tests;
#[cfg(test)]
mod ch45_place_tests;
#[cfg(test)]
mod ch45_scenario_tests;
#[cfg(test)]
mod ch45_settings_tests;
#[cfg(test)]
mod ch48_ai_satellite_tests;
#[cfg(test)]
mod clock_tests;
pub mod collector_scope;
#[cfg(test)]
mod collector_scope_tests;
/// 記録ごとの部品の版（ST49）の移行と門。
#[cfg(test)]
mod component_version_tests;
/// 収集アプリとの契約の版と確かめる口（ST50 / design D4）。
pub mod contract_version;
#[cfg(test)]
mod contract_version_tests;
pub mod coverage;
/// 1 日の並びの要約とほかの記録の行（ST25 / design D1 / D6 / D7）。
pub mod day;
/// 1 日の記録の読み出し（ST25 / 許可リスト・畳み・日の範囲）。
pub mod day_records;
#[cfg(test)]
mod day_records_tests;
#[cfg(test)]
mod day_tests;
/// 冪等の判定・更新と履歴・削除済みの保護（ST03）。
#[cfg(test)]
mod dedup_tests;
/// 滞在を消す判定・印・追記専用台帳（ST22 / design D2〜D5）。
pub mod deletion;
#[cfg(test)]
mod deletion_tests;
pub mod drops;
#[cfg(test)]
mod drops_tests;
/// 幅のある出来事の終わりの時刻（ST41）。
#[cfg(test)]
mod end_time_tests;
/// 書き出しの骨組み（ST33 / design D2 / D3 / D8 / D9）。
pub mod export;
/// 書き出しの版の列と説明（ST49）。
#[cfg(test)]
mod export_component_version_tests;
/// 書き出しの契約の版の列と説明書（ST50 / design D20）。
#[cfg(test)]
mod export_contract_version_tests;
/// 書き出しと消した滞在の時間が終わりを列から読むこと（ST41）。
#[cfg(test)]
mod export_end_time_tests;
/// 書き出しから除く範囲と、書き出す前の件数と見込み（ST33 / design D5 / D18）。
#[cfg(test)]
mod export_excluded_tests;
/// 書き出しの中身（zip・説明書・除く範囲のファイル・写しの時点。ST33 / design D4 / D7 / D9 / D19）。
#[cfg(test)]
mod export_file_tests;
/// 書き出しの口と背景の仕事と状態（ST33 / design D1 / D2 / D10 / D11 / D16 / D17）。
#[cfg(test)]
mod export_job_tests;
/// 書き出しの台帳の移行と錠（ST33 / design D10）。
#[cfg(test)]
mod export_ledger_tests;
/// 書き出しの重なりの判定から、候補の行 × 消した時間の入れ子を取る change（CH04）。試験ごとの database で足す前の形と突き合わせる。
#[cfg(test)]
mod export_overlap_tests;
#[cfg(test)]
mod export_tests;
/// 書き出しの更新の履歴・収集アプリの版の変化・生存信号の版（ST51 / design D11）。
#[cfg(test)]
mod export_update_history_tests;
/// 書き出しの「次の記録」の引きを窓関数にする change（CH02）。まっさらな DB で新旧を突き合わせる。
#[cfg(test)]
mod export_window_tests;
pub mod feelings;
/// 主観の記録の取り込み口（ST17 / Task 2）。
#[cfg(test)]
mod feelings_ingest_tests;
/// 主観の読み出し（ST17 / Task 4）。
#[cfg(test)]
mod feelings_read_tests;
/// 形の合わない主観を断る（ST17 / Task 3）。
#[cfg(test)]
mod feelings_reject_tests;
/// 通知の時刻の台帳と通知の判断の口（ST17 / Task 5）。
#[cfg(test)]
mod feelings_remind_tests;
/// 主観の記録の錠と、紐づけ先の種類・通知の時刻の台帳（ST17）。
#[cfg(test)]
mod feelings_tests;
#[cfg(test)]
mod health_permission_tests;
pub mod heartbeat;
pub mod ingest;
mod ingest_tally;
/// 打ち切られた回の残りを消すことを台本が確かめるための探り（CH05）。
#[cfg(test)]
mod killed_probe_tests;
/// 種類の登録簿の読み出しと、論理ソースの種類の選び直し（ST38 / design D1・D2・D6・D13・D14・D19）。
pub mod kinds;
pub mod media;
#[cfg(test)]
mod media_coverage_tests;
/// 写真と動画の書き出しの分類と、滞在を消したときの写真（ST09 tasks 9 / design D16 / D18 / D23）。
#[cfg(test)]
mod media_export_tests;
/// 写真と動画の見分け（ST09 tasks 3.2）。
#[cfg(test)]
mod media_ident_tests;
/// 写真と動画の移行（ST09 / design D7 / D13 / D15 / D17）。
#[cfg(test)]
mod media_migration_tests;
pub mod media_missing;
#[cfg(test)]
mod media_missing_tests;
pub mod media_summary;
#[cfg(test)]
mod media_summary_tests;
#[cfg(test)]
mod media_tests;
pub mod migrate_backup;
pub mod migration_ledger;
#[cfg(test)]
mod migration_ledger_tests;
pub mod net_guard;
pub mod offsite;
/// 受け取った原本が、置いた中身のまま残っているかの毎週の確かめ（#611）。
pub mod originals_check;
#[cfg(test)]
mod originals_check_tests;
/// 収集の途切れの判定（ST14 / design D1）。DB に触らない。
pub mod outage;
/// `GET /outages` と台帳を本物の DB で見る（ST14 Task 7）。
#[cfg(test)]
mod outage_api_tests;
/// 途切れの通知の登録簿と台帳（ST14 / design D2 / D7）。
#[cfg(test)]
mod outage_registry_tests;
/// 途切れの判定の材料を引く SQL（ST14 / design D1 / D4）。
pub mod outage_store;
/// 途切れの判定の材料の SQL を本物の DB で見る（ST14 Task 5）。
#[cfg(test)]
mod outage_tests;
/// 収集を種類と時刻を選んで止める（issue #612）。
pub mod pause;
/// 止めた時間と重なる週・月・年の合計を、衛星の読み出しで見る。
#[cfg(test)]
mod pause_satellite_tests;
/// 停止の口・取り込みの守り・途切れの判定・稼働状況を本物の PostgreSQL で見る。
#[cfg(test)]
mod pause_tests;
pub mod places;
/// 場所の器と場所の記録の錠（ST21）。
#[cfg(test)]
mod places_tests;
/// 本文ごと消す口（確認・消す・戻す口の断り）を HTTP の口から見る（ST23 Task 4 / design D1 / D6）。
#[cfg(test)]
mod purge_api_tests;
pub mod purge_compaction;
#[cfg(test)]
mod purge_compaction_tests;
/// 1 日の並びに出る「本文ごと消した」の区間を本物の DB で見る（ST23 Task 9 / design D12）。
#[cfg(test)]
mod purge_day_tests;
/// 作り直しが隠した、本文ごと消した時間帯と重なる滞在の本文の消去を本物の DB で見る（CH08 Task 1 / design D2・D3）。
#[cfg(test)]
mod purge_hidden_tests;
/// 消えずに残るものと、本文を消しても変わらない稼働状況・後に消した記録の数を見る（ST23 Task 8 / design D10 / D18）。
#[cfg(test)]
mod purge_keep_tests;
/// 本文ごと消した時間帯に取り込みの口から後から届いた位置を本物の DB で見る（ST23 Task 5 / design D8（仮）・D14）。
#[cfg(test)]
mod purge_late_tests;
/// 1 日の並びの入れ子の項目と、後から本文を消した件数の足し込みを本物の DB で見る（CH08 Task 5 / design D6）。
#[cfg(test)]
mod purge_nested_day_tests;
mod purge_pause;
/// 起動時の手当て（本文ごと消した後に作り直しで隠れた重なる滞在の本文を消す）を本物の DB で見る（CH08 Task 2 / design D5）。
#[cfg(test)]
mod purge_remedy_tests;
/// 戻す口の断り（本文ごと消した時間帯と重なる消した滞在を、戻した結果で確かめて断る）を HTTP の口から見る（CH08 Task 3 / design D4）。
#[cfg(test)]
mod purge_restore_tests;
/// 本文ごと消す操作の移行（台帳・範囲・派生の門・ビュー）を本物の DB で見る（ST23 / design D4 / D5 / D7）。
#[cfg(test)]
mod purge_tests;
/// 確認の口の「一覧に出ている重なる滞在」を HTTP の口から見る（CH08 Task 4 / design D7）。
#[cfg(test)]
mod purge_visible_tests;
/// 成功条件 2 の 10 問ごとの収集状況（ST27 / D11（仮））。
pub mod question_set;
/// 登録簿の本物の行を、全移行を当てた後の状態で見る（ST07 / design D2）。
#[cfg(test)]
mod registry_tests;
pub mod rejected_item;
/// 衛星の識別子と名前の形（ST29 / design D2 / D5 / D15）。DB に触らない。
pub mod satellite;
/// 衛星の求めの読み出しの記録（ST29 / design D4 / D8 / D9）。
#[cfg(test)]
mod satellite_access_tests;
/// 衛星の登録と外す、その一覧（ST29 / design D7 / D11 / D16）。
pub mod satellite_admin;
/// 衛星の登録・外す・権限・最初の 2 つ（ST29 / design D7 / D11）。
#[cfg(test)]
mod satellite_admin_tests;
/// 衛星向けの API の契約と版の一覧（ST42 / design D1 / D8）。
pub mod satellite_api;
/// 衛星の資格情報の判定（ST29 / design D8 / D18 / D19）。
#[cfg(test)]
mod satellite_authn_tests;
/// 衛星に渡す、本体が導いた結果（滞在の場所・場所ごとの期間）の計算と読み出し（CH38）。
pub mod satellite_derived;
/// 形の正本と移行・登録簿の突き合わせ（ST29 / design D5）。
#[cfg(test)]
mod satellite_form_tests;
/// 衛星の登録簿・資格情報の移行（ST29 / design D7 / D9）。
#[cfg(test)]
mod satellite_migration_tests;
/// 衛星が記録を読む門（ST45 / design D2）。
pub mod satellite_read;
/// 衛星の資格情報では、まだどの口も通らない（ST29 / design D8 / D14）。
#[cfg(test)]
mod satellite_routes_tests;
/// 定期取得の枠（ST13 / design D5 / D6）。壁時計を読まない。
pub mod scheduled;
#[cfg(test)]
mod scheduled_tests;
pub mod server_alert_store;
pub mod service;
/// 登録簿の取り方・契機・取得の間隔（ST13）。
#[cfg(test)]
mod source_acquisition_tests;
/// `GET /sources`（ST13 / design D10）。
pub mod sources;
#[cfg(test)]
mod sources_tests;
pub mod spawn;
#[cfg(test)]
mod st27_ai_reads_tests;
#[cfg(test)]
mod st27_question_set_tests;
#[cfg(test)]
pub(crate) mod st30_tests;
#[cfg(test)]
mod st31_offsite_tests;
#[cfg(test)]
mod st31_tests;
/// 承認・取り消し・見送るの口と、衛星の一覧の状態（ST38 / design D4・D5・D8・D13・D14・D18）。
#[cfg(test)]
mod st38_approve_tests;
/// 衛星の宣言の口（ST38 / design D4・D7・D8・D15）。
#[cfg(test)]
mod st38_declare_tests;
/// 種類・欄・宣言・承認の書き出し（ST38 / design D11）。
#[cfg(test)]
mod st38_export_tests;
/// 資格情報の発行にパスワードを求める（ST38 / design D13）。
#[cfg(test)]
mod st38_issue_tests;
/// マイアクティビティの製品名で種類を入れる（ST38 / design D3）。
#[cfg(test)]
mod st38_myactivity_tests;
/// 宣言の増減と承認待ち・衛星を外すと取り消す・行の持ち方（ST38 / design D4・D18・D21）。
#[cfg(test)]
mod st38_pending_tests;
/// 種類を選び直す口（ST38 / design D13・D14・D19・D20）。
#[cfg(test)]
mod st38_reassign_tests;
/// 種類の登録簿・論理ソースの種類・欄の表・最初の承認の移行（ST38 / design D1〜D6・D20）。
#[cfg(test)]
mod st38_registry_tests;
/// 衛星向けの API の契約（ST42）。
#[cfg(test)]
mod st42_tests;
/// 衛星の読み出しの台帳に残るもの・書けないときの 500（ST45 / design D8（仮）・D18（仮））。
#[cfg(test)]
mod st45_audit_tests;
/// 消した滞在の時間に入る記録の座標を除く（ST45 / design D16（仮）・D17（仮）・D24（仮））。
#[cfg(test)]
mod st45_erased_tests;
/// 衛星が読んだ台帳が全記録の書き出しに入る（ST45 / design D20）。
#[cfg(test)]
mod st45_export_tests;
/// 衛星に渡す記録の欄の除去と形（ST45 / design D6・D7・D13・D15）。
#[cfg(test)]
mod st45_fields_tests;
/// 衛星の読み出しの台帳の置き場・錠・付与（ST45 / design D18）。
#[cfg(test)]
mod st45_ledger_tests;
/// 衛星が記録を読む口（ST45 / design D1〜D5・D8・D25・D26）。
#[cfg(test)]
mod st45_read_tests;
/// 衛星に渡す欄の除去（ST45 / design D14・D15・D24）。
#[cfg(test)]
mod st45_strip_tests;
/// 衛星に返さない記録（印・消した・書庫の印付けの隙間。ST45 / design D11・D12）。
#[cfg(test)]
mod st45_withhold_tests;
#[cfg(test)]
mod st52_web_tests;
#[cfg(test)]
mod st54_tests;
#[cfg(test)]
mod st55_tests;
#[cfg(test)]
mod st56_tests;
#[cfg(test)]
mod st57_tests;
#[cfg(test)]
mod st58_tests;
#[cfg(test)]
mod st59_tests;
#[cfg(test)]
mod st64_rejected_tests;
#[cfg(test)]
mod st64_tests;
/// 本番の様子だけを見せる view の欄と権限（issue #620）。
#[cfg(test)]
mod status_views_tests;
/// 位置から滞在を切り出す判定（ST16 / FR-76）。DB に触らない。
pub mod stay;
/// 滞在の作り直しと 1 日の並び（ST16 / FR-31 / FR-50）。
pub mod stay_store;
/// 滞在の移行・作り直し・読み出し（ST16）。
#[cfg(test)]
mod stay_tests;
/// 原本とバックアップの置き場のドライブの空きの記録・見込み・レベル（CH30 D7（仮）・D8（仮））。
pub mod storage_watch;
#[cfg(test)]
pub mod testdb;
/// 試験の足場の繋ぎ先（回の database）を本物の DB で見る（CH04）。
#[cfg(test)]
mod testdb_tests;
/// 更新の履歴を書く（ST51 / design D7 / D8 / D9）。
pub mod update_history;
/// 更新の履歴の置き場・形・門・付与（ST51 / design D4 / D10）。
#[cfg(test)]
mod update_history_tests;
pub mod update_status;
/// 版の変わり目の受け口（ST51 / design D6 / D13）。
#[cfg(test)]
mod version_change_tests;
pub mod web_assets;
/// 画面のログイン（ST28 / design D1 / D2 / D3）。
pub mod web_session;
#[cfg(test)]
mod web_session_tests;
/// 記録 1 件の「衛星に出さない」の印の付け外し（ST24 / design D2・D6・D7・D16・D21・D22・D30）。
pub mod withhold;
/// 出さない印の移行と API の試験（ST24 / design D1・D2・D11・D16・D24・D26）。
#[cfg(test)]
mod withhold_tests;

use coverage::DAY_TZ;
use ingest::{content_hash, IngestRequest};

/// 当てる版と、その中身（`migrations/ORDER` の順。`build.rs` が組む）。**足したら ORDER の末尾へ 1 行足す** ——
/// ORDER に無い `.sql` があるとビルドが落ちる（当て忘れると、不変条件が本番だけ効いていない状態になる）。
/// `run()` もテストも同じ並びを使う（テストだけ古い schema、が起きないようにする）。
pub const MIGRATIONS: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/migrations.rs"));

/// 旧名の移行を現在の台帳名へ対応付ける正本。
pub const LINEAGE: &[(migration_ledger::LineageKind, &str, &str)] =
    include!(concat!(env!("OUT_DIR"), "/lineage.rs"));

/// アプリの役割への付与。**配列に入れない**（`MIGRATIONS` の後に毎回当てる。design D4）。
pub const GRANTS: &str = include_str!("grants.sql");

/// 記録に無い版だけを順に当て、最後にアプリの役割への付与を当てる。**当て直しても壊れない**。
/// 所有者の接続（`DATABASE_OWNER_URL`）でだけ呼ぶ。サーバの起動（`run()`）は呼ばない（design D5）。
/// ahead・読めないは `migration_ledger::MigrateError` のまま返す（`downcast_ref` で区別できる）。
pub async fn migrate(pool: &sqlx::PgPool) -> anyhow::Result<()> {
    migrate_after(pool, || Ok(()), None, build_channel()).await
}

/// この組み立ての系統（D1。組み立てのときの版番号で決まる）。版番号から系統を求めるのはここだけ ——
/// 入口（`run`・`run_migrate`）は起動時に 1 回呼び、その値を `App` と移行の経路へ渡す。
fn build_channel() -> Channel {
    channel(env!("ASHIATO_VERSION"))
}

/// 移行の前に退避した後のログの文。既定の置き場は系統で違う（D8）。
fn backup_done_message(me: Channel) -> String {
    format!(
        "移行の前に退避した（MIGRATE_BACKUP_DIR の下。置き場は既定 {}）",
        migrate_backup::default_dir(me)
    )
}

/// `migrate` に、検査を通った後・何かを書く前に呼ぶ仕事（退避）を足したもの（design D4）。
/// `stamp` があれば更新の履歴を書く（`run_migrate` だけが渡す。ST51 / design D8）。
async fn migrate_after(
    pool: &sqlx::PgPool,
    before_apply: impl FnOnce() -> anyhow::Result<()>,
    stamp: Option<&str>,
    me: Channel,
) -> anyhow::Result<()> {
    // 付与も錠の中で当てる（同時の `GRANT … ON ALL TABLES` は `tuple concurrently updated` で落ちる）。
    // ahead・読めないなら付与も流さない（design D4）
    let conn = pool.acquire().await?;
    migration_ledger::apply_migrations_recorded(conn, MIGRATIONS, before_apply, GRANTS, stamp, me)
        .await?;
    Ok(())
}

/// 起動を拒む接続の役割の種別（design D4）。値（役割名・合言葉）は出さず、種別だけを出す。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbRoleRefusal {
    /// 接続した役割が DB の管理者（superuser）。トリガを止められる。
    Superuser,
    /// 接続した役割が記録の schema（`core`）の表の所有者。トリガを外せる。
    TableOwner,
    /// 接続した役割が `core` の表の所有者の役割を持つ（`GRANT ashiato_owner TO …`）。
    /// 継承でも `SET ROLE` でもトリガを外せる（code-verify R16）。
    OwnerMember,
}

impl DbRoleRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Superuser => "superuser",
            Self::TableOwner => "table_owner",
            Self::OwnerMember => "owner_member",
        }
    }
}

/// 起動時の自己検査。**管理者でも `core` の表の所有者でも、その役割を持つ者でもない接続でだけ**起動を許す。
pub async fn check_db_role(pool: &sqlx::PgPool) -> anyhow::Result<Option<DbRoleRefusal>> {
    let superuser: bool =
        sqlx::query_scalar("SELECT rolsuper FROM pg_roles WHERE rolname = current_user")
            .fetch_one(pool)
            .await
            .context("接続した役割の検査に失敗")?;
    if superuser {
        return Ok(Some(DbRoleRefusal::Superuser));
    }
    let owns: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_tables
                         WHERE schemaname = 'core' AND tableowner = current_user)",
    )
    .fetch_one(pool)
    .await
    .context("接続した役割の検査に失敗")?;
    if owns {
        return Ok(Some(DbRoleRefusal::TableOwner));
    }
    // 'MEMBER' は継承しない付与（NOINHERIT）も拾う。`SET ROLE` で所有者になれるので
    let member: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_tables
                         WHERE schemaname = 'core'
                           AND pg_has_role(current_user, tableowner, 'MEMBER'))",
    )
    .fetch_one(pool)
    .await
    .context("接続した役割の検査に失敗")?;
    Ok(member.then_some(DbRoleRefusal::OwnerMember))
}

/// `ashiato-server migrate`。`DATABASE_OWNER_URL` で繋いで移行と付与を当てる。
pub async fn run_migrate() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();
    let url = std::env::var("DATABASE_OWNER_URL").context("DATABASE_OWNER_URL が未設定")?;
    if !net_guard::db_host_is_local(&url) {
        net_guard::refuse("db_not_loopback");
    }
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await?;
    // 順は 接続 → 錠 → 読む → ahead・読めないなら退避を取らずに終了コード 3 → 退避 → 当てる → 付与（design D4）。
    // 退避に失敗したら当てない（製造準備 A-2。2026-10-11 の整合の確認 K2）。どの環境変数も検査を飛ばさない
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let me = build_channel();
    let backup = || {
        #[cfg(ashiato_test_build)]
        if std::env::var("ASHIATO_SERVER_TEST_MIGRATE_FAIL").as_deref() == Ok("before-backup") {
            std::process::exit(1);
        }
        match migrate_backup::backup_before_migrate(
            &url,
            &migrate_backup::BackupConfig::from_env(me),
            &stamp,
        )? {
            Some(_) => {
                // log-ok: 文は固定で、埋めるのは系統で決まる既定の置き場の定数だけ（私的データではない）
                tracing::info!("{}", backup_done_message(me));
            }
            None => {
                tracing::warn!("MIGRATE_BACKUP=off: 移行の前の退避を飛ばした（使い捨ての DB だけ）")
            }
        }
        Ok(())
    };
    if let Err(e) = migrate_after(&pool, backup, Some(BUILD_STAMP), me).await {
        if let Some(me) = e.downcast_ref::<migration_ledger::MigrateError>() {
            if let Some((kind, report)) = me.mismatch_report() {
                // log-ok: 種別と版の名前・組み立ての版番号と commit だけ（私的データではない）
                tracing::error!(kind = kind, "版の食い違いで止めた。DB に何も書いていない");
                // log-ok: 同上。ST58 が読む（design D6）
                eprint!("{report}");
                std::process::exit(if kind == "channel_mismatch" { 4 } else { 3 });
            }
            // 落ちたときに示すのは種別・落ちた版の名前・SQLSTATE の 1 行だけ。DB の誤りの本文は出さない（ST51 / design D8）
            if let Some(line) = me.failure_line() {
                // log-ok: 種別・版の名前（配った移行のファイル名）・SQLSTATE だけ（誤りの本文は持たない）
                tracing::error!("{line}");
                // log-ok: 同上
                eprintln!("{line}");
                std::process::exit(1);
            }
        }
        return Err(e);
    }
    tracing::info!(versions = MIGRATIONS.len(), "移行を当てた");
    Ok(())
}

/// 試験の組み立ての起動の差し込みが自分に当たるか。値は `1`（どの版にも）か版番号（その版だけ）。
/// サービスの環境は前の版と新しい版で共通なので、版で絞らないと戻した前の版まで落ちる（review/code.md R58）。
#[cfg(ashiato_test_build)]
fn test_hook_applies(name: &str) -> bool {
    std::env::var(name).is_ok_and(|value| value == "1" || value == env!("ASHIATO_VERSION"))
}

/// `ashiato-server update-history` の所有者向け口。標準出力には履歴を出さない。
pub async fn run_update_history(mut args: impl Iterator<Item = String>) -> anyhow::Result<()> {
    let sub = args.next().context("update-history の操作が必要です")?;
    let mut value = |name: &str| -> anyhow::Result<String> {
        let flag = args
            .next()
            .ok_or_else(|| anyhow::anyhow!("{name} が必要です"))?;
        anyhow::ensure!(flag == name, "{name} が必要です");
        args.next()
            .ok_or_else(|| anyhow::anyhow!("{name} の値が必要です"))
    };
    let url = std::env::var("DATABASE_OWNER_URL").context("DATABASE_OWNER_URL が未設定")?;
    anyhow::ensure!(net_guard::db_host_is_local(&url), "DB は loopback に限る");
    let mut conn = sqlx::PgConnection::connect(&url).await?;
    match sub.as_str() {
        "record-rollback" => {
            let new_version = value("--new-version")?;
            let previous = value("--previous-version")?;
            let kind = value("--kind")?;
            let pending = value("--pending-out")?;
            let failed_version = if kind == "migration-failed" {
                Some(value("--failed-version")?)
            } else {
                None
            };
            let sqlstate = if kind == "migration-failed" {
                Some(value("--sqlstate")?)
            } else {
                None
            };
            let kind = match kind.as_str() {
                // 空の値は「分からない」（インストーラが印に持っていない）。列は NULL にする
                "migration-failed" => update_history::RollbackKind::MigrationFailed {
                    failed_version: failed_version.as_deref().filter(|v| !v.is_empty()),
                    sqlstate: sqlstate.as_deref().filter(|v| !v.is_empty()),
                },
                "startup-failed" => update_history::RollbackKind::StartupFailed,
                _ => anyhow::bail!("未知の rollback 種別"),
            };
            match update_history::record_rollback(
                &mut conn,
                &new_version,
                &previous,
                kind,
                MIGRATIONS,
                Some(std::path::Path::new(&pending)),
            )
            .await
            {
                Ok(()) => Ok(()),
                Err(update_history::RollbackError::PendingWritten) => {
                    std::process::exit(5);
                }
                Err(e) => Err(e.into()),
            }
        }
        "replay" => {
            let path = args
                .next()
                .ok_or_else(|| anyhow::anyhow!("控えのファイルが必要です"))?;
            anyhow::ensure!(args.next().is_none(), "引数が多すぎます");
            // A rollback may have had no history to defer.  Replaying that
            // absent file is deliberately a no-op so completion is restartable.
            if !std::path::Path::new(&path).exists() {
                return Ok(());
            }
            update_history::replay_pending(&mut conn, std::path::Path::new(&path)).await?;
            Ok(())
        }
        _ => anyhow::bail!("知らない update-history の操作"),
    }
}

/// `ashiato-server last-received`。所有者の loopback 接続で読むだけの診断口（ST64 / D10）。
pub async fn run_last_received(mut args: impl Iterator<Item = String>) -> anyhow::Result<()> {
    let mut now = chrono::Utc::now();
    while let Some(arg) = args.next() {
        anyhow::ensure!(
            arg == "--now",
            "last-received は --now <RFC3339> が必要です"
        );
        now = args.next().context("--now の値が必要です")?.parse()?;
    }
    let url = std::env::var("DATABASE_OWNER_URL").context("DATABASE_OWNER_URL が未設定")?;
    anyhow::ensure!(net_guard::db_host_is_local(&url), "DB は loopback に限る");
    let mut conn = sqlx::PgConnection::connect(&url).await?;
    for value in last_received_report_conn(&mut conn, now).await? {
        let mut stdout = std::io::stdout().lock();
        writeln!(stdout, "{value}")?;
    }
    Ok(())
}

pub async fn last_received_report(
    pool: &sqlx::PgPool,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Vec<serde_json::Value>, sqlx::Error> {
    let mut conn = pool.acquire().await?;
    last_received_report_conn(&mut conn, now).await
}

/// `last_received_report_conn` が読む行の型（利用者・端末・出どころ・届いた時刻・作られた時刻）。
type LastReceivedRow = (
    uuid::Uuid,
    Option<String>,
    String,
    chrono::DateTime<chrono::Utc>,
    chrono::DateTime<chrono::Utc>,
);
/// 拒否の控えの端末・エンドポイント・理由ごとの行（件数と最も古い作成時刻つき）。
type RejectedGroupRow = (
    uuid::Uuid,
    String,
    String,
    String,
    i64,
    Option<chrono::DateTime<chrono::Utc>>,
);
/// 端末ごとの拒否の控えの件数と最も古い作成時刻。
type RejectedTotals =
    std::collections::HashMap<(uuid::Uuid, String), (i64, Option<chrono::DateTime<chrono::Utc>>)>;

/// 作られた時刻が今よりこれを越えて先の記録は、端末の時計が進んでいた間のもの。
/// 判定の 1 件から除き、表の今からの分は `先` と出す（D25。判定と表で同じ値）。
const CLOCK_AHEAD_ALLOWANCE: chrono::Duration = chrono::Duration::minutes(1);

async fn last_received_report_conn(
    conn: &mut sqlx::PgConnection,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Vec<serde_json::Value>, sqlx::Error> {
    let mut report = Vec::new();
    let events: Vec<LastReceivedRow> = sqlx::query_as(
        "SELECT user_id, device_id, logical_source, max(ingest_time), max(event_time)
           FROM core.event
          GROUP BY user_id, device_id, logical_source
          ORDER BY user_id, device_id, logical_source",
    )
    .fetch_all(&mut *conn)
    .await?;
    for (user, device, source, received, created) in events {
        // 1 分を越えて先に作られた記録は、0 に丸めずに `先` と出す（D25。判定から除く記録と同じ線）。
        let minutes = if created - now > CLOCK_AHEAD_ALLOWANCE {
            serde_json::json!("先")
        } else {
            serde_json::json!((now - created).num_minutes().max(0))
        };
        report.push(serde_json::json!({
            "kind":"record", "user_id":user, "device_id":device,
            "logical_source":source, "last_received_at":received,
            "last_created_at":created, "minutes_ago":minutes
        }));
    }
    let heartbeats: Vec<LastReceivedRow> = sqlx::query_as(
        "SELECT user_id, device_id, logical_source, max(received_at), max(emitted_at)
           FROM core.heartbeat GROUP BY user_id, device_id, logical_source
           ORDER BY user_id, device_id NULLS FIRST, logical_source",
    )
    .fetch_all(&mut *conn)
    .await?;
    for (user, device, source, received, created) in heartbeats {
        report.push(serde_json::json!({
            "kind":"heartbeat", "user_id":user, "device_id":device,
            "logical_source":source, "last_received_at":received,
            "last_created_at":created
        }));
    }
    // 端末の読めない控えと `id` の読めない控えは、どの端末の件数と判定にも入れない（D21（仮））。
    // 端末ごとの件数・内訳に入れるのは、端末と `id` の両方が読める控えだけ（判定と同じ条件）。
    let pending: Vec<RejectedGroupRow> = sqlx::query_as(
        "SELECT user_id, device_id, endpoint, reason, count(*), min(device_created_at)
           FROM core.rejected_item
          WHERE device_id IS NOT NULL AND sent_id IS NOT NULL
          GROUP BY user_id, device_id, endpoint, reason
          ORDER BY user_id, device_id, endpoint, reason",
    )
    .fetch_all(&mut *conn)
    .await?;
    for (user, device, endpoint, reason, count, oldest) in pending {
        report.push(serde_json::json!({
            "kind":"rejected", "user_id":user, "device_id":device, "endpoint":endpoint,
            "reason":reason, "count":count, "oldest_created_at":oldest
        }));
    }
    let totals: RejectedTotals = sqlx::query_as::<
        _,
        (
            uuid::Uuid,
            String,
            i64,
            Option<chrono::DateTime<chrono::Utc>>,
        ),
    >(
        "SELECT user_id, device_id, count(*), min(device_created_at)
           FROM core.rejected_item
          WHERE device_id IS NOT NULL AND sent_id IS NOT NULL
          GROUP BY user_id, device_id",
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|(user, device, count, oldest)| ((user, device), (count, oldest)))
    .collect();
    let excluded: Vec<(uuid::Uuid, i64)> = sqlx::query_as(
        "SELECT user_id, count(*) FROM core.rejected_item
          WHERE device_id IS NULL OR sent_id IS NULL
          GROUP BY user_id ORDER BY user_id",
    )
    .fetch_all(&mut *conn)
    .await?;
    for (user, count) in excluded {
        report.push(serde_json::json!({
            "kind":"判定に入れない控え", "user_id":user, "count":count
        }));
    }
    for (user, device, status) in query_last_received_statuses(&mut *conn, now).await? {
        let (count, oldest) = totals
            .get(&(user, device.clone()))
            .copied()
            .unwrap_or((0, None));
        report.push(serde_json::json!({
            "kind":"rejected_total", "user_id":user, "device_id":device,
            "count":count, "oldest_created_at":oldest
        }));
        report.push(serde_json::json!({
            "kind":"status", "user_id":user, "device_id":device, "status":status
        }));
    }
    Ok(report)
}

async fn query_last_received_statuses(
    conn: &mut sqlx::PgConnection,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Vec<(uuid::Uuid, String, &'static str)>, sqlx::Error> {
    let blocked: std::collections::HashSet<(uuid::Uuid, String)> =
        sqlx::query_as::<_, (uuid::Uuid, Option<String>)>(
            "SELECT DISTINCT user_id, device_id FROM core.rejected_item
              WHERE device_id IS NOT NULL AND sent_id IS NOT NULL",
        )
        .fetch_all(&mut *conn)
        .await?
        .into_iter()
        .filter_map(|(user, device)| device.map(|device| (user, device)))
        .collect();
    let devices: Vec<(uuid::Uuid, String)> = sqlx::query_as(
        "SELECT DISTINCT user_id, device_id FROM core.event
          WHERE device_id IS NOT NULL
         UNION
         SELECT DISTINCT user_id, device_id FROM core.rejected_item
          WHERE device_id IS NOT NULL AND sent_id IS NOT NULL
         UNION
         SELECT DISTINCT user_id, device_id FROM core.heartbeat
          WHERE device_id IS NOT NULL
         ORDER BY user_id, device_id",
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut statuses = Vec::with_capacity(devices.len());
    for (user, device) in devices {
        let position: Option<(chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>)> =
            sqlx::query_as(
                "SELECT event_time, ingest_time FROM core.event
              WHERE user_id=$1 AND device_id=$2
                AND logical_source IN ('c01-location','c01-location-fix')
                AND event_time <= $3
              ORDER BY event_time DESC, ingest_time DESC LIMIT 1",
            )
            .bind(user)
            .bind(&device)
            .bind(now + CLOCK_AHEAD_ALLOWANCE)
            .fetch_optional(&mut *conn)
            .await?;
        let status = if blocked.contains(&(user, device.clone())) {
            "まだ（断った記録が残っている）"
        } else if let Some((created, received)) = position {
            last_received_position_status(now, created, received)
        } else {
            "判定できない"
        };
        statuses.push((user, device, status));
    }
    Ok(statuses)
}

/// 位置の最も新しい記録から判定する（D10 の 3・4 と D25）。
///
/// 秒まで比べる（分の切り捨てで 10 分 59 秒前まで `追いついた` にしない。review/code.md R1）。
/// 作られた時刻が今より 1 分を越えて先の記録は、呼ぶ前に除いてある（`query_last_received_statuses`）。
/// その記録が届いた時刻も今から 10 分以内であることを求める（時計の進んだ端末が
/// 送るのをやめた後に `追いついた` を出し続けない。review/code.md R2）。
pub(crate) fn last_received_position_status(
    now: chrono::DateTime<chrono::Utc>,
    created: chrono::DateTime<chrono::Utc>,
    received: chrono::DateTime<chrono::Utc>,
) -> &'static str {
    let window = chrono::Duration::minutes(10);
    if now - created <= window && now - received <= window {
        "追いついた"
    } else {
        "まだ"
    }
}

/// 取り込み器の内部の App が持つ画面の合言葉。**HTTP に出さない**ので使われない（ログインの口を通らない）。
#[cfg_attr(test, allow(dead_code))]
const INTERNAL_WEB_PASSWORD: &str = "archive-internal-not-served";
/// 内部の App のログインの印の鍵。ログインの口を通らないので印は作られない（`INTERNAL_WEB_PASSWORD` と同じ）。
#[cfg_attr(test, allow(dead_code))]
const INTERNAL_WEB_SESSION_KEY: &str = "archive-internal-session-key";

#[derive(Clone, Debug)]
pub struct App {
    /// 組み立て時の版番号から決まるサーバの系統（D1）。
    channel: Channel,
    pool: sqlx::PgPool,
    /// **試験が時刻を差し込む口**（tasks 2.4「試験は時刻を差し込めるようにする」）。
    ///
    /// `None` なら本物の時計。これが無いと、`Asia/Tokyo` で日を切っていることを
    /// **ハンドラの高さで確かめられない** —— UTC に変えても、両者の日付が違う
    /// 00:00〜09:00 JST の 9 時間以外はテストが通ってしまう（review/code.md R4）。
    #[cfg(test)]
    now: Option<chrono::DateTime<chrono::Utc>>,
    /// 照らす値・印の材料・共有の値を一組で差し替える置き場（D1）。
    secrets: std::sync::Arc<std::sync::RwLock<web_session::SharedSecrets>>,
    /// 画面のログインの設定と失敗の数（ST28 / design D3 / D17 / D18）。
    login: web_session::WebLogin,
    /// 読み出しの記録を書く口（ST28 / design D8）。
    access: access_log::AccessLog,
    /// 位置を受け入れた日の滞在を作り直す口（ST16 / design D5）。
    stays: StayRebuilder,
    /// 取り込み器が「いま読んでいる書庫」を書く場所（ST12 / design D12）。
    /// **台帳からは出ない**ので、読み手と同じ実体をここで持つ。
    reading: archive::worker::ReadingState,
    /// サーバを起こした単調時計の時点（途切れの判定を待つ間の起点。ST14 / design D5）。壁時計の変更に左右されない。
    started: std::time::Instant,
    /// 試験が差し込む起動時刻（`now` と同じ壁時計で経過を測る）。本番は常に `None`。
    #[cfg(test)]
    started_at: Option<chrono::DateTime<chrono::Utc>>,
    /// 起動してから途切れを判定しない間。既定は `outage::OUTAGE_WARMUP`（縦串の試験だけが縮める）。
    warmup: std::time::Duration,
    /// 書き出しの設定と差し替え口（ST33 / design D2）。
    export: export::ExportConfig,
    /// 走っている書き出し（同時に 1 本。ST33 / design D2）。
    exports: export::ExportJobs,
    /// 原本の置き場 D-02 の設定（ST09 / design D10）。
    media: media::MediaConfig,
    /// 原本の毎週の確かめの結果（#611）。確かめの仕事と同じ実体。
    originals_check: originals_check::OriginalsCheck,
    /// 原本とバックアップのドライブの空きの監視の設定（CH30 D7（仮））。測らない設定なら `None`。
    storage_watch: Option<storage_watch::WatchConfig>,
    /// 状態の口が読むバックアップの置き場の設定（ST30 / design D28（仮））。設定を読めなければ `None`。
    backup: Option<backup::run::BackupConfig>,
    /// 予定の仕事が書くバックアップの様子（CH39 D4（仮））。
    backup_state: backup::BackupState,
    /// 夜の書き直しとバックアップが共有する錠。
    pub(crate) maintenance: purge_compaction::MaintenanceLock,
    /// 今すぐの要求を 1 つだけ待たせるゲート。
    pub(crate) backup_now: backup::NowGate,
    /// 予定の送りと今すぐ送るが共有する送り手。
    pub(crate) backup_sender: backup::SenderSlot,
    /// 戻せるかの試しを 1 つだけ走らせるゲート（#610）。
    pub(crate) restore_trial: offsite::trial::TrialGate,
    /// 受け口が受け付けた件数の箱（1 時間ごとのログ。CH35 / design D10（仮））。
    tally: ingest_tally::IngestTally,
    /// S-01 が受け付ける契約の版（ST50 / design D4）。本番は定数のまま。設定や環境変数では変えられない。
    contract_version: u32,
    /// 受ける衛星向けの API の版の一覧（ST42 / design D8）。本番は埋め込んだ一覧のまま。
    satellite_versions: satellite_api::ApiVersions,
}

impl App {
    /// 起動時の組み立て。`web_password` は `check_web_password` を通ったもの。
    /// `channel` は入口が起動時に 1 回求めた系統（D1）。
    pub fn new(
        pool: sqlx::PgPool,
        token: String,
        web_password: &str,
        session_key: &str,
        session_max_age_days: u32,
        channel: Channel,
    ) -> Self {
        Self::with_login(
            pool,
            token,
            web_session::WebLogin::new(session_key, web_password, session_max_age_days),
            channel,
        )
    }

    fn with_login(
        pool: sqlx::PgPool,
        token: String,
        login: web_session::WebLogin,
        channel: Channel,
    ) -> Self {
        let secrets = std::sync::Arc::new(std::sync::RwLock::new(
            login
                .secrets
                .read()
                .expect("secret store poisoned")
                .with_api_token(token),
        ));
        let login = login.with_shared_secrets(secrets.clone());
        Self {
            channel,
            login,
            access: access_log::AccessLog::new(access_log::PgAccessSink(pool.clone())),
            pool,
            secrets,
            stays: StayRebuilder::real(),
            #[cfg(test)]
            now: None,
            reading: archive::worker::ReadingState::default(),
            started: std::time::Instant::now(),
            #[cfg(test)]
            started_at: None,
            warmup: outage::OUTAGE_WARMUP,
            export: export::ExportConfig::from_env(),
            exports: export::ExportJobs::default(),
            media: media::MediaConfig::none(),
            originals_check: originals_check::OriginalsCheck::default(),
            storage_watch: None,
            backup: None,
            backup_state: backup::BackupState::Off,
            maintenance: purge_compaction::MaintenanceLock::default(),
            backup_now: backup::NowGate::default(),
            backup_sender: std::sync::Arc::new(std::sync::Mutex::new(None)),
            restore_trial: offsite::trial::TrialGate::default(),
            tally: ingest_tally::IngestTally::default(),
            contract_version: contract_version::CONTRACT_VERSION,
            satellite_versions: satellite_api::ApiVersions::embedded(),
        }
    }

    /// 受ける衛星向けの API の版の一覧。
    pub fn satellite_versions(&self) -> &satellite_api::ApiVersions {
        &self.satellite_versions
    }

    /// 版の一覧を差し替えた複製。**試験だけ**（外す日を持つ版の S-01 を作る。ST42 design D8）。
    #[cfg(test)]
    pub(crate) fn with_satellite_versions(
        self,
        satellite_versions: satellite_api::ApiVersions,
    ) -> Self {
        Self {
            satellite_versions,
            ..self
        }
    }

    /// 系統を差し替えた複製。**試験だけ**が使う。
    #[cfg(test)]
    pub(crate) fn with_channel(self, channel: Channel) -> Self {
        Self { channel, ..self }
    }

    /// 契約の版を差し替えた複製。**試験だけ**（版 2 以上の S-01 を作る。ST50 design D4）。
    #[cfg(test)]
    pub(crate) fn with_contract_version(self, contract_version: u32) -> Self {
        Self {
            contract_version,
            ..self
        }
    }

    /// 原本の置き場を差し替えた複製（起動の環境変数と試験）。
    pub fn with_media(self, media: media::MediaConfig) -> Self {
        Self { media, ..self }
    }

    /// 原本の確かめの結果を差し替えた複製（起動処理と試験）。
    pub fn with_originals_check(self, originals_check: originals_check::OriginalsCheck) -> Self {
        Self {
            originals_check,
            ..self
        }
    }

    /// 空きの監視の設定を差し替えた複製（`GET /media/storage` が測る先と記録の場所。起動の環境変数と試験）。
    pub fn with_storage_watch(self, storage_watch: Option<storage_watch::WatchConfig>) -> Self {
        Self {
            storage_watch,
            ..self
        }
    }

    /// 原本の受け取りを空きの下限で断っている状態（断り始めた時刻と断った回数。実行中だけ。CH30 D5（仮））。
    /// 断っている間は読むときにも空きを確かめ、戻っていれば断っている状態を終える（code.md R18）。
    pub fn media_storage_low(&self) -> media::StorageLow {
        self.media.storage_low_at(self.now())
    }

    /// 状態の口が読むバックアップの設定を差し替えた複製（起動の環境変数と試験）。
    pub fn with_backup(self, backup: Option<backup::run::BackupConfig>) -> Self {
        Self { backup, ..self }
    }

    pub(crate) fn with_backup_sender(self, backup_sender: backup::SenderSlot) -> Self {
        Self {
            backup_sender,
            ..self
        }
    }

    /// 予定の仕事の状態を差し替える（起動処理と試験）。
    pub fn with_backup_state(self, backup_state: backup::BackupState) -> Self {
        Self {
            backup_state,
            ..self
        }
    }

    /// 途切れを判定しない間を差し替えた複製。**起動の環境変数 `OUTAGE_WARMUP_SEC` だけが使う**。
    pub fn with_warmup(self, warmup: std::time::Duration) -> Self {
        Self { warmup, ..self }
    }

    /// 書き出しの置き場・遅延・差し替え口を差し替えた複製（試験。ST33 design D2）。
    #[cfg(test)]
    pub(crate) fn with_export(self, export: export::ExportConfig) -> Self {
        Self { export, ..self }
    }

    /// 書き出しの job が走っているか（夜の書き直しが始めるのを待つ判断。ST23 / design D11）。
    pub fn is_exporting(&self) -> bool {
        self.exports.running_view().is_some()
    }

    /// 取り込み器と `/archives/status` が同じ「いま読んでいる書庫」を見るように差し替える（ST12 / design D12）。
    pub fn with_reading(self, reading: archive::worker::ReadingState) -> Self {
        Self { reading, ..self }
    }

    /// テスト用。作り直しの口は本物を使う。画面の合言葉は試験の既定値、失敗の待ちは 0。
    #[cfg(test)]
    pub(crate) fn for_test(pool: sqlx::PgPool, token: &str) -> Self {
        let mut app = Self::new(
            pool,
            token.into(),
            "test-web-password-0123456789",
            "test-session-key-0123456789",
            0,
            build_channel(),
        );
        app.login.failure_delay = std::time::Duration::ZERO;
        app
    }

    /// 画面の合言葉と期限を差し替えた複製（試験が「合言葉を変えて起動し直す」ため）。
    #[cfg(test)]
    #[allow(clippy::inconsistent_struct_constructor)]
    pub(crate) fn with_web_login(self, web_password: &str, session_max_age_days: u32) -> Self {
        let current = self.secrets_snapshot();
        let secrets = std::sync::Arc::new(std::sync::RwLock::new(
            web_session::SharedSecrets::from_password(
                current.api_token().to_owned(),
                self.login.session_key_for_test(),
                web_password,
            ),
        ));
        let mut login = web_session::WebLogin::with_secrets(
            secrets.clone(),
            self.login.session_key_for_test(),
            session_max_age_days,
        );
        login.failure_delay = self.login.failure_delay;
        Self {
            login,
            secrets,
            ..self
        }
    }

    /// 保存した照らす値から、起動し直した形のログイン状態を作る。
    #[cfg(test)]
    #[allow(clippy::inconsistent_struct_constructor)]
    pub(crate) fn with_web_login_verifier(self, verifier: &str, session_max_age_days: u32) -> Self {
        let current = self.secrets_snapshot();
        let secrets = std::sync::Arc::new(std::sync::RwLock::new(
            web_session::SharedSecrets::from_verifier(
                current.api_token().to_owned(),
                self.login.session_key_for_test(),
                verifier,
            ),
        ));
        let mut login = web_session::WebLogin::with_secrets(
            secrets.clone(),
            self.login.session_key_for_test(),
            session_max_age_days,
        );
        login.failure_delay = self.login.failure_delay;
        Self {
            login,
            secrets,
            ..self
        }
    }

    /// ログインの印の鍵だけを差し替えた複製（試験が「鍵を変えて起動し直す」ため）。合言葉・期限・失敗の待ちは保つ。
    #[cfg(test)]
    #[allow(clippy::inconsistent_struct_constructor)]
    pub(crate) fn with_session_key(self, session_key: &str) -> Self {
        let login = self.login.with_session_key_for_test(session_key);
        let secrets = login.secrets.clone();
        Self {
            login,
            secrets,
            ..self
        }
    }

    #[cfg(test)]
    pub(crate) fn web_password_for_test(&self) -> &str {
        self.login.password_for_test()
    }

    #[cfg(test)]
    pub(crate) fn arm_login_cookie_insert_hold_for_test(
        &self,
    ) -> tokio::sync::futures::Notified<'_> {
        self.login.arm_cookie_insert_hold_for_test()
    }

    #[cfg(test)]
    pub(crate) fn release_login_cookie_insert_hold_for_test(&self) {
        self.login.release_cookie_insert_hold_for_test();
    }

    pub(crate) fn secrets_snapshot(&self) -> web_session::SharedSecrets {
        self.secrets.read().expect("secret store poisoned").clone()
    }

    pub(crate) fn replace_secrets(&self, secrets: web_session::SharedSecrets) {
        *self.secrets.write().expect("secret store poisoned") = secrets;
    }

    #[cfg(test)]
    pub(crate) fn replace_secrets_for_test(&self, token: &str, web_password: &str) {
        self.replace_secrets(web_session::SharedSecrets::from_password(
            token.to_owned(),
            self.login.session_key_for_test(),
            web_password,
        ));
    }

    /// いまの時刻。試験は `at()` で差し込める。
    pub(crate) fn now(&self) -> chrono::DateTime<chrono::Utc> {
        #[cfg(test)]
        if let Some(now) = self.now {
            return now;
        }
        chrono::Utc::now()
    }

    /// 読み出しの記録の口を差し替えた複製（書けないときの試験。design D8）。
    #[cfg(test)]
    pub(crate) fn with_access_sink(self, sink: impl access_log::AccessSink + 'static) -> Self {
        Self {
            access: access_log::AccessLog::new(sink),
            ..self
        }
    }

    /// サーバを起こした時刻を差し込んだ複製（途切れの判定を待つ間の試験。design D5）。
    #[cfg(test)]
    pub(crate) fn started(self, started_at: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            started_at: Some(started_at),
            ..self
        }
    }

    /// 起動してからの経過（単調時計。試験で起動時刻が差し込まれていれば `now()` との差）。
    fn uptime(&self) -> std::time::Duration {
        #[cfg(test)]
        if let (Some(at), Some(now)) = (self.started_at, self.now) {
            return (now - at).to_std().unwrap_or_default();
        }
        self.started.elapsed()
    }

    /// 時刻を差し込んだ複製（tasks 2.4）。
    #[cfg(test)]
    pub(crate) fn at(self, now: chrono::DateTime<chrono::Utc>) -> Self {
        Self {
            now: Some(now),
            ..self
        }
    }

    /// いまの `Asia/Tokyo` の日付。**日を引く式は `stay_store::jst_date` の 1 本だけ**。
    fn today(&self) -> chrono::NaiveDate {
        #[cfg(test)]
        if let Some(now) = self.now {
            return stay_store::jst_date(now);
        }
        today_jst()
    }
}

/// 作り直しの口が返す future。
pub type RebuildFuture =
    std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send>>;

/// 1 日ぶんの滞在を作り直す口（design D5）。
///
/// **差し替えられる形にしてある** —— 作り直しが失敗しても取り込みの応答が変わらないことを、
/// 表の権限を剥がさずに確かめるため（テストは開発 DB を共有するので、剥がすと他のテストの作り直しも落ちる。R21）。
#[derive(Clone)]
pub struct StayRebuilder(
    std::sync::Arc<
        dyn Fn(sqlx::PgPool, uuid::Uuid, chrono::NaiveDate) -> RebuildFuture + Send + Sync,
    >,
);

impl StayRebuilder {
    /// 本物（`stay_store::rebuild_day`）。
    pub fn real() -> Self {
        Self::from_fn(|pool, user, day| {
            Box::pin(async move { stay_store::rebuild_day(&pool, user, day).await.map(|_| ()) })
        })
    }

    /// 任意の関数から作る（テストで失敗を起こすため）。
    pub fn from_fn(
        f: impl Fn(sqlx::PgPool, uuid::Uuid, chrono::NaiveDate) -> RebuildFuture + Send + Sync + 'static,
    ) -> Self {
        Self(std::sync::Arc::new(f))
    }
}

impl std::fmt::Debug for StayRebuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StayRebuilder")
    }
}

/// 合言葉を突き合わせる。**一致した長さから内容が推測されない**
/// （spec「資格情報の比較を、一致した長さから内容が推測されない方法で行う」）。
///
/// 長さが同じなら、**最初の 1 バイトが違っても全部違っても同じ回数の比較を行う** ——
/// 早期 return を書くと、掛かった時間から「どこまで合っていたか」が漏れ、
/// 合言葉を 1 バイトずつ削り出せる。
///
/// **`subtle` に委ねてある**（review R7）。畳み込みを手で書いていたときは
/// `given == expected` に戻しても `cargo test` も `tools/smoke.sh` も緑のままで、
/// **この性質は単体テストでは捕まえられない**（時間を測らない限り観測できない）。
/// 早期打ち切りが書けない型に置き換えて、性質を構造で保証する。
///
/// **長さも先に比べない**（final review R9）。長さ違いで早く返すと、掛かった時間から合言葉の
/// 長さが漏れる。両方を SHA-256 にして同じ 32 バイトどうしを比べる（ダイジェストが一致するのは
/// 元が同じときだけ、とみなせる）。
pub fn token_matches(given: &str, expected: &str) -> bool {
    use sha2::{Digest as _, Sha256};
    use subtle::ConstantTimeEq as _;
    let given = Sha256::digest(given.as_bytes());
    let expected = Sha256::digest(expected.as_bytes());
    given.as_slice().ct_eq(expected.as_slice()).into()
}

/// 資格情報の種類だけを引く。**ログは出さない**。
async fn authorize_quiet(
    app: &App,
    headers: &HeaderMap,
    secrets: &web_session::SharedSecrets,
) -> Result<Option<web_session::Caller>, sqlx::Error> {
    let given = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    // 衛星の値を名乗る求めは、引けなければ印を見ずに 401（D19（仮））。引ければ印があっても衛星（D18（仮））
    if given.starts_with(satellite::CREDENTIAL_PREFIX) {
        let row: Option<(uuid::Uuid, uuid::Uuid)> = sqlx::query_as(
            "UPDATE core.satellite_credential c SET last_used_at = $2
               FROM core.satellite s
              WHERE c.token_sha256 = $1 AND c.revoked_at IS NULL
                AND s.id = c.satellite_id AND s.removed_at IS NULL
             RETURNING c.satellite_id, c.id",
        )
        .bind(web_session::sha256(given))
        .bind(app.now())
        .fetch_optional(&app.pool)
        .await?;
        return Ok(
            row.map(|(satellite, credential)| web_session::Caller::Satellite {
                satellite,
                credential,
            }),
        );
    }
    if token_matches(given, secrets.api_token()) {
        return Ok(Some(web_session::Caller::ApiToken));
    }
    if web_session::session_valid_with_secrets(app, headers, secrets).await? {
        return Ok(Some(web_session::Caller::WebSession));
    }
    Ok(None)
}

/// 1 つの求めについて 1 回だけ下した認可の判定（final review R3）。
///
/// 判定を段ごと（読み出しの記録・ハンドラ・印の出し直し）にやり直すと、その間にログアウトが
/// 割り込んだとき「記録は ok / 200、応答は 401」のように食い違う。最も外側の層
/// （`web_session::refresh_cookie`）が判定して [`AUTHN`] に置き、内側はそれを読む。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Authn {
    /// 判定できた（`None` は資格情報が認められなかった）。
    Decided(Option<web_session::Caller>),
    /// 判定そのもの（印の照会）が DB で失敗した。ログは判定の場で 1 回だけ出してある。
    LookupFailed,
}

tokio::task_local! {
    /// この求めの判定。`router()` を通らない呼び出し（ハンドラを直に呼ぶ試験）では無い。
    pub(crate) static AUTHN: Authn;
}

/// 判定を下す。DB の失敗は操作名つきでログに出し、`LookupFailed` にする。
pub(crate) async fn decide(app: &App, headers: &HeaderMap) -> Authn {
    let secrets = app.secrets_snapshot();
    decide_with_secrets(app, headers, &secrets).await
}

pub(crate) async fn decide_with_secrets(
    app: &App,
    headers: &HeaderMap,
    secrets: &web_session::SharedSecrets,
) -> Authn {
    match authorize_quiet(app, headers, secrets).await {
        Ok(c) => Authn::Decided(c),
        Err(e) => {
            internal_at("session.lookup", e);
            Authn::LookupFailed
        }
    }
}

/// この求めの判定。外側の層が下していればそれを使い、無ければここで下す。
pub(crate) async fn decided(app: &App, headers: &HeaderMap) -> Authn {
    match AUTHN.try_with(|a| *a) {
        Ok(a) => a,
        Err(_) => decide(app, headers).await,
    }
}

/// 資格情報を確かめて呼び出し元の種類を返す（design D1）。
/// API の合言葉（`Bearer`）か有効なログインの印（cookie）のどちらかで通る。無ければ 401。
async fn authorize(
    app: &App,
    headers: &HeaderMap,
) -> Result<web_session::Caller, (StatusCode, String)> {
    match decided(app, headers).await {
        Authn::Decided(Some(web_session::Caller::Satellite { .. })) => {
            return Err((StatusCode::FORBIDDEN, "forbidden".into()))
        }
        Authn::Decided(Some(caller)) => return Ok(caller),
        Authn::Decided(None) => {}
        Authn::LookupFailed => {
            return Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()))
        }
    }
    // **黙って断らない**（review/code.md の R27）。合言葉がずれた端末は 5 分ごとに
    // 401 を受け続け、画面には⑥「途絶」が並ぶ。それが「端末が死んだ」のか
    // 「合言葉がずれている」のかを分ける情報を、サーバは握っていながら捨てていた。
    // **出すのは「資格情報が有った／無かった」だけ** —— 値は載せない（製造準備 A-2）。
    tracing::warn!(
        kind = "unauthorized",
        credential_present = credential_present(headers, app.channel),
        "資格情報が一致しない"
    );
    Err((StatusCode::UNAUTHORIZED, "unauthorized".into()))
}

/// 401 のログの `credential_present`。空でない `Bearer` か、このサーバの印の cookie が付いていたか（値は見ない。製造準備 A-2）。
/// `authorize` と読み出しの記録の middleware が**同じ条件**で出す（ST44 final review R5）——
/// 画面の印の期限切れも、ずれた API の合言葉も「資格情報は有った」として、「何も付いていない」と分ける。
/// 同じ host のほかの cookie（tailscale・vite）や `Bearer` でない見出しは資格情報に数えない（/code-review R23）。
pub(crate) fn credential_present(headers: &HeaderMap, channel: Channel) -> bool {
    let bearer = headers
        .get_all(axum::http::header::AUTHORIZATION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|v| v.strip_prefix("Bearer ").is_some_and(|t| !t.is_empty()));
    bearer || web_session::cookie_token(headers, channel).is_some()
}

/// 取り込みを断った理由。**受け取った値は載せない**（design D5）——
/// 値をそのまま返すと、呼び出し元へ内容が反射する。
#[derive(Debug, Clone, Copy, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum IngestError {
    /// 項目が形として解釈できない（必須の欄が欠けている場合を含む）
    Malformed,
    /// 由来の分類が列挙のどれでもない
    UnknownOrigin,
    /// 登録簿に無い論理ソース
    UnknownSource,
    /// 原文が空、または DB に格納できないバイトを含む（`ingest::Invalid::Raw`）
    InvalidRaw,
    /// 「収集した」記録なのに端末識別子が無い（`ingest::Invalid::DeviceId`）
    MissingDeviceId,
    /// 登録簿が「記録ごと」と宣言したソースなのに外部識別子が無い（ST03 / 深掘り Q4 / Q18）
    MissingExternalId,
    /// 外部識別子（または対象の識別子）が空文字（ST03 / R12）
    EmptyExternalId,
    /// 終わりの 3 欄が一部だけ・ずれが範囲の外・タイムゾーン識別子が空か U+0000 を含む
    /// （ST41 / `ingest::Invalid::EndTime`）
    InvalidEndTime,
    /// S-01 が知らない最上位の欄を持つ（ST50 / D2）。収集アプリが捨てない種別
    UnknownField,
    /// 1 件の `contract_version` が S-01 の契約の版より新しいか、正の整数でない（ST50 / D4）。収集アプリが捨てない種別
    ContractUnsupported,
    /// 既に格納された記録と同じ収集側の識別子で、別の記録が届いた（ST03 / 深掘り Q5）。
    ///
    /// **正常系では一生出ない** —— Q14 で収集側の識別子は毎回新しく振ると決めたので、
    /// この応答は**収集側の採番が壊れていることの印**として働く。
    IdReused,

    // --- 個人属性の主張だけに当たる 7 種別（ST19 / design D5。spec「形の合わない主張は受け付けない」）
    //
    // **置き場は spec の表**（spec-review R5 / R12）。ここは写しで、当たる条件は spec が持つ。
    /// 原文が JSON でない / 必須の欄が欠ける / 原文の主張の識別子が記録の識別子と違う /
    /// 原文の乱数が 128 bit に満たない
    MalformedClaim,
    /// 由来が「本人が書いた」でない / 端末識別子を持つ
    ClaimNotAuthored,
    /// 外部サービス上の識別子か対象の識別子を持つ
    ClaimHasExternalId,
    /// その利用者に無い種類
    UnknownAttributeKind,
    /// 値が、前後の空白を除いて空で、「なし」でもない
    InvalidClaimValue,
    /// 精度と日付の形が合わない / 暦に無い日付
    InvalidValidFrom,
    /// 取り消す主張が無い / 個人属性の主張でない / 別の利用者 / 別の種類 / 自分自身
    InvalidSupersedes,

    // --- 場所の記録だけに当たる 9 種別（ST21 / design D4（仮）。spec「形の合わない場所の記録は受け付けない」）
    //
    // **置き場は spec の表**。ここは写しで、当たる条件は spec が持つ。
    // `invalid_valid_from` は個人属性の主張と同じ種別を使う（同じ規則を呼ぶ。design D2）。
    /// 原文が JSON でない / 欄が欠ける・型が違う / 何を書くものか分からない /
    /// 原文の記録の識別子が記録の識別子と違う / 原文の乱数が 128 bit に満たない
    MalformedPlaceRecord,
    /// 由来が「本人が書いた」でない / 端末識別子を持つ
    PlaceRecordNotAuthored,
    /// 外部サービス上の識別子か対象の識別子を持つ
    PlaceRecordHasExternalId,
    /// 指す器がその利用者に無い
    UnknownPlace,
    /// 名前が、前後の空白を除いて空
    InvalidPlaceName,
    /// 緯度・経度が範囲の外 / 数でない / 座標系が WGS84 でない
    InvalidCoordinate,
    /// 変え方と、その場所の座標の有無・欄の組が合わない
    InvalidCoordChange,
    /// 直す先が無い・座標の記録でない・別の場所・別の利用者・自分自身
    InvalidCoordSupersedes,
    /// 広さが整数でない・範囲の外
    InvalidRadius,

    // --- 主観の記録だけに当たる 6 種別（ST17 / design D5。spec「形の合わない主観の記録は受け付けない」）
    //
    // **置き場は spec の表**。ここは写しで、当たる条件は spec が持つ。
    /// 原文が JSON でない / 必須の欄が欠ける / 識別子が違う / 乱数が 128 bit に満たない /
    /// 記入の日時が読めない / 記録の地域が `Asia/Tokyo`（+9:00）でない
    MalformedFeeling,
    /// 由来が「本人が書いた」でない / 端末識別子を持つ
    FeelingNotAuthored,
    /// 外部サービス上の識別子か対象の識別子を持つ
    FeelingHasExternalId,
    /// 快–不快が無い / 値が -2〜+2 の整数でない / 知らない尺度 / 同じ尺度が 2 つ
    InvalidScale,
    /// ひとことが NFC にして 2,000 文字を超える
    InvalidNote,
    /// 紐づけ先が合わない
    InvalidFeelingTarget,
}

impl From<feelings::FeelingInvalid> for IngestError {
    fn from(v: feelings::FeelingInvalid) -> Self {
        use feelings::FeelingInvalid as Bad;
        match v {
            Bad::Malformed => Self::MalformedFeeling,
            Bad::Scale => Self::InvalidScale,
            Bad::Note => Self::InvalidNote,
            Bad::Target => Self::InvalidFeelingTarget,
        }
    }
}

impl From<places::PlaceRecordInvalid> for IngestError {
    fn from(v: places::PlaceRecordInvalid) -> Self {
        use places::PlaceRecordInvalid as Bad;
        match v {
            Bad::Malformed => Self::MalformedPlaceRecord,
            Bad::Name => Self::InvalidPlaceName,
            Bad::Coordinate => Self::InvalidCoordinate,
            Bad::CoordChange => Self::InvalidCoordChange,
            Bad::ValidFrom => Self::InvalidValidFrom,
            Bad::Radius => Self::InvalidRadius,
        }
    }
}

impl From<attributes::ClaimInvalid> for IngestError {
    fn from(v: attributes::ClaimInvalid) -> Self {
        match v {
            attributes::ClaimInvalid::Malformed => Self::MalformedClaim,
            attributes::ClaimInvalid::Value => Self::InvalidClaimValue,
            attributes::ClaimInvalid::ValidFrom => Self::InvalidValidFrom,
        }
    }
}

impl From<ingest::Invalid> for IngestError {
    fn from(v: ingest::Invalid) -> Self {
        match v {
            ingest::Invalid::Origin => Self::UnknownOrigin,
            ingest::Invalid::Raw => Self::InvalidRaw,
            ingest::Invalid::DeviceId => Self::MissingDeviceId,
            ingest::Invalid::ExternalId => Self::EmptyExternalId,
            ingest::Invalid::EndTime => Self::InvalidEndTime,
        }
    }
}

/// 収集した記録の既定の感度（PERM-3「外部 AI に出してよい」）。
///
/// **`core.event.sensitivity` の DB 既定と同じ値でなければならない** ——
/// `default_sensitivity_matches_the_column` が DB 側の既定と突き合わせる
/// （片方だけ動くと、既定が黙って緩む側にも締まる側にも転びうる）。
pub const DEFAULT_SENSITIVITY: i32 = 1;

/// そのソースの既定の感度（design D3（仮））。
///
/// **取り込みの契約に感度の欄は足さない**（ST16 の Q3 と同じ向き）——
/// 足すと `record-envelope` と収集側の契約が動く。
///
/// **反転条件**: ST24 が登録簿に「ソースごとの既定の感度」を持たせたとき、
/// この分岐を登録簿の値へ移す（個人属性の値は 2 のまま）。
fn default_sensitivity(logical_source: &str) -> i32 {
    if logical_source == feelings::SOURCE {
        // 主観の記録は「ローカル AI まで」（design D3（仮））
        feelings::DEFAULT_SENSITIVITY
    } else if logical_source == attributes::SOURCE {
        // 個人属性の主張は「ローカル AI まで」（PERM-4 / 深掘り Q3）。主観・感情と同じ側
        attributes::DEFAULT_SENSITIVITY
    } else if logical_source == places::SOURCE {
        // 場所の記録は「外部 AI に出してよい」（深掘り Q3 / design D11（仮））。
        // **DB の既定と同じ値でも分岐として明示する** —— 黙って既定に乗らない
        places::DEFAULT_SENSITIVITY
    } else {
        DEFAULT_SENSITIVITY
    }
}

/// 送った 1 件ごとの結果。**送った順に並ぶ**ので、収集側は位置で対応づける
/// （design D12）。断られた項目には `id` が無い場合がある。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct IngestResult {
    /// 格納された記録の識別子。断られたときと、本人が収集を止めていた時間の記録で入れなかったとき（`accepted` は真）は null
    id: Option<uuid::Uuid>,
    /// 既に同じ 1 件があったか。再送しても行が増えないことの確認に使う（FR-22）
    duplicate: bool,
    /// 未送信から取り除いてよいか。収集側はこれだけを見る（design D9）
    accepted: bool,
    /// 断った理由の種別。受け付けたときは null
    error: Option<IngestError>,
    /// 止めていた時間の記録なので入れなかった（issue #612）。応答には載せない —— 収集アプリは `accepted` だけを見る。
    /// 読む側からは「`accepted` が真で `id` が null」がこれに当たる
    #[serde(skip)]
    paused: bool,
}

impl IngestResult {
    /// 止めていた時間の記録。**受理として返す** —— 断ると、収集アプリが同じ 1 件を送り続ける。
    fn paused() -> Self {
        Self {
            id: None,
            duplicate: false,
            accepted: true,
            error: None,
            paused: true,
        }
    }

    fn stored(id: uuid::Uuid, duplicate: bool) -> Self {
        Self {
            id: Some(id),
            duplicate,
            accepted: true,
            error: None,
            paused: false,
        }
    }

    fn rejected(id: Option<uuid::Uuid>, error: IngestError) -> Self {
        Self {
            id,
            duplicate: false,
            accepted: false,
            error: Some(error),
            paused: false,
        }
    }
}

/// HTTP の結果表現に依存せず、書庫の読み手が台帳へ数える格納結果。
///
/// `DuplicateOfDeleted` は通常の重複と分ける。削除済みの内容を戻さなかった事実は、
/// 台帳の `deleted_count` にしか残せず、後から記録本体からは導けないため。
#[derive(Debug, Clone)]
pub enum StoreOutcome {
    Inserted(uuid::Uuid),
    Duplicate(uuid::Uuid),
    DuplicateOfDeleted(uuid::Uuid),
    /// 本人が収集を止めていた時間の項目なので入れなかった
    Paused,
    Rejected(IngestError),
}

impl StoreOutcome {
    /// 格納で入った・重複だった DB の行の識別子（弾かれたら無い）。書庫の要求の識別子は読みごとに作り直すので、
    /// 格納の後に行を指すときはこちらを使う（重複のときは要求の識別子と違う。code.md R28）。
    pub fn row_id(&self) -> Option<uuid::Uuid> {
        match self {
            Self::Inserted(id) | Self::Duplicate(id) | Self::DuplicateOfDeleted(id) => Some(*id),
            Self::Paused | Self::Rejected(_) => None,
        }
    }
}

/// 書庫の読み手が差し替えられる格納口。
///
/// 失敗を注入する読み手は archive 側に置く。HTTP ハンドラを経由しないため、
/// 書庫の一部失敗をその冊子だけの失敗として扱える。
pub trait RecordSink: Send + Sync {
    fn store<'a>(
        &'a self,
        request: IngestRequest,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = anyhow::Result<StoreOutcome>> + Send + 'a>,
    >;
}

/// PostgreSQL へ本物の格納関門を通す `RecordSink`。
#[derive(Debug, Clone)]
pub struct PgSink {
    /// **1 度だけ作る**（final review R62）。1 件ごとに `App::new` していたときは、
    /// 百万件級の書庫で合言葉の検査の口まで毎件作り直していた。
    app: App,
}

impl PgSink {
    pub fn new(pool: sqlx::PgPool) -> Self {
        Self {
            app: internal_app(pool),
        }
    }
}

impl RecordSink for PgSink {
    fn store<'a>(
        &'a self,
        request: IngestRequest,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = anyhow::Result<StoreOutcome>> + Send + 'a>,
    > {
        Box::pin(store_with(&self.app, request))
    }
}

/// HTTP に出さない内部の App（取り込み器が格納関門を直に呼ぶ）。ログインの口も読み出しの記録も通らない。
fn internal_app(pool: sqlx::PgPool) -> App {
    #[cfg(test)]
    let app = App::for_test(pool, "archive-store");
    #[cfg(not(test))]
    let app = App::new(
        pool,
        "archive-store".into(),
        INTERNAL_WEB_PASSWORD,
        INTERNAL_WEB_SESSION_KEY,
        0,
        build_channel(),
    );
    app
}

/// JSON の解釈を終えた 1 件を既存の格納関門へ渡し、書庫用の結果へ写す。
///
/// HTTP の応答と拒否理由を変えずに、読み手が 1 件ごとの結果を数えられるようにする。
pub async fn store_one(
    pool: &sqlx::PgPool,
    request: IngestRequest,
) -> anyhow::Result<StoreOutcome> {
    store_with(&internal_app(pool.clone()), request).await
}

async fn store_with(app: &App, request: IngestRequest) -> anyhow::Result<StoreOutcome> {
    let pool = &app.pool;
    let result = ingest_request(app, request, Writer::Internal, Settle::Later, None)
        .await
        .map_err(|(_, message)| anyhow::anyhow!(message))?;
    if result.paused {
        return Ok(StoreOutcome::Paused);
    }
    match (result.id, result.duplicate, result.error) {
        (Some(id), false, None) => Ok(StoreOutcome::Inserted(id)),
        (Some(id), true, None) => {
            let deleted: Option<(uuid::Uuid,)> = sqlx::query_as(
                "SELECT id FROM core.event WHERE id = $1 AND deleted_at IS NOT NULL",
            )
            .bind(id)
            .fetch_optional(pool)
            .await?;
            Ok(if deleted.is_some() {
                StoreOutcome::DuplicateOfDeleted(id)
            } else {
                StoreOutcome::Duplicate(id)
            })
        }
        (_, _, Some(error)) => Ok(StoreOutcome::Rejected(error)),
        _ => anyhow::bail!("格納結果が不完全"),
    }
}

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct EventRow {
    id: uuid::Uuid,
    logical_source: String,
    event_time: chrono::DateTime<chrono::Utc>,
    tz_id: String,
    origin: String,
    /// 原文は**文字列**（design D16）。JSON 型で持つと DB が並びと表記を正規化する
    raw: String,
    /// 幅のある出来事の終わり（ST41）。終わりを持たない行には 3 欄とも鍵ごと無い（design D9）
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end_time: Option<chrono::DateTime<chrono::Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end_tz_offset_min: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end_tz_id: Option<String>,
}

/// 内容の鍵が同じ複数行を **1 件として読む形**（深掘り Q8 / 移行 `*_version_and_ledger`）。
///
/// 外部識別子を優先すると同じ内容の行が複数立ちうるので（Q6）、読む側が畳めないと
/// 画面と分析が二重になる。
///
/// **適用は後続 Story。** ST03 が作るのは置き場だけで、実際に使うのは
/// 閲覧・検索・AI・書き出しの各 Story（Q8 / レビュー R26）。期間指定の上書きは ST12。
/// ここで 4 か所へ当てにいくと、それぞれの Story が持つ判断を先取りすることになる。
pub const FOLDED_VIEW: &str = "core.event_folded";

/// 履歴に残した前の版を、**親と束ねた形でのみ**読む（深掘り Q21 / R49 / design D6）。
///
/// 履歴表を直に引くと、親の感度と削除が効かないまま前の版の本文が出る（実測）。
/// 本表が `core.event_live` で同じ危険を塞いでいるのと同じ手当て（製造準備 A-3）。
pub const VERSION_VIEW: &str = "core.event_version_live";

/// 既に格納されている 1 行のうち、取り込みの判断に要るもの。
///
/// **列名で受ける**（`FromRow`）。位置で受ける組にしていたときは 8 要素の型注釈になり、
/// 並びを 1 つ入れ替えても型が合ってしまう（`content_hash` と `raw` はどちらも `String`）。
#[derive(sqlx::FromRow)]
struct Stored {
    id: uuid::Uuid,
    content_hash: String,
    deleted_at: Option<chrono::DateTime<chrono::Utc>>,
    source_updated_at: Option<chrono::DateTime<chrono::Utc>>,
    event_time: chrono::DateTime<chrono::Utc>,
    raw: String,
    payload: serde_json::Value,
    external_ref: Option<String>,
    /// 出来事の時刻を読むための欄（R111）。更新で `event_time` と一緒に動くので、
    /// **前の値を履歴へ残すためにここで受ける**
    tz_offset_min: i32,
    tz_id: String,
    schema_version: i32,
    unit_system: String,
    crs: String,
    /// 終わりの 3 列（ST41）。更新で動くので、前の値を履歴へ残すためにここで受ける
    end_time: Option<chrono::DateTime<chrono::Utc>>,
    end_tz_offset_min: Option<i32>,
    end_tz_id: Option<String>,
    /// 部品の版（ST49）。更新で動くので、前の値を履歴へ残すためにここで受ける
    collector_version: Option<String>,
    web_version: Option<String>,
    server_version: Option<String>,
    /// 記録の契約の版（ST50）。更新で動くので、前の値を履歴へ残すためにここで受ける
    contract_version: Option<i32>,
}

/// 外部識別子をどの列へ置くか（深掘り Q24 / design D13）。
///
/// **「記録ごと」と宣言したソースだけが `external_id` を使う。**
/// 「対象ごと」「無し」のソースから識別子が届いたときは `external_ref` へ回す ——
/// `external_id` に入れると `event_dedup_ext` に載り、**同じ対象の 2 件目が
/// 一意違反で落ちる**（実測 R42）。捨てずに回すのは、捨てたものは復元できないから。
fn place_identifiers(
    kind: ingest::ExternalIdKind,
    req: &IngestRequest,
) -> (Option<String>, Option<String>) {
    if kind.deduplicates_by_external_id() {
        (req.external_id.clone(), req.external_ref.clone())
    } else {
        (
            None,
            req.external_ref.clone().or_else(|| req.external_id.clone()),
        )
    }
}

/// 場所の記録の、DB を見る 3 つの検査（器・座標の変え方・直す先。design D4（仮））。
///
/// **座標の記録では先頭で場所ごとの錠を取る** —— `first` を同時に 2 本送ったとき、
/// 両方が「まだ座標が無い」を見て 2 本入るのを止める（錠は記録を入れるまとまりの終わりまで）。
/// **再送は座標の有無で断らない**（`places::is_resend`）。
async fn place_state_error(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: uuid::Uuid,
    hash: &str,
    record: &places::PlaceRecord,
) -> Result<Option<IngestError>, (StatusCode, String)> {
    let is_coord = matches!(record.field, places::PlaceField::Coord { .. });
    if is_coord {
        places::lock_place(tx, record.place)
            .await
            .map_err(|e| internal_at("ingest.place_lock", e))?;
    }
    if places::is_resend(tx, user_id, hash)
        .await
        .map_err(|e| internal_at("ingest.place_resend", e))?
    {
        return Ok(None);
    }
    if !places::place_exists(tx, user_id, record.place)
        .await
        .map_err(|e| internal_at("ingest.place_exists", e))?
    {
        return Ok(Some(IngestError::UnknownPlace));
    }
    let places::PlaceField::Coord {
        change, supersedes, ..
    } = &record.field
    else {
        return Ok(None);
    };
    let has_coord = places::has_coord_record(tx, user_id, record.place)
        .await
        .map_err(|e| internal_at("ingest.place_coord", e))?;
    match change {
        // 初めての座標は、座標の記録が 1 件も無い場所にだけ。移るのは 1 件でもある場所だけ
        places::CoordChange::First if has_coord => {
            return Ok(Some(IngestError::InvalidCoordChange))
        }
        places::CoordChange::Move if !has_coord => {
            return Ok(Some(IngestError::InvalidCoordChange))
        }
        _ => {}
    }
    if let Some(target) = *supersedes {
        // **自分自身は直せない**
        let ok = target != record.id
            && places::coord_supersedes_is_valid(tx, user_id, record.place, target)
                .await
                .map_err(|e| internal_at("ingest.place_supersedes", e))?;
        if !ok {
            return Ok(Some(IngestError::InvalidCoordSupersedes));
        }
    }
    Ok(None)
}

/// 1 件を格納して結果を返す。**呼び出し側の誤りは Err ではなく `IngestResult` で返す** ——
/// まとめ送りの一部が不正でも、他の件は格納しなければならない（design D9）。
/// Err になるのはサーバ側の失敗（DB）だけ。
///
/// **1 件 1 トランザクション**（design D3）。Q10 / Q23 の門は制約トリガで
/// **COMMIT の瞬間に落ちる**ので、まとめ送りを 1 トランザクションにすると
/// 1 件の失敗が全件を巻き戻す —— ST01 の D9 / D19 に正面から反する。
async fn ingest_one(
    app: &App,
    item: &serde_json::Value,
    writer: Writer,
) -> Result<IngestResult, (StatusCode, String)> {
    // 収集側が採番した id だけは、形が壊れていても拾えるなら結果に載せる（対応づけの助けになる）
    let sent_id = crate::contract_version::sent_id(item);

    let req: IngestRequest = match serde_json::from_value(item.clone()) {
        Ok(r) => r,
        Err(_) => {
            // **元のエラーを載せない。** serde の文言は受け取った値を含むことがある（design D5）
            tracing::warn!(kind = "malformed", "解釈できない項目を断った");
            let result = IngestResult::rejected(sent_id, IngestError::Malformed);
            // 控えるのは収集アプリの API キーで届いた拒否だけ（画面のログインは控えない。spec record-envelope）
            if writer == Writer::Collector {
                rejected_item::track(&app.pool, "ingest", item, false, Some("malformed"))
                    .await
                    .map_err(|e| internal_at("rejected_item.ingest", e))?;
            }
            return Ok(result);
        }
    };
    let result = ingest_request(app, req, writer, Settle::InTx, Some(item)).await?;
    if !result.accepted && writer == Writer::Collector {
        let reason = result
            .error
            .and_then(|e| serde_json::to_value(e).ok())
            .and_then(|v| v.as_str().map(str::to_owned));
        rejected_item::track(&app.pool, "ingest", item, false, reason.as_deref())
            .await
            .map_err(|e| internal_at("rejected_item.ingest", e))?;
    }
    Ok(result)
}

/// 記録を書く側の種類（ST49 / D9）。部品の版を、どの列に入れるかを決める。
/// 要求の欄からは決めない —— 資格情報（`Caller`）から決める。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Writer {
    /// API の合言葉。要求の `client_version` は収集アプリの版
    Collector,
    /// 画面のログイン。要求の `client_version` は画面の版
    Web,
    /// S-01 の中の格納（書庫の取り込みなど）。要求の `client_version` はどこにも入れない
    Internal,
}

impl Writer {
    /// 資格情報の種類から決める。**`match` に `_` を置かない** —— `Caller` の種類が増えたら、
    /// ここで振り分けを決めないとコンパイルが落ちる（衛星の資格情報は `Collector` にも `Web` にもしない）。
    pub(crate) fn of(caller: web_session::Caller) -> Self {
        match caller {
            web_session::Caller::ApiToken => Self::Collector,
            web_session::Caller::WebSession => Self::Web,
            web_session::Caller::Satellite { .. } => Self::Internal,
        }
    }

    /// 要求の部品の版を `(collector_version, web_version)` に振り分ける。S-01 の版は要求に依らない。
    fn split(self, version: Option<String>) -> (Option<String>, Option<String>) {
        match self {
            Self::Collector => (version, None),
            Self::Web => (None, version),
            Self::Internal => (None, None),
        }
    }

    /// 収集アプリだけが送る報告（破棄の報告・原本の欠け）の `collector_version`。API の合言葉のときだけ入れる（D9・D14）。
    pub(crate) fn collector_version(self, version: Option<String>) -> Option<String> {
        self.split(version).0
    }
}

/// 入れた記録の後着の片付け（印と本文の消去。`stay_store::settle_arrival`）を、いつ行うか（ST23 / design D8（仮））。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Settle {
    /// 記録を入れたトランザクションの中（commit の前）。HTTP の取り込みの口
    InTx,
    /// ここでは片付けない（百万件級の書庫で 1 件ごとに錠を取らない）。書庫の後着の本文の消去は design D9 の別の Task の仕事で、
    /// いまの書庫の見回り（`mark_archive_arrivals`）は印を付けるだけ
    Later,
}

/// 解釈を終えた 1 件を格納する（`ingest_one` の本体）。
///
/// 取り込み器は要求を型のまま持っているので、ここを直に呼ぶ。JSON へ直して
/// `ingest_one` で読み戻していたときは、百万件級の書庫で 1 件ごとに往復していた（final review R62）。
///
/// `writer` が `Writer::Collector`（収集アプリの資格情報で届いた 1 件。ST50 / D1）のときだけ、記録の契約の版を
/// 1 件の欄の値（無ければ 1）にする。書庫の取り込み・滞在・画面では、契約の版は空のまま。
async fn ingest_request(
    app: &App,
    mut req: IngestRequest,
    writer: Writer,
    settle: Settle,
    rejected_item_value: Option<&serde_json::Value>,
) -> Result<IngestResult, (StatusCode, String)> {
    // 終わりの時刻はマイクロ秒に切り捨てた値を、比べる値にも格納する値にもする（ST41 / D7）
    req.truncate_end_to_micros();
    // 部品の版は資格情報で振り分ける（ST49 / D9）。要求の欄からは決めない
    let (collector_version, web_version) = writer.split(req.component_version());
    // **個人属性の主張は、ここで形を確かめる**（ST19 / design D5）。
    // 順は 形 → 由来と端末 → 外部識別子 → 値 → 「いつから」で、**DB を見る 2 つは
    // 記録を入れるのと同じまとまりの中**（下）。
    //
    // **一般の受け取り検査（`validate`）より先に見る** —— 由来が `collected` の主張は
    // `missing_device_id` ではなく `claim_not_authored`（spec の表）。一般の検査が先に当たると、
    // **主張でないものを主張として送った誤りが、端末識別子の欠落として返る**。
    // 原文が DB に格納できない（NUL・空）ことは `validate` が下で見る —— そこまでに行は入らない。
    //
    // 形（`malformed_claim`）だけ先に判定して、値と「いつから」の種別は
    // **由来と外部識別子を見た後**に返す —— 由来が違う主張は、値が何であれ主張ではない。
    let claim = if req.logical_source == attributes::SOURCE {
        let parsed = attributes::parse_claim(&req.raw, req.id);
        if matches!(parsed, Err(attributes::ClaimInvalid::Malformed)) {
            return Ok(IngestResult::rejected(
                Some(req.id),
                IngestError::MalformedClaim,
            ));
        }
        // **主張は「本人が書いた」記録で、端末は持たない**（design D1 / spec）——
        // 由来を見ないと、「派生させた」として入った主張に主張の錠ではなく別の規則が掛かる。
        // 地域のずれの範囲もここで断る（review/code.md R3。**主張の行は DB が削除を拒む**ので、
        // 一度入ると取り除くことも直すこともできない）。規則は 3 種類で共通（`authored_breach`）
        if let Some(breach) = req.authored_breach() {
            return Ok(IngestResult::rejected(
                Some(req.id),
                match breach {
                    ingest::AuthoredBreach::NotAuthored => IngestError::ClaimNotAuthored,
                    ingest::AuthoredBreach::HasExternalId => IngestError::ClaimHasExternalId,
                    ingest::AuthoredBreach::OffsetOutOfRange => IngestError::MalformedClaim,
                },
            ));
        }
        match parsed {
            Ok(c) => Some(c),
            Err(why) => return Ok(IngestResult::rejected(Some(req.id), why.into())),
        }
    } else {
        None
    };

    // **主観の記録も同じ向きで、ここで形を確かめる**（ST17 / design D5）。
    // 順は spec の表の上から（形 → 由来と端末 → 外部識別子 → 尺度 → ひとこと → 紐づけ先の形）。
    // 一般の検査（`validate`）より先に見る理由は主張と同じ。
    let feeling = if req.logical_source == feelings::SOURCE {
        let parsed = feelings::parse_feeling(&req.raw, req.id);
        let reject = |why: IngestError| Ok(IngestResult::rejected(Some(req.id), why));
        if matches!(parsed, Err(feelings::FeelingInvalid::Malformed))
            // 記録の地域は `Asia/Tokyo`（+9:00）に揃える（対象は Asia/Tokyo の日で区切る。D1）
            || req.tz_id != feelings::TARGET_TZ
            || req.tz_offset_min != feelings::TARGET_TZ_OFFSET_MIN
        {
            return reject(IngestError::MalformedFeeling);
        }
        // 地域は主観の側で `Asia/Tokyo` の +9:00 に限って上で見たので、共通の規則の地域のずれは当たらない。
        // `OffsetOutOfRange` の枝は match を閉じるためだけにある（届かない。届いても形の理由で断る側に倒す）。
        // 主観の順（地域が外部識別子より先）は `ch01_authored_feeling_offset_out_of_range_beats_external_id` が固定する（review/code.md R23）
        if let Some(breach) = req.authored_breach() {
            return reject(match breach {
                ingest::AuthoredBreach::NotAuthored => IngestError::FeelingNotAuthored,
                ingest::AuthoredBreach::HasExternalId => IngestError::FeelingHasExternalId,
                ingest::AuthoredBreach::OffsetOutOfRange => IngestError::MalformedFeeling,
            });
        }
        match parsed {
            Ok(f) => Some(f),
            Err(why) => return reject(why.into()),
        }
    } else {
        None
    };

    // **場所の記録も同じ向きで、ここで形を確かめる**（ST21 / design D4（仮））。
    // 順は 形 → 由来と端末 → 外部識別子 → 地域のずれ → 名前 / 座標 / 「いつから」/ 広さの値 →
    // 座標系 で、**DB を見る 3 つ（器・座標の変え方・直す先）は記録を入れるのと同じまとまりの中**（下）。
    // 一般の検査（`validate`）より先に見る理由は主張と同じ（由来が違う記録を端末識別子の欠落として返さない）。
    let place_record = if req.logical_source == places::SOURCE {
        let parsed = places::parse_place_record(&req.raw, req.id);
        let reject = |why: IngestError| Ok(IngestResult::rejected(Some(req.id), why));
        if matches!(parsed, Err(places::PlaceRecordInvalid::Malformed)) {
            return reject(IngestError::MalformedPlaceRecord);
        }
        // 地域のずれの範囲は主張と同じ理由（範囲外は受理された顔で格納され、読み出しから消える）
        if let Some(breach) = req.authored_breach() {
            return reject(match breach {
                ingest::AuthoredBreach::NotAuthored => IngestError::PlaceRecordNotAuthored,
                ingest::AuthoredBreach::HasExternalId => IngestError::PlaceRecordHasExternalId,
                ingest::AuthoredBreach::OffsetOutOfRange => IngestError::MalformedPlaceRecord,
            });
        }
        let record = match parsed {
            Ok(r) => r,
            Err(why) => return reject(why.into()),
        };
        if matches!(record.field, places::PlaceField::Coord { .. })
            && req.crs_or_default() != ingest::DEFAULT_CRS
        {
            return reject(IngestError::InvalidCoordinate);
        }
        Some(record)
    } else {
        None
    };

    // 受け取り時の検査はアプリ層で閉じる（design D5）。DB の制約に任せると 500 になり、
    // 呼び出し側から「自分の要求が悪い」と分からない。
    // **500 はまとめ送り全体を落とす** —— 1 件の恒久的な失敗が後続を永久に止める（design D20）。
    if let Err(invalid) = req.validate() {
        return Ok(IngestResult::rejected(Some(req.id), invalid.into()));
    }

    // 登録簿に無いソースは受け付けない。API を変えずにソースを増やすので（FR-61）、
    // 増やす操作は「登録簿へ 1 行 INSERT」だけになる。
    // **併せて外部識別子の粒度を読む**（深掘り Q13 / Q18）。
    // NUL を持つ名前は PostgreSQL の text に渡せず問い合わせが落ちる（500 で束の全体が止まる）。登録簿の名前は
    // NUL を持たないので、問い合わせずに登録簿に無いソースとして断る（review/code.md R37）
    if req.logical_source.contains('\0') {
        return Ok(IngestResult::rejected(
            Some(req.id),
            IngestError::UnknownSource,
        ));
    }
    let known: Option<(String, String)> = sqlx::query_as(
        "SELECT logical_source, external_id_kind FROM core.source WHERE logical_source = $1",
    )
    .bind(&req.logical_source)
    .fetch_optional(&app.pool)
    .await
    .map_err(|e| internal_at("ingest.source_lookup", e))?;
    let Some((_, kind_text)) = known else {
        return Ok(IngestResult::rejected(
            Some(req.id),
            IngestError::UnknownSource,
        ));
    };
    let kind = ingest::ExternalIdKind::from_registry(&kind_text);

    // **「記録ごと」と宣言したソースで識別子を欠けば受け付けない**（深掘り Q4 / Q18）。
    // 宣言を欠いたソースは `Record` に倒れるので、**書き忘れも同じくここで断られる**（Q16）——
    // 緩い側に倒すと、識別子なしで入った記録に後から識別子を足す手段が無い。
    if kind.deduplicates_by_external_id() && req.external_id.is_none() {
        return Ok(IngestResult::rejected(
            Some(req.id),
            IngestError::MissingExternalId,
        ));
    }

    let (external_id, mut external_ref) = place_identifiers(kind, &req);
    // **座標の記録には、どの場所のものかをサーバが `external_ref` に印す**（本文を消去しても残る列。
    // 錠が変化を拒む）。消去した記録も「座標の記録を持つ」に数えるため（`places::has_coord_record`）。
    // 送り主の外部識別子は場所の記録では断っているので、ここで上書きして失うものは無い。
    if let Some(p) = &place_record {
        if matches!(p.field, places::PlaceField::Coord { .. }) {
            external_ref = Some(places::coord_marker(p.place));
        }
    }
    let hash = content_hash(&req);
    // **記録の契約の版は、収集アプリの 1 件の欄の値（無ければ 1）。それ以外は空**（ST50 / D1・D10）。
    // 内容の鍵には入れない。要求の見出しの版は使わない
    // 版の範囲（1 以上・S-01 の版以下）は口の 1 件ごとの検査（`ItemGate`）が先に見ている。それでも列に収まらない値が
    // 来たら、黙って版 1 にせず `contract_unsupported` で断る（捨てない側。final review R12）
    let contract_version: Option<i32> = if matches!(writer, Writer::Collector) {
        match req.contract_version {
            None => Some(1),
            Some(v) => match i32::try_from(v) {
                Ok(n) if n >= 1 => Some(n),
                _ => {
                    // log-ok: 契約の版は整数の定数で、記録の値ではない（ST50 の規則）
                    tracing::warn!(
                        kind = "contract_unsupported",
                        requested = v,
                        "列に収まらない契約の版の 1 件を断った"
                    );
                    return Ok(IngestResult::rejected(
                        Some(req.id),
                        IngestError::ContractUnsupported,
                    ));
                }
            },
        }
    } else {
        None
    };
    // **`payload` だけを NFC に揃える。`raw` は受け取ったまま送る**（design D2 / FR-18）。
    // 原文のバイト列は一度変換すると二度と戻らない。
    //
    // **主張は送り主の解析済みを使わず、原文から組み直した値を入れる**（ST19 / design D1 / D4）——
    // 原文と解析済みがずれる経路を作らない。組み直した値に `nonce` は入っていない。
    //
    // **主観も同じ**（ST17 / design D1 / D4）。組み直した値に `nonce` は入っていない。
    let payload = match (&claim, &place_record, &feeling) {
        (Some(c), _, _) => c.payload.clone(),
        (None, Some(p), _) => p.payload.clone(),
        (None, None, Some(f)) => f.payload.clone(),
        (None, None, None) => ingest::to_nfc(&req.payload),
    };

    // **3 本を 1 トランザクションにまとめる**（review/code.md の R2）。
    // 別々の文にしていると、記録だけ入って稼働記録の加算が落ちた状態が作れる ——
    // そのあと収集側が再送しても記録は `duplicate` で弾かれ、加算は 0 のまま。
    // **その日の稼働記録は二度と戻らない**（引き直す経路が無い）。
    let mut tx = app
        .pool
        .begin()
        .await
        .map_err(|e| internal_at("ingest.begin", e))?;

    // **本人が止めていた時間の記録は、どの経路で届いても入れない**（issue #612）。収集アプリの送信も書庫もここを通る。
    // 稼働記録も収集開始日も動かさない（止めた時間に何かあった跡を残さない）。
    if pause::covers(&mut tx, &req)
        .await
        .map_err(|e| internal_at("ingest.pause", e))?
    {
        pause::remember_original(&mut tx, &req)
            .await
            .map_err(|e| internal_at("ingest.pause_original", e))?;
        if let Some(item) = rejected_item_value {
            rejected_item::track_in_tx(&mut tx, "ingest", item, true, None)
                .await
                .map_err(|e| internal_at("rejected_item.ingest", e))?;
        }
        tx.commit()
            .await
            .map_err(|e| internal_at("ingest.pause_commit", e))?;
        tracing::info!(
            kind = "ingest_paused",
            logical_source = %req.logical_source,
            "止めていた時間の記録なので入れなかった"
        );
        return Ok(IngestResult::paused());
    }

    // **主張の DB を見る検査は、記録を入れるのと同じまとまりの中**（design D5）。
    if let Some(c) = &claim {
        if !attributes_store::kind_exists(&mut tx, req.user_id, c.kind)
            .await
            .map_err(|e| internal_at("ingest.claim_kind", e))?
        {
            return Ok(IngestResult::rejected(
                Some(req.id),
                IngestError::UnknownAttributeKind,
            ));
        }
        if let Some(target) = c.supersedes {
            // **自分自身は取り消せない**（取り消しの輪が 1 件で閉じる）
            let ok = target != c.id
                && attributes_store::supersedes_is_valid(&mut tx, req.user_id, c.kind, target)
                    .await
                    .map_err(|e| internal_at("ingest.claim_supersedes", e))?;
            if !ok {
                return Ok(IngestResult::rejected(
                    Some(req.id),
                    IngestError::InvalidSupersedes,
                ));
            }
        }
    }

    // **主観の紐づけ先の DB を見る検査も、記録を入れるのと同じまとまりの中**（ST17 / design D5）。
    // 再送は検査し直さない（受理した記録を後から断らない）。
    if let Some(f) = &feeling {
        // 印の付け外し（`withhold`）と錠の順を揃える（利用者の錠 → 行ロック）。記録の書き込みで行ロックを持ってから錠を待つと、
        // 同じ紐づけ先の付け外しと互いの行を待って deadlock する。
        withhold::lock_user(&mut tx, req.user_id)
            .await
            .map_err(|e| internal_at("ingest.feeling_lock", e))?;
        if !feelings::is_resend(&mut tx, req.user_id, &hash)
            .await
            .map_err(|e| internal_at("ingest.feeling_resend", e))?
        {
            if let Some(why) =
                feelings::target_state_error(&mut tx, req.user_id, &f.target, req.event_time)
                    .await
                    .map_err(|e| internal_at("ingest.feeling_target", e))?
            {
                return Ok(IngestResult::rejected(Some(req.id), why.into()));
            }
        }
    }

    // **場所の記録の DB を見る検査も、記録を入れるのと同じまとまりの中**（ST21 / design D4（仮））。
    if let Some(p) = &place_record {
        if let Some(why) = place_state_error(&mut tx, req.user_id, &hash, p).await? {
            return Ok(IngestResult::rejected(Some(req.id), why));
        }
    }

    // **収集側の識別子の使い回しを格納の前に断る**（深掘り Q5）。
    // `id` は主キーなので、放っておくと重複違反で 500 になり**まとめ送り全体が落ちる**。
    let by_id: Option<(String, Option<String>, uuid::Uuid, String)> = sqlx::query_as(
        "SELECT content_hash, external_id, user_id, logical_source FROM core.event WHERE id = $1",
    )
    .bind(req.id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_at("ingest.id_lookup", e))?;
    if let Some((stored_hash, stored_ext, stored_user, stored_source)) = by_id {
        // 同じ 1 件の再送だけを通す。**それ以外は「同じ識別子で別の記録」**
        //
        // **外部識別子で畳むソースでは、内容の一致を求めない**（R112）。
        // 求めていたときは、更新で `content_hash` が動いた行に**元の到着が再送される**と
        // `id_reused` が誤爆した（応答を取り落とした端末が再送する正常な経路）——
        // 運用者は存在しない「端末の採番破損」を追い、収集側はその 1 件を恒久的な拒否として捨てる。
        // Q5 の 400 が印すべきものは「同じ `id` で**別の記録**」なので、
        // 外部識別子が一致するなら同じ記録の再送として通すのが正しい。
        let same_key = stored_user == req.user_id
            && stored_source == req.logical_source
            && stored_ext.as_deref() == external_id.as_deref();
        let same_record = same_key && (external_id.is_some() || stored_hash == hash);
        if !same_record {
            tracing::warn!(
                kind = "id_reused",
                logical_source = %req.logical_source,
                "同じ収集側の識別子で別の記録が届いた"
            );
            return Ok(IngestResult::rejected(Some(req.id), IngestError::IdReused));
        }
    }

    // **削除済みの内容は、どの外部識別子で届いても入れない**（深掘り Q3 / Q11 / Q19）。
    // 撃つのは外部識別子で畳む記録のときだけ（design D9）—— 畳まない記録は
    // `event_dedup_hash` が削除済みの行も含めて弾くので、この問い合わせは要らない。
    //
    // **ここで早く返さない。** 取り込まなかった 1 件でも「その日は収集が動いていた」は
    // 真なので、稼働記録の行と収集開始日は下で当てる（FR-33 / 扉 #14）。
    let mut blocked_by_deleted: Option<uuid::Uuid> = None;
    if ingest::needs_deleted_check(kind, external_id.as_deref()) {
        let erased: Option<(uuid::Uuid,)> = sqlx::query_as(
            "SELECT id FROM core.event
              WHERE user_id = $1 AND logical_source = $2 AND content_hash = $3
                AND deleted_at IS NOT NULL
              LIMIT 1",
        )
        .bind(req.user_id)
        .bind(&req.logical_source)
        .bind(&hash)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_at("ingest.deleted_lookup", e))?;
        blocked_by_deleted = erased.map(|(id,)| id);
        if blocked_by_deleted.is_some() {
            // **黙って落とさない**（R109 / HIGH-5）。取り込まなかったことが応答からは
            // 「重複」と区別できないので、サーバ側のログが唯一の観測点になる。
            // **値は載せない**（製造準備 A-2）—— 出すのはソース名と種別だけ。
            tracing::warn!(
                kind = "ingest_blocked_deleted",
                logical_source = %req.logical_source,
                has_external_id = external_id.is_some(),
                "削除済みの本文と一致したので取り込まなかった"
            );
        }
    }

    // **索引が 2 段なので、撃つ文も 2 通り**（design D1 / D2）。
    // `ON CONFLICT` は部分索引に対して**述語を文に書かないと当たらない** ——
    // 述語なしの `ON CONFLICT (logical_source, content_hash)` は
    // `there is no unique or exclusion constraint matching …` で文として落ちる（実測）。
    let insert_sql = if external_id.is_some() {
        "INSERT INTO core.event
           (id, user_id, logical_source, external_id, external_ref, device_id, origin,
            event_time, tz_offset_min, tz_id, schema_version, unit_system, crs,
            content_hash, raw, payload, source_updated_at, sensitivity,
            end_time, end_tz_offset_min, end_tz_id,
            collector_version, web_version, server_version, contract_version)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,
                 $22,$23,$24,$25)
         ON CONFLICT (user_id, logical_source, external_id) WHERE external_id IS NOT NULL
           DO NOTHING
         RETURNING id"
    } else {
        "INSERT INTO core.event
           (id, user_id, logical_source, external_id, external_ref, device_id, origin,
            event_time, tz_offset_min, tz_id, schema_version, unit_system, crs,
            content_hash, raw, payload, source_updated_at, sensitivity,
            end_time, end_tz_offset_min, end_tz_id,
            collector_version, web_version, server_version, contract_version)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,
                 $22,$23,$24,$25)
         ON CONFLICT (user_id, logical_source, content_hash) WHERE external_id IS NULL
           DO NOTHING
         RETURNING id"
    };
    let row: Option<(uuid::Uuid,)> = if blocked_by_deleted.is_some() {
        None
    } else {
        sqlx::query_as(insert_sql)
            .bind(req.id)
            .bind(req.user_id)
            .bind(&req.logical_source)
            .bind(&external_id)
            .bind(&external_ref)
            .bind(&req.device_id)
            .bind(&req.origin)
            .bind(req.event_time)
            .bind(req.tz_offset_min)
            .bind(&req.tz_id)
            .bind(req.schema_version)
            .bind(req.unit_system_or_default())
            .bind(req.crs_or_default())
            .bind(&hash)
            .bind(&req.raw)
            .bind(&payload)
            .bind(req.source_updated_at)
            // **ソースごとの既定の感度**（design D3（仮））。主張は「ローカル AI まで」
            .bind(default_sensitivity(&req.logical_source))
            .bind(req.end_time)
            .bind(req.end_tz_offset_min)
            .bind(&req.end_tz_id)
            .bind(&collector_version)
            .bind(&web_version)
            .bind(BUILD_STAMP)
            .bind(contract_version)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| internal_at("ingest.event_insert", e))?
    };

    // 畳まれたときは、**格納されている行**を引き直す（spec「結果に載せる識別子を、
    // 格納されている記録の識別子とする」/ R11）。送り主が名乗った識別子をそのまま返すと、
    // **DB に無い識別子が受理として返り**、後から突き合わせる手段が無い。
    // **止めたときも、その鍵で格納されている行を引き直す**（R106）。
    // 引かずに削除済みの行の識別子を返していたときは、**生きている行への更新を
    // 止めた場合に「利用者が消した別の行」の識別子が受理として返っていた** ——
    // spec の「結果に載せる識別子を、格納されている記録の識別子とする」に反し、
    // `core.event_live` からはその識別子が引けない。
    let mut folded = match row {
        Some(_) => None,
        None => load_stored(&mut tx, &req, &hash, external_id.as_deref()).await?,
    };

    // **錠の順は「稼働記録の行 → 滞在の錠 → 印の錠 → 記録の行ロック」**（ST24 / design D20（仮）の錠の順。code.md R46・R51）。
    // 稼働記録（`core.coverage` の upsert と収集開始日）は、外部識別子の更新が印の錠を取るより**前に**書く。
    // 新しく入る行は稼働記録の行ロックを持ってから（位置なら滞在の錠、それから）印の錠を取るので、更新が
    // 「印の錠 → 稼働記録」の順で取ると、同じ利用者・同じソース・同じ日の取り込みと互いの錠を待って deadlock する。
    // 件数は `row.is_some()` だけで決まるので、更新の判定より前に書いても値は変わらない。
    // 稼働記録は取り込みと同じ関門で更新する。別経路にすると
    // 「データが無いのは収集が止まっていたのか」が後から区別できなくなる（FR-33）。
    // **件数は新しく入った行だけ数える**（design D13 / 正典「新しく入った記録の数」）——
    // **更新は「新しく入った」ではない**ので 0 件。
    // 行そのものは重複でも立てる。「その日は収集が動いていた」は重複の到着でも真だから。
    //
    // **日は `Asia/Tokyo` で切る**（ST02 の深掘り Q2 / design D1）。
    sqlx::query(&format!(
        "INSERT INTO core.coverage (user_id, logical_source, day, event_count)
         VALUES ($1, $2, ($3 AT TIME ZONE '{DAY_TZ}')::date, $4)
         ON CONFLICT (user_id, logical_source, day)
         DO UPDATE SET event_count = core.coverage.event_count + $4"
    ))
    .bind(req.user_id)
    .bind(&req.logical_source)
    .bind(req.event_time)
    .bind(i32::from(row.is_some()))
    .execute(&mut *tx)
    .await
    .map_err(|e| internal_at("ingest.coverage_upsert", e))?;

    // 収集開始日は**いちばん古い記録が作られた日**（FR-79 / 第 6 回 Q24 / 第 7 回 Q26）。
    // 重複でも当てる —— 同じ記録の再送でも「その日に取られた」ことは変わらない。
    coverage::touch_started_on(
        &mut *tx,
        &req.logical_source,
        req.event_time,
        coverage::Arrival::Record,
    )
    .await
    .map_err(|e| internal_at("ingest.started_on", e))?;

    // 外部サービス由来の更新かどうか（深掘り Q1）。**内容の鍵が違えば更新**
    let mut outcome = Update::NotApplicable;
    if let Some(stored) = &mut folded {
        if blocked_by_deleted.is_some() {
            outcome = Update::SkippedDeletedContent;
        } else if external_id.is_some() && is_update(stored, &req, &hash) {
            // 印の錠を、既存の行を書き換える（行ロックを持つ）**前に**取る（code.md R46）。錠の順は印の付け外しと同じ
            // （印の錠 → 行ロック）。後の `recheck_updated` で初めて取ると、同じ行（とその畳む仲間・離席の対）の付け外しと
            // 互いの錠を待って deadlock する。書庫の格納（`Settle::Later`）は見直しをしないので取らない（R20・R28）
            if settle == Settle::InTx {
                withhold::lock_user(&mut tx, req.user_id)
                    .await
                    .map_err(|e| internal_at("ingest.update_lock", e))?;
            }
            // 停止で隠した記録が、止めた時間の外へ動いた（この到着は守りを通っている）。古い到着では戻さない（issue #612）
            let stale = matches!((req.source_updated_at, stored.source_updated_at), (Some(a), Some(b)) if a < b);
            if stored.deleted_at.is_some()
                && !stale
                && pause::release_moved(&mut tx, req.user_id, stored.id)
                    .await
                    .map_err(|e| internal_at("ingest.pause_moved", e))?
            {
                stored.deleted_at = None;
            }
            outcome = apply_external_update(
                &mut tx,
                stored,
                &req,
                &hash,
                &payload,
                (&collector_version, &web_version),
                contract_version,
            )
            .await?;
        } else if external_id.is_some() {
            // **内容は同じでも更新時刻だけ新しい到着で、水位を進める**（R113）。
            // 進めないと、その後に届く**中間の時刻**の版が「新しい」と判定されて
            // 内容が過去へ動く（より新しい版を一度見ているのに戻る）。
            // 内容が変わらないので門は素通しし、履歴も要らない。
            outcome = advance_watermark(&mut tx, stored, &req).await?;
        }
    }
    if outcome.was_skipped() {
        // **捨てた側もログに残す**（R110）。当たった側だけを出していたときは、
        // 「本当の重複」「更新を当てた」「削除済みなので捨てた」「古いので捨てた」の
        // 4 つが応答から区別できないうえ、**捨てた側だけログにも残らなかった。**
        tracing::warn!(
            kind = "ingest_update_skipped",
            logical_source = %req.logical_source,
            reason = outcome.reason(),
            "外部サービス由来の更新を当てなかった"
        );
    }

    // **新しく入った記録だけ**、消した滞在の時間帯に入るかをこのまとまりの中で見て、印と本文の消去を同じ commit にする
    // （ST23 / design D8（仮）。位置でない記録は何もしない）。応答は変えない。
    //
    // **外部識別子の更新（`Update::Applied`）で時刻が本文を消した時間帯へ移った行は、ここでは扱わない（範囲外。final review R13）。**
    // 更新は新しく届いた記録ではなく既にある記録を動かすもので、その前の版（動く前の時刻と本文）は本人が確認で見た範囲に無い。
    // ここで本文を消すと前の版まで消え（`erase_bodies` は前の版も消す）、見せていない記録の本文が戻らなくなる（D13 と同じ向き）。
    // spec の後着の Scenario も新しく入った記録だけを持つ（D8）。その行は、その日の作り直し（`rebuild_day` の
    // `mark_late_arrivals`。印だけ）で `user:late` が付いて隠れる。書庫の位置・項目なら、書庫の見回り
    // （`mark_archive_arrivals`）が本文を残した `user:late` の行の本文と前の版も消して台帳に積む。
    // 位置の記録か（基準を読む）は 1 回だけ求め、後着の片付けと印で分け合う（ST24 / code.md R14）。
    // 書庫の格納（`Settle::Later`）では求めない —— 後着の片付けも時間帯の印も、格納の直後に書庫の見回り
    // （`mark_archive_arrivals`）がまとめて付ける（design D20（仮）の書庫の置き場）。1 件ごとに基準を読み錠を取らない（code.md R20）
    let located = row.is_some()
        && settle == Settle::InTx
        && stay_store::is_located_arrival(&mut tx, &req)
            .await
            .map_err(|e| internal_at("ingest.located", e))?;
    if row.is_some() && settle == Settle::InTx {
        stay_store::settle_arrival(&mut tx, &req, located)
            .await
            .map_err(|e| internal_at("ingest.settle_arrival", e))?;
    }

    // 有効な印の時間帯か、印を持つ滞在の時間に入る位置の記録は、保存と同じまとまりで印を持つ（ST24 / design D20（仮）・D29（仮））。
    // 作り直しの成否に依らない。応答は変えない。書庫の格納では `located` が偽なので何もしない（上のとおり見回りが付ける）。
    if row.is_some() {
        withhold::mark_ingested(&mut tx, &req, located)
            .await
            .map_err(|e| internal_at("ingest.withhold_span", e))?;
    }

    // 印のある離席の記録の対（離席した / 戻った）が後から届いたら、保存と同じまとまりで印を持つ（ST24 / design D35（仮））。応答は変えない。
    if row.is_some() {
        withhold::inherit_idle_pair_mark(&mut tx, &req)
            .await
            .map_err(|e| internal_at("ingest.idle_pair_withhold", e))?;
    }

    // 畳んで 1 件に見える同じ記録（同じ内容ハッシュ・2 台の PC の同じ訪問）に 1 件の印があれば、後から届いた行も
    // 保存と同じまとまりで印を持つ（ST24 / design D38・Q6）。応答は変えない。
    // 書庫の格納（`Settle::Later`）では 1 件ごとに印の錠を取らない —— 格納の直後に書庫の見回り
    // （`mark_archive_arrivals`）がまとめて継ぐ（code.md R20・R28）
    if row.is_some() && settle == Settle::InTx {
        withhold::inherit_fold_mark(&mut tx, &req)
            .await
            .map_err(|e| internal_at("ingest.fold_withhold", e))?;
    }

    // 外部識別子の一致で既存の行を書き換えた（`Update::Applied`）ときも、書き換えた後の行で印を見直す（ST24 / code.md R43。
    // design D20（仮））。時刻が時間帯へ移った・内容ハッシュが変わって印のある仲間に入ったのに印なしで残ると、衛星へ出る。
    // 印を足すだけなので、上の後着の片付け（本文を消す。final review R13 で範囲外）とは別に扱う。書庫の格納は見回りが拾う。
    // 判定に使う値（時刻・本文・正規化した payload）は、届いた要求でなく**書き換えた後の DB の行**から読む（code.md R50）。
    if let (Update::Applied, Some(stored), Settle::InTx) = (&outcome, &folded, settle) {
        let (event_time, raw, payload, end_time): (
            chrono::DateTime<chrono::Utc>,
            String,
            serde_json::Value,
            Option<chrono::DateTime<chrono::Utc>>,
        ) = sqlx::query_as(
            "SELECT event_time, raw, payload, end_time FROM core.event WHERE id = $1",
        )
        .bind(stored.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_at("ingest.update_reread", e))?;
        let updated = IngestRequest {
            id: stored.id,
            event_time,
            raw,
            payload,
            end_time,
            ..req.clone()
        };
        withhold::recheck_updated(&mut tx, &updated)
            .await
            .map_err(|e| internal_at("ingest.update_withhold", e))?;
    }

    // 印のある紐づけ先に書いた気分の記録は、保存と同じまとまりで印を持つ（ST24 / design D30（仮））。応答は変えない。
    if let (Some(f), Some(_)) = (&feeling, &row) {
        withhold::inherit_feeling_mark(&mut tx, req.user_id, req.id, &f.target)
            .await
            .map_err(|e| internal_at("ingest.feeling_withhold", e))?;
    }

    if let Some(item) = rejected_item_value {
        // Accepted ingest and its rejected-item cleanup share the same transaction.
        // A cleanup failure therefore rolls the event back instead of returning 500
        // after the event has already been committed.
        let accepted = row.is_some() || folded.is_some() || blocked_by_deleted.is_some();
        rejected_item::track_in_tx(&mut tx, "ingest", item, accepted, None)
            .await
            .map_err(|e| internal_at("rejected_item.ingest", e))?;
    }

    // **門はここで落ちる**（design D4）。制約トリガは `DEFERRABLE INITIALLY DEFERRED` で、
    // 履歴を書かない書き換えは COMMIT の瞬間に拒まれる。
    tx.commit()
        .await
        .map_err(|e| internal_at("ingest.commit", e))?;

    if matches!(outcome, Update::Applied) {
        tracing::info!(
            kind = "ingest_update",
            logical_source = %req.logical_source,
            "外部サービス由来の更新で前の版を履歴へ移した"
        );
    }
    // **`accepted: true` に載せる識別子は、必ず DB から引いたもの**（R101 / spec の MODIFIED）。
    // 送り主が名乗った識別子を返す分岐を 1 つも残さない —— 残すと、
    // spec 自身が名指しした事故（「DB に無い識別子が受理として返っていた」）が
    // 到達可能になった瞬間に復活する。
    Ok(match (row, folded, blocked_by_deleted) {
        (Some((id,)), _, _) => IngestResult::stored(id, false),
        (None, Some(stored), _) => IngestResult::stored(stored.id, true),
        // その鍵の行は無いが、削除済みの本文と一致したので取り込まなかった。
        // **受理として返す**（Q3）—— 返さないと同じ 1 件が永久に送られ続ける
        (None, None, Some(id)) => IngestResult::stored(id, true),
        // 畳まれたのに引き直せず、削除済みでもない。**構造上ここには来ない**
        // （`load_stored` が `None` を返すのは行が無いときだけで、そのときは挿入が通る）。
        // 来たら 500 にする —— 黙って送り主の識別子を返すより、うるさく落ちるほうがよい
        (None, None, None) => {
            return Err(internal_at(
                "ingest.folded_row_vanished",
                sqlx::Error::RowNotFound,
            ))
        }
    })
}

/// その鍵で既に格納されている行を引き直す。**無ければ `None`。**
///
/// 外部識別子で畳んだときはその識別子で、内容の鍵で畳んだときは鍵で引く ——
/// **畳んだ索引と同じ条件で引かないと、別の行を指しうる**。
///
/// 挿入が畳まれたときは必ず在る。**削除済みの本文で止めたときは無いことがある**
/// （その外部識別子の行がまだ無い場合）—— そこで `fetch_one` にしていると 500 になる。
async fn load_stored(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    req: &IngestRequest,
    hash: &str,
    external_id: Option<&str>,
) -> Result<Option<Stored>, (StatusCode, String)> {
    let sql = if external_id.is_some() {
        "SELECT id, content_hash, deleted_at, source_updated_at, event_time, raw, payload,
                external_ref, tz_offset_min, tz_id, schema_version, unit_system, crs,
                end_time, end_tz_offset_min, end_tz_id,
                collector_version, web_version, server_version, contract_version
           FROM core.event
          WHERE user_id = $1 AND logical_source = $2 AND external_id = $3"
    } else {
        "SELECT id, content_hash, deleted_at, source_updated_at, event_time, raw, payload,
                external_ref, tz_offset_min, tz_id, schema_version, unit_system, crs,
                end_time, end_tz_offset_min, end_tz_id,
                collector_version, web_version, server_version, contract_version
           FROM core.event
          WHERE user_id = $1 AND logical_source = $2 AND content_hash = $3
            AND external_id IS NULL"
    };
    let key = external_id.map_or(hash, |e| e);
    sqlx::query_as::<_, Stored>(sql)
        .bind(req.user_id)
        .bind(&req.logical_source)
        .bind(key)
        .fetch_optional(&mut **tx)
        .await
        .map_err(|e| internal_at("ingest.stored_lookup", e))
}

/// 外部の識別子のある記録で、保存済みの版と違う版が届いたか（ST41 / D7・D18）。
///
/// 内容の鍵が違えば更新。鍵が同じでも、**終わりを持つ到着の終わりが違えば**更新にする。
/// 比べるのは `end_time` だけ（ずれと TZ だけの違いは更新にしない）。
/// 終わりを持たない到着は、内容が同じなら更新にしない —— 応答を取り落とした送り手の再送で
/// 入った終わりが消えないように（D18（仮））。
/// `req.end_time` は取り込みの入口でマイクロ秒に切り捨て済みなので、そのまま比べられる。
fn is_update(stored: &Stored, req: &IngestRequest, hash: &str) -> bool {
    stored.content_hash != hash || (req.end_time.is_some() && stored.end_time != req.end_time)
}

/// 外部サービス由来の更新を当てたか、当てなかったならなぜか（R110）。
///
/// **当てなかったことが応答から見えない**ので、理由を持ち帰ってログに出す ——
/// 「本当の重複」「更新を当てた」「削除済みなので捨てた」「古いので捨てた」が
/// どれも `accepted: true` / `duplicate: true` で返る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Update {
    /// 更新の経路ではない（新規の挿入、または内容が同じ再送）
    NotApplicable,
    /// 当てた。前の版は履歴にある
    Applied,
    /// 内容は同じで、外部サービス側の更新時刻だけを進めた
    WatermarkAdvanced,
    /// 削除済みの行だった（Q11。削除が勝つ）
    SkippedDeleted,
    /// 新しい内容が、別の削除済みの本文と一致した（Q19）
    SkippedDeletedContent,
    /// 届いた更新時刻が保存済みより古い（Q20）
    SkippedStale,
}

impl Update {
    fn was_skipped(self) -> bool {
        matches!(
            self,
            Self::SkippedDeleted | Self::SkippedDeletedContent | Self::SkippedStale
        )
    }

    fn reason(self) -> &'static str {
        match self {
            Self::NotApplicable => "not_applicable",
            Self::Applied => "applied",
            Self::WatermarkAdvanced => "watermark_advanced",
            Self::SkippedDeleted => "deleted_row",
            Self::SkippedDeletedContent => "deleted_content",
            Self::SkippedStale => "stale",
        }
    }
}

/// 内容は同じで、外部サービス側の更新時刻だけが新しい到着で**水位を進める**（R113）。
///
/// 進めないと、その後に届く**中間の時刻**の版が「新しい」と判定されて内容が過去へ動く。
/// 内容が変わらないので門（design D4）は素通しし、履歴も要らない。
async fn advance_watermark(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    stored: &Stored,
    req: &IngestRequest,
) -> Result<Update, (StatusCode, String)> {
    let Some(incoming) = req.source_updated_at else {
        return Ok(Update::NotApplicable);
    };
    if stored.deleted_at.is_some() || stored.source_updated_at.is_some_and(|k| incoming <= k) {
        return Ok(Update::NotApplicable);
    }
    sqlx::query("UPDATE core.event SET source_updated_at = $2 WHERE id = $1")
        .bind(stored.id)
        .bind(incoming)
        .execute(&mut **tx)
        .await
        .map_err(|e| internal_at("ingest.watermark_update", e))?;
    Ok(Update::WatermarkAdvanced)
}

/// 外部サービス由来の更新を当てる（深掘り Q1 / Q11 / Q20）。
///
/// **前の版を履歴へ書いてから本表を書き換える。** 門（design D4）は
/// 同じトランザクションに**更新前の版**の履歴行があることを COMMIT の瞬間に見るので、
/// 履歴を書き忘れた書き換えは DB の側で落ちる。
async fn apply_external_update(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    stored: &Stored,
    req: &IngestRequest,
    hash: &str,
    payload: &serde_json::Value,
    (collector_version, web_version): (&Option<String>, &Option<String>),
    contract_version: Option<i32>,
) -> Result<Update, (StatusCode, String)> {
    // **削除が勝つ**（Q11）。削除済みの行は外部からの更新でも書き換えない ——
    // 更新は削除の印を見ないので、放っておくと 1 行足すだけで復活する（実測）。
    if stored.deleted_at.is_some() {
        return Ok(Update::SkippedDeleted);
    }
    // **古い到着では書き換えない**（Q20）。往復のたびに履歴が無限に積むのを止める。
    // **同じ更新時刻で内容だけ違う到着は「新しい」として扱う**（`>=`。design D8）——
    // `>` にすると `accepted` を返しながら内容が変わらず、応答から見えない。
    if let (Some(incoming), Some(known)) = (req.source_updated_at, stored.source_updated_at) {
        if incoming < known {
            return Ok(Update::SkippedStale);
        }
    }

    // 前の版を履歴へ。**原文はそのまま**（FR-18。`raw` は `text` なのでバイト単位で残る）
    sqlx::query(
        "INSERT INTO core.event_version
           (event_id, user_id, logical_source, version_no, event_time, content_hash,
            raw, payload, source_updated_at, external_ref,
            tz_offset_min, tz_id, schema_version, unit_system, crs,
            end_time, end_tz_offset_min, end_tz_id,
            collector_version, web_version, server_version, contract_version)
         SELECT $1, $2, $3,
                coalesce(max(v.version_no), 0) + 1,
                $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17,
                $18, $19, $20, $21
           FROM core.event_version v WHERE v.event_id = $1",
    )
    .bind(stored.id)
    .bind(req.user_id)
    .bind(&req.logical_source)
    .bind(stored.event_time)
    .bind(&stored.content_hash)
    .bind(&stored.raw)
    .bind(&stored.payload)
    .bind(stored.source_updated_at)
    .bind(&stored.external_ref)
    .bind(stored.tz_offset_min)
    .bind(&stored.tz_id)
    .bind(stored.schema_version)
    .bind(&stored.unit_system)
    .bind(&stored.crs)
    .bind(stored.end_time)
    .bind(stored.end_tz_offset_min)
    .bind(&stored.end_tz_id)
    .bind(&stored.collector_version)
    .bind(&stored.web_version)
    .bind(&stored.server_version)
    .bind(stored.contract_version)
    .execute(&mut **tx)
    .await
    .map_err(|e| internal_at("ingest.version_insert", e))?;

    // **更新時刻を持たない到着は、保存済みの値を消さない**（Q20 / R45）。
    // 消すと以後、古い版が来ても止められない。
    //
    // **`external_id` と `external_ref` は触らない**（design D10）。どちらも来歴として
    // 凍結してあり、動かすと同じ本文が 2 行に増える（実測）。届いた値が保存済みと違えば
    // 門の手前の錠が落とす —— それが正しい（識別子が変わったなら別の記録）。
    //
    // **出来事の時刻と一緒に、その時刻を読むための欄も動かす**（R111）。
    // `event_time` だけを更新して `tz_offset_min` / `tz_id` を据え置いていたときは、
    // **更新で日をまたいだ記録の現地時刻が狂った**（出来事の時刻と地域がずれた組になる）。
    // `schema_version` / `unit_system` / `crs` も新しい内容を読むための欄なので同じ ——
    // 据え置くと、古い版の宣言で新しい `payload` を読むことになる。
    // **前の値は履歴に残る**ので、失われるものは無い。
    sqlx::query(
        "UPDATE core.event
            SET raw = $2, payload = $3, content_hash = $4, event_time = $5,
                source_updated_at = coalesce($6, source_updated_at),
                tz_offset_min = $7, tz_id = $8, schema_version = $9,
                unit_system = $10, crs = $11,
                end_time = $12, end_tz_offset_min = $13, end_tz_id = $14,
                collector_version = $15, web_version = $16, server_version = $17,
                contract_version = $18
          WHERE id = $1",
    )
    .bind(stored.id)
    .bind(&req.raw)
    .bind(payload)
    .bind(hash)
    .bind(req.event_time)
    .bind(req.source_updated_at)
    .bind(req.tz_offset_min)
    .bind(&req.tz_id)
    .bind(req.schema_version)
    .bind(req.unit_system_or_default())
    .bind(req.crs_or_default())
    .bind(req.end_time)
    .bind(req.end_tz_offset_min)
    .bind(&req.end_tz_id)
    // **版は今の中身を作った版に動く**（ST49 / D1（仮））。前の版は上の INSERT で履歴に残っている
    .bind(collector_version)
    .bind(web_version)
    .bind(BUILD_STAMP)
    .bind(contract_version)
    .execute(&mut **tx)
    .await
    .map_err(|e| internal_at("ingest.event_update", e))?;
    Ok(Update::Applied)
}

/// 記録の 1 件が知る欄（1 回だけ組む。ST50 / final review R11）。
static INGEST_FIELDS: contract_version::KnownFields =
    contract_version::KnownFields::of::<IngestRequest>();

/// 記録をまとめて受け取る。同じ内容を再送しても行は増えない（FR-22）。
///
/// 要求は**配列**（まとめ送り。design D9）。1 件だけの裸のオブジェクトも受け取る ——
/// 既存の収集側と `tools/smoke.sh` を壊さないため（design D12）。
/// 応答は**送った順に並ぶ 1 件ごとの結果**で、収集側は `accepted` が真の分だけを
/// 未送信から取り除く。
///
/// **400 は「1 件も受け付けなかった」ことを意味する。** 一部だけが不正なときは 200 を返し、
/// 正しい分は格納される —— 1 件の恒久的な失敗が後続を永久に止めないため。
#[utoipa::path(post, path = "/ingest", request_body = Vec<IngestRequest>,
    responses((status = 200, body = Vec<IngestResult>), (status = 400, body = Vec<IngestResult>),
              (status = 401),
              (status = 413, description = "本文が取り込み口の上限（2 MiB）を超える。何も格納しない（CH34）"),
              (status = 426)))]
pub async fn ingest(
    State(app): State<App>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Result<(StatusCode, Json<Vec<IngestResult>>), crate::contract_version::Refusal> {
    ingest_route(State(app), headers, Ok(Json(body))).await
}

/// router が使う口。本文を読めなくても、資格情報と見出しの検査の後に断る（final review R8）。
pub(crate) async fn ingest_route(
    State(app): State<App>,
    headers: HeaderMap,
    body: Result<Json<serde_json::Value>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<Vec<IngestResult>>), crate::contract_version::Refusal> {
    let caller = crate::contract_version::authorize_versioned(&app, &headers).await?;
    // 本文の断り（400 / 413 / 415）は資格情報と見出しの後（426 を先に。final review R8）
    let Json(body) = body?;
    let writer = Writer::of(caller);

    let items: Vec<serde_json::Value> = match body {
        serde_json::Value::Array(a) => a,
        obj @ serde_json::Value::Object(_) => vec![obj],
        // **本文の形は常に「1 件ごとの結果の配列」**（docs/collector-contract.md §状態符号）。
        // 平文を返すと収集側がパースに失敗し、`unreadable_response` として
        // 状態符号の意味を失う（結果として何も取り除けない）。
        _ => return Ok((StatusCode::BAD_REQUEST, Json(Vec::new()))),
    };
    if items.is_empty() {
        return Ok((StatusCode::BAD_REQUEST, Json(Vec::new())));
    }

    let gate = contract_version::ItemGate::new(&app, &caller, &INGEST_FIELDS);
    let mut results = Vec::with_capacity(items.len());
    for item in &items {
        let gate_refusal = gate.check(item);
        results.push(match gate_refusal {
            Some(refusal) => {
                let result = IngestResult::rejected(
                    contract_version::sent_id(item),
                    match refusal {
                        contract_version::ItemRefusal::UnknownField => IngestError::UnknownField,
                        contract_version::ItemRefusal::ContractUnsupported => {
                            IngestError::ContractUnsupported
                        }
                    },
                );
                if writer == Writer::Collector {
                    let mut tx = app
                        .pool
                        .begin()
                        .await
                        .map_err(|e| internal_at("rejected_item.ingest.begin", e))?;
                    rejected_item::track_in_tx(
                        &mut tx,
                        "ingest",
                        item,
                        result.accepted,
                        result
                            .error
                            .and_then(|e| {
                                serde_json::to_value(e)
                                    .ok()
                                    .and_then(|v| v.as_str().map(str::to_owned))
                            })
                            .as_deref(),
                    )
                    .await
                    .map_err(|e| internal_at("rejected_item.ingest", e))?;
                    tx.commit()
                        .await
                        .map_err(|e| internal_at("rejected_item.ingest.commit", e))?;
                }
                result
            }
            None => ingest_one(&app, item, writer).await?,
        });
    }

    // **位置を受け入れた日の滞在を作り直す**（ST16 / Q6 / design D5）。まとめ送り 1 回につき、日ごと・利用者ごとに 1 回。
    // 位置の記録は 1 件 1 トランザクションで既に確定しているので、**ここが失敗しても応答は変えない**。
    rebuild_stays_after_ingest(&app, &items, &results).await;

    // 1 件も受け付けなかったときだけ 400。**本文は同じ形のまま返す** ——
    // 収集側は状態符号ではなく 1 件ごとの結果を見て未送信を減らす。
    let code = if results.iter().any(|r| r.accepted) {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    let accepted = results.iter().filter(|r| r.accepted).count();
    app.tally.add_records(accepted);
    tracing::info!(kind = "ingest", sent = items.len(), accepted, "取り込み");
    Ok((code, Json(results)))
}

/// 受け入れた記録のうち、利用者の基準の `sources` に入るものの日を作り直す（design D5）。
///
/// **失敗を応答に混ぜない。** ログに残すのは種別・日付・SQLSTATE・かかった時間だけで、
/// **エラーの本文は出さない** —— PostgreSQL の本文は入力値（緯度経度・時刻）を含むことがある（製造準備 A-2）。
async fn rebuild_stays_after_ingest(
    app: &App,
    items: &[serde_json::Value],
    results: &[IngestResult],
) {
    let mut sources_of: std::collections::HashMap<uuid::Uuid, Vec<String>> =
        std::collections::HashMap::new();
    let mut days = std::collections::BTreeSet::new();
    for (item, result) in items.iter().zip(results) {
        if !result.accepted || result.paused {
            continue;
        }
        let Ok(req) = serde_json::from_value::<IngestRequest>(item.clone()) else {
            continue;
        };
        let sources = match sources_of.entry(req.user_id) {
            std::collections::hash_map::Entry::Occupied(o) => o.into_mut(),
            std::collections::hash_map::Entry::Vacant(v) => {
                match stay_store::criteria_or_default(&app.pool, req.user_id).await {
                    Ok(c) => v.insert(c.sources),
                    Err(e) => {
                        tracing::error!(
                            kind = "stay.rebuild",
                            op = "criteria_lookup",
                            user = %req.user_id,
                            sqlstate = %sqlstate_of(&e),
                            "滞在の基準を読めなかったので作り直さなかった（記録は受け入れ済み）"
                        );
                        v.insert(Vec::new())
                    }
                }
            }
        };
        if sources.contains(&req.logical_source) {
            days.insert((req.user_id, stay_store::jst_date(req.event_time)));
        }
    }
    for (user, day) in days {
        let started = std::time::Instant::now();
        let took_ms = || started.elapsed().as_millis() as u64;
        match (app.stays.0)(app.pool.clone(), user, day).await {
            Ok(()) if took_ms() >= SLOW_REBUILD_MS => tracing::warn!(
                kind = "stay.rebuild_slow",
                %user,
                %day,
                took_ms = took_ms(),
                "滞在の作り直しが遅い（取り込みの応答を待たせている。design D5 の反転条件）"
            ),
            Ok(()) => {
                tracing::info!(kind = "stay.rebuild", %day, took_ms = took_ms(), "滞在を作り直した")
            }
            Err(e) => {
                // **失敗した利用者と日と種別を残す**（R41）。失敗した日を覚えておく場所は無いので、
                // 運用者が `POST /stays/rebuild` を叩く手がかりはこの 1 行だけ。種別も利用者も値（座標・時刻）ではない
                tracing::error!(
                    kind = "stay.rebuild",
                    %user,
                    %day,
                    failure = %stay_store::failure_kind(&e),
                    took_ms = took_ms(),
                    "滞在の作り直しに失敗（位置の記録は受け入れ済み。その日の位置が次に届くか、手の作り直しで戻る）"
                );
            }
        }
    }
}

/// 取り込みの応答を待たせていると見なす作り直しの長さ（`collector-android` の読み取り上限 15 秒の 1/3）。
const SLOW_REBUILD_MS: u64 = 5_000;

/// SQLSTATE だけを取り出す（値を含まない）。
fn sqlstate_of(e: &sqlx::Error) -> String {
    e.as_database_error()
        .and_then(|d| d.code())
        .map(|c| c.into_owned())
        .unwrap_or_else(|| "unknown".into())
}

// ------------------------------------------------------------------ 滞在（ST16）

/// `POST /stays/rebuild` の本文。**すべて省ける**（省いた基準はいまの値のまま）。
#[derive(Debug, Default, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RebuildRequest {
    /// 利用者。省くと既定の利用者（FR-29。単一利用者でも列は day one から持つ）
    user_id: Option<uuid::Uuid>,
    /// 判定の半径（m）。1〜10,000
    radius_m: Option<i32>,
    /// 最短のとどまり（分）。1〜1,440
    min_minutes: Option<i32>,
    /// 記録が無いとみなす間隔（分）。1〜1,440
    gap_minutes: Option<i32>,
}

/// `POST /stays/rebuild` の応答。**値（座標・時刻）を含まない。**
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct RebuildResponse {
    /// 作り直しに使った基準の版
    criteria_id: i64,
    /// 作り直した日数
    days: i64,
    /// 作り直す前に読み出しに出ていた滞在の件数
    stays_before: i64,
    /// 作り直した後に読み出しに出ている滞在の件数
    stays_after: i64,
    took_ms: i64,
}

/// `POST /stays/erase` の本文。利用者は滞在の行から決め、添えられた値は照合だけに使う。
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EraseRequest {
    pub stay_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
}

/// 消した記録の種類別件数。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ErasedCounts {
    stays: u64,
    locations: u64,
}

/// `POST /stays/erase` の応答。記録の値は含めない。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct EraseResponse {
    erased: ErasedCounts,
}

/// `POST /stays/restore` の本文。全件を一つの transaction で戻す。
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RestoreRequest {
    pub stay_ids: Vec<uuid::Uuid>,
    pub user_id: Option<uuid::Uuid>,
}

/// 戻した記録の種類別件数。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct RestoredCounts {
    stays: u64,
    locations: u64,
}

/// `POST /stays/restore` の応答。記録の値は含めない。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct RestoreResponse {
    restored: RestoredCounts,
}

/// 滞在と、その時間帯にある現在基準の位置へ削除の印を付ける。
#[utoipa::path(post, path = "/stays/erase", request_body = EraseRequest,
    responses((status = 200, body = EraseResponse), (status = 401), (status = 404)))]
pub async fn stays_erase(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<EraseRequest>,
) -> Result<Json<EraseResponse>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let outcome = deletion::erase(&app.pool, req.stay_id, req.user_id)
        .await
        .map_err(|e| match e {
            deletion::EraseError::NotFound => (StatusCode::NOT_FOUND, "stay_not_found".into()),
            deletion::EraseError::UserMismatch => {
                tracing::warn!(
                    kind = "erase_user_mismatch",
                    "滞在の利用者と添えられた利用者が違うため消さなかった"
                );
                (StatusCode::NOT_FOUND, "stay_not_found".into())
            }
            deletion::EraseError::Database(e) => internal_at("stays.erase", e),
        })?;

    if outcome.stays > 0 {
        for day in outcome.days() {
            if let Err(e) = (app.stays.0)(app.pool.clone(), outcome.user_id, day).await {
                tracing::error!(
                    kind = "stay.rebuild",
                    user = %outcome.user_id,
                    %day,
                    failure = %stay_store::failure_kind(&e),
                    "消した後の滞在の作り直しに失敗（削除の印は保存済み）"
                );
            }
        }
    }

    Ok(Json(EraseResponse {
        erased: ErasedCounts {
            stays: outcome.stays,
            locations: outcome.locations,
        },
    }))
}

/// 滞在と、同じ原因で消えた位置の最新の削除を戻す。
#[utoipa::path(post, path = "/stays/restore", request_body = RestoreRequest,
    responses((status = 200, body = RestoreResponse), (status = 401), (status = 404),
        (status = 409), (status = 503)))]
pub async fn stays_restore(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<RestoreRequest>,
) -> Result<Json<RestoreResponse>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let outcome = deletion::restore(&app.pool, &req.stay_ids, req.user_id)
        .await
        .map_err(|e| match e {
            deletion::RestoreError::NotFound => (StatusCode::NOT_FOUND, "stay_not_found".into()),
            deletion::RestoreError::UserMismatch => {
                tracing::warn!(
                    kind = "erase_user_mismatch",
                    "滞在の利用者と添えられた利用者が違うため戻さなかった"
                );
                (StatusCode::NOT_FOUND, "stay_not_found".into())
            }
            deletion::RestoreError::Purged => (StatusCode::CONFLICT, "purged_restore".into()),
            deletion::RestoreError::NotRestorable => {
                (StatusCode::CONFLICT, "not_restorable".into())
            }
            deletion::RestoreError::RebuildFailed(e) => {
                tracing::error!(
                    kind = "stay.rebuild",
                    failure = %stay_store::failure_kind(&e),
                    "戻せるかを確かめる作り直しに失敗（何も戻していない）"
                );
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "restore_rebuild_failed".into(),
                )
            }
            deletion::RestoreError::Database(e) => internal_at("stays.restore", e),
        })?;

    for (user, day) in &outcome.rebuild_days {
        if let Err(e) = (app.stays.0)(app.pool.clone(), *user, *day).await {
            tracing::error!(
                kind = "stay.rebuild",
                %user,
                %day,
                failure = %stay_store::failure_kind(&e),
                "戻した後の滞在の作り直しに失敗（戻した印は保存済み）"
            );
        }
    }

    Ok(Json(RestoreResponse {
        restored: RestoredCounts {
            stays: outcome.stays,
            locations: outcome.locations,
        },
    }))
}

/// `GET /stays/purge/preview` の絞り込み。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct PurgePreviewQuery {
    stay_id: uuid::Uuid,
    user_id: Option<uuid::Uuid>,
}

/// 本文ごと消す前に見せる時間の範囲。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct PurgeRange {
    start: chrono::DateTime<chrono::Utc>,
    end: chrono::DateTime<chrono::Utc>,
}

/// 本文ごと消しても消えずに残るもの。画面はこの名前で文面を引く。
///
/// - `archive_copies`: サーバが残している書庫の写し（数は `copies`）。中の記録は消えない
/// - `user_folder_archives`: 本人のフォルダ（ダウンロードなど）に置いた書庫のファイル
/// - `export_files`: これまでに書き出したファイル
/// - `nightly_rewrite`: 消した本文の痕跡は、次の夜の書き直し（毎晩 03:30）までディスクに残る
#[derive(Debug, Clone, Copy, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PurgeRemain {
    ArchiveCopies,
    UserFolderArchives,
    ExportFiles,
    NightlyRewrite,
}

/// 確認がいつも返す並び（design D10 / D18）。
const PURGE_REMAINS: [PurgeRemain; 4] = [
    PurgeRemain::ArchiveCopies,
    PurgeRemain::UserFolderArchives,
    PurgeRemain::ExportFiles,
    PurgeRemain::NightlyRewrite,
];

/// `GET /stays/purge/preview` の応答（design D1）。記録の値は含めない。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct PurgePreview {
    counts: deletion::PurgeCounts,
    /// 指定した滞在の時間と重なる、一覧に出ている滞在の数。`counts` の外（本文は消えない。消す口は比べない。design D7）
    visible_overlaps: u32,
    range: PurgeRange,
    /// 止めた時間と、そこに隠れていて一緒に本文が消える記録の数（`counts` に入っている）。無ければ空
    pauses: Vec<purge_pause::PurgePause>,
    /// 前後の次の滞在までの間の止めた時間と、そこに隠れたまま残る記録の数（`counts` の外）。無ければ空
    remaining: Vec<purge_pause::PurgePause>,
    /// 範囲の記録が入っている可能性のある、残している書庫の写しの数（design D10）
    copies: u32,
    /// 本文ごと消しても消えずに残るもの（いつも 4 つすべて）
    remains: Vec<PurgeRemain>,
    /// すでに本文ごと消した滞在（件数はすべて 0）
    purged: bool,
}

/// `POST /stays/purge` の本文。`expected` は確認で見せた件数、`pauses` と `remaining` は確認で見せた止めた時間（無ければ省ける）。
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PurgeRequest {
    pub stay_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub expected: deletion::PurgeCounts,
    #[serde(default)]
    pub pauses: Vec<purge_pause::PurgePause>,
    #[serde(default)]
    pub remaining: Vec<purge_pause::PurgePause>,
}

/// `POST /stays/purge` の成功の応答。すでに本文ごと消した滞在は件数 0・`operation_id` なし。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct PurgeOutcome {
    counts: deletion::PurgeCounts,
    operation_id: Option<uuid::Uuid>,
}

/// `GET /stays/purge/preview` と `POST /stays/purge` の 409 の本文。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct PurgeRefused {
    /// `not_erased` / `counts_changed` / `unknown_source`
    reason: &'static str,
    /// `counts_changed` のときだけ、数え直した件数
    #[serde(skip_serializing_if = "Option::is_none")]
    counts: Option<deletion::PurgeCounts>,
}

/// 本文ごと消す口の断り（応答を箱に入れて `Result` の `Err` を小さく保つ）。
#[derive(Debug)]
pub struct PurgeHttpError(Box<axum::response::Response>);

impl axum::response::IntoResponse for PurgeHttpError {
    fn into_response(self) -> axum::response::Response {
        *self.0
    }
}

fn purge_refusal(err: deletion::PurgeError, at: &'static str) -> PurgeHttpError {
    PurgeHttpError(Box::new(purge_response(err, at)))
}

fn purge_response(err: deletion::PurgeError, at: &'static str) -> axum::response::Response {
    let conflict = |reason, counts| {
        (StatusCode::CONFLICT, Json(PurgeRefused { reason, counts })).into_response()
    };
    match err {
        deletion::PurgeError::NotFound => (StatusCode::NOT_FOUND, "stay_not_found").into_response(),
        deletion::PurgeError::UserMismatch => {
            tracing::warn!(
                kind = "purge_user_mismatch",
                "滞在の利用者と添えられた利用者が違うため断った"
            );
            (StatusCode::NOT_FOUND, "stay_not_found").into_response()
        }
        deletion::PurgeError::NotErased => conflict("not_erased", None),
        deletion::PurgeError::CountsChanged(counts) => conflict("counts_changed", Some(counts)),
        deletion::PurgeError::UnknownSource => conflict("unknown_source", None),
        deletion::PurgeError::Database(e) => internal_at(at, e).into_response(),
    }
}

/// 本文ごと消す前に、消える件数を数えて返す。何も書かない。
#[utoipa::path(get, path = "/stays/purge/preview", params(PurgePreviewQuery),
    responses((status = 200, body = PurgePreview), (status = 401), (status = 404),
        (status = 409, body = PurgeRefused)))]
pub async fn stays_purge_preview_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<PurgePreviewQuery>,
) -> Result<Json<PurgePreview>, PurgeHttpError> {
    authorize(&app, &headers)
        .await
        .map_err(|e| PurgeHttpError(Box::new(e.into_response())))?;
    let scope = deletion::purge_preview(&app.pool, q.stay_id, q.user_id)
        .await
        .map_err(|e| purge_refusal(e, "stays.purge_preview"))?;
    let copies = deletion::kept_archive_copies(&app.pool, scope.user_id, &scope.archive_sources())
        .await
        .map_err(|e| purge_refusal(deletion::PurgeError::Database(e), "stays.purge_preview"))?;
    Ok(Json(PurgePreview {
        counts: scope.counts,
        visible_overlaps: scope.visible_overlaps,
        range: PurgeRange {
            start: scope.start,
            end: scope.end,
        },
        pauses: scope.pauses,
        remaining: scope.remaining,
        copies,
        remains: PURGE_REMAINS.to_vec(),
        purged: scope.already_purged,
    }))
}

/// 消した滞在を、確認で見せた件数と同じときだけ本文ごと消す。
#[utoipa::path(post, path = "/stays/purge", request_body = PurgeRequest,
    responses((status = 200, body = PurgeOutcome), (status = 401), (status = 404),
        (status = 409, body = PurgeRefused)))]
pub async fn stays_purge(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<PurgeRequest>,
) -> Result<Json<PurgeOutcome>, PurgeHttpError> {
    authorize(&app, &headers)
        .await
        .map_err(|e| PurgeHttpError(Box::new(e.into_response())))?;
    let outcome = deletion::purge_shown(
        &app.pool,
        req.stay_id,
        req.user_id,
        req.expected,
        [&req.pauses, &req.remaining],
    )
    .await
    .map_err(|e| purge_refusal(e, "stays.purge"))?;
    let c = &outcome.counts;
    tracing::info!(
        kind = "stays.purge",
        count = c.stays + c.locations + c.archive_locations + c.archive_items,
        versions = c.versions,
        "滞在を本文ごと消した"
    );
    Ok(Json(PurgeOutcome {
        counts: outcome.counts,
        operation_id: outcome.operation_id,
    }))
}

/// 範囲の外にある基準の欄の名前（spec「範囲外の基準は断られる」）。**欄の名前だけを返し、値は返さない。**
fn criteria_out_of_range(r: &RebuildRequest) -> Option<&'static str> {
    let within = |v: Option<i32>, hi: i32| v.is_none_or(|x| (1..=hi).contains(&x));
    [
        ("radius_m", within(r.radius_m, 10_000)),
        ("min_minutes", within(r.min_minutes, 1_440)),
        ("gap_minutes", within(r.gap_minutes, 1_440)),
    ]
    .into_iter()
    .find_map(|(name, ok)| (!ok).then_some(name))
}

/// 全期間の滞在を作り直す（FR-31 / Q6 / C10）。基準が添えられ、いまと違えば新しい版を足してから作り直す。
///
/// **範囲外の基準は 400 で、基準も滞在も変えない**（DB の `CHECK` に当てると 500 になる）。
#[utoipa::path(post, path = "/stays/rebuild", request_body = RebuildRequest,
    responses((status = 200, body = RebuildResponse), (status = 400), (status = 401)))]
pub async fn stays_rebuild(
    State(app): State<App>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<RebuildResponse>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let req: RebuildRequest = if body.iter().all(u8::is_ascii_whitespace) {
        RebuildRequest::default()
    } else {
        serde_json::from_slice(&body)
            .map_err(|_| (StatusCode::BAD_REQUEST, "malformed".to_string()))?
    };
    if let Some(field) = criteria_out_of_range(&req) {
        tracing::warn!(
            kind = "stays.rebuild_rejected",
            field,
            "範囲外の基準を断った"
        );
        return Err((
            StatusCode::BAD_REQUEST,
            format!("criteria_out_of_range:{field}"),
        ));
    }
    let user = req.user_id.unwrap_or_default();
    let started = std::time::Instant::now();
    if req.radius_m.is_some() || req.min_minutes.is_some() || req.gap_minutes.is_some() {
        stay_store::set_criteria(
            &app.pool,
            user,
            req.radius_m,
            req.min_minutes,
            req.gap_minutes,
        )
        .await
        .map_err(|e| internal_at("stays.set_criteria", e))?;
    }
    let out = stay_store::rebuild_all(&app.pool, user)
        .await
        .map_err(|e| match e.downcast::<sqlx::Error>() {
            Ok(db) => internal_at("stays.rebuild_all", db),
            // 落ちた日と種別は `rebuild_all` がログに残している（R42）
            Err(e) => {
                tracing::error!(
                    kind = "stays.rebuild",
                    failure = %stay_store::failure_kind(&e),
                    "全期間の作り直しに失敗（基準を添えていれば、基準の版は既に足してある）"
                );
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "rebuild_incomplete".into(),
                )
            }
        })?;
    let took_ms = i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX);
    tracing::info!(
        kind = "stays.rebuild",
        days = out.days,
        stays_before = out.stays_before,
        stays_after = out.stays_after,
        took_ms,
        "全期間の滞在を作り直した"
    );
    Ok(Json(RebuildResponse {
        criteria_id: out.criteria_id,
        days: out.days,
        stays_before: out.stays_before,
        stays_after: out.stays_after,
        took_ms,
    }))
}

/// `GET /stays/criteria` の絞り込み。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct StaysCriteriaQuery {
    user_id: Option<uuid::Uuid>,
}

/// 利用者の判定の基準の版を古い順に返す（spec「判定の基準は利用者ごとに版として残る」）。
#[utoipa::path(get, path = "/stays/criteria", params(StaysCriteriaQuery),
    responses((status = 200, body = Vec<stay_store::CriteriaVersion>), (status = 401)))]
pub async fn stays_criteria_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<StaysCriteriaQuery>,
) -> Result<Json<Vec<stay_store::CriteriaVersion>>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    stay_store::criteria_versions(&app.pool, q.user_id.unwrap_or_default())
        .await
        .map(Json)
        .map_err(|e| internal_at("stays.criteria", e))
}

/// 書き出す前の件数（ソースごと・全利用者の和）と見込み（ST33 / design D1 / D12 / D18）。
/// 本人が消した場面を除いた残りを数える（書き出しと同じ式。D5）。応答に記録の値は載せない。
#[utoipa::path(get, path = "/export/summary",
    responses((status = 200, body = export::Summary), (status = 401)))]
pub async fn export_summary_get(
    State(app): State<App>,
    headers: HeaderMap,
) -> Result<Json<export::Summary>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    export::read_summary(&app.pool)
        .await
        .map(Json)
        .map_err(|e| {
            tracing::error!(kind = e.kind.as_str(), "書き出す前の件数を数えられない");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
        })
}

/// 書き出しの求めを断る。本体は種別だけ（受け取った値は載せない。ST33 design D1）。
fn export_refusal(status: StatusCode, error: &'static str) -> axum::response::Response {
    (status, Json(serde_json::json!({ "error": error }))).into_response()
}

/// `POST /export` の本体。**これ以外の鍵は 400**（範囲を指す引数は無い）。契約のための型で、口は本体を自前で読む。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ExportRequest {
    /// 書き出しの zip を暗号化する合言葉（12 文字以上。どこにも残さない）。
    password: String,
}

/// `POST /export` の 202。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ExportStarted {
    export_id: uuid::Uuid,
}

/// 書き出しの求めを断る本体。種別だけ（`password_missing` / `password_too_short` / `unexpected_field` / `export_running` /
/// `ledger_unavailable`）。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct ExportRefused {
    error: String,
}

/// 全記録の書き出しを始める（ST33 / design D1 / D2）。本体は `{"password": "<合言葉>"}` だけ。
/// 範囲を指す引数や他の鍵は 400。走っていれば 409。台帳に始まりの行を書けなければ 500（何も走らせない）。合言葉は背景の仕事の引数にだけ渡し、応答・ログ・台帳に出さない。
/// 本体は自前で読む（`Json` の既定の拒否は本体の断片を出しうる）。
#[utoipa::path(post, path = "/export", request_body = ExportRequest,
    responses((status = 202, body = ExportStarted), (status = 400, body = ExportRefused),
        (status = 401), (status = 409, body = ExportRefused), (status = 500, body = ExportRefused)))]
pub async fn export_post(
    State(app): State<App>,
    headers: HeaderMap,
    uri: axum::http::Uri,
    body: axum::body::Bytes,
) -> axum::response::Response {
    if let Err(e) = authorize(&app, &headers).await {
        return e.into_response();
    }
    if uri.query().is_some_and(|q| !q.is_empty()) {
        return export_refusal(StatusCode::BAD_REQUEST, "unexpected_field");
    }
    let parsed = export_body(&body);
    // 本体の写し（`Bytes`）は、ほかに持ち主がいなければ読んだ後に 0 で埋める（できる範囲。共有されていれば消せない）。
    if let Ok(mut owned) = body.try_into_mut() {
        zeroize::Zeroize::zeroize(&mut owned[..]);
    }
    let password = match parsed {
        Ok(p) => p,
        Err(kind) => return export_refusal(StatusCode::BAD_REQUEST, kind),
    };
    // Unicode の符号位置で数える。前後の空白を削らない（本人が打ったものがそのまま鍵になる）。
    if password.chars().count() < export::MIN_PASSPHRASE_CHARS {
        return export_refusal(StatusCode::BAD_REQUEST, "password_too_short");
    }
    match export::spawn(
        app.pool.clone(),
        &app.exports,
        &app.export,
        export::Passphrase::from_zeroizing(password),
    )
    .await
    {
        export::Spawned::Started(export_id) => (
            StatusCode::ACCEPTED,
            Json(serde_json::json!({ "export_id": export_id })),
        )
            .into_response(),
        export::Spawned::Running => export_refusal(StatusCode::CONFLICT, "export_running"),
        export::Spawned::Unrecorded => {
            export_refusal(StatusCode::INTERNAL_SERVER_ERROR, "ledger_unavailable")
        }
    }
}

/// `POST /export` の本体を読む（ST33 / design D1）。`{"password": "<文字列>"}` だけを受ける。
///
/// **`serde_json::Value` を経ずに、合言葉を `Zeroizing<String>` へ直に読む**（R16。`Value` の木に残った写しは消せない）。
/// 拒否は種別だけを返し、本体の断片を載せない（axum の `Json` の既定の拒否は本体の断片を出しうるので使わない）。
/// `password` 以外の鍵があれば `unexpected_field`、本体が読めない・オブジェクトでない・`password` が無いか文字列でなければ `password_missing`。
fn export_body(body: &[u8]) -> Result<zeroize::Zeroizing<String>, &'static str> {
    use serde::de::{Deserializer as _, IgnoredAny, MapAccess, Visitor};

    /// `password` の値。文字列なら合言葉、それ以外は捨てる。
    struct Secret(Option<zeroize::Zeroizing<String>>);

    impl<'de> serde::Deserialize<'de> for Secret {
        fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V;
            impl<'de> Visitor<'de> for V {
                type Value = Secret;
                fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    f.write_str("文字列")
                }
                fn visit_str<E>(self, v: &str) -> Result<Secret, E> {
                    Ok(Secret(Some(zeroize::Zeroizing::new(v.to_owned()))))
                }
                fn visit_string<E>(self, v: String) -> Result<Secret, E> {
                    Ok(Secret(Some(zeroize::Zeroizing::new(v))))
                }
                fn visit_bool<E>(self, _: bool) -> Result<Secret, E> {
                    Ok(Secret(None))
                }
                fn visit_i64<E>(self, _: i64) -> Result<Secret, E> {
                    Ok(Secret(None))
                }
                fn visit_u64<E>(self, _: u64) -> Result<Secret, E> {
                    Ok(Secret(None))
                }
                fn visit_f64<E>(self, _: f64) -> Result<Secret, E> {
                    Ok(Secret(None))
                }
                fn visit_unit<E>(self) -> Result<Secret, E> {
                    Ok(Secret(None))
                }
                fn visit_seq<A: serde::de::SeqAccess<'de>>(
                    self,
                    mut a: A,
                ) -> Result<Secret, A::Error> {
                    while a.next_element::<IgnoredAny>()?.is_some() {}
                    Ok(Secret(None))
                }
                fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Secret, A::Error> {
                    while a.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                    Ok(Secret(None))
                }
            }
            d.deserialize_any(V)
        }
    }

    /// 本体のオブジェクト。`password` 以外の鍵があったかだけを覚える（値は読まずに捨てる）。
    struct Fields {
        password: Option<zeroize::Zeroizing<String>>,
        extra: bool,
    }

    struct FieldsVisitor;
    impl<'de> Visitor<'de> for FieldsVisitor {
        type Value = Fields;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("オブジェクト")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Fields, A::Error> {
            let mut out = Fields {
                password: None,
                extra: false,
            };
            while let Some(key) = a.next_key::<std::borrow::Cow<'de, str>>()? {
                if key == "password" {
                    out.password = a.next_value::<Secret>()?.0;
                } else {
                    out.extra = true;
                    a.next_value::<IgnoredAny>()?;
                }
            }
            Ok(out)
        }
    }

    let mut de = serde_json::Deserializer::from_slice(body);
    let fields = de
        .deserialize_map(FieldsVisitor)
        .and_then(|f| de.end().map(|()| f))
        .map_err(|_| "password_missing")?;
    if fields.extra {
        return Err("unexpected_field");
    }
    fields.password.ok_or("password_missing")
}

#[cfg(test)]
mod export_body_tests {
    use super::export_body;

    #[test]
    fn export_body_reads_the_password_and_refuses_by_kind_only() {
        assert_eq!(
            export_body(br#"{"password":"a\"b-0123456789"}"#)
                .as_deref()
                .map(String::as_str),
            Ok("a\"b-0123456789")
        );
        for (body, kind) in [
            (&b""[..], "password_missing"),
            (b"[]", "password_missing"),
            (b"\"pw\"", "password_missing"),
            (b"{}", "password_missing"),
            (br#"{"password":null}"#, "password_missing"),
            (br#"{"password":123456789012}"#, "password_missing"),
            (br#"{"password":{"a":"0123456789ab"}}"#, "password_missing"),
            (br#"{"password":["0123456789ab"]}"#, "password_missing"),
            (
                br#"{"password":"0123456789ab"} trailing"#,
                "password_missing",
            ),
            (
                br#"{"password":"0123456789ab","from":"2020-01-01"}"#,
                "unexpected_field",
            ),
            (
                br#"{"from":{"x":[1,2]},"password":"0123456789ab"}"#,
                "unexpected_field",
            ),
            (br#"{"source":1}"#, "unexpected_field"),
        ] {
            assert_eq!(
                export_body(body).err(),
                Some(kind),
                "{}",
                String::from_utf8_lossy(body)
            );
        }
    }
}

/// 書き出しの状態（ST33 / design D1 / D11）。進み具合・前回・失敗・止まったもの・消せなかったファイル。記録の値は返さない。
#[utoipa::path(get, path = "/export",
    responses((status = 200, body = export::Status), (status = 401)))]
pub async fn export_get(
    State(app): State<App>,
    headers: HeaderMap,
) -> Result<Json<export::Status>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    export::read_status(&app.pool, &app.exports)
        .await
        .map(Json)
        .map_err(|e| {
            tracing::error!(kind = e.kind.as_str(), "書き出しの状態を読めない");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
        })
}

/// `GET /stays` の絞り込み。**日付は文字列で受けて自分で読む** —— 読めない日付を 400 で断る経路をここに持つ。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct StaysQuery {
    /// `YYYY-MM-DD`（Asia/Tokyo の日）
    date: String,
    user_id: Option<uuid::Uuid>,
}

/// `GET /stays/detail` の絞り込み。滞在の時間帯にある記録の件数を返す。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct StaysDetailQuery {
    stay_id: uuid::Uuid,
    user_id: Option<uuid::Uuid>,
}

/// 詳細に表示する論理ソースごとの記録件数。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct StayDetailCount {
    logical_source: String,
    display_name: String,
    count: i64,
}

/// 滞在の時間帯と、その時間帯にある読み出し中の記録の件数。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct StayDetail {
    stay_id: uuid::Uuid,
    start: chrono::DateTime<chrono::Utc>,
    end: chrono::DateTime<chrono::Utc>,
    counts: Vec<StayDetailCount>,
    /// 滞在に出さない印があるか（印で絞らない。ST24 / D9）
    withheld: bool,
    /// 印の付き方（`user` / `user:span`。印が無ければ null。ST24 / D16）
    withheld_by: Option<String>,
}

/// 1 日の並び（滞在・移動・記録なし）を時刻順に返す（design D8）。
#[utoipa::path(get, path = "/stays", params(StaysQuery),
    responses((status = 200, body = stay_store::DayView), (status = 400), (status = 401)))]
pub async fn stays_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<StaysQuery>,
) -> Result<Json<stay_store::DayView>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let date = chrono::NaiveDate::parse_from_str(&q.date, "%Y-%m-%d")
        .map_err(|_| (StatusCode::BAD_REQUEST, "invalid_date".to_string()))?;
    stay_store::day_view(
        &app.pool,
        q.user_id.unwrap_or_default(),
        date,
        chrono::Utc::now(),
    )
    .await
    .map(Json)
    .map_err(|e| internal_at("stays.day", e))
}

/// `GET /day` の絞り込み。日付は `/stays` と同じく文字列で受けて自分で読む。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct DayQuery {
    /// `YYYY-MM-DD`（Asia/Tokyo の日）
    date: String,
    user_id: Option<uuid::Uuid>,
}

/// 1 日の並び（`/stays` と同じ行）に、行ごとの要約とほかの記録の行を足して返す（ST25 design D1）。
#[utoipa::path(get, path = "/day", params(DayQuery),
    responses((status = 200, body = day::DayResponse), (status = 400), (status = 401)))]
pub async fn day_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<DayQuery>,
) -> Result<Json<day::DayResponse>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let date = chrono::NaiveDate::parse_from_str(&q.date, "%Y-%m-%d")
        .map_err(|_| (StatusCode::BAD_REQUEST, "invalid_date".to_string()))?;
    day::day(
        &app.pool,
        q.user_id.unwrap_or_default(),
        date,
        chrono::Utc::now(),
    )
    .await
    .map(Json)
    .map_err(|e| internal_at("day.day", e))
}

/// `GET /day/records` の絞り込み。日付は `/stays` と同じく文字列で受けて自分で読む。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct DayRecordsQuery {
    /// `YYYY-MM-DD`（Asia/Tokyo の日）
    date: String,
    /// この時刻以後（RFC 3339）。省くと日の始まり。**日の端では切らない**（日をまたぐ行の前の日の側も出す）。
    from: Option<String>,
    /// この時刻より前（RFC 3339）。省くと日の終わり。**日の端では切らない**。`from` 以前なら 400。
    to: Option<String>,
    user_id: Option<uuid::Uuid>,
}

/// その日の記録を、出来事の時刻順に 1 件ずつ返す（ST25 design D1）。
#[utoipa::path(get, path = "/day/records", params(DayRecordsQuery),
    responses((status = 200, body = Vec<day_records::DayRecord>), (status = 400), (status = 401)))]
pub async fn day_records_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<DayRecordsQuery>,
) -> Result<Json<Vec<day_records::DayRecord>>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let date = chrono::NaiveDate::parse_from_str(&q.date, "%Y-%m-%d")
        .map_err(|_| (StatusCode::BAD_REQUEST, "invalid_date".to_string()))?;
    let instant = |v: &Option<String>| -> Result<Option<chrono::DateTime<chrono::Utc>>, _> {
        v.as_deref()
            .map(|s| {
                chrono::DateTime::parse_from_rfc3339(s)
                    .map(|t| t.with_timezone(&chrono::Utc))
                    .map_err(|_| (StatusCode::BAD_REQUEST, "invalid_range".to_string()))
            })
            .transpose()
    };
    let (from, to) = (instant(&q.from)?, instant(&q.to)?);
    // 空の範囲を黙って空の一覧にしない（画面の取り違えを 200 で隠さない）。省いた側は日の端
    let (d0, d1) = stay_store::day_bounds(date);
    if from.unwrap_or(d0) >= to.unwrap_or(d1) {
        return Err((StatusCode::BAD_REQUEST, "invalid_range".to_string()));
    }
    day_records::records(
        &app.pool,
        q.user_id.unwrap_or_default(),
        date,
        from,
        to,
        chrono::Utc::now(),
    )
    .await
    .map(Json)
    .map_err(|e| internal_at("day.records", e))
}

/// `GET /feelings` の絞り込み。日付は `/stays` と同じく文字列で受けて自分で読む。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct FeelingsQuery {
    /// `YYYY-MM-DD`（Asia/Tokyo の日。含む）
    from: String,
    /// `YYYY-MM-DD`（Asia/Tokyo の日。含む）。`from` から最大 62 日
    to: String,
    user_id: Option<uuid::Uuid>,
}

/// 日ごとの主観を、対象（日・滞在）ごとの最新と履歴で返す（ST17 design D8）。**感度では絞らない。**
#[utoipa::path(get, path = "/feelings", params(FeelingsQuery),
    responses((status = 200, body = feelings::FeelingsResponse), (status = 400), (status = 401)))]
pub async fn feelings_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<FeelingsQuery>,
) -> Result<Json<feelings::FeelingsResponse>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let date = |s: &str| {
        chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .map_err(|_| (StatusCode::BAD_REQUEST, "invalid_date".to_string()))
    };
    let (from, to) = (date(&q.from)?, date(&q.to)?);
    if to < from || (to - from).num_days() + 1 > feelings::RANGE_MAX_DAYS {
        return Err((StatusCode::BAD_REQUEST, "invalid_range".to_string()));
    }
    feelings::load_response(
        &app.pool,
        q.user_id.unwrap_or_default(),
        from,
        to,
        chrono::Utc::now(),
    )
    .await
    .map(Json)
    .map_err(|e| internal_at("feelings.read", e))
}

/// `GET /feelings/reminder` の絞り込み。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct ReminderQuery {
    /// `YYYY-MM-DD`（Asia/Tokyo の日）
    date: String,
    user_id: Option<uuid::Uuid>,
}

/// 通知の判断に要る 2 欄（通知の時刻・その日の記録の有無）だけを返す（ST17 design D9）。**主観の中身は返さない。**
#[utoipa::path(get, path = "/feelings/reminder", params(ReminderQuery),
    responses((status = 200, body = feelings::ReminderDecision), (status = 400), (status = 401)))]
pub async fn feelings_reminder_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<ReminderQuery>,
) -> Result<Json<feelings::ReminderDecision>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let date = chrono::NaiveDate::parse_from_str(&q.date, "%Y-%m-%d")
        .map_err(|_| (StatusCode::BAD_REQUEST, "invalid_date".to_string()))?;
    feelings::reminder_decision(&app.pool, q.user_id.unwrap_or_default(), date)
        .await
        .map(Json)
        .map_err(|e| internal_at("feelings.reminder_read", e))
}

/// `POST /feelings/reminder` の本文。
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct ReminderSetRequest {
    user_id: Option<uuid::Uuid>,
    /// `HH:MM`（秒は持たない）
    at: String,
}

/// 通知の時刻を変える。台帳に 1 行足し、次の判断から効く（ST17 design D9）。
#[utoipa::path(post, path = "/feelings/reminder", request_body = ReminderSetRequest,
    responses((status = 200, body = feelings::ReminderSet), (status = 400), (status = 401)))]
pub async fn feelings_reminder_post(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<ReminderSetRequest>,
) -> Result<Json<feelings::ReminderSet>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let at = feelings::parse_reminder_at(&req.at)
        .ok_or_else(|| (StatusCode::BAD_REQUEST, "invalid_time".to_string()))?;
    feelings::set_reminder(&app.pool, req.user_id.unwrap_or_default(), at)
        .await
        .map_err(|e| internal_at("feelings.reminder_set", e))?;
    Ok(Json(feelings::ReminderSet { at: req.at }))
}

/// 滞在の時間に重なる、読み出し中の記録を論理ソースごとに数える。
#[utoipa::path(get, path = "/stays/detail", params(StaysDetailQuery),
    responses((status = 200, body = StayDetail), (status = 401), (status = 404)))]
pub async fn stays_detail_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<StaysDetailQuery>,
) -> Result<Json<StayDetail>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let user = q.user_id.unwrap_or_default();
    type StayRow = (
        chrono::DateTime<chrono::Utc>,
        chrono::DateTime<chrono::Utc>,
        Option<String>,
    );
    let stay: Option<StayRow> = sqlx::query_as(
        "SELECT event_time, coalesce(core.try_timestamptz(payload->>'end'), event_time),
                    withheld_by
               FROM core.event_live
              WHERE id = $1 AND user_id = $2
                AND logical_source = 's01-stay' AND origin = 'derived'",
    )
    .bind(q.stay_id)
    .bind(user)
    .fetch_optional(&app.pool)
    .await
    .map_err(|e| internal_at("stays.detail_stay", e))?;
    let Some((start, end, withheld_by)) = stay else {
        return Err((StatusCode::NOT_FOUND, "stay_not_found".into()));
    };

    let counts: Vec<(String, String, i64)> = sqlx::query_as(
        "WITH live_events AS MATERIALIZED (
             SELECT logical_source
               FROM core.event_live
              WHERE user_id = $1
                AND logical_source <> 's01-stay'
                AND event_time BETWEEN $2 AND $3
           )
         SELECT e.logical_source, s.display_name, count(*)
           FROM live_events e
           JOIN core.source s ON s.logical_source = e.logical_source
          GROUP BY e.logical_source, s.display_name
          ORDER BY e.logical_source",
    )
    .bind(user)
    .bind(start)
    .bind(end)
    .fetch_all(&app.pool)
    .await
    .map_err(|e| internal_at("stays.detail_counts", e))?;

    Ok(Json(StayDetail {
        stay_id: q.stay_id,
        start,
        end,
        withheld: withheld_by.is_some(),
        withheld_by,
        counts: counts
            .into_iter()
            .map(|(logical_source, display_name, count)| StayDetailCount {
                logical_source,
                display_name,
                count,
            })
            .collect(),
    }))
}

// ------------------------------------------------------------------ 生存信号

/// 生存信号を断った理由。**受け取った値は載せない**（`IngestError` と同じ向き）。
#[derive(Debug, Clone, Copy, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum HeartbeatError {
    /// 項目が形として解釈できない（取得の試行回数・成功回数が無い場合を含む）
    Malformed,
    /// 登録簿に無い論理ソース
    UnknownSource,
    /// 原文が空、または DB に格納できないバイトを含む
    InvalidRaw,
    /// 取得できない状態を報告しながら、何が満たされていないかを持たない
    MissingBlockers,
    /// 取得の回数が負、または成功が試行を超える
    InvalidCounts,
    /// S-01 が知らない最上位の欄を持つ（ST50 / D2）
    UnknownField,
    /// 1 件の `contract_version` が S-01 の契約の版より新しいか、正の整数でない（ST50 / D4）
    ContractUnsupported,
}

impl From<heartbeat::Invalid> for HeartbeatError {
    fn from(v: heartbeat::Invalid) -> Self {
        match v {
            heartbeat::Invalid::Raw => Self::InvalidRaw,
            heartbeat::Invalid::Blockerless => Self::MissingBlockers,
            heartbeat::Invalid::Counts => Self::InvalidCounts,
        }
    }
}

/// 送った 1 件ごとの結果。**送った順に並ぶ**（`IngestResult` と同じ約束）。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct HeartbeatResult {
    id: Option<uuid::Uuid>,
    /// 既に同じ 1 件があったか。再送しても行が増えないことの確認に使う
    duplicate: bool,
    /// 未送信から取り除いてよいか。収集側はこれだけを見る
    accepted: bool,
    error: Option<HeartbeatError>,
}

async fn heartbeat_one(
    app: &App,
    item: &serde_json::Value,
) -> Result<HeartbeatResult, (StatusCode, String)> {
    let sent_id = crate::contract_version::sent_id(item);

    let req: heartbeat::HeartbeatRequest = match serde_json::from_value(item.clone()) {
        Ok(r) => r,
        Err(_) => {
            // **元のエラーを載せない。** serde の文言は受け取った値を含むことがある
            tracing::warn!(kind = "hb_malformed", "解釈できない生存信号を断った");
            return Ok(HeartbeatResult {
                id: sent_id,
                duplicate: false,
                accepted: false,
                error: Some(HeartbeatError::Malformed),
            });
        }
    };
    if let Err(invalid) = req.validate() {
        return Ok(HeartbeatResult {
            id: Some(req.id),
            duplicate: false,
            accepted: false,
            error: Some(invalid.into()),
        });
    }

    let known: Option<(String,)> =
        sqlx::query_as("SELECT logical_source FROM core.source WHERE logical_source = $1")
            .bind(&req.logical_source)
            .fetch_optional(&app.pool)
            .await
            .map_err(|e| internal_at("heartbeat.source_lookup", e))?;
    if known.is_none() {
        return Ok(HeartbeatResult {
            id: Some(req.id),
            duplicate: false,
            accepted: false,
            error: Some(HeartbeatError::UnknownSource),
        });
    }

    let hash = heartbeat::content_hash(&req);
    let unsent = heartbeat::unsent_from_raw(&req.raw);
    // 記録側と同じく**1 トランザクション**（R2）。信号だけ入って収集開始日が動かないと、
    // その日が⑦「導入前」のまま残り、NFR-13 の分母からも落ちる。
    let mut tx = app
        .pool
        .begin()
        .await
        .map_err(|e| internal_at("heartbeat.begin", e))?;
    // **原文は素通し**（0003 と同じ理由。`jsonb` はキー順を変え、重複キーを落とす）。
    let row: Option<(uuid::Uuid,)> = sqlx::query_as(
        "INSERT INTO core.heartbeat
           (id, user_id, logical_source, device_id, emitted_at,
            capturable, blockers, attempts, successes, content_hash, raw, network,
            collector_version, unsent_records, unsent_oldest_enqueued_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15)
         ON CONFLICT (user_id, logical_source, content_hash) DO NOTHING
         RETURNING id",
    )
    .bind(req.id)
    .bind(req.user_id)
    .bind(&req.logical_source)
    .bind(&req.device_id)
    .bind(req.emitted_at)
    .bind(req.capturable)
    .bind(&req.blockers)
    .bind(req.attempts)
    .bind(req.successes)
    .bind(&hash)
    .bind(&req.raw)
    .bind(req.network)
    .bind(req.component_version())
    .bind(unsent.0)
    .bind(unsent.1)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_at("heartbeat.insert", e))?;

    // 収集開始日は記録と同じ規則で動く（FR-79）—— **信号なら発信時刻の日**。
    // ただし**閾値が掛かるのは信号だけ**（第 9 回 Q32）—— 端末の時計がそのまま入ってくる側。
    coverage::touch_started_on(
        &mut *tx,
        &req.logical_source,
        req.emitted_at,
        coverage::Arrival::Heartbeat,
    )
    .await
    .map_err(|e| internal_at("heartbeat.started_on", e))?;

    crate::rejected_item::track_in_tx(&mut tx, "heartbeat", item, true, None)
        .await
        .map_err(|e| internal_at("rejected_item.heartbeat", e))?;

    tx.commit()
        .await
        .map_err(|e| internal_at("heartbeat.commit", e))?;

    Ok(HeartbeatResult {
        id: Some(row.map_or(req.id, |(id,)| id)),
        duplicate: row.is_none(),
        accepted: true,
        error: None,
    })
}

/// JSON の解釈を終えた生存信号を、HTTP と同じ格納規則で 1 件保存する。
///
/// 取り込み器は loopback HTTP の可用性に依存せず、`/heartbeat` と同じ冪等キー・
/// 収集開始日の更新・拒否規則を使う。
pub async fn store_heartbeat(
    pool: &sqlx::PgPool,
    request: heartbeat::HeartbeatRequest,
) -> anyhow::Result<HeartbeatResult> {
    #[cfg(test)]
    let app = App::for_test(pool.clone(), "archive-heartbeat");
    // HTTP に出さない内部の App（取り込み器が格納関門を直に呼ぶ）。ログインの口も読み出しの記録も通らない
    #[cfg(not(test))]
    let app = App::new(
        pool.clone(),
        "archive-heartbeat".into(),
        INTERNAL_WEB_PASSWORD,
        INTERNAL_WEB_SESSION_KEY,
        0,
        build_channel(),
    );
    heartbeat_one(
        &app,
        &serde_json::to_value(request).expect("HeartbeatRequest は常に JSON 化できる"),
    )
    .await
    .map_err(|(_, message)| anyhow::anyhow!(message))
}

/// 生存信号の 1 件が知る欄（1 回だけ組む。ST50 / final review R11）。
static HEARTBEAT_FIELDS: contract_version::KnownFields =
    contract_version::KnownFields::of::<heartbeat::HeartbeatRequest>();

/// 生存信号をまとめて受け取る（FR-78）。
///
/// **`/ingest` と統合しない**（design D9）—— `/ingest` は記録のエンベロープ
/// （`event_time` / `tz_id` / `schema_version` / `crs` …）を必須にしており、
/// 生存信号はそのどれも持たない。混ぜると片方のために必須の欄が緩む。
///
/// 400 は「1 件も受け付けなかった」ことを意味する（`/ingest` と同じ約束）。
#[utoipa::path(post, path = "/heartbeat", request_body = Vec<heartbeat::HeartbeatRequest>,
    responses((status = 200, body = Vec<HeartbeatResult>), (status = 400, body = Vec<HeartbeatResult>),
              (status = 401), (status = 426)))]
pub async fn heartbeat_post(
    State(app): State<App>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Result<(StatusCode, Json<Vec<HeartbeatResult>>), crate::contract_version::Refusal> {
    heartbeat_post_route(State(app), headers, Ok(Json(body))).await
}

/// router が使う口。本文を読めなくても、資格情報と見出しの検査の後に断る（final review R8）。
pub(crate) async fn heartbeat_post_route(
    State(app): State<App>,
    headers: HeaderMap,
    body: Result<Json<serde_json::Value>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<Vec<HeartbeatResult>>), crate::contract_version::Refusal> {
    let caller = crate::contract_version::authorize_versioned(&app, &headers).await?;
    // 本文の断り（400 / 413 / 415）は資格情報と見出しの後（426 を先に。final review R8）
    let Json(body) = body?;
    let items: Vec<serde_json::Value> = match body {
        serde_json::Value::Array(a) => a,
        obj @ serde_json::Value::Object(_) => vec![obj],
        _ => return Ok((StatusCode::BAD_REQUEST, Json(Vec::new()))),
    };
    if items.is_empty() {
        return Ok((StatusCode::BAD_REQUEST, Json(Vec::new())));
    }
    let writer = Writer::of(caller);
    let gate = contract_version::ItemGate::new(&app, &caller, &HEARTBEAT_FIELDS);
    let mut results = Vec::with_capacity(items.len());
    for item in &items {
        results.push(match gate.check(item) {
            Some(refusal) => HeartbeatResult {
                id: contract_version::sent_id(item),
                duplicate: false,
                accepted: false,
                error: Some(match refusal {
                    contract_version::ItemRefusal::UnknownField => HeartbeatError::UnknownField,
                    contract_version::ItemRefusal::ContractUnsupported => {
                        HeartbeatError::ContractUnsupported
                    }
                }),
            },
            None => heartbeat_one(&app, item).await?,
        });
        let result = results.last().expect("直前に結果を追加");
        let reason = result.error.and_then(|e| {
            serde_json::to_value(e)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
        });
        if !result.accepted && writer == Writer::Collector {
            crate::rejected_item::track(&app.pool, "heartbeat", item, false, reason.as_deref())
                .await
                .map_err(|e| crate::internal_at("rejected_item.heartbeat", e))?;
        }
    }
    let code = if results.iter().any(|r| r.accepted) {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    let accepted = results.iter().filter(|r| r.accepted).count();
    app.tally.add_heartbeats(accepted);
    tracing::info!(kind = "heartbeat", sent = items.len(), accepted, "生存信号");
    Ok((code, Json(results)))
}

// ------------------------------------------------------------------ 稼働状況

/// `GET /coverage` の絞り込み。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct CoverageQuery {
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
    /// 利用者。**省略すると絞らない**（単一利用者でも列は day one から持つ。FR-29 / 扉 #9）
    user_id: Option<uuid::Uuid>,
}

/// 書庫から入るソースの最終日。イベント表ではなく、追記のみの台帳から導く。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct ArchiveSourceStatus {
    pub logical_source: String,
    pub last_event_on: Option<String>,
    pub last_archive_created_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// `GET /archives/status`（design D12）。画面の「直近に置いた書庫」の箱はここだけを読む。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct ArchivesStatus {
    pub sources: Vec<ArchiveSourceStatus>,
    pub latest_archive: Option<LatestArchiveStatus>,
    /// 読み手のメモリの状態。**台帳は読み終えてから書く**ので、ここにしか無い。
    pub reading: Option<archive::worker::Reading>,
    pub pending_shape: Option<PendingShapeStatus>,
    /// 取り込み器そのものの直近の生存信号。置き場が読めるか・いつ動いたかを画面へ渡す。
    pub inbox: Option<InboxStatus>,
}

/// 直近に置いた書庫の結果。台帳の追記行からのみ導く。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct LatestArchiveStatus {
    pub file_name: Option<String>,
    pub first_seen_at: chrono::DateTime<chrono::Utc>,
    pub outcome: String,
    pub unreadable_kind: Option<String>,
    pub inserted: i64,
    pub duplicate: i64,
    /// 本人が収集を止めていた時間なので入れなかった件数
    pub paused: i64,
    /// **読めなかった件数は台帳の行そのものが持つ**（論理ソース別の行は、格納まで
    /// 進めた項目しか持たない —— 読めなかった項目はどの論理ソースにも属さない）。
    pub unreadable: i64,
    /// `already_read` のときだけ入る、前に読んだ時刻。
    pub previously_read_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// 形の確認を待っている書庫とファイルの数（D16）。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct PendingShapeStatus {
    pub archives: i64,
    pub files: i64,
}

/// 取り込み器の直近の生存信号（D12 / C22）。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct InboxStatus {
    pub capturable: bool,
    pub blockers: Vec<String>,
    pub emitted_at: chrono::DateTime<chrono::Utc>,
}

type ArchiveStatusRow = (
    String,
    Option<chrono::DateTime<chrono::Utc>>,
    Option<chrono::DateTime<chrono::Utc>>,
);

/// 直近に置いた書庫 1 件（`already_read` / `store_failed` を含む。D12）。
///
/// **件数は論理ソースごとの行を足し合わせる** —— 台帳の行そのものは論理ソースを持たない。
/// 読めなかった件数だけは台帳の行の側にある（どの論理ソースにも属さないため）。
async fn latest_archive_for(
    pool: &sqlx::PgPool,
    user_id: uuid::Uuid,
) -> Result<Option<LatestArchiveStatus>, sqlx::Error> {
    type Row = (
        Option<String>,
        chrono::DateTime<chrono::Utc>,
        String,
        Option<String>,
        i32,
        Option<chrono::DateTime<chrono::Utc>>,
        Option<i64>,
        Option<i64>,
        Option<i64>,
    );
    // 後から届いた停止で見えなくした記録は、その書庫から入った分を「止めていた時間」に移す。どの書庫から入ったかは記録の
    // 解析した値にある。読み始めより後に入った分は「入った」から、
    // 前に入っていた分は「重複」から引く。読み始めの前に消えていた分は、どちらにも数えていない。
    // 前に入っていて、読んでいる途中に消えた分は、消えた後に読んだなら「止めていた時間」に数えてあるので、その件数を超えた分だけ引く。
    // 読み始めの時刻が無い行（前からの行）は、入った時の版で分け、読み終えた後に消えた分だけを移す
    let row: Option<Row> = sqlx::query_as(&format!(
        "WITH l AS (SELECT * FROM core.archive_ledger WHERE user_id = $1
                     ORDER BY finished_at DESC, id DESC LIMIT 1),
              n AS (SELECT r.inserted_count, r.duplicate_count, r.paused_count,
                           least(h.fresh, r.inserted_count) AS from_inserted,
                           least(greatest(h.fresh - r.inserted_count, 0) + h.older
                                 + greatest(h.meanwhile - r.paused_count, 0), r.duplicate_count) AS from_duplicate
                      FROM l JOIN core.archive_ledger_source r ON r.ledger_id = l.id
                     CROSS JOIN LATERAL (
                           SELECT count(*) FILTER (WHERE k.fresh AND (l.started_at IS NOT NULL OR k.after)) AS fresh,
                                  count(*) FILTER (WHERE NOT k.fresh AND k.after) AS older,
                                  count(*) FILTER (WHERE NOT k.fresh AND NOT k.after AND e.deleted_at >= l.started_at) AS meanwhile
                             FROM core.event e
                            CROSS JOIN LATERAL (
                                  SELECT CASE WHEN l.started_at IS NULL THEN e.payload->>'parser_version' = l.parser_version
                                              ELSE e.ingest_time >= l.started_at END AS fresh,
                                         e.deleted_at > l.finished_at AS after) k
                            WHERE e.user_id = $1 AND e.logical_source = r.logical_source
                              AND e.deleted_at IS NOT NULL AND e.payload->>'archive_sha256' = l.sha256
                              AND {}
                              -- 停止が無ければ記録を読まない（書庫のソースは件数が多い）
                              AND EXISTS (SELECT 1 FROM core.coverage_span p
                                           WHERE p.user_id = $1 AND p.logical_source = r.logical_source
                                             AND p.kind = 'stopped' AND p.note = '{}')) h)
         SELECT l.file_name, l.discovered_at, l.outcome, l.unreadable_kind, l.unreadable_count,
                previous.finished_at,
                (SELECT sum(inserted_count - from_inserted)::bigint FROM n),
                (SELECT sum(duplicate_count - from_duplicate)::bigint FROM n),
                (SELECT sum(paused_count + from_inserted + from_duplicate)::bigint FROM n)
           FROM l
           LEFT JOIN core.archive_ledger previous ON previous.id = l.already_read_ledger_id",
        pause::taken_out_sql("e"),
        pause::SPAN_NOTE
    ))
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(
        |(
            file_name,
            first_seen_at,
            outcome,
            unreadable_kind,
            unreadable,
            previously_read_at,
            inserted,
            duplicate,
            paused,
        )| LatestArchiveStatus {
            file_name,
            first_seen_at,
            outcome,
            unreadable_kind,
            inserted: inserted.unwrap_or(0),
            duplicate: duplicate.unwrap_or(0),
            paused: paused.unwrap_or(0),
            unreadable: i64::from(unreadable),
            previously_read_at,
        },
    ))
}

/// 台帳から導くので、後で記録を消しても最終日は戻らない（止めた時間なので隠した時だけは戻る）。
pub async fn archives_status_for(
    pool: &sqlx::PgPool,
    user_id: uuid::Uuid,
    reading: Option<archive::worker::Reading>,
) -> Result<ArchivesStatus, sqlx::Error> {
    let rows: Vec<ArchiveStatusRow> = sqlx::query_as(&format!(
        // 最終日の記録が、止めた時間なので後から見えなくなった時は、隠していない中でいちばん新しい記録の時刻にする。
        // その記録をどの書庫が運んだかは残していないので、作られた時刻は、隠していない最終日を持つ書庫から先に選ぶ
        "SELECT s.logical_source, MAX(ls.max_event_at) AS max_event_at,
                -- **最終日を運んだ書庫だけを見る**（D11）。絞らないと、そのソースの
                -- 記録を 1 件も運んでいない書庫の作られた時刻が、1 件も入っていない
                -- ソースに付く（最終日は無いのに「いつまでの書庫か」だけ出る）。
                (array_agg(l.created_at ORDER BY ls.max_event_at DESC, ls.hidden, l.created_at DESC)
                   FILTER (WHERE ls.max_event_at IS NOT NULL))[1] AS archive_created_at
           FROM core.source s
           LEFT JOIN core.archive_ledger l ON l.user_id = $1 AND l.outcome = 'read'
           LEFT JOIN LATERAL (
                SELECT CASE WHEN last.hidden
                            THEN (SELECT e.event_time FROM core.event e
                                   WHERE e.user_id = $1 AND e.logical_source = r.logical_source
                                     AND e.event_time < r.max_event_at AND NOT {out}
                                   ORDER BY e.event_time DESC LIMIT 1)
                            ELSE r.max_event_at END AS max_event_at,
                       last.hidden
                  FROM core.archive_ledger_source r
                 CROSS JOIN LATERAL (
                       SELECT coalesce(bool_and({out}), false) AS hidden
                         FROM core.event e
                        WHERE e.user_id = $1 AND e.logical_source = r.logical_source
                          AND e.event_time = r.max_event_at) last
                 WHERE r.ledger_id = l.id AND r.logical_source = s.logical_source) ls ON true
          WHERE s.logical_source LIKE 'c03-%'
          GROUP BY s.logical_source
          ORDER BY s.logical_source",
        out = pause::taken_out_sql("e")
    ))
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    let latest_archive = latest_archive_for(pool, user_id).await?;
    let (pending_archives, pending_files): (i64, i64) = sqlx::query_as(
        "SELECT count(DISTINCT sha256), count(*) FROM core.archive_pending_shape WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    // **直近の走査を見る**（design D19（仮）。final review R59）。生存信号は日に 1 回なので、
    // 信号だけを見ていると昼に置き場が読めなくなっても翌日まで箱に出なかった。
    // 走査の記録が無い（この列を足す前に動いた）ときだけ直近の信号に倒す。
    let inbox: Option<(bool, Vec<String>, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT capturable, blockers, emitted_at FROM (
           SELECT last_capturable AS capturable, last_blockers AS blockers,
                  scanned_at AS emitted_at, 0 AS rank
             FROM core.archive_scan_counter
            WHERE user_id = $1 AND last_capturable IS NOT NULL
           UNION ALL
           SELECT capturable, blockers, emitted_at, 1 AS rank FROM core.heartbeat
            WHERE user_id = $1 AND logical_source = 's01-archive-inbox'
         ) latest
         ORDER BY rank, emitted_at DESC LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(ArchivesStatus {
        reading,
        pending_shape: (pending_files > 0).then_some(PendingShapeStatus {
            archives: pending_archives,
            files: pending_files,
        }),
        inbox: inbox.map(|(capturable, blockers, emitted_at)| InboxStatus {
            capturable,
            blockers,
            emitted_at,
        }),
        sources: rows
            .into_iter()
            .map(
                |(logical_source, event_at, created_at)| ArchiveSourceStatus {
                    logical_source,
                    last_event_on: event_at.map(|time| {
                        (time + chrono::Duration::hours(9))
                            .date_naive()
                            .format("%F")
                            .to_string()
                    }),
                    last_archive_created_at: created_at,
                },
            )
            .collect(),
        latest_archive,
    })
}

/// 書庫の台帳と論理ソースごとの最終日を返す。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct ArchivesStatusQuery {
    /// **名乗りは省ける**（他の読み出しと同じ。省けば既定の利用者）。必須にしていたときは
    /// 画面が `user_id` を付けずに呼ぶので必ず 400 になり、箱が「読み出せませんでした」だけだった（R47）。
    pub user_id: Option<uuid::Uuid>,
}

#[utoipa::path(get, path = "/archives/status", params(ArchivesStatusQuery),
    responses((status = 200, body = ArchivesStatus), (status = 401)))]
pub async fn archives_status_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<ArchivesStatusQuery>,
) -> Result<Json<ArchivesStatus>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let reading = app.reading.read().ok().and_then(|slot| slot.clone());
    archives_status_for(&app.pool, q.user_id.unwrap_or_default(), reading)
        .await
        .map(Json)
        .map_err(|error| internal_at("archives.status", error))
}

// ------------------------------------------------------------------ 途切れ（ST14）

/// `GET /outages` の絞り込み。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct OutagesQuery {
    /// 端末識別子。**あれば**「この端末に返した」を台帳に残す（収集アプリは必ず付ける）。
    device_id: Option<String>,
    /// 利用者。省略すると既定の利用者（ほかの読み出しと同じ）
    user_id: Option<uuid::Uuid>,
}

#[derive(Debug, Clone, Copy, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OutagesStatus {
    /// 判定した。`outages` が付く
    Ready,
    /// 起動してから `OUTAGE_WARMUP` の間。判定も台帳への書き込みもしない
    WarmingUp,
}

/// 途切れているソース 1 つ。**記録の中身（座標・題名・原文）は持たない。**
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct OutageItem {
    /// 途切れの識別子。続く間は同じ・戻ってまた途切れたら別
    pub episode_id: i64,
    pub logical_source: String,
    pub display_name: String,
    /// 最後に生きていた時刻。`reason = not_sending` のときは最も古い未送信を積んだ時刻（D5（仮））
    pub last_alive_at: chrono::DateTime<chrono::Utc>,
    /// 途切れの理由（CH35 / D5（仮））。`stopped`（収集が止まっている）か `not_sending`（生きているが送れていない）。
    /// 読む側は欄が無ければ `stopped` と読む
    pub reason: OutageReason,
}

/// 途切れの理由。`outage::Reason` の応答の形。
#[derive(Debug, Clone, Copy, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OutageReason {
    Stopped,
    NotSending,
}

impl From<outage::Reason> for OutageReason {
    fn from(r: outage::Reason) -> Self {
        match r {
            outage::Reason::Stopped => Self::Stopped,
            outage::Reason::NotSending => Self::NotSending,
        }
    }
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct OutagesResponse {
    pub status: OutagesStatus,
    pub judged_at: chrono::DateTime<chrono::Utc>,
    /// `status = ready` のときだけ。表示名の昇順（同じなら論理ソース名）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outages: Option<Vec<OutageItem>>,
}

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ServerAlertsStatus {
    Ready,
    Pending,
}

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ServerAlertItem {
    pub alert_id: i64,
    pub domain: String,
    pub kind: String,
    pub since: chrono::DateTime<chrono::Utc>,
    pub last_success_at: Option<chrono::DateTime<chrono::Utc>>,
    /// 戻せるかを試す時期の知らせで、まだ戻せていない訳。戻せた事があるとき（`last_success_at` がある）と、ほかの知らせには無い。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial_standing: Option<offsite::trial::TrialStanding>,
}

#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ServerAlertsResponse {
    pub status: ServerAlertsStatus,
    pub judged_at: chrono::DateTime<chrono::Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alerts: Option<Vec<ServerAlertItem>>,
}

#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct ServerAlertsQuery {
    pub user_id: Option<uuid::Uuid>,
    pub device_id: Option<String>,
}

#[utoipa::path(get, path = "/server-alerts", params(ServerAlertsQuery),
    responses((status = 200, body = ServerAlertsResponse), (status = 401)))]
pub async fn server_alerts_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<ServerAlertsQuery>,
) -> Result<Json<ServerAlertsResponse>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let now = app.now();
    let user = q.user_id.unwrap_or_default();
    let backup = backup::settings::current_config(&app)
        .await
        .or_else(|| app.backup.clone());
    let chosen = backup
        .as_ref()
        .and_then(|config| config.chosen_mark())
        .map(|mark| backup::alert::Chosen::Selected {
            mark: mark.to_owned(),
        })
        .unwrap_or(backup::alert::Chosen::NotSelected);

    let progress = match &app.backup_state {
        backup::BackupState::Running(progress) => progress.lock().ok().map(|p| p.clone()),
        _ => None,
    };
    let initial = backup::alert::judge(
        &app.backup_state,
        Ok(None),
        backup::alert::ManifestTimes {
            default: None,
            chosen: None,
        },
        progress.as_ref(),
        chosen.clone(),
        now,
    );
    if matches!(initial, backup::alert::Judged::Pending) {
        return Ok(Json(ServerAlertsResponse {
            status: ServerAlertsStatus::Pending,
            judged_at: now,
            alerts: None,
        }));
    }

    let (record, manifests) = if let Some(config) = backup.clone() {
        tokio::task::spawn_blocking(move || {
            (
                backup::status::read_record_for_alert(&config),
                backup::status::manifest_times_for_alert(&config),
            )
        })
        .await
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal error".to_owned(),
            )
        })?
    } else {
        (
            Ok(None),
            backup::alert::ManifestTimes {
                default: None,
                chosen: None,
            },
        )
    };
    let controls = backup
        .as_ref()
        .map(|config| {
            backup::controls::read_or_default(&config.controls_file()).map(|controls| {
                backup::alert::AlertControls {
                    local_enabled: controls.local.enabled,
                    local_off_since: controls.local.off_since,
                    local_enabled_since: controls.local.enabled_since,
                    offsite_enabled: controls.offsite.enabled,
                    offsite_off_since: controls.offsite.off_since,
                    offsite_configured: config.offsite.configuration_status() == "ok",
                    offsite_last_success_at: crate::offsite::status::read(
                        &config.offsite.state_dir,
                    )
                    .last_sent
                    .map(|sent| sent.finished_at),
                }
            })
        })
        .unwrap_or(Ok(backup::alert::AlertControls::default()));
    let judged = backup::alert::judge_with_controls(
        &app.backup_state,
        match &record {
            Ok(Some(record)) => Ok(Some(record)),
            Ok(None) => Ok(None),
            Err(()) => Err(()),
        },
        manifests,
        progress.as_ref(),
        chosen.clone(),
        now,
        controls.map_err(|_| ()),
    );
    let mut alerts = Vec::new();
    let has_backup = judged.iter().any(|alert| {
        matches!(
            alert.kind,
            backup::alert::BackupAlertKind::Stale
                | backup::alert::BackupAlertKind::ChosenUnavailable
                | backup::alert::BackupAlertKind::Unreadable
                | backup::alert::BackupAlertKind::LocalOff
                | backup::alert::BackupAlertKind::LocalOffLong
        )
    });
    // 戻せるかを試す時期（#610）。バックアップの異常とは別の領域にして、並べて出す
    let trial = match (&app.backup_state, backup) {
        (backup::BackupState::Off, _) | (_, None) => None,
        (_, Some(config)) => {
            tokio::task::spawn_blocking(move || offsite::trial::alert(&config, now))
                .await
                .map_err(|_| {
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "internal error".to_owned(),
                    )
                })?
        }
    };
    let has_offsite = judged.iter().any(|alert| {
        matches!(
            alert.kind,
            backup::alert::BackupAlertKind::OffsiteOff
                | backup::alert::BackupAlertKind::OffsiteOffLong
                | backup::alert::BackupAlertKind::OffsiteNoSource
        )
    });
    for (domain, present) in [("backup", has_backup), ("offsite", has_offsite)] {
        if !present {
            alerts.extend(
                server_alert_store::close_domain(
                    &app.pool,
                    user,
                    now,
                    q.device_id.as_deref(),
                    domain,
                )
                .await
                .map_err(|e| internal_at("server_alerts.judge", e))?,
            );
        }
    }
    for alert in judged {
        alerts.extend(
            server_alert_store::judge_and_record(
                &app.pool,
                user,
                now,
                q.device_id.as_deref(),
                backup::alert::Judged::Ready(Some(alert)),
            )
            .await
            .map_err(|e| internal_at("server_alerts.judge", e))?,
        );
    }
    alerts.extend(
        server_alert_store::record_restore_trial(
            &app.pool,
            user,
            now,
            q.device_id.as_deref(),
            trial,
        )
        .await
        .map_err(|e| internal_at("server_alerts.judge", e))?,
    );
    alerts.extend(
        originals_check::alerts(&app, user, now, q.device_id.as_deref())
            .await
            .map_err(|e| internal_at("server_alerts.originals", e))?,
    );
    Ok(Json(ServerAlertsResponse {
        status: ServerAlertsStatus::Ready,
        judged_at: now,
        alerts: Some(
            alerts
                .into_iter()
                .map(|alert| ServerAlertItem {
                    trial_standing: trial
                        .filter(|_| alert.domain == "restore_trial")
                        .and_then(|trial| trial.standing),
                    last_success_at: alert.last_success_at,
                    alert_id: alert.alert_id,
                    domain: alert.domain,
                    kind: alert.kind,
                    since: alert.since,
                })
                .collect(),
        ),
    }))
}

/// 収集が途切れているソースと、端末に返したことの台帳（ST14 / design D5・D6・D7）。
#[utoipa::path(get, path = "/outages", params(OutagesQuery),
    responses((status = 200, body = OutagesResponse), (status = 401)))]
pub async fn outages_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<OutagesQuery>,
) -> Result<Json<OutagesResponse>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let now = app.now();
    if app.uptime() < app.warmup {
        return Ok(Json(OutagesResponse {
            status: OutagesStatus::WarmingUp,
            judged_at: now,
            outages: None,
        }));
    }
    let user = q.user_id.unwrap_or_default();
    // 材料を読むのも判定も台帳の助言ロックの中（review/code.md R2）
    let episodes = outage_store::judge_and_record(&app.pool, user, now, q.device_id.as_deref())
        .await
        .map_err(|e| internal_at("outages.judge", e))?;
    Ok(Json(OutagesResponse {
        status: OutagesStatus::Ready,
        judged_at: now,
        outages: Some(
            episodes
                .into_iter()
                .map(|e| OutageItem {
                    episode_id: e.episode_id,
                    logical_source: e.outage.logical_source,
                    display_name: e.outage.display_name,
                    last_alive_at: e.outage.last_alive_at,
                    reason: e.outage.reason.into(),
                })
                .collect(),
        ),
    }))
}

/// `GET /sources` の絞り込み。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct SourcesQuery {
    /// 利用者。省略すると既定の利用者（ほかの読み出しと同じ）
    user_id: Option<uuid::Uuid>,
}

/// ソースの取り方・契機・取得の間隔と、書庫の通知までの残り日数（ST13 / design D10）。
#[utoipa::path(get, path = "/sources", params(SourcesQuery),
    responses((status = 200, body = sources::SourcesResponse), (status = 401)))]
pub async fn sources_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<SourcesQuery>,
) -> Result<Json<sources::SourcesResponse>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    sources::read(&app.pool, q.user_id.unwrap_or_default(), app.now())
        .await
        .map(Json)
        .map_err(|e| internal_at("sources.read", e))
}

/// ソース × 日 の 8 状態を返す（FR-54）。**状態は行に焼かず導出する**（design D6）。
#[utoipa::path(get, path = "/coverage", params(CoverageQuery),
    responses((status = 200, body = Vec<coverage::SourceCoverage>), (status = 401)))]
pub async fn coverage_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<CoverageQuery>,
) -> Result<Json<Vec<coverage::SourceCoverage>>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    // **NFR-13 の 5 ソースの順で返す**（登録簿の並び順ではない）。画面の縦の並びがこれになる。
    //
    // **`of_sources` が名前ごとに引き継ぎの鎖を解決する**（第 8 回 Q31 /
    // review/code-r2.md の R3）。ここで定数名のまま引いていたときは、達成の側だけが
    // 鎖の先端を数え、**格子と達成パネルが別の 5 本を見ていた** ——
    // 後継のソースの格子が画面のどこにも出ず、いま実際に収集しているソースの途絶が
    // 稼働状況の画面から消えていた。
    let mut names: Vec<String> = coverage::must_sources()
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    // 集計は Must の 5 本の直後・書庫の前（D10（仮））。達成（`must_sources()`）には入れない
    names.push(coverage::ROLLUP_SOURCE.to_string());
    let archive_names: Vec<String> = sqlx::query_scalar(
        "SELECT logical_source FROM core.source
          WHERE logical_source LIKE 'c03-%' ORDER BY display_name, logical_source",
    )
    .fetch_all(&app.pool)
    .await
    .map_err(|e| internal_at("coverage.archive_sources", e))?;
    names.extend(archive_names);
    let out = coverage::of_sources(&app.pool, q.user_id, &names, q.from, q.to)
        .await
        .map_err(|e| internal_at("coverage.of_sources", e))?;
    Ok(Json(out))
}

/// `GET /coverage/achievement` の絞り込み。**期間は取らない**（第 6 回 Q23）——
/// 窓が仕様で決まったので、呼び出し側に委ねると合否が動く。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct AchievementQuery {
    user_id: Option<uuid::Uuid>,
}

/// 5 ソースの達成日数と分母、合否、確定か暫定か（NFR-13）。
#[utoipa::path(get, path = "/coverage/achievement", params(AchievementQuery),
    responses((status = 200, body = coverage::Achievement), (status = 401)))]
pub async fn achievement_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<AchievementQuery>,
) -> Result<Json<coverage::Achievement>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let today = today_jst();
    let got = coverage::achievement(&app.pool, q.user_id, today, &coverage::must_sources())
        .await
        .map_err(|e| internal_at("coverage.achievement", e))?;
    Ok(Json(got))
}

/// いまの `Asia/Tokyo` の日付。**日境界の決定はここにも効く**（深掘り Q2）。
fn today_jst() -> chrono::NaiveDate {
    // JST は 1951 年以降 夏時間を持たない固定の +09:00 なので、ずらしてから日を取れば
    // PostgreSQL の `AT TIME ZONE 'Asia/Tokyo'` と同じ日になる。
    // **失敗しうる経路を作らない** —— 落ちる代わりに UTC の日を返す実装にすると、
    // 日境界が黙って 9 時間ずれる（NFR-13 の分母がぶれる）。
    //
    // **日を引く式は `stay_store::jst_date` の 1 本だけ**（ST19）。ここに同じ式を
    // 書き写していたときは、片方だけ直しても誰も気付かない形になっていた
    // （画面とサーバで割れた ST02 の R10 と同じ型）。
    stay_store::jst_date(chrono::Utc::now())
}

// ------------------------------------------------------------------ 個人属性（ST19）

/// `GET /attributes` の絞り込み。**利用者は名乗り**（ST29 まで。ほかの読み出しと同じ）。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct AttributesQuery {
    user_id: Option<uuid::Uuid>,
}

/// 種類ごとのいまの値・予定・積んだ主張・取り消された主張を返す（design D8）。
///
/// **先頭で住所と職業を置く**（design D7（仮））—— 種類を 1 つも持たない利用者が
/// 最初に見る画面が空にならないため。反転条件は design D7。
#[utoipa::path(get, path = "/attributes", params(AttributesQuery),
    responses((status = 200, body = attributes::AttributesView), (status = 401)))]
pub async fn attributes_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<AttributesQuery>,
) -> Result<Json<attributes::AttributesView>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let today = app.today();
    attributes_store::attributes_view(&app.pool, q.user_id.unwrap_or_default(), today)
        .await
        .map(Json)
        .map_err(|e| internal_at("attributes.view", e))
}

/// `GET /places` の絞り込み。**利用者は名乗り**（ST29 まで。ほかの読み出しと同じ）。
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct PlacesQuery {
    user_id: Option<uuid::Uuid>,
}

/// 場所のいまの値と前の値・座標の版を返す（design D6 / D7 / D15）。
#[utoipa::path(get, path = "/places", params(PlacesQuery),
    responses((status = 200, body = places::PlacesView), (status = 401), (status = 500)))]
pub async fn places_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<PlacesQuery>,
) -> Result<Json<places::PlacesView>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    places::places_view(&app.pool, q.user_id.unwrap_or_default(), app.today())
        .await
        .map(Json)
        .map_err(|e| internal_at("places.view", e))
}

/// 名前の無い、よく居た所を全部返す（design D10 / D15）。上位で切るのは画面。
#[utoipa::path(get, path = "/places/candidates", params(PlacesQuery),
    responses((status = 200, body = places::CandidatesView), (status = 401), (status = 500)))]
pub async fn place_candidates_get(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<PlacesQuery>,
) -> Result<Json<places::CandidatesView>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    places::candidates_of(&app.pool, q.user_id.unwrap_or_default(), app.today())
        .await
        .map(Json)
        .map_err(|e| internal_at("places.candidates", e))
}

/// 種類を足す（design D7）。空・いまある名前と重なるものは 400。
#[utoipa::path(post, path = "/attributes/kinds",
    request_body = attributes_store::KindRequest,
    responses((status = 200, body = attributes_store::KindCreated),
              (status = 400, body = attributes_store::KindErrorBody), (status = 401)))]
pub async fn attributes_kind_post(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<attributes_store::KindRequest>,
) -> Result<Json<attributes_store::KindCreated>, (StatusCode, Json<attributes_store::KindErrorBody>)>
{
    authorize(&app, &headers).await.map_err(unauthorized_kind)?;
    let user_id = req.user_id.unwrap_or_default();
    match attributes_store::add_kind(&app.pool, user_id, &req.name)
        .await
        .map_err(|e| unauthorized_kind(internal_at("attributes.add_kind", e)))?
    {
        Ok(created) => Ok(Json(created)),
        // **受け取った名前は載せない**（`IngestError` と同じ向き。design D5 / 製造準備 A-2）
        Err(why) => Err(kind_error_body(why)),
    }
}

/// 合言葉と DB の失敗を、種類の口の応答の形へ落とす。
///
/// **状態符号はそのまま**（401 / 500）で、本文だけ種類の口の形にする ——
/// 画面は 400 のときだけ本文の種別を読む（`web/src/attributes.ts` の `readKindResponse`）。
fn unauthorized_kind(
    e: (StatusCode, String),
) -> (StatusCode, Json<attributes_store::KindErrorBody>) {
    (
        e.0,
        Json(attributes_store::KindErrorBody {
            error: attributes_store::KindError::UnknownKind,
        }),
    )
}

/// 種類の名前を変える（design D7）。**前の名前は台帳に残る**（追記のみ）。
#[utoipa::path(post, path = "/attributes/kinds/{id}/names",
    params(("id" = uuid::Uuid, Path, description = "種類の識別子")),
    request_body = attributes_store::KindRequest,
    responses((status = 204), (status = 400, body = attributes_store::KindErrorBody), (status = 401)))]
pub async fn attributes_kind_name_post(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    Json(req): Json<attributes_store::KindRequest>,
) -> Result<StatusCode, (StatusCode, Json<attributes_store::KindErrorBody>)> {
    authorize(&app, &headers).await.map_err(unauthorized_kind)?;
    let user_id = req.user_id.unwrap_or_default();
    match attributes_store::rename_kind(&app.pool, user_id, id, &req.name)
        .await
        .map_err(|e| unauthorized_kind(internal_at("attributes.rename_kind", e)))?
    {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(why) => Err(kind_error_body(why)),
    }
}

/// 場所の器を作る（ST21 / design D1）。識別子は画面が決めて渡す。
/// 同じ利用者の同じ識別子は 200（押し直しで器を 2 つにしない）、別の利用者の識別子は 400。
#[utoipa::path(post, path = "/places",
    request_body = places::PlaceCreateRequest,
    responses((status = 200, body = places::PlaceCreated),
              (status = 400, body = places::PlaceErrorBody),
              (status = 401, body = places::PlaceUnavailableBody),
              (status = 500, body = places::PlaceUnavailableBody)))]
pub async fn places_post(
    State(app): State<App>,
    headers: HeaderMap,
    Json(req): Json<places::PlaceCreateRequest>,
) -> axum::response::Response {
    // `Result<_, Response>` にしない。`Err` が 128 バイトを超えて clippy の
    // `result_large_err` に当たる（CI の rust job）。応答はどの枝も `Response` で返す。
    use axum::response::IntoResponse as _;
    let unavailable = |code: StatusCode| {
        let error = places::PlaceUnavailable::Unavailable;
        (code, Json(places::PlaceUnavailableBody { error })).into_response()
    };
    if let Err((code, _)) = authorize(&app, &headers).await {
        return unavailable(code);
    }
    let user_id = req.user_id.unwrap_or_default();
    match places::create_place(&app.pool, user_id, req.id).await {
        Err(e) => unavailable(internal_at("places.create", e).0),
        Ok(Ok(created)) => Json(created).into_response(),
        Ok(Err(error)) => (
            StatusCode::BAD_REQUEST,
            Json(places::PlaceErrorBody { error }),
        )
            .into_response(),
    }
}

/// 断った理由を本文にする。**種別の名前だけ**（受け取った値は載せない）。
///
/// **`Json` で返す**（review/code.md R8）。`String` で返すと axum が
/// `text/plain` を付け、`application/json` と宣言した OpenAPI と食い違う。
/// `tools/check-openapi.sh` は欄の名前しか見ないので、ずれても通ってしまう。
fn kind_error_body(
    why: attributes_store::KindError,
) -> (StatusCode, Json<attributes_store::KindErrorBody>) {
    (
        StatusCode::BAD_REQUEST,
        Json(attributes_store::KindErrorBody { error: why }),
    )
}

/// `GET /events` の絞り込み。**時刻は文字列で受けて自分で読む** —— ずれの無い時刻を 400 で断るため。
#[derive(Debug, Default, Deserialize, utoipa::IntoParams)]
pub struct EventsQuery {
    /// 期間の始まり（含む）。UTC からのずれを持つ RFC 3339（例 `2026-09-08T00:00:00+09:00`・`2026-09-07T15:00:00Z`）。
    /// クエリ文字列では `+` を `%2B` に符号化する（そのままだと空白として読まれ 400 になる）。`to` と両方そろえる
    from: Option<String>,
    /// 期間の終わり（含まない）。形は `from` と同じ（RFC 3339・`+` は `%2B`・`Z` 可）。`from` より後
    to: Option<String>,
    /// 論理ソースで絞る（期間と併用できる）
    source: Option<String>,
}

/// 期間 `[$1, $2)` に重なる、**終わりのある**記録の引き方（design D8 / D10）。
/// 部分索引 `event_end_range` の式に当て（閉区間なので広め）、正確な条件で絞る。
/// 試験が `EXPLAIN` を取るので、本体と同じ文字列を 1 か所で持つ。
macro_rules! events_end_side_sql {
    () => {
        "SELECT * FROM core.event_live
          WHERE end_time IS NOT NULL
            AND tstzrange(event_time, greatest(event_time, end_time), '[]')
                && tstzrange($1, $2, '[)')
            AND ((end_time > event_time AND event_time < $2 AND end_time > $1)
              OR (end_time <= event_time AND event_time >= $1 AND event_time < $2))"
    };
}

#[cfg(test)]
pub(crate) const EVENTS_END_SIDE_SQL: &str = events_end_side_sql!();

type Period = (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>);

/// `GET /events` の期間を読む。`from` / `to` は両方そろえ、UTC からのずれを持つ RFC 3339 で、`from < to`。
/// 本文は種別の名前だけ（送られた値を返さない）。
fn parse_period(q: &EventsQuery) -> Result<Option<Period>, (StatusCode, String)> {
    let bad = || (StatusCode::BAD_REQUEST, "invalid_period".to_string());
    let read = |s: &str| {
        chrono::DateTime::parse_from_rfc3339(s)
            .map(|t| t.with_timezone(&chrono::Utc))
            .map_err(|_| bad())
    };
    match (q.from.as_deref(), q.to.as_deref()) {
        (None, None) => Ok(None),
        (Some(from), Some(to)) => {
            let (from, to) = (read(from)?, read(to)?);
            if from < to {
                Ok(Some((from, to)))
            } else {
                Err(bad())
            }
        }
        _ => Err(bad()),
    }
}

type EventDbRow = (
    uuid::Uuid,
    String,
    chrono::DateTime<chrono::Utc>,
    String,
    String,
    String,
    Option<chrono::DateTime<chrono::Utc>>,
    Option<i32>,
    Option<String>,
);

/// 削除されていない記録を時刻順に返す（FR-50 のビュー越し）。
///
/// `from` / `to` があれば、期間 `[from, to)` に重なるものだけ（design D8 / D10）。幅は
/// `[event_time, end_time)`、終わりが無い・同じ・前の記録は始まりの点。
#[utoipa::path(get, path = "/events", params(EventsQuery),
    responses((status = 200, body = Vec<EventRow>), (status = 400), (status = 401)))]
pub async fn events(
    State(app): State<App>,
    headers: HeaderMap,
    Query(q): Query<EventsQuery>,
) -> Result<Json<Vec<EventRow>>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let period = parse_period(&q)?;
    // 素のテーブルではなくビューを引く。論理削除を全クエリに効かせるため（A-3）。
    // ソースの絞り込みは、有るときだけ条件を足す（`$n IS NULL OR …` の 1 本にすると、準備済みの文が汎用の計画に
    // 切り替わった後は `?source=` でも索引を使えず全件を読む。review/code.md R22）。
    let rows = match period {
        None => {
            let sql = format!(
                "SELECT id, logical_source, event_time, tz_id, origin, raw,
                        end_time, end_tz_offset_min, end_tz_id
                   FROM core.event_live
                  {}
                  ORDER BY event_time, id",
                if q.source.is_some() {
                    "WHERE logical_source = $1"
                } else {
                    ""
                }
            );
            let query = sqlx::query_as::<_, EventDbRow>(&sql);
            match q.source.as_deref() {
                Some(source) => query.bind(source),
                None => query,
            }
            .fetch_all(&app.pool)
            .await
        }
        // 終わりのある行は部分索引 `event_end_range` の式に当て（閉区間なので広め）、正確な条件で絞る。
        // 終わりの無い行は時刻の索引（D10）。
        Some((from, to)) => {
            let sql = format!(
                "SELECT id, logical_source, event_time, tz_id, origin, raw,
                        end_time, end_tz_offset_min, end_tz_id
                   FROM (
                     {}
                     UNION ALL
                     SELECT * FROM core.event_live
                      WHERE end_time IS NULL AND event_time >= $1 AND event_time < $2
                   ) e
                  {}
                  ORDER BY event_time, id",
                events_end_side_sql!(),
                if q.source.is_some() {
                    "WHERE logical_source = $3"
                } else {
                    ""
                }
            );
            let query = sqlx::query_as::<_, EventDbRow>(&sql).bind(from).bind(to);
            match q.source.as_deref() {
                Some(source) => query.bind(source),
                None => query,
            }
            .fetch_all(&app.pool)
            .await
        }
    }
    .map_err(|e| internal_at("events.select", e))?;
    Ok(Json(
        rows.into_iter()
            .map(
                |(
                    id,
                    logical_source,
                    event_time,
                    tz_id,
                    origin,
                    raw,
                    end_time,
                    end_tz_offset_min,
                    end_tz_id,
                )| EventRow {
                    id,
                    logical_source,
                    event_time,
                    tz_id,
                    origin,
                    raw,
                    end_time,
                    end_tz_offset_min,
                    end_tz_id,
                },
            )
            .collect(),
    ))
}

/// 未捕捉の異常がログに出ることを確かめるためだけの経路。既定では生えない。
async fn selftest_panic() -> &'static str {
    panic!("selftest: 意図的な異常")
}

/// DB の失敗を畳む。**ログに出すのは SQLSTATE と操作名だけ**（A-2 / design D20）。
///
/// `sqlx::Error` の Display は `error returned from database: <PostgreSQL の本文>` で、
/// PostgreSQL は `invalid input syntax for type ...: "<値>"` のように**入力値を本文に含める**。
/// 種別＝ SQLSTATE なら値を含まない。
///
/// **どの操作で落ちたかを添える**（review/code.md の R26）。
/// `ingest_one` だけで 3 本、`heartbeat_one` で 3 本、読み出しでさらに数本の SQL が
/// 同じ 1 行に畳まれていた。SQLSTATE `08006` が出たとき、それが
/// 「記録は入ったが稼働記録が落ちた」（R2）なのか登録簿の照会が落ちただけなのかを
/// ログから区別できない。**操作名は値ではない**ので、A-2 は出さない理由にならない。
fn internal_at(op: &'static str, e: sqlx::Error) -> (StatusCode, String) {
    let code = e
        .as_database_error()
        .and_then(|d| d.code())
        .map(|c| c.into_owned())
        .unwrap_or_else(|| "unknown".into());
    tracing::error!(kind = "db", op = op, sqlstate = %code, "データベース操作に失敗");
    (StatusCode::INTERNAL_SERVER_ERROR, "internal error".into())
}

/// 全 route と、印で認めた応答の寿命の出し直し（design D18）。
pub fn router(app: App) -> Router {
    router_with_assets(app, web_assets::generated())
}

pub(crate) fn router_with_assets(app: App, assets: web_assets::Assets) -> Router {
    let api = api_router(app)
        .fallback(web_assets::fallback)
        .layer(axum::Extension(assets));
    Router::new()
        .fallback_service(api)
        .layer(axum::middleware::from_fn(strip_api_prefix))
        // サーバの全応答は写しを保存させない（C4 / D10）。404・500 も含めて最も外側で付ける
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
}

async fn strip_api_prefix(
    mut req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    if let Some(path) = req.uri().path().strip_prefix("/api") {
        if path.is_empty() || path.starts_with('/') {
            let path = if path.is_empty() { "/" } else { path };
            let path_and_query = match req.uri().query() {
                Some(query) => format!("{path}?{query}"),
                None => path.to_owned(),
            };
            *req.uri_mut() = path_and_query
                .parse()
                .expect("/api を剥がした URI は正しい形");
        }
    }
    next.run(req).await
}

fn api_router(app: App) -> Router {
    // 収集アプリの 4 つの JSON の口が知る欄を、最初の要求の前に組む（ST50 / final review R11）
    contract_version::warm_known_fields(&[
        &INGEST_FIELDS,
        &HEARTBEAT_FIELDS,
        &drops::DROP_FIELDS,
        &media_missing::MISSING_FIELDS,
        &pause::PAUSE_FIELDS,
    ]);
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/contract", get(contract_version::contract_get))
        .route(
            "/ingest",
            post(ingest_route).layer(axum::extract::DefaultBodyLimit::max(
                ingest::INGEST_BODY_LIMIT_BYTES,
            )),
        )
        .route("/heartbeat", post(heartbeat_post_route))
        .route("/drops", post(drops::drops_post_route))
        .route("/media/missing", post(media_missing::missing_post_route))
        .route("/media/summary", get(media_summary::summary_get))
        .route("/media/storage", get(storage_watch::storage_get))
        .route("/media/originals-check", get(originals_check::check_get))
        // この経路だけ本文の上限が 1 GiB（ほかの経路の 2 MB は変えない。design D10）
        .route(
            "/media/originals/{sha256}",
            put(media::put_original)
                .head(media::head_original)
                .layer(axum::extract::DefaultBodyLimit::max(app.media.body_limit())),
        )
        .route("/events", get(events))
        .route("/question-set", get(question_set::get))
        .route("/coverage", get(coverage_get))
        .route("/coverage/achievement", get(achievement_get))
        .route("/archives/status", get(archives_status_get))
        .route("/outages", get(outages_get))
        .route("/pauses", get(pause::pauses_get).post(pause::pauses_post))
        .route("/server-alerts", get(server_alerts_get))
        .route("/sources", get(sources_get))
        .route("/stays", get(stays_get))
        .route("/day", get(day_get))
        .route("/day/records", get(day_records_get))
        .route("/feelings", get(feelings_get))
        .route(
            "/feelings/reminder",
            get(feelings_reminder_get).post(feelings_reminder_post),
        )
        .route("/stays/detail", get(stays_detail_get))
        .route("/stays/erase", post(stays_erase))
        .route("/stays/restore", post(stays_restore))
        .route("/records/withhold", post(withhold::withhold_post))
        .route("/records/withhold/release", post(withhold::release_post))
        .route("/stays/purge", post(stays_purge))
        .route("/stays/purge/preview", get(stays_purge_preview_get))
        .route("/stays/rebuild", post(stays_rebuild))
        .route("/stays/criteria", get(stays_criteria_get))
        .route("/places", get(places_get).post(places_post))
        .route("/places/candidates", get(place_candidates_get))
        .route("/export", post(export_post).get(export_get))
        .route("/export/summary", get(export_summary_get))
        .route("/attributes", get(attributes_get))
        .route("/attributes/kinds", post(attributes_kind_post))
        .route(
            "/attributes/kinds/{id}/names",
            post(attributes_kind_name_post),
        )
        .route(
            "/satellites",
            get(satellite_admin::satellites_get).post(satellite_admin::satellites_post),
        )
        .route("/kinds", get(kinds::kinds_get))
        .route(
            "/sources/{logical_source}/kind",
            put(kinds::source_kind_put),
        )
        .route(
            "/satellites/{id}",
            delete(satellite_admin::satellites_delete),
        )
        .route(
            "/satellites/{id}/credentials",
            post(satellite_admin::credentials_post),
        )
        .route(
            "/satellites/{id}/approvals",
            post(approvals::approvals_post),
        )
        .route(
            "/satellites/{id}/approvals/{kind}/{direction}",
            delete(approvals::approvals_delete),
        )
        .route(
            "/satellites/{id}/declarations/{kind}/{direction}/dismiss",
            post(approvals::dismiss_post),
        )
        .route(
            "/satellites/{id}/credentials/{cid}",
            delete(satellite_admin::credentials_delete),
        )
        .route(
            "/session",
            post(web_session::session_post)
                .delete(web_session::session_delete)
                .get(web_session::session_get),
        )
        .route("/collector-setup", post(web_session::collector_setup_post))
        .route("/collector-token", post(web_session::collector_token_post))
        .route("/web-password", post(web_session::web_password_post))
        .route("/update-status", get(update_status::get))
        .route("/backup-status", get(backup::status::get))
        .route("/backup/settings", get(backup::settings::get))
        .route("/backup/drives", get(backup::settings::get_drives))
        .route("/backup/settings/local", put(backup::settings::put_local))
        .route(
            "/backup/settings/offsite",
            put(backup::settings::put_offsite),
        )
        .route(
            "/backup/leftovers/repos/{index}",
            delete(backup::settings::delete_leftover_repo),
        )
        .route("/backup/take-now", post(backup::now::take_now))
        .route("/backup/offsite/send-now", post(backup::now::send_now))
        .route(
            "/backup/offsite/restore-trial",
            post(offsite::trial::start).delete(offsite::trial::cancel),
        )
        // 衛星向けの口（ST42）。契約は `satellite_api::SatelliteApiDoc` が持ち、内部の口の契約に載せない
        .route(
            "/satellite/v1/me",
            get(satellite_api::me_get).fallback(satellite_api::method_not_allowed),
        )
        .route(
            "/satellite/v1/declaration",
            put(satellite_api::declaration_put)
                .get(satellite_api::declaration_get)
                .fallback(satellite_api::method_not_allowed),
        )
        .route(
            "/satellite/v1/records",
            // HEAD は GET のハンドラへ回さない（本文を送らないのに、返したとして台帳に残る。review/code.md R8）
            get(satellite_api::records_get)
                .head(satellite_api::method_not_allowed)
                .fallback(satellite_api::method_not_allowed),
        )
        .route(
            "/satellite/v1/stay-places",
            get(satellite_api::stay_places_get)
                .head(satellite_api::method_not_allowed)
                .fallback(satellite_api::method_not_allowed),
        )
        .route(
            "/satellite/v1/place-periods",
            get(satellite_api::place_periods_get)
                .head(satellite_api::method_not_allowed)
                .fallback(satellite_api::method_not_allowed),
        )
        // 版の受け口（ST42 D11）。字面の道に当たらない衛星向けの求めを断る。契約の口ではない
        .route("/satellite", any(satellite_api::unmatched))
        .route("/satellite/", any(satellite_api::unmatched))
        .route("/satellite/{*rest}", any(satellite_api::unmatched))
        // route_layer: `MatchedPath` が要る。書けなければハンドラを呼ばない（D8。衛星向けの道は ST42 D13）
        .route_layer(axum::middleware::from_fn_with_state(
            app.clone(),
            access_log::middleware,
        ))
        // 本文の上限で断った要求を経路と大きさだけ残す（CH35 D10（仮）。上限の値と答えは変えない）
        .route_layer(axum::middleware::from_fn_with_state(
            app.tally.clone(),
            ingest_tally::log_body_too_large,
        ))
        // 上の断りと 500 にも `Sunset` を付けるので、読み出しの記録より外側（ST42 D11）
        .layer(axum::middleware::from_fn_with_state(
            app.clone(),
            satellite_api::sunset_header,
        ))
        .layer(axum::middleware::from_fn_with_state(
            app.clone(),
            web_session::refresh_cookie,
        ))
        .with_state(app)
}

/// 起動時の手入れ（待ち受けの前に `run()` が 1 回呼ぶ）。どれも失敗を飲み込んでログに残し、起動は止めない。
/// 返すのは起動時の手当て（CH08 design D5）で残った件数。試験はここを通して「起動すると消える」を見る（code review R13）。
pub(crate) async fn startup_upkeep(pool: sqlx::PgPool) -> usize {
    // 本文を消したのに範囲の行が無い滞在は、その日全体を範囲とみなして読む（ST23 / design D14）。
    // 起動時に件数だけ出す（記録の識別子・時刻・本文は出さない）
    match deletion::purged_without_span(&pool).await {
        Ok(0) => {}
        Ok(count) => tracing::warn!(
            kind = "purge_span_missing",
            count,
            "本文を消したのに範囲の行が無い滞在がある（その日全体を範囲として読む）"
        ),
        Err(e) => tracing::warn!(
            kind = "purge_span_missing",
            sqlstate = e
                .as_database_error()
                .and_then(|d| d.code())
                .as_deref()
                .unwrap_or(""),
            "範囲の行が無い滞在を数えられない"
        ),
    }

    // 本文ごと消した後に作り直しで隠れたのに本文が残る重なる滞在の本文を消す（CH08 / design D5）。
    // 失敗は関数がログに残して飲み込む（起動は止めない。次の起動でもう一度消す）
    deletion::purge_hidden_overlap_remedy(&pool).await
}

pub async fn run() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();
    run_inner().await
}

/// 起動の拒否で終わる。`service` の口では理由をサーバのログのファイルに書き、`exit` せずに型の付いた誤り
/// （`service::StartupRefused`）を返す。main.rs の Windows の口がそれを `ServiceEnd::Refused` と読み、SCM へ
/// 終了コード 0 で「止まった」を返す（`failureflag 1` の回復に、起こし直しても直らない拒否を繰り返させない。
/// ST55 review R21・R60）。開発の口では今までどおりの終了コードで終わる（ログのファイルには書かない。D17 / review R15）。
fn refuse_startup(service_mode: bool, kind: &'static str, code: i32) -> anyhow::Error {
    if service_mode {
        crate::service::log_startup_refusal(kind);
        return crate::service::StartupRefused::new(kind).into();
    }
    std::process::exit(code);
}

/// 設定の値の誤り（無い・短い・形が違う）。`service` の口では起こし直しても直らない拒否として理由を書いて返し、
/// 開発の口では今までどおりの誤り（端末に文が出て終了コード 1）を返す（review R60）。
fn refuse_setting(service_mode: bool, kind: &'static str, error: anyhow::Error) -> anyhow::Error {
    if service_mode {
        crate::service::log_startup_refusal(kind);
        return crate::service::StartupRefused::new(kind).into();
    }
    error
}

pub(crate) async fn run_inner() -> anyhow::Result<()> {
    std::panic::set_hook(Box::new(|info| {
        // 未捕捉の異常が黙って消えないようにする（製造準備 C）
        tracing::error!(kind = "panic", location = ?info.location(), "未捕捉の異常");
    }));

    // サービス口は verifier 形だけ、開発口は従来の元の値だけを受け付ける（D8）。
    let service_mode = std::env::var_os("ASHIATO_SERVICE_MODE").is_some();
    let url = std::env::var("DATABASE_URL")
        .context("DATABASE_URL が未設定")
        .map_err(|e| refuse_setting(service_mode, "database_url_missing", e))?;
    let token = std::env::var("API_TOKEN")
        .context("API_TOKEN が未設定")
        .map_err(|e| refuse_setting(service_mode, "api_token_missing", e))?;
    if token.len() < 16 {
        return Err(refuse_setting(
            service_mode,
            "api_token_short",
            anyhow::anyhow!("API_TOKEN が短すぎる（16 文字以上にする）"),
        ));
    }
    let web_password = std::env::var("WEB_PASSWORD").ok();
    let verifier = std::env::var("WEB_PASSWORD_VERIFIER").ok();
    let password_check = if service_mode {
        web_session::check_installed_password_configuration(
            web_password.as_deref(),
            verifier.as_deref(),
        )
        .and_then(|()| web_session::check_web_password_verifier(verifier.as_deref(), &token))
    } else if verifier.is_some() {
        Err(web_session::WebPasswordRefusal::VerifierInDevelopment)
    } else {
        web_session::check_web_password(web_password.as_deref(), &token)
    };
    if let Err(refusal) = password_check {
        tracing::error!(
            kind = "web_password",
            reason = refusal.reason(),
            "起動しない"
        );
        // log-ok: reason() は自分で名付けた &'static str（合言葉の値は出さない）。起動前の拒否を端末にも出す
        eprintln!("error: kind=web_password reason={}", refusal.reason());
        return Err(refuse_startup(service_mode, "web_password", 2));
    }
    let web_password = web_password.unwrap_or_default();
    let session_key = std::env::var("WEB_SESSION_KEY").ok();
    let session_check = if service_mode {
        web_session::check_web_session_key_verifier(
            session_key.as_deref(),
            &token,
            verifier.as_deref().unwrap_or_default(),
        )
    } else {
        web_session::check_web_session_key(session_key.as_deref(), &token, &web_password)
    };
    if let Err(refusal) = session_check {
        tracing::error!(
            kind = "web_session_key",
            reason = refusal.reason(),
            "起動しない"
        );
        // log-ok: reason() は自分で名付けた &'static str（鍵の値は出さない）。起動前の拒否を端末にも出す
        eprintln!("error: kind=web_session_key reason={}", refusal.reason());
        return Err(refuse_startup(service_mode, "web_session_key", 2));
    }
    let session_key = session_key.unwrap_or_default();
    // ログインの期限（日。0 = なし。design D18）
    let session_max_age_days = web_session::session_max_age_days(
        std::env::var("WEB_SESSION_MAX_AGE_DAYS").ok().as_deref(),
    )
    .map_err(|e| refuse_setting(service_mode, "web_session_max_age", e))?;
    // 待ち受けと DB の接続先の検査。**DB に繋ぐより前**（design D7 / D14）。
    let server_channel = build_channel();
    let explicit_bind = std::env::var("BIND").ok();
    let addr = net_guard::bind_for(server_channel, explicit_bind.as_deref());
    let addrs = match net_guard::check_bind(addr).await? {
        Ok(addrs) => addrs,
        Err(refusal) if service_mode => {
            tracing::error!(kind = refusal.kind(), "起動しない");
            return Err(refuse_startup(service_mode, refusal.kind(), 2));
        }
        Err(refusal) => net_guard::refuse(refusal.kind()),
    };
    if !net_guard::db_host_is_local(&url) {
        if service_mode {
            tracing::error!(kind = "db_not_loopback", "起動しない");
            return Err(refuse_startup(service_mode, "db_not_loopback", 2));
        }
        net_guard::refuse("db_not_loopback");
    }
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&url)
        .await?;
    // 移行は当てない（`ashiato-server migrate`。design D5）。管理者・所有者の接続では起動しない。
    if let Some(refusal) = check_db_role(&pool).await? {
        tracing::error!(
            kind = "db_role",
            reason = refusal.reason(),
            "この接続の役割では起動しない"
        );
        // log-ok: reason() は自分で名付けた &'static str。起動前の拒否を端末にも出す
        eprintln!("error: kind=db_role reason={}", refusal.reason());
        return Err(refuse_startup(service_mode, "db_role", 2));
    }
    // DB の版がこの組み立てと揃っているか（design D17）。揃っていなければ待ち受けを開かない
    if let Some((kind, report)) =
        migration_ledger::startup_refusal(&pool, MIGRATIONS, server_channel).await?
    {
        // log-ok: 種別と版の名前・組み立ての版番号と commit だけ（私的データではない）
        tracing::error!(kind = kind, "DB の版がこの組み立てと合わない。起動しない");
        // log-ok: 同上。ST58 が読む（design D6）
        eprint!("{report}");
        // 系統の食い違い（ST54）は 4、それ以外の版の不一致は 3
        return Err(if kind == "channel_mismatch" {
            refuse_startup(service_mode, "channel_mismatch", 4)
        } else {
            refuse_startup(service_mode, "db_version", 3)
        });
    }
    // 版の検査を通った後・待ち受けの前に更新の履歴を書く（ST51 / D2・D8）。書けなくても起動は続ける（D9）
    match pool.acquire().await {
        Ok(mut conn) => {
            update_history::record_startup(&mut conn, BUILD_STAMP, MIGRATIONS).await;
        }
        // 接続を取れない。種別と SQLSTATE の出し方は書けなかった他の分岐と同じ口（理由は `acquire`）
        Err(e) => update_history::warn_unwritten("acquire", Some(&e)),
    }

    startup_upkeep(pool.clone()).await;

    let archive_config = archive::config::from_env()
        .map_err(|e| refuse_setting(service_mode, "archive_config", e))?;
    // 読み手と `/archives/status` が同じ実体を見る（D12）。
    let reading = archive::worker::ReadingState::default();
    let scheduled_user = archive_config.user_id;
    let archive_handle = if let Some(user_id) = archive_config.user_id {
        // **握ったまま持つ**（落とすと取り込み器が止まる）。
        Some(archive::worker::spawn_inspecting(
            pool.clone(),
            archive_config,
            user_id,
            reading.clone(),
            "s01-archive-inbox",
        ))
    } else {
        tracing::info!(
            kind = "archive_disabled",
            "書庫の利用者が未設定のため取り込み器を起こさない"
        );
        None
    };
    // 定期取得の枠も取り込み器の隣に握る（落とすと止まる）。利用者は取り込み器と同じ（design D5）。
    // 未設定なら `scheduled_disabled` をログに残して起こさない
    let scheduled_handle = scheduled::start(pool.clone(), scheduled_user);

    // 縦串の試験が起動直後の待ち（既定 30 分）を縮める口。**値は既定のまま**、指定したときだけ変わる
    let warmup = match std::env::var("OUTAGE_WARMUP_SEC") {
        Ok(v) => std::time::Duration::from_secs(v.parse().map_err(|_| {
            refuse_setting(
                service_mode,
                "outage_warmup",
                anyhow::anyhow!("OUTAGE_WARMUP_SEC は 0 以上の整数（秒）で指定する"),
            )
        })?),
        Err(_) => outage::OUTAGE_WARMUP,
    };
    // 原本の置き場（D-02。design D10）。相対の場所なら起動しない。既定の置き場だけを作り、書きかけを消す
    let media = match media::MediaConfig::from_env(|k| std::env::var(k).ok()) {
        Ok(media) => media,
        Err(refusal) => {
            tracing::error!(kind = "media_dir_relative", "起動しない");
            // log-ok: setting は自分で名付けた環境変数の名前（値の場所は出さない）。起動前の拒否を端末にも出す
            eprintln!("error: kind=media_dir_relative setting={}", refusal.setting);
            return Err(refuse_startup(service_mode, "media_dir_relative", 2));
        }
    };
    if let Err(e) = media.prepare() {
        // 起動は続ける（ほかの経路は使える）。原本の受け口は書けない失敗を返す
        tracing::error!(
            kind = "media_dir_prepare",
            reason = media::storage_kind(&e),
            "原本の置き場を用意できない"
        );
    }
    let media_dir = media.dir().map(std::path::Path::to_path_buf);
    let state = if service_mode {
        App::with_login(
            pool,
            token,
            web_session::WebLogin::new_with_verifier(
                &session_key,
                verifier.as_deref().unwrap_or_default(),
                session_max_age_days,
            ),
            server_channel,
        )
    } else {
        App::new(
            pool,
            token,
            &web_password,
            &session_key,
            session_max_age_days,
            server_channel,
        )
    }
    .with_reading(reading)
    .with_warmup(warmup)
    .with_media(media);
    // 夜の書き直し（毎日 03:30。ST23 / design D11）。書き出しが走っている間は始めない。
    // バックアップ（ST30）とは同じ錠を握り、重ならない（ST30 / design D8）
    let maintenance = purge_compaction::MaintenanceLock::default();
    // 書き出しの台帳だけを握る（App の全体を仕事の寿命まで持たない。/code-review R28）
    let exports = state.exports.clone();
    let purge_exports = exports.clone();
    drop(purge_compaction::spawn(
        state.pool.clone(),
        maintenance.clone(),
        move || purge_exports.running_view().is_some(),
        std::sync::Arc::new(chrono::Utc::now),
    ));
    // 毎日と毎週のバックアップ（正式版は 2:00。ST30 / design D15・D24（仮））。`ASHIATO_BACKUP=off` なら起こさない
    let settings = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .collect();
    // 前の版が残した試しの結果を、いまの保管庫に結び付ける。送りが始まると、どの保管庫の物かを引けなくなる（#610）
    if let Ok(config) = backup::run::BackupConfig::from_values(server_channel, &settings) {
        offsite::trial::adopt(&config.offsite.state_dir);
    }
    let backup_started = backup::start(
        state.pool.clone(),
        server_channel,
        &settings,
        maintenance.clone(),
        std::sync::Arc::new(chrono::Utc::now),
    );
    // 状態の口は切っていても読める。設定を読めないことは `backup::start` がログに残す
    let backup_config = backup::run::BackupConfig::from_values(server_channel, &settings);
    // 原本とバックアップの置き場のドライブの空きを、起動時と 1 日 1 回測って残す（CH30 D7（仮））
    let watch =
        storage_watch::from_settings(server_channel, &settings, media_dir.clone(), &backup_config);
    let backup_config = backup_config.ok();
    // 受け取った原本が残っているかを毎週確かめる（#611）。拠点内のバックアップを切っていても走る
    let originals_state_file = originals_check::state_file(server_channel, &settings);
    let originals_check = originals_check::OriginalsCheck::load(originals_state_file.as_deref());
    drop(originals_check::spawn(originals_check::Checker {
        pool: state.pool.clone(),
        media_dir,
        state: originals_check.clone(),
        state_file: originals_state_file,
        schedule: originals_check::schedule_of(backup_config.clone()),
        maintenance: maintenance.clone(),
        clock: std::sync::Arc::new(chrono::Utc::now),
        booted_at: chrono::Utc::now(),
    }));
    if let Some(watch) = &watch {
        drop(storage_watch::spawn(
            watch.clone(),
            std::sync::Arc::new(chrono::Utc::now),
        ));
    }
    let backup_sender = backup_started.sender_slot();
    let mut state = state
        .with_backup_state(backup_started.into_state())
        .with_backup(backup_config)
        .with_backup_sender(backup_sender)
        .with_storage_watch(watch)
        .with_originals_check(originals_check);
    state.maintenance = maintenance;
    if let Some(config) = &state.backup {
        offsite::trial::spawn_recovery(&state.restore_trial, config, chrono::Utc::now());
    }
    // 1 時間ごとの受け付けた件数の行（要求が無い時間も書く。CH35 D10（仮））。`run` が終わると止まる
    let _tally_job = ingest_tally::spawn_hourly(state.tally.clone());
    let mut app = router(state);

    // 未捕捉の異常がログに出ることを確かめるための経路。
    // **既定では生えない** —— 環境変数で明示的に開けたときだけ。
    if std::env::var("ASHIATO_SELFTEST_PANIC").as_deref() == Ok("1") {
        app = app.route("/selftest/panic", get(selftest_panic));
    }

    #[cfg(ashiato_test_build)]
    if test_hook_applies("ASHIATO_SERVER_TEST_NO_LISTEN") {
        std::process::exit(1);
    }
    // 検査を通したアドレスそのものに待ち受ける（名前を解決し直さない。final review R7）
    let listener = tokio::net::TcpListener::bind(addrs.as_slice()).await?;
    tracing::info!(addr = %addr, "起動");
    #[cfg(ashiato_test_build)]
    if test_hook_applies("ASHIATO_SERVER_TEST_EXIT_AFTER_LISTEN") {
        tokio::spawn(async {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            std::process::exit(1);
        });
    }
    if service_mode {
        axum::serve(listener, app)
            .with_graceful_shutdown(crate::service::wait_for_stop())
            .await?;
    } else {
        axum::serve(listener, app).await?;
    }
    // graceful shutdown が完了した後に、DB を使う背景処理と書き出しを止める。
    // 書き出しの abort は `.partial-*.zip` を残し得るため、最後に置き場を掃除する。
    // 打ち切った仕事が止まるのを待ってから消す（書いている途中のファイルは Windows では消せない。review R81）
    if service_mode {
        exports.stop();
        let stopped = tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while exports.running_view().is_some() {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        })
        .await;
        if stopped.is_err() {
            tracing::warn!(kind = "export_stop_timeout", "書き出しが 5 秒で止まらない");
        }
        if let Some(dir) = std::env::var_os("ASHIATO_EXPORT_DIR") {
            if let Err(error) = crate::service::cleanup_partial_files(std::path::Path::new(&dir)) {
                tracing::warn!(kind = "export_partial_cleanup", %error, "書きかけの書き出しを消せない");
            }
        }
    }
    drop(scheduled_handle);
    drop(archive_handle);
    Ok(())
}

/// この API の契約。**コードから生成する**（製造準備 A-1: 手書きしない）。
#[derive(Debug, utoipa::OpenApi)]
#[openapi(
    paths(
        contract_version::contract_get,
        ingest,
        heartbeat_post,
        drops::drops_post,
        media::put_original,
        media::head_original,
        media_missing::missing_post,
        media_summary::summary_get,
        storage_watch::storage_get,
        originals_check::check_get,
        events,
        coverage_get,
        achievement_get,
        archives_status_get,
        outages_get,
        pause::pauses_get,
        pause::pauses_post,
        server_alerts_get,
        sources_get,
        stays_get,
        day_get,
        day_records_get,
        feelings_get,
        feelings_reminder_get,
        feelings_reminder_post,
        stays_detail_get,
        stays_erase,
        stays_restore,
        withhold::withhold_post,
        withhold::release_post,
        stays_purge,
        stays_purge_preview_get,
        stays_rebuild,
        stays_criteria_get,
        export_summary_get,
        export_post,
        export_get,
        attributes_get,
        attributes_kind_post,
        attributes_kind_name_post,
        web_session::session_post,
        web_session::session_delete,
        web_session::session_get,
        web_session::collector_setup_post,
        web_session::collector_token_post,
        web_session::web_password_post,
        kinds::kinds_get,
        kinds::source_kind_put,
        satellite_admin::satellites_get,
        satellite_admin::satellites_post,
        satellite_admin::satellites_delete,
        satellite_admin::credentials_post,
        satellite_admin::credentials_delete,
        approvals::approvals_post,
        approvals::approvals_delete,
        approvals::dismiss_post,
        places_post,
        places_get,
        question_set::get,
        place_candidates_get,
        update_status::get,
        backup::status::get,
        backup::settings::get,
        backup::settings::get_drives,
        backup::settings::put_local,
        backup::settings::put_offsite,
        backup::settings::delete_leftover_repo,
        backup::now::take_now,
        backup::now::send_now,
        offsite::trial::start,
        offsite::trial::cancel
    ),
    components(schemas(
        question_set::QuestionSet,
        question_set::Question,
        question_set::QuestionKind,
        question_set::Approval,
        IngestResult,
        IngestError,
        pause::PauseOpRequest,
        pause::PauseOpResult,
        pause::PauseError,
        pause::PauseKind,
        pause::PauseState,
        pause::PausedSpan,
        pause::KindPauses,
        pause::OpenPause,
        pause::PausesResponse,
        EventRow,
        ingest::IngestRequest,
        HeartbeatResult,
        HeartbeatError,
        heartbeat::HeartbeatRequest,
        drops::DropReportRequest,
        drops::DropHour,
        drops::DropResult,
        drops::DropError,
        media_missing::MediaMissingRequest,
        media_missing::MediaMissingResult,
        media_missing::MediaMissingError,
        media_summary::MediaSummary,
        media_summary::MediaSourceSummary,
        media_summary::CountBytes,
        media_summary::MissingByReason,
        media_summary::StorageErrorView,
        storage_watch::MediaStorage,
        storage_watch::DriveView,
        storage_watch::LineView,
        storage_watch::RefusingView,
        storage_watch::TooLargeVideos,
        storage_watch::TooLargeVideo,
        storage_watch::Level,
        originals_check::OriginalsCheckView,
        originals_check::MismatchView,
        originals_check::Problem,
        coverage::SourceCoverage,
        coverage::DayCell,
        coverage::Interval,
        coverage::DroppedRange,
        coverage::StoppedRange,
        coverage::GapSpan,
        coverage::DayState,
        coverage::Band,
        coverage::Subject,
        coverage::Achievement,
        OutagesResponse,
        ServerAlertsResponse,
        ServerAlertItem,
        ServerAlertsStatus,
        sources::SourcesResponse,
        sources::SourceRow,
        sources::DeviceNotice,
        OutagesStatus,
        OutageItem,
        OutageReason,
        ArchivesStatus,
        ArchiveSourceStatus,
        LatestArchiveStatus,
        coverage::SourceAchievement,
        RebuildRequest,
        RebuildResponse,
        EraseRequest,
        EraseResponse,
        withhold::WithholdRequest,
        withhold::WithholdResponse,
        withhold::ReleaseRequest,
        withhold::ReleaseResponse,
        withhold::WithheldByStay,
        ErasedCounts,
        RestoreRequest,
        RestoreResponse,
        RestoredCounts,
        deletion::PurgeCounts,
        purge_pause::PurgePause,
        PurgePreview,
        PurgeRemain,
        PurgeRange,
        PurgeRequest,
        PurgeOutcome,
        PurgeRefused,
        ExportRequest,
        ExportStarted,
        ExportRefused,
        export::Status,
        export::RunningView,
        export::LastView,
        export::FailureView,
        export::InterruptedView,
        export::Summary,
        export::SummarySource,
        export::Estimate,
        stay_store::CriteriaVersion,
        stay_store::DayView,
        stay_store::DayEntry,
        stay_store::NestedEntry,
        stay_store::EntryKind,
        stay_store::CriteriaTag,
        day_records::DayRecord,
        feelings::FeelingsResponse,
        feelings::DayFeelings,
        feelings::DayStatus,
        feelings::Bucket,
        feelings::StayBucket,
        feelings::Latest,
        feelings::FeelingOut,
        feelings::ScaleOut,
        feelings::Phase,
        feelings::ReminderDecision,
        feelings::ReminderSet,
        ReminderSetRequest,
        day::DayResponse,
        day::DayRow,
        day::Gap,
        day::GapKind,
        day::RowKind,
        day::Summary,
        day::AppSummary,
        day::AppSeconds,
        day::BrowserSummary,
        day::DomainCount,
        day::ArchiveCount,
        attributes::AttributesView,
        attributes::KindView,
        attributes::ClaimOut,
        attributes::ValidFrom,
        attributes::Precision,
        attributes_store::KindRequest,
        attributes_store::KindCreated,
        attributes_store::KindError,
        attributes_store::KindErrorBody,
        contract_version::ContractAnswer,
        web_session::LoginRequest,
        web_session::SessionState,
        web_session::CollectorSetupResponse,
        web_session::CollectorSetupError,
        web_session::WebPasswordChangeRequest,
        web_session::WebPasswordChangeError,
        kinds::KindsOut,
        kinds::KindOut,
        kinds::KindSource,
        kinds::KindField,
        kinds::ReassignRequest,
        kinds::ReassignError,
        kinds::ReassignErrorBody,
        satellite_admin::SatelliteOut,
        satellite_admin::SatellitesOut,
        approvals::KindStatus,
        approvals::ApprovalRequest,
        approvals::ApprovalError,
        approvals::ApprovalErrorBody,
        satellite_admin::CredentialOut,
        satellite_admin::IssueRequest,
        satellite_admin::IssuedCredential,
        satellite_admin::RegisterRequest,
        satellite_admin::SatelliteError,
        satellite_admin::SatelliteErrorBody,
        places::PlaceCreateRequest,
        places::PlaceCreated,
        places::PlaceError,
        places::PlaceErrorBody,
        places::PlaceUnavailable,
        places::PlaceUnavailableBody,
        places::PlacesView,
        places::CandidatesView,
        places::Candidate,
        places::CandidateStays,
        places::PlaceOut,
        places::PlaceStays,
        update_status::UpdateStatus,
        backup::status::BackupStatus,
        backup::status::LocalBackupStatus,
        backup::status::BackupSuccess,
        backup::status::BackupPlace,
        backup::status::BackupSets,
        backup::status::BackupChosenUnavailable,
        backup::status::OffsiteStatus,
        offsite::trial::RestoreTrialStatus,
        offsite::trial::RestoreTrialRequest,
        backup::settings::BackupSettings,
        backup::settings::LocalSettings,
        backup::settings::OffsiteSettings,
        backup::settings::LocalSettingsRequest,
        backup::settings::OffsiteSettingsRequest,
        offsite::status::OffsiteFailureKind,
        offsite::status::OffsiteFailure,
        offsite::status::OffsiteSent,
        offsite::status::OffsiteSending,
        offsite::status::OffsitePruneSkipped,
        backup::plan::SetKind,
        backup::plan::RetentionSkip,
        backup::run::FailureReason,
        backup::run::LastFailure,
        backup::run::RetentionSkipped,
        places::NameRecordOut,
        places::PreviousNameOut,
        places::CoordOut,
        places::CoordChange,
        places::PreviousCoordOut,
        places::PreviousCoordState,
    )),
    info(
        title = "ashiato S-01",
        description = "本体の収集アプリと画面のための内部の口（衛星向けの契約は別に出す。要件 FR-103）。書き込みは 1 本の取り込み口に集約し、読み出しも自前の口で返す。"
    )
)]
pub struct ApiDoc;

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// 合言葉の突き合わせが**正しい**ことを固定する（spec / review R7）。
    ///
    /// **定数時間であることはここでは確かめられない** —— 時間を測らない限り
    /// `==` と区別が付かない。その性質は `subtle::ConstantTimeEq` が構造で持っている
    /// （`token_matches` の実装を見よ）。ここが見るのは可否の正しさだけ。
    #[test]
    fn token_comparison_is_correct() {
        let token = "smoke-token-0123456789abcdef";
        assert!(token_matches(token, token));

        // 同じ長さで、違う位置が 1 バイトだけ
        let head = format!("X{}", &token[1..]);
        let tail = format!("{}X", &token[..token.len() - 1]);
        let all = "X".repeat(token.len());
        for wrong in [head.as_str(), tail.as_str(), all.as_str()] {
            assert_eq!(wrong.len(), token.len());
            assert!(!token_matches(wrong, token), "{wrong} が通っている");
        }

        // 長さ違いは通らない（前方一致で通す実装への回帰を止める）
        assert!(!token_matches(&token[..token.len() - 1], token));
        assert!(!token_matches(&format!("{token}X"), token));
        assert!(!token_matches("", token));
    }

    /// 空の合言葉を設定した運用でも、空のヘッダが通ってはいけない…
    /// わけではない（`run()` が 16 文字未満を拒む）。ここは**長さ 0 同士が一致する**ことだけ確かめ、
    /// 短い合言葉を止めるのは起動時の検査だと明示する。
    #[test]
    fn empty_token_is_rejected_at_startup_not_here() {
        assert!(token_matches("", ""));
    }
}
