#![allow(clippy::unwrap_used)]

use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tempfile::TempDir;

use crate::offsite::key::{self, OffsiteKey};
use crate::offsite::restic::{Restic, ResticFailure};
use crate::offsite::{nets, target};
#[cfg(unix)]
use chrono::{DateTime, Utc};
use std::net::{IpAddr, Ipv4Addr};

#[cfg(unix)]
use crate::backup::plan::SetKind;

fn must<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{error:?}"),
    }
}

#[cfg(unix)]
fn at(value: &str) -> DateTime<Utc> {
    must(DateTime::parse_from_rfc3339(value)).with_timezone(&Utc)
}

/// 予定の仕事（ST30 の回を取る入口）から拠点外の送りまで、本番と同じ経路を通す試験の道具。
/// `Sender` を直に呼ばない（review/code.md R27）。
#[cfg(unix)]
mod wired {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use ashiato_build_stamp::Channel;
    use chrono::{DateTime, NaiveDate, Utc};

    use super::{at, must, test_key, test_restic_target};
    use crate::backup::plan::SetKind;
    use crate::backup::run::{run_once, BackupConfig};
    use crate::offsite::restic::Restic;
    use crate::offsite::retention::ClockAhead;
    use crate::offsite::{status, target};
    use crate::purge_compaction::MaintenanceLock;
    use crate::st30_tests::run::Site;

    pub(super) use crate::st30_tests::sched::{freeze, jst, Server};

    pub(super) struct Wired {
        site: Site,
        restic: Restic,
        url: String,
        password: String,
        executable: PathBuf,
        // 予定の仕事は見直しのたびに `ASHIATO_SETTINGS_PATH` の設定を読み直し、変わっていれば設定を組み直す。
        // 画面の設定の試験が並んでこの値を書き換えると、別の試験の `server.json` で組み直した設定（別の
        // 予定と入切・状態の置き場）で見直し、保持だけの回や完全を取りこぼす（code.md R4）。試験の間は空にして持つ。
        // 錠より前に戻す（宣言の順に落ちる）
        _env: crate::st55_tests::EnvRestore,
        _env_lock: std::sync::MutexGuard<'static, ()>,
    }

    pub(super) fn date(text: &str) -> NaiveDate {
        must(text.parse())
    }

    fn japan_date(time: DateTime<Utc>) -> NaiveDate {
        (time + chrono::TimeDelta::hours(9)).date_naive()
    }

    impl Wired {
        /// 保管庫を作って控え、組の日付 `dates` の完全の写しを置く（この回の前から保管庫にある写し）。
        #[allow(clippy::await_holding_lock)]
        pub(super) async fn new(name: &str, dates: &[&str]) -> Self {
            let env_lock = crate::st55_tests::env_lock();
            let env = crate::st55_tests::EnvRestore::save(&[
                "ASHIATO_SERVICE_MODE",
                "ASHIATO_SETTINGS_PATH",
            ]);
            std::env::remove_var("ASHIATO_SERVICE_MODE");
            std::env::remove_var("ASHIATO_SETTINGS_PATH");
            let site = Site::new().await;
            let (executable, url, password) = test_restic_target(name);
            let key = test_key();
            must(crate::offsite::key::write_stored_for_test(
                &site.path("state"),
                &key,
            ));
            let restic = Restic::new(
                &executable,
                &url,
                site.path("seed-cache"),
                &password,
                &key,
                &crate::offsite::restic::NEVER_STOPS,
            );
            must(restic.init());
            let id = must(restic.repository_id());
            must(target::record_repository(
                &site.path("state"),
                &url,
                Some(&id),
            ));
            for (index, date) in dates.iter().enumerate() {
                let source = site.path(&format!("seed-source-{index}"));
                must(std::fs::create_dir_all(&source));
                must(std::fs::write(
                    source.join("payload"),
                    format!("{name}-{index}"),
                ));
                must(restic.backup_with_options(
                    &source,
                    &[
                        "set=seeded".to_owned(),
                        "full".to_owned(),
                        format!("seq={}", index + 1),
                        "pg=17".to_owned(),
                    ],
                    at(&format!("{date}T00:00:00Z")),
                    None,
                ));
            }
            Self {
                site,
                restic,
                url,
                password,
                executable,
                _env: env,
                _env_lock: env_lock,
            }
        }

        /// 拠点外の送りを持つ設定（本番の設定の読み方のまま）。
        pub(super) fn config(&self) -> BackupConfig {
            let mut settings = self.site.settings();
            settings.insert("ASHIATO_OFFSITE_URL".into(), self.url.clone());
            settings.insert("ASHIATO_OFFSITE_PASSWORD".into(), self.password.clone());
            settings.insert(
                "ASHIATO_RESTIC".into(),
                self.executable.display().to_string(),
            );
            self.site.config_for(Channel::Official, &settings)
        }

        /// 予定の仕事を、日本時間 `at` に起こして最初の見直しを待つ。
        pub(super) async fn boot(&self, at: &str) -> Server<'_> {
            Server::boot_with(&self.site, at, self.config(), MaintenanceLock::default()).await
        }

        /// 予定を通さず、日本時間 `at` に 1 回取る（予定の仕事が起きる前の回）。
        pub(super) async fn earlier_round(&self, at: &str, kind: SetKind) {
            *must(self.site.now.lock()) = jst(at);
            must(run_once(&self.site.pool, &self.config(), kind, &self.site.clock()).await);
        }

