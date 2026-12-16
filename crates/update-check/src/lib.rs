// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services

use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::{DateTime, Duration, Utc};
use ring::signature::{UnparsedPublicKey, ED25519};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// 署名ファイルの検証に失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelVerificationError {
    Missing(&'static str),
    UnknownLine,
    Duplicate(&'static str),
    Mismatch(&'static str),
    UntrustedKey,
    InvalidSignature,
}

impl std::fmt::Display for LabelVerificationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "署名ファイルに {name} が無い"),
            Self::UnknownLine => f.write_str("署名ファイルに知らない行がある"),
            Self::Duplicate(name) => write!(f, "署名ファイルに {name} が 2 つある"),
            Self::Mismatch(name) => write!(f, "署名ファイルの {name} が合わない"),
            Self::UntrustedKey => f.write_str("署名ファイルの鍵を信じられない"),
            Self::InvalidSignature => f.write_str("署名が合わない"),
        }
    }
}

impl std::error::Error for LabelVerificationError {}

/// ネットワークに接続せず、署名ファイルと対象実行ファイルの組を検証する。
pub fn verify_label_signature(
    input: &[u8],
    trusted_public_keys: &[&[u8]],
    expected_number: &str,
    executable_name: &str,
    executable_sha256: &str,
) -> Result<(), LabelVerificationError> {
    let text = std::str::from_utf8(input).map_err(|_| LabelVerificationError::UnknownLine)?;
    let mut seen_header = false;
    let mut number = None;
    let mut commit = None;
    let mut hashes = Vec::new();
    let mut key_fingerprint = None;
    let mut signature = None;
    let mut signed_end = None;

    for (offset, line_with_newline) in text.split_inclusive('\n').enumerate() {
        // 署名の行の後に行を置かない（署名の外の行を受け付けない）。どの行も改行で終える
        // （シェルの確かめ `label-key.sh verify` と同じファイルだけを通す。review/code.md R18）
        if signature.is_some() {
            return Err(LabelVerificationError::UnknownLine);
        }
        let Some(line) = line_with_newline.strip_suffix('\n') else {
            return Err(LabelVerificationError::UnknownLine);
        };
        if line == "ashiato-label 1" {
            if offset != 0 {
                return Err(LabelVerificationError::UnknownLine);
            }
            if seen_header {
                return Err(LabelVerificationError::Duplicate("ashiato-label"));
            }
            seen_header = true;
        } else if let Some(value) = line.strip_prefix("number ") {
            if number.replace(value).is_some() {
                return Err(LabelVerificationError::Duplicate("number"));
            }
        } else if let Some(value) = line.strip_prefix("commit ") {
            if commit.replace(value).is_some() {
                return Err(LabelVerificationError::Duplicate("commit"));
            }
        } else if let Some(value) = line.strip_prefix("sha256 ") {
            let Some((hash, name)) = value.split_once(' ') else {
                return Err(LabelVerificationError::UnknownLine);
            };
            if hashes.iter().any(|(_, existing)| *existing == name) {
                return Err(LabelVerificationError::Duplicate("sha256"));
            }
            if !LABEL_EXECUTABLES.contains(&name) {
                return Err(LabelVerificationError::UnknownLine);
            }
            hashes.push((hash, name));
        } else if let Some(value) = line.strip_prefix("key ") {
            if key_fingerprint.replace(value).is_some() {
                return Err(LabelVerificationError::Duplicate("key"));
            }
        } else if let Some(value) = line.strip_prefix("signature ") {
            if signature.replace(value).is_some() {
                return Err(LabelVerificationError::Duplicate("signature"));
            }
            signed_end = Some(
                text[..text
                    .split_inclusive('\n')
                    .take(offset)
                    .map(str::len)
                    .sum::<usize>()]
                    .len(),
            );
        } else {
            return Err(LabelVerificationError::UnknownLine);
        }
    }

    if !seen_header {
        return Err(LabelVerificationError::Missing("ashiato-label"));
    }
    let number = number.ok_or(LabelVerificationError::Missing("number"))?;
    if number != expected_number {
        return Err(LabelVerificationError::Mismatch("number"));
    }
    let commit = commit.ok_or(LabelVerificationError::Missing("commit"))?;
    if commit.len() != 40 || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(LabelVerificationError::Mismatch("commit"));
    }
    for name in LABEL_EXECUTABLES {
        if !hashes.iter().any(|(_, existing)| *existing == name) {
            return Err(LabelVerificationError::Missing("sha256"));
        }
    }
    let hash = hashes
        .iter()
        .find(|(_, name)| *name == executable_name)
        .map(|(hash, _)| *hash)
        .ok_or(LabelVerificationError::Mismatch("実行ファイル"))?;
    if hash != executable_sha256 {
        return Err(LabelVerificationError::Mismatch("sha256"));
    }
    let key_fingerprint = key_fingerprint.ok_or(LabelVerificationError::Missing("key"))?;
    let trusted_key = trusted_public_keys
        .iter()
        .find(|key| {
            let digest = Sha256::digest(key);
            let fingerprint = hex_prefix(&digest);
            fingerprint == key_fingerprint
        })
        .copied()
        .ok_or(LabelVerificationError::UntrustedKey)?;
    let signature = signature.ok_or(LabelVerificationError::Missing("signature"))?;
    let signature = STANDARD
        .decode(signature)
        .map_err(|_| LabelVerificationError::InvalidSignature)?;
    let signed_end = signed_end.ok_or(LabelVerificationError::Missing("signature"))?;
    UnparsedPublicKey::new(&ED25519, trusted_key)
        .verify(&input[..signed_end], &signature)
        .map_err(|_| LabelVerificationError::InvalidSignature)
}

