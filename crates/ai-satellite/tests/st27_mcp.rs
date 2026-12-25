// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
#![allow(clippy::unwrap_used)]

mod support;

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use support::{server, server_responses, Request};

fn config() -> tempfile::TempDir {
    tempfile::tempdir().expect("config")
}

fn run_serve_with_name(
    config: &Path,
    state: &Path,
    server: &str,
    input: &str,
    credential_name: &str,
) -> std::process::Output {
    let mut child = Command::new(std::env::var("CARGO_BIN_EXE_ashiato-ai").expect("binary"))
        .args([
            "serve",
            "--server",
            server,
            "--credential-name",
            credential_name,
            "--config-dir",
        ])
        .arg(config)
        .args(["--state-dir"])
        .arg(state)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    // A rejected startup may exit before it reads stdin.  BrokenPipe is then
    // expected and must not hide the startup assertion below.
    let _ = child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes());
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

fn session_with_state(
    test_server: &support::TestServer,
    state: &Path,
) -> ashiato_ai_satellite::SatelliteSession {
    ashiato_ai_satellite::connect_with_state_dir(
        &test_server.url,
        "sat_TESTVALUE_LOCAL_0001",
        state,
    )
    .expect("connect")
}

fn empty_tool_server() -> support::TestServer {
    let body = serde_json::json!({
        "satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},
        "api_versions":[], "records":[], "stays":[], "places":[], "next_cursor":null
    });
    server_responses((0..256).map(|_| (body.clone(), 200)).collect())
}

#[test]
fn st27_mcp_initialize_returns_protocol_version() {
    let test_server = server(
        serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
        200,
    );
    let dir = config();
    let credential_name = "st27-mcp-initialize"; // gitleaks:allow
    ashiato_ai_satellite::credential_set(Some(dir.path()), credential_name, "sat_TESTVALUE_0001")
        .expect("credential");
    let output = run_serve_with_name(
        dir.path(),
        dir.path(),
        &test_server.url,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-03-26\"}}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
        credential_name,
    );
    let requests = test_server.requests.join().expect("request thread");
    ashiato_ai_satellite::credential_clear(Some(dir.path()), credential_name)
        .expect("credential clear");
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
    assert!(ashiato_ai_satellite::mcp_tool_names().contains(&"read_records"));
    assert!(ashiato_ai_satellite::mcp_tool_names().contains(&"stay_places"));
    assert!(ashiato_ai_satellite::mcp_tool_names().contains(&"place_periods"));
}

#[test]
fn st27_sum_tools_are_listed() {
    let names = ashiato_ai_satellite::mcp_tool_names();
    for name in [
        "place_time",
        "phone_app_time",
        "pc_app_time",
        "site_visits",
        "day",
    ] {
        assert!(names.contains(&name), "missing {name}");
    }
}

#[test]
fn st27_tools_read_records_is_listed() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
    );
    let names: Vec<_> = response["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(names.contains(&"read_records"));
    assert!(names.contains(&"stay_places"));
    assert!(names.contains(&"place_periods"));
}

#[test]
fn st27_tools_unknown_tool_is_an_error_without_records() {
    let response = ashiato_ai_satellite::mcp_dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"subjective"}}
    }));
    assert_eq!(response["result"]["isError"], true);
    assert!(response["result"].get("records").is_none());
}

#[test]
// Scenario: 記録を読むツールは、承認された種類の記録を返す
fn st27_tools_read_records_calls_satellite_records() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let record = serde_json::json!({
        "id":"00000000-0000-0000-0000-000000000001", "logical_source":"test", "kind":"location",
        "event_time":"2026-11-10T00:00:00.000000Z", "end_time":null, "tz_offset_min":540,
        "tz_id":"Asia/Tokyo", "origin":"collected", "schema_version":1, "payload":{"v":"sat_TESTVALUE_record"}
    });
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":[record],"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0020").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":2, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"location","from":"2026-11-10"}}
    }));
    assert_eq!(response["result"]["isError"], false);
    assert_eq!(
        response["result"]["structuredContent"]["data"]["records"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let requests = test_server.requests.join().unwrap();
    assert!(requests[1]
        .path
        .starts_with("/satellite/v1/records?kind=location&from=2026-11-10T00%3A00%3A00%2B09%3A00"));
}

#[test]
// Scenario: 記録を読むツールは、承認された種類の記録を返す
fn st27_tools_read_records_returns_three_records_without_continuation() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let records = (1..=3).map(|id| serde_json::json!({
        "id":format!("00000000-0000-0000-0000-{id:012}"), "logical_source":"test", "kind":"location",
        "event_time":format!("2026-11-10T00:0{id}:00.000000Z"), "end_time":null,
        "tz_offset_min":540, "tz_id":"Asia/Tokyo", "origin":"collected", "schema_version":1, "payload":{}
    })).collect::<Vec<_>>();
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0033").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"location","from":"2026-11-10"}}
    }));
    let data = &response["result"]["structuredContent"]["data"];
    assert_eq!(data["records"].as_array().unwrap().len(), 3);
    assert!(data.get("next_page").is_none());
    assert_eq!(test_server.requests.join().unwrap().len(), 2);
}

#[test]
// Scenario: 承認されていない種類は、件数なしで断られる
fn st27_tools_not_approved_does_not_return_records() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let test_server = server_responses(vec![
        (me, 200),
        (serde_json::json!({"error":"not_approved"}), 403),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0021").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":2, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"subjective","from":"2026-11-10"}}
    }));
    assert_eq!(response["result"]["isError"], true);
    assert!(response["result"].get("records").is_none());
    assert!(response["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("subjective"));
    test_server.requests.join().unwrap();
}

#[test]
// Scenario: 量の多い種類で 7 日を越える期間は、本体にリクエストを出さずに断る
fn st27_tools_period_limit_is_checked_before_request() {
    let test_server = server(
        serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
        200,
    );
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0025").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"read_records","arguments":{
            "kind":"location", "from":"2026-11-01T00:00:00+09:00", "to":"2026-11-09T00:00:00+09:00"
        }}
    }));
    assert_eq!(response["result"]["isError"], true);
    assert!(response["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains('7'));
    assert_eq!(test_server.requests.join().unwrap().len(), 1);
}

#[test]
// Scenario: 量の少ない種類は 366 日まで読める
fn st27_tools_small_kind_has_the_longer_limit() {
    let record = |id: usize, date: &str| {
        serde_json::json!({
            "id": format!("00000000-0000-0000-0000-{id:012}"),
            "logical_source":"test", "kind":"subjective", "event_time":format!("{date}T00:00:00.000000Z"),
            "end_time":null, "tz_offset_min":540, "tz_id":"Asia/Tokyo", "origin":"collected",
            "schema_version":1, "payload":{"v":"sat_TESTVALUE_subjective"}
        })
    };
    let test_server = server_responses(vec![
        (
            serde_json::json!({"satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},"api_versions":[]}),
            200,
        ),
        (
            serde_json::json!({"records":[record(1, "2025-12-01"), record(2, "2026-11-30")],"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0026").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"subjective","from":"2025-11-10","to":"2026-11-10"}}
    }));
    assert_eq!(response["result"]["isError"], false);
    assert_eq!(response["result"]["as"], "local");
    assert_eq!(
        response["result"]["structuredContent"]["data"]["records"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(test_server.requests.join().unwrap().len(), 2);
}

#[test]
// Scenario: 古い続きのトークンはエラーになる
fn st27_tools_page_tokens_are_bounded() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let records = (0..200).map(|n| serde_json::json!({
        "id":format!("00000000-0000-0000-0000-{n:012}"), "logical_source":"test", "kind":"location",
        "event_time":format!("2026-11-10T00:{:02}:{:02}.000000Z", n / 60, n % 60),
        "end_time":null, "tz_offset_min":540, "tz_id":"Asia/Tokyo", "origin":"collected", "schema_version":1, "payload":{}
    })).collect::<Vec<_>>();
    let mut responses = vec![(me, 200)];
    for n in 0..17 {
        responses.push((
            serde_json::json!({"records":records,"next_cursor":format!("page-{n}")}),
            200,
        ));
    }
    let test_server = server_responses(responses);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0027").unwrap();
    let mut next_page: Option<serde_json::Value> = None;
    let mut first_token: Option<serde_json::Value> = None;
    for n in 0..17 {
        let mut arguments = serde_json::json!({"kind":"location","from":"2026-11-10"});
        if let Some(token) = next_page.take() {
            if first_token.is_none() {
                first_token = Some(token.clone());
            }
            arguments["next_page"] = token;
        }
        let response = session.dispatch(serde_json::json!({
            "jsonrpc":"2.0", "id":n, "method":"tools/call",
            "params":{"name":"read_records","arguments":arguments}
        }));
        next_page = response["result"]["structuredContent"]["data"]
            .get("next_page")
            .cloned();
    }
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":99, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"location","from":"2026-11-10","next_page":first_token.unwrap()}}
    }));
    assert!(response["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("古い"));
    assert_eq!(ashiato_ai_satellite::page_token_limit(), 16);
}

#[test]
// Scenario: 日本時間の日で渡した期間は、その日の 0 時から次の日の 0 時になる
fn st27_tools_date_argument_uses_japan_midnight() {
    let test_server = server_responses(vec![
        (
            serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
            200,
        ),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0028").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"subjective","from":"2026-11-10"}}
    }));
    assert_eq!(response["result"]["isError"], false);
    let requests = test_server.requests.join().unwrap();
    assert!(requests[1]
        .path
        .contains("from=2026-11-10T00%3A00%3A00%2B09%3A00"));
    assert!(requests[1]
        .path
        .contains("to=2026-11-11T00%3A00%3A00%2B09%3A00"));
}

#[test]
// Scenario: 導いた結果のツールは、本体の結果をそのまま返す
fn st27_tools_derived_tools_are_listed() {
    let stay = serde_json::json!({
        "stay_id":"00000000-0000-0000-0000-000000000001",
        "place_kind":"registered", "place_id":"00000000-0000-0000-0000-000000000002", "place_name":"カフェ"
    });
    let test_server = server_responses(vec![
        (
            serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
            200,
        ),
        (serde_json::json!({"stays":[stay]}), 200),
        (
            serde_json::json!({"since":"2026-11-05","places":[{"place_name":"カフェ","first_day":"2026-11-05","last_day":"2026-11-05","minutes":30}]}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0029").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"stay_places","arguments":{"from":"2026-11-05"}}
    }));
    assert_eq!(
        response["result"]["structuredContent"]["data"]["stays"][0]["place_name"],
        "カフェ"
    );
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":2, "method":"tools/call",
        "params":{"name":"place_periods","arguments":{}}
    }));
    assert_eq!(
        response["result"]["structuredContent"]["data"],
        serde_json::json!({"since":"2026-11-05","places":[{"place_name":"カフェ","first_day":"2026-11-05","last_day":"2026-11-05","minutes":30}]})
    );
    assert_eq!(test_server.requests.join().unwrap().len(), 3);
}

