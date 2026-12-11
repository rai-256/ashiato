# Task 4 実装報告

## 実装内容

- `offsite-key new` / `--replace` / `enter` の鍵表示、紙への案内、3 回の打ち直し、handoff ファイル、サーバ再起動・指紋確認を追加。
- `offsite-dest` と `backup-encrypt` の引数検証、`server.json` の自分の項目だけの更新、状態 URL の変更警告、鍵の有無確認、再起動と案内を追加。
- `offsite-repo new` の状態読み取り、request handoff、控えが無い場合の no-op、旧保管庫の案内を追加。
- uninstall / repair に拠点外保管庫を消さない案内を追加し、CLI 引数解析を拡張。

## テスト

- 指定検証: `scripts/verify-run 4.1` PASS、`4.2` PASS、`4.3` PASS、`4.4` PASS。
- 全体: `scripts/quiet-run st31-installer-full-final -- cargo test -p ashiato-setup` — lib 194/194、main 25/25 PASS。
- 品質: `scripts/quiet-run st31-installer-clippy -- cargo clippy -p ashiato-setup --all-targets -- -D warnings` — PASS。
- `scripts/check_scenarios.py .` は change 全体の未実装 Task 由来の Scenario 91 件が未担保で FAIL。Task 4 の追加印自体は対象テストに置いた。

## TDD Evidence

- RED: `scripts/quiet-run st31-key-red -- cargo test -p ashiato-setup st31_key_` — 4 件が `todo!()` の `not yet implemented` で失敗。実装前の振る舞いを検出するテストとして期待どおり。
- GREEN: `cargo test -p ashiato-setup offsite::tests::st31_ -- --nocapture` — 17/17 PASS。

## 変更ファイル

- `crates/installer/src/offsite.rs`
- `crates/installer/src/commands.rs`
- `crates/installer/src/lib.rs`
- `crates/installer/src/main.rs`
- `openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl`

## 自己レビュー・懸念

- Windows の管理者権限、資格情報ストア、サービス、rest-server を使う通し試験は Task 10 の Windows CI の責務であり、この Linux session では実行していない。
- `backup-decrypt` は後続 Task 6.2 の責務として CLI から除去した。

## Fix round 1

- F1: 鍵の 3 回制限、対話端末の判定、既存鍵・置換可否、紙の案内、ACL 付き命令、設定値とパスワード、restic 非接続を実際の純粋関数テストで検証するよう整理した。
- F2: 非対話端末の確認を鍵生成より前へ移動した。
- F3: handoff は空ファイルへ ACL を先に適用し、鍵を書いた一時ファイルを rename する順序にした。
- F4: `--replace` は既存の保管先とパスワードを必須にし、設定更新をサーバ再起動より前へ移動した。空のパスワードは書かない。
- F5: `offsite-dest` 設定後に紙へ書く URL と `docs/install.md` の場所を表示するようにした。
- F7: Task 6 の `backup-decrypt` を parser・昇格・dispatch から除去した。

### Fix verification

- `scripts/verify-run 4.1`, `4.2`, `4.3`, `4.4`: すべて PASS、rc=0（evidence.jsonl に記録）。
- 補助実行 `scripts/quiet-run actual-offsite-lib -- cargo test -p ashiato-setup --lib 'st31_'`: 18/18 PASS。
- `scripts/quiet-run full-cargo -- cargo test --workspace`: rc=0。
- `python3 scripts/check_scenarios.py .`: change の他 Task 由来 Scenario 91 件不足で FAIL（既存の Task 4 外の未実装範囲）。

### Fix report

レビュー指摘 F1〜F5、F7 の修正を上記のとおり実施した。実行したテストは `cargo test -p ashiato-setup --lib 'st31_'`（18/18 PASS）、`cargo test --workspace`（rc=0）、および各 `scripts/verify-run 4.x`（全 PASS）。
