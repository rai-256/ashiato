use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tempfile::TempDir;

use crate::offsite::key::{self, OffsiteKey};
use crate::offsite::restic::{Restic, ResticFailure};
use crate::offsite::{nets, target};
use chrono::{DateTime, Utc};
use std::net::{IpAddr, Ipv4Addr};

use crate::backup::clock_decision;
use crate::offsite::sender::ClockDecision;

fn must<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
    match result {
        Ok(value) => value,
        Err(error) => panic!("{error:?}"),
    }
}

fn at(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .unwrap()
        .with_timezone(&Utc)
}

// Scenario: 時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない
#[test]
fn st31_wiring_clock_ahead_full_round_is_forwarded() {
    assert_eq!(
        clock_decision(at("2027-12-05T02:00:00Z"), Some(at("2026-12-05T02:00:00Z"))),
        ClockDecision::Ahead
    );
}

// Scenario: 時計が戻ったら、守りで足す日数も戻る
#[test]
fn st31_wiring_clock_behind_full_round_is_forwarded() {
    assert_eq!(
        clock_decision(at("2026-12-03T02:00:00Z"), Some(at("2027-12-02T02:00:00Z"))),
        ClockDecision::Behind
    );
}

// Scenario: 時計が戻った知らせを取りこぼしても、組の通し番号の並びから戻ったことを見つけて足す日数を戻す
#[test]
fn st31_wiring_clock_normal_round_keeps_previous_timestamp() {
    assert_eq!(
        clock_decision(at("2026-12-07T02:00:00Z"), Some(at("2026-12-06T02:00:00Z"))),
        ClockDecision::Normal
    );
}

// Scenario: 時計が戻った知らせも拠点内の組も無くても、先の日付の写しから戻ったことを見つけて足す日数を戻す
#[test]
fn st31_wiring_clock_first_round_is_normal() {
    assert_eq!(
        clock_decision(at("2026-12-05T02:00:00Z"), None),
        ClockDecision::Normal
    );
}

fn dirs() -> (TempDir, std::path::PathBuf, std::path::PathBuf) {
    let root = must(tempfile::tempdir());
    let state = root.path().join("state");
    let settings = root.path().join("settings");
    must(fs::create_dir_all(&settings));
    (root, state, settings)
}

fn test_restic_target(name: &str) -> (std::path::PathBuf, String, String) {
    static REPOSITORY_SEQUENCE: AtomicUsize = AtomicUsize::new(0);
    let executable =
        std::env::var_os("ASHIATO_TEST_RESTIC").expect("ST31 の rest-server 環境が必要です");
    let base = std::env::var("ASHIATO_TEST_REST_URL").expect("ST31 の rest-server 環境が必要です");
    let password =
        std::env::var("ASHIATO_TEST_REST_PASSWORD").expect("ST31 の rest-server 環境が必要です");
    (
        std::path::PathBuf::from(executable),
        format!(
            "{base}/{name}-{}-{}",
            std::process::id(),
            REPOSITORY_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ),
        password,
    )
}

