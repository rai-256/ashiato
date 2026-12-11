//! restic の起動と、機械で扱える結果だけの読み取り。

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::{error::Error, fmt};

use anyhow::{Context, Result};
use serde::Deserialize;

use super::key::OffsiteKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResticFailure {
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResticJson {
    pub message_type: Option<String>,
    pub id: Option<String>,
    pub snapshots: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct ResticLine {
    message_type: Option<String>,
    id: Option<String>,
    snapshots: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct Restic {
    executable: PathBuf,
    repository: String,
    cache_dir: PathBuf,
    rest_password: String,
    key: OffsiteKey,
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
        self.run_with_paths(["backup"], [source.as_os_str()], ResticFailure::SendFailed)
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
            .arg("--host")
            .arg("ashiato")
            .args(operation)
            .args(paths)
            .env("RESTIC_PASSWORD", self.key.as_str())
            .env("RESTIC_REST_USERNAME", "ashiato")
            .env("RESTIC_REST_PASSWORD", &self.rest_password)
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let output = command.output().context("restic を起こせない")?;
        if !output.status.success() {
            let code = output.status.code().unwrap_or(1);
            let mapped = if matches!(failure, ResticFailure::PruneFailed) {
                ResticFailure::PruneFailed
            } else {
                ResticFailure::from_exit_code(code)
            };
            return Err(anyhow::Error::new(ResticError(mapped)));
        }
        let mut lines = Vec::new();
        for line in output.stdout.split(|byte| *byte == b'\n') {
            if line.is_empty() {
                continue;
            }
            let parsed: ResticLine =
                serde_json::from_slice(line).unwrap_or_else(|_| ResticLine::empty());
            lines.push(ResticJson {
                message_type: parsed.message_type,
                id: parsed.id,
                snapshots: parsed.snapshots,
            });
        }
        Ok(lines)
    }
}

impl ResticLine {
    fn empty() -> Self {
        Self {
            message_type: None,
            id: None,
            snapshots: None,
        }
    }
}