        /// 取れない回にする（DB の写しが失敗する）。
        pub(super) fn make_copies_fail(&self) {
            self.site.tool_file("mode", "copy-fail");
        }

        pub(super) fn clock_jumps_in_backup_status(&self) -> usize {
            crate::backup::run::read_status(&self.config())
                .clock_jumps
                .len()
        }

        fn state(&self) -> PathBuf {
            self.site.path("state")
        }

        pub(super) fn jumps(&self) -> Vec<ClockAhead> {
            must(target::read_receipt(&self.state()))
                .map(|receipt| receipt.retention.clock_ahead)
                .unwrap_or_default()
        }

        /// 保管庫の完全の写しの日付（日本時間）。
        pub(super) fn dates(&self) -> Vec<NaiveDate> {
            let mut dates = must(self.restic.snapshots())
                .into_iter()
                .filter(|snapshot| {
                    snapshot
                        .tags
                        .as_ref()
                        .is_some_and(|tags| tags.iter().any(|tag| tag == "full"))
                })
                .filter_map(|snapshot| snapshot.time.map(japan_date))
                .collect::<Vec<_>>();
            dates.sort_unstable();
            dates
        }

        /// 拠点内の既定の置き場に確定した組があることを確かめる。
        pub(super) fn local_set_count(&self) -> usize {
            crate::backup::run::sets_in(&self.config().default_place()).len()
        }

        /// 保管庫に送りかけの区切りを置く。
        pub(super) fn seed_part(&self, day: &str, seq: u64) {
            let source = self.site.path("seed-part");
            must(std::fs::create_dir_all(&source));
            must(std::fs::write(source.join("payload"), b"part"));
            must(self.restic.backup_with_options(
                &source,
                &[
                    "set=interrupted".to_owned(),
                    "part".to_owned(),
                    "kind=media-1".to_owned(),
                    format!("seq={seq}"),
                    "pg=17".to_owned(),
                ],
                at(&format!("{day}T00:00:00Z")),
                None,
            ));
        }

        /// 保持規則上の「最後に送れた写し」を、既存の最古の完全に合わせる。
        pub(super) fn remember_oldest_as_last_sent(&self) {
            let snapshot = must(self.restic.snapshots())
                .into_iter()
                .filter(|snapshot| {
                    snapshot
                        .tags
                        .as_ref()
                        .is_some_and(|tags| tags.iter().any(|tag| tag == "full"))
                })
                .min_by_key(|snapshot| snapshot.time)
                .expect("完全の写しが必要");
            let mut receipt = must(target::read_receipt(&self.state())).expect("控えが必要");
            receipt.retention.last_sent_snapshot = snapshot.id;
            receipt.retention.last_sent_at = snapshot.time;
            must(target::write_receipt(&self.state(), &receipt));
        }

        pub(super) fn has_part_snapshot(&self) -> bool {
            must(self.restic.snapshots()).iter().any(|snapshot| {
                snapshot
                    .tags
                    .as_ref()
                    .is_some_and(|tags| tags.iter().any(|tag| tag == "part"))
            })
        }

        /// 送りの仕事（別のスレッド）の結果を、本当の時間で待つ。
        pub(super) async fn until(&self, what: &str, done: impl Fn(&Self) -> bool) {
            let started = Instant::now();
            while !done(self) {
                // 落ちたときに、送りの状態（送っている組・最後に送れた組・最後の失敗）を出す（review R105）
                assert!(
                    started.elapsed() < Duration::from_secs(120),
                    "{what} が来ない: {:?}",
                    status::read(&self.state())
                );
                must(
                    tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_millis(20)))
                        .await,
                );
            }
        }

        /// `day`（日本時間の日付）の組を送り終えた。
        pub(super) fn sent_on(&self, day: &str) -> bool {
            status::read(&self.state())
                .last_sent
                .is_some_and(|sent| japan_date(sent.started_at) == date(day))
        }

        pub(super) fn nothing_sent(&self) -> bool {
            status::read(&self.state()).last_sent.is_none()
        }

        /// 送りの restic を、旗のファイルがある間は繋がらない（`unreachable`）と答える包みに替える。
        /// 包みは呼ばれるたびに 1 行を残す。返すのは旗と呼び出しの記録の場所。
        #[cfg(unix)]
        pub(super) fn flaky_restic(&mut self) -> (PathBuf, PathBuf) {
            use std::os::unix::fs::PermissionsExt as _;
            let flag = self.site.path("restic-down");
            let calls = self.site.path("restic-calls");
            let wrapper = self.site.path("restic-flaky");
            must(std::fs::write(&flag, b""));
            must(std::fs::write(
                &wrapper,
                format!(
                    "#!/bin/sh\necho x >> '{}'\n[ -e '{}' ] && {{ echo 'dial tcp: connection refused' >&2; exit 1; }}\nexec '{}' \"$@\"\n",
                    calls.display(),
                    flag.display(),
                    self.executable.display()
                ),
            ));
            must(std::fs::set_permissions(
                &wrapper,
                std::fs::Permissions::from_mode(0o700),
            ));
            self.executable = wrapper;
            (flag, calls)
        }

        /// 引き継ぎのファイルで紙の鍵を渡し、サーバの起動の経路（鍵の読み込み）を通す。
        pub(super) fn enter_paper(&self, key: &crate::offsite::key::OffsiteKey) {
            let settings = self.site.path("settings");
            must(std::fs::create_dir_all(&settings));
            must(std::fs::write(
                settings.join("offsite-key.handoff"),
                format!("{}\n", key.as_str()),
            ));
            must(crate::offsite::key::load_or_import(
                &self.state(),
                &settings,
            ));
            assert!(!settings.join("offsite-key.handoff").exists());
        }

        /// 控え（`offsite\key.json`）の指紋。
        pub(super) fn copy_fingerprint(&self) -> String {
            let text = must(std::fs::read_to_string(
                self.state().join("offsite/key.json"),
            ));
            let value: serde_json::Value = must(serde_json::from_str(&text));
            value["fingerprint"].as_str().unwrap_or_default().to_owned()
        }

        /// 保管庫のスナップショットの数。
        pub(super) fn snapshot_count(&self) -> usize {
            must(self.restic.snapshots()).len()
        }

        /// 控えた保管庫の id と保管先（`offsite\state.json`）。
        pub(super) fn receipt_pair(&self) -> (String, String) {
            let receipt = must(must(target::read_receipt(&self.state())).ok_or("控えが無い"));
            (receipt.url, receipt.id)
        }

        pub(super) fn status_text(&self) -> String {
            status::read(&self.state()).status
        }

        pub(super) fn last_failure(&self) -> Option<status::OffsiteFailure> {
            status::read(&self.state()).last_failure
        }
    }
}

