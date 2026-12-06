// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 送らずに残している大きな記録の知らせ方（CH34 / design D7（仮）・D8）。OS に依らない。
//!
//! 送り手まで進んだ送信の契機ごとにログ `send_too_large_held` を 1 行（件数・合計のバイト数・理由の種別。記録の中身は載せない）。
//! 送り先が無効・系統の不一致で送り手まで進まない契機では出さない（design D7（仮）・review/code.md R22）。
//! 通知は、**まだ知らせていない行**に送らない印が付いたときだけ 1 回。送らない印はメモリだけなので、
//! 知らせた行の識別子を状態のファイル `too-large-notice.json` に覚える（起動し直しても出し直さない）。
//! もう未送信に無い行の識別子は忘れる。OS の口は `toast.rs`（札 `too-large`。ほかの札の通知を置き換えない）。
//!
//! **収集は止めない**: 通知を出せない・覚えを読めない・書けない、のどれもログに種別だけ残して続ける。
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::fsutil;
use crate::sender::Withheld;
use crate::telemetry;

const TITLE: &str = "送れない大きな記録があります";

/// 札 `too-large` の通知の口（`toast.rs` が実装する）。
pub trait TooLargeToaster: std::fmt::Debug + Send + Sync {
    /// 出す（前に出した `too-large` の通知があれば置き換える）。
    fn show_too_large(&self, xml: &str) -> anyhow::Result<()>;
}

/// 文言（件数だけ。記録の中身を載せない）。
pub fn message(count: usize) -> String {
    format!("{count} 件の記録が大きすぎて送れません。PC に残しています。")
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// トーストの XML。**押しても画面を開かない**。
pub fn toast_xml(count: usize) -> String {
    format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        escape_xml(TITLE),
        escape_xml(&message(count)),
    )
}

/// 知らせた行の識別子の覚え（`too-large-notice.json`）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeState {
    pub notified: BTreeSet<uuid::Uuid>,
}

/// 覚えの置き場（`outage_notice::NoticeStore` と同じ書き方）。
#[derive(Debug, Clone)]
pub struct NoticeStore {
    path: PathBuf,
}

impl NoticeStore {
    pub fn new(state_dir: &std::path::Path) -> Self {
        Self {
            path: state_dir.join("too-large-notice.json"),
        }
    }

    /// 無いときは空。読めない・壊れているときは `Err`（呼び出し側が種別だけ残して空として続ける）。
    pub fn load(&self) -> anyhow::Result<NoticeState> {
        match std::fs::read_to_string(&self.path) {
            Ok(s) => serde_json::from_str(&s).context("覚えを読めない"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(NoticeState::default()),
            Err(e) => Err(anyhow::Error::new(e).context("覚えを読めない")),
        }
    }

    pub fn save(&self, state: &NoticeState) -> anyhow::Result<()> {
        let bytes = serde_json::to_vec(state).context("覚えを直列化できない")?;
        fsutil::atomic_write(&self.path, &bytes)
    }
}

/// 決めたこと。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// 通知を出すなら、送らない印の付いた行の件数
    pub notify: Option<usize>,
    /// 次に覚える識別子
    pub next: BTreeSet<uuid::Uuid>,
}

/// 決め方。まだ知らせていない行に印が付いたときだけ通知を出す。
/// 次の覚えは、知らせた行と今印の付いた行のうち、まだ未送信にあるもの。
/// 起動し直した直後は印が空でも覚えは残る（未送信にある限り忘れない）。
pub fn decide(
    known: &BTreeSet<uuid::Uuid>,
    held: &Withheld,
    pending: &BTreeSet<uuid::Uuid>,
) -> Decision {
    let fresh = held.ids.iter().any(|id| !known.contains(id));
    let next = known
        .iter()
        .copied()
        .filter(|id| pending.contains(id))
        .chain(held.ids.iter().copied())
        .collect();
    Decision {
        notify: fresh.then_some(held.count),
        next,
    }
}

/// ログの理由の種別。
fn reason_kind(held: &Withheld) -> &'static str {
    match held.over_limit {
        0 => "413",
        n if n == held.count => "over_limit",
        _ => "mixed",
    }
}

