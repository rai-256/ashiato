// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services

mod support;

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use support::{server, server_responses, Request};

fn config() -> tempfile::TempDir {
    tempfile::tempdir().expect("config")
}

fn run_serve(config: &Path, state: &Path, server: &str, input: &str) -> std::process::Output {
    let mut child = Command::new(std::env::var("CARGO_BIN_EXE_ashiato-ai").expect("binary"))
        .args(["serve", "--server", server, "--config-dir"])
        .arg(config)
        .args(["--state-dir"])
        .arg(state)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("input");
    child.wait_with_output().expect("output")
}

fn assert_startup_failure(output: &std::process::Output, reason: &str) {
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains(reason));
    assert!(output.stdout.is_empty());
}

fn assert_me_request(request: &Request, credential: &str) {
    assert_eq!(request.path, "/satellite/v1/me");
    assert_eq!(request.authorization.as_deref(), Some(credential));
}

#[test]
fn st27_mcp_initialize_returns_protocol_version() {
    let test_server = server(
        serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
        200,
    );
    let dir = config();
    ashiato_ai_satellite::credential_set(Some(dir.path()), "default", "sat_TESTVALUE_0001")
        .expect("credential");
    let output = run_serve(
        dir.path(),
        dir.path(),
        &test_server.url,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-03-26\"}}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
    );
    let requests = test_server.requests.join().expect("request thread");
    assert_eq!(requests.len(), 1);
    assert_me_request(&requests[0], "Bearer sat_TESTVALUE_0001");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout");
    let lines: Vec<_> = stdout.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(lines[0]).expect("JSON")["result"]
            ["protocolVersion"],
        "2025-03-26"
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(lines[1]).expect("JSON")["result"]["tools"][0]
            ["name"],
        "whoami"
    );
}

#[test]
fn st27_mcp_tools_list_contains_whoami() {
    assert!(ashiato_ai_satellite::mcp_tool_names().contains(&"whoami"));
}

#[test]
fn st27_mcp_unknown_method_is_not_found() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"unknown"}),
    );
    assert_eq!(response["error"]["code"], -32601);
}

#[test]
fn st27_mcp_initialized_notification_has_no_response() {
    assert!(ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
    )
    .is_null());
    assert!(ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","method":"notifications/cancelled"}),
    )
    .is_null());
}

#[test]
fn st27_mcp_ping_returns_empty_result() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":"p","method":"ping"}),
    );
    assert_eq!(response["result"], serde_json::json!({}));
}

#[test]
fn st27_mcp_prompts_list_is_empty() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"prompts/list"}),
    );
    assert_eq!(response["result"]["prompts"], serde_json::json!([]));
}

#[test]
fn st27_mcp_prompts_get_unknown_is_error() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"prompts/get","params":{"name":"QS-1"}}),
    );
    assert_eq!(response["error"]["code"], -32602);
    assert!(response.get("result").is_none());
}

#[test]
fn st27_mcp_tools_call_unknown_is_error() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nope"}}),
    );
    assert_eq!(response["result"]["isError"], true);
    assert!(response["result"]["content"][0]["text"]
        .as_str()
        .expect("text")
        .contains('ツ'));
}

#[test]
fn st27_mcp_responses_serialize_as_one_json_line() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"ping"}),
    );
    let line = serde_json::to_string(&response).expect("JSON");
    assert!(!line.contains('\n'));
    assert!(line.starts_with('{'));
}

#[cfg(target_os = "linux")]
#[test]
// Scenario: AI の衛星はネットワークで待ち受けない
fn st27_mcp_does_not_bind_a_listener() {
    let test_server = server(
        serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
        200,
    );
    let dir = config();
    ashiato_ai_satellite::credential_set(Some(dir.path()), "default", "sat_TESTVALUE_0008")
        .expect("credential");
    let mut child = Command::new(std::env::var("CARGO_BIN_EXE_ashiato-ai").expect("binary"))
        .args(["serve", "--server", &test_server.url, "--config-dir"])
        .arg(dir.path())
        .args(["--state-dir"])
        .arg(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}\n")
        .expect("input");
    let pid = child.id();
    let _ = test_server.requests.join().expect("request thread");

    let sockets = std::fs::read_dir(format!("/proc/{pid}/fd")).expect("fd directory");
    let mut socket_inodes = std::collections::HashSet::new();
    for entry in sockets {
        let path = entry.expect("fd entry").path();
        if let Ok(target) = std::fs::read_link(path) {
            let target = target.to_string_lossy();
            if let Some(inode) = target
                .strip_prefix("socket:[")
                .and_then(|v| v.strip_suffix(']'))
            {
                socket_inodes.insert(inode.to_owned());
            }
        }
    }
    let listeners = ["tcp", "tcp6"]
        .into_iter()
        .map(|table| {
            std::fs::read_to_string(format!("/proc/{pid}/net/{table}")).expect("proc tcp table")
        })
        .flat_map(|text| text.lines().skip(1).map(str::to_owned).collect::<Vec<_>>())
        .filter(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            fields.get(3) == Some(&"0A")
                && fields
                    .get(9)
                    .is_some_and(|inode| socket_inodes.contains(*inode))
        })
        .count();
    assert_eq!(listeners, 0);
    drop(stdin);
    child.kill().expect("stop");
    child.wait().expect("wait");
}

