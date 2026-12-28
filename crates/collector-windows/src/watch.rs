// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! PC の見張り（引数 `watch`。CH35 / design D8（仮）・D13・D18）。
//!
//! 1 時間ごとにタスクが起こす。収集アプリが動いていれば何もせず、止まっていれば途切れを 1 回問い合わせて
//! 知らせる（常駐しない）。収集アプリが落ちていても動くよう、収集の部品（送り手・未送信の置き場）は使わない。
//!
//! - 動いているか: 印のファイル（`marker.rs`。収集アプリが約 1 分ごとに書き直す）の最後の時刻が
//!   [`WATCH_ALIVE_WITHIN`] 以内
//! - 設定が無い・送り先の確認待ちなら何もしない（収集アプリと同じ門 `runtime::destination_open`）
//! - 途切れの決め方と覚えは収集アプリと同じ `outage_notice::decide`・`outage-notice.json`。見張りは何も除かない
//! - サーバに [`WATCH_UNREACHABLE_AFTER`] を超えて届かなければ札 `watch-unreachable` を 1 回出す。
//!   届いたら黙って消す。収集アプリが動いているのを見たときも数えを消す（動いている間は収集アプリ自身の
//!   「送れていません」が知らせ、止まった後の 1 回目で古い時刻から 24 時間と数えないため。review/spec.md R12）
//! - **記録・生存信号・破棄の報告を送らない**（問い合わせは `GET /outages` だけ）
//!
//! **失敗は種別だけをログに残して続ける**。記録の中身は載せない。
use std::path::PathBuf;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::destination_gate;
use crate::fsutil;
use crate::marker::Marker;
use crate::outage_notice::{
    apply_decision, decide_for_watch, NoticeStore, OutageQuery, OutageResult, Toaster,
};
use crate::runtime::destination_open;
use crate::telemetry;

/// 印のファイルの最後の時刻がこれ以内なら、収集アプリは動いている（本人の決定の値。試験が名指しで固定する）。
pub const WATCH_ALIVE_WITHIN: Duration = Duration::minutes(10);
/// サーバにこれを超えて届かなければ知らせる（本人の決定の値）。
pub const WATCH_UNREACHABLE_AFTER: Duration = Duration::hours(24);

/// 題と本文は spec の SHALL と design D11（仮）の表のとおり（review/code.md R17）。
const UNREACHABLE_TITLE: &str = "サーバに届きません";

/// 見張りの通知の口。途切れの通知（札 `outage`）に加えて、札 `watch-unreachable` を出し・消す。
pub trait WatchToaster: Toaster + crate::server_alert_notice::ServerAlertToaster {
    fn show_unreachable(&self, xml: &str) -> anyhow::Result<()>;
    fn dismiss_unreachable(&self) -> anyhow::Result<()>;
}

/// 札 `watch-unreachable` の本文。`since` は最初に届かなかった時刻で、端末の時刻帯の `MM/DD HH:mm` で書く
/// （`unsent_notice::message` と同じ書き方）。
pub fn unreachable_body(since: DateTime<Utc>, offset_min: i32) -> String {
    let local = since + Duration::minutes(i64::from(offset_min));
    format!(
        "{} から届いていません。記録が止まっていないか確かめてください",
        local.format("%m/%d %H:%M")
    )
}

/// 札 `watch-unreachable` のトーストの XML。**押しても画面を開かない**。
pub fn unreachable_xml(since: DateTime<Utc>, offset_min: i32) -> String {
    let body = unreachable_body(since, offset_min);
    format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{UNREACHABLE_TITLE}</text><text>{body}</text></binding></visual></toast>"#
    )
}

/// 見張りの覚え（`watch-state.json`）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchState {
    /// 最初に届かなかった時刻（届いた・収集アプリが動いているのを見たら消える）
    pub unreachable_since: Option<DateTime<Utc>>,
    /// 札 `watch-unreachable` を出したか
    #[serde(default)]
    pub notified: bool,
}

#[derive(Debug, Clone)]
struct WatchStore {
    path: PathBuf,
}

impl WatchStore {
    fn new(state_dir: &std::path::Path) -> Self {
        Self {
            path: state_dir.join("watch-state.json"),
        }
    }

    /// 無い・読めないときは空（数え始めからやり直す）。
    fn load(&self) -> WatchState {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save(&self, state: &WatchState) -> anyhow::Result<()> {
        if *state == WatchState::default() {
            return match std::fs::remove_file(&self.path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
                _ => Ok(()),
            };
        }
        fsutil::atomic_write(&self.path, &serde_json::to_vec(state)?)
    }
}

/// 1 回の見張りで何が起きたか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// 設定が無い・送り先の確認待ち。要求も通知も出さない
    Idle,
    /// 収集アプリが動いている。要求も通知も出さない
    CollectorAlive,
    /// 途切れを 1 回問い合わせた
    Queried,
}