/// ログ `send_too_large_held` の 1 行（件数・合計のバイト数・理由の種別だけ。記録の中身は載せない）。
pub fn held_line(held: &Withheld) -> String {
    held_line_of("send_too_large_held", held)
}

/// 生存信号の送る係が送らない行のログの 1 行（review/code.md R9）。記録ではないので通知は出さず、ログだけに残す
pub fn heartbeat_held_line(held: &Withheld) -> String {
    held_line_of("heartbeat_too_large_held", held)
}

fn held_line_of(kind: &str, held: &Withheld) -> String {
    format!(
        "{} bytes={}",
        telemetry::line(kind, Some(held.count), None, Some(reason_kind(held)),),
        held.bytes
    )
}

/// 送る契機ごとに 1 回呼ぶ知らせ係。
#[derive(Debug)]
pub struct TooLargeNotice {
    toaster: Arc<dyn TooLargeToaster>,
    store: NoticeStore,
    /// 覚えを書けなかったときのための、この起動の間だけの控え（書けないたびに出し直さない）
    session: Mutex<BTreeSet<uuid::Uuid>>,
    /// 前の契機で出せなかった種別。同じ種別が続く間はログに出さない
    failing: Mutex<Option<&'static str>>,
    /// 前の契機で、覚え（ファイルとメモリ）が空で送らない行も無かった。空のファイルを変えるのはこの係だけなので、
    /// 送らない行が現れるまでファイルを読み直さない（送らない行の無い PC で毎回読まない。review/code.md R28）
    quiet: std::sync::atomic::AtomicBool,
}