/// 所有者ごとの組み込み鍵の表現を、署名判定の共通入口へ渡す。
pub fn verify_label_signature_owned(
    signature: &[u8],
    trusted_public_keys: &[Vec<u8>],
    expected_number: &str,
    executable_name: &str,
    executable_sha256: &str,
) -> Result<(), LabelVerificationError> {
    let refs: Vec<&[u8]> = trusted_public_keys.iter().map(Vec::as_slice).collect();
    verify_label_signature(
        signature,
        &refs,
        expected_number,
        executable_name,
        executable_sha256,
    )
}

const LABEL_EXECUTABLES: [&str; 4] = [
    "ashiato-setup.exe",
    "ashiato-server.exe",
    "ashiato-updater.exe",
    "ashiato-collector-windows.exe",
];

fn hex_prefix(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut result = String::with_capacity(16);
    for byte in &bytes[..8] {
        let _ = write!(result, "{byte:02x}");
    }
    result
}

/// GitHub release に許される入力の最大サイズ。
pub const MAX_RELEASES_JSON_BYTES: usize = 64 * 1024;
/// 正式版・ベータ版の更新確認の問い合わせ先。
pub const RELEASES_PATH: &str = "/repos/rai-256/ashiato/releases?per_page=20";
/// 開発版の更新確認の問い合わせ先。
pub const NIGHTLY_RELEASE_PATH: &str = "/repos/rai-256/ashiato/releases/tags/nightly";
/// 更新確認で許される HTTP 見出しの名前。
pub const UPDATE_CHECK_HEADERS: [&str; 5] = [
    "Host",
    "User-Agent",
    "Accept",
    "Accept-Encoding",
    "Connection",
];
/// 配布物取得要求に許される HTTP 見出しの名前。
/// 更新確認要求と同じ見出しだけを使い、端末固有の情報を送らない。
pub const ASSET_DOWNLOAD_HEADERS: [&str; 5] = UPDATE_CHECK_HEADERS;
/// GitHub release API が返す配布物 URL の許された接頭辞。
pub const RELEASE_DOWNLOAD_URL_PREFIX: &str =
    "https://github.com/rai-256/ashiato/releases/download/";
/// GitHub の署名付き配布物転送先として許された宛先。
pub const RELEASE_ASSET_HOST: &str = "https://release-assets.githubusercontent.com/";
/// 更新確認の User-Agent。
pub const UPDATE_CHECK_USER_AGENT: &str = "ashiato-update-check";
/// GitHub API の応答形式。
pub const UPDATE_CHECK_ACCEPT: &str = "application/vnd.github+json";
/// 状態ファイルの名前。
pub const STATUS_FILE: &str = "status.json";

/// Windows 配布版が共有する更新係のサービス名と状態の置き場。
/// インストーラ・更新係・サーバが同じ値を使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdaterLayout {
    pub service: &'static str,
    pub directory: &'static str,
}

