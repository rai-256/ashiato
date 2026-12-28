//! サーバが起こしてよい子プロセスの一覧と、その起動口。

use std::path::Path;
use std::process::Command;

use anyhow::Result;

/// `spawn` が検査済みの実行ファイルだけから作る子プロセス。
pub type ChildCommand = Command;

/// サーバが起こしてよい実行ファイル。
#[derive(Debug, Clone, Copy)]
pub enum Executable {
    PgDump,
    PgBasebackup,
    PgVerifybackup,
    Postgres,
    Restic,
}

/// 許可された実行ファイルだけから `Command` を組み立てる。
pub fn command(executable: Executable, path: &Path) -> Result<Command> {
    // 設定で差し替える開発用ラッパーは許すが、許可した道具と同じ接頭辞を
    // 持つものだけに限る。呼び出し元が `Executable::PgDump` を選んでも curl
    // などを実行できる形にはしない。
    let expected = match executable {
        Executable::PgDump => "pg_dump",
        Executable::PgBasebackup => "pg_basebackup",
        Executable::PgVerifybackup => "pg_verifybackup",
        Executable::Postgres => "postgres",
        Executable::Restic => "restic",
    };
    let actual = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_else(|| path.to_str().unwrap_or_default())
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default();
    anyhow::ensure!(
        actual == expected
            || actual == format!("{expected}.exe")
            || actual.starts_with(&format!("{expected}_"))
            || actual.starts_with(&format!("{expected}-")),
        "許可されていない子プロセスです"
    );
    Ok(Command::new(path))
}
