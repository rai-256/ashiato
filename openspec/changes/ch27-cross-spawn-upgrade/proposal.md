# CH27 — 開発用の cross-spawn を脆弱性の無い版へ上げる

> 軽い路（`lane.json` の `reason: same`）。深掘りと合意は省いてある。製品の振る舞いは変えず、開発用の間接依存の版だけを上げる。

## Why

夜間の脆弱性検査が、`web/package-lock.json` の cross-spawn 7.0.6 を勧告 GHSA-ghv9-86vm-4v8m（CVE-2026-137199。重大度 9.2）で落としている（issue #393）。
勧告は Windows でバッチファイルを起動するときのコマンドの差し込みで、7.1.0 で直っている。

## What Changes

- `web/package-lock.json` の `node_modules/cross-spawn` を、eslint 9.39.5 の指定（`^7.0.6`）の中の修正済みの版（2026-12-02 の最新は 7.1.2）へ上げる
- `web/package.json`・eslint の版・ほかの依存・`osv-scanner.toml` は変えない

仕様を持たない（`.openspec.yaml` の `skip_specs: true`）。理由: 製品の振る舞いも検査スクリプトの振る舞いも変わらない。
開発用の依存の勧告で検査が落ちることは、正典の `dependency-vulnerability-scan`（Scenario「開発用の依存の勧告でも落ちる」）が既に言っており、変えない。
壊してはいけないもの（ほかの項目が動かない・ビルドが通る）は、1 回きりの lock の差分なので、正典ではなく tasks の検証コマンドで確かめる。

## Capabilities

### New Capabilities

なし

### Modified Capabilities

なし

## Impact

- 触れる予定のパス（`lane.json`）: `web/package-lock.json`・`docs/changes/CH27.md`
- 使う側は eslint だけ（開発用。配る画面には入らない）。7.0.6 と 7.1.2 は `dependencies`（path-key・shebang-command・which）・`engines`・許諾（MIT）が同じ。
  2 つの配布物を比べると、変わったコードは `lib/parse.js`・`lib/util/escape.js`・`lib/util/readShebang.js`・`lib/util/resolveCommand.js` で、どれも Windows のときだけ通る。Windows 以外では `parseNonShell` が今と同じく先頭で引数をそのまま返す
- 一時フォルダで `npm update cross-spawn --package-lock-only` を走らせ、lock の差分が `version`・`resolved`・`integrity` の 3 行だけになることを確かめた（2026-12-02。npm 11.16.0）
- osv.dev は 7.1.0・7.1.1・7.1.2 のどれにも勧告を返さない（2026-12-02）
- 走っている change との重なり: 無い（`web/package-lock.json` を触る change は無い）

### 範囲の外（この change では直さない）

全体の検査は、2026-12-02 の時点で minimatch 10.2.6（GHSA-c859-jr93-m5j4。重大度 5.4）でも落ちる。main に既にある勧告なので PR の検査（`--base`）は落ちないが、
夜間の検査と、Git タグでのリリースビルドの前の全体の検査（`release.yml`）は、minimatch を片付けるまで rc=1 のまま。
