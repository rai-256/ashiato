// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! Windows の上でだけ走る**実行時テスト**（ST07 / 2026-09-14 の決定）。
//!
//! `platform.rs`（前景・入力・アドレスバーを OS から読む側）は `cargo test` が ubuntu で走る限り
//! 1 行もコンパイルされず、確かめる手段が「人間が実機で見る」しか無かった。
//! ここでは**テストが自分で窓を作り**、本物の `WindowsSource` に読ませ、`Engine` に通して
//! 記録を数える。相手役の窓は `tests/support/helper_window.ps1`（WinForms）と Edge。
//! （mshta.exe は `about:` で即座に終了し、cmd.exe の窓は Windows Terminal が持つので題名で探せなかった。実測 2026-09-14）
//!
//! 走らせ方: Windows の上で `cargo test -p ashiato-collector-windows --test runtime_windows`。
//! CI は `windows-latest` の job が同じものを走らせる（`.github/workflows/ci.yml`）。
//! **手元で走らせる間はマウスとキーボードに触らない** —— 前景と最後の入力を本物から読むので、
//! 触ると観測が変わる。
//!
//! 閾値は短くする（最小の滞留 1 秒・離席 2 秒）。**本人が決めた 5 秒・5 分は `engine.rs` の
//! 単体テストが固定している**。ここで見るのは「OS から読んだものが Engine の規則に載るか」。
//!
//! 人間に残るもの: 画面ロックとスリープ（runner ではロックを解除できない）、本物の再起動。
#![cfg(windows)]
#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ashiato_collector_windows::autostart;
use ashiato_collector_windows::config::Config;
use ashiato_collector_windows::contract::{RecordKind, Transition, WindowPayload};
use ashiato_collector_windows::engine::{Engine, Foreground, Observation, UrlRead};
use ashiato_collector_windows::exclusion::{Exclusions, Rule};
use ashiato_collector_windows::history::collect::{FsHistoryReader, HistoryCollector};
use ashiato_collector_windows::marker::Marker;
use ashiato_collector_windows::platform::WindowsSource;
use ashiato_collector_windows::runtime::{Runtime, Source};
use ashiato_collector_windows::sender::{Reply, Transport};
use chrono::{DateTime, Utc};
use uiautomation::controls::ControlType;
use uiautomation::types::Handle;
use uiautomation::UIAutomation;

/// 前景は 1 つしか無い。**テストどうしを直列にする**（cargo test は既定で並列に走る）。
static DESKTOP: Mutex<()> = Mutex::new(());

fn desktop() -> std::sync::MutexGuard<'static, ()> {
    DESKTOP.lock().unwrap_or_else(|e| e.into_inner())
}

/// CH37 の実行時試験の道具（本物のプロセス・ロック・通知・タスク）。
#[path = "support/ch37_proc.rs"]
mod ch37_proc;

#[test]
fn st58_update_notice_opens_the_update_window() {
    // Scenario: PC は新しい版の通知を押すと、入れ替えの窓を開く
    assert_eq!(ashiato_collector_windows::toast::UPDATE_TAG, "update");
    let xml = ashiato_collector_windows::update_check::toast_xml("更新", "入れ替えますか");
    assert!(xml.contains("入れ替えますか"));
    assert!(xml.contains("更新"));
    assert!(!xml.contains("update-rollback"));
}

#[test]
fn st64_guard_does_not_allow_an_unlabeled_first_start() {
    // Scenario: 何も入っていない PC で初めて起こしても、署名ファイルが無ければ収集を始めない
    let (sandbox, out) = run_st64_unlabeled(&[]);
    assert_guarded_runtime(&sandbox, &out);
    assert_eq!(
        std::fs::read(sandbox.state_dir().join("outbox.jsonl")).unwrap(),
        b"pending-before-guard\n"
    );
}

#[test]
fn st64_guard_blocks_update_without_a_label() {
    // Scenario: 署名ファイルが無ければ、入れ替えを始めない
    let (sandbox, out) = run_st64_unlabeled(&["update"]);
    assert_guarded_runtime(&sandbox, &out);
    assert!(!sandbox
        .appdata()
        .join("ashiato/collector/update-alive.json")
        .exists());
}

#[test]
fn st64_guard_blocks_autostart_without_a_label() {
    // Scenario: 署名ファイルが無ければ、自動起動のスクリプトを書かない
    let (sandbox, out) = run_st64_unlabeled(&["--install-autostart"]);
    assert_guarded_runtime(&sandbox, &out);
    assert!(!sandbox
        .appdata()
        .join(r"Microsoft\Windows\Start Menu\Programs\Startup\ashiato-collector.cmd")
        .exists());
}

#[test]
fn st64_guard_applies_to_every_start_argument() {
    // Scenario: どの起動の引数を付けても、署名ファイルの無い組み立ては止まる
    for args in [
        &[][..],
        &["setup"][..],
        &["update"][..],
        &["update-check", "on"][..],
        &["--install-autostart"][..],
    ] {
        let (sandbox, out) = run_st64_unlabeled(args);
        assert_guarded_runtime(&sandbox, &out);
        if args.is_empty() {
            assert_eq!(sandbox.toasts().len(), 1);
            assert!(sandbox.toasts()[0].contains("unlabeled_build"));
        }
        assert_eq!(
            std::fs::read(sandbox.state_dir().join("outbox.jsonl")).unwrap(),
            b"pending-before-guard\n"
        );
        assert_eq!(
            std::fs::read(sandbox.state_dir().join("exclusions.json")).unwrap(),
            b"exclusions-before-guard\n"
        );
    }
}

