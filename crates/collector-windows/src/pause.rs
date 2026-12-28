// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 本人が決めた「止める時間」（`GET /pauses`。issue #612。取り決めは `docs/collector-contract.md`「止める時間」）。
//!
//! **PC は従うだけ**（止める・延ばす・再開するのは画面と携帯）。最後に取れた答えを置き場に残し、
//! つながらない間も・起動し直しても、それだけで止まり、終わりの時刻に再開する。
//! 止めた時間は始まりを含み終わりを含まない `[start_at, end_at)`。見方は DB の `core.pause_hits` と同じ。
use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::Context as _;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::contract::{RecordKind, WindowPayload};

/// PC のウィンドウ（`c02-window`）。
pub const WINDOW: &str = "pc_window";
/// PC のブラウザ履歴（`c02-browser-history`）。
pub const BROWSER: &str = "pc_browser";
/// サーバの時計とこれだけずれていたら本人に知らせる（ずれた分だけ、止まる時刻も本当の時刻からずれる）。
pub const CLOCK_WARN: Duration = Duration::minutes(5);

const FILE: &str = "pauses.json";

/// 止めた時間 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
}

impl Span {
    pub fn contains(&self, at: DateTime<Utc>) -> bool {
        self.start_at <= at && at < self.end_at
    }
}

#[derive(Debug, Deserialize)]
struct AnswerKind {
    kind: String,
    spans: Vec<Span>,
}

/// `GET /pauses` の答えのうち PC が使う所（知らない欄は読み飛ばす）。
#[derive(Debug, Deserialize)]
struct Answer {
    now: DateTime<Utc>,
    kinds: Vec<AnswerKind>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Stored {
    spans: BTreeMap<String, Vec<Span>>,
}

/// 新しい答えを当てた結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Applied {
    /// サーバの時計 − この PC の時計
    pub skew: Duration,
    /// 止めていたつもりの**過ぎた時間**が、止めていない事になった（画面で早めに再開されていた）なら、そのいちばん早い時刻。
    /// 履歴はさかのぼって読む
    pub browser_reopened: Option<DateTime<Utc>>,
}

/// 止める時間の控え。
#[derive(Debug)]
pub struct Pauses {
    path: std::path::PathBuf,
    stored: Stored,
    /// 控えがあるのに読めなかった
    broken: bool,
}

