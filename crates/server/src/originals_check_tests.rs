// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 原本の毎週の確かめ（#611）を、本物の PostgreSQL と本物の置き場（一時フォルダ）に対して確かめる。
//! DB はほかの試験と共有なので、確かめた件数でなく、その試験の利用者の異常だけを見る。
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use chrono::{DateTime, TimeDelta, Utc};
use serde_json::{json, Value};
use tower::ServiceExt as _;

use crate::backup::plan::Schedule;
use crate::media_tests::{app_with, photo, placed, put, record, sha_of, store, unique_bytes, Tmp};
use crate::originals_check::{judge, CheckState, Checker, OriginalsCheck, Problem, Tried};
use crate::{router, App};

const TOKEN: &str = "test-token-0123456789abcdef";

/// 日曜 2:00 が完全のバックアップの既定なので、確かめは日曜 3:00（日本時間）から。
const FRIDAY: &str = "2026-12-11T03:00:00Z";
const SUNDAY_0259: &str = "2026-12-12T17:59:00Z";
const SUNDAY_0300: &str = "2026-12-12T18:00:00Z";

fn at(value: &str) -> DateTime<Utc> {
    value.parse().unwrap()
}

/// 置き場・サーバ・時計・確かめの仕事を 1 つにした物。
struct Site {
    tmp: Tmp,
    app: App,
    user: uuid::Uuid,
    clock: Arc<Mutex<DateTime<Utc>>>,
    checker: Checker,
    tried: Tried,
}

impl Site {
    async fn new() -> Self {
        let tmp = Tmp::new();
        let root = tmp.made();
        let check = OriginalsCheck::default();
        let app = app_with(root.clone())
            .await
            .with_originals_check(check.clone());
        let clock = Arc::new(Mutex::new(at(FRIDAY)));
        let shared = clock.clone();
        let checker = Checker {
            pool: app.pool.clone(),
            media_dir: Some(root),
            state: check,
            state_file: Some(tmp.root().with_file_name("originals-check.json")),
            schedule: Arc::new(Schedule::default),
            maintenance: Arc::default(),
            clock: Arc::new(move || *shared.lock().unwrap()),
            booted_at: at(FRIDAY) - TimeDelta::days(1),
        };
        Self {
            tmp,
            app,
            user: uuid::Uuid::new_v4(),
            clock,
            checker,
            tried: Tried::default(),
        }
    }

    /// 1 枚受け取り、置いたファイルの場所を返す。
    async fn stored(&self, source: &str, name: &str) -> (String, PathBuf) {
        let bytes = unique_bytes(name);
        let sha = sha_of(&bytes);
        let before = placed(&self.tmp.root());
        let item = record(
            self.user,
            source,
            &sha,
            name,
            "2026-12-01T03:04:05Z",
            json!({}),
        );
        store(&self.app, vec![item]).await;
        assert_eq!(
            put(&self.app, &sha, self.user, &bytes).await.0,
            StatusCode::CREATED
        );
        let new: Vec<String> = placed(&self.tmp.root())
            .into_iter()
            .filter(|p| !before.contains(p))
            .collect();
        assert_eq!(new.len(), 1);
        (sha, self.tmp.root().join(&new[0]))
    }

    fn set(&self, now: &str) {
        *self.clock.lock().unwrap() = at(now);
    }

    fn advance(&self, by: TimeDelta) {
        *self.clock.lock().unwrap() += by;
    }

    async fn review(&mut self) {
        self.checker.review(&mut self.tried).await;
    }

    /// この利用者の食い違い（ハッシュと種類）。
    fn found(&self) -> Vec<(String, Problem)> {
        let mut found: Vec<_> = self
            .checker
            .state
            .snapshot()
            .mismatches
            .into_iter()
            .filter(|m| m.user_id == self.user)
            .map(|m| (m.sha256, m.problem))
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    }

