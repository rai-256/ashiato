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
    // 定期起動の「何もしない」（D11）は収集も送信も始めないので、守りより先に見る。一度も収集していない PC の
    // 定期起動が、署名ファイルの無いことで毎回エラーと通知を出して終了コード 1 で終わらないように（review/code.md R38）
    if args.iter().any(|a| a == "--scheduled") && scheduled_is_idle(&args, channel) {
        return Ok(());
    }
    guard_official_startup(&args, channel)?;
    let cfg = c02::config::Config::from_launch(&args, channel)?;
    init_logging(&cfg.state_dir, false);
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
    if args.iter().skip(1).any(|a| a == c02::WATCH_ARGUMENT) {
        return run_watch(&cfg, channel);
    }
    if args.iter().any(|a| a == "--install-autostart") {
        return install_autostart(&cfg, channel);
    }
    let kind = start_kind(&args, &cfg);
    #[cfg(windows)]
    {
        use c02::launcher::{plan, LaunchFacts, LaunchPlan, ScheduledCheck, COLLECT_ARG};
        use std::io::IsTerminal as _;
        let is_collector = args.iter().any(|a| a == COLLECT_ARG);
        // 定期起動の「何もしない」条件（D11）は、上の `scheduled_is_idle` が設定を読む前に見た
        match plan(LaunchFacts {
            is_collector,
            kind,
            scheduled: ScheduledCheck::Due,
            needs_setup: cfg.needs_setup(),
            stdin_is_terminal: std::io::stdin().is_terminal(),
        }) {
            LaunchPlan::CollectHere => {}
            LaunchPlan::Nothing => return Ok(()),
            launch @ (LaunchPlan::Spawn | LaunchPlan::SpawnThenSetup) => {
                return launch_collector(
                    &cfg,
                    &args,
                    channel,
                    launch == LaunchPlan::SpawnThenSetup,
                );
            }
        }
    }
    run(cfg, channel, kind)
}

/// 定期起動の「何もしない」の判定（CH37 D11。`scheduled_is_idle`）の後、設定の読み込み・引数の振り分けより前に、
/// 正式版の実行ファイルを守る。定期起動で何もしない場合（一度も収集していない・本人が止めた・もう動いている）は、
/// 収集も送信も始めないので、守りより先に終わる（本人が止めた・もう動いているときは置き場のログへ 1 行書く。
/// review/code.md R38・R45、design D29（仮））。置き場の読み取りは書き込みを伴わないため、初回起動でも同じ判定になる（D6）。
fn guard_official_startup(
    args: &[String],
    channel: ashiato_build_stamp::Channel,
) -> anyhow::Result<()> {
    // 開発版の組み立ては確かめない（D6）。台本・置き場を読みに行かない（review/code.md R38）
    if channel != ashiato_build_stamp::Channel::Official {
        return Ok(());
    }
    // 台本・置き場を読めないときは、ここで落とさず先へ渡す。続く設定の読み（`Config::from_launch`）が同じ読みで
    // 落ち、収集を始める前に終わる（`scheduled_is_idle` と同じ扱い。review/code.md R38）
    let Ok(startup_script) = c02::autostart::read_startup_script(channel) else {
        return Ok(());
    };
    let Ok(state_dir) = c02::config::read_state_dir(
        args,
        |key| std::env::var(key).ok(),
        startup_script.as_deref(),
        channel,
    ) else {
        return Ok(());
    };
    let local_app_data = std::env::var_os("LOCALAPPDATA").filter(|value| !value.is_empty());
    // Windows の外（試験の Linux）には LOCALAPPDATA が無く、正式版の置き場も無いので確かめない。
    // Windows で読めないときは確かめる側に倒す（should_verify。review/code.md R6）
    #[cfg(not(windows))]
    if local_app_data.is_none() {
        return Ok(());
    }
    // 短い名前・ジャンクション・大文字小文字の違いを OS に解かせてから比べる（読むだけ。review/code.md R16）
    let canonical = |path: std::path::PathBuf| std::fs::canonicalize(&path).unwrap_or(path);
    let official = local_app_data
        .as_deref()
        .map(|root| canonical(std::path::Path::new(root).join("ashiato/collector")));
    let state_dir_seen = canonical(state_dir.clone());
    if !c02::label_guard::should_verify_official_dir(channel, &state_dir_seen, official.as_deref())
    {
        return Ok(());
    }
    if c02::label_keys::verify_current_executable().is_ok() {
        return Ok(());
    }

    init_logging(&state_dir, true);
    let version = env!("ASHIATO_VERSION");
    tracing::error!(
        kind = "unlabeled_build",
        version,
        reason = c02::label_guard::UNLABELED_MESSAGE,
        "PC の収集アプリを起動しない"
    );
    #[cfg(windows)]
    {
        let kind = c02::start_notice::StartKind::from_args(args);
        let _ = report_not_started(
            kind,
            &c02::start_notice::StartOutcome::Failed("unlabeled_build"),
            channel,
        );
    }
    std::process::exit(1);
}

