#![allow(clippy::print_stdout)] // インストーラは端末に案内と問いを表示する唯一の crate。

use ashiato_setup::commands::{self, SetupCommand};
use ashiato_setup::update_plan::{self, VersionAction};
use ashiato_setup::{
    backup_dir, backup_setup, console, db, install_guard, label_keys, layout, offsite, secrets,
    state, status_role,
};
use sha2::{Digest as _, Sha256};
use std::fs;
use std::io::{BufRead as _, IsTerminal as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

// 配る zip を作る前に、サーバと同じ組み立ての印を成果物から照合する。
// `main` の `black_box` で参照し、Windows/MSVC のリンク最適化後にも exe に残す。
const BUILD_STAMP: &str = env!("ASHIATO_BUILD_STAMP");

/// 試験の組み立てだけが読む差し込み（`ASHIATO_SETUP_TEST_<名前>`。D24）。配る組み立てでは
/// 名前の文字列ごと組み込まれない（`check-artifacts.sh` が配る実行ファイルの文字列を見る）。
macro_rules! test_hook {
    ($name:literal) => {{
        #[cfg(ashiato_test_build)]
        {
            std::env::var(concat!("ASHIATO_SETUP_TEST_", $name)).ok()
        }
        #[cfg(not(ashiato_test_build))]
        {
            None::<String>
        }
    }};
}

fn terminal_line(line: &str, error: bool) {
    let mut output: Box<dyn std::io::Write> = if error {
        Box::new(std::io::stderr())
    } else {
        Box::new(std::io::stdout())
    };
    let _ = writeln!(output, "{line}");
}

/// User Shell Folders の REG_EXPAND_SZ を、昇格前に得た本人のプロファイルへ展開する。
#[cfg_attr(not(windows), allow(dead_code))] // Windows の user_downloads からだけ呼ぶ
fn expand_downloads_shell_folder(value: &str, user_profile: &str) -> String {
    value.replace("%USERPROFILE%", user_profile)
}

/// `reg.exe query … /v <名前>` の出力から値を読む。値は型の語（`REG_EXPAND_SZ` など）の後ろの全部
/// （空白を含むパスを途中で切らない。review R24）。
#[cfg_attr(not(windows), allow(dead_code))] // Windows の user_downloads からだけ呼ぶ
fn reg_query_value(output: &str, name: &str) -> Option<String> {
    let line = output.lines().find(|line| line.contains(name))?;
    let after_name = &line[line.find(name)? + name.len()..];
    let after_type = after_name.trim_start();
    let (kind, rest) = after_type.split_once(char::is_whitespace)?;
    kind.starts_with("REG_")
        .then(|| rest.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// `reg.exe query` の出力（読み済みの文字列）からダウンロードの場所を組む。読めなければ `<profile>\Downloads`。
#[cfg_attr(not(windows), allow(dead_code))] // Windows の user_downloads からだけ呼ぶ
fn downloads_from_reg_output(output: Option<&str>, name: &str, profile: &str) -> String {
    output
        .and_then(|text| reg_query_value(text, name))
        .map(|value| expand_downloads_shell_folder(&value, profile))
        .unwrap_or_else(|| format!(r#"{}\Downloads"#, profile.trim_end_matches(['/', '\\'])))
}

#[cfg(windows)]
fn user_downloads(profile: &str) -> String {
    const DOWNLOADS: &str = "{374DE290-123F-4565-9164-39C4925E467B}";
    let output = Command::new("reg.exe")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders",
            "/v",
            DOWNLOADS,
        ])
        .output()
        .ok()
        .filter(|result| result.status.success())
        .map(|result| console::decode_child_output(&result.stdout));
    downloads_from_reg_output(output.as_deref(), DOWNLOADS, profile)
}

#[cfg(not(windows))]
fn user_downloads(profile: &str) -> String {
    format!(r#"{}\Downloads"#, profile.trim_end_matches(['/', '\\']))
}

fn output_tail(output: &std::process::Output) -> String {
    console::output_tail_text(&output.stdout, &output.stderr)
}

/// 命令を起こし、失敗なら理由を返す。命令には秘密を載せないので、記録の行にも秘密は出ない。
fn run(command: &SetupCommand, trace: bool) -> Result<(), String> {
    let output = Command::new(&command.program)
        .args(&command.args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{} を起こせない: {error}", command.program))?;
    if !output.status.success() {
        return Err(format!(
            "{} が失敗した (終了コード {:?}): {}",
            command.line(),
            output.status.code(),
            output_tail(&output)
        ));
    }
    if trace {
        terminal_line(&format!("result=ok {}", command.line()), false);
    }
    Ok(())
}

/// 常駐する子を起こす命令（repair の `pg_ctl start`）を起こし、**親の終了だけ**を待つ。
/// `output()` は子が継承した pipe を閉じるまで待つので、PostgreSQL が動く間ずっと戻らない
/// （run 42163474147 の repair が 1 時間戻らなかった）。標準ハンドルを null にして `status()` で待つ。
/// ほかの命令は `run` のまま（出力の末尾を理由に載せる。全部をこちらにすると、DB のサービスの
/// 回復の Scenario が落ちるようになった。run 42175126266・42179701302）
fn run_detached(command: &SetupCommand, trace: bool) -> Result<(), String> {
    let status = Command::new(&command.program)
        .args(&command.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| format!("{} を起こせない: {error}", command.program))?;
    if !status.success() {
        return Err(format!(
            "{} が失敗した (終了コード {:?})",
            command.line(),
            status.code(),
        ));
    }
    if trace {
        terminal_line(&format!("result=ok {}", command.line()), false);
    }
    Ok(())
}

fn run_all(commands: &[SetupCommand], trace: bool) -> Result<(), String> {
    commands.iter().try_for_each(|command| run(command, trace))
}

/// サーバの仮想アカウントに DB のサービスの見張り（状態を読む・開始する）を許す（D35）。
/// `sc.exe sdshow` の結果を `commands::db_watch_sdset_command` に通し、足すものがあるときだけ `sdset` を起こす。
fn grant_db_watch(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    let show = commands::db_service_sdshow_command(layout);
    let output = Command::new(&show.program)
        .args(&show.args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{} を起こせない: {error}", show.program))?;
    if !output.status.success() {
        return Err(format!(
            "{} が失敗した (終了コード {:?}): {}",
            show.line(),
            output.status.code(),
            output_tail(&output)
        ));
    }
    let text = console::decode_child_output(&output.stdout);
    let current = commands::sddl_from_sdshow(&text)
        .ok_or_else(|| format!("{} の出力に SDDL が無い", show.line()))?;
    match commands::db_watch_sdset_command(layout, current) {
        Some(set) => run(&set, trace),
        None => {
            if trace {
                terminal_line("result=ok db watch ace already present", false);
            }
            Ok(())
        }
    }
}

/// サービスの確かめ直し・回復の設定と、見張りの ACE。
fn configure_services(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    run_all(&commands::configure_service_commands(layout), trace)?;
    grant_db_watch(layout, trace)
}

/// サービスの状態の番号。サービスが無ければ `None`。
fn service_state(service: &str) -> Option<u32> {
    let command = commands::query_service_command(service);
    let output = Command::new(&command.program)
        .args(&command.args)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    commands::service_state_code(&console::decode_child_output(&output.stdout))
}

fn service_exists(service: &str) -> bool {
    service_state(service).is_some()
}

fn service_running(service: &str) -> bool {
    service_state(service) == Some(commands::SERVICE_RUNNING)
}

fn ensure_running(service: &str, trace: bool) -> Result<(), String> {
    if !commands::service_start_needed(service_state(service)) {
        return Ok(());
    }
    run(&commands::start_service_command(service), trace).or_else(|error| {
        // 確かめてから打つまでの間に別の起こし手（SCM の回復など）が起こした回は、失敗に数えない
        if commands::service_start_needed(service_state(service)) {
            Err(error)
        } else {
            Ok(())
        }
    })
}

fn persist_update_check(
    layout: &layout::Layout,
    enabled: bool,
    preserve_enabled: bool,
) -> Result<(), String> {
    let path = commands::updater_settings_path(layout);
    if preserve_enabled && path.exists() && enabled {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let since = chrono::Utc::now().to_rfc3339();
    let value = serde_json::json!({"enabled": enabled, "since": since});
    fs::write(
        path,
        serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("更新の確認の設定を書けない: {e}"))
}

fn write_update_check(layout: &layout::Layout, enabled: bool) -> Result<(), String> {
    persist_update_check(layout, enabled, true)
}
fn rewrite_update_check(layout: &layout::Layout, enabled: bool) -> Result<(), String> {
    persist_update_check(layout, enabled, false)
}

fn update_check_enabled(layout: &layout::Layout) -> Result<bool, String> {
    fs::read_to_string(commands::updater_settings_path(layout))
        .map_err(|error| format!("更新の確認の設定を読めない: {error}"))
        .and_then(|text| {
            serde_json::from_str::<serde_json::Value>(&text)
                .map_err(|error| format!("更新の確認の設定を読めない: {error}"))
        })
        .and_then(|value| {
            value["enabled"]
                .as_bool()
                .ok_or_else(|| "更新の確認の設定に enabled が無い".to_owned())
        })
}

fn update_check(layout: &layout::Layout, enabled: bool, trace: bool) -> Result<(), String> {
    rewrite_update_check(layout, enabled)?;
    run_all(
        &commands::update_check_service_commands(layout, enabled),
        trace,
    )?;
    if enabled {
        ensure_running(layout.updater_service, trace)
    } else {
        Ok(())
    }
}

/// 更新中は既存の設定を変更せず、既に有効と確認できた場合だけ更新係を起こす。
fn start_enabled_update_check(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    if update_check_enabled(layout).unwrap_or(false) {
        // 更新開始時に disabled にしたサービスは、戻した版で再び動かす前に
        // start type も戻さなければ `sc start` が 1058 で失敗する。
        run(
            &update_plan::service_update_command(layout.updater_service, "auto"),
            trace,
        )?;
        ensure_running(layout.updater_service, trace)?;
    }
    Ok(())
}

fn wait_for_port(port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    while Instant::now() < deadline {
        if std::net::TcpStream::connect_timeout(&address, Duration::from_secs(1)).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    false
}

/// 同梱の `pg_isready` が「接続を受け付ける」（終了コード 0）を返すまで待つ。
fn wait_for_database(layout: &layout::Layout, port: u16, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    let tool = commands::bundled_tool(layout, "pg_isready.exe");
    while Instant::now() < deadline {
        let ready = Command::new(&tool)
            .args(["-q", "-h", "127.0.0.1", "-p", &port.to_string()])
            .stdin(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        if ready {
            return true;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    false
}

fn whoami(args: &[&str]) -> Result<String, String> {
    let output = Command::new("whoami.exe")
        .args(args)
        .output()
        .or_else(|_| Command::new("whoami").args(args).output())
        .map_err(|error| format!("実行した利用者を読めない: {error}"))?;
    if !output.status.success() {
        return Err("実行した利用者を読めない".into());
    }
    Ok(console::decode_child_output(&output.stdout))
}

/// いま動いている利用者の SID（上がる前なら本人、上がった後なら上がった利用者）。
fn current_user_sid() -> Result<String, String> {
    commands::owner_sid_from_whoami(&whoami(&["/user", "/fo", "csv", "/nh"])?)
        .ok_or_else(|| "実行した利用者の SID を読めない".to_owned())
}

#[cfg(windows)]
fn is_elevated() -> bool {
    whoami(&["/groups"]).is_ok_and(|groups| commands::is_elevated_from_whoami_groups(&groups))
}

#[cfg(not(windows))]
fn is_elevated() -> bool {
    true
}

/// 自分を管理者として起こし直し、その終了コードで終わる（D22。確認は 1 回）。
fn relaunch_elevated(script: &str) -> Result<(), String> {
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .status()
        .map_err(|error| format!("管理者として起こし直せない: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "管理者として動いた方が失敗したか、確認を断った (終了コード {:?})",
            status.code()
        ))
    }
}

/// 問いの文は窓へ直に書き（文字化けを避ける）、読みだけ rpassword に任せる。
fn ask_hidden(prompt: &str) -> Result<String, String> {
    console::write_to_console(prompt)
        .map_err(|error| format!("合言葉の問いを書けない: {error}"))?;
    rpassword::read_password().map_err(|error| format!("合言葉を読めない: {error}"))
}

fn read_web_passwords(api_token: &str, session_key: &str) -> Result<String, String> {
    let terminal = std::io::stdin().is_terminal();
    let mut lines = std::io::stdin().lock().lines();
    let requirements = ashiato_setup::password::requirements_line(terminal);
    if terminal {
        console::write_to_console(&format!("{requirements}\n"))
            .map_err(|error| format!("合言葉の条件を書けない: {error}"))?;
    } else {
        terminal_line(&requirements, false);
    }
    loop {
        let pair = if terminal {
            (
                ask_hidden("画面の合言葉: ")?,
                ask_hidden("画面の合言葉（もう一度）: ")?,
            )
        } else {
            (
                lines
                    .next()
                    .ok_or("合言葉の入力が無い")?
                    .map_err(|error| format!("合言葉を読めない: {error}"))?,
                lines
                    .next()
                    .ok_or("合言葉の確認入力が無い")?
                    .map_err(|error| format!("合言葉を読めない: {error}"))?,
            )
        };
        match ashiato_setup::password::validate(&pair.0, api_token, session_key, &pair.1) {
            Ok(()) => {
                return ashiato_setup::password::verifier(&pair.0)
                    .map_err(|error| format!("合言葉の照らすための値を作れない: {error}"))
            }
            Err(reason) => {
                let line = format!(
                    "合言葉を受け付けない: {}。入れ直してください",
                    reason.reason()
                );
                // 端末なら問いと同じく窓へ直に書く（標準エラーを向け替えても理由が窓に出る。review/code.md R5）
                if terminal {
                    console::write_to_console(&format!("{line}\n"))
                        .map_err(|error| format!("合言葉の断りを書けない: {error}"))?;
                } else {
                    terminal_line(&line, true);
                }
            }
        }
    }
}

/// 既定のブラウザで画面を開く。開けなくてもインストールは終わっているので止めない。
fn open_browser(layout: &layout::Layout, trace: bool) {
    let url = format!("http://127.0.0.1:{}/", layout.server_port);
    let command = SetupCommand::powershell(format!("Start-Process '{url}'"));
    match Command::new(&command.program)
        .args(&command.args)
        .stdin(Stdio::null())
        .status()
    {
        Ok(status) if status.success() => {
            if trace {
                terminal_line("result=ok Start-Process <web-url>", false);
            }
        }
        _ => terminal_line(&format!("ブラウザで {url} を開いてください"), false),
    }
}

/// 登録の前に番号を見る（D5）。自分のサービスが動いて持っている番号は塞がっているとみなさない。
fn ensure_ports_available(layout: &layout::Layout) -> Result<(), String> {
    let mut text = String::new();
    for protocol in commands::netstat_protocols() {
        let args = ["-ano", "-p", protocol];
        let output = Command::new("netstat.exe")
            .args(args)
            .output()
            .or_else(|_| Command::new("netstat").args(args).output())
            .map_err(|error| format!("待ち受け番号 ({protocol}) を調べられない: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "待ち受け番号 ({protocol}) を調べられない (終了コード {:?})",
                output.status.code()
            ));
        }
        text.push_str(&console::decode_child_output(&output.stdout));
    }
    for (port, service) in [
        (layout.db_port, layout.db_service),
        (layout.server_port, layout.server_service),
    ] {
        let Some(listener) = commands::parse_netstat_listener(&text, port) else {
            continue;
        };
        if service_running(service) {
            continue;
        }
        let owner = Command::new("tasklist.exe")
            .args([
                "/FI",
                &format!("PID eq {}", listener.pid),
                "/FO",
                "CSV",
                "/NH",
            ])
            .output()
            .ok()
            .map(|result| {
                console::decode_child_output(&result.stdout)
                    .trim()
                    .to_owned()
            })
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| format!("PID {}", listener.pid));
        return Err(format!(
            "番号 {port} は {} ({owner}) が使用中です",
            listener.address
        ));
    }
    Ok(())
}

fn free_space_gb() -> Option<u64> {
    if let Some(value) = test_hook!("FREE_GB") {
        return value.parse().ok();
    }
    #[cfg(windows)]
    {
        let bytes = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "(Get-PSDrive -Name C).Free",
            ])
            .output()
            .ok()
            .filter(|result| result.status.success())
            .and_then(|result| {
                console::decode_child_output(&result.stdout)
                    .trim()
                    .parse::<u64>()
                    .ok()
            });
        bytes.map(|value| value / 1024 / 1024 / 1024)
    }
    #[cfg(not(windows))]
    None
}

/// 上がった利用者と本人。本人は ACL の読みを持ち、上がった利用者は書く段の間だけ書きを持つ（D21・D22）。
struct Identity {
    owner: String,
    invoking: String,
}

/// 書く段の間だけ足した一時の書きを、途中で落ちても外す（D21）。
struct TemporaryWrite<'a> {
    layout: &'a layout::Layout,
    active: bool,
}

impl<'a> TemporaryWrite<'a> {
    fn grant(layout: &'a layout::Layout, trace: bool) -> Result<Self, String> {
        let guard = Self {
            layout,
            active: true,
        };
        run_all(&commands::temporary_write_acl_commands(layout), trace)?;
        Ok(guard)
    }

    fn finish(mut self, trace: bool) -> Result<(), String> {
        self.active = false;
        run_all(
            &commands::remove_temporary_write_acl_commands(self.layout),
            trace,
        )
    }
}

impl Drop for TemporaryWrite<'_> {
    fn drop(&mut self) {
        if self.active {
            for command in commands::remove_temporary_write_acl_commands(self.layout) {
                let _ = run(&command, false);
            }
        }
    }
}

/// 書く段の間だけ一時の書きを足して `body` を走らせ、終わったら外す（落ちたときは `Drop` が外す）。
/// 更新・戻し・やり直しは、移行の前の退避（`backups\pre-migrate`）を書き・読み・消す。状態の置き場は
/// サービスの書きと本人の読みだけなので、いつものインストールと同じ一時の書き（D21）が要る
/// （無いと上がった利用者の子の `ashiato-server migrate` が退避のファイルを作れず、更新が必ず落ちた）。
fn with_temporary_write<T>(
    layout: &layout::Layout,
    trace: bool,
    body: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let temporary = TemporaryWrite::grant(layout, trace)?;
    let value = body()?;
    temporary.finish(trace)?;
    Ok(value)
}

/// DB の置き場に足した一時の書きを、途中で落ちても外す（DB のサービスを起こす前に外す）。
struct DatabaseWrite<'a> {
    layout: &'a layout::Layout,
    invoking: String,
    owner: String,
    active: bool,
}

impl<'a> DatabaseWrite<'a> {
    fn grant(
        layout: &'a layout::Layout,
        invoking: &str,
        owner: &str,
        trace: bool,
    ) -> Result<Self, String> {
        let guard = Self {
            layout,
            invoking: invoking.to_owned(),
            owner: owner.to_owned(),
            active: true,
        };
        run_all(
            &commands::database_write_acl_commands(layout, invoking, owner),
            trace,
        )?;
        test_crash_at("database-write");
        Ok(guard)
    }

    fn finish(mut self, trace: bool) -> Result<(), String> {
        self.active = false;
        run_all(
            &commands::remove_database_write_acl_commands(self.layout, &self.invoking, &self.owner),
            trace,
        )?;
        self.close(trace)
    }

    /// 書いた間に出来たファイルの権限と持ち主（上がった利用者）を、DB のサービスを起こす前にそろえる。
    fn close(&self, trace: bool) -> Result<(), String> {
        close_content_directory(
            &format!(r"{}\db", self.layout.state_dir),
            self.layout.db_service,
            Place::State,
            trace,
        )
    }
}

impl Drop for DatabaseWrite<'_> {
    fn drop(&mut self) {
        if self.active {
            for command in commands::remove_database_write_acl_commands(
                self.layout,
                &self.invoking,
                &self.owner,
            ) {
                let _ = run(&command, false);
            }
            let _ = self.close(false);
        }
    }
}

/// repair の一時の DB。途中で落ちても止める（Drop）。止めずに残すと、上がった利用者を DB の管理者として
/// 信じる一時の接続規則のまま動き続け、`postmaster.pid` で DB のサービスも起きない（review R52）。
struct TemporaryPostmaster<'a> {
    layout: &'a layout::Layout,
    port: u16,
    active: bool,
}

impl TemporaryPostmaster<'_> {
    fn finish(mut self, trace: bool) -> Result<(), String> {
        self.active = false;
        run(&commands::repair_stop_command(self.layout), trace)
    }
}

impl Drop for TemporaryPostmaster<'_> {
    fn drop(&mut self) {
        if self.active {
            let _ = run(&commands::repair_stop_command(self.layout), false);
        }
    }
}

/// 一時の DB の接続規則（`hba_file`・`ident_file`）とログ。途中で落ちても残さない（Drop）。
struct TemporaryRules {
    directory: PathBuf,
    hba: PathBuf,
    ident: PathBuf,
    log: PathBuf,
    active: bool,
}

impl TemporaryRules {
    fn paths(layout: &layout::Layout) -> Self {
        let directory = commands::temporary_database_directory(layout);
        Self {
            hba: directory.join("repair.pg_hba.conf"),
            ident: directory.join("repair.pg_ident.conf"),
            log: directory.join("repair-db.log"),
            directory,
            active: false,
        }
    }

    /// 前の版は、同じ名前のファイルを設定のフォルダに直に置いた。途中で止まった跡があれば消す。
    fn remove_older_files(layout: &layout::Layout) {
        let settings = PathBuf::from(layout.state_dir).join("settings");
        for name in [
            "repair.pg_hba.conf",
            "repair.pg_ident.conf",
            "repair-db.log",
        ] {
            let _ = fs::remove_file(settings.join(name));
        }
    }

    fn write(
        layout: &layout::Layout,
        invoking: &str,
        ident_bytes: &[u8],
        trace: bool,
    ) -> Result<Self, String> {
        let mut rules = Self::paths(layout);
        Self::remove_older_files(layout);
        // 前の回の残り（リンクを含む）はフォルダごと消してから作る。消せなければ、作る命令が「ある」で止まる
        discard_directory(&rules.directory);
        run(
            &commands::temporary_database_directory_command(layout, invoking),
            trace,
        )?;
        rules.active = true;
        write_admin_owned(&rules.hba, commands::repair_hba_contents().as_bytes())
            .map_err(|error| format!("一時の接続規則を書けない: {error}"))?;
        write_admin_owned(&rules.ident, ident_bytes)
            .map_err(|error| format!("一時の利用者規則を書けない: {error}"))?;
        fs::write(&rules.log, b"")
            .map_err(|error| format!("一時の DB のログを作れない: {error}"))?;
        run(
            &commands::temporary_database_log_grant_command(&rules.log, invoking),
            trace,
        )?;
        Ok(rules)
    }

