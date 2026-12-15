// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 起こした側（窓のプロセス）の判定と、収集のプロセスとの結果の受け渡し（CH37 design D8）。
//!
//! 引数 `--collect` の無い起動は、同じ実行ファイルを窓を持たない収集のプロセスとして起こし、
//! 収集のプロセスが置き場に書く `launch-result-<番号>.json` を待って、結果を窓に 1 行出す。
//! 実行ファイルのサブシステムは変えない（`setup`・`update` の窓は今どおり）。
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::launch::Env;
use crate::start_notice::{StartKind, StartOutcome};

/// 起こした側が結果を待つ最長（D8。D2 の 3 + 60 秒より長い）。
pub const RESULT_WAIT: Duration = Duration::from_secs(70);
/// 収集のプロセスがロックを取った（[`LaunchResult::Starting`]）後に、収集を始めるまで待つ最長（D15（仮））。
/// ロックの待ちに 60 秒かかった後の立ち上げで、収集が始まるのに「不明」と出さない（review/code.md R10）。
pub const STARTUP_WAIT: Duration = Duration::from_secs(60);
/// 「確かめています」を出すまで。
pub const CHECKING_AFTER: Duration = Duration::from_secs(5);
/// 待つ間の確かめの間隔。
const POLL: Duration = Duration::from_millis(100);
/// 引数の名前。値は `--launch-id=<番号>`。
pub const LAUNCH_ID_ARG: &str = "--launch-id";
/// 引数 `--collect`（起こし直さず、そのプロセスで収集する）。
pub const COLLECT_ARG: &str = "--collect";

pub const STARTED_LINE: &str = "収集を始めました。この窓を閉じても止まりません";
pub const CHECKING_LINE: &str = "収集アプリが動き出すのを確かめています…";
const UNKNOWN_LINE: &str = "収集アプリを起動できませんでした（不明）";
/// 定期起動の子が「わざと止めた」印を見て始めなかったとき（定期起動の窓は出ないので、ふつうは誰も読まない）。
pub const STOPPED_BY_USER_LINE: &str = "止めてあるので、定期起動からは起こしません";

/// 起こした側が次にすること。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchPlan {
    /// 引数 `--collect`（か更新の起動）。起こし直さず、このプロセスで収集する。
    CollectHere,
    /// 収集のプロセスを起こし、結果を窓に出して終わる。
    Spawn,
    /// 起こして結果を出した後、終わらずに窓で設定の文字列を受け取る。
    SpawnThenSetup,
    /// 何もしない（定期起動で、止めてある・まだ収集したことが無い・もう動いている）。
    Nothing,
}

/// 定期起動の「何もしない」条件（D11）に当たるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduledCheck {
    /// 当たる（止めてある・まだ収集したことが無い・もう動いている）。
    Idle,
    /// 当たらない（定期起動でない起動もこれ）。
    Due,
}

/// 起こした側の判定の入力（引数・設定・端末から決まるもの）。
#[derive(Debug, Clone, Copy)]
pub struct LaunchFacts {
    /// 引数 `--collect` がある。
    pub is_collector: bool,
    pub kind: StartKind,
    pub scheduled: ScheduledCheck,
    /// 送り先と資格情報がまだ無い。
    pub needs_setup: bool,
    /// 標準入力が端末。
    pub stdin_is_terminal: bool,
}

/// CH37 より前の版の更新の窓が、版ごとの置き場（`<置き場>/versions/`）に置いた新しい版を
/// **引数なし**で起こしたか（前の版の窓は `--collect --update` を付けず、置き場と端末の識別子を環境変数で渡す）。
/// そうなら、このプロセスで更新の起動として収集する —— 窓を持たない収集のプロセスを別に起こすと、
/// 前の版の窓が待ちを諦めて起こした子を止めても、その孫が動き続けて前の版と 2 つで収集する（review/code.md R22）。
/// 窓のプロセスの起こし方（`--collect` などの引数を持つ）・置き場の外の実行ファイルは当たらない。
///
/// 前の版の自動起動の台本（`--autostart` なし・同じ環境変数・置き場の中の実行ファイル）とは、生存印で分ける。
/// 前の版の更新の窓は新しい版を起こす直前に生存印を消し、前の版が止まる前に書き直す生存印は欄 `lock` を持たない。
/// 自動起動の台本が前の形のまま残るのは、ロックを持つ版（CH37 以後）が収集した後だけで、その生存印は `lock: true`
/// のまま残る。だから `lock: true` の生存印があれば、更新の起動とみなさない（review/code.md R28）。
pub fn started_by_previous_updater(
    args: &[String],
    exe: &Path,
    state_dir: &Path,
    env: &dyn Fn(&str) -> Option<String>,
) -> bool {
    let has_env = |key: &str| env(key).is_some_and(|v| !v.trim().is_empty());
    args.len() <= 1
        && has_env("ASHIATO_STATE_DIR")
        && has_env("ASHIATO_DEVICE_ID")
        && is_inside(
            exe,
            &crate::update_apply::UpdateLayout::new(state_dir).versions_dir(),
        )
        && !crate::update_apply::read_alive(state_dir).is_some_and(|alive| alive.lock)
}

