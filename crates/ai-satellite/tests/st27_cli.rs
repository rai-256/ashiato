// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
#[cfg(not(windows))]
use std::fs;
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], input: Option<&str>, config: &Path) -> Output {
    let mut command = Command::new(std::env::var("CARGO_BIN_EXE_ashiato-ai").expect("binary path"));
    command.args(args).arg("--config-dir").arg(config);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command.spawn().expect("binary starts");
    if let Some(input) = input {
        use std::io::Write as _;
        child
            .stdin
            .take()
            .expect("stdin exists")
            .write_all(input.as_bytes())
            .expect("write input");
    }
    child.wait_with_output().expect("binary exits")
}

fn config() -> tempfile::TempDir {
    tempfile::tempdir().expect("temporary config")
}

fn make_listener() -> (TcpListener, String) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("listener");
    listener
        .set_nonblocking(true)
        .expect("nonblocking listener");
    let url = format!(
        "http://{}",
        listener.local_addr().expect("listener address")
    );
    (listener, url)
}

fn make_non_loopback_listener() -> (TcpListener, String) {
    let listener = TcpListener::bind(("0.0.0.0", 0)).expect("listener");
    listener
        .set_nonblocking(true)
        .expect("nonblocking listener");
    let url = format!(
        "http://{}",
        listener.local_addr().expect("listener address")
    );
    (listener, url)
}

fn assert_no_connection(listener: &TcpListener) {
    match listener.accept() {
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
        Ok((stream, address)) => panic!("unexpected connection from {address}: {stream:?}"),
        Err(error) => panic!("listener failed: {error}"),
    }
}

#[test]
// Scenario: AI の衛星のプログラムは本体のサーバのコードに依存しない
fn st27_cli_has_no_server_dependency() {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1"])
        .output()
        .expect("metadata");
    assert!(output.status.success());
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("metadata JSON");
    let package = metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .find(|package| package["name"] == "ashiato-ai-satellite")
        .expect("AI satellite package");
    let package_id = package["id"].as_str().expect("package id");
    let resolve = metadata["resolve"]["nodes"]
        .as_array()
        .expect("resolve nodes");
    let server_id = metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .find(|package| package["name"] == "ashiato-server")
        .and_then(|package| package["id"].as_str())
        .expect("ashiato-server package metadata");
    let mut seen = std::collections::HashSet::new();
    let mut pending = vec![package_id.to_owned()];
    while let Some(id) = pending.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let node = resolve
            .iter()
            .find(|node| node["id"] == id)
            .expect("resolve node for transitive dependency");
        assert_ne!(node["id"].as_str(), Some(server_id));
        for dependency in node["deps"].as_array().expect("dependencies") {
            pending.push(
                dependency["pkg"]
                    .as_str()
                    .expect("dependency package id")
                    .to_owned(),
            );
        }
    }
}

#[test]
// Scenario: 資格情報を入れるコマンドは値を出さない
fn st27_cli_credential_set_stores_without_echoing() {
    let dir = config();
    let name = "st27-cli-set";
    let output = run(
        &["credential", "set", "--credential-name", name],
        Some("  sat_TESTVALUE_0001  \n"),
        dir.path(),
    );
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success());
    assert!(!combined.contains("sat_TESTVALUE_0001"));
    #[cfg(not(windows))]
    assert_eq!(
        fs::read_to_string(dir.path().join(format!("ashiato-ai/{name}.credential")))
            .expect("credential exists"),
        "sat_TESTVALUE_0001"
    );
    #[cfg(windows)]
    assert_eq!(
        ashiato_ai_satellite::credential_read(Some(dir.path()), name)
            .expect("credential read")
            .as_deref(),
        Some("sat_TESTVALUE_0001")
    );
    ashiato_ai_satellite::credential_clear(Some(dir.path()), name).expect("credential clear");
}

#[test]
// Scenario: 名前を付ければ、別の資格情報を別の置き場に入れられる
fn st27_cli_named_credentials_are_separate() {
    let dir = config();
    let local_name = "st27-cli-local";
    let default_name = "st27-cli-default";
    assert!(run(
        &["credential", "set", "--credential-name", local_name],
        Some("sat_TESTVALUE_0002\n"),
        dir.path()
    )
    .status
    .success());
    assert!(run(
        &["credential", "set", "--credential-name", default_name],
        Some("sat_TESTVALUE_0003\n"),
        dir.path()
    )
    .status
    .success());
    #[cfg(not(windows))]
    {
        assert_eq!(
            fs::read_to_string(
                dir.path()
                    .join(format!("ashiato-ai/{local_name}.credential"))
            )
            .expect("named credential exists"),
            "sat_TESTVALUE_0002"
        );
        assert_eq!(
            fs::read_to_string(
                dir.path()
                    .join(format!("ashiato-ai/{default_name}.credential"))
            )
            .expect("default credential exists"),
            "sat_TESTVALUE_0003"
        );
    }
    #[cfg(windows)]
    {
        assert_eq!(
            ashiato_ai_satellite::credential_read(Some(dir.path()), local_name)
                .expect("named credential read")
                .as_deref(),
            Some("sat_TESTVALUE_0002")
        );
        assert_eq!(
            ashiato_ai_satellite::credential_read(Some(dir.path()), default_name)
                .expect("default credential read")
                .as_deref(),
            Some("sat_TESTVALUE_0003")
        );
    }
    ashiato_ai_satellite::credential_clear(Some(dir.path()), local_name).expect("clear local");
    ashiato_ai_satellite::credential_clear(Some(dir.path()), default_name).expect("clear default");
}

