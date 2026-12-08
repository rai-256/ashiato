// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 起動の判定とロック（CH37 design D1・D2・D9）。
//!
//! 二重起動は置き場の `collector.lock` の排他ロックで決める。OS はプロセスが終われば
//! （強制終了を含む）ロックを外すので、異常終了の後の起動を断らない。
//! ロックが取れないときは生存印 `update-alive.json` を見続け、進めば「動いている」、
//! 進まないまま待ちが尽きれば「応答していない」と判定する。
//! ロックを持たない前の版が動いているかもしれないときも断る（D9）。
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::time::Duration;

use chrono::{DateTime, Utc};

/// 置き場の中のロックのファイル名。中身は使わない（空のまま。消さない）。
pub const LOCK_FILE: &str = "collector.lock";
/// 生存印を見続ける長さ（D2）。
pub const ALIVE_WATCH: Duration = Duration::from_secs(3);
/// 持ち主が終わるのを待つ最長（D2）。
pub const LOCK_WAIT: Duration = Duration::from_secs(60);
/// ロックを持たない前の版の生存印を「動いている」と読む長さ（D9 の 1）。
pub const PREVIOUS_ALIVE_FRESH: Duration = Duration::from_secs(120);
/// 生存印を書かない前の版を疑う、止まっていた期間の印の新しさ（D9 の 2）。
pub const LAST_SEEN_FRESH: Duration = Duration::from_secs(150);

/// 起動の種類（引数。design D3・D11）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchKind {
    /// 手での起動・`--collect`・`--autostart`。見張りと待ちをする。
    Interactive,
    /// 更新の窓が起こす新しい版（`--update`）。
    Update,
    /// 定期起動（`--scheduled`）。見張りも待ちもせず、ロックが取れなければ終わる（D11）。
    Scheduled,
}

/// 判定の結果。`Start` だけがロックを持ち続ける `File` を運ぶ。
#[derive(Debug)]
pub enum Decision {
    Start(File),
    /// 動いている（ログ `already_running`）。
    AlreadyRunning,
    /// ロックを持たない前の版が動いているかもしれない（ログ `already_running`）。
    MaybePreviousVersion,
    /// ロックを持ったまま応答していない（ログ `collector_unresponsive`）。
    Unresponsive,
}

impl Decision {
    /// 断るときのログの種別。始めるときは `None`。
    pub fn log_kind(&self) -> Option<&'static str> {
        match self {
            Decision::Start(_) => None,
            Decision::AlreadyRunning | Decision::MaybePreviousVersion => Some("already_running"),
            Decision::Unresponsive => Some("collector_unresponsive"),
        }
    }
}

/// 見る長さと待つ長さ。
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    pub watch: Duration,
    pub wait: Duration,
}

impl Timing {
    /// 配る組み立ての長さ。試験の組み立てでだけ環境変数で縮められる。
    pub fn from_env() -> Self {
        #[allow(unused_mut)]
        let mut timing = Self {
            watch: ALIVE_WATCH,
            wait: LOCK_WAIT,
        };
        #[cfg(ashiato_test_build)]
        {
            let ms = |name: &str| {
                std::env::var(name)
                    .ok()
                    .and_then(|v| v.parse::<u64>().ok())
                    .map(Duration::from_millis)
            };
            if let Some(d) = ms("ASHIATO_COLLECTOR_TEST_ALIVE_WATCH_MS") {
                timing.watch = d;
            }
            if let Some(d) = ms("ASHIATO_COLLECTOR_TEST_LOCK_WAIT_MS") {
                timing.wait = d;
            }
        }
        timing
    }
}

/// 時刻と待ち。試験は時計を進める。
pub trait Env {
    fn now(&self) -> DateTime<Utc>;
    fn sleep(&self, d: Duration);
}

#[derive(Debug)]
pub struct SystemEnv;