impl Pauses {
    /// 置き場から読む。壊れていれば無いものとして始める（最初に取れた答えで置き直す）。
    pub fn open(state_dir: &std::path::Path) -> Self {
        let path = state_dir.join(FILE);
        let (stored, broken) = match std::fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(stored) => (stored, false),
                Err(_) => (Stored::default(), true),
            },
            Err(e) => (Stored::default(), e.kind() != std::io::ErrorKind::NotFound),
        };
        Self {
            path,
            stored,
            broken,
        }
    }

    pub fn broken(&self) -> bool {
        self.broken
    }

    pub fn spans(&self, kind: &str) -> &[Span] {
        self.stored.spans.get(kind).map_or(&[], Vec::as_slice)
    }

    /// `at` を止めている時間。
    pub fn active(&self, kind: &str, at: DateTime<Utc>) -> Option<Span> {
        self.spans(kind).iter().copied().find(|s| s.contains(at))
    }

    /// `at` までに終わった停止の、いちばん後の終わり。
    pub fn last_end(&self, kind: &str, at: DateTime<Utc>) -> Option<DateTime<Utc>> {
        self.spans(kind)
            .iter()
            .map(|s| s.end_at)
            .filter(|end| *end <= at)
            .max()
    }

    /// ウィンドウの記録が止めた時間の物か（`core.pause_hits` の `c02-window` と同じ）。
    pub fn hits_window(&self, p: &WindowPayload) -> bool {
        if p.kind == RecordKind::ClockSkew {
            return false;
        }
        let parse = |s: &str| {
            DateTime::parse_from_rfc3339(s)
                .ok()
                .map(|t| t.with_timezone(&Utc))
        };
        let Some(at) = parse(&p.at) else {
            return false;
        };
        let until = p.range_end.as_deref().and_then(parse);
        self.spans(WINDOW)
            .iter()
            .any(|s| s.contains(at) && until.is_none_or(|end| end <= s.end_at))
    }

    /// 答えを当てて置き場に残す。読めない答えなら `Err`（残してある答えのまま続ける）。
    /// 2 つめは置き場に書けたか。書けなくても、このプロセスの間は新しい答えに従う。
    pub fn apply(
        &mut self,
        body: &str,
        now: DateTime<Utc>,
    ) -> anyhow::Result<(Applied, anyhow::Result<()>)> {
        let answer: Answer = serde_json::from_str(body).context("止める時間の答えを読めない")?;
        let spans: BTreeMap<String, Vec<Span>> = answer
            .kinds
            .into_iter()
            .map(|k| (k.kind, k.spans))
            .collect();
        // 2 つとも在ることを確かめる（欠けた答えで、止めている事を忘れない）
        anyhow::ensure!(
            [WINDOW, BROWSER].iter().all(|k| spans.contains_key(*k)),
            "止める時間の答えに PC の種類が無い"
        );
        let applied = Applied {
            skew: answer.now - now,
            browser_reopened: reopened(self.spans(BROWSER), &spans[BROWSER], now),
        };
        let next = Stored { spans };
        let mut saved = Ok(());
        if self.broken || next != self.stored {
            self.stored = next;
            saved = serde_json::to_vec(&self.stored)
                .map_err(anyhow::Error::from)
                .and_then(|b| crate::fsutil::atomic_write(&self.path, &b));
            self.broken = saved.is_err();
        }
        Ok((applied, saved))
    }
}

/// `old` で止めていた `now` までの時間のうち、`new` では止めていない、いちばん早い時刻。
fn reopened(old: &[Span], new: &[Span], now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let holes = old.iter().filter_map(|o| {
        let end = o.end_at.min(now);
        let mut from = o.start_at;
        let mut covers: Vec<&Span> = new.iter().collect();
        covers.sort_by_key(|s| s.start_at);
        for s in covers {
            if s.start_at <= from {
                from = from.max(s.end_at);
            }
        }
        (from < end).then_some(from)
    });
    holes.min()
}

/// 時計のずれを知らせる口。
pub trait PauseClockToaster: std::fmt::Debug + Send + Sync {
    fn show_pause_clock(&self, xml: &str) -> anyhow::Result<()>;
    fn dismiss_pause_clock(&self) -> anyhow::Result<()>;
}

/// 時計のずれの知らせ。ずれている間は 24 時間ごとに出し直し、直ったら消す。
#[derive(Debug)]
pub struct PauseClockNotice {
    toaster: Arc<dyn PauseClockToaster>,
    shown_at: Option<DateTime<Utc>>,
}

impl PauseClockNotice {
    pub fn new(toaster: Arc<dyn PauseClockToaster>) -> Self {
        Self {
            toaster,
            shown_at: None,
        }
    }

