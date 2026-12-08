// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! C-02 Windows 収集の入口。**規則は lib 側**（`ashiato_collector_windows`）にある。
//!
//! ```text
//! ASHIATO_BASE_URL=http://127.0.0.1:18787 ASHIATO_API_TOKEN=… \
//! ASHIATO_USER_ID=… ASHIATO_DEVICE_ID=pc-01 ASHIATO_STATE_DIR=C:\Users\me\AppData\Roaming\ashiato \
//!   ashiato-collector-windows
//! ```
//!
//! `--install-autostart` でログオン時の自動起動を仕込む（design D7）。
use ashiato_collector_windows as c02;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let channel = ashiato_build_stamp::channel(env!("ASHIATO_VERSION"));
    let cfg = c02::config::Config::from_launch(&args, channel)?;
    init_logging(&cfg);
    if args.iter().any(|a| a == c02::SETUP_ARGUMENT) {
        return run_setup(&cfg, channel);
    }
    if args.iter().any(|a| a == "update") {
        return c02::update_apply::run_update(
            &cfg,
            channel,
            &mut std::io::stdin().lock(),
            &mut std::io::stdout().lock(),
        );
    }
    if args.iter().any(|a| a == "stop") {
        let outcome = c02::stop::run_stop(
            &cfg.state_dir,
            c02::stop::STOP_WAIT,
            &c02::launch::SystemEnv,
        )?;
        {
            use std::io::Write as _;
            let _ = writeln!(std::io::stdout(), "{}", outcome.message());
        }
        std::process::exit(outcome.exit_code());
    }
    if let Some(command) = args.iter().position(|a| a == "update-check") {
        let value = args.get(command + 1).map(String::as_str);
        let enabled = match value {
            Some("on") => true,
            Some("off") => false,
            _ => anyhow::bail!("update-check は off または on を指定してください"),
        };
        c02::update_check::UpdateChecker::new(&cfg.state_dir).set_enabled(enabled)?;
        return Ok(());
    }
    if args.iter().any(|a| a == "--install-autostart") {
        return install_autostart(&cfg, channel);
    }
    refresh_autostart_script(channel);
    run(cfg, channel)
}

/// 前の版が書いた自動起動の台本を `--autostart` を持つ形に直す（CH37 D3）。
/// 直せなくても収集は止めない（ログに 1 行だけ残す）。
fn refresh_autostart_script(channel: ashiato_build_stamp::Channel) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    if let Err(error) = c02::autostart::refresh_existing_for_autostart_arg(&exe, channel) {
        tracing::warn!(
            "{}",
            c02::telemetry::line(
                "autostart_refresh_failed",
                None,
                None,
                Some(c02::telemetry::error_kind(&error))
            )
        );
    }
}

#[cfg(any(windows, test))]
fn load_engine(exclusions_path: &std::path::Path) -> anyhow::Result<c02::engine::Engine> {
    let exclusions = c02::exclusion::Exclusions::load(exclusions_path).inspect_err(|_| {
        tracing::error!(
            "{}",
            c02::telemetry::line("exclusions_invalid", None, None, None)
        )
    })?;
    tracing::info!(
        "{}",
        c02::telemetry::line(
            "exclusions_loaded",
            Some(exclusions.rules.len()),
            None,
            None
        )
    );
    Ok(c02::engine::Engine::new(exclusions))
}

fn run_setup(
    cfg: &c02::config::Config,
    channel: ashiato_build_stamp::Channel,
) -> anyhow::Result<()> {
    let outcome = c02::setup::run_setup_flow(
        cfg,
        &mut std::io::stdin().lock(),
        &mut std::io::stdout().lock(),
        &connect,
    )?;
    match outcome {
        c02::setup::SetupOutcome::Saved => {}
        c02::setup::SetupOutcome::Unreadable => anyhow::bail!(c02::setup::UNREADABLE_TEXT),
        c02::setup::SetupOutcome::Closed => anyhow::bail!(c02::setup::CLOSED_TEXT),
    }
    rewrite_autostart(channel)
}

