//! サーバが起こしてよい子プロセスの一覧と、その起動口。

use std::path::Path;
use std::process::Command;

use anyhow::{bail, Result};

/// サーバが起こしてよい実行ファイル。
#[derive(Debug, Clone, Copy)]
pub enum Executable {
    PgDump,
    PgBasebackup,
    PgVerifybackup,
    Restic,
}

impl Executable {
    fn name(self) -> &'static str {
        match self {
            Self::PgDump => "pg_dump",
            Self::PgBasebackup => "pg_basebackup",
            Self::PgVerifybackup => "pg_verifybackup",
            Self::Restic => "restic",
        }
    }
}

/// 許可された実行ファイルだけから `Command` を組み立てる。
pub fn command(executable: Executable, path: &Path) -> Result<Command> {
    let expected = executable.name();
    let actual = path.file_stem().and_then(|name| name.to_str());
    if actual != Some(expected) {
        bail!(
            "許可されていない実行ファイル: {}（{} のみ許可）",
            path.display(),
            expected
        );
    }
    Ok(Command::new(path))
}
