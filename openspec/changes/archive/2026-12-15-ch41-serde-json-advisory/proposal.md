# CH41 — 毎夜の脆弱性検査を通す（serde_json の勧告）

> 軽い路（`lane.json` の `reason: same`）。深掘りと合意は省いてある。製品の振る舞いは変えず、Cargo.lock の serde_json の版だけを上げる。

## Why

毎夜の脆弱性検査（vulns-nightly）が 2026-12-05 から毎日落ちている（issue #466、run 48738992456）。原因は `Cargo.lock` の serde_json 1.0.151 に対する勧告 3 件:

| 勧告 | 内容（osv.dev の summary） | 直った版 |
|---|---|---|
| RUSTSEC-2026-0649 | Deserializing RawValue from Map skips JSON validation | 1.0.157 |
| RUSTSEC-2026-0650 | Parsing Value from untrusted input can overflow stack | 1.0.157 |
| RUSTSEC-2026-0659 | Deserialization of `bool` in a map key can produce non-UTF-8 error message | 1.0.156 |

## What Changes

- `Cargo.lock` の serde_json を、workspace の指定（`Cargo.toml` の `serde_json = "1"`）の中で勧告の直った版へ上げる（`cargo update -p serde_json`。2026-12-11 の最新は 1.0.157）
- `Cargo.toml`・ほかの依存・`osv-scanner.toml`・製品のコードは変えない。3 件とも 1.0.157 で直っているので、例外の表に足す行は無い

仕様を持たない（`.openspec.yaml` の `skip_specs: true`）。理由: 製品の振る舞いも検査スクリプトの振る舞いも変わらない。
依存の勧告で検査が落ちることは、正典の `dependency-vulnerability-scan` が既に言っており、変えない。
壊してはいけないもの（ほかの依存が動かない・テストと API の契約が今と同じ）は、1 回きりの lock の差分なので、正典ではなく tasks の検証コマンドで確かめる。前例は CH27（cross-spawn）。

## Capabilities

### New Capabilities

なし

### Modified Capabilities

なし

## Impact

- 触れる予定のパス（`lane.json`）: `Cargo.lock`・`osv-scanner.toml`（例外の表。今回は触れない見込み）・`docs/changes/CH41.md`・`openspec/changes/ch41-serde-json-advisory/**`
- 使う側: `ashiato-server`・`ashiato-collector-windows`・`ashiato-setup`（installer）・`update-check`・`updater` の 5 crate（どれも `serde_json.workspace = true`）。
  `RawValue`・`arbitrary_precision`・`unbounded_depth` などの機能は使っていない（`crates/` と `Cargo.toml` を grep して 0 件）
- この worktree で `cargo update -p serde_json` を走らせ、lock の差分が serde_json の `version`・`checksum` の 2 行だけ（1.0.151 → 1.0.157）になることを確かめた（2026-12-11。確かめた後に lock は元に戻した）
- serde_json 1.0.152〜1.0.157 のリリースノートを確かめた。この repo で見える違いは、読めない JSON の本文に返す 400 のエラーの文（無効な UTF-8 の位置の数え方・map の鍵の `bool` の文。1.0.153・1.0.156）だけで、状態符号と収集アプリとの契約は変わらない
- 同じ木で `tools/check-vulns.sh` の出力から serde_json の 3 行が消え、`minimatch` の 1 行だけが残った
- 走っている change との重なり: 無い（ch21・ch31・ch40 は `Cargo.lock`・`osv-scanner.toml` に触れない）。ST31 は `tools/check-vulns.sh` を変え、Rust の依存を足して `Cargo.lock` に触れるが、serde_json の項目には触れず、tasks 1.1 は分岐点と比べるので、どちらが先に入っても意味は変わらない

### 範囲の外（この change では直さない）

全体の検査は、2026-12-11 の時点で minimatch 10.2.6（npm。GHSA-c859-jr93-m5j4。重大度 5.4）でも落ちる。main に既にある勧告なので PR の検査（`--base`）は落ちないが、
毎夜の検査と、Git タグでのリリースビルドの前の全体の検査は、minimatch を片付けるまで rc=1 のまま。minimatch は issue #399 で追う（この change では閉じない）。issue #466 は serde_json の 3 件の issue なので、この change で閉じる。