#[test]
fn st27_tools_place_periods_propagates_mid_session_unauthorized() {
    let test_server = server_responses(vec![
        (
            serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
            200,
        ),
        (serde_json::json!({"error":"unauthorized"}), 401),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0032").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"place_periods","arguments":{}}
    }));
    assert!(response["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("資格情報が認められない"));
    assert_eq!(test_server.requests.join().unwrap().len(), 2);
}

#[test]
fn st27_tools_stay_places_reports_generic_unapproved_material() {
    let test_server = server_responses(vec![
        (
            serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
            200,
        ),
        (serde_json::json!({"error":"not_approved"}), 403),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0037").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"stay_places","arguments":{"from":"2026-11-10"}}
    }));
    let message = response["result"]["content"][0]["text"].as_str().unwrap();
    assert!(message.contains("材料の種類（stay・place）のどれかが、この AI に承認されていない"));
}

#[test]
fn st27_tools_read_records_unauthorized_blocks_place_periods() {
    let test_server = server_responses(vec![
        (
            serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
            200,
        ),
        (serde_json::json!({"error":"unauthorized"}), 401),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0036").unwrap();
    let first = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"location","from":"2026-11-10"}}
    }));
    let second = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":2, "method":"tools/call",
        "params":{"name":"place_periods","arguments":{}}
    }));
    for response in [first, second] {
        assert_eq!(response["result"]["isError"], true);
        assert!(response["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("資格情報が認められない"));
    }
    assert_eq!(test_server.requests.join().unwrap().len(), 2);
}

#[test]
fn st27_tools_whoami_remains_listed() {
    assert!(ashiato_ai_satellite::mcp_tool_names().contains(&"whoami"));
}

#[test]
// Scenario: 承認を取り消した後の続きは、記録を返さない
fn st27_tools_page_token_limit_is_sixteen() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let records = (0..450).map(|n| serde_json::json!({
        "id":format!("00000000-0000-0000-0000-{n:012}"), "logical_source":"test", "kind":"location",
        "event_time":format!("2026-11-10T00:{:02}:{:02}.000000Z", n / 60, n % 60),
        "end_time":null, "tz_offset_min":540, "tz_id":"Asia/Tokyo", "origin":"collected", "schema_version":1, "payload":{}
    })).collect::<Vec<_>>();
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
        (serde_json::json!({"error":"not_approved"}), 403),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0030").unwrap();
    let first = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"location","from":"2026-11-10"}}
    }));
    let token = first["result"]["structuredContent"]["data"]["next_page"].clone();
    let second = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":2, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"location","from":"2026-11-10","next_page":token}}
    }));
    assert!(second["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("承認されていない"));
    assert!(second["result"]["structuredContent"]["data"]
        .get("records")
        .is_none());
    assert_eq!(test_server.requests.join().unwrap().len(), 3);
}

#[test]
// Scenario: 200 件を越える分は続きのトークンで返し、続きのたびに本体へ聞き直す
fn st27_tools_read_records_returns_large_results_in_distinct_pages() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-external","name":"外部 AI"},
        "api_versions":[]
    });
    let record = |n: usize| {
        serde_json::json!({
            "id": format!("00000000-0000-0000-0000-{n:012}"),
            "logical_source":"test", "kind":"location",
            "event_time":format!("2026-11-10T00:{:02}:{:02}.000000Z", n / 60, n % 60),
            "end_time":null, "tz_offset_min":540, "tz_id":"Asia/Tokyo",
            "origin":"collected", "schema_version":1,
            "payload":{"v":"sat_TESTVALUE_record"}
        })
    };
    let first_page: Vec<_> = (0..1000).map(record).collect();
    let second_page: Vec<_> = (1000..1450).map(record).collect();
    let mut responses = vec![(me, 200)];
    responses.extend((0..5).map(|_| {
        (
            serde_json::json!({"records":first_page,"next_cursor":"page-2"}),
            200,
        )
    }));
    responses.extend((0..3).map(|_| {
        (
            serde_json::json!({"records":second_page,"next_cursor":null}),
            200,
        )
    }));
    let test_server = server_responses(responses);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0022").unwrap();
    let mut all_ids = Vec::new();
    let mut next_page = None;
    for _ in 0..8 {
        let mut arguments = serde_json::json!({"kind":"location","from":"2026-11-10"});
        if let Some(token) = next_page.take() {
            arguments["next_page"] = token;
        }
        let response = session.dispatch(serde_json::json!({
            "jsonrpc":"2.0", "id":2, "method":"tools/call",
            "params":{"name":"read_records","arguments":arguments}
        }));
        let data = &response["result"]["structuredContent"]["data"];
        let records = data["records"].as_array().unwrap();
        assert!(records.len() <= 200);
        all_ids.extend(
            records
                .iter()
                .map(|record| record["id"].as_str().unwrap().to_owned()),
        );
        next_page = data.get("next_page").cloned();
    }
    assert_eq!(all_ids.len(), 1450);
    assert_eq!(
        all_ids.windows(2).filter(|pair| pair[0] == pair[1]).count(),
        0
    );
    assert!(next_page.is_none());
    assert_eq!(test_server.requests.join().unwrap().len(), 9);
}

