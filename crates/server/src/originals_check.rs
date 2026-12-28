// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 受け取った原本（写真・画像・動画）が、置いた場所に置いた中身のまま残っているかを毎週確かめる（#611 / FR-72）。
//!
//! - 確かめるのは、受け取りの行（`core.media_original`）があり、生きている記録か、収集の停止で隠した記録が指す原本だけ
//!   （隠した記録は消していないので、戻した時に原本が要る。気づくのが遅れると写しも 30 日で消える）。まだ届いていない原本と
//!   端末が報告した欠けは「食い違い」ではないので数えない（量の画面が別に出す）
//! - 見る場所は受け口と同じ並びの名前（[`crate::media::original_paths`]）。中身は全部読んでハッシュを比べる
//! - 食い違いは、見つけたその場で状態に足す。確かめは何時間もかかりうるので、終わるまで待つと、途中で止まる PC では伝わらない
//! - 食い違いは、1 時間ごとにそこだけ見直す。写しから戻せば、次の週を待たずに知らせが消える
//! - 原本にも記録にも書かない。書くのは状態のファイル 1 つ（内容ハッシュを持つので、持ち主だけが読める）
//!
//! ログには件数と種別だけを出す（ファイル名・置き場・ハッシュは出さない）。

use std::collections::{BTreeMap, HashSet};
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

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
use crate::media::{file_sha256, original_paths, NAMES, ORIGINAL_SOURCES};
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
/// 同じ置き場かを見るために覚える原本の数。1 つの年や月のフォルダが消えても、残りで置き場だと分かる程度
const WITNESSES: usize = 20;
/// 1 つ読んだ後に休む長さの上限。原本 1 つは 1 GiB までなので、読むのに 10 分かかる事はまず無い。
/// 読んでいる間に PC が休止しても、その長さだけ休み直さない
const PAUSE_MAX: Duration = Duration::from_secs(600);
/// 確かめている間に、見つけた食い違いを状態のファイルへ書く間（大量に消えた時に書き続けない）。
const WRITE_EVERY: Duration = Duration::from_secs(60);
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
    /// その原本があるはずの場所（置き場からの相対。区切りは `/`）。無くなった後で名前の候補が複数あれば全部
    #[serde(default)]
    pub paths: Vec<String>,
    /// 見つけた回を始めた時刻。1 回の確かめで見つけた物は同じ時刻になり、知らせは 1 つにまとまる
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
    /// 最後に終えた後（一度も終えていなければ初めて）、確かめにいった時刻。終えると消える
    #[serde(default)]
    pub first_attempt: Option<DateTime<Utc>>,
    #[serde(default)]
    pub completed: Option<Completed>,
    /// 置き場ごと読めなくなった時刻（次に終えたら消える）
    #[serde(default)]
    pub place_unreadable_since: Option<DateTime<Utc>>,
    #[serde(default)]
    pub mismatches: Vec<Mismatch>,
    /// 利用者ごとの、いまの食い違いの異常の数え始め。新しい食い違いを足した時だけ変わる。異常を開き直すかは、
    /// 台帳の値と同じかだけで決める（前後は比べない。時計が進んだり戻ったりしても取り違えない）
    #[serde(default)]
    pub alert_since: BTreeMap<uuid::Uuid, DateTime<Utc>>,
    /// 最後に確かめ終えた回に無事だった原本のうち、全体から均等に選んだ [`WITNESSES`] 個のハッシュと、
    /// 前に選んだ物のうち、その後に無くなって戻っていない物。
    /// 次に置き場を開く時、同じ置き場かをこれで見る
    #[serde(default)]
    pub witnesses: Vec<String>,
}

impl CheckState {
    /// 食い違いに足す。その利用者に新しい物があれば、異常の数え始めを `at`（その回を始めた時刻）にする。
    fn add(&mut self, found: Vec<Found>, at: DateTime<Utc>) {
        for f in found {
            let before = self
                .mismatches
                .iter_mut()
                .find(|m| m.user_id == f.user_id && m.sha256 == f.sha256);
            if let Some(before) = before {
                before.problem = f.problem;
                before.paths = f.paths;
            } else {
                self.alert_since.insert(f.user_id, at);
                self.mismatches.push(Mismatch {
                    user_id: f.user_id,
                    sha256: f.sha256,
                    problem: f.problem,
                    paths: f.paths,
                    found_at: at,
                });
            }
        }
    }

