// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 定期起動のタスク（CH37 design D10（仮）・D11（仮）・D13（仮））。
//!
//! 収集のプロセスは収集を始めるたびに `schtasks /Create /F` で 10 分ごとのタスクを登録し直す。
//! 起こされた `--scheduled` の起動は、置き場にファイルを書く前に [`gate`] で「何もしない」3 つの場合を見る。
use std::path::{Path, PathBuf};

use ashiato_build_stamp::Channel;

/// 登録するタスクの名前（自動起動の項目と同じ分け方）。
pub const fn task_name(channel: Channel) -> &'static str {
    match channel {
        Channel::Official => "ashiato-collector",
        Channel::Dev => "ashiato-collector-dev",
    }
}

/// 起こす間隔（分。D13）。
pub const INTERVAL_MINUTES: &str = "10";

/// `schtasks.exe` の固定のパス（`%SystemRoot%\System32`）。
pub fn schtasks_program() -> PathBuf {
    program(std::env::var_os("SystemRoot"))
}

fn program(system_root: Option<std::ffi::OsString>) -> PathBuf {
    let root = system_root
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join("schtasks.exe")
}

/// `schtasks` へ渡す引数（純粋。`/RU` は付けない）。
pub fn create_args(name: &str, exe: &Path) -> Vec<String> {
    vec![
        "/Create".into(),
        "/F".into(),
        "/SC".into(),
        "MINUTE".into(),
        "/MO".into(),
        INTERVAL_MINUTES.into(),
        "/TN".into(),
        name.into(),
        "/TR".into(),
        // コンソールの実行ファイルをタスクが直に起こすと窓が一瞬出る（P12。Windows の実行時試験で確かめた）ので、
        // 窓を作らない `conhost.exe --headless` を介して起こす（D12）
        format!("conhost.exe --headless \"{}\" --scheduled", exe.display()),
    ]
}

/// 登録するタスクの名前。登録しないなら `None`。
/// 試験の組み立ては、名前の差し込みがあるときだけその名前で登録する（本物のタスクを触らない）。
pub fn task_to_register(
    channel: Channel,
    config_from_env: bool,
    test_build: bool,
    test_name: Option<&str>,
) -> Option<String> {
    if test_build {
        return test_name
            .filter(|n| !n.trim().is_empty())
            .map(str::to_owned);
    }
    if config_from_env {
        return None;
    }
    Some(task_name(channel).to_owned())
}

/// 定期起動が何もしない場合（D11）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idle {
    /// 決まった置き場に `last-seen.txt` が無い（何も書かず、ログも作らない）。
    NeverCollected,
    /// `stopped-by-user.txt` がある（ログ 1 行）。
    StoppedByUser,
    /// ロックが取れない（もう動いている。ログ 1 行）。
    AlreadyRunning,
}

/// 定期起動の「何もしない」判定。置き場が無ければ作らない。`None` なら収集へ進む。
pub fn gate(state_dir: &Path) -> std::io::Result<Option<Idle>> {
    if !state_dir.join("last-seen.txt").exists() {
        return Ok(Some(Idle::NeverCollected));
    }
    if state_dir.join(crate::stop::STOPPED_BY_USER).exists() {
        return Ok(Some(Idle::StoppedByUser));
    }
    // 取れたら手放す（収集のプロセスが改めて取る）
    match crate::launch::try_acquire_lock(state_dir)? {
        Some(_) => Ok(None),
        None => Ok(Some(Idle::AlreadyRunning)),
    }
}

/// タスクを登録する。失敗は呼び手がログ `schedule_register_failed` に残す。
#[cfg(windows)]
pub fn register(name: &str, exe: &Path) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt as _;
    use std::process::Stdio;
    let status = std::process::Command::new(schtasks_program())
        .args(create_args(name, exe))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // CREATE_NO_WINDOW
        .creation_flags(0x0800_0000)
        .status()?;
    anyhow::ensure!(status.success(), "schtasks が失敗した");
    Ok(())
}
