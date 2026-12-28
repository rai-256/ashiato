// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! サーバの起動を、**実行ファイルを起動して**確かめる（ST28 / design D4）。
//! 管理者・所有者の接続ではサーバは起動せず、終了コード 2 と理由の種別（値ではなく種別）で終わる。
#![allow(clippy::unwrap_used)]
// この試験は実行ファイルを起こして手元の DB に繋ぎ、偽の pg_dump を unix の実行の権限で作る（`PermissionsExt`）ので、
// Linux の CI と手元でだけ走る。部品の一部（`CustomServerBinary`・`PathBuf` の取り込み）が `cfg(unix)` で、
// Windows の target では組めない。Windows 向けの clippy（`--all-targets`。ci.yml の collector-windows の job）が
// このファイルで落ちないよう、ファイルごと unix に限る（ST55 Task 13 の ea3988d80 で足した。review R68）
#![cfg(unix)]

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::process::{Command, Output};

fn env(name: &str) -> String {
    // 接続先の URL は port だけ、この worktree の DB のものにする（`.env` の port は main の DB）
    if matches!(name, "DATABASE_URL" | "DATABASE_OWNER_URL") {
        return with_worktree_port(&raw_env(name));
    }
    raw_env(name)
}

fn raw_env(name: &str) -> String {
    std::env::var(name)
        .unwrap_or_else(|_| panic!("{name} が無い。.env を読み込む（set -a; . ./.env; set +a）"))
}

#[cfg(unix)]
struct CustomServerBinary {
    path: PathBuf,
}

#[cfg(unix)]
fn custom_server_binary() -> CustomServerBinary {
    custom_server_binary_with_version(&custom_server_version())
}

/// 渡した版番号で組んだサーバ。**版ごとにプロセスの中で 1 回だけ**組み、置き場も版ごとに固定の 1 か所
/// （cargo が統合試験に渡す `CARGO_TARGET_TMPDIR` の下。TMPDIR の外で、走らせ直すと増分で組む。final review R3）。
fn custom_server_binary_with_version(version: &str) -> CustomServerBinary {
    static BUILT: std::sync::Mutex<Vec<(String, PathBuf)>> = std::sync::Mutex::new(Vec::new());
    let mut built = BUILT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, path)) = built.iter().find(|(v, _)| v == version) {
        return CustomServerBinary { path: path.clone() };
    }
    let slug: String = version
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("custom-server-{slug}"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let build = Command::new("cargo")
        .args([
            "build",
            "-q",
            "-p",
            "ashiato-server",
            "--bin",
            "ashiato-server",
        ])
        .current_dir(&root)
        .env("ASHIATO_BUILD_VERSION", version)
        .env("CARGO_TARGET_DIR", &target)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "カスタム版のサーバを組めない: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let path = target.join("debug/ashiato-server");
    built.push((version.to_owned(), path.clone()));
    CustomServerBinary { path }
}

#[cfg(unix)]
fn custom_server_version() -> String {
    format!("{}-beta.2", env!("CARGO_PKG_VERSION"))
}

/// Scenario: 配る組み立てで画面が無ければ、サーバの組み立てが失敗する
#[test]
fn st52_bin_release_needs_web() {
    let target = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let build = Command::new("cargo")
        .args(["build", "-q", "-p", "ashiato-server"])
        .current_dir(root)
        .env("ASHIATO_RELEASE", "1")
        .env_remove("ASHIATO_WEB_DIST")
        .env("CARGO_TARGET_DIR", target.path())
        .output()
        .unwrap();
    assert!(!build.status.success(), "画面なしの配る組み立てが成功した");
}

/// URL の `@<host>:<port>/` の port を、この worktree の DB のものに差し替える。
/// port は `tools/ports.sh`（規則の唯一の持ち主。`testdb.rs` も同じく呼ぶ）から得る。
fn with_worktree_port(url: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new("bash")
        .args(["-c", r#". tools/ports.sh && printf %s "$ASHIATO_DB_PORT""#])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "tools/ports.sh が port を決められない: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let port: u16 = String::from_utf8_lossy(&out.stdout).parse().unwrap();
    let at = url.rfind('@').unwrap();
    let rest = &url[at + 1..];
    let slash = rest.find('/').unwrap();
    let host = rest[..slash]
        .rsplit_once(':')
        .map_or(&rest[..slash], |(h, _)| h);
    format!("{}@{host}:{port}{}", &url[..at], &rest[slash..])
}

/// 所有者の URL の「ユーザ:合言葉」だけを差し替えた URL（接続先の host / port / DB は同じ）。
fn url_as(user: &str, password: &str) -> String {
    let owner = env("DATABASE_OWNER_URL");
    let (scheme, rest) = owner.split_once("://").unwrap();
    let (_, host) = rest.split_once('@').unwrap();
    format!("{scheme}://{user}:{password}@{host}")
}

/// 与えた接続先でサーバを起動する。**拒まれなければ待ち続けるので、拒まれない場合に備えて 30 秒で殺す。**
fn start_with(database_url: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ashiato-server"))
        .env_clear()
        .env("DATABASE_URL", database_url)
        .env("API_TOKEN", "test-token-0123456789abcdef")
        .env("WEB_PASSWORD", TEST_WEB_PASSWORD)
        .env("WEB_SESSION_KEY", TEST_SESSION_KEY)
        .env("BIND", "127.0.0.1:0")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while child.try_wait().unwrap().is_none() {
        if std::time::Instant::now() > deadline {
            child.kill().unwrap();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    child.wait_with_output().unwrap()
}

fn assert_refused(out: &Output, reason: &str) {
    assert_eq!(out.status.code(), Some(2), "終了コードが 2 でない");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("kind=db_role") && stderr.contains(&format!("reason={reason}")),
        "標準エラーに種別が無い: {stderr}"
    );
    // 合言葉と接続先は出さない
    let all = format!("{stderr}{}", String::from_utf8_lossy(&out.stdout));
    for name in ["POSTGRES_PASSWORD", "OWNER_DB_PASSWORD"] {
        let value = env(name);
        assert!(!all.contains(&value), "{name} の値が出ている");
    }
}

/// Scenario: 管理者の接続ではサーバが起動しない
/// Scenario: 所有者の接続ではサーバが起動しない
#[test]
fn server_startup_refuses_privileged_role() {
    // 表が無いと所有者の拒否を見られないので、先に移行を当てる（本物と同じ手順）
    migrate_as_owner();

    let admin = url_as(
        &std::env::var("POSTGRES_USER").unwrap_or_else(|_| "ashiato".into()),
        &env("POSTGRES_PASSWORD"),
    );
    assert_refused(&start_with(&admin), "superuser");
    assert_refused(&start_with(&env("DATABASE_OWNER_URL")), "table_owner");

    // 所有者の役割を付けられた役割も所有者と同じに扱う（code-verify R16）。
    // 本物の ashiato_app に付けると並走する試験が拒まれるので、使い捨ての役割で見る
    let member = format!("ashiato_member_{}", std::process::id());
    let pw = format!("pw-{}", uuid::Uuid::new_v4().simple());
    let as_admin = |sql: String| {
        let admin = admin.clone();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async move {
                let pool = sqlx::PgPool::connect(&admin).await.unwrap();
                sqlx::raw_sql(&sql).execute(&pool).await.unwrap();
            });
    };
    as_admin(format!(
        "DROP ROLE IF EXISTS {member}; CREATE ROLE {member} LOGIN PASSWORD '{pw}';
         GRANT ashiato_owner TO {member};"
    ));
    let out = start_with(&url_as(&member, &pw));
    as_admin(format!("DROP ROLE {member}"));
    assert_refused(&out, "owner_member");
}

const TEST_TOKEN: &str = "test-token-0123456789abcdef";
const TEST_WEB_PASSWORD: &str = "test-web-password-0123456789";
const TEST_SESSION_KEY: &str = "test-session-key-0123456789";

fn server_cmd() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ashiato-server"));
    // 設定の置き場が無い起動拒否は、作業ディレクトリの logs/server に書く。
    // 試験の作業ディレクトリ（crates/server）に書き残さないよう、target の下で起こす。
    let cwd = Path::new(env!("CARGO_TARGET_TMPDIR")).join("server_startup");
    std::fs::create_dir_all(&cwd).unwrap();
    c.current_dir(cwd)
        .env_clear()
        .env("API_TOKEN", TEST_TOKEN)
        .env("WEB_PASSWORD", TEST_WEB_PASSWORD)
        .env("WEB_SESSION_KEY", TEST_SESSION_KEY)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    c
}

/// 終わるまで待つ（30 秒で殺す）。
fn wait_exit(mut child: std::process::Child) -> Output {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while child.try_wait().unwrap().is_none() {
        if std::time::Instant::now() > deadline {
            child.kill().unwrap();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    child.wait_with_output().unwrap()
}

fn assert_kind_refused(out: &Output, kind: &str) {
    assert_eq!(out.status.code(), Some(2), "終了コードが 2 でない");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&format!("kind={kind}")),
        "標準エラーに種別 {kind} が無い: {stderr}"
    );
}

/// 移行を当てる。**この binary の試験は並列に走るので、移行は 1 本ずつ**（同じ DB に同時に当てると落ちる）。
fn migrate_as_owner() {
    static MIGRATING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = MIGRATING.lock().unwrap_or_else(|e| e.into_inner());
    let m = Command::new(env!("CARGO_BIN_EXE_ashiato-server"))
        .arg("migrate")
        .env_clear()
        .env("DATABASE_OWNER_URL", env("DATABASE_OWNER_URL"))
        .env("MIGRATE_BACKUP", "off") // 試験の DB は使い捨て（移行の前の退避は migrate_backup の単体試験が見る）
        .output()
        .unwrap();
    assert!(m.status.success(), "migrate が失敗した");
}

/// `ss -ltnpH` の行のうち、この pid の口の待ち受けアドレス。
fn listening_addrs(pid: u32) -> Vec<String> {
    let out = Command::new("ss").args(["-ltnpH"]).output().unwrap();
    let needle = format!("pid={pid},");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.contains(&needle))
        .map(|l| l.split_whitespace().nth(3).unwrap().to_string())
        .collect()
}

