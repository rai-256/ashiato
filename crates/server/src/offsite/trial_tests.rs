// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 戻せるかの試し（#610）の Scenario。画面の口を router で叩き、偽の道具（`testdata/trial`）で最後まで走らせて、
//! 状態の口・知らせの口・置き場を外から読む。本物の restic と PostgreSQL での通しは Windows の配布の試験
//! （`tools/release/backup-install.sh`）が見る。
#![allow(clippy::unwrap_used, clippy::await_holding_lock)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ashiato_build_stamp::Channel;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use http_body_util::BodyExt as _;
use serde_json::{json, Value};
use tower::ServiceExt as _;

use super::*;
use crate::backup::plan::GIB;
use crate::backup::run::DriveSpace;
use crate::st30_tests::run::Site;
use crate::st30_tests::sched::jst;

const TOKEN: &str = "test-token-0123456789abcdef";
/// 作り物の鍵。
const KEY: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// 紙から打つ形（小文字・4 字ごとの区切り）。
const TYPED: &str = "0123-4567 89ab-cdef ghjk-mnpq rstv-wxyz";
const WRONG: &str = "ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ-ZZZZ";
const TRIAL: &str = "/backup/offsite/restore-trial";
const NOW: &str = "2026-12-01T10:00:00";

struct Trial {
    site: Site,
    _env: crate::st55_tests::EnvRestore,
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl Trial {
    /// 日曜の完全の組が 1 つ拠点外へ送れている状態。
    async fn new() -> Self {
        let lock = crate::st55_tests::env_lock();
        let env = crate::st55_tests::EnvRestore::save(&[
            "ASHIATO_SETTINGS_PATH",
            "ASHIATO_SERVICE_MODE",
            "ASHIATO_OFFSITE_ALLOWED_NETS",
        ]);
        std::env::set_var("ASHIATO_OFFSITE_ALLOWED_NETS", "127.0.0.0/8");
        std::env::remove_var("ASHIATO_SETTINGS_PATH");
        std::env::remove_var("ASHIATO_SERVICE_MODE");
        let site = Site::new().await;
        let trial = Self {
            site,
            _env: env,
            _lock: lock,
        };
        for tool in ["restic", "postgres"] {
            let script = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("testdata/trial/fake_{tool}.sh"));
            std::os::unix::fs::symlink(script, trial.site.path("tools").join(tool)).unwrap();
        }
        crate::offsite::key::write_stored_for_test(
            &trial.state(),
            &OffsiteKey::parse(KEY).unwrap(),
        )
        .unwrap();
        fs::write(trial.state().join("media/a.jpg"), b"photo").unwrap();
        trial.site.set_now(jst("2026-11-29T02:00:00"));
        let set = crate::backup::run::run_once(
            &trial.site.pool,
            &trial.config(),
            SetKind::Full,
            &trial.site.clock(),
        )
        .await
        .unwrap();
        // 送れた写しは、置き場の組とは別の物として持つ（壊す試験が置き場を触らないように）
        let copied = trial.site.path("sent").join(set.name.as_str());
        copy_tree(&trial.site.sets_dir().join(set.name.as_str()), &copied);
        trial.site.tool_file("snapshot", copied.to_str().unwrap());
        trial.site.tool_file("restic_key", KEY);
        trial.site.tool_file(
            "snapshots",
            &json!([
                {"id": "older", "tags": ["full"], "time": "2026-11-21T17:00:00Z", "paths": ["/srv/state/set"]},
                {"id": "newest", "tags": ["full"], "time": "2026-11-28T17:00:00Z", "paths": ["/srv/state/set"]},
                {"id": "piece", "tags": ["part"], "time": "2026-11-29T17:00:00Z"},
            ])
            .to_string(),
        );
        trial.sent(Some("2026-11-29T03:00:00"));
        trial
    }

    fn state(&self) -> PathBuf {
        self.site.path("state")
    }

    fn sent(&self, at: Option<&str>) {
        let mut record = crate::offsite::status::read(&self.state());
        record.last_sent = at.map(|at| crate::offsite::status::OffsiteSent {
            name: "sent".into(),
            started_at: jst(at),
            finished_at: jst(at),
        });
        crate::offsite::status::write(&self.state(), &record).unwrap();
    }

    /// 送り手が送り終えたときと同じ形で、`url` の保管庫 `id` へ送れたことにする。
    fn sent_to(&self, url: &str, id: &str, at: &str) {
        self.site.tool_file("repository_id", id);
        let mut record = crate::offsite::status::read(&self.state());
        record.record_sent(sent_at(at), CopyTarget::new(url, id));
        crate::offsite::status::write(&self.state(), &record).unwrap();
    }

    /// 保管先を `url` にした設定。
    fn config_at(&self, url: &str) -> BackupConfig {
        let mut settings = self.settings();
        settings.insert("ASHIATO_OFFSITE_URL".into(), url.into());
        self.site.config_for(Channel::Official, &settings)
    }

    fn settings(&self) -> BTreeMap<String, String> {
        let mut settings = self.site.settings();
        let tool = |name: &str| self.site.path("tools").join(name).display().to_string();
        settings.insert(
            "ASHIATO_OFFSITE_URL".into(),
            "rest:http://127.0.0.1:1/r".into(),
        );
        settings.insert("ASHIATO_OFFSITE_PASSWORD".into(), "rest-pw".into());
        settings.insert("ASHIATO_RESTIC".into(), tool("restic"));
        settings.insert("PG_POSTGRES".into(), tool("postgres"));
        settings
    }

    fn config(&self) -> BackupConfig {
        self.site.config_for(Channel::Official, &self.settings())
    }

    fn app_with(&self, config: BackupConfig, at: &str) -> crate::App {
        self.site.set_now(jst(at));
        let sender =
            crate::offsite::sender::Sender::new(crate::backup::offsite_sender_config(&config)())
                .unwrap();
        running(crate::App::for_test(self.site.pool.clone(), TOKEN))
            .with_backup(Some(config))
            .with_backup_sender(Arc::new(Mutex::new(Some(Arc::new(Mutex::new(sender))))))
            .at(jst(at))
    }

    fn app(&self, at: &str) -> crate::App {
        self.app_with(self.config(), at)
    }

    fn succeeded(&self, at: &str) {
        write(
            &self.state(),
            &TrialRecord {
                last_success: Some(TrialSuccess {
                    at: jst(at),
                    copy_taken_at: jst(at),
                    records: 1,
                }),
                ..TrialRecord::default()
            },
        )
        .unwrap();
    }
}

const HOME: &str = "rest:http://127.0.0.1:1/r";
const AWAY: &str = "rest:http://127.0.0.1:2/r";

fn sent_at(at: &str) -> crate::offsite::status::OffsiteSent {
    crate::offsite::status::OffsiteSent {
        name: "sent".into(),
        started_at: jst(at),
        // 本物の時計と同じく、台帳（マイクロ秒まで）より細かい端数を持つ
        finished_at: jst(at) + TimeDelta::nanoseconds(123_456_789),
    }
}

