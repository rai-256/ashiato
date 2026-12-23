// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services

use anyhow::{bail, Context as _};
use chrono::{DateTime, Datelike as _, FixedOffset, NaiveDate, TimeZone as _, Utc};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fmt;
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

const MCP_PROTOCOL_VERSION: &str = "2025-06-18";
const MCP_OLD_PROTOCOL_VERSION: &str = "2025-03-26";
const PAGE_TOKEN_LIMIT: usize = 16;
const PAGE_SIZE: usize = 200;
/// 本体の 1 回の応答で読む大きさの上限。本体のページは 1,000 件で切れるだけで大きさの上限が無いので、
/// ureq の既定（10 MiB）では中身の大きい記録のページを読めない。
const RESPONSE_LIMIT_BYTES: u64 = 256 * 1024 * 1024;
const DAY_OTHER_MATERIAL_KINDS: [&str; 7] = [
    "health",
    "photo",
    "video",
    "screenshot",
    "attribute",
    "person",
    "unclassified",
];

/// `read_records` で読める種類（本体の `core.data_kind` のうち、欄だけの印 `photo-location` を除いたもの）。
const RECORD_KINDS: [&str; 16] = [
    "location",
    "stay",
    "place",
    "app-usage",
    "window",
    "browser-history",
    "health",
    "search-watch",
    "operation",
    "photo",
    "video",
    "screenshot",
    "subjective",
    "attribute",
    "person",
    "unclassified",
];

const QUESTIONS: [&str; 10] = [
    "この 1 年で、いちばん長く時間を使った場所はどこか。そこにいるとき私はどう感じていたか",
    "「良かった」と感じた日に共通していることは何か",
    "初めて行った場所と繰り返し行った場所とで、感じ方はどう違ったか",
    "次の休みに旅行するなら、過去の記録からどこを勧めるか。その根拠は何か",
    "行く前に期待していたことと、実際に良かったことは、どれくらい一致しているか",
    "誰と一緒にいたときに、いちばん機嫌が良かったか",
    "いちばん時間を使ったアプリ・サイトは何か。それは自分が好きだと思っているものと一致しているか",
    "ある日付を指定したとき、その日に何をしていて、何を感じていたか",
    "体調が悪かった時期と、気分が落ちていた時期は重なっているか",
    "この 1 年で、関心は何から何へ移ったか",
];

pub fn question_text(id: &str) -> Option<&'static str> {
    // 採点は追記だけで後から直せないので、`QS-01` のような別の書き方は受けない
    (1..=QUESTIONS.len())
        .find(|number| id == format!("QS-{number}"))
        .map(|number| QUESTIONS[number - 1])
}

fn prompt_list() -> Value {
    Value::Array(
        (1..=QUESTIONS.len())
            .map(|number| {
                json!({
                    "name": format!("QS-{number}"),
                    "description": QUESTIONS[number - 1]
                })
            })
            .collect(),
    )
}

/// 記録の種類ごとの期間上限（日）。
pub fn allowed_period_days(kind: &str) -> i64 {
    match kind {
        "location" | "window" | "browser-history" | "app-usage" | "search-watch" => 7,
        _ => 366,
    }
}

pub fn page_token_limit() -> usize {
    PAGE_TOKEN_LIMIT
}

/// 期間に使える年。時刻の足し引き（1 日先まで・7 日前から読む分）をしても 4 桁の年から出ない範囲にする。
const PERIOD_YEARS: std::ops::RangeInclusive<i32> = 1900..=2999;

fn check_period_year(year: i32) -> anyhow::Result<()> {
    if !PERIOD_YEARS.contains(&year) {
        bail!(
            "期間の年は {} から {} までです",
            PERIOD_YEARS.start(),
            PERIOD_YEARS.end()
        );
    }
    Ok(())
}

/// MCP の引数に使う期間を本体契約の RFC 3339 へ直す。
pub fn normalize_period(from: &str, to: Option<&str>) -> anyhow::Result<(String, String)> {
    let japan = FixedOffset::east_opt(9 * 60 * 60).expect("JST offset");
    let start = if let Ok(date) = NaiveDate::parse_from_str(from, "%Y-%m-%d") {
        check_period_year(date.year())?;
        japan
            .from_local_datetime(&date.and_hms_opt(0, 0, 0).expect("midnight"))
            .single()
            .expect("JST is unambiguous")
    } else {
        DateTime::parse_from_rfc3339(from).context("期間の始まりが RFC 3339 ではありません")?
    };
    check_period_year(start.year())?;
    let end = match to {
        Some(value) if NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok() => {
            let date = NaiveDate::parse_from_str(value, "%Y-%m-%d").expect("parsed above");
            check_period_year(date.year())?;
            japan
                .from_local_datetime(
                    &(date + chrono::Days::new(1))
                        .and_hms_opt(0, 0, 0)
                        .expect("midnight"),
                )
                .single()
                .expect("JST is unambiguous")
        }
        Some(value) => {
            let end = DateTime::parse_from_rfc3339(value)
                .context("期間の終わりが RFC 3339 ではありません")?;
            check_period_year(end.year())?;
            end
        }
        None => start + chrono::Duration::days(1),
    };
    if end <= start {
        bail!("期間の終わりは始まりより後でなければなりません");
    }
    Ok((
        start.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true),
        end.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true),
    ))
}

/// MCP で現在公開しているツール名を返す。
pub fn mcp_tool_names() -> Vec<&'static str> {
    vec![
        "whoami",
        "read_records",
        "stay_places",
        "place_periods",
        "place_time",
        "phone_app_time",
        "pc_app_time",
        "site_visits",
        "day",
        "record_rating",
    ]
}

const FROM_DESCRIPTION: &str =
    "期間の始まり。日本時間の日 YYYY-MM-DD（その日の 0 時）か、オフセット付きの RFC 3339 の時刻";
const TO_DESCRIPTION: &str = "期間の終わり。YYYY-MM-DD はその日の終わりまで含む（11 月の全部は from=2026-11-01, to=2026-11-30）。RFC 3339 の時刻はその時刻を含まない。省くと from から 1 日";
const NEXT_PAGE_DESCRIPTION: &str =
    "前の応答の next_page をそのまま渡すと続きを返す。ほかの引数は前と同じにする";

/// 期間を取るツールの引数の形。
fn period_schema(paged: bool) -> Value {
    let mut properties = json!({
        "from":{"type":"string","description":FROM_DESCRIPTION},
        "to":{"type":"string","description":TO_DESCRIPTION}
    });
    if paged {
        properties["next_page"] = json!({"type":"string","description":NEXT_PAGE_DESCRIPTION});
    }
    json!({"type":"object","properties":properties,"required":["from"],"additionalProperties":false})
}

fn mcp_tools() -> Value {
    let mut read_records = period_schema(true);
    read_records["properties"]["kind"] =
        json!({"type":"string","enum":RECORD_KINDS,"description":"記録の種類"});
    read_records["required"] = json!(["kind", "from"]);
    json!([
        {"name":"whoami","description":"役と衛星の名前を確かめる","inputSchema":{"type":"object","properties":{},"additionalProperties":false}},
        {"name":"read_records","description":"種類と期間を指定して記録を読む。期間は location・window・browser-history・app-usage・search-watch が 7 日まで、ほかの種類は 366 日まで","inputSchema":read_records},
        {"name":"stay_places","description":"期間に始まる滞在ごとの場所を読む。期間は 366 日まで","inputSchema":period_schema(true)},
        {"name":"place_periods","description":"場所ごとの最初と最後の日と合計時間を読む","inputSchema":{"type":"object","properties":{"next_page":{"type":"string","description":NEXT_PAGE_DESCRIPTION}},"additionalProperties":false}},
        {"name":"place_time","description":"期間の滞在時間を場所ごとにまとめる。place_kind が unnamed の行は登録していない場所で、place_id ごとに別の場所。どの場所にも当てられない滞在は unplaced にまとめる。期間は 366 日まで","inputSchema":period_schema(false)},
        {"name":"phone_app_time","description":"携帯のアプリ利用時間をまとめる。期間は 31 日まで","inputSchema":period_schema(false)},
        {"name":"pc_app_time","description":"PCのアプリ利用時間をまとめる。期間は 31 日まで","inputSchema":period_schema(false)},
        {"name":"site_visits","description":"サイトごとの訪問をまとめる。期間は 31 日まで","inputSchema":period_schema(false)},
        {"name":"day","description":"日本時間の一日の様子をまとめる。subjective_has_more が true なら、主観の記録の残りは read_records（kind=subjective）で読む","inputSchema":{"type":"object","properties":{"from":{"type":"string","description":"見たい日。日本時間の YYYY-MM-DD"}},"required":["from"],"additionalProperties":false}},
        {"name":"record_rating","description":"本人が点を言ったときだけ呼ぶ。点を AI が付けない","inputSchema":{"type":"object","properties":{"question":{"type":"string","description":"問いの番号（QS-1 から QS-10）"},"answer":{"type":"string","description":"採点された答えの文"},"score":{"type":"integer","description":"本人が言った点（1 から 5）"}},"required":["question","answer","score"],"additionalProperties":false}}
    ])
}

