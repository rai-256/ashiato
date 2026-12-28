// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! バックアップの状態を画面向けに読み出す口 `GET /backup-status`（ST30 / design D16・D28（仮））。
//!
//! 状態の記録 `status.json` と組の置き場の目録を読むだけで、何も書かない。
//! 返すのは時刻・数・大きさと閉じた語だけ（場所・ファイルの名前・誤りの本文は欄に無い）。

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::{extract::State, Json};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;

use super::alert::ManifestTimes;
use super::files::tree_bytes;
use super::plan::{SetKind, SetName, DEFAULT_MARK};
use super::run::{
    place_of, set_folders, taken_at_in_place, BackupConfig, LastFailure, ManifestStamp, PlaceAt,
    RetentionOnly, RetentionSkipped, StatusRecord,
};
use crate::offsite::status::{
    self as offsite_state, OffsiteFailure, OffsitePruneSkipped, OffsiteSending, OffsiteSent,
};
use crate::update_status::{read_bounded, ReadFileError};

/// これより大きい状態の記録は読まない。
const MAX_STATUS_JSON_BYTES: usize = 1024 * 1024;

/// 数えた組の大きさの控え。組は取れた後に変わらないので、目録が書き換わらない限り数え直さない。
/// 同時の要求は 1 つずつ数える（同じ組を重ねて歩かない。code.md R31）。
pub(super) type SizeCache = Arc<tokio::sync::Mutex<HashMap<PathBuf, Counted>>>;

/// 1 つの組を数えた結果。
#[derive(Debug, Clone)]
pub(super) struct Counted {
    stamp: ManifestStamp,
    /// 目録の置き場の印。目録を読めない組は控えない（次の要求で読み直す。code.md R33）。
    place: String,
    bytes: u64,
}

/// 状態の口の応答（欄と語は spec「バックアップの状態を、画面のログインが要る口とログで読める」）。
#[derive(Debug, Default, Serialize, utoipa::ToSchema)]
pub struct BackupStatus {
    pub local: LocalBackupStatus,
    /// 最後に取れた組。
    pub last_success: Option<BackupSuccess>,
    /// 最後の失敗。
    pub last_failure: Option<LastFailure>,
    /// 残っている組。
    pub sets: BackupSets,
    /// 最後に古い組を消さなかった回。
    pub retention_skipped: Option<RetentionSkipped>,
    /// 写しの無い書庫の確認待ちの数。数えられなければ空。
    pub missing_archive_copies: Option<u64>,
    /// 最後に選んだ置き場に届かなかった回。置き場を選んでいなければ空。
    pub chosen_unavailable: Option<BackupChosenUnavailable>,
    /// 拠点外へ送った状態。
    pub offsite: OffsiteStatus,
    /// 戻せるかの試し（#610）。
    pub restore_trial: crate::offsite::trial::RestoreTrialStatus,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct OffsiteStatus {
    pub enabled: bool,
    pub off_since: Option<DateTime<Utc>>,
    pub last_retention_only: Option<RetentionOnlyStatus>,
    pub status: String,
    pub last_sent: Option<OffsiteSent>,
    pub sending: Option<OffsiteSending>,
    pub last_failure: Option<OffsiteFailure>,
    pub snapshots: u64,
    pub repository_bytes: u64,
    pub prune_skipped: Option<OffsitePruneSkipped>,
    pub estimated_monthly_cost_yen: u64,
    pub cost_over_limit: bool,
    pub key_fingerprint: Option<String>,
    pub local_encryption: bool,
}

impl Default for OffsiteStatus {
    fn default() -> Self {
        Self {
            enabled: true,
            off_since: None,
            last_retention_only: None,
            status: "not_configured".to_owned(),
            last_sent: None,
            sending: None,
            last_failure: None,
            snapshots: 0,
            repository_bytes: 0,
            prune_skipped: None,
            estimated_monthly_cost_yen: 0,
            cost_over_limit: false,
            key_fingerprint: None,
            local_encryption: false,
        }
    }
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct LocalBackupStatus {
    pub enabled: bool,
    pub off_since: Option<DateTime<Utc>>,
    pub schedule: Option<serde_json::Value>,
    pub next_due: Option<DateTime<Utc>>,
    pub taking: Option<DateTime<Utc>>,
    pub now_pending: bool,
    pub last_retention_only: Option<RetentionOnlyStatus>,
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct RetentionOnlyStatus {
    pub at: DateTime<Utc>,
    pub deleted: u64,
    pub reason: Option<String>,
}

fn retention_only(value: RetentionOnly) -> RetentionOnlyStatus {
    RetentionOnlyStatus {
        at: value.at,
        deleted: value.deleted,
        reason: value.reason.map(|reason| reason.as_str().to_owned()),
    }
}

impl Default for LocalBackupStatus {
    fn default() -> Self {
        Self {
            enabled: true,
            off_since: None,
            schedule: None,
            next_due: None,
            taking: None,
            now_pending: false,
            last_retention_only: None,
        }
    }
}

/// 最後に取れた組。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct BackupSuccess {
    pub at: DateTime<Utc>,
    pub kind: SetKind,
    pub place: BackupPlace,
}

/// 組の置き場。
#[derive(Debug, Clone, Copy, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BackupPlace {
    /// 既定の置き場。
    Default,
    /// 本人が選んだ置き場。
    Chosen,
}

/// その回に読める置き場の、取れた組の数と大きさの合計。
#[derive(Debug, Default, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct BackupSets {
    pub count: u64,
    /// 組ごとのファイルの大きさの和（spec「状態の組の数と大きさの合計」）。完全の組どうしが共有する
    /// 原本（ハードリンク）は組ごとに数えるので、ドライブで占める大きさより大きくなりうる（code.md R13）。
    pub bytes: u64,
}

