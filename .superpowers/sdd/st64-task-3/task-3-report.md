# Task 3 実装報告

## 実装内容

- `label.sh apply` の初回ラベル付与で、下書きの Windows zip から `label-key.sh sign` により `ashiato-label-<番号>-build.sig` を生成した。
- `check-artifacts.sh label-verify` で署名ファイルを検証してから、公開リリースへ署名ファイルを置くようにした。
- 再実行時は署名ファイルだけを追加でき、既存の配布物・署名ファイルを上書きしないようにした。2つ目のラベル付与と取り下げでは署名ファイルを作り直さない・消さない。
- 番号 commit の公開鍵一覧、承認後の現在鍵、署名形式版を判定する処理を追加した。
- workflow では `ASHIATO_LABEL_KEY` を承認後の move step のみに渡し、guard 自己試験で plan/retract への漏れを検出するようにした。
- self-test に実 zip・使い捨て Ed25519 鍵を使う署名シナリオを追加した。

## TDD Evidence

- RED: `tools/release/label.sh --self-test`。署名処理実装前に初回ラベルの公開リリースが4配布物のみで、署名ファイルの期待で失敗した。
- GREEN: `scripts/verify-run 3.1`。指定4検証がすべて `PASS rc=0`。

## 検証

- `tools/release/label.sh --self-test`: PASS
- `tools/release/check-guards.sh --self-test`: PASS
- `tools/release/check-guards.sh workflows`: PASS
- 指定 actionlint/docker fallback: PASS（`actionlint` は未導入のため Docker fallback）
- `git diff --check`: PASS

## 変更ファイル

- `.github/workflows/label.yml`
- `tools/release/label.sh`
- `tools/release/check-guards.sh`
- `openspec/changes/st64-unlabeled-guard-and-owner-migration/evidence.jsonl`

## 自己レビュー

Task の範囲外の機能変更は行っていない。秘密鍵は自己試験の一時ディレクトリにのみ作成し、リポジトリや成果物へ追加していない。
