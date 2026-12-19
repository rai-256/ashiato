//! ST31 の拠点外保管先と拠点内暗号化の installer 側の純粋な判断。

use crate::commands::SetupCommand;
use crate::layout::Layout;
use age::x25519::Identity;
use age::Decryptor;
use ashiato_offsite_key::OffsiteKey;
use hkdf::Hkdf;
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

pub const OFFSITE_URL: &str = "ASHIATO_OFFSITE_URL";
pub const OFFSITE_PASSWORD: &str = "ASHIATO_OFFSITE_PASSWORD";
pub const BACKUP_ENCRYPT: &str = "ASHIATO_BACKUP_ENCRYPT";
pub const HANDOFF_FILE: &str = "offsite-key.handoff";
pub const REPO_NEW_FILE: &str = "offsite-repo-new.request";

pub fn format_key_for_paper(key: &OffsiteKey) -> String {
    key.as_str()
        .as_bytes()
        .chunks(4)
        .map(|part| std::str::from_utf8(part).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("-")
}

pub fn confirm_key(expected: &OffsiteKey, entered: &str) -> bool {
    OffsiteKey::parse(entered).is_ok_and(|actual| actual == *expected)
}

pub fn confirm_key_attempts<'a>(
    expected: &OffsiteKey,
    entered: impl IntoIterator<Item = &'a str>,
) -> bool {
    entered
        .into_iter()
        .take(3)
        .any(|value| confirm_key(expected, value))
}

const LOCAL_INFO: &[u8] = b"ashiato-local-sets-v1";

fn local_key(key: &OffsiteKey) -> [u8; 32] {
    let mut bytes = [0_u8; 32];
    Hkdf::<Sha256>::new(None, key.as_str().as_bytes())
        .expand(LOCAL_INFO, &mut bytes)
        .expect("HKDF の出力長は固定で正しい");
    bytes
}

fn age_identity(key: &OffsiteKey) -> Identity {
    Identity::from_str(&bech32_secret(local_key(key))).expect("導いた age 鍵は正しい形")
}

fn bech32_secret(bytes: [u8; 32]) -> String {
    const CHARSET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    let hrp = "age-secret-key-";
    let mut data = Vec::new();
    let (mut accumulator, mut bits) = (0_u32, 0_u8);
    for byte in bytes {
        accumulator = (accumulator << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            data.push(((accumulator >> bits) & 31) as u8);
        }
    }
    if bits > 0 {
        data.push(((accumulator << (5 - bits)) & 31) as u8);
    }
    let mut values: Vec<u8> = hrp.bytes().map(|b| b >> 5).collect();
    values.push(0);
    values.extend(hrp.bytes().map(|b| b & 31));
    values.extend(&data);
    values.extend([0; 6]);
    let generators = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];
    let checksum = values.iter().fold(1_u32, |check, value| {
        let top = check >> 25;
        let mut next = (check & 0x1ffffff) << 5 ^ u32::from(*value);
        for (i, generator) in generators.iter().enumerate() {
            if (top >> i) & 1 == 1 {
                next ^= generator;
            }
        }
        next
    }) ^ 1;
    data.extend((0..6).map(|i| ((checksum >> (5 * (5 - i))) & 31) as u8));
    format!(
        "{hrp}1{}",
        data.into_iter()
            .map(|v| CHARSET[v as usize] as char)
            .collect::<String>()
    )
}

/// `backup-decrypt` の中核。入力の組は変更せず、暗号化された通常ファイルだけを復号して出力する。
pub fn decrypt_backup_set(input: &Path, output: &Path, entered: &str) -> Result<(), String> {
    let key = OffsiteKey::parse(entered).map_err(|_| "鍵の形が正しくありません".to_owned())?;
    let mark: Value = serde_json::from_slice(
        &fs::read(input.join("encryption.json"))
            .map_err(|_| "暗号化の印を読めません".to_owned())?,
    )
    .map_err(|_| "暗号化の印を読めません".to_owned())?;
    let expected = mark
        .get("fingerprint")
        .and_then(Value::as_str)
        .ok_or("暗号化の印が不正です")?;
    let actual = format!("{:x}", Sha256::digest(local_key(&key)));
    if !actual.starts_with(expected) {
        return Err("鍵が一致しません".into());
    }
    if output.exists() {
        return Err("出力先が既にあります".into());
    }
    decrypt_tree(input, output, &age_identity(&key), true).map_err(|_| "組を復号できません".into())
}

/// `top` は組の根か。印（`encryption.json`）を飛ばすのは組の根だけで、下の階層の同名のファイル（利用者の媒体）は
/// 他のファイルと同じく解いて出力する（review R95）。
fn decrypt_tree(input: &Path, output: &Path, identity: &Identity, top: bool) -> io::Result<()> {
    fs::create_dir_all(output)?;
    for entry in fs::read_dir(input)? {
        let entry = entry?;
        let source = entry.path();
        let target = output.join(entry.file_name());
        if source.is_dir() {
            decrypt_tree(&source, &target, identity, false)?;
            continue;
        }
        if top && entry.file_name() == "encryption.json" {
            continue;
        }
        let input_file = File::open(&source)?;
        let decryptor = Decryptor::new(input_file).map_err(io::Error::other)?;
        let mut reader = decryptor
            .decrypt(std::iter::once(identity as &dyn age::Identity))
            .map_err(io::Error::other)?;
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)?;
        io::copy(&mut reader, &mut out)?;
        out.sync_all()?;
    }
    Ok(())
}

