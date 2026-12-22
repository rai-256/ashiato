// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services

use anyhow::{bail, Context as _};
use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;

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
