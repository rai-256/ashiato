use std::path::Path;

use super::backup::place::{
    classify_contents, format_drive, is_drive_value, retained_after_prune, same_acl,
};

#[test]
fn ch45_place_accepts_one_drive_letter() {
    assert!(is_drive_value("E:"));
    assert!(is_drive_value("c:"));
}

#[test]
fn ch45_place_rejects_folder_unc_and_two_letters() {
    for value in [r"E:\keep", r"\\nas\keep", "EF:"] {
        assert!(!is_drive_value(value), "{value}");
    }
}

#[test]
fn ch45_place_same_acl_ignores_order() {
    // Scenario: 前に選んでいた置き場を選び直すと、印は新しくなり、前の組は残る
    assert!(same_acl(
        "D:P(A;OICI;0x1;;;S-1-1)(A;OICI;0x2;;;S-1-2)",
        "D:P(A;OICI;0x2;;;S-1-2)(A;OICI;0x1;;;S-1-1)"
    ));
}

#[test]
fn ch45_place_same_acl_requires_protected_dacl() {
    // Scenario: 権限の読み返しが食い違えば、作ったフォルダを消して断る
    assert!(!same_acl(
        "D:(A;OICI;0x1;;;S-1-1)",
        "D:P(A;OICI;0x1;;;S-1-1)"
    ));
    assert!(!same_acl("", ""));
}

#[test]
fn ch45_place_same_acl_rejects_different_entries() {
    assert!(!same_acl(
        "D:P(A;OICI;0x1;;;S-1-1)",
        "D:P(A;OICI;0x2;;;S-1-1)"
    ));
}

#[test]
fn ch45_place_empty_contents_are_accepted() {
    assert!(classify_contents(true, false).is_ok());
}

#[test]
fn ch45_place_marked_contents_are_accepted_when_existing() {
    // Scenario: 既定の置き場に戻すと、設定から選んだ置き場が外れ、前の組は残る
    assert!(classify_contents(false, true).is_ok());
}

#[test]
fn ch45_place_unmarked_contents_are_rejected() {
    // Scenario: 印の無い中身がある置き場は選ばない
    assert_eq!(classify_contents(false, false), Err("not_empty"));
}

#[test]
fn ch45_place_drive_is_displayed_with_filesystem_space_and_kind() {
    // Scenario: インストーラで選んだフォルダは、画面にそのまま出る
    assert_eq!(
        format_drive("E:", "NTFS", 20, 100, "external"),
        "E:（NTFS・空き 20 GB / 100 GB・外付け）"
    );
}

#[test]
fn ch45_place_retained_prune_keeps_unreadable_copy() {
    // Scenario: インストーラで置き場を変えても、前の置き場が出る
    let entries = vec![("/old".to_owned(), Ok(0)), ("/live".to_owned(), Ok(2))];
    assert_eq!(
        retained_after_prune(entries),
        vec![("/live".to_owned(), Some(2))]
    );
}

#[test]
fn ch45_place_retained_prune_keeps_copy_when_count_cannot_be_read() {
    // Scenario: インストーラで送り先を変えても、元の保管庫が出る
    let entries = vec![("/old".to_owned(), Err(()))];
    assert_eq!(
        retained_after_prune(entries),
        vec![("/old".to_owned(), None)]
    );
}

#[test]
fn ch45_place_folder_path_is_not_a_drive_value() {
    // Scenario: ドライブの文字でない置き場の値は受けない
    assert!(!is_drive_value(
        Path::new("E:\\keep").to_string_lossy().as_ref()
    ));
}

#[test]
fn ch45_place_same_acl_strips_inherited_marker_before_comparing() {
    assert!(same_acl("D:P(A;ID;0x1;;;S-1-1)", "D:P(A;;0x1;;;S-1-1)"));
}