#[test]
fn st27_tools_stay_places_returns_large_results_in_distinct_pages() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-external","name":"外部 AI"},
        "api_versions":[]
    });
    let stay = |n: usize| {
        serde_json::json!({
            "stay_id": format!("00000000-0000-0000-0000-{n:012}"),
            "place_kind":"unnamed", "place_id":null, "place_name":null
        })
    };
    let page: Vec<_> = (0..450).map(stay).collect();
    let test_server = server_responses(vec![
        (me, 200),
        (serde_json::json!({"stays":page,"next_cursor":null}), 200),
        (serde_json::json!({"stays":page,"next_cursor":null}), 200),
        (serde_json::json!({"stays":page,"next_cursor":null}), 200),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0023").unwrap();
    let mut all_ids = Vec::new();
    let mut next_page = None;
    for _ in 0..3 {
        let mut arguments = serde_json::json!({"from":"2026-11-10"});
        if let Some(token) = next_page.take() {
            arguments["next_page"] = token;
        }
        let response = session.dispatch(serde_json::json!({
            "jsonrpc":"2.0", "id":2, "method":"tools/call",
            "params":{"name":"stay_places","arguments":arguments}
        }));
        let data = &response["result"]["structuredContent"]["data"];
        let stays = data["stays"].as_array().unwrap();
        assert!(stays.len() <= 200);
        all_ids.extend(
            stays
                .iter()
                .map(|stay| stay["stay_id"].as_str().unwrap().to_owned()),
        );
        next_page = data.get("next_page").cloned();
    }
    assert_eq!(all_ids.len(), 450);
    assert_eq!(
        all_ids.windows(2).filter(|pair| pair[0] == pair[1]).count(),
        0
    );
    assert!(next_page.is_none());
}

#[test]
fn st27_tools_stay_places_continues_after_a_stay_is_removed() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-external","name":"外部 AI"}, "api_versions":[]
    });
    let stay = |n: usize| {
        serde_json::json!({
            "stay_id": format!("00000000-0000-0000-0000-{n:012}"),
            "place_kind":"unnamed", "place_id":null, "place_name":null
        })
    };
    let first: Vec<_> = (0..450).map(stay).collect();
    let mut after_removal = first.clone();
    after_removal.remove(199);
    let test_server = server_responses(vec![
        (me, 200),
        (serde_json::json!({"stays":first,"next_cursor":null}), 200),
        (
            serde_json::json!({"stays":after_removal,"next_cursor":null}),
            200,
        ),
        (
            serde_json::json!({"stays":after_removal,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0034").unwrap();
    let mut next_page = None;
    let mut all_ids = Vec::new();
    for id in 1..=3 {
        let mut arguments = serde_json::json!({"from":"2026-11-10"});
        if let Some(token) = next_page.take() {
            arguments["next_page"] = token;
        }
        let response = session.dispatch(serde_json::json!({
            "jsonrpc":"2.0", "id":id, "method":"tools/call",
            "params":{"name":"stay_places","arguments":arguments}
        }));
        let data = &response["result"]["structuredContent"]["data"];
        all_ids.extend(
            data["stays"]
                .as_array()
                .unwrap()
                .iter()
                .map(|stay| stay["stay_id"].as_str().unwrap().to_owned()),
        );
        next_page = data.get("next_page").cloned();
    }
    assert_eq!(all_ids.len(), 450);
    assert_eq!(
        all_ids.windows(2).filter(|pair| pair[0] == pair[1]).count(),
        0
    );
    assert_eq!(
        all_ids
            .iter()
            .filter(|id| *id == "00000000-0000-0000-0000-000000000199")
            .count(),
        1
    );
    assert!(all_ids.contains(&"00000000-0000-0000-0000-000000000200".to_owned()));
    assert_eq!(test_server.requests.join().unwrap().len(), 4);
}

#[test]
fn st27_tools_stay_places_resets_position_when_following_next_cursor() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-external","name":"外部 AI"}, "api_versions":[]
    });
    let stay = |n: usize| {
        serde_json::json!({
            "stay_id": format!("00000000-0000-0000-0000-{n:012}"),
            "place_kind":"unnamed", "place_id":null, "place_name":null
        })
    };
    let first: Vec<_> = (0..1000).map(stay).collect();
    let second: Vec<_> = (1000..1201).map(stay).collect();
    let mut responses = vec![(me, 200)];
    responses.extend((0..5).map(|_| {
        (
            serde_json::json!({"stays":first,"next_cursor":"page-2"}),
            200,
        )
    }));
    responses.extend((0..2).map(|_| (serde_json::json!({"stays":second,"next_cursor":null}), 200)));
    let test_server = server_responses(responses);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0035").unwrap();
    let mut next_page = None;
    let mut all_ids = Vec::new();
    for id in 1..=7 {
        let mut arguments = serde_json::json!({"from":"2026-11-10"});
        if let Some(token) = next_page.take() {
            arguments["next_page"] = token;
        }
        let response = session.dispatch(serde_json::json!({
            "jsonrpc":"2.0", "id":id, "method":"tools/call",
            "params":{"name":"stay_places","arguments":arguments}
        }));
        let data = &response["result"]["structuredContent"]["data"];
        all_ids.extend(
            data["stays"]
                .as_array()
                .unwrap()
                .iter()
                .map(|stay| stay["stay_id"].as_str().unwrap().to_owned()),
        );
        next_page = data.get("next_page").cloned();
    }
    assert_eq!(all_ids.len(), 1201);
    assert_eq!(
        all_ids.windows(2).filter(|pair| pair[0] == pair[1]).count(),
        0
    );
    assert_eq!(test_server.requests.join().unwrap().len(), 8);
}

#[test]
fn st27_tools_stay_places_resets_position_after_partial_page_transition() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-external","name":"外部 AI"}, "api_versions":[]
    });
    let stay = |n: usize| {
        serde_json::json!({
            "stay_id": format!("00000000-0000-0000-0000-{n:012}"),
            "place_kind":"unnamed", "place_id":null, "place_name":null
        })
    };
    let first: Vec<_> = (0..250).map(stay).collect();
    let second: Vec<_> = (250..400).map(stay).collect();
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"stays":first,"next_cursor":"page-2"}),
            200,
        ),
        (
            serde_json::json!({"stays":first,"next_cursor":"page-2"}),
            200,
        ),
        (serde_json::json!({"stays":second,"next_cursor":null}), 200),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0036").unwrap();
    let mut next_page = None;
    let mut all_ids = Vec::new();
    for id in 1..=2 {
        let mut arguments = serde_json::json!({"from":"2026-11-10"});
        if let Some(token) = next_page.take() {
            arguments["next_page"] = token;
        }
        let response = session.dispatch(serde_json::json!({
            "jsonrpc":"2.0", "id":id, "method":"tools/call",
            "params":{"name":"stay_places","arguments":arguments}
        }));
        let data = &response["result"]["structuredContent"]["data"];
        all_ids.extend(
            data["stays"]
                .as_array()
                .unwrap()
                .iter()
                .map(|stay| stay["stay_id"].as_str().unwrap().to_owned()),
        );
        next_page = data.get("next_page").cloned();
    }
    assert_eq!(all_ids.len(), 400);
    assert_eq!(
        all_ids.windows(2).filter(|pair| pair[0] == pair[1]).count(),
        0
    );
    assert!(all_ids.contains(&"00000000-0000-0000-0000-000000000250".to_owned()));
    assert_eq!(test_server.requests.join().unwrap().len(), 4);
}

#[test]
fn st27_tools_read_records_does_not_return_empty_continuation() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-external","name":"外部 AI"},
        "api_versions":[]
    });
    let record = |n: usize| {
        serde_json::json!({
            "id": format!("00000000-0000-0000-0000-{n:012}"),
            "logical_source":"test", "kind":"location",
            "event_time":format!("2026-11-10T00:00:{n:02}.000000Z"),
            "end_time":null, "tz_offset_min":540, "tz_id":"Asia/Tokyo",
            "origin":"collected", "schema_version":1, "payload":{}
        })
    };
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":(0..200).map(record).collect::<Vec<_>>(),"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0024").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":2, "method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"location","from":"2026-11-10"}}
    }));
    assert!(response["result"]["structuredContent"]["data"]
        .get("next_page")
        .is_none());
    assert_eq!(test_server.requests.join().unwrap().len(), 2);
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
    assert_eq!(response["result"]["prompts"].as_array().unwrap().len(), 10);
}

#[test]
fn st27_mcp_prompts_get_unknown_is_error() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"prompts/get","params":{"name":"QS-11"}}),
    );
    assert_eq!(response["error"]["code"], -32602);
    assert!(response.get("result").is_none());
}

#[test]
// Scenario: ツールを呼ぶと、中身なしの 1 行がログに足される
fn st27_local_tool_call_is_logged_without_record_contents() {
    let server = server_responses(vec![
        (
            serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]}),
            200,
        ),
        (
            serde_json::json!({"records":[{"id":"r1","payload":{"coordinate":"ST27-PROBE-7f3a"}},{"id":"r2"},{"id":"r3"}],"next_cursor":null}),
            200,
        ),
    ]);
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"location","from":"2026-11-10"}}
    }));
    assert_eq!(
        response["result"]["structuredContent"]["data"]["records"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let line = std::fs::read_to_string(state.path().join("calls.jsonl")).unwrap();
    let log: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
    assert_eq!(log["as"], "external");
    assert_eq!(log["tool"], "read_records");
    assert_eq!(
        log["args"],
        serde_json::json!({"kind":"location","from":"2026-11-10"})
    );
    assert_eq!(log["requests"][0]["endpoint"], "/satellite/v1/records");
    assert_eq!(log["requests"][0]["kind"], "location");
    assert_eq!(log["requests"][0]["from"], "2026-11-10T00:00:00+09:00");
    assert_eq!(log["requests"][0]["to"], "2026-11-11T00:00:00+09:00");
    assert_eq!(log["returned"], 3);
    assert_eq!(log["result"], "ok");
    assert!(line.contains("/satellite/v1/records"));
    assert!(!line.contains("ST27-PROBE-7f3a"));
}

#[test]
// Scenario: ログに書けないときは、記録を返さない
fn st27_local_tool_call_returns_no_records_when_log_fails() {
    let server = server_responses(vec![
        (
            serde_json::json!({"satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},"api_versions":[]}),
            200,
        ),
        (
            serde_json::json!({"records":[{"id":"r1"}],"next_cursor":null}),
            200,
        ),
    ]);
    let state_root = tempfile::tempdir().unwrap();
    let state_path = state_root.path().join("state");
    std::fs::write(&state_path, "not a directory").unwrap();
    let mut session = session_with_state(&server, &state_path);
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"read_records","arguments":{"kind":"location","from":"2026-11-10"}}
    }));
    assert_eq!(response["result"]["isError"], true);
    assert!(response["result"].get("data").is_none());
    let response_text = serde_json::to_string(&response).unwrap();
    assert!(response_text.contains("手元のログに書けない"));
    assert!(!response_text.contains("r1"));
}

#[test]
// Scenario: 採点のツールの答えの文はログに残らない
fn st27_local_rating_call_log_omits_answer() {
    let server = {
        let body = serde_json::json!({
            "satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},
            "api_versions":[], "records":[], "stays":[], "places":[], "next_cursor":null
        });
        server_responses((0..25).map(|_| (body.clone(), 200)).collect())
    };
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"record_rating","arguments":{"question":"QS-7","answer":"ST27-ANSWER-PROBE","score":4}}
    }));
    assert_eq!(response["result"]["isError"], false);
    let line = std::fs::read_to_string(state.path().join("calls.jsonl")).unwrap();
    assert!(line.contains("QS-7") && line.contains('4'));
    assert!(!line.contains("ST27-ANSWER-PROBE"));
}

