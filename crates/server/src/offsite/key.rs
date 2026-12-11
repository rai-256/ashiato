//! 拠点外の写しに使う鍵の生成・保管・指紋。

use std::fs;
#[cfg(not(windows))]
use std::fs::OpenOptions;
use std::io;
use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;

use rand::RngCore as _;
use sha2::{Digest as _, Sha256};

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
#[cfg(not(windows))]
const KEY_FILE: &str = "offsite/key";
const FINGERPRINT_FILE: &str = "offsite/key.json";
const HANDOFF_FILE: &str = "offsite-key.handoff";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OffsiteKey(String);

impl OffsiteKey {
    /// OS の暗号論的乱数から 160 ビットの鍵を作る。
    pub fn generate() -> Self {
        let mut bytes = [0_u8; 20];
        rand::rngs::OsRng.fill_bytes(&mut bytes);
        let mut encoded = String::with_capacity(32);
        let mut buffer = 0_u32;
        let mut bits = 0_u8;
        for byte in bytes {
            buffer = (buffer << 8) | u32::from(byte);
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                encoded.push(ALPHABET[((buffer >> bits) & 31) as usize] as char);
            }
        }
        Self(encoded)
    }

    /// 大文字小文字と区切りを無視して、鍵の正規形を読む。
    pub fn parse(value: &str) -> Result<Self, KeyError> {
        let normalized: String = value
            .chars()
            .filter(|character| !character.is_ascii_whitespace() && *character != '-')
            .map(|character| character.to_ascii_uppercase())
            .collect();
        if normalized.len() != 32
            || !normalized
                .bytes()
                .all(|character| ALPHABET.contains(&character))
        {
            return Err(KeyError::InvalidFormat);
        }
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 鍵の SHA-256 の先頭 8 文字を返す。
    pub fn fingerprint(&self) -> String {
        let digest = Sha256::digest(self.0.as_bytes());
        format!("{:x}", digest)[..8].to_owned()
    }
}

#[derive(Debug)]
pub enum KeyError {
    InvalidFormat,
}

impl std::fmt::Display for KeyError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "offsite key format is invalid")
    }
}

impl std::error::Error for KeyError {}

/// 引き継ぎを処理し、読み戻せた鍵の指紋を更新する。
pub fn load_or_import(state_dir: &Path, settings_dir: &Path) -> io::Result<Option<OffsiteKey>> {
    let handoff = settings_dir.join(HANDOFF_FILE);
    if handoff.is_file() && !import_handoff(state_dir, &handoff)? {
        remove_fingerprint(state_dir);
        return Ok(None);
    }
    match read_stored(state_dir) {
        Ok(Some(key)) => {
            write_fingerprint(state_dir, &key)?;
            Ok(Some(key))
        }
        Ok(None) => {
            remove_fingerprint(state_dir);
            Ok(None)
        }
        Err(error) => {
            remove_fingerprint(state_dir);
            Err(error)
        }
    }
}

fn import_handoff(state_dir: &Path, handoff: &Path) -> io::Result<bool> {
    let bytes = fs::read(handoff)?;
    let Ok(text) = std::str::from_utf8(&bytes) else {
        tracing::error!(kind = "key_import_failed", "拠点外の鍵の引き継ぎに失敗");
        return Ok(false);
    };
    let Ok(key) = OffsiteKey::parse(text.trim()) else {
        tracing::error!(kind = "key_import_failed", "拠点外の鍵の引き継ぎに失敗");
        return Ok(false);
    };
    if let Some(existing) = read_stored(state_dir)? {
        if existing != key {
            tracing::error!(kind = "key_import_failed", "拠点外の鍵の引き継ぎに失敗");
            return Ok(false);
        }
    } else {
        write_stored(state_dir, &key)?;
    }
    if read_stored(state_dir)?.as_ref() == Some(&key) {
        fs::remove_file(handoff)?;
        Ok(true)
    } else {
        tracing::error!(kind = "key_import_failed", "拠点外の鍵の引き継ぎに失敗");
        Ok(false)
    }
}

pub fn read_stored(_state_dir: &Path) -> io::Result<Option<OffsiteKey>> {
    #[cfg(windows)]
    {
        ashiato_winsvc::read_offsite_key()
            .map_err(io::Error::other)?
            .map(|value| {
                OffsiteKey::parse(&value)
                    .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid offsite key"))
            })
            .transpose()
    }
    #[cfg(not(windows))]
    {
        let path = stored_path(_state_dir);
        match fs::read_to_string(path) {
            Ok(value) => OffsiteKey::parse(value.trim())
                .map(Some)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid offsite key")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

fn write_stored(state_dir: &Path, key: &OffsiteKey) -> io::Result<()> {
    #[cfg(windows)]
    {
        let _ = (state_dir, key);
        ashiato_winsvc::write_offsite_key(key.as_str()).map_err(io::Error::other)
    }
    #[cfg(not(windows))]
    {
        let path = stored_path(state_dir);
        create_private_dir(path.parent().unwrap_or(state_dir))?;
        let temporary = path.with_extension("tmp");
        let mut options = OpenOptions::new();
        options.create(true).truncate(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        std::io::Write::write_all(&mut file, key.as_str().as_bytes())?;
        file.sync_all()?;
        fs::rename(temporary, path)
    }
}

fn write_fingerprint(state_dir: &Path, key: &OffsiteKey) -> io::Result<()> {
    let path = state_dir.join(FINGERPRINT_FILE);
    create_private_dir(path.parent().unwrap_or(state_dir))?;
    fs::write(
        path,
        format!("{{\"fingerprint\":\"{}\"}}\n", key.fingerprint()),
    )
}

fn remove_fingerprint(state_dir: &Path) {
    let _ = fs::remove_file(state_dir.join(FINGERPRINT_FILE));
}

#[cfg(not(windows))]
fn stored_path(state_dir: &Path) -> PathBuf {
    state_dir.join(KEY_FILE)
}

fn create_private_dir(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) fn write_stored_for_test(state_dir: &Path, key: &OffsiteKey) -> io::Result<()> {
    write_stored(state_dir, key)
}
