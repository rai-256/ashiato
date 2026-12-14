#![allow(clippy::unwrap_used)]

use sha2::{Digest as _, Sha256};
use std::path::PathBuf;
use std::process::{Command, Output};

struct Rig {
    root: tempfile::TempDir,
    exe: PathBuf,
    state: PathBuf,
    signature: PathBuf,
    public_key: String,
}

impl Rig {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let exe = root.path().join("bin/ashiato-collector-windows.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::copy(env!("CARGO_BIN_EXE_ashiato-collector-windows"), &exe).unwrap();
        let key_dir = root.path().join("key");
        std::fs::create_dir_all(&key_dir).unwrap();
        let private = key_dir.join("label-test-key.pem");
        let public = key_dir.join("label-test-key.pub");
        assert!(Command::new("openssl")
            .args(["genpkey", "-algorithm", "Ed25519", "-out"])
            .arg(&private)
            .status()
            .unwrap()
            .success());
        assert!(Command::new("openssl")
            .args(["pkey", "-in"])
            .arg(&private)
            .args(["-pubout", "-out"])
            .arg(&public)
            .status()
            .unwrap()
            .success());
        let public_key = base64(&ashiato_build_stamp::read_ed25519_public_key(&public).unwrap());
        Self {
            state: root.path().join("official/ashiato/collector"),
            signature: exe.with_file_name(format!(
                "ashiato-label-{}-build.sig",
                env!("ASHIATO_VERSION")
            )),
            root,
            exe,
            public_key,
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.exe);
        command
            .args(args)
            .env("ASHIATO_CONFIG_FROM_ENV", "1")
            .env("ASHIATO_STATE_DIR", &self.state)
            .env("LOCALAPPDATA", self.root.path().join("official"))
            .env("ASHIATO_BASE_URL", "http://127.0.0.1:9")
            .env("ASHIATO_API_TOKEN", "test-token")
            .env("ASHIATO_USER_ID", "11111111-1111-1111-1111-111111111111")
            .env("ASHIATO_DEVICE_ID", "pc-st64")
            .env("ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY", &self.public_key)
            .env(
                "ASHIATO_COLLECTOR_TEST_TOAST_LOG",
                self.root.path().join("toast.log"),
            );
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn sign_current_executable(&self) {
        self.sign_current_executable_with(
            &self.root.path().join("key/label-test-key.pem"),
            &self.root.path().join("key/label-test-key.pub"),
        );
    }

    fn sign_current_executable_with(&self, private: &std::path::Path, public: &std::path::Path) {
        let digest = format!("{:x}", Sha256::digest(std::fs::read(&self.exe).unwrap()));
        let fingerprint = format!(
            "{:x}",
            Sha256::digest(ashiato_build_stamp::read_ed25519_public_key(public).unwrap())
        )[..16]
            .to_owned();
        let message = format!("ashiato-label 1\nnumber {}\ncommit {}\nsha256 {digest} ashiato-setup.exe\nsha256 {digest} ashiato-server.exe\nsha256 {digest} ashiato-updater.exe\nsha256 {digest} ashiato-collector-windows.exe\nkey {fingerprint}\n", env!("ASHIATO_VERSION"), "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let message_path = self.root.path().join("label-message");
        let raw_signature = self.root.path().join("label-signature");
        std::fs::write(&message_path, message.as_bytes()).unwrap();
        assert!(Command::new("openssl")
            .args(["pkeyutl", "-sign", "-rawin", "-inkey"])
            .arg(private)
            .args(["-in"])
            .arg(&message_path)
            .args(["-out"])
            .arg(&raw_signature)
            .status()
            .unwrap()
            .success());
        std::fs::write(
            &self.signature,
            format!(
                "{message}signature {}\n",
                base64(&std::fs::read(raw_signature).unwrap())
            ),
        )
        .unwrap();
    }
}

fn base64(bytes: &[u8]) -> String {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), bytes).unwrap();
    let output = Command::new("base64")
        .args(["-w", "0"])
        .arg(file.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

fn assert_guarded(out: &Output) {
    assert_eq!(out.status.code(), Some(1), "stdout={:?}", out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("kind=\"unlabeled_build\""), "{stderr}");
    assert!(stderr.contains(env!("ASHIATO_VERSION")), "{stderr}");
    assert!(stderr.contains(ashiato_collector_windows::label_guard::UNLABELED_MESSAGE));
}

#[test]
fn st64_guard_missing_signature_does_not_touch_outbox() {
    // Scenario: 置き場ができた後の起動でも、署名ファイルが無ければ収集を始めず、未送信に触れない
    let rig = Rig::new();
    let files = [
        ("outbox.jsonl", b"before-outbox\n".as_slice()),
        ("exclusions.json", b"before-exclusions".as_slice()),
        ("settings.json", b"before-settings".as_slice()),
    ];
    std::fs::create_dir_all(&rig.state).unwrap();
    for (name, bytes) in files {
        std::fs::write(rig.state.join(name), bytes).unwrap();
    }
    let out = rig.run(&["--scheduled"]);
    assert_guarded(&out);
    for (name, bytes) in files {
        assert_eq!(std::fs::read(rig.state.join(name)).unwrap(), bytes);
    }
    assert_eq!(
        std::fs::read_to_string(rig.state.join("collector.log"))
            .unwrap()
            .matches("unlabeled_build")
            .count(),
        1
    );
}

#[test]
fn st64_guard_rejects_mismatched_signature_on_official_server_pc() {
    // Scenario: 正式版のサーバのある PC でも、署名ファイルが合わなければ収集を始めない
    let rig = Rig::new();
    rig.sign_current_executable();
    let other_private = rig.root.path().join("key/other.pem");
    let other_public = rig.root.path().join("key/other.pub");
    assert!(Command::new("openssl")
        .args(["genpkey", "-algorithm", "Ed25519", "-out"])
        .arg(&other_private)
        .status()
        .unwrap()
        .success());
    assert!(Command::new("openssl")
        .args(["pkey", "-in"])
        .arg(&other_private)
        .args(["-pubout", "-out"])
        .arg(&other_public)
        .status()
        .unwrap()
        .success());
    rig.sign_current_executable_with(&other_private, &other_public);
    assert_guarded(&rig.run(&[]));
}

#[test]
fn st64_guard_allows_a_valid_signature_path() {
    // Scenario: 署名ファイルが通れば、いつもどおり収集を始める
    let rig = Rig::new();
    rig.sign_current_executable();
    let out = rig.run(&["--scheduled"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!String::from_utf8_lossy(&out.stderr).contains("unlabeled_build"));
}

#[test]
fn st64_guard_missing_signature_does_not_start_setup() {
    // Scenario: 署名ファイルが無ければ、設定を始めない
    let rig = Rig::new();
    assert_guarded(&rig.run(&["setup"]));
    assert!(!rig.state.join("settings.json").exists());
}

#[test]
fn st64_guard_missing_signature_does_not_change_update_check() {
    // Scenario: 署名ファイルが無ければ、更新の確認の設定を変えない
    let rig = Rig::new();
    assert_guarded(&rig.run(&["update-check", "on"]));
    assert!(!rig.state.join("update-check.json").exists());
}

#[test]
fn st64_guard_checks_the_official_test_path() {
    // Scenario: 正式版の置き場を指す試験の印の起動も確かめる
    let rig = Rig::new();
    assert_guarded(&rig.run(&["--scheduled"]));
}

#[test]
fn st64_guard_ignores_non_official_state_path() {
    // Scenario: 正式版の置き場でない置き場では確かめない
    let rig = Rig::new();
    let other = rig.root.path().join("other");
    let out = rig
        .command(&["--scheduled"])
        .env("ASHIATO_STATE_DIR", other)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("unlabeled_build"));
}

#[test]
fn st64_guard_ignores_development_builds() {
    // Scenario: 開発版の PC の収集アプリは確かめない
    let root = tempfile::tempdir().unwrap();
    let state = root.path().join("ashiato/collector");
    assert!(!ashiato_collector_windows::label_guard::should_verify(
        ashiato_build_stamp::Channel::Dev,
        &state,
        Some(root.path())
    ));
}