impl TooLargeNotice {
    pub fn new(toaster: Arc<dyn TooLargeToaster>, state_dir: &std::path::Path) -> Self {
        Self {
            toaster,
            store: NoticeStore::new(state_dir),
            session: Mutex::new(BTreeSet::new()),
            failing: Mutex::new(None),
            quiet: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// 1 つの契機の送信の後に呼ぶ。`held` は送る係が見ている送らない行、`pending` は未送信の識別子
    /// （覚えがある契機でだけ呼ぶ。未送信を全部なめるので）。
    pub fn after_send(
        &self,
        held: &Withheld,
        pending: impl FnOnce() -> BTreeSet<uuid::Uuid>,
        log: &mut dyn FnMut(String),
    ) {
        if held.count > 0 {
            log(held_line(held));
        }
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        if held.count == 0 && session.is_empty() && self.quiet.load(Ordering::Relaxed) {
            return;
        }
        // ファイルに書いてある覚え（読めなければ None）。変わらない契機では書き直さない（review/code.md R10）
        let stored = match self.store.load() {
            Ok(state) => Some(state.notified),
            Err(e) => {
                log(telemetry::line(
                    "too_large_notice_state_unreadable",
                    None,
                    None,
                    Some(telemetry::error_kind(&e)),
                ));
                None
            }
        };
        let mut known = stored.clone().unwrap_or_default();
        known.extend(session.iter().copied());
        let quiet = known.is_empty() && held.count == 0;
        self.quiet.store(quiet, Ordering::Relaxed);
        if quiet {
            return;
        }
        let pending = if known.is_empty() {
            BTreeSet::new()
        } else {
            pending()
        };
        let decision = decide(&known, held, &pending);
        let mut failure = None;
        if let Some(count) = decision.notify {
            if let Err(e) = self.toaster.show_too_large(&toast_xml(count)) {
                failure = Some(telemetry::error_kind(&e));
            }
        }
        {
            let mut failing = self.failing.lock().unwrap_or_else(PoisonError::into_inner);
            if failure.is_some() && *failing != failure {
                log(telemetry::line(
                    "too_large_notice_skipped",
                    None,
                    None,
                    failure,
                ));
            }
            *failing = failure;
        }
        if failure.is_some() {
            // 出せなかったときは覚えを進めない（出せるようになったら出す）。忘れる分だけ進める
            let kept: BTreeSet<_> = known.intersection(&decision.next).copied().collect();
            self.remember(&kept, stored.as_ref(), &mut session, log);
            return;
        }
        self.remember(&decision.next, stored.as_ref(), &mut session, log);
    }

    /// 覚えを `next` にする。ファイルの中身（`stored`）が既に `next` と同じなら書かない
    fn remember(
        &self,
        next: &BTreeSet<uuid::Uuid>,
        stored: Option<&BTreeSet<uuid::Uuid>>,
        session: &mut BTreeSet<uuid::Uuid>,
        log: &mut dyn FnMut(String),
    ) {
        session.clone_from(next);
        if stored == Some(next) {
            return;
        }
        let state = NoticeState {
            notified: next.clone(),
        };
        if let Err(e) = self.store.save(&state) {
            log(telemetry::line(
                "too_large_notice_state_unwritable",
                None,
                None,
                Some(telemetry::error_kind(&e)),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[derive(Debug, Default)]
    struct Fake {
        /// 札ごとの控え
        log: Mutex<Vec<(&'static str, String)>>,
        fail: std::sync::atomic::AtomicBool,
    }

    impl Fake {
        fn shown(&self, tag: &str) -> Vec<String> {
            self.log
                .lock()
                .unwrap()
                .iter()
                .filter(|(t, _)| *t == tag)
                .map(|(_, x)| x.clone())
                .collect()
        }
    }

    impl TooLargeToaster for Fake {
        fn show_too_large(&self, xml: &str) -> anyhow::Result<()> {
            if self.fail.load(std::sync::atomic::Ordering::Relaxed) {
                anyhow::bail!("unreachable: 出せない");
            }
            self.log
                .lock()
                .unwrap()
                .push(("too-large", xml.to_string()));
            Ok(())
        }
    }

    impl crate::outage_notice::Toaster for Fake {
        fn show(&self, xml: &str, _sound: bool) -> anyhow::Result<()> {
            self.log.lock().unwrap().push(("outage", xml.to_string()));
            Ok(())
        }
        fn dismiss(&self) -> anyhow::Result<()> {
            Ok(())
        }
    }

    fn id(n: u128) -> uuid::Uuid {
        uuid::Uuid::from_u128(n)
    }

    fn held(ids: &[u128]) -> Withheld {
        Withheld {
            count: ids.len(),
            bytes: ids.len() * 3_000_000,
            over_limit: ids.len(),
            ids: ids.iter().map(|n| id(*n)).collect(),
        }
    }

    fn pending(ids: &[u128]) -> BTreeSet<uuid::Uuid> {
        ids.iter().map(|n| id(*n)).collect()
    }

    struct Rig {
        dir: tempfile::TempDir,
        fake: Arc<Fake>,
        notice: TooLargeNotice,
        logs: Vec<String>,
    }

    impl Rig {
        fn new() -> Self {
            let dir = tempfile::TempDir::new().unwrap();
            let fake = Arc::new(Fake::default());
            let notice = TooLargeNotice::new(fake.clone(), dir.path());
            Self {
                dir,
                fake,
                notice,
                logs: Vec::new(),
            }
        }

        /// 起動し直し（覚えのファイルを残したまま作り直す）。
        fn restart(&mut self) {
            self.notice = TooLargeNotice::new(self.fake.clone(), self.dir.path());
        }

        fn trigger(&mut self, held_ids: &[u128], pending_ids: &[u128]) {
            let logs = &mut self.logs;
            self.notice
                .after_send(&held(held_ids), || pending(pending_ids), &mut |l| {
                    logs.push(l)
                });
        }

        fn remembered(&self) -> BTreeSet<uuid::Uuid> {
            NoticeStore::new(self.dir.path()).load().unwrap().notified
        }
    }

    // Scenario: 送らない記録ができると、件数を示す通知が 1 回出る
    #[test]
    fn ch34_notice_first_held_row_shows_one_notice_with_the_count() {
        let mut r = Rig::new();
        r.trigger(&[], &[]);
        assert!(r.fake.shown("too-large").is_empty());
        r.trigger(&[1], &[1, 2]);
        let shown = r.fake.shown("too-large");
        assert_eq!(shown.len(), 1);
        assert!(
            shown[0].contains("1 件の記録が大きすぎて送れません。PC に残しています。"),
            "{}",
            shown[0]
        );
        assert!(shown[0].contains("送れない大きな記録があります"));
    }

    // Scenario: 同じ記録だけに送らない印が付いている間は、通知を出し直さない
    #[test]
    fn ch34_notice_same_row_does_not_notify_again() {
        let mut r = Rig::new();
        r.trigger(&[1], &[1]);
        r.trigger(&[1], &[1]);
        r.trigger(&[1], &[1]);
        assert_eq!(r.fake.shown("too-large").len(), 1);
        // 新しい行に印が付けば、件数つきでもう 1 回出る
        r.trigger(&[1, 2], &[1, 2]);
        let shown = r.fake.shown("too-large");
        assert_eq!(shown.len(), 2);
        assert!(shown[1].contains("2 件の記録が大きすぎて"));
    }

    // Scenario: 起動し直しても、同じ記録で通知を出し直さない
    #[test]
    fn ch34_notice_restart_keeps_the_memory() {
        let mut r = Rig::new();
        r.trigger(&[1], &[1]);
        r.restart();
        // 起動し直した直後は印が空。覚えは未送信にある限り残る
        r.trigger(&[], &[1]);
        assert_eq!(r.remembered(), pending(&[1]).into_iter().collect());
        // 同じ行にまた印が付いても出さない
        r.trigger(&[1], &[1]);
        assert_eq!(r.fake.shown("too-large").len(), 1);
    }

    /// 覚えが変わらない契機では、覚えのファイルを書き直さない（review/code.md R10）。
    /// 同じ中身を別の書き方で置いておき、契機の後もその書き方のまま残ることで見る
    #[test]
    fn ch34_notice_unchanged_memory_is_not_rewritten() {
        let mut r = Rig::new();
        r.trigger(&[1], &[1]);
        let path = r.dir.path().join("too-large-notice.json");
        let written = std::fs::read_to_string(&path).unwrap();
        let spaced = written.replace(':', " : ");
        assert_ne!(spaced, written);
        std::fs::write(&path, &spaced).unwrap();
        r.trigger(&[1], &[1]);
        r.trigger(&[1], &[1]);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            spaced,
            "書き直した"
        );
        // 変われば書く
        r.trigger(&[1, 2], &[1, 2]);
        assert_eq!(r.remembered(), pending(&[1, 2]));
    }

    // Scenario: 送らない記録を知らせる通知は、ほかの通知を置き換えない
    #[test]
    fn ch34_notice_uses_its_own_tag() {
        use crate::outage_notice::Toaster as _;
        let mut r = Rig::new();
        r.fake.show("<toast/>", true).unwrap();
        r.trigger(&[1], &[1]);
        let tags: Vec<&str> = r.fake.log.lock().unwrap().iter().map(|(t, _)| *t).collect();
        assert_eq!(tags, vec!["outage", "too-large"]);
    }

    // Scenario: 未送信から無くなった記録は、覚えから外れる
    #[test]
    fn ch34_notice_forgets_rows_that_left_the_outbox() {
        let mut r = Rig::new();
        r.trigger(&[1, 2], &[1, 2, 3]);
        assert_eq!(r.remembered().len(), 2);
        // 2 が未送信から無くなった（1 は印が外れたが未送信にある）
        r.trigger(&[], &[1, 3]);
        assert_eq!(r.remembered(), BTreeSet::from([id(1)]));
        r.trigger(&[], &[3]);
        assert!(r.remembered().is_empty());
        assert!(
            !std::fs::read_to_string(r.dir.path().join("too-large-notice.json"))
                .unwrap()
                .contains(&id(1).to_string())
        );
    }

    #[test]
    fn ch34_notice_log_has_count_bytes_and_kind_only() {
        let mut r = Rig::new();
        r.trigger(&[1], &[1]);
        let lines: Vec<&String> = r
            .logs
            .iter()
            .filter(|l| l.starts_with("kind=send_too_large_held "))
            .collect();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("count=1") && lines[0].contains("bytes=3000000"));
        assert!(lines[0].contains("error=over_limit"));
        r.trigger(&[1], &[1]);
        assert_eq!(
            r.logs
                .iter()
                .filter(|l| l.starts_with("kind=send_too_large_held "))
                .count(),
            2,
            "契機ごとに 1 行"
        );
    }

    #[test]
    fn ch34_notice_reason_kind_names_413_over_limit_and_mixed() {
        let mut w = held(&[1, 2]);
        assert_eq!(reason_kind(&w), "over_limit");
        w.over_limit = 0;
        assert_eq!(reason_kind(&w), "413");
        w.over_limit = 1;
        assert_eq!(reason_kind(&w), "mixed");
    }

    #[test]
    fn ch34_notice_failing_toaster_does_not_advance_the_memory() {
        let mut r = Rig::new();
        r.fake
            .fail
            .store(true, std::sync::atomic::Ordering::Relaxed);
        r.trigger(&[1], &[1]);
        r.trigger(&[1], &[1]);
        assert!(r.remembered().is_empty(), "出せなかった行を覚えた");
        assert_eq!(
            r.logs
                .iter()
                .filter(|l| l.starts_with("kind=too_large_notice_skipped "))
                .count(),
            1,
            "同じ種別は 1 回だけログに出す"
        );
        r.fake
            .fail
            .store(false, std::sync::atomic::Ordering::Relaxed);
        r.trigger(&[1], &[1]);
        assert_eq!(r.fake.shown("too-large").len(), 1);
    }

    /// 送らない行が無く覚えも空の間は、契機ごとに覚えのファイルを読まない（review/code.md R28）。
    /// 読めないファイルを置いても「読めない」のログが出ないことで見る。送らない行が現れたら読む
    #[test]
    fn ch34_notice_nothing_held_does_not_read_the_memory_every_round() {
        let mut r = Rig::new();
        r.trigger(&[], &[]);
        std::fs::write(r.dir.path().join("too-large-notice.json"), "{壊れた").unwrap();
        r.trigger(&[], &[]);
        r.trigger(&[], &[]);
        let unreadable = |r: &Rig| {
            r.logs
                .iter()
                .filter(|l| l.starts_with("kind=too_large_notice_state_unreadable "))
                .count()
        };
        assert_eq!(unreadable(&r), 0, "送らない行が無いのに覚えを読んだ");
        r.trigger(&[1], &[1]);
        assert_eq!(unreadable(&r), 1);
        assert_eq!(r.fake.shown("too-large").len(), 1);
        // 知らせた行が未送信から無くなれば覚えは空に戻り、また読まなくなる
        r.trigger(&[], &[]);
        assert_eq!(r.remembered(), BTreeSet::new());
        r.trigger(&[], &[]);
        std::fs::write(r.dir.path().join("too-large-notice.json"), "{壊れた").unwrap();
        r.trigger(&[], &[]);
        r.trigger(&[], &[]);
        assert_eq!(unreadable(&r), 1);
    }

    #[test]
    fn ch34_notice_unreadable_or_unwritable_memory_keeps_collecting() {
        let mut r = Rig::new();
        std::fs::write(r.dir.path().join("too-large-notice.json"), "{壊れた").unwrap();
        r.trigger(&[1], &[1]);
        assert!(r
            .logs
            .iter()
            .any(|l| l.starts_with("kind=too_large_notice_state_unreadable ")));
        assert_eq!(r.fake.shown("too-large").len(), 1);
        // 壊れた覚えは書き直される
        assert_eq!(r.remembered(), BTreeSet::from([id(1)]));
        // 置き場が書けなくても、この起動の間は出し直さない
        std::fs::remove_file(r.dir.path().join("too-large-notice.json")).unwrap();
        std::fs::create_dir(r.dir.path().join("too-large-notice.json")).unwrap();
        r.trigger(&[1], &[1]);
        r.trigger(&[1], &[1]);
        assert_eq!(r.fake.shown("too-large").len(), 1);
    }
}