#[cfg(unix)]
use wired::{date, freeze, jst, Wired};

// Scenario: 時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない
#[tokio::test]
#[cfg(unix)]
async fn st31_wiring_clock_ahead_full_round_keeps_the_crossing_snapshots() {
    let w = Wired::new(
        "wiring-ahead-full",
        &["2025-11-30", "2025-12-07", "2026-11-29"],
    )
    .await;
    w.earlier_round("2026-12-05T02:00:00", SetKind::Full).await;
    let _hold = freeze();
    let mut server = w.boot("2027-12-05T01:58:00").await;

    server.run_until("2027-12-05T02:05:00").await;
    w.until("2027-12-05 の組の送り", |w| w.sent_on("2027-12-05"))
        .await;

    // restic は `--time` を端末の時刻帯で読むので、新しい写しの日付は 1 日までずれうる
    let dates = w.dates();
    assert_eq!(dates.len(), 3, "{dates:?}");
    assert_eq!(dates[..2], [date("2025-12-07"), date("2026-11-29")]);
    assert!(dates[2] >= date("2027-12-04"), "{dates:?}");
}

#[tokio::test]
#[cfg(unix)]
async fn st31_wiring_clock_ahead_incremental_round_is_recorded_without_sending() {
    let w = Wired::new("wiring-ahead-incremental", &["2025-12-07"]).await;
    w.earlier_round("2026-11-29T02:00:00", SetKind::Full).await;
    let _hold = freeze();
    let mut server = w.boot("2026-12-03T01:58:00").await;

    server.run_until("2026-12-03T02:05:00").await;
    w.until("控えへの 1 件", |w| !w.jumps().is_empty()).await;

    let jumps = w.jumps();
    assert_eq!(jumps.len(), 1);
    assert_eq!(jumps[0].previous, date("2026-11-29"));
    assert_eq!(jumps[0].current, date("2026-12-03"));
    assert_eq!(jumps[0].extra_days, 3);
    assert!(w.nothing_sent(), "増分の回は送らない");
    assert_eq!(w.dates(), vec![date("2025-12-07")]);
}

#[tokio::test]
#[cfg(unix)]
async fn st31_wiring_clock_ahead_failed_round_is_recorded() {
    let w = Wired::new("wiring-ahead-failed", &["2025-12-07"]).await;
    w.earlier_round("2026-11-29T02:00:00", SetKind::Full).await;
    w.make_copies_fail();
    let _hold = freeze();
    let mut server = w.boot("2026-12-03T01:58:00").await;

    server.run_until("2026-12-03T02:05:00").await;
    w.until("控えへの 1 件", |w| !w.jumps().is_empty()).await;

    let jumps = w.jumps();
    assert_eq!(jumps[0].previous, date("2026-11-29"));
    assert_eq!(jumps[0].current, date("2026-12-03"));
    assert!(w.nothing_sent());
}

#[tokio::test]
#[cfg(unix)]
async fn st31_wiring_clock_jumps_in_the_backup_status_are_added_at_startup() {
    let w = Wired::new("wiring-startup", &["2025-12-07"]).await;
    w.earlier_round("2026-11-29T02:00:00", SetKind::Full).await;
    w.earlier_round("2026-12-03T02:00:00", SetKind::Full).await;
    assert_eq!(
        w.clock_jumps_in_backup_status(),
        1,
        "ST30 が送りより前に status.json へ書いた件"
    );
    assert!(w.jumps().is_empty());
    let _hold = freeze();

    let _server = w.boot("2026-12-03T03:00:00").await;

    let jumps = w.jumps();
    assert_eq!(jumps.len(), 1);
    assert_eq!(jumps[0].previous, date("2026-11-29"));
    assert_eq!(jumps[0].current, date("2026-12-03"));
    assert_eq!(jumps[0].extra_days, 3);
}

