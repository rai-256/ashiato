// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 組み立ての印（ST49 / design D5）を `ASHIATO_BUILD_STAMP` として焼き込む。S-01 の `build.rs` と同じ作り方。
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::{env, path::Path};

/// C-02 のソースの道。`.dirty` の判定と、cargo への作り直しの印の両方に使う。
const STAMP_SOURCES: &[&str] = &[
    "crates/collector-windows",
    "crates/build-stamp",
    "Cargo.toml",
    "Cargo.lock",
];

fn main() {
    println!("cargo:rustc-check-cfg=cfg(ashiato_test_build)");
    println!("cargo:rerun-if-env-changed=ASHIATO_RELEASE");
    if env::var("ASHIATO_RELEASE").as_deref() != Ok("1") {
        println!("cargo:rustc-cfg=ashiato_test_build");
    }
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let version =
        ashiato_build_stamp::version(env!("CARGO_PKG_VERSION")).unwrap_or_else(|e| panic!("{e}"));
    let stamp = ashiato_build_stamp::stamp(
        &version,
        &env::var("PROFILE").unwrap_or_default(),
        &repo,
        STAMP_SOURCES,
    );
    ashiato_build_stamp::emit_rerun(&repo, STAMP_SOURCES);
    println!("cargo:rustc-env=ASHIATO_BUILD_STAMP={stamp}");
    println!("cargo:rustc-env=ASHIATO_VERSION={version}");
    emit_label_keys(&repo);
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
    if env::var("ASHIATO_RELEASE").as_deref() != Ok("1") {
        println!("cargo:rerun-if-env-changed=ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY");
        if let Ok(value) = env::var("ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY") {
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
