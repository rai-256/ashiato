// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! CH45 の画面の設定の口の Scenario（data-durability）。サーバを口（router）で叩き、
//! 設定のファイル・予定と入切のファイル・ログ・読み出しの記録を外から読む。
//! Windows のドライブ（`E:`）は `ch45_place_tests` と同じく、試験の差し込み（`ASHIATO_BACKUP_TEST_DRIVES`）で
//! 一時のフォルダを根に持つドライブとして置く。
#![allow(clippy::await_holding_lock, clippy::unwrap_used)]

use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use http_body_util::BodyExt as _;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tower::ServiceExt as _;

use crate::satellite_authn_tests::{seed_credential, seed_satellite};
use crate::st55_tests::{env_lock, EnvRestore};
use crate::{router, testdb, App};

const TOKEN: &str = "test-token-0123456789abcdef";
const KEY: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const ENV_KEYS: &[&str] = &[
    "ASHIATO_SERVICE_MODE",
    "ASHIATO_SETTINGS_PATH",
    "ASHIATO_STATE_DIR",
    "DATABASE_URL",
    "ASHIATO_BACKUP_DIR",
    "ASHIATO_BACKUP_TEST_DRIVES",
    "ASHIATO_BACKUP_TEST_ACL",
];

/// 配った形のサーバの置き場（`<状態>\settings\server.json` と `<状態>\backups\…`）。
/// 環境の鍵を持つ間だけ使う（設定の口はプロセスの環境から設定のファイルを探す）。
struct Site {
    _lock: std::sync::MutexGuard<'static, ()>,
    _env: EnvRestore,
    dir: tempfile::TempDir,
    pool: sqlx::PgPool,
}

impl Site {
    /// サービスの形（設定のファイルを指して起きた形）。
    async fn service(settings: Value) -> Self {
        let site = Self::bare().await;
        std::fs::create_dir_all(site.settings().parent().unwrap()).unwrap();
        std::fs::write(site.settings(), settings.to_string()).unwrap();
        std::env::set_var("ASHIATO_SERVICE_MODE", "1");
        std::env::set_var("ASHIATO_SETTINGS_PATH", site.settings());
        site
    }

    /// 開発の形（設定のファイルを指さずに起きた形）。
    async fn development() -> Self {
        let site = Self::bare().await;
        std::env::set_var("ASHIATO_STATE_DIR", site.state());
        site
    }

    async fn bare() -> Self {
        let lock = env_lock();
        let env = EnvRestore::save(ENV_KEYS);
        for key in ENV_KEYS {
            std::env::remove_var(key);
        }
        let pool = testdb::pool().await;
        std::env::set_var("DATABASE_URL", testdb::url());
        Self {
            _lock: lock,
            _env: env,
            dir: tempfile::tempdir().unwrap(),
            pool,
        }
    }

    /// 状態の置き場の根（設定のファイルの 2 つ上）。
    fn state(&self) -> PathBuf {
        self.dir.path().join("state")
    }

    fn settings(&self) -> PathBuf {
        self.state().join("settings/server.json")
    }

    fn controls(&self) -> PathBuf {
        self.state().join("backups/controls.json")
    }

    fn default_sets(&self) -> PathBuf {
        self.state().join("backups/sets")
    }

    fn put_key(&self) {
        let path = self.state().join("offsite/key");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, KEY).unwrap();
    }

    /// `E:` を一時のフォルダを根に持つ NTFS のドライブとして差し込む。
    fn plug_drive_e(&self) -> PathBuf {
        let root = self.dir.path().join("E");
        std::fs::create_dir_all(&root).unwrap();
        std::env::set_var(
            "ASHIATO_BACKUP_TEST_DRIVES",
            serde_json::json!([
                {"name":"E:","filesystem":"NTFS","total_bytes":100,"free_bytes":80,"root":root}
            ])
            .to_string(),
        );
        std::env::set_var(
            "ASHIATO_BACKUP_TEST_ACL",
            r#"{"default":"D:P(A;;0x1;;;S-1-1)","chosen":"D:P(A;;0x1;;;S-1-1)"}"#,
        );
        root
    }

    /// サーバを起こす（設定はプロセスの環境と設定のファイルから読む。`main` と同じ組み立て）。
    fn boot(&self) -> App {
        let mut values: BTreeMap<String, String> = std::env::vars().collect();
        if let Some(path) = std::env::var_os("ASHIATO_SETTINGS_PATH") {
            values.extend(crate::service::load_settings(Path::new(&path)).unwrap().0);
        }
        let config =
            crate::backup::run::BackupConfig::from_values(crate::build_channel(), &values).unwrap();
        App::for_test(self.pool.clone(), TOKEN).with_backup(Some(config))
    }
}