/// MCP の状態を持たない要求を JSON-RPC の応答へ変換する。
pub fn mcp_dispatch(request: Value) -> Value {
    if request.get("id").is_none() {
        return Value::Null;
    }
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    match method {
        "initialize" => {
            let requested = request["params"]["protocolVersion"].as_str();
            let version = match requested {
                Some(version @ (MCP_PROTOCOL_VERSION | MCP_OLD_PROTOCOL_VERSION)) => version,
                _ => MCP_PROTOCOL_VERSION,
            };
            json!({
                "jsonrpc": "2.0", "id": id,
                "result": {
                    "protocolVersion": version,
                    "capabilities": {"tools": {}, "prompts": {}},
                    "serverInfo": {"name": "ashiato-ai", "version": env!("CARGO_PKG_VERSION")}
                }
            })
        }
        "notifications/initialized" => Value::Null,
        "ping" => json!({"jsonrpc":"2.0", "id":id, "result":{}}),
        "tools/list" => json!({"jsonrpc":"2.0", "id":id, "result":{"tools":mcp_tools()}}),
        "prompts/list" => json!({"jsonrpc":"2.0", "id":id, "result":{"prompts":prompt_list()}}),
        "prompts/get" => {
            let name = request["params"]["name"].as_str().unwrap_or("");
            match question_text(name) {
                Some(text) => {
                    json!({"jsonrpc":"2.0", "id":id, "result":{"description":text,"messages":[{"role":"user","content":{"type":"text","text":text}}]}})
                }
                None => {
                    json!({"jsonrpc":"2.0", "id":id, "error":{"code":-32602,"message":"そのプロンプトはありません"}})
                }
            }
        }
        "tools/call" => {
            let name = request["params"]["name"].as_str().unwrap_or("");
            if name == "whoami" {
                tool_error(id, "起動時の接続がありません")
            } else {
                tool_error(id, "そのツールはありません")
            }
        }
        _ => {
            json!({"jsonrpc":"2.0", "id":id, "error":{"code":-32601,"message":"Method not found"}})
        }
    }
}

fn invalid_request() -> Value {
    json!({"jsonrpc":"2.0", "id":Value::Null, "error":{"code":-32600,"message":"Invalid Request"}})
}

fn tool_error(id: Value, message: &str) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "result":{"isError":true,"content":[{"type":"text","text":message}]}})
}

fn returned_count(name: &str, body: &Value) -> usize {
    if name == "day" {
        return day_returned_count(body);
    }
    let field = match name {
        "read_records" => "records",
        "stay_places" => "stays",
        "place_periods" => "places",
        "place_time" => "places",
        "phone_app_time" | "pc_app_time" => "apps",
        "site_visits" => "sites",
        _ => "records",
    };
    if name == "record_rating" {
        return 1;
    }
    body[field].as_array().map_or(0, Vec::len)
}

/// `day` は AI に渡した行と主観の記録の数を記録する。件数の数字だけを渡した種類（`material_counts`）は数えない。
fn day_returned_count(body: &Value) -> usize {
    let summaries = ["places", "phone_apps", "pc_apps", "sites"]
        .into_iter()
        .map(|field| body[field].as_array().map_or(0, Vec::len))
        .sum::<usize>();
    let subjective = body["subjective"]["records"].as_array().map_or(0, Vec::len);
    summaries + subjective
}

fn request_log_entry(endpoint: &str, params: &[(&str, String)]) -> Value {
    let mut entry = json!({"endpoint": endpoint});
    for (name, value) in params {
        match *name {
            "kind" | "from" | "to" => entry[name] = json!(value),
            _ => {}
        }
    }
    entry
}

#[derive(Clone, Copy, Debug)]
enum LogErrorKind {
    Unauthorized,
    Unreachable,
    BadResponse,
    PeriodLimit,
    StalePage,
    InvalidArguments,
}

#[derive(Debug)]
struct ClassifiedError {
    kind: LogErrorKind,
    message: String,
}

impl fmt::Display for ClassifiedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ClassifiedError {}

fn classified(kind: LogErrorKind, message: impl Into<String>) -> anyhow::Error {
    anyhow::Error::new(ClassifiedError {
        kind,
        message: message.into(),
    })
}

fn invalid_arguments(error: anyhow::Error) -> anyhow::Error {
    anyhow::Error::new(ClassifiedError {
        kind: LogErrorKind::InvalidArguments,
        message: error.to_string(),
    })
}

fn optional_string<'a>(args: &'a Value, name: &str) -> anyhow::Result<Option<&'a str>> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value)),
        Some(_) => Err(classified(
            LogErrorKind::InvalidArguments,
            format!("{name} は文字列で指定してください"),
        )),
    }
}

/// ツールが受け取る引数の名前。知らないツールは `None`。
fn tool_argument_names(name: &str) -> Option<&'static [&'static str]> {
    Some(match name {
        "read_records" => &["kind", "from", "to", "next_page"],
        "stay_places" => &["from", "to", "next_page"],
        "place_periods" => &["next_page"],
        "place_time" | "phone_app_time" | "pc_app_time" | "site_visits" => &["from", "to"],
        "day" => &["from"],
        "record_rating" => &["question", "answer", "score"],
        "whoami" => &[],
        _ => return None,
    })
}

fn validate_tool_arguments(name: &str, args: &Value) -> anyhow::Result<()> {
    let Some(allowed) = tool_argument_names(name) else {
        return Ok(()); // 知らないツールは call_tool が断る
    };
    let object = args.as_object().ok_or_else(|| {
        classified(
            LogErrorKind::InvalidArguments,
            "arguments はオブジェクトで指定してください",
        )
    })?;
    if object.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err(classified(
            LogErrorKind::InvalidArguments,
            format!("使える引数は {} だけです", allowed.join("・")),
        ));
    }
    for key in allowed.iter().filter(|key| **key != "score") {
        optional_string(args, key)?;
    }
    Ok(())
}

fn is_period_text(text: &str) -> bool {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .map(|date| date.year())
        .or_else(|_| DateTime::parse_from_rfc3339(text).map(|time| time.year()))
        .is_ok_and(|year| PERIOD_YEARS.contains(&year))
}

fn error_result_name(error: &anyhow::Error) -> &'static str {
    if not_approved_kind(error).is_some() {
        return "not_approved";
    }
    match error
        .chain()
        .find_map(|cause| cause.downcast_ref::<ClassifiedError>())
        .map(|error| error.kind)
    {
        Some(LogErrorKind::Unauthorized) => "unauthorized",
        Some(LogErrorKind::Unreachable) => "unreachable",
        Some(LogErrorKind::BadResponse) => "bad_response",
        Some(LogErrorKind::PeriodLimit) => "period_limit",
        Some(LogErrorKind::StalePage) => "stale_page",
        Some(LogErrorKind::InvalidArguments) => "invalid_arguments",
        None => "error",
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AiRole {
    External,
    Local,
}

impl AiRole {
    fn as_str(self) -> &'static str {
        match self {
            Self::External => "external",
            Self::Local => "local",
        }
    }
}

#[derive(Clone)]
pub struct SatelliteSession {
    server: String,
    credential: String,
    role: AiRole,
    satellite_name: String,
    revoked: bool,
    /// 出した続きのトークンと、それが指す位置。トークンそのものは中身を持たない。
    page_tokens: VecDeque<(String, PageToken)>,
    state_dir: Option<PathBuf>,
    last_requests: Vec<Value>,
}

/// 資格情報と、位置を含む続きのトークンを出さない。
impl fmt::Debug for SatelliteSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SatelliteSession")
            .field("role", &self.role)
            .field("revoked", &self.revoked)
            .finish_non_exhaustive()
    }
}

fn http_agent() -> ureq::Agent {
    agent_builder()
        .proxy(None)
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .new_agent()
}

#[allow(clippy::disallowed_methods)]
fn agent_builder() -> ureq::config::ConfigBuilder<ureq::typestate::AgentScope> {
    ureq::Agent::config_builder().tls_config(
        ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build(),
    )
}

