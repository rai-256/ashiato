// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! わざと止める命令 `stop`（CH37 design D7（仮）・D11（仮））。
//!
//! `stop` は置き場に書いた時刻を持つ `stop-request.json` を書き、収集のプロセスが返す
//! `stop-request.ack.json` を待つ。収集のプロセスは見回りのたびに頼みを読み
//! （更新の `take_handoff` と同じ形）、自分が収集を始めた時刻より前の頼みは受けずに消す。
//! 定期起動が起こし直さないよう `stopped-by-user.txt` を書く（動いていないときはロックを持ったまま、
//! 動いているときは頼みより先に。止まらなかったら自分が書いた印を消す）。
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context as _, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::launch::Env;

const REQUEST: &str = "stop-request.json";
const REQUEST_ACK: &str = "stop-request.ack.json";
/// 収集が受けた頼み。受けた頼みは消さずにこの名前へ移す: 締め切りで頼みが無いとき、`stop` は
/// 収集が受けたのか、ほかの `stop` が消したのかをこれで見分ける（review/code.md R51）。
const REQUEST_TAKEN: &str = "stop-request.taken.json";
/// わざと止めた印（D11）。定期起動はこれがあれば何もしない。
pub const STOPPED_BY_USER: &str = "stopped-by-user.txt";
/// `stop` が止まるのを待つ最長（D7）。
pub const STOP_WAIT: Duration = Duration::from_secs(30);

const STOPPED_TEXT: &str = "止めました。次に手で起動するまで、定期起動からは起こしません";
const NOT_RUNNING_TEXT: &str = "動いていません。次に手で起動するまで、定期起動からは起こしません";
const ENDED_TEXT: &str =
    "収集アプリは止める前に終わっていました（正しく止めた印がありません）。次に手で起動するまで、定期起動からは起こしません";

#[derive(Debug, Serialize, Deserialize)]
struct Request {
    at: DateTime<Utc>,
}

fn path(state_dir: &Path, name: &str) -> PathBuf {
    state_dir.join(name)
}

/// 収集のプロセスが、見回りのたびに止める頼みを読む。
/// `started_at` より前に書かれた頼みは受けずに消す（止まらなかった `stop` の頼みで次の起動が止まらない）。
/// 受けたら頼みを `stop-request.taken.json` へ移して `true`（応答は `rt.stop()` の後に `acknowledge_stop` で返す）。
/// ファイルを読めない（ほかのプロセスが一瞬開いている）ときは `Err` を返す。呼び手は収集を止めず、次の見回りで読み直す。
/// 移せなければ、読んだ中身を受けた頼みとして書いてから頼みを消す（review/code.md R52）。
/// それも書けなければログに 1 行残し、受けた頼みは受ける（次の起動は自分の `started_at` より前の頼みとして消す）。
pub fn take_stop_request(state_dir: &Path, started_at: DateTime<Utc>) -> Result<bool> {
    take_stop_request_moving(state_dir, started_at, &mut |from, to| {
        std::fs::rename(from, to)
    })
}

/// `take_stop_request` の本体。頼みを受けた頼みへ移す 1 歩（`rename`）を差し替えられる: 試験が移せなかったときの
/// 扱い（R52）を固定するための口。本番は `take_stop_request` だけを使う。
#[doc(hidden)]
pub fn take_stop_request_moving(
    state_dir: &Path,
    started_at: DateTime<Utc>,
    rename: &mut dyn FnMut(&Path, &Path) -> std::io::Result<()>,
) -> Result<bool> {
    let request = path(state_dir, REQUEST);
    let bytes = match std::fs::read(&request) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(anyhow::Error::from(error).context("止める頼みを読めない")),
    };
    // 読めない頼みは古いものと同じに扱って消す（残すと毎回の見回りで読み直す）
    let accepted = serde_json::from_slice::<Request>(&bytes).is_ok_and(|r| r.at >= started_at);
    if accepted {
        let taken = path(state_dir, REQUEST_TAKEN);
        if rename(&request, &taken).is_ok() {
            return Ok(true);
        }
        // 移せなくても、頼みを消す**前に**受けた頼みを書く: 締め切りで頼みが無いとき、`stop` が
        // 「ほかの `stop` が消しただけ」と読んで印を消さない（R44 の結末を戻さない。R52）
        if crate::fsutil::atomic_write(&taken, &bytes).is_err() {
            tracing::warn!(
                "{}",
                crate::telemetry::line("stop_request_taken_unrecorded", None, None, None)
            );
        }
    }
    let _ = std::fs::remove_file(&request);
    Ok(accepted)
}

