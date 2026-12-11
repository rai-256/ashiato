use std::fs;

use tempfile::TempDir;

use crate::offsite::key::{self, OffsiteKey};

fn must<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{error:?}"),
    }
}

fn dirs() -> (TempDir, std::path::PathBuf, std::path::PathBuf) {
    let root = must(tempfile::tempdir());
    let state = root.path().join("state");
    let settings = root.path().join("settings");
    must(fs::create_dir_all(&settings));
    (root, state, settings)
}

// Scenario: 鍵は 32 文字で、紛れる文字を持たない
#[test]
fn st31_key_is_32_crockford_characters_without_confusables() {
    let key = OffsiteKey::generate();
    assert_eq!(key.as_str().len(), 32);
    assert!(key
        .as_str()
        .chars()
        .all(|character| "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(character)));
    assert_eq!(key, must(OffsiteKey::parse(key.as_str())));
}

#[test]
fn st31_key_handoff_is_imported_and_removed_after_matching_readback() {
    let (_root, state, settings) = dirs();
    let key = OffsiteKey::generate();
    let handoff = settings.join("offsite-key.handoff");
    must(fs::write(
        &handoff,
        format!("{}\n", key.as_str().to_lowercase()),
    ));

    let loaded = must(key::load_or_import(&state, &settings));

    assert_eq!(loaded, Some(key.clone()));
    assert!(!handoff.exists());
    assert_eq!(must(key::read_stored(&state)), Some(key.clone()));
    assert_eq!(
        must(fs::read_to_string(state.join("offsite/key.json"))),
        format!("{{\"fingerprint\":\"{}\"}}\n", key.fingerprint())
    );
}

#[test]
fn st31_key_handoff_replaces_an_existing_key_after_matching_readback() {
    let (_root, state, settings) = dirs();
    let handoff = settings.join("offsite-key.handoff");
    let key = OffsiteKey::generate();
    must(fs::write(&handoff, key.as_str()));

    must(key::write_stored_for_test(&state, &OffsiteKey::generate()));
    assert_eq!(must(key::load_or_import(&state, &settings)), Some(key));
    assert!(!handoff.exists());
    assert!(state.join("offsite/key.json").exists());
}

#[test]
fn st31_key_import_rejects_a_real_readback_mismatch() {
    let expected = OffsiteKey::generate();
    let readback = OffsiteKey::generate();
    let written = std::cell::Cell::new(false);
    let imported = key::import_handoff_with_for_test(
        &expected,
        || Ok(Some(readback.clone())),
        |_| {
            written.set(true);
            Ok(())
        },
    );
    assert!(!must(imported));
    assert!(written.get());
}

#[test]
fn st31_key_import_error_removes_an_old_fingerprint() {
    let (_root, state, settings) = dirs();
    must(fs::create_dir_all(state.join("offsite")));
    must(fs::write(state.join("offsite/key.json"), "old"));
    must(fs::create_dir(settings.join("offsite-key.handoff")));

    assert!(key::load_or_import(&state, &settings).is_err());
    assert!(!state.join("offsite/key.json").exists());
}

#[test]
fn st31_key_parser_accepts_case_and_separators_but_rejects_confusables() {
    let key = must(OffsiteKey::parse("0123-4567 89ab-cdef ghjk-mnpq rstv-wxyz"));
    assert_eq!(key.as_str(), "0123456789ABCDEFGHJKMNPQRSTVWXYZ");
    assert!(OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYI").is_err());
}
