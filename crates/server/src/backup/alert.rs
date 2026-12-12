use chrono::{DateTime, TimeDelta, Utc};

use super::run::StatusRecord;
use super::{BackupProgress, BackupState};

pub const BACKUP_ALERT_AFTER: TimeDelta = TimeDelta::hours(50);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    Selected { mark: String },
    NotSelected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManifestTimes {
    pub default: Option<DateTime<Utc>>,
    pub chosen: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judged {
    Pending,
    Ready(Option<BackupAlert>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupAlert {
    pub kind: BackupAlertKind,
    pub since: Option<DateTime<Utc>>,
    pub last_success_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupAlertKind {
    Stale,
    ChosenUnavailable,
    Unreadable,
}

/// 判定と同じ「いま使える最後の成功」を返す。handler はこの値を再計算せず、
/// 判定が使う時刻の規則をここから共有する。
pub(crate) fn last_success_at(
    record: Option<&StatusRecord>,
    manifests: ManifestTimes,
    chosen: &Chosen,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    let usable = |at: Option<DateTime<Utc>>| at.filter(|at| *at <= now);
    let record_success = record.and_then(|r| usable(r.last_success.as_ref().map(|s| s.at)));
    let manifest_success = match chosen {
        Chosen::Selected { .. } => manifests.default.max(manifests.chosen),
        Chosen::NotSelected => manifests.default,
    }
    .filter(|at| *at <= now);
    record_success.max(manifest_success)
}

pub(crate) fn chosen_last_success_at(
    record: Option<&StatusRecord>,
    chosen: &Chosen,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    let Chosen::Selected { mark } = chosen else {
        return None;
    };
    let usable = |at: Option<DateTime<Utc>>| at.filter(|at| *at <= now);
    record.and_then(|r| {
        usable(r.place_success.get(mark).map(|s| s.at)).or_else(|| {
            usable(
                r.last_success
                    .as_ref()
                    .filter(|s| s.place == *mark)
                    .map(|s| s.at),
            )
        })
    })
}

pub fn judge(
    mode: &BackupState,
    record: Result<Option<&StatusRecord>, ()>,
    newest_manifest_at: ManifestTimes,
    progress: Option<&BackupProgress>,
    chosen: Chosen,
    now: DateTime<Utc>,
) -> Judged {
    if matches!(mode, BackupState::Off) {
        return Judged::Ready(None);
    }
    if let BackupState::Unconfigured { booted_at } = mode {
        return if now >= *booted_at && now - *booted_at < super::BOOT_SETTLE_LIMIT {
            Judged::Pending
        } else {
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Unreadable,
                since: None,
                last_success_at: None,
            }))
        };
    }
    if progress.is_some_and(|progress| progress.pending(now)) {
        return Judged::Pending;
    }
    // 状態の記録が無い（消えた・書けない）ときも黙らない: 置き場の組の時刻（D3 の 1）で数え、組も無ければ
    // 予定の仕事を起こした時刻を「最初に取りにいった時刻」の代わりにする（design D16（仮）。review/code.md R2・R11）
    let missing;
    let record = match record {
        Ok(Some(record)) => record,
        Ok(None) => {
            missing = StatusRecord {
                first_attempt: progress.map(|progress| progress.booted_at),
                ..StatusRecord::default()
            };
            &missing
        }
        Err(()) => {
            return Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Unreadable,
                since: None,
                last_success_at: None,
            }))
        }
    };

    let usable = |at: Option<DateTime<Utc>>| at.filter(|at| *at <= now);
    let manifest_latest = match chosen {
        Chosen::Selected { .. } => newest_manifest_at.default.max(newest_manifest_at.chosen),
        Chosen::NotSelected => newest_manifest_at.default,
    }
    .filter(|at| *at <= now);
    let last_success = usable(record.last_success.as_ref().map(|success| success.at));
    let place_success = match chosen {
        Chosen::Selected { ref mark } => {
            usable(record.place_success.get(mark).map(|success| success.at))
        }
        Chosen::NotSelected => None,
    };
    let stale_start = last_success
        .max(manifest_latest)
        .or_else(|| usable(record.failing_since))
        .or_else(|| {
            let any_success = record.last_success.is_some()
                || !record.place_success.is_empty()
                || manifest_latest.is_some();
            (!any_success)
                .then(|| usable(record.first_attempt))
                .flatten()
        });
    if stale_start.is_some_and(|at| now - at > BACKUP_ALERT_AFTER) {
        return Judged::Ready(Some(BackupAlert {
            kind: BackupAlertKind::Stale,
            since: stale_start,
            last_success_at: last_success_at(Some(record), newest_manifest_at, &chosen, now),
        }));
    }
    let chosen_start = place_success.or_else(|| match chosen {
        Chosen::Selected { ref mark } => record
            .chosen_first_attempt
            .as_ref()
            .filter(|attempt| attempt.mark == *mark)
            .map(|attempt| attempt.at),
        Chosen::NotSelected => None,
    });
    if chosen_start.is_some_and(|at| now - at > BACKUP_ALERT_AFTER) {
        return Judged::Ready(Some(BackupAlert {
            kind: BackupAlertKind::ChosenUnavailable,
            since: chosen_start,
            last_success_at: chosen_last_success_at(Some(record), &chosen, now),
        }));
    }
    Judged::Ready(None)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn at(value: &str) -> DateTime<Utc> {
        value.parse().unwrap()
    }

    fn running() -> BackupState {
        BackupState::Running(std::sync::Arc::new(std::sync::Mutex::new(
            BackupProgress::new(at("2026-12-01T00:00:00Z")),
        )))
    }

    fn record(last_success: Option<DateTime<Utc>>) -> StatusRecord {
        StatusRecord {
            last_success: last_success.map(|at| super::super::run::LastSuccess {
                name: "set".into(),
                seq: 1,
                kind: super::super::plan::SetKind::Full,
                at,
                place: super::super::plan::DEFAULT_MARK.into(),
            }),
            ..StatusRecord::default()
        }
    }

    fn ready(
        record: &StatusRecord,
        manifests: ManifestTimes,
        chosen: Chosen,
        now: DateTime<Utc>,
    ) -> Judged {
        judge(&running(), Ok(Some(record)), manifests, None, chosen, now)
    }

    #[test]
    // Scenario: 最後に取れてから 50 時間を超えると取れていないと判定する
    fn ch39_judge_stale_after_fifty_hours_not_at_boundary() {
        assert_eq!(BACKUP_ALERT_AFTER, TimeDelta::hours(50));
        let r = record(Some(at("2026-12-07T02:00:00Z")));
        assert_eq!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Chosen::NotSelected,
                at("2026-12-09T04:00:00Z")
            ),
            Judged::Ready(None)
        );
        assert_eq!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Stale,
                since: Some(at("2026-12-07T02:00:00Z")),
                last_success_at: Some(at("2026-12-07T02:00:00Z")),
            }))
        );
    }

    #[test]
    // Scenario: 1 回失敗しても翌日に取れれば判定しない
    fn ch39_judge_success_clears_failure() {
        let mut r = record(Some(at("2026-12-08T02:00:00Z")));
        r.failing_since = None;
        assert_eq!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Chosen::NotSelected,
                at("2026-12-09T03:00:00Z")
            ),
            Judged::Ready(None)
        );
    }

    #[test]
    // Scenario: 一度も取れていなければ最初に取りにいった時刻から数える
    fn ch39_judge_uses_first_attempt_without_success() {
        let mut r = record(None);
        r.first_attempt = Some(at("2026-12-07T02:00:00Z"));
        assert!(matches!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Stale,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 前の版の状態の記録で一度も取れていなければ、次に取りにいくまで判定しない
    fn ch39_judge_old_empty_record_is_quiet() {
        let r = record(None);
        assert_eq!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(None)
        );
    }

    #[test]
    // Scenario: 最後に取れた時刻が今より先なら、その後の失敗から数える
    fn ch39_judge_future_success_uses_failure() {
        let mut r = record(Some(at("2026-12-20T00:00:00Z")));
        r.failing_since = Some(at("2026-12-07T02:00:00Z"));
        assert!(matches!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Stale,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 最後に取れた時刻が今より先で、その後に失敗が無ければ判定しない
    fn ch39_judge_future_success_without_failure_is_quiet() {
        let r = record(Some(at("2026-12-20T00:00:00Z")));
        assert_eq!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(None)
        );
    }

    fn selected() -> Chosen {
        Chosen::Selected {
            mark: "chosen".into(),
        }
    }

    #[test]
    // Scenario: 選んだ置き場に 50 時間届かず既定の置き場に取れていれば、選んだ置き場に届かないと判定する
    fn ch39_judge_chosen_unavailable() {
        let mut r = record(Some(at("2026-12-09T02:00:00Z")));
        r.place_success.insert(
            "chosen".into(),
            super::super::run::LastSuccess {
                name: "set".into(),
                seq: 1,
                kind: super::super::plan::SetKind::Full,
                at: at("2026-12-07T02:00:00Z"),
                place: "chosen".into(),
            },
        );
        r.chosen_first_attempt = Some(super::super::run::ChosenFirstAttempt {
            mark: "chosen".into(),
            at: at("2026-12-08T02:00:00Z"),
        });
        assert!(matches!(
            ready(
                &r,
                ManifestTimes {
                    default: Some(at("2026-12-09T02:00:00Z")),
                    chosen: None
                },
                selected(),
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::ChosenUnavailable,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 置き場を選んでいなければ、選んだ置き場に届かないと判定しない
    fn ch39_judge_no_chosen_is_quiet() {
        let r = record(Some(at("2026-12-09T02:00:00Z")));
        assert_eq!(
            ready(
                &r,
                ManifestTimes {
                    default: Some(at("2026-12-09T02:00:00Z")),
                    chosen: None
                },
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(None)
        );
    }

    #[test]
    // Scenario: 取れていない間は、選んだ置き場に届かないより取れていないを返す
    fn ch39_judge_stale_wins_over_chosen() {
        let mut r = record(Some(at("2026-12-07T02:00:00Z")));
        r.chosen_first_attempt = Some(super::super::run::ChosenFirstAttempt {
            mark: "chosen".into(),
            at: at("2026-12-07T02:00:00Z"),
        });
        assert!(matches!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                selected(),
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Stale,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 状態を読めない間は、取れていないより状態を読めないを返す
    fn ch39_judge_unreadable_wins() {
        assert!(matches!(
            judge(
                &running(),
                Err(()),
                ManifestTimes {
                    default: Some(at("2026-12-07T02:00:00Z")),
                    chosen: None
                },
                None,
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Unreadable,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 置き場を選び直した直後は、選んだ置き場に届かないと判定しない
    fn ch39_judge_new_chosen_waits_for_first_attempt() {
        let r = record(Some(at("2026-12-09T02:00:00Z")));
        assert_eq!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                selected(),
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(None)
        );
    }

    #[test]
    // Scenario: 選んだ置き場に最後に取れた時刻が今より先なら、選び直してからの回で数える
    fn ch39_judge_chosen_future_success_uses_chosen_attempt() {
        let mut r = record(Some(at("2026-12-20T00:00:00Z")));
        r.chosen_first_attempt = Some(super::super::run::ChosenFirstAttempt {
            mark: "chosen".into(),
            at: at("2026-12-07T02:00:00Z"),
        });
        assert!(matches!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                selected(),
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::ChosenUnavailable,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 設定を読めずに予定の仕事を起こしていなければ、状態を読めないと判定する
    fn ch39_judge_unconfigured_after_boot_settle_is_unreadable() {
        let mode = BackupState::Unconfigured {
            booted_at: at("2026-12-07T00:00:00Z"),
        };
        assert!(matches!(
            judge(
                &mode,
                Ok(None),
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                None,
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Unreadable,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 状態の記録があるのに読めなければ、状態を読めないと判定する
    fn ch39_judge_unreadable_record_is_unreadable() {
        assert!(matches!(
            judge(
                &running(),
                Err(()),
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                None,
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Unreadable,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 開発用にバックアップを切っていれば何も返さない
    fn ch39_judge_off_is_ready() {
        assert_eq!(
            judge(
                &BackupState::Off,
                Err(()),
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                None,
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(None)
        );
    }

    fn no_manifests() -> ManifestTimes {
        ManifestTimes {
            default: None,
            chosen: None,
        }
    }

    #[test]
    // Scenario: 起動の後の取り直しが済むまでは判定を待つ
    fn ch39_judge_boot_pending() {
        assert_eq!(super::super::BOOT_SETTLE_LIMIT, TimeDelta::hours(2));
        let progress = BackupProgress::new(at("2026-12-09T03:00:00Z"));
        assert_eq!(
            judge(
                &running(),
                Ok(None),
                no_manifests(),
                Some(&progress),
                Chosen::NotSelected,
                at("2026-12-09T04:00:00Z")
            ),
            Judged::Pending
        );
        // 絶対時刻で書く（定数からの相対にしない。review/code.md R1）: 起動から 1:59 は待ち、2:01 は判定する
        let stale = record(Some(at("2026-12-06T00:00:00Z")));
        assert_eq!(
            judge(
                &running(),
                Ok(Some(&stale)),
                no_manifests(),
                Some(&progress),
                Chosen::NotSelected,
                at("2026-12-09T04:59:00Z")
            ),
            Judged::Pending
        );
        assert!(matches!(
            judge(
                &running(),
                Ok(Some(&stale)),
                no_manifests(),
                Some(&progress),
                Chosen::NotSelected,
                at("2026-12-09T05:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Stale,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 起動の後の取り直しが取れれば判定しない
    fn ch39_judge_boot_settled_success_is_quiet() {
        // 2 時間の窓の内側（起動 +15 分）で、取り直しが取れた記録を渡す
        let mut progress = BackupProgress::new(at("2026-12-09T00:00:00Z"));
        let taken = record(Some(at("2026-12-09T00:10:00Z")));
        let now = at("2026-12-09T00:15:00Z");
        assert_eq!(
            judge(
                &running(),
                Ok(Some(&taken)),
                no_manifests(),
                Some(&progress),
                Chosen::NotSelected,
                now
            ),
            Judged::Pending
        );
        progress.finish_run();
        assert_eq!(
            judge(
                &running(),
                Ok(Some(&taken)),
                no_manifests(),
                Some(&progress),
                Chosen::NotSelected,
                now
            ),
            Judged::Ready(None)
        );
    }

    #[test]
    // Scenario: 起動の後の取り直しが失敗すれば、すぐ判定する
    fn ch39_judge_boot_settled_failure_judges() {
        // 2 時間の窓の内側（起動 +15 分）で、3 日前に取れた記録と、取り直しの失敗を渡す
        let mut progress = BackupProgress::new(at("2026-12-09T00:00:00Z"));
        let mut r = record(Some(at("2026-12-06T00:00:00Z")));
        r.failing_since = Some(at("2026-12-07T02:00:00Z"));
        let now = at("2026-12-09T00:15:00Z");
        assert_eq!(
            judge(
                &running(),
                Ok(Some(&r)),
                no_manifests(),
                Some(&progress),
                Chosen::NotSelected,
                now
            ),
            Judged::Pending
        );
        progress.finish_run();
        assert!(matches!(
            judge(
                &running(),
                Ok(Some(&r)),
                no_manifests(),
                Some(&progress),
                Chosen::NotSelected,
                now
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Stale,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 起動の後の取り直しが始まらなくても、起きてから 2 時間で判定する
    fn ch39_judge_boot_limit_expires() {
        let progress = BackupProgress::new(at("2026-12-09T00:00:00Z"));
        let r = record(Some(at("2026-12-07T00:00:00Z")));
        assert!(matches!(
            judge(
                &running(),
                Ok(Some(&r)),
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Some(&progress),
                Chosen::NotSelected,
                at("2026-12-09T04:00:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Stale,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 組を取っている途中は判定を待つ
    fn ch39_judge_running_pending() {
        let mut progress = BackupProgress::new(at("2026-12-01T00:00:00Z"));
        progress.begin_run(at("2026-12-09T03:00:00Z"));
        assert_eq!(
            judge(
                &running(),
                Err(()),
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Some(&progress),
                Chosen::NotSelected,
                at("2026-12-09T04:00:00Z")
            ),
            Judged::Pending
        );
    }

    #[test]
    // Scenario: 24 時間を超えて終わらない組の途中は判定する
    fn ch39_judge_long_running_is_judged() {
        let mut progress = BackupProgress::new(at("2026-12-01T00:00:00Z"));
        progress.begin_run(at("2026-12-07T00:00:00Z"));
        let r = record(Some(at("2026-12-07T00:00:00Z")));
        assert!(matches!(
            judge(
                &running(),
                Ok(Some(&r)),
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Some(&progress),
                Chosen::NotSelected,
                at("2026-12-09T04:01:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Stale,
                ..
            }))
        ));
    }

    #[test]
    // Scenario: 古い組を消さなかった回は異常に数えない
    fn ch39_judge_retention_skip_is_quiet() {
        let mut r = record(Some(at("2026-12-09T02:00:00Z")));
        r.retention_skipped = Some(super::super::run::RetentionSkipped {
            at: at("2026-12-09T03:00:00Z"),
            reason: super::super::plan::RetentionSkip::ClockBehind,
        });
        assert_eq!(
            ready(
                &r,
                ManifestTimes {
                    default: None,
                    chosen: None
                },
                Chosen::NotSelected,
                at("2026-12-09T04:00:00Z")
            ),
            Judged::Ready(None)
        );
    }

    #[test]
    // Scenario: 状態の記録が無くても、置き場の最後の組から 50 時間を超えれば取れていないと判定する
    fn ch39_judge_missing_record_uses_manifest_time() {
        let mut progress = BackupProgress::new(at("2026-12-10T00:00:00Z"));
        progress.settle();
        let manifests = ManifestTimes {
            default: Some(at("2026-11-01T02:00:00Z")),
            chosen: None,
        };
        assert_eq!(
            judge(
                &running(),
                Ok(None),
                manifests,
                Some(&progress),
                Chosen::NotSelected,
                at("2026-12-11T03:00:00Z")
            ),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Stale,
                since: Some(at("2026-11-01T02:00:00Z")),
                last_success_at: Some(at("2026-11-01T02:00:00Z")),
            }))
        );
        // 組が新しければ黙る
        assert_eq!(
            judge(
                &running(),
                Ok(None),
                ManifestTimes {
                    default: Some(at("2026-12-11T02:00:00Z")),
                    chosen: None
                },
                Some(&progress),
                Chosen::NotSelected,
                at("2026-12-11T03:00:00Z")
            ),
            Judged::Ready(None)
        );
    }

    #[test]
    // Scenario: 状態の記録も置き場の組も無いまま、起きてから 50 時間を超えれば取れていないと判定する
    fn ch39_judge_missing_record_without_sets_counts_from_boot() {
        let mut progress = BackupProgress::new(at("2026-12-07T02:00:00Z"));
        progress.settle();
        let judged = |now| {
            judge(
                &running(),
                Ok(None),
                no_manifests(),
                Some(&progress),
                Chosen::NotSelected,
                now,
            )
        };
        assert_eq!(judged(at("2026-12-09T04:00:00Z")), Judged::Ready(None));
        assert_eq!(
            judged(at("2026-12-09T04:01:00Z")),
            Judged::Ready(Some(BackupAlert {
                kind: BackupAlertKind::Stale,
                since: Some(at("2026-12-07T02:00:00Z")),
                last_success_at: None,
            }))
        );
    }
}
