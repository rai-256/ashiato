// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 指摘（review/code.md）で直した守りの試験。1 本ずつ、直しを外すと落ちる。
#![allow(clippy::unwrap_used)]

mod support;

use ashiato_ai_satellite::{connect, connect_with_state_dir, SatelliteSession};
use serde_json::{json, Value};
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use support::{server, server_responses, TestServer};

const CREDENTIAL: &str = "sat_TESTVALUE_GUARD_0001"; // gitleaks:allow

fn me() -> Value {
    json!({"satellite":{"id":"ashiato.ai-external","name":"外部 AI"},"api_versions":[]})
}

/// 1 回目に `me`、続けて `bodies` を順に返す本体。
fn serving(bodies: Vec<Value>) -> TestServer {
    let mut responses = vec![(me(), 200)];
    responses.extend(bodies.into_iter().map(|body| (body, 200)));
    server_responses(responses)
}

fn records(records: Vec<Value>) -> Value {
    json!({"records":records,"next_cursor":null})
}

fn call(session: &mut SatelliteSession, name: &str, arguments: Value) -> Value {
    session.dispatch(json!({
        "jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":name,"arguments":arguments}
    }))["result"]
        .clone()
}

fn text(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap()
}

fn calls(state: &Path) -> Vec<Value> {
    std::fs::read_to_string(state.join("calls.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn serve(server: &str, envs: &[(&str, &str)], input: impl AsRef<[u8]>) -> Output {
    let dir = tempfile::tempdir().unwrap();
    // Windows では置き場が PC に 1 つなので、試験ごとに名前を分ける
    let name = format!("st27-guard-{}", envs.len());
    ashiato_ai_satellite::credential_set(Some(dir.path()), &name, CREDENTIAL).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ashiato-ai"))
        .args(["serve", "--server", server, "--credential-name", &name])
        .arg("--config-dir")
        .arg(dir.path())
        .arg("--state-dir")
        .arg(dir.path().join("state"))
        .envs(envs.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(input.as_ref());
    let output = child.wait_with_output().unwrap();
    ashiato_ai_satellite::credential_clear(Some(dir.path()), &name).unwrap();
    output
}

// ---- 起動と資格情報

#[test]
fn st27_guard_serve_ignores_proxy_and_keeps_credential_off_stderr() {
    // 閉じた番号のプロキシ。環境変数を読むと本体に届かず、起動に失敗する
    let proxy = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    let test_server = server(me(), 200);
    let output = serve(
        &test_server.url,
        &[
            ("HTTP_PROXY", &proxy),
            ("http_proxy", &proxy),
            ("ALL_PROXY", &proxy),
            ("NO_PROXY", ""),
            ("no_proxy", ""),
        ],
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(stderr.contains("手元のフォルダ"), "{stderr}");
    assert!(!stderr.contains(CREDENTIAL), "標準エラーに資格情報がある");
    assert!(!String::from_utf8_lossy(&output.stdout).contains(CREDENTIAL));
}

#[test]
fn st27_guard_empty_credential_is_rejected_and_keeps_the_old_value() {
    let dir = tempfile::tempdir().unwrap();
    let name = "st27-guard-empty";
    ashiato_ai_satellite::credential_set(Some(dir.path()), name, CREDENTIAL).unwrap();
    for input in ["", "\n", "  \t \n"] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_ashiato-ai"))
            .args(["credential", "set", "--credential-name", name])
            .arg("--config-dir")
            .arg(dir.path())
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        assert!(!child.wait().unwrap().success(), "{input:?}");
        assert_eq!(
            ashiato_ai_satellite::credential_read(Some(dir.path()), name).unwrap(),
            Some(CREDENTIAL.to_owned())
        );
    }
    ashiato_ai_satellite::credential_clear(Some(dir.path()), name).unwrap();
}

/// 本体の応答を 1 回ずつ、書いたとおりのバイト列で返す（JSON でない本文と途中で切れる本文のため）。
fn raw_server(responses: Vec<String>) -> String {
    use std::io::Read as _;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for response in responses {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0; 1];
            while !request.ends_with(b"\r\n\r\n") && stream.read_exact(&mut byte).is_ok() {
                request.push(byte[0]);
            }
            stream.write_all(response.as_bytes()).unwrap();
        }
    });
    url
}

fn raw_response(status: u16, length: usize, body: &str) -> String {
    format!("HTTP/1.1 {status} X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}")
}

#[test]
fn st27_guard_debug_output_hides_the_credential() {
    let test_server = server(me(), 200);
    let session = connect(&test_server.url, CREDENTIAL).unwrap();
    let shown = format!("{session:?}");
    assert!(shown.contains("External"), "{shown}");
    assert!(!shown.contains(CREDENTIAL));
}