/// 設定を読み直しても、状態の口が持つ組の大きさの控えは引き継ぐ。
pub(crate) fn retain_size_cache(config: &mut BackupConfig, previous: &BackupConfig) {
    config.sizes = previous.sizes.clone();
}

/// 選んだ置き場に届かなかった回。
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct BackupChosenUnavailable {
    pub at: DateTime<Utc>,
}

#[utoipa::path(get, path = "/backup-status", operation_id = "getBackupStatus", responses((status = 200, description = "バックアップの状態", body = BackupStatus)))]
pub async fn get(State(app): State<crate::App>) -> Json<BackupStatus> {
    let Some(config) = super::settings::current_config(&app)
        .await
        .or_else(|| app.backup.clone())
    else {
        return Json(BackupStatus::default());
    };
    let missing_archive_copies = missing_archive_copies(&app.pool).await;
    let mut sizes = config.sizes.clone().lock_owned().await;
    let config_for_places = config.clone();
    let mut status =
        tokio::task::spawn_blocking(move || read_places(&config_for_places, &mut sizes))
            .await
            .unwrap_or_else(|_| {
                tracing::warn!(
                    kind = "backup_status_unreadable",
                    "バックアップの状態を読めない"
                );
                BackupStatus::default()
            });
    status.missing_archive_copies = missing_archive_copies;
    let controls = super::controls::read_or_default(&config.controls_file()).ok();
    let record = read_record(&config);
    let progress = match &app.backup_state {
        super::BackupState::Running(progress) => progress.lock().ok().and_then(|p| p.running_since),
        _ => None,
    };
    let now = app.now();
    let next_due = controls.as_ref().and_then(|controls| {
        if !controls.local.enabled {
            return None;
        }
        let due = super::plan::last_due(now, controls.schedule(), app.channel)?;
        Some(due + chrono::TimeDelta::hours(controls.frequency.hours() as i64))
    });
    status.local = LocalBackupStatus {
        enabled: controls.as_ref().is_none_or(|c| c.local.enabled),
        off_since: controls.as_ref().and_then(|c| c.local.off_since),
        schedule: controls
            .as_ref()
            .and_then(|c| serde_json::to_value(c.schedule()).ok()),
        next_due,
        taking: progress,
        now_pending: app.backup_now.is_pending(),
        last_retention_only: record.last_retention_only.map(retention_only),
    };
    status.offsite = read_offsite(Some(&config));
    status.restore_trial = crate::offsite::trial::status(&config, &app.restore_trial, now);
    Json(status)
}

