// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 途切れの通知の決め方と問い合わせ（ST14 / design D11・D13・D14（仮））。
//!
//! 携帯（Kotlin の `OutageNotice`）と**同じ表**を書く。試験の印（Scenario 名）も同じものを置く。
//! OS の口（Windows のトースト）は `toast.rs`。ここは純粋で、ubuntu でも走る。
//!
//! **収集は止めない**: 問い合わせの失敗・通知を出せない・覚えを書けない、のどれも
//! ログに種別だけ残して続ける。記録の中身は載せない（C5）—— 通知は表示名と日時と定まった文言だけ。
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;

use anyhow::Context as _;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::fsutil;
use crate::sender::Reply;
use crate::telemetry;

/// 通知の題（D14（仮））。
pub const TITLE: &str = "収集が途切れています";

/// 途切れの理由（design D5（仮））。応答に欄が無い・知らない値は `Stopped`（前の版のサーバと同じ読み方）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// 生存信号が止まっている
    Stopped,
    /// 生きているが、記録が長い間サーバに届いていない
    NotSending,
}

/// 途切れているソース 1 つ。**記録の中身は持たない。**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outage {
    pub episode_id: i64,
    pub logical_source: String,
    pub display_name: String,
    pub last_alive_at: DateTime<Utc>,
    pub reason: Reason,
}

/// `GET /outages` の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutageResult {
    /// サーバに届かなかった・読めなかった
    Unreachable,
    /// サーバが起動直後で判定を待っている
    WarmingUp,
    Ready(Vec<Outage>),
}

/// 通知について覚えていること。`sounded` は音を鳴らした途切れの識別子、`shown` は通知が出ているか。
///
/// `seen_not_sending`（理由 `not_sending` を受けた途切れ）と `resounded`（`not_sending` → `stopped` の
/// 変わり目で鳴らした途切れ）は D18。前の版の覚えには鍵が無く、空の集合として読む。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeState {
    pub sounded: BTreeSet<i64>,
    pub shown: bool,
    #[serde(default)]
    pub seen_not_sending: BTreeSet<i64>,
    #[serde(default)]
    pub resounded: BTreeSet<i64>,
}

