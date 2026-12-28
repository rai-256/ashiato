//! 本番の様子だけを読む役割 `ashiato_status` の整え（issue #620）。読める物は schema `status` の集計だけ。
//! 合言葉は `settings\server.json` に置かず、本人が普段の権限で読める別のフォルダに置く
//! （`tools/prod-status.py` が使う）。ここは中身を決めるだけで、書く・起こすのは `main.rs`。

use crate::commands::{self, AclEntry, SetupCommand};
use crate::layout::Layout;
use serde_json::{json, Value};
use std::path::PathBuf;

pub const ROLE: &str = "ashiato_status";
/// 接続 URL の鍵（`tools/prod-status.py` が読む名前）。
pub const URL_KEY: &str = "DATABASE_STATUS_URL";
/// 合言葉を `psql` に渡す環境変数（命令の引数には載せない）。
pub const PASSWORD_ENV: &str = "STATUS_PW";

/// 役割を作り、合言葉と権限を毎回そろえる SQL（DB `ashiato` に管理者で流す）。
pub const fn role_sql() -> &'static str {
    include_str!("../../../tools/db-status-role.sql")
}

pub fn role_command(layout: &Layout, port: u16) -> SetupCommand {
    commands::psql_command(layout, "127.0.0.1", port, "ashiato")
}

/// 接続 URL のフォルダ。設定のフォルダ（本人が開けない）とは別に持つ。
pub fn directory(layout: &Layout) -> PathBuf {
    PathBuf::from(format!(r"{}\status-reader", layout.state_dir))
}

pub fn settings_path(layout: &Layout) -> PathBuf {
    PathBuf::from(format!(r"{}\status-reader\reader.json", layout.state_dir))
}

pub fn settings_json(layout: &Layout, password: &str) -> Value {
    json!({ URL_KEY: crate::secrets::database_url(ROLE, password, layout.db_port) })
}

fn entries(owner_sid: &str) -> [AclEntry; 3] {
    [
        // READ_EXECUTE
        (owner_sid.to_owned(), 0x0012_00A9, commands::INHERIT),
        commands::administrators_entry(),
        commands::system_entry(),
    ]
}

/// フォルダを、本人の読みと管理者・SYSTEM だけの形にする命令。無ければその形で作る
/// （状態の置き場の根には管理者の項目が無いので、特権で作る。根の権限は変えない）。
pub fn directory_command(layout: &Layout, owner_sid: &str, exists: bool) -> SetupCommand {
    let path = directory(layout).display().to_string();
    if exists {
        commands::replace_acl_command(
            &path,
            &entries(owner_sid),
            &[commands::ADMINISTRATORS, commands::SYSTEM],
        )
    } else {
        commands::create_directory_command(&path, &entries(owner_sid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::for_version;

    const OWNER: &str = "S-1-5-21-7";

    #[test]
    fn status_role_reader_file_is_outside_the_settings_directory_in_both_channels() {
        for (version, state) in [
            ("0.9.0", r"C:\ProgramData\ashiato"),
            ("0.9.0-dev.20261227", r"C:\ProgramData\ashiato-dev"),
        ] {
            let layout = for_version(version);
            assert_eq!(
                settings_path(&layout).display().to_string(),
                format!(r"{state}\status-reader\reader.json")
            );
            let url = settings_json(&layout, "pw")[URL_KEY]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            assert!(url.starts_with("postgres://ashiato_status:"), "{url}");
            assert!(
                url.ends_with(&format!("@127.0.0.1:{}/ashiato", layout.db_port)),
                "{url}"
            );
        }
    }

    #[test]
    fn status_role_directory_is_readable_by_the_owner_and_writable_only_by_administrators() {
        let layout = Layout::release();
        let create = directory_command(&layout, OWNER, false).line();
        assert!(create.contains(&format!(
            r"::CreatePrivileged('C:\ProgramData\ashiato\status-reader', 'O:BAD:P(A;OICI;0x1200a9;;;{OWNER})(A;OICI;0x1f01ff;;;S-1-5-32-544)(A;OICI;0x1f01ff;;;S-1-5-18)')"
        )));
        let replace = directory_command(&layout, OWNER, true).line();
        assert!(replace.contains(&format!(
            r"::Replace('C:\ProgramData\ashiato\status-reader', [string[]]@('{OWNER}','S-1-5-32-544','S-1-5-18'), [uint32[]]@(1179817,2032127,2032127)"
        )));
        // サービスのアカウントには渡さない
        for service in [layout.server_service, layout.db_service] {
            assert!(!create.contains(&commands::service_sid(service)));
            assert!(!replace.contains(&commands::service_sid(service)));
        }
    }

    #[test]
    fn status_role_password_is_passed_by_environment_not_arguments() {
        let command = role_command(&Layout::release(), 49152);
        assert!(command.args.windows(2).any(|a| a == ["-d", "ashiato"]));
        assert!(!command.line().contains(PASSWORD_ENV));
        assert!(role_sql().contains(&format!(r"\getenv status_pw {PASSWORD_ENV}")));
    }
}