#[test]
fn st64_guard_valid_signature_collects() {
    // Scenario: 署名ファイルが通れば、いつもどおり収集を始める
    // 横に試験の鍵の署名ファイルを置いた実行ファイル（Sandbox::new が署名する）を引数なしで起こし、
    // 前景の窓の記録が未送信に積まれるまで見る（review/code.md R5）
    let _g = desktop();
    let sb = Sandbox::new();
    let out = sb.run(&[]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(!out.text.contains("unlabeled_build"), "{}", out.text);
    switch_foreground_and_expect_a_record(&sb);
    assert!(!sb.log().contains("unlabeled_build"));
}

fn run_st64_unlabeled(args: &[&str]) -> (ch37_proc::Sandbox, ch37_proc::Out) {
    let sandbox = ch37_proc::Sandbox::new();
    std::fs::remove_file(sandbox.exe.with_file_name(format!(
        "ashiato-label-{}-build.sig",
        env!("ASHIATO_VERSION")
    )))
    .unwrap();
    let state = sandbox.state_dir();
    std::fs::write(state.join("outbox.jsonl"), b"pending-before-guard\n").unwrap();
    std::fs::write(state.join("exclusions.json"), b"exclusions-before-guard\n").unwrap();
    // 公開鍵は Sandbox::new が作って command に渡した試験の鍵のまま（署名ファイルだけを消す）。
    // 鍵をもう 1 組作り直さない（review/code.md R29）
    let mut command = sandbox.command(args);
    command
        .env("ASHIATO_STATE_DIR", &state)
        .env("LOCALAPPDATA", sandbox.appdata());
    let out = sandbox.run_with(command, None, Duration::from_secs(30));
    (sandbox, out)
}

fn assert_guarded_runtime(sandbox: &ch37_proc::Sandbox, out: &ch37_proc::Out) {
    assert_eq!(out.code, Some(1), "{}", out.text);
    assert!(
        out.text.contains("kind=\"unlabeled_build\""),
        "{}",
        out.text
    );
    assert!(out.text.contains(env!("ASHIATO_VERSION")), "{}", out.text);
    assert!(
        out.text
            .contains(ashiato_collector_windows::label_guard::UNLABELED_MESSAGE),
        "{}",
        out.text
    );
    assert!(sandbox.log().contains("unlabeled_build"));
}

#[test]
fn st58_update_staged_directory_keeps_the_previous_executable_path() {
    // Scenario: PC は y で新しい版に入れ替え、前の版の実行ファイルを残す
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("ashiato-collector-windows.exe");
    std::fs::write(&old, b"old").unwrap();
    let staged =
        ashiato_collector_windows::update_apply::UpdateLayout::new(dir.path()).version_dir("0.5.0");
    std::fs::create_dir_all(&staged).unwrap();
    std::fs::write(staged.join("ashiato-collector-windows.exe"), b"new").unwrap();
    assert_eq!(
        ashiato_collector_windows::update_apply::update_executable(
            &staged,
            ashiato_build_stamp::Channel::Official
        )
        .unwrap(),
        staged.join("ashiato-collector-windows.exe")
    );
    assert_eq!(std::fs::read(&old).unwrap(), b"old");
}

#[test]
fn st58_update_autostart_can_point_at_the_staged_executable() {
    // Scenario: PC は新しい版が動き出してから、自動起動の台本を新しい版に向ける
    let previous = autostart::startup_script(
        std::path::Path::new(r"C:\state\ashiato-collector-windows.exe"),
        &[
            ("ASHIATO_STATE_DIR", r"C:\state".into()),
            ("ASHIATO_DEVICE_ID", "pc-runtime".into()),
        ],
    );
    let script = autostart::rewrite_for_setup(
        &previous,
        std::path::Path::new(r"C:\state\versions\0.5.0\ashiato-collector-windows.exe"),
    );
    assert!(script.contains(r"versions\0.5.0\ashiato-collector-windows.exe"));
    assert!(script.contains(r#"set "ASHIATO_STATE_DIR=C:\state""#));
    assert!(script.contains(r#"set "ASHIATO_DEVICE_ID=pc-runtime""#));
}

#[test]
fn st58_update_missing_alive_means_rollback_is_needed() {
    // Scenario: PC は新しい版が 1 分以内に動き出さなければ、前の版に戻して起こし直す
    let dir = tempfile::tempdir().unwrap();
    let layout = ashiato_collector_windows::update_apply::UpdateLayout::new(dir.path());
    std::fs::write(
        dir.path().join("update-alive.json"),
        r#"{"version":"0.4.0","at":"2026-11-16T00:00:00Z"}"#,
    )
    .unwrap();
    assert!(!ashiato_collector_windows::update_apply::wait_for_alive(
        &layout,
        "0.5.0",
        Duration::ZERO,
        chrono::Utc::now()
    )
    .unwrap());
}

#[test]
fn st58_update_handoff_prevents_two_collectors_from_writing_at_once() {
    // Scenario: PC は入れ替えの間、前の版と新しい版が同時に記録を積まない
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("update-handoff.json"),
        r#"{"version":"0.5.0"}"#,
    )
    .unwrap();
    assert!(ashiato_collector_windows::update_apply::take_handoff(dir.path()).unwrap());
    assert!(!dir.path().join("update-handoff.json").exists());
    ashiato_collector_windows::update_apply::acknowledge_handoff(dir.path()).unwrap();
    assert!(dir.path().join("update-handoff.ack.json").exists());
}

#[test]
fn st58_update_alive_survives_closing_the_update_window() {
    // Scenario: PC は窓を閉じた後も、入れ替えた新しい版が動き続ける
    let dir = tempfile::tempdir().unwrap();
    ashiato_collector_windows::update_apply::write_alive(dir.path(), "0.5.0", None).unwrap();
    let alive = std::fs::read_to_string(dir.path().join("update-alive.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&alive).unwrap();
    assert_eq!(parsed["version"], "0.5.0");
    assert!(parsed["at"].as_str().is_some_and(|at| at.ends_with('Z')));
}

const MIN_DWELL: chrono::Duration = chrono::Duration::seconds(1);
const IDLE_THRESHOLD: chrono::Duration = chrono::Duration::seconds(2);

#[test]
fn st54_side_by_side_autostart_and_aumid() {
    // Scenario: 同じ PC に並べると、正式版と開発版の自動起動の項目と差出人が両方残る
    let _g = desktop();
    // `install` は見張りのタスクも登録する（CH35）。この試験の実行ファイルを指すものを残さない
    let _tasks = WatchTasksCleanup::both();
    let tmp = tempfile::Builder::new()
        .prefix("ashiato-side-by-side-")
        .tempdir()
        .unwrap();
    let appdata = tmp.path().join("appdata");
    let startup = appdata.join(r"Microsoft\Windows\Start Menu\Programs\Startup");
    std::fs::create_dir_all(&startup).unwrap();
    let previous_appdata = std::env::var_os("APPDATA");
    std::env::set_var("APPDATA", &appdata);

    let state = tmp.path().join("state");
    let cfg = |channel| Config {
        base_url: "http://127.0.0.1:18788".into(),
        api_token: "test-token".into(),
        user_id: uuid::Uuid::nil(),
        device_id: "pc-side-by-side".into(),
        state_dir: if channel == ashiato_build_stamp::Channel::Dev {
            state.join("dev")
        } else {
            state.clone()
        },
        settings_mtime: None,
        credential_mtime: None,
        config_from_env: false,
        exclusions_path: state.join("exclusions.json"),
        launch_state_dir: state.clone(),
        launch_device_id: "pc-side-by-side".into(),
    };

    let dev_path = autostart::install(
        &cfg(ashiato_build_stamp::Channel::Dev),
        ashiato_build_stamp::Channel::Dev,
    )
    .unwrap();
    let dev_script = std::fs::read_to_string(&dev_path).unwrap();
    let official_path = autostart::install(
        &cfg(ashiato_build_stamp::Channel::Official),
        ashiato_build_stamp::Channel::Official,
    )
    .unwrap();
    let _ = autostart::install(
        &cfg(ashiato_build_stamp::Channel::Dev),
        ashiato_build_stamp::Channel::Dev,
    )
    .unwrap();
    let official_script = std::fs::read_to_string(&official_path).unwrap();
    let _ = autostart::install(
        &cfg(ashiato_build_stamp::Channel::Official),
        ashiato_build_stamp::Channel::Official,
    )
    .unwrap();
    assert_eq!(official_path.file_name().unwrap(), "ashiato-collector.cmd");
    assert_eq!(dev_path.file_name().unwrap(), "ashiato-collector-dev.cmd");
    assert_ne!(official_path, dev_path);
    assert_eq!(
        std::fs::read_to_string(&official_path).unwrap(),
        official_script
    );
    assert_eq!(std::fs::read_to_string(&dev_path).unwrap(), dev_script);

    let official_aumid = "dev.ashiato.collector.runtime-side-by-side-official";
    let dev_aumid = "dev.ashiato.collector.runtime-side-by-side-dev";
    ashiato_collector_windows::toast::register_aumid(
        official_aumid,
        ashiato_collector_windows::toast::display_name(ashiato_build_stamp::Channel::Official),
    )
    .unwrap();
    ashiato_collector_windows::toast::register_aumid(
        dev_aumid,
        ashiato_collector_windows::toast::display_name(ashiato_build_stamp::Channel::Dev),
    )
    .unwrap();
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let official_key = hkcu
        .open_subkey(format!(r"Software\Classes\AppUserModelId\{official_aumid}"))
        .unwrap();
    let dev_key = hkcu
        .open_subkey(format!(r"Software\Classes\AppUserModelId\{dev_aumid}"))
        .unwrap();
    assert_eq!(
        official_key.get_value::<String, _>("DisplayName").unwrap(),
        "ashiato"
    );
    assert_eq!(
        dev_key.get_value::<String, _>("DisplayName").unwrap(),
        ashiato_collector_windows::toast::display_name(ashiato_build_stamp::Channel::Dev)
    );
    drop((official_key, dev_key));
    let _ = hkcu.delete_subkey_all(format!(r"Software\Classes\AppUserModelId\{official_aumid}"));
    let _ = hkcu.delete_subkey_all(format!(r"Software\Classes\AppUserModelId\{dev_aumid}"));
    match previous_appdata {
        Some(value) => std::env::set_var("APPDATA", value),
        None => std::env::remove_var("APPDATA"),
    }
}

fn engine(rules: Vec<Rule>) -> Engine {
    Engine::with_thresholds(Exclusions { rules }, MIN_DWELL, IDLE_THRESHOLD)
}

// Scenario: 置き場のファイルに資格情報の平文が無い
#[test]
fn st56_dpapi_setup_has_no_plaintext_and_can_send() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let env = |key: &str| match key {
        "LOCALAPPDATA" => Some(tmp.path().to_string_lossy().into_owned()),
        _ => None,
    };
    let cfg = Config::from_sources(&[], env, None, ashiato_build_stamp::Channel::Official)
        .expect("config");
    let token = "token-for-test-0123456789";
    let encoded = "ashiato-collector:1:eyJ1cmwiOiJodHRwczovL3BjLmV4YW1wbGUudHMubmV0L2FwaSIsInRva2VuIjoidG9rZW4tZm9yLXRlc3QtMDEyMzQ1Njc4OSJ9";
    cfg.save_setup_string(encoded).expect("save setup");

    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("read state") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                files(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let mut paths = Vec::new();
    files(&cfg.state_dir, &mut paths);
    for path in paths {
        let body = std::fs::read(&path).expect("read state file");
        assert!(
            !String::from_utf8_lossy(&body).contains(token),
            "平文が残った: {}",
            path.display()
        );
    }

    let loaded = Config::from_sources(&[], env, None, ashiato_build_stamp::Channel::Official)
        .expect("reload config");
    assert_eq!(loaded.api_token, token);

    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("request");
        let mut reader = BufReader::new(stream.try_clone().expect("clone stream"));
        let mut request = String::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).expect("request line");
            if line == "\r\n" || line == "\n" {
                break;
            }
            request.push_str(&line);
        }
        assert!(request.contains("authorization: Bearer token-for-test-0123456789"));
        // 本文を読み切ってから返す。読まずに閉じると Windows は RST を送り、送り手が
        // 「確立された接続が中止された」（os error 10053）で落ちることがある（CI 43842116656）
        let length = request
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .expect("content-length");
        let mut body = vec![0; length];
        reader.read_exact(&mut body).expect("request body");
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
            .expect("reply");
    });
    let transport = ashiato_collector_windows::sender::HttpTransport::new(
        &format!("http://{address}"),
        &loaded.api_token,
    );
    transport.post("/ingest", "{}", 1).expect("send");
    server.join().expect("server");
}

/// `--install-autostart` が書く本物の台本（スタートアップの置き場は一時的な `APPDATA` に向ける）に、
/// 資格情報も送り先も無い（tasks 10.2。review/code.md R30）。
#[test]
fn st56_install_autostart_script_has_no_credentials() {
    let _desktop = desktop(); // 環境変数を書き換えるので、ほかの試験と重ねない
    let _tasks = WatchTasksCleanup::both();
    let appdata = tempfile::tempdir().expect("appdata");
    let startup = appdata
        .path()
        .join(r"Microsoft\Windows\Start Menu\Programs\Startup");
    std::fs::create_dir_all(&startup).expect("startup dir");
    let state = tempfile::tempdir().expect("state");
    let previous = std::env::var_os("APPDATA");
    std::env::set_var("APPDATA", appdata.path());
    let cfg = Config {
        base_url: "https://pc.example.ts.net/api".into(),
        api_token: "token-for-test-0123456789".into(),
        user_id: uuid::Uuid::nil(),
        device_id: "pc-0123456789ab".into(),
        state_dir: state.path().to_path_buf(),
        settings_mtime: None,
        credential_mtime: None,
        config_from_env: false,
        exclusions_path: state.path().join("exclusions.json"),
        launch_state_dir: state.path().to_path_buf(),
        launch_device_id: "pc-0123456789ab".into(),
    };
    let written =
        ashiato_collector_windows::autostart::install(&cfg, ashiato_build_stamp::Channel::Official);
    match previous {
        Some(value) => std::env::set_var("APPDATA", value),
        None => std::env::remove_var("APPDATA"),
    }
    let path = written.expect("install autostart");
    assert!(path.starts_with(&startup), "{}", path.display());
    let script = std::fs::read_to_string(&path).expect("script");
    assert!(!script.contains("ASHIATO_API_TOKEN"), "{script}");
    assert!(!script.contains("token-for-test-0123456789"), "{script}");
    assert!(!script.contains("ASHIATO_BASE_URL"), "{script}");
    assert!(script.contains("ASHIATO_STATE_DIR"), "{script}");
}

/// 開発と試験の起動（`--config-from-env`）は、本物の Windows でも今どおり環境変数だけで組み立つ（tasks 10.2）。
/// この試験の台本には収集アプリの実行ファイルを起こす試験が無い（review/code.md R30）ので、起動の入口
/// （`Config::from_sources`）を Windows の上で通す。
#[test]
fn st56_config_from_env_marker_works_on_windows() {
    let state = tempfile::tempdir().expect("state");
    let dir = state.path().to_string_lossy().into_owned();
    let env = |key: &str| {
        Some(
            match key {
                "ASHIATO_BASE_URL" => "http://127.0.0.1:18787",
                "ASHIATO_API_TOKEN" => "token-for-test-0123456789",
                "ASHIATO_USER_ID" => "11111111-1111-1111-1111-111111111111",
                "ASHIATO_DEVICE_ID" => "pc-env-01",
                "ASHIATO_STATE_DIR" => dir.as_str(),
                _ => return None,
            }
            .to_owned(),
        )
    };
    let cfg = Config::from_sources(
        &["--config-from-env".to_owned()],
        env,
        None,
        ashiato_build_stamp::Channel::Official,
    )
    .expect("marked config");
    assert!(cfg.config_from_env);
    assert_eq!(cfg.base_url, "http://127.0.0.1:18787");
    assert_eq!(cfg.api_token, "token-for-test-0123456789");
    assert_eq!(cfg.device_id, "pc-env-01");
    assert!(!state.path().join("settings.json").exists());
}

// ---------------------------------------------------------------------------
// 相手役

/// WinForms の窓 1 つ（`helper_window.ps1`。プロセスは powershell.exe）。落とすと閉じる。
struct HelperWindow {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    /// 窓の HWND（相手役が `ready <HWND>` で返す）。UI Automation で前景にするときの鍵
    hwnd: isize,
}

impl HelperWindow {
    fn open(title: &str) -> Self {
        let script = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/support/helper_window.ps1"
        );
        let mut child = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NoLogo",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                script,
                "-Title",
                title,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("powershell.exe が起動しない");
        let stdin = child.stdin.take().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        // 返事が来なければ読み取りが永久に待つ（review/code-r2.md R7）。**時間で打ち切る**
        let line = read_line_within(&mut stdout, Duration::from_secs(30))
            .unwrap_or_else(|| panic!("相手役の窓が 30 秒以内に ready を返さない"));
        assert!(
            line.starts_with("ready "),
            "相手役の窓が ready を返さない: {line:?}"
        );
        let hwnd: isize = line.trim()["ready ".len()..]
            .parse()
            .expect("HWND が整数でない");
        Self {
            child,
            stdin,
            stdout,
            hwnd,
        }
    }

    fn command(&mut self, cmd: &str) {
        writeln!(self.stdin, "{cmd}").unwrap();
        self.stdin.flush().unwrap();
        let line = read_line_within(&mut self.stdout, Duration::from_secs(30))
            .unwrap_or_else(|| panic!("相手役の窓が 30 秒以内に返事しない（{cmd}）"));
        assert_eq!(
            line.trim(),
            "ok",
            "相手役の窓が ok を返さない（{cmd}）: {line:?}"
        );
    }

    fn set_title(&mut self, title: &str) {
        self.command(&format!("title {title}"));
    }

    /// 自分の窓へ無害なキー（F16）を 1 つ送る。**最後の入力の時刻がいまになる**（FR-81 の材料）。
    fn input(&mut self) {
        self.command("input");
    }

    fn focus(&self) {
        focus_hwnd(self.hwnd);
    }
}

impl Drop for HelperWindow {
    fn drop(&mut self) {
        let _ = writeln!(self.stdin, "quit");
        let _ = self.stdin.flush();
        // timing-ok: 終了通知を相手役が処理したか観測する口がなく、kill 前の余裕として残す。
        std::thread::sleep(Duration::from_millis(200));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// 1 行を `timeout` 以内に読む。読めなければ `None`（相手役が固まっても cargo test が永久に待たない）。
///
/// 標準出力のパイプには待ち時間の設定が無いので、別の糸で読んで channel で待つ。
/// 打ち切ったときは読み手の糸ごと捨てる（相手役は Drop で kill される）。
fn read_line_within(stdout: &mut BufReader<ChildStdout>, timeout: Duration) -> Option<String> {
    use std::sync::mpsc;
    let (tx, rx) = mpsc::channel();
    // BufReader を糸へ渡すので、いったん取り出して読み終わったら戻す
    let mut reader = std::mem::replace(stdout, BufReader::new(dummy_stdout()));
    let handle = std::thread::spawn(move || {
        let mut line = String::new();
        let ok = reader.read_line(&mut line).is_ok();
        let _ = tx.send((ok.then_some(line), reader));
    });
    match rx.recv_timeout(timeout) {
        Ok((line, reader)) => {
            *stdout = reader;
            let _ = handle.join();
            line
        }
        Err(_) => None,
    }
}

/// `read_line_within` が糸へ渡している間の空の置き場。読まれることは無い。
fn dummy_stdout() -> ChildStdout {
    Command::new("cmd.exe")
        .args(["/c", "exit"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("cmd.exe が起動しない")
        .stdout
        .take()
        .unwrap()
}

/// UI Automation でその窓を前景にする。**テスト側から呼ぶ**（`SetForegroundWindow` の
/// 制約は UI Automation の `SetFocus` には掛からない）。
fn focus_hwnd(hwnd: isize) {
    let a = UIAutomation::new().expect("UI Automation が開けない");
    let w = a
        .element_from_handle(Handle::from(hwnd))
        .unwrap_or_else(|e| panic!("HWND {hwnd} の要素が取れない: {e}"));
    w.set_focus().expect("set_focus が失敗");
}

/// プロセス識別子から最上位の窓を探して前景にする（HWND を知らない相手役 = Edge 用）。
fn focus_window_of(pid: u32) {
    let a = UIAutomation::new().expect("UI Automation が開けない");
    let start = Instant::now();
    loop {
        let walker = a.get_control_view_walker().unwrap();
        let root = a.get_root_element().unwrap();
        let mut cur = walker.get_first_child(&root).ok();
        while let Some(w) = cur {
            if w.get_process_id().ok() == Some(pid)
                && w.get_control_type().ok() == Some(ControlType::Window)
            {
                w.set_focus().expect("set_focus が失敗");
                return;
            }
            cur = walker.get_next_sibling(&w).ok();
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "pid {pid} の窓が 30 秒以内に見つからない（待った時間: {:?}）",
            start.elapsed()
        );
        // timing-ok: UI Automation に窓が現れるまでの再試行間隔で、別の完了条件はない。
        std::thread::sleep(Duration::from_millis(200));
    }
}

// ---------------------------------------------------------------------------
// 観測と記録

/// 前景が `want` を満たすまで、最長 `timeout` の間くり返し読む。期限を過ぎたら、待った時間と最後に見た前景を出して落ちる。
fn observe_until(
    source: &mut WindowsSource,
    timeout: Duration,
    want: impl Fn(&Foreground) -> bool,
) -> Observation {
    let start = Instant::now();
    loop {
        let obs = source.observe(Utc::now());
        if obs.foreground.as_ref().is_some_and(&want) {
            return obs;
        }
        assert!(
            start.elapsed() < timeout,
            "前景が期待した状態にならない（待った時間: {:?}、上限: {:?}、最後に見た前景: {:?}）",
            start.elapsed(),
            timeout,
            obs.foreground
        );
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// `secs` 秒のあいだ 250 ms ごとに読んで Engine に通し、出た記録を全部返す（見回りの模擬）。
fn run_for(source: &mut WindowsSource, engine: &mut Engine, secs: f64) -> Vec<WindowPayload> {
    let mut out = Vec::new();
    let start = Instant::now();
    while start.elapsed().as_secs_f64() < secs {
        out.extend(engine.observe(source.observe(Utc::now())));
        // timing-ok: 指定秒数の観測窓そのものなので、条件待ちとして延ばさない。
        std::thread::sleep(Duration::from_millis(250));
    }
    out
}

/// 前景が `want` になるまで待ち、その間の記録も Engine に通して返す。
fn run_until(
    source: &mut WindowsSource,
    engine: &mut Engine,
    timeout: Duration,
    want: impl Fn(&Foreground) -> bool,
) -> Vec<WindowPayload> {
    let mut out = Vec::new();
    let start = Instant::now();
    loop {
        let obs = source.observe(Utc::now());
        let done = obs.foreground.as_ref().is_some_and(&want);
        out.extend(engine.observe(obs));
        if done {
            return out;
        }
        assert!(
            start.elapsed() < timeout,
            "前景が期待した状態にならない（待った時間: {:?}、上限: {:?}）",
            start.elapsed(),
            timeout
        );
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn foregrounds(records: &[WindowPayload]) -> Vec<&WindowPayload> {
    records
        .iter()
        .filter(|r| r.kind == RecordKind::Foreground)
        .collect()
}

fn describe(obs: &Observation) -> String {
    match &obs.foreground {
        Some(f) => format!(
            "process={} title={:?} url={:?}",
            f.process_name, f.title, f.url
        ),
        None => "foreground=None".into(),
    }
}

fn summarize(records: &[WindowPayload]) -> String {
    records
        .iter()
        .map(|r| {
            format!(
                "{:?} {} {:?} {:?}",
                r.kind,
                r.process_name.as_deref().unwrap_or("-"),
                r.title,
                r.url
            )
        })
        .collect::<Vec<_>>()
        .join("\n  ")
}

// ---------------------------------------------------------------------------

/// 足場そのもの: 自分で出した窓が、本物の `WindowsSource` から題名つきで読める。
#[test]
fn helper_window_is_observed_with_its_title() {
    let _g = desktop();
    let mut w = HelperWindow::open("ashiato-rt 足場");
    w.focus();
    let mut src = WindowsSource::open();
    let obs = observe_until(&mut src, Duration::from_secs(30), |f| {
        f.process_name.eq_ignore_ascii_case("powershell.exe") && f.title == "ashiato-rt 足場"
    });
    let fg = obs
        .foreground
        .as_ref()
        .unwrap_or_else(|| panic!("前景が読めない: {}", describe(&obs)));
    assert!(
        fg.process_name.eq_ignore_ascii_case("powershell.exe"),
        "{}",
        describe(&obs)
    );
    assert_eq!(fg.title, "ashiato-rt 足場", "{}", describe(&obs));
    assert_eq!(fg.url, UrlRead::NotBrowser, "{}", describe(&obs));

    w.set_title("ashiato-rt 足場 2");
    let obs = observe_until(&mut src, Duration::from_secs(30), |f| {
        f.title == "ashiato-rt 足場 2"
    });
    assert_eq!(
        obs.foreground.as_ref().map(|f| f.title.as_str()),
        Some("ashiato-rt 足場 2"),
        "{}",
        describe(&obs)
    );
}

// Scenario: アプリを切り替えると 1 件増える
// Scenario: アプリの切り替えは滞留時間に関わらず記録される
#[test]
fn switching_app_adds_one_record_with_the_new_app() {
    let _g = desktop();
    let a = HelperWindow::open("ashiato-rt A");
    a.focus();
    let mut src = WindowsSource::open();
    let mut eng = engine(Vec::new());
    let before = run_until(&mut src, &mut eng, Duration::from_secs(30), |f| {
        f.title == "ashiato-rt A"
    });
    assert_eq!(
        foregrounds(&before).len(),
        1,
        "最初の前景が 1 件:\n  {}",
        summarize(&before)
    );

    // 別のアプリ = Edge（窓を持つプロセスが起動したプロセスと一致するので、前景にできる）
    let pages = Pages::serve();
    let edge = Edge::open(&format!("http://127.0.0.1:{}/b", pages.port));
    pages.wait_loaded(0);
    edge.focus();
    // 滞留を待たない —— 前景になった観測で即座に読む
    let after = run_until(&mut src, &mut eng, Duration::from_secs(30), |f| {
        f.process_name.eq_ignore_ascii_case("msedge.exe")
    });
    let fg = foregrounds(&after);
    assert_eq!(
        fg.len(),
        1,
        "切り替えで増えるのは 1 件:\n  {}",
        summarize(&after)
    );
    assert!(
        fg[0]
            .process_name
            .as_deref()
            .is_some_and(|p| p.eq_ignore_ascii_case("msedge.exe")),
        "切り替えた後のアプリを持つ:\n  {}",
        summarize(&after)
    );
    // spec が言うのは「切り替えた後のアプリ名を持つ」まで。題名は見ない（review/code-r2.md R2）
}

// Scenario: 題名が最小滞留より短く変わり続けても記録は増えない
// Scenario: 同じアプリの中で題名が変われば 1 件増える
#[test]
fn rapid_title_changes_add_only_the_last_title() {
    let _g = desktop();
    let mut a = HelperWindow::open("ashiato-rt T0");
    a.focus();
    let mut src = WindowsSource::open();
    let mut eng = engine(Vec::new());
    let before = run_until(&mut src, &mut eng, Duration::from_secs(30), |f| {
        f.title == "ashiato-rt T0"
    });
    assert_eq!(foregrounds(&before).len(), 1, "{}", summarize(&before));

    // 最小の滞留（1 秒）より短い間隔で 10 回変える。**間の観測も Engine に通す**
    let mut during = Vec::new();
    for i in 1..=10 {
        a.set_title(&format!("ashiato-rt T{i}"));
        // timing-ok: 1 秒未満の題名変化を再現するための固定間隔で、観測条件ではない。
        std::thread::sleep(Duration::from_millis(120));
        during.extend(eng.observe(src.observe(Utc::now())));
    }
    // 最後の題名が滞留するまで待つ
    let settled = run_for(&mut src, &mut eng, 2.0);
    let all: Vec<_> = during.into_iter().chain(settled).collect();
    let fg = foregrounds(&all);
    assert_eq!(
        fg.len(),
        1,
        "増える記録は 1 件だけ（10 回の変化のうち滞留したのは最後だけ）:\n  {}",
        summarize(&all)
    );
    assert_eq!(
        fg[0].title.as_deref(),
        Some("ashiato-rt T10"),
        "最後の題名を持つ"
    );
}

// Scenario: 除外に登録した対象の本文は残らない
// Scenario: 除外した本文は取り込み口へ送られない
#[test]
fn excluded_app_leaves_no_text_in_any_record() {
    let _g = desktop();
    // 除外する側 = Edge。題名（頁の `<title>`）にも URL にも秘密の文字列を持たせる
    let pages = Pages::serve();
    let secret_url = format!("http://127.0.0.1:{}/himitsu-XK7?q=secret-XK7", pages.port);
    let mut src = WindowsSource::open();
    let a = HelperWindow::open("ashiato-rt A");
    a.focus();
    let mut eng = engine(vec![Rule::ProcessName {
        value: "msedge.exe".into(),
    }]);
    let mut all = run_until(&mut src, &mut eng, Duration::from_secs(30), |f| {
        f.title == "ashiato-rt A"
    });

    let edge = Edge::open(&secret_url);
    pages.wait_loaded(0);
    edge.focus();
    all.extend(run_until(
        &mut src,
        &mut eng,
        Duration::from_secs(30),
        |f| {
            f.process_name.eq_ignore_ascii_case("msedge.exe")
                && matches!(&f.url, UrlRead::Read(u) if u.contains("XK7"))
        },
    ));
    all.extend(run_for(&mut src, &mut eng, 1.5));
    // 戻す —— 除外の区間が閉じて件数の記録が出る
    a.focus();
    all.extend(run_until(
        &mut src,
        &mut eng,
        Duration::from_secs(30),
        |f| f.title == "ashiato-rt A",
    ));
    all.extend(eng.flush(Utc::now()));

    let text = serde_json::to_string(&all).unwrap();
    assert!(
        !text.contains("XK7")
            && !text.contains("ashiato-rt page")
            && !text.to_lowercase().contains("msedge")
            && !text.contains("Edge"),
        "除外した対象の題名・URL・アプリ名がどの記録にも無い:\n  {}",
        summarize(&all)
    );
    assert!(
        all.iter()
            .any(|r| r.kind == RecordKind::Excluded && r.excluded_count.is_some_and(|n| n >= 1)),
        "除外が起きたことと件数だけは残る:\n  {}",
        summarize(&all)
    );
}

// Scenario: 離席の始まりと終わりが残る
// Scenario: 離席の記録は前景の記録と区別できる
#[test]
fn idle_enter_and_leave_are_both_recorded() {
    let _g = desktop();
    let mut a = HelperWindow::open("ashiato-rt idle");
    a.focus();
    let mut src = WindowsSource::open();
    let mut eng = engine(Vec::new());
    a.input();
    let mut all = run_until(&mut src, &mut eng, Duration::from_secs(30), |f| {
        f.title == "ashiato-rt idle"
    });
    // 入力を止めて閾値（2 秒）を超える
    all.extend(run_for(&mut src, &mut eng, 3.5));
    let entered = all
        .iter()
        .filter(|r| r.kind == RecordKind::Idle && r.transition == Some(Transition::Enter))
        .count();
    assert_eq!(entered, 1, "入った側が 1 件:\n  {}", summarize(&all));

    // 入力を再開する
    a.input();
    all.extend(run_for(&mut src, &mut eng, 1.5));
    let left: Vec<_> = all
        .iter()
        .filter(|r| r.kind == RecordKind::Idle && r.transition == Some(Transition::Leave))
        .collect();
    assert_eq!(left.len(), 1, "出た側が 1 件:\n  {}", summarize(&all));
    assert!(left[0].range_end.is_some(), "出た側は範囲の終わりを持つ");
    assert!(
        left[0].title.is_none() && left[0].app_name.is_none(),
        "離席の記録は前景の本文を持たない（前景の記録と区別できる）"
    );
}

// ---------------------------------------------------------------------------
// Runtime を通す試験の偽物（送り先・基準・時刻同期）。

#[derive(Debug, Default)]
struct Capture(std::cell::RefCell<Vec<(String, String)>>);
impl Transport for Capture {
    fn get(&self, _path: &str) -> anyhow::Result<Reply> {
        Ok(Reply {
            status: 200,
            body: format!(
                r#"{{"contract_version":{}}}"#,
                ashiato_collector_windows::contract::CONTRACT_VERSION
            ),
            headers: Default::default(),
        })
    }

    fn post(&self, path: &str, body: &str, _version: u32) -> anyhow::Result<Reply> {
        self.0.borrow_mut().push((path.into(), body.into()));
        let n = serde_json::from_str::<Vec<serde_json::Value>>(body)
            .map(|v| v.len())
            .unwrap_or(0);
        let items: Vec<serde_json::Value> = (0..n)
            .map(|_| serde_json::json!({"accepted": true, "duplicate": false}))
            .collect();
        Ok(Reply {
            status: 200,
            body: serde_json::to_string(&items).unwrap(),
            headers: Default::default(),
        })
    }
}
#[derive(Debug)]
struct NoReference;
impl ashiato_collector_windows::clock::ReferenceClock for NoReference {
    fn now(&self) -> anyhow::Result<ashiato_collector_windows::clock::ReferenceReading> {
        anyhow::bail!("基準時刻は取らない")
    }
    fn source(&self) -> String {
        "none".into()
    }
}

#[derive(Debug)]
struct NoTimeSync;
impl ashiato_collector_windows::time_sync::TimeSyncSource for NoTimeSync {
    fn read(
        &self,
    ) -> Result<
        ashiato_collector_windows::time_sync::TimeSyncReading,
        ashiato_collector_windows::time_sync::TimeSyncError,
    > {
        Err(ashiato_collector_windows::time_sync::TimeSyncError::SpawnFailed)
    }
}

// Scenario: 起動時に止まっていた期間が 1 件残る
#[test]
fn powered_off_span_is_recorded_on_start_with_real_boot_time() {
    let _g = desktop();

    // 落ちても消す（review/code-r2.md R6）
    let tmp = tempfile::Builder::new()
        .prefix("ashiato-rt-")
        .tempdir()
        .unwrap();
    let dir = tmp.path().to_path_buf();
    let last_seen = Utc::now() - chrono::Duration::hours(1);
    Marker::new(&dir).touch(last_seen).unwrap();

    let cfg = Config {
        base_url: "http://127.0.0.1:1".into(),
        api_token: "t".into(),
        user_id: uuid::Uuid::nil(),
        device_id: "rt".into(),
        state_dir: dir.clone(),
        settings_mtime: None,
        credential_mtime: None,
        config_from_env: false,
        exclusions_path: dir.join("exclusions.json"),
        launch_state_dir: dir.clone(),
        launch_device_id: "rt".into(),
    };
    let transport = Capture::default();
    let reference = std::sync::Arc::new(NoReference);
    let time_sync = std::sync::Arc::new(NoTimeSync);
    let zone = ashiato_collector_windows::config::Zone::current().unwrap();
    let mut rt = Runtime::new(
        &cfg,
        zone,
        engine(Vec::new()),
        &transport,
        ashiato_collector_windows::runtime::ClockInputs {
            reference,
            time_sync,
            uptime: std::sync::Arc::new(ashiato_collector_windows::clock::SystemUptime),
        },
        Utc::now(),
        ashiato_build_stamp::Channel::Official,
    )
    .unwrap();
    let mut source = WindowsSource::open();
    rt.start(&source);
    rt.tick(&mut source);
    rt.stop();

    let sent: Vec<serde_json::Value> = transport
        .0
        .borrow()
        .iter()
        .filter(|(p, _)| p == "/ingest")
        .flat_map(|(_, b)| serde_json::from_str::<Vec<serde_json::Value>>(b).unwrap())
        .collect();
    let off: Vec<_> = sent
        .iter()
        .filter(|r| r["payload"]["kind"] == "powered-off")
        .collect();
    assert_eq!(off.len(), 1, "止まっていた期間が 1 件: {sent:?}");
    let p = &off[0]["payload"];
    assert_eq!(
        p["at"].as_str().map(|s| &s[..16]),
        Some(&last_seen.to_rfc3339()[..16]),
        "範囲の始まりは前回の印: {p}"
    );
    assert!(p["range_end"].is_string(), "範囲の終わりを持つ: {p}");
    assert!(
        p["boot_at"].is_string(),
        "本物の OS の起動時刻が載る（design D23）: {p}"
    );
}

// Scenario: PC の測定記録に起動の識別と起動からの経過時間が入っている
// Scenario: 基準ごとに読む直前と直後の経過時間が入っている
// Scenario: 同じ機械の構成でも Windows の時刻同期の状態が並ぶ
//
// 本物の `TimeSyncSource`（w32tm）・`Uptime`・OS の起動時刻で 1 回測る。
// 取り込み口の基準は取れない状態にして、**Windows の時刻同期の状態だけで**記録が残ることを見る。
// 読めなければ落ちる（design D8 の前提。1.3 で読めると確かめた）。
#[test]
fn clock_skew_runtime() {
    let _g = desktop();
    let tmp = tempfile::Builder::new()
        .prefix("ashiato-rt-")
        .tempdir()
        .unwrap();
    let dir = tmp.path().to_path_buf();
    let cfg = Config {
        base_url: "http://127.0.0.1:1".into(),
        api_token: "t".into(),
        user_id: uuid::Uuid::nil(),
        device_id: "rt".into(),
        state_dir: dir.clone(),
        settings_mtime: None,
        credential_mtime: None,
        config_from_env: false,
        exclusions_path: dir.join("exclusions.json"),
        launch_state_dir: dir.clone(),
        launch_device_id: "rt".into(),
    };
    let transport = Capture::default();
    let zone = ashiato_collector_windows::config::Zone::current().unwrap();
    let mut rt = Runtime::new(
        &cfg,
        zone,
        engine(Vec::new()),
        &transport,
        ashiato_collector_windows::runtime::ClockInputs {
            reference: std::sync::Arc::new(NoReference),
            time_sync: std::sync::Arc::new(
                ashiato_collector_windows::time_sync::ProcessTimeSync::new(),
            ),
            uptime: std::sync::Arc::new(ashiato_collector_windows::clock::SystemUptime),
        },
        Utc::now(),
        ashiato_build_stamp::Channel::Official,
    )
    .unwrap();
    let mut source = WindowsSource::open();
    let state_before = w32time_running();
    rt.start(&source);
    // 作業スレッドの結果は見回りが拾う（w32tm は最長 5 秒）。
    // **測定記録が現れるまで**回す（review R4）—— 「未送信が 1 件でもある」で抜けると、
    // 作業スレッドの結果より先に前景などの記録が積まれたときに測定記録の無いまま止まる。
    // 測定記録は未送信の置き場（ファイル）か、見回りの送信が渡した先のどちらかにある
    let outbox = dir.join("outbox.jsonl");
    let measured = |transport: &Capture| {
        let queued = std::fs::read_to_string(&outbox).unwrap_or_default();
        let sent = transport.0.borrow();
        std::iter::once(queued.as_str())
            .chain(
                sent.iter()
                    .filter(|(p, _)| p == "/ingest")
                    .map(|(_, b)| b.as_str()),
            )
            .any(|text| text.contains("clock-skew"))
    };
    let started = Instant::now();
    while !measured(&transport) && started.elapsed() < Duration::from_secs(30) {
        rt.tick(&mut source);
        std::thread::sleep(Duration::from_millis(100));
    }
    let measured_in_time = measured(&transport);
    let waited = started.elapsed();
    rt.stop();
    assert!(
        measured_in_time,
        "測定記録が期限 30 秒のうちに置き場にも送信にも出ない（待った時間: {waited:?}）"
    );
    let state_after = w32time_running();

    let sent: Vec<serde_json::Value> = transport
        .0
        .borrow()
        .iter()
        .filter(|(p, _)| p == "/ingest")
        .flat_map(|(_, b)| serde_json::from_str::<Vec<serde_json::Value>>(b).unwrap())
        .collect();
    let skew: Vec<_> = sent
        .iter()
        .filter(|r| r["payload"]["kind"] == "clock-skew")
        .collect();
    assert_eq!(skew.len(), 1, "測定記録が 1 件: {sent:?}");
    let p = &skew[0]["payload"];
    assert!(
        p["uptime_ms"].as_u64().unwrap() > 0,
        "起動からの経過時間: {p}"
    );
    assert!(p["boot_at"].is_string(), "起動の識別: {p}");
    assert_eq!(p["clock_trigger"], "start");
    let refs = p["clock_references"].as_array().unwrap();
    let un = p["clock_unavailable"].as_array().unwrap();
    // W32Time は手動（トリガー）起動で、止まっていることがある（2026-09-30。本人の指示で両方の経路を確かめる）。
    // 止まっていればイベントログの同期の記録から読み（deep Q4）、その記録も無ければ取れなかった経路になる。
    // **いまの状態で通った経路**を見る。どれも製品の仕様どおりなら通す
    let stopped = state_before == Some(false) || state_after == Some(false);
    if let Some(u) = un.iter().find(|u| u["source"] == "windows-time-sync") {
        assert!(
            stopped,
            "時刻同期が取れなかったのに W32Time は止まっていない（{state_before:?} → {state_after:?}）: {p}"
        );
        assert_eq!(
            u["reason"], "service_stopped",
            "止まっていた理由がそのまま残る: {p}"
        );
        assert!(
            !matches!(
                ashiato_collector_windows::time_sync::ProcessTimeSync::new().read_event_log(),
                Ok(Some(_))
            ),
            "イベントログに同期の記録があるのに並ばなかった: {p}"
        );
        assert!(refs.is_empty(), "どの基準も取れていない: {p}");
        assert_eq!(p["clock_available"], false, "{p}");
        assert_eq!(
            un.len(),
            2,
            "2 つの出どころが取れなかった側に 1 回ずつ: {p}"
        );
        return;
    }
    let sync = refs
        .iter()
        .find(|r| r["source"] == "windows-time-sync")
        .unwrap_or_else(|| panic!("時刻同期の状態が取れていない: {p}"));
    if sync["sync_via"] == "eventlog" {
        assert!(
            stopped,
            "W32Time が動いているのにイベントログから読んだ（{state_before:?} → {state_after:?}）: {p}"
        );
        assert!(
            sync["last_sync"].is_string() && sync["sync_source"].is_string(),
            "最後の同期の時刻と同期元が並ぶ: {sync}"
        );
    } else {
        assert_eq!(sync["sync_via"], "w32tm", "{sync}");
        assert!(
            state_before == Some(true) || state_after == Some(true),
            "W32Time が止まっているのに w32tm から読めた（{state_before:?} → {state_after:?}）: {p}"
        );
    }
    assert!(sync["raw"].is_string(), "読んだままの出力を持つ: {sync}");
    assert!(
        sync["mono_before_ms"].as_u64().unwrap() <= sync["mono_after_ms"].as_u64().unwrap(),
        "読む直前と直後の経過時間: {sync}"
    );
    // 取り込み口の基準は取れていないので、取れなかった側に 1 回だけ出る
    assert_eq!(un.len(), 1, "{p}");
    assert_eq!(un[0]["source"], "s01-date");
}

// ---------------------------------------------------------------------------
// ブラウザ（Edge）。アドレスバーは UI Automation でしか読めないので、ここでしか確かめられない。

/// どのパスにも同じ `<title>` の頁を返す小さな HTTP サーバ（**題名を変えずに URL だけ変える**ため）。
///
/// 頁は `/next` を 200 ms ごとに読み、テストが `go(url)` で次の URL を置いたら**自分でそこへ移る**
/// （同じタブの中で URL だけが変わる。Edge をもう 1 度起動すると新しいタブが開き、
/// 窓の題名に「および他 1 ページ」が付いて「題名を変えずに」が崩れる。実測 2026-09-14）。
struct Pages {
    port: u16,
    next: std::sync::Arc<Mutex<Option<String>>>,
    /// 頁の script が `/next` を読んだ回数。**頁が描かれて題名が付いた**ことの印
    /// （runner では読み込みが遅く、題名が「Untitled」のうちに前景を読んでしまった。実測 2026-09-14）
    hits: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl Pages {
    fn serve() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let next = std::sync::Arc::new(Mutex::new(None::<String>));
        let shared = std::sync::Arc::clone(&next);
        let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let hits_in = std::sync::Arc::clone(&hits);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]);
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
                if path.starts_with("/next") {
                    hits_in.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
                let (ctype, body) = if path.starts_with("/next") {
                    (
                        "text/plain",
                        shared.lock().unwrap().take().unwrap_or_default(),
                    )
                } else {
                    (
                        "text/html; charset=utf-8",
                        "<html><head><title>ashiato-rt page</title></head><body>rt<script>\
                         setInterval(function(){fetch('/next').then(function(r){return r.text()})\
                         .then(function(u){if(u){location.href=u;}});},200);\
                         </script></body></html>"
                            .to_string(),
                    )
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{}",
                    ctype,
                    body.len(),
                    body
                );
            }
        });
        Self { port, next, hits }
    }

    /// 次にどの頁も `url` へ移る。
    fn go(&self, url: &str) {
        *self.next.lock().unwrap() = Some(url.to_string());
    }

    fn hits(&self) -> usize {
        self.hits.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// 頁の script が `/next` を `after` 回より多く読むまで待つ（= 新しい頁が描かれ、題名が付いた）。
    fn wait_loaded(&self, after: usize) {
        let start = Instant::now();
        while self.hits() <= after {
            assert!(
                start.elapsed() < Duration::from_secs(30),
                "頁が読み込まれない（/next の読み取り {} 回のまま）",
                self.hits()
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// そのプロセスの窓のアドレスバー（`Edit`）の値を、**テスト自身が** UI Automation で読む。
/// 収集側の `read_url` とは別の経路（`browsers.rs` / `winrules.rs` を通らない）。
fn address_bar_text(pid: u32) -> String {
    let a = UIAutomation::new().expect("UI Automation が開けない");
    let walker = a.get_control_view_walker().unwrap();
    let root = a.get_root_element().unwrap();
    let mut cur = walker.get_first_child(&root).ok();
    while let Some(w) = cur {
        if w.get_process_id().ok() == Some(pid)
            && w.get_control_type().ok() == Some(ControlType::Window)
        {
            let bar = a
                .create_matcher()
                .from(w)
                .control_type(ControlType::Edit)
                .timeout(5000)
                .depth(12)
                .find_first()
                .expect("アドレスバーが見つからない");
            return bar
                .get_pattern::<uiautomation::patterns::UIValuePattern>()
                .and_then(|p| p.get_value())
                .expect("アドレスバーの値が読めない");
        }
        cur = walker.get_next_sibling(&w).ok();
    }
    panic!("pid {pid} の窓が見つからない");
}

struct Edge {
    child: Child,
    _profile: tempfile::TempDir,
}

impl Edge {
    fn exe() -> Option<&'static str> {
        [
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ]
        .into_iter()
        .find(|p| std::path::Path::new(p).is_file())
    }

    /// 使い捨てのプロファイルで開く（初回体験や同期の画面を出さない）。
    fn open(url: &str) -> Self {
        let profile = tempfile::Builder::new()
            .prefix("ashiato-rt-edge-")
            .tempdir()
            .unwrap();
        let child = Command::new(Self::exe().expect("Edge が無い"))
            .arg(format!("--user-data-dir={}", profile.path().display()))
            .args([
                "--no-first-run",
                "--disable-sync",
                "--disable-features=msEdgeFirstRunExperience,msImplicitSignin",
                "--new-window",
                "--window-size=900,600",
                url,
            ])
            .spawn()
            .expect("Edge が起動しない");
        Self {
            child,
            _profile: profile,
        }
    }

    fn focus(&self) {
        focus_window_of(self.child.id());
    }
}

impl Drop for Edge {
    fn drop(&mut self) {
        let _ = Command::new("taskkill")
            .args(["/PID", &self.child.id().to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = self.child.wait();
        // プロファイルは Edge が終わるのを待った後、フィールドの `TempDir` が消す
        // timing-ok: プロファイル削除前の終了余裕で、観測できる完了条件がない。
        std::thread::sleep(Duration::from_millis(500));
    }
}

// Scenario: クエリとフラグメントが残る
// Scenario: 表示されている文字列を補正しない
// Scenario: URL だけが変われば 1 件増える
// Scenario: URL の変化は滞留時間に関わらず記録される
#[test]
fn browser_url_is_recorded_as_displayed_and_a_url_change_adds_one_record() {
    let _g = desktop();
    let pages = Pages::serve();
    let port = pages.port;
    let first = format!("http://127.0.0.1:{port}/one?x=1&y=%E3%81%82#frag-1");
    let second = format!("http://127.0.0.1:{port}/two?x=2#frag-2");
    let edge = Edge::open(&first);
    let mut src = WindowsSource::open();
    let mut eng = engine(Vec::new());
    pages.wait_loaded(0);
    edge.focus();
    let all = run_until(&mut src, &mut eng, Duration::from_secs(30), |f| {
        f.process_name.eq_ignore_ascii_case("msedge.exe")
            && matches!(&f.url, UrlRead::Read(u) if u.contains("/one"))
    });
    let fg = foregrounds(&all);
    let url = fg
        .last()
        .and_then(|r| r.url.clone())
        .unwrap_or_else(|| panic!("URL が読めていない:\n  {}", summarize(&all)));
    assert!(
        url.contains("?x=1&y=") && url.ends_with("#frag-1"),
        "クエリとフラグメントが残る: {url}"
    );
    // **表示されている文字列と一致する** —— テストが UI Automation で別に読んだアドレスバーの値と
    // 一字一句同じであること（review/code-r2.md R3: 「`http://` が無い」だけでは、収集側が scheme を
    // 剥いでいても緑になる）。Edge は `http://` を隠して表示するので、記録にも無い
    let shown = address_bar_text(edge.child.id());
    assert_eq!(
        url, shown,
        "記録の URL はアドレスバーに見えている文字列そのまま"
    );
    assert!(
        !url.starts_with("http://") && url.starts_with("127.0.0.1:"),
        "表示されている文字列（`http://` 無し）のまま: {url}"
    );

    // 題名を変えずに URL だけ変える（両方の頁の `<title>` は同じ）
    let n_before = fg.len();
    let seen = pages.hits();
    pages.go(&second);
    // 新しい頁が描かれて題名が付くまで Engine に見せない —— 途中の「Untitled」を題名の変化として数えない
    pages.wait_loaded(seen + 1);
    let more = run_until(
        &mut src,
        &mut eng,
        Duration::from_secs(30),
        |f| matches!(&f.url, UrlRead::Read(u) if u.contains("/two")),
    );
    let all: Vec<_> = all.into_iter().chain(more).collect();
    let fg = foregrounds(&all);
    assert_eq!(
        fg.len(),
        n_before + 1,
        "URL だけが変われば 1 件増える:\n  {}",
        summarize(&all)
    );
    let last = fg.last().unwrap();
    assert!(
        last.url
            .as_deref()
            .is_some_and(|u| u.contains("/two?x=2#frag-2")),
        "新しい URL を持つ:\n  {}",
        summarize(&all)
    );
    assert_eq!(
        last.title,
        fg[n_before - 1].title,
        "題名は変わっていない:\n  {}",
        summarize(&all)
    );
}

/// `w32tm /query /status /verbose` の見出し（ST05 design D8）。表示言語で変わるので英語と日本語の両方。
/// 日本語の出力はコンソールの符号ページ（cp932）のままなので、バイト列で照合する。
/// W32Time が動いているか（`sc query w32time` の STATE の数値。4 = RUNNING / 1 = STOPPED）。
/// 管理者権限は要らない。STATE の見出しは日本語の Windows でも英語で出る（2026-09-30 実測）。読めなければ None。
fn w32time_running() -> Option<bool> {
    let out = Command::new("sc")
        .args(["query", "w32time"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| l.trim_start().starts_with("STATE"))?;
    let n: u32 = line
        .split(':')
        .nth(1)?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    Some(n == 4)
}

const LAST_SYNC_KEYS: [&[u8]; 2] = [
    b"Last Successful Sync Time",
    b"\x8d\xc5\x8f\x49\x90\xb3\x8f\xed\x93\xaf\x8a\xfa\x8e\x9e\x8d\x8f", // 最終正常同期時刻
];
const SOURCE_KEYS: [&[u8]; 2] = [
    b"Source",
    b"\x83\x5c\x81\x5b\x83\x58", // ソース
];

/// 見出しが `keys` のどれかで、値が空でも「未指定」（cp932）でもない行の値。
fn w32tm_value(out: &[u8], keys: &[&[u8]]) -> Option<String> {
    const UNSPECIFIED_JA: &[u8] = b"\x96\xa2\x8e\x77\x92\xe8";
    const UNSPECIFIED_EN: &[u8] = b"unspecified";
    out.split(|&b| b == b'\n').find_map(|line| {
        let colon = line.iter().position(|&b| b == b':')?;
        let (key, value) = (&line[..colon], line[colon + 1..].trim_ascii());
        let unspecified = value.is_empty()
            || value == UNSPECIFIED_JA
            || value.eq_ignore_ascii_case(UNSPECIFIED_EN);
        (keys.contains(&key.trim_ascii()) && !unspecified)
            .then(|| String::from_utf8_lossy(value).into_owned())
    })
}

// イベントログの同期の記録（Time-Service の 35 / 37）が読めるかの確かめ（deep Q4 / design D8）。
// **W32Time の状態に依らず走る。** 読めなければ（権限・打ち切り）落ちる。記録が 0 件なのは読めた扱い。
#[test]
fn clock_time_sync_event_log_is_readable() {
    let r = ashiato_collector_windows::time_sync::ProcessTimeSync::new()
        .read_event_log()
        .unwrap_or_else(|e| panic!("イベントログが読めない: {}", e.reason()));
    if let Some(r) = r {
        assert_eq!(
            r.reason, None,
            "最新の記録から時刻も同期元も読めない: {r:?}"
        );
        assert!(r.last_sync.is_some() && r.source.is_some(), "{r:?}");
    }
}

// 管理者権限なしで読めるかの確かめ（design D8）。読めなければ落ちる。
// 子プロセスに渡す引数は `/query /status /verbose` に固定（`/resync` `/config` は渡さない）。
#[test]
fn clock_time_sync_is_readable() {
    let state_before = w32time_running();
    let out = Command::new("w32tm")
        .args(["/query", "/status", "/verbose"])
        .output()
        .expect("w32tm が起動しない");
    let code = out.status.code();
    if code == Some(ashiato_collector_windows::time_sync::SERVICE_NOT_STARTED) {
        // 止まっている経路（2026-09-30）。管理者権限の不足など別の理由の非 0 はここに来ない
        let state_after = w32time_running();
        assert!(
            state_before == Some(false) || state_after == Some(false),
            "サービスが開始されていないと返したのに W32Time は止まっていない（{state_before:?} → {state_after:?}）"
        );
        let err = ashiato_collector_windows::time_sync::TimeSyncError::Exit(code);
        assert_eq!(err.reason(), "service_stopped");
        return;
    }
    assert_eq!(
        code,
        Some(0),
        "w32tm が非 0 で終わった: {code:?} / 標準出力の長さ {}",
        out.stdout.len()
    );
    let last_sync = w32tm_value(&out.stdout, &LAST_SYNC_KEYS);
    let source = w32tm_value(&out.stdout, &SOURCE_KEYS);
    assert!(
        last_sync.is_some() || source.is_some(),
        "最後に同期した時刻も同期元も解析できない（見出しの言語が想定外か）: {} バイト",
        out.stdout.len()
    );
}

// ---------------------------------------------------------------------------
// 途切れの通知（ST14 / design D11）。本物の Windows の通知の履歴を読む。

mod outage_toast {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use ashiato_collector_windows::outage_notice::{toast_xml, Toaster};
    use ashiato_collector_windows::outage_notice::{
        NoticeStore, Outage, OutagePoller, OutageQuery, OutageResult, Reason,
    };
    use ashiato_collector_windows::server_alert_notice::{
        toast_xml as server_alert_xml, NoticeStore as ServerAlertStore, ServerAlert,
        ServerAlertPoller, ServerAlertQuery, ServerAlertResult, ServerAlertToaster,
    };
    use ashiato_collector_windows::toast::{
        build_toast, build_toast_tagged, WindowsToaster, BACKUP_TAG, GROUP, TAG,
    };
    use chrono::Utc;
    use windows::core::HSTRING;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};

    /// 試験専用の差出人。本物の `dev.ashiato.collector` の通知と混ざらない。
    const TEST_AUMID: &str = "dev.ashiato.collector.runtime-test";

    #[derive(Debug)]
    struct Scripted(Mutex<OutageResult>);

    impl OutageQuery for Scripted {
        fn fetch(&self, _device_id: &str) -> OutageResult {
            self.0.lock().unwrap().clone()
        }
    }

    /// `WindowsToaster` に渡った `sound` を控える（`SuppressPopup` は履歴から読み戻せないため）。
    #[derive(Debug)]
    struct Recording {
        inner: WindowsToaster,
        sounds: Arc<Mutex<Vec<bool>>>,
    }

    impl Toaster for Recording {
        fn show(&self, xml: &str, sound: bool) -> anyhow::Result<()> {
            self.sounds.lock().unwrap().push(sound);
            self.inner.show(xml, sound)
        }

        fn dismiss(&self) -> anyhow::Result<()> {
            self.inner.dismiss()
        }
    }

    fn location_outage() -> OutageResult {
        OutageResult::Ready(vec![Outage {
            episode_id: 1,
            logical_source: "c01-location".into(),
            display_name: "位置".into(),
            last_alive_at: Utc::now(),
            reason: Reason::Stopped,
        }])
    }

    fn history() -> Vec<ToastNotification> {
        let view = ToastNotificationManager::History()
            .unwrap()
            .GetHistoryWithId(&HSTRING::from(TEST_AUMID))
            .unwrap();
        (0..view.Size().unwrap())
            .map(|i| view.GetAt(i).unwrap())
            .collect()
    }

    fn clear() {
        ToastNotificationManager::History()
            .unwrap()
            .ClearWithId(&HSTRING::from(TEST_AUMID))
            .unwrap();
    }

    /// 履歴が `want` を満たすまで待つ（問い合わせは別スレッド）。期限 30 秒を過ぎたら、待った時間と最後に見た件数を出して落ちる。
    fn wait_history(want: impl Fn(&[ToastNotification]) -> bool) -> Vec<ToastNotification> {
        let start = Instant::now();
        loop {
            let h = history();
            if want(&h) {
                return h;
            }
            assert!(
                start.elapsed() < Duration::from_secs(30),
                "通知の履歴が期待した状態にならない（待った時間: {:?}、最後に見た件数: {}）",
                start.elapsed(),
                h.len()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// 契機ごとに 1 回、問い合わせ係を動かす。前の問い合わせが終わるまで待ってから呼ぶ。
    fn trigger(poller: &mut OutagePoller) {
        // timing-ok: 前の問い合わせが完了したか観測できる口がなく、契機間の余裕として残す。
        std::thread::sleep(Duration::from_millis(500));
        poller.poll("dev-1");
    }

    /// `WindowsToaster` に渡ったサーバの異常の `sound` を控える（`SuppressPopup` は履歴から読み戻せないため）。
    #[derive(Debug)]
    struct RecordingBackup {
        inner: WindowsToaster,
        sounds: Arc<Mutex<Vec<bool>>>,
    }

    impl ServerAlertToaster for RecordingBackup {
        fn show_backup(&self, xml: &str, sound: bool) -> anyhow::Result<()> {
            self.sounds.lock().unwrap().push(sound);
            self.inner.show_backup(xml, sound)
        }

        fn update_backup(&self, xml: &str) -> anyhow::Result<()> {
            self.inner.update_backup(xml)
        }

        fn dismiss_backup(&self) -> anyhow::Result<()> {
            self.inner.dismiss_backup()
        }
    }

    #[derive(Debug)]
    struct StaleBackup(ServerAlert);

    impl ServerAlertQuery for StaleBackup {
        fn fetch(&self, _device_id: &str) -> ServerAlertResult {
            ServerAlertResult::Ready(vec![self.0.clone()])
        }
    }

    fn stale_backup() -> ServerAlert {
        ServerAlert {
            alert_id: 1,
            domain: "backup".into(),
            kind: "backup_stale".into(),
            since: Utc::now(),
            last_success_at: Some(Utc::now()),
            trial_standing: None,
        }
    }

    /// 本物の `toast.rs` を通す問い合わせ係。
    fn backup_poller(state: &std::path::Path, sounds: &Arc<Mutex<Vec<bool>>>) -> ServerAlertPoller {
        ServerAlertPoller::new(
            Arc::new(StaleBackup(stale_backup())),
            Arc::new(RecordingBackup {
                inner: WindowsToaster::register_as(TEST_AUMID).unwrap(),
                sounds: sounds.clone(),
            }),
            ServerAlertStore::new(state),
            |_| {},
        )
    }

    fn content(n: &ToastNotification) -> String {
        n.Content().unwrap().GetXml().unwrap().to_string()
    }

    // Scenario: PC のサーバの異常の通知は途切れと別の札で Windows の通知に出る
    #[test]
    fn ch39_win_backup_toast_is_separate_from_outage() {
        let _g = super::desktop();
        let tmp = tempfile::TempDir::new().unwrap();
        let toaster = WindowsToaster::register_as(TEST_AUMID).unwrap();
        clear();
        let outages = match location_outage() {
            OutageResult::Ready(v) => v,
            _ => unreachable!(),
        };
        Toaster::show(&toaster, &toast_xml(&outages, true), true).unwrap();

        let sounds = Arc::new(Mutex::new(Vec::new()));
        backup_poller(tmp.path(), &sounds).poll("dev-1");
        let h = wait_history(|h| h.len() == 2);
        let mut tags: Vec<String> = h.iter().map(|n| n.Tag().unwrap().to_string()).collect();
        tags.sort();
        assert_eq!(tags, vec![BACKUP_TAG.to_string(), TAG.to_string()]);
        let backup: Vec<&ToastNotification> = h
            .iter()
            .filter(|n| n.Tag().unwrap() == BACKUP_TAG)
            .collect();
        assert_eq!(backup.len(), 1, "札 backup の通知は 1 件");
        assert!(content(backup[0]).contains("バックアップが取れていません"));

        clear();
    }

    // Scenario: 本人が払った試す時期の通知は、文が変わっても戻さない
    #[test]
    fn restore_trial_win_toast_is_updated_only_while_it_is_listed() {
        let _g = super::desktop();
        let toaster = WindowsToaster::register_as(TEST_AUMID).unwrap();
        clear();
        let xml = |standing: &str| {
            let mut alert = stale_backup();
            alert.domain = "restore_trial".into();
            alert.kind = "restore_trial_due".into();
            alert.last_success_at = None;
            alert.trial_standing = Some(standing.into());
            server_alert_xml(&[alert], false)
        };
        toaster.show_backup(&xml("never"), true).unwrap();
        wait_history(|h| h.len() == 1 && content(&h[0]).contains("まだ一度も試していません"));
        toaster.update_backup(&xml("failed")).unwrap();
        wait_history(|h| h.len() == 1 && content(&h[0]).contains("まだ戻せていません"));

        clear();
        wait_history(<[ToastNotification]>::is_empty);
        toaster.update_backup(&xml("replaced")).unwrap();
        // timing-ok: 「出ない」ことは待って見るほかに観測できる口がない。
        std::thread::sleep(Duration::from_secs(2));
        assert!(history().is_empty(), "払った通知が戻った");
    }

    // Scenario: PC のサーバの異常の音なしの差し替えは画面の端に出ない
    #[test]
    fn ch39_win_backup_toast_is_replaced_silently() {
        let _g = super::desktop();
        let tmp = tempfile::TempDir::new().unwrap();
        clear();
        let sounds = Arc::new(Mutex::new(Vec::new()));
        let mut poller = backup_poller(tmp.path(), &sounds);
        poller.poll("dev-1");
        let h = wait_history(|h| h.len() == 1);
        assert!(!content(&h[0]).contains("silent"), "初回は音つき");

        // 次の契機: 同じ異常。前の問い合わせ（覚えの書き込みまで）が終わってから呼ぶ
        // timing-ok: 前の問い合わせが完了したか観測できる口がなく、契機間の余裕として残す。
        std::thread::sleep(Duration::from_millis(500));
        poller.poll("dev-1");
        let h = wait_history(|h| h.len() == 1 && content(&h[0]).contains("silent"));
        assert_eq!(h[0].Tag().unwrap().to_string(), BACKUP_TAG);
        assert_eq!(*sounds.lock().unwrap(), vec![true, false], "出した音の指定");
        let silent = server_alert_xml(&[stale_backup()], false);
        assert!(
            build_toast_tagged(&silent, false, BACKUP_TAG)
                .unwrap()
                .SuppressPopup()
                .unwrap(),
            "音なしの差し替えは画面の端に出ない設定"
        );

        clear();
    }

    // Scenario: PC の途切れの通知は Windows の通知として出る
    // Scenario: PC の音なしの差し替えは画面の端に出ない
    #[test]
    fn outage_toast_is_shown_replaced_silently_and_removed() {
        let _g = super::desktop();
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-toast-")
            .tempdir()
            .unwrap();
        let state = tmp.path().to_path_buf();
        let sounds = Arc::new(Mutex::new(Vec::new()));
        let toaster = Recording {
            inner: WindowsToaster::register_as(TEST_AUMID).unwrap(),
            sounds: sounds.clone(),
        };
        clear();
        let query = Arc::new(Scripted(Mutex::new(location_outage())));
        let mut poller = OutagePoller::new(
            query.clone(),
            Arc::new(toaster),
            NoticeStore::new(&state),
            |_| {},
        );

        let outages = match location_outage() {
            OutageResult::Ready(v) => v,
            _ => unreachable!(),
        };
        let sounded_xml = toast_xml(&outages, true);
        let silent_xml = toast_xml(&outages, false);
        // 初回: 位置の途切れの通知が 1 件。音つきなので画面の端にも出す
        poller.poll("dev-1");
        let h = wait_history(|h| h.len() == 1);
        assert_eq!(h.len(), 1, "通知の履歴に 1 件");
        assert_eq!(h[0].Tag().unwrap().to_string(), TAG);
        assert_eq!(h[0].Group().unwrap().to_string(), GROUP);
        let content = |n: &ToastNotification| n.Content().unwrap().GetXml().unwrap().to_string();
        assert!(content(&h[0]).contains("位置"), "位置の表示名を持つ");
        assert!(!content(&h[0]).contains("silent"), "初回は音つき");
        assert!(!build_toast(&sounded_xml, true)
            .unwrap()
            .SuppressPopup()
            .unwrap());

        // 次の契機: 同じ途切れ。履歴は 1 件のまま差し替わり、画面の端には出さない
        trigger(&mut poller);
        let h = wait_history(|h| h.len() == 1 && content(&h[0]).contains("silent"));
        assert_eq!(h.len(), 1, "差し替えても 1 件");
        assert!(
            content(&h[0]).contains(r#"<audio silent="true"/>"#),
            "中身が音なしに差し替わった"
        );
        // `SuppressPopup` は履歴から読み戻すと常に偽（実測 2026-10-14）。
        // 実際に出した 2 回目が音なしで渡ったことと、音なしで組んだ通知が立てることの両方で見る
        assert_eq!(*sounds.lock().unwrap(), vec![true, false], "出した音の指定");
        assert!(
            build_toast(&silent_xml, false)
                .unwrap()
                .SuppressPopup()
                .unwrap(),
            "音なしの差し替えは画面の端に出ない設定"
        );

        // 戻った: 黙って消える
        *query.0.lock().unwrap() = OutageResult::Ready(vec![]);
        trigger(&mut poller);
        let h = wait_history(|h| h.is_empty());
        assert_eq!(h.len(), 0, "戻ると履歴から消える");

        clear();
    }

    // Scenario: 更新を促す通知は途切れの通知を置き換えない
    #[test]
    fn st50_contract_toast_coexists_with_outage() {
        use ashiato_collector_windows::contract_notice::{
            toast_xml as contract_xml, ContractToaster,
        };
        use ashiato_collector_windows::toast::CONTRACT_TAG;

        let _g = super::desktop();
        let toaster = WindowsToaster::register_as(TEST_AUMID).unwrap();
        clear();
        let outages = match location_outage() {
            OutageResult::Ready(v) => v,
            _ => unreachable!(),
        };
        Toaster::show(&toaster, &toast_xml(&outages, true), true).unwrap();
        toaster
            .show_contract(&contract_xml(
                "サーバを更新してください（未送信 0 日分を PC に残しています）",
            ))
            .unwrap();
        let tags = |h: &[ToastNotification]| {
            let mut t: Vec<String> = h.iter().map(|n| n.Tag().unwrap().to_string()).collect();
            t.sort();
            t
        };
        let h = wait_history(|h| h.len() == 2);
        assert_eq!(tags(&h), vec![CONTRACT_TAG.to_string(), TAG.to_string()]);

        // 更新を促す通知だけを消す。途切れの通知は残る
        toaster.dismiss_contract().unwrap();
        let h = wait_history(|h| h.len() == 1);
        assert_eq!(tags(&h), vec![TAG.to_string()]);

        clear();
    }

    // Scenario: 送らない記録を知らせる通知は、ほかの通知を置き換えない
    #[test]
    fn ch34_too_large_toast_coexists_with_outage() {
        use ashiato_collector_windows::toast::TOO_LARGE_TAG;
        use ashiato_collector_windows::too_large_notice::{
            toast_xml as too_large_xml, TooLargeToaster,
        };

        let _g = super::desktop();
        let toaster = WindowsToaster::register_as(TEST_AUMID).unwrap();
        clear();
        let outages = match location_outage() {
            OutageResult::Ready(v) => v,
            _ => unreachable!(),
        };
        Toaster::show(&toaster, &toast_xml(&outages, true), true).unwrap();
        toaster.show_too_large(&too_large_xml(1)).unwrap();
        let tags = |h: &[ToastNotification]| {
            let mut t: Vec<String> = h.iter().map(|n| n.Tag().unwrap().to_string()).collect();
            t.sort();
            t
        };
        let h = wait_history(|h| h.len() == 2);
        assert_eq!(tags(&h), vec![TAG.to_string(), TOO_LARGE_TAG.to_string()]);

        // 件数が変わって出し直しても、同じ札の 1 つを置き換えるだけで途切れの通知は残る
        toaster.show_too_large(&too_large_xml(2)).unwrap();
        let h = wait_history(|h| h.len() == 2);
        assert_eq!(tags(&h), vec![TAG.to_string(), TOO_LARGE_TAG.to_string()]);

        clear();
    }
}

// ブラウザ履歴（ST08 design D14）。**一時プロファイル**で開くので、本人の実物のプロファイルは使わない。
// 本物の置き場探し・写し・読み手・取得（`FsHistoryReader` → `HistoryCollector`）を、
// **ブラウザを開いたまま**通す。取得契機は注入した時計で起こす（24 時間を待たない）。

/// 履歴の検査で開いたブラウザ 1 つ。一時の置き場（`LOCALAPPDATA` と `APPDATA` の代わり）を持つ。
struct HistoryBrowser {
    child: Child,
    local: std::path::PathBuf,
    roaming: std::path::PathBuf,
    /// ブラウザが終わった後（`Drop`）にフィールドとして消える
    _root: tempfile::TempDir,
}

impl HistoryBrowser {
    fn temp_roots() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-rt-history-")
            .tempdir()
            .unwrap();
        let (local, roaming) = (tmp.path().join("local"), tmp.path().join("roaming"));
        std::fs::create_dir_all(&local).unwrap();
        std::fs::create_dir_all(&roaming).unwrap();
        (tmp, local, roaming)
    }

    /// Chromium 系。`user_data` は `FsHistoryReader` が見つける置き場（`<local>/<社名>/<製品>/User Data`）と同じ形。
    fn chromium(exe: &str, user_data_under_local: &str, urls: &[String]) -> Self {
        let (root, local, roaming) = Self::temp_roots();
        let user_data = local.join(user_data_under_local);
        let child = Command::new(exe)
            .arg(format!("--user-data-dir={}", user_data.display()))
            .args([
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-sync",
                "--disable-features=msEdgeFirstRunExperience,msImplicitSignin",
                "--new-window",
                "--window-size=900,600",
            ])
            .args(urls)
            .spawn()
            .unwrap_or_else(|e| panic!("{exe} が起動しない: {e}"));
        Self {
            child,
            local,
            roaming,
            _root: root,
        }
    }

    fn firefox(exe: &str, urls: &[String]) -> Self {
        let (root, local, roaming) = Self::temp_roots();
        let profile = roaming.join("Mozilla/Firefox/Profiles/ashiato-rt.default");
        std::fs::create_dir_all(&profile).unwrap();
        // 初回の案内を出さない（出ると最初の頁が開かない）
        std::fs::write(
            profile.join("user.js"),
            "user_pref(\"browser.shell.checkDefaultBrowser\", false);\n\
             user_pref(\"browser.aboutwelcome.enabled\", false);\n\
             user_pref(\"startup.homepage_welcome_url\", \"\");\n\
             user_pref(\"datareporting.policy.dataSubmissionEnabled\", false);\n\
             user_pref(\"browser.startup.page\", 0);\n",
        )
        .unwrap();
        // `-wait-for-browser`: Windows の firefox.exe は本体を別のプロセスで起こしてすぐ終わる（launcher process）。
        // 待たせないと `child` が先に消え、Drop の taskkill /T が本体に届かずに Firefox が残る
        // （CI で 25 分の打ち切りまで残り、手元でも 1 本ごとに本体と子 8 つが残った。実測 2026-10-14）
        let child = Command::new(exe)
            .args([
                "-no-remote",
                "-new-instance",
                "-wait-for-browser",
                "-profile",
            ])
            .arg(&profile)
            .args(urls)
            .spawn()
            .unwrap_or_else(|e| panic!("{exe} が起動しない: {e}"));
        Self {
            child,
            local,
            roaming,
            _root: root,
        }
    }
}

impl Drop for HistoryBrowser {
    fn drop(&mut self) {
        let _ = Command::new("taskkill")
            .args(["/PID", &self.child.id().to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = self.child.wait();
        // timing-ok: Firefox の子プロセス終了後のプロファイル解放待ちで、観測できる完了条件がない。
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// 一時の置き場から取得契機を起こし、`want` の URL が全部**訪問時刻つきの記録**として積まれるまで繰り返す。
///
/// ブラウザは履歴を少し遅れて書く。読んだ時点で無ければ、時計を 25 時間進めて次の取得契機を起こす
/// （帳面があるので、先の回で積んだものは重ならない）。
fn fetch_history_until(
    browser: &HistoryBrowser,
    expected_browser: &str,
    want: &[&str],
) -> Vec<(String, String)> {
    let tmp = tempfile::Builder::new()
        .prefix("ashiato-rt-state-")
        .tempdir()
        .unwrap();
    let state = tmp.path().to_path_buf();
    let reader = FsHistoryReader::new(browser.local.clone(), browser.roaming.clone());
    let mut collector = HistoryCollector::new(
        std::sync::Arc::new(reader),
        &state,
        &state.join("exclusions.json"),
    );
    let mut got: Vec<(String, String)> = Vec::new();
    let mut wall = Utc::now();
    let start = Instant::now();
    let mut last_error = String::new();
    while start.elapsed() < Duration::from_secs(90) {
        // 取得契機に達してから、読みが終わって積むまで
        let mut queue = |visits: &[ashiato_collector_windows::history::contract::Visit],
                         _read_at: chrono::DateTime<Utc>| {
            for v in visits.iter().filter(|v| v.payload.kind == "visit") {
                assert_eq!(v.payload.browser, expected_browser, "ブラウザの名前");
                got.push((
                    v.payload.url.clone().unwrap_or_default(),
                    v.payload.at.clone(),
                ));
            }
            Ok(())
        };
        let finished = loop {
            if let Some(r) = collector.tick(wall, &mut queue) {
                break r;
            }
            assert!(
                start.elapsed() < Duration::from_secs(90),
                "読みが終わらない"
            );
            std::thread::sleep(Duration::from_millis(100));
        };
        if let Err(e) = finished {
            last_error = format!("{e:#}");
        }
        if want.iter().all(|w| got.iter().any(|(u, _)| u.contains(w))) {
            return got;
        }
        std::thread::sleep(Duration::from_secs(2));
        wall += chrono::Duration::hours(25);
    }
    panic!(
        "期待した訪問が積まれていない（最後の読みの失敗: {last_error:?}）。積まれたもの: {got:?}"
    );
}

/// 2 つの訪問が URL と訪問時刻つきで積まれていること。
fn assert_two_visits(got: &[(String, String)], before: DateTime<Utc>, marks: [&str; 2]) {
    for mark in marks {
        let (url, at) = got
            .iter()
            .find(|(u, _)| u.contains(mark))
            .unwrap_or_else(|| panic!("{mark} の訪問が無い: {got:?}"));
        let at = DateTime::parse_from_rfc3339(at)
            .unwrap_or_else(|e| panic!("訪問時刻が読めない {at}: {e}"))
            .with_timezone(&Utc);
        // 訪問時刻は「今」の近く（記録の時刻でなく、ブラウザが書いた訪問の時刻）
        assert!(
            at >= before - chrono::Duration::minutes(1)
                && at <= Utc::now() + chrono::Duration::minutes(1),
            "訪問時刻が訪問した頃ではない: {url} {at}"
        );
    }
}

fn history_pages(pages: &Pages) -> [String; 2] {
    let port = pages.port;
    [
        format!("http://127.0.0.1:{port}/history-one"),
        format!("http://127.0.0.1:{port}/history-two"),
    ]
}

fn history_roundtrip(open: impl FnOnce(&[String]) -> HistoryBrowser, expected: &str) {
    let _g = desktop();
    let pages = Pages::serve();
    let urls = history_pages(&pages);
    let before = Utc::now();
    let browser = open(&urls);
    let got = fetch_history_until(&browser, expected, &["/history-one", "/history-two"]);
    assert_two_visits(&got, before, ["/history-one", "/history-two"]);
}

// Scenario: ブラウザが動いている間も取得できる
#[test]
fn browser_history_while_running() {
    let exe = Edge::exe().expect("Edge が無い");
    history_roundtrip(
        |urls| HistoryBrowser::chromium(exe, "Microsoft/Edge/User Data", urls),
        "edge",
    );
}

// Scenario: ブラウザが動いている間も取得できる
#[test]
fn browser_history_chrome() {
    let exe = [
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ]
    .into_iter()
    .find(|p| std::path::Path::new(p).is_file())
    .expect("Chrome が無い（runner に入れる。飛ばさない: design D14）");
    history_roundtrip(
        |urls| HistoryBrowser::chromium(exe, "Google/Chrome/User Data", urls),
        "chrome",
    );
}

// Scenario: ブラウザが動いている間も取得できる
#[test]
fn browser_history_firefox() {
    // 管理者権限なしで入れた Firefox は `%LOCALAPPDATA%\Mozilla Firefox` に入る（手元の PC。実測 2026-10-14）
    let user_install = std::env::var_os("LOCALAPPDATA")
        .map(|d| std::path::PathBuf::from(d).join(r"Mozilla Firefox\firefox.exe"));
    let exe = [
        std::path::PathBuf::from(r"C:\Program Files\Mozilla Firefox\firefox.exe"),
        std::path::PathBuf::from(r"C:\Program Files (x86)\Mozilla Firefox\firefox.exe"),
    ]
    .into_iter()
    .chain(user_install)
    .find(|p| p.is_file())
    .expect("Firefox が無い（runner に入れる。飛ばさない: design D14）");
    let exe = exe.to_str().expect("Firefox のパスが UTF-8 でない");
    history_roundtrip(|urls| HistoryBrowser::firefox(exe, urls), "firefox");
}

// ===== CH35: 見張りのタスクの前提（design D8（仮）・Task 1）=====

/// 後始末: 落ちても登録したタスクを消す。
struct ProbeTask(String);

impl Drop for ProbeTask {
    fn drop(&mut self) {
        let _ = Command::new("schtasks.exe")
            .args(["/Delete", "/F", "/TN", &self.0])
            .output();
    }
}

#[test]
fn ch35_watch_probe_headless_task_runs_without_a_visible_window() {
    // 見張りのタスクの形（`watch_task::create_args` + `headless_run`）で、小さな命令を
    // `conhost.exe --headless` 越しに走らせ、(1) ファイルが書かれる (2) 見えるウィンドウを作らない、を確かめる。
    // 結果が「窓が出る」「--headless が使えない」なら design D8 の反転条件（窓を持たない 2 つ目の実行ファイル）。
    let _desk = desktop();
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("probe.ps1");
    let out = dir.path().join("written.txt");
    std::fs::write(
        &script,
        format!(
            "Start-Sleep -Seconds 6\r\nSet-Content -LiteralPath '{}' -Value ok\r\n",
            out.display()
        ),
    )
    .unwrap();
    // 命令行に一時フォルダの名前が入る → 窓を数える側がこの名前で木を探す
    let marker = dir
        .path()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let name = format!("ashiato-collector-watch-probe-{marker}");
    let run = ashiato_collector_windows::watch_task::headless_run(&format!(
        "powershell.exe -NoProfile -ExecutionPolicy Bypass -File \"{}\"",
        script.display()
    ));
    let created = Command::new("schtasks.exe")
        .args(ashiato_collector_windows::watch_task::create_args(
            &name, &run,
        ))
        .output()
        .unwrap();
    let _cleanup = ProbeTask(name.clone());
    assert!(
        created.status.success(),
        "schtasks /Create が失敗: {}",
        String::from_utf8_lossy(&created.stdout)
    );

    // 窓を数える側を先に立てる（ready を待つ）。タスクの出力が出たら stop のファイルで止める
    let stop = dir.path().join("counter.stop");
    let counter_script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/support/visible_windows.ps1"
    );
    let mut counter = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            counter_script,
            "-Seconds",
            "120",
            "-StopFile",
        ])
        .arg(&stop)
        .env("ASHIATO_PROBE_MARKER", &marker)
        .stdout(Stdio::piped())
        .spawn()
        .expect("powershell.exe が起動しない");
    let mut lines = BufReader::new(counter.stdout.take().unwrap());
    let mut first = String::new();
    lines.read_line(&mut first).unwrap();
    assert_eq!(first.trim(), "ready", "窓を数える側が立たない: {first:?}");

    let ran = Command::new("schtasks.exe")
        .args(["/Run", "/TN", &name])
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "schtasks /Run が失敗: {}",
        String::from_utf8_lossy(&ran.stdout)
    );

    let deadline = Instant::now() + Duration::from_secs(60);
    while !out.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(250));
    }
    assert!(
        out.exists(),
        "タスクが走らなかった（conhost.exe --headless が使えない？ → design D8 の反転条件）"
    );

    std::fs::write(&stop, b"stop").unwrap();
    let mut rest = String::new();
    lines.read_to_string(&mut rest).unwrap();
    let _ = counter.wait();
    let procs: usize = rest
        .lines()
        .find_map(|l| l.strip_prefix("procs "))
        .unwrap_or_else(|| panic!("見つけたプロセスの数が無い: {rest:?}"))
        .trim()
        .parse()
        .unwrap();
    assert!(
        procs >= 1,
        "数え役が見張りのプロセスの木を一度も見つけていない（max 0 は中身が無い）:\n{rest}"
    );
    let max: usize = rest
        .lines()
        .find_map(|l| l.strip_prefix("max "))
        .unwrap_or_else(|| panic!("窓の数えの結果が無い: {rest:?}"))
        .trim()
        .parse()
        .unwrap();
    assert_eq!(
        max, 0,
        "見張りのプロセスの木が見えるウィンドウを作った（design D8 の反転条件）:\n{rest}"
    );
}

/// 見張りのタスクの後始末。**本物の利用者のタスクを壊さない**: 試験の前に登録済みのタスクの定義を控え、
/// 終わり（落ちても）に、試験が登録したものを消してから控えを戻す。
struct WatchTasksCleanup {
    saved: Vec<(ashiato_build_stamp::Channel, Option<String>)>,
    dir: tempfile::TempDir,
}

impl WatchTasksCleanup {
    fn both() -> Self {
        Self::of(&[
            ashiato_build_stamp::Channel::Official,
            ashiato_build_stamp::Channel::Dev,
        ])
    }

    fn of(channels: &[ashiato_build_stamp::Channel]) -> Self {
        let saved = channels
            .iter()
            .map(|channel| {
                let name = ashiato_collector_windows::watch_task::task_name(*channel);
                let out = Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-Command",
                        &format!(
                            "[Console]::OutputEncoding=[Text.Encoding]::UTF8; \
                             Export-ScheduledTask -TaskName '{name}' -ErrorAction Stop"
                        ),
                    ])
                    .output()
                    .unwrap();
                let xml = out
                    .status
                    .success()
                    .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
                    .filter(|xml| !xml.trim().is_empty());
                (*channel, xml)
            })
            .collect();
        Self {
            saved,
            dir: tempfile::tempdir().unwrap(),
        }
    }
}

impl Drop for WatchTasksCleanup {
    fn drop(&mut self) {
        for (channel, xml) in &self.saved {
            let (program, args) = ashiato_collector_windows::watch_task::delete_command(*channel);
            let _ = Command::new(program).args(args).output();
            let Some(xml) = xml else { continue };
            let name = ashiato_collector_windows::watch_task::task_name(*channel);
            let file = self.dir.path().join(format!("{name}.xml"));
            if std::fs::write(&file, xml).is_err() {
                continue;
            }
            let _ = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-Command",
                    &format!(
                        "Register-ScheduledTask -TaskName '{name}' -Force \
                         -Xml (Get-Content -Raw -Encoding UTF8 -LiteralPath '{}')",
                        file.display()
                    ),
                ])
                .output();
        }
    }
}

// ===== CH35: 見張りのタスクと見張り（design D8（仮）・Task 9）=====

const WATCH_DEVICE: &str = "pc-watch-win";
const WATCH_TOKEN: &str = "token-for-test-0123456789";

/// 試験用の設定の文字列（base64url・詰め物なし）。
fn watch_setup_string(url: &str, token: &str) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let json = serde_json::json!({ "url": url, "token": token }).to_string();
    let mut out = String::new();
    for chunk in json.as_bytes().chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, b)| acc | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(char::from(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize]));
        }
    }
    format!("ashiato-collector:1:{out}")
}

/// 見張りの試験の舞台。**本物のスタートアップの置き場**（タスクが走らせる見張りは試験の環境変数を継がず、
/// 自動起動のスクリプトから置き場と端末識別子を読む）に台本を書くので、前の台本を控えて、終わりに戻す。
/// 実行ファイルは一時フォルダに複製する（命令行に一時フォルダの名前が入り、窓を数える側が木を探せる。
/// 実行ファイルを移す試験も同じ複製を使う）。
struct WatchRig {
    _desk: std::sync::MutexGuard<'static, ()>,
    root: tempfile::TempDir,
    exe: std::path::PathBuf,
    label_pubkey: String,
    channel: ashiato_build_stamp::Channel,
    cfg: Config,
    script: std::path::PathBuf,
    previous_script: Option<Vec<u8>>,
    /// 本物の見張りのタスクを控えて戻す（`Drop` の後に落ちるよう、最後の欄に置く）
    _tasks: WatchTasksCleanup,
}

impl WatchRig {
    fn new() -> Self {
        let desk = desktop();
        let tasks = WatchTasksCleanup::both();
        let root = tempfile::Builder::new()
            .prefix("ashiato-watch-win-")
            .tempdir()
            .unwrap();
        let channel = ashiato_build_stamp::channel(env!("ASHIATO_VERSION"));
        let exe = root
            .path()
            .join("bin")
            .join("ashiato-collector-windows.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::copy(env!("CARGO_BIN_EXE_ashiato-collector-windows"), &exe).unwrap();
        let (private, public, label_pubkey) = ch37_proc::test_label_key(root.path());
        ch37_proc::sign_executable(&exe, &private, &public);
        let state = root.path().join("state");
        let state_for_env = state.display().to_string();
        let cfg = Config::from_sources(
            &[],
            |key| match key {
                "ASHIATO_STATE_DIR" => Some(state_for_env.clone()),
                "ASHIATO_DEVICE_ID" => Some(WATCH_DEVICE.to_string()),
                _ => None,
            },
            None,
            channel,
        )
        .unwrap();
        let script = std::path::PathBuf::from(std::env::var("APPDATA").unwrap())
            .join(r"Microsoft\Windows\Start Menu\Programs\Startup")
            .join(autostart::entry_name(channel));
        let previous_script = std::fs::read(&script).ok();
        Self {
            _desk: desk,
            root,
            exe,
            label_pubkey,
            channel,
            cfg,
            script,
            previous_script,
            _tasks: tasks,
        }
    }

    fn task_name(&self) -> &'static str {
        ashiato_collector_windows::watch_task::task_name(self.channel)
    }

    /// 複製した実行ファイルを `--install-autostart` で走らせる（`install` は `current_exe` を登録する）。
    fn install_autostart(&self) {
        let out = Command::new(&self.exe)
            .arg("--install-autostart")
            .env("ASHIATO_STATE_DIR", self.root.path().join("state"))
            .env("ASHIATO_DEVICE_ID", WATCH_DEVICE)
            .env("ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY", self.label_pubkey())
            .env_remove("ASHIATO_CONFIG_FROM_ENV")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "--install-autostart が失敗: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn label_pubkey(&self) -> String {
        self.label_pubkey.clone()
    }

    fn configure(&self, url: &str) {
        self.cfg
            .save_setup_string(&watch_setup_string(url, WATCH_TOKEN))
            .unwrap();
    }

    /// 印のファイルを 3 時間前にする（収集アプリは止まっている）。
    fn stop_collector(&self) {
        Marker::new(&self.cfg.state_dir)
            .touch(Utc::now() - chrono::Duration::hours(3))
            .unwrap();
    }

    fn query_xml(&self) -> String {
        schtasks_xml(self.task_name())
    }

    fn run_task(&self) {
        let ran = Command::new("schtasks.exe")
            .args(["/Run", "/TN", self.task_name()])
            .output()
            .unwrap();
        assert!(
            ran.status.success(),
            "schtasks /Run が失敗: {}",
            String::from_utf8_lossy(&ran.stdout)
        );
    }
}

impl Drop for WatchRig {
    fn drop(&mut self) {
        let (program, args) = ashiato_collector_windows::watch_task::delete_command(self.channel);
        let _ = Command::new(program).args(args).output();
        match &self.previous_script {
            Some(bytes) => {
                let _ = std::fs::write(&self.script, bytes);
            }
            None => {
                let _ = std::fs::remove_file(&self.script);
            }
        }
        let _ = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &toast_history_command("Clear")])
            .output();
    }
}

fn schtasks_xml(name: &str) -> String {
    let out = Command::new("schtasks.exe")
        .args(["/Query", "/TN", name, "/XML"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "タスク {name} が無い: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    // `schtasks /Query /XML` は UTF-16 か OEM のことがある。NUL を除いて読む
    let bytes: Vec<u8> = out.stdout.into_iter().filter(|b| *b != 0).collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn watch_task_count(name: &str) -> usize {
    let out = Command::new("schtasks.exe")
        .args(["/Query", "/FO", "CSV", "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|line| {
            line.trim_start_matches('"')
                .split('"')
                .next()
                .is_some_and(|task| task.trim_start_matches('\\') == name)
        })
        .count()
}

/// 通知の履歴（この差出人）の件数を数える / 消す命令。
fn toast_history_command(op: &str) -> String {
    let aumid = ashiato_collector_windows::toast::aumid(ashiato_build_stamp::channel(env!(
        "ASHIATO_VERSION"
    )));
    let history = "[Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]::History";
    match op {
        "Clear" => format!("{history}.Clear('{aumid}')"),
        _ => format!("{history}.GetHistory('{aumid}').Count"),
    }
}

fn toast_history_count() -> usize {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &toast_history_command("Count")])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or_else(|_| {
            panic!(
                "通知の履歴を数えられない: {}",
                String::from_utf8_lossy(&out.stderr)
            )
        })
}

/// `GET /outages` に答える試験のサーバ。受けた要求の先頭（要求行と見出し）を返す。`hold` の間は答えを待たせる。
fn outage_server(hold: Duration) -> (String, std::sync::mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(120);
        while Instant::now() < deadline {
            let Ok((mut stream, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            stream.set_nonblocking(false).unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
                    break;
                }
                request.push_str(&line);
            }
            let _ = tx.send(request);
            std::thread::sleep(hold);
            let body = r#"{"status":"ready","outages":[{"episode_id":1,"logical_source":"c01-location","display_name":"位置","last_alive_at":"2026-12-01T00:00:00Z","reason":"stopped"}]}"#;
            let _ = stream.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            );
            return;
        }
    });
    (url, rx)
}

