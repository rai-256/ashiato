// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星向けの API の契約を標準出力に書き出す（ST42 / design D1）。
//! `satellite_api contract <大きい版>`。ページ（`page <大きい版>`・`index`）はまだ作らない。
#![allow(clippy::print_stdout)] // ここは標準出力が出口

use anyhow::Context as _;
use ashiato_server::satellite_api::{contract, ApiVersions};

const USAGE: &str = "使い方: satellite_api contract <大きい版>";

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ["contract", major] = args.as_slice() else {
        anyhow::bail!(USAGE);
    };
    let major = major.parse().context(USAGE)?;
    let document = contract(&ApiVersions::embedded(), major)?;
    println!("{}", document.to_pretty_json()?);
    Ok(())
}
