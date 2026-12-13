# Task 4 実装報告

## 実装したこと

- installer と Windows collector の `build.rs` が `tools/release/label-keys/*.pub` を raw Ed25519 公開鍵として焼き込み、試験組み立て時だけ指定された試験用環境変数の鍵を追加するようにした。
- 両 crate に組み込み鍵の読み出し・署名検証の薄い入口を追加し、installer に `st64_keys_` の空鍵試験を追加した。
- `package.sh windows --test-build` が collector も試験組み立てし、使い捨て鍵で署名ファイルを作り、公開鍵を zip の置き場の外へ出し、秘密鍵を削除するようにした。
- 配る成果物の試験用環境変数名の検査、`build.sh` と `package.sh` の Scenario self-test、新しい `label-embed-check.sh`、Windows CI の実地 step を追加した。

## TDD Evidence

### RED

`scripts/quiet-run st64-red -- cargo test -p ashiato-setup st64_keys_` を実行し、`label_keys` module が無いため `error[E0583]: file not found for module label_keys` で失敗した。未実装の鍵入口をテストが検出することを確認した。

### GREEN

`scripts/quiet-run st64-rust-full -- cargo test -p ashiato-setup st64_keys_ --lib` が PASS。`st64_keys_empty_build_rejects_every_signature` 1 本が実行された。

## 検証

- `tools/release/package.sh --self-test` PASS
- `tools/release/label-embed-check.sh --self-test` PASS
- `bash -n tools/release/package.sh tools/release/build.sh tools/release/check-artifacts.sh tools/release/label-embed-check.sh` PASS
- `cargo fmt --all` 実行後、Rust focused test PASS

commit 前の試行では組み立て印の `.dirty` を検出したが、trap の一時置き場リークも修正して commit 後に `scripts/verify-run 4.1` を再実行した。6 個の検証コマンドはすべて PASS。`check-artifacts.sh` は 875 秒、`build.sh` は 188 秒かかった。Windows の実地 job 自体は下流手元では実行していない。

## 変更ファイル

- `.github/workflows/ci.yml`
- `crates/installer/build.rs`, `crates/installer/src/lib.rs`, `crates/installer/src/label_keys.rs`, `crates/installer/Cargo.toml`
- `crates/collector-windows/build.rs`, `crates/collector-windows/src/lib.rs`, `crates/collector-windows/src/label_keys.rs`, `crates/collector-windows/Cargo.toml`
- `tools/release/build.sh`, `tools/release/package.sh`, `tools/release/check-artifacts.sh`, `tools/release/label-embed-check.sh`

## Self-review

公開鍵は配る組み立てで鍵が無くても空一覧になり、試験用環境変数は `ASHIATO_RELEASE=1` の組み立てでは読まない。試験用秘密鍵は `$TMPDIR` 内で作成し、出力先には公開鍵のみを残す。Windows CI の実地確認は未実行（Linux 下流では環境上実行できない）。

## Fix round 1

レビュー F1〜F7 を修正した。

- 試験用公開鍵の環境変数は build.rs で読まず、`cfg(ashiato_test_build)` の実行時コードだけで読むようにした。release binary に試験用環境変数名を残さない。
- 公開鍵の PEM 読込、Ed25519 SPKI 検証、鍵一覧の hex 化・復元を `ashiato-build-stamp` に共通化した。不正な `.pub` は組み立てを失敗させる。
- `st64_keys_` は共有署名材料の正しい署名ファイルを空の信頼鍵で拒否することを確認する。
- `label-embed-check.sh --self-test` は fake cargo と fake binary を使って `check_embedded` の段階順を実際に呼び、正しい鍵の署名を通し、別鍵の署名を拒否する。
- self-test の一時作業木が trap の上書きで残らないよう、検査呼出しを subshell に分離した。

### Fix round verification

- `scripts/verify-run 4.1`（commit 後）: 6 検証すべて PASS。`check-artifacts.sh --self-test` も rc=0。
- `tools/release/label-embed-check.sh --self-test`: PASS、残留一時フォルダなし。
- `cargo test -p ashiato-setup --lib st64_keys_`: 1/1 passing。

Fix commit: `54cf6a263 fix: label keys are runtime-only for test builds`

## Fix round 2

レビューで未解決だった F2/F4/F5/F7/F12 のみを修正した。

- `label-embed-check.sh` の肯定側検証に明示的な `|| die` を付け、別鍵署名を拒否する否定例を self-test に追加した。self-test の入口も `self_test; exit 0` にした。
- 公開鍵一覧の hex 符号化を `ashiato-build-stamp` に移し、installer と Windows collector の build.rs の重複を除いた。
- collector 側の鍵復元を installer と同じ共有実装に揃えた。
- installer の `st64_keys_` は実際の配る組み立てに公開鍵が置かれていても壊れないよう、空の鍵一覧を明示的に渡して共有署名材料の正しい署名を拒否する形にした。

### Fix round 2 verification

- `scripts/verify-run 4.1`: 6 検証すべて PASS、rc=0。証跡は `openspec/changes/st64-unlabeled-guard-and-owner-migration/evidence.jsonl`。
- `tools/release/label-embed-check.sh --self-test`: PASS。
- `cargo test -p ashiato-setup st64_keys_` と `-- --list`: 対象テスト 1 本を確認。
- `cargo fmt --all -- --check`、`git diff --check`: PASS。