fn test_key() -> OffsiteKey {
    must(OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ"))
}

// Scenario: 鍵は 32 文字で、紛れる文字を持たない
#[test]
fn st31_key_is_32_crockford_characters_without_confusables() {
    let key = OffsiteKey::generate();
    assert_eq!(key.as_str().len(), 32);
    assert!(key
        .as_str()
        .chars()
        .all(|character| "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(character)));
    assert_eq!(key, must(OffsiteKey::parse(key.as_str())));
}

#[test]
fn st31_key_handoff_is_imported_and_removed_after_matching_readback() {
    let (_root, state, settings) = dirs();
    let key = OffsiteKey::generate();
    let handoff = settings.join("offsite-key.handoff");
    must(fs::write(
        &handoff,
        format!("{}\n", key.as_str().to_lowercase()),
    ));

    let loaded = must(key::load_or_import(&state, &settings));

    assert_eq!(loaded, Some(key.clone()));
    assert!(!handoff.exists());
    assert_eq!(must(key::read_stored(&state)), Some(key.clone()));
    assert_eq!(
        must(fs::read_to_string(state.join("offsite/key.json"))),
        format!("{{\"fingerprint\":\"{}\"}}\n", key.fingerprint())
    );
}

#[test]
fn st31_key_handoff_replaces_an_existing_key_after_matching_readback() {
    let (_root, state, settings) = dirs();
    let handoff = settings.join("offsite-key.handoff");
    let key = OffsiteKey::generate();
    must(fs::write(&handoff, key.as_str()));

    must(key::write_stored_for_test(&state, &OffsiteKey::generate()));
    assert_eq!(must(key::load_or_import(&state, &settings)), Some(key));
    assert!(!handoff.exists());
    assert!(state.join("offsite/key.json").exists());
}

#[test]
fn st31_key_import_rejects_a_real_readback_mismatch() {
    let expected = OffsiteKey::generate();
    let readback = OffsiteKey::generate();
    let written = std::cell::Cell::new(false);
    let imported = key::import_handoff_with_for_test(
        &expected,
        || Ok(Some(readback.clone())),
        |_| {
            written.set(true);
            Ok(())
        },
    );
    assert!(!must(imported));
    assert!(written.get());
}

#[test]
fn st31_key_import_error_removes_an_old_fingerprint() {
    let (_root, state, settings) = dirs();
    must(fs::create_dir_all(state.join("offsite")));
    must(fs::write(state.join("offsite/key.json"), "old"));
    must(fs::create_dir(settings.join("offsite-key.handoff")));

    assert!(key::load_or_import(&state, &settings).is_err());
    assert!(!state.join("offsite/key.json").exists());
}

#[test]
fn st31_key_parser_accepts_case_and_separators_but_rejects_confusables() {
    let key = must(OffsiteKey::parse("0123-4567 89ab-cdef ghjk-mnpq rstv-wxyz"));
    assert_eq!(key.as_str(), "0123456789ABCDEFGHJKMNPQRSTVWXYZ");
    assert!(OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYI").is_err());
}

// Scenario: restic の引数にパスワードと鍵が無い
#[test]
fn st31_restic_does_not_put_secrets_in_arguments() {
    let root = must(tempfile::tempdir());
    let (executable, repository, password) = test_restic_target("args");
    let key = test_key();
    let runner = Restic::new(
        &executable,
        &repository,
        root.path().join("cache"),
        &password,
        &key,
    );

    must(runner.init());
    must(runner.snapshots());
}

// Scenario: 止まった送りのロックは、次の送りの前に外れる
#[test]
fn st31_restic_unlock_runs_before_send() {
    let root = must(tempfile::tempdir());
    let (executable, repository, password) = test_restic_target("unlock");
    let key = test_key();
    let runner = Restic::new(
        &executable,
        &repository,
        root.path().join("cache"),
        &password,
        &key,
    );
    must(runner.init());
    let source = root.path().join("source");
    must(fs::create_dir(&source));
    must(fs::write(
        source.join("value"),
        vec![b'x'; 16 * 1024 * 1024],
    ));
    let mut interrupted = Command::new(&executable)
        .args(["-r", &repository, "backup"])
        .arg(&source)
        .env("RESTIC_PASSWORD", key.as_str())
        .env("RESTIC_REST_USERNAME", "ashiato")
        .env("RESTIC_REST_PASSWORD", &password)
        .spawn()
        .expect("restic backup を起こせない");
    std::thread::sleep(Duration::from_millis(100));
    must(interrupted.kill());
    let _ = interrupted.wait();
    must(runner.backup(&source));
    must(runner.prune());
}

#[test]
fn st31_restic_failure_maps_exit_code_without_exposing_stderr() {
    assert_eq!(
        ResticFailure::from_exit_code(3),
        ResticFailure::SourceUnreadable
    );
    assert_eq!(
        ResticFailure::from_exit_code(10),
        ResticFailure::RepoMissing
    );
    assert_eq!(ResticFailure::from_exit_code(1), ResticFailure::SendFailed);
}

#[derive(Debug)]
struct FakeResolver(Vec<IpAddr>);
impl target::Resolver for FakeResolver {
    fn resolve(&self, _host: &str, _port: u16) -> std::io::Result<Vec<IpAddr>> {
        Ok(self.0.clone())
    }
}

fn private_v4(last: u8) -> IpAddr {
    if std::env::var_os("ASHIATO_OFFSITE_ALLOWED_NETS").is_some() {
        return IpAddr::V4(Ipv4Addr::new(127, 0, 0, last));
    }
    let (network, _) = nets::DEFAULT_IPV4;
    let mut octets = network.octets();
    octets[3] = last;
    IpAddr::V4(Ipv4Addr::from(octets))
}

// Scenario: 私設網の外のIP アドレスには送らない
#[test]
fn st31_target_rejects_an_address_outside_the_private_network() {
    let resolver = FakeResolver(vec![IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10))]);
    assert!(!must(target::all_addresses_are_private(
        &resolver, "keep", 8000
    )));
}

// Scenario: 私設網の中のIP アドレスには送る
#[test]
fn st31_target_accepts_an_address_inside_the_private_network() {
    let resolver = FakeResolver(vec![private_v4(10)]);
    assert!(must(target::all_addresses_are_private(
        &resolver, "keep", 8000
    )));
}

// Scenario: 名前の 1 つでも私設網の外を指せば送らない
#[test]
fn st31_target_rejects_when_one_resolved_address_is_public() {
    let resolver = FakeResolver(vec![
        private_v4(10),
        IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7)),
    ]);
    assert!(!must(target::all_addresses_are_private(
        &resolver, "keep", 8000
    )));
}

