// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! PC の「記録を送れていません」の通知（札 `unsent`。CH35 / design D6（仮）・D11（仮））。OS に依らない。
//!
//! 最も古い未送信（送らない印の記録を除く。D7・D16・D17）を積んでから 6 時間を超えて送れていなければ、
//! 直近の失敗の理由と件数を添えて 1 回出し、続くあいだは 24 時間ごとに出し直す。送れて未送信が無くなれば黙って消す。
//! 決め方は純粋な [`decide`]（`contract_notice::decide` と同じ形）。出した時刻は状態と同じ置き場の
//! `unsent-notice.json` に覚え、再起動しても 24 時間を数え続ける。
//!
//! 送り先の確認待ち・契約待ち・401 は既にある通知が知らせるので、この通知は出さず、出ていれば消す。
//! 記録の中身は載せない（題と本文は決まった文言・理由の文言・日時・件数だけ）。
//! **収集は止めない**: 通知を出せない・時刻を書けないときも、ログに種別だけ残して続ける。
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::destination_gate;
use crate::fsutil;
use crate::sender::SendOutcome;
use crate::telemetry;

/// 最も古い未送信をこれより長く積んだままなら知らせる（本人の答え Q2）。
pub const UNSENT_NOTICE_AFTER: Duration = Duration::hours(6);
/// 前に出してから出し直すまでの間隔（既にある 24 時間）。
pub const RENOTIFY_AFTER: Duration = destination_gate::RENOTIFY_AFTER;

const TITLE: &str = "記録を送れていません";

/// 札 `unsent` の通知の口（`toast.rs` が実装する）。
pub trait UnsentToaster: std::fmt::Debug + Send + Sync {
    /// 出す（前に出した `unsent` の通知があれば置き換える）。
    fn show_unsent(&self, xml: &str) -> anyhow::Result<()>;
    /// `unsent` の通知だけを消す。
    fn dismiss_unsent(&self) -> anyhow::Result<()>;
}

/// 直近の失敗した記録の送信の答え（D6）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// 413（本文が大きすぎる）
    TooLarge,
    /// 接続できない・時間切れ・5xx
    Unreachable,
    /// 401 以外の 4xx・1 件ごとの拒否
    Rejected,
    /// 401（既にある「サーバに断られています」の通知が知らせる）
    Unauthorized,
}

impl Failure {
    /// 通知の本文に入れる理由。
    pub fn reason(self) -> &'static str {
        match self {
            Failure::TooLarge => "本文が大きすぎてサーバに断られています",
            Failure::Unreachable => "サーバに届きません",
            Failure::Rejected | Failure::Unauthorized => "サーバに断られています",
        }
    }
}

/// 送る契機 1 回分の答えを読んだ結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    /// 記録の送信（か、その手前の確かめ）を試した。印の記録 1 件だけの送り直しは数えない
    pub tried: bool,
    /// 失敗した答え（無ければ `None`）
    pub failure: Option<Failure>,
}

/// 状態符号から失敗の種類を読む。`rejected` は 2xx の応答の中で断られた記録があったか。
fn failure_of(status: Option<u16>, rejected: bool) -> Option<Failure> {
    match status {
        None => Some(Failure::Unreachable),
        Some(401) => Some(Failure::Unauthorized),
        Some(413) => Some(Failure::TooLarge),
        // 426 は契約待ちの通知が知らせる
        Some(426) => None,
        Some(s) if s >= 500 => Some(Failure::Unreachable),
        Some(s) if (200..300).contains(&s) => rejected.then_some(Failure::Rejected),
        Some(_) => Some(Failure::Rejected),
    }
}

/// 記録の送信の結果（要求を出さなかったときは `GET /contract` の状態符号。接続できなければ `None`）から読む。
/// 印の記録 1 件だけを送り直した要求の答えは、理由にも「試した」にも使わない（D6・D17）。
pub fn read_answer(outcome: SendOutcome, contract_status: Option<u16>) -> Answer {
    if outcome.posted {
        if outcome.held_retry_only {
            return Answer {
                tried: false,
                failure: None,
            };
        }
        return Answer {
            tried: true,
            failure: failure_of(outcome.response_status, outcome.rejected),
        };
    }
    // 要求を出さなかった。確かめの口に届かない・断られたときだけ「試した」ことにする
    match failure_of(contract_status, false) {
        Some(failure) => Answer {
            tried: true,
            failure: Some(failure),
        },
        None => Answer {
            tried: false,
            failure: None,
        },
    }
}