pub fn new_key_allowed(fingerprint_exists: bool, replacing: bool) -> bool {
    !fingerprint_exists || replacing
}

/// 拠点内の暗号化した組の印（`encryption.json`）が持つ指紋（拠点内の鍵の SHA-256 の先頭 8 文字）を、
/// 置き場の下を辿って集める。`offsite-key enter` が、打ち込んだ紙の鍵が組の鍵と合うかを見る（review R76）。
pub fn encrypted_set_fingerprints(
    sets_dir: &Path,
    found: &mut std::collections::BTreeSet<String>,
) -> Result<(), String> {
    if !sets_dir.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(sets_dir).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let mark = entry.path().join("encryption.json");
        if mark.is_file() {
            let fingerprint = fs::read(&mark)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .and_then(|value| value.get("fingerprint")?.as_str().map(str::to_owned));
            if let Some(fingerprint) = fingerprint {
                found.insert(fingerprint);
            }
            continue;
        }
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            encrypted_set_fingerprints(&entry.path(), found)?;
        }
    }
    Ok(())
}

/// 拠点内の鍵の指紋（組の印 `encryption.json` の `fingerprint` と同じ数え方）。
pub fn local_fingerprint(key: &OffsiteKey) -> String {
    format!("{:x}", Sha256::digest(local_key(key)))[..8].to_owned()
}

/// `offsite-key enter` で打ち込んだ紙の鍵を受けてよいか（Q20・design D25 の 1.〜4.・D28）。
/// `stored` はサーバの `offsite\key.json` の指紋、`sets` は読めた拠点内の暗号化した組の印の指紋、
/// `chosen_unseen` は設定に選んだ置き場があるのに見えない（外付けがつながっていない）こと。
/// 断るなら `Err(理由)`。受けるなら `Ok(端末へ示す文)`（示すことが無ければ空）。
/// 1. 組の指紋を読めて組があれば、どれかと合う紙だけを受ける（控えの有無に依らない。取り違えた紙で組を読めなくしない）。
/// 2. 選んだ置き場が見えなければ、組の指紋を全部は確かめられないので、指紋を示して受ける。
/// 3. 組が無ければ受ける。4. 控えと違う紙も断らない（サーバが控えを替える。保管庫は替えない）。違いは D28 の文で示す。
pub fn enter_allowed(
    stored: Option<&str>,
    sets: &std::collections::BTreeSet<String>,
    chosen_unseen: bool,
    key: &OffsiteKey,
) -> Result<String, String> {
    let entered = key.fingerprint();
    let mut notice = Vec::new();
    let matches_a_set = sets.contains(&local_fingerprint(key));
    if !sets.is_empty() && !matches_a_set && !chosen_unseen {
        return Err(
            "打ち込んだ鍵は、拠点内の暗号化した組のどの鍵とも合いません。紙を確かめてください"
                .into(),
        );
    }
    if chosen_unseen && !matches_a_set {
        notice.push(format!(
            "選んだ置き場が見えないため、打ち込んだ鍵（指紋 {entered}）が拠点内の暗号化した組の鍵と合うかを確かめられませんでした。置き場をつないだ後に確かめてください"
        ));
    }
    if let Some(stored) = stored.filter(|stored| *stored != entered) {
        notice.push(format!(
            "サーバが控えていた鍵の指紋は {stored}、打ち込んだ鍵の指紋は {entered} で、違います。サーバは控えを打ち込んだ鍵の指紋に替えます。\
             保管庫の鍵と違う紙なら、拠点外の送りは repo_mismatch で止まります（保管庫は作り直しません）。\
             正しい紙を offsite-key enter で入れ直せば、元の保管庫へ送りが戻ります"
        ));
    }
    Ok(notice.join("\n"))
}

/// `offsite-key enter` が打ち込んだ紙を受けるかを、置き場から決める（D25 の 1.〜4.。review R104）。
/// 控えの指紋を `key_json`（サーバの `offsite\key.json`）から読み、既定の置き場 `default_sets` と、設定に選んだ
/// 置き場 `chosen_sets`（あれば）から組の指紋を集める。選んだ置き場のフォルダが無ければ「見えない」とみなす
/// （外付けがつながっていない）。断るなら `Err(理由)`、受けるなら `Ok(端末へ示す文)`。呼び手は `Err` のとき
/// 引き継ぎを置かずに終える。
pub fn enter_decision(
    key_json: &Path,
    default_sets: &Path,
    chosen_sets: Option<&Path>,
    key: &OffsiteKey,
) -> Result<String, String> {
    let stored = fs::read(key_json)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|value| value.get("fingerprint")?.as_str().map(str::to_owned));
    let mut sets = std::collections::BTreeSet::new();
    encrypted_set_fingerprints(default_sets, &mut sets)?;
    let mut chosen_unseen = false;
    if let Some(chosen) = chosen_sets {
        if chosen.is_dir() {
            encrypted_set_fingerprints(chosen, &mut sets)?;
        } else {
            chosen_unseen = true;
        }
    }
    enter_allowed(stored.as_deref(), &sets, chosen_unseen, key)
}