fn collector_alive(state_dir: &std::path::Path, now: DateTime<Utc>) -> bool {
    match Marker::new(state_dir).read() {
        Ok(Some(last)) => {
            let age = now - last;
            // 未来を指す印（時計が戻った）は動いているとは見ない（収集アプリの二重起動の見方と同じ）
            age >= Duration::zero() && age <= WATCH_ALIVE_WITHIN
        }
        _ => false,
    }
}

/// 出していた札 `watch-unreachable` を黙って消す。出していなければ何もしない。消せた（か出していなかった）ら true。
/// 消せなければ、消す口の本当の失敗の種別をログに残す（届かないことと取り違えない。review/code.md R15）。
fn dismiss_unreachable(
    state: &WatchState,
    toaster: &dyn WatchToaster,
    log: &mut dyn FnMut(String),
) -> bool {
    if !state.notified {
        return true;
    }
    match toaster.dismiss_unreachable() {
        Ok(()) => true,
        Err(_) => {
            log(telemetry::line(
                "watch_unreachable_dismiss_failed",
                None,
                None,
                // `telemetry::error_kind` は時間切れ以外を全部 `unreachable` と呼ぶので使わない（通知の口の失敗）
                Some("toast"),
            ));
            false
        }
    }
}

/// 1 回の見張り。問い合わせ・通知・時刻を差し替えられる（試験は Linux で走る）。
/// `offset_min` は端末の時刻帯の UTC との差（分）。届かない通知の日時に使う。
///
/// `autostart_present` は自動起動のスクリプトがいまあるか。**無ければ何もしない** —— 本人がスクリプトを消して
/// 自動起動を止めた後も、残ったタスクが毎時途切れを鳴らし続けないため（review/code.md R8。design D8（仮））。
#[allow(clippy::too_many_arguments)]
pub fn run_once(
    cfg: &Config,
    autostart_present: bool,
    query: &dyn OutageQuery,
    server_alert_query: &dyn crate::server_alert_notice::ServerAlertQuery,
    toaster: &dyn WatchToaster,
    now: DateTime<Utc>,
    offset_min: i32,
    log: &mut dyn FnMut(String),
) -> Outcome {
    if !autostart_present {
        return Outcome::Idle;
    }
    let dest_store = destination_gate::Store::new(&cfg.state_dir);
    let dest_state = dest_store.load().unwrap_or_default();
    let pending = destination_gate::pending_in(&cfg.state_dir);
    if !destination_open(cfg, &dest_store, &dest_state, pending) {
        return Outcome::Idle;
    }
    let watch_store = WatchStore::new(&cfg.state_dir);
    if collector_alive(&cfg.state_dir, now) {
        // 数えはやめる。出していた札も黙って消す（覚えを消すと、後で誰も消さなくなる。review/code.md R7）。
        // 消せなければ出した覚えだけを残し、次の回に消し直す
        let state = WatchState {
            unreachable_since: None,
            notified: !dismiss_unreachable(&watch_store.load(), toaster, log),
        };
        if let Err(e) = watch_store.save(&state) {
            log(telemetry::line(
                "watch_state_unwritable",
                None,
                None,
                Some(telemetry::error_kind(&e)),
            ));
        }
        return Outcome::CollectorAlive;
    }

    let result = query.fetch(&cfg.device_id);
    let mut state = watch_store.load();
    let before = state.clone();
    if result == OutageResult::Unreachable {
        if state.unreachable_since.is_none() && state.notified {
            // 前の期間の札を消せないまま残った覚え（review/code.md R21）。新しい期間を始める前に消し直しを
            // 1 回試し、成否に依らず覚えを下ろす —— 残すと、この期間が 24 時間を超えても知らせない。
            // 消せずに残った札は、知らせるときに同じ札 `watch-unreachable` を出し直して置き換わる
            dismiss_unreachable(&state, toaster, log);
            state.notified = false;
        }
        let since = *state.unreachable_since.get_or_insert(now);
        if !state.notified && now - since > WATCH_UNREACHABLE_AFTER {
            match toaster.show_unreachable(&unreachable_xml(since, offset_min)) {
                Ok(()) => {
                    state.notified = true;
                    log(telemetry::line(
                        "watch_unreachable_notified",
                        None,
                        None,
                        None,
                    ));
                }
                Err(e) => log(telemetry::line(
                    "watch_unreachable_notice_skipped",
                    None,
                    None,
                    Some(telemetry::error_kind(&e)),
                )),
            }
        }
    } else {
        // 届いた。出していた札は黙って消す（消せなければ出した覚えを残して次に消し直す）
        state = WatchState {
            unreachable_since: None,
            notified: !dismiss_unreachable(&state, toaster, log),
        };
        let decision = decide_for_watch(&NoticeStore::new(&cfg.state_dir).load(), &result);
        apply_decision(&decision, toaster, &NoticeStore::new(&cfg.state_dir), log);
    }
    let alert_result = server_alert_query.fetch(&cfg.device_id);
    let alert_store = crate::server_alert_notice::NoticeStore::new(&cfg.state_dir);
    let alert_decision = crate::server_alert_notice::decide(&alert_store.load(), &alert_result);
    crate::server_alert_notice::apply_decision(&alert_decision, toaster, &alert_store, log);
    if state != before {
        if let Err(e) = watch_store.save(&state) {
            log(telemetry::line(
                "watch_state_unwritable",
                None,
                None,
                Some(telemetry::error_kind(&e)),
            ));
        }
    }
    Outcome::Queried
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::outage_notice::{
        decide_for_collector, NoticeAction, NoticeState, Outage, OutageResult, Reason,
    };
    use std::sync::Mutex;

    #[derive(Debug, Default)]
    struct FakeQuery {
        replies: Mutex<Vec<OutageResult>>,
        asked: Mutex<Vec<String>>,
    }

    impl FakeQuery {
        fn replying(replies: Vec<OutageResult>) -> Self {
            Self {
                replies: Mutex::new(replies),
                asked: Mutex::default(),
            }
        }
        fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }
    }

    impl OutageQuery for FakeQuery {
        fn fetch(&self, device_id: &str) -> OutageResult {
            self.asked.lock().unwrap().push(device_id.to_string());
            let mut r = self.replies.lock().unwrap();
            if r.len() > 1 {
                r.remove(0)
            } else {
                r.first().cloned().unwrap_or(OutageResult::Unreachable)
            }
        }
    }

    #[derive(Debug, Default)]
    struct FakeToaster {
        events: Mutex<Vec<String>>,
        /// 札 `watch-unreachable` を消す口を失敗させる（通知を切った Windows の代わり）
        fail_dismiss: std::sync::atomic::AtomicBool,
        /// 札 `watch-unreachable` に渡された XML
        unreachable_xml: Mutex<Vec<String>>,
    }

    impl FakeToaster {
        fn events(&self) -> Vec<String> {
            self.events.lock().unwrap().clone()
        }
        fn unreachable_xml(&self) -> Vec<String> {
            self.unreachable_xml.lock().unwrap().clone()
        }
    }

    impl Toaster for FakeToaster {
        fn show(&self, xml: &str, sound: bool) -> anyhow::Result<()> {
            let kind = if sound { "sound" } else { "silent" };
            self.events
                .lock()
                .unwrap()
                .push(format!("show:{kind}:{xml}"));
            Ok(())
        }
        fn dismiss(&self) -> anyhow::Result<()> {
            self.events.lock().unwrap().push("dismiss".into());
            Ok(())
        }
    }

    impl WatchToaster for FakeToaster {
        fn show_unreachable(&self, xml: &str) -> anyhow::Result<()> {
            self.events.lock().unwrap().push("show_unreachable".into());
            self.unreachable_xml.lock().unwrap().push(xml.to_string());
            Ok(())
        }
        fn dismiss_unreachable(&self) -> anyhow::Result<()> {
            if self.fail_dismiss.load(std::sync::atomic::Ordering::Relaxed) {
                anyhow::bail!("toast remove failed");
            }
            self.events
                .lock()
                .unwrap()
                .push("dismiss_unreachable".into());
            Ok(())
        }
    }

    impl crate::server_alert_notice::ServerAlertToaster for FakeToaster {
        fn show_backup(&self, xml: &str, sound: bool) -> anyhow::Result<()> {
            <Self as Toaster>::show(self, xml, sound)
        }
        fn update_backup(&self, xml: &str) -> anyhow::Result<()> {
            <Self as Toaster>::show(self, xml, false)
        }
        fn dismiss_backup(&self) -> anyhow::Result<()> {
            <Self as Toaster>::dismiss(self)
        }
    }

    #[derive(Debug, Default)]
    struct FakeAlertQuery {
        replies: Mutex<Vec<crate::server_alert_notice::ServerAlertResult>>,
        asked: Mutex<Vec<String>>,
    }

    impl FakeAlertQuery {
        fn replying(replies: Vec<crate::server_alert_notice::ServerAlertResult>) -> Self {
            Self {
                replies: Mutex::new(replies),
                asked: Mutex::default(),
            }
        }
        fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }
    }

    impl crate::server_alert_notice::ServerAlertQuery for FakeAlertQuery {
        fn fetch(&self, device_id: &str) -> crate::server_alert_notice::ServerAlertResult {
            self.asked.lock().unwrap().push(device_id.to_owned());
            let mut replies = self.replies.lock().unwrap();
            if replies.len() > 1 {
                replies.remove(0)
            } else {
                replies.first().cloned().unwrap_or(
                    crate::server_alert_notice::ServerAlertResult::Ready(Vec::new()),
                )
            }
        }
    }

    fn at(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    fn now() -> DateTime<Utc> {
        at("2026-12-10T12:00:00Z")
    }

    fn config(dir: &std::path::Path) -> Config {
        Config {
            base_url: "http://127.0.0.1:1".into(),
            api_token: "token-for-test-0123456789".into(),
            user_id: uuid::Uuid::nil(),
            device_id: "pc-watch-01".into(),
            state_dir: dir.to_path_buf(),
            settings_mtime: None,
            credential_mtime: None,
            config_from_env: true,
            exclusions_path: dir.join("exclusions.json"),
            launch_state_dir: dir.to_path_buf(),
            launch_device_id: "pc-watch-01".into(),
        }
    }

    fn touched(dir: &std::path::Path, ago: Duration) {
        Marker::new(dir).touch(now() - ago).unwrap();
    }

    fn outage(id: i64, source: &str, name: &str, reason: Reason) -> Outage {
        Outage {
            episode_id: id,
            logical_source: source.into(),
            display_name: name.into(),
            last_alive_at: at("2026-12-10T08:00:00Z"),
            reason,
        }
    }

    fn location() -> Outage {
        outage(1, "c01-location", "位置", Reason::Stopped)
    }

    fn window(reason: Reason) -> Outage {
        outage(7, crate::LOGICAL_SOURCE, "ウィンドウ", reason)
    }

    fn ready(o: Vec<Outage>) -> OutageResult {
        OutageResult::Ready(o)
    }

    fn server_alert() -> crate::server_alert_notice::ServerAlert {
        crate::server_alert_notice::ServerAlert {
            alert_id: 39,
            domain: "backup".into(),
            kind: "backup_stale".into(),
            since: at("2026-12-10T08:00:00Z"),
            last_success_at: None,
            trial_standing: None,
        }
    }

    #[test]
    fn ch39_watch_run_reads_server_alerts_when_collector_is_stopped() {
        // Scenario: PC の収集アプリが止まっていれば見張りがサーバの異常を知らせる
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::hours(3));
        let outage = FakeQuery::replying(vec![ready(vec![])]);
        let alerts =
            FakeAlertQuery::replying(vec![crate::server_alert_notice::ServerAlertResult::Ready(
                vec![server_alert()],
            )]);
        let toaster = FakeToaster::default();
        assert_eq!(
            run_once(
                &cfg,
                true,
                &outage,
                &alerts,
                &toaster,
                now(),
                540,
                &mut |_| {}
            ),
            Outcome::Queried
        );
        assert_eq!(alerts.asked(), vec!["pc-watch-01"]);
        assert!(toaster
            .events()
            .iter()
            .any(|e| e.contains("バックアップが取れていません")));
    }

    #[test]
    fn ch39_watch_run_uses_the_same_server_alert_notice_state_as_collector() {
        // Scenario: 見張りが鳴らしたサーバの異常で PC の収集アプリは鳴り直さない
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::hours(3));
        let outage = FakeQuery::replying(vec![ready(vec![])]);
        let alerts: std::sync::Arc<dyn crate::server_alert_notice::ServerAlertQuery> =
            std::sync::Arc::new(FakeAlertQuery::replying(vec![
                crate::server_alert_notice::ServerAlertResult::Ready(vec![server_alert()]),
            ]));
        let toaster_impl = std::sync::Arc::new(FakeToaster::default());
        let toaster: std::sync::Arc<dyn WatchToaster> = toaster_impl.clone();
        let poller_toaster: std::sync::Arc<dyn crate::server_alert_notice::ServerAlertToaster> =
            toaster_impl.clone();
        run_once(
            &cfg,
            true,
            &outage,
            &*alerts,
            &*toaster,
            now(),
            540,
            &mut |_| {},
        );
        let mut poller = crate::server_alert_notice::ServerAlertPoller::new(
            std::sync::Arc::clone(&alerts),
            poller_toaster,
            crate::server_alert_notice::NoticeStore::new(dir.path()),
            |_| {},
        );
        poller.poll("pc-watch-01");
        poller.wait();
        let events = toaster_impl.events();
        assert_eq!(
            events.len(),
            2,
            "見張りと収集アプリの入口を通った通知: {events:?}"
        );
        assert!(
            events[0].starts_with("show:sound:"),
            "見張りは音つき: {events:?}"
        );
        assert!(
            events[1].starts_with("show:silent:"),
            "収集アプリは音なし: {events:?}"
        );
        assert!(
            events[1]
                .trim_start_matches("show:silent:")
                .replace(r#"<audio silent="true"/>"#, "")
                == events[0].trim_start_matches("show:sound:"),
            "同じ内容を音なしで差し替える: {events:?}"
        );
    }

    #[test]
    fn ch39_watch_run_reads_server_alerts_even_when_outage_query_is_unreachable() {
        // 途切れの問い合わせが届かなくても、サーバの異常の一覧は読む。
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::hours(3));
        let outage = FakeQuery::replying(vec![OutageResult::Unreachable]);
        let alerts =
            FakeAlertQuery::replying(vec![crate::server_alert_notice::ServerAlertResult::Ready(
                vec![],
            )]);
        let toaster = FakeToaster::default();
        run_once(
            &cfg,
            true,
            &outage,
            &alerts,
            &toaster,
            now(),
            540,
            &mut |_| {},
        );
        assert_eq!(alerts.asked().len(), 1);
    }

    fn watch(
        cfg: &Config,
        query: &FakeQuery,
        toaster: &FakeToaster,
        at_time: DateTime<Utc>,
    ) -> Outcome {
        let alerts =
            FakeAlertQuery::replying(vec![crate::server_alert_notice::ServerAlertResult::Ready(
                Vec::new(),
            )]);
        run_once(
            cfg,
            true,
            query,
            &alerts,
            toaster,
            at_time,
            540,
            &mut |_| {},
        )
    }

    fn watch_with_alert_observation(
        cfg: &Config,
        query: &FakeQuery,
        toaster: &FakeToaster,
        at_time: DateTime<Utc>,
    ) -> (Outcome, Vec<String>) {
        let alerts = FakeAlertQuery::replying(vec![]);
        let outcome = run_once(
            cfg,
            true,
            query,
            &alerts,
            toaster,
            at_time,
            540,
            &mut |_| {},
        );
        (outcome, alerts.asked())
    }

    #[test]
    fn ch35_watch_run_constants_are_pinned() {
        assert_eq!(WATCH_ALIVE_WITHIN, Duration::minutes(10));
        assert_eq!(WATCH_UNREACHABLE_AFTER, Duration::hours(24));
    }

    #[test]
    fn ch35_watch_run_alive_collector_is_not_queried() {
        // Scenario: 収集アプリが動いていれば見張りは問い合わせない
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::minutes(2));
        let query = FakeQuery::replying(vec![ready(vec![location()])]);
        let toaster = FakeToaster::default();
        let (outcome, alert_asked) = watch_with_alert_observation(&cfg, &query, &toaster, now());
        assert_eq!(outcome, Outcome::CollectorAlive);
        assert!(query.asked().is_empty());
        assert!(alert_asked.is_empty());
        assert!(toaster.events().is_empty());
    }

    #[test]
    fn ch35_watch_run_stopped_collector_is_announced_with_sound() {
        // Scenario: 収集アプリが止まっていれば見張りが途切れを知らせる
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::hours(3));
        let query = FakeQuery::replying(vec![ready(vec![location()])]);
        let alerts =
            FakeAlertQuery::replying(vec![crate::server_alert_notice::ServerAlertResult::Ready(
                vec![],
            )]);
        let toaster = FakeToaster::default();
        assert_eq!(
            run_once(
                &cfg,
                true,
                &query,
                &alerts,
                &toaster,
                now(),
                540,
                &mut |_| {},
            ),
            Outcome::Queried
        );
        assert_eq!(query.asked(), vec!["pc-watch-01".to_string()]);
        assert_eq!(alerts.asked(), vec!["pc-watch-01".to_string()]);
        let events = toaster.events();
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(events[0].starts_with("show:sound:"), "{events:?}");
        assert!(events[0].contains("位置"), "{events:?}");
    }

    #[test]
    fn ch35_watch_run_announces_own_source_not_sending() {
        // Scenario: 見張りは自分のソースの送れていない途切れも知らせる
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::hours(3));
        let query = FakeQuery::replying(vec![ready(vec![window(Reason::NotSending)])]);
        let toaster = FakeToaster::default();
        watch(&cfg, &query, &toaster, now());
        let events = toaster.events();
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(events[0].contains("ウィンドウ"), "{events:?}");
        assert!(events[0].contains("送れていません"), "{events:?}");
    }

    #[test]
    fn ch35_watch_run_collector_does_not_ring_again_for_a_watch_outage() {
        // Scenario: 見張りが鳴らした途切れで収集アプリは鳴り直さない
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::hours(3));
        let query = FakeQuery::replying(vec![ready(vec![location()])]);
        let toaster = FakeToaster::default();
        watch(&cfg, &query, &toaster, now());
        let state = NoticeStore::new(dir.path()).load();
        let decision = decide_for_collector(&state, &ready(vec![location()]));
        match decision.action {
            NoticeAction::Show { sound, outages } => {
                assert!(!sound, "音は鳴らない");
                assert_eq!(outages.len(), 1);
            }
            other => panic!("通知は出たまま: {other:?}"),
        }
    }

    #[test]
    fn ch35_watch_run_unreachable_for_24_hours_notifies_once() {
        // Scenario: 見張りはサーバに 24 時間届かないと 1 回知らせる
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        let query = FakeQuery::replying(vec![OutageResult::Unreachable]);
        let toaster = FakeToaster::default();
        let first = now();
        watch(&cfg, &query, &toaster, first);
        assert!(toaster.events().is_empty());
        watch(&cfg, &query, &toaster, first + Duration::hours(23));
        assert!(toaster.events().is_empty(), "23 時間後は出ない");
        watch(
            &cfg,
            &query,
            &toaster,
            first + Duration::hours(24) + Duration::minutes(1),
        );
        assert_eq!(toaster.events(), vec!["show_unreachable".to_string()]);
        // 題と本文の字面（spec の SHALL）。日時は最初に届かなかった時刻（2026-12-10T12:00Z）を端末の時刻帯（+9 時間）で
        assert_eq!(
            toaster.unreachable_xml(),
            vec![concat!(
                r#"<toast><visual><binding template="ToastGeneric">"#,
                "<text>サーバに届きません</text>",
                "<text>12/10 21:00 から届いていません。記録が止まっていないか確かめてください</text>",
                "</binding></visual></toast>"
            )
            .to_string()]
        );
        watch(&cfg, &query, &toaster, first + Duration::hours(25));
        assert_eq!(toaster.events().len(), 1, "出し直さない");
    }

    #[test]
    fn ch35_watch_run_never_sends_records() {
        // Scenario: 見張りは記録を送らない
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::hours(3));
        let outbox = dir.path().join("outbox.jsonl");
        std::fs::write(&outbox, "{\"a\":1}\n".repeat(5)).unwrap();
        let query = FakeQuery::replying(vec![ready(vec![])]);
        let toaster = FakeToaster::default();
        let (outcome, alert_asked) = watch_with_alert_observation(&cfg, &query, &toaster, now());
        assert_eq!(outcome, Outcome::Queried);
        // 見張りの口は問い合わせだけ。未送信は 5 件のまま
        assert_eq!(query.asked().len(), 1);
        assert_eq!(
            alert_asked,
            vec!["pc-watch-01".to_string()],
            "一覧は停止時に問い合わせる"
        );
        assert_eq!(std::fs::read_to_string(&outbox).unwrap().lines().count(), 5);
    }

    #[test]
    fn ch35_watch_run_without_settings_does_nothing() {
        // Scenario: 設定の無い PC では見張りは何もしない
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(dir.path());
        cfg.base_url = String::new();
        cfg.api_token = String::new();
        touched(dir.path(), Duration::hours(3));
        let query = FakeQuery::replying(vec![ready(vec![location()])]);
        let toaster = FakeToaster::default();
        let (outcome, alert_asked) = watch_with_alert_observation(&cfg, &query, &toaster, now());
        assert_eq!(outcome, Outcome::Idle);
        assert!(query.asked().is_empty());
        assert!(alert_asked.is_empty());
        assert!(toaster.events().is_empty());
    }

    #[test]
    fn ch35_watch_run_alive_window_is_ten_minutes() {
        // Scenario: 印のファイルが 10 分以内なら動いているとする
        let nine = tempfile::tempdir().unwrap();
        let eleven = tempfile::tempdir().unwrap();
        touched(nine.path(), Duration::minutes(9));
        touched(eleven.path(), Duration::minutes(11));
        let query = FakeQuery::replying(vec![ready(vec![])]);
        let toaster = FakeToaster::default();
        watch(&config(nine.path()), &query, &toaster, now());
        assert!(query.asked().is_empty());
        watch(&config(eleven.path()), &query, &toaster, now());
        assert_eq!(query.asked().len(), 1);
    }

    #[test]
    fn ch35_watch_run_reachable_again_dismisses_unreachable_notice() {
        // Scenario: 届くようになると見張りの届かない通知は消える
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        let toaster = FakeToaster::default();
        let down = FakeQuery::replying(vec![OutageResult::Unreachable]);
        let first = now();
        watch(&cfg, &down, &toaster, first);
        watch(&cfg, &down, &toaster, first + Duration::hours(25));
        assert_eq!(toaster.events(), vec!["show_unreachable".to_string()]);
        let up = FakeQuery::replying(vec![ready(vec![])]);
        watch(&cfg, &up, &toaster, first + Duration::hours(26));
        let events = toaster.events();
        assert_eq!(events.len(), 2, "{events:?}");
        assert_eq!(events[1], "dismiss_unreachable");
        assert!(
            !events.iter().any(|e| e.starts_with("show:sound")),
            "音は鳴らない"
        );
        assert!(!dir.path().join("watch-state.json").exists());
    }

    #[test]
    fn ch35_watch_run_without_autostart_script_does_nothing() {
        // Scenario: 自動起動を外した PC では見張りは何もしない
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::hours(3));
        let query = FakeQuery::replying(vec![ready(vec![location()])]);
        let toaster = FakeToaster::default();
        let alerts = FakeAlertQuery::replying(vec![]);
        let outcome = run_once(
            &cfg,
            false,
            &query,
            &alerts,
            &toaster,
            now(),
            540,
            &mut |_| {},
        );
        assert_eq!(outcome, Outcome::Idle);
        assert!(query.asked().is_empty(), "問い合わせない");
        assert!(alerts.asked().is_empty(), "サーバの異常も問い合わせない");
        assert!(toaster.events().is_empty(), "通知を出さない");
        // 同じ PC でスクリプトがあれば問い合わせて鳴らす（試験の材料が効いていることの対照）
        assert_eq!(watch(&cfg, &query, &toaster, now()), Outcome::Queried);
        assert!(!toaster.events().is_empty());
    }

    #[test]
    fn ch35_watch_run_waiting_for_destination_answer_does_nothing() {
        // Scenario: 送り先の確認待ちの PC では見張りは何もしない
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = config(dir.path());
        cfg.config_from_env = false;
        destination_gate::Store::new(dir.path())
            .save(&destination_gate::State {
                destination_notified_at: Some(now()),
                ..Default::default()
            })
            .unwrap();
        std::fs::write(dir.path().join("outbox.jsonl"), "{\"a\":1}\n").unwrap();
        touched(dir.path(), Duration::hours(3));
        let query = FakeQuery::replying(vec![ready(vec![location()])]);
        let toaster = FakeToaster::default();
        let (outcome, alert_asked) = watch_with_alert_observation(&cfg, &query, &toaster, now());
        assert_eq!(outcome, Outcome::Idle);
        assert!(query.asked().is_empty());
        assert!(alert_asked.is_empty());
        assert!(toaster.events().is_empty());
    }

    #[test]
    fn ch35_watch_run_collector_alive_in_between_resets_the_count() {
        // Scenario: 収集アプリが動いていた間を挟むと届かない数えは数え直す
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        let query = FakeQuery::replying(vec![OutageResult::Unreachable]);
        let toaster = FakeToaster::default();
        let first = now();
        watch(&cfg, &query, &toaster, first);
        // 20 時間後、印のファイルは 2 分前
        let later = first + Duration::hours(20);
        Marker::new(dir.path())
            .touch(later - Duration::minutes(2))
            .unwrap();
        watch(&cfg, &query, &toaster, later);
        // 印が古くなり、25 時間後（数え直しの最初の失敗）
        let restart = first + Duration::hours(25);
        watch(&cfg, &query, &toaster, restart);
        assert!(toaster.events().is_empty(), "25 時間後には出ない");
        watch(
            &cfg,
            &query,
            &toaster,
            restart + Duration::hours(24) + Duration::minutes(1),
        );
        assert_eq!(toaster.events(), vec!["show_unreachable".to_string()]);
    }

    /// 出していた届かない通知は、収集アプリが動いているのを見たときも黙って消す（review/code.md R7。
    /// 覚えだけ消すと、後で誰も消さず通知の一覧に残り続ける）。
    #[test]
    fn ch35_watch_run_collector_alive_dismisses_unreachable_notice() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        let query = FakeQuery::replying(vec![OutageResult::Unreachable]);
        let toaster = FakeToaster::default();
        let first = now();
        watch(&cfg, &query, &toaster, first);
        watch(&cfg, &query, &toaster, first + Duration::hours(25));
        assert_eq!(toaster.events(), vec!["show_unreachable".to_string()]);
        let alive = first + Duration::hours(26);
        Marker::new(dir.path())
            .touch(alive - Duration::minutes(2))
            .unwrap();
        assert_eq!(
            watch(&cfg, &query, &toaster, alive),
            Outcome::CollectorAlive
        );
        assert_eq!(
            toaster.events(),
            vec![
                "show_unreachable".to_string(),
                "dismiss_unreachable".to_string()
            ]
        );
        assert_eq!(WatchStore::new(dir.path()).load(), WatchState::default());
    }

    /// 消せなかったら出した覚えを残して次に消し直し、ログには消す口の失敗として残す（届かないことと取り違えない。
    /// review/code.md R7・R15）。
    #[test]
    fn ch35_watch_run_failed_dismiss_keeps_notified_and_logs_dismiss_failure() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        let toaster = FakeToaster::default();
        let down = FakeQuery::replying(vec![OutageResult::Unreachable]);
        let first = now();
        watch(&cfg, &down, &toaster, first);
        watch(&cfg, &down, &toaster, first + Duration::hours(25));
        toaster
            .fail_dismiss
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let up = FakeQuery::replying(vec![ready(vec![])]);
        let alerts = FakeAlertQuery::replying(vec![]);
        let mut logs = Vec::new();
        run_once(
            &cfg,
            true,
            &up,
            &alerts,
            &toaster,
            first + Duration::hours(26),
            540,
            &mut |l| logs.push(l),
        );
        assert!(WatchStore::new(dir.path()).load().notified, "覚えを残す");
        let line = logs
            .iter()
            .find(|l| l.starts_with("kind=watch_unreachable_dismiss_failed "))
            .unwrap_or_else(|| panic!("{logs:?}"));
        assert!(line.contains("error=toast"), "{line}");
        assert!(
            !logs.iter().any(|l| l.contains("error=unreachable")),
            "{logs:?}"
        );
        // 収集アプリが動いているのを見た回でも、消せなければ覚えを残す
        let alive = first + Duration::hours(27);
        Marker::new(dir.path())
            .touch(alive - Duration::minutes(2))
            .unwrap();
        watch(&cfg, &up, &toaster, alive);
        assert!(WatchStore::new(dir.path()).load().notified);
        toaster
            .fail_dismiss
            .store(false, std::sync::atomic::Ordering::Relaxed);
        watch(&cfg, &up, &toaster, alive + Duration::minutes(1));
        assert!(!WatchStore::new(dir.path()).load().notified, "次に消し直す");
        assert_eq!(toaster.events().last().unwrap(), "dismiss_unreachable");
    }

    /// 届いた回に札を消せず覚えが残っても、次の不達の期間が 24 時間を超えたら新しい日時で知らせ直す
    /// （review/code.md R21）。期間を始めるときに消し直しを 1 回試し、覚えを下ろす。
    #[test]
    fn ch35_watch_run_failed_dismiss_does_not_silence_next_unreachable_period() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        let toaster = FakeToaster::default();
        let down = FakeQuery::replying(vec![OutageResult::Unreachable]);
        let up = FakeQuery::replying(vec![ready(vec![])]);
        let first = now();
        watch(&cfg, &down, &toaster, first);
        watch(&cfg, &down, &toaster, first + Duration::hours(25));
        toaster
            .fail_dismiss
            .store(true, std::sync::atomic::Ordering::Relaxed);
        watch(&cfg, &up, &toaster, first + Duration::hours(26));
        assert!(
            WatchStore::new(dir.path()).load().notified,
            "前提: 覚えが残る"
        );

        // 2 回目の不達の期間（2026-12-11T15:00Z = 端末の 12/12 00:00）
        let second = first + Duration::hours(27);
        let mut logs = Vec::new();
        let alerts = FakeAlertQuery::replying(vec![]);
        run_once(
            &cfg,
            true,
            &down,
            &alerts,
            &toaster,
            second,
            540,
            &mut |l| logs.push(l),
        );
        let state = WatchStore::new(dir.path()).load();
        assert_eq!(state.unreachable_since, Some(second));
        assert!(!state.notified, "新しい期間を始めたら覚えを下ろす");
        assert!(
            logs.iter()
                .any(|l| l.starts_with("kind=watch_unreachable_dismiss_failed ")),
            "期間を始めるときに消し直しを 1 回試す: {logs:?}"
        );
        watch(&cfg, &down, &toaster, second + Duration::hours(23));
        assert_eq!(toaster.unreachable_xml().len(), 1, "23 時間後は出ない");
        watch(
            &cfg,
            &down,
            &toaster,
            second + Duration::hours(24) + Duration::minutes(1),
        );
        let xml = toaster.unreachable_xml();
        assert_eq!(xml.len(), 2, "24 時間を超えたら知らせ直す: {xml:?}");
        assert!(
            xml[1].contains("12/12 00:00 から届いていません"),
            "{}",
            xml[1]
        );
    }

    #[test]
    fn ch35_watch_run_rings_again_when_not_sending_turns_into_stopped() {
        // Scenario: 見張りは送れていないから止まっているに変わった途切れでもう 1 回鳴らす
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::hours(3));
        let query = FakeQuery::replying(vec![
            ready(vec![window(Reason::NotSending)]),
            ready(vec![window(Reason::Stopped)]),
        ]);
        let toaster = FakeToaster::default();
        watch(&cfg, &query, &toaster, now());
        watch(&cfg, &query, &toaster, now() + Duration::hours(1));
        let events = toaster.events();
        assert_eq!(events.len(), 2, "{events:?}");
        assert!(events[1].starts_with("show:sound:"), "{events:?}");
        assert!(events[1].contains("ウィンドウ"), "{events:?}");
        assert!(events[1].contains("途切れています"), "{events:?}");
    }

    #[test]
    fn ch35_watch_run_does_not_ring_again_after_collector_dropped_its_own_not_sending() {
        // Scenario: 収集アプリが外した後も見張りは鳴らした自分のソースの途切れで鳴り直さない
        let dir = tempfile::tempdir().unwrap();
        let cfg = config(dir.path());
        touched(dir.path(), Duration::hours(3));
        let toaster = FakeToaster::default();
        let watch_with = |reply: OutageResult, t: DateTime<Utc>| {
            watch(&cfg, &FakeQuery::replying(vec![reply]), &toaster, t);
        };
        // 見張り: not_sending で鳴らし、stopped で鳴らし直す
        watch_with(ready(vec![window(Reason::NotSending)]), now());
        watch_with(
            ready(vec![window(Reason::Stopped)]),
            now() + Duration::hours(1),
        );
        assert_eq!(toaster.events().len(), 2);
        // 収集アプリの入口: 同じ識別子の not_sending を受けて外す（同じ覚えのファイルを通す）
        let store = NoticeStore::new(dir.path());
        let collector =
            decide_for_collector(&store.load(), &ready(vec![window(Reason::NotSending)]));
        assert_eq!(collector.action, NoticeAction::Dismiss);
        store.save(&collector.next).unwrap();
        // 収集アプリが止まり、見張りが同じ識別子で not_sending → stopped
        watch_with(
            ready(vec![window(Reason::NotSending)]),
            now() + Duration::hours(2),
        );
        watch_with(
            ready(vec![window(Reason::Stopped)]),
            now() + Duration::hours(3),
        );
        let loud = toaster
            .events()
            .iter()
            .filter(|e| e.starts_with("show:sound:"))
            .count();
        assert_eq!(loud, 2, "見張りの後の 2 回では音を鳴らさない");
        let state: NoticeState = store.load();
        assert!(state.resounded.contains(&7));
    }

    #[test]
    fn ch35_watch_run_unreachable_xml_has_no_secrets() {
        let xml = unreachable_xml(now(), 540);
        assert!(xml.contains(UNREACHABLE_TITLE));
        assert!(!xml.contains("launch="), "押しても画面を開かない");
    }
}
