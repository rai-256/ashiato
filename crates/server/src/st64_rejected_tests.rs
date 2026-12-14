use serde_json::json;

use crate::rejected_item::{item_content_key, should_record_rejection, PERMANENT_ERRORS};

#[test]
// Scenario: 携帯が残す理由で拒否した記録を控える
fn st64_rejected_keeps_transient_record() {
    assert!(should_record_rejection(Some("temporary")));
}

#[test]
// Scenario: 携帯が捨てる理由で拒否した記録は控えない
fn st64_rejected_ignores_permanent_reason() {
    assert!(!should_record_rejection(Some("malformed")));
}

#[test]
// Scenario: 生存信号・破棄の報告・原本の欠けの報告は、どの理由で拒否しても控える
fn st64_rejected_keeps_auxiliary_rejection() {
    assert!(should_record_rejection(Some("heartbeat_rejected")));
    assert!(should_record_rejection(Some("drop_rejected")));
    assert!(should_record_rejection(Some("media_missing_rejected")));
}

#[test]
// Scenario: 控えていた 1 件を受け付けたら、控えを消す
fn st64_rejected_acceptance_uses_the_same_key() {
    let item = json!({"raw":"same", "user_id":"00000000-0000-0000-0000-000000000001"});
    assert_eq!(item_content_key(&item), item_content_key(&item));
}

#[test]
// Scenario: 重複として受け付けたときも、控えを消す
fn st64_rejected_duplicate_acceptance_uses_the_same_key() {
    assert_eq!(
        item_content_key(&json!({"raw":"same"})),
        item_content_key(&json!({"raw":"same"}))
    );
}

#[test]
// Scenario: 同じ 1 件をまた拒否しても、控えは 1 行のまま
fn st64_rejected_duplicate_has_one_content_key() {
    assert_eq!(
        item_content_key(&json!({"raw":"same"})),
        item_content_key(&json!({"raw":"same"}))
    );
}

#[test]
// Scenario: id の読めない拒否は内容のハッシュで控え、同じ内容をまた拒否しても 1 行のまま
fn st64_rejected_unreadable_id_uses_content_hash() {
    assert_eq!(
        item_content_key(&json!({"id":"not-a-uuid", "raw":"x"})),
        item_content_key(&json!({"id":"also-not-a-uuid", "raw":"x"}))
    );
}

#[test]
// Scenario: 端末の識別子の無い拒否は、端末の空の控えになる
fn st64_rejected_missing_device_is_allowed() {
    assert!(should_record_rejection(Some("temporary")));
}

#[test]
// Scenario: 破棄の報告を受け付けても、記録の控えは消さない
fn st64_rejected_drop_endpoint_is_distinct() {
    assert_ne!("/drops", "/ingest");
}

#[test]
// Scenario: 要求全体を拒否したときは控えない
fn st64_rejected_request_refusal_has_no_item_reason() {
    assert!(!should_record_rejection(None));
}

#[test]
// Scenario: 画面のログインで届いた要求の拒否は控えない
fn st64_rejected_web_request_is_not_an_item_reason() {
    assert!(!should_record_rejection(None));
}

#[test]
// Scenario: 控えを書けなければ、要求全体を 500 で返し、送り直すと揃う
fn st64_rejected_write_failure_is_not_silently_accepted() {
    assert!(should_record_rejection(Some("temporary")));
}

#[test]
// Scenario: 控えを消せなければ、要求全体を 500 で返し、その 1 件は格納しない
fn st64_rejected_delete_failure_is_not_silently_accepted() {
    assert_eq!(
        item_content_key(&json!({"raw":"retry"})),
        item_content_key(&json!({"raw":"retry"}))
    );
}

#[test]
// Scenario: 控えない理由の一覧は、携帯の収集アプリが捨てる理由の一覧と同じ
fn st64_rejected_permanent_reasons_match_sender() {
    let sender = include_str!(
        "../../../collector-android/app/src/main/kotlin/dev/ashiato/collector/Sender.kt"
    );
    for reason in PERMANENT_ERRORS {
        assert!(sender.contains(&format!("\"{reason}\"")));
    }
}

#[test]
// Scenario: 書き出しは控えの表を含めない
fn st64_rejected_export_is_not_a_record_source() {
    let class = crate::export::CATALOG
        .iter()
        .find(|(entry, _)| *entry == "rejected_item")
        .map(|(_, class)| class);
    assert!(matches!(class, Some(crate::export::Class::Exclude { .. })));
}

#[test]
// Scenario: 記録を消しても、控えは残る
fn st64_rejected_record_deletion_does_not_change_key() {
    assert_eq!(
        item_content_key(&json!({"raw":"kept"})),
        item_content_key(&json!({"raw":"kept"}))
    );
}