    /// この規則と手元の一時の番号で DB を起こす（D28）。
    fn start<'a>(
        &self,
        layout: &'a layout::Layout,
        trace: bool,
    ) -> Result<TemporaryPostmaster<'a>, String> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0")
            .map_err(|error| format!("一時の番号を確保できない: {error}"))?;
        let port = listener
            .local_addr()
            .map_err(|error| format!("一時の番号を読めない: {error}"))?
            .port();
        drop(listener);
        run_detached(
            &commands::repair_start_command(layout, &self.hba, &self.ident, &self.log, port),
            trace,
        )?;
        Ok(TemporaryPostmaster {
            layout,
            port,
            active: true,
        })
    }

    fn finish(mut self) -> Result<(), String> {
        fs::remove_file(&self.hba).map_err(|error| format!("一時の接続規則を消せない: {error}"))?;
        fs::remove_file(&self.ident)
            .map_err(|error| format!("一時の利用者規則を消せない: {error}"))?;
        // 規則は上で消した。止めた直後の DB がログを掴んでいることがあるので、少し待ってやり直す
        // （残っても秘密は無く、次に使う前に消す）
        for _ in 0..20 {
            discard_directory(&self.directory);
            if !present(&self.directory) {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        self.active = false;
        Ok(())
    }
}

impl Drop for TemporaryRules {
    fn drop(&mut self) {
        if self.active {
            discard_directory(&self.directory);
        }
    }
}

/// 一時の DB の途中でインストーラごと止まった跡があれば、残った DB を止めて一時の規則を消す。
/// 残したままだと、更新の戻しが DB のサービスを起こせない。
fn discard_stale_temporary_database(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    let mut rules = TemporaryRules::paths(layout);
    let older = PathBuf::from(layout.state_dir)
        .join("settings")
        .join("repair.pg_hba.conf");
    if !present(&rules.directory) && !present(&older) {
        return Ok(());
    }
    run_all(&commands::repair_cleanup_commands(layout), trace)?;
    TemporaryRules::remove_older_files(layout);
    rules.active = true;
    Ok(())
}

/// 対話の利用者を、一時の `ident_file` に書くバイト列にする。表せない名前はここで止まる（D9）。
fn temporary_ident_bytes() -> Result<Vec<u8>, String> {
    console::repair_ident_bytes(&invoking_account()?)
}

/// 実行した利用者の名前（`whoami`）。
fn invoking_account() -> Result<String, String> {
    let account = whoami(&[])?.trim().to_owned();
    if account.is_empty() {
        return Err("実行した利用者を読めない".into());
    }
    Ok(account)
}

/// 対応表の文字にできるかを見る名前。試験の組み立てだけ、`ASHIATO_SETUP_TEST_IDENT_ACCOUNT` で差し替える
/// （ACL・所有者・サービスのアカウントには使わない）。
fn ident_account() -> Result<String, String> {
    match test_hook!("IDENT_ACCOUNT") {
        Some(account) => Ok(account),
        None => invoking_account(),
    }
}

/// 写しの役割の合言葉が設定に無ければ作って書き、設定にある値を返す（DB を触る前。D25（仮））。
fn save_backup_password(settings_path: &Path) -> Result<String, String> {
    let mut settings = read_settings(settings_path)?;
    if let Some(updated) = backup_setup::with_role_password(&settings) {
        write_settings(settings_path, &updated)?;
        settings = updated;
    }
    backup_setup::role_password(&settings)
        .map(ToOwned::to_owned)
        .ok_or_else(|| "写しを取る役割の合言葉を設定に書けない".to_owned())
}

/// `postgresql.conf` に変更の要約の塊が無ければ足す。DB の置き場を書ける間に呼ぶ。
fn append_backup_settings(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    let conf = PathBuf::from(layout.db_dir).join("postgresql.conf");
    let current =
        fs::read_to_string(&conf).map_err(|error| format!("DB の設定を読めない: {error}"))?;
    if let Some(updated) = backup_setup::with_backup_settings(&current) {
        fs::write(&conf, updated).map_err(|error| format!("DB の設定を書けない: {error}"))?;
        if trace {
            terminal_line("result=ok append postgresql.conf backup settings", false);
        }
    }
    Ok(())
}

/// 試験の組み立てだけ: 写しの役割を作った直後に止まる（`ASHIATO_SETUP_TEST_STOP_AT=after-backup-role`）。
/// 「役割はあるのに合言葉が設定に無い」形を残すために、合言葉を設定から外してから止まる。
fn test_stop_after_backup_role(settings_path: &Path) -> Result<(), String> {
    if test_hook!("STOP_AT").as_deref() != Some("after-backup-role") {
        return Ok(());
    }
    let mut settings = read_settings(settings_path)?;
    if let Some(object) = settings.as_object_mut() {
        object.remove(backup_setup::PASSWORD_KEY);
    }
    write_settings(settings_path, &settings)?;
    Err("写しを取る役割を作った直後に停止しました".into())
}

/// バックアップの組の置き場を、無ければ `backups` の権限を継ぐ形で作り、中まで閉じる（D19。issue #627）。
fn ensure_backup_sets(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    // 親（`backups`）は、管理者が書けて本人は開けない形に閉じてある
    let directory = Path::new(layout.backup_sets_dir);
    if let Err(error) = fs::create_dir(directory) {
        if error.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(format!("バックアップの置き場を作れない: {error}"));
        }
    }
    ensure_real_directory(directory)?;
    // 作った直後に止まった回の置き場も、走らせ直しで管理者の持ち物にそろえる（code.md R29）
    close_content_directory(
        &format!(r"{}\backups", layout.state_dir),
        layout.server_service,
        Place::State,
        trace,
    )
}

/// 閉じるフォルダの種類（`ashiato_winsvc::Place`）。
#[derive(Clone, Copy)]
#[cfg_attr(not(windows), allow(dead_code))] // 中の値を読むのは Windows の側だけ
enum Place<'a> {
    /// 状態の置き場の中。
    State,
    /// 状態の置き場の外の、組の置き場。
    Sets,
    /// 手で移した原本か書庫の写し。手で移した本人の持ち物でもよいが、中は全部サーバの置く名前であること。
    Moved(&'a [String]),
}

/// 中身が入るフォルダを、中の既存のファイルと持ち主まで閉じる（issue #627）。もう閉じた物には書かないので、
/// 何度走らせてもよい。途中で止まった跡も、次に走らせた回がそろえる。
#[cfg(windows)]
fn close_content_directory(
    path: &str,
    service: &str,
    place: Place<'_>,
    trace: bool,
) -> Result<(), String> {
    let started = Instant::now();
    let place = match &place {
        Place::State => ashiato_winsvc::Place::State,
        Place::Sets => ashiato_winsvc::Place::Sets,
        Place::Moved(people) => ashiato_winsvc::Place::Moved {
            people,
            layout: &backup_dir::moved_layout,
        },
    };
    let closed = ashiato_winsvc::close_directory_tree(
        Path::new(path),
        &commands::service_sid(service),
        place,
    )?;
    for (count, reason) in [
        (
            closed.linked,
            "ファイルは、別の場所にも名前があるので権限を替えていません",
        ),
        (
            closed.links,
            "項目は別の場所を指すリンクで、指す先の権限は替えていません",
        ),
    ] {
        if count > 0 {
            terminal_line(&format!("{path} の中の {count} 個の{reason}"), true);
        }
    }
    if trace {
        terminal_line(
            &format!(
                "result=ok close {path} changed={} kept={} ms={}",
                closed.changed,
                closed.kept,
                started.elapsed().as_millis()
            ),
            false,
        );
    }
    Ok(())
}

#[cfg(not(windows))]
fn close_content_directory(
    _path: &str,
    _service: &str,
    _place: Place<'_>,
    _trace: bool,
) -> Result<(), String> {
    Ok(())
}

/// 状態の置き場の中の、中身が入るフォルダを全部閉じる（issue #627）。無いものは閉じた形で先に作る。1 つを閉じきれなくても
/// 残りは閉じ、最後に失敗を返す。状態の置き場の外は、本人が `close-folder` を打ったときだけ閉じる。
fn close_content(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    let mut failures = Vec::new();
    for (path, service) in commands::content_directories(layout) {
        let missing = !present(Path::new(&path));
        let created = if missing {
            run(
                &commands::create_content_directory_command(&path, service),
                trace,
            )
        } else {
            Ok(())
        };
        failures.extend(
            created
                .and_then(|()| close_content_directory(&path, service, Place::State, trace))
                .err(),
        );
        // 手で復元したときに退けた、前の中身
        let before = format!("{path}.before-restore");
        if present(Path::new(&before)) {
            failures.extend(close_content_directory(&before, service, Place::State, trace).err());
        }
        test_crash_at("content-closing");
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("; "))
    }
}

/// 戻す途中では、閉じられない物があっても、前の版のサービスを起こす方を先にする。
fn close_content_or_warn(layout: &layout::Layout, trace: bool) {
    if let Err(error) = close_content(layout, trace) {
        terminal_line(
            &format!("中身のフォルダを、普段の権限で開けない形にしきれませんでした（{error}）。インストーラを走らせ直してください"),
            true,
        );
    }
}

/// 状態の置き場の外の置き場を、本人が閉じる命令と一緒に示す。場所には触らない。
fn show_outside_places(layout: &layout::Layout) {
    let Some(settings) = read_settings_unprivileged(&commands::settings_path(layout)) else {
        return;
    };
    let name = if layout.backup_sets_dir.ends_with("-dev") {
        "controls-dev.json"
    } else {
        "controls.json"
    };
    let controls = match fs::read(Path::new(layout.backup_sets_dir).with_file_name(name)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(serde_json::Value::Null),
        Err(error) => Err(error.to_string()),
    };
    if let Some(notice) = backup_dir::outside_notice(layout, &settings, controls) {
        terminal_line(&notice, false);
    }
}

/// 本人が場所を見て打つ、状態の置き場の外の置き場を閉じる口（issue #627）。設定は変えず、組も原本も動かさない。
/// 場所の形とドライブの種類を、触る前に見る。フォルダの側の確かめは `close_directory_tree` が同じ開いた物で行う。
fn close_folder(layout: &layout::Layout, target: &str, trace: bool) -> Result<(), String> {
    let path = backup_dir::drive_path(target)?;
    let drive_type = match test_hook!("DRIVE_TYPE") {
        Some(value) => value,
        None => read_output(&backup_dir::drive_type_command(&path))?,
    };
    backup_dir::check_drive_type(&drive_type)?;
    let settings = read_settings_unprivileged(&commands::settings_path(layout));
    let people: Vec<String> = settings
        .as_ref()
        .and_then(|settings| settings["ASHIATO_OWNER_SID"].as_str())
        .map(str::to_owned)
        .into_iter()
        .chain(current_user_sid().ok())
        .collect();
    let place = if backup_dir::is_sets_path(layout, &path) {
        Place::Sets
    } else {
        Place::Moved(&people)
    };
    close_content_directory(&path, layout.server_service, place, trace).map_err(|error| {
        format!("{path} を閉じられませんでした（{error}）。手順: docs/install.md")
    })?;
    terminal_line(
        &format!("閉じました: {path}（普段の権限では開けません。「替えていません」と出た物があれば、それは除きます。中の物は動かしていません）"),
        false,
    );
    Ok(())
}

/// いまある DB に、変更の要約の設定と写しを取る役割を整える（走らせ直しと更新。D25（仮））。
/// 落ちても一時の入口は残さず、DB（と、動いていたサーバ）をいつもの形で起こし直す。
fn configure_backup_database(
    layout: &layout::Layout,
    invoking: &str,
    owner: &str,
    trace: bool,
) -> Result<(), String> {
    // 何かを止める・書く前に、利用者の名前を表せるかを見る。表せなければ何も触らずに続ける
    // （動いている PC の更新を、バックアップの役割のために落とさない。D56（deep.md Q15）。code.md R25）
    // 飛ばす枝（警告を出して Ok を返す）は backup_setup::prepare_with が持ち、試験で固定する（code.md R45）
    backup_setup::prepare_with(
        console::repair_ident_bytes(&ident_account()?),
        |notice| terminal_line(notice, true),
        |ident_bytes| {
            let server_was_running = service_running(layout.server_service);
            let result = run_backup_database_steps(layout, invoking, owner, ident_bytes, trace);
            if result.is_err() {
                if let Err(error) = ensure_running(layout.db_service, trace) {
                    terminal_line(&format!("DB を起こし直せない: {error}"), true);
                }
                if server_was_running {
                    if let Err(error) = ensure_running(layout.server_service, trace) {
                        terminal_line(&format!("サーバを起こし直せない: {error}"), true);
                    }
                }
            }
            result.map_err(|error| format!("写しを取る役割を整えられない: {error}"))
        },
    )
}

fn run_backup_database_steps(
    layout: &layout::Layout,
    invoking: &str,
    owner: &str,
    ident_bytes: &[u8],
    trace: bool,
) -> Result<(), String> {
    use backup_setup::Step;
    let settings_path = commands::settings_path(layout);
    let mut password = String::new();
    let mut status_password = String::new();
    // 途中で落ちたときは宣言の逆の順に片付く（一時の DB を止める → 一時の規則を消す → 一時の書きを外す）
    let mut database_write = None;
    let mut rules: Option<TemporaryRules> = None;
    let mut postmaster: Option<TemporaryPostmaster> = None;
    for step in backup_setup::steps() {
        match step {
            Step::SavePassword => {
                password = save_backup_password(&settings_path)?;
                status_password = save_status_password(layout, owner, trace)?;
            }
            Step::StopServices => {
                run(
                    &commands::stop_service_and_wait_command(layout.server_service),
                    trace,
                )?;
                run(
                    &commands::stop_service_and_wait_command(layout.db_service),
                    trace,
                )?;
                run_all(&commands::repair_cleanup_commands(layout), trace)?;
            }
            Step::GrantDatabaseWrite => {
                database_write = Some(DatabaseWrite::grant(layout, invoking, owner, trace)?);
            }
            Step::AppendDatabaseSettings => append_backup_settings(layout, trace)?,
            Step::WriteTemporaryRules => {
                rules = Some(TemporaryRules::write(layout, invoking, ident_bytes, trace)?);
            }
            Step::StartTemporaryDatabase => {
                let rules = rules.as_ref().ok_or("一時の接続規則が無い")?;
                postmaster = Some(rules.start(layout, trace)?);
            }
            Step::ApplyRole => {
                let port = postmaster.as_ref().ok_or("一時の DB が起きていない")?.port;
                apply_backup_role(layout, &password, port, trace)?;
                apply_status_role(layout, &status_password, port, trace)?;
                test_stop_after_backup_role(&settings_path)?;
            }
            Step::StopTemporaryDatabase => {
                if let Some(postmaster) = postmaster.take() {
                    postmaster.finish(trace)?;
                }
            }
            Step::RemoveTemporaryRules => {
                if let Some(rules) = rules.take() {
                    rules.finish()?;
                }
            }
            Step::RevokeDatabaseWrite => {
                if let Some(database_write) = database_write.take() {
                    database_write.finish(trace)?;
                }
            }
            Step::StartDatabase => {
                ensure_running(layout.db_service, trace)?;
                if !wait_for_database(layout, layout.db_port, Duration::from_secs(120)) {
                    return Err("PostgreSQL が起動しない".into());
                }
            }
        }
    }
    Ok(())
}

/// 一時の DB に管理者として入り（`sspi`。合言葉は使わない）、写しの役割の SQL を流す。
fn apply_backup_role(
    layout: &layout::Layout,
    password: &str,
    port: u16,
    trace: bool,
) -> Result<(), String> {
    let command = backup_setup::role_command(layout, port);
    pipe_role_sql(
        &command,
        backup_setup::with_role_password_env(&command, password),
        backup_setup::role_sql(),
        "写しを取る役割を作れない",
        trace,
    )
}

/// 同じ入り方で、本番の様子だけを読む役割の SQL を流す（issue #620）。
fn apply_status_role(
    layout: &layout::Layout,
    password: &str,
    port: u16,
    trace: bool,
) -> Result<(), String> {
    let command = status_role::role_command(layout, port);
    let mut process = Command::new(&command.program);
    process
        .args(&command.args)
        .env(status_role::PASSWORD_ENV, password)
        .env_remove("PGPASSFILE");
    pipe_role_sql(
        &command,
        process,
        status_role::role_sql(),
        "様子を読む役割を作れない",
        trace,
    )
}

/// 本番の様子だけを読む役割の合言葉を新しく作り、本人が読めるフォルダに書いて返す。ほかに使う者がいないので、
/// 役割を整える回ごとに作り直す（書いた後・役割に当てる前に落ちた回も、走らせ直しで揃う）。
fn save_status_password(
    layout: &layout::Layout,
    owner: &str,
    trace: bool,
) -> Result<String, String> {
    let owner = if backup_dir::is_sid(owner) {
        owner.to_owned()
    } else {
        owner_from_state_acl(layout)?
    };
    let exists = present(&status_role::directory(layout));
    run(
        &status_role::directory_command(layout, &owner, exists),
        trace,
    )?;
    let password = secrets::new_role_password();
    write_settings(
        &status_role::settings_path(layout),
        &status_role::settings_json(layout, &password),
    )?;
    Ok(password)
}

fn pipe_role_sql(
    command: &SetupCommand,
    mut process: Command,
    sql: &str,
    failure: &str,
    trace: bool,
) -> Result<(), String> {
    let mut child = process
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("同梱 psql を起こせない: {error}"))?;
    child
        .stdin
        .take()
        .ok_or_else(|| "psql の入力を開けない".to_owned())?
        .write_all(sql.as_bytes())
        .map_err(|error| format!("DB 役割 SQL を渡せない: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("psql が終わらない: {error}"))?;
    if !output.status.success() {
        return Err(format!("{failure}: {}", output_tail(&output)));
    }
    if trace {
        terminal_line(&format!("result=ok {} <stdin>", command.line()), false);
    }
    Ok(())
}

/// `initdb` の一時の合言葉のファイル。管理者と SYSTEM だけの置き場（`admin_only_staging_dir`）に作り、
/// 成否に依らず置き場ごと消す（本人とサーバのアカウントに読ませない。review R76）。
struct PwFile {
    directory: PathBuf,
    file: PathBuf,
}

impl PwFile {
    fn write(
        settings_dir: &Path,
        invoking_sid: &str,
        password: &str,
        trace: bool,
    ) -> Result<Self, String> {
        let directory = admin_only_staging_dir(
            settings_dir,
            INITDB_STAGING_PREFIX,
            "DB の一時の合言葉",
            trace,
        )?;
        let pwfile = Self {
            file: directory.join("initdb.pwfile"),
            directory,
        };
        // initdb は制限付きの token（Administrators は deny-only）で読むので、走らせている利用者の読みを足す
        run(
            &commands::staging_reader_grant_command(&pwfile.directory, invoking_sid),
            trace,
        )?;
        write_admin_owned(&pwfile.file, password.as_bytes())
            .map_err(|error| format!("DB の一時の合言葉を書けない: {error}"))?;
        Ok(pwfile)
    }
}

impl Drop for PwFile {
    fn drop(&mut self) {
        let _ = db::remove_pwfile(&self.file);
        discard_directory(&self.directory);
    }
}

/// あるかどうか。読めない（別の管理者で、ACE を持たない）ものは「ある」と読む —— 見えないことを
/// 「無い」と読むと、走らせ直しを初めてのインストールとして扱ってしまう（review R35）。
fn present(path: &Path) -> bool {
    match fs::metadata(path) {
        Ok(_) => true,
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

/// 前の版が更新の置き場に付けた更新係の項目を消す。更新の置き場が無い（ST58 より前の状態）か、
/// 更新係が未登録なら何もしない。
fn remove_updater_from_update_directory(
    layout: &layout::Layout,
    trace: bool,
) -> Result<(), String> {
    let update_dir = PathBuf::from(layout.state_dir).join("update");
    let is_real = fs::symlink_metadata(&update_dir)
        .map(|metadata| !metadata.file_type().is_symlink() && metadata.is_dir())
        .unwrap_or(false);
    run_all(
        &commands::updater_cleanup_commands(
            layout,
            is_real,
            service_exists(layout.updater_service),
        ),
        trace,
    )
}

/// ACL を付ける前に、その場所が本物のフォルダ（ジャンクションやリンクでない）であることを見る。
/// リンクだと、行き先の別の置き場に権限を付けてしまう。
fn ensure_real_directory(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("{} を読めない: {error}", path.display()))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(format!(
            "{} がフォルダでないか、別の場所へのリンクなので止めます",
            path.display()
        ));
    }
    Ok(())
}

/// 一時の書きを足す前に設定を読めるか試す（読めなければ None。前の版の形では、本人でない管理者は読めない）。
/// 段の判定の手がかりだけに使い、読めなくても止めない。
fn read_settings_unprivileged(path: &Path) -> Option<serde_json::Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn read_settings(path: &Path) -> Result<serde_json::Value, String> {
    serde_json::from_slice(&fs::read(path).map_err(|error| format!("設定を読めない: {error}"))?)
        .map_err(|error| format!("設定を読めない: {error}"))
}

/// 新しいファイルを、最初から Administrators を持ち主にして作り、中身を書く。作った利用者が持ち主だと、
/// 権限の項目が無くても、普段の権限でそのファイルの権限を書き換えて読める（issue #620。CI run 52132192735 で実測）。
fn write_admin_owned(path: &Path, contents: &[u8]) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("前の書きかけを消せない: {error}"));
        }
        _ => {}
    }
    if cfg!(windows) {
        run(&commands::create_admin_owned_file_command(path), false)?;
    } else {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| format!("ファイルを作れない: {error}"))?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(path)
        .map_err(|error| format!("作ったファイルを開けない: {error}"))?;
    file.write_all(contents)
        .and_then(|()| file.sync_all())
        .map_err(|error| format!("ファイルに書けない: {error}"))
}

fn write_settings(path: &Path, settings: &serde_json::Value) -> Result<(), String> {
    let temporary = path.with_extension("json.writing");
    write_admin_owned(
        &temporary,
        &serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("設定を書けない: {error}"))?;
    fs::rename(&temporary, path).map_err(|error| format!("設定を置けない: {error}"))
}

/// `owner.json` の書きかけの置き場の名前の頭（`settings\.owner-staging-<印>`）。
const OWNER_STAGING_PREFIX: &str = ".owner-staging-";

/// `initdb` の一時の合言葉の置き場の名前の頭（`settings\\.initdb-staging-<印>`）。
const INITDB_STAGING_PREFIX: &str = ".initdb-staging-";

/// 設定の置き場の下に、管理者と SYSTEM だけが開ける新しいフォルダを作って返す。前の回の同じ頭の置き場は先に消す。
/// 設定の置き場はサーバのアカウントが受け継ぐので、秘密をそこに直に作ると読まれる。新しいフォルダを
/// 作って継承を切り、空であることを確かめてから使う（中のファイルは作られたときから絞った形を受け継ぐ。
/// design D4。deep.md Q11・review R48・R76）。
fn admin_only_staging_dir(
    settings_dir: &Path,
    prefix: &str,
    label: &str,
    trace: bool,
) -> Result<PathBuf, String> {
    discard_staging_dirs(settings_dir, prefix);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let directory = settings_dir.join(format!("{prefix}{}-{stamp}", std::process::id()));
    run(
        &commands::create_admin_only_directory_command(&directory),
        trace,
    )
    .map_err(|error| format!("{label}の置き場を作れない: {error}"))?;
    let prepared = (|| {
        ensure_real_directory(&directory)?;
        let empty = fs::read_dir(&directory)
            .map_err(|error| format!("{label}の置き場を読めない: {error}"))?
            .next()
            .is_none();
        if !empty {
            return Err(format!(
                "{label}の置き場に知らないファイルがあるので止めます"
            ));
        }
        Ok(())
    })();
    if let Err(error) = prepared {
        discard_directory(&directory);
        return Err(error);
    }
    Ok(directory)
}

/// 表の所有者の合言葉（`owner.json`）の書きかけを作り、その場所を返す（置くのは `place_owner_settings`）。
/// 管理者と SYSTEM だけの書きかけの置き場（`admin_only_staging_dir`）の中に作る。
fn stage_owner_settings(
    settings_dir: &Path,
    settings: &serde_json::Value,
    trace: bool,
) -> Result<PathBuf, String> {
    let directory = admin_only_staging_dir(
        settings_dir,
        OWNER_STAGING_PREFIX,
        "所有者の設定の書きかけ",
        trace,
    )?;
    let staged = directory.join("owner.json");
    let written = serde_json::to_vec_pretty(settings)
        .map_err(|error| error.to_string())
        .and_then(|contents| write_admin_owned(&staged, &contents))
        .map_err(|error| format!("所有者の設定を書けない: {error}"));
    if let Err(error) = written {
        discard_directory(&directory);
        return Err(error);
    }
    Ok(staged)
}