/// 収集を始めると決めたときに、前の回に受けた頼み `stop-request.taken.json` を消す（置き場に残し続けない。
/// review/code.md R53）。前の回の収集はロックを外して終わっているので、その頼みを待つ `stop` は無い。
/// 無いこと以外の理由で消せなくても始める（時刻で数えるので、残った古い頼みは「受けた」と読まない）。
pub fn clear_taken_request(state_dir: &Path) {
    match std::fs::remove_file(path(state_dir, REQUEST_TAKEN)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => tracing::warn!(
            "{}",
            crate::telemetry::line("stop_request_taken_clear_failed", None, None, None)
        ),
    }
}

/// 止まったことを `stop` へ知らせる。`rt.stop()` が終わった後に呼ぶ。
pub fn acknowledge_stop(state_dir: &Path) -> Result<()> {
    crate::fsutil::atomic_write(&path(state_dir, REQUEST_ACK), br#"{}"#)
}

/// 収集のプロセスの受け手の 1 歩。頼みを受けたら `stop`（`rt.stop()`）を走らせ、**その後で**だけ止まった印を返す（D7）。
/// 受けて止めたら `true`。頼みが無い・古いなら `stop` を呼ばずに `false`。
/// 頼みのファイルを一瞬読めないだけなら収集を終わらせない（`false`。次の見回りで読み直す。review/code.md R15）。
pub fn serve_stop_request(
    state_dir: &Path,
    started_at: DateTime<Utc>,
    stop: impl FnOnce(),
) -> Result<bool> {
    match take_stop_request(state_dir, started_at) {
        Ok(true) => {}
        Ok(false) => return Ok(false),
        Err(_) => {
            tracing::warn!(
                "{}",
                crate::telemetry::line("stop_request_unreadable", None, None, None)
            );
            return Ok(false);
        }
    }
    stop();
    acknowledge_stop(state_dir)?;
    Ok(true)
}

/// 手での起動・`--autostart`・`--update` の起動が収集を始めたときに、わざと止めた印を消す。
/// 印が無い・消せたら `true`。無いこと以外の理由で消せなければログに 1 行残して `false`
/// （印が残ると定期起動は起こさないままになるので、黙らない。review/code.md R34）。
pub fn clear_stopped_by_user(state_dir: &Path) -> bool {
    match std::fs::remove_file(path(state_dir, STOPPED_BY_USER)) {
        Ok(()) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => {
            tracing::warn!(
                "{}",
                crate::telemetry::line("stopped_by_user_clear_failed", None, None, None)
            );
            false
        }
    }
}

/// ロックを取って収集を始めると決めた後の「わざと止めた」印の扱い（D3 の表・D11）。始めてよければ `true`。
/// 定期起動は印を消さず、印があれば始めない —— 起こした側が印を見てから子がロックを取るまでの間に
/// `stop` が印を書いても、利用者が止めたことを消さない（review/code.md R9）。ほかの起動は印を消して始める。
pub fn settle_stopped_by_user(state_dir: &Path, kind: crate::launch::LaunchKind) -> bool {
    if kind == crate::launch::LaunchKind::Scheduled {
        return !is_stopped_by_user(state_dir);
    }
    // 消せなくても始める（利用者が起動した。消せなかったことはログに残る）
    let _ = clear_stopped_by_user(state_dir);
    true
}

/// 定期起動が見る：わざと止めた印があるか。
pub fn is_stopped_by_user(state_dir: &Path) -> bool {
    path(state_dir, STOPPED_BY_USER).exists()
}

fn write_stopped_by_user(state_dir: &Path, text: &str) -> Result<()> {
    crate::fsutil::atomic_write(&path(state_dir, STOPPED_BY_USER), text.as_bytes())
        .context("わざと止めた印を書けない")
}

/// `stop` の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopOutcome {
    Stopped,
    NotRunning,
    NotStopped,
    /// 応答が無いままロックが外れ、正しく止めた印 `clean-stop.txt` も無い: 収集は頼みと無関係に
    /// 終わっていた（落ちていた）。止めたかった意図には合うので印は残し、終了コードは 0（review/code.md R42）。
    EndedWithoutStopping,
}

