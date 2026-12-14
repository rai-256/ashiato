use std::path::Path;

use ashiato_build_stamp::Channel;

pub const UNLABELED_MESSAGE: &str = "ラベルを一度も付けていない組み立てなので収集を始めません";

/// 正式版の既定の置き場で起動したときだけ、実行ファイルのラベルを確かめる。
///
/// この関数はファイルや環境変数を読まず、起動前に得た値だけで判定する。
pub fn should_verify(channel: Channel, state_dir: &Path, local_app_data: Option<&Path>) -> bool {
    channel == Channel::Official
        && local_app_data.is_some_and(|root| state_dir == root.join("ashiato/collector"))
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