#[test]
// Scenario: 入れた資格情報を消せる
fn st27_cli_credential_clear_removes_only_named_value() {
    let dir = config();
    let local_name = "st27-cli-clear-local";
    let default_name = "st27-cli-clear-default";
    assert!(run(
        &["credential", "set", "--credential-name", local_name],
        Some("sat_TESTVALUE_0002\n"),
        dir.path()
    )
    .status
    .success());
    assert!(run(
        &["credential", "set", "--credential-name", default_name],
        Some("sat_TESTVALUE_0003\n"),
        dir.path()
    )
    .status
    .success());
    assert!(run(
        &["credential", "clear", "--credential-name", local_name],
        None,
        dir.path()
    )
    .status
    .success());
    #[cfg(not(windows))]
    assert!(!dir
        .path()
        .join(format!("ashiato-ai/{local_name}.credential"))
        .exists());
    #[cfg(windows)]
    assert_eq!(
        ashiato_ai_satellite::credential_read(Some(dir.path()), local_name)
            .expect("cleared credential read"),
        None
    );
    #[cfg(not(windows))]
    assert_eq!(
        fs::read_to_string(
            dir.path()
                .join(format!("ashiato-ai/{default_name}.credential"))
        )
        .expect("default credential exists"),
        "sat_TESTVALUE_0003"
    );
    #[cfg(windows)]
    assert_eq!(
        ashiato_ai_satellite::credential_read(Some(dir.path()), default_name)
            .expect("default credential read")
            .as_deref(),
        Some("sat_TESTVALUE_0003")
    );
    ashiato_ai_satellite::credential_clear(Some(dir.path()), default_name).expect("clear default");
}

#[test]
// Scenario: 使えない名前は断る
fn st27_cli_rejects_invalid_name_without_creating_storage() {
    let dir = config();
    let output = run(
        &["credential", "set", "--credential-name", "../x"],
        Some("sat_TESTVALUE_0001\n"),
        dir.path(),
    );
    assert!(!output.status.success());
    assert!(!dir.path().join("ashiato-ai").exists());
}

#[test]
// Scenario: 役を指定する引数は受け付けない
fn st27_cli_rejects_as_argument() {
    let dir = config();
    let (listener, server) = make_listener();
    let output = run(
        &["serve", "--server", &server, "--as", "local"],
        None,
        dir.path(),
    );
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("未知の引数: --as"));
    assert!(!stderr.contains("local"));
    assert_no_connection(&listener);
}

#[test]
// Scenario: 引数や環境変数で渡した資格情報は使わない
fn st27_cli_rejects_credential_argument_and_missing_stored_value() {
    let dir = config();
    let missing_name = "st27-cli-missing";
    let (listener, server) = make_listener();
    let output = run(
        &[
            "serve",
            "--server",
            &server,
            "--credential=sat_TESTVALUE_0004",
        ],
        None,
        dir.path(),
    );
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("未知の引数: --credential"));
    assert!(!stderr.contains("sat_TESTVALUE_0004"));
    assert_no_connection(&listener);
    let (listener, server) = make_listener();
    let output = run(
        &[
            "serve",
            "--server",
            &server,
            "--credential",
            "sat_TESTVALUE_0004",
        ],
        None,
        dir.path(),
    );
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("未知の引数: --credential"));
    assert!(!stderr.contains("sat_TESTVALUE_0004"));
    assert_no_connection(&listener);
    let (listener, server) = make_listener();
    let output = Command::new(std::env::var("CARGO_BIN_EXE_ashiato-ai").expect("binary path"))
        .args([
            "serve",
            "--server",
            &server,
            "--credential-name",
            missing_name,
            "--config-dir",
        ])
        .arg(dir.path())
        .env("ASHIATO_AI_CREDENTIAL", "sat_TESTVALUE_0004")
        .output()
        .expect("binary exits");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("資格情報が無い"));
    assert!(!stderr.contains("sat_TESTVALUE_0004"));
    assert_no_connection(&listener);
}

#[cfg(unix)]
#[test]
// Scenario: 持ち主のほかも読めるファイルの資格情報は読まない
fn st27_cli_rejects_broad_credential_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let dir = config();
    assert!(run(
        &["credential", "set"],
        Some("sat_TESTVALUE_0001\n"),
        dir.path()
    )
    .status
    .success());
    fs::set_permissions(
        dir.path().join("ashiato-ai/default.credential"),
        fs::Permissions::from_mode(0o644),
    )
    .expect("set credential permissions");
    let (listener, server) = make_listener();
    let output = run(&["serve", "--server", &server], None, dir.path());
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("権限"));
    assert!(!stderr.contains("sat_TESTVALUE_0001"));
    assert_no_connection(&listener);
}

#[test]
// Scenario: 平文の接続先では AI の衛星が起動しない
fn st27_cli_rejects_cleartext_off_loopback_before_credential_read() {
    let dir = config();
    let (listener, server) = make_non_loopback_listener();
    let output = run(&["serve", "--server", &server], None, dir.path());
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("暗号化されていない"));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("sat_TESTVALUE_"));
    assert_no_connection(&listener);
}

#[test]
// Scenario: loopback への平文と https の接続先は受け付ける
fn st27_cli_accepts_loopback_http_and_https_urls() {
    for (url, accepted) in [
        ("http://127.0.0.1:8080", true),
        ("http://example.invalid", false),
        ("http://example.test:8787/x", false),
        ("HTTP://s01.lan", false),
        ("http://127.0.0.1@evil.example", false),
        ("http://[::1]:8080", true),
        ("http://localhost:8080/", true),
        ("https://example.invalid", true),
        ("https://example.test", true),
    ] {
        let result = ashiato_ai_satellite::validate_server_url(url);
        assert_eq!(result.is_ok(), accepted, "{url}: {result:?}");
    }
}
