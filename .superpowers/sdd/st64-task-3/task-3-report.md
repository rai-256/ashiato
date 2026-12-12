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

## Fix report: review 1 F1/F2

- F1: `check-guards.sh workflows` の `ASHIATO_LABEL_KEY` 検査を全 workflow ファイルへ拡張し、`ci.yml` と `number.yml` に secret を注入する自己テストを追加した。label workflow 内の move step だけが受け取る既存の検査と組み合わせ、他 workflow への漏出を拒否する。
- F2: label 再実行シナリオの配布物 upload 否定検査を、絶対パスを含む upload も検出できる形にし、upload が署名ファイル 1 件だけであることを検証するようにした。

### TDD Evidence

- RED: `scripts/quiet-run guards-red -- tools/release/check-guards.sh --self-test` は、偽 `ci.yml` を通したため rc=1。追加した F1 の検査が現行コードの漏れを検出した。
- GREEN: `scripts/quiet-run label-green -- tools/release/label.sh --self-test` は rc=0、`scripts/quiet-run guards-green -- tools/release/check-guards.sh --self-test` は rc=0。

### Fix verification

- `tools/release/check-guards.sh workflows`: PASS
- `git diff --check`: PASS
- `scripts/verify-run 3.1`: 4 検証すべて BLOCKED_INFRA。コード実行前の `tools/verify-env.sh` が rc=1 で終了したため、検証コマンド自体は実行されなかった（証跡: `openspec/changes/st64-unlabeled-guard-and-owner-migration/evidence.jsonl`）。

### Fix self-review

- F1/F2 以外のコード変更は行っていない。`ASHIATO_LABEL_KEY` の secret は workflow 全体で label.yml のみ、label.yml 内では apply の move step のみであることを確認した。

## Fix report: re-review 1 F1/F8

- F1: `check-guards.sh workflows` が `.yml` と `.yaml` の全 workflow を列挙し、`ASHIATO_LABEL_KEY:` の参照が label.yml の apply/move step の 1 か所だけであることを検査するようにした。自己試験には label.yml の workflow 直下 env、ci.yml、number.yml へ secret を注入する変異を追加した。
- F8: number.yml の secret 注入変異を検査する前に、直前の ci.yml の secret 注入変異を正常な ci.yml へ戻すようにした。

### Fix verification

- `tools/release/check-guards.sh --self-test`: PASS (rc=0)
- `scripts/verify-run 3.1`: 4/4 PASS (label self-test、guards self-test、workflows、actionlint/docker fallback)
- `git diff --check`: PASS

### Fix self-review

- F1/F8 の範囲だけを修正し、F9/F10 は今回の open findings に含まれないため変更していない。
- 現行の全 workflow で secret の参照は label.yml の apply/move step 1 か所だけであることを確認した。

## Fix report: fix round 3 F1

- `check-guards.sh --self-test` の secret 混入変異を、label.yml 以外の全 `.yml`/`.yaml` workflow へ順に適用する形へ変更した。これにより `ci.yml`・`number.yml` を含む全 workflow が検査対象であることを自己試験で担保する。
- `tools/release/check-guards.sh --self-test`: PASS (rc=0)。全 workflow の鍵混入変異を検出した。
- `scripts/verify-run 3.1`: 4/4 PASS。`label.sh --self-test`、`check-guards.sh --self-test`、`check-guards.sh workflows`、actionlint の Docker fallback が PASS。
- `git diff --check`: PASS。

### Fix self-review

- open finding F1 の範囲だけを変更した。workflow の本体検査、label.yml の apply/move 1 か所検査、ci.yml・number.yml を含む全 workflow への自己試験植え付けを確認した。

## Fix report: fix round 4 F1

- `check-guards.sh workflows` の label workflow 検査を YAML 構造単位へ強化した。`secrets.ASHIATO_LABEL_KEY` の参照を再帰的に列挙し、`apply` の `inputs.op == 'move'` の run step にある `env.ASHIATO_LABEL_KEY` の 1 か所だけを許可する。job/workflow env、別 step、別名 env への持ち出しも拒否する。
- self-test に apply job env、setup-java step env、workflow env へ別名 `K` で鍵を植える変異を追加した。

### TDD Evidence

- RED: `scripts/quiet-run guards-red -- tools/release/check-guards.sh --self-test` は rc=1。既存検査が apply job env の別名 `K: ${{ secrets.ASHIATO_LABEL_KEY }}` を持つ偽 workflow を通したため、追加した回帰試験が期待どおり失敗した。
- GREEN: `scripts/quiet-run guards-green -- tools/release/check-guards.sh --self-test` は rc=0。

### Fix verification

- `scripts/quiet-run task3-verify -- scripts/verify-run 3.1` は rc=0。`label.sh --self-test`、`check-guards.sh --self-test`、`check-guards.sh workflows`、label.yml の actionlint fallback がすべて PASS。
- `git diff --check`: PASS。

### Fix self-review

- F1 の範囲だけを変更した。許可位置の正確な secret 参照と、別名を含む非許可位置の参照を self-test で確認した。

## Fix report: fix round 5 F1

- `check-guards.sh --self-test` の全 workflow 変異を、`permissions:` の位置へ依存せず各 workflow の末尾へ有効な YAML の `env` として追加する形に変更した。これにより `ci.yml`・`number.yml` を含む全 `.yml` / `.yaml` workflow で、鍵の検査が無効になった退行を検出できる。
- 変更後の `tools/release/check-guards.sh --self-test`: PASS (rc=0)。label.yml の apply job env・setup-java step env・workflow env の別名、および label.yml 以外の全 workflow の鍵混入を拒否した。
- `scripts/quiet-run task3-fix-verify -- scripts/verify-run 3.1`: PASS (rc=0)。4 検証すべて PASS。actionlint は未導入のため Docker fallback を使用した。

### Fix self-review

- open finding F1 に限定した変更で、通常の workflow 本体と self-test の植え付けを確認した。