// Scenario: 時計が戻ったら、守りで足す日数も戻る
#[tokio::test]
#[cfg(unix)]
async fn st31_wiring_clock_behind_incremental_round_reduces_the_extra_days() {
    let w = Wired::new("wiring-behind", &["2025-11-30", "2025-12-07"]).await;
    w.earlier_round("2026-11-29T02:00:00", SetKind::Full).await;
    w.earlier_round("2026-12-01T02:00:00", SetKind::Incremental)
        .await;
    let _hold = freeze();
    let mut server = w.boot("2026-12-04T01:58:00").await;
    server.run_until("2026-12-04T02:05:00").await;
    w.until("先へ進んだ件", |w| !w.jumps().is_empty()).await;
    let jump = &w.jumps()[0];
    assert_eq!(jump.previous, date("2026-12-01"));
    assert_eq!(jump.current, date("2026-12-04"));
    assert_eq!(jump.extra_days, 2);

    server.tick(jst("2026-12-02T02:00:00")).await;
    w.until("戻った回の減らし", |w| w.jumps()[0].extra_days < 2)
        .await;

    assert_eq!(w.jumps()[0].extra_days, 0);
    assert!(w.nothing_sent(), "増分の回は送らない");
}

// Scenario: 失敗した回は 1 時間空けて試し直す
#[tokio::test]
#[cfg(unix)]
async fn st31_wiring_failed_send_is_retried_after_an_hour_without_a_new_full() {
    let mut w = Wired::new("wiring-retry", &[]).await;
    let (flag, calls) = w.flaky_restic();
    let _hold = freeze();
    let mut server = w.boot("2026-12-03T01:58:00").await;

    // 2:00 の完全を取り、送りは rest-server が見えずに落ちる
    server.run_until("2026-12-03T02:05:00").await;
    w.until("送りの失敗", |w| w.last_failure().is_some()).await;
    let failed = must(w.last_failure().ok_or("失敗が無い"));
    assert_eq!(
        failed.kind,
        crate::offsite::status::OffsiteFailureKind::Unreachable
    );
    assert!(w.nothing_sent());
    // rest-server が戻った。次の完全（次の日曜）は待たない
    must(fs::remove_file(&flag));
    let count =
        |path: &std::path::Path| fs::read_to_string(path).map_or(0, |text| text.lines().count());

    // 59 分では送りにいかない
    server
        .tick(failed.at + chrono::TimeDelta::minutes(59))
        .await;
    let before = count(&calls);
    must(tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_millis(500))).await);
    assert_eq!(count(&calls), before, "59 分で restic を起こした");
    assert!(w.nothing_sent());

    // 61 分で送りにいき、送れる
    server
        .tick(failed.at + chrono::TimeDelta::minutes(61))
        .await;
    w.until("試し直しの送り", |w| w.sent_on("2026-12-03")).await;
    assert!(count(&calls) > before);
}

// Scenario: 拠点外を切ると、毎週の完全が取れても送らない
#[tokio::test]
#[cfg(unix)]
async fn ch45_offsite_disabled_full_is_not_sent() {
    let w = Wired::new("ch45-disabled-full", &[]).await;
    let mut controls = crate::backup::controls::Controls::default();
    controls.offsite.enabled = false;
    crate::backup::controls::write(&w.config().controls_file(), &controls).unwrap();
    let _hold = freeze();
    let mut server = w.boot("2026-12-06T01:58:00").await;
    server.run_until("2026-12-06T02:05:00").await;
    assert!(w.nothing_sent());
    assert_eq!(w.snapshot_count(), 0);
    assert_eq!(w.local_set_count(), 1, "拠点外を切っても拠点内の完全は取る");
}

// Scenario: 拠点内だけを切ると、拠点外へ送るためだけに完全を取らない
#[tokio::test]
#[cfg(unix)]
async fn ch45_offsite_does_not_take_a_full_when_local_is_disabled() {
    let w = Wired::new("ch45-local-disabled", &[]).await;
    let mut controls = crate::backup::controls::Controls::default();
    controls.local.enabled = false;
    crate::backup::controls::write(&w.config().controls_file(), &controls).unwrap();
    let _hold = freeze();
    let mut server = w.boot("2026-12-06T01:58:00").await;
    server.tick(jst("2026-12-06T02:05:00")).await;
    server.tick(jst("2026-12-13T02:05:00")).await;
    assert!(w.nothing_sent());
    assert!(w.dates().is_empty());
}

// Scenario: 拠点外を入れ直すと、まだ送っていない最新の完全を送る
#[tokio::test]
#[cfg(unix)]
async fn ch45_offsite_reenabled_sends_the_latest_unsent_full() {
    let w = Wired::new("ch45-reenabled-latest", &[]).await;
    let mut controls = crate::backup::controls::Controls::default();
    controls.offsite.enabled = false;
    crate::backup::controls::write(&w.config().controls_file(), &controls).unwrap();
    w.earlier_round("2026-11-29T02:00:00", SetKind::Full).await;
    w.earlier_round("2026-12-06T02:00:00", SetKind::Full).await;
    let _hold = freeze();
    let mut server = w.boot("2026-12-06T03:00:00").await;
    assert!(w.nothing_sent(), "切っている間は起動しても送らない");
    controls.offsite.enabled = true;
    crate::backup::controls::write(&w.config().controls_file(), &controls).unwrap();
    server.tick(jst("2026-12-06T03:01:00")).await;
    w.until("入れ直した後の最新の完全の送り", |w| {
        w.sent_on("2026-12-06")
    })
    .await;
    assert_eq!(w.dates().len(), 1);
}

