// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! CH45 の「今すぐ取る」「今すぐ送る」の Scenario（data-durability）。
//!
//! 本物の口（`POST /backup/take-now`・`POST /backup/offsite/send-now`）を router で叩き、受けた求めが
//! `run_now` を最後まで走り終えるのを待ってから、置き場の組（目録）・状態の口・保管庫を外から読む。
//! 錠や 409 だけを見る試験・定数どうしを比べる試験には印を置かない（Global Constraints。review/code.md R28・R34）。
#![allow(clippy::unwrap_used, clippy::await_holding_lock)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ashiato_build_stamp::Channel;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt as _;
use serde_json::Value;
use tower::ServiceExt as _;

use crate::backup::controls::{self, Controls};
use crate::backup::plan::{SetKind, SetOrigin, GIB};
use crate::backup::run::{
    run_once, scan_sets, scan_sets_with_key, BackupConfig, CompletedSet, DriveSpace,
};
use crate::offsite::key::OffsiteKey;
use crate::offsite::restic::Restic;
use crate::offsite::status::{self as offsite_status, OffsiteSending, OffsiteStatusRecord};
use crate::purge_compaction::MaintenanceLock;
use crate::satellite_authn_tests::{seed_credential, seed_satellite};
use crate::st30_tests::run::Site;
use crate::st30_tests::sched::{freeze, jst, Server};

const TOKEN: &str = "test-token-0123456789abcdef";
const KEY: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const TAKE: &str = "/backup/take-now";
const SEND: &str = "/backup/offsite/send-now";
const JSON: &str = "application/json";

/// 拠点外の送り先。
enum Offsite {
    /// 送り先も鍵も無い。
    None,
    /// 繋がれたら分かる待ち受け（何も答えない）。繋がないことを確かめる。
    Listener(std::net::TcpListener, String),
    /// ST31 の rest-server（本物の restic で送る）。
    Rest {
        url: String,
        password: String,
        restic: PathBuf,
    },
}

/// 状態の置き場と、拠点外の送り先。`ASHIATO_SETTINGS_PATH` を空にして持つ（「今すぐ」は設定のファイルを
/// 読み直すので、別の試験の設定で取らない）。錠より前に戻す（宣言の順に落ちる）。
struct Now {
    site: Site,
    offsite: Offsite,
    day_limit_kib: Option<u64>,
    /// 送り手が区切りごとに昼か夜かを決める壁時計（`None` は本物）。
    wall: Option<fn() -> chrono::DateTime<chrono::Utc>>,
    /// 拠点内の組を暗号化する（鍵は `put_key` が置く）。
    encrypt: bool,
    _env: crate::st55_tests::EnvRestore,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl Now {
    async fn new() -> Self {
        let lock = crate::st55_tests::env_lock();
        let env =
            crate::st55_tests::EnvRestore::save(&["ASHIATO_SETTINGS_PATH", "ASHIATO_SERVICE_MODE"]);
        std::env::remove_var("ASHIATO_SETTINGS_PATH");
        std::env::remove_var("ASHIATO_SERVICE_MODE");
        Self {
            site: Site::new().await,
            offsite: Offsite::None,
            day_limit_kib: None,
            wall: None,
            encrypt: false,
            _env: env,
            _lock: lock,
        }
    }

    fn put_key(&self) {
        crate::offsite::key::write_stored_for_test(
            &self.site.path("state"),
            &OffsiteKey::parse(KEY).unwrap(),
        )
        .unwrap();
    }

    /// 送り先を、何も答えない待ち受けにする。
    async fn with_listener() -> Self {
        let mut now = Self::new().await;
        now.put_key();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!(
            "rest:http://127.0.0.1:{}/repo",
            listener.local_addr().unwrap().port()
        );
        now.offsite = Offsite::Listener(listener, url);
        now
    }

    /// 送り先を ST31 の rest-server の新しい保管庫にする。
    async fn with_rest(name: &str) -> Self {
        let mut now = Self::new().await;
        now.put_key();
        let restic = PathBuf::from(
            std::env::var_os("ASHIATO_TEST_RESTIC").expect("ST31 の rest-server 環境が必要です"),
        );
        let base =
            std::env::var("ASHIATO_TEST_REST_URL").expect("ST31 の rest-server 環境が必要です");
        let password = std::env::var("ASHIATO_TEST_REST_PASSWORD")
            .expect("ST31 の rest-server 環境が必要です");
        let unique = now
            .site
            .path("")
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        now.offsite = Offsite::Rest {
            url: format!("{base}/{name}-{}-{unique}", std::process::id()),
            password,
            restic,
        };
        now
    }

    /// 送りの restic を、引数を 1 行ずつ残してから本物を走らせる包みに替える。返すのは記録の場所。
    fn record_restic_calls(&mut self) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let Offsite::Rest { restic, .. } = &mut self.offsite else {
            panic!("rest-server の送り先が要る");
        };
        let calls = self.site.path("restic-calls");
        let wrapper = self.site.path("restic-recording");
        std::fs::write(
            &wrapper,
            format!(
                "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
                calls.display(),
                restic.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700)).unwrap();
        *restic = wrapper;
        calls
    }