/// 書きかけの `owner.json` を本来の場所へ名前を替えて置き、明示の ACL と持ち主を付け、書きかけの置き場を消す。
fn place_owner_settings(staged: &Path, target: &Path, trace: bool) -> Result<(), String> {
    fs::rename(staged, target).map_err(|error| format!("所有者の設定を置けない: {error}"))?;
    run(&commands::owner_settings_acl_command(target), trace)?;
    run(&commands::administrators_owner_command(target), trace)?;
    if let Some(directory) = staged.parent() {
        fs::remove_dir(directory)
            .map_err(|error| format!("所有者の設定の書きかけの置き場を消せない: {error}"))?;
    }
    Ok(())
}

/// 前の回が途中で止まって残した、同じ頭の書きかけの置き場を消す。
fn discard_staging_dirs(settings_dir: &Path, prefix: &str) {
    if let Ok(entries) = fs::read_dir(settings_dir) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(prefix) {
                discard_directory(&entry.path());
            }
        }
    }
}

/// 作ったフォルダを消す。リンクに替わっていれば、行き先でなくリンクだけを消す（失敗しても止めない）。
fn discard_directory(directory: &Path) {
    if fs::symlink_metadata(directory).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        let _ = fs::remove_dir(directory).or_else(|_| fs::remove_file(directory));
    } else {
        let _ = fs::remove_dir_all(directory);
    }
}

/// 状態の置き場の ACL から本人の SID を読む（サービスのアカウントを除いた読みの主体が 1 つ）。
fn owner_from_state_acl(layout: &layout::Layout) -> Result<String, String> {
    // icacls は名前で表示するので、Get-Acl で主体を SID に直して読む
    let acl = SetupCommand::powershell(format!(
        "(Get-Acl -LiteralPath '{}').Access | ForEach-Object {{ $id = $_.IdentityReference; try {{ $id.Translate([System.Security.Principal.SecurityIdentifier]).Value }} catch {{ $id.Value }} }}",
        layout.state_dir
    ));
    let acl = Command::new(&acl.program)
        .args(&acl.args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("状態の置き場の ACL を読めない: {error}"))?;
    if !acl.status.success() {
        return Err("状態の置き場の ACL を読めない".into());
    }
    state::owner_sid_from_acl(&console::decode_child_output(&acl.stdout))
        .map_err(|_| "本人の SID を ACL から 1 つに決められない".to_owned())
}

/// プログラムの置き場へ、zip を展開した置き場から写す（D29（仮））。無いファイルだけを、一時の名前に
/// 写してから名前を替えて置く（途中で切れても半端なファイルを本来の名前で残さない。review R38）。
/// 既にあるファイルが zip のものと違えば、別の版が入っているので何も替えずに止まる（同じ系統の
/// 新しい版への更新は、前の版を退けてからここへ来る。古い実行ファイルのまま新しい版の記録を書かない。D34（仮）・review R50）。
fn copy_program_files(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    let source = std::env::current_exe()
        .map_err(|error| format!("インストーラの場所を読めない: {error}"))?
        .parent()
        .map(Path::to_path_buf)
        .ok_or("インストーラの置き場を読めない")?;
    let target = PathBuf::from(layout.program_dir);
    if source.canonicalize().ok() == target.canonicalize().ok() {
        return Ok(());
    }
    let mut missing = Vec::new();
    for name in commands::program_files() {
        program_file_plan(&source.join(name), &target.join(name), &mut missing).map_err(
            |error| match error {
                CopyPlanError::Io(error) => {
                    format!("プログラムの置き場の {name} を読めない: {error}")
                }
                CopyPlanError::Differs(path) => {
                    commands::program_version_mismatch_message(&path.display().to_string())
                }
            },
        )?;
    }
    program_file_plan(
        &source.join("ashiato-updater.exe"),
        &target.join("ashiato-updater.exe"),
        &mut missing,
    )
    .map_err(|error| match error {
        CopyPlanError::Io(error) => format!("プログラムの置き場の更新係を読めない: {error}"),
        CopyPlanError::Differs(path) => {
            commands::program_version_mismatch_message(&path.display().to_string())
        }
    })?;
    for (from, to) in &missing {
        copy_atomically(from, to).map_err(|error| {
            format!("プログラムの置き場へ {} を写せない: {error}", to.display())
        })?;
    }
    if trace {
        terminal_line(
            &format!("result=ok copy-program-files {}", target.display()),
            false,
        );
    }
    Ok(())
}

enum CopyPlanError {
    Io(std::io::Error),
    Differs(PathBuf),
}

/// 写すものを決める。無いファイルは `missing` に足し、あるファイルは中身が同じことを確かめる。
fn program_file_plan(
    from: &Path,
    to: &Path,
    missing: &mut Vec<(PathBuf, PathBuf)>,
) -> Result<(), CopyPlanError> {
    if from.is_dir() {
        for entry in fs::read_dir(from).map_err(CopyPlanError::Io)? {
            let entry = entry.map_err(CopyPlanError::Io)?;
            program_file_plan(&entry.path(), &to.join(entry.file_name()), missing)?;
        }
        return Ok(());
    }
    if !to.exists() {
        missing.push((from.to_path_buf(), to.to_path_buf()));
        return Ok(());
    }
    if same_contents(from, to).map_err(CopyPlanError::Io)? {
        Ok(())
    } else {
        Err(CopyPlanError::Differs(to.to_path_buf()))
    }
}

fn same_contents(left: &Path, right: &Path) -> std::io::Result<bool> {
    use std::io::Read as _;
    if fs::metadata(left)?.len() != fs::metadata(right)?.len() {
        return Ok(false);
    }
    let (mut left, mut right) = (fs::File::open(left)?, fs::File::open(right)?);
    let (mut a, mut b) = (vec![0_u8; 1 << 16], vec![0_u8; 1 << 16]);
    loop {
        let read = left.read(&mut a)?;
        if read == 0 {
            return Ok(true);
        }
        right.read_exact(&mut b[..read])?;
        if a[..read] != b[..read] {
            return Ok(false);
        }
    }
}

/// `<名前>.copying` に写してから本来の名前へ替える。前の回の `.copying` は上書きする。
fn copy_atomically(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut partial = to.as_os_str().to_owned();
    partial.push(".copying");
    let partial = PathBuf::from(partial);
    fs::copy(from, &partial)?;
    fs::rename(&partial, to)
}

/// DB の役割を作る（D7）。DB の管理者の役割 `ashiato`（D1）で入り、合言葉は環境変数で渡す（review R8）。
fn run_psql(
    layout: &layout::Layout,
    generated: &secrets::InstallSecrets,
    backup_password: &str,
    status_password: &str,
    port: u16,
    trace: bool,
) -> Result<(), String> {
    // DB の管理者の合言葉は、入るときの値（initdb の値）と別の新しい乱数に置き直し、どこにも控えない。
    // initdb の値が漏れても、役割を作った後は使えない（以後の管理は repair の一時の sspi で行う。review R76）
    let admin_after = secrets::new_admin_password();
    let admin_before = &generated.admin_password;
    for (database, admin_password, script) in [
        (
            "postgres",
            admin_before,
            commands::create_database_sql().as_bytes(),
        ),
        // 写しを取る役割。管理者の合言葉を置き直す前に流す（ST30 D25（仮））
        (
            "postgres",
            admin_before,
            backup_setup::role_sql().as_bytes(),
        ),
        (
            "ashiato",
            admin_before,
            include_bytes!("../../../tools/db-roles.sql").as_slice(),
        ),
        // サーバの役割の権限にも触れるので、上の後に流す。管理者の合言葉は、もう置き直した値
        ("ashiato", &admin_after, status_role::role_sql().as_bytes()),
    ] {
        let command = commands::psql_command(layout, "127.0.0.1", port, database);
        let mut child = backup_setup::with_role_password_env(&command, backup_password)
            .env("PGPASSWORD", admin_password)
            .env(status_role::PASSWORD_ENV, status_password)
            .env("ADMIN_PW", &admin_after)
            .env("OWNER_PW", &generated.owner_password)
            .env("APP_PW", &generated.app_password)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| format!("同梱 psql を起こせない: {error}"))?;
        child
            .stdin
            .take()
            .ok_or_else(|| "psql の入力を開けない".to_owned())?
            .write_all(script)
            .map_err(|error| format!("DB 役割 SQL を渡せない: {error}"))?;
        let output = child
            .wait_with_output()
            .map_err(|error| format!("psql が終わらない: {error}"))?;
        if !output.status.success() {
            return Err(format!(
                "DB の役割を作れない ({database}): {}",
                output_tail(&output)
            ));
        }
        if trace {
            terminal_line(&format!("result=ok {} <stdin>", command.line()), false);
        }
    }
    Ok(())
}

fn run_migrate(
    layout: &layout::Layout,
    generated: &secrets::InstallSecrets,
    trace: bool,
) -> Result<(), String> {
    run_migrate_with_backup(layout, generated, trace, None)
}

fn run_migrate_with_backup(
    layout: &layout::Layout,
    generated: &secrets::InstallSecrets,
    trace: bool,
    backup_dir: Option<&Path>,
) -> Result<(), String> {
    let settings = generated.settings_json(layout, "", "", "");
    let command = commands::migrate_command(
        &commands::server_executable(layout),
        &generated.owner_url(layout),
        backup_dir.unwrap_or_else(|| {
            Path::new(settings["MIGRATE_BACKUP_DIR"].as_str().unwrap_or_default())
        }),
        Path::new(settings["PG_DUMP"].as_str().unwrap_or_default()),
    );
    let output = Command::new(&command.program)
        .args(&command.args)
        .envs(command.env.iter().map(|(key, value)| (key, value)))
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("ashiato-server migrate を起こせない: {error}"))?;
    if !output.status.success() {
        // The migration itself is the failure to report. A damaged recovery
        // marker must not replace it with a marker I/O error.
        let _ = write_migrate_exit_code(layout, output.status.code());
        // `error: kind=` is the first line for db_ahead and can be followed
        // by arbitrarily many unknown migration lines.  Persist it from the
        // complete machine-readable output, while keeping the short tail for
        // the human-facing error.
        let machine_output = format!(
            "{}{}",
            console::decode_child_output(&output.stdout),
            console::decode_child_output(&output.stderr)
        );
        // Failure to enrich the recovery marker must not hide the original
        // migration failure: rollback classification depends on that error.
        let _ = write_migrate_failure(layout, &machine_output);
        // migrate が端末に出すのは種別・版の名前・SQLSTATE の 1 行だけ（秘密を持たない）
        return Err(format!("移行に失敗した: {}", output_tail(&output)));
    }
    if trace {
        terminal_line(
            &format!(
                "result=ok {} migrate (env {})",
                command.program,
                command
                    .env
                    .iter()
                    .map(|(key, _)| key.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            false,
        );
    }
    Ok(())
}

fn write_migrate_failure(layout: &layout::Layout, output: &str) -> Result<(), String> {
    let path = update_stage_path(layout);
    let bytes = fs::read(&path).map_err(|error| format!("更新の印を読めない: {error}"))?;
    let mut value = serde_json::from_slice::<serde_json::Value>(&bytes)
        .map_err(|error| format!("更新の印を読めない: {error}"))?;
    let Some(line) = output.lines().find(|line| line.contains("error: kind=")) else {
        return Ok(());
    };
    for field in ["kind", "version", "sqlstate"] {
        if let Some(part) = line
            .split_whitespace()
            .find_map(|part| part.strip_prefix(&format!("{field}=")))
        {
            value[format!("migrate_{field}")] = serde_json::Value::String(part.to_owned());
        }
    }
    write_update_stage_value(&path, &value)
}

fn update_stage_path(layout: &layout::Layout) -> PathBuf {
    PathBuf::from(layout.state_dir)
        .join("update")
        .join("state.json")
}

/// 更新の印は、読まれる本体を直接上書きせず、同じフォルダの書きかけから置き換える。
/// 途中で止まっても次の起動が前の完全な JSON を読めるようにする。
fn write_update_stage_value(path: &Path, value: &serde_json::Value) -> Result<(), String> {
    let temporary = path.with_extension("json.writing");
    fs::write(
        &temporary,
        serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("更新の印を書けない: {error}"))?;
    fs::rename(&temporary, path).map_err(|error| format!("更新の印を置けない: {error}"))
}

fn write_update_stage(
    layout: &layout::Layout,
    run_id: &str,
    from_version: &str,
    to_version: &str,
    stage: &str,
    backup_dir: &Path,
) -> Result<(), String> {
    let path = update_stage_path(layout);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("更新の印を作れない: {error}"))?;
    }
    let mut value = serde_json::json!({
        "run_id": run_id,
        "from_version": from_version,
        "to_version": to_version,
        "backup_dir": backup_dir,
        "stage": stage,
    });
    if let Ok(previous) = fs::read(&path).and_then(|bytes| {
        serde_json::from_slice::<serde_json::Value>(&bytes).map_err(std::io::Error::other)
    }) {
        carry_update_stage_fields(&previous, &mut value);
    }
    write_update_stage_value(&path, &value)
}

/// 段を書き直しても失ってはいけない印。段の名前と一緒に書き直す 5 つ（run_id など）の外にある。
/// - 移行の失敗の詳細: 再開した戻しが起動の失敗と取り違えないため
/// - `program_moved`: 段 `moved` の戻しが、program に残るものを前の版か新しい版か区別するため（R64・R65）
const CARRIED_UPDATE_STAGE_KEYS: [&str; 9] = [
    "migrate_exit_code",
    "migrate_kind",
    "migrate_version",
    "migrate_sqlstate",
    "restore_database",
    "history_recorded",
    "outcome_result",
    "outcome_reason",
    "program_moved",
];

fn carry_update_stage_fields(previous: &serde_json::Value, value: &mut serde_json::Value) {
    for key in CARRIED_UPDATE_STAGE_KEYS {
        if !previous[key].is_null() {
            value[key] = previous[key].clone();
        }
    }
}

fn write_migrate_exit_code(layout: &layout::Layout, code: Option<i32>) -> Result<(), String> {
    let path = update_stage_path(layout);
    let bytes = fs::read(&path).map_err(|error| format!("更新の印を読めない: {error}"))?;
    let mut value = serde_json::from_slice::<serde_json::Value>(&bytes)
        .map_err(|error| format!("更新の印を読めない: {error}"))?;
    value["migrate_exit_code"] = code.map_or(serde_json::Value::Null, serde_json::Value::from);
    write_update_stage_value(&path, &value)
}

fn installed_version(layout: &layout::Layout) -> Result<String, String> {
    let output = Command::new(commands::server_executable(layout))
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("入っている版を読めない: {error}"))?;
    // Rust の子は窓のコード頁に依らず UTF-8 で書く。読みは UTF-8 を先に見る（D8。review/code.md R63）
    if !output.status.success() {
        // ST57 以前の server は --version を「知らない引数」として
        // 断る。それ以外の故障は更新を続けず、本人へ返す。
        let stderr = console::decode_tail_output(&output.stderr);
        if is_legacy_version_rejection(&stderr) {
            // 「アプリと機能」の版（ST55 から登録）を先に読む。読めない回だけ互換の値 0.0.0
            // （系統を問わず更新へ進む。値は窓・記録に出るので、読めるなら本当の版を使う。review/code.md R59）
            return Ok(registered_display_version().unwrap_or_else(|| "0.0.0".into()));
        }
        return Err(format!("入っている版を読めない: {}", output_tail(&output)));
    }
    console::decode_tail_output(&output.stdout)
        .split_whitespace()
        .find(|word| word.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .map(ToOwned::to_owned)
        .ok_or_else(|| "入っている版を読めない".into())
}

