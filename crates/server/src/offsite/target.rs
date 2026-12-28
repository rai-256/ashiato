//! 保管先の名前解決と、保管庫 id の控え。

use std::fs;
use std::io;
use std::net::{IpAddr, ToSocketAddrs};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::nets;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryReceipt {
    pub url: String,
    pub id: String,
    #[serde(default)]
    pub retention: crate::offsite::retention::RetentionState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryAction {
    Create,
    Use,
    Missing,
    Mismatch,
}

/// 保管庫を作るか、既存の控えを使うかを決める（作成・送信は行わない）。
pub fn repository_action(
    receipt: Option<&RepositoryReceipt>,
    url: &str,
    observed_id: Option<&str>,
) -> RepositoryAction {
    let Some(receipt) = receipt.filter(|value| value.url == url) else {
        return RepositoryAction::Create;
    };
    match observed_id {
        None => RepositoryAction::Missing,
        Some(id) if id == receipt.id => RepositoryAction::Use,
        Some(_) => RepositoryAction::Mismatch,
    }
}

pub trait Resolver {
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<IpAddr>>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemResolver;

impl Resolver for SystemResolver {
    fn resolve(&self, host: &str, port: u16) -> io::Result<Vec<IpAddr>> {
        (host, port)
            .to_socket_addrs()
            .map(|addresses| addresses.map(|address| address.ip()).collect())
    }
}

pub fn all_addresses_are_private<R: Resolver>(
    resolver: &R,
    host: &str,
    port: u16,
) -> io::Result<bool> {
    all_addresses_are_private_in(resolver, host, port, &allowed_networks())
}

pub fn all_addresses_are_private_in<R: Resolver>(
    resolver: &R,
    host: &str,
    port: u16,
    allowed: &[(IpAddr, u8)],
) -> io::Result<bool> {
    let addresses = resolver.resolve(host, port)?;
    Ok(!addresses.is_empty()
        && addresses.into_iter().all(|address| {
            allowed
                .iter()
                .any(|(network, prefix)| contains_cidr(address, *network, *prefix))
        }))
}

pub fn receipt_matches(receipt: Option<&RepositoryReceipt>, url: &str) -> bool {
    receipt.is_some_and(|value| value.url == url)
}

pub fn addresses_are_private(host: &str, port: u16) -> io::Result<bool> {
    all_addresses_are_private(&SystemResolver, host, port)
}

/// `rest:` の URL を読んだもの。`authority` は URL の中の `host[:port]` の位置（`start..end`）。
struct RestUrl<'a> {
    scheme: &'a str,
    host: &'a str,
    port: u16,
    authority: std::ops::Range<usize>,
}

fn parse_rest_url(repository: &str) -> io::Result<RestUrl<'_>> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "保管先の URL が不正");
    let raw = repository
        .strip_prefix("rest:")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "rest の URL ではない"))?;
    let (scheme, authority_and_path) = raw.split_once("://").ok_or_else(invalid)?;
    let authority = authority_and_path.split('/').next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') || authority.contains(['?', '#']) {
        return Err(invalid());
    }
    let default_port = match scheme {
        "http" => 80,
        "https" => 443,
        _ => return Err(invalid()),
    };
    let bad_port = || io::Error::new(io::ErrorKind::InvalidInput, "保管先のポートが不正");
    let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
        let (host, tail) = bracketed.split_once(']').ok_or_else(invalid)?;
        let port = tail
            .strip_prefix(':')
            .map(str::parse)
            .transpose()
            .map_err(|_| bad_port())?
            .unwrap_or(default_port);
        (host, port)
    } else if let Some((host, value)) = authority.rsplit_once(':') {
        if host.contains(':') {
            return Err(invalid());
        }
        (host, value.parse().map_err(|_| bad_port())?)
    } else {
        (authority, default_port)
    };
    let start = "rest:".len() + scheme.len() + "://".len();
    Ok(RestUrl {
        scheme,
        host,
        port,
        authority: start..start + authority.len(),
    })
}

/// restic の `rest:` URL の接続先が許可した私設網にあるかを調べる。
/// URL の形が読めないものは、外へ送らない。
pub fn repository_is_private(repository: &str) -> io::Result<bool> {
    let url = parse_rest_url(repository)?;
    addresses_are_private(url.host, url.port)
}

