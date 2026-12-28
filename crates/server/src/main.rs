// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! S-01 の起動口。中身は lib.rs にある（`bin/openapi.rs` から同じ型を読むため）。

use std::io::Write as _;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let command = args.next();
    if command.as_deref() == Some("service") {
        #[cfg(not(windows))]
        {
            return ashiato_server::service::windows_only();
        }
        #[cfg(windows)]
        {
            let flag = args.next();
            let path = args.next();
            if flag.as_deref() != Some("--settings") || path.is_none() || args.next().is_some() {
                anyhow::bail!("service は --settings <場所> が必要です");
            }
            let settings_path = std::path::Path::new(path.as_deref().unwrap_or_default());
            if ashiato_server::service::prepare_service(settings_path).is_err() {
                // SCM に繋いでから終了コード 0 で「止まった」を返す。繋ぐ前に終わると異常終了とみなされ、
                // 非 0 で返すと `failureflag 1` の回復が 10 秒ごとに起こし直す（設定は起こし直しても直らない。
                // 理由は prepare_service がサーバのログに書いた。review R21・R60）
                SETTINGS_REFUSED.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            return ashiato_winsvc::dispatch(run_windows_service, request_service_stop)
                .map_err(|error| anyhow::anyhow!(error.to_string()));
        }
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async move {
        match command.as_deref() {
            None => ashiato_server::run().await,
            Some("--version") => {
                std::io::stdout().write_all(format!("{}\n", env!("ASHIATO_VERSION")).as_bytes())?;
                Ok(())
            }
            Some("migrate") => ashiato_server::run_migrate().await,
            Some("update-history") => ashiato_server::run_update_history(args).await,
            Some("last-received") => ashiato_server::run_last_received(args).await,
            // 予定を待たずに 1 回取る口は試験の組み立てだけ（ST30 / design D8）
            #[cfg(ashiato_test_build)]
            Some("backup") => ashiato_server::backup::run::run_command(args).await,
            Some(other) => anyhow::bail!("{}", unknown_argument(other)),
        }
    })
}

/// 引数で選べる口（上の `match` と同じ並び）。試験の組み立てだけの口は、その組み立てでだけ挙げる。
fn commands() -> Vec<&'static str> {
    let mut names = vec![
        "service",
        "--version",
        "migrate",
        "update-history",
        "last-received",
    ];
    if cfg!(ashiato_test_build) {
        names.push("backup");
    }
    names
}

fn unknown_argument(other: &str) -> String {
    format!(
        "知らない引数: {other}（使えるのは {}）",
        commands().join(" / ")
    )
}

#[cfg(windows)]
static SETTINGS_REFUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// SCM へ返す終了コードは `ServiceEnd` が決める。起こし直しても直らない拒否は 0、DB を待ちきれない・
/// 実行環境を作れない・それ以外の失敗は 1（`failureflag 1` の回復が起こし直す。review R60）。
#[cfg(windows)]
fn run_windows_service() -> u32 {
    use ashiato_server::service::{self, ServiceEnd};
    if SETTINGS_REFUSED.load(std::sync::atomic::Ordering::SeqCst) {
        return ServiceEnd::Refused.exit_code();
    }
    let Ok(runtime) = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    else {
        service::log_startup_refusal("service_runtime");
        return ServiceEnd::RuntimeUnavailable.exit_code();
    };
    let end = ServiceEnd::classify(&runtime.block_on(service::run_service()));
    // 拒否と DB の時間切れは、返す前に理由を書いてある。2 行目を書かない（review R67）
    if end.needs_log() {
        service::log_startup_refusal("service_startup");
    }
    // 止まらない仕事（応答の無いドライブの読み書きなど）を、サービスの停止が待ち続けない（ST30 code.md R23）
    runtime.shutdown_timeout(std::time::Duration::from_secs(10));
    end.exit_code()
}

#[cfg(windows)]
fn request_service_stop() {
    ashiato_server::service::request_stop();
}

#[cfg(test)]
mod tests {
    use super::*;

    // ST30 code.md R14: 知らない引数の文が、使える口を全部挙げる
    #[test]
    fn st30_cli_unknown_argument_names_every_command() {
        let text = unknown_argument("bakup");
        for name in [
            "service",
            "--version",
            "migrate",
            "update-history",
            "last-received",
        ] {
            assert!(text.contains(name), "{text}");
        }
        assert_eq!(text.contains("backup"), cfg!(ashiato_test_build), "{text}");
    }
}