#[test]
fn st27_guard_startup_tells_a_refusal_from_an_unreachable_server() {
    for (status, body, expected) in [
        (403, "\"forbidden\"", "本体が断った（HTTP 403）"),
        (500, "\"internal\"", "本体が失敗した（HTTP 500）"),
        // 本文が JSON でなくても、状態の番号で伝える
        (502, "Bad Gateway", "本体が失敗した（HTTP 502）"),
        (401, "Unauthorized", "資格情報が認められない"),
    ] {
        let url = raw_server(vec![raw_response(status, body.len(), body)]);
        let error = connect(&url, CREDENTIAL).err().unwrap().to_string();
        assert_eq!(error, expected);
    }
}

#[test]
fn st27_guard_unreadable_answers_are_not_called_unreachable() {
    let me = me().to_string();
    let url = raw_server(vec![
        raw_response(200, me.len(), &me),
        raw_response(200, 100, "{\"records\":["),
        raw_response(200, 4, "oops"),
        raw_response(503, 4, "oops"),
    ]);
    let state = tempfile::tempdir().unwrap();
    let mut session = connect_with_state_dir(&url, CREDENTIAL, state.path()).unwrap();
    for (expected, kind) in [
        ("本体の応答を最後まで読めない", "bad_response"),
        ("本体の応答が JSON ではない", "bad_response"),
        ("本体が失敗した（HTTP 503）", "error"),
    ] {
        let result = call(
            &mut session,
            "read_records",
            json!({"kind":"stay","from":"2026-11-10"}),
        );
        assert_eq!(result["isError"], true);
        assert!(text(&result).contains(expected), "{result}");
        assert_eq!(calls(state.path()).pop().unwrap()["result"], kind);
    }
}