// Scenario: 拠点外を切っている間も、12 か月より古いスナップショットは外れる
#[tokio::test]
#[cfg(unix)]
async fn ch45_offsite_disabled_retention_prunes_old_fulls() {
    let w = Wired::new(
        "ch45-retention-old",
        &["2025-11-01", "2025-12-22", "2026-01-01", "2026-02-01"],
    )
    .await;
    let mut controls = crate::backup::controls::Controls::default();
    controls.offsite.enabled = false;
    crate::backup::controls::write(&w.config().controls_file(), &controls).unwrap();
    let _hold = freeze();
    let _server = w.boot("2026-12-21T02:05:00").await;
    w.until("切断中の保持", |w| w.snapshot_count() == 3).await;
    assert!(!w.dates().contains(&date("2025-11-01")));
}

// Scenario: 時計が最後に送れた組より前に戻った日は、拠点外のスナップショットを外さない
#[tokio::test]
#[cfg(unix)]
async fn ch45_offsite_disabled_retention_keeps_snapshots_when_clock_behind() {
    let w = Wired::new("ch45-retention-behind", &["2026-12-20", "2026-12-21"]).await;
    let mut controls = crate::backup::controls::Controls::default();
    controls.offsite.enabled = false;
    crate::backup::controls::write(&w.config().controls_file(), &controls).unwrap();
    let before = w.snapshot_count();
    let sent_at = at("2026-12-20T00:00:00Z");
    crate::offsite::status::write(
        &w.config().offsite.state_dir,
        &crate::offsite::status::OffsiteStatusRecord {
            last_sent: Some(crate::offsite::status::OffsiteSent {
                name: "20261220T000000Z-full".to_owned(),
                started_at: sent_at,
                finished_at: sent_at,
            }),
            ..Default::default()
        },
    )
    .unwrap();
    let _hold = freeze();
    let _server = w.boot("2026-12-15T02:05:00").await;
    w.until("時計が戻った保持", |w| {
        crate::offsite::status::read(&w.config().offsite.state_dir)
            .last_retention_only
            .is_some()
    })
    .await;
    assert_eq!(w.snapshot_count(), before);
}

// Scenario: 拠点外を切っている間に、送りかけの区切りが外れる
#[tokio::test]
#[cfg(unix)]
async fn ch45_offsite_disabled_retention_prunes_interrupted_parts() {
    let w = Wired::new("ch45-retention-part", &["2026-01-01"]).await;
    w.seed_part("2026-12-21", 2);
    let mut controls = crate::backup::controls::Controls::default();
    controls.offsite.enabled = false;
    crate::backup::controls::write(&w.config().controls_file(), &controls).unwrap();
    let _hold = freeze();
    let _server = w.boot("2026-12-21T02:05:00").await;
    w.until("送りかけの区切りの保持", |w| {
        w.snapshot_count() == 1
    })
    .await;
    assert!(!w.has_part_snapshot());
}

// Scenario: 拠点外を切っていても、最後に送れたスナップショットは消えない
#[tokio::test]
#[cfg(unix)]
async fn ch45_offsite_disabled_retention_keeps_the_last_sent_snapshot() {
    let w = Wired::new("ch45-retention-last-sent", &["2025-11-01", "2025-12-22"]).await;
    let mut controls = crate::backup::controls::Controls::default();
    controls.offsite.enabled = false;
    crate::backup::controls::write(&w.config().controls_file(), &controls).unwrap();
    w.remember_oldest_as_last_sent();
    let mut sender = crate::offsite::sender::Sender::new(w.config().offsite).unwrap();
    sender.retain_only(at("2026-12-21T17:05:00Z")).unwrap();
    assert!(w.dates().contains(&date("2025-11-01")));
}

// Scenario: 拠点外を切っている間に送り先に届かなければ、何も外さずに次の日にまた試す
#[tokio::test]
#[cfg(unix)]
async fn ch45_offsite_disabled_retention_retries_after_unreachable() {
    let mut w = Wired::new("ch45-retention-unreachable", &["2025-11-01"]).await;
    let (flag, calls) = w.flaky_restic();
    let mut controls = crate::backup::controls::Controls::default();
    controls.offsite.enabled = false;
    crate::backup::controls::write(&w.config().controls_file(), &controls).unwrap();
    let _hold = freeze();
    let mut server = w.boot("2026-12-21T01:58:00").await;
    server.run_until("2026-12-21T02:05:00").await;
    w.until("保持の接続失敗", |w| {
        w.last_failure().is_some_and(|failure| {
            failure.kind == crate::offsite::status::OffsiteFailureKind::Unreachable
        })
    })
    .await;
    let first_calls = fs::read_to_string(&calls).unwrap().lines().count();
    assert_eq!(w.snapshot_count(), 1, "届かない日は何も外さない");

    fs::remove_file(flag).unwrap();
    server.tick(jst("2026-12-22T02:05:00")).await;
    w.until("次日の保持", |w| {
        crate::offsite::status::read(&w.config().offsite.state_dir)
            .last_retention_only
            .is_some_and(|at| crate::backup::plan::japan_date(at) == date("2026-12-22"))
    })
    .await;
    let second_calls = fs::read_to_string(&calls).unwrap().lines().count();
    assert!(
        second_calls > first_calls,
        "次日にもう一度送り先を確かめていない"
    );
}

