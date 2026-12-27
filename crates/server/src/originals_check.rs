// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 受け取った原本（写真・画像・動画）が、置いた場所に置いた中身のまま残っているかを毎週確かめる（#611 / FR-72）。
//!
//! - 確かめるのは、受け取りの行（`core.media_original`）があり、生きている記録が指す原本だけ。まだ届いていない原本と
//!   端末が報告した欠けは「食い違い」ではないので数えない（量の画面が別に出す）
//! - 見る場所は受け口と同じ並びの名前（[`crate::media::original_paths`]）。中身は全部読んでハッシュを比べる
//! - 食い違いは、1 時間ごとにそこだけ見直す。写しから戻せば、次の週を待たずに知らせが消える
//! - 原本にも記録にも書かない。書くのは状態のファイル 1 つ（内容ハッシュを持つので、持ち主だけが読める）
//!
//! ログには件数と種別だけを出す（ファイル名・置き場・ハッシュは出さない）。

use std::collections::{BTreeMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ashiato_build_stamp::Channel;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{DateTime, Datelike as _, Days, FixedOffset, NaiveTime, SubsecRound as _, TimeDelta};
use chrono::{TimeZone as _, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::backup::plan::Schedule;
use crate::backup::run::BackupConfig;
use crate::media::{file_sha256, original_paths, ORIGINAL_SOURCES};
use crate::purge_compaction::{Clock, MaintenanceLock, POLL};
use crate::{authorize, internal_at, App};

/// 毎週の完全のバックアップの時刻から、確かめ始めるまで空ける長さ（同じドライブを同時に読まない）。
const AFTER_FULL_BACKUP: TimeDelta = TimeDelta::hours(1);
/// 起きてから始めるまで待つ長さ（バックアップの `BOOT_WAIT` と同じ）。
const BOOT_WAIT: TimeDelta = TimeDelta::minutes(10);
/// 終えられなかった後の試し直しと、見つけた食い違いの見直しの間。
const RETRY: TimeDelta = TimeDelta::hours(1);
/// 最後に終えてからこれを超えたら「確かめられていない」と知らせる。毎週の 2 回分と 1 日の余り。
const STALE_AFTER: TimeDelta = TimeDelta::days(15);
/// 画面に返す食い違いの行の上限（件数は全部を数える）。
const MAX_ITEMS: usize = 200;

pub const DOMAIN_MISMATCH: &str = "originals";
pub const DOMAIN_CHECK: &str = "originals_check";

// ---------------------------------------------------------------------------
// 状態
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// あるはずの場所に無い
    Missing,
    /// あるが、中身が受け取った時と違う
    Changed,
    /// あるが、読めない
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mismatch {
    pub user_id: uuid::Uuid,
    pub sha256: String,
    pub problem: Problem,
    pub found_at: DateTime<Utc>,
}

/// 最後まで終えた 1 回。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Completed {
    pub started_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>,
    pub checked: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckState {
    /// 初めて確かめにいった時刻（一度も終えていない間の数え始め）
    #[serde(default)]
    pub first_attempt: Option<DateTime<Utc>>,
    #[serde(default)]
    pub completed: Option<Completed>,
    /// 置き場ごと読めなくなった時刻（次に終えたら消える）
    #[serde(default)]
    pub place_unreadable_since: Option<DateTime<Utc>>,
    #[serde(default)]
    pub mismatches: Vec<Mismatch>,
}

/// 確かめの仕事と読み出しが共有する状態。ファイルに書けなくても、動いている間はここから知らせる。
#[derive(Debug, Clone, Default)]
pub struct OriginalsCheck(Arc<Mutex<CheckState>>);

impl OriginalsCheck {
    pub fn load(file: Option<&Path>) -> Self {
        let state = file.map_or_else(CheckState::default, |file| match std::fs::read(file) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
                tracing::warn!(
                    kind = "originals_check_state",
                    reason = "unreadable",
                    "原本の確かめの状態を読めないので、確かめ直す"
                );
                CheckState::default()
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => CheckState::default(),
            Err(e) => {
                tracing::warn!(
                    kind = "originals_check_state",
                    reason = crate::media::storage_kind(&e),
                    "原本の確かめの状態を読めないので、確かめ直す"
                );
                CheckState::default()
            }
        });
        Self(Arc::new(Mutex::new(state)))
    }

    pub fn snapshot(&self) -> CheckState {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn update(&self, file: Option<&Path>, change: impl FnOnce(&mut CheckState)) {
        let next = {
            let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            change(&mut state);
            state.clone()
        };
        if let Some(Err(e)) = file.map(|file| crate::storage_watch::write_json(file, &next)) {
            tracing::warn!(
                kind = "originals_check_state",
                reason = crate::media::storage_kind(&e),
                "原本の確かめの状態を書けない（動いている間は覚えている）"
            );
        }
    }
}

/// 状態のファイル。状態の置き場が決まらなければ `None`（起きるたびに確かめ直す）。
pub fn state_file(channel: Channel, values: &BTreeMap<String, String>) -> Option<PathBuf> {
    let name = match channel {
        Channel::Official => "originals-check.json",
        Channel::Dev => "originals-check-dev.json",
    };
    Some(
        crate::backup::run::state_root(values)
            .ok()?
            .join("storage")
            .join(name),
    )
}

// ---------------------------------------------------------------------------
// いつ確かめるか（純粋な関数）
// ---------------------------------------------------------------------------

/// `now` までの最後の予定の時刻。本人が選んだ完全のバックアップの曜日と時刻（日本時間）の 1 時間後。
fn last_slot(schedule: Schedule, now: DateTime<Utc>) -> DateTime<Utc> {
    let tokyo = FixedOffset::east_opt(9 * 3600).expect("+09:00");
    let base = (now - AFTER_FULL_BACKUP).with_timezone(&tokyo);
    let at = NaiveTime::from_hms_opt(u32::from(schedule.hour), 0, 0).expect("0〜23 時");
    let back = (7 + base.weekday().num_days_from_monday()
        - schedule.full_weekday.num_days_from_monday())
        % 7;
    let mut day = base.date_naive() - Days::new(u64::from(back));
    if day.and_time(at) > base.naive_local() {
        day = day - Days::new(7);
    }
    tokyo
        .from_local_datetime(&day.and_time(at))
        .single()
        .expect("固定の差")
        .with_timezone(&Utc)
        + AFTER_FULL_BACKUP
}

/// まだこの週の分を終えていないか。終えた時刻が今より先（時計が戻った）なら、終えていないとみなす。
fn is_due(state: &CheckState, schedule: Schedule, now: DateTime<Utc>) -> bool {
    state
        .completed
        .is_none_or(|c| c.started_at > now || c.started_at < last_slot(schedule, now))
}

/// `since` から `span` たったか。`since` が今より先（時計が戻った）なら、たったとみなす。
fn elapsed(since: Option<DateTime<Utc>>, span: TimeDelta, now: DateTime<Utc>) -> bool {
    since.is_none_or(|at| at > now || now - at >= span)
}

// ---------------------------------------------------------------------------
// 確かめる
// ---------------------------------------------------------------------------

/// 終えられなかった理由。
#[derive(Debug)]
enum Stopped {
    /// 置き場が決まっていない・開けない・空になっている
    Place,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for Stopped {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

/// 置き場を開けて、受け取った物のフォルダが 1 つはあるか。外したドライブの空の差し込み口を「全部消えた」と読まない。
async fn place_is_readable(root: &Path) -> bool {
    let Ok(mut entries) = tokio::fs::read_dir(root).await else {
        return false;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        if entry.file_name() != crate::media::INCOMING {
            return true;
        }
    }
    false
}

/// 確かめる原本。`only` があればそのハッシュだけ。
async fn targets(
    pool: &PgPool,
    only: Option<&[String]>,
) -> Result<Vec<(uuid::Uuid, String)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT o.user_id, o.sha256 FROM core.media_original o
          WHERE ($2::text[] IS NULL OR o.sha256 = ANY($2))
            AND EXISTS (SELECT 1 FROM core.event e
                         WHERE e.user_id = o.user_id AND e.external_id = o.sha256
                           AND e.logical_source = ANY($1) AND e.deleted_at IS NULL
                           AND e.payload->>'sha256' = o.sha256)
          ORDER BY o.received_at, o.sha256",
    )
    .bind(&ORIGINAL_SOURCES[..])
    .bind(only)
    .fetch_all(pool)
    .await
}

/// 原本 1 つを読んで比べる。`known` は受け取った原本のハッシュの全部で、同じ名前を取っている別の原本を
/// 「中身が違う」と読まないために使う。
async fn inspect(
    pool: &PgPool,
    root: &Path,
    known: &HashSet<String>,
    user: uuid::Uuid,
    sha256: &str,
) -> Result<Option<Problem>, sqlx::Error> {
    let mut problem = Problem::Missing;
    for path in original_paths(pool, user, sha256).await? {
        match file_sha256(&root.join(path)).await {
            Ok(found) if found == sha256 => return Ok(None),
            Ok(found) => {
                if !known.contains(&found) && problem == Problem::Missing {
                    problem = Problem::Changed;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => problem = Problem::Unreadable,
        }
    }
    Ok(Some(problem))
}

async fn inspect_all(
    pool: &PgPool,
    root: &Path,
    known: &HashSet<String>,
    targets: Vec<(uuid::Uuid, String)>,
) -> Result<Vec<(uuid::Uuid, String, Problem)>, sqlx::Error> {
    let mut found = Vec::new();
    for (user, sha256) in targets {
        let started = std::time::Instant::now();
        if let Some(problem) = inspect(pool, root, known, user, &sha256).await? {
            found.push((user, sha256, problem));
        }
        // 読んだ時間と同じだけ休む。昼に取り直す回でも、ドライブを占めない
        tokio::time::sleep(started.elapsed().min(Duration::from_secs(60))).await;
    }
    Ok(found)
}

/// 食い違いに見えた物だけを、記録が生きているかから見直す。確かめている間に消された記録・置き直された原本・
/// 一時の読めない失敗を、食い違いに数えない。
async fn confirm(
    pool: &PgPool,
    root: &Path,
    known: &HashSet<String>,
    suspects: &[String],
) -> Result<Vec<(uuid::Uuid, String, Problem)>, Stopped> {
    let found = if suspects.is_empty() {
        Vec::new()
    } else {
        inspect_all(pool, root, known, targets(pool, Some(suspects)).await?).await?
    };
    // 途中でドライブが外れたら、残りが全部「無い」に見える。その回の結果は使わない
    if place_is_readable(root).await {
        Ok(found)
    } else {
        Err(Stopped::Place)
    }
}

async fn known_hashes(pool: &PgPool) -> Result<HashSet<String>, sqlx::Error> {
    Ok(sqlx::query_scalar("SELECT sha256 FROM core.media_original")
        .fetch_all(pool)
        .await?
        .into_iter()
        .collect())
}

/// 全部を確かめる。返すのは、確かめた数と食い違い。
async fn check_all(
    pool: &PgPool,
    root: Option<&Path>,
) -> Result<(u64, Vec<(uuid::Uuid, String, Problem)>), Stopped> {
    let all = targets(pool, None).await?;
    if all.is_empty() {
        return Ok((0, Vec::new()));
    }
    let root = root.ok_or(Stopped::Place)?;
    if !place_is_readable(root).await {
        return Err(Stopped::Place);
    }
    let checked = all.len() as u64;
    let known = known_hashes(pool).await?;
    let suspects: Vec<String> = inspect_all(pool, root, &known, all)
        .await?
        .into_iter()
        .map(|(_, sha256, _)| sha256)
        .collect();
    Ok((checked, confirm(pool, root, &known, &suspects).await?))
}

// ---------------------------------------------------------------------------
// 予定の仕事
// ---------------------------------------------------------------------------

pub struct Checker {
    pub pool: PgPool,
    pub media_dir: Option<PathBuf>,
    pub state: OriginalsCheck,
    pub state_file: Option<PathBuf>,
    /// 本人が選んだバックアップの予定（見直しのたびに読む）
    pub schedule: Arc<dyn Fn() -> Schedule + Send + Sync>,
    /// バックアップと夜の書き直しが握る錠。空くまで始めない（自分は握らない。バックアップを待たせない）
    pub maintenance: MaintenanceLock,
    pub clock: Clock,
    pub booted_at: DateTime<Utc>,
}

impl std::fmt::Debug for Checker {
    /// 置き場の場所は出さない。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Checker")
    }
}

/// 前に試した時刻（動いている間だけ覚える）。
#[derive(Debug, Default)]
pub struct Tried {
    full: Option<DateTime<Utc>>,
    recheck: Option<DateTime<Utc>>,
    /// 見直しにかかった長さ。大きな動画が多くても、読み続けない
    recheck_took: TimeDelta,
}

impl Checker {
    /// 時計。DB の時刻の細かさ（マイクロ秒）より粗くそろえ、台帳の値と比べられるようにする。
    fn now(&self) -> DateTime<Utc> {
        (self.clock)().trunc_subsecs(0)
    }

    /// 見直し 1 回。要るときだけ確かめる。
    pub async fn review(&self, tried: &mut Tried) {
        let now = self.now();
        // 起きた時刻も秒にそろえる。端数が残ると、同じ秒のうちは「時計が戻った」に見えて待たない
        let booted_at = self.booted_at.trunc_subsecs(0);
        if !elapsed(Some(booted_at), BOOT_WAIT, now) || self.maintenance.try_lock().is_err() {
            return;
        }
        let state = self.state.snapshot();
        if is_due(&state, (self.schedule)(), now) {
            if elapsed(tried.full, RETRY, now) {
                tried.full = Some(now);
                self.run_full(now).await;
                tried.recheck = Some(self.now());
            }
        } else if !state.mismatches.is_empty()
            && elapsed(tried.recheck, RETRY.max(tried.recheck_took * 10), now)
        {
            self.recheck(&state.mismatches).await;
            let finished = self.now();
            tried.recheck = Some(finished);
            tried.recheck_took = (finished - now).max(TimeDelta::zero());
        }
    }

    async fn run_full(&self, started_at: DateTime<Utc>) {
        let file = self.state_file.as_deref();
        if self.state.snapshot().first_attempt.is_none() {
            self.state
                .update(file, |s| s.first_attempt = Some(started_at));
        }
        match check_all(&self.pool, self.media_dir.as_deref()).await {
            Ok((checked, found)) => {
                let finished_at = self.now();
                let count = found.len();
                self.state.update(file, |s| {
                    s.mismatches = merge(&s.mismatches, found, finished_at);
                    s.place_unreadable_since = None;
                    s.completed = Some(Completed {
                        started_at,
                        finished_at,
                        checked,
                    });
                });
                tracing::info!(
                    kind = "originals_check",
                    read = checked,
                    count,
                    "原本と記録を突き合わせた"
                );
            }
            Err(Stopped::Place) => {
                let now = self.now();
                self.state.update(file, |s| {
                    s.place_unreadable_since.get_or_insert(now);
                });
                tracing::warn!(
                    kind = "originals_check",
                    reason = "place_unreadable",
                    "原本の置き場を読めないので、突き合わせられない"
                );
            }
            Err(Stopped::Db(e)) => {
                let _ = internal_at("originals_check.run", e);
            }
        }
    }

    /// 前に見つけた食い違いだけを見直し、直った物を外す。
    async fn recheck(&self, before: &[Mismatch]) {
        let Some(root) = self.media_dir.as_deref() else {
            return;
        };
        let suspects: Vec<String> = before.iter().map(|m| m.sha256.clone()).collect();
        let found = async {
            let known = known_hashes(&self.pool).await?;
            confirm(&self.pool, root, &known, &suspects).await
        }
        .await;
        match found {
            Ok(found) => {
                let now = self.now();
                let next = merge(before, found, now);
                if next != before {
                    self.state
                        .update(self.state_file.as_deref(), |s| s.mismatches = next);
                }
            }
            // 置き場ごと読めないかは毎週の回が知らせる。前の一覧は残す
            Err(Stopped::Place) => {}
            Err(Stopped::Db(e)) => {
                let _ = internal_at("originals_check.recheck", e);
            }
        }
    }
}

/// 前から続く食い違いは、見つけた時刻を保つ。
fn merge(
    before: &[Mismatch],
    found: Vec<(uuid::Uuid, String, Problem)>,
    now: DateTime<Utc>,
) -> Vec<Mismatch> {
    let since: BTreeMap<_, _> = before
        .iter()
        .map(|m| ((m.user_id, m.sha256.as_str()), m.found_at))
        .collect();
    found
        .into_iter()
        .map(|(user_id, sha256, problem)| Mismatch {
            found_at: since
                .get(&(user_id, sha256.as_str()))
                .copied()
                .unwrap_or(now),
            user_id,
            sha256,
            problem,
        })
        .collect()
}

/// 本人が画面で選んだ予定。バックアップの設定や予定を読めなければ既定の予定（確かめは止めない）。
pub fn schedule_of(backup: Option<BackupConfig>) -> Arc<dyn Fn() -> Schedule + Send + Sync> {
    Arc::new(move || {
        backup
            .as_ref()
            .and_then(|config| {
                crate::backup::controls::read_or_default(&config.controls_file()).ok()
            })
            .map(|controls| controls.schedule())
            .unwrap_or_default()
    })
}

pub fn spawn(checker: Checker) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut tried = Tried::default();
        loop {
            checker.review(&mut tried).await;
            tokio::time::sleep(POLL).await;
        }
    })
}

