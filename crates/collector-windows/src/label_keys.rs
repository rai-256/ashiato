/// 組み立てに焼き込んだラベル署名の公開鍵を返す。
pub fn trusted_public_keys() -> Vec<Vec<u8>> {
    ashiato_build_stamp::trusted_label_public_keys(
        option_env!("ASHIATO_LABEL_PUBLIC_KEYS"),
        #[cfg(ashiato_test_build)]
        std::env::var("ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY")
            .ok()
            .as_deref(),
        #[cfg(not(ashiato_test_build))]
        None,
    )
}

/// この実行ファイル向けのラベル署名を、組み込み鍵だけで検証する。
pub fn verify_label_signature(
    signature: &[u8],
    expected_number: &str,
    executable_name: &str,
    executable_sha256: &str,
) -> Result<(), ashiato_update_check::LabelVerificationError> {
    let keys = trusted_public_keys();
    ashiato_update_check::verify_label_signature_owned(
        signature,
        &keys,
        expected_number,
        executable_name,
        executable_sha256,
    )
}

/// 起動時に、自分の実行ファイル横の署名ファイルを組み込み鍵で確かめる。
pub fn verify_current_executable() -> anyhow::Result<()> {
    use sha2::{Digest as _, Sha256};

    let executable = std::env::current_exe()?;
    let executable_name = executable
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| anyhow::anyhow!("実行ファイルの名前が読めない"))?;
    let signature = executable
        .parent()
        .ok_or_else(|| anyhow::anyhow!("実行ファイルの置き場が読めない"))?
        .join(format!(
            "ashiato-label-{}-build.sig",
            env!("ASHIATO_VERSION")
        ));
    let bytes = std::fs::read(&executable)?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let signature_bytes = std::fs::read(&signature).map_err(|error| {
        anyhow::anyhow!(
            "ラベル署名ファイルが無い: {} ({error})",
            signature.display()
        )
    })?;
    verify_label_signature(
        &signature_bytes,
        env!("ASHIATO_VERSION"),
        executable_name,
        &digest,
    )
    .map_err(|error| anyhow::anyhow!("ラベル署名が合わない: {error:?}"))
}