fn get_json(agent: &ureq::Agent, url: &str, credential: &str) -> anyhow::Result<(u16, Value)> {
    let response = agent
        .get(url)
        .header("Authorization", &format!("Bearer {credential}"))
        .call()
        .map_err(|_| classified(LogErrorKind::Unreachable, "本体に届かない"))?;
    let status = response.status().as_u16();
    let ok = (200..300).contains(&status);
    let body = response
        .into_body()
        .into_with_config()
        .limit(RESPONSE_LIMIT_BYTES)
        .read_to_string();
    let value = match body {
        Ok(body) => serde_json::from_str(&body).ok(),
        // 断られた理由は状態の番号で伝わるので、本文が読めなくても番号を返す
        Err(_) if !ok => None,
        Err(ureq::Error::BodyExceedsLimit(_)) => {
            return Err(classified(
                LogErrorKind::BadResponse,
                format!(
                    "本体の応答が大きすぎて読めない（上限 {} MB）。期間を短くしてください",
                    RESPONSE_LIMIT_BYTES / 1024 / 1024
                ),
            ));
        }
        Err(_) => {
            return Err(classified(
                LogErrorKind::BadResponse,
                "本体の応答を最後まで読めない",
            ));
        }
    };
    match value {
        Some(value) => Ok((status, value)),
        None if !ok => Ok((status, Value::Null)),
        None => Err(classified(
            LogErrorKind::BadResponse,
            "本体の応答が JSON ではない",
        )),
    }
}

/// 本体に届いたうえで断られたか失敗したときの文。
fn refused_message(status: u16) -> String {
    if status >= 500 {
        format!("本体が失敗した（HTTP {status}）")
    } else {
        format!("本体が断った（HTTP {status}）")
    }
}

/// 接続先・資格情報・`/me` を順に確かめ、MCP のセッションを作る。
pub fn connect(server: &str, credential: &str) -> anyhow::Result<SatelliteSession> {
    connect_inner(server, credential, None)
}

/// 手元のログと採点の置き場を指定して接続する。
pub fn connect_with_state_dir(
    server: &str,
    credential: &str,
    state_dir: &Path,
) -> anyhow::Result<SatelliteSession> {
    connect_inner(server, credential, Some(state_dir.to_owned()))
}

fn connect_inner(
    server: &str,
    credential: &str,
    state_dir: Option<PathBuf>,
) -> anyhow::Result<SatelliteSession> {
    let agent = http_agent();
    let (status, body) = get_json(
        &agent,
        &format!("{}/satellite/v1/me", server.trim_end_matches('/')),
        credential,
    )?;
    if status == 401 {
        return Err(classified(
            LogErrorKind::Unauthorized,
            "資格情報が認められない",
        ));
    }
    if !(200..300).contains(&status) {
        return Err(classified(
            LogErrorKind::BadResponse,
            refused_message(status),
        ));
    }
    let satellite = &body["satellite"];
    let identifier = satellite["id"]
        .as_str()
        .context("本体の応答に衛星の識別子が無い")?;
    let role = match identifier {
        "ashiato.ai-external" => AiRole::External,
        "ashiato.ai-local" => AiRole::Local,
        _ => {
            let name = satellite["name"].as_str().unwrap_or("不明な衛星");
            bail!("この資格情報は {name} のもので、AI の衛星では使えない");
        }
    };
    Ok(SatelliteSession {
        server: server.trim_end_matches('/').to_owned(),
        credential: credential.to_owned(),
        role,
        satellite_name: satellite["name"].as_str().unwrap_or("").to_owned(),
        revoked: false,
        page_tokens: VecDeque::new(),
        state_dir,
        last_requests: Vec::new(),
    })
}

/// 続きの位置。プロセスの中だけに持ち、AI には [`new_page_token`] の文字列だけを渡す。
#[derive(Clone)]
struct PageToken {
    endpoint: String,
    kind: Option<String>,
    from: String,
    to: String,
    cursor: Option<String>,
    last_time: Option<String>,
    last_id: Option<String>,
    /// AI に返した累計件数。`page_offset` とは別に保持する。
    offset: usize,
    /// 現在の本体ページ内での位置。
    page_offset: usize,
}

/// 中身の無い短い続きのトークン。AI が一字一句写すので短くし、前に動いていたプロセスのトークンと
/// 取り違えないよう乱数にする（`RandomState` の鍵は OS の乱数から作られる）。
fn new_page_token() -> String {
    use std::hash::BuildHasher as _;
    let random = std::collections::hash_map::RandomState::new().hash_one(std::process::id());
    format!("{random:016x}")
}

fn query_escape(value: &str) -> String {
    value.bytes().fold(String::new(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
        out
    })
}

/// URL のホスト（ポートと利用者の名前は除く）。IPv6 は `[::1]` のように角括弧ごと返す。
fn url_host(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let hostport = authority.rsplit('@').next()?;
    let host = match hostport.find(']') {
        Some(end) if hostport.starts_with('[') => &hostport[..=end],
        _ => hostport.rsplit_once(':').map_or(hostport, |(host, _)| host),
    };
    (!host.is_empty()).then_some(host)
}

fn endpoint_url(server: &str, endpoint: &str, params: &[(&str, String)]) -> String {
    if params.is_empty() {
        return format!("{server}{endpoint}");
    }
    let query = params
        .iter()
        .map(|(name, value)| format!("{name}={}", query_escape(value)))
        .collect::<Vec<_>>()
        .join("&");
    format!("{server}{endpoint}?{query}")
}

fn parse_time(value: Option<&str>) -> Option<DateTime<FixedOffset>> {
    value.and_then(|text| DateTime::parse_from_rfc3339(text).ok())
}

fn create_private_state_dir(path: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(path).context("手元のフォルダを作れない")?;
    #[cfg(unix)]
    {
        let mode = std::fs::metadata(path)?.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700))
                .context("手元のフォルダの権限を直せない")?;
        }
    }
    Ok(())
}

fn open_private_append(path: &Path) -> anyhow::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.create(true).append(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        let mode = std::fs::metadata(path)?.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
                .context("手元のファイルの権限を直せない")?;
        }
    }
    Ok(file)
}

fn sort_rows(rows: &mut [Value], amount: &str, name: &str) {
    rows.sort_by(|a, b| {
        b[amount]
            .as_i64()
            .unwrap_or_default()
            .cmp(&a[amount].as_i64().unwrap_or_default())
            .then_with(|| {
                a[name]
                    .as_str()
                    .unwrap_or_default()
                    .cmp(b[name].as_str().unwrap_or_default())
            })
    });
}

/// 上位の行と、残りがあるか。まとめるツールは続きを返さないので、続きのトークン（`next_page`）とは別の欄に出す。
fn cap_rows(mut rows: Vec<Value>) -> (Vec<Value>, bool) {
    let has_more = rows.len() > PAGE_SIZE;
    rows.truncate(PAGE_SIZE);
    (rows, has_more)
}

fn api_error(
    endpoint: &str,
    kind: Option<&str>,
    status: u16,
    body: &Value,
    role: AiRole,
) -> String {
    if body["error"] == "not_approved" {
        return match (endpoint, kind) {
            ("/satellite/v1/records", Some(kind)) => {
                format!("{kind} は、この AI に承認されていない")
            }
            _ => "材料の種類（stay・place）のどれかが、この AI に承認されていない".to_owned(),
        };
    }
    let _ = role;
    match body["error"].as_str() {
        Some("unauthorized") => "資格情報が認められない".to_owned(),
        Some(error) => format!("本体が要求を断った: {error}"),
        None => refused_message(status),
    }
}

#[derive(Debug)]
struct NotApproved {
    kind: String,
}

impl fmt::Display for NotApproved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.kind == "stay・place" {
            write!(
                f,
                "材料の種類（stay・place）のどれかが、この AI に承認されていない"
            )
        } else {
            write!(f, "{} は、この AI に承認されていない", self.kind)
        }
    }
}

impl std::error::Error for NotApproved {}

fn not_approved_kind(error: &anyhow::Error) -> Option<&str> {
    error
        .downcast_ref::<NotApproved>()
        .map(|error| error.kind.as_str())
}