/// 確かめの口（貼った送り先と資格情報で `GET /contract` だけを引く）。
fn connect(url: &str, token: &str) -> Box<dyn c02::sender::Transport> {
    Box::new(c02::sender::HttpTransport::new(url, token))
}

/// 前の形の自動起動の台本を、秘密を持たない形へ書き換える。
fn rewrite_autostart(channel: ashiato_build_stamp::Channel) -> anyhow::Result<()> {
    if let Ok(exe) = std::env::current_exe() {
        c02::autostart::rewrite_existing_for_setup(&exe, channel)?;
    }
    Ok(())
}

/// ログは tracing に一本化する（製造準備 A-2）。**置き場のファイルにも書く** ——
/// 自動起動は最小化した窓で動くので、窓だけに出すと落ちた理由がどこにも残らない（R16）。
fn init_logging(cfg: &c02::config::Config) {
    let filter =
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    let _ = std::fs::create_dir_all(&cfg.state_dir);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(cfg.state_dir.join("collector.log"));
    match file {
        Ok(f) => tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .with_writer(std::sync::Mutex::new(f))
            .init(),
        Err(_) => tracing_subscriber::fmt().with_env_filter(filter).init(),
    }
}

#[cfg(windows)]
fn install_autostart(
    cfg: &c02::config::Config,
    channel: ashiato_build_stamp::Channel,
) -> anyhow::Result<()> {
    c02::autostart::install(cfg, channel)?;
    tracing::info!(
        "{}",
        c02::telemetry::line("autostart_installed", None, None, None)
    );
    Ok(())
}

#[cfg(not(windows))]
fn install_autostart(
    _cfg: &c02::config::Config,
    _channel: ashiato_build_stamp::Channel,
) -> anyhow::Result<()> {
    anyhow::bail!("自動起動を仕込めるのは Windows だけ")
}

