# Task 5 実装報告

## 実装

- 試験 zip の sidecar 公開鍵を解決し、`ASHIATO_SETUP_TEST_LABEL_PUBKEY` と `ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY` に渡す共通台本を追加した。
- `install-check.sh`、`update-check-install.sh`、`update-apply-install.sh`、`soak-install.sh` が試験 zip のときだけ共通台本を使うようにした。配る zip では何もしない。
- Windows CI で試験公開鍵を zip と別 artifact として渡し、soak は試験の server / collector zip を使うようにした。cache にも sidecar を含めた。
- `record-env.sh` は試験鍵で録画用 PC 収集アプリの署名を作り、実行ファイル横へ置いて公開鍵を Sandbox 環境へ渡すようにした。
- `sandbox-probe.sh` は配る形のサーバだけを検査する理由を注記し、CH21 の handoff を追加した。

## テスト

- `bash -n ...` と `git diff --check`: PASS
- `tools/release/install-check.sh --self-test`: PASS
- `tools/release/update-check-install.sh --self-test`: PASS
- `tools/release/update-apply-install.sh --self-test`: PASS
- `tools/release/soak-install.sh --self-test`: PASS
- `tools/release/package.sh --self-test`: PASS
- sidecar 公開鍵の解決と両環境変数への設定: PASS
- `scripts/verify-run 5.1`: 4/4 の impl 検証 PASS（evidence.jsonl に記録）

## TDD Evidence

- RED: 最初の `scripts/verify-run 5.1` は soak の CI 定義 self-test が、変更後も旧名「配る形を外につながる状態で置く」を期待して rc=1 になった。これは CI の期待値が試験 zip への変更に追随していないことを検出した。
- GREEN: CI self-test の期待値を「試験の組み立てを外につながる状態で置く」へ更新後、`scripts/verify-run 5.1` は全項目 PASS になった。

## 変更ファイル

`.github/workflows/ci.yml`、`tools/release/test-label-env.sh`、`tools/release/install-check.sh`、`tools/release/update-check-install.sh`、`tools/release/update-apply-install.sh`、`tools/release/soak-install.sh`、`tools/record-env.sh`、`tools/release/sandbox-probe.sh`、`docs/handoff/CH21.md`、検証証跡 `openspec/changes/st64-unlabeled-guard-and-owner-migration/evidence.jsonl`。

## 自己レビュー

試験鍵の秘密鍵・署名材料は一時ディレクトリに置き、公開鍵の値だけを実行環境へ渡すことを確認した。配る組み立てでは試験用環境変数を読まない既存の構造を変更していない。Task 6 後の Windows CI 通しはこの席では実行していない。

## Fix round 1

- F1: Windows package cache の restore/save の path を同じ一覧へ揃えた。sidecar 公開鍵は重複した個別パスを除き、`*.label-test-key.pub` の glob で両方に含めた。既存の `windows-build-key.sh --check-workflow` self-test が restore/save の集合一致を確認する。
- F2: `tools/record-env.sh` の試験鍵生成・zip・署名・公開鍵変換を `&&` で連鎖し、失敗時は `windows_ok` を空に戻して警告し、Sandbox の Windows シナリオを起動しないようにした。一時作業ディレクトリは成功・失敗を問わず片付ける。

### Fix round 1 verification

- `git diff --check`: PASS
- `bash -n tools/record-env.sh`: PASS
- `tools/release/windows-build-key.sh --check-workflow`: PASS（全 Scenario ok）
- `tools/release/install-check.sh --self-test`: PASS
- `tools/release/update-check-install.sh --self-test`: PASS
- `tools/release/update-apply-install.sh --self-test`: PASS
- `tools/release/soak-install.sh --self-test`: PASS
- `scripts/verify-run 5.1`: 5/5 の検証 PASS。最新の証跡を `openspec/changes/st64-unlabeled-guard-and-owner-migration/evidence.jsonl` に追記。

### Fix round 1 self-review

F1/F2 の指摘範囲だけを変更した。Task 6 後の Windows CI `install-windows` の通しは下流の確認事項であり、この席では実行していない。
