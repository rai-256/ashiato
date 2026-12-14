# Task 6 レポート

## 実装したこと

- `crates/installer/src/install_guard.rs` に、正式版の系統の存在判定、正式版・開発版とサブコマンドによる適用判定、署名ファイル候補の探索順を純粋な関数として追加した。
- `install` のポート確認・中断更新再開・書き込みより前に署名ファイルを探し、Task 1 の署名検証関数で `ashiato-setup.exe`、`ashiato-server.exe`、`ashiato-updater.exe` を検証するようにした。成功後だけプログラム置き場へ署名ファイルを配置する。
- `st64_guard_` の判定テスト 14 件を追加し、Scenario の印を追加した。
- `tools/release/label-guard-install.sh` と `install-windows` の self-test / list 段を追加した。
- clippy の既存違反で Task 6 の指定検証を阻害していた `build-stamp` の文字列生成を、同じ結果を保つ実装へ修正した。

## TDD Evidence

- RED: `scripts/quiet-run st64-guard-red -- cargo test -p ashiato-setup st64_guard_`。14 件中 1 件が Windows パス区切りの期待値で失敗し、実装前の探索順テストが期待どおり検査されることを確認した。
- GREEN: `scripts/quiet-run st64-guard-test -- cargo test -p ashiato-setup st64_guard_` と `-- --list` の 14 件以上確認。rc=0。

## 検証

- `scripts/verify-run 6.1`: PASS（Rust テスト、14 件以上の列挙、Windows GNU target clippy、installer 全体テスト）
- `scripts/verify-run 6.2`: PASS（self-test、CI の self-test/list 設定、Scenario 15 件）
- `tools/release/label-guard-install.sh --self-test`: PASS（一時ファイル残留なし）

## 変更ファイル

- `.github/workflows/ci.yml`
- `Cargo.lock`
- `crates/build-stamp/src/lib.rs`
- `crates/installer/Cargo.toml`
- `crates/installer/src/install_guard.rs`
- `crates/installer/src/lib.rs`
- `crates/installer/src/main.rs`
- `tools/release/label-guard-install.sh`
- `openspec/changes/st64-unlabeled-guard-and-owner-migration/evidence.jsonl`

## 自己レビュー・懸念

- ローカルでは Windows 管理者権限が必要な実地の installer 通しは実行できない。指定どおり CI の `install-windows` に委ねている。
- `label-guard-install.sh` の Linux self-test は偽 installer で段の順を検査し、実地の Windows 通しは CI 側で実行する構成である。

## Fix round 1

- F1: `label-guard-install.sh` に、正式版を実際に install した状態を作ってから試験版の本物の `ashiato-setup.exe` を起こす15 Scenario の実地経路を追加した。`install-windows` で `--list` と実地ログの Scenario 印を比較する。
- F2: `install()` に呼び出し元のサブコマンドを渡し、`repair` は `verify_install_label` の対象外として動くようにした。
- F3: self-test を `guarded_setup` の共通経路へ通し、偽 `gh` による署名取得、署名内容の検査、installer 起動を確認するようにした。自己試験の一時フォルダは明示的に削除する。
- 修正後の検証: `scripts/verify-run 6.2` PASS、`scripts/quiet-run task6-guard-lib -- cargo test -p ashiato-setup --lib st64_guard_` PASS（14/14）、`git diff --check` PASS。
- Windows 管理者権限が必要な15 Scenario の実地通しは、指定どおり `install-windows` CI の実行結果待ちである。

## Fix round 2

- F1/F3/F8/F9: `label-guard-install.sh` の実地経路から bash の `guarded_setup` を削除し、展開した本物の `ashiato-setup.exe` を `run_setup` で直接起動するようにした。版番号と署名は展開先ではなく zip と同じ成果物置き場から取得し、署名ファイルを setup と同じ置き場／Downloads に置く経路を実際に通す。
- F10/F11: 15 Scenario の case 対応を名前の意味に合わせ、実行ファイル改変・番号違い・信頼しない鍵・空の PC・collector のみ・中断更新・開発版・rollback・uninstall・引数付き install をそれぞれ本物の installer 起動で確認するようにした。self-test も `run_setup` の署名無し拒否と署名有り起動の両方を確認する。
- RED: review 指摘の旧版を保持していないため、旧版を再実行する RED は実施できない。指摘内容（shell 側の guard が本物の installer 経路を迂回し、署名の探索先も誤っていた）を再現する静的確認を行い、該当関数と `LABEL_GUARD_SIGNATURE` の本番経路を削除した。
- GREEN: `scripts/verify-run 6.2`（2/2 PASS）、`tools/release/label-guard-install.sh --self-test`（PASS）、`bash -n tools/release/label-guard-install.sh`（PASS）、Scenario 数 15 以上（PASS）、`git diff --check`（PASS）。
- Windows 管理者権限が必要な CI の実地通しは、引き続き `install-windows` の結果待ちである。

