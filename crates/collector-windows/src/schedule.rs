// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 定期起動のタスク（CH37 design D10（仮）・D11（仮）・D13（仮））。
//!
//! 収集のプロセスは収集を始めるたびに `schtasks /Create /F /XML` で 10 分ごとのタスクを登録し直す。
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

/// `schtasks` へ渡す引数（純粋。`/RU` は付けない）。タスクの中身は [`task_xml`] を書いたファイルで渡す。
pub fn create_args(name: &str, xml_path: &Path) -> Vec<String> {
    vec![
        "/Create".into(),
        "/F".into(),
        "/TN".into(),
        name.into(),
        "/XML".into(),
        xml_path.display().to_string(),
    ]
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// 登録するタスクの中身（純粋）。`schtasks /Create /SC MINUTE /MO 10` が作るタスクと同じ形に、
/// 電池で動いている間も起こし、電池に切り替わっても止めない設定を足す（既定のままだと、ノート PC を電池で使う間は
/// 落ちた後に起こし直されない。review/code.md R20）。
/// 利用者は書かない（登録した利用者・ログオンしている間だけ・管理者の権限なし。P8）。
///
/// コンソールの実行ファイルをタスクが直に起こすと窓が一瞬出る（P12。Windows の実行時試験で確かめた）ので、
/// 窓を作らない `conhost.exe --headless` を介して起こす（D12）。
///
/// `ExecutionTimeLimit` は `schtasks /Create /SC MINUTE` の既定と同じ `PT72H` をわざと書く。タスクが起こすのは
/// `--scheduled` の起動だけで、それは収集のプロセスを別に起こしてすぐ終わる（D8）ので、上限に当たる前にタスクの
/// 実行は終わり、収集のプロセスは上限で終わらされない（P14。Windows の実行時試験で確かめた）。定期起動のプロセスが
/// 自分で収集する形（D10（仮）の反転条件。Task 8.3）に替えるときは、ここを `PT0S` にする（review/code.md R29）。
pub fn task_xml(exe: &Path, start: chrono::NaiveDateTime) -> String {
    let arguments = escape_xml(&format!("--headless \"{}\" --scheduled", exe.display()));
    let start = start.format("%Y-%m-%dT%H:%M:%S");
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers>
    <TimeTrigger>
      <Repetition>
        <Interval>PT{INTERVAL_MINUTES}M</Interval>
        <StopAtDurationEnd>false</StopAtDurationEnd>
      </Repetition>
      <StartBoundary>{start}</StartBoundary>
      <Enabled>true</Enabled>
    </TimeTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings>
      <StopOnIdleEnd>true</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT72H</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>conhost.exe</Command>
      <Arguments>{arguments}</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

/// `schtasks /XML` が読む形（UTF-16 LE・BOM 付き）。
pub fn task_xml_bytes(xml: &str) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xFE];
    for unit in xml.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes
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
    // ロックのファイルを作らずに見る（置き場に何も書かない。review/code.md R26）
    if crate::launch::lock_is_held(state_dir)? {
        return Ok(Some(Idle::AlreadyRunning));
    }
    Ok(None)
}

/// 定期起動の入口の判定（`main` が設定を読む・ログを作る前に呼ぶ）。何もしないなら置き場と理由を返す。
/// 自動起動の台本・置き場・ロックを読めないときは何もしない側に倒さず `None`（通常の起動へ進める。
/// 台本を読めないときは、通常の起動の設定の読み（`Config::from_launch`）も同じ読みで落ち、ログを作る前に終わる。
/// 理由は stderr にしか出ず、窓を持たない定期起動では見えない —— どの起動でも収集できない場面で、
/// 何もしない側に倒しても変わらない。review/code.md R46）。台本を読めないまま既定の置き場を見ると、既定でない置き場の利用者では
/// 「一度も収集していない」と読んで黙って起こさなくなる（review/code.md R37）。
pub fn scheduled_idle(
    args: &[String],
    get: impl Fn(&str) -> Option<String>,
    startup_script: anyhow::Result<Option<String>>,
    channel: ashiato_build_stamp::Channel,
) -> Option<(std::path::PathBuf, Idle)> {
    let script = startup_script.ok()?;
    let dir = crate::config::read_state_dir(args, get, script.as_deref(), channel).ok()?;
    let idle = gate(&dir).ok()??;
    Some((dir, idle))
}

/// タスクを登録する。失敗は呼び手がログ `schedule_register_failed` に残す。
/// 中身は一時フォルダに書いたファイルで渡し、登録の後に消す。
#[cfg(windows)]
pub fn register(name: &str, exe: &Path) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt as _;
    use std::process::Stdio;
    let xml = task_xml(exe, chrono::Local::now().naive_local());
    // tmp-ok: 試験でなく製品の登録。schtasks に渡すファイルを 1 つ書き、登録の直後に消す
    let file = std::env::temp_dir().join(format!(
        "ashiato-task-{}.xml",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::write(&file, task_xml_bytes(&xml))?;
    let status = std::process::Command::new(schtasks_program())
        .args(create_args(name, &file))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // CREATE_NO_WINDOW
        .creation_flags(0x0800_0000)
        .status();
    let _ = std::fs::remove_file(&file);
    anyhow::ensure!(status?.success(), "schtasks が失敗した");
    Ok(())
}