/// `path` が `dir` の中か（Windows の道は大文字と小文字を区別しない）。
fn is_inside(path: &Path, dir: &Path) -> bool {
    let fold = |p: &Path| -> Vec<String> {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    let (path, dir) = (fold(path), fold(dir));
    !dir.is_empty() && path.len() > dir.len() && path.starts_with(&dir)
}

/// 起動の種類。前の版の更新の窓が起こした版は、引数が無くても更新の起動（[`started_by_previous_updater`]）。
pub fn start_kind(args: &[String], started_by_previous_updater: bool) -> StartKind {
    if started_by_previous_updater {
        StartKind::Update
    } else {
        StartKind::from_args(args)
    }
}

/// 起こした側の判定（純粋）。
pub fn plan(facts: LaunchFacts) -> LaunchPlan {
    if facts.is_collector || facts.kind == StartKind::Update {
        return LaunchPlan::CollectHere;
    }
    if facts.kind == StartKind::Scheduled {
        return if facts.scheduled == ScheduledCheck::Idle {
            LaunchPlan::Nothing
        } else {
            LaunchPlan::Spawn
        };
    }
    if facts.needs_setup && facts.stdin_is_terminal {
        LaunchPlan::SpawnThenSetup
    } else {
        LaunchPlan::Spawn
    }
}

/// 断った理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    AlreadyRunning,
    MaybePreviousVersion,
    Unresponsive,
    /// 定期起動の子がロックを取った後に「わざと止めた」印を見た（D11。review/code.md R9）。
    StoppedByUser,
}

/// 収集のプロセスが書く結果。`notice_unavailable` は通知を出せなかったこと。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum LaunchResult {
    /// ロックを取り、収集の立ち上げに入った（まだ始めていない。起こした側は待ち続ける。D15（仮））。
    Starting,
    Started,
    Refused {
        reason: Reason,
        #[serde(default)]
        notice_unavailable: bool,
    },
    Failed {
        kind: String,
        #[serde(default)]
        notice_unavailable: bool,
    },
}

impl LaunchResult {
    /// 断った・起動できなかった結果を組む（`Failed` の種別は私的な内容を持たない名前）。
    pub fn from_outcome(outcome: &StartOutcome, notice_unavailable: bool) -> Self {
        let refused = |reason| Self::Refused {
            reason,
            notice_unavailable,
        };
        match outcome {
            StartOutcome::AlreadyRunning => refused(Reason::AlreadyRunning),
            StartOutcome::MaybePreviousVersion => refused(Reason::MaybePreviousVersion),
            StartOutcome::Unresponsive => refused(Reason::Unresponsive),
            StartOutcome::Failed(kind) => Self::Failed {
                kind: (*kind).to_owned(),
                notice_unavailable,
            },
        }
    }
}

/// 窓に出す 1 行。結果が無いときは「不明」。
pub fn window_line(result: Option<&LaunchResult>) -> String {
    match result {
        Some(LaunchResult::Started) => STARTED_LINE.to_owned(),
        Some(LaunchResult::Refused { reason, .. }) => match reason {
            Reason::AlreadyRunning => StartOutcome::AlreadyRunning.message(),
            Reason::MaybePreviousVersion => StartOutcome::MaybePreviousVersion.message(),
            Reason::Unresponsive => StartOutcome::Unresponsive.message(),
            Reason::StoppedByUser => STOPPED_BY_USER_LINE.to_owned(),
        },
        // 種別は置き場のファイルから読むので、名前の形でなければ出さない
        Some(LaunchResult::Failed { kind, .. })
            if !kind.is_empty()
                && kind
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') =>
        {
            format!("収集アプリを起動できませんでした（{kind}）")
        }
        Some(LaunchResult::Starting | LaunchResult::Failed { .. }) | None => {
            UNKNOWN_LINE.to_owned()
        }
    }
}

/// 起こした側が付ける番号。置き場の外を指さない名前だけ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchId(String);