/// 起動の種類。CH37 より前の版の更新の窓が引数なしで起こした新しい版は、更新の起動として扱う（review/code.md R22）。
fn start_kind(args: &[String], cfg: &c02::config::Config) -> c02::start_notice::StartKind {
    let previous_updater = std::env::current_exe().is_ok_and(|exe| {
        c02::launcher::started_by_previous_updater(args, &exe, &cfg.state_dir, &|key| {
            std::env::var(key).ok()
        })
    });
    if previous_updater {
        tracing::info!(
            "{}",
            c02::telemetry::line("previous_updater_start", None, None, None)
        );
    }
    c02::launcher::start_kind(args, previous_updater)
}

/// 窓を持たない収集のプロセスを起こし、結果を窓に 1 行出して終わる（D8）。起動できなければ終了コード 1 で終わる。
/// `then_setup` なら、結果を出した後も終わらずに窓で設定の文字列を受け取る（収集のプロセスは標準入力を持たない）。
#[cfg(windows)]
fn launch_collector(
    cfg: &c02::config::Config,
    args: &[String],
    channel: ashiato_build_stamp::Channel,
    then_setup: bool,
) -> anyhow::Result<()> {
    use c02::launcher::{self, LaunchId, LaunchResult, Waited};
    use std::os::windows::process::CommandExt as _;
    use std::process::Stdio;

    // 前の窓が待ちを諦めた後に書かれ、誰も読まなかった結果を片付ける（review/code.md R25）
    launcher::remove_stale_results(
        &cfg.state_dir,
        std::time::SystemTime::now(),
        launcher::RESULT_KEEP,
    );
    let id = LaunchId::generate();
    // 子の相手は `Command::new(std::env::current_exe()?)` の形で書く（tools/check-no-time-server.sh が許す形）
    let spawn_collector = || -> std::io::Result<std::process::Child> {
        std::process::Command::new(std::env::current_exe()?)
            .args(args.iter().skip(1))
            .arg(launcher::COLLECT_ARG)
            .arg(id.as_arg())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP（窓を閉じても止まらない）
            .creation_flags(0x0000_0008 | 0x0000_0200)
            .spawn()
    };
    let child = spawn_collector();
    let mut stdout = std::io::stdout();
    let Ok(mut child) = child else {
        // 窓に 1 行だけ出して終わる（`Err` を返すと `Error: …` がもう 1 行出る。review/code.md R35）
        use std::io::Write as _;
        let _ = writeln!(stdout, "{}", launcher::window_line(None));
        std::process::exit(1);
    };
    let waited = launcher::await_result(
        &cfg.state_dir,
        &id,
        &mut || matches!(child.try_wait(), Ok(None)),
        &c02::launch::SystemEnv,
        &mut stdout,
        launcher::RESULT_WAIT,
        launcher::CHECKING_AFTER,
    );
    let result = match waited {
        Waited::Result(result) => Some(result),
        Waited::ChildGone | Waited::TimedOut => None,
    };
    {
        use std::io::Write as _;
        let _ = writeln!(stdout, "{}", launcher::window_line(result.as_ref()));
    }
    launcher::remove_result(&cfg.state_dir, &id);
    let ok = match result {
        Some(LaunchResult::Started | LaunchResult::Refused { .. }) => true,
        Some(LaunchResult::Starting | LaunchResult::Failed { .. }) | None => false,
    };
    // 結果に依らず回す（失敗・不明でも、設定が無いままにしない）
    if then_setup {
        // `setup` 副命令と同じ流れ（保存と確かめ → 結果の文 → y/N → 承認か保留）を窓で回す（D14）。
        // 読めなければ貼り直させる
        loop {
            match c02::setup::run_setup_flow(
                cfg,
                &mut std::io::stdin().lock(),
                &mut std::io::stdout().lock(),
                &connect,
            ) {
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
        }
    }
    if !ok {
        // 結果の 1 行は上で出した。`Err` を返すと 2 行目が出るので終了コードだけで終える（R35）
        std::process::exit(1);
    }
    Ok(())
}

/// 定期起動が何もしない場合（D11）か。設定を読む・ログを作る前に、書き込みを伴わない読みで見る。
/// 台本・置き場を読めないときは何もしない側に倒さず、通常の起動へ進める（R37）。台本を読めないときは
/// 設定の読みが同じ理由で落ちてログを作る前に終わり、理由は stderr だけに出る（定期起動では見えない。R46）。
fn scheduled_is_idle(args: &[String], channel: ashiato_build_stamp::Channel) -> bool {
    use c02::schedule::{scheduled_idle, Idle};
    let Some((dir, idle)) = scheduled_idle(
        args,
        |key| std::env::var(key).ok(),
        c02::autostart::read_startup_script(channel),
        channel,
    ) else {
        return false;
    };
    let line = match idle {
        Idle::NeverCollected => return true,
        Idle::StoppedByUser => "stopped_by_user",
        Idle::AlreadyRunning => "already_running",
    };
    init_logging(&dir, false);
    tracing::info!("{}", c02::telemetry::line(line, Some(1), None, None));
    true
}

/// 収集を始めたら、定期起動のタスクを登録し直す（D10）。失敗しても収集は続ける。
#[cfg(windows)]
fn register_schedule(cfg: &c02::config::Config, channel: ashiato_build_stamp::Channel) {
    #[cfg(ashiato_test_build)]
    let test_name = std::env::var("ASHIATO_COLLECTOR_TEST_TASK_NAME").ok();
    #[cfg(not(ashiato_test_build))]
    let test_name: Option<String> = None;
    let Some(name) = c02::schedule::task_to_register(
        channel,
        cfg.config_from_env,
        cfg!(ashiato_test_build),
        test_name.as_deref(),
    ) else {
        return;
    };
    let result = std::env::current_exe()
        .map_err(anyhow::Error::from)
        .and_then(|exe| c02::schedule::register(&name, &exe));
    if let Err(error) = result {
        tracing::warn!(
            "{}",
            c02::telemetry::line(
                "schedule_register_failed",
                None,
                None,
                Some(c02::telemetry::error_kind(&error))
            )
        );
    }
}

/// 前の版が書いた自動起動の台本を `--autostart` を持つ形に直す（CH37 D3）。
/// 直せなくても収集は止めない（ログに 1 行だけ残す）。開発と試験の起動は利用者の台本を書き換えない（review/code.md R11）。
/// 収集を始めた後（最初の生存印を書けた後）にだけ呼ぶ。始まるか分からない版（更新の途中の新しい版）を台本に指させない（R22）。
#[cfg(windows)]
fn refresh_autostart_script(cfg: &c02::config::Config, channel: ashiato_build_stamp::Channel) {
    if !c02::autostart::refreshes_autostart_script(cfg.config_from_env, cfg!(ashiato_test_build)) {
        return;
    }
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
struct TeeLogWriter {
    file: std::fs::File,
    stderr: bool,
}

impl std::io::Write for TeeLogWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.file.write_all(bytes)?;
        if self.stderr {
            std::io::stderr().write_all(bytes)?;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()?;
        if self.stderr {
            std::io::stderr().flush()?;
        }
        Ok(())
    }
}

fn init_logging(state_dir: &std::path::Path, stderr: bool) {
    let filter =
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    let _ = std::fs::create_dir_all(state_dir);
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(state_dir.join("collector.log"));
    match file {
        Ok(f) => tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_ansi(false)
            .with_writer(std::sync::Mutex::new(TeeLogWriter { file: f, stderr }))
            .init(),
        Err(_) => tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_writer(std::io::stderr)
            .init(),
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

/// 見張りを 1 回走らせて終わる（design D8（仮））。窓も常駐も持たない。
#[cfg(windows)]
fn run_watch(
    cfg: &c02::config::Config,
    channel: ashiato_build_stamp::Channel,
) -> anyhow::Result<()> {
    let toaster = c02::toast::WindowsToaster::register(channel)?;
    let query = c02::sender::HttpOutageQuery::new(&cfg.base_url, &cfg.api_token, cfg.user_id);
    let server_alert_query =
        c02::sender::HttpServerAlertQuery::new(&cfg.base_url, &cfg.api_token, cfg.user_id);
    // 自動起動のスクリプトを本人が消していたら何もしない（review/code.md R8）。フォルダが分からなければあるとみなす
    let autostart_present = c02::autostart::script_present(channel);
    c02::watch::run_once(
        cfg,
        autostart_present,
        &query,
        &server_alert_query,
        &toaster,
        chrono::Utc::now(),
        // 端末の時刻帯（届かない通知の日時に使う）
        chrono::Local::now().offset().local_minus_utc() / 60,
        &mut |line| {
            // log-ok: 渡されるのは telemetry::line の行だけ（件数・種別しか受け取らない組み立て）
            tracing::info!("{line}")
        },
    );
    Ok(())
}

#[cfg(not(windows))]
fn run_watch(
    _cfg: &c02::config::Config,
    _channel: ashiato_build_stamp::Channel,
) -> anyhow::Result<()> {
    anyhow::bail!("見張りが動くのは Windows だけ")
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
/// 通知を出せなかったら `true`。
#[cfg(windows)]
fn report_not_started(
    kind: c02::start_notice::StartKind,
    outcome: &c02::start_notice::StartOutcome,
    channel: ashiato_build_stamp::Channel,
) -> bool {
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
    })
}

/// 断った・起動できなかったことを知らせ、起こした側がいれば結果のファイルに書く（D8）。
#[cfg(windows)]
fn refuse(
    kind: c02::start_notice::StartKind,
    outcome: &c02::start_notice::StartOutcome,
    channel: ashiato_build_stamp::Channel,
    state_dir: &std::path::Path,
    launch_id: Option<&c02::launcher::LaunchId>,
) {
    let notice_unavailable = report_not_started(kind, outcome, channel);
    if let Some(id) = launch_id {
        let result = c02::launcher::LaunchResult::from_outcome(outcome, notice_unavailable);
        if let Err(error) = c02::launcher::write_result(state_dir, id, &result) {
            tracing::warn!(error = %c02::telemetry::error_kind(&error), "起動の結果を書けない");
        }
    }
}

/// 収集を回す。**止まるのは終了の合図を受けたときだけ**（design D7 / D22）。
#[cfg(windows)]
fn run(
    cfg: c02::config::Config,
    channel: ashiato_build_stamp::Channel,
    kind: c02::start_notice::StartKind,
) -> anyhow::Result<()> {
    use c02::launch::{decide, Decision, LaunchInput, SystemEnv, Timing};
    use c02::start_notice::StartOutcome;

    let all_args = std::env::args().collect::<Vec<_>>();
    let launch_id = c02::launcher::launch_id_from_args(&all_args);
    // **二重に起動しない**（R32）。置き場の `collector.lock` の排他ロックで決める（CH37 D1）。
    // 取れたロックは終わりまで持つ。2 つが同じ未送信を書き直し合うと記録が消える
    let marker = c02::marker::Marker::new(&cfg.state_dir);
    let input = LaunchInput {
        kind: kind.launch_kind(),
        last_seen: marker.read().ok().flatten(),
        clean_stop: marker.has_clean_stop(),
    };
    // 止める頼みを受ける起点は、ロックを取りに行く前の時刻にする。立ち上げの途中（ロックを持ってから
    // 見回りに入るまで）に `stop` が書いた頼みを古いものとして捨てない（review/code.md R12）
    let started_at = chrono::Utc::now();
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
            refuse(kind, &outcome, channel, &cfg.state_dir, launch_id.as_ref());
            anyhow::bail!("収集アプリを起動できなかった");
        }
    };
    let log_kind = decision.log_kind();
    // 変種を全部書く（受け皿を置くと、増えた変種が黙って「もう動いています」になる。review/code.md R36）
    let started = match decision {
        Decision::Start(file) => {
            // 手で起こした・自動起動・更新の起動は、わざと止めた印を消して収集を始める。
            // 定期起動は印を消さず、ロックを取った後に印があれば始めない（D11。review/code.md R9）
            if !c02::stop::settle_stopped_by_user(&cfg.state_dir, input.kind) {
                drop(file);
                tracing::info!(
                    "{}",
                    c02::telemetry::line("stopped_by_user", Some(1), None, None)
                );
                if let Some(id) = launch_id.as_ref() {
                    let result = c02::launcher::LaunchResult::Refused {
                        reason: c02::launcher::Reason::StoppedByUser,
                        notice_unavailable: false,
                    };
                    if let Err(error) = c02::launcher::write_result(&cfg.state_dir, id, &result) {
                        tracing::warn!(error = %c02::telemetry::error_kind(&error), "起動の結果を書けない");
                    }
                }
                return Ok(());
            }
            // 前の回に受けた止める頼みを消す（review/code.md R53）
            c02::stop::clear_taken_request(&cfg.state_dir);
            // 起こした側へ「ロックを取った。立ち上げ中」を返す（待ちを立ち上げの分だけ延ばす。D15（仮））
            if let Some(id) = launch_id.as_ref() {
                if let Err(error) = c02::launcher::write_result(
                    &cfg.state_dir,
                    id,
                    &c02::launcher::LaunchResult::Starting,
                ) {
                    tracing::warn!(error = %c02::telemetry::error_kind(&error), "起動の結果を書けない");
                }
            }
            Ok(file)
        }
        Decision::AlreadyRunning => Err(StartOutcome::AlreadyRunning),
        Decision::MaybePreviousVersion => Err(StartOutcome::MaybePreviousVersion),
        Decision::Unresponsive => Err(StartOutcome::Unresponsive),
    };
    let lock = match started {
        Ok(file) => file,
        Err(outcome) => {
            if let Some(log_kind) = log_kind {
                tracing::info!("{}", c02::telemetry::line(log_kind, Some(1), None, None));
            }
            refuse(kind, &outcome, channel, &cfg.state_dir, launch_id.as_ref());
            return Ok(());
        }
    };
    let state_dir = cfg.state_dir.clone();
    match collect(cfg, channel, &lock, launch_id.as_ref(), started_at) {
        Ok(()) => Ok(()),
        Err(RunError::Start(failure, error)) => {
            tracing::error!(
                "{}",
                c02::telemetry::line("start_failed", None, None, Some(failure))
            );
            refuse(
                kind,
                &StartOutcome::Failed(failure),
                channel,
                &state_dir,
                launch_id.as_ref(),
            );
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
    launch_id: Option<&c02::launcher::LaunchId>,
    started_at: chrono::DateTime<chrono::Utc>,
) -> Result<(), RunError> {
    use chrono::Utc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let zone = c02::config::Zone::current().map_err(|e| RunError::Start("zone_unavailable", e))?;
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
    let server_alert_query = std::sync::Arc::new(c02::sender::HttpServerAlertQuery::new(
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
            // 通知の係は runtime の 1 か所でまとめて付ける（試験も同じ経路を通る。review/code.md R1）
            rt.attach_notices(
                std::sync::Arc::new(toaster),
                outage_query.clone(),
                server_alert_query.clone(),
                // log-ok: 渡されるのは telemetry::line の行だけ（件数・種別しか受け取らない組み立て）
                |line| tracing::warn!("{line}"),
            );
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
        // 窓のある起動（開発の手での `--collect`）の Ctrl+C 用。窓を持たない収集のプロセスには合図が来ない
        // （ログオフ・シャットダウンで `rt.stop()` が走らないことは受け入れた。design D8・review/code.md R32）
        let stop = std::sync::Arc::clone(&stop);
        let _ = ctrlc::set_handler(move || stop.store(true, Ordering::Relaxed));
    }

    rt.start(&source);
    if let Err(error) = c02::update_apply::write_alive(
        &cfg.state_dir,
        &c02::update_apply::own_version(),
        Some(lock),
    ) {
        rt.stop();
        // 起動の失敗として結果と知らせを出す（ほかの立ち上げの失敗と同じ。review/code.md R23）
        // 置き場に書けない（判定でロックを開けないときと同じ種別）
        return Err(RunError::Start("state_dir_unavailable", error));
    }
    tracing::info!("{}", c02::telemetry::line("started", None, None, None));
    refresh_autostart_script(&cfg, channel);
    register_schedule(&cfg, channel);
    // 起こした側へ「始めた」を返す（収集のプロセスは窓を持たない。D8）
    if let Some(id) = launch_id {
        if let Err(error) =
            c02::launcher::write_result(&cfg.state_dir, id, &c02::launcher::LaunchResult::Started)
        {
            tracing::warn!(error = %c02::telemetry::error_kind(&error), "起動の結果を書けない");
        }
    }
    while !stop.load(Ordering::Relaxed) {
        // The update window uses this as a heartbeat before requesting a
        // handoff.  A stale marker means the old process is gone.
        if let Err(error) = c02::update_apply::write_alive(
            &cfg.state_dir,
            &c02::update_apply::own_version(),
            Some(lock),
        ) {
            tracing::warn!(error = %c02::telemetry::error_kind(&error), "更新の生存印を書き換えられない");
        }
        match cfg.reload_from_disk() {
            Ok(true) => {
                transport.reload(&cfg.base_url, &cfg.api_token);
                date_clock.reload(&cfg.base_url);
                // 途切れとサーバの異常の問い合わせはまとめて読み直す（CH39 review/code.md R9・R10）
                c02::sender::reload_queries(
                    &outage_query,
                    &server_alert_query,
                    &cfg.base_url,
                    &cfg.api_token,
                );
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
fn run(
    _cfg: c02::config::Config,
    _channel: ashiato_build_stamp::Channel,
    _kind: c02::start_notice::StartKind,
) -> anyhow::Result<()> {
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