#[test]
fn st27_guard_a_page_over_ten_megabytes_is_read() {
    let note = "x".repeat(11 * 1024);
    let page: Vec<_> = (0..1000)
        .map(|n| json!({"id":format!("{n:04}"),"logical_source":"s01-feeling","event_time":"2026-11-10T01:00:00Z","payload":{"note":note}}))
        .collect();
    let test_server = serving(vec![records(page)]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let result = call(
        &mut session,
        "read_records",
        json!({"kind":"subjective","from":"2026-11-10"}),
    );
    assert_eq!(result["isError"], false, "{}", text(&result));
}

// ---- JSON-RPC の配列

#[test]
fn st27_guard_batch_answers_follow_json_rpc() {
    let test_server = server(me(), 200);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let ping = json!({"jsonrpc":"2.0","id":7,"method":"ping"});
    let notification = json!({"jsonrpc":"2.0","method":"notifications/initialized"});

    let answers = session.dispatch(json!([ping, notification, [ping], 1]));
    let answers = answers.as_array().unwrap();
    assert_eq!(answers.len(), 3);
    assert_eq!(answers[0]["id"], 7);
    for refused in &answers[1..] {
        assert_eq!(refused["error"]["code"], -32600);
        assert_eq!(refused["id"], Value::Null);
    }
    assert_eq!(session.dispatch(json!([]))["error"]["code"], -32600);
    assert_eq!(session.dispatch(json!(1))["error"]["code"], -32600);
    assert_eq!(session.dispatch(json!([notification])), Value::Null);
}

#[test]
fn st27_guard_notification_only_batch_writes_no_line() {
    let test_server = server(me(), 200);
    let output = serve(
        &test_server.url,
        &[],
        "[{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}]\n{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"ping\"}\n",
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<_> = stdout.lines().collect();
    assert_eq!(lines.len(), 1, "{stdout}");
    assert_eq!(serde_json::from_str::<Value>(lines[0]).unwrap()["id"], 9);
}

// ---- 引数

#[test]
fn st27_guard_every_tool_answer_text_names_the_role() {
    let test_server = serving(vec![records(vec![])]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let ok = call(
        &mut session,
        "read_records",
        json!({"kind":"stay","from":"2026-11-10"}),
    );
    assert_eq!(ok["isError"], false);
    assert!(text(&ok).contains("外部 AI として読んだ"));
    let error = call(&mut session, "read_records", json!({"kind":"stay"}));
    assert_eq!(error["isError"], true);
    assert!(text(&error).contains("外部 AI として読んだ"));
}

#[test]
// Scenario: 決めた形でない引数は、本体にリクエストを出さずに断る
fn st27_guard_malformed_arguments_are_refused_without_a_request() {
    let test_server = server(me(), 200);
    let state = tempfile::tempdir().unwrap();
    let mut session = connect_with_state_dir(&test_server.url, CREDENTIAL, state.path()).unwrap();
    for (name, arguments) in [
        ("place_time", json!({"from":"2026-11-01","to":20261130})),
        ("place_time", json!({"from":20261101})),
        ("stay_places", json!({"from":"2026-11-01","to":{}})),
        ("stay_places", json!({"from":"2026-11-01","next_page":1})),
        ("place_periods", json!({"next_page":1})),
        (
            "read_records",
            json!({"kind":"stay","from":"2026-11-01","next_page":["x"]}),
        ),
        (
            "read_records",
            json!({"kind":"stay","from":"2026-11-01","note":"x"}),
        ),
        ("read_records", json!({"kind":"stays","from":"2026-11-01"})),
        ("day", json!({"from":"2026-11-01","to":"2026-11-02"})),
        ("day", json!({"from":"2026-11-10T15:00:00+09:00"})),
        ("whoami", json!({"as":"local"})),
        ("whoami", json!("x")),
    ] {
        let result = call(&mut session, name, arguments.clone());
        assert_eq!(result["isError"], true, "{name} {arguments}");
        // 本体へ出して届かなかったエラーではなく、出す前に断っている
        let line = calls(state.path()).pop().unwrap();
        assert_eq!(line["result"], "invalid_arguments", "{name} {arguments}");
        assert_eq!(line["requests"], json!([]), "{name} {arguments}");
    }
    assert_eq!(test_server.requests.join().unwrap().len(), 1);
}

#[test]
fn st27_guard_null_optional_arguments_are_treated_as_absent() {
    let test_server = serving(vec![json!({"stays":[],"next_cursor":null})]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let result = call(
        &mut session,
        "stay_places",
        json!({"from":"2026-11-10","to":null,"next_page":null}),
    );
    assert_eq!(result["isError"], false);
}

#[test]
fn st27_guard_period_limits_hold_at_the_exact_boundary() {
    // (ツール, 種類, 上限の日数, 上限ちょうどで本体へ出すリクエストの数)
    for (name, kind, days, requests) in [
        ("read_records", Some("subjective"), 366, 1),
        ("read_records", Some("location"), 7, 1),
        ("stay_places", None, 366, 1),
        ("place_time", None, 366, 2),
        ("phone_app_time", None, 31, 1),
        ("pc_app_time", None, 31, 1),
        ("site_visits", None, 31, 1),
    ] {
        let empty = json!({"records":[],"stays":[],"next_cursor":null});
        let test_server = serving(vec![empty; requests]);
        let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
        let from = chrono::DateTime::parse_from_rfc3339("2025-01-01T00:00:00+09:00").unwrap();
        let limit = from + chrono::Duration::days(days);
        let arguments = |to: chrono::DateTime<chrono::FixedOffset>| {
            let mut arguments = json!({"from":from.to_rfc3339(),"to":to.to_rfc3339()});
            if let Some(kind) = kind {
                arguments["kind"] = json!(kind);
            }
            arguments
        };
        let over = call(
            &mut session,
            name,
            arguments(limit + chrono::Duration::seconds(1)),
        );
        assert_eq!(over["isError"], true, "{name}");
        assert!(text(&over).contains(&days.to_string()), "{name}");
        let exact = call(&mut session, name, arguments(limit));
        assert_eq!(exact["isError"], false, "{name}: {exact}");
        // 上限を越えた呼び出しは本体へ出していない
        assert_eq!(test_server.requests.join().unwrap().len(), 1 + requests);
    }
}

#[test]
fn st27_guard_scores_outside_one_to_five_are_refused() {
    let test_server = server(me(), 200);
    let state = tempfile::tempdir().unwrap();
    let mut session = connect_with_state_dir(&test_server.url, CREDENTIAL, state.path()).unwrap();
    for (score, refused) in [(0, true), (1, false), (5, false), (6, true)] {
        let result = call(
            &mut session,
            "record_rating",
            json!({"question":"QS-1","answer":"x","score":score}),
        );
        assert_eq!(result["isError"], refused, "{score}");
    }
}

#[test]
fn st27_guard_question_ids_must_match_exactly() {
    let test_server = server(me(), 200);
    let state = tempfile::tempdir().unwrap();
    let mut session = connect_with_state_dir(&test_server.url, CREDENTIAL, state.path()).unwrap();
    for question in ["QS-01", "QS-+1", "QS-0", "QS-11", "qs-1", "QS-1 "] {
        let result = call(
            &mut session,
            "record_rating",
            json!({"question":question,"answer":"x","score":3}),
        );
        assert_eq!(result["isError"], true, "{question}");
        assert_eq!(ashiato_ai_satellite::question_text(question), None);
    }
    assert!(!state.path().join("ratings.jsonl").exists());
}

#[test]
fn st27_guard_schemas_explain_periods_and_list_every_kind() {
    let list = ashiato_ai_satellite::mcp_dispatch(json!({
        "jsonrpc":"2.0","id":1,"method":"tools/list"
    }));
    let tools = list["result"]["tools"].as_array().unwrap();
    for tool in tools {
        let properties = &tool["inputSchema"]["properties"];
        for key in ["from", "to"] {
            if properties.get(key).is_some() {
                assert!(
                    properties[key]["description"]
                        .as_str()
                        .is_some_and(|text| text.contains("YYYY-MM-DD")),
                    "{} の {key}",
                    tool["name"]
                );
            }
        }
        if let Some(to) = properties.get("to") {
            let description = to["description"].as_str().unwrap();
            assert!(description.contains("その日の終わりまで含む"));
            assert!(description.contains("その時刻を含まない"));
            assert!(tool["description"].as_str().unwrap().contains("日まで"));
        }
    }
    // 種類の一覧は、本体の移行が入れる種類（欄だけの印を除く）と同じ
    let migration = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../migrations/202612031200_satellite_kinds.sql"),
    )
    .unwrap();
    let mut expected: Vec<_> = migration
        .lines()
        .filter(|line| line.trim_start().starts_with('(') && line.contains("false)"))
        .map(|line| line.split('\'').nth(1).unwrap())
        .collect();
    expected.sort_unstable();
    assert_eq!(expected.len(), 16);
    let read_records = tools
        .iter()
        .find(|tool| tool["name"] == "read_records")
        .unwrap();
    let mut kinds: Vec<_> = read_records["inputSchema"]["properties"]["kind"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|kind| kind.as_str().unwrap())
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, expected);
}

// ---- 手元のファイル

#[test]
// Scenario: AI が引数に書いた文は、断ってもログに残らない
fn st27_guard_log_never_keeps_text_the_ai_wrote() {
    const PROBE: &str = "PRIVATE-PROBE 自宅";
    let test_server = server(me(), 200);
    let state = tempfile::tempdir().unwrap();
    let mut session = connect_with_state_dir(&test_server.url, CREDENTIAL, state.path()).unwrap();
    let cases = [
        (
            "read_records",
            json!({"kind":"location","from":"2026-11-05","answer":PROBE}),
        ),
        ("read_records", json!({"kind":PROBE,"from":"2026-11-05"})),
        ("stay_places", json!({"from":PROBE})),
        ("place_time", json!({"from":"2026-11-05","to":PROBE})),
        (
            "stay_places",
            json!({"from":"2026-11-05","next_page":PROBE}),
        ),
        ("place_periods", json!({"next_page":PROBE})),
        ("day", json!({"from":[PROBE]})),
        (
            "record_rating",
            json!({"question":PROBE,"answer":PROBE,"score":3}),
        ),
        (PROBE, json!({"from":PROBE})),
    ];
    let count = cases.len();
    for (name, arguments) in cases {
        assert_eq!(call(&mut session, name, arguments)["isError"], true);
    }
    let raw = std::fs::read_to_string(state.path().join("calls.jsonl")).unwrap();
    assert!(!raw.contains("PRIVATE-PROBE"), "{raw}");
    let lines = calls(state.path());
    assert_eq!(lines.len(), count);
    // 確かめられた引数は残る
    assert_eq!(
        lines[0]["args"],
        json!({"kind":"location","from":"2026-11-05"})
    );
    assert_eq!(lines[3]["args"], json!({"from":"2026-11-05"}));
    assert_eq!(lines[count - 1]["tool"], "unknown");
}

#[test]
fn st27_guard_rating_is_not_saved_when_the_call_log_is_unwritable() {
    let test_server = server(me(), 200);
    let state = tempfile::tempdir().unwrap();
    std::fs::create_dir(state.path().join("calls.jsonl")).unwrap();
    let mut session = connect_with_state_dir(&test_server.url, CREDENTIAL, state.path()).unwrap();
    let result = call(
        &mut session,
        "record_rating",
        json!({"question":"QS-1","answer":"x","score":3}),
    );
    assert_eq!(result["isError"], true);
    let saved = std::fs::read_to_string(state.path().join("ratings.jsonl")).unwrap_or_default();
    assert_eq!(saved, "", "エラーを返したのに採点が残った");
}

#[cfg(unix)]
#[test]
fn st27_guard_loose_state_permissions_are_tightened() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("state");
    std::fs::create_dir(&state).unwrap();
    let files = [state.join("calls.jsonl"), state.join("ratings.jsonl")];
    for file in &files {
        std::fs::write(file, "").unwrap();
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o755)).unwrap();
    let test_server = server(me(), 200);
    let mut session = connect_with_state_dir(&test_server.url, CREDENTIAL, &state).unwrap();
    let result = call(
        &mut session,
        "record_rating",
        json!({"question":"QS-1","answer":"x","score":3}),
    );
    assert_eq!(result["isError"], false);
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&state), 0o700);
    for file in &files {
        assert_eq!(mode(file), 0o600, "{}", file.display());
    }
}