fn is_loopback_local(addr: &str) -> bool {
    let (host, _) = addr.rsplit_once(':').unwrap();
    host.trim_matches(['[', ']'])
        .parse::<std::net::IpAddr>()
        .unwrap()
        .is_loopback()
}

/// Scenario: 既定では loopback でだけ待ち受ける
#[test]
fn server_startup_bind_default_is_loopback_only() {
    let default: std::net::SocketAddr = ashiato_server::net_guard::DEFAULT_BIND.parse().unwrap();
    assert!(
        default.ip().is_loopback(),
        "既定の待ち受けが loopback でない"
    );
    // 既定の port は固定なので、並べた worktree のサーバが使っていれば起動は確かめられない（code-verify R18）
    if std::net::TcpListener::bind(default).is_err() {
        eprintln!(
            "skip: {default} が使用中なので、既定での起動は確かめない（既定の値は上で確かめた）"
        );
        return;
    }
    migrate_as_owner();
    let mut child = server_cmd()
        .env("DATABASE_URL", env("DATABASE_URL"))
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut addrs = Vec::new();
    while std::time::Instant::now() < deadline {
        addrs = listening_addrs(child.id());
        if !addrs.is_empty() || child.try_wait().unwrap().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let exited = child.try_wait().unwrap();
    child.kill().ok();
    let out = child.wait_with_output().unwrap();
    assert!(
        exited.is_none(),
        "サーバが待ち受ける前に終わった: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!addrs.is_empty(), "待ち受けの口が見えない");
    assert!(
        addrs.iter().all(|a| is_loopback_local(a)),
        "loopback 以外の口が開いている: {addrs:?}"
    );
}

/// Scenario: loopback 以外のアドレスでは起動しない
#[test]
fn server_startup_bind_refuses_non_loopback() {
    // DB は繋がない先（loopback の閉じた口）にして、判定が DB より前であることも見る
    let child = server_cmd()
        .env("DATABASE_URL", "postgres://x@127.0.0.1:1/ashiato")
        .env("BIND", "192.0.2.1:0")
        .spawn()
        .unwrap();
    assert_kind_refused(&wait_exit(child), "bind_not_loopback");
}

/// Scenario: 全インタフェースでは起動しない
#[test]
fn server_startup_bind_refuses_unspecified() {
    let child = server_cmd()
        .env("DATABASE_URL", "postgres://x@127.0.0.1:1/ashiato")
        .env("BIND", "0.0.0.0:0")
        .spawn()
        .unwrap();
    assert_kind_refused(&wait_exit(child), "bind_unspecified");
}

/// Scenario: DB の接続先が loopback でなければ起動しない
#[test]
fn server_startup_db_not_loopback_refuses_server_and_migrate() {
    let url = "postgres://x@192.0.2.1:5432/ashiato";
    let server = server_cmd()
        .env("DATABASE_URL", url)
        .env("BIND", "127.0.0.1:0")
        .spawn()
        .unwrap();
    let out = wait_exit(server);
    assert_kind_refused(&out, "db_not_loopback");

    let migrate = Command::new(env!("CARGO_BIN_EXE_ashiato-server"))
        .arg("migrate")
        .env_clear()
        .env("DATABASE_OWNER_URL", url)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mout = wait_exit(migrate);
    assert_kind_refused(&mout, "db_not_loopback");

    // 接続を試みていない（接続の失敗・タイムアウトの痕跡が無い）。接続先の値も出ていない
    for o in [&out, &mout] {
        let all = format!(
            "{}{}",
            String::from_utf8_lossy(&o.stderr),
            String::from_utf8_lossy(&o.stdout)
        );
        assert!(!all.contains("192.0.2.1"), "接続先が出ている");
        assert!(
            !all.contains("Connection") && !all.contains("timed out") && !all.contains("Io"),
            "接続を試みた痕跡がある: {all}"
        );
    }
}

/// 画面の合言葉の検査は DB より前。DB は繋がない先にして、判定が DB に触れないことも見る。
fn start_with_web_password(web_password: Option<&str>, api_token: &str) -> Output {
    let mut c = server_cmd();
    c.env("API_TOKEN", api_token)
        .env("DATABASE_URL", "postgres://x@127.0.0.1:1/ashiato")
        // 検査を通った場合は次の段（待ち受けの検査）で止める。DB には繋がない
        .env("BIND", "0.0.0.0:0");
    match web_password {
        Some(p) => c.env("WEB_PASSWORD", p),
        None => c.env_remove("WEB_PASSWORD"),
    };
    wait_exit(c.spawn().unwrap())
}

fn assert_web_password_refused(out: &Output, reason: &str, secrets: &[&str]) {
    assert_kind_refused(out, "web_password");
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        all.contains(&format!("reason={reason}")),
        "理由が無い: {all}"
    );
    for secret in secrets {
        assert!(!all.contains(secret), "合言葉の値が出ている");
    }
}

fn start_with_session_key(key: Option<&str>, api_token: &str, web_password: &str) -> Output {
    let mut command = server_cmd();
    let c = command
        .env("API_TOKEN", api_token)
        .env("WEB_PASSWORD", web_password)
        .env("DATABASE_URL", "postgres://x@127.0.0.1:1/ashiato")
        .env("BIND", "0.0.0.0:0");
    match key {
        Some(key) => c.env("WEB_SESSION_KEY", key),
        None => c.env_remove("WEB_SESSION_KEY"),
    };
    wait_exit(c.spawn().unwrap())
}

fn assert_session_key_refused(out: &Output, reason: &str, secrets: &[&str]) {
    assert_kind_refused(out, "web_session_key");
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        all.contains(&format!("reason={reason}")),
        "理由が無い: {all}"
    );
    for secret in secrets {
        assert!(!all.contains(secret), "秘密の値が出ている");
    }
}

/// Scenario: ログインの印の鍵が無いと起動しない
#[test]
fn st44_session_key_missing_refuses() {
    let out = start_with_session_key(None, TEST_TOKEN, TEST_WEB_PASSWORD);
    assert_session_key_refused(&out, "missing", &[TEST_TOKEN, TEST_WEB_PASSWORD]);
}

/// Scenario: ログインの印の鍵が短いか、ほかの合言葉と同じだと起動しない
#[test]
fn st44_session_key_short_or_same_refuses() {
    // spec の WHEN は「15 文字の値」。下限 16 のすぐ下で断る（code_verify R18）
    let short = "short-session15";
    assert_eq!(short.chars().count(), 15);
    let out = start_with_session_key(Some(short), TEST_TOKEN, TEST_WEB_PASSWORD);
    assert_session_key_refused(&out, "too_short", &[short, TEST_TOKEN, TEST_WEB_PASSWORD]);
    let out = start_with_session_key(Some(TEST_TOKEN), TEST_TOKEN, TEST_WEB_PASSWORD);
    assert_session_key_refused(&out, "same_as_api_token", &[TEST_TOKEN, TEST_WEB_PASSWORD]);
    let out = start_with_session_key(Some(TEST_WEB_PASSWORD), TEST_TOKEN, TEST_WEB_PASSWORD);
    assert_session_key_refused(
        &out,
        "same_as_web_password",
        &[TEST_TOKEN, TEST_WEB_PASSWORD],
    );
}

/// Scenario: 画面の合言葉が API の合言葉と同じだと起動しない
#[test]
fn server_startup_web_password_same_as_api_token_refuses() {
    let out = start_with_web_password(Some(TEST_TOKEN), TEST_TOKEN);
    assert_web_password_refused(&out, "same_as_api_token", &[TEST_TOKEN]);
}

/// Scenario: 画面の合言葉が無いか短いと起動しない
#[test]
fn server_startup_web_password_missing_or_short_refuses() {
    let out = start_with_web_password(None, TEST_TOKEN);
    assert_web_password_refused(&out, "missing", &[]);
    let fifteen = "a1b2c3d4e5f6g7h";
    assert_eq!(fifteen.len(), 15);
    let out = start_with_web_password(Some(fifteen), TEST_TOKEN);
    assert_web_password_refused(&out, "too_short", &[fifteen]);
    // 雛形（.env.example）の値のままは、長さが足りていても通さない（D16（仮））
    let placeholder = "change-me-web-password";
    assert!(placeholder.len() >= 16);
    let out = start_with_web_password(Some(placeholder), TEST_TOKEN);
    assert_web_password_refused(&out, "placeholder", &[placeholder]);
    // 16 文字ちょうどは検査を通り、次の段（待ち受け）で止まる
    let out = start_with_web_password(Some("a1b2c3d4e5f6g7h8"), TEST_TOKEN);
    assert_kind_refused(&out, "bind_unspecified");
}

/// インストールした形（`ASHIATO_SERVICE_MODE`。`service` の口と同じ判定）で起こす。照らすための値と元の値を
/// 与えたとおりに置き、設定のファイルの場所は一時の状態の置き場の下にする（拒否の理由はそこの logs\server へ）。
/// 検査を通れば次の段（待ち受けの検査）で止まるので、DB には繋がない。
fn start_service_mode(state: &Path, verifier: Option<&str>, web_password: Option<&str>) -> Output {
    let mut c = server_cmd();
    c.env("ASHIATO_SERVICE_MODE", "1")
        .env(
            "ASHIATO_SETTINGS_PATH",
            state.join("settings").join("server.json"),
        )
        .env("DATABASE_URL", "postgres://x@127.0.0.1:1/ashiato")
        .env("BIND", "0.0.0.0:0")
        .env_remove("WEB_PASSWORD");
    if let Some(verifier) = verifier {
        c.env("WEB_PASSWORD_VERIFIER", verifier);
    }
    if let Some(password) = web_password {
        c.env("WEB_PASSWORD", password);
    }
    wait_exit(c.spawn().unwrap())
}