// ---------------------------------------------------------------------------
// 知らせ（`GET /server-alerts` に載せる）
// ---------------------------------------------------------------------------

/// 領域ごとの、いまの異常（種類・数え始め）。`None` はその領域に異常が無い。
pub type Judgement = [(&'static str, Option<(&'static str, DateTime<Utc>)>); 2];

/// 状態から異常を決める。食い違いと「確かめられていない」は別の領域にして、片方がもう片方を隠さない。
pub fn judge(state: &CheckState, user: uuid::Uuid, now: DateTime<Utc>) -> Judgement {
    // 数え始めは、いちばん新しく見つけた時刻。新しく増えたら別の異常として、もう一度鳴らす
    let mismatch = state
        .mismatches
        .iter()
        .filter(|m| m.user_id == user)
        .map(|m| m.found_at)
        .max()
        .map(|at| ("originals_mismatch", at));
    let last = state
        .completed
        .map(|c| c.finished_at)
        .filter(|at| *at <= now)
        .or(state.first_attempt);
    let check = state
        .place_unreadable_since
        .map(|at| ("originals_unreadable", at))
        .or_else(|| {
            last.filter(|at| now - *at > STALE_AFTER)
                .map(|at| ("originals_check_stale", at))
        });
    [(DOMAIN_MISMATCH, mismatch), (DOMAIN_CHECK, check)]
}