impl SatelliteSession {
    /// MCP 応答に載せる AI の役を返す。
    pub fn role_name(&self) -> &'static str {
        self.role.as_str()
    }

    /// MCP の一つの要求を、役を含む応答へ変換する。
    pub fn dispatch(&mut self, request: Value) -> Value {
        if let Some(requests) = request.as_array() {
            if requests.is_empty() {
                return invalid_request();
            }
            let responses: Vec<_> = requests
                .iter()
                .map(|request| {
                    if request.is_object() {
                        self.dispatch(request.clone())
                    } else {
                        invalid_request()
                    }
                })
                .filter(|response| !response.is_null())
                .collect();
            // 通知だけの配列には何も返さない（空の配列を書くと、厳しい相手が読めない）
            return if responses.is_empty() {
                Value::Null
            } else {
                Value::Array(responses)
            };
        }
        if !request.is_object() {
            return invalid_request();
        }
        if request.get("id").is_none() {
            return Value::Null;
        }
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if method == "tools/call" {
            let name = request["params"]["name"].as_str().unwrap_or("");
            let arguments = request["params"]
                .get("arguments")
                .filter(|arguments| !arguments.is_null())
                .cloned()
                .unwrap_or_else(|| json!({}));
            self.last_requests.clear();
            // 続きのトークンは呼び出しの中で古い順に捨てられるので、ログに書く引数は呼ぶ前に選ぶ
            let logged_arguments = self.loggable_arguments(name, &arguments);
            let call_result = self.call_tool(name, &arguments);
            if self.state_dir.is_some()
                && self.log_call(name, logged_arguments, &call_result).is_err()
            {
                return self.tool_error(id, "手元のログに書けないため、記録を返せない");
            }
            return match call_result {
                Ok(body) if name == "whoami" => json!({"jsonrpc":"2.0", "id":id, "result": {
                    "isError": false, "as": self.role.as_str(),
                    "content": [{"type":"text", "text":format!("{} として動作中", self.satellite_name)}],
                    "structuredContent": {"as":self.role.as_str(), "satellite":body["satellite"], "api_versions":body["api_versions"]}
                }}),
                Ok(body) => json!({"jsonrpc":"2.0", "id":id, "result": {
                    "isError": false, "as": self.role.as_str(),
                    "content": [{"type":"text", "text": format!("[{} として読んだ] {}", self.satellite_name, serde_json::to_string(&body).unwrap_or_default())}],
                    "structuredContent": {"as": self.role.as_str(), "data": body}
                }}),
                Err(message) => self.tool_error(id, &message.to_string()),
            };
        }
        mcp_dispatch(request)
    }

    fn call_tool(&mut self, name: &str, args: &Value) -> anyhow::Result<Value> {
        if self.revoked {
            return Err(classified(
                LogErrorKind::Unauthorized,
                "資格情報が認められない",
            ));
        }
        validate_tool_arguments(name, args)?;
        match name {
            "whoami" => self.get_endpoint("/satellite/v1/me", &[], None),
            "read_records" => self.read_records(args),
            "stay_places" => self.stay_places(args),
            "place_periods" => self.place_periods(args),
            "place_time" => self.place_time(args),
            "phone_app_time" => self.phone_app_time(args),
            "pc_app_time" => self.pc_app_time(args),
            "site_visits" => self.site_visits(args),
            "day" => self.day(args),
            "record_rating" => self.record_rating(args),
            _ => bail!("そのツールはありません"),
        }
    }

    fn record_rating(&self, args: &Value) -> anyhow::Result<Value> {
        let question = args["question"]
            .as_str()
            .ok_or_else(|| classified(LogErrorKind::InvalidArguments, "question がありません"))?;
        let answer = args["answer"]
            .as_str()
            .ok_or_else(|| classified(LogErrorKind::InvalidArguments, "answer がありません"))?;
        let score = args["score"]
            .as_i64()
            .ok_or_else(|| classified(LogErrorKind::InvalidArguments, "score がありません"))?;
        if question_text(question).is_none() {
            return Err(classified(
                LogErrorKind::InvalidArguments,
                "知らない問いです",
            ));
        }
        if !(1..=5).contains(&score) {
            return Err(classified(
                LogErrorKind::InvalidArguments,
                "点は 1 から 5 の範囲で指定してください",
            ));
        }
        let entry = json!({
            "at": Utc::now().to_rfc3339(),
            "as": self.role.as_str(),
            "satellite": self.satellite_name,
            "question": question,
            "answer": answer,
            "score": score,
        });
        // `dispatch` writes the call ledger after this method returns.  Check that
        // both append-only files can be opened before persisting a rating, so a
        // caller never receives an error after the rating has already been saved.
        self.ensure_state_files_writable(&["ratings.jsonl", "calls.jsonl"])?;
        self.append_state_line("ratings.jsonl", &entry)?;
        Ok(json!({"recorded":true}))
    }

    fn append_state_line(&self, filename: &str, value: &Value) -> anyhow::Result<()> {
        let Some(state_dir) = &self.state_dir else {
            return Ok(());
        };
        use std::io::Write as _;
        create_private_state_dir(state_dir)?;
        let path = state_dir.join(filename);
        let mut file = open_private_append(&path)
            .with_context(|| format!("手元のファイルを書けない: {}", path.display()))?;
        let mut line = serde_json::to_vec(value).context("手元のファイルへ JSON を書けない")?;
        line.push(b'\n');
        file.write_all(&line)
            .context("手元のファイルへ JSON を書けない")?;
        file.flush().context("手元のファイルを flush できない")?;
        Ok(())
    }

    fn ensure_state_files_writable(&self, filenames: &[&str]) -> anyhow::Result<()> {
        let Some(state_dir) = &self.state_dir else {
            return Ok(());
        };
        create_private_state_dir(state_dir)?;
        for filename in filenames {
            let path = state_dir.join(filename);
            let _ = open_private_append(&path)
                .with_context(|| format!("手元のファイルを書けない: {}", path.display()))?;
        }
        Ok(())
    }

    /// ログに書く引数。AI は記録の中身や場所の名前をどの欄にも書けるので、欄ごとに形を確かめた値だけを残し、
    /// 確かめられない値は書かない（このファイルは本体の削除が届かない写しになる。design D9）。
    fn loggable_arguments(&self, name: &str, args: &Value) -> Value {
        let mut safe = serde_json::Map::new();
        for key in tool_argument_names(name).unwrap_or_default() {
            let value = &args[*key];
            let text = value.as_str().unwrap_or_default();
            let known = match *key {
                "kind" => RECORD_KINDS.contains(&text),
                "from" | "to" => is_period_text(text),
                "question" => question_text(text).is_some(),
                "score" => value.is_i64(),
                "next_page" => self.known_position(text).is_some(),
                _ => false, // `answer` は記録の中身を含みうる
            };
            if known {
                safe.insert((*key).to_owned(), value.clone());
                if *key == "next_page" {
                    if let Some(position) = self.known_position(text) {
                        safe.insert("offset".to_owned(), json!(position.offset));
                    }
                }
            }
        }
        Value::Object(safe)
    }

    fn log_call(
        &self,
        name: &str,
        safe_args: Value,
        result: &anyhow::Result<Value>,
    ) -> anyhow::Result<()> {
        // ツールの名前も AI が書く文なので、知らない名前はそのまま残さない
        let tool = if tool_argument_names(name).is_some() {
            name
        } else {
            "unknown"
        };
        let (returned, result_name) = match result {
            Ok(body) => (returned_count(name, body), "ok"),
            Err(error) => (0, error_result_name(error)),
        };
        let entry = json!({
            "at": Utc::now().to_rfc3339(),
            "as": self.role.as_str(),
            "tool": tool,
            "args": safe_args,
            "requests": self.last_requests.clone(),
            "returned": returned,
            "result": result_name,
        });
        self.append_state_line("calls.jsonl", &entry)
    }

    fn get_endpoint(
        &mut self,
        endpoint: &str,
        params: &[(&str, String)],
        kind: Option<&str>,
    ) -> anyhow::Result<Value> {
        self.last_requests.push(request_log_entry(endpoint, params));
        let (status, body) = get_json(
            &http_agent(),
            &endpoint_url(&self.server, endpoint, params),
            &self.credential,
        )?;
        if status == 401 {
            self.revoked = true;
            return Err(classified(
                LogErrorKind::Unauthorized,
                "資格情報が認められない",
            ));
        }
        if !(200..300).contains(&status) {
            if body["error"] == "not_approved" {
                if let Some(kind) = kind {
                    return Err(anyhow::Error::new(NotApproved {
                        kind: kind.to_owned(),
                    }));
                }
                bail!("{}", api_error(endpoint, None, status, &body, self.role));
            }
            bail!("{}", api_error(endpoint, kind, status, &body, self.role));
        }
        Ok(body)
    }

    /// 続きの位置を覚え、それを指すトークンを返す。
    fn remember_position(&mut self, position: PageToken) -> String {
        let token = new_page_token();
        self.page_tokens.push_back((token.clone(), position));
        while self.page_tokens.len() > PAGE_TOKEN_LIMIT {
            self.page_tokens.pop_front();
        }
        token
    }

    fn known_position(&self, token: &str) -> Option<&PageToken> {
        self.page_tokens
            .iter()
            .find(|(known, _)| known == token)
            .map(|(_, position)| position)
    }

    fn page_position(&self, token: &str) -> anyhow::Result<PageToken> {
        self.known_position(token)
            .cloned()
            .ok_or_else(|| classified(LogErrorKind::StalePage, "続きのトークンが古い"))
    }

    fn read_records(&mut self, args: &Value) -> anyhow::Result<Value> {
        let kind = args["kind"]
            .as_str()
            .ok_or_else(|| classified(LogErrorKind::InvalidArguments, "kind がありません"))?;
        if !RECORD_KINDS.contains(&kind) {
            return Err(classified(
                LogErrorKind::InvalidArguments,
                format!("kind は次のどれかです: {}", RECORD_KINDS.join("・")),
            ));
        }
        let from_arg = args["from"]
            .as_str()
            .ok_or_else(|| classified(LogErrorKind::InvalidArguments, "from がありません"))?;
        let (from, to) =
            normalize_period(from_arg, optional_string(args, "to")?).map_err(invalid_arguments)?;
        let max_days = allowed_period_days(kind);
        if DateTime::parse_from_rfc3339(&to)? - DateTime::parse_from_rfc3339(&from)?
            > chrono::Duration::days(max_days)
        {
            return Err(classified(
                LogErrorKind::PeriodLimit,
                format!("期間が上限の {max_days} 日を越えています"),
            ));
        }
        let supplied = args["next_page"].as_str();
        let mut token = match supplied {
            Some(text) => self.page_position(text)?,
            None => PageToken {
                endpoint: "/satellite/v1/records".into(),
                kind: Some(kind.into()),
                from: from.clone(),
                to: to.clone(),
                cursor: None,
                last_time: None,
                last_id: None,
                offset: 0,
                page_offset: 0,
            },
        };
        if token.endpoint != "/satellite/v1/records"
            || token.kind.as_deref() != Some(kind)
            || token.from != from
            || token.to != to
        {
            return Err(classified(
                LogErrorKind::InvalidArguments,
                "続きのトークンがこの要求のものではありません",
            ));
        }
        let mut records = Vec::new();
        loop {
            let mut params = vec![
                ("kind", kind.to_owned()),
                ("from", from.clone()),
                ("to", to.clone()),
            ];
            if let Some(cursor) = &token.cursor {
                params.push(("cursor", cursor.clone()));
            }
            let body = self.get_endpoint(
                "/satellite/v1/records",
                &params
                    .iter()
                    .map(|(k, v)| (*k, v.clone()))
                    .collect::<Vec<_>>(),
                Some(kind),
            )?;
            let page = body["records"]
                .as_array()
                .context("本体の records が不正")?;
            for record in page {
                let after = match (&token.last_time, &token.last_id) {
                    (Some(time), Some(id)) => {
                        record["event_time"].as_str().unwrap_or("") > time.as_str()
                            || (record["event_time"].as_str() == Some(time)
                                && record["id"].as_str().unwrap_or("") > id.as_str())
                    }
                    _ => true,
                };
                if after {
                    records.push(record.clone());
                }
                if records.len() == PAGE_SIZE {
                    break;
                }
            }
            if records.len() == PAGE_SIZE {
                let last = records.last().expect("page has records");
                let last_index = page.iter().position(|record| {
                    record["event_time"] == last["event_time"] && record["id"] == last["id"]
                });
                let has_more_in_page = last_index.is_some_and(|index| {
                    page.iter().skip(index + 1).any(|record| {
                        record["event_time"].as_str().unwrap_or("")
                            > last["event_time"].as_str().unwrap_or("")
                            || (record["event_time"] == last["event_time"]
                                && record["id"].as_str().unwrap_or("")
                                    > last["id"].as_str().unwrap_or(""))
                    })
                });
                if has_more_in_page {
                    token.last_time = last["event_time"].as_str().map(str::to_owned);
                    token.last_id = last["id"].as_str().map(str::to_owned);
                    token.offset += records.len();
                    token.page_offset = last_index.map_or(0, |index| index + 1);
                } else if let Some(cursor) = body["next_cursor"].as_str() {
                    token.offset += records.len();
                    token.page_offset = 0;
                    token.cursor = Some(cursor.to_owned());
                    token.last_time = None;
                    token.last_id = None;
                } else {
                    return Ok(json!({"records": records}));
                }
                let next = self.remember_position(token);
                return Ok(json!({"records": records, "next_page": next}));
            }
            match body["next_cursor"].as_str() {
                Some(cursor) => {
                    token.cursor = Some(cursor.to_owned());
                }
                None => return Ok(json!({"records": records})),
            }
        }
    }

    fn stay_places(&mut self, args: &Value) -> anyhow::Result<Value> {
        let from_arg = args["from"]
            .as_str()
            .ok_or_else(|| classified(LogErrorKind::InvalidArguments, "from がありません"))?;
        let (from, to) =
            normalize_period(from_arg, optional_string(args, "to")?).map_err(invalid_arguments)?;
        if DateTime::parse_from_rfc3339(&to)? - DateTime::parse_from_rfc3339(&from)?
            > chrono::Duration::days(366)
        {
            return Err(classified(
                LogErrorKind::PeriodLimit,
                "期間が上限の 366 日を越えています",
            ));
        }
        let supplied = args["next_page"].as_str();
        let mut token = match supplied {
            Some(text) => self.page_position(text)?,
            None => PageToken {
                endpoint: "/satellite/v1/stay-places".into(),
                kind: None,
                from: from.clone(),
                to: to.clone(),
                cursor: None,
                last_time: None,
                last_id: None,
                offset: 0,
                page_offset: 0,
            },
        };
        if token.endpoint != "/satellite/v1/stay-places" || token.from != from || token.to != to {
            return Err(classified(
                LogErrorKind::InvalidArguments,
                "続きのトークンがこの要求のものではありません",
            ));
        }
        let mut stays = Vec::new();
        loop {
            let mut params = vec![("from", from.clone()), ("to", to.clone())];
            if let Some(cursor) = &token.cursor {
                params.push(("cursor", cursor.clone()));
            }
            let body =
                self.get_endpoint("/satellite/v1/stay-places", &params, Some("stay・place"))?;
            let page = body["stays"].as_array().context("本体の stays が不正")?;
            let last_id = token.last_id.clone();
            let start_index = last_id
                .as_deref()
                .and_then(|last_id| {
                    page.iter()
                        .position(|stay| stay["stay_id"].as_str() == Some(last_id))
                        .map(|index| index + 1)
                })
                .unwrap_or_else(|| {
                    if last_id.is_some() {
                        token.page_offset.min(page.len())
                    } else {
                        0
                    }
                });
            for (index, stay) in page.iter().enumerate().skip(start_index) {
                stays.push(stay.clone());
                if stays.len() == PAGE_SIZE {
                    let has_more_in_page = page.get(index + 1).is_some();
                    let next_cursor = body["next_cursor"].as_str();
                    if has_more_in_page {
                        token.last_id = stay["stay_id"].as_str().map(str::to_owned);
                        token.offset += stays.len();
                        // If the last id vanished between requests, begin at the
                        // previous page position. This preserves the first
                        // surviving row after a deletion without using the
                        // cumulative offset as a page-local index.
                        token.page_offset = index;
                    } else if let Some(cursor) = next_cursor {
                        token.cursor = Some(cursor.to_owned());
                        token.last_id = None;
                        token.offset += stays.len();
                        token.page_offset = 0;
                    } else {
                        return Ok(json!({"stays": stays}));
                    }
                    let next = self.remember_position(token);
                    return Ok(json!({"stays": stays, "next_page": next}));
                }
            }
            if stays.len() == PAGE_SIZE {
                let next = self.remember_position(token);
                return Ok(json!({"stays": stays, "next_page": next}));
            }
            match body["next_cursor"].as_str() {
                Some(cursor) => {
                    token.cursor = Some(cursor.to_owned());
                    token.last_id = None;
                    token.page_offset = 0;
                }
                None => return Ok(json!({"stays": stays})),
            }
        }
    }

    fn place_periods(&mut self, args: &Value) -> anyhow::Result<Value> {
        const ENDPOINT: &str = "/satellite/v1/place-periods";
        let previous = match args["next_page"].as_str() {
            Some(text) => Some(self.page_position(text)?),
            None => None,
        };
        if previous
            .as_ref()
            .is_some_and(|token| token.endpoint != ENDPOINT)
        {
            return Err(classified(
                LogErrorKind::InvalidArguments,
                "続きのトークンがこの要求のものではありません",
            ));
        }
        // 本体はこのエンドポイントをページで区切らないので、続きでも全部を読み直し、前に返した場所の後から返す
        let mut body = self.get_endpoint(ENDPOINT, &[], Some("stay・place"))?;
        let places = body["places"].as_array().context("本体の places が不正")?;
        let start = previous.as_ref().map_or(0, |token| {
            places
                .iter()
                .position(|place| place["place_id"].as_str() == token.last_id.as_deref())
                // 前に返した最後の場所が消えていたら、その場所があった位置から返す
                .map_or(token.page_offset.min(places.len()), |index| index + 1)
        });
        let end = (start + PAGE_SIZE).min(places.len());
        let page = places[start..end].to_vec();
        if end < places.len() {
            let next = self.remember_position(PageToken {
                endpoint: ENDPOINT.into(),
                kind: None,
                from: String::new(),
                to: String::new(),
                cursor: None,
                last_time: None,
                last_id: places[end - 1]["place_id"].as_str().map(str::to_owned),
                offset: previous.map_or(0, |token| token.offset) + page.len(),
                page_offset: end - 1,
            });
            body["next_page"] = json!(next);
        }
        body["places"] = Value::Array(page);
        Ok(body)
    }

    fn period_with_limit(&self, args: &Value, limit: i64) -> anyhow::Result<(String, String)> {
        let from_arg = args["from"]
            .as_str()
            .ok_or_else(|| classified(LogErrorKind::InvalidArguments, "from がありません"))?;
        let to_arg = optional_string(args, "to")?;
        let (from, to) = normalize_period(from_arg, to_arg).map_err(invalid_arguments)?;
        if DateTime::parse_from_rfc3339(&to)? - DateTime::parse_from_rfc3339(&from)?
            > chrono::Duration::days(limit)
        {
            return Err(classified(
                LogErrorKind::PeriodLimit,
                format!("期間が上限の {limit} 日を越えています"),
            ));
        }
        Ok((from, to))
    }

    fn records(&mut self, kind: &str, from: &str, to: &str) -> anyhow::Result<Vec<Value>> {
        let mut records = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut params = vec![
                ("kind", kind.to_owned()),
                ("from", from.to_owned()),
                ("to", to.to_owned()),
            ];
            if let Some(cursor) = &cursor {
                params.push(("cursor", cursor.clone()));
            }
            let body = self.get_endpoint("/satellite/v1/records", &params, Some(kind))?;
            records.extend(
                body["records"]
                    .as_array()
                    .context("本体の records が不正")?
                    .iter()
                    .cloned(),
            );
            match body["next_cursor"].as_str() {
                Some(next) => cursor = Some(next.to_owned()),
                None => return Ok(records),
            }
        }
    }

    fn stays(&mut self, from: &str, to: &str) -> anyhow::Result<Vec<Value>> {
        let mut stays = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut params = vec![("from", from.to_owned()), ("to", to.to_owned())];
            if let Some(cursor) = &cursor {
                params.push(("cursor", cursor.clone()));
            }
            let body = self.get_endpoint("/satellite/v1/stay-places", &params, Some("place"))?;
            stays.extend(
                body["stays"]
                    .as_array()
                    .context("本体の stays が不正")?
                    .iter()
                    .cloned(),
            );
            match body["next_cursor"].as_str() {
                Some(next) => cursor = Some(next.to_owned()),
                None => return Ok(stays),
            }
        }
    }

    fn place_time(&mut self, args: &Value) -> anyhow::Result<Value> {
        let (from, to) = self.period_with_limit(args, 366)?;
        let from_time = DateTime::parse_from_rfc3339(&from)?;
        let to_time = DateTime::parse_from_rfc3339(&to)?;
        let widened = (from_time - chrono::Duration::days(7)).to_rfc3339();
        let records = self.records("stay", &widened, &to)?;
        let (stays, place_not_approved) = match self.stays(&widened, &to) {
            Ok(stays) => (stays, false),
            Err(error) if not_approved_kind(&error) == Some("place") => (Vec::new(), true),
            Err(error) => return Err(error),
        };
        let places: std::collections::HashMap<_, _> = stays
            .iter()
            .filter_map(|stay| {
                Some((
                    stay["stay_id"].as_str()?,
                    (stay["place_id"].as_str()?, stay),
                ))
            })
            .collect();
        let japan = FixedOffset::east_opt(9 * 60 * 60).expect("JST offset");
        let mut totals: BTreeMap<&str, (&Value, i64, HashSet<NaiveDate>)> = BTreeMap::new();
        // どの場所にも当てられない滞在（`place` が未承認・代表点を持たない・場所の答えに無い）は、
        // 1 か所に居たように見せず、場所の行の外に合計だけを出す
        let mut unplaced: (i64, HashSet<NaiveDate>) = (0, HashSet::new());
        for record in records.iter().filter(|r| r["logical_source"] == "s01-stay") {
            let Some(start) = parse_time(record["event_time"].as_str()) else {
                continue;
            };
            let Some(end) = parse_time(
                record["end_time"]
                    .as_str()
                    .or_else(|| record["payload"]["end"].as_str()),
            ) else {
                continue;
            };
            let begin = start.max(from_time);
            let finish = end.min(to_time);
            if finish <= begin {
                continue;
            }
            let (milliseconds, days) = match places.get(record["id"].as_str().unwrap_or_default()) {
                Some((place_id, stay)) => {
                    let entry = totals
                        .entry(place_id)
                        .or_insert_with(|| (stay, 0, HashSet::new()));
                    (&mut entry.1, &mut entry.2)
                }
                None => (&mut unplaced.0, &mut unplaced.1),
            };
            *milliseconds += (finish - begin).num_milliseconds();
            let mut cursor = begin;
            while cursor < finish {
                let date = cursor.with_timezone(&japan).date_naive();
                days.insert(date);
                let next = japan
                    .from_local_datetime(
                        &(date + chrono::Days::new(1))
                            .and_hms_opt(0, 0, 0)
                            .expect("midnight"),
                    )
                    .single()
                    .expect("JST is unambiguous");
                cursor = next.min(finish);
            }
        }
        let mut rows: Vec<_> = totals
            .into_iter()
            .map(|(place_id, (stay, milliseconds, days))| {
                json!({
                    "place_name":stay["place_name"].as_str().unwrap_or("名前のない場所"),
                    "place_kind":stay["place_kind"], "place_id":place_id,
                    "minutes":milliseconds / 60_000, "days":days.len()
                })
            })
            .collect();
        sort_rows(&mut rows, "minutes", "place_name");
        let (rows, has_more) = cap_rows(rows);
        Ok(
            json!({"places":rows,"has_more":has_more,"unplaced":{"minutes":unplaced.0 / 60_000,"days":unplaced.1.len()},"not_approved": if place_not_approved { json!(["place"]) } else { json!([]) },"note":"期間の始まりより 7 日以上前から続く滞在は数えていない"}),
        )
    }

    fn phone_app_time(&mut self, args: &Value) -> anyhow::Result<Value> {
        let (from, to) = self.period_with_limit(args, 31)?;
        let from_time = DateTime::parse_from_rfc3339(&from)?;
        let to_time = DateTime::parse_from_rfc3339(&to)?;
        // 日ごとのまとめの出来事の時刻は、その日の箱の**終わり**（携帯の AppUsageRollupRecord）。本体は出来事の時刻で
        // 期間を切るので、そのまま読むと最後の日の締まった箱が外れ、前の日の箱が入る。1 日先まで読み、下で箱の日を決めて選ぶ
        let widened = (to_time + chrono::Duration::days(1)).to_rfc3339();
        let records = self.records("app-usage", &from, &widened)?;
        let japan = FixedOffset::east_opt(9 * 60 * 60).expect("JST offset");
        let mut latest: BTreeMap<(String, String), i64> = BTreeMap::new();
        // 名前（`app_label`）は引けない日があり、別のアプリと同じこともあるので、合計は package で分け、
        // 名前は表示だけに使う（いちばん新しい日の名前）
        let mut labels: std::collections::HashMap<String, (DateTime<FixedOffset>, String)> =
            std::collections::HashMap::new();
        for record in records
            .iter()
            .filter(|r| r["logical_source"] == "c01-app-usage-rollup")
        {
            let payload = &record["payload"];
            if payload["granularity"] != "daily" {
                continue;
            }
            let package = payload["package"].as_str().unwrap_or_default().to_owned();
            let begin = payload["begin"].as_str().unwrap_or_default().to_owned();
            let Some(started) = parse_time(Some(&begin)) else {
                continue;
            };
            // 箱は端末の 0 時に始まるとは限らない（取得元の `firstTimeStamp` の写し）。始まりから 24 時間の箱とみて、
            // 重なりの長いほうの日（真ん中の時刻がある日）に付ける。育つ途中の箱も同じ日になるよう `end` は使わない
            let day = (started.with_timezone(&japan) + chrono::Duration::hours(12)).date_naive();
            let day_start = japan
                .from_local_datetime(&day.and_hms_opt(0, 0, 0).expect("midnight"))
                .single()
                .expect("JST is unambiguous");
            if day_start < from_time || day_start >= to_time {
                continue;
            }
            if let Some(label) = payload["app_label"].as_str() {
                if labels.get(&package).is_none_or(|(at, _)| started >= *at) {
                    labels.insert(package.clone(), (started, label.to_owned()));
                }
            }
            let ms = payload["total_foreground_ms"].as_i64().unwrap_or(0);
            let longest = latest.entry((package, begin)).or_default();
            *longest = ms.max(*longest);
        }
        let mut totals: BTreeMap<String, i64> = BTreeMap::new();
        for ((package, _), milliseconds) in latest {
            *totals.entry(package).or_default() += milliseconds;
        }
        let mut rows: Vec<_> = totals
            .into_iter()
            .map(|(package, milliseconds)| {
                let name = labels.get(&package).map_or(&package, |(_, label)| label);
                json!({"app_name":name,"package":package,"minutes":milliseconds / 60_000})
            })
            .collect();
        sort_rows(&mut rows, "minutes", "app_name");
        let (rows, has_more) = cap_rows(rows);
        Ok(
            json!({"apps":rows,"has_more":has_more,"note":"携帯の 1 日ごとのまとめは 0 時に区切られているとは限らない。0 時をまたぐまとめは、重なりの長いほうの日に全部を付けた"}),
        )
    }

    fn pc_app_time(&mut self, args: &Value) -> anyhow::Result<Value> {
        let (from, to) = self.period_with_limit(args, 31)?;
        let start = DateTime::parse_from_rfc3339(&from)?;
        let finish = DateTime::parse_from_rfc3339(&to)?;
        // 期間の前に始まった前景と、離席から戻った記録（出来事の時刻は離席の始まり）も要るので、
        // 1 日前から読み、下で期間に重なる部分だけを数える
        let widened = (start - chrono::Duration::days(1)).to_rfc3339();
        let mut records = self.records("window", &widened, &to)?;
        // 離席の enter と leave は出来事の時刻が同じ（どちらも離席の始まり）なので、同じ時刻では enter を先に見る
        records.sort_by_key(|r| {
            let leave = r["payload"]["transition"].as_str() == Some("leave");
            (
                r["event_time"].as_str().unwrap_or_default().to_owned(),
                leave,
            )
        });
        let mut totals: BTreeMap<String, i64> = BTreeMap::new();
        let mut add_segment =
            |name: &str, begin: DateTime<FixedOffset>, end: DateTime<FixedOffset>| {
                // 60 分の上限は区間の本当の始まりから数え、その後で期間に切る
                let end = end.min(begin + chrono::Duration::minutes(60)).min(finish);
                let begin = begin.max(start);
                if end > begin {
                    *totals.entry(name.to_owned()).or_default() += (end - begin).num_milliseconds();
                }
            };
        // これまでに見た離席の終わり。前景を見失っている間（除外・電源の切れの後）に離席に入っても覚えておき、
        // 離席の間に届いた前景を、戻った時刻から数える
        let mut idle_until: Option<DateTime<FixedOffset>> = None;
        // 直前の前景のアプリと、数え始める時刻（離席の間は None か、戻る時刻）
        let mut active: Option<(String, Option<DateTime<FixedOffset>>)> = None;
        for record in &records {
            if record["logical_source"] != "c02-window" {
                continue;
            }
            let Some(at) = parse_time(record["event_time"].as_str()) else {
                continue;
            };
            let payload = &record["payload"];
            let kind = payload["kind"].as_str().unwrap_or_default();
            if !matches!(kind, "foreground" | "idle" | "powered-off" | "excluded") {
                continue;
            }
            // 数え始めがこの記録より後（まだ離席の間）なら、区間はまだ始まっていない
            if let Some((name, begin)) = active.as_mut() {
                if let Some(begin) = begin.take_if(|begin| *begin <= at) {
                    add_segment(name, begin, at);
                }
            }
            match kind {
                "foreground" => {
                    let name = payload["app_name"]
                        .as_str()
                        .or_else(|| payload["process_name"].as_str())
                        .unwrap_or("不明なアプリ");
                    let begin = idle_until.map_or(at, |until| until.max(at));
                    active = Some((name.to_owned(), Some(begin)));
                }
                // 戻った時刻は leave の `range_end`（出来事の時刻は離席の始まり）。前景が変わっていなければ
                // 収集アプリは新しい前景を出さないので、直前のアプリをここから数え直す
                "idle" if payload["transition"].as_str() == Some("leave") => {
                    let returned = parse_time(payload["range_end"].as_str());
                    idle_until = idle_until.max(returned);
                    if let Some((_, begin)) = active.as_mut() {
                        *begin = returned.and(idle_until);
                    }
                }
                "idle" => {}
                _ => active = None,
            }
        }
        let mut rows: Vec<_> = totals
            .into_iter()
            .map(|(app, milliseconds)| json!({"app_name":app,"minutes":milliseconds / 60_000}))
            .collect();
        sort_rows(&mut rows, "minutes", "app_name");
        let (rows, has_more) = cap_rows(rows);
        Ok(
            json!({"apps":rows,"has_more":has_more,"note":"衛星向け API は PC を見分けないため、PC の記録を一本の並びとして数えた。PC が 2 台以上あるときは、1 台が離席している間、ほかの PC の利用も数えない。期間の始まりより 24 時間以上前から続く離席の後は、次に前景が変わるまで数えていない"}),
        )
    }

    fn site_visits(&mut self, args: &Value) -> anyhow::Result<Value> {
        let (from, to) = self.period_with_limit(args, 31)?;
        let records = self.records("browser-history", &from, &to)?;
        let mut seen = HashSet::new();
        let mut totals: BTreeMap<String, i64> = BTreeMap::new();
        for record in records.iter().filter(|r| {
            r["logical_source"] == "c02-browser-history" && r["payload"]["kind"] == "visit"
        }) {
            let payload = &record["payload"];
            let Some(url) = payload["url"].as_str() else {
                continue;
            };
            let Some(host) = url_host(url).map(str::to_owned) else {
                continue;
            };
            let key = format!(
                "{}\0{}",
                url,
                record["event_time"].as_str().unwrap_or_default()
            );
            if seen.insert(key) {
                *totals.entry(host).or_default() += 1;
            }
        }
        let mut rows: Vec<_> = totals
            .into_iter()
            .map(|(host, count)| json!({"host":host,"count":count}))
            .collect();
        sort_rows(&mut rows, "count", "host");
        let (rows, has_more) = cap_rows(rows);
        Ok(json!({"sites":rows,"has_more":has_more}))
    }

    fn day(&mut self, args: &Value) -> anyhow::Result<Value> {
        if args["from"]
            .as_str()
            .is_some_and(|from| NaiveDate::parse_from_str(from, "%Y-%m-%d").is_err())
        {
            return Err(classified(
                LogErrorKind::InvalidArguments,
                "from は日本時間の日 YYYY-MM-DD で指定してください（時刻は受けない）",
            ));
        }
        let (from, to) = self.period_with_limit(args, 1)?;
        let mut not_approved = Vec::new();
        let places = match self.place_time(&json!({"from":from,"to":to})) {
            Ok(value) => value,
            Err(error) => {
                let Some(kind) = not_approved_kind(&error) else {
                    return Err(error);
                };
                not_approved.push(kind.to_owned());
                json!({"places":[],"note":"期間の始まりより 7 日以上前から続く滞在は数えていない"})
            }
        };
        if places["not_approved"]
            .as_array()
            .is_some_and(|kinds| !kinds.is_empty())
        {
            not_approved.push("place".to_owned());
        }
        let phone = match self.phone_app_time(&json!({"from":from,"to":to})) {
            Ok(value) => value,
            Err(error) => {
                let Some(kind) = not_approved_kind(&error) else {
                    return Err(error);
                };
                not_approved.push(kind.to_owned());
                json!({"apps":[]})
            }
        };
        let pc = match self.pc_app_time(&json!({"from":from,"to":to})) {
            Ok(value) => value,
            Err(error) => {
                let Some(kind) = not_approved_kind(&error) else {
                    return Err(error);
                };
                not_approved.push(kind.to_owned());
                json!({"apps":[]})
            }
        };
        let sites = match self.site_visits(&json!({"from":from,"to":to})) {
            Ok(value) => value,
            Err(error) => {
                let Some(kind) = not_approved_kind(&error) else {
                    return Err(error);
                };
                not_approved.push(kind.to_owned());
                json!({"sites":[]})
            }
        };
        let mut subjective_has_more = false;
        let subjective = match self.records("subjective", &from, &to) {
            Ok(records) => {
                let (records, has_more) = cap_rows(records);
                subjective_has_more = has_more;
                json!({"records":records})
            }
            Err(error) if not_approved_kind(&error) == Some("subjective") => {
                not_approved.push("subjective".to_owned());
                json!({"not_approved":true,"message":"subjective は、この AI に承認されていない"})
            }
            Err(error) => return Err(error),
        };
        let mut material_counts = serde_json::Map::new();
        for kind in ["search-watch", "operation"]
            .into_iter()
            .chain(DAY_OTHER_MATERIAL_KINDS)
        {
            match self.records(kind, &from, &to) {
                Ok(records) => {
                    material_counts.insert(kind.to_owned(), json!(records.len()));
                }
                Err(error) if not_approved_kind(&error) == Some(kind) => {
                    not_approved.push(kind.to_owned());
                }
                Err(error) => return Err(error),
            }
        }
        Ok(
            json!({"date":args["from"],"places":places["places"],"places_has_more":places["has_more"] == true,"unplaced":places["unplaced"],"phone_apps":phone["apps"],"phone_apps_has_more":phone["has_more"] == true,"phone_apps_note":phone["note"],"pc_apps":pc["apps"],"pc_apps_has_more":pc["has_more"] == true,"pc_apps_note":pc["note"],"sites":sites["sites"],"sites_has_more":sites["has_more"] == true,"subjective":subjective,"subjective_has_more":subjective_has_more,"material_counts":material_counts,"not_approved":not_approved,"note":places["note"]}),
        )
    }

    fn tool_error(&self, id: Value, message: &str) -> Value {
        let message = format!("[{} として読んだ] {message}", self.satellite_name);
        let mut response = tool_error(id, &message);
        response["result"]["as"] = json!(self.role.as_str());
        response["result"]["structuredContent"] = json!({"as": self.role.as_str()});
        response
    }
}

