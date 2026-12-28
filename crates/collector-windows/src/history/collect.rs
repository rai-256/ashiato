// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 見つけたプロファイルの履歴を取得し、未送信へ積む（ST08 design D3 / D10）。
//!
//! 読みと積む分の組み立て・帳面の書き込みは別のスレッド（[`HistoryWorker`]）で行い、
//! **積むのは見回りの側**（`Runtime`）で 1 回 [`QUEUE_PER_TICK`] 件まで（deep.md 第 5 回 Q9）。
//! 成功とみなすのは、未送信に積み終えて帳面を書いた**後**だけ。
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context as _;
use chrono::{DateTime, Utc};

use crate::contract::IngestRequest;
use crate::exclusion::Exclusions;
use crate::history::contract::{Visit, LOGICAL_SOURCE};
use crate::history::fetch::{
    apply_history_exclusions, apply_vanished, detect_vanished_if_readable, mark_queued,
    mark_sent_version, next_version, select_new_or_changed, still_present, vanished_chunks,
    HistorySchedule, HistoryWorker, VanishedVisit,
};
use crate::history::ledger::LedgerStore;
use crate::history::locate::{self, Browser};
use crate::history::not_stored::{NotStored, Unsent};
use crate::history::read::{self, ReadHistory};
use crate::pause::Span;

/// 未送信の「消えた」記録に既に載っている消えた訪問の識別子（ブラウザの名前・プロファイルのディレクトリ名ごと。
/// CH34 design D4）。取得を始める時に見回りの側が写して渡し、`queue_vanished` が新しく積む分から除く。
pub type PendingVanished = BTreeMap<(String, String), BTreeSet<String>>;

/// 未送信の行から、「消えた」記録に載っている消えた訪問を写す（取得を始める時に見回りの側が呼ぶ）。
pub fn pending_vanished_of(unsent: &[crate::contract::IngestRequest]) -> PendingVanished {
    let mut pending = PendingVanished::new();
    for req in unsent {
        let p = &req.payload;
        if req.logical_source != crate::history::contract::LOGICAL_SOURCE || p["kind"] != "vanished"
        {
            continue;
        }
        let (Some(browser), Some(dir), Some(items)) = (
            p["browser"].as_str(),
            p["profile_dir"].as_str(),
            p["vanished"].as_array(),
        ) else {
            continue;
        };
        pending
            .entry((browser.to_owned(), dir.to_owned()))
            .or_default()
            .extend(
                items
                    .iter()
                    .filter_map(|i| i["external_id"].as_str().map(str::to_owned)),
            );
    }
    pending
}

/// 1 プロファイルの読み結果。読めなかったときは `Err`（空の履歴と区別する）。
#[derive(Debug)]
pub struct ProfileRead {
    pub browser: Browser,
    pub directory: String,
    pub visits: anyhow::Result<ReadHistory>,
}

/// 1 回の取得で読んだもの全部。
#[derive(Debug, Default)]
pub struct ReadOutcome {
    pub profiles: Vec<ProfileRead>,
    /// ブラウザごとの「ディレクトリ名 → 表示名」（design D1）
    pub names: Vec<(Browser, BTreeMap<String, Option<String>>)>,
}

/// 見つかったプロファイル 1 つの、履歴を読めた（開けた）かどうか。生存信号の取得可否の材料（design D12）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileHealth {
    pub browser: Browser,
    pub directory: String,
    pub readable: bool,
}

/// 履歴 DB を読む側。**実機では [`FsHistoryReader`]、試験では差し替える。**
///
/// `tmp` は写しの置き場（`state_dir/browser-history/tmp`。design D2）。
pub trait HistoryReader: Send + Sync + 'static {
    fn read(&self, tmp: &Path) -> anyhow::Result<ReadOutcome>;

    /// 見つかった対象の写しを取って開けるか（`SELECT` まで）だけを確かめる。行は読まない。
    /// 区間に読みが 1 回も無いときの生存信号が使う（design D12）。
    fn probe(&self, _tmp: &Path) -> Vec<ProfileHealth> {
        Vec::new()
    }

    /// プロファイルのディレクトリそのものが無いと**確かめられた**ときだけ `true`。
    /// 読みに出てこない（読めない・DB が一時的に無い）だけでは `true` にしない（D10）。
    fn profile_dir_absent(&self, _browser: Browser, _directory: &str) -> bool {
        false
    }
}

/// 置き場を探して写しから読む、本物の読み手。
#[derive(Debug, Clone)]
pub struct FsHistoryReader {
    local: PathBuf,
    roaming: PathBuf,
}

impl FsHistoryReader {
    pub fn new(local: PathBuf, roaming: PathBuf) -> Self {
        Self { local, roaming }
    }

    /// `LOCALAPPDATA` / `APPDATA` から作る。どちらかが無ければ `None`（探す先が無い）。
    pub fn from_env() -> Option<Self> {
        Some(Self::new(
            std::env::var_os("LOCALAPPDATA")?.into(),
            std::env::var_os("APPDATA")?.into(),
        ))
    }
}

impl HistoryReader for FsHistoryReader {
    fn read(&self, tmp: &Path) -> anyhow::Result<ReadOutcome> {
        let found = locate::locate(&self.local, &self.roaming);
        let names = Browser::ALL
            .iter()
            .filter(|b| found.iter().any(|p| p.browser == **b))
            .map(|b| {
                let base = b.base(&self.local, &self.roaming);
                (*b, locate::current_mapping(*b, &base, &found))
            })
            .collect();
        let profiles = found
            .iter()
            .map(|p| ProfileRead {
                browser: p.browser,
                directory: p.directory.clone(),
                visits: read::read_visits(p.browser, &p.path, tmp),
            })
            .collect();
        Ok(ReadOutcome { profiles, names })
    }

    fn probe(&self, tmp: &Path) -> Vec<ProfileHealth> {
        locate::locate(&self.local, &self.roaming)
            .into_iter()
            .map(|p| ProfileHealth {
                readable: read::probe_readable(&p.path, tmp).is_ok(),
                browser: p.browser,
                directory: p.directory,
            })
            .collect()
    }

    fn profile_dir_absent(&self, browser: Browser, directory: &str) -> bool {
        // 探す先の根が無いときは、無いとは言えない（環境が違う）
        if ![&self.local, &self.roaming]
            .iter()
            .all(|root| matches!(root.try_exists(), Ok(true)))
        {
            return false;
        }
        // 見つけるときと同じ置き場を候補にする（R71）。置き場ごと無いときは、どの候補も無い
        let base = browser.base(&self.local, &self.roaming);
        let mut candidates = vec![base.join(directory)];
        match browser {
            // Opera の主プロファイルは置き場の直下を `Default` と読む
            Browser::Opera => {
                candidates.push(base.join("_side_profiles").join(directory));
                if directory == "Default" {
                    candidates.push(base.clone());
                }
            }
            // ini に絶対パスで書かれたプロファイルは置き場の外にある
            Browser::Firefox => {
                let ini = self.roaming.join("Mozilla/Firefox/profiles.ini");
                match std::fs::read_to_string(&ini) {
                    Ok(text) => candidates.extend(
                        locate::ini_profile_dirs(&ini, &text)
                            .into_iter()
                            .filter(|d| d.file_name() == Some(std::ffi::OsStr::new(directory))),
                    ),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    // 読めない ini では確かめられない
                    Err(_) => return false,
                }
            }
            _ => {}
        }
        // 在るかどうか確かめられないときは「在る」と読む
        !candidates
            .iter()
            .any(|dir| dir.try_exists().unwrap_or(true))
    }
}

/// 見回り 1 回で未送信に積む履歴の件数の上限。残りは次の見回りへ回す（deep.md 第 5 回 Q9）。
///
/// 積むのは見回りのスレッドなので、1 回の取得の全件を一度に積むと、件数に比例して見回りが戻らない
/// （Windows 実機で 15 万件 148 秒。review/code.md R68）。
pub const QUEUE_PER_TICK: usize = 2_000;

/// 読めなかったプロファイルだけが理由で、取得を成功にしなかったこと。
/// 積み込みと帳面はほかのプロファイルの分まで済んでいるので、「送る準備の失敗」には数えない（Q10）。
#[derive(Debug)]
struct UnreadableProfiles;