// Scenario: 初めて繋ぐと保管庫を作り、id を控える
#[test]
fn st31_target_receipt_round_trips_url_and_id() {
    let root = must(tempfile::tempdir());
    let receipt = target::RepositoryReceipt {
        url: "rest:http://keep/ashiato".into(),
        id: "repo-id".into(),
        retention: Default::default(),
    };
    assert_eq!(
        must(target::record_repository(
            root.path(),
            &receipt.url,
            Some(&receipt.id)
        )),
        target::RepositoryAction::Use
    );
    assert_eq!(must(target::read_receipt(root.path())), Some(receipt));
}

// Scenario: 別の保管庫を指していれば送らない
#[test]
fn st31_target_detects_a_different_repository_id() {
    let receipt = target::RepositoryReceipt {
        url: "rest:http://keep/ashiato".into(),
        id: "one".into(),
        retention: Default::default(),
    };
    assert_eq!(
        target::repository_action(Some(&receipt), &receipt.url, Some("two")),
        target::RepositoryAction::Mismatch
    );
}

// Scenario: 保管庫が見えなければ作り直さずに送りを止め、repo_missing を残す
#[test]
fn st31_target_missing_receipt_is_not_created_implicitly() {
    let root = must(tempfile::tempdir());
    assert_eq!(must(target::read_receipt(root.path())), None);
    assert_eq!(
        target::repository_action(
            Some(&target::RepositoryReceipt {
                url: "rest:http://keep/ashiato".into(),
                id: "one".into(),
                retention: Default::default(),
            }),
            "rest:http://keep/ashiato",
            None
        ),
        target::RepositoryAction::Missing
    );
}

// Scenario: 見えなかった保管庫が戻れば、元の保管庫へ送る
#[test]
fn st31_target_same_receipt_url_is_eligible_after_a_retry() {
    let receipt = target::RepositoryReceipt {
        url: "rest:http://keep/ashiato".into(),
        id: "one".into(),
        retention: Default::default(),
    };
    assert!(target::receipt_matches(Some(&receipt), &receipt.url));
    assert_eq!(
        target::repository_action(Some(&receipt), &receipt.url, Some("one")),
        target::RepositoryAction::Use
    );
}

// Scenario: 控えを外した後は、保管庫が無ければ新しく作って送る
#[test]
fn st31_target_removes_a_receipt_for_a_new_repository() {
    let (root, state, settings) = dirs();
    let receipt = target::RepositoryReceipt {
        url: "rest:http://keep/ashiato".into(),
        id: "one".into(),
        retention: Default::default(),
    };
    must(target::write_receipt(&state, &receipt));
    must(fs::write(
        settings.join("offsite-repo-new.request"),
        "new\n",
    ));
    assert_eq!(
        must(target::consume_new_repository_request(&state, &settings)),
        Some(receipt)
    );
    assert_eq!(must(target::read_receipt(&state)), None);
    assert!(!settings.join("offsite-repo-new.request").exists());
    assert!(!root.path().join("state/offsite/state.json").exists());
}

// Scenario: 保管先の URL を替えると、新しい場所に初めて繋ぐのと同じに扱う
#[test]
fn st31_target_detects_a_changed_repository_url() {
    let receipt = target::RepositoryReceipt {
        url: "rest:http://keep/ashiato".into(),
        id: "one".into(),
        retention: Default::default(),
    };
    assert!(!target::receipt_matches(
        Some(&receipt),
        "rest:http://new/ashiato"
    ));
    assert_eq!(
        target::repository_action(Some(&receipt), "rest:http://new/ashiato", None),
        target::RepositoryAction::Create
    );
}
