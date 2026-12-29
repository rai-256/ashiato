// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! C-02 Windows 収集（ST07）。**PC の上で起きていることを集める。**
//!
//! 送信の形・冪等キー・エンベロープ・生存信号の受け口は ST01 / ST02 / ST03 が
//! 決めており、**ここは新しい契約を作らない**（`docs/collector-contract.md` と
//! `crates/server/src/ingest.rs` が単一の情報源）。
//!
//! # 何をどこに置いたか
//!
//! **OS を触る部分（`platform`）と、記録を組み立てる部分（`engine`）を分ける。**
//! 前者は Windows の実機でしか動かないが、後者は「変化を 1 件にする」規則そのもので、
//! 題名の間引き（design D8）・離席の出入り（FR-81）・除外（FR-83）・
//! PC が止まっていた期間（FR-82）はすべて後者にある。分けないと、
//! **実機を出すまで 1 行も確かめられない**。
//!
//! # 取っていないものは後から作れない
//!
//! この Story の判断はほとんどが不可逆（`deep.md` の A が 7 問）。
//! 迷ったら**取る側・残す側**に倒す。
pub mod autostart;
pub mod browsers;
pub mod channel_notice;
pub mod clock;
pub mod clock_record;
pub mod clock_worker;
pub mod config;
pub mod contract;
pub mod contract_gate;
pub mod contract_notice;
pub mod destination_gate;
pub mod engine;
pub mod exclusion;
pub mod fsutil;
pub mod heartbeat;
/// ブラウザ履歴の発見・読取り・契約・帳面・取得（ST08）。
pub mod history;
pub mod label_guard;
pub mod label_keys;
pub mod launch;
pub mod launcher;
pub mod marker;
pub mod outage_notice;
pub mod outbox;
pub mod pause;
#[cfg(windows)]
pub mod platform;
pub mod runtime;
pub mod schedule;
pub mod secret;
pub mod sender;
pub mod server_alert_notice;
pub mod setup;
pub mod setup_string;
pub mod start_notice;
pub mod stop;
pub mod telemetry;
pub mod time_sync;
pub mod tls;
#[cfg(windows)]
pub mod toast;
pub mod toast_names;
pub mod too_large_notice;
pub mod unsent_notice;
pub mod update_apply;
pub mod update_check;
pub mod watch;
pub mod watch_task;
pub mod winrules;
pub mod withheld;

/// 登録簿（`core.source`）にある論理ソース名。**ここにしか書かない。**
pub const LOGICAL_SOURCE: &str = "c02-window";
/// 未設定通知を押したときに新しい setup 窓へ渡す起動引数。
pub const SETUP_ARGUMENT: &str = "setup";
/// 1 時間ごとの見張りのタスクが渡す起動引数（`watch_task` が組む命令と、`main` の振り分けが同じ値を使う）。
pub const WATCH_ARGUMENT: &str = "watch";
/// 設定のない起動時に、コンソールで貼り付けを促す文。
pub const SETUP_PROMPT: &str = "画面の設定の『収集アプリの設定』で出した文字列を貼ってください";

/// 生存信号の間隔。**登録簿の `c02-window.expected_gap_sec` と同じ値**
/// （`migrations/202609111111_coverage_rebuild.sql` の 21600 秒 = 6 時間）。
///
/// ずらすと、受け手が「想定間隔を超えて何も来ない」と判定する窓とずれ、
/// 正常な運用が⑥「途絶」に見える（FR-80）。**深掘り Q8 で本人が
/// 「6 時間のまま」を明示的に選んでいる**ので、ここを黙って変えない。
pub const EXPECTED_GAP_SEC: i64 = 21_600;
