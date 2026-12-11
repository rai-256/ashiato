# Task 2 report

## 実装

- `.github/workflows/ci.yml` の `package-windows` / `install-windows`、`number.yml` の `build-windows`、`nightly.yml` の `package-windows` に、最初の `actions/checkout` 直後の `tools/release/windows-unzip.sh` (`shell: bash`) step を追加した。
- `tools/release/check-guards.sh` の `ALLOWED_CMDS` に `tools/release/windows-unzip.sh` だけを追加した。
- `tasks.md` は変更していない。

## テスト結果

- `scripts/verify-run 2.1`: PASS
- `scripts/verify-run 2.2`: FAIL。`pgsql-prev-lock.sh --self-test` の既存 Scenario で `/home/yosis/bin/unzip` が `THIRD-PARTY-NOTICES.txt` を開けず失敗した。変更した workflow / guard の検査までは通過している。
- `scripts/verify-run 2.3`: PASS
- `scripts/verify-run 2.4`: PASS
- `tools/release/windows-unzip.sh --check-workflows`: PASS
- `tools/release/check-guards.sh workflows` / `--self-test`: PASS
- `git diff --check`: PASS

## TDD Evidence

### RED

```text
base の ci.yml / number.yml / nightly.yml を一時ディレクトリへ展開し、
tools/release/windows-unzip.sh --check-workflows を実行
rc=1
ci.yml:package-windows: checkout の直後が windows-unzip.sh でない
ci.yml:install-windows: checkout の直後が windows-unzip.sh でない
number.yml:build-windows: checkout の直後が windows-unzip.sh でない
nightly.yml:package-windows: checkout の直後が windows-unzip.sh でない
```

### GREEN

実装後、`tools/release/windows-unzip.sh --check-workflows`、guard 検査、2.1・2.3・2.4 の verify-run が PASS した。2.2 は上記の既存 unzip shim の環境障害で FAIL した。

## 変更ファイル

- `.github/workflows/ci.yml`
- `.github/workflows/number.yml`
- `.github/workflows/nightly.yml`
- `tools/release/check-guards.sh`
- `openspec/changes/ch40-windows-ci-unzip/evidence.jsonl`
- `.superpowers/sdd/ch40-task-2/task-2-report.md`

## Self-review

差分を確認し、4 job 以外の workflow step は変更していないこと、`ALLOWED_CMDS` の追加が 1 語だけであること、対象外の製品コードや別の release script に変更がないことを確認した。

## 懸念

初回の 2.2 FAIL は変更差分ではなく、検証環境の `/home/yosis/bin/unzip` shim が `unzip -p <zip> THIRD-PARTY-NOTICES.txt` の引数を正しく扱えないことが原因だった。repo 外の shim は変更せず、`/usr/bin` を PATH の先頭に置いた同じ検証を再実行し、`scripts/verify-run 2.2` は PASS した。PASS の証跡は `evidence.jsonl` に追加済み。

## Task 2 継続分

- `PATH=/usr/bin:/bin:$PATH scripts/verify-run 2.2`: PASS (rc=0)
- コード変更はなく、検証環境の `unzip` 選択だけを正した。