impl StopOutcome {
    /// 窓に出す文。動いていないときは、定期起動からも起こさないことまで出す（spec の `stop` の Requirement。review/code.md R30）。
    pub fn message(self) -> &'static str {
        match self {
            Self::Stopped => "止めました",
            Self::NotRunning => NOT_RUNNING_TEXT,
            Self::NotStopped => "止まりませんでした",
            Self::EndedWithoutStopping => ENDED_TEXT,
        }
    }

    pub fn exit_code(self) -> i32 {
        match self {
            Self::Stopped | Self::NotRunning | Self::EndedWithoutStopping => 0,
            Self::NotStopped => 1,
        }
    }
}

/// `stop` の本体。ロックが取れる（動いていない）なら、止まっていた期間の印と
/// 正しく止めた印に触れずに終わる。
///
/// わざと止めた印は、定期起動が起こし直す隙を作らない順で書く（review/code.md R19）:
/// 動いていないときはロックを持ったまま書き、動いているときは止める頼みより**先に**書く
/// （止まらなかったら、自分が書いた印だけを消す）。
/// 収集のプロセスが止まったのに応答を書けなかったときも、ロックが取れるようになれば止まったと読む（R24）。
pub fn run_stop(state_dir: &Path, wait: Duration, env: &dyn Env) -> Result<StopOutcome> {
    run_stop_observing(state_dir, wait, env, &mut observe_collector)
}

/// 収集のプロセスが止まったかを 1 回見る。止まった印（応答）があれば `Answered`、応答が無くても
/// ロックが取れれば `Gone`（収集のプロセスは終わっている。R24）。
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Observed {
    Running,
    Answered,
    Gone,
}

fn observe_collector(state_dir: &Path) -> Observed {
    if path(state_dir, REQUEST_ACK).exists() {
        Observed::Answered
    } else if crate::launch::try_acquire_lock(state_dir)
        .ok()
        .flatten()
        .is_some()
    {
        Observed::Gone
    } else {
        Observed::Running
    }
}

