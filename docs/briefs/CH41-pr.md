# CH41 毎夜の脆弱性検査を通す（serde_json の勧告）

change: `openspec/changes/ch41-serde-json-advisory/`（軽い路 `reason: same`。仕様を持たない `skip_specs: true`）。依頼と完了の判定は `docs/changes/CH41.md`。

`Cargo.lock` の serde_json を 1.0.151 から勧告の直った 1.0.157 へ上げ（`cargo update -p serde_json`）、毎夜の脆弱性検査を落としている
RUSTSEC-2026-0649・RUSTSEC-2026-0650・RUSTSEC-2026-0659（issue #466）を消す。`Cargo.toml`・ほかの依存・例外の表 `osv-scanner.toml`・製品のコードは変えない。

## 深掘りで本人が決めたこと・仮決め

- 軽い路なので深掘りは無い（本人の答えは依頼の逐語だけ）
- 仮決め（design の D<n>（仮））: 無い（design.md を置いていない）

## 上流で確かめたこと（2026-12-11）

- `cargo update -p serde_json` の lock の差分は serde_json の `version`・`checksum` の 2 行だけ（確かめた後に元へ戻した）
- osv.dev の範囲: 0649・0650 は 1.0.157 で、0659 は 1.0.156 で直っている。例外の表に足す行は無い
- 上げた lock で `tools/check-vulns.sh` から serde_json の 3 行が消える。残るのは minimatch 10.2.6（npm。GHSA-c859-jr93-m5j4）の 1 行で、依頼の範囲の外

## 規模

- capability の前倒し: 無い
- tasks: 1 Task（手順 5 つ）
- spec-review の指摘: 4 件（すべて technical。fixed 4）
  - R1: 1.3 の検証の並びを直し、API の契約と許諾の検査も完了の証跡に入るようにした
  - R2: 走っている ST31（`Cargo.lock` と `tools/check-vulns.sh` に触れる）とは独立であることを proposal に書いた
  - R3: 1.0.153・1.0.156 で、読めない JSON の本文に返す 400 のエラーの文が変わりうること（状態符号と契約は変わらない）を書いた
  - R4: 範囲の外の minimatch は issue #399 で追うことを書いた
