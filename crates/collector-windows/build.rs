// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 組み立ての印（ST49 / design D5）を `ASHIATO_BUILD_STAMP` として焼き込む。S-01 の `build.rs` と同じ作り方。
use std::{env, path::Path};

/// C-02 のソースの道。`.dirty` の判定と、cargo への作り直しの印の両方に使う。
const STAMP_SOURCES: &[&str] = &[
    "crates/collector-windows",
    "crates/build-stamp",
    // 焼き込むラベルの公開鍵。commit していない鍵を焼き込んだら `.dirty` を付ける（ST64 review/code.md R20）
    "tools/release/label-keys",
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
    ashiato_build_stamp::emit_label_public_keys(&repo)
        .unwrap_or_else(|error| panic!("ラベル公開鍵を読めない: {error}"));
}
