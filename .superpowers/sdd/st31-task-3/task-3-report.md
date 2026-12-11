# Task 3 実装報告

## 実装したこと

- `crates/server/src/offsite/key.rs` に、OS 乱数 160 bit からの Crockford base32 鍵生成、大小文字・区切りを許容する読み取り、SHA-256 先頭 8 文字の指紋を実装した。
- Linux では `state/offsite/key` を 0600、親ディレクトリを 0700 で保存するようにした。
- `settings/offsite-key.handoff` を起動時に取り込み、読み戻しが一致したときだけ削除する。不一致・不正形式では `key_import_failed` をログに残してファイルを保持する。
- 読み取り成功時は `offsite/key.json` に指紋を書き、読めない場合は指紋ファイルを消す。`service::run_service` から起動時に呼び出すよう接続した。
- Windows は `crates/winsvc` の安全な境界を介して `ashiato/offsite-key`、`CRED_PERSIST_LOCAL_MACHINE` の資格情報ストアを使うようにした。

## TDD Evidence

### RED

- `scripts/quiet-run st31-key-red -- cargo test -p ashiato-server st31_key_`
- 実装前に `crates/server/src/offsite/key.rs` が無く、module compile error で rc=101。対象機能が未実装であることによる期待どおりの失敗。

### GREEN

- `scripts/quiet-run st31-key-green3 -- cargo test -p ashiato-server st31_key_`: 4 passed。
- 最終 focused 実行は `scripts/verify-run 3.1` の test 側で PASS、`-- --list` も 4 本。

## 検証

- `scripts/verify-run 3.1`: test 側 PASS、Windows target clippy 側 PASS。
- `scripts/quiet-run st31-server-full-final -- cargo test -p ashiato-server`: 2787 passed、4 ignored、1 failed。失敗は既存の `ch34_tests::ch34_body_over_limit_is_413_and_stores_nothing` で、期待 389 に対し実測 390。Task 3 の変更とは無関係の既存テストとして未修正。
- `cargo fmt --all` と `git diff --check`: PASS。

## 変更ファイル

- `crates/server/src/offsite/mod.rs`
- `crates/server/src/offsite/key.rs`
- `crates/server/src/st31_offsite_tests.rs`
- `crates/server/src/service.rs`
- `crates/server/src/lib.rs`
- `crates/winsvc/src/lib.rs`
- `crates/winsvc/Cargo.toml`
- `crates/server/src/st31_tests.rs`（clippy の `unwrap_used` を避けるテスト記法のみ）
- `Cargo.lock`
- `openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl`

## Self-review

Task 3 の鍵生成、形式検証、保管、handoff 成功・不一致、指紋更新、起動経路、Windows 資格情報ストア境界を確認した。全体テストの既存 1 件の失敗は変更範囲外として残っている。

## Fix round 1 report

### 修正内容

- F1: 鍵の生成・解析・指紋を網依存なしの `crates/offsite-key` に移し、server と installer の双方から共有するようにした。
- F2: handoff は既存鍵があっても引き継ぎ鍵で置換し、書き込み後の読み戻し一致でだけ handoff を削除するようにした。不一致を注入する回帰テストを追加した。
- F3: Windows 資格情報ストアの `unsafe` を `crates/winsvc` に隔離する判断を D4 の直下へ記録した。
- F4: handoff の読み取り・書き込み・削除のioエラーでも古い指紋を削除するようにし、その回帰テストを追加した。

### Fix round の検証

- RED: `scripts/quiet-run red -- cargo test -p ashiato-server st31_key_handoff_stays_when_readback_does_not_match` — 既存鍵を上書きしない旧実装が `None` を返し、期待した引き継ぎ鍵と不一致で失敗。
- GREEN: `scripts/verify-run 3.1` — Task指定の鍵テスト（5本以上の存在確認を含む）PASS、Windows target clippy PASS。
- focused: `scripts/quiet-run focused -- cargo test -p ashiato-server st31_key_` — 5本PASS。
- 全体: `scripts/quiet-run full-server -- cargo test -p ashiato-server` — rc=0。
- `cargo fmt --all`、`git diff --check` — PASS。

### Self-review（fix round）

変更はF1〜F4に限定した。Windows実機の資格情報ストア動作はレビュー記録どおりTask 10のinstall-windowsで確認する範囲であり、このTaskでは検証していない。