#[test]
// Scenario: 10 問がプロンプトとして一字一句そのまま出る
fn st27_local_prompts_are_the_fixed_question_set() {
    let list = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"prompts/list"}),
    );
    assert_eq!(list["result"]["prompts"].as_array().unwrap().len(), 10);
    let requirements = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/requirements.md"),
    )
    .unwrap();
    let expected: std::collections::BTreeMap<_, _> = requirements
        .lines()
        .filter_map(|line| {
            let columns: Vec<_> = line.split('|').map(str::trim).collect();
            (columns.len() >= 4 && columns[1].starts_with("QS-"))
                .then(|| (columns[1].to_owned(), columns[2].to_owned()))
        })
        .collect();
    for number in 1..=10 {
        let id = format!("QS-{number}");
        let get = ashiato_ai_satellite::mcp_dispatch(serde_json::json!({
            "jsonrpc":"2.0","id":number,"method":"prompts/get","params":{"name":id}
        }));
        assert_eq!(
            get["result"]["messages"][0]["content"]["text"]
                .as_str()
                .unwrap(),
            expected[&id]
        );
    }
}

#[test]
// Scenario: 採点を手元のファイルに 1 行残す
fn st27_local_rating_is_saved_to_ratings_file() {
    let server = empty_tool_server();
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"record_rating","arguments":{"question":"QS-1","answer":"自宅に一番長く居た","score":3}}
    }));
    let line = std::fs::read_to_string(state.path().join("ratings.jsonl")).unwrap();
    let rating: serde_json::Value = serde_json::from_str(line.trim()).unwrap();
    assert_eq!(rating["as"], "local");
    assert_eq!(rating["question"], "QS-1");
    assert_eq!(rating["answer"], "自宅に一番長く居た");
    assert_eq!(rating["score"], 3);
    assert!(rating["at"].is_string() && rating["satellite"].is_string());
}

#[test]
// Scenario: 採点のツールの説明は、本人が点を言ったときだけ呼ぶと書く
fn st27_local_rating_description_requires_the_person_score() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
    );
    let rating = response["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "record_rating")
        .unwrap();
    assert!(rating["description"]
        .as_str()
        .unwrap()
        .contains("本人が点を言ったときだけ呼ぶ。点を AI が付けない"));
}

#[test]
// Scenario: 範囲の外の点と知らない問いは断る
fn st27_local_rating_rejects_unknown_question_and_score() {
    let server = empty_tool_server();
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    for (question, score) in [("QS-1", 6), ("QS-11", 3)] {
        let response = session.dispatch(serde_json::json!({
            "jsonrpc":"2.0","id":1,"method":"tools/call",
            "params":{"name":"record_rating","arguments":{"question":question,"answer":"x","score":score}}
        }));
        assert_eq!(response["result"]["isError"], true);
    }
    assert!(!state.path().join("ratings.jsonl").exists());
}

#[test]
// Scenario: 読んだ記録の中身を手元のファイルに書かない
fn st27_local_files_never_contain_read_record_contents() {
    let server = server_responses((0..256).map(|_| (serde_json::json!({
        "satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},"api_versions":[],
        "records":[{"id":"r1","payload":{"value":"ST27-PROBE-7f3a"}}],"stays":[],"places":[],"next_cursor":null
    }), 200)).collect());
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    for request in [
        serde_json::json!({"name":"read_records","arguments":{"kind":"location","from":"2026-11-10"}}),
        serde_json::json!({"name":"day","arguments":{"from":"2026-11-10"}}),
    ] {
        session.dispatch(
            serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":request}),
        );
    }
    for entry in std::fs::read_dir(state.path()).unwrap() {
        let contents = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        assert!(!contents.contains("ST27-PROBE-7f3a"));
    }
}

#[test]
// Scenario: ツールを呼んでも、衛星向けの API のほかへリクエストを出さない
// Scenario: どのリクエストにも設定した資格情報を付ける
// Scenario: どのツールの応答も、動いている役を持つ
fn st27_local_all_tools_use_only_authenticated_satellite_requests() {
    let server = {
        let body = serde_json::json!({
            "satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},
            "api_versions":[], "records":[], "stays":[], "places":[], "next_cursor":null
        });
        server_responses((0..25).map(|_| (body.clone(), 200)).collect())
    };
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    let calls = [
        ("whoami", serde_json::json!({})),
        (
            "read_records",
            serde_json::json!({"kind":"location","from":"2026-11-10"}),
        ),
        ("stay_places", serde_json::json!({"from":"2026-11-10"})),
        ("place_periods", serde_json::json!({})),
        ("place_time", serde_json::json!({"from":"2026-11-10"})),
        ("phone_app_time", serde_json::json!({"from":"2026-11-10"})),
        ("pc_app_time", serde_json::json!({"from":"2026-11-10"})),
        ("site_visits", serde_json::json!({"from":"2026-11-10"})),
        ("day", serde_json::json!({"from":"2026-11-10"})),
        (
            "record_rating",
            serde_json::json!({"question":"QS-1","answer":"x","score":3}),
        ),
    ];
    for (id, (name, arguments)) in calls.into_iter().enumerate() {
        let response = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":arguments}}));
        assert_eq!(response["result"]["as"], "local");
        assert_eq!(response["result"]["isError"], false, "{name}");
    }
    assert_eq!(
        std::fs::read_to_string(state.path().join("calls.jsonl"))
            .unwrap()
            .lines()
            .count(),
        10
    );
    for request in server.requests.join().unwrap() {
        assert!(matches!(
            request.path.split('?').next().unwrap(),
            "/satellite/v1/me"
                | "/satellite/v1/records"
                | "/satellite/v1/stay-places"
                | "/satellite/v1/place-periods"
        ));
        assert_eq!(
            request.authorization.as_deref(),
            Some("Bearer sat_TESTVALUE_LOCAL_0001")
        );
    }
}

#[test]
// 2 回呼ぶとログが 2 行で、1 行目が書き換わらない（要求「既にある行を書き換えない・消さない」）
fn st27_local_calls_log_is_append_only() {
    let server = empty_tool_server();
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    for id in 1..=2 {
        session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"record_rating","arguments":{"question":format!("QS-{id}"),"answer":"x","score":id}}}));
    }
    let lines: Vec<_> = std::fs::read_to_string(state.path().join("calls.jsonl"))
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("QS-1"));
    assert!(lines[1].contains("QS-2"));
}

#[test]
fn st27_local_continuation_log_offsets_are_cumulative() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},
        "api_versions":[]
    });
    let record = |n: usize| {
        serde_json::json!({
            "id":format!("00000000-0000-0000-0000-{n:012}"),
            "event_time":format!("2026-11-10T00:{:02}:{:02}.000000Z", n / 60, n % 60),
            "payload":{}
        })
    };
    let page = serde_json::json!({
        "records":(0..1000).map(record).collect::<Vec<_>>(),
        "next_cursor":"cursor-2"
    });
    let last_page = serde_json::json!({
        "records":(1000..1300).map(record).collect::<Vec<_>>(),
        "next_cursor":null
    });
    let mut responses = vec![(me, 200)];
    responses.extend((0..6).map(|_| (page.clone(), 200)));
    responses.push((last_page, 200));
    let server = server_responses(responses);
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    let mut next_page = None;
    for id in 1..=7 {
        let mut arguments = serde_json::json!({"kind":"location","from":"2026-11-10"});
        if let Some(token) = next_page.take() {
            arguments["next_page"] = token;
        }
        let response = session.dispatch(serde_json::json!({
            "jsonrpc":"2.0","id":id,"method":"tools/call",
            "params":{"name":"read_records","arguments":arguments}
        }));
        next_page = response["result"]["structuredContent"]["data"]
            .get("next_page")
            .cloned();
    }
    let logs: Vec<_> = std::fs::read_to_string(state.path().join("calls.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect();
    assert_eq!(logs.len(), 7);
    assert!(logs[0]["args"].get("offset").is_none());
    assert_eq!(logs[1]["args"]["offset"], 200);
    assert_eq!(logs[2]["args"]["offset"], 400);
    assert_eq!(logs[3]["args"]["offset"], 600);
    assert_eq!(logs[4]["args"]["offset"], 800);
    assert_eq!(logs[5]["args"]["offset"], 1000);
    assert_eq!(logs[6]["args"]["offset"], 1200);
}

#[test]
// Scenario: 続きの呼び出しの行から、元の呼び出しと何件目からが引ける
fn st27_continuation_logs_keep_each_period_offset() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-external","name":"外部 AI"},
        "api_versions":[]
    });
    let records = |day: &str| {
        (0..450)
            .map(|n| {
                serde_json::json!({
                    "id":format!("00000000-0000-0000-0000-{n:012}"),
                    "event_time":format!("{day}T00:{:02}:{:02}.000000Z", n / 60, n % 60),
                    "payload":{}
                })
            })
            .collect::<Vec<_>>()
    };
    let page = |day: &str| {
        (
            serde_json::json!({"records":records(day),"next_cursor":null}),
            200,
        )
    };
    let server = server_responses(vec![
        (me, 200),
        page("2026-11-10"),
        page("2026-11-11"),
        page("2026-11-11"),
        page("2026-11-10"),
    ]);
    let state = tempfile::tempdir().unwrap();
    let mut session = ashiato_ai_satellite::connect_with_state_dir(
        &server.url,
        "sat_TESTVALUE_EXTERNAL_0001",
        state.path(),
    )
    .unwrap();

    let call = |session: &mut ashiato_ai_satellite::SatelliteSession, id, from, next_page| {
        let mut arguments = serde_json::json!({"kind":"subjective","from":from});
        if let Some(token) = next_page {
            arguments["next_page"] = token;
        }
        session.dispatch(serde_json::json!({
            "jsonrpc":"2.0", "id":id, "method":"tools/call",
            "params":{"name":"read_records","arguments":arguments}
        }))
    };

    let first = call(&mut session, 1, "2026-11-10", None);
    let second = call(&mut session, 2, "2026-11-11", None);
    let _ = call(
        &mut session,
        3,
        "2026-11-11",
        Some(second["result"]["structuredContent"]["data"]["next_page"].clone()),
    );
    let _ = call(
        &mut session,
        4,
        "2026-11-10",
        Some(first["result"]["structuredContent"]["data"]["next_page"].clone()),
    );

    let logs: Vec<_> = std::fs::read_to_string(state.path().join("calls.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect();
    assert_eq!(logs.len(), 4);
    assert_eq!(logs[2]["args"]["kind"], "subjective");
    assert_eq!(logs[2]["args"]["from"], "2026-11-11");
    assert_eq!(logs[2]["args"]["offset"], 200);
    assert_eq!(logs[2]["returned"], 200);
    assert_eq!(logs[3]["args"]["kind"], "subjective");
    assert_eq!(logs[3]["args"]["from"], "2026-11-10");
    assert_eq!(logs[3]["args"]["offset"], 200);
    assert_eq!(logs[3]["returned"], 200);
}

#[test]
fn st27_local_returned_count_uses_contract_rows() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},
        "api_versions":[]
    });
    let place_periods = serde_json::json!({
        "since":"2026-11-01",
        "places":[{"place_id":"p1"},{"place_id":"p2"}]
    });
    let server = server_responses(vec![(me, 200), (place_periods, 200)]);
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"place_periods","arguments":{}}
    }));
    let log: serde_json::Value = serde_json::from_str(
        std::fs::read_to_string(state.path().join("calls.jsonl"))
            .unwrap()
            .trim(),
    )
    .unwrap();
    assert_eq!(log["returned"], 2);
}