fn assert_whoami_role(role_id: &str, expected: &str, credential: &str) {
    let me = serde_json::json!({"satellite":{"id":role_id,"name":"AI"},"api_versions":[]});
    let test_server = server_responses(vec![(me.clone(), 200), (me, 200)]);
    let dir = config();
    ashiato_ai_satellite::credential_set(Some(dir.path()), "default", credential)
        .expect("credential");
    let output = run_serve(dir.path(), dir.path(), &test_server.url, "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"whoami\"}}\n");
    let requests = test_server.requests.join().expect("request thread");
    assert!(output.status.success());
    let response: serde_json::Value = serde_json::from_slice(&output.stdout).expect("response");
    assert_eq!(response["result"]["as"], expected);
    assert_eq!(requests.len(), 2);
}

#[test]
fn st27_mcp_external_role_is_in_whoami_response() {
    assert_whoami_role("ashiato.ai-external", "external", "sat_TESTVALUE_0001");
}

#[test]
fn st27_mcp_local_role_is_in_whoami_response() {
    assert_whoami_role("ashiato.ai-local", "local", "sat_TESTVALUE_0001");
}

#[test]
fn st27_mcp_non_ai_satellite_stops_before_mcp() {
    let test_server = server(
        serde_json::json!({"satellite":{"id":"ashiato.booklog","name":"読書ログ"},"api_versions":[]}),
        200,
    );
    let dir = config();
    ashiato_ai_satellite::credential_set(Some(dir.path()), "default", "sat_TESTVALUE_0001")
        .expect("credential");
    let output = run_serve(
        dir.path(),
        dir.path(),
        &test_server.url,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
    );
    let requests = test_server.requests.join().expect("request thread");
    assert_startup_failure(&output, "読書ログ");
    assert_eq!(requests.len(), 1);
    assert_me_request(&requests[0], "Bearer sat_TESTVALUE_0001");
}

#[test]
fn st27_mcp_unauthorized_startup_is_rejected() {
    let test_server = server(serde_json::json!({"error":"unauthorized"}), 401);
    let dir = config();
    ashiato_ai_satellite::credential_set(Some(dir.path()), "default", "sat_TESTVALUE_0001")
        .expect("credential");
    let output = run_serve(
        dir.path(),
        dir.path(),
        &test_server.url,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
    );
    let requests = test_server.requests.join().expect("request thread");
    assert_startup_failure(&output, "資格情報が認められない");
    assert_eq!(requests.len(), 1);
    assert_me_request(&requests[0], "Bearer sat_TESTVALUE_0001");
}

#[test]
fn st27_mcp_unreachable_startup_is_rejected() {
    let dir = config();
    ashiato_ai_satellite::credential_set(Some(dir.path()), "default", "sat_TESTVALUE_0001")
        .expect("credential");
    let output = run_serve(
        dir.path(),
        dir.path(),
        "http://127.0.0.1:1",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
    );
    assert_startup_failure(&output, "本体に届かない");
}

#[test]
fn st27_mcp_revocation_blocks_the_current_and_future_tools() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let test_server = server_responses(vec![
        (me, 200),
        (serde_json::json!({"error":"unauthorized"}), 401),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0001").expect("connect");
    let first = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"whoami"}}));
    assert_eq!(first["result"]["isError"], true);
    assert!(first["result"]["content"][0]["text"]
        .as_str()
        .expect("text")
        .contains("資格情報が認められない"));
    let second = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"whoami"}}));
    assert_eq!(second["result"]["isError"], true);
    assert!(second["result"]["content"][0]["text"]
        .as_str()
        .expect("text")
        .contains("資格情報が認められない"));
    let requests = test_server.requests.join().expect("server thread");
    assert_eq!(requests.len(), 2);
    assert!(requests
        .iter()
        .all(|request| request.path == "/satellite/v1/me"));
}

#[test]
// Scenario: 動いている途中で資格情報が取り消されると、以後のツールはエラーになる
fn st27_mcp_serve_keeps_revocation_error_without_calling_the_server_again() {
    let me = serde_json::json!({
        "satellite": {"id": "ashiato.ai-external", "name": "外部 AI"},
        "api_versions": []
    });
    let test_server = server_responses(vec![
        (me, 200),
        (serde_json::json!({"error":"unauthorized"}), 401),
    ]);
    let dir = config();
    ashiato_ai_satellite::credential_set(Some(dir.path()), "default", "sat_TESTVALUE_0010")
        .expect("credential");
    let output = run_serve(
        dir.path(),
        dir.path(),
        &test_server.url,
        concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"whoami\"}}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"whoami\"}}\n"
        ),
    );
    let requests = test_server.requests.join().expect("request thread");
    assert!(output.status.success());
    let responses: Vec<_> = String::from_utf8(output.stdout)
        .expect("stdout")
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("response"))
        .collect();
    assert_eq!(responses.len(), 2);
    for response in responses {
        assert_eq!(response["result"]["isError"], true);
        assert!(response["result"]["content"][0]["text"]
            .as_str()
            .expect("text")
            .contains("資格情報が認められない"));
    }
    assert_eq!(requests.len(), 2);
    assert!(requests
        .iter()
        .all(|request| request.path == "/satellite/v1/me"));
}

#[test]
fn st27_mcp_session_does_not_respond_to_tool_notification() {
    let me = serde_json::json!({
        "satellite": {"id": "ashiato.ai-external", "name": "外部 AI"},
        "api_versions": []
    });
    let test_server = server(me, 200);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0011").expect("connect");
    let response = session.dispatch(serde_json::json!({
        "jsonrpc": "2.0",
        "method": "tools/call",
        "params": {"name": "nope"}
    }));
    assert!(response.is_null());
    let requests = test_server.requests.join().expect("request thread");
    assert_eq!(requests.len(), 1);
}