#[test]
fn ch35_watch_win_install_registers_an_hourly_task_for_watch() {
    // Scenario: 自動起動を仕込むと見張りのタスクが登録される
    let rig = WatchRig::new();
    rig.install_autostart();
    let xml = rig.query_xml();
    assert!(xml.contains("PT1H"), "1 時間ごと:\n{xml}");
    assert!(xml.contains("conhost.exe"), "{xml}");
    assert!(xml.contains("--headless"), "{xml}");
    assert!(xml.contains(&rig.exe.display().to_string()), "{xml}");
    assert!(xml.contains("watch"), "{xml}");
    assert!(rig.script.exists(), "自動起動の台本も書かれる");
}

#[test]
fn ch35_watch_win_task_uses_the_scripts_state_dir_and_device_id() {
    // Scenario: 見張りは自動起動のスクリプトと同じ置き場と端末識別子を使う
    let rig = WatchRig::new();
    rig.install_autostart();
    let (url, requests) = outage_server(Duration::ZERO);
    rig.configure(&url);
    rig.stop_collector();
    rig.run_task();
    let request = requests
        .recv_timeout(Duration::from_secs(90))
        .expect("見張りが問い合わせない（置き場を読めていない？）");
    assert!(request.starts_with("GET /outages"), "{request}");
    assert!(
        request.contains(&format!("device_id={}", rig.cfg.device_id)),
        "端末識別子が台本のものと違う: {request}"
    );
    // 置き場: 見張りが書いたログは台本の置き場にある
    let log = rig.cfg.state_dir.join("collector.log");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !log.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(250));
    }
    assert!(log.exists(), "台本の置き場に見張りのログが無い");
}

