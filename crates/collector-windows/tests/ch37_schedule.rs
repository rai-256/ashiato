#![allow(clippy::unwrap_used)]
//! CH37 Task 6: 定期起動のタスク（引数の固定・登録の判定・何もしない場合）。

use ashiato_build_stamp::Channel;
use ashiato_collector_windows::config::read_state_dir;
use ashiato_collector_windows::launch::try_acquire_lock;
use ashiato_collector_windows::schedule::{
    create_args, gate, schtasks_program, task_name, task_to_register, task_xml, task_xml_bytes,
    Idle,
};
use std::path::Path;

#[test]
fn ch37_schedule_arguments_are_pinned() {
    let xml_file = Path::new(r"C:\Temp\ashiato-task-1.xml");
    for (name, channel) in [
        ("ashiato-collector", Channel::Official),
        ("ashiato-collector-dev", Channel::Dev),
    ] {
        assert_eq!(task_name(channel), name);
        assert_eq!(
            create_args(name, xml_file),
            [
                "/Create",
                "/F",
                "/TN",
                name,
                "/XML",
                r"C:\Temp\ashiato-task-1.xml"
            ]
        );
    }
    assert!(!create_args("x", xml_file).iter().any(|a| a == "/RU"));
    assert!(
        schtasks_program().ends_with("System32/schtasks.exe")
            || schtasks_program().ends_with(r"System32\schtasks.exe")
    );
}

#[test]
fn ch37_scheduled_task_runs_on_battery_every_ten_minutes() {
    // 10 分ごと（D13）・窓を作らない起こし方（D12）・利用者の権限（P8）に、
    // 電池で動いている間も起こし、電池に切り替わっても止めない設定を足す（review/code.md R20）
    let exe = Path::new(r"C:\Apps\a&b\collector.exe");
    let start = chrono::NaiveDate::from_ymd_opt(2026, 12, 9)
        .unwrap()
        .and_hms_opt(1, 2, 3)
        .unwrap();
    let xml = task_xml(exe, start);
    for part in [
        "<Interval>PT10M</Interval>",
        "<StartBoundary>2026-12-09T01:02:03</StartBoundary>",
        "<LogonType>InteractiveToken</LogonType>",
        "<RunLevel>LeastPrivilege</RunLevel>",
        "<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>",
        "<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>",
        "<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>",
        "<Command>conhost.exe</Command>",
        r"<Arguments>--headless &quot;C:\Apps\a&amp;b\collector.exe&quot; --scheduled</Arguments>",
    ] {
        assert!(xml.contains(part), "{part}: {xml}");
    }
    assert!(!xml.contains("<UserId>"), "利用者を書かない: {xml}");
    assert!(!xml.contains("HighestAvailable"), "{xml}");
    // schtasks /XML が読む UTF-16 LE（BOM 付き）
    let bytes = task_xml_bytes("<a/>");
    assert_eq!(bytes, [0xFF, 0xFE, b'<', 0, b'a', 0, b'/', 0, b'>', 0]);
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
    // 進むときも、ロックのファイルを作らない（CH37 より前の版の置き場。review/code.md R26）
    assert!(!dir.join("collector.lock").exists());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    // ロックを持つ収集がいる
    let held = try_acquire_lock(&dir).unwrap().unwrap();
    assert_eq!(gate(&dir).unwrap(), Some(Idle::AlreadyRunning));
    drop(held);
    // わざと止めた印
    std::fs::write(dir.join("stopped-by-user.txt"), "").unwrap();
    assert_eq!(gate(&dir).unwrap(), Some(Idle::StoppedByUser));
}

#[test]
fn ch37_scheduled_start_proceeds_when_the_autostart_script_cannot_be_read() {
    // 台本を読めないときは、既定の置き場を見て「一度も収集していない」と黙って終わらず、通常の起動へ進める（review/code.md R37）
    use ashiato_collector_windows::schedule::scheduled_idle;
    let tmp = tempfile::tempdir().unwrap();
    let local = tmp.path().display().to_string();
    let get = |k: &str| (k == "LOCALAPPDATA").then(|| local.clone());
    // 台本が無い（読めた）: 既定の置き場に last-seen が無いので何もしない
    assert_eq!(
        scheduled_idle(&[], get, Ok(None), Channel::Official),
        Some((tmp.path().join("ashiato/collector"), Idle::NeverCollected))
    );
    // 台本を読めない: 進む
    assert_eq!(
        scheduled_idle(
            &[],
            get,
            Err(anyhow::anyhow!("読めない")),
            Channel::Official
        ),
        None
    );
}