F2 の Windows 実地での本物の package 起動は、Task の終了条件どおり下流 CI の `package-windows` に委ね、手元では実行していない。

Fix commit: `f08a1f3e3 fix: Task 4 のラベル鍵検査を堅牢化`
## Fix round 3

### 実装

- F2/F12: `label-embed-check.sh` の肯定・否定検証を `check-artifacts.sh label-verify` 経由に統一し、失敗経路を subshell と明示的な `|| die` で判定する self-test を追加した。
- F4: self-test で鍵の埋め込み不一致を独立して落とす経路を確認できるようにした。
- F5: 試験鍵を含む信頼鍵一覧の合成を `ashiato-build-stamp` に共通化し、installer/collector の重複を削減した。

### 検証

- `scripts/verify-run 4.1`: 全 6 項目 PASS。`check-artifacts.sh --self-test` は commit 後の clean tree で PASS（870 秒）。
- `tools/release/label-embed-check.sh --self-test`: PASS。正しい鍵を通し、別鍵と埋め込み不一致を拒否。
- `cargo test -p ashiato-setup tests::st64_keys_empty_build_rejects_every_signature -- --exact --nocapture`: 1 passed。
- `git diff --check`: PASS。

### TDD Evidence

この fix round はレビュー指摘への修正であり、新しい振る舞いの RED テストは追加していない。self-test に否定経路を追加し、修正後に GREEN を確認した。

### コミット

- `815f4915b fix: Task 4 のラベル鍵検査を共通化`

### 懸念

- Task 本文の検証コマンドは Cargo のフィルタ実行自体が `running 0 tests` を含むが、同じコマンド内の `--list` 件数条件は PASS している。完全修飾テスト名では 1 本実行した。

## Fix round 4

### 実装

- F2/F12: `label-embed-check.sh` が組み立てた collector 実行ファイルを `--label-check` で実際に起動し、横に置いた正しい署名を通し、別鍵の署名を非 0 で拒否するようにした。self-test も同じ起動経路を偽実行ファイルで確認する。
- F4: collector の通常起動前に `verify_current_executable` を呼び、正式版の系統では自分の実行ファイルと横の署名ファイルを組み込み鍵で検証する。`--label-check` は CI の実地検査用に同じ判定だけを実行する。
- F5: ラベル公開鍵の読み込み・符号化・Cargo への埋め込みを `ashiato-build-stamp` に集約し、署名判定の所有鍵変換も `ashiato-update-check` の共通入口へ寄せた。

### TDD Evidence

#### RED

変更した self-test を実装前の状態で実行したところ、偽の collector に埋め込み鍵が無く `NG: PC の収集アプリに公開鍵が組み込まれていない` で失敗した。起動検査をまだ実装していないための期待された失敗だった。

#### GREEN

- `tools/release/label-embed-check.sh --self-test`: PASS。正しい署名で起動し、別鍵署名で起動判定が失敗することを確認。
- `scripts/quiet-run st64-rust -- cargo test -p ashiato-setup st64_keys_ --lib`: 1 passed。
- `scripts/quiet-run collector-check -- cargo check -p ashiato-collector-windows --all-targets`: PASS。

### Fix round verification

- `scripts/verify-run 4.1`: 6 検証すべて PASS。`check-artifacts.sh --self-test` は 830 秒かかった。
- 最初の commit 前の `verify-run 4.1` では未 commit 差分により `.dirty` を検出したが、commit 後の再実行で PASS した。

### コミット

- `1a33effde test: Task 4 の検証証跡を更新`

### 懸念

- Windows の `package-windows` 実地 job は下流 CI の終了条件であり、手元では実行していない。

## Fix round 5

### 実装

- F2/F15: `label-embed-check.sh` が再ビルドした collector を配布 zip に入れ、その zip に署名して、署名対象と同じ zip 内の実行ファイルを展開・起動する形に修正した。起動は通常の `--config-from-env --scheduled` 経路を使い、専用の `--label-check` 引数を廃止した。self-test も同じ zip 内実行ファイルを使い、正しい鍵と別鍵の結果を確認する。
- F16/F17: collector のラベル検証を設定読込・ログ初期化の後へ移し、正式版の既定置き場 `%LOCALAPPDATA%/ashiato/collector` の場合だけ、全通常起動経路へ適用した。失敗時は既存のログ規約に従って理由をログへ出し、Windows の手動起動では既存の通知経路へ渡す。

### 検証

- `tools/release/label-embed-check.sh --self-test`: PASS。zip 内の実行ファイルを起動し、別鍵署名を拒否。
- `cargo fmt --all`: PASS。
- `scripts/quiet-run collector-check -- cargo check -p ashiato-collector-windows --all-targets`: PASS。
- `scripts/verify-run 4.1`: 6 検証すべて PASS、rc=0。最新証跡は `openspec/changes/st64-unlabeled-guard-and-owner-migration/evidence.jsonl`。

### TDD Evidence

この fix round はレビュー指摘への修正で、既存の self-test を実際の zip 内実行ファイルの起動へ変更した。変更後の self-test と Task 全体検証で GREEN を確認した。

### Self-review

- 配布 zip の collector と起動対象の SHA-256 が一致することを `cmp` で確認してから署名・起動する。
- `--label-check` と本番専用の検証スキップ経路は残していない。
- Windows 実機の `package-windows` job は下流の終了条件であり、Linux 下流では未実行。