#[test]
fn st27_local_stay_continuation_offset_is_cumulative() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},
        "api_versions":[]
    });
    let stay = |n: usize| {
        serde_json::json!({
            "stay_id": format!("stay-{n}"),
            "place_kind": null,
            "place_id": null,
            "place_name": null
        })
    };
    let page = serde_json::json!({
        "stays": (0..1000).map(stay).collect::<Vec<_>>(),
        "next_cursor":"cursor-2"
    });
    let last_page = serde_json::json!({
        "stays": (1000..1300).map(stay).collect::<Vec<_>>(),
        "next_cursor":null
    });
    let mut responses = vec![(me, 200)];
    responses.extend((0..6).map(|_| (page.clone(), 200)));
    responses.push((last_page, 200));
    let server = server_responses(responses);
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    let mut next_page = None;
    for id in 1..=7 {
        let mut arguments = serde_json::json!({"from":"2026-11-10"});
        if let Some(token) = next_page.take() {
            arguments["next_page"] = token;
        }
        let response = session.dispatch(serde_json::json!({
            "jsonrpc":"2.0","id":id,"method":"tools/call",
            "params":{"name":"stay_places","arguments":arguments}
        }));
        assert_eq!(response["result"]["isError"], false, "{response}");
        next_page = response["result"]["structuredContent"]["data"]
            .get("next_page")
            .cloned();
    }
    let logs: Vec<_> = std::fs::read_to_string(state.path().join("calls.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect();
    assert_eq!(logs.len(), 7);
    for (index, expected) in [
        None,
        Some(200),
        Some(400),
        Some(600),
        Some(800),
        Some(1000),
        Some(1200),
    ]
    .into_iter()
    .enumerate()
    {
        match expected {
            Some(offset) => assert_eq!(logs[index]["args"]["offset"], offset),
            None => assert!(logs[index]["args"].get("offset").is_none()),
        }
    }
}

#[test]
fn st27_local_day_returned_count_includes_returned_records() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-local","name":"ローカル AI"},
        "api_versions":[]
    });
    let body = serde_json::json!({
        "records":[{"id":"r1"}],
        "stays":[],
        "next_cursor":null
    });
    let mut responses = vec![(me, 200)];
    responses.extend((0..15).map(|_| (body.clone(), 200)));
    let server = server_responses(responses);
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"day","arguments":{"from":"2026-11-10"}}
    }));
    assert_eq!(response["result"]["isError"], false, "{response}");
    let log: serde_json::Value = serde_json::from_str(
        std::fs::read_to_string(state.path().join("calls.jsonl"))
            .unwrap()
            .trim(),
    )
    .unwrap();
    // 主観の 1 件だけ。件数の数字だけを渡した 9 種類は、AI に返した記録に数えない
    assert_eq!(log["returned"], 1);
}

#[test]
fn st27_local_prompt_list_has_exactly_ten_entries() {
    let response = ashiato_ai_satellite::mcp_dispatch(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"prompts/list"}),
    );
    let prompts = response["result"]["prompts"].as_array().unwrap();
    assert_eq!(prompts.first().unwrap()["name"], "QS-1");
    assert_eq!(prompts.last().unwrap()["name"], "QS-10");
    assert_eq!(prompts.len(), 10);
}

#[test]
fn st27_local_rating_log_contains_only_safe_call_arguments() {
    let server = empty_tool_server();
    let state = tempfile::tempdir().unwrap();
    let mut session = session_with_state(&server, state.path());
    session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"record_rating","arguments":{"question":"QS-2","answer":"secret-answer","score":5}}
    }));
    let log: serde_json::Value = serde_json::from_str(
        std::fs::read_to_string(state.path().join("calls.jsonl"))
            .unwrap()
            .trim(),
    )
    .unwrap();
    assert_eq!(
        log["args"],
        serde_json::json!({"question":"QS-2","score":5})
    );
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
    let credential_name = "st27-mcp-no-listener";
    ashiato_ai_satellite::credential_set(Some(dir.path()), credential_name, "sat_TESTVALUE_0008")
        .expect("credential");
    let mut child = Command::new(std::env::var("CARGO_BIN_EXE_ashiato-ai").expect("binary"))
        .args([
            "serve",
            "--server",
            &test_server.url,
            "--credential-name",
            credential_name,
            "--config-dir",
        ])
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
    ashiato_ai_satellite::credential_clear(Some(dir.path()), credential_name)
        .expect("credential clear");
}

fn assert_whoami_role(role_id: &str, expected: &str, credential: &str) {
    let me = serde_json::json!({"satellite":{"id":role_id,"name":"AI"},"api_versions":[]});
    let test_server = server_responses(vec![(me.clone(), 200), (me, 200)]);
    let dir = config();
    let credential_name = if expected == "external" {
        "st27-mcp-role-external"
    } else {
        "st27-mcp-role-local"
    };
    ashiato_ai_satellite::credential_set(Some(dir.path()), credential_name, credential)
        .expect("credential");
    let output = run_serve_with_name(dir.path(), dir.path(), &test_server.url, "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"whoami\"}}\n", credential_name);
    let requests = test_server.requests.join().expect("request thread");
    ashiato_ai_satellite::credential_clear(Some(dir.path()), credential_name)
        .expect("credential clear");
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
// Scenario: whoami は動いている役と衛星の名前を返す
fn st27_tools_whoami_dispatch_returns_role_without_credential() {
    let me = serde_json::json!({
        "satellite":{"id":"ashiato.ai-external","name":"外部 AI"},
        "api_versions":[{"version":"1.3"}]
    });
    let test_server = server_responses(vec![(me.clone(), 200), (me, 200)]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_0031").unwrap();
    let response = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0", "id":1, "method":"tools/call",
        "params":{"name":"whoami","arguments":{}}
    }));
    let result = &response["result"];
    assert_eq!(result["as"], "external");
    assert_eq!(result["structuredContent"]["satellite"]["name"], "外部 AI");
    assert_eq!(
        result["structuredContent"]["api_versions"][0]["version"],
        "1.3"
    );
    assert!(!serde_json::to_string(result)
        .unwrap()
        .contains("sat_TESTVALUE_0031"));
    assert_eq!(test_server.requests.join().unwrap().len(), 2);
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
    let credential_name = "st27-mcp-non-ai"; // gitleaks:allow
    ashiato_ai_satellite::credential_set(Some(dir.path()), credential_name, "sat_TESTVALUE_0001")
        .expect("credential");
    let output = run_serve_with_name(
        dir.path(),
        dir.path(),
        &test_server.url,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
        credential_name,
    );
    let requests = test_server.requests.join().expect("request thread");
    ashiato_ai_satellite::credential_clear(Some(dir.path()), credential_name)
        .expect("credential clear");
    assert_startup_failure(&output, "読書ログ");
    assert_eq!(requests.len(), 1);
    assert_me_request(&requests[0], "Bearer sat_TESTVALUE_0001");
}

#[test]
fn st27_mcp_unauthorized_startup_is_rejected() {
    let test_server = server(serde_json::json!({"error":"unauthorized"}), 401);
    let dir = config();
    let credential_name = "st27-mcp-unauthorized";
    ashiato_ai_satellite::credential_set(Some(dir.path()), credential_name, "sat_TESTVALUE_0001")
        .expect("credential");
    let output = run_serve_with_name(
        dir.path(),
        dir.path(),
        &test_server.url,
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
        credential_name,
    );
    let requests = test_server.requests.join().expect("request thread");
    ashiato_ai_satellite::credential_clear(Some(dir.path()), credential_name)
        .expect("credential clear");
    assert_startup_failure(&output, "資格情報が認められない");
    assert_eq!(requests.len(), 1);
    assert_me_request(&requests[0], "Bearer sat_TESTVALUE_0001");
}