/// 標準入出力で改行区切りの JSON-RPC を処理する。
pub fn serve(server: &str, credential: &str) -> anyhow::Result<()> {
    let state_dir = default_state_dir()?;
    serve_with_state_dir(server, credential, &state_dir)
}

/// 標準入出力で改行区切りの JSON-RPC を処理し、指定した手元のフォルダへ記録する。
pub fn serve_with_state_dir(
    server: &str,
    credential: &str,
    state_dir: &Path,
) -> anyhow::Result<()> {
    let mut session = connect_with_state_dir(server, credential, state_dir)?;
    use std::io::{BufRead as _, Write as _};
    let absolute_state_dir =
        std::path::absolute(state_dir).context("手元のフォルダの絶対パスを作れない")?;
    // log-ok: state directory contains no credential or record content and helps the user locate local logs.
    writeln!(
        std::io::stderr().lock(),
        "手元のフォルダ: {}",
        absolute_state_dir.display()
    )
    .context("標準エラーへ手元のフォルダを書けない")?;
    let mut stdin = std::io::stdin().lock();
    let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());
    let mut line = Vec::new();
    loop {
        // 文字列としては読まない。UTF-8 でない行も、壊れた JSON と同じに断って続ける
        line.clear();
        if stdin
            .read_until(b'\n', &mut line)
            .context("標準入力を読めない")?
            == 0
        {
            break;
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        let response = match serde_json::from_slice::<Value>(&line) {
            Ok(request) => session.dispatch(request),
            Err(_) => {
                json!({"jsonrpc":"2.0", "id":Value::Null, "error":{"code":-32700,"message":"Parse error"}})
            }
        };
        if !response.is_null() {
            serde_json::to_writer(&mut stdout, &response).context("標準出力へ返せない")?;
            stdout
                .write_all(b"\n")
                .context("標準出力へ改行を書けない")?;
            stdout.flush().context("標準出力を flush できない")?;
        }
    }
    Ok(())
}

