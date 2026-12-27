//! restic の起動と、機械で扱える結果だけの読み取り。

use chrono::{DateTime, Local, Utc};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::{error::Error, fmt};

use anyhow::{Context, Result};
use serde::Deserialize;

use super::key::OffsiteKey;
use crate::service::StopSignal;

/// 止まらない停止の知らせ（試験の restic・送り手が、ほかの試験の停止の旗に引きずられないように使う）。
#[cfg(test)]
pub(crate) static NEVER_STOPS: StopSignal = StopSignal::new();

const READ_DATA_SUBSET_DENOMINATOR: u32 = 12;

/// 保管庫を読むだけ・小さく書くだけの restic（`unlock`・`snapshots`・`cat config`・`stats`・`init`・`forget`）の
/// 時間の上限。どれも送る量に依らず数秒〜数分で終わる。越えたら打ち切って失敗として記録し、1 時間後の試し直しに
/// 乗せる（止まった restic がロックを持ったまま送りの仕事を止め続けない。review R108）。
const QUICK_LIMIT: std::time::Duration = std::time::Duration::from_secs(30 * 60);
/// 量に比例する restic（`backup`・`check --read-data-subset`・`prune`）の時間の上限。区切りは 2 GiB で、
/// 昼の上限（既定 1024 KiB/s）でも 1 時間ほど、全体のスナップショットは組を読み直すだけ。1 日で終わらない回は
/// 止まったとみなす（次の日の回と重ねない）。
pub(super) const LONG_LIMIT: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);

/// 操作の時間の上限（試験の組み立てでは差し込みで短くできる）。
fn limit_for(base: std::time::Duration) -> std::time::Duration {
    #[cfg(test)]
    if let Some(limit) = test_hooks::limit() {
        return limit;
    }
    base
}

/// 量に比例する操作か（`LONG_LIMIT`）。
fn long_operation(operation: &str) -> bool {
    matches!(operation, "backup" | "check" | "prune")
}

/// 終わらなかった restic（起こせない・時間の上限で打ち切った）の失敗の種類。打ち切った `check`・`prune` は、
/// その操作の失敗（`verify_failed`・`prune_failed`）として記録する（送りの失敗と読ませない。review R117）。
fn unfinished_failure(kind: std::io::ErrorKind, failure: ResticFailure) -> ResticFailure {
    match (kind, failure) {
        (std::io::ErrorKind::NotFound, _) => ResticFailure::Unreachable,
        (
            std::io::ErrorKind::TimedOut,
            ResticFailure::VerifyFailed | ResticFailure::PruneFailed,
        ) => failure,
        _ => ResticFailure::SendFailed,
    }
}

#[cfg(test)]
pub(crate) mod test_hooks {
    //! 試験の差し込み（試験の組み立てだけ）。試験の thread ごとなので並走しても混ざらない。
    use std::cell::Cell;
    thread_local! {
        static LIMIT: Cell<Option<std::time::Duration>> = const { Cell::new(None) };
    }
    /// restic の時間の上限を、この thread の間だけ `value` にする（使う試験は unix だけ）。
    #[cfg_attr(not(unix), allow(dead_code))]
    pub fn set_limit(value: Option<std::time::Duration>) {
        LIMIT.set(value);
    }
    pub fn limit() -> Option<std::time::Duration> {
        LIMIT.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResticFailure {
    Unreachable,
    AuthFailed,
    RepoMismatch,
    NoSpace,
    RepoMissing,
    SourceUnreadable,
    SendFailed,
    PruneFailed,
    VerifyFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResticError(pub ResticFailure);

impl fmt::Display for ResticError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "restic operation failed: {:?}", self.0)
    }
}

impl Error for ResticError {}

impl ResticFailure {
    pub const fn from_exit_code(code: i32) -> Self {
        match code {
            3 => Self::SourceUnreadable,
            10 => Self::RepoMissing,
            _ => Self::SendFailed,
        }
    }