impl LaunchId {
    /// 新しい番号。
    pub fn generate() -> Self {
        Self(uuid::Uuid::new_v4().simple().to_string())
    }

    /// 子へ渡す引数。
    pub fn as_arg(&self) -> String {
        format!("{LAUNCH_ID_ARG}={}", self.0)
    }
}

/// `--launch-id=<番号>` を読む。名前に使えない文字があれば `None`。
pub fn parse_launch_id(arg: &str) -> Option<LaunchId> {
    let value = arg.strip_prefix(LAUNCH_ID_ARG)?.strip_prefix('=')?;
    let plain = !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-');
    plain.then(|| LaunchId(value.to_owned()))
}

/// 引数の並びから番号を読む。
pub fn launch_id_from_args(args: &[String]) -> Option<LaunchId> {
    args.iter().find_map(|a| parse_launch_id(a))
}

pub fn result_path(state_dir: &Path, id: &LaunchId) -> PathBuf {
    state_dir.join(format!("launch-result-{}.json", id.0))
}

/// 収集のプロセスが結果を書く。
pub fn write_result(state_dir: &Path, id: &LaunchId, result: &LaunchResult) -> anyhow::Result<()> {
    std::fs::create_dir_all(state_dir)?;
    crate::fsutil::atomic_write(&result_path(state_dir, id), &serde_json::to_vec(result)?)
}

fn read_result(state_dir: &Path, id: &LaunchId) -> Option<LaunchResult> {
    serde_json::from_slice(&std::fs::read(result_path(state_dir, id)).ok()?).ok()
}

/// 読み終えた結果のファイルを消す。
pub fn remove_result(state_dir: &Path, id: &LaunchId) {
    let _ = std::fs::remove_file(result_path(state_dir, id));
}

/// 誰も読まなくなった結果のファイルを残す長さ。起こした側が待つ最長（[`RESULT_WAIT`] + [`STARTUP_WAIT`]）より十分長い。
pub const RESULT_KEEP: Duration = Duration::from_secs(10 * 60);

/// 起こした側が待ちを諦めた後に収集のプロセスが書いた結果のファイル（`launch-result-*.json`）のうち、
/// `keep` より古いものを消す。起こした側が起こす前に呼ぶ（起動のたびにたまらない。review/code.md R25）。
/// 待っている最中のほかの窓の結果は `keep` より新しいので消さない。
pub fn remove_stale_results(state_dir: &Path, now: std::time::SystemTime, keep: Duration) {
    let Ok(entries) = std::fs::read_dir(state_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !(name.starts_with("launch-result-") && name.ends_with(".json")) {
            continue;
        }
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > keep);
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// 待った結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waited {
    Result(LaunchResult),
    /// 結果が来ずに収集のプロセスが終わった。
    ChildGone,
    /// 収集のプロセスが終わらないまま、待つ最長を過ぎた。
    TimedOut,
}

/// 結果のファイルを待つ。`still_running` は収集のプロセスがまだ動いているか。
/// `checking_after` を過ぎたら「確かめています」を窓に 1 行出す。
/// 収集のプロセスが [`LaunchResult::Starting`] を書いたら、その時から [`STARTUP_WAIT`] まで待ち直す
/// （`limit` は判定を終えるまでの最長。立ち上げの時間は含めない。D15（仮））。
pub fn await_result(
    state_dir: &Path,
    id: &LaunchId,
    still_running: &mut dyn FnMut() -> bool,
    env: &dyn Env,
    window: &mut dyn Write,
    limit: Duration,
    checking_after: Duration,
) -> Waited {
    let mut waited = Duration::ZERO;
    let mut deadline = limit;
    let mut starting = false;
    let mut said = false;
    loop {
        match read_result(state_dir, id) {
            Some(LaunchResult::Starting) => {
                if !starting {
                    starting = true;
                    deadline = waited + STARTUP_WAIT;
                }
            }
            Some(result) => return Waited::Result(result),
            None => {}
        }
        if !still_running() {
            // 終わる直前に書かれた結果を取りこぼさない
            return match read_result(state_dir, id) {
                Some(LaunchResult::Starting) | None => Waited::ChildGone,
                Some(result) => Waited::Result(result),
            };
        }
        if waited >= deadline {
            return Waited::TimedOut;
        }
        env.sleep(POLL);
        waited += POLL;
        if !said && waited >= checking_after {
            said = true;
            let _ = writeln!(window, "{CHECKING_LINE}");
            let _ = window.flush();
        }
    }
}
