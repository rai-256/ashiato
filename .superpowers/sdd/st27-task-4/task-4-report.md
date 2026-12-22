# Task 4 レポート

## 実装内容

- MCP の `tools/list` に `whoami`、`read_records`、`stay_places`、`place_periods` を追加。
- RFC 3339 と日本時間の `YYYY-MM-DD` を本体向け期間へ正規化し、種類ごとの 7 日 / 366 日上限を本体リクエスト前に検査。
- 本体の `/records`・`/stay-places`・`/place-periods` を資格情報付きで呼び出し、`not_approved` と 401 をツールエラーへ変換。
- 記録を 200 件単位で返し、記録そのものを保持しない不透明な続きのトークンを実装。トークンは 16 個まで保持し、古いものを捨てる。
- 全ツール応答に `as` を付与。

## TDD Evidence

### RED

実装前に次を実行した。

```text
cargo test -p ashiato-ai-satellite st27_tools_ -- --nocapture
```

`allowed_period_days`、`page_token_limit`、`normalize_period` が未実装でコンパイルエラーになった。これは新しい期間上限・日付正規化・トークン上限のテストが実装を検出していることを確認する失敗だった。

### GREEN

```text
cargo test -p ashiato-ai-satellite st27_tools_ -- --nocapture
11 passed; 0 failed
```

実サーバ形状の試験用 TCP サーバを使い、`/satellite/v1/records` 呼び出しと `not_approved` の件数なし応答も確認した。

## 検証

- `scripts/quiet-run full -- cargo test -p ashiato-ai-satellite` — rc=0
- `scripts/verify-run 4.1` — PASS、11 tests、rc=0

## 変更ファイル

- `crates/ai-satellite/src/lib.rs`
- `crates/ai-satellite/tests/st27_mcp.rs`
- `openspec/changes/st27-ai-satellite/evidence.jsonl`（verify-run の証跡）

## 自己レビュー

Task 4 の範囲内で実装し、後続 Task のまとめツールやログ機能は追加していない。既存テストの期待値は変更していない。懸念はない。