fn default_state_dir() -> anyhow::Result<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .map(|path| path.join("ashiato-ai"))
            .context("手元のフォルダを決められない")
    }
    #[cfg(not(windows))]
    {
        Ok(std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state"))
            })
            .context("手元のフォルダを決められない")?
            .join("ashiato-ai"))
    }
}

/// 接続先が許可されたスキームと loopback 規則を満たすことを検査する。
pub fn validate_server_url(url: &str) -> anyhow::Result<()> {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://").context("接続先の形式が不正")?;
    if scheme.eq_ignore_ascii_case("https") {
        return Ok(());
    }
    if !scheme.eq_ignore_ascii_case("http") {
        bail!("接続先は http または https でなければならない");
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = authority.rsplit('@').next().unwrap_or("");
    let host = match hostport.strip_prefix('[') {
        Some(value) => value.split(']').next().unwrap_or(""),
        None => hostport.rsplit_once(':').map_or(hostport, |(host, _)| host),
    };
    if !matches!(
        host.to_ascii_lowercase().as_str(),
        "127.0.0.1" | "::1" | "localhost"
    ) {
        bail!("接続先が暗号化されていない（loopback 以外への http は拒否されます）");
    }
    Ok(())
}

/// 資格情報名が安全な保管場所の要素であることを検査する。
pub fn validate_credential_name(name: &str) -> anyhow::Result<()> {
    if !(1..=32).contains(&name.len())
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        bail!("資格情報の名前は英小文字・数字・- の 1〜32 文字で指定してください");
    }
    Ok(())
}