/// 接続先を 1 回だけ引いて私設網かを確かめ、restic に渡す URL を返す。私設網の外なら `None`。
///
/// restic は名前を自分で引き直すので、確かめた後に名前の答えが替わると（DNS rebinding）、確かめていない
/// 番地へ送りとパスワードが出る（review R111）。`http` は、確かめた番地を URL に書いて渡す（rest-server は
/// Host を見ない）。`https` は名前のまま渡す: 証明書の名前の確かめが、名前の持ち主でない番地への接続を断り、
/// パスワードは TLS の握手が通った後にだけ送られる（番地を書くと証明書の名前と合わず送れない）。
pub fn pinned_repository_with<R: Resolver>(
    resolver: &R,
    repository: &str,
    allowed: &[(IpAddr, u8)],
) -> io::Result<Option<String>> {
    let url = parse_rest_url(repository)?;
    let addresses = resolver.resolve(url.host, url.port)?;
    let private = !addresses.is_empty()
        && addresses.iter().all(|address| {
            allowed
                .iter()
                .any(|(network, prefix)| contains_cidr(*address, *network, *prefix))
        });
    if !private {
        return Ok(None);
    }
    if url.scheme != "http" || url.host.parse::<IpAddr>().is_ok() {
        return Ok(Some(repository.to_owned()));
    }
    let pinned = match addresses[0] {
        IpAddr::V4(address) => format!("{address}:{}", url.port),
        IpAddr::V6(address) => format!("[{address}]:{}", url.port),
    };
    let mut text = repository.to_owned();
    text.replace_range(url.authority, &pinned);
    Ok(Some(text))
}

/// 送る前の私設網の確かめ。外なら `not_private_network`。名前解決できない（URL の形でない io の誤り）なら
/// `unreachable`（spec data-durability の失敗の種類。review R81）、URL の形が読めなければ `send_failed`。
/// 通れば restic に渡す URL（`pinned_repository_with`。http は確かめた番地に替えた形）を返す。
pub fn pin_private(repository: &str) -> anyhow::Result<String> {
    use super::restic::{ResticError, ResticFailure};
    match pinned_repository_with(&SystemResolver, repository, &allowed_networks()) {
        Ok(Some(pinned)) => Ok(pinned),
        Ok(None) => anyhow::bail!("not_private_network"),
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => {
            Err(anyhow::Error::new(ResticError(ResticFailure::SendFailed))
                .context("保管先の URL が読めない"))
        }
        Err(_) => Err(anyhow::Error::new(ResticError(ResticFailure::Unreachable))
            .context("保管先の名前を引けない")),
    }
}

/// 送る前の私設網の確かめ（`pin_private` の結果の URL を使わない呼び手）。
pub fn ensure_private(repository: &str) -> anyhow::Result<()> {
    pin_private(repository).map(|_| ())
}

