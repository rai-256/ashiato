//! 拠点外の写しに使う鍵の生成・保管・指紋。

use std::fs;
#[cfg(not(windows))]
use std::fs::OpenOptions;
use std::io;
use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;

pub use ashiato_offsite_key::{KeyError, OffsiteKey};
#[cfg(not(windows))]
const KEY_FILE: &str = "offsite/key";
const FINGERPRINT_FILE: &str = "offsite/key.json";
const HANDOFF_FILE: &str = "offsite-key.handoff";

/// 引き継ぎを処理し、読み戻せた鍵の指紋を更新する。
pub fn load_or_import(state_dir: &Path, settings_dir: &Path) -> io::Result<Option<OffsiteKey>> {
    let handoff = settings_dir.join(HANDOFF_FILE);
    if handoff.exists() {
        match import_handoff(state_dir, &handoff) {
            Ok(true) => {}
            Ok(false) => {
                remove_fingerprint(state_dir);
                return Ok(None);
            }
            Err(error) => {
                remove_fingerprint(state_dir);
                return Err(error);
            }
        }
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
        let _ = fs::remove_file(handoff);
        return Ok(false);
    };
    let Ok(key) = OffsiteKey::parse(text.trim()) else {
        tracing::error!(kind = "key_import_failed", "拠点外の鍵の引き継ぎに失敗");
        let _ = fs::remove_file(handoff);
        return Ok(false);
    };
    import_handoff_with(
        &key,
        || read_stored(state_dir),
        |key| write_stored(state_dir, key),
    )
    .inspect_err(|_| {
        // The handoff is plaintext.  A credential-store failure must not
        // turn it into an indefinitely retained secret.
        let _ = fs::remove_file(handoff);
    })
    .and_then(|matches| {
        fs::remove_file(handoff)?;
        Ok(matches)
    })
}

fn import_handoff_with<R, W>(key: &OffsiteKey, read: R, write: W) -> io::Result<bool>
where
    R: Fn() -> io::Result<Option<OffsiteKey>>,
    W: Fn(&OffsiteKey) -> io::Result<()>,
{
    write(key)?;
    if read()?.as_ref() == Some(key) {
        Ok(true)
    } else {
        tracing::error!(kind = "key_import_failed", "拠点外の鍵の引き継ぎに失敗");
        Ok(false)
    }
}

pub fn read_stored(state_dir: &Path) -> io::Result<Option<OffsiteKey>> {
    #[cfg(windows)]
    {
        // Windows では資格情報ストアから読み、状態の置き場は使わない
        let _ = state_dir;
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
        let path = stored_path(state_dir);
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

#[cfg(test)]
pub(crate) fn import_handoff_with_for_test<R, W>(
    key: &OffsiteKey,
    read: R,
    write: W,
) -> io::Result<bool>
where
    R: Fn() -> io::Result<Option<OffsiteKey>>,
    W: Fn(&OffsiteKey) -> io::Result<()>,
{
    import_handoff_with(key, read, write)
}