## Fix round 3

- F1/F10/F11: `real_test` の Scenario 番号と処理を一致させ、15 件すべてを本物の installer 起動経路で印付けするよう整理した。開発版、rollback、uninstall、引数付き install をそれぞれ対応する case で実行する。
- F8: 試験 zip を成果物ディレクトリから直接選び、`-windows-x86_64.zip` を版番号から除外して、zip と同じディレクトリの署名ファイルを使うよう直した。開発版 artifact も実地経路で展開する。
- F12: 中断更新の Scenario は手書きの `state.json` を使わず、`ASHIATO_SETUP_TEST_CRASH_AT=migrating` で本物の installer に中断状態を作らせてから、署名無し install が再開より前に拒否されることを確かめる。
- F3: `--self-test` から偽の `gh` と未使用の guard 関数を除き、生成した配布 zip を `real_test` に渡して `run_setup` 経路を通す自己試験にした。
- RED: レビュー前の旧版は作業木に無いため再現できず、旧版の問題（Scenario の番号ずれ、展開先での版・署名探索、fake guard 経由）を差分で確認して修正した。
- GREEN: `tools/release/label-guard-install.sh --self-test` PASS、`scripts/verify-run 6.2` 2/2 PASS、`bash -n tools/release/label-guard-install.sh` PASS、`git diff --check` PASS。
- 懸念: Windows 管理者権限を要する配布 zip の15件通しはローカルでは実行できず、`install-windows` CI の実地結果で最終確認する。

## Fix round 4

- 指摘 F1/F8/F11/F13/F14 を修正した。実地経路は正式版の導入・撤去と既知の正式版ディレクトリの掃除で空の PC を再現し、15 Scenario を本物の installer 起動で実行する。self-test では Scenario 印を抑制する。
- 試験鍵の探索には展開先ではなく実際の zip を渡し、zip と同じ成果物置き場／Downloads の署名探索を実地で確認する。成功後の署名ファイル配置も確認する。
- 中断 Scenario は `ASHIATO_SETUP_TEST_CRASH_AT=migrating` を export して本物の中断印を作り、`state.json` の存在、無署名再開拒否、署名付き再開後の印の消去を確認する。
- 起動引数 Scenario は parser が受け付ける `--owner-sid` と `--elevated` を個別に渡す。self-test の fake installer も署名なし拒否・不正署名・改変組み立て・成功後配置を確認する。
- RED: 修正前 `tools/release/label-guard-install.sh --self-test` は rc=0 だが Scenario 印を self-test から出し、実地の順序・中断印・zip 外の試験鍵探索を担保していなかった（`.superpowers/sdd/st64-task-6/red-fix4.log`）。
- GREEN: `scripts/verify-run 6.2` PASS（2/2）。`bash -n tools/release/label-guard-install.sh`、`git diff --check` も PASS。

## Fix round 5

- F1: 実地の Scenario 順を組み替え、collector-only と空の PC を最初に本物の installer 経路で確認してから正式版を導入し、15 本すべての印を実地出力へ出すようにした。CI は `--list` と実地ログを照合する。
- F13/F18: 正式版の初回 install を署名付き試験版より前に置き、更新 Scenario が実際の別版への更新になる順へ戻した。
- F16: 中断更新 Scenario の署名付き再開を rollback Scenario より前に実行して state を消す流れをやめ、中断印を残したまま rollback を実行できるようにした。
- F17: 固定された Windows の置き場を消す処理を専用の `ASHIATO_LABEL_GUARD_TEST_MACHINE=1` 明示時だけに限定し、self-test は一時作業ディレクトリへ移動して本物の利用者データを対象にしないようにした。CI の実地段だけがこの環境変数を渡す。
- RED: 修正途中に `scripts/quiet-run label-guard-self-test -- tools/release/label-guard-install.sh --self-test` を実行し、自己試験の fake installer で中断印が作られない失敗を確認した。負の鍵 Scenario 後に self-test 用の鍵を復元していなかったことが原因だった。
- GREEN: 同コマンドは rc=0。`scripts/verify-run 6.2` は 2/2 PASS、`bash -n tools/release/label-guard-install.sh`、`git diff --check`、Scenario 数 15 件以上も PASS。
- Windows 管理者権限を要する実地通しは、指定どおり `install-windows` CI の結果で確認する。