/// 「アプリと機能」に登録した版（`DisplayVersion`）。版番号の形でなければ `None`。
fn registered_display_version() -> Option<String> {
    let output = Command::new("reg.exe")
        .args([
            "query",
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\ashiato",
            "/v",
            "DisplayVersion",
        ])
        .stdin(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    display_version_from_reg_output(&console::decode_child_output(&output.stdout))
}

fn display_version_from_reg_output(output: &str) -> Option<String> {
    reg_query_value(output, "DisplayVersion")
        // 版番号の形（比べられる版）だけを受ける
        .filter(|version| ashiato_update_check::update_available(version, Some(version)).is_ok())
}

fn is_legacy_version_rejection(stderr: &str) -> bool {
    stderr.contains("知らない引数: --version（使えるのは migrate だけ）")
}

fn update_install(
    layout: &layout::Layout,
    installed: &str,
    identity: &Identity,
    trace: bool,
) -> Result<(), String> {
    // D5: 同梱の PostgreSQL の大きい版が入っている DB と違えば、印を書く前に止まる（何も替えない）
    if !bundled_pg_major_matches(layout)? {
        let reason = update_plan::Reason::kind(
            update_plan::ReasonKind::PgMajorMismatch,
            env!("ASHIATO_VERSION"),
            None,
        );
        terminal_line(
            &format!(
                "更新 {} は入りませんでした（{}）。{} のまま動いています",
                env!("ASHIATO_VERSION"),
                reason.description(),
                installed,
            ),
            true,
        );
        append_outcome(
            layout,
            "not_applied",
            env!("ASHIATO_VERSION"),
            installed,
            Some(reason),
        );
        return Err("同梱の PostgreSQL の大きい版が違うため、更新を止めました".into());
    }
    // 移行の前の退避を書く前に閉じる（前の版の退避は、本人が読める形で残っている。issue #627）
    close_content(layout, trace)?;
    with_temporary_write(layout, trace, || {
        update_install_with_rollback(layout, installed, identity, trace)
    })
}

/// 更新を試し、落ちたら印の段に応じて戻す（一時の書きは呼び手が持つ）。
fn update_install_with_rollback(
    layout: &layout::Layout,
    installed: &str,
    identity: &Identity,
    trace: bool,
) -> Result<(), String> {
    let result = update_install_attempt(layout, installed, identity, trace);
    if let Err(error) = result {
        if update_stage_path(layout).exists() {
            let migrate_state = read_update_state(layout).ok();
            let listening = migrate_state
                .as_ref()
                .and_then(|state| state["stage"].as_str())
                == Some("listening");
            let (result, reason) = update_failure_reason(&error, installed, migrate_state.as_ref());
            if !listening {
                // 戻し（と、その再開）が更新の記録に書く結果。再開でも同じ分類を使う（R61）
                if let Err(mark_error) = set_update_stage_fields(
                    layout,
                    &[
                        ("outcome_result", result.into()),
                        (
                            "outcome_reason",
                            serde_json::json!({
                                "kind": reason.kind,
                                "failed_version": reason.failed_version,
                                "sqlstate": reason.sqlstate,
                            }),
                        ),
                    ],
                ) {
                    terminal_line(&format!("更新の印に結果を書けない: {mark_error}"), true);
                }
            }
            match rollback(layout, trace) {
                Ok(()) => {
                    // Once the replacement server is listening the rollback
                    // contract is to finish, never to claim a rollback.
                    if listening {
                        return Ok(());
                    }
                }
                Err(rollback_error) => {
                    let backup = migrate_state
                        .as_ref()
                        .and_then(|state| state["backup_dir"].as_str())
                        .unwrap_or_default()
                        .to_owned();
                    return Err(format!(
                        "{error}; 戻しにも失敗した: {rollback_error}。サーバは止めたままです。\
                         この回の退避: {backup}。ashiato-setup.exe rollback で戻しをやり直せます"
                    ));
                }
            }
            let notice = if result == "rolled_back"
                && reason.kind == update_plan::ReasonKind::ServerNotListening.as_str()
            {
                format!(
                    "更新 {} は待ち受けを開かなかったので、{} に戻しました（{}）",
                    env!("ASHIATO_VERSION"),
                    installed,
                    reason.description(),
                )
            } else if result == "rolled_back" {
                format!(
                    "更新 {} は移行が落ちたので、{} に戻しました（{}・{}）",
                    env!("ASHIATO_VERSION"),
                    installed,
                    reason.failed_version,
                    reason.description(),
                )
            } else {
                format!(
                    "更新 {} は入りませんでした（{}）。{} のまま動いています",
                    env!("ASHIATO_VERSION"),
                    reason.description(),
                    installed,
                )
            };
            terminal_line(&notice, true);
        }
        return Err(error);
    }
    Ok(())
}

/// 組み立ての大きい版（`tools/release/pgsql.lock`。試験の組み立ては `ASHIATO_SETUP_TEST_PG_MAJOR`
/// で替えられる）と、入っている DB の置き場の `PG_VERSION` を比べる（D5）。
fn bundled_pg_major_matches(layout: &layout::Layout) -> Result<bool, String> {
    let bundled = test_hook!("PG_MAJOR").unwrap_or_else(|| env!("ASHIATO_PG_MAJOR").to_owned());
    let bundled: u32 = bundled
        .trim()
        .parse()
        .map_err(|_| format!("組み立ての PostgreSQL の大きい版が数でない: {bundled}"))?;
    let installed = fs::read_to_string(PathBuf::from(layout.db_dir).join("PG_VERSION"))
        .map_err(|e| format!("入っている DB の PG_VERSION を読めない: {e}"))?;
    Ok(update_plan::pg_major_matches(&installed, bundled))
}

fn update_failure_reason(
    error: &str,
    failed_version: &str,
    migrate_state: Option<&serde_json::Value>,
) -> (&'static str, update_plan::Reason) {
    // `migrate` emits a deliberately small machine-readable line.  Prefer it
    // to matching translated diagnostics: the latter must never decide what
    // is persisted in outcomes.jsonl or presented by the UI.
    let state_line = migrate_state.and_then(|state| {
        state["migrate_kind"].as_str().map(|kind| {
            format!(
                "error: kind={kind} version={} sqlstate={}",
                state["migrate_version"].as_str().unwrap_or(failed_version),
                state["migrate_sqlstate"].as_str().unwrap_or_default(),
            )
        })
    });
    if let Some(line) = state_line
        .as_deref()
        .or_else(|| error.lines().find(|line| line.contains("error: kind=")))
    {
        let field = |name: &str| {
            line.split_whitespace()
                .find_map(|part| part.strip_prefix(&format!("{name}=")))
        };
        let kind = field("kind").unwrap_or_default();
        let failure = match kind {
            "db_ahead" => Some(("not_applied", update_plan::ReasonKind::DbAhead)),
            "ledger_unreadable" => Some(("not_applied", update_plan::ReasonKind::LedgerUnreadable)),
            "channel_mismatch" => Some(("not_applied", update_plan::ReasonKind::ChannelMismatch)),
            "migrate_failed" | "migrate_grants_failed" | "migrate_db_failed" => {
                Some(("rolled_back", update_plan::ReasonKind::Aborted))
            }
            _ => None,
        };
        if let Some((result, reason_kind)) = failure {
            return (
                result,
                update_plan::Reason::kind(
                    reason_kind,
                    field("version").unwrap_or(failed_version),
                    field("sqlstate"),
                ),
            );
        }
    }
    let (kind, result) = if error.contains("移行の段で停止しました") {
        (update_plan::ReasonKind::Aborted, "not_applied")
    } else if error.contains("サーバが起きない") {
        (update_plan::ReasonKind::ServerNotListening, "rolled_back")
    } else if error.contains("退避") {
        (update_plan::ReasonKind::BackupFailed, "not_applied")
    } else {
        (update_plan::ReasonKind::Aborted, "rolled_back")
    };
    (
        result,
        update_plan::Reason::kind(kind, failed_version, None),
    )
}

/// 試験の組み立てだけ: 電源が落ちたのと同じく、戻さずにその場で終わる（`ASHIATO_SETUP_TEST_CRASH_AT`）。
/// `STOP_AT` は誤りを返して自動の戻しを通るので、「途中で止まった印が残る」形はこれで作る（review/code.md R58）。
fn test_crash_at(stage: &str) {
    if test_hook!("CRASH_AT").as_deref() == Some(stage) {
        terminal_line(&format!("試験の差し込みで段 {stage} で止まりました"), true);
        std::process::exit(70);
    }
}

/// 試験の組み立てだけ: 段で止まって待つ（`ASHIATO_SETUP_TEST_PAUSE_AT`）。`update\paused` を置き、
/// `update\resume` が置かれるまで（最長 300 秒）待ってから続ける。待っている間の状態を外から見る。
fn test_pause_at(layout: &layout::Layout, stage: &str) {
    if test_hook!("PAUSE_AT").as_deref() != Some(stage) {
        return;
    }
    let update = PathBuf::from(layout.state_dir).join("update");
    let _ = fs::write(update.join("paused"), stage);
    let deadline = Instant::now() + Duration::from_secs(300);
    while Instant::now() < deadline && !update.join("resume").exists() {
        std::thread::sleep(Duration::from_millis(500));
    }
    let _ = fs::remove_file(update.join("paused"));
    let _ = fs::remove_file(update.join("resume"));
}

fn update_install_attempt(
    layout: &layout::Layout,
    installed: &str,
    identity: &Identity,
    trace: bool,
) -> Result<(), String> {
    let run_id = update_plan::update_run_id(SystemTime::now(), std::process::id());
    let update_root = PathBuf::from(layout.state_dir).join("update");
    let backup = PathBuf::from(layout.state_dir)
        .join("backups")
        .join("pre-migrate")
        .join(&run_id);
    fs::create_dir_all(&backup).map_err(|error| format!("移行の退避を作れない: {error}"))?;
    fs::create_dir_all(&update_root).map_err(|error| format!("更新の置き場を作れない: {error}"))?;
    run(&commands::update_directory_acl_command(layout), trace)?;
    remove_updater_from_update_directory(layout, trace)?;
    write_update_stage(
        layout,
        &run_id,
        installed,
        env!("ASHIATO_VERSION"),
        "started",
        &backup,
    )?;
    run(
        &commands::stop_service_and_wait_command(layout.server_service),
        trace,
    )?;
    run(
        &update_plan::service_update_command(layout.server_service, "disabled"),
        trace,
    )?;
    run(
        &commands::stop_service_and_wait_command(layout.updater_service),
        trace,
    )?;
    run(
        &update_plan::service_update_command(layout.updater_service, "disabled"),
        trace,
    )?;
    write_update_stage(
        layout,
        &run_id,
        installed,
        env!("ASHIATO_VERSION"),
        "stopped",
        &backup,
    )?;
    run(
        &commands::stop_service_and_wait_command(layout.db_service),
        trace,
    )?;
    let program = PathBuf::from(layout.program_dir);
    let previous = program.join("previous");
    if previous.exists() {
        fs::remove_dir_all(&previous).map_err(|error| format!("前の版を消せない: {error}"))?;
    }
    fs::create_dir_all(&program).map_err(|error| error.to_string())?;
    fs::create_dir_all(&previous).map_err(|error| error.to_string())?;
    // Moving is not atomic.  Persist the recovery stage before the first
    // rename so an interrupted or partial move is restored, not restarted.
    write_update_stage(
        layout,
        &run_id,
        installed,
        env!("ASHIATO_VERSION"),
        "moved",
        &backup,
    )?;
    for entry in fs::read_dir(&program)
        .map_err(|error| error.to_string())?
        .flatten()
    {
        if entry.file_name() != "previous" && entry.file_name() != "failed" {
            fs::rename(entry.path(), previous.join(entry.file_name()))
                .map_err(|error| format!("前の版を退けられない: {error}"))?;
        }
    }
    // The old version is now entirely in previous\.  Until this field is
    // written, a rollback from `moved` must treat files left in program\ as
    // the old version (not move them to failed\, which is deleted).
    set_update_stage_fields(layout, &[("program_moved", true.into())])?;
    copy_program_files(layout, trace)?;
    // The directory exchange is now durable.  A retry must restore the DB,
    // not try to exchange program files a second time.
    write_update_stage(
        layout,
        &run_id,
        installed,
        env!("ASHIATO_VERSION"),
        "program_swapped",
        &backup,
    )?;
    run(
        &update_plan::service_start_command(layout.db_service),
        trace,
    )?;
    // `sc.exe start` は起動の途中（START_PENDING）で返る。起動の途中の PostgreSQL は接続を断るので、
    // 受け付けるまで待ってから移行に入る（待たずに入った移行が os error 10054 で落ち、
    // 注入した失敗でない理由で戻しに入った。CI run 44063388316）
    if !wait_for_database(layout, layout.db_port, Duration::from_secs(120)) {
        return Err("PostgreSQL が起動しない".into());
    }
    write_update_stage(
        layout,
        &run_id,
        installed,
        env!("ASHIATO_VERSION"),
        "replaced",
        &backup,
    )?;
    let settings = read_settings(&commands::settings_path(layout))?;
    let owner = read_settings(&commands::owner_settings_path(layout))?;
    let generated =
        secrets::InstallSecrets::from_settings(&settings, &owner, secrets::new_admin_password())?;
    write_update_stage(
        layout,
        &run_id,
        installed,
        env!("ASHIATO_VERSION"),
        "migrating",
        &backup,
    )?;
    test_pause_at(layout, "migrating");
    test_crash_at("migrating");
    if test_hook!("STOP_AT").as_deref() == Some("migrating") {
        return Err("更新を移行の段で停止しました".into());
    }
    run_migrate_with_backup(layout, &generated, trace, Some(&backup))?;
    // 取ったばかりの退避は走らせた管理者の持ち物なので、次の段へ進む前に置き場ごと閉じる（issue #627）
    ensure_backup_sets(layout, trace)?;
    test_crash_at("after-migrate");
    if test_hook!("STOP_AT").as_deref() == Some("after-migrate") {
        return Err("更新を移行後の段で停止しました".into());
    }
    write_update_stage(
        layout,
        &run_id,
        installed,
        env!("ASHIATO_VERSION"),
        "starting",
        &backup,
    )?;
    // 移行の後・新しい版のサーバを起こす前に、変更の要約の設定と写しの役割を整える（ST30 D25（仮））。
    // 落ちたら移行の失敗と同じく前の版へ戻る。名前を表せないときは D56 のとおり戻さず続ける
    let owner_sid =
        state::owner_sid_for_rerun(settings["ASHIATO_OWNER_SID"].as_str(), &identity.owner);
    configure_backup_database(layout, &identity.invoking, owner_sid, trace)?;
    close_content(layout, trace)?;
    run_all(
        &update_plan::start_disabled_service_commands(layout.server_service),
        trace,
    )?;
    if !wait_for_port(layout.server_port, Duration::from_secs(180)) {
        return Err("新しい版のサーバが起きない".into());
    }
    write_update_stage(
        layout,
        &run_id,
        installed,
        env!("ASHIATO_VERSION"),
        "listening",
        &backup,
    )?;
    test_crash_at("after-listen");
    if test_hook!("STOP_AT").as_deref() == Some("after-listen") {
        return Err("更新を待ち受け後の段で停止しました".into());
    }
    run_all(
        &commands::uninstall_registration_commands(layout, env!("ASHIATO_VERSION")),
        trace,
    )?;
    let pending = update_root.join("history-pending.jsonl");
    let record =
        commands::update_history_replay_command(&commands::server_executable(layout), &pending);
    let settings = read_settings(&commands::settings_path(layout))?;
    let owner = read_settings(&commands::owner_settings_path(layout))?;
    let generated =
        secrets::InstallSecrets::from_settings(&settings, &owner, secrets::new_admin_password())?;
    run_with_env(
        &record,
        trace,
        [("DATABASE_OWNER_URL", generated.owner_url(layout))],
    )?;
    retain_update_artifacts(layout, &run_id, trace)?;
    cleanup_failed_databases(layout, &generated.owner_password, trace)?;
    let failed = PathBuf::from(layout.program_dir).join("failed");
    if failed.exists() {
        fs::remove_dir_all(failed).map_err(|e| format!("失敗した版を消せない: {e}"))?;
    }
    append_outcome(layout, "applied", env!("ASHIATO_VERSION"), installed, None);
    run_all(
        &[update_plan::service_update_command(
            layout.server_service,
            "auto",
        )],
        trace,
    )?;
    start_enabled_update_check(layout, trace)?;
    fs::remove_file(update_stage_path(layout))
        .map_err(|error| format!("更新の印を消せない: {error}"))?;
    Ok(())
}

fn read_update_state(layout: &layout::Layout) -> Result<serde_json::Value, String> {
    serde_json::from_slice(
        &fs::read(update_stage_path(layout)).map_err(|e| format!("更新の印を読めない: {e}"))?,
    )
    .map_err(|e| format!("更新の印を読めない: {e}"))
}

/// 印の段は変えずに値を足す（戻しの判断・結果・履歴を書いた印。再開で決め直さない）。
fn set_update_stage_fields(
    layout: &layout::Layout,
    fields: &[(&str, serde_json::Value)],
) -> Result<(), String> {
    let mut value = read_update_state(layout)?;
    for (key, field) in fields {
        value[*key] = field.clone();
    }
    write_update_stage_value(&update_stage_path(layout), &value)
}

fn rollback(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    if !update_stage_path(layout).exists() {
        return Err("戻すものはありません".into());
    }
    // 前の版の更新が途中で止まった退避も、ここから読めるようにする（issue #627）
    close_content_or_warn(layout, trace);
    let state = read_update_state(layout)?;
    let stage = state["stage"].as_str().unwrap_or_default().to_owned();
    let stage_kind =
        update_plan::update_stage(&stage).ok_or_else(|| format!("未知の更新段です: {stage}"))?;
    let backup_dir = PathBuf::from(
        state["backup_dir"]
            .as_str()
            .ok_or("更新の印に退避の場所が無い")?,
    );
    let exit_code = state["migrate_exit_code"].as_i64().unwrap_or(1) as i32;
    let recovery =
        update_plan::recovery_plan(stage_kind, exit_code, classify_update_backup(&backup_dir));
    match recovery.steps() {
        [update_plan::RecoveryStep::Finish] => return finish_update(layout, trace),
        [update_plan::RecoveryStep::StartPrevious]
            if stage_kind == update_plan::UpdateStage::Restored =>
        {
            return finish_restored(layout, trace)
        }
        steps if !steps.contains(&update_plan::RecoveryStep::RestoreProgram) => {
            // `started` / `stopped`: プログラムも DB も替えていない。止めたサービスを起こし直すだけ。
            ensure_running(layout.db_service, trace)?;
            run(
                &update_plan::service_update_command(layout.server_service, "auto"),
                trace,
            )?;
            ensure_running(layout.server_service, trace)?;
            start_enabled_update_check(layout, trace)?;
            append_outcome_from_state(layout, &state, false);
            return fs::remove_file(update_stage_path(layout))
                .map_err(|e| format!("更新の印を消せない: {e}"));
        }
        _ => {}
    }
    // DB を戻すかは最初に戻しに入った段で決め、印に残す。再開（段 `program_*`）は
    // 印の値を使い、段が変わったことで決め直さない（移行が通って待ち受けを開かなかった回の
    // 再開が、DB を戻さずに終わらないように）。
    let restore_db = match state["restore_database"].as_bool() {
        Some(value) => value,
        None => {
            let value = recovery.restore_database();
            set_update_stage_fields(layout, &[("restore_database", value.into())])?;
            value
        }
    };
    let previous_version = state["from_version"]
        .as_str()
        .ok_or("更新の印に前の版が無い")?;
    let program = PathBuf::from(layout.program_dir);
    if !program.join("previous").is_dir() {
        return Err("前の版の置き場が無いため戻せない".into());
    }
    run(
        &commands::stop_service_and_wait_command(layout.server_service),
        trace,
    )?;
    run(
        &update_plan::service_update_command(layout.server_service, "disabled"),
        trace,
    )?;
    run(
        &commands::stop_service_and_wait_command(layout.updater_service),
        trace,
    )?;
    run(
        &commands::stop_service_and_wait_command(layout.db_service),
        trace,
    )?;
    discard_stale_temporary_database(layout, trace)?;
    let run_id = state["run_id"].as_str().unwrap_or_default();
    let to_version = state["to_version"].as_str().unwrap_or_default();
    let move_finished = state["program_moved"].as_bool() == Some(true);
    restore_program_files(&program, &stage, move_finished, |next| {
        write_update_stage(
            layout,
            run_id,
            previous_version,
            to_version,
            next,
            &backup_dir,
        )
    })?;
    ensure_running(layout.db_service, trace)?;
    if !wait_for_database(layout, layout.db_port, Duration::from_secs(120)) {
        return Err("PostgreSQL が起動しない".into());
    }
    if restore_db {
        restore_database(layout, &backup_dir, trace)?;
    }
    write_update_stage(
        layout,
        run_id,
        previous_version,
        to_version,
        "restored",
        &backup_dir,
    )?;
    finish_restored(layout, trace)
}

/// 前の版をプログラムの置き場へ戻す（D20（仮））。段を 2 つに分け、各段の前に印を書く。
/// - `program_restoring`: program にある新しい版を `failed\` へ退ける。前の版はまだ全部
///   `previous\` にあるので、途中で落ちても同じ手順をやり直せる（program の残りは新しい版だけ）。
/// - `program_returning`: `previous\` の前の版を program へ戻す。program に新しい版は残って
///   いないので、再開は `previous\` の残りを移すだけ。前の版を `failed\` へ動かさない。
///
/// 段 `moved` で前の版を `previous\` へ移し終えていない回（`move_finished` が偽。更新の印の
/// `program_moved` が無い）は、program に残るのは前の版の未移動のファイルだけ（新しい版を
/// 置く前に止まった）。それを `failed\` へ動かすと `finish_restored` が消すので、退ける段を
/// 飛ばして `program_returning` から戻す（R18・R64）。
///
/// 既にある `failed\` は消さない。`program_restored` なら何もしない。
fn restore_program_files(
    program: &Path,
    stage: &str,
    move_finished: bool,
    mut mark: impl FnMut(&str) -> Result<(), String>,
) -> Result<(), String> {
    if stage == "program_restored" {
        return Ok(());
    }
    let previous = program.join("previous");
    let failed = program.join("failed");
    let returning = stage == "program_returning" || (stage == "moved" && !move_finished);
    if returning && stage != "program_returning" {
        mark("program_returning")?;
    }
    if !returning {
        if stage != "program_restoring" {
            mark("program_restoring")?;
        }
        fs::create_dir_all(&failed).map_err(|e| e.to_string())?;
        for entry in fs::read_dir(program).map_err(|e| e.to_string())?.flatten() {
            if entry.file_name() != "previous" && entry.file_name() != "failed" {
                fs::rename(entry.path(), failed.join(entry.file_name()))
                    .map_err(|e| format!("新しい版を退けられない: {e}"))?;
            }
        }
        mark("program_returning")?;
    }
    for entry in fs::read_dir(&previous)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        fs::rename(entry.path(), program.join(entry.file_name()))
            .map_err(|e| format!("前の版を戻せない: {e}"))?;
    }
    mark("program_restored")
}

fn classify_update_backup(path: &Path) -> update_plan::BackupState {
    let Ok(entries) = fs::read_dir(path) else {
        return update_plan::BackupState::None;
    };
    // 置き場の名前がこの回の run_id。計画の純粋な関数で「この回の取り終えた退避」を選ぶ（D2）。
    let run_id = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let entries: Vec<update_plan::BackupEntry> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".dump") {
                Some(update_plan::BackupEntry::completed(&run_id, &name))
            } else if name.ends_with(".dump.part") {
                Some(update_plan::BackupEntry::partial(&run_id, &name))
            } else {
                None
            }
        })
        .collect();
    update_plan::classify_backup_state(&run_id, &entries)
}

fn start_previous_services(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    run(
        &update_plan::service_update_command(layout.server_service, "auto"),
        trace,
    )?;
    ensure_running(layout.server_service, trace)?;
    start_enabled_update_check(layout, trace)?;
    Ok(())
}

/// 履歴を書く実行ファイル。新しい版（`failed\`）が `update-history` を知っている。
/// 無い回（退ける前に落ちた）は program の実行ファイルを使う。
fn rollback_history_server(layout: &layout::Layout) -> PathBuf {
    let failed = PathBuf::from(layout.program_dir)
        .join("failed")
        .join("ashiato-server.exe");
    if failed.exists() {
        failed
    } else {
        commands::server_executable(layout)
    }
}

/// 段 `restored` から終える。DB を戻した回だけ「戻した」を履歴に書き（書いたことを印に残し、
/// やり直しで 2 行にしない）、前の版を起こし、更新の記録に結果を足して印を消す。
fn finish_restored(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    let state = read_update_state(layout)?;
    if state["restore_database"].as_bool() == Some(true)
        && state["history_recorded"].as_bool() != Some(true)
    {
        let pending = PathBuf::from(layout.state_dir)
            .join("update")
            .join("history-pending.jsonl");
        let command = rollback_history_command_from_state(
            &rollback_history_server(layout),
            &pending,
            &state,
            state["from_version"].as_str().unwrap_or_default(),
        );
        let settings = read_settings(&commands::settings_path(layout))?;
        let owner = read_settings(&commands::owner_settings_path(layout))?;
        let generated = secrets::InstallSecrets::from_settings(
            &settings,
            &owner,
            secrets::new_admin_password(),
        )?;
        if record_rollback(&command, &generated.owner_url(layout), trace)? {
            terminal_line("更新の履歴を控えに書きました", false);
        }
        set_update_stage_fields(layout, &[("history_recorded", true.into())])?;
    }
    // 前の版に戻しても、中身のフォルダは閉じたままにする。前の版のサービスも同じ項目で動く。前の版の画面では、
    // 置き場を新しく選べないことがある（選んである置き場には取り続ける。issue #627）
    close_content_or_warn(layout, trace);
    start_previous_services(layout, trace)?;
    // Q10（FR-119）: 前の版が待ち受けを開いたら、落ちた DB（`ashiato_failed_*`）を直ちに消す。
    // 本人が消した記録を、本人に見えない写しに残さない。開かなければ残し、次に更新が通ったときに消す。
    let dropped = drop_failed_databases_once_listening(
        || wait_for_port(layout.server_port, Duration::from_secs(180)),
        || {
            let settings = read_settings(&commands::settings_path(layout))?;
            let owner = read_settings(&commands::owner_settings_path(layout))?;
            let generated = secrets::InstallSecrets::from_settings(
                &settings,
                &owner,
                secrets::new_admin_password(),
            )?;
            cleanup_failed_databases(layout, &generated.owner_password, trace)
        },
    )?;
    if !dropped {
        terminal_line(
            "前の版のサーバが待ち受けを開かないため、落ちた DB を残しました（次に更新が通ったときに消します）",
            false,
        );
    }
    let failed = PathBuf::from(layout.program_dir).join("failed");
    if failed.exists() {
        fs::remove_dir_all(failed).map_err(|e| format!("失敗した版を消せない: {e}"))?;
    }
    append_outcome_from_state(
        layout,
        &state,
        state["restore_database"].as_bool() == Some(true),
    );
    fs::remove_file(update_stage_path(layout)).map_err(|e| format!("更新の印を消せない: {e}"))
}

/// 戻した後、前の版のサーバが待ち受けを開いたときだけ落ちた DB を消す（Q10。design D23）。
/// 消したら真。待ち受けを開かなければ消さずに偽（落ちた DB は次に更新が通ったときに消える）。
fn drop_failed_databases_once_listening(
    listening: impl FnOnce() -> bool,
    drop: impl FnOnce() -> Result<(), String>,
) -> Result<bool, String> {
    if !listening() {
        return Ok(false);
    }
    drop()?;
    Ok(true)
}

/// 戻し終えた回の更新の記録の 1 行。結果と理由は、落ちたときに `update_install` が印に書いた
/// 分類を使う（再開でも「待ち受けを開かなかった」などを保つ）。分類が無い回（途中で止まった
/// 更新を走らせ直した）は、DB を戻したなら `rolled_back`、戻していなければ `not_applied`
/// で、理由は「移行が途中で終わった」。
fn outcome_from_state(
    state: &serde_json::Value,
    restored_db: bool,
) -> (String, update_plan::Reason) {
    let to_version = state["to_version"].as_str().unwrap_or_default();
    match state["outcome_result"].as_str() {
        Some(result) => (
            result.to_owned(),
            update_plan::Reason {
                kind: state["outcome_reason"]["kind"]
                    .as_str()
                    .unwrap_or(update_plan::ReasonKind::Aborted.as_str())
                    .to_owned(),
                failed_version: state["outcome_reason"]["failed_version"]
                    .as_str()
                    .unwrap_or(to_version)
                    .to_owned(),
                sqlstate: state["outcome_reason"]["sqlstate"]
                    .as_str()
                    .map(str::to_owned),
            },
        ),
        None => (
            if restored_db {
                "rolled_back"
            } else {
                "not_applied"
            }
            .to_owned(),
            update_plan::Reason::kind(update_plan::ReasonKind::Aborted, to_version, None),
        ),
    }
}

fn append_outcome_from_state(
    layout: &layout::Layout,
    state: &serde_json::Value,
    restored_db: bool,
) {
    let (result, reason) = outcome_from_state(state, restored_db);
    append_outcome(
        layout,
        &result,
        state["to_version"].as_str().unwrap_or_default(),
        state["from_version"].as_str().unwrap_or_default(),
        Some(reason),
    );
}

/// Reusing a persisted update stage must preserve a migration failure's
/// machine-readable details instead of reclassifying it as a startup failure.
fn rollback_history_command_from_state(
    failed_server: &Path,
    pending: &Path,
    state: &serde_json::Value,
    previous_version: &str,
) -> SetupCommand {
    commands::rollback_history_command(
        failed_server,
        pending,
        state["to_version"].as_str().unwrap_or_default(),
        previous_version,
        if state["migrate_exit_code"].as_i64() == Some(1) {
            "migration-failed"
        } else {
            "startup-failed"
        },
        state["migrate_version"].as_str(),
        state["migrate_sqlstate"].as_str(),
    )
}