fn read_offsite(config: Option<&BackupConfig>) -> OffsiteStatus {
    let Some(config) = config else {
        return OffsiteStatus::default();
    };
    let root = config.state_dir.parent().unwrap_or(&config.state_dir);
    let record = offsite_state::read(root);
    let price = std::env::var("ASHIATO_OFFSITE_YEN_PER_GB_MONTH")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let monthly_cost_yen = record.monthly_cost_yen(price);
    let cost_over_limit = record.cost_over_limit(price);
    let status = match record.status.as_str() {
        "not_configured" | "ok" | "failing" | "encrypt_key_missing" => record.status,
        _ => "not_configured".to_owned(),
    };
    OffsiteStatus {
        enabled: super::controls::read_or_default(&config.controls_file())
            .map(|controls| controls.offsite.enabled)
            .unwrap_or(true),
        off_since: super::controls::read_or_default(&config.controls_file())
            .ok()
            .and_then(|controls| controls.offsite.off_since),
        last_retention_only: record.last_retention_only.map(|at| RetentionOnlyStatus {
            at,
            deleted: record.last_retention_deleted,
            reason: record.last_retention_reason,
        }),
        status,
        last_sent: record.last_sent,
        sending: record.sending,
        last_failure: record.last_failure,
        snapshots: record.snapshots,
        repository_bytes: record.repository_bytes,
        prune_skipped: record.prune_skipped,
        estimated_monthly_cost_yen: monthly_cost_yen,
        cost_over_limit,
        key_fingerprint: record
            .key_fingerprint
            .or_else(|| offsite_state::read_fingerprint(root)),
        local_encryption: config.local_encryption.is_some(),
    }
}

/// 状態の記録と組の置き場から分かる欄。
fn read_places(config: &BackupConfig, sizes: &mut HashMap<PathBuf, Counted>) -> BackupStatus {
    let record = read_record(config);
    BackupStatus {
        local: LocalBackupStatus::default(),
        last_success: record.last_success.map(|last| BackupSuccess {
            at: last.at,
            kind: last.kind,
            place: if last.place == DEFAULT_MARK {
                BackupPlace::Default
            } else {
                BackupPlace::Chosen
            },
        }),
        last_failure: record.last_failure,
        sets: count_sets(
            [Some(config.default_place()), config.readable_chosen()]
                .into_iter()
                .flatten(),
            sizes,
        ),
        retention_skipped: record.retention_skipped,
        missing_archive_copies: None,
        chosen_unavailable: record
            .chosen_unavailable
            .filter(|_| config.chosen.is_some())
            .map(|at| BackupChosenUnavailable { at }),
        offsite: OffsiteStatus::default(),
        restore_trial: Default::default(),
    }
}

/// 状態の記録。無い・読めない・大きすぎるときは空（その欄が `null` になる）。
fn read_record(config: &BackupConfig) -> StatusRecord {
    let record = match read_bounded(&config.status_file(), MAX_STATUS_JSON_BYTES) {
        Ok(bytes) => serde_json::from_slice(&bytes).ok(),
        Err(ReadFileError::Missing) => return StatusRecord::default(),
        Err(ReadFileError::Unreadable | ReadFileError::TooLarge) => None,
    };
    record.unwrap_or_else(|| {
        tracing::warn!(
            kind = "backup_status_unreadable",
            "バックアップの状態を読めない"
        );
        StatusRecord::default()
    })
}