    pub fn observe(&mut self, skew: Duration, now: DateTime<Utc>) -> anyhow::Result<()> {
        if skew.abs() <= CLOCK_WARN {
            if self.shown_at.is_some() {
                self.toaster.dismiss_pause_clock()?;
                self.shown_at = None;
            }
            return Ok(());
        }
        // 時計が戻って前に出した時刻が先になったときも出し直す
        if self
            .shown_at
            .is_some_and(|at| at <= now && now - at < Duration::hours(24))
        {
            return Ok(());
        }
        let xml = crate::contract_notice::toast_xml(&format!(
            "この PC の時計が約 {} 分ずれています。止める時間も同じだけずれます。時計を合わせてください",
            skew.num_minutes().abs()
        ));
        self.toaster.show_pause_clock(&xml)?;
        self.shown_at = Some(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn t(min: i64) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2027-01-04T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
            + Duration::minutes(min)
    }

    fn body(now: i64, window: &[(i64, i64)], browser: &[(i64, i64)]) -> String {
        let spans = |v: &[(i64, i64)]| {
            v.iter()
                .map(|(s, e)| serde_json::json!({"start_at": t(*s), "end_at": t(*e)}))
                .collect::<Vec<_>>()
        };
        serde_json::json!({"now": t(now), "kinds": [
            {"kind": "location", "spans": []}, {"kind": WINDOW, "spans": spans(window)},
            {"kind": BROWSER, "spans": spans(browser)}], "open": []})
        .to_string()
    }

    fn scratch() -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix("ashiato-pause-")
            .tempdir()
            .unwrap()
    }

    /// 起動し直しても残り、始まりを含み終わりを含まない。
    #[test]
    fn pause_survives_restart_and_is_half_open() {
        let dir = scratch();
        let mut p = Pauses::open(dir.path());
        p.apply(&body(0, &[(10, 20)], &[]), t(0))
            .unwrap()
            .1
            .unwrap();
        let p = Pauses::open(dir.path());
        let ms = Duration::milliseconds(1);
        assert!(p.active(WINDOW, t(10) - ms).is_none());
        assert!(p.active(WINDOW, t(10)).is_some());
        assert!(p.active(WINDOW, t(20) - ms).is_some());
        assert!(p.active(WINDOW, t(20)).is_none());
        assert!(p.active(BROWSER, t(15)).is_none());
        assert_eq!(p.last_end(WINDOW, t(19)), None);
        assert_eq!(p.last_end(WINDOW, t(20)), Some(t(20)));
    }

    /// 読めない答え・PC の種類が欠けた答えでは、止めている事を忘れない。
    #[test]
    fn pause_unreadable_answer_keeps_the_last_one() {
        let dir = scratch();
        let mut p = Pauses::open(dir.path());
        p.apply(&body(0, &[(10, 20)], &[]), t(0))
            .unwrap()
            .1
            .unwrap();
        for bad in [
            "",
            "{}",
            r#"{"contract_version":1}"#,
            r#"{"now":"2027-01-04T00:00:00Z","kinds":[]}"#,
        ] {
            assert!(p.apply(bad, t(0)).is_err(), "{bad}");
        }
        assert!(p.active(WINDOW, t(15)).is_some());
        assert!(Pauses::open(dir.path()).active(WINDOW, t(15)).is_some());
    }

    /// 壊れた控えは、次に取れた答えが空でも置き直される。
    #[test]
    fn pause_broken_file_is_replaced() {
        let dir = scratch();
        std::fs::write(dir.path().join(FILE), b"{broken").unwrap();
        let mut p = Pauses::open(dir.path());
        assert!(p.broken());
        p.apply(&body(0, &[], &[]), t(0)).unwrap().1.unwrap();
        assert!(!Pauses::open(dir.path()).broken());
    }

