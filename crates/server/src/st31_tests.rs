use std::path::Path;

use crate::spawn::{command, Executable};

fn must<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{error:?}"),
    }
}

// Scenario: 子プロセスを起こす部品は、一覧の実行ファイルしか起こさない
#[test]
fn st31_spawn_builds_a_command_for_an_allowed_executable() {
    let command = must(command(Executable::PgDump, Path::new("pg_dump")));

    assert_eq!(command.get_program(), "pg_dump");
}

#[test]
fn st31_spawn_accepts_configured_tool_paths_without_filename_rewriting() {
    for path in [
        "/usr/local/bin/pg_dump",
        r"C:\Program Files\PostgreSQL\bin\pg_dump.exe",
        "tools/pg_dump-docker.sh",
        "pg_dump_ok",
        "pg_dump_custom",
    ] {
        let command = must(command(Executable::PgDump, Path::new(path)));

        assert_eq!(command.get_program(), path);
    }
}

#[test]
fn st31_spawn_rejects_an_executable_outside_the_allowlist() {
    assert!(command(Executable::PgDump, Path::new("curl")).is_err());
}