/// 異常の判定用に、状態の記録が壊れていることを隠さず返す。
pub(crate) fn read_record_for_alert(config: &BackupConfig) -> Result<Option<StatusRecord>, ()> {
    match read_bounded(&config.status_file(), MAX_STATUS_JSON_BYTES) {
        Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|_| ()),
        Err(ReadFileError::Missing) => Ok(None),
        Err(ReadFileError::Unreadable | ReadFileError::TooLarge) => Err(()),
    }
}

/// 判定に使う、現在の印を持つ組の目録の最新時刻。
pub(crate) fn manifest_times_for_alert(config: &BackupConfig) -> ManifestTimes {
    let newest = |place: PlaceAt| {
        // 組名は UTC 時刻順なので、新しい方から読む。壊れた目録や別の印の
        // 組は飛ばし、現在の印で読める最初の組だけを採る。
        let mut folders: Vec<_> = set_folders(&place.dir)
            .ok()?
            .into_iter()
            .filter_map(|(dir, _)| {
                let name = SetName::parse(dir.file_name()?.to_str()?)?;
                Some((name, dir))
            })
            .collect();
        folders.sort_unstable_by(|(left, _), (right, _)| right.as_str().cmp(left.as_str()));
        folders
            .into_iter()
            .find_map(|(_, dir)| taken_at_in_place(&dir, &place.mark))
    };
    ManifestTimes {
        default: newest(config.default_place()),
        chosen: config.readable_chosen().and_then(newest),
    }
}

/// 置き場の、今の印を持つ目録のある組の数と、そのファイルの大きさの和。
/// 数えている間に消えた組と読めない組は含めない。
fn count_sets(
    places: impl Iterator<Item = PlaceAt>,
    sizes: &mut HashMap<PathBuf, Counted>,
) -> BackupSets {
    let mut sets = BackupSets::default();
    // 消えた組の控えは残さない
    let mut known = std::mem::take(sizes);
    for at in places {
        count_place(&at, &mut known, sizes, &mut sets);
    }
    sets
}

fn count_place(
    at: &PlaceAt,
    known: &mut HashMap<PathBuf, Counted>,
    sizes: &mut HashMap<PathBuf, Counted>,
    sets: &mut BackupSets,
) {
    let folders = match set_folders(&at.dir) {
        Ok(folders) => folders,
        Err(e) => {
            if e.kind() != io::ErrorKind::NotFound {
                tracing::warn!(kind = "backup_sets_unreadable", "組の置き場を読めない");
            }
            return;
        }
    };
    for (dir, stamp) in folders {
        let counted = match known.remove(&dir).filter(|counted| counted.stamp == stamp) {
            Some(counted) => counted,
            None => {
                let Some(place) = place_of(&dir) else {
                    tracing::warn!(kind = "backup_sets_unreadable", "組の目録を読めない");
                    continue;
                };
                let mine = place == at.mark;
                match if mine { tree_bytes(&dir) } else { Ok(0) } {
                    Ok(bytes) => Counted {
                        stamp,
                        place,
                        bytes,
                    },
                    Err(_) => {
                        tracing::warn!(kind = "backup_sets_unreadable", "組の大きさを読めない");
                        continue;
                    }
                }
            }
        };
        if counted.place == at.mark {
            sets.count += 1;
            sets.bytes = sets.bytes.saturating_add(counted.bytes);
        }
        sizes.insert(dir, counted);
    }
}

/// どれか 1 つでも在るか。在るものがあれば、ほかが確かめられなくてもよい（code.md R41）。
fn any_exists(paths: &[String]) -> io::Result<bool> {
    let mut unknown = None;
    for path in paths {
        match Path::new(path).try_exists() {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(e) => unknown = Some(e),
        }
    }
    unknown.map_or(Ok(false), Err)
}

