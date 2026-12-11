//! restic の起動と、機械で扱える結果だけの読み取り。

use chrono::{DateTime, Utc};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::{error::Error, fmt};

use anyhow::{Context, Result};
use serde::Deserialize;

use super::key::OffsiteKey;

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

    fn from_output(code: i32, output: &[u8]) -> Self {
        let text = String::from_utf8_lossy(output).to_ascii_lowercase();
        if text.contains("401") || text.contains("unauthorized") || text.contains("authentication")
        {
            Self::AuthFailed
        } else if text.contains("507") || text.contains("no space") || text.contains("quota") {
            Self::NoSpace
        } else if text.contains("connection")
            || text.contains("connect")
            || text.contains("network")
        {
            Self::Unreachable
        } else if text.contains("wrong password")
            || text.contains("wrong key")
            || text.contains("repository id")
        {
            Self::RepoMismatch
        } else {
            Self::from_exit_code(code)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResticJson {
    pub message_type: Option<String>,
    pub id: Option<String>,
    pub snapshots: Option<u64>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct ResticLine {
    message_type: Option<String>,
    id: Option<String>,
    snapshots: Option<u64>,
    tags: Option<Vec<String>>,
}

#[derive(Clone)]
pub struct Restic {
    executable: PathBuf,
    repository: String,
    cache_dir: PathBuf,
    rest_password: String,
    key: OffsiteKey,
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
    /// restic の秘密を環境へだけ渡す実行器を作る。
    pub fn new(
        executable: &Path,
        repository: &str,
        cache_dir: PathBuf,
        rest_password: &str,
        key: &OffsiteKey,
    ) -> Self {
        Self {
            executable: executable.to_path_buf(),
            repository: repository.to_owned(),
            cache_dir,
            rest_password: rest_password.to_owned(),
            key: key.clone(),
        }
    }

    /// 残ったロックを、ほかの restic 操作より先に外す。
    pub fn unlock(&self) -> Result<Vec<ResticJson>> {
        self.run(["unlock"], ResticFailure::SendFailed)
    }

    /// 保管庫の古いスナップショットを整理する。
    pub fn prune(&self) -> Result<Vec<ResticJson>> {
        self.run(["prune"], ResticFailure::PruneFailed)
    }

    /// 初回の送りで保管庫を作る。
    pub fn init(&self) -> Result<Vec<ResticJson>> {
        self.run(["init"], ResticFailure::SendFailed)
    }

    /// 保管庫の現在のスナップショットを読む。
    pub fn snapshots(&self) -> Result<Vec<ResticJson>> {
        self.run(["snapshots"], ResticFailure::SendFailed)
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
        self.unlock()?;
        let mut command =
            crate::spawn::command(crate::spawn::Executable::Restic, &self.executable)?;
        command
            .arg("-r")
            .arg(&self.repository)
            .arg("--cache-dir")
            .arg(&self.cache_dir)
            .arg("--json")
            .arg("backup")
            .arg("--host")
            .arg("ashiato")
            .arg("--time")
            .arg(at.to_rfc3339());
        for tag in tags {
            command.arg("--tag").arg(tag);
        }
        if let Some(limit) = limit_upload_kib {
            command.arg("--limit-upload").arg(limit.to_string());
        }
        command
            .arg(source)
            .env("RESTIC_PASSWORD", self.key.as_str())
            .env("RESTIC_REST_USERNAME", "ashiato")
            .env("RESTIC_REST_PASSWORD", &self.rest_password)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let output = command
            .output()
            .map_err(|_| anyhow::Error::new(ResticError(ResticFailure::SendFailed)))?;
        if !output.status.success() {
            return Err(anyhow::Error::new(ResticError(
                ResticFailure::from_exit_code(output.status.code().unwrap_or(1)),
            )));
        }
        Ok(output
            .stdout
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .filter_map(|line| serde_json::from_slice::<ResticLine>(line).ok())
            .map(|parsed| ResticJson {
                message_type: parsed.message_type,
                id: parsed.id,
                snapshots: parsed.snapshots,
                tags: parsed.tags,
            })
            .collect())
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
        let mut command =
            crate::spawn::command(crate::spawn::Executable::Restic, &self.executable)?;
        command
            .arg("-r")
            .arg(&self.repository)
            .arg("--cache-dir")
            .arg(&self.cache_dir)
            .arg("--json")
            .args(operation)
            .args(paths)
            .env("RESTIC_PASSWORD", self.key.as_str())
            .env("RESTIC_REST_USERNAME", "ashiato")
            .env("RESTIC_REST_PASSWORD", &self.rest_password)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let output = command.output().map_err(|error| {
            anyhow::Error::new(ResticError(
                if error.kind() == std::io::ErrorKind::NotFound {
                    ResticFailure::Unreachable
                } else {
                    ResticFailure::SendFailed
                },
            ))
            .context("restic を起こせない")
        })?;
        if !output.status.success() {
            let code = output.status.code().unwrap_or(1);
            let mapped = if matches!(failure, ResticFailure::PruneFailed) && code != 10 {
                ResticFailure::PruneFailed
            } else {
                ResticFailure::from_output(
                    code,
                    &[output.stdout.as_slice(), output.stderr.as_slice()].concat(),
                )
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
                .map(|line| serde_json::from_slice::<ResticLine>(line))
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
            })
            .collect();
        Ok(lines)
    }

    pub fn forget_ids(&self, ids: &[String]) -> Result<Vec<ResticJson>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut command =
            crate::spawn::command(crate::spawn::Executable::Restic, &self.executable)?;
        command
            .arg("-r")
            .arg(&self.repository)
            .arg("--cache-dir")
            .arg(&self.cache_dir)
            .arg("--json")
            .arg("forget")
            .args(ids)
            .env("RESTIC_PASSWORD", self.key.as_str())
            .env("RESTIC_REST_USERNAME", "ashiato")
            .env("RESTIC_REST_PASSWORD", &self.rest_password)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let output = command
            .output()
            .map_err(|_| anyhow::Error::new(ResticError(ResticFailure::PruneFailed)))?;
        if !output.status.success() {
            return Err(anyhow::Error::new(ResticError(ResticFailure::PruneFailed)));
        }
        Ok(Vec::new())
    }
}
