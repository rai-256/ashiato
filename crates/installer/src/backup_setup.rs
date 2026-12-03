//! 拠点内のバックアップに要る DB の整え（ST30 D25（仮））。変更の要約の設定・写しを取る役割
//! `ashiato_backup`・その合言葉と、それらを当てる段の並び。ここは中身と順を決めるだけで、
//! ファイルを書く・命令を起こすのは `main.rs`。

use crate::commands::{self, SetupCommand};
use crate::layout::Layout;
use serde_json::Value;
use std::process::Command;

/// 写しを取るだけの役割（`REPLICATION` と `LOGIN`）。実行時の役割には複製の権限を与えない。
pub const ROLE: &str = "ashiato_backup";
/// `settings\server.json` の合言葉の鍵（サーバが読む名前。D21（仮））。
pub const PASSWORD_KEY: &str = "ASHIATO_BACKUP_ROLE_PASSWORD";
/// 合言葉を `psql` に渡す環境変数（命令の引数には載せない）。
pub const PASSWORD_ENV: &str = "BACKUP_PW";
/// 足す塊の見出し。配布の塊（`db::CONF_MARKER`）とは別に持ち、前の版の DB にも足せる。
pub const CONF_MARKER: &str = "# ashiato backup settings";

/// `postgresql.conf` の中身に、変更の要約の塊が無ければ足した後の中身を返す。
pub fn with_backup_settings(current: &str) -> Option<String> {
    if current.contains(CONF_MARKER) {
        return None;
    }
    Some(format!("{current}\n{CONF_MARKER}\nsummarize_wal = on\n"))
}

/// 設定にある写しの役割の合言葉（空は無いのと同じ）。
pub fn role_password(settings: &Value) -> Option<&str> {
    settings[PASSWORD_KEY]
        .as_str()
        .filter(|password| !password.is_empty())
}

/// 設定に合言葉が無ければ、OS の暗号の乱数で作って足した設定を返す。あれば `None`（上書きしない）。
pub fn with_role_password(settings: &Value) -> Option<Value> {
    if role_password(settings).is_some() {
        return None;
    }
    let mut updated = settings.clone();
    updated[PASSWORD_KEY] = Value::String(crate::secrets::new_role_password());
    Some(updated)
}

/// 役割が無ければ作り、役割の合言葉を設定の値にそろえる SQL。表の権限は与えない。
/// そろえるのは毎回にする（設定に書いた後・替える前に落ちた回も、走らせ直しで揃う。D25（仮））。
pub fn role_sql() -> &'static str {
    r"\getenv backup_pw BACKUP_PW
SELECT 'CREATE ROLE ashiato_backup LOGIN REPLICATION' WHERE NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'ashiato_backup') \gexec
SELECT format('ALTER ROLE ashiato_backup LOGIN REPLICATION PASSWORD %L', :'backup_pw') \gexec
"
}

/// 役割の SQL を流す `psql`（管理者で `postgres` の DB へ。SQL は標準入力）。
pub fn role_command(layout: &Layout, port: u16) -> SetupCommand {
    commands::psql_command(layout, "127.0.0.1", port, "postgres")
}

/// 写しの役割の合言葉を渡して起こす `psql`。合言葉は環境変数だけに載せる（同じ PC のプロセス一覧に出さない）。
pub fn with_role_password_env(command: &SetupCommand, password: &str) -> Command {
    let mut process = Command::new(&command.program);
    process
        .args(&command.args)
        .env(PASSWORD_ENV, password)
        .env_remove("PGPASSFILE");
    process
}

/// 走らせ直しと更新で、いまある DB に設定と役割を整える段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    SavePassword,
    StopServices,
    GrantDatabaseWrite,
    AppendDatabaseSettings,
    WriteTemporaryRules,
    StartTemporaryDatabase,
    ApplyRole,
    StopTemporaryDatabase,
    RemoveTemporaryRules,
    RevokeDatabaseWrite,
    StartDatabase,
}

/// 段の並び。合言葉を設定に書き終えてから DB を触り、一時の接続の規則を消してからいつもの形で起こす。
pub const fn steps() -> [Step; 11] {
    [
        Step::SavePassword,
        Step::StopServices,
        Step::GrantDatabaseWrite,
        Step::AppendDatabaseSettings,
        Step::WriteTemporaryRules,
        Step::StartTemporaryDatabase,
        Step::ApplyRole,
        Step::StopTemporaryDatabase,
        Step::RemoveTemporaryRules,
        Step::RevokeDatabaseWrite,
        Step::StartDatabase,
    ]
}

