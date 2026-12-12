use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::path::Path;

/// 組み立ての印が見る入力。`main.rs` が `include_bytes!` で埋める `tools/db-roles.sql` も入れる
/// （入れないと、commit していない SQL を埋めても印に `.dirty` が付かない。review R85）
const INPUTS: &[&str] = &[
    "crates/installer",
    "crates/build-stamp",
    "tools/db-roles.sql",
    "Cargo.toml",
    "Cargo.lock",
];

fn main() {
    println!("cargo:rerun-if-env-changed=ASHIATO_RELEASE");
    println!("cargo:rustc-check-cfg=cfg(ashiato_test_build)");
    if std::env::var("ASHIATO_RELEASE").as_deref() != Ok("1") {
        println!("cargo:rustc-cfg=ashiato_test_build");
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let version = ashiato_build_stamp::version(env!("CARGO_PKG_VERSION"))
        .expect("CARGO_PKG_VERSION は作業場の版番号の形である必要があります");
    let stamp = ashiato_build_stamp::stamp(
        &version,
        &std::env::var("PROFILE").unwrap_or_default(),
        &repo,
        INPUTS,
    );
    ashiato_build_stamp::emit_rerun(&repo, INPUTS);
    println!("cargo:rustc-env=ASHIATO_BUILD_STAMP={stamp}");
    println!("cargo:rustc-env=ASHIATO_VERSION={version}");
    emit_label_keys(&repo);
    // 同梱する PostgreSQL の大きい版（D5）。入っている DB の `PG_VERSION` と比べる
    let lock = repo.join("tools/release/pgsql.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    let text = std::fs::read_to_string(&lock).expect("tools/release/pgsql.lock を読めない");
    let major = text
        .lines()
        .find_map(|line| line.strip_prefix("version="))
        .and_then(|version| version.split('.').next())
        .filter(|major| !major.is_empty() && major.bytes().all(|b| b.is_ascii_digit()))
        .expect("pgsql.lock の version= から大きい版を読めない");
    println!("cargo:rustc-env=ASHIATO_PG_MAJOR={major}");
}

fn emit_label_keys(repo: &Path) {
    let key_dir = repo.join("tools/release/label-keys");
    println!("cargo:rerun-if-changed={}", key_dir.display());
    let mut keys = std::fs::read_dir(&key_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "pub"))
        .filter_map(|entry| read_public_key(&entry.path()))
        .collect::<Vec<_>>();
    if std::env::var("ASHIATO_RELEASE").as_deref() != Ok("1") {
        println!("cargo:rerun-if-env-changed=ASHIATO_SETUP_TEST_LABEL_PUBKEY");
        if let Ok(value) = std::env::var("ASHIATO_SETUP_TEST_LABEL_PUBKEY") {
            if let Ok(key) = STANDARD.decode(value.trim()) {
                if key.len() == 32 {
                    keys.push(key);
                }
            }
        }
    }
    keys.sort();
    let encoded = keys
        .iter()
        .map(|key| hex(key))
        .collect::<Vec<_>>()
        .join(",");
    println!("cargo:rustc-env=ASHIATO_LABEL_PUBLIC_KEYS={encoded}");
}

fn read_public_key(path: &Path) -> Option<Vec<u8>> {
    let text = std::fs::read_to_string(path).ok()?;
    let body = text
        .strip_prefix("-----BEGIN PUBLIC KEY-----\n")?
        .strip_suffix("\n-----END PUBLIC KEY-----\n")?
        .replace('\n', "");
    let der = STANDARD.decode(body).ok()?;
    (der.len() >= 32).then(|| der[der.len() - 32..].to_vec())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
