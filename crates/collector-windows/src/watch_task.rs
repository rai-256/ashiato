// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 1 時間ごとの見張りのタスクの命令を組む（CH35 / design D8（仮））。
//!
//! 純粋な関数だけを置く（インストーラの `SetupCommand` と同じ向き）。`schtasks.exe` を走らせるのは呼び手で、
//! ここは**命令の字面**を決める。字面は試験で固定する。
//!
//! - 本人の利用者のタスク: `/RU` `/RP` を渡さない（ログオン中だけ走る・パスワードを求めない）。`/RL` も渡さない（昇格しない）。
//! - 命令に資格情報を書かない。見張りは起動の設定が置き場から読む。
//! - 窓を出さない: `conhost.exe --headless "<実行ファイル>" watch`。

use ashiato_build_stamp::Channel;

/// 登録に使う実行ファイル。
pub const SCHTASKS: &str = "schtasks.exe";

/// 見張りのタスクの名前。開発版は正式版と別（`autostart::entry_name` と同じ分け方）。
pub const fn task_name(channel: Channel) -> &'static str {
    match channel {
        Channel::Dev => "ashiato-collector-watch-dev",
        Channel::Official => "ashiato-collector-watch",
    }
}

/// タスクが走らせる命令（`/TR` の値）。窓を持たない `conhost.exe --headless` 越しに走らせる。
pub fn headless_run(program_and_args: &str) -> String {
    format!("conhost.exe --headless {program_and_args}")
}

/// 任意の名前・命令でタスクを登録する引数。本物の Windows での前提の確かめが、同じ形で別の名前を使う。
pub fn create_args(name: &str, run: &str) -> Vec<String> {
    ["/Create", "/F", "/SC", "HOURLY", "/TN", name, "/TR", run]
        .iter()
        .map(|s| (*s).to_string())
        .collect()
}

/// 見張りのタスクを登録する命令（プログラム, 引数）。
pub fn register_command(exe: &str, channel: Channel) -> (String, Vec<String>) {
    let run = headless_run(&format!("\"{exe}\" {}", crate::WATCH_ARGUMENT));
    (SCHTASKS.to_string(), create_args(task_name(channel), &run))
}

/// 見張りのタスクを消す命令（プログラム, 引数）。
pub fn delete_command(channel: Channel) -> (String, Vec<String>) {
    (
        SCHTASKS.to_string(),
        ["/Delete", "/F", "/TN", task_name(channel)]
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const EXE: &str = r"C:\Users\x\AppData\Local\ashiato\ashiato-collector-windows.exe";

    #[test]
    fn ch35_watch_cmd_names_differ_between_channels() {
        // Scenario: 開発版の見張りのタスクは正式版と別の名前
        assert_eq!(task_name(Channel::Official), "ashiato-collector-watch");
        assert_eq!(task_name(Channel::Dev), "ashiato-collector-watch-dev");
        let (_, official) = register_command(EXE, Channel::Official);
        let (_, dev) = register_command(EXE, Channel::Dev);
        let name_of = |a: &[String]| a[a.iter().position(|x| x == "/TN").unwrap() + 1].clone();
        assert_ne!(name_of(&official), name_of(&dev));
        let (_, del_o) = delete_command(Channel::Official);
        let (_, del_d) = delete_command(Channel::Dev);
        assert_ne!(del_o, del_d);
    }

    #[test]
    fn ch35_watch_cmd_register_literal() {
        let (program, args) = register_command(EXE, Channel::Official);
        assert_eq!(program, "schtasks.exe");
        let expected_run = format!("conhost.exe --headless \"{EXE}\" watch");
        assert_eq!(
            args,
            vec![
                "/Create",
                "/F",
                "/SC",
                "HOURLY",
                "/TN",
                "ashiato-collector-watch",
                "/TR",
                expected_run.as_str()
            ]
        );
    }

    #[test]
    fn ch35_watch_cmd_has_no_credentials_or_elevation() {
        // Scenario: 見張りのタスクに資格情報が書かれない
        for channel in [Channel::Official, Channel::Dev] {
            let (program, args) = register_command(EXE, channel);
            let all = format!("{program} {}", args.join(" "));
            for flag in ["/RU", "/RP", "/RL"] {
                assert!(!args.iter().any(|a| a.eq_ignore_ascii_case(flag)), "{flag}");
            }
            assert!(!all.contains("ASHIATO_API_TOKEN"));
            assert!(!all.to_lowercase().contains("token"));
            assert!(!all.to_lowercase().contains("password"));
        }
    }

    #[test]
    fn ch35_watch_cmd_delete_literal() {
        assert_eq!(
            delete_command(Channel::Dev),
            (
                "schtasks.exe".to_string(),
                vec![
                    "/Delete".to_string(),
                    "/F".to_string(),
                    "/TN".to_string(),
                    "ashiato-collector-watch-dev".to_string()
                ]
            )
        );
    }
}