/// 実行した利用者の名前を DB の対応表の文字にできないとき（code.md R25）に示す文。更新と走らせ直しは
/// 止めずに続け、写しの役割だけを整え直さない。
pub fn skipped_notice(reason: &str) -> String {
    format!(
        "警告: バックアップを取る役割を整え直せません（{reason}）。ほかは続けます。前に整っていなければ、この PC のバックアップは取れません"
    )
}

/// 利用者の名前を対応表の文字にできたかで決まる、整えの進め方。`Skip` は段の列に入る前に返す（D56。deep.md Q15）。
/// 飛ばす判定はここ 1 か所で、更新・走らせ直し・入れ直しのどの道も `configure_backup_database` から通る。
#[derive(Debug, PartialEq, Eq)]
pub enum Preparation {
    /// 一時の `ident_file` に書くバイト列で、段を全部行う。
    Run(Vec<u8>),
    /// 何も止めず・書かず・起こさずに、警告の文を出して続ける。
    Skip(String),
}

/// 名前を対応表の文字にできた結果（`console::repair_ident_bytes`）から、進め方を決める。
pub fn preparation(ident: Result<Vec<u8>, String>) -> Preparation {
    match ident {
        Ok(bytes) => Preparation::Run(bytes),
        Err(reason) => Preparation::Skip(skipped_notice(&reason)),
    }
}

