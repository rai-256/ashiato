# Task 2 実装報告

## 実装内容

- `crates/ai-satellite` を workspace に追加し、`ashiato-ai` バイナリを作成した。
- `credential set` / `credential clear` と、資格情報名・未知の引数の検査を実装した。
- Windows では `ashiato-winsvc` の generic credential 境界を使い、非 Windows では `0600` の `ashiato-ai/<名前>.credential` を使うようにした。
- `serve` の接続先検査を実装し、loopback の `http` と任意 host の `https` のみを受け、検査と資格情報読込後まで通信しないようにした。
- 10 個の `st27_cli_` 統合テストと Scenario 印を追加した。

## TDD Evidence

- RED: `cargo test -p ashiato-ai-satellite st27_cli_ -- --nocapture`。空のバイナリ／ライブラリでは 9 テストが失敗し、資格情報保存・引数拒否・接続先検査が未実装であることを確認した。
- GREEN: 同じコマンドで `10 passed; 0 failed`。

## 検証

- `cargo test -p ashiato-ai-satellite`: 10 passed。
- `scripts/verify-run 2.1`: Scenario テスト PASS、Windows target Clippy PASS、SPDX PASS。
- `cargo clippy -p ashiato-ai-satellite --all-targets --target x86_64-pc-windows-gnu -- -D warnings`: PASS。
- 初回の `tools/check-licenses.sh` は `web/node_modules` 不在で FAIL したが、既存の `web/package-lock.json` に対して `npm --prefix web ci --ignore-scripts` を実行して依存を復元した。その後の `scripts/verify-run 2.1` では `check-licenses.sh` も PASS（Node 255 件、不許可 0 件）になった。

## 変更ファイル

- `Cargo.toml`, `Cargo.lock`
- `crates/ai-satellite/Cargo.toml`
- `crates/ai-satellite/src/lib.rs`
- `crates/ai-satellite/src/bin/ashiato-ai.rs`
- `crates/ai-satellite/tests/st27_cli.rs`
- `openspec/changes/st27-ai-satellite/evidence.jsonl`

## 自己レビュー

Task 3 以降の MCP 通信や衛星向け API 呼び出しは実装していない。資格情報値は成功時の出力に出さず、serve は資格情報の読込前に接続を開始しない。最新の `scripts/verify-run 2.1` は 4 検証すべて PASS。