    fn from_stderr(code: i32, stderr: &[u8]) -> Self {
        // stdout is JSON progress data.  It is not an error channel: byte counts,
        // snapshot ids and file names may contain strings such as "401".
        let text = String::from_utf8_lossy(stderr).to_ascii_lowercase();
        if text.contains("wrong password")
            || text.contains("wrong key")
            || text.contains("repository id")
        {
            Self::RepoMismatch
        } else if text.contains("401 unauthorized")
            || text.contains("unauthorized")
            || text.contains("authentication")
        {
            Self::AuthFailed
        } else if text.contains("507")
            || text.contains("no space")
            || text.contains("not enough space")
            || text.contains("quota")
        {
            Self::NoSpace
        } else if text.contains("connection")
            || text.contains("connect")
            || text.contains("network")
        {
            Self::Unreachable
        } else {
            Self::from_exit_code(code)
        }
    }
}

/// restic の `--files-from-raw` に渡す、場所を NUL 区切りで書いた一覧。落ちても消える。
struct PathListFile(PathBuf);

impl PathListFile {
    fn create(dir: &Path, sources: &[PathBuf]) -> std::io::Result<Self> {
        use std::io::Write as _;
        std::fs::create_dir_all(dir)?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = dir.join(format!("files-from-{}-{nanos}.txt", std::process::id()));
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        // 媒体の絶対の場所を並べた一覧なので、ほかの利用者に読ませない（review R100）
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options.open(&path)?;
        let list = Self(path);
        let mut text = Vec::new();
        for source in sources {
            text.extend_from_slice(source.as_os_str().as_encoded_bytes());
            text.push(0);
        }
        file.write_all(&text)?;
        Ok(list)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for PathListFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// restic を起こし、終わるか、停止の知らせ `stop` が来るか、時間の上限 `limit` を越えるまで待つ。知らせが来たら
/// 子を打ち切って `Interrupted` を返す（サービスの停止の後に、親を失った restic が送り続けない。review R80）。
/// 上限を越えたら子を打ち切って `TimedOut` を返す（止まった restic を待ち続けない。review R108）。
/// 知らせは呼び手から受け取り、プロセス全体の旗を直に読まない（同じ試験の binary で別の試験が立てた旗で
/// 打ち切られない。review R100）。
/// `input` は子の標準入力へ書いて閉じる（無ければ空）。
pub(super) fn output_until(
    command: &mut crate::spawn::ChildCommand,
    input: Option<&[u8]>,
    stopped: impl Fn() -> bool,
    limit: std::time::Duration,
) -> std::io::Result<std::process::Output> {
    let started = std::time::Instant::now();
    use std::io::Read as _;
    command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn()?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        use std::io::Write as _;
        // 先に終わった子には書けない。終わり方は下の待ちが見る
        let _ = stdin.write_all(input);
    }
    let read_all = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let stdout = read_all(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    );
    let stderr = read_all(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    );
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if stopped() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "サーバが止まるので restic を打ち切った",
            ));
        }
        if started.elapsed() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            tracing::warn!(
                kind = "offsite",
                reason = "restic_timeout",
                "restic が時間の上限を越えたので打ち切った"
            );
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "restic が時間の上限を越えた",
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    Ok(std::process::Output {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// 送ったときの場所を、写しの中の場所の書き方にする（`C:\a\b` は `/C/a/b`）。
fn inside_snapshot(folder: &str) -> String {
    let plain = folder.strip_prefix(r"\\?\").unwrap_or(folder);
    match plain.split_once(':') {
        Some((drive, rest)) if drive.len() == 1 => {
            format!("/{drive}{}", rest.replace('\\', "/"))
        }
        _ => plain.to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResticJson {
    pub message_type: Option<String>,
    pub id: Option<String>,
    pub snapshots: Option<u64>,
    pub tags: Option<Vec<String>>,
    pub time: Option<DateTime<Utc>>,
    /// 送ったときの場所。
    pub paths: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct ResticLine {
    message_type: Option<String>,
    id: Option<String>,
    snapshots: Option<u64>,
    tags: Option<Vec<String>>,
    time: Option<DateTime<Utc>>,
    paths: Option<Vec<String>>,
}

#[derive(Clone)]
pub struct Restic {
    executable: PathBuf,
    repository: String,
    cache_dir: PathBuf,
    rest_password: String,
    key: OffsiteKey,
    stop: &'static StopSignal,
    /// 本人が取りやめたら立つ旗（戻せるかの試しだけが持つ）。
    cancel: Option<Arc<AtomicBool>>,
    /// 保管庫に錠も書かない（戻せるかの試しだけ）。
    read_only: bool,
}

impl fmt::Debug for Restic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Restic")
            .field("executable", &self.executable)
            .field("repository", &self.repository)
            .field("cache_dir", &self.cache_dir)
            .finish_non_exhaustive()
    }
}

impl Restic {
    /// restic の秘密を環境へだけ渡す実行器を作る。`stop` が立ったら走っている restic を打ち切る。
    pub fn new(
        executable: &Path,
        repository: &str,
        cache_dir: PathBuf,
        rest_password: &str,
        key: &OffsiteKey,
        stop: &'static StopSignal,
    ) -> Self {
        Self {
            executable: executable.to_path_buf(),
            repository: repository.to_owned(),
            cache_dir,
            rest_password: rest_password.to_owned(),
            key: key.clone(),
            stop,
            cancel: None,
            read_only: false,
        }
    }

    /// 保管庫に何も書かず（どの呼び出しも `--no-lock`）、`cancel` が立っても打ち切る実行器にする。
    pub(super) fn read_only(self, cancel: Arc<AtomicBool>) -> Self {
        Self {
            cancel: Some(cancel),
            read_only: true,
            ..self
        }
    }

    fn stopped(&self) -> bool {
        self.stop.is_requested()
            || self
                .cancel
                .as_ref()
                .is_some_and(|cancel| cancel.load(Ordering::SeqCst))
    }

    fn wait(
        &self,
        command: &mut crate::spawn::ChildCommand,
        limit: std::time::Duration,
    ) -> std::io::Result<std::process::Output> {
        output_until(command, None, || self.stopped(), limit_for(limit))
    }

    /// 写しを取り出したときの大きさ（戻せるかの試しが、空きと比べる）。
    pub(super) fn restore_size(&self, snapshot: &str) -> Result<u64> {
        let mut command = self.command()?;
        command.args(["stats", "--mode", "restore-size", snapshot]);
        let output = self.finished(&mut command, QUICK_LIMIT, || false)?;
        serde_json::from_slice::<serde_json::Value>(&output.stdout)
            .ok()
            .and_then(|value| value.get("total_size")?.as_u64())
            .ok_or_else(|| anyhow::Error::new(ResticError(ResticFailure::VerifyFailed)))
    }

    /// 写しの中の `folder`（送ったときの場所）の中身だけを `target` へ取り出し、書いた中身を保管庫と照らす。
    pub(super) fn restore(
        &self,
        snapshot: &str,
        folder: &str,
        target: &Path,
        give_up: impl Fn() -> bool,
    ) -> Result<()> {
        let mut command = self.command()?;
        command
            .arg("restore")
            .arg(format!("{snapshot}:{}", inside_snapshot(folder)))
            .args(["--verify", "--quiet"])
            .arg("--target")
            .arg(target);
        self.finished(&mut command, LONG_LIMIT, give_up).map(|_| ())
    }

    /// 終わるまで待ち、失敗は種類だけにして返す（誤りの本文は出さない）。
    fn finished(
        &self,
        command: &mut crate::spawn::ChildCommand,
        limit: std::time::Duration,
        give_up: impl Fn() -> bool,
    ) -> Result<std::process::Output> {
        let output = output_until(
            command,
            None,
            || self.stopped() || give_up(),
            limit_for(limit),
        )
        .map_err(|error| {
            anyhow::Error::new(ResticError(match error.kind() {
                std::io::ErrorKind::TimedOut => ResticFailure::Unreachable,
                _ => ResticFailure::SendFailed,
            }))
        })?;
        if !output.status.success() {
            return Err(anyhow::Error::new(ResticError(ResticFailure::from_stderr(
                output.status.code().unwrap_or(1),
                &output.stderr,
            ))));
        }
        Ok(output)
    }

    /// 残ったロックを、ほかの restic 操作より先に外す。
    pub fn unlock(&self) -> Result<Vec<ResticJson>> {
        self.run(["unlock"], ResticFailure::SendFailed)
    }

    /// 保管庫の古いスナップショットを整理する。
    pub fn prune(&self) -> Result<Vec<ResticJson>> {
        self.run(["prune", "--max-unused", "0"], ResticFailure::PruneFailed)
    }

    pub fn check_read_data_subset(&self, subset: u32) -> Result<Vec<ResticJson>> {
        let argument = format!("{subset}/{READ_DATA_SUBSET_DENOMINATOR}");
        self.run_with_paths(
            ["check", "--read-data-subset"],
            [argument.as_str()],
            ResticFailure::VerifyFailed,
        )
    }

    /// 初回の送りで保管庫を作る。
    pub fn init(&self) -> Result<Vec<ResticJson>> {
        self.run(["init"], ResticFailure::SendFailed)
    }

    /// 保管庫の現在のスナップショットを読む。
    pub fn snapshots(&self) -> Result<Vec<ResticJson>> {
        self.run(["snapshots"], ResticFailure::SendFailed)
    }

    /// 保管庫の実データ量を、決まった欄だけ読む。
    pub fn stats_bytes(&self) -> Result<u64> {
        let mut command = self.command()?;
        command.args(["stats", "--mode", "raw-data"]);
        let output = self
            .wait(&mut command, QUICK_LIMIT)
            .map_err(|_| anyhow::Error::new(ResticError(ResticFailure::SendFailed)))?;
        if !output.status.success() {
            return Err(anyhow::Error::new(ResticError(ResticFailure::from_stderr(
                output.status.code().unwrap_or(1),
                &output.stderr,
            ))));
        }
        let value: serde_json::Value = serde_json::from_slice(&output.stdout)
            .map_err(|_| anyhow::Error::new(ResticError(ResticFailure::SendFailed)))?;
        Ok(value
            .get("total_size")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0))
    }

    /// 保管庫の控えに保存する restic repository id を読む。
    pub fn repository_id(&self) -> Result<String> {
        let mut command = self.command()?;
        command.args(["cat", "config"]);
        let output = self
            .wait(&mut command, QUICK_LIMIT)
            .map_err(|_| anyhow::Error::new(ResticError(ResticFailure::SendFailed)))?;
        if !output.status.success() {
            return Err(anyhow::Error::new(ResticError(ResticFailure::from_stderr(
                output.status.code().unwrap_or(1),
                &output.stderr,
            ))));
        }
        serde_json::from_slice::<serde_json::Value>(&output.stdout)
            .ok()
            .and_then(|value| {
                value
                    .get("id")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            })
            .ok_or_else(|| anyhow::anyhow!("restic の保管庫 id が読めない"))
    }

    /// 指定した写しを保管庫へ送る。
    pub fn backup(&self, source: &Path) -> Result<Vec<ResticJson>> {
        self.unlock()?;
        self.run_with_paths(
            ["backup", "--host", "ashiato"],
            [source.as_os_str()],
            ResticFailure::SendFailed,
        )
    }

    /// 区切りまたは全体を、組の時刻・印・昼の上限つきで送る。
    pub fn backup_with_options(
        &self,
        source: &Path,
        tags: &[String],
        at: DateTime<Utc>,
        limit_upload_kib: Option<u64>,
    ) -> Result<Vec<ResticJson>> {
        self.backup_paths_with_options(&[source.to_path_buf()], tags, at, limit_upload_kib)
    }

    /// 複数のファイル（またはフォルダ）を名指しして 1 つの写しにする。組の置き場から直に送る区切りに使う（D26）。
    pub fn backup_paths_with_options(
        &self,
        sources: &[PathBuf],
        tags: &[String],
        at: DateTime<Utc>,
        limit_upload_kib: Option<u64>,
    ) -> Result<Vec<ResticJson>> {
        self.unlock()?;
        // `-r`・`--cache-dir`・`--json` は command() が付ける（重ねて付けない。review R85）
        let mut command = self.command()?;
        command
            .arg("backup")
            .arg("--host")
            .arg("ashiato")
            .arg("--time")
            // restic 0.18 accepts `YYYY-MM-DD HH:MM:SS`, not RFC3339.  It
            // interprets that text in the local timezone, so first express
            // the UTC instant in that timezone (R21/R51).
            .arg(
                at.with_timezone(&Local)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string(),
            );
        for tag in tags {
            command.arg("--tag").arg(tag);
        }
        if let Some(limit) = limit_upload_kib {
            command.arg("--limit-upload").arg(limit.to_string());
        }
        // 場所は引数に並べず一覧のファイルで渡す。件数が多い区切りでも
        // Windows の引数の上限（32,767 字）を越えない（review F1）。
        let list = PathListFile::create(&self.cache_dir, sources)
            .map_err(|_| anyhow::Error::new(ResticError(ResticFailure::SendFailed)))?;
        command
            .arg("--files-from-raw")
            .arg(list.path())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let output = self
            .wait(&mut command, LONG_LIMIT)
            .map_err(|_| anyhow::Error::new(ResticError(ResticFailure::SendFailed)))?;
        drop(list);
        self.finish_output(output, ResticFailure::SendFailed)
    }

    /// restic の JSON の決まった欄だけを返す。
    pub fn run<const N: usize>(
        &self,
        operation: [&str; N],
        failure: ResticFailure,
    ) -> Result<Vec<ResticJson>> {
        self.run_with_paths(operation, std::iter::empty::<&OsStr>(), failure)
    }

    fn run_with_paths<const N: usize, I, S>(
        &self,
        operation: [&str; N],
        paths: I,
        failure: ResticFailure,
    ) -> Result<Vec<ResticJson>>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut command = self.command()?;
        command
            .args(operation)
            .args(paths)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let limit = if operation.first().is_some_and(|op| long_operation(op)) {
            LONG_LIMIT
        } else {
            QUICK_LIMIT
        };
        let output = self.wait(&mut command, limit).map_err(|error| {
            anyhow::Error::new(ResticError(unfinished_failure(error.kind(), failure)))
                .context("restic を起こせない・時間の上限で打ち切った")
        })?;
        if !output.status.success() {
            let code = output.status.code().unwrap_or(1);
            let classified = ResticFailure::from_stderr(code, &output.stderr);
            let mapped = match failure {
                ResticFailure::PruneFailed if code != 10 => ResticFailure::PruneFailed,
                // A damaged pack is a verification failure.  Keep transport and
                // authentication errors useful to the operator.
                ResticFailure::VerifyFailed
                    if !matches!(
                        classified,
                        ResticFailure::Unreachable
                            | ResticFailure::AuthFailed
                            | ResticFailure::SourceUnreadable
                    ) =>
                {
                    ResticFailure::VerifyFailed
                }
                _ => classified,
            };
            return Err(anyhow::Error::new(ResticError(mapped)));
        }
        let json = output.stdout.trim_ascii_start();
        if json.iter().all(u8::is_ascii_whitespace) {
            return Ok(Vec::new());
        }
        let lines = if operation.first() == Some(&"snapshots") || json[0] == b'[' {
            let parsed: Vec<ResticLine> =
                serde_json::from_slice(json).context("restic の snapshots の JSON が読めない")?;
            parsed
        } else if operation.first() == Some(&"prune") {
            Vec::new()
        } else {
            json.split(|byte| *byte == b'\n')
                .filter(|line| !line.is_empty())
                .map(serde_json::from_slice::<ResticLine>)
                .collect::<std::result::Result<Vec<_>, _>>()
                .context("restic の JSON が読めない")?
        };
        let lines = lines
            .into_iter()
            .map(|parsed| ResticJson {
                message_type: parsed.message_type,
                id: parsed.id,
                snapshots: parsed.snapshots,
                tags: parsed.tags,
                paths: parsed.paths,
                time: parsed.time,
            })
            .collect();
        Ok(lines)
    }

    pub fn forget_ids(&self, ids: &[String]) -> Result<Vec<ResticJson>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        self.run_with_paths(
            ["forget"],
            ids.iter().map(String::as_str),
            ResticFailure::PruneFailed,
        )
    }

    fn command(&self) -> Result<crate::spawn::ChildCommand> {
        // restic resolves host names itself. Check again immediately before
        // every invocation (code.md R43), and hand restic the address that was
        // checked, so a DNS answer that changes after the check is never used
        // (review R111).
        let repository = super::target::pin_private(&self.repository)?;
        let mut command =
            crate::spawn::command(crate::spawn::Executable::Restic, &self.executable)?;
        command
            .arg("-r")
            .arg(&repository)
            .arg("--cache-dir")
            .arg(&self.cache_dir)
            .arg("--json")
            .env("RESTIC_PASSWORD", self.key.as_str())
            .env("RESTIC_REST_USERNAME", "ashiato")
            .env("RESTIC_REST_PASSWORD", &self.rest_password);
        if self.read_only {
            command.arg("--no-lock");
        }
        // A proxy can route an otherwise private repository outside the
        // permitted network.  restic inherits its environment by default.
        for name in [
            "HTTP_PROXY",
            "HTTPS_PROXY",
            "ALL_PROXY",
            "http_proxy",
            "https_proxy",
            "all_proxy",
        ] {
            command.env_remove(name);
        }
        Ok(command)
    }

    fn finish_output(
        &self,
        output: std::process::Output,
        failure: ResticFailure,
    ) -> Result<Vec<ResticJson>> {
        if !output.status.success() {
            return Err(anyhow::Error::new(ResticError(ResticFailure::from_stderr(
                output.status.code().unwrap_or(1),
                &output.stderr,
            ))));
        }
        parse_json_lines(&output.stdout, failure)
    }
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    // 件数が多い区切りでも、場所は一覧のファイルに NUL 区切りで入り、使い終えたら消える
    #[test]
    #[allow(clippy::unwrap_used)]
    fn st31_restic_path_list_holds_every_source_and_is_removed() {
        let root = tempfile::tempdir().unwrap();
        let sources = (0..5000)
            .map(|index| {
                root.path()
                    .join(format!("media/{index:05}-{}.jpg", "x".repeat(40)))
            })
            .collect::<Vec<_>>();
        let list = PathListFile::create(&root.path().join("cache"), &sources).unwrap();
        let path = list.path().to_path_buf();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.ends_with('\0'));
        let entries = text
            .strip_suffix('\0')
            .unwrap()
            .split('\0')
            .collect::<Vec<_>>();
        assert_eq!(entries.len(), sources.len());
        assert!(entries
            .iter()
            .zip(&sources)
            .all(|(entry, source)| Path::new(entry) == source));
        drop(list);
        assert!(!path.exists());
    }

    #[test]
    fn st31_restic_retention_constants_are_fixed() {
        assert_eq!(
            ResticFailure::from_exit_code(3),
            ResticFailure::SourceUnreadable
        );
        assert_eq!(READ_DATA_SUBSET_DENOMINATOR, 12);
    }

    #[test]
    fn st31_restic_time_is_local_wall_clock() {
        let instant = Utc.with_ymd_and_hms(2026, 12, 5, 23, 30, 0).unwrap();
        assert_eq!(
            instant
                .with_timezone(&Local)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string(),
            Local
                .from_utc_datetime(&instant.naive_utc())
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        );
    }

    // サーバの停止の知らせで restic の子を打ち切る（review R80）
    #[cfg(unix)]
    #[test]
    #[allow(clippy::unwrap_used)]
    fn st31_restic_child_is_killed_when_the_server_stops() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let root = tempfile::tempdir().unwrap();
        let wrapper = root.path().join("restic-sleeps");
        std::fs::write(&wrapper, "#!/bin/sh\nexec sleep 30\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let mut command =
            crate::spawn::command(crate::spawn::Executable::Restic, &wrapper).unwrap();
        let polls = AtomicUsize::new(0);
        let started = std::time::Instant::now();
        let error = super::output_until(
            &mut command,
            None,
            || polls.fetch_add(1, Ordering::SeqCst) >= 2,
            LONG_LIMIT,
        )
        .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::Interrupted);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "子が止まるまで待った"
        );
        // 止まらない間は終わるまで待ち、出力を返す
        let echo = root.path().join("restic-echo");
        std::fs::write(&echo, "#!/bin/sh\necho out; echo err >&2\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&echo, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let mut command = crate::spawn::command(crate::spawn::Executable::Restic, &echo).unwrap();
        let output = super::output_until(&mut command, None, || false, LONG_LIMIT).unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"out\n");
        assert_eq!(output.stderr, b"err\n");
    }

    // 返事をしない restic は時間の上限で打ち切る（ロックを持ったまま送りの仕事を止め続けない。review R108）
    #[cfg(unix)]
    #[test]
    #[allow(clippy::unwrap_used)]
    fn st31_restic_child_is_killed_when_it_exceeds_the_time_limit() {
        let root = tempfile::tempdir().unwrap();
        let wrapper = root.path().join("restic-hangs");
        std::fs::write(&wrapper, "#!/bin/sh\nexec sleep 30\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let mut command =
            crate::spawn::command(crate::spawn::Executable::Restic, &wrapper).unwrap();
        let started = std::time::Instant::now();
        let error = super::output_until(
            &mut command,
            None,
            || false,
            std::time::Duration::from_millis(300),
        )
        .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "上限を越えても待ち続けた"
        );
        // 量に比例する操作だけが長い上限を持つ
        assert!(long_operation("backup") && long_operation("check") && long_operation("prune"));
        assert!(!long_operation("forget") && !long_operation("snapshots"));
        assert!(QUICK_LIMIT < LONG_LIMIT);
    }

    // 時間の上限で打ち切った `check`・`prune` は、その操作の失敗として記録する（review R117）
    #[test]
    fn a_sent_folder_is_named_the_way_the_snapshot_names_it() {
        for (sent, inside) in [
            (
                r"C:\ProgramData\ashiato\backups",
                "/C/ProgramData/ashiato/backups",
            ),
            (r"\\?\E:\sets\a b", "/E/sets/a b"),
            ("/srv/state/set", "/srv/state/set"),
        ] {
            assert_eq!(inside_snapshot(sent), inside);
        }
    }

    #[test]
    fn st31_restic_timed_out_check_and_prune_keep_their_failure_kind() {
        use std::io::ErrorKind;
        assert_eq!(
            unfinished_failure(ErrorKind::TimedOut, ResticFailure::VerifyFailed),
            ResticFailure::VerifyFailed
        );
        assert_eq!(
            unfinished_failure(ErrorKind::TimedOut, ResticFailure::PruneFailed),
            ResticFailure::PruneFailed
        );
        assert_eq!(
            unfinished_failure(ErrorKind::TimedOut, ResticFailure::SendFailed),
            ResticFailure::SendFailed
        );
        assert_eq!(
            unfinished_failure(ErrorKind::NotFound, ResticFailure::VerifyFailed),
            ResticFailure::Unreachable
        );
        assert_eq!(
            unfinished_failure(ErrorKind::PermissionDenied, ResticFailure::VerifyFailed),
            ResticFailure::SendFailed
        );
    }
}

fn parse_json_lines(output: &[u8], _failure: ResticFailure) -> Result<Vec<ResticJson>> {
    output
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(serde_json::from_slice::<ResticLine>)
        .collect::<std::result::Result<Vec<_>, _>>()
        .context("restic の JSON が読めない")
        .map(|lines| {
            lines
                .into_iter()
                .map(|parsed| ResticJson {
                    message_type: parsed.message_type,
                    id: parsed.id,
                    snapshots: parsed.snapshots,
                    tags: parsed.tags,
                    paths: parsed.paths,
                    time: parsed.time,
                })
                .collect()
        })
}
