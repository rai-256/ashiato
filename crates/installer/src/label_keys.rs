/// 組み立てに焼き込んだラベル署名の公開鍵を返す。
pub fn trusted_public_keys() -> Vec<Vec<u8>> {
    option_env!("ASHIATO_LABEL_PUBLIC_KEYS")
        .unwrap_or_default()
        .split(',')
        .filter(|key| !key.is_empty())
        .filter_map(|key| hex::decode(key).ok())
        .filter(|key| key.len() == 32)
        .collect()
}

/// この実行ファイル向けのラベル署名を、組み込み鍵だけで検証する。
pub fn verify_label_signature(
    signature: &[u8],
    expected_number: &str,
    executable_name: &str,
    executable_sha256: &str,
) -> Result<(), ashiato_update_check::LabelVerificationError> {
    let keys = trusted_public_keys();
    let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    ashiato_update_check::verify_label_signature(
        signature,
        &refs,
        expected_number,
        executable_name,
        executable_sha256,
    )
}

mod hex {
    pub fn decode(input: &str) -> Result<Vec<u8>, ()> {
        if input.len() % 2 != 0 {
            return Err(());
        }
        input
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                let high = (pair[0] as char).to_digit(16).ok_or(())?;
                let low = (pair[1] as char).to_digit(16).ok_or(())?;
                Ok(((high << 4) | low) as u8)
            })
            .collect()
    }
}
