// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 断ったとき・起動できなかったときの知らせ（CH37 design D3（仮））。
//!
//! 通知するのは手での起動だけ。自動起動の台本・更新の窓からの起動は、ログに 1 行だけ残す
//! （ログの行は呼び出し側が断った理由の種別で書く）。通知を出せないときは、起動した窓に
//! 同じ文を 1 行出し、ログに `start_notice_unavailable` を残す。
//! 文は固定の文言と私的な内容を含まない種別だけ。
use std::io::Write;

use crate::launch::LaunchKind;

/// 起動の種類（引数から読む）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartKind {
    /// 引数なし（ダブルクリック・コマンド）。
    Manual,
    /// `--autostart`（自動起動の台本）。
    Autostart,
    /// `--update`（更新の窓が起こす新しい版）。
    Update,
    /// `--scheduled`（定期起動のタスク）。
    Scheduled,
}

impl StartKind {
    pub fn from_args(args: &[String]) -> Self {
        if args.iter().any(|a| a == "--update") {
            Self::Update
        } else if args.iter().any(|a| a == "--scheduled") {
            Self::Scheduled
        } else if args.iter().any(|a| a == "--autostart") {
            Self::Autostart
        } else {
            Self::Manual
        }
    }

    /// 起動の判定に渡す種類。
    pub fn launch_kind(self) -> LaunchKind {
        match self {
            Self::Manual | Self::Autostart => LaunchKind::Interactive,
            Self::Update => LaunchKind::Update,
            Self::Scheduled => LaunchKind::Scheduled,
        }
    }

    /// 断る・起動できないときに通知を出すか。
    pub fn notifies(self) -> bool {
        self == Self::Manual
    }
}

/// 収集を始めずに終わる理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartOutcome {
    AlreadyRunning,
    MaybePreviousVersion,
    Unresponsive,
    /// 起動できずに終わる。種別は私的な内容を含まない名前（`exclusions_invalid` など）。
    Failed(&'static str),
}

impl StartOutcome {
    pub fn message(&self) -> String {
        match self {
            Self::AlreadyRunning => "収集アプリはもう動いています".to_owned(),
            Self::MaybePreviousVersion => {
                "前の版の収集アプリが動いているかもしれません。3 分ほど待ってから起動してください"
                    .to_owned()
            }
            Self::Unresponsive => {
                "収集アプリが応答していません。PC を再起動してから起動してください".to_owned()
            }
            Self::Failed(kind) => format!("収集アプリを起動できませんでした（{kind}）"),
        }
    }
}

/// 札 `collector-start` の通知の口。
pub trait StartToaster {
    fn show_start(&self, message: &str) -> anyhow::Result<()>;
}

/// 知らせる。`toaster` が `None` は差出人を登録できなかったとき。
/// 手での起動でなければ何もしない（ログは呼び出し側）。通知を出せなかったら `true`（結果のファイルに書く）。
pub fn report(
    kind: StartKind,
    outcome: &StartOutcome,
    toaster: Option<&dyn StartToaster>,
    window: Option<&mut dyn Write>,
    log: &mut dyn FnMut(&str),
) -> bool {
    if !kind.notifies() {
        return false;
    }
    let message = outcome.message();
    if toaster.is_some_and(|t| t.show_start(&message).is_ok()) {
        return false;
    }
    if let Some(window) = window {
        let _ = writeln!(window, "{message}");
    }
    log(&crate::telemetry::line(
        "start_notice_unavailable",
        None,
        None,
        None,
    ));
    true
}

/// 試験の組み立てだけ、通知の代わりにファイルへ 1 行書く（`fail` は出せなかったとみなす）。
#[cfg(ashiato_test_build)]
#[derive(Debug)]
pub struct TestLogToaster(pub std::path::PathBuf);

#[cfg(ashiato_test_build)]
impl TestLogToaster {
    pub fn from_env() -> Option<Self> {
        std::env::var_os("ASHIATO_COLLECTOR_TEST_TOAST_LOG").map(|p| Self(p.into()))
    }
}

#[cfg(ashiato_test_build)]
impl StartToaster for TestLogToaster {
    fn show_start(&self, message: &str) -> anyhow::Result<()> {
        if self.0.as_os_str() == "fail" {
            anyhow::bail!("toast show failed");
        }
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.0)?;
        writeln!(file, "{message}")?;
        Ok(())
    }
}