/// 通知に対してやること。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeAction {
    Nothing,
    /// 黙って消す
    Dismiss,
    /// 全部の表示名を並べて出す。`sound` が false なら音なしの差し替え
    Show {
        outages: Vec<Outage>,
        sound: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeDecision {
    pub action: NoticeAction,
    pub next: NoticeState,
}

/// PC の収集アプリが自分で送っているソース。これらの `not_sending` は収集アプリ自身が
/// 画面の帯と「送れていない」通知（`unsent`）で知らせるので、途切れの通知からは除く（D13）。
const OWN_SOURCES: [&str; 2] = [
    crate::LOGICAL_SOURCE,
    crate::heartbeat::HISTORY_LOGICAL_SOURCE,
];

/// 収集アプリの入口で、自分のソースの `not_sending` を除く。
pub fn without_own_not_sending(outages: &[Outage]) -> Vec<Outage> {
    outages
        .iter()
        .filter(|o| {
            !(o.reason == Reason::NotSending && OWN_SOURCES.contains(&o.logical_source.as_str()))
        })
        .cloned()
        .collect()
}

/// 収集アプリの入口の決め方。自分のソースの `not_sending` を除いて `decide` を呼ぶ。
pub fn decide_for_collector(state: &NoticeState, result: &OutageResult) -> NoticeDecision {
    match result {
        OutageResult::Ready(all) => decide(state, result, &without_own_not_sending(all)),
        _ => decide(state, result, &[]),
    }
}

/// 見張りの入口の決め方（Task 9）。何も除かない。
pub fn decide_for_watch(state: &NoticeState, result: &OutageResult) -> NoticeDecision {
    match result {
        OutageResult::Ready(all) => decide(state, result, all),
        _ => decide(state, result, &[]),
    }
}

/// 通知の決め方（design D13 の表・D18）。
///
/// `result` は除く前の一覧、`shown` は除いた後の（通知に出す）一覧。除いた後が空なら「一覧が空」と同じ。
/// **覚えは除く前の一覧で保つ**: 次の覚えは「前の覚え ∩ 除く前の一覧の識別子」に今回の分を足したもの。
/// 戻った途切れの識別子は消え、戻った後にまた途切れると新しい識別子になってまた鳴る。
/// 音は、鳴らしていない途切れがあるとき、または理由 `stopped` の途切れで `not_sending` を受けた後に
/// まだ鳴らし直していないものがあるとき。
pub fn decide(state: &NoticeState, result: &OutageResult, shown: &[Outage]) -> NoticeDecision {
    let all = match result {
        OutageResult::Unreachable | OutageResult::WarmingUp => {
            return NoticeDecision {
                action: NoticeAction::Nothing,
                next: state.clone(),
            }
        }
        OutageResult::Ready(all) if all.is_empty() => {
            return NoticeDecision {
                action: if state.shown {
                    NoticeAction::Dismiss
                } else {
                    NoticeAction::Nothing
                },
                next: NoticeState::default(),
            }
        }
        OutageResult::Ready(all) => all,
    };
    let all_ids: BTreeSet<i64> = all.iter().map(|o| o.episode_id).collect();
    let shown_ids: BTreeSet<i64> = shown.iter().map(|o| o.episode_id).collect();
    let keep =
        |set: &BTreeSet<i64>| -> BTreeSet<i64> { set.intersection(&all_ids).copied().collect() };

    let mut next = NoticeState {
        sounded: keep(&state.sounded),
        shown: !shown.is_empty(),
        seen_not_sending: keep(&state.seen_not_sending),
        resounded: keep(&state.resounded),
    };
    next.sounded.extend(shown_ids.iter().copied());
    next.seen_not_sending.extend(
        all.iter()
            .filter(|o| o.reason == Reason::NotSending)
            .map(|o| o.episode_id),
    );

    if shown.is_empty() {
        return NoticeDecision {
            action: if state.shown {
                NoticeAction::Dismiss
            } else {
                NoticeAction::Nothing
            },
            next,
        };
    }
    let switched: BTreeSet<i64> = shown
        .iter()
        .filter(|o| {
            o.reason == Reason::Stopped
                && state.seen_not_sending.contains(&o.episode_id)
                && !state.resounded.contains(&o.episode_id)
        })
        .map(|o| o.episode_id)
        .collect();
    let sound = shown_ids.iter().any(|id| !state.sounded.contains(id)) || !switched.is_empty();
    if sound {
        next.resounded.extend(
            shown
                .iter()
                .filter(|o| {
                    o.reason == Reason::Stopped && state.seen_not_sending.contains(&o.episode_id)
                })
                .map(|o| o.episode_id),
        );
    }
    NoticeDecision {
        action: NoticeAction::Show {
            outages: shown.to_vec(),
            sound,
        },
        next,
    }
}

/// `Asia/Tokyo`（`DAY_TZ`）は夏時間が無く、UTC+9 の固定でよい。
const DAY_TZ_OFFSET_HOURS: i64 = 9;

/// 本文（D11（仮））: 1 件ごとに 1 行。
/// `位置: 10/12 08:15 から途切れています` / `位置: 10/12 08:15 から送れていません`。
pub fn body(outages: &[Outage]) -> String {
    outages
        .iter()
        .map(|o| {
            let ending = match o.reason {
                Reason::Stopped => "から途切れています",
                Reason::NotSending => "から送れていません",
            };
            format!(
                "{}: {} {ending}",
                o.display_name,
                (o.last_alive_at + Duration::hours(DAY_TZ_OFFSET_HOURS)).format("%m/%d %H:%M")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

/// トーストの XML。音を鳴らさないときは `<audio silent="true"/>`。
/// **押しても画面を開かない**（`launch` を付けない。D14（仮））。
pub fn toast_xml(outages: &[Outage], sound: bool) -> String {
    let audio = if sound {
        ""
    } else {
        r#"<audio silent="true"/>"#
    };
    format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual>{audio}</toast>"#,
        escape_xml(TITLE),
        escape_xml(&body(outages)),
    )
}

#[derive(Deserialize)]
struct OutagesDto {
    status: String,
    #[serde(default)]
    outages: Vec<OutageDto>,
}

#[derive(Deserialize)]
struct OutageDto {
    episode_id: i64,
    logical_source: String,
    display_name: String,
    last_alive_at: DateTime<Utc>,
    #[serde(default)]
    reason: Option<String>,
}

/// 応答を結果にする。2xx 以外・読めない本文・知らない状態は `Unreachable`。
pub fn parse_reply(reply: &Reply) -> OutageResult {
    if !(200..300).contains(&reply.status) {
        return OutageResult::Unreachable;
    }
    let Ok(dto) = serde_json::from_str::<OutagesDto>(&reply.body) else {
        return OutageResult::Unreachable;
    };
    match dto.status.as_str() {
        "warming_up" => OutageResult::WarmingUp,
        "ready" => OutageResult::Ready(
            dto.outages
                .into_iter()
                .map(|o| Outage {
                    episode_id: o.episode_id,
                    logical_source: o.logical_source,
                    display_name: o.display_name,
                    last_alive_at: o.last_alive_at,
                    reason: match o.reason.as_deref() {
                        Some("not_sending") => Reason::NotSending,
                        _ => Reason::Stopped,
                    },
                })
                .collect(),
        ),
        _ => OutageResult::Unreachable,
    }
}

/// `GET /outages?device_id=` の 1 回の問い合わせ。試験では偽物に差し替える。
/// **実装は 10 秒で打ち切る**（`sender::HttpOutageQuery`）。
pub trait OutageQuery: std::fmt::Debug + Send + Sync {
    fn fetch(&self, device_id: &str) -> OutageResult;
}

/// OS の通知の口（`toast.rs` が実装する）。
pub trait Toaster: std::fmt::Debug + Send + Sync {
    /// 出す（同じものがあれば差し替える）。`sound` が false なら画面の端には出さない。
    fn show(&self, xml: &str, sound: bool) -> anyhow::Result<()>;
    /// 黙って消す。
    fn dismiss(&self) -> anyhow::Result<()>;
}

/// 鳴らした途切れの覚え（`outage-notice.json`。収集アプリの状態の置き場）。
#[derive(Debug, Clone)]
pub struct NoticeStore {
    path: PathBuf,
}

impl NoticeStore {
    pub fn new(state_dir: &std::path::Path) -> Self {
        Self {
            path: state_dir.join("outage-notice.json"),
        }
    }

    /// 無い・読めないときは空（鳴っていないものとして扱う）。
    pub fn load(&self) -> NoticeState {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, state: &NoticeState) -> anyhow::Result<()> {
        let bytes = serde_json::to_vec(state).context("覚えを直列化できない")?;
        fsutil::atomic_write(&self.path, &bytes)
    }
}

struct Inner {
    query: Arc<dyn OutageQuery>,
    toaster: Arc<dyn Toaster>,
    store: NoticeStore,
    log: fn(String),
}

/// 決めたことを通知にし、通知が出せたら覚えを書く。**失敗はログに種別だけ残して返る**（収集も見張りも止めない）。
/// 出せなかったときは覚えを進めない（出せるようになったら鳴る）。
pub fn apply_decision(
    decision: &NoticeDecision,
    toaster: &dyn Toaster,
    store: &NoticeStore,
    log: &mut dyn FnMut(String),
) {
    let shown = match &decision.action {
        NoticeAction::Nothing => Ok(()),
        NoticeAction::Dismiss => toaster.dismiss(),
        NoticeAction::Show { outages, sound } => toaster.show(&toast_xml(outages, *sound), *sound),
    };
    if let Err(e) = shown {
        log(telemetry::line(
            "outage_notice_skipped",
            None,
            None,
            Some(telemetry::error_kind(&e)),
        ));
        return;
    }
    if let Err(e) = store.save(&decision.next) {
        log(telemetry::line(
            "outage_notice_state_unwritable",
            None,
            None,
            Some(telemetry::error_kind(&e)),
        ));
    }
}

impl Inner {
    /// 問い合わせ → 決め方 → 通知 → 覚えの書き込み。**失敗はログに種別だけ残して返る。**
    fn poll_once(&self, device_id: &str) {
        let decision = decide_for_collector(&self.store.load(), &self.query.fetch(device_id));
        apply_decision(&decision, &*self.toaster, &self.store, &mut |line| {
            (self.log)(line)
        });
    }
}

/// 時計の測定の契機で 1 回呼ばれる問い合わせ係（design D11）。
///
/// 問い合わせは別スレッドで行い、見回りを待たせない。前の問い合わせが終わっていなければ
/// この契機は見送る（2 本が同じ覚えを読んで二重に鳴らさない）。
#[derive(Debug)]
pub struct OutagePoller {
    inner: Arc<Inner>,
    running: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OutagePollerInner").finish_non_exhaustive()
    }
}

impl OutagePoller {
    pub fn new(
        query: Arc<dyn OutageQuery>,
        toaster: Arc<dyn Toaster>,
        store: NoticeStore,
        log: fn(String),
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                query,
                toaster,
                store,
                log,
            }),
            running: None,
        }
    }

    /// 契機ごとに 1 回。待たない。
    pub fn poll(&mut self, device_id: &str) {
        if self.running.as_ref().is_some_and(|h| !h.is_finished()) {
            return;
        }
        let inner = Arc::clone(&self.inner);
        let device_id = device_id.to_string();
        self.running = std::thread::Builder::new()
            .name("outage-poller".into())
            .spawn(move || inner.poll_once(&device_id))
            .ok();
    }

    /// 試験用: 走っている問い合わせが終わるまで待つ。
    #[cfg(test)]
    pub(crate) fn wait(&mut self) {
        if let Some(h) = self.running.take() {
            let _ = h.join();
        }
    }
}