fn run_with_env<const N: usize>(
    command: &SetupCommand,
    trace: bool,
    env: [(&'static str, String); N],
) -> Result<(), String> {
    let mut process = Command::new(&command.program);
    process.args(&command.args).stdin(Stdio::null());
    for (key, value) in env {
        process.env(key, value);
    }
    let output = process
        .output()
        .map_err(|error| format!("{} を起こせない: {error}", command.program))?;
    if !output.status.success() {
        return Err(format!(
            "{} が失敗した (終了コード {:?}): {}",
            command.line(),
            output.status.code(),
            output_tail(&output)
        ));
    }
    if trace {
        terminal_line(&format!("result=ok {}", command.line()), false);
    }
    Ok(())
}

fn record_rollback(command: &SetupCommand, owner_url: &str, trace: bool) -> Result<bool, String> {
    let role = postgres_url_role(owner_url).ok_or("表の所有者の接続に利用者名が無い")?;
    let output = Command::new(&command.program)
        .args(&command.args)
        .env("DATABASE_OWNER_URL", owner_url)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{} を起こせない: {error}", command.program))?;
    if output.status.code() == Some(update_plan::HISTORY_PENDING_WRITTEN) {
        if trace {
            terminal_line(
                &format!("role={role} result=pending {}", command.line()),
                false,
            );
        }
        return Ok(true);
    }
    if !output.status.success() {
        return Err(format!(
            "{} が失敗した (終了コード {:?}): {}",
            command.line(),
            output.status.code(),
            output_tail(&output)
        ));
    }
    if trace {
        terminal_line(&format!("role={role} result=ok {}", command.line()), false);
    }
    Ok(false)
}

/// `record-rollback` に渡した接続先そのものから利用者名を取り、trace で確認できるようにする。
/// 接続後に別の管理者で `current_user` を読むのではない。
fn postgres_url_role(url: &str) -> Option<&str> {
    url.strip_prefix("postgres://")?
        .split_once('@')?
        .0
        .split(':')
        .next()
        .filter(|role| !role.is_empty())
}

fn restore_database(layout: &layout::Layout, backup_dir: &Path, trace: bool) -> Result<(), String> {
    let dump = fs::read_dir(backup_dir)
        .map_err(|e| format!("移行の退避を読めない: {e}"))?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "dump"))
        .ok_or("移行の退避が無いため DB を戻せない")?;
    let settings = read_settings(&commands::settings_path(layout))?;
    let owner_settings = read_settings(&commands::owner_settings_path(layout))?;
    let generated = secrets::InstallSecrets::from_settings(
        &settings,
        &owner_settings,
        secrets::new_admin_password(),
    )?;
    let psql = commands::bundled_tool(layout, "psql.exe");
    let create = update_plan::rollback_psql_command(&psql, "127.0.0.1", layout.db_port);
    run_sql(
        &create,
        &generated.owner_password,
        "DROP DATABASE IF EXISTS ashiato_restore; CREATE DATABASE ashiato_restore;",
        trace,
    )?;
    let restore = update_plan::pg_restore_command(
        &commands::bundled_tool(layout, "pg_restore.exe"),
        &dump,
        layout.db_port,
    );
    run_with_env(
        &restore,
        trace,
        [("PGPASSWORD", generated.owner_password.clone())],
    )?;
    if test_hook!("STOP_AT").as_deref() == Some("restoring") {
        return Err("更新を戻しの段で停止しました".into());
    }
    let failed_name = format!(
        "ashiato_failed_{}",
        chrono::Utc::now().format("%Y%m%d%H%M%S")
    );
    run_sql(
        &create,
        &generated.owner_password,
        &database_swap_sql(&failed_name),
        trace,
    )
}

/// 落ちた DB を退けて戻した DB を元の名前にする 2 つの改名を、1 つの取引にする（D3）。
/// 2 つ目だけが落ちても 1 つ目は戻り、元の名前の DB が無くならない（`ON_ERROR_STOP=1`
/// で psql が止まり、取引は commit されない。review/code.md R56）。
fn database_swap_sql(failed_name: &str) -> String {
    format!(
        "BEGIN; ALTER DATABASE ashiato RENAME TO {failed_name}; \
         ALTER DATABASE ashiato_restore RENAME TO ashiato; COMMIT;"
    )
}

fn run_sql(command: &SetupCommand, password: &str, sql: &str, trace: bool) -> Result<(), String> {
    let mut child = Command::new(&command.program)
        .args(&command.args)
        .env("PGPASSWORD", password)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{} を起こせない: {e}", command.program))?;
    child
        .stdin
        .take()
        .ok_or("psql の入力を開けない")?
        .write_all(sql.as_bytes())
        .map_err(|e| e.to_string())?;
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "{} が失敗した (終了コード {:?}): {}",
            command.line(),
            output.status.code(),
            output_tail(&output)
        ));
    }
    if trace {
        terminal_line(
            &format!("role=ashiato_owner result=ok {} <stdin>", command.line()),
            false,
        );
    }
    Ok(())
}

fn finish_update(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    let state: serde_json::Value = serde_json::from_slice(
        &fs::read(update_stage_path(layout)).map_err(|e| format!("更新の印を読めない: {e}"))?,
    )
    .map_err(|e| format!("更新の印を読めない: {e}"))?;
    let run_id = state["run_id"].as_str().unwrap_or_default();
    let pending = PathBuf::from(layout.state_dir)
        .join("update")
        .join("history-pending.jsonl");
    let settings = read_settings(&commands::settings_path(layout))?;
    let owner = read_settings(&commands::owner_settings_path(layout))?;
    let generated =
        secrets::InstallSecrets::from_settings(&settings, &owner, secrets::new_admin_password())?;
    let replay =
        commands::update_history_replay_command(&commands::server_executable(layout), &pending);
    run_with_env(
        &replay,
        trace,
        [("DATABASE_OWNER_URL", generated.owner_url(layout))],
    )?;
    retain_update_artifacts(layout, run_id, trace)?;
    cleanup_failed_databases(layout, &generated.owner_password, trace)?;
    run(
        &update_plan::service_update_command(layout.server_service, "auto"),
        trace,
    )?;
    start_enabled_update_check(layout, trace)?;
    append_outcome(
        layout,
        "applied",
        state["to_version"].as_str().unwrap_or_default(),
        state["from_version"].as_str().unwrap_or_default(),
        None,
    );
    let failed = PathBuf::from(layout.program_dir).join("failed");
    if failed.exists() {
        fs::remove_dir_all(failed).map_err(|e| format!("失敗した版を消せない: {e}"))?;
    }
    fs::remove_file(update_stage_path(layout)).map_err(|e| e.to_string())
}

/// 更新が通った後、移行の前の退避をこの回の取り終えた 1 つだけにする（D23（仮））。
/// 何を残し何を消すかは計画の純粋な関数（`retain_backups`）が決める。
fn retain_update_artifacts(
    layout: &layout::Layout,
    current_run: &str,
    _trace: bool,
) -> Result<(), String> {
    let root = PathBuf::from(layout.state_dir)
        .join("backups")
        .join("pre-migrate");
    let mut entries = Vec::new();
    let mut run_dirs = Vec::new();
    for entry in fs::read_dir(&root).map_err(|e| e.to_string())?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.path().is_dir() {
            for file in fs::read_dir(entry.path())
                .map_err(|e| e.to_string())?
                .flatten()
            {
                let file_name = file.file_name().to_string_lossy().into_owned();
                entries.push(if file_name.ends_with(".dump") {
                    update_plan::BackupEntry::completed(&name, &file_name)
                } else {
                    update_plan::BackupEntry::partial(&name, &file_name)
                });
            }
            run_dirs.push(name);
        } else {
            entries.push(update_plan::BackupEntry::direct(&name));
        }
    }
    let retention = update_plan::retain_backups(current_run, &entries);
    for relative in &retention.remove {
        let _ = fs::remove_file(root.join(relative));
    }
    // 中身を消した前の回の置き場を片付ける（この回の置き場は残す）
    for run_dir in run_dirs.iter().filter(|name| name.as_str() != current_run) {
        let _ = fs::remove_dir(root.join(run_dir));
    }
    Ok(())
}

fn cleanup_failed_databases(
    layout: &layout::Layout,
    password: &str,
    trace: bool,
) -> Result<(), String> {
    let query = update_plan::rollback_psql_command(
        &commands::bundled_tool(layout, "psql.exe"),
        "127.0.0.1",
        layout.db_port,
    );
    let mut command = query;
    command.args.extend([
        "-At".into(),
        "-c".into(),
        "SELECT datname FROM pg_database WHERE datname LIKE 'ashiato_failed_%'".into(),
    ]);
    let output = Command::new(&command.program)
        .args(&command.args)
        .env("PGPASSWORD", password)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("落ちた DB の一覧を読めない: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "落ちた DB の一覧を読めない: {}",
            output_tail(&output)
        ));
    }
    for name in console::decode_child_output(&output.stdout)
        .lines()
        .filter(|name| name.starts_with("ashiato_failed_") && name.len() > "ashiato_failed_".len())
    {
        run_sql(
            &update_plan::rollback_psql_command(
                &commands::bundled_tool(layout, "psql.exe"),
                "127.0.0.1",
                layout.db_port,
            ),
            password,
            &format!("DROP DATABASE IF EXISTS \"{name}\";"),
            trace,
        )?;
    }
    Ok(())
}

fn append_outcome(
    layout: &layout::Layout,
    result: &str,
    to_version: &str,
    from_version: &str,
    reason: Option<update_plan::Reason>,
) {
    let path = PathBuf::from(layout.state_dir)
        .join("update")
        .join("outcomes.jsonl");
    let line = update_plan::history_line(
        &chrono::Utc::now().to_rfc3339(),
        result,
        to_version,
        from_version,
        reason,
    );
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}

fn install_guard_markers(
    layout: &layout::Layout,
    profile: &str,
) -> install_guard::InstalledMarkers {
    install_guard::InstalledMarkers {
        server_settings: present(&commands::settings_path(layout)),
        owner_settings: present(&commands::owner_settings_path(layout)),
        pg_version: present(&PathBuf::from(layout.db_dir).join("PG_VERSION")),
        server_executable: present(&commands::server_executable(layout)),
        collector_directory: PathBuf::from(profile)
            .join("AppData")
            .join("Local")
            .join("ashiato")
            .join("collector")
            .is_dir(),
    }
}