#[test]
fn st27_mcp_unreachable_startup_is_rejected() {
    let dir = config();
    let credential_name = "st27-mcp-unreachable"; // gitleaks:allow
    ashiato_ai_satellite::credential_set(Some(dir.path()), credential_name, "sat_TESTVALUE_0001")
        .expect("credential");
    let output = run_serve_with_name(
        dir.path(),
        dir.path(),
        "http://127.0.0.1:1",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
        credential_name,
    );
    ashiato_ai_satellite::credential_clear(Some(dir.path()), credential_name)
        .expect("credential clear");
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
    let credential_name = "st27-mcp-serve-revocation"; // gitleaks:allow
    ashiato_ai_satellite::credential_set(Some(dir.path()), credential_name, "sat_TESTVALUE_0010")
        .expect("credential");
    let output = run_serve_with_name(
        dir.path(),
        dir.path(),
        &test_server.url,
        concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"whoami\"}}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"whoami\"}}\n"
        ),
        credential_name,
    );
    let requests = test_server.requests.join().expect("request thread");
    ashiato_ai_satellite::credential_clear(Some(dir.path()), credential_name)
        .expect("credential clear");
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

#[test]
// Scenario: 場所ごとの時間は、タイムラインの訪問を数えない
fn st27_sum_place_time_uses_stay_source() {
    let stay_id = "00000000-0000-0000-0000-000000000001";
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let records = vec![
        serde_json::json!({"id":stay_id,"logical_source":"s01-stay","event_time":"2026-11-10T01:00:00Z","end_time":"2026-11-10T02:00:00Z"}),
        serde_json::json!({"id":"timeline","logical_source":"c03-timeline-visit","event_time":"2026-11-10T01:00:00Z","end_time":"2026-11-10T02:00:00Z"}),
    ];
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
        (
            serde_json::json!({"stays":[{"stay_id":stay_id,"place_id":"place-1","place_name":"カフェ"}],"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_1").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"place_time","arguments":{"from":"2026-11-10"}}}));
    let places = &result["result"]["structuredContent"]["data"]["places"];
    assert_eq!(places.as_array().unwrap().len(), 1);
    assert_eq!(places[0]["place_name"], "カフェ");
    assert_eq!(places[0]["minutes"], 60);
}

#[test]
// Scenario: 24 時間を越えて前から続く滞在も、期間に重なる部分を数える
fn st27_sum_place_time_has_overlap_note() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let stay_id = "00000000-0000-0000-0000-000000000002";
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":[{"id":stay_id,"logical_source":"s01-stay","event_time":"2026-11-08T09:00:00Z","end_time":"2026-11-10T00:00:00Z"}],"next_cursor":null}),
            200,
        ),
        (
            serde_json::json!({"stays":[{"stay_id":stay_id,"place_kind":"registered","place_id":"home","place_name":"自宅"}],"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_2").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"place_time","arguments":{"from":"2026-11-10"}}}));
    assert_eq!(
        result["result"]["structuredContent"]["data"]["places"][0]["minutes"],
        540
    );
    assert!(result["result"]["structuredContent"]["data"]["note"]
        .as_str()
        .unwrap()
        .contains("7 日以上前"));
    let requests = test_server.requests.join().unwrap();
    assert!(requests[1]
        .path
        .contains("from=2026-11-03T00%3A00%3A00%2B09%3A00"));
    assert!(requests[2]
        .path
        .contains("from=2026-11-03T00%3A00%3A00%2B09%3A00"));
}

#[test]
// Scenario: 1 日の様子は、前の日から続く滞在も持つ
fn st27_sum_day_includes_stays() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let stay_id = "00000000-0000-0000-0000-000000000003";
    let empty = |kind| serde_json::json!({"records":[],"next_cursor":null,"kind":kind});
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":[{"id":stay_id,"logical_source":"s01-stay","event_time":"2026-11-09T13:00:00Z","end_time":"2026-11-09T22:00:00Z"}],"next_cursor":null}),
            200,
        ),
        (
            serde_json::json!({"stays":[{"stay_id":stay_id,"place_kind":"registered","place_id":"home","place_name":"自宅"}],"next_cursor":null}),
            200,
        ),
        (empty("app"), 200),
        (empty("window"), 200),
        (empty("browser"), 200),
        (empty("subjective"), 200),
        (empty("search"), 200),
        (empty("operation"), 200),
        (empty("health"), 200),
        (empty("photo"), 200),
        (empty("video"), 200),
        (empty("screenshot"), 200),
        (empty("attribute"), 200),
        (empty("person"), 200),
        (empty("unclassified"), 200),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_3").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"day","arguments":{"from":"2026-11-10"}}}));
    assert_eq!(
        result["result"]["structuredContent"]["data"]["places"][0]["minutes"],
        420
    );
}

#[test]
// Scenario: まとめた行が 200 を越えると、上位 200 行と残りがあることを返す
fn st27_sum_tools_have_bounded_rows() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let records = (0..250).map(|i| serde_json::json!({"id":format!("id-{i}"),"logical_source":"c02-browser-history","event_time":"2026-11-10T01:00:00Z","payload":{"kind":"visit","url":format!("https://host-{i}.example/" )}})).collect::<Vec<_>>();
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_4").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"site_visits","arguments":{"from":"2026-11-10"}}}));
    assert_eq!(
        result["result"]["structuredContent"]["data"]["sites"]
            .as_array()
            .unwrap()
            .len(),
        200
    );
    assert_eq!(
        result["result"]["structuredContent"]["data"]["has_more"],
        true
    );
}

#[test]
// Scenario: 場所ごとの時間は、前の日から続く滞在の重なる部分も数える
fn st27_sum_place_time_is_available() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let stay_id = "00000000-0000-0000-0000-000000000012";
    let cafe_id = "00000000-0000-0000-0000-000000000013";
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":[
                {"id":stay_id,"logical_source":"s01-stay","event_time":"2026-11-09T13:00:00Z","end_time":"2026-11-09T22:00:00Z"},
                {"id":cafe_id,"logical_source":"s01-stay","event_time":"2026-11-10T01:00:00Z","end_time":"2026-11-10T02:00:00Z"}
            ],"next_cursor":null}),
            200,
        ),
        (
            serde_json::json!({"stays":[
                {"stay_id":stay_id,"place_kind":"registered","place_id":"home","place_name":"自宅"},
                {"stay_id":cafe_id,"place_kind":"registered","place_id":"cafe","place_name":"カフェ"}
            ],"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_overlap").unwrap();
    let result = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"place_time","arguments":{"from":"2026-11-10"}}
    }));
    assert_eq!(
        result["result"]["structuredContent"]["data"]["places"],
        serde_json::json!([
            {"place_name":"自宅","place_kind":"registered","place_id":"home","minutes":420,"days":1},
            {"place_name":"カフェ","place_kind":"registered","place_id":"cafe","minutes":60,"days":1}
        ])
    );
    let requests = test_server.requests.join().unwrap();
    assert!(requests[1]
        .path
        .contains("from=2026-11-03T00%3A00%3A00%2B09%3A00"));
    assert!(requests[2]
        .path
        .contains("from=2026-11-03T00%3A00%3A00%2B09%3A00"));
}

#[test]
// Scenario: 携帯のアプリの時間は 1 日ごとのまとめから数え、1 回ごとの利用の記録を二重に数えない
fn st27_sum_phone_app_time_is_available() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let mut records = Vec::new();
    for (day, app, ms) in [
        ("10", "A", 30_i64),
        ("11", "A", 30),
        ("10", "B", 10),
        ("11", "B", 10),
    ] {
        records.push(serde_json::json!({"id":format!("{app}-{day}"),"logical_source":"c01-app-usage-rollup","event_time":format!("2026-11-{day}T15:00:00Z"),"payload":{"granularity":"daily","package":app,"begin":format!("2026-11-{:02}T15:00:00Z", day.parse::<u32>().unwrap() - 1),"app_label":app,"total_foreground_ms":ms*60_000}}));
    }
    records.push(serde_json::json!({"id":"weekly","logical_source":"c01-app-usage-rollup","event_time":"2026-11-10T00:00:00Z","payload":{"granularity":"weekly","package":"A","begin":"2026-11-09T15:00:00Z","app_label":"A","total_foreground_ms":999*60_000}}));
    records.push(serde_json::json!({"id":"event","logical_source":"c01-app-usage","event_time":"2026-11-10T00:00:00Z","payload":{"package":"A","total_foreground_ms":999*60_000}}));
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_5").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"phone_app_time","arguments":{"from":"2026-11-10T00:00:00+09:00","to":"2026-11-12T00:00:00+09:00"}}}));
    let apps = result["result"]["structuredContent"]["data"]["apps"]
        .as_array()
        .unwrap();
    assert_eq!(apps[0]["app_name"], "A");
    assert_eq!(apps[0]["minutes"], 60);
    assert_eq!(apps[1]["app_name"], "B");
    assert_eq!(apps[1]["minutes"], 20);
}