/// `offsite-key new` が作る鍵。`typed` は試験の組み立てだけが渡す打ち込みの差し込み（`ASHIATO_SETUP_TEST_KEY`）で、
/// あれば、示した鍵を本人がそのまま打ち直す形としてその鍵を作った鍵とみなす（Windows の通しが、乱数の鍵と
/// 打ち直しの確かめを合わせられずに落ちない。review R114）。配る組み立ては常に `None` を渡す。
pub fn new_key(typed: Option<&str>) -> OffsiteKey {
    typed
        .and_then(|value| OffsiteKey::parse(value).ok())
        .unwrap_or_else(OffsiteKey::generate)
}

pub fn key_creation_allowed(interactive: bool, test_key_present: bool) -> bool {
    interactive || test_key_present
}

pub const PAPER_NOTICE: &str = "紙に鍵・rest-server の URL・機器の置き場所と PC なしで機器に入る手立てを書き、docs/backup-restore.md と一緒に自宅の外へ置いてください。";

pub fn validate_destination(value: &str) -> Result<String, String> {
    let Some(rest) = value.strip_prefix("rest:") else {
        return Err(
            "保管先は rest:http://<機器の名前>:8000/<利用者>/ の形で指定してください".into(),
        );
    };
    let Some((scheme, authority_and_path)) = rest.split_once("://") else {
        return Err("保管先の URL が正しくありません".into());
    };
    if !matches!(scheme, "http" | "https")
        || authority_and_path.is_empty()
        || authority_and_path.starts_with('/')
        || authority_and_path.contains(['?', '#'])
        || !authority_and_path.contains('/')
    {
        return Err("保管先の URL が正しくありません".into());
    }
    Ok(format!("rest:{rest}"))
}

pub fn update_destination(settings: &Value, destination: Option<(&str, &str)>) -> Value {
    let mut updated = settings.clone();
    let object = updated.as_object_mut().expect("server.json は object");
    object.remove(OFFSITE_URL);
    object.remove(OFFSITE_PASSWORD);
    if let Some((url, password)) = destination {
        object.insert(OFFSITE_URL.into(), Value::String(url.into()));
        object.insert(OFFSITE_PASSWORD.into(), Value::String(password.into()));
    }
    updated
}

pub fn set_encryption(settings: &Value, enabled: bool) -> Value {
    let mut updated = settings.clone();
    updated[BACKUP_ENCRYPT] = Value::String(enabled.to_string());
    updated
}

pub fn encryption_allowed(key_exists: bool, enabled: bool) -> bool {
    !enabled || key_exists
}

pub fn repo_state(state_path: &Path) -> Result<Option<(String, String)>, String> {
    if !state_path.exists() {
        return Ok(None);
    }
    let value: Value = serde_json::from_slice(
        &std::fs::read(state_path).map_err(|error| format!("拠点外の状態を読めない: {error}"))?,
    )
    .map_err(|error| format!("拠点外の状態を読めない: {error}"))?;
    let object = value.as_object();
    let nested = object
        .and_then(|map| map.get("repo"))
        .and_then(Value::as_object);
    let id = nested
        .and_then(|map| map.get("id"))
        .or_else(|| object.and_then(|map| map.get("repo_id")))
        .or_else(|| object.and_then(|map| map.get("id")))
        .and_then(Value::as_str);
    let url = nested
        .and_then(|map| map.get("url"))
        .or_else(|| object.and_then(|map| map.get("repo_url")))
        .or_else(|| object.and_then(|map| map.get("url")))
        .and_then(Value::as_str);
    match (id, url) {
        (Some(id), Some(url)) if !id.is_empty() && !url.is_empty() => {
            Ok(Some((id.to_owned(), url.to_owned())))
        }
        _ => Ok(None),
    }
}

pub fn destination_warning(old: Option<(&str, &str)>, new: &str) -> Option<String> {
    let (old_url, _) = old?;
    (old_url != new).then(|| {
        format!(
            "前の保管庫の場所: {old_url}\n前の保管庫へは送らず、12 か月より古い写しも外しません。要らなければ機器で手で消してください。"
        )
    })
}

pub fn repo_new_notice(old: &str) -> String {
    format!(
        "前の保管庫の場所: {old}\n元の保管庫が後で見えるようになったら、送りは repo_mismatch で止まります。もう一度 offsite-repo new を走らせると元の保管庫へ送ります。元の保管庫が要らなければ機器で手で消してください。走らせ直したときに新しく作った保管庫も、要らなければディスクを外したときに機器で手で消してください。"
    )
}

pub fn repair_notice() -> &'static str {
    "repair では拠点外の保管先を作り直しません。必要なら offsite-dest と offsite-key enter で設定し直してください。"
}

/// `offsite-dest off` で示す保管庫の場所。サーバが控えた保管庫の URL を先に、まだ控えていなければ
/// 外す前の設定の URL を使う（送りの前に外しても、保管庫の場所と手で消す案内を出す）。
pub fn dest_off_notice(state_url: Option<&str>, settings: &Value) -> Option<String> {
    let url = state_url
        .filter(|url| !url.is_empty())
        .or_else(|| settings[OFFSITE_URL].as_str().filter(|url| !url.is_empty()))?;
    Some(format!(
        "保管庫の場所: {url}\n保管庫は残っています。要らなければ機器で手で消してください。"
    ))
}

pub fn uninstall_notice(state: &Value) -> Option<String> {
    state[OFFSITE_URL].as_str().map(|url| {
        format!("拠点外の保管庫の場所: {url}\n保管庫は消していません。要らなければ機器で手で消してください。")
    })
}

pub fn handoff_path(layout: &Layout) -> PathBuf {
    PathBuf::from(format!(r"{}\settings\{HANDOFF_FILE}", layout.state_dir))
}