/// インストーラが作るのと同じ形の照らすための値（Argon2id の PHC 文字列）。
fn installed_verifier(password: &str) -> String {
    use argon2::password_hash::{rand_core::OsRng, PasswordHasher as _, SaltString};
    argon2::Argon2::default()
        .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .unwrap()
        .to_string()
}

/// インストールした形の拒否: 0 で終わらず、標準エラーとサーバのログのファイルに理由がある。
fn assert_service_refused(out: &Output, state: &Path, reason: &str, secrets: &[&str]) {
    assert_ne!(out.status.code(), Some(0), "インストールした形で起動した");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&format!("kind=web_password reason={reason}")),
        "理由が無い: {stderr}"
    );
    let logs = state.join("logs").join("server");
    let log = std::fs::read_dir(&logs)
        .unwrap_or_else(|e| panic!("サーバのログの置き場が無い ({e}): {stderr}"))
        .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
        .collect::<String>();
    assert!(
        log.contains("kind=web_password"),
        "サーバのログに理由が無い: {log}"
    );
    let all = format!("{stderr}{}{log}", String::from_utf8_lossy(&out.stdout));
    for secret in secrets {
        assert!(!all.contains(secret), "秘密の値が出ている");
    }
}

/// Scenario: インストールした形で照らすための値が無いと起動しない
#[test]
fn st55_bin_service_mode_refuses_without_verifier() {
    let state = tempfile::tempdir().unwrap();
    let out = start_service_mode(state.path(), None, None);
    assert_service_refused(&out, state.path(), "missing", &[]);
}

/// Scenario: インストールした形の設定に画面の合言葉の元の値があると起動しない
#[test]
fn st55_bin_service_mode_refuses_raw_password() {
    let state = tempfile::tempdir().unwrap();
    let raw = "raw-web-password-0123456789";
    let out = start_service_mode(state.path(), Some(&installed_verifier(raw)), Some(raw));
    assert_service_refused(&out, state.path(), "raw_password_present", &[raw]);
}

/// Scenario: 画面の合言葉が API の合言葉と同じだと起動しない
#[test]
fn st55_bin_service_mode_refuses_verifier_of_api_token() {
    let state = tempfile::tempdir().unwrap();
    let out = start_service_mode(state.path(), Some(&installed_verifier(TEST_TOKEN)), None);
    assert_service_refused(&out, state.path(), "same_as_api_token", &[TEST_TOKEN]);
    // 照らすための値が API の合言葉と違えば、検査を通って次の段（待ち受け）で止まる
    let other = tempfile::tempdir().unwrap();
    let out = start_service_mode(
        other.path(),
        Some(&installed_verifier("installed-web-password-0123")),
        None,
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("kind=web_password"), "{stderr}");
    assert!(stderr.contains("kind=bind_unspecified"), "{stderr}");
}

/// 起動したサーバの標準出力（ログ）を、`done` が真になる行が出るまで読む（30 秒で諦める）。読み終えたらサーバを止める。
fn log_until(mut cmd: Command, done: impl Fn(&str) -> bool) -> String {
    use std::io::BufRead as _;
    let mut child = cmd.spawn().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
        {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut seen = String::new();
    while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
        let Ok(line) = rx.recv_timeout(left) else {
            break;
        };
        seen.push_str(&line);
        seen.push('\n');
        if done(&line) {
            break;
        }
    }
    child.kill().ok();
    child.wait().ok();
    seen
}

/// 取り込み器の置き場を、この試験だけの一時ディレクトリに置く（本人のホームを触らない）。
fn archive_env(cmd: &mut Command, user: uuid::Uuid) -> tempfile::TempDir {
    let tmp = tempfile::Builder::new()
        .prefix("ashiato-startup-")
        .tempdir()
        .unwrap();
    let root = tmp.path().to_path_buf();
    for d in ["inbox", "downloads", "copies"] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    cmd.env("ASHIATO_ARCHIVE_USER_ID", user.to_string())
        .env("ASHIATO_INBOX_DIR", root.join("inbox"))
        .env("ASHIATO_DOWNLOADS_DIR", root.join("downloads"))
        .env("ASHIATO_ARCHIVE_COPY_DIR", root.join("copies"));
    tmp
}

/// S-01 の起動が定期取得の枠を起こすこと（code_verify R19）。枠の試験（`scheduled_tests.rs`）は `spawn_with` を
/// 直接呼ぶので、起動の配線を外しても落ちない。ここは実行ファイルを起動し、自分専用の定期取得の行
/// （取る手は無い）の名前が `scheduled_no_fetcher` でログに出ることを見る。
// Scenario: 取る手の無い定期取得のソースは取りに行かない
#[test]
fn server_startup_starts_the_scheduled_fetch() {
    migrate_as_owner();
    let name = format!("test-sched-startup-{}", uuid::Uuid::new_v4().simple());
    let rt = tokio::runtime::Runtime::new().unwrap();
    let owner = rt
        .block_on(sqlx::PgPool::connect(&env("DATABASE_OWNER_URL")))
        .unwrap();
    rt.block_on(
        sqlx::query(
            "INSERT INTO core.source (logical_source, display_name, expected_gap_sec, external_id_kind,
                                      acquisition, fetch_trigger, fetch_interval_sec)
             VALUES ($1, $1, 3600, 'none', 'scheduled', 'interval', 3600)",
        )
        .bind(&name)
        .execute(&owner),
    )
    .unwrap();
    let mut cmd = server_cmd();
    cmd.env("DATABASE_URL", env("DATABASE_URL"))
        .env("BIND", "127.0.0.1:0");
    let _tmp = archive_env(&mut cmd, uuid::Uuid::new_v4());
    let log = log_until(cmd, |l| {
        l.contains("scheduled_no_fetcher") && l.contains(&name)
    });
    rt.block_on(
        sqlx::query("DELETE FROM core.source WHERE logical_source = $1")
            .bind(&name)
            .execute(&owner),
    )
    .unwrap();
    assert!(
        log.lines()
            .any(|l| l.contains("scheduled_no_fetcher") && l.contains(&name)),
        "起動した S-01 が定期取得の行を読んでいない: {log}"
    );
}