    fn settings(&self) -> BTreeMap<String, String> {
        let mut settings = self.site.settings();
        match &self.offsite {
            Offsite::None => {}
            Offsite::Listener(_, url) => {
                settings.insert("ASHIATO_OFFSITE_URL".into(), url.clone());
                settings.insert("ASHIATO_OFFSITE_PASSWORD".into(), "rest-pw".into());
            }
            Offsite::Rest {
                url,
                password,
                restic,
            } => {
                settings.insert("ASHIATO_OFFSITE_URL".into(), url.clone());
                settings.insert("ASHIATO_OFFSITE_PASSWORD".into(), password.clone());
                settings.insert("ASHIATO_RESTIC".into(), restic.display().to_string());
            }
        }
        if let Some(limit) = self.day_limit_kib {
            settings.insert("ASHIATO_OFFSITE_DAY_LIMIT_KIB".into(), limit.to_string());
        }
        if self.encrypt {
            settings.insert("ASHIATO_BACKUP_ENCRYPT".into(), "true".into());
        }
        settings
    }

    fn config(&self) -> BackupConfig {
        self.site.config_for(Channel::Official, &self.settings())
    }

    /// 拠点外を持たない設定（予定の仕事だけを起こすとき。送りに繋がない）。
    fn local_config(&self) -> BackupConfig {
        self.site
            .config_for(Channel::Official, &self.site.settings())
    }

    fn write_controls(&self, edit: impl FnOnce(&mut Controls)) {
        let mut value = Controls::default();
        edit(&mut value);
        controls::write(&self.config().controls_file(), &value).unwrap();
    }

    /// 予定を通さず、日本時間 `at` に 1 回取る（予定の回）。
    async fn earlier(&self, at: &str, kind: SetKind) -> CompletedSet {
        self.site.set_now(jst(at));
        run_once(
            &self.site.pool,
            &self.local_config(),
            kind,
            &self.site.clock(),
        )
        .await
        .unwrap()
    }

    /// 本番と同じ組み立て（起動のときの設定と、予定の仕事と共有する送り手）のサーバ。時刻を差し込まない。
    fn server(&self) -> crate::App {
        let config = self.config();
        let slot: super::super::SenderSlot = Arc::new(Mutex::new(None));
        if !matches!(self.offsite, Offsite::None) {
            let sender =
                crate::offsite::sender::Sender::new(super::super::offsite_sender_config(&config)())
                    .unwrap();
            let sender = match self.wall {
                Some(wall) => sender.with_wall_clock(wall),
                None => sender,
            };
            *slot.lock().unwrap() = Some(Arc::new(Mutex::new(sender)));
        }
        crate::App::for_test(self.site.pool.clone(), TOKEN)
            .with_backup(Some(config))
            .with_backup_sender(slot)
    }

    /// 日本時間 `at` の壁時計で動くサーバ。
    fn app(&self, at: &str) -> crate::App {
        self.site.set_now(jst(at));
        self.server().at(jst(at))
    }

    /// 置き場の確定した組（通し番号の順）。
    fn sets(&self) -> Vec<CompletedSet> {
        match scan_sets(&self.site.sets_dir()) {
            Ok(scan) => scan.sets,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => panic!("組の置き場を読めない: {e}"),
        }
    }

