//! 拠点外の写しに使う鍵の形・生成・指紋。

use rand::RngCore as _;
use sha2::{Digest as _, Sha256};

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Clone, Eq, PartialEq)]
pub struct OffsiteKey(String);

/// 鍵の字は出さない（`{:?}` で組み立てたログや誤りの文に混ざらない）。
impl std::fmt::Debug for OffsiteKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("OffsiteKey(..)")
    }
}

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

    /// 正規化した32文字の鍵を返す。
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