    /// 食い違いの全部を `found` にする。前から続く物は、見つけた時刻を保つ。
    fn replace(&mut self, found: Vec<Found>, at: DateTime<Utc>) {
        let still: HashSet<_> = found
            .iter()
            .map(|f| (f.user_id, f.sha256.clone()))
            .collect();
        self.mismatches
            .retain(|m| still.contains(&(m.user_id, m.sha256.clone())));
        self.add(found, at);
    }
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
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner));
        self.write(file);
    }

    /// 確かめている途中で見つけた物を足す（書くのは [`OriginalsCheck::write`]）。
    fn add(&self, found: Vec<Found>, at: DateTime<Utc>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add(found, at);
    }

    fn write(&self, file: Option<&Path>) {
        let next = self.snapshot();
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

/// まだこの週の分を終えていないか。始めた時刻が今より先（時計が戻った）なら、終えていないとみなす。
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
    /// 置き場が決まっていない・開けない・前からある原本が 1 つも無い（別のフォルダになっている）
    Place,
    Db(sqlx::Error),
}

impl From<sqlx::Error> for Stopped {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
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
                           AND e.logical_source = ANY($1)
                           AND (e.deleted_at IS NULL OR e.deleted_by = $3)
                           AND e.payload->>'sha256' = o.sha256)
          ORDER BY o.received_at, o.sha256",
    )
    .bind(&ORIGINAL_SOURCES[..])
    .bind(only)
    .bind(crate::pause::HIDDEN_BY)
    .fetch_all(pool)
    .await
}

/// 見つけた食い違い 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    user_id: uuid::Uuid,
    sha256: String,
    problem: Problem,
    paths: Vec<String>,
}

fn shown(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// 置き場の今の様子。
struct Place<'a> {
    pool: &'a PgPool,
    root: &'a Path,
    /// 受け取った原本のハッシュの全部。同じ名前を取っている別の原本を「中身が違う」と読まないために使う
    known: HashSet<String>,
    /// ここにあるはずの原本（[`Place::open`]）
    expected: Vec<(uuid::Uuid, String)>,
    /// 置き場にある事を見た、`expected` のうちの 1 つ
    witness: PathBuf,
}

impl<'a> Place<'a> {
    /// 置き場を開く。前に確かめ終えた時に無事だった原本（まだ終えていなければ、受け取った原本の全部）が
    /// 1 つも無ければ、置き場ではない。外したドライブの空の差し込み口を「全部消えた」と読まない。
    /// 新しく届いた 1 枚があっても、置き場が元に戻ったとは読まない。
    /// `given_up` なら、受け取った原本が 1 つでもあれば置き場とみなす。元の置き場を本当に失ったときに、
    /// 失った物の一覧を出し、後から届いた物の確かめを再開する。
    async fn open(
        pool: &'a PgPool,
        root: Option<&'a Path>,
        witnesses: &[String],
        given_up: bool,
    ) -> Result<Self, Stopped> {
        let root = root.ok_or(Stopped::Place)?;
        let mut expected = targets(pool, Some(witnesses)).await?;
        if expected.is_empty() {
            expected = targets(pool, None).await?;
        }
        let known = sqlx::query_scalar("SELECT sha256 FROM core.media_original")
            .fetch_all(pool)
            .await?
            .into_iter()
            .collect();
        let mut place = Self {
            pool,
            root,
            known,
            expected,
            witness: PathBuf::new(),
        };
        let opened = place.find_witness().await;
        if given_up && matches!(opened, Err(Stopped::Place)) {
            place.expected = targets(pool, None).await?;
            place.find_witness().await?;
        } else {
            opened?;
        }
        Ok(place)
    }

    async fn find_witness(&mut self) -> Result<(), Stopped> {
        for (user, sha256) in &self.expected {
            for path in original_paths(self.pool, *user, sha256).await? {
                let path = self.root.join(path);
                if tokio::fs::metadata(&path).await.is_ok_and(|m| m.is_file()) {
                    self.witness = path;
                    return Ok(());
                }
            }
        }
        Err(Stopped::Place)
    }

    /// まだ置き場につながっているか。途中でドライブが外れると、残りが全部「無い」に見える。
    async fn still_here(&mut self) -> Result<(), Stopped> {
        if tokio::fs::metadata(&self.witness).await.is_ok() {
            return Ok(());
        }
        self.find_witness().await
    }