    fn offsite_state(&self) -> OffsiteStatusRecord {
        offsite_status::read(&self.site.path("state"))
    }

    fn restic(&self) -> Restic {
        let Offsite::Rest {
            url,
            password,
            restic,
        } = &self.offsite
        else {
            panic!("rest-server の送り先が要る");
        };
        Restic::new(
            restic,
            url,
            self.site.path("check-cache"),
            password,
            &OffsiteKey::parse(KEY).unwrap(),
            &crate::offsite::restic::NEVER_STOPS,
        )
    }

    fn never_connected(&self) {
        let Offsite::Listener(listener, _) = &self.offsite else {
            panic!("待ち受けの送り先が要る");
        };
        match listener.accept() {
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            other => panic!("保管庫に繋いだ: {other:?}"),
        }
    }
}

#[derive(Clone, Copy)]
enum Auth<'a> {
    None,
    Cookie(&'a str),
    Bearer(&'a str),
}

async fn post(
    app: &crate::App,
    uri: &str,
    auth: Auth<'_>,
    content_type: &str,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, content_type);
    match auth {
        Auth::None => {}
        Auth::Cookie(cookie) => request = request.header(header::COOKIE, cookie),
        Auth::Bearer(token) => {
            request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
    }
    let response = crate::router(app.clone())
        .oneshot(request.body(Body::from("{}")).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn cookie(app: &crate::App) -> String {
    crate::testdb::web_cookie(app, app.web_password_for_test()).await
}

/// ログインした画面の口で、バックアップの状態を読む。
async fn backup_status(app: &crate::App, cookie: &str) -> Value {
    let request = Request::builder()
        .uri("/backup-status")
        .header(header::COOKIE, cookie)
        .body(Body::empty())
        .unwrap();
    let response = crate::router(app.clone()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

/// 受けた今すぐの求めが、取り（送り）終えるまで本当の時間で待つ。
async fn settle(app: &crate::App) {
    let started = Instant::now();
    while app.backup_now.is_pending() {
        assert!(
            started.elapsed() < Duration::from_secs(180),
            "今すぐの求めが終わらない"
        );
        real_sleep(20).await;
    }
}

async fn real_sleep(millis: u64) {
    tokio::task::spawn_blocking(move || std::thread::sleep(Duration::from_millis(millis)))
        .await
        .unwrap();
}

fn at_of(value: &Value) -> chrono::DateTime<chrono::Utc> {
    value["at"].as_str().unwrap().parse().unwrap()
}

// --- 拠点内の「今すぐ取る」 -------------------------------------------------------------

// Scenario: 今すぐ取るを押すと、平日なら増分の組が 1 つできる
#[tokio::test]
async fn ch45_now_scenario_take_on_a_weekday_adds_one_incremental() {
    let now = Now::new().await;
    let sunday = now.earlier("2026-11-29T02:00:00", SetKind::Full).await;
    let app = now.app("2026-12-01T10:00:00");
    let cookie = cookie(&app).await;

    let (status, _) = post(&app, TAKE, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    settle(&app).await;

    let sets = now.sets();
    assert_eq!(sets.len(), 2, "今すぐの組が 1 つだけ増える");
    assert_eq!(sets[1].manifest.kind, SetKind::Incremental);
    assert_eq!(sets[1].manifest.origin, SetOrigin::Now);
    assert_eq!(
        sets[1].manifest.depends_on.as_deref(),
        Some(sunday.name.as_str())
    );
    let last = &backup_status(&app, &cookie).await["last_success"];
    assert_eq!(last["kind"], "incremental");
    let at = at_of(last);
    assert!(jst("2026-12-01T10:00:00") <= at && at <= jst("2026-12-01T10:01:00"));
}

// Scenario: 増分の元が無ければ、今すぐ取るは完全を取る
#[tokio::test]
async fn ch45_now_scenario_take_without_a_chain_takes_a_full() {
    let now = Now::new().await;
    let app = now.app("2026-12-01T10:00:00");
    let cookie = cookie(&app).await;

    let (status, _) = post(&app, TAKE, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    settle(&app).await;

    let sets = now.sets();
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].manifest.kind, SetKind::Full);
    assert_eq!(sets[0].manifest.origin, SetOrigin::Now);
}

// Scenario: 組を取っている途中に今すぐ取るを送ると、終わってから取る
#[tokio::test]
async fn ch45_now_scenario_take_waits_for_the_running_round() {
    let now = Now::new().await;
    now.earlier("2026-11-29T02:00:00", SetKind::Full).await;
    let app = now.app("2026-12-01T10:00:00");
    let cookie = cookie(&app).await;
    now.site.set_now(jst("2026-12-01T02:00:00"));
    // 予定の回を、予定の仕事と同じ錠を持って取り、組を書く途中で止める
    let pause = now.site.path("pause");
    let mut settings = now.site.settings();
    settings.insert(
        "ASHIATO_SERVER_TEST_BACKUP_PAUSE".into(),
        pause.display().to_string(),
    );
    let paused = now.site.config_for(Channel::Official, &settings);
    let (pool, clock, lock) = (
        now.site.pool.clone(),
        now.site.clock(),
        app.maintenance.clone(),
    );
    let scheduled = tokio::spawn(async move {
        let _held = lock.lock().await;
        run_once(&pool, &paused, SetKind::Incremental, &clock).await
    });
    let started = Instant::now();
    while !pause.exists() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "予定の回が組を書き始めない"
        );
        real_sleep(10).await;
    }

    let (status, _) = post(&app, TAKE, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    real_sleep(300).await;
    assert_eq!(
        now.sets().len(),
        1,
        "予定の回が終わる前に今すぐの組を取った"
    );
    assert!(app.backup_now.is_pending());

    std::fs::remove_file(&pause).unwrap();
    let scheduled = scheduled.await.unwrap().unwrap();
    settle(&app).await;

    let sets = now.sets();
    assert_eq!(sets.len(), 3);
    assert_eq!(sets[1].name, scheduled.name);
    assert_eq!(sets[1].manifest.origin, SetOrigin::Scheduled);
    assert_eq!(sets[2].manifest.origin, SetOrigin::Now);
    assert!(sets[2].manifest.seq > sets[1].manifest.seq);
    assert_eq!(sets[2].manifest.taken_at, jst("2026-12-01T10:00:00"));
}

// Scenario: 今すぐの求めが待っている間の次の求めは断る
#[tokio::test]
async fn ch45_now_scenario_second_request_while_waiting_is_busy() {
    let now = Now::with_listener().await;
    let app = now.app("2026-12-01T10:00:00");
    let cookie = cookie(&app).await;
    let held = app.maintenance.lock().await;

    let (first, _) = post(&app, TAKE, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(first, StatusCode::ACCEPTED);
    let (take, take_body) = post(&app, TAKE, Auth::Cookie(&cookie), JSON).await;
    let (send, send_body) = post(&app, SEND, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(take, StatusCode::CONFLICT);
    assert_eq!(take_body, serde_json::json!({"error": "busy"}));
    assert_eq!(send, StatusCode::CONFLICT);
    assert_eq!(send_body, serde_json::json!({"error": "busy"}));
    drop(held);
    settle(&app).await;

    let sets = now.sets();
    assert_eq!(sets.len(), 1, "今すぐの組は 1 つだけ");
    assert_eq!(sets[0].manifest.origin, SetOrigin::Now);
    now.never_connected();
}

// 更新の印がある間は今すぐの組を取らず、印が消えると取る（review/code.md R47。待ちを観る試験。印は置かない）
#[tokio::test]
async fn ch45_now_take_waits_while_the_update_mark_is_present() {
    let now = Now::new().await;
    let app = now.app("2026-12-01T10:00:00");
    let cookie = cookie(&app).await;
    let mark = now.config().update_mark;
    std::fs::create_dir_all(mark.parent().unwrap()).unwrap();
    std::fs::write(&mark, b"updating").unwrap();

    let (status, _) = post(&app, TAKE, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    real_sleep(300).await;
    assert!(
        now.sets().is_empty(),
        "更新の印がある間に今すぐの組を取った"
    );
    assert!(app.backup_now.is_pending());

    std::fs::remove_file(&mark).unwrap();
    settle(&app).await;

    let sets = now.sets();
    assert_eq!(sets.len(), 1);
    assert_eq!(sets[0].manifest.origin, SetOrigin::Now);
}

// 暗号化した置き場でも、今すぐ取った組は鍵で読める（目録を平文で書き直さない。review/code.md R22・R48。印は置かない）
#[tokio::test]
async fn ch45_now_take_with_encryption_leaves_a_readable_set() {
    let mut now = Now::new().await;
    now.put_key();
    now.encrypt = true;
    let app = now.app("2026-12-01T10:00:00");
    let cookie = cookie(&app).await;

    let (status, _) = post(&app, TAKE, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    settle(&app).await;

    let key = now.config().local_read_key.expect("暗号化の鍵");
    let scan = scan_sets_with_key(&now.site.sets_dir(), Some(&key)).unwrap();
    assert!(
        scan.unreadable.is_empty(),
        "読めない組: {:?}",
        scan.unreadable
    );
    assert_eq!(scan.sets.len(), 1);
    assert!(!scan.sets[0].metadata_only);
    assert_eq!(scan.sets[0].manifest.kind, SetKind::Full);
    assert_eq!(scan.sets[0].manifest.origin, SetOrigin::Now);
}

// Scenario: 余白が残らなければ、今すぐ取るも取らずに失敗を残す
#[tokio::test]
async fn ch45_now_scenario_take_without_room_records_no_space() {
    let now = Now::new().await;
    *now.site.space.lock().unwrap() = DriveSpace {
        total: 100 * GIB,
        free: 19 * GIB,
    };
    let app = now.app("2026-12-01T10:00:00");
    let cookie = cookie(&app).await;

    let (status, _) = post(&app, TAKE, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    settle(&app).await;

    assert!(now.sets().is_empty());
    let failure = &backup_status(&app, &cookie).await["last_failure"];
    assert_eq!(failure["reason"], "no_space");
}

/// ログインの印が無い・収集アプリ・衛星・`text/plain` の順に断られ、組が増えないこと。
async fn assert_refused_without_login(uri: &str) {
    let now = Now::with_listener().await;
    let app = now.server();
    let (satellite, identifier) = seed_satellite(&now.site.pool).await;
    let (_, satellite_token) =
        seed_credential(&now.site.pool, satellite, &identifier, app.now()).await;
    let cookie = cookie(&app).await;

    for (auth, content_type, expected) in [
        (Auth::None, JSON, StatusCode::UNAUTHORIZED),
        (Auth::Bearer(TOKEN), JSON, StatusCode::FORBIDDEN),
        (Auth::Bearer(&satellite_token), JSON, StatusCode::FORBIDDEN),
        (
            Auth::Cookie(&cookie),
            "text/plain",
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
    ] {
        let (status, _) = post(&app, uri, auth, content_type).await;
        assert_eq!(status, expected);
    }
    assert!(!app.backup_now.is_pending(), "断った求めで取り始めた");
    real_sleep(200).await;
    assert!(now.sets().is_empty(), "断った求めで組が増えた");
    now.never_connected();
}

// Scenario: ログインしていなければ、今すぐ取るは断る
#[tokio::test]
async fn ch45_now_scenario_take_requires_web_login() {
    assert_refused_without_login(TAKE).await;
}

// Scenario: 拠点内を切っている間は、今すぐ取るも今すぐ送るも断る
#[tokio::test]
async fn ch45_now_scenario_local_off_refuses_take_and_send() {
    let now = Now::with_listener().await;
    now.write_controls(|controls| controls.local.enabled = false);
    let app = now.app("2026-12-01T10:00:00");
    let cookie = cookie(&app).await;

    for uri in [TAKE, SEND] {
        let (status, body) = post(&app, uri, Auth::Cookie(&cookie), JSON).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body, serde_json::json!({"error": "backup_off"}));
    }
    assert!(!app.backup_now.is_pending());
    real_sleep(200).await;
    assert!(now.sets().is_empty());
    now.never_connected();
}

// --- 拠点外の「今すぐ送る」 -------------------------------------------------------------

// Scenario: 今すぐ送るを押すと、新しい完全の組ができ、それが保管庫に届く
#[tokio::test]
async fn ch45_now_scenario_send_takes_a_new_full_and_sends_it() {
    let now = Now::with_rest("ch45-send-now").await;
    now.earlier("2026-11-29T02:00:00", SetKind::Full).await;
    let app = now.app("2026-12-01T10:00:00");
    let cookie = cookie(&app).await;

    let (status, _) = post(&app, SEND, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    settle(&app).await;

    let sets = now.sets();
    assert_eq!(sets.len(), 2);
    let taken = &sets[1];
    assert_eq!(taken.manifest.kind, SetKind::Full, "平日でも完全を取る");
    assert_eq!(taken.manifest.origin, SetOrigin::SendNow);
    assert!(
        jst("2026-12-01T10:00:00") <= taken.manifest.taken_at
            && taken.manifest.taken_at <= jst("2026-12-01T10:01:00")
    );
    let tag = format!("set={}", taken.name.as_str());
    let snapshots = now.restic().snapshots().unwrap();
    assert!(
        snapshots
            .iter()
            .any(|snapshot| snapshot.tags.as_ref().is_some_and(|tags| {
                tags.iter().any(|t| t == "full") && tags.iter().any(|t| t == &tag)
            })),
        "その組の全体のスナップショットが無い: {snapshots:?}"
    );
    let sent = &backup_status(&app, &cookie).await["offsite"]["last_sent"];
    assert_eq!(sent["name"], taken.name.as_str());
}

// Scenario: 今すぐ送るの完全の確かめが通らなければ送らない
#[tokio::test]
async fn ch45_now_scenario_send_does_not_send_an_unverified_full() {
    let now = Now::with_listener().await;
    now.site.tool_file("mode", "verify-fail");
    let app = now.app("2026-12-01T10:00:00");
    let cookie = cookie(&app).await;

    let (status, _) = post(&app, SEND, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    settle(&app).await;

    now.never_connected();
    assert!(now.offsite_state().last_sent.is_none());
    let status = backup_status(&app, &cookie).await;
    assert_eq!(status["last_failure"]["reason"], "verify_failed");
    assert_eq!(status["offsite"]["last_sent"], Value::Null);
}

// Scenario: 今すぐ送るで取った完全は、その週の予定の完全をずらさない
#[tokio::test]
async fn ch45_now_scenario_send_full_does_not_shift_the_weekly_full() {
    let now = Now::with_listener().await;
    now.earlier("2026-11-29T02:00:00", SetKind::Full).await;
    now.earlier("2026-11-30T02:00:00", SetKind::Incremental)
        .await;
    // 送り手を持たないサーバ: 組は取り、送りは「送り手が無い」で失敗に残す（保管庫には繋がない）
    let app = {
        now.site.set_now(jst("2026-12-01T10:00:00"));
        crate::App::for_test(now.site.pool.clone(), TOKEN)
            .with_backup(Some(now.config()))
            .at(jst("2026-12-01T10:00:00"))
    };
    let cookie = cookie(&app).await;
    let (status, _) = post(&app, SEND, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    settle(&app).await;
    let tuesday = now.sets().pop().unwrap();
    assert_eq!(tuesday.manifest.kind, SetKind::Full);
    assert_eq!(tuesday.manifest.origin, SetOrigin::SendNow);

    let hold = freeze();
    let mut server = Server::boot_with(
        &now.site,
        "2026-12-06T01:58:00",
        now.local_config(),
        MaintenanceLock::default(),
    )
    .await;
    server.run_until("2026-12-06T02:01:00").await;
    drop(server);

    let sunday = now
        .sets()
        .into_iter()
        .find(|set| set.manifest.taken_at == jst("2026-12-06T02:00:00"))
        .expect("日曜の 2:00 に組を取っていない");
    assert_eq!(sunday.manifest.kind, SetKind::Full);
    assert_eq!(sunday.manifest.origin, SetOrigin::Scheduled);

    // 火曜の筋書きでは日曜 2:00 が曜日で必ず完全になり、今すぐの完全を予定の完全に数えても区別が付かない
    // （review/code.md R49）。次の週は日曜 2:00 の回を逃し（サーバが止まっている）、同じ日の 10:00 に
    // 今すぐ送るで完全を取る。月曜 2:00 の予定の回は、その週の予定の完全がまだ無いので完全である
    // （今すぐの完全を数えると増分になる）
    drop(hold);
    tokio::time::resume();
    let app = {
        now.site.set_now(jst("2026-12-13T10:00:00"));
        crate::App::for_test(now.site.pool.clone(), TOKEN)
            .with_backup(Some(now.config()))
            .at(jst("2026-12-13T10:00:00"))
    };
    let (status, _) = post(&app, SEND, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    settle(&app).await;
    let missed_sunday = now.sets().pop().unwrap();
    assert_eq!(missed_sunday.manifest.kind, SetKind::Full);
    assert_eq!(missed_sunday.manifest.origin, SetOrigin::SendNow);

    let _hold = freeze();
    let mut server = Server::boot_with(
        &now.site,
        "2026-12-14T01:58:00",
        now.local_config(),
        MaintenanceLock::default(),
    )
    .await;
    server.run_until("2026-12-14T02:01:00").await;
    drop(server);

    let monday = now
        .sets()
        .into_iter()
        .find(|set| set.manifest.taken_at == jst("2026-12-14T02:00:00"))
        .expect("月曜の 2:00 に組を取っていない");
    assert_eq!(monday.manifest.origin, SetOrigin::Scheduled);
    assert_eq!(monday.manifest.kind, SetKind::Full);
    now.never_connected();
}

// Scenario: 拠点外が未設定・切っている・送っている途中なら、今すぐ送るは断る
#[tokio::test]
async fn ch45_now_scenario_send_refused_when_offsite_unavailable() {
    let now = Now::with_listener().await;
    let refused = |app: crate::App, expected: &'static str| async move {
        let cookie = cookie(&app).await;
        let (status, body) = post(&app, SEND, Auth::Cookie(&cookie), JSON).await;
        assert_eq!(status, StatusCode::CONFLICT, "{expected}");
        assert_eq!(body, serde_json::json!({"error": expected}));
        assert!(!app.backup_now.is_pending());
    };

    // 保管先が無い（鍵はある）
    let unconfigured = crate::App::for_test(now.site.pool.clone(), TOKEN)
        .with_backup(Some(now.local_config()))
        .at(jst("2026-12-01T10:00:00"));
    refused(unconfigured, "not_configured").await;

    now.write_controls(|controls| controls.offsite.enabled = false);
    refused(now.app("2026-12-01T10:00:00"), "offsite_off").await;

    now.write_controls(|_| {});
    // 送り手は起きるときに状態を書き直すので、送り手を持つサーバを起こした後に「送っている途中」を置く
    let sending = now.app("2026-12-01T10:00:00");
    offsite_status::write(
        &now.site.path("state"),
        &OffsiteStatusRecord {
            sending: Some(OffsiteSending {
                name: "20261129T170000Z-full".into(),
                completed_parts: 1,
            }),
            ..OffsiteStatusRecord::default()
        },
    )
    .unwrap();
    refused(sending, "busy").await;

    real_sleep(200).await;
    assert!(now.sets().is_empty(), "断った求めで組が増えた");
    now.never_connected();
}

// Scenario: 昼に今すぐ送ると、速さを絞って送る
#[tokio::test]
async fn ch45_now_scenario_send_at_noon_limits_the_upload() {
    let mut now = Now::with_rest("ch45-send-now-day").await;
    now.day_limit_kib = Some(2048);
    // 区切りを送る時刻も日本時間の 13:00（夜に走らせても昼の送りを観る）
    now.wall = Some(|| jst("2026-12-01T13:00:00"));
    let calls = now.record_restic_calls();
    let app = now.app("2026-12-01T13:00:00");
    let cookie = cookie(&app).await;

    let (status, _) = post(&app, SEND, Auth::Cookie(&cookie), JSON).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    settle(&app).await;

    let calls = std::fs::read_to_string(calls).unwrap();
    let backups: Vec<&str> = calls
        .lines()
        .filter(|line| line.split_whitespace().any(|word| word == "backup"))
        .collect();
    assert!(!backups.is_empty(), "送っていない: {calls}");
    for line in backups {
        assert!(
            line.contains("--limit-upload 2048"),
            "絞らずに送った: {line}"
        );
    }
    assert!(now.offsite_state().last_sent.is_some());
}

// Scenario: ログインしていなければ、今すぐ送るは断る
#[tokio::test]
async fn ch45_now_scenario_send_requires_web_login() {
    assert_refused_without_login(SEND).await;
}