impl std::fmt::Display for UnreadableProfiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("読めなかったプロファイルがある")
    }
}

impl std::error::Error for UnreadableProfiles {}

/// 訪問をまとめて未送信へ積む口（2 つめの引数は載せる版 = `source_updated_at`。design D15 / D16（仮））。
pub type QueueVisits<'q> = dyn FnMut(&[Visit], DateTime<Utc>) -> anyhow::Result<()> + 'q;

/// 取得 1 回の、生存信号の数えへ渡す結果（design D12）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchReport {
    pub profiles: Vec<ProfileHealth>,
    /// 送る準備（除外の登録を読む・未送信に積む・帳面と前回の成功を書く）まで済んだか（deep.md 第 5 回 Q10）
    pub queued: bool,
    /// 送った版の最大値のファイルがあるのに読めず、退避したか（deep.md 第 8 回 Q13）
    pub sent_version_unreadable: bool,
}

/// 読んだ後、見回りが未送信に積む分と、積み終えてから書く帳面。
struct Plan {
    items: VecDeque<Visit>,
    /// 積み終える前に書くと、落ちたときに積んでいない訪問を「送った」と読む
    stores: Vec<LedgerStore>,
    unreadable: usize,
    /// 読んだ時刻（前回の成功）
    read_at: DateTime<Utc>,
    /// 載せる版（`source_updated_at`）。読んだ時刻。ただし前に送った版より前にしない（deep.md 第 6 回 Q11 / D15・D16（仮））
    version: DateTime<Utc>,
    queued: usize,
}

/// 別スレッドで読み、積む分を組んだもの。
struct Fetched {
    health: Vec<ProfileHealth>,
    skipped: usize,
    quarantined: usize,
    sent_version_unreadable: bool,
    plan: anyhow::Result<Plan>,
}

/// 取得 1 回の段。**どの段も見回りを待たせない**（積むのだけが見回りの側で、1 回 [`QUEUE_PER_TICK`] 件まで）。
enum Stage {
    Idle,
    /// 読みと、積む分の組み立て（別スレッド）
    Reading(HistoryWorker<Fetched>),
    /// 見回りごとに少しずつ未送信へ積む
    Queueing(Plan, Vec<ProfileHealth>),
    /// 帳面と前回の成功を書く（別スレッド）
    Saving(HistoryWorker<usize>, Vec<ProfileHealth>, DateTime<Utc>),
}

/// 取得の契機・別スレッドの読み・未送信への積み込みを持つ。
pub struct HistoryCollector {
    reader: Arc<dyn HistoryReader>,
    dir: PathBuf,
    exclusions_path: PathBuf,
    schedule: HistorySchedule,
    stage: Stage,
    /// 別スレッドの「開けるかの確かめ」（生存信号の前。読みとは別）
    probe: Option<HistoryWorker<Vec<ProfileHealth>>>,
    /// 終わったが、生存信号の数えへまだ渡していない取得の結果
    report: Option<FetchReport>,
    /// 直近に終わった取得が送る準備を終えられなかったか。**起動をまたいで残す**（印のファイル [`NOT_QUEUED_MARK`]）。
    /// 確かめは開けるかしか見ないので、これと合わせて「取得できる」を決める（2026-10-12 の整合の確認 K1。Q10）
    last_not_queued: bool,
    /// まだログに出していない、飛ばした行の数（R59）
    skipped_rows: usize,
    /// まだログに出していない、壊れていて退避した帳面の数（R63）
    quarantined: usize,
    /// まだログに出していない、「送る準備を終えられなかった」の印を消せなかった数（R82）。
    /// 消せない印が残ると、次の起動の直後の生存信号が「取得できない」のままになる
    mark_remove_failed: usize,
    /// 終わっていない取得で、送った版の最大値が読めなかったか（[`FetchReport`] へ渡す）
    sent_version_unreadable: bool,
    /// 次の取得で使う、未送信の「消えた」記録に載っている訪問（取得を始める時に見回りの側が渡す）
    pending_vanished: PendingVanished,
    /// 本人が止めた時間（取得を始める時に見回りの側が渡す。issue #612）
    pauses: Vec<Span>,
    /// 止めていた時間が止めていない事になったので、契機を待たずに読み直す
    reread: bool,
    /// S-01 が止めた時間の物として入れなかった訪問
    not_stored: NotStored,
    /// 止め始めの読みを試した回数と、その停止の始まり
    last_read: Option<(DateTime<Utc>, u32)>,
    /// 止めていない事になって読み直す時間の、いちばん早い時刻。読み切れたら消す
    owed: Option<DateTime<Utc>>,
    /// いまの取得が受け持つ `owed`（取得の間に増えた分と分ける）
    reading: Option<DateTime<Utc>>,
}

impl std::fmt::Debug for HistoryCollector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HistoryCollector")
            .field("reading", &self.is_reading())
            .finish()
    }
}

/// これより長く間が空く停止では、止め始めに 1 回読む。Chromium が訪問を消す 90 日より十分に短くする。
const LONG_PAUSE: chrono::Duration = chrono::Duration::days(60);
/// 止め始めの読みを試す回数。読めないプロファイルが残っても、止めている間ずっと読み続けない。
const LAST_READ_TRIES: u32 = 10;

/// 入らなかった訪問の控え（[`NotStored`]）でプロファイルを指す名前。
fn profile_key(browser: Browser, directory: &str) -> String {
    format!("{}/{directory}", browser.name())
}

/// 直近の取得が送る準備を終えられなかった印。在れば「取得できない」（中身は持たない）。
const NOT_QUEUED_MARK: &str = "last_not_queued";

/// 送った版の最大値の置き場（design D16（仮））。**帳面とは別のファイル** —— 帳面を退避しても消えない。
const SENT_VERSION: &str = "sent_version.json";

#[derive(serde::Serialize, serde::Deserialize)]
struct SentVersion {
    sent_version: DateTime<Utc>,
}

/// 読めなかった送った版の最大値の退避先。上書きせずに中身を残す（deep.md 第 8 回 Q13）。
const SENT_VERSION_BROKEN: &str = "sent_version.broken.json";