    /// 原本 1 つを読んで比べる。
    async fn inspect(
        &self,
        user_id: uuid::Uuid,
        sha256: &str,
    ) -> Result<Option<Found>, sqlx::Error> {
        let mut empty = Vec::new();
        let mut broken: Option<(Problem, String)> = None;
        for names in original_paths(self.pool, user_id, sha256)
            .await?
            .chunks(NAMES)
        {
            // 置いた時に空いていた最初の名前。別の原本が取っている名前には置いていない
            let mut free = None;
            for path in names {
                match file_sha256(&self.root.join(path)).await {
                    Ok(found) if found == sha256 => return Ok(None),
                    Ok(found) if self.known.contains(&found) => {}
                    Ok(_) => {
                        broken.get_or_insert((Problem::Changed, shown(path)));
                    }
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {
                        free.get_or_insert_with(|| shown(path));
                    }
                    Err(_) => broken = Some((Problem::Unreadable, shown(path))),
                }
            }
            empty.extend(free);
        }
        let (problem, paths) = match broken {
            Some((problem, path)) => (problem, vec![path]),
            None => {
                let mut seen = HashSet::new();
                empty.retain(|path| seen.insert(path.clone()));
                empty.sort();
                (Problem::Missing, empty)
            }
        };
        Ok(Some(Found {
            user_id,
            sha256: sha256.to_owned(),
            problem,
            paths,
        }))
    }

    /// 食い違いに見えた物だけを、記録が生きているかから見直す。確かめている間に消された記録・置き直された原本・
    /// 一時の読めない失敗を、食い違いに数えない。
    async fn confirm(&mut self, suspects: &[String]) -> Result<Vec<Found>, Stopped> {
        let mut found = Vec::new();
        for (user, sha256) in targets(self.pool, Some(suspects)).await? {
            found.extend(paced(self.inspect(user, &sha256)).await?);
        }
        self.still_here().await?;
        Ok(found)
    }
}

/// 最後まで確かめた結果。
#[derive(Debug, Default)]
struct Checked {
    checked: u64,
    found: Vec<Found>,
    witnesses: Vec<String>,
}

/// 全体から均等に [`WITNESSES`] 個を選ぶ。
fn spread(sound: Vec<String>) -> Vec<String> {
    let step = sound.len().div_ceil(WITNESSES).max(1);
    sound.into_iter().step_by(step).collect()
}

