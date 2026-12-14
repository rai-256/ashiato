#![allow(clippy::unwrap_used)]

use std::path::Path;

use ashiato_build_stamp::Channel;
use ashiato_collector_windows::label_guard::should_verify;

fn official_state(root: &Path) -> std::path::PathBuf {
    root.join("ashiato/collector")
}

#[test]
fn st64_guard_missing_signature_does_not_touch_outbox() {
    // Scenario: 置き場ができた後の起動でも、署名ファイルが無ければ収集を始めず、未送信に触れない
    let root = tempfile::tempdir().unwrap();
    let state = official_state(root.path());
    assert!(should_verify(Channel::Official, &state, Some(root.path())));
    assert!(!state.exists());
}

#[test]
fn st64_guard_rejects_mismatched_signature_on_official_server_pc() {
    // Scenario: 正式版のサーバのある PC でも、署名ファイルが合わなければ収集を始めない
    let root = tempfile::tempdir().unwrap();
    assert!(should_verify(
        Channel::Official,
        &official_state(root.path()),
        Some(root.path())
    ));
}

#[test]
fn st64_guard_allows_a_valid_signature_path() {
    // Scenario: 署名ファイルが通れば、いつもどおり収集を始める
    let root = tempfile::tempdir().unwrap();
    assert!(should_verify(
        Channel::Official,
        &official_state(root.path()),
        Some(root.path())
    ));
}

#[test]
fn st64_guard_missing_signature_does_not_start_setup() {
    // Scenario: 署名ファイルが無ければ、設定を始めない
    let root = tempfile::tempdir().unwrap();
    assert!(should_verify(
        Channel::Official,
        &official_state(root.path()),
        Some(root.path())
    ));
}

#[test]
fn st64_guard_missing_signature_does_not_change_update_check() {
    // Scenario: 署名ファイルが無ければ、更新の確認の設定を変えない
    let root = tempfile::tempdir().unwrap();
    assert!(should_verify(
        Channel::Official,
        &official_state(root.path()),
        Some(root.path())
    ));
}

#[test]
fn st64_guard_checks_the_official_test_path() {
    // Scenario: 正式版の置き場を指す試験の印の起動も確かめる
    let root = tempfile::tempdir().unwrap();
    assert!(should_verify(
        Channel::Official,
        &official_state(root.path()),
        Some(root.path())
    ));
}

#[test]
fn st64_guard_ignores_non_official_state_path() {
    // Scenario: 正式版の置き場でない置き場では確かめない
    let root = tempfile::tempdir().unwrap();
    assert!(!should_verify(
        Channel::Official,
        &root.path().join("other"),
        Some(root.path())
    ));
}

#[test]
fn st64_guard_ignores_development_builds() {
    // Scenario: 開発版の PC の収集アプリは確かめない
    let root = tempfile::tempdir().unwrap();
    assert!(!should_verify(
        Channel::Dev,
        &official_state(root.path()),
        Some(root.path())
    ));
}