/// 収集を始められずに終わる理由。`Start` は種別を通知に出す（私的な内容を含まない名前）。
#[cfg(windows)]
enum RunError {
    Start(&'static str, anyhow::Error),
    Other(anyhow::Error),
}

#[cfg(windows)]
impl From<anyhow::Error> for RunError {
    fn from(error: anyhow::Error) -> Self {
        Self::Other(error)
    }
}

/// 手での起動の知らせの口。試験の組み立てだけ、通知の代わりにファイルへ書ける。
#[cfg(windows)]
fn start_toaster(
    channel: ashiato_build_stamp::Channel,
) -> Option<Box<dyn c02::start_notice::StartToaster>> {
    #[cfg(ashiato_test_build)]
    if let Some(toaster) = c02::start_notice::TestLogToaster::from_env() {
        return Some(Box::new(toaster));
    }
    c02::toast::WindowsToaster::register(channel)
        .ok()
        .map(|t| Box::new(t) as Box<dyn c02::start_notice::StartToaster>)
}

/// 断ったとき・起動できなかったときに知らせる。通知は手での起動だけ。ほかはログに 1 行だけ。
#[cfg(windows)]
fn report_not_started(
    kind: c02::start_notice::StartKind,
    outcome: &c02::start_notice::StartOutcome,
    channel: ashiato_build_stamp::Channel,
) {
    use std::io::IsTerminal as _;
    let toaster = if kind.notifies() {
        start_toaster(channel)
    } else {
        None
    };
    let mut stdout = std::io::stdout();
    let window: Option<&mut dyn std::io::Write> = if stdout.is_terminal() {
        Some(&mut stdout)
    } else {
        None
    };
    c02::start_notice::report(kind, outcome, toaster.as_deref(), window, &mut |line| {
        // log-ok: 渡されるのは telemetry::line の行だけ（種別しか持たない）
        tracing::warn!("{line}")
    });
}

/// 収集を回す。**止まるのは終了の合図を受けたときだけ**（design D7 / D22）。
#[cfg(windows)]
fn run(cfg: c02::config::Config, channel: ashiato_build_stamp::Channel) -> anyhow::Result<()> {
    use c02::launch::{decide, Decision, LaunchInput, SystemEnv, Timing};
    use c02::start_notice::{StartKind, StartOutcome};

    let kind = StartKind::from_args(&std::env::args().collect::<Vec<_>>());
    // **二重に起動しない**（R32）。置き場の `collector.lock` の排他ロックで決める（CH37 D1）。
    // 取れたロックは終わりまで持つ。2 つが同じ未送信を書き直し合うと記録が消える
    let marker = c02::marker::Marker::new(&cfg.state_dir);
    let input = LaunchInput {
        kind: kind.launch_kind(),
        last_seen: marker.read().ok().flatten(),
        clean_stop: marker.has_clean_stop(),
    };
    let decision = match decide(&cfg.state_dir, &input, Timing::from_env(), &SystemEnv) {
        Ok(decision) => decision,
        Err(error) => {
            let outcome = StartOutcome::Failed("state_dir_unavailable");
            tracing::error!(
                "{}",
                c02::telemetry::line(
                    "start_failed",
                    None,
                    None,
                    Some(c02::telemetry::error_kind(&error.into()))
                )
            );
            report_not_started(kind, &outcome, channel);
            anyhow::bail!("収集アプリを起動できなかった");
        }
    };
    let lock = match decision {
        Decision::Start(file) => {
            // 手で起こした・自動起動・更新の起動は、わざと止めた印を消して収集を始める（D11）
            c02::stop::clear_stopped_by_user(&cfg.state_dir);
            file
        }
        refused => {
            if let Some(log_kind) = refused.log_kind() {
                tracing::info!("{}", c02::telemetry::line(log_kind, Some(1), None, None));
            }
            let outcome = match refused {
                Decision::MaybePreviousVersion => StartOutcome::MaybePreviousVersion,
                Decision::Unresponsive => StartOutcome::Unresponsive,
                _ => StartOutcome::AlreadyRunning,
            };
            report_not_started(kind, &outcome, channel);
            return Ok(());
        }
    };
    match collect(cfg, channel, &lock) {
        Ok(()) => Ok(()),
        Err(RunError::Start(failure, error)) => {
            tracing::error!(
                "{}",
                c02::telemetry::line("start_failed", None, None, Some(failure))
            );
            report_not_started(kind, &StartOutcome::Failed(failure), channel);
            Err(error)
        }
        Err(RunError::Other(error)) => Err(error),
    }
}

#[cfg(windows)]
fn collect(
    mut cfg: c02::config::Config,
    channel: ashiato_build_stamp::Channel,
    lock: &std::fs::File,
) -> Result<(), RunError> {
    use chrono::Utc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let zone = c02::config::Zone::current().map_err(|e| RunError::Start("zone_unavailable", e))?;
    if cfg.needs_setup() && std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        // `setup` 副命令と同じ流れ（保存と確かめ → 結果の文 → y/N → 承認か保留）を窓で回す（D14。review/code.md R2）。
        // 読めなければ貼り直させる。収集は待たずに続ける
        let setup_cfg = cfg.clone();
        let _ = std::thread::Builder::new()
            .name("collector-setup-input".into())
            .spawn(move || loop {
                match c02::setup::run_setup_flow(
                    &setup_cfg,
                    &mut std::io::stdin().lock(),
                    &mut std::io::stdout().lock(),
                    &connect,
                ) {
                    // 読めなければ貼り直させる
                    Ok(c02::setup::SetupOutcome::Unreadable) => {}
                    Ok(c02::setup::SetupOutcome::Saved) => {
                        if let Err(error) = rewrite_autostart(channel) {
                            tracing::warn!(target: "setup", error = %c02::telemetry::error_kind(&error), "自動起動の台本を書き換えられない");
                        }
                        break;
                    }
                    Ok(c02::setup::SetupOutcome::Closed) => break,
                    Err(error) => {
                        tracing::warn!(target: "setup", error = %c02::telemetry::error_kind(&error), "設定の文字列を保存できない");
                        break;
                    }
                }
            });
    }
    // 除外の登録が壊れていたら**止まる**（空に倒すと除外が黙って外れる）。理由はログに残る
    let engine =
        load_engine(&cfg.exclusions_path).map_err(|e| RunError::Start("exclusions_invalid", e))?;
    let transport = c02::sender::HttpTransport::new(&cfg.base_url, &cfg.api_token);
    let uptime = std::sync::Arc::new(c02::clock::SystemUptime);
    // 時計合わせと途切れの問い合わせも、設定を読み直したら新しい送り先へ向ける（D11。review/code.md R9）
    let date_clock = std::sync::Arc::new(c02::clock::HttpDateClock::new(
        &cfg.base_url,
        uptime.clone(),
    ));
    let outage_query = std::sync::Arc::new(c02::sender::HttpOutageQuery::new(
        &cfg.base_url,
        &cfg.api_token,
        cfg.user_id,
    ));
    let reference = date_clock.clone();
    let time_sync = std::sync::Arc::new(c02::time_sync::ProcessTimeSync::new());
    let rt = c02::runtime::Runtime::new(
        &cfg,
        zone,
        engine,
        &transport,
        c02::runtime::ClockInputs {
            reference,
            time_sync,
            uptime,
        },
        Utc::now(),
        channel,
    )
    .map_err(|e| RunError::Start(c02::telemetry::error_kind(&e), e))?;
    let rt = match c02::history::collect::FsHistoryReader::from_env() {
        Some(reader) => rt.with_history(std::sync::Arc::new(reader)),
        None => rt,
    };
    let mut rt = rt;
    // 途切れの通知（ST14）。差出人を登録できなければ警告だけで通知を諦め、収集は止めない
    match c02::toast::WindowsToaster::register(channel) {
        Ok(toaster) => {
            let toaster = std::sync::Arc::new(toaster);
            // 未設定の知らせは収集の見回りが 24 時間ごとに出し、設定したら消す（R7）
            rt.set_destination_toaster(toaster.clone());
            // 「サーバを更新してください」の通知（ST50）。札は途切れの通知と別
            rt.set_contract_notice(c02::contract_notice::ContractNotice::new(toaster.clone()));
            // 送らずに残している大きな記録の通知（CH34）。札は別
            rt.set_too_large_notice(c02::too_large_notice::TooLargeNotice::new(
                toaster.clone(),
                &cfg.state_dir,
            ));
            // 系統の違いの通知。契約の版の通知とは別の札・状態を持つ
            rt.set_channel_notice(c02::channel_notice::ChannelNotice::new(
                toaster.clone(),
                &cfg.state_dir,
            ));
            rt.set_update_checker(
                c02::update_check::UpdateChecker::new(&cfg.state_dir).with_toaster(toaster.clone()),
            );
            rt.set_outage_poller(c02::outage_notice::OutagePoller::new(
                outage_query.clone(),
                toaster,
                c02::outage_notice::NoticeStore::new(&cfg.state_dir),
                // log-ok: 渡されるのは telemetry::line の行だけ（件数・種別しか受け取らない組み立て）
                |line| tracing::warn!("{line}"),
            ));
        }
        Err(e) => tracing::warn!(
            "{}",
            c02::telemetry::line(
                "outage_notice_unavailable",
                None,
                None,
                Some(c02::telemetry::error_kind(&e))
            )
        ),
    }
    let mut source = c02::platform::WindowsSource::open();
    if !source.focus_events() {
        tracing::info!(
            "{}",
            c02::telemetry::line("focus_events_unavailable", None, None, None)
        );
    }

