//! 資格情報の読み書き（`src/credential.rs`）を、OS の口の代わりの上で Linux でも走らせる。
//! crate の本体は Windows でしか組まれないので、同じファイルをここで取り込む（中の `st27_cred_` の試験も走る）。
#![cfg(not(windows))]
#![allow(clippy::unwrap_used)]

#[path = "../src/credential.rs"]
mod credential;

#[test]
fn st27_cred_names_are_separate_and_offsite_key_keeps_its_name() {
    credential::write_offsite_key("offsite").unwrap();
    credential::write_generic("ashiato-ai/default", "ai").unwrap();
    assert_eq!(
        credential::read_generic("ashiato/offsite-key").unwrap(),
        Some("offsite".to_owned())
    );
    credential::delete_generic("ashiato-ai/default").unwrap();
    assert_eq!(
        credential::read_generic("ashiato-ai/default").unwrap(),
        None
    );
    assert_eq!(
        credential::read_offsite_key().unwrap(),
        Some("offsite".to_owned())
    );
}
