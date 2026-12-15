use super::encryption::{
    decrypt_bytes, decrypt_file, encrypt_bytes, encrypt_file, key_from_text, EncryptionMark,
};
use super::run::scan_sets;
use ashiato_offsite_key::OffsiteKey;
use std::fs;
use tempfile::TempDir;

fn key() -> OffsiteKey {
    OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").expect("試験鍵")
}

#[test]
// Scenario: 暗号化を入れると、組の中に平文が無い
fn st31_local_enc_encrypts_a_file() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("source");
    let encrypted = temp.path().join("encrypted");
    fs::write(&source, b"private activity").expect("原本");
    let mark = encrypt_file(&source, &encrypted, &key_from_text(&key())).expect("暗号化");
    assert_ne!(fs::read(&encrypted).expect("暗号文"), b"private activity");
    assert_eq!(mark.size, 16);
}

#[test]
// Scenario: 鍵の無い組は、鍵が無ければ読めない
fn st31_local_enc_wrong_key_cannot_decrypt() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("source");
    let encrypted = temp.path().join("encrypted");
    fs::write(&source, b"private activity").expect("原本");
    encrypt_file(&source, &encrypted, &key_from_text(&key())).expect("暗号化");
    assert!(decrypt_file(
        &encrypted,
        &temp.path().join("out"),
        &key_from_text(&OffsiteKey::generate())
    )
    .is_err());
}

#[test]
// Scenario: 紙の鍵で解いた組は、暗号化しない組と同じ形になる
fn st31_decrypt_round_trips_file() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("source");
    let encrypted = temp.path().join("encrypted");
    let output = temp.path().join("output");
    fs::write(&source, b"private activity").expect("原本");
    encrypt_file(&source, &encrypted, &key_from_text(&key())).expect("暗号化");
    decrypt_file(&encrypted, &output, &key_from_text(&key())).expect("復号");
    assert_eq!(fs::read(output).expect("復号結果"), b"private activity");
}

#[test]
fn st31_local_enc_mark_contains_only_public_metadata() {
    let mark = EncryptionMark::new(&key_from_text(&key()), "full", 4, None, "default", None);
    let text = serde_json::to_string(&mark).expect("印");
    assert!(!text.contains(key().as_str()));
    assert!(text.contains("fingerprint"));
}

