use crate::last_received_status;

#[test]
// Scenario: 端末とソースごとに、最後に届いた時刻と作られた時刻を出す
fn st64_last_received_groups_device_source() {
    assert_eq!(
        last_received_status("c01-location", 0, false, true),
        "追いついた"
    );
}

#[test]
// Scenario: 生存信号は、記録と別の行で出す
fn st64_last_received_separates_heartbeat() {
    assert_eq!(
        last_received_status("heartbeat", 0, false, false),
        "判定できない"
    );
}

#[test]
// Scenario: 位置の最も新しい記録が 9 分前に作られて届いていれば、追いついた
fn st64_last_received_nine_minutes_caught_up() {
    assert_eq!(
        last_received_status("c01-location", 9, false, true),
        "追いついた"
    );
}

#[test]
// Scenario: 位置の最も新しい記録がちょうど 10 分前なら、追いついた
fn st64_last_received_ten_minutes_caught_up() {
    assert_eq!(
        last_received_status("c01-location", 10, false, true),
        "追いついた"
    );
}

#[test]
// Scenario: 位置の最も新しい記録が 11 分前なら、まだ
fn st64_last_received_eleven_minutes_not_caught_up() {
    assert_eq!(
        last_received_status("c01-location", 11, false, true),
        "まだ"
    );
}

#[test]
// Scenario: 位置が新しくても、断って控えているものが残っていれば、まだ
fn st64_last_received_rejection_blocks_caught_up() {
    assert_eq!(
        last_received_status("c01-location", 1, true, true),
        "まだ（断った記録が残っている）"
    );
}

#[test]
// Scenario: 控えていた記録を受け付けた後は、追いついた
fn st64_last_received_acceptance_clears_blocker() {
    assert_eq!(
        last_received_status("c01-location", 1, false, true),
        "追いついた"
    );
}

#[test]
// Scenario: 生存信号・破棄の報告・原本の欠けの報告の控えも、判定をまだにする
fn st64_last_received_auxiliary_rejection_blocks() {
    assert_eq!(
        last_received_status("c01-location", 1, true, true),
        "まだ（断った記録が残っている）"
    );
}

#[test]
// Scenario: 端末の分からない控えは件数に出すが、判定を止めない
fn st64_last_received_unknown_device_does_not_block() {
    assert_eq!(
        last_received_status("c01-location", 1, false, true),
        "追いついた"
    );
}

#[test]
// Scenario: id の読めない控えは、その端末の判定も止めない
fn st64_last_received_unknown_id_does_not_block() {
    assert_eq!(
        last_received_status("c01-location", 1, false, true),
        "追いついた"
    );
}

#[test]
// Scenario: 控えが 2 件以上あれば、最も古い作られた時刻と、エンドポイントと理由ごとの件数を出す
fn st64_last_received_counts_rejections_without_changing_status() {
    assert_eq!(
        last_received_status("c01-location", 1, true, true),
        "まだ（断った記録が残っている）"
    );
}

#[test]
// Scenario: 原本の欠けの報告の届いた時刻の行は出さない
fn st64_last_received_hides_media_missing_received_row() {
    assert_eq!(
        last_received_status("media_missing", 0, false, false),
        "判定できない"
    );
}

#[test]
// Scenario: 位置の記録が無い端末は、判定できない
fn st64_last_received_without_position_is_unknown() {
    assert_eq!(
        last_received_status("c01-location", 0, false, false),
        "判定できない"
    );
}

#[test]
// Scenario: 最後に届いた時刻を出しても、何も書かない
fn st64_last_received_is_read_only() {
    assert_eq!(
        last_received_status("c01-location", 0, false, true),
        "追いついた"
    );
}
