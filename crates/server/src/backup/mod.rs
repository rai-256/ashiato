// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 拠点内の毎日と毎週のバックアップ（ST30）と、その予定の仕事。
//!
//! 60 秒ごとに差し込んだ時計で [`plan::decide`] を引き、取る回だけ [`run::run_to`] を走らせる
//! （長く眠らないので、眠りから覚めた後も次の見直しで拾う。D24（仮））。見直しは順に 1 つずつなので、
//! 前の回が走っている間は次を始めない。取る回は夜の書き直しと共有する錠を握る（D8）。
//! 本人が置き場を選んでいれば、見直しのたびに組を書く置き場を決めてから判定する（D35（仮）・D38）。

pub mod encryption;
pub mod files;
pub mod plan;
pub mod run;
pub mod status;

#[cfg(test)]
mod encryption_tests;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ashiato_build_stamp::Channel;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::purge_compaction::{Clock, MaintenanceLock, POLL};
use plan::{
    clock_skip, decide, japan_date, taken_elsewhere, Decision, Destination, Place, ScheduleInput,
    SetInfo, Wait, DEFAULT_MARK,
};
use run::{read_status, run_to, sets_in, BackupConfig, CompletedSet};

/// 設定（`values`）を読んで予定の仕事を起こす。`ASHIATO_BACKUP=off`（使い捨ての DB を使う開発と確認）と、
/// 設定を読めないときは起こさない。バックアップの設定の誤りで記録の受け取りは止めない。
pub fn start(
    pool: PgPool,
    channel: Channel,
    values: &BTreeMap<String, String>,
    lock: MaintenanceLock,
    clock: Clock,
) -> Option<tokio::task::JoinHandle<()>> {
    if values.get("ASHIATO_BACKUP").is_some_and(|v| v == "off") {
        tracing::info!(kind = "backup_disabled", "バックアップを起こさない");
        return None;
    }
    match BackupConfig::from_values(channel, values) {
        Ok(config) => Some(spawn(pool, config, lock, clock)),
        Err(_) => {
            // 誤りの本文は接続先を含み得るので出さない
            tracing::error!(
                kind = "backup_config",
                "バックアップの設定を読めないので起こさない"
            );
            None
        }
    }
}

/// 予定の仕事を起こす。起こした時刻を「起きた時刻」とする。
pub fn spawn(
    pool: PgPool,
    config: BackupConfig,
    lock: MaintenanceLock,
    clock: Clock,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(watch(pool, config, lock, clock, || {}))
}

/// 見直しの繰り返し。`reviewed` は見直し 1 回（取った回は取り終え）の後に呼ぶ。
pub(crate) async fn watch(
    pool: PgPool,
    config: BackupConfig,
    lock: MaintenanceLock,
    clock: Clock,
    mut reviewed: impl FnMut() + Send,
) {
    let booted_at = clock();
    // 起き直しても失敗の回数と間を数え直さない。記録を書けない回があるので、起きた後は手元でも数える
    let recorded = read_status(&config);
    let mut failures = Failures {
        default: recorded.recent_failures,
        chosen: recorded.recent_chosen_failures,
    };
    // Sender owns retry and clock state across scheduled rounds.  Its work is
    // blocking (restic and file materialization), so it must not borrow the
    // backup maintenance lock or a tokio worker.
    // 送り手は、予定の仕事と同じ停止の知らせで restic を打ち切る（review R100）
    let sender = match crate::offsite::sender::Sender::new(crate::offsite::sender::SenderConfig {
        stop: config.stop,
        ..config.offsite.clone()
    }) {
        Ok(sender) => Some(Arc::new(Mutex::new(sender))),
        Err(_) => {
            // 黙って拠点外を無効にしない: ログと状態の口に残す（review R80）。誤りの本文はパスを含みうるので出さない
            tracing::warn!(
                kind = "offsite",
                reason = "send_failed",
                "拠点外へ送る準備ができない（この起動の間は送らない）"
            );
            if config.offsite.configuration_status() == "ok" {
                crate::offsite::status::record_start_failure(&config.offsite.state_dir, booted_at);
            }
            None
        }
    };
    let schedule = Schedule {
        pool,
        config,
        lock,
        clock,
        booted_at,
        sender,
    };
    let mut seen = Seen::default();
    loop {
        schedule.review(&mut failures, &mut seen).await;
        reviewed();
        tokio::time::sleep(POLL).await;
    }
}

/// 送り手の錠を取る。前の送りが途中で panic して錠が毒されても、送り手の状態（試し直しの時刻など）は
/// そのまま使える。黙って送りをやめない（review R80）。
fn lock_sender(
    sender: &Mutex<crate::offsite::sender::Sender>,
) -> std::sync::MutexGuard<'_, crate::offsite::sender::Sender> {
    sender.lock().unwrap_or_else(|poisoned| {
        tracing::warn!(
            kind = "offsite",
            reason = "send_failed",
            "前の送りが途中で落ちた"
        );
        poisoned.into_inner()
    })
}

