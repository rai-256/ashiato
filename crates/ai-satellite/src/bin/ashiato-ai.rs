// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services

use anyhow::{bail, Context as _};
use std::io::{BufRead as _, IsTerminal as _};
use std::path::PathBuf;

fn main() {
    if let Err(error) = run(std::env::args().skip(1).collect()) {
        // log-ok: command errors never include the credential value; the credential is only passed by reference.
        eprintln!("{error:#}");
        let is_serve = std::env::args().nth(1).as_deref() == Some("serve");
        std::process::exit(if is_serve { 2 } else { 1 });
    }
}

fn run(args: Vec<String>) -> anyhow::Result<()> {
    let (command, options) = parse_args(&args)?;
    let name = options.name.as_deref().unwrap_or("default");
    let config_dir = options.config_dir.as_deref();
    match command.as_str() {
        "credential set" => {
            let line = if std::io::stdin().is_terminal() {
                rpassword::read_password().context("資格情報を読めない")?
            } else {
                let mut line = String::new();
                std::io::stdin().lock().read_line(&mut line)?;
                line
            };
            let credential = line.trim();
            if credential.is_empty() {
                bail!("資格情報は空にできません");
            }
            ashiato_ai_satellite::credential_set(config_dir, name, credential)?;
        }
        "credential clear" => ashiato_ai_satellite::credential_clear(config_dir, name)?,
        "serve" => {
            let server = options.server.context("--server が必要")?;
            ashiato_ai_satellite::validate_server_url(&server).context("接続先を検査できない")?;
            let credential = ashiato_ai_satellite::credential_read(config_dir, name)?
                .context("資格情報が無い")?;
            if let Some(state_dir) = options.state_dir.as_deref() {
                ashiato_ai_satellite::serve_with_state_dir(&server, &credential, state_dir)?;
            } else {
                ashiato_ai_satellite::serve(&server, &credential)?;
            }
        }
        _ => bail!("未知のコマンド"),
    }
    Ok(())
}

#[derive(Default)]
struct Options {
    name: Option<String>,
    config_dir: Option<PathBuf>,
    state_dir: Option<PathBuf>,
    server: Option<String>,
}

fn parse_args(args: &[String]) -> anyhow::Result<(String, Options)> {
    let (command, mut index) = match args.first().map(String::as_str) {
        Some("credential") => {
            let subcommand = args.get(1).context("credential のサブコマンドが必要")?;
            if subcommand != "set" && subcommand != "clear" {
                bail!("未知の credential サブコマンド");
            }
            (format!("credential {subcommand}"), 2)
        }
        Some("serve") => ("serve".to_owned(), 1),
        _ => bail!("未知のコマンド"),
    };
    let mut options = Options::default();
    while index < args.len() {
        let flag = &args[index];
        let value = |index: &mut usize| -> anyhow::Result<String> {
            *index += 1;
            args.get(*index).cloned().context("引数の値が必要")
        };
        match flag.as_str() {
            "--credential-name" => options.name = Some(value(&mut index)?),
            "--config-dir" => options.config_dir = Some(PathBuf::from(value(&mut index)?)),
            "--state-dir" if command == "serve" => {
                options.state_dir = Some(PathBuf::from(value(&mut index)?))
            }
            "--server" if command == "serve" => options.server = Some(value(&mut index)?),
            _ => {
                let flag_name = flag.split_once('=').map_or(flag.as_str(), |(name, _)| name);
                if flag_name.starts_with('-') {
                    bail!("未知の引数: {flag_name}");
                }
                bail!("未知の引数");
            }
        }
        index += 1;
    }
    if command != "serve" && options.state_dir.is_some() {
        bail!("--state-dir は serve だけで使えます");
    }
    Ok((command, options))
}