// Scenario: 送っている途中に拠点外を切っても、今の区切りは止めず、次の区切りを送らない
// Scenario: 止まった送りの続きも、切っている間は送らない
#[tokio::test]
#[cfg(unix)]
async fn ch45_offsite_disabled_does_not_resume_an_interrupted_send() {
    let w = Wired::new("ch45-disabled-interrupted", &["2026-12-06"]).await;
    let mut controls = crate::backup::controls::Controls::default();
    controls.offsite.enabled = false;
    crate::backup::controls::write(&w.config().controls_file(), &controls).unwrap();
    crate::offsite::status::write(
        &w.config().offsite.state_dir,
        &crate::offsite::status::OffsiteStatusRecord {
            sending: Some(crate::offsite::status::OffsiteSending {
                name: "20261206T020000Z-full".to_owned(),
                completed_parts: 1,
            }),
            ..Default::default()
        },
    )
    .unwrap();
    let _hold = freeze();
    let _server = w.boot("2026-12-07T02:05:00").await;
    assert!(w.nothing_sent());
    assert_eq!(w.snapshot_count(), 1);
}

// Scenario: 取り違えた紙の間は送らず、保管庫の id と保管先を変えない
// Scenario: 取り違えた紙の後に正しい紙を入れ直すと、元の保管庫へ送りが戻る
#[tokio::test]
#[cfg(unix)]
async fn st31_key_reenter_wrong_paper_stops_sending_and_the_right_paper_restores_it() {
    let w = Wired::new("reenter", &[]).await;
    let (right, wrong) = (test_key(), key::OffsiteKey::generate());
    let _hold = freeze();

    // 正しい紙で保管庫へ 1 回送る
    w.boot("2026-11-29T01:58:00")
        .await
        .run_until("2026-11-29T02:05:00")
        .await;
    w.until("最初の送り", |w| w.sent_on("2026-11-29")).await;
    let (receipt, snapshots) = (w.receipt_pair(), w.snapshot_count());
    assert!(snapshots >= 1);

    // 取り違えた紙を入れる。控えはその紙の指紋になり、送りは repo_mismatch で止まる
    w.enter_paper(&wrong);
    assert_eq!(w.copy_fingerprint(), wrong.fingerprint());
    w.boot("2026-12-06T01:58:00")
        .await
        .run_until("2026-12-06T02:05:00")
        .await;
    w.until("取り違えの失敗", |w| {
        w.last_failure()
            .is_some_and(|f| f.kind == crate::offsite::status::OffsiteFailureKind::RepoMismatch)
    })
    .await;
    assert_eq!(w.snapshot_count(), snapshots, "取り違えた紙で送った");
    assert_eq!(w.receipt_pair(), receipt, "保管庫の控えが変わった");

    // 正しい紙を入れ直すと、元の保管庫へ送りが戻る。起き直した最初の見直しで、取り違えの間に送れなかった
    // 完全（12-06）を試し直す（前の失敗から 1 時間を過ぎている）。その送りを待ってから次の回へ進める
    // （回の完全が試し直しの途中にできると、試し直しが新しい完全へ移り、回の知らせが同じ組をもう一度送るので、
    // 数えるときに送りが重なる。review R105）
    w.enter_paper(&right);
    assert_eq!(w.copy_fingerprint(), right.fingerprint());
    let mut server = w.boot("2026-12-13T01:58:00").await;
    w.until("入れ直した後の試し直しの送り", |w| {
        w.sent_on("2026-12-06")
    })
    .await;
    assert_eq!(w.snapshot_count(), snapshots + 1);
    assert_eq!(w.receipt_pair(), receipt);
    assert_eq!(w.status_text(), "ok");
    server.run_until("2026-12-13T02:05:00").await;
    w.until("入れ直した後の送り", |w| w.sent_on("2026-12-13"))
        .await;
    assert_eq!(w.snapshot_count(), snapshots + 2);
    assert_eq!(w.receipt_pair(), receipt);
    assert_eq!(w.status_text(), "ok");
}

fn dirs() -> (TempDir, std::path::PathBuf, std::path::PathBuf) {
    let root = must(tempfile::tempdir());
    let state = root.path().join("state");
    let settings = root.path().join("settings");
    must(fs::create_dir_all(&settings));
    (root, state, settings)
}

fn test_restic_target(name: &str) -> (std::path::PathBuf, String, String) {
    static REPOSITORY_SEQUENCE: AtomicUsize = AtomicUsize::new(0);
    let executable =
        std::env::var_os("ASHIATO_TEST_RESTIC").expect("ST31 の rest-server 環境が必要です");
    let base = std::env::var("ASHIATO_TEST_REST_URL").expect("ST31 の rest-server 環境が必要です");
    let password =
        std::env::var("ASHIATO_TEST_REST_PASSWORD").expect("ST31 の rest-server 環境が必要です");
    (
        std::path::PathBuf::from(executable),
        format!(
            "{base}/{name}-{}-{}",
            std::process::id(),
            REPOSITORY_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ),
        password,
    )
}

