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
    let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    ashiato_update_check::verify_label_signature(
        signature,
        &refs,
        expected_number,
        executable_name,
        executable_sha256,
    )
}