pub const fn updater_layout(development: bool) -> UpdaterLayout {
    if development {
        UpdaterLayout {
            service: "ashiato-updater-dev",
            directory: r"C:\ProgramData\ashiato-updater-dev",
        }
    } else {
        UpdaterLayout {
            service: "ashiato-updater",
            directory: r"C:\ProgramData\ashiato-updater",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Component {
    Server,
    CollectorWindows,
    Android,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    #[serde(default)]
    pub browser_download_url: Option<String>,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub draft: bool,
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub latest: Option<String>,
    pub update_available: bool,
}

/// URL と SHA-256 digest が検証済みの配布物を選ぶ。
pub fn select_asset(component: Component, release: &Release) -> Option<Asset> {
    if release.draft {
        return None;
    }
    let dev = release.tag_name == "nightly";
    release
        .assets
        .iter()
        .find(|asset| {
            asset_version(component, &asset.name, dev).is_some()
                && asset
                    .browser_download_url
                    .as_deref()
                    .is_some_and(|url| url.starts_with(RELEASE_DOWNLOAD_URL_PREFIX))
                && asset.digest.as_deref().is_some_and(is_sha256_digest)
        })
        .cloned()
}

/// 公開リリースから、指定した版のラベル署名ファイルを選ぶ。
/// 署名ファイルは通常の更新配布物ではないため、`select_asset` とは分ける。
pub fn select_label_signature_asset(release: &Release, version: &str) -> Option<Asset> {
    if release.draft {
        return None;
    }
    let expected = format!("ashiato-label-{version}-build.sig");
    release
        .assets
        .iter()
        .find(|asset| {
            asset.name == expected
                && asset
                    .browser_download_url
                    .as_deref()
                    .is_some_and(|url| url.starts_with(RELEASE_DOWNLOAD_URL_PREFIX))
        })
        .cloned()
}

/// 配布物の 302 転送先が許された GitHub の宛先かを返す。
pub fn is_allowed_redirect_destination(url: &str) -> bool {
    url.starts_with(RELEASE_ASSET_HOST)
}

fn is_sha256_digest(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckReason {
    Unreachable,
    Timeout,
    RateLimited,
    NotFound,
    Unreadable,
    NoDestination,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckRecord {
    pub at: DateTime<Utc>,
    pub ok: bool,
    pub reason: Option<CheckReason>,
    pub latest: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub latest: Option<String>,
    pub found_at: Option<DateTime<Utc>>,
    pub checked_at: Option<DateTime<Utc>>,
    pub last_ok_at: Option<DateTime<Utc>>,
    pub last_reason: Option<CheckReason>,
    pub notified_version: Option<String>,
    #[serde(default)]
    pub stale_notified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputError {
    TooLarge,
    InvalidJson(String),
    InvalidVersion(String),
    InvalidTimestamp(String),
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge => f.write_str("release JSON が 64 KiB を超えている"),
            Self::InvalidJson(e) => write!(f, "release JSON が読めない: {e}"),
            Self::InvalidVersion(e) => write!(f, "版番号が読めない: {e}"),
            Self::InvalidTimestamp(e) => write!(f, "RFC 3339 が読めない: {e}"),
        }
    }
}

impl std::error::Error for InputError {}

/// 64 KiB 以下の GitHub release JSON を読む。
pub fn parse_releases(input: &[u8]) -> Result<Vec<Release>, InputError> {
    if input.len() > MAX_RELEASES_JSON_BYTES {
        return Err(InputError::TooLarge);
    }
    serde_json::from_slice(input).map_err(|error| InputError::InvalidJson(error.to_string()))
}

/// サイズを制限し、保存した状態を検証しながら読む。
pub fn parse_status(input: &[u8]) -> Result<Status, InputError> {
    if input.len() > MAX_RELEASES_JSON_BYTES {
        return Err(InputError::TooLarge);
    }
    let status: Status = serde_json::from_slice(input)
        .map_err(|error| InputError::InvalidJson(error.to_string()))?;
    validate_optional_version(status.latest.as_deref())?;
    validate_optional_version(status.notified_version.as_deref())?;
    Ok(status)
}

/// サイズを制限し、記録の版と時刻を検証しながら JSON Lines の一行を読む。
pub fn parse_record_line(input: &[u8]) -> Result<CheckRecord, InputError> {
    if input.len() > MAX_RELEASES_JSON_BYTES {
        return Err(InputError::TooLarge);
    }
    let record: CheckRecord = serde_json::from_slice(input)
        .map_err(|error| InputError::InvalidJson(error.to_string()))?;
    validate_optional_version(record.latest.as_deref())?;
    Ok(record)
}

/// RFC 3339 の時刻を読む。
pub fn parse_rfc3339(input: &str) -> Result<DateTime<Utc>, InputError> {
    DateTime::parse_from_rfc3339(input)
        .map(|value| value.with_timezone(&Utc))
        .map_err(|error| InputError::InvalidTimestamp(error.to_string()))
}

/// 部品のチャンネルに従って、配布物から最新の版と更新の有無を選ぶ。
pub fn choose(
    component: Component,
    installed: &str,
    releases: &[Release],
) -> Result<CheckResult, InputError> {
    let installed_version = parse_version(installed)?;
    let is_dev = is_dev(&installed_version);
    let is_beta = is_beta(&installed_version);
    let latest = releases
        .iter()
        .filter_map(|release| {
            if release.draft
                || (is_dev && release.tag_name != "nightly")
                || (!is_dev && release.tag_name == "nightly")
            {
                return None;
            }
            release
                .assets
                .iter()
                .filter_map(|asset| asset_version(component, &asset.name, is_dev))
                .filter(|version| candidate_matches(version, is_dev, is_beta))
                .max()
        })
        .max();
    let update_available = latest
        .as_ref()
        .is_some_and(|version| version > &installed_version);
    Ok(CheckResult {
        latest: latest.map(|version| version.to_string()),
        update_available,
    })
}

/// 保存済みの最新版本とインストール済み版本を比べ、更新の有無を決める。
pub fn update_available(installed: &str, latest: Option<&str>) -> Result<bool, InputError> {
    let installed = parse_version(installed)?;
    latest
        .map(parse_version)
        .transpose()
        .map(|latest| latest.is_some_and(|latest| latest > installed))
}

/// 最後の確認から 24 時間以上経過したかを返す。未記録と未来の時刻は due とする。
pub fn due(now: DateTime<Utc>, last_checked_at: Option<DateTime<Utc>>) -> bool {
    last_checked_at
        .is_none_or(|last| last > now || now.signed_duration_since(last) >= Duration::hours(24))
}

/// 最後に成功した確認から 7 日以上経過したかを返す。
pub fn stale(now: DateTime<Utc>, last_ok_at_or_since: Option<DateTime<Utc>>) -> bool {
    last_ok_at_or_since
        .is_none_or(|last| last > now || now.signed_duration_since(last) >= Duration::days(7))
}

/// 更新係の確認時刻が 48 時間以上古いかを返す。
pub fn updater_not_running(now: DateTime<Utc>, checked_at: Option<DateTime<Utc>>) -> bool {
    checked_at.is_none_or(|checked| {
        checked > now || now.signed_duration_since(checked) >= Duration::hours(48)
    })
}

fn parse_version(value: &str) -> Result<Version, InputError> {
    Version::parse(value.strip_prefix('v').unwrap_or(value))
        .map_err(|error| InputError::InvalidVersion(error.to_string()))
}

fn validate_optional_version(value: Option<&str>) -> Result<(), InputError> {
    value.map(parse_version).transpose().map(|_| ())
}

fn is_dev(version: &Version) -> bool {
    version.pre.as_str().starts_with("dev.")
}
fn is_beta(version: &Version) -> bool {
    version.pre.as_str().starts_with("beta.")
}
fn version_is_prerelease(version: &Version) -> bool {
    !version.pre.is_empty()
}

fn candidate_matches(version: &Version, dev: bool, beta: bool) -> bool {
    if dev {
        is_dev(version)
    } else if beta {
        is_beta(version) || !version_is_prerelease(version)
    } else {
        !version_is_prerelease(version)
    }
}

fn asset_version(component: Component, name: &str, dev: bool) -> Option<Version> {
    let (prefix, suffix) = match (component, dev) {
        (Component::Server, _) => ("ashiato-server-", "-windows-x86_64.zip"),
        (Component::CollectorWindows, _) => ("ashiato-collector-windows-", "-x86_64.zip"),
        (Component::Android, true) => ("ashiato-collector-dev-", ".apk"),
        (Component::Android, false) => ("ashiato-collector-", ".apk"),
    };
    name.strip_prefix(prefix)
        .and_then(|name| name.strip_suffix(suffix))
        .and_then(|value| parse_version(value).ok())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::STANDARD;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use sha2::{Digest, Sha256};

    fn release(tag_name: &str, assets: &[&str]) -> Release {
        Release {
            tag_name: tag_name.to_owned(),
            draft: false,
            assets: assets
                .iter()
                .map(|name| Asset {
                    name: (*name).to_owned(),
                    browser_download_url: None,
                    digest: None,
                })
                .collect(),
        }
    }

    fn st64_label_fixture() -> (Vec<u8>, Vec<u8>, String) {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let public_key = pair.public_key().as_ref().to_vec();
        let fingerprint = Sha256::digest(&public_key);
        let unsigned = format!(
            "ashiato-label 1\nnumber 0.2.5\ncommit {}\nsha256 {} ashiato-setup.exe\nsha256 {} ashiato-server.exe\nsha256 {} ashiato-updater.exe\nsha256 {} ashiato-collector-windows.exe\nkey {}\n",
            "a".repeat(40),
            "1".repeat(64),
            "2".repeat(64),
            "3".repeat(64),
            "4".repeat(64),
            hex_prefix(&fingerprint[..8]),
        );
        let signature = pair.sign(unsigned.as_bytes());
        let file = format!("{unsigned}signature {}\n", STANDARD.encode(signature));
        (file.into_bytes(), public_key, unsigned)
    }

    fn st64_signed_label(unsigned: &str, pkcs8: &[u8]) -> Vec<u8> {
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8).unwrap();
        let signature = pair.sign(unsigned.as_bytes());
        format!("{unsigned}signature {}\n", STANDARD.encode(signature)).into_bytes()
    }

    #[test]
    fn st64_label_accepts_valid_signature_file() {
        let (file, key, _) = st64_label_fixture();
        assert!(verify_label_signature(
            &file,
            &[key.as_slice()],
            "0.2.5",
            "ashiato-setup.exe",
            &"1".repeat(64),
        )
        .is_ok());
    }

    #[test]
    fn st64_label_vectors() {
        let vectors: serde_json::Value = serde_json::from_str(include_str!(
            "../../../docs/contracts/label-sig-vectors.json"
        ))
        .unwrap();
        let public_key_pem = vectors["public_key"].as_str().unwrap();
        let public_key = public_key_pem
            .lines()
            .filter(|line| !line.starts_with("-----"))
            .collect::<String>();
        let public_key = STANDARD.decode(public_key).unwrap();
        let public_key = public_key.split_last_chunk::<32>().unwrap().1.to_vec();
        for case in vectors["cases"].as_array().unwrap() {
            let result = verify_label_signature(
                case["signature_file"].as_str().unwrap().as_bytes(),
                &[public_key.as_slice()],
                case["number"].as_str().unwrap(),
                case["executable"].as_str().unwrap(),
                case["sha256"].as_str().unwrap(),
            );
            assert_eq!(
                result.is_ok(),
                case["expected"].as_bool().unwrap(),
                "{}",
                case["name"]
            );
        }
    }

    #[test]
    fn st64_label_rejects_missing_line() {
        let (file, key, _) = st64_label_fixture();
        let file = String::from_utf8(file)
            .unwrap()
            .split_inclusive('\n')
            .filter(|line| !line.starts_with("key "))
            .collect::<String>()
            .into_bytes();
        assert!(matches!(
            verify_label_signature(
                &file,
                &[&key],
                "0.2.5",
                "ashiato-setup.exe",
                &"1".repeat(64)
            ),
            Err(LabelVerificationError::Missing(_))
        ));
    }

    #[test]
    fn st64_label_rejects_line_after_signature() {
        let (file, key, _) = st64_label_fixture();
        for extra in [&b"number 0.2.5\n"[..], b"future-field x\n", b"\n"] {
            let mut file = file.clone();
            file.extend_from_slice(extra);
            assert!(matches!(
                verify_label_signature(
                    &file,
                    &[&key],
                    "0.2.5",
                    "ashiato-setup.exe",
                    &"1".repeat(64)
                ),
                Err(LabelVerificationError::UnknownLine)
            ));
        }
    }

    #[test]
    fn st64_label_rejects_missing_final_newline() {
        let (mut file, key, _) = st64_label_fixture();
        assert_eq!(file.pop(), Some(b'\n'));
        assert!(matches!(
            verify_label_signature(
                &file,
                &[&key],
                "0.2.5",
                "ashiato-setup.exe",
                &"1".repeat(64)
            ),
            Err(LabelVerificationError::UnknownLine)
        ));
    }

    #[test]
    fn st64_label_rejects_extra_line() {
        let (mut file, key, _) = st64_label_fixture();
        file.splice(0..0, b"extra nope\n".iter().copied());
        assert!(matches!(
            verify_label_signature(
                &file,
                &[&key],
                "0.2.5",
                "ashiato-setup.exe",
                &"1".repeat(64)
            ),
            Err(LabelVerificationError::UnknownLine)
        ));
    }

    #[test]
    fn st64_label_rejects_duplicate_line() {
        let (mut file, key, _) = st64_label_fixture();
        let header_end = file.iter().position(|byte| *byte == b'\n').unwrap() + 1;
        file.splice(header_end..header_end, b"number 0.2.5\n".iter().copied());
        assert!(matches!(
            verify_label_signature(
                &file,
                &[&key],
                "0.2.5",
                "ashiato-setup.exe",
                &"1".repeat(64)
            ),
            Err(LabelVerificationError::Duplicate(_))
        ));
    }

    #[test]
    fn st64_label_rejects_wrong_number() {
        let (file, key, _) = st64_label_fixture();
        assert!(matches!(
            verify_label_signature(
                &file,
                &[&key],
                "0.2.6",
                "ashiato-setup.exe",
                &"1".repeat(64)
            ),
            Err(LabelVerificationError::Mismatch("number"))
        ));
    }

    #[test]
    fn st64_label_rejects_wrong_sha256() {
        let (file, key, _) = st64_label_fixture();
        assert!(matches!(
            verify_label_signature(
                &file,
                &[&key],
                "0.2.5",
                "ashiato-setup.exe",
                &"9".repeat(64)
            ),
            Err(LabelVerificationError::Mismatch("sha256"))
        ));
    }

    #[test]
    fn st64_label_rejects_untrusted_key() {
        let (file, _, _) = st64_label_fixture();
        assert!(matches!(
            verify_label_signature(&file, &[], "0.2.5", "ashiato-setup.exe", &"1".repeat(64)),
            Err(LabelVerificationError::UntrustedKey)
        ));
    }

    #[test]
    fn st64_label_rejects_changed_signature() {
        let (file, key, _) = st64_label_fixture();
        let mut lines = String::from_utf8(file)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let signature = lines.pop().unwrap();
        let mut signature_bytes = STANDARD
            .decode(signature.strip_prefix("signature ").unwrap())
            .unwrap();
        signature_bytes[0] ^= 1;
        lines.push(format!("signature {}", STANDARD.encode(signature_bytes)));
        let file = format!("{}\n", lines.join("\n")).into_bytes();
        assert!(matches!(
            verify_label_signature(
                &file,
                &[&key],
                "0.2.5",
                "ashiato-setup.exe",
                &"1".repeat(64)
            ),
            Err(LabelVerificationError::InvalidSignature)
        ));
    }

    #[test]
    fn st64_label_rejects_changed_signed_sha256() {
        let (file, key, _) = st64_label_fixture();
        let file = String::from_utf8(file).unwrap().replace(
            &format!("sha256 {} ashiato-setup.exe", "1".repeat(64)),
            &format!("sha256 {} ashiato-setup.exe", "9".repeat(64)),
        );
        assert!(matches!(
            verify_label_signature(
                file.as_bytes(),
                &[&key],
                "0.2.5",
                "ashiato-setup.exe",
                &"9".repeat(64)
            ),
            Err(LabelVerificationError::InvalidSignature)
        ));
    }

    #[test]
    fn st64_label_rejects_header_after_first_line() {
        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let public_key = pair.public_key().as_ref().to_vec();
        let fingerprint = Sha256::digest(&public_key);
        let unsigned = format!(
            "number 0.2.5\nashiato-label 1\ncommit {}\nsha256 {} ashiato-setup.exe\nsha256 {} ashiato-server.exe\nsha256 {} ashiato-updater.exe\nsha256 {} ashiato-collector-windows.exe\nkey {}\n",
            "a".repeat(40),
            "1".repeat(64),
            "2".repeat(64),
            "3".repeat(64),
            "4".repeat(64),
            hex_prefix(&fingerprint[..8]),
        );
        let file = st64_signed_label(&unsigned, pkcs8.as_ref());
        assert!(matches!(
            verify_label_signature(
                &file,
                &[&public_key],
                "0.2.5",
                "ashiato-setup.exe",
                &"1".repeat(64)
            ),
            Err(LabelVerificationError::UnknownLine)
        ));
    }

    #[test]
    fn st64_label_rejects_empty_file() {
        assert!(matches!(
            verify_label_signature(b"", &[], "0.2.5", "ashiato-setup.exe", &"1".repeat(64)),
            Err(LabelVerificationError::Missing(_))
        ));
    }

    // Scenario: 正式版の部品は、より新しい正式版だけを更新ありにする
    #[test]
    fn st57_choose_official_uses_newer_official_only() {
        let releases = vec![
            release(
                "v0.5.0-beta.1",
                &["ashiato-server-0.5.0-beta.1-windows-x86_64.zip"],
            ),
            release("v0.4.1", &["ashiato-server-0.4.1-windows-x86_64.zip"]),
        ];
        let found = choose(Component::Server, "0.4.0", &releases).unwrap();
        assert_eq!(found.latest.as_deref(), Some("0.4.1"));
        assert!(found.update_available);
    }

    // Scenario: ベータ版の部品は、より新しいベータ版と正式版を更新ありにする
    #[test]
    fn st57_choose_beta_includes_beta_and_official() {
        let releases = vec![
            release(
                "v0.4.0-beta.3",
                &["ashiato-server-0.4.0-beta.3-windows-x86_64.zip"],
            ),
            release("v0.4.0", &["ashiato-server-0.4.0-windows-x86_64.zip"]),
        ];
        let found = choose(Component::Server, "0.4.0-beta.2", &releases).unwrap();
        assert_eq!(found.latest.as_deref(), Some("0.4.0"));
        assert!(found.update_available);
    }

    // Scenario: 正式版を入れた後は、ベータ版を知らせない
    #[test]
    fn st57_choose_official_does_not_include_beta() {
        let found = choose(
            Component::Server,
            "0.4.0",
            &[release(
                "v0.5.0-beta.1",
                &["ashiato-server-0.5.0-beta.1-windows-x86_64.zip"],
            )],
        )
        .unwrap();
        assert_eq!(found.latest, None);
        assert!(!found.update_available);
    }

    // Scenario: ベータ版の部品は、土台の版の上がったベータ版も更新ありにする
    #[test]
    fn st57_choose_beta_includes_new_base_beta() {
        let found = choose(
            Component::Server,
            "0.4.0-beta.2",
            &[release(
                "v0.5.0-beta.1",
                &["ashiato-server-0.5.0-beta.1-windows-x86_64.zip"],
            )],
        )
        .unwrap();
        assert_eq!(found.latest.as_deref(), Some("0.5.0-beta.1"));
    }

    // Scenario: 開発版の部品は、印 nightly の配布物の版だけを見る
    #[test]
    fn st57_choose_dev_uses_nightly_asset() {
        let found = choose(
            Component::Server,
            "0.4.0-dev.20261102",
            &[
                release(
                    "nightly",
                    &["ashiato-server-0.4.0-dev.20261110-windows-x86_64.zip"],
                ),
                release("v0.5.0", &["ashiato-server-0.5.0-windows-x86_64.zip"]),
            ],
        )
        .unwrap();
        assert_eq!(found.latest.as_deref(), Some("0.4.0-dev.20261110"));
    }

    // Scenario: 開発版は土台の版が上がった版を新しいとみなす
    #[test]
    fn st57_choose_dev_compares_base_version() {
        let found = choose(
            Component::Server,
            "0.4.0-dev.20261110",
            &[release(
                "nightly",
                &["ashiato-server-0.5.0-dev.20261101-windows-x86_64.zip"],
            )],
        )
        .unwrap();
        assert!(found.update_available);
    }

    // Scenario: 開発版の入れ替えの途中で 2 つの版が並べば、新しい方を取る
    #[test]
    fn st57_choose_dev_takes_newer_asset_during_replacement() {
        let found = choose(
            Component::Android,
            "0.4.0-dev.20261102",
            &[release(
                "nightly",
                &[
                    "ashiato-collector-dev-0.4.0-dev.20261102.apk",
                    "ashiato-collector-dev-0.4.0-dev.20261110.apk",
                ],
            )],
        )
        .unwrap();
        assert_eq!(found.latest.as_deref(), Some("0.4.0-dev.20261110"));
    }

    // Scenario: 下書きのリリースは数えない
    #[test]
    fn st57_choose_ignores_draft() {
        assert!(choose(
            Component::Server,
            "0.4.0",
            &[Release {
                tag_name: "v0.5.0".into(),
                draft: true,
                assets: vec![Asset {
                    name: "ashiato-server-0.5.0-windows-x86_64.zip".into(),
                    browser_download_url: None,
                    digest: None,
                }]
            }]
        )
        .unwrap()
        .latest
        .is_none());
    }
    // Scenario: 開発版の先行公開をベータ版に数えない
    #[test]
    fn st57_choose_dev_not_beta() {
        assert!(choose(
            Component::Server,
            "0.4.0-beta.2",
            &[release(
                "nightly",
                &["ashiato-server-0.5.0-dev.20261110-windows-x86_64.zip"]
            )]
        )
        .unwrap()
        .latest
        .is_none());
    }
    // Scenario: 自分の部品の配布物が無いリリースは数えない
    #[test]
    fn st57_choose_requires_component_asset() {
        assert!(choose(
            Component::CollectorWindows,
            "0.4.0",
            &[release("v0.5.0", &["other.zip"])]
        )
        .unwrap()
        .latest
        .is_none());
    }
    // Scenario: 自分の版が一覧より新しければ更新なし
    #[test]
    fn st57_choose_newer_installed_is_no_update() {
        assert!(
            !choose(
                Component::Server,
                "0.5.0",
                &[release(
                    "v0.4.0",
                    &["ashiato-server-0.4.0-windows-x86_64.zip"]
                )]
            )
            .unwrap()
            .update_available
        );
    }
    #[test]
    fn st57_choose_empty_is_checked_without_update() {
        let found = choose(Component::Server, "0.4.0", &[]).unwrap();
        assert_eq!(found.latest, None);
        assert!(!found.update_available);
    }
    // Scenario: 新しい版を入れた後は、古い結果でも更新ありにならない
    #[test]
    fn st57_choose_status_is_not_update_after_install() {
        let status = parse_status(
            r#"{"latest":"0.5.0","found_at":"2026-11-11T00:00:00Z","checked_at":"2026-11-11T00:00:00Z","last_ok_at":"2026-11-11T00:00:00Z","last_reason":null,"notified_version":null}"#
                .as_bytes(),
        )
        .unwrap();
        assert!(!update_available("0.5.0", status.latest.as_deref()).unwrap());
    }
    #[test]
    fn st57_choose_all_components_have_asset_rules() {
        for (component, name) in [
            (Component::Server, "ashiato-server-0.4.0-windows-x86_64.zip"),
            (
                Component::CollectorWindows,
                "ashiato-collector-windows-0.4.0-x86_64.zip",
            ),
            (Component::Android, "ashiato-collector-0.4.0.apk"),
        ] {
            assert_eq!(
                choose(component, "0.3.0", &[release("v0.4.0", &[name])])
                    .unwrap()
                    .latest
                    .as_deref(),
                Some("0.4.0")
            );
        }
    }

    // Scenario: 指紋の無い配布物は入れない
    #[test]
    fn st58_asset_rejects_missing_fingerprint() {
        let found = select_asset(
            Component::Android,
            &Release {
                tag_name: "v0.4.1".into(),
                draft: false,
                assets: vec![Asset {
                    name: "ashiato-collector-0.4.1.apk".into(),
                    browser_download_url: Some(
                        "https://github.com/rai-256/ashiato/releases/download/v0.4.1/ashiato-collector-0.4.1.apk".into(),
                    ),
                    digest: None,
                }],
            },
        );
        assert!(found.is_none());
    }

    #[test]
    fn st58_asset_selects_verified_component_asset() {
        let found = select_asset(
            Component::Android,
            &Release {
                tag_name: "v0.4.1".into(),
                draft: false,
                assets: vec![Asset {
                    name: "ashiato-collector-0.4.1.apk".into(),
                    browser_download_url: Some(
                        "https://github.com/rai-256/ashiato/releases/download/v0.4.1/ashiato-collector-0.4.1.apk".into(),
                    ),
                    digest: Some(
                        "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
                    ),
                }],
            },
        )
        .unwrap();
        assert_eq!(found.name, "ashiato-collector-0.4.1.apk");
        assert!(is_allowed_redirect_destination(
            "https://release-assets.githubusercontent.com/github-production-release-asset/1"
        ));
    }

    // Scenario: 今の更新の確認と入れ替えは、署名ファイルを配布物に選ばない
    #[test]
    fn st64_asset_selects_component_asset_from_release_with_signature() {
        // de49710d1 と同じく、部品ごとの名前規則だけで候補を選ぶ。
        let release = Release {
            tag_name: "v0.4.1".into(),
            draft: false,
            assets: [
                "ashiato-label-0.4.1-build.sig",
                "ashiato-server-0.4.1-windows-x86_64.zip",
                "ashiato-collector-windows-0.4.1-x86_64.zip",
                "ashiato-collector-0.4.1.apk",
            ]
            .into_iter()
            .map(|name| Asset {
                name: name.into(),
                browser_download_url: Some(
                    "https://github.com/rai-256/ashiato/releases/download/v0.4.1/asset".into(),
                ),
                digest: Some(
                    "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                        .into(),
                ),
            })
            .collect(),
        };
        for (component, expected) in [
            (Component::Server, "ashiato-server-0.4.1-windows-x86_64.zip"),
            (
                Component::CollectorWindows,
                "ashiato-collector-windows-0.4.1-x86_64.zip",
            ),
            (Component::Android, "ashiato-collector-0.4.1.apk"),
        ] {
            assert_eq!(select_asset(component, &release).unwrap().name, expected);
        }
        assert_eq!(
            select_label_signature_asset(&release, "0.4.1")
                .unwrap()
                .name,
            "ashiato-label-0.4.1-build.sig"
        );
    }

    #[test]
    fn st58_asset_rejects_untrusted_url_and_digest() {
        let asset = |url: &str, digest: &str| Asset {
            name: "ashiato-collector-0.4.1.apk".into(),
            browser_download_url: Some(url.into()),
            digest: Some(digest.into()),
        };
        for candidate in [
            asset(
                "https://example.com/a.apk",
                "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
            ),
            asset(
                "https://github.com/rai-256/ashiato/releases/download/v0.4.1/a.apk",
                "md5:0123456789abcdef0123456789abcdef",
            ),
        ] {
            let found = select_asset(
                Component::Android,
                &Release {
                    tag_name: "v0.4.1".into(),
                    draft: false,
                    assets: vec![candidate],
                },
            );
            assert!(found.is_none());
        }
        assert!(!is_allowed_redirect_destination("https://evil.example/"));
    }

    #[test]
    fn st58_asset_checks_all_contract_vectors() {
        #[derive(Deserialize)]
        struct VectorFile {
            cases: Vec<VectorCase>,
        }
        #[derive(Deserialize)]
        struct VectorCase {
            name: String,
            component: Option<Component>,
            tag_name: Option<String>,
            asset: Option<Asset>,
            selected: Option<bool>,
            redirect: Option<String>,
            allowed_redirect: Option<bool>,
        }

        let vectors: VectorFile = serde_json::from_str(include_str!(
            "../../../docs/contracts/update-apply-vectors.json"
        ))
        .unwrap();
        assert!(vectors.cases.len() >= 15);

        for vector in vectors.cases {
            if let (Some(component), Some(tag_name), Some(asset), Some(expected)) = (
                vector.component,
                vector.tag_name,
                vector.asset,
                vector.selected,
            ) {
                let release = Release {
                    tag_name,
                    draft: false,
                    assets: vec![asset],
                };
                assert_eq!(
                    select_asset(component, &release).is_some(),
                    expected,
                    "asset vector: {}",
                    vector.name
                );
            } else if let (Some(redirect), Some(expected)) =
                (vector.redirect, vector.allowed_redirect)
            {
                assert_eq!(
                    is_allowed_redirect_destination(&redirect),
                    expected,
                    "redirect vector: {}",
                    vector.name
                );
            } else {
                panic!("不完全な配布物ベクトル: {}", vector.name);
            }
        }
    }

    #[test]
    fn st57_choose_timing_boundaries() {
        let now = DateTime::parse_from_rfc3339("2026-11-12T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(!due(now, Some(now - Duration::hours(23))));
        assert!(due(now, Some(now - Duration::hours(25))));
        assert!(due(now, Some(now + Duration::days(3))));
        assert!(!stale(now, Some(now - Duration::days(6))));
        assert!(stale(now, Some(now - Duration::days(7))));
        assert!(!stale(
            now,
            Some(now - Duration::seconds(7 * 24 * 60 * 60 - 1))
        ));
        assert!(stale(now, Some(now - Duration::days(8))));
        assert!(stale(now, Some(now + Duration::days(365 * 3))));
        assert!(!updater_not_running(now, Some(now - Duration::hours(47))));
        assert!(updater_not_running(now, Some(now - Duration::hours(49))));
        assert!(due(now, None));
        assert!(stale(now, None));
        assert!(updater_not_running(now, None));
    }

    #[test]
    fn st57_choose_rejects_untrusted_input_and_keeps_status_shape() {
        assert_eq!(
            parse_releases(&vec![b' '; MAX_RELEASES_JSON_BYTES + 1]),
            Err(InputError::TooLarge)
        );
        assert!(parse_rfc3339("not-a-time").is_err());
        let status = Status::default();
        let json = serde_json::to_value(status).unwrap();
        assert!(json.get("latest").is_some());
        assert!(json.get("checked_at").is_some());
        assert!(parse_status(br#"{"latest":"not-semver","stale_notified":false}"#).is_err());
        assert!(
            parse_record_line(br#"{"at":"not-a-time","ok":true,"reason":null,"latest":null}"#)
                .is_err()
        );
    }

    #[test]
    fn st57_choose_all_contract_vectors() {
        #[derive(Deserialize)]
        struct VectorFile {
            cases: Vec<VectorCase>,
            timing: Vec<TimingVector>,
        }
        #[derive(Deserialize)]
        struct VectorCase {
            component: Component,
            installed: String,
            releases: Vec<Release>,
            latest: Option<String>,
            update_available: bool,
        }
        #[derive(Deserialize)]
        struct TimingVector {
            kind: String,
            elapsed_hours: Option<i64>,
            elapsed_days: Option<i64>,
            elapsed_seconds: Option<i64>,
            expected: bool,
        }

        let vectors: VectorFile = serde_json::from_str(include_str!(
            "../../../docs/contracts/update-check-vectors.json"
        ))
        .unwrap();
        for vector in vectors.cases {
            let found = choose(vector.component, &vector.installed, &vector.releases).unwrap();
            assert_eq!(found.latest, vector.latest);
            assert_eq!(found.update_available, vector.update_available);
        }
        let now = DateTime::parse_from_rfc3339("2026-11-12T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        for vector in vectors.timing {
            let result = match vector.kind.as_str() {
                "due" => due(
                    now,
                    vector
                        .elapsed_hours
                        .map(|hours| now - Duration::hours(hours)),
                ),
                "stale" | "stale_seconds" => stale(
                    now,
                    vector
                        .elapsed_seconds
                        .map(|seconds| now - Duration::seconds(seconds))
                        .or_else(|| vector.elapsed_days.map(|days| now - Duration::days(days))),
                ),
                "updater_not_running" => updater_not_running(
                    now,
                    vector
                        .elapsed_hours
                        .map(|hours| now - Duration::hours(hours)),
                ),
                other => panic!("未知の時期ベクトル: {other}"),
            };
            assert_eq!(result, vector.expected, "timing vector: {}", vector.kind);
        }
    }

    // 公開リリースに置く 4 つの名前（tools/release/label.sh の public_names と同じ）
    fn st62_build_assets(version: &str) -> Vec<String> {
        vec![
            format!("ashiato-server-{version}-build-linux-x86_64.tar.gz"),
            format!("ashiato-server-{version}-build-windows-x86_64.zip"),
            format!("ashiato-collector-windows-{version}-build-x86_64.zip"),
            format!("ashiato-collector-{version}-build.apk"),
        ]
    }

    fn st62_release(tag: &str, version: &str) -> Release {
        let assets = st62_build_assets(version);
        let refs: Vec<&str> = assets.iter().map(String::as_str).collect();
        release(tag, &refs)
    }

    fn st62_assert_no_update(releases: &[Release]) {
        for component in [
            Component::Server,
            Component::CollectorWindows,
            Component::Android,
        ] {
            let found = choose(component, "0.1.1", releases).unwrap();
            assert_eq!(found.latest, None, "{component:?}");
            assert!(!found.update_available, "{component:?}");
        }
    }

    // Scenario: 今の更新の確認は、ラベルを付けた公開リリースを更新に数えない
    #[test]
    fn st62_labeled_public_releases_are_not_updates() {
        st62_assert_no_update(&[
            st62_release("v0.2.5", "0.2.5"),
            st62_release("v0.2.6", "0.2.6"),
        ]);
    }

    // Scenario: 下書きの名前の配布物は、今の更新の確認の候補にならない
    #[test]
    fn st62_build_named_assets_are_not_candidates() {
        // 番号の下書きの 5 つ（tools/release/number.sh の expected_names と同じ。署名していない APK を含む）
        let mut assets = st62_build_assets("0.2.1");
        assets.push("ashiato-collector-0.2.1-build-unsigned.apk".to_owned());
        let refs: Vec<&str> = assets.iter().map(String::as_str).collect();
        st62_assert_no_update(&[release("v0.2.1", &refs)]);
    }

    // 陽性の対照（code.md R16）: 同じ組で `-build` を外した名前なら版が見つかる。
    // 名前の形がずれてどの名前も版に読めなくなったとき、上の 2 本が緑のまま残らないようにする
    #[test]
    fn st62_same_names_without_build_are_updates() {
        let mut assets = st62_build_assets("0.2.6");
        assets.push("ashiato-collector-0.2.6-build-unsigned.apk".to_owned());
        let plain: Vec<String> = assets.iter().map(|n| n.replace("-build", "")).collect();
        assert!(plain.iter().all(|n| !n.contains("-build")));
        let refs: Vec<&str> = plain.iter().map(String::as_str).collect();
        for component in [
            Component::Server,
            Component::CollectorWindows,
            Component::Android,
        ] {
            let found = choose(component, "0.1.1", &[release("v0.2.6", &refs)]).unwrap();
            assert_eq!(found.latest.as_deref(), Some("0.2.6"), "{component:?}");
            assert!(found.update_available, "{component:?}");
        }
    }
}