// ---- まとめるツール

fn stay(id: &str, from: &str, to: &str) -> Value {
    json!({"id":id,"logical_source":"s01-stay","event_time":from,"end_time":null,"payload":{"end":to}})
}

#[test]
// Scenario: 登録していない場所は場所ごとに分け、場所の分からない滞在は場所の行に入れない
fn st27_guard_unnamed_places_stay_apart_and_unplaced_stays_are_not_a_place() {
    let test_server = serving(vec![
        records(vec![
            stay("a", "2026-11-10T00:00:00Z", "2026-11-10T05:00:00Z"),
            stay("b", "2026-11-10T05:00:00Z", "2026-11-10T08:00:00Z"),
            stay("no-point", "2026-11-10T08:00:00Z", "2026-11-10T09:00:00Z"),
            stay("no-answer", "2026-11-10T09:00:00Z", "2026-11-10T09:30:00Z"),
        ]),
        json!({"stays":[
            {"stay_id":"a","place_kind":"unnamed","place_id":"p-a","place_name":null},
            {"stay_id":"b","place_kind":"unnamed","place_id":"p-b","place_name":null},
            {"stay_id":"no-point","place_kind":null,"place_id":null,"place_name":null}
        ],"next_cursor":null}),
    ]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let result = call(&mut session, "place_time", json!({"from":"2026-11-10"}));
    let data = &result["structuredContent"]["data"];
    assert_eq!(
        data["places"],
        json!([
            {"place_name":"名前のない場所","place_kind":"unnamed","place_id":"p-a","minutes":300,"days":1},
            {"place_name":"名前のない場所","place_kind":"unnamed","place_id":"p-b","minutes":180,"days":1}
        ])
    );
    assert_eq!(data["unplaced"], json!({"minutes":90,"days":1}));
    assert_eq!(data["not_approved"], json!([]));
}

#[test]
// Scenario: 場所だけが承認されていないとき、滞在の時間を場所の行の外で返す
fn st27_guard_unapproved_place_still_returns_the_time() {
    let test_server = server_responses(vec![
        (me(), 200),
        (
            records(vec![stay(
                "a",
                "2026-11-10T01:00:00Z",
                "2026-11-10T02:00:00Z",
            )]),
            200,
        ),
        (json!({"error":"not_approved"}), 403),
    ]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let result = call(&mut session, "place_time", json!({"from":"2026-11-10"}));
    assert_eq!(result["isError"], false);
    let data = &result["structuredContent"]["data"];
    assert_eq!(data["places"], json!([]));
    assert_eq!(data["unplaced"], json!({"minutes":60,"days":1}));
    assert_eq!(data["not_approved"], json!(["place"]));
}

fn window(at: &str, payload: Value) -> Value {
    json!({"id":at,"logical_source":"c02-window","event_time":at,"payload":payload})
}

#[test]
// Scenario: 前の日からの離席から戻った分も、その日の PC の時間に数える
fn st27_guard_pc_time_counts_the_return_from_an_overnight_idle() {
    // 日本時間 11-09 23:30 にエディタ、23:50 に離席、11-10 08:00 に戻り、08:40 に別のアプリ
    let test_server = serving(vec![records(vec![
        window(
            "2026-11-09T14:30:00Z",
            json!({"kind":"foreground","app_name":"エディタ"}),
        ),
        window(
            "2026-11-09T14:50:00Z",
            json!({"kind":"idle","transition":"enter"}),
        ),
        window(
            "2026-11-09T14:50:00Z",
            json!({"kind":"idle","transition":"leave","range_end":"2026-11-09T23:00:00Z"}),
        ),
        window(
            "2026-11-09T23:40:00Z",
            json!({"kind":"foreground","app_name":"B"}),
        ),
    ])]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let result = call(&mut session, "pc_app_time", json!({"from":"2026-11-10"}));
    let data = &result["structuredContent"]["data"];
    assert_eq!(data["apps"], json!([{"app_name":"エディタ","minutes":40}]));
    let note = data["note"].as_str().unwrap();
    assert!(note.contains("24 時間以上前"));
    // PC が 2 台以上のときに数え落ちることを、AI が知れる
    assert!(note.contains("ほかの PC の利用も数えない"), "{note}");
    let requests = test_server.requests.join().unwrap();
    assert!(
        requests[1]
            .path
            .contains("from=2026-11-09T00%3A00%3A00%2B09%3A00"),
        "{}",
        requests[1].path
    );
}

/// `(時刻, 種類, 前景のアプリか離席の終わり)` の並びから、PC のアプリの時間を数えさせる。時刻は日本時間の 11-10。
fn pc_minutes(events: &[(&str, &str, &str)]) -> Value {
    let at = |time: &str| format!("2026-11-10T{time}:00+09:00");
    let windows = events
        .iter()
        .map(|(time, kind, detail)| {
            let payload = match *kind {
                "foreground" => json!({"kind":"foreground","app_name":detail}),
                "leave" => json!({"kind":"idle","transition":"leave","range_end":at(detail)}),
                "enter" => json!({"kind":"idle","transition":"enter"}),
                kind => json!({"kind":kind}),
            };
            window(&at(time), payload)
        })
        .collect();
    let test_server = serving(vec![records(windows)]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let result = call(&mut session, "pc_app_time", json!({"from":"2026-11-10"}));
    result["structuredContent"]["data"]["apps"].clone()
}

#[test]
// 前景を見失った状態で離席に入っても、離席の間に届いた前景は戻った時刻から数える（要求「離席の間は数えない」）
fn st27_guard_pc_time_never_counts_inside_an_idle_range() {
    for lost in ["excluded", "powered-off"] {
        // 離席の間に除外の窓が来て、その後に前景が届く
        assert_eq!(
            pc_minutes(&[
                ("00:00", "foreground", "A"),
                ("00:10", "enter", ""),
                ("00:10", "leave", "00:40"),
                ("00:20", lost, ""),
                ("00:21", "foreground", "A"),
                ("00:50", "foreground", "B"),
            ]),
            json!([{"app_name":"A","minutes":20}]),
            "{lost}"
        );
        // 除外の窓の後に離席に入る。ロック画面は離席の間だけなので 0 分
        assert_eq!(
            pc_minutes(&[
                ("00:00", "foreground", "A"),
                ("00:10", lost, ""),
                ("00:20", "enter", ""),
                ("00:20", "leave", "01:40"),
                ("00:21", "foreground", "Lock"),
                ("01:40", "foreground", "B"),
            ]),
            json!([{"app_name":"A","minutes":10}]),
            "{lost}"
        );
    }
    // 読み始めより前からの前景（並びの先頭が離席）
    assert_eq!(
        pc_minutes(&[
            ("00:10", "enter", ""),
            ("00:10", "leave", "00:40"),
            ("00:20", "foreground", "A"),
            ("00:50", "foreground", "B"),
        ]),
        json!([{"app_name":"A","minutes":10}])
    );
}

#[test]
fn st27_guard_phone_time_is_summed_by_package() {
    let rollup = |package: &str, day: u32, label: Option<&str>, minutes: i64| {
        let mut payload = json!({"granularity":"daily","package":package,"begin":format!("2026-11-{day}T00:00:00+09:00"),"total_foreground_ms":minutes * 60_000});
        if let Some(label) = label {
            payload["app_label"] = json!(label);
        }
        json!({"id":format!("{package}-{day}"),"logical_source":"c01-app-usage-rollup","event_time":format!("2026-11-{day}T23:59:00+09:00"),"payload":payload})
    };
    let test_server = serving(vec![records(vec![
        rollup("com.foo", 10, Some("Foo"), 40),
        rollup("com.foo", 11, None, 40),
        rollup("com.bar", 10, Some("Bar"), 50),
        rollup("a.cal", 10, Some("Cal"), 35),
        rollup("b.cal", 10, Some("Cal"), 25),
        rollup("com.nameless", 10, None, 5),
    ])]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let result = call(
        &mut session,
        "phone_app_time",
        json!({"from":"2026-11-10","to":"2026-11-11"}),
    );
    assert_eq!(
        result["structuredContent"]["data"]["apps"],
        json!([
            {"app_name":"Foo","package":"com.foo","minutes":80},
            {"app_name":"Bar","package":"com.bar","minutes":50},
            {"app_name":"Cal","package":"a.cal","minutes":35},
            {"app_name":"Cal","package":"b.cal","minutes":25},
            {"app_name":"com.nameless","package":"com.nameless","minutes":5}
        ])
    );
}

#[test]
// 60 分の上限は、期間の始まりではなく区間の始まりから数える
fn st27_guard_pc_time_caps_from_the_real_start_of_the_segment() {
    let test_server = serving(vec![records(vec![
        window(
            "2026-11-09T14:30:00Z",
            json!({"kind":"foreground","app_name":"A"}),
        ),
        window(
            "2026-11-09T18:00:00Z",
            json!({"kind":"foreground","app_name":"B"}),
        ),
    ])]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let result = call(&mut session, "pc_app_time", json!({"from":"2026-11-10"}));
    assert_eq!(
        result["structuredContent"]["data"]["apps"],
        json!([{"app_name":"A","minutes":30}])
    );
}

#[test]
fn st27_guard_day_marks_every_truncated_list() {
    let at = |n: usize| format!("2026-11-10T{:02}:{:02}:00Z", n / 60, n % 60);
    let stays: Vec<_> = (0..201)
        .map(|n| stay(&format!("s{n}"), &at(n), &at(n + 1)))
        .collect();
    let places: Vec<_> = (0..201)
        .map(|n| json!({"stay_id":format!("s{n}"),"place_kind":"registered","place_id":format!("p{n}"),"place_name":format!("場所{n}")}))
        .collect();
    let phone: Vec<_> = (0..201)
        .map(|n| json!({"id":n,"logical_source":"c01-app-usage-rollup","event_time":"2026-11-10T15:00:00Z","payload":{"granularity":"daily","package":format!("a{n}"),"begin":"2026-11-09T15:00:00Z","total_foreground_ms":60_000}}))
        .collect();
    let pc: Vec<_> = (0..202)
        .map(|n| {
            window(
                &at(n),
                json!({"kind":"foreground","app_name":format!("w{n}")}),
            )
        })
        .collect();
    let sites: Vec<_> = (0..201)
        .map(|n| json!({"id":n,"logical_source":"c02-browser-history","event_time":at(0),"payload":{"kind":"visit","url":format!("https://h{n}.example/")}}))
        .collect();
    let mut bodies = vec![
        records(stays),
        json!({"stays":places,"next_cursor":null}),
        records(phone),
        records(pc),
        records(sites),
    ];
    bodies.extend(vec![records(vec![]); 10]);
    let test_server = serving(bodies);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let result = call(&mut session, "day", json!({"from":"2026-11-10"}));
    let data = &result["structuredContent"]["data"];
    for list in ["places", "phone_apps", "pc_apps", "sites"] {
        assert_eq!(data[list].as_array().unwrap().len(), 200, "{list}");
        assert_eq!(data[format!("{list}_has_more")], true, "{list}");
    }
}

#[test]
// Scenario: 場所ごとの期間が 200 件を越えると、続きのトークンで残りを返す
fn st27_guard_place_periods_pages_by_two_hundred() {
    let place = |n: usize| json!({"place_kind":"unnamed","place_id":format!("p{n:03}"),"place_name":null,"first_day":"2026-11-05","last_day":"2026-11-05","minutes":1});
    let all = json!({"since":"2026-11-05","places":(0..450).map(place).collect::<Vec<_>>()});
    // 2 回目の前に、1 回目の最後の場所（p199）が消える
    let without_last = json!({"since":"2026-11-05","places":(0..450).filter(|n| *n != 199).map(place).collect::<Vec<_>>()});
    let test_server = serving(vec![all, without_last.clone(), without_last]);
    let state = tempfile::tempdir().unwrap();
    let mut session = connect_with_state_dir(&test_server.url, CREDENTIAL, state.path()).unwrap();
    let mut ids = Vec::new();
    let mut sizes = Vec::new();
    let mut arguments = json!({});
    loop {
        let result = call(&mut session, "place_periods", arguments);
        let data = &result["structuredContent"]["data"];
        let page = data["places"].as_array().unwrap();
        sizes.push(page.len());
        ids.extend(
            page.iter()
                .map(|place| place["place_id"].as_str().unwrap().to_owned()),
        );
        match data.get("next_page") {
            Some(next) => arguments = json!({"next_page":next}),
            None => break,
        }
    }
    assert_eq!(sizes, [200, 200, 50]);
    let expected: Vec<_> = (0..450).map(|n| format!("p{n:03}")).collect();
    assert_eq!(ids, expected);
    // 続きのたびに本体へ聞き直す
    assert_eq!(test_server.requests.join().unwrap().len(), 4);
    let offsets: Vec<_> = calls(state.path())
        .iter()
        .map(|line| line["args"]["offset"].clone())
        .collect();
    assert_eq!(offsets, [Value::Null, json!(200), json!(400)]);
}

#[test]
fn st27_guard_place_periods_refuses_a_token_of_another_tool() {
    let stays: Vec<_> = (0..201)
        .map(|n| json!({"stay_id":format!("s{n}"),"place_id":"p","place_name":"x"}))
        .collect();
    let test_server = serving(vec![json!({"stays":stays,"next_cursor":null})]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let first = call(&mut session, "stay_places", json!({"from":"2026-11-10"}));
    let token = &first["structuredContent"]["data"]["next_page"];
    assert!(token.is_string());
    let result = call(&mut session, "place_periods", json!({"next_page":token}));
    assert_eq!(result["isError"], true);
    assert_eq!(test_server.requests.join().unwrap().len(), 2);
}

#[test]
// Scenario: 携帯のまとめが 0 時に区切られていないと、重なりの長いほうの日に数える
fn st27_guard_phone_box_belongs_to_the_day_it_mostly_covers() {
    let rollup = |id: &str, begin: &str, end: &str, minutes: i64| json!({"id":id,"logical_source":"c01-app-usage-rollup","event_time":end,"payload":{"granularity":"daily","package":id,"begin":begin,"end":end,"total_foreground_ms":minutes * 60_000}});
    // 時刻は日本時間。どの日を聞いても、本体は同じ記録を返す
    let boxes = records(vec![
        rollup(
            "late",
            "2026-11-09T23:59:00+09:00",
            "2026-11-10T23:59:00+09:00",
            120,
        ),
        // 14 時に始まる箱は翌日のほうが長い。育つ途中の版も同じ日に付く
        rollup(
            "afternoon",
            "2026-11-10T14:00:00+09:00",
            "2026-11-10T18:00:00+09:00",
            10,
        ),
        rollup(
            "afternoon",
            "2026-11-10T14:00:00+09:00",
            "2026-11-11T14:00:00+09:00",
            30,
        ),
    ]);
    let test_server = serving(vec![boxes.clone(), boxes.clone(), boxes]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    for (day, expected) in [
        ("2026-11-09", json!([])),
        (
            "2026-11-10",
            json!([{"app_name":"late","package":"late","minutes":120}]),
        ),
        (
            "2026-11-11",
            json!([{"app_name":"afternoon","package":"afternoon","minutes":30}]),
        ),
    ] {
        let result = call(&mut session, "phone_app_time", json!({"from":day}));
        let data = &result["structuredContent"]["data"];
        assert_eq!(data["apps"], expected, "{day}");
        assert!(data["note"].as_str().unwrap().contains("0 時"));
    }
}

#[test]
// Scenario: 1 日の様子の主観の記録も 200 件までで、ログの件数は AI に渡した分だけを数える
fn st27_guard_day_caps_subjective_and_logs_only_what_it_returned() {
    let many = |count: usize| records((0..count).map(|n| json!({"id":n})).collect());
    let mut bodies = vec![
        records(vec![]),
        json!({"stays":[],"next_cursor":null}),
        records(vec![]),
        records(vec![]),
        records(vec![]),
        many(250),
        records(vec![]),
        many(300),
    ];
    bodies.extend(vec![records(vec![]); 7]);
    let test_server = serving(bodies);
    let state = tempfile::tempdir().unwrap();
    let mut session = connect_with_state_dir(&test_server.url, CREDENTIAL, state.path()).unwrap();
    let result = call(&mut session, "day", json!({"from":"2026-11-10"}));
    let data = &result["structuredContent"]["data"];
    let subjective = data["subjective"]["records"].as_array().unwrap();
    assert_eq!(subjective.len(), 200);
    assert_eq!(subjective[199]["id"], 199);
    assert_eq!(data["subjective_has_more"], true);
    assert_eq!(data["material_counts"]["operation"], 300);
    assert_eq!(calls(state.path())[0]["returned"], 200);
}

#[test]
fn st27_guard_dates_out_of_range_are_refused_without_a_request() {
    let test_server = serving(vec![]);
    let state = tempfile::tempdir().unwrap();
    let mut session = connect_with_state_dir(&test_server.url, CREDENTIAL, state.path()).unwrap();
    for (tool, arguments) in [
        ("day", json!({"from":"+262142-12-31"})),
        ("day", json!({"from":"9999-12-31"})),
        ("day", json!({"from":"-262143-01-01"})),
        ("place_time", json!({"from":"3000-01-01"})),
        ("place_time", json!({"from":"1899-12-31"})),
        (
            "place_time",
            json!({"from":"2026-11-10","to":"+262142-12-31"}),
        ),
        ("phone_app_time", json!({"from":"9999-12-31T23:00:00Z"})),
        (
            "phone_app_time",
            json!({"from":"2026-11-10","to":"9999-12-31T23:00:00Z"}),
        ),
    ] {
        let result = call(&mut session, tool, arguments.clone());
        assert_eq!(result["isError"], true, "{arguments}");
        assert!(text(&result).contains("期間の年は"), "{arguments}");
    }
    assert!(calls(state.path())
        .iter()
        .all(|line| line["result"] == "invalid_arguments"));
    assert_eq!(test_server.requests.join().unwrap().len(), 1);
}

#[test]
fn st27_guard_serve_answers_after_a_line_that_is_not_utf8() {
    let test_server = serving(vec![]);
    let mut input = b"\xff\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"\xff\"}\n".to_vec();
    input.extend(b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\n");
    let output = serve(&test_server.url, &[("ST27_GUARD_UTF8", "1")], &input);
    assert!(output.status.success());
    let answers: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(answers.len(), 3);
    assert_eq!(answers[0]["error"]["code"], -32700);
    assert_eq!(answers[1]["error"]["code"], -32700);
    assert_eq!(answers[2]["id"], 7);
}

#[test]
fn st27_guard_site_visits_keep_ipv6_hosts_whole() {
    let visits = [
        "http://[::1]/a",
        "http://[::1]:8080/b",
        "http://[fd00::2]/a",
        "http://user:pw@[fd00::3]:80/a",
        "https://example.com:8443/a",
    ]
    .iter()
    .map(|url| json!({"id":url,"logical_source":"c02-browser-history","event_time":"2026-11-10T00:00:00Z","payload":{"kind":"visit","url":url}}))
    .collect();
    let test_server = serving(vec![records(visits)]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let result = call(&mut session, "site_visits", json!({"from":"2026-11-10"}));
    assert_eq!(
        result["structuredContent"]["data"]["sites"],
        json!([
            {"host":"[::1]","count":2},
            {"host":"[fd00::2]","count":1},
            {"host":"[fd00::3]","count":1},
            {"host":"example.com","count":1}
        ])
    );
}

#[test]
// 続きのトークンは短く、期間・時刻・識別子を含まない。プロセス（セッション）が違えば通らない
fn st27_guard_page_tokens_are_short_and_say_nothing() {
    let page = || {
        records(
            (0..201)
                .map(|n| json!({"id":format!("id-{n:03}"),"event_time":"2026-11-10T00:00:00Z"}))
                .collect(),
        )
    };
    let test_server = serving(vec![page(), page()]);
    let mut session = connect(&test_server.url, CREDENTIAL).unwrap();
    let arguments = json!({"kind":"stay","from":"2026-11-10"});
    let tokens: Vec<String> = (0..2)
        .map(|_| {
            let result = call(&mut session, "read_records", arguments.clone());
            result["structuredContent"]["data"]["next_page"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    for token in &tokens {
        assert_eq!(token.len(), 16, "{token}");
        assert!(token.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }
    // 同じ要求でも別のトークンになる（中身から作っていない）
    assert_ne!(tokens[0], tokens[1]);

    let other_server = serving(vec![]);
    let mut other = connect(&other_server.url, CREDENTIAL).unwrap();
    let mut continued = arguments;
    continued["next_page"] = json!(tokens[0]);
    let result = call(&mut other, "read_records", continued);
    assert!(text(&result).contains("続きのトークンが古い"));
}