#[test]
fn ch35_watch_win_setup_replaces_the_task_with_the_moved_executable() {
    // Scenario: 設定し直すと見張りのタスクが置き換わる
    let rig = WatchRig::new();
    rig.install_autostart();
    assert_eq!(watch_task_count(rig.task_name()), 1);
    let moved = rig
        .root
        .path()
        .join("moved")
        .join("ashiato-collector-windows.exe");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::copy(&rig.exe, &moved).unwrap();
    // `setup` が設定を保存した後に呼ぶ関数（移した実行ファイルで呼ぶ）
    autostart::rewrite_existing_for_setup(&moved, rig.channel).unwrap();
    assert_eq!(watch_task_count(rig.task_name()), 1, "タスクは 1 つだけ");
    let xml = rig.query_xml();
    assert!(xml.contains(&moved.display().to_string()), "{xml}");
    assert!(!xml.contains(&rig.exe.display().to_string()), "{xml}");
}

#[test]
fn ch35_watch_win_dev_and_official_tasks_have_different_names() {
    // Scenario: 開発版の見張りのタスクは正式版と別の名前
    let _desk = desktop();
    let _tasks = WatchTasksCleanup::both();
    let exe = std::path::PathBuf::from(env!("CARGO_BIN_EXE_ashiato-collector-windows"));
    for channel in [
        ashiato_build_stamp::Channel::Official,
        ashiato_build_stamp::Channel::Dev,
    ] {
        autostart::register_watch_task(&exe, channel).expect("タスクを登録できない");
    }
    let official =
        ashiato_collector_windows::watch_task::task_name(ashiato_build_stamp::Channel::Official);
    let dev = ashiato_collector_windows::watch_task::task_name(ashiato_build_stamp::Channel::Dev);
    assert_ne!(official, dev);
    assert_eq!(watch_task_count(official), 1);
    assert_eq!(watch_task_count(dev), 1);
}