/// 送った版の最大値を読む。無ければ `None`（初回・保存場所ごと消えた後。帳面の各訪問の前の版と読んだ時刻で決める）。
///
/// ファイルがあるのに読めなければ、低い版で上書きしないよう [`SENT_VERSION_BROKEN`] へ退避して `None` を返し、
/// `unreadable` を立てる（生存信号に種別で載せる。deep.md 第 8 回 Q13 / D17（仮））。退避できなければ
/// 送る準備の失敗にする（読めないファイルの上に書くことになる。D16 の「書けなければ」と同じ）。
fn read_sent_version(dir: &Path, unreadable: &Cell<bool>) -> anyhow::Result<Option<DateTime<Utc>>> {
    let path = dir.join(SENT_VERSION);
    let parsed = match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice::<SentVersion>(&bytes).ok(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => None,
    };
    if let Some(s) = parsed {
        return Ok(Some(s.sent_version));
    }
    unreadable.set(true);
    std::fs::rename(&path, dir.join(SENT_VERSION_BROKEN))
        .context("読めない送った版の最大値を退避できない")?;
    Ok(None)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct LastSuccess {
    last_success: DateTime<Utc>,
}

impl HistoryCollector {
    /// `state_dir/browser-history/` を置き場にする。前回の成功が読めなければ「初めて」と同じに扱う。
    pub fn new(
        reader: Arc<dyn HistoryReader>,
        state_dir: &std::path::Path,
        exclusions_path: &std::path::Path,
    ) -> Self {
        let dir = state_dir.join("browser-history");
        let last = std::fs::read(dir.join("last_success.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<LastSuccess>(&b).ok())
            .map(|l| l.last_success);
        let last_not_queued = dir.join(NOT_QUEUED_MARK).exists();
        let not_stored = NotStored::open(&dir);
        Self {
            reader,
            dir,
            exclusions_path: exclusions_path.to_path_buf(),
            schedule: HistorySchedule::with_last_success(last),
            stage: Stage::Idle,
            probe: None,
            report: None,
            last_not_queued,
            skipped_rows: 0,
            quarantined: 0,
            mark_remove_failed: 0,
            sent_version_unreadable: false,
            pending_vanished: PendingVanished::new(),
            pauses: Vec::new(),
            reread: false,
            not_stored,
            last_read: None,
            owed: None,
            reading: None,
        }
    }

    /// 本人が止めた時間を渡す。次に始める取得は、その時間の訪問を積まない。**帳面にも書かない**ので、
    /// 後から止めていない事になれば（画面で早めに再開されていた）、次の取得が新しい訪問として拾う。
    pub fn set_pauses(&mut self, pauses: Vec<Span>) {
        self.pauses = pauses;
    }

    /// 24 時間の契機を待たずに、`from` からの訪問を拾い直す。
    pub fn request_reread(&mut self, from: DateTime<Utc>) {
        self.reread = true;
        self.owed = Some(self.owed.map_or(from, |at| at.min(from)));
        // 長い停止の間に分かった分は、止め始めの読みが済んでいても、もう一度読む
        self.last_read = None;
    }

    /// 長い停止 `pause` に入った時に、止め始めより前の取り残しを 1 回だけ読む（読んだ分から、止めた時間の訪問は除く）。
    /// ブラウザは古い訪問を消すので（Chromium は 90 日）、再開してからでは取れない。短い停止なら読まない ——
    /// 再開した後の取得で間に合う。読めなければ間隔を空けて試し直し、[`LAST_READ_TRIES`] 回で諦める
    /// （停止ごとに数える。停止の前から読めないプロファイルがあっても、読めるほうの取り残しは拾う）。
    pub fn wants_last_read(&mut self, pause: Span) -> bool {
        let tries = match self.last_read {
            Some((start, tries)) if start == pause.start_at => tries,
            _ => {
                self.last_read = Some((pause.start_at, 0));
                0
            }
        };
        // まだ読めていない分のいちばん早い時刻。読めた事がまだ無ければ、止め始めから数える
        let last = self.schedule.last_success().unwrap_or(pause.start_at);
        let unread =
            (last < pause.start_at || self.schedule.last_success().is_none()).then_some(last);
        let from = unread.into_iter().chain(self.owed).min();
        let wants =
            from.is_some_and(|from| pause.end_at - from >= LONG_PAUSE) && tries < LAST_READ_TRIES;
        self.reread |= wants && tries == 0;
        wants
    }

    /// S-01 が入れなかった記録を渡す（未送信から取り除く前）。覚えるのは訪問だけ —— 「消えた」「除外した件数」
    /// 「表示名」はブラウザから読み直せない。
    pub fn note_not_stored(&mut self, records: &[&IngestRequest]) -> anyhow::Result<()> {
        let visits = records
            .iter()
            .filter(|r| r.logical_source == LOGICAL_SOURCE && r.payload["kind"] == "visit")
            .filter_map(|r| {
                let at = DateTime::parse_from_rfc3339(&r.event_time).ok()?;
                Some((r.external_id.clone()?, at.with_timezone(&Utc)))
            })
            .collect();
        self.not_stored.add(visits)
    }

    /// 止めた時間を聞いた後に呼ぶ。入らなかった訪問が止めていない事になっていたら、契機を待たずに読み直す。
    pub fn heard_pauses(&mut self, spans: &[Span], wall: DateTime<Utc>) {
        if let Some(from) = self.not_stored.wants_reread(spans, wall) {
            self.request_reread(from);
        }
    }

    fn due(&self, wall: DateTime<Utc>) -> bool {
        self.reread || self.schedule.due(wall)
    }

    /// 次の `tick` が取得を始めるか（見回りが未送信を写すかどうかの判定。契機でないときは写さない）。
    pub fn starts_fetch(&self, wall: DateTime<Utc>) -> bool {
        matches!(self.stage, Stage::Idle) && self.due(wall)
    }

    /// 未送信の「消えた」記録に載っている訪問を渡す。次に始める取得の `queue_vanished` が、これらを新しく積む分から除く
    /// （版をまたぐやり直しで同じ訪問を 2 件目に積まない。CH34 design D4）。
    pub fn set_pending_vanished(&mut self, pending: PendingVanished) {
        self.pending_vanished = pending;
    }

    /// 写しの置き場（design D2）。
    fn tmp(&self) -> PathBuf {
        self.dir.join("tmp")
    }

    /// 前のプロセスが残した写しを消す。起動時に 1 回、読みを始める前に呼ぶ（R60）。
    pub fn sweep_copies(&self) -> std::io::Result<()> {
        read::sweep_copies(&self.tmp())
    }

    /// ログに件数だけ出す出来事（種別, 件数）を返して 0 に戻す。0 件のものは返さない。
    /// URL・パス・表示名は持たない（`telemetry::history_line` に渡す）。
    pub fn take_log_counts(&mut self) -> Vec<(&'static str, usize)> {
        [
            (
                "history_rows_skipped",
                std::mem::take(&mut self.skipped_rows),
            ),
            (
                "history_ledger_quarantined",
                std::mem::take(&mut self.quarantined),
            ),
            ("history_copy_cleanup_failed", read::take_cleanup_failures()),
            (
                "history_not_queued_mark_remove_failed",
                std::mem::take(&mut self.mark_remove_failed),
            ),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .collect()
    }

    /// 前回から終わった取得の結果を渡す（読みが終わらなかった取得は無い）。`profiles` が空なら「1 つも見つからない」。
    pub fn take_report(&mut self) -> Option<FetchReport> {
        self.report.take()
    }

    /// 開けるかの確かめを別スレッドで始める。
    pub fn start_probe(&mut self) {
        if self.probe.is_none() {
            let (reader, tmp) = (Arc::clone(&self.reader), self.tmp());
            self.probe = Some(HistoryWorker::spawn(move || Ok(reader.probe(&tmp))));
        }
    }

    /// 直近に終わった取得が送る準備まで済んだか（前のプロセスの取得も含む）。取得がまだ 1 回も無ければ真。
    pub fn last_fetch_queued(&self) -> bool {
        !self.last_not_queued
    }

    pub fn is_probing(&self) -> bool {
        self.probe.is_some()
    }

    /// 確かめが終わっていれば結果を返す。終わっていなければ `None`（待たない）。
    pub fn poll_probe(&mut self) -> Option<Vec<ProfileHealth>> {
        if !self.probe.as_ref()?.is_finished() {
            return None;
        }
        // 確かめの thread が落ちたら、見つからなかったと同じ扱い（理由の無い「取れる」にしない）
        Some(self.probe.take()?.join().unwrap_or_default())
    }

    /// 取得の最中か（読みを始めて、まだ積み終えて帳面を書き終えていない）。
    pub fn is_reading(&self) -> bool {
        !matches!(self.stage, Stage::Idle)
    }

    /// 見回りごとに呼ぶ。取得を 1 段ずつ進め、終わった回に結果（積んだ件数）を返す。
    /// 契機に達していれば読みを別スレッドで始める。**読みも帳面の書き込みも待たず、積むのは 1 回 [`QUEUE_PER_TICK`] 件まで。**
    ///
    /// `queue` は訪問をまとめて未送信へ積む（2 つめの引数は載せる版。読んだ時刻。ただし前に送った版より前にしない。D15）。
    pub fn tick(
        &mut self,
        wall: DateTime<Utc>,
        queue: &mut QueueVisits<'_>,
    ) -> Option<anyhow::Result<usize>> {
        if let Stage::Reading(worker) = &self.stage {
            if !worker.is_finished() {
                return None;
            }
            let Stage::Reading(worker) = std::mem::replace(&mut self.stage, Stage::Idle) else {
                unreachable!()
            };
            let fetched = match worker.join() {
                Ok(f) => f,
                // 読みそのものが落ちた（thread の panic）。読めたプロファイルは分からないが、
                // 送る準備を終えられなかった取得として数える（確かめの「開ける」で取得できるにしない。K4）
                Err(e) => return Some(self.finish(wall, None, Vec::new(), Err(e))),
            };
            self.skipped_rows += fetched.skipped;
            self.quarantined += fetched.quarantined;
            self.sent_version_unreadable = fetched.sent_version_unreadable;
            match fetched.plan {
                Ok(plan) => self.stage = Stage::Queueing(plan, fetched.health),
                Err(e) => return Some(self.finish(wall, None, fetched.health, Err(e))),
            }
        }
        if let Stage::Queueing(plan, _) = &mut self.stage {
            let n = plan.items.len().min(QUEUE_PER_TICK);
            let chunk: Vec<Visit> = plan.items.drain(..n).collect();
            let queued = if chunk.is_empty() {
                Ok(())
            } else {
                queue(&chunk, plan.version)
            };
            if queued.is_ok() {
                self.not_stored.queued(chunk.iter().map(|v| &v.external_id));
            }
            let more = !plan.items.is_empty();
            let Stage::Queueing(plan, health) = std::mem::replace(&mut self.stage, Stage::Idle)
            else {
                unreachable!()
            };
            if let Err(e) = queued {
                return Some(self.finish(wall, None, health, Err(e)));
            }
            if more {
                self.stage = Stage::Queueing(plan, health);
            } else {
                let read_at = plan.read_at;
                let dir = self.dir.clone();
                self.stage = Stage::Saving(
                    HistoryWorker::spawn(move || plan.save(&dir)),
                    health,
                    read_at,
                );
            }
            return None;
        }
        if let Stage::Saving(worker, ..) = &self.stage {
            if !worker.is_finished() {
                return None;
            }
            let Stage::Saving(worker, health, read_at) =
                std::mem::replace(&mut self.stage, Stage::Idle)
            else {
                unreachable!()
            };
            let saved = worker.join();
            // 読めなかったプロファイルが残っていても、読めた分は帳面まで済んでいる
            if saved
                .as_ref()
                .map_or_else(|e| e.is::<UnreadableProfiles>(), |_| true)
            {
                let read = health.iter().filter(|h| h.readable);
                self.not_stored
                    .fetched(read.map(|h| profile_key(h.browser, &h.directory)));
            }
            return Some(self.finish(wall, Some(read_at), health, saved));
        }
        if self.due(wall) {
            self.reread = false;
            self.reading = self.owed.take();
            let resting = self.pauses.iter().any(|s| s.contains(wall));
            if let (true, Some((_, tries))) = (resting, &mut self.last_read) {
                *tries += 1;
            }
            let planner = Planner {
                reader: Arc::clone(&self.reader),
                dir: self.dir.clone(),
                exclusions_path: self.exclusions_path.clone(),
                quarantined: Cell::new(0),
                sent_version_unreadable: Cell::new(false),
                pending_vanished: std::mem::take(&mut self.pending_vanished),
                pauses: self.pauses.clone(),
                not_stored: self.not_stored.unsent(),
            };
            self.stage = Stage::Reading(HistoryWorker::spawn(move || planner.fetch(wall)));
        }
        None
    }

    /// 取得 1 回を閉じる。成功なら前回の成功を読んだ時刻へ進め、生存信号の数えへ結果を渡す。
    fn finish(
        &mut self,
        wall: DateTime<Utc>,
        read_at: Option<DateTime<Utc>>,
        health: Vec<ProfileHealth>,
        result: anyhow::Result<usize>,
    ) -> anyhow::Result<usize> {
        let queued = match &result {
            Ok(_) => true,
            Err(e) => e.downcast_ref::<UnreadableProfiles>().is_some(),
        };
        match (&result, read_at) {
            (Ok(_), Some(at)) => {
                self.schedule.succeeded(at);
                self.reading = None;
            }
            _ => {
                self.schedule.failed(wall);
                self.owed = self.owed.into_iter().chain(self.reading.take()).min();
            }
        }
        self.remember_queued(queued);
        self.report = Some(FetchReport {
            profiles: health,
            queued,
            sent_version_unreadable: std::mem::take(&mut self.sent_version_unreadable),
        });
        result
    }

    /// 送る準備まで済んだかを印のファイルに残す。書けなくても（置き場に書けないことこそ失敗の理由でありうる）
    /// このプロセスの間は覚えている。
    fn remember_queued(&mut self, queued: bool) {
        self.last_not_queued = !queued;
        let mark = self.dir.join(NOT_QUEUED_MARK);
        if queued {
            // 印が無いのは普通（直近の取得も済んでいた）。それ以外の失敗は件数だけログへ（R82）
            if let Err(e) = std::fs::remove_file(&mark) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    self.mark_remove_failed += 1;
                }
            }
        } else {
            std::fs::create_dir_all(&self.dir)
                .and_then(|()| std::fs::write(&mark, b""))
                .ok();
        }
    }
}

#[cfg(test)]
impl HistoryCollector {
    /// 別スレッド（確かめ・読み・帳面の書き込み）が 1 本も動いていないか（試験だけ）。
    /// 結果を受け取る前（`Reading` / `Saving` のまま）でも、スレッドが終わっていれば真。
    /// 試験が置き場の `TempDir` を消す前に待つのに使う（消えた後に書くと置き場を作り直して漏れる。CH03 R2）。
    pub(crate) fn threads_finished(&self) -> bool {
        let stage = match &self.stage {
            Stage::Reading(w) => w.is_finished(),
            Stage::Saving(w, ..) => w.is_finished(),
            Stage::Idle | Stage::Queueing(..) => true,
        };
        stage && self.probe.as_ref().is_none_or(HistoryWorker::is_finished)
    }
}

impl Plan {
    /// 積み終えた後に帳面を書き、読めなかったプロファイルが無ければ前回の成功を書く。
    fn save(self, dir: &Path) -> anyhow::Result<usize> {
        for store in &self.stores {
            store.save()?;
        }
        if self.unreadable > 0 {
            return Err(UnreadableProfiles.into());
        }
        crate::fsutil::atomic_write(
            &dir.join("last_success.json"),
            &serde_json::to_vec(&LastSuccess {
                last_success: self.read_at,
            })?,
        )?;
        Ok(self.queued)
    }
}

/// `at` を止めていれば、その停止（続けて止めていれば最初の停止）の直前の時刻。止めていなければ `at` のまま。
fn before_pause(pauses: &[Span], mut at: DateTime<Utc>) -> DateTime<Utc> {
    while let Some(s) = pauses.iter().find(|s| s.contains(at)) {
        at = s.start_at - chrono::Duration::microseconds(1);
    }
    at
}

/// 読みと、積む分の組み立て。別スレッドで動く（件数に比例する仕事を見回りに残さない。Q9）。
struct Planner {
    reader: Arc<dyn HistoryReader>,
    dir: PathBuf,
    exclusions_path: PathBuf,
    quarantined: Cell<usize>,
    sent_version_unreadable: Cell<bool>,
    /// 未送信の「消えた」記録に既に載っている訪問（取得を始める時の写し）
    pending_vanished: PendingVanished,
    /// 本人が止めた時間
    pauses: Vec<Span>,
    /// S-01 が入れなかった訪問
    not_stored: Unsent,
}

impl Planner {
    fn fetch(self, wall: DateTime<Utc>) -> anyhow::Result<Fetched> {
        let outcome = self.reader.read(&self.dir.join("tmp"))?;
        let health = outcome
            .profiles
            .iter()
            .map(|p| ProfileHealth {
                browser: p.browser,
                directory: p.directory.clone(),
                readable: p.visits.is_ok(),
            })
            .collect();
        let skipped = outcome
            .profiles
            .iter()
            .filter_map(|p| p.visits.as_ref().ok())
            .map(|r| r.skipped)
            .sum();
        let plan = self.plan(outcome, wall);
        Ok(Fetched {
            health,
            skipped,
            quarantined: self.quarantined.get(),
            sent_version_unreadable: self.sent_version_unreadable.get(),
            plan,
        })
    }

    /// 積む分を順に組み、帳面は書かずに持つ（積み終えてから書く）。
    fn plan(&self, outcome: ReadOutcome, wall: DateTime<Utc>) -> anyhow::Result<Plan> {
        let exclusions = Exclusions::load(&self.exclusions_path)
            .context("除外の登録を読めないので履歴を送らない")?;
        // 止め始めの読みでは「消えた」「表示名」を積まない。読んだ時刻で作るので、いま積むと S-01 が止めた時間の物として
        // 入れず、帳面にだけ「送った」と残る。再開した後の取得に任せる。除外した件数は、止める前の訪問だけを数えるので、
        // 止める直前の時刻で積む（除外の印を帳面に残さないと、後で URL を失った訪問が規則に当たらず送られる）
        let before = before_pause(&self.pauses, wall);
        let resting = before != wall;
        let mut items = Vec::new();
        let mut stores = BTreeMap::new();
        let mut unreadable = 0;
        // 積む訪問の識別子（帳面ごと）。版が決まってから前に送った版として記録する
        let mut sent: Vec<(Browser, String, Vec<String>)> = Vec::new();
        for profile in &outcome.profiles {
            let Ok(read) = &profile.visits else {
                unreadable += 1;
                continue;
            };
            let store = self.ledger(&mut stores, profile.browser, &profile.directory)?;
            let visits = read
                .visits
                .iter()
                .map(|v| Visit::from_read(profile.browser, &profile.directory, v))
                .collect::<anyhow::Result<Vec<_>>>()?;
            // 本人が止めた時間の訪問は、積まず・帳面にも書かない（除外の件数にも数えない。issue #612）
            let collected: Vec<Visit> = visits
                .iter()
                .filter(|v| !self.pauses.iter().any(|s| s.contains(v.at)))
                .cloned()
                .collect();
            let (kept, newly_excluded) =
                apply_history_exclusions(store.ledger_mut(), &exclusions, &collected);
            // 除外の件数は「その回に新しく除外した数」1 件。0 なら書かない。識別子は中身から決まるので、
            // 積んだ後・帳面の保存の前に落ちたやり直しでも同じ 1 件に畳まれる（D6 / D11）
            if !newly_excluded.is_empty() {
                items.push(Visit::excluded(
                    profile.browser,
                    &profile.directory,
                    before,
                    &newly_excluded,
                )?);
            }
            let fresh = select_new_or_changed(store.ledger(), &kept);
            if !resting {
                // 帳面の最大の訪問番号と比べるので、書き換える前に消えた訪問を見つける
                let max_visit_id = read.visits.iter().map(|v| v.id).max();
                let seen = still_present(store.ledger(), &visits);
                let vanished = detect_vanished_if_readable(
                    store.ledger(),
                    &seen,
                    wall,
                    max_visit_id,
                    read.sequence,
                    false,
                    true,
                );
                queue_vanished(
                    store,
                    profile.browser,
                    &profile.directory,
                    &vanished,
                    self.pending_of(profile.browser, &profile.directory),
                    wall,
                    &mut items,
                )?;
                // 全件が消えて番号が無いときは、前回の番号を比べる土台として残す
                let ledger = store.ledger_mut();
                ledger.max_visit_id = max_visit_id.or(ledger.max_visit_id);
                ledger.visit_sequence = read.sequence.or(ledger.visit_sequence);
            }
            mark_queued(store.ledger_mut(), &fresh);
            sent.push((
                profile.browser,
                profile.directory.clone(),
                fresh.iter().map(|v| v.external_id.clone()).collect(),
            ));
            items.extend(fresh);
        }
        if !resting {
            self.queue_gone_profiles(&mut stores, &outcome.profiles, wall, &mut items)?;
            for (browser, current) in &outcome.names {
                self.queue_profiles(&mut stores, *browser, current, wall, &mut items)?;
            }
        }
        let version = self.version(&mut stores, &sent, wall, !items.is_empty())?;
        Ok(Plan {
            queued: items.len(),
            items: items.into(),
            stores: stores.into_values().collect(),
            unreadable,
            read_at: wall,
            version,
        })
    }

    /// 今回載せる版を決め、積む訪問の帳面に前に送った版として記録する（deep.md 第 6 回 Q11 / D15）。
    ///
    /// 版は読んだ時刻。ただし、送った版の最大値（[`SENT_VERSION`]。D16（仮））と、開いた帳面にある前に送った版の
    /// どれよりも前にしない。最大値は**積む前に**書く —— 積んだ後・帳面を書く前に落ちても、次の取得の版は
    /// 落ちる前に積んだ版より前にならない（大きすぎる版は失うものが無く、小さすぎる版は取り込み口で捨てられる）。
    fn version(
        &self,
        stores: &mut BTreeMap<PathBuf, LedgerStore>,
        sent: &[(Browser, String, Vec<String>)],
        wall: DateTime<Utc>,
        any: bool,
    ) -> anyhow::Result<DateTime<Utc>> {
        let floor = read_sent_version(&self.dir, &self.sent_version_unreadable)?;
        let previous = stores
            .values()
            .flat_map(|s| s.ledger().visits.values().filter_map(|v| v.sent_version));
        let version = next_version(wall, floor.into_iter().chain(previous));
        for (browser, directory, ids) in sent {
            mark_sent_version(
                self.ledger(stores, *browser, directory)?.ledger_mut(),
                ids,
                version,
            );
        }
        if any && floor.is_none_or(|f| f < version) {
            crate::fsutil::atomic_write(
                &self.dir.join(SENT_VERSION),
                &serde_json::to_vec(&SentVersion {
                    sent_version: version,
                })?,
            )
            .context("送った版の最大値を書けない")?;
        }
        Ok(version)
    }

    /// 帳面があるのに今回見つからず、ディレクトリそのものが無いと確かめられたものを消えたとする。
    fn queue_gone_profiles(
        &self,
        stores: &mut BTreeMap<PathBuf, LedgerStore>,
        found: &[ProfileRead],
        wall: DateTime<Utc>,
        items: &mut Vec<Visit>,
    ) -> anyhow::Result<()> {
        for browser in Browser::ALL {
            let Ok(entries) = std::fs::read_dir(self.dir.join(browser.name())) else {
                continue;
            };
            let mut gone: Vec<String> = entries
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter_map(|n| n.strip_suffix(".ledger").map(str::to_owned))
                .filter(|d| !d.ends_with(".broken"))
                .filter(|d| {
                    !found
                        .iter()
                        .any(|p| p.browser == browser && &p.directory == d)
                })
                .filter(|d| self.reader.profile_dir_absent(browser, d))
                .collect();
            gone.sort();
            for directory in gone {
                let store = self.ledger(stores, browser, &directory)?;
                let vanished =
                    detect_vanished_if_readable(store.ledger(), &[], wall, None, None, true, true);
                let pending = self.pending_of(browser, &directory);
                queue_vanished(store, browser, &directory, &vanished, pending, wall, items)?;
            }
        }
        Ok(())
    }

    /// 表示名の対応が初回か変わったときだけ `profiles` を積み、帳面に今回の対応を残す。
    fn queue_profiles(
        &self,
        stores: &mut BTreeMap<PathBuf, LedgerStore>,
        browser: Browser,
        current: &BTreeMap<String, Option<String>>,
        wall: DateTime<Utc>,
        items: &mut Vec<Visit>,
    ) -> anyhow::Result<()> {
        let mut previous = BTreeMap::new();
        for directory in current.keys() {
            let store = self.ledger(stores, browser, directory)?;
            previous.extend(store.ledger().profile_names.clone());
        }
        let Some(record) = locate::profiles_record_if_changed(browser, wall, current, &previous)?
        else {
            return Ok(());
        };
        items.push(record);
        for (directory, name) in current {
            self.ledger(stores, browser, directory)?
                .ledger_mut()
                .set_profile_name(directory, name.clone());
        }
        Ok(())
    }

    fn pending_of(&self, browser: Browser, directory: &str) -> Option<&BTreeSet<String>> {
        self.pending_vanished
            .get(&(browser.name().to_owned(), directory.to_owned()))
    }

    /// 帳面を開く。**1 回の取得で同じ帳面は 1 度だけ開く** —— 書くのは積み終えた後なので、
    /// 開き直すと前の変更を持たない版で上書きする。
    fn ledger<'s>(
        &self,
        stores: &'s mut BTreeMap<PathBuf, LedgerStore>,
        browser: Browser,
        directory: &str,
    ) -> anyhow::Result<&'s mut LedgerStore> {
        let path = self
            .dir
            .join(browser.name())
            .join(format!("{directory}.ledger"));
        if !stores.contains_key(&path) {
            let mut store = LedgerStore::open(path.clone())?;
            let profile = profile_key(browser, directory);
            // S-01 が入れなかった訪問は、送っていないのと同じ（止めた時間の中なら積まず、外なら新しい訪問として積み、
            // 履歴から消えていても「消えた」にしない）。除外した訪問は送る物でないので、そのまま
            store
                .ledger_mut()
                .visits
                .retain(|id, saved| saved.excluded || !self.not_stored.contains(&profile, id));
            if store.quarantined() {
                self.quarantined.set(self.quarantined.get() + 1);
            }
            stores.insert(path.clone(), store);
        }
        stores.get_mut(&path).context("開いた帳面が見つからない")
    }
}

