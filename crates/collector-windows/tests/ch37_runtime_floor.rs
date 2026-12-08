#![allow(clippy::unwrap_used)]
//! CH37 review/code.md R4: CI の `collector-windows-runtime` が確かめる「走った本数の下限」が、
//! `runtime_windows.rs` の試験の本数と同じか。下限が実体より少ないと、その差の本数まで試験が消えても緑のままになる。
//! 下限は手で数えず、`#[test]`（`#[ignore]` を除く。CI は `--ignored` を付けずに走らせる）を数えた値と突き合わせる。
//! Linux の `cargo test` で走る（Windows の実行時試験そのものは走らせない）。

const CI: &str = include_str!("../../../.github/workflows/ci.yml");
const RUNTIME: &str = include_str!("runtime_windows.rs");

/// ci.yml の runtime_windows の下限（`-lt <n>) { Write-Error "実行時テスト…`）の全部。
fn floors(ci: &str) -> Vec<usize> {
    ci.lines()
        .filter(|l| l.contains("Write-Error \"実行時テスト"))
        .filter_map(|l| {
            let rest = l.split("-lt ").nth(1)?;
            rest.split(')').next()?.trim().parse().ok()
        })
        .collect()
}

/// `#[test]` の本数から `#[ignore]` の本数を引いたもの。
fn runnable_tests(src: &str) -> usize {
    let count = |attr: &str| {
        src.lines()
            .filter(|l| l.trim_start().starts_with(attr))
            .count()
    };
    count("#[test]") - count("#[ignore")
}

fn floor_matches(ci: &str, src: &str) -> bool {
    floors(ci) == vec![runnable_tests(src)]
}

#[test]
fn ch37_runtime_floor_equals_the_runtime_test_count() {
    assert_eq!(
        floors(CI),
        vec![runnable_tests(RUNTIME)],
        "ci.yml の collector-windows-runtime の下限を runtime_windows.rs の試験の本数に合わせる"
    );
}

#[test]
fn ch37_runtime_floor_check_catches_a_lower_floor_and_an_added_test() {
    // 下限を 1 つ減らした ci.yml と、試験を 1 本足した本体の両方を落とす（検査そのものの自己試験）
    assert!(floor_matches(CI, RUNTIME));
    let n = runnable_tests(RUNTIME);
    let lowered = CI.replace(&format!("-lt {n})"), &format!("-lt {})", n - 1));
    assert_ne!(lowered, CI, "下限の書き方が変わった");
    assert!(!floor_matches(&lowered, RUNTIME));
    let added = format!("{RUNTIME}\n#[test]\nfn planted() {{}}\n");
    assert!(!floor_matches(CI, &added));
    let ignored = format!("{RUNTIME}\n#[test]\n#[ignore]\nfn planted() {{}}\n");
    assert!(floor_matches(CI, &ignored), "#[ignore] は数えない");
}
