// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 拠点内の毎日と毎週のバックアップ（ST30）と、その予定の仕事。
//!
//! 60 秒ごとに差し込んだ時計で [`plan::decide`] を引き、取る回だけ [`run::run_to`] を走らせる
//! （長く眠らないので、眠りから覚めた後も次の見直しで拾う。D24（仮））。見直しは順に 1 つずつなので、
//! 前の回が走っている間は次を始めない。取る回は夜の書き直しと共有する錠を握る（D8）。
//! 本人が置き場を選んでいれば、見直しのたびに組を書く置き場を決めてから判定する（D35（仮）・D38）。

pub mod files;
pub mod plan;
pub mod run;
pub mod status;

use std::collections::BTreeMap;

use ashiato_build_stamp::Channel;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::purge_compaction::{Clock, MaintenanceLock, POLL};
use plan::{
    decide, japan_date, taken_elsewhere, Decision, Destination, Place, ScheduleInput, SetInfo, Wait,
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
    let schedule = Schedule {
        pool,
        config,
        lock,
        clock,
        booted_at,
    };
    let mut write_tested = None;
    loop {
        schedule.review(&mut failures, &mut write_tested).await;
        reviewed();
        tokio::time::sleep(POLL).await;
    }
}

/// 取らない判定の間に、選んだ置き場へ試しのファイルを書く間（code.md R12。D43（仮））。
const WRITE_TEST_INTERVAL: chrono::TimeDelta = chrono::TimeDelta::hours(1);

/// 見直し 1 回に要るもの。
struct Schedule {
    pool: PgPool,
    config: BackupConfig,
    lock: MaintenanceLock,
    clock: Clock,
    booted_at: DateTime<Utc>,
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
}

/// 置き場を読む。何も書かない。読めない置き場は空（取る回になれば、その回が失敗として残る）。
async fn survey(config: BackupConfig) -> Option<Survey> {
    tokio::task::spawn_blocking(move || {
        let infos = |sets: Vec<CompletedSet>| sets.iter().map(CompletedSet::info).collect();
        Survey {
            assumed: config.destination(false),
            default: infos(sets_in(&config.default_place())),
            chosen: config
                .readable_chosen()
                .map_or_else(Vec::new, |at| infos(sets_in(&at))),
            last_success: read_status(&config).last_success.map(|s| s.at),
        }
    })
    .await
    .ok()
}

impl Schedule {
    /// 今取るかを決め、取るなら 1 回取る。
    async fn review(&self, failures: &mut Failures, write_tested: &mut Option<DateTime<Utc>>) {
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
        let write_test = destination.place == Place::Chosen
            && (matches!(decision, Decision::Take(_))
                || (write_tested
                    .is_none_or(|at: DateTime<Utc>| now < at || now - at >= WRITE_TEST_INTERVAL)
                    && matches!(
                        self.decide(
                            &survey,
                            Destination {
                                place: Place::Default,
                                chosen_unavailable: true,
                            },
                            failures,
                        ),
                        Decision::Take(_)
                    )));
        if write_test {
            *write_tested = Some(now);
            let config = self.config.clone();
            let Ok(probed) = tokio::task::spawn_blocking(move || config.destination(true)).await
            else {
                return;
            };
            destination = probed;
            decision = self.decide(&survey, destination, failures);
        }
        let kind = match decision {
            Decision::Take(kind) => kind,
            Decision::Wait(Wait::Running | Wait::NotYetDue | Wait::DoneToday) => return,
            Decision::Wait(wait) => {
                // log-ok: wait は中身を持たない自分の列挙（待つ理由の名前だけ）
                tracing::debug!(kind = "backup_waiting", reason = ?wait, "今は取らない");
                return;
            }
        };
        // 判定の後に書き直しが握ったら、次の見直しに回す
        let Ok(_held) = self.lock.try_lock() else {
            return;
        };
        if run_to(&self.pool, &self.config, destination, kind, &self.clock)
            .await
            .is_err()
        {
            let at = (self.clock)();
            let failures = failures.of(destination.place);
            failures.retain(|f| japan_date(*f) == japan_date(at));
            failures.push(at);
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
        let decision = decide(&ScheduleInput {
            now: (self.clock)(),
            channel: self.config.channel,
            sets,
            other_taken: &other_taken,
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
