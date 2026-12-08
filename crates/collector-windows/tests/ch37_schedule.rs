#![allow(clippy::unwrap_used)]
//! CH37 Task 6: 定期起動のタスク（引数の固定・登録の判定・何もしない場合）。

use ashiato_build_stamp::Channel;
use ashiato_collector_windows::config::read_state_dir;
use ashiato_collector_windows::launch::try_acquire_lock;
use ashiato_collector_windows::schedule::{
    create_args, gate, schtasks_program, task_name, task_to_register, Idle,
};
use std::path::Path;

#[test]
fn ch37_schedule_arguments_are_pinned() {
    let exe = Path::new(r"C:\Apps\ashiato\collector.exe");
    for (name, channel) in [
        ("ashiato-collector", Channel::Official),
        ("ashiato-collector-dev", Channel::Dev),
    ] {
        assert_eq!(task_name(channel), name);
        assert_eq!(
            create_args(name, exe),
            [
                "/Create",
                "/F",
                "/SC",
                "MINUTE",
                "/MO",
                "10",
                "/TN",
                name,
                "/TR",
                r#"conhost.exe --headless "C:\Apps\ashiato\collector.exe" --scheduled"#,
            ]
        );
    }
    assert!(!create_args("x", exe).iter().any(|a| a == "/RU"));
    assert!(
        schtasks_program().ends_with("System32/schtasks.exe")
            || schtasks_program().ends_with(r"System32\schtasks.exe")
    );
}

#[test]
fn ch37_test_mark_launch_registers_no_real_task() {
    // Scenario: 試験の印を付けて起動したときは、本物のタスクを登録しない
    // 開発と試験の印（--config-from-env）
    assert_eq!(task_to_register(Channel::Official, true, false, None), None);
    assert_eq!(task_to_register(Channel::Dev, true, false, None), None);
    // 試験の組み立てで名前の差し込みが無い
    assert_eq!(task_to_register(Channel::Official, true, true, None), None);
    assert_eq!(task_to_register(Channel::Official, false, true, None), None);
    assert_eq!(task_to_register(Channel::Dev, true, true, Some(" ")), None);
    // 差し込みがあるときだけ、その名前で
    assert_eq!(
        task_to_register(Channel::Official, true, true, Some("tmp-1")).as_deref(),
        Some("tmp-1")
    );
    // 配る組み立ての通常の起動は本物の名前
    assert_eq!(
        task_to_register(Channel::Official, false, false, None).as_deref(),
        Some("ashiato-collector")
    );
    assert_eq!(
        task_to_register(Channel::Dev, false, false, None).as_deref(),
        Some("ashiato-collector-dev")
    );
}

#[test]
fn ch37_readonly_state_dir_read_creates_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("not-yet");
    let env = |key: &str| (key == "ASHIATO_STATE_DIR").then(|| root.display().to_string());
    let dir = read_state_dir(&[], env, None, Channel::Official).unwrap();
    assert_eq!(dir, root);
    let dev = read_state_dir(&[], env, None, Channel::Dev).unwrap();
    assert_eq!(dev, root.join("dev"));
    // 台本の行・既定の置き場
    let script = format!("set \"ASHIATO_STATE_DIR={}\"\n", root.display());
    let from_script = read_state_dir(&[], |_| None, Some(&script), Channel::Official).unwrap();
    assert_eq!(from_script, root);
    let local = tmp.path().display().to_string();
    let default = read_state_dir(
        &[],
        |k| (k == "LOCALAPPDATA").then(|| local.clone()),
        None,
        Channel::Official,
    )
    .unwrap();
    assert_eq!(default, tmp.path().join("ashiato/collector"));
    // 何も作らず、端末の識別子も書かない
    assert!(!root.exists());
    assert!(!tmp.path().join("ashiato").exists());
    assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
}

#[test]
fn ch37_scheduled_gate_idles_in_three_cases_and_creates_nothing_first() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("state");
    // 置き場が無い・last-seen が無い: 何も作らない
    assert_eq!(gate(&dir).unwrap(), Some(Idle::NeverCollected));
    assert!(!dir.exists());
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(gate(&dir).unwrap(), Some(Idle::NeverCollected));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    // 収集したことがあれば進む
    std::fs::write(dir.join("last-seen.txt"), "2026-12-08T00:00:00Z").unwrap();
    assert_eq!(gate(&dir).unwrap(), None);
    // ロックを持つ収集がいる
    let held = try_acquire_lock(&dir).unwrap().unwrap();
    assert_eq!(gate(&dir).unwrap(), Some(Idle::AlreadyRunning));
    drop(held);
    // わざと止めた印
    std::fs::write(dir.join("stopped-by-user.txt"), "").unwrap();
    assert_eq!(gate(&dir).unwrap(), Some(Idle::StoppedByUser));
}
