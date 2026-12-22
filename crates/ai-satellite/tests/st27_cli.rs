// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
use std::fs;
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
    let node = resolve
        .iter()
        .find(|node| node["id"] == package_id)
        .expect("AI satellite resolve node");
    let dependency_ids = node["deps"].as_array().expect("dependencies");
    let server_id = metadata["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .find(|package| package["name"] == "ashiato-server")
        .and_then(|package| package["id"].as_str());
    assert!(!dependency_ids
        .iter()
        .any(|dependency| dependency["pkg"].as_str() == server_id));
}

#[test]
// Scenario: 資格情報を入れるコマンドは値を出さない
fn st27_cli_credential_set_stores_without_echoing() {
    let dir = config();
    let output = run(
        &["credential", "set"],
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
    assert_eq!(
        fs::read_to_string(dir.path().join("ashiato-ai/default.credential"))
            .expect("credential exists"),
        "sat_TESTVALUE_0001"
    );
}

#[test]
// Scenario: 名前を付ければ、別の資格情報を別の置き場に入れられる
fn st27_cli_named_credentials_are_separate() {
    let dir = config();
    assert!(run(
        &["credential", "set", "--credential-name", "local-app"],
        Some("sat_TESTVALUE_0002\n"),
        dir.path()
    )
    .status
    .success());
    assert!(run(
        &["credential", "set"],
        Some("sat_TESTVALUE_0003\n"),
        dir.path()
    )
    .status
    .success());
    assert_eq!(
        fs::read_to_string(dir.path().join("ashiato-ai/local-app.credential"))
            .expect("named credential exists"),
        "sat_TESTVALUE_0002"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("ashiato-ai/default.credential"))
            .expect("default credential exists"),
        "sat_TESTVALUE_0003"
    );
}

#[test]
// Scenario: 入れた資格情報を消せる
fn st27_cli_credential_clear_removes_only_named_value() {
    let dir = config();
    assert!(run(
        &["credential", "set", "--credential-name", "local-app"],
        Some("sat_TESTVALUE_0002\n"),
        dir.path()
    )
    .status
    .success());
    assert!(run(
        &["credential", "set"],
        Some("sat_TESTVALUE_0003\n"),
        dir.path()
    )
    .status
    .success());
    assert!(run(
        &["credential", "clear", "--credential-name", "local-app"],
        None,
        dir.path()
    )
    .status
    .success());
    assert!(!dir.path().join("ashiato-ai/local-app.credential").exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("ashiato-ai/default.credential"))
            .expect("default credential exists"),
        "sat_TESTVALUE_0003"
    );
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
    assert!(!run(
        &[
            "serve",
            "--server",
            "http://127.0.0.1:8080",
            "--as",
            "local"
        ],
        None,
        dir.path()
    )
    .status
    .success());
}

#[test]
// Scenario: 引数や環境変数で渡した資格情報は使わない
fn st27_cli_rejects_credential_argument_and_missing_stored_value() {
    let dir = config();
    assert!(!run(
        &[
            "serve",
            "--server",
            "http://127.0.0.1:8080",
            "--credential",
            "sat_TESTVALUE_0004"
        ],
        None,
        dir.path()
    )
    .status
    .success());
    let output = Command::new(std::env::var("CARGO_BIN_EXE_ashiato-ai").expect("binary path"))
        .args(["serve", "--server", "http://127.0.0.1:8080", "--config-dir"])
        .arg(dir.path())
        .env("ASHIATO_AI_CREDENTIAL", "sat_TESTVALUE_0004")
        .output()
        .expect("binary exits");
    assert!(!output.status.success());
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
    .unwrap();
    let output = run(
        &["serve", "--server", "http://127.0.0.1:8080"],
        None,
        dir.path(),
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("権限"));
}

#[test]
// Scenario: 平文の接続先では AI の衛星が起動しない
fn st27_cli_rejects_cleartext_off_loopback_before_credential_read() {
    let dir = config();
    let output = run(
        &["serve", "--server", "http://ashiato.example.test:8080"],
        None,
        dir.path(),
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("暗号化されていない"));
}

#[test]
// Scenario: loopback への平文と https の接続先は受け付ける
fn st27_cli_accepts_loopback_http_and_https_urls() {
    for url in [
        "http://127.0.0.1:8080",
        "http://localhost:8080",
        "http://[::1]:8080",
        "https://ashiato.example.ts.net",
    ] {
        assert!(
            ashiato_ai_satellite::validate_server_url(url).is_ok(),
            "{url}"
        );
    }
}