    async fn get(&self, uri: &str, web: bool) -> (StatusCode, Value) {
        let app = self.app.clone().at(*self.clock.lock().unwrap());
        let req = Request::builder()
            .uri(uri)
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
            .body(Body::empty())
            .unwrap();
        let req = if web {
            crate::testdb::as_web_session(&app, req).await
        } else {
            req
        };
        let res = router(app).oneshot(req).await.unwrap();
        let status = res.status();
        let body = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    /// `GET /server-alerts` の異常（種類と識別子）。
    async fn alerts(&self) -> Vec<(String, i64)> {
        let uri = format!("/server-alerts?user_id={}&device_id=phone-01", self.user);
        let (status, body) = self.get(&uri, false).await;
        assert_eq!(status, StatusCode::OK);
        body["alerts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                (
                    a["kind"].as_str().unwrap().to_owned(),
                    a["alert_id"].as_i64().unwrap(),
                )
            })
            .collect()
    }

    async fn kinds(&self) -> Vec<String> {
        self.alerts()
            .await
            .into_iter()
            .map(|(kind, _)| kind)
            .collect()
    }
}

// Scenario: 原本のファイルを 1 つ消すと、次の週の確かめが食い違いとして知らせる
// Scenario: 写しから元の場所へ戻すと、次の週を待たずに知らせが消える
#[tokio::test]
async fn originals_check_reports_a_deleted_file_next_week_and_clears_when_restored() {
    let mut site = Site::new().await;
    let (sha, path) = site.stored("c01-photo", "a.jpg").await;
    site.stored("c01-photo", "b.jpg").await;
    site.review().await;
    assert!(site.checker.state.snapshot().completed.is_some());
    assert!(site.kinds().await.is_empty());

    let saved = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    site.set(SUNDAY_0259);
    site.review().await;
    assert!(site.kinds().await.is_empty(), "予定の前に確かめた");
    site.set(SUNDAY_0300);
    site.review().await;
    assert_eq!(site.found(), vec![(sha, Problem::Missing)]);
    let first = site.alerts().await;
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].0, "originals_mismatch");
    assert_eq!(site.alerts().await, first, "同じ食い違いで別の異常になった");

    std::fs::write(&path, saved).unwrap();
    site.advance(TimeDelta::minutes(59));
    site.review().await;
    assert_eq!(site.alerts().await, first);
    site.advance(TimeDelta::minutes(2));
    site.review().await;
    assert!(site.alerts().await.is_empty());
}

// Scenario: 動画の原本と、中身の変わった原本も食い違いとして知らせる
#[tokio::test]
async fn originals_check_covers_videos_and_changed_content() {
    let mut site = Site::new().await;
    let (video, video_path) = site.stored("c01-video", "v.mp4").await;
    let (broken, broken_path) = site.stored("c01-screenshot", "s.png").await;
    std::fs::remove_file(video_path).unwrap();
    // 大きさは同じで、1 バイトだけ違う
    let mut bytes = std::fs::read(&broken_path).unwrap();
    bytes[0] ^= 1;
    std::fs::write(&broken_path, bytes).unwrap();
    site.review().await;
    let mut want = vec![(video, Problem::Missing), (broken, Problem::Changed)];
    want.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(site.found(), want);
}

// Scenario: まだ届いていない原本と、端末が報告した欠けと、消した記録の原本は食い違いに数えない
#[tokio::test]
async fn originals_check_does_not_count_waiting_reported_or_deleted() {
    let mut site = Site::new().await;
    let waiting = unique_bytes("waiting");
    photo(
        &site.app,
        site.user,
        &waiting,
        "w.jpg",
        "2026-12-01T03:04:05Z",
    )
    .await;
    let lost = photo(
        &site.app,
        site.user,
        &unique_bytes("lost"),
        "l.jpg",
        "2026-12-01T03:04:05Z",
    )
    .await;
    sqlx::query(
        "INSERT INTO core.media_missing (id, user_id, device_id, logical_source, sha256, reason, noticed_at)
         VALUES ($1, $2, 'phone-01', 'c01-photo', $3, 'vanished', now())",
    )
    .bind(uuid::Uuid::new_v4())
    .bind(site.user)
    .bind(&lost)
    .execute(&site.app.pool)
    .await
    .unwrap();
    let (sha, path) = site.stored("c01-photo", "erased.jpg").await;
    std::fs::remove_file(path).unwrap();
    sqlx::query("UPDATE core.event SET deleted_at = now() WHERE user_id = $1 AND external_id = $2")
        .bind(site.user)
        .bind(&sha)
        .execute(&site.app.pool)
        .await
        .unwrap();
    site.stored("c01-photo", "kept.jpg").await;
    site.review().await;
    assert!(site.checker.state.snapshot().completed.is_some());
    assert!(site.found().is_empty());
}

