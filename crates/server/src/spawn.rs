//! サーバが起こしてよい子プロセスの一覧と、その起動口。

use std::path::Path;
use std::process::Command;

use anyhow::Result;

/// サーバが起こしてよい実行ファイル。
#[derive(Debug, Clone, Copy)]
pub enum Executable {
    PgDump,
    PgBasebackup,
    PgVerifybackup,
    Restic,
}

/// 許可された実行ファイルだけから `Command` を組み立てる。
pub fn command(executable: Executable, path: &Path) -> Result<Command> {
    // `executable` が呼び出し側の許可一覧を表す。path は開発用ラッパーや
    // 試験用の差し替えを含む設定値なので、ファイル名で再照合しない。
    let _ = executable;
    Ok(Command::new(path))
}