/// 書庫の確認待ちのうち、目録の指す写しのファイルが 1 つも無いものの数。確かめられなければ `None`。
/// 確認待ちと写しの結び方は取り込み器（`confirmed_pending_copies`）と同じ。何も消さない。
async fn missing_archive_copies(pool: &PgPool) -> Option<u64> {
    let copies: Result<Vec<Vec<String>>, _> = sqlx::query_scalar(
        "SELECT array_remove(array_agg(f.stored_path), NULL)
           FROM core.archive_pending_shape p
           LEFT JOIN core.archive_file f
             ON f.user_id = p.user_id
            AND (f.sha256 = p.file_sha256
                 OR (p.file_sha256 IS NULL
                     AND f.archive_sha256 = p.sha256
                     AND f.inner_path = p.inner_path))
          GROUP BY p.user_id, p.sha256, p.inner_path",
    )
    .fetch_all(pool)
    .await;
    let copies = match copies {
        Ok(copies) => copies,
        Err(e) => {
            tracing::warn!(
                kind = "backup_status_pending",
                sqlstate = e
                    .as_database_error()
                    .and_then(|d| d.code())
                    .as_deref()
                    .unwrap_or(""),
                "確認待ちを数えられない"
            );
            return None;
        }
    };
    let counted = tokio::task::spawn_blocking(move || {
        let mut missing = 0_u64;
        for paths in copies {
            missing += u64::from(!any_exists(&paths)?);
        }
        io::Result::Ok(missing)
    })
    .await;
    match counted {
        Ok(Ok(missing)) => Some(missing),
        _ => {
            tracing::warn!(
                kind = "backup_status_pending",
                "書庫の写しの有無を確かめられない"
            );
            None
        }
    }
}

#[cfg(all(test, unix))]
mod settings_path_tests {
    #![allow(clippy::unwrap_used, clippy::await_holding_lock)]

    use axum::body::Body;
    use axum::http::{header, Request, StatusCode};
    use http_body_util::BodyExt as _;
    use serde_json::Value;
    use tower::ServiceExt as _;

    use crate::st30_tests::run::Site;

    /// `ASHIATO_SETTINGS_PATH` はプロセス全体の環境で、並走する別の試験（別のサーバ）の設定のファイルを
    /// 指していることがある。状態の口は、起動した置き場と違う状態の置き場の設定で読まない（review/code.md R40）。
    #[tokio::test]
    async fn ch45_status_ignores_a_settings_file_of_another_state_dir() {
        let _lock = crate::st55_tests::env_lock();
        let _env = crate::st55_tests::EnvRestore::save(&["ASHIATO_SETTINGS_PATH"]);
        let site = Site::new().await;
        let other = Site::new().await;
        let status_file = site.config().status_file();
        std::fs::create_dir_all(status_file.parent().unwrap()).unwrap();
        std::fs::write(
            &status_file,
            serde_json::json!({
                "last_retention_only": {"at": "2026-11-30T02:00:00Z", "deleted": 3, "reason": null}
            })
            .to_string(),
        )
        .unwrap();
        let other_settings = other.path("settings/server.json");
        std::fs::create_dir_all(other_settings.parent().unwrap()).unwrap();
        std::fs::write(
            &other_settings,
            serde_json::to_string(&other.settings()).unwrap(),
        )
        .unwrap();
        std::env::set_var("ASHIATO_SETTINGS_PATH", &other_settings);

        let app = crate::App::for_test(site.pool.clone(), "test-token-0123456789abcdef")
            .with_backup(Some(site.config()));
        let cookie = crate::testdb::web_cookie(&app, app.web_password_for_test()).await;
        let response = crate::router(app)
            .oneshot(
                Request::builder()
                    .uri("/backup-status")
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let status: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(status["local"]["last_retention_only"]["deleted"], 3);
    }
}