#[cfg(not(windows))]
fn credential_path(config_dir: &Path, name: &str) -> PathBuf {
    config_dir
        .join("ashiato-ai")
        .join(format!("{name}.credential"))
}

#[cfg(not(windows))]
fn file_path(config_dir: Option<&Path>, name: &str) -> anyhow::Result<PathBuf> {
    let root = match config_dir {
        Some(path) => path.to_path_buf(),
        None => std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .context("設定の置き場を決められない")?,
    };
    Ok(credential_path(&root, name))
}

#[cfg(not(windows))]
fn credential_set_file(config_dir: Option<&Path>, name: &str, value: &str) -> anyhow::Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let path = file_path(config_dir, name)?;
    let parent = path.parent().context("資格情報の置き場が不正")?;
    std::fs::create_dir_all(parent).context("資格情報の置き場を作れない")?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&path)
        .with_context(|| format!("資格情報を書けない: {}", path.display()))?;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.write_all(value.as_bytes())?;
    Ok(())
}

#[cfg(windows)]
fn credential_set_file(_config_dir: Option<&Path>, name: &str, value: &str) -> anyhow::Result<()> {
    ashiato_winsvc::write_generic(&format!("ashiato-ai/{name}"), value).map_err(anyhow::Error::msg)
}

#[cfg(not(windows))]
fn credential_read_file(config_dir: Option<&Path>, name: &str) -> anyhow::Result<Option<String>> {
    use std::os::unix::fs::PermissionsExt;
    let path = file_path(config_dir, name)?;
    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).with_context(|| format!("資格情報を読めない: {}", path.display()))
        }
    };
    if metadata.permissions().mode() & 0o077 != 0 {
        bail!("資格情報ファイルの権限が広すぎる");
    }
    Ok(Some(
        std::fs::read_to_string(path)?
            .trim_end_matches(['\r', '\n'])
            .to_owned(),
    ))
}

