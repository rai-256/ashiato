// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! ログオン時の自動起動（design D7・**仮**）。
//!
//! NFR-12 は「収集に要する手作業は **Google 系のみ** 2 か月に 1 回まで。
//! **他のすべてのソースは手作業を要さない**」。自動起動しなければ再起動のたびに
//! 手で起動することになり、**起動を忘れた期間の記録は後から作れない。**
//!
//! # なぜ「スタートアップ」フォルダか
//!
//! レジストリでも走らせられるが、そちらは**別の crate（`winreg`）か unsafe** を要する。
//! スタートアップフォルダへ 1 つ置くのは**ただのファイル書き込み**で、
//! 利用者が中身を読んで消せる（何が仕込まれたかが見える側）。
#[cfg(windows)]
use anyhow::Context as _;

/// 置くファイルの名前。
pub const fn entry_name(channel: ashiato_build_stamp::Channel) -> &'static str {
    match channel {
        ashiato_build_stamp::Channel::Dev => "ashiato-collector-dev.cmd",
        ashiato_build_stamp::Channel::Official => "ashiato-collector.cmd",
    }
}

/// スタートアップに置く中身。
///
/// **窓を出さずに起動する**（`start "" /min`）—— 常駐するものが毎回窓を開くと、
/// 利用者が閉じてしまい、閉じた期間の記録が後から作れない。
///
/// 接続先・資格情報・利用者は置き場のファイルから読む。台本には秘密を書かない。
pub fn startup_script(exe: &std::path::Path, vars: &[(&str, String)]) -> String {
    let mut s = String::from(
        "@echo off\r\nrem ashiato C-02（ST07 / design D7）。消せば自動起動は止まる。\r\n",
    );
    for (k, v) in vars {
        if matches!(*k, "ASHIATO_STATE_DIR" | "ASHIATO_DEVICE_ID") {
            s.push_str(&format!("set \"{k}={v}\"\r\n"));
        }
    }
    s.push_str(&format!(
        "start \"\" /min \"{}\" {AUTOSTART_ARG}\r\n",
        exe.display()
    ));
    s
}

/// 自動起動の台本が起動の行に付ける引数（design D3）。手での起動と分けて、断られても通知しない。
pub const AUTOSTART_ARG: &str = "--autostart";

/// 前の版が書いた台本（起動の行に `--autostart` が無い）か。
/// 起動の行（`start ` で始まる行）があって、どれも `--autostart` を持たないときだけ真。
pub fn lacks_autostart_arg(script: &str) -> bool {
    let mut starts = script
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("start "))
        .peekable();
    starts.peek().is_some() && starts.all(|l| !l.split_whitespace().any(|w| w == AUTOSTART_ARG))
}

/// 前の版が書いた台本を `--autostart` を持つ形に書き直した中身。直す必要が無ければ `None`。
/// 置き場と端末識別子の行は残す。
pub fn rewrite_for_autostart_arg(old: &str, exe: &std::path::Path) -> Option<String> {
    lacks_autostart_arg(old).then(|| rewrite_for_setup(old, exe))
}

/// 収集を始めたときに利用者の台本を書き直してよいか。開発と試験の印（`--config-from-env`）を付けた起動と
/// 試験の組み立ては書き直さない —— 走っている実行ファイルを指すよう書き換え、次のログオンで開発・試験の
/// 実行ファイルが起きる（定期起動のタスクの登録 `schedule::task_to_register` と同じ分け方。review/code.md R11）。
pub fn refreshes_autostart_script(config_from_env: bool, test_build: bool) -> bool {
    !config_from_env && !test_build
}

/// 収集を始めたとき、自分の系統の台本が前の形なら書き直す。台本が無い・もう新しい形なら何もしない。
pub fn refresh_existing_for_autostart_arg(
    exe: &std::path::Path,
    channel: ashiato_build_stamp::Channel,
) -> anyhow::Result<bool> {
    let Ok(appdata) = std::env::var("APPDATA") else {
        return Ok(false);
    };
    let path = std::path::PathBuf::from(appdata)
        .join(r"Microsoft\Windows\Start Menu\Programs\Startup")
        .join(entry_name(channel));
    refresh_script_at(&path, exe)
}