/// 起動が、前の版の試しの記録を保管庫に結び付けること（#610）。`offsite::trial` の試験は `adopt` を直に呼ぶので、
/// 起動の配線を外しても落ちない。ここは実行ファイルを起動し、状態の置き場のファイルを読む。
#[test]
fn server_startup_binds_the_restore_trial_of_the_previous_version() {
    migrate_as_owner();
    let state = tempfile::tempdir().unwrap();
    let offsite = state.path().join("offsite");
    std::fs::create_dir_all(&offsite).unwrap();
    for (file, body) in [
        (
            "status.json",
            r#"{"status":"ok","last_sent":{"name":"s","started_at":"2026-11-28T17:00:00Z","finished_at":"2026-11-28T18:00:00Z"}}"#,
        ),
        (
            "restore-trial.json",
            r#"{"last_success":{"at":"2026-11-30T01:00:00Z","copy_taken_at":"2026-11-28T17:00:00Z","records":7}}"#,
        ),
        (
            "state.json",
            r#"{"url":"rest:http://127.0.0.1:1/r","id":"home","retention":{"last_sent_snapshot":"newest","last_sent_at":"2026-11-28T17:00:00Z"}}"#,
        ),
    ] {
        std::fs::write(offsite.join(file), body).unwrap();
    }
    let mut cmd = server_cmd();
    cmd.env("DATABASE_URL", env("DATABASE_URL"))
        .env("BIND", "127.0.0.1:0")
        .env("ASHIATO_BACKUP", "off")
        .env("ASHIATO_STATE_DIR", state.path());
    let log = log_until(cmd, |l| l.contains("起動"));
    let bound = std::fs::read_to_string(offsite.join("restore-trial.json")).unwrap();
    assert!(
        bound.contains(r#""success_target":{"url":"rest:http://127.0.0.1:1/r","id":"home"}"#),
        "起動が結び付けていない: {bound}\n{log}"
    );
}

/// 書庫の利用者が未設定なら定期取得の枠も起こさず、そのことがログに出る（/code-review R30）。
#[test]
fn server_startup_without_archive_user_says_scheduled_fetch_is_off() {
    migrate_as_owner();
    let mut cmd = server_cmd();
    cmd.env("DATABASE_URL", env("DATABASE_URL"))
        .env("BIND", "127.0.0.1:0");
    let log = log_until(cmd, |l| l.contains("scheduled_disabled"));
    assert!(
        log.contains("scheduled_disabled"),
        "定期取得を起こさないことがログに出ない: {log}"
    );
}

// ---- ST48: `migrate` の順と止め方（design D4・D6）。使い捨ての database に実行ファイルを走らせる ----

#[cfg(unix)]
mod st48_migrate {
    use super::*;
    use ashiato_server::migration_ledger::{BUILD_COMMIT, BUILD_VERSION};
    use std::path::{Path, PathBuf};

    /// URL の database 名（最後の `/` の後ろ。`?` 以降は残す）を差し替える。
    fn with_database(url: &str, database: &str) -> String {
        let at = url.rfind('@').unwrap();
        let slash = at + url[at..].find('/').unwrap();
        let tail = url[slash..].find('?').map_or("", |i| &url[slash + i..]);
        format!("{}/{database}{tail}", &url[..slash])
    }

    /// 使い捨ての database（design D16）。版の記録に知らない行を書くので、worktree で共有する DB は使わない。
    struct TempDb {
        name: String,
        pool: sqlx::PgPool,
    }

    impl TempDb {
        async fn create() -> Self {
            let name = format!("st48_{:012}", rand::random::<u64>() % 1_000_000_000_000);
            let admin = sqlx::PgPool::connect(&env("DATABASE_OWNER_URL"))
                .await
                .unwrap();
            // db-ok: 使い捨ての database。Drop で DROP DATABASE する（design D16）
            sqlx::raw_sql(&format!("CREATE DATABASE {name}"))
                .execute(&admin)
                .await
                .unwrap();
            admin.close().await;
            let pool = sqlx::PgPool::connect(&with_database(&env("DATABASE_OWNER_URL"), &name))
                .await
                .unwrap();
            Self { name, pool }
        }

        fn owner(&self) -> &sqlx::PgPool {
            &self.pool
        }

        fn owner_url(&self) -> String {
            with_database(&env("DATABASE_OWNER_URL"), &self.name)
        }

        async fn app(&self) -> sqlx::PgPool {
            sqlx::PgPool::connect(&with_database(&env("DATABASE_URL"), &self.name))
                .await
                .unwrap()
        }
    }

    impl Drop for TempDb {
        fn drop(&mut self) {
            let (name, url) = (self.name.clone(), env("DATABASE_OWNER_URL"));
            // Drop は同期。別スレッドの小さな runtime で消す（試験が落ちても残さない）
            let _ = std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                rt.block_on(async {
                    if let Ok(admin) = sqlx::PgPool::connect(&url).await {
                        // db-ok: 自分が作った使い捨ての database を消す（design D16）
                        let _ =
                            sqlx::raw_sql(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"))
                                .execute(&admin)
                                .await;
                    }
                });
            })
            .join();
        }
    }

    /// 使い捨ての database と、試験ごとの退避の置き場・偽の `pg_dump`（Drop で全部消える）。
    struct Rig {
        db: TempDb,
        dir: tempfile::TempDir,
    }

    impl Rig {
        async fn new() -> Self {
            Self {
                db: TempDb::create().await,
                dir: tempfile::tempdir().unwrap(),
            }
        }

        fn backups(&self) -> PathBuf {
            self.dir.path().join("backups")
        }

        /// 偽の `pg_dump`。呼ばれたら `--file` の指す先に書く。`ok` が偽なら何も書かずに失敗する。
        fn fake_pg_dump(&self, name: &str, ok: bool) -> PathBuf {
            use std::os::unix::fs::PermissionsExt as _;
            let path = self.dir.path().join(name);
            let body = if ok {
                "#!/bin/sh\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = --file ]; then echo fake-dump > \"$2\"; fi\n  shift\ndone\n"
            } else {
                "#!/bin/sh\nexit 1\n"
            };
            std::fs::write(&path, body).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        }

        /// 既定は成功する偽の `pg_dump` と、この試験の置き場で走らせる。
        fn migrate(&self) -> Output {
            let pg_dump = self.fake_pg_dump("pg_dump_ok", true);
            self.migrate_with(&self.backups(), &pg_dump, None)
        }

        fn migrate_custom_version(&self, binary: &Path) -> Output {
            let pg_dump = self.fake_pg_dump("pg_dump_custom", true);
            Command::new(binary)
                .arg("migrate")
                .env_clear()
                .env("WEB_SESSION_KEY", TEST_SESSION_KEY)
                .env("DATABASE_OWNER_URL", self.db.owner_url())
                .env("MIGRATE_BACKUP_DIR", self.backups())
                .env("PG_DUMP", pg_dump)
                .output()
                .unwrap()
        }

        fn serve_custom(&self, binary: &Path) -> Served {
            let port = std::net::TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
            let mut cmd = Command::new(binary);
            cmd.env_clear()
                .env("API_TOKEN", TEST_TOKEN)
                .env("WEB_PASSWORD", TEST_WEB_PASSWORD)
                .env("WEB_SESSION_KEY", TEST_SESSION_KEY)
                .env(
                    "DATABASE_URL",
                    with_database(&env("DATABASE_URL"), &self.db.name),
                )
                .env("BIND", format!("127.0.0.1:{port}"))
                .env("ASHIATO_MEDIA_DIR", self.dir.path().join("media"))
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
            let mut child = cmd.spawn().unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
            let mut healthy = false;
            while child.try_wait().unwrap().is_none() {
                if healthz_ok(port) {
                    healthy = true;
                    child.kill().ok();
                    break;
                }
                if std::time::Instant::now() > deadline {
                    child.kill().ok();
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Served {
                out: child.wait_with_output().unwrap(),
                healthy,
            }
        }

        /// 組んだサーバを起こし、`/healthz` が 200 になったら `GET /contract` の応答（見出しと本文）を返す。
        /// `default_bind` が真なら BIND を渡さず既定の待ち受け（開発版は 127.0.0.1:18788）で起こす。
        fn contract_from_custom(
            &self,
            binary: &Path,
            default_bind: bool,
            extra: &[(&str, &str)],
        ) -> String {
            use std::io::{Read as _, Write as _};
            let port = if default_bind {
                18788
            } else {
                std::net::TcpListener::bind("127.0.0.1:0")
                    .unwrap()
                    .local_addr()
                    .unwrap()
                    .port()
            };
            let mut cmd = Command::new(binary);
            cmd.env_clear()
                .env("API_TOKEN", TEST_TOKEN)
                .env("WEB_PASSWORD", TEST_WEB_PASSWORD)
                .env("WEB_SESSION_KEY", TEST_SESSION_KEY)
                .env(
                    "DATABASE_URL",
                    with_database(&env("DATABASE_URL"), &self.db.name),
                )
                .env("ASHIATO_MEDIA_DIR", self.dir.path().join("media"))
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
            if !default_bind {
                cmd.env("BIND", format!("127.0.0.1:{port}"));
            }
            for (k, v) in extra {
                cmd.env(k, v);
            }
            let mut child = cmd.spawn().unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while !healthz_ok(port) {
                if let Some(status) = child.try_wait().unwrap() {
                    let output = child.wait_with_output().unwrap();
                    panic!(
                        "サーバが終了した: {status}; {}",
                        String::from_utf8_lossy(&output.stderr)
                    );
                }
                if std::time::Instant::now() > deadline {
                    child.kill().ok();
                    let output = child.wait_with_output().unwrap();
                    panic!(
                        "サーバが 127.0.0.1:{port} で待ち受けなかった: {}",
                        String::from_utf8_lossy(&output.stderr)
                    );
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            stream
                .write_all(
                    format!(
                        "GET /contract HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {TEST_TOKEN}\r\nConnection: close\r\n\r\n"
                    )
                    .as_bytes(),
                )
                .unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            child.kill().ok();
            let _ = child.wait_with_output();
            response
        }

        fn migrate_with(&self, dir: &Path, pg_dump: &Path, backup: Option<&str>) -> Output {
            self.migrate_with_env(dir, pg_dump, backup, &[])
        }

        /// `migrate_with` に、`env_clear()` の後に渡す環境変数を足したもの（本物の `pg_dump-docker.sh` が PATH などを要る）。
        fn migrate_with_env(
            &self,
            dir: &Path,
            pg_dump: &Path,
            backup: Option<&str>,
            extra: &[(&str, String)],
        ) -> Output {
            let mut c = Command::new(env!("CARGO_BIN_EXE_ashiato-server"));
            c.arg("migrate")
                .env_clear()
                .env("DATABASE_OWNER_URL", self.db.owner_url())
                .env("MIGRATE_BACKUP_DIR", dir)
                .env("PG_DUMP", pg_dump);
            if let Some(b) = backup {
                c.env("MIGRATE_BACKUP", b);
            }
            for (k, v) in extra {
                c.env(k, v);
            }
            c.output().unwrap()
        }

        fn dumps_in(dir: &Path) -> usize {
            std::fs::read_dir(dir).map_or(0, |d| {
                d.filter_map(Result::ok)
                    .filter(|e| e.file_name().to_string_lossy().starts_with("pre-migrate-"))
                    .count()
            })
        }

        fn dumps(&self) -> usize {
            Self::dumps_in(&self.backups())
        }

        /// 行の数・名前・`applied_at` と、門の関数の定義。
        async fn snapshot(&self) -> (Vec<(String, String)>, String) {
            let rows: Vec<(String, String)> = sqlx::query_as(
                "SELECT name, applied_at::text FROM migration_ledger.applied ORDER BY name",
            )
            .fetch_all(self.db.owner())
            .await
            .unwrap();
            let def: String = sqlx::query_scalar(
                "SELECT pg_get_functiondef('core.reject_collected_rewrite'::regproc)",
            )
            .fetch_one(self.db.owner())
            .await
            .unwrap();
            (rows, def)
        }

        async fn history_rows(&self) -> i64 {
            sqlx::query_scalar("SELECT count(*) FROM core.update_history")
                .fetch_one(self.db.owner())
                .await
                .unwrap()
        }

        async fn exec(&self, sql: &str) {
            sqlx::raw_sql(sql).execute(self.db.owner()).await.unwrap();
        }

        /// 新しい版で当てた DB の印（知らない版の行 1 つ）。
        async fn add_future_row(&self) {
            self.exec(
                "INSERT INTO migration_ledger.applied (name, sha256, build_version, build_commit)
                 VALUES ('209912312359_from_the_future', 'abc', '0.9.9', 'deadbeef')",
            )
            .await;
        }
    }

    fn assert_ok(out: &Output) {
        assert!(
            out.status.success(),
            "migrate が失敗した: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn stderr(out: &Output) -> String {
        String::from_utf8_lossy(&out.stderr).into_owned()
    }

    fn after_a_second() {
        // 退避の名前は秒までの時刻。2 回目が 1 回目のファイルに重ならないようにする
        std::thread::sleep(std::time::Duration::from_millis(1100));
    }

    // Scenario: 同じ版で当て直しても、何も変わらずに通る
    #[tokio::test]
    async fn st48_migrate_rerun_changes_nothing() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let first = rig.snapshot().await;
        assert!(!first.0.is_empty());
        after_a_second();
        assert_ok(&rig.migrate());
        assert_eq!(rig.snapshot().await, first);
    }

    // Scenario: 指紋の違う版は当て直さず、名前を示して続ける
    #[tokio::test]
    async fn st48_migrate_fingerprint_mismatch_warns() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let name = ashiato_server::MIGRATIONS.last().unwrap().0;
        rig.exec(&format!(
            "UPDATE migration_ledger.applied SET sha256 = 'changed' WHERE name = '{name}'"
        ))
        .await;
        let before = rig.snapshot().await;
        after_a_second();
        let out = rig.migrate();
        assert_ok(&out);
        let all = format!("{}{}", String::from_utf8_lossy(&out.stdout), stderr(&out));
        assert!(all.contains(name), "版の名前が出ていない: {all}");
        assert_eq!(rig.snapshot().await, before, "当て直している");
        let sha: String =
            sqlx::query_scalar("SELECT sha256 FROM migration_ledger.applied WHERE name = $1")
                .bind(name)
                .fetch_one(rig.db.owner())
                .await
                .unwrap();
        assert_eq!(sha, "changed");
    }

    // Scenario: 当てる版が無い回にも、当てる前の退避を取る
    #[tokio::test]
    async fn st48_migrate_backs_up_even_with_nothing_to_apply() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        assert_eq!(rig.dumps(), 1);
        after_a_second();
        assert_ok(&rig.migrate()); // 2 回目は当てる版が無い
        assert_eq!(rig.dumps(), 2, "当てる版が無い回に退避を取っていない");
    }

    // Scenario: 新しい版で当てた DB に古い版の migrate を走らせると、1 つも当てずに止まる
    #[tokio::test]
    async fn st48_migrate_refuses_db_ahead() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        rig.add_future_row().await;
        let before = rig.snapshot().await;
        after_a_second();
        let out = rig.migrate();
        assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
        let err = stderr(&out);
        let lines: Vec<&str> = err.lines().collect();
        assert_eq!(lines[0], "error: kind=db_ahead", "{err}");
        assert!(
            lines.contains(&"  db: 209912312359_from_the_future (0.9.9 deadbeef)"),
            "{err}"
        );
        assert!(
            lines.contains(&format!("  self: {BUILD_VERSION} {BUILD_COMMIT}").as_str()),
            "{err}"
        );
        assert_eq!(rig.snapshot().await, before, "行か門が変わっている");
    }

    // Scenario: 止まるときは退避を取らない
    #[tokio::test]
    async fn st48_migrate_refusal_takes_no_backup() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let taken = rig.dumps();
        rig.add_future_row().await;
        after_a_second();
        let out = rig.migrate();
        assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
        assert_eq!(rig.dumps(), taken, "止まる回に退避を取っている");
    }

    // Scenario: 版の記録が読めない DB では、何も書かずに止まる
    #[tokio::test]
    async fn st48_migrate_refuses_unreadable_ledger() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        rig.exec("UPDATE migration_ledger.form SET form = 2").await;
        let before = rig.snapshot().await;
        let taken = rig.dumps();
        after_a_second();
        let out = rig.migrate();
        assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
        let err = stderr(&out);
        assert_eq!(err.lines().next(), Some("error: kind=ledger_unreadable"));
        assert_eq!(rig.snapshot().await, before);
        assert_eq!(rig.dumps(), taken, "退避を取っている");
        let form: i32 = sqlx::query_scalar("SELECT form FROM migration_ledger.form")
            .fetch_one(rig.db.owner())
            .await
            .unwrap();
        assert_eq!(form, 2);
    }

    // Scenario: 開発版の migrate は、正式版の DB に 1 つも当てずに止まる
    #[tokio::test]
    async fn st54_bin_dev_migrate_refuses_official_db() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let first_version: String = sqlx::query_scalar(
            "SELECT build_version FROM migration_ledger.applied ORDER BY applied_at, name LIMIT 1",
        )
        .fetch_one(rig.db.owner())
        .await
        .unwrap();
        assert!(
            !first_version.contains("-dev."),
            "正式版 DB ではない: {first_version}"
        );
        let before = rig.snapshot().await;
        let history_before = rig.history_rows().await;
        let custom = custom_server_binary_with_version(&format!(
            "{}-dev.20261102",
            env!("CARGO_PKG_VERSION")
        ));
        let out = rig.migrate_custom_version(&custom.path);
        assert_eq!(out.status.code(), Some(4), "{}", stderr(&out));
        assert!(stderr(&out).starts_with("error: kind=channel_mismatch\n"));
        assert!(stderr(&out).contains("  db: official\n  self: dev\n"));
        assert_eq!(rig.dumps(), 1);
        assert_eq!(rig.snapshot().await, before);
        assert_eq!(rig.history_rows().await, history_before);
    }

    // Scenario: 正式版の migrate とサーバは、開発版の DB では止まる
    #[tokio::test]
    async fn st54_bin_official_migrate_refuses_dev_db() {
        let rig = Rig::new().await;
        let custom = custom_server_binary_with_version(&format!(
            "{}-dev.20261102",
            env!("CARGO_PKG_VERSION")
        ));
        assert_ok(&rig.migrate_custom_version(&custom.path));
        let first_version: String = sqlx::query_scalar(
            "SELECT build_version FROM migration_ledger.applied ORDER BY applied_at, name LIMIT 1",
        )
        .fetch_one(rig.db.owner())
        .await
        .unwrap();
        assert!(
            first_version.contains("-dev."),
            "開発版 DB ではない: {first_version}"
        );
        let before = rig.snapshot().await;
        let history_before = rig.history_rows().await;
        let out = rig.migrate();
        assert_eq!(out.status.code(), Some(4), "{}", stderr(&out));
        assert!(stderr(&out).contains("  db: dev\n  self: official\n"));
        assert_eq!(rig.snapshot().await, before);
        assert_eq!(rig.history_rows().await, history_before);
        let served = rig.serve_on_held_port();
        assert_eq!(served.out.status.code(), Some(4));
    }

    // Scenario: 空の DB に開発版の migrate を当てると、開発版の DB になる
    #[tokio::test]
    async fn st54_bin_dev_migrate_bootstraps_dev_db() {
        let rig = Rig::new().await;
        let custom = custom_server_binary_with_version(&format!(
            "{}-dev.20261102",
            env!("CARGO_PKG_VERSION")
        ));
        assert_ok(&rig.migrate_custom_version(&custom.path));
        let version: String = sqlx::query_scalar(
            "SELECT build_version FROM migration_ledger.applied ORDER BY applied_at, name LIMIT 1",
        )
        .fetch_one(rig.db.owner())
        .await
        .unwrap();
        assert!(version.contains("-dev."), "{version}");
        // 全部の行が開発版の版番号を持つ（最初の 1 行だけでない。final review R4）
        let (rows, official_rows): (i64, i64) = sqlx::query_as(
            "SELECT count(*), count(*) FILTER (WHERE build_version NOT LIKE '%-dev.%')
               FROM migration_ledger.applied",
        )
        .fetch_one(rig.db.owner())
        .await
        .unwrap();
        assert_eq!(
            usize::try_from(rows).unwrap(),
            ashiato_server::MIGRATIONS.len()
        );
        assert_eq!(official_rows, 0, "開発版の版番号でない行がある");
        // 続けて起こした開発版のサーバは、その DB で起動して `/healthz` が 200 になる
        let served = rig.serve_custom(&custom.path);
        assert!(served.healthy, "{}", stderr(&served.out));
    }

    // Scenario: 版の記録の無い古い DB には、開発版の migrate は当てずに止まる
    #[tokio::test]
    async fn st54_bin_dev_migrate_refuses_before_ledger_db() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        rig.exec("DROP SCHEMA migration_ledger CASCADE").await;
        let custom = custom_server_binary_with_version(&format!(
            "{}-dev.20261102",
            env!("CARGO_PKG_VERSION")
        ));
        let out = rig.migrate_custom_version(&custom.path);
        assert_eq!(out.status.code(), Some(4), "{}", stderr(&out));
        assert!(stderr(&out).contains("  db: official\n  self: dev\n"));
        let schemas: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_namespace WHERE nspname = 'migration_ledger'",
        )
        .fetch_one(rig.db.owner())
        .await
        .unwrap();
        assert_eq!(schemas, 0);
    }

    // Scenario: 版の記録の行が 1 つも無い DB には、どちらの系統の migrate も当てる
    #[tokio::test]
    async fn st54_bin_empty_ledger_allows_either_channel() {
        let rig = Rig::new().await;
        let custom = custom_server_binary_with_version(&format!(
            "{}-dev.20261102",
            env!("CARGO_PKG_VERSION")
        ));
        // 正式版で当てた DB の行を消し、開発版の migrate を当てる（spec の WHEN。code-verify R23）
        assert_ok(&rig.migrate());
        rig.exec("DELETE FROM migration_ledger.applied").await;
        let out = rig.migrate_custom_version(&custom.path);
        assert_ne!(out.status.code(), Some(4), "{}", stderr(&out));
        assert_ok(&out);
        let (rows, official_rows): (i64, i64) = sqlx::query_as(
            "SELECT count(*), count(*) FILTER (WHERE build_version NOT LIKE '%-dev.%')
               FROM migration_ledger.applied",
        )
        .fetch_one(rig.db.owner())
        .await
        .unwrap();
        assert_eq!(
            usize::try_from(rows).unwrap(),
            ashiato_server::MIGRATIONS.len()
        );
        assert_eq!(official_rows, 0, "開発版の版番号でない行がある");
        // 逆向き: 開発版の DB の行を消して正式版
        rig.exec("DELETE FROM migration_ledger.applied").await;
        assert_ok(&rig.migrate());
    }

    // Scenario: 待ち受けと退避の置き場を明示で渡せば、開発版でもその値を使う
    #[tokio::test]
    async fn st54_bin_explicit_bind_and_backup_dir_win_for_dev() {
        let rig = Rig::new().await;
        let custom = custom_server_binary_with_version(&format!(
            "{}-dev.20261102",
            env!("CARGO_PKG_VERSION")
        ));
        // 退避: 開発版の migrate が渡した MIGRATE_BACKUP_DIR に書く（既定 backups/pre-migrate-dev でない。code-verify R26）
        assert_eq!(rig.dumps(), 0);
        assert_ok(&rig.migrate_custom_version(&custom.path));
        assert_eq!(rig.dumps(), 1, "渡した置き場に退避が無い");
        // 待ち受け: 開発版のサーバが渡した BIND（空いた port）で待ち受ける
        let response = rig.contract_from_custom(&custom.path, false, &[]);
        assert!(
            response.contains("ashiato-channel: dev\r\n"),
            "応答の系統が dev でない: {response}"
        );
    }

    // Scenario: 系統の名前の環境変数を渡しても、系統は変わらない
    #[tokio::test]
    async fn st54_bin_channel_environment_does_not_override_build_channel() {
        // 使い捨ての DB に開発版の migrate を当てる（worktree の共有 DB を開発版にしない。final review R1）
        let rig = Rig::new().await;
        let custom = custom_server_binary_with_version(&format!(
            "{}-dev.20261102",
            env!("CARGO_PKG_VERSION")
        ));
        let migrated = rig.migrate_custom_version(&custom.path);
        assert!(
            migrated.status.success(),
            "開発版 DB の migrate が失敗した: {}",
            String::from_utf8_lossy(&migrated.stderr)
        );
        // 既定の待ち受け（開発版は 127.0.0.1:18788）は固定の port。並べた worktree のサーバが使っていれば、
        // 空いた port を BIND で渡して系統の見出しだけを確かめる（既定の値は st54_tests が確かめる）
        let default_bind_free = std::net::TcpListener::bind(("127.0.0.1", 18788)).is_ok();
        if !default_bind_free {
            eprintln!("127.0.0.1:18788 が使用中なので、BIND に空いた port を渡して確かめる");
        }
        let response = rig.contract_from_custom(
            &custom.path,
            default_bind_free,
            &[("ASHIATO_CHANNEL", "official")],
        );
        assert!(
            response.contains("ashiato-channel: dev\r\n"),
            "応答の系統が dev でない: {response}"
        );
        assert!(
            response.ends_with("{\"contract_version\":1}"),
            "契約本文が変わった: {response}"
        );
    }

    // Scenario: 系統が同じなら、今どおり当てて起動する
    #[tokio::test]
    async fn st54_bin_dev_server_starts_on_dev_db() {
        let rig = Rig::new().await;
        let custom = custom_server_binary_with_version(&format!(
            "{}-dev.20261102",
            env!("CARGO_PKG_VERSION")
        ));
        assert_ok(&rig.migrate_custom_version(&custom.path));
        let served = rig.serve_custom(&custom.path);
        assert!(served.healthy, "{}", stderr(&served.out));
    }

    // Scenario: 開発版のサーバは、正式版の DB では起動しない
    #[tokio::test]
    async fn st54_bin_dev_server_on_official_db() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let custom = custom_server_binary_with_version(&format!(
            "{}-dev.20261102",
            env!("CARGO_PKG_VERSION")
        ));
        let served = rig.serve_custom(&custom.path);
        assert_eq!(served.out.status.code(), Some(4), "{}", stderr(&served.out));
        assert!(!served.healthy);
    }

    // Scenario: 系統が違い、知らない版もある DB では、系統の食い違いを示す
    #[tokio::test]
    async fn st54_bin_channel_before_ahead() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let custom = custom_server_binary_with_version(&format!(
            "{}-dev.20261102",
            env!("CARGO_PKG_VERSION")
        ));
        rig.add_future_row().await;
        let served = rig.serve_custom_on_held_port(&custom.path);
        let out = served.out;
        assert_eq!(out.status.code(), Some(4), "{}", stderr(&out));
        assert!(stderr(&out).contains("error: kind=channel_mismatch"));
        assert!(!stderr(&out).contains("db_ahead"));
    }

    // Scenario: 退避に失敗すると、終了コード 1 で何も当てない
    #[tokio::test]
    async fn st48_migrate_backup_failure_applies_nothing() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let name = ashiato_server::MIGRATIONS.last().unwrap().0;
        rig.exec(&format!(
            "DELETE FROM migration_ledger.applied WHERE name = '{name}'"
        ))
        .await;
        let failing = rig.fake_pg_dump("pg_dump_fails", false);
        let out = rig.migrate_with(&rig.backups(), &failing, None);
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        assert!(
            !stderr(&out).contains("kind="),
            "版の食い違いの種別を出した: {}",
            stderr(&out)
        );
        let back: i64 =
            sqlx::query_scalar("SELECT count(*) FROM migration_ledger.applied WHERE name = $1")
                .bind(name)
                .fetch_one(rig.db.owner())
                .await
                .unwrap();
        assert_eq!(back, 0, "退避に失敗したのに版が当たっている");
    }

    // Scenario: 版の中身が当たらないと、終了コード 1 で終わる
    #[tokio::test]
    async fn st48_migrate_content_failure_exits_1() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        // 書き出しの台帳の版が作る表を、同じ名前で形の違う表に置き換え、その版の行を消す
        rig.exec(
            "DROP TABLE core.export_ledger;
             CREATE TABLE core.export_ledger (x integer);
             DELETE FROM migration_ledger.applied WHERE name = '202610131200_export_ledger'",
        )
        .await;
        after_a_second();
        let out = rig.migrate();
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        // 版の食い違いの種別（db_ahead など）は出さない。出すのは落ちた版の 1 行（種別 migrate_failed。ST51 D8）だけで、
        // その行は `error: kind=migrate_failed version=<版> [sqlstate=<5 字>]` の形に限る（後ろに別の種別を足させない）
        let err = stderr(&out);
        for mismatch in ["db_ahead", "db_behind", "ledger_unreadable"] {
            assert!(!err.contains(mismatch), "版の食い違いの種別を出した: {err}");
        }
        let kinds: Vec<&str> = err.lines().filter(|l| l.contains("kind=")).collect();
        assert_eq!(kinds.len(), 1, "種別の行は落ちた版の 1 行だけ: {err}");
        let mut words = kinds[0].split(' ');
        assert_eq!(words.next(), Some("error:"), "{err}");
        assert_eq!(words.next(), Some("kind=migrate_failed"), "{err}");
        assert_eq!(
            words.next(),
            Some("version=202610131200_export_ledger"),
            "{err}"
        );
        for rest in words {
            let code = rest.strip_prefix("sqlstate=");
            assert!(
                code.is_some_and(|c| c.len() == 5 && c.chars().all(|ch| ch.is_ascii_alphanumeric())),
                "落ちた版の行に余計な語がある: {err}"
            );
        }
        let recorded: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM migration_ledger.applied WHERE name = '202610131200_export_ledger'",
        )
        .fetch_one(rig.db.owner())
        .await
        .unwrap();
        assert_eq!(recorded, 0, "当たらなかった版が記録されている");
    }

    // Scenario: 当てる版が無い回にも、アプリの役割への付与を当てる
    #[tokio::test]
    async fn st48_migrate_regrants_with_nothing_to_apply() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        rig.exec("REVOKE SELECT ON core.event FROM ashiato_app")
            .await;
        let app = rig.db.app().await;
        assert!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.event")
                .fetch_one(&app)
                .await
                .is_err()
        );
        after_a_second();
        assert_ok(&rig.migrate());
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM core.event")
            .fetch_one(&app)
            .await
            .unwrap();
        assert_eq!(n, 0);
    }

    // Scenario: 退避の設定を変えても、知らない版の当たった DB には当たらない
    #[tokio::test]
    async fn st48_migrate_backup_settings_never_bypass() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        rig.add_future_row().await;
        let before = rig.snapshot().await;
        let ok = rig.fake_pg_dump("pg_dump_ok", true);
        let other_dump = rig.fake_pg_dump("pg_dump_other", true);
        let other_dir = rig.dir.path().join("elsewhere");
        let off = rig.migrate_with(&rig.backups(), &ok, Some("off"));
        let moved = rig.migrate_with(&other_dir, &ok, None);
        let other = rig.migrate_with(&rig.backups(), &other_dump, None);
        for out in [off, moved, other] {
            assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
        }
        assert_eq!(rig.snapshot().await, before);
        assert_eq!(Rig::dumps_in(&other_dir), 0);
    }

    // ---- サーバの起動の検査（design D6・D17）。アプリの役割で起動し、`/healthz` が 200 になるかを見る ----

    /// 起動した結果。`healthy` は `/healthz` が 200 を返したことがあるか。
    struct Served {
        out: Output,
        healthy: bool,
    }

    /// `/healthz` を 1 回叩いて 200 か。繋がらなければ偽。
    fn healthz_ok(port: u16) -> bool {
        use std::io::{Read as _, Write as _};
        let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", port)) else {
            return false;
        };
        s.set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .ok();
        if s.write_all(b"GET /healthz HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
            .is_err()
        {
            return false;
        }
        let mut resp = String::new();
        s.read_to_string(&mut resp).ok();
        resp.starts_with("HTTP/1.1 200")
    }

    impl Rig {
        /// アプリの役割でサーバを起動する。落ちるか、`/healthz` が 200 になるか、30 秒で打ち切る。
        fn serve(&self) -> Served {
            let port = std::net::TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
            self.serve_on(port)
        }

        /// 待ち受けの port を先に塞いだまま起動する（拒否の試験。review/code.md R19）。
        /// 版の検査が待ち受けより先なら終了コード 3、待ち受けが先なら bind の誤りになり、順が観測できる。
        fn serve_on_held_port(&self) -> Served {
            let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let served = self.serve_on(held.local_addr().unwrap().port());
            drop(held);
            served
        }

        fn serve_on(&self, port: u16) -> Served {
            let mut cmd = server_cmd();
            cmd.env(
                "DATABASE_URL",
                with_database(&env("DATABASE_URL"), &self.db.name),
            )
            .env("BIND", format!("127.0.0.1:{port}"))
            // 取り込み器の置き場は既定（本人のホーム）を触らないよう、この試験の一時ディレクトリへ
            .env("ASHIATO_MEDIA_DIR", self.dir.path().join("media"));
            let mut child = cmd.spawn().unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
            let mut healthy = false;
            while child.try_wait().unwrap().is_none() {
                if healthz_ok(port) {
                    healthy = true;
                    child.kill().ok();
                    break;
                }
                if std::time::Instant::now() > deadline {
                    child.kill().ok();
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            Served {
                out: child.wait_with_output().unwrap(),
                healthy,
            }
        }

        fn serve_custom_on_held_port(&self, binary: &Path) -> Served {
            let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = held.local_addr().unwrap().port();
            let mut cmd = Command::new(binary);
            cmd.env_clear()
                .env("API_TOKEN", TEST_TOKEN)
                .env("WEB_PASSWORD", TEST_WEB_PASSWORD)
                .env("WEB_SESSION_KEY", TEST_SESSION_KEY)
                .env(
                    "DATABASE_URL",
                    with_database(&env("DATABASE_URL"), &self.db.name),
                )
                .env("BIND", format!("127.0.0.1:{port}"))
                .env("ASHIATO_MEDIA_DIR", self.dir.path().join("media"))
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
            let out = wait_exit(cmd.spawn().unwrap());
            drop(held);
            Served {
                out,
                healthy: false,
            }
        }
    }

    /// 拒否の共通: 終了コード 3・1 行目が `error: kind=<kind>`・待ち受けを開いていない。
    fn assert_refused_3(served: &Served, kind: &str) -> String {
        let err = stderr(&served.out);
        assert_eq!(served.out.status.code(), Some(3), "{err}");
        assert_eq!(
            err.lines().next(),
            Some(format!("error: kind={kind}").as_str()),
            "{err}"
        );
        assert!(!served.healthy, "待ち受けを開いている");
        err
    }

    // Scenario: 開発の台本で起こすサーバは、今までどおり環境変数を読む
    #[tokio::test]
    async fn st55_bin_env_unchanged() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let served = rig.serve();
        assert!(served.healthy, "{}", stderr(&served.out));
    }

    // Scenario: 渡した版番号で組んだサーバの版の記録は、渡した版番号を持つ
    #[tokio::test]
    async fn st52_bin_ledger_build_version() {
        let custom = custom_server_binary();
        let rig = Rig::new().await;
        let out = rig.migrate_custom_version(&custom.path);
        assert_ok(&out);
        let versions: Vec<String> =
            sqlx::query_scalar("SELECT build_version FROM migration_ledger.applied ORDER BY name")
                .fetch_all(rig.db.owner())
                .await
                .unwrap();
        assert!(!versions.is_empty());
        let expected = custom_server_version();
        assert!(versions.iter().all(|v| v == &expected), "{versions:?}");
    }

    // Scenario: 渡した版番号で組んだサーバが知らない版で止まると、self の行は渡した版番号を持つ
    #[tokio::test]
    async fn st52_bin_db_ahead_self() {
        let custom = custom_server_binary();
        let rig = Rig::new().await;
        assert_ok(&rig.migrate_custom_version(&custom.path));
        rig.add_future_row().await;
        let err = assert_refused_3(&rig.serve_custom_on_held_port(&custom.path), "db_ahead");
        assert!(
            err.contains(&format!("  self: {} ", custom_server_version())),
            "{err}"
        );
    }

    // Scenario: 渡した版番号で組んだサーバの更新の履歴の今の版は、渡した版番号で始まる
    #[tokio::test]
    async fn st52_bin_update_history_version() {
        let custom = custom_server_binary();
        let rig = Rig::new().await;
        assert_ok(&rig.migrate_custom_version(&custom.path));
        let current: String = sqlx::query_scalar(
            "SELECT to_version FROM core.update_history ORDER BY seq DESC LIMIT 1",
        )
        .fetch_one(rig.db.owner())
        .await
        .unwrap();
        assert!(
            current.starts_with(&format!("{}+", custom_server_version())),
            "{current}"
        );
    }

    // Scenario: 新しい版で当てた DB に古い版のサーバを起動すると、起動しない
    #[tokio::test]
    async fn st48_server_refuses_db_ahead() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        rig.add_future_row().await;
        let served = rig.serve_on_held_port();
        let err = assert_refused_3(&served, "db_ahead");
        assert!(
            err.contains("  db: 209912312359_from_the_future (0.9.9 deadbeef)"),
            "{err}"
        );
        assert!(
            err.contains(&format!("  self: {BUILD_VERSION} {BUILD_COMMIT}")),
            "{err}"
        );
    }

    // Scenario: まだ当たっていない版のある DB では、サーバは起動しない
    #[tokio::test]
    async fn st48_server_refuses_db_behind() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        rig.exec(
            "DELETE FROM migration_ledger.applied WHERE name IN
               (SELECT name FROM migration_ledger.applied ORDER BY name DESC LIMIT 2)",
        )
        .await;
        let served = rig.serve_on_held_port();
        let err = assert_refused_3(&served, "db_behind");
        assert!(err.contains("まだ当たっていない版が 2 個"), "{err}");
        assert!(err.contains("ashiato-server migrate"), "{err}");
    }

    // Scenario: 版の記録の無い DB では、サーバは起動しない
    #[tokio::test]
    async fn st48_server_refuses_pre_ledger_db() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        rig.exec("DROP SCHEMA migration_ledger CASCADE").await;
        let served = rig.serve_on_held_port();
        let err = assert_refused_3(&served, "db_behind");
        assert!(
            err.contains(&format!(
                "まだ当たっていない版が {} 個",
                ashiato_server::MIGRATIONS.len()
            )),
            "{err}"
        );
    }

    // Scenario: 版が揃っていれば、サーバは起動する
    #[tokio::test]
    async fn st48_server_starts_when_even() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let served = rig.serve();
        assert!(
            served.healthy,
            "/healthz が 200 にならない: {}",
            stderr(&served.out)
        );
    }

    // Scenario: 指紋の違う版があっても、サーバは警告を出して起動する
    #[tokio::test]
    async fn st48_server_starts_with_fingerprint_warning() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let name = ashiato_server::MIGRATIONS.last().unwrap().0;
        rig.exec(&format!(
            "UPDATE migration_ledger.applied SET sha256 = 'changed' WHERE name = '{name}'"
        ))
        .await;
        let served = rig.serve();
        assert!(
            served.healthy,
            "/healthz が 200 にならない: {}",
            stderr(&served.out)
        );
        let all = format!(
            "{}{}",
            String::from_utf8_lossy(&served.out.stdout),
            stderr(&served.out)
        );
        assert!(all.contains(name), "版の名前を含む警告が無い: {all}");
    }

    // Scenario: 版の記録が読めない DB では、サーバは起動しない
    #[tokio::test]
    async fn st48_server_refuses_unreadable_ledger() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        rig.exec("UPDATE migration_ledger.form SET form = 2").await;
        let served = rig.serve_on_held_port();
        assert_refused_3(&served, "ledger_unreadable");
    }

    // ---- ST51: 更新の履歴（design D8・D15・Q6）。別の印の通った行を先に置き、bin の印と比べる ----

    const OTHER_STAMP: &str = "0.1.0+aaaaaaaa";

    /// 更新の履歴の（outcome, 前の版, 今の版, 落ちた版, SQLSTATE）を書いた順に。
    async fn history(
        rig: &Rig,
    ) -> Vec<(
        String,
        Option<String>,
        String,
        Option<String>,
        Option<String>,
    )> {
        sqlx::query_as(
            "SELECT outcome, from_version, to_version, failed_version, sqlstate
               FROM core.update_history ORDER BY seq",
        )
        .fetch_all(rig.db.owner())
        .await
        .unwrap()
    }

    impl Rig {
        /// 1 回通した DB に、別の印 `0.1.0+<commit A>` の通った行を置く（実行時に印を差し替える口は無い。D15）。
        async fn with_other_stamp_row(&self) {
            assert_ok(&self.migrate());
            self.exec(&format!(
                "INSERT INTO core.update_history (component, via, to_version, outcome)
                 VALUES ('S-01', 'migrate', '{OTHER_STAMP}', 'applied')"
            ))
            .await;
            after_a_second();
        }

        /// 最後の版の行を消し、版の記録へ入れるときの誤りの本文に値が入るようにする（その版が当て直しで落ちる）。
        async fn make_last_version_fail_with_value(&self) -> &'static str {
            let name = ashiato_server::MIGRATIONS.last().unwrap().0;
            self.exec(&format!(
                "CREATE FUNCTION public.st51_leak() RETURNS trigger AS $f$
                 BEGIN RAISE EXCEPTION 'st51-secret-value'; END $f$ LANGUAGE plpgsql;
                 CREATE TRIGGER st51_leak BEFORE INSERT ON migration_ledger.applied
                   FOR EACH ROW EXECUTE FUNCTION public.st51_leak();
                 DELETE FROM migration_ledger.applied WHERE name = '{name}'"
            ))
            .await;
            name
        }
    }

    // Scenario: 移行が落ちた migrate は終了コード 1 で終わり、標準エラーに行の値を出さない
    #[tokio::test]
    async fn st51_bin_migrate_failed_exit1_no_value() {
        let rig = Rig::new().await;
        rig.with_other_stamp_row().await;
        let name = rig.make_last_version_fail_with_value().await;
        let out = rig.migrate();
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        let all = format!("{}{}", String::from_utf8_lossy(&out.stdout), stderr(&out));
        assert!(
            !all.contains("st51-secret-value"),
            "誤りの本文を出した: {all}"
        );
        assert!(all.contains(name) && all.contains("P0001"), "{all}");
        let h = history(&rig).await;
        assert_eq!(h[h.len() - 2].0, "attempted");
        let last = &h[h.len() - 1];
        assert_eq!(last.0, "failed");
        assert_eq!(last.1.as_deref(), Some(OTHER_STAMP));
        assert_eq!(last.3.as_deref(), Some(name));
        assert_eq!(last.4.as_deref(), Some("P0001"));
        let dump: String =
            sqlx::query_scalar("SELECT string_agg(u::text, ' ') FROM core.update_history u")
                .fetch_one(rig.db.owner())
                .await
                .unwrap();
        assert!(!dump.contains("st51-secret-value"), "{dump}");
    }

    // Scenario: 退避に失敗した回は、版を当てていない行が残る
    #[tokio::test]
    async fn st51_bin_migrate_backup_failed_row() {
        let rig = Rig::new().await;
        rig.with_other_stamp_row().await;
        let failing = rig.fake_pg_dump("pg_dump_fail", false);
        let out = rig.migrate_with(&rig.backups(), &failing, None);
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        let h = history(&rig).await;
        let n = h.len();
        assert_eq!(h[n - 2].0, "attempted", "1 つ前の行は試み");
        assert_eq!(h[n - 2].2, ashiato_server::BUILD_STAMP);
        assert_eq!(h[n - 1].0, "backup_failed");
        assert_eq!(h[n - 1].1.as_deref(), Some(OTHER_STAMP));
        let applied: Vec<String> = sqlx::query_scalar(
            "SELECT applied_versions FROM core.update_history ORDER BY seq DESC LIMIT 1",
        )
        .fetch_one(rig.db.owner())
        .await
        .unwrap();
        assert!(applied.is_empty());
    }

    // Scenario: 知らない版の当たった DB で止まった migrate は、何も書かない
    #[tokio::test]
    async fn st51_bin_migrate_db_ahead_writes_nothing() {
        let rig = Rig::new().await;
        rig.with_other_stamp_row().await;
        rig.add_future_row().await;
        let before = history(&rig).await;
        let out = rig.migrate();
        assert_eq!(out.status.code(), Some(3), "{}", stderr(&out));
        assert_eq!(history(&rig).await, before);
    }

    // bin の migrate の行の今の版は、その bin の組み立ての印と一致する（D15）
    #[tokio::test]
    async fn st51_bin_migrate_writes_compiled_stamp() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let h = history(&rig).await;
        assert_eq!(h.len(), 1, "{h:?}");
        assert_eq!(h[0].0, "applied");
        assert_eq!(h[0].1, None);
        assert_eq!(h[0].2, ashiato_server::BUILD_STAMP);
    }

    // Scenario: 移行が落ちて退避から D-01 を戻しても、通らなかった回の試みの行が残る
    #[tokio::test]
    async fn st51_bin_migrate_attempt_survives_restore() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        // 試験の DB が compose の db と同じサーバであることを確かめる（違えば本物の退避で戻せない。飛ばさない）
        let compose = Command::new("docker")
            .args(["compose", "port", "db", "5432"])
            .current_dir(&root)
            .output()
            .unwrap();
        let compose_port = String::from_utf8_lossy(&compose.stdout)
            .trim()
            .rsplit(':')
            .next()
            .unwrap_or("")
            .to_string();
        let test_port = env("DATABASE_OWNER_URL")
            .rsplit_once('@')
            .unwrap()
            .1
            .split('/')
            .next()
            .unwrap()
            .rsplit(':')
            .next()
            .unwrap()
            .to_string();
        assert_eq!(
            compose_port, test_port,
            "試験の DB が compose の db と同じサーバでない（docker compose port db 5432 = {compose_port}）"
        );

        let rig = Rig::new().await;
        rig.with_other_stamp_row().await;
        let name = rig.make_last_version_fail_with_value().await;
        let mut extra: Vec<(&str, String)> = vec![("PATH", std::env::var("PATH").unwrap())];
        // compose が読む変数も通す: CI は `.env` を置かず合言葉を job の環境で渡す（tools/ci-db-env.sh）。
        // 落とすと `docker compose exec` が POSTGRES_PASSWORD の補間で落ち、退避が空になる
        for k in [
            "HOME",
            "DOCKER_HOST",
            "POSTGRES_PASSWORD",
            "ASHIATO_DB_PORT",
            "COMPOSE_FILE",
            "COMPOSE_PROJECT_NAME",
        ] {
            if let Ok(v) = std::env::var(k) {
                extra.push((k, v));
            }
        }
        let real_dump = root.join("tools/pg_dump-docker.sh");
        let out = rig.migrate_with_env(&rig.backups(), &real_dump, None, &extra);
        assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
        // 先に置いた行を作った migrate（偽の pg_dump）の退避と区別する: 本物の退避は中身がある
        let dump = std::fs::read_dir(rig.backups())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "dump"))
            .max()
            .unwrap();
        assert!(std::fs::metadata(&dump).unwrap().len() > 100, "{dump:?}");

        // 取った退避を、空の別の DB へ db のコンテナの中の pg_restore で戻す
        let target = Rig::new().await;
        let owner = env("DATABASE_OWNER_URL");
        let creds = owner
            .split_once("://")
            .unwrap()
            .1
            .split('@')
            .next()
            .unwrap();
        let (user, password) = creds.split_once(':').unwrap();
        let restore = Command::new("docker")
            .args([
                "compose",
                "exec",
                "-T",
                "-e",
                "PGPASSWORD",
                "db",
                "pg_restore",
                "--host",
                "127.0.0.1",
                "--port",
                "5432",
                "--username",
                user,
                "--dbname",
                &target.db.name,
                "--no-owner",
                "--no-privileges",
            ])
            .env("PGPASSWORD", password)
            .current_dir(&root)
            .stdin(std::fs::File::open(&dump).unwrap())
            .output()
            .unwrap();
        assert!(
            restore.status.success(),
            "pg_restore が通らない: {}",
            String::from_utf8_lossy(&restore.stderr)
        );
        let h = history(&target).await;
        let last = h.last().unwrap();
        assert_eq!(last.0, "attempted", "{h:?}");
        assert_eq!(last.1.as_deref(), Some(OTHER_STAMP));
        assert_eq!(last.2, ashiato_server::BUILD_STAMP);
        let in_ledger: i64 =
            sqlx::query_scalar("SELECT count(*) FROM migration_ledger.applied WHERE name = $1")
                .bind(name)
                .fetch_one(target.db.owner())
                .await
                .unwrap();
        assert_eq!(in_ledger, 0, "落ちた版が版の記録にある");
    }

    // Scenario: migrate を走らせずに入れ替えた S-01 は、起動のときに 1 行を書く
    #[tokio::test]
    async fn st51_bin_startup_row_on_swap() {
        let rig = Rig::new().await;
        rig.with_other_stamp_row().await;
        let before = history(&rig).await;
        let served = rig.serve();
        assert!(served.healthy, "{}", stderr(&served.out));
        let h = history(&rig).await;
        let last = h.last().unwrap();
        assert_eq!(h.len(), before.len() + 1, "起動で 1 行だけ足す: {h:?}");
        assert_eq!(h[..before.len()], before[..], "前の行は変わらない");
        assert_eq!(last.0, "nothing_to_apply", "{h:?}");
        assert_eq!(last.1.as_deref(), Some(OTHER_STAMP));
        assert_eq!(last.2, ashiato_server::BUILD_STAMP);
    }

    // Scenario: migrate の後に同じ組み立ての S-01 を起動しても、行は増えない
    #[tokio::test]
    async fn st51_bin_startup_after_migrate_no_row() {
        let rig = Rig::new().await;
        assert_ok(&rig.migrate());
        let before = history(&rig).await;
        let served = rig.serve();
        assert!(served.healthy, "{}", stderr(&served.out));
        assert_eq!(history(&rig).await, before);
    }

    // Scenario: 版の検査で断られた起動は、何も書かない
    #[tokio::test]
    async fn st51_bin_startup_refused_writes_nothing() {
        let rig = Rig::new().await;
        rig.with_other_stamp_row().await;
        rig.add_future_row().await;
        let before = history(&rig).await;
        let served = rig.serve();
        assert_refused_3(&served, "db_ahead");
        assert_eq!(history(&rig).await, before);
    }
}