#[cfg(windows)]
fn credential_read_file(_config_dir: Option<&Path>, name: &str) -> anyhow::Result<Option<String>> {
    ashiato_winsvc::read_generic(&format!("ashiato-ai/{name}")).map_err(anyhow::Error::msg)
}

#[cfg(not(windows))]
fn credential_clear_file(config_dir: Option<&Path>, name: &str) -> anyhow::Result<()> {
    let path = file_path(config_dir, name)?;
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).context("資格情報を消せない"),
    }
}

#[cfg(windows)]
fn credential_clear_file(_config_dir: Option<&Path>, name: &str) -> anyhow::Result<()> {
    ashiato_winsvc::delete_generic(&format!("ashiato-ai/{name}")).map_err(anyhow::Error::msg)
}

/// 指定名の資格情報を OS の保護された保管場所へ保存する。
pub fn credential_set(config_dir: Option<&Path>, name: &str, value: &str) -> anyhow::Result<()> {
    validate_credential_name(name)?;
    credential_set_file(config_dir, name, value)
}

/// 指定名の資格情報を保管場所から読み出す。
pub fn credential_read(config_dir: Option<&Path>, name: &str) -> anyhow::Result<Option<String>> {
    validate_credential_name(name)?;
    credential_read_file(config_dir, name)
}

/// 指定名の資格情報を保管場所から削除する。
pub fn credential_clear(config_dir: Option<&Path>, name: &str) -> anyhow::Result<()> {
    validate_credential_name(name)?;
    credential_clear_file(config_dir, name)
}
