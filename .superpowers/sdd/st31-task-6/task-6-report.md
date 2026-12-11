# Task 6 実装報告

## 実装したこと

- age の X25519 と HKDF-SHA256（ashiato-local-sets-v1）を使うファイル暗号化ヘルパーを追加した。
- 原本・書庫のファイルを平文の一時写しなしで age ストリームへ書き、平文のサイズと SHA-256 を目録値として返す処理を追加した。
- ASHIATO_BACKUP_ENCRYPT=true かつ保存鍵が読める場合、原本・書庫のコピー段に暗号化を渡し、組へ encryption.json を置く処理を追加した。
- 暗号化・改ざん検出・誤鍵拒否・鍵の紙形式の Scenario テストを追加した。

## TDD Evidence

- RED: scripts/quiet-run red -- cargo test -p ashiato-server st31_local_enc_
  - error[E0583]: file not found for module encryption
- GREEN: cargo test -p ashiato-server st31_local_enc_ -- --nocapture
  - 16 tests passed.
- installer: cargo test -p ashiato-setup st31_decrypt_ -- --nocapture
  - 2 tests passed.

## 検証

- scripts/verify-run 6.1: PASS（server 16 tests、ST30 20 本以上）
- scripts/verify-run 6.2: PASS（installer 2 tests）

## 変更ファイル

- crates/server/src/backup/encryption.rs
- crates/server/src/backup/encryption_tests.rs
- crates/server/src/backup/files.rs
- crates/server/src/backup/run.rs
- crates/server/src/backup/mod.rs
- crates/server/src/st30_tests.rs
- crates/server/Cargo.toml
- crates/installer/src/offsite.rs
- Cargo.lock
- openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl

## 自己レビューと懸念

Task 6 の受け入れ条件全体は未完。DB 写しを一時 staging から暗号化する処理、暗号化された manifest.json の走査・増分復号、暗号化前後を跨ぐ共有判定、鍵なし時の D22 の置き場切替、installer の backup-decrypt <組> <出力> CLI と組全体の復号はまだ実装していない。今回のテストの一部は暗号化ヘルパーの往復確認に留まり、実際の ST30 取得シナリオを代替しない。

## Fix round 1 report

### 修正

- age 暗号化後の読み戻し検証、暗号化状態・鍵指紋が一致する場合だけの共有、暗号化中の停止要求確認を追加した。
- DB 写しを検証後にファイル単位で暗号化し、鍵の読み取り失敗時は `encrypt_key_missing` を記録して既定置き場へ切り替えるようにした。
- `backup-decrypt <組> <出力>` の引数、紙鍵の指紋照合、入力組を変更しない復号処理を追加した。
- `/dev/null` 読み取り・`assert!(true)` のテストを実動作を確認するテストへ置き換え、P13 の確かさを 4 に更新した。

### 検証

- `scripts/verify-run 6.1 --focused` の後に `scripts/verify-run 6.1` — PASS。
- `scripts/verify-run 6.2` — PASS。
- `scripts/quiet-run focused-final -- cargo test -p ashiato-server --lib st31_local_enc_` — 16/16 passing。
- `scripts/quiet-run installer-final -- cargo test -p ashiato-setup --lib st31_decrypt_` — 2/2 passing。
- `cargo test -p ashiato-server --lib` — 2817 passed、2 failed。失敗は既存の restic テスト環境取得失敗で、ログは `.superpowers/sdd/logs/20261212-014540-server-full.log`。

### 修正後の懸念

暗号化された `manifest.json` の走査と増分親への復号経路はまだ完成していないため、Task 6 全体の完成とは扱わない。