/// 起動の直後を過ぎた、予定の仕事が動いているサーバにする（知らせの判定が出る）。
fn running(app: crate::App) -> crate::App {
    let mut progress = crate::backup::BackupProgress::new(jst("2026-01-01T00:00:00"));
    progress.settle();
    app.with_backup_state(crate::backup::BackupState::Running(Arc::new(Mutex::new(
        progress,
    ))))
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

/// フォルダの下の全部のファイルの場所と中身。
fn contents(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                found.insert(path.clone(), fs::read(path).unwrap());
            }
        }
    }
    found
}

async fn send(
    app: &crate::App,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: String,
) -> (StatusCode, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let response = crate::router(app.clone())
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn cookie(app: &crate::App) -> String {
    crate::testdb::web_cookie(app, app.web_password_for_test()).await
}

async fn press(app: &crate::App, key: &str) -> (StatusCode, String) {
    let cookie = cookie(app).await;
    send(
        app,
        "POST",
        TRIAL,
        Some(&cookie),
        json!({ "key": key }).to_string(),
    )
    .await
}

async fn get(app: &crate::App, uri: &str) -> Value {
    let cookie = cookie(app).await;
    let (status, body) = send(app, "GET", uri, Some(&cookie), String::new()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    serde_json::from_str(&body).unwrap()
}

async fn trial_status(app: &crate::App) -> Value {
    get(app, "/backup-status").await["restore_trial"].clone()
}

/// 知らせの口に出ている、試しの促し。
async fn prompt(app: &crate::App) -> Option<Value> {
    // 知らせの記録は人ごとに DB に残るので、呼ぶたびに別の人にする
    let uri = format!("/server-alerts?user_id={}", uuid::Uuid::new_v4());
    get(app, &uri).await["alerts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|alert| alert["kind"] == "restore_trial_due")
        .cloned()
}

async fn wait(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(60), "{what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// 押して、終わるまで待ち、結果の状態を返す。
async fn try_restore(app: &crate::App, key: &str) -> Value {
    let (status, body) = press(app, key).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    wait("試しが終わらない", || {
        app.restore_trial.running_since().is_none()
    })
    .await;
    trial_status(app).await
}

// --- 促す時期 ---------------------------------------------------------------------------

fn success(at: &str) -> TrialRecord {
    TrialRecord {
        last_success: Some(TrialSuccess {
            at: jst(at),
            copy_taken_at: jst(at),
            records: 1,
        }),
        ..TrialRecord::default()
    }
}

#[test]
fn restore_trial_is_due_at_exactly_six_calendar_months() {
    let sent = Some(jst("2026-01-01T00:00:00"));
    let due = |record: &TrialRecord, now: &str| due_since(record, true, sent, jst(now));
    let record = success("2026-06-15T09:00:00");
    assert_eq!(due(&record, "2026-12-15T08:59:59"), None);
    assert_eq!(
        due(&record, "2026-12-15T09:00:00"),
        Some(jst("2026-12-15T09:00:00"))
    );
    // 月末は、その月の終わりに詰める（日本時間の暦）
    assert_eq!(
        due(&success("2026-08-31T00:30:00"), "2027-02-28T00:30:00"),
        Some(jst("2027-02-28T00:30:00"))
    );
}

#[test]
fn restore_trial_ignores_a_success_from_the_future() {
    let sent = Some(jst("2026-01-01T00:00:00"));
    let record = success("2036-01-01T00:00:00");
    assert_eq!(
        due_since(&record, true, sent, jst("2026-12-01T00:00:00")),
        sent
    );
    // 1 日までのずれは、時計合わせの揺れとして数える
    let record = success("2026-12-01T12:00:00");
    assert_eq!(
        due_since(&record, true, sent, jst("2026-12-01T00:00:00")),
        None
    );
}

// Scenario: 拠点外へ送れていて一度も試していなければ、試す時期と知らせる
#[tokio::test]
async fn restore_trial_prompts_when_never_tried() {
    let trial = Trial::new().await;
    let app = trial.app(NOW);

    let alert = prompt(&app).await.expect("促しが無い");
    assert_eq!(alert["last_success_at"], Value::Null);
    let status = trial_status(&app).await;
    assert_eq!(status["ready"], true);
    assert_eq!(status["due"], true);
}

// Scenario: 前に戻せてから 6 か月たつと、試す時期と知らせる
#[tokio::test]
async fn restore_trial_prompts_again_after_six_months() {
    let trial = Trial::new().await;
    trial.succeeded("2026-06-01T10:00:00");

    assert!(prompt(&trial.app("2026-12-01T09:59:00")).await.is_none());
    let alert = prompt(&trial.app("2026-12-01T10:00:00")).await.unwrap();
    assert_eq!(
        alert["last_success_at"]
            .as_str()
            .unwrap()
            .parse::<DateTime<Utc>>()
            .unwrap(),
        jst("2026-06-01T10:00:00")
    );
}

// Scenario: 拠点外へ送れていないか、切ってあるか、設定が無ければ、試す時期と知らせない
#[tokio::test]
async fn restore_trial_does_not_prompt_without_a_copy() {
    let trial = Trial::new().await;
    trial.sent(None);
    let app = trial.app(NOW);
    assert!(prompt(&app).await.is_none());
    assert_eq!(trial_status(&app).await["ready"], false);
    let (status, body) = press(&app, TYPED).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(body.contains("no_copy"));

    trial.sent(Some("2026-11-29T03:00:00"));
    let mut controls = crate::backup::controls::Controls::default();
    controls.offsite.enabled = false;
    crate::backup::controls::write(&trial.config().controls_file(), &controls).unwrap();
    assert!(prompt(&trial.app(NOW)).await.is_none(), "切ってある");
    controls.offsite.enabled = true;
    crate::backup::controls::write(&trial.config().controls_file(), &controls).unwrap();
    assert!(prompt(&trial.app(NOW)).await.is_some());

    let mut settings = trial.settings();
    settings.remove("ASHIATO_OFFSITE_URL");
    let config = trial.site.config_for(Channel::Official, &settings);
    let app = running(crate::App::for_test(trial.site.pool.clone(), TOKEN))
        .with_backup(Some(config))
        .at(jst(NOW));
    assert!(prompt(&app).await.is_none(), "未設定");
    let (status, body) = press(&app, TYPED).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(body.contains("not_configured"));
}

// Scenario: 収集を全部止めている間も、戻せるかを試す時期を知らせる
#[tokio::test]
async fn restore_trial_prompts_while_collection_is_paused() {
    let trial = Trial::new().await;
    let app = trial.app(NOW);
    let user = uuid::Uuid::new_v4();
    let op = json!([{
        "id": uuid::Uuid::new_v4(), "user_id": user, "pause_id": uuid::Uuid::new_v4(), "action": "start",
        "kinds": ["location", "media", "app_usage", "pc_window", "pc_browser"],
        "end_at": jst("2027-01-31T00:00:00"),
    }]);
    let session = cookie(&app).await;
    let (status, body) = send(&app, "POST", "/pauses", Some(&session), op.to_string()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let open = get(&app, &format!("/pauses?user_id={user}")).await["open"].clone();
    assert_eq!(open[0]["state"], "active");
    let alerts = get(&app, &format!("/server-alerts?user_id={user}")).await["alerts"].clone();
    assert!(
        alerts
            .as_array()
            .unwrap()
            .iter()
            .any(|alert| alert["kind"] == "restore_trial_due"),
        "{alerts}"
    );
}

#[tokio::test]
async fn restore_trial_prompts_when_the_record_is_broken() {
    let trial = Trial::new().await;
    fs::write(trial.state().join("offsite/restore-trial.json"), b"{broken").unwrap();
    assert!(prompt(&trial.app(NOW)).await.is_some());
}

// --- 試し -------------------------------------------------------------------------------

// Scenario: 紙の鍵で試すと、最新の完全の写しの件数と日付が残り、知らせが消える
#[tokio::test]
async fn restore_trial_success_records_the_copy_and_clears_the_prompt() {
    let trial = Trial::new().await;
    let app = trial.app(NOW);
    assert!(prompt(&app).await.is_some());

    let status = try_restore(&app, TYPED).await;

    assert_eq!(status["last_failure"], Value::Null, "{status}");
    assert_eq!(status["last_success"]["records"], 42);
    let at = |value: &Value| value.as_str().unwrap().parse::<DateTime<Utc>>().unwrap();
    assert_eq!(
        at(&status["last_success"]["copy_taken_at"]),
        jst("2026-11-29T02:00:00")
    );
    assert_eq!(at(&status["next_due"]), jst("2027-06-01T10:00:00"));
    assert_eq!(status["due"], false);
    assert!(prompt(&app).await.is_none());
    let restores: Vec<_> = trial
        .site
        .calls("restic")
        .into_iter()
        .filter(|call| call.contains(" restore "))
        .collect();
    assert_eq!(restores.len(), 1);
    assert!(restores[0].contains(" --no-lock restore newest:/srv/state/set --verify "));
    assert!(!trial_dir(&trial.state()).exists(), "一時の場所が残った");
}

// Scenario: 試しは、うまくいっても失敗しても、本番のデータと写しを変えない
#[tokio::test]
async fn restore_trial_changes_nothing_but_its_own_record() {
    let trial = Trial::new().await;
    let app = trial.app(NOW);
    // 写しの設定が、別の置き場やログの場所を指していても使わない
    let copied = PathBuf::from(fs::read_to_string(trial.site.path("tools/snapshot")).unwrap());
    let outside = trial.site.path("outside");
    fs::write(
        copied.join("db/postgresql.conf"),
        format!(
            "data_directory='{0}'\nlogging_collector=on\nlog_directory='{0}'\nport=5432\n",
            outside.display()
        ),
    )
    .unwrap();
    let events = "SELECT count(*) FROM core.event";
    let count = || async {
        sqlx::query_scalar::<_, i64>(events)
            .fetch_one(&trial.site.pool)
            .await
            .unwrap()
    };
    let before = (contents(&trial.state()), count().await);
    let unchanged = |what: &str| {
        let mut after = contents(&trial.state());
        after.remove(&trial.state().join("offsite/restore-trial.json"));
        assert_eq!(
            after.keys().collect::<Vec<_>>(),
            before.0.keys().collect::<Vec<_>>(),
            "{what}"
        );
        assert!(after == before.0, "{what}: 中身が変わった");
    };

    let ok = try_restore(&app, TYPED).await;
    assert_eq!(ok["last_success"]["records"], 42, "{ok}");
    unchanged("戻せた");
    for (file, mode) in [
        ("restic_mode", "unreachable"),
        ("restic_mode", "corrupt"),
        ("mode", "verify-fail"),
        ("postgres_mode", "fail"),
    ] {
        trial.site.tool_file(file, mode);
        let failed = try_restore(&app, TYPED).await;
        assert_ne!(failed["last_failure"], Value::Null, "{mode}");
        unchanged(mode);
        trial.site.tool_file(file, "ok");
    }
    assert_eq!(count().await, before.1);
    assert!(!outside.exists());
    // 道具に渡した場所は、どれも一時の場所の中か保管庫だけ
    let opened = trial.site.calls("postgres");
    let inside = trial_dir(&trial.state()).display().to_string();
    assert!(!opened.is_empty());
    for call in opened {
        assert!(call.starts_with(&format!("postgres --single -D {inside}/")));
        assert!(call.contains(&format!("-c data_directory={inside}/")));
    }
    // 保管庫には錠のファイルも書かない
    let calls = trial.site.calls("restic");
    assert!(!calls.is_empty());
    for call in calls {
        assert!(call.contains(" --no-lock "), "{call}");
    }
    let conf = fs::read_to_string(trial.site.path("tools/postgres_conf")).unwrap();
    assert!(conf.contains("listen_addresses = ''") && !conf.contains("log_directory"));
    assert!(!trial.site.path("tools/pgpassword_leak").exists());
}

// Scenario: 打った鍵は、合っていても違っていても、ログ・状態・応答・道具の引数・ファイルに残らない
#[tokio::test]
async fn restore_trial_never_keeps_the_typed_key() {
    let log = crate::archive_flow_tests::captured_log().clone();
    let trial = Trial::new().await;
    let config = trial.config();
    let app = trial.app_with(config, NOW);
    let stored = contents(&trial.state());
    let mut said = String::new();
    // 誤りの文に本文が混ざりやすい形も通す: 鍵でない字・形の違う JSON・途中で切れた JSON
    let cookie = cookie(&app).await;
    let half = "HALF-TYPED-SECRET";
    for body in [
        json!({ "key": half }).to_string(),
        json!({ "key": [half] }).to_string(),
        json!([half]).to_string(),
        format!("{{\"key\": \"{half}"),
    ] {
        let (status, answer) = send(&app, "POST", TRIAL, Some(&cookie), body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(answer, r#"{"error":"invalid_key"}"#);
        said.push_str(&answer);
    }
    let wrong = try_restore(&app, WRONG).await;
    assert_eq!(wrong["last_failure"]["reason"], "key_mismatch");
    trial.site.tool_file("restic_mode", "corrupt");
    said.push_str(&try_restore(&app, TYPED).await.to_string());
    trial.site.tool_file("restic_mode", "ok");
    let ok = try_restore(&app, TYPED).await;
    assert_eq!(ok["last_success"]["records"], 42, "{ok}");
    said.push_str(&format!("{wrong}{ok}{}", get(&app, "/server-alerts").await));
    said.push_str(&format!("{:?}", OffsiteKey::parse(TYPED).unwrap()));
    said.push_str(&fs::read_to_string(trial.site.path("tools/calls")).unwrap());
    said.push_str(&fs::read_to_string(trial.site.path("tools/postgres_stdin")).unwrap());
    said.push_str(&String::from_utf8_lossy(&log.0.lock().unwrap()));
    for (path, body) in contents(&trial.state()) {
        // 前からあるファイル（サーバの持つ鍵の控えなど）は、中身が変わっていない事を見る
        if let Some(before) = stored.get(&path) {
            if *before == body {
                continue;
            }
        }
        said.push_str(&format!(
            "{}{}",
            path.display(),
            String::from_utf8_lossy(&body)
        ));
    }
    assert!(said.contains("restore_trial"), "ログを拾えていない");
    for typed in [KEY, TYPED, WRONG, half, &WRONG.replace('-', "")] {
        assert!(
            !said.to_uppercase().contains(&typed.to_uppercase()),
            "打った字が残っている"
        );
    }
}

// Scenario: 戻せなければ、理由が出て、知らせは残る
#[tokio::test]
async fn restore_trial_failures_keep_the_prompt_and_say_why() {
    let trial = Trial::new().await;
    let app = trial.app(NOW);
    let copied = PathBuf::from(fs::read_to_string(trial.site.path("tools/snapshot")).unwrap());
    let photo = copied.join("media/a.jpg");
    let manifest = copied.join("db/backup_manifest");

    for (file, mode, reason) in [
        ("restic_mode", "unreachable", "unreachable"),
        ("restic_mode", "unauthorized", "auth_failed"),
        ("restic_mode", "corrupt", "damaged"),
        ("restic_mode", "no-space", "no_space"),
        ("mode", "verify-fail", "damaged"),
        ("postgres_mode", "fail", "damaged"),
        ("postgres_mode", "sql-error", "damaged"),
    ] {
        trial.site.tool_file(file, mode);
        let status = try_restore(&app, TYPED).await;
        assert_eq!(status["last_failure"]["reason"], reason, "{mode}");
        assert!(prompt(&app).await.is_some(), "{mode}: 知らせが消えた");
        assert!(!trial_dir(&trial.state()).exists(), "{mode}: 残った");
        trial.site.tool_file(file, "ok");
    }

    // 中身の欠けた写し
    fs::write(&photo, b"pho").unwrap();
    assert_eq!(
        try_restore(&app, TYPED).await["last_failure"]["reason"],
        "damaged"
    );
    fs::remove_file(&photo).unwrap();
    assert_eq!(
        try_restore(&app, TYPED).await["last_failure"]["reason"],
        "damaged"
    );
    // 外を指すリンクは開かない
    fs::write(&photo, b"photo").unwrap();
    std::os::unix::fs::symlink(trial.site.path("state"), copied.join("db/pg_wal")).unwrap();
    assert_eq!(
        try_restore(&app, TYPED).await["last_failure"]["reason"],
        "damaged"
    );
    fs::remove_file(copied.join("db/pg_wal")).unwrap();
    let original = fs::read(&manifest).unwrap();
    fs::write(&manifest, b"{}").unwrap();
    assert_eq!(
        try_restore(&app, TYPED).await["last_failure"]["reason"],
        "damaged"
    );
    fs::write(&manifest, original).unwrap();

    trial.site.tool_file(
        "snapshots",
        r#"[{"id":"p","tags":["part"],"time":"2026-11-29T17:00:00Z"}]"#,
    );
    assert_eq!(
        try_restore(&app, TYPED).await["last_failure"]["reason"],
        "no_copy"
    );
    trial.site.tool_file(
        "snapshots",
        r#"[{"id":"newest","tags":["full"],"time":"2026-11-28T17:00:00Z","paths":["/srv/state/set"]}]"#,
    );

    // 直れば戻せて、前の失敗は消える
    let status = try_restore(&app, TYPED).await;
    assert_eq!(status["last_failure"], Value::Null, "{status}");
    assert!(prompt(&app).await.is_none());
}

// Scenario: 空きが足りなければ取り出さず、足りない大きさを出す
#[tokio::test]
async fn restore_trial_needs_room_and_leaves_the_margin() {
    let trial = Trial::new().await;
    *trial.site.space.lock().unwrap() = DriveSpace {
        total: 100 * GIB,
        free: 20 * GIB,
    };
    let app = trial.app(NOW);

    let failure = try_restore(&app, TYPED).await["last_failure"].clone();

    assert_eq!(failure["reason"], "no_space");
    assert_eq!(failure["needed_bytes"], 20 * GIB + 1_000_000);
    assert_eq!(failure["free_bytes"], 20 * GIB);
    assert!(!trial
        .site
        .calls("restic")
        .iter()
        .any(|call| call.contains(" restore ")));
}

// Scenario: 試している間は、二つ目の試しを断り、拠点内のバックアップは止めない
#[tokio::test]
async fn restore_trial_runs_alone_and_does_not_block_local_backups() {
    let trial = Trial::new().await;
    trial.site.tool_file("restic_mode", "hang");
    let app = trial.app(NOW);
    let (status, _) = press(&app, TYPED).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let half = trial_dir(&trial.state()).join("out/half");
    wait("取り出しが始まらない", || half.exists()).await;
    assert_ne!(trial_status(&app).await["running_since"], Value::Null);

    let (status, body) = press(&app, TYPED).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(body.contains("busy"));
    let cookie = cookie(&app).await;
    let uri = "/backup/offsite/send-now";
    let (status, body) = send(&app, "POST", uri, Some(&cookie), "{}".into()).await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "試しの間の送りは待たせずに断る"
    );
    assert!(body.contains("busy"));
    // 拠点内の回は、試しの間も取れる
    trial.site.set_now(jst("2026-12-01T11:00:00"));
    crate::backup::run::run_once(
        &trial.site.pool,
        &trial.config(),
        SetKind::Full,
        &trial.site.clock(),
    )
    .await
    .unwrap();

    // 取りやめると、子を止めて一時の場所を消す
    let (status, _) = send(&app, "DELETE", TRIAL, Some(&cookie), String::new()).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    wait("取りやめが終わらない", || {
        app.restore_trial.running_since().is_none()
    })
    .await;
    assert_eq!(
        trial_status(&app).await["last_failure"]["reason"],
        "cancelled"
    );
    assert!(!trial_dir(&trial.state()).exists());
    let (status, _) = send(&app, "DELETE", TRIAL, Some(&cookie), String::new()).await;
    assert_eq!(status, StatusCode::CONFLICT);
}

// Scenario: 空きが足りずに拠点内の回が取れないときは、試しをやめて回を先に取る
#[tokio::test]
async fn restore_trial_gives_its_space_to_the_local_backup() {
    let trial = Trial::new().await;
    trial.site.tool_file("restic_mode", "hang");
    let app = trial.app(NOW);
    press(&app, TYPED).await;
    let half = trial_dir(&trial.state()).join("out/half");
    wait("取り出しが始まらない", || half.exists()).await;
    // 取り出した分（疎なファイルで大きく見せる）だけ、空きが余白より少ない
    fs::File::create(half.with_file_name("big"))
        .unwrap()
        .set_len(30 * GIB)
        .unwrap();
    let mut config = trial.config();
    let dir = trial_dir(&trial.state());
    config.space = Arc::new(move |_| {
        Some(DriveSpace {
            total: 100 * GIB,
            free: if dir.exists() { 10 * GIB } else { 40 * GIB },
        })
    });
    trial.site.set_now(jst("2026-12-01T11:00:00"));
    crate::backup::run::run_once(
        &trial.site.pool,
        &config,
        SetKind::Full,
        &trial.site.clock(),
    )
    .await
    .unwrap();

    wait("試しが終わらない", || {
        app.restore_trial.running_since().is_none()
    })
    .await;
    assert_eq!(
        trial_status(&app).await["last_failure"]["reason"],
        "no_space"
    );
    assert!(!trial_dir(&trial.state()).exists());
}

// Scenario: 拠点外へ送っている間は、試しを断る
#[tokio::test]
async fn restore_trial_waits_for_the_sender() {
    let trial = Trial::new().await;
    let app = trial.app(NOW);
    let sender = app.backup_sender.lock().unwrap().clone().unwrap();
    let sending = sender.lock().unwrap();
    let (status, body) = press(&app, TYPED).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(body.contains("busy"));
    drop(sending);
    assert_eq!(
        try_restore(&app, TYPED).await["last_success"]["records"],
        42
    );
}

// Scenario: 試しの途中でサーバが落ちると、次の起動で一時の場所が消え、止まったと出る
#[tokio::test]
async fn restore_trial_cleans_up_after_a_crash() {
    let trial = Trial::new().await;
    let left = trial_dir(&trial.state()).join("out/half");
    fs::create_dir_all(left.parent().unwrap()).unwrap();
    fs::write(&left, b"half").unwrap();
    // 外を指すリンクが残っていても、指す先は消さない
    std::os::unix::fs::symlink(trial.state().join("media"), left.with_file_name("link")).unwrap();
    write(
        &trial.state(),
        &TrialRecord {
            running: Some(jst("2026-12-01T09:00:00")),
            ..success("2026-05-01T09:00:00")
        },
    )
    .unwrap();
    let app = trial.app(NOW);

    spawn_recovery(&app.restore_trial, &trial.config(), jst(NOW));
    let gate = app.restore_trial.clone();
    wait("片付けが終わらない", || gate.slot().is_none()).await;

    assert!(!trial_dir(&trial.state()).exists());
    assert!(trial.state().join("media/a.jpg").exists());
    let status = trial_status(&app).await;
    assert_eq!(status["last_failure"]["reason"], "interrupted");
    assert_ne!(status["last_success"], Value::Null, "前に戻せた時刻は残る");
    assert!(prompt(&app).await.is_some());
}

// Scenario: 画面にログインしていなければ、試しを断る
#[tokio::test]
async fn restore_trial_requires_a_web_login() {
    let trial = Trial::new().await;
    let app = trial.app(NOW);
    let body = json!({ "key": TYPED }).to_string();
    let (status, _) = send(&app, "POST", TRIAL, None, body.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let request = Request::builder()
        .method("POST")
        .uri(TRIAL)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .body(Body::from(body.clone()))
        .unwrap();
    let response = crate::router(app.clone()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let request = Request::builder()
        .method("POST")
        .uri(TRIAL)
        .header(header::CONTENT_TYPE, "text/plain")
        .header(header::COOKIE, cookie(&app).await)
        .body(Body::from(body))
        .unwrap();
    let response = crate::router(app.clone()).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert!(app.restore_trial.running_since().is_none());
    assert!(trial.site.calls("restic").is_empty());
}

/// 本物の restic と rest-server（`tools/st31-offsite-env.sh`）で、取り出しと鍵違いを通す。DB を開く所だけ偽物。
// Scenario: 本物の保管庫から取り出して開き、違う鍵では開かない
#[tokio::test]
async fn restore_trial_reads_a_real_repository() {
    let trial = Trial::new().await;
    let restic = std::env::var("ASHIATO_TEST_RESTIC").expect("ST31 の rest-server 環境が必要です");
    let base = std::env::var("ASHIATO_TEST_REST_URL").expect("ST31 の rest-server 環境が必要です");
    let password =
        std::env::var("ASHIATO_TEST_REST_PASSWORD").expect("ST31 の rest-server 環境が必要です");
    let url = format!("{base}/restore-trial-{}", uuid::Uuid::new_v4().simple());
    let seeded = Restic::new(
        Path::new(&restic),
        &url,
        trial.site.path("seed-cache"),
        &password,
        &OffsiteKey::parse(KEY).unwrap(),
        &restic::NEVER_STOPS,
    );
    seeded.init().unwrap();
    let copied = PathBuf::from(fs::read_to_string(trial.site.path("tools/snapshot")).unwrap());
    seeded
        .backup_with_options(
            &copied,
            &["full".into(), "seq=1".into(), "pg=17".into()],
            jst("2026-11-29T02:00:00"),
            None,
        )
        .unwrap();
    let mut settings = trial.settings();
    settings.insert("ASHIATO_OFFSITE_URL".into(), url);
    settings.insert("ASHIATO_OFFSITE_PASSWORD".into(), password);
    settings.insert("ASHIATO_RESTIC".into(), restic);
    let app = trial.app_with(trial.site.config_for(Channel::Official, &settings), NOW);

    let wrong = try_restore(&app, WRONG).await;
    assert_eq!(wrong["last_failure"]["reason"], "key_mismatch", "{wrong}");
    let ok = try_restore(&app, TYPED).await;
    assert_eq!(ok["last_failure"], Value::Null, "{ok}");
    assert_eq!(ok["last_success"]["records"], 42);
    assert!(!trial_dir(&trial.state()).exists());
}

// --- 保管先か鍵を替えた後 ---------------------------------------------------------------

/// 1 台の端末が続けて読む一覧の、試しの促し。
async fn polled(app: &crate::App, user: uuid::Uuid) -> Option<Value> {
    let uri = format!("/server-alerts?user_id={user}&device_id=phone");
    get(app, &uri).await["alerts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|alert| alert["kind"] == "restore_trial_due")
        .cloned()
}

// Scenario: 保管先を替えると、新しい保管先へ初めて送れた時に、試す時期と知らせる
#[tokio::test]
async fn restore_trial_prompts_once_the_new_storage_has_a_copy() {
    let trial = Trial::new().await;
    let user = uuid::Uuid::new_v4();
    trial.sent_to(HOME, "home", "2026-11-29T03:00:00");
    let app = trial.app(NOW);
    let first = polled(&app, user).await.unwrap();
    assert_eq!(first["trial_standing"], "never");
    assert_eq!(
        try_restore(&app, TYPED).await["last_success"]["records"],
        42
    );
    assert!(polled(&app, user).await.is_none());

    // 替えただけで、まだ送れていない
    let app = trial.app_with(trial.config_at(AWAY), "2026-12-02T10:00:00");
    assert!(polled(&app, user).await.is_none(), "試す写しがまだ無い");
    let status = trial_status(&app).await;
    assert_eq!(status["ready"], false);
    assert_eq!(status["last_success"], Value::Null, "前の保管先の結果");
    assert_eq!(status["next_due"], Value::Null);
    let (code, body) = press(&app, TYPED).await;
    assert_eq!(code, StatusCode::CONFLICT);
    assert!(body.contains("no_copy"));

    trial.sent_to(AWAY, "away", "2026-12-02T11:00:00");
    let app = trial.app_with(trial.config_at(AWAY), "2026-12-02T12:00:00");
    let replaced = polled(&app, user).await.expect("替えた後の促しが無い");
    assert_eq!(replaced["trial_standing"], "replaced");
    assert_eq!(replaced["last_success_at"], Value::Null);
    assert_ne!(replaced["alert_id"], first["alert_id"]);
    assert_eq!(trial_status(&app).await["standing"], "replaced");

    // 同じ保管先へ次を送っても、同じ知らせのまま（通知は 1 回）
    trial.sent_to(AWAY, "away", "2026-12-09T03:00:00");
    let app = trial.app_with(trial.config_at(AWAY), "2026-12-09T10:00:00");
    for _ in 0..3 {
        let again = polled(&app, user).await.unwrap();
        assert_eq!(again["alert_id"], replaced["alert_id"]);
    }

    let status = try_restore(&app, TYPED).await;
    assert_eq!(status["due"], false, "{status}");
    assert!(polled(&app, user).await.is_none());
}

// Scenario: 鍵を替えて同じ場所に新しい保管庫ができても、前の促しとは別に知らせる
#[tokio::test]
async fn restore_trial_prompts_after_the_key_is_replaced() {
    let trial = Trial::new().await;
    let user = uuid::Uuid::new_v4();
    trial.sent_to(HOME, "home", "2026-05-01T03:00:00");
    trial.succeeded("2026-05-01T10:00:00");
    adopt(&trial.state());
    let mut record = read(&trial.state());
    record.success_target = Some(CopyTarget::new(HOME, "home"));
    write(&trial.state(), &record).unwrap();
    let old = polled(&trial.app(NOW), user).await.unwrap();
    assert_ne!(old["last_success_at"], Value::Null, "6 か月の促し");

    // 鍵を替えると新しい保管庫になり、id が替わる。前の促しが出たままでも、別の知らせになる
    let key = WRONG;
    trial.site.tool_file("restic_key", &key.replace('-', ""));
    trial.sent_to(HOME, "rekeyed", "2026-12-02T03:00:00");
    let app = trial.app("2026-12-02T10:00:00");
    let new = polled(&app, user).await.unwrap();
    assert_ne!(new["alert_id"], old["alert_id"], "通知がもう 1 回出ない");
    assert_eq!(new["last_success_at"], Value::Null);
    assert_eq!(new["trial_standing"], "replaced");
    for _ in 0..3 {
        assert_eq!(
            polled(&app, user).await.unwrap()["alert_id"],
            new["alert_id"],
            "知らせを開き直し続けている"
        );
    }

    // 古い紙では戻せない
    let wrong = try_restore(&app, TYPED).await;
    assert_eq!(wrong["last_failure"]["reason"], "key_mismatch");
    let failed = polled(&app, user).await.unwrap();
    assert_eq!(failed["trial_standing"], "failed");
    assert_eq!(failed["alert_id"], new["alert_id"]);
    assert_eq!(try_restore(&app, key).await["due"], false);

    // 見分けに使う控えに、鍵も、鍵から作った指紋（SHA-256 の先頭）も無い
    let kept = [
        fs::read_to_string(record_path(&trial.state())).unwrap(),
        serde_json::to_string(&crate::offsite::status::read(&trial.state()).sent_target).unwrap(),
    ]
    .concat()
    .to_lowercase();
    for key in [KEY, key] {
        let key = OffsiteKey::parse(key).unwrap();
        assert!(!kept.contains(&key.as_str().to_lowercase()));
        assert!(!kept.contains(&key.fingerprint()));
    }
}

// 前に戻せた保管先へ戻したとき、その 6 か月の期限が、戻した時刻より前でも、知らせを開き直し続けない
#[tokio::test]
async fn restore_trial_opens_one_prompt_after_returning_to_an_old_storage() {
    let trial = Trial::new().await;
    let user = uuid::Uuid::new_v4();
    trial.sent_to(HOME, "home", "2026-05-01T03:00:00");
    let mut record = success("2026-05-01T10:00:00");
    record.success_target = Some(CopyTarget::new(HOME, "home"));
    write(&trial.state(), &record).unwrap();
    trial.sent_to(AWAY, "away", "2026-11-20T03:00:00");
    trial.sent_to(HOME, "home", "2026-11-29T03:00:00");
    let app = trial.app(NOW);
    let first = polled(&app, user).await.unwrap();
    assert_ne!(first["last_success_at"], Value::Null);
    for _ in 0..3 {
        assert_eq!(
            polled(&app, user).await.unwrap()["alert_id"],
            first["alert_id"]
        );
    }
}

// Scenario: 同じ保管先と同じ鍵のまま設定を保存し直しても、試す時期と知らせない
#[tokio::test]
async fn restore_trial_stays_quiet_when_the_same_storage_is_saved_again() {
    let trial = Trial::new().await;
    trial.sent_to(HOME, "home", "2026-11-29T03:00:00");
    assert_eq!(try_restore(&trial.app(NOW), TYPED).await["due"], false);
    // 保存し直し・一度外して戻す・末尾の `/` の違い・取り違えた紙を入れて戻す
    for (url, at) in [
        (HOME, "2026-12-02T10:00:00"),
        ("rest:http://127.0.0.1:1/r/", "2026-12-03T10:00:00"),
        (HOME, "2026-12-04T10:00:00"),
    ] {
        let away = trial.app_with(trial.config_at(AWAY), at);
        assert!(prompt(&away).await.is_none(), "送る前に戻した先");
        crate::offsite::key::write_stored_for_test(
            &trial.state(),
            &OffsiteKey::parse(WRONG).unwrap(),
        )
        .unwrap();
        assert!(prompt(&trial.app_with(trial.config_at(url), at))
            .await
            .is_none());
        crate::offsite::key::write_stored_for_test(
            &trial.state(),
            &OffsiteKey::parse(KEY).unwrap(),
        )
        .unwrap();
        trial.sent_to(url, "home", at);
        let app = trial.app_with(trial.config_at(url), at);
        assert!(prompt(&app).await.is_none(), "{url}");
        assert_eq!(trial_status(&app).await["last_success"]["records"], 42);
    }
}

/// 前の版（どの保管庫かを残さない）が書いたままの状態にする。
fn as_left_by_the_previous_version(trial: &Trial, receipt_sent: bool) {
    let offsite = trial.state().join("offsite");
    fs::write(
        offsite.join("status.json"),
        r#"{"status":"ok","last_sent":{"name":"s","started_at":"2026-11-28T17:00:00Z","finished_at":"2026-11-28T18:00:00Z"},"sending":null,"last_failure":null,"snapshots":1,"repository_bytes":1,"prune_skipped":null,"last_retention_only":null,"last_retention_deleted":0,"last_retention_reason":null,"key_fingerprint":null,"local_encryption":false}"#,
    )
    .unwrap();
    fs::write(
        offsite.join("restore-trial.json"),
        r#"{"last_success":{"at":"2026-11-30T01:00:00Z","copy_taken_at":"2026-11-28T17:00:00Z","records":7},"last_failure":null,"running":null}"#,
    )
    .unwrap();
    write_receipt_for(trial, HOME, "home", receipt_sent);
}

/// 保管庫の控え。`sent` は、そこへ送り終えた事があるか。
fn write_receipt_for(trial: &Trial, url: &str, id: &str, sent: bool) {
    let mut retention = crate::offsite::retention::RetentionState::default();
    if sent {
        retention.last_sent_snapshot = Some("newest".into());
        retention.last_sent_at = Some("2026-11-28T17:00:00Z".parse().unwrap());
    }
    crate::offsite::target::write_receipt(
        &trial.state(),
        &crate::offsite::target::RepositoryReceipt {
            url: url.into(),
            id: id.into(),
            retention,
        },
    )
    .unwrap();
}

// Scenario: 前の版で戻せた結果がある PC で版を上げても促さず、その後に保管先を替えると促す
#[tokio::test]
async fn restore_trial_keeps_the_result_of_the_previous_version() {
    let trial = Trial::new().await;
    as_left_by_the_previous_version(&trial, true);
    for _ in 0..2 {
        adopt(&trial.state());
        let app = trial.app(NOW);
        assert!(prompt(&app).await.is_none(), "版を上げただけで促した");
        assert_eq!(trial_status(&app).await["last_success"]["records"], 7);
    }
    // 上げた後の、同じ保管先への次の送り
    trial.sent_to(HOME, "home", "2026-12-06T03:00:00");
    assert!(prompt(&trial.app("2026-12-06T10:00:00")).await.is_none());

    trial.sent_to(HOME, "rekeyed", "2026-12-13T03:00:00");
    let alert = prompt(&trial.app("2026-12-13T10:00:00")).await.unwrap();
    assert_eq!(alert["trial_standing"], "replaced");
}

// Scenario: 版を上げるのと同時に保管庫の控えを外しても、前の結果を新しい保管庫の物とみなさない
#[tokio::test]
async fn restore_trial_is_bound_before_the_receipt_is_removed() {
    let trial = Trial::new().await;
    as_left_by_the_previous_version(&trial, true);
    let settings = trial.site.path("settings");
    fs::create_dir_all(&settings).unwrap();
    fs::write(settings.join("offsite-repo-new.request"), b"").unwrap();
    crate::offsite::target::consume_new_repository_request(&trial.state(), &settings).unwrap();
    adopt(&trial.state());
    assert!(prompt(&trial.app(NOW)).await.is_none());
    // 同じ起動で保管先も替えていたら、まだ送れていない新しい保管先を、試せる・戻せたと言わない
    let status = trial_status(&trial.app_with(trial.config_at(AWAY), NOW)).await;
    assert_eq!(status["ready"], false, "{status}");
    assert_eq!(status["last_success"], Value::Null, "{status}");
    trial.sent_to(HOME, "new", "2026-12-02T03:00:00");
    assert!(prompt(&trial.app("2026-12-02T10:00:00")).await.is_some());
}

// 前の版で保管先を替え、まだ送り終えていないまま上げたときは、前の結果を新しい保管先に結び付けない
#[tokio::test]
async fn restore_trial_does_not_bind_to_a_storage_without_a_copy() {
    let trial = Trial::new().await;
    as_left_by_the_previous_version(&trial, false);
    adopt(&trial.state());
    assert_eq!(sent_target(&trial.state()), None);
    // 新しい保管先へ送った印だけが控えに付き、送れた事を残す前に落ちた後の試し直し
    let mut receipt = crate::offsite::target::read_receipt(&trial.state())
        .unwrap()
        .unwrap();
    receipt.retention.last_sent_snapshot = Some("next".into());
    receipt.retention.last_sent_at = Some(jst("2026-12-01T02:00:00"));
    crate::offsite::target::write_receipt(&trial.state(), &receipt).unwrap();
    adopt(&trial.state());
    assert_eq!(sent_target(&trial.state()), None);
    trial.sent_to(HOME, "home", "2026-12-02T03:00:00");
    assert!(prompt(&trial.app("2026-12-02T10:00:00")).await.is_some());
}

/// 送り・設定の替え・試し・再起動をどの順に重ねても守る約束（作りに依らない）:
/// いまの保管先へ送れていて、最後に戻せたのがそこでなければ促し、そうでなければ促さない。
#[tokio::test]
async fn restore_trial_prompt_holds_in_every_order() {
    #[derive(Debug, Clone, Copy)]
    enum Step {
        Switch(usize),
        Send,
        Rekey,
        Succeed,
        Fail,
        Restart,
    }
    use Step::*;
    const STEPS: [Step; 7] = [Switch(0), Switch(1), Send, Rekey, Succeed, Fail, Restart];
    const DEPTH: u32 = 5;
    let trial = Trial::new().await;
    let base = trial.config();
    let now = jst(NOW);
    let orders = 0..STEPS.len().pow(DEPTH);
    // まっさらな所からと、前の版で送れて戻せた所へ上げた直後から
    for (upgraded, order) in [false, true]
        .into_iter()
        .flat_map(|upgraded| orders.clone().map(move |order| (upgraded, order)))
    {
        for file in ["restore-trial.json", "status.json", "state.json"] {
            let _ = fs::remove_file(trial.state().join("offsite").join(file));
        }
        let mut config = base.clone();
        let mut here = 0;
        let mut ids = [0, 0];
        let mut sent = None;
        let mut restored = None;
        if upgraded {
            as_left_by_the_previous_version(&trial, true);
            write_receipt_for(&trial, HOME, "0-0", true);
            adopt(&trial.state());
            sent = Some((0, 0));
            restored = sent;
        }
        let mut failed = None;
        let mut steps = Vec::new();
        for place in 0..DEPTH {
            let step = STEPS[order / STEPS.len().pow(place) % STEPS.len()];
            steps.push(step);
            let target = |here: usize, ids: [u32; 2]| {
                CopyTarget::new([HOME, AWAY][here], &format!("{here}-{}", ids[here]))
            };
            match step {
                Switch(to) => here = to,
                Rekey => ids[here] += 1,
                Send => {
                    // 送り手と同じ順: 結び付けを試し、控えを替え、送れた事を残す
                    adopt(&trial.state());
                    let copy = target(here, ids);
                    write_receipt_for(&trial, &copy.url, &copy.id, true);
                    let mut record = crate::offsite::status::read(&trial.state());
                    record.record_sent(sent_at("2026-11-29T03:00:00"), copy);
                    crate::offsite::status::write(&trial.state(), &record).unwrap();
                    sent = Some((here, ids[here]));
                }
                // 試せるのは、いまの保管先へ送れているときだけ
                Succeed | Fail if sent != Some((here, ids[here])) => {}
                Succeed => {
                    let mut record = success("2026-11-30T10:00:00");
                    record.success_target = Some(target(here, ids));
                    write(&trial.state(), &record).unwrap();
                    restored = sent;
                    failed = None;
                }
                Fail => {
                    let mut record = read(&trial.state());
                    record.last_failure = Some(failure(now, TrialFailureReason::Damaged));
                    record.failure_target = sent_target(&trial.state());
                    write(&trial.state(), &record).unwrap();
                    failed = sent;
                }
                Restart => adopt(&trial.state()),
            }
            config.offsite.repository = Some([HOME, AWAY][here].into());
            let prompt = alert(&config, now);
            let copy = sent.filter(|(place, _)| *place == here);
            assert_eq!(
                prompt.is_some(),
                copy.is_some() && restored != copy,
                "{upgraded} {steps:?}"
            );
            let Some(prompt) = prompt else { continue };
            assert_eq!(prompt.last_success_at, None, "{upgraded} {steps:?}");
            let expected = if failed == copy {
                TrialStanding::Failed
            } else if restored.is_some() || failed.is_some() {
                TrialStanding::Replaced
            } else {
                TrialStanding::Never
            };
            assert_eq!(prompt.standing, Some(expected), "{upgraded} {steps:?}");
            assert!(prompt.replaced_at.is_none_or(|at| prompt.since >= at));
        }
    }
}

// Scenario: 試して戻せなければ、携帯と PC の通知の文も「まだ戻せていません」になる
#[tokio::test]
async fn restore_trial_says_not_yet_after_a_failure() {
    let trial = Trial::new().await;
    trial.sent_to(HOME, "home", "2026-11-29T03:00:00");
    let app = trial.app(NOW);
    assert_eq!(prompt(&app).await.unwrap()["trial_standing"], "never");
    try_restore(&app, WRONG).await;
    assert_eq!(prompt(&app).await.unwrap()["trial_standing"], "failed");
    // 前に戻せた事があれば、戻せた時刻のほうを言う
    trial.succeeded("2026-05-01T10:00:00");
    let mut record = read(&trial.state());
    record.success_target = Some(CopyTarget::new(HOME, "home"));
    record.last_failure = Some(failure(jst(NOW), TrialFailureReason::Damaged));
    record.failure_target = record.success_target.clone();
    write(&trial.state(), &record).unwrap();
    let alert = prompt(&app).await.unwrap();
    assert_ne!(alert["last_success_at"], Value::Null);
    assert_eq!(alert.get("trial_standing"), None);
}

/// 本物の restic と rest-server で、送り手が送る所から通す。
// Scenario: 本物の保管庫で、保管先と鍵を替えて送ると促し、同じ保管庫へ送り直しても促さない
#[tokio::test]
async fn restore_trial_follows_real_repositories() {
    let trial = Trial::new().await;
    let env = |name: &str| std::env::var(name).expect("ST31 の rest-server 環境が必要です");
    let base = format!(
        "{}/rekey-{}",
        env("ASHIATO_TEST_REST_URL"),
        uuid::Uuid::new_v4().simple()
    );
    let new_key = WRONG;
    let config = |place: &str, key: &str| {
        crate::offsite::key::write_stored_for_test(
            &trial.state(),
            &OffsiteKey::parse(key).unwrap(),
        )
        .unwrap();
        let mut settings = trial.settings();
        settings.insert("ASHIATO_OFFSITE_URL".into(), format!("{base}-{place}"));
        settings.insert(
            "ASHIATO_OFFSITE_PASSWORD".into(),
            env("ASHIATO_TEST_REST_PASSWORD"),
        );
        settings.insert("ASHIATO_RESTIC".into(), env("ASHIATO_TEST_RESTIC"));
        trial.site.config_for(Channel::Official, &settings)
    };
    let send = |config: &BackupConfig| {
        let config = crate::backup::offsite_sender_config(config)();
        std::thread::spawn(move || {
            crate::offsite::sender::Sender::new(config)
                .unwrap()
                .send_latest()
        })
        .join()
        .unwrap()
    };
    // `Trial::new` が置いた「送れた」は、まだ無い保管庫の物なので外す
    fs::remove_file(trial.state().join("offsite/status.json")).unwrap();
    let later = "2027-01-10T10:00:00";
    let home = config("home", KEY);
    send(&home).unwrap();
    let app = trial.app_with(home.clone(), later);
    assert_eq!(prompt(&app).await.unwrap()["trial_standing"], "never");
    let ok = try_restore(&app, TYPED).await;
    assert_eq!(ok["due"], false, "{ok}");
    send(&home).unwrap();
    assert!(prompt(&trial.app_with(home.clone(), later)).await.is_none());

    // 前の版の記録（どの保管庫かが無い）を、起動のときに結び付けられなかったときも、送り手が送る前に結び付ける
    for file in ["status.json", "restore-trial.json"] {
        let path = trial.state().join("offsite").join(file);
        let mut old: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for added in ["sent_target", "success_target", "failure_target"] {
            old.as_object_mut().unwrap().remove(added);
        }
        fs::write(&path, old.to_string()).unwrap();
    }
    send(&home).unwrap();
    let app = trial.app_with(home, later);
    assert!(prompt(&app).await.is_none());
    assert_eq!(trial_status(&app).await["last_success"]["records"], 42);

    // 取り違えた紙は送れないだけで、替えた事にならない
    let mistaken = config("home", new_key);
    assert!(send(&mistaken).is_err());
    assert!(prompt(&trial.app_with(mistaken, later)).await.is_none());

    let away = config("away", new_key);
    assert!(prompt(&trial.app_with(away.clone(), later)).await.is_none());
    send(&away).unwrap();
    let app = trial.app_with(away, later);
    assert_eq!(prompt(&app).await.unwrap()["trial_standing"], "replaced");
    let old_paper = try_restore(&app, TYPED).await;
    assert_eq!(old_paper["last_failure"]["reason"], "key_mismatch");
    assert_eq!(prompt(&app).await.unwrap()["trial_standing"], "failed");
    let ok = try_restore(&app, new_key).await;
    assert_eq!(ok["last_success"]["records"], 42, "{ok}");
    assert!(prompt(&app).await.is_none());
}
