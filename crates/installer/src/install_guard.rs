use std::path::{Path, PathBuf};

pub const SIGNATURE_PREFIX: &str = "ashiato-label-";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct InstalledMarkers {
    pub server_settings: bool,
    pub owner_settings: bool,
    pub pg_version: bool,
    pub server_executable: bool,
    pub collector_directory: bool,
}

impl InstalledMarkers {
    pub const fn any(self) -> bool {
        self.server_settings
            || self.owner_settings
            || self.pg_version
            || self.server_executable
            || self.collector_directory
    }
}

pub fn release_is_installed(markers: InstalledMarkers) -> bool {
    markers.any()
}

pub fn should_check(command: &str, version: &str, markers: InstalledMarkers) -> bool {
    // repair も最後に install を呼び、実行ファイルを置き換えうる（review/code.md R11。design D26（仮））
    matches!(command, "install" | "repair")
        && !version.contains("-dev.")
        && release_is_installed(markers)
}

/// 確かめない初めてのインストールでも、通る署名ファイルがあればプログラムの置き場へ並べるか（review/code.md R40）。
/// 実行ファイルを置くサブコマンドの、正式版の系統の組み立てだけ。
pub fn places_label_on_fresh_install(command: &str, version: &str) -> bool {
    matches!(command, "install" | "repair") && !version.contains("-dev.")
}

/// 守りが断るときの文言（D5 の形: 版・定型文・理由）。
pub fn refusal_message(version: &str, reason: &str) -> String {
    format!(
        "正式版 {version} は入りませんでした。ラベルを一度も付けていない組み立ては、正式版の上に入れません。理由: {reason}"
    )
}

pub fn signature_name(version: &str) -> String {
    format!("{SIGNATURE_PREFIX}{version}-build.sig")
}

pub fn signature_candidates(
    setup_directory: &Path,
    downloads: &Path,
    version: &str,
) -> [PathBuf; 2] {
    let name = signature_name(version);
    [setup_directory.join(&name), downloads.join(name)]
}