/// 台帳に反映して、いまの異常を返す。
pub async fn alerts(
    app: &App,
    user: uuid::Uuid,
    now: DateTime<Utc>,
    device_id: Option<&str>,
) -> Result<Vec<crate::server_alert_store::ServerAlert>, sqlx::Error> {
    let state = app.originals_check.snapshot();
    let mut alerts = Vec::new();
    for (domain, current) in judge(&state, user, now) {
        alerts.extend(
            crate::server_alert_store::record_originals(
                &app.pool,
                user,
                now,
                device_id,
                domain,
                current,
                state.completed.map(|c| c.finished_at),
            )
            .await?,
        );
    }
    Ok(alerts)
}

// ---------------------------------------------------------------------------
// 読み出し（`GET /media/originals-check`。画面だけ）
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct CheckQuery {
    user_id: Option<uuid::Uuid>,
}

/// 食い違い 1 件。
#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct MismatchView {
    pub problem: Problem,
    pub logical_source: String,
    pub captured_at: DateTime<Utc>,
    /// 原本の置き場からの相対の場所（`<年>/<月>/<名前>`）。バックアップの組の `media` の下も同じ並び
    pub path: String,
    pub found_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct OriginalsCheckView {
    /// 最後に最後まで確かめた時刻。一度も無ければ `null`
    pub last_completed_at: Option<DateTime<Utc>>,
    /// その回に確かめた原本の数
    pub checked: Option<u64>,
    /// 原本の置き場ごと読めなくなった時刻
    pub place_unreadable_since: Option<DateTime<Utc>>,
    pub mismatch_count: usize,
    /// 食い違い（200 件まで）
    pub mismatches: Vec<MismatchView>,
}