/// 決めるときの入力。
#[derive(Debug, Clone, Copy)]
pub struct Input {
    /// 最も古い未送信（送らない印の記録・積んだ時刻の控えの無い行を除く）
    pub oldest: Option<DateTime<Utc>>,
    /// 未送信の件数（全部）
    pub records: usize,
    /// 直近の失敗した答え
    pub failure: Option<Failure>,
    /// 送り先の確認待ち・契約待ち
    pub hold: bool,
    /// この起動（か起こした後）に記録の送信を試した
    pub tried: bool,
    /// 最後に出した後（出していなければこの起動か起こした後）に、失敗した答えがあった。
    /// 出し直すのはこのときだけ（送れている間に古い理由で鳴り直さない。review/code.md R11）
    pub failed_since_notice: bool,
}

/// 通知に対してやること。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Nothing,
    Show(Failure),
    Dismiss,
}

/// 決め方（D6 の表）。`notified_at` は最後に出した時刻。
pub fn decide(notified_at: Option<DateTime<Utc>>, input: &Input, now: DateTime<Utc>) -> Action {
    let dismiss = if notified_at.is_some() {
        Action::Dismiss
    } else {
        Action::Nothing
    };
    if input.hold || input.failure == Some(Failure::Unauthorized) {
        return dismiss;
    }
    if !input.tried {
        return Action::Nothing;
    }
    let Some(oldest) = input.oldest else {
        return dismiss;
    };
    if now - oldest <= UNSENT_NOTICE_AFTER {
        return dismiss;
    }
    // 失敗の答えが無いのに古い（送りを試していない・通っている）なら出さない
    let Some(failure) = input.failure else {
        return Action::Nothing;
    };
    match notified_at {
        Some(at) if now - at <= RENOTIFY_AFTER => Action::Nothing,
        // 出した後は送れていた（詰まりを流している途中）。前の理由で鳴り直さない
        Some(_) if !input.failed_since_notice => Action::Nothing,
        _ => Action::Show(failure),
    }
}

/// 本文（理由・日時・件数だけ。記録の中身は載せない）。日時は端末の時刻帯で `MM/DD HH:mm`。
pub fn message(failure: Failure, oldest: DateTime<Utc>, records: usize, offset_min: i32) -> String {
    let local = oldest + Duration::minutes(i64::from(offset_min));
    format!(
        "{}。{} からの {records} 件が PC に残っています",
        failure.reason(),
        local.format("%m/%d %H:%M")
    )
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// トーストの XML。**押しても画面を開かない**（413 は設定し直しでは直らない）。
pub fn toast_xml(message: &str) -> String {
    format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual></toast>"#,
        escape_xml(TITLE),
        escape_xml(message),
    )
}

/// 覚え（最後に出した時刻）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Stored {
    notified_at: Option<DateTime<Utc>>,
}

/// 送れない通知の係。送る契機ごとに [`Self::observe`] と [`Self::after_send`] を呼ぶ。
#[derive(Debug)]
pub struct UnsentNotice {
    toaster: Arc<dyn UnsentToaster>,
    path: PathBuf,
    notified_at: Option<DateTime<Utc>>,
    failure: Option<Failure>,
    tried: bool,
    /// 最後に出した後に失敗した答えがあった（[`Input::failed_since_notice`]）
    failed_since_notice: bool,
    /// 前の契機で出せなかった・消せなかった・書けなかった種別。同じ種別が続く間はログに出さない
    failing: Option<&'static str>,
}