/// 進め方どおりに整える。`Skip` なら警告を `warn` に渡すだけで `steps` を呼ばずに `Ok(())` を返す
/// （更新を失敗にして前の版へ戻さない・DB にも設定にも触らない。D56（deep.md Q15）。code.md R45）。
/// `Run` なら `steps` にバイト列を渡し、その結果を返す。
///
/// # Errors
/// `steps` の誤り。
pub fn prepare_with(
    ident: Result<Vec<u8>, String>,
    warn: impl FnOnce(&str),
    steps: impl FnOnce(&[u8]) -> Result<(), String>,
) -> Result<(), String> {
    match preparation(ident) {
        Preparation::Run(bytes) => steps(&bytes),
        Preparation::Skip(notice) => {
            warn(&notice);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{commands, db, layout};
    use serde_json::json;

    fn password_of(settings: &serde_json::Value) -> &str {
        role_password(settings).unwrap_or_default()
    }

    // D56（deep.md Q15）
    #[test]
    fn st30_setup_unrepresentable_account_plans_skip_and_warns() {
        // 触らない担保は、段の列に入る前に返す main.rs の早い return（configure_backup_database）が持つ
        let plan = preparation(Err(
            "利用者名 pc\\😀 を Windows の文字コード 932 で表せない".into(),
        ));
        let Preparation::Skip(notice) = plan else {
            panic!("飛ばす進め方になる");
        };
        assert!(notice.contains("表せない"));
        assert!(notice.contains("この PC のバックアップは取れません"));
        // 表せる名前なら、そのバイト列で段を行う
        assert_eq!(
            preparation(Ok(b"ident".to_vec())),
            Preparation::Run(b"ident".to_vec())
        );
    }

    // D56（deep.md Q15。code.md R45）: 表せない名前なら、警告を 1 回出して段を 1 つも行わずに続ける
    // （失敗にして前の版へ戻さない・段の列へ進まない）
    #[test]
    fn st30_setup_unrepresentable_account_warns_and_continues_without_any_step() {
        let mut warned = Vec::new();
        let mut ran = 0;
        let result = prepare_with(
            Err("利用者名 pc\\😀 を Windows の文字コード 932 で表せない".into()),
            |notice| warned.push(notice.to_owned()),
            |_| {
                ran += 1;
                Ok(())
            },
        );
        assert_eq!(result, Ok(()), "更新を失敗にしない");
        assert_eq!(ran, 0, "段の列に入らない");
        assert_eq!(warned.len(), 1);
        assert!(warned[0].contains("利用者名 pc\\😀 を Windows の文字コード 932 で表せない"));
        assert!(warned[0].contains("この PC のバックアップは取れません"));
        // 表せる名前なら、そのバイト列で段を行い、段の誤りはそのまま返す
        let mut given = Vec::new();
        let result = prepare_with(
            Ok(b"ident".to_vec()),
            |_| panic!("警告しない"),
            |bytes| {
                given = bytes.to_vec();
                Err("段が落ちた".into())
            },
        );
        assert_eq!(result, Err("段が落ちた".into()));
        assert_eq!(given, b"ident");
    }

    // D56: 飛ばす判定は道に依らず 1 か所（更新・走らせ直し・入れ直しは同じ関数を通る）。
    // 補助の試験（code.md R57）: 振る舞いの担保は上の `prepare_with` の試験が持つ。ここが守るのは、
    // 判定を通さずに写しの役割を整える道が `main.rs` に増えないことだけ。数えるのはコメントを除いた行の呼び出し
    // （名前を変えたら、この数も合わせて直す）
    #[test]
    fn st30_setup_skip_decision_lives_in_one_place_reached_by_every_path() {
        let main: String = include_str!("main.rs")
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(main.matches("backup_setup::prepare_with(").count(), 1);
        assert_eq!(main.matches("backup_setup::preparation(").count(), 0);
        let calls = main.matches("configure_backup_database(").count();
        assert_eq!(calls, 3, "定義 1 + 更新 1 + インストールの道 1");
    }

    // code.md R25
    #[test]
    fn st30_setup_skipped_notice_names_the_reason_and_the_consequence() {
        let notice = skipped_notice("利用者名 pc\\足跡 を表せない");
        assert!(notice.contains("利用者名 pc\\足跡 を表せない"));
        assert!(notice.contains("バックアップは取れません"));
    }

    // Scenario: 写しを取る役割の合言葉は、インストールごとに違う
    #[test]
    fn st30_setup_password_differs_per_install_and_is_long() {
        let first = with_role_password(&json!({})).expect("合言葉の無い設定には足す");
        let second = with_role_password(&json!({})).expect("合言葉の無い設定には足す");
        assert_ne!(password_of(&first), password_of(&second));
        assert!(password_of(&first).chars().count() >= 32);
        assert!(password_of(&second).chars().count() >= 32);
    }

    #[test]
    fn st30_setup_password_is_added_without_touching_other_keys() {
        let before = json!({"API_TOKEN": "t", "ASHIATO_BACKUP_CHOSEN_ID": "x"});
        let mut after = with_role_password(&before).expect("足す");
        assert!(!password_of(&after).is_empty());
        after
            .as_object_mut()
            .expect("object")
            .remove("ASHIATO_BACKUP_ROLE_PASSWORD");
        assert_eq!(after, before);
        // 空の値は無いのと同じ（サーバも空の値は未設定と読む）
        let empty = with_role_password(&json!({"ASHIATO_BACKUP_ROLE_PASSWORD": ""}));
        assert!(!password_of(&empty.expect("空には作る")).is_empty());
    }

    #[test]
    fn st30_setup_existing_password_is_not_overwritten() {
        let settings = json!({"ASHIATO_BACKUP_ROLE_PASSWORD": "kept", "API_TOKEN": "t"});
        assert_eq!(with_role_password(&settings), None);
        assert_eq!(role_password(&settings), Some("kept"));
        assert_eq!(role_password(&json!({})), None);
    }

    #[test]
    fn st30_setup_conf_block_is_appended_when_missing() {
        let updated = with_backup_settings("max_connections = 100").expect("足す");
        assert!(updated.starts_with("max_connections = 100\n"));
        assert_eq!(updated.matches(CONF_MARKER).count(), 1);
        assert!(updated.contains("\n# ashiato backup settings\nsummarize_wal = on\n"));
    }

    #[test]
    fn st30_setup_conf_block_is_separate_from_distribution_block() {
        let current = db::with_distribution_settings("", std::path::Path::new("C:/s"), 55400)
            .expect("配布の塊");
        assert!(current.contains(db::CONF_MARKER) && !current.contains(CONF_MARKER));
        let updated = with_backup_settings(&current).expect("配布の塊だけでは足りないので足す");
        assert!(updated.starts_with(&current));
        assert_eq!(updated.matches(db::CONF_MARKER).count(), 1);
        assert_eq!(updated.matches(CONF_MARKER).count(), 1);
    }

    #[test]
    fn st30_setup_conf_block_is_added_only_once() {
        let once = with_backup_settings("").expect("足す");
        assert_eq!(with_backup_settings(&once), None);
        assert_eq!(
            with_backup_settings("# ashiato backup settings\nsummarize_wal = on\n"),
            None
        );
    }

    #[test]
    fn st30_setup_role_sql_grants_only_login_and_replication() {
        let sql = role_sql();
        assert!(sql.contains("CREATE ROLE ashiato_backup LOGIN REPLICATION"));
        assert!(sql.contains("WHERE NOT EXISTS"));
        let upper = sql.to_uppercase();
        for forbidden in ["SUPERUSER", "CREATEROLE", "GRANT"] {
            assert!(!upper.contains(forbidden), "{forbidden}");
        }
    }

    #[test]
    fn st30_setup_runtime_role_gets_no_replication() {
        let roles = include_str!("../../../tools/db-roles.sql");
        assert!(roles.contains("ashiato_app"));
        assert!(!roles.to_uppercase().contains("REPLICATION"));
        assert!(!role_sql().contains(db::RUNTIME_ROLE));
    }

    // 役割があり合言葉が無い形（合言葉を作り直した回）は、役割の合言葉を設定の値に替える
    #[test]
    fn st30_setup_existing_role_gets_the_settings_password_by_alter_role() {
        let sql = role_sql();
        assert!(sql.contains("ALTER ROLE ashiato_backup LOGIN REPLICATION PASSWORD %L"));
        let create = sql.find("CREATE ROLE").expect("create");
        let alter = sql.find("ALTER ROLE").expect("alter");
        assert!(create < alter);
    }

    #[test]
    fn st30_setup_password_is_passed_by_environment_not_arguments() {
        let settings = with_role_password(&json!({})).expect("足す");
        let password = password_of(&settings);
        let command = role_command(&layout::Layout::release(), 49152);
        // 実際に起こす形（合言葉を渡した後）の引数と環境を見る（code.md R40）
        let process = with_role_password_env(&command, password);
        let args: Vec<_> = process.get_args().map(|a| a.to_string_lossy()).collect();
        assert_eq!(args, command.args);
        for arg in &args {
            assert!(!arg.contains(password) && !arg.contains(PASSWORD_ENV));
        }
        let env = |key: &str| process.get_envs().find(|(k, _)| *k == key).map(|(_, v)| v);
        assert_eq!(env(PASSWORD_ENV), Some(Some(password.as_ref())));
        assert_eq!(env("PGPASSFILE"), Some(None));
        assert!(command.args.windows(2).any(|a| a == ["-p", "49152"]));
        assert!(command.args.windows(2).any(|a| a == ["-d", "postgres"]));
        assert!(role_sql().contains(&format!(r"\getenv backup_pw {PASSWORD_ENV}")));
        assert!(!role_sql().contains(password));
    }

    #[test]
    fn st30_setup_steps_save_password_before_creating_role() {
        use Step::*;
        let steps = steps();
        let at = |wanted: Step| {
            let found: Vec<_> = steps
                .iter()
                .enumerate()
                .filter(|(_, step)| **step == wanted)
                .map(|(index, _)| index)
                .collect();
            assert_eq!(found.len(), 1, "{wanted:?}");
            found[0]
        };
        assert!(at(SavePassword) < at(StartTemporaryDatabase));
        assert!(at(StopServices) < at(GrantDatabaseWrite));
        assert!(at(GrantDatabaseWrite) < at(AppendDatabaseSettings));
        assert!(at(AppendDatabaseSettings) < at(StartTemporaryDatabase));
        assert!(at(WriteTemporaryRules) < at(StartTemporaryDatabase));
        assert!(at(StartTemporaryDatabase) < at(ApplyRole));
        assert!(at(ApplyRole) < at(StopTemporaryDatabase));
        // 一時の規則を消し、一時の書きを外してから、いつもの形で起こし直す
        assert!(at(StopTemporaryDatabase) < at(RemoveTemporaryRules));
        assert!(at(RemoveTemporaryRules) < at(StartDatabase));
        assert!(at(RevokeDatabaseWrite) < at(StartDatabase));
    }

    #[test]
    fn st30_setup_development_does_not_use_release_sets_directory() {
        let release = layout::Layout::release();
        let development = layout::Layout::development();
        assert_eq!(
            release.backup_sets_dir,
            r"C:\ProgramData\ashiato\backups\sets"
        );
        assert_eq!(
            development.backup_sets_dir,
            r"C:\ProgramData\ashiato-dev\backups\sets-dev"
        );
        let dev = layout::for_version("0.5.0-dev.20261128");
        assert_eq!(dev.backup_sets_dir, development.backup_sets_dir);
    }

    // 置き場は状態の置き場の権限を継ぐ（D19）。作る間だけ親に足し、子へは継がせず、終わったら外す
    #[test]
    fn st30_setup_sets_directory_acl_adds_only_a_temporary_parent_entry() {
        let release = layout::Layout::release();
        let acl = commands::backup_sets_acl_commands(&release, "S-1-5-21-7");
        let grant = acl.grant.line();
        // READ_EXECUTE | FILE_ADD_SUBDIRECTORY・GRANT_ACCESS・継がない
        assert!(grant
            .contains(r"::Apply('C:\ProgramData\ashiato\backups', 'S-1-5-21-7', 1179821, 1, 0)"));
        let revoke = acl.revoke.line();
        assert!(
            revoke.contains(r"::Apply('C:\ProgramData\ashiato\backups', 'S-1-5-21-7', 0, 4, 0)")
        );
        assert_eq!(
            acl.own.line(),
            r"takeown /F C:\ProgramData\ashiato\backups\sets /A"
        );
        let dev = commands::backup_sets_acl_commands(&layout::Layout::development(), "S-1-5-21-7");
        assert!(dev.own.line().contains(r"ashiato-dev\backups\sets-dev"));
        assert!(!dev.grant.line().contains(r"\ProgramData\ashiato\"));
    }
}