// Scenario: 同じ時刻と名前の別の写真があっても、残っている方を食い違いにしない
#[tokio::test]
async fn originals_check_tells_same_named_originals_apart() {
    let mut site = Site::new().await;
    site.stored("c01-photo", "same.jpg").await;
    let (second, path) = site.stored("c01-photo", "same.jpg").await;
    site.review().await;
    assert!(site.found().is_empty());
    // 後の方を消すと、先の方が同じ名前に居ても「無い」（中身が違う、ではない）
    std::fs::remove_file(path).unwrap();
    site.set(SUNDAY_0300);
    site.review().await;
    assert_eq!(site.found(), vec![(second, Problem::Missing)]);
}

// Scenario: 直らない食い違いが残っていても、新しく増えた食い違いは別の異常として知らせる
#[tokio::test]
async fn originals_check_opens_a_new_alert_when_another_original_is_lost() {
    let mut site = Site::new().await;
    let (_, old) = site.stored("c01-photo", "old.jpg").await;
    let (_, new) = site.stored("c01-photo", "new.jpg").await;
    site.stored("c01-photo", "kept.jpg").await;
    std::fs::remove_file(old).unwrap();
    site.review().await;
    let first = site.alerts().await;
    std::fs::remove_file(new).unwrap();
    site.set(SUNDAY_0300);
    site.review().await;
    let second = site.alerts().await;
    assert_eq!((first.len(), second.len()), (1, 1));
    assert_ne!(first[0].1, second[0].1);
    // 増えない週は同じ異常のまま
    site.advance(TimeDelta::days(7));
    site.review().await;
    assert_eq!(site.alerts().await, second);
}

// Scenario: 原本の置き場を読めない回は、全部消えたとは言わず、置き場を読めないと知らせる
#[tokio::test]
async fn originals_check_reports_an_unreadable_place_and_keeps_known_mismatches() {
    let mut site = Site::new().await;
    let (_, gone) = site.stored("c01-photo", "gone.jpg").await;
    site.stored("c01-photo", "kept.jpg").await;
    std::fs::remove_file(gone).unwrap();
    site.review().await;
    let known = site.found();
    let (root, away) = (site.tmp.root(), site.tmp.root().with_file_name("away"));
    std::fs::rename(&root, &away).unwrap();
    // 外したドライブの差し込み口は、空のフォルダとして見えることがある
    for empty in [false, true] {
        if empty {
            std::fs::create_dir_all(root.join(".incoming")).unwrap();
        }
        site.set(SUNDAY_0300);
        site.advance(TimeDelta::hours(i64::from(empty)));
        site.review().await;
        assert_eq!(
            site.kinds().await,
            ["originals_mismatch", "originals_unreadable"]
        );
        assert_eq!(site.found(), known);
    }
    std::fs::remove_dir_all(&root).unwrap();
    std::fs::rename(&away, &root).unwrap();
    site.advance(TimeDelta::hours(1));
    site.review().await;
    assert_eq!(site.kinds().await, ["originals_mismatch"]);
}