/// 1 つの求めを送り、状態と本文（JSON でなければ文字列）を返す。
async fn send(
    app: &App,
    method: Method,
    uri: &str,
    auth: Auth<'_>,
    content_type: Option<&str>,
    body: &str,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    match auth {
        Auth::None => {}
        Auth::Cookie(cookie) => request = request.header(header::COOKIE, cookie),
        Auth::Bearer(token) => {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"))
        }
    }
    if let Some(content_type) = content_type {
        request = request.header(header::CONTENT_TYPE, content_type);
    }
    let response = router(app.clone())
        .oneshot(request.body(Body::from(body.to_owned())).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, value)
}

#[derive(Clone, Copy)]
enum Auth<'a> {
    None,
    Cookie(&'a str),
    Bearer(&'a str),
}

async fn get_settings(app: &App, cookie: &str) -> Value {
    let (status, body) = send(
        app,
        Method::GET,
        "/backup/settings",
        Auth::Cookie(cookie),
        None,
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
}

async fn put_json(app: &App, cookie: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    send(
        app,
        Method::PUT,
        uri,
        Auth::Cookie(cookie),
        Some("application/json"),
        &body.to_string(),
    )
    .await
}

fn retained_places(settings: &Value) -> Vec<(String, bool)> {
    settings["retained"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["place"] != "")
        .map(|row| {
            (
                row["place"].as_str().unwrap().to_owned(),
                row["unreachable"].as_bool().unwrap(),
            )
        })
        .collect()
}

fn put_set(sets: &Path, name: &str) {
    std::fs::create_dir_all(sets.join(name)).unwrap();
    std::fs::write(sets.join(name).join("manifest.json"), b"{}").unwrap();
}

/// tracing の行をこの試験のスレッドで捕まえる。
#[derive(Clone, Default)]
struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Captured {
    fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

fn capture() -> (Captured, tracing::subscriber::DefaultGuard) {
    let captured = Captured::default();
    let sink = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || sink.clone())
        .with_ansi(false)
        .without_time()
        .with_max_level(tracing::Level::TRACE)
        .finish();
    (captured, tracing::subscriber::set_default(subscriber))
}

/// 繋がれたら分かる保管庫の偽物（何も答えない待ち受け）。
fn repository() -> (std::net::TcpListener, String) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!(
        "rest:http://127.0.0.1:{}/repo",
        listener.local_addr().unwrap().port()
    );
    (listener, url)
}

fn never_connected(listener: &std::net::TcpListener) {
    match listener.accept() {
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
        other => panic!("保管庫に繋いだ: {other:?}"),
    }
}

// --- 予定と入切は起こし直しても repair の後も変わらない（サーバの側の支え） ---------------------------
// Scenario の印は Windows の本物の repair を通す `tools/release/backup-install.sh` にある。ここは
// サーバの側だけ（起こし直しと、repair が設定のファイルを作り直すことを、同じ状態の置き場で組み直して読む）を見る。

#[tokio::test]
async fn ch45_scenario_schedule_and_switches_survive_restart_and_settings_rewrite() {
    let site = Site::service(serde_json::json!({"API_TOKEN":"before-repair"})).await;
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let password = app.web_password_for_test().to_owned();
    let (status, _) = put_json(
        &app,
        &cookie,
        "/backup/settings/local",
        serde_json::json!({"frequency":"every_6h","hour":1,"full_weekday":"sat"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = put_json(
        &app,
        &cookie,
        "/backup/settings/local",
        serde_json::json!({"enabled":false,"password":password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = put_json(
        &app,
        &cookie,
        "/backup/settings/offsite",
        serde_json::json!({"enabled":false,"login_password":password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let before = get_settings(&app, &cookie).await;
    assert!(before["local"]["off_since"].is_string());
    assert!(before["offsite"]["off_since"].is_string());

    let check = |after: &Value| {
        assert_eq!(after["local"]["frequency"], "every_6h");
        assert_eq!(after["local"]["hour"], 1);
        assert_eq!(after["local"]["full_weekday"], "sat");
        assert_eq!(after["local"]["enabled"], false);
        assert_eq!(after["offsite"]["enabled"], false);
        assert_eq!(after["local"]["off_since"], before["local"]["off_since"]);
        assert_eq!(
            after["offsite"]["off_since"],
            before["offsite"]["off_since"]
        );
    };
    // 起こし直す
    drop(app);
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    check(&get_settings(&app, &cookie).await);
    // repair: 設定のファイルを退け、作り直した設定のファイル（予定と入切の項目は持たない）を置く
    drop(app);
    std::fs::rename(site.settings(), site.state().join("server.json.away")).unwrap();
    std::fs::write(
        site.settings(),
        serde_json::json!({"API_TOKEN":"after-repair"}).to_string(),
    )
    .unwrap();
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    check(&get_settings(&app, &cookie).await);
}

#[tokio::test]
// Scenario: 保存した rest-server のパスワードは、画面にも API にもログにも出ない
async fn ch45_scenario_rest_password_is_never_shown() {
    const PROBE: &str = "pw-ch45-probe";
    let site = Site::service(serde_json::json!({"API_TOKEN":"t"})).await;
    let started = chrono::Utc::now();
    let (logs, _guard) = capture();
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let password = app.web_password_for_test().to_owned();
    // 画面の「保存」が送る形（タブの値をまとめて送り、ログインのパスワードは別の欄）
    let (status, saved) = put_json(
        &app,
        &cookie,
        "/backup/settings/offsite",
        serde_json::json!({
            "enabled": true,
            "url": "rest:https://backup.example:443/repo",
            "password": PROBE,
            "login_password": password,
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert!(!saved.to_string().contains(PROBE));
    // 保存はされている（設定のファイルの rest-server のパスワード）
    assert_eq!(
        crate::service::load_settings(&site.settings())
            .unwrap()
            .0
            .get("ASHIATO_OFFSITE_PASSWORD")
            .map(String::as_str),
        Some(PROBE)
    );

    // 保存した後に起き直したサーバ（パスワードを設定に持つ）でも読む
    for app in [app.clone(), site.boot()] {
        let settings = get_settings(&app, &cookie).await;
        assert!(!settings.to_string().contains(PROBE), "{settings}");
        assert_eq!(settings["offsite"]["password_set"], true);
        assert!(settings["offsite"].get("password").is_none());
        let (status, body) = send(
            &app,
            Method::GET,
            "/backup-status",
            Auth::Cookie(&cookie),
            None,
            "",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(!body.to_string().contains(PROBE), "{body}");
    }

    let text = logs.text();
    assert!(text.contains("settings_changed"), "{text}");
    assert!(!text.contains(PROBE), "{text}");
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT row_to_json(a)::text FROM core.access_log a WHERE at >= $1 AND route LIKE '/backup%'",
    )
    .bind(started)
    .fetch_all(&site.pool)
    .await
    .unwrap();
    assert!(rows
        .iter()
        .any(|row| row.contains("/backup/settings/offsite")));
    assert!(rows.iter().all(|row| !row.contains(PROBE)));
}

#[tokio::test]
// Scenario: バックアップの設定のファイルに書けなければ、予定も暗号化も変わらない
async fn ch45_scenario_unwritable_settings_change_nothing() {
    let site = Site::service(serde_json::json!({"ASHIATO_BACKUP_ENCRYPT":"false"})).await;
    site.put_key();
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let password = app.web_password_for_test().to_owned();
    let before_settings = std::fs::read(site.settings()).unwrap();
    // 書きかけの名前にフォルダを置き、設定のファイルを書けなくする（管理者でも書けない）
    let writing = site.settings().with_file_name("server.json.writing");
    std::fs::create_dir(&writing).unwrap();

    let (status, body) = put_json(
        &app,
        &cookie,
        "/backup/settings/local",
        serde_json::json!({"encrypt":true,"hour":6,"password":password}),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body, serde_json::json!({"error":"not_saved"}));

    let settings = get_settings(&app, &cookie).await;
    assert_eq!(settings["local"]["encrypt"], false);
    assert_eq!(settings["local"]["hour"], 2);
    assert_eq!(std::fs::read(site.settings()).unwrap(), before_settings);
    // 設定のファイルの置き場には、設定のファイルと置いた空のフォルダのほかに何も無い
    let mut names: Vec<String> = std::fs::read_dir(site.settings().parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, vec!["server.json", "server.json.writing"]);
    assert_eq!(std::fs::read_dir(&writing).unwrap().count(), 0);
}

#[tokio::test]
// Scenario: 開発の形のサーバでは、設定のファイルに書く値は変えられず、予定と入切は変えられる
async fn ch45_scenario_development_server_changes_only_schedule_and_switches() {
    let site = Site::development().await;
    site.plug_drive_e();
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let password = app.web_password_for_test().to_owned();

    let (status, body) = put_json(
        &app,
        &cookie,
        "/backup/settings/local",
        serde_json::json!({"place":"E:","password":password}),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body, serde_json::json!({"error":"not_changeable"}));

    let (status, _) = put_json(
        &app,
        &cookie,
        "/backup/settings/local",
        serde_json::json!({"hour":4}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let settings = get_settings(&app, &cookie).await;
    assert_eq!(settings["local"]["hour"], 4);
    assert_eq!(settings["local"]["place"], "default");
    assert_eq!(settings["settings_changeable"], false);
}

#[tokio::test]
// Scenario: 失敗が回数の制限を超えると、正しいパスワードでも切れない
async fn ch45_scenario_throttled_after_shared_failures() {
    let site = Site::service(serde_json::json!({"API_TOKEN":"t"})).await;
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let password = app.web_password_for_test().to_owned();
    for _ in 0..5 {
        let (status, _) = send(
            &app,
            Method::POST,
            "/session",
            Auth::None,
            Some("application/json"),
            &serde_json::json!({"password":"wrong-login-0123456789"}).to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _) = send(
            &app,
            Method::POST,
            "/web-password",
            Auth::Cookie(&cookie),
            Some("application/json"),
            &serde_json::json!({
                "password":"wrong-current-0123456789",
                "new_password":"new-web-password-0123456789",
                "confirmation":"new-web-password-0123456789",
            })
            .to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    let (status, _) = put_json(
        &app,
        &cookie,
        "/backup/settings/local",
        serde_json::json!({"enabled":false,"password":password}),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(get_settings(&app, &cookie).await["local"]["enabled"], true);
}

#[tokio::test]
// Scenario: ログインしていなければ、設定を読めず変えられない
async fn ch45_scenario_settings_require_web_login() {
    let site = Site::service(serde_json::json!({"API_TOKEN":"t"})).await;
    let app = site.boot();
    let (satellite, identifier) = seed_satellite(&site.pool).await;
    let (_, satellite_token) = seed_credential(&site.pool, satellite, &identifier, app.now()).await;
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let before = get_settings(&app, &cookie).await;

    for (auth, expected) in [
        (Auth::None, StatusCode::UNAUTHORIZED),
        (Auth::Bearer(TOKEN), StatusCode::FORBIDDEN),
        (Auth::Bearer(&satellite_token), StatusCode::FORBIDDEN),
    ] {
        let (status, _) = send(&app, Method::GET, "/backup/settings", auth, None, "").await;
        assert_eq!(status, expected);
        let (status, _) = send(
            &app,
            Method::PUT,
            "/backup/settings/local",
            auth,
            Some("application/json"),
            r#"{"hour":4}"#,
        )
        .await;
        assert_eq!(status, expected);
    }
    let (status, _) = send(
        &app,
        Method::PUT,
        "/backup/settings/local",
        Auth::Cookie(&cookie),
        Some("text/plain"),
        r#"{"hour":4}"#,
    )
    .await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(get_settings(&app, &cookie).await, before);
    assert!(!site.controls().exists());
}

#[tokio::test]
// Scenario: 置き場を変えると、前の置き場の組が残っていることが出る
async fn ch45_scenario_changing_place_lists_default_place() {
    let site = Site::service(serde_json::json!({"API_TOKEN":"t"})).await;
    site.plug_drive_e();
    put_set(&site.default_sets(), "set-1");
    put_set(&site.default_sets(), "set-2");
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let password = app.web_password_for_test().to_owned();

    let (status, body) = put_json(
        &app,
        &cookie,
        "/backup/settings/local",
        serde_json::json!({"place":"E:","password":password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let settings = get_settings(&app, &cookie).await;
    assert_ne!(settings["local"]["place"], "default");
    assert_eq!(
        retained_places(&settings),
        vec![(site.default_sets().display().to_string(), false)]
    );
}

/// 画面で `E:` を選んで組を 1 つ置き、既定の置き場に戻す（残っている写しに `E:` の組の置き場がある）。
async fn retained_e(site: &Site, app: &App, cookie: &str) -> PathBuf {
    let root = site.plug_drive_e();
    let password = app.web_password_for_test().to_owned();
    let (status, body) = put_json(
        app,
        cookie,
        "/backup/settings/local",
        serde_json::json!({"place":"E:","password":password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let e_sets = root.join("ashiato-backups/sets");
    put_set(&e_sets, "set-1");
    let (status, body) = put_json(
        app,
        cookie,
        "/backup/settings/local",
        serde_json::json!({"place":"default","password":password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let settings = get_settings(app, cookie).await;
    assert_eq!(
        retained_places(&settings),
        vec![(e_sets.display().to_string(), false)]
    );
    e_sets
}

#[tokio::test]
// Scenario: 前の置き場の組が無くなれば、一覧から外れる
async fn ch45_scenario_emptied_previous_place_leaves_the_list() {
    let site = Site::service(serde_json::json!({"API_TOKEN":"t"})).await;
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let e_sets = retained_e(&site, &app, &cookie).await;
    // 本人が組を手で消す
    std::fs::remove_dir_all(e_sets.join("set-1")).unwrap();
    let settings = get_settings(&app, &cookie).await;
    assert!(retained_places(&settings).is_empty(), "{settings}");
}

#[tokio::test]
// Scenario: 前の置き場に届かなければ、確かめられないとして残る
async fn ch45_scenario_unreachable_previous_place_stays_unverified() {
    let site = Site::service(serde_json::json!({"API_TOKEN":"t"})).await;
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let e_sets = retained_e(&site, &app, &cookie).await;
    // `E:` を外す（ドライブの根ごと見えなくなる）
    let root = site.dir.path().join("E");
    std::fs::rename(&root, site.dir.path().join("E-unplugged")).unwrap();
    let settings = get_settings(&app, &cookie).await;
    assert_eq!(
        retained_places(&settings),
        vec![(e_sets.display().to_string(), true)]
    );
    // 届かない間は何度読んでも残る
    let settings = get_settings(&app, &cookie).await;
    assert_eq!(
        retained_places(&settings),
        vec![(e_sets.display().to_string(), true)]
    );
}

fn repository_rows(settings: &Value) -> Vec<(usize, Value)> {
    settings["retained"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter(|(_, row)| row["place"] == "")
        .map(|(index, row)| (index, row.clone()))
        .collect()
}

#[tokio::test]
// Scenario: 送り先を変えると、元の保管庫が出続け、片付けたを押すと消える
async fn ch45_scenario_changed_destination_lists_old_repository_until_cleared() {
    let (old, old_url) = repository();
    let (new, new_url) = repository();
    let site = Site::service(serde_json::json!({
        "ASHIATO_OFFSITE_URL": old_url,
        "ASHIATO_OFFSITE_PASSWORD": "old-rest-password",
    }))
    .await;
    site.put_key();
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let password = app.web_password_for_test().to_owned();

    let (status, changed) = put_json(
        &app,
        &cookie,
        "/backup/settings/offsite",
        serde_json::json!({"url":new_url,"login_password":password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    let notice = crate::backup::settings::REPOSITORY_NOTICE;
    assert!(notice.contains("元の保管庫へは送らず") && notice.contains("手で消して"));
    assert_eq!(changed["retained"][0]["repository"], old_url.as_str());
    assert_eq!(changed["retained"][0]["notice"], notice);

    let mut index = None;
    for _ in 0..2 {
        let settings = get_settings(&app, &cookie).await;
        assert_eq!(settings["offsite"]["url"], new_url.as_str());
        let rows = repository_rows(&settings);
        assert_eq!(rows.len(), 1, "{settings}");
        assert_eq!(rows[0].1["repository"], old_url.as_str());
        assert_eq!(rows[0].1["notice"], notice);
        index = Some(rows[0].0);
    }
    // 最初の表示の index は 0 だったが、その後の GET が別の保管庫を先に並べた。
    // 片付ける対象は index でなく、画面が表示した URL で照合する（code.md R19）。
    let mut controls = crate::backup::controls::read_or_default(&site.controls()).unwrap();
    controls.retained.insert(
        0,
        crate::backup::controls::RetainedCopy {
            place: String::new(),
            repository: "rest:https://other.example:443/repo".to_owned(),
        },
    );
    crate::backup::controls::write(&site.controls(), &controls).unwrap();
    let (status, _) = send(
        &app,
        Method::DELETE,
        &format!(
            "/backup/leftovers/repos/{}?repository={}",
            index.unwrap(),
            old_url
        ),
        Auth::Cookie(&cookie),
        None,
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let settings = get_settings(&app, &cookie).await;
    assert_eq!(
        repository_rows(&settings),
        vec![(
            0,
            serde_json::json!({"place":"", "repository":"rest:https://other.example:443/repo", "unreachable":false, "notice":notice})
        )],
        "{settings}"
    );
    assert!(!settings.to_string().contains(&old_url));
    never_connected(&old);
    never_connected(&new);
}

#[tokio::test]
// Scenario: ログインしていなければ、片付けたを送れない
async fn ch45_scenario_clearing_repository_requires_web_login() {
    let site = Site::service(serde_json::json!({"API_TOKEN":"t"})).await;
    let app = site.boot();
    let mut controls = crate::backup::controls::Controls::default();
    controls
        .retained
        .push(crate::backup::controls::RetainedCopy {
            place: String::new(),
            repository: "rest:https://old.example:443/repo".to_owned(),
        });
    crate::backup::controls::write(&site.controls(), &controls).unwrap();
    let (satellite, identifier) = seed_satellite(&site.pool).await;
    let (_, satellite_token) = seed_credential(&site.pool, satellite, &identifier, app.now()).await;
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;

    for (auth, uri, expected) in [
        (
            Auth::None,
            "/backup/leftovers/repos/0?repository=rest%3Ahttps%3A%2F%2Fold.example%3A443%2Frepo",
            StatusCode::UNAUTHORIZED,
        ),
        (
            Auth::Bearer(TOKEN),
            "/backup/leftovers/repos/0?repository=rest%3Ahttps%3A%2F%2Fold.example%3A443%2Frepo",
            StatusCode::FORBIDDEN,
        ),
        (
            Auth::Bearer(&satellite_token),
            "/backup/leftovers/repos/0?repository=rest%3Ahttps%3A%2F%2Fold.example%3A443%2Frepo",
            StatusCode::FORBIDDEN,
        ),
        // R20: 表示していない番号は、URL が合っていても外さない（404）。
        (
            Auth::Cookie(&cookie),
            "/backup/leftovers/repos/5?repository=rest%3Ahttps%3A%2F%2Fold.example%3A443%2Frepo",
            StatusCode::NOT_FOUND,
        ),
        // R20: 番号が範囲内でも、表示した保管庫と URL が違えば外さない（404）。
        (
            Auth::Cookie(&cookie),
            "/backup/leftovers/repos/0?repository=rest%3Ahttps%3A%2F%2Fother.example%3A443%2Frepo",
            StatusCode::NOT_FOUND,
        ),
    ] {
        let (status, _) = send(&app, Method::DELETE, uri, auth, None, "").await;
        assert_eq!(status, expected, "{uri}");
    }
    let settings = get_settings(&app, &cookie).await;
    let rows = repository_rows(&settings);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].1["repository"], "rest:https://old.example:443/repo");
}

#[tokio::test]
// Scenario: 設定を変えるとログに項目の名前だけが残る
async fn ch45_scenario_settings_change_logs_only_field_names() {
    const PROBE: &str = "pw-ch45-log";
    const URL: &str = "rest:https://new-host.example:443/ch45-log-repo";
    let site = Site::service(serde_json::json!({"API_TOKEN":"t"})).await;
    let (logs, _guard) = capture();
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let password = app.web_password_for_test().to_owned();
    let (status, _) = put_json(
        &app,
        &cookie,
        "/backup/settings/offsite",
        serde_json::json!({"url":URL,"password":PROBE,"login_password":password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = put_json(
        &app,
        &cookie,
        "/backup/settings/local",
        serde_json::json!({"hour":5}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let text = logs.text();
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("kind=\"settings_changed\""))
        .collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[0].contains("offsite_url") && lines[0].contains("offsite_password"));
    assert!(lines[1].contains("schedule"));
    assert!(!text.contains(PROBE), "{text}");
    assert!(
        !text.contains(URL) && !text.contains("new-host.example"),
        "{text}"
    );
}

#[tokio::test]
// 壊れた予定と入切の置き場は、画面で保存し直せば読める形に書き直す（design D18・code.md R3）
async fn ch45_settings_unreadable_controls_are_rewritten_from_the_screen() {
    let site = Site::service(serde_json::json!({"API_TOKEN":"t"})).await;
    std::fs::create_dir_all(site.controls().parent().unwrap()).unwrap();
    std::fs::write(site.controls(), b"{").unwrap();
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let password = app.web_password_for_test().to_owned();

    // 表示は読めないことを示し、既定の値で節を出す。表示では書き直さない
    let settings = get_settings(&app, &cookie).await;
    assert_eq!(settings["controls_unreadable"], true, "{settings}");
    assert_eq!(settings["local"]["enabled"], true);
    assert_eq!(std::fs::read(site.controls()).unwrap(), b"{");

    // 画面の値で保存し直すと、その値で書き直し、壊れた中身は消さずに退避する
    let (status, body) = put_json(
        &app,
        &cookie,
        "/backup/settings/local",
        serde_json::json!({"enabled": false, "frequency": "daily", "hour": 4,
            "full_weekday": "sun", "encrypt": false, "place": "default", "password": password}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let controls = crate::backup::controls::read(&site.controls()).unwrap();
    assert!(!controls.local.enabled);
    assert_eq!(controls.hour, 4);
    let kept = std::fs::read_dir(site.controls().parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("controls.json.broken-")
        })
        .collect::<Vec<_>>();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(std::fs::read(&kept[0]).unwrap(), b"{");
    let settings = get_settings(&app, &cookie).await;
    assert_eq!(settings["controls_unreadable"], false, "{settings}");
    assert_eq!(settings["local"]["enabled"], false);
}

#[tokio::test]
// 予定と入切の置き場を読んで書き直す口は、1 つずつ通る（code.md R11）
async fn ch45_settings_controls_updates_wait_for_each_other() {
    let site = Site::service(serde_json::json!({"API_TOKEN":"t"})).await;
    let app = site.boot();
    let cookie = testdb::web_cookie(&app, app.web_password_for_test()).await;
    let password = app.web_password_for_test().to_owned();

    let held = crate::backup::settings::controls_guard();
    let put = {
        let app = app.clone();
        let cookie = cookie.clone();
        tokio::spawn(async move {
            put_json(
                &app,
                &cookie,
                "/backup/settings/local",
                serde_json::json!({"enabled": false, "password": password}),
            )
            .await
        })
    };
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!put.is_finished(), "錠を持つ間に書き直した");
    assert!(!site.controls().exists());
    drop(held);
    let (status, body) = put.await.unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        !crate::backup::controls::read(&site.controls())
            .unwrap()
            .local
            .enabled
    );
}
