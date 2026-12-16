//! 拠点内の組のファイル単位暗号化（ST31 D5）。

use age::x25519::{Identity, Recipient};
use age::{Decryptor, Encryptor};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::str::FromStr;

const INFO: &[u8] = b"ashiato-local-sets-v1";
const BUFFER: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncryptionKey([u8; 32]);

pub fn key_from_text(key: &ashiato_offsite_key::OffsiteKey) -> EncryptionKey {
    let mut bytes = [0_u8; 32];
    Hkdf::<Sha256>::new(None, key.as_str().as_bytes())
        .expand(INFO, &mut bytes)
        .expect("HKDF の出力長は固定で正しい");
    EncryptionKey(bytes)
}

fn identity(key: &EncryptionKey) -> Identity {
    Identity::from_str(&bech32_secret(key.0)).expect("導いた age 鍵は正しい形")
}

fn recipient(key: &EncryptionKey) -> Recipient {
    identity(key).to_public()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMark {
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptionMark {
    pub encrypted: bool,
    pub fingerprint: String,
    pub kind: String,
    pub seq: u64,
    pub depends_on: Option<String>,
    pub place: String,
    #[serde(default)]
    pub taken_at: Option<String>,
}

impl EncryptionMark {
    pub fn new(
        key: &EncryptionKey,
        kind: &str,
        seq: u64,
        depends_on: Option<&str>,
        place: &str,
        taken_at: Option<&str>,
    ) -> Self {
        let fingerprint = key_fingerprint(key);
        Self {
            encrypted: true,
            fingerprint,
            kind: kind.to_owned(),
            seq,
            depends_on: depends_on.map(ToOwned::to_owned),
            place: place.to_owned(),
            taken_at: taken_at.map(ToOwned::to_owned),
        }
    }
}

pub fn key_fingerprint(key: &EncryptionKey) -> String {
    format!("{:x}", Sha256::digest(key.0))[..8].to_owned()
}

pub fn encrypt_file(source: &Path, target: &Path, key: &EncryptionKey) -> io::Result<FileMark> {
    encrypt_file_with_stop(source, target, key, || false)
}

/// メモリ上の目録を、平文ファイルを作らずに暗号化する。
pub fn encrypt_bytes(bytes: &[u8], target: &Path, key: &EncryptionKey) -> io::Result<()> {
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?;
    let recipient = recipient(key);
    let encryptor = Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))
        .map_err(io::Error::other)?;
    let mut writer = encryptor
        .wrap_output(&mut output)
        .map_err(io::Error::other)?;
    writer.write_all(bytes)?;
    writer.finish().map_err(io::Error::other)?;
    output.sync_all()
}

pub fn decrypt_bytes(source: &Path, key: &EncryptionKey) -> io::Result<Vec<u8>> {
    let input = File::open(source)?;
    let decryptor = Decryptor::new(input).map_err(io::Error::other)?;
    let identity = identity(key);
    let mut reader = decryptor
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
        .map_err(io::Error::other)?;
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// 暗号化中にも停止要求を確認する。出力先は呼び出し側が `.part` 内に用意する。
pub fn encrypt_file_with_stop(
    source: &Path,
    target: &Path,
    key: &EncryptionKey,
    mut stopped: impl FnMut() -> bool,
) -> io::Result<FileMark> {
    let input = File::open(source)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)?;
    let recipient = recipient(key);
    let encryptor = Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))
        .map_err(io::Error::other)?;
    let mut writer = encryptor
        .wrap_output(&mut output)
        .map_err(io::Error::other)?;
    let mark = digest_and_copy(input, &mut writer, &mut stopped)?;
    writer.finish().map_err(io::Error::other)?;
    output.sync_all()?;
    verify_encrypted_file(target, key, &mark, &mut stopped)?;
    Ok(mark)
}

pub fn decrypt_file(source: &Path, target: &Path, key: &EncryptionKey) -> io::Result<()> {
    let input = File::open(source)?;
    let decryptor = Decryptor::new(input).map_err(io::Error::other)?;
    let identity = identity(key);
    let mut reader = decryptor
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
        .map_err(io::Error::other)?;
    // 解いた平文は持ち主だけが読める（review R91）
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut output = options.open(target)?;
    io::copy(&mut reader, &mut output)?;
    output.sync_all()
}

/// 暗号文を平文ファイルに落とさず、復号しながら目録の値を確かめる。
pub fn verify_encrypted_file(
    source: &Path,
    key: &EncryptionKey,
    expected: &FileMark,
    stopped: &mut impl FnMut() -> bool,
) -> io::Result<()> {
    let input = File::open(source)?;
    let decryptor = Decryptor::new(input).map_err(io::Error::other)?;
    let identity = identity(key);
    let mut reader = decryptor
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
        .map_err(io::Error::other)?;
    let actual = digest_and_copy(&mut reader, &mut io::sink(), stopped)?;
    if actual == *expected {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "暗号文の確かめに失敗",
        ))
    }
}

fn bech32_secret(bytes: [u8; 32]) -> String {
    const CHARSET: &[u8; 32] = b"qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    const HRP: &str = "age-secret-key-";
    let mut data = Vec::with_capacity(52);
    let mut accumulator = 0_u32;
    let mut bits = 0_u8;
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
    let mut values = hrp_expand(HRP);
    values.extend(data.iter().copied());
    values.extend([0; 6]);
    let checksum = bech32_polymod(&values) ^ 1;
    data.extend((0..6).map(|index| ((checksum >> (5 * (5 - index))) & 31) as u8));
    let encoded: String = data
        .into_iter()
        .map(|value| CHARSET[value as usize] as char)
        .collect();
    format!("{HRP}1{encoded}")
}

fn hrp_expand(hrp: &str) -> Vec<u8> {
    let mut values: Vec<u8> = hrp.bytes().map(|byte| byte >> 5).collect();
    values.push(0);
    values.extend(hrp.bytes().map(|byte| byte & 31));
    values
}

fn bech32_polymod(values: &[u8]) -> u32 {
    const GENERATORS: [u32; 5] = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];
    values.iter().fold(1_u32, |checksum, value| {
        let top = checksum >> 25;
        let mut next = (checksum & 0x1ffffff) << 5 ^ u32::from(*value);
        for (index, generator) in GENERATORS.iter().enumerate() {
            if (top >> index) & 1 == 1 {
                next ^= generator;
            }
        }
        next
    })
}

fn digest_and_copy(
    mut input: impl Read,
    output: &mut impl Write,
    stopped: &mut impl FnMut() -> bool,
) -> io::Result<FileMark> {
    let mut hash = Sha256::new();
    let mut buffer = vec![0_u8; BUFFER].into_boxed_slice();
    let mut size = 0_u64;
    loop {
        if stopped() {
            return Err(io::Error::other("サーバが止まる"));
        }
        let read = input.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
        output.write_all(&buffer[..read])?;
        size += read as u64;
    }
    Ok(FileMark {
        size,
        sha256: format!("{:x}", hash.finalize()),
    })
}

/// 試験の固定値（受け手の文字列）。導き方を変えたら落ちる（review/code.md R12）。
#[cfg(test)]
pub(crate) fn recipient_text_for_test(key: &EncryptionKey) -> String {
    recipient(key).to_string()
}

/// 試験の固定値（age の秘密の文字列の SHA-256）。秘密そのものは試験にも書かない。
#[cfg(test)]
pub(crate) fn secret_digest_for_test(key: &EncryptionKey) -> String {
    format!("{:x}", Sha256::digest(bech32_secret(key.0).as_bytes()))
}