fn executable_sha256(path: &Path) -> Result<String, String> {
    let bytes =
        fs::read(path).map_err(|error| format!("{} を読めない: {error}", path.display()))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn verify_install_label(
    layout: &layout::Layout,
    profile: &str,
    downloads: &str,
    command: &str,
) -> Result<Option<PathBuf>, String> {
    let version = env!("ASHIATO_VERSION");
    if !install_guard::should_check(command, version, install_guard_markers(layout, profile)) {
        // 正式版の系統が何も入っていない PC（初めてのインストール）は確かめずに進む（D5）。それでも横かダウンロードに
        // 通る署名ファイルがあれば、入れ終えた後にプログラムの置き場へ並べる。置かないと、後でプログラムの置き場の
        // ashiato-setup.exe から走らせた入れ直し・repair が「署名ファイルが無い」で断られる（review/code.md R40）。
        // 無い・通らないときは今までどおり何も置かずに進む（初めての PC では断らない）
        if install_guard::places_label_on_fresh_install(command, version) {
            return Ok(find_verified_label(downloads, version).ok());
        }
        return Ok(None);
    }
    find_verified_label(downloads, version).map(Some)
}

/// インストーラと同じフォルダ → 呼んだ人のダウンロードの順に自分の番号の署名ファイルを探し、
/// 3 つの実行ファイルの SHA-256 と組み込みの鍵で確かめる（D5）。断るときは D5 の形の文言を返す。
fn find_verified_label(downloads: &str, version: &str) -> Result<PathBuf, String> {
    let source = std::env::current_exe()
        .map_err(|error| format!("インストーラの場所を読めない: {error}"))?
        .parent()
        .map(Path::to_path_buf)
        .ok_or("インストーラの置き場を読めない")?;
    let candidates = install_guard::signature_candidates(&source, Path::new(downloads), version);
    let signature = candidates
        .iter()
        .find(|path| path.is_file())
        .cloned()
        .ok_or_else(|| {
            install_guard::refusal_message(
                version,
                &format!(
                    "署名ファイルが無い（{}）。配布元から zip と一緒に {} を落としてください",
                    install_guard::signature_name(version),
                    install_guard::signature_name(version),
                ),
            )
        })?;
    let signature_bytes = fs::read(&signature).map_err(|error| {
        install_guard::refusal_message(version, &format!("署名ファイルを読めない: {error}"))
    })?;
    for name in [
        "ashiato-setup.exe",
        "ashiato-server.exe",
        "ashiato-updater.exe",
    ] {
        // 読めないときも D5 の形（版・定型文・理由）で断る（review/code.md R25）
        let digest = executable_sha256(&source.join(name))
            .map_err(|error| install_guard::refusal_message(version, &error))?;
        if let Err(error) =
            label_keys::verify_label_signature(&signature_bytes, version, name, &digest)
        {
            return Err(install_guard::refusal_message(
                version,
                &format!("合わない（{name}: {error}）"),
            ));
        }
    }
    Ok(signature)
}

fn install_label_after_success(
    signature: Option<&Path>,
    layout: &layout::Layout,
) -> Result<(), String> {
    let Some(signature) = signature else {
        return Ok(());
    };
    let target = PathBuf::from(layout.program_dir)
        .join(install_guard::signature_name(env!("ASHIATO_VERSION")));
    copy_atomically(signature, &target)
        .map_err(|error| format!("署名ファイルをプログラムの置き場へ置けない: {error}"))
}

/// インストールの段（D10・D29（仮））。各段は「既にあるか」を見て、あれば触らない。
fn install(
    layout: &layout::Layout,
    identity: &Identity,
    profile: &str,
    downloads: &str,
    trace: bool,
    setup_updater: bool,
    command: &str,
) -> Result<(), String> {
    let signature = verify_install_label(layout, profile, downloads, command)?;
    ensure_ports_available(layout)?;
    let state_root = PathBuf::from(layout.state_dir);
    if update_stage_path(layout).exists() {
        let stage: serde_json::Value = serde_json::from_slice(
            &fs::read(update_stage_path(layout)).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        with_temporary_write(layout, trace, || {
            if stage["stage"].as_str() == Some("listening") {
                finish_update(layout, trace)
            } else {
                rollback(layout, trace)
            }
        })?;
    }
    let settings_dir = state_root.join("settings");
    let settings_path = commands::settings_path(layout);
    let owner_settings_path = commands::owner_settings_path(layout);
    let db_dir = PathBuf::from(layout.db_dir);
    let database_exists = present(&db_dir.join("PG_VERSION"));
    let db_service_exists = service_exists(layout.db_service);
    let server_service_exists = service_exists(layout.server_service);
    // 設定は `server.json` と表の所有者の `owner.json` の 2 つが揃って「ある」（片方だけなら秘密が欠けている。D4）
    let settings_exists = present(&settings_path) && present(&owner_settings_path);
    let fresh = !settings_exists;
    // 消した後の入れ直し（状態は残り、プログラムは無い）は比べる版が無い。更新ではなく、
    // 前の記録の上で続けるいつものインストールに進む（ST55 の Scenario「消した後に入れ直すと、前の記録の上で続く」）
    if !fresh && present(&commands::server_executable(layout)) {
        let installed = installed_version(layout)?;
        match update_plan::version_action(&installed, env!("ASHIATO_VERSION")) {
            VersionAction::Update => {
                let result = update_install(layout, &installed, identity, trace);
                if result.is_ok() {
                    install_label_after_success(signature.as_deref(), layout)?;
                }
                return result;
            }
            VersionAction::LeaveAlone => {
                return Err(commands::program_version_mismatch_message(&installed));
            }
            VersionAction::Rerun => {}
        }
    }
    // DB があるのに設定が無ければ、何も書かずに止まる（(2) より前に判定する。D10）
    let verifier_present = settings_exists
        && read_settings_unprivileged(&settings_path).is_some_and(|settings| {
            !settings["WEB_PASSWORD_VERIFIER"]
                .as_str()
                .unwrap_or_default()
                .is_empty()
        });
    let decision = state::decide_install(state::InstallState {
        settings: settings_exists,
        database: database_exists,
        verifier: verifier_present,
        services: db_service_exists && server_service_exists,
    });
    if decision == state::InstallDecision::RepairRequired {
        return Err(state::repair_message(&state_root));
    }
    if trace {
        terminal_line(&format!("phase={decision:?}"), false);
    }

    // (1) 置き場と ACL。初めて作るときだけ、中の置き場を作ってから継承を切り、2 つの主体だけにする
    // （存在しない置き場に icacls をかけない・サービスが書いたファイルができた後は ACL を変えない。review R4）
    if fresh {
        for directory in [
            settings_dir.clone(),
            state_root.join("db"),
            state_root.join("backups").join("pre-migrate"),
            state_root.join("update"),
            state_root.join("logs").join("db"),
            state_root.join("logs").join("server"),
            PathBuf::from(layout.updater_dir).join("settings"),
            PathBuf::from(layout.updater_dir).join("logs"),
        ] {
            fs::create_dir_all(&directory)
                .map_err(|error| format!("状態の置き場を作れない: {error}"))?;
        }
        for directory in [
            state_root.clone(),
            settings_dir.clone(),
            state_root.join("db"),
            state_root.join("backups"),
            state_root.join("backups").join("pre-migrate"),
            state_root.join("update"),
            state_root.join("logs"),
            state_root.join("logs").join("db"),
            state_root.join("logs").join("server"),
            PathBuf::from(layout.updater_dir),
            PathBuf::from(layout.updater_dir).join("settings"),
            PathBuf::from(layout.updater_dir).join("logs"),
        ] {
            ensure_real_directory(&directory)?;
        }
        // 先に誰かが作っていた置き場でも、持ち主を Administrators にしてから ACL を付ける
        // （持ち主は ACL を書き換えられるので、ほかの利用者を持ち主のままにしない）
        run(&commands::take_ownership_command(layout), trace)?;
        run(&commands::take_updater_ownership_command(layout), trace)?;
        // 未登録のサービス SID は `icacls` が名前解決できない。初回は先にサービスを登録してから
        // SID の ACE を付ける。片方だけ残った異常な状態では、登録済みのものを作り直さない。
        if test_hook!("REGISTER_FAIL").as_deref() == Some("1") {
            return Err("サービス専用アカウントの登録に失敗したため中止".into());
        }
        copy_program_files(layout, trace)?;
        if !db_service_exists && !server_service_exists {
            run_all(
                &commands::fresh_state_setup_commands(layout, &identity.owner),
                trace,
            )?;
            grant_db_watch(layout, trace)?;
            if setup_updater {
                run(&commands::register_updater_command(layout), trace)?;
                run_all(&commands::configure_updater_commands(layout, true), trace)?;
                run_all(
                    &commands::updater_acl_commands(layout, &identity.owner),
                    trace,
                )?;
            }
        } else {
            if !db_service_exists {
                run(&commands::register_database_command(layout), trace)?;
            }
            if !server_service_exists {
                run(&commands::create_server_command(layout), trace)?;
            }
            configure_services(layout, trace)?;
            run_all(&commands::acl_commands(layout, &identity.owner), trace)?;
        }
        // サービスを登録した後に付ける（未登録のサービス SID は icacls が名前解決できない）
        run(&commands::update_directory_acl_command(layout), trace)?;
        remove_updater_from_update_directory(layout, trace)?;
    }
    // 中身が入るフォルダを、何かを書く前に、前からあるファイルまで閉じる（走らせ直し・修復・消した後の入れ直しでも。
    // issue #627）
    close_content(layout, trace)?;
    // その後で、設定を書けるようにする（D21）
    let temporary = TemporaryWrite::grant(layout, trace)?;
    let existing = if settings_exists {
        Some((
            read_settings(&settings_path)?,
            read_settings(&owner_settings_path)?,
        ))
    } else {
        None
    };
    // 走らせ直しでは、設定に控えた本人を使う（別の利用者が走らせ直しても本人は変わらない。review R16）
    let owner = state::owner_sid_for_rerun(
        existing
            .as_ref()
            .and_then(|(settings, _)| settings["ASHIATO_OWNER_SID"].as_str()),
        &identity.owner,
    )
    .to_owned();

    // 前の回が残した一時の合言葉を消す（中身は使わない）。`initdb` をやり直さない走行でも、
    // 途中で止まって残った置き場（利用者が読める）を片付ける
    discard_staging_dirs(&settings_dir, INITDB_STAGING_PREFIX);
    db::remove_pwfile(&settings_dir.join(".initdb.pwfile"))
        .map_err(|error| format!("DB の一時の合言葉を消せない: {error}"))?;

    // (2) 秘密（ACL を絞った後に書く。review R13）
    let generated = match &existing {
        Some((settings, owner_settings)) => secrets::InstallSecrets::from_settings(
            settings,
            owner_settings,
            secrets::new_install_secrets().admin_password,
        )?,
        None => secrets::new_install_secrets(),
    };
    if existing.is_none() {
        // 所有者の合言葉を先に置く（`server.json` が「設定がある」の印なので、後に置く）。書く間はサーバの
        // サービスを動かさない（片方だけの設定で起きていたサーバが、書いている途中のファイルに触れないように）
        run(
            &commands::stop_service_and_wait_command(layout.server_service),
            trace,
        )?;
        let staged =
            stage_owner_settings(&settings_dir, &generated.owner_settings_json(layout), trace)?;
        place_owner_settings(&staged, &owner_settings_path, trace)?;
        write_settings(
            &settings_path,
            &generated.settings_json(layout, profile, downloads, &owner),
        )?;
    }

    // (3)(4) DB と DB の設定。役割を作る前に落ちた DB は、管理者の合言葉がもう無い（一時のファイルは
    // 成否に依らず消す）。作り直すのは、このインストーラが initdb を始めた印（`.installer-initdb-started`）が
    // あり、役割の完了記録が無い DB だけ（役割が無ければサーバは繋げず、記録は入らない）。印の無い DB は
    // 記録が入っているかもしれないので消さずに止まる（D32（仮）。review R40）
    let roles_marker = settings_dir.join(".installer-roles-complete");
    let migration_marker = settings_dir.join(".installer-migration-complete");
    let initdb_marker = settings_dir.join(".installer-initdb-started");
    let roles_done = roles_marker.exists();
    // 印は設定の置き場（サーバのアカウントも書ける）にあるので、印だけでは消さない。DB のサービスが無く、
    // 移行の完了記録も無いとき（このインストーラが initdb から役割の前までの間に落ちたとき）だけ作り直す
    let recreatable = initdb_marker.exists() && !db_service_exists && !migration_marker.exists();
    if database_exists && !roles_done && !recreatable {
        return Err(state::roles_missing_message(&db_dir));
    }
    let init_database = !database_exists || !roles_done;
    if init_database {
        let database_write = DatabaseWrite::grant(layout, &identity.invoking, &owner, trace)?;
        fs::write(&initdb_marker, b"started")
            .map_err(|error| format!("initdb を始めた印を書けない: {error}"))?;
        if db_dir.exists() {
            fs::remove_dir_all(&db_dir)
                .map_err(|error| format!("作りかけの DB の置き場を消せない: {error}"))?;
        }
        db::remove_pwfile(&migration_marker)
            .map_err(|error| format!("移行の完了記録を消せない: {error}"))?;
        if test_hook!("STOP_AT").as_deref() == Some("initdb") {
            fs::create_dir_all(&db_dir).map_err(|error| error.to_string())?;
            fs::write(db_dir.join("initdb-interrupted"), b"").map_err(|error| error.to_string())?;
            return Err("initdb の段で停止しました".into());
        }
        let pwfile = PwFile::write(
            &settings_dir,
            &identity.invoking,
            &generated.admin_password,
            trace,
        )?;
        run(&commands::initdb_command(layout, &pwfile.file), trace)?;
        drop(pwfile);
        // (4) initdb の後・DB の起動の前に postgresql.conf の末尾へ足す（D6。review R7）
        let conf = db_dir.join("postgresql.conf");
        let current =
            fs::read_to_string(&conf).map_err(|error| format!("DB の設定を読めない: {error}"))?;
        if let Some(updated) = db::with_distribution_settings(&current, &state_root, layout.db_port)
        {
            fs::write(&conf, updated).map_err(|error| format!("DB の設定を書けない: {error}"))?;
            if trace {
                terminal_line("result=ok append postgresql.conf", false);
            }
        }
        append_backup_settings(layout, trace)?;
        database_write.finish(trace)?;
    }

    // (5) 既存の状態では、プログラムの置き場への写しとサービスの登録をここで行う。
    // 初回は SID の ACL より前に済ませている。
    if !fresh {
        copy_program_files(layout, trace)?;
        if !db_service_exists {
            run(&commands::register_database_command(layout), trace)?;
        }
        if !server_service_exists {
            run(&commands::create_server_command(layout), trace)?;
        }
        configure_services(layout, trace)?;
        if setup_updater {
            let updater_enabled =
                read_settings_unprivileged(&commands::updater_settings_path(layout))
                    .and_then(|value| value["enabled"].as_bool())
                    .unwrap_or(true);
            if !service_exists(layout.updater_service) {
                run(&commands::register_updater_command(layout), trace)?;
            }
            run_all(
                &commands::configure_updater_commands(layout, updater_enabled),
                trace,
            )?;
            fs::create_dir_all(Path::new(layout.updater_dir).join("settings"))
                .map_err(|e| format!("更新係の設定の置き場を作れない: {e}"))?;
            fs::create_dir_all(Path::new(layout.updater_dir).join("logs"))
                .map_err(|e| format!("更新係のログの置き場を作れない: {e}"))?;
            for directory in [
                PathBuf::from(layout.updater_dir),
                PathBuf::from(layout.updater_dir).join("settings"),
                PathBuf::from(layout.updater_dir).join("logs"),
            ] {
                ensure_real_directory(&directory)?;
            }
            // A pre-existing updater directory can have been created by an
            // unprivileged user.  Reset its owner before replacing its ACL.
            run(&commands::take_updater_ownership_command(layout), trace)?;
            run_all(
                &commands::updater_acl_commands(layout, &identity.owner),
                trace,
            )?;
        }
        // 更新係の登録の後に消す（手で消した更新係を足し直した回も、項目が効く前に消える）
        remove_updater_from_update_directory(layout, trace)?;
    }

    // バックアップの組の置き場。DB をいまあるまま使う回は、ここで変更の要約の設定と写しの役割を
    // 整える（初めて作る回は (4) の設定と (7) の役割。ST30 D25（仮））
    ensure_backup_sets(layout, trace)?;
    if !init_database {
        configure_backup_database(layout, &identity.invoking, &owner, trace)?;
    }

    // (6) DB の開始。待ち受けが開いても回復の途中は接続を断るので、pg_isready が受け付けるまで待つ
    ensure_running(layout.db_service, trace)?;
    if !wait_for_database(layout, layout.db_port, Duration::from_secs(120)) {
        return Err(format!(
            "DB が起きない。ログ: {}",
            state_root.join("logs").join("db").display()
        ));
    }

    // (7) 役割
    if init_database {
        let backup_password = save_backup_password(&settings_path)?;
        let status_password = save_status_password(layout, &owner, trace)?;
        run_psql(
            layout,
            &generated,
            &backup_password,
            &status_password,
            layout.db_port,
            trace,
        )?;
        fs::write(&roles_marker, b"ok")
            .map_err(|error| format!("役割の完了記録を書けない: {error}"))?;
        db::remove_pwfile(&initdb_marker)
            .map_err(|error| format!("initdb を始めた印を消せない: {error}"))?;
        test_stop_after_backup_role(&settings_path)?;
    }

    // (8) 移行（失敗したらサーバを開始しない）
    if test_hook!("MIGRATE_FAIL").as_deref() == Some("1") {
        return Err("移行に失敗した: 試験の差し込み".into());
    }
    if !migration_marker.exists() {
        run_migrate(layout, &generated, trace)?;
        fs::write(&migration_marker, b"ok")
            .map_err(|error| format!("移行の完了記録を書けない: {error}"))?;
    }

    // この回に出来たファイルも閉じる。閉じきれなくてもサーバは起こし、最後に失敗を返す
    let closed = close_content(layout, trace).and_then(|()| match test_hook!("CLOSE_FAIL") {
        Some(reason) => Err(reason),
        None => Ok(()),
    });

    // (9) 取り込み待ちとダウンロードの権限
    fs::create_dir_all(commands::inbox_dir(profile))
        .map_err(|error| format!("取り込み待ちを作れない: {error}"))?;
    for directory in [
        commands::inbox_dir(profile),
        commands::inbox_parent(profile),
        downloads.to_owned(),
    ] {
        ensure_real_directory(Path::new(&directory))?;
    }
    run_all(
        &commands::inbox_acl_commands(layout, profile, downloads),
        trace,
    )?;

    // (11) 画面の合言葉（照らすための値が無ければ）。サーバは照らすための値が無いと起動しないので、
    // (10) より前に決める
    let settings = read_settings(&settings_path)?;
    // 打たれるのを待つ間は、一時の書きを残さない（窓を閉じられると外す段が走らず、上がった利用者の書きが残る。#620）
    temporary.finish(trace)?;
    if settings["WEB_PASSWORD_VERIFIER"]
        .as_str()
        .unwrap_or_default()
        .is_empty()
    {
        let verifier = read_web_passwords(&generated.api_token, &generated.web_session_key)?;
        with_temporary_write(layout, trace, || {
            write_settings(
                &settings_path,
                &secrets::replace_web_password_verifier(&settings, &verifier),
            )
        })?;
    }

    // (10) サーバの開始（起こし直し）
    run(
        &commands::stop_service_and_wait_command(layout.server_service),
        trace,
    )?;
    ensure_running(layout.server_service, trace)?;
    if !wait_for_port(layout.server_port, Duration::from_secs(180)) {
        return Err(format!(
            "サーバが起きない。ログ: {}",
            state_root.join("logs").join("server").display()
        ));
    }

    // (12) 「アプリと機能」
    run_all(
        &commands::uninstall_registration_commands(layout, env!("ASHIATO_VERSION")),
        trace,
    )?;

    closed?;

    // (13) 案内
    open_browser(layout, trace);
    if setup_updater {
        write_update_check(layout, true)?;
        if let Some(url) = test_hook!("UPDATER_URL") {
            let hooks = commands::updater_test_hooks_path(layout);
            fs::write(hooks, serde_json::json!({"url": url}).to_string())
                .map_err(|error| format!("更新係の試験の差し込みを書けない: {error}"))?;
        }
        run(
            &commands::updater_settings_acl_command(layout, &identity.owner),
            trace,
        )?;
    }
    let updater_enabled = setup_updater && update_check_enabled(layout)?;
    terminal_line(
        &commands::install_notice_with_update_check(
            layout.server_port,
            free_space_gb(),
            updater_enabled,
        ),
        false,
    );
    // 更新係の開始失敗は、本体のインストール成功を取り消さない。
    if commands::install_completion_steps(setup_updater, updater_enabled).contains(&"start-updater")
    {
        let _ = ensure_running(layout.updater_service, trace);
    }
    install_label_after_success(signature.as_deref(), layout)?;
    Ok(())
}

fn uninstall(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    let executable = std::env::current_exe()
        .map_err(|error| format!("インストーラの場所を読めない: {error}"))?;
    if std::env::var_os("ASHIATO_UNINSTALL_COPY").is_none() {
        // 写しと遅れて消す台本は、管理者と SYSTEM だけが書ける置き場に置く。本人の一時フォルダに置くと、
        // 本人の権限で動くプログラムが写しか台本を差し替え、管理者の権限で動かせる（review R47）
        let copy = uninstall_copy_path(layout, trace)?;
        // 写しを作れない・起こせないときは、作った置き場を残さない（review N3）。起こせた後は、写しの
        // 遅れて消す台本が置き場ごと消す
        let discard = |error: String| {
            if let Some(directory) = copy.parent() {
                discard_directory(directory);
            }
            error
        };
        copy_new_file(&executable, &copy)
            .map_err(|error| discard(format!("アンインストール用の写しを作れない: {error}")))?;
        // 写しの終わりを待ち、その結果を返す（review R20）
        let status = Command::new(&copy)
            .arg("uninstall")
            .env("ASHIATO_UNINSTALL_COPY", "1")
            .status()
            .map_err(|error| discard(format!("アンインストール用の写しを起こせない: {error}")))?;
        return if status.success() {
            Ok(())
        } else {
            Err(format!(
                "アンインストールに失敗した (終了コード {:?})",
                status.code()
            ))
        };
    }
    let settings = if present(&commands::settings_path(layout)) {
        let temporary = TemporaryWrite::grant(layout, trace)?;
        let settings = read_settings(&commands::settings_path(layout)).ok();
        temporary.finish(trace)?;
        settings
    } else {
        None
    };
    let profile = settings
        .as_ref()
        .and_then(|value| value["ASHIATO_INBOX_DIR"].as_str())
        .map(|value| value.replace('/', "\\"))
        .and_then(|value| {
            value
                .strip_suffix(r"\ashiato\取り込み待ち")
                .map(ToOwned::to_owned)
        });
    let downloads = settings
        .as_ref()
        .and_then(|value| value["ASHIATO_DOWNLOADS_DIR"].as_str())
        .map(|value| value.replace('/', "\\"));
    // 遅れて消す台本は、管理者だけが書ける写しの置き場に新しいファイルとして書く（先に置かれたものを使わない）
    {
        use std::io::Write as _;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(executable.with_extension("cmd"))
            .and_then(|mut file| {
                file.write_all(commands::delayed_removal_script(layout, &executable).as_bytes())
            })
            .map_err(|error| format!("遅れて消す台本を書けない: {error}"))?;
    }
    for command in commands::uninstall_commands(layout, &executable) {
        // 無いサービスは消さない（走らせ直しの消す口が止まらないように）
        let missing_service = command.program == "sc.exe"
            && command.args.first().is_some_and(|arg| arg == "delete")
            && command
                .args
                .get(1)
                .is_some_and(|name| !service_exists(name));
        if missing_service {
            continue;
        }
        if command.program == "reg.exe" && !uninstall_key_exists() {
            continue;
        }
        run(&command, trace)?;
    }
    if let (Some(profile), Some(downloads)) = (profile, downloads) {
        for command in commands::uninstall_acl_commands(layout, &profile, &downloads) {
            if command
                .args
                .first()
                .is_some_and(|path| Path::new(path).exists())
            {
                run(&command, trace)?;
            }
        }
    }
    terminal_line(
        &format!(
            "状態の置き場は {} に残しました。更新係の置き場は {} に残しました。記録を手で消す手順: docs/install.md",
            layout.state_dir, layout.updater_dir
        ),
        false,
    );
    if let Some(notice) = settings
        .as_ref()
        .and_then(|value| backup_dir::uninstall_notice(layout, value))
    {
        terminal_line(&notice, false);
    }
    if let Some(notice) = settings.as_ref().and_then(offsite::uninstall_notice) {
        terminal_line(&notice, false);
    }
    Ok(())
}

/// 消す口の写しの置き場。新しいフォルダを作り（既にあれば作らない）、継承を切って管理者と SYSTEM だけにし、
/// 空であることを確かめてから写しの場所を返す（作ってから ACL を絞るまでの間に置かれたものを使わない）。
fn uninstall_copy_path(layout: &layout::Layout, trace: bool) -> Result<PathBuf, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let directory = PathBuf::from(commands::uninstall_copy_dir(
        layout,
        &format!("{}-{stamp}", std::process::id()),
    ));
    fs::create_dir(&directory)
        .map_err(|error| format!("アンインストール用の置き場を作れない: {error}"))?;
    let prepared = (|| {
        run(
            &commands::admin_only_directory_acl_command(&directory),
            trace,
        )?;
        ensure_real_directory(&directory)?;
        let empty = fs::read_dir(&directory)
            .map_err(|error| format!("アンインストール用の置き場を読めない: {error}"))?
            .next()
            .is_none();
        if !empty {
            return Err(
                "アンインストール用の置き場に知らないファイルがあるので止めます".to_owned(),
            );
        }
        Ok(())
    })();
    if let Err(error) = prepared {
        // 作った置き場を残さない（review N3）
        discard_directory(&directory);
        return Err(error);
    }
    Ok(directory.join("ashiato-setup-uninstall.exe"))
}

/// 新しいファイルとして写す（既にあれば失敗する。ほかの者が先に置いたファイルを上書きして使わない）。
fn copy_new_file(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut source = fs::File::open(from)?;
    let mut target = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    std::io::copy(&mut source, &mut target).map(|_| ())
}

fn uninstall_key_exists() -> bool {
    Command::new("reg.exe")
        .args([
            "query",
            r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\ashiato",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// 値を読む命令を起こし、出力を返す。失敗の理由に命令の行（長い式）は載せない。
fn read_output(command: &SetupCommand) -> Result<String, String> {
    let output = Command::new(&command.program)
        .args(&command.args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{} を起こせない: {error}", command.program))?;
    if !output.status.success() {
        return Err(output_tail(&output));
    }
    Ok(console::decode_child_output(&output.stdout))
}

/// あるところまでのリンクを解いた場所（無い先の名前はそのまま繋ぐ）。
fn resolved_folder(folder: &str) -> Result<String, String> {
    let mut existing = Path::new(folder);
    let mut missing = Vec::new();
    while !present(existing) {
        let (Some(name), Some(parent)) = (existing.file_name(), existing.parent()) else {
            return Err(format!("ドライブが見つかりません: {folder}"));
        };
        missing.push(name.to_string_lossy().into_owned());
        existing = parent;
    }
    let resolved = fs::canonicalize(existing)
        .map_err(|error| format!("{} を読めない: {error}", existing.display()))?;
    let mut resolved = backup_dir::plain_path(&resolved.display().to_string());
    for name in missing.iter().rev() {
        resolved = format!(r"{}\{name}", resolved.trim_end_matches('\\'));
    }
    Ok(resolved)
}

/// 何も作る前の確かめ（D37（仮））。選ぶ場所と、リンクを解いた場所を返す。置き場を作る・権限を付けるのは
/// 解いた場所で、後からリンクに差し替わればそこで止まる。
fn check_backup_folder(layout: &layout::Layout, target: &str) -> Result<(String, String), String> {
    let folder = backup_dir::check_folder(target, layout)?;
    let drive_type = match test_hook!("DRIVE_TYPE") {
        Some(value) => value,
        None => read_output(&backup_dir::drive_type_command(&folder))?,
    };
    backup_dir::check_drive_type(&drive_type)?;
    // リンクの先が状態の置き場やネットワークなら、同じ理由で断る
    let resolved = backup_dir::check_folder(&resolved_folder(&folder)?, layout)?;
    Ok((folder, resolved))
}

/// 本人が選んだ組の置き場。権限を付けて読み返し終えたもの。
struct ChosenSets {
    path: String,
    /// この回に作ったフォルダ（浅い順）。
    created: Vec<String>,
}

/// 断るときの片付け。できない手があっても断る理由のほうを返すので止めず、残ったフォルダは知らせる。
fn clean_up_backup_place(steps: &[backup_dir::Cleanup]) {
    for step in steps {
        match step {
            // 印を書く前に断った回は、印が無い
            backup_dir::Cleanup::RemoveFile(path) => drop(fs::remove_file(path)),
            // 前からあった印を前の中身に戻す。戻せなければ知らせる（設定の印と食い違ったまま）
            backup_dir::Cleanup::RestoreFile(path, bytes) => {
                if let Err(error) = write_admin_owned(Path::new(path), bytes) {
                    terminal_line(&format!("{path} を前の印に戻せない: {error}"), true);
                }
            }
            backup_dir::Cleanup::RemoveEmptyDirectory(path) => {
                if let Err(error) = fs::remove_dir(path) {
                    terminal_line(&format!("この回に作った {path} を消せない: {error}"), true);
                }
            }
        }
    }
}

/// 組の置き場を無ければ作り、既定の置き場と同じ権限を付けて読み返す。食い違えば、
/// この回に作ったものだけを消して断る（D37（仮））。
fn prepare_backup_place(
    layout: &layout::Layout,
    selected: &backup_dir::SelectedFolder,
    invoking: &str,
    trace: bool,
) -> Result<ChosenSets, String> {
    let folder = selected.resolved();
    let path = backup_dir::chosen_sets_dir(layout, folder);
    let mut created = Vec::new();
    let made = backup_dir::directories_to_make(layout, folder)
        .into_iter()
        .try_for_each(|directory| {
            if !present(Path::new(&directory)) {
                // 組の置き場は、作るときから権限を付ける（code.md R21）
                if directory == path {
                    run(&backup_dir::create_sets_command(layout, &directory), false).map_err(
                        |error| format!("{}: {directory}（{error}）", backup_dir::ACL_REFUSED),
                    )?;
                } else {
                    fs::create_dir(&directory)
                        .map_err(|error| format!("{directory} を作れない: {error}"))?;
                }
                created.push(directory);
            }
            Ok::<_, String>(())
        })
        .and_then(|()| {
            // 先に置かれたリンクの行き先に権限を付けない
            let parent = Path::new(&path).parent().ok_or("組の置き場の親が無い")?;
            ensure_real_directory(parent)?;
            ensure_real_directory(Path::new(&path))
        });
    if let Err(error) = made {
        clean_up_backup_place(&backup_dir::cleanup_steps(&created, &path));
        return Err(error);
    }
    let creator = created.contains(&path).then_some(invoking);
    let read_back = (|| {
        let default = read_output(&backup_dir::describe_acl_command(layout.backup_sets_dir))?;
        if !created.contains(&path) {
            // 前から在った組と印も、使う前に中まで閉じる。この製品が作った形でなければ何も替えずに断る（issue #627）
            close_content_directory(&path, layout.server_service, Place::Sets, trace)?;
            let existing = read_output(&backup_dir::describe_acl_command(&path))?;
            backup_dir::check_existing_acl(&default, &existing)?;
        }
        read_output(&backup_dir::sets_acl_command(layout, &path, creator))?;
        let chosen = match test_hook!("BACKUP_ACL") {
            Some(value) => value,
            None => read_output(&backup_dir::describe_acl_command(&path))?,
        };
        Ok::<_, String>((default, chosen))
    })();
    let refusal = match read_back {
        Ok((default, chosen)) => backup_dir::judge_readback(&default, &chosen, &created, &path)
            .map_err(|cleanup| ("読み返した権限が既定の置き場と違う".to_owned(), cleanup)),
        Err(error) => Err((error, backup_dir::cleanup_steps(&created, &path))),
    };
    if let Err((reason, cleanup)) = refusal {
        clean_up_backup_place(&cleanup);
        return Err(format!("{}: {path}（{reason}）", backup_dir::ACL_REFUSED));
    }
    if trace {
        terminal_line("result=ok backup-dir acl", false);
    }
    Ok(ChosenSets { path, created })
}

/// 組の置き場の中身（印を書く前）。
fn place_contents(path: &str) -> Result<backup_dir::PlaceContents, String> {
    let empty = fs::read_dir(path)
        .map_err(|error| format!("組の置き場を読めない: {error}"))?
        .next()
        .is_none();
    let mark = Path::new(path).join(backup_dir::PLACE_MARK);
    Ok(backup_dir::PlaceContents {
        empty,
        has_mark: fs::symlink_metadata(mark).is_ok_and(|m| m.file_type().is_file()),
    })
}

/// 置き場の印を新しく書く（置き場は管理者が書ける。持ち主は管理者にする）。中身が
/// [`backup_dir::check_contents`] を通らなければ、印に触れずに断る。
/// 書き換える前の印を `before` に残す。後で断るとき戻すため（code.md R9）。
fn write_place_mark(
    place: &ChosenSets,
    id: &str,
    before: &mut backup_dir::MarkBefore,
    trace: bool,
) -> Result<(), String> {
    use backup_dir::MarkBefore;
    backup_dir::check_contents(
        place.created.contains(&place.path),
        place_contents(&place.path)?,
    )?;
    let mark = Path::new(&place.path).join(backup_dir::PLACE_MARK);
    match fs::read(&mark) {
        Ok(bytes) => *before = MarkBefore::Was(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => *before = MarkBefore::Absent,
        Err(error) => return Err(format!("置き場の印を読めない: {error}")),
    }
    write_admin_owned(&mark, &backup_dir::mark_json(id))
        .map_err(|error| format!("置き場の印を書けない: {error}"))?;
    if trace {
        terminal_line("result=ok backup-dir place mark", false);
    }
    Ok(())
}

/// 拠点内のバックアップの置き場を選ぶ・既定に戻す（ST30 D34（仮）〜D37（仮））。
/// 設定を書くのは、置き場の権限と印がそろってから。組は写さず・動かさず・消さない。
fn select_backup_dir(
    layout: &layout::Layout,
    target: &str,
    invoking: &str,
    trace: bool,
) -> Result<(), String> {
    let settings_path = commands::settings_path(layout);
    if !present(&settings_path) {
        return Err("サーバがインストールされていないので、置き場を選べません".into());
    }
    let folder = if target == backup_dir::DEFAULT_TARGET {
        None
    } else {
        Some(check_backup_folder(layout, target)?)
    };
    let temporary = TemporaryWrite::grant(layout, trace)?;
    let settings = read_settings(&settings_path)?;
    // 組に写す元の置き場と重なる場所は、何も作る前に断る（code.md R11）
    let folder = folder
        .map(|(folder, resolved)| backup_dir::SelectedFolder::check(&folder, resolved, &settings))
        .transpose()?;
    let place = match &folder {
        Some(selected) => {
            // 比べる相手（既定の置き場）が無ければ作り、今の形に閉じる
            close_content(layout, trace)?;
            ensure_backup_sets(layout, trace)?;
            Some(prepare_backup_place(layout, selected, invoking, trace)?)
        }
        None => None,
    };
    let mut mark_before = backup_dir::MarkBefore::Untouched;
    let replaced = run(
        &commands::stop_service_and_wait_command(layout.server_service),
        trace,
    )
    .and_then(|()| {
        let id = backup_dir::new_mark_id();
        if let Some(place) = &place {
            write_place_mark(place, &id, &mut mark_before, trace)?;
        }
        let chosen = folder
            .as_ref()
            .map(|selected| (selected.resolved(), id.as_str()));
        write_settings(&settings_path, &backup_dir::with_chosen(&settings, chosen))
    });
    if let Err(error) = replaced {
        if let Some(place) = &place {
            clean_up_backup_place(&backup_dir::refused_steps(
                &place.created,
                &place.path,
                &mark_before,
            ));
        }
        if let Err(restart) = ensure_running(layout.server_service, trace) {
            terminal_line(&format!("サーバを起こし直せない: {restart}"), true);
        }
        return Err(error);
    }
    // 一時の書きを外せなくても、設定は書き終えているのでサーバは必ず起こし直す（code.md R30）
    let finished = temporary.finish(trace);
    ensure_running(layout.server_service, trace)?;
    finished?;
    if !wait_for_port(layout.server_port, Duration::from_secs(180)) {
        return Err("置き場を選んだ後にサーバが起きない".into());
    }
    let same_drive = folder
        .as_ref()
        .is_some_and(|selected| backup_dir::same_drive(layout.state_dir, selected.resolved()));
    terminal_line(
        &backup_dir::result_message(
            layout,
            backup_dir::previous_folder(&settings),
            folder.as_ref().map(backup_dir::SelectedFolder::resolved),
            same_drive,
        ),
        false,
    );
    Ok(())
}

fn password(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    let settings_path = commands::settings_path(layout);
    let settings = with_temporary_write(layout, trace, || read_settings(&settings_path))?;
    // 打たれるのを待つ間は、一時の書きを残さない（窓を閉じられると外す段が走らない。#620）
    let verifier = read_web_passwords(
        settings["API_TOKEN"].as_str().unwrap_or_default(),
        settings["WEB_SESSION_KEY"].as_str().unwrap_or_default(),
    )?;
    with_temporary_write(layout, trace, || {
        run(
            &commands::stop_service_and_wait_command(layout.server_service),
            trace,
        )?;
        // 待つ間にサーバが書き直していれば、その値を残す
        let settings = read_settings(&settings_path)?;
        write_settings(
            &settings_path,
            &secrets::replace_web_password_verifier(&settings, &verifier),
        )
    })?;
    ensure_running(layout.server_service, trace)?;
    if !wait_for_port(layout.server_port, Duration::from_secs(180)) {
        return Err("決め直した後にサーバが起きない".into());
    }
    if trace {
        terminal_line("result=ok restart ashiato-server", false);
    }
    Ok(())
}

fn repair(
    layout: &layout::Layout,
    profile: &str,
    downloads: &str,
    trace: bool,
) -> Result<(), String> {
    let state_root = PathBuf::from(layout.state_dir);
    let settings = commands::settings_path(layout);
    let owner_settings = commands::owner_settings_path(layout);
    let allowed = state::repair_allowed(
        present(&Path::new(layout.db_dir).join("PG_VERSION")),
        present(&settings) && present(&owner_settings),
        present(
            &state_root
                .join("settings")
                .join(".installer-roles-complete"),
        ),
    );
    repair_in_order(
        allowed,
        || verify_install_label(layout, profile, downloads, "repair").map(|_| ()),
        || repair_rewrite(layout, profile, downloads, trace),
    )
}

/// repair の入口の順（review/code.md R23。design D26（仮））。要るかを見て、署名ファイルを確かめ、
/// 通ったときだけサービスを止めて秘密を作り直す（`rewrite`）。repair は最後に install を呼び実行ファイルを
/// 置き換えうるので、確かめは何かを書き換える前に置く。
fn repair_in_order(
    allowed: bool,
    verify: impl FnOnce() -> Result<(), String>,
    rewrite: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    if !allowed {
        return Err(
            "repair は要りません。インストールを走らせ直すか password を使ってください。".into(),
        );
    }
    verify()?;
    rewrite()
}

/// repair の書き換えの段（サービスの停止・秘密の作り直し・役割の作り直し・install）。
/// `repair_in_order` が確かめの後にだけ呼ぶ。
fn repair_rewrite(
    layout: &layout::Layout,
    profile: &str,
    downloads: &str,
    trace: bool,
) -> Result<(), String> {
    let state_root = PathBuf::from(layout.state_dir);
    let settings = commands::settings_path(layout);
    let owner_settings = commands::owner_settings_path(layout);
    // PostgreSQL は SSPI の利用者名を ANSI のコード頁のバイト列で受け取る（D9）。表せない名前なら、
    // サービスを止める・一時の書きを足す前に止まる（review/code.md R2）
    let ident_bytes = temporary_ident_bytes()?;
    // 閉じられずに落ちるなら、サービスを止める前に落ちる
    close_content(layout, trace)?;
    run(
        &commands::stop_service_and_wait_command(layout.server_service),
        trace,
    )?;
    run(
        &commands::stop_service_and_wait_command(layout.db_service),
        trace,
    )?;
    run_all(&commands::repair_cleanup_commands(layout), trace)?;
    let owner = owner_from_state_acl(layout)?;
    let invoking = current_user_sid()?;
    // 今回の管理者に、設定と DB の置き場の一時の書きを足す（前の回の残りは上で消える。D21・D28）
    let temporary = TemporaryWrite::grant(layout, trace)?;
    let database_write = DatabaseWrite::grant(layout, &invoking, &owner, trace)?;
    let generated = secrets::new_install_secrets();
    let repair_settings = state_root.join("settings").join("server.json.repair");
    // 作り直す秘密には、写しを取る役割の合言葉も入る（ST30 D25（仮））
    let new_settings = generated.settings_json(layout, profile, downloads, &owner);
    let new_settings = backup_setup::with_role_password(&new_settings).unwrap_or(new_settings);
    let backup_password =
        backup_setup::role_password(&new_settings).ok_or("写しを取る役割の合言葉を作れない")?;
    write_admin_owned(
        &repair_settings,
        &serde_json::to_vec_pretty(&new_settings).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("repair の設定を書けない: {error}"))?;
    let repair_owner_settings = stage_owner_settings(
        &state_root.join("settings"),
        &generated.owner_settings_json(layout),
        trace,
    )?;
    let rules = TemporaryRules::write(layout, &invoking, &ident_bytes, trace)?;
    // ここから先で落ちても、一時の DB（上がった利用者を信じる接続規則で動く）を残さない（review R52）
    let temporary_postmaster = rules.start(layout, trace)?;
    let status_password = save_status_password(layout, &owner, trace)?;
    run_psql(
        layout,
        &generated,
        backup_password,
        &status_password,
        temporary_postmaster.port,
        trace,
    )?;
    if test_hook!("STOP_AT").as_deref() == Some("repair-roles") {
        return Err("repair の役割の段で停止しました".into());
    }
    temporary_postmaster.finish(trace)?;
    database_write.finish(trace)?;
    rules.finish()?;
    // 役割を作り直したので、走らせ直しでは役割を再実行せず、通常の (5)〜(13) を通す（D27）。完了記録を先に書き、
    // 設定を最後に置く —— 設定を置いた後・記録の前に落ちると、走らせ直しが記録の入った DB を「役割の前の DB」と
    // 読む（review R40）。移行の完了記録は書かない（あればそのまま、無ければ走らせ直しが移行を当てる）。
    // 役割の前に落ちた DB（R40 の出口）は移行していないので、書くと表の無い DB でサーバを起こす（review N2）
    fs::write(
        state_root
            .join("settings")
            .join(".installer-roles-complete"),
        b"ok",
    )
    .map_err(|error| format!(".installer-roles-complete を書けない: {error}"))?;
    db::remove_pwfile(
        &state_root
            .join("settings")
            .join(".installer-initdb-started"),
    )
    .map_err(|error| format!("initdb を始めた印を消せない: {error}"))?;
    // 所有者の設定を先に置き、`server.json`（「設定がある」の印）を最後に置く
    place_owner_settings(&repair_owner_settings, &owner_settings, trace)?;
    fs::rename(&repair_settings, &settings)
        .map_err(|error| format!("repair の設定を置けない: {error}"))?;
    temporary.finish(trace)?;
    install(
        layout,
        &Identity {
            owner: owner.clone(),
            invoking,
        },
        profile,
        downloads,
        trace,
        false,
        "repair",
    )?;
    terminal_line(state::repair_completion_message(), false);
    terminal_line(backup_dir::REPAIR_NOTICE, false);
    terminal_line(offsite::repair_notice(), false);
    Ok(())
}

fn offsite_state_path(layout: &layout::Layout) -> PathBuf {
    PathBuf::from(format!(r"{}\offsite\state.json", layout.state_dir))
}

fn restart_server(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    run(
        &commands::stop_service_and_wait_command(layout.server_service),
        trace,
    )?;
    run(
        &commands::start_service_command(layout.server_service),
        trace,
    )
}

fn read_offsite_key(enter: bool) -> Result<ashiato_setup::OffsiteKey, String> {
    if !std::io::stdin().is_terminal() && test_hook!("KEY").is_none() {
        return Err("対話できる端末で実行してください".into());
    }
    let value = test_hook!("KEY")
        .unwrap_or_else(|| rpassword::prompt_password("紙の鍵: ").unwrap_or_default());
    let key = ashiato_setup::OffsiteKey::parse(&value)
        .map_err(|_| "鍵の形が正しくありません".to_owned())?;
    if enter {
        terminal_line(&format!("鍵の指紋: {}", key.fingerprint()), false);
    }
    Ok(key)
}

fn wait_for_key_handoff(
    layout: &layout::Layout,
    key: &ashiato_setup::OffsiteKey,
) -> Result<(), String> {
    let fingerprint = PathBuf::from(format!(r"{}\offsite\key.json", layout.state_dir));
    for _ in 0..180 {
        if !offsite::handoff_path(layout).exists()
            && fs::read_to_string(&fingerprint).is_ok_and(|text| text.contains(&key.fingerprint()))
        {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    // Do not leave the plaintext handoff behind when the server cannot
    // import it (including an unavailable credential store).
    let _ = fs::remove_file(offsite::handoff_path(layout));
    Err("サーバが鍵の引き継ぎを完了しませんでした".into())
}

fn offsite_key_command(layout: &layout::Layout, refs: &[&str], trace: bool) -> Result<(), String> {
    let action = refs.get(1).copied().unwrap_or_default();
    if !matches!(action, "new" | "enter") {
        return Err("offsite-key は new または enter を指定してください".into());
    }
    let replace = refs
        .iter()
        .position(|value| *value == "--replace")
        .and_then(|index| refs.get(index + 1))
        .copied();
    // 鍵を替える（--replace）ときは、拠点内の暗号化した組が残っていても断らない。前の鍵の組は前の紙の鍵で解け、
    // サーバは印の時刻で数えて 30 日の保持で消す（spec distribution・design D25（仮）。review R82）
    if let Some(destination) = replace {
        offsite::validate_destination(destination)?;
    }
    let fingerprint = PathBuf::from(format!(r"{}\offsite\key.json", layout.state_dir));
    // enter は鍵があっても断らない（入れ直し・repair の後・鍵を失った回の口。review R76）。合うかは打ち込んだ後に見る
    if action == "new" && !offsite::new_key_allowed(fingerprint.exists(), replace.is_some()) {
        return Err(
            "鍵は既にあります。替えるときは offsite-key new --replace <場所> を使ってください"
                .into(),
        );
    }
    if action == "new"
        && !offsite::key_creation_allowed(
            std::io::stdin().is_terminal(),
            test_hook!("KEY").is_some(),
        )
    {
        return Err("対話できる端末で実行してください".into());
    }
    let replacement_settings = if let Some(destination) = replace {
        let path = commands::settings_path(layout);
        let settings = read_settings(&path)?;
        let previous = settings[offsite::OFFSITE_URL].as_str().map(str::to_owned);
        let password = settings[offsite::OFFSITE_PASSWORD]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if previous.is_none() || password.is_empty() {
            return Err("--replace の前に offsite-dest で保管先を設定してください".into());
        }
        Some((path, settings, previous, destination.to_owned(), password))
    } else {
        None
    };
    let expected = if action == "enter" {
        let entered = read_offsite_key(true)?;
        let settings = read_settings(&commands::settings_path(layout))?;
        let chosen = settings
            .get(backup_dir::CHOSEN_DIR_KEY)
            .and_then(serde_json::Value::as_str)
            .map(|folder| backup_dir::chosen_sets_dir(layout, folder));
        // 断るなら、引き継ぎを置かずにここで終える（review R104）
        let notice = offsite::enter_decision(
            &fingerprint,
            Path::new(layout.backup_sets_dir),
            chosen.as_deref().map(Path::new),
            &entered,
        )?;
        for line in notice.lines() {
            terminal_line(line, true);
        }
        entered
    } else {
        offsite::new_key(test_hook!("KEY").as_deref())
    };
    if action == "new" {
        terminal_line(
            &format!("鍵: {}", offsite::format_key_for_paper(&expected)),
            false,
        );
        terminal_line(offsite::PAPER_NOTICE, false);
        let mut matched = false;
        for attempt in 1..=3 {
            let entered = read_offsite_key(false)?;
            if offsite::confirm_key(&expected, entered.as_str()) {
                matched = true;
                break;
            }
            if attempt < 3 {
                terminal_line("鍵が一致しません。もう一度打ち直してください。", true);
            }
        }
        if !matched {
            return Err("鍵の打ち直しが 3 回一致しませんでした。鍵を渡しません".into());
        }
    }
    let handoff = offsite::handoff_path(layout);
    // 前の版の形では、上がった管理者でも引き継ぎを作れなかった（CI run 50259996761）。書く前に今の形へ替える（D21）
    let temporary = TemporaryWrite::grant(layout, trace)?;
    if let Some(parent) = handoff.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let staged_handoff = handoff.with_extension("handoff.tmp");
    let _ = fs::remove_file(&staged_handoff);
    write_admin_owned(&staged_handoff, b"").map_err(|e| format!("鍵の引き継ぎを作れない: {e}"))?;
    run(
        &offsite::handoff_acl_command(layout, &staged_handoff),
        trace,
    )?;
    fs::write(&staged_handoff, expected.as_str())
        .map_err(|e| format!("鍵の引き継ぎを書けない: {e}"))?;
    offsite::place_handoff(&staged_handoff, &handoff, || {
        if let Some((path, settings, _, destination, password)) = replacement_settings.as_ref() {
            write_settings(
                path,
                &offsite::update_destination(settings, Some((destination, password))),
            )?;
        }
        Ok(())
    })?;
    if let Err(error) = temporary.finish(trace) {
        let _ = fs::remove_file(&handoff);
        return Err(error);
    }
    if let Err(error) = restart_server(layout, trace) {
        // サービスを起こし直せなければ、サーバは引き継ぎを読まない。平文の鍵を残さない（review R85）
        let _ = fs::remove_file(&handoff);
        return Err(error);
    }
    wait_for_key_handoff(layout, &expected)?;
    terminal_line(&format!("鍵の指紋: {}", expected.fingerprint()), false);
    if let Some((_, _, previous, destination, _)) = replacement_settings {
        let previous_notice = previous
            .map(|url| format!("\n前の保管庫の場所: {url}"))
            .unwrap_or_default();
        terminal_line(&format!("新しい保管先: {destination}{previous_notice}\n前の保管庫は消していません。前の紙は 30 日残してください。"), false);
    }
    Ok(())
}

fn offsite_dest_command(layout: &layout::Layout, value: &str, trace: bool) -> Result<(), String> {
    let path = commands::settings_path(layout);
    let settings = read_settings(&path)?;
    let destination = if value == "off" {
        None
    } else {
        let url = offsite::validate_destination(value)?;
        let password =
            rpassword::prompt_password("rest-server のパスワード: ").map_err(|e| e.to_string())?;
        Some((url, password))
    };
    let updated = offsite::update_destination(
        &settings,
        destination
            .as_ref()
            .map(|(url, password)| (url.as_str(), password.as_str())),
    );
    let temporary = TemporaryWrite::grant(layout, trace)?;
    write_settings(&path, &updated)?;
    temporary.finish(trace)?;
    restart_server(layout, trace)?;
    if let Some((url, _)) = destination {
        if let Some((_, old_url)) = offsite::repo_state(&offsite_state_path(layout))? {
            if let Some(warning) = offsite::destination_warning(Some((&old_url, "present")), &url) {
                terminal_line(&warning, false);
            }
        }
        terminal_line(
            &format!(
                "紙に書く rest-server の URL: {url}\nrest-server を起こす手順: docs/install.md"
            ),
            false,
        );
    } else {
        let kept = offsite::repo_state(&offsite_state_path(layout))?.map(|(_, url)| url);
        if let Some(notice) = offsite::dest_off_notice(kept.as_deref(), &settings) {
            terminal_line(&notice, false);
        }
    }
    Ok(())
}

fn backup_encrypt_command(
    layout: &layout::Layout,
    enabled: bool,
    trace: bool,
) -> Result<(), String> {
    let key = PathBuf::from(format!(r"{}\offsite\key.json", layout.state_dir));
    if !offsite::encryption_allowed(key.exists(), enabled) {
        return Err("鍵がありません。先に offsite-key new を実行してください".into());
    }
    let path = commands::settings_path(layout);
    let settings = read_settings(&path)?;
    let temporary = TemporaryWrite::grant(layout, trace)?;
    write_settings(&path, &offsite::set_encryption(&settings, enabled))?;
    temporary.finish(trace)?;
    restart_server(layout, trace)?;
    terminal_line(
        if enabled {
            "次に取る組から暗号化する。前に取った組は暗号化されないまま残ります。"
        } else {
            "次に取る組から暗号化しない。暗号化した組を戻すには鍵が要ります。"
        },
        false,
    );
    if enabled {
        terminal_line(
            &format!("暗号化していない組の置き場: {}", layout.backup_sets_dir),
            false,
        );
    }
    Ok(())
}

fn offsite_repo_new_command(layout: &layout::Layout, trace: bool) -> Result<(), String> {
    let path = offsite_state_path(layout);
    let Some((_, url)) = offsite::repo_state(&path)? else {
        terminal_line("控えた保管庫は無い", false);
        return Ok(());
    };
    let request = offsite::repo_new_path(layout);
    let temporary = TemporaryWrite::grant(layout, trace)?;
    fs::write(&request, b"new\n").map_err(|e| format!("保管庫の引き継ぎを書けない: {e}"))?;
    run(&offsite::handoff_acl_command(layout, &request), trace)?;
    temporary.finish(trace)?;
    restart_server(layout, trace)?;
    for _ in 0..180 {
        if !request.exists() && offsite::repo_state(&path)?.is_none() {
            terminal_line(&offsite::repo_new_notice(&url), false);
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Err("サーバが保管庫の引き継ぎを完了しませんでした".into())
}

fn main() {
    std::hint::black_box(BUILD_STAMP);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let command = match commands::parse_args(&refs) {
        Ok(command) => command,
        Err(error) => {
            terminal_line(&error, true);
            std::process::exit(2);
        }
    };
    let elevated_child = refs.contains(&"--elevated");
    let result = run_command(&command, &refs);
    if let Err(error) = &result {
        terminal_line(error, true);
    }
    // 起こし直した窓は終わると閉じるので、結果を読めるように Enter を待つ（D22）
    if elevated_child && std::io::stdin().is_terminal() {
        terminal_line("Enter で閉じる", false);
        let _ = std::io::stdin().lock().lines().next();
    }
    if result.is_err() {
        std::process::exit(1);
    }
}

/// 管理者として起こし直す式をサブコマンドごとに組む（純粋。review/code.md R10: last-received の昇格を試験で見る）。
fn elevation_script_for(
    command: &str,
    executable: &str,
    invoking: &str,
    profile: &str,
    downloads: &str,
    refs: &[&str],
) -> String {
    match command {
        "install" => commands::elevation_command(executable, invoking, profile, downloads),
        "password" => commands::password_elevation_command(executable),
        "repair" => commands::repair_elevation_command(executable, profile, downloads),
        "update-check" => commands::update_check_elevation_command(
            executable,
            refs.get(1).is_some_and(|arg| *arg == "on"),
        ),
        "rollback" => commands::elevation_script(executable, &["rollback", "--elevated"]),
        "backup-dir" => commands::backup_dir_elevation_command(
            executable,
            refs.get(1).copied().unwrap_or_default(),
        ),
        "close-folder" => commands::close_folder_elevation_command(
            executable,
            refs.get(1).copied().unwrap_or_default(),
        ),
        "last-received" => commands::elevation_script(executable, &["last-received", "--elevated"]),
        _ => commands::uninstall_elevation_command(executable),
    }
}

fn run_command(command: &str, refs: &[&str]) -> Result<(), String> {
    let version = env!("ASHIATO_VERSION");
    let selected = layout::for_version(version);
    let profile = commands::arg_value(refs, "--profile")
        .map(ToOwned::to_owned)
        .or_else(|| std::env::var("USERPROFILE").ok())
        .ok_or("本人のプロファイルの場所を読めない")?;
    let downloads = commands::arg_value(refs, "--downloads")
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| user_downloads(&profile));
    let downloads = test_hook!("DOWNLOADS_DIR").unwrap_or(downloads);
    let trace = test_hook!("TRACE").as_deref() == Some("1");
    if trace {
        let trace_command = if command == "password" {
            "credential-update"
        } else {
            command
        };
        terminal_line(&format!("command={trace_command}"), false);
    }
    let executable = std::env::current_exe()
        .map_err(|error| format!("インストーラの場所を読めない: {error}"))?
        .display()
        .to_string();
    // 上がる前に本人を控え、自分を管理者として 1 回だけ起こし直す（D22。review R3）
    let invoking = current_user_sid()?;
    // 試験の差し込み `ELEVATION=deny` は、断られたときと同じく `Start-Process` が失敗する式で、
    // 本物の起こし直しの道（relaunch_elevated と式の失敗の扱い）を通す（review R37）
    if test_hook!("ELEVATION").as_deref() == Some("deny") {
        return relaunch_elevated(&commands::denied_elevation_script(&[command, "--elevated"]));
    }
    if commands::elevation_count(is_elevated()) == 1 {
        let script = match command {
            "offsite-key" | "offsite-dest" | "offsite-repo" | "backup-encrypt" => {
                let mut elevated_args = refs.to_vec();
                elevated_args.push("--elevated");
                commands::elevation_script(&executable, &elevated_args)
            }
            "backup-decrypt" => {
                let mut owned_args = refs.iter().map(ToString::to_string).collect::<Vec<_>>();
                for index in [1, 2] {
                    if let Some(path) = owned_args.get_mut(index) {
                        let absolute = std::path::absolute(&*path)
                            .map_err(|error| format!("backup-decrypt の場所を読めない: {error}"))?;
                        *path = absolute.display().to_string();
                    }
                }
                let mut elevated_args = owned_args.iter().map(String::as_str).collect::<Vec<_>>();
                elevated_args.push("--elevated");
                commands::elevation_script(&executable, &elevated_args)
            }
            _ => elevation_script_for(command, &executable, &invoking, &profile, &downloads, refs),
        };
        return relaunch_elevated(&script);
    }
    if command == "last-received" {
        let settings = read_settings(&commands::settings_path(&selected))?;
        let owner = read_settings(&commands::owner_settings_path(&selected))?;
        let generated = secrets::InstallSecrets::from_settings(
            &settings,
            &owner,
            secrets::new_admin_password(),
        )?;
        let command = commands::last_received_command(&commands::server_executable(&selected));
        let output = Command::new(&command.program)
            .args(&command.args)
            .env("DATABASE_OWNER_URL", generated.owner_url(&selected))
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("{} を起こせない: {error}", command.program))?;
        if !output.status.success() {
            return Err(format!(
                "{} が失敗した: {}",
                command.line(),
                output_tail(&output)
            ));
        }
        std::io::stdout()
            // サーバは Rust の子で、窓のコード頁に依らず UTF-8 で書く。窓のコード頁を先に見ると、`まだ` の行が
            // cp932 として読めてしまい化ける（review/code.md R41）。UTF-8 を先に見る読みを使う
            .write_all(console::decode_tail_output(&output.stdout).as_bytes())
            .map_err(|error| format!("結果を表示できない: {error}"))?;
        return Ok(());
    }
    match command {
        "repair" => {
            repair(&selected, &profile, &downloads, trace).map(|()| show_outside_places(&selected))
        }
        // 印が無ければ何も替えない（ACL にも触らない）。あれば退避を読み・消すので一時の書きを足す
        "rollback" if !update_stage_path(&selected).exists() => rollback(&selected, trace),
        "rollback" => with_temporary_write(&selected, trace, || rollback(&selected, trace)),
        "install" => install(
            &selected,
            &Identity {
                owner: commands::arg_value(refs, "--owner-sid")
                    .map_or_else(|| invoking.clone(), ToOwned::to_owned),
                invoking,
            },
            &profile,
            &downloads,
            trace,
            true,
            "install",
        )
        .map(|()| show_outside_places(&selected)),
        "close-folder" => close_folder(&selected, refs.get(1).copied().unwrap_or_default(), trace),
        "password" => password(&selected, trace),
        "uninstall" => uninstall(&selected, trace),
        "backup-dir" => select_backup_dir(
            &selected,
            refs.get(1).copied().unwrap_or_default(),
            &invoking,
            trace,
        ),
        "offsite-key" => offsite_key_command(&selected, refs, trace),
        "offsite-dest" => {
            offsite_dest_command(&selected, refs.get(1).copied().unwrap_or_default(), trace)
        }
        "backup-encrypt" => {
            backup_encrypt_command(&selected, refs.get(1).copied() == Some("on"), trace)
        }
        "offsite-repo" => offsite_repo_new_command(&selected, trace),
        "backup-decrypt" => {
            let input = Path::new(refs.get(1).copied().unwrap_or_default());
            let output = Path::new(refs.get(2).copied().unwrap_or_default());
            terminal_line("紙の鍵を入力してください", false);
            let entered =
                rpassword::read_password().map_err(|_| "鍵を読み取れません".to_owned())?;
            offsite::decrypt_backup_set(input, output, &entered)
        }
        "update-check" => update_check(
            &selected,
            refs.get(1).is_some_and(|arg| *arg == "on"),
            trace,
        ),
        _ => Err(format!("{command} の口はありません")),
    }
}

#[cfg(test)]
mod tests {
    // Scenario: 修復は、実行ファイルを置き換えうるので署名ファイルを確かめる
    // 確かめが落ちたら、サービスの停止・秘密の作り直し（rewrite）を呼ばずに止まる（review/code.md R23。D26（仮））
    #[test]
    fn st64_guard_repair_stops_before_rewriting_when_signature_fails() {
        let mut rewritten = false;
        let result = super::repair_in_order(
            true,
            || {
                Err(super::install_guard::refusal_message(
                    "0.1.0",
                    "署名ファイルが無い",
                ))
            },
            || {
                rewritten = true;
                Ok(())
            },
        );
        let error = result.expect_err("確かめが落ちたら repair は止まる");
        assert!(
            error.starts_with("正式版 0.1.0 は入りませんでした。"),
            "{error}"
        );
        assert!(!rewritten, "確かめが落ちたのに秘密を作り直した");
    }
    #[test]
    fn st64_guard_repair_rewrites_after_signature_passes() {
        let order = std::cell::RefCell::new(Vec::new());
        super::repair_in_order(
            true,
            || {
                order.borrow_mut().push("verify");
                Ok(())
            },
            || {
                order.borrow_mut().push("rewrite");
                Ok(())
            },
        )
        .expect("確かめが通れば repair は進む");
        assert_eq!(order.into_inner(), ["verify", "rewrite"]);
    }
    #[test]
    fn st64_guard_repair_not_needed_checks_nothing() {
        let result = super::repair_in_order(
            false,
            || panic!("要らない repair は確かめない"),
            || panic!("要らない repair は書き換えない"),
        );
        assert!(result
            .expect_err("要らない")
            .starts_with("repair は要りません"));
    }
    use super::{
        expand_downloads_shell_folder, postgres_url_role, reg_query_value, run_detached, Duration,
        Instant, SetupCommand,
    };
    #[cfg(unix)]
    use tempfile::TempDir;

    #[cfg(unix)]
    #[test]
    fn st58_record_rollback_reads_pending_exit_five_without_stdout_json() {
        use std::os::unix::fs::PermissionsExt;
        let temp = TempDir::new().expect("一時の試験置き場");
        let server = temp.path().join("ashiato-server");
        std::fs::write(&server, "#!/bin/sh\necho server-log\nprintf '{\"result\":\"rolled_back\"}\\n' > \"${10}\"\nexit 5\n").expect("偽サーバ");
        std::fs::set_permissions(&server, std::fs::Permissions::from_mode(0o755)).expect("実行権");
        let pending = temp.path().join("history-pending.jsonl");
        let command = crate::commands::rollback_history_command(
            &server,
            &pending,
            "0.5.0",
            "0.4.0",
            "startup-failed",
            None,
            None,
        );
        assert!(
            super::record_rollback(&command, "postgres://owner@127.0.0.1:1/ashiato", false)
                .expect("record-rollback")
        );
        let lines = std::fs::read_to_string(pending).expect("控え");
        assert_eq!(lines.lines().count(), 1);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(lines.trim()).expect("JSON 行")["result"],
            "rolled_back"
        );
    }

    #[test]
    fn st58_update_failure_reason_reads_migrate_machine_line() {
        let (_, reason) = super::update_failure_reason(
            "移行に失敗した: error: kind=migrate_failed version=202611152200_x sqlstate=23505",
            "0.4.0",
            None,
        );
        assert_eq!(reason.kind, "aborted");
        assert_eq!(reason.failed_version, "202611152200_x");
        assert_eq!(reason.sqlstate.as_deref(), Some("23505"));
        let (result, reason) =
            super::update_failure_reason("移行に失敗した: error: kind=db_ahead", "0.4.0", None);
        assert_eq!(result, "not_applied");
        assert_eq!(reason.kind, "db_ahead");
        let state = serde_json::json!({
            "migrate_kind": "db_ahead",
            "migrate_version": "V3",
        });
        let (result, reason) = super::update_failure_reason(
            "移行に失敗した: 最後の五行には種別が無い",
            "0.4.0",
            Some(&state),
        );
        assert_eq!(result, "not_applied");
        assert_eq!(reason.kind, "db_ahead");
        assert_eq!(reason.failed_version, "V3");
    }

    #[test]
    fn st58_update_failure_reason_marks_stop_before_migration_not_applied() {
        let (result, reason) =
            super::update_failure_reason("更新を移行の段で停止しました", "0.4.0", None);
        assert_eq!(result, "not_applied");
        assert_eq!(reason.kind, "aborted");
    }

    #[test]
    fn st58_legacy_server_version_comes_from_the_registered_display_version() {
        let output = "\r\nHKEY_LOCAL_MACHINE\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\ashiato\r\n    DisplayVersion    REG_SZ    0.4.0-dev.20261109\r\n";
        assert_eq!(
            super::display_version_from_reg_output(output).as_deref(),
            Some("0.4.0-dev.20261109")
        );
        assert_eq!(
            super::display_version_from_reg_output("    DisplayVersion    REG_SZ    not-a-version"),
            None
        );
    }

    #[test]
    fn st58_only_legacy_server_version_rejection_uses_compatibility_version() {
        assert!(super::is_legacy_version_rejection(
            "Error: 知らない引数: --version（使えるのは migrate だけ）"
        ));
        assert!(!super::is_legacy_version_rejection(
            "Error: database connection failed"
        ));
    }

    #[cfg(unix)]
    fn st58_program_tree(program: &std::path::Path, files: &[(&str, &str)]) {
        for (name, body) in files {
            let path = program.join(name);
            std::fs::create_dir_all(path.parent().expect("親")).expect("置き場");
            std::fs::write(path, body).expect("ファイル");
        }
    }

    #[cfg(unix)]
    fn st58_read(path: std::path::PathBuf) -> String {
        std::fs::read_to_string(path).expect("読める")
    }

    // Scenario: 戻した後の「アプリと機能」の版とプログラムの置き場は前の版
    #[cfg(unix)]
    #[test]
    fn st58_restore_program_files_moves_new_aside_and_returns_previous() {
        let temp = TempDir::new().expect("一時の置き場");
        let program = temp.path();
        st58_program_tree(
            program,
            &[
                ("ashiato-server.exe", "new"),
                ("only-new.dll", "new"),
                ("previous/ashiato-server.exe", "old"),
                ("previous/pgsql/bin/psql.exe", "old"),
            ],
        );
        let mut marks = Vec::new();
        super::restore_program_files(program, "program_swapped", true, |stage| {
            marks.push(stage.to_owned());
            Ok(())
        })
        .expect("戻す");
        assert_eq!(
            marks,
            ["program_restoring", "program_returning", "program_restored"]
        );
        assert_eq!(st58_read(program.join("ashiato-server.exe")), "old");
        assert_eq!(st58_read(program.join("pgsql/bin/psql.exe")), "old");
        assert!(!program.join("only-new.dll").exists());
        assert_eq!(st58_read(program.join("failed/ashiato-server.exe")), "new");
        assert_eq!(st58_read(program.join("failed/only-new.dll")), "new");
    }

    // Scenario: 更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる
    // Q10: 前の版が待ち受けを開いたら、落ちた DB を直ちに消す
    #[test]
    fn st58_plan_rollback_drops_failed_db_once_previous_listens() {
        let mut dropped = 0;
        let result = super::drop_failed_databases_once_listening(
            || true,
            || {
                dropped += 1;
                Ok(())
            },
        );
        assert_eq!(result, Ok(true));
        assert_eq!(dropped, 1);
    }

    // Q10: 前の版が待ち受けを開かなければ、落ちた DB を消さない（次に更新が通ったときに消える）
    #[test]
    fn st58_plan_rollback_keeps_failed_db_when_previous_does_not_listen() {
        let mut dropped = 0;
        let result = super::drop_failed_databases_once_listening(
            || false,
            || {
                dropped += 1;
                Ok(())
            },
        );
        assert_eq!(result, Ok(false));
        assert_eq!(dropped, 0);
    }

    // 落ちた DB を消せなければ、戻しを終えずに誤りを返す（印は段 `restored` のまま残り、やり直せる）
    #[test]
    fn st58_plan_rollback_reports_failed_db_drop_error() {
        let result =
            super::drop_failed_databases_once_listening(|| true, || Err("消せない".into()));
        assert_eq!(result, Err("消せない".to_owned()));
    }

    // 前の版を戻す途中で落ちた回の再開は、戻した前の版を failed へ動かさず、前回の failed も消さない（R53）
    #[cfg(unix)]
    #[test]
    fn st58_restore_program_files_resume_while_returning_keeps_previous_and_failed() {
        let temp = TempDir::new().expect("一時の置き場");
        let program = temp.path();
        st58_program_tree(
            program,
            &[
                ("ashiato-server.exe", "old"),
                ("previous/pgsql/bin/psql.exe", "old"),
                ("failed/ashiato-server.exe", "new"),
            ],
        );
        let mut marks = Vec::new();
        super::restore_program_files(program, "program_returning", true, |stage| {
            marks.push(stage.to_owned());
            Ok(())
        })
        .expect("再開");
        assert_eq!(marks, ["program_restored"]);
        assert_eq!(st58_read(program.join("ashiato-server.exe")), "old");
        assert_eq!(st58_read(program.join("pgsql/bin/psql.exe")), "old");
        assert_eq!(st58_read(program.join("failed/ashiato-server.exe")), "new");
    }

    // 新しい版を退ける途中で落ちた回の再開は、残りの新しい版を退けてから前の版を戻す（R53）
    #[cfg(unix)]
    #[test]
    fn st58_restore_program_files_resume_while_restoring_finishes_moving_new_aside() {
        let temp = TempDir::new().expect("一時の置き場");
        let program = temp.path();
        st58_program_tree(
            program,
            &[
                ("only-new.dll", "new"),
                ("failed/ashiato-server.exe", "new"),
                ("previous/ashiato-server.exe", "old"),
            ],
        );
        super::restore_program_files(program, "program_restoring", true, |_| Ok(())).expect("再開");
        assert_eq!(st58_read(program.join("ashiato-server.exe")), "old");
        assert!(!program.join("only-new.dll").exists());
        assert_eq!(st58_read(program.join("failed/only-new.dll")), "new");
        assert_eq!(st58_read(program.join("failed/ashiato-server.exe")), "new");
    }

    // 前の版を previous へ移す途中で止まった（段 moved・program_moved 無し）回の戻しは、
    // program に残った前の版を failed へ動かさず、previous の分を戻して揃える（R18・R64）
    #[cfg(unix)]
    #[test]
    fn st58_restore_program_files_partial_move_keeps_unmoved_previous() {
        let temp = TempDir::new().expect("一時の置き場");
        let program = temp.path();
        st58_program_tree(
            program,
            &[
                ("ashiato-server.exe", "old"),
                ("pgsql/bin/psql.exe", "old"),
                ("previous/ashiato-updater.exe", "old"),
            ],
        );
        let mut marks = Vec::new();
        super::restore_program_files(program, "moved", false, |stage| {
            marks.push(stage.to_owned());
            Ok(())
        })
        .expect("戻す");
        assert_eq!(marks, ["program_returning", "program_restored"]);
        assert_eq!(st58_read(program.join("ashiato-server.exe")), "old");
        assert_eq!(st58_read(program.join("pgsql/bin/psql.exe")), "old");
        assert_eq!(st58_read(program.join("ashiato-updater.exe")), "old");
        assert!(!program.join("failed").exists());
    }

    // 移し終えて新しい版を置く途中で止まった（段 moved・program_moved あり）回は、
    // program の新しい版を failed へ退けてから前の版を戻す（R64）
    #[cfg(unix)]
    #[test]
    fn st58_restore_program_files_moved_after_full_move_sets_new_aside() {
        let temp = TempDir::new().expect("一時の置き場");
        let program = temp.path();
        st58_program_tree(
            program,
            &[
                ("ashiato-server.exe", "new"),
                ("previous/ashiato-server.exe", "old"),
                ("previous/ashiato-updater.exe", "old"),
            ],
        );
        let mut marks = Vec::new();
        super::restore_program_files(program, "moved", true, |stage| {
            marks.push(stage.to_owned());
            Ok(())
        })
        .expect("戻す");
        assert_eq!(
            marks,
            ["program_restoring", "program_returning", "program_restored"]
        );
        assert_eq!(st58_read(program.join("ashiato-server.exe")), "old");
        assert_eq!(st58_read(program.join("ashiato-updater.exe")), "old");
        assert_eq!(st58_read(program.join("failed/ashiato-server.exe")), "new");
    }

    // 段 program_restored では入れ替えを飛ばす（R63）
    #[cfg(unix)]
    #[test]
    fn st58_restore_program_files_skips_when_program_restored() {
        let temp = TempDir::new().expect("一時の置き場");
        let program = temp.path();
        st58_program_tree(
            program,
            &[
                ("ashiato-server.exe", "old"),
                ("failed/ashiato-server.exe", "new"),
            ],
        );
        let mut marks = Vec::new();
        super::restore_program_files(program, "program_restored", true, |stage| {
            marks.push(stage.to_owned());
            Ok(())
        })
        .expect("何もしない");
        assert!(marks.is_empty());
        assert_eq!(st58_read(program.join("ashiato-server.exe")), "old");
        assert_eq!(st58_read(program.join("failed/ashiato-server.exe")), "new");
    }

    // 再開で終えた戻しも、落ちたときの分類（待ち受けを開かなかった）で更新の記録を書く（R61）
    #[test]
    fn st58_resumed_rollback_outcome_keeps_recorded_reason() {
        let state = serde_json::json!({
            "from_version": "0.4.0",
            "to_version": "0.5.0",
            "outcome_result": "rolled_back",
            "outcome_reason": {"kind": "server_not_listening", "failed_version": "0.4.0", "sqlstate": null},
        });
        let (result, reason) = super::outcome_from_state(&state, true);
        assert_eq!(result, "rolled_back");
        assert_eq!(reason.kind, "server_not_listening");
        let crashed = serde_json::json!({"from_version": "0.4.0", "to_version": "0.5.0"});
        assert_eq!(super::outcome_from_state(&crashed, false).0, "not_applied");
        assert_eq!(super::outcome_from_state(&crashed, true).0, "rolled_back");
    }

    // 2 つの改名は 1 つの取引（R56）
    #[test]
    fn st58_database_swap_renames_in_one_transaction() {
        let sql = super::database_swap_sql("ashiato_failed_1");
        let begin = sql.find("BEGIN;").expect("BEGIN");
        let first = sql.find("RENAME TO ashiato_failed_1").expect("1 つ目");
        let second = sql
            .find("ashiato_restore RENAME TO ashiato;")
            .expect("2 つ目");
        let commit = sql.find("COMMIT;").expect("COMMIT");
        assert!(begin < first && first < second && second < commit);
    }

    #[test]
    fn st58_update_stage_distinguishes_program_exchange_directions() {
        assert_eq!(
            super::update_plan::update_stage("program_swapped"),
            Some(super::update_plan::UpdateStage::Swapped)
        );
        assert_eq!(
            super::update_plan::update_stage("program_restored"),
            Some(super::update_plan::UpdateStage::Swapped)
        );
    }

    #[test]
    fn st58_resumed_rollback_keeps_migration_failure_details() {
        // Scenario: 待ち受けを開かずに戻すと、更新の履歴に当てた版の名前を持つ戻したの 1 行が足される
        let state = serde_json::json!({
            "from_version": "0.4.0",
            "to_version": "0.5.0",
            "migrate_exit_code": 1,
            "migrate_version": "202611152200_x",
            "migrate_sqlstate": "23505",
        });
        let command = super::rollback_history_command_from_state(
            std::path::Path::new("failed/ashiato-server.exe"),
            std::path::Path::new("history-pending.jsonl"),
            &state,
            "0.4.0",
        );
        assert!(command
            .args
            .windows(2)
            .any(|args| args == ["--kind", "migration-failed"]));
        assert!(command
            .args
            .windows(2)
            .any(|args| args == ["--failed-version", "202611152200_x"]));
        assert!(command
            .args
            .windows(2)
            .any(|args| args == ["--sqlstate", "23505"]));
    }

    #[test]
    fn st58_rewriting_stage_keeps_program_moved_mark() {
        // Scenario: 更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる
        // 段 moved で移し終えた印は、段を書き直しても残る（消えると戻しが新しい版を前の版とみなす）
        let previous = serde_json::json!({"stage": "moved", "program_moved": true, "migrate_sqlstate": "23505"});
        let mut value = serde_json::json!({"stage": "moved"});
        super::carry_update_stage_fields(&previous, &mut value);
        assert_eq!(value["program_moved"], true);
        assert_eq!(value["migrate_sqlstate"], "23505");
        assert_eq!(value["stage"], "moved");

        let mut fresh = serde_json::json!({"stage": "moved"});
        super::carry_update_stage_fields(&serde_json::json!({"stage": "moved"}), &mut fresh);
        assert!(fresh["program_moved"].is_null());
    }

    #[cfg(unix)]
    #[test]
    fn st58_migrate_failure_stage_write_is_atomic() {
        // Scenario: 更新の移行が落ちると、退避から DB を戻し、前の版のサーバが起きる
        let directory = tempfile::tempdir().expect("一時の更新印");
        let path = directory.path().join("state.json");
        let value = serde_json::json!({"stage": "migrating"});
        super::write_update_stage_value(&path, &value).expect("原子的に更新印を書く");
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&std::fs::read(&path).expect("更新印"))
                .expect("完全な JSON")["stage"],
            "migrating"
        );
        assert!(!directory.path().join("state.json.writing").exists());
    }

    #[test]
    fn st58_rollback_trace_role_comes_from_the_connection_used() {
        // 合言葉の入った URL を字面で書かない（tools/check-db-secret.sh）。役割と合言葉を組み立てて渡す
        let with_secret = |role: &str| format!("postgres://{role}{}127.0.0.1/ashiato", ":x@");
        assert_eq!(
            postgres_url_role(&with_secret("ashiato_owner")),
            Some("ashiato_owner")
        );
        assert_eq!(postgres_url_role(&with_secret("ashiato")), Some("ashiato"));
        assert_eq!(
            postgres_url_role("postgres://ashiato@127.0.0.1/ashiato"),
            Some("ashiato")
        );
    }

    // Scenario: コード頁 932 で書いた日本語のダウンロードの場所を、同じ文字として読む
    #[cfg(windows)]
    #[test]
    fn ch14_downloads_read_in_code_page_932() {
        // `python3 -c "print('    {374DE290-123F-4565-9164-39C4925E467B}    REG_EXPAND_SZ    %USERPROFILE%\\ダウンロード'.encode('cp932').hex(' '))"`
        let name = "{374DE290-123F-4565-9164-39C4925E467B}";
        let mut bytes = format!("    {name}    REG_EXPAND_SZ    %USERPROFILE%\\").into_bytes();
        bytes.extend([
            0x83, 0x5f, 0x83, 0x45, 0x83, 0x93, 0x83, 0x8d, 0x81, 0x5b, 0x83, 0x68,
        ]);
        let text = ashiato_setup::console::decode_value_with_code_page(&bytes, 932);
        assert_eq!(
            super::downloads_from_reg_output(Some(&text), name, r"C:\Users\足跡"),
            r"C:\Users\足跡\ダウンロード"
        );
        // D:\凜子: cp932 の並びが UTF-8 としても正しい（UTF-8 で読むと D:\꣎q。review/code.md R1）
        let mut bytes = format!("    {name}    REG_EXPAND_SZ    D:\\").into_bytes();
        bytes.extend([0xea, 0xa3, 0x8e, 0x71]);
        let text = ashiato_setup::console::decode_value_with_code_page(&bytes, 932);
        assert_eq!(
            super::downloads_from_reg_output(Some(&text), name, r"C:\Users\足跡"),
            r"D:\凜子"
        );
    }

    #[test]
    fn st55_run_does_not_wait_for_a_descendant_holding_its_output_handles() {
        // Scenario: 設定を退けて止まった後に repair すると、記録を残したままログインできる
        // pg_ctl は PostgreSQL を子として起こす。子が標準出力・標準エラーを継承しても、親の終了だけを待つ。
        let command = if cfg!(windows) {
            SetupCommand::new(
                "cmd.exe",
                [
                    "/C",
                    "start \"\" /B powershell.exe -NoProfile -NonInteractive -Command \"Start-Sleep -Seconds 2\"",
                ],
            )
        } else {
            SetupCommand::new("sh", ["-c", "sleep 2 &"])
        };
        let started = Instant::now();
        run_detached(&command, false).expect("親の command は子を待たずに終わる");
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "子孫が標準ハンドルを持つため親の終了を待った"
        );
    }

    #[test]
    fn st55_expands_userprofile_downloads_value() {
        assert_eq!(
            expand_downloads_shell_folder(r"%USERPROFILE%\Downloads", r"C:\Users\A"),
            r"C:\Users\A\Downloads"
        );
    }

    #[test]
    fn st55_expands_onedrive_downloads_without_changing_inbox() {
        assert_eq!(
            expand_downloads_shell_folder(r"%USERPROFILE%\OneDrive\Downloads", r"C:\Users\A"),
            r"C:\Users\A\OneDrive\Downloads"
        );
    }

    #[test]
    fn st55_inbox_reads_downloads_value_with_spaces() {
        // 空白を含むダウンロードの場所を途中で切らない（review R24）
        let output = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders\r\n    {374DE290-123F-4565-9164-39C4925E467B}    REG_EXPAND_SZ    D:\\My Files\\Downloads\r\n";
        assert_eq!(
            reg_query_value(output, "{374DE290-123F-4565-9164-39C4925E467B}").as_deref(),
            Some(r"D:\My Files\Downloads")
        );
        let plain =
            "    {374DE290-123F-4565-9164-39C4925E467B}    REG_SZ    %USERPROFILE%\\Downloads";
        assert_eq!(
            reg_query_value(plain, "{374DE290-123F-4565-9164-39C4925E467B}").as_deref(),
            Some(r"%USERPROFILE%\Downloads")
        );
        assert_eq!(reg_query_value("nothing", "{374DE290}"), None);
    }

    #[test]
    // Scenario: インストーラの last-received は昇格後にサーバの同じサブコマンドを組む
    fn st64_setup_last_received_builds_server_command() {
        use ashiato_setup::commands;
        use std::path::Path;
        let command = commands::last_received_command(Path::new(r"C:\ashiato\ashiato-server.exe"));
        assert_eq!(command.args, vec!["last-received"]);
        assert!(command.program.ends_with("ashiato-server.exe"));
        // 昇格の命令: 自分を last-received --elevated で起こし直す（削除や他のサブコマンドに替わると落ちる。review/code.md R10）
        let exe = r"C:\setup\ashiato-setup.exe";
        let script = super::elevation_script_for(
            "last-received",
            exe,
            "S-1-5-21-1",
            r"C:\Users\u",
            r"C:\Users\u\Downloads",
            &["last-received"],
        );
        assert_eq!(
            script,
            commands::elevation_script(exe, &["last-received", "--elevated"])
        );
        assert!(script.contains("-Verb RunAs"), "{script}");
        assert!(!script.contains("uninstall"), "{script}");
        // 選ばれなければ既定の枝（消す）へ落ちるので、close-folder も枝ごと見る
        let place = r"E:\ashiato-backups\sets";
        assert_eq!(
            super::elevation_script_for(
                "close-folder",
                exe,
                "S",
                "P",
                "D",
                &["close-folder", place]
            ),
            commands::close_folder_elevation_command(exe, place)
        );
    }
}