impl Env for SystemEnv {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
    fn sleep(&self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// 判定の入力のうち、置き場の外で決まるもの。
#[derive(Debug, Clone, Copy)]
pub struct LaunchInput {
    pub kind: LaunchKind,
    /// 止まっていた期間の印 `last-seen.txt`（読むだけ。書き方は変えない。D4）。
    pub last_seen: Option<DateTime<Utc>>,
    /// 正しく止めた印があるか。
    pub clean_stop: bool,
}

/// `collector.lock` の排他ロックを試みる。取れれば `Some(File)`（持ち主が持ち続ける）、
/// 他が持っていれば `None`。
pub fn try_acquire_lock(state_dir: &Path) -> std::io::Result<Option<File>> {
    std::fs::create_dir_all(state_dir)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(state_dir.join(LOCK_FILE))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// `collector.lock` を**作らずに**、ほかのプロセスが持っているかだけを見る（定期起動の判定。D11）。
/// ファイルも置き場も無ければ誰も持っていない（`false`）。置き場にファイルを書かない（review/code.md R26）。
/// 見る間だけロックを掛けて、すぐ手放す。
pub fn lock_is_held(state_dir: &Path) -> std::io::Result<bool> {
    let file = match OpenOptions::new()
        .read(true)
        .write(true)
        .open(state_dir.join(LOCK_FILE))
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    match file.try_lock() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn within(now: DateTime<Utc>, at: DateTime<Utc>, limit: Duration) -> bool {
    now.signed_duration_since(at).num_seconds().unsigned_abs() < limit.as_secs()
}

/// 止まった印の更新時刻が `at` より後か。印が無い・時刻が取れないときは `false`（断る側）。
fn handoff_ack_is_after(state_dir: &Path, at: DateTime<Utc>) -> bool {
    let layout = crate::update_apply::UpdateLayout::new(state_dir);
    std::fs::metadata(layout.ack_path())
        .and_then(|m| m.modified())
        .map(DateTime::<Utc>::from)
        .is_ok_and(|modified| modified > at)
}

/// ロックが取れたときの判定（D9）。断るときは `file` を手放す。
fn decide_with_lock(
    state_dir: &Path,
    input: &LaunchInput,
    now: DateTime<Utc>,
    file: File,
) -> Decision {
    let alive = crate::update_apply::read_alive(state_dir);
    match alive {
        // 取れた時点で書き手は終わっている。待たずに始める。
        Some(a) if a.lock => Decision::Start(file),
        // 更新の起動（`--update`）は更新の窓が前の版を止めた（止まった印を受けた）後に起こすので断らない。
        // 前の版の見回りは止まる前に生存印を書き直すことがある（review/code.md R13）。
        // 前の版の更新の窓が引数なしで起こした新しい版も更新の起動になる（launcher::started_by_previous_updater。R22）ので、
        // 深掘り第 3 回 Q4 の決定（断らずに始める）を本番で主に守っているのはこの更新の例外（review/code.md R39）。
        //
        // 更新でない起動でも、止まった印が生存印より後なら前の版は更新の窓の頼みで止まったと読む
        // （D9 の 1 つ目の例外。`handoff_ack_is_after`。更新の起動に当たらない形で起こされたときの備え）
        Some(a)
            if within(now, a.at, PREVIOUS_ALIVE_FRESH)
                && input.kind != LaunchKind::Update
                && !handoff_ack_is_after(state_dir, a.at) =>
        {
            Decision::MaybePreviousVersion
        }
        Some(_) => Decision::Start(file),
        None => {
            let recent = input
                .last_seen
                .is_some_and(|t| within(now, t, LAST_SEEN_FRESH));
            if recent && !input.clean_stop && input.kind != LaunchKind::Update {
                Decision::MaybePreviousVersion
            } else {
                Decision::Start(file)
            }
        }
    }
}

/// 起動を始めるか断るかを決める。
pub fn decide(
    state_dir: &Path,
    input: &LaunchInput,
    timing: Timing,
    env: &dyn Env,
) -> std::io::Result<Decision> {
    if let Some(file) = try_acquire_lock(state_dir)? {
        return Ok(decide_with_lock(state_dir, input, env.now(), file));
    }
    if input.kind == LaunchKind::Scheduled {
        return Ok(Decision::AlreadyRunning);
    }
    let baseline = crate::update_apply::read_alive(state_dir).map(|a| a.at);
    let poll = Duration::from_millis(50)
        .min((timing.watch + timing.wait) / 4)
        .max(Duration::from_millis(1));
    let mut waited = Duration::ZERO;
    let total = timing.watch + timing.wait;
    loop {
        env.sleep(poll);
        waited += poll;
        if let Some(file) = try_acquire_lock(state_dir)? {
            return Ok(decide_with_lock(state_dir, input, env.now(), file));
        }
        let current = crate::update_apply::read_alive(state_dir).map(|a| a.at);
        if current.is_some_and(|c| baseline.is_none_or(|b| c > b)) {
            return Ok(Decision::AlreadyRunning);
        }
        if waited >= total {
            return Ok(Decision::Unresponsive);
        }
    }
}