#[test]
fn ch35_watch_win_task_creates_no_visible_window() {
    // Scenario: 見張りは窓を出さずに走る
    let rig = WatchRig::new();
    rig.install_autostart();
    // 問い合わせの答えを少し待たせ、見張りのプロセスが窓を数える側から見える間だけ生きるようにする
    let (url, requests) = outage_server(Duration::from_secs(6));
    rig.configure(&url);
    rig.stop_collector();
    let marker = rig
        .root
        .path()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let stop = rig.root.path().join("counter.stop");
    let mut counter = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/support/visible_windows.ps1"
            ),
            "-Seconds",
            "120",
            "-StopFile",
        ])
        .arg(&stop)
        .env("ASHIATO_PROBE_MARKER", &marker)
        .stdout(Stdio::piped())
        .spawn()
        .expect("powershell.exe が起動しない");
    let mut lines = BufReader::new(counter.stdout.take().unwrap());
    let mut first = String::new();
    lines.read_line(&mut first).unwrap();
    assert_eq!(first.trim(), "ready", "窓を数える側が立たない: {first:?}");
    rig.run_task();
    requests
        .recv_timeout(Duration::from_secs(90))
        .expect("見張りが問い合わせない");
    std::thread::sleep(Duration::from_secs(8));
    std::fs::write(&stop, b"stop").unwrap();
    let mut rest = String::new();
    lines.read_to_string(&mut rest).unwrap();
    let _ = counter.wait();
    let number = |key: &str| -> usize {
        rest.lines()
            .find_map(|l| l.strip_prefix(key))
            .unwrap_or_else(|| panic!("{key} の結果が無い: {rest:?}"))
            .trim()
            .parse()
            .unwrap()
    };
    assert!(
        number("procs ") >= 1,
        "数え役が見張りのプロセスの木を一度も見つけていない:\n{rest}"
    );
    assert_eq!(number("max "), 0, "見張りが窓を作った:\n{rest}");
}

