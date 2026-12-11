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
    let addresses = resolver.resolve(host, port)?;
    Ok(!addresses.is_empty() && addresses.into_iter().all(nets::contains_default))
}

pub fn receipt_matches(receipt: Option<&RepositoryReceipt>, url: &str) -> bool {
    receipt.is_some_and(|value| value.url == url)
}

pub fn addresses_are_private(host: &str, port: u16) -> io::Result<bool> {
    all_addresses_are_private(&SystemResolver, host, port)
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

pub fn remove_receipt(state_dir: &Path) -> io::Result<()> {
    match fs::remove_file(state_dir.join("offsite/state.json")) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn is_ip_allowed(address: IpAddr) -> bool {
    nets::contains_default(address)
}