/// 取らない判定の間に、選んだ置き場へ試しのファイルを書く間（code.md R12。D43（仮））。
const WRITE_TEST_INTERVAL: chrono::TimeDelta = chrono::TimeDelta::hours(1);

/// 取らない判定の間の試しのファイルを、書いてよい時か。
fn write_test_due(last: Option<DateTime<Utc>>, now: DateTime<Utc>) -> bool {
    last.is_none_or(|at| now < at || now - at >= WRITE_TEST_INTERVAL)
}

/// 見直しをまたいで覚えること。
#[derive(Debug, Default)]
struct Seen {
    /// 最後に試しのファイルを書いた時刻。
    write_tested: Option<DateTime<Utc>>,
    /// 最後に「今日の組がある」と分かった時刻と、そのとき組を書くはずだった置き場。
    done: Option<(DateTime<Utc>, Place)>,
    /// 最後の試しのファイルを選んだ置き場に書けなかった（その後に届かなくなれば消す）。
    unwritable: bool,
}

/// 見直し 1 回に要るもの。
struct Schedule {
    pool: PgPool,
    config: BackupConfig,
    lock: MaintenanceLock,
    clock: Clock,
    booted_at: DateTime<Utc>,
    sender: Option<Arc<Mutex<crate::offsite::sender::Sender>>>,
}

/// 失敗した回の時刻。取りにいった置き場ごとに別に数える（D38）。
struct Failures {
    default: Vec<DateTime<Utc>>,
    chosen: Vec<DateTime<Utc>>,
}

impl Failures {
    fn of(&mut self, place: Place) -> &mut Vec<DateTime<Utc>> {
        match place {
            Place::Default => &mut self.default,
            Place::Chosen => &mut self.chosen,
        }
    }
}

/// 見直しの時に置き場から読んだもの。
struct Survey {
    /// 組を書く置き場（選んだ置き場は、印が合えば書けるとみなした形）。
    assumed: Destination,
    default: Vec<SetInfo>,
    /// 読める選んだ置き場の組。
    chosen: Vec<SetInfo>,
    /// 状態の記録の最後の成功の時刻。
    last_success: Option<DateTime<Utc>>,
    /// 状態の記録の最後に取りにいった回の始まり。
    last_attempt: Option<DateTime<Utc>>,
}

/// 置き場を読む。何も書かない。読めない置き場は空（取る回になれば、その回が失敗として残る）。
async fn survey(config: BackupConfig) -> Option<Survey> {
    tokio::task::spawn_blocking(move || {
        let infos = |sets: Vec<CompletedSet>| sets.iter().map(CompletedSet::info).collect();
        let status = read_status(&config);
        Survey {
            assumed: config.destination(false),
            default: infos(sets_in(&config.default_place())),
            chosen: config
                .readable_chosen()
                .map_or_else(Vec::new, |at| infos(sets_in(&at))),
            last_success: status.last_success.map(|s| s.at),
            last_attempt: status.last_attempt,
        }
    })
    .await
    .ok()
}

impl Schedule {
    /// 失敗した拠点外の送りの試し直しの時刻を過ぎていれば、送りを起こす（次の完全の知らせを待たない。review R77）。
    /// 送っている最中（錠を握っている）なら、その回に任せる。
    fn retry_offsite(&self) {
        let Some(sender) = self.sender.clone() else {
            return;
        };
        let now = (self.clock)();
        let due = match sender.try_lock() {
            Ok(held) => held.retry_due(now),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => {
                poisoned.into_inner().retry_due(now)
            }
            Err(std::sync::TryLockError::WouldBlock) => false,
        };
        if due {
            drop(tokio::task::spawn_blocking(move || {
                let _ = lock_sender(&sender).retry_if_due(now);
            }));
        }
    }