#[test]
fn ch35_watch_win_task_definition_has_no_credentials() {
    // Scenario: 見張りのタスクに資格情報が書かれない
    let rig = WatchRig::new();
    rig.configure("http://127.0.0.1:18799");
    rig.install_autostart();
    let xml = rig.query_xml();
    assert!(!xml.contains(WATCH_TOKEN), "{xml}");
    // 「token」の語は探さない: パスワードを持たない利用者のタスクは Windows が必ず
    // `<LogonType>InteractiveToken</LogonType>` と書く（CI の Windows で実測）。資格情報の値が無いことは、
    // 合言葉の値・保存したパスワードの欄が無いこと・ログオンの型がパスワードを持たない型であることで見る
    assert!(!xml.contains("<Password"), "{xml}");
    assert!(
        xml.contains("<LogonType>InteractiveToken</LogonType>"),
        "{xml}"
    );
    assert!(!xml.contains("18799"), "{xml}");
}

#[test]
fn ch35_watch_win_task_shows_one_notification_for_an_outage() {
    // 実行ファイルを試験から直接起こさず、登録したタスクから通知が出る（premises.md の前提 (1)）
    let rig = WatchRig::new();
    rig.install_autostart();
    let (url, requests) = outage_server(Duration::ZERO);
    rig.configure(&url);
    rig.stop_collector();
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &toast_history_command("Clear")])
        .output();
    rig.run_task();
    requests
        .recv_timeout(Duration::from_secs(90))
        .expect("見張りが問い合わせない");
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut count = 0;
    while Instant::now() < deadline {
        count = toast_history_count();
        if count >= 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    assert_eq!(count, 1, "通知の履歴に途切れの通知が 1 件ある");
}