pub fn read_receipt(state_dir: &Path) -> io::Result<Option<RepositoryReceipt>> {
    let path = state_dir.join("offsite/state.json");
    match fs::read_to_string(path) {
        Ok(value) => serde_json::from_str(&value)
            .map(Some)
            .map_err(io::Error::other),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn write_receipt(state_dir: &Path, receipt: &RepositoryReceipt) -> io::Result<()> {
    let directory = state_dir.join("offsite");
    fs::create_dir_all(&directory)?;
    let path = directory.join("state.json");
    let temporary = path.with_extension("tmp");
    fs::write(
        &temporary,
        serde_json::to_vec_pretty(receipt).map_err(io::Error::other)?,
    )?;
    fs::rename(temporary, path)
}

/// restic が返した id を、新しい保管庫の控えとして保存する。
pub fn record_repository(
    state_dir: &Path,
    url: &str,
    observed_id: Option<&str>,
) -> io::Result<RepositoryAction> {
    let Some(id) = observed_id.filter(|id| !id.is_empty()) else {
        return Ok(RepositoryAction::Create);
    };
    write_receipt(
        state_dir,
        &RepositoryReceipt {
            url: url.to_owned(),
            id: id.to_owned(),
            retention: Default::default(),
        },
    )?;
    Ok(RepositoryAction::Use)
}

pub fn remove_receipt(state_dir: &Path) -> io::Result<()> {
    match fs::remove_file(state_dir.join("offsite/state.json")) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn is_ip_allowed(address: IpAddr) -> bool {
    allowed_networks()
        .iter()
        .any(|(network, prefix)| contains_cidr(address, *network, *prefix))
}

fn allowed_networks() -> Vec<(IpAddr, u8)> {
    std::env::var("ASHIATO_OFFSITE_ALLOWED_NETS")
        .ok()
        .map(|value| {
            value
                .split(',')
                .filter_map(|entry| parse_cidr(entry.trim()))
                .collect()
        })
        .filter(|networks: &Vec<_>| !networks.is_empty())
        .unwrap_or_else(|| {
            vec![
                (IpAddr::V4(nets::DEFAULT_IPV4.0), nets::DEFAULT_IPV4.1),
                (IpAddr::V6(nets::DEFAULT_IPV6.0), nets::DEFAULT_IPV6.1),
            ]
        })
}

fn parse_cidr(value: &str) -> Option<(IpAddr, u8)> {
    let (address, prefix) = value.split_once('/')?;
    let address = address.parse().ok()?;
    let prefix = prefix.parse().ok()?;
    match address {
        IpAddr::V4(_) if prefix <= 32 => Some((address, prefix)),
        IpAddr::V6(_) if prefix <= 128 => Some((address, prefix)),
        _ => None,
    }
}

fn contains_cidr(address: IpAddr, network: IpAddr, prefix: u8) -> bool {
    match (address, network) {
        (IpAddr::V4(value), IpAddr::V4(network)) => {
            let mask = if prefix == 0 {
                0
            } else {
                u32::MAX << (32 - prefix)
            };
            (u32::from_be_bytes(value.octets()) & mask)
                == (u32::from_be_bytes(network.octets()) & mask)
        }
        (IpAddr::V6(value), IpAddr::V6(network)) => {
            let full = usize::from(prefix / 8);
            let remainder = prefix % 8;
            value.octets()[..full] == network.octets()[..full]
                && (remainder == 0
                    || (value.octets()[full] >> (8 - remainder))
                        == (network.octets()[full] >> (8 - remainder)))
        }
        _ => false,
    }
}

/// 起動時の `offsite-repo new` 引き継ぎを消費し、控えを外す。
pub fn consume_new_repository_request(
    state_dir: &Path,
    settings_dir: &Path,
) -> io::Result<Option<RepositoryReceipt>> {
    let request = settings_dir.join("offsite-repo-new.request");
    if !request.exists() {
        return Ok(None);
    }
    // 控えを外すと、前の版が残した送りと試しがどの保管庫の物かを引けなくなるので、先に結び付ける
    super::trial::adopt(state_dir);
    let receipt = read_receipt(state_dir)?;
    remove_receipt(state_dir)?;
    fs::remove_file(request)?;
    Ok(receipt)
}

#[cfg(test)]
mod st31_target_tests {
    #![allow(clippy::unwrap_used)]
    use super::ensure_private;

    /// 引くたびに次の答えを返す名前解決（名前の答えが替わる形。DNS rebinding）。
    struct Rebinding(std::cell::RefCell<Vec<Vec<std::net::IpAddr>>>);

    impl super::Resolver for Rebinding {
        fn resolve(&self, _host: &str, _port: u16) -> std::io::Result<Vec<std::net::IpAddr>> {
            Ok(self.0.borrow_mut().remove(0))
        }
    }

    /// 許す網（試験では文書用の範囲を私設網とみなす）。
    fn tailnet() -> Vec<(std::net::IpAddr, u8)> {
        vec![
            ("198.51.100.0".parse().unwrap(), 24),
            ("2001:db8:1::".parse().unwrap(), 48),
        ]
    }

    // 名前の答えが確かめた後に替わっても、restic には確かめた番地を渡す（review R111）
    #[test]
    fn st31_target_http_repository_is_pinned_to_the_checked_address() {
        let resolver = Rebinding(std::cell::RefCell::new(vec![
            vec!["198.51.100.2".parse().unwrap()],
            vec!["203.0.113.5".parse().unwrap()],
        ]));
        let pinned = super::pinned_repository_with(
            &resolver,
            "rest:http://keep-node:8000/ashiato/",
            &tailnet(),
        )
        .unwrap();
        assert_eq!(
            pinned.as_deref(),
            Some("rest:http://198.51.100.2:8000/ashiato/")
        );
        // 2 回目の答え（私設網の外）は使っていない
        assert_eq!(resolver.0.borrow().len(), 1);
        // 外の番地を答えた名前は渡さない
        let outside = Rebinding(std::cell::RefCell::new(vec![vec!["203.0.113.5"
            .parse()
            .unwrap()]]));
        assert_eq!(
            super::pinned_repository_with(&outside, "rest:http://keep-node/ashiato/", &tailnet())
                .unwrap(),
            None
        );
        // 番地を省いた形・IPv6 も、確かめた番地とポートに替える
        let v6 = Rebinding(std::cell::RefCell::new(vec![vec!["2001:db8:1::7"
            .parse()
            .unwrap()]]));
        assert_eq!(
            super::pinned_repository_with(&v6, "rest:http://keep-node/ashiato/", &tailnet())
                .unwrap()
                .as_deref(),
            Some("rest:http://[2001:db8:1::7]:80/ashiato/")
        );
        // 番地で書いた URL と https は、そのまま渡す（https は証明書の名前の確かめが守る）
        for url in [
            "rest:http://198.51.100.2:8000/ashiato/",
            "rest:https://keep-node.example.ts.net:8000/ashiato/",
        ] {
            let resolver = Rebinding(std::cell::RefCell::new(vec![vec!["198.51.100.2"
                .parse()
                .unwrap()]]));
            assert_eq!(
                super::pinned_repository_with(&resolver, url, &tailnet())
                    .unwrap()
                    .as_deref(),
                Some(url)
            );
        }
    }

    // spec data-durability の失敗の種類: 名前解決できない → unreachable（review R81）
    #[test]
    fn st31_target_unresolvable_name_is_unreachable() {
        let error =
            ensure_private("rest:http://st31-no-such-host.invalid:8000/ashiato/").unwrap_err();
        assert_eq!(
            super::super::status::failure_kind(&error),
            super::super::status::OffsiteFailureKind::Unreachable
        );
        // URL の形が読めないのは名前解決の失敗と分ける
        let error = ensure_private("rest:ftp://keep-node:8000/ashiato/").unwrap_err();
        assert_eq!(
            super::super::status::failure_kind(&error),
            super::super::status::OffsiteFailureKind::SendFailed
        );
    }
}