    /// 今取るかを決め、取るなら 1 回取る。
    async fn review(&self, failures: &mut Failures, seen: &mut Seen) {
        self.retry_offsite();
        if self.nothing_to_do(failures, seen).await {
            return;
        }
        let Some(survey) = survey(self.config.clone()).await else {
            tracing::warn!(kind = "backup_sets_unreadable", "組の置き場を読めない");
            return;
        };
        let mut destination = survey.assumed;
        let mut decision = self.decide(&survey, destination, failures);
        // 選んだ置き場に試しのファイルを書くのは、書けるかで結論が変わりうるときだけ。試した結果は
        // 「選んだ置き場に取る」（いまの判定）か「届かないので既定の置き場に取る」のどちらかなので、
        // いまの判定が待つなら、既定の置き場に取る判定になるときだけ、それも 1 時間に 1 回だけ試す
        // （その日の上限・失敗の後の間・更新や書き直しの途中に、選んだドライブへ毎分書かない。code.md R12）
        let now = (self.clock)();
        let fallback = (destination.place == Place::Chosen).then(|| {
            let unavailable = Destination {
                place: Place::Default,
                chosen_unavailable: true,
            };
            self.decide(&survey, unavailable, failures)
        });
        if fallback == Some(Decision::Wait(Wait::DoneToday)) {
            // 選んだ置き場が待つ間（その日の上限など）も、次からは目録を読まない（code.md R24）
            seen.done = Some((now, Place::Default));
        }
        let write_test = fallback.is_some_and(|fallback| {
            matches!(decision, Decision::Take(_))
                || (write_test_due(seen.write_tested, now) && matches!(fallback, Decision::Take(_)))
        });
        if write_test {
            seen.write_tested = Some(now);
            let config = self.config.clone();
            let Ok(probed) = tokio::task::spawn_blocking(move || config.destination(true)).await
            else {
                return;
            };
            destination = probed;
            seen.unwritable = probed.place == Place::Default;
            decision = self.decide(&survey, destination, failures);
        }
        let kind = match decision {
            Decision::Take(kind) => kind,
            Decision::Wait(Wait::DoneToday) => {
                seen.done = Some((now, destination.place));
                return;
            }
            Decision::Wait(Wait::Running | Wait::NotYetDue) => return,
            Decision::Wait(wait) => {
                // log-ok: wait は中身を持たない自分の列挙（待つ理由の名前だけ）
                tracing::debug!(kind = "backup_waiting", reason = ?wait, "今は取らない");
                return;
            }
        };
        // 判定の後に書き直しが握ったら、次の見直しに回す
        let round_started_at = (self.clock)();
        let set = {
            let Ok(_held) = self.lock.try_lock() else {
                return;
            };
            match run_to(&self.pool, &self.config, destination, kind, &self.clock).await {
                Ok(set) => Some(set),
                Err(_) => {
                    let at = (self.clock)();
                    let failures = failures.of(destination.place);
                    failures.retain(|f| japan_date(*f) == japan_date(at));
                    failures.push(at);
                    None
                }
            }
            // `_held` is dropped here: uploading must not block backups,
            // maintenance, deletion, or HTTP workers for hours.
        };
        if let Some(sender) = self.sender.clone() {
            let previous_started_at = survey.last_attempt;
            let started_at = set
                .as_ref()
                .map_or(round_started_at, |set| set.manifest.taken_at);
            let clock = clock_decision(started_at, previous_started_at);
            // 取れなかった回は組が無い。置き場のフォルダを組のフォルダとして渡すと、受け手が
            // その親（置き場の 1 つ上）を送り元と取り違える（code.md R70）。
            let (kind, set_dir, verified) = set.map_or_else(
                || (kind, None, false),
                // `run_to` selects the target place.  Reconstructing this
                // from the default config loses chosen-drive rounds.
                |set| {
                    let sets_dir = if set.manifest.place == DEFAULT_MARK {
                        self.config.sets_dir.clone()
                    } else {
                        self.config
                            .chosen
                            .as_ref()
                            .map(|place| place.sets_dir.clone())
                            .unwrap_or_else(|| self.config.sets_dir.clone())
                    };
                    (
                        set.manifest.kind,
                        Some(sets_dir.join(set.name.as_str())),
                        true,
                    )
                },
            );
            let now = (self.clock)();
            drop(tokio::task::spawn_blocking(move || {
                let _ = lock_sender(&sender).receive_at(
                    crate::offsite::sender::BackupNotice {
                        kind,
                        set_dir,
                        verified,
                        clock,
                        started_at,
                        previous_started_at,
                    },
                    now,
                );
            }));
        }
    }

