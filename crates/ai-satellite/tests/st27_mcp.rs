use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;

fn server(body: serde_json::Value, status: u16) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("request");
        let mut request = Vec::new();
        let mut byte = [0; 1];
        while stream.read_exact(&mut byte).is_ok() {
            request.push(byte[0]);
            if request.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let text = serde_json::to_string(&body).expect("body JSON");
        let reason = if status == 200 { "OK" } else { "Unauthorized" };
        write!(
            stream,
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        )
        .expect("response");
        String::from_utf8_lossy(&request).into_owned()
    });
    (url, handle)
}

fn server_responses(responses: Vec<(serde_json::Value, u16)>) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    let handle = std::thread::spawn(move || {
        for (body, status) in responses {
            let (mut stream, _) = listener.accept().expect("request");
            let mut request = Vec::new();
            let mut byte = [0; 1];
            while stream.read_exact(&mut byte).is_ok() {
                request.push(byte[0]);
                if request.ends_with(b"\r\n\r\n") {
                    break;
                }
            }
            let text = serde_json::to_string(&body).expect("body JSON");
            let reason = if status == 200 { "OK" } else { "Unauthorized" };
            write!(
                stream,
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            )
            .expect("response");
        }
    });
    (url, handle)
}

fn config() -> tempfile::TempDir {
    tempfile::tempdir().expect("config")
}

fn run_serve(config: &Path, server: &str, input: &str) -> std::process::Output {
    let mut child = Command::new(std::env::var("CARGO_BIN_EXE_ashiato-ai").expect("binary"))
        .args(["serve", "--server", server, "--config-dir"])
        .arg(config)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child.stdin.take().expect("stdin").write_all(input.as_bytes()).expect("input");
    child.wait_with_output().expect("output")
}

#[test]
fn st27_mcp_initialize_returns_protocol_version() {
    let (url, request) = server(
        serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
        200,
    );
    let dir = config();
    ashiato_ai_satellite::credential_set(Some(dir.path()), "default", "sat_TESTVALUE_0001").unwrap();
    let output = run_serve(dir.path(), &url, "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-03-26\"}}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n");
    let _ = request.join().expect("request thread");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(serde_json::from_str::<serde_json::Value>(lines[0]).unwrap()["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(serde_json::from_str::<serde_json::Value>(lines[1]).unwrap()["result"]["tools"][0]["name"], "whoami");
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
    assert_eq!(response["result"]["isError"], true);
}

#[test]
fn st27_mcp_tools_call_unknown_is_error() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nope"}}),
    );
    assert_eq!(response["result"]["isError"], true);
    assert!(response["result"]["content"][0]["text"].as_str().unwrap().contains('ツ'));
}

#[test]
fn st27_mcp_responses_serialize_as_one_json_line() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"ping"}),
    );
    let line = serde_json::to_string(&response).unwrap();
    assert!(!line.contains('\n'));
    assert!(line.starts_with('{'));
}

#[cfg(unix)]
#[test]
// Scenario: AI の衛星はネットワークで待ち受けない
fn st27_mcp_does_not_bind_a_listener() {
    let (url, request) = server(
        serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
        200,
    );
    let dir = config();
    ashiato_ai_satellite::credential_set(Some(dir.path()), "default", "sat_TESTVALUE_0008").unwrap();
    let mut child = Command::new(std::env::var("CARGO_BIN_EXE_ashiato-ai").expect("binary"))
        .args(["serve", "--server", &url, "--config-dir"])
        .arg(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let _ = request.join();

    let mut sockets = std::collections::HashSet::new();
    for entry in std::fs::read_dir(format!("/proc/{}/fd", child.id())).expect("fd directory") {
        let path = entry.expect("fd entry").path();
        if let Ok(target) = std::fs::read_link(path) {
            let target = target.to_string_lossy();
            if let Some(inode) = target.strip_prefix("socket:[").and_then(|v| v.strip_suffix(']')) {
                sockets.insert(inode.to_owned());
            }
        }
    }
    let listeners = ["tcp", "tcp6"]
        .into_iter()
        .map(|table| std::fs::read_to_string(format!("/proc/{}/net/{table}", child.id())).unwrap_or_default())
        .flat_map(|text| text.lines().skip(1).map(str::to_owned).collect::<Vec<_>>())
        .filter(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            fields.get(3) == Some(&"0A") && fields.get(9).is_some_and(|inode| sockets.contains(*inode))
        })
        .count();
    assert_eq!(listeners, 0);
    child.kill().expect("stop");
    child.wait().expect("wait");
}

#[test]
// Scenario: 外部 AI の資格情報を設定すると、外部 AI として読む
fn st27_mcp_external_role_comes_from_me() {
    let (url, request) = server(
        serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
        200,
    );
    let session = ashiato_ai_satellite::connect(&url, "sat_TESTVALUE_0002").unwrap();
    assert_eq!(session.role_name(), "external");
    let _ = request.join();
}

#[test]
// Scenario: ローカル AI の資格情報を設定すると、ローカル AI として読む
fn st27_mcp_local_role_comes_from_me() {
    let (url, request) = server(
        serde_json::json!({"satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},"api_versions":[]}),
        200,
    );
    let session = ashiato_ai_satellite::connect(&url, "sat_TESTVALUE_0003").unwrap();
    assert_eq!(session.role_name(), "local");
    let _ = request.join();
}

#[test]
// Scenario: AI でない衛星の資格情報では動かない
fn st27_mcp_non_ai_satellite_stops_before_mcp() {
    let (url, request) = server(
        serde_json::json!({"satellite":{"id":"ashiato.booklog","name":"読書ログ"},"api_versions":[]}),
        200,
    );
    let error = ashiato_ai_satellite::connect(&url, "sat_TESTVALUE_0004").unwrap_err();
    assert!(error.to_string().contains("読書ログ"));
    let _ = request.join();
}

#[test]
fn st27_mcp_unauthorized_startup_is_rejected() {
    let (url, request) = server(serde_json::json!({"error":"unauthorized"}), 401);
    let error = ashiato_ai_satellite::connect(&url, "sat_TESTVALUE_0005").unwrap_err();
    assert!(error.to_string().contains("資格情報が認められない"));
    let _ = request.join();
}

#[test]
fn st27_mcp_unreachable_startup_is_rejected() {
    let error = ashiato_ai_satellite::connect("http://127.0.0.1:1", "sat_TESTVALUE_0006").unwrap_err();
    assert!(error.to_string().contains("本体に届かない"));
}

#[test]
// Scenario: 動いている途中で資格情報が取り消されると、以後のツールはエラーになる
fn st27_mcp_revocation_blocks_the_current_and_future_tools() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let (url, server_thread) = server_responses(vec![(me, 200), (serde_json::json!({"error":"unauthorized"}), 401)]);
    let mut session = ashiato_ai_satellite::connect(&url, "sat_TESTVALUE_0007").unwrap();
    let first = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"whoami"}}));
    assert_eq!(first["result"]["isError"], true);
    assert!(first["result"]["content"][0]["text"].as_str().unwrap().contains("資格情報が認められない"));
    let second = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"whoami"}}));
    assert_eq!(second["result"]["isError"], true);
    server_thread.join().expect("server thread");
}