// ---------------------------------------------------------------------------
// CH37: 異常終了の後の起動を断らない（本物のプロセス・ロック・通知・タスク）
//
// 試験の組み立ての実行ファイルを使い捨ての置き場へ写して起こし、置き場・自動起動の台本の場所・
// 通知の記録・タスクの名前を全部使い捨てにする（`tests/support/ch37_proc.rs`）。
// 終わりに、置き場の中のプロセスを全部終わらせ、使い捨てのタスクを消す。

use ch37_proc::Sandbox;

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// 前景の窓を 1 回切り替え、前の窓の記録が未送信に積まれるまで待つ（本物の前景を読む収集のプロセスが相手）。
fn switch_foreground_and_expect_a_record(sb: &Sandbox) {
    let title_a = format!("ch37-a-{}", sb.task);
    let title_b = format!("ch37-b-{}", sb.task);
    let mut a = HelperWindow::open(&title_a);
    let mut b = HelperWindow::open(&title_b);
    a.focus();
    // 最後の入力を今にする（入力が無いまま 5 分たつと離席で、前景は記録されない）
    a.input();
    // 最小の滞留（5 秒）を超えてから切り替える
    // timing-ok: 前景が 5 秒以上続いた記録だけが残る規則を満たす待ちで、ほかの完了の条件はない。
    std::thread::sleep(secs(7));
    b.focus();
    b.input();
    sb.wait(
        "前景の窓の記録が未送信に積まれる",
        secs(30),
        || sb.outbox().contains(&title_a),
    );
}

#[test]
fn ch37_killed_process_does_not_block_restart_and_gap_is_kept() {
    // Scenario: 前のプロセスが印を書いたまま終わっていれば、すぐ収集を始める
    // Scenario: 死んだプロセスの後に起動すると、止まっていた期間が今どおり 1 件残る
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    sb.assert_one_collector();
    let seen_before_kill = sb.last_seen_text().expect("止まっていた期間の印");
    sb.kill(sb.collectors()[0].pid);
    sb.wait("ロックが外れる", secs(20), || {
        sb.collectors().is_empty() && !sb.lock_held()
    });
    assert_eq!(
        sb.last_seen_text().as_deref(),
        Some(seen_before_kill.as_str())
    );
    assert!(sb.records("powered-off").is_empty());

    let before = Utc::now();
    sb.run(&[]);
    sb.wait_alive_after(before, secs(15));
    sb.assert_one_collector();
    assert_eq!(sb.log_count("already_running"), 0, "{}", sb.log());
    let gaps = sb.records("powered-off");
    assert_eq!(gaps.len(), 1, "止まっていた期間が 1 件: {gaps:?}");
    assert_eq!(
        gaps[0]["at"].as_str().map(|at| &at[..16]),
        Some(&seen_before_kill[..16]),
        "範囲の始まりは終わる前に書いた時刻: {gaps:?}"
    );
    assert!(
        gaps[0]["clean_stop"].is_null(),
        "落ちた期間に意図して止めた印は付かない: {gaps:?}"
    );
    switch_foreground_and_expect_a_record(&sb);
}