#[test]
// Scenario: PC のアプリの時間は、次の前景か離席の記録までを数える
fn st27_sum_pc_app_time_is_available() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let records = vec![
        serde_json::json!({"id":"a","logical_source":"c02-window","event_time":"2026-11-10T01:00:00Z","payload":{"kind":"foreground","app_name":"A"}}),
        serde_json::json!({"id":"b","logical_source":"c02-window","event_time":"2026-11-10T01:30:00Z","payload":{"kind":"foreground","app_name":"B"}}),
        serde_json::json!({"id":"idle","logical_source":"c02-window","event_time":"2026-11-10T01:45:00Z","payload":{"kind":"idle"}}),
    ];
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_pc").unwrap();
    let result = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"pc_app_time","arguments":{"from":"2026-11-10"}}
    }));
    let apps = result["result"]["structuredContent"]["data"]["apps"]
        .as_array()
        .unwrap();
    assert_eq!(apps[0], serde_json::json!({"app_name":"A","minutes":30}));
    assert_eq!(apps[1], serde_json::json!({"app_name":"B","minutes":15}));
}

/// `c02-window` の記録だけを返す本体の上で `pc_app_time` を 1 回呼び、アプリの行を返す。
fn pc_apps(records: serde_json::Value) -> serde_json::Value {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_pc_apps").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"pc_app_time","arguments":{"from":"2026-11-10"}}}));
    result["result"]["structuredContent"]["data"]["apps"].clone()
}

#[test]
// Scenario: 離席から同じウィンドウに戻ると、戻った時刻から数え直す
// 収集アプリは、離席から同じ窓に戻ると新しい前景を出さない。leave の出来事の時刻は離席の始まりで、戻った時刻は range_end
fn st27_sum_pc_app_time_resumes_after_idle() {
    let apps = pc_apps(serde_json::json!([
        {"id":"a","logical_source":"c02-window","event_time":"2026-11-10T00:00:00Z","payload":{"kind":"foreground","app_name":"エディタ"}},
        {"id":"leave","logical_source":"c02-window","event_time":"2026-11-10T00:10:00Z","payload":{"kind":"idle","transition":"leave","range_end":"2026-11-10T00:25:00Z"}},
        {"id":"enter","logical_source":"c02-window","event_time":"2026-11-10T00:10:00Z","payload":{"kind":"idle","transition":"enter"}},
        {"id":"b","logical_source":"c02-window","event_time":"2026-11-10T01:00:00Z","payload":{"kind":"foreground","app_name":"B"}}
    ]));
    // 10 分 + 35 分。離席の 15 分は数えない
    assert_eq!(
        apps,
        serde_json::json!([{"app_name":"エディタ","minutes":45}])
    );
}

#[test]
// Scenario: 離席の間に前景の記録が届いても、離席の間は数えない
fn st27_sum_pc_app_time_ignores_foreground_during_idle() {
    let apps = pc_apps(serde_json::json!([
        {"id":"a","logical_source":"c02-window","event_time":"2026-11-10T00:00:00Z","payload":{"kind":"foreground","app_name":"A"}},
        {"id":"leave","logical_source":"c02-window","event_time":"2026-11-10T00:10:00Z","payload":{"kind":"idle","transition":"leave","range_end":"2026-11-10T00:40:00Z"}},
        {"id":"enter","logical_source":"c02-window","event_time":"2026-11-10T00:10:00Z","payload":{"kind":"idle","transition":"enter"}},
        {"id":"idle-foreground","logical_source":"c02-window","event_time":"2026-11-10T00:20:00Z","payload":{"kind":"foreground","app_name":"A"}},
        {"id":"b","logical_source":"c02-window","event_time":"2026-11-10T00:50:00Z","payload":{"kind":"foreground","app_name":"B"}}
    ]));
    assert_eq!(apps, serde_json::json!([{"app_name":"A","minutes":20}]));
}

#[test]
// Scenario: 収集から外した窓の後は、離席から戻っても次の前景まで数えない
fn st27_sum_pc_app_time_stays_stopped_after_excluded() {
    let apps = pc_apps(serde_json::json!([
        {"id":"a","logical_source":"c02-window","event_time":"2026-11-10T00:00:00Z","payload":{"kind":"foreground","app_name":"A"}},
        {"id":"excluded","logical_source":"c02-window","event_time":"2026-11-10T00:10:00Z","payload":{"kind":"excluded"}},
        {"id":"leave","logical_source":"c02-window","event_time":"2026-11-10T00:20:00Z","payload":{"kind":"idle","transition":"leave","range_end":"2026-11-10T00:30:00Z"}},
        {"id":"enter","logical_source":"c02-window","event_time":"2026-11-10T00:20:00Z","payload":{"kind":"idle","transition":"enter"}},
        {"id":"b","logical_source":"c02-window","event_time":"2026-11-10T00:50:00Z","payload":{"kind":"foreground","app_name":"B"}}
    ]));
    assert_eq!(apps, serde_json::json!([{"app_name":"A","minutes":10}]));
}

#[test]
// 離席のまま（leave が無い）次の前景が来ても、離席の間は数えない
fn st27_sum_pc_app_time_does_not_count_open_idle() {
    let apps = pc_apps(serde_json::json!([
        {"id":"a","logical_source":"c02-window","event_time":"2026-11-10T00:00:00Z","payload":{"kind":"foreground","app_name":"A"}},
        {"id":"enter","logical_source":"c02-window","event_time":"2026-11-10T00:10:00Z","payload":{"kind":"idle","transition":"enter"}},
        {"id":"b","logical_source":"c02-window","event_time":"2026-11-10T00:40:00Z","payload":{"kind":"foreground","app_name":"B"}}
    ]));
    assert_eq!(apps, serde_json::json!([{"app_name":"A","minutes":10}]));
}

#[test]
// 電源の切れ・収集から外した窓の記録までは数える
fn st27_sum_pc_app_time_counts_until_power_off_or_excluded() {
    for kind in ["powered-off", "excluded"] {
        let apps = pc_apps(serde_json::json!([
            {"id":"a","logical_source":"c02-window","event_time":"2026-11-10T00:00:00Z","payload":{"kind":"foreground","app_name":"A"}},
            {"id":"end","logical_source":"c02-window","event_time":"2026-11-10T00:30:00Z","payload":{"kind":kind}},
            {"id":"b","logical_source":"c02-window","event_time":"2026-11-10T00:50:00Z","payload":{"kind":"foreground","app_name":"B"}}
        ]));
        assert_eq!(
            apps,
            serde_json::json!([{"app_name":"A","minutes":30}]),
            "{kind}"
        );
    }
}

#[test]
// 本体が作る滞在は end_time の列が空で、終わりを payload.end に持つ
fn st27_sum_place_time_reads_the_end_the_server_writes() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let stay_id = "00000000-0000-0000-0000-000000000021";
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":[{"id":stay_id,"logical_source":"s01-stay","event_time":"2026-11-10T00:00:00Z","end_time":null,"payload":{"end":"2026-11-10T08:00:00Z"}}],"next_cursor":null}),
            200,
        ),
        (
            serde_json::json!({"stays":[{"stay_id":stay_id,"place_id":"work","place_name":"職場"}],"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_end").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"place_time","arguments":{"from":"2026-11-10"}}}));
    let places = &result["result"]["structuredContent"]["data"]["places"];
    assert_eq!(places[0]["place_name"], "職場");
    assert_eq!(places[0]["minutes"], 480);
}

#[test]
// 日付の `to` はその日の終わりまで（「9 月 1 日から 7 日」で 7 日が抜けない。同じ日を 2 つ渡せば 1 日）
fn st27_sum_period_includes_the_last_day() {
    let (from, to) =
        ashiato_ai_satellite::normalize_period("2026-09-01", Some("2026-09-07")).unwrap();
    assert_eq!(from, "2026-09-01T00:00:00+09:00");
    assert_eq!(to, "2026-09-08T00:00:00+09:00");
    let (_, to) = ashiato_ai_satellite::normalize_period("2026-09-01", Some("2026-09-01")).unwrap();
    assert_eq!(to, "2026-09-02T00:00:00+09:00");
}

#[test]
// Scenario: 時計のずれの記録は、前景の区間を切らない
fn st27_sum_pc_app_time_handles_clock_skew() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let records = vec![
        serde_json::json!({"id":"a","logical_source":"c02-window","event_time":"2026-11-10T01:00:00Z","payload":{"kind":"foreground","app_name":"A"}}),
        serde_json::json!({"id":"sk","logical_source":"c02-window","event_time":"2026-11-10T01:20:00Z","payload":{"kind":"clock-skew"}}),
        serde_json::json!({"id":"idle","logical_source":"c02-window","event_time":"2026-11-10T01:40:00Z","payload":{"kind":"idle"}}),
    ];
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_6").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"pc_app_time","arguments":{"from":"2026-11-10"}}}));
    assert_eq!(
        result["result"]["structuredContent"]["data"]["apps"][0]["minutes"],
        40
    );
}

#[test]
// Scenario: 前景の 1 区間は 60 分で切る
fn st27_sum_pc_app_time_caps_intervals() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let records = vec![
        serde_json::json!({"id":"a","logical_source":"c02-window","event_time":"2026-11-10T01:00:00Z","payload":{"kind":"foreground","app_name":"A"}}),
        serde_json::json!({"id":"idle","logical_source":"c02-window","event_time":"2026-11-10T04:00:00Z","payload":{"kind":"idle"}}),
    ];
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_7").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"pc_app_time","arguments":{"from":"2026-11-10"}}}));
    assert_eq!(
        result["result"]["structuredContent"]["data"]["apps"][0]["minutes"],
        60
    );
}