fn test_key() -> OffsiteKey {
    must(OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ"))
}

// Scenario: 鍵は 32 文字で、紛れる文字を持たない
#[test]
fn st31_key_is_32_crockford_characters_without_confusables() {
    let key = OffsiteKey::generate();
    assert_eq!(key.as_str().len(), 32);
    assert!(key
        .as_str()
        .chars()
        .all(|character| "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(character)));
    assert_eq!(key, must(OffsiteKey::parse(key.as_str())));
}

#[test]
fn st31_key_handoff_is_imported_and_removed_after_matching_readback() {
    let (_root, state, settings) = dirs();
    let key = OffsiteKey::generate();
    let handoff = settings.join("offsite-key.handoff");
    must(fs::write(
        &handoff,
        format!("{}\n", key.as_str().to_lowercase()),
    ));

    let loaded = must(key::load_or_import(&state, &settings));

    assert_eq!(loaded, Some(key.clone()));
    assert!(!handoff.exists());
    assert_eq!(must(key::read_stored(&state)), Some(key.clone()));
    assert_eq!(
        must(fs::read_to_string(state.join("offsite/key.json"))),
        format!("{{\"fingerprint\":\"{}\"}}\n", key.fingerprint())
    );
}

// Scenario: サーバは控えと違う紙の引き継ぎを取り込むと、控えをその紙の指紋に替え、保管先を変えない
#[test]
fn st31_key_handoff_replaces_an_existing_key_after_matching_readback() {
    let (_root, state, settings) = dirs();
    let handoff = settings.join("offsite-key.handoff");
    let (key, old) = (OffsiteKey::generate(), OffsiteKey::generate());
    let server_json = settings.join("server.json");
    let before = r#"{"ASHIATO_OFFSITE_URL":"rest:http://node:8000/a"}"#;
    must(fs::write(&server_json, before));
    // 控えは鍵 A（old）の指紋
    must(key::write_stored_for_test(&state, &old));
    must(key::load_or_import(&state, &settings));
    assert!(must(fs::read_to_string(state.join("offsite/key.json"))).contains(&old.fingerprint()));

    // 鍵 B（key）の引き継ぎを取り込むと、控えは鍵 B の指紋に替わる
    must(fs::write(&handoff, key.as_str()));
    assert_eq!(
        must(key::load_or_import(&state, &settings)),
        Some(key.clone())
    );
    assert!(!handoff.exists());
    assert_eq!(
        must(fs::read_to_string(state.join("offsite/key.json"))),
        format!("{{\"fingerprint\":\"{}\"}}\n", key.fingerprint())
    );
    assert_ne!(key.fingerprint(), old.fingerprint());
    assert_eq!(must(fs::read_to_string(&server_json)), before);
}

#[test]
fn st31_key_import_rejects_a_real_readback_mismatch() {
    let expected = OffsiteKey::generate();
    let readback = OffsiteKey::generate();
    let written = std::cell::Cell::new(false);
    let imported = key::import_handoff_with_for_test(
        &expected,
        || Ok(Some(readback.clone())),
        |_| {
            written.set(true);
            Ok(())
        },
    );
    assert!(!must(imported));
    assert!(written.get());
}

#[test]
fn st31_key_import_error_removes_an_old_fingerprint() {
    let (_root, state, settings) = dirs();
    must(fs::create_dir_all(state.join("offsite")));
    must(fs::write(state.join("offsite/key.json"), "old"));
    must(fs::create_dir(settings.join("offsite-key.handoff")));

    assert!(key::load_or_import(&state, &settings).is_err());
    assert!(!state.join("offsite/key.json").exists());
}

#[test]
fn st31_key_parser_accepts_case_and_separators_but_rejects_confusables() {
    let key = must(OffsiteKey::parse("0123-4567 89ab-cdef ghjk-mnpq rstv-wxyz"));
    assert_eq!(key.as_str(), "0123456789ABCDEFGHJKMNPQRSTVWXYZ");
    assert!(OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYI").is_err());
}

// Scenario: restic の引数にパスワードと鍵が無い
#[test]
fn st31_restic_does_not_put_secrets_in_arguments() {
    let root = must(tempfile::tempdir());
    let (executable, repository, password) = test_restic_target("args");
    let key = test_key();
    let runner = Restic::new(
        &executable,
        &repository,
        root.path().join("cache"),
        &password,
        &key,
        &crate::offsite::restic::NEVER_STOPS,
    );

    must(runner.init());
    must(runner.snapshots());
}

// Scenario: 止まった送りのロックは、次の送りの前に外れる
#[test]
fn st31_restic_unlock_runs_before_send() {
    let root = must(tempfile::tempdir());
    let (executable, repository, password) = test_restic_target("unlock");
    let key = test_key();
    let runner = Restic::new(
        &executable,
        &repository,
        root.path().join("cache"),
        &password,
        &key,
        &crate::offsite::restic::NEVER_STOPS,
    );
    must(runner.init());
    let source = root.path().join("source");
    must(fs::create_dir(&source));
    must(fs::write(
        source.join("value"),
        vec![b'x'; 16 * 1024 * 1024],
    ));
    let mut interrupted = Command::new(&executable)
        .args(["-r", &repository, "backup"])
        .arg(&source)
        .env("RESTIC_PASSWORD", key.as_str())
        .env("RESTIC_REST_USERNAME", "ashiato")
        .env("RESTIC_REST_PASSWORD", &password)
        .spawn()
        .expect("restic backup を起こせない");
    std::thread::sleep(Duration::from_millis(100));
    must(interrupted.kill());
    let _ = interrupted.wait();
    must(runner.backup(&source));
    must(runner.prune());
}

#[test]
fn st31_restic_failure_maps_exit_code_without_exposing_stderr() {
    assert_eq!(
        ResticFailure::from_exit_code(3),
        ResticFailure::SourceUnreadable
    );
    assert_eq!(
        ResticFailure::from_exit_code(10),
        ResticFailure::RepoMissing
    );
    assert_eq!(ResticFailure::from_exit_code(1), ResticFailure::SendFailed);
}

#[derive(Debug)]
struct FakeResolver(Vec<IpAddr>);
impl target::Resolver for FakeResolver {
    fn resolve(&self, _host: &str, _port: u16) -> std::io::Result<Vec<IpAddr>> {
        Ok(self.0.clone())
    }
}

fn private_v4(last: u8) -> IpAddr {
    let (network, _) = nets::DEFAULT_IPV4;
    let mut octets = network.octets();
    octets[3] = last;
    IpAddr::V4(Ipv4Addr::from(octets))
}

// Scenario: 私設網の外のIP アドレスには送らない
#[test]
fn st31_target_rejects_an_address_outside_the_private_network() {
    let resolver = FakeResolver(vec![IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10))]);
    assert!(!must(target::all_addresses_are_private(
        &resolver, "keep", 8000
    )));
}

// Scenario: 私設網の中のIP アドレスには送る
#[test]
fn st31_target_accepts_an_address_inside_the_private_network() {
    let resolver = FakeResolver(vec![private_v4(10)]);
    assert!(must(target::all_addresses_are_private_in(
        &resolver,
        "keep",
        8000,
        &[(IpAddr::V4(nets::DEFAULT_IPV4.0), nets::DEFAULT_IPV4.1)],
    )));
}

// Scenario: 名前の 1 つでも私設網の外を指せば送らない
#[test]
fn st31_target_rejects_when_one_resolved_address_is_public() {
    let resolver = FakeResolver(vec![
        private_v4(10),
        IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7)),
    ]);
    assert!(!must(target::all_addresses_are_private_in(
        &resolver,
        "keep",
        8000,
        &[(IpAddr::V4(nets::DEFAULT_IPV4.0), nets::DEFAULT_IPV4.1)],
    )));
}