    /// 置き場に書けない回でも、答えには従い、早めに再開された事を伝える（次の回は差が無く、もう伝えられない）。
    #[test]
    fn pause_write_failure_still_reports_the_reopening() {
        let dir = scratch();
        let mut p = Pauses::open(dir.path());
        p.apply(&body(0, &[], &[(10, 50)]), t(0))
            .unwrap()
            .1
            .unwrap();
        let path = dir.path().join(FILE);
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("x"), b"x").unwrap();
        let answer = body(60, &[], &[(10, 20)]);
        let (applied, saved) = p.apply(&answer, t(60)).unwrap();
        assert!(applied.browser_reopened == Some(t(20)) && saved.is_err());
        assert!(p.active(BROWSER, t(30)).is_none());
        std::fs::remove_dir_all(&path).unwrap();
        let (applied, saved) = p.apply(&answer, t(61)).unwrap();
        assert!(applied.browser_reopened.is_none() && saved.is_ok());
        assert!(Pauses::open(dir.path()).active(BROWSER, t(15)).is_some());
    }

    /// 過ぎた時間が止めていない事になったときだけ、さかのぼる。分で全部の組を回して、素朴な数え方と比べる。
    #[test]
    fn pause_reopened_matches_minute_by_minute_check() {
        let span = |s, e| Span {
            start_at: t(s),
            end_at: t(e),
        };
        let mut checked = 0;
        for (s, e) in (0..6).flat_map(|s| (s + 1..7).map(move |e| (s, e))) {
            for (a, b) in (0..6).flat_map(|a| (a + 1..7).map(move |b| (a, b))) {
                for c in 0..7 {
                    for now in 0..8 {
                        // 2 つめの停止は (c, 7)。前の停止と接する・重なる・離れるの全部が出る。取れた順も混ぜる
                        let new = [span(c, 7), span(a, b)];
                        let new = if c == 0 { &new[1..] } else { &new[..] };
                        let naive = (0..now).find(|&m| {
                            span(s, e).contains(t(m)) && !new.iter().any(|n| n.contains(t(m)))
                        });
                        assert_eq!(
                            reopened(&[span(s, e)], new, t(now)),
                            naive.map(t),
                            "old=({s},{e}) new=({a},{b}) c={c} now={now}"
                        );
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 20_000);
    }

    /// 判定は `core.pause_hits` と同じ: 幅が後まで続く物と時計のずれは入れる。
    #[test]
    fn pause_hits_window_matches_the_server() {
        let dir = scratch();
        let mut p = Pauses::open(dir.path());
        p.apply(&body(0, &[(10, 20)], &[]), t(0))
            .unwrap()
            .1
            .unwrap();
        for (kind, at, until, want) in [
            (RecordKind::Foreground, 9, None, false),
            (RecordKind::Foreground, 10, None, true),
            (RecordKind::Foreground, 20, None, false),
            (RecordKind::Idle, 9, Some(15), false),
            (RecordKind::Idle, 12, Some(20), true),
            (RecordKind::Idle, 12, Some(21), false),
            (RecordKind::ClockSkew, 12, None, false),
        ] {
            let mut rec = WindowPayload::new(kind, t(at));
            rec.range_end = until.map(|m| crate::contract::rfc3339(t(m)));
            assert_eq!(p.hits_window(&rec), want, "{kind:?} {at} {until:?}");
        }
    }

    #[derive(Debug, Default)]
    struct Fake(std::sync::Mutex<Vec<String>>);
    impl PauseClockToaster for Fake {
        fn show_pause_clock(&self, xml: &str) -> anyhow::Result<()> {
            self.0.lock().unwrap().push(xml.into());
            Ok(())
        }
        fn dismiss_pause_clock(&self) -> anyhow::Result<()> {
            self.0.lock().unwrap().push(String::new());
            Ok(())
        }
    }

    /// 時計が 5 分を超えてずれたら 1 日 1 回知らせ、直ったら消す。
    #[test]
    fn pause_clock_notice_is_daily_and_clears() {
        let fake = Arc::new(Fake::default());
        let mut n = PauseClockNotice::new(fake.clone());
        n.observe(Duration::minutes(5), t(0)).unwrap();
        assert!(fake.0.lock().unwrap().is_empty());
        n.observe(Duration::minutes(-12), t(0)).unwrap();
        n.observe(Duration::minutes(-12), t(60)).unwrap();
        n.observe(Duration::minutes(-12), t(24 * 60)).unwrap();
        n.observe(Duration::zero(), t(24 * 60 + 5)).unwrap();
        n.observe(Duration::zero(), t(24 * 60 + 10)).unwrap();
        let calls = fake.0.lock().unwrap().clone();
        assert_eq!(calls.len(), 3);
        assert!(calls[0].contains("約 12 分"));
        assert!(calls[2].is_empty());
    }
}