/// 試験では、捨てるときに走っている問い合わせを待つ。待たないと、試験の一時フォルダが消えた後に
/// 覚えの書き込み（`atomic_write` の `create_dir_all`）が置き場を作り直して漏れる（CH03 R29）。
#[cfg(test)]
impl Drop for OutagePoller {
    fn drop(&mut self) {
        self.wait();
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use std::sync::Mutex;

    fn at(s: &str) -> DateTime<Utc> {
        s.parse().unwrap()
    }

    fn outage(id: i64, source: &str, name: &str, alive: &str) -> Outage {
        Outage {
            episode_id: id,
            logical_source: source.into(),
            display_name: name.into(),
            last_alive_at: at(alive),
            reason: Reason::Stopped,
        }
    }

    fn with_reason(mut o: Outage, reason: Reason) -> Outage {
        o.reason = reason;
        o
    }

    fn location() -> Outage {
        outage(1, "c01-location", "位置", "2026-10-11T23:15:00Z")
    }

    fn photo() -> Outage {
        outage(2, "c01-photo", "写真", "2026-10-11T13:00:00Z")
    }

    fn sounded(ids: &[i64]) -> NoticeState {
        NoticeState {
            sounded: ids.iter().copied().collect(),
            shown: true,
            ..Default::default()
        }
    }

    fn names(action: &NoticeAction) -> Vec<&str> {
        match action {
            NoticeAction::Show { outages, .. } => {
                outages.iter().map(|o| o.display_name.as_str()).collect()
            }
            _ => vec![],
        }
    }

    fn sound_of(action: &NoticeAction) -> Option<bool> {
        match action {
            NoticeAction::Show { sound, .. } => Some(*sound),
            _ => None,
        }
    }

    // Scenario: 新しい途切れで音つきの通知が 1 通出る
    #[test]
    fn outage_notice_new_outage_shows_one_with_sound() {
        let d = decide_for_collector(
            &NoticeState::default(),
            &OutageResult::Ready(vec![location()]),
        );
        assert_eq!(names(&d.action), vec!["位置"]);
        assert_eq!(sound_of(&d.action), Some(true));
    }

    // Scenario: 続く途切れでは音を鳴らさずに通知が残る
    #[test]
    fn outage_notice_continuing_outage_stays_silent() {
        let d = decide_for_collector(&sounded(&[1]), &OutageResult::Ready(vec![location()]));
        assert_eq!(names(&d.action), vec!["位置"]);
        assert_eq!(sound_of(&d.action), Some(false));
    }

    // Scenario: 同時に途切れたソースは 1 通にまとまる
    #[test]
    fn outage_notice_simultaneous_outages_are_one_notice() {
        let d = decide_for_collector(
            &NoticeState::default(),
            &OutageResult::Ready(vec![location(), photo()]),
        );
        assert_eq!(names(&d.action), vec!["位置", "写真"], "1 通に並ぶ");
        assert_eq!(sound_of(&d.action), Some(true), "音は 1 回");
        assert_eq!(d.next.sounded, BTreeSet::from([1, 2]));
    }

    // Scenario: 新しく途切れたソースが増えたときだけまた鳴る
    #[test]
    fn outage_notice_sounds_again_only_when_a_source_is_added() {
        let d = decide_for_collector(
            &sounded(&[1]),
            &OutageResult::Ready(vec![location(), photo()]),
        );
        assert_eq!(names(&d.action), vec!["位置", "写真"]);
        assert_eq!(sound_of(&d.action), Some(true));
    }

    // Scenario: 途切れたソースが減ると音を鳴らさずに差し替わる
    #[test]
    fn outage_notice_fewer_sources_replace_silently() {
        let d = decide_for_collector(&sounded(&[1, 2]), &OutageResult::Ready(vec![photo()]));
        assert_eq!(names(&d.action), vec!["写真"]);
        assert_eq!(sound_of(&d.action), Some(false));
        assert_eq!(d.next.sounded, BTreeSet::from([2]));
    }

    // Scenario: 戻ると通知が黙って消える
    #[test]
    fn outage_notice_recovery_dismisses_silently() {
        let d = decide_for_collector(&sounded(&[1]), &OutageResult::Ready(vec![]));
        assert_eq!(d.action, NoticeAction::Dismiss);
        assert_eq!(d.next, NoticeState::default());
        // 出ていないなら何もしない
        let d = decide_for_collector(&NoticeState::default(), &OutageResult::Ready(vec![]));
        assert_eq!(d.action, NoticeAction::Nothing);
    }

    // Scenario: サーバに届かない間は通知が変わらない
    #[test]
    fn outage_notice_unreachable_changes_nothing() {
        let s = sounded(&[1]);
        let d = decide_for_collector(&s, &OutageResult::Unreachable);
        assert_eq!(d.action, NoticeAction::Nothing);
        assert_eq!(d.next, s);
    }

    // Scenario: 判定を待っている間は通知が変わらない
    #[test]
    fn outage_notice_warming_up_changes_nothing() {
        let s = sounded(&[1]);
        let d = decide_for_collector(&s, &OutageResult::WarmingUp);
        assert_eq!(d.action, NoticeAction::Nothing);
        assert_eq!(d.next, s);
    }

    // Scenario: 同じ途切れでも端末ごとに 1 回鳴る
    #[test]
    fn outage_notice_each_device_sounds_once() {
        // 携帯の覚えと PC の覚えは別。同じ途切れ（識別子 1）でもそれぞれ初回は音つき
        let phone = NoticeState::default();
        let pc = NoticeState::default();
        let result = OutageResult::Ready(vec![location()]);
        assert_eq!(
            sound_of(&decide_for_collector(&phone, &result).action),
            Some(true)
        );
        assert_eq!(
            sound_of(&decide_for_collector(&pc, &result).action),
            Some(true)
        );
        // 2 回目は PC だけ鳴らない
        let pc = decide_for_collector(&pc, &result).next;
        assert_eq!(
            sound_of(&decide_for_collector(&pc, &result).action),
            Some(false)
        );
    }

    // Scenario: 途切れの通知に記録の中身が載らない
    #[test]
    fn outage_notice_toast_carries_only_names_times_and_fixed_words() {
        let xml = toast_xml(&[location(), photo()], true);
        assert_eq!(
            xml,
            "<toast><visual><binding template=\"ToastGeneric\"><text>収集が途切れています</text>\
             <text>位置: 10/12 08:15 から途切れています\n写真: 10/11 22:00 から途切れています</text></binding></visual></toast>"
        );
        assert!(!xml.contains("launch"), "押しても画面を開かない");
        // 音なしは audio silent
        let quiet = toast_xml(&[location()], false);
        assert!(quiet.contains(r#"<audio silent="true"/>"#));
        // 表示名の記号は XML として壊れない
        let odd = toast_xml(&[outage(3, "x", "a<b&c", "2026-10-11T00:00:00Z")], true);
        assert!(odd.contains("a&lt;b&amp;c"));
    }

    // Scenario: 収集アプリを起動し直しても同じ途切れでは鳴らない
    #[test]
    fn outage_notice_restart_keeps_the_sounded_set() {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-on-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        let result = OutageResult::Ready(vec![location()]);
        let first = decide_for_collector(&NoticeStore::new(&dir).load(), &result);
        assert_eq!(sound_of(&first.action), Some(true));
        NoticeStore::new(&dir).save(&first.next).unwrap();
        // 起動し直し = 新しい NoticeStore が書いたものを読み直す
        let again = decide_for_collector(&NoticeStore::new(&dir).load(), &result);
        assert_eq!(sound_of(&again.action), Some(false));
    }

    #[test]
    fn outage_notice_unreadable_state_file_means_nothing_sounded() {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-on-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        std::fs::write(dir.join("outage-notice.json"), "{壊れている").unwrap();
        assert_eq!(NoticeStore::new(&dir).load(), NoticeState::default());
    }

    #[test]
    fn outage_notice_reply_parsing() {
        let reply = |status, body: &str| Reply {
            status,
            body: body.into(),
            headers: Default::default(),
        };
        assert_eq!(
            parse_reply(&reply(
                200,
                r#"{"status":"warming_up","judged_at":"2026-10-12T00:00:00Z"}"#
            )),
            OutageResult::WarmingUp
        );
        let ready = r#"{"status":"ready","judged_at":"2026-10-12T00:00:00Z","outages":[{"episode_id":1,"logical_source":"c01-location","display_name":"位置","last_alive_at":"2026-10-11T23:15:00Z"}]}"#;
        assert_eq!(
            parse_reply(&reply(200, ready)),
            OutageResult::Ready(vec![location()])
        );
        assert_eq!(parse_reply(&reply(401, ready)), OutageResult::Unreachable);
        assert_eq!(parse_reply(&reply(200, "{")), OutageResult::Unreachable);
        assert_eq!(
            parse_reply(&reply(200, r#"{"status":"???"}"#)),
            OutageResult::Unreachable
        );
    }

    // ---- CH35 Task 8: 理由の文面・自分のソースの除外・理由の変わり目の音（D5・D11・D13・D18） ----

    fn window(id: i64, reason: Reason) -> Outage {
        with_reason(
            outage(id, "c02-window", "ウィンドウ", "2026-12-04T03:00:00Z"),
            reason,
        )
    }

    /// 収集アプリの入口を 1 回通す。
    fn step(state: &NoticeState, outages: Vec<Outage>) -> NoticeDecision {
        decide_for_collector(state, &OutageResult::Ready(outages))
    }

    fn loc(reason: Reason) -> Outage {
        with_reason(location(), reason)
    }

    fn body_of(d: &NoticeDecision) -> String {
        match &d.action {
            NoticeAction::Show { outages, .. } => body(outages),
            other => panic!("通知が出るはず: {other:?}"),
        }
    }

    // Scenario: 止まっている途切れは「途切れています」の文言で出る
    #[test]
    fn ch35_notice_stopped_outage_reads_as_interrupted() {
        let d = step(&NoticeState::default(), vec![loc(Reason::Stopped)]);
        assert_eq!(body_of(&d), "位置: 10/12 08:15 から途切れています");
        assert_eq!(sound_of(&d.action), Some(true));
    }

    // Scenario: PC は自分のソースの送れていない途切れを通知に出さない
    #[test]
    fn ch35_notice_own_not_sending_is_left_out_of_the_notice() {
        let d = step(
            &NoticeState::default(),
            vec![
                window(1, Reason::NotSending),
                with_reason(
                    outage(2, "c01-location", "位置", "2026-10-11T23:15:00Z"),
                    Reason::Stopped,
                ),
            ],
        );
        assert_eq!(names(&d.action), vec!["位置"]);
    }

    // Scenario: PC は自分のソースの送れていない途切れだけなら通知を出さない
    #[test]
    fn ch35_notice_only_own_not_sending_shows_nothing_and_stays_silent() {
        let d = step(
            &NoticeState::default(),
            vec![
                window(1, Reason::NotSending),
                with_reason(
                    outage(2, "c02-browser-history", "ブラウザ", "2026-12-04T03:00:00Z"),
                    Reason::NotSending,
                ),
            ],
        );
        assert_eq!(d.action, NoticeAction::Nothing);
        assert!(!d.next.shown);
        // 通知が出ていれば黙って消す
        let d = step(&sounded(&[1]), vec![window(1, Reason::NotSending)]);
        assert_eq!(d.action, NoticeAction::Dismiss);
    }

    // Scenario: 理由の欄の無い応答は止まっている途切れとして出る
    #[test]
    fn ch35_notice_reply_without_reason_reads_as_stopped() {
        let reply = Reply {
            status: 200,
            body: r#"{"status":"ready","judged_at":"2026-10-12T00:00:00Z","outages":[{"episode_id":1,"logical_source":"c01-location","display_name":"位置","last_alive_at":"2026-10-11T23:15:00Z"}]}"#.into(),
            headers: Default::default(),
        };
        let d = decide_for_collector(&NoticeState::default(), &parse_reply(&reply));
        assert_eq!(body_of(&d), "位置: 10/12 08:15 から途切れています");
    }

    // Scenario: 送れていない携帯の途切れを PC が知らせる
    #[test]
    fn ch35_notice_phone_not_sending_is_announced_by_the_pc() {
        let reply = Reply {
            status: 200,
            body: include_str!("../../server/tests/fixtures/outages/ch35-phone-not-sending.json")
                .into(),
            headers: Default::default(),
        };
        let d = decide_for_collector(&NoticeState::default(), &parse_reply(&reply));
        assert_eq!(
            body_of(&d),
            "携帯端末の位置: 12/04 12:00 から送れていません"
        );
        assert_eq!(sound_of(&d.action), Some(true));
    }

    // Scenario: 送れていないから止まっているに変わると音がもう 1 回鳴る
    #[test]
    fn ch35_notice_not_sending_then_stopped_sounds_once_more() {
        let first = step(&NoticeState::default(), vec![loc(Reason::NotSending)]);
        assert_eq!(sound_of(&first.action), Some(true));
        let d = step(&first.next, vec![loc(Reason::Stopped)]);
        assert_eq!(body_of(&d), "位置: 10/12 08:15 から途切れています");
        assert_eq!(sound_of(&d.action), Some(true));
    }

    // Scenario: 止まっているから送れていないに変わっても音は鳴らない
    #[test]
    fn ch35_notice_stopped_then_not_sending_stays_silent() {
        let first = step(&NoticeState::default(), vec![loc(Reason::Stopped)]);
        let d = step(&first.next, vec![loc(Reason::NotSending)]);
        assert_eq!(body_of(&d), "位置: 10/12 08:15 から送れていません");
        assert_eq!(sound_of(&d.action), Some(false));
    }

    // Scenario: 止まっているで始まった途切れも送れていないを挟んで止まっているに戻ると 1 回鳴る
    #[test]
    fn ch35_notice_stopped_start_rings_again_after_not_sending() {
        let first = step(&NoticeState::default(), vec![loc(Reason::Stopped)]);
        let mid = step(&first.next, vec![loc(Reason::NotSending)]);
        assert_eq!(sound_of(&mid.action), Some(false));
        let back = step(&mid.next, vec![loc(Reason::Stopped)]);
        assert_eq!(sound_of(&back.action), Some(true));
    }

    // Scenario: 止まっているで鳴らし直した後は理由が行き来しても鳴らない
    #[test]
    fn ch35_notice_after_the_resound_reasons_can_flip_silently() {
        let a = step(&NoticeState::default(), vec![loc(Reason::NotSending)]);
        let b = step(&a.next, vec![loc(Reason::Stopped)]);
        assert_eq!(sound_of(&b.action), Some(true));
        let c = step(&b.next, vec![loc(Reason::NotSending)]);
        assert_eq!(sound_of(&c.action), Some(false));
        let d = step(&c.next, vec![loc(Reason::Stopped)]);
        assert_eq!(sound_of(&d.action), Some(false));
    }

    // Scenario: 起動し直した後も止まっているで鳴らした途切れでは鳴らない
    #[test]
    fn ch35_notice_restart_keeps_the_resounded_set() {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-on-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        let mut state = NoticeState::default();
        for reason in [Reason::NotSending, Reason::Stopped] {
            let d = step(&NoticeStore::new(&dir).load(), vec![loc(reason)]);
            NoticeStore::new(&dir).save(&d.next).unwrap();
            state = d.next;
        }
        assert_eq!(NoticeStore::new(&dir).load(), state);
        let again = step(&NoticeStore::new(&dir).load(), vec![loc(Reason::Stopped)]);
        assert_eq!(sound_of(&again.action), Some(false));
    }

    fn old_state(ids: &str) -> NoticeState {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-on-")
            .tempdir()
            .unwrap();
        std::fs::write(
            tmp.path().join("outage-notice.json"),
            format!(r#"{{"sounded":[{ids}],"shown":true}}"#),
        )
        .unwrap();
        NoticeStore::new(tmp.path()).load()
    }

    // Scenario: 理由を覚える前の版の覚えで鳴らした途切れは更新後に鳴らない
    #[test]
    fn ch35_notice_old_state_file_does_not_ring_for_a_continuing_stopped_outage() {
        let state = old_state("1");
        assert!(state.seen_not_sending.is_empty() && state.resounded.is_empty());
        let d = step(&state, vec![loc(Reason::Stopped)]);
        assert_eq!(sound_of(&d.action), Some(false));
    }

    // Scenario: 前の版で鳴らした送れていない途切れは止まっているに変わると鳴る
    #[test]
    fn ch35_notice_old_state_file_rings_when_not_sending_turns_stopped() {
        let a = step(&old_state("1"), vec![loc(Reason::NotSending)]);
        assert_eq!(sound_of(&a.action), Some(false));
        let b = step(&a.next, vec![loc(Reason::Stopped)]);
        assert_eq!(sound_of(&b.action), Some(true));
    }

    // Scenario: PC の自分のソースが送れていないから止まっているに変わると鳴る
    #[test]
    fn ch35_notice_own_source_not_sending_then_stopped_rings() {
        let a = step(&NoticeState::default(), vec![window(1, Reason::NotSending)]);
        assert_eq!(a.action, NoticeAction::Nothing);
        // 外したソースの覚えは消えない
        assert!(a.next.seen_not_sending.contains(&1));
        let b = step(&a.next, vec![window(1, Reason::Stopped)]);
        assert_eq!(names(&b.action), vec!["ウィンドウ"]);
        assert_eq!(body_of(&b), "ウィンドウ: 12/04 12:00 から途切れています");
        assert_eq!(sound_of(&b.action), Some(true));
        assert!(b.next.resounded.contains(&1));
    }

    /// 偽の問い合わせ。呼ばれた端末識別子を覚える。
    #[derive(Debug)]
    struct FakeQuery {
        result: Mutex<OutageResult>,
        asked: Mutex<Vec<String>>,
    }

    impl FakeQuery {
        fn new(result: OutageResult) -> Arc<Self> {
            Arc::new(Self {
                result: Mutex::new(result),
                asked: Mutex::new(Vec::new()),
            })
        }
    }

    impl OutageQuery for FakeQuery {
        fn fetch(&self, device_id: &str) -> OutageResult {
            self.asked.lock().unwrap().push(device_id.into());
            self.result.lock().unwrap().clone()
        }
    }

    /// 偽の通知の口。`ok = false` は出せない（権限が無い・登録簿が書けない）。
    #[derive(Debug)]
    struct FakeToaster {
        ok: bool,
        calls: Mutex<Vec<String>>,
    }

    impl FakeToaster {
        fn new(ok: bool) -> Arc<Self> {
            Arc::new(Self {
                ok,
                calls: Mutex::new(Vec::new()),
            })
        }
        fn result(&self) -> anyhow::Result<()> {
            if self.ok {
                Ok(())
            } else {
                anyhow::bail!("unreachable: 通知を出せない")
            }
        }
    }

    impl Toaster for FakeToaster {
        fn show(&self, xml: &str, sound: bool) -> anyhow::Result<()> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("show sound={sound} {xml}"));
            self.result()
        }
        fn dismiss(&self) -> anyhow::Result<()> {
            self.calls.lock().unwrap().push("dismiss".into());
            self.result()
        }
    }

    fn quiet(_: String) {}

    // Scenario: 通知を出せなくても収集は止まらない
    #[test]
    fn outage_notice_failing_toaster_neither_panics_nor_stops_polling() {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-on-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        let query = FakeQuery::new(OutageResult::Ready(vec![location()]));
        let toaster = FakeToaster::new(false);
        let mut p = OutagePoller::new(
            query.clone(),
            toaster.clone(),
            NoticeStore::new(&dir),
            quiet,
        );
        p.poll("dev-1");
        p.wait();
        p.poll("dev-1");
        p.wait();
        // 契機ごとに問い合わせは続き、出せなかったので覚えは進まない（出せるようになったら鳴る）
        assert_eq!(query.asked.lock().unwrap().len(), 2);
        assert_eq!(toaster.calls.lock().unwrap().len(), 2);
        assert_eq!(NoticeStore::new(&dir).load(), NoticeState::default());
    }

    #[test]
    fn outage_notice_poller_shows_then_remembers_then_dismisses() {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-on-")
            .tempdir()
            .unwrap();
        let dir = tmp.path().to_path_buf();
        let query = FakeQuery::new(OutageResult::Ready(vec![location()]));
        let toaster = FakeToaster::new(true);
        let mut p = OutagePoller::new(
            query.clone(),
            toaster.clone(),
            NoticeStore::new(&dir),
            quiet,
        );
        p.poll("dev-1");
        p.wait();
        p.poll("dev-1");
        p.wait();
        *query.result.lock().unwrap() = OutageResult::Ready(vec![]);
        p.poll("dev-1");
        p.wait();
        let calls = toaster.calls.lock().unwrap();
        assert!(calls[0].starts_with("show sound=true "), "{calls:?}");
        assert!(calls[1].starts_with("show sound=false "), "{calls:?}");
        assert_eq!(calls[2], "dismiss");
        assert_eq!(NoticeStore::new(&dir).load(), NoticeState::default());
    }
}