    let stop = std::sync::Arc::new(AtomicBool::new(false));
    let mut handed_off = false;
    {
        let stop = std::sync::Arc::clone(&stop);
        let _ = ctrlc::set_handler(move || stop.store(true, Ordering::Relaxed));
    }

    let started_at = Utc::now();
    rt.start(&source);
    if let Err(error) =
        c02::update_apply::write_alive(&cfg.state_dir, env!("ASHIATO_VERSION"), Some(lock))
    {
        rt.stop();
        return Err(error.into());
    }
    tracing::info!("{}", c02::telemetry::line("started", None, None, None));
    while !stop.load(Ordering::Relaxed) {
        // The update window uses this as a heartbeat before requesting a
        // handoff.  A stale marker means the old process is gone.
        if let Err(error) =
            c02::update_apply::write_alive(&cfg.state_dir, env!("ASHIATO_VERSION"), Some(lock))
        {
            tracing::warn!(error = %c02::telemetry::error_kind(&error), "更新の生存印を書き換えられない");
        }
        match cfg.reload_from_disk() {
            Ok(true) => {
                transport.reload(&cfg.base_url, &cfg.api_token);
                date_clock.reload(&cfg.base_url);
                outage_query.reload(&cfg.base_url, &cfg.api_token);
            }
            Ok(false) => {}
            Err(error) => {
                tracing::warn!(error = %c02::telemetry::error_kind(&error), "設定の再読み込みに失敗")
            }
        }
        if let Err(error) = rt.reload_config(&cfg) {
            tracing::warn!(error = %c02::telemetry::error_kind(&error), "設定状態の再読み込みに失敗");
        }
        rt.tick(&mut source);
        let handoff = match c02::update_apply::take_handoff(&cfg.state_dir) {
            Ok(value) => value,
            Err(error) => {
                rt.stop();
                return Err(error.into());
            }
        };
        if handoff {
            rt.stop();
            c02::update_apply::acknowledge_handoff(&cfg.state_dir)?;
            handed_off = true;
            break;
        }
        // わざと止める頼み（`stop`）。`rt.stop()` の後に止まった印を返す（CH37 D7）
        let stopped = std::cell::Cell::new(false);
        let stop_requested = match c02::stop::serve_stop_request(&cfg.state_dir, started_at, || {
            rt.stop();
            stopped.set(true);
        }) {
            Ok(value) => value,
            Err(error) => {
                // 止める前に落ちたときだけ、ここで止める（二重に flush しない）
                if !stopped.get() {
                    rt.stop();
                }
                return Err(error.into());
            }
        };
        if stop_requested {
            handed_off = true;
            break;
        }
        wait_for_change(&source, &stop);
    }
    // **手元の数えを吐き出し、自分で止まった印を残してから終わる**（R13 / D23）
    if !handed_off {
        // handoff で既に停止処理を済ませた場合は二重に flush しない。
        rt.stop();
    }
    tracing::info!("{}", c02::telemetry::line("stopped", None, None, None));
    Ok(())
}