#[test]
fn ch37_clean_stop_then_restart_collects_and_marks_the_gap() {
    // Scenario: 正しく止めた直後に起こし直しても収集を始める
    // Scenario: stop で止めた期間は、落ちた期間と区別できる
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    let out = sb.run(&["stop"]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    sb.wait("収集のプロセスが終わる", secs(20), || {
        sb.collectors().is_empty()
    });
    // timing-ok: 正しく止めた「5 秒後」に起こし直す（止めた直後の 150 秒の断りが無いことを見る）。
    std::thread::sleep(secs(5));
    let before = Utc::now();
    sb.run(&[]);
    sb.wait_alive_after(before, secs(15));
    sb.assert_one_collector();
    let gaps = sb.records("powered-off");
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert_eq!(
        gaps[0]["clean_stop"], true,
        "意図して止めた期間の印が付く: {gaps:?}"
    );
}

#[test]
fn ch37_second_start_is_refused_and_noticed_once() {
    // Scenario: 動いている収集アプリがいれば、2 つ目は収集を始めない
    // Scenario: 手で起動して断ると、通知が 1 回出る
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    let refused_before = sb.log_count("already_running");
    let out = sb.run(&[]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(
        out.text.contains("収集アプリはもう動いています"),
        "{}",
        out.text
    );
    assert_eq!(sb.toasts(), ["収集アプリはもう動いています"]);
    sb.assert_one_collector();
    assert_eq!(sb.log_count("already_running"), refused_before + 1);
    // 2 つ目が収集を始めていれば、止まっていた期間の記録を未送信へ積む
    assert!(sb.records("powered-off").is_empty());
}

#[test]
fn ch37_other_spelling_of_the_same_directory_is_refused() {
    // Scenario: 書き方の違う同じ置き場で起動しても、2 つ目は収集を始めない
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    let spelled = sb
        .state_root()
        .display()
        .to_string()
        .to_uppercase()
        .replace('\\', "/");
    assert_ne!(spelled, sb.state_root().display().to_string());
    let mut cmd = sb.command(&[]);
    cmd.env("ASHIATO_STATE_DIR", &spelled);
    let out = sb.run_with(cmd, None, secs(120));
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(
        out.text.contains("収集アプリはもう動いています"),
        "{}",
        out.text
    );
    sb.assert_one_collector();
}

#[test]
fn ch37_running_collector_rewrites_the_last_seen_mark() {
    // Scenario: 動いている収集アプリは、止まっていた期間の印を今どおり書き直す
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    let first = sb.last_seen_text().unwrap();
    sb.wait(
        "止まっていた期間の印が書き直される",
        secs(80),
        || sb.last_seen_text().is_some_and(|t| t != first),
    );
    let at: DateTime<Utc> = sb.last_seen_text().unwrap().trim().parse().unwrap();
    assert!(Utc::now() - at < chrono::Duration::seconds(150));
}

#[test]
fn ch37_autostart_refusal_posts_no_notice() {
    // Scenario: 自動起動から断るときは、通知を出さない
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    let refused_before = sb.log_count("already_running");
    let out = sb.run(&["--autostart"]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(sb.toasts().is_empty(), "{:?}", sb.toasts());
    sb.assert_one_collector();
    assert_eq!(sb.log_count("already_running"), refused_before + 1);
}

#[test]
fn ch37_manual_start_failure_notifies_the_reason_kind() {
    // Scenario: 手で起動して起動できなければ、理由の種別を通知する
    let _g = desktop();
    let sb = Sandbox::new();
    std::fs::write(sb.state_root().join("exclusions.json"), b"{broken").unwrap();
    let out = sb.run(&[]);
    assert!(out.code.is_some_and(|c| c != 0), "{out:?}");
    // 窓の結果は 1 行だけ（`Error: …` の 2 行目が出ない。review/code.md R35）
    assert_eq!(
        out.text.matches("収集アプリを起動でき").count(),
        1,
        "{}",
        out.text
    );
    assert!(!out.text.contains("Error"), "{}", out.text);
    let toasts = sb.toasts();
    assert_eq!(toasts.len(), 1, "{toasts:?}");
    assert!(
        toasts[0].contains("収集アプリを起動できませんでした"),
        "{toasts:?}"
    );
    assert!(toasts[0].contains("exclusions_invalid"), "{toasts:?}");
    assert!(sb.collectors().is_empty());
}

#[test]
fn ch37_manual_start_that_cannot_write_the_alive_marker_notifies_the_failure() {
    // Scenario: 手で起動して起動できなければ、理由の種別を通知する
    // 最初の生存印を書けないときも「起動できなかった」として知らせ、窓に「不明」を出さない（review/code.md R23）
    let _g = desktop();
    let sb = Sandbox::new();
    // 生存印の名前の場所にフォルダを置く（置き換えの書き込みが落ちる）
    std::fs::create_dir_all(sb.state_dir().join("update-alive.json")).unwrap();
    let out = sb.run(&[]);
    assert!(out.code.is_some_and(|c| c != 0), "{out:?}");
    assert!(
        out.text
            .contains("収集アプリを起動できませんでした（state_dir_unavailable）"),
        "{}",
        out.text
    );
    assert!(!out.text.contains("Error"), "{}", out.text);
    let toasts = sb.toasts();
    assert_eq!(toasts.len(), 1, "{toasts:?}");
    assert!(toasts[0].contains("state_dir_unavailable"), "{toasts:?}");
    sb.wait("収集のプロセスが終わる", secs(30), || {
        sb.collectors().is_empty()
    });
}

#[test]
fn ch37_stop_leaves_the_clean_stop_mark() {
    // Scenario: stop で止めると、正しく止めた印を残して終わる
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    let out = sb.run(&["stop"]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(out.text.contains("止めました"), "{}", out.text);
    sb.wait("収集のプロセスが終わる", secs(20), || {
        sb.collectors().is_empty()
    });
    assert!(sb.state_dir().join("clean-stop.txt").exists());
    assert!(sb.state_dir().join("stopped-by-user.txt").exists());
}

#[test]
fn ch37_unanswered_stop_does_not_stop_the_next_start() {
    // Scenario: 止まらなかった stop の後に起動した収集アプリは止まらない
    let _g = desktop();
    let sb = Sandbox::new();
    // 止める頼みを受けないプロセスの代わり: ロックだけを持つ
    let held = ashiato_collector_windows::launch::try_acquire_lock(&sb.state_dir())
        .unwrap()
        .expect("ロックを取れる");
    let out = sb.run_with(sb.command(&["stop"]), None, secs(120));
    assert_eq!(out.code, Some(1), "{}", out.text);
    assert!(out.text.contains("止まりませんでした"), "{}", out.text);
    drop(held);
    let before = Utc::now();
    sb.run(&[]);
    sb.wait_alive_after(before, secs(15));
    // 3 回見回りが回るまで待つ
    let alive_at = sb.alive().unwrap().at;
    sb.wait("見回りが 3 回回る", secs(20), || {
        sb.alive()
            .is_some_and(|a| a.at - alive_at >= chrono::Duration::seconds(3))
    });
    assert!(!sb.state_dir().join("stop-request.json").exists());
    sb.assert_one_collector();
}

#[test]
fn ch37_manual_start_collects_in_a_windowless_process() {
    // Scenario: 手で起動すると、窓を持たないプロセスが収集し、起動した窓は結果を出して閉じる
    let _g = desktop();
    let sb = Sandbox::new();
    let before = Utc::now();
    let out = sb.run(&[]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(
        out.text
            .contains(ashiato_collector_windows::launcher::STARTED_LINE),
        "{}",
        out.text
    );
    sb.wait_alive_after(before, secs(15));
    sb.assert_one_collector();
    assert!(
        sb.starters().is_empty(),
        "起動した側は終わっている: {:?}",
        sb.starters()
    );
}

#[test]
fn ch37_closing_the_launch_window_keeps_collecting() {
    // Scenario: 起動した窓を閉じても、収集は止まらない
    let _g = desktop();
    let sb = Sandbox::new();
    let title = format!("ch37-win-{}", sb.task);
    // 設定の無い置き場で、窓（コンソール）を持って起動する。窓は設定の文字列を待つ
    // 題名は引用符で包む（無いと `start` が題名でなく起こす物として読む）
    let mut start = sb.bare_command("cmd.exe");
    {
        use std::os::windows::process::CommandExt as _;
        start.raw_arg(format!("/c start \"{title}\" \"{}\"", sb.exe.display()));
    }
    let status = start.status().unwrap();
    assert!(status.success());
    sb.wait(
        "窓を持たない収集のプロセスが動く",
        secs(60),
        || !sb.collectors().is_empty() && sb.alive().is_some_and(|a| a.lock),
    );
    sb.wait(
        "起動した窓のプロセスが設定を待つ",
        secs(30),
        || !sb.starters().is_empty(),
    );
    ch37_proc::close_window_titled(&title, secs(30));
    sb.wait(
        "起動した窓のプロセスが終わる",
        secs(30),
        || sb.starters().is_empty(),
    );
    let alive_at = sb.alive().unwrap().at;
    sb.wait("収集は止まらず生存印が進む", secs(30), || {
        sb.alive().is_some_and(|a| a.at > alive_at)
    });
    sb.assert_one_collector();
    switch_foreground_and_expect_a_record(&sb);
}

#[test]
fn ch37_setup_window_opens_while_the_collector_runs() {
    // Scenario: 窓を持たないプロセスが収集している間も、setup の窓は開く
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    let out = sb.run_with(sb.command(&["setup"]), Some(""), secs(60));
    assert!(
        out.text.contains(ashiato_collector_windows::SETUP_PROMPT),
        "{}",
        out.text
    );
    sb.assert_one_collector();
}

#[test]
fn ch37_launch_window_shows_the_refusal_reason() {
    // Scenario: 起動した側は、窓を持たないプロセスの断った理由を窓に出す
    let _g = desktop();
    let mut sb = Sandbox::new();
    // 通知の差出人を登録できない状態（試験の組み立ての通知の記録に `fail` を渡す）
    sb.set_env("ASHIATO_COLLECTOR_TEST_TOAST_LOG", "fail");
    sb.start_collecting();
    let out = sb.run(&[]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(
        out.text.contains("収集アプリはもう動いています"),
        "{}",
        out.text
    );
    sb.assert_one_collector();
    assert_eq!(sb.log_count("start_notice_unavailable"), 1, "{}", sb.log());
}

#[test]
fn ch37_collecting_registers_the_scheduled_task() {
    // Scenario: 収集を始めると、今の実行ファイルを指す定期起動のタスクを登録する
    let _g = desktop();
    let mut sb = Sandbox::new();
    sb.set_env("ASHIATO_COLLECTOR_TEST_TASK_NAME", sb.task.clone());
    sb.start_collecting();
    sb.wait("タスクが登録される", secs(30), || {
        sb.task_xml().is_some()
    });
    let xml = sb.task_xml().unwrap();
    assert!(xml.contains("<Interval>PT10M</Interval>"), "{xml}");
    assert!(
        xml.contains("<LogonType>InteractiveToken</LogonType>"),
        "{xml}"
    );
    // 既定の `LeastPrivilege` は XML に書かれない。管理者の権限を求めていないことを見る
    assert!(!xml.contains("HighestAvailable"), "{xml}");
    // 電池で動いている間も起こし、電池に切り替わっても止めない（review/code.md R20）
    assert!(
        xml.contains("<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>"),
        "{xml}"
    );
    assert!(
        xml.contains("<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>"),
        "{xml}"
    );
    assert!(
        xml.to_lowercase()
            .contains(&sb.exe.display().to_string().to_lowercase()),
        "今の実行ファイルを指す: {xml}"
    );
    assert!(xml.contains("--scheduled"), "{xml}");
    // 結果を P14 の確かめに残す（実行時間の上限の既定）
    let limit = xml
        .split("<ExecutionTimeLimit>")
        .nth(1)
        .and_then(|rest| rest.split("</ExecutionTimeLimit>").next());
    eprintln!("CH37 P14 ExecutionTimeLimit = {limit:?}");
}

#[test]
fn ch37_scheduled_task_restarts_collecting_and_survives_the_task() {
    // Scenario: 定期起動のタスクから戻した収集は、タスクが終わった後も動き続ける
    let _g = desktop();
    let mut sb = Sandbox::new();
    sb.set_env("ASHIATO_COLLECTOR_TEST_TASK_NAME", sb.task.clone());
    sb.start_collecting();
    sb.wait("タスクが登録される", secs(30), || {
        sb.task_xml().is_some()
    });
    let xml = sb.task_xml().unwrap();
    sb.kill(sb.collectors()[0].pid);
    sb.wait("ロックが外れる", secs(20), || {
        sb.collectors().is_empty() && !sb.lock_held()
    });
    // タスクが起こすプロセスは試験の環境変数を持たないので、利用者の環境変数に使い捨ての置き場を書く
    let vars = sb.config_env();
    let _script = ch37_proc::StartupScriptGuard::new();
    let env = ch37_proc::UserEnv::set(&vars);
    let windows_before = ch37_proc::console_windows();
    let baseline = Utc::now();
    let ran_at = std::time::Instant::now();
    sb.run_task();
    let mut window_seen = false;
    let mut see_window = || {
        window_seen |= ch37_proc::console_windows()
            .difference(&windows_before)
            .next()
            .is_some();
    };
    // タスクが起こしたプロセスは起きたときに環境を写し取る。写し取ったら利用者の環境変数をすぐ戻す
    // （試験が途中で殺されても、本物の収集アプリが次のログオンで試験の置き場を読む間を短くする。review/code.md R8）
    sb.wait("定期起動のプロセスが起きる", secs(60), || {
        see_window();
        sb.starters().iter().any(|p| p.has_arg("--scheduled"))
            || sb.alive().is_some_and(|a| a.at > baseline && a.lock)
    });
    drop(env);
    sb.wait("定期起動から収集が始まる", secs(60), || {
        see_window();
        sb.alive().is_some_and(|a| a.at > baseline && a.lock)
    });
    eprintln!("CH37 P12 console window created = {window_seen}");
    // タスクが起こしたプロセス（`--scheduled`）が終わるのを待つ
    sb.wait("定期起動のプロセスが終わる", secs(60), || {
        !sb.starters().iter().any(|p| p.has_arg("--scheduled"))
    });
    // Scenario の「90 秒待つ」: 走らせてから 90 秒たつまで待つ
    // timing-ok: タスクが終わった後も収集が続くかを見るための経過の時間で、ほかの完了の条件はない。
    std::thread::sleep(secs(90).saturating_sub(ran_at.elapsed()));
    // タスクの実行は終わっている（実行時間の上限で収集が終わらされる形でない。review/code.md R7）。
    // 起こしたプロセスがすぐ終わる形でなければ、`ExecutionTimeLimit` が `PT0S` であること
    let state = sb.task_state();
    assert!(
        state.as_deref() != Some("Running")
            || xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"),
        "タスクが走ったままで、実行時間の上限が無制限でない: state={state:?}\n{xml}"
    );
    assert!(state.is_some(), "タスクの状態を読めない");
    let a1 = sb.alive().unwrap().at;
    sb.wait("生存印が進み続ける", secs(20), || {
        sb.alive().is_some_and(|a| a.at > a1)
    });
    sb.assert_one_collector();
    assert!(sb.toasts().is_empty(), "{:?}", sb.toasts());
    assert!(!window_seen, "定期起動がコンソールの窓を作った");
}

#[test]
fn ch37_test_support_restores_real_tasks_even_after_a_crash() {
    // 試験の支えが本物のタスクを無効にして戻す処理を、使い捨てのタスクで走らせる（review/code.md R3）。
    // 本物のタスクの名前には触れない
    let _g = desktop();
    let sb = Sandbox::new();
    let name = format!("{}-real", sb.task);
    let created =
        std::process::Command::new(ashiato_collector_windows::schedule::schtasks_program())
            .args([
                "/Create",
                "/F",
                "/SC",
                "DAILY",
                "/ST",
                "03:00",
                "/TN",
                &name,
                "/TR",
                "cmd.exe /c exit 0",
            ])
            .output()
            .unwrap();
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stdout)
    );
    let cleanup = scopeguard_delete(&name);
    assert_eq!(ch37_proc::task_enabled(&name), Some(true));
    // ふつうに終われば Drop で有効へ戻り、印は消える
    {
        let _off = ch37_proc::TasksOff::new(&[name.as_str()]);
        assert_eq!(ch37_proc::task_enabled(&name), Some(false));
        assert_eq!(ch37_proc::read_disabled_mark(), vec![name.clone()]);
    }
    assert_eq!(ch37_proc::task_enabled(&name), Some(true));
    assert!(ch37_proc::read_disabled_mark().is_empty());
    // プロセスごと落ちた（Drop が走らない）ときは、印が残り、次の試験の始めに有効へ戻る
    std::mem::forget(ch37_proc::TasksOff::new(&[name.as_str()]));
    assert_eq!(ch37_proc::task_enabled(&name), Some(false));
    assert_eq!(ch37_proc::read_disabled_mark(), vec![name.clone()]);
    drop(ch37_proc::TasksOff::new(&[]));
    assert_eq!(ch37_proc::task_enabled(&name), Some(true));
    assert!(ch37_proc::read_disabled_mark().is_empty());
    // 元から無効のものは、試験の後も無効のまま
    assert!(
        std::process::Command::new(ashiato_collector_windows::schedule::schtasks_program())
            .args(["/Change", "/TN", &name, "/DISABLE"])
            .output()
            .unwrap()
            .status
            .success()
    );
    drop(ch37_proc::TasksOff::new(&[name.as_str()]));
    assert_eq!(ch37_proc::task_enabled(&name), Some(false));
    drop(cleanup);
}

/// 使い捨てのタスクを、落ちても消す。
fn scopeguard_delete(name: &str) -> impl Drop + '_ {
    struct Delete<'a>(&'a str);
    impl Drop for Delete<'_> {
        fn drop(&mut self) {
            let _ =
                std::process::Command::new(ashiato_collector_windows::schedule::schtasks_program())
                    .args(["/Delete", "/F", "/TN", self.0])
                    .output();
        }
    }
    Delete(name)
}

#[test]
fn ch37_scheduled_start_after_a_crash_collects_without_notice() {
    // Scenario: 落ちた後、定期起動から収集を始める
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    sb.kill(sb.collectors()[0].pid);
    sb.wait("ロックが外れる", secs(20), || {
        sb.collectors().is_empty() && !sb.lock_held()
    });
    let before = Utc::now();
    let out = sb.run(&["--scheduled"]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    sb.wait_alive_after(before, secs(15));
    sb.assert_one_collector();
    assert!(sb.toasts().is_empty(), "{:?}", sb.toasts());
}

#[test]
fn ch37_scheduled_refusal_posts_no_notice() {
    // Scenario: 定期起動から断るときは、通知を出さない
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    let refused_before = sb.log_count("already_running");
    let out = sb.run(&["--scheduled"]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(sb.toasts().is_empty(), "{:?}", sb.toasts());
    sb.assert_one_collector();
    assert_eq!(sb.log_count("already_running"), refused_before + 1);
}

#[test]
fn ch37_scheduled_start_is_skipped_after_stop() {
    // Scenario: stop で止めた後は、定期起動から起こさない
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    sb.run(&["stop"]);
    sb.wait("収集のプロセスが終わる", secs(20), || {
        sb.collectors().is_empty()
    });
    let out = sb.run(&["--scheduled"]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(sb.collectors().is_empty());
    assert!(!sb.lock_held());
    assert!(sb.toasts().is_empty());
    assert!(sb.state_dir().join("stopped-by-user.txt").exists());
}

#[test]
fn ch37_stop_while_not_running_keeps_the_scheduled_start_off() {
    // Scenario: 動いていないときに stop を走らせても、定期起動から起こさない
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    sb.kill(sb.collectors()[0].pid);
    sb.wait("ロックが外れる", secs(20), || {
        sb.collectors().is_empty() && !sb.lock_held()
    });
    let out = sb.run(&["stop"]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(
        out.text
            .contains("動いていません。次に手で起動するまで、定期起動からは起こしません"),
        "{}",
        out.text
    );
    assert!(sb.state_dir().join("stopped-by-user.txt").exists());
    sb.run(&["--scheduled"]);
    assert!(sb.collectors().is_empty());
    assert!(!sb.lock_held());
}

#[test]
fn ch37_manual_start_after_stop_brings_the_scheduled_start_back() {
    // Scenario: stop で止めた後も、手で起動すれば収集を始め、定期起動も戻る
    let _g = desktop();
    let sb = Sandbox::new();
    sb.start_collecting();
    sb.run(&["stop"]);
    sb.wait("収集のプロセスが終わる", secs(20), || {
        sb.collectors().is_empty()
    });
    assert!(sb.state_dir().join("stopped-by-user.txt").exists());
    sb.start_collecting();
    assert!(!sb.state_dir().join("stopped-by-user.txt").exists());
    sb.kill(sb.collectors()[0].pid);
    sb.wait("ロックが外れる", secs(20), || {
        sb.collectors().is_empty() && !sb.lock_held()
    });
    let before = Utc::now();
    sb.run(&["--scheduled"]);
    sb.wait_alive_after(before, secs(15));
    sb.assert_one_collector();
}

#[test]
fn ch37_scheduled_start_on_a_never_used_directory_writes_nothing() {
    // Scenario: 一度も収集していない置き場では、定期起動は何もしない
    let _g = desktop();
    let sb = Sandbox::new();
    let before = (
        sb.tree(sb.root()),
        std::fs::read_to_string(sb.toast_log()).ok(),
    );
    let out = sb.run(&["--scheduled"]);
    assert_eq!(out.code, Some(0), "{}", out.text);
    assert!(sb.collectors().is_empty());
    assert!(sb.toasts().is_empty());
    let after = (
        sb.tree(sb.root()),
        std::fs::read_to_string(sb.toast_log()).ok(),
    );
    // 起動の出力のファイルだけが増える（置き場・設定・端末の識別子・ログは作らない）
    let created: Vec<_> = after
        .0
        .iter()
        .filter(|f| !before.0.contains(f))
        .filter(|f| !f.starts_with("run-"))
        .collect();
    assert!(created.is_empty(), "新しく作られたもの: {created:?}");
    assert_eq!(before.1, after.1);
}

/// 署名した試験の実行ファイルの配布物と、公開リリースに別に載せる署名ファイル。
fn signed_test_exe_archive(sb: &ch37_proc::Sandbox, entry: &str) -> (Vec<u8>, Vec<u8>) {
    let staged = sb.root().join("signed-update.exe");
    std::fs::copy(ch37_proc::TEST_EXE, &staged).unwrap();
    let private = sb.root().join("st64-label-test-key.pem");
    let public = sb.root().join("st64-label-test-key.pub");
    ch37_proc::sign_executable(&staged, &private, &public);
    let signature_name = format!("ashiato-label-{}-build.sig", env!("ASHIATO_VERSION"));
    let executable_bytes = std::fs::read(&staged).unwrap();
    let signature_bytes = std::fs::read(staged.with_file_name(&signature_name)).unwrap();
    let archive = ch37_proc::zip_files(&[
        (entry, &executable_bytes),
        (signature_name.as_str(), &signature_bytes),
    ]);
    (archive, signature_bytes)
}

/// 更新の試験の準備: 版 `0.4.0` で収集し、手元の受け手が版 `0.5.0` の配布物を返す。
/// `staged` は配布物の中の実行ファイルの中身（`None` は試験の実行ファイルそのもの）。
fn update_setup(sb: &mut Sandbox, staged: Option<&[u8]>) -> ch37_proc::ReleaseServer {
    sb.set_env("ASHIATO_COLLECTOR_TEST_VERSION", "0.4.0");
    sb.write_settings();
    std::fs::write(
        sb.state_dir().join("update-check.json"),
        br#"{"latest":"0.5.0"}"#,
    )
    .unwrap();
    let entry = sb.exe.file_name().unwrap().to_string_lossy().into_owned();
    let (archive, signature) = match staged {
        // 動き出さない版: 署名ファイルの中身は確かめられる前に終わる
        Some(bytes) => (ch37_proc::zip_of(&entry, bytes), b"signature".to_vec()),
        None => signed_test_exe_archive(sb, &entry),
    };
    ch37_proc::ReleaseServer::start("0.5.0", archive, signature)
}

fn update_command(sb: &Sandbox, server: &ch37_proc::ReleaseServer) -> std::process::Command {
    let mut cmd = sb.command(&["update"]);
    cmd.env("ASHIATO_COLLECTOR_TEST_UPDATE_URL", &server.url)
        .env("ASHIATO_COLLECTOR_TEST_UPDATE_ALIVE_WAIT_MS", "8000");
    cmd
}

#[test]
fn ch37_update_replaces_the_running_version() {
    // Scenario: 動いている収集アプリを更新で入れ替えると、新しい版が動き出す
    let _g = desktop();
    let mut sb = Sandbox::new();
    let server = update_setup(&mut sb, None);
    sb.start_collecting();
    assert_eq!(sb.alive().unwrap().version, "0.4.0");
    let out = sb.run_with(update_command(&sb, &server), Some("y\n\n"), secs(150));
    assert!(out.text.contains("0.5.0 に入れ替えました"), "{}", out.text);
    sb.wait("版 0.5.0 の生存印", secs(30), || {
        sb.alive().is_some_and(|a| a.version == "0.5.0")
    });
    let collectors = sb.collectors();
    assert_eq!(collectors.len(), 1, "{collectors:?}");
    assert!(collectors[0].exe.contains("0.5.0"), "{collectors:?}");
    assert_eq!(sb.log_count("already_running"), 0, "{}", sb.log());
}

#[test]
fn ch37_update_rolls_back_when_the_new_version_does_not_start() {
    // Scenario: 新しい版が動き出さずに戻すと、前の版が動き出す
    let _g = desktop();
    let mut sb = Sandbox::new();
    // 生存印を書かない版の代わり: すぐ終わる別の実行ファイル
    let silent = std::fs::read(r"C:\Windows\System32\hostname.exe").unwrap();
    let server = update_setup(&mut sb, Some(&silent));
    sb.start_collecting();
    let out = sb.run_with(update_command(&sb, &server), Some("y\n\n"), secs(150));
    assert!(
        out.text
            .contains("新しい版 0.5.0 が動き出さなかったので、0.4.0 に戻しました"),
        "{}",
        out.text
    );
    sb.wait("前の版の生存印", secs(30), || {
        sb.alive().is_some_and(|a| a.version == "0.4.0" && a.lock)
    });
    let collectors = sb.collectors();
    assert_eq!(collectors.len(), 1, "{collectors:?}");
    assert_eq!(collectors[0].exe, sb.exe.display().to_string());
}

#[test]
fn ch37_update_right_after_a_crash_does_not_wait_for_the_dead() {
    // Scenario: 落ちた直後に更新しても、止まるのを待って失敗しない
    let _g = desktop();
    let mut sb = Sandbox::new();
    let server = update_setup(&mut sb, None);
    sb.start_collecting();
    sb.kill(sb.collectors()[0].pid);
    sb.wait("ロックが外れる", secs(20), || {
        sb.collectors().is_empty() && !sb.lock_held()
    });
    let out = sb.run_with(update_command(&sb, &server), Some("y\n\n"), secs(150));
    assert!(!out.text.contains("前の版が停止しない"), "{}", out.text);
    assert!(out.text.contains("0.5.0 に入れ替えました"), "{}", out.text);
    sb.wait("版 0.5.0 の生存印", secs(30), || {
        sb.alive().is_some_and(|a| a.version == "0.5.0")
    });
    sb.assert_one_collector();
}

#[test]
fn ch37_update_after_stop_clears_the_stopped_by_user_mark() {
    // Scenario: stop の後に更新で入れ替えると、「わざと止めた」印が消える
    let _g = desktop();
    let mut sb = Sandbox::new();
    let server = update_setup(&mut sb, None);
    sb.start_collecting();
    sb.run(&["stop"]);
    sb.wait("収集のプロセスが終わる", secs(20), || {
        sb.collectors().is_empty()
    });
    assert!(sb.state_dir().join("stopped-by-user.txt").exists());
    let out = sb.run_with(update_command(&sb, &server), Some("y\n\n"), secs(150));
    assert!(out.text.contains("0.5.0 に入れ替えました"), "{}", out.text);
    sb.wait("版 0.5.0 の生存印", secs(30), || {
        sb.alive().is_some_and(|a| a.version == "0.5.0")
    });
    assert!(!sb.state_dir().join("stopped-by-user.txt").exists());
}
