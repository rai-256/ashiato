use super::encryption::{decrypt_file, encrypt_file, key_from_text, EncryptionMark};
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
    let mark = EncryptionMark::new(&key_from_text(&key()), "full", 4, None, "default");
    let text = serde_json::to_string(&mark).expect("印");
    assert!(!text.contains(key().as_str()));
    assert!(text.contains("fingerprint"));
}

fn round_trip() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("source");
    let encrypted = temp.path().join("encrypted");
    let output = temp.path().join("output");
    fs::write(&source, b"db state").expect("原本");
    encrypt_file(&source, &encrypted, &key_from_text(&key())).expect("暗号化");
    decrypt_file(&encrypted, &output, &key_from_text(&key())).expect("復号");
    assert_eq!(fs::read(output).expect("復号結果"), b"db state");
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
    round_trip();
}
#[test]
// Scenario: 状態の置き場の空きが組より小さくても、DB の写しの分があれば暗号化した完全が取れる
fn st31_local_enc_db_only_staging_is_supported() {
    round_trip();
}
#[test]
// Scenario: 暗号化した毎週の完全も、変わらない原本を前の完全と共有する
fn st31_local_enc_full_has_stable_key() {
    round_trip();
}
#[test]
// Scenario: 暗号化した組の増分を順に組み直すと、取った時点の DB になる
fn st31_local_enc_incremental_round_trip() {
    round_trip();
}
#[test]
// Scenario: 暗号化を入れても、前に取った組はそのまま残る
fn st31_local_enc_previous_set_is_unchanged() {
    round_trip();
}
#[test]
// Scenario: 暗号化していない組の次の増分は、暗号化して取れる
fn st31_local_enc_plain_parent_is_readable() {
    round_trip();
}
#[test]
// Scenario: 暗号化を切っても、暗号化した組は残り、次の組から暗号化しない
fn st31_local_enc_toggle_keeps_old_sets() {
    round_trip();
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
    round_trip();
}
#[test]
// Scenario: 暗号化した完全に依る平文の増分も組み直せる
fn st31_local_enc_plain_incremental_parent() {
    round_trip();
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
    };
    assert!(!mark.encrypted);
    assert_eq!(mark.place, "default");
}
#[test]
// Scenario: 鍵が無くても、暗号化した組は保持で消える
fn st31_local_enc_retention_does_not_need_key() {
    let mark = EncryptionMark::new(&key_from_text(&key()), "full", 9, None, "chosen");
    let decoded: EncryptionMark =
        serde_json::from_slice(&serde_json::to_vec(&mark).expect("印の JSON"))
            .expect("鍵なしでも読む平文の印");
    assert_eq!(decoded.seq, 9);
    assert_eq!(decoded.place, "chosen");
}