/// 読んだ時間と同じだけ休む。昼に取り直す回でも、ドライブを占めない。
async fn paced<T>(work: impl Future<Output = T>) -> T {
    let started = Instant::now();
    let done = work.await;
    tokio::time::sleep(started.elapsed().min(PAUSE_MAX)).await;
    done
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
        let state = self.state.snapshot();
        // 起きた時刻も秒にそろえる。端数が残ると、同じ秒のうちは「時計が戻った」に見えて待たない
        let booted_at = self.booted_at.trunc_subsecs(0);
        if !elapsed(Some(booted_at), BOOT_WAIT, now) || self.maintenance.try_lock().is_err() {
            return;
        }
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

    /// 全部を確かめる。食い違いは、見つけるたびに状態にも足す。
    async fn check_all(&self, started_at: DateTime<Utc>) -> Result<Checked, Stopped> {
        let file = self.state_file.as_deref();
        let all = targets(&self.pool, None).await?;
        if all.is_empty() {
            return Ok(Checked::default());
        }
        let state = self.state.snapshot();
        let given_up = state
            .place_unreadable_since
            .is_some_and(|at| started_at - at > STALE_AFTER);
        let mut place = Place::open(
            &self.pool,
            self.media_dir.as_deref(),
            &state.witnesses,
            given_up,
        )
        .await?;
        if state.place_unreadable_since.is_some() {
            self.state.update(file, |s| s.place_unreadable_since = None);
        }
        // 前の食い違いを先に見直す。途中で止まる回が続いても、戻した物は消える
        let before: Vec<String> = state.mismatches.iter().map(|m| m.sha256.clone()).collect();
        if !before.is_empty() {
            let found = place.confirm(&before).await?;
            self.state.update(file, |s| s.replace(found, started_at));
        }
        let checked = all.len() as u64;
        let mut suspects = Vec::new();
        let mut sound = Vec::new();
        let mut written: Option<Instant> = None;
        for (user, sha256) in all {
            if paced(place.inspect(user, &sha256)).await?.is_none() {
                sound.push(sha256);
                continue;
            }
            let mut found = place.confirm(std::slice::from_ref(&sha256)).await?;
            suspects.push(sha256);
            // 読めないだけの物は一時の事がある（ほかのソフトが開いている）。最後の見直しまで待つ
            found.retain(|f| f.problem != Problem::Unreadable);
            if found.is_empty() {
                continue;
            }
            self.state.add(found, started_at);
            if written.is_none_or(|at| at.elapsed() >= WRITE_EVERY) {
                self.state.write(file);
                written = Some(Instant::now());
            }
        }
        let found = place.confirm(&suspects).await?;
        // 前に覚えた物のうち今は無い物も覚えておく。別の置き場で続けた後に元のドライブをつなぎ直したとき、
        // 後から届いた物はそこに無いので、これが無いと元の置き場だと分からない
        let mut witnesses = spread(sound);
        witnesses.extend(
            state
                .witnesses
                .into_iter()
                .filter(|sha256| found.iter().any(|f| f.sha256 == *sha256)),
        );
        Ok(Checked {
            checked,
            found,
            witnesses,
        })
    }

    async fn run_full(&self, started_at: DateTime<Utc>) {
        let file = self.state_file.as_deref();
        // 先の時刻（時計が進んでいた間の物）から数えると、その時刻が来るまで知らせられない。今から数え直す
        self.state.update(file, |s| {
            s.first_attempt = Some(s.first_attempt.map_or(started_at, |at| at.min(started_at)));
            s.place_unreadable_since = s.place_unreadable_since.map(|at| at.min(started_at));
        });
        match self.check_all(started_at).await {
            Ok(Checked {
                checked,
                found,
                witnesses,
            }) => {
                let finished_at = self.now();
                let count = found.len();
                self.state.update(file, |s| {
                    s.replace(found, started_at);
                    s.place_unreadable_since = None;
                    s.first_attempt = None;
                    s.witnesses = witnesses;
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
        let suspects: Vec<String> = before.iter().map(|m| m.sha256.clone()).collect();
        let found = async {
            let witnesses = self.state.snapshot().witnesses;
            Place::open(&self.pool, self.media_dir.as_deref(), &witnesses, false)
                .await?
                .confirm(&suspects)
                .await
        }
        .await;
        match found {
            Ok(found) => {
                let now = self.now();
                let mut next = self.state.snapshot();
                next.replace(found, now);
                if next.mismatches != before {
                    self.state.update(self.state_file.as_deref(), |s| *s = next);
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
    let mismatch = state
        .mismatches
        .iter()
        .find(|m| m.user_id == user)
        .map(|m| state.alert_since.get(&user).copied().unwrap_or(m.found_at))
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
        // 状態を失った後は、確かめ直すまで「直った」とは言えない。開いている異常をそのまま返す
        let unknown = current.is_none()
            && match domain {
                DOMAIN_MISMATCH => {
                    state.completed.is_none() && !state.alert_since.contains_key(&user)
                }
                _ => state.completed.is_none() && state.first_attempt.is_none(),
            };
        alerts.extend(
            crate::server_alert_store::record_originals(
                &app.pool,
                user,
                now,
                device_id,
                domain,
                current,
                unknown,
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
    /// 収集を止めた時間の物なので隠してある記録か（ほかの画面には出ない。写しから戻すために、ここにだけ出す）
    pub hidden: bool,
    /// あるはずの場所（原本の置き場からの相対。`<年>/<月>/<名前>`）。バックアップの組の `media` の下も同じ並び。
    /// 受け取った後に名前か時刻の変わった記録の原本が無いときは、候補を全部並べる
    pub paths: Vec<String>,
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
        let Some((logical_source, captured_at, hidden)) =
            crate::media::original_record(&app.pool, user, &m.sha256)
                .await
                .map_err(|e| internal_at("originals_check.place", e))?
        else {
            continue; // 見直しの前に記録が消された
        };
        mismatches.push(MismatchView {
            problem: m.problem,
            logical_source,
            captured_at,
            hidden,
            paths: m.paths.clone(),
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