/// 次の見回りまで待つ。**OS からの通知・終了の合図が来たら待たない**（design D5）。
#[cfg(windows)]
fn wait_for_change(source: &c02::platform::WindowsSource, stop: &std::sync::atomic::AtomicBool) {
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    let slice = Duration::from_millis(50);
    let slices = (c02::runtime::POLL_INTERVAL_SEC * 1000 / 50).max(1);
    for _ in 0..slices {
        if source.take_changed() || stop.load(Ordering::Relaxed) {
            return;
        }
        std::thread::sleep(slice);
    }
}

/// Windows 以外では動かない。**黙って何もしないのではなく落とす** ——
/// 動いているつもりで 1 件も入らない状態が、いちばん見つかりにくい。
#[cfg(not(windows))]
fn run(_cfg: c02::config::Config, _channel: ashiato_build_stamp::Channel) -> anyhow::Result<()> {
    anyhow::bail!("C-02 は Windows の上でだけ動く（前景・入力・UI Automation を読む）")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use c02::engine::{Foreground, IdleRead, Observation, UrlRead};
    use chrono::Utc;

    #[test]
    fn st54_main_loads_foreground_exclusions_into_engine() {
        // Scenario: 開発版は、渡された置き場の除外の登録を読む
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("exclusions.json");
        std::fs::write(
            &path,
            r#"{"rules":[{"match":"title-contains","value":"パスワード管理"}]}"#,
        )
        .unwrap();
        let mut engine = load_engine(&path).unwrap();
        let records = engine.observe(Observation {
            at: Utc::now(),
            foreground: Some(Foreground {
                app_name: "browser".into(),
                exe_path: r"C:\browser.exe".into(),
                process_name: "browser.exe".into(),
                title: "パスワード管理".into(),
                url: UrlRead::Read("https://example.test".into()),
            }),
            idle: IdleRead::Elapsed(chrono::Duration::zero()),
            locked: false,
        });
        assert!(records.is_empty());
    }
}
