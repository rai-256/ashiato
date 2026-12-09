#![allow(clippy::unwrap_used)]
//! CH37 review/code.md R4: CI の `collector-windows-runtime` が確かめる「走った本数の下限」が、
//! `runtime_windows.rs` の試験の本数と同じか。下限が実体より少ないと、その差の本数まで試験が消えても緑のままになる。
//! 下限は数字で書かず、CI が走らせる前に `#[test]`（`#[ignore]` を除く。CI は `--ignored` を付けずに走らせる）を
//! 数える（design D17（仮）: 数字で書くと、試験を足した Story どうしを重ねた木で必ず食い違う。確認バッチ 20261209-2328）。
//! ここでは ci.yml の数え方がこの試験の数え方と同じで、数字の下限が戻っていないことを確かめる。
//! Linux の `cargo test` で走る（Windows の実行時試験そのものは走らせない）。

const CI: &str = include_str!("../../../.github/workflows/ci.yml");
const RUNTIME: &str = include_str!("runtime_windows.rs");

/// ci.yml の runtime_windows の下限の数え方。これと違う数え方・数字の下限は落とす。
const SRC_LINE: &str = "$src = 'crates/collector-windows/tests/runtime_windows.rs'";
const FLOOR_LINE: &str = r"$floor = @(Select-String -Path $src -Pattern '^\s*#\[test\]').Count - @(Select-String -Path $src -Pattern '^\s*#\[ignore').Count";

/// ci.yml の runtime_windows の下限（`-lt <x>) { Write-Error "実行時テスト…`）の右辺の全部。
fn floors(ci: &str) -> Vec<String> {
    ci.lines()
        .filter(|l| l.contains("Write-Error \"実行時テスト"))
        .filter_map(|l| {
            let rest = l.split("-lt ").nth(1)?;
            Some(rest.split(')').next()?.trim().to_string())
        })
        .collect()
}

/// ci.yml の下限が、runtime_windows.rs を `FLOOR_LINE` の数え方で数えた値か。
fn floor_is_counted(ci: &str) -> bool {
    let has = |want: &str| ci.lines().any(|l| l.trim() == want);
    floors(ci) == vec!["$floor".to_string()] && has(SRC_LINE) && has(FLOOR_LINE)
}

/// `FLOOR_LINE` と同じ数え方（行頭の空白を除いて `#[test]` で始まる行から `#[ignore` で始まる行を引く）。
fn runnable_tests(src: &str) -> usize {
    let count = |attr: &str| {
        src.lines()
            .filter(|l| l.trim_start().starts_with(attr))
            .count()
    };
    count("#[test]") - count("#[ignore")
}

#[test]
fn ch37_runtime_floor_equals_the_runtime_test_count() {
    assert!(
        floor_is_counted(CI),
        "ci.yml の collector-windows-runtime の下限は、runtime_windows.rs の #[test] を走らせる前に数えた $floor にする（数字で書かない）: {:?}",
        floors(CI)
    );
    // 数える対象に試験が実際にある（数える先のファイル名を変えて 0 本を下限にしない）
    assert!(runnable_tests(RUNTIME) > 0);
}

#[test]
fn ch37_runtime_floor_check_catches_a_fixed_or_different_count() {
    // 数字の下限に戻した ci.yml と、数え方を変えた ci.yml の両方を落とす（検査そのものの自己試験）
    assert!(floor_is_counted(CI));
    let n = runnable_tests(RUNTIME);
    let fixed = CI.replace("-lt $floor)", &format!("-lt {n})"));
    assert_ne!(fixed, CI, "下限の書き方が変わった");
    assert!(!floor_is_counted(&fixed), "数字の下限は落とす");
    let loose = CI.replace(r"'^\s*#\[test\]'", "'#\\[test'");
    assert_ne!(loose, CI, "数え方の書き方が変わった");
    assert!(!floor_is_counted(&loose), "数え方を変えたら落とす");
    let other = CI.replace(SRC_LINE, "$src = 'crates/collector-windows/tests/other.rs'");
    assert!(!floor_is_counted(&other), "数える先を変えたら落とす");
    // 試験を足しても消しても、数え方は同じまま下限が付いてくる（Story どうしを重ねても食い違わない）
    let added = format!("{RUNTIME}\n    #[test]\n    fn planted() {{}}\n");
    assert_eq!(runnable_tests(&added), n + 1);
    let ignored = format!("{RUNTIME}\n#[test]\n#[ignore]\nfn planted() {{}}\n");
    assert_eq!(runnable_tests(&ignored), n, "#[ignore] は数えない");
}
