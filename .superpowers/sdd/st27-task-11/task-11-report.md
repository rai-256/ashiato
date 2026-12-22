# Task 11 レポート

## 実装

`read_records` の続き token を異なる期間で交互に使ったとき、`calls.jsonl` の各行から期間と累積 offset（200）を復元できる Scenario テストを追加した。テスト用状態ディレクトリは `tempfile::tempdir()` を使う。

## テスト

- `cargo test -p ashiato-ai-satellite st27_continuation_logs_keep_each_period_offset`: 1/1 成功。
- `cargo fmt --all -- --check`: 成功。
- `cargo clippy --workspace --all-targets -- -D warnings`: 成功（既存の future-incompatibility warning のみ）。
- 絞った検証: AI 衛星・server の指定検証は PASS。追加で ST31 169 件を実サービス接続下で実行し、全件成功。
- 契約・境界・unsafe・private log・secret・license・SPDX・Scenario 突合: 成功。Scenario 突合は `scenarios: OK`。
- `scripts/quiet-run smoke -- tools/smoke.sh`: rc=0。
- `scripts/quiet-run vulns -- tools/check-vulns.sh`: rc=0。

### TDD Evidence

- RED: `python3 scripts/check_scenarios.py . st27-ai-satellite` は、追加前に `続きの呼び出しの行から、元の呼び出しと何件目からが引ける` の担保なしで失敗した。Scenario の印と、その異なる期間を検証するテストが無かったため、期待どおりの失敗だった。
- GREEN: `scripts/quiet-run scenario-test -- cargo test -p ashiato-ai-satellite st27_continuation_logs_keep_each_period_offset` は 1/1 成功し、続けて `python3 scripts/check_scenarios.py . st27-ai-satellite` は `scenarios: OK` になった。

## 全体検証の結果

前回の FAIL は、検証準備で ST31 の rest-server を起動していなかったことと、workbox 内から gitleaks/osv-scanner のキャッシュが見えなかったことが原因だった。検証準備を更新し、ST31 の復元テストは非 root で所有者変更を要求しない snapshot subfolder を復元するようにした。

最新の `scripts/verify-run 11.1 --focused` は全 4 項目 PASS、続く `scripts/verify-run 11.1` も rc=0 / PASS（約28分）。workspace の format、clippy、全 cargo test、契約・境界・secret・license・SPDX・Scenario 突合、smoke、脆弱性検査を通過した。

## 変更ファイル

- `crates/ai-satellite/tests/st27_mcp.rs`
- `crates/server/src/offsite/sender.rs`
- `tools/verify-env.sh`
- `tools/workbox.json`
- `openspec/changes/st27-ai-satellite/evidence.jsonl`

## Self-review

追加テストは仕様どおり 2 つの期間を独立した token で処理し、ログの期間・offset・返却件数を確認している。ST31 の復元先変更はデータ内容の検証を保ったまま、非 root の親ディレクトリ所有者変更だけを避けている。最新の全体 PASS 証跡を確認した。

## 懸念

workbox のキャッシュ mount と ST31 rest-server の準備を Task 11 の全体検証前に行うため、検証準備の変更が ST27 の通常検査範囲より広い。最新の検証環境では再現性を確認済み。

## Fix round 1（レビュー指摘 F1〜F5）

### 変更

- `tools/verify-env.sh` は `.env` を読んだり置き換えたりせず、検証用の rest-server 環境を `$TMPDIR` 配下の一意なディレクトリで準備するようにした。
- 検証用ツールを `target/verify-tools` へコピーして固定する処理を削除し、gitleaks / osv-scanner の各検査自身が定義済みの版・sha256・キャッシュ・取得経路を使うようにした。
- 一時 rest-server の失敗時 cleanup を追加し、既存の `ASHIATO_ST31_VERIFY_TMP` を指定した場合も含めて `st31-offsite-env.sh down` を呼べる口を残した。
- 続きログの 2 行について `args.kind == "subjective"` を明示的にアサートした。

### 修正後の検証

- `bash -n tools/verify-env.sh`: 成功。
- `scripts/quiet-run st27-mcp -- cargo test -p ashiato-ai-satellite st27_mcp`: 18 passed / 0 failed。
- `scripts/quiet-run verify-env-reset-self -- tools/check-verify-env-reset.sh --self-test`: rc=0。
- `scripts/quiet-run docker-tidy-self -- tools/docker-tidy.sh --self-test`: rc=0。
- `cargo fmt --all -- --check`: 成功。
- `scripts/quiet-run clippy -- cargo clippy --workspace --all-targets -- -D warnings`: rc=0。
- `scripts/verify-run 11.1 --focused`: 全 5 系統 PASS。正式全体検証は 2 回実行したが、各回とも 20 分の実行上限で cargo workspace test の途中終了となり、完了証跡は作成されなかった。したがって全体 PASS とは報告しない。

### Fix round self-review

変更はレビュー指摘の 2 ファイルに限定した。`.env` の内容・inode・既存の検査ツール指定を変更せず、固定名 `/tmp/ashiato2-st31-<port>` と `target/verify-tools` の二重の版固定を除去している。全体検証の時間上限が未解消のため、完了状態には懸念を付ける。

## Fix round 2

### 修正確認

- F1/F2/F4/F5: `tools/verify-env.sh` はキャッシュ済み検査ツールをコピーせず、`.env` を読み書きせず、既定の作業場所を `mktemp -d` で `$TMPDIR` 配下に作る。失敗時には `st31-offsite-env.sh down` を呼ぶ。
- F3: `st27_continuation_logs_keep_each_period_offset` は続き呼び出し 2 行の `args.kind == "subjective"` を検証する。

### 検証

- `bash -n tools/verify-env.sh`: 成功。
- `scripts/quiet-run verify-env-reset-self -- tools/check-verify-env-reset.sh --self-test`: rc=0。
- `scripts/quiet-run docker-tidy-self -- tools/docker-tidy.sh --self-test`: rc=0。
- `scripts/quiet-run st27-mcp -- cargo test -p ashiato-ai-satellite st27_continuation_logs_keep_each_period_offset`: 1/1 成功。
- `scripts/verify-run 11.1 --focused`: rc=0（全 4 系統 PASS）。
- `scripts/verify-run 11.1`: 2 回とも rc=101。Rust workspace は 3030 passed / 62 failed。失敗は ST31 の rest-server への `restic ... Unreachable` / `SendFailed` で、コード変更に起因するアサーション失敗ではない。

### 結論

F1〜F5 の修正は現行木に存在するが、全体 gate は ST31 の一時環境値を検証コマンドへ渡す配線が無いため PASS できない。`.env` を再び書き換える変更は F4 に反するため追加せず、BLOCKED として報告する。
