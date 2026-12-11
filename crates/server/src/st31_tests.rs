use std::path::Path;

use crate::spawn::{command, Executable};

// Scenario: 子プロセスを起こす部品は、一覧の実行ファイルしか起こさない
#[test]
fn st31_spawn_rejects_an_executable_outside_the_allowlist() {
    let error = command(Executable::PgDump, Path::new("curl")).unwrap_err();

    assert!(error.to_string().contains("許可されていない実行ファイル"));
}

#[test]
fn st31_spawn_builds_a_command_for_an_allowed_executable() {
    let command = command(Executable::PgDump, Path::new("pg_dump")).unwrap();

    assert_eq!(command.get_program(), "pg_dump");
}