pub fn repo_new_path(layout: &Layout) -> PathBuf {
    PathBuf::from(format!(r"{}\settings\{REPO_NEW_FILE}", layout.state_dir))
}

/// 書き終えた鍵の引き継ぎ `staged` を `handoff` へ置き、続けて `then`（`--replace` の新しい保管先を設定に書く）を行う。
/// `then` が失敗したら引き継ぎを消してから返す。残すと、次にサービスが起きたときに新しい鍵（restic の合言葉も替わる）を
/// 前の保管先のまま取り込む（review R92）。
pub fn place_handoff(
    staged: &Path,
    handoff: &Path,
    then: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    fs::rename(staged, handoff).map_err(|e| format!("鍵の引き継ぎを置けない: {e}"))?;
    if let Err(error) = then() {
        let _ = fs::remove_file(handoff);
        return Err(error);
    }
    Ok(())
}

pub fn handoff_acl_command(layout: &Layout, path: &Path) -> SetupCommand {
    SetupCommand::new(
        "icacls.exe",
        [
            path.display().to_string(),
            "/inheritance:r".into(),
            "/grant:r".into(),
            format!("NT SERVICE\\{}:F", layout.server_service),
            "*S-1-5-32-544:F".into(),
        ],
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use age::Encryptor;
    use serde_json::json;
    use std::io::Write as _;
    use tempfile::TempDir;

    #[test]
    // Scenario: 打ち直しが 3 回合わなければ、鍵を渡さない
    fn st31_key_rejects_three_mismatches() {
        let key = OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();
        let attempts = ["bad", "bad", "bad", key.as_str()];
        assert!(!confirm_key_attempts(&key, attempts));
        assert!(confirm_key_attempts(
            &key,
            ["bad", "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ"]
        ));
    }

    #[test]
    // Scenario: 対話できない端末では鍵を作らない
    fn st31_key_format_is_not_used_without_interactive_input() {
        assert!(!key_creation_allowed(false, false));
        assert!(key_creation_allowed(false, true));
        assert!(key_creation_allowed(true, false));

        // The non-interactive path must refuse before a key is generated.
        let key = OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();
        assert!(!key_creation_allowed(false, false));
        assert_eq!(
            format_key_for_paper(&key),
            "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ"
        );
    }

    #[test]
    // Scenario: 鍵を示す前後に、紙に書くものと置き場所が示される
    fn st31_key_paper_format_has_four_character_groups() {
        let key = OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();
        assert_eq!(
            format_key_for_paper(&key),
            "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ"
        );
        assert!(PAPER_NOTICE.contains("docs/backup-restore.md"));
        assert!(PAPER_NOTICE.contains("rest-server"));
        assert!(PAPER_NOTICE.contains("自宅の外"));
    }

    #[test]
    // Scenario: 鍵が既にあれば、new は断る
    fn st31_key_new_is_not_allowed_when_fingerprint_exists() {
        assert!(!new_key_allowed(true, false));
        assert!(new_key_allowed(true, true));
    }

    #[test]
    // Scenario: 鍵は設定のファイルとログと命令の引数に出ない
    fn st31_key_never_enters_setup_command_arguments() {
        let key = OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();
        let command = handoff_acl_command(&Layout::release(), Path::new(r"C:\handoff"));
        let trace = command.line();
        assert!(!trace.contains(key.as_str()));
        assert!(!trace.contains(&format_key_for_paper(&key)));
        assert!(!trace.contains("RESTIC_PASSWORD"));
        assert!(!trace.contains("rest-server"));
        assert!(!trace.contains("restic"));
        assert!(command.line().contains("/inheritance:r"));
    }

    #[test]
    // Scenario: 形の違う場所は設定しない
    fn st31_dest_rejects_invalid_shape() {
        for value in [
            "https://example",
            "rest:ftp://node:8000/a",
            "rest:http://node:8000",
        ] {
            assert!(validate_destination(value).is_err(), "{value}");
        }
    }

    #[test]
    // Scenario: 保管先を設定する口は rest-server へ繋がない
    fn st31_dest_is_only_a_configuration_value() {
        assert!(validate_destination("rest:http://node:8000/a").is_ok());
        let configured = validate_destination("rest:http://node:8000/a").unwrap();
        assert_eq!(configured, "rest:http://node:8000/a");
        assert!(!configured.contains("rest-server") && !configured.contains("restic"));
    }

    #[test]
    // Scenario: 保管先を設定すると、紙に書く場所と rest-server の手順の場所が示される
    fn st31_dest_preserves_unrelated_settings() {
        let dir = TempDir::new().unwrap();
        let state = dir.path().join("offsite").join("state.json");
        std::fs::create_dir_all(state.parent().unwrap()).unwrap();
        std::fs::write(
            &state,
            r#"{"repo":{"id":"old-id","url":"rest:http://old-node:8000/old/"}}"#,
        )
        .unwrap();
        let before = json!({"other": 1, OFFSITE_URL: "rest:http://old-node:8000/old/"});
        let after = update_destination(&before, Some(("rest:http://node:8000/a", "secret")));
        assert_eq!(after["other"], 1);
        assert_eq!(after[OFFSITE_URL], "rest:http://node:8000/a");
        assert_eq!(after[OFFSITE_PASSWORD], "secret");
        let (_, state_url) = repo_state(&state).unwrap().unwrap();
        assert_eq!(state_url, "rest:http://old-node:8000/old/");
        let warning = destination_warning(
            Some((&state_url, "old-id")),
            after[OFFSITE_URL].as_str().unwrap(),
        )
        .unwrap();
        assert!(warning.contains("rest:http://old-node:8000/old/"));
        assert!(PAPER_NOTICE.contains("rest-server"));
        assert!(PAPER_NOTICE.contains("docs/backup-restore.md"));
    }

    #[test]
    // Scenario: 保管先の URL を替えると、元の保管庫の場所と手で消す案内が示される
    fn st31_dest_warns_when_state_url_changes() {
        let notice =
            destination_warning(Some(("rest:http://old/a", "id")), "rest:http://new/a").unwrap();
        assert!(notice.contains("rest:http://old/a"));
        assert!(notice.contains("前の保管庫へは送らず"));
        assert!(notice.contains("機器で手で消してください"));
    }

    #[test]
    // Scenario: 控えた URL と同じ場所を設定し直すと、元の保管庫の案内は出ない
    fn st31_dest_does_not_warn_for_same_url() {
        assert!(
            destination_warning(Some(("rest:http://old/a", "id")), "rest:http://old/a").is_none()
        );
    }

    #[test]
    // Scenario: 保管先を外した後に別の URL を設定しても、元の保管庫の場所と手で消す案内が示される
    fn st31_dest_compares_against_state_not_previous_settings() {
        let dir = TempDir::new().unwrap();
        let state = dir.path().join("state.json");
        std::fs::write(&state, r#"{"repo":{"id":"id","url":"rest:http://old/a"}}"#).unwrap();
        let (_, old_url) = repo_state(&state).unwrap().unwrap();
        let notice = destination_warning(Some((&old_url, "present")), "rest:http://new/a").unwrap();
        assert!(notice.contains("rest:http://old/a"));
        assert!(notice.contains("手で消してください"));
    }

    #[test]
    // Scenario: 控えた保管庫が無ければ、保管先を設定しても元の保管庫の案内は出ない
    fn st31_dest_does_not_warn_without_state() {
        let dir = TempDir::new().unwrap();
        let state = dir.path().join("state.json");
        assert_eq!(repo_state(&state).unwrap(), None);
        assert!(destination_warning(None, "rest:http://new/a").is_none());
    }

    #[test]
    // Scenario: 鍵が無ければ、拠点内の暗号化を入れない
    fn st31_dest_encryption_requires_key_is_represented_by_setting() {
        let dir = TempDir::new().unwrap();
        let key = dir.path().join("offsite").join("key.json");
        assert!(!key.exists());
        assert!(!encryption_allowed(false, true));
        std::fs::create_dir_all(key.parent().unwrap()).unwrap();
        std::fs::write(&key, r#"{"fingerprint":"present"}"#).unwrap();
        assert!(key.exists());
        assert!(encryption_allowed(true, true));
    }

    #[test]
    // Scenario: 拠点内の暗号化を切れる
    fn st31_dest_encryption_can_be_disabled() {
        assert_eq!(
            set_encryption(&json!({BACKUP_ENCRYPT: true}), false)[BACKUP_ENCRYPT],
            "false"
        );
    }

    #[test]
    // Scenario: 走らせ直しでは、拠点内の暗号化の印は変わらない
    fn st31_dest_rerun_keeps_encryption_setting() {
        let settings = json!({BACKUP_ENCRYPT: true, "other": "unchanged"});
        let rerun = update_destination(&settings, Some(("rest:http://node:8000/a", "pw")));
        let second_run = update_destination(&rerun, Some(("rest:http://node:8000/a", "pw")));
        assert_eq!(rerun[BACKUP_ENCRYPT], true);
        assert_eq!(rerun["other"], "unchanged");
        assert_eq!(rerun[OFFSITE_URL], "rest:http://node:8000/a");
        assert_eq!(rerun[OFFSITE_PASSWORD], "pw");
        assert_eq!(second_run, rerun);
    }

    #[test]
    // Scenario: 紙の鍵で解いた組は、暗号化しない組と同じ形になる
    fn st31_decrypt_correct_paper_key_is_accepted() {
        let key = OffsiteKey::generate();
        let temp = TempDir::new().unwrap();
        let input = temp.path().join("input");
        let output = temp.path().join("output");
        fs::create_dir(&input).unwrap();
        let fingerprint = format!("{:x}", Sha256::digest(local_key(&key)))[..8].to_owned();
        fs::write(
            input.join("encryption.json"),
            format!(r#"{{"fingerprint":"{fingerprint}"}}"#),
        )
        .unwrap();
        let source = input.join("media");
        let identity = age_identity(&key);
        let recipient = identity.to_public();
        let encrypted =
            Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient)).unwrap();
        let mut file = File::create(&source).unwrap();
        let mut writer = encrypted.wrap_output(&mut file).unwrap();
        writer.write_all(b"private").unwrap();
        writer.finish().unwrap();
        let mut manifest = File::create(input.join("manifest.json")).unwrap();
        let encrypted =
            Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient)).unwrap();
        let mut writer = encrypted.wrap_output(&mut manifest).unwrap();
        writer.write_all(b"manifest").unwrap();
        writer.finish().unwrap();
        // 下の階層の同名のファイル（利用者の媒体）は印ではないので、解いて出力に残す（review R95）。
        fs::create_dir(input.join("files")).unwrap();
        let mut nested = File::create(input.join("files").join("encryption.json")).unwrap();
        let encrypted =
            Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient)).unwrap();
        let mut writer = encrypted.wrap_output(&mut nested).unwrap();
        writer.write_all(b"user file").unwrap();
        writer.finish().unwrap();
        decrypt_backup_set(&input, &output, key.as_str()).unwrap();
        assert_eq!(fs::read(output.join("media")).unwrap(), b"private");
        assert_eq!(fs::read(output.join("manifest.json")).unwrap(), b"manifest");
        assert!(!output.join("encryption.json").exists());
        assert_eq!(
            fs::read(output.join("files").join("encryption.json")).unwrap(),
            b"user file"
        );
    }

    #[test]
    fn st31_repo_state_reads_server_receipt_shape() {
        let dir = TempDir::new().unwrap();
        let state = dir.path().join("state.json");
        fs::write(
            &state,
            r#"{"url":"rest:http://node:8000/a","id":"repository-id","retention":{}}"#,
        )
        .unwrap();
        assert_eq!(
            repo_state(&state).unwrap(),
            Some((
                "repository-id".to_owned(),
                "rest:http://node:8000/a".to_owned()
            ))
        );
    }

    #[test]
    fn st31_key_enter_finds_nested_encrypted_set_fingerprints() {
        let dir = TempDir::new().unwrap();
        let set = dir.path().join("sets/weekly/encryption.json");
        fs::create_dir_all(set.parent().unwrap()).unwrap();
        fs::write(set, r#"{"encrypted":true,"fingerprint":"e8822aff"}"#).unwrap();
        let mut found = std::collections::BTreeSet::new();
        encrypted_set_fingerprints(dir.path(), &mut found).unwrap();
        assert_eq!(found.into_iter().collect::<Vec<_>>(), ["e8822aff"]);
    }

    // 入れ直し（spec distribution の enter）。サーバに同じ鍵がある・鍵を失った・組が無い、のどれでも通す
    #[test]
    fn st31_key_enter_accepts_the_same_key_while_encrypted_sets_remain() {
        let key = OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();
        let sets = std::collections::BTreeSet::from([local_fingerprint(&key)]);
        // サーバが同じ鍵を持つ（install-check の Q17 の手順）・鍵を失った（encrypt_key_missing）のどちらでも通す
        assert_eq!(
            enter_allowed(Some("28f0d853"), &sets, false, &key),
            Ok(String::new())
        );
        assert_eq!(enter_allowed(None, &sets, false, &key), Ok(String::new()));
        assert_eq!(
            enter_allowed(None, &Default::default(), false, &key),
            Ok(String::new())
        );
    }

    // `--replace` で新しい保管先を設定に書けなければ、平文の鍵の引き継ぎを残さない（review R92）
    #[test]
    fn st31_key_replace_removes_the_handoff_when_settings_cannot_be_written() {
        let dir = TempDir::new().unwrap();
        let (staged, handoff) = (
            dir.path().join("k.handoff.tmp"),
            dir.path().join("k.handoff"),
        );
        fs::write(&staged, "0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();

        let result = place_handoff(&staged, &handoff, || Err("server.json を書けない".into()));

        assert_eq!(result, Err("server.json を書けない".to_owned()));
        assert!(!handoff.exists());
        assert!(!staged.exists());

        // 書ければ引き継ぎは置かれたまま
        fs::write(&staged, "0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();
        assert_eq!(place_handoff(&staged, &handoff, || Ok(())), Ok(()));
        assert_eq!(
            fs::read_to_string(&handoff).unwrap(),
            "0123456789ABCDEFGHJKMNPQRSTVWXYZ"
        );
    }

    const KEY_A: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
    const KEY_B: &str = "ZYXWVTSRQPNMKJHGFEDCBA9876543210";

    // Scenario: サーバの控えと違う紙でも受け、2 つの指紋と戻し方を示す
    #[test]
    fn st31_key_enter_accepts_a_paper_that_differs_from_the_stored_copy_and_shows_both() {
        let other = OffsiteKey::parse(KEY_B).unwrap();
        let notice = enter_allowed(Some("28f0d853"), &Default::default(), false, &other).unwrap();
        assert!(notice.contains("28f0d853"), "{notice}");
        assert!(notice.contains(&other.fingerprint()), "{notice}");
        assert!(notice.contains("repo_mismatch"), "{notice}");
        assert!(notice.contains("offsite-key enter"), "{notice}");
        assert!(!notice.contains("--replace"), "{notice}");
        // 同じ紙・控えが無いときは示さない
        let key = OffsiteKey::parse(KEY_A).unwrap();
        assert_eq!(
            enter_allowed(Some("28f0d853"), &Default::default(), false, &key),
            Ok(String::new())
        );
        assert_eq!(
            enter_allowed(None, &Default::default(), false, &other),
            Ok(String::new())
        );
    }

    // Scenario: 組の指紋を読めるときは、控えと違ってもどれかの組と合う紙を受ける
    #[test]
    fn st31_key_enter_accepts_a_paper_matching_any_set_even_when_it_differs_from_the_copy() {
        let (key, other) = (
            OffsiteKey::parse(KEY_A).unwrap(),
            OffsiteKey::parse(KEY_B).unwrap(),
        );
        let both =
            std::collections::BTreeSet::from([local_fingerprint(&key), local_fingerprint(&other)]);
        let notice = enter_allowed(Some("28f0d853"), &both, false, &other).unwrap();
        assert!(notice.contains("repo_mismatch"), "{notice}");
        let only = std::collections::BTreeSet::from([local_fingerprint(&other)]);
        assert!(enter_allowed(Some("28f0d853"), &only, false, &other).is_ok());
    }

    // 組の指紋を読めて、どの組とも合わない紙は、控えがあっても無くても断る（判定の関数。置き場からの通しは下の
    // `st31_key_enter_from_places_rejects_a_paper_matching_no_set`）
    #[test]
    fn st31_key_enter_rejects_a_paper_matching_no_set_with_or_without_a_copy() {
        let (key, other) = (
            OffsiteKey::parse(KEY_A).unwrap(),
            OffsiteKey::parse(KEY_B).unwrap(),
        );
        let sets = std::collections::BTreeSet::from([local_fingerprint(&key)]);
        assert!(enter_allowed(Some("28f0d853"), &sets, false, &other).is_err());
        assert!(enter_allowed(Some(&other.fingerprint()), &sets, false, &other).is_err());
        assert!(enter_allowed(None, &sets, false, &other).is_err());
    }

    // 選んだ置き場が見えないときは、既定の置き場に合わない組があっても指紋を示して受ける（判定の関数。置き場からの
    // 通しは下の `st31_key_enter_from_places_accepts_when_the_chosen_folder_is_missing`）
    #[test]
    fn st31_key_enter_accepts_with_fingerprint_when_the_chosen_folder_is_unseen() {
        let (key, other) = (
            OffsiteKey::parse(KEY_A).unwrap(),
            OffsiteKey::parse(KEY_B).unwrap(),
        );
        // 既定の置き場の組の指紋は打ち込んだ紙と合わない
        let sets = std::collections::BTreeSet::from([local_fingerprint(&key)]);
        for stored in [None, Some("28f0d853")] {
            let notice = enter_allowed(stored, &sets, true, &other).unwrap();
            assert!(notice.contains(&other.fingerprint()), "{notice}");
            assert!(notice.contains("確かめられませんでした"), "{notice}");
        }
        assert!(enter_allowed(None, &Default::default(), true, &other)
            .unwrap()
            .contains("確かめられませんでした"));
    }

    #[test]
    fn st31_key_enter_does_not_warn_when_a_visible_set_matches_though_the_chosen_folder_is_unseen()
    {
        let key = OffsiteKey::parse(KEY_A).unwrap();
        let sets = std::collections::BTreeSet::from([local_fingerprint(&key)]);
        assert_eq!(enter_allowed(None, &sets, true, &key), Ok(String::new()));
    }

    /// 置き場 `sets` の下に、鍵 `key` で暗号化した組の印を置く。
    fn put_encrypted_set(sets: &Path, name: &str, key: &OffsiteKey) {
        let dir = sets.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("encryption.json"),
            json!({"encrypted": true, "fingerprint": local_fingerprint(key)}).to_string(),
        )
        .unwrap();
    }

    /// サーバの控え（`offsite\key.json`）を置く。
    fn put_key_json(path: &Path, key: &OffsiteKey) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, json!({"fingerprint": key.fingerprint()}).to_string()).unwrap();
    }

    // 試験の組み立ての打ち込みの差し込みがあれば、作る鍵はその鍵（Windows の通しの打ち直しが合う。review R114）
    #[test]
    fn st31_key_new_uses_the_typed_test_key_as_the_generated_key() {
        let typed = new_key(Some(KEY_A));
        assert_eq!(typed.as_str(), OffsiteKey::parse(KEY_A).unwrap().as_str());
        assert!(confirm_key(&typed, KEY_A));
        // 差し込みが無い（配る組み立て）・読めないときは乱数の鍵
        assert_ne!(new_key(None).as_str(), new_key(None).as_str());
        assert_ne!(new_key(Some("not-a-key")).as_str(), typed.as_str());
        // install-check.sh の差し替えの鍵は Crockford の字だけ（I・L・O・U を含まない）
        assert!(OffsiteKey::parse(&format!("ZYXWVTSRQPNMKJHGFEDCBA{}", "9876543210")).is_ok());
        assert!(OffsiteKey::parse(&format!("ZYXWVUTSRQPONMLKJHGFEDCBA{}", "9876543")).is_err());
    }

    // Scenario: 選んだ置き場が見えないときは、既定の置き場に合わない組があっても指紋を示して受ける
    #[test]
    fn st31_key_enter_from_places_accepts_when_the_chosen_folder_is_missing() {
        let (key, other) = (
            OffsiteKey::parse(KEY_A).unwrap(),
            OffsiteKey::parse(KEY_B).unwrap(),
        );
        let dir = TempDir::new().unwrap();
        let default = dir.path().join("state/backups/sets");
        let chosen = dir.path().join("E/ashiato-backups/sets");
        let key_json = dir.path().join("state/offsite/key.json");
        // 既定の置き場の組は鍵 A。設定に選んだ置き場はあるが、フォルダが無い（外付けがつながっていない）
        put_encrypted_set(&default, "20261201T000000Z-full", &key);
        for with_copy in [false, true] {
            if with_copy {
                put_key_json(&key_json, &key);
            }
            let notice = enter_decision(&key_json, &default, Some(&chosen), &other).unwrap();
            assert!(notice.contains(&other.fingerprint()), "{notice}");
            assert!(notice.contains("確かめられませんでした"), "{notice}");
        }
        // 外付けをつなぐと、選んだ置き場の組の指紋も読めるので、どの組とも合わない紙は断る
        put_encrypted_set(&chosen, "20261202T000000Z-full", &key);
        assert!(enter_decision(&key_json, &default, Some(&chosen), &other).is_err());
        // 選んだ置き場の組と合う紙は受ける（既定の置き場の組と合わなくても）
        let third = OffsiteKey::generate();
        put_encrypted_set(&chosen, "20261203T000000Z-full", &third);
        assert!(enter_decision(&key_json, &default, Some(&chosen), &third).is_ok());
    }

    // Scenario: 組の指紋を読めて、どの組とも合わない紙は、控えがあっても無くても断る
    #[test]
    fn st31_key_enter_from_places_rejects_a_paper_matching_no_set() {
        let (key, other) = (
            OffsiteKey::parse(KEY_A).unwrap(),
            OffsiteKey::parse(KEY_B).unwrap(),
        );
        let dir = TempDir::new().unwrap();
        let default = dir.path().join("state/backups/sets");
        let key_json = dir.path().join("state/offsite/key.json");
        put_encrypted_set(&default, "20261201T000000Z-full", &key);
        // 控えが無い・控えが組と同じ鍵・控えが打ち込んだ紙と同じ、のどれでも断る（選んだ置き場は設定に無い）
        assert!(enter_decision(&key_json, &default, None, &other).is_err());
        put_key_json(&key_json, &key);
        assert!(enter_decision(&key_json, &default, None, &other).is_err());
        put_key_json(&key_json, &other);
        assert!(enter_decision(&key_json, &default, None, &other).is_err());
        // 組と合う紙は、控えと違っても受けて 2 つの指紋を示す
        let notice = enter_decision(&key_json, &default, None, &key).unwrap();
        assert!(notice.contains(&other.fingerprint()) && notice.contains(&key.fingerprint()));
    }

    #[test]
    fn st31_installer_local_key_derivation_is_fixed() {
        let key = OffsiteKey::parse("0123456789ABCDEFGHJKMNPQRSTVWXYZ").unwrap();
        assert_eq!(key.fingerprint(), "28f0d853");
        assert_eq!(
            &format!("{:x}", Sha256::digest(local_key(&key)))[..8],
            "e8822aff"
        );
        // server（crates/server/src/backup/encryption_tests.rs）と同じ値。Python で独立に計算した
        assert_eq!(
            age_identity(&key).to_public().to_string(),
            "age1x3nckud4en0qsxx33k02wap7upj960dqz0f54kqsn889ez3xfezq7fhefa"
        );
        assert_eq!(
            &format!(
                "{:x}",
                Sha256::digest(bech32_secret(local_key(&key)).as_bytes())
            )[..16],
            "dc0c39392ac1c636"
        );
    }

    #[test]
    // Scenario: 違う鍵では解かない
    fn st31_decrypt_wrong_paper_key_is_rejected() {
        let key = OffsiteKey::generate();
        let temp = TempDir::new().unwrap();
        let input = temp.path().join("input");
        fs::create_dir(&input).unwrap();
        let fingerprint = format!("{:x}", Sha256::digest(local_key(&key)))[..8].to_owned();
        fs::write(
            input.join("encryption.json"),
            format!(r#"{{"fingerprint":"{fingerprint}"}}"#),
        )
        .unwrap();
        assert!(decrypt_backup_set(
            &input,
            &temp.path().join("output"),
            OffsiteKey::generate().as_str()
        )
        .is_err());
    }

    #[test]
    // Scenario: repair で設定を作り直すと、保管先の設定し直しを示す
    fn st31_lifecycle_repair_mentions_destination() {
        let notice = repair_notice();
        assert!(notice.contains("offsite-dest"));
        assert!(notice.contains("offsite-key enter"));
    }

    #[test]
    // Scenario: 消すときに保管庫の場所が示され、保管庫は残る
    fn st31_lifecycle_uninstall_keeps_the_offsite_repository() {
        let notice = uninstall_notice(&json!({OFFSITE_URL: "rest:http://node:8000/a"})).unwrap();
        assert!(notice.contains("rest:http://node:8000/a"));
        assert!(notice.contains("保管庫は消していません"));
        assert!(notice.contains("機器で手で消してください"));
    }

    #[test]
    // Scenario: 保管先を外しても、保管庫は残る
    fn st31_dest_off_notice_uses_settings_url_before_first_send() {
        let settings = json!({OFFSITE_URL: "rest:http://node:8000/a"});
        let notice = dest_off_notice(None, &settings).unwrap();
        assert!(notice.contains("保管庫の場所: rest:http://node:8000/a"));
        assert!(notice.contains("機器で手で消してください"));
        let notice = dest_off_notice(Some("rest:http://kept:8000/b"), &settings).unwrap();
        assert!(notice.contains("保管庫の場所: rest:http://kept:8000/b"));
        assert_eq!(dest_off_notice(None, &json!({})), None);
    }

    #[test]
    // Scenario: 控えた保管庫が無ければ、何も変えない
    fn st31_repo_new_missing_state_is_noop() {
        let dir = TempDir::new().unwrap();
        let state = dir.path().join("offsite").join("state.json");
        assert_eq!(repo_state(&state).unwrap(), None);
        assert!(!state.exists());
        assert!(!repo_new_path(&Layout::release())
            .display()
            .to_string()
            .is_empty());
        assert!(!repo_new_notice("rest:http://node:8000/a").contains("restic"));
    }
}