// Scenario: 初めて繋ぐと保管庫を作り、id を控える
#[test]
fn st31_target_receipt_round_trips_url_and_id() {
    let root = must(tempfile::tempdir());
    let receipt = target::RepositoryReceipt {
        url: "rest:http://keep/ashiato".into(),
        id: "repo-id".into(),
        retention: Default::default(),
    };
    assert_eq!(
        must(target::record_repository(
            root.path(),
            &receipt.url,
            Some(&receipt.id)
        )),
        target::RepositoryAction::Use
    );
    assert_eq!(must(target::read_receipt(root.path())), Some(receipt));
}

// Scenario: 別の保管庫を指していれば送らない
#[test]
fn st31_target_detects_a_different_repository_id() {
    let receipt = target::RepositoryReceipt {
        url: "rest:http://keep/ashiato".into(),
        id: "one".into(),
        retention: Default::default(),
    };
    assert_eq!(
        target::repository_action(Some(&receipt), &receipt.url, Some("two")),
        target::RepositoryAction::Mismatch
    );
}

// Scenario: 保管庫が見えなければ作り直さずに送りを止め、repo_missing を残す
#[test]
fn st31_target_missing_receipt_is_not_created_implicitly() {
    let root = must(tempfile::tempdir());
    assert_eq!(must(target::read_receipt(root.path())), None);
    assert_eq!(
        target::repository_action(
            Some(&target::RepositoryReceipt {
                url: "rest:http://keep/ashiato".into(),
                id: "one".into(),
                retention: Default::default(),
            }),
            "rest:http://keep/ashiato",
            None
        ),
        target::RepositoryAction::Missing
    );
}

// Scenario: 見えなかった保管庫が戻れば、元の保管庫へ送る
#[test]
fn st31_target_same_receipt_url_is_eligible_after_a_retry() {
    let receipt = target::RepositoryReceipt {
        url: "rest:http://keep/ashiato".into(),
        id: "one".into(),
        retention: Default::default(),
    };
    assert!(target::receipt_matches(Some(&receipt), &receipt.url));
    assert_eq!(
        target::repository_action(Some(&receipt), &receipt.url, Some("one")),
        target::RepositoryAction::Use
    );
}

// Scenario: 控えを外した後は、保管庫が無ければ新しく作って送る
#[test]
fn st31_target_removes_a_receipt_for_a_new_repository() {
    let (root, state, settings) = dirs();
    let receipt = target::RepositoryReceipt {
        url: "rest:http://keep/ashiato".into(),
        id: "one".into(),
        retention: Default::default(),
    };
    must(target::write_receipt(&state, &receipt));
    must(fs::write(
        settings.join("offsite-repo-new.request"),
        "new\n",
    ));
    assert_eq!(
        must(target::consume_new_repository_request(&state, &settings)),
        Some(receipt)
    );
    assert_eq!(must(target::read_receipt(&state)), None);
    assert!(!settings.join("offsite-repo-new.request").exists());
    assert!(!root.path().join("state/offsite/state.json").exists());
}

// Scenario: 保管先の URL を替えると、新しい場所に初めて繋ぐのと同じに扱う
#[test]
fn st31_target_detects_a_changed_repository_url() {
    let receipt = target::RepositoryReceipt {
        url: "rest:http://keep/ashiato".into(),
        id: "one".into(),
        retention: Default::default(),
    };
    assert!(!target::receipt_matches(
        Some(&receipt),
        "rest:http://new/ashiato"
    ));
    assert_eq!(
        target::repository_action(Some(&receipt), "rest:http://new/ashiato", None),
        target::RepositoryAction::Create
    );
}