/// 原本の確かめの結果。ファイルの名前を含むので、収集アプリと衛星には返さない（`collector_scope`）。
#[utoipa::path(get, path = "/media/originals-check",
    params(("user_id" = uuid::Uuid, Query, description = "利用者")),
    responses((status = 200, body = OriginalsCheckView), (status = 400), (status = 401)))]
pub async fn check_get(
    State(app): State<App>,
    Query(q): Query<CheckQuery>,
    headers: HeaderMap,
) -> Result<Json<OriginalsCheckView>, (StatusCode, String)> {
    authorize(&app, &headers).await?;
    let user = q
        .user_id
        .ok_or((StatusCode::BAD_REQUEST, "user_id is required".to_string()))?;
    let state = app.originals_check.snapshot();
    let mine: Vec<&Mismatch> = state
        .mismatches
        .iter()
        .filter(|m| m.user_id == user)
        .collect();
    let mut mismatches = Vec::new();
    for m in mine.iter().take(MAX_ITEMS) {
        let Some(found) = crate::media::original_place(&app.pool, user, &m.sha256)
            .await
            .map_err(|e| internal_at("originals_check.place", e))?
        else {
            continue; // 見直しの前に記録が消された
        };
        mismatches.push(MismatchView {
            problem: m.problem,
            logical_source: found.logical_source,
            captured_at: found.event_time,
            path: found.path,
            found_at: m.found_at,
        });
    }
    Ok(Json(OriginalsCheckView {
        last_completed_at: state.completed.map(|c| c.finished_at),
        checked: state.completed.map(|c| c.checked),
        place_unreadable_since: state.place_unreadable_since,
        mismatch_count: mine.len(),
        mismatches,
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use chrono::Weekday;

    fn at(value: &str) -> DateTime<Utc> {
        value.parse().unwrap()
    }

    #[test]
    fn last_slot_is_one_hour_after_the_chosen_full_backup() {
        let schedule = Schedule::default();
        // 日曜 3:00（日本時間）ちょうどから次の日曜の直前まで、同じ回
        let slot = at("2026-12-12T18:00:00Z");
        assert_eq!(last_slot(schedule, slot), slot);
        assert_eq!(last_slot(schedule, at("2026-12-19T17:59:59Z")), slot);
        assert_eq!(
            last_slot(schedule, at("2026-12-12T17:59:59Z")),
            at("2026-12-05T18:00:00Z")
        );
        // 23 時を選ぶと、確かめは次の日の 0:00
        let late = Schedule {
            hour: 23,
            full_weekday: Weekday::Wed,
            ..schedule
        };
        let slot = at("2026-12-16T15:00:00Z");
        assert_eq!(last_slot(late, slot), slot);
        assert_eq!(
            last_slot(late, at("2026-12-16T14:59:59Z")),
            slot - TimeDelta::days(7)
        );
    }
}
