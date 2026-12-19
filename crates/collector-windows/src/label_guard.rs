use std::path::Path;

use ashiato_build_stamp::Channel;

pub const UNLABELED_MESSAGE: &str = "ラベルを一度も付けていない組み立てなので収集を始めません";

/// 正式版の既定の置き場で起動したときだけ、実行ファイルのラベルを確かめる。
///
/// この関数はファイルや環境変数を読まず、起動前に得た値だけで判定する。
/// 置き場は字面でなく [`same_directory`] で比べる（`..`・大文字小文字の違いで外れない。review/code.md R6・R16）。
/// 正式版の置き場の根（`LOCALAPPDATA`）が分からないときは、確かめる側に倒す。
pub fn should_verify(channel: Channel, state_dir: &Path, local_app_data: Option<&Path>) -> bool {
    should_verify_official_dir(
        channel,
        state_dir,
        local_app_data
            .map(|root| root.join("ashiato/collector"))
            .as_deref(),
    )
}

/// [`should_verify`] の、正式版の置き場そのもの（`LOCALAPPDATA\ashiato\collector`。呼び出し元が
/// `canonicalize` で揃えたもの）を受け取る形。
pub fn should_verify_official_dir(
    channel: Channel,
    state_dir: &Path,
    official_dir: Option<&Path>,
) -> bool {
    channel == Channel::Official
        && official_dir.is_none_or(|official| same_directory(state_dir, official))
}

/// 2 つの置き場が同じフォルダを指すか。`.` と `..` を字面で解き、区切りと大文字小文字の違いを無視して比べる
/// （NTFS は大文字小文字を区別しない）。短い名前・ジャンクションは呼び出し元が `canonicalize` で揃えてから渡す。
pub fn same_directory(a: &Path, b: &Path) -> bool {
    normalized(a) == normalized(b)
}

fn normalized(path: &Path) -> Vec<String> {
    use std::path::Component;
    let mut parts: Vec<String> = Vec::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(parts.last(), Some(last) if last != "..") {
                    parts.pop();
                } else {
                    parts.push("..".to_owned());
                }
            }
            Component::Prefix(prefix) => parts.push(
                prefix
                    .as_os_str()
                    .to_string_lossy()
                    .trim_start_matches(r"\\?\")
                    .to_lowercase(),
            ),
            Component::RootDir => parts.push(String::from("/")),
            Component::Normal(name) => parts.extend(
                name.to_string_lossy()
                    .split(['\\', '/'])
                    .filter(|part| !part.is_empty() && *part != ".")
                    .map(str::to_lowercase),
            ),
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    // Scenario: 正式版の置き場を指す試験の印の起動も確かめる
    #[test]
    fn official_localappdata_state_is_guarded() {
        let local_app_data = PathBuf::from("local");
        let state_dir = local_app_data.join("ashiato/collector");
        assert!(should_verify(
            Channel::Official,
            &state_dir,
            Some(&local_app_data)
        ));
    }

    // Scenario: 正式版の置き場でない置き場では確かめない
    #[test]
    fn non_official_state_is_not_guarded() {
        let local_app_data = PathBuf::from("local");
        assert!(!should_verify(
            Channel::Official,
            Path::new("other"),
            Some(&local_app_data)
        ));
    }

    #[test]
    fn st64_guard_official_state_with_dotdot_or_case_is_guarded() {
        let local_app_data = PathBuf::from("/home/u/Local");
        for state in [
            "/home/u/Local/ashiato/x/../collector",
            "/home/u/Local/./ashiato/collector/",
            "/HOME/U/local/Ashiato/Collector",
        ] {
            assert!(
                should_verify(Channel::Official, Path::new(state), Some(&local_app_data)),
                "{state}"
            );
        }
        assert!(!should_verify(
            Channel::Official,
            Path::new("/home/u/Local/ashiato/collector/../other"),
            Some(&local_app_data)
        ));
    }

    #[test]
    fn st64_guard_official_without_local_app_data_is_guarded() {
        assert!(should_verify(
            Channel::Official,
            Path::new("/anywhere"),
            None
        ));
        assert!(!should_verify(Channel::Dev, Path::new("/anywhere"), None));
    }

    // Scenario: 開発版の PC の収集アプリは確かめない
    #[test]
    fn dev_build_is_not_guarded() {
        let local_app_data = PathBuf::from("local");
        let state_dir = local_app_data.join("ashiato/collector");
        assert!(!should_verify(
            Channel::Dev,
            &state_dir,
            Some(&local_app_data)
        ));
    }
}