/// `run_stop` の本体。見回りの 1 回（`observe`）を差し替えられる: 試験が締め切りの見回りの中の順
/// （頼みを消してから見る。R33）を固定するための口（review/code.md R41）。本番は `run_stop` だけを使う。
#[doc(hidden)]
pub fn run_stop_observing(
    state_dir: &Path,
    wait: Duration,
    env: &dyn Env,
    observe: &mut dyn FnMut(&Path) -> Observed,
) -> Result<StopOutcome> {
    if let Some(_lock) = crate::launch::try_acquire_lock(state_dir)
        .context("収集アプリが動いているか確かめられない")?
    {
        // `_lock` はこの枝の終わりまで持つ（印を書く前に定期起動の子がロックを取らない）
        write_stopped_by_user(state_dir, NOT_RUNNING_TEXT)?;
        return Ok(StopOutcome::NotRunning);
    }
    let had_mark = is_stopped_by_user(state_dir);
    write_stopped_by_user(state_dir, STOPPED_TEXT)?;
    let ack = path(state_dir, REQUEST_ACK);
    // 前の頼みの応答が残っていても、止まったとは読まない
    let _ = std::fs::remove_file(&ack);
    let at = env.now();
    // 頼みを書いた時刻（ファイルの時刻）。正しく止めた印がこれより後に書かれていれば、今の回が止まって書いた印
    // （収集はロックを取ってから立ち上げの終わりまで前の回の印を残しているので、あるだけでは今の回と言えない。R49）。
    // 置き換える前の一時ファイルから読む: 置き換えた直後に収集が頼みを受けて移しても読める（R50）
    let written = serde_json::to_vec(&Request { at })
        .map_err(anyhow::Error::from)
        .and_then(|bytes| crate::fsutil::atomic_write_stamped(&path(state_dir, REQUEST), &bytes))
        .context("止める頼みを書けない");
    let requested_at = match written {
        Ok(requested_at) => requested_at,
        Err(error) => {
            if !had_mark {
                let _ = clear_stopped_by_user(state_dir); // 消せなければログに残る
            }
            return Err(error);
        }
    };
    let poll = Duration::from_millis(50)
        .min(wait / 4)
        .max(Duration::from_millis(1));
    let mut waited = Duration::ZERO;
    loop {
        // 締め切りでは頼みを**先に**消してから、止まったかを最後にもう一度見る。見てから消すまでの間に
        // 収集が頼みを受けて止まっても「止まりませんでした」にせず、自分が書いた印も消さない（review/code.md R33）
        let deadline = waited >= wait;
        // 締め切りで頼みが既に無く、収集が受けた頼み（この頼みか、後から来たほかの `stop` の頼み）があれば、
        // 収集は頼みを受けて止まる途中（`rt.stop()` の中の送信は最長およそ 30 秒。R44）。
        // 頼みが無くても受けた頼みが無ければ、ほかの `stop` が消しただけで収集は止まらない（R51）
        let accepted = deadline
            && matches!(
                std::fs::remove_file(path(state_dir, REQUEST)),
                Err(ref e) if e.kind() == std::io::ErrorKind::NotFound
            )
            && taken_since(state_dir, at);
        let observed = observe(state_dir);
        if observed != Observed::Running {
            let _ = std::fs::remove_file(&ack);
            // 締め切りの回を除き、ロックが外れただけのときは頼みを残す: ロックを待っていた起動（頼みより前に
            // 起動した）が立ち上げの後に受けて止まる。後から起動したものは自分より前の頼みとして消す（R48）
            // 待つ間に手での起動が印を消していても、止めたことを残す
            write_stopped_by_user(state_dir, STOPPED_TEXT)?;
            // 応答が無く、頼みより後に書かれた正しく止めた印も無ければ、頼みで止まったのでなく落ちていた（R42・R49）
            if observed == Observed::Gone && !clean_stop_written_since(state_dir, requested_at) {
                return Ok(StopOutcome::EndedWithoutStopping);
            }
            return Ok(StopOutcome::Stopped);
        }
        if deadline {
            // 収集が頼みを受けて止まる途中なら、わざと止めた印は消さない: 収集はこの後に止まり、
            // 印が無いと定期起動が 10 分以内に起こし直す（R44）。窓の文と終了コードは spec どおり「止まりませんでした」
            if !had_mark && !accepted {
                let _ = clear_stopped_by_user(state_dir); // 消せなければログに残る
            }
            return Ok(StopOutcome::NotStopped);
        }
        env.sleep(poll);
        waited += poll;
    }
}

/// 収集が、`at` 以後に書かれた頼みを受けたか（`stop-request.taken.json` の時刻で見る。前の回に受けた頼みは数えない）。
fn taken_since(state_dir: &Path, at: DateTime<Utc>) -> bool {
    std::fs::read(path(state_dir, REQUEST_TAKEN))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Request>(&bytes).ok())
        .is_some_and(|taken| taken.at >= at)
}

/// 正しく止めた印 `clean-stop.txt` が、頼みを書いた時刻より後（同時を含む）に書かれたか。
/// 頼みの時刻を読めなかったときは、印があるかだけを見る。
fn clean_stop_written_since(state_dir: &Path, requested_at: Option<std::time::SystemTime>) -> bool {
    let marker = crate::marker::Marker::new(state_dir);
    let Some(requested_at) = requested_at else {
        return marker.has_clean_stop();
    };
    marker
        .clean_stop_modified()
        .is_some_and(|written| written >= requested_at)
}
