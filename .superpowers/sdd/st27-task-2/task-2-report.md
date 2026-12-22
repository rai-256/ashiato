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

## Fix round 1

- F1: 端末の標準入力では `rpassword` を使ってエコーを抑止し、パイプ入力は従来どおり読み取るようにした。
- F2: 未知の引数のエラーは `=` より前の引数名だけを出し、資格情報の値を標準エラーへ出さないようにした。
- F3: 依存関係テストを `cargo metadata` の resolve graph 全体の推移的探索へ変更し、`ashiato-server` の package metadata も必須にした。
- F4: 接続先検査テストへ collector-windows と同じ拒否・受入れ例（userinfo、大文字 scheme、末尾 `/` を含む）を追加した。
- F5: 失敗理由・資格情報値の不在を確認し、拒否経路ごとに `TcpListener` への接続が無いことを確認した。

### Fix の検証

- focused: `scripts/quiet-run st27-fix-final -- cargo test -p ashiato-ai-satellite st27_cli_` — 10 passed; 0 failed。
- gate: `scripts/quiet-run verify-2.1-final -- scripts/verify-run 2.1` — rc=0、test / Windows clippy / licenses / SPDX の 4 検証が PASS。証跡は `openspec/changes/st27-ai-satellite/evidence.jsonl`。

## Fix round 1 自己レビュー

- F1〜F5 の指摘に対応し、Task 3 以降の通信機能は追加していない。
- Windows の実資格情報マネージャ実行と `--config-dir` の意味は、指摘どおり Task 10 / final review の確認範囲として残る。

## Fix round 2

- F5: 平文の loopback 外接続先を拒否するテストで、`TcpListener` の URL からポートを引き継ぎ、host だけを `ashiato.example.test` に差し替えた。これにより、接続無しの確認対象がテストの接続先と結び付いた。

### Fix round 2 の検証

- focused: `scripts/quiet-run st27-f5 -- cargo test -p ashiato-ai-satellite st27_cli_rejects_cleartext_off_loopback_before_credential_read` — 1 passed; 0 failed。
- suite: `scripts/quiet-run st27-f5-suite -- cargo test -p ashiato-ai-satellite st27_cli_` — 10 passed; 0 failed。
- gate: `scripts/quiet-run st27-2.1-f5 -- scripts/verify-run 2.1` — rc=0、test / Windows clippy / licenses / SPDX の 4 検証が PASS。証跡は `openspec/changes/st27-ai-satellite/evidence.jsonl`。

## Fix round 2 自己レビュー

- F5 のみを修正し、実装コード・他のテスト・Task 3 以降の機能は変更していない。
- 既存レビューで保留された Windows 実資格情報マネージャ実行と `--config-dir` の確認は変更していない。

## Fix round 3

- F5: 平文の loopback 外接続先のテストを、実際に `0.0.0.0:<空きポート>` へ bind した `TcpListener` の URL に変更した。これにより、検査が通信前に拒否することと、将来誤って通信した場合に同じ listener が接続を検出することを確認できる。
- F9: `run(...)` 呼び出しを rustfmt の形に整えた。

### Fix round 3 の検証

- focused: `scripts/quiet-run st27-f5-f9-focused -- cargo test -p ashiato-ai-satellite st27_cli_rejects_cleartext_off_loopback_before_credential_read && cargo fmt --all --check` — rc=0、1 passed、format check PASS。
- suite: `scripts/quiet-run st27-fix3-suite -- cargo test -p ashiato-ai-satellite st27_cli_` — 10 passed; 0 failed。
- gate: `scripts/quiet-run st27-fix3-gate -- scripts/verify-run 2.1` — rc=0、test / Windows clippy / licenses / SPDX の 4 検証が PASS。証跡は `openspec/changes/st27-ai-satellite/evidence.jsonl`。

### Fix round 3 自己レビュー

- 開いていた F5 と F9 だけを修正し、Task 3 以降の通信機能は追加していない。
- Windows 実資格情報マネージャ実行と `--config-dir` の意味は、指定どおり Task 10 / final review の確認範囲として残した。