/// `path` の台本が前の形なら `--autostart` を持つ形に置き換える（途中で落ちても半分にならない）。
/// 書き直したときだけ `true`。
pub fn refresh_script_at(path: &std::path::Path, exe: &std::path::Path) -> anyhow::Result<bool> {
    let old = match std::fs::read_to_string(path) {
        Ok(old) => old,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    let Some(new) = rewrite_for_autostart_arg(&old, exe) else {
        return Ok(false);
    };
    crate::fsutil::atomic_write(path, new.as_bytes())?;
    Ok(true)
}

/// 新しい設定の自動起動台本。秘密と接続先はファイルへ移し、互換のため
/// 置き場と端末識別子だけは前の台本から引き継ぐ。
pub fn rewrite_for_setup(old: &str, exe: &std::path::Path) -> String {
    // 名前は固定の 2 つだけなので、読んだ文字列を寿命の長い名前へ移し替える（漏らさない。review/code.md R20）
    let vars: Vec<(&str, String)> = read_vars(old)
        .into_iter()
        .filter_map(|(name, value)| match name.as_str() {
            "ASHIATO_STATE_DIR" => Some(("ASHIATO_STATE_DIR", value)),
            "ASHIATO_DEVICE_ID" => Some(("ASHIATO_DEVICE_ID", value)),
            _ => None,
        })
        .collect();
    startup_script(exe, &vars)
}

/// `.cmd` の `set "K=V"` 行を読み戻す（**書いた中身で起動できるか**を確かめるため）。
pub fn read_vars(script: &str) -> Vec<(String, String)> {
    script
        .lines()
        .filter_map(|l| l.trim().strip_prefix("set \"")?.strip_suffix('"'))
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// 既存の自動起動台本を読み、前の版の秘密でない設定を引き継ぐ。
pub fn read_startup_script(
    channel: ashiato_build_stamp::Channel,
) -> anyhow::Result<Option<String>> {
    let Ok(appdata) = std::env::var("APPDATA") else {
        return Ok(None);
    };
    let path = std::path::PathBuf::from(appdata)
        .join(r"Microsoft\Windows\Start Menu\Programs\Startup")
        .join(entry_name(channel));
    match std::fs::read_to_string(path) {
        Ok(script) => Ok(Some(script)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn rewrite_existing_for_setup(
    exe: &std::path::Path,
    channel: ashiato_build_stamp::Channel,
) -> anyhow::Result<()> {
    // スタートアップの置き場が無い（`APPDATA` が無い）なら書き換える台本も無い（read_startup_script と同じ扱い）
    let Ok(appdata) = std::env::var("APPDATA") else {
        return Ok(());
    };
    let dir =
        std::path::PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup");
    rewrite_existing_in(
        &dir,
        exe,
        channel,
        &register_watch_task,
        &mut report_watch_failure,
    )
}

/// 見張りのタスクを登録する口（本物は [`register_watch_task`]。試験は差し替える）。
/// 失敗したら `schtasks.exe` の終了コード（起こせなかったときは `None`）を返す。
pub type WatchRegistrar<'a> =
    &'a dyn Fn(&std::path::Path, ashiato_build_stamp::Channel) -> Result<(), Option<i32>>;

/// 登録の失敗の知らせ。理由の種別 `watch_register_failed` と終了コードだけ。
pub fn watch_failure_line(exit_code: Option<i32>) -> String {
    let base = crate::telemetry::line("watch_register_failed", None, None, None);
    match exit_code {
        Some(code) => format!("{base} exit_code={code}"),
        None => base,
    }
}

/// 失敗をログと窓に出す（自動起動の仕込みは続ける）。
fn report_watch_failure(line: String) {
    // log-ok: 渡されるのは watch_failure_line の行だけ（種別と終了コードしか受け取らない組み立て）
    tracing::warn!("{line}");
    // log-ok: 窓にも同じ行だけを出す
    eprintln!("{line}");
}

/// 1 時間ごとの見張りのタスクを登録する（`/F` で同じ名前を置き換える）。**窓を出さずに** `schtasks.exe` を走らせる。
pub fn register_watch_task(
    exe: &std::path::Path,
    channel: ashiato_build_stamp::Channel,
) -> Result<(), Option<i32>> {
    // 命令の名前（`schtasks.exe`）は使わず、System32 に固定した置き場所で起こす
    let (_, args) = crate::watch_task::register_command(&exe.display().to_string(), channel);
    let mut command = std::process::Command::new(schtasks_program());
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    match command.status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(status.code()),
        Err(_) => Err(None),
    }
}

/// `%SystemRoot%\System32\schtasks.exe`。**PATH や exe の置き場所からは探さない** ——
/// 探すと PATH の先に置かれた別の `schtasks.exe` を掴む（`time_sync` の `w32tm_program` と同じ穴。review R13）。
/// `tools/check-no-time-server.sh` はこの名前の口だけを子プロセスとして許す。`SystemRoot` が無いときは Windows の既定の置き場所。
fn schtasks_program() -> std::ffi::OsString {
    schtasks_program_in(std::env::var_os("SystemRoot"))
}

fn schtasks_program_in(system_root: Option<std::ffi::OsString>) -> std::ffi::OsString {
    let mut p = system_root.unwrap_or_else(|| r"C:\Windows".into());
    p.push(r"\System32\schtasks.exe");
    p
}

/// 登録を試し、失敗しても続ける（失敗は `report` へ）。
fn try_register(
    exe: &std::path::Path,
    channel: ashiato_build_stamp::Channel,
    register: WatchRegistrar<'_>,
    report: &mut dyn FnMut(String),
) {
    if let Err(code) = register(exe, channel) {
        report(watch_failure_line(code));
    }
}

/// 自動起動の台本が**あるときだけ**書き換え、見張りのタスクを登録し直す。
pub fn rewrite_existing_in(
    startup_dir: &std::path::Path,
    exe: &std::path::Path,
    channel: ashiato_build_stamp::Channel,
    register: WatchRegistrar<'_>,
    report: &mut dyn FnMut(String),
) -> anyhow::Result<()> {
    let path = startup_dir.join(entry_name(channel));
    let old = match std::fs::read_to_string(&path) {
        Ok(script) => script,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    // 途中で落ちても台本が半分にならないよう、一時ファイルに書いて置き換える（review/code.md R20）
    crate::fsutil::atomic_write(&path, rewrite_for_setup(&old, exe).as_bytes())?;
    try_register(exe, channel, register, report);
    Ok(())
}

/// 台本を書き、見張りのタスクを登録する。**登録に失敗しても台本は書かれたまま**。
pub fn install_in(
    startup_dir: &std::path::Path,
    exe: &std::path::Path,
    vars: &[(&str, String)],
    channel: ashiato_build_stamp::Channel,
    register: WatchRegistrar<'_>,
    report: &mut dyn FnMut(String),
) -> std::io::Result<std::path::PathBuf> {
    let path = startup_dir.join(entry_name(channel));
    std::fs::write(&path, startup_script(exe, vars))?;
    try_register(exe, channel, register, report);
    Ok(path)
}

/// 自動起動のスクリプトがいまスタートアップにあるか（見張りが、本人が自動起動を外した PC で黙るのに使う。
/// review/code.md R8・design D8（仮））。スタートアップの置き場が分からない（`APPDATA` が無い）ときはあるとみなす。
#[cfg(windows)]
pub fn script_present(channel: ashiato_build_stamp::Channel) -> bool {
    startup_dir()
        .map(|dir| dir.join(entry_name(channel)).exists())
        .unwrap_or(true)
}

/// スタートアップフォルダ（Windows）。
#[cfg(windows)]
pub fn startup_dir() -> anyhow::Result<std::path::PathBuf> {
    let appdata = std::env::var("APPDATA").context("APPDATA が無い")?;
    Ok(std::path::PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup"))
}

/// 自動起動を仕込む（`--install-autostart`）。**冪等**（同じ内容で上書きする）。
#[cfg(windows)]
pub fn install(
    cfg: &crate::config::Config,
    channel: ashiato_build_stamp::Channel,
) -> anyhow::Result<std::path::PathBuf> {
    let exe = std::env::current_exe().context("自分の場所が分からない")?;
    // 起動に渡された置き場と端末識別子を書く（開発版の `dev`・`-dev` を重ねない。ST54）。秘密は書かない（ST56）
    let vars = [
        (
            "ASHIATO_STATE_DIR",
            cfg.launch_state_dir.display().to_string(),
        ),
        ("ASHIATO_DEVICE_ID", cfg.launch_device_id.clone()),
    ];
    install_in(
        &startup_dir()?,
        &exe,
        &vars,
        channel,
        &register_watch_task,
        &mut report_watch_failure,
    )
    .context("スタートアップへ書けない")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use std::path::Path;

    #[test]
    fn schtasks_is_pinned_to_system32_not_searched_on_path() {
        assert_eq!(
            schtasks_program_in(Some(r"D:\WinNT".into())),
            std::ffi::OsString::from(r"D:\WinNT\System32\schtasks.exe")
        );
        assert_eq!(
            schtasks_program_in(None),
            std::ffi::OsString::from(r"C:\Windows\System32\schtasks.exe")
        );
    }

    #[test]
    fn st54_entry_name_uses_channel() {
        // Scenario: 開発版の PC の収集アプリは、開発版の自動起動の項目と差出人を使う
        assert_eq!(
            entry_name(ashiato_build_stamp::Channel::Dev),
            "ashiato-collector-dev.cmd"
        );
        assert_eq!(
            entry_name(ashiato_build_stamp::Channel::Official),
            "ashiato-collector.cmd"
        );
    }

    /// **書いた中身だけで起動の設定が揃う**（R3）。窓を出さない。
    #[test]
    fn startup_script_is_enough_to_start() {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-auto-")
            .tempdir()
            .expect("tempdir");
        let dir = tmp.path().join("ashiato").display().to_string();
        let vars = [
            ("ASHIATO_BASE_URL", "http://127.0.0.1:8787".to_string()),
            ("ASHIATO_API_TOKEN", "tok-0123456789".to_string()),
            ("ASHIATO_USER_ID", uuid::Uuid::nil().to_string()),
            ("ASHIATO_DEVICE_ID", "pc-01".to_string()),
            ("ASHIATO_STATE_DIR", dir.clone()),
        ];
        let s = startup_script(Path::new(r"C:\apps\ashiato-collector-windows.exe"), &vars);
        assert!(s.contains(r"C:\apps\ashiato-collector-windows.exe"));
        assert!(s.contains("/min"), "窓を開いて起動している");
        assert!(s.contains("\r\n"), "cmd は CRLF で書く");

        let read = read_vars(&s);
        assert_eq!(
            read.iter()
                .find(|(n, _)| n == "ASHIATO_DEVICE_ID")
                .map(|(_, v)| v.as_str()),
            Some("pc-01")
        );
        assert_eq!(
            read.iter()
                .find(|(n, _)| n == "ASHIATO_STATE_DIR")
                .map(|(_, v)| v.as_str()),
            Some(dir.as_str())
        );
        assert_eq!(read.len(), 2, "台本には秘密でない変数だけを書く");
    }

    // Scenario: 自動起動の台本は実行ファイルの場所だけを持つ
    #[test]
    fn st56_setupcmd_startup_script_does_not_contain_credentials() {
        let s = startup_script(
            Path::new(r"C:\apps\ashiato-collector-windows.exe"),
            &[
                ("ASHIATO_STATE_DIR", r"C:\state".into()),
                ("ASHIATO_DEVICE_ID", "pc-01".into()),
            ],
        );
        assert!(s.contains(r#"start "" /min "C:\apps\ashiato-collector-windows.exe" --autostart"#));
        assert!(!s.contains("ASHIATO_BASE_URL"));
        assert!(!s.contains("ASHIATO_API_TOKEN"));
        assert!(!s.contains("ASHIATO_USER_ID"));
    }

    // Scenario: 前の形の台本は、設定を保存すると書き換わる
    #[test]
    fn st56_setupcmd_startup_script_keeps_only_portable_state_values() {
        let old = startup_script(
            Path::new(r"C:\apps\ashiato-collector-windows.exe"),
            &[
                ("ASHIATO_BASE_URL", "https://old.example".into()),
                ("ASHIATO_API_TOKEN", "old-token".into()),
                ("ASHIATO_USER_ID", uuid::Uuid::nil().to_string()),
                ("ASHIATO_STATE_DIR", r"C:\state".into()),
                ("ASHIATO_DEVICE_ID", "pc-01".into()),
            ],
        );
        let rewritten =
            rewrite_for_setup(&old, Path::new(r"C:\apps\ashiato-collector-windows.exe"));
        assert!(rewritten.contains(r#"ASHIATO_STATE_DIR=C:\state"#));
        assert!(rewritten.contains(r#"ASHIATO_DEVICE_ID=pc-01"#));
        assert!(
            rewritten.contains(r#"" --autostart"#),
            "起動の行が --autostart を持つ"
        );
        assert!(!rewritten.contains("old-token"));
        assert!(!rewritten.contains("ASHIATO_BASE_URL"));
        assert!(!rewritten.contains("ASHIATO_API_TOKEN"));
        assert!(!rewritten.contains("ASHIATO_USER_ID"));
    }

    use ashiato_build_stamp::Channel;
    use std::cell::RefCell;

    const EXE: &str = r"C:\apps\ashiato-collector-windows.exe";

    fn vars() -> Vec<(&'static str, String)> {
        vec![
            ("ASHIATO_STATE_DIR", r"C:\state".into()),
            ("ASHIATO_DEVICE_ID", "pc-01".into()),
        ]
    }

    #[test]
    fn ch35_watch_install_registers_task_for_the_exe_and_channel() {
        let dir = tempfile::tempdir().unwrap();
        let calls = RefCell::new(Vec::new());
        let register = |exe: &Path, channel: Channel| {
            calls.borrow_mut().push((exe.to_path_buf(), channel));
            Ok(())
        };
        let mut reported = Vec::new();
        let path = install_in(
            dir.path(),
            Path::new(EXE),
            &vars(),
            Channel::Dev,
            &register,
            &mut |l| reported.push(l),
        )
        .unwrap();
        assert!(path.exists());
        assert_eq!(
            *calls.borrow(),
            vec![(Path::new(EXE).to_path_buf(), Channel::Dev)]
        );
        assert!(reported.is_empty());
    }

    #[test]
    fn ch35_watch_install_script_is_written_even_when_registration_fails() {
        // Scenario: 見張りのタスクを登録できなくても自動起動は仕込まれる
        let dir = tempfile::tempdir().unwrap();
        let fail = |_: &Path, _: Channel| Err(Some(1));
        let mut reported = Vec::new();
        let path = install_in(
            dir.path(),
            Path::new(EXE),
            &vars(),
            Channel::Official,
            &fail,
            &mut |l| reported.push(l),
        )
        .unwrap();
        let script = std::fs::read_to_string(path).unwrap();
        assert!(script.contains(EXE), "{script}");
        assert_eq!(reported.len(), 1);
        assert!(
            reported[0].contains("kind=watch_register_failed"),
            "{reported:?}"
        );
        assert!(reported[0].contains("exit_code=1"), "{reported:?}");
        // 理由の種別と終了コードだけ（実行ファイルの場所も出ない）
        assert!(!reported[0].contains("apps"), "{reported:?}");
    }

    #[test]
    fn ch35_watch_install_rewrite_registers_only_when_a_script_exists() {
        let dir = tempfile::tempdir().unwrap();
        let calls = RefCell::new(0);
        let register = |_: &Path, _: Channel| {
            *calls.borrow_mut() += 1;
            Ok(())
        };
        let mut report = |_: String| {};
        // 自動起動を仕込んでいない PC には登録しない
        rewrite_existing_in(
            dir.path(),
            Path::new(EXE),
            Channel::Official,
            &register,
            &mut report,
        )
        .unwrap();
        assert_eq!(*calls.borrow(), 0);
        assert!(!dir.path().join(entry_name(Channel::Official)).exists());
        // 台本があれば書き換え、登録する。失敗しても台本は新しい形になる
        let old = startup_script(Path::new(r"C:\old\a.exe"), &vars());
        std::fs::write(dir.path().join(entry_name(Channel::Official)), old).unwrap();
        rewrite_existing_in(
            dir.path(),
            Path::new(EXE),
            Channel::Official,
            &register,
            &mut report,
        )
        .unwrap();
        assert_eq!(*calls.borrow(), 1);
        let fail = |_: &Path, _: Channel| Err(None);
        let mut reported = Vec::new();
        rewrite_existing_in(
            dir.path(),
            Path::new(EXE),
            Channel::Official,
            &fail,
            &mut |l| reported.push(l),
        )
        .unwrap();
        let script =
            std::fs::read_to_string(dir.path().join(entry_name(Channel::Official))).unwrap();
        assert!(script.contains(EXE));
        assert_eq!(reported, vec![watch_failure_line(None)]);
    }

    // Scenario: 前の版が書いた自動起動の台本は、収集を始めると --autostart を持つ形に書き直される
    #[test]
    fn ch37_dev_and_test_starts_do_not_refresh_the_autostart_script() {
        assert!(refreshes_autostart_script(false, false));
        assert!(!refreshes_autostart_script(true, false));
        assert!(!refreshes_autostart_script(false, true));
        assert!(!refreshes_autostart_script(true, true));
    }

    #[test]
    fn ch37_old_script_is_rewritten_with_autostart_arg() {
        let old = "@echo off\r\nrem x\r\nset \"ASHIATO_STATE_DIR=C:\\state\"\r\nset \"ASHIATO_DEVICE_ID=pc-01\"\r\nstart \"\" /min \"C:\\apps\\a.exe\"\r\n";
        assert!(lacks_autostart_arg(old));
        let exe = Path::new(r"C:\apps\a.exe");
        let new = rewrite_for_autostart_arg(old, exe).expect("書き直す");
        assert!(new.contains(r#"start "" /min "C:\apps\a.exe" --autostart"#));
        assert!(new.contains(r#"set "ASHIATO_STATE_DIR=C:\state""#));
        assert!(new.contains(r#"set "ASHIATO_DEVICE_ID=pc-01""#));
        assert!(!lacks_autostart_arg(&new));
        assert_eq!(
            rewrite_for_autostart_arg(&new, exe),
            None,
            "新しい形は直さない"
        );
        assert_eq!(
            rewrite_for_autostart_arg("@echo off\r\n", exe),
            None,
            "起動の行が無ければ触らない"
        );
    }

    // Scenario: 前の版が書いた自動起動の台本は、収集を始めると --autostart を持つ形に書き直される
    #[test]
    fn ch37_refresh_script_at_rewrites_only_old_script() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let path = tmp.path().join("ashiato-collector.cmd");
        let exe = Path::new(r"C:\apps\a.exe");
        assert!(!refresh_script_at(&path, exe).expect("無ければ何もしない"));
        assert!(!path.exists());

        let old = "@echo off\r\nset \"ASHIATO_STATE_DIR=C:\\state\"\r\nstart \"\" /min \"C:\\apps\\a.exe\"\r\n";
        std::fs::write(&path, old).expect("io");
        assert!(refresh_script_at(&path, exe).expect("書き直す"));
        let new = std::fs::read_to_string(&path).expect("io");
        assert!(!lacks_autostart_arg(&new));
        assert!(new.contains(r#"set "ASHIATO_STATE_DIR=C:\state""#));

        // もう新しい形なら書き込まない（内容も時刻も変えない）
        let before = std::fs::metadata(&path)
            .expect("io")
            .modified()
            .expect("io");
        assert!(!refresh_script_at(&path, exe).expect("そのまま"));
        assert_eq!(
            std::fs::metadata(&path)
                .expect("io")
                .modified()
                .expect("io"),
            before
        );
        assert_eq!(std::fs::read_to_string(&path).expect("io"), new);
    }
}
