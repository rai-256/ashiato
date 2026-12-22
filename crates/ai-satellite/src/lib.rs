// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services

use anyhow::{bail, Context as _};
use serde_json::{json, Value};
use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;

const MCP_PROTOCOL_VERSION: &str = "2025-06-18";
const MCP_OLD_PROTOCOL_VERSION: &str = "2025-03-26";

/// MCP で現在公開しているツール名を返す。
pub fn mcp_tool_names() -> Vec<&'static str> {
    vec!["whoami"]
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
        "tools/list" => json!({
            "jsonrpc":"2.0", "id":id,
            "result":{"tools":[{"name":"whoami","description":"役と衛星の名前を確かめる","inputSchema":{"type":"object","properties":{},"additionalProperties":false}}]}
        }),
        "prompts/list" => json!({"jsonrpc":"2.0", "id":id, "result":{"prompts":[]}}),
        "prompts/get" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {"code": -32602, "message": "そのプロンプトはありません"}
        }),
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

fn tool_error(id: Value, message: &str) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "result":{"isError":true,"content":[{"type":"text","text":message}]}})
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

#[derive(Clone, Debug)]
pub struct SatelliteSession {
    server: String,
    credential: String,
    role: AiRole,
    satellite_name: String,
    api_versions: Value,
    revoked: bool,
}

fn http_agent() -> ureq::Agent {
    agent_builder()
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
        .with_context(|| "本体に届かない")?;
    let status = response.status().as_u16();
    let body = response
        .into_body()
        .read_to_string()
        .context("本体の応答を読めない")?;
    let value = serde_json::from_str(&body).context("本体の応答が JSON ではない")?;
    Ok((status, value))
}

/// 接続先・資格情報・`/me` を順に確かめ、MCP のセッションを作る。
pub fn connect(server: &str, credential: &str) -> anyhow::Result<SatelliteSession> {
    let agent = http_agent();
    let (status, body) = get_json(
        &agent,
        &format!("{}/satellite/v1/me", server.trim_end_matches('/')),
        credential,
    )?;
    if status == 401 {
        bail!("資格情報が認められない");
    }
    if !(200..300).contains(&status) {
        bail!("本体に届かない");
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
        api_versions: body["api_versions"].clone(),
        revoked: false,
    })
}

impl SatelliteSession {
    /// MCP 応答に載せる AI の役を返す。
    pub fn role_name(&self) -> &'static str {
        self.role.as_str()
    }

    /// MCP の一つの要求を、役を含む応答へ変換する。
    pub fn dispatch(&mut self, request: Value) -> Value {
        if request.get("id").is_none() {
            return Value::Null;
        }
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if method == "tools/call" && request["params"]["name"] == "whoami" {
            if self.revoked {
                return self.tool_error(id, "資格情報が認められない");
            }
            match get_json(
                &http_agent(),
                &format!("{}/satellite/v1/me", self.server),
                &self.credential,
            ) {
                Ok((401, _)) => {
                    self.revoked = true;
                    return self.tool_error(id, "資格情報が認められない");
                }
                Err(_) => return self.tool_error(id, "本体に届かない"),
                Ok((status, _)) if !(200..300).contains(&status) => {
                    return self.tool_error(id, "本体に届かない");
                }
                Ok(_) => {}
            }
            return json!({"jsonrpc":"2.0", "id":id, "result": {
                "isError": false,
                "as": self.role.as_str(),
                "content": [{"type":"text","text":format!("{} として動作中", self.satellite_name)}],
                "structuredContent": {"as":self.role.as_str(), "satellite":{"name":self.satellite_name}, "api_versions":self.api_versions}
            }});
        }
        let mut response = mcp_dispatch(request);
        if method == "tools/call" {
            response["result"]["structuredContent"] = json!({"as": self.role.as_str()});
        }
        response
    }

    fn tool_error(&self, id: Value, message: &str) -> Value {
        let mut response = tool_error(id, message);
        response["result"]["as"] = json!(self.role.as_str());
        response["result"]["structuredContent"] = json!({"as": self.role.as_str()});
        response
    }
}

/// 標準入出力で改行区切りの JSON-RPC を処理する。
pub fn serve(server: &str, credential: &str) -> anyhow::Result<()> {
    let mut session = connect(server, credential)?;
    use std::io::{BufRead as _, Write as _};
    let stdin = std::io::stdin();
    let mut stdout = std::io::BufWriter::new(std::io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line.context("標準入力を読めない")?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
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
