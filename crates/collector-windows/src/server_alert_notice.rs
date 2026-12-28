use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

use anyhow::Context as _;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::fsutil;
use crate::sender::Reply;

pub const TITLE_STALE: &str = "バックアップが取れていません";
pub const TITLE_CHOSEN_UNAVAILABLE: &str = "選んだ置き場にバックアップが届いていません";
pub const TITLE_UNREADABLE: &str = "バックアップの状態を読めません";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AlertKind {
    /// 原本の確かめ（#611）。食い違いと「確かめられない」は別の領域で、別の異常として届く。
    OriginalsMismatch,
    OriginalsUnreadable,
    OriginalsCheckStale,
    ChosenUnavailable,
    Stale,
    Unreadable,
    BackupOffLong,
    OffsiteOffLong,
    /// 戻せるかを試す時期（#610）。異常ではないので一番軽い。
    RestoreTrialDue,
}

impl AlertKind {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "originals_mismatch" => Self::OriginalsMismatch,
            "originals_unreadable" => Self::OriginalsUnreadable,
            "originals_check_stale" => Self::OriginalsCheckStale,
            "backup_chosen_unavailable" => Self::ChosenUnavailable,
            "backup_stale" => Self::Stale,
            "backup_unreadable" => Self::Unreadable,
            "backup_off_long" => Self::BackupOffLong,
            "offsite_off_long" => Self::OffsiteOffLong,
            "restore_trial_due" => Self::RestoreTrialDue,
            _ => return None,
        })
    }
    fn weight(self) -> u8 {
        match self {
            Self::RestoreTrialDue => 0,
            Self::ChosenUnavailable => 1,
            Self::Stale | Self::Unreadable => 2,
            Self::BackupOffLong | Self::OffsiteOffLong => 3,
            Self::OriginalsCheckStale => 1,
            Self::OriginalsMismatch | Self::OriginalsUnreadable => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAlert {
    pub alert_id: i64,
    pub domain: String,
    pub kind: String,
    pub since: DateTime<Utc>,
    pub last_success_at: Option<DateTime<Utc>>,
    /// 試す時期の知らせで、まだ戻せていない訳（`never` / `failed` / `replaced`）。前の版のサーバは返さない。
    pub trial_standing: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerAlertResult {
    Unreachable,
    Pending,
    Ready(Vec<ServerAlert>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeState {
    pub sounded: BTreeMap<i64, AlertKind>,
    pub shown: bool,
    /// 最後に出した試す時期の知らせの訳。変わったら、出ている通知の文を合わせる。
    #[serde(default)]
    pub trial_standing: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeAction {
    Nothing,
    Dismiss,
    Show {
        alerts: Vec<ServerAlert>,
        sound: bool,
    },
    /// まだ出ている通知の文だけを、音なしで差し替える。本人が払っていれば何も出さない。
    Update {
        alerts: Vec<ServerAlert>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeDecision {
    pub action: NoticeAction,
    pub next: NoticeState,
}

/// 原本の確かめの知っている種類で、その種類の領域のものか。
fn is_originals(a: &ServerAlert) -> bool {
    matches!(
        (a.domain.as_str(), a.kind.as_str()),
        ("originals", "originals_mismatch")
            | (
                "originals_check",
                "originals_unreadable" | "originals_check_stale"
            )
    )
}

pub fn decide(state: &NoticeState, result: &ServerAlertResult) -> NoticeDecision {
    let ServerAlertResult::Ready(all) = result else {
        return NoticeDecision {
            action: NoticeAction::Nothing,
            next: state.clone(),
        };
    };
    let known: Vec<ServerAlert> = all
        .iter()
        .filter(|a| {
            AlertKind::parse(&a.kind).is_some()
                && matches!(
                    (a.domain.as_str(), a.kind.as_str()),
                    (
                        "backup",
                        "backup_chosen_unavailable"
                            | "backup_stale"
                            | "backup_unreadable"
                            | "backup_off_long"
                    ) | ("offsite", "offsite_off_long")
                        | ("restore_trial", "restore_trial_due")
                )
        })
        .chain(all.iter().filter(|a| is_originals(a)))
        .cloned()
        .collect();
    let ids: std::collections::BTreeSet<i64> = all.iter().map(|a| a.alert_id).collect();
    if known.is_empty() {
        let sounded = state
            .sounded
            .iter()
            .filter(|(id, _)| ids.contains(id))
            .map(|(id, kind)| (*id, *kind))
            .collect();
        return NoticeDecision {
            action: if state.shown {
                NoticeAction::Dismiss
            } else {
                NoticeAction::Nothing
            },
            next: NoticeState {
                sounded,
                shown: false,
                trial_standing: None,
            },
        };
    }
    let mut next = NoticeState {
        sounded: state
            .sounded
            .iter()
            .filter(|(id, _)| ids.contains(id))
            .map(|(id, kind)| (*id, *kind))
            .collect(),
        shown: true,
        trial_standing: known
            .iter()
            .find(|a| AlertKind::parse(&a.kind) == Some(AlertKind::RestoreTrialDue))
            .and_then(|a| a.trial_standing.clone()),
    };
    let sound =
        known.iter().any(
            |a| match (state.sounded.get(&a.alert_id), AlertKind::parse(&a.kind)) {
                (None, Some(_)) => true,
                (Some(old), Some(now)) => now.weight() > old.weight(),
                _ => false,
            },
        );
    // 試す時期の知らせだけが前から続いているなら、出し直さない（本人が払ったら戻さない）
    if !sound
        && known
            .iter()
            .all(|a| AlertKind::parse(&a.kind) == Some(AlertKind::RestoreTrialDue))
        && known.iter().map(|a| &a.alert_id).eq(state.sounded.keys())
    {
        let action = if next.trial_standing == state.trial_standing {
            NoticeAction::Nothing
        } else {
            NoticeAction::Update { alerts: known }
        };
        return NoticeDecision { action, next };
    }
    if sound {
        for a in &known {
            if let Some(kind) = AlertKind::parse(&a.kind) {
                if state
                    .sounded
                    .get(&a.alert_id)
                    .is_none_or(|old| kind.weight() > old.weight())
                {
                    next.sounded.insert(a.alert_id, kind);
                }
            }
        }
    }
    NoticeDecision {
        action: NoticeAction::Show {
            alerts: known,
            sound,
        },
        next,
    }
}

/// 通知の本文。日時は端末の時刻帯の `M/D HH:mm`（spec。携帯・画面と同じくゼロで詰めない。CH39 review/code.md R5・R14）。
pub fn body(alert: &ServerAlert) -> String {
    body_in(alert, &chrono::Local)
}

/// 時刻帯を渡して本文を組む（試験が時刻帯を固定する）。
pub fn body_in<Tz: chrono::TimeZone>(alert: &ServerAlert, zone: &Tz) -> String
where
    Tz::Offset: std::fmt::Display,
{
    let Some(kind) = AlertKind::parse(&alert.kind) else {
        return String::new();
    };
    if kind == AlertKind::Unreadable {
        return "サーバのバックアップの設定か状態の記録を確かめてください".into();
    }
    let date = match kind {
        AlertKind::BackupOffLong | AlertKind::OffsiteOffLong => Some(alert.since),
        _ => alert.last_success_at,
    }
    .map(|at| at.with_timezone(zone).format("%-m/%-d %H:%M").to_string());
    match (kind, date) {
        (AlertKind::Stale, Some(at)) => format!("最後に取れたのは {at} です"),
        (AlertKind::RestoreTrialDue, Some(at)) => {
            format!("前に戻せたのは {at} です。設定のバックアップから試せます")
        }
        (AlertKind::RestoreTrialDue, None) => format!(
            "{}。設定のバックアップから試せます",
            match alert.trial_standing.as_deref() {
                Some("failed") => "まだ戻せていません",
                Some("replaced") => "保管先か鍵を替えてから、まだ試していません",
                _ => "まだ一度も試していません",
            }
        ),
        (AlertKind::Stale, None) => "まだ一度も取れていません".into(),
        (AlertKind::ChosenUnavailable, Some(at)) => format!(
            "選んだ置き場に最後に取れたのは {at} です。いまは既定の置き場にだけ取っています"
        ),
        (AlertKind::ChosenUnavailable, None) => {
            "選んだ置き場にはまだ一度も取れていません。いまは既定の置き場にだけ取っています".into()
        }
        (AlertKind::BackupOffLong, Some(at)) => {
            format!("{at} から取っていません。設定のバックアップで入れ直せます")
        }
        (AlertKind::OffsiteOffLong, Some(at)) => {
            format!("{at} から送っていません。設定のバックアップで入れ直せます")
        }
        (AlertKind::BackupOffLong, None) => {
            "拠点内のバックアップを切っています。設定のバックアップで入れ直せます".into()
        }
        (AlertKind::OffsiteOffLong, None) => {
            "拠点外へのバックアップを切っています。設定のバックアップで入れ直せます".into()
        }
        (AlertKind::Unreadable, _) => {
            "サーバのバックアップの設定か状態の記録を確かめてください".into()
        }
        (AlertKind::OriginalsMismatch, _) => {
            "自宅の原本に食い違いがあります。画面の稼働状況の「原本の確かめ」に一覧があります"
                .into()
        }
        (AlertKind::OriginalsUnreadable, _) => {
            "写真と動画の原本の置き場のドライブが、PC につながっているか確かめてください".into()
        }
        (AlertKind::OriginalsCheckStale, Some(at)) => {
            format!("写真と動画の原本を最後に確かめ終えたのは {at} です")
        }
        (AlertKind::OriginalsCheckStale, None) => {
            "写真と動画の原本を、まだ一度も確かめ終えていません".into()
        }
    }
}

pub fn title(alert: &ServerAlert) -> &'static str {
    match AlertKind::parse(&alert.kind) {
        Some(AlertKind::OriginalsMismatch) => "写真か動画の原本が見つからないか、変わっています",
        Some(AlertKind::OriginalsUnreadable) => "写真と動画の原本の置き場を読めません",
        Some(AlertKind::OriginalsCheckStale) => "原本が残っているかを確かめられていません",
        Some(AlertKind::Stale) => TITLE_STALE,
        Some(AlertKind::ChosenUnavailable) => TITLE_CHOSEN_UNAVAILABLE,
        Some(AlertKind::BackupOffLong) => "拠点内のバックアップを切っています",
        Some(AlertKind::OffsiteOffLong) => "拠点外へのバックアップを切っています",
        Some(AlertKind::RestoreTrialDue) => "バックアップから戻せるか、試す時期です",
        Some(AlertKind::Unreadable) | None => TITLE_UNREADABLE,
    }
}
pub fn toast_xml(alerts: &[ServerAlert], sound: bool) -> String {
    let audio = if sound {
        ""
    } else {
        r#"<audio silent="true"/>"#
    };
    let first = alerts.iter().max_by_key(|alert| {
        AlertKind::parse(&alert.kind)
            .map(AlertKind::weight)
            .unwrap_or_default()
    });
    let t = first.map_or(TITLE_UNREADABLE, title);
    // 試す時期の知らせは、ほかの題の下に並ぶと何の事か分からないので題を添える
    let b = alerts
        .iter()
        .map(|alert| {
            if AlertKind::parse(&alert.kind) == Some(AlertKind::RestoreTrialDue)
                && Some(alert) != first
            {
                format!("{}（{}）", title(alert), body(alert))
            } else {
                body(alert)
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{t}</text><text>{b}</text></binding></visual>{audio}</toast>"#
    )
}

#[derive(Debug, Clone)]
pub struct NoticeStore {
    path: PathBuf,
}
impl NoticeStore {
    pub fn new(dir: &Path) -> Self {
        Self {
            path: dir.join("server-alert-notice.json"),
        }
    }
    pub fn load(&self) -> NoticeState {
        std::fs::read_to_string(&self.path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, state: &NoticeState) -> anyhow::Result<()> {
        fsutil::atomic_write(
            &self.path,
            &serde_json::to_vec(state).context("覚えを直列化できない")?,
        )
    }
}

pub trait ServerAlertToaster: std::fmt::Debug + Send + Sync {
    fn show_backup(&self, xml: &str, sound: bool) -> anyhow::Result<()>;
    /// まだ通知の一覧に残っているときだけ、音なしで差し替える。
    fn update_backup(&self, xml: &str) -> anyhow::Result<()>;
    fn dismiss_backup(&self) -> anyhow::Result<()>;
}
pub fn apply_decision(
    decision: &NoticeDecision,
    toaster: &dyn ServerAlertToaster,
    store: &NoticeStore,
    log: &mut dyn FnMut(String),
) {
    let result = match &decision.action {
        NoticeAction::Nothing => Ok(()),
        NoticeAction::Dismiss => toaster.dismiss_backup(),
        NoticeAction::Show { alerts, sound } => {
            toaster.show_backup(&toast_xml(alerts, *sound), *sound)
        }
        NoticeAction::Update { alerts } => toaster.update_backup(&toast_xml(alerts, false)),
    };
    if result.is_err() {
        log(crate::telemetry::line(
            "server_alert_notice_skipped",
            None,
            None,
            Some("toast"),
        ));
        return;
    }
    if let Err(e) = store.save(&decision.next) {
        log(crate::telemetry::line(
            "server_alert_notice_state_unwritable",
            None,
            None,
            Some(crate::telemetry::error_kind(&e)),
        ));
    }
}

#[derive(Debug, Deserialize)]
struct ResponseDto {
    status: String,
    #[serde(default)]
    alerts: Vec<AlertDto>,
}
#[derive(Debug, Deserialize)]
struct AlertDto {
    alert_id: i64,
    domain: String,
    kind: String,
    since: DateTime<Utc>,
    last_success_at: Option<DateTime<Utc>>,
    trial_standing: Option<String>,
}
pub fn parse_reply(reply: &Reply) -> ServerAlertResult {
    if reply.status != 200 {
        return ServerAlertResult::Unreachable;
    }
    let Ok(dto) = serde_json::from_str::<ResponseDto>(&reply.body) else {
        return ServerAlertResult::Unreachable;
    };
    match dto.status.as_str() {
        "pending" => ServerAlertResult::Pending,
        "ready" => ServerAlertResult::Ready(
            dto.alerts
                .into_iter()
                .map(|a| ServerAlert {
                    alert_id: a.alert_id,
                    domain: a.domain,
                    kind: a.kind,
                    since: a.since,
                    last_success_at: a.last_success_at,
                    trial_standing: a.trial_standing,
                })
                .collect(),
        ),
        _ => ServerAlertResult::Unreachable,
    }
}

pub trait ServerAlertQuery: std::fmt::Debug + Send + Sync {
    fn fetch(&self, device_id: &str) -> ServerAlertResult;
}
struct Inner {
    query: Arc<dyn ServerAlertQuery>,
    toaster: Arc<dyn ServerAlertToaster>,
    store: NoticeStore,
    log: fn(String),
}
impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerAlertPollerInner")
            .finish_non_exhaustive()
    }
}
#[derive(Debug)]
pub struct ServerAlertPoller {
    inner: Arc<Inner>,
    running: Option<JoinHandle<()>>,
}
impl ServerAlertPoller {
    pub fn new(
        query: Arc<dyn ServerAlertQuery>,
        toaster: Arc<dyn ServerAlertToaster>,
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
    pub fn poll(&mut self, device_id: &str) {
        if self.running.as_ref().is_some_and(|h| !h.is_finished()) {
            return;
        }
        let inner = Arc::clone(&self.inner);
        let id = device_id.to_owned();
        self.running = std::thread::Builder::new()
            .name("server-alert-poller".into())
            .spawn(move || {
                let d = decide(&inner.store.load(), &inner.query.fetch(&id));
                apply_decision(&d, &*inner.toaster, &inner.store, &mut |line| {
                    (inner.log)(line)
                });
            })
            .ok();
    }
    #[cfg(test)]
    pub(crate) fn wait(&mut self) {
        if let Some(h) = self.running.take() {
            let _ = h.join();
        }
    }
}
#[cfg(test)]
impl Drop for ServerAlertPoller {
    fn drop(&mut self) {
        self.wait();
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn item(id: i64, kind: &str, last_success_at: Option<&str>) -> ServerAlert {
        ServerAlert {
            alert_id: id,
            domain: "backup".into(),
            kind: kind.into(),
            since: "2026-12-08T17:00:00Z".parse().unwrap(),
            last_success_at: last_success_at.map(|s| s.parse().unwrap()),
            trial_standing: None,
        }
    }

    fn ready(alerts: Vec<ServerAlert>) -> ServerAlertResult {
        ServerAlertResult::Ready(alerts)
    }
    fn fixture(name: &str) -> ServerAlertResult {
        let body = match name {
            "chosen-unavailable" => include_str!(
                "../../server/tests/fixtures/server-alerts/ch39-chosen-unavailable.json"
            ),
            "stale-never" => {
                include_str!("../../server/tests/fixtures/server-alerts/ch39-stale-never.json")
            }
            "stale" => include_str!("../../server/tests/fixtures/server-alerts/ch39-stale.json"),
            "unknown" => {
                include_str!("../../server/tests/fixtures/server-alerts/ch39-unknown.json")
            }
            "unreadable" => {
                include_str!("../../server/tests/fixtures/server-alerts/ch39-unreadable.json")
            }
            _ => panic!("unknown fixture: {name}"),
        };
        parse_reply(&Reply {
            status: 200,
            body: body.to_owned(),
            headers: Default::default(),
        })
    }
    fn fixture_alert(name: &str) -> ServerAlert {
        match fixture(name) {
            ServerAlertResult::Ready(mut alerts) => alerts.remove(0),
            result => panic!("fixture was not ready: {result:?}"),
        }
    }
    fn sound(action: &NoticeAction) -> Option<bool> {
        match action {
            NoticeAction::Show { sound, .. } => Some(*sound),
            _ => None,
        }
    }
    fn shown(action: &NoticeAction) -> &[ServerAlert] {
        match action {
            NoticeAction::Show { alerts, .. } => alerts,
            _ => &[],
        }
    }
    fn state(id: i64, kind: AlertKind) -> NoticeState {
        NoticeState {
            sounded: [(id, kind)].into_iter().collect(),
            shown: true,
            trial_standing: None,
        }
    }

    // Scenario: 新しいサーバの異常で音つきの通知が 1 通出る
    #[test]
    fn ch39_notice_new_alert_sounds_once() {
        let d = decide(
            &NoticeState::default(),
            &ready(vec![fixture_alert("stale")]),
        );
        assert_eq!(sound(&d.action), Some(true));
        assert_eq!(shown(&d.action).len(), 1);
    }
    // Scenario: 続くサーバの異常では音を鳴らさずに通知が残る
    #[test]
    fn ch39_notice_same_alert_is_silent() {
        let d = decide(
            &state(1, AlertKind::Stale),
            &ready(vec![item(1, "backup_stale", None)]),
        );
        assert_eq!(sound(&d.action), Some(false));
    }
    // Scenario: 種類が重くなるとサーバの異常の通知がもう 1 回鳴る
    #[test]
    fn ch39_notice_heavier_kind_sounds_again() {
        let d = decide(
            &state(1, AlertKind::ChosenUnavailable),
            &ready(vec![item(1, "backup_stale", None)]),
        );
        assert_eq!(sound(&d.action), Some(true));
    }
    // Scenario: 種類が軽くなるとサーバの異常の通知は音を鳴らさずに差し替わる
    #[test]
    fn ch39_notice_lighter_kind_is_silent() {
        let d = decide(
            &state(1, AlertKind::Stale),
            &ready(vec![item(1, "backup_chosen_unavailable", None)]),
        );
        assert_eq!(sound(&d.action), Some(false));
    }
    // Scenario: 軽くなった後にまた重くなっても、鳴らした種類より重くなければ鳴らない
    #[test]
    fn ch39_notice_return_to_sounded_kind_is_silent() {
        let s = decide(
            &state(1, AlertKind::Stale),
            &ready(vec![item(1, "backup_chosen_unavailable", None)]),
        )
        .next;
        let d = decide(&s, &ready(vec![item(1, "backup_stale", None)]));
        assert_eq!(sound(&d.action), Some(false));
    }
    // Scenario: サーバの異常が直ると通知が黙って消える
    #[test]
    fn ch39_notice_recovery_dismisses() {
        assert_eq!(
            decide(&state(1, AlertKind::Stale), &ready(vec![])).action,
            NoticeAction::Dismiss
        );
    }
    // Scenario: サーバに届かない間はサーバの異常の通知が変わらない
    #[test]
    fn ch39_notice_unreachable_is_nothing() {
        let s = state(1, AlertKind::Stale);
        assert_eq!(
            decide(&s, &ServerAlertResult::Unreachable).action,
            NoticeAction::Nothing
        );
    }
    // Scenario: 判定を待っている間はサーバの異常の通知が変わらない
    #[test]
    fn ch39_notice_pending_is_nothing() {
        let s = state(1, AlertKind::Stale);
        assert_eq!(
            decide(&s, &ServerAlertResult::Pending).action,
            NoticeAction::Nothing
        );
    }
    // Scenario: 原本の食い違いを、携帯と PC の通知で 1 回鳴らして知らせる
    #[test]
    fn originals_notice_sounds_once_per_alert() {
        let mut lost = item(7, "originals_mismatch", None);
        lost.domain = "originals".into();
        let first = decide(&NoticeState::default(), &ready(vec![lost.clone()]));
        assert_eq!(sound(&first.action), Some(true));
        let again = decide(&first.next, &ready(vec![lost.clone()]));
        assert_eq!(sound(&again.action), Some(false));
        // 新しく増えた食い違いは別の識別子で届き、もう一度鳴る
        lost.alert_id = 8;
        assert_eq!(
            sound(&decide(&again.next, &ready(vec![lost.clone()])).action),
            Some(true)
        );
        assert!(toast_xml(&[lost.clone()], true).contains("「原本の確かめ」に一覧があります"));
        // 領域の違う 1 件は飛ばす
        lost.domain = "backup".into();
        assert_eq!(
            decide(&NoticeState::default(), &ready(vec![lost])).action,
            NoticeAction::Nothing
        );
        for (kind, words) in [
            ("originals_unreadable", "ドライブが、PC につながっているか"),
            ("originals_check_stale", "まだ一度も確かめ終えていません"),
        ] {
            let mut alert = item(9, kind, None);
            alert.domain = "originals_check".into();
            let shown = decide(&NoticeState::default(), &ready(vec![alert.clone()]));
            assert_eq!(sound(&shown.action), Some(true));
            assert!(body(&alert).contains(words));
        }
    }
    // Scenario: 知らない種類の 1 件は飛ばす
    #[test]
    fn ch39_notice_unknown_alert_is_ignored() {
        let result = fixture("unknown");
        assert_eq!(
            decide(&NoticeState::default(), &result).action,
            NoticeAction::Nothing
        );
    }

    #[test]
    fn ch39_notice_unknown_alert_does_not_forget_sounded_alert() {
        let previous = state(105, AlertKind::Stale);
        let unknown = fixture("unknown");
        let after_unknown = decide(&previous, &unknown).next;
        let returned = decide(
            &after_unknown,
            &ready(vec![item(105, "backup_stale", None)]),
        );
        assert_eq!(sound(&returned.action), Some(false));
        assert_eq!(returned.next.sounded, previous.sounded);
    }
    // Scenario: 一度も取れていなければ文面にそう出る
    #[test]
    fn ch39_notice_never_succeeded_has_never_text() {
        let b = body(&fixture_alert("stale-never"));
        assert!(b.contains("まだ一度も取れていません"));
    }
    // Scenario: サーバの異常の通知に記録の値と置き場の場所が載らない
    #[test]
    fn ch39_notice_text_has_no_private_backup_details() {
        let b = body(&fixture_alert("chosen-unavailable"));
        assert!(!b.contains("C:\\"));
        assert!(!b.contains("record"));
    }
    // Scenario: 起動し直しても同じサーバの異常では鳴らない
    #[test]
    fn ch39_notice_store_survives_restart() {
        let dir = tempfile::tempdir().unwrap();
        let store = NoticeStore::new(dir.path());
        store.save(&state(1, AlertKind::Stale)).unwrap();
        let d = decide(&store.load(), &ready(vec![item(1, "backup_stale", None)]));
        assert_eq!(sound(&d.action), Some(false));
    }
    // Scenario: 同じサーバの異常でも端末ごとに 1 回鳴る
    #[test]
    fn ch39_notice_state_is_device_local() {
        let a = decide(
            &NoticeState::default(),
            &ready(vec![item(1, "backup_stale", None)]),
        );
        let b = decide(
            &NoticeState::default(),
            &ready(vec![item(1, "backup_stale", None)]),
        );
        assert_eq!(sound(&a.action), Some(true));
        assert_eq!(sound(&b.action), Some(true));
    }
    // Scenario: 選んだ置き場に届かない通知は選んだ置き場の時刻と既定の置き場のことを出す
    #[test]
    fn ch39_notice_chosen_unavailable_text() {
        // 材料の last_success_at は 2026-12-08T17:00:00Z。端末の時刻帯の `M/D HH:mm`（spec。ゼロで詰めない）
        let alert = fixture_alert("chosen-unavailable");
        let tokyo = chrono::FixedOffset::east_opt(9 * 3600).unwrap();
        assert_eq!(
            body_in(&alert, &tokyo),
            "選んだ置き場に最後に取れたのは 12/9 02:00 です。いまは既定の置き場にだけ取っています"
        );
        assert_eq!(
            body_in(&alert, &Utc),
            "選んだ置き場に最後に取れたのは 12/8 17:00 です。いまは既定の置き場にだけ取っています"
        );
    }
    // Scenario: 状態を読めない通知は時刻を出さない
    #[test]
    fn ch39_notice_unreadable_text() {
        assert_eq!(
            body(&fixture_alert("unreadable")),
            "サーバのバックアップの設定か状態の記録を確かめてください"
        );
    }
    // Scenario: 取れていないから状態を読めないに変わっても鳴らない
    #[test]
    fn ch39_notice_stale_to_unreadable_is_silent() {
        let d = decide(
            &state(104, AlertKind::Stale),
            &ready(vec![fixture_alert("unreadable")]),
        );
        assert_eq!(sound(&d.action), Some(false));
    }
    // Scenario: 選んだ置き場に届かないから状態を読めないに変わるともう 1 回鳴る
    #[test]
    fn ch39_notice_chosen_to_unreadable_sounds() {
        let d = decide(
            &state(104, AlertKind::ChosenUnavailable),
            &ready(vec![fixture_alert("unreadable")]),
        );
        assert_eq!(sound(&d.action), Some(true));
    }
    // Scenario: 前の版のサーバで一覧が読めなくても通知は変わらない
    #[test]
    fn ch39_notice_old_server_is_unchanged() {
        let s = state(1, AlertKind::Stale);
        let reply = Reply {
            status: 404,
            body: String::new(),
            headers: Default::default(),
        };
        assert_eq!(decide(&s, &parse_reply(&reply)).next, s);
    }
    // Scenario: 出せなかったサーバの異常の通知は次の契機で音つきで出る
    #[test]
    fn ch39_notice_failed_delivery_does_not_advance_state() {
        #[derive(Debug)]
        struct FailingToaster;
        impl ServerAlertToaster for FailingToaster {
            fn show_backup(&self, _: &str, _: bool) -> anyhow::Result<()> {
                anyhow::bail!("toast unavailable")
            }
            fn update_backup(&self, _: &str) -> anyhow::Result<()> {
                anyhow::bail!("toast unavailable")
            }
            fn dismiss_backup(&self) -> anyhow::Result<()> {
                anyhow::bail!("toast unavailable")
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let store = NoticeStore::new(dir.path());
        let d = decide(
            &NoticeState::default(),
            &ready(vec![item(1, "backup_stale", None)]),
        );
        let mut logs = Vec::new();
        apply_decision(&d, &FailingToaster, &store, &mut |line| logs.push(line));
        assert!(store.load().sounded.is_empty());
        assert_eq!(
            sound(&decide(&store.load(), &ready(vec![item(1, "backup_stale", None)])).action),
            Some(true)
        );
        assert_eq!(logs.len(), 1);
    }

    #[test]
    fn ch39_notice_save_failure_is_logged_without_private_error() {
        #[derive(Debug)]
        struct WorkingToaster;
        impl ServerAlertToaster for WorkingToaster {
            fn show_backup(&self, _: &str, _: bool) -> anyhow::Result<()> {
                Ok(())
            }
            fn update_backup(&self, _: &str) -> anyhow::Result<()> {
                Ok(())
            }
            fn dismiss_backup(&self) -> anyhow::Result<()> {
                Ok(())
            }
        }

        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("server-alert-notice.json")).unwrap();
        let store = NoticeStore::new(dir.path());
        let d = decide(
            &NoticeState::default(),
            &ready(vec![item(1, "backup_stale", None)]),
        );
        let mut logs = Vec::new();
        apply_decision(&d, &WorkingToaster, &store, &mut |line| logs.push(line));
        assert_eq!(logs.len(), 1);
        assert!(logs[0].contains("kind=server_alert_notice_state_unwritable"));
        assert!(!logs[0].contains("server-alert-notice.json"));
    }

    #[test]
    fn ch39_notice_title_uses_heaviest_alert() {
        let xml = toast_xml(
            &[
                item(1, "backup_chosen_unavailable", None),
                item(2, "backup_stale", None),
            ],
            true,
        );
        assert!(xml.contains(&format!("<text>{TITLE_STALE}</text>")));
    }

    #[test]
    fn ch39_notice_fixture_is_readable_without_copying_shape() {
        assert!(matches!(fixture("stale"), ServerAlertResult::Ready(_)));
    }

    // Scenario: 切ってから 7 日を超えると、PC にも通知が 1 回出る
    #[test]
    fn ch45_notice_offsite_off_long_sounds_once() {
        let mut short = item(1, "offsite_off", None);
        short.domain = "offsite".into();
        let before = decide(&NoticeState::default(), &ready(vec![short]));
        assert_eq!(before.action, NoticeAction::Nothing);
        let mut long = item(1, "offsite_off_long", None);
        long.domain = "offsite".into();
        let after = decide(&before.next, &ready(vec![long]));
        assert_eq!(sound(&after.action), Some(true));
        assert_eq!(
            title(&item(1, "offsite_off_long", None)),
            "拠点外へのバックアップを切っています"
        );
    }

    // Scenario: PC の収集アプリが止まっていれば、見張りが切っていることを 7 日を超えてから知らせる
    #[test]
    fn ch45_notice_backup_off_long_sounds_after_short_kind_was_ignored() {
        let before = decide(
            &NoticeState::default(),
            &ready(vec![item(1, "backup_off", None)]),
        );
        assert_eq!(before.action, NoticeAction::Nothing);
        let after = decide(&before.next, &ready(vec![item(1, "backup_off_long", None)]));
        assert_eq!(sound(&after.action), Some(true));
        assert_eq!(
            title(&item(1, "backup_off_long", None)),
            "拠点内のバックアップを切っています"
        );
    }

    // Scenario: 拠点外へ送る写しが無いことは、通知に出さない
    #[test]
    fn ch45_notice_offsite_no_source_is_ignored() {
        let d = decide(
            &NoticeState::default(),
            &ready(vec![item(1, "offsite_no_source", None)]),
        );
        assert_eq!(d.action, NoticeAction::Nothing);
        assert!(d.next.sounded.is_empty());
    }

    // Scenario: 試す時期になると、PC に通知が 1 回出る
    #[test]
    fn restore_trial_notice_is_shown_once_and_not_brought_back() {
        let mut trial = item(7, "restore_trial_due", None);
        trial.domain = "restore_trial".into();
        let first = decide(&NoticeState::default(), &ready(vec![trial.clone()]));
        assert_eq!(sound(&first.action), Some(true));
        let again = decide(&first.next, &ready(vec![trial.clone()]));
        assert_eq!(again.action, NoticeAction::Nothing);
        assert_eq!(again.next, first.next);
        assert_eq!(
            decide(&again.next, &ready(vec![])).action,
            NoticeAction::Dismiss
        );
        // ほかの異常が直ったら、試す時期の知らせだけに黙って差し替える
        let stale = item(8, "backup_stale", None);
        let both = decide(
            &NoticeState::default(),
            &ready(vec![trial.clone(), stale.clone()]),
        );
        let left = decide(&both.next, &ready(vec![trial.clone()]));
        assert_eq!(sound(&left.action), Some(false));
        assert_eq!(
            decide(&left.next, &ready(vec![trial.clone()])).action,
            NoticeAction::Nothing
        );
        assert!(toast_xml(&[trial.clone(), stale], true).contains(
            "バックアップから戻せるか、試す時期です（まだ一度も試していません。設定のバックアップから試せます）"
        ));
        assert!(toast_xml(&[trial], true)
            .contains("<text>まだ一度も試していません。設定のバックアップから試せます</text>"));
    }

    // Scenario: 試して戻せなければ、携帯と PC の通知の文も「まだ戻せていません」になる
    #[test]
    fn restore_trial_notice_follows_the_reason_without_coming_back() {
        let trial = |standing: Option<&str>| {
            let mut alert = item(7, "restore_trial_due", None);
            alert.domain = "restore_trial".into();
            alert.trial_standing = standing.map(Into::into);
            alert
        };
        for (standing, text) in [
            (None, "まだ一度も試していません"),
            (Some("never"), "まだ一度も試していません"),
            (Some("failed"), "まだ戻せていません"),
            (
                Some("replaced"),
                "保管先か鍵を替えてから、まだ試していません",
            ),
            // 知らない訳でも、試す時期であることは出す
            (Some("later"), "まだ一度も試していません"),
        ] {
            assert_eq!(
                body(&trial(standing)),
                format!("{text}。設定のバックアップから試せます")
            );
        }
        let first = decide(&NoticeState::default(), &ready(vec![trial(Some("never"))]));
        let failed = trial(Some("failed"));
        let changed = decide(&first.next, &ready(vec![failed.clone()]));
        assert_eq!(
            changed.action,
            NoticeAction::Update {
                alerts: vec![failed.clone()]
            }
        );
        assert_eq!(
            decide(&changed.next, &ready(vec![failed])).action,
            NoticeAction::Nothing,
            "合わせるのは変わった 1 回だけ"
        );
        // 保管先を替えた後の促しは別の知らせ（番号が違う）として届き、また 1 回鳴る
        let mut replaced = trial(Some("replaced"));
        replaced.alert_id = 9;
        assert_eq!(
            sound(&decide(&changed.next, &ready(vec![replaced])).action),
            Some(true)
        );
        // 前の版の覚えも読める
        let mut old = serde_json::to_value(&first.next).unwrap();
        old.as_object_mut().unwrap().remove("trial_standing");
        let old: NoticeState = serde_json::from_value(old).unwrap();
        assert_eq!(old.sounded, first.next.sounded);
        assert_eq!(old.trial_standing, None);
    }

    #[test]
    fn restore_trial_standing_is_read_from_the_reply() {
        let reply = Reply {
            status: 200,
            body: r#"{"status":"ready","alerts":[{"alert_id":7,"domain":"restore_trial","kind":"restore_trial_due","since":"2026-12-08T17:00:00Z","last_success_at":null,"trial_standing":"failed"}]}"#.into(),
            headers: BTreeMap::new(),
        };
        let ServerAlertResult::Ready(alerts) = parse_reply(&reply) else {
            panic!("読めない");
        };
        assert_eq!(alerts[0].trial_standing.as_deref(), Some("failed"));
    }
}