impl UnsentNotice {
    pub fn new(toaster: Arc<dyn UnsentToaster>, state_dir: &std::path::Path) -> Self {
        let path = state_dir.join("unsent-notice.json");
        let notified_at = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<Stored>(&s).ok())
            .and_then(|s| s.notified_at);
        Self {
            toaster,
            path,
            notified_at,
            failure: None,
            tried: false,
            failed_since_notice: false,
            failing: None,
        }
    }

    /// 送る契機 1 回分の答えを覚える。理由は直近の**失敗**（1 束だけ通った回の後も前の失敗を使う）。
    pub fn observe(&mut self, answer: Answer) {
        self.tried |= answer.tried;
        if answer.failure.is_some() {
            self.failure = answer.failure;
            self.failed_since_notice = true;
        }
    }

    /// PC を起こした後。送りを試し直すまで数えない（印の記録だけの送り直しは試したに入らない）。
    pub fn woke(&mut self) {
        self.tried = false;
        self.failure = None;
        self.failed_since_notice = false;
    }

    /// 送る契機の最後に呼ぶ。`unsent` は（件数, 送らない印の記録を除く最も古い積んだ時刻）で、
    /// 決める必要があるときだけ呼ぶ（未送信を全部なめるので）。
    pub fn after_send(
        &mut self,
        hold: bool,
        unsent: impl FnOnce() -> (usize, Option<DateTime<Utc>>),
        offset_min: i32,
        now: DateTime<Utc>,
        log: &mut dyn FnMut(String),
    ) {
        let may_show =
            !hold && self.tried && self.failure.is_some_and(|f| f != Failure::Unauthorized);
        if self.notified_at.is_none() && !may_show {
            return;
        }
        let (records, oldest) = unsent();
        let input = Input {
            oldest,
            records,
            failure: self.failure,
            hold,
            tried: self.tried,
            failed_since_notice: self.failed_since_notice,
        };
        let (result, next) = match (decide(self.notified_at, &input, now), oldest) {
            (Action::Show(failure), Some(oldest)) => {
                let text = message(failure, oldest, records, offset_min);
                (self.toaster.show_unsent(&toast_xml(&text)), Some(now))
            }
            (Action::Dismiss, _) => (self.toaster.dismiss_unsent(), None),
            _ => return,
        };
        let mut kind = result.as_ref().err().map(telemetry::error_kind);
        // 出せなかった・消せなかったときは覚えを進めない（次の契機でやり直す）
        if result.is_ok() {
            if next.is_some() {
                // 出した。次に出し直すのは、この後にまた失敗したときだけ
                self.failed_since_notice = false;
            }
            self.notified_at = next;
            let written = serde_json::to_vec(&Stored { notified_at: next })
                .map_err(anyhow::Error::from)
                .and_then(|b| fsutil::atomic_write(&self.path, &b));
            if let Err(e) = written {
                kind = Some(telemetry::error_kind(&e));
                log(telemetry::line(
                    "unsent_notice_state_unwritable",
                    None,
                    None,
                    kind,
                ));
            }
        } else if kind.is_some() && self.failing != kind {
            log(telemetry::line("unsent_notice_skipped", None, None, kind));
        }
        self.failing = kind;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::Mutex;

    use super::*;

    fn t0() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-08T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn input(oldest_age: Option<Duration>, failure: Option<Failure>) -> Input {
        Input {
            oldest: oldest_age.map(|a| t0() - a),
            records: 3,
            failure,
            hold: false,
            tried: true,
            failed_since_notice: true,
        }
    }

    #[derive(Debug, Default)]
    struct Fake {
        shown: Mutex<Vec<String>>,
        dismissed: Mutex<usize>,
    }
    impl UnsentToaster for Fake {
        fn show_unsent(&self, xml: &str) -> anyhow::Result<()> {
            self.shown.lock().unwrap().push(xml.into());
            Ok(())
        }
        fn dismiss_unsent(&self) -> anyhow::Result<()> {
            *self.dismissed.lock().unwrap() += 1;
            Ok(())
        }
    }

    #[test]
    fn ch35_unsent_decide_constants_are_fixed() {
        assert_eq!(UNSENT_NOTICE_AFTER, Duration::hours(6));
        assert_eq!(RENOTIFY_AFTER, Duration::hours(24));
    }

    // Scenario: 送れない状態が続くと 24 時間ごとに出し直す
    #[test]
    fn ch35_unsent_decide_renotifies_after_24_hours() {
        let i = input(Some(Duration::hours(30)), Some(Failure::TooLarge));
        let at = Some(t0() - Duration::hours(24) + Duration::minutes(1));
        assert_eq!(decide(at, &i, t0()), Action::Nothing, "23 時間 59 分");
        let at = Some(t0() - Duration::hours(24) - Duration::minutes(1));
        assert_eq!(
            decide(at, &i, t0()),
            Action::Show(Failure::TooLarge),
            "24 時間 1 分"
        );
        // 6 時間ちょうどまでは出さず、超えたら出す
        let six = input(Some(Duration::hours(6)), Some(Failure::TooLarge));
        assert_eq!(decide(None, &six, t0()), Action::Nothing);
        let over = input(
            Some(Duration::hours(6) + Duration::minutes(1)),
            Some(Failure::TooLarge),
        );
        assert_eq!(decide(None, &over, t0()), Action::Show(Failure::TooLarge));
    }

    /// 出した後に失敗の答えが無い（詰まりを流している途中）なら、24 時間を超えても前の理由で出し直さない
    /// （review/code.md R11）。まだ出していなければ、前の失敗の理由で出す（1 束だけ通った回の後も。D6（仮））。
    #[test]
    fn ch35_unsent_decide_does_not_renotify_without_a_failure_since_the_notice() {
        let mut i = input(Some(Duration::hours(30)), Some(Failure::Unreachable));
        i.failed_since_notice = false;
        let at = Some(t0() - Duration::hours(25));
        assert_eq!(decide(at, &i, t0()), Action::Nothing);
        assert_eq!(decide(None, &i, t0()), Action::Show(Failure::Unreachable));
    }

    /// 届かずに出した後、送れるようになって詰まりを流している間は（先頭はまだ 6 時間より古い）、
    /// 24 時間を超えても「サーバに届きません」で出し直さない。また失敗したら出し直す（review/code.md R11）。
    #[test]
    fn ch35_unsent_decide_notice_does_not_repeat_a_past_failure_while_sends_succeed() {
        let d = tempfile::tempdir().unwrap();
        let toaster = Arc::new(Fake::default());
        let mut n = UnsentNotice::new(toaster.clone(), d.path());
        let old = || (500, Some(t0() - Duration::hours(30)));
        n.observe(Answer {
            tried: true,
            failure: Some(Failure::Unreachable),
        });
        n.after_send(false, old, 540, t0(), &mut |_| {});
        assert_eq!(toaster.shown.lock().unwrap().len(), 1);
        for h in 1..=25 {
            n.observe(Answer {
                tried: true,
                failure: None,
            });
            n.after_send(false, old, 540, t0() + Duration::hours(h), &mut |_| {});
        }
        assert_eq!(
            toaster.shown.lock().unwrap().len(),
            1,
            "送れている間は鳴り直さない"
        );
        n.observe(Answer {
            tried: true,
            failure: Some(Failure::TooLarge),
        });
        n.after_send(false, old, 540, t0() + Duration::hours(26), &mut |_| {});
        let shown = toaster.shown.lock().unwrap().clone();
        assert_eq!(shown.len(), 2, "また失敗したら出し直す");
        assert!(shown[1].contains("本文が大きすぎて"), "{}", shown[1]);
    }

    // Scenario: 送れると通知が黙って消える
    #[test]
    fn ch35_unsent_decide_dismisses_quietly_when_nothing_is_old() {
        let shown = Some(t0() - Duration::hours(1));
        assert_eq!(
            decide(shown, &input(None, Some(Failure::TooLarge)), t0()),
            Action::Dismiss
        );
        let young = input(Some(Duration::hours(1)), Some(Failure::TooLarge));
        assert_eq!(decide(shown, &young, t0()), Action::Dismiss);
        // 出していなければ何もしない
        assert_eq!(decide(None, &young, t0()), Action::Nothing);
        // 消す通知は音を鳴らさない: 口は消すだけ
        let toaster = Arc::new(Fake::default());
        let d = tempfile::tempdir().unwrap();
        let mut n = UnsentNotice::new(toaster.clone(), d.path());
        n.notified_at = shown;
        n.observe(Answer {
            tried: true,
            failure: Some(Failure::TooLarge),
        });
        n.after_send(false, || (0, None), 540, t0(), &mut |_| {});
        assert_eq!(*toaster.dismissed.lock().unwrap(), 1);
        assert!(toaster.shown.lock().unwrap().is_empty());
        assert!(n.notified_at.is_none());
    }

    // Scenario: 送り先の確認待ちの間は送れない通知を出さない
    #[test]
    fn ch35_unsent_decide_holds_while_destination_is_waiting() {
        let mut i = input(Some(Duration::hours(7)), Some(Failure::TooLarge));
        i.hold = true;
        assert_eq!(decide(None, &i, t0()), Action::Nothing);
        assert_eq!(decide(Some(t0()), &i, t0()), Action::Dismiss);
    }

    // Scenario: 契約の版で手元に残している間は送れない通知を出さない
    #[test]
    fn ch35_unsent_decide_holds_while_contract_is_waiting() {
        let mut i = input(Some(Duration::hours(7)), Some(Failure::Rejected));
        i.hold = true;
        assert_eq!(decide(None, &i, t0()), Action::Nothing);
    }

    // Scenario: 401 で断られている間は送れない通知を出さない
    #[test]
    fn ch35_unsent_decide_stays_quiet_on_401() {
        let i = input(Some(Duration::hours(7)), Some(Failure::Unauthorized));
        assert_eq!(decide(None, &i, t0()), Action::Nothing);
        assert_eq!(decide(Some(t0()), &i, t0()), Action::Dismiss);
        let outcome = SendOutcome {
            posted: true,
            response_status: Some(401),
            ..SendOutcome::default()
        };
        assert_eq!(
            read_answer(outcome, None).failure,
            Some(Failure::Unauthorized)
        );
    }

    #[test]
    fn ch35_unsent_decide_waits_for_a_send_attempt_and_ignores_held_retries() {
        let mut i = input(Some(Duration::hours(10)), Some(Failure::Unreachable));
        i.tried = false;
        assert_eq!(decide(None, &i, t0()), Action::Nothing);
        // 失敗の答えが無いのに古いときも出さない
        let ok = input(Some(Duration::hours(10)), None);
        assert_eq!(decide(None, &ok, t0()), Action::Nothing);
        // 印の記録 1 件だけの送り直しは、理由にも「試した」にも数えない
        let retry = SendOutcome {
            posted: true,
            held_retry_only: true,
            response_status: Some(413),
            ..SendOutcome::default()
        };
        assert_eq!(
            read_answer(retry, Some(200)),
            Answer {
                tried: false,
                failure: None
            }
        );
        // 答えの読み分け
        let post = |status, rejected| SendOutcome {
            posted: true,
            response_status: status,
            rejected,
            ..SendOutcome::default()
        };
        assert_eq!(
            read_answer(post(Some(413), false), None).failure,
            Some(Failure::TooLarge)
        );
        assert_eq!(
            read_answer(post(None, false), None).failure,
            Some(Failure::Unreachable)
        );
        assert_eq!(
            read_answer(post(Some(503), false), None).failure,
            Some(Failure::Unreachable)
        );
        assert_eq!(
            read_answer(post(Some(400), true), None).failure,
            Some(Failure::Rejected)
        );
        assert_eq!(
            read_answer(post(Some(200), true), None).failure,
            Some(Failure::Rejected)
        );
        assert_eq!(read_answer(post(Some(200), false), None).failure, None);
        // 要求を出さず、確かめの口にも届かない
        assert_eq!(
            read_answer(SendOutcome::default(), None),
            Answer {
                tried: true,
                failure: Some(Failure::Unreachable)
            }
        );
    }

    // Scenario: 出し直しの数えは再起動をまたいで続く
    #[test]
    fn ch35_unsent_decide_renotify_count_survives_restart() {
        let d = tempfile::tempdir().unwrap();
        let toaster = Arc::new(Fake::default());
        let failed = Answer {
            tried: true,
            failure: Some(Failure::TooLarge),
        };
        let old = || (3, Some(t0() - Duration::hours(30)));
        let mut n = UnsentNotice::new(toaster.clone(), d.path());
        n.observe(failed);
        n.after_send(false, old, 540, t0(), &mut |_| {});
        assert_eq!(toaster.shown.lock().unwrap().len(), 1);
        // 20 時間後に止まり、起き直した
        let toaster2 = Arc::new(Fake::default());
        let mut n = UnsentNotice::new(toaster2.clone(), d.path());
        n.observe(failed);
        n.after_send(false, old, 540, t0() + Duration::hours(20), &mut |_| {});
        assert!(toaster2.shown.lock().unwrap().is_empty());
        n.after_send(
            false,
            old,
            540,
            t0() + Duration::hours(24) + Duration::minutes(1),
            &mut |_| {},
        );
        assert_eq!(toaster2.shown.lock().unwrap().len(), 1);
    }

    // Scenario: 送れない通知に記録の中身が載らない
    #[test]
    fn ch35_unsent_decide_message_has_only_fixed_text_reason_time_and_count() {
        let oldest = t0() - Duration::hours(7);
        let text = message(Failure::Unreachable, oldest, 3, 540);
        assert_eq!(
            text,
            "サーバに届きません。12/08 02:00 からの 3 件が PC に残っています"
        );
        let xml = toast_xml(&text);
        assert!(xml.contains("記録を送れていません"));
        assert!(xml.contains(&text));
        assert!(!xml.contains("launch"), "押しても画面を開かない");
        // 理由の文言は 3 つだけ
        assert_eq!(
            Failure::TooLarge.reason(),
            "本文が大きすぎてサーバに断られています"
        );
        assert_eq!(Failure::Rejected.reason(), "サーバに断られています");
    }
}