// Scenario: 確かめを 15 日を超えて終えられていないと知らせる
#[test]
fn originals_check_alerts_when_it_has_not_finished_for_two_weeks() {
    let user = uuid::Uuid::nil();
    let now = at(SUNDAY_0300);
    let mut state = CheckState {
        first_attempt: Some(now - TimeDelta::days(15)),
        ..CheckState::default()
    };
    assert_eq!(judge(&state, user, now)[1].1, None);
    let later = now + TimeDelta::seconds(1);
    let since = now - TimeDelta::days(15);
    assert_eq!(
        judge(&state, user, later)[1].1,
        Some(("originals_check_stale", since))
    );
    state.first_attempt = None;
    assert_eq!(judge(&state, user, later)[1].1, None, "まだ始めていない");
}

// Scenario: 起動し直しても、その週に終えた確かめはやり直さず、食い違いを覚えている
#[tokio::test]
async fn originals_check_state_survives_a_restart() {
    let mut site = Site::new().await;
    let (_, path) = site.stored("c01-photo", "a.jpg").await;
    site.stored("c01-photo", "kept.jpg").await;
    std::fs::remove_file(path).unwrap();
    site.review().await;
    let before = site.checker.state.snapshot();
    let file = site.checker.state_file.clone().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    site.checker.state = OriginalsCheck::load(Some(&file));
    site.tried = Tried::default();
    assert_eq!(site.checker.state.snapshot(), before);
    site.set(SUNDAY_0259);
    site.review().await;
    assert_eq!(site.checker.state.snapshot().completed, before.completed);
    // 壊れた状態は、確かめ直して作り直す
    std::fs::write(&file, b"{").unwrap();
    site.checker.state = OriginalsCheck::load(Some(&file));
    site.tried = Tried::default();
    site.review().await;
    assert_eq!(site.found().len(), 1);
}

// Scenario: バックアップが走っている間と起きてから 10 分の間は、確かめを始めない
#[tokio::test]
async fn originals_check_waits_for_the_backup_and_after_boot() {
    let mut site = Site::new().await;
    site.stored("c01-photo", "a.jpg").await;
    let lock = site.checker.maintenance.clone();
    let held = lock.lock().await;
    site.review().await;
    assert!(site.checker.state.snapshot().completed.is_none());
    drop(held);
    // 起きた直後（同じ秒の中の端数を含む）も待つ
    site.checker.booted_at = at("2026-12-11T03:00:00.900Z");
    site.review().await;
    assert!(site.checker.state.snapshot().completed.is_none());
    site.advance(TimeDelta::minutes(9));
    site.review().await;
    assert!(site.checker.state.snapshot().completed.is_none());
    site.advance(TimeDelta::minutes(1));
    site.review().await;
    assert!(site.checker.state.snapshot().completed.is_some());
}

// Scenario: 時計が進んでいた間に終えた確かめは、時計が戻った後にやり直す
#[tokio::test]
async fn originals_check_runs_again_after_the_clock_goes_back() {
    let mut site = Site::new().await;
    site.stored("c01-photo", "a.jpg").await;
    site.set("2028-01-01T00:00:00Z");
    site.review().await;
    site.set(FRIDAY);
    site.review().await;
    let done = site.checker.state.snapshot().completed.unwrap();
    assert_eq!(done.started_at, at(FRIDAY));
}

// Scenario: 食い違いの一覧は画面だけが読め、置き場からの相対の場所を返す
#[tokio::test]
async fn originals_check_list_is_for_the_screen_only() {
    let mut site = Site::new().await;
    let (_, path) = site.stored("c01-video", "旅行.mp4").await;
    site.stored("c01-photo", "kept.jpg").await;
    std::fs::remove_file(&path).unwrap();
    site.review().await;
    let uri = format!("/media/originals-check?user_id={}", site.user);
    assert_eq!(site.get(&uri, false).await.0, StatusCode::FORBIDDEN);
    let (status, body) = site.get(&uri, true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["mismatch_count"], 1);
    let item = &body["mismatches"][0];
    assert_eq!(item["problem"], "missing");
    assert_eq!(item["logical_source"], "c01-video");
    assert_eq!(item["path"], "2026/12/20261201-120405_旅行.mp4");
    let root = site.tmp.root().to_string_lossy().into_owned();
    assert!(!body.to_string().contains(&root));
}