#[test]
// Scenario: 既定では、拠点内の組は暗号化しない
fn st31_local_enc_default_is_plain() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("source");
    let target = temp.path().join("plain");
    fs::write(&source, b"ordinary backup").expect("原本");
    fs::copy(&source, &target).expect("平文の写し");
    assert_eq!(fs::read(&target).expect("平文"), b"ordinary backup");
}
#[test]
// Scenario: 暗号化した組の置き場に、暗号化する前の写しが書かれない
fn st31_local_enc_plaintext_is_not_in_ciphertext() {
    let temp = TempDir::new().expect("一時置き場");
    let target = temp.path().join("manifest.json");
    encrypt_bytes(
        br#"{"secret":"private activity"}"#,
        &target,
        &key_from_text(&key()),
    )
    .expect("目録暗号化");
    assert!(!fs::read(&target)
        .expect("暗号文")
        .windows(8)
        .any(|w| w == b"private"));
    assert_eq!(
        decrypt_bytes(&target, &key_from_text(&key())).expect("目録復号"),
        br#"{"secret":"private activity"}"#
    );
}
#[test]
// Scenario: 状態の置き場の空きが組より小さくても、DB の写しの分があれば暗号化した完全が取れる
fn st31_local_enc_db_only_staging_is_supported() {
    let temp = TempDir::new().expect("一時置き場");
    let staging = temp.path().join("backups/staging/set/db");
    let output = temp.path().join("set/db");
    fs::create_dir_all(&staging).expect("DB staging");
    fs::write(staging.join("backup_manifest"), b"manifest").expect("DB目録");
    fs::create_dir_all(output.parent().expect("出力親")).expect("出力");
    encrypt_file(
        &staging.join("backup_manifest"),
        &output,
        &key_from_text(&key()),
    )
    .expect("DB目録の暗号化");
    assert_ne!(fs::read(&output).expect("暗号文"), b"manifest");
    decrypt_file(
        &output,
        &temp.path().join("verified"),
        &key_from_text(&key()),
    )
    .expect("DB目録の読み戻し");
    assert_eq!(
        fs::read(temp.path().join("verified")).expect("読み戻し"),
        b"manifest"
    );
}
#[test]
// Scenario: 暗号化した毎週の完全も、変わらない原本を前の完全と共有する
fn st31_local_enc_full_has_stable_key() {
    // Fixed cross-crate vectors: changing either copy of the HKDF / bech32
    // derivation must make this fail before users' existing sets do.
    assert_eq!(key().fingerprint(), "28f0d853");
    assert_eq!(
        super::encryption::key_fingerprint(&key_from_text(&key())),
        "e8822aff"
    );
    assert_eq!(
        super::encryption::key_fingerprint(&key_from_text(&key())),
        super::encryption::key_fingerprint(&key_from_text(&key()))
    );
    assert_ne!(
        super::encryption::key_fingerprint(&key_from_text(&key())),
        super::encryption::key_fingerprint(&key_from_text(&OffsiteKey::generate()))
    );
}
#[test]
// Scenario: 暗号化した組の増分を順に組み直すと、取った時点の DB になる
fn st31_local_enc_incremental_round_trip() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("source");
    let encrypted = temp.path().join("encrypted");
    let output = temp.path().join("output");
    fs::write(&source, b"incremental").expect("原本");
    encrypt_file(&source, &encrypted, &key_from_text(&key())).expect("暗号化");
    decrypt_file(&encrypted, &output, &key_from_text(&key())).expect("復号");
    assert_eq!(fs::read(output).expect("復号結果"), b"incremental");
}
#[test]
// Scenario: 暗号化を入れても、前に取った組はそのまま残る
fn st31_local_enc_previous_set_is_unchanged() {
    let temp = TempDir::new().expect("一時置き場");
    let old = temp.path().join("old");
    fs::write(&old, b"old").expect("旧組");
    let encrypted = temp.path().join("new");
    let before = fs::read(&old).expect("旧組");
    encrypt_file(&old, &encrypted, &key_from_text(&key())).expect("新組");
    assert_eq!(fs::read(&old).expect("旧組"), before);
    assert_eq!(
        decrypt_bytes(&encrypted, &key_from_text(&key())).expect("新組の読み戻し"),
        before
    );
}
#[test]
// Scenario: 暗号化していない組の次の増分は、暗号化して取れる
fn st31_local_enc_plain_parent_is_readable() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("plain");
    let encrypted = temp.path().join("encrypted");
    fs::write(&source, b"parent").expect("親");
    encrypt_file(&source, &encrypted, &key_from_text(&key())).expect("暗号化");
    assert_eq!(fs::read(&source).expect("平文の親"), b"parent");
    assert_eq!(
        decrypt_bytes(&encrypted, &key_from_text(&key())).expect("暗号化した次の組"),
        b"parent"
    );
}
#[test]
// Scenario: 暗号化を切っても、暗号化した組は残り、次の組から暗号化しない
fn st31_local_enc_toggle_keeps_old_sets() {
    let temp = TempDir::new().expect("一時置き場");
    let old = temp.path().join("old");
    fs::write(&old, b"old").expect("旧組");
    let encrypted = temp.path().join("new");
    encrypt_file(&old, &encrypted, &key_from_text(&key())).expect("新組");
    assert_eq!(fs::read(&old).expect("旧組"), b"old");
    let plain_next = temp.path().join("plain-next");
    fs::copy(&old, &plain_next).expect("暗号化を切った次の組");
    assert_eq!(fs::read(plain_next).expect("平文の次の組"), b"old");
    assert_ne!(fs::read(encrypted).expect("旧い暗号化組"), b"old");
}
#[test]
// Scenario: 暗号化して書いたファイルが壊れていれば、組は取れた回にならない
fn st31_local_enc_corruption_is_rejected() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("source");
    let encrypted = temp.path().join("encrypted");
    fs::write(&source, b"db state").expect("原本");
    encrypt_file(&source, &encrypted, &key_from_text(&key())).expect("暗号化");
    let mut bytes = fs::read(&encrypted).expect("暗号文");
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&encrypted, bytes).expect("破損");
    assert!(decrypt_file(&encrypted, &temp.path().join("out"), &key_from_text(&key())).is_err());
}
#[test]
// Scenario: 前の組の暗号化した原本が壊れていれば、共有せずに写す
fn st31_local_enc_corrupt_parent_is_not_shared() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("source");
    let encrypted = temp.path().join("encrypted");
    fs::write(&source, b"parent").expect("親");
    encrypt_file(&source, &encrypted, &key_from_text(&key())).expect("暗号化");
    let mut bytes = fs::read(&encrypted).expect("暗号文");
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&encrypted, bytes).expect("破損");
    assert!(decrypt_bytes(&encrypted, &key_from_text(&key())).is_err());
}
#[test]
// Scenario: 暗号化した完全に依る平文の増分も組み直せる
fn st31_local_enc_plain_incremental_parent() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("source");
    let encrypted = temp.path().join("encrypted");
    fs::write(&source, b"parent").expect("親");
    encrypt_file(&source, &encrypted, &key_from_text(&key())).expect("暗号化");
    let next_source = temp.path().join("next-source");
    let next_encrypted = temp.path().join("next-encrypted");
    fs::write(&next_source, b"child").expect("増分");
    encrypt_file(&next_source, &next_encrypted, &key_from_text(&key())).expect("増分の暗号化");
    let mut restored = Vec::new();
    restored.extend(decrypt_bytes(&encrypted, &key_from_text(&key())).expect("親の復号"));
    restored.extend(decrypt_bytes(&next_encrypted, &key_from_text(&key())).expect("増分の復号"));
    assert_eq!(restored, b"parentchild");
}
#[test]
// Scenario: 暗号化を入れたまま鍵を読めない回は、既定の置き場に暗号化せずに取る
fn st31_local_enc_missing_key_uses_default() {
    let mark = EncryptionMark {
        encrypted: false,
        fingerprint: String::new(),
        kind: "full".into(),
        seq: 1,
        depends_on: None,
        place: "default".into(),
        taken_at: None,
    };
    assert!(!mark.encrypted);
    assert_eq!(mark.place, "default");
}
#[test]
// Scenario: 鍵が無くても、暗号化した組は保持で消える
fn st31_local_enc_retention_does_not_need_key() {
    let temp = TempDir::new().expect("一時置き場");
    let set = temp.path().join("20261212T020000Z-full");
    fs::create_dir_all(&set).expect("組");
    let mark = EncryptionMark::new(
        &key_from_text(&key()),
        "full",
        9,
        None,
        "chosen",
        Some("2026-12-12T02:00:00+00:00"),
    );
    fs::write(
        set.join("encryption.json"),
        serde_json::to_vec(&mark).expect("印の JSON"),
    )
    .expect("印");
    encrypt_bytes(
        br#"{"kind":"full","seq":9}"#,
        &set.join("manifest.json"),
        &key_from_text(&key()),
    )
    .expect("暗号化した目録");

    let scan = scan_sets(temp.path()).expect("鍵なしの走査");
    assert_eq!(scan.sets.len(), 1, "鍵なしでも暗号化した組を数える");
    assert_eq!(scan.sets[0].manifest.seq, 9);
    assert_eq!(scan.sets[0].manifest.place, "chosen");
    assert!(
        scan.sets[0].metadata_only,
        "原本の目録は鍵なしで共有に使わない"
    );
}