#[test]
// Scenario: サイトごとの訪問の回数を数える
fn st27_sum_site_visits_is_available() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let records = vec![
        serde_json::json!({"logical_source":"c02-browser-history","event_time":"2026-11-10T01:00:00Z","payload":{"kind":"visit","url":"https://news.example.com/a"}}),
        serde_json::json!({"logical_source":"c02-browser-history","event_time":"2026-11-10T01:05:00Z","payload":{"kind":"visit","url":"https://news.example.com/b"}}),
        serde_json::json!({"logical_source":"c02-browser-history","event_time":"2026-11-10T01:10:00Z","payload":{"kind":"visit","url":"https://shop.example.org/"}}),
    ];
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_sites").unwrap();
    let result = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"site_visits","arguments":{"from":"2026-11-10"}}
    }));
    assert_eq!(
        result["result"]["structuredContent"]["data"]["sites"],
        serde_json::json!([
            {"host":"news.example.com","count":2},
            {"host":"shop.example.org","count":1}
        ])
    );
}

#[test]
// Scenario: 同じ訪問の重複の行は 1 回に数え、前置きの違うホスト名は分ける
fn st27_sum_site_visits_keeps_host_prefixes() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let records = vec![
        serde_json::json!({"logical_source":"c02-browser-history","event_time":"2026-11-10T01:00:00Z","payload":{"kind":"visit","url":"https://example.com/a"}}),
        serde_json::json!({"logical_source":"c02-browser-history","event_time":"2026-11-10T01:00:00Z","payload":{"kind":"visit","url":"https://example.com/a"}}),
        serde_json::json!({"logical_source":"c02-browser-history","event_time":"2026-11-10T01:05:00Z","payload":{"kind":"visit","url":"https://www.example.com/"}}),
    ];
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_8").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"site_visits","arguments":{"from":"2026-11-10"}}}));
    let sites = result["result"]["structuredContent"]["data"]["sites"]
        .as_array()
        .unwrap();
    assert_eq!(
        sites[0],
        serde_json::json!({"host":"example.com","count":1})
    );
    assert_eq!(
        sites[1],
        serde_json::json!({"host":"www.example.com","count":1})
    );
}

#[test]
// Scenario: 1 日の様子は、承認されていない種類を承認されていないと書く
fn st27_sum_day_reports_unapproved_material() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let stay_id = "00000000-0000-0000-0000-000000000009";
    let empty = serde_json::json!({"records":[],"next_cursor":null});
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":[{"id":stay_id,"logical_source":"s01-stay","event_time":"2026-11-10T01:00:00Z","end_time":"2026-11-10T02:00:00Z"}],"next_cursor":null}),
            200,
        ),
        (
            serde_json::json!({"stays":[{"stay_id":stay_id,"place_kind":"registered","place_id":"home","place_name":"自宅"}],"next_cursor":null}),
            200,
        ),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (serde_json::json!({"error":"not_approved"}), 403),
        (
            serde_json::json!({"records":[{"id":"q"}],"next_cursor":null}),
            200,
        ),
        (
            serde_json::json!({"records":[{"id":"op"}],"next_cursor":null}),
            200,
        ),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_9").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"day","arguments":{"from":"2026-11-10"}}}));
    assert_eq!(
        result["result"]["structuredContent"]["data"]["subjective"]["not_approved"],
        true
    );
    assert!(result["result"]["structuredContent"]["data"]["subjective"]["records"].is_null());
    assert_eq!(
        result["result"]["structuredContent"]["data"]["places"],
        serde_json::json!([{"place_name":"自宅","place_kind":"registered","place_id":"home","minutes":60,"days":1}])
    );
    assert_eq!(
        result["result"]["structuredContent"]["data"]["material_counts"]["search-watch"],
        1
    );
    assert_eq!(
        result["result"]["structuredContent"]["data"]["material_counts"]["operation"],
        1
    );
}

#[test]
fn st27_sum_day_counts_all_other_approved_material_kinds() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let empty = serde_json::json!({"records":[],"next_cursor":null});
    let one = |id| serde_json::json!({"records":[{"id":id}],"next_cursor":null});
    let mut responses = vec![
        (me, 200),
        (empty.clone(), 200),
        (serde_json::json!({"stays":[],"next_cursor":null}), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
    ];
    for kind in [
        "health",
        "photo",
        "video",
        "screenshot",
        "attribute",
        "person",
        "unclassified",
    ] {
        responses.push((one(kind), 200));
    }
    let test_server = server_responses(responses);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_other_kinds").unwrap();
    let result = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"day","arguments":{"from":"2026-11-10"}}
    }));
    let counts = &result["result"]["structuredContent"]["data"]["material_counts"];
    for kind in [
        "health",
        "photo",
        "video",
        "screenshot",
        "attribute",
        "person",
        "unclassified",
    ] {
        assert_eq!(counts[kind], 1, "{kind} の承認済み件数");
    }
}

#[test]
fn st27_sum_day_propagates_subjective_transport_failures() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let empty = serde_json::json!({"records":[],"next_cursor":null});
    let test_server = server_responses(vec![
        (me, 200),
        (empty.clone(), 200),
        (serde_json::json!({"stays":[],"next_cursor":null}), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty.clone(), 200),
        (empty, 401),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_transport").unwrap();
    let result = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"day","arguments":{"from":"2026-11-10"}}
    }));
    assert_eq!(result["result"]["isError"], true);
    assert!(result["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("資格情報が認められない"));
}

#[test]
fn st27_sum_day_reports_stay_places_as_the_unapproved_kind() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let test_server = server_responses(vec![
        (me, 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"error":"not_approved"}), 403),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
        (serde_json::json!({"records":[],"next_cursor":null}), 200),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_stays").unwrap();
    let result = session.dispatch(serde_json::json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"day","arguments":{"from":"2026-11-10"}}
    }));
    assert_eq!(
        result["result"]["structuredContent"]["data"]["not_approved"],
        serde_json::json!(["place"])
    );
}

#[test]
// Scenario: まとめるツールは位置の記録を読まない
fn st27_sum_tools_exclude_location_from_summary_api() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let mut responses = vec![(me, 200)];
    for index in 0..20 {
        responses.push(if index == 1 || index == 6 {
            (serde_json::json!({"stays":[],"next_cursor":null}), 200)
        } else {
            (serde_json::json!({"records":[],"next_cursor":null}), 200)
        });
    }
    let test_server = server_responses(responses);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_10").unwrap();
    for (id, name) in [
        (1, "place_time"),
        (2, "phone_app_time"),
        (3, "pc_app_time"),
        (4, "site_visits"),
        (5, "day"),
    ] {
        let _ = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":{"from":"2026-11-10"}}}));
    }
    let requests = test_server.requests.join().unwrap();
    assert!(requests
        .iter()
        .all(|request| !request.path.contains("kind=location")));
}

#[test]
// Scenario: PC と携帯のアプリの時間とサイトは 31 日を越える期間を断る
fn st27_sum_tools_have_31_day_limit() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    let test_server = server(me, 200);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_11").unwrap();
    for (id, name) in [
        (1, "phone_app_time"),
        (2, "pc_app_time"),
        (3, "site_visits"),
    ] {
        let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":{"from":"2026-11-10","to":"2026-12-12"}}}));
        assert!(result["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("31"));
    }
    assert_eq!(test_server.requests.join().unwrap().len(), 1);
}

#[test]
fn st27_sum_phone_app_time_picks_the_day_by_when_the_box_began() {
    let me = serde_json::json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]});
    // 出来事の時刻は箱の終わり。日本時間の 11-10 の箱は 11-09T15:00Z に始まり 11-10T15:00Z に終わる
    let rollup = |id: &str, begin: &str, end: &str, minutes: i64| serde_json::json!({"id":id,"logical_source":"c01-app-usage-rollup","event_time":end,"payload":{"granularity":"daily","package":"a","begin":begin,"end":end,"app_label":"A","total_foreground_ms":minutes * 60_000}});
    let records = vec![
        rollup(
            "before",
            "2026-11-08T15:00:00Z",
            "2026-11-09T15:00:00Z",
            500,
        ),
        rollup(
            "growing-1",
            "2026-11-09T15:00:00Z",
            "2026-11-09T21:00:00Z",
            10,
        ),
        rollup(
            "growing-2",
            "2026-11-09T15:00:00Z",
            "2026-11-10T03:00:00Z",
            25,
        ),
        rollup("closed", "2026-11-09T15:00:00Z", "2026-11-10T15:00:00Z", 40),
        rollup("after", "2026-11-10T15:00:00Z", "2026-11-10T21:00:00Z", 700),
    ];
    let test_server = server_responses(vec![
        (me, 200),
        (
            serde_json::json!({"records":records,"next_cursor":null}),
            200,
        ),
    ]);
    let mut session =
        ashiato_ai_satellite::connect(&test_server.url, "sat_TESTVALUE_sum_day_edge").unwrap();
    let result = session.dispatch(serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"phone_app_time","arguments":{"from":"2026-11-10"}}}));
    assert_eq!(
        result["result"]["structuredContent"]["data"]["apps"],
        serde_json::json!([{"app_name":"A","package":"a","minutes":40}])
    );
    let requests = test_server.requests.join().unwrap();
    assert!(
        requests[1]
            .path
            .contains("to=2026-11-12T00%3A00%3A00%2B09%3A00"),
        "{}",
        requests[1].path
    );
}