    /// 組の目録を読まなくても、今は取らないと分かる（目録は原本の一覧を全部持つので、毎分は読まない。
    /// code.md R24）。触れるのは、置き場を選んでいるときの選んだ置き場の印と、選んだ置き場が書けず、既定の置き場にも
    /// 今は取らない（今日の組がある・上限など）ときの試しのファイルだけ。
    async fn nothing_to_do(&self, failures: &mut Failures, seen: &mut Seen) -> bool {
        // 試験の差し込みは、組がまだ無いことを置き場で見る
        #[cfg(ashiato_test_build)]
        if self.config.due_now {
            return false;
        }
        let now = (self.clock)();
        let only = |place| Destination {
            place,
            chosen_unavailable: place == Place::Default && self.config.chosen.is_some(),
        };
        // 今日の組は消えないので、同じ日のうちは見直さない。時計が戻ったら数え直す
        let done = seen
            .done
            .filter(|(at, _)| *at <= now && japan_date(*at) == japan_date(now));
        let waits = |place, failures: &mut Failures| {
            matches!(
                self.decide_from(&[], &[], only(place), failures),
                Decision::Wait(_)
            )
        };
        if self.config.chosen.is_none() {
            return done.is_some() || waits(Place::Default, failures);
        }
        if matches!(done, Some((_, Place::Chosen))) {
            return true;
        }
        // 外した外付けが戻っていれば、その日のうちに取るかを見る（D38）
        let config = self.config.clone();
        let Ok(assumed) =
            tokio::task::spawn_blocking(move || config.destination(false).place).await
        else {
            return false;
        };
        match assumed {
            Place::Default => {
                // 外した外付けが戻ったら、書けるかを見直す
                seen.unwritable = false;
                done.is_some() || waits(Place::Default, failures)
            }
            // 書けなければ既定の置き場に取ることになるので、そちらも待つ（今日の組がある）か、
            // 試しのファイルをまだ書かないとき
            Place::Chosen if waits(Place::Chosen, failures) => {
                done.is_some()
                    || waits(Place::Default, failures)
                    || !write_test_due(seen.write_tested, now)
            }
            // 取りたいのに書けず、既定の置き場にも今は取らない。書けるようになったかだけを見る
            // （今日の組があれば毎回、既定の置き場が上限や失敗の後の間なら 1 時間に 1 回。D43（仮））
            Place::Chosen
                if seen.unwritable && (done.is_some() || waits(Place::Default, failures)) =>
            {
                if done.is_none() && !write_test_due(seen.write_tested, now) {
                    return true;
                }
                seen.write_tested = Some(now);
                let config = self.config.clone();
                tokio::task::spawn_blocking(move || config.destination(true).place)
                    .await
                    .is_ok_and(|place| place == Place::Default)
            }
            Place::Chosen => false,
        }
    }

    /// `destination` に取る前提の判定。
    fn decide(
        &self,
        survey: &Survey,
        destination: Destination,
        failures: &mut Failures,
    ) -> Decision {
        let sets = match destination.place {
            Place::Default => &survey.default,
            Place::Chosen => &survey.chosen,
        };
        let other_taken = taken_elsewhere(destination, &survey.chosen, survey.last_success);
        self.decide_from(sets, &other_taken, destination, failures)
    }

    /// 置き場の組 `sets` と、ほかに今日の組に数える時刻 `other_taken` からの判定。
    fn decide_from(
        &self,
        sets: &[SetInfo],
        other_taken: &[DateTime<Utc>],
        destination: Destination,
        failures: &mut Failures,
    ) -> Decision {
        let decision = decide(&ScheduleInput {
            now: (self.clock)(),
            channel: self.config.channel,
            sets,
            other_taken,
            booted_at: self.booted_at,
            // 見直しは順に 1 つずつなので、見直しの時に走っている回は無い
            running: false,
            updating: self.updating(),
            rewriting: self.lock.try_lock().is_err(),
            failures: failures.of(destination.place),
        });
        // 試験の差し込み（Windows の実地の確かめ）: 組がまだ無ければ、時刻と起動の後の待ちを飛ばして取る
        #[cfg(ashiato_test_build)]
        let decision = match decision {
            Decision::Wait(Wait::NotYetDue | Wait::BootDelay)
                if self.config.due_now && sets.is_empty() =>
            {
                Decision::Take(plan::SetKind::Full)
            }
            other => other,
        };
        decision
    }

    /// 更新の途中の印（ST58。`<状態の置き場>\update\state.json`）がある。
    /// 印の有無を確かめられないときは取る（取らない日が続くほうが失う）。
    fn updating(&self) -> bool {
        self.config.update_mark.try_exists().unwrap_or_else(|_| {
            tracing::warn!(
                kind = "backup_update_mark_unreadable",
                "更新の途中の印を確かめられない"
            );
            false
        })
    }
}

/// ST30 の時計の判定を、完全になった回の送信通知へ写す。
pub(crate) fn clock_decision(
    started_at: DateTime<Utc>,
    previous_started_at: Option<DateTime<Utc>>,
) -> crate::offsite::sender::ClockDecision {
    match clock_skip(started_at, previous_started_at) {
        Some(plan::RetentionSkip::ClockAhead) => crate::offsite::sender::ClockDecision::Ahead,
        Some(plan::RetentionSkip::ClockBehind) => crate::offsite::sender::ClockDecision::Behind,
        Some(plan::RetentionSkip::OrderMismatch) | None => {
            crate::offsite::sender::ClockDecision::Normal
        }
    }
}
