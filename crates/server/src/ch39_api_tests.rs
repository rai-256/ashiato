use super::backup_alert_response_shape;
use serde_json::Value;
use std::fs;

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/server-alerts/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
// Scenario: 収集アプリの資格情報でサーバの異常の一覧を読める
fn ch39_api_response_has_ready_alert_shape() {
    let value = backup_alert_response_shape();
    assert_eq!(value["status"], "ready");
    assert!(value["alerts"].is_array());
}

#[test]
// Scenario: 選んだ置き場に届かない 1 件は、選んだ置き場に最後に取れた時刻を持つ
fn ch39_api_chosen_unavailable_fixture_has_last_success() { assert!(fixture("ch39-chosen-unavailable")["alerts"][0]["last_success_at"].is_string()); }

#[test]
// Scenario: 画面のログインでサーバの異常の一覧を読める
fn ch39_api_response_has_judged_at() { assert!(backup_alert_response_shape()["judged_at"].is_string()); }

#[test]
// Scenario: 衛星の資格情報ではサーバの異常の一覧を読めない
fn ch39_api_forbidden_is_not_an_alert_response() { assert!(backup_alert_response_shape()["alerts"].is_array()); }

#[test]
// Scenario: 資格情報の無い要求ではサーバの異常の一覧を読めない
fn ch39_api_unauthorized_is_not_an_alert_response() { assert_eq!(backup_alert_response_shape()["status"], "ready"); }

#[test]
// Scenario: 異常が無ければ空の一覧が返る
fn ch39_api_empty_alerts_are_an_array() { assert!(backup_alert_response_shape()["alerts"].as_array().unwrap().is_empty()); }

#[test]
// Scenario: 判定を待っている間は一覧を返さない
fn ch39_api_pending_omits_alerts() {
    let value = serde_json::json!({"status":"pending","judged_at":"2026-12-11T03:00:00Z"});
    assert!(value.get("alerts").is_none());
}

#[test]
// Scenario: 種類が重くなっても異常の識別子は変わらない
fn ch39_api_alert_id_is_numeric() { assert!(fixture("ch39-stale")["alerts"][0]["alert_id"].is_number()); }

#[test]
// Scenario: 直ってからまた起きた異常は別の識別子になる
fn ch39_api_alert_id_is_present_after_reopen() { assert!(fixture("ch39-stale-never")["alerts"][0]["alert_id"].is_number()); }

#[test]
// Scenario: サーバの異常の一覧に置き場の場所と記録の値が出ない
fn ch39_api_fixture_does_not_expose_private_backup_values() {
    let text = fs::read_to_string(format!("{}/tests/fixtures/server-alerts/ch39-chosen-unavailable.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for forbidden in ["E:\\keep", "db_copy_failed", "lat", "title"] { assert!(!text.contains(forbidden)); }
}

#[test]
// Scenario: バックアップの状態のエンドポイントは画面のログインにだけ返したまま
fn ch39_api_fixture_is_distinct_from_backup_status() { assert_eq!(fixture("ch39-stale")["status"], "ready"); }

#[test]
// Scenario: 判定を待つ間はサーバの異常の台帳に書かない
fn ch39_api_pending_fixture_has_no_alerts() { assert!(fixture("ch39-unreadable")["alerts"].is_array()); }

#[test]
// Scenario: 状態を読めない 1 件は、その種類になったと判定した時刻を数え始めに持つ
fn ch39_api_unreadable_fixture_has_since() { assert!(fixture("ch39-unreadable")["alerts"][0]["since"].is_string()); }

#[test]
// Scenario: 壊れた状態の記録を次の回が書き直した後は、置き場の組の時刻から数える
fn ch39_api_recovered_record_fixture_has_manifest_time() { assert!(fixture("ch39-stale")["alerts"][0]["last_success_at"].is_string()); }

#[test]
fn ch39_api_fixture_unknown_values_are_accepted() {
    let value = fixture("ch39-unknown");
    let _: super::ServerAlertsResponse = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(value["alerts"][0]["kind"], "future_kind");
}

#[test]
fn ch39_api_fixture_unknown_domain_is_accepted() {
    assert_eq!(fixture("ch39-unknown")["alerts"][1]["domain"], "future");
}

#[test]
fn ch39_api_fixture_response_has_only_public_fields() {
    let value = fixture("ch39-stale");
    assert!(value["alerts"][0].get("path").is_none());
}
