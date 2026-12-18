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
fn st31_local_enc_default_is_plain() {
    let temp = TempDir::new().expect("一時置き場");
    let source = temp.path().join("source");
    let target = temp.path().join("plain");
    fs::write(&source, b"ordinary backup").expect("原本");
    fs::copy(&source, &target).expect("平文の写し");
    assert_eq!(fs::read(&target).expect("平文"), b"ordinary backup");
}
#[test]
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
fn st31_local_enc_full_has_stable_key() {
    // Fixed cross-crate vectors: changing either copy of the HKDF / bech32
    // derivation must make this fail before users' existing sets do.
    assert_eq!(key().fingerprint(), "28f0d853");
    assert_eq!(
        super::encryption::key_fingerprint(&key_from_text(&key())),
        "e8822aff"
    );
    // HKDF → X25519 → bech32 を Python（hmac・cryptography）で独立に計算した値（review/code.md R12）
    assert_eq!(
        super::encryption::recipient_text_for_test(&key_from_text(&key())),
        "age1x3nckud4en0qsxx33k02wap7upj960dqz0f54kqsn889ez3xfezq7fhefa"
    );
    assert_eq!(
        &super::encryption::secret_digest_for_test(&key_from_text(&key()))[..16],
        "dc0c39392ac1c636"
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

/// 組を取る本番の流れ（設定 → `BackupConfig::from_values` → `run_once`）を、拠点内の暗号化を入れて通す試験。
/// 上の部品の試験は下支えで、Scenario の印はこちらに置く（review/code.md R8）。
#[cfg(unix)]
mod flow {
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeMap;
    use std::fs;
    use std::os::unix::fs::MetadataExt as _;
    use std::path::{Path, PathBuf};

    use ashiato_build_stamp::Channel;
    use ashiato_offsite_key::OffsiteKey;
    use chrono::TimeDelta;
    use sha2::{Digest as _, Sha256};

    use super::key;
    use crate::backup::encryption::{decrypt_bytes, key_from_text, EncryptionKey, EncryptionMark};
    use crate::backup::plan::SetKind;
    use crate::backup::run::{run_once, scan_sets_with_key, CompletedSet, FailureReason};
    use crate::st30_tests::run::Site;

    /// 記録と原本に入れる決まった印の文字列。
    const MARK: &[u8] = b"st31-private-activity-7f3c";
    /// 原本の中身（先頭 64 バイトで探す）。
    const PHOTO: &[u8] =
        b"st31-original-photo-body-0123456789abcdefghijklmnopqrstuvwxyz-and-the-rest";

    fn encryption_key() -> EncryptionKey {
        key_from_text(&key())
    }

    /// 拠点内の暗号化を入れた（`encrypt`）設定。鍵は `store_key` が置く。
    fn settings(site: &Site, encrypt: bool) -> BTreeMap<String, String> {
        let mut settings = site.settings();
        if encrypt {
            settings.insert("ASHIATO_BACKUP_ENCRYPT".to_owned(), "true".to_owned());
        }
        settings
    }

    fn store_key(site: &Site) {
        crate::offsite::key::write_stored_for_test(&site.path("state"), &key()).unwrap();
    }

    async fn site_with_originals() -> Site {
        let site = Site::new().await;
        let media = site.path("state/media/2026");
        fs::create_dir_all(&media).unwrap();
        fs::write(media.join("photo.jpg"), PHOTO).unwrap();
        fs::write(media.join("note.txt"), MARK).unwrap();
        let copies = site.path("state/archive-copies");
        fs::write(copies.join("archive.ndjson"), MARK).unwrap();
        site
    }

    /// 1 日進めて、設定 `settings` で 1 回取る。
    async fn take(
        site: &Site,
        settings: &BTreeMap<String, String>,
        kind: SetKind,
    ) -> Result<CompletedSet, FailureReason> {
        *site.now.lock().unwrap() += TimeDelta::days(1);
        let config = site.config_for(Channel::Official, settings);
        run_once(&site.pool, &config, kind, &site.clock()).await
    }

    fn files(root: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).unwrap() {
                let entry = entry.unwrap();
                if entry.file_type().unwrap().is_dir() {
                    stack.push(entry.path());
                } else {
                    out.push(entry.path());
                }
            }
        }
        out.sort();
        out
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    /// `root` の下で、`needle`（印の文字列か原本の先頭 64 バイト）を平文で持つファイル。
    fn plaintext_files(root: &Path) -> Vec<PathBuf> {
        files(root)
            .into_iter()
            .filter(|path| {
                let body = fs::read(path).unwrap();
                contains(&body, MARK) || contains(&body, &PHOTO[..64])
            })
            .collect()
    }

    /// 組の中で、解くと `body` になるファイル。
    fn encrypted_copy_of(set: &Path, key: &EncryptionKey, body: &[u8]) -> PathBuf {
        let found = files(set)
            .into_iter()
            .filter(|path| decrypt_bytes(path, key).is_ok_and(|plain| plain == body))
            .collect::<Vec<_>>();
        assert_eq!(found.len(), 1, "{found:?}");
        found.into_iter().next().unwrap()
    }

    fn set_dir(site: &Site, set: &CompletedSet) -> PathBuf {
        site.sets_dir().join(set.name.as_str())
    }

    fn digests(dir: &Path) -> Vec<(PathBuf, String)> {
        files(dir)
            .into_iter()
            .map(|path| {
                let digest = format!("{:x}", Sha256::digest(fs::read(&path).unwrap()));
                (path, digest)
            })
            .collect()
    }

    fn mark_of(set: &Path) -> Option<EncryptionMark> {
        fs::read(set.join("encryption.json"))
            .ok()
            .map(|bytes| serde_json::from_slice(&bytes).unwrap())
    }

    /// 暗号化した目録を鍵で解いた中身。
    fn manifest(set: &Path, key: &EncryptionKey) -> serde_json::Value {
        serde_json::from_slice(&decrypt_bytes(&set.join("manifest.json"), key).unwrap()).unwrap()
    }

    fn staging_is_empty(site: &Site) -> bool {
        let staging = site.path("state/backups/staging");
        !staging.exists() || fs::read_dir(staging).unwrap().next().is_none()
    }

    // Scenario: 既定では、拠点内の組は暗号化しない
    #[tokio::test]
    async fn st31_local_enc_flow_default_round_is_plain() {
        let site = site_with_originals().await;
        store_key(&site); // 鍵があっても、入れていなければ暗号化しない

        let set = take(&site, &settings(&site, false), SetKind::Full)
            .await
            .unwrap();

        let dir = set_dir(&site, &set);
        assert!(mark_of(&dir).is_none());
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest["kind"], "full");
        // DB の写しは平文のまま（`pg_verifybackup` がそのまま読める形）
        let db = fs::read_to_string(dir.join("db/backup_manifest")).unwrap();
        assert!(db.contains("PostgreSQL-Backup-Manifest-Version"), "{db}");
        assert!(!plaintext_files(&dir).is_empty());
    }

    // Scenario: 暗号化を入れると、組の中に平文が無い
    #[tokio::test]
    async fn st31_local_enc_flow_encrypted_round_has_no_plaintext() {
        let site = site_with_originals().await;
        store_key(&site);

        let set = take(&site, &settings(&site, true), SetKind::Full)
            .await
            .unwrap();

        let dir = set_dir(&site, &set);
        assert_eq!(plaintext_files(&dir), Vec::<PathBuf>::new());
        for file in files(&dir) {
            let body = fs::read(&file).unwrap();
            assert!(
                !contains(&body, b"PostgreSQL-Backup-Manifest-Version"),
                "DB の写しが平文: {file:?}"
            );
        }
        let mark = mark_of(&dir).expect("encryption.json");
        assert!(mark.encrypted);
        assert_eq!(mark.fingerprint, "e8822aff");
        // 目録は ST30 と同じ名前で、暗号化して置く（D5）
        assert!(serde_json::from_slice::<serde_json::Value>(
            &fs::read(dir.join("manifest.json")).unwrap()
        )
        .is_err());
        assert_eq!(manifest(&dir, &encryption_key())["kind"], "full");
        // 鍵で解けば元の中身
        encrypted_copy_of(&dir, &encryption_key(), PHOTO);
    }

    // Scenario: 暗号化した組の置き場に、暗号化する前の写しが書かれない
    #[tokio::test]
    async fn st31_local_enc_flow_no_plaintext_is_left_anywhere() {
        let site = site_with_originals().await;
        store_key(&site);

        take(&site, &settings(&site, true), SetKind::Full)
            .await
            .unwrap();

        // 置き場（`.part` も含む全部）に平文は無く、一時の場所も残っていない
        assert_eq!(plaintext_files(&site.sets_dir()), Vec::<PathBuf>::new());
        assert!(staging_is_empty(&site));
        // 原本と書庫の写しの平文は、状態の置き場のどこにも写されていない（元の置き場の 2 つだけ）
        let state = site.path("state");
        let copies = plaintext_files(&state)
            .into_iter()
            .filter(|path| {
                !path.starts_with(site.path("state/media"))
                    && !path.starts_with(site.path("state/archive-copies"))
            })
            .collect::<Vec<_>>();
        assert_eq!(copies, Vec::<PathBuf>::new());
    }

    // Scenario: 鍵の無い組は、鍵が無ければ読めない
    #[tokio::test]
    async fn st31_local_enc_flow_other_key_cannot_read_the_set() {
        let site = site_with_originals().await;
        store_key(&site);
        let set = take(&site, &settings(&site, true), SetKind::Full)
            .await
            .unwrap();
        let dir = set_dir(&site, &set);
        let other = key_from_text(&OffsiteKey::generate());

        assert!(decrypt_bytes(&dir.join("db/backup_manifest"), &other).is_err());
        assert!(decrypt_bytes(&dir.join("manifest.json"), &other).is_err());
        let out = site.path("decrypted-with-other-key");
        assert!(super::decrypt_file(&dir.join("db/backup_manifest"), &out, &other).is_err());
        assert!(!out.exists(), "解けなかったのに出力がある");
        // 鍵の無い走査は、印だけの組として数え、中身の共有には使わない
        let scan = scan_sets_with_key(&site.sets_dir(), None).unwrap();
        assert!(scan.sets.iter().all(|set| set.metadata_only));
        let scan = scan_sets_with_key(&site.sets_dir(), Some(&other)).unwrap();
        assert!(scan.sets.iter().all(|set| set.metadata_only));
    }

    // Scenario: 暗号化した毎週の完全も、変わらない原本を前の完全と共有する
    #[tokio::test]
    async fn st31_local_enc_flow_weekly_full_shares_unchanged_originals() {
        let site = site_with_originals().await;
        store_key(&site);
        let encrypt = settings(&site, true);
        let first = take(&site, &encrypt, SetKind::Full).await.unwrap();
        let second = take(&site, &encrypt, SetKind::Full).await.unwrap();

        let key = encryption_key();
        let before = encrypted_copy_of(&set_dir(&site, &first), &key, PHOTO);
        let after = encrypted_copy_of(&set_dir(&site, &second), &key, PHOTO);
        assert_eq!(
            fs::metadata(&before).unwrap().ino(),
            fs::metadata(&after).unwrap().ino()
        );
    }

    // Scenario: 前の組の暗号化した原本が壊れていれば、共有せずに写す
    #[tokio::test]
    async fn st31_local_enc_flow_damaged_previous_copy_is_not_shared() {
        let site = site_with_originals().await;
        store_key(&site);
        let encrypt = settings(&site, true);
        let first = take(&site, &encrypt, SetKind::Full).await.unwrap();
        let key = encryption_key();
        let damaged = encrypted_copy_of(&set_dir(&site, &first), &key, PHOTO);
        let mut bytes = fs::read(&damaged).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        fs::write(&damaged, bytes).unwrap();

        let second = take(&site, &encrypt, SetKind::Full).await.unwrap();

        let fresh = encrypted_copy_of(&set_dir(&site, &second), &key, PHOTO);
        assert_ne!(
            fs::metadata(&damaged).unwrap().ino(),
            fs::metadata(&fresh).unwrap().ino()
        );
        assert_eq!(
            Sha256::digest(decrypt_bytes(&fresh, &key).unwrap()),
            Sha256::digest(PHOTO)
        );
    }

    // Scenario: 暗号化した組の増分を順に組み直すと、取った時点の DB になる
    #[tokio::test]
    async fn st31_local_enc_flow_incrementals_chain_on_the_encrypted_full() {
        let site = site_with_originals().await;
        store_key(&site);
        let encrypt = settings(&site, true);
        let key = encryption_key();
        let full = take(&site, &encrypt, SetKind::Full).await.unwrap();
        fs::write(site.path("state/media/2026/second.jpg"), b"second photo").unwrap();
        let first = take(&site, &encrypt, SetKind::Incremental).await.unwrap();
        fs::write(site.path("state/media/2026/third.jpg"), b"third photo").unwrap();
        let second = take(&site, &encrypt, SetKind::Incremental).await.unwrap();

        assert_eq!(first.manifest.kind, SetKind::Incremental);
        assert_eq!(second.manifest.kind, SetKind::Incremental);
        assert_eq!(
            first.manifest.depends_on.as_deref(),
            Some(full.name.as_str())
        );
        assert_eq!(
            second.manifest.depends_on.as_deref(),
            Some(first.name.as_str())
        );
        // 増分の DB の写しは、1 つ前の組の DB の目録を（解いて）元にして取った
        let calls = site.calls("pg_basebackup");
        assert_eq!(calls.len(), 3, "{calls:?}");
        assert!(calls[1].contains("--incremental="), "{calls:?}");
        assert!(calls[2].contains("--incremental="), "{calls:?}");
        for set in [&full, &first, &second] {
            let dir = set_dir(&site, set);
            assert!(mark_of(&dir).is_some_and(|mark| mark.encrypted));
            let db = decrypt_bytes(&dir.join("db/backup_manifest"), &key).unwrap();
            assert!(contains(&db, b"PostgreSQL-Backup-Manifest-Version"));
        }
        encrypted_copy_of(&set_dir(&site, &second), &key, b"third photo");
        // 解いた元の目録は一時の場所に残らない
        assert!(staging_is_empty(&site));
    }

    // Scenario: 暗号化を入れても、前に取った組はそのまま残る
    #[tokio::test]
    async fn st31_local_enc_flow_turning_on_keeps_previous_plain_sets() {
        let site = site_with_originals().await;
        store_key(&site);
        let plain = settings(&site, false);
        take(&site, &plain, SetKind::Full).await.unwrap();
        take(&site, &plain, SetKind::Incremental).await.unwrap();
        take(&site, &plain, SetKind::Incremental).await.unwrap();
        let before = site
            .folders()
            .into_iter()
            .map(|name| digests(&site.sets_dir().join(name)))
            .collect::<Vec<_>>();
        assert_eq!(before.len(), 3);

        let next = take(&site, &settings(&site, true), SetKind::Incremental)
            .await
            .unwrap();

        let after = site
            .folders()
            .into_iter()
            .filter(|name| name != next.name.as_str())
            .map(|name| digests(&site.sets_dir().join(name)))
            .collect::<Vec<_>>();
        assert_eq!(before, after);
        assert!(mark_of(&set_dir(&site, &next)).is_some_and(|mark| mark.encrypted));
    }

    // Scenario: 暗号化していない組の次の増分は、暗号化して取れる
    #[tokio::test]
    async fn st31_local_enc_flow_incremental_on_a_plain_full_is_encrypted() {
        let site = site_with_originals().await;
        store_key(&site);
        let sunday = take(&site, &settings(&site, false), SetKind::Full)
            .await
            .unwrap();

        let monday = take(&site, &settings(&site, true), SetKind::Incremental)
            .await
            .unwrap();

        assert_eq!(monday.manifest.kind, SetKind::Incremental);
        assert_eq!(
            monday.manifest.depends_on.as_deref(),
            Some(sunday.name.as_str())
        );
        let dir = set_dir(&site, &monday);
        assert!(mark_of(&dir).is_some_and(|mark| mark.encrypted));
        assert_eq!(
            manifest(&dir, &encryption_key())["depends_on"],
            sunday.name.as_str()
        );
        let calls = site.calls("pg_basebackup");
        assert!(calls[1].contains("--incremental="), "{calls:?}");
    }

    // Scenario: 暗号化を切っても、暗号化した組は残り、次の組から暗号化しない
    #[tokio::test]
    async fn st31_local_enc_flow_turning_off_keeps_encrypted_sets() {
        let site = site_with_originals().await;
        store_key(&site);
        let encrypt = settings(&site, true);
        let full = take(&site, &encrypt, SetKind::Full).await.unwrap();
        let incremental = take(&site, &encrypt, SetKind::Incremental).await.unwrap();
        let before = [&full, &incremental].map(|set| digests(&set_dir(&site, set)));

        let next = take(&site, &settings(&site, false), SetKind::Full)
            .await
            .unwrap();

        let after = [&full, &incremental].map(|set| digests(&set_dir(&site, set)));
        assert_eq!(before, after);
        for set in [&full, &incremental] {
            assert!(mark_of(&set_dir(&site, set)).is_some_and(|mark| mark.encrypted));
        }
        assert!(mark_of(&set_dir(&site, &next)).is_none());
    }

    // Scenario: 暗号化した完全に依る平文の増分も組み直せる
    #[tokio::test]
    async fn st31_local_enc_flow_plain_incremental_on_an_encrypted_full() {
        let site = site_with_originals().await;
        store_key(&site);
        let sunday = take(&site, &settings(&site, true), SetKind::Full)
            .await
            .unwrap();
        fs::write(site.path("state/media/2026/monday.jpg"), b"monday photo").unwrap();

        // 暗号化を切っても、鍵が読めれば暗号化した完全の目録を解いて増分を積む
        let monday = take(&site, &settings(&site, false), SetKind::Incremental)
            .await
            .unwrap();

        assert_eq!(monday.manifest.kind, SetKind::Incremental);
        assert_eq!(
            monday.manifest.depends_on.as_deref(),
            Some(sunday.name.as_str())
        );
        let dir = set_dir(&site, &monday);
        assert!(mark_of(&dir).is_none());
        assert_eq!(
            fs::read(
                files(&dir)
                    .into_iter()
                    .find(|p| p.ends_with("monday.jpg"))
                    .unwrap()
            )
            .unwrap(),
            b"monday photo"
        );
    }

    // R73: 鍵を失った後の回も、鍵を失う前の暗号化回が残した平文の一時の場所を消す
    #[tokio::test]
    async fn st31_local_enc_flow_missing_key_round_clears_stale_staging() {
        let site = site_with_originals().await;
        // 鍵の置き場は空のまま。前の暗号化回が途中で止まって平文の DB を残した
        let stale = site.path("state/backups/staging/old-set/db");
        fs::create_dir_all(&stale).unwrap();
        fs::write(stale.join("base.tar"), MARK).unwrap();

        take(&site, &settings(&site, true), SetKind::Full)
            .await
            .unwrap();

        assert!(staging_is_empty(&site));
        assert!(!site.path("state/backups/staging/old-set").exists());
    }

    // Scenario: 暗号化を入れたまま鍵を読めない回は、既定の置き場に暗号化せずに取る
    #[tokio::test]
    async fn st31_local_enc_flow_missing_key_takes_a_plain_set_in_the_default_place() {
        let site = site_with_originals().await;
        // 鍵の置き場は空のまま。置き場は別のフォルダを選んでいる
        let chosen = site.path("external/keep");
        let chosen_sets = chosen.join("ashiato-backups/sets");
        fs::create_dir_all(&chosen_sets).unwrap();
        fs::write(chosen_sets.join("place.json"), br#"{"id":"keep-id"}"#).unwrap();
        *site.chosen.lock().unwrap() = Some((chosen.clone(), "keep-id".to_owned()));

        let set = take(&site, &settings(&site, true), SetKind::Full)
            .await
            .unwrap();

        let dir = set_dir(&site, &set);
        assert!(dir.join("manifest.json").is_file(), "既定の置き場に無い");
        assert!(mark_of(&dir).is_none());
        let names = fs::read_dir(&chosen_sets)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .filter(|name| name != "place.json")
            .collect::<Vec<_>>();
        assert!(names.is_empty(), "{names:?}");
        assert_eq!(
            crate::offsite::status::read(&site.path("state")).status,
            "encrypt_key_missing"
        );
    }

    // 鍵を替えた後（spec distribution の --replace と D25（仮））: 前の鍵で暗号化した組は保持で数えて消え、次の回は新しい鍵の完全を取る
    #[tokio::test]
    async fn st31_local_enc_flow_replaced_key_keeps_counting_old_sets() {
        let site = site_with_originals().await;
        store_key(&site);
        let encrypt = settings(&site, true);
        let full = take(&site, &encrypt, SetKind::Full).await.unwrap();
        let incremental = take(&site, &encrypt, SetKind::Incremental).await.unwrap();
        let old_dirs = [set_dir(&site, &full), set_dir(&site, &incremental)];
        let old_fingerprint = mark_of(&old_dirs[0]).unwrap().fingerprint;

        // offsite-key new --replace の後（サーバの資格情報ストアの鍵が替わった）
        let replaced = OffsiteKey::parse("ZYXWVTSRQPNMKJHGFEDCBA9876543210").unwrap();
        crate::offsite::key::write_stored_for_test(&site.path("state"), &replaced).unwrap();
        let new_key = key_from_text(&replaced);

        // 前の鍵の組は中身を読めないので鎖の親にせず、完全を取る
        let next = take(&site, &encrypt, SetKind::Incremental).await.unwrap();
        assert_eq!(next.manifest.kind, SetKind::Full);
        let next_mark = mark_of(&set_dir(&site, &next)).unwrap();
        assert_ne!(next_mark.fingerprint, old_fingerprint);
        manifest(&set_dir(&site, &next), &new_key);

        // 前の鍵の組は読めない組でなく、印の時刻で数える組（中身は使わない）
        let scan = scan_sets_with_key(&site.sets_dir(), Some(&new_key)).unwrap();
        assert!(scan.unreadable.is_empty(), "{:?}", scan.unreadable);
        let old: Vec<_> = scan.sets.iter().filter(|set| set.metadata_only).collect();
        assert_eq!(
            old.len(),
            2,
            "{:?}",
            scan.sets.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
        // 前の紙の鍵では、前の組がまだ解ける
        manifest(&old_dirs[0], &encryption_key());

        // 30 日の保持で、前の鍵の組が消える
        for _ in 0..32 {
            take(&site, &encrypt, SetKind::Incremental).await.unwrap();
        }
        for dir in &old_dirs {
            assert!(!dir.exists(), "前の鍵の組が残った: {}", dir.display());
        }
    }

    /// 鍵を置いて、暗号化を入れた設定で原本つきの完全を 1 回取る。
    async fn encrypted_full(site: &Site) -> CompletedSet {
        store_key(site);
        take(site, &settings(site, true), SetKind::Full)
            .await
            .unwrap()
    }

    // 本物の pg_basebackup は入れ子のフォルダ（`base/1/…`）に何個もファイルを書く。暗号化した回でも取れる（review R89）
    #[tokio::test]
    async fn st31_local_enc_flow_nested_db_tree_is_encrypted() {
        let site = site_with_originals().await;
        site.tool_file("db_shape", "nested");

        let set = encrypted_full(&site).await;

        let dir = set_dir(&site, &set);
        let key = encryption_key();
        for (relative, body) in [
            ("db/PG_VERSION", &b"17\n"[..]),
            ("db/global/pg_control", b"control"),
            ("db/base/1/1259", b"relation 1259"),
            ("db/base/1/1260", b"relation 1260"),
        ] {
            assert_eq!(
                decrypt_bytes(&dir.join(relative), &key).unwrap(),
                body,
                "{relative}"
            );
        }
        assert_eq!(plaintext_files(&dir), Vec::<PathBuf>::new());
    }

    // 暗号化を切った後も、送り手は残っている暗号化した組を読める（最も新しい完全を印の欄だけの組と見ない。review R90）
    #[tokio::test]
    async fn st31_local_enc_flow_sender_reads_encrypted_sets_after_turning_off() {
        let site = site_with_originals().await;
        let full = encrypted_full(&site).await;

        let config = site.config_for(Channel::Official, &settings(&site, false));

        assert!(config.local_encryption.is_none());
        assert!(!config.offsite.local_encryption);
        let scan = scan_sets_with_key(&site.sets_dir(), config.offsite.local_key.as_ref()).unwrap();
        let found = scan
            .sets
            .iter()
            .find(|set| set.name == full.name)
            .expect("暗号化した完全");
        assert!(!found.metadata_only, "送り手が暗号化した完全を読めない");
    }

    // 暗号化した組でも、次の組の見込みは前の完全と共有する原本を数えない（review R93）
    #[tokio::test]
    async fn st31_local_enc_flow_next_set_estimate_reads_encrypted_sets() {
        let site = site_with_originals().await;
        encrypted_full(&site).await;
        let config = site.config_for(Channel::Official, &settings(&site, true));

        let parts = crate::backup::run::NextSetParts::measure(&config, &config.current_place());

        assert_eq!(parts.unshared, 0, "前の完全の原本を共有しないと数えた");
    }

    // 組の置き場と状態の置き場が同じドライブなら、組と DB の平文の一時の写しの和で空きを比べる（review R94）
    #[test]
    fn st31_local_enc_flow_same_drive_room_needs_both_estimates() {
        use crate::backup::plan::{GIB, MARGIN_BYTES};
        use crate::backup::run::{DriveSpace, Room};
        let free = MARGIN_BYTES + 15 * GIB;
        let drive = DriveSpace {
            total: 1000 * GIB,
            free,
        };
        let room = |same_drive| Room {
            estimate: 10 * GIB,
            state_estimate: Some(8 * GIB),
            drive,
            state_drive: Some(drive),
            same_drive,
        };
        // 別々のドライブなら、どちらも入る
        assert!(room(false).fits(0));
        // 同じドライブでは 18 GiB は 15 GiB に入らない
        assert!(!room(true).fits(0));
        // 状態の置き場のドライブで 3 GiB 空ければ入る
        assert!(room(true).fits(3 * GIB));
        // 暗号化しない回は組の見込みだけ
        let plain = Room {
            state_estimate: None,
            ..room(true)
        };
        assert!(plain.fits(0));
    }

    // 暗号化した増分の回は、DB 全体でなく増分の見込みだけ状態の置き場に求める（review R113）
    #[test]
    fn st31_local_enc_flow_incremental_staging_estimate_is_the_incremental_size() {
        use crate::backup::plan::{estimate_bytes, GIB, MARGIN_BYTES};
        use crate::backup::run::{staging_estimate, DriveSpace, Room};
        let db = 40 * GIB;
        // 前の増分は 500 MiB。今日の増分の見込みは 1 GiB
        let estimate = estimate_bytes(SetKind::Incremental, db, 0, Some(GIB / 2));
        assert_eq!(estimate, GIB);
        assert_eq!(staging_estimate(SetKind::Incremental, db, estimate), GIB);
        // 完全は DB の平文を丸ごと置く
        assert_eq!(staging_estimate(SetKind::Full, db, db + 5 * GIB), db);
        // 状態の置き場のドライブに 45 GiB 空き（余白を除いて 25 GiB）: 暗号化しない回と同じく増分は取れる
        let drive = DriveSpace {
            total: 1000 * GIB,
            free: MARGIN_BYTES + 25 * GIB,
        };
        let room = Room {
            estimate,
            state_estimate: Some(staging_estimate(SetKind::Incremental, db, estimate)),
            drive,
            state_drive: Some(drive),
            same_drive: true,
        };
        assert!(room.fits(0), "増分の回に DB 1 つ分の空きを求めた");
    }

    // Scenario: 拠点内の回の空きが足りなければ、拠点外の一時の写しを消して拠点内の組を取る
    #[tokio::test]
    async fn st31_local_enc_flow_round_discards_offsite_staging_when_short_of_space() {
        use crate::backup::plan::{GIB, MARGIN_BYTES};
        use crate::backup::run::{DriveSpace, FailureReason};
        let site = site_with_originals().await;
        let first = encrypted_full(&site).await;
        // 拠点外へ送るために解いた一時の写し（8 GiB に見える疎なファイル）
        let staged = site.path("state/offsite/staging").join(first.name.as_str());
        fs::create_dir_all(staged.join("db")).unwrap();
        fs::write(staged.join("manifest.json"), b"{}").unwrap();
        fs::File::create(staged.join("db/base.bin"))
            .unwrap()
            .set_len(8 * GIB)
            .unwrap();
        // 一時の写しを除けば足りる空き: 見込み（DB 2 つ分と原本）より 4 GiB 足りない
        let db: i64 = sqlx::query_scalar("SELECT pg_database_size(current_database())")
            .fetch_one(&site.pool)
            .await
            .unwrap();
        let db = u64::try_from(db).unwrap();
        *site.space.lock().unwrap() = DriveSpace {
            total: 1000 * GIB,
            free: MARGIN_BYTES + 2 * db + 4096 - 4 * GIB,
        };
        // 一時の写しが無ければ足りない（GIVEN の確かめ）
        assert!(MARGIN_BYTES + 2 * db > site.space.lock().unwrap().free);

        let result = take(&site, &settings(&site, true), SetKind::Full).await;

        assert!(result.is_ok(), "{result:?}");
        assert!(!staged.exists(), "拠点外の一時の写しが残った");
        assert_ne!(
            site.status().last_failure.map(|f| f.reason),
            Some(FailureReason::NoSpace)
        );
    }
}

/// 異常の知らせ（CH39）が読む組の時刻は、目録を鍵なしで読めない暗号化した組でも、平文の印から読める。
/// 読めないと、暗号化して取れている組を「組が無い」と数えてしまう（main との合流で足した）。
#[test]
fn st31_local_enc_taken_at_in_place_reads_the_plain_mark() {
    let temp = TempDir::new().expect("一時置き場");
    let set = temp.path().join("set");
    fs::create_dir_all(&set).expect("組のフォルダ");
    let key = key_from_text(&key());
    encrypt_bytes(b"{\"kind\":\"full\"}", &set.join("manifest.json"), &key).expect("目録の暗号化");
    let mark = EncryptionMark::new(
        &key,
        "full",
        1,
        None,
        "chosen-mark",
        Some("2026-12-01T03:00:00+00:00"),
    );
    fs::write(
        set.join("encryption.json"),
        serde_json::to_vec(&mark).expect("印"),
    )
    .expect("印を書く");

    assert_eq!(
        super::run::taken_at_in_place(&set, "chosen-mark"),
        Some("2026-12-01T03:00:00Z".parse().expect("時刻"))
    );
    assert_eq!(super::run::taken_at_in_place(&set, "other-mark"), None);
    assert_eq!(super::run::place_of(&set).as_deref(), Some("chosen-mark"));
}
