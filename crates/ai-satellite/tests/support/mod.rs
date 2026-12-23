// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services

use serde_json::Value;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::thread::JoinHandle;

#[derive(Debug, Eq, PartialEq)]
pub struct Request {
    pub path: String,
    pub authorization: Option<String>,
}

pub struct TestServer {
    pub url: String,
    pub requests: JoinHandle<Vec<Request>>,
}

pub fn server(body: Value, status: u16) -> TestServer {
    server_responses(vec![(body, status)])
}

pub fn server_responses(responses: Vec<(Value, u16)>) -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let url = format!("http://{}", listener.local_addr().expect("address"));
    let handle = std::thread::spawn(move || {
        let mut requests = Vec::with_capacity(responses.len());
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
            requests.push(parse_request(&request));
            let text = serde_json::to_string(&body).expect("body JSON");
            let reason = if status == 200 { "OK" } else { "Unauthorized" };
            write!(
                stream,
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            )
            .expect("response");
        }
        requests
    });
    TestServer {
        url,
        requests: handle,
    }
}

fn parse_request(request: &[u8]) -> Request {
    let text = String::from_utf8_lossy(request);
    let mut lines = text.lines();
    let path = lines
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .expect("request path")
        .to_owned();
    let authorization = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("authorization")
            .then(|| value.trim().to_owned())
    });
    Request {
        path,
        authorization,
    }
}