/// 消えた訪問を `vanished` にして積む分へ足し、帳面から外す（保存は積み終えた後）。
/// 積んだ後・保存の前に落ちても、識別子が中身から決まるのでやり直しで畳まれる（D6）。
///
/// `pending` は未送信の「消えた」記録に既に載っている訪問（区切りの件数が違う版で積んだものを含む）。
/// 同じ訪問を 2 件目に積まないよう新しく積む分から除く。帳面からは今どおり外す（CH34 design D4）。
fn queue_vanished(
    store: &mut LedgerStore,
    browser: Browser,
    directory: &str,
    vanished: &[VanishedVisit],
    pending: Option<&BTreeSet<String>>,
    wall: DateTime<Utc>,
    items: &mut Vec<Visit>,
) -> anyhow::Result<()> {
    let fresh: Vec<VanishedVisit> = match pending {
        Some(p) => vanished
            .iter()
            .filter(|v| !p.contains(&v.external_id))
            .cloned()
            .collect(),
        None => vanished.to_vec(),
    };
    for chunk in vanished_chunks(&fresh) {
        items.push(Visit::vanished(browser, directory, wall, chunk)?);
    }
    apply_vanished(store.ledger_mut(), vanished);
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// 本物の読み手（置き場探し・写し・読み）を、一時の置き場に作った Chromium の履歴 DB で通す。
    struct Fixture {
        /// 試験の最後まで持つ。落ちても消える。
        _tmp: tempfile::TempDir,
        root: PathBuf,
    }

    impl Fixture {
        fn new(rows: &str) -> Self {
            let tmp = tempfile::Builder::new()
                .prefix("ashiato-collect-")
                .tempdir()
                .unwrap();
            let root = tmp.path().to_path_buf();
            let profile = root.join("local/Google/Chrome/User Data/Default");
            std::fs::create_dir_all(&profile).unwrap();
            std::fs::create_dir_all(root.join("roaming")).unwrap();
            let conn = rusqlite::Connection::open(profile.join("History")).unwrap();
            conn.execute_batch("CREATE TABLE urls(id INTEGER PRIMARY KEY, url TEXT, title TEXT); CREATE TABLE visits(id INTEGER PRIMARY KEY, url INTEGER, visit_time INTEGER, from_visit INTEGER, transition INTEGER); INSERT INTO urls VALUES(1,'https://example.test/','t');").unwrap();
            conn.execute_batch(rows).unwrap();
            Self { _tmp: tmp, root }
        }

        fn collector(&self) -> HistoryCollector {
            let reader = FsHistoryReader::new(self.root.join("local"), self.root.join("roaming"));
            HistoryCollector::new(
                Arc::new(reader),
                &self.state(),
                &self.state().join("exclusions.json"),
            )
        }

        fn state(&self) -> PathBuf {
            self.root.join("state")
        }
    }

    /// 取得契機から積み込みまで回し、結果と積んだ記録を返す。
    fn fetch(
        collector: &mut HistoryCollector,
        wall: DateTime<Utc>,
    ) -> (anyhow::Result<usize>, Vec<Visit>) {
        let mut queued = Vec::new();
        let started = std::time::Instant::now();
        let deadline = started + std::time::Duration::from_secs(30);
        loop {
            let mut queue = |v: &[Visit], _: DateTime<Utc>| {
                queued.extend_from_slice(v);
                Ok(())
            };
            if let Some(result) = collector.tick(wall, &mut queue) {
                return (result, queued);
            }
            let last_seen = format!("取得待ち・積み込み済み {} 件", queued.len());
            assert!(
                std::time::Instant::now() < deadline,
                "読みが終わらない: 待った時間 {:?}、最後に見た値 {last_seen}",
                started.elapsed()
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// 負の訪問時刻の行が 1 つあっても、そのプロファイルの取得は成功し、前回の成功が進む。
    /// 飛ばした行は件数だけログへ渡る（R59）。
    #[test]
    fn history_bad_row_does_not_fail_the_profile() {
        let fx = Fixture::new("INSERT INTO visits VALUES(1,1,13402627200000000,0,1),(2,1,-5,0,1);");
        let mut collector = fx.collector();
        let now = Utc::now();
        let (result, queued) = fetch(&mut collector, now);
        result.unwrap();
        assert_eq!(
            queued.iter().filter(|v| v.payload.kind == "visit").count(),
            1
        );
        assert_eq!(collector.schedule.last_success(), Some(now));
        assert!(fx
            .state()
            .join("browser-history/last_success.json")
            .is_file());
        assert_eq!(
            collector.take_log_counts(),
            vec![("history_rows_skipped", 1)]
        );
        assert!(
            collector.take_log_counts().is_empty(),
            "数えを 0 に戻さない"
        );
    }

    /// 写しは `state_dir/browser-history/tmp` の下に作られ、読み終えると残らない（design D2。R60）。
    #[test]
    fn history_copies_live_under_state_tmp_and_are_removed() {
        let fx = Fixture::new("INSERT INTO visits VALUES(1,1,13402627200000000,0,1);");
        let mut collector = fx.collector();
        let tmp = fx.state().join("browser-history/tmp");
        std::fs::create_dir_all(tmp.join("left-over")).unwrap();
        std::fs::write(tmp.join("left-over/History"), b"private").unwrap();
        collector.sweep_copies().unwrap();
        assert!(
            !tmp.join("left-over").exists(),
            "前のプロセスの写しが残った"
        );
        let (result, _) = fetch(&mut collector, Utc::now());
        result.unwrap();
        // 写しは tmp の下に作られた（ディレクトリができている）が、中身は残らない
        assert!(tmp.is_dir(), "写しを置き場の tmp の下に作っていない");
        assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0);
    }

    /// 除外の登録が読めないときは、空の登録で送らない —— 訪問を 1 件も積まず、取得は失敗（D11。R72）。
    #[test]
    fn history_exclusion_broken_registration_sends_nothing() {
        let fx = Fixture::new("INSERT INTO visits VALUES(1,1,13402627200000000,0,1);");
        std::fs::create_dir_all(fx.state()).unwrap();
        std::fs::write(
            fx.state().join("exclusions.json"),
            r#"[{"kind":"no-such-kind","value":"x"}]"#,
        )
        .unwrap();
        let mut collector = fx.collector();
        let (result, queued) = fetch(&mut collector, Utc::now());
        assert!(result.is_err(), "壊れた登録で取得を成功にした");
        assert!(queued.is_empty(), "壊れた登録で積んだ: {}", queued.len());
        assert_eq!(collector.schedule.last_success(), None);
    }

    /// 読めないプロファイルが 1 つでもあれば、取得は成功にならず前回の成功も進まない（design D3。R72）。
    #[test]
    fn history_unreadable_profile_does_not_advance_success() {
        let fx = Fixture::new("INSERT INTO visits VALUES(1,1,13402627200000000,0,1);");
        let other = fx.root.join("local/Google/Chrome/User Data/Profile 2");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("History"), b"not a sqlite file").unwrap();
        let mut collector = fx.collector();
        let (result, _) = fetch(&mut collector, Utc::now());
        assert!(result.is_err(), "読めないプロファイルがあるのに成功にした");
        assert_eq!(collector.schedule.last_success(), None);
        assert!(!fx
            .state()
            .join("browser-history/last_success.json")
            .exists());
    }

    /// 未送信へ積めなかった取得は、帳面も前回の成功も書かず、生存信号には「送る準備を終えられなかった」と渡す。
    /// 読めなかったプロファイルだけが理由の失敗は、送る準備の失敗にしない（deep.md 第 5 回 Q10）。
    #[test]
    fn history_not_queued_writes_no_ledger_and_is_reported() {
        let fx = Fixture::new("INSERT INTO visits VALUES(1,1,13402627200000000,0,1);");
        let mut collector = fx.collector();
        let started = std::time::Instant::now();
        let deadline = started + std::time::Duration::from_secs(30);
        let result = loop {
            let mut queue = |_: &[Visit], _: DateTime<Utc>| anyhow::bail!("置き場へ書けない");
            if let Some(r) = collector.tick(Utc::now(), &mut queue) {
                break r;
            }
            let last_seen = "取得待ち・積み込み失敗を観測";
            assert!(
                std::time::Instant::now() < deadline,
                "読みが終わらない: 待った時間 {:?}、最後に見た値 {last_seen}",
                started.elapsed()
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(result.is_err());
        assert!(
            !fx.state()
                .join("browser-history/chrome/Default.ledger")
                .exists(),
            "積めないのに帳面を書いた"
        );
        assert!(!fx
            .state()
            .join("browser-history/last_success.json")
            .exists());
        let report = collector.take_report().unwrap();
        assert!(!report.queued);
        assert!(report.profiles.iter().all(|p| p.readable));

        let other = fx.root.join("local/Google/Chrome/User Data/Profile 2");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("History"), b"not a sqlite file").unwrap();
        let (result, _) = fetch(&mut collector, Utc::now() + chrono::Duration::hours(2));
        assert!(result.is_err());
        assert!(
            collector.take_report().unwrap().queued,
            "読めないだけの取得を送る準備の失敗にした"
        );
        assert!(
            fx.state()
                .join("browser-history/chrome/Default.ledger")
                .is_file(),
            "読めたプロファイルの帳面を書いていない"
        );
    }

    fn reader(root: &Path) -> FsHistoryReader {
        FsHistoryReader::new(root.join("local"), root.join("roaming"))
    }

    fn temp_root() -> tempfile::TempDir {
        let tmp = tempfile::Builder::new()
            .prefix("ashiato-absent-")
            .tempdir()
            .unwrap();
        std::fs::create_dir_all(tmp.path().join("local")).unwrap();
        std::fs::create_dir_all(tmp.path().join("roaming")).unwrap();
        tmp
    }

    /// 送る準備が済んだのに「済まなかった」の印を消せないときは、件数だけログへ渡す（印が無いのは失敗にしない。R82）。
    #[test]
    fn history_not_queued_mark_remove_failure_is_counted() {
        let fx = Fixture::new("");
        let mut collector = fx.collector();
        collector.remember_queued(true);
        assert!(
            collector.take_log_counts().is_empty(),
            "印が無いのを失敗に数えた"
        );
        let mark = fx.state().join("browser-history").join(NOT_QUEUED_MARK);
        std::fs::create_dir_all(mark.join("busy")).unwrap();
        collector.remember_queued(true);
        assert_eq!(
            collector.take_log_counts(),
            vec![("history_not_queued_mark_remove_failed", 1)]
        );
        assert!(collector.last_fetch_queued());
    }

    /// Opera の主プロファイル（置き場の直下を `Default` と読む）は、置き場が在れば無くなっていない（R71）。
    #[test]
    fn history_vanished_opera_main_profile_is_its_place() {
        let tmp = temp_root();
        let root = tmp.path().to_path_buf();
        let r = reader(&root);
        let opera = Browser::Opera.base(&root.join("local"), &root.join("roaming"));
        std::fs::create_dir_all(&opera).unwrap();
        assert!(!r.profile_dir_absent(Browser::Opera, "Default"));
        std::fs::remove_dir_all(&opera).unwrap();
        assert!(r.profile_dir_absent(Browser::Opera, "Default"));
    }

    /// Firefox の ini に絶対パスで書かれたプロファイルは、そのパスで確かめる（R71）。
    #[test]
    fn history_vanished_firefox_absolute_profile_is_checked_at_its_path() {
        let tmp = temp_root();
        let root = tmp.path().to_path_buf();
        let r = reader(&root);
        let elsewhere = root.join("D/ffprof.work");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::create_dir_all(root.join("roaming/Mozilla/Firefox/Profiles")).unwrap();
        std::fs::write(
            root.join("roaming/Mozilla/Firefox/profiles.ini"),
            format!(
                "[Profile0]\nName=work\nIsRelative=0\nPath={}\n",
                elsewhere.display()
            ),
        )
        .unwrap();
        assert!(!r.profile_dir_absent(Browser::Firefox, "ffprof.work"));
        std::fs::remove_dir_all(&elsewhere).unwrap();
        assert!(r.profile_dir_absent(Browser::Firefox, "ffprof.work"));
    }

    /// 置き場ごと消えた（データも消すアンインストール）ら無くなった。探す先の根が無いときは、無いとは言えない（R71）。
    #[test]
    fn history_vanished_whole_place_removed_is_gone() {
        let tmp = temp_root();
        let root = tmp.path().to_path_buf();
        let r = reader(&root);
        let base = Browser::Chrome.base(&root.join("local"), &root.join("roaming"));
        std::fs::create_dir_all(base.join("Default")).unwrap();
        assert!(!r.profile_dir_absent(Browser::Chrome, "Default"));
        std::fs::remove_dir_all(&base).unwrap();
        assert!(r.profile_dir_absent(Browser::Chrome, "Default"));
        std::fs::remove_dir_all(root.join("local")).unwrap();
        assert!(
            !r.profile_dir_absent(Browser::Chrome, "Default"),
            "探す先の根が無いのに無くなったとした"
        );
    }

    /// 在るかどうか確かめられないときは「在る」と読む（R72）。
    /// 置き場がファイルだと、その下を確かめる問い合わせが「無い」でなく失敗を返す（Linux の ENOTDIR）。
    #[cfg(unix)]
    #[test]
    fn history_vanished_unknown_existence_is_present() {
        let tmp = temp_root();
        let root = tmp.path().to_path_buf();
        let r = reader(&root);
        let base = Browser::Chrome.base(&root.join("local"), &root.join("roaming"));
        std::fs::create_dir_all(base.parent().unwrap()).unwrap();
        std::fs::write(&base, b"").unwrap();
        assert!(!r.profile_dir_absent(Browser::Chrome, "Default"));
    }

    /// 壊れた帳面の退避は、件数だけログへ渡る（R63）。
    #[test]
    fn history_quarantined_ledger_is_counted() {
        let fx = Fixture::new("INSERT INTO visits VALUES(1,1,13402627200000000,0,1);");
        let ledger = fx.state().join("browser-history/chrome/Default.ledger");
        std::fs::create_dir_all(ledger.parent().unwrap()).unwrap();
        std::fs::write(&ledger, b"{broken").unwrap();
        let mut collector = fx.collector();
        let (result, _) = fetch(&mut collector, Utc::now());
        result.unwrap();
        assert!(collector
            .take_log_counts()
            .contains(&("history_ledger_quarantined", 1)));
    }

    // ---- CH34: 「消えた」記録の大きさと、版をまたぐやり直し（design D4） ----

    fn ch34_rows(n: i64) -> String {
        use std::fmt::Write as _;
        let mut rows = String::new();
        for i in 1..=n {
            let _ = write!(
                rows,
                "INSERT INTO visits VALUES({i},1,{},0,1);",
                13_402_627_200_000_000 + i
            );
        }
        rows
    }

    fn ch34_delete_all_visits(fx: &Fixture) {
        let history = fx
            .root
            .join("local/Google/Chrome/User Data/Default/History");
        rusqlite::Connection::open(history)
            .unwrap()
            .execute_batch("DELETE FROM visits;")
            .unwrap();
    }

    fn ch34_ledger(fx: &Fixture) -> PathBuf {
        fx.state().join("browser-history/chrome/Default.ledger")
    }

    fn ch34_vanished(queued: Vec<Visit>) -> Vec<Visit> {
        queued
            .into_iter()
            .filter(|v| v.payload.kind == "vanished")
            .collect()
    }

    fn ch34_zone() -> crate::config::Zone {
        crate::config::Zone {
            id: "Asia/Tokyo".into(),
            offset_min: 540,
        }
    }

    /// 要求にした記録 1 件の本文のバイト数（送る行の直列化。`Sender` が測るのと同じ）。
    fn ch34_body_bytes(v: &Visit) -> usize {
        let mut req = crate::contract::IngestRequest::of_visit(
            v,
            uuid::Uuid::new_v4(),
            "device",
            Utc::now(),
            &ch34_zone(),
        )
        .unwrap();
        req.client_version = Some("ashiato-collector-windows/0.0.0".into());
        serde_json::to_string(&req).unwrap().len()
    }

    /// 3000 件を取って送り、全部が消えた次の取得で積まれた「消えた」記録を返す。帳面は取得の前に控える。
    fn ch34_vanish_3000(fx: &Fixture, at: DateTime<Utc>) -> Vec<Visit> {
        let mut collector = fx.collector();
        fetch(&mut collector, at).0.unwrap();
        ch34_delete_all_visits(fx);
        std::fs::copy(ch34_ledger(fx), fx.state().join("before.ledger")).unwrap();
        let (result, queued) = fetch(&mut collector, at + chrono::Duration::hours(25));
        result.unwrap();
        ch34_vanished(queued)
    }

    fn ch34_ids(records: &[Visit]) -> Vec<String> {
        let mut ids: Vec<String> = records.iter().map(|v| v.external_id.clone()).collect();
        ids.sort();
        ids
    }

    fn ch34_visit_ids(records: &[Visit]) -> Vec<String> {
        let mut ids: Vec<String> = records
            .iter()
            .flat_map(|v| v.payload.vanished.iter().flatten())
            .map(|i| i.external_id.clone())
            .collect();
        ids.sort();
        ids
    }

    /// 取得の成功を書く前に止まった状態へ戻す（帳面は前のまま・前回の成功も無い）。
    fn ch34_rewind(fx: &Fixture) {
        std::fs::copy(fx.state().join("before.ledger"), ch34_ledger(fx)).unwrap();
        let _ = std::fs::remove_file(fx.state().join("browser-history/last_success.json"));
    }

    // Scenario: 3000 件の訪問が消えても、「消えた」記録はどれも 256 KiB 以下である
    #[test]
    fn ch34_vanished_3000_records_are_each_within_256_kib() {
        let fx = Fixture::new(&ch34_rows(3000));
        let records = ch34_vanish_3000(&fx, Utc::now());
        assert!(records.len() > 1, "1 件にまとめている: {}", records.len());
        for v in &records {
            let n = ch34_body_bytes(v);
            assert!(n <= 262_144, "{n} バイト");
        }
    }

    // Scenario: 3000 件の消えた訪問は、どれもちょうど 1 つの「消えた」記録に載る
    #[test]
    fn ch34_vanished_3000_visits_are_each_on_exactly_one_record() {
        let fx = Fixture::new(&ch34_rows(3000));
        let records = ch34_vanish_3000(&fx, Utc::now());
        let ids = ch34_visit_ids(&records);
        assert_eq!(ids.len(), 3000);
        let mut unique = ids.clone();
        unique.dedup();
        assert_eq!(unique, ids, "同じ訪問が 2 つの記録に載っている");
    }

    #[test]
    fn ch34_vanished_per_record_count_at_the_largest_size_fits() {
        let items: Vec<VanishedVisit> = (0..crate::history::fetch::VANISHED_PER_RECORD)
            .map(|i| VanishedVisit {
                external_id: format!("v1:visit:{i:064x}"),
                age_days: i64::MAX,
                foreign: true,
                table_recreated: true,
                profile_gone: true,
            })
            .collect();
        let dir = "p".repeat(255);
        let v = Visit::vanished(Browser::Chrome, &dir, Utc::now(), items).unwrap();
        let n = ch34_body_bytes(&v);
        // 件数が多すぎないこと（最大の大きさの行が 256 KiB 以下）
        assert!(n <= 262_144, "{n} バイト");
        // 件数が少なすぎないこと（最大の大きさの行が 256 KiB の半分以下なら、定数が小さすぎる。review/code.md R17）
        assert!(n > 262_144 / 2, "{n} バイトで余白が大きすぎる");
    }

    // Scenario: 同じ取得をやり直すと、同じ区切りの「消えた」記録になる
    #[test]
    fn ch34_vanished_retry_before_success_gives_the_same_ids() {
        let fx = Fixture::new(&ch34_rows(3000));
        let at = Utc::now();
        let first = ch34_vanish_3000(&fx, at);
        ch34_rewind(&fx);
        let mut again = fx.collector();
        let (result, queued) = fetch(&mut again, at + chrono::Duration::hours(27));
        result.unwrap();
        assert_eq!(ch34_ids(&ch34_vanished(queued)), ch34_ids(&first));
    }

    // Scenario: 同じ取得をやり直すと、同じ区切りの「消えた」記録になる
    #[test]
    fn ch34_vanished_retry_with_the_records_still_unsent_adds_none() {
        let fx = Fixture::new(&ch34_rows(3000));
        let first = ch34_vanish_3000(&fx, Utc::now());
        ch34_rewind(&fx);
        let unsent = ch34_requests(&first);
        let mut again = fx.collector();
        again.set_pending_vanished(pending_vanished_of(&unsent));
        let (result, queued) = fetch(&mut again, Utc::now() + chrono::Duration::hours(27));
        result.unwrap();
        assert!(ch34_vanished(queued).is_empty(), "未送信と同じ訪問を積んだ");
    }

    fn ch34_requests(records: &[Visit]) -> Vec<crate::contract::IngestRequest> {
        records
            .iter()
            .map(|v| {
                crate::contract::IngestRequest::of_visit(
                    v,
                    uuid::Uuid::new_v4(),
                    "device",
                    Utc::now(),
                    &ch34_zone(),
                )
                .unwrap()
            })
            .collect()
    }

    // Scenario: 区切りの件数が違う版で積んだ「消えた」記録があっても、同じ訪問を 2 件目に載せない
    #[test]
    fn ch34_vanished_visits_in_an_old_sized_unsent_record_are_not_queued_again() {
        let fx = Fixture::new(&ch34_rows(3000));
        let first = ch34_vanish_3000(&fx, Utc::now());
        let all = ch34_visit_ids(&first);
        // 前の版は 1000 件を 1 件にまとめた
        let old_items: Vec<VanishedVisit> = first
            .iter()
            .flat_map(|v| v.payload.vanished.clone().into_iter().flatten())
            .filter(|i| all[..1000].contains(&i.external_id))
            .collect();
        assert_eq!(old_items.len(), 1000);
        let old = Visit::vanished(Browser::Chrome, "Default", Utc::now(), old_items).unwrap();
        ch34_rewind(&fx);
        let mut again = fx.collector();
        again.set_pending_vanished(pending_vanished_of(&ch34_requests(&[old])));
        let (result, queued) = fetch(&mut again, Utc::now() + chrono::Duration::hours(27));
        result.unwrap();
        let rest = ch34_visit_ids(&ch34_vanished(queued));
        assert_eq!(rest, all[1000..].to_vec(), "未送信の記録の訪問が載った");
    }

    #[test]
    fn ch34_vanished_pending_takes_only_vanished_records_by_browser_and_profile() {
        let item = |id: &str| VanishedVisit {
            external_id: id.into(),
            age_days: 1,
            foreign: false,
            table_recreated: false,
            profile_gone: false,
        };
        let at = Utc::now();
        let mut reqs = ch34_requests(&[
            Visit::vanished(Browser::Chrome, "Default", at, vec![item("a"), item("b")]).unwrap(),
            Visit::vanished(Browser::Chrome, "Profile 1", at, vec![item("c")]).unwrap(),
            Visit::vanished(Browser::Firefox, "Default", at, vec![item("d")]).unwrap(),
            Visit::excluded(Browser::Chrome, "Default", at, &["e".to_string()]).unwrap(),
        ]);
        let mut other = reqs[0].clone();
        other.logical_source = "c02-window".into();
        reqs.push(other);
        let pending = pending_vanished_of(&reqs);
        let key = |b: &str, d: &str| (b.to_owned(), d.to_owned());
        assert_eq!(pending.len(), 3);
        assert_eq!(
            pending[&key("chrome", "Default")],
            ["a", "b"].map(String::from).into_iter().collect()
        );
        assert!(pending[&key("chrome", "Profile 1")].contains("c"));
        assert!(pending[&key("firefox", "Default")].contains("d"));
    }
}
